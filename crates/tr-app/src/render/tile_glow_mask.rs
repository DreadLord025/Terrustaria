//! J1-2 — `Main.tileGlowMask`'s draw block (`TileDrawing.cs:1196-1360`).
//!
//! `DrawSingleTile` runs this AFTER `DrawBasicTile` (and therefore after the
//! cell sprite + `DrawSingleTile_Flames`) and BEFORE the second switch's
//! `glowTexture` bind (`:1361`). For every type with a mask record it swaps
//! `drawTexture` to `TextureAssets.GlowMask[mask]` (`Glow_{mask}`, the
//! `IndexInRange` test keeps the painted tile sheet for the -2 sentinel), then
//! draws the mask with the type's colour arm and the same slope / half-brick
//! draw ladder the basic tile uses.
//!
//! The record table lives in `tr_core::glowmask` (37 rows, `Main.cs:10310-
//! 10354`); this module is the pure planner + the sprite push. The plan is
//! pure (no renderer / atlas) so the census and the per-arm maths are unit
//! testable; [`draw_glow_mask`] binds it to the atlas.
//!
//! Deviations (docs/ANALYSIS.md):
//! * `Main.timeForVisualEffects` / `Main.GlobalTimeWrappedHourly` ride the
//!   `LightParams` the caller already owns.
//! * The 725 Noir arm tests `Filters.Scene["Noir"].Opacity`; the overlay maths
//!   is ported and [`glow_mask_plan_with_noir`] receives the live
//!   `FilterBoard::state_opacity(FilterId::Noir)` threaded from the frame path
//!   through the tile pass (`render/tiles.rs`).
//! * The 633 arm's `tileDrawInfo.finalColor` rides the caller's
//!   `final_light` output (the single `GetFinalLight` pass), never a second
//!   `final_light` application.

use tr_core::drawdata::TileDrawData;
use tr_core::tiledata::SET_HAS_SLOPE_FRAMES;

use crate::assets;
use crate::render::special_tiles::xna_scale_color;
use tr_render::{Atlas, SpriteRenderer};

/// `TextureAssets.GlowMask[mask]` vs the tile's own sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum GlowMaskSheet {
    /// `Glow_{mask}` (`AssetInitializer.cs:352-354`).
    Glow(i16),
    /// `GetTileDrawTexture` — the sentinel `-2` (129), the 429/445 painted
    /// swap and the 129 `frameX >= 324` arm.
    #[default]
    Tile,
}

/// One queued quad, in sheet pixels + a pixel offset from the C# `vector`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct GlowMaskQuad {
    pub sheet: GlowMaskSheet,
    pub src: [i32; 4],
    pub color: [u8; 4],
    pub offset: [f32; 2],
    /// `tileSpriteEffect` — only the slope ladders / `HasSlopeFrames` pass it
    /// (`TileDrawing.cs:1321`/`:1354`); the plain/half arms pass `None`.
    pub flip: bool,
}

/// The planner output. `129` is the only multi-quad arm (four hsl ring copies
/// + the normal draw, `TileDrawing.cs:1288-1292`); with the 8-column slope
/// ladder + strip that caps at 13, rounded up to 16.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GlowMaskPlan {
    pub quads: [GlowMaskQuad; 16],
    pub count: u8,
}

impl GlowMaskPlan {
    pub(crate) fn quads(&self) -> &[GlowMaskQuad] {
        &self.quads[..self.count as usize]
    }
}

/// The per-cell inputs of the glow-mask block. `final_color` is
/// `tileDrawInfo.finalColor` (`:1028`), only read by the 633 arm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlowMaskInput {
    pub kind: u16,
    /// World cell (`tileX`/`tileY`): the 717 lava light, the shimmer glitter
    /// and the 129 hsl ring read these, not the frame.
    pub tile_x: i32,
    pub tile_y: i32,
    pub frame_x: i16,
    pub frame_y: i16,
    /// `tileCache.frameX` — the RAW frame. Only the 209 portal pick reads it
    /// (`TileDrawing.cs:1269` uses `tileDrawInfo.tileCache.frameX`, not the
    /// overridden `tileFrameX`).
    pub raw_frame_x: i16,
    pub width: u16,
    pub height: u16,
    pub add_fr_x: i16,
    pub add_fr_y: i16,
    pub slope: u8,
    pub half_brick: bool,
    /// `tileSpriteEffect` (`TileDrawInfo`/`GetTileDrawData`, default
    /// `SpriteEffects.None`, `TileDrawing.cs:884`). Only the slope ladders /
    /// `HasSlopeFrames` arms pass it (`:1321`/`:1354`); the plain/half arms
    /// pass none.
    pub flip: bool,
    pub final_color: [u8; 4],
    pub disco: [u8; 3],
    /// `Main.timeForVisualEffects` (`Main.cs:1280`, double).
    pub time_for_visual_effects: f64,
    /// `Main.GlobalTimeWrappedHourly`.
    pub global_time: f32,
    /// `WorldGen.SolidTile(tileX, tileY - 1)` — the 717 `LavaLightA` input.
    pub solid_above: bool,
    /// `Main.netMode` (0 SP / 1 client / 2 host) — the 209 portal colour's
    /// `PortalHelper.GetPortalColor` fork (`PortalHelper.cs:383`).
    pub net_mode: u8,
    /// `Main.myPlayer` (local player slot) — the 209 MP hue input.
    pub my_player: i32,
}

