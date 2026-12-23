//! The gore draw pass — `Main.DrawGore` (`Main.cs:22292-22326`) over the
//! S1-E-4 pool (`tr_core::gore::GorePool`), with `Gore.GetAlpha`
//! (`Gore.cs:1538-1579`) and `SpriteFrame.GetSourceRectangle`
//! (`DataStructures/SpriteFrame.cs:72-77`).
//!
//! Draw order: the C# runs `DrawItems` (`Main.cs:58621`) → `DrawRain`
//! (`:58624`) → `DrawGore` (`:58627`) → `DrawDust` (`:58629`), so the seam
//! sits between the rain and the sand/wheel dust draws in the frame pass,
//! in the same world-effect (fx) range the dust and leaf gores use.
//!
//! W4-g12 doc-sweep: `DrawGoreBehind` (`Main.cs:22261-22290`, called at
//! `:58550`/`:65142` behind the tiles, gated on `Main.drawBackGore`) is
//! PORTED as [`draw_behind`] — the drip rows outside frames 7..=9 draw
//! in the tile pass's behind-tiles slot (`tiles.rs`, before the
//! behind-tiles NPCs). The `Main.drawBackGore` static (`Main.cs:401`) is
//! carried in [`DRAW_BACK_GORE`]: the front [`draw`] re-latches it
//! (`:22295`/`:22302-22305`) and the tile pass consumes it one frame
//! later (`:65135-65139`; this frame's tile pass runs at `:64993`, before
//! this frame's `DrawGore` at `:58627`), so a row transition trails the
//! pool by one frame like the C#. The quads ride the G6-cached world
//! range, keyed by `WorldFrameKey::back_gore` (the key reads the same
//! latched predicate, so the gate rides the cache).
//!
//! Documented drops:
//! - `LoadGore` (`Main.cs:60744-60751`) is a lazy texture request; the port
//!   packs every `Gore_<id>` sheet at startup instead
//!   (`Initializers/AssetInitializer.cs:440` names them `Images/Gore_<i>`), so an
//!   absent file simply leaves that type undrawn.
//!
//! The pool/update behaviour (S1-E-4) is untouched — this module only reads
//! the slots; `DrawGore` has no kill-at-draw arm (unlike `DrawDust`).

use std::sync::atomic::{AtomicBool, Ordering};

use glam::Vec2;
use tr_core::gore::{GORE_SLOTS, Gore, GorePool, SpriteFrame};
use tr_core::lighting::{LightMap, LightStyle};
use tr_core::particles::Color;
use tr_render::sprite::SpriteRenderer;

use crate::assets::{self, Lookups};

/// `SpriteFrame.GetSourceRectangle` (`DataStructures/SpriteFrame.cs:72-77`): the cell is
/// `texture / count` (integer division), the cursor picks the cell, and the
/// 2 px padding (`DataStructures/SpriteFrame.cs:44-47`) is subtracted only on an axis with
/// more than one cell. Returns `(x, y, w, h)` in sheet pixels. The `max(1)`
/// guards only fire on a zero-count frame the pool never produces
/// (`Gore.Frame` starts at `new SpriteFrame(1, 1)`, `Gore.cs:42`).
pub(crate) fn source_rect(frame: &SpriteFrame, tex_w: u32, tex_h: u32) -> [i32; 4] {
    let num = (tex_w / frame.column_count.max(1) as u32) as i32;
    let num2 = (tex_h / frame.row_count.max(1) as u32) as i32;
    let (w, h) = frame.source_size(tex_w, tex_h);
    [
        frame.current_column as i32 * num,
        frame.current_row as i32 * num2,
        w,
        h,
    ]
}

/// `(byte)` of an XNA `new Color(int, …)` argument: truncate, wrap past 255
/// (the `dust_table.rs` convention).
const fn byte(v: i32) -> u8 {
    v as u8
}

