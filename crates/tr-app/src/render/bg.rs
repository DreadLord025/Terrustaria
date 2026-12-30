//! The underground background passes (`Main.DrawBackground` family): the
//! surface transition row, the dirt sheet, the underworld black box, the rock
//! bands, the magma field and the screen-space parallax layer helpers the sky
//! pass shares.
//!
//! The `ugBackTransition` cross-fade overlays are WIRED (W4-g72 closeout):
//! `UgOld` resolves the old-style sheet table once per frame
//! (`Main.cs:55266-55274`'s second switch run) and every pass draws its
//! overlay while `transition > 0` — the per-cell twins through
//! `push_cave_cell`'s fade arm (tint via `bg_target::ug_crossfade_tint`,
//! row pitch `backgroundHeight[oldBackTexture[slot]]`), the surface row and
//! the dirt sheet as SECOND whole loops re-phased against the OLD sheet's
//! width (`Main.cs:55230-55260` / `:55113-55155`, the dirt one corner-lit).
//! The magma FIELD (slot 5) never fades in the C# — census in
//! `draw_background_draw_magma_layer`. Non-classic old sheets are
//! atlas-blocked (d35 research/113 §8.4) and their overlays skip.
use super::BgTex;
use super::sky::SkyAssets;
use glam::Vec2;
use std::sync::atomic::{AtomicU32, Ordering};
use tr_core::lighting::LightMap;
use tr_core::{TILE_PX, World};
use tr_render::SpriteRenderer;

/// `Main.caveParallax = 1f - (float)Main.bgScroll / 500f` (`Main.cs:4665`,
/// `:51753`): the "Parallax" slider (`Main.bgScroll`, `Main.cs:2625`) maps to
/// the underground backdrop's scroll factor. A fresh config lands on 60, not 0:
/// `Main` seeds `caveParallax = 0.88f` (`Main.cs:1212`); with no
/// stored keys `bgScroll = (int)((1f - 0.88f) * 500f)` = 60 and both
/// `Get("Parallax", ...)` / `Get("BackgroundParallax", ...)` keep it
/// (`Main.cs:4662-4665`; written back at `:4406`) — the 0.88 backdrop factor,
/// "Parallax: 60" on screen. `bgScroll` is an `int` (`Main.cs:2625`) fed to the
/// formula unclamped, so persisted 300/500 survive as-is.
pub(crate) fn cave_parallax(bg_scroll: i32) -> f32 {
    1.0 - bg_scroll as f32 / 500.0
}

/// `Math.IEEERemainder(double)`: `x - y * Math.Round(x / y)` with banker's rounding.
pub(crate) fn ieee_remainder(x: f32, y: f32) -> f32 {
    x - y * round_half_even(x / y)
}

/// `Math.IEEERemainder(double, double)` — the `double` overload the surface-BG
/// `bgStartX` phases call (`Main.cs:61492`, `:61072`, `:62713`): the product
/// `(double)screenPosition.X * bgParallax` and the remainder run in f64, and
/// the sum truncates to int once. `Math.Round` is banker's rounding (ToEven).
pub(crate) fn ieee_remainder_f64(x: f64, y: f64) -> f64 {
    x - y * (x / y).round_ties_even()
}

/// `Math.Round(double)`: round half to even.
fn round_half_even(v: f32) -> f32 {
    let f = v.floor();
    let d = v - f;
    if d > 0.5 {
        f + 1.0
    } else if d < 0.5 {
        f
    } else if (f as i64) % 2 == 0 {
        f
    } else {
        f + 1.0
    }
}

/// The `ugBackTransition` cross-fade inputs (`Main.cs:54711-54719`,
/// `:54751-54759`, `:54789-54797` and its twins — W4-g72 closeout WIRED).
/// `sheet` is the OLD style's resolved slot
/// sheet (`None` while the per-biome sheets are atlas-blocked, d35 research/113
/// §8.4 — the overlay skips, never a wrong sheet).
#[derive(Clone, Copy)]
struct UgFade<'a> {
    sheet: Option<&'a BgTex>,
    transition: f32,
    /// The OLD sheet's row pitch (`Main.backgroundHeight[oldBackTexture[slot]]`);
    /// the NEW pass's pitch when the old sheet is unresolved — the overlay
    /// skips then, so the pitch never matters.
    old_pitch: f32,
}

/// The OLD-style sheet table + fade, resolved once per `DrawBackground` frame
/// (`Main.DrawBackground_UpdateBackgroundStyles` runs its switch twice,
/// `Main.cs:55266-55274` — `undergroundBackground` then
/// `oldUndergroundBackground`). `h[slot]` is the resolved OLD sheet's
/// `backgroundHeight`: the dirt/rock overlay draws carry
/// `backgroundHeight[oldBackTexture[slot]] * j` (`Main.cs:55149`, `:55094`,
/// `:54775`, `:54796`),
/// so an UNRESOLVED old sheet (atlas-blocked) falls back to the NEW pass's
/// pitch — the overlay skips anyway, the pitch never matters then. The
/// single-row passes (surface row, rock band, magma band, hell floor) have no
/// `j` term at all.
struct UgOld<'a> {
    sheets: [Option<&'a BgTex>; 7],
    h: [f32; 7],
    transition: f32,
}

impl<'a> UgOld<'a> {
    fn fade(&self, slot: usize, fallback_h: f32) -> UgFade<'a> {
        UgFade {
            sheet: self.sheets[slot],
            transition: self.transition,
            old_pitch: self.pitch(slot, fallback_h),
        }
    }

    /// The OLD sheet's row pitch for slot `slot`, the NEW pass's `new_h` when
    /// the old sheet is unresolved (`Main.backgroundHeight[oldBackTexture]`).
    fn pitch(&self, slot: usize, new_h: f32) -> f32 {
        if self.sheets[slot].is_some() { self.h[slot] } else { new_h }
    }
}

/// How a cave-backdrop cell resolves its light (J5-11). The C# dirt pass
/// branches on `Main.drawToScreen`: with the target path (`false`, the port's
/// only path) it uses `Lighting.GetCornerColors` — four PER-VERTEX colours on
/// one 16x16 quad (`Main.cs:54925-54928`). The rock and magma passes instead split a
/// cell into `Lighting.GetColor9Slice` (`Main.cs:54623`, `:54377`) or
/// `Lighting.GetColor4Slice` (`Main.cs:54724`, `:54469`) sub-quads, each with a
/// single flat tint; the flat sheet passes (surface transition, `Background_4`
/// band) keep `Lighting.GetColor`'s single tint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaveLight {
    /// One flat `Lighting.GetColor` tint (the pre-J5-11 path).
    Flat,
    /// Four per-corner colours from `LightMap::corner4`
    /// (`Lighting.GetCornerColors`), with the bottom corners ×0.9
    /// (`Main.cs:54926-54927`).
    Corners,
    /// Nine sub-quads (4/8/4 px) from `LightMap::slice9`
    /// (`Lighting.GetColor9Slice`, `Main.cs:54623`, `:54377`): a neighbour
    /// slice applies only while that neighbour tile is inactive.
    Slice9,
    /// Four 8×8 sub-quads from `LightMap::quad4`
    /// (`Lighting.GetColor4Slice`, `Main.cs:54724`, `:54469`).
    Slice4,
}

/// The 9-slice sub-quad grid (`Main.cs:54624-54702`, `:54378-54457`):
/// `(offset_x, offset_y, width, height, neighbour_dx, neighbour_dy)`, in order
/// of `Lighting.GetColor9Slice`'s row-major slice array.
fn nine_slice_layout(m: usize) -> (f32, f32, f32, f32, i32, i32) {
    match m {
        0 => (0.0, 0.0, 4.0, 4.0, -1, -1),
        1 => (4.0, 0.0, 8.0, 4.0, 0, -1),
        2 => (12.0, 0.0, 4.0, 4.0, 1, -1),
        3 => (0.0, 4.0, 4.0, 8.0, -1, 0),
        4 => (4.0, 4.0, 8.0, 8.0, 0, 0),
        5 => (12.0, 4.0, 4.0, 8.0, 1, 0),
        6 => (0.0, 12.0, 4.0, 4.0, -1, 1),
        7 => (4.0, 12.0, 8.0, 4.0, 0, 1),
        8 => (12.0, 12.0, 4.0, 4.0, 1, 1),
        _ => unreachable!("nine-slice index"),
    }
}

/// The 4-slice sub-quad grid (`Main.cs:54731-54742`, `:54476-54488`): four
/// 8×8 quadrants, TL/TR/BL/BR, the layout of `Lighting.GetColor4Slice`'s
/// row-major slice array.
const FOUR_SLICE_OFFSETS: [[f32; 2]; 4] = [[0.0, 0.0], [8.0, 0.0], [0.0, 8.0], [8.0, 8.0]];

/// `Lighting.GetColor`'s per-channel byte (`Lighting.cs:222-249`):
/// `float num = GlobalBrightness * 255f; (int)(c * num)` clamped to 255 —
/// the brightness fold is grouped BEFORE the colour multiply. Every flat cave
/// tint (`flat_cave_tint`, `ug_old_sheet_tint`, `cave_slice_mode`, `own`) and
/// every corner byte (`GetCornerColors`, whose `sum * (GlobalBrightness *
/// 63.75f)` equals `(sum / 4) * (GlobalBrightness * 255f)` because both
/// 0.25 and 4 are powers of two) starts from this byte, not the raw float.
fn lit_byte(v: f32, brightness: f32) -> i32 {
    (v * (brightness * 255.0)).min(255.0) as i32
}

/// `Lighting.GetColor9Slice` / `GetColor4Slice`'s per-channel byte
/// (`Lighting.cs:260-262`, `:396-398`): `(int)(255f * c * GlobalBrightness)`
/// — left-associative, unlike `GetColor`'s precomputed `GlobalBrightness * 255f`.
fn lit_byte_slice(v: f32, brightness: f32) -> i32 {
    ((255.0 * v) * brightness).min(255.0) as i32
}

/// Pick the rock/magma cell's light mode exactly as the C# thresholds do
/// (`Main.cs:54619-54621` / `:54369-54375`).
///
/// The gate is `Lighting.NotRetro`, every `Lighting.GetColor` byte `< 230`,
/// no `ugBackTransition` (rock only) and no `localShimmerAlpha` (rock only).
/// The 9-slice arm additionally requires the *centre* tile to be inactive; the
/// 4-slice arm has no activity gate. `q1`/`q2` are the `gfxQuality` thresholds
/// (`q1 = 140`, `q2 = 40` at the default quality 1.0, `Main.cs:54277-54278`).
fn cave_slice_mode(
    not_retro: bool,
    light: [f32; 3],
    brightness: f32,
    transition: f32,
    local_shimmer: f32,
    tile_active: bool,
    q1: i32,
    q2: i32,
) -> CaveLight {
    if !not_retro || transition != 0.0 || local_shimmer != 0.0 {
        return CaveLight::Flat;
    }
    // `Lighting.GetColor` folds `GlobalBrightness * 255` and truncates.
    let (r, g, b) = (
        lit_byte(light[0], brightness),
        lit_byte(light[1], brightness),
        lit_byte(light[2], brightness),
    );
    if r >= 230 || g >= 230 || b >= 230 {
        return CaveLight::Flat;
    }
    let over = |q: i32| {
        r > q || g as f64 > q as f64 * 1.1 || b as f64 > q as f64 * 1.2
    };
    if over(q1) && !tile_active {
        CaveLight::Slice9
    } else if over(q2) {
        CaveLight::Slice4
    } else {
        CaveLight::Flat
    }
}

/// A07-0051 / `Main.cs:54921-55108`: the modern dirt backdrop's per-cell light
/// arm. `!drawToScreen` takes `GetCornerColors` for every lit cell. Under
/// `drawToScreen` (Retro/Trippy at 1x zoom) the C# runs its own 9-slice arm
/// (`over(q1) && !tile.active() && WallLightAt && ugBackTransition == 0`; no
/// `NotRetro` gate — `drawToScreen` already implies it), else its 4-slice arm
/// (`over(q2) && ugBackTransition == 0`, no activity or wall-light gate),
/// else the flat cell. Shimmer > 0 or a dark cell always takes the flat arm.
fn dirt_cell_light(
    draw_to_screen: bool,
    local_shimmer: f32,
    light: [f32; 3],
    brightness: f32,
    tile_active: bool,
    wall_light: bool,
    transition: f32,
    q1: i32,
    q2: i32,
) -> CaveLight {
    if local_shimmer != 0.0 || !light_any_nonzero(light, brightness) {
        return CaveLight::Flat;
    }
    if !draw_to_screen {
        return CaveLight::Corners;
    }
    let (r, g, b) = (
        lit_byte(light[0], brightness),
        lit_byte(light[1], brightness),
        lit_byte(light[2], brightness),
    );
    let over = |q: i32| r > q || g as f64 > q as f64 * 1.1 || b as f64 > q as f64 * 1.2;
    if over(q1) && !tile_active && wall_light && transition == 0.0 {
        CaveLight::Slice9
    } else if over(q2) && transition == 0.0 {
        CaveLight::Slice4
    } else {
        CaveLight::Flat
    }
}

/// One sprite for one source span, honouring `SamplerState.PointClamp`
/// (`Main.cs:2774`): a source coordinate past the sheet's right edge repeats
/// the last column, so an overhanging span is split into the in-sheet part plus
/// a 1-px column strip stretched over the remainder. The C# never clamps the
/// source rect (`new Rectangle(16 * k + num4 + 16, ...)`, `Main.cs:54767`;
/// `16 * k + num6 + num2 + 16`, `:54464`), and the atlas cannot sample outside
/// the sheet rect without bleeding into the neighbouring page — hence the split
/// rather than a clamp.
#[allow(clippy::too_many_arguments)]
fn push_cave_span(
    r: &mut SpriteRenderer,
    wpos: [f32; 2],
    size: [f32; 2],
    sheet_w: f32,
    u0: f32,
    v0: f32,
    du: f32,
    dv: f32,
    sx: f32,
    sy: f32,
    sw: f32,
    sh: f32,
    color: [f32; 4],
) {
    let frac = |v: f32| (v - sx) / sw;
    let x0 = sx.max(0.0);
    let x1 = (sx + sw).min(sheet_w);
    // A07-0133: `DrawBackground`/`OldDrawBackground` run inside
    // `tileBatch.Begin()/End()` (`Main.cs:54272`, `:55586`): PointClamp even
    // under `drawToScreen`.
    if x1 > x0 {
        let (f0, f1) = (frac(x0), frac(x1));
        r.push_back_sprite_point_clamp(
            [wpos[0] + size[0] * f0, wpos[1]],
            [size[0] * (f1 - f0), size[1]],
            [
                u0 + du * x0,
                v0 + dv * sy,
                u0 + du * x1,
                v0 + dv * (sy + sh),
            ],
            color,
        );
    }
    // The tail past the sheet repeats the LAST source column (`PointClamp`).
    if sx + sw > sheet_w {
        let f0 = frac(sheet_w.max(sx));
        r.push_back_sprite_point_clamp(
            [wpos[0] + size[0] * f0, wpos[1]],
            [size[0] * (1.0 - f0), size[1]],
            [
                u0 + du * (sheet_w - 1.0),
                v0 + dv * sy,
                u0 + du * sheet_w,
                v0 + dv * (sy + sh),
            ],
            color,
        );
    }
}

/// The OLD-style overlay's tint (`Main.cs:55249-55256`, `:54781-54796`):
/// `Lighting.GetColor` returns a BYTE, the `backgroundColor` 0.9 re-truncates
/// it, `localShimmerAlpha` truncates it again, and only then does
/// `ugBackTransition` take its own truncation. The port's `LightMap` is
/// continuous, so the first two casts are rebuilt here and the
/// pre-transition byte is handed to [`super::bg_target::ug_crossfade_tint`];
/// the `+ 0.5` nudge keeps that helper's re-cast from dropping a LSB.
fn ug_old_sheet_tint(light: [f32; 3], brightness: f32, dim: f32, transition: f32) -> [f32; 4] {
    let channel = |v: f32| -> u8 {
        let lit = lit_byte(v, brightness) as u8; // `Lighting.GetColor` byte
        let shaded = (lit as f32 * 0.9) as u8; // `* backgroundColor` (0.9)
        (shaded as f32 * dim) as u8 // `* (1 - localShimmerAlpha)`
    };
    let byte = |b: u8| (b as f32 + 0.5) / 255.0;
    super::bg_target::ug_crossfade_tint(
        [
            byte(channel(light[0])),
            byte(channel(light[1])),
            byte(channel(light[2])),
            // `Color * (1 - shimmer)` truncates the opaque alpha too.
            byte((255.0 * dim) as u8),
        ],
        transition,
    )
}

/// The flat cave-arm tint (`Main.cs:54781-54787`, `:54508-54510`,
/// `:55100-55105`, `:55176-55183`, `:55220-55226`, `:54826-54830`): the
/// `Lighting.GetColor` byte, the `backgroundColor` 0.9 `(byte)` cast, then
/// `if (localShimmerAlpha > 0f) color *= 1f - localShimmerAlpha` — XNA
/// `Color * float` truncates every channel including alpha.
fn flat_cave_tint(light: [f32; 3], brightness: f32, shimmer: f32) -> [f32; 4] {
    let channel = |v: f32| -> u8 {
        let lit = lit_byte(v, brightness) as u8; // `Lighting.GetColor`
        let shaded = (lit as f32 * 0.9) as u8; // `(byte)((int)color.R * x)`
        (shaded as f32 * (1.0 - shimmer)) as u8 // `color *= 1f - alpha`
    };
    let alpha = (255.0 * (1.0 - shimmer)) as u8;
    [
        channel(light[0]) as f32 / 255.0,
        channel(light[1]) as f32 / 255.0,
        channel(light[2]) as f32 / 255.0,
        alpha as f32 / 255.0,
    ]
}

/// World-px top-left of a screen-space underground-backdrop point
/// (`Main.cs:54928`/`:55227`/`:54862`: `... + screenPosition` with
/// `GameViewMatrix.Zoom = Vector2.One` inside the layer target,
/// `WorldSceneLayerTarget.cs:52`). The pass is laid out in world px and the
/// background projection (or the target composite, `Main.cs:63919`) scales it
/// (A07-0007).
#[inline]
fn underground_wpos(camera: Vec2, screen: Vec2, pos: [f32; 2]) -> [f32; 2] {
    [
        camera.x + (pos[0] - screen.x * 0.5),
        camera.y + (pos[1] - screen.y * 0.5),
    ]
}

/// One 16x16 cell of the underground backdrop, lit by the world tile behind it.
///
/// `pos` is the screen-space top-left of the cell (C#'s
/// `bgStartX + num * i + 16 * k + num2`, `bgStartY + backgroundHeight * j + 16 * l`);
/// `sample` is the screen-space point the light is read at (C#'s `num3`). The original
/// reads the light at the *un-jittered* cell centre, so `sample.x = pos.x + 8 - num2`,
/// while the draw itself keeps the `num2` half-tile jitter.
#[allow(clippy::too_many_arguments)]
fn push_cave_cell(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    tex: &BgTex,
    sx: f32,
    sy: f32,
    pos: [f32; 2],
    sample: [f32; 2],
    light: &LightMap,
    bg_brightness: f32,
    fade: UgFade<'_>,
    row_j: i32,
    light_mode: CaveLight,
    world: &World,
    // `Main.shimmerAlpha` (`Main.cs:54260`) / `localShimmerAlpha` uses
    // (`:54786`, `:54921`, `:55103-55105`, `:55180-55182`, `:55223-55225`):
    // every FLAT arm multiplies the whole colour (alpha too) by
    // `1 - localShimmerAlpha`. The slice/corner arms are gated to shimmer 0.
    shimmer: f32,
) {
    if pos[0] >= screen.x || pos[1] >= screen.y || pos[0] + 16.0 <= 0.0 || pos[1] + 16.0 <= 0.0 {
        return;
    }
    // `Lighting.GetColor((int)((num3 + screenPosition.X) / 16f), ...)`: the light is read on
    // the *unscaled* grid (`Main.screenPosition = camera - screenSize / 2`), not at the tile
    // actually behind the pixel. The light map stores unscaled colours; the callback folds in
    // the (ramped) `GlobalBrightness` and `backgroundColor` (0.9). The flat path
    // truncates to the `GetColor` byte, applies the byte 0.9 multiply and the
    // shimmer byte cast (`flat_cave_tint`), while the J5-11 corner path
    // multiplies only the bottom corners (`Main.cs:54926-54927`);
    // `cave_cell_vertex_colors` owns that split.
    // `(int)((num3 + screenPosition.X) / 16f)` truncates toward zero (C#), so a
    // sample in (-16, 0) maps to tile 0, not -1.
    let sp = camera - screen * 0.5;
    let wx = ((sample[0] + sp.x) / TILE_PX) as i32;
    let wy = ((sample[1] + sp.y) / TILE_PX) as i32;
    let c = light.get(wx, wy);
    let du = (tex.uv[2] - tex.uv[0]) / tex.w;
    let dv = (tex.uv[3] - tex.uv[1]) / tex.h;
    // A07-0007 / `WorldSceneLayerTarget.cs:52` + `Main.cs:63919`: the target
    // render runs with `GameViewMatrix.Zoom = Vector2.One`, so `pos` is a world
    // offset and the cell is a plain 16 world-px quad; the composite (layer
    // target) / background projection (fused pass) scales it by `bg_zoom` /
    // `world_zoom` about the view centre.
    let wpos = underground_wpos(camera, screen, pos);
    let size = [16.0, 16.0];
    match light_mode {
        CaveLight::Flat => {
            push_cave_span(
                r,
                wpos,
                size,
                tex.w,
                tex.uv[0],
                tex.uv[1],
                du,
                dv,
                sx,
                sy,
                16.0,
                16.0,
                flat_cave_tint(c, bg_brightness, shimmer),
            );
        }
        CaveLight::Corners => {
            // `Main.cs:54921` / `:54925-54927`: the corner path runs only while
            // the centre cell's `Lighting.GetColor` byte is non-zero
            // (`localShimmerAlpha == 0f && (color.R > 0 || color.G > 0 ||
            // color.B > 0)`); a dark centre takes the flat arm (`:55098-55107`,
            // black at shimmer 0) and draws no old-sheet overlay.
            if !light_any_nonzero(c, bg_brightness) {
                push_cave_span(
                    r,
                    wpos,
                    size,
                    tex.w,
                    tex.uv[0],
                    tex.uv[1],
                    du,
                    dv,
                    sx,
                    sy,
                    16.0,
                    16.0,
                    flat_cave_tint(c, bg_brightness, shimmer),
                );
                return;
            }
            // `Main.cs:54925-54927`: four `GetCornerColors` vertex colours on
            // the cell quad, bottom corners ×`backgroundColor` 0.9. The dirt
            // pass always stays inside the sheet (`num = backgroundWidth - 32`),
            // so the corners quad keeps the clamped source rect (no split).
            // `Main.cs:54923-54929`: this arm draws no old-sheet overlay.
            let corners = light.corner4(wx, wy);
            let csx = sx.clamp(0.0, tex.w - 16.0);
            r.push_back_sprite_corners_point_clamp(
                wpos,
                size,
                [
                    tex.uv[0] + du * csx,
                    tex.uv[1] + dv * sy,
                    tex.uv[0] + du * (csx + 16.0),
                    tex.uv[1] + dv * (sy + 16.0),
                ],
                cave_cell_vertex_colors(corners, bg_brightness),
            );
            return;
        }
        CaveLight::Slice9 => {
            // `Main.cs:54724-54760` (rock) / `:54377-54466` (magma): nine
            // sub-quads. Both `color` (the centre `Lighting.GetColor` byte) and
            // each `GetColor9Slice` sample are bytes; the C# averages them with
            // integer division `(byte)((color.R + color3.R) / 2)`
            // (`:54704-54706`), and only then applies the 0.9
            // `backgroundColor` (`:54707-54709`). The slice applies only while
            // the matching neighbour tile is INACTIVE; the active arm keeps
            // `color3 = color`, and so does case 4 (`:54663-54668`, A07-0187).
            let slices = light.slice9_raw(wx, wy);
            let own = [
                lit_byte(c[0], bg_brightness),
                lit_byte(c[1], bg_brightness),
                lit_byte(c[2], bg_brightness),
            ];
            for (m, slice) in slices.iter().enumerate() {
                let (ox, oy, w, h, dx, dy) = nine_slice_layout(m);
                let neighbor_active = world
                    .tile(wx + dx, wy + dy)
                    .is_some_and(|t| t.active());
                let tint = slice9_sub_quad_tint(
                    m,
                    neighbor_active,
                    own,
                    [
                        lit_byte_slice(slice[0], bg_brightness),
                        lit_byte_slice(slice[1], bg_brightness),
                        lit_byte_slice(slice[2], bg_brightness),
                    ],
                );
                push_cave_sub_quad(
                    r, camera, screen, tex, sx, sy, pos, ox, oy, w, h, du, dv, tint,
                );
            }
            // The slice arms are gated on `ugBackTransition == 0`, so there is
            // no old-sheet overlay to draw.
            return;
        }
        CaveLight::Slice4 => {
            // `Main.cs:54722-54760` (rock) / `:54467-54496` (magma): four 8×8
            // quadrants; `GetColor4Slice` picks the darker axis neighbour and
            // quantizes it to a byte, then the C# averages it with the centre
            // byte (`(byte)((color.R + color6.R) / 2)`, `:54744-54746`).
            let slices = light.quad4_raw(wx, wy);
            let own = [
                lit_byte(c[0], bg_brightness),
                lit_byte(c[1], bg_brightness),
                lit_byte(c[2], bg_brightness),
            ];
            for (n, slice) in slices.iter().enumerate() {
                let [ox, oy] = FOUR_SLICE_OFFSETS[n];
                let tint = slice_sub_quad_tint(
                    own,
                    [
                        lit_byte_slice(slice[0], bg_brightness),
                        lit_byte_slice(slice[1], bg_brightness),
                        lit_byte_slice(slice[2], bg_brightness),
                    ],
                );
                push_cave_sub_quad(
                    r, camera, screen, tex, sx, sy, pos, ox, oy, 8.0, 8.0, du, dv, tint,
                );
            }
            return;
        }
    }
    // `Main.cs:54789-54797`: the OLD style's sheet draws over the new one while
    // `ugBackTransition > 0`, every channel (incl. alpha) byte-truncated by the
    // transition. The tint is the same lit colour the base cell just drew
    // (`color7 = color6` AFTER the 0.9 multiply and the `1 - localShimmerAlpha`
    // dim at `:54786`), so the port rebuilds the two earlier byte casts in
    // `ug_old_sheet_tint` and lets it hand the last one to
    // `bg_target::ug_crossfade_tint`. The row pitch is the OLD
    // sheet's (`backgroundHeight[oldBackTexture[slot]] * j`); the source rect,
    // jitter and sample point stay the NEW pass's.
    if fade.transition > 0.0 && let Some(old) = fade.sheet {
        let pos_y = pos[1] + (fade.old_pitch - tex.h) * row_j as f32;
        if pos_y < screen.y && pos_y + 16.0 > 0.0 {
            let ou = (old.uv[2] - old.uv[0]) / old.w;
            let ov = (old.uv[3] - old.uv[1]) / old.h;
            // `color *= 1f - localShimmerAlpha` (`Main.cs:54786`) dims the lit
            // colour BEFORE the old-sheet overlay derives from it.
            let a = 1.0 - shimmer;
            push_cave_span(
                r,
                [wpos[0], camera.y + (pos_y - screen.y * 0.5)],
                size,
                old.w,
                old.uv[0],
                old.uv[1],
                ou,
                ov,
                sx,
                sy,
                16.0,
                16.0,
                ug_old_sheet_tint(c, bg_brightness, a, fade.transition),
            );
        }
    }
}

/// `(byte)((color.R + color3.R) / 2)` (`Main.cs:54704-54706`,
/// `:54458-54460`, `:55015-55017`): integer average of two
/// `Lighting.GetColor` bytes (truncation toward zero = floor here; both are
/// non-negative bytes).
fn slice_sub_quad_tint(own: [i32; 3], slice: [i32; 3]) -> [i32; 3] {
    [
        (own[0] + slice[0]) / 2,
        (own[1] + slice[1]) / 2,
        (own[2] + slice[2]) / 2,
    ]
}

/// A07-0187 / `Main.cs:54663-54668` (`:54417-54422`, `:55994-55999`,
/// `:56281-56286`): `case 4` of the 9-slice loop leaves `color3 = color`, so
/// the 8x8 centre sub-quad keeps the plain `Lighting.GetColor` byte and never
/// reads `GetColor9Slice[4]` (whose left-associative byte cast can differ by
/// one LSB from `GetColor`'s). Every other sub-quad averages with its slice
/// only while the matching neighbour tile is inactive.
fn slice9_sub_quad_tint(
    m: usize,
    neighbor_active: bool,
    own: [i32; 3],
    slice: [i32; 3],
) -> [i32; 3] {
    if m == 4 || neighbor_active {
        own
    } else {
        slice_sub_quad_tint(own, slice)
    }
}

/// The averaged 9-/4-slice byte after the `backgroundColor` 0.9 re-truncation
/// (`(byte)((float)(int)color2.R * x)`, `Main.cs:54707-54709` / `:54461-54463`).
fn cave_sub_quad_tint(avg: [i32; 3]) -> [f32; 4] {
    let byte = |b: i32| ((b as f32 * 0.9) as u8) as f32 / 255.0;
    [byte(avg[0]), byte(avg[1]), byte(avg[2]), 1.0]
}

/// Push one rock/magma 9-/4-slice sub-quad (J5-11). The caller's `sx`/`sy`
/// already carry the pass's half-tile jitter, so the sub-quad is a plain
/// `(offset, size)` shift of the cell (`Main.cs:53248`/`:53288`, `:53002`/`:53033`).
/// `tint` is the already byte-averaged `Lighting.GetColor` colour.
#[allow(clippy::too_many_arguments)]
fn push_cave_sub_quad(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    tex: &BgTex,
    sx: f32,
    sy: f32,
    pos: [f32; 2],
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    du: f32,
    dv: f32,
    tint: [i32; 3],
) {
    // World px like the parent cell (`WorldSceneLayerTarget.cs:52`, A07-0007).
    let wpos = underground_wpos(camera, screen, [pos[0] + ox, pos[1] + oy]);
    let size = [w, h];
    push_cave_span(
        r,
        wpos,
        size,
        tex.w,
        tex.uv[0],
        tex.uv[1],
        du,
        dv,
        sx + ox,
        sy + oy,
        w,
        h,
        cave_sub_quad_tint(tint),
    );
}

/// The dirt backdrop cell's four vertex tints (J5-11, `Main.cs:54923-54928`):
/// `Lighting.GetCornerColors` (`Lighting.cs:297-382`) quantizes each corner's
/// four-sample sum × `GlobalBrightness * 63.75` to a BYTE (truncated, capped at
/// 255), then the C# multiplies ONLY the bottom corners by `backgroundColor`
/// 0.9 — `new Color(byteVector * backgroundColor)` truncates the byte again
/// (`Main.cs:54926-54927`). Order TL, TR, BL, BR. Pure so the corner geometry
/// is test-pinned without a GPU.
fn cave_cell_vertex_colors(corners: [[f32; 3]; 4], bg_brightness: f32) -> [[f32; 4]; 4] {
    let corner = |c: [f32; 3], bottom: f32| {
        let byte = |v: f32| -> f32 {
            let lit = lit_byte(v, bg_brightness) as u8; // `GetCornerColors` byte
            ((lit as f32 * bottom) as u8) as f32 / 255.0
        };
        [byte(c[0]), byte(c[1]), byte(c[2]), 1.0]
    };
    [
        corner(corners[0], 1.0),
        corner(corners[1], 1.0),
        corner(corners[2], 0.9),
        corner(corners[3], 0.9),
    ]
}

/// `Main.GetRockTransitionPoint` (`Main.cs:54550-54560`): first rock-backdrop
/// row, in **world** pixels.
///
/// ```text
/// num  = ((int)rockLayer - (int)worldSurface) * 16   (each row truncated first)
/// num2 = num / backgroundHeight[2]; if (num % h != 0) num2++
/// return (int)worldSurface * 16 + num2 * h + 32
/// ```
fn get_rock_transition_point(world: &World, block: f32) -> f32 {
    let block = (block as f64).max(1.0);
    // `Main.cs:54552`: the two rows are cast to int BEFORE the difference, so a
    // fractional layer line is dropped per-row, not from the difference.
    let num = (world.rock_layer as i32 - world.world_surface as i32) as f64 * 16.0;
    let mut blocks = (num / block) as i32;
    if num.rem_euclid(block) != 0.0 {
        blocks += 1;
    }
    ((world.world_surface as i32) as f64 * 16.0 + blocks as f64 * block + 32.0) as f32
}

/// Screen-space anchors of the underground backdrop, split out so the layout can be
/// unit-tested without a GPU.
///
/// A07-0007 / `WorldSceneLayerTarget.cs:49-52,60-62`: `UpdateContent` renders the
/// backdrop with `Main.GameViewMatrix.Zoom = Vector2.One` (zoom 1, world px:
/// `Main.screenPosition` and `Main.screenWidth/Height` = the unpadded target) and
/// the target is composited scaled by GameViewMatrix (`Main.cs:63919`). The layout
/// is therefore zoom-free: the scaling comes from the background projection /
/// composite, never from a `/ zoom` divide inside the passes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct UndergroundBgLayout {
    /// Backdrop top-left in world px: `camera - screenSize / 2`
    /// (`Main.screenPosition` inside the zoom-1 target; `camera` is the view
    /// centre, so the fused frame path and the layer/capture callbacks share
    /// this one form).
    screen_pos: Vec2,
    /// `DrawBackground_SurfaceTransitionBackground` `bgTopY = worldSurface*16 - screenPosition.Y`.
    transition_top: f32,
    /// `DrawBackground_DirtBackground` `bgTopY = worldSurface*16 - screenPosition.Y + 16`.
    dirt_top: f32,
    /// `Main.Camera.ScaledPosition.Y + screenHeight`: the dirt sheet is clamped at the
    /// rock transition while this bottom edge is below `GetRockTransitionPoint`.
    /// Inside the target `GameViewMatrix.Translation` is zero (`Zoom = One`,
    /// `WorldSceneLayerTarget.cs:52`), so `ScaledPosition.Y = screen_pos.y` and the
    /// bottom edge is `camera.y + screen.y / 2` (the world view's
    /// `screenSize.Y / 2 * (1 - 1 / zoom)` translation does not apply here).
    scaled_bottom: f32,
    /// Effective `Main.offScreenRange` (`live_offscreen_range`), threaded from the
    /// frame so `pass_prologue` and the dirt visibility pad follow `drawToScreen`
    /// and any `InitTargets` clamp.
    offscreen_range: f32,
}

fn underground_bg_layout(
    world: &World,
    camera: Vec2,
    screen: Vec2,
    offscreen_range: f32,
) -> UndergroundBgLayout {
    let screen_pos = camera - screen * 0.5;
    let transition_top = world.world_surface as f32 * TILE_PX - screen_pos.y;
    UndergroundBgLayout {
        screen_pos,
        transition_top,
        dirt_top: transition_top + 16.0,
        // `Camera.ScaledPosition.Y + screenHeight` with `GameViewMatrix.Zoom = One`
        // (`WorldSceneLayerTarget.cs:52`): `Main.screenPosition.Y + screenHeight`.
        scaled_bottom: camera.y - screen.y * 0.5 + screen.y,
        offscreen_range,
    }
}

/// Effective `Main.offScreenRange` for this frame's underground passes: `0`
/// while `drawToScreen` (`ReleaseTargets` sets `offScreenRange = 0`,
/// `Main.cs:59726`), otherwise `InitTargets`' 192 clamped to
/// `(_renderTargetMaxSize - num) / 2` (`Main.cs:59802-59806`). The passes
/// render into a target padded by this on every side
/// (`WorldSceneLayerTarget.cs:49-57`) and draw everything `+drawOffset` into it;
/// the port renders the unpadded viewport, so `pass_prologue` subtracts the pad
/// from the tiling phase (the target's `-offScreenRange` composite offset) and
/// grows `bgLoops` by `2 * offScreenRange / block_w`; the pad also survives in
/// the visibility padding of the dirt sheet (`Main.cs:54873`).
pub(crate) fn live_offscreen_range(screen: Vec2, draw_to_screen: bool) -> f32 {
    if draw_to_screen {
        return 0.0;
    }
    tr_render::init_target_layout(
        (screen.x.max(0.0) as u32, screen.y.max(0.0) as u32),
        true,
        false,
        tr_render::RENDER_TARGET_MAX_HIDEF,
    )
    .offscreen_range as f32
}

/// The tiling state shared by the underground passes (`Main.bgStartX`, `Main.bgStartY`,
/// `Main.bgLoops`, `Main.bgLoopsY`, `Main.bgTopY`): `DrawBackground_DrawMagmaTransition`
/// consumes the `bgStartY`/`bgLoopsY` its caller `DrawBackground_DrawRockLayer` wrote.
#[derive(Default)]
struct BgPassState {
    start_x: f32,
    start_y: f32,
    loops: i32,
    loops_y: i32,
    top_y: f32,
}

/// The prologue every underground pass opens with (`bgStartX`/`bgLoops` plus the
/// half-tile source jitter): phase the 128 px tiling block against the screen's
/// left edge under `caveParallax`
/// (`bgStartX = (int)(-IEEERemainder(screenPosition.X * bgParallax + block, block)
/// - block / 2 - drawOffset.X)`, `Main.cs:54329-54330` and its per-pass twins),
/// then derive the
/// `num2`/`num4` source-rect jitter with the `-8 -> 8` snap (`Main.cs:54594-54598`,
/// `:54348-54352`, `:54896-54900`, `:55118-55122`, `:55212-55216`). Shared so the
/// five passes cannot drift apart; a plain struct, no indirection in the hot path.
struct PassPrologue {
    start_x: f32,
    loops: i32,
    /// The half-tile source-rectangle jitter (`diff` in the original).
    jitter: f32,
}