/// `Main.tileGlowMask[type]` — the record gate (`TileDrawing.cs:1196`).
pub(crate) fn glow_mask_id(kind: u16) -> i16 {
    tr_core::glowmask::tile_glow_mask(kind)
}

/// `(int)(v * 255)` with XNA's `[0, 1]` clamp, truncating toward zero —
/// `Color(float,float,float,float)` / `Color(Vector4)`.
#[inline]
fn color_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0) as u8
}

/// `Color.Lerp(Color.White, c, amount)` — XNA/FNA lerps each raw byte
/// channel (`(byte)(a + (b - a) * amount)`), `TileDrawing.cs:1218`.
#[inline]
fn lerp_from_white(c: [u8; 4], amount: f32) -> [u8; 4] {
    let f = |x: u8| (255.0f32 + (x as f32 - 255.0) * amount) as u8;
    [f(c[0]), f(c[1]), f(c[2]), f(c[3])]
}

/// `LiquidRenderer.GetShimmerGlitterColor(top: true, x, y)`
/// (`LiquidRenderer.cs:767-772`): the hsl swirl at half opacity, alpha 0.
fn shimmer_glitter_color(x: i32, y: i32, time: f64) -> [u8; 4] {
    // `LiquidRenderer.cs:769`: `worldPositionY / 6f` and the `worldPositionX +`
    // sum are f32; only the `+ time / 30.0` / `6.0` chain widens to f64, and
    // the result narrows back to f32 for the final `% 1f` — reproduce that
    // narrowing order (not one all-f64 expression).
    let pos = x as f32 + y as f32 / 6.0;
    let combined = (pos as f64 + time / 30.0) / 6.0;
    let hue = (combined as f32) % 1.0;
    let c = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 255);
    // `GetShimmerGlitterOpacity(top: true)` = 0.5f, and the C# sets A = 0
    // BEFORE the scale — `new Color(ToVector4() * 0.5f)` multiplies alpha 0.
    [
        (c[0] as f32 * 0.5) as u8,
        (c[1] as f32 * 0.5) as u8,
        (c[2] as f32 * 0.5) as u8,
        0,
    ]
}

/// `PortalHelper.GetPortalColor(Main.myPlayer, portal)`
/// (`PortalHelper.cs:380-394`): at `Main.netMode == 0` the two fixed hsl
/// hues; otherwise the per-player hue `(0.5 + player*0.16 + portal*0.08) % 1`
/// at lightness 0.5; alpha 66 either way.
fn portal_color(portal: i32, net_mode: u8, my_player: i32) -> [u8; 4] {
    if net_mode == 0 {
        if portal != 0 {
            crate::ui::color::hsl_to_rgb(0.52, 1.0, 0.6, 66)
        } else {
            crate::ui::color::hsl_to_rgb(0.12, 1.0, 0.5, 66)
        }
    } else {
        let hue = (0.5f32 + my_player as f32 * 0.16 + portal as f32 * 0.08) % 1.0;
        crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 66)
    }
}

// ---------------------------------------------------------------------------
// TileDrawing.LavaLightA (`TileDrawing.cs:790-870`) — the 717 colour.
// ---------------------------------------------------------------------------

/// `TileDrawing.noise` (`TileDrawing.cs:802-807`): 256 doubles from
/// `new Random(0).NextDouble() * 2 - 1`, cast to float. `UnifiedRandom::new(0)`
/// is the .NET Framework `System.Random` legacy stream, so the table is
/// reproduced exactly at first use.
fn tile_noise() -> &'static [f32; 256] {
    static NOISE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    NOISE.get_or_init(|| {
        let mut r = tr_core::UnifiedRandom::new(0);
        std::array::from_fn(|_| (r.next_double() * 2.0 - 1.0) as f32)
    })
}

/// `TileDrawing.SmoothStep` (`:790-793`): `x*x*(3-2x)`.
#[inline]
fn smooth_step(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// `TileDrawing.Hash` (`:825-833`).
#[inline]
fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(2146121005);
    x ^= x >> 15;
    x = x.wrapping_mul(2221713035);
    x ^= x >> 16;
    x
}

/// `TileDrawing.Hash2` (`:835-843`).
#[inline]
fn hash2(mut x: u32) -> u32 {
    x ^= x >> 15;
    x = x.wrapping_mul(3513297581);
    x ^= x >> 15;
    x = x.wrapping_mul(2943497623);
    x ^= x >> 15;
    x
}

/// `TileDrawing.LinearNoise` (`:810-823`).
fn linear_noise(x: f32) -> f32 {
    let mut num = x as i32;
    if x < 0.0 {
        num -= 1;
    }
    let num2 = num + 1;
    let num3 = x - num as f32;
    let noise = tile_noise();
    let num4 = noise[(num & 0xFF) as usize];
    let num5 = noise[(num2 & 0xFF) as usize];
    num4 * (1.0 - num3) + num5 * num3
}

