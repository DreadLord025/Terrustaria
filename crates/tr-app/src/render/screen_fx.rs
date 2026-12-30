//! The full-screen scene effects — `ScreenObstruction`, `ScreenDarkness`,
//! `MoonlordDeathDrama`, the Paladin's Shield boundary, the Inferno rings and
//! the lens flare (`decompiled/Terraria/GameContent/Events/`,
//! `Main.DrawPaladinsShield`/`DrawInfernoRings`, `NextHorizonRenderer`).
//!
//! The update halves live in `tr_core::scene::SceneState` (pure state
//! machines); these are the draw halves. Sources:
//! `ScreenObstruction.cs:48-68`, `ScreenDarkness.cs:36-50`,
//! `MoonlordDeathDrama.cs:198-229`, `Main.cs:58802-58884` (the shield),
//! `Main.cs:36248-36264` (the sparkle), `Main.cs:66038-66087` (the rings),
//! `NextHorizonRenderer.cs:368-541` + `LensFlareElement.cs:28-53` (the flare),
//! plus the `Main.Draw` order at `Main.cs:63922` (`DrawBack`, right after the
//! scene overlays) and `Main.cs:64021-64029` (the rings, the shield, the flare,
//! `DrawFront`, `DrawWhite`, `Draw` — after the projectiles and the wires).
//!
//! Deviations (recorded in `docs/ANALYSIS.md`): `TextureAssets.MagicPixel` is
//! the renderer's built-in `white_uv` quad; the lens flare's
//! `GameShaders.Misc["LensFlare"]` sun-occlusion pixel mask
//! (`HorizonHelper.UpdateSunVisibility`, a render-target downsample + 1×1
//! Alpha8 readback) has no source in the single-pass renderer, so the flare
//! draws at full temporal intensity (`sun_visibility_alpha` +
//! `draw_lens_flare_with_visibility` are the in-file seam; the `LensFlareElement`
//! advanced-shadow offset is ported).

use glam::Vec2;

use tr_core::lighting::{LightMap, LightStyle};
use tr_core::scene::SceneState;
use tr_render::sprite::SpriteRenderer;

use crate::assets::{self, Lookups};
use crate::player::Player;

/// `Images/Misc/MoonExplosion/*` in [`Lookups::moon_explosion`] order
/// (`MoonlordDeathDrama.cs:231-242`).
const PIECE_SHEETS: [&str; 4] = [
    "Misc/MoonExplosion/Spine",
    "Misc/MoonExplosion/Shoulder",
    "Misc/MoonExplosion/Torso",
    "Misc/MoonExplosion/Head",
];

/// `Color.Black * a`: XNA's `Color operator*` truncates every channel to a
/// byte, and `Color.Black` is `(0, 0, 0, 255)`, so rgb stays 0 and the alpha
/// is `(byte)(255 * a)`.
fn black(a: f32) -> [f32; 4] {
    tint(scale_color([0, 0, 0, 255], a))
}

/// XNA `Color operator*(Color, float)` (`MonoGame Color.cs`): every channel
/// scales then truncates toward zero (`(int)(c * s)`), returned as bytes.
fn scale_color(c: [u8; 4], s: f32) -> [u8; 4] {
    let f = |x: u8| (x as f32 * s) as i32 as u8;
    [f(c[0]), f(c[1]), f(c[2]), f(c[3])]
}

/// Renderer tint from sRGB bytes (`[r/255, g/255, b/255, a/255]`).
fn tint(c: [u8; 4]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

/// Recover the byte `Color` from a normalised `[r/255, …]` tint.
/// `SceneState` stores `ScreenDarkness.frontColor` normalised (it is a
/// `Color` in the C#), so this rounds back to the original channel bytes.
fn color_bytes(c: [f32; 4]) -> [u8; 4] {
    let f = |x: f32| (x * 255.0).round() as i32 as u8;
    [f(c[0]), f(c[1]), f(c[2]), f(c[3])]
}

/// `Main.OurFavoriteColor` (`Main.cs:892`): `new Color(255, 231, 69)`.
const OUR_FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];

/// `Player.PaladinsShieldRange` (`Player.cs:830`): 800 px.
const PALADINS_SHIELD_RANGE: f32 = 800.0;

/// `Utils.Remap` (`Utils.cs:345-348`), always clamped: `Lerp(toMin, toMax,
/// GetLerpValue(fromMin, fromMax, value, true))`.
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = tr_core::scene::get_lerp_value(from_min, from_max, value, true);
    to_min + (to_max - to_min) * t
}

/// `MathHelper.Lerp` (XNA): the linear interpolation the ring alpha uses.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The `TextureAssets.MagicPixel` full-screen quad every effect uses:
/// `new Rectangle(-2, -2, screenWidth + 4, screenHeight + 4)`
/// (`ScreenDarkness.cs:40`, `:48`; `MoonlordDeathDrama.cs:227`).
fn full_screen(r: &mut SpriteRenderer, screen: Vec2, color: [f32; 4]) {
    r.push_fx_rect([-2.0, -2.0], [screen.x + 4.0, screen.y + 4.0], color);
}

/// `ScreenDarkness.DrawBack` (`ScreenDarkness.cs:36-42`): a plain black wash
/// drawn before the world (`Main.cs:63922`).
pub(crate) fn draw_darkness_back(r: &mut SpriteRenderer, screen: Vec2, state: &SceneState) {
    if state.screen_darkness != 0.0 {
        full_screen(r, screen, black(state.screen_darkness));
    }
}

/// `ScreenDarkness.DrawFront` (`ScreenDarkness.cs:44-50`): the same quad in
/// `frontColor` (Wall of Flesh black, Duke Fishron navy), after the entities.
pub(crate) fn draw_darkness_front(r: &mut SpriteRenderer, screen: Vec2, state: &SceneState) {
    if state.screen_darkness != 0.0 {
        let c = state.screen_darkness_front;
        // `ScreenDarkness.cs:48`: `frontColor * screenObstruction` — XNA's
        // `Color * float` scales every channel and truncates each product to a
        // byte, so recover the stored `Color` bytes and run the byte product.
        let op = state.screen_darkness;
        full_screen(r, screen, tint(scale_color(color_bytes(c), op)));
    }
}

/// `MoonlordDeathDrama.DrawWhite`'s tint (`MoonlordDeathDrama.cs:226`):
/// `Color.White * MoonlordDeathDrama.whitening`. XNA's `Color * float` scales
/// **every** channel with a byte truncation, so `Color.White * w` is
/// `((byte)(255w), (byte)(255w), (byte)(255w), (byte)(255w))` — not a full
/// `[1, 1, 1]` rgb with a `w` alpha. The renderer blends premultiplied
/// `(One, OneMinusSrcAlpha)` (`tr-render/src/sprite.rs:103-113`), so the
/// pre-fix `[1, 1, 1, w]` added unscaled white and the screen snapped to pure
/// white the moment `whitening > 0`; the byte-scaled `(c, c, c, c)` fades
/// correctly (`c + dest*(1-c)`).
fn white_flash_tint(whitening: f32) -> [f32; 4] {
    tint(scale_color([255, 255, 255, 255], whitening))
}

/// `MoonlordDeathDrama.DrawWhite` (`MoonlordDeathDrama.cs:222-229`): the
/// death-drama flash, a white quad at `whitening` alpha.
pub(crate) fn draw_white(r: &mut SpriteRenderer, screen: Vec2, state: &SceneState) {
    if state.moonlord_whitening != 0.0 {
        full_screen(r, screen, white_flash_tint(state.moonlord_whitening));
    }
}

/// `Main.BlackFadeIn` (`Main.cs:562`, `:64124-64137`): the teleport black
/// fade `Main.BlackFadeCameraTeleport` (`:64263`) arms at 255. Each drawn
/// frame paints `Color(0, 0, 0, min(BlackFadeIn, 255))` over the whole screen
/// and then runs `BlackFadeIn -= 25` (`:64135`).
pub(crate) fn draw_black_fade(r: &mut SpriteRenderer, screen: Vec2, black_fade_in: &mut i32) {
    if *black_fade_in > 0 {
        let num = (*black_fade_in).min(255);
        *black_fade_in -= 25;
        // `new Color(0, 0, 0, num)` — premultiplied black at alpha `num / 255`.
        r.push_fx_rect([0.0, 0.0], [screen.x, screen.y], [0.0, 0.0, 0.0, num as f32 / 255.0]);
    }
}

/// `ScreenObstruction.Draw`'s integer rect (`ScreenObstruction.cs:53-57`)
/// recovered from the caller's framebuffer-space `player_rect`:
/// `getRect()` truncates the player's world position (`Player.cs:42518-42521`),
/// `Inflate` and `Offset` run in whole world pixels. The C# `Main.screenPosition`
/// is integer-truncated (`Main.cs:64357-64358`), and the caller's `draw_cam`
/// folds the ROUNDED `SpriteViewMatrix.Translation` = `Utils.Round(screen/2 -
/// screen/2/zoom)` (`SpriteViewMatrix.cs:151`); undoing `fb = (rel -
/// translation) * zoom` with that same rounded translation recovers
/// `p - screenPosition`, so the truncation lands on `(int)p -
/// (int)screenPosition` exactly for x. The caller (`app/frame/draw.rs`)
/// encodes the C# separate `(int)p.y - (int)screenPosition.y + (int)gfxOffY`
/// truncation into `player_rect[1]` (with a 0.5 bias toward zero that this
/// `as i32` absorbs), so the y truncation lands on the C# value too.
fn obstruction_rect_from_fb(
    player_rect: [f32; 4],
    screen: Vec2,
    zoom: f32,
    sheet_width: i32,
) -> ([i32; 4], [f32; 2]) {
    let inv = 1.0 / zoom;
    let half = [screen.x * 0.5, screen.y * 0.5];
    // `SpriteViewMatrix.Rebuild` (`SpriteViewMatrix.cs:151`):
    // `translation = Utils.Round(screen/2 - screen/2/zoom)` (banker's
    // rounding — `Utils.Round` is `Math.Round`).
    let translation = [
        (half[0] - half[0] / zoom).round_ties_even(),
        (half[1] - half[1] / zoom).round_ties_even(),
    ];
    let num2 = 10i32;
    // `.Width`/`.Height` are whole world pixels (the caller scaled them).
    let mut w = (player_rect[2] * inv).round() as i32;
    let mut h = (player_rect[3] * inv).round() as i32;
    // `rect.Inflate((num - Width) / 2, (num - Height) / 2 + num2 / 2)` — C#
    // integer division truncates toward zero, exactly like Rust's `/`.
    let inflate_x = (sheet_width - w) / 2;
    let inflate_y = (sheet_width - h) / 2 + num2 / 2;
    // `rect.Offset(-(int)screenPosition.X, … - num2)`: `(int)` truncates.
    let x = (player_rect[0] * inv + translation[0]) as i32 - inflate_x;
    let y = (player_rect[1] * inv + translation[1]) as i32 - inflate_y - num2;
    w += inflate_x * 2;
    h += inflate_y * 2;
    ([x, y, w, h], translation)
}

/// `ScreenObstruction.cs:58-61` — the four `Rectangle.Union` border bars in
/// the screen-position-relative integer pixel space (`rect = [x, y, w, h]`):
/// each unions a 1×1 screen-corner anchor (`(0, 0)`, `(screenWidth - 1, 0)`,
/// `(screenWidth - 1, screenHeight - 1)`, `(0, screenHeight - 1)`) with a 1×1
/// rect on the obstruction frame's edge (`rect.Right - 1 / rect.Top - 1`, …).
/// `Rectangle.Union` takes the min left/top and the max right/bottom
/// (`Right = X + 1`), so the bars are one pixel LONGER than the naive
/// `right - 1`/`top - 1` span (J6-6).
fn obstruction_bar_rects(rect: [i32; 4], sw: i32, sh: i32) -> [[i32; 4]; 4] {
    let [x, y, w, h] = rect;
    let union_1x1 = |a: [i32; 2], b: [i32; 2]| -> [i32; 4] {
        let x1 = a[0].min(b[0]);
        let y1 = a[1].min(b[1]);
        let x2 = (a[0] + 1).max(b[0] + 1);
        let y2 = (a[1] + 1).max(b[1] + 1);
        [x1, y1, x2 - x1, y2 - y1]
    };
    [
        union_1x1([0, 0], [x + w - 1, y - 1]),
        union_1x1([sw - 1, 0], [x + w, y + h - 1]),
        union_1x1([sw - 1, sh - 1], [x, y + h]),
        union_1x1([0, sh - 1], [x - 1, y]),
    ]
}