/// `Gore.GetAlpha(Color newColor)` (`Gore.cs:1538-1579`): the fade tint over
/// the light colour sampled at the gore's centre. Every arm is the C#'s
/// literal; the default path's channel products truncate through the XNA
/// byte ctor, and the alpha byte clamps into `[0, 255]` first (`:1565-1573`).
pub(crate) fn get_alpha(gore_type: i32, alpha: i32, new_color: Color) -> Color {
    // `:1540`.
    let num = (255 - alpha) as f32 / 255.0;
    if gore_type == 16 || gore_type == 17 {
        // `:1541-1544`.
        return Color::new(255, 255, 255, 0);
    }
    if gore_type == 716 || gore_type == 1383 {
        // `:1545-1548`.
        return Color::new(255, 255, 255, 200);
    }
    if (570..=572).contains(&gore_type) {
        // `:1549-1553`: `b / 2` is the byte's integer division.
        let b = byte(255 - alpha);
        return Color::new(b, b, b, b / 2);
    }
    if gore_type == 331 {
        // `:1554-1557`.
        return Color::new(255, 255, 255, 50);
    }
    if gore_type == 1225 {
        // `:1558-1561`: `new Color(float, …)` scales by 255 then byte-casts.
        let c = byte((num * 255.0) as i32);
        return Color::new(c, c, c, c);
    }
    // `:1562-1564`: `(int)((float)newColor.R * num)`, then the byte ctor.
    let r = byte((new_color.r as f32 * num) as i32);
    let g = byte((new_color.g as f32 * num) as i32);
    let b = byte((new_color.b as f32 * num) as i32);
    // `:1565-1573`.
    let num2 = (new_color.a as i32 - alpha).clamp(0, 255);
    if (1202..=1204).contains(&gore_type) {
        // `:1574-1577`.
        return Color::new(r, g, b, if num2 < 20 { num2 as u8 } else { 20 });
    }
    // `:1578`.
    Color::new(r, g, b, num2 as u8)
}

/// `Lighting.GetColor(int x, int y)` (`Lighting.cs:222-250`): the light
/// sample as XNA bytes — `(int)(c * GlobalBrightness * 255)` clamped at 255,
/// alpha 255 (`:248`'s `-16777216`). The style's `shade` folds the mode's
/// transforms and `GlobalBrightness` and clamps to `[0, 1]` first (the
/// wires-pass convention, `render/wires.rs`), so the truncation lands on
/// the same byte. The `Main.gameMenu` white branch (`:224-227`) never runs
/// here — the pass draws in-world only.
fn light_color(style: &LightStyle, light: &LightMap, x: i32, y: i32, time: f32) -> Color {
    let c = style.shade(light.get(x, y), x, y, time);
    Color::new(
        byte(((c[0] * 255.0) as i32).min(255)),
        byte(((c[1] * 255.0) as i32).min(255)),
        byte(((c[2] * 255.0) as i32).min(255)),
        255,
    )
}

/// The light-sample tile of one gore draw (`Main.cs:22316`/`:22321`), in
/// C# `double` precision. The two casts differ in order and both are kept:
/// X is `(int)(pos.X + w*0.5) / 16` — the cast precedes the INTEGER division
/// — while Y is `(int)((pos.Y + h*0.5) / 16.0)` — the division precedes the
/// cast. (For a positive divisor the two truncations agree, but the port
/// keeps the source's shape.)
pub(crate) fn light_tile(pos: Vec2, w: i32, h: i32) -> (i32, i32) {
    let x = (pos.x as f64 + w as f64 * 0.5) as i32 / 16;
    let y = ((pos.y as f64 + h as f64 * 0.5) / 16.0) as i32;
    (x, y)
}

/// `Main.cs:22298-22306`: whether a slot draws in `DrawGore` (the front
/// pass). Inactive/type-0 slots never draw; the drip rows outside the fall
/// frames 7..=9 belong to `DrawGoreBehind` (`GoreID.Sets.IsDrip`,
/// `GoreID.cs:15`) and would latch `Main.drawBackGore` (`:22304`).
pub(crate) fn draws_in_front(g: &Gore) -> bool {
    // `:22298-22301`.
    if !g.active || g.gore_type <= 0 {
        return false;
    }
    // `:22302-22306`.
    !((g.gore_type as usize) < tr_core::gore_id::GORE_COUNT
        && tr_core::gore_id::is_drip(g.gore_type as usize)
        && (g.frame.current_row < 7 || g.frame.current_row > 9))
}

/// `Main.drawBackGore` (`Main.cs:401`, default false): the behind pass's
/// one-frame-late latch. `DrawGore` resets it and sets it on a behind-drip
/// slot (`:22295`/`:22302-22305`); `DrawBackGore` reads it at the start of
/// the next frame's tile pass and clears it (`:65135-65139`). A process
/// static like the C# field — the draw fns are free functions without
/// `App` access (the `debug_options::hide_water` precedent).
static DRAW_BACK_GORE: AtomicBool = AtomicBool::new(false);

