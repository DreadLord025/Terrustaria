//! S1-G-1 wave D: the pylon / master-trophy / void-lens special tile passes.
//!
//! C# `TileDrawing.PostDrawTiles(solidLayer: false)`
//! (`decompiled/Terraria/GameContent/Drawing/TileDrawing.cs:419-447`,
//! file header 1.4.6.2: 9860 lines)
//! draws the deferred special-point families after the tile layers; this module
//! ports three of them 1:1 (every `TileDrawing.cs` anchor below lives in
//! `decompiled/Terraria/GameContent/Drawing/`, `VoidLensHelper.cs` in
//! `decompiled/Terraria/GameContent/`):
//! * `DrawTeleportationPylons` (`TileDrawing.cs:8825-8893`) — the pylon crystal
//!   (`TextureAssets.Extra[181]`) with its bobbing 6-copy glow ring,
//! * `DrawMasterTrophies` (`TileDrawing.cs:8781-8823`) — the boss relic
//!   (`TextureAssets.Extra[198]`) with the same ring, tinted by the tile light,
//! * `DrawVoidLenses` (`TileDrawing.cs:8895-8923` + `GameContent/VoidLensHelper.cs:11-108`)
//!   — the void lens (`TextureAssets.Projectile[734]`) with its 3-copy purple
//!   ring and the `Lighting.AddLight(0.4, 0.2, 0.9)` source.
//!
//! The special points are collected by the `Draw` classification switch
//! (`TileDrawing.cs:700-717`): pylon 597 at `frameX % 54 == 0 && frameY == 0`,
//! trophy 617 at `frameX % 54 == 0 && frameY % 72 == 0`, void lens 491 at
//! `frameX == 18 && frameY == 18`. The port collects each family in row-major
//! view-rect order (the `_specialPositions` fill order) and then draws them
//! lens → pylon → trophy, the `PostDrawTiles` order (`TileDrawing.cs:428-430`).
//!
//! Deliberate deviations (ANALYSIS "The pylon/trophy/void-lens passes"):
//! * the sprites ride the always-rebuilt world-effect range (screen space,
//!   like the leaf gores) so the G6 world-range cache is untouched; in the
//!   vanilla they draw between the non-solid and solid tile layers — the
//!   port's fused tile pass keeps the grass-style z-order approximation,
//! * the dust rolls (`TeleportPylonsSystem.SpawnInWorldDust`,
//!   `VoidLensHelper.SpawnVoidLensDust`) are WIRED (W4-f6): the pylon gates
//!   draw the private `TileDrawing._rand` stand-in (`App.tile_draw_rand`,
//!   world-seeded — the `mine_crack_rng` determinism convention), the spawn
//!   + the void lens draw the bare `Main.rand` (`NamedRngs::global()`). The
//!   void-lens `Update` is gated on `!Main.gamePaused` (`TileDrawing.cs:8904`);
//!   the pylon dust is gated on `_isActiveAndNotPaused` =
//!   `!WorldUpdateStepper.DrawnThisUpdate` (`FocusHelper.cs:27`,
//!   `TileDrawing.cs:474,8856`),
//! * `Main.tileFrameCounter[597]/[491]` (`Main.cs:19564-19567`/`:19507-19510`,
//!   `AnimateTiles`' wrap-at-64/40 counters; bumped pre-gate every 60 Hz tick
//!   like `Main.cs:17425`) are carried raw in
//!   `SpecialEnv::{pylon_counter, lens_counter}`. The ported animator is
//!   `TileAnimator::tile_frame_counter` (`tr_core::drawdata_anim.rs`), ticked
//!   by `App::animate_tiles_phase` even while paused; the caller
//!   (`app/frame/draw.rs`) must feed those raw values — the old
//!   `game_update_count % 64` / `% 40` stand-in froze with the world-step
//!   gate and rotated the lens by `65536 % 40 = 16` at boot,
//! * the smart-cursor selection glow arms read `selection_mode` off the
//!   smart-interact highlight area (`Main.InSmartCursorHighlightArea`,
//!   `TileDrawing.cs:8874-8891`/`:8908-8916`) — the W4-g86 follow-up wired
//!   the seam the first pass left at 0 (`tile_outlines::selection_mode`).

use glam::Vec2;
use tr_core::lighting::LightStyle;
use tr_core::world::World;
use tr_core::TILE_PX;
use tr_render::sprite::SpriteRenderer;

/// One collected special-tile sprite in world pixels: `pos` is the top-left
/// (the C# draws centre-anchored with `origin = rectangle.Size() / 2f`, so the
/// collectors subtract half the scaled size), `src` the source rect in sheet
/// pixels, `sheet` the atlas sheet name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpecialSprite {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub sheet: &'static str,
    pub src: [f32; 4],
    pub color: [f32; 4],
    pub flip: bool,
}

/// The per-frame inputs the three passes read off `Main`.
pub(crate) struct SpecialEnv {
    /// `Main.GlobalTimeWrappedHourly` (`anim_time % 3600`).
    pub global_time: f32,
    /// Raw `Main.tileFrameCounter[597]` (`Main.cs:19564-19567`, wrap 64; the
    /// ported `TileAnimator::tile_frame_counter[597]`, 0..=63).
    pub pylon_counter: u32,
    /// Raw `Main.tileFrameCounter[491]` (`Main.cs:19507-19510`, wrap 40; the
    /// ported `TileAnimator::tile_frame_counter[491]`, 0..=39).
    pub lens_counter: u32,
    /// `TileDrawing._shouldShowInvisibleBlocks` (`TileDrawing.cs:384`).
    pub show_invisible: bool,
}

/// The frame pixel sizes of the three sheets (`Utils.Frame`,
/// `Utils.cs:1381-1386`: `Width / horizontalFrames`, `Height /
/// verticalFrames`). The wrapper derives them from the atlas; the tests pin
/// them so the collectors stay GPU-free.
#[derive(Clone, Copy)]
pub(crate) struct FrameSizes {
    /// `Extra_181.Frame(14, 8, ..)` — one pylon crystal cell.
    pub pylon: [f32; 2],
    /// `Extra_198.Frame(1, 28, ..)` — one trophy row.
    pub trophy: [f32; 2],
    /// `Projectile_734.Frame(1, 8, ..)` — one lens frame.
    pub lens: [f32; 2],
}

// ---------------------------------------------------------------------------
// XNA byte-colour helpers. The C# colours here are `Color` structs: every
// `Lerp`/`operator*` step truncates back to bytes (`(byte)MathHelper.Lerp`,
// `(int)(c.R * scale)`), so the port quantises at each step, not once at the
// end — the intermediate truncation is visible in the glow tints.
// ---------------------------------------------------------------------------

/// `new Color(Vector3)` (`Color.cs`): `(int)(v * 255f)` per channel, clamped.
#[inline]
fn color_bytes(light: [f32; 3]) -> [u8; 3] {
    [
        (light[0].clamp(0.0, 1.0) * 255.0) as u8,
        (light[1].clamp(0.0, 1.0) * 255.0) as u8,
        (light[2].clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

/// `Color.Lerp(a, b, amount)` — byte lerp, truncated per channel.
#[inline]
fn lerp_bytes(a: [u8; 3], b: [u8; 3], amount: f32) -> [u8; 3] {
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * amount) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * amount) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * amount) as u8,
    ]
}