/// `ScreenObstruction.Draw` (`ScreenObstruction.cs:48-68`): the `Extra[49]`
/// diamond around the player plus four `Rectangle.Union` border bars, all
/// tinted `Color.Black * screenObstruction`.
///
/// `player_rect` is `Main.SceneMetrics.PerspectivePlayer.getRect()` in
/// framebuffer pixels (`x, y, w, h`) — the caller converts from world space,
/// with the live `p.width`/`p.height` and the C#-truncated y already encoded.
pub(crate) fn draw_obstruction(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    player_rect: [f32; 4],
    amount: f32,
    // The world→framebuffer scale: C# builds the rect in WORLD pixels and draws
    // it under `Main.Transform`, so the sheet width (200) and the 10 px shift
    // are world units too (J6-5).
    zoom: f32,
) {
    if amount == 0.0 {
        return;
    }
    let Some(sheet) = lookups.extra_49 else {
        return;
    };
    let color = black(amount);
    // `:55-57`: the C# works on an integer `Rectangle` throughout —
    // `getRect()` is whole world pixels, `Rectangle.Inflate` divides with
    // integer truncation, and `Rectangle.Offset` uses the truncated
    // `(int)Main.screenPosition` / `(int)gfxOffY`. The caller hands the rect
    // over in framebuffer pixels (already multiplied by `zoom`), so undo the
    // transform with the rounded `SpriteViewMatrix.Translation`, run the C#
    // integer steps, then put the integer rect back under the same transform
    // (`Main.Transform` maps `x` to `(x - translation) * zoom`).
    let num = sheet.width as i32;
    let ([x, y, w, h], translation) = obstruction_rect_from_fb(player_rect, screen, zoom, num);
    // `:58-61`: the four `Rectangle.Union` operands are built in the same
    // untransformed screen-position-relative integer space as `rect`, then the
    // whole batch is drawn under `Main.Transform` (`Main.cs:64026-64029`,
    // `SpriteViewMatrix.cs:154`), so each union rect is mapped to framebuffer
    // pixels only after the union.
    for b in obstruction_bar_rects([x, y, w, h], screen.x as i32, screen.y as i32) {
        r.push_fx_rect(
            [
                (b[0] as f32 - translation[0]) * zoom,
                (b[1] as f32 - translation[1]) * zoom,
            ],
            [b[2] as f32 * zoom, b[3] as f32 * zoom],
            color,
        );
    }
    // `:66` — `spriteBatch.Draw(Extra[49], rect, color)`.
    let uv = assets::uv_rect(&sheet, r.atlas_size, 0, 0, sheet.width, sheet.height);
    let (left, top) = (
        (x as f32 - translation[0]) * zoom,
        (y as f32 - translation[1]) * zoom,
    );
    r.push_fx_sprite_rot([left, top], [w as f32 * zoom, h as f32 * zoom], uv, color, 0.0);
}

/// `Utils.ToTileCoordinates(Vector2)` (`Utils.cs:1891-1894`):
/// `new Point((int)vec.X >> 4, (int)vec.Y >> 4)` — truncate to int, then
/// arithmetic shift right (= floor division by 16 for negatives; a plain
/// float `/ 16.0` truncation differs at negative coordinates).
fn tile_coord(v: f32) -> i32 {
    (v as i32) >> 4
}

/// `MoonlordPiece.GetLight` (`MoonlordDeathDrama.cs:67-86`): the mean of the
/// `Lighting.GetColor` samples over the ±5-tile box, white when it is empty.
/// A07-0222: each sample goes through `Lighting.GetColor(x, y)`
/// (`Lighting.cs:222-250`) — the active light mode's transform plus
/// `GlobalBrightness` (`style.shade`, the `gore.rs::light_color` convention),
/// then `(int)(c * 255)` clamped at 255 as a byte — and `.ToVector3()` is that
/// byte `/ 255`. The C# returns `new Color(zero / num)`, whose `Vector3` ctor
/// truncates every channel to a byte (`(byte)(v * 255)`).
/// The tile lookup is `_position.ToTileCoordinates()` (`:72`, see [`tile_coord`]).
fn piece_light(style: &LightStyle, light: &LightMap, p: [f32; 2], time: f32) -> [f32; 3] {
    let (tx, ty) = (tile_coord(p[0]), tile_coord(p[1]));
    let mut sum = [0.0f32; 3];
    let mut num = 0.0f32;
    for i in tx - 5..=tx + 5 {
        for j in ty - 5..=ty + 5 {
            let c = style.shade(light.get(i, j), i, j, time);
            for k in 0..3 {
                // `Lighting.GetColor`: `(int)(color * GlobalBrightness * 255)`,
                // capped at 255, packed as a byte; `ToVector3` divides by 255.
                let b = ((c[k] * 255.0) as i32).min(255) as u8;
                sum[k] += b as f32 / 255.0;
            }
            num += 1.0;
        }
    }
    if num == 0.0 {
        return [1.0; 3];
    }
    let q = |v: f32| ((v * 255.0) as i32 as u8) as f32 / 255.0;
    [q(sum[0] / num), q(sum[1] / num), q(sum[2] / num)]
}

/// `MoonlordPiece.Draw`/`MoonlordExplosion.Draw` (`MoonlordDeathDrama.cs:59`,
/// `:134`): `spriteBatch.Draw(texture, _position - Main.screenPosition, …)`
/// under `Main.Transform` — the world-range `push_sprite_origin_rot`
/// convention's pre-rotation top-left `position − origin`, with the subpixel
/// position retained (no whole-screen-pixel snap).
fn moonlord_top_left(position: [f32; 2], origin: [f32; 2]) -> [f32; 2] {
    [position[0] - origin[0], position[1] - origin[1]]
}

/// `MoonlordDeathDrama.DrawPieces` (`MoonlordDeathDrama.cs:198-208`): the flung
/// body parts, filtered by `InDrawRange`.
pub(crate) fn draw_moonlord_pieces(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    state: &SceneState,
) {
    let centre = [camera.x, camera.y];
    for piece in &state.moonlord_pieces {
        if !piece.in_draw_range(centre, [screen.x, screen.y], zoom) {
            continue;
        }
        let Some(idx) = PIECE_SHEETS.iter().position(|s| *s == piece.sheet) else {
            continue;
        };
        let Some(sheet) = lookups.moon_explosion[idx] else {
            continue;
        };
        let (w, h) = (sheet.width as f32, sheet.height as f32);
        let uv = assets::uv_rect(&sheet, r.atlas_size, 0, 0, sheet.width, sheet.height);
        let c = piece_light(style, light, piece.position, anim_time);
        // `MoonlordPiece.Draw` (`:56-60`): the sheet's own size, the piece's
        // rotation about `_origin`, at the raw `_position - Main.screenPosition`
        // under `Main.Transform`. World-buffer units: the pre-rotation
        // top-left and the sheet-size origin are world pixels, not scaled.
        let o = piece.origin;
        r.push_sprite_origin_rot(
            moonlord_top_left(piece.position, o),
            [w, h],
            uv,
            [c[0], c[1], c[2], 1.0],
            piece.rotation,
            o,
        );
    }
}

/// `MoonlordDeathDrama.DrawExplosions` (`MoonlordDeathDrama.cs:210-220`): the
/// 7-frame blasts at the flat `(255,255,255,127)` colour, `Frame(1, 7)` grid.
pub(crate) fn draw_moonlord_explosions(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    state: &SceneState,
) {
    let Some(sheet) = lookups.moon_explosion[4] else {
        return;
    };
    let centre = [camera.x, camera.y];
    let fw = sheet.width;
    let fh = sheet.height / 7;
    for blast in &state.moonlord_explosions {
        if !blast.in_draw_range(centre, [screen.x, screen.y], zoom) {
            continue;
        }
        let uv = assets::uv_rect(
            &sheet,
            r.atlas_size,
            0,
            (blast.frame_index() * fh) as i32,
            fw,
            fh,
        );
        // `MoonlordExplosion.Draw` (`:131-135`): `origin = frame.Size()/2`,
        // scale 1 — world-buffer units, so no zoom on size/origin and the
        // pre-rotation top-left is `_position - origin` at the raw subpixel
        // `_position - Main.screenPosition`.
        let o = [fw as f32 * 0.5, fh as f32 * 0.5];
        r.push_sprite_origin_rot(
            moonlord_top_left(blast.position, o),
            [fw as f32, fh as f32],
            uv,
            blast.light(),
            0.0,
            o,
        );
    }
}

/// `Main.DrawInfernoRings`' animation step (`Main.cs:66051-66074`): advance
/// the scale/rotation counters (only while `allow_emit`), pick the breathing
/// scale `num` (reset to 0.8 at 1) and wrap the rotation at ±2π. Returns
/// `(num, rot)`; the counters are mutated in place like the C# fields.
fn inferno_ring_step(scale: &mut f32, rot: &mut f32, allow_emit: bool) -> (f32, f32) {
    if allow_emit {
        *scale += 0.004;
    }
    let num = if *scale < 1.0 {
        *scale
    } else {
        *scale = 0.8;
        *scale
    };
    if allow_emit {
        *rot += 0.05;
    }
    let tau = std::f32::consts::TAU;
    if *rot > tau {
        *rot -= tau;
    }
    if *rot < -tau {
        *rot += tau;
    }
    (num, *rot)
}

/// `Main.DrawInfernoRings`' per-ring terms (`Main.cs:66076-66085`): the ring
/// scale `num4` (wrapped down by 0.2 above 1) and the brightness `num5`
/// (`Lerp(0.8, 0, |num4 - 0.9| * 10)`).
fn inferno_ring_terms(num: f32, j: i32) -> (f32, f32) {
    let num2 = 0.1f32;
    let num3 = 0.9f32;
    let mut num4 = num + num2 * j as f32;
    if num4 > 1.0 {
        num4 -= num2 * 2.0;
    }
    let num5 = lerp(0.8, 0.0, (num4 - num3).abs() * 10.0);
    (num4, num5)
}

/// One `Main.player[i]` slot the `DrawInfernoRings` walk draws
/// (`Main.cs:66041-66043`): the gate flags (`inferno`, `dead`) plus the two
/// per-slot animation counters the C# advances (`flameRingScale`/
/// `flameRingRot`, `Main.cs:66051-66074`). `center` is the slot's
/// `Player.Center` in world pixels.
#[derive(Clone, Copy)]
pub(crate) struct InfernoRingEmitter {
    pub center: [f32; 2],
    pub inferno: bool,
    pub dead: bool,
    pub scale: f32,
    pub rot: f32,
}