/// `TileDrawing.DistToWanderingCircle` (`:845-855`).
fn dist_to_wandering_circle(
    px: i32,
    py: i32,
    grid: i32,
    wander_dist: f32,
    cycles: f32,
    seed: u32,
    time: f32,
) -> f32 {
    let gx = px / grid;
    let gy = py / grid;
    let mut cx = (gx as f32 + 0.5) * grid as f32;
    let mut cy = (gy as f32 + 0.5) * grid as f32;
    let n2 = (hash(gx as u32) ^ hash2(gy as u32) ^ seed) & 0xFFFFFF;
    let n3 = (hash2(gx as u32) ^ hash(gy as u32) ^ seed) & 0xFFFFFF;
    cx += linear_noise((n2 as f32 + time) * cycles) * wander_dist;
    cy += linear_noise((n3 as f32 + time) * cycles) * wander_dist;
    ((px as f32 - cx).powi(2) + (py as f32 - cy).powi(2)).sqrt()
}

/// `Utils.GetLerpValue` (`Utils.cs:112-129`) with `clamped`.
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    if from == to {
        return 0.0;
    }
    (t - from) / (to - from)
}

/// `Utils.Remap` (`Utils.cs:136-139`) — `Lerp(toMin, toMax, GetLerpValue)`.
fn remap(from_value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = get_lerp_value(from_min, from_max, from_value, true);
    to_min + (to_max - to_min) * t
}

/// `TileDrawing.LavaLightA` (`:857-870`): the wandering-circle glow of 717.
fn lava_light_a(tile_x: i32, tile_y: i32, time: f32, solid_above: bool) -> f32 {
    let val = dist_to_wandering_circle(tile_x, tile_y, 7, 2.0, 0.025, 2221713035, time);
    let val2 = dist_to_wandering_circle(tile_x + 3, tile_y, 7, 2.0, 0.025, 657044585, time);
    let min_all = dist_to_wandering_circle(tile_x, tile_y + 3, 7, 2.0, 0.025, 741521833, time)
        .min(dist_to_wandering_circle(
            tile_x + 3,
            tile_y + 3,
            7,
            2.0,
            0.025,
            56936621,
            time,
        ))
        .min(val)
        .min(val2);
    let from_value = smooth_step(1.0 - get_lerp_value(0.0, 3.5, min_all, true));
    let to_min = if solid_above { 0.0 } else { 0.8 };
    remap(from_value, 0.7, 1.0, to_min, 1.0)
}

// ---------------------------------------------------------------------------
// The planner.
// ---------------------------------------------------------------------------

/// `Main.tileGlowMask[type] != -1`'s colour switch + draw ladder
/// (`TileDrawing.cs:1196-1360`). Returns zero quads when the type has no
/// record and on the 129 `frameX < 324` sentinel arm; the 725 arm draws its
/// Noir overlay only through [`glow_mask_plan_with_noir`].
pub(crate) fn glow_mask_plan(input: &GlowMaskInput) -> GlowMaskPlan {
    // Convenience wrapper for a caller without a scene-filter reader; the
    // production tile pass (`render/tiles.rs`) calls
    // [`glow_mask_plan_with_noir`] with the live
    // `FilterBoard::state_opacity(FilterId::Noir)`.
    glow_mask_plan_with_noir(input, 0.0)
}