fn pass_prologue(
    screen: Vec2,
    screen_pos: Vec2,
    block_w: f32,
    cave_parallax: f32,
    off_screen_range: f32,
) -> PassPrologue {
    // `bgStartX = (int)(-IEEERemainder(...) - block/2) - (int)drawOffset.X`
    // (`Main.cs:54329`, `:54578`, `:54817`, `:54879`, `:55116`, `:55163`,
    // `:55202`): every underground pass phases the tiling against the PADDED
    // target. The target is composited at `-offScreenRange`
    // (`Graphics/WorldSceneLayerTarget.cs:57`), so the visible phase is
    // `bgStartX + offScreenRange` — i.e. the port, drawing unpadded visible
    // coordinates, must subtract the effective `off_screen_range` from the
    // remainder.
    let rem = ieee_remainder_f64(
        block_w as f64 + (screen_pos.x as f64) * (cave_parallax as f64),
        block_w as f64,
    );
    let start_x = (0.0 - rem - (block_w as i32 / 2) as f64 - off_screen_range as f64) as i32 as f32;
    // `bgLoops = (screenWidth + (int)drawOffset.X * 2) / num + 2` (`:54330` etc):
    // the extra 2*offScreenRange of width covers the west-shifted start.
    let loops = ((screen.x + 2.0 * off_screen_range) / block_w) as i32 + 2;
    // `Math.Round(0f - (float)Math.IEEERemainder((float)bgStartX + screenPosition.X, 16.0))`:
    // the float sum is widened to double for the remainder, cast back to float
    // and rounded half-to-even (`:54348`, `:54594`, `:54896`, `:55118`, `:55212`).
    let mut jitter = round_half_even(
        -(ieee_remainder_f64((start_x + screen_pos.x) as f64, 16.0) as f32),
    );
    if jitter as i32 == -8 {
        jitter = 8.0;
    }
    PassPrologue {
        start_x,
        loops,
        jitter,
    }
}

/// The old dirt sheet's `ugBackTransition` prologue (`Main.cs:55113-55122`):
/// recomputed whenever the fade is active — BEFORE the `num11 < bgLoopsY`
/// loop — so the band at `:55165-55184` reuses the OLD sheet's jitter even
/// when `loops_y <= 0` leaves the overlay loop empty. Returns
/// `(onum, start_x, loops, jitter)`; `None` when the fade is off, the old
/// sheet is unresolved, or its block collapses below 16 px.
fn old_dirt_fade_prologue(
    old_transition: f32,
    old_sheet_w: Option<f32>,
    screen: Vec2,
    screen_pos: Vec2,
    cave_parallax: f32,
    off_screen_range: f32,
) -> Option<(f32, f32, i32, f32)> {
    if old_transition <= 0.0 {
        return None;
    }
    let onum = old_sheet_w? - 32.0;
    if onum < 16.0 {
        return None;
    }
    let p = pass_prologue(screen, screen_pos, onum, cave_parallax, off_screen_range);
    Some((onum, p.start_x, p.loops, p.jitter))
}

/// `Main.DrawBackground_UpdateBackgroundStyles` (`Main.cs:55262`): the
/// `_drawBackground_backTexture[0..7]` sheet table. The style pick
/// (`DrawBackground_PickUndergroundBackgroundStyle`, `Main.cs:55495`) is LIVE
/// since W4-g72 final: `draw_background` builds a `BgStylePickInput` from the
/// World's rolled/persisted cave arrays + the frame's `SceneMetrics` and the
/// picked style feeds `bg_styles::background_style_sheets` (the full 22-case
/// table). The per-biome `Background_<id>` pages are packed for the whole
/// table in the world half (`assets::underground_bg_sheet_ids`) and
/// `back_texture` resolves each id to its own page
/// (`SkyAssets::underground_pages`). `hellBackStyle` (a per-world roll,
/// `WorldGen.cs:8194`) selects the animated magma sheets
/// (`Main.cs:54000-54008`) — those three ride the static half.
fn draw_background_update_background_styles(
    style: i32,
    world: &World,
) -> [usize; 7] {
    let back = super::bg_styles::background_style_sheets(
        style,
        world.ice_back_style as i32,
        world.jungle_back_style as i32,
        world.hell_back_style as i32,
        world.world_id,
    );
    back.map(|id| id as usize)
}

/// `_drawBackground_backTexture` id → the port's decoded sheet (`LoadBackground`,
/// `Main.cs:60679`, fills `backgroundWidth`/`backgroundHeight` from the texture).
/// The classic slot ids resolve from their dedicated static handles; every
/// per-biome id resolves to its own `Background_<id>` page
/// (`SkyAssets::underground_pages`, `Main.cs:55471-55477`) — never a classic
/// stand-in.
fn back_texture(sky: &SkyAssets, id: usize) -> Option<&BgTex> {
    match id {
        1 => sky.underground_transition.as_ref(),
        2 => sky.underground.as_ref(),
        3 => sky.rock.as_ref(),
        4 => sky.rock_band.as_ref(),
        6 => sky.magma_transition.as_ref(),
        125..=127 => sky.magma[id - 125].as_ref(),
        185..=187 => sky.hell_bottom[id - 185].as_ref(),
        _ => sky.underground_pages.get(&id),
    }
}

/// `Main.WallLightAt(i, j, showInvisibleWalls)` (`Main.cs:56669-56681`): a wall
/// transmits sky light when `Main.wallLight[tile.wall]` holds; otherwise the cell
/// still counts while it carries the Echo coating (`tile.invisibleWall()`) and the
/// invisible walls are NOT being shown. The coating IS set in the original —
/// `WorldGen.DoCoatEverythingEcho` (`WorldGen.cs:966/970/976`) and the `.wld` load
/// (`IO/WorldFile.cs:2672`) — so the old "never set, table alone decides" shortcut
/// dropped the arm; an Echo-coated wall must keep lighting the parallax backdrop
/// exactly like a lit wall does. `show_invisible_walls` is
/// `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:59650-59657`): the port has no
/// Echo Monolith / see-invisible accessory yet, so it rides the `TR_SHOW_INVISIBLE`
/// A/B pin (`env::show_invisible`), false in normal play.
fn wall_light_at(world: &World, x: i32, y: i32, show_invisible_walls: bool) -> bool {
    use tr_core::tiledata::{WALL_COUNT, WALL_LIGHT};
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if (t.wall as usize) < WALL_COUNT && WALL_LIGHT[t.wall as usize] {
        return true; // Main.cs:56672-56680: wallLight[wall] -> true
    }
    if !show_invisible_walls {
        return world.invisible_wall(x, y); // Main.cs:56676: tile.invisibleWall()
    }
    false // Main.cs:56678
}

/// `Main.ShouldDrawBackgroundTileAt` (`Main.cs:56636-56662`): with a non-zero
/// parallax the wall light of the horizontal neighbours counts too (`:56652`);
/// at zero parallax only the cell itself (`:56657`). Both arms read the same
/// `WallLightAt(i, j, ShouldShowInvisibleBlocksAndWalls())` (`:56664-56667`).
fn should_draw_background_tile_at(
    world: &World,
    x: i32,
    y: i32,
    cave_parallax: f32,
    show_invisible_walls: bool,
) -> bool {
    if cave_parallax != 0.0 {
        wall_light_at(world, x, y, show_invisible_walls)
            || wall_light_at(world, x - 1, y, show_invisible_walls)
            || wall_light_at(world, x + 1, y, show_invisible_walls)
    } else {
        wall_light_at(world, x, y, show_invisible_walls)
    }
}

/// `WorldGen.InWorld(x, y, 0)` (`WorldGen.cs:9688`): the two-arg overload used by
/// the dirt base pass (`Main.cs:54913`).
fn in_world_0(world: &World, x: i32, y: i32) -> bool {
    x >= 0 && x < world.width && y >= 0 && y < world.height
}

/// `WorldGen.InWorld(x, y, 1)` (`WorldGen.cs:9688`).
fn in_world_1(world: &World, x: i32, y: i32) -> bool {
    x >= 1 && x < world.width - 1 && y >= 1 && y < world.height - 1
}

/// `color.R != 0` for the byte colour `Lighting.GetColor` returns: the engine keeps
/// light as bytes, so a channel below one step (`1/255` after the GlobalBrightness
/// fold) truncates to zero.
fn light_channel_nonzero(c: f32, brightness: f32) -> bool {
    c * (brightness * 255.0) >= 1.0
}

/// Any channel lit (`color.R > 0 || color.G > 0 || color.B > 0`).
fn light_any_nonzero(light: [f32; 3], brightness: f32) -> bool {
    light_channel_nonzero(light[0], brightness)
        || light_channel_nonzero(light[1], brightness)
        || light_channel_nonzero(light[2], brightness)
}

/// Every channel lit (`color.R != 0 && color.G != 0 && color.B != 0`).
fn light_all_nonzero(light: [f32; 3], brightness: f32) -> bool {
    light_channel_nonzero(light[0], brightness)
        && light_channel_nonzero(light[1], brightness)
        && light_channel_nonzero(light[2], brightness)
}

/// The cell skip chain of `DrawBackground_DrawRockLayer` (`Main.cs:54615`, in
/// `:54562`): a cell is skipped when it is covered by an active tile but still
/// lit, when it is fully dark, or when it has no light wall and the parallax
/// is zero.
fn rock_cell_skipped(
    should_draw: bool,
    wall_light: bool,
    cave_parallax: f32,
    light: [f32; 3],
    brightness: f32,
) -> bool {
    (!should_draw && light_all_nonzero(light, brightness))
        || !light_any_nonzero(light, brightness)
        || (!wall_light && cave_parallax == 0.0)
}

/// The variant in `DrawBackground_DrawMagmaLayer` (`Main.cs:54369`, in `:54317`):
/// the fully-dark skip only reaches down to `maxTilesY - 300`, so the deepest
/// hell rows draw even when black.
fn magma_cell_skipped(
    should_draw: bool,
    wall_light: bool,
    cave_parallax: f32,
    light: [f32; 3],
    brightness: f32,
    row: i32,
    max_rows: i32,
) -> bool {
    (!should_draw && light_all_nonzero(light, brightness))
        || (!light_any_nonzero(light, brightness) && row <= max_rows - 300)
        || (!wall_light && cave_parallax == 0.0)
}

/// `Main.magmaBGFrameCounter` (`Main.cs:63923-63931`) / `Main.magmaBGFrame`:
/// the C# `DoDraw` bumps this static once per IN-WORLD rendered frame (not
/// once per 60 Hz tick; the `gameMenu` `:63822-63835`, `onlyDrawFancyUI`
/// `:63837-63847` and `mapFullscreen` `:63852-63886` early returns skip it —
/// A07-0139), independent of how often `RenderBackground` re-renders its
/// target, flips `magmaBGFrame` every 8 draws and wraps it at 3. The tick is
/// [`tick_magma_bg_frame`], called once per in-world frame before the world
/// draw (`app/frame/draw.rs`); `draw_background` only reads the latched frame.
static MAGMA_BG_FRAME_COUNTER: AtomicU32 = AtomicU32::new(0);

/// The frame [`tick_magma_bg_frame`] latched for the current draw.
static MAGMA_BG_FRAME_NOW: AtomicU32 = AtomicU32::new(0);

/// `Main.magmaBGFrame` for `draws` = the number of PRIOR draws (0-based draw
/// index): `DoDraw` draws the background FIRST, then bumps the counter:
/// `magmaBGFrameCounter++; if (magmaBGFrameCounter >= 8) { = 0; magmaBGFrame++;
/// if (magmaBGFrame >= 3) = 0; }` (`Main.cs:63923-63931`), so the n-th draw
/// (1-based) reads `((n - 1) / 8) % 3` — one frame advance every 8 draws,
/// wrapping at 3. Pure so the cadence is pinned without touching the static.
fn magma_bg_frame(draws: u32) -> usize {
    ((draws / 8) % 3) as usize
}

/// One `DoDraw` tick of [`MAGMA_BG_FRAME_COUNTER`] (see [`magma_bg_frame`]):
/// latches the frame for THIS draw from the pre-increment count — the C#
/// bump happens AFTER `DrawBackground` (`Main.cs:63914`, `:63923-63931`).
/// Called ONCE per in-world rendered frame (`Main.cs:63923`, past the
/// gameMenu/mapFullscreen returns), never from `draw_background` itself.
pub(crate) fn tick_magma_bg_frame() {
    let frame = magma_bg_frame(MAGMA_BG_FRAME_COUNTER.fetch_add(1, Ordering::Relaxed));
    MAGMA_BG_FRAME_NOW.store(frame as u32, Ordering::Relaxed);
}

/// The frame latched for the current draw by [`tick_magma_bg_frame`].
fn current_magma_bg_frame() -> usize {
    MAGMA_BG_FRAME_NOW.load(Ordering::Relaxed) as usize
}

/// `Main.gfxQuality` (`Main.cs:1036`, default `1f`): the live adaptive-quality
/// static the cave-smoothing thresholds read (`Main.cs:54277-54278`). C# mutates
/// it from the fps loop (`Main.cs:17240-17257`) and the `qaStyle` arms
/// (`Main.cs:17329-17340`); the port mirrors every write from
/// `world_sim::gfx_quality::GfxQuality` ([`set_live_gfx_quality`]).
static LIVE_GFX_QUALITY: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0f32

/// Mirror the live `app.gfx_quality.quality` into [`LIVE_GFX_QUALITY`]
/// (`GfxQuality::count_frame` / `GfxQuality::apply`).
pub(crate) fn set_live_gfx_quality(q: f32) {
    LIVE_GFX_QUALITY.store(q.to_bits(), Ordering::Relaxed);
}

/// The live `Main.gfxQuality` ([`LIVE_GFX_QUALITY`]).
fn live_gfx_quality() -> f32 {
    f32::from_bits(LIVE_GFX_QUALITY.load(Ordering::Relaxed))
}

/// `Main.cs:54277-54278`: the 9-/4-slice cave smoothing thresholds from the
/// live `gfxQuality`: `q = (int)(255*(1-gfxQuality) + 140*gfxQuality)`,
/// `q2 = (int)(200*(1-gfxQuality) + 40*gfxQuality)` (1.0 -> 140/40,
/// 0.0 -> 255/200).
fn rock_slice_thresholds(gfx_quality: f32) -> (i32, i32) {
    (
        (255.0 * (1.0 - gfx_quality) + 140.0 * gfx_quality) as i32,
        (200.0 * (1.0 - gfx_quality) + 40.0 * gfx_quality) as i32,
    )
}

/// `Lighting.GlobalBrightness` left after the `DrawBackground` passes:
/// `Main.cs:54305`/`:54312` writes `1.2 - 0.2*value` (`value` from
/// `Main.cs:54283-54284`) and `OldDrawBackground` writes its twin
/// `Main.cs:55864`/`:56632`; `Main.cs:63934` `DoDraw_WallsTilesNPCs` then draws
/// tiles/walls/entities with it. The default target path's `LightTiles`
/// (`Main.cs:63850` -> `Lighting.cs:109-116`) resets it to 1.2/1.0 before the
/// tiles, so only the `drawToScreen` arm (`:63912-63914`) and `DrawCapture`
/// (`:58537` then `:58540+`) observe the ramp.
static POST_BG_GLOBAL_BRIGHTNESS: AtomicU32 = AtomicU32::new(0x3f99_999a); // 1.2f32

/// Write the post-background `Lighting.GlobalBrightness` (`Main.cs:54312`).
pub(crate) fn set_post_bg_global_brightness(b: f32) {
    POST_BG_GLOBAL_BRIGHTNESS.store(b.to_bits(), Ordering::Relaxed);
}

/// The `Lighting.GlobalBrightness` the last `DrawBackground` left behind.
pub(crate) fn post_bg_global_brightness() -> f32 {
    f32::from_bits(POST_BG_GLOBAL_BRIGHTNESS.load(Ordering::Relaxed))
}

/// `Main.cs:54283-54284`/`:54305`: `value = clamp((screenPosition.Y -
/// screenHeight/2 + 200 - rockLayer*16)/300, 0, 1)` and the post-pass
/// brightness `1.2 - 0.2*value` (the C#'s `(float)((double)(f32 sum) -
/// rockLayer*16.0) / 300f`).
fn post_background_brightness(screen_pos_y: f32, screen_height: f32, rock_layer: f64) -> f32 {
    let half_h = (screen_height as i32 / 2) as f32;
    let top = (screen_pos_y - half_h + 200.0) as f64 - rock_layer * 16.0;
    let value = (top as f32 / 300.0).clamp(0.0, 1.0);
    1.2 - 0.2 * value
}

/// The value [`draw_background`] leaves in [`POST_BG_GLOBAL_BRIGHTNESS`] for
/// the frame: the early returns (`shimmer_alpha == 1.0`, `Main.cs:54261-54264`,
/// or an unresolved `Background_2` sheet) leave the incoming
/// `global_brightness`, otherwise the rock-layer ramp (`Main.cs:54305-54312`;
/// `OldDrawBackground` writes the same twin at `:55864`). Lets the capture's
/// tile layers — rendered BEFORE the `Background` layer by the offscreen order
/// (`render_to_targets_ordered` in `targets.rs`) — read the same value the
/// `Main.cs:58537` `DrawBackground` call leaves for `DrawWalls`/`DrawTiles`
/// (`:58540`/`:58574`/`:58599`) without depending on render order.
pub(crate) fn pending_post_bg_global_brightness(
    screen_pos_y: f32,
    screen_height: f32,
    rock_layer: f64,
    global_brightness: f32,
    shimmer_alpha: f32,
    has_dirt: bool,
) -> f32 {
    if shimmer_alpha == 1.0 || !has_dirt {
        return global_brightness;
    }
    post_background_brightness(screen_pos_y, screen_height, rock_layer)
}

/// `Lighting.GlobalBrightness` inside the background pass (`Main.cs:54282` with
/// `Lighting.cs:109-116`'s per-frame reset to 1.2, or 1.0 while the player is
/// blinded): `G*(1-num3) + 1*num3`, `num3 = clamp((screenTop - worldSurface*16)/300)`.
/// With `global_brightness = 1.2` that is `1.2 - 0.2*num3`; with the blind field
/// `1.0` the pass is a flat 1.0 everywhere.
fn background_brightness(screen_top: f32, world_surface: f64, global_brightness: f32) -> f32 {
    let num3 = ((screen_top - world_surface as f32 * TILE_PX) / 300.0).clamp(0.0, 1.0);
    global_brightness * (1.0 - num3) + num3
}

/// `Main.cs:54274-54276`: `magmaLayer` — the span below the surface, truncated to
/// whole 6-row blocks, minus 5 rows.
fn magma_layer_of(world: &World) -> f64 {
    let num2 = (((world.height - 330) as f64 - world.world_surface) / 6.0) as i32;
    world.world_surface + num2 as f64 * 6.0 - 5.0
}

/// `Main.DrawBackground` (`Main.cs:52798`): the underground background tree — surface
/// transition → dirt sheet → underworld black box → rock bands → magma — laid out in
/// unzoomed `Main.screenPosition` space and scrolled with `Main.caveParallax`. Every
/// 16x16 cell takes the light of the world tile it covers, tinted by the constant
/// `backgroundColor` (0.9, `Main.cs:52818`) under the `GlobalBrightness` ramp.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_background(
    r: &mut SpriteRenderer,
    camera: Vec2,
    // A07-0007 / `WorldSceneLayerTarget.cs:52`: the underground passes lay out
    // in world px at zoom 1 (the layer target renders with `GameViewMatrix.Zoom
    // = One`; the fused frame path runs through the back-range background
    // projection `bg_zoom`, the layer path through the world-zoom composite), so
    // the view zoom is no longer divided out here. Kept for the three call sites.
    _zoom: f32,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    light: &LightMap,
    // `Lighting.NotRetro` (`Lighting.cs:63-73`): `LightMode::Color`/`White`
    // enable the rock/magma 9-/4-slice cave-cell smoothing (J5-11).
    not_retro: bool,
    // `Main.caveParallax = 1f - (float)Main.bgScroll / 500f` (`Main.cs:50383`,
    // `:51643`), fed by the "Parallax" slider.
    cave_parallax: f32,
    // `Main`'s 60 Hz clock. The magma frame no longer derives from it: the C#
    // advances `magmaBGFrameCounter` once per `DoDraw` (`Main.cs:63923-63931`),
    // which the port keeps in [`MAGMA_BG_FRAME_COUNTER`]; the argument stays
    // for the (cross-file) call sites.
    _anim_time: f32,
    // `Main.hellBlackBoxBottom` (`Main.cs:2463`): carried across frames — the black
    // box consumes the value the previous frame's magma pass produced.
    hell_black_box_bottom: &mut f32,
    // `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:58023-58030`): the Echo
    // coating's see-invisible gate the wall-parallax `WallLightAt` reads. The port
    // has no Echo Monolith / accessory yet, so it rides the `TR_SHOW_INVISIBLE` pin.
    show_invisible_walls: bool,
    // `Main.SceneMetrics` (the frame's tile-window scan) — the style pick's
    // snow/jungle counts + zone flags (`Main.cs:54038-54093`). W4-g72 final.
    metrics: &tr_core::scene::SceneMetrics,
    // `Main.undergroundBackground`/`oldUndergroundBackground`/`ugBackTransition`
    // (`Main.cs:54286-54303`) — carried across frames like `hellBlackBoxBottom`.
    ug_back: &mut super::bg_styles::UgBackState,
    // `Main.shimmerAlpha` (`Main.cs:54260-54265`): 1 skips the whole pass, >0 kills
    // the cross-fade and dims every FLAT cave arm by `1 - alpha`.
    shimmer_alpha: f32,
    // `Main.BackgroundEnabled` (`Main.cs:54266-54270`): the settings' "Backgrounds"
    // toggle switches the pass to the legacy pre-1.4 renderer
    // `OldDrawBackground` (`Main.cs:55582-56634`), ported as
    // [`old_draw_background`] below.
    background_enabled: bool,
    // `Lighting.GlobalBrightness` (`Lighting.cs:109-116`, `Main.cs:54282`):
    // 1.2, or 1.0 while `Main.player[myPlayer].blind`. The base the
    // `background_brightness` ramp blends toward 1.0 (a17-bg-02-1/-08-1).
    global_brightness: f32,
    // Effective `Main.offScreenRange` / `drawOffset` (`Main.cs:54279`): 0 under
    // `drawToScreen`, else the live `InitTargets` clamp (`live_offscreen_range`).
    off_screen_range: f32,
    // `Main.drawToScreen` (`Main.cs:63436-63443`): Retro/Trippy lighting at 1x
    // zoom. A07-0051: the modern dirt pass's 9-/4-slice arms and per-cell
    // old-sheet overlay only run under `drawToScreen`.
    draw_to_screen: bool,
) {
    // The frame's magma index was latched by the DoDraw-equivalent tick
    // (`Main.cs:63923-63931`, [`tick_magma_bg_frame`]); the pass only reads
    // it, so a layer callback that re-renders every 4th frame does not slow
    // the magma animation.
    let frame = current_magma_bg_frame();
    // `Lighting.LightTiles` (`Main.cs:63850` -> `Lighting.cs:109-116`) reset
    // the live brightness to 1.2/1.0 right before this pass; the early returns
    // below (`Main.cs:54261-54270`) leave that value for the frame.
    set_post_bg_global_brightness(global_brightness);
    // `Main.cs:52800-52805`: full shimmer skips the pass and zeroes the fade.
    if shimmer_alpha == 1.0 {
        ug_back.transition = 0.0;
        return;
    }
    if !background_enabled {
        // `Main.cs:54266-54270`: `if (!BackgroundEnabled) { OldDrawBackground(); return; }`
        // — the legacy pre-1.4 underground backdrop (`Main.cs:55582-56634`).
        old_draw_background(
            r,
            camera,
            screen,
            world,
            sky,
            light,
            not_retro,
            cave_parallax,
            show_invisible_walls,
            metrics,
            ug_back,
            global_brightness,
            frame,
            off_screen_range,
            draw_to_screen,
        );
        return;
    }
    // `Main.backgroundHeight[2]` / the rock-transition snap keep reading the
    // DIRT sheet's dims even for non-classic styles (the C# loads
    // `Background_2` at boot and `GetRockTransitionPoint` reads its height);
    // the classic-set guard stays for that reason.
    let Some(dirt) = sky.underground else {
        return;
    };
    // A07-0007 / `WorldSceneLayerTarget.cs:49-52,60-62`: the backdrop is laid out in
    // world px at zoom 1 (`Main.GameViewMatrix.Zoom = Vector2.One` inside the target,
    // `Main.screenPosition = camera - screenSize / 2`), one fixed 16 px cell per tile,
    // and the composite / back-range background projection scales it about the view
    // centre (`Main.cs:63919`; `BackgroundViewMatrix.Zoom = ForcedMinimumZoom`).
    let layout = underground_bg_layout(world, camera, screen, off_screen_range);
    let screen_pos = layout.screen_pos;
    // `Main.cs:54280-54282`: the whole pass starts from
    // `Lighting.GlobalBrightness` (1.2, or 1.0 while `player[myPlayer].blind`,
    // `Lighting.cs:109-116`) blended toward 1.0 by
    // `num3 = clamp((screenPosition.Y - worldSurface*16)/300, 0, 1)`. The
    // caller threads the live field (a17-bg-02-1/-08-1).
    let bg_brightness = background_brightness(screen_pos.y, world.world_surface, global_brightness);
    // `Main.cs:54274-54276`: `magmaLayer` — see `magma_layer_of`.
    let magma_layer = magma_layer_of(world);
    // `Main.cs:54277-54278`: the rock/magma smoothing thresholds
    // `q = (int)(255*(1-gfxQuality) + 140*gfxQuality)`,
    // `q2 = (int)(200*(1-gfxQuality) + 40*gfxQuality)` from the LIVE
    // `Main.gfxQuality` (fps auto-scaler `Main.cs:17240-17257`, `qaStyle`
    // `:17329-17340`), mirrored by `GfxQuality` into `LIVE_GFX_QUALITY`.
    let gfx_quality = live_gfx_quality();
    let (q1, q2) = rock_slice_thresholds(gfx_quality);
    // `Main.cs:54279-54280`: `drawOffset` is `(offScreenRange, offScreenRange)`
    // unless `drawToScreen` (where `ReleaseTargets` already zeroed
    // `offScreenRange`, so the effective range is 0 either way);
    // `backgroundColor` is a flat 0.9 multiplier, folded into `push_cave_cell`.
    let draw_offset = Vec2::new(off_screen_range, off_screen_range);
    // `Main.cs:54281-54282`/`:54305`/`:54312`: after the passes C# writes
    // `Lighting.GlobalBrightness = 1.2 - 0.2*value` (`value = clamp((screenPosition.Y
    // - screenHeight/2 + 200 - rockLayer*16)/300, 0, 1)`, `:54283-54284`) for the
    // rest of the frame; the assignment sits after the magma pass below and
    // lands in `POST_BG_GLOBAL_BRIGHTNESS`.
    // `Main.cs:54285-54303`: `PickUndergroundBackgroundStyle` + the `ugBackTransition`
    // cross-fade — LIVE since W4-g72 final: the pick reads the World's rolled cave
    // arrays + the frame's SceneMetrics (`bg_style_pick_input`), the latch/decay
    // runs `ug_back_step`. W4-g72 closeout: the cross-fade OVERLAY draws
    // (`_drawBackground_oldBackTexture`) are WIRED too — the old-style table
    // resolves below and every pass draws its overlay while `transition > 0`.
    // Per-biome ids resolve to their own `Background_<id>` page
    // (`SkyAssets::underground_pages`, `Main.cs:55471-55477`); an unpacked
    // page skips that pass rather than drawing a classic stand-in.
    let picked = super::bg_styles::pick_underground_background_style(
        &super::bg_styles::bg_style_pick_input(
            world,
            metrics,
            [screen_pos.x, screen_pos.y],
            [screen.x, screen.y],
            magma_layer,
        ),
    );
    super::bg_styles::ug_back_step(ug_back, picked, shimmer_alpha);
    let back = draw_background_update_background_styles(ug_back.style, world);
    // `Main.DrawBackground_UpdateBackgroundStyles`' second switch run
    // (`Main.cs:55266-55272`): the OLD style's table, resolved once per frame.
    let old_back = draw_background_update_background_styles(ug_back.old_style, world);
    let old_sheets: [Option<&BgTex>; 7] = old_back.map(|id| back_texture(sky, id));
    let old = UgOld {
        sheets: old_sheets,
        h: old_sheets.map(|t| t.map_or(0.0, |t| t.h)),
        transition: ug_back.transition,
    };
    // W4-g72 final: the dirt pass draws `back[1]` (the picked style's dirt
    // sheet), not the pinned `Background_2` — the per-biome page resolves by
    // its real id (`SkyAssets::underground_pages`). The dims (`dirt.h` for the
    // rock snap / row pitch) keep reading `Background_2` like the C#'s
    // `backgroundHeight[2]`.
    let dirt_sheet = back_texture(sky, back[1]);
    let rock_transition_point = get_rock_transition_point(world, dirt.h);

    // `Main.cs:54286-54311`: transition → dirt → black box → rock → magma, in order —
    // the box paints first so the light-gated rock/magma cells draw over it.
    draw_background_surface_transition_background(
        r,
        camera,
        screen,
        world,
        sky,
        light,
        &back,
        &layout,
        cave_parallax,
        bg_brightness,
        shimmer_alpha,
        &old,
    );
    draw_background_dirt_background(
        r,
        camera,
        screen,
        world,
        sky,
        light,
        &back,
        &layout,
        rock_transition_point,
        cave_parallax,
        bg_brightness,
        shimmer_alpha,
        &dirt,
        dirt_sheet,
        &old,
        draw_to_screen,
        show_invisible_walls,
        q1,
        q2,
    );
    draw_background_draw_underworld_black_box(
        r,
        camera,
        screen,
        world,
        sky,
        magma_layer,
        screen_pos,
        draw_offset,
        *hell_black_box_bottom,
    );
    *hell_black_box_bottom = screen_pos.y + screen.y + 100.0; // Main.cs:52847
    let mut state = BgPassState::default();
    draw_background_draw_rock_layer(
        r,
        camera,
        screen,
        world,
        sky,
        light,
        shimmer_alpha,
        not_retro,
        magma_layer,
        q1,
        q2,
        draw_offset,
        &mut state,
        bg_brightness,
        &back,
        dirt.h,
        rock_transition_point,
        cave_parallax,
        frame,
        show_invisible_walls,
        &old,
    );
    draw_background_draw_magma_layer(
        r,
        camera,
        screen,
        world,
        sky,
        light,
        not_retro,
        magma_layer,
        q1,
        q2,
        draw_offset,
        &mut state,
        bg_brightness,
        &back,
        dirt.h,
        cave_parallax,
        frame,
        hell_black_box_bottom,
        show_invisible_walls,
        &old,
    );
    // `Main.cs:54305`/`:54312`: `Lighting.GlobalBrightness = 1.2 - 0.2*value`
    // (`value` from `Main.cs:54283-54284`) for the rest of the frame.
    set_post_bg_global_brightness(post_background_brightness(
        screen_pos.y,
        screen.y,
        world.rock_layer,
    ));
}

/// `Main.DrawBackground_SurfaceTransitionBackground` (`Main.cs:53736`): the single
/// `Background_1` row on the surface line, light per covered world tile.
#[allow(clippy::too_many_arguments)]
fn draw_background_surface_transition_background(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    light: &LightMap,
    back: &[usize; 7],
    layout: &UndergroundBgLayout,
    cave_parallax: f32,
    bg_brightness: f32,
    // `Main.shimmerAlpha` — the flat transition row dims by `1 - alpha`.
    shimmer_alpha: f32,
    old: &UgOld<'_>,
) {
    let Some(transition) = back_texture(sky, back[0]) else {
        return;
    };
    let screen_pos = layout.screen_pos;
    let surface_screen = layout.transition_top;
    let num = transition.w - 32.0;
    if num < 16.0 {
        return;
    }
    let PassPrologue {
        start_x,
        loops,
        jitter: n2,
    } = pass_prologue(screen, screen_pos, num, cave_parallax, layout.offscreen_range);
    // The surface row's overlay is NOT a per-cell twin — the C# runs a second
    // whole loop below (`Main.cs:53768-53797`), so the base cells draw with the
    // fade disabled.
    let no_fade = UgFade { sheet: None, transition: 0.0, old_pitch: 0.0 };
    for i in 0..loops {
        for j in 0..(num as i32 / 16) {
            let cell_x = start_x + num * i as f32 + 16.0 * j as f32;
            push_cave_cell(
                r,
                camera,
                screen,
                transition,
                16.0 * j as f32 + n2 + 16.0,
                0.0,
                [cell_x + n2, surface_screen],
                [cell_x + 8.0, surface_screen],
                light,
                bg_brightness,
                no_fade,
                0,
                CaveLight::Flat,
                world,
                shimmer_alpha,
            );
        }
    }
    // `Main.cs:53768-53797`: the surface row's overlay is a SECOND whole loop,
    // re-phased against the OLD sheet's own width (`num = old.Width() - 32`,
    // `bgStartX`/`bgLoops` recomputed, the jitter re-derived) — not a per-cell
    // twin. The light is re-read at the OLD loop's sample points; the fade
    // tint truncates every channel incl. alpha (`:53790-53794`).
    if old.transition <= 0.0 {
        return;
    }
    let Some(old_tex) = old.sheets[0] else {
        return;
    };
    let num = old_tex.w - 32.0;
    if num < 16.0 {
        return;
    }
    let PassPrologue {
        start_x,
        loops,
        jitter: n5,
    } = pass_prologue(screen, screen_pos, num, cave_parallax, layout.offscreen_range);
    for i in 0..loops {
        for j in 0..(num as i32 / 16) {
            let cell_x = start_x + num * i as f32 + 16.0 * j as f32;
            let sp = screen_pos;
            let wx = ((cell_x + 8.0 + sp.x) / TILE_PX) as i32;
            let wy = ((surface_screen + sp.y) / TILE_PX) as i32;
            let c = light.get(wx, wy);
            let color = ug_old_sheet_tint(c, bg_brightness, 1.0, old.transition);
            let du = (old_tex.uv[2] - old_tex.uv[0]) / old_tex.w;
            let sx = 16.0 * j as f32 + n5 + 16.0;
            // World px like the base cells (`WorldSceneLayerTarget.cs:52`, A07-0007);
            // A07-0133: inside `DrawBackground`'s `tileBatch` pass → PointClamp.
            r.push_back_sprite_point_clamp(
                underground_wpos(camera, screen, [cell_x + n5, surface_screen]),
                [16.0, 16.0],
                [
                    old_tex.uv[0] + du * sx,
                    old_tex.uv[1],
                    old_tex.uv[0] + du * (sx + 16.0),
                    old_tex.uv[1] + (old_tex.uv[3] - old_tex.uv[1]) / old_tex.h * 16.0,
                ],
                color,
            );
        }
    }
}