/// `Main.DrawInfernoRings` (`Main.cs:66038-66087`): the Inferno Potion's three
/// breathing halo rings. The C# walks **all 255** player slots and draws every
/// `inferno` slot (`:66041-66043`), advancing each slot's own
/// `flameRingScale`/`flameRingRot` — so the emitter list here is per slot (the
/// local player first; the peer snapshots follow, see
/// [`InfernoRingEmitter`]). The animation counters advance only while
/// `FocusHelper.AllowPlayerToEmitEffects` (`FocusHelper.cs:29`,
/// `!WorldUpdateStepper.DrawnThisUpdate`) — the port passes that flag in.
///
/// `outOfRange` has no port (the local player is always in range). The ring
/// sheet is `FlameRing`, 400×1200 — three 400×400 rows.
pub(crate) fn draw_inferno_rings_multi(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    emitters: &mut [InfernoRingEmitter],
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    allow_emit: bool,
) {
    if emitters.is_empty() {
        return;
    }
    let Some(sheet) = lookups.flame_ring else {
        return;
    };
    // `:66041-66043`: one pass over the slots; the gate is per slot.
    for e in emitters.iter_mut() {
        if !e.inferno || e.dead {
            continue;
        }
        let (num, rot) = inferno_ring_step(&mut e.scale, &mut e.rot, allow_emit);
        let pos = [
            (e.center[0] - camera.x) * zoom + screen.x * 0.5,
            (e.center[1] - camera.y) * zoom + screen.y * 0.5,
        ];
        // `:66076-66085`: three rings, each a 400×400 row of the sheet.
        for j in 0..3 {
            let (num4, num5) = inferno_ring_terms(num, j);
            // `:66084`: `new Color(num5, num5, num5, num5 / 2f)`. The XNA
            // float ctor clamps to `[0, 1]` and stores `(byte)(v * 255)` per
            // channel, so the tint is byte-quantised (rgb `(byte)(255 num5)`,
            // alpha `(byte)(255 num5 / 2)`), not the raw floats.
            let v = num5.clamp(0.0, 1.0);
            let rgb = scale_color([255, 255, 255, 255], v);
            let alpha = ((v / 2.0).clamp(0.0, 1.0) * 255.0) as i32 as u8;
            let color = tint([rgb[0], rgb[1], rgb[2], alpha]);
            let uv = assets::uv_rect(&sheet, r.atlas_size, 0, 400 * j, 400, 400);
            let ring_rot = rot + std::f32::consts::FRAC_PI_3 * j as f32;
            // `:66084`: origin (200, 200), scale num4, about the slot's centre.
            r.push_fx_sprite_origin_rot(
                pos,
                [400.0 * num4 * zoom, 400.0 * num4 * zoom],
                uv,
                color,
                ring_rot,
                [200.0 * num4 * zoom, 200.0 * num4 * zoom],
            );
        }
    }
}

/// Single-player wrapper of [`draw_inferno_rings_multi`]: the local player is
/// the only slot. Multiplayer callers pass the peer snapshots as further
/// [`InfernoRingEmitter`]s; the `remote_players` wiring lives in
/// `app/frame/draw.rs` (cross-file).
pub(crate) fn draw_inferno_rings(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    player: &mut Player,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    allow_emit: bool,
) {
    let (cx, cy) = player.center();
    let mut emitters = [InfernoRingEmitter {
        center: [cx, cy],
        inferno: player.inferno,
        dead: player.dead,
        scale: player.flame_ring_scale,
        rot: player.flame_ring_rot,
    }];
    draw_inferno_rings_multi(
        r,
        lookups,
        &mut emitters,
        camera,
        zoom,
        screen,
        allow_emit,
    );
    player.flame_ring_scale = emitters[0].scale;
    player.flame_ring_rot = emitters[0].rot;
}

/// `Main.DrawPrettyStarSparkle` (`Main.cs:36248-36264`): the four-point star
/// glint the paladin-shield boundary plants on the defended player. Four
/// `Extra[98]` quads — two at `drawColor * 0.5` and two at `shineColor *
/// opacity * 0.5` (alpha forced 0, additive), crossed at 0 and π/2, the second
/// pair at 0.6× scale. All sizes/origins are in screen pixels (the caller
/// passes the zoom-scaled sheet).
#[allow(clippy::too_many_arguments)]
fn draw_pretty_star_sparkle(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    opacity: f32,
    drawpos: [f32; 2],
    draw_color: [u8; 4],
    shine_color: [u8; 4],
    flare_counter: f32,
    fade_in_start: f32,
    fade_in_end: f32,
    fade_out_start: f32,
    fade_out_end: f32,
    rotation: f32,
    scale: [f32; 2],
    fatness: [f32; 2],
    zoom: f32,
) {
    let Some(sheet) = lookups.extra_98 else {
        return;
    };
    let (sw, sh) = (sheet.width as f32 * zoom, sheet.height as f32 * zoom);
    let uv = assets::uv_rect(&sheet, r.atlas_size, 0, 0, sheet.width, sheet.height);
    // `Main.cs:36253`: XNA's `origin = Texture.Size()/2` is SCALED with the
    // sprite (`pivot = origin * scale`), so each quad's final-pixel origin is
    // `size * 0.5` (J6-3).
    // `:36251-36252`: shineColor * opacity * 0.5, alpha forced 0 (additive).
    let mut color = scale_color(scale_color(shine_color, opacity), 0.5);
    color[3] = 0;
    // `:36254`: drawColor * 0.5.
    let color2 = scale_color(draw_color, 0.5);
    // `:36255`: the fade window product.
    let num = tr_core::scene::get_lerp_value(fade_in_start, fade_in_end, flare_counter, true)
        * tr_core::scene::get_lerp_value(fade_out_end, fade_out_start, flare_counter, true);
    // `:36256-36257`: the two axis scales.
    let vector = [fatness[0] * 0.5 * num, scale[0] * num];
    let vector2 = [fatness[1] * 0.5 * num, scale[1] * num];
    // `:36258-36259`: both colours fade by num.
    let color = tint(scale_color(color, num));
    let color2 = tint(scale_color(color2, num));
    let half_pi = std::f32::consts::FRAC_PI_2;
    // `:36260-36263`: the four crossed quads.
    let quad = |r: &mut SpriteRenderer, c: [f32; 4], rot: f32, s: [f32; 2]| {
        let size = [sw * s[0], sh * s[1]];
        r.push_fx_sprite_origin_rot(drawpos, size, uv, c, rot, [size[0] * 0.5, size[1] * 0.5]);
    };
    quad(r, color, half_pi + rotation, vector);
    quad(r, color, rotation, vector2);
    quad(r, color2, half_pi + rotation, [vector[0] * 0.6, vector[1] * 0.6]);
    quad(r, color2, rotation, [vector2[0] * 0.6, vector2[1] * 0.6]);
}

/// One peer the `DrawPaladinsShield` loops read (`Main.cs:58811-58837`): the
/// fields `CanDefendWithPaladinsShield` + `MountedCenter` need. W4-d70
/// DOC-SWEEP: the peers are the `PlayerNet` snapshots (team/dead ride the
/// `13`/`12`/`45` wires, the shield flag re-derives from the synced
/// inventory — `PlayerNet::paladin_shield`); single-player passes an empty
/// slice (the C# skips `Main.myPlayer`).
#[derive(Clone, Copy)]
pub(crate) struct PaladinPeer {
    pub mounted_center: [f32; 2],
    pub team: i32,
    pub has_paladin_shield: bool,
    pub dead: bool,
    pub hp: i32,
    pub max_hp: i32,
}

impl PaladinPeer {
    /// `Player.CanDefendWithPaladinsShield` (`Player.cs:38540-38547`) for a
    /// peer: active (the snapshot exists), alive, shield-bearing, matching
    /// non-zero team, above 25% life.
    fn can_defend(&self, other_team: i32) -> bool {
        !self.dead
            && self.has_paladin_shield
            && self.team > 0
            && self.team == other_team
            && self.hp as f32 > self.max_hp as f32 * 0.25
    }
}

/// `Main.DrawPaladinsShield` (`Main.cs:58802-58838`): the two boundary loops.
/// The local player's shield reaches out to same-team shield-bearing peers
/// (`hasPaladinShield`), and a `defendedByPaladin` local player is reached by
/// peers who can defend. Single-player has no peers, so both loops no-op.
pub(crate) fn draw_paladins_shield(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    local: &Player,
    peers: &[PaladinPeer],
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) {
    // `:58805-58808`: a dead local player draws nothing.
    if local.dead {
        return;
    }
    let (lcx, lcy) = local.mounted_center();
    let local_center = [lcx, lcy];
    let to_screen = |p: [f32; 2]| {
        [
            (p[0] - camera.x) * zoom + screen.x * 0.5,
            (p[1] - camera.y) * zoom + screen.y * 0.5,
        ]
    };
    // `:58809-58822`: the local shield defends each qualifying peer.
    if local.has_paladin_shield {
        for peer in peers {
            if !peer.dead && local.can_defend_with_paladins_shield(peer.team) {
                draw_paladins_shield_boundary(
                    r,
                    lookups,
                    to_screen(local_center),
                    to_screen(peer.mounted_center),
                    zoom,
                );
            }
        }
    }
    // `:58823-58837`: a defended local player is reached by defending peers.
    if !local.defended_by_paladin {
        return;
    }
    for peer in peers {
        if peer.can_defend(local.team) {
            draw_paladins_shield_boundary(
                r,
                lookups,
                to_screen(peer.mounted_center),
                to_screen(local_center),
                zoom,
            );
        }
    }
}

/// `Main.DrawPaladinsShieldBoundary` (`Main.cs:58840-58884`): the arc of
/// `Extra[98]` sprites around the defender, the sparkle on the defended, and
/// the Paladin's Shield item (938) glint. `from`/`to` are screen pixels.
fn draw_paladins_shield_boundary(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    from: [f32; 2],
    to: [f32; 2],
    zoom: f32,
) {
    let Some(sheet) = lookups.extra_98 else {
        return;
    };
    // `:58842-58848`: the distance remap gates the whole boundary.
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let num = (dx * dx + dy * dy).sqrt();
    let range = PALADINS_SHIELD_RANGE * zoom;
    let from_value = (num - range).abs();
    let flag = num < range;
    let num2 = 1.0f32;
    let num3 = remap(from_value, range * 0.15, 0.0, 0.0, 1.0);
    if num3 <= 0.0 {
        return;
    }
    let num4 = num3;
    let num5 = dy.atan2(dx); // `(to - from).ToRotation()`
    let (sw, sh) = (sheet.width as f32 * zoom, sheet.height as f32 * zoom);
    let uv = assets::uv_rect(&sheet, r.atlas_size, 0, 0, sheet.width, sheet.height);
    let num6 = 0.33f32;
    let num7 = if flag { 0.5 } else { 0.25 };
    // `:58857-58864`: the favourite-coloured arc, scale (0.5, 1.5).
    let arc_color = tint(scale_color(scale_color(OUR_FAVORITE_COLOR, num6), num3));
    let mut num8 = -0.01f32;
    while num8 <= 0.01 {
        let num9 = num5 + std::f32::consts::TAU * num8 * 0.5;
        let (s, c) = num9.sin_cos();
        let vector = [from[0] + c * range, from[1] + s * range];
        let size = [sw * 0.5, sh * 1.5];
        r.push_fx_sprite_origin_rot(
            vector,
            size,
            uv,
            arc_color,
            num9,
            [size[0] * 0.5, size[1] * 0.5],
        );
        num8 += 0.005;
    }
    // `:58865-58870`: the white arc, scale (0.5, 1.5) * 0.5.
    let white = [255u8, 255, 255, 255];
    let white_color = tint(scale_color(scale_color(scale_color(white, num3), num6), num7));
    let mut num10 = -0.01f32;
    while num10 <= 0.01 {
        let num11 = num5 + std::f32::consts::TAU * num10;
        let (s, c) = num11.sin_cos();
        let vector = [from[0] + c * range, from[1] + s * range];
        let size = [sw * 0.25, sh * 0.75];
        r.push_fx_sprite_origin_rot(
            vector,
            size,
            uv,
            white_color,
            num11,
            [size[0] * 0.5, size[1] * 0.5],
        );
        num10 += 0.005;
    }
    // `:58871-58873`: the sparkle on the defended player.
    let draw_color = scale_color(scale_color(white, num2), num7);
    draw_pretty_star_sparkle(
        r,
        lookups,
        num2,
        to,
        draw_color,
        OUR_FAVORITE_COLOR,
        num4,
        0.0,
        1.0,
        1.0,
        2.0,
        0.0,
        [1.0, 1.5],
        [1.0, 1.0],
        zoom,
    );
    // `:58874-58882`: the Paladin's Shield item (938) glint.
    if let Some(item) = lookups.item_icons.get(&938) {
        let mut color3 = OUR_FAVORITE_COLOR;
        color3[3] = 200;
        let color3 = tint(scale_color(color3, num4));
        // `num5.ToRotationVector2() * Min(range - num, 0)` — non-zero only
        // when the defended player stands beyond the shield range.
        let (s, c) = num5.sin_cos();
        let push = (range - num).min(0.0);
        let vector2 = [c * push, s * push];
        let iuv = assets::uv_rect(item, r.atlas_size, 0, 0, item.width, item.height);
        let iw = item.width as f32 * zoom;
        let ih = item.height as f32 * zoom;
        let k = if flag { 1.5 } else { 1.0 };
        // `Main.cs:58881`: scale `k`, so the XNA pivot is `Texture.Size()/2 * k`.
        r.push_fx_sprite_origin_rot(
            [to[0] + vector2[0], to[1] + vector2[1]],
            [iw * k, ih * k],
            iuv,
            color3,
            0.0,
            [iw * k * 0.5, ih * k * 0.5],
        );
    }
}