/// [`glow_mask_plan`] with the 725 arm's `Filters.Scene["Noir"].Opacity`.
/// `opacity <= 0` is the C# `opacity > 0f` gate failing.
pub(crate) fn glow_mask_plan_with_noir(
    input: &GlowMaskInput,
    noir_opacity: f32,
) -> GlowMaskPlan {
    let mut plan = GlowMaskPlan {
        quads: [GlowMaskQuad::default(); 16],
        count: 0,
    };
    let record = tr_core::glowmask::tile_glow_mask(input.kind);
    if record == -1 {
        return plan;
    }
    // `IndexInRange(num8)` (`:1199`): a -1/-2 sentinel keeps the tile sheet.
    let mut sheet = if record >= 0 {
        GlowMaskSheet::Glow(record)
    } else {
        GlowMaskSheet::Tile
    };
    let mut color = [255u8, 255u8, 255u8, 255u8];
    // `flag3` (`:1205`/`:1305`): suppress the normal draw.
    let mut skip_normal = false;
    // `rectangle` (`:1016`) is built BEFORE the colour switch, so it snapshots
    // `addFrY` — the 429/445 arm's `addFrY = 18` (`:1274`) must not reach the
    // half-brick arm (`:1315`). Every other ladder arm reads the live value.
    let rect_add_fr_y = input.add_fr_y;
    let mut add_fr_y = input.add_fr_y;

    match input.kind {
        // `:1208-1210` — the dead 718 arm (no table row) is kept for census
        // parity; `TileDrawing.cs:1208`.
        718 => color = [0, 0, 0, 0],
        // `:1211-1216` — the wandering-circle lava light.
        717 => {
            let n = lava_light_a(
                input.tile_x,
                input.tile_y,
                input.time_for_visual_effects as f32,
                input.solid_above,
            );
            color = [
                color_byte(n),
                color_byte(n),
                color_byte(n),
                color_byte(n / 2.0),
            ];
        }
        // `:1217-1219` — `Color.Lerp(White, finalColor, 0.75)`.
        633 => color = lerp_from_white(input.final_color, 0.75),
        // `:1220-1224` — the shimmer glitter (top = true).
        659 | 667 | 708 => {
            color = shimmer_glitter_color(input.tile_x, input.tile_y, input.time_for_visual_effects)
        }
        // `:1225-1227` — the conduit cosine pulse. The C#
        // `double num10 = Main.timeForVisualEffects * 0.08` (`:1203`) keeps
        // the multiply, the `/ 6.283` gate and `Math.Cos` in f64; only the
        // final `(float)` narrows before `new Color(Vector4)` (c20815).
        350 => {
            let num10 = input.time_for_visual_effects * 0.08;
            // `(int)(num10 / 6.283) % 3 == 1` — the C# literal, not TAU.
            let cos = if (num10 / 6.283) as i32 % 3 == 1 {
                num10.cos()
            } else {
                // `Math.Cos(0.0)` = 1.0 (the C# `: num10 : 0.0` arm).
                1.0
            };
            let v = (-cos * 0.2 + 0.2) as f32;
            let b = color_byte(v);
            color = [b, b, b, b];
        }
        // `:1228-1252` — the moss glows.
        381 | 517 | 687 => color = crate::drawdata_cases_a::LAVA_MOSS_GLOW,
        534 | 535 | 689 => color = crate::drawdata_cases_a::KRYPTON_MOSS_GLOW,
        536 | 537 | 690 => color = crate::drawdata_cases_a::XENON_MOSS_GLOW,
        539 | 540 | 688 => color = crate::drawdata_cases_a::ARGON_MOSS_GLOW,
        625 | 626 | 691 => color = crate::drawdata_cases_a::VIOLET_MOSS_GLOW,
        // `:1253-1257` — the rainbow moss: raw disco.
        627 | 628 | 692 => color = [input.disco[0], input.disco[1], input.disco[2], 255],
        // `:1258-1260`.
        699 => color = [255, 255, 255, 255],
        // `:1261-1264` — meteor.
        370 | 390 => color = crate::drawdata_cases_a::METEOR_GLOW,
        // `:1265-1267` — the dead 391 arm (no table row).
        391 => color = [250, 250, 250, 200],
        // `:1268-1270` — the cannon portal colour (`tileCache.frameX >= 288`
        // selects portal 1 — the RAW frame, `:1269`).
        209 => {
            color = portal_color(
                if input.raw_frame_x >= 288 { 1 } else { 0 },
                input.net_mode,
                input.my_player,
            )
        }
        // `:1271-1275` — the painted-sheet swap +18 rows. The C# ASSIGNS
        // `tileDrawInfo.addFrY = 18` (not a relative add).
        429 | 445 => {
            sheet = GlowMaskSheet::Tile;
            add_fr_y = 18;
        }
        // `:1276-1294` — the crystal sentinel: below 324 the block keeps its
        // own tile and no glow draws; at/above it the four hsl ring copies
        // around the cell plus the plain 100-alpha draw.
        129 => {
            if input.frame_x < 324 {
                skip_normal = true;
            } else {
                sheet = GlowMaskSheet::Tile;
                let hue = 0.7
                    + (std::f32::consts::TAU * input.global_time * 0.16
                        + input.tile_x as f32 * 0.3
                        + input.tile_y as f32 * 0.7)
                        .sin()
                        * 0.16;
                let mut c = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 255);
                c[3] /= 2;
                let c = xna_scale_color(c, 0.3);
                for k in 0..4u8 {
                    let angle = k as f32 * std::f32::consts::FRAC_PI_2;
                    plan.quads[plan.count as usize] = GlowMaskQuad {
                        sheet,
                        src: [
                            input.frame_x as i32 + input.add_fr_x as i32,
                            input.frame_y as i32 + add_fr_y as i32 + 72,
                            input.width as i32,
                            input.height as i32,
                        ],
                        color: c,
                        offset: [angle.cos() * 2.0, angle.sin() * 2.0],
                        flip: false,
                    };
                    plan.count += 1;
                }
                color = [255, 255, 255, 100];
            }
        }
        // `:1295-1307` — the Noir monolith overlay: `Filters.Scene["Noir"]`
        // `Opacity > 0` AND `tileFrameX % 36 == 0` AND `tileFrameY == 54`
        // draws ONE `drawTexture.Frame()` quad at `position = vector +
        // (16, 24)` with `origin = Frame().Center.ToVector2()`, tinted
        // `new Color(255, 255, 255, 100) * opacity` (XNA scales all four
        // channels), mirrored when `tileFrameX >= 36`; `flag3 = true` always
        // suppresses the normal glow. `drawTexture` is the swapped
        // `Glow_{371}` sheet: `Frame()` is the whole 128x48 sheet and its
        // `Center` is `(64, 24)`. `TileBatch.FillVertexBuffer`
        // (`TileBatch.cs:638-651`) puts the top-left at
        // `Destination + (corner - Origin/SourceSize) * DestSize`, i.e.
        // `vector + (16, 24) - (64, 24) = vector + (-48, 0)`.
        // The live `Filters.Scene["Noir"].Opacity` (`FilterBoard::
        // state_opacity(FilterId::Noir)`) is threaded through the tile pass.
        725 => {
            if noir_opacity > 0.0 && input.frame_x % 36 == 0 && input.frame_y == 54 {
                // `Images/Glow_371` is 128x48 (`TextureAssets.GlowMask[371]`);
                // `Frame()` returns the full texture rect and
                // `Frame().Center` is `(64, 24)`.
                const FRAME: [i32; 4] = [0, 0, 128, 48];
                let center = [FRAME[2] as f32 / 2.0, FRAME[3] as f32 / 2.0];
                plan.quads[plan.count as usize] = GlowMaskQuad {
                    sheet,
                    src: FRAME,
                    color: xna_scale_color([255, 255, 255, 100], noir_opacity),
                    offset: [16.0 - center[0], 24.0 - center[1]],
                    flip: input.frame_x >= 36,
                };
                plan.count += 1;
            }
            skip_normal = true;
        }
        _ => {}
    }

    if skip_normal {
        // The 129 below-324 sentinel and the 725 Noir `flag3` arm draw no
        // normal glow (the 129 ring quads, if any, are already queued).
        return plan;
    }

    // The draw ladder (`:1309-1359`).
    let mut push = |src: [i32; 4], offset: [f32; 2], flip: bool| {
        plan.quads[plan.count as usize] = GlowMaskQuad {
            sheet,
            src,
            color,
            offset,
            flip,
        };
        plan.count += 1;
    };
    if input.slope == 0 && !input.half_brick {
        // `:1311-1314` — the full normal rect.
        push(
            [
                input.frame_x as i32 + input.add_fr_x as i32,
                input.frame_y as i32 + add_fr_y as i32,
                input.width as i32,
                input.height as i32,
            ],
            [0.0, 0.0],
            false,
        );
    } else if input.half_brick {
        // `:1315-1318` — `rectangle`: the half-brick height trim. This is the
        // pre-switch snapshot (`:1016`), unlike the arms below.
        push(
            [
                input.frame_x as i32 + input.add_fr_x as i32,
                input.frame_y as i32 + rect_add_fr_y as i32,
                input.width as i32,
                input.height.saturating_sub(8) as i32,
            ],
            [0.0, 0.0],
            false,
        );
    } else if SET_HAS_SLOPE_FRAMES.has(input.kind) {
        // `:1319-1322` — the pre-sloped 16x16 frame.
        push(
            [
                input.frame_x as i32 + input.add_fr_x as i32,
                input.frame_y as i32 + add_fr_y as i32,
                16,
                16,
            ],
            [0.0, 0.0],
            input.flip,
        );
    } else {
        // `:1323-1359` — the eight-column slope ladder + the 2 px strip.
        let slope = input.slope;
        for i in 0..8i32 {
            let f = i as f32 * 2.0;
            let (dx, dy, sx, sy, w, h) = match slope {
                1 => (f, f, f, 0.0, 2.0, 14.0 - f),
                2 => (14.0 - f, f, 14.0 - f, 0.0, 2.0, 14.0 - f),
                3 => (f, 0.0, f, f, 2.0, 16.0 - f),
                _ => (14.0 - f, 0.0, 14.0 - f, f, 2.0, 16.0 - f),
            };
            if h <= 0.0 {
                // The C# still issues this zero-height draw (i = 7, slopes
                // 1/2); it is pixel-equivalent to skipping it.
                continue;
            }
            push(
                [
                    input.frame_x as i32 + input.add_fr_x as i32 + sx as i32,
                    input.frame_y as i32 + add_fr_y as i32 + sy as i32,
                    w as i32,
                    h as i32,
                ],
                [dx, dy],
                input.flip,
            );
        }
        let strip_y = if slope <= 2 { 14 } else { 0 };
        push(
            [
                input.frame_x as i32 + input.add_fr_x as i32,
                input.frame_y as i32 + add_fr_y as i32 + strip_y,
                16,
                2,
            ],
            [0.0, strip_y as f32],
            input.flip,
        );
    }
    plan
}