/// `Color operator*(Color, float)` — `(int)(c * scale)` per channel; alpha is
/// scaled the same way (the glow rings keep `A = 0`, which stays 0).
#[inline]
fn scale_bytes(c: [u8; 4], scale: f32) -> [u8; 4] {
    [
        (c[0] as f32 * scale) as u8,
        (c[1] as f32 * scale) as u8,
        (c[2] as f32 * scale) as u8,
        (c[3] as f32 * scale) as u8,
    ]
}

#[inline]
fn tint(c: [u8; 4]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

/// `Colors.GetSelectionGlowColor` (`Colors.cs:127-130`): the smart-cursor
/// highlight tint — integer thirds/halves of the average tile lighting.
pub(crate) fn selection_glow_color(selected: bool, avg: i32) -> [f32; 4] {
    let a = avg as f32 / 255.0;
    if selected {
        [a, a, (avg / 3) as f32 / 255.0, a]
    } else {
        let h = (avg / 2) as f32 / 255.0;
        [h, h, h, a]
    }
}

/// `TileDrawing.IsVisible` (`TileDrawing.cs:1431-1452`): an Echo-coated block
/// hides unless sight is granted; platforms on row 48 and the two invisible
/// wiring tiles (541/631) always ride the flag. KEEP-ONE (batch-H compose):
/// thin wrapper over the promoted `tr_render::tile_visibility::is_visible`
/// (g31 TILEPASS final, research/136 §4 — the d56/d60 rebind target); the
/// g78 `tr_core::scene::tile_is_visible` copy is the byte-identical twin
/// (its sim-side callers keep it; the render passes ride this one).
fn is_visible(world: &World, x: i32, y: i32, tile: &tr_core::Tile, show_invisible: bool) -> bool {
    tr_render::tile_visibility::is_visible(
        tile.kind,
        tile.frame_y,
        world.invisible_block(x, y),
        show_invisible,
    )
}

/// `Point.ToWorldCoordinates(autoAddX, autoAddY)` (`Utils.cs`): `p * 16 + add`.
#[inline]
fn to_world(x: i32, y: i32, add_x: f32, add_y: f32) -> [f32; 2] {
    [x as f32 * TILE_PX + add_x, y as f32 * TILE_PX + add_y]
}

/// `Utils.ToRotationVector2` — `(cos f, sin f)`.
#[inline]
fn rotation_vector(f: f32) -> [f32; 2] {
    [f.cos(), f.sin()]
}

/// The classification-switch gate for the three families
/// (`TileDrawing.cs:700-717`).
#[inline]
fn special_kind(tile: &tr_core::Tile) -> Option<u16> {
    if !tile.active() {
        return None;
    }
    match tile.kind {
        491 if tile.frame_x == 18 && tile.frame_y == 18 => Some(491),
        597 if tile.frame_x % 54 == 0 && tile.frame_y == 0 => Some(597),
        617 if tile.frame_x % 54 == 0 && tile.frame_y % 72 == 0 => Some(617),
        _ => None,
    }
}

/// `DrawTeleportationPylons` (`TileDrawing.cs:8825-8893`), one pylon.
/// `selection_mode` is 0/1/2 (`InSmartCursorHighlightArea` + actuallySelected).
/// Emits the sprites only; the dust roll (`:8855-8860`) is wired in
/// `draw_pylons_trophies_void` (`pylon_spawn_dust`).
pub(crate) fn pylon_sprites(
    world: &World,
    light_at: impl Fn(i32, i32) -> [f32; 3],
    style: &LightStyle,
    anim_time: f32,
    env: &SpecialEnv,
    sizes: &FrameSizes,
    x: i32,
    y: i32,
    selection_mode: u8,
) -> Vec<SpecialSprite> {
    let Some(tile) = world.tile(x, y).filter(|t| t.active()) else {
        return Vec::new();
    };
    // `:8837-8841`: the bottom-right cell must be active and visible.
    let Some(tile2) = world.tile(x + 1, y + 1).filter(|t| t.active()) else {
        return Vec::new();
    };
    if !is_visible(world, x + 1, y + 1, tile2, env.show_invisible) {
        return Vec::new();
    }
    let num3 = tile.frame_x as i32 / 54;
    // `TileDrawing.cs:8847`: `frameY = (Main.tileFrameCounter[597] + p.X + p.Y) % 64 / 8`;
    // the raw counter is 0..63 and p.X/p.Y are non-negative, so `rem_euclid` == C# `%`.
    let frame_y = ((env.pylon_counter as i32 + x + y).rem_euclid(64)) / 8;
    let (fw, fh) = (sizes.pylon[0], sizes.pylon[1]);
    // `value.Frame(14, 8, 3 + num3, frameY)` (`:8848`); the selection mask is
    // column 2 (`value2`, `:8849`).
    let src = [(3 + num3) as f32 * fw, frame_y as f32 * fh, fw, fh];
    let src_sel = [2.0 * fw, frame_y as f32 * fh, fw, fh];
    // `:8851-8854`: `p.ToWorldCoordinates(24, 64) + (0, -40) + (0, sin*4)`.
    let bob = (env.global_time * (std::f32::consts::PI * 2.0) / 5.0).sin();
    let base = to_world(x, y, 24.0, 64.0);
    let center = [base[0], base[1] - 40.0 + bob * 4.0];
    // `:8861-8866`: `Lighting.GetColor(p.X, p.Y)`, white when the anchor cell
    // is Glow-coated, then `Lerp(_, White, 0.8)`.
    let mut c = color_bytes(style.shade(light_at(x, y), x, y, anim_time));
    if tile2.fullbright_block() {
        c = [255, 255, 255];
    }
    let value3 = lerp_bytes(c, [255, 255, 255], 0.8);
    let mut out = Vec::with_capacity(8);
    // `:8867`: the crystal at `value3 * 0.7f`, alpha 255.
    out.push(SpecialSprite {
        pos: [center[0] - fw / 2.0, center[1] - fh / 2.0],
        size: [fw, fh],
        sheet: "Extra_181",
        src: [src[0], src[1], src[0] + fw, src[1] + fh],
        color: tint(scale_bytes([value3[0], value3[1], value3[2], 255], 0.7)),
        flip: false,
    });
    // `:8868-8873`: the glow ring — `new Color(255,255,255,0) * 0.1f * num6`
    // (two truncating byte multiplies), six copies at `2πk/6`, radius
    // `6 + bob*2`. Alpha 0 = additive in the premultiplied pipeline.
    let num6 = (env.global_time * (std::f32::consts::PI * 2.0) / 1.0).sin() * 0.2 + 0.8;
    let ring = scale_bytes(scale_bytes([255, 255, 255, 0], 0.1), num6);
    let mut k = 0.0f32;
    while k < 1.0 {
        let rv = rotation_vector(std::f32::consts::PI * 2.0 * k);
        let r = 6.0 + bob * 2.0;
        out.push(SpecialSprite {
            pos: [
                center[0] + rv[0] * r - fw / 2.0,
                center[1] + rv[1] * r - fh / 2.0,
            ],
            size: [fw, fh],
            sheet: "Extra_181",
            src: [src[0], src[1], src[0] + fw, src[1] + fh],
            color: tint(ring),
            flip: false,
        });
        k += 1.0 / 6.0;
    }
    // `:8874-8891`: the smart-cursor selection glow (`value2`, column 2).
    if selection_mode != 0 {
        let avg = (value3[0] as i32 + value3[1] as i32 + value3[2] as i32) / 3;
        if avg > 10 {
            out.push(SpecialSprite {
                pos: [center[0] - fw / 2.0, center[1] - fh / 2.0],
                size: [fw, fh],
                sheet: "Extra_181",
                src: [src_sel[0], src_sel[1], src_sel[0] + fw, src_sel[1] + fh],
                color: selection_glow_color(selection_mode == 2, avg),
                flip: false,
            });
        }
    }
    out
}

/// `DrawMasterTrophies` (`TileDrawing.cs:8781-8823`), one trophy.
pub(crate) fn trophy_sprites(
    world: &World,
    light_at: impl Fn(i32, i32) -> [f32; 3],
    style: &LightStyle,
    anim_time: f32,
    env: &SpecialEnv,
    sizes: &FrameSizes,
    x: i32,
    y: i32,
) -> Vec<SpecialSprite> {
    let Some(tile) = world.tile(x, y).filter(|t| t.active()) else {
        return Vec::new();
    };
    let Some(tile2) = world.tile(x + 1, y + 1).filter(|t| t.active()) else {
        return Vec::new();
    };
    if !is_visible(world, x + 1, y + 1, tile2, env.show_invisible) {
        return Vec::new();
    }
    // `:8797-8801`: `frameY = tile.frameX / 54` on the 1×28 sheet; the flip
    // is `tile.frameY / 72 != 0` (the mirrored mount rows).
    let frame_y = tile.frame_x as i32 / 54;
    let flip = tile.frame_y as i32 / 72 != 0;
    let (fw, fh) = (sizes.trophy[0], sizes.trophy[1]);
    let src = [0.0, frame_y as f32 * fh, fw, (frame_y as f32 + 1.0) * fh];
    // `:8803-8805`: the same `(24, 64) + (0, -40) + (0, sin*4)` anchor.
    let bob = (env.global_time * (std::f32::consts::PI * 2.0) / 5.0).sin();
    let base = to_world(x, y, 24.0, 64.0);
    let center = [base[0], base[1] - 40.0 + bob * 4.0];
    // `:8806-8810`: the tile light, white under a Glow-coated anchor.
    let mut c = color_bytes(style.shade(light_at(x, y), x, y, anim_time));
    if tile2.fullbright_block() {
        c = [255, 255, 255];
    }
    let mut out = Vec::with_capacity(7);
    out.push(SpecialSprite {
        pos: [center[0] - fw / 2.0, center[1] - fh / 2.0],
        size: [fw, fh],
        sheet: "Extra_198",
        src,
        color: tint([c[0], c[1], c[2], 255]),
        flip,
    });
    // `:8813-8820`: the ring — `color2.A = 0; color2 * 0.1f * num4`, six
    // copies at radius `6 + bob*2`. Unlike the pylon's fixed white, the
    // trophy ring carries the tile light colour.
    let num4 = (env.global_time * (std::f32::consts::PI * 2.0) / 2.0).sin() * 0.3 + 0.7;
    let ring = scale_bytes(scale_bytes([c[0], c[1], c[2], 0], 0.1), num4);
    let mut k = 0.0f32;
    while k < 1.0 {
        let rv = rotation_vector(std::f32::consts::PI * 2.0 * k);
        let r = 6.0 + bob * 2.0;
        out.push(SpecialSprite {
            pos: [
                center[0] + rv[0] * r - fw / 2.0,
                center[1] + rv[1] * r - fh / 2.0,
            ],
            size: [fw, fh],
            sheet: "Extra_198",
            src,
            color: tint(ring),
            flip,
        });
        k += 1.0 / 6.0;
    }
    out
}

/// `VoidLensHelper.DrawToDrawData` (`VoidLensHelper.cs:77-107`), one lens.
/// The tile pass builds the helper with `opacity = 1f`
/// (`TileDrawing.cs:8903`); the dust/`AddLight` half of `Update`
/// (`:34-38`) is wired in `draw_pylons_trophies_void` (`void_lens_light`
/// + `void_lens_dust`), not here.
pub(crate) fn void_lens_sprites(
    light_at: impl Fn(i32, i32) -> [f32; 3],
    style: &LightStyle,
    anim_time: f32,
    env: &SpecialEnv,
    sizes: &FrameSizes,
    x: i32,
    y: i32,
    selection_mode: u8,
) -> Vec<SpecialSprite> {
    // `VoidLensHelper.cs:26-32`: `p.ToWorldCoordinates()` (the 8,8 default),
    // `Y -= 2`, frame `(int)(((float)tileFrameCounter[491] + X + Y) % 40f) / 5`.
    let center = to_world(x, y, 8.0, 8.0 - 2.0);
    let frame = (((env.lens_counter as f32 + center[0] + center[1]) % 40.0) as i32) / 5;
    void_lens_sprites_at(
        light_at,
        style,
        anim_time,
        env.global_time,
        sizes.lens,
        center,
        frame,
        1.0,
        selection_mode,
    )
}

/// W4-g56 — the projectile-side `VoidLensHelper(Projectile)` ctor
/// (`VoidLensHelper.cs:19-24`): position = `proj.Center`, opacity =
/// `proj.Opacity`, frame = `proj.frame` (AI_154's 5-tick machine), drawn by
/// `Main.DrawProjDirect`'s type-734 arm (`Main.cs:28628-28641`). Shares the
/// tile lens's `DrawToDrawData` body 1:1 — only the ctor inputs differ.
pub(crate) fn void_lens_projectile_sprites(
    light_at: impl Fn(i32, i32) -> [f32; 3],
    style: &LightStyle,
    anim_time: f32,
    global_time: f32,
    lens_frame_size: [f32; 2],
    center: [f32; 2],
    frame: i32,
    opacity: f32,
    selection_mode: u8,
) -> Vec<SpecialSprite> {
    void_lens_sprites_at(
        light_at,
        style,
        anim_time,
        global_time,
        lens_frame_size,
        center,
        frame,
        opacity,
        selection_mode,
    )
}

/// The shared `DrawToDrawData` body (`VoidLensHelper.cs:77-107`) both ctors
/// feed: the base sprite, the 3-copy purple ring at the 0.34f cadence and
/// the `Extra_93` selection glow.
#[allow(clippy::too_many_arguments)]
fn void_lens_sprites_at(
    light_at: impl Fn(i32, i32) -> [f32; 3],
    style: &LightStyle,
    anim_time: f32,
    global_time: f32,
    lens_frame_size: [f32; 2],
    center: [f32; 2],
    frame: i32,
    opacity: f32,
    selection_mode: u8,
) -> Vec<SpecialSprite> {
    let (fw, fh) = (lens_frame_size[0], lens_frame_size[1]);
    let src = [0.0, frame as f32 * fh, fw, (frame as f32 + 1.0) * fh];
    // `:82-83`: `Lerp(GetColor(position.ToTileCoordinates()), White, 0.5)`,
    // `*= opacity`. `ToTileCoordinates` is `(int)v >> 4` (`Utils.cs`).
    let (tx, ty) = ((center[0] as i32) >> 4, (center[1] as i32) >> 4);
    let c = color_bytes(style.shade(light_at(tx, ty), tx, ty, anim_time));
    let color = scale_bytes(
        {
            let l = lerp_bytes(c, [255, 255, 255], 0.5);
            [l[0], l[1], l[2], 255]
        },
        opacity,
    );
    let mut out = Vec::with_capacity(5);
    out.push(SpecialSprite {
        pos: [center[0] - fw / 2.0, center[1] - fh / 2.0],
        size: [fw, fh],
        sheet: "Projectile_734",
        src,
        color: tint(color),
        flip: false,
    });
    // `:87-96`: the purple ring — `for (num = 0; num < 1; num += 0.34f)`
    // (three copies at f32 cadence), scale 1.1, colour
    // `(127, 50, 127, 0) * opacity * (x*0.1 + 0.3)` where
    // `x = cos(GlobalTimeWrappedHourly / 5 * 2π)`; the offset vector rotates
    // at `(t/5 + num) * 2π` with radius `x + 2`.
    let x = (global_time / 5.0 * (std::f32::consts::PI * 2.0)).cos();
    let mut num = 0.0f32;
    while num < 1.0 {
        let ring = scale_bytes(scale_bytes([127, 50, 127, 0], opacity), x * 0.1 + 0.3);
        let rv = rotation_vector((global_time / 5.0 + num) * (std::f32::consts::PI * 2.0));
        let r = x * 1.0 + 2.0;
        let (sw, sh) = (fw * 1.1, fh * 1.1);
        out.push(SpecialSprite {
            pos: [
                center[0] + rv[0] * r - sw / 2.0,
                center[1] + rv[1] * r - sh / 2.0,
            ],
            size: [sw, sh],
            sheet: "Projectile_734",
            src,
            color: tint(ring),
            flip: false,
        });
        num += 0.34;
    }
    // `:97-106`: the selection glow on `Extra_93` (the highlight mask).
    if selection_mode != 0 {
        let avg = (color[0] as i32 + color[1] as i32 + color[2] as i32) / 3;
        if avg > 10 {
            out.push(SpecialSprite {
                pos: [center[0] - fw / 2.0, center[1] - fh / 2.0],
                size: [fw, fh],
                sheet: "Extra_93",
                src,
                color: selection_glow_color(selection_mode == 2, avg),
                flip: false,
            });
        }
    }
    out
}

/// W4-g56 — the projectile-side `VoidLensHelper(Projectile)` ctor
/// (`VoidLensHelper.cs:19-24`): position = `proj.Center`, opacity =
/// `proj.Opacity`, frame = `proj.frame` (AI_154's 5-tick machine), drawn by
/// `Main.DrawProjDirect`'s type-734 arm (`Main.cs:28628-28641`). Shares the
/// tile lens's `DrawToDrawData` body 1:1 — only the ctor inputs differ.
/// The pass runs inside the projectile draw loop (the C# draws the lens
/// inline with the projectiles, `Main.cs:28628-28641`), pushing into the
/// screen-space `push_ui_*` range so the post-loop re-tag moves the quads
/// into `fx` in projectile-slot order (same as every other projectile).
/// Returns the quad count.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_void_lens_projectile(
    r: &mut SpriteRenderer,
    light: &tr_core::lighting::LightMap,
    style: &LightStyle,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    anim_time: f32,
    global_time: f32,
    center: [f32; 2],
    frame: i32,
    opacity: f32,
    selection_mode: u8,
) -> u32 {
    // `Utils.Frame`'s integer divide off the packed sheet (the tile pass's
    // `sheet_px` shape).
    let Some(uv) = r.sheets.get("Projectile_734").copied() else {
        return 0;
    };
    let sheet_w = ((uv[2] - uv[0]) * r.atlas_size.0 as f32).round();
    let sheet_h = ((uv[3] - uv[1]) * r.atlas_size.1 as f32).round();
    let lens = [sheet_w, (sheet_h as u32 / 8) as f32];
    let sprites = void_lens_projectile_sprites(
        |lx, ly| light.get(lx, ly),
        style,
        anim_time,
        global_time,
        lens,
        center,
        frame,
        opacity,
        selection_mode,
    );
    let mut quads = 0u32;
    for s in sprites {
        let Some(uv) = r.uv(
            s.sheet,
            s.src[0],
            s.src[1],
            s.src[2] - s.src[0],
            s.src[3] - s.src[1],
        ) else {
            continue;
        };
        r.push_ui_sprite_rot(
            [
                (s.pos[0] - camera.x) * zoom + screen.x * 0.5,
                (s.pos[1] - camera.y) * zoom + screen.y * 0.5,
            ],
            [s.size[0] * zoom, s.size[1] * zoom],
            uv,
            s.color,
            0.0,
        );
        quads += 1;
    }
    quads
}

