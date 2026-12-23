//! The modern-crafting-UI panel primitives: `UIPanel`'s 9-slice,
//! `UIHorizontalSeparator` and `UIScrollbar`, ported from
//! `decompiled/Terraria/GameContent/UI/Elements/`.
//!
//! Every draw takes the sheet as an `Option`; a `None` sheet draws nothing rather
//! than panicking, so `Lookups::default()` renders a blank frame.

use glam::Vec2;
use tr_render::{SheetRect, SpriteRenderer};

use super::color;
use crate::assets;

/// `UIPanel._cornerSize` (`UIPanel.cs:10`).
pub const CORNER: i32 = 12;
/// `UIPanel._barSize` (`UIPanel.cs:12`).
pub const BAR: i32 = 4;

/// Pushes one sprite from a sub-rectangle `src` (in the sheet's own pixels) at the
/// destination `dst` (`[x, y, w, h]`). Draws nothing for a zero-sized piece.
fn push_sheet(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: &SheetRect,
    dst: [f32; 4],
    src: [f32; 4],
    color: [f32; 4],
) {
    if dst[2] <= 0.0 || dst[3] <= 0.0 {
        return;
    }
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let x0 = sheet.x as f32 + src[0];
    let y0 = sheet.y as f32 + src[1];
    let uv = [x0 / aw, y0 / ah, (x0 + src[2]) / aw, (y0 + src[3]) / ah];
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, color);
}

/// `UIPanel.DrawPanel` (`UIPanel.cs:50-66`) destination rects: 12 px corners, 4 px
/// edge strips read from the sheet, and a stretched centre. `rect` is the panel's
/// outer rect; the original truncates its origin/size to ints
/// (`point = ((int)X, (int)Y)`, `point2 = point + (int)size - corner`).
///
/// Order matches the draw calls: TL, TR, BL, BR, top, bottom, left, right, centre.
pub fn panel_rects(rect: [f32; 4]) -> [[f32; 4]; 9] {
    // `UIPanel.cs:53-56`.
    let x = rect[0] as i32;
    let y = rect[1] as i32;
    let x2 = x + rect[2] as i32 - CORNER;
    let y2 = y + rect[3] as i32 - CORNER;
    let w = (x2 - x - CORNER) as f32;
    let h = (y2 - y - CORNER) as f32;
    let (x, y, x2, y2) = (x as f32, y as f32, x2 as f32, y2 as f32);
    let c = CORNER as f32;
    [
        [x, y, c, c],              // 57: TL   src (0, 0)
        [x2, y, c, c],             // 58: TR   src (corner+bar, 0)
        [x, y2, c, c],             // 59: BL   src (0, corner+bar)
        [x2, y2, c, c],            // 60: BR   src (corner+bar, corner+bar)
        [x + c, y, w, c],          // 61: top edge, src (corner, 0, bar, corner)
        [x + c, y2, w, c],         // 62: bottom edge
        [x, y + c, c, h],          // 63: left edge
        [x2, y + c, c, h],         // 64: right edge
        [x + c, y + c, w, h],      // 65: centre (stretched `bar x bar` block)
    ]
}

/// The matching source rects on a `sheet_w x sheet_h` texture. The original
/// hard-codes the offsets (`UIPanel.cs:57-65`): `0`, `corner`, `corner + bar`; a
/// 28x28 sheet (`2 * corner + bar`) is assumed. The sizes are carried for parity
/// with the pure-helper signature.
pub fn panel_srcs(sheet_w: f32, sheet_h: f32) -> [[f32; 4]; 9] {
    let _ = (sheet_w, sheet_h);
    let (c, b) = (CORNER as f32, BAR as f32);
    [
        [0.0, 0.0, c, c],
        [c + b, 0.0, c, c],
        [0.0, c + b, c, c],
        [c + b, c + b, c, c],
        [c, 0.0, b, c],
        [c, c + b, b, c],
        [0.0, c, c, b],
        [c + b, c, c, b],
        [c, c, b, b],
    ]
}

