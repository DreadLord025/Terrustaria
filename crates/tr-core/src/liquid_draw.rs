//! `Terraria.GameContent.Liquid.LiquidRenderer.InternalPrepareDraw` port.
//!
//! Produces the per-tile draw record (visible liquid level, edge walls, frame
//! offset, source rectangle, opacity, surface flag) that `DrawNormalLiquids`
//! consumes. Keeping this out of the renderer mirrors the original split between
//! the draw cache and the sprite batch.

use std::cell::RefCell;

use crate::tile::{LiquidKind, Tile};
use crate::tiledata as td;
use crate::world::World;

/// `LiquidRenderer._cache` kept across frames (AUDIT-5 C0644): C# only grows
/// its `_cache` array (`LiquidRenderer.cs:165-167`), while the port allocated
/// a fresh `vec![Cache::default(); len]` per call (~0.7 MB at 1080p). Reused
/// per thread and zero-filled over the used range to keep the exact zero-init
/// semantics of the previous fresh allocation.
thread_local! {
    static LIQUID_CACHE: RefCell<Vec<Cache>> = const { RefCell::new(Vec::new()) };
}

#[cfg(test)]
thread_local! {
    static LIQUID_CACHE_GROWS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// `LiquidRenderer.CACHE_PADDING`.
pub const CACHE_PADDING: i32 = 2;

const WATERFALL_LENGTH: [i32; 4] = [10, 3, 2, 10];

#[derive(Clone, Copy, Debug)]
pub struct LiquidDraw {
    pub x: i32,
    pub y: i32,
    /// `LiquidDrawCache.SourceRectangle`, already including `FrameOffset`.
    pub src_x: i32,
    pub src_y: i32,
    pub src_w: i32,
    pub src_h: i32,
    /// `LiquidDrawCache.LiquidOffset` in pixels.
    pub offset_x: f32,
    pub offset_y: f32,
    pub is_surface: bool,
    pub opacity: f32,
    /// `VisibleType`: 0 water, 1 lava, 2 honey, 3 shimmer.
    pub liquid_type: u8,
    pub has_wall: bool,
    pub visible: bool,
    /// `LiquidCache.IsSolid` — the wave-mask above-copy's neighbour probe
    /// (`LiquidRenderer.cs:535-539`).
    pub is_solid: bool,
    /// `LiquidCache.IsHalfBrick` — the same probe (`:535-539`).
    pub is_half_brick: bool,
    /// `LiquidCache.HasVisibleLiquid` — the wave-mask fill's own gate
    /// (`:513`); wider than `visible` (`IsVisible`, `:523`) which adds the
    /// half-brick-without-wall refusal the sprite pass reads.
    pub has_visible_liquid: bool,
}

#[derive(Clone, Copy, Default)]
struct Cache {
    liquid_level: f32,
    visible_liquid_level: f32,
    is_half_brick: bool,
    is_solid: bool,
    has_liquid: bool,
    has_visible_liquid: bool,
    has_wall: bool,
    liquid_type: u8,
    visible_type: u8,
    opacity: f32,
    has_left_edge: bool,
    has_right_edge: bool,
    has_top_edge: bool,
    has_bottom_edge: bool,
    left_wall: f32,
    right_wall: f32,
    top_wall: f32,
    bottom_wall: f32,
    visible_left_wall: f32,
    visible_right_wall: f32,
    visible_top_wall: f32,
    visible_bottom_wall: f32,
    frame_x: i32,
    frame_y: i32,
}

#[inline]
fn liquid_type(kind: LiquidKind) -> u8 {
    match kind {
        LiquidKind::Water => 0,
        LiquidKind::Lava => 1,
        LiquidKind::Honey => 2,
        LiquidKind::Shimmer => 3,
    }
}

/// `WorldGen.SolidOrSlopedTile` with its default `includePlatforms = false`.
/// `WorldGen.cs:70745-70770` (the `return !tile.inActive();` is `:70769`) — an
/// actuated solid is NOT solid for the liquid pass (C1-6; compare `liquid.rs`'s
/// `tile_is_solid`, which already carries the same `!inactive` term).
#[inline]
fn solid_or_sloped(t: &Tile) -> bool {
    t.active()
        && !t.inactive()
        && (t.kind as usize) < td::TILE_COUNT
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
}

/// Builds the draw records for `[x0..=x1] x [y0..=y1]`.
pub fn build(world: &World, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<LiquidDraw> {
    build_with_bubbles(world, x0, y0, x1, y1).0
}

/// W4-f6 wiring — `build` plus the lava-bubble cell list: the
/// `InternalPrepareDraw` bubble pass (`LiquidRenderer.cs:559-585`) iterates
/// the FULL padded rectangle (`drawArea ± 2`, not just the inner draw
/// records) and gates on `VisibleType == 1 && HasVisibleLiquid`. This
/// collects those cells in the C#'s row-major order so the caller can drain
/// `world_dust::lava_bubbles` on the renderer's private `_random` stream.
/// RNG-free and draw-record-identical to [`build`] (the extra pass only
/// reads the cache). Returns `(records, bubble_cells)`.
pub fn build_with_bubbles(
    world: &World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> (Vec<LiquidDraw>, Vec<(i32, i32)>) {
    let draw_w = (x1 - x0 + 1).max(0);
    let draw_h = (y1 - y0 + 1).max(0);
    if draw_w == 0 || draw_h == 0 {
        return (Vec::new(), Vec::new());
    }
    let rx = x0 - CACHE_PADDING;
    let ry = y0 - CACHE_PADDING;
    let w = draw_w + CACHE_PADDING * 2;
    // `LiquidRenderer.cs:163` — `rectangle.Height = drawArea.Height + 4`, i.e.
    // the 2-row cache padding on both sides and NO extra bottom rows. Pass 3
    // walks the full `rectangle.Height` (`:252-255`), so every padded row is
    // processed; only the fade cascade is capped at the rectangle's bottom by
    // `Math.Min(rectangle.Height - n, WATERFALL_LENGTH + 1)` (`:262`).
    let h = draw_h + CACHE_PADDING * 2;
    let len = (w * h) as usize;
    LIQUID_CACHE.with(|c| {
        let mut cache_guard = c.borrow_mut();
        let cache: &mut [Cache] = {
            let v = &mut *cache_guard;
            if v.len() < len {
                v.resize(len, Cache::default());
                #[cfg(test)]
                LIQUID_CACHE_GROWS.with(|g| g.set(g.get() + 1));
            }
            v[..len].fill(Cache::default());
            &mut v[..len]
        };
        let hs = h as usize;
    let index = |gx: i32, gy: i32| (gx * h + gy) as usize;

    // Pass 1: per-tile facts.
    for gx in 0..w {
        for gy in 0..h {
            let x = rx + gx;
            let y = ry + gy;
            let t = world.tile(x, y).copied().unwrap_or_default();
            // `LiquidRenderer.cs:182-189` — `ptr2` walks the flat column-major
            // buffer (`_cache[1 + gx*Height + gy]`), so at the cache's top row
            // (gy == 0) `ptr2[-1]` is the PREVIOUS column's last cache row
            // `(gx - 1, h - 1)`, or the zero sentinel `_cache[0]` for gx == 0.
            let (above_has_liquid, above_type) = if gy > 0 {
                let above = cache[index(gx, gy - 1)];
                (above.has_liquid, above.liquid_type)
            } else if gx > 0 {
                let prev = cache[index(gx - 1, h - 1)];
                (prev.has_liquid, prev.liquid_type)
            } else {
                (false, 0)
            };
            let c = &mut cache[index(gx, gy)];
            c.liquid_level = t.liquid as f32 / 255.0;
            c.is_half_brick = t.half_brick() && above_has_liquid && !td::SET_PLATFORMS.has(t.kind);
            c.is_solid = solid_or_sloped(&t);
            c.has_liquid = t.liquid != 0;
            c.has_wall = t.wall != 0;
            // `LiquidRenderer.cs:203` — `Type = tile.liquidType()` reads the
            // header bits unconditionally; a drained cell keeps its stale
            // lava/honey/shimmer kind, so do NOT gate this on `t.liquid != 0`.
            c.liquid_type = liquid_type(t.liquid_kind());
            // `LiquidRenderer.cs:204-207` — a half-brick with no liquid of its
            // own inherits the type of the cell above, so the water under
            // lava/honey/shimmer draws with that liquid's texture/alpha (C1-7).
            if c.is_half_brick && !c.has_liquid {
                c.liquid_type = above_type;
            }
        }
    }

    // Pass 2: visible level (liquid hiding between two liquid cells seeps in).
    for gx in CACHE_PADDING..w - CACHE_PADDING {
        for gy in CACHE_PADDING..h - CACHE_PADDING {
            let i = index(gx, gy);
            let c = cache[i];
            let mut level = 0.0f32;
            if c.is_half_brick && cache[i - 1].has_liquid {
                level = 1.0;
            } else if !c.has_liquid {
                let above = cache[i - 1];
                let below = cache[i + 1];
                let left = cache[i - hs];
                let right = cache[i + hs];
                if above.has_liquid
                    && below.has_liquid
                    && above.liquid_type == below.liquid_type
                    && !above.is_solid
                    && !below.is_solid
                {
                    level = above.liquid_level + below.liquid_level;
                    cache[i].liquid_type = above.liquid_type;
                }
                if left.has_liquid
                    && right.has_liquid
                    && left.liquid_type == right.liquid_type
                    && !left.is_solid
                    && !right.is_solid
                {
                    level = level.max(left.liquid_level + right.liquid_level);
                    cache[i].liquid_type = left.liquid_type;
                }
                level *= 0.5;
            } else {
                level = c.liquid_level;
            }
            cache[i].visible_liquid_level = level;
            cache[i].has_visible_liquid = level != 0.0;
        }
    }

    // Pass 3: waterfall fade — the full-height `rectangle.Height` column walk
    // (`LiquidRenderer.cs:252-286`). The inner cascade is bounded by
    // `Math.Min(rectangle.Height - n, WATERFALL_LENGTH[Type] + 1)` (`:262`),
    // i.e. `min(h - gy - 1, steps)` fade rows.
    for gx in 0..w {
        for gy in 0..h {
            let i = index(gx, gy);
            let c = cache[i];
            if c.has_visible_liquid && (!c.is_solid || c.is_half_brick) {
                let ty = c.liquid_type as usize;
                cache[i].opacity = 1.0;
                cache[i].visible_type = c.liquid_type;
                let steps = WATERFALL_LENGTH[ty];
                let drop = 1.0 / (steps + 1) as f32;
                let mut fade = 1.0f32;
                for k in 1..=steps.min(h - gy - 1) {
                    fade -= drop;
                    let j = i + k as usize;
                    if cache[j].is_solid {
                        break;
                    }
                    cache[j].visible_liquid_level = cache[j]
                        .visible_liquid_level
                        .max(c.visible_liquid_level * fade);
                    cache[j].opacity = fade;
                    cache[j].visible_type = c.liquid_type;
                }
            }
            if c.is_solid && !c.is_half_brick {
                cache[i].visible_liquid_level = 1.0;
                cache[i].has_visible_liquid = false;
            } else {
                cache[i].has_visible_liquid = cache[i].visible_liquid_level != 0.0;
            }
        }
    }

    // Pass 4: edges and frame offset.
    for gx in CACHE_PADDING..w - CACHE_PADDING {
        for gy in CACHE_PADDING..h - CACHE_PADDING {
            let i = index(gx, gy);
            if !cache[i].has_visible_liquid {
                cache[i].has_left_edge = false;
                cache[i].has_right_edge = false;
                cache[i].has_top_edge = false;
                cache[i].has_bottom_edge = false;
                continue;
            }
            let above = cache[i - 1];
            let below = cache[i + 1];
            let left = cache[i - hs];
            let right = cache[i + hs];
            let level = cache[i].visible_liquid_level;
            let mut left_wall = 0.0f32;
            let mut right_wall = 1.0f32;
            let mut top_wall = 0.0f32;
            let mut bottom_wall = 1.0f32;
            if !above.has_visible_liquid {
                top_wall += below.visible_liquid_level * (1.0 - level);
            }
            if !below.has_visible_liquid && !below.is_solid && !below.is_half_brick {
                bottom_wall -= above.visible_liquid_level * (1.0 - level);
            }
            if !left.has_visible_liquid && !left.is_solid && !left.is_half_brick {
                left_wall += right.visible_liquid_level * (1.0 - level);
            }
            if !right.has_visible_liquid && !right.is_solid && !right.is_half_brick {
                right_wall -= left.visible_liquid_level * (1.0 - level);
            }
            cache[i].left_wall = left_wall;
            cache[i].right_wall = right_wall;
            cache[i].bottom_wall = bottom_wall;
            cache[i].top_wall = top_wall;
            cache[i].has_top_edge =
                (!above.has_visible_liquid && !above.is_solid) || top_wall != 0.0;
            cache[i].has_bottom_edge =
                (!below.has_visible_liquid && !below.is_solid) || bottom_wall != 1.0;
            cache[i].has_left_edge =
                (!left.has_visible_liquid && !left.is_solid) || left_wall != 0.0;
            cache[i].has_right_edge =
                (!right.has_visible_liquid && !right.is_solid) || right_wall != 1.0;

            let mut fx = 0i32;
            let mut fy = 0i32;
            if !cache[i].has_left_edge {
                if cache[i].has_right_edge {
                    fx += 32;
                } else {
                    fx += 16;
                }
            }
            if cache[i].has_left_edge && cache[i].has_right_edge {
                fx = 16;
                fy += 32;
                if cache[i].has_top_edge {
                    fy = 16;
                }
            } else if !cache[i].has_top_edge {
                if !cache[i].has_left_edge && !cache[i].has_right_edge {
                    fy += 48;
                } else {
                    fy += 16;
                }
            }
            let world_y = ry + gy;
            if fy == 16 && (cache[i].has_left_edge ^ cache[i].has_right_edge) && world_y % 2 == 0 {
                fy += 16;
            }
            cache[i].frame_x = fx;
            cache[i].frame_y = fy;
        }
    }

    // Pass 5: smooth the side walls against stacked neighbours.
    for gx in CACHE_PADDING..w - CACHE_PADDING {
        for gy in CACHE_PADDING..h - CACHE_PADDING {
            let i = index(gx, gy);
            if !cache[i].has_visible_liquid {
                continue;
            }
            let above = cache[i - 1];
            let below = cache[i + 1];
            let left = cache[i - hs];
            let right = cache[i + hs];
            cache[i].visible_left_wall = cache[i].left_wall;
            cache[i].visible_right_wall = cache[i].right_wall;
            cache[i].visible_top_wall = cache[i].top_wall;
            cache[i].visible_bottom_wall = cache[i].bottom_wall;
            if above.has_visible_liquid && below.has_visible_liquid {
                if cache[i].has_left_edge {
                    cache[i].visible_left_wall =
                        (cache[i].left_wall * 2.0 + above.left_wall + below.left_wall) * 0.25;
                }
                if cache[i].has_right_edge {
                    cache[i].visible_right_wall =
                        (cache[i].right_wall * 2.0 + above.right_wall + below.right_wall) * 0.25;
                }
            }
            if left.has_visible_liquid && right.has_visible_liquid {
                if cache[i].has_top_edge {
                    cache[i].visible_top_wall =
                        (cache[i].top_wall * 2.0 + left.top_wall + right.top_wall) * 0.25;
                }
                if cache[i].has_bottom_edge {
                    cache[i].visible_bottom_wall =
                        (cache[i].bottom_wall * 2.0 + left.bottom_wall + right.bottom_wall) * 0.25;
                }
            }
        }
    }

    // Pass 6: surface corner fixes.
    for gx in CACHE_PADDING..w - CACHE_PADDING {
        for gy in CACHE_PADDING..h - CACHE_PADDING {
            let i = index(gx, gy);
            if !cache[i].has_liquid {
                continue;
            }
            let below = cache[i + 1];
            let left = cache[i - hs];
            let right = cache[i + hs];
            if cache[i].has_top_edge
                && !cache[i].has_bottom_edge
                && (cache[i].has_left_edge ^ cache[i].has_right_edge)
            {
                if cache[i].has_right_edge {
                    cache[i].visible_right_wall = below.visible_right_wall;
                    cache[i].visible_top_wall = left.visible_top_wall;
                } else {
                    cache[i].visible_left_wall = below.visible_left_wall;
                    cache[i].visible_top_wall = right.visible_top_wall;
                }
            } else if below.frame_x == 16 && below.frame_y == 32 {
                if cache[i].visible_left_wall > 0.5 {
                    cache[i].visible_left_wall = 0.0;
                    cache[i].frame_x = 0;
                    cache[i].frame_y = 0;
                } else if cache[i].visible_right_wall < 0.5 {
                    cache[i].visible_right_wall = 1.0;
                    cache[i].frame_x = 32;
                    cache[i].frame_y = 0;
                }
            }
        }
    }

    // Pass 7: inner-corner frames.
    for gx in CACHE_PADDING..w - CACHE_PADDING {
        for gy in CACHE_PADDING..h - CACHE_PADDING {
            let i = index(gx, gy);
            if !cache[i].has_liquid
                || cache[i].has_bottom_edge
                || cache[i].has_left_edge
                || cache[i].has_top_edge
                || cache[i].has_right_edge
            {
                continue;
            }
            let above = cache[i - 1];
            let left = cache[i - hs];
            let right = cache[i + hs];
            if left.has_top_edge && above.has_left_edge {
                cache[i].frame_x = 4.max((16.0 - above.visible_left_wall * 16.0) as i32) - 4;
                cache[i].frame_y = 48 + 4.max((16.0 - left.visible_top_wall * 16.0) as i32) - 4;
                cache[i].visible_left_wall = 0.0;
                cache[i].visible_top_wall = 0.0;
                cache[i].visible_right_wall = 1.0;
                cache[i].visible_bottom_wall = 1.0;
            } else if right.has_top_edge && above.has_right_edge {
                cache[i].frame_x = 32 - 16.min((above.visible_right_wall * 16.0) as i32 - 4);
                cache[i].frame_y = 48 + 4.max((16.0 - right.visible_top_wall * 16.0) as i32) - 4;
                cache[i].visible_left_wall = 0.0;
                cache[i].visible_top_wall = 0.0;
                cache[i].visible_right_wall = 1.0;
                cache[i].visible_bottom_wall = 1.0;
            }
        }
    }

    // Final pass: the draw records.
    let mut out = Vec::with_capacity((draw_w * draw_h) as usize);
    for gx in CACHE_PADDING..w - CACHE_PADDING {
        for gy in CACHE_PADDING..h - CACHE_PADDING {
            let i = index(gx, gy);
            let c = cache[i];
            let left = c.visible_left_wall.min(0.75);
            let right = c.visible_right_wall.max(0.25);
            let top = c.visible_top_wall.min(0.75);
            let mut bottom = c.visible_bottom_wall.max(0.25);
            if c.is_half_brick && c.is_solid && bottom > 0.5 {
                bottom = 0.5;
            }
            let visible = c.has_visible_liquid
                && (c.has_wall || !c.is_half_brick || !c.has_liquid || c.liquid_level >= 1.0);
            let src_x = (16.0 - right * 16.0) as i32 + c.frame_x;
            let src_y = (16.0 - bottom * 16.0) as i32 + c.frame_y;
            let src_w = ((right - left) * 16.0).ceil() as i32;
            let src_h = ((bottom - top) * 16.0).ceil() as i32;
            let world_x = rx + gx;
            let world_y = ry + gy;
            let is_surface =
                c.frame_x == 16 && c.frame_y == 0 && world_y as f64 > world.world_surface - 40.0;
            out.push(LiquidDraw {
                x: world_x,
                y: world_y,
                src_x,
                src_y,
                src_w,
                src_h,
                offset_x: (left * 16.0).floor(),
                offset_y: (top * 16.0).floor(),
                is_surface,
                opacity: c.opacity,
                liquid_type: c.visible_type,
                has_wall: c.has_wall,
                visible,
                is_solid: c.is_solid,
                is_half_brick: c.is_half_brick,
                has_visible_liquid: c.has_visible_liquid,
            });
        }
    }
    // W4-f6 wiring — the lava-bubble cells (`LiquidRenderer.cs:560-585`):
    // the full padded rectangle, row-major (x outer, y inner), gated on
    // `VisibleType == 1 && HasVisibleLiquid`. The `Dust.lavaBubbles < 200`
    // gate + the two `Next` rolls are the caller's (the emitter).
    let mut bubbles = Vec::new();
    for gx in 0..w {
        for gy in 0..h {
            let c = cache[index(gx, gy)];
            if c.visible_type == 1 && c.has_visible_liquid {
                bubbles.push((rx + gx, ry + gy));
            }
        }
    }
    (out, bubbles)
    })
}

/// `LiquidRenderer.VISCOSITY_MASK` (`LiquidRenderer.cs:112`): the wave-mask
/// blue channel per visible type (water 0, lava 200, honey 240, shimmer 0,
/// the no-liquid slots 3/4 = 0).
pub const VISCOSITY_MASK: [u8; 5] = [0, 200, 240, 0, 0];

/// `LiquidRenderer.WAVE_MASK_STRENGTH` (`LiquidRenderer.cs:110`): allocated
/// `new byte[5]` and NEVER assigned anywhere in the decompile (full-tree
/// grep) — the R/G/A strength channels are all zero in 1.4.5.8.
pub const WAVE_MASK_STRENGTH: [u8; 5] = [0; 5];

/// One `_waveMask` cell (`InternalPrepareDraw`'s final-pass fill,
/// `LiquidRenderer.cs:530-534` for the visible arm / `:545-549` for the
/// no-visible-liquid arm): `R = G = strength >> 1`, `B` = viscosity,
/// `A` = strength. With the all-zero strength table only `B` carries data —
/// exactly what the `WaterShaderData` viscosity filter reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaveMaskCell {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// The `_waveMask` fill over the prepared records (`LiquidRenderer.cs:501-558`
/// — the draw-cache/wave-mask pass). `draws` is `build()`'s column-major
/// output for the exact area `[x0..=x1] x [y0..=y1]`; the mask is the same
/// shape, indexed `(x - x0) * height + (y - y0)` — the layout
/// `SetWaveMaskData` uploads transposed (`:867`: a `Height x Width` texture).
/// Cells with `has_visible_liquid` take their `VisibleType`'s row; the rest
/// take slot 3 (solid/half-brick) or 4 (open) — both rows are byte-identical
/// (`VISCOSITY_MASK[3] == [4] == 0`, strength all-zero). The above-copy
/// (`:535-539`: a visible cell copies its mask into a non-visible, non-solid,
/// non-half-brick neighbour above) runs in the same column-major order, so
/// it reads the neighbour's already-final cell, exactly like the C# walk.
pub fn wave_mask(draws: &[LiquidDraw], width: usize, height: usize) -> Vec<WaveMaskCell> {
    let mut out = vec![WaveMaskCell::default(); width * height];
    let fill = |c: &mut WaveMaskCell, slot: usize| {
        let b = WAVE_MASK_STRENGTH[slot];
        c.r = b >> 1;
        c.g = b >> 1;
        c.b = VISCOSITY_MASK[slot];
        c.a = b;
    };
    debug_assert_eq!(draws.len(), width * height, "build()'s exact-area output");
    for (i, d) in draws.iter().enumerate() {
        // The fill gate is `HasVisibleLiquid` (`:513`), not `IsVisible`.
        let slot = if d.has_visible_liquid {
            d.liquid_type as usize
        } else if d.is_solid || d.is_half_brick {
            3
        } else {
            4
        };
        fill(&mut out[i], slot.min(4));
        // `num19 != 2` — the copy never reaches above the area's first row
        // (column-major layout: i % height == 0 is the top row).
        if d.has_visible_liquid && i % height != 0 {
            let up = &draws[i - 1];
            if !up.has_visible_liquid && !up.is_solid && !up.is_half_brick {
                out[i - 1] = out[i];
            }
        }
    }
    out
}

/// `LiquidRenderer.HasFullWater` (`LiquidRenderer.cs:810-824`) over the
/// prepared records: a cell covered by a visible NON-surface liquid record
/// is "full water" (the background-coverage probe `Main.DrawBlack`'s
/// `:58008` run-break reads). Shimmer (`Type == 3`) is moved to
/// `_drawCacheForShimmer` with `IsVisible = false` left in `_drawCache`
/// (`:596-607`), so a visible shimmer cell answers `false` here. NOTE: the
/// `Main.DrawBlack` pass itself
/// early-returns under `TileDrawingBase.DrawOwnBlacks` (static ctor
/// `TileDrawingBase.cs:54` sets it true; the only writer is the dev
/// `TimeLogger.ABTestFlag`, `TimeLogger.cs:443-453/:712`) — the port's merged
/// wall+black path in `render/tiles.rs` IS that default path, so this query
/// has no runtime consumer yet; it is ported for the surface's completeness.
///
/// The C# reads the FLAT `_drawCache` index `(x-drawArea.X) * drawArea.Height
/// + (y-drawArea.Y)` (`:814`), not a 2-D area test: a one-row/column band
/// outside the draw area therefore still lands inside the array and answers
/// from a different in-area record (or the unwritten sentinel at
/// `drawArea.Width*drawArea.Height`, which is invisible → `false`). Only an
/// index outside `_drawCache.Length` returns `true`; the array is allocated
/// at least `drawArea.Width*drawArea.Height + 1` and only grows (`:169-171`),
/// so the port models it at the current area's size (no stale larger-frame
/// tail). ACCEPTED DEVIATION (audit-4 p02290): C# keeps the grown buffer
/// across frames, so after a larger previous area `HasFullWater` can read
/// stale records at indices `>=` the current `Width*Height`; the port's
/// stateless query answers the unwritten sentinel `false` at index
/// `Width*Height` and the out-of-cache `true` above it (recorded in
/// docs/ANALYSIS.md; witness `has_full_water_models_the_cache_at_the_current_area_size`).
/// `draws` is `build()`'s column-major output for the exact area, i.e.
/// the `_drawCache[0..Width*Height]` window.
pub fn has_full_water(
    draws: &[LiquidDraw],
    x: i32,
    y: i32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> bool {
    let width = i64::from(x1) - i64::from(x0) + 1;
    let height = i64::from(y1) - i64::from(y0) + 1;
    // C#'s `int` arithmetic is unchecked; widen so extreme coords cannot
    // panic a debug build (the live indices stay far below either bound).
    let num = (i64::from(x) - i64::from(x0)) * height + (i64::from(y) - i64::from(y0));
    let len = width * height + 1;
    if num >= 0 && num < len {
        // `_drawCache[num].IsVisible` → `!IsSurfaceLiquid`; the sentinel
        // index `Width*Height` (`:169-171`) is unwritten, i.e. invisible. The
        // shimmer transfer clears `IsVisible` on the `_drawCache` copy
        // (`:596-607`), so `Type == 3` never answers full water.
        matches!(
            draws.get(num as usize),
            Some(d) if d.visible && !d.is_surface && d.liquid_type != 3
        )
    } else {
        true
    }
}

/// `LiquidRenderer.Update` (`LiquidRenderer.cs:826-843`): the wind-driven
/// liquid animation clock. `_frameState += (wind*25 ± 6) * dt` (the +6 arm
/// at `num >= 0`, the -6 arm below), `_waterfallFrameState += 0.5 * dt`;
/// a negative frame state wraps +16, then both wrap %16 and the integer
/// frames are `(int)` truncations. `FocusHelper.PauseLiquidRenderer` (the
/// `!GameplayActive` pause: unfocused window or `Main.gamePaused`, `:828`)
/// wraps the whole body: the caller (`app/frame/draw.rs`) gates this call on
/// `window_focused && !game_paused` and keeps the previous integer frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct LiquidAnimClock {
    pub frame_state: f32,
    pub waterfall_frame_state: f32,
}

impl LiquidAnimClock {
    /// One `Update(gameTime)` step. Returns `(animationFrame,
    /// waterfallAnimationFrame)` — the two `DrawNormalLiquids` source-row
    /// drivers (`:636/:640`).
    pub fn update(&mut self, dt: f32, wind_speed_current: f32) -> (i32, i32) {
        let num = wind_speed_current * 25.0;
        self.frame_state += if num >= 0.0 { num + 6.0 } else { num - 6.0 } * dt;
        self.waterfall_frame_state += 0.5 * dt;
        if self.frame_state < 0.0 {
            self.frame_state += 16.0;
        }
        self.frame_state %= 16.0;
        self.waterfall_frame_state %= 16.0;
        (self.frame_state as i32, self.waterfall_frame_state as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{FLAG_ACTIVE, LiquidKind};

    fn block(x: i32, y: i32) -> World {
        let mut w = World::new("liquid-draw".into(), x + 20, y + 20);
        w.world_surface = 4.0;
        w
    }

    fn set(w: &mut World, x: i32, y: i32, kind: u16, liquid: u8) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            liquid,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
    }

    fn set_water(w: &mut World, x: i32, y: i32) {
        let i = w.index(x, y);
        w.tiles[i].liquid = 255;
    }

    #[test]
    fn open_surface_uses_the_still_frame() {
        let mut w = block(10, 10);
        for x in 0..10 {
            set(&mut w, x, 6, 1, 0);
            for y in 3..6 {
                set_water(&mut w, x, y);
            }
        }
        // Pass 3's full-height walk (`LiquidRenderer.cs:252-255`) reaches the
        // surface row as a source, so it takes Opacity = 1.
        let out = build(&w, 2, 2, 8, 13);
        let surface: Vec<_> = out.iter().filter(|d| d.y == 3 && d.visible).collect();
        assert!(!surface.is_empty());
        // The open-water middle tiles use the still surface frame ...
        let middle = surface
            .iter()
            .find(|d| d.x == 5)
            .expect("middle surface tile");
        assert!(middle.is_surface, "open surface tile must use frame 1280");
        assert_eq!((middle.src_x, middle.src_y), (16, 0));
        assert_eq!(middle.opacity, 1.0);
        // ... while the shore corner next to the air keeps its edge frame.
        let shore = surface.iter().find(|d| d.x == 2).expect("shore tile");
        assert!(!shore.is_surface);
        assert_eq!(shore.src_x, 0);
    }

    #[test]
    fn interior_water_is_opaque_and_full() {
        let mut w = block(10, 12);
        for x in 0..10 {
            set(&mut w, x, 10, 1, 0);
            for y in 3..10 {
                set_water(&mut w, x, y);
            }
        }
        // Pass 3's full-height walk reaches row 6 as a source.
        let out = build(&w, 2, 2, 8, 16);
        let mid = out
            .iter()
            .find(|d| d.x == 5 && d.y == 6 && d.visible)
            .expect("interior water");
        assert!(!mid.is_surface);
        assert_eq!((mid.src_x, mid.src_y), (16, 48));
        assert_eq!((mid.src_w, mid.src_h), (16, 16));
        assert_eq!(mid.opacity, 1.0);
    }

    #[test]
    fn shore_tile_uses_the_left_edge_frame() {
        let mut w = block(10, 10);
        for x in 0..10 {
            set(&mut w, x, 6, 1, 0);
        }
        // Water starts at column 2; columns 0-1 are open air, so column 2 is the shore.
        for x in 2..10 {
            for y in 3..6 {
                set_water(&mut w, x, y);
            }
        }
        let out = build(&w, 0, 2, 8, 5);
        let shore = out
            .iter()
            .find(|d| d.x == 2 && d.y == 4 && d.visible)
            .expect("shore water");
        assert_eq!(shore.src_x, 0, "left edge frame lives in column 0");
        assert!((0.0..16.0).contains(&shore.offset_x));
        assert!(shore.src_w > 0 && shore.src_h > 0);
        assert!(!shore.is_surface);
    }

    /// W4-g47 retire — the wave-mask fill (`LiquidRenderer.cs:530-534` /
    /// `:545-549`): only the viscosity blue channel carries data (the
    /// strength table is all-zero, `:110`); lava 200, honey 240,
    /// water/shimmer/empty 0; the above-copy (`:535-539`) paints an open
    /// non-visible neighbour. Written, NOT run (code-only mode).
    #[test]
    fn the_wave_mask_carries_only_the_viscosity_channel() {
        let rec = |x: i32, y: i32, ty: u8, visible: bool| LiquidDraw {
            x,
            y,
            src_x: 0,
            src_y: 0,
            src_w: 16,
            src_h: 16,
            offset_x: 0.0,
            offset_y: 0.0,
            is_surface: false,
            opacity: 1.0,
            liquid_type: ty,
            has_wall: false,
            visible,
            is_solid: false,
            is_half_brick: false,
            has_visible_liquid: visible,
        };
        // Column-major, area (0,0)-(1,3): column 0 rows 0..3, column 1 rows 0..3.
        let mut draws = vec![
            rec(0, 0, 0, false), // open above the lava -> the copy target
            rec(0, 1, 1, true),  // lava
            rec(0, 2, 2, true),  // honey
            rec(0, 3, 3, true),  // shimmer
            rec(1, 0, 0, false), // solid cell -> slot 3, no copy over it
            rec(1, 1, 0, true),  // water below the solid
            rec(1, 2, 0, false),
            rec(1, 3, 0, false),
        ];
        draws[4].is_solid = true;
        let mask = wave_mask(&draws, 2, 4);
        assert_eq!(mask[1].b, 200, "lava viscosity");
        assert_eq!(mask[2].b, 240, "honey viscosity");
        assert_eq!(mask[3].b, 0, "shimmer viscosity");
        assert_eq!(mask[5].b, 0, "water viscosity");
        assert_eq!(mask[0].b, 200, "the open cell above the lava got the copy");
        assert_eq!(mask[4], WaveMaskCell::default(), "the solid above water: no copy");
        for c in &mask {
            assert_eq!((c.r, c.g, c.a), (0, 0, 0), "the strength channels are zero");
        }
    }

    /// W4-g47 retire — `HasFullWater` (`LiquidRenderer.cs:810-824`): a
    /// visible non-surface record answers true, a surface/invisible record
    /// false, out-of-area true (the C#'s out-of-cache arm); shimmer
    /// (`Type == 3`) is `IsVisible = false` in `_drawCache` (`:596-607`).
    #[test]
    fn has_full_water_reads_the_visible_non_surface_records() {
        let mut w = block(10, 12);
        for x in 0..10 {
            set(&mut w, x, 10, 1, 0);
            for y in 3..10 {
                set_water(&mut w, x, y);
            }
        }
        let out = build(&w, 2, 2, 8, 8);
        // Interior water (5,6) is visible + non-surface (the interior
        // witness above) -> full water.
        assert!(has_full_water(&out, 5, 6, 2, 2, 8, 8));
        // Out of the draw area -> the C# out-of-cache true.
        assert!(has_full_water(&out, 50, 50, 2, 2, 8, 8));
        // The surface row of the open pool is NOT full water.
        let mut w2 = block(10, 10);
        for x in 0..10 {
            set(&mut w2, x, 6, 1, 0);
            for y in 3..6 {
                set_water(&mut w2, x, y);
            }
        }
        let out2 = build(&w2, 2, 2, 8, 6);
        assert!(
            !has_full_water(&out2, 5, 3, 2, 2, 8, 6),
            "the open surface row answers false"
        );
        // A dry in-area cell has no record entry -> the C# cache default
        // (IsVisible false) answers false; the port's find() misses and
        // returns the out-of-cache true ONLY outside the area — inside,
        // build() emits a record for every cell, so the miss cannot happen.
        let dry = build(&World::new("dry".into(), 30, 30), 2, 2, 8, 8);
        assert!(!has_full_water(&dry, 5, 5, 2, 2, 8, 8), "dry cell: not visible");
        // Shimmer (`Type == 3`) is a visible non-surface record in `build`,
        // but C# moves it to `_drawCacheForShimmer` and clears `IsVisible`
        // (`LiquidRenderer.cs:596-607`), so HasFullWater answers false.
        let mut w3 = block(10, 12);
        for x in 0..10 {
            set(&mut w3, x, 10, 1, 0);
            for y in 3..10 {
                let i = w3.index(x, y);
                w3.tiles[i].liquid = 255;
                w3.tiles[i].set_liquid_kind(LiquidKind::Shimmer);
            }
        }
        let out3 = build(&w3, 2, 2, 8, 8);
        let shimmer = out3
            .iter()
            .find(|d| d.x == 5 && d.y == 6)
            .expect("interior shimmer record");
        assert!(
            shimmer.visible && !shimmer.is_surface && shimmer.liquid_type == 3,
            "precondition: visible non-surface shimmer"
        );
        assert!(
            !has_full_water(&out3, 5, 6, 2, 2, 8, 8),
            "shimmer is not full water"
        );
    }

    /// Audit-4 p02290 (c28467-c28470, accepted deviation): C#'s `_drawCache`
    /// is grow-only (`LiquidRenderer.cs:169-171`, never shrunk or cleared),
    /// so after a frame with a larger draw area `HasFullWater` (:815-823)
    /// reads stale records at indices `>=` the current `Width*Height`; the
    /// port models the cache at the current area's size
    /// (`len = Width*Height + 1`): the sentinel index `Width*Height` is the
    /// unwritten `false`, everything above is the out-of-cache `true`.
    #[test]
    fn has_full_water_models_the_cache_at_the_current_area_size() {
        let mut w = block(10, 12);
        for x in 0..10 {
            set(&mut w, x, 10, 1, 0);
            for y in 3..10 {
                set_water(&mut w, x, y);
            }
        }
        // A large window first (as C# would have grown `_drawCache` for it),
        // then a smaller one: the port keeps no stale tail.
        let big = build(&w, 2, 2, 12, 12);
        let small = build(&w, 2, 2, 8, 8); // 7x7, W*H = 49, len = 50
        assert!(has_full_water(&small, 5, 6, 2, 2, 8, 8), "in-area water");
        assert!(
            !has_full_water(&small, 9, 2, 2, 2, 8, 8),
            "sentinel index W*H=49: unwritten -> invisible -> false"
        );
        assert!(
            has_full_water(&small, 10, 2, 2, 2, 8, 8),
            "index 56 >= 50: out-of-cache true (no stale larger-frame record)"
        );
        // The same coordinate is in-area for the larger window.
        assert!(has_full_water(&big, 9, 6, 2, 2, 12, 12), "big-window water");
    }

    /// W4-g47 retire — the wind-driven animation clock
    /// (`LiquidRenderer.cs:826-843`): calm air advances 6 frames/s, a full
    /// storm 31+6=37 (speed 1.24 -> num 31), a negative wind reverses below
    /// -0.24; the waterfall clock stays wind-independent at 0.5/s; both
    /// wrap at 16 and the negative frame state wraps +16 first.
    #[test]
    fn the_liquid_clock_is_wind_driven_and_wraps_at_sixteen() {
        let mut calm = LiquidAnimClock::default();
        // 1 s of calm air: 6 frames, waterfall 0.
        assert_eq!(calm.update(1.0, 0.0), (6, 0));
        // 2 more seconds: 18 -> %16 = 2; waterfall 1.5 -> 1.
        assert_eq!(calm.update(2.0, 0.0), (2, 1));
        // A full east storm: num = 1.24*25 = 31 -> +37/s.
        let mut storm = LiquidAnimClock::default();
        assert_eq!(storm.update(1.0, 1.24), (37 % 16, 0));
        // A west wind below -0.24 reverses: num = -0.5*25 = -12.5 -> -18.5/s;
        // from 0 the state goes negative and wraps +16: -18.5 + 16 = -2.5,
        // still negative — the C# adds 16 ONCE then %16 keeps the sign
        // (C# % keeps the dividend's sign): -2.5 % 16 = -2.5, (int) = -2.
        let mut west = LiquidAnimClock::default();
        let (f, _) = west.update(1.0, -0.5);
        assert_eq!(f, -2, "the C# single +16 wrap keeps a negative remainder");
        // The waterfall clock ignores wind entirely.
        let mut wf = LiquidAnimClock::default();
        let (_, a) = wf.update(4.0, 1.24);
        let (_, b) = wf.update(4.0, -1.24);
        assert_eq!((a, b), (2, 4), "0.5 frames/s regardless of wind");
    }

    /// W4-f6 WIRING — the bubble-cell pass: `build_with_bubbles` returns the
    /// SAME draw records as `build` (the extra pass only reads the cache),
    /// and collects the visible-lava cells of the FULL padded rectangle.
    #[test]
    fn w4_f6_bubble_cells_match_build_and_collect_lava() {
        let mut w = block(10, 10);
        // A lava pool: floor at y6, lava y3..6 with the lava flag.
        for x in 0..10 {
            set(&mut w, x, 6, 1, 0);
            for y in 3..6 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
                w.tiles[i].flags |= crate::tile::FLAG_LIQUID_LAVA;
            }
        }
        let plain = build(&w, 0, 2, 8, 16); // tall enough to keep the pool in-area
        let (recs, bubbles) = build_with_bubbles(&w, 0, 2, 8, 16);
        assert_eq!(recs.len(), plain.len(), "the records are unchanged");
        for (a, b) in recs.iter().zip(plain.iter()) {
            assert_eq!((a.x, a.y, a.src_x, a.src_y, a.visible), (b.x, b.y, b.src_x, b.src_y, b.visible));
        }
        assert!(!bubbles.is_empty(), "the lava pool yields bubble cells");
        // Every cell is a visible-lava tile; the padded rect extends 2 beyond
        // the draw area (x -2..10, y 0..18), so cells outside 0..8/2..16
        // would appear if any held lava.
        assert!(bubbles.iter().all(|&(x, y)| {
            let t = w.tile(x, y);
            t.is_some_and(|t| t.liquid > 0 && t.liquid_kind() == LiquidKind::Lava)
        }));
        // A water-only pool yields no bubble cells.
        let mut ww = block(10, 10);
        for x in 0..10 {
            set(&mut ww, x, 6, 1, 0);
            for y in 3..6 {
                set_water(&mut ww, x, y);
            }
        }
        let (_, wb) = build_with_bubbles(&ww, 0, 2, 8, 16);
        assert!(wb.is_empty(), "water is VisibleType 0, not lava");
    }

    /// AUDIT-5 C0644 — the internal `_cache` buffer persists across frames
    /// (grown, not reallocated) and is zero-filled per call, so a smaller
    /// frame after a larger one produces exactly the fresh-cache records.
    #[test]
    fn a5_c0644_liquid_cache_buffer_is_reused_across_frames() {
        let mut w = block(10, 12);
        for x in 0..10 {
            set(&mut w, x, 10, 1, 0);
            for y in 3..10 {
                set_water(&mut w, x, y);
            }
        }
        let same_records = |a: &[LiquidDraw], b: &[LiquidDraw]| {
            a.len() == b.len()
                && a.iter().zip(b.iter()).all(|(x, y)| {
                    (
                        x.x,
                        x.y,
                        x.src_x,
                        x.src_y,
                        x.src_w,
                        x.src_h,
                        x.offset_x,
                        x.offset_y,
                        x.opacity,
                        x.visible,
                        x.liquid_type,
                        x.is_surface,
                    ) == (
                        y.x,
                        y.y,
                        y.src_x,
                        y.src_y,
                        y.src_w,
                        y.src_h,
                        y.offset_x,
                        y.offset_y,
                        y.opacity,
                        y.visible,
                        y.liquid_type,
                        y.is_surface,
                    )
                })
        };
        // Start from a cleared cache so this test owns the first growth.
        LIQUID_CACHE.with(|c| c.borrow_mut().clear());
        LIQUID_CACHE_GROWS.with(|g| g.set(0));
        let (a, ab) = build_with_bubbles(&w, 2, 2, 12, 12);
        let grows = LIQUID_CACHE_GROWS.with(|g| g.get());
        assert_eq!(grows, 1, "the first frame grows the persistent cache");
        let (b, bb) = build_with_bubbles(&w, 2, 2, 12, 12);
        assert_eq!(
            LIQUID_CACHE_GROWS.with(|g| g.get()),
            grows,
            "the next frame of the same size reuses the buffer"
        );
        assert!(same_records(&a, &b));
        assert_eq!(ab, bb);
        // Larger frame, then a smaller one: reuse, and no stale cells leak.
        let _ = build_with_bubbles(&w, 0, 0, 12, 12);
        let cached_len = LIQUID_CACHE.with(|c| c.borrow().len());
        let (small, small_b) = build_with_bubbles(&w, 2, 2, 6, 6);
        assert_eq!(
            LIQUID_CACHE.with(|c| c.borrow().len()),
            cached_len,
            "the smaller frame reuses the grown buffer and does not shrink it"
        );
        LIQUID_CACHE.with(|c| c.borrow_mut().clear());
        let (fresh, fresh_b) = build_with_bubbles(&w, 2, 2, 6, 6);
        assert!(same_records(&small, &fresh), "zero-filled reused cache matches fresh allocation");
        assert_eq!(small_b, fresh_b);
    }

    /// C1-6 (`WorldGen.cs:70745-70770`): `SolidOrSlopedTile` closes with
    /// `return !tile.inActive()` — an actuated solid is not solid for the
    /// liquid pass.
    #[test]
    fn c1_6_an_actuated_solid_is_not_solid_for_liquids() {
        let mut w = block(10, 10);
        let i = w.index(5, 5);
        w.tiles[i] = Tile {
            kind: 1,
            liquid: 255,
            flags: FLAG_ACTIVE | crate::tile::FLAG_INACTIVE,
            ..Default::default()
        };
        let out = build(&w, 4, 4, 6, 6);
        let d = out
            .iter()
            .find(|d| d.x == 5 && d.y == 5)
            .expect("the actuated-solid record");
        assert!(!d.is_solid, "FLAG_INACTIVE voids the solidity");
    }

    /// C1-7 (`LiquidRenderer.cs:204-207`): a half-brick with no liquid of its
    /// own inherits the `Type` of the cell above.
    #[test]
    fn c1_7_a_half_brick_without_liquid_inherits_the_above_type() {
        let mut w = block(10, 10);
        let ai = w.index(5, 0);
        w.tiles[ai] = Tile {
            kind: 0,
            liquid: 200,
            flags: FLAG_ACTIVE | crate::tile::FLAG_LIQUID_LAVA,
            ..Default::default()
        };
        let bi = w.index(5, 1);
        w.tiles[bi] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK,
            ..Default::default()
        };
        // A tall-enough draw area that pass 3 reaches the half-brick row
        // (`draw_h >= 10`, target row inside the top `draw_h - 8` rows).
        let out = build(&w, 0, 0, 5, 9);
        let d = out
            .iter()
            .find(|d| d.x == 5 && d.y == 1)
            .expect("the half-brick record");
        assert_eq!(d.liquid_type, 1, "the half-brick took the lava Type");
    }

    /// F056 / c3084 (`LiquidRenderer.cs:252-286`): pass 3 iterates the FULL
    /// `rectangle.Height` (`for (int n = 0; n < rectangle.Height; n++)`,
    /// `:254`), so every row — including the draw area's bottom rows — gets
    /// the `Opacity = 1` / `VisibleType` / `HasVisibleLiquid` update. Only the
    /// inner fade cascade is capped: `num5 = Math.Min(rectangle.Height - n,
    /// WATERFALL_LENGTH[Type] + 1)` (`:262`). The old port stopped 10 padded
    /// rows up and skipped the bottom EIGHT draw-area rows.
    #[test]
    fn c1_8_the_bottom_rows_run_pass_three_with_a_capped_fade() {
        let mut w = block(10, 10);
        // Only the bottom row of the 7-row draw area holds liquid.
        set_water(&mut w, 2, 6);
        let out = build(&w, 0, 0, 5, 6);
        let d = out
            .iter()
            .find(|d| d.x == 2 && d.y == 6)
            .expect("the bottom water record");
        assert_eq!(d.opacity, 1.0, "the bottom row gets the base Opacity = 1");
        assert_eq!(d.liquid_type, 0, "the bottom row's VisibleType is its Type");
        assert!(d.has_visible_liquid, "the bottom row stays visible");
        assert!(d.visible, "the bottom water record is visible");
        assert_eq!(out.len(), 6 * 7, "exactly the draw area's records");
        // A source one row above the bottom fades the row below without
        // running past the rectangle's bottom (the `Math.Min` cap).
        let mut w2 = block(10, 10);
        set_water(&mut w2, 3, 5);
        let out2 = build(&w2, 0, 0, 5, 6);
        let src = out2
            .iter()
            .find(|d| d.x == 3 && d.y == 5)
            .expect("the source record");
        let below = out2
            .iter()
            .find(|d| d.x == 3 && d.y == 6)
            .expect("the fade target");
        assert_eq!(src.opacity, 1.0);
        assert!(
            (below.opacity - 10.0 / 11.0).abs() < 1e-6,
            "the row below takes the first water fade step ({})",
            below.opacity
        );
        assert!(below.has_visible_liquid, "the fade target becomes visible");
    }
}
