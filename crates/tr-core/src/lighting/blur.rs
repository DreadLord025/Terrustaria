//! The directional blur that spreads the seeded light, plus the tile-medium
//! classification (`TileLightScanner.GetTileMask`) it decays through.

use rayon::prelude::*;

use super::LightMap;
use crate::tile::*;
use crate::tile_light::{light_blocked, FastRandom};
use crate::tiledata as td;
use crate::world::World;

/// Edge rows/columns that are not blurred (`LightingEngine.NON_VISIBLE_PADDING`).
///
/// `LightMap.cs` keeps this as a fixed 18 (`LightMap.NonVisiblePadding`, set by
/// `LightingEngine`); the Rust blur must not shrink it by map size (S1-G-10).
const NON_VISIBLE_PADDING: i32 = 18;

/// Light carried through a tile; matches `LightMaskMode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mask {
    Air,
    Solid,
    CrackedBricks,
    Water,
    Honey,
}

impl Mask {
    #[inline]
    fn decay(self) -> [f32; 3] {
        match self {
            Mask::Air => [0.91; 3],
            Mask::Solid => [0.56; 3],
            Mask::CrackedBricks => [0.8; 3],
            // `LightDecayThroughWater` for the default water style.
            Mask::Water => [0.88 * 0.91, 0.96 * 0.91, 1.015 * 0.91],
            Mask::Honey => [0.75 * 0.91, 0.7 * 0.91, 0.6 * 0.91],
        }
    }
}

/// `LightMap.Blur` (`LightMap.cs:86-91`): two blur passes, then advance the
/// map's random seed once. The water-jitter reads `WithModifier(i).Next(98,100)`
/// from the current seed (S1-A-6), so the base seed must stay fixed across both
/// passes and advance only after them.
pub(super) fn blur(map: &mut LightMap, parallel: bool) {
    blur_pass(map, parallel);
    blur_pass(map, parallel);
    map.blur_rng.next_seed_in_place();
}

fn blur_pass(map: &mut LightMap, parallel: bool) {
    // `LightMap.cs:99-108`: the pad is the fixed `NonVisiblePadding` (18);
    // `BlurLine`'s loop is range-guarded (`i != endIndex + stride`), so
    // tiny test maps simply yield a non-positive span and no sweep (S1-G-10).
    let (w, h, pad) = (map.w, map.h, NON_VISIBLE_PADDING);
    let wu = w as usize;
    let rng = &map.blur_rng;

    for x in 0..w {
        // top -> bottom, then bottom -> top (stopping at the padding).
        blur_line_v(&mut map.colors, &map.mask, wu, x, 0, 1, h - pad, rng);
        blur_line_v(&mut map.colors, &map.mask, wu, x, h - 1, -1, h - pad, rng);
    }
    let count = w - pad;
    if parallel {
        map.colors
            .par_chunks_mut(wu)
            .zip(map.mask.par_chunks(wu))
            .enumerate()
            .for_each(|(ly, (colors, mask))| {
                let base = ly * wu;
                blur_line_h(colors, mask, base, 0, 1, count, rng);
                blur_line_h(colors, mask, base, w - 1, -1, count, rng);
            });
    } else {
        for (ly, (colors, mask)) in map
            .colors
            .chunks_mut(wu)
            .zip(map.mask.chunks(wu))
            .enumerate()
        {
            let base = ly * wu;
            blur_line_h(colors, mask, base, 0, 1, count, rng);
            blur_line_h(colors, mask, base, w - 1, -1, count, rng);
        }
    }
}

/// `LightMap.cs:219`: water cells jitter by `_random.WithModifier((ulong)i).Next(98, 100) / 100f` (S1-A-6).
#[inline]
pub(super) fn water_jitter(rng: &FastRandom, i: usize) -> f32 {
    rng.with_modifier_u64(i as u64).next_range(98, 100) as f32 / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_visible_padding_is_fixed_18_s1_g_10() {
        // `LightMap.cs:99-108`: `NonVisiblePadding` is a fixed 18 (set by
        // `LightingEngine`), not `min(map, map/3)`. On a 30-tile map the old
        // `/3` clamp would yield 10; the fixed pad must keep the horizontal
        // sweep span at `w - 18` (12) so the rightward pass starts at 0 and
        // ends at index 11, not 19.
        assert_eq!(NON_VISIBLE_PADDING, 18);
        let w = 30i32;
        let h = 30i32;
        let pad = NON_VISIBLE_PADDING;
        assert_eq!(w - pad, 12, "horizontal sweep count must use the fixed pad");
        assert_eq!(h - pad, 12, "vertical sweep count must use the fixed pad");
        // Tiny maps: `BlurLine`'s range-guarded loop produces a non-positive
        // span, so the blur is a no-op rather than an underflow/panic.
        let mut map = LightMap::new();
        map.w = 20;
        map.h = 20;
        map.colors = vec![[0.0; 3]; 400];
        map.mask = vec![Mask::Air; 400];
        blur(&mut map, false);
    }
}