/// Push the plan's quads at the C# `vector` anchor. Returns the quad count.
pub(crate) fn draw_glow_mask(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    kind: u16,
    plan: &GlowMaskPlan,
    anchor: [f32; 2],
    paint: u8,
) -> u32 {
    let mut pushed = 0;
    // Every quad of a plan shares one `Main.tileGlowMask[type]` mask (the
    // 129 ring's four copies and the slope ladder are the same sheet); the
    // numeric mask goes straight to the static `Glow_{mask}` name table
    // (`tile_glow::glow_mask_uv`), with no per-cell `format!` heap String
    // (A5-C0470 / `TileDrawing.cs:1198-1201`).
    for q in plan.quads() {
        let [sx, sy, sw, sh] = q.src;
        if sw <= 0 || sh <= 0 {
            continue;
        }
        // `TextureAssets.GlowMask[mask]` is never painted: the C# swaps
        // `drawTexture` and draws it raw (`TileDrawing.cs:1182-1185`). Only
        // the `-2`/129/429/445 arms keep the painted TILE sheet
        // (`GetTileDrawTexture`), so only those carry the paint shader.
        let (uv, paint) = match q.sheet {
            GlowMaskSheet::Glow(mask) => (
                if mask < 0 {
                    None
                } else {
                    crate::render::tile_glow::glow_mask_uv(
                        lookups,
                        mask as u16,
                        sx,
                        sy,
                        sw as u32,
                        sh as u32,
                    )
                },
                0,
            ),
            GlowMaskSheet::Tile => {
                let Some(a) = atlas else { continue };
                (
                    lookups
                        .rect_uv(a, kind, sx as i16, sy as i16, sw as u32, sh as u32)
                        .map(|f| f.uv),
                    paint,
                )
            }
        };
        let Some(uv) = uv else { continue };
        let uv = if q.flip {
            crate::render::entities::flip_uv(uv, true)
        } else {
            uv
        };
        let pos = [anchor[0] + q.offset[0], anchor[1] + q.offset[1]];
        let tint = [
            q.color[0] as f32 / 255.0,
            q.color[1] as f32 / 255.0,
            q.color[2] as f32 / 255.0,
            q.color[3] as f32 / 255.0,
        ];
        r.push_sprite_paint(pos, [sw as f32, sh as f32], uv, tint, 0.0, paint);
        pushed += 1;
    }
    pushed
}