/// `UIPanel.DrawPanel` (`UIPanel.cs:50-66`): draws the 9-slice of `sheet` over
/// `rect`. `sheet == None` draws nothing.
pub fn draw_panel(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<SheetRect>,
    rect: [f32; 4],
    color: [f32; 4],
) {
    let Some(sheet) = sheet else {
        return;
    };
    let dst = panel_rects(rect);
    let src = panel_srcs(sheet.width as f32, sheet.height as f32);
    for i in 0..9 {
        push_sheet(r, lookups, &sheet, dst[i], src[i], color);
    }
}

/// `Utils.DrawPanel(tex, edgeWidth=2, edgeShove=0, ...)`
/// (`Utils.cs:2774-2779`, draws `:2776-2778`) as used by `Utils.DrawSettingsPanel`
/// / `DrawSettings2Panel` (`Utils.cs:2764-2767` / `:2769-2772`): three pieces —
/// `edgeWidth` left, stretched middle, `edgeWidth` right — all the sheet's height.
///
/// The height element of each rect is a placeholder: the caller's height *is*
/// the sheet height, which `draw_settings_panel` substitutes.
pub fn separator_rects(x: f32, y: f32, width: f32) -> [[f32; 4]; 3] {
    // `Utils.cs:2776-2778` with `edgeWidth = 2`, `edgeShove = 0`.
    [
        [x, y, 2.0, 0.0],
        [x + 2.0, y, width - 4.0, 0.0],
        [x + width - 2.0, y, 2.0, 0.0],
    ]
}

/// The matching source rects on a `sheet_w x sheet_h` separator texture
/// (`Utils.cs:2776-2778`).
pub fn separator_srcs(sheet_w: f32, sheet_h: f32) -> [[f32; 4]; 3] {
    [
        [0.0, 0.0, 2.0, sheet_h],
        [2.0, 0.0, sheet_w - 4.0, sheet_h],
        [sheet_w - 2.0, 0.0, 2.0, sheet_h],
    ]
}

/// `UIHorizontalSeparator.DrawSelf`'s destination rect (`UIHorizontalSeparator.cs:31-35`):
/// `dimensions.Position().Floor()` — the x/y floor toward −∞ before
/// `Utils.DrawPanel` (`Utils.cs:2774-2779`); `dimensions.Width` is passed
/// unfloored. The ctor parameter `EdgeWidth` shadows the public field, which is
/// never assigned (`UIHorizontalSeparator.cs:14-16`), so the field stays 0:
/// `DrawPanel(edgeWidth = 0)` emits two zero-width side draws and one stretched
/// full-sheet sprite at `(floor(x), floor(y))` scaled to `width` (`:2776-2778`).
/// The height is the sheet height, substituted by `draw_horizontal_separator`.
fn horizontal_separator_rect(x: f32, y: f32, width: f32) -> [f32; 4] {
    [x.floor(), y.floor(), width, 0.0]
}

/// `UIHorizontalSeparator.DrawSelf` (`UIHorizontalSeparator.cs:31-35`) with the
/// field `EdgeWidth == 0`: one stretched full sheet of `ui_separator`
/// (`Images/UI/CharCreation/Separator1`). Missing sheet draws nothing.
pub fn draw_horizontal_separator(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    width: f32,
    color: [f32; 4],
) {
    let Some(sheet) = lookups.ui_separator else {
        return;
    };
    let rect = horizontal_separator_rect(x, y, width);
    let sh = sheet.height as f32;
    let sw = sheet.width as f32;
    let dst = [rect[0], rect[1], rect[2], sh];
    push_sheet(r, lookups, &sheet, dst, [0.0, 0.0, sw, sh], color);
}

/// `Utils.DrawSettingsPanel` (`Utils.cs:2764-2767`) — the keybind-row strip:
/// `DrawPanel(TextureAssets.SettingsPanel, edgeWidth = 2, edgeShove = 0, ...)`
/// (`Utils.cs:2774-2779`). Three pieces (2 px left, stretched middle, 2 px
/// right), all the sheet's height. Missing sheet draws nothing.
pub fn draw_settings_panel(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    width: f32,
    color: [f32; 4],
) {
    let Some(sheet) = lookups.ui_settings_panel else {
        return;
    };
    let rects = separator_rects(x, y, width);
    let srcs = separator_srcs(sheet.width as f32, sheet.height as f32);
    let sh = sheet.height as f32;
    for i in 0..3 {
        let dst = [rects[i][0], rects[i][1], rects[i][2], sh];
        push_sheet(r, lookups, &sheet, dst, srcs[i], color);
    }
}