/// The latched `Main.drawBackGore`.
fn draw_back_gore() -> bool {
    DRAW_BACK_GORE.load(Ordering::Relaxed)
}

/// Write the latch (`:22295`/`:22304` set it, `:65139` clears it, the
/// capture arm re-latches `drawBackGore = true` at `Main.cs:58552`).
pub(crate) fn set_draw_back_gore(on: bool) {
    DRAW_BACK_GORE.store(on, Ordering::Relaxed);
}

/// Read-only view of the [`DRAW_BACK_GORE`] latch for the G6 world-frame
/// key (`WorldFrameKey::back_gore`, built in `app/frame/draw.rs`). The
/// behind quads ride the cached world range, but [`draw_behind`]'s gate is
/// the PREVIOUS frame's `DrawGore` walk (`Main.cs:64993` `DrawBackGore();`
/// consumes it at `:65135`, this frame's `draw` re-latches at
/// `:22295`/`:22302-22305`). The per-slot hash (`back_gore_key` =
/// [`is_back_slot`]) cannot express that one-frame trail: the onboarding
/// rebuild draws nothing (latch still false) and a static drip keeps the
/// same hash, so the cached range would never paint it. Folding this bit
/// into the key closes the frame. Cross-file sweep 2 (a13-draw-04-1).
pub(crate) fn back_gore_latch() -> bool {
    draw_back_gore()
}

/// `Main.cs:22265-22273` (`DrawGoreBehind`'s per-slot walk gate): the drip
/// rows OUTSIDE the fall frames 7..=9 - exactly the slots `DrawGore` skips
/// while latching `Main.drawBackGore` (`:22302-22305`). This is the
/// pool-state half; the pass itself is gated by the one-frame-late
/// latch in [`draws_in_back`]. `WorldFrameKey::back_gore_key` keys on this
/// (the latch is re-derived from it every frame). W4-g12 doc-sweep.
pub(crate) fn is_back_slot(g: &Gore) -> bool {
    // `:22265-22268`.
    if !g.active || g.gore_type <= 0 {
        return false;
    }
    // `:22270-22273`.
    (g.gore_type as usize) < tr_core::gore_id::GORE_COUNT
        && tr_core::gore_id::is_drip(g.gore_type as usize)
        && (g.frame.current_row < 7 || g.frame.current_row > 9)
}

/// Whether the behind pass draws `g` on THIS frame: the latched
/// `Main.drawBackGore` (`:65135-65139`, set by the previous frame's
/// `DrawGore` walk) AND `DrawGoreBehind`'s per-slot gate
/// (`:22265-22273`). `WorldFrameKey::back_gore_key` keys on the per-slot
/// half alone ([`is_back_slot`]): the latch is re-derived from that same
/// slot set every frame and only trails it by one onboarding frame.
pub(crate) fn draws_in_back(g: &Gore) -> bool {
    back_gore_latch() && is_back_slot(g)
}

/// One planned gore quad: the rotated top-left in screen px, the size, the
/// atlas UV, the byte tint normalised to `[0, 1]` and the rotation. Split
/// out of [`draw`] so the maths tests run without a GPU.
pub(crate) struct GoreQuad {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    pub rot: f32,
}