/// The `GetFinalLight` colour the 633 arm reads (`TileDrawing.cs:1028`). Only
/// 633 consumes it; every other arm keeps the white default.
///
/// `TileDrawing.cs:1028` computes `tileDrawInfo.finalColor = GetFinalLight(...)`
/// exactly once and the 633 arm (`:1217-1218`) only does
/// `Color.Lerp(Color.White, tileDrawInfo.finalColor, 0.75f)`. The caller
/// (`render/tiles.rs`) already hands in `cell_light`'s `final` bytes, which IS
/// that single `GetFinalLight` result; running `final_light` again here would
/// ghost an actuated (inactive) cell twice (`act(act(c))` = 0.16c instead of
/// the C# 0.4c).
///
/// `shimmer_alpha` / `frame_*` stay in the signature for the `render/tiles.rs`
/// call site; the single `GetFinalLight` pass already consumed them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn final_color_for(
    kind: u16,
    _frame_x: i16,
    _frame_y: i16,
    light: [u8; 4],
    _fullbright_block: bool,
    _inactive: bool,
    _mouse_text_color: u8,
    _shimmer_alpha: f32,
) -> [u8; 4] {
    if kind != 633 {
        return [255, 255, 255, 255];
    }
    // `tileDrawInfo.finalColor` (`:1028`), already through `GetFinalLight`.
    light
}