/// `UIScrollbar.SetView`'s first line (`UIScrollbar.cs:72-78`):
/// `viewSize = MathHelper.Clamp(viewSize, 0f, maxViewSize)`. XNA's clamp is
/// `Math.Max(min, Math.Min(max, value))`, so a non-positive `maxViewSize`
/// yields 0 (never NaN/negative). The port reproduces it for every consumer:
/// without it a list whose content is shorter than the viewport (the default
/// resource-pack lists) passes `view = 597, max = 102` and the handle grows to
/// ~5.8x the bar; `0/0` would be NaN. C# stores `_maxViewSize = maxViewSize`
/// raw (`:77`), so the max is returned unclamped (negative max keeps
/// `CanScroll` true and gives the 7 px handle of `:93`). K9-1.
pub fn clamp_view(view: f32, max_view: f32) -> (f32, f32) {
    (view.min(max_view).max(0.0), max_view)
}

/// `UIScrollbar.GetHandleRectangle` (`UIScrollbar.cs:85-94`) at an arbitrary
/// `_viewPosition` (`pos`): the outer bar rect and `(bar, handle)`. `view`/
/// `max_view` are `_viewSize`/`_maxViewSize` **after** the `SetView` clamp
/// ([`clamp_view`], `:74`). Width is 20 (`UIScrollbar.cs:59`); the inner rect
/// drops the 5 px `PaddingTop`/`PaddingBottom` (`:68-69`).
///
/// The handle travels while the list scrolls — the same rect is what
/// `LeftMouseDown` hit-tests for the drag latch (`:131-135`) and what the draw
/// paints (`:123`), so the port's one function feeds both.
pub fn scrollbar_rects_at(
    rect: [f32; 4],
    view: f32,
    max_view: f32,
    pos: f32,
) -> ([f32; 4], [f32; 4]) {
    // `dimensions.ToRectangle()` (`:122`, `CalculatedStyle.cs:17`) truncates to ints.
    let bar = [
        rect[0].trunc(),
        rect[1].trunc(),
        rect[2].trunc(),
        rect[3].trunc(),
    ];
    // `SetView` clamps before the draw reads `_viewSize` (`:72-78`). K9-1.
    let (mut view, mut max_view) = clamp_view(view, max_view);
    if max_view == 0.0 && view == 0.0 {
        // `UIScrollbar.cs:88-92`.
        view = 1.0;
        max_view = 1.0;
    }
    let ix = bar[0];
    // `GetInnerDimensions()` is a `CalculatedStyle` (float) — the C# only
    // truncates on the final `(int)` of the handle rectangle (`:93`), so the
    // 5 px paddings stay float (`UIScrollbar.cs:68-69`). Truncating here first
    // shifted the handle by a pixel on fractional list heights (low finding 7).
    let iy = rect[1] + 5.0;
    let ih = rect[3] - 10.0;
    // `Rectangle((int)inner.X, (int)(inner.Y + inner.Height * (viewPos/maxView)) - 3,
    // 20, (int)(inner.Height * (viewSize/maxView)) + 7)` (`:93`).
    let hy = (iy + ih * (pos / max_view)).trunc() - 3.0;
    let hh = (ih * (view / max_view)).trunc() + 7.0;
    (bar, [ix, hy, 20.0, hh])
}

/// [`scrollbar_rects_at`] at `_viewPosition = 0` — the P3 callers that pin the
/// unscrolled handle.
pub fn scrollbar_rects(rect: [f32; 4], view: f32, max_view: f32) -> ([f32; 4], [f32; 4]) {
    scrollbar_rects_at(rect, view, max_view, 0.0)
}

/// The handle alone ([`scrollbar_rects_at`]'s second half) — the rect the
/// select screens hit-test for the drag latch (`UIScrollbar.cs:131-135`) and
/// paint (`:123`).
pub fn scrollbar_handle_at(rect: [f32; 4], view: f32, max_view: f32, pos: f32) -> [f32; 4] {
    scrollbar_rects_at(rect, view, max_view, pos).1
}