/// The `VoidLensHelper.Update` light half (`VoidLensHelper.cs:34-38`):
/// `Lighting.AddLight(position, 0.4f, 0.2f, 0.9f)` — the Vector2 overload
/// tiles by `(int)(v / 16f)` (`Lighting.cs:140-143`).
pub(crate) fn void_lens_light(x: i32, y: i32) -> (i32, i32, [f32; 3]) {
    let center = to_world(x, y, 8.0, 6.0);
    (
        (center[0] / TILE_PX) as i32,
        (center[1] / TILE_PX) as i32,
        [0.4, 0.2, 0.9],
    )
}

/// W4-f6 wiring — the pylon crystal's dust box (`TileDrawing.cs:8843-8860`):
/// the same visibility gate + bobbing anchor `pylon_sprites` uses, returning
/// `(tileStyle, dustBox.TopLeft(), Width, Height)` for
/// `Utils.CenteredRectangle(vector2, rectangle.Size())` (`:8858`). `None`
/// when the pylon is invisible (the C# `continue`s before the dust gate).
fn pylon_dust_box(
    world: &World,
    env: &SpecialEnv,
    sizes: &FrameSizes,
    x: i32,
    y: i32,
) -> Option<(i32, Vec2, i32, i32)> {
    let tile = world.tile(x, y).filter(|t| t.active())?;
    let tile2 = world.tile(x + 1, y + 1).filter(|t| t.active())?;
    if !is_visible(world, x + 1, y + 1, tile2, env.show_invisible) {
        return None;
    }
    let style = tile.frame_x as i32 / 54; // `:8843` — num3
    let (fw, fh) = (sizes.pylon[0], sizes.pylon[1]);
    // `:8852-8854` — the bobbing crystal anchor.
    let bob = (env.global_time * (std::f32::consts::PI * 2.0) / 5.0).sin();
    let base = to_world(x, y, 24.0, 64.0);
    let center = Vec2::new(base[0], base[1] - 40.0 + bob * 4.0);
    // `Utils.CenteredRectangle` (`Utils.cs:961-964`): the truncating ints.
    let top_left = Vec2::new(
        (center.x - fw / 2.0) as i32 as f32,
        (center.y - fh / 2.0) as i32 as f32,
    );
    Some((style, top_left, fw as i32, fh as i32))
}