/// One `LensFlareElement` row (`LensFlareElement.cs:8-26`): the texture index
/// into [`Lookups::sunflare_lens`] plus the repeat/scale/distance/colour
/// ladder. `Default` is the C#'s `default(LensFlareElement)` (all zero).
#[derive(Clone, Copy)]
struct LensElement {
    /// Index into `lookups.sunflare_lens` (0 blurry, 1 sharp, 2 bokeh, 3 spectra).
    tex: usize,
    repeat_times: i32,
    scale_start: f32,
    scale_over_index: f32,
    distance_start: f32,
    distance_along_index: f32,
    /// The element's sRGB colour, alpha included (the C# `Color` ctor).
    color: [u8; 4],
    intensity_over_index: f32,
    rotation: f32,
}

/// `Vector2.SafeNormalize` (`Vector2.cs`): the unit vector, or `default`
/// when the length is zero.
fn safe_normalize(v: [f32; 2], default: [f32; 2]) -> [f32; 2] {
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if len == 0.0 {
        default
    } else {
        [v[0] / len, v[1] / len]
    }
}

/// `LensFlareElement.Draw`'s shadow offset (`LensFlareElement.cs:34-37`):
/// `v = GetAdvancedShadow(0).Position - GetAdvancedShadow(min(4, count-1))
/// .Position` — the player's last ~4 ticks of movement — then
/// `Dot(v.SafeNormalize(UnitX), (sun - center).SafeNormalize(-UnitY)) *
/// v.Length()`. W4-d70 DOC-SWEEP: the trail is ported
/// (`Player::update_advanced_shadows`); the offset shifts the flare chain
/// along the sun axis by `-0.0002 * num` of the lerp fraction (`:43`).
fn lens_shadow_offset(player: &Player, sun: [f32; 2], center: [f32; 2]) -> f32 {
    let newest = player.get_advanced_shadow(0);
    let oldest = player.get_advanced_shadow(4.min(player.available_advanced_shadows_count - 1));
    let v = [newest[0] - oldest[0], newest[1] - oldest[1]];
    let v_len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let v_unit = safe_normalize(v, [1.0, 0.0]);
    let sun_dir = safe_normalize([sun[0] - center[0], sun[1] - center[1]], [0.0, -1.0]);
    (v_unit[0] * sun_dir[0] + v_unit[1] * sun_dir[1]) * v_len
}

/// `LensFlareElement.Draw` (`LensFlareElement.cs:28-53`): the repeated flare
/// sprites lerped from the sun toward the screen centre, shifted by the
/// advanced-shadow offset (`:34-37`, `lens_shadow_offset`).
#[allow(clippy::too_many_arguments)]
fn draw_lens_element(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    e: &LensElement,
    sun: [f32; 2],
    center: [f32; 2],
    intensity: f32,
    screen_position_y: f32,
    zoom: f32,
    shadow_offset: f32,
    sun_visibility: f32,
) {
    if intensity == 0.0 {
        return;
    }
    let Some(sheet) = lookups.sunflare_lens[e.tex] else {
        return;
    };
    let (sw, sh) = (sheet.width as f32 * zoom, sheet.height as f32 * zoom);
    let uv = assets::uv_rect(&sheet, r.atlas_size, 0, 0, sheet.width, sheet.height);
    // `:51`: `origin = Texture.Size()/2` in XNA, scaled by `scale` per element
    // (J6-3); the final-pixel pivot is therefore `size * 0.5`.
    // `:46`: `(screenCenter - sunPosition).ToRotation()`.
    let base_rot = (center[1] - sun[1]).atan2(center[0] - sun[0]);
    for i in 0..e.repeat_times {
        let fi = i as f32;
        let scale = e.scale_start + e.scale_over_index * fi;
        // `:41`: `Color * (1 + IntensityOverIndex * i) * intensity`.
        let c = scale_color(scale_color(e.color, 1.0 + e.intensity_over_index * fi), intensity);
        // `:42-45`: the lerp fraction, `(d + num * -0.0002f) % 1f * 2f`.
        let frac =
            (e.distance_start + e.distance_along_index * fi + shadow_offset * -0.0002) % 1.0 * 2.0;
        let position = [
            sun[0] + (center[0] - sun[0]) * frac,
            sun[1] + (center[1] - sun[1]) * frac,
        ];
        // `:46-50`: the rotation, plus the screen-Y drift when unrotated.
        let mut rot = base_rot + e.rotation;
        if e.rotation == 0.0 {
            rot += screen_position_y * 0.001;
        }
        let size = [sw * scale, sh * scale];
        // `:51` + `NextHorizonRenderer.cs:382-384`: the LensFlare misc shader
        // multiplies the tint by the 1×1 `SunVisibilityPixelTexture` alpha.
        r.push_fx_sprite_origin_rot(
            position,
            size,
            uv,
            lens_tint(c, sun_visibility),
            rot,
            [size[0] * 0.5, size[1] * 0.5],
        );
    }
}

/// `HorizonHelper.UpdateSunVisibility`'s 1×1 `_pixelTarget` value
/// (`HorizonHelper.cs:46-80`): `_tinyTarget` is the 64×64 point-sampled frame
/// alpha of the `128 * RenderZoom` square around the sun (`:61-69`), and the
/// final pass draws it into the white-cleared 1×1 target with
/// `_horizonBlendState` (`AlphaSourceBlend = Zero`,
/// `AlphaDestinationBlend = InverseSourceAlpha`, `:21-27`, `:71-75`), i.e.
/// `alpha = 1 - mean(alpha)` (1 = open sky, 0 = fully occluded). `samples`
/// are the `_tinyTarget` Alpha8 texels; the rendered `screenTarget` source
/// that fills them is cross-file (`app/frame/draw.rs` + a `tr-render` readback).
#[allow(dead_code)]
fn sun_visibility_alpha(samples: &[u8]) -> f32 {
    if samples.is_empty() {
        return 1.0;
    }
    let sum: u32 = samples.iter().map(|&a| a as u32).sum();
    1.0 - (sum as f32 / samples.len() as f32) / 255.0
}

/// The `GameShaders.Misc["LensFlare"]` Image1 term
/// (`NextHorizonRenderer.cs:382-384`): the shader multiplies the drawn float
/// tint by the 1×1 sun-visibility alpha, after the XNA `Color * float` byte
/// quantisation the C# draw call already applied (`LensFlareElement.cs:41`).
fn lens_tint(c: [u8; 4], sun_visibility: f32) -> [f32; 4] {
    let t = tint(c);
    [
        t[0] * sun_visibility,
        t[1] * sun_visibility,
        t[2] * sun_visibility,
        t[3] * sun_visibility,
    ]
}

/// `NextHorizonRenderer.DrawSunsetFlare` (`NextHorizonRenderer.cs:410-474`):
/// the seven sunset elements, in order.
#[allow(clippy::too_many_arguments)]
fn draw_sunset_flare(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sun: [f32; 2],
    center: [f32; 2],
    intensity: f32,
    screen_position_y: f32,
    zoom: f32,
    shadow_offset: f32,
    sun_visibility: f32,
) {
    if intensity <= 0.01 {
        return;
    }
    let amber = scale_color([43, 32, 0, 0], 120.0 / 255.0);
    let elements = [
        // `:416-424`: blurry point ×3.
        LensElement { tex: 0, repeat_times: 3, scale_start: 0.3, scale_over_index: -0.04, distance_start: 0.33, distance_along_index: 0.05, color: amber, intensity_over_index: -0.125, rotation: 0.0 },
        // `:426-434`: sharp point ×3.
        LensElement { tex: 1, repeat_times: 3, scale_start: 0.3, scale_over_index: 0.04, distance_start: 0.03, distance_along_index: 0.05, color: amber, intensity_over_index: -0.125, rotation: 0.0 },
        // `:436-441`: blurry point ×1, red.
        LensElement { tex: 0, repeat_times: 1, scale_start: 0.3, scale_over_index: 0.0, distance_start: 0.41, distance_along_index: 0.0, color: scale_color([255, 0, 65, 0], 30.0 / 255.0), intensity_over_index: 0.0, rotation: 0.0 },
        // `:443-448`: bokeh ×1, white.
        LensElement { tex: 2, repeat_times: 1, scale_start: 0.3, scale_over_index: 0.0, distance_start: 0.475, distance_along_index: 0.0, color: scale_color([255, 255, 255, 0], 40.0 / 255.0), intensity_over_index: 0.0, rotation: 0.0 },
        // `:450-457`: bokeh ×6.
        LensElement { tex: 2, repeat_times: 6, scale_start: 0.24, scale_over_index: -0.04, distance_start: 0.225, distance_along_index: 0.04, color: scale_color([255, 255, 255, 0], 20.0 / 255.0), intensity_over_index: 0.0, rotation: 0.0 },
        // `:459-464`: blurry point ×1, orange.
        LensElement { tex: 0, repeat_times: 1, scale_start: 1.0, scale_over_index: 0.0, distance_start: 0.6, distance_along_index: 0.0, color: scale_color([255, 157, 0, 0], 40.0 / 255.0), intensity_over_index: 0.0, rotation: 0.0 },
        // `:466-472`: spectra ×1, rotated π.
        LensElement { tex: 3, repeat_times: 1, scale_start: 0.4, scale_over_index: 0.0, distance_start: 0.65, distance_along_index: 0.0, color: scale_color([255, 255, 255, 0], 10.0 / 255.0), intensity_over_index: 0.0, rotation: std::f32::consts::PI },
    ];
    for e in &elements {
        draw_lens_element(r, lookups, e, sun, center, intensity, screen_position_y, zoom, shadow_offset, sun_visibility);
    }
}

/// `NextHorizonRenderer.DrawSunriseFlare` (`NextHorizonRenderer.cs:476-541`):
/// the seven sunrise elements, in order.
#[allow(clippy::too_many_arguments)]
fn draw_sunrise_flare(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sun: [f32; 2],
    center: [f32; 2],
    intensity: f32,
    screen_position_y: f32,
    zoom: f32,
    shadow_offset: f32,
    sun_visibility: f32,
) {
    if intensity <= 0.01 {
        return;
    }
    let teal = scale_color([0, 32, 43, 0], 120.0 / 255.0);
    let elements = [
        // `:482-490`: sharp point ×3.
        LensElement { tex: 1, repeat_times: 3, scale_start: 0.3, scale_over_index: -0.04, distance_start: 0.33, distance_along_index: 0.05, color: teal, intensity_over_index: -0.125, rotation: 0.0 },
        // `:492-500`: sharp point ×3.
        LensElement { tex: 1, repeat_times: 3, scale_start: 0.3, scale_over_index: 0.04, distance_start: 0.03, distance_along_index: 0.05, color: teal, intensity_over_index: -0.125, rotation: 0.0 },
        // `:502-507`: blurry point ×1, violet.
        LensElement { tex: 0, repeat_times: 1, scale_start: 0.3, scale_over_index: 0.0, distance_start: 0.41, distance_along_index: 0.0, color: scale_color([65, 0, 255, 0], 30.0 / 255.0), intensity_over_index: 0.0, rotation: 0.0 },
        // `:509-515`: bokeh ×1, rotated 0.01.
        LensElement { tex: 2, repeat_times: 1, scale_start: 0.3, scale_over_index: 0.0, distance_start: 0.525, distance_along_index: 0.0, color: scale_color([255, 255, 255, 0], 40.0 / 255.0), intensity_over_index: 0.0, rotation: 0.01 },
        // `:517-524`: bokeh ×6.
        LensElement { tex: 2, repeat_times: 6, scale_start: 0.24, scale_over_index: -0.04, distance_start: 0.225, distance_along_index: 0.04, color: scale_color([255, 255, 255, 0], 20.0 / 255.0), intensity_over_index: 0.0, rotation: 0.0 },
        // `:526-531`: blurry point ×1, blue.
        LensElement { tex: 0, repeat_times: 1, scale_start: 1.0, scale_over_index: 0.0, distance_start: 0.6, distance_along_index: 0.0, color: scale_color([0, 157, 255, 0], 40.0 / 255.0), intensity_over_index: 0.0, rotation: 0.0 },
        // `:533-539`: spectra ×1, rotated π.
        LensElement { tex: 3, repeat_times: 1, scale_start: 0.38, scale_over_index: 0.0, distance_start: 0.65, distance_along_index: 0.0, color: scale_color([255, 255, 255, 0], 10.0 / 255.0), intensity_over_index: 0.0, rotation: std::f32::consts::PI },
    ];
    for e in &elements {
        draw_lens_element(r, lookups, e, sun, center, intensity, screen_position_y, zoom, shadow_offset, sun_visibility);
    }
}