/// `UIScrollbar.DrawSelf`'s drag (`UIScrollbar.cs:109-112`): while `_isDragging`
/// the view position is re-derived from the pointer every frame,
/// `(mouseY - inner.Y - _dragYOffset) / inner.Height * _maxViewSize`, clamped to
/// `[0, maxViewSize - viewSize]` (`MathHelper.Clamp`, `:111`).
/// `mouse_y` is `Main.MouseScreen.Y` (`Main.cs:2944` — `new Vector2(mouseX,
/// mouseY)`, integer-valued); `App::hud_pointer` already `(int)`-casts it
/// (`app/mod.rs:2743-2750`). Truncate here too so the helper is exact for any
/// caller, and truncate the `_dragYOffset` latch (`:136`, also integer:
/// `evt.MousePosition.Y - handle.Y`) into the same space.
pub fn scrollbar_drag_value(
    rect: [f32; 4],
    view: f32,
    max_view: f32,
    drag_y_offset: f32,
    mouse_y: f32,
) -> f32 {
    // `MousePosition` is integer-valued (`Main.cs:2944`); keep the latch in
    // that space too (`_dragYOffset = (int)mouse.Y - handle.Y`, `:136`).
    let mouse_y = mouse_y.trunc();
    let drag_y_offset = drag_y_offset.trunc();
    let iy = rect[1] + 5.0;
    let ih = rect[3] - 10.0;
    let value = (mouse_y - iy - drag_y_offset) / ih * max_view;
    value.clamp(0.0, (max_view - view).max(0.0))
}

/// `UIScrollbar.LeftMouseDown`'s track arm (`UIScrollbar.cs:137-141`): a press
/// off the handle jumps the view to centre the handle under the pointer,
/// `(mouseY - inner.Y - handle.Height / 2) / inner.Height * _maxViewSize`,
/// clamped the same way. Same integer pointer space as the drag path above
/// (`UIScrollbar.cs:141` also reads `MousePosition.Y`).
pub fn scrollbar_jump_value(
    rect: [f32; 4],
    view: f32,
    max_view: f32,
    handle_h: f32,
    mouse_y: f32,
) -> f32 {
    let mouse_y = mouse_y.trunc();
    // `GetInnerDimensions()` is float (`UIScrollbar.cs:139`).
    let iy = rect[1] + 5.0;
    let ih = rect[3] - 10.0;
    let value = (mouse_y - iy - ((handle_h as i32) >> 1) as f32) / ih * max_view;
    value.clamp(0.0, (max_view - view).max(0.0))
}

/// `UIScrollbar.CanScroll` (`UIScrollbar.cs:49`): `_maxViewSize != _viewSize`.
/// The comparison runs on the **SetView-clamped** pair (`:72-78`) — a
/// viewport taller than its content is not scrollable. K9-1.
pub fn scrollbar_can_scroll(view: f32, max_view: f32) -> bool {
    let (view, max_view) = clamp_view(view, max_view);
    max_view != view
}

/// `UIScrollbar.DrawBar` (`UIScrollbar.cs:96-101`): a 6 px cap, a stretched 4 px body
/// and a 6 px base, all the sheet's full width.
fn draw_scrollbar_bar(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: &SheetRect,
    dim: [f32; 4],
    color: [f32; 4],
) {
    let w = sheet.width as f32;
    let h = sheet.height as f32;
    let pieces = [
        ([dim[0], dim[1] - 6.0, dim[2], 6.0], [0.0, 0.0, w, 6.0]),
        ([dim[0], dim[1], dim[2], dim[3]], [0.0, 6.0, w, 4.0]),
        ([dim[0], dim[1] + dim[3], dim[2], 6.0], [0.0, h - 6.0, w, 6.0]),
    ];
    for (dst, src) in pieces {
        push_sheet(r, lookups, sheet, dst, src, color);
    }
}