/// One vertical sweep through column `x`, carrying the brightest light seen so far
/// and decaying it by the tile's opacity (`LightMap.BlurLine`).
fn blur_line_v(
    colors: &mut [[f32; 3]],
    mask: &[Mask],
    w: usize,
    x: i32,
    y0: i32,
    dy: i32,
    count: i32,
    rng: &FastRandom,
) {
    let mut carried = [0.0f32; 3];
    let mut done = [false; 3];
    for k in 0..count.max(0) {
        let y = y0 + dy * k;
        let i = y as usize * w + x as usize;
        let m = mask[i];
        let decay = m.decay();
        let jitter = if m == Mask::Water {
            water_jitter(rng, i)
        } else {
            1.0
        };
        let color = &mut colors[i];
        for c in 0..3 {
            if carried[c] < color[c] {
                carried[c] = color[c];
                done[c] = false;
            } else if !done[c] {
                if carried[c] < 0.0185 {
                    done[c] = true;
                } else {
                    color[c] = carried[c];
                }
            }
        }
        if done[0] && done[1] && done[2] {
            continue;
        }
        for c in 0..3 {
            if !done[c] {
                carried[c] *= decay[c] * jitter;
            }
        }
    }
}

/// One horizontal sweep through a single row slice. `base` is the global index of
/// `colors[0]` in the full light map, so the water jitter matches the sequential
/// implementation (S1-A-6: `WithModifier(i).Next(98,100)`, `LightMap.cs:219`).
fn blur_line_h(
    colors: &mut [[f32; 3]],
    mask: &[Mask],
    base: usize,
    x0: i32,
    dx: i32,
    count: i32,
    rng: &FastRandom,
) {
    let mut carried = [0.0f32; 3];
    let mut done = [false; 3];
    for k in 0..count.max(0) {
        let lx = (x0 + dx * k).max(0) as usize;
        let i = base + lx;
        let m = mask[lx];
        let decay = m.decay();
        let jitter = if m == Mask::Water {
            water_jitter(rng, i)
        } else {
            1.0
        };
        let color = &mut colors[lx];
        for c in 0..3 {
            if carried[c] < color[c] {
                carried[c] = color[c];
                done[c] = false;
            } else if !done[c] {
                if carried[c] < 0.0185 {
                    done[c] = true;
                } else {
                    color[c] = carried[c];
                }
            }
        }
        if done[0] && done[1] && done[2] {
            continue;
        }
        for c in 0..3 {
            if !done[c] {
                carried[c] *= decay[c] * jitter;
            }
        }
    }
}

/// Top of the column's medium: the first liquid cell or the first
/// light-blocking tile, whichever is higher. Seeding stops there, so a lakebed
/// under water is lit by the attenuated light coming through the water instead
/// of a direct sky seed.
///
/// BUG-28: the cutoff must be the first **light-blocking** tile, not the first
/// *solid* one (`column_surface`). `TileLightScanner.LightIsBlocked` +
/// `GetTileMask` (`TileLightScanner.cs:66-85`, `:151-162`) treat a solid tile
/// whose `Main.tileBlockLight` bit is clear as air, and `ApplySurfaceLight`
/// (`:3131-3168`) seeds the sun on every tile above it. Cloud blocks (189) and
/// glass (54) are solid but non-blocking (`Main.cs:8403` clears
/// `tileNoSunLight[189]`), so cutting the column at their row made everything
/// below a sky island / cloud bank black. The `column_surface` fast path is
/// kept for the normal case — only a non-blocking solid continues the walk, so
/// ordinary scenes keep the exact same cutoff (and light bytes).
pub(super) fn surface_cutoff(world: &World, x: i32, draw_invisible: bool) -> i32 {
    if x < 0 || x >= world.width {
        return 0;
    }
    let first_solid = world
        .column_surface
        .get(x as usize)
        .copied()
        .unwrap_or(world.world_surface as i32);
    let first_solid = first_solid.max(0);
    for y in 0..first_solid {
        if world.tile(x, y).is_some_and(|t| t.liquid > 0) {
            return y;
        }
    }
    // The first solid may be a non-blocking one (cloud 189 / glass 54); the
    // sun only stops at the first tile the mask classifies Solid.
    let mut y = first_solid;
    while y < world.height {
        let Some(t) = world.tile(x, y) else {
            break;
        };
        if t.active()
            && light_blocked(t, world.invisible_block(x, y), draw_invisible)
            && t.kind != 131
            && !t.inactive()
            && t.slope() == 0
        {
            return y;
        }
        y += 1;
    }
    first_solid
}

/// `TileLightScanner.GetTileMask` — `LightIsBlocked` inside it consumes the
/// tile's `invisibleBlock` bit (`TileLightScanner.cs:66-75,151-162`).
pub(super) fn mask_of(
    tile: &Tile,
    x: i32,
    y: i32,
    draw_invisible: bool,
    world: &World,
) -> Mask {
    let invisible_block = world.invisible_block(x, y);
    // `TileLightScanner.cs:68`: `LightIsBlocked(tile) && tile.type != 131 &&
    // !tile.inActive() && tile.slope() == 0` — an actuated block is air to the
    // mask (W4-d66; the legacy `legacy_mask` already kept this conjunct).
    if light_blocked(tile, invisible_block, draw_invisible)
        && tile.kind != 131
        && !tile.inactive()
        && tile.slope() == 0
    {
        if td::SET_CRACKED_BRICKS.has(tile.kind) {
            return Mask::CrackedBricks;
        }
        return Mask::Solid;
    }
    if tile.liquid > 128 && tile.liquid_kind() != LiquidKind::Lava {
        return match tile.liquid_kind() {
            LiquidKind::Honey => Mask::Honey,
            _ => Mask::Water,
        };
    }
    Mask::Air
}