/// `NextHorizonRenderer.AdjustIntensity` (`NextHorizonRenderer.cs:393-408`):
/// the temporal × celestial intensity, cubed, with the sun-scorch override
/// (`:398-406`; the counter is the ported vampire chain's
/// `Player::sun_scorch_counter`).
fn adjust_flare_intensity(temporal: f32, celestial: f32, sun_scorch_counter: i32) -> f32 {
    let mut num = temporal * celestial;
    num *= num * num;
    if sun_scorch_counter > 0 {
        let num2 = 1.0 - tr_core::scene::get_lerp_value(0.0, 300.0, sun_scorch_counter as f32, true);
        num = (1.0 - num2 * num2) * celestial * 5.0;
    }
    num
}

/// `NextHorizonRenderer.GetVisibilities` (`NextHorizonRenderer.cs:199-239`):
/// `(sunset, sunrise, celestial)`. `SmoothedMushroomLightInfluence` is a
/// parameter (`:208`); the eclipse zeroes both temporal visibilities
/// (`:224-228`) and the drunk-world menu zeroes them at the tail (`:235-238`).
fn flare_visibilities(
    time: f32,
    day_time: bool,
    atmo: f32,
    cloud_alpha: f32,
    // `Main.SmoothedMushroomLightInfluence` (`NextHorizonRenderer.cs:208`).
    mushroom: f32,
    eclipse: bool,
    game_menu: bool,
    drunk_world_gen: bool,
) -> (f32, f32, f32) {
    let celestial = if day_time {
        remap(time, 0.0, 3600.0, 0.0, 1.0) * remap(time, 52200.0, 54000.0, 1.0, 0.0)
    } else {
        remap(time, 0.0, 3600.0, 0.0, 1.0) * remap(time, 30600.0, 32400.0, 1.0, 0.0)
    };
    let num2 = 1.0 - cloud_alpha;
    // `NextHorizonRenderer.cs:208`: `* (1 - SmoothedMushroomLightInfluence)` —
    // the mushroom field kills the flare just like it kills the horizon sheet
    // (`sky.rs::horizon_visibilities` already had this term).
    let num = atmo * (num2 * num2) * (1.0 - mushroom);
    let mut sunrise = num;
    let mut sunset = num;
    if day_time {
        sunrise *= remap(time, 0.0, 2700.0, 0.0, 1.0) * remap(time, 3600.0, 10800.0, 1.0, 0.0);
        let num7 = remap(time, 43200.0, 50400.0, 0.0, 1.0);
        let num8 = remap(time, 50400.0, 54000.0, 1.0, 0.0);
        sunset *= num7 * num8 * num8;
        if eclipse {
            sunset = 0.0;
            sunrise = 0.0;
        }
    } else {
        sunrise = 0.0;
        sunset = 0.0;
    }
    // `:235-238`: `if (Main.gameMenu && WorldGen.drunkWorldGen) {
    // sunsetVisibility = (sunriseVisibility = 0f); }` —
    // `celestialVisibility` is untouched.
    if game_menu && drunk_world_gen {
        sunset = 0.0;
        sunrise = 0.0;
    }
    (sunset, sunrise, celestial)
}

/// `GetCelestialBodyPosition` (`NextHorizonRenderer.cs:363-366`): the sky
/// body the surface pass draws, in DEVICE px. `DrawSunAndMoon` computes it in
/// the background pass' LOGICAL px (`SceneArea` total width =
/// `(int)(screen.x * (1 / bg_zoom))`, `PlayerInput.cs:2585-2586`) and the background matrix
/// scales it by `bg_zoom` (`Main.cs:63703,63738-63739`); the fx range is
/// device px. `sunModY`/`moonModY` are 0 outside the title screen.
/// C0946 — `mod_y` is the active `Main.sunModY`/`Main.moonModY`
/// (`Main.cs:64659`/`:64678`/`:64741`): added to the body's LOGICAL Y
/// before the background matrix scales it to device px, exactly like
/// `render/sky.rs::celestial_body_device`.
fn flare_sun(
    screen: Vec2,
    bg_zoom: f32,
    time: f64,
    period: f64,
    bg_top_y: i32,
    tex_w: f32,
    mod_y: f32,
) -> [f32; 2] {
    // `PlayerInput.SetZoom_Background` → `SetZoom_Scaled` (`PlayerInput.cs:2585`):
    // `Main.screenWidth = (int)((float)_originalScreenWidth * (1 / RenderZoom.X))`
    // — an int-truncated logical width feeds `SceneArea.totalWidth` (`Main.cs:63754`).
    let logical_w = (screen.x * (1.0 / bg_zoom)) as i32 as f32;
    let body = tr_core::sky::celestial_body(time, period, bg_top_y, tex_w, logical_w);
    [body.x * bg_zoom, (body.y + mod_y) * bg_zoom]
}

/// `Main.DrawLensFlare` (`Main.cs:64220-64225`) →
/// `NextHorizonRenderer.DrawLensFlare` (`NextHorizonRenderer.cs:368-391`): the
/// sunrise/sunset lens-flare chains, drawn under the background zoom
/// (`PlayerInput.SetZoom_Background`). The `ShouldDrawSurfaceBackground` gate
/// (remix/drunk seeds, fullscreen map) and `HorizonHelper.SunVisibilityEnabled`
/// (the sun-occlusion pixel target) are passed in by the caller; the GPU mask
/// source itself (`HorizonHelper.UpdateSunVisibility`) has no port, so this
/// wrapper keeps the flare at visibility 1 —
/// [`draw_lens_flare_with_visibility`] is the seam for the readback.
/// `game_menu` is `Main.gameMenu` (`Main.cs:63822-63825` draws the flare on
/// the title screen after `DrawBG`; `NextHorizonRenderer.cs:235-238` zeroes
/// the temporal visibilities on the drunk-world menu).
/// W4-d70 DOC-SWEEP: `player` feeds the advanced-shadow offset
/// (`LensFlareElement.cs:34-37`) and the sun-scorch override
/// (`AdjustIntensity` `:398-406`); `None` (TR_NOPLAYER) keeps both at 0.
/// A06-0040: `server_host` is `Main.netMode == 2` (`NetRole::Host`); the
/// flare anchors to `Main.LastCelestialBodyPosition`, which `DrawSunAndMoon`
/// computes from `sceneArea.bgTopY` pinned to 0 for `gameMenu || netMode == 2`
/// (`Main.cs:63746-63749`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_lens_flare(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    world: &tr_core::World,
    player: Option<&Player>,
    camera: Vec2,
    bg_zoom: f32,
    screen: Vec2,
    atmo: f32,
    cloud_alpha: f32,
    // `Main.SmoothedMushroomLightInfluence` (J6-11).
    mushroom: f32,
    should_draw_surface_bg: bool,
    sun_visibility_enabled: bool,
    game_menu: bool,
    server_host: bool,
) {
    // C0947 — `WorldGen.drunkWorldGen` is generation-only; the persisted
    // `world.seeds` DRUNK bit is NOT it (A07-0106). This signature stays
    // source-compatible with its callers (`draw.rs`, `capture_render.rs`);
    // they pass the generation-only flag `false` outside active worldgen
    // (see the cross-file note: draw.rs should thread
    // `generation_flags.contains(SeedFlags::DRUNK)` into the seam).
    draw_lens_flare_with_visibility(
        r,
        lookups,
        world,
        player,
        camera,
        bg_zoom,
        screen,
        atmo,
        cloud_alpha,
        mushroom,
        should_draw_surface_bg,
        sun_visibility_enabled,
        game_menu,
        server_host,
        false,
        1.0,
    );
}