/// `UIScrollbar.DrawSelf`'s handle-hover update (`UIScrollbar.cs:115-121`):
/// `_isHoveringOverHandle = handle.Contains((int)mouse.X, (int)mouse.Y)` —
/// XNA `Rectangle.Contains` is inclusive left/top, exclusive right/bottom,
/// on the TRUNCATED pointer. Returns `(hovering, sound_12_edge)` — the edge
/// fires only on the false→true transition (`:118-121`).
pub fn scrollbar_hover_tick(
    rect: [f32; 4],
    view: f32,
    max_view: f32,
    pos: f32,
    mouse: Vec2,
    was_hovering: bool,
) -> (bool, bool) {
    let handle = scrollbar_handle_at(rect, view, max_view, pos);
    let (mx, my) = (mouse.x.trunc(), mouse.y.trunc());
    let hovering = mx >= handle[0]
        && mx < handle[0] + handle[2]
        && my >= handle[1]
        && my < handle[1] + handle[3];
    (hovering, !was_hovering && hovering)
}

/// `UIScrollbar.DrawSelf`'s handle tint (`UIScrollbar.cs:123`):
/// `Color.White * ((isDragging || isHoveringOverHandle) ? 1f : 0.85f)` —
/// the 0.85 multiply truncates every channel (216 = (byte)(255*0.85)).
pub fn scrollbar_handle_tint(dragging: bool, hovering: bool) -> [f32; 4] {
    if dragging || hovering {
        [1.0; 4]
    } else {
        color::tint(color::mul([255, 255, 255, 255], 0.85))
    }
}

/// `UIScrollbar.DrawSelf` (`UIScrollbar.cs:103-124`) at the ctor's default
/// **Blue** theme (`new UIScrollbar()`, `:56-66`: `Images/UI/Scrollbar` =
/// `ui_scrollbar_blue`) and the handle (`ui_scrollbar_inner`,
/// `ScrollbarInner`). Draws nothing when `auto_hide && !can_scroll` (`:105`).
/// The Cyan theme (`Images/UI/Scrollbar2` = `ui_scrollbar`) is the explicit
/// `new UIScrollbar(ColorTheme.Cyan)` (NewCraftingUI.cs:378) — pass
/// `lookups.ui_scrollbar` to [`draw_scrollbar_themed`]. The callers without
/// a hover model pin the idle 0.85 handle; the achievements overlay draws
/// through [`draw_scrollbar_handle_tint`] instead.
pub fn draw_scrollbar(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    view: f32,
    max_view: f32,
    pos: f32,
    auto_hide: bool,
) {
    draw_scrollbar_themed(
        r,
        lookups,
        rect,
        view,
        max_view,
        pos,
        auto_hide,
        lookups.ui_scrollbar_blue,
        0.85,
    );
}

/// [`draw_scrollbar`] with an explicit track sheet — the `UIScrollbar`
/// ctor's `ColorTheme` (`UIScrollbar.cs:56-66`): the default **Blue** theme
/// reads `Images/UI/Scrollbar` (`ui_scrollbar_blue`), the Cyan theme
/// `Images/UI/Scrollbar2` (`ui_scrollbar`). The bestiary info page's bar is
/// `new UIScrollbar()` — Blue (`UIBestiaryEntryInfoPage.cs:47`); the
/// character-creation hair list and the world/secret-seed/report lists also
/// construct a default `UIScrollbar` (Blue) and pass `ui_scrollbar_blue`.
/// The one explicit `new UIScrollbar(ColorTheme.Cyan)` is the crafting
/// grid's own bar (NewCraftingUI.cs:378). The handle is `ScrollbarInner`
/// either way (`:67`).
pub fn draw_scrollbar_themed(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    view: f32,
    max_view: f32,
    pos: f32,
    auto_hide: bool,
    track: Option<SheetRect>,
    handle_alpha: f32,
) {
    if auto_hide && !scrollbar_can_scroll(view, max_view) {
        return;
    }
    let (bar, handle) = scrollbar_rects_at(rect, view, max_view, pos);
    if let Some(sheet) = track {
        draw_scrollbar_bar(r, lookups, &sheet, bar, [1.0; 4]);
    }
    if let Some(sheet) = lookups.ui_scrollbar_inner {
        // `Color.White * ((_isDragging || _isHoveringOverHandle) ? 1 : 0.85)`
        // (`UIScrollbar.cs:123`).
        let c = color::tint(color::mul([255, 255, 255, 255], handle_alpha));
        draw_scrollbar_bar(r, lookups, &sheet, handle, c);
    }
}