/// Cached row-major scan of the view rect's special anchor cells
/// (`TileDrawing.cs:509-522` registers void lenses 491 / pylons 597 /
/// master trophies 617 into `_specialPositions[6]/[8]/[9]` during the Draw
/// pass; `PostDrawTiles` `:428-430` drains them). The port's tile pass is
/// fused, so this hook rescans only when the view rect, the world size or
/// `world.revision` changes instead of walking every screen tile every frame.
/// A05 C0459.
#[derive(Default)]
struct SpecialCells {
    key: Option<(u64, i32, i32, i32, i32, i32, i32)>,
    lens: Vec<(i32, i32)>,
    pylon: Vec<(i32, i32)>,
    trophy: Vec<(i32, i32)>,
}

impl SpecialCells {
    /// Rescan only on a cache miss; `lens/pylon/trophy` keep their order and
    /// capacity. Returns `true` when the scan ran.
    fn scan(&mut self, world: &World, x0: i32, x1: i32, y0: i32, y1: i32) -> bool {
        let key = (
            world.revision,
            world.width as i32,
            world.height as i32,
            x0,
            x1,
            y0,
            y1,
        );
        if self.key == Some(key) {
            return false;
        }
        self.lens.clear();
        self.pylon.clear();
        self.trophy.clear();
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let Some(tile) = world.tile(tx, ty) else {
                    continue;
                };
                match special_kind(tile) {
                    Some(491) => self.lens.push((tx, ty)),
                    Some(597) => self.pylon.push((tx, ty)),
                    Some(617) => self.trophy.push((tx, ty)),
                    _ => {}
                }
            }
        }
        self.key = Some(key);
        true
    }
}