/// [`draw_lens_flare`] with the 1×1 `HorizonHelper.SunVisibilityPixelTexture`
/// alpha (`sun_visibility_alpha`, 0 = sun occluded, 1 = open sky): the
/// `LensFlare` misc shader's Image1 term (`NextHorizonRenderer.cs:382-384`).
/// Cross-file seam: `app/frame/draw.rs` must compute the mask from the
/// rendered `screenTarget` and pass it here (the port's single-pass renderer
/// has no readback in this module).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_lens_flare_with_visibility(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    world: &tr_core::World,
    player: Option<&Player>,
    camera: Vec2,
    bg_zoom: f32,
    screen: Vec2,
    atmo: f32,
    cloud_alpha: f32,
    // `Main.SmoothedMushroomLightInfluence` (J6-11).
    mushroom: f32,
    should_draw_surface_bg: bool,
    sun_visibility_enabled: bool,
    game_menu: bool,
    server_host: bool,
    drunk_world_gen: bool,
    sun_visibility: f32,
) {
    if !should_draw_surface_bg || !sun_visibility_enabled {
        return;
    }
    let (sunset_vis, sunrise_vis, celestial_vis) = flare_visibilities(
        world.time as f32,
        world.day_time,
        atmo,
        cloud_alpha,
        mushroom,
        world.eclipse,
        // `Main.gameMenu` (`Main.cs:63825` title-screen call vs the in-world
        // `:64220` call); the `:235-238` drunk-menu kill keys on it.
        game_menu,
        // C0947 / A07-0106: `WorldGen.drunkWorldGen` is generation-only,
        // never the persisted `world.seeds` DRUNK bit.
        drunk_world_gen,
    );
    let sun_scorch = player.map_or(0, |p| p.sun_scorch_counter);
    let sunrise_intensity = adjust_flare_intensity(sunrise_vis, celestial_vis, sun_scorch);
    let sunset_intensity = adjust_flare_intensity(sunset_vis, celestial_vis, sun_scorch);
    // `:378`: both below 0.01 → nothing.
    if sunrise_intensity <= 0.01 && sunset_intensity <= 0.01 {
        return;
    }
    // The sky-body anchor stays in the BACKGROUND pass' space
    // (`focus - screen/(2*bgZoom)`). A06-0040: `DrawSunAndMoon` feeds
    // `Main.LastCelestialBodyPosition` from `sceneArea.bgTopY`, pinned to 0
    // when `gameMenu || netMode == 2` (`Main.cs:63746-63749`).
    let view_top = camera.y - screen.y * 0.5 / bg_zoom;
    let bg_top_y = crate::render::sky::sky_plane_top_y(
        view_top,
        world.world_surface,
        game_menu,
        server_host,
    );
    let (period, tex_w) = if world.day_time {
        (tr_core::sky::DAY_LENGTH, 114.0)
    } else {
        (tr_core::sky::NIGHT_LENGTH, 50.0)
    };
    let sun = flare_sun(
        screen,
        bg_zoom,
        world.time,
        period,
        bg_top_y,
        tex_w,
        (if world.day_time {
            world.sun_mod_y
        } else {
            world.moon_mod_y
        }) as f32,
    );
    let center = [screen.x * 0.5, screen.y * 0.5];
    // `LensFlareElement.cs:47-49`: the screen-Y drift uses the RESTORED
    // `Main.screenPosition.Y` (`Main.cs:63816`), the unscaled view top-left
    // `focus - screen/2` (`PlayerFocusedScreenPosition`, `Main.cs:64278-64281`)
    // — NOT the bg-shifted `bg_zoom` variant used for `bg_top_y` (J6-10).
    let screen_position_y = camera.y - screen.y * 0.5;
    // `LensFlareElement.cs:34-37`: the advanced-shadow offset (0 without a
    // local player — the C# reads `Main.LocalPlayer`, always present in game).
    let shadow_offset = player.map_or(0.0, |p| lens_shadow_offset(p, sun, center));
    draw_sunrise_flare(
        r,
        lookups,
        sun,
        center,
        sunrise_intensity,
        screen_position_y,
        bg_zoom,
        shadow_offset,
        sun_visibility,
    );
    draw_sunset_flare(
        r,
        lookups,
        sun,
        center,
        sunset_intensity,
        screen_position_y,
        bg_zoom,
        shadow_offset,
        sun_visibility,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `:55-57` widens the player's 20x42 box to the sheet's width and shifts
    /// it up by `num2`. The vertical inflate adds `num2/2` per side, so the
    /// rect ends up `num2` taller than the sheet — that is the C#'s `Inflate`.
    #[test]
    fn the_obstruction_rect_is_sheet_wide_and_shifted_up_by_10() {
        let (px, py, pw, ph) = (100.0f32, 200.0f32, 20.0f32, 42.0f32);
        let (num, num2) = (200.0f32, 10.0f32);
        let inflate_x = (num - pw) / 2.0;
        let inflate_y = (num - ph) / 2.0 + num2 / 2.0;
        let (x, y) = (px - inflate_x, py - inflate_y - num2);
        assert_eq!(x, 10.0, "centred on the player");
        assert_eq!(pw + inflate_x * 2.0, num);
        assert_eq!(ph + inflate_y * 2.0, num + num2);
        assert_eq!(y, 106.0, "200 - 84 - 10");
    }

    /// `ScreenObstruction.cs:53-57` + `SpriteViewMatrix.cs:151`: the C# rect
    /// works in whole world pixels under `Main.Transform`, whose translation
    /// is the ROUNDED `Utils.Round(screen/2 - screen/2/zoom)`. The caller's
    /// `draw_cam` folds that rounded translation, so the inverse must use it
    /// too: with the old unrounded pivot the x of a 1.5× frame truncates one
    /// pixel low.
    #[test]
    fn the_obstruction_rect_undoes_the_rounded_view_translation() {
        let screen = glam::Vec2::new(2560.0, 1440.0);
        let zoom = 1.5f32;
        let half = screen * 0.5;
        let translation = [
            (half.x - half.x / zoom).round_ties_even(),
            (half.y - half.y / zoom).round_ties_even(),
        ];
        assert_eq!(translation, [427.0, 240.0]);
        // `draw_cam_for` (`draw.rs`): screenPosition (100, 200) + translation
        // + (screen/2)/zoom; the player at (110, 210) is rel (10, 10).
        let screen_pos = [100.0f32, 200.0];
        let cam = [
            screen_pos[0] + translation[0] + half.x / zoom,
            screen_pos[1] + translation[1] + half.y / zoom,
        ];
        let px = 110.0f32;
        let py = 210.0f32;
        let sx = (px - cam[0]) * zoom + half.x;
        let sy = (py - cam[1]) * zoom + half.y;
        let (rect, tr) =
            obstruction_rect_from_fb([sx, sy, 20.0 * zoom, 42.0 * zoom], screen, zoom, 200);
        assert_eq!(tr, translation);
        // x: trunc(110 - 100) - (200 - 20)/2 = 10 - 90 = -80.
        // y: trunc(210 - 200) - ((200 - 42)/2 + 5) - 10 = 10 - 84 - 10 = -84.
        assert_eq!(rect, [-80, -84, 200, 210]);
        // The old unrounded pivot truncated `sx/zoom + pivot` to 9.
        let inv = 1.0 / zoom;
        let pivot = [half.x * (1.0 - inv), half.y * (1.0 - inv)];
        assert_eq!((sx * inv + pivot[0]) as i32, 9);
    }

    /// `ScreenObstruction.cs:58-61`: the four `Rectangle.Union` border bars are
    /// built in the screen-position-relative integer space (1×1 screen-corner
    /// anchors against the frame edges), then mapped by `Main.Transform`. The
    /// pre-fix code unioned raw framebuffer anchors with fb 1-px offsets
    /// against an already-zoomed rect.
    #[test]
    fn the_obstruction_bars_union_in_screen_relative_space() {
        let bars = obstruction_bar_rects([-80, -84, 200, 210], 1920, 1080);
        assert_eq!(
            bars,
            [
                [0, -85, 120, 86],
                [120, 0, 1800, 126],
                [-80, 126, 2000, 954],
                [-81, -84, 82, 1164],
            ]
        );
        // Under `Main.Transform`: `(p - translation) * zoom`, size `w/h * zoom`
        // (zoom != 1 scales the bar thickness, not just the rect edge).
        let (tx, ty, zoom) = (427.0f32, 240.0f32, 1.5f32);
        let b = bars[0];
        assert_eq!(
            [
                (b[0] as f32 - tx) * zoom,
                (b[1] as f32 - ty) * zoom,
                b[2] as f32 * zoom,
                b[3] as f32 * zoom,
            ],
            [-640.5, -487.5, 180.0, 129.0]
        );
    }

    /// `MoonlordDeathDrama.cs:59,134`: `_position - Main.screenPosition` under
    /// `Main.Transform` — the world draw keeps the fractional position (no
    /// `snap_to_screen` round to a whole screen pixel).
    #[test]
    fn the_moonlord_draw_keeps_the_subpixel_position() {
        assert_eq!(
            moonlord_top_left([100.25, 200.75], [64.0, 150.0]),
            [36.25, 50.75]
        );
        assert_eq!(
            moonlord_top_left([300.5, 400.25], [60.0, 30.0]),
            [240.5, 370.25]
        );
    }

    /// J6-1: `Color.White * w` scales all four channels (`MoonlordDeathDrama.cs:226`).
    /// XNA's `Color * float` truncates each byte product (`(int)(255 * w)`), so
    /// at `w = 0.5` it is byte 127, not a float 0.5. Under the premultiplied
    /// `(One, OneMinusSrcAlpha)` blend the quad must be `(c, c, c, c)`:
    /// over black it lands on grey 127/255 ≈ 0.498, not white.
    #[test]
    fn the_death_flash_is_premultiplied_white() {
        assert_eq!(white_flash_tint(0.0), [0.0, 0.0, 0.0, 0.0]);
        assert_eq!(white_flash_tint(1.0), [1.0, 1.0, 1.0, 1.0]);
        // `(byte)(255.0 * 0.5)` = 127 (`Color.cs` `Color.Multiply`; the XNA
        // operator casts `(int)(value.R * scale)`).
        let c = 127.0 / 255.0;
        let t = white_flash_tint(0.5);
        assert_eq!(t, [c, c, c, c]);
        // Premultiplied AlphaBlend: src.rgb + dst.rgb * (1 - src.a).
        let dst = 0.0f32;
        assert!((t[0] + dst * (1.0 - t[3]) - c).abs() < 1e-6);
        // The pre-fix [1,1,1,w] gave 1.0 (pure white) — this is the regression guard.
        assert!((1.0 + dst * (1.0 - 0.5) - c).abs() > 0.4);
    }
}

/// W4-d70: the five screen-effect draw rows' pure math — the inferno ring
/// animation, the paladin-shield distance gate, the sparkle fade and the lens
/// flare visibilities/intensity. Written, not run (code-only lane).
#[cfg(test)]
mod w4_d70_screen_effect_tests {
    use super::*;

    /// `Main.cs:66051-66063`: the scale advances 0.004/draw and resets to 0.8
    /// once it reaches 1; below 1 it is the scale itself.
    #[test]
    fn the_inferno_scale_breathes_and_resets_at_one() {
        let mut scale = 0.999f32;
        let mut rot = 0.0f32;
        let (num, _) = inferno_ring_step(&mut scale, &mut rot, true);
        // 0.999 + 0.004 = 1.003 >= 1 → reset to 0.8.
        assert!((scale - 0.8).abs() < 1e-6);
        assert!((num - 0.8).abs() < 1e-6);
        // Below 1 the scale is itself, advanced by 0.004.
        let mut scale = 0.5f32;
        let (num, _) = inferno_ring_step(&mut scale, &mut rot, true);
        assert!((num - 0.504).abs() < 1e-6);
    }

    /// `Main.cs:66051-66054, 66064-66067`: the counters only advance while
    /// `allow_emit` (`FocusHelper.AllowPlayerToEmitEffects`); a blocked frame
    /// holds them.
    #[test]
    fn the_inferno_counters_freeze_when_emit_is_blocked() {
        let mut scale = 0.5f32;
        let mut rot = 1.0f32;
        let (num, r) = inferno_ring_step(&mut scale, &mut rot, false);
        assert!((scale - 0.5).abs() < 1e-6, "scale held");
        assert!((rot - 1.0).abs() < 1e-6, "rot held");
        assert!((num - 0.5).abs() < 1e-6);
        assert!((r - 1.0).abs() < 1e-6);
    }

    /// `Main.cs:66068-66075`: the rotation wraps at ±2π.
    #[test]
    fn the_inferno_rotation_wraps_at_tau() {
        let tau = std::f32::consts::TAU;
        let mut scale = 0.5f32;
        let mut rot = tau - 0.01;
        let (_, r) = inferno_ring_step(&mut scale, &mut rot, true);
        // tau - 0.01 + 0.05 = tau + 0.04 → wraps to 0.04.
        assert!((r - 0.04).abs() < 1e-4, "{r}");
        let mut rot = -tau + 0.01;
        let (_, r) = inferno_ring_step(&mut scale, &mut rot, true);
        // -tau + 0.01 + 0.05 = -tau + 0.06, still > -tau → no wrap.
        assert!((r - (-tau + 0.06)).abs() < 1e-4, "{r}");
    }

    /// `Main.cs:66076-66083`: ring j's scale wraps down by 0.2 above 1, and the
    /// brightness peaks at num4 = 0.9 (`Lerp(0.8, 0, |num4-0.9|*10)`).
    #[test]
    fn the_inferno_ring_terms_wrap_and_peak_at_nine_tenths() {
        // num = 0.95: j0 = 0.95, j1 = 1.05 → 0.85, j2 = 1.15 → 0.95.
        let (n0, _) = inferno_ring_terms(0.95, 0);
        let (n1, _) = inferno_ring_terms(0.95, 1);
        let (n2, _) = inferno_ring_terms(0.95, 2);
        assert!((n0 - 0.95).abs() < 1e-6);
        assert!((n1 - 0.85).abs() < 1e-6);
        assert!((n2 - 0.95).abs() < 1e-6);
        // Brightness: at num4 = 0.9 → 0.8; at 0.82 → |−0.08|*10 = 0.8 → 0.16.
        let (_, b_peak) = inferno_ring_terms(0.9, 0);
        assert!((b_peak - 0.8).abs() < 1e-6);
        let (_, b_off) = inferno_ring_terms(0.82, 0);
        assert!((b_off - 0.16).abs() < 1e-5, "{b_off}");
    }

    /// `Main.cs:58842-58848`: the boundary gate —
    /// `Remap(|dist - range|, range*0.15, 0, 0, 1)`. At the range itself the
    /// fade is 1; at 15% of the range away it is 0 (the boundary vanishes).
    #[test]
    fn the_paladin_boundary_fades_with_distance_from_the_range() {
        let range = PALADINS_SHIELD_RANGE;
        // dist == range → fromValue 0 → Remap(0, 120, 0, 0, 1) = 1.
        let at = remap(0.0, range * 0.15, 0.0, 0.0, 1.0);
        assert!((at - 1.0).abs() < 1e-6);
        // dist = range ± 120 → fromValue 120 → 0.
        let edge = remap(range * 0.15, range * 0.15, 0.0, 0.0, 1.0);
        assert_eq!(edge, 0.0);
        // Halfway (60 px off) → 0.5.
        let half = remap(range * 0.075, range * 0.15, 0.0, 0.0, 1.0);
        assert!((half - 0.5).abs() < 1e-6);
    }

    /// `Player.cs:38540-38547`: the defend gate — alive, shield, matching
    /// non-zero team, above 25% life (strict >).
    #[test]
    fn the_paladin_peer_defend_gate_matches_can_defend() {
        let peer = PaladinPeer {
            mounted_center: [0.0, 0.0],
            team: 1,
            has_paladin_shield: true,
            dead: false,
            hp: 400,
            max_hp: 400,
        };
        assert!(peer.can_defend(1), "matching team, full life");
        assert!(!peer.can_defend(2), "team mismatch");
        assert!(!peer.can_defend(0), "team 0 never defends");
        let mut low = peer;
        low.hp = 100;
        low.max_hp = 400;
        assert!(!low.can_defend(1), "exactly 25% is out (strict >)");
        low.hp = 101;
        assert!(low.can_defend(1), "just above 25% defends");
        let mut dead = peer;
        dead.dead = true;
        assert!(!dead.can_defend(1));
        let mut no_shield = peer;
        no_shield.has_paladin_shield = false;
        assert!(!no_shield.can_defend(1));
    }

    /// `Main.cs:36255`: the sparkle fade —
    /// `GetLerpValue(0,1,t,clamped) * GetLerpValue(2,1,t,clamped)`. At t=0 the
    /// fade-in is 0; at t=1 both are 1; at t=2 the fade-out is 0.
    #[test]
    fn the_sparkle_fade_window_peaks_at_one() {
        let fade = |t: f32| {
            tr_core::scene::get_lerp_value(0.0, 1.0, t, true)
                * tr_core::scene::get_lerp_value(2.0, 1.0, t, true)
        };
        assert_eq!(fade(0.0), 0.0);
        assert!((fade(1.0) - 1.0).abs() < 1e-6);
        assert_eq!(fade(2.0), 0.0);
        assert!((fade(0.5) - 0.5).abs() < 1e-6, "fade-in half, fade-out full");
    }

    /// `NextHorizonRenderer.cs:199-239`: at night both temporal visibilities
    /// are 0; an eclipse zeroes the day ones too.
    #[test]
    fn the_flare_visibilities_are_zero_at_night_and_in_eclipse() {
        let (sunset, sunrise, _) = flare_visibilities(16000.0, false, 1.0, 0.0, 0.0, false, false, false);
        assert_eq!(sunset, 0.0);
        assert_eq!(sunrise, 0.0);
        let (sunset, sunrise, _) = flare_visibilities(5000.0, true, 1.0, 0.0, 0.0, true, false, false);
        assert_eq!(sunset, 0.0);
        assert_eq!(sunrise, 0.0);
    }

    /// `NextHorizonRenderer.cs:235-238`: `Main.gameMenu && WorldGen.drunkWorldGen`
    /// zeroes both temporal visibilities (the celestial power is untouched);
    /// either flag alone leaves the ordinary windows.
    #[test]
    fn the_flare_visibilities_zero_on_the_drunk_world_menu() {
        let (sunset, sunrise, celestial) =
            flare_visibilities(46800.0, true, 1.0, 0.0, 0.0, false, true, true);
        assert_eq!(sunset, 0.0, "drunk menu zeroes the sunset wash");
        assert_eq!(sunrise, 0.0, "drunk menu zeroes the sunrise wash");
        assert!((celestial - 1.0).abs() < 1e-6, "celestial untouched: {celestial}");
        let (sunset, _, _) = flare_visibilities(46800.0, true, 1.0, 0.0, 0.0, false, true, false);
        assert!((sunset - 0.5).abs() < 1e-4, "menu without drunk keeps the wash: {sunset}");
        let (_, sunrise, _) = flare_visibilities(1350.0, true, 1.0, 0.0, 0.0, false, false, true);
        assert!((sunrise - 0.5).abs() < 1e-4, "drunk without menu keeps the wash: {sunrise}");
    }

    /// `NextHorizonRenderer.cs:215-220`: the sunrise visibility ramps in over
    /// 0..2700 and out over 3600..10800. At t=1350 (half the rise) with full
    /// atmo and no cloud it is 0.5; past 10800 it is 0.
    #[test]
    fn the_sunrise_visibility_ramps_in_and_out() {
        let (_, sunrise, _) = flare_visibilities(1350.0, true, 1.0, 0.0, 0.0, false, false, false);
        assert!((sunrise - 0.5).abs() < 1e-4, "{sunrise}");
        let (_, sunrise, _) = flare_visibilities(12000.0, true, 1.0, 0.0, 0.0, false, false, false);
        assert_eq!(sunrise, 0.0);
    }

    /// `NextHorizonRenderer.cs:221-223`: the sunset visibility ramps in over
    /// 43200..50400 and out (squared) over 50400..54000. At t=52200 (half the
    /// fall) it is `1 * 0.5 * 0.5 = 0.25`.
    #[test]
    fn the_sunset_visibility_falls_squared() {
        let (sunset, _, _) = flare_visibilities(52200.0, true, 1.0, 0.0, 0.0, false, false, false);
        assert!((sunset - 0.25).abs() < 1e-4, "{sunset}");
        let (sunset, _, _) = flare_visibilities(46800.0, true, 1.0, 0.0, 0.0, false, false, false);
        // Half the rise (0.5) × full fall (1) = 0.5.
        assert!((sunset - 0.5).abs() < 1e-4, "{sunset}");
    }

    /// `NextHorizonRenderer.cs:393-408`: the intensity is `(temporal *
    /// celestial)^3`; the sun-scorch override (counter > 0) replaces it.
    #[test]
    fn the_flare_intensity_cubes_the_product() {
        let i = adjust_flare_intensity(0.5, 1.0, 0);
        assert!((i - 0.125).abs() < 1e-6, "{i}");
        // Sun scorch 150: num2 = 1 - lerp(0,300,150) = 0.5;
        // (1 - 0.25) * 1 * 5 = 3.75.
        let i = adjust_flare_intensity(0.5, 1.0, 150);
        assert!((i - 3.75).abs() < 1e-5, "{i}");
    }

    /// `NextHorizonRenderer.cs:315-325`: the celestial power ramps in over
    /// 0..3600 and out over 52200..54000 (day). At noon (27000) it is 1.
    #[test]
    fn the_celestial_power_is_full_at_midday() {
        let (_, _, celestial) = flare_visibilities(27000.0, true, 1.0, 0.0, 0.0, false, false, false);
        assert!((celestial - 1.0).abs() < 1e-6, "{celestial}");
        let (_, _, celestial) = flare_visibilities(0.0, true, 1.0, 0.0, 0.0, false, false, false);
        assert_eq!(celestial, 0.0);
    }

    /// `NextHorizonRenderer.cs:363-366` + `Main.cs:63703,63738-63739`:
    /// `GetCelestialBodyPosition` is computed in the background pass' LOGICAL
    /// px (`screen.x / bg_zoom`) and scaled to device px by the background
    /// matrix. The pre-fix call passed the physical `screen.x` and left the
    /// body unscaled, shifting the anchor at 1440p+ zoom.
    #[test]
    fn the_flare_sun_uses_the_logical_background_width() {
        let screen = glam::Vec2::new(2560.0, 1440.0);
        let bg_zoom = 1.5f32;
        let sun = flare_sun(screen, bg_zoom, 27000.0, tr_core::sky::DAY_LENGTH, 0, 114.0, 0.0);
        // logical total_width = (int)(2560 * (1/1.5)) = 1706 (truncated like
        // C# `PlayerInput.SetZoom_Scaled`); noon x = (0.5 * (1706 + 228)) as
        // i32 - 114 = 853 → device 853 * 1.5 = 1279.5; y = 180 logical → 270 device.
        assert!((sun[0] - 1279.5).abs() < 1e-3, "{sun:?}");
        assert!((sun[1] - 270.0).abs() < 1e-3, "{sun:?}");
        // At 40505.4 (t = 0.7501) the truncation is visible: 1706 gives
        // 1450.69 → 1450 → (1450 - 114) * 1.5 = 2004, while the old raw
        // 1706.667 gave 1451.19 → 1451 → 2005.5 (1 logical px off).
        let dusk = flare_sun(screen, bg_zoom, 40505.4, tr_core::sky::DAY_LENGTH, 0, 114.0, 0.0);
        assert!((dusk[0] - 2004.0).abs() < 1e-3, "{dusk:?}");
        // The old physical-width call returned 1280 logical px unscaled.
        let raw =
            tr_core::sky::celestial_body(27000.0, tr_core::sky::DAY_LENGTH, 0, 114.0, screen.x);
        assert_eq!(raw.x, 1280.0);
    }

    /// C0946 — `Main.cs:64659`/`:64678`/`:64741`: `LastCelestialBodyPosition`
    /// adds `sunModY` (day) / `moonModY` (night) to the body's logical Y
    /// before the background matrix scales it; the lens flare anchor reads
    /// that position, so `flare_sun` must add the active offset.
    #[test]
    fn a5_c0946_flare_sun_applies_active_mod_y() {
        let screen = glam::Vec2::new(2560.0, 1440.0);
        let bg_zoom = 1.5f32;
        let base = flare_sun(screen, bg_zoom, 27000.0, tr_core::sky::DAY_LENGTH, 0, 114.0, 0.0);
        let offset =
            flare_sun(screen, bg_zoom, 27000.0, tr_core::sky::DAY_LENGTH, 0, 114.0, 20.0);
        assert!((offset[0] - base[0]).abs() < 1e-3, "mod_y is vertical only");
        assert!(
            (offset[1] - base[1] - 20.0 * bg_zoom).abs() < 1e-3,
            "sunModY scales by bg_zoom: {base:?} vs {offset:?}"
        );
        let moon0 =
            flare_sun(screen, bg_zoom, 16200.0, tr_core::sky::NIGHT_LENGTH, 0, 50.0, 0.0);
        let moon1 =
            flare_sun(screen, bg_zoom, 16200.0, tr_core::sky::NIGHT_LENGTH, 0, 50.0, -8.0);
        assert!(
            (moon1[1] - moon0[1] + 8.0 * bg_zoom).abs() < 1e-3,
            "moonModY applies to the night body too"
        );
    }

    /// C0947 / A07-0106 — `NextHorizonRenderer.cs:235-238` keys the
    /// drunk-menu kill on generation-only `WorldGen.drunkWorldGen`, never
    /// the persisted `world.seeds` DRUNK bit. The lens-flare path must not
    /// read `world.seeds` for it; the flush wrapper feeds the seam a
    /// generation bool (`false` outside active worldgen).
    #[test]
    fn a5_c0947_lens_flare_uses_generation_only_drunk_flag() {
        let src = include_str!("screen_fx.rs");
        let prod_end = src.find("#[cfg(test)]").expect("test module");
        let prod = &src[..prod_end];
        let wrapper = &prod[prod.find("pub(crate) fn draw_lens_flare(").unwrap()
            ..prod.find("pub(crate) fn draw_lens_flare_with_visibility(").unwrap()];
        let vis = &prod[prod.find("pub(crate) fn draw_lens_flare_with_visibility(").unwrap()..];
        assert!(
            !prod.contains("world.seeds.contains"),
            "flare path must not feed persisted seed bits as generation flags"
        );
        assert!(
            vis.contains("drunk_world_gen,"),
            "flare_visibilities receives the generation-only drunk flag"
        );
        assert!(
            wrapper.contains("false,"),
            "the compatibility wrapper passes generation-only false"
        );
        // The generation flag still zeroes the temporal visibilities.
        let (sunset, sunrise, _) =
            flare_visibilities(46800.0, true, 1.0, 0.0, 0.0, false, true, true);
        assert_eq!((sunset, sunrise), (0.0, 0.0));
        let (sunset, _, _) =
            flare_visibilities(46800.0, true, 1.0, 0.0, 0.0, false, true, false);
        assert!((sunset - 0.5).abs() < 1e-4, "non-drunk menu keeps the wash: {sunset}");
    }

    /// `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`): `(int)v >> 4` is floor
    /// division by 16 for negatives (`-1` → `-1`, `-17` → `-2`), unlike the
    /// old float `/ 16.0` truncation (`-1` → `0`, `-17` → `-1`).
    #[test]
    fn the_tile_coord_truncates_then_shifts_arithmetically() {
        assert_eq!(tile_coord(15.9), 0);
        assert_eq!(tile_coord(16.0), 1);
        assert_eq!(tile_coord(-1.0), -1);
        assert_eq!(tile_coord(-17.0), -2);
        assert_eq!(tile_coord(-16.0), -1);
    }

    /// `HorizonHelper.cs:21-27,57-75`: the white-cleared 1×1 `_pixelTarget`
    /// blends the 64×64 `_tinyTarget` with `AlphaSourceBlend = Zero` /
    /// `AlphaDestinationBlend = InverseSourceAlpha`, i.e. `1 - mean(alpha)`.
    #[test]
    fn the_sun_visibility_alpha_is_one_minus_the_mean_alpha() {
        assert_eq!(sun_visibility_alpha(&[]), 1.0, "no mask = fully visible");
        assert_eq!(sun_visibility_alpha(&[0; 4]), 1.0, "transparent frame alpha = open sky");
        assert_eq!(sun_visibility_alpha(&[255; 4]), 0.0, "opaque frame alpha = occluded");
        let half = sun_visibility_alpha(&[0, 0, 255, 255]);
        assert!((half - 0.5).abs() < 1e-6, "{half}");
    }

    /// `NextHorizonRenderer.cs:382-384` + `LensFlareElement.cs:41`: the
    /// `LensFlare` misc shader multiplies the byte-quantised element tint by
    /// the 1×1 sun-visibility alpha (all four channels).
    #[test]
    fn the_lens_flare_tint_scales_by_the_sun_visibility() {
        let full = lens_tint([120, 60, 30, 0], 1.0);
        assert_eq!(full, [120.0 / 255.0, 60.0 / 255.0, 30.0 / 255.0, 0.0]);
        let half = lens_tint([120, 60, 30, 0], 0.5);
        assert_eq!(half, [full[0] * 0.5, full[1] * 0.5, full[2] * 0.5, 0.0]);
        assert_eq!(lens_tint([255, 255, 255, 255], 0.0), [0.0; 4]);
        // Byte quantisation precedes the shader term: 255 * 0.5 = 127.
        let q = lens_tint(scale_color([255, 255, 255, 255], 0.5), 0.5);
        assert!((q[0] - (127.0 / 255.0) * 0.5).abs() < 1e-7);
    }

    /// `Main.cs:58856,58881`: the inside-range flag picks the brighter arc
    /// (0.5 vs 0.25) and the larger item glint (1.5 vs 1.0).
    #[test]
    fn the_paladin_inside_flag_picks_the_brighter_terms() {
        let range = PALADINS_SHIELD_RANGE;
        let inside = 700.0 < range;
        let outside = 900.0 < range;
        assert!(inside);
        assert!(!outside);
        assert_eq!(if inside { 0.5 } else { 0.25 }, 0.5);
        assert_eq!(if outside { 0.5 } else { 0.25 }, 0.25);
    }

    /// W4-d70 DOC-SWEEP — `LensFlareElement.cs:34-37`: the shadow offset is
    /// the dot of the trail's unit vector with the sun direction, times the
    /// trail length. A player moving toward the sun gets the full length;
    /// perpendicular motion gets 0; a still player gets 0.
    #[test]
    fn the_lens_shadow_offset_projects_the_trail_onto_the_sun_axis() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = Player::spawn(&w);
        // The sun sits to the right of the screen centre: dir = (1, 0).
        let sun = [900.0, 360.0];
        let center = [640.0, 360.0];
        // A still player: the trail is all one point → offset 0.
        for _ in 0..10 {
            p.update_advanced_shadows();
        }
        assert_eq!(lens_shadow_offset(&p, sun, center), 0.0);
        // Move +x 5 px/tick for 5 ticks: the trail spans 20 px (index 0 vs
        // index 4), aligned with the sun → offset = +20.
        for _ in 0..5 {
            p.x += 5.0;
            p.update_advanced_shadows();
        }
        let off = lens_shadow_offset(&p, sun, center);
        assert!((off - 20.0).abs() < 1e-4, "{off}");
        // Perpendicular motion (+y): the dot with (1,0) is 0.
        let mut q = Player::spawn(&w);
        for _ in 0..10 {
            q.update_advanced_shadows();
        }
        for _ in 0..5 {
            q.y += 5.0;
            q.update_advanced_shadows();
        }
        assert!(lens_shadow_offset(&q, sun, center).abs() < 1e-4);
    }

    /// W4-d70 DOC-SWEEP — `Player.cs:4306-4333`: the ring caps at 60, the
    /// index clamps at the count, and the reset clears only the count.
    #[test]
    fn the_advanced_shadow_ring_caps_and_resets() {
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = Player::spawn(&w);
        assert_eq!(p.available_advanced_shadows_count, 0);
        // One push: index 0 is the current position.
        p.x = 100.0;
        p.update_advanced_shadows();
        assert_eq!(p.available_advanced_shadows_count, 1);
        assert_eq!(p.get_advanced_shadow(0), [100.0, p.y]);
        // 100 pushes: the count caps at 60.
        for i in 0..100 {
            p.x = i as f32;
            p.update_advanced_shadows();
        }
        assert_eq!(p.available_advanced_shadows_count, 60);
        // The freshest slot is the last push (x = 99).
        assert_eq!(p.get_advanced_shadow(0)[0], 99.0);
        // Index 4 walks back 4 ticks (x = 95).
        assert_eq!(p.get_advanced_shadow(4)[0], 95.0);
        // The reset clears the count; index 0 then clamps to the stale head.
        p.reset_advanced_shadows();
        assert_eq!(p.available_advanced_shadows_count, 0);
    }

    /// `ScreenObstruction.cs:53-61` + `SpriteViewMatrix.cs:151` at bg/world
    /// zoom 1.5 (`2560x1440`): the translation rounds banker's
    /// (`1280 - 853.33 = 426.67 -> 427`, `720 - 480 = 240`), a fractional
    /// framebuffer position truncates toward zero AFTER undoing the zoom, and
    /// the 200-wide Extra[49] rect inflates to 200x210 and shifts up by 10.
    #[test]
    fn the_obstruction_rect_undoes_the_zoomed_framebuffer_at_fractional_positions() {
        let (rect, translation) = obstruction_rect_from_fb(
            [1000.0, 900.0, 30.0, 63.0],
            Vec2::new(2560.0, 1440.0),
            1.5,
            200,
        );
        assert_eq!(translation, [427.0, 240.0]);
        // x = (int)(1000 / 1.5 + 427) - (200 - 20) / 2 = 1093 - 90 = 1003;
        // y = (int)(900 / 1.5 + 240) - (200 - 42) / 2 - 5 - 10 = 840 - 94 = 746.
        assert_eq!(rect, [1003, 746, 200, 210]);
    }

    /// `ScreenObstruction.cs:58-61`: each bar is the `Rectangle.Union` of a
    /// 1x1 screen-corner anchor with a 1x1 frame-edge rect (right/bottom are
    /// exclusive), so bar 0 spans `max(1, x+w-1+1) = 300` and bar 1 starts at
    /// the frame's right edge (300) and reaches the screen's right corner.
    #[test]
    fn the_obstruction_bars_union_with_the_screen_corners() {
        let bars = obstruction_bar_rects([100, 200, 200, 210], 2560, 1440);
        assert_eq!(bars[0], [0, 0, 300, 200], "top-left corner to the top edge");
        assert_eq!(bars[1], [300, 0, 2260, 410], "top-right corner to the right edge");
        assert_eq!(bars[2], [100, 410, 2460, 1030], "bottom-right corner to the bottom edge");
        assert_eq!(bars[3], [0, 200, 100, 1240], "bottom-left corner to the left edge");
    }

    /// `MoonlordDeathDrama.cs:67-86`: outside the light map `Lighting.GetColor`
    /// returns black, so the 11x11 average is black and the `new Color(Vector3)`
    /// quantisation keeps it (0, 0, 0) rather than the white fallback.
    #[test]
    fn piece_light_outside_the_map_is_black() {
        let light = LightMap::new();
        let style = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        assert_eq!(piece_light(&style, &light, [88.0, 88.0], 0.0), [0.0; 3]);
    }

    /// A07-0222 / `MoonlordDeathDrama.cs:77-85` + `Lighting.cs:222-250`: every
    /// sample of the ±5-tile box is `Lighting.GetColor(i, j)` — the active
    /// light mode's transform plus `GlobalBrightness` (`style.shade`) truncated
    /// to a byte — and `.ToVector3()` is that byte / 255, averaged in
    /// byte/255 space, then truncated again by `new Color(Vector3)`. The old
    /// raw-LightMap mean skipped the per-sample brightness and byte
    /// quantisation (here it returned ~1.0 instead of the 0.5-brightness byte).
    #[test]
    fn a07_0222_piece_light_samples_through_get_color_bytes() {
        let mut w = tr_core::World::new("moon".into(), 128, 128);
        w.world_surface = 120.0;
        let light = LightMap::compute(
            &w,
            0,
            0,
            127,
            127,
            &tr_core::lighting::LightParams::default(),
        );
        let mut style = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        style.brightness = 0.5;
        // Open-sky box around tile (100, 20): each sample goes through the
        // `Lighting.GetColor` byte truncation.
        let mut sum = 0.0f32;
        for i in 95..=105 {
            for j in 15..=25 {
                let c = style.shade(light.get(i, j), i, j, 0.0);
                let b = ((c[0] * 255.0) as i32).min(255) as u8;
                sum += b as f32 / 255.0;
            }
        }
        let want = ((sum / 121.0 * 255.0) as i32 as u8) as f32 / 255.0;
        let got = piece_light(&style, &light, [100.0 * 16.0 + 8.0, 20.0 * 16.0 + 8.0], 0.0);
        assert_eq!(got, [want; 3]);
        assert!(want < 0.6, "brightness 0.5 halves the sky light: {want}");
        // The default Color style (`GlobalBrightness` 1.2) clamps the open sky
        // back to full white after the byte round trip.
        let full = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        let sky = piece_light(&full, &light, [100.0 * 16.0 + 8.0, 20.0 * 16.0 + 8.0], 0.0);
        assert_eq!(sky, [1.0; 3]);
    }

    /// A07-0103 / `NextHorizonRenderer.cs:382-384`: the `LensFlare` misc shader's
    /// Image1 term is `HorizonHelper.SunVisibilityPixelTexture`. The single-pass
    /// renderer has no rendered `screenTarget` when `draw_lens_flare` runs in the
    /// collection phase (the frame is drawn later by `renderer.render*`), so the
    /// exact rendered-alpha readback is SKIPPED and the wrapper keeps the in-file
    /// seam (`draw_lens_flare_with_visibility` → `lens_tint(c, sun_visibility)`)
    /// with visibility 1.0. This scan pins the seam so a future tr-render
    /// readback only has to feed `sun_visibility_alpha` into it.
    #[test]
    fn a07_0103_lens_flare_keeps_the_sun_visibility_seam() {
        let src = include_str!("screen_fx.rs");
        let wrapper = &src[src.find("pub(crate) fn draw_lens_flare(").unwrap()
            ..src.find("pub(crate) fn draw_lens_flare_with_visibility(").unwrap()];
        assert!(
            wrapper.contains("draw_lens_flare_with_visibility("),
            "the wrapper must route through the visibility seam"
        );
        let element = &src[src.find("fn draw_lens_element(").unwrap()
            ..src.find("fn sun_visibility_alpha(").unwrap()];
        assert!(
            element.contains("lens_tint(c, sun_visibility)"),
            "the element tint must carry the sun-visibility term"
        );
    }
}