/// [`draw_scrollbar_themed`] with the handle's live alpha — `Color.White *
/// ((_isDragging || _isHoveringOverHandle) ? 1f : 0.85f)`
/// (`UIScrollbar.cs:123`) — on the explicit **Cyan** track (`ui_scrollbar`,
/// `Scrollbar2`): the crafting grid's bar is the one `new
/// UIScrollbar(ColorTheme.Cyan)` in the 1.4.6.2 source
/// (NewCraftingUI.cs:378) and tracks the hover latch
/// (`App.craft_scroll_hover`). Blue callers with a live handle alpha (the
/// debug command list, `UIDebugCommandsList.cs:77` `new UIScrollbar()`) call
/// [`draw_scrollbar_themed`] with `lookups.ui_scrollbar_blue`; the
/// character-select screen feeds its drag/hover state through
/// [`draw_scrollbar_themed`] (Blue track) too, while the world-select screen
/// still keeps the resting 0.85.
#[allow(clippy::too_many_arguments)]
pub fn draw_scrollbar_handle_alpha(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    view: f32,
    max_view: f32,
    pos: f32,
    auto_hide: bool,
    handle_alpha: f32,
) {
    draw_scrollbar_themed(
        r,
        lookups,
        rect,
        view,
        max_view,
        pos,
        auto_hide,
        lookups.ui_scrollbar,
        handle_alpha,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_rects_are_the_ui_panel_9_slice() {
        // `UIPanel.cs:52-56` with the P3 panel outer rect (20, 350, 490, 512):
        // `point2 = (20 + 490 - 12, 350 + 512 - 12) = (498, 850)`, edge `width =
        // 498 - 20 - 12 = 466`, `height = 850 - 350 - 12 = 488`.
        let r = panel_rects([20.0, 350.0, 490.0, 512.0]);
        assert_eq!(r[0], [20.0, 350.0, 12.0, 12.0]); // TL
        assert_eq!(r[1], [498.0, 350.0, 12.0, 12.0]); // TR
        assert_eq!(r[2], [20.0, 850.0, 12.0, 12.0]); // BL
        assert_eq!(r[3], [498.0, 850.0, 12.0, 12.0]); // BR
        assert_eq!(r[4], [32.0, 350.0, 466.0, 12.0]); // top edge
        assert_eq!(r[5], [32.0, 850.0, 466.0, 12.0]); // bottom edge
        assert_eq!(r[6], [20.0, 362.0, 12.0, 488.0]); // left edge
        assert_eq!(r[7], [498.0, 362.0, 12.0, 488.0]); // right edge
        assert_eq!(r[8], [32.0, 362.0, 466.0, 488.0]); // centre
    }

    #[test]
    fn panel_rects_truncate_the_origin_and_size() {
        // A fractional rect is truncated to ints first (`UIPanel.cs:53-54`).
        let r = panel_rects([20.9, 350.9, 490.9, 512.9]);
        assert_eq!(r[0], [20.0, 350.0, 12.0, 12.0]);
        assert_eq!(r[3], [498.0, 850.0, 12.0, 12.0]);
    }

    #[test]
    fn panel_srcs_use_the_corner_and_bar_offsets() {
        // `UIPanel.cs:57-65`: offsets 0, corner (12), corner+bar (16).
        let s = panel_srcs(28.0, 28.0);
        assert_eq!(s[0], [0.0, 0.0, 12.0, 12.0]);
        assert_eq!(s[1], [16.0, 0.0, 12.0, 12.0]);
        assert_eq!(s[2], [0.0, 16.0, 12.0, 12.0]);
        assert_eq!(s[3], [16.0, 16.0, 12.0, 12.0]);
        assert_eq!(s[4], [12.0, 0.0, 4.0, 12.0]);
        assert_eq!(s[5], [12.0, 16.0, 4.0, 12.0]);
        assert_eq!(s[6], [0.0, 12.0, 12.0, 4.0]);
        assert_eq!(s[7], [16.0, 12.0, 12.0, 4.0]);
        assert_eq!(s[8], [12.0, 12.0, 4.0, 4.0]);
    }

    #[test]
    fn separator_rects_are_the_three_draw_panel_pieces() {
        // `Utils.DrawSettingsPanel` (36, 439, 462) through `Utils.DrawPanel(tex, 2, 0)`.
        let r = separator_rects(36.0, 439.0, 462.0);
        assert_eq!([r[0][0], r[0][1], r[0][2]], [36.0, 439.0, 2.0]);
        assert_eq!([r[1][0], r[1][1], r[1][2]], [38.0, 439.0, 458.0]);
        assert_eq!([r[2][0], r[2][1], r[2][2]], [496.0, 439.0, 2.0]);
        // `Separator1` is 6x4: the right 2 px start at `sheet_w - 2 = 4`.
        let s = separator_srcs(6.0, 4.0);
        assert_eq!(s[0], [0.0, 0.0, 2.0, 4.0]);
        assert_eq!(s[1], [2.0, 0.0, 2.0, 4.0]);
        assert_eq!(s[2], [4.0, 0.0, 2.0, 4.0]);
    }

    /// c2551 (`UIHorizontalSeparator.cs:31-35`): `DrawSelf` floors the
    /// position (`dimensions.Position().Floor()`) before `Utils.DrawPanel`;
    /// the width rides unfloored (`dimensions.Width`), and a negative
    /// fraction floors toward −∞ (`Math.Floor`), not toward zero. The ctor
    /// parameter shadows the field (`:14-16`), so `EdgeWidth` stays 0 and the
    /// whole sheet stretches from `floor(x)` over `width` (`Utils.cs:2776-2778`).
    #[test]
    fn horizontal_separator_floors_the_position() {
        let r = horizontal_separator_rect(36.7, 439.9, 462.4);
        assert_eq!([r[0], r[1], r[2]], [36.0, 439.0, 462.4]);
        let n = horizontal_separator_rect(1.9, -0.1, 10.0);
        assert_eq!([n[0], n[1]], [1.0, -1.0], "floor, not trunc");
    }

    #[test]
    fn scrollbar_can_scroll_matches_the_source() {
        // `UIScrollbar.cs:49`: `_maxViewSize != _viewSize`.
        assert!(!scrollbar_can_scroll(1.0, 1.0));
        assert!(scrollbar_can_scroll(1.0, 2.0));
        assert!(!scrollbar_can_scroll(0.0, 0.0));
    }

    /// K9-1: `SetView` clamps the viewport to the content before the handle
    /// maths (`UIScrollbar.cs:72-78`). A list with 1 pack (content 102) in a
    /// 597 px viewport used to draw a 3440 px handle; it must be full-height
    /// (`inner + 7`), and `0/0` must never produce NaN.
    #[test]
    fn scrollbar_setview_clamps_the_view_to_the_content() {
        let rect = [388.0, 220.0, 20.0, 597.0];
        // View > content: the handle fills the bar (`inner = 587`, +7 = 594).
        let (_, handle) = scrollbar_rects(rect, 597.0, 102.0);
        assert_eq!(handle[3], 594.0, "the handle is full-height");
        assert!(!scrollbar_can_scroll(597.0, 102.0), "no scroll when content fits");
        // Zero packs: the source's 1/1 special case, a full-handle rect.
        let (_, empty) = scrollbar_rects(rect, 0.0, 0.0);
        assert_eq!(empty[3], 594.0);
        assert!(empty.iter().all(|v| v.is_finite()), "no NaN rect");
        // C# stores `_maxViewSize` raw (`UIScrollbar.cs:77`): a negative max
        // clamps only the view to 0, keeps CanScroll true (`:49`) and gives
        // the 7 px handle (`(int)(587 * (0 / -5)) + 7`, `:93`).
        assert_eq!(clamp_view(597.0, -5.0), (0.0, -5.0));
        assert!(scrollbar_can_scroll(597.0, -5.0));
        let (_, neg) = scrollbar_rects(rect, 597.0, -5.0);
        assert_eq!(neg[3], 7.0);
        // The genuine overflow case is unchanged.
        let (_, tall) = scrollbar_rects(rect, 300.0, 600.0);
        assert_eq!(tall[3], (587.0f32 * 0.5).trunc() + 7.0);
    }

    #[test]
    fn scrollbar_handle_uses_the_inner_dimensions() {
        // `UIScrollbar.cs:93` with the P3 scrollbar rect (482, 454, 20, 392),
        // view = max_view = 1: inner y = 454 + 5, inner h = 392 - 10.
        let (bar, handle) = scrollbar_rects([482.0, 454.0, 20.0, 392.0], 1.0, 1.0);
        assert_eq!(bar, [482.0, 454.0, 20.0, 392.0]);
        assert_eq!(handle, [482.0, 459.0 - 3.0, 20.0, 382.0 + 7.0]);
    }

    /// `GetInnerDimensions()` is float (`UIScrollbar.cs:85-93`): only the
    /// final handle `(int)` truncates. A fractional list height must not be
    /// pre-truncated (it was, shifting the handle a pixel).
    #[test]
    fn w5_scrollbar_inner_dimensions_stay_float() {
        let rect = [100.0, 200.5, 20.0, 400.7];
        let (_, handle) = scrollbar_rects_at(rect, 1.0, 1.0, 0.0);
        // inner.Y = 205.5, inner.H = 390.7; (int)205.5 - 3 = 202,
        // (int)390.7 + 7 = 397.
        assert_eq!(handle[1], 202.0);
        assert_eq!(handle[3], 397.0);
        // The old pre-truncation would have given (int)200.5 -> 200.
        assert_ne!(handle[1], 200.0 - 3.0);
    }

    /// W4-g53 witness: `UIScrollbar.DrawSelf`'s handle hover
    /// (`UIScrollbar.cs:115-121`) — `Rectangle.Contains((int)mouse)` is
    /// inclusive left/top, exclusive right/bottom on the truncated pointer,
    /// and sound 12 fires only on the false→true edge.
    #[test]
    fn scrollbar_hover_ticks_the_truncated_pointer_and_edges() {
        // view/max = 0.5/1 over (100, 200, 20, 400): inner (105..590),
        // handle y = 200+5+390*0 - 3 = 202, h = 195+7 = 202 at pos 0.
        let rect = [100.0, 200.0, 20.0, 400.0];
        let handle = scrollbar_handle_at(rect, 195.0, 390.0, 0.0);
        // Inside: hover, edge fires from the idle latch.
        let mid = Vec2::new(handle[0] + 10.9, handle[1] + 4.9);
        assert_eq!(scrollbar_hover_tick(rect, 195.0, 390.0, 0.0, mid, false), (true, true));
        // Already hovering: no second sound.
        assert_eq!(scrollbar_hover_tick(rect, 195.0, 390.0, 0.0, mid, true), (true, false));
        // The exclusive right/bottom edges (`Rectangle.Contains`): the
        // truncated pointer AT the edge is out.
        let edge = Vec2::new(handle[0] + handle[2], handle[1] + handle[3]);
        assert_eq!(scrollbar_hover_tick(rect, 195.0, 390.0, 0.0, edge, true), (false, false));
        // Off the handle entirely: no hover, no edge.
        let off = Vec2::new(handle[0] - 5.0, handle[1]);
        assert_eq!(scrollbar_hover_tick(rect, 195.0, 390.0, 0.0, off, false), (false, false));
    }

    /// W4-g53 witness: the handle tint (`UIScrollbar.cs:123`) —
    /// `White * (dragging || hovering ? 1 : 0.85)`; the 0.85 multiply
    /// truncates 255*0.85 = 216.75 to 216.
    #[test]
    fn scrollbar_handle_tint_brightens_on_drag_or_hover() {
        let idle = scrollbar_handle_tint(false, false);
        assert_eq!(idle, [216.0 / 255.0; 4]);
        assert_eq!(scrollbar_handle_tint(true, false), [1.0; 4]);
        assert_eq!(scrollbar_handle_tint(false, true), [1.0; 4]);
        assert_eq!(scrollbar_handle_tint(true, true), [1.0; 4]);
    }
}