/// The per-slot draw maths of `Main.DrawGore`'s body (`Main.cs:22308-22323`)
/// for a gore whose sheet is packed. `sheet` is the whole `Gore_<type>`
/// texture rect on the atlas.
pub(crate) fn plan_quad(
    g: &Gore,
    sheet: &tr_render::SheetRect,
    atlas_size: (u32, u32),
    tint: Color,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> GoreQuad {
    plan_quad_inner(g, sheet, atlas_size, tint, camera, zoom, screen, false)
}

/// The shared geometry of the two gore passes. `behind` picks
/// `DrawGoreBehind`'s body (`Main.cs:22277-22287`): the same framed/unframed
/// source rects and integer-half origins, but NO type-1217 nudge (the
/// front pass's `:22312-22315` has no twin here). The framed `- 2f` lift
/// IS present in both (`:22281` keeps it, `:22286` has none).
#[allow(clippy::too_many_arguments)]
fn plan_quad_inner(
    g: &Gore,
    sheet: &tr_render::SheetRect,
    atlas_size: (u32, u32),
    tint: Color,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    behind: bool,
) -> GoreQuad {
    // `:22308-22310` vs `:22319-22322` (front) / `:22277-22279` vs
    // `:22285-22286` (behind): the framed cell or the whole sheet.
    let framed = g.frame.column_count > 1 || g.frame.row_count > 1;
    let src = if framed {
        source_rect(&g.frame, sheet.width, sheet.height)
    } else {
        [0, 0, sheet.width as i32, sheet.height as i32]
    };
    let (w, h) = (src[2], src[3]);
    // `:22311-22315`: the type-1217 nudge (front pass, framed path only).
    let nudge_y = if !behind && framed && g.gore_type == 1217 {
        4.0
    } else {
        0.0
    };
    // `:22317`/`:22322` (front), `:22281`/`:22286` (behind): the draw
    // position — `position - screenPosition + (w/2, h/2)` with the framed
    // path's extra `- 2f`; the halves are the C#'s INTEGER divisions
    // (`sourceRectangle.Width / 2`). The view transform is the rain/sand
    // `to_screen` (zoom about the screen centre).
    let half = [(w / 2) as f32, (h / 2) as f32];
    let lift = if framed { 2.0 } else { 0.0 };
    let anchor = [
        (g.position.x - camera.x + half[0]) * zoom + screen.x * 0.5,
        (g.position.y - camera.y + half[1] - lift + nudge_y) * zoom + screen.y * 0.5,
    ];
    // XNA `SpriteBatch.Draw` rotates about `position` with `origin` scaled
    // by `scale` (and the view zoom): the rotated top-left is
    // `anchor − R(rot)·(origin·scale·zoom)` (the `push_sprite_origin_rot`
    // emulation, `sprite.rs:780-801`, in the fx range). `origin` is the same
    // integer half (`:22317`/`:22322`).
    let origin = [half[0] * g.scale * zoom, half[1] * g.scale * zoom];
    let (s, c) = g.rotation.sin_cos();
    let pos = [
        anchor[0] - (origin[0] * c - origin[1] * s),
        anchor[1] - (origin[0] * s + origin[1] * c),
    ];
    GoreQuad {
        pos,
        size: [w as f32 * g.scale * zoom, h as f32 * g.scale * zoom],
        uv: assets::uv_rect(sheet, atlas_size, src[0], src[1], w as u32, h as u32),
        color: [
            tint.r as f32 / 255.0,
            tint.g as f32 / 255.0,
            tint.b as f32 / 255.0,
            tint.a as f32 / 255.0,
        ],
        rot: g.rotation,
    }
}

/// `Main.DrawGore` (`Main.cs:22292-22326`): the 600-slot walk, the drip
/// gate, the light sample at the source-rect centre and the tinted,
/// rotated, scaled quad. Read-only over the pool; the walk also re-latches
/// `Main.drawBackGore` for the next frame's behind pass (`:22295`/
/// `:22302-22305`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    pool: &GorePool,
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) {
    let mut back_latch = false;
    for i in 0..GORE_SLOTS {
        let g = pool.slot(i);
        // `:22295`/`:22302-22305`: a behind-drip slot sets the
        // `Main.drawBackGore` latch for the NEXT frame and is skipped here.
        if is_back_slot(g) {
            back_latch = true;
        }
        // `:22298-22306`.
        if !draws_in_front(g) {
            continue;
        }
        // `:22307` `LoadGore` — the sheet is packed at startup; an absent
        // file leaves the type undrawn (module docs).
        let Some(sheet) = lookups.gore_sheets.get(&(g.gore_type as u16)) else {
            continue;
        };
        // The source rect the light sample reads (`:22310`/`:22321`).
        let framed = g.frame.column_count > 1 || g.frame.row_count > 1;
        let (w, h) = if framed {
            let src = source_rect(&g.frame, sheet.width, sheet.height);
            (src[2], src[3])
        } else {
            (sheet.width as i32, sheet.height as i32)
        };
        let (tx, ty) = light_tile(g.position, w, h);
        let tint = get_alpha(
            g.gore_type,
            g.alpha,
            light_color(style, light, tx, ty, anim_time),
        );
        let q = plan_quad(g, sheet, lookups.atlas_size, tint, camera, zoom, screen);
        r.push_fx_sprite_rot(q.pos, q.size, q.uv, q.color, q.rot);
    }
    // `:22295`/`:22304`: the walk's latch feeds the next frame's tile pass.
    set_draw_back_gore(back_latch);
}