thread_local! {
    static SPECIAL_CELLS: std::cell::RefCell<SpecialCells> =
        std::cell::RefCell::new(SpecialCells::default());
}

/// The pass hook: scan the view rect (the `draw_tiles`/`draw_wires` shape),
/// collect the three families in row-major order per family (the
/// `_specialsCount[6]/[8]/[9]` fill order) and draw them in the C# order —
/// void lenses, pylons, trophies (`PostDrawTiles`, `TileDrawing.cs:428-430`) —
/// pushing into the always-rebuilt world-effect range (screen space, like the
/// leaf gores) so the G6-cached world range is untouched. Returns the quad count.
///
/// W4-f6 wiring: the dust rolls now fire — the pylon crystal's
/// `_rand.Next(4)`/`Next(10)` gates (`TileDrawing.cs:8855-8860`, site 390)
/// on the PRIVATE `tile_rand` stream, the void lens's `SpawnVoidLensDust`
/// (`VoidLensHelper.cs:40-75`, sites 48/63) on the bare `Main.rand`
/// (`global_rand`). The void-lens `Update` gates on `!game_paused`
/// (`TileDrawing.cs:8904`); the pylon dust gates on `emit_effects`, the
/// `_isActiveAndNotPaused` = `!WorldUpdateStepper.DrawnThisUpdate` flag
/// (`FocusHelper.cs:27`, `TileDrawing.cs:474,8856`). `dust`/`ctx` are the
/// pool + spawn context. `area` is the smart-interact highlight state — the
/// pylon/void-lens selection glow reads `selection_mode` off it
/// (`TileDrawing.cs:8874-8891` / `:8908-8916`), the W4-g86
/// `selection_mode = 0` follow-up.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_pylons_trophies_void(
    r: &mut SpriteRenderer,
    world: &World,
    light: &tr_core::lighting::LightMap,
    style: &LightStyle,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    anim_time: f32,
    env: &SpecialEnv,
    game_paused: bool,
    emit_effects: bool,
    entity_lights: &mut crate::entity_lights::EntityLights,
    tile_rand: &mut tr_core::UnifiedRandom,
    global_rand: &mut tr_core::UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    area: &crate::render::tile_outlines::HighlightArea<'_>,
) -> u32 {
    // The sheet frame sizes from the atlas (`Utils.Frame`'s integer divide).
    let sheet_px = |name: &str| -> Option<[f32; 2]> {
        let uv = r.sheets.get(name)?;
        Some([
            ((uv[2] - uv[0]) * r.atlas_size.0 as f32).round(),
            ((uv[3] - uv[1]) * r.atlas_size.1 as f32).round(),
        ])
    };
    // R-39: one missing sheet must not disable the other two families; the
    // fallback sizes keep the scan running and the missing sheet's UV lookup
    // drops only its own sprites.
    let pylon_sheet = sheet_px("Extra_181").unwrap_or([54.0 * 14.0, 62.0 * 8.0]);
    let trophy_sheet = sheet_px("Extra_198").unwrap_or([54.0, 70.0 * 28.0]);
    let lens_sheet = sheet_px("Projectile_734").unwrap_or([40.0, 40.0 * 8.0]);
    let sizes = FrameSizes {
        pylon: [
            (pylon_sheet[0] as u32 / 14) as f32,
            (pylon_sheet[1] as u32 / 8) as f32,
        ],
        trophy: [trophy_sheet[0], (trophy_sheet[1] as u32 / 28) as f32],
        lens: [lens_sheet[0], (lens_sheet[1] as u32 / 8) as f32],
    };
    // R-35(a): `GetScreenDrawArea(!Main.drawToScreen, ...)` (`TileDrawing.cs:501`,
    // `:6672-6680`) + the Draw loop's `lastTileY + 4` padding (`:509`). The
    // 192 px offscreen pad is off in Retro/Trippy at zoom <= 1 (`Main.drawToScreen
    // = Lighting.UpdateEveryFrame`, `Main.cs:63436-63443`, A07-0118: zoom > 1
    // requires render targets), the same predicate the tile pass uses.
    let draw_to_screen = crate::render::tiles::draw_to_screen_for(style.mode, zoom);
    let area_rect = crate::render::tile_pass::get_screen_draw_area(
        !draw_to_screen,
        // B01: the view top-left (`Main.Camera.ScaledPosition`), not the centre.
        crate::render::tile_pass::screen_draw_origin(
            [camera.x, camera.y],
            zoom,
            [screen.x, screen.y],
        ),
        [screen.x / zoom, screen.y / zoom],
        192,
        world.width as i32,
        world.height as i32,
        false,
        false,
    );
    let (lx0, lx1, ly0, ly1) = crate::render::tile_pass::draw_loop_bounds(&area_rect);
    let x0 = lx0.clamp(0, world.width - 1);
    let x1 = (lx1 - 1).clamp(0, world.width - 1);
    let y0 = ly0.clamp(0, world.height - 1);
    let y1 = (ly1 - 1).clamp(0, world.height - 1);

    // The C# fills `_specialPositions[6]/[8]/[9]` during the tile scan, then
    // `PostDrawTiles` draws the families in order: all void lenses, all pylons,
    // all trophies (`TileDrawing.cs:428-430`). Collect each family in the same
    // row-major scan order first, so the family-major draw order matches while
    // the dust side effects also run per family (the C# order). The row-major
    // scan is cached by (view rect, world.revision); a steady view takes the
    // buffers out and returns them at the end, so no per-frame rescan or
    // allocation happens (A05 C0459).
    let (lens_cells, pylon_cells, trophy_cells) = SPECIAL_CELLS.with(|c| {
        let mut c = c.borrow_mut();
        c.scan(world, x0, x1, y0, y1);
        (
            std::mem::take(&mut c.lens),
            std::mem::take(&mut c.pylon),
            std::mem::take(&mut c.trophy),
        )
    });

    let mut sprites = Vec::new();
    // `DrawVoidLenses` (`TileDrawing.cs:8895-8923`).
    for &(tx, ty) in &lens_cells {
        // `TileDrawing.cs:8904-8907`: `Update` (the light half +
        // `SpawnVoidLensDust`) runs only when `!Main.gamePaused`;
        // the source lands in the current list and the engine
        // reads it one frame late, exactly like the item/NPC feeds.
        if !game_paused {
            let (lx, ly, rgb) = void_lens_light(tx, ty);
            entity_lights.add(lx, ly, rgb);
            // W4-f6 wiring — `VoidLensHelper.Update` →
            // `SpawnVoidLensDust` (`VoidLensHelper.cs:34-38`,
            // sites 48/63) on the bare `Main.rand`. The position
            // is `p.ToWorldCoordinates()` with `Y -= 2`
            // (`:26-32`), the same anchor `void_lens_light` uses.
            let center = to_world(tx, ty, 8.0, 8.0 - 2.0);
            crate::world_dust::void_lens_dust(
                Vec2::new(center[0], center[1]),
                global_rand,
                dust,
                ctx,
                world,
            );
        }
        sprites.extend(void_lens_sprites(
            |lx, ly| light.get(lx, ly),
            style,
            anim_time,
            env,
            &sizes,
            tx,
            ty,
            crate::render::tile_outlines::selection_mode(area, tx, ty),
        ));
    }
    // `DrawTeleportationPylons` (`TileDrawing.cs:8825-8893`).
    for &(tx, ty) in &pylon_cells {
        // W4-f6 wiring — the pylon crystal's dust gate
        // (`TileDrawing.cs:8855-8860`, site 390): `_rand.Next(4)`
        // draws EVERY visible pylon, then `(_isActiveAndNotPaused &
        // flag) && _rand.Next(10)` (the second draws only when the
        // world updated this frame AND the first draw passed). The box
        // is the centered crystal rect at the bobbing anchor.
        let pylon_dust = pylon_dust_box(world, env, &sizes, tx, ty);
        if let Some((style_id, top_left, w, h)) = pylon_dust {
            let flag = tile_rand.next_max(4) == 0; // `:8855`
            if emit_effects && flag && tile_rand.next_max(10) == 0 {
                crate::world_dust::pylon_spawn_dust(
                    style_id, top_left, w, h, global_rand, dust, ctx, world,
                );
            }
        }
        sprites.extend(pylon_sprites(
            world,
            |lx, ly| light.get(lx, ly),
            style,
            anim_time,
            env,
            &sizes,
            tx,
            ty,
            crate::render::tile_outlines::selection_mode(area, tx, ty),
        ));
    }
    // `DrawMasterTrophies` (`TileDrawing.cs:8781-8823`).
    for &(tx, ty) in &trophy_cells {
        sprites.extend(trophy_sprites(
            world,
            |lx, ly| light.get(lx, ly),
            style,
            anim_time,
            env,
            &sizes,
            tx,
            ty,
        ));
    }
    // Return the scan buffers to the cache (capacity preserved, no per-frame
    // allocation on a steady view).
    SPECIAL_CELLS.with(|c| {
        let mut c = c.borrow_mut();
        c.lens = lens_cells;
        c.pylon = pylon_cells;
        c.trophy = trophy_cells;
    });
    let mut quads = 0u32;
    for s in sprites {
        let Some(uv) = r.uv(
            s.sheet,
            s.src[0],
            s.src[1],
            s.src[2] - s.src[0],
            s.src[3] - s.src[1],
        ) else {
            continue;
        };
        let uv = crate::render::player_layers::flip_uv(uv, s.flip);
        r.push_fx_sprite_rot(
            [
                (s.pos[0] - camera.x) * zoom + screen.x * 0.5,
                (s.pos[1] - camera.y) * zoom + screen.y * 0.5,
            ],
            [s.size[0] * zoom, s.size[1] * zoom],
            uv,
            s.color,
            0.0,
        );
        quads += 1;
    }
    quads
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::FLAG_ACTIVE;

    const SIZES: FrameSizes = FrameSizes {
        pylon: [54.0, 62.0],
        trophy: [54.0, 70.0],
        lens: [40.0, 40.0],
    };

    fn env() -> SpecialEnv {
        SpecialEnv {
            global_time: 0.0,
            pylon_counter: 0,
            lens_counter: 0,
            show_invisible: false,
        }
    }

    fn style() -> LightStyle {
        // A pass-through style: brightness 1, no quantisation — the tests pin
        // the C# colour math, not the light-style transform.
        let mut s = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        s.brightness = 1.0;
        s
    }

    fn world_with(kind: u16, fx: i16, fy: i16) -> World {
        let mut w = World::new("test".into(), 64, 64);
        // The 3x4 object's cells: the anchor (10,10) plus the bottom-right
        // (11,11) the visibility gate reads.
        for (x, y) in [(10, 10), (11, 11)] {
            let t = w.tile_mut(x, y).unwrap();
            t.kind = kind;
            t.frame_x = fx;
            t.frame_y = fy;
            t.flags = FLAG_ACTIVE;
        }
        w
    }

    fn white_light(_: i32, _: i32) -> [f32; 3] {
        [1.0, 1.0, 1.0]
    }

    /// `TileDrawing.cs:700-717`: the classification gates.
    #[test]
    fn s1_g_1d_the_classification_gates_match_the_switch() {
        let mut t = tr_core::Tile {
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        t.kind = 597;
        t.frame_x = 54;
        t.frame_y = 0;
        assert_eq!(special_kind(&t), Some(597));
        t.frame_y = 18; // off the (0,0) row: no special point
        assert_eq!(special_kind(&t), None);
        t.kind = 617;
        t.frame_x = 108;
        t.frame_y = 72;
        assert_eq!(special_kind(&t), Some(617));
        t.frame_y = 36;
        assert_eq!(special_kind(&t), None);
        t.kind = 491;
        t.frame_x = 18;
        t.frame_y = 18;
        assert_eq!(special_kind(&t), Some(491));
        t.frame_x = 0;
        assert_eq!(special_kind(&t), None);
        t.flags = 0; // inactive tiles never collect
        t.frame_x = 18;
        assert_eq!(special_kind(&t), None);
    }

    /// `DrawTeleportationPylons` (`TileDrawing.cs:8825-8893`): the frame
    /// column/row, the bob anchor, the 0.8-white lerp × 0.7 tint and the
    /// six-copy additive ring.
    #[test]
    fn s1_g_1d_the_pylon_crystal_bobs_and_rings_six_copies() {
        let w = world_with(597, 54, 0); // style 1 -> column 3+1
        let mut e = env();
        e.pylon_counter = 9; // (9 + 10 + 10) % 64 / 8 = 29/8 = 3
        let s = pylon_sprites(&w, white_light, &style(), 0.0, &e, &SIZES, 10, 10, 0);
        assert_eq!(s.len(), 7, "one crystal + six ring copies");
        let crystal = &s[0];
        assert_eq!(crystal.sheet, "Extra_181");
        // Frame(14, 8, 4, 3): x = 4*54, y = 3*62.
        assert_eq!(crystal.src, [216.0, 186.0, 270.0, 248.0]);
        // sin(0) = 0: centre = (10*16+24, 10*16+64-40) = (184, 184).
        assert_eq!(crystal.pos, [184.0 - 27.0, 184.0 - 31.0]);
        // White light: Lerp(255,255,0.8) = 255, *0.7 -> (int)178.5 = 178.
        // XNA's `Color operator*(float)` scales the alpha too: A 255 -> 178.
        assert_eq!(
            crystal.color,
            [178.0 / 255.0, 178.0 / 255.0, 178.0 / 255.0, 178.0 / 255.0]
        );
        // The ring: 255*0.1 = 25 (truncated), *num6 = 0.8 -> 20, alpha 0.
        for ring in &s[1..] {
            assert_eq!(ring.color, [20.0 / 255.0, 20.0 / 255.0, 20.0 / 255.0, 0.0]);
        }
        // Copy k=0 sits at angle 0, radius 6 + sin(0)*2 = 6 to the right.
        assert_eq!(s[1].pos, [crystal.pos[0] + 6.0, crystal.pos[1]]);
        // The bob: at t = 1.25s the 5s sine is sin(π/2) = 1 -> +4px down.
        e.global_time = 1.25;
        let s2 = pylon_sprites(&w, white_light, &style(), 0.0, &e, &SIZES, 10, 10, 0);
        assert_eq!(s2[0].pos[1], crystal.pos[1] + 4.0);
        // ...and the ring radius grows to 6 + 2 = 8.
        assert_eq!(s2[1].pos[0], s2[0].pos[0] + 8.0);
    }

    /// `TileDrawing.cs:8833-8841` + `IsVisible`: an inactive or Echo-coated
    /// anchor cell hides the crystal; the selection glow uses column 2 and the
    /// `Colors.GetSelectionGlowColor` thirds.
    #[test]
    fn s1_g_1d_the_pylon_gates_on_the_anchor_cell_and_selection() {
        let mut w = world_with(597, 0, 0);
        let mut e = env();
        // (44 + 10 + 10) % 64 = 0 -> frame row 0.
        e.pylon_counter = 44;
        // Echo coating on (11,11) hides the pylon...
        w.set_invisible_block(11, 11, true);
        assert!(pylon_sprites(&w, white_light, &style(), 0.0, &e, &SIZES, 10, 10, 0).is_empty());
        // ...unless sight is granted.
        let mut e2 = env();
        e2.show_invisible = true;
        assert_eq!(
            pylon_sprites(&w, white_light, &style(), 0.0, &e2, &SIZES, 10, 10, 0).len(),
            7
        );
        w.set_invisible_block(11, 11, false);
        // Selection mode 2 appends the column-2 mask with the selected tint:
        // avg = 255 -> (255, 255, 85, 255).
        let s = pylon_sprites(&w, white_light, &style(), 0.0, &e, &SIZES, 10, 10, 2);
        assert_eq!(s.len(), 8);
        let sel = s.last().unwrap();
        assert_eq!(sel.src, [108.0, 0.0, 162.0, 62.0]);
        assert_eq!(sel.color, [1.0, 1.0, 85.0 / 255.0, 1.0]);
        // Mode 1 halves the rgb: (127, 127, 127, 255).
        let s1 = pylon_sprites(&w, white_light, &style(), 0.0, &e, &SIZES, 10, 10, 1);
        assert_eq!(
            s1.last().unwrap().color,
            [127.0 / 255.0, 127.0 / 255.0, 127.0 / 255.0, 1.0]
        );
        // An inactive anchor cell hides everything.
        w.tile_mut(11, 11).unwrap().flags = 0;
        assert!(pylon_sprites(&w, white_light, &style(), 0.0, &e, &SIZES, 10, 10, 2).is_empty());
    }

    /// `DrawMasterTrophies` (`TileDrawing.cs:8781-8823`): the 1×28 row, the
    /// `frameY / 72` mirror flip, the light-tinted ring (not the pylon's
    /// fixed white) and the Glow-coating white override.
    #[test]
    fn s1_g_1d_the_trophy_row_flips_and_rings_in_the_tile_light() {
        let mut w = world_with(617, 108, 72); // row 2, mirrored
        let e = env();
        let dim = |_: i32, _: i32| [0.5f32, 0.25, 0.0];
        let s = trophy_sprites(&w, dim, &style(), 0.0, &e, &SIZES, 10, 10);
        assert_eq!(s.len(), 7);
        assert_eq!(s[0].sheet, "Extra_198");
        assert_eq!(s[0].src, [0.0, 140.0, 54.0, 210.0]);
        assert!(s[0].flip, "frameY 72 / 72 = 1 -> FlipHorizontally");
        // (int)(0.5*255) = 127, (int)(0.25*255) = 63.
        assert_eq!(s[0].color, [127.0 / 255.0, 63.0 / 255.0, 0.0, 1.0]);
        // Ring: 127*0.1 = 12, 63*0.1 = 6; num4 at t=0 is 0.7 ->
        // (int)(12*0.7) = 8, (int)(6*0.7) = 4; alpha stays 0.
        assert_eq!(s[1].color, [8.0 / 255.0, 4.0 / 255.0, 0.0, 0.0]);
        // The Glow-coated anchor paints white (base and ring).
        w.tile_mut(11, 11).unwrap().flags |= tr_core::tile::FLAG_FULLBRIGHT;
        let s2 = trophy_sprites(&w, dim, &style(), 0.0, &e, &SIZES, 10, 10);
        assert_eq!(s2[0].color, [1.0, 1.0, 1.0, 1.0]);
        // White ring: 255*0.1 = 25, *num4 (0.7) = (int)17.5 = 17.
        assert_eq!(s2[1].color, [17.0 / 255.0, 17.0 / 255.0, 17.0 / 255.0, 0.0]);
        // frameY 0 does not flip.
        w.tile_mut(10, 10).unwrap().frame_y = 0;
        let s3 = trophy_sprites(&w, dim, &style(), 0.0, &e, &SIZES, 10, 10);
        assert!(!s3[0].flip);
    }

    /// `VoidLensHelper` (`VoidLensHelper.cs:26-32`, `:77-96`): the -2px
    /// anchor, the float-mod frame, the 0.5-white lerp and the THREE-copy
    /// 1.1-scale purple ring at the 0.34f cadence.
    #[test]
    fn s1_g_1d_the_void_lens_frames_and_rings_three_copies() {
        let e = env();
        // centre = (10*16+8, 10*16+8-2) = (168, 166); (0+168+166)%40 = 334%40
        // = 14 -> frame 14/5 = 2.
        let s = void_lens_sprites(white_light, &style(), 0.0, &e, &SIZES, 10, 10, 0);
        assert_eq!(s.len(), 4, "one lens + three ring copies (0, .34, .68)");
        assert_eq!(s[0].sheet, "Projectile_734");
        assert_eq!(s[0].src, [0.0, 80.0, 40.0, 120.0]);
        assert_eq!(s[0].pos, [168.0 - 20.0, 166.0 - 20.0]);
        // White light: Lerp(255,255,0.5) = 255, *1f keeps 255.
        assert_eq!(s[0].color, [1.0, 1.0, 1.0, 1.0]);
        // t=0: x = cos(0) = 1 -> ring scale (1*0.1+0.3) = 0.4:
        // (int)(127*0.4) = 50, (int)(50*0.4) = 20, alpha 0.
        assert_eq!(s[1].color, [50.0 / 255.0, 20.0 / 255.0, 50.0 / 255.0, 0.0]);
        // Scale 1.1 and radius x+2 = 3 at angle 0.
        assert_eq!(s[1].size, [44.0, 44.0]);
        assert_eq!(s[1].pos, [168.0 + 3.0 - 22.0, 166.0 - 22.0]);
        // The counter rides the frame: (26+334)%40 = 0 -> frame 0.
        let mut e2 = env();
        e2.lens_counter = 26;
        let s2 = void_lens_sprites(white_light, &style(), 0.0, &e2, &SIZES, 10, 10, 0);
        assert_eq!(s2[0].src, [0.0, 0.0, 40.0, 40.0]);
        // Selection mode 1 appends the Extra_93 mask, avg 255 -> halves.
        let s3 = void_lens_sprites(white_light, &style(), 0.0, &e, &SIZES, 10, 10, 1);
        assert_eq!(s3.len(), 5);
        assert_eq!(s3[4].sheet, "Extra_93");
        assert_eq!(
            s3[4].color,
            [127.0 / 255.0, 127.0 / 255.0, 127.0 / 255.0, 1.0]
        );
    }

    /// `Main.tileFrameCounter[597]` wraps at 64 (`Main.cs:19564-19567`) and
    /// `[491]` wraps at 40 (`Main.cs:19507-19510`); the raw counters are what
    /// `TileDrawing.cs:8847` (`(tileFrameCounter[597] + p.X + p.Y) % 64 / 8`)
    /// and `VoidLensHelper.cs:31`
    /// (`(int)(((float)tileFrameCounter[491] + X + Y) % 40f) / 5`) read.
    /// Pins the top of each wrap range (63 / 39) — the values the ported
    /// `TileAnimator::tile_frame_counter` feeds `SpecialEnv` with.
    #[test]
    fn s1_g_1d_the_raw_frame_counters_span_the_csharp_wrap_ranges() {
        let mut e = env();
        // Pylon: (63 + 10 + 10) % 64 = 19 -> frame row 19 / 8 = 2 -> y = 124.
        e.pylon_counter = 63;
        let w = world_with(597, 0, 0);
        let p = pylon_sprites(&w, white_light, &style(), 0.0, &e, &SIZES, 10, 10, 0);
        assert_eq!(p[0].src, [162.0, 124.0, 216.0, 186.0]);
        // Lens: (39 + 168 + 166) % 40 = 13 -> frame 13 / 5 = 2 -> y = 80.
        e.lens_counter = 39;
        let l = void_lens_sprites(white_light, &style(), 0.0, &e, &SIZES, 10, 10, 0);
        assert_eq!(l[0].src, [0.0, 80.0, 40.0, 120.0]);
    }

    /// `VoidLensHelper.Update` (`:34-38`): the light source tiles by
    /// `(int)(v/16)` and carries the fixed purple.
    #[test]
    fn s1_g_1d_the_void_lens_lights_its_tile() {
        assert_eq!(void_lens_light(10, 10), (10, 10, [0.4, 0.2, 0.9]));
        // The -2px nudge never crosses a tile boundary at the 8,8 anchor.
        assert_eq!(void_lens_light(0, 0), (0, 0, [0.4, 0.2, 0.9]));
    }

    /// `Colors.GetSelectionGlowColor` (`Colors.cs:127-130`): integer halves and
    /// thirds, alpha = the average.
    #[test]
    fn s1_g_1d_the_selection_glow_uses_integer_division() {
        let c = selection_glow_color(false, 101);
        assert_eq!(c, [50.0 / 255.0, 50.0 / 255.0, 50.0 / 255.0, 101.0 / 255.0]);
        let c2 = selection_glow_color(true, 101);
        assert_eq!(
            c2,
            [101.0 / 255.0, 101.0 / 255.0, 33.0 / 255.0, 101.0 / 255.0]
        );
    }

    /// The byte helpers truncate at every step (XNA `Color` semantics), not
    /// once at the end. The discriminating case is `29 * 0.1f * 0.7f`:
    /// `(int)(29 * 0.1f) = 2`, then `(int)(2 * 0.7f) = 1`, whereas the fused
    /// `(int)(29 * 0.1f * 0.7f) = (int)2.03 = 2`. The constants used by the
    /// passes coincide under both forms: `255 * 0.1f * 0.8f` (pylon ring) is
    /// 25 -> 20 and the fused 20.4 -> 20; `127 * 0.1f * 0.7f` (trophy ring)
    /// is 12 -> 8 and the fused 8.89 -> 8; `(int)(25 * 0.7f) = (int)17.5 = 17`
    /// and the fused `(int)(255 * 0.1f * 0.7f) = (int)17.85 = 17`.
    #[test]
    fn s1_g_1d_the_byte_math_truncates_per_step() {
        assert_eq!(scale_bytes([255, 255, 255, 0], 0.1), [25, 25, 25, 0]);
        assert_eq!(scale_bytes([25, 25, 25, 0], 0.7), [17, 17, 17, 0]);
        // Per-step vs fused actually diverge at 29: the first truncation
        // (2.9 -> 2) drops the fraction that pushes the fused product to 2.
        assert_eq!(scale_bytes([29, 29, 29, 0], 0.1), [2, 2, 2, 0]);
        assert_eq!(scale_bytes([2, 2, 2, 0], 0.7), [1, 1, 1, 0]);
        assert_eq!((29u8 as f32 * 0.1 * 0.7) as u8, 2);
        assert_eq!(lerp_bytes([0, 0, 0], [255, 255, 255], 0.8), [204, 204, 204]);
        // (int)(0.8*255) = 204 exactly; a 0.5 lerp of 127 -> 191.
        assert_eq!(
            lerp_bytes([127, 127, 127], [255, 255, 255], 0.5),
            [191, 191, 191]
        );
    }

    /// W4-f6 WIRING — the pylon dust box: a visible style-1 pylon at (10,10)
    /// resolves the centered crystal rect at the bobbing anchor; the style
    /// is `frameX / 54`. An invisible pylon returns None (no gate draws).
    #[test]
    fn w4_f6_pylon_dust_box_centers_the_crystal_rect() {
        let w = world_with(597, 54, 0); // style 1 (frameX 54 / 54)
        let e = env();
        let got = pylon_dust_box(&w, &e, &SIZES, 10, 10).expect("visible pylon");
        assert_eq!(got.0, 1, "the style is frameX / 54");
        // global_time 0 -> bob 0; base = (10*16+24, 10*16+64) = (184, 224);
        // center = (184, 224-40) = (184, 184); the 54x62 rect centers there.
        assert_eq!(got.1, Vec2::new(184.0 - 27.0, 184.0 - 31.0));
        assert_eq!((got.2, got.3), (54, 62));
        // The bottom-right cell missing -> invisible -> None.
        let mut w2 = world_with(597, 54, 0);
        w2.tile_mut(11, 11).unwrap().flags = 0;
        assert!(pylon_dust_box(&w2, &e, &SIZES, 10, 10).is_none());
    }

    /// A05 C0459 — the pylon/trophy/void-lens anchor scan is cached by the
    /// view rect + `world.revision` (the `_specialPositions[6]/[8]/[9]`
    /// buckets filled during the C# tile pass): a steady view reuses the
    /// cells without a full scan, and a world edit / view move rescans in
    /// row-major order per family.
    #[test]
    fn a5_c0459_pylon_trophy_lens_scan_is_cached_by_revision_and_view() {
        let mut w = World::new("cache".into(), 64, 64);
        let put = |w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16| {
            let t = w.tile_mut(x, y).unwrap();
            t.kind = kind;
            t.frame_x = fx;
            t.frame_y = fy;
            t.flags |= FLAG_ACTIVE;
        };
        put(&mut w, 5, 5, 491, 18, 18); // void lens anchor
        put(&mut w, 10, 10, 597, 0, 0); // pylon anchor
        put(&mut w, 3, 4, 597, 54, 0); // second pylon, earlier row
        put(&mut w, 20, 20, 617, 0, 0); // trophy anchor

        let mut cache = SpecialCells::default();
        assert!(cache.scan(&w, 0, 31, 0, 31), "first scan");
        assert_eq!(cache.lens, vec![(5, 5)]);
        assert_eq!(cache.pylon, vec![(3, 4), (10, 10)], "row-major order");
        assert_eq!(cache.trophy, vec![(20, 20)]);

        // Same view + same revision → cached, no rescan.
        assert!(!cache.scan(&w, 0, 31, 0, 31), "cache hit");
        assert_eq!(cache.pylon, vec![(3, 4), (10, 10)]);

        // A tile edit (`tile_mut` bumps `World::revision`) invalidates the
        // cache: (7,7) appears between (3,4) and (10,10).
        put(&mut w, 7, 7, 597, 0, 0);
        assert!(cache.scan(&w, 0, 31, 0, 31), "revision invalidates");
        assert_eq!(cache.pylon, vec![(3, 4), (7, 7), (10, 10)]);

        // A moved/shrunk view rescans and filters to the new rect.
        assert!(cache.scan(&w, 0, 9, 0, 9), "view rect invalidates");
        assert_eq!(cache.pylon, vec![(3, 4), (7, 7)]);
        assert_eq!(cache.lens, vec![(5, 5)]);
        assert!(cache.trophy.is_empty());
    }
}