/// `Main.DrawBackground_DirtBackground` (`Main.cs:54865`): the `Background_2` dirt
/// sheet from one tile below the surface down to the rock transition, closed by the
/// `Background_4` band when the rock backdrop takes over (`Main.cs:55157-55195`).
#[allow(clippy::too_many_arguments)]
fn draw_background_dirt_background(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    light: &LightMap,
    back: &[usize; 7],
    layout: &UndergroundBgLayout,
    rock_transition_point: f32,
    cave_parallax: f32,
    bg_brightness: f32,
    // `Main.shimmerAlpha` — the flat dirt/band arms dim by `1 - alpha`.
    shimmer_alpha: f32,
    dirt: &BgTex,
    // W4-g72 final: the picked style's `back[1]` sheet (`TextureAssets.Background
    // [_drawBackground_backTexture[1]]`, `Main.cs:54878`/`:54928`); `None` only
    // when the page is not packed at all (the cells skip, the band below still
    // draws like the C#'s own missing-texture arm).
    dirt_sheet: Option<&BgTex>,
    old: &UgOld<'_>,
    // A07-0051: the C# dirt pass's `drawToScreen` slice arms (Retro/Trippy at
    // 1x), plus the `q1`/`q2` `gfxQuality` thresholds and the `WallLightAt`
    // invisible-wall flag the 9-slice arm reads.
    draw_to_screen: bool,
    show_invisible_walls: bool,
    q1: i32,
    q2: i32,
) {
    let screen_pos = layout.screen_pos;
    let surface_screen = layout.transition_top;
    // `Main.cs:54873`: vanilla still enters while the surface line is up to
    // `offScreenRange` (192) px below the screen bottom (the padded target's
    // overscan). Those cells are off-screen and clipped by `push_cave_cell`, so the
    // padding only matters for exactness, not for the visible picture.
    if surface_screen > screen.y + layout.offscreen_range {
        return;
    }
    // `Main.cs:54878`: the tiling block is sized from the SELECTED sheet
    // (`TextureAssets.Background[_drawBackground_backTexture[1]].Width() - 32`),
    // falling back to `Background_2`'s width only when the page is unresolved.
    let num = dirt_sheet.map_or(dirt.w, |s| s.w) - 32.0;
    if num < 16.0 {
        return;
    }
    let PassPrologue {
        start_x,
        loops,
        jitter: n2,
    } = pass_prologue(screen, screen_pos, num, cave_parallax, layout.offscreen_range);
    // `bgTopY = worldSurface * 16 - screenPosition.Y + 16` (Main.cs:54871).
    let top = layout.dirt_top;
    // `bgStartY`: `if (worldSurface * 16 < screenPosition.Y - 16)` the sheet is repeated
    // from above the screen (`(int)(IEEERemainder(bgTopY, h) - h)`), otherwise it starts
    // exactly one tile below the surface line (`(int)bgTopY`). The test is on
    // `screenPosition.Y`, NOT on `bgTopY`, so it still holds while the surface line is a
    // few tiles off the top of the screen. (Main.cs:54881-54900)
    let start_y = if world.world_surface as f32 * TILE_PX < screen_pos.y - 16.0 {
        (ieee_remainder_f64(top as f64, dirt.h as f64) - dirt.h as f64) as i32 as f32
    } else {
        top as i32 as f32
    };
    let mut loops_y = ((screen.y - start_y) / dirt.h) as i32 + 1;
    // `if (rockTransitionPoint < Main.Camera.ScaledPosition.Y + screenHeight - 16)`
    // clamps the dirt sheet at the rock transition (`GetRockTransitionPoint`,
    // `Main.cs:54891-54894`): the rock backdrop takes over below it
    // (`DrawBackground_DrawRockLayer`), so the dirt must not bleed into the caverns.
    // The row count is measured from `bgStartY` (the wrapped start above).
    let flag = rock_transition_point < layout.scaled_bottom - 16.0;
    if flag {
        // C#: `(int)(rockTransitionPoint - screenPosition.Y - bgStartY) / backgroundHeight[2]`
        // — the numerator is truncated to `int` *before* the (integer) division.
        loops_y = ((rock_transition_point - screen_pos.y - start_y) as i32) / (dirt.h as i32);
    }
    // The band below still draws when the row count collapses (`Main.cs:55166` gates on
    // its own top), so the cells run under an `if`, not an early return.
    //
    // A07-0051 / `Main.cs:54923-55108`: the per-cell old-sheet overlays INSIDE
    // the 9-/4-slice arms (`:55022-55030` / `:55070-55078`) are dead in the C#
    // — both arms require `ugBackTransition == 0f`. The live per-cell overlay
    // sits in the plain flat `else` arm (`:55087-55095`) under `drawToScreen`,
    // while the corner arm (`:54923-54929`, `!drawToScreen`) draws none; the
    // SECOND whole corner-lit loop below (`:55113-55156`) runs for both.
    let no_fade = UgFade { sheet: None, transition: 0.0, old_pitch: 0.0 };
    // `num2` is a single C# local: the band at `:55185-55192` reuses whatever
    // the last loop wrote — the dirt pass's jitter, or the old-sheet overlay's
    // when `ugBackTransition > 0` (`:55118`).
    let mut band_jitter = n2;
    if loops_y > 0 {
        if let Some(dirt_tex) = dirt_sheet {
            let rows = (dirt.h as i32 / 16).max(1);
            for i in 0..loops {
                for j in 0..loops_y {
                    for k in 0..(num as i32 / 16) {
                        for l in 0..rows {
                            let cell_x = start_x + num * i as f32 + 16.0 * k as f32;
                            let cell_y = start_y + dirt.h * j as f32 + 16.0 * l as f32;
                            // `Main.cs:54913`: `WorldGen.InWorld(num4, num5)` on
                            // the light sample (2-arg → fluff 0). The rock and
                            // magma loops gate the same way.
                            let sp = camera - screen * 0.5;
                            let wx = ((cell_x + 8.0 + sp.x) / TILE_PX) as i32;
                            let wy = ((cell_y + 8.0 + sp.y) / TILE_PX) as i32;
                            if !in_world_0(world, wx, wy) {
                                continue;
                            }
                            let c = light.get(wx, wy);
                            // `Main.cs:54921-55108` (A07-0051): corner path under
                            // `!drawToScreen`, the 9-/4-slice arms otherwise.
                            // C0921: the tile lookup and WallLightAt live only
                            // in the `drawToScreen` else-branch (and
                            // WallLightAt is short-circuited on !active), as
                            // in the C#; the default corner path reads neither.
                            let (tile_active, wall_light) = if draw_to_screen {
                                let active = world.tile(wx, wy).is_some_and(|t| t.active());
                                let wall = if active {
                                    false
                                } else {
                                    wall_light_at(world, wx, wy, show_invisible_walls)
                                };
                                (active, wall)
                            } else {
                                (false, false)
                            };
                            let light_mode = dirt_cell_light(
                                draw_to_screen,
                                shimmer_alpha,
                                c,
                                bg_brightness,
                                tile_active,
                                wall_light,
                                old.transition,
                                q1,
                                q2,
                            );
                            // `Main.cs:55087-55095`: the flat arm's per-cell old-sheet
                            // overlay (`localShimmerAlpha == 0` + lit cell, flat arm only).
                            let fade = if draw_to_screen
                                && shimmer_alpha == 0.0
                                && light_any_nonzero(c, bg_brightness)
                                && matches!(light_mode, CaveLight::Flat)
                            {
                                old.fade(1, dirt_tex.h)
                            } else {
                                no_fade
                            };
                            push_cave_cell(
                                r,
                                camera,
                                screen,
                                dirt_tex,
                                16.0 * k as f32 + n2 + 16.0,
                                16.0 * l as f32,
                                [cell_x + n2, cell_y],
                                [cell_x + 8.0, cell_y + 8.0],
                                light,
                                bg_brightness,
                                fade,
                                j,
                                light_mode,
                                world,
                                shimmer_alpha,
                            );
                        }
                    }
                }
            }
        }
    }
    // `Main.cs:55113-55156`: the dirt overlay — a SECOND whole loop over the
    // OLD sheet's own width, corner-lit (`GetCornerColors(.., ugBackTransition)`
    // scales the corner sum by the transition, `Lighting.cs:299`), every
    // corner's alpha `(byte)(255 * transition)` (`:55144-55148`). J5-11 feeds
    // the four corners as PER-VERTEX colours (`push_back_sprite_corners`) — the
    // transition rides each corner's rgb AND the alpha. The light gate is
    // `InWorld` + any-channel-nonzero (`:55134-55141`), NOT the base pass's
    // wall-light gate; the row count is the base pass's `bgLoopsY`.
    // `Main.cs:55113-55122`: the old-sheet prologue and the shared `num2`
    // jitter recompute run on `ugBackTransition > 0` alone — BEFORE the
    // `num11 < bgLoopsY` loop — so a collapsed `loops_y <= 0` still leaves the
    // OLD sheet's jitter for the band below (`:55184`).
    let old_fade = old_dirt_fade_prologue(
        old.transition,
        old.sheets[1].map(|t| t.w),
        screen,
        screen_pos,
        cave_parallax,
        layout.offscreen_range,
    );
    if let Some(f) = old_fade.as_ref() {
        band_jitter = f.3; // `:55118` overwrites the shared `num2`
    }
    if let Some((onum, osx, oloops, on2)) = old_fade {
        if let Some(old_tex) = old.sheets[1] {
            {
                let a = ((255.0 * old.transition) as u8) as f32 / 255.0;
                for i in 0..oloops {
                    for j in 0..loops_y {
                        for k in 0..(onum as i32 / 16) {
                            for l in 0..6 {
                                let sample_y = start_y + j as f32 * 96.0 + l as f32 * 16.0 + 8.0;
                                let cell_x = osx + onum * i as f32 + 16.0 * k as f32;
                                let tx = ((cell_x + 8.0 + screen_pos.x) / TILE_PX) as i32;
                                let ty = ((sample_y + screen_pos.y) / TILE_PX) as i32;
                                // Main.cs:55134: InWorld WITHOUT the 1 margin.
                                if tx < 0 || tx >= world.width || ty < 0 || ty >= world.height {
                                    continue;
                                }
                                let c = light.get(tx, ty);
                                if !light_any_nonzero(c, bg_brightness) {
                                    continue; // Main.cs:55141
                                }
                                let corners = light.corner4(tx, ty);
                                let k2 = bg_brightness * old.transition;
                                // `GetCornerColors(.., transition)` includes
                                // `GlobalBrightness` and the transition scale and
                                // packs each channel as a truncated byte clamped to
                                // 255 (`Lighting.cs:309-324`); every corner's alpha
                                // is `(byte)(255*t)`.
                                let vc = |c: [f32; 3]| {
                                    let byte = |v: f32| (lit_byte(v, k2) as u8) as f32 / 255.0;
                                    [byte(c[0]), byte(c[1]), byte(c[2]), a]
                                };
                                let cell_y = start_y + old_tex.h * j as f32 + 16.0 * l as f32;
                                let du = (old_tex.uv[2] - old_tex.uv[0]) / old_tex.w;
                                let dv = (old_tex.uv[3] - old_tex.uv[1]) / old_tex.h;
                                let sx = 16.0 * k as f32 + on2 + 16.0;
                                // World px like the base cells (A07-0007).
                                // A07-0133: `tileBatch` pass → PointClamp.
                                r.push_back_sprite_corners_point_clamp(
                                    underground_wpos(camera, screen, [cell_x + on2, cell_y]),
                                    [16.0, 16.0],
                                    [
                                        old_tex.uv[0] + du * sx,
                                        old_tex.uv[1] + dv * 16.0 * l as f32,
                                        old_tex.uv[0] + du * (sx + 16.0),
                                        old_tex.uv[1] + dv * (16.0 * l as f32 + 16.0),
                                    ],
                                    [vc(corners[0]), vc(corners[1]), vc(corners[2]), vc(corners[3])],
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    // `Main.cs:55157-55195`: one row of `Background_4` right above the rock
    // transition closes the gap the clamped dirt sheet leaves.
    if !flag {
        return;
    }
    let Some(band) = back_texture(sky, back[2]) else {
        return;
    };
    let num = 128.0; // Main.cs:55157 — the band block is 128 px wide
    let PassPrologue {
        start_x, loops, ..
    } = pass_prologue(screen, screen_pos, num, cave_parallax, layout.offscreen_range);
    let band_top = rock_transition_point - screen_pos.y - 16.0; // Main.cs:55165
    if !(band_top > -32.0) {
        return; // Main.cs:55166-55169
    }
    // Single-row pass: the overlay twin (`Main.cs:55185-55192`) has no `j`
    // row term — the fade's pitch never applies.
    let band_fade = old.fade(2, band.h);
    for i in 0..loops {
        for j in 0..(num as i32 / 16) {
            let cell_x = start_x + num * i as f32 + 16.0 * j as f32;
            push_cave_cell(
                r,
                camera,
                screen,
                band,
                16.0 * j as f32 + band_jitter + 16.0,
                0.0,
                [cell_x + band_jitter, band_top],
                [cell_x + 8.0, band_top],
                light,
                bg_brightness,
                band_fade,
                0,
                CaveLight::Flat,
                world,
                shimmer_alpha,
            );
        }
    }
}

/// `Main.DrawBackground_DrawUnderworldBlackBox` (`Main.cs:54844`): the solid black
/// rectangle painted under the rock/magma cells once the camera reaches the magma
/// layer, so their light-gated skips show black instead of the sky. The `remixWorld
/// && maxTilesX < 5000` skip (`Main.cs:54846`) is ported.
#[allow(clippy::too_many_arguments)]
fn draw_background_draw_underworld_black_box(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    magma_layer: f64,
    screen_pos: Vec2,
    draw_offset: Vec2,
    hell_black_box_bottom: f32,
) {
    // `Main.cs:54846`: the remix arm skips the box on small worlds
    // (`remixWorld && maxTilesX < 5000`).
    if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) && world.width < 5000 {
        return;
    }
    if !(magma_layer * 16.0 <= (screen_pos.y + screen.y) as f64) {
        return; // Main.cs:54846
    }
    let mut num = screen.y as i32 + 200; // Main.cs:54852
    let width = screen.x as i32 + 100; // Main.cs:54853
    // `Main.UnderworldLayer = maxTilesY - 200` (`Main.cs:2790`).
    let underworld_px = (world.height - 200) as f32 * 16.0;
    if underworld_px < screen_pos.y + screen.y {
        // `Main.cs:54854-54861`: stop at the previous frame's hell floor line; the
        // original adds `drawOffset.Y` and draws the box at target
        // `(0, 0, width, num)` with no `+ drawOffset`, composited at
        // `-offScreenRange`, so the visible quad starts at `-drawOffset`.
        let num2 = (hell_black_box_bottom - screen_pos.y + draw_offset.y) as i32;
        if num > num2 {
            num = num2;
        }
    }
    if num <= 0 {
        // XNA draws nothing for a non-positive height; this is the first frame's
        // `hellBlackBoxBottom == 0` case.
        return;
    }
    // `Main.cs:54862`: `Draw(BlackTile, (0, 0, width, num), Color(0, 0, 0))` — a
    // solid opaque black quad (`Black_Tile` is uniformly black) in padded target
    // space, i.e. `[-offScreenRange, screenWidth - 92]` in visible coordinates.
    let uv = sky
        .black_tile
        .as_ref()
        .map_or_else(|| r.white_uv(), |t| t.uv);
    // A07-0007: same world-px convention as the cave cells (`Main.cs:54862`
    // draws the quad in the zoom-1 target; the composite scales it).
    // A07-0133: inside `DrawBackground`'s `tileBatch` pass → PointClamp.
    r.push_back_sprite_point_clamp(
        underground_wpos(camera, screen, [-draw_offset.x, -draw_offset.y]),
        [width as f32, num as f32],
        uv,
        [0.0, 0.0, 0.0, 1.0],
    );
}

/// `Main.DrawBackground_DrawRockLayer` (`Main.cs:54562`): the `Background_3` rock
/// bands, tiled from `GetRockTransitionPoint` down to `magmaLayer` and light-gated
/// per world tile. Ends with the rock→magma transition band (`Main.cs:54803`).
#[allow(clippy::too_many_arguments)]
fn draw_background_draw_rock_layer(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    light: &LightMap,
    // `Main.shimmerAlpha` (`Main.cs:54562`): the live SceneState ramp. Non-zero
    // forces the flat arm (the 9-/4-slice gate requires 0) and dims by
    // `1 - alpha` (`Main.cs:54784-54787`).
    local_shimmer_alpha: f32,
    // `Lighting.NotRetro` (`Lighting.cs:63-73`): Color and White modes enable the
    // 9-/4-slice cell smoothing; Retro/Trippy keep the flat tint.
    not_retro: bool,
    magma_layer: f64,
    q1: i32,
    q2: i32,
    draw_offset: Vec2,
    state: &mut BgPassState,
    bg_brightness: f32,
    back: &[usize; 7],
    // `Main.backgroundHeight[2]` — the dirt height `GetRockTransitionPoint` snaps to.
    block_h: f32,
    rock_transition_point: f32,
    cave_parallax: f32,
    magma_bg_frame: usize,
    show_invisible_walls: bool,
    old: &UgOld<'_>,
) {
    // The 9-slice/4-slice smoothing branches (`Main.cs:54619-54799`) now draw the
    // real sub-quad grid (`cave_slice_mode` + `CaveLight::Slice9/4`); the flat
    // fallback keeps the old per-cell overlay twin. The rock overlay twins
    // (`:54711-54718` / `:54751-54758` / `:54768-54775` / `:54789-54796`) cover ALL
    // four arms incl. the plain one, but the slice arms are gated to
    // `ugBackTransition == 0`, so their overlay never runs.
    let Some(tex) = back_texture(sky, back[3]) else {
        return;
    };
    let screen_pos = camera - screen * 0.5;
    // Main.cs:54564-54565.
    let magma_transition = rock_transition_point <= screen_pos.y + screen.y
        && magma_layer * 16.0 < (screen_pos.y + screen.y) as f64;
    // Main.cs:54566-54567: `num` anchors the sheet top, `num2` the magma floor
    // 600 px below the magma layer.
    let num = rock_transition_point;
    let num2 = magma_layer * 16.0 + 600.0;
    state.top_y = num - screen_pos.y;
    let num3: f32 = 128.0; // Main.cs:54572 — the tiling block is 128 px wide.
    if !(rock_transition_point <= screen_pos.y + screen.y) {
        return; // Main.cs:54573-54576
    }
    let PassPrologue {
        start_x,
        loops,
        jitter: num4,
    } = pass_prologue(screen, screen_pos, num3, cave_parallax, draw_offset.x);
    state.start_x = start_x;
    state.loops = loops;
    // Main.cs:54580-54589: far above the band the sheet repeats from above the
    // screen; otherwise it starts at `bgTopY`. The row pitch divides by
    // `backgroundHeight[2]` (the dirt height) in both arms.
    if rock_transition_point + screen.y < screen_pos.y - 16.0 {
        state.start_y =
            (ieee_remainder_f64(state.top_y as f64, tex.h as f64) - tex.h as f64) as i32 as f32;
        state.loops_y = ((screen.y - state.start_y) / block_h) as i32 + 1;
    } else {
        state.start_y = state.top_y as i32 as f32;
        state.loops_y = ((screen.y - state.top_y) / block_h) as i32 + 1;
    }
    if magma_layer * 16.0 < (screen_pos.y + screen.y) as f64 {
        // Main.cs:54590-54593: the sheet ends at the magma floor; the numerator is
        // truncated before the (integer) division.
        state.loops_y =
            ((num2 - state.start_y as f64 - screen_pos.y as f64) as i32) / block_h as i32;
    }
    for i in 0..state.loops {
        for j in 0..state.loops_y {
            for k in 0..(num3 as i32 / 16) {
                for l in 0..6 {
                    // Main.cs:54607: the light is sampled on the hardcoded 96 px
                    // pitch (= backgroundHeight[2]; Background_3 is 96 px tall too).
                    let sample_y = state.start_y + j as f32 * 96.0 + l as f32 * 16.0 + 8.0;
                    let cell_x = state.start_x + num3 * i as f32 + 16.0 * k as f32;
                    let sample_x = cell_x + 8.0;
                    let tx = ((sample_x + screen_pos.x) / 16.0) as i32;
                    let ty = ((sample_y + screen_pos.y) / 16.0) as i32;
                    if !in_world_1(world, tx, ty) {
                        continue; // Main.cs:54610
                    }
                    let c = light.get(tx, ty);
                    if rock_cell_skipped(
                        should_draw_background_tile_at(world, tx, ty, cave_parallax, show_invisible_walls),
                        wall_light_at(world, tx, ty, show_invisible_walls),
                        cave_parallax,
                        c,
                        bg_brightness,
                    ) {
                        continue; // Main.cs:54615-54618
                    }
                    let cell_y = state.start_y + tex.h * j as f32 + 16.0 * l as f32;
                    // `Main.cs:54621-54759`: the 9-/4-slice thresholds. The
                    // `ugBackTransition == 0` gate lives inside `cave_slice_mode`.
                    let fade = old.fade(3, tex.h);
                    let tile_active = world.tile(tx, ty).is_some_and(|t| t.active());
                    let light_mode = cave_slice_mode(
                        not_retro,
                        c,
                        bg_brightness,
                        fade.transition,
                        local_shimmer_alpha,
                        tile_active,
                        q1,
                        q2,
                    );
                    // `Main.cs:54768-54775`: the overlay's row pitch is
                    // `backgroundHeight[oldBackTexture[3]] * j` — the OLD
                    // sheet's height, not the new one's.
                    push_cave_cell(
                        r,
                        camera,
                        screen,
                        tex,
                        16.0 * k as f32 + num4 + 16.0,
                        16.0 * l as f32,
                        [cell_x + num4, cell_y],
                        [sample_x, sample_y],
                        light,
                        bg_brightness,
                        fade,
                        j,
                        light_mode,
                        world,
                        local_shimmer_alpha,
                    );
                }
            }
        }
    }
    // Main.cs:54803.
    draw_background_draw_magma_transition(
        r,
        camera,
        screen,
        world,
        sky,
        light,
        magma_transition,
        state,
        bg_brightness,
        back,
        block_h,
        num4,
        draw_offset,
        cave_parallax,
        magma_bg_frame,
        old,
    );
}

/// `Main.DrawBackground_DrawMagmaTransition` (`Main.cs:54806`): the one-row band
/// between the rock sheet and the magma field, drawn at `bgStartY + bgLoopsY *
/// backgroundHeight[2]` — the state its rock-layer caller wrote. Its cells draw
/// unconditionally (no light skip, `Main.cs:54820-54841`).
#[allow(clippy::too_many_arguments)]
fn draw_background_draw_magma_transition(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    light: &LightMap,
    magma_transition: bool,
    state: &mut BgPassState,
    bg_brightness: f32,
    back: &[usize; 7],
    block_h: f32,
    // `diff` — the rock pass's half-tile jitter (`Main.cs:54806`).
    diff: f32,
    draw_offset: Vec2,
    cave_parallax: f32,
    magma_bg_frame: usize,
    old: &UgOld<'_>,
) {
    let background_width: f32 = 128.0; // Main.cs:54811
    if !magma_transition {
        return; // Main.cs:54812-54814
    }
    let Some(tex) = back_texture(sky, back[4]) else {
        return;
    };
    let screen_pos = camera - screen * 0.5;
    // The band keeps the rock pass's `diff` jitter, so only the phase/loop count
    // comes from the shared prologue.
    let PassPrologue { start_x, loops, .. } =
        pass_prologue(screen, screen_pos, background_width, cave_parallax, draw_offset.x);
    state.start_x = start_x;
    state.loops = loops;
    state.top_y = state.start_y + state.loops_y as f32 * block_h; // Main.cs:54819
    // Single-row band (`Main.cs:54831-54839`): the overlay twin has no `j`
    // row term — the fade's pitch never applies.
    let band_fade = old.fade(4, tex.h);
    for i in 0..state.loops {
        for j in 0..(background_width as i32 / 16) {
            let cell_x = state.start_x + background_width * i as f32 + 16.0 * j as f32;
            push_cave_cell(
                r,
                camera,
                screen,
                tex,
                16.0 * j as f32 + diff + 16.0,
                (magma_bg_frame * 16) as f32,
                [cell_x + diff, state.top_y],
                [cell_x + 8.0, state.top_y],
                light,
                bg_brightness,
                band_fade,
                0,
                CaveLight::Flat,
                world,
                0.0,
            );
        }
    }
}

/// `Main.DrawBackground_DrawMagmaLayer` (`Main.cs:54317`): the animated hell backdrop
/// (`Background_125..127`, three 96 px frames cycled by `Main.magmaBGFrame`) from
/// `magmaLayer` down to the underworld floor, then the hell floor row
/// (`Background_185..187`) that pins `hellBlackBoxBottom` (`Main.cs:54525`).
#[allow(clippy::too_many_arguments)]
fn draw_background_draw_magma_layer(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    light: &LightMap,
    // `Lighting.NotRetro` — the magma field's 9-/4-slice gate.
    not_retro: bool,
    magma_layer: f64,
    q1: i32,
    q2: i32,
    draw_offset: Vec2,
    state: &mut BgPassState,
    bg_brightness: f32,
    back: &[usize; 7],
    block_h: f32,
    cave_parallax: f32,
    magma_bg_frame: usize,
    hell_black_box_bottom: &mut f32,
    show_invisible_walls: bool,
    old: &UgOld<'_>,
) {
    // The 9-slice/4-slice smoothing branches (`Main.cs:54373-54515`) draw the real
    // sub-quad grid below. The magma FIELD has NO
    // overlay twin in ANY arm (`backTexture[5]` draws at `:54464/:54495/:54503/:54511`
    // never pair with `oldBackTexture[5]` — the C# never fades the animated hell
    // field itself); only the hell FLOOR row (slot 6) fades (`:54537-54545`).
    let Some(tex) = back_texture(sky, back[5]) else {
        return;
    };
    let screen_pos = camera - screen * 0.5;
    // Main.cs:54322: the sheet top sits 600 px (− 8) below the magma layer.
    state.top_y = (magma_layer * 16.0) as f32 - screen_pos.y + 16.0 + 600.0 - 8.0;
    let num: f32 = 128.0; // Main.cs:54324
    if !(magma_layer * 16.0 <= (screen_pos.y + screen.y) as f64) {
        return; // Main.cs:54325-54328
    }
    let PassPrologue {
        start_x,
        loops,
        jitter: num2,
    } = pass_prologue(screen, screen_pos, num, cave_parallax, draw_offset.x);
    state.start_x = start_x;
    state.loops = loops;
    let mut flag = false;
    // Main.cs:54331-54340.
    if magma_layer * 16.0 + (screen.y as f64) < (screen_pos.y - 16.0) as f64 {
        state.start_y = (ieee_remainder_f64(state.top_y as f64, block_h as f64) - block_h as f64)
            as i32 as f32;
        state.loops_y = ((screen.y - state.start_y) / block_h) as i32 + 1;
    } else {
        state.start_y = state.top_y as i32 as f32;
        state.loops_y = ((screen.y - state.top_y) / block_h) as i32 + 1;
    }
    // Main.cs:54341-54345: the sheet stops at the underworld floor
    // (`Main.UnderworldLayer = maxTilesY - 200`, `Main.cs:2790`).
    let underworld_px = (world.height - 200) as f32 * 16.0;
    if underworld_px < screen_pos.y + screen.y {
        state.loops_y = ((underworld_px - screen_pos.y - state.start_y) / block_h).ceil() as i32;
        flag = true;
    }
    // Main.cs:54346-54347: the magma pass scales the q thresholds ×1.5.
    let (q1, q2) = ((q1 as f64 * 1.5) as i32, (q2 as f64 * 1.5) as i32);
    for i in 0..state.loops {
        for j in 0..state.loops_y {
            for k in 0..(num as i32 / 16) {
                for l in 0..6 {
                    // Main.cs:54361-54363: the light is sampled on the hardcoded
                    // 96 px pitch (= backgroundHeight[2]).
                    let sample_y = state.start_y + j as f32 * 96.0 + l as f32 * 16.0 + 8.0;
                    let cell_x = state.start_x + num * i as f32 + 16.0 * k as f32;
                    let sample_x = cell_x + 8.0;
                    let tx = ((sample_x + screen_pos.x) / 16.0) as i32;
                    let ty = ((sample_y + screen_pos.y) / 16.0) as i32;
                    if !in_world_1(world, tx, ty) {
                        continue; // Main.cs:54364
                    }
                    let c = light.get(tx, ty);
                    if magma_cell_skipped(
                        should_draw_background_tile_at(world, tx, ty, cave_parallax, show_invisible_walls),
                        wall_light_at(world, tx, ty, show_invisible_walls),
                        cave_parallax,
                        c,
                        bg_brightness,
                        ty,
                        world.height,
                    ) {
                        continue; // Main.cs:54369
                    }
                    let cell_y = state.start_y + block_h * j as f32 + 16.0 * l as f32;
                    // The magma field never fades (the slot-5 census above).
                    let no_fade = UgFade { sheet: None, transition: 0.0, old_pitch: 0.0 };
                    // `Main.cs:54375-54515`: the same 9-/4-slice gate, with the
                    // scaled thresholds and no transition/shimmer term.
                    let tile_active = world.tile(tx, ty).is_some_and(|t| t.active());
                    let light_mode = cave_slice_mode(
                        not_retro,
                        c,
                        bg_brightness,
                        no_fade.transition,
                        0.0,
                        tile_active,
                        q1,
                        q2,
                    );
                    push_cave_cell(
                        r,
                        camera,
                        screen,
                        tex,
                        16.0 * k as f32 + num2 + 16.0,
                        16.0 * l as f32 + block_h * magma_bg_frame as f32,
                        [cell_x + num2, cell_y],
                        [sample_x, sample_y],
                        light,
                        bg_brightness,
                        no_fade,
                        j,
                        light_mode,
                        world,
                        0.0,
                    );
                }
            }
        }
    }
    if !flag {
        return; // Main.cs:54517-54520
    }
    // Main.cs:54521-54525: the hell floor row, pinned to the underworld floor line.
    // Same 128 px block as the field above, so the phase repeats the prologue.
    let PassPrologue { start_x, loops, .. } =
        pass_prologue(screen, screen_pos, num, cave_parallax, draw_offset.x);
    state.start_x = start_x;
    state.loops = loops;
    state.top_y = state.start_y + state.loops_y as f32 * block_h;
    *hell_black_box_bottom = state.top_y + screen_pos.y;
    let Some(bottom) = back_texture(sky, back[6]) else {
        return;
    };
    // `Main.cs:54537-54545`: the hell floor row fades like the other single-row
    // passes — no `j` row term, the fade's pitch never applies.
    let floor_fade = old.fade(6, bottom.h);
    for i in 0..state.loops {
        for j in 0..(num as i32 / 16) {
            let cell_x = state.start_x + num * i as f32 + 16.0 * j as f32;
            push_cave_cell(
                r,
                camera,
                screen,
                bottom,
                16.0 * j as f32 + num2 + 16.0,
                (magma_bg_frame * 16) as f32,
                [cell_x + num2, state.top_y],
                [cell_x + 8.0, state.top_y],
                light,
                bg_brightness,
                floor_fade,
                0,
                CaveLight::Flat,
                world,
                0.0,
            );
        }
    }
}

/// Push a sprite with a screen-space position/size, compensating for the camera zoom.
/// Used by the sky, sun/moon, stars and parallax background layers.
pub(crate) fn push_screen(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    pos: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    color: [f32; 4],
) {
    let wx = camera.x + (pos[0] - screen.x * 0.5) / zoom;
    let wy = camera.y + (pos[1] - screen.y * 0.5) / zoom;
    r.push_back_sprite([wx, wy], [size[0] / zoom, size[1] / zoom], uv, color);
}

/// Like [`push_screen`] but with four per-corner vertex colours (J5-11): the
/// screen-space cave-cell overlays feed `Lighting.GetCornerColors` as
/// per-vertex colours instead of a bilinear centre sample.
pub(crate) fn push_screen_corners(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    pos: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    corners: [[f32; 4]; 4],
) {
    let wx = camera.x + (pos[0] - screen.x * 0.5) / zoom;
    let wy = camera.y + (pos[1] - screen.y * 0.5) / zoom;
    r.push_back_sprite_corners([wx, wy], [size[0] / zoom, size[1] / zoom], uv, corners);
}

/// Like [`push_screen`] but rotates the sprite about its centre (the original's
/// `origin = size / 2`). `pos` is the *centre* in screen space; the renderer's
/// rotation pivot is the top-left, so back the offset off by the rotated half-size.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_screen_rot(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    pos: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    color: [f32; 4],
    rot: f32,
) {
    let (s, c) = rot.sin_cos();
    let (hx, hy) = (size[0] * 0.5, size[1] * 0.5);
    let tl = [pos[0] - (hx * c - hy * s), pos[1] - (hx * s + hy * c)];
    let wx = camera.x + (tl[0] - screen.x * 0.5) / zoom;
    let wy = camera.y + (tl[1] - screen.y * 0.5) / zoom;
    r.push_back_sprite_rot([wx, wy], [size[0] / zoom, size[1] / zoom], uv, color, rot);
}

/// The ambience draw state threaded through a biome's front-row chain: the
/// entities, their sheets, the draw context and the `SkyManager` depth
/// tracker (`SkyManager.cs:53-60`). `draw_front_trees` emits one
/// `DrawToDepth(1f/parallax)` boundary before each row, like the C# biome
/// functions do (`Main.cs:61304+`).
pub(crate) struct AmbiencePass<'a> {
    pub entities: &'a [crate::ambience::SkyEntity],
    pub lookups: &'a crate::assets::Lookups,
    pub ctx: &'a crate::ambience::SkyDrawCtx<'a>,
    pub last: &'a mut f32,
    /// W4-c39 exec (research/114 §1e): the `PartySky` balloon field + its
    /// own depth tracker + the surface gate, threaded so each front-row
    /// `DrawToDepth` boundary also draws the party band (the f40
    /// `lantern_sky`/`lantern_last` shape).
    pub event_skies: &'a crate::event_skies::EventSkies,
    pub party_last: &'a mut f32,
    pub party_surface_px: f32,
    /// `Main.gameMenu` (`PartySky.cs:182`).
    pub party_game_menu: bool,
    /// W4-f39: the SlimeSky rides the same depth boundaries (the c39
    /// `draw_balloons_band` shape) — `None` outside the event.
    pub slime_sky: Option<&'a crate::slime_sky::SlimeSky>,
    /// W4-f40: the `LanternSky` + its own depth tracker + the hourly bob
    /// phase, drawn at the same front-row boundaries as the ambience.
    pub lantern_sky: &'a crate::render::lantern_sky::LanternSky,
    pub lantern_last: &'a mut f32,
    pub global_time: f32,
}

/// W4-f39: one `SkyManager.DrawDepthRange` boundary for BOTH sandwich
/// members — the ambient entities (`AmbientSky`) and the SlimeSky's
/// falling slimes. The tracker moves once, exactly like the C# manager's
/// `_lastDepth` (`SkyManager.cs:53-60`); the two draws share the band.
pub(crate) fn draw_sandwich_band(r: &mut SpriteRenderer, p: &mut AmbiencePass<'_>, min_depth: f32) {
    if *p.last <= min_depth {
        return;
    }
    // The band is (min, last] BEFORE the tracker moves — the C# manager
    // draws every active sky over the same range (`DrawDepthRange`).
    let band_max = *p.last;
    crate::ambience::draw_range_min(r, p.entities, p.lookups, p.ctx, min_depth, p.last);
    if let Some(sky) = p.slime_sky {
        let origin = p.ctx.camera - p.ctx.screen * 0.5 / p.ctx.zoom;
        sky.draw_band(
            r,
            &p.lookups.slime_sky_sheets,
            p.ctx.camera,
            p.ctx.zoom,
            p.ctx.screen,
            origin,
            p.ctx.color_of_the_skies,
            min_depth,
            band_max,
            p.party_game_menu,
        );
    }
}

/// One row of a `DrawSurfaceBG_*` chain (`Main.cs:59986-61370`).
///
/// `k`/`top` are the `backgroundTopMagicNumber * k + top + scAdj` terms of the
/// original's `bgTopY`, with `pushBGTopHack` already folded into `top` (the
/// front layers see `-150`: `30 - 180`, `Main.cs:59302`, `:59346`, `:59525`).
/// `depth` is the `SkyManager` boundary the row opens with — normally
/// `1f / bgParallax`, but Hallow's first row uses `1.2f / bgParallax`
/// (`Main.cs:60788`).
#[derive(Clone, Copy)]
pub(crate) struct FrontLayer {
    pub tex: Option<BgTex>,
    pub scale: f32,
    /// A07-0188 / `Main.cs:946`: `Main.bgParallax` is a C# `double`; every
    /// phase (`IEEERemainder((double)screenPosition.X * bgParallax, …)`) reads
    /// the exact double literal (`0.4`, `0.43`, `0.3499999940395355` for the
    /// C# `0.35f` table entries, …), never the f32-widened value.
    pub parallax: f64,
    pub k: f32,
    pub top: f32,
    /// `1f / (float)bgParallax` (the f32 copy is kept only here).
    pub depth: f32,
    /// `SpriteEffects.FlipHorizontally` on this row.
    pub flip: bool,
    /// `bgStartX` shift (Crimson `175`: `-1000`, `Main.cs:60289`).
    pub x_shift: f32,
    /// Extra tiles (`bgLoops++`, Crimson `175`, `Main.cs:60291`).
    pub extra: u8,
    /// `GetBackgroundRect` frame step; `0` draws the whole sheet.
    pub frame_step: u32,
    /// Per-row `ColorOfSurfaceBackgroundsModified` override (rgb, 0..1); only
    /// the Mushroom chain replaces it (`Main.cs:60001`, `:60065`, `:60127`).
    pub tint: Option<[f32; 3]>,
    /// Phase/stride against the FLOAT `backgroundWidth * bgScale` instead of
    /// the int `bgWidthScaled` (`Main.cs:62711-62713` — desert row 0 is the
    /// one surface row that keeps the float width).
    pub float_stride: bool,
    /// Whether this row opens a `SkyManager.DrawToDepth` boundary — C#'s
    /// per-chain `bgTexIndexes[i] >= 0` gate (Forest row 0 is unconditional,
    /// `Main.cs:62986`; Forest rows 1/2 and the other biomes are gated).
    pub emits_boundary: bool,
}

/// Build one biome's three rows from its `Main.<biome>BG` texture ids.
///
/// `base` is the hard-coded `(bgScale, bgParallax, num, num2)` of each row **in
/// call order** (the caller's `bgTopY = magic * num + num2 + scAdj + hack`).
/// `SetBackgroundOffsets` then overrides `bgScale`/`bgParallax` and, when its
/// `num`/`num2` pair is non-zero, replaces `bgTopY` wholesale
/// (`Main.cs:62066-62457`), so a style whose id is in that table wins over the
/// caller's magic numbers. `bgGlobalScaleMultiplier` is `num4 = 2f`
/// (`Main.cs:59329`); `hack` is the front loop's `pushBGTopHack` (`-150`).
///
/// Per-id row quirks (the `== 56` nudges, `GetLayerYOffset`) are the caller's,
/// because the C# applies them *after* `SetBackgroundOffsets`.
pub(crate) fn front_layers(
    ids: [i32; 3],
    // `(bgScale, bgParallax, num, num2)`: A07-0188 — `bgParallax` is the C#
    // `double` literal (`Main.cs:946`).
    base: [(f32, f64, f32, f32); 3],
    texs: [Option<BgTex>; 3],
    hack: f32,
) -> [FrontLayer; 3] {
    std::array::from_fn(|i| {
        let (mut scale, mut parallax, mut k, mut top) = base[i];
        if let Some((o_scale, o_parallax, num, num2)) = bg_offsets(ids[i]) {
            if let Some(p) = o_parallax {
                parallax = p;
            }
            if let Some(s) = o_scale {
                scale = s;
            }
            if num != 0 || num2 != 0 {
                k = num as f32;
                top = num2 as f32;
            }
        }
        FrontLayer {
            tex: texs[i],
            scale: scale * 2.0,
            parallax,
            k,
            top: top + hack,
            // `1f / (float)bgParallax` (the f32 copy only for the depth boundary).
            depth: 1.0 / parallax as f32,
            flip: false,
            x_shift: 0.0,
            extra: 0,
            frame_step: background_frame_step(ids[i]),
            tint: None,
            float_stride: false,
            emits_boundary: texs[i].is_some(),
        }
    })
}

/// The `Main.gameMenu` front-row overrides for one non-forest chain —
/// `if (gameMenu) { bgTopY = <top> + pushBGTopHack; bgStartX -= <shift>; }`
/// after `SetBackgroundOffsets` and BEFORE the per-id nudges /
/// `GetLayerYOffset` (`Main.cs:61726`, `:61898`, `:61896`…). The seven
/// standard chains use `[320, 400, 480]` / `[0, -80, -120]` (corrupt
/// `Main.cs:62808/62833/62878`, jungle `:62624/62655/62683`, hallow
/// `:62474/62502/62533`, snow `:61999/62024/62052`, crimson
/// `:61898/61930/61961`, mushroom `:61726/61793/61853`); desert uses
/// `[320, 480, 480]` / `[0, -120, -120]` (`:62716/62740/62767`). The shifts
/// ACCUMULATE (`bgStartX -= …`), so a later per-id write (`175`: `-1000`,
/// `:61969`) must add to the menu shift rather than replace it.
///
/// The `bgTopY = <top> + pushBGTopHack` write is a direct override: it
/// discards the `backgroundTopMagicNumber * k` term the row carried in
/// (`Main.cs:61728` etc.), so `row.k` is zeroed here too (c2070).
///
/// The live wiring lives in `crate::render::sky.rs`, which keeps its own
/// per-chain copy (`menu_front_rows`, plus the inline crimson block): all eight
/// non-forest chains (corrupt, desert, jungle, GoodEvilDesert, hallow, snow,
/// crimson, mushroom) now apply these menu tops (`sky.rs:2999-3355`). This
/// helper stays the tested reference for that table and keeps `allow(dead_code)`.
#[allow(dead_code)]
pub(crate) fn apply_game_menu_front_tops(
    rows: &mut [FrontLayer; 3],
    hack: f32,
    tops: [f32; 3],
    shifts: [f32; 3],
) {
    for (i, row) in rows.iter_mut().enumerate() {
        row.top = tops[i] + hack;
        row.k = 0.0;
        row.x_shift += shifts[i];
    }
}

/// `Main.DrawSurfaceBG_Forest` (`Main.cs:62955-63204`) for one of the four
/// tree sets: the three rows with every per-id quirk in the C#'s order —
/// the row-0 scale/parallax overrides (`:62960-62983`), the row-0 top
/// rewrites + nudges (`:62993-63040`), the row-1/row-2 top rewrites + nudges
/// (`:63084-63121`, `:63158-63195`), the row-1 mirror on 51/54 (`:63125`)
/// and the row-2 `ids[0] == 91` scale/parallax drop (`:63142-63147`).
/// `ids[0] == 173` swaps row 0's DRAWN sheet to the animated 251..254 frame
/// (`:63054-63061`) while every offset/rect read keeps id 173 — the caller
/// passes that resolved frame as `frame_173`.
pub(crate) fn forest_layers(
    ids: [i32; 3],
    texs: [Option<BgTex>; 3],
    hack: f32,
    frame_173: Option<BgTex>,
    // B09: `Main.gameMenu` (the front-end layout, `Main.cs:63005-63008`,
    // `:63097-63101`, `:63167-63171`).
    game_menu: bool,
) -> [FrontLayer; 3] {
    // The C#'s per-row write order is NOT the other biomes' (`front_layers`):
    // row 0 runs `SetBackgroundOffsets` at `:62984`, multiplies by 2 at
    // `:62985`, then runs it AGAIN at `:62989` with no re-multiply — a tabled
    // id's scale ends UN-multiplied. Rows 1/2 multiply FIRST (`:63073`,
    // `:63137`) and call the offsets once after (`:63076`, `:63140`), so
    // their tabled scales are un-multiplied too.
    let row = |i: usize, scale: f32, parallax: f64, k: f32, top: f32| FrontLayer {
        tex: texs[i],
        scale,
        parallax,
        k,
        top: top + hack,
        depth: 1.0 / parallax as f32,
        flip: false,
        x_shift: 0.0,
        extra: 0,
        frame_step: background_frame_step(ids[i]),
        tint: None,
        float_stride: false,
        // `Main.cs:62986`: Forest row 0's `DrawToDepth` precedes its
        // `bgTexIndexes[0] >= 0` gate; rows 1/2 sit inside their gates
        // (`:63070`/`:63082`, `:63132`/`:63141`).
        emits_boundary: i == 0 || texs[i].is_some(),
    };
    let mut rows = [
        row(0, 1.25, 0.40, 1800.0, 1500.0),
        row(1, 1.31 * 2.0, 0.43, 1950.0, 1750.0),
        row(2, 1.34 * 2.0, 0.49, 2100.0, 2000.0),
    ];
    // Row 0's pre-offset overrides (`Main.cs:62960-62983`), on the
    // un-multiplied scale. A07-0188: the C# literals are `0.27000001072883606`
    // (`0.27f`), `0.25`, `0.30000001192092896` (`0.30f`), `0.25`.
    match ids[0] {
        91 => {
            rows[0].parallax = 0.27000001072883606;
            rows[0].scale = 1.2;
        }
        173 => {
            rows[0].parallax = 0.25;
            rows[0].scale = 1.3;
        }
        178 => {
            rows[0].parallax = 0.30000001192092896;
            rows[0].scale = 1.2;
        }
        184 => {
            rows[0].parallax = 0.25;
            rows[0].scale = 1.2;
        }
        282 => rows[0].scale = 1.4,
        _ => {}
    }
    // `SetBackgroundOffsets` pass 1 (`:61302`), the ×2 (`:61303`), then pass 2
    // (`:61307`) — the second pass's scale write wins without a re-multiply.
    // (282's 1.4 pre-write is dead: its own table entry 2.6 overwrites it.)
    // `apply_top`: row 0's top survives the offsets (its base write precedes
    // them, `:61277`); rows 1/2 rewrite `bgTopY` unconditionally AFTER the
    // call (`:61399`, `:61473`), so their table top pair is dead code.
    let apply_offsets = |r: &mut FrontLayer, id: i32, apply_top: bool| {
        if let Some((s, p, num, num2)) = bg_offsets(id) {
            if let Some(p) = p {
                r.parallax = p;
            }
            if let Some(s) = s {
                r.scale = s;
            }
            if apply_top && (num != 0 || num2 != 0) {
                r.k = num as f32;
                r.top = num2 as f32 + hack;
            }
        }
    };
    apply_offsets(&mut rows[0], ids[0], true);
    rows[0].scale *= 2.0;
    apply_offsets(&mut rows[0], ids[0], true);
    rows[0].depth = 1.0 / rows[0].parallax as f32;
    // Rows 1/2: the single post-multiply offsets call (`:61391`, `:61455`).
    apply_offsets(&mut rows[1], ids[1], false);
    rows[1].depth = 1.0 / rows[1].parallax as f32;
    apply_offsets(&mut rows[2], ids[2], false);
    rows[2].depth = 1.0 / rows[2].parallax as f32;
    // Row 0's post-offset top rewrites + nudges (`Main.cs:62993-63040`).
    match ids[0] {
        91 | 173 | 184 => {
            rows[0].k = 1600.0;
            rows[0].top = 1400.0 + hack;
        }
        _ => {}
    }
    // B09 — `if (Main.gameMenu) bgTopY = 320 + pushBGTopHack`
    // (`Main.cs:63005-63008`): between the id rewrite and the id nudges. The
    // override discards the `backgroundTopMagicNumber * k` term, so `k` is
    // zeroed (draw_front_trees still adds `magic * l.k`).
    if game_menu {
        rows[0].top = 320.0 + hack;
        rows[0].k = 0.0;
    }
    rows[0].top += match ids[0] {
        50 => -50.0,
        53 => -100.0,
        91 | 173 => 200.0,
        178 => 75.0,
        330 | 335 => -150.0,
        343 => -300.0,
        _ => 0.0,
    };
    // Row 1 (`Main.cs:63070-63131`): the top rewrites, the nudges, the mirror.
    match ids[1] {
        329 => {
            rows[1].k = 1900.0;
            rows[1].top = 1600.0 + hack;
        }
        334 => {
            rows[1].k = 1900.0;
            rows[1].top = 1650.0 + hack;
        }
        _ => {}
    }
    // B09 — `Main.cs:63097-63101`: top 400 + hack and `bgStartX -= 80`; the
    // override drops `magic * k`.
    if game_menu {
        rows[1].top = 400.0 + hack;
        rows[1].k = 0.0;
        rows[1].x_shift = -80.0;
    }
    rows[1].top += match ids[1] {
        51 => -50.0,
        54 => -100.0,
        329 | 334 => -150.0,
        342 => -300.0,
        _ => 0.0,
    };
    rows[1].flip = ids[1] == 51 || ids[1] == 54;
    // Row 2 (`Main.cs:63132-63204`): the `ids[0] == 91` drop runs AFTER
    // `SetBackgroundOffsets` AND after the row's `DrawToDepth` (`:63141`),
    // so it wins over the table for the X phase but the depth boundary
    // keeps the pre-drop parallax.
    if ids[0] == 91 {
        rows[2].scale = 1.3 * 2.0;
        rows[2].parallax = 0.42;
    }
    match ids[2] {
        328 => {
            rows[2].k = 2600.0;
            rows[2].top = 2300.0 + hack;
        }
        333 => {
            rows[2].k = 2800.0;
            rows[2].top = 2550.0 + hack;
        }
        _ => {}
    }
    // B09 — `Main.cs:63167-63171`: top 480 + hack and `bgStartX -= 120`; the
    // override drops `magic * k`.
    if game_menu {
        rows[2].top = 480.0 + hack;
        rows[2].k = 0.0;
        rows[2].x_shift = -120.0;
    }
    rows[2].top += match ids[2] {
        52 => -50.0,
        55 => -100.0,
        92 => 150.0,
        328 | 333 => -150.0,
        341 => -50.0,
        _ => 0.0,
    };
    // The 173 draw-time sheet swap (`Main.cs:63054-63061`): the frame is
    // `251 + (GetBackgroundCounter() / 10) % 4`, a whole sheet (no
    // `GetBackgroundRect` frame — that reads id 173, which has none).
    if ids[0] == 173 {
        rows[0].tex = frame_173;
    }
    rows
}

/// The 173 tree line's draw-time frame id (`Main.cs:63056-63058`):
/// `251 + (GetBackgroundCounter() / 10) % 4`.
pub(crate) fn forest_173_frame_id(counter: u32) -> i32 {
    251 + (counter / 10 % 4) as i32
}

/// `Main.GetBackgroundCounter` (`Main.cs:62946-62953`): `GameUpdateCount` in
/// game, `(uint)(GlobalTimeWrappedHourly * 40f)` in the main menu. Feeds every
/// `GetBackgroundRect` sheet and the 173 tree line (`forest_173_frame_id`).
pub(crate) fn background_counter(game_menu: bool, global_time: f32, game_update_count: u32) -> u32 {
    if game_menu {
        (global_time * 40.0) as u32
    } else {
        game_update_count
    }
}

/// The Mushroom chain's per-row colour (`Main.cs:61679-61715`, `:61746-61780`,
/// `:61809-61840`): each channel lifted to the glow value, kept at or above the
/// base colour's byte.
///
/// `mul` is the row's `num` (0.5 / 0.625 / 0.75), `rgb` the row's `Vector3`
/// (already `* 3f`), `num5` the `Main.rand.Next(28, 42) * 0.001f +
/// (270 - Main.mouseTextColor) / divisor` roll, `alpha` the biome's
/// `bgAlphaFrontLayer[9]` — `ColorOfSurfaceBackgroundsModified = base * alpha`
/// (`Main.cs:61202`) both scales the base bytes by the RAW alpha and leaves
/// the alpha byte `(byte)(255 * alpha)`, which is the C#'s
/// `num4 = (float)(int)ColorOfSurfaceBackgroundsModified.A / 255f`
/// (`:61679`).
pub(crate) fn mushroom_tint(
    base: [f32; 3],
    alpha: f32,
    mul: f32,
    rgb: [f32; 3],
    num5: f32,
) -> [f32; 3] {
    let v = [rgb[0], rgb[1] + num5 * 0.5, rgb[2] + num5];
    // `Main.cs:61679`: `num4 = (float)(int)ColorOfSurfaceBackgroundsModified.A / 255f`
    // — the alpha BYTE `(byte)(255 * alpha)` drives the glow term and the
    // `x > (int)colorOfSurfaceBackgroundsModified.R` compare (`:61704-61715`).
    let a = ((alpha * 255.0) as u8) as f32 / 255.0;
    std::array::from_fn(|i| {
        // `x *= 255f; x *= num * num4;` (`Main.cs:61686-61691`): the C# groups
        // `num * num4` first, clamps at 255 and truncates `(byte)x`.
        let x = ((v[i] * 255.0) * (mul * a)).min(255.0) as i32;
        // `ColorOfSurfaceBackgroundsModified = base * alpha` (`Main.cs:61202`):
        // XNA `Color * float` truncates `baseByte * raw_alpha` — NOT
        // `baseByte * quantized_alpha` (alpha 0.3, base byte 200 -> 60, not 59).
        let base_byte = (base[i] * alpha * 255.0) as i32;
        base_byte.max(x) as f32 / 255.0
    })
}

/// `Main.SetBackgroundOffsets` (`Main.cs:62066-62457`) for the texture ids the
/// eight surface-variant style tables can produce: the `bgScale`/`bgParallax`
/// overrides (either may be absent — `222`/`223`/`224`/`237`/`238`/`239` only
/// replace `bgTopY`, `261`/`262`/`219`/`220`/`221`/`321`/`207` only the
/// parallax), plus the `num`/`num2` pair that replaces `bgTopY` when non-zero.
/// Rows the C# does not list return `None` (the caller keeps its own defaults).
///
/// Deliberately absent: the underworld ids — that biome's style table rides
/// the W4-g72 lane. The forest tree-set ids ride here since W4-g70 (styles
/// 9..13; the classic 9..11/50..55 rows have no C# entry); the snow/desert/
/// ocean rows since W4-g71.
/// Parallax half of `Main.SetBackgroundOffsets` is A07-0188: `Main.bgParallax`
/// is a C# `double` (`Main.cs:946`), so each entry carries the exact double
/// literal the decompiled switch assigns — plain doubles (`0.23`, `0.3`, `0.4`,
/// …) and the float literals widened to double (`0.3499999940395355` = C#
/// `0.35f`, `0.25999999046325684` = `0.26f`, …). The phase math never widens an
/// f32 approximation.
#[allow(clippy::type_complexity)]
pub(crate) fn bg_offsets(id: i32) -> Option<(Option<f32>, Option<f64>, i32, i32)> {
    Some(match id {
        // Snow styles 5/6/7/8 (`Main.cs:62072-62125`, `:62302-62312`).
        258 => (Some(1.25), Some(0.23), 1800, 850),
        259 => (Some(1.31), Some(0.33), 1950, 1500),
        260 => (Some(1.34), Some(0.40), 2100, 1650),
        263 => (Some(1.25), Some(0.23), 1800, 1450),
        264 => (Some(1.31), Some(0.33), 1950, 1700),
        265 => (Some(1.34), Some(0.40), 2100, 2000),
        267 => (Some(1.25), Some(0.23), 1700, 1300),
        266 => (Some(1.31), Some(0.33), 1950, 1600),
        268 => (Some(1.34), Some(0.41), 2100, 1850),
        298 => (Some(1.25), Some(0.3499999940395355), 2000, 1700),
        299 => (None, Some(0.2800000011920929), 1600, 1400),
        // Desert style 4 (`Main.cs:62126-62143`) and style 2's parallax-only
        // row (`:62299-62301`).
        248 => (Some(1.30), Some(0.37), 1800, 1100),
        249 => (Some(1.40), Some(0.43), 1950, 1200),
        250 => (Some(1.70), Some(0.49), 2000, 1000),
        207 => (None, Some(0.32), 0, 0),
        // Desert styles 51/52/53 (`Main.cs:62331-62354`): the middle rows
        // share one arm, the far rows another.
        303 | 304 | 305 | 307 | 308 | 309 | 311 | 312 | 313 | 315 | 316 | 317 => {
            (None, Some(0.3499999940395355), 2400, 1900)
        }
        306 | 310 | 314 | 318 => (None, Some(0.25999999046325684), 1800, 1700),
        240 => (Some(1.15), Some(0.30), 1800, 1500),
        241 => (Some(1.21), Some(0.43), 1950, 1300),
        242 => (Some(1.34), Some(0.49), 2100, 1400),
        243 => (Some(1.15), Some(0.25), 1800, 1400),
        244 => (Some(1.21), Some(0.35), 1950, 1550),
        245 => (Some(1.24), Some(0.45), 2100, 1650),
        273 => (None, Some(0.49000000953674316), 2100, 1560),
        234 => (None, Some(0.23), 1700, 1150),
        235 => (None, Some(0.33), 1950, 1550),
        236 => (None, Some(0.41), 2100, 2000),
        261 => (None, Some(0.27), 0, 0),
        262 => (None, Some(0.40), 0, 0),
        219 => (None, Some(0.25), 0, 0),
        220 => (None, Some(0.34), 0, 0),
        221 => (None, Some(0.43), 0, 0),
        222 => (None, None, 1800, 1400),
        223 => (None, None, 2150, 1850),
        224 => (None, None, 2500, 2400),
        237 => (None, None, 1800, 1500),
        238 => (None, None, 1950, 1500),
        239 => (None, None, 2100, 1900),
        284 => (None, Some(0.23), 1600, 900),
        285 => (None, Some(0.36), 1900, 960),
        286 => (None, Some(0.42), 2100, 1200),
        287 => (None, Some(0.21), 1700, 1560),
        288 => (None, Some(0.33), 1950, 1730),
        289 => (None, Some(0.41), 2100, 1400),
        300 => (Some(2.41), Some(0.5299999713897705), 3000, 2050),
        301 => (Some(2.36), Some(0.41499999165534973), 2200, 1700),
        302 => (Some(2.25), Some(0.23999999463558197), 1400, 950),
        319 => (None, Some(0.6000000238418579), 4600, 3250),
        320 => (None, Some(0.30000001192092896), 2250, 1950),
        321 => (None, Some(0.25), 0, 0),
        322 => (None, Some(0.44999998807907104), 2400, 1950),
        323 => (None, Some(0.35), 1900, 1500),
        324 => (None, Some(0.25), 1600, 1300),
        325 => (None, Some(0.49000000953674316), 2800, 2400),
        326 => (None, Some(0.33000001311302185), 2000, 1740),
        327 => (None, Some(0.2199999988079071), 1450, 1165),
        337 => (Some(1.01), Some(0.3499999940395355), 2500, 2200),
        338 => (Some(0.98), Some(0.23999999463558197), 1900, 1650),
        339 => (Some(0.94), Some(0.20000000298023224), 1600, 1350),
        255 => (Some(1.15), Some(0.25), 1800, 1450),
        256 => (Some(1.21), Some(0.32), 1950, 1550),
        257 => (Some(1.34), Some(0.40), 2100, 1550),
        // W4-g70: the forest tree-set ids (`SetForestBGSet` styles 9..13).
        279 => (Some(2.5), Some(0.3499999940395355), 1850, 1750),
        282 => (Some(2.6), Some(0.25), 1800, 1340),
        328 => (Some(2.01), Some(0.3400000035762787), 0, 0),
        329 => (Some(2.29), Some(0.25999999046325684), 0, 0),
        330 => (None, Some(0.25), 1750, 1450),
        333 => (Some(2.01), Some(0.3700000047683716), 0, 0),
        334 => (None, Some(0.25999999046325684), 0, 0),
        335 => (None, Some(0.2199999988079071), 1650, 1470),
        341 => (None, Some(0.30000001192092896), 0, 0),
        342 => (None, Some(0.25), 0, 0),
        343 => (None, Some(0.20000000298023224), 1650, 1550),
        _ => return None,
    })
}

/// `Main.DrawSurfaceBG_GetLayerYOffset` (`Main.cs:61419-61476`), the complete
/// switch: the jungle 59 nudge, the forest-set ids (W4-g70), the snow/ocean
/// mountain ids (W4-g71) and the hallow 246/247 pair.
pub(crate) fn layer_y_offset(id: i32) -> f32 {
    match id {
        59 => -550.0,
        93 | 168 | 169 | 170 => -50.0,
        171 => -100.0,
        172 => 130.0,
        176 => -760.0,
        177 => -200.0,
        179 => -100.0,
        180 | 181 | 182 | 183 => -350.0,
        246 | 247 => -150.0,
        263 => -700.0,
        269 => -600.0,
        270 => -50.0,
        271 => -300.0,
        272 => -380.0,
        277 => -260.0,
        278 => -120.0,
        280 => -170.0,
        281 => -300.0,
        283 => -800.0,
        332 | 340 => -25.0,
        _ => 0.0,
    }
}

/// `Main.UpdateOceanWaterLineForAmbience` (`Main.cs:61644-61663`): the ocean
/// sheet's water-line offset below its `GetLayerYOffset`-adjusted top, in
/// unscaled sheet pixels (`num2 * Main.bgScale` in the C#). The C# writes
/// `yScreenPosition = bgTopY + yOffset + num2 * bgScale` and the far-layer-3
/// alpha into `AmbientSkyDrawCache.OceanLineInfo`; the port writes the same
/// pair into `SkyDrawCtx::ocean_line` before Step2 (render/sky.rs) and
/// `Helper_GetOpacityWithAccountingForOceanWaterLine` (`AmbientSky.cs:76-85`)
/// reads it in `draw_color`.
pub(crate) fn ocean_water_line_offset(ocean_bg: i32) -> f32 {
    match ocean_bg {
        28 | 110 | 111 | 209 | 210 => 102.0,
        283 => 124.0,
        // 332/340 fall through the C# switch with num2 = 0.
        _ => 0.0,
    }
}

/// `Main.GetBackgroundRect`'s `GetBackgroundCounter()` divisor
/// (`Main.cs:62902-62944`): the animated 2x2 `Background_*` grids advance a
/// frame every N ticks. `0` = the sheet is not animated (the C# returns `null`
/// and the whole texture is drawn).
pub(crate) fn background_frame_step(id: i32) -> u32 {
    match id {
        235 => 20,
        219 | 220 | 221 | 271 | 272 | 273 | 302 | 303 | 305 | 307 | 309 | 311 | 313 | 315 | 317
        | 326 | 337 | 338 | 341 => 15,
        281 => 5,
        _ => 0,
    }
}

/// One frame of a `GetBackgroundRect` 2x2 grid, or the whole sheet.
///
/// `Frame(2, 2, num % 2, num / 2)` then `Inflate(0, -2)` — XNA's inflate moves
/// the top down 2 px and shortens the height by 4, in source-texture pixels.
/// `Main.backgroundWidth/Height` are halved for the animated ids at load
/// (`Main.cs:60679-60715`), which is why the frame is half the sheet.
pub(crate) fn background_frame(tex: &BgTex, step: u32, counter: u32) -> BgTex {
    if step == 0 {
        return *tex;
    }
    let (du, dv) = (tex.uv[2] - tex.uv[0], tex.uv[3] - tex.uv[1]);
    let num = (counter / step) % 4;
    let (col, row) = ((num % 2) as f32, (num / 2) as f32);
    let px = dv / tex.h; // one source pixel, in `v` units
    let u0 = tex.uv[0] + du * 0.5 * col;
    let v0 = tex.uv[1] + dv * 0.5 * row + px * 2.0;
    BgTex {
        uv: [
            u0,
            v0,
            u0 + du * 0.5,
            tex.uv[1] + dv * 0.5 * (row + 1.0) - px * 2.0,
        ],
        w: tex.w * 0.5,
        h: tex.h * 0.5 - 4.0,
    }
}

/// The three foreground layers of one biome (`DrawSurfaceBG_*`).
///
/// Every row is tinted by `ColorOfSurfaceBackgroundsBase * alpha`, where
/// `alpha` is the biome's `Main.bgAlphaFrontLayer` entry. `counter` is the
/// effective `Main.GetBackgroundCounter` (`background_counter`, `Main.cs:62946-62953`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_front_trees(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    layers: &[FrontLayer; 3],
    alpha: f32,
    magic: f32,
    sc_adj: f32,
    tint: [f32; 3],
    counter: u32,
    mut ambience: Option<&mut AmbiencePass<'_>>,
    // Only the Mushroom body ends with `DrawToDepth(1f)` (`Main.cs:61868`);
    // the others (incl Snow, `:61984-62065`) leave the stratum to the flush
    // (`Main.cs:61302`).
    closes_with_one: bool,
    // `screenPosition.Y < worldSurface*16 + 16`: gates the row IMAGE draws
    // only; the `DrawToDepth` boundaries above run regardless (`Main.cs:62986`
    // vs `:63046`).
    rows_visible: bool,
) {
    if alpha <= 0.0 {
        return;
    }
    for l in layers {
        // Only a row C# actually opens a `DrawToDepth` boundary for emits the
        // ambience/party/lantern bands (`bgTexIndexes[i] >= 0`; Forest row 0 is
        // unconditional, `Main.cs:62986`, before its id gate). A missing `-1`
        // row must not advance the depth tracker.
        if l.emits_boundary && let Some(p) = ambience.as_deref_mut() {
            draw_sandwich_band(r, p, l.depth);
            // W4-c39: the party balloons' band rides the same boundary.
            draw_party_band_min(r, p, l.depth);
            crate::ambience::draw_range_min(r, p.entities, p.lookups, p.ctx, l.depth, p.last);
            // W4-f40: the lantern sky's own band at the same boundary.
            if *p.lantern_last > l.depth {
                // The bg pass' logical view top-left + logical screen size
                // (`PlayerInput.SetZoom_Background`, `Main.cs:63703`,
                // `:63736-63737`) — the `draw_party_band_min` form.
                let origin = p.ctx.camera - p.ctx.screen * 0.5 / p.ctx.zoom;
                let inv = 1.0 / p.ctx.zoom;
                let logical = Vec2::new(
                    (p.ctx.screen.x * inv) as i32 as f32,
                    (p.ctx.screen.y * inv) as i32 as f32,
                );
                p.lantern_sky.draw(
                    r,
                    p.lookups,
                    p.ctx.camera,
                    p.ctx.zoom,
                    p.ctx.screen,
                    origin,
                    logical,
                    p.ctx.world_surface,
                    p.global_time,
                    l.depth,
                    *p.lantern_last,
                );
                *p.lantern_last = l.depth;
            }
        }
        if rows_visible && let Some(t) = l.tex {
            let tex = background_frame(&t, l.frame_step, counter);
            draw_tiled(
                r,
                camera,
                zoom,
                screen,
                &tex,
                l.scale,
                l.parallax,
                magic * l.k + l.top + sc_adj,
                l.flip,
                // `ColorOfSurfaceBackgroundsModified = base * alpha`
                // (`Main.cs:61202`) premultiplies rgb too; the
                // Mushroom rows (`tint: Some`) already carry that product.
                match l.tint {
                    Some(t) => t,
                    None => [tint[0] * alpha, tint[1] * alpha, tint[2] * alpha],
                },
                alpha,
                l.x_shift,
                l.extra,
                l.float_stride,
                None,
            );
        }
    }
    // The Mushroom chain closes with `DrawToDepth(1f)`; the other biomes'
    // strata wait for the flush. A missing row early-returns in C#
    // (`Main.cs:61736`/`:61798`/`:61858`), skipping the closing boundary too.
    if closes_with_one
        && layers.iter().all(|l| l.emits_boundary)
        && let Some(p) = ambience.as_deref_mut()
    {
        draw_sandwich_band(r, p, 1.0);
        // W4-c39: the party balloons' band rides the closing boundary too.
        draw_party_band_min(r, p, 1.0);
        crate::ambience::draw_range_min(r, p.entities, p.lookups, p.ctx, 1.0, p.last);
        if *p.lantern_last > 1.0 {
            let origin = p.ctx.camera - p.ctx.screen * 0.5 / p.ctx.zoom;
            let inv = 1.0 / p.ctx.zoom;
            let logical = Vec2::new(
                (p.ctx.screen.x * inv) as i32 as f32,
                (p.ctx.screen.y * inv) as i32 as f32,
            );
            p.lantern_sky.draw(
                r,
                p.lookups,
                p.ctx.camera,
                p.ctx.zoom,
                p.ctx.screen,
                origin,
                logical,
                p.ctx.world_surface,
                p.global_time,
                1.0,
                *p.lantern_last,
            );
            *p.lantern_last = 1.0;
        }
    }
}

/// W4-c39 exec (research/114 §1e): one `DrawToDepth(min)` boundary for the
/// `PartySky` balloon field — the `[min, party_last)` band, then the tracker
/// advances (the `draw_range_min` shape, the f40 `lantern_sky` precedent).
fn draw_party_band_min(r: &mut SpriteRenderer, p: &mut AmbiencePass<'_>, min_depth: f32) {
    if *p.party_last <= min_depth {
        return;
    }
    // The bg pass' logical view top-left and logical screen size
    // (`PlayerInput.SetZoom_Background`, `Main.cs:63703`, `:63736-63737`).
    let origin = p.ctx.camera - p.ctx.screen * 0.5 / p.ctx.zoom;
    let inv = 1.0 / p.ctx.zoom;
    let logical = Vec2::new(
        (p.ctx.screen.x * inv) as i32 as f32,
        (p.ctx.screen.y * inv) as i32 as f32,
    );
    crate::event_skies::draw_balloons_band(
        r,
        p.event_skies,
        p.lookups,
        p.ctx.camera,
        p.ctx.zoom,
        p.ctx.screen,
        origin,
        logical,
        p.party_game_menu,
        p.ctx.color_of_the_skies,
        p.party_surface_px,
        min_depth,
        *p.party_last,
    );
    *p.party_last = min_depth;
}

/// One `DrawSurfaceBG_BackMountainsStep1` far-mountain row
/// (`Main.cs:61404-61417`): `bgScale` is fixed at `1f * bgGlobalScaleMultiplier`
/// (2.0) and `bgWidthScaled = (int)(1024f * bgScale)` once for every far row
/// (`Main.cs:61486-61497`), so the phase and stride step on that 1024 px basis
/// while each row draws its own sheet at `bgScale` (`:61413`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_bg_layer(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    tex: &BgTex,
    scale: f32,
    // A07-0188: `Main.bgParallax` is the C# `double`.
    parallax: f64,
    top: f32,
    flip: bool,
    tint: [f32; 3],
    alpha: f32,
) {
    draw_bg_layer_impl(
        r,
        camera,
        zoom,
        screen,
        tex,
        scale,
        parallax,
        top,
        flip,
        tint,
        alpha,
        0.0,
        Some(1024.0),
        0,
    );
}

/// [`draw_bg_layer`] with the shared `bgStartX` integer shift the C# keeps on
/// the static. Only `DrawSurfaceBG_BackMountainsStep2`'s front-end arm sets it:
/// `if (gameMenu) { bgTopY = 230 + pushBGTopHack; bgStartX -= 500; }`
/// (`Main.cs:61562-61566`), and every Step2 row draws from that `bgStartX`
/// (`:61413`).
///
/// Step2 shares the static `bgWidthScaled` from Step1 (1024 * 2 = 2048) or
/// the near-forest gate (`backgroundWidth[treeMntBGSet1[1]] * bgScale`,
/// `Main.cs:61165-61184`, `:61411-61414`): the caller passes the shared
/// static's unscaled sheet width as `phase_width`, so every Step2 row uses
/// the shared stride/phase instead of its own `tex.w`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_bg_layer_x(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    tex: &BgTex,
    scale: f32,
    parallax: f64,
    top: f32,
    flip: bool,
    tint: [f32; 3],
    alpha: f32,
    x_shift: f32,
    // Unscaled sheet width behind the shared C# `bgWidthScaled` (`scale` is
    // multiplied in by `tiled_stride`): `1024.0` for Step1's basis
    // (`Main.cs:61490`) or the near-forest gate's `treeMntBGSet1[1]` sheet
    // (`:61171-61176`).
    phase_width: f32,
    // Extra `bgLoops++` copies: the near-forest gate's `treeMntBGSet1[1] == 172`
    // (`Main.cs:61179-61182`).
    extra: u8,
) {
    draw_bg_layer_impl(
        r,
        camera,
        zoom,
        screen,
        tex,
        scale,
        parallax,
        top,
        flip,
        tint,
        alpha,
        x_shift,
        Some(phase_width),
        extra,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_bg_layer_impl(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    tex: &BgTex,
    scale: f32,
    parallax: f64,
    top: f32,
    flip: bool,
    tint: [f32; 3],
    alpha: f32,
    x_shift: f32,
    // Unscaled sheet width the C# static `bgWidthScaled` was computed from;
    // `None` derives the stride from the drawn sheet's own `tex.w`.
    phase_width: Option<f32>,
    extra: u8,
) {
    // `ColorOfSurfaceBackgroundsModified = base * alpha` scales rgb as well as
    // a (`Main.cs:61202`); push_screen feeds a premultiplied blend.
    let tint = [tint[0] * alpha, tint[1] * alpha, tint[2] * alpha];
    draw_tiled(
        r, camera, zoom, screen, tex, scale, parallax, top, flip, tint, alpha, x_shift, extra,
        false, phase_width,
    );
}

/// `Main.DrawSurfaceBG`'s cloud-bank start X (`Main.cs:61072`/`:61107`):
/// `(int)(0 - IEEERemainder(phase, num10) - num10/2 - num10)` plus
/// `(int)cloudBGX`. `num10` is the FLOAT `backgroundWidth * bgScale`; the
/// whole sum truncates to int once, exactly like the C#. The extra `- num10`
/// guarantees `start <= 0` for every `cloudBGX` in `[-num10, num10]` (the
/// wrap range), so the left edge is always covered.
pub(crate) fn cloud_bg_start(phase: f32, num10: f32, x_shift: f32) -> f32 {
    cloud_bg_start_f64(phase as f64, num10, x_shift)
}

/// `bgStartX = (int)(0.0 - Math.IEEERemainder((double)screenPosition.X *
/// bgParallax, num10) - (double)(num10 / 2f) - (double)num10) + (int)cloudBGX[i]`
/// (`Main.cs:61072-61073`, `:61107-61108`): the product and the remainder are
/// the double `Math.IEEERemainder` overload, the half-stride stays the float
/// `num10 / 2f`, and the whole sum truncates to int once before the integer
/// `cloudBGX` shift.
fn cloud_bg_start_f64(phase: f64, num10: f32, x_shift: f32) -> f32 {
    let half = (num10 / 2.0) as f64;
    (0.0 - ieee_remainder_f64(phase, num10 as f64) - half - num10 as f64) as i32 as f32 + x_shift
}

/// `Main.DrawSurfaceBG`'s cloud banks only: `bgStartX += (int)Main.cloudBGX[i]`
/// (`Main.cs:61073`/`:61108`) shifts the tiled phase by the per-frame
/// wind-driven counter the C# keeps in the static `Main.cloudBGX[2]`. Unlike
/// `DrawSurfaceBG_DrawBackMountainsLayer`, the cloud banks phase against the
/// FLOAT `num10 = backgroundWidth * bgScale` and advance by that float.
pub(crate) fn draw_bg_layer_shifted(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    tex: &BgTex,
    scale: f32,
    // A07-0188: the C# `Main.bgParallax` double literal (`0.12`, and
    // `0.09000000357627869` for the `0.09f` far-cloud literal at `:61053`).
    parallax: f64,
    top: f32,
    flip: bool,
    tint: [f32; 3],
    alpha: f32,
    x_shift: f32,
) {
    let num10 = tex.w * scale;
    let sh = tex.h * scale;
    if num10 <= 0.0 {
        return;
    }
    let uv = if flip {
        [tex.uv[2], tex.uv[1], tex.uv[0], tex.uv[3]]
    } else {
        tex.uv
    };
    // `screenPosition.X` is the LOGICAL left edge: the background pass runs
    // under the background matrix (`Zoom = ForcedMinimumZoom`, `Main.cs:63694-
    // 63703`) and `PlayerInput.SetZoom_Background` sets `screenWidth` to
    // `original / RenderZoom` (`PlayerInput.cs:2542-2545`, `:2579-2587`).
    // `bgStartX`/`bgLoops` therefore phase against the logical screen width,
    // and the tiles are laid out in logical px, lifted to the framebuffer class
    // (`* zoom`) only at `push_screen` (the C# matrix scales device = logical *
    // `ForcedMinimumZoom`).
    let logical_left = camera.x - screen.x * 0.5 / zoom;
    // C# `screenWidth` (`PlayerInput.cs:2579-2586`: `(int)(orig * (1f / zoom))`).
    let logical_w = (screen.x * (1.0 / zoom)) as i32;
    let num10_i = num10 as i32;
    if num10_i <= 0 {
        return;
    }
    let start = cloud_bg_start_f64(logical_left as f64 * parallax, num10, x_shift);
    // `bgLoops = screenWidth / (int)num10 + 2 + 2` (`Main.cs:61074`/`:61109`)
    // — a fixed count, not a scan to the right edge.
    for i in 0..(logical_w / num10_i + 4) {
        let x = start + num10 * i as f32;
        push_screen(
            r,
            camera,
            zoom,
            screen,
            [x * zoom, top * zoom],
            [num10 * zoom, sh * zoom],
            uv,
            // Storm banks: `ColorOfSurfaceBackgroundsModified * num5`
            // (`Main.cs:61075`/`:61079`) premultiplies rgb by the same alpha.
            [tint[0] * alpha, tint[1] * alpha, tint[2] * alpha, alpha],
        );
    }
}

/// Stack-backed list of the tiled background quads (C0434): `draw_tiled`
/// emits `bgLoops` copies for every surface layer every frame, so the common
/// case (2..45 copies, e.g. the 48 px sky sheet at 1920 logical px = 42) must
/// not touch the heap. Up to 64 quads live inline; a sheet narrow enough to
/// need more spills to a `Vec`. Keeps the `len`/`index`/iteration surface of
/// the `Vec` it replaced (the `sky.rs`/bg.rs layout tests index it).
pub(crate) struct TiledQuads {
    inline: [([f32; 2], [f32; 2]); 64],
    len: usize,
    spill: Vec<([f32; 2], [f32; 2])>,
}

impl TiledQuads {
    fn new() -> Self {
        Self {
            inline: [([0.0; 2], [0.0; 2]); 64],
            len: 0,
            spill: Vec::new(),
        }
    }

    fn push(&mut self, quad: ([f32; 2], [f32; 2])) {
        if self.len < self.inline.len() {
            self.inline[self.len] = quad;
            self.len += 1;
        } else {
            self.spill.push(quad);
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.len + self.spill.len()
    }

    fn get(&self, i: usize) -> Option<&([f32; 2], [f32; 2])> {
        if i < self.len {
            self.inline.get(i)
        } else {
            self.spill.get(i - self.len)
        }
    }
}

impl std::ops::Index<usize> for TiledQuads {
    type Output = ([f32; 2], [f32; 2]);
    fn index(&self, i: usize) -> &Self::Output {
        self.get(i).expect("tiled quad index out of range")
    }
}

pub(crate) struct TiledQuadsIter<'a> {
    quads: &'a TiledQuads,
    next: usize,
}

impl Iterator for TiledQuadsIter<'_> {
    type Item = ([f32; 2], [f32; 2]);
    fn next(&mut self) -> Option<Self::Item> {
        let quad = *self.quads.get(self.next)?;
        self.next += 1;
        Some(quad)
    }
}

impl<'a> IntoIterator for &'a TiledQuads {
    type Item = ([f32; 2], [f32; 2]);
    type IntoIter = TiledQuadsIter<'a>;
    fn into_iter(self) -> Self::IntoIter {
        TiledQuadsIter {
            quads: self,
            next: 0,
        }
    }
}

/// Device-space quad layout of [`draw_tiled`]: each tiled copy's
/// `(top-left, size)` in draw order, both already multiplied by `zoom`
/// (`BackgroundViewMatrix`, `Main.cs:63738-63739`). Pure and split out so the
/// exact 2560x1440 / `bg_zoom = 171/128` device-space values can be asserted
/// behaviourally (`sky.rs` `surface_bg_layers_scale_by_bg_zoom_at_2560x1440`).
///
/// `logical_left = camera.x - (screen.x / zoom) / 2` and the logical
/// `screenWidth = (int)(screen.x * (1f / zoom))` (`PlayerInput.cs:2542-2545`,
/// `:2579-2587`) drive the `bgStartX` phase and `bgLoops = screenWidth /
/// bgWidthScaled + 2` (`Main.cs:61411-61414`, `:61740-61743`, `:62721-62724`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn tiled_device_quads(
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    tex_w: f32,
    tex_h: f32,
    scale: f32,
    // A07-0188: `Main.bgParallax` (`Main.cs:946`) as the exact C# double.
    parallax: f64,
    top: f32,
    x_shift: f32,
    extra: u8,
    float_stride: bool,
    phase_width: Option<f32>,
) -> TiledQuads {
    let mut out = TiledQuads::new();
    let sw = tex_w * scale;
    let sh = tex_h * scale;
    if sw <= 0.0 {
        return out;
    }
    let stride = tiled_stride(tex_w, scale, float_stride, phase_width);
    if stride <= 0.0 {
        return out;
    }
    let logical_left = camera.x - screen.x * 0.5 / zoom;
    // C# `screenWidth` (`PlayerInput.cs:2579-2586`: `(int)(orig * (1f / zoom))`).
    let logical_w = (screen.x * (1.0 / zoom)) as i32;
    let half = if float_stride {
        (sw * 0.5) as f64
    } else {
        (stride as i32 / 2) as f64
    };
    let start = tiled_start_x_f64(logical_left, parallax, stride, half, x_shift);
    let stride_i = stride as i32;
    if stride_i <= 0 {
        return out;
    }
    let loops = logical_w / stride_i + 2 + i32::from(extra);
    for i in 0..loops {
        let x = start + stride * i as f32;
        out.push(([x * zoom, top * zoom], [sw * zoom, sh * zoom]));
    }
    out
}

/// The tiling loop of `DrawSurfaceBG_DrawBackMountainsLayer` /
/// `DrawSurfaceBG_*`: `bgLoops = screenWidth / bgWidthScaled + 2` copies from
/// `bgStartX`.
#[allow(clippy::too_many_arguments)]
fn draw_tiled(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    tex: &BgTex,
    scale: f32,
    parallax: f64,
    top: f32,
    flip: bool,
    tint: [f32; 3],
    alpha: f32,
    x_shift: f32,
    extra: u8,
    // `DrawSurfaceBG_Desert` row 0 keeps the FLOAT `num = width * bgScale` for
    // the phase and the half-stride (`Main.cs:62711-62713`, `:62723`), while
    // every other row goes through the int `bgWidthScaled`.
    float_stride: bool,
    // Unscaled sheet width for the int `bgWidthScaled` stride/phase: `Some(1024.0)`
    // for `BackMountainsStep1`'s fixed `(int)(1024f * bgScale)` (`Main.cs:61490`)
    // and the Step2 rows without a near-forest gate, `Some(sheet_w)` for Step2
    // under the near-forest gate, `None` for the drawn sheet's own `tex.w`.
    phase_width: Option<f32>,
) {
    // Terraria renders `DrawSurfaceBG` under `BackgroundViewMatrix` (`Main.cs:
    // 63738-63739`), whose zoom is `ForcedMinimumZoom = max(max(1,
    // screenWidth/1920), screenHeight/1200)` (`Main.cs:63694-63696`, `:63703`):
    // 1 at 1600x900/1920x1080, 1.333 at 2560x1440, 2 at 4K. The layers keep
    // their LOGICAL sizes (`bgTopY`/`tex.h*bgScale`) and the matrix scales them
    // by that zoom, so every coordinate is laid out in logical px and lifted to
    // the framebuffer class at `push_screen` (`* zoom`), exactly like the
    // fog/hallow rows in `sky.rs`.
    let sw = tex.w * scale;
    if sw <= 0.0 {
        return;
    }
    // `Main.bgWidthScaled` is `(int)(width * bgScale)` — an int — while the sprite
    // itself is drawn at the float `bgScale`, so the stride, the phase and the
    // half-stride offset are all truncated but the quad is not. The desert row 0
    // is the exception: its stride/phase stay the float width. `BackMountainsStep1`
    // supplies the shared 1024 px basis instead of the row's own sheet width.
    let stride = tiled_stride(tex.w, scale, float_stride, phase_width);
    // `if (bgWidthScaled <= 0) return;` (`Main.cs:61900-61903`, `:61933-61936`,
    // `:61964-61967`, `:62840-62843`): a sub-pixel sheet truncates `stride` to 0;
    // the C# skips the row, the loop must not spin on `x += 0`.
    if stride <= 0.0 {
        return;
    }
    let uv = if flip {
        [tex.uv[2], tex.uv[1], tex.uv[0], tex.uv[3]]
    } else {
        tex.uv
    };
    // `bgStartX = (int)(-IEEERemainder(screenPosition.X * bgParallax, bgWidthScaled)
    // - bgWidthScaled / 2)`: phase against the LOGICAL screenPosition.X (the
    // background pass runs under the background matrix after
    // `PlayerInput.SetZoom_Background`, `Main.cs:63736`; `PlayerInput.cs:2542-2545`,
    // `:2579-2587`), i.e. `camera.x - (screen.x / zoom) / 2`, not the camera centre
    // or a physical half-width. `bgLoops = screenWidth / bgWidthScaled + 2` uses
    // the logical `screenWidth` (`(int)(screen.x * (1f / zoom))`), not a scan to
    // the right edge. The
    // `IEEERemainder` runs in double (`Main.cs:61492`, `:62713`) and the `(int)`
    // truncates toward zero over the whole sum (C#); the halving is integer
    // division on `bgWidthScaled`, the desert row halves the float.
    // The device-space layout (`* zoom` on both the top-left and the size) is
    // the pure [`tiled_device_quads`] helper (also asserted behaviourally in
    // `sky.rs` at 2560x1440 / bg_zoom 171/128).
    for (pos, size) in &tiled_device_quads(
        camera,
        zoom,
        screen,
        tex.w,
        tex.h,
        scale,
        parallax,
        top,
        x_shift,
        extra,
        float_stride,
        phase_width,
    ) {
        push_screen(r, camera, zoom, screen, pos, size, uv, [tint[0], tint[1], tint[2], alpha]);
    }
}

/// Stride/phase width of [`draw_tiled`]: `(int)(phase_width.unwrap_or(tex_w) * scale)`
/// — the C# row's own `bgWidthScaled = (int)(backgroundWidth * bgScale)`, or the
/// Step1 static `(int)(1024f * bgScale)` when a phase width is supplied — with
/// the desert row 0's float-width exception (`Main.cs:62711-62713`).
fn tiled_stride(tex_w: f32, scale: f32, float_stride: bool, phase_width: Option<f32>) -> f32 {
    let width = phase_width.unwrap_or(tex_w) * scale;
    if float_stride { width } else { width as i32 as f32 }
}

/// `bgStartX` of [`draw_tiled`]: `(int)(0.0 - Math.IEEERemainder((double)
/// screenPosition.X * bgParallax, stride) - (double)half) + x_shift`
/// (`Main.cs:61492`, desert `:62713`). The product and remainder are the double
/// `Math.IEEERemainder` overload and the sum truncates once; `half` is the
/// already-truncated integer half-stride (or the float `num / 2f` for the desert
/// row 0), `x_shift` the post-truncation integer `bgStartX` adjustment.
///
/// Kept as the f32-parallax entry for the old callers/tests; A07-0188 — the
/// live surface pass feeds [`tiled_start_x_f64`] with the C# double
/// `Main.bgParallax` instead of widening an f32 literal.
#[allow(dead_code)]
pub(crate) fn tiled_start_x(
    logical_left: f32,
    parallax: f32,
    stride: f32,
    half: f64,
    x_shift: f32,
) -> f32 {
    tiled_start_x_f64(logical_left, f64::from(parallax), stride, half, x_shift)
}

/// [`tiled_start_x`] with `parallax` as the C# double field `Main.bgParallax`
/// (`Main.cs:946`): the sky sheet's `0.1` (`Main.cs:63740`) stays exact double
/// instead of widening the f32 literal `0.10000000149011612`.
pub(crate) fn tiled_start_x_f64(
    logical_left: f32,
    parallax: f64,
    stride: f32,
    half: f64,
    x_shift: f32,
) -> f32 {
    let rem = ieee_remainder_f64(logical_left as f64 * parallax, stride as f64);
    (0.0 - rem - half) as i32 as f32 + x_shift
}

/// `Main.ComputeScAdj` (`Main.cs:65674-65695`): a screen-height/altitude
/// correction subtracted from every background layer's top. Mirrors the C#
/// `(float)(worldSurface * 16.0) / (screenY + screenHeight)` with no floor
/// on either operand.
pub(crate) fn bg_scale_adjust(world: &World, view_top: f32, view_height: f32) -> f32 {
    let num = (world.world_surface * f64::from(TILE_PX)) as f32 / (view_top + view_height);
    let mut altitude = world.height as f32 * 0.15 * TILE_PX - view_top;
    if altitude < 0.0 {
        altitude = 0.0;
    }
    altitude *= 0.00025;
    let num = num * (0.45 - altitude * altitude);
    let factor = if world.height <= 1200 {
        -500.0
    } else if world.height <= 1800 {
        -300.0
    } else {
        -150.0
    };
    num * factor
}

/// `Main.OldDrawBackground`'s legacy style table (`Main.cs:55708-55842`): the
/// six `array3` sheet ids for one style. Slots the switch never writes stay 0;
/// slot 5 is the `hellBackStyle` magma sheet (`125..127`).
fn old_background_style_sheets(
    style: i32,
    ice_back_style: i32,
    jungle_back_style: i32,
    hell_back_style: i32,
) -> [i32; 6] {
    let mut a = [0i32; 6];
    match style {
        0 => {
            a[0] = 1;
            a[1] = 2;
            a[2] = 4;
            a[3] = 3;
            a[4] = 6;
            a[5] = 5;
        }
        1 => {
            match ice_back_style {
                0 => {
                    a[1] = 33;
                    a[3] = 32;
                    a[0] = 40;
                    a[2] = 34;
                }
                1 => {
                    a[1] = 118;
                    a[3] = 117;
                    a[0] = 160;
                    a[2] = 161;
                }
                2 => {
                    a[1] = 165;
                    a[3] = 167;
                    a[0] = 164;
                    a[2] = 166;
                }
                _ => {
                    a[1] = 120;
                    a[3] = 119;
                    a[0] = 162;
                    a[2] = 163;
                }
            }
            a[4] = a[3]; // Main.cs:55747: the legacy ice sheet reuses the rock slot
        }
        2 => {
            a[0] = 62;
            a[1] = 63;
            a[2] = 64;
            a[3] = 65;
            a[4] = 143 + hell_back_style;
        }
        3 => {
            a[0] = 66;
            a[1] = 67;
            a[2] = 68;
            a[3] = 69;
            a[4] = 128 + hell_back_style;
        }
        4 => {
            a[0] = 70;
            a[1] = 71;
            a[2] = 68;
            a[3] = 72;
            a[4] = 128 + hell_back_style;
        }
        5 => {
            a[0] = 73;
            a[1] = 74;
            a[2] = 75;
            a[3] = 76;
            a[4] = 131 + hell_back_style;
        }
        6 => {
            a[0] = 77;
            a[1] = 78;
            a[2] = 79;
            a[3] = 80;
            a[4] = 134 + hell_back_style;
        }
        7 => {
            a[0] = 77;
            a[1] = 81;
            a[2] = 79;
            a[3] = 82;
            a[4] = 134 + hell_back_style;
        }
        8 => {
            a[0] = 83;
            a[1] = 84;
            a[2] = 85;
            a[3] = 86;
            a[4] = 137 + hell_back_style;
        }
        9 => {
            a[0] = 83;
            a[1] = 87;
            a[2] = 88;
            a[3] = 89;
            a[4] = 137 + hell_back_style;
        }
        10 => {
            a[0] = 121;
            a[1] = 122;
            a[2] = 123;
            a[3] = 124;
            a[4] = 140 + hell_back_style;
        }
        11 => {
            if jungle_back_style == 0 {
                a[0] = 153;
                a[1] = 147;
                a[2] = 148;
                a[3] = 149;
                a[4] = 150 + hell_back_style;
            } else {
                a[0] = 146;
                a[1] = 154;
                a[2] = 155;
                a[3] = 156;
                a[4] = 157 + hell_back_style;
            }
        }
        _ => {}
    }
    if hell_back_style == 0 {
        a[5] = 125;
    }
    if hell_back_style == 1 {
        a[5] = 126;
    }
    if hell_back_style == 2 {
        a[5] = 127;
    }
    a
}

/// Legacy flat tint (`Main.cs:55881-55883`, `:56103-56105`, `:56402-56404`):
/// the `Lighting.GetColor` byte times the biome multiplier, `(byte)((int)c * m)`.
fn old_tinted(c: [f32; 3], brightness: f32, mul: [f32; 3]) -> [f32; 4] {
    let ch = |v: f32, m: f32| (((lit_byte(v, brightness) as f32 * m) as i32) as u8) as f32 / 255.0;
    [ch(c[0], mul[0]), ch(c[1], mul[1]), ch(c[2], mul[2]), 1.0]
}

/// `ugBackTransition` overlay tint (`Main.cs:55888-55891`): every byte
/// (rgb + alpha) multiplied by the transition and re-truncated.
fn old_scale_color(c: [f32; 4], t: f32) -> [f32; 4] {
    let ch = |v: f32| {
        let byte = (v * 255.0 + 0.5) as i32;
        (((byte as f32 * t) as i32) as u8) as f32 / 255.0
    };
    [ch(c[0]), ch(c[1]), ch(c[2]), ch(c[3])]
}

/// One flat sheet sprite of the legacy backdrop (`spriteBatch.Draw(Background[id],
/// ...)`: world px like the modern pass — `WorldSceneLayerTarget.cs:52`, A07-0007 —
/// `PointClamp` split via [`push_cave_span`]).
#[allow(clippy::too_many_arguments)]
fn push_flat_sheet(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    tex: &BgTex,
    pos: [f32; 2],
    sx: f32,
    sy: f32,
    sw: f32,
    sh: f32,
    color: [f32; 4],
) {
    let wpos = underground_wpos(camera, screen, pos);
    let du = (tex.uv[2] - tex.uv[0]) / tex.w;
    let dv = (tex.uv[3] - tex.uv[1]) / tex.h;
    push_cave_span(
        r,
        wpos,
        [sw, sh],
        tex.w,
        tex.uv[0],
        tex.uv[1],
        du,
        dv,
        sx,
        sy,
        sw,
        sh,
        color,
    );
}

/// A07-0052 / `Main.cs:55948` + `TileBatch.cs:199` (`SamplerState.PointClamp`):
/// split one 16-px source span `sx..sx+16` over a `sheet_w`-wide sheet into
/// destination quads `(x_offset, width, src_x0, src_x1, frac0, frac1)`: the
/// in-sheet part first, then — when the span overhangs the right edge — a
/// strip sampling the LAST source column (`sheet_w - 1 .. sheet_w`) stretched
/// over the remainder, exactly what PointClamp repeats. `frac0`/`frac1` are
/// the piece's bounds within the original 16-px quad (corner-colour lerp).
/// C0435: the legacy dirt loop calls this per lit cell per frame, so the
/// pieces live in a fixed 2-slot array `(pieces, count)` — no heap Vec.
fn old_corner_x_pieces(
    sx: f32,
    sheet_w: f32,
) -> ([(f32, f32, f32, f32, f32, f32); 2], usize) {
    let mut out = [(0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32); 2];
    if sheet_w <= 0.0 {
        return (out, 0);
    }
    let frac = |v: f32| (v - sx) / 16.0;
    let x0 = sx.max(0.0);
    let x1 = (sx + 16.0).min(sheet_w);
    let mut n = 0usize;
    if x1 > x0 {
        let (f0, f1) = (frac(x0), frac(x1));
        out[n] = (16.0 * f0, 16.0 * (f1 - f0), x0, x1, f0, f1);
        n += 1;
    }
    if sx + 16.0 > sheet_w {
        let f0 = frac(sheet_w.max(sx));
        out[n] = (
            16.0 * f0,
            16.0 * (1.0 - f0),
            sheet_w - 1.0,
            sheet_w,
            f0,
            1.0,
        );
        n += 1;
    }
    (out, n)
}

/// One corner-lit 16x16 legacy dirt cell (`Lighting.GetCornerColors` quad,
/// `Main.cs:55947-55948` — no bottom 0.9 fold, no biome tint).
///
/// A07-0052 / `Main.cs:55948` + `TileBatch.cs:199`: the C# `tileBatch.Draw`
/// samples the sheet with `SamplerState.PointClamp` and never clamps the
/// source rectangle; `num3 = 128` with `16 * num20 + num18 + 16` reaches 136
/// on the 128-px `Background_2`, so the overhang repeats the sheet's last
/// column. Same in-sheet + last-column strip split as `push_cave_span`
/// ([`old_corner_x_pieces`]); each piece's corner colours are interpolated at
/// the split line.
#[allow(clippy::too_many_arguments)]
fn old_push_corners(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    tex: &BgTex,
    pos: [f32; 2],
    sx: f32,
    sy: f32,
    corners: [[f32; 4]; 4],
) {
    let du = (tex.uv[2] - tex.uv[0]) / tex.w;
    let dv = (tex.uv[3] - tex.uv[1]) / tex.h;
    let csy = sy.clamp(0.0, (tex.h - 16.0).max(0.0));
    let wpos = underground_wpos(camera, screen, pos);
    let lerp = |a: [f32; 4], b: [f32; 4], t: f32| -> [f32; 4] {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ]
    };
    let (pieces, n) = old_corner_x_pieces(sx, tex.w);
    for &(dx, dw, x0, x1, f0, f1) in &pieces[..n] {
        // A07-0133: `OldDrawBackground`'s `tileBatch` pass → PointClamp.
        r.push_back_sprite_corners_point_clamp(
            [wpos[0] + dx, wpos[1]],
            [dw, 16.0],
            [
                tex.uv[0] + du * x0,
                tex.uv[1] + dv * csy,
                tex.uv[0] + du * x1,
                tex.uv[1] + dv * (csy + 16.0),
            ],
            [
                lerp(corners[0], corners[1], f0),
                lerp(corners[0], corners[1], f1),
                lerp(corners[2], corners[3], f0),
                lerp(corners[2], corners[3], f1),
            ],
        );
    }
}

/// One legacy 9-/4-slice sub-quad (`Main.cs:56328`, `:56577`): the averaged
/// `Lighting.GetColor` byte tinted by the biome multipliers.
#[allow(clippy::too_many_arguments)]
fn old_push_quad(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    tex: &BgTex,
    pos: [f32; 2],
    sx: f32,
    sy: f32,
    w: f32,
    h: f32,
    tint: [i32; 3],
    mul: [f32; 3],
) {
    let ch = |v: i32, m: f32| (((v as f32 * m) as i32) as u8) as f32 / 255.0;
    push_flat_sheet(
        r,
        camera,
        screen,
        tex,
        pos,
        sx,
        sy,
        w,
        h,
        [ch(tint[0], mul[0]), ch(tint[1], mul[1]), ch(tint[2], mul[2]), 1.0],
    );
}

/// The legacy dirt cell's `drawToScreen` mode (`Main.cs:55945-56125`):
/// `!drawToScreen` is the corner gradient; under `drawToScreen` the 9-slice
/// arm requires `over(q1) && !tile.active() && WallLightAt &&
/// ugBackTransition == 0` (with the C# `try/catch` dropping an out-of-world
/// 3×3 neighbour to the flat cell), the 4-slice arm `over(q2) &&
/// ugBackTransition == 0` (no activity/wall gate), else the biome-tinted flat
/// cell. No `NotRetro` gate: `drawToScreen` already implies it.
fn old_dirt_cell_mode(
    draw_to_screen: bool,
    own: [i32; 3],
    tile_active: bool,
    wall_light: bool,
    transition: f32,
    neighbours_in_world: bool,
    q1: i32,
    q2: i32,
) -> CaveLight {
    if !draw_to_screen {
        return CaveLight::Corners;
    }
    let over = |q: i32| {
        own[0] > q || own[1] as f64 > q as f64 * 1.1 || own[2] as f64 > q as f64 * 1.2
    };
    if over(q1) && !tile_active && wall_light && transition == 0.0 {
        return if neighbours_in_world {
            CaveLight::Slice9
        } else {
            CaveLight::Flat
        };
    }
    if over(q2) && transition == 0.0 {
        CaveLight::Slice4
    } else {
        CaveLight::Flat
    }
}

/// `Main.OldDrawBackground` (`Main.cs:55582-56634`): the legacy pre-1.4
/// underground backdrop the C# draws when the "Backgrounds" setting is off
/// (`Main.cs:54266-54270`). Legacy 6-slot style table, biome (`blood/evil/holy`)
/// multipliers, corner-lit dirt sheet (`!drawToScreen`) or the `drawToScreen`
/// 9-/4-slice + biome-tinted flat dirt cell (`:55950-56125`), the
/// `ugBackTransition` overlay loop, flat surface/rock-band/transition/
/// magma-transition rows, 9-/4-slice rock and magma fields.
#[allow(clippy::too_many_arguments)]
fn old_draw_background(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    light: &LightMap,
    not_retro: bool,
    cave_parallax: f32,
    show_invisible_walls: bool,
    metrics: &tr_core::scene::SceneMetrics,
    ug_back: &mut super::bg_styles::UgBackState,
    global_brightness: f32,
    magma_bg_frame: usize,
    off_screen_range: f32,
    // `Main.drawToScreen` (`Main.cs:63436-63443`): Retro/Trippy lighting at
    // 1x zoom. The C# `OldDrawBackground` dirt loop switches to the 9-/4-slice
    // arms and biome-tinted flat cells under it (`:55945-56125`).
    draw_to_screen: bool,
) {
    let Some(dirt) = sky.underground.as_ref() else {
        return;
    };
    let h2 = dirt.h; // `Main.backgroundHeight[2]`
    let screen_pos = camera - screen * 0.5;
    // `Main.cs:55587-55588`: the 9-/4-slice thresholds from the live `gfxQuality`.
    let (q1, q2) = rock_slice_thresholds(live_gfx_quality());
    // `Main.cs:55622-55623`: the pass reads `Lighting.GlobalBrightness` after the
    // surface ramp, identical to the modern pass's `background_brightness`.
    let bg_brightness = background_brightness(screen_pos.y, world.world_surface, global_brightness);
    // `Main.cs:55624-55625`: the rock-layer ramp `value`.
    let half_h = (screen.y as i32 / 2) as f32;
    let value = ((screen_pos.y - half_h + 200.0 - world.rock_layer as f32 * 16.0) / 300.0)
        .clamp(0.0, 1.0);
    // `Main.cs:55597-55646`: the biome colour multipliers (num6/num5/num4).
    let blood = metrics.blood_tile_count;
    let evil = metrics.evil_tile_count;
    let holy = metrics.holy_tile_count;
    let num7 = if blood > evil && blood > holy {
        blood
    } else if holy > evil {
        holy
    } else if evil > holy {
        evil
    } else {
        0
    };
    let num7 = (num7 as f32 / 800.0).clamp(0.0, 1.0);
    let num8 = ((screen_pos.y - world.world_surface as f32 * 16.0) / 300.0).clamp(0.0, 1.0);
    let num9 = 1.0 * (1.0 - num8) + 0.9 * num8;
    let (mut m6, mut m5, mut m4) = (0.9f32, 0.9f32, 0.9f32);
    if blood > evil && blood > holy {
        m6 = 1.0 * num7 + m6 * (1.0 - num7);
        m5 = 0.55 * num7 + m5 * (1.0 - num7);
        m4 = 0.5 * num7 + m4 * (1.0 - num7);
    } else if evil > 0 {
        m6 = 0.8 * num7 + m6 * (1.0 - num7);
        m5 = 0.75 * num7 + m5 * (1.0 - num7);
        m4 = 1.1 * num7 + m4 * (1.0 - num7);
    } else if holy > 0 {
        m6 = 1.0 * num7 + m6 * (1.0 - num7);
        m5 = 0.7 * num7 + m5 * (1.0 - num7);
        m4 = 0.9 * num7 + m4 * (1.0 - num7);
    }
    let mul = [
        1.0 * (num9 - value) + m6 * value,
        1.0 * (num9 - value) + m5 * value,
        1.0 * (num9 - value) + m4 * value,
    ];
    // `Main.cs:55647-55689`: the legacy style pick.
    let probe = (screen_pos.x + (screen.x as i32 / 2) as f32) / 16.0;
    let num10 = probe as i32;
    let mut picked = if num10 <= world.cave_back_x[0] {
        world.cave_back_style[0]
    } else if num10 <= world.cave_back_x[1] {
        world.cave_back_style[1]
    } else if num10 > world.cave_back_x[2] {
        world.cave_back_style[3]
    } else {
        world.cave_back_style[2]
    } + 3;
    if metrics.snow_tile_count > tr_core::scene::snow_tile_threshold(world.skyblock_low_tiles)
        && (screen_pos.y + screen.y) / 16.0 < (world.height - 250) as f32
    {
        picked = 1; // Main.cs:55662-55665
    }
    if metrics.jungle_tile_count > tr_core::scene::thresholds::JUNGLE_TILE {
        if picked == 1 {
            if metrics.jungle_tile_count > metrics.snow_tile_count {
                picked = 11;
            }
        } else {
            picked = 11;
        }
    }
    if metrics.enough_tiles_for_glowing_mushroom() {
        picked = 2; // Main.cs:55680-55683
    }
    if picked != ug_back.style {
        ug_back.old_style = ug_back.style;
        ug_back.style = picked;
        ug_back.transition = 1.0;
    }
    if ug_back.transition > 0.0 {
        ug_back.transition -= 0.25;
    }
    if ug_back.transition < 0.0 {
        ug_back.transition = 0.0;
    }
    let t = ug_back.transition;
    let new_ids = old_background_style_sheets(
        ug_back.style,
        world.ice_back_style as i32,
        world.jungle_back_style as i32,
        world.hell_back_style as i32,
    );
    let old_ids = old_background_style_sheets(
        ug_back.old_style,
        world.ice_back_style as i32,
        world.jungle_back_style as i32,
        world.hell_back_style as i32,
    );
    let new_tex: [Option<&BgTex>; 6] = new_ids.map(|id| back_texture(sky, id.max(0) as usize));
    let old_tex: [Option<&BgTex>; 6] = old_ids.map(|id| back_texture(sky, id.max(0) as usize));
    // `Main.cs:55589-55590`: the 128 px tiling block (`num3`).
    let block_w = 128.0f32;
    let pro = pass_prologue(screen, screen_pos, block_w, cave_parallax, off_screen_range);
    let world_top_px = world.world_surface as f32 * TILE_PX;

    // `Main.cs:55868-55895`: the surface transition row (`array[0]`).
    let surface_y = world_top_px - screen_pos.y;
    for i in 0..pro.loops {
        for j in 0..8 {
            let cell_x = pro.start_x + block_w * i as f32 + 16.0 * j as f32;
            let wx = ((cell_x + 8.0 + screen_pos.x) / 16.0) as i32;
            let wy = ((screen_pos.y + surface_y) / 16.0) as i32;
            let c = light.get(wx, wy);
            let color = old_tinted(c, bg_brightness, mul);
            let sx = 16.0 * j as f32 + pro.jitter + 16.0;
            if let Some(tex0) = new_tex[0] {
                push_flat_sheet(
                    r,
                    camera,
                    screen,
                    tex0,
                    [cell_x + pro.jitter, surface_y],
                    sx,
                    0.0,
                    16.0,
                    16.0,
                    color,
                );
            }
            if t > 0.0 && let Some(ot) = old_tex[0] {
                push_flat_sheet(
                    r,
                    camera,
                    screen,
                    ot,
                    [cell_x + pro.jitter, surface_y],
                    sx,
                    0.0,
                    16.0,
                    16.0,
                    old_scale_color(color, t),
                );
            }
        }
    }

    // `Main.cs:55901-56194`: the dirt sheet (`array[1]`), corner-lit.
    let dirt_top = world_top_px - screen_pos.y + 16.0;
    if world_top_px <= screen_pos.y + screen.y + off_screen_range {
        let start_y = if world_top_px < screen_pos.y - 16.0 {
            (ieee_remainder(dirt_top, h2) - h2) as i32 as f32
        } else {
            dirt_top as i32 as f32
        };
        let mut loops_y = ((screen.y - start_y) / h2) as i32 + 1;
        // `Main.cs:55917`: `Camera.ScaledPosition.Y + 600f` — inside the layer
        // target `GameViewMatrix.Zoom = One` (`WorldSceneLayerTarget.cs:52`), so
        // `ScaledPosition.Y` is the unzoomed `screen_pos.y` (A07-0007).
        let scaled_top = screen_pos.y;
        let mut flag2 = false;
        if world.rock_layer * 16.0 < (scaled_top + 600.0) as f64 {
            loops_y = ((world.rock_layer * 16.0 - screen_pos.y as f64 + 600.0 - start_y as f64)
                as i32)
                / (h2 as i32);
            flag2 = true;
        }
        if loops_y > 0 && let Some(dtex) = new_tex[1] {
            for i in 0..pro.loops {
                for j in 0..loops_y {
                    for k in 0..8 {
                        for l in 0..6 {
                            let sample_y = start_y + j as f32 * 96.0 + l as f32 * 16.0 + 8.0;
                            let cell_x = pro.start_x + block_w * i as f32 + 16.0 * k as f32;
                            let tx = ((cell_x + 8.0 + screen_pos.x) / 16.0) as i32;
                            let ty = ((sample_y + screen_pos.y) / 16.0) as i32;
                            if !in_world_0(world, tx, ty) {
                                continue;
                            }
                            let c = light.get(tx, ty);
                            let cell_y = start_y + dtex.h * j as f32 + 16.0 * l as f32;
                            let sx = 16.0 * k as f32 + pro.jitter + 16.0;
                            let sy = 16.0 * l as f32;
                            if light_any_nonzero(c, bg_brightness) {
                                // `color3` = the `Lighting.GetColor` byte triple.
                                let own = [
                                    lit_byte(c[0], bg_brightness),
                                    lit_byte(c[1], bg_brightness),
                                    lit_byte(c[2], bg_brightness),
                                ];
                                let tile_active = world
                                    .tile(tx, ty)
                                    .is_some_and(|tl| tl.active());
                                // The C# `try/catch` (`:55954-56019`): an
                                // out-of-world 3×3 neighbour throws in the
                                // slice switch, the catch falls back to the
                                // flat biome-tinted whole cell.
                                let neighbours_in_world = !draw_to_screen
                                    || (in_world_0(world, tx - 1, ty - 1)
                                        && in_world_0(world, tx, ty - 1)
                                        && in_world_0(world, tx + 1, ty - 1)
                                        && in_world_0(world, tx - 1, ty)
                                        && in_world_0(world, tx + 1, ty)
                                        && in_world_0(world, tx - 1, ty + 1)
                                        && in_world_0(world, tx, ty + 1)
                                        && in_world_0(world, tx + 1, ty + 1));
                                let mode = old_dirt_cell_mode(
                                    draw_to_screen,
                                    own,
                                    tile_active,
                                    draw_to_screen
                                        && wall_light_at(world, tx, ty, show_invisible_walls),
                                    t,
                                    neighbours_in_world,
                                    q1,
                                    q2,
                                );
                                let pos = [cell_x + pro.jitter, cell_y];
                                match mode {
                                    CaveLight::Corners => {
                                        let corners = light.corner4(tx, ty);
                                        let vc = |v: [f32; 3]| {
                                            [
                                                lit_byte(v[0], bg_brightness) as f32 / 255.0,
                                                lit_byte(v[1], bg_brightness) as f32 / 255.0,
                                                lit_byte(v[2], bg_brightness) as f32 / 255.0,
                                                1.0,
                                            ]
                                        };
                                        old_push_corners(
                                            r,
                                            camera,
                                            screen,
                                            dtex,
                                            pos,
                                            sx,
                                            sy,
                                            [
                                                vc(corners[0]),
                                                vc(corners[1]),
                                                vc(corners[2]),
                                                vc(corners[3]),
                                            ],
                                        );
                                    }
                                    CaveLight::Slice9 => {
                                        // `:55954-56019`: GetColor9Slice + 9
                                        // sub-quads; `ugBackTransition == 0`
                                        // so the inner overlay arm is dead.
                                        let slices = light.slice9_raw(tx, ty);
                                        for (m, slice) in slices.iter().enumerate() {
                                            let (ox, oy, w, h, dx, dy) = nine_slice_layout(m);
                                            let nact = world
                                                .tile(tx + dx, ty + dy)
                                                .is_some_and(|tl| tl.active());
                                            let tint = slice9_sub_quad_tint(
                                                m,
                                                nact,
                                                own,
                                                [
                                                    lit_byte_slice(slice[0], bg_brightness),
                                                    lit_byte_slice(slice[1], bg_brightness),
                                                    lit_byte_slice(slice[2], bg_brightness),
                                                ],
                                            );
                                            old_push_quad(
                                                r,
                                                camera,
                                                screen,
                                                dtex,
                                                [pos[0] + ox, pos[1] + oy],
                                                sx + ox,
                                                sy + oy,
                                                w,
                                                h,
                                                tint,
                                                mul,
                                            );
                                        }
                                    }
                                    CaveLight::Slice4 => {
                                        // `:56020-56082`: GetColor4Slice, four
                                        // 8×8 quadrants (no activity/wall gate).
                                        let slices = light.quad4_raw(tx, ty);
                                        for (n, slice) in slices.iter().enumerate() {
                                            let [ox, oy] = FOUR_SLICE_OFFSETS[n];
                                            let tint = slice_sub_quad_tint(
                                                own,
                                                [
                                                    lit_byte_slice(slice[0], bg_brightness),
                                                    lit_byte_slice(slice[1], bg_brightness),
                                                    lit_byte_slice(slice[2], bg_brightness),
                                                ],
                                            );
                                            old_push_quad(
                                                r,
                                                camera,
                                                screen,
                                                dtex,
                                                [pos[0] + ox, pos[1] + oy],
                                                sx + ox,
                                                sy + oy,
                                                8.0,
                                                8.0,
                                                tint,
                                                mul,
                                            );
                                        }
                                    }
                                    CaveLight::Flat => {
                                        // `:56083-56125`: flat cell with
                                        // `color3 *= num6/num5/num4`, plus the
                                        // per-cell old-sheet overlay while
                                        // `ugBackTransition > 0` (every channel
                                        // incl. alpha scaled by the transition).
                                        let color = old_tinted(c, bg_brightness, mul);
                                        push_flat_sheet(
                                            r,
                                            camera,
                                            screen,
                                            dtex,
                                            pos,
                                            sx,
                                            sy,
                                            16.0,
                                            16.0,
                                            color,
                                        );
                                        if t > 0.0 && let Some(ot) = old_tex[1] {
                                            push_flat_sheet(
                                                r,
                                                camera,
                                                screen,
                                                ot,
                                                pos,
                                                sx,
                                                sy,
                                                16.0,
                                                16.0,
                                                old_scale_color(color, t),
                                            );
                                        }
                                    }
                                }
                            } else {
                                push_flat_sheet(
                                    r,
                                    camera,
                                    screen,
                                    dtex,
                                    [cell_x + pro.jitter, cell_y],
                                    sx,
                                    sy,
                                    16.0,
                                    16.0,
                                    [0.0, 0.0, 0.0, 1.0],
                                );
                            }
                        }
                    }
                }
            }
        }
        // `Main.cs:56129-56161`: the dirt overlay loop (old sheet, corner-lit,
        // scale = `ugBackTransition`, alpha `(byte)(255 * transition)`).
        if t > 0.0 && loops_y > 0 && let Some(ot) = old_tex[1] {
            let a = ((255.0 * t) as u8) as f32 / 255.0;
            for i in 0..pro.loops {
                for j in 0..loops_y {
                    for k in 0..8 {
                        for l in 0..6 {
                            let sample_y = start_y + j as f32 * 96.0 + l as f32 * 16.0 + 8.0;
                            let cell_x = pro.start_x + block_w * i as f32 + 16.0 * k as f32;
                            let tx = ((cell_x + 8.0 + screen_pos.x) / 16.0) as i32;
                            let ty = ((sample_y + screen_pos.y) / 16.0) as i32;
                            if !in_world_0(world, tx, ty) {
                                continue;
                            }
                            let c = light.get(tx, ty);
                            if !light_any_nonzero(c, bg_brightness) {
                                continue;
                            }
                            let corners = light.corner4(tx, ty);
                            let vc = |v: [f32; 3]| {
                                [
                                    (v[0] * bg_brightness * t * 255.0).min(255.0) as i32 as f32
                                        / 255.0,
                                    (v[1] * bg_brightness * t * 255.0).min(255.0) as i32 as f32
                                        / 255.0,
                                    (v[2] * bg_brightness * t * 255.0).min(255.0) as i32 as f32
                                        / 255.0,
                                    a,
                                ]
                            };
                            let cell_y = start_y + ot.h * j as f32 + 16.0 * l as f32;
                            old_push_corners(
                                r,
                                camera,
                                screen,
                                ot,
                                [cell_x + pro.jitter, cell_y],
                                16.0 * k as f32 + pro.jitter + 16.0,
                                16.0 * l as f32,
                                [
                                    vc(corners[0]),
                                    vc(corners[1]),
                                    vc(corners[2]),
                                    vc(corners[3]),
                                ],
                            );
                        }
                    }
                }
            }
        }
        // `Main.cs:56162-56193`: the rock-transition band (`array[2]`).
        if flag2 {
            let band_top = start_y + loops_y as f32 * h2;
            if band_top > -32.0 && let Some(band) = new_tex[2] {
                for i in 0..pro.loops {
                    for j in 0..8 {
                        let cell_x = pro.start_x + block_w * i as f32 + 16.0 * j as f32;
                        let wx = ((cell_x + 8.0 + screen_pos.x) / 16.0) as i32;
                        let wy = ((screen_pos.y + band_top) / 16.0) as i32;
                        let c = light.get(wx, wy);
                        let color = old_tinted(c, bg_brightness, mul);
                        let sx = 16.0 * j as f32 + pro.jitter + 16.0;
                        push_flat_sheet(
                            r,
                            camera,
                            screen,
                            band,
                            [cell_x + pro.jitter, band_top],
                            sx,
                            0.0,
                            16.0,
                            16.0,
                            color,
                        );
                        if t > 0.0 && let Some(ob) = old_tex[2] {
                            push_flat_sheet(
                                r,
                                camera,
                                screen,
                                ob,
                                [cell_x + pro.jitter, band_top],
                                sx,
                                0.0,
                                16.0,
                                16.0,
                                old_scale_color(color, t),
                            );
                        }
                    }
                }
            }
        }
    }

    // `Main.cs:56195-56447`: the rock sheet (`array[3]`).
    let rock_layer_px = world.rock_layer * 16.0;
    let magma_layer = magma_layer_of(world);
    let rock_top = world.rock_layer as f32 * 16.0 - screen_pos.y + 16.0 + 600.0 - 8.0;
    if rock_layer_px <= (screen_pos.y + 600.0) as f64 && let Some(tex3) = new_tex[3] {
        let rock_screen_bottom = rock_layer_px + (screen.y as f64);
        let rock_limit = (screen_pos.y - 16.0) as f64;
        let start_y = if rock_screen_bottom < rock_limit {
            (ieee_remainder(rock_top, tex3.h) - tex3.h) as i32 as f32
        } else {
            rock_top as i32 as f32
        };
        let mut loops_y = ((screen.y - start_y) / h2) as i32 + 1;
        let mut flag = false;
        if magma_layer * 16.0 < (screen_pos.y + 600.0) as f64 {
            loops_y = ((magma_layer * 16.0 - screen_pos.y as f64 + 600.0 - start_y as f64)
                as i32)
                / (h2 as i32);
            flag = true;
        }
        for i in 0..pro.loops {
            for j in 0..loops_y {
                for k in 0..8 {
                    for l in 0..6 {
                        let sample_y = start_y + j as f32 * 96.0 + l as f32 * 16.0 + 8.0;
                        let cell_x = pro.start_x + block_w * i as f32 + 16.0 * k as f32;
                        let tx = ((cell_x + 8.0 + screen_pos.x) / 16.0) as i32;
                        let ty = ((sample_y + screen_pos.y) / 16.0) as i32;
                        if !in_world_1(world, tx, ty) {
                            continue;
                        }
                        let c = light.get(tx, ty);
                        if rock_cell_skipped(
                            should_draw_background_tile_at(
                                world,
                                tx,
                                ty,
                                cave_parallax,
                                show_invisible_walls,
                            ),
                            wall_light_at(world, tx, ty, show_invisible_walls),
                            cave_parallax,
                            c,
                            bg_brightness,
                        ) {
                            continue;
                        }
                        let cell_y = start_y + tex3.h * j as f32 + 16.0 * l as f32;
                        let pos = [cell_x + pro.jitter, cell_y];
                        let sx = 16.0 * k as f32 + pro.jitter + 16.0;
                        let sy0 = 16.0 * l as f32;
                        let tile_active = world.tile(tx, ty).is_some_and(|tl| tl.active());
                        let mode = cave_slice_mode(
                            not_retro,
                            c,
                            bg_brightness,
                            t,
                            0.0,
                            tile_active,
                            q1,
                            q2,
                        );
                        let own = [
                            lit_byte(c[0], bg_brightness),
                            lit_byte(c[1], bg_brightness),
                            lit_byte(c[2], bg_brightness),
                        ];
                        match mode {
                            CaveLight::Slice9 => {
                                let slices = light.slice9_raw(tx, ty);
                                for (m, slice) in slices.iter().enumerate() {
                                    let (ox, oy, w, h, dx, dy) = nine_slice_layout(m);
                                    let nact = world
                                        .tile(tx + dx, ty + dy)
                                        .is_some_and(|tl| tl.active());
                                    // A07-0187: case 4 keeps `color3 = color`.
                                    let tint = slice9_sub_quad_tint(
                                        m,
                                        nact,
                                        own,
                                        [
                                            lit_byte_slice(slice[0], bg_brightness),
                                            lit_byte_slice(slice[1], bg_brightness),
                                            lit_byte_slice(slice[2], bg_brightness),
                                        ],
                                    );
                                    old_push_quad(
                                        r,
                                        camera,
                                        screen,
                                        tex3,
                                        [pos[0] + ox, pos[1] + oy],
                                        sx + ox,
                                        sy0 + oy,
                                        w,
                                        h,
                                        tint,
                                        mul,
                                    );
                                }
                            }
                            CaveLight::Slice4 => {
                                let slices = light.quad4_raw(tx, ty);
                                for (n, slice) in slices.iter().enumerate() {
                                    let [ox, oy] = FOUR_SLICE_OFFSETS[n];
                                    let tint = slice_sub_quad_tint(
                                        own,
                                        [
                                            lit_byte_slice(slice[0], bg_brightness),
                                            lit_byte_slice(slice[1], bg_brightness),
                                            lit_byte_slice(slice[2], bg_brightness),
                                        ],
                                    );
                                    old_push_quad(
                                        r,
                                        camera,
                                        screen,
                                        tex3,
                                        [pos[0] + ox, pos[1] + oy],
                                        sx + ox,
                                        sy0 + oy,
                                        8.0,
                                        8.0,
                                        tint,
                                        mul,
                                    );
                                }
                            }
                            _ => {
                                let color = old_tinted(c, bg_brightness, mul);
                                push_flat_sheet(
                                    r,
                                    camera,
                                    screen,
                                    tex3,
                                    pos,
                                    sx,
                                    sy0,
                                    16.0,
                                    16.0,
                                    color,
                                );
                                if t > 0.0 && let Some(ot) = old_tex[3] {
                                    let old_y = start_y + ot.h * j as f32 + 16.0 * l as f32;
                                    push_flat_sheet(
                                        r,
                                        camera,
                                        screen,
                                        ot,
                                        [pos[0], old_y],
                                        sx,
                                        sy0,
                                        16.0,
                                        16.0,
                                        old_scale_color(color, t),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        // `Main.cs:56418-56446`: the rock→magma transition row (`array[4]`).
        if flag && let Some(tex4) = new_tex[4] {
            let band_top = start_y + loops_y as f32 * h2;
            for i in 0..pro.loops {
                for j in 0..8 {
                    let cell_x = pro.start_x + block_w * i as f32 + 16.0 * j as f32;
                    let wx = ((cell_x + 8.0 + screen_pos.x) / 16.0) as i32;
                    let wy = ((screen_pos.y + band_top) / 16.0) as i32;
                    let c = light.get(wx, wy);
                    let color = old_tinted(c, bg_brightness, mul);
                    let sx = 16.0 * j as f32 + pro.jitter + 16.0;
                    let sy = (magma_bg_frame * 16) as f32;
                    push_flat_sheet(
                        r,
                        camera,
                        screen,
                        tex4,
                        [cell_x + pro.jitter, band_top],
                        sx,
                        sy,
                        16.0,
                        16.0,
                        color,
                    );
                    if t > 0.0 && let Some(ob) = old_tex[4] {
                        push_flat_sheet(
                            r,
                            camera,
                            screen,
                            ob,
                            [cell_x + pro.jitter, band_top],
                            sx,
                            sy,
                            16.0,
                            16.0,
                            old_scale_color(color, t),
                        );
                    }
                }
            }
        }
    }

    // `Main.cs:56448-56630`: the magma field (`array[5]`), no cross-fade overlay.
    if magma_layer * 16.0 <= (screen_pos.y + 600.0) as f64 && let Some(tex5) = new_tex[5] {
        let magma_top = magma_layer as f32 * 16.0 - screen_pos.y + 16.0 + 600.0 - 8.0;
        let magma_screen_bottom = magma_layer * 16.0 + (screen.y as f64);
        let magma_limit = (screen_pos.y - 16.0) as f64;
        let start_y = if magma_screen_bottom < magma_limit {
            (ieee_remainder(magma_top, h2) - h2) as i32 as f32
        } else {
            magma_top as i32 as f32
        };
        let loops_y = ((screen.y - start_y) / h2) as i32 + 1;
        // `Main.cs:56463-56464`: the magma thresholds scale ×1.5.
        let (mq1, mq2) = ((q1 as f64 * 1.5) as i32, (q2 as f64 * 1.5) as i32);
        let frame_off = h2 * magma_bg_frame as f32;
        for i in 0..pro.loops {
            for j in 0..loops_y {
                for k in 0..8 {
                    for l in 0..6 {
                        let sample_y = start_y + j as f32 * 96.0 + l as f32 * 16.0 + 8.0;
                        let cell_x = pro.start_x + block_w * i as f32 + 16.0 * k as f32;
                        let tx = ((cell_x + 8.0 + screen_pos.x) / 16.0) as i32;
                        let ty = ((sample_y + screen_pos.y) / 16.0) as i32;
                        if !in_world_1(world, tx, ty) {
                            continue;
                        }
                        let c = light.get(tx, ty);
                        if rock_cell_skipped(
                            should_draw_background_tile_at(
                                world,
                                tx,
                                ty,
                                cave_parallax,
                                show_invisible_walls,
                            ),
                            wall_light_at(world, tx, ty, show_invisible_walls),
                            cave_parallax,
                            c,
                            bg_brightness,
                        ) {
                            continue;
                        }
                        let cell_y = start_y + h2 * j as f32 + 16.0 * l as f32;
                        let pos = [cell_x + pro.jitter, cell_y];
                        let sx = 16.0 * k as f32 + pro.jitter + 16.0;
                        let sy0 = 16.0 * l as f32 + frame_off;
                        let tile_active = world.tile(tx, ty).is_some_and(|tl| tl.active());
                        let mode = cave_slice_mode(
                            not_retro,
                            c,
                            bg_brightness,
                            0.0,
                            0.0,
                            tile_active,
                            mq1,
                            mq2,
                        );
                        let own = [
                            lit_byte(c[0], bg_brightness),
                            lit_byte(c[1], bg_brightness),
                            lit_byte(c[2], bg_brightness),
                        ];
                        match mode {
                            CaveLight::Slice9 => {
                                let slices = light.slice9_raw(tx, ty);
                                for (m, slice) in slices.iter().enumerate() {
                                    let (ox, oy, w, h, dx, dy) = nine_slice_layout(m);
                                    let nact = world
                                        .tile(tx + dx, ty + dy)
                                        .is_some_and(|tl| tl.active());
                                    // A07-0187: case 4 keeps `color3 = color`.
                                    let tint = slice9_sub_quad_tint(
                                        m,
                                        nact,
                                        own,
                                        [
                                            lit_byte_slice(slice[0], bg_brightness),
                                            lit_byte_slice(slice[1], bg_brightness),
                                            lit_byte_slice(slice[2], bg_brightness),
                                        ],
                                    );
                                    old_push_quad(
                                        r,
                                        camera,
                                        screen,
                                        tex5,
                                        [pos[0] + ox, pos[1] + oy],
                                        sx + ox,
                                        sy0 + oy,
                                        w,
                                        h,
                                        tint,
                                        mul,
                                    );
                                }
                            }
                            CaveLight::Slice4 => {
                                let slices = light.quad4_raw(tx, ty);
                                for (n, slice) in slices.iter().enumerate() {
                                    let [ox, oy] = FOUR_SLICE_OFFSETS[n];
                                    let tint = slice_sub_quad_tint(
                                        own,
                                        [
                                            lit_byte_slice(slice[0], bg_brightness),
                                            lit_byte_slice(slice[1], bg_brightness),
                                            lit_byte_slice(slice[2], bg_brightness),
                                        ],
                                    );
                                    old_push_quad(
                                        r,
                                        camera,
                                        screen,
                                        tex5,
                                        [pos[0] + ox, pos[1] + oy],
                                        sx + ox,
                                        sy0 + oy,
                                        8.0,
                                        8.0,
                                        tint,
                                        mul,
                                    );
                                }
                            }
                            _ => {
                                let color = old_tinted(c, bg_brightness, mul);
                                push_flat_sheet(
                                    r,
                                    camera,
                                    screen,
                                    tex5,
                                    pos,
                                    sx,
                                    sy0,
                                    16.0,
                                    16.0,
                                    color,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    // `Main.cs:55864`/`:56632`: `OldDrawBackground` leaves
    // `Lighting.GlobalBrightness = 1.2*(1-value) + 1*value` (= `1.2 - 0.2*value`,
    // the same `value` as `Main.cs:54283-54284`) for the rest of the frame.
    set_post_bg_global_brightness(1.2 * (1.0 - value) + value);
}

#[cfg(test)]
mod old_bg_tests {
    use super::*;

    #[test]
    fn old_style_table_matches_the_legacy_switch() {
        // `Main.cs:55708-55842`: the legacy 6-slot table.
        assert_eq!(old_background_style_sheets(0, 0, 0, 0), [1, 2, 4, 3, 6, 125]);
        assert_eq!(old_background_style_sheets(0, 0, 0, 2), [1, 2, 4, 3, 6, 127]);
        // Legacy ice keeps slot 4 = slot 3 (unlike the modern `128+hell` tail).
        assert_eq!(old_background_style_sheets(1, 0, 0, 0), [40, 33, 34, 32, 32, 125]);
        assert_eq!(
            old_background_style_sheets(1, 1, 0, 1),
            [160, 118, 161, 117, 117, 126]
        );
        assert_eq!(
            old_background_style_sheets(11, 0, 0, 0),
            [153, 147, 148, 149, 150, 125]
        );
        // `Main.cs:55827`: `array3[4] = 157 + hellBackStyle` (so 2 -> 159).
        assert_eq!(
            old_background_style_sheets(11, 0, 1, 2),
            [146, 154, 155, 156, 159, 127]
        );
        assert_eq!(old_background_style_sheets(5, 0, 0, 1), [73, 74, 75, 76, 132, 126]);
    }

    #[test]
    fn old_bg_tints_truncate_every_byte_like_the_c_sharp() {
        // `Main.cs:55881-55883`: `(byte)((int)color.R * num6)` after GetColor's byte.
        assert_eq!(lit_byte(0.999, 1.0), 254);
        let t = old_tinted([0.999; 3], 1.0, [0.9; 3]);
        assert_eq!(t[0], 228.0 / 255.0);
        assert_eq!(t[3], 1.0);
        // `Main.cs:55888-55891`: the transition scale truncates rgb AND alpha bytes.
        let s = old_scale_color(t, 0.5);
        assert_eq!(s[0], 114.0 / 255.0);
        assert_eq!(s[3], 127.0 / 255.0);
    }

    #[test]
    fn a5_c0433_old_dirt_draw_to_screen_mode_matches_csharp() {
        // `Main.cs:55945-56125`: !drawToScreen always corners; drawToScreen:
        // 9-slice when over(q1) && !active && WallLight && transition==0 and
        // the 3x3 neighbour box is in-world (the C# try/catch fallback drops
        // an out-of-world neighbour to flat), 4-slice when over(q2) &&
        // transition==0, else flat.
        let bright = [214, 214, 214]; // 0.7 * 1.2 * 255 > q1=140
        let dim = [91, 91, 91]; // > q2=40, < q1
        let dark = [30, 30, 30]; // < q2
        assert_eq!(
            old_dirt_cell_mode(false, bright, false, true, 0.0, true, 140, 40),
            CaveLight::Corners
        );
        assert_eq!(
            old_dirt_cell_mode(true, bright, false, true, 0.0, true, 140, 40),
            CaveLight::Slice9
        );
        // 9-slice needs inactive tile, wall light, transition 0, in-world box.
        assert_eq!(
            old_dirt_cell_mode(true, bright, true, true, 0.0, true, 140, 40),
            CaveLight::Slice4
        );
        assert_eq!(
            old_dirt_cell_mode(true, bright, false, false, 0.0, true, 140, 40),
            CaveLight::Slice4
        );
        assert_eq!(
            old_dirt_cell_mode(true, bright, false, true, 0.25, true, 140, 40),
            CaveLight::Flat
        );
        // The C# try/catch (out-of-world neighbour) drops the 9-slice arm to
        // the flat whole cell, not the 4-slice arm.
        assert_eq!(
            old_dirt_cell_mode(true, bright, false, true, 0.0, false, 140, 40),
            CaveLight::Flat
        );
        // 4-slice has no activity/wall-light gate.
        assert_eq!(
            old_dirt_cell_mode(true, dim, true, false, 0.0, true, 140, 40),
            CaveLight::Slice4
        );
        assert_eq!(
            old_dirt_cell_mode(true, dim, true, false, 0.25, true, 140, 40),
            CaveLight::Flat
        );
        assert_eq!(
            old_dirt_cell_mode(true, dark, false, true, 0.0, true, 140, 40),
            CaveLight::Flat
        );
        // Structural: the live old dirt loop receives draw_to_screen from
        // `draw_background` and selects via `old_dirt_cell_mode`.
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod old_bg_tests").unwrap()];
        let a = code.find("fn old_draw_background(").unwrap();
        let rest = &code[a..];
        let old_fn = &rest[..rest.find("\n}\n").unwrap()];
        assert!(old_fn.contains("draw_to_screen: bool,"));
        assert!(old_fn.contains("old_dirt_cell_mode("));
        assert!(old_fn.contains("old_push_quad("));
        assert!(old_fn.contains("old_scale_color(color, t)"));
        let draw_fn = {
            let a = code.find("pub(crate) fn draw_background(").unwrap();
            &code[a..]
        };
        let call = &draw_fn[draw_fn.find("old_draw_background(").unwrap()..];
        let call = &call[..call.find(");").unwrap()];
        assert!(call.contains("draw_to_screen,"));
    }

    #[test]
    fn a5_c0434_tiled_device_quads_is_stack_backed() {
        // `draw_tiled` pushes `bgLoops` copies per surface layer per frame;
        // the layout helper must not return a heap Vec (C0434). The inline
        // 64-quad buffer covers the real 48 px sky sheet (42 copies at 1920).
        let screen = Vec2::new(2560.0, 1440.0);
        let bg_zoom = 171.0 / 128.0;
        let quads = tiled_device_quads(
            Vec2::new(1000.0, 0.0),
            bg_zoom,
            screen,
            48.0,
            300.0,
            1.0,
            0.0,
            50.0,
            0.0,
            0,
            false,
            None,
        );
        assert_eq!(quads.len(), 41);
        assert!(quads.spill.is_empty(), "41 copies stay inline");
        assert!((quads[0].0[0] - (-24.0 * bg_zoom)).abs() < 1e-3);
        // A narrow sheet (>64 copies) spills without changing indices.
        let narrow = tiled_device_quads(
            Vec2::ZERO,
            1.0,
            Vec2::new(4000.0, 100.0),
            10.0,
            10.0,
            1.0,
            0.0,
            0.0,
            0.0,
            50,
            false,
            None,
        );
        assert!(narrow.len() > 64);
        assert!(!narrow.spill.is_empty());
        assert_eq!(narrow.len(), narrow.len());
        let iterated: Vec<_> = (&narrow).into_iter().collect();
        assert_eq!(iterated.len(), narrow.len());
        for (i, q) in iterated.iter().enumerate() {
            assert_eq!(*q, narrow[i]);
        }
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod underground_bg_tests").unwrap()];
        let a = code.find("pub(crate) fn tiled_device_quads(").unwrap();
        let rest = &code[a..];
        let body = &rest[..rest.find("\n}\n").unwrap()];
        assert!(!body.contains("Vec::new()"), "no heap Vec in the layout");
        assert!(body.contains("TiledQuads::new()"));
    }

    #[test]
    fn a5_c0435_old_corner_x_pieces_is_heap_free() {
        // Per-cell call in the legacy dirt loop: fixed 2-slot array, no Vec.
        let (pieces, n) = old_corner_x_pieces(116.0, 128.0);
        assert_eq!(n, 2);
        assert_eq!(pieces[0], (0.0, 12.0, 116.0, 128.0, 0.0, 0.75));
        assert_eq!(pieces[1], (12.0, 4.0, 127.0, 128.0, 0.75, 1.0));
        let (_, empty) = old_corner_x_pieces(0.0, 0.0);
        assert_eq!(empty, 0);
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod old_bg_tests").unwrap()];
        let a = code.find("fn old_corner_x_pieces(").unwrap();
        let rest = &code[a..];
        let body = &rest[..rest.find("\n}\n").unwrap()];
        assert!(!body.contains("Vec"), "no heap allocation");
        assert!(body.contains("; 2]"), "fixed 2-slot array");
    }

    /// C0923 — `Lighting.cs:260-262` / `:396-398`: `GetColor9Slice` and
    /// `GetColor4Slice` compute `(int)(255f * c * GlobalBrightness)`
    /// (left-associative), so the old background's slice bytes must use
    /// `lit_byte_slice`, not `GetColor`'s `lit_byte`.
    #[test]
    fn a5_c0923_old_slices_use_left_assoc_lit_byte_slice() {
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod old_bg_tests").unwrap()];
        let start = code.find("fn old_draw_background(").unwrap();
        let rest = &code[start..];
        let body = &rest[..rest.find("\n}\n").unwrap()];
        assert!(
            !body.contains("lit_byte(slice["),
            "old rock/magma/dirt slices must not use GetColor grouping"
        );
        assert!(body.contains("lit_byte_slice(slice[0], bg_brightness)"));
        assert!(body.contains("lit_byte_slice(slice[1], bg_brightness)"));
        assert!(body.contains("lit_byte_slice(slice[2], bg_brightness)"));
        // Sample pair where the two groupings truncate differently.
        assert_eq!(lit_byte_slice(0.31795245, 0.32067934), 25);
        assert_eq!(lit_byte(0.31795245, 0.32067934), 26);
    }
}

#[cfg(test)]
mod underground_bg_tests {
    use super::*;
    use crate::render::tiles::{WALL_ECHO, wall_visible};

    fn world() -> World {
        let mut w = World::new("t".into(), 4200, 1200);
        w.world_surface = 356.0;
        w.rock_layer = 516.0;
        w
    }

    /// c19670: `Main.GetBackgroundCounter` (`Main.cs:62946-62953`) switches to
    /// `(uint)(GlobalTimeWrappedHourly * 40f)` in the main menu.
    #[test]
    fn background_counter_switches_to_global_time_in_the_menu() {
        assert_eq!(background_counter(false, 12.5, 1234), 1234);
        assert_eq!(background_counter(true, 0.5, 1234), 20);
        assert_eq!(background_counter(true, 2.0, 1234), 80);
        assert_eq!(background_counter(true, 0.0, 1234), 0);
    }

    #[test]
    fn layout_matches_dirt_background_with_identity_background_matrix() {
        // `Terrustaria.trwld` reference camera: tile (2196, 361) at 1600x900.
        let w = world();
        let cam = Vec2::new(2196.0 * TILE_PX, 361.0 * TILE_PX);
        let l = underground_bg_layout(&w, cam, Vec2::new(1600.0, 900.0), 192.0);
        assert_eq!(l.screen_pos, Vec2::new(cam.x - 800.0, cam.y - 450.0));
        // bgTopY = worldSurface*16 - screenPosition.Y  (+16 for the dirt sheet)
        assert_eq!(l.transition_top, 356.0 * 16.0 - (cam.y - 450.0));
        assert_eq!(l.dirt_top, l.transition_top + 16.0);
    }

    #[test]
    fn backdrop_is_zoom_invariant() {
        // A07-0007 / `WorldSceneLayerTarget.cs:52`: the backdrop content renders
        // with `GameViewMatrix.Zoom = Vector2.One`, so the whole layout —
        // including `Camera.ScaledPosition.Y` (no GameView translation) — is
        // zoom-free; the composite / background projection scales it instead.
        let w = world();
        let cam = Vec2::new(2196.0 * TILE_PX, 361.0 * TILE_PX);
        let screen = Vec2::new(1600.0, 900.0);
        let a = underground_bg_layout(&w, cam, screen, 192.0);
        assert_eq!(a.transition_top, 356.0 * 16.0 - (cam.y - 450.0));
        assert_eq!(a.dirt_top, a.transition_top + 16.0);
        // The rock clamp bottom edge is `screen_pos.y + screenHeight`.
        assert_eq!(a.scaled_bottom, cam.y - 450.0 + 900.0);
    }

    /// A07-0007 — at `ForcedMinimumZoom > 1` (2560x1440: `bg_zoom = 171/128`) the
    /// underground backdrop is laid out in world px like the C# layer-target
    /// content (`WorldSceneLayerTarget.cs:52` sets `GameViewMatrix.Zoom = One`)
    /// and the background projection (`BackgroundViewMatrix.Zoom =
    /// ForcedMinimumZoom`, `Main.cs:63703`; composite `:63919`) scales it about
    /// the view centre. The helpers must not divide by the view zoom: 16 world-px
    /// cells become `16 * bg_zoom` device px, the surface line lands at
    /// `(worldSurface*16 - cam.y) * bg_zoom + screen.y/2`, the light is sampled
    /// at the cell's own world tile and `scaled_bottom` is the unzoomed target
    /// bottom `cam.y + screen.y/2`.
    #[test]
    fn a07_0007_underground_layout_is_world_px_scaled_by_bg_zoom() {
        let w = world();
        let cam = Vec2::new(2196.0 * TILE_PX, 361.0 * TILE_PX);
        let screen = Vec2::new(2560.0, 1440.0);
        let bg_zoom = 171.0f32 / 128.0; // snapped ForcedMinimumZoom at 2560x1440
        let l = underground_bg_layout(&w, cam, screen, 192.0);
        // `Camera.ScaledPosition.Y + screenHeight` inside the zoom-1 target:
        // (cam.y - 720) + 1440, not the world-view `cam.y - 720/bg_zoom + 1440`.
        assert_eq!(l.scaled_bottom, cam.y - 720.0 + 1440.0);
        let old_scaled_bottom = cam.y - screen.y / (2.0 * bg_zoom) + screen.y;
        assert!(((old_scaled_bottom - l.scaled_bottom) - 181.05).abs() < 0.1);
        // The surface row cell (`pos = [cell_x, transition_top]`) is a 16 world-px
        // quad anchored to `worldSurface*16` in world space ...
        let pos = [l.screen_pos.x + 48.0, l.transition_top];
        let wpos = underground_wpos(cam, screen, pos);
        assert!((wpos[1] - w.world_surface as f32 * TILE_PX).abs() < 1e-3);
        // ... and the background projection maps it to the scaled device line,
        // with the 16 px cell covering 16 * bg_zoom device px.
        let device = |p: [f32; 2]| {
            [
                (p[0] - cam.x) * bg_zoom + screen.x * 0.5,
                (p[1] - cam.y) * bg_zoom + screen.y * 0.5,
            ]
        };
        let tl = device(wpos);
        let want_y = (w.world_surface as f32 * TILE_PX - cam.y) * bg_zoom + screen.y * 0.5;
        assert!((tl[1] - want_y).abs() < 1e-2, "surface line {tl:?} vs {want_y}");
        let br = device(underground_wpos(cam, screen, [pos[0] + 16.0, pos[1] + 16.0]));
        assert!((br[1] - tl[1] - 16.0 * bg_zoom).abs() < 1e-2);
        assert!((br[0] - tl[0] - 16.0 * bg_zoom).abs() < 1e-2);
        // The light sample point reads the same world tile as the drawn quad.
        let sample = [pos[0] + 8.0, pos[1] + 8.0];
        let sp = cam - screen * 0.5;
        let sampled_tile = ((sample[0] + sp.x) / TILE_PX) as i32;
        let drawn_tile = ((wpos[0] + 8.0) / TILE_PX) as i32;
        assert_eq!(sampled_tile, drawn_tile);
        // Structural: the underground helpers no longer divide by the view zoom
        // and push through the world-px helper; the black box uses it too.
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code_only = |s: &str| -> String {
            s.lines()
                .map(|line| line.split("//").next().unwrap_or(""))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let body = |name: &str| {
            let start = src.find(name).expect("function present");
            let rest = &src[start..];
            let end = rest.find("\n}\n").expect("function end");
            code_only(&rest[..end])
        };
        for name in [
            "fn push_cave_cell(",
            "fn push_cave_sub_quad(",
            "fn push_flat_sheet(",
            "fn old_push_corners(",
            "fn draw_background_draw_underworld_black_box(",
        ] {
            let b = body(name);
            assert!(
                !b.contains("zoom"),
                "{name} must stay in world px (no view-zoom divide): A07-0007"
            );
            assert!(b.contains("underground_wpos("), "{name} uses underground_wpos");
        }
        assert!(!body("fn draw_background_draw_underworld_black_box(").contains("push_screen("));
    }

    #[test]
    fn cave_parallax_maps_the_slider_range() {
        // `Main.caveParallax = 1f - (float)Main.bgScroll / 500f` (`Main.cs:4665`,
        // `:51753`): a 0.37 bar value stores bgScroll 37 (`:53028`), which the
        // underground backdrop then scrolls by 0.926.
        assert_eq!((0.37f32 * 100.0) as u8, 37);
        assert!((cave_parallax(37) - 0.926).abs() < 1e-6);
        assert_eq!(cave_parallax(0), 1.0);
        assert!((cave_parallax(100) - 0.8).abs() < 1e-6);
        // `bgScroll` is an int (`Main.cs:2625`): no 0..255 clamp, so persisted
        // `BackgroundParallax` 300/500 keep the C# factor (0.4 / 0.0).
        assert!((cave_parallax(300) - 0.4).abs() < 1e-6);
        assert!((cave_parallax(500) - 0.0).abs() < 1e-6);
    }

    /// J5-11 colour geometry (c2067): the dirt backdrop's four vertex tints keep
    /// the TL/TR/BL/BR `GetCornerColors` order. `Lighting.GetCornerColors`
    /// (`Lighting.cs:297-382`) returns BYTES (`(int)(sum * GlobalBrightness *
    /// 63.75)`, capped at 255), then `Main.cs:54926-54927` scales ONLY the
    /// bottom corners by the 0.9 `backgroundColor` with a second byte
    /// truncation (`new Color(bytes * backgroundColor)`); alpha is 1.
    #[test]
    fn dirt_backdrop_corners_apply_brightness_and_the_bottom_scale() {
        let b = 0.8f32;
        let corners = [
            [0.1, 0.2, 0.3],
            [0.4, 0.5, 0.6],
            [0.7, 0.8, 0.9],
            [0.2, 0.4, 0.6],
        ];
        let v = cave_cell_vertex_colors(corners, b);
        // `(int)(corner * 0.8 * 255)` per channel; the bottom corners are then
        // `(byte)(byte * 0.9)`.
        let expect: [[f32; 3]; 4] = [
            [20.0, 40.0, 61.0],
            [81.0, 102.0, 122.0],
            [127.0, 146.0, 164.0],
            [36.0, 72.0, 109.0],
        ];
        for (c, e) in v.iter().zip(expect) {
            for i in 0..3 {
                assert_eq!(c[i], e[i] / 255.0, "channel {i}");
            }
            assert_eq!(c[3], 1.0, "the cell quad is opaque");
        }
        // A saturated corner clamps to the byte 255 before the bottom 0.9:
        // `(byte)(255 * 0.9) = 229`, not the continuous 0.9.
        let white = cave_cell_vertex_colors([[2.0; 3]; 4], 1.0);
        assert_eq!(white[0], [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(white[2][0], 229.0 / 255.0);
    }

    /// c2066: the Flat cave arm truncates `Lighting.GetColor` to a byte, then
    /// `(byte)((int)color.R * 0.9)` (`Main.cs:54781-54783` / `:55220-55222`),
    /// then `color *= 1f - localShimmerAlpha` truncates every channel incl.
    /// alpha (`:54784-54787`, `:55223-55226`).
    #[test]
    fn flat_cave_tint_truncates_getcolor_0_9_and_shimmer_to_bytes() {
        // 0.999 * 255 = 254.745 -> 254; 254 * 0.9 = 228.6 -> 228.
        let t = flat_cave_tint([0.999; 3], 1.0, 0.0);
        assert_eq!(t[0], 228.0 / 255.0);
        assert_eq!(t[3], 1.0);
        // The old one-step float sat 1 LSB bright: trunc(0.999 * 0.9 * 255) = 229.
        assert_eq!((0.999f32 * 0.9 * 255.0) as i32, 229);
        // shimmer 0.5: 228 * 0.5 = 114; alpha (byte)(255 * 0.5) = 127.
        let half = flat_cave_tint([0.999; 3], 1.0, 0.5);
        assert_eq!(half[0], 114.0 / 255.0);
        assert_eq!(half[3], 127.0 / 255.0);
        // A saturated channel clamps at the GetColor byte: 255 * 0.9 = 229.5 -> 229.
        let full = flat_cave_tint([4.0; 3], 1.0, 0.0);
        assert_eq!(full[0], 229.0 / 255.0);
    }

    /// c2067: the 9-/4-slice tints average `Lighting.GetColor` BYTES with
    /// integer division (`(byte)((color.R + color3.R) / 2)`,
    /// `Main.cs:54704-54706` / `:54458-54460`), then re-truncate after the 0.9
    /// (`:54707-54709`), instead of averaging raw light floats.
    #[test]
    fn slice_tints_average_quantized_bytes_and_retruncate_the_0_9() {
        // 0.5 -> byte 127; 0.52 -> byte 132. C#: (127 + 132) / 2 = 129.
        let own = [lit_byte(0.5, 1.0), 0, 0];
        let slice = [lit_byte(0.52, 1.0), 0, 0];
        assert_eq!((own[0], slice[0]), (127, 132));
        let avg = slice_sub_quad_tint(own, slice);
        assert_eq!(avg[0], 129);
        // The old raw-float average quantized to 130 (one LSB brighter).
        let raw = ((0.5f32 + 0.52) * 0.5) * 255.0;
        assert_eq!(raw as i32, 130);
        // `(byte)(129 * 0.9) = (byte)116.1 = 116`.
        assert_eq!(cave_sub_quad_tint(avg)[0], 116.0 / 255.0);
    }

    /// c19609: the C# f32 groupings differ per path — `GetColor` folds
    /// `GlobalBrightness * 255f` first (`Lighting.cs:230-231`), `GetColor9Slice`
    /// / `GetColor4Slice` evaluate `255f * c * GlobalBrightness` left to right
    /// (`:260-262`, `:396-398`), and corners multiply by `GlobalBrightness *
    /// 63.75f` (`:309-310`, equal to `lit_byte` on the quartered `corner4` sum).
    #[test]
    fn light_byte_groupings_match_the_csharp_paths() {
        // GetColor: `v * (b * 255)` = 128 (the old `(v * b) * 255` gave 127);
        // corners: `(sum / 4) * (b * 255)` = 5 (old 4).
        assert_eq!(lit_byte(0.8701352, 0.57687676), 128);
        assert_eq!(lit_byte(0.052994169, 0.37), 5);
        // 9-/4-slice: `(255 * v) * b` = 25 (GetColor's grouping gives 26).
        assert_eq!(lit_byte_slice(0.31795245, 0.32067934), 25);
        assert_eq!(lit_byte(0.31795245, 0.32067934), 26);
        // c19610: a dark centre cell has no lit byte channel -> the dirt pass
        // must take the flat arm (black at shimmer 0), never `corner4`.
        assert!(!light_any_nonzero([0.0; 3], 1.0));
        assert_eq!(flat_cave_tint([0.0; 3], 1.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    }

    /// c2069: the old dirt sheet's `ugBackTransition` prologue and `num2`
    /// jitter recompute are gated on the transition alone, BEFORE the
    /// `num11 < bgLoopsY` loop (`Main.cs:55113-55122`); the band at `:55184`
    /// reuses that `num2` even when `loops_y <= 0`.
    #[test]
    fn old_dirt_fade_recomputes_the_band_jitter_even_with_zero_rows() {
        let screen = Vec2::new(1600.0, 900.0);
        let screen_pos = Vec2::new(123.0, 456.0);
        let parallax = 0.88f32;
        // New sheet 128 px -> num 96 -> jitter +1; old 144 px -> num 112 -> -7.
        let base = pass_prologue(screen, screen_pos, 96.0, parallax, 192.0).jitter;
        assert_eq!(base, 1.0);
        let Some((onum, _, _, jitter)) =
            old_dirt_fade_prologue(0.75, Some(144.0), screen, screen_pos, parallax, 192.0)
        else {
            panic!("old-sheet prologue must run on ugBackTransition > 0");
        };
        assert_eq!(onum, 112.0);
        assert_eq!(jitter, -7.0);
        assert_ne!(jitter, base);
        // transition 0 or an unresolved/too-narrow old sheet keeps the new jitter.
        assert!(
            old_dirt_fade_prologue(0.0, Some(144.0), screen, screen_pos, parallax, 192.0).is_none()
        );
        assert!(old_dirt_fade_prologue(0.75, None, screen, screen_pos, parallax, 192.0).is_none());
        assert!(
            old_dirt_fade_prologue(0.75, Some(40.0), screen, screen_pos, parallax, 192.0).is_none()
        );
    }

    /// c19608/c19618-c19623: `pass_prologue` phases in f64 like C#'s
    /// `Math.IEEERemainder(double, double)` (`Main.cs:54329`, `:54578`): at
    /// `bgScroll = 60` (`caveParallax = 0.88f`), `screenPosition.X = 25` and a
    /// 128 px block, the f64 product is 21.99999988 -> `(int)` gives -277
    /// (with the -192 pad); the old f32 path gave -278. `num / 2` is integer
    /// division (`(double)(num / 2)`).
    #[test]
    fn pass_prologue_phase_uses_double_ieee_remainder() {
        let screen = Vec2::new(1920.0, 1080.0);
        let p = pass_prologue(screen, Vec2::new(25.0, 0.0), 128.0, cave_parallax(60), 192.0);
        assert_eq!(p.start_x, -277.0);
        assert_eq!(p.jitter, -4.0);
        // The live pad: 192 under `!drawToScreen`, 0 under `drawToScreen`
        // (`ReleaseTargets`), and any `InitTargets` clamp shrinks the phase pad
        // and loop growth by the same amount.
        let p0 = pass_prologue(screen, Vec2::new(25.0, 0.0), 128.0, cave_parallax(60), 0.0);
        let p64 = pass_prologue(screen, Vec2::new(25.0, 0.0), 128.0, cave_parallax(60), 64.0);
        assert_eq!(p0.start_x, -85.0);
        assert_eq!(p0.loops, 17);
        assert_eq!(p64.start_x, -149.0);
        assert_eq!(p64.loops, 18);
        assert_eq!(p.loops, 20);
        assert_eq!(live_offscreen_range(screen, false), 192.0);
        assert_eq!(live_offscreen_range(screen, true), 0.0);
    }

    #[test]
    fn echo_walls_are_invisible_like_walldrawing() {
        // `WallDrawing.DrawWalls` (`WallDrawing.cs:91`) skips wall 318
        // (`WallID.EchoWall`) and Echo-coated walls unless
        // `ShouldShowInvisibleBlocksAndWalls` grants sight (W4-g78: the
        // Echo Monolith / Spectre Goggles) — hidden, neither draws nor
        // paints black; shown, both draw.
        assert!(!wall_visible(0, false, false));
        assert!(!wall_visible(WALL_ECHO, false, false));
        assert!(wall_visible(1, false, false));
        assert!(wall_visible(350, false, false));
        // The Echo-coating bit hides ANY wall without sight.
        assert!(!wall_visible(1, true, false));
        // Sight lifts both the 318 kind and the coating bit.
        assert!(wall_visible(WALL_ECHO, false, true));
        assert!(wall_visible(1, true, true));
        // Wall 0 never draws, sight or not.
        assert!(!wall_visible(0, false, true));
    }

    #[test]
    fn wall_light_at_reads_the_walllight_table() {
        // `Main.WallLightAt` (`Main.cs:56669-56681`): `wallLight[wall]` decides.
        // Wall 21 transmits (`Main.cs:10579`), wall 1 does not; an empty cell
        // (wall 0) transmits too (`Main.cs:10578`, `wallLight[0] = true`).
        let mut w = world();
        w.tile_mut(10, 10).unwrap().wall = 21;
        w.tile_mut(11, 10).unwrap().wall = 1;
        assert!(wall_light_at(&w, 10, 10, false));
        assert!(!wall_light_at(&w, 11, 10, false));
        assert!(wall_light_at(&w, 12, 10, false)); // wall 0 -> wallLight[0]
        // Out-of-world cells have no tile -> false (the C# would null-fill a
        // `new Tile()` whose wall 0 transmits, but the bg passes gate on
        // `InWorld(.., 1)` first, so the port never asks outside).
        assert!(!wall_light_at(&w, -1, 10, false));
    }

    #[test]
    fn wall_light_at_keeps_the_echo_coating_arm() {
        // `Main.cs:56672-56679`: a NON-light wall still counts while it carries the
        // Echo coating (`tile.invisibleWall()`) and the invisible walls are hidden.
        // The coating IS set in the original (`WorldGen.cs:966/970/976`,
        // `IO/WorldFile.cs:2672`) — the old "never set" shortcut dropped this arm.
        let mut w = world();
        w.tile_mut(10, 10).unwrap().wall = 1; // wallLight[1] == false
        assert!(!wall_light_at(&w, 10, 10, false));
        w.set_invisible_wall(10, 10, true);
        // Coated + hidden -> the backdrop still lights through it (`:56676`).
        assert!(wall_light_at(&w, 10, 10, false));
        // Coated + SHOWING invisible walls -> the escape closes (`:56678`).
        assert!(!wall_light_at(&w, 10, 10, true));
        // A light wall stays lit regardless of the coating / the show flag.
        w.tile_mut(11, 10).unwrap().wall = 21;
        w.set_invisible_wall(11, 10, true);
        assert!(wall_light_at(&w, 11, 10, false));
        assert!(wall_light_at(&w, 11, 10, true));
    }

    #[test]
    fn should_draw_background_tile_at_spreads_wall_light_under_parallax() {
        // `Main.ShouldDrawBackgroundTileAt` (`Main.cs:56636-56662`): non-zero
        // parallax counts the horizontal neighbours' wall light (`:56652`); zero
        // parallax only the cell itself (`:56657`).
        let mut w = world();
        // A light wall at x=11, the probe cell x=10 carries the NON-light
        // wall 1 (wall 0 transmits: `wallLight[0] = true`, `Main.cs:10578`).
        w.tile_mut(10, 10).unwrap().wall = 1;
        w.tile_mut(11, 10).unwrap().wall = 21;
        // Parallax on: the right neighbour keeps the cell drawn.
        assert!(should_draw_background_tile_at(&w, 10, 10, 0.88, false));
        // Parallax off: only the cell's own (non-light) wall counts.
        assert!(!should_draw_background_tile_at(&w, 10, 10, 0.0, false));
        // The left neighbour counts too (`:56652`'s `i - 1` arm).
        let mut w2 = world();
        w2.tile_mut(10, 10).unwrap().wall = 1;
        w2.tile_mut(9, 10).unwrap().wall = 21;
        assert!(should_draw_background_tile_at(&w2, 10, 10, 0.88, false));
        // The Echo coating on a neighbour spreads the same way under parallax.
        let mut w3 = world();
        // Both neighbours and the probe carry non-transmitting walls so the
        // parallax spread is the ONLY candidate the shown-coating gate can
        // see (wall 0 would transmit, `Main.cs:10578`).
        w3.tile_mut(9, 10).unwrap().wall = 1;
        w3.tile_mut(10, 10).unwrap().wall = 1;
        w3.tile_mut(11, 10).unwrap().wall = 1;
        w3.set_invisible_wall(11, 10, true);
        assert!(should_draw_background_tile_at(&w3, 10, 10, 0.88, false));
        assert!(!should_draw_background_tile_at(&w3, 10, 10, 0.88, true));
    }

    #[test]
    fn rock_transition_point_matches_getrocktransitionpoint() {
        // num = (516-356)*16 = 2560; 2560/96 = 26.67 -> 27 blocks; 356*16 + 27*96 + 32.
        let w = world();
        assert_eq!(
            get_rock_transition_point(&w, 96.0),
            5696.0 + 27.0 * 96.0 + 32.0
        );
        // Exact multiple of the block height must not round up.
        assert_eq!(
            get_rock_transition_point(&w, 2560.0),
            5696.0 + 2560.0 + 32.0
        );
    }

    #[test]
    fn rock_transition_point_truncates_each_row_first() {
        // `Main.cs:54552`: `(int)rockLayer - (int)worldSurface` truncates both rows
        // before the difference, so a fractional layer line must not leak into the
        // span; the base is `(int)worldSurface * 16` (`Main.cs:54559`).
        let mut w = world();
        w.world_surface = 356.4;
        w.rock_layer = 516.9;
        // (516 - 356) * 16 = 2560 -> 27 blocks of 96.
        assert_eq!(
            get_rock_transition_point(&w, 96.0),
            5696.0 + 27.0 * 96.0 + 32.0
        );
    }

    #[test]
    fn magma_layer_truncates_the_span_to_six_row_blocks() {
        // `Main.cs:54274-54276`: ((1200 - 330) - 356) / 6 = 85.67 -> 85 blocks.
        let w = world();
        assert_eq!(magma_layer_of(&w), 356.0 + 85.0 * 6.0 - 5.0);
    }

    #[test]
    fn background_brightness_ramps_down_over_300_px() {
        // `Main.cs:54282` with `Lighting.cs:109-116`'s reset to 1.2: full
        // brightness at and above the surface line, 1.0 once the view top is
        // 300 px below it.
        let surface_px = 356.0 * TILE_PX;
        assert_eq!(background_brightness(surface_px, 356.0, 1.2), 1.2);
        assert_eq!(background_brightness(surface_px - 1000.0, 356.0, 1.2), 1.2);
        assert!((background_brightness(surface_px + 300.0, 356.0, 1.2) - 1.0).abs() < 1e-6);
        assert_eq!(background_brightness(surface_px + 2000.0, 356.0, 1.2), 1.0);
        // Blind (Darkness debuff): `UpdateGlobalBrightness` leaves the field at
        // 1.0, so the blended backdrop is a flat 1.0 at every depth.
        for top in [surface_px, surface_px - 1000.0, surface_px + 300.0, surface_px + 2000.0] {
            assert!((background_brightness(top, 356.0, 1.0) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn background_styles_follow_hell_back_style() {
        // `Main.cs:55276-55283` + `:55458-55470`: the classic set with the animated
        // magma sheet `125 + hellBackStyle` and the hell floor `185 + hellBackStyle`.
        // W4-g72 final: the table now routes through the full 22-case
        // `background_style_sheets`; style 0 + a fresh World reproduces the
        // classic set for every hell roll.
        let mut w = world();
        w.hell_back_style = 0;
        assert_eq!(
            draw_background_update_background_styles(0, &w),
            [1, 2, 4, 3, 6, 125, 185]
        );
        w.hell_back_style = 1;
        assert_eq!(
            draw_background_update_background_styles(0, &w),
            [1, 2, 4, 3, 6, 126, 186]
        );
        w.hell_back_style = 2;
        assert_eq!(
            draw_background_update_background_styles(0, &w),
            [1, 2, 4, 3, 6, 127, 187]
        );
    }

    /// W4-g72 final: the LIVE roll→persist→draw chain. A world whose cave
    /// arrays were rolled (or loaded from the `.wld`/`.trwld`/net header —
    /// the same fields) picks a NON-zero style through the same
    /// `BgStylePickInput` the frame builds, and the sheet table follows the
    /// pick + the ice/jungle/hell variant bytes. The per-biome ids resolve to
    /// their own `Background_<id>` pages (`SkyAssets::underground_pages`) —
    /// the ids themselves are pinned here.
    #[test]
    fn w4_g72_the_draw_side_reads_the_rolled_cave_arrays() {
        let mut w = world();
        // Arm-A shape: one centre band, styles [5, 2], trailing edges at width.
        w.cave_back_x = [2100, 4200, 4200, 0];
        w.cave_back_style = [5, 2, 0, 0];
        w.ice_back_style = 2;
        w.jungle_back_style = 1;
        w.hell_back_style = 1;
        w.world_id = 7;
        let metrics = tr_core::scene::SceneMetrics::new();
        // Probe column left of the band edge → style[0] = 5, +3 = 8.
        let input = super::super::bg_styles::bg_style_pick_input(
            &w,
            &metrics,
            [100.0 * TILE_PX, 700.0 * TILE_PX],
            [1600.0, 900.0],
            magma_layer_of(&w),
        );
        let picked = super::super::bg_styles::pick_underground_background_style(&input);
        assert_eq!(picked, 8);
        // Style 8's table (Main.cs:55357-55363): 83/84/85/86 + 137+hell.
        assert_eq!(
            draw_background_update_background_styles(picked, &w),
            [83, 84, 85, 86, 138, 126, 186]
        );
        // Right of the band edge → style[1] = 2 (glowshroom), +3 = 5.
        let input = super::super::bg_styles::bg_style_pick_input(
            &w,
            &metrics,
            [3000.0 * TILE_PX, 700.0 * TILE_PX],
            [1600.0, 900.0],
            magma_layer_of(&w),
        );
        let picked = super::super::bg_styles::pick_underground_background_style(&input);
        assert_eq!(picked, 5);
        assert_eq!(
            draw_background_update_background_styles(picked, &w),
            [73, 74, 75, 76, 132, 126, 186]
        );
        // The glowshroom trump reads the metrics scan, not a World field.
        let mut m = tr_core::scene::SceneMetrics::new();
        m.mushroom_tile_count = tr_core::scene::thresholds::MUSHROOM_TILE;
        let input = super::super::bg_styles::bg_style_pick_input(
            &w,
            &m,
            [100.0 * TILE_PX, 700.0 * TILE_PX],
            [1600.0, 900.0],
            magma_layer_of(&w),
        );
        assert_eq!(
            super::super::bg_styles::pick_underground_background_style(&input),
            2
        );
        // Style 2 (Main.cs:55315-55321): 62/63/64/65 + 143+hell.
        assert_eq!(
            draw_background_update_background_styles(2, &w),
            [62, 63, 64, 65, 144, 126, 186]
        );
    }

    /// W4-g72 final: the latch/decay rides the draw — a style change arms the
    /// fade at 1 then decays 0.25 per draw (`Main.cs:54286-54303`), and full
    /// shimmer skips the pass outright (`:54260-54265`).
    #[test]
    fn w4_g72_the_ug_back_latch_steps_with_the_draw() {
        let mut s = super::super::bg_styles::UgBackState {
            style: 0,
            old_style: 0,
            transition: 0.0,
        };
        super::super::bg_styles::ug_back_step(&mut s, 8, 0.0);
        assert_eq!((s.style, s.old_style), (8, 0));
        assert_eq!(s.transition, 0.75); // armed 1, decayed once in the same step
        super::super::bg_styles::ug_back_step(&mut s, 8, 0.0);
        assert_eq!(s.transition, 0.5);
        super::super::bg_styles::ug_back_step(&mut s, 8, 0.5);
        assert_eq!(s.transition, 0.0); // any shimmer kills the fade
        super::super::bg_styles::ug_back_step(&mut s, 5, 0.0);
        assert_eq!((s.style, s.old_style), (5, 8));
        assert_eq!(s.transition, 0.75);
    }

    /// W4-g72 closeout + c19624/c19625: the cross-fade overlay wiring — the
    /// OLD-style table resolves through the same `back_texture` gate as the new
    /// one, the fade carries the OLD sheet's row pitch, and a slot with no
    /// sheet at all degrades to a skipped overlay with the NEW pass's pitch
    /// (`UgOld::pitch`'s fallback). Non-classic per-biome ids resolve to their
    /// own `Background_<id>` page (`SkyAssets::underground_pages`), never a
    /// classic stand-in; a page the atlas does not pack skips.
    #[test]
    fn w4_g72_the_crossfade_old_table_resolves_and_degrades() {
        let w = world();
        // Style 0 (classic) vs style 8 (per-biome): the old table's ids are
        // the `i == 1` old-style pass's output (`Main.cs:55266-55272`,
        // `:55485-55491`).
        let old_back = draw_background_update_background_styles(0, &w);
        assert_eq!(old_back, [1, 2, 4, 3, 6, 125, 185]);
        let new_back = draw_background_update_background_styles(8, &w);
        assert_eq!(new_back, [83, 84, 85, 86, 137, 125, 185]);
        // The classic old slots all resolve through `back_texture`.
        for id in old_back {
            assert!(back_texture(&sky_stub(), id).is_some());
        }
        // Non-classic per-biome ids resolve to THEIR OWN `Background_<id>` page
        // (`SkyAssets::underground_pages`), never a classic role sheet.
        let mut sky = sky_stub();
        let page = BgTex { uv: [0.0, 0.0, 0.2, 0.2], w: 160.0, h: 120.0 };
        for id in [83usize, 84, 85, 86, 137] {
            sky.underground_pages.insert(id, page);
        }
        for id in [83usize, 84, 85, 86, 137] {
            let tex = back_texture(&sky, id).expect("biome page resolves");
            assert_eq!((tex.w, tex.h), (160.0, 120.0), "id {id} draws its own page");
        }
        // An unpacked per-biome page degrades to `None` — never a classic sheet.
        assert!(back_texture(&sky_stub(), 83).is_none());
        // The fade's pitch: a resolved old sheet keeps its OWN height, an
        // unresolved one falls back to the new pass's pitch.
        let dirt = BgTex { uv: [0.0, 0.0, 0.1, 0.1], w: 128.0, h: 96.0 };
        let old_dirt = BgTex { uv: [0.0, 0.0, 0.1, 0.1], w: 128.0, h: 120.0 };
        let resolved = UgOld {
            sheets: [None, Some(&old_dirt), None, None, None, None, None],
            h: [0.0, 120.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            transition: 0.75,
        };
        assert_eq!(resolved.pitch(1, dirt.h), 120.0);
        assert_eq!(resolved.fade(1, dirt.h).old_pitch, 120.0);
        assert_eq!(resolved.fade(1, dirt.h).transition, 0.75);
        // Unresolved slot 3: the overlay skips (sheet None), pitch = new.
        assert_eq!(resolved.pitch(3, dirt.h), 96.0);
        assert!(resolved.fade(3, dirt.h).sheet.is_none());
        // transition 0 disables every overlay regardless of the sheet.
        let dead = UgOld { transition: 0.0, ..resolved };
        assert_eq!(dead.fade(1, dirt.h).transition, 0.0);
    }

    /// A `SkyAssets` stub carrying only the classic underground sheets — the
    /// overlay-resolution witness needs no GPU, just the `back_texture` gate.
    fn sky_stub() -> SkyAssets {
        let mut sky = SkyAssets::default();
        let tex = BgTex { uv: [0.0, 0.0, 0.1, 0.1], w: 128.0, h: 96.0 };
        sky.underground_transition = Some(tex);
        sky.underground = Some(tex);
        sky.rock = Some(tex);
        sky.rock_band = Some(tex);
        sky.magma_transition = Some(tex);
        sky.magma = [Some(tex), Some(tex), Some(tex)];
        sky.hell_bottom = [Some(tex), Some(tex), Some(tex)];
        sky
    }

    #[test]
    fn rock_cells_skip_covered_lit_and_dark_tiles() {
        // `Main.cs:54615` (`DrawBackground_DrawRockLayer`).
        let lit = [0.5, 0.4, 0.3];
        let dark = [0.0, 0.0, 0.0];
        // Covered by an active tile yet lit -> skipped (the tile hides the backdrop).
        assert!(rock_cell_skipped(false, false, 0.88, lit, 1.2));
        // The wall light of a neighbour keeps it drawn (`ShouldDrawBackgroundTileAt`).
        assert!(!rock_cell_skipped(true, false, 0.88, lit, 1.2));
        // Fully dark -> skipped.
        assert!(rock_cell_skipped(true, true, 0.88, dark, 1.2));
        // No light wall and zero parallax -> skipped even when lit, with
        // `should_draw` true so ONLY the third term can make it true
        // (`Main.cs:54615`): the first term's `!should_draw` short-circuit
        // must not mask the zero-parallax arm.
        assert!(rock_cell_skipped(true, false, 0.0, lit, 1.2));
        // The same cell WITH wall light is kept: the third term closes.
        assert!(!rock_cell_skipped(true, true, 0.0, lit, 1.2));
        // The zero tests run on byte colours: anything below one 1/255 step after the
        // GlobalBrightness fold truncates to zero, anything above stays lit.
        let faint = [0.01; 3]; // 0.01 * 1.2 * 255 = 3.06 -> byte 3
        assert!(!rock_cell_skipped(true, true, 0.88, faint, 1.2));
        let dim = [0.003 / 255.0; 3]; // 0.003 * 1.2 * 255 = 0.918 -> byte 0
        assert!(rock_cell_skipped(true, true, 0.88, dim, 1.2));
    }

    #[test]
    fn magma_cells_draw_even_when_dark_below_maxtilesy_minus_300() {
        // `Main.cs:54369` (`DrawBackground_DrawMagmaLayer`): the fully-dark skip stops at `maxTilesY - 300`.
        let dark = [0.0, 0.0, 0.0];
        assert!(magma_cell_skipped(true, true, 0.88, dark, 1.2, 900, 1200));
        assert!(!magma_cell_skipped(true, true, 0.88, dark, 1.2, 901, 1200));
    }

    #[test]
    fn magma_bg_frame_cycles_three_frames_every_eight_ticks() {
        // `Main.cs:63923-63931`: one `DoDraw` per draw, a frame every 8 draws
        // (`magmaBGFrame` is read AFTER the counter bump, so the 8th draw is
        // frame 1).
        assert_eq!(magma_bg_frame(1), 0);
        assert_eq!(magma_bg_frame(7), 0);
        assert_eq!(magma_bg_frame(8), 1);
        assert_eq!(magma_bg_frame(16), 2);
        assert_eq!(magma_bg_frame(24), 0);
    }

    /// `Main.cs:55249-55256` (and the cave arms `:54781-54796`): the fade tint
    /// truncates the `Lighting.GetColor` BYTE, re-truncates after the 0.9
    /// `backgroundColor`, then truncates again by `ugBackTransition`. The old
    /// fold (`trunc(255*L*0.9*t)`) sat one LSB brighter on e.g. L = 0.999.
    #[test]
    fn ug_old_sheet_tint_truncates_after_the_0_9_like_the_c_byte() {
        let v = ug_old_sheet_tint([0.999; 3], 1.0, 1.0, 1.0);
        // byte(255*0.999) = 254 -> *0.9 = 228.6 -> 228, not trunc(229.27) = 229.
        assert_eq!(v, [228.0 / 255.0, 228.0 / 255.0, 228.0 / 255.0, 1.0]);
        // The 8-bit alpha stays 255 at full transition / no shimmer.
        assert_eq!(v[3], 1.0);
        // `localShimmerAlpha` (dim) truncates after the 0.9: 228 * 0.5 = 114.
        let dim = ug_old_sheet_tint([0.999; 3], 1.0, 0.5, 1.0);
        assert!((dim[0] - 114.0 / 255.0).abs() < 1e-6);
        assert!((dim[3] - 127.0 / 255.0).abs() < 1e-6);
        // transition = 0.5 takes the final byte: 228 * 0.5 = 114.
        let half = ug_old_sheet_tint([0.999; 3], 1.0, 1.0, 0.5);
        assert!((half[0] - 114.0 / 255.0).abs() < 1e-6);
        assert!((half[3] - 127.0 / 255.0).abs() < 1e-6);
    }

    /// `if (gameMenu) bgTopY = 320/400/480 + pushBGTopHack` (plus the
    /// `bgStartX -= 80/120` shifts) for the non-forest chains — the seven
    /// standard chains and the desert's 480/480 pair (`Main.cs:62740`,
    /// `:62767`), with the shift accumulating onto a later per-id `-=`.
    #[test]
    fn game_menu_front_tops_match_the_chain_literals() {
        let ids = [4, 5, 6]; // no `SetBackgroundOffsets` rows
        let base = [
            (1.25, 0.40, 1800.0, 1500.0),
            (1.31, 0.43, 1950.0, 1750.0),
            (1.34, 0.49, 2100.0, 2000.0),
        ];
        let mut rows = front_layers(ids, base, [None, None, None], -150.0);
        apply_game_menu_front_tops(&mut rows, -150.0, [320.0, 400.0, 480.0], [0.0, -80.0, -120.0]);
        assert_eq!(rows[0].top, 170.0);
        assert_eq!(rows[1].top, 250.0);
        assert_eq!(rows[2].top, 330.0);
        // c2070: the menu `bgTopY = <top> + pushBGTopHack` override discards
        // the `backgroundTopMagicNumber * k` term, so `k` is zeroed too.
        for row in &rows {
            assert_eq!(row.k, 0.0, "the menu rewrite discards the magic term");
        }
        assert_eq!(rows[0].x_shift, 0.0);
        assert_eq!(rows[1].x_shift, -80.0);
        assert_eq!(rows[2].x_shift, -120.0);
        // Desert: rows 1 and 2 both 480 with the 120 shift.
        let mut desert = front_layers(ids, base, [None, None, None], -150.0);
        apply_game_menu_front_tops(&mut desert, -150.0, [320.0, 480.0, 480.0], [0.0, -120.0, -120.0]);
        assert_eq!((desert[0].top, desert[1].top, desert[2].top), (170.0, 330.0, 330.0));
        assert_eq!((desert[1].x_shift, desert[2].x_shift), (-120.0, -120.0));
        assert_eq!((desert[0].k, desert[1].k, desert[2].k), (0.0, 0.0, 0.0));
        // The shift accumulates: crimson 175 applies `bgStartX -= 1000` after
        // the menu's `-= 120` (`Main.cs:61969`).
        desert[2].x_shift += -1000.0;
        assert_eq!(desert[2].x_shift, -1120.0);
    }

    #[test]
    fn worldgen_rolls_hell_back_style() {
        // `WorldGen.cs:8193-8195`: the fixed tail order ice=Next(4),
        // hell=Next(3), jungle=Next(2). W4-g71 FINAL keep-one: it is
        // folded into `cave_bg::randomize_cave_backgrounds` on the SHARED
        // `streams.rng` (g72's landed seat, ahead of the moon draw — the former
        // standalone tail draw AND the g71 pass_rng duplicate are both gone).
        let opts = tr_core::worldgen::GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        };
        let a = tr_core::worldgen::generate(&opts);
        let b = tr_core::worldgen::generate(&opts);
        assert_eq!(a.hell_back_style, b.hell_back_style);
        assert!(a.hell_back_style < 3);
        // The wired cave roll also lands the dividers/styles + ice/jungle.
        assert_eq!(a.cave_back_x, b.cave_back_x);
        assert_eq!(a.cave_back_style, b.cave_back_style);
        assert_eq!(a.ice_back_style, b.ice_back_style);
        assert!(a.ice_back_style < 4);
        assert!(a.jungle_back_style < 2);
        // The four cave styles are pairwise distinct (the rejection loops).
        for i in 0..4 {
            for j in (i + 1)..4 {
                assert_ne!(a.cave_back_style[i], a.cave_back_style[j]);
            }
        }
        // Golden order witness: the C# tail draws ice -> hell -> jungle on the
        // one Knuth stream (`WorldGen.cs:8193-8195`). The seed-42 / width-512
        // reference values (the independent Python reference in bg_rolls' tests)
        // fail if the draw order or the stream position shifts.
        let mut rng = tr_core::unified_random::UnifiedRandom::new(42);
        let roll =
            tr_core::worldgen::cave_bg::randomize_cave_backgrounds(&mut rng, 512, [0; 4]);
        assert_eq!(roll.cave_back_x, [153, 200, 326, 0]);
        assert_eq!(roll.cave_back_style, [4, 1, 2, 5]);
        assert_eq!(
            (roll.ice_back_style, roll.hell_back_style, roll.jungle_back_style),
            (2, 0, 1)
        );
    }

    /// A07-0187 / `Main.cs:54663-54668` (`:54417-54422`, `:55994-55999`):
    /// the 9-slice `case 4` centre sub-quad keeps `color3 = color`, so its tint
    /// is `own` alone and `GetColor9Slice[4]` is never averaged in. The
    /// left-associative slice byte cast can differ by one LSB from `GetColor`'s
    /// (`lit_byte_slice == 25` vs `lit_byte == 26` for this sample pair).
    #[test]
    fn a07_0187_slice9_centre_sub_quad_keeps_own_byte() {
        let (v, b) = (0.31795245f32, 0.32067934f32);
        let own_byte = lit_byte(v, b);
        let slice_byte = lit_byte_slice(v, b);
        assert_eq!((own_byte, slice_byte), (26, 25));
        let own = [own_byte, 0, 0];
        let slice = [slice_byte, 0, 0];
        // m == 4: C# leaves color3 = color, so color2 == color (own byte, 26).
        assert_eq!(slice9_sub_quad_tint(4, false, own, slice), own);
        // The old averaged centre gave (26 + 25) / 2 = 25 (one LSB darker).
        assert_eq!(slice_sub_quad_tint(own, slice), [25, 0, 0]);
        // Other sub-quads average only while their neighbour tile is inactive.
        assert_eq!(slice9_sub_quad_tint(1, false, own, slice), [25, 0, 0]);
        assert_eq!(slice9_sub_quad_tint(1, true, own, slice), own);
        // Source guard: all four 9-slice loops (modern rock/magma + legacy
        // rock/magma) route through the helper (scan the non-test code only).
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod underground_bg_tests").unwrap()];
        assert_eq!(code.matches("let tint = slice9_sub_quad_tint(").count(), 4);
    }

    /// A07-0052 / `Main.cs:55948` + `TileBatch.cs:199`: the legacy corner quad
    /// samples with `PointClamp`, so an overhanging 16-px span repeats the last
    /// column instead of clamping `sx` to `tex.w - 16` (which shifted the whole
    /// quad to a full in-sheet tile).
    #[test]
    fn a07_0052_old_push_corners_splits_pointclamp_overhang() {
        let pieces = |sx: f32, sheet_w: f32| {
            let (a, n) = old_corner_x_pieces(sx, sheet_w);
            a[..n].to_vec()
        };
        // `Background_2` is 128 px wide = 8 columns; k = 6/7 with jitter -8..8
        // gives sx = 112..136.
        // k=5, jitter=4: sx = 100, 100..116 fits -> one full-width piece.
        let full = pieces(100.0, 128.0);
        assert_eq!(full, vec![(0.0, 16.0, 100.0, 116.0, 0.0, 1.0)]);
        // k=6, jitter=0: sx = 112, 112..128 ends exactly on the sheet edge.
        assert_eq!(
            pieces(112.0, 128.0),
            vec![(0.0, 16.0, 112.0, 128.0, 0.0, 1.0)]
        );
        // k=6, jitter=4: sx = 116 -> 12 px in-sheet + a 4 px strip of col 127.
        let split = pieces(116.0, 128.0);
        assert_eq!(split.len(), 2);
        assert_eq!(split[0], (0.0, 12.0, 116.0, 128.0, 0.0, 0.75));
        assert_eq!(split[1], (12.0, 4.0, 127.0, 128.0, 0.75, 1.0));
        // k=7, jitter=-4: sx = 124 -> 4 px in-sheet + 12 px strip of col 127.
        let split = pieces(124.0, 128.0);
        assert_eq!(split[0], (0.0, 4.0, 124.0, 128.0, 0.0, 0.25));
        assert_eq!(split[1], (4.0, 12.0, 127.0, 128.0, 0.25, 1.0));
        // k=7, jitter=4: sx = 132 -> fully past the edge, the whole quad is the
        // last column (old clamp moved it to 112..128, a full wrong tile).
        let past = pieces(132.0, 128.0);
        assert_eq!(past, vec![(0.0, 16.0, 127.0, 128.0, 0.0, 1.0)]);
        // No clamp-to-(w-16) source survives in old_push_corners.
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod underground_bg_tests").unwrap()];
        let start = code.find("fn old_push_corners(").unwrap();
        let end = start + code[start..].find("\n}\n").unwrap();
        let body = &code[start..end];
        assert!(!body.contains("tex.w - 16.0"));
        assert!(body.contains("old_corner_x_pieces("));
    }

    /// A07-0051 / `Main.cs:54921-55108`: the modern dirt backdrop under
    /// `drawToScreen` (Retro/Trippy at 1x) takes the C# 9-/4-slice arms instead
    /// of the corner gradient, with the dirt-only gates (`WallLightAt` on the
    /// 9-slice arm, no activity/wall-light gate on the 4-slice arm, no
    /// `NotRetro` gate — `drawToScreen` already implies it).
    #[test]
    fn a07_0051_dirt_draw_to_screen_slice_arms_match_csharp() {
        // 0.7 * 1.2 * 255 = 214 (> q1 = 140, > q2 = 40).
        let bright = [0.7f32; 3];
        let dim = [0.3f32; 3]; // 0.3 * 1.2 * 255 = 91 (> q2, < q1)
        let dark = [0.0f32; 3];
        assert_eq!(lit_byte(0.7, 1.2), 214);
        assert_eq!(lit_byte(0.3, 1.2), 91);
        // `!drawToScreen`: every lit cell is the corner path.
        assert_eq!(
            dirt_cell_light(false, 0.0, bright, 1.2, true, false, 0.0, 140, 40),
            CaveLight::Corners
        );
        // drawToScreen, bright, inactive, wall light, no transition -> 9-slice.
        assert_eq!(
            dirt_cell_light(true, 0.0, bright, 1.2, false, true, 0.0, 140, 40),
            CaveLight::Slice9
        );
        // The 9-slice arm needs the centre tile inactive, wall light and transition 0.
        assert_eq!(
            dirt_cell_light(true, 0.0, bright, 1.2, true, true, 0.0, 140, 40),
            CaveLight::Slice4
        );
        assert_eq!(
            dirt_cell_light(true, 0.0, bright, 1.2, false, false, 0.0, 140, 40),
            CaveLight::Slice4
        );
        assert_eq!(
            dirt_cell_light(true, 0.0, bright, 1.2, false, true, 0.25, 140, 40),
            CaveLight::Flat
        );
        // 4-slice has no activity or wall-light gate: dim but > q2 -> Slice4.
        assert_eq!(
            dirt_cell_light(true, 0.0, dim, 1.2, true, false, 0.0, 140, 40),
            CaveLight::Slice4
        );
        // transition > 0 sends both slice arms to the flat arm (overlay cell).
        assert_eq!(
            dirt_cell_light(true, 0.0, dim, 1.2, true, false, 0.25, 140, 40),
            CaveLight::Flat
        );
        // Dimmer than q2 -> flat; shimmer > 0 or dark -> flat.
        assert_eq!(
            dirt_cell_light(true, 0.0, [0.1f32; 3], 1.2, false, true, 0.0, 140, 40),
            CaveLight::Flat
        );
        assert_eq!(
            dirt_cell_light(true, 0.5, bright, 1.2, false, true, 0.0, 140, 40),
            CaveLight::Flat
        );
        assert_eq!(
            dirt_cell_light(false, 0.0, dark, 1.2, false, true, 0.0, 140, 40),
            CaveLight::Flat
        );
        // Structural: the live dirt pass selects via `dirt_cell_light` and wires
        // the flat-arm per-cell overlay only on the drawToScreen path; sky.rs
        // feeds `r.draw_to_screen()` into `draw_background`.
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod underground_bg_tests").unwrap()];
        assert!(code.contains("let light_mode = dirt_cell_light("));
        assert!(code.contains("old.fade(1, dirt_tex.h)"));
        let sky = include_str!("sky.rs").replace("\r\n", "\n");
        assert!(sky.contains("let draw_to_screen = r.draw_to_screen();"));
    }

    /// C0921 — `Main.cs:54923-54931`: in the default `!drawToScreen` dirt
    /// path the C# runs only `GetCornerColors`; the tile lookup and
    /// `WallLightAt` live in the `drawToScreen` else-branch (and the wall
    /// probe is short-circuited on an active centre tile).
    #[test]
    fn a5_c0921_dirt_cell_lookups_gated_on_draw_to_screen() {
        let src = include_str!("bg.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod old_bg_tests").unwrap()];
        let start = code.find("let (tile_active, wall_light) = if draw_to_screen {")
            .expect("gated lookup block");
        let rest = &code[start..];
        let end = rest.find("let light_mode = dirt_cell_light(").expect("light_mode call");
        let block = &rest[..end];
        assert!(block.contains("world.tile(wx, wy)"));
        assert!(block.contains("wall_light_at(world, wx, wy, show_invisible_walls)"));
        // The old eager form (lookups before dirt_cell_light) must be gone.
        assert!(!block.contains("let tile_active =\n                                world.tile"));
        // Behaviour unchanged: !drawToScreen is always Corners for a lit cell.
        let bright = [0.7f32; 3];
        assert_eq!(
            dirt_cell_light(false, 0.0, bright, 1.2, false, false, 0.0, 140, 40),
            CaveLight::Corners
        );
    }
}

#[cfg(test)]
mod surface_variant_bg_tests {
    use super::*;

    fn sheet() -> BgTex {
        // 100x200 px at the atlas origin, so `du == tex.w` and `dv == tex.h`.
        BgTex {
            uv: [0.0, 0.0, 0.5, 0.5],
            w: 100.0,
            h: 200.0,
        }
    }

    #[test]
    fn background_offsets_match_set_background_offsets() {
        // Spot rows of `Main.SetBackgroundOffsets` (`Main.cs:62066-62457`):
        // corrupt style 4, jungle style 5, mushroom style 2, crimson style 6.
        assert_eq!(bg_offsets(240), Some((Some(1.15), Some(0.30), 1800, 1500)));
        assert_eq!(bg_offsets(242), Some((Some(1.34), Some(0.49), 2100, 1400)));
        // 273 is `0.49f` widened (`Main.cs:62199`, A07-0188).
        assert_eq!(bg_offsets(273), Some((None, Some(0.49000000953674316), 2100, 1560)));
        assert_eq!(bg_offsets(235), Some((None, Some(0.33), 1950, 1550)));
        assert_eq!(bg_offsets(326), Some((None, Some(0.33000001311302185), 2000, 1740)));
        assert_eq!(bg_offsets(337), Some((Some(1.01), Some(0.3499999940395355), 2500, 2200)));
        // `261`/`262`/`219`/`220`/`221`/`321` set only the parallax — the caller's
        // `bgTopY` magic numbers survive.
        assert_eq!(bg_offsets(261), Some((None, Some(0.27), 0, 0)));
        // `222`/`223`/`224`/`237`/`238`/`239` set only `num`/`num2` (the caller's
        // `bgScale`/`bgParallax` survive).
        assert_eq!(bg_offsets(222), Some((None, None, 1800, 1400)));
        assert_eq!(bg_offsets(239), Some((None, None, 2100, 1900)));
        // Ids the five style tables reach but the C# table does not list.
        for id in [
            12, 13, 14, 15, 16, 17, 29, 30, 31, 43, 44, 45, 46, 47, 48, 56, 57, 58, 59, 60, 61,
            102, 103, 104, 105, 106, 107, 174, 175, 211, 212, 213, 214, 215, 216, 225, 226, 227,
            229, 230, 231, 232, 233, 271, 272,
        ] {
            assert_eq!(bg_offsets(id), None, "id {id} must keep the caller's row");
        }
    }

    #[test]
    fn layer_y_offsets_match_get_layer_y_offset() {
        // The whole switch (`Main.cs:61419-61476`), spot rows per arm.
        assert_eq!(layer_y_offset(59), -550.0);
        for id in [93, 168, 169, 170] {
            assert_eq!(layer_y_offset(id), -50.0, "id {id}");
        }
        assert_eq!(layer_y_offset(171), -100.0);
        assert_eq!(layer_y_offset(172), 130.0);
        assert_eq!(layer_y_offset(176), -760.0);
        assert_eq!(layer_y_offset(177), -200.0);
        assert_eq!(layer_y_offset(179), -100.0);
        for id in [180, 181, 182, 183] {
            assert_eq!(layer_y_offset(id), -350.0, "id {id}");
        }
        assert_eq!(layer_y_offset(246), -150.0);
        assert_eq!(layer_y_offset(247), -150.0);
        assert_eq!(layer_y_offset(263), -700.0);
        assert_eq!(layer_y_offset(269), -600.0);
        assert_eq!(layer_y_offset(270), -50.0);
        assert_eq!(layer_y_offset(271), -300.0);
        assert_eq!(layer_y_offset(272), -380.0);
        assert_eq!(layer_y_offset(277), -260.0);
        assert_eq!(layer_y_offset(278), -120.0);
        assert_eq!(layer_y_offset(280), -170.0);
        assert_eq!(layer_y_offset(281), -300.0);
        assert_eq!(layer_y_offset(283), -800.0);
        assert_eq!(layer_y_offset(332), -25.0);
        assert_eq!(layer_y_offset(340), -25.0);
        // The `default:` arm.
        assert_eq!(layer_y_offset(273), 0.0);
        assert_eq!(layer_y_offset(60), 0.0);
        assert_eq!(layer_y_offset(28), 0.0);
    }

    #[test]
    fn w4_g71_snow_desert_ocean_offsets_match_set_background_offsets() {
        // Snow styles 5/6/7/8 (`Main.cs:62072-62125`, `:62302-62312`).
        assert_eq!(bg_offsets(258), Some((Some(1.25), Some(0.23), 1800, 850)));
        assert_eq!(bg_offsets(259), Some((Some(1.31), Some(0.33), 1950, 1500)));
        assert_eq!(bg_offsets(260), Some((Some(1.34), Some(0.40), 2100, 1650)));
        assert_eq!(bg_offsets(263), Some((Some(1.25), Some(0.23), 1800, 1450)));
        assert_eq!(bg_offsets(264), Some((Some(1.31), Some(0.33), 1950, 1700)));
        assert_eq!(bg_offsets(265), Some((Some(1.34), Some(0.40), 2100, 2000)));
        assert_eq!(bg_offsets(267), Some((Some(1.25), Some(0.23), 1700, 1300)));
        assert_eq!(bg_offsets(266), Some((Some(1.31), Some(0.33), 1950, 1600)));
        assert_eq!(bg_offsets(268), Some((Some(1.34), Some(0.41), 2100, 1850)));
        // Style 8's rows: 298 keeps the scale, 299 keeps the caller's scale.
        // Both C# literals are `0.35f`/`0.28f` widened to double (A07-0188).
        assert_eq!(bg_offsets(298), Some((Some(1.25), Some(0.3499999940395355), 2000, 1700)));
        assert_eq!(bg_offsets(299), Some((None, Some(0.2800000011920929), 1600, 1400)));
        // Desert style 4 (`:62126-62143`) + style 2's parallax-only 207.
        assert_eq!(bg_offsets(248), Some((Some(1.30), Some(0.37), 1800, 1100)));
        assert_eq!(bg_offsets(249), Some((Some(1.40), Some(0.43), 1950, 1200)));
        assert_eq!(bg_offsets(250), Some((Some(1.70), Some(0.49), 2000, 1000)));
        assert_eq!(bg_offsets(207), Some((None, Some(0.32), 0, 0)));
        // Desert styles 51/52/53: the shared middle-row arm and far-row arm
        // (`:62331-62354`); the 2x2-animated middles keep their frame steps.
        for id in [303, 304, 305, 307, 308, 309, 311, 312, 313, 315, 316, 317] {
            assert_eq!(bg_offsets(id), Some((None, Some(0.3499999940395355), 2400, 1900)), "id {id}");
        }
        for id in [306, 310, 314, 318] {
            assert_eq!(bg_offsets(id), Some((None, Some(0.25999999046325684), 1800, 1700)), "id {id}");
        }
        // Classic snow/desert/ocean ids are NOT in the C# table.
        for id in [37, 38, 39, 95, 96, 97, 21, 20, 108, 109, 217, 218, 28, 110, 111, 209, 210, 283, 332, 340] {
            assert_eq!(bg_offsets(id), None, "id {id} keeps the caller's row");
        }
        // The desert-51 middle rows animate (`GetBackgroundRect` 15-tick set).
        for id in [303, 305, 307, 309, 311, 313, 315, 317] {
            assert_eq!(background_frame_step(id), 15, "id {id}");
        }
        // 304/306/etc are static sheets.
        for id in [304, 306, 308, 310, 312, 314, 316, 318] {
            assert_eq!(background_frame_step(id), 0, "id {id}");
        }
    }

    #[test]
    fn w4_g71_ocean_water_line_matches_update_ocean_water_line_for_ambience() {
        // `Main.cs:61644-61663`: the five classic sheets sit 102 px below the
        // layer top, the shimmer ocean 283 at 124; 332/340 keep num2 = 0.
        for id in [28, 110, 111, 209, 210] {
            assert_eq!(ocean_water_line_offset(id), 102.0, "ocean {id}");
        }
        assert_eq!(ocean_water_line_offset(283), 124.0);
        assert_eq!(ocean_water_line_offset(332), 0.0);
        assert_eq!(ocean_water_line_offset(340), 0.0);
        // The full line: bgTopY + GetLayerYOffset + num2 * bgScale. With the
        // Step2 state (scale 2.3, top magic*1400+1260+scAdj+30) at magic 0,
        // scAdj 0: ocean 28 -> 1290 + 0 + 102*2.3 = 1524.6; ocean 283 ->
        // 1290 - 800 + 124*2.3 = 775.2.
        let top = 1260.0 + 30.0;
        let scale = 2.3;
        let line28 = top + layer_y_offset(28) + ocean_water_line_offset(28) * scale;
        assert!((line28 - 1524.6).abs() < 1e-3, "line28 {line28}");
        let line283 = top + layer_y_offset(283) + ocean_water_line_offset(283) * scale;
        assert!((line283 - 775.2).abs() < 1e-3, "line283 {line283}");
    }

    /// W4-g72 closeout: the SURFACE-OWNERSHIP verification — the five
    /// v16-owned variants read the g71-shape `setBG` style→ids expansion
    /// (`surface_bg_texture_ids`, slots 1/2/4/5/8), while the forest/desert/
    /// snow/ocean style tables are g70/g71's (this lane pins their style-0
    /// rows and does NOT re-port the tables). Pins the five variants' default
    /// (style 0) rows and one non-default row each, plus the slot-3/6/7/9
    /// `None` verdicts that mark the g71-owned tables as unported HERE.
    #[test]
    fn w4_g72_the_surface_variants_read_the_g71_shape_set_bg_tables() {
        use tr_core::world::surface_bg_texture_ids;
        // The five v16-owned variants' style-0 (default) rows — the exact ids
        // the sky.rs front-loop chains draw (`world.*_bg()` at style 0).
        assert_eq!(surface_bg_texture_ids(1, 0), Some([12, 13, 14])); // corrupt
        assert_eq!(surface_bg_texture_ids(2, 0), Some([15, 16, 17])); // jungle
        assert_eq!(surface_bg_texture_ids(4, 0), Some([29, 30, 31])); // hallow
        assert_eq!(surface_bg_texture_ids(5, 0), Some([43, 44, 45])); // crimson
        assert_eq!(surface_bg_texture_ids(8, 0), Some([46, 47, 48])); // mushroom
        // One non-default row each — the style→ids expansion is LIVE, not a
        // style-0 pin (the g71-shape the surface chains read).
        assert_eq!(surface_bg_texture_ids(1, 1), Some([56, 57, 58]));
        assert_eq!(surface_bg_texture_ids(2, 1), Some([59, 60, 61]));
        assert_eq!(surface_bg_texture_ids(4, 1), Some([102, 103, 104]));
        assert_eq!(surface_bg_texture_ids(5, 1), Some([105, 106, 107]));
        assert_eq!(surface_bg_texture_ids(8, 1), Some([231, 232, 233]));
        // The g71-owned slots (snow 3, desert 6, ocean 7, underworld 9) and the
        // g70 forest slots (0/10/11/12) are NOT in this lane's table — their
        // style tables are g70/g71's to port (the sky.rs chains pin style 0).
        // Merger re-pin (batch-M): g71's snow table (slot 3) landed in the
        // SAME `surface_bg_texture_ids` match — its style-0 row is now Some
        // ([37,38,39], the g71 witness pins the full 16-arm table). The
        // forest/desert/ocean/underworld slots keep their own tables
        // (`forest_bg_set`/`desert_bg_set`/`ocean_bg_texture_id`/
        // `underworld_bg_set`) and stay None here.
        assert_eq!(surface_bg_texture_ids(3, 0), Some([37, 38, 39]));
        for slot in [0, 6, 7, 9, 10, 11, 12] {
            assert_eq!(surface_bg_texture_ids(slot, 0), None, "slot {slot} has its own table");
        }
    }

    #[test]
    fn background_frame_steps_match_get_background_rect() {
        // `Main.cs:62902-62944`.
        assert_eq!(background_frame_step(235), 20);
        assert_eq!(background_frame_step(219), 15);
        assert_eq!(background_frame_step(271), 15);
        assert_eq!(background_frame_step(281), 5);
        assert_eq!(background_frame_step(240), 0);
        assert_eq!(background_frame_step(105), 0);
    }

    #[test]
    fn background_frame_halves_the_sheet_and_insets_two_pixels() {
        let tex = sheet();
        // `step == 0`: the whole sheet (`GetBackgroundRect` returns `null`).
        assert_eq!(background_frame(&tex, 0, 7).w, 100.0);

        // `Frame(2, 2, num % 2, num / 2)` then `Inflate(0, -2)`:
        // half the sheet, 4 px shorter, top down 2 px.
        let f = background_frame(&tex, 15, 0); // num = 0 -> col 0, row 0
        assert_eq!((f.w, f.h), (50.0, 96.0));
        assert_eq!(f.uv[0], 0.0);
        assert_eq!(f.uv[2], 0.25);
        // 2 px of 200 -> 0.005 in `v`; the bottom keeps the row's end minus 2 px.
        assert!((f.uv[1] - 0.005).abs() < 1e-6, "v0 = {}", f.uv[1]);
        assert!((f.uv[3] - 0.245).abs() < 1e-6, "v1 = {}", f.uv[3]);

        // num = 1 -> col 1, row 0; num = 2 -> col 0, row 1.
        let f = background_frame(&tex, 15, 15);
        assert!((f.uv[0] - 0.25).abs() < 1e-6, "u0 = {}", f.uv[0]);
        assert!((f.uv[1] - 0.005).abs() < 1e-6, "v0 = {}", f.uv[1]);
        let f = background_frame(&tex, 15, 30);
        assert_eq!(f.uv[0], 0.0);
        assert!((f.uv[1] - 0.255).abs() < 1e-6, "v0 = {}", f.uv[1]);
        // num wraps every four frames.
        assert_eq!(
            background_frame(&tex, 15, 60).uv[1],
            background_frame(&tex, 15, 0).uv[1]
        );
    }

    #[test]
    fn front_layers_apply_set_background_offsets_and_double_the_scale() {
        // Corrupt style 4 = `[240, 241, 242]`: all three rows are in the table,
        // so both the scale and the `bgTopY` magic numbers are replaced.
        let l = front_layers(
            [240, 241, 242],
            [
                (1.25, 0.40, 1800.0, 1500.0),
                (1.31, 0.43, 1950.0, 1750.0),
                (1.34, 0.49, 2100.0, 2000.0),
            ],
            [Some(sheet()), None, None],
            -150.0,
        );
        assert_eq!(l[0].scale, 1.15 * 2.0);
        assert_eq!(l[0].parallax, 0.30);
        assert_eq!((l[0].k, l[0].top), (1800.0, 1500.0 - 150.0));
        assert_eq!(l[2].scale, 1.34 * 2.0);
        assert_eq!((l[2].k, l[2].top), (2100.0, 1400.0 - 150.0));
        assert!(l[1].tex.is_none());

        // Jungle style 1 = `[59, 60, 61]`: no offsets, so the caller's rows win.
        let l = front_layers(
            [59, 60, 61],
            [
                (1.25, 0.40, 1800.0, 1660.0),
                (1.31, 0.43, 1950.0, 1840.0),
                (1.34, 0.49, 2100.0, 2060.0),
            ],
            [None, None, None],
            -150.0,
        );
        assert_eq!(l[0].scale, 2.5);
        assert_eq!(l[0].parallax, 0.40);
        assert_eq!((l[0].k, l[0].top), (1800.0, 1510.0));

        // Mushroom style 2 keeps row 1's 20-tick frame animation.
        let l = front_layers([234, 235, 236], [(1.25, 0.4, 0.0, 0.0); 3], [None; 3], 0.0);
        assert_eq!(
            (l[1].parallax, l[1].top, l[1].frame_step),
            (0.33, 1550.0, 20)
        );
    }

    #[test]
    fn mushroom_tint_lifts_the_blue_channel_most() {
        // A dark base so the byte-max never swallows the glow.
        let base = [0.05, 0.1, 0.2];
        // `num5` at the middle of `Next(28, 42) * 0.001` with `mouseTextColor`
        // at its rest value 225: 0.035 + 45/5000 = 0.044.
        let num5 = 0.035 + (270.0 - 225.0) / 5000.0;
        let t = mushroom_tint(base, 1.0, 0.5, [0.3, 0.45, 0.9], num5);
        // `(0.3, 0.45 + num5/2, 0.9 + num5) * 255 * 0.5`, clamped to 255.
        assert_eq!((t[0] * 255.0) as i32, 38);
        assert_eq!((t[1] * 255.0) as i32, 60);
        assert_eq!((t[2] * 255.0) as i32, 120);
        // The channel is never pushed below the base colour's byte.
        let dark = mushroom_tint([0.0, 0.0, 0.9], 1.0, 0.5, [0.0, 0.0, 0.0], 0.0);
        assert_eq!(dark[2], (0.9f32 * 255.0) as i32 as f32 / 255.0);
        // The cross-fade alpha scales the tint (`num4 = Colour.A / 255`).
        let faded = mushroom_tint(base, 0.25, 0.5, [0.3, 0.45, 0.9], num5);
        assert!(faded[2] < t[2] * 0.3, "faded b = {}", faded[2] * 255.0);
    }

    /// c2071: `ColorOfSurfaceBackgroundsModified = base * alpha`
    /// (`Main.cs:61202`) truncates `baseByte * raw_alpha` (XNA
    /// `Color * float`); the byte-quantized `num4` (`:61679`) only drives the
    /// glow term / the `x > (int)modified.R` compare (`:61704-61715`).
    #[test]
    fn mushroom_tint_truncates_the_base_with_raw_alpha_not_the_quantized_alpha() {
        let base = [200.0 / 255.0, 0.0, 0.0];
        let t = mushroom_tint(base, 0.3, 0.5, [0.0, 0.0, 0.0], 0.0);
        // C#: (int)(200 * 0.3f) = 60; the quantized alpha gave trunc(200*76/255) = 59.
        assert_eq!((t[0] * 255.0) as i32, 60);
        // The same base channel in G takes the same raw-alpha path.
        let t_g = mushroom_tint([0.0, 200.0 / 255.0, 0.0], 0.3, 0.5, [0.0, 0.0, 0.0], 0.0);
        assert_eq!((t_g[1] * 255.0) as i32, 60);
    }

    /// c2075: `Main.ComputeScAdj` (`Main.cs:65674-65695`) divides
    /// `(float)(worldSurface * 16.0)` by `screenY + screenHeight` with no
    /// `.max(1.0)` floors: a zero `worldSurface` gives `num = 0 -> scAdj = 0`,
    /// and a sub-1 denominator divides through.
    #[test]
    fn bg_scale_adjust_matches_compute_sc_adj_without_floors() {
        let mut w = World::new("t".into(), 4200, 1200);
        w.world_surface = 0.0;
        // The old numerator floor produced 16/1800 * ... * -500 != 0.
        assert_eq!(bg_scale_adjust(&w, 900.0, 900.0), 0.0);
        w.world_surface = 300.0;
        // view_top + view_height = 0.5 (old floor clamped it to 1.0);
        // altitude = 1200*0.15*16 - 2880 = 0 -> factor -500 (height <= 1200).
        let got = bg_scale_adjust(&w, 2880.0, -2879.5);
        let expected = (4800.0f32 / 0.5) * (0.45 - 0.0) * -500.0;
        assert_eq!(got, expected);
    }

    /// c2073 (Step1 + Step2): `DrawSurfaceBG_BackMountainsStep1` fixes
    /// `bgWidthScaled = (int)(1024f * bgScale)` once for every far row
    /// (`Main.cs:61490-61497`) and `DrawSurfaceBG_DrawBackMountainsLayer`
    /// steps `bgStartX + bgWidthScaled * i` (`:61413`); Step2 rows share the
    /// near-forest gate's `(int)(backgroundWidth[treeMntBGSet1[1]] * 1.15f * 2f)`
    /// (`:61171-61178`) or Step1's 2048, never their own sheet width.
    #[test]
    fn step1_mountains_stride_on_1024_times_scale_not_the_sheet_width() {
        for tex_w in [512.0, 1024.0, 2048.0] {
            assert_eq!(
                tiled_stride(tex_w, 2.0, false, Some(1024.0)),
                2048.0,
                "sheet {tex_w}"
            );
            // Step2 under the near-forest gate: shared `near_w * 2.3`, not `tex_w`.
            let near = tiled_stride(tex_w, 2.3, false, Some(512.0));
            assert_eq!(near, (512.0f32 * 2.3) as i32 as f32, "step2 sheet {tex_w}");
            assert_eq!(near, 1177.0, "step2 sheet {tex_w}");
        }
        // Rows without a shared phase width keep the sheet-derived stride.
        assert_eq!(tiled_stride(512.0, 2.0, false, None), 1024.0);
        assert_eq!(tiled_stride(1024.0, 2.0, false, None), 2048.0);
        // Phase/stride are the shared 2048 px: IEEERemainder(0, 2048) - 1024.
        assert_eq!(tiled_start_x(0.0, 0.15, 2048.0, 1024.0, 0.0), -1024.0);
    }

    /// A07-0188 / `Main.cs:946`, `:61492`: `Main.bgParallax` is a C# `double`;
    /// widening the f32 literal `0.4f` (0.4000000059604645) moves
    /// `IEEERemainder(1280 * 0.4, 1024)` off the exact `+512` tie, flipping
    /// `bgStartX` from -1024 to 0 (a whole block phase jump).
    #[test]
    fn a07_0188_bg_parallax_is_double_in_phase_and_offsets() {
        // Exact double 0.4: 1280 * 0.4 rounds to 512.0 ->
        // IEEERemainder(512, 1024) = +512 (banker's round of 0.5 -> 0).
        assert_eq!(tiled_start_x_f64(1280.0, 0.4, 1024.0, 512.0, 0.0), -1024.0);
        // f32-widened 0.4f: product 512.0000076 -> remainder -511.9999924 -> 0.
        assert_eq!(tiled_start_x(1280.0, 0.4, 1024.0, 512.0, 0.0), 0.0);
        // `tiled_device_quads` carries the double through to the phase.
        let camera = Vec2::new(1280.0 + 50.0, 0.0);
        let screen = Vec2::new(100.0, 100.0);
        let quads = tiled_device_quads(
            camera, 1.0, screen, 1024.0, 64.0, 1.0, 0.4, 0.0, 0.0, 0, false, None,
        );
        assert_eq!(quads[0].0[0], -1024.0);
        let widened = tiled_device_quads(
            camera,
            1.0,
            screen,
            1024.0,
            64.0,
            1.0,
            f64::from(0.4f32),
            0.0,
            0.0,
            0,
            false,
            None,
        );
        assert_eq!(widened[0].0[0], 0.0);
        // The offsets table keeps the C# double literals: plain `0.3` stays the
        // double 0.3, the C# `0.35f` entries arrive widened as 0.3499999940395355.
        assert_eq!(bg_offsets(240).and_then(|o| o.1), Some(0.3));
        assert_eq!(bg_offsets(298).and_then(|o| o.1), Some(0.3499999940395355));
        assert_ne!(f64::from(0.35f32), 0.35);
        // Forest row 0 base is the C# double 0.4; 91 is the widened `0.27f`.
        let rows = forest_layers([9, 10, 11], [None; 3], -150.0, None, false);
        assert_eq!(rows[0].parallax, 0.4);
        assert_eq!(rows[0].depth, 1.0f32 / 0.4f32);
        let r91 = forest_layers([91, -1, 92], [None, None, None], -150.0, None, false);
        assert_eq!(r91[0].parallax, 0.27000001072883606);
    }
}

/// W4-g70: `DrawSurfaceBG_Forest`'s per-id parallax math (`Main.cs:62955-63204`)
/// and the forest rows of `SetBackgroundOffsets` (`:62066-62457`). The tops
/// carry the front loop's `pushBGTopHack = -150`. Written, not run.
#[cfg(test)]
mod w4_g70_forest_layer_tests {
    use super::*;

    const HACK: f32 = -150.0;

    fn tex() -> Option<BgTex> {
        Some(BgTex { uv: [0.0, 0.0, 1.0, 1.0], w: 1024.0, h: 512.0 })
    }

    /// c19671/c19672/c19673: a `-1` row (`tex == None`) opens no `DrawToDepth`
    /// boundary in C# — Forest rows 1/2 are gated on `bgTexIndexes[i] >= 0`
    /// (`Main.cs:63070`, `:63132`) while row 0's boundary (`:62986`) precedes the
    /// gate; the other biomes gate every row the same way. `emits_boundary`
    /// carries that per-row flag.
    #[test]
    fn front_layer_boundaries_match_the_csharp_id_gates() {
        let r91 = forest_layers([91, -1, 92], [tex(), None, tex()], HACK, None, false);
        assert_eq!(r91.map(|l| l.emits_boundary), [true, false, true]);
        let frame = Some(BgTex { uv: [0.5, 0.5, 1.0, 1.0], w: 100.0, h: 100.0 });
        let r173 = forest_layers([173, -1, -1], [tex(), None, None], HACK, frame, false);
        assert_eq!(r173.map(|l| l.emits_boundary), [true, false, false]);
        let base = [(1.25, 0.40, 1800.0, 1500.0); 3];
        let fallback = front_layers([26, 27, -1], base, [tex(), tex(), None], HACK);
        assert_eq!(fallback.map(|l| l.emits_boundary), [true, true, false]);
        let desert = front_layers([207, 208, -1], base, [tex(), tex(), None], HACK);
        assert_eq!(desert.map(|l| l.emits_boundary), [true, true, false]);
        let snow = front_layers([-1, -1, -1], base, [None; 3], HACK);
        assert_eq!(snow.map(|l| l.emits_boundary), [false, false, false]);
    }

    /// Style 0 (`[9, 10, 11]`): the plain row bases — scale 1.25/1.31/1.34 x2,
    /// parallax 0.40/0.43/0.49, tops 1500/1750/2000 minus the 150 hack. The
    /// row-0 double offsets call is a no-op for untabled ids, so its ×2
    /// survives (`Main.cs:62984-62989`).
    #[test]
    fn style_zero_keeps_the_row_bases() {
        let rows = forest_layers([9, 10, 11], [tex(); 3], HACK, None, false);
        assert!((rows[0].scale - 2.5).abs() < 1e-6);
        assert_eq!(rows[0].parallax, 0.40);
        assert_eq!((rows[0].k, rows[0].top), (1800.0, 1350.0));
        assert!((rows[1].scale - 2.62).abs() < 1e-6);
        assert_eq!(rows[1].parallax, 0.43);
        assert_eq!((rows[1].k, rows[1].top), (1950.0, 1600.0));
        assert!(!rows[1].flip, "only 51/54 mirror");
        assert!((rows[2].scale - 2.68).abs() < 1e-6);
        assert_eq!(rows[2].parallax, 0.49);
        assert_eq!((rows[2].k, rows[2].top), (2100.0, 1850.0));
        // The DrawToDepth boundaries are 1/parallax per row.
        assert!((rows[0].depth - 2.5).abs() < 1e-6);
        assert!((rows[2].depth - 1.0 / 0.49).abs() < 1e-6);
    }

    /// Style 1 (`[50, 51, 52]`): the -50 nudges on every row and the row-1
    /// mirror (`Main.cs:63009-63012`, `:63102-63105`, `:63125`, `:63172-63175`).
    #[test]
    fn style_one_nudges_fifty_and_mirrors_row_one() {
        let rows = forest_layers([50, 51, 52], [tex(); 3], HACK, None, false);
        assert_eq!(rows[0].top, 1300.0);
        assert_eq!(rows[1].top, 1550.0);
        assert!(rows[1].flip);
        assert_eq!(rows[2].top, 1800.0);
        assert!(!rows[0].flip && !rows[2].flip);
    }

    /// Style 3 (`[91, -1, 92]`): row 0 drops to 0.27/1.2 and its top rewrites
    /// to 1600/1400 then +200; row 2 drops to 0.42/1.3 AFTER the offsets call
    /// and nudges +150 (`Main.cs:62960-62964`, `:62993-62996`, `:63017-63020`,
    /// `:63142-63147`, `:63180-63183`).
    #[test]
    fn style_91_rewrites_row_zero_and_drops_row_two() {
        let rows = forest_layers([91, -1, 92], [tex(), None, tex()], HACK, None, false);
        assert_eq!(rows[0].parallax, 0.27000001072883606);
        assert!((rows[0].scale - 2.4).abs() < 1e-6);
        assert_eq!((rows[0].k, rows[0].top), (1600.0, 1450.0));
        assert!(rows[1].tex.is_none(), "-1 draws nothing");
        assert_eq!(rows[2].parallax, 0.42);
        assert!((rows[2].scale - 2.6).abs() < 1e-6);
        assert_eq!((rows[2].k, rows[2].top), (2100.0, 2000.0));
        // The drop lands AFTER the row's DrawToDepth (`:61456`): the
        // boundary keeps the pre-drop 0.49, the X phase uses 0.42.
        assert!((rows[2].depth - 1.0 / 0.49).abs() < 1e-6);
    }

    /// Style 6 (`[173, -1, -1]`): row 0 is 0.25/1.3, top 1600/1400 +200, and
    /// the DRAWN sheet is the 251..254 frame the caller resolved
    /// (`Main.cs:62965-62969`, `:62997-63000`, `:63021-63024`, `:63054-63061`).
    #[test]
    fn style_173_swaps_the_drawn_sheet_to_the_frame() {
        let frame = Some(BgTex { uv: [0.5, 0.5, 1.0, 1.0], w: 100.0, h: 100.0 });
        let rows = forest_layers([173, -1, -1], [tex(), None, None], HACK, frame, false);
        assert_eq!(rows[0].parallax, 0.25);
        assert!((rows[0].scale - 2.6).abs() < 1e-6);
        assert_eq!((rows[0].k, rows[0].top), (1600.0, 1450.0));
        assert_eq!(rows[0].tex, frame);
        // The frame id ladder: 251 + (counter / 10) % 4 (`Main.cs:63056-63058`).
        assert_eq!(forest_173_frame_id(0), 251);
        assert_eq!(forest_173_frame_id(9), 251);
        assert_eq!(forest_173_frame_id(10), 252);
        assert_eq!(forest_173_frame_id(39), 254);
        assert_eq!(forest_173_frame_id(40), 251);
    }

    /// Style 10 (`[282, -1, -1]`): the 1.4 pre-write is dead — the id's own
    /// `SetBackgroundOffsets` entry (2.6/0.25, 1800/1340) overwrites it, and
    /// the second offsets call (`:62989`) lands AFTER the ×2 with no
    /// re-multiply, so the tabled scale stays 2.6 (`Main.cs:62980-62989`,
    /// `:62224-62229`).
    #[test]
    fn style_282_rides_its_offsets_table_entry() {
        let rows = forest_layers([282, -1, -1], [tex(), None, None], HACK, None, false);
        assert_eq!(rows[0].scale, 2.6);
        assert_eq!(rows[0].parallax, 0.25);
        assert_eq!((rows[0].k, rows[0].top), (1800.0, 1190.0));
    }

    /// Style 11 (`[330, 329, 328]`): row 0's table top 1750/1450 then -150;
    /// row 1's 1900/1600 rewrite then -150 — its tabled scale 2.29 lands
    /// after the ×2 un-multiplied; row 2's 2600/2300 rewrite then -150,
    /// scale 2.01 likewise (`Main.cs:63073-63076`, `:63137-63140`).
    #[test]
    fn style_11_rewrites_all_three_rows() {
        let rows = forest_layers([330, 329, 328], [tex(); 3], HACK, None, false);
        assert_eq!(rows[0].parallax, 0.25);
        assert_eq!((rows[0].k, rows[0].top), (1750.0, 1150.0));
        assert_eq!(rows[1].scale, 2.29);
        assert_eq!(rows[1].parallax, 0.25999999046325684);
        assert_eq!((rows[1].k, rows[1].top), (1900.0, 1300.0));
        assert_eq!(rows[2].scale, 2.01);
        assert_eq!(rows[2].parallax, 0.3400000035762787);
        assert_eq!((rows[2].k, rows[2].top), (2600.0, 2000.0));
    }

    /// Style 13 (`[343, 342, 341]`): row 0 table 1650/1550 then -300; row 1
    /// parallax 0.25 + -300; row 2 parallax 0.30 + -50 and the 15-tick
    /// `GetBackgroundRect` frame step (`Main.cs:62930-62932`).
    #[test]
    fn style_13_nudges_and_animates_row_two() {
        let rows = forest_layers([343, 342, 341], [tex(); 3], HACK, None, false);
        assert_eq!(rows[0].parallax, 0.20000000298023224);
        assert_eq!((rows[0].k, rows[0].top), (1650.0, 1100.0));
        assert_eq!(rows[1].parallax, 0.25);
        assert_eq!(rows[1].top, 1300.0);
        assert_eq!(rows[2].parallax, 0.30000001192092896);
        assert_eq!(rows[2].top, 1800.0);
        assert_eq!(rows[2].frame_step, 15);
    }

    /// The forest `SetBackgroundOffsets` rows verbatim (`Main.cs:62218-62229`,
    /// `:62398-62452`): scale/parallax/num/num2, `None` where the C# leaves
    /// the caller's value.
    #[test]
    fn the_forest_offsets_rows_match_the_csharp_switch() {
        assert_eq!(bg_offsets(279), Some((Some(2.5), Some(0.3499999940395355), 1850, 1750)));
        assert_eq!(bg_offsets(282), Some((Some(2.6), Some(0.25), 1800, 1340)));
        assert_eq!(bg_offsets(328), Some((Some(2.01), Some(0.3400000035762787), 0, 0)));
        assert_eq!(bg_offsets(329), Some((Some(2.29), Some(0.25999999046325684), 0, 0)));
        assert_eq!(bg_offsets(330), Some((None, Some(0.25), 1750, 1450)));
        assert_eq!(bg_offsets(333), Some((Some(2.01), Some(0.3700000047683716), 0, 0)));
        assert_eq!(bg_offsets(334), Some((None, Some(0.25999999046325684), 0, 0)));
        assert_eq!(bg_offsets(335), Some((None, Some(0.2199999988079071), 1650, 1470)));
        assert_eq!(bg_offsets(341), Some((None, Some(0.30000001192092896), 0, 0)));
        assert_eq!(bg_offsets(342), Some((None, Some(0.25), 0, 0)));
        assert_eq!(bg_offsets(343), Some((None, Some(0.20000000298023224), 1650, 1550)));
        // The classic rows have no entry — the caller's bases survive.
        assert_eq!(bg_offsets(9), None);
        assert_eq!(bg_offsets(50), None);
        assert_eq!(bg_offsets(173), None);
    }

    /// `GetLayerYOffset`'s forest-hill arms (`Main.cs:61419-61476`).
    #[test]
    fn the_hill_y_offsets_match_the_csharp_switch() {
        assert_eq!(layer_y_offset(7), 0.0);
        assert_eq!(layer_y_offset(8), 0.0);
        assert_eq!(layer_y_offset(90), 0.0);
        assert_eq!(layer_y_offset(93), -50.0);
        assert_eq!(layer_y_offset(168), -50.0);
        assert_eq!(layer_y_offset(170), -50.0);
        assert_eq!(layer_y_offset(171), -100.0);
        assert_eq!(layer_y_offset(172), 130.0);
        assert_eq!(layer_y_offset(176), -760.0);
        assert_eq!(layer_y_offset(177), -200.0);
        assert_eq!(layer_y_offset(179), -100.0);
        assert_eq!(layer_y_offset(180), -350.0);
        assert_eq!(layer_y_offset(183), -350.0);
        assert_eq!(layer_y_offset(277), -260.0);
        assert_eq!(layer_y_offset(278), -120.0);
        assert_eq!(layer_y_offset(280), -170.0);
        assert_eq!(layer_y_offset(281), -300.0);
        assert_eq!(layer_y_offset(331), 0.0);
        assert_eq!(layer_y_offset(336), 0.0);
    }

    /// c2070 (a17-026): `if (gameMenu) bgTopY = 320/400/480 + pushBGTopHack`
    /// (`Main.cs:63005-63008`, `:63097-63101`, `:63167-63171`) discards the
    /// `backgroundTopMagicNumber * k` term — the menu rows must carry `k = 0`
    /// so `draw_front_trees`' `magic * l.k + l.top` drops the magic term.
    #[test]
    fn game_menu_drops_the_magic_k_term_for_the_forest_rows() {
        let magic = 80.0f32;
        let rows = forest_layers([9, 10, 11], [tex(); 3], HACK, None, true);
        assert_eq!((rows[0].k, rows[1].k, rows[2].k), (0.0, 0.0, 0.0));
        assert_eq!(magic * rows[0].k + rows[0].top, 320.0 + HACK);
        assert_eq!(magic * rows[1].k + rows[1].top, 400.0 + HACK);
        assert_eq!(magic * rows[2].k + rows[2].top, 480.0 + HACK);
        assert_eq!((rows[1].x_shift, rows[2].x_shift), (-80.0, -120.0));
        // Style 11's table/rewrite k values (1750/1900/2600) are discarded too;
        // the post-menu id nudges (-150 on every row) still apply.
        let rows11 = forest_layers([330, 329, 328], [tex(); 3], HACK, None, true);
        assert_eq!((rows11[0].k, rows11[1].k, rows11[2].k), (0.0, 0.0, 0.0));
        assert_eq!(magic * rows11[0].k + rows11[0].top, 320.0 + HACK - 150.0);
        assert_eq!(magic * rows11[1].k + rows11[1].top, 400.0 + HACK - 150.0);
        assert_eq!(magic * rows11[2].k + rows11[2].top, 480.0 + HACK - 150.0);
    }

    /// c2074 (a17-071) — the surface-BG `bgStartX` phases use the double
    /// `Math.IEEERemainder` overload (`Main.cs:61492`, `:61072`, `:62713`): at
    /// `screenPosition.X = 1000f`, `bgParallax = 0.12f` and
    /// `bgWidthScaled = 1024`, the f32 product rounds to 120.0 -> -632, while
    /// the C# double product `(double)1000f * 0.12f = 119.99999731779099`
    /// truncates the sum to -631.
    #[test]
    fn surface_bg_start_x_uses_double_ieee_remainder() {
        assert_eq!(tiled_start_x(1000.0, 0.12, 1024.0, 512.0, 0.0), -631.0);
        let phase = (1000.0f32 as f64) * (0.12f32 as f64);
        assert_eq!(cloud_bg_start_f64(phase, 1024.0, 0.0), -1655.0);
        // Banker's rounding of `Math.Round(x / y)` inside IEEERemainder.
        assert_eq!(ieee_remainder_f64(5.0, 2.0), 1.0);
        assert_eq!(ieee_remainder_f64(3.0, 2.0), -1.0);
        assert_eq!(ieee_remainder_f64(7.0, 2.0), -1.0);
        // The old f32 path yields -632 (one px off, the a17-071 flip).
        let old = (-ieee_remainder(1000.0 * 0.12, 1024.0) - 512.0) as i32 as f32;
        assert_eq!(old, -632.0);
    }

    /// c19644-c19647 — `Main.cs:54277-54278`: the cave smoothing thresholds
    /// follow the live `Main.gfxQuality` (1.0 -> 140/40, 0.5 -> 197/120,
    /// 0.0 -> 255/200), not a hardcoded 1.0.
    #[test]
    fn q_thresholds_follow_live_gfx_quality() {
        assert_eq!(rock_slice_thresholds(1.0), (140, 40));
        assert_eq!(rock_slice_thresholds(0.5), (197, 120));
        assert_eq!(rock_slice_thresholds(0.0), (255, 200));
        // The static mirror defaults to the C# `Main.gfxQuality = 1f` seed.
        set_live_gfx_quality(0.5);
        assert_eq!(live_gfx_quality(), 0.5);
        set_live_gfx_quality(1.0);
        assert_eq!(live_gfx_quality(), 1.0);
    }

    /// c19643/c19648 — `Main.cs:54283-54284`/`:54305`: `value = clamp((screenY -
    /// screenHeight/2 + 200 - rockLayer*16)/300, 0, 1)`, post-pass brightness
    /// `1.2 - 0.2*value`: above the rock layer it is the full 1.2, one 300 px
    /// down half-way (1.1), two windows down the floor 1.0.
    #[test]
    fn post_bg_brightness_follows_the_rock_layer_ramp() {
        let rock = 500.0f64; // rockLayer * 16 = 8000 px
        let h = 1080.0f32; // half = 540
        assert_eq!(post_background_brightness(8340.0, h, rock), 1.2);
        assert!((post_background_brightness(8490.0, h, rock) - 1.1).abs() < 1e-6);
        assert_eq!(post_background_brightness(8640.0, h, rock), 1.0);
        assert_eq!(post_background_brightness(20000.0, h, rock), 1.0);
        // The static seat (`Lighting.GlobalBrightness`) round-trips.
        set_post_bg_global_brightness(1.1);
        assert_eq!(post_bg_global_brightness(), 1.1);
        set_post_bg_global_brightness(1.2);
        assert_eq!(post_bg_global_brightness(), 1.2);
    }
}