/// `TileDrawData`'s effective frame (the `GetTileDrawData` override wins).
pub(crate) fn effective_frame(dd: &TileDrawData, tile: &tr_core::tile::Tile) -> (i16, i16) {
    (
        dd.frame_x_override.unwrap_or(tile.frame_x),
        dd.frame_y_override.unwrap_or(tile.frame_y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(kind: u16, frame_x: i16, frame_y: i16) -> GlowMaskInput {
        GlowMaskInput {
            kind,
            tile_x: 10,
            tile_y: 20,
            frame_x,
            frame_y,
            raw_frame_x: frame_x,
            width: 16,
            height: 16,
            add_fr_x: 0,
            add_fr_y: 0,
            slope: 0,
            half_brick: false,
            flip: false,
            final_color: [128, 64, 32, 255],
            disco: [10, 20, 30],
            time_for_visual_effects: 12.5,
            global_time: 3.25,
            solid_above: true,
            net_mode: 0,
            my_player: 0,
        }
    }

    /// The table is the 37-row census (`Main.cs:10310-10354`) and the planner
    /// resolves every row: each non-sentinel kind yields at least one quad at
    /// an unlit cell, the two skip arms (129 below 324, 725's Noir `flag3`
    /// with no active filter) yield none.
    #[test]
    fn the_glow_mask_planner_covers_the_37_kinds() {
        assert_eq!(tr_core::glowmask::TILE_GLOW_RECORDS.len(), 37);
        let mut drawn = 0;
        for &(kind, _) in tr_core::glowmask::TILE_GLOW_RECORDS {
            // An unlit cell is irrelevant to the plan: the glow mask is the
            // self-lit overlay the dark-merge gate keeps out of the merge.
            let plan = glow_mask_plan(&input(kind, 0, 0));
            match kind {
                129 | 725 => assert_eq!(plan.count, 0, "kind {kind} skips"),
                _ => {
                    assert!(plan.count >= 1, "kind {kind} must draw its mask");
                    drawn += 1;
                }
            }
        }
        assert_eq!(drawn, 35, "37 rows minus the 129/725 skip arms");
    }

    /// 725 draws its Noir overlay only inside the C# gate
    /// (`TileDrawing.cs:1295-1307`): a live filter, `frameX % 36 == 0` and
    /// `frameY == 54`; `flag3` still suppresses the normal glow.
    #[test]
    fn the_noir_overlay_needs_a_live_filter_and_the_monolith_frame() {
        // No active filter: the C# `opacity > 0f` gate fails.
        assert_eq!(glow_mask_plan_with_noir(&input(725, 0, 54), 0.0).count, 0);
        // Active filter but off-frame (a wall cell, not the monolith face).
        assert_eq!(glow_mask_plan_with_noir(&input(725, 12, 54), 1.0).count, 0);
        assert_eq!(glow_mask_plan_with_noir(&input(725, 0, 0), 1.0).count, 0);
        let plan = glow_mask_plan_with_noir(&input(725, 0, 54), 0.5);
        assert_eq!(plan.count, 1, "the overlay quad, and no normal glow");
        let q = plan.quads()[0];
        assert_eq!(q.sheet, GlowMaskSheet::Glow(371));
        // `Glow_371` is 128x48: `drawTexture.Frame()` is the whole sheet and
        // its `Center` is (64, 24). The C# `position` is `vector + (16, 24)`
        // with that origin, so the top-left is `vector + (-48, 0)`
        // (`TileBatch.cs:638-651`).
        assert_eq!(q.src, [0, 0, 128, 48], "drawTexture.Frame()");
        assert_eq!(q.offset, [-48.0, 0.0]);
        // `new Color(255, 255, 255, 100) * 0.5f` scales all four channels.
        assert_eq!(q.color, [127, 127, 127, 50]);
        assert!(!q.flip, "frameX 0 is the unmirrored half");
        // `tileFrameX >= 36` mirrors the draw; modulo 36 still gates.
        assert!(glow_mask_plan_with_noir(&input(725, 36, 54), 1.0).quads()[0].flip);
        // Opacity 1 is the full tint.
        assert_eq!(
            glow_mask_plan_with_noir(&input(725, 72, 54), 1.0).quads()[0].color,
            [255, 255, 255, 100]
        );
    }

    /// c2227 — `TileDrawing.cs:1028` runs `GetFinalLight` once; the
    /// 633 arm (`:1217-1218`) only lerps the single
    /// `tileDrawInfo.finalColor`. `final_color_for` must pass the caller's
    /// final bytes through verbatim - re-running `final_light` would ghost an
    /// actuated (inactive) cell twice (`act(act(c))` = 0.16c vs C# 0.4c).
    #[test]
    fn the_633_final_colour_is_not_ghosted_twice() {
        // An actuated cell's already-ghosted final bytes: actColor(255, 200,
        // 100) = (0.4 * c) truncated = (102, 80, 40).
        let final_bytes = [102, 80, 40, 255];
        assert_eq!(
            final_color_for(633, 0, 0, final_bytes, false, true, 225, 0.0),
            final_bytes,
            "the caller's GetFinalLight result stays single-applied"
        );
        // A fullbright actuated cell's final bytes (actColor(White)) also
        // pass straight through.
        let fb = [102, 102, 102, 255];
        assert_eq!(final_color_for(633, 0, 0, fb, true, true, 225, 0.0), fb);
        // Every other kind keeps the white default.
        assert_eq!(
            final_color_for(1, 0, 0, final_bytes, false, true, 225, 0.0),
            [255, 255, 255, 255]
        );
    }

    /// 129 opens at `frameX >= 324`: four ring copies + the plain 100-alpha
    /// quad (`TileDrawing.cs:1288-1292`).
    #[test]
    fn the_crystal_ring_opens_at_324() {
        assert_eq!(glow_mask_plan(&input(129, 323, 0)).count, 0);
        let plan = glow_mask_plan(&input(129, 324, 0));
        assert_eq!(plan.count, 5);
        for (i, q) in plan.quads().iter().take(4).enumerate() {
            assert_eq!(q.sheet, GlowMaskSheet::Tile);
            assert_eq!(q.src[3], 16);
            assert_eq!(q.src[1], 72, "the +72 ring row");
            let a = i as f32 * std::f32::consts::FRAC_PI_2;
            assert!((q.offset[0] - a.cos() * 2.0).abs() < 1e-6);
            assert!((q.offset[1] - a.sin() * 2.0).abs() < 1e-6);
        }
        assert_eq!(plan.quads()[4].color, [255, 255, 255, 100]);
        assert_eq!(plan.quads()[4].offset, [0.0, 0.0]);
    }

    /// The colour arms: disco for 627/628/692, the moss constants, the
    /// painted-sheet swap for 429/445, the portal hue for 209.
    #[test]
    fn the_colour_arms_match_the_source() {
        for kind in [627u16, 628, 692] {
            let p = glow_mask_plan(&input(kind, 0, 0));
            assert_eq!(p.quads()[0].color, [10, 20, 30, 255], "disco {kind}");
        }
        assert_eq!(
            glow_mask_plan(&input(381, 0, 0)).quads()[0].color,
            crate::drawdata_cases_a::LAVA_MOSS_GLOW
        );
        assert_eq!(
            glow_mask_plan(&input(688, 0, 0)).quads()[0].color,
            crate::drawdata_cases_a::ARGON_MOSS_GLOW
        );
        assert_eq!(
            glow_mask_plan(&input(370, 0, 0)).quads()[0].color,
            crate::drawdata_cases_a::METEOR_GLOW
        );
        // 429/445 swap to the tile sheet and add 18 rows.
        for kind in [429u16, 445] {
            let p = glow_mask_plan(&input(kind, 0, 0));
            assert_eq!(p.quads()[0].sheet, GlowMaskSheet::Tile);
            assert_eq!(p.quads()[0].src[1], 18);
        }
        // 209 picks the portal-1 hue at RAW frameX >= 288, alpha 66 — the raw
        // `tileCache.frameX`, not the overridden draw frame (`:1269`).
        let p0 = glow_mask_plan(&input(209, 0, 0));
        let p1 = glow_mask_plan(&input(209, 288, 0));
        assert_eq!(p0.quads()[0].color[3], 66);
        assert_eq!(
            p1.quads()[0].color,
            crate::ui::color::hsl_to_rgb(0.52, 1.0, 0.6, 66)
        );
        assert_eq!(
            p0.quads()[0].color,
            crate::ui::color::hsl_to_rgb(0.12, 1.0, 0.5, 66)
        );
        let mut raw_only = input(209, 0, 0);
        raw_only.raw_frame_x = 288;
        assert_eq!(
            glow_mask_plan(&raw_only).quads()[0].color,
            crate::ui::color::hsl_to_rgb(0.52, 1.0, 0.6, 66),
            "the portal pick reads the raw frame"
        );
        // `Main.netMode != 0` (`PortalHelper.cs:387-391`): the per-player hue
        // `(0.5 + player*0.16 + portal*0.08) % 1` at lightness 0.5, A 66.
        let mut mp0 = input(209, 0, 0);
        mp0.net_mode = 1;
        mp0.my_player = 3;
        assert_eq!(
            glow_mask_plan(&mp0).quads()[0].color,
            crate::ui::color::hsl_to_rgb(
                ((0.5f32 + 3.0 * 0.16) % 1.0) as f64,
                1.0,
                0.5,
                66
            )
        );
        let mut mp1 = input(209, 288, 0);
        mp1.net_mode = 2;
        mp1.my_player = 1;
        assert_eq!(
            glow_mask_plan(&mp1).quads()[0].color,
            crate::ui::color::hsl_to_rgb(
                ((0.5f32 + 1.0 * 0.16 + 0.08) % 1.0) as f64,
                1.0,
                0.5,
                66
            )
        );
    }

    /// `Color.Lerp(Color.White, c, 0.75)` (`TileDrawing.cs:1218`) lerps the
    /// raw byte channels: normalized-f32 evaluation drifts one lower at
    /// c in {3, 7, ..., 63}.
    #[test]
    fn the_633_lerp_is_byte_domain() {
        assert_eq!(lerp_from_white([3, 7, 11, 63], 0.75), [66, 69, 72, 111]);
        assert_eq!(lerp_from_white([128, 255, 0, 100], 0.75), [159, 255, 63, 138]);
    }

    /// The glomp mask's source rect follows the C# ladder: full rect, the
    /// half-brick height trim (16x8), the pre-sloped 16x16, and the 8-column
    /// slope ladder + strip.
    #[test]
    fn the_draw_ladder_source_rects() {
        let mut flat = input(350, 36, 18);
        flat.add_fr_x = 2;
        let p = glow_mask_plan(&flat);
        assert_eq!(p.quads()[0].src, [38, 18, 16, 16]);
        assert_eq!(p.quads()[0].offset, [0.0, 0.0]);
        assert!(!p.quads()[0].flip, "the plain arm passes no sprite effect");

        let mut half = input(350, 0, 0);
        half.half_brick = true;
        let p = glow_mask_plan(&half);
        assert_eq!(p.quads()[0].src[3], 8);

        let mut sloped = input(350, 0, 0);
        sloped.slope = 1;
        // Seven non-empty columns + the 2 px strip (i = 7 has h = 0).
        assert_eq!(glow_mask_plan(&sloped).count, 8);
        let p = glow_mask_plan(&sloped);
        assert_eq!(p.quads()[0].src, [0, 0, 2, 14]);
        assert_eq!(p.quads()[0].offset, [0.0, 0.0]);
        // The skipped last column leaves the strip at index 7.
        assert_eq!(p.quads()[7].src, [0, 14, 16, 2]);
        assert_eq!(p.quads()[7].offset, [0.0, 14.0]);
        // `tileSpriteEffect` is `None` for terrain (`:4535`), so the ladder
        // is not mirrored; the effect is threaded, not forced true.
        assert!(!p.quads()[0].flip, "terrain has no sprite effect");
        sloped.flip = true;
        assert!(
            glow_mask_plan(&sloped).quads()[0].flip,
            "the effect threads"
        );
    }

    /// `LavaLightA` is deterministic and bounded to the `Utils.Remap` output
    /// range; the 0 solid-above arm lifts the floor to 0.8.
    #[test]
    fn lava_light_is_deterministic_and_bounded() {
        let a = lava_light_a(10, 20, 100.0, true);
        assert_eq!(a, lava_light_a(10, 20, 100.0, true));
        assert!((0.0..=1.0).contains(&a), "lava light {a}");
        let b = lava_light_a(10, 20, 100.0, false);
        assert!((0.8..=1.0).contains(&b), "open sky {b}");
        // The noise table is the .NET Random(0) sequence in [-1, 1).
        let noise = tile_noise();
        assert!(noise.iter().all(|v| (-1.0..=1.0).contains(v)));
        // A pinned sample from the legacy stream (`UnifiedRandom::new(0)`).
        assert!(
            (noise[0] - ((tr_core::UnifiedRandom::new(0).next_double() * 2.0 - 1.0) as f32)).abs()
                < 1e-7
        );
    }

    /// A5-C0470 / `TileDrawing.cs:1198-1201`: `draw_glow_mask` resolves the
    /// numeric `TextureAssets.GlowMask[mask]` index through the static
    /// `Glow_{mask}` name table — no per-cell `format!` String allocation.
    #[test]
    fn a5_c0470_draw_glow_mask_avoids_format_per_tile() {
        let src = include_str!("tile_glow_mask.rs").replace("\r\n", "\n");
        let at = src.find("pub(crate) fn draw_glow_mask(").unwrap();
        let rest = &src[at..];
        let body = &rest[..rest.find("\n}\n").unwrap()];
        assert!(
            !body.contains(&["format", "!("].concat()),
            "draw_glow_mask must not format Glow_ names per plan/tile"
        );
        assert!(
            body.contains("glow_mask_uv("),
            "draw_glow_mask resolves the mask through the numeric helper"
        );
        // Every tileGlowMask record has a static literal name ready.
        for &(_, mask) in tr_core::glowmask::TILE_GLOW_RECORDS {
            if mask >= 0 {
                assert_eq!(
                    crate::render::tile_glow::glow_sheet_name(mask as u16),
                    Some(format!("Glow_{mask}").as_str()),
                    "record mask {mask}"
                );
            }
        }
    }
}