/// `Main.DrawGoreBehind` (`Main.cs:22261-22290`, W4-g12 doc-sweep): the
/// drip rows outside frames 7..=9, drawn BEHIND the tiles. The C# sites
/// are `:58547-58553` (the capture path: after `DrawWalls`/`DrawWoF`,
/// before the behind-tiles NPCs; re-latches `drawBackGore = true` after
/// drawing) and `:65133-65152` (the direct path: the latch
/// consumed at `:65135-65139`). The port's seam is the tile pass's
/// behind-tiles slot (before `draw_npcs(behindTiles: true)`), pushed
/// into the world range in world pixels so the cached-range transform
/// applies. The pass runs on the `Main.drawBackGore` latch
/// ([`DRAW_BACK_GORE`]) set by the PREVIOUS frame's `DrawGore` walk and
/// clears it as the C# direct path does (`:65139`), so a row transition
/// trails the pool by one frame exactly like the C# (this frame's tile
/// pass runs at `:64993`, before this frame's `DrawGore` at `:58627`).
/// Read-only over the pool; the per-slot maths is `plan_quad_inner`'s
/// `behind` arm (no 1217 nudge, the framed -2 lift kept).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_behind(
    pool: &GorePool,
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
) -> u32 {
    // `:65135-65139`: the latch gates the whole pass (the previous frame's
    // `DrawGore` walk set it; this frame's walk re-latches at the end of
    // [`draw`]).
    if !draw_back_gore() {
        return 0;
    }
    let mut quads = 0u32;
    for i in 0..GORE_SLOTS {
        let g = pool.slot(i);
        // `:22265-22273`.
        if !draws_in_back(g) {
            continue;
        }
        // `:22276` `LoadGore` — packed at startup (module docs).
        let Some(sheet) = lookups.gore_sheets.get(&(g.gore_type as u16)) else {
            continue;
        };
        // `:22279-22280` / `:22285`: the same source-rect-centre light
        // sample as the front pass.
        let framed = g.frame.column_count > 1 || g.frame.row_count > 1;
        let (w, h) = if framed {
            let src = source_rect(&g.frame, sheet.width, sheet.height);
            (src[2], src[3])
        } else {
            (sheet.width as i32, sheet.height as i32)
        };
        let (tx, ty) = light_tile(g.position, w, h);
        let tint = get_alpha(
            g.gore_type,
            g.alpha,
            light_color(style, light, tx, ty, anim_time),
        );
        // The behind pass draws in WORLD pixels (the tile pass's range):
        // camera 0 / zoom 1 / screen 0 collapses `plan_quad_inner`'s view
        // transform to `position + half - lift` with the origin-rotation
        // shift — the same geometry, the world-range GPU transform takes
        // it to the screen (`push_sprite_rot`, the tiles convention).
        let q = plan_quad_inner(
            g,
            sheet,
            lookups.atlas_size,
            tint,
            Vec2::ZERO,
            1.0,
            Vec2::ZERO,
            true,
        );
        r.push_sprite_rot(q.pos, q.size, q.uv, q.color, q.rot);
        quads += 1;
    }
    // `:65139`: the direct path consumes the latch as it draws; the front
    // [`draw`] re-latches it for the next frame.
    set_draw_back_gore(false);
    quads
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `DataStructures/SpriteFrame.cs:72-77`: the cell grid, the cursor and the 2 px
    /// padding on multi-cell axes only.
    #[test]
    fn s1_e_4b_the_source_rect_matches_sprite_frame() {
        // A 15-row drip sheet, 20x330: cell 20x22, padding on the row axis.
        let f = SpriteFrame {
            current_column: 0,
            current_row: 8,
            column_count: 1,
            row_count: 15,
        };
        assert_eq!(source_rect(&f, 20, 330), [0, 176, 20, 20]);
        // Single cell: no padding, the whole texture.
        let f = SpriteFrame::new(1, 1);
        assert_eq!(source_rect(&f, 26, 26), [0, 0, 26, 26]);
        // The 32x8 leaf strip: padding on BOTH axes. Sheet 320x80: cell
        // 10x10 → 8x8 after the padding.
        let f = SpriteFrame {
            current_column: 3,
            current_row: 5,
            column_count: 32,
            row_count: 8,
        };
        assert_eq!(source_rect(&f, 320, 80), [30, 50, 8, 8]);
        // Integer division floors the cell (`texture.Width / ColumnCount`).
        let f = SpriteFrame::new(3, 1);
        assert_eq!(source_rect(&f, 25, 20), [0, 0, 6, 20]);
    }

    /// `Gore.cs:1541-1561`: the constant arms.
    #[test]
    fn s1_e_4b_get_alpha_constant_arms() {
        let white = Color::WHITE;
        assert_eq!(get_alpha(16, 100, white), Color::new(255, 255, 255, 0));
        assert_eq!(get_alpha(17, 0, white), Color::new(255, 255, 255, 0));
        assert_eq!(get_alpha(716, 100, white), Color::new(255, 255, 255, 200));
        assert_eq!(get_alpha(1383, 0, white), Color::new(255, 255, 255, 200));
        assert_eq!(get_alpha(331, 250, white), Color::new(255, 255, 255, 50));
        // `:1549-1553`: b = 255 - alpha, alpha byte b/2 (integer).
        assert_eq!(get_alpha(570, 100, white), Color::new(155, 155, 155, 77));
        assert_eq!(get_alpha(572, 254, white), Color::new(1, 1, 1, 0));
        // `:1558-1561`: the float ctor — (255-alpha)/255 * 255 truncated.
        assert_eq!(get_alpha(1225, 100, white), Color::new(155, 155, 155, 155));
        assert_eq!(get_alpha(1225, 0, white), Color::new(255, 255, 255, 255));
    }

    /// `Gore.cs:1562-1578`: the default byte multiplies, the alpha clamp
    /// and the 1202-1204 cap.
    #[test]
    fn s1_e_4b_get_alpha_default_byte_maths() {
        // alpha 0 over white: the light passes through untouched.
        assert_eq!(get_alpha(1, 0, Color::WHITE), Color::WHITE);
        // alpha 128: num = 127/255; 255 * num = 127.0 → 127 per channel,
        // alpha 255 - 128 = 127.
        assert_eq!(
            get_alpha(1, 128, Color::WHITE),
            Color::new(127, 127, 127, 127)
        );
        // A coloured light truncates per channel: 200 * (155/255) =
        // 121.568… → 121; 100 * 0.60784… = 60.784… → 60; 50 → 30.392… → 30.
        let c = Color::new(200, 100, 50, 255);
        assert_eq!(get_alpha(1, 100, c), Color::new(121, 60, 30, 155));
        // The alpha clamp (`:1565-1573`): a light A below the fade floors
        // at 0, never wraps.
        let dark = Color::new(10, 10, 10, 40);
        assert_eq!(get_alpha(1, 100, dark).a, 0);
        // `:1574-1577`: the fog-cloud rows cap the alpha at 20.
        assert_eq!(get_alpha(1202, 0, Color::WHITE).a, 20);
        assert_eq!(get_alpha(1204, 250, Color::WHITE).a, 5);
        assert_eq!(
            get_alpha(1203, 100, Color::WHITE),
            Color::new(155, 155, 155, 20)
        );
    }

    /// `Main.cs:22316`: the light-sample tile — X casts before the integer
    /// division, Y divides before the cast (both kept verbatim).
    #[test]
    fn s1_e_4b_the_light_sample_tile() {
        // (int)(100 + 10) = 110 → 110/16 = 6; 110/16.0 = 6.875 → 6.
        assert_eq!(light_tile(Vec2::new(100.0, 100.0), 20, 20), (6, 6));
        // Negative coords truncate toward zero on both paths:
        // (int)(-25) = -25 → -25/16 = -1; -25/16.0 = -1.5625 → -1.
        assert_eq!(light_tile(Vec2::new(-30.0, -30.0), 10, 10), (-1, -1));
        // The half-pixel sum crosses a tile boundary.
        assert_eq!(light_tile(Vec2::new(15.9, 15.9), 0, 0), (0, 0));
        assert_eq!(light_tile(Vec2::new(16.1, 16.1), 0, 0), (1, 1));
        // Fractional sums: X truncates the sum first ((int)15.9 = 15 → 0).
        assert_eq!(light_tile(Vec2::new(15.4, 15.4), 1, 1), (0, 0));
    }

    /// `Main.cs:22317`/`:22322`: the quad geometry — the integer halves,
    /// the framed path's −2 lift, the 1217 nudge and the scaled origin.
    #[test]
    fn s1_e_4b_the_quad_geometry_matches_the_draw_call() {
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 26,
            height: 26,
            plain_frame: (0, 0),
        };
        let mut g = Gore {
            active: true,
            gore_type: 1,
            position: Vec2::new(100.0, 200.0),
            scale: 1.0,
            rotation: 0.0,
            frame: SpriteFrame::new(1, 1),
            ..Gore::default()
        };
        let cam = Vec2::ZERO;
        let screen = Vec2::new(800.0, 600.0);
        // Unframed, rot 0: top-left = position + screen/2 (the half
        // cancels the origin), full 26x26.
        let q = plan_quad(&g, &sheet, (8192, 8192), Color::WHITE, cam, 1.0, screen);
        assert_eq!(q.pos, [500.0, 500.0]);
        assert_eq!(q.size, [26.0, 26.0]);
        assert_eq!(q.rot, 0.0);
        // Framed 1x4 sheet (26x104): cell 26x26 − 2 padding = 26x24, the
        // −2 lift moves the anchor up 2 px.
        let sheet4 = tr_render::SheetRect {
            height: 104,
            ..sheet
        };
        g.frame = SpriteFrame::new(1, 4);
        let q = plan_quad(&g, &sheet4, (8192, 8192), Color::WHITE, cam, 1.0, screen);
        assert_eq!(q.size, [26.0, 24.0]);
        // anchor.y = 200 + 12 − 2 + 300 = 510; rot 0 → tl = anchor − origin.
        assert_eq!(q.pos, [500.0, 498.0]);
        // The 1217 nudge adds 4 to the framed anchor (`:22312-22315`).
        g.gore_type = 1217;
        let q = plan_quad(&g, &sheet4, (8192, 8192), Color::WHITE, cam, 1.0, screen);
        assert_eq!(q.pos, [500.0, 502.0]);
        // Scale 0.5, rot π/2: origin (13, 12)·0.5 = (6.5, 6);
        // R(π/2)·origin = (−6, 6.5); tl = anchor − that.
        g.gore_type = 1;
        g.scale = 0.5;
        g.rotation = std::f32::consts::FRAC_PI_2;
        let q = plan_quad(&g, &sheet4, (8192, 8192), Color::WHITE, cam, 1.0, screen);
        assert_eq!(q.size, [13.0, 12.0]);
        let ax = 500.0 + 13.0;
        let ay = 500.0 + 12.0 - 2.0;
        assert!((q.pos[0] - (ax + 6.0)).abs() < 1e-3);
        assert!((q.pos[1] - (ay - 6.5)).abs() < 1e-3);
        // The tint normalises the XNA bytes.
        let q = plan_quad(
            &g,
            &sheet4,
            (8192, 8192),
            Color::new(127, 60, 30, 155),
            cam,
            1.0,
            screen,
        );
        assert_eq!(
            q.color,
            [127.0 / 255.0, 60.0 / 255.0, 30.0 / 255.0, 155.0 / 255.0]
        );
    }

    /// `Main.cs:22298-22306`: the walk's gates — inactive/type-0 slots and
    /// the drip rows outside frames 7..=9 draw nothing in the front pass,
    /// while a fall-frame drip does draw.
    #[test]
    fn s1_e_4b_the_drip_gate_matches_draw_gore() {
        let mut g = Gore {
            active: true,
            gore_type: 706,
            frame: SpriteFrame::new(1, 15),
            ..Gore::default()
        };
        g.frame.current_row = 3;
        assert!(
            !draws_in_front(&g),
            "a hanging drip belongs to DrawGoreBehind"
        );
        g.frame.current_row = 7;
        assert!(draws_in_front(&g), "the fall frames draw in DrawGore");
        g.frame.current_row = 9;
        assert!(draws_in_front(&g));
        g.frame.current_row = 10;
        assert!(!draws_in_front(&g), "the rest frames draw behind the tiles");
        g.gore_type = 1;
        g.frame.current_row = 0;
        assert!(draws_in_front(&g), "non-drip types always draw");
        g.active = false;
        assert!(!draws_in_front(&g));
        g.active = true;
        g.gore_type = 0;
        assert!(!draws_in_front(&g));
    }

    /// W4-g12 doc-sweep: `DrawGoreBehind`'s per-slot gate (`Main.cs:22265-22273`)
    /// is the exact complement of the front gate over the drip rows — a live
    /// drip sits in exactly one of the two per-slot gates. (The behind PASS is
    /// additionally gated by the one-frame latch `Main.drawBackGore`
    /// `:65135-65139`, which is a pass-level condition, not this complement.)
    #[test]
    fn w4_g12_the_back_gate_is_the_front_gates_drip_complement() {
        let mut g = Gore {
            active: true,
            gore_type: 706,
            frame: SpriteFrame::new(1, 15),
            ..Gore::default()
        };
        for row in 0..15 {
            g.frame.current_row = row;
            assert_ne!(
                draws_in_front(&g),
                is_back_slot(&g),
                "row {row}: exactly one per-slot gate takes a live drip"
            );
            assert_eq!(is_back_slot(&g), !(7..=9).contains(&row));
        }
        // Non-drip types never enter the behind gate; inactive/type-0 neither.
        g.gore_type = 1;
        g.frame.current_row = 0;
        assert!(!is_back_slot(&g));
        g.gore_type = 706;
        g.active = false;
        assert!(!is_back_slot(&g));
        g.active = true;
        g.gore_type = 0;
        assert!(!is_back_slot(&g));
        // `draws_in_back` adds the pass latch (`:65135-65139`), false here.
        assert!(!draws_in_back(&g));
    }

    /// W4-g12 doc-sweep: the behind pass's geometry (`Main.cs:22281`/
    /// `:22286`) keeps the framed -2 lift but has NO type-1217 nudge
    /// (the front pass's `:22312-22315` has no twin in DrawGoreBehind).
    #[test]
    fn w4_g12_the_behind_quad_keeps_the_lift_and_drops_the_1217_nudge() {
        let sheet4 = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 26,
            height: 104,
            plain_frame: (0, 0),
        };
        let mut g = Gore {
            active: true,
            gore_type: 1217,
            position: Vec2::new(100.0, 200.0),
            scale: 1.0,
            rotation: 0.0,
            frame: SpriteFrame::new(1, 4),
            ..Gore::default()
        };
        let cam = Vec2::ZERO;
        let screen = Vec2::new(800.0, 600.0);
        let front = plan_quad(&g, &sheet4, (8192, 8192), Color::WHITE, cam, 1.0, screen);
        let back =
            plan_quad_inner(&g, &sheet4, (8192, 8192), Color::WHITE, cam, 1.0, screen, true);
        // The 4 px nudge is the ONLY difference (both keep the -2 lift).
        assert_eq!(front.pos[1] - back.pos[1], 4.0);
        assert_eq!(front.pos[0], back.pos[0]);
        assert_eq!(front.size, back.size);
        // A non-1217 type: identical geometry in both passes.
        g.gore_type = 706;
        let front = plan_quad(&g, &sheet4, (8192, 8192), Color::WHITE, cam, 1.0, screen);
        let back =
            plan_quad_inner(&g, &sheet4, (8192, 8192), Color::WHITE, cam, 1.0, screen, true);
        assert_eq!(front.pos, back.pos);
    }

    /// W4-g12 doc-sweep: the world-range seam — `draw_behind` collapses
    /// the view transform (camera 0 / zoom 1 / screen 0), so the quad
    /// lands at `position + half - lift` in WORLD pixels (the rotated
    /// origin shift then cancels the integer half at rot 0) and the G6
    /// range's GPU transform takes it to the screen.
    #[test]
    fn w4_g12_the_behind_seam_draws_in_world_pixels() {
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 26,
            height: 26,
            plain_frame: (0, 0),
        };
        let mut g = Gore {
            active: true,
            gore_type: 706,
            position: Vec2::new(100.0, 200.0),
            scale: 1.0,
            rotation: 0.0,
            frame: SpriteFrame::new(1, 1),
            ..Gore::default()
        };
        let zero_view = |g: &Gore, sheet: &tr_render::SheetRect| {
            plan_quad_inner(
                g,
                sheet,
                (8192, 8192),
                Color::WHITE,
                Vec2::ZERO,
                1.0,
                Vec2::ZERO,
                true,
            )
        };
        // Unframed: anchor = position + half, the origin (the same half)
        // cancels at rot 0 → world px = position, full 26x26.
        let q = zero_view(&g, &sheet);
        assert_eq!(q.pos, [100.0, 200.0]);
        assert_eq!(q.size, [26.0, 26.0]);
        // Framed 1x4 (26x104 → cell 26x26 − 2 padding = 26x24): the −2 lift
        // moves the anchor to position + half − 2 → tl.y = 200 − 2 = 198;
        // the behind arm keeps NO 1217 nudge even for type 1217.
        let sheet4 = tr_render::SheetRect {
            height: 104,
            ..sheet
        };
        g.frame = SpriteFrame::new(1, 4);
        g.gore_type = 1217;
        let q = zero_view(&g, &sheet4);
        assert_eq!(q.pos, [100.0, 198.0]);
        assert_eq!(q.size, [26.0, 24.0]);
    }
}
