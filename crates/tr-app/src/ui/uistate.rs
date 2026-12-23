//! The shared vanilla-UI kit behind the P6 front-end (`Main.menuMode == 888`):
//! the `UIElement` layout pass, the vanilla UI colour constants,
//! `Utils.DrawSplicedPanel` (with its `Utils.cs:2755` top-right quirk),
//! `UITextPanel`, `UIImageButton` and `UIColoredImageButton`.
//!
//! Screen-model ruling (plan §"Screen-model ruling"): this is an **immediate**
//! port — no retained `UIElement` tree, no `UserInterface`. What the P6 screens
//! share is the `UI/UIElement.cs:312-328` layout pass, ported once as pure code
//! (`resolve`), plus these draw helpers, the same shape as `ui/crafting.rs` /
//! `ui/panel.rs`. Every draw takes its sheets as `Option`s, so
//! `Lookups::default()` (every sheet `None`) draws nothing and panics nowhere
//! (Review Focus 7) — exactly like `ui/panel.rs`.

use tr_render::{SheetRect, SpriteRenderer};

use super::panel;
use super::text::push_font_text;
use crate::assets;

/// `StyleDimension` (`UIElement.cs` `StyleDimension`): `pixels + percent * parent`.
///
/// `GetValue(containerSize)` = `Pixels + Precent * containerSize`
/// (`StyleDimension.cs:19-22`) — the percent is a **fraction** (0.5 = 50%),
/// exactly like the C# field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub px: f32,
    pub pct: f32,
}

impl Style {
    /// `StyleDimension.FromPixelsAndPercent(px, pct)` (`StyleDimension.cs:34-37`).
    pub const fn new(px: f32, pct: f32) -> Self {
        Self { px, pct }
    }

    /// `StyleDimension.FromPixels` (`StyleDimension.cs:24-27`).
    pub const fn px(px: f32) -> Self {
        Self { px, pct: 0.0 }
    }

    /// `StyleDimension.FromPercent` (`StyleDimension.cs:29-32`).
    pub const fn pct(pct: f32) -> Self {
        Self { px: 0.0, pct }
    }
}

/// XNA/FNA `MathHelper.Clamp` is two comparisons — `if (value > max) value = max;
/// if (value < min) value = min;` — NOT `Math.Min`/`Math.Max` (which propagate a
/// NaN operand). Unlike Rust's `f32::clamp` this never panics: with `min > max`
/// the min wins, as in XNA; a NaN `value` fails both comparisons and stays NaN,
/// while a NaN `min` or `max` fails only its own comparison, so a finite value
/// comes back unchanged.
fn xna_clamp(value: f32, min: f32, max: f32) -> f32 {
    let mut v = value;
    if v > max {
        v = max;
    }
    if v < min {
        v = min;
    }
    v
}

/// `Main.PreDrawMenu`'s `num` (`Main.cs:53683-53700`): the menu's UI scale is
/// `screenHeight / 900f`, floored at 1; `SettingDontScaleMainMenuUp`
/// (`Main.cs:53691-53694`) forces 1. The C# then writes `Main.UIScale = num`
/// and runs `PlayerInput.SetZoom_UI()`, which sets `Main.screenWidth/Height`
/// to the *logical* size (`PlayerInput.cs:2537-2540`, `:2579-2587`). The
/// menu's y anchors (`num2`, the logo's 100 px, `array4` rows) are logical
/// pixels, exactly like the source.
pub fn menu_ui_scale_with(screen_h: f32, dont_scale_main_menu_up: bool) -> f32 {
    if dont_scale_main_menu_up {
        return 1.0;
    }
    (screen_h / 900.0).max(1.0)
}

/// [`menu_ui_scale_with`] with the port's default
/// `SettingDontScaleMainMenuUp = false` (the setting is not exposed; it rides
/// the unmodelled save keys, `settings.rs`).
pub fn menu_ui_scale(screen_h: f32) -> f32 {
    menu_ui_scale_with(screen_h, false)
}

/// `PlayerInput.SetZoom_UI`'s pointer half (`PlayerInput.cs:2579-2587`):
/// `Main.mouseX/Y = (int)(original * (1 / UIScale))`. The legacy menu hit
/// tests run against its logical boxes, so the physical winit pointer is
/// scaled by the reciprocal of [`menu_ui_scale`] and truncated toward zero
/// (the C# `(int)` cast) before [`crate::menu::Menu::update_hover`].
pub fn menu_pointer(pos: glam::Vec2, screen_h: f32) -> glam::Vec2 {
    let inv = 1.0 / menu_ui_scale(screen_h);
    // `Main.mouseX/Y = (int)(_originalMouse * scale)` (`PlayerInput.cs:2583-2584`).
    glam::Vec2::new((pos.x * inv).trunc(), (pos.y * inv).trunc())
}

/// The front-end grid (`Main.screenWidth/Height` after
/// `PlayerInput.SetZoom_UI`, `PlayerInput.cs:2585-2586`): the real backbuffer
/// scaled by `1 / menu_ui_scale` and truncated to whole logical pixels (the C#
/// `(int)` cast). Returns `(logical_w, logical_h, scale)`; `scale` stays
/// fractional — it is `Main.UIScale`, not a pixel size.
pub fn front_grid(real_w: f32, real_h: f32) -> (f32, f32, f32) {
    // c2078 — `Main.PreDrawMenu` assigns `UIScale = num` (`Main.cs:53696`),
    // which runs the setter: it clamps the value to `UIScaleMax =
    // Math.Max(1f, Math.Min(realH / 600f, realW / 800f))`
    // (`Main.cs:2762-2782`; [`crate::settings::ui_scale_max`]), so a narrow
    // tall window (800x1200) stays at scale 1 rather than 1.333.
    let scale = menu_ui_scale(real_h).min(crate::settings::ui_scale_max(real_w, real_h));
    let inv = 1.0 / scale;
    // `Main.screenWidth/Height = (int)(_originalScreen * scale)` (`:2585-2586`).
    ((real_w * inv).trunc(), (real_h * inv).trunc(), scale)
}

/// The resolved box of one element — `UIElement.GetDimensionsBasedOnParentDimensions`
/// (`UI/UIElement.cs:312-328`) at **zero margins** (every P6 element leaves them 0).
/// The full margin maths (`:323-324` inflate before the align shift, `Recalculate`
/// `:299-302` shrink after) lives in [`resolve_with_margins`]; this delegates to it
/// with `margin = [0; 4]`, so the two agree exactly at 0:
///
/// ```text
/// X = Left.GetValue(parentW) + parentX          (`UIElement.cs:315`)
/// Y = Top.GetValue(parentH) + parentY           (`UIElement.cs:316`)
/// W = Clamp(Width.GetValue(parentW), MinWidth, MaxWidth)   (`UIElement.cs:321`)
/// H = Clamp(Height.GetValue(parentH), MinHeight, MaxHeight) (`UIElement.cs:322`)
/// X += parentW*HAlign - W*HAlign                (`UIElement.cs:325`)
/// Y += parentH*VAlign - H*VAlign                (`UIElement.cs:326`)
/// ```
///
/// `parent` is the parent's INNER rect (`Recalculate`, `UI/UIElement.cs:293`);
/// `min_w/min_h/max_w` are the **resolved** pixel values — `MinWidth`/`MinHeight`
/// are `StyleDimension.Empty` (0) and `MaxWidth`/`MaxHeight` are
/// `StyleDimension.Fill` (`= parent width/height`, `UI/UIElement.cs:33-39`) by
/// default, so this wrapper passes `parent[2]`/`parent[3]` for the default
/// `Fill` clamps (`:317-322`).
///
/// The `UIList` parent special case (`UI/UIElement.cs:294-297`) lives in
/// [`resolve_in_list`]: an element whose `Parent` is a `UIList` resolves its
/// vertical styles against `float.MaxValue`, not the list's own height.
///
/// `padding` is this element's `(left, top, right, bottom)`. It does **not**
/// affect the outer rect — padding only shrinks what the element's own children
/// resolve against (`UI/UIElement.cs:304-308`), which `inner` below applies.
/// The returned rect is the element's OUTER rect (== `GetDimensions()` at 0
/// margins, `UI/UIElement.cs:391-394`).
#[allow(clippy::too_many_arguments)]
pub fn resolve(
    parent: [f32; 4],
    left: Style,
    top: Style,
    width: Style,
    height: Style,
    h_align: f32,
    v_align: f32,
    min_w: f32,
    min_h: f32,
    max_w: f32,
    padding: [f32; 4],
) -> [f32; 4] {
    // `MaxHeight = StyleDimension.Fill` (`UIElement.cs:35`): the default height
    // clamp is the PARENT height, not infinity (`:317-322`). K10-33.
    resolve_with_max_h(parent, left, top, width, height, h_align, v_align, min_w, min_h, max_w, parent[3], padding)
}

/// [`resolve_with_margins`] at zero margins — the shape every P6 caller uses.
#[allow(clippy::too_many_arguments)]
pub fn resolve_with_max_h(
    parent: [f32; 4],
    left: Style,
    top: Style,
    width: Style,
    height: Style,
    h_align: f32,
    v_align: f32,
    min_w: f32,
    min_h: f32,
    max_w: f32,
    max_h: f32,
    padding: [f32; 4],
) -> [f32; 4] {
    resolve_with_margins(
        parent, left, top, width, height, h_align, v_align, min_w, min_h, max_w, max_h, [0.0; 4], padding,
    )
}

/// [`resolve`] with the element's margins — the faithful `Recalculate` head
/// (`UI/UIElement.cs:291-310`):
///
/// ```text
/// outer = GetDimensionsBasedOnParentDimensions(parent)   // :298
/// // inside :312-327 the clamp uses Min/MaxWidth.GetValue(parentW) (:317-320),
/// // then the size INFLATES by the margins BEFORE the align shift:
/// W += MarginLeft + MarginRight                          // :323
/// H += MarginTop + MarginBottom                          // :324
/// X += parentW*HAlign - W*HAlign                         // :325 (W already inflated)
/// Y += parentH*VAlign - H*VAlign                         // :326
/// // back in Recalculate the margins SHRINK the box to `_dimensions`:
/// X += MarginLeft;  Y += MarginTop                       // :299-300
/// W -= MarginLeft + MarginRight                          // :301
/// H -= MarginTop + MarginBottom                          // :302
/// ```
///
/// `margin` is `(left, top, right, bottom)`. The inflate/subtract pair is NOT a
/// no-op with `HAlign`/`VAlign != 0`: the alignment sees the inflated size, so a
/// centred margin box shifts by half the margin total before the shrink — ported
/// in that order, never folded away. At `margin == [0; 4]` this is bit-identical
/// to the old margin-free `resolve` (the `+ 0.0`/`- 0.0` steps are exact for
/// every finite float). The returned rect is `_dimensions` (== `GetDimensions()`),
/// the outer-minus-margins box the C# hit-tests (`ContainsPoint` :360-363).
#[allow(clippy::too_many_arguments)]
pub fn resolve_with_margins(
    parent: [f32; 4],
    left: Style,
    top: Style,
    width: Style,
    height: Style,
    h_align: f32,
    v_align: f32,
    min_w: f32,
    min_h: f32,
    max_w: f32,
    max_h: f32,
    margin: [f32; 4],
    padding: [f32; 4],
) -> [f32; 4] {
    // `UIElement.cs:315-316`.
    let mut x = left.px + left.pct * parent[2] + parent[0];
    let mut y = top.px + top.pct * parent[3] + parent[1];
    // `UIElement.cs:317-322`: the min/max clamp happens BEFORE the margin inflate
    // and BEFORE the alignment — the clamp bounds the *content* size, not the
    // margin box.
    let mut w = xna_clamp(width.px + width.pct * parent[2], min_w, max_w);
    let mut h = xna_clamp(height.px + height.pct * parent[3], min_h, max_h);
    // `UIElement.cs:323-324` — inflate to the margin box.
    w += margin[0] + margin[2];
    h += margin[1] + margin[3];
    // `UIElement.cs:325-326` — align the INFLATED box.
    x += parent[2] * h_align - w * h_align;
    y += parent[3] * v_align - h * v_align;
    // `UIElement.cs:299-302` — shrink back to `_dimensions`.
    x += margin[0];
    y += margin[1];
    w -= margin[0] + margin[2];
    h -= margin[1] + margin[3];
    let _ = padding; // padding affects only `inner` (`UIElement.cs:304-308`), not the outer rect.
    [x, y, w, h]
}

/// An element whose `Parent` is a `UIList` — the ∞-height parent
/// (`UI/UIElement.cs:294-297`):
///
/// ```text
/// CalculatedStyle parentDimensions = Parent.GetInnerDimensions();
/// if (Parent is UIList) parentDimensions.Height = float.MaxValue;
/// ```
///
/// Only the **height** is replaced, before the element's styles resolve, so a
/// percent/`VAlign` vertical style sees `float.MaxValue` and the resolved
/// height stays whatever the element's own `Height` style asks for (the list's
/// rows are pixel-height cards). `parent` is the list's inner rect.
#[allow(clippy::too_many_arguments)]
pub fn resolve_in_list(
    parent: [f32; 4],
    left: Style,
    top: Style,
    width: Style,
    height: Style,
    h_align: f32,
    v_align: f32,
    min_w: f32,
    min_h: f32,
    max_w: f32,
    padding: [f32; 4],
) -> [f32; 4] {
    // `parentDimensions.Height = float.MaxValue` (`:296`).
    let infinite = [parent[0], parent[1], parent[2], f32::MAX];
    // `MaxHeight` defaults to `StyleDimension.Fill` = the parent height
    // (`UIElement.cs:33-39`) — with the ∞ parent that is `float.MaxValue`, which
    // is what `resolve` already clamps against.
    resolve(infinite, left, top, width, height, h_align, v_align, min_w, min_h, max_w, padding)
}

/// `UIList.RecalculateChildren`'s inner-height total (`UIList.cs:118-130`):
/// every item's outer height plus one `ListPadding` **per item** — including
/// the last (`:127`'s `num += GetOuterDimensions().Height + num2` runs for
/// every row, so the trailing padding is part of `_innerListHeight` and is
/// scrollable). The single-item list drops the padding (`:124`'s
/// `num2 = (Count == 1) ? 0 : ListPadding`); an empty list totals 0.
/// `UIScrollbar.SetView` receives this as `maxViewSize`
/// (`UIList.UpdateScrollbar`, `:132-137`).
pub fn list_total_height(row_heights: &[f32], list_padding: f32) -> f32 {
    let mut num = 0.0f32;
    for &h in row_heights {
        let num2 = if row_heights.len() == 1 { 0.0 } else { list_padding };
        num += h + num2;
    }
    num
}

/// The element's inner rect = outer − padding (`UIElement.GetInnerDimensions`,
/// the `Recalculate` tail `UI/UIElement.cs:304-308`).
pub fn inner(rect: [f32; 4], padding: [f32; 4]) -> [f32; 4] {
    [
        rect[0] + padding[0],
        rect[1] + padding[1],
        rect[2] - padding[0] - padding[2],
        rect[3] - padding[1] - padding[3],
    ]
}

// --- The vanilla UI colours the P6 screens share (bytes, pre-`tint`) ---------

/// `Main.OurFavoriteColor = new Color(255, 231, 69)` (`Main.cs:892`).
pub const OUR_FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];

/// `Colors.FancyUIFatButtonMouseOver = Main.OurFavoriteColor` (`ID/Colors.cs:91`).
pub const FANCY_UI_FAT_BUTTON_MOUSE_OVER: [u8; 4] = OUR_FAVORITE_COLOR;

/// `Colors.InventoryDefaultColor = new Color(63, 65, 151, 255)` (`ID/Colors.cs:93`).
pub const INVENTORY_DEFAULT_COLOR: [u8; 4] = [63, 65, 151, 255];

/// `Main.mcColor = new Color(1f, 0.6f, 0f)` (`Main.cs:984`) — the mediumcore
/// card colour; `(byte)(0.6f * 255) = 153`.
pub const MC_COLOR: [u8; 4] = [255, 153, 0, 255];

/// `Main.hcColor = new Color(1f, 0.15f, 0.1f)` (`Main.cs:986`) — the hardcore
/// card colour; XNA `(byte)` truncation: `(byte)(0.15f*255) = 38`, `(byte)(0.1f*255) = 25`.
pub const HC_COLOR: [u8; 4] = [255, 38, 25, 255];

/// `Main.creativeModeColor = Color.Lerp(Color.HotPink, Color.White, 0.1f)`
/// (`Main.cs:988`) — the Journey card colour; `Lerp` truncates per channel:
/// `(105 + (255-105)*0.1f) = 120`, `(180 + (255-180)*0.1f) = 187.5 -> 187`.
pub const CREATIVE_MODE_COLOR: [u8; 4] = [255, 120, 187, 255];

/// `Main.legendaryModeColor = Color.LimeGreen` (`Main.cs:990`).
#[allow(dead_code)] // Parked: the legendary-difficulty UI (its consumer) is not ported yet.
pub const LEGENDARY_MODE_COLOR: [u8; 4] = [50, 205, 50, 255];

/// `Color.Lerp(White, (63,65,151), 0.85) * 0.9` — the creation-screen
/// separators (`UICharacterCreation.cs:448,779`, `UIWorldCreation.cs:309`).
/// XNA truncates to bytes after each step: `Lerp -> (91, 93, 166, 255)`,
/// `*0.9 -> (81, 83, 149, 229)`.
pub const CREATION_SEPARATOR_COLOR: [u8; 4] = [81, 83, 149, 229];

// --- Utils.DrawSplicedPanel --------------------------------------------------

/// `Utils.DrawSplicedPanel` (`Utils.cs:2743-2762`): the 9-piece table for a
/// `(x, y, w, h)` box and `(left, right, top, bottom)` slice depths. Returns
/// `(dest, src)` — the source rects are on a `sheet_w x sheet_h` sheet, exactly
/// the `texture.Width`/`texture.Height` the original reads (`Utils.cs:2754-2761`).
///
/// Ported **including** the `:2755` quirk (Review Focus 5): the third draw (the
/// top-right corner) takes its destination size as `(topEnd, rightEnd)` — width
/// `topEnd`, height `rightEnd` — while every other corner uses its own ends.
/// Shape-neutral at the 10/10/10/10 calls P6 makes, reproduced literally so an
/// asymmetric call stays faithful (don't "fix" the source, P4 Uncertainty-9
/// precedent). The box is clamped to at least `left+right` x `top+bottom`
/// first (`Utils.cs:2745-2752`).
///
/// `DrawSplicedPanel` takes `int x, y, w, h` (`Utils.cs:2743`), so the
/// caller's float box is truncated toward zero (the C# `(int)` cast) before
/// the nine pieces are computed.
pub fn spliced_rects(
    rect: [f32; 4],
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    sheet_w: f32,
    sheet_h: f32,
) -> ([[f32; 4]; 9], [[f32; 4]; 9]) {
    let [x, y, w0, h0] = rect;
    // `int x, y, w, h` (`Utils.cs:2743`): truncate the caller's float box.
    let x = x.trunc();
    let y = y.trunc();
    let w0 = w0.trunc();
    let h0 = h0.trunc();
    // `if (w < leftEnd + rightEnd) w = leftEnd + rightEnd;` (`Utils.cs:2745-2748`).
    let w = w0.max(left + right);
    // `if (h < topEnd + bottomEnd) h = topEnd + bottomEnd;` (`Utils.cs:2749-2752`).
    let h = h0.max(top + bottom);
    let mid_w = w - left - right;
    let mid_h = h - top - bottom;
    let smid_w = sheet_w - left - right;
    let smid_h = sheet_h - top - bottom;
    let dst = [
        // `new Rectangle(x, y, leftEnd, topEnd)` (`:2753`).
        [x, y, left, top],
        // `new Rectangle(x + leftEnd, y, w - leftEnd - rightEnd, topEnd)` (`:2754`).
        [x + left, y, mid_w, top],
        // `Utils.cs:2755` — the quirk: destination `(x + w - rightEnd, y, topEnd,
        // rightEnd)` — `topEnd` WIDE, not `rightEnd`.
        [x + w - right, y, top, right],
        // `new Rectangle(x, y + topEnd, leftEnd, h - topEnd - bottomEnd)` (`:2756`).
        [x, y + top, left, mid_h],
        // `new Rectangle(x + leftEnd, y + topEnd, w - ..., h - ...)` (`:2757`).
        [x + left, y + top, mid_w, mid_h],
        // `new Rectangle(x + w - rightEnd, y + topEnd, rightEnd, h - ...)` (`:2758`).
        [x + w - right, y + top, right, mid_h],
        // `new Rectangle(x, y + h - bottomEnd, leftEnd, bottomEnd)` (`:2759`).
        [x, y + h - bottom, left, bottom],
        // `new Rectangle(x + leftEnd, y + h - bottomEnd, w - ..., bottomEnd)` (`:2760`).
        [x + left, y + h - bottom, mid_w, bottom],
        // `new Rectangle(x + w - rightEnd, y + h - bottomEnd, rightEnd, bottomEnd)` (`:2761`).
        [x + w - right, y + h - bottom, right, bottom],
    ];
    let src = [
        [0.0, 0.0, left, top],                          // (`:2753`)
        [left, 0.0, smid_w, top],                       // (`:2754`)
        [sheet_w - right, 0.0, right, top],             // (`:2755` — source is the normal top-right slice)
        [0.0, top, left, smid_h],                       // (`:2756`)
        [left, top, smid_w, smid_h],                    // (`:2757`)
        [sheet_w - right, top, right, smid_h],          // (`:2758`)
        [0.0, sheet_h - bottom, left, bottom],          // (`:2759`)
        [left, sheet_h - bottom, smid_w, bottom],       // (`:2760`)
        [sheet_w - right, sheet_h - bottom, right, bottom], // (`:2761`)
    ];
    (dst, src)
}

/// One atlas sprite from a sub-rectangle `src` (the sheet's own pixels) at `dst`
/// (`[x, y, w, h]`). Zero-sized pieces draw nothing (`Utils.DrawSplicedPanel`
/// hands XNA degenerate rectangles at the clamped 20 px boxes; XNA skips them).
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

/// `Utils.DrawSplicedPanel` (`Utils.cs:2743-2762`, the draw). `sheet == None`
/// draws nothing, so `Lookups::default()` is safe (Review Focus 7).
#[allow(clippy::too_many_arguments)]
pub fn draw_spliced_panel(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<SheetRect>,
    rect: [f32; 4],
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    color: [f32; 4],
) {
    let Some(sheet) = sheet else { return };
    let (dst, src) = spliced_rects(
        rect,
        left,
        right,
        top,
        bottom,
        sheet.width as f32,
        sheet.height as f32,
    );
    for i in 0..9 {
        push_sheet(r, lookups, &sheet, dst[i], src[i], color);
    }
}

// --- UITextPanel -------------------------------------------------------------

/// `UIPanel.BorderColor = Color.Black` (`UIPanel.cs:18`).
pub const TEXT_PANEL_BORDER: [u8; 4] = [0, 0, 0, 255];

/// `UIPanel.BackgroundColor = new Color(63, 82, 151) * 0.7f` (`UIPanel.cs:20`),
/// XNA byte truncation: `(44, 57, 105, 178)`.
pub const TEXT_PANEL_BG: [u8; 4] = [44, 57, 105, 178];

/// `FadedMouseOver`'s panel background, `new Color(73, 94, 171)`
/// (`UICharacterSelect.cs:125`).
pub const FADED_MOUSE_OVER_BG: [u8; 4] = [73, 94, 171, 255];

/// `FadedMouseOut`'s restore on the character-creation panels,
/// `new Color(63, 82, 151) * 0.8f` (`UICharacterCreation.cs:1260`), XNA byte
/// truncation: `(50, 65, 120, 204)`. The character select's twin restores
/// `*0.7` (`UICharacterSelect.cs:131`), so the shared fat style cannot serve
/// both screens.
pub const TEXT_PANEL_BG_AFTER_HOVER_OUT: [u8; 4] = [50, 65, 120, 204];

/// The `FadedMouseOut` background of the four K9 panels, `new Color(63, 82,
/// 151) * 0.8f` (`UIReportsPage.cs:226`, `UIResourcePackSelectionMenu.cs:503`,
/// `UIResourcePackInfoMenu.cs:184`, `UIWorkshopHub.cs:316`).
/// XNA byte truncation: `(50, 65, 120, 204)`. Note `UICharacterSelect.cs:
/// 129-133` restores `* 0.7f` (the ctor colour) - that screen does NOT use
/// this constant. Same byte value as `TEXT_PANEL_BG_AFTER_HOVER_OUT`.
pub const FADED_MOUSE_OUT_BG: [u8; 4] = [50, 65, 120, 204];

/// `UITextPanel<T>` (`UITextPanel.cs`): a 9-slice `UIPanel` (default
/// `BackgroundColor = (63,82,151)*0.7`, `BorderColor = Black`, `UIPanel.cs:18,20`)
/// plus the large-font label. `text_w` is the caller-measured **unscaled**
/// string width — `Font.MeasureString(text).X` on the **Death** font when
/// `large`, the Mouse font otherwise (`UITextPanel.cs:80-90`); every use of
/// it applies `_textScale` exactly once, like `_textSize` does (`:132`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextPanelStyle {
    /// `_textScale` (`UITextPanel.cs:12`).
    pub text_scale: f32,
    /// `_isLarge` — Death font when true, Mouse font otherwise (`:80-90`).
    pub large: bool,
    /// `SetPadding` (`UIPanel.cs:30-33`; the panel default is the 12 px corner,
    /// the P6 text panels set 15).
    pub padding: f32,
    /// `BackgroundColor` (pre-tint bytes; `UIPanel.cs:20`).
    pub bg: [u8; 4],
    /// `BorderColor` (pre-tint bytes; `UIPanel.cs:18`).
    pub border: [u8; 4],
}

/// The `SetText` minimum sizes (`UITextPanel.cs:132-134`): `MinWidth =
/// _textSize.X + PaddingLeft + PaddingRight`, `MinHeight =
/// (32 if large else 16)*scale + PaddingTop + PaddingBottom`, applied to the
/// caller-resolved hint box (the rect the layout pass produced). The C# clamps
/// the *width* through the layout pass; here the hint box already carries the
/// width the caller wants, so only the `SetText` minimums can grow it. A zero
/// width hint therefore yields exactly `MinWidth` — the `UI.Keybindings` title
/// plate (`ui/manage_controls.rs`) sets no `Width` (`UIManageControls.cs:253-258`)
/// and relies on this.
pub fn text_panel_rect(style: &TextPanelStyle, text_w: f32, box_hint: [f32; 4]) -> [f32; 4] {
    // `this._textSize = new Vector2(MeasureString(text).X, large ? 32f : 16f) * textScale;` (`:132`).
    let text_size_x = text_w * style.text_scale;
    let text_h = (if style.large { 32.0 } else { 16.0 }) * style.text_scale;
    let min_w = text_size_x + style.padding * 2.0; // `:133`
    let min_h = text_h + style.padding * 2.0; // `:134`
    [
        box_hint[0],
        box_hint[1],
        box_hint[2].max(min_w),
        box_hint[3].max(min_h),
    ]
}

/// `DynamicSpriteFont.DrawString` through the panel's font slot (`UITextPanel.cs:80-90`):
/// Death font for `large`, Mouse font otherwise; the built-in bitmap font when
/// the retail fonts are absent (`Lookups::default()`, Review Focus 7).
fn panel_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    large: bool,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &str,
) {
    let font = if large {
        lookups.death_font.as_ref()
    } else {
        lookups.ui_font.as_ref()
    };
    match font {
        Some(f) => push_font_text(r, f, x, y, scale, color, text),
        None => r.push_text(x, y, scale, color, text),
    }
}

/// The `(background, border)` pair [`draw_text_panel`] draws with: a hovered
/// frame swaps in `FadedMouseOver`'s bg (`(73, 94, 171)`) and
/// `Colors.FancyUIFatButtonMouseOver`, the same pair on
/// `UICharacterSelect.cs:122-127` and the four K9 screens; idle keeps
/// `style`'s own pair (the caller's `FadedMouseOut` restore). Split out of the
/// draw so the swap is assertable without a renderer.
fn text_panel_colors(style: &TextPanelStyle, hover: bool) -> ([u8; 4], [u8; 4]) {
    if hover {
        (FADED_MOUSE_OVER_BG, FANCY_UI_FAT_BUTTON_MOUSE_OVER)
    } else {
        (style.bg, style.border)
    }
}

/// `UITextPanel.DrawSelf` (`UITextPanel.cs:137-144`) + `DrawText` (`:162-169`):
/// the `UIPanel` 9-slice (background then border, `UIPanel.cs:68-76`), then the
/// label. `hover` swaps the colours to `FadedMouseOver` (bg `(73, 94, 171)`,
/// border `Colors.FancyUIFatButtonMouseOver` — the same pair on
/// `UICharacterSelect.cs:122-127` and the four K9 screens); idle keeps
/// `style`'s own pair (the caller's `FadedMouseOut` restore, which is 0.7 on
/// character select and 0.8 on the K9 screens). Missing sheets/fonts draw
/// what they can and panic nowhere (Review Focus 7).
#[allow(clippy::too_many_arguments)]
pub fn draw_text_panel(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    style: &TextPanelStyle,
    text: &str,
    text_w: f32,
    hover: bool,
) {
    // `UIPanel.DrawSelf` (`UIPanel.cs:68-76`), coloured by the hover state.
    let (bg, border) = text_panel_colors(style, hover);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, rect, super::color::tint(bg));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, rect, super::color::tint(border));

    // `TextDrawPosition` (`UITextPanel.cs:92-108`): centred horizontally inside
    // the inner dimensions (`TextHAlign = 0.5`, `:22`) against the scaled
    // `_textSize.X` (`:132`), then shifted up by `2*scale` (small, `:105`) or
    // `10*scale*scale` (large, `:101`).
    let pad = style.padding;
    let inner = inner(rect, [pad, pad, pad, pad]);
    let text_size_x = text_w * style.text_scale;
    let tx = inner[0] + (inner[2] - text_size_x) * 0.5;
    let ty = inner[1]
        - if style.large {
            10.0 * style.text_scale * style.text_scale
        } else {
            2.0 * style.text_scale
        };
    // `DrawText` (`:162-169`): `TextColor` defaults to White (`:18`).
    let white = [1.0, 1.0, 1.0, 1.0];
    if style.large {
        // `Utils.DrawBorderStringBig` (`Utils.cs:2682-2698`): nine black passes
        // at `i, j ∈ {-1, 0, 1}` (the centre (0,0) included), then the colour
        // on top.
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                panel_text(
                    r,
                    lookups,
                    true,
                    tx + dx as f32,
                    ty + dy as f32,
                    style.text_scale,
                    [0.0, 0.0, 0.0, 1.0],
                    text,
                );
            }
        }
        panel_text(r, lookups, true, tx, ty, style.text_scale, white, text);
    } else {
        // `Utils.DrawBorderString` (`Utils.cs:2671-2680`) at its
        // `ChatManager.DrawColorCodedStringWithShadow` spread of 1.5
        // (`ChatManager.cs:335-345`, directions `:30-36`): four black
        // passes at ±1.5, then the colour (K8-15).
        for [dx, dy] in super::text::BORDER_STRING_SHADOW {
            panel_text(
                r,
                lookups,
                false,
                tx + dx,
                ty + dy,
                style.text_scale,
                [0.0, 0.0, 0.0, 1.0],
                text,
            );
        }
        panel_text(r, lookups, false, tx, ty, style.text_scale, white, text);
    }
}

/// The stateful `UITextPanel` draw for the screens whose C# `FadedMouseOut`
/// restores a different colour than the ctor default (`UIReportsPage.cs:226`,
/// `UIResourcePackSelectionMenu.cs:503`, `UIResourcePackInfoMenu.cs:184`,
/// `UIWorkshopHub.cs:316`). The C# panel's `BackgroundColor`
/// is a field: it starts at `UIPanel.cs:20`'s `(63,82,151)*0.7`, becomes
/// `(73,94,171)` while hovered, and settles at `(63,82,151)*0.8` after the
/// first `FadedMouseOut`. `faded` is that persisted "has left the mouse"
/// latch; it flips on the hover edge so the pre-hover 0.7 and post-hover 0.8
/// are both reproduced.
/// The `FadedMouseOut` latch's next value: a hover latches the panel as
/// faded, and once faded it stays faded — the C# `BackgroundColor` is a
/// field, not a per-frame expression (`UIReportsPage.cs:226`).
pub fn faded_after(faded: bool, hover: bool) -> bool {
    faded || hover
}

/// The background the panel draws with: the caller's ctor colour until the
/// latch flips, then [`FADED_MOUSE_OUT_BG`]. A hovered frame additionally
/// overlays [`FADED_MOUSE_OVER_BG`] inside [`draw_text_panel`].
pub fn faded_panel_bg(ctor_bg: [u8; 4], faded: bool) -> [u8; 4] {
    if faded {
        FADED_MOUSE_OUT_BG
    } else {
        ctor_bg
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_faded_text_panel(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    style: &TextPanelStyle,
    text: &str,
    text_w: f32,
    faded: &mut bool,
    mouse: glam::Vec2,
) {
    let hover = super::in_rect(mouse, rect);
    *faded = faded_after(*faded, hover);
    let mut resolved = *style;
    resolved.bg = faded_panel_bg(style.bg, *faded);
    draw_text_panel(r, lookups, rect, &resolved, text, text_w, hover);
}

// --- UIImageButton -----------------------------------------------------------

/// `this.Color * (base.IsMouseHovering ? this._visibilityActive :
/// this._visibilityInactive)` (`UIImageButton.cs:51`): `_visibilityActive = 1f`,
/// `_visibilityInactive = 0.4f` (`:13-15`). Split out of the draw so the dim is
/// assertable without a renderer (`#[allow(dead_code)]` only because its sole
/// caller, the parked [`draw_image_button`], is itself allowed).
#[allow(dead_code)]
fn image_button_tint(tint: [f32; 4], hover: bool) -> [f32; 4] {
    if hover {
        tint
    } else {
        [
            tint[0] * 0.4,
            tint[1] * 0.4,
            tint[2] * 0.4,
            tint[3] * 0.4,
        ]
    }
}

/// `UIImageButton.DrawSelf` (`UIImageButton.cs:48-56`): the `_texture`'s
/// `_frame` sub-rect (`None` = whole sheet) at `rect`'s position, drawn at the
/// frame's own pixel size — `spriteBatch.Draw(tex, dimensions.Position(),
/// _frame, color)` has no destination rectangle, so XNA never stretches the
/// frame to the element's resolved width/height ([`image_button_dst`]; the
/// element is sized from `_frame` at `:31-32`, so the common case rect ==
/// frame is unchanged) — tinted by `image_button_tint`; on hover the
/// `_borderTexture`'s `_borderFrame` sub-rect drawn *over* the base in
/// `BorderColor` (`:25`, `:52-55`, default `Color.White`), likewise at its
/// frame's native size. `None` sheets draw nothing.
///
/// Parked (no caller yet — the card buttons use the text-button path), but its
/// colour decision lives in [`image_button_tint`], which `mod tests` pins.
#[allow(dead_code)]
#[allow(clippy::too_many_arguments)]
pub fn draw_image_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<SheetRect>,
    frame: Option<[u32; 4]>,
    rect: [f32; 4],
    hover_sheet: Option<SheetRect>,
    border_frame: Option<[u32; 4]>,
    hover: bool,
    tint: [f32; 4],
    border_color: [f32; 4],
) {
    // `this.Color * (base.IsMouseHovering ? this._visibilityActive : this._visibilityInactive)`
    // (`:51`); `_visibilityActive = 1f`, `_visibilityInactive = 0.4f` (`:13-15`).
    let base = image_button_tint(tint, hover);
    if let Some(sheet) = sheet {
        let uv = image_button_uv(lookups, &sheet, frame);
        let dst = image_button_dst(rect, &sheet, frame);
        r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, base);
    }
    // `if (this._borderTexture != null && base.IsMouseHovering)` (`:52-55`):
    // `spriteBatch.Draw(_borderTexture.Value, dimensions.Position(), _borderFrame, BorderColor)`.
    if hover {
        if let Some(border) = hover_sheet {
            let uv = image_button_uv(lookups, &border, border_frame);
            let dst = image_button_dst(rect, &border, border_frame);
            r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, border_color);
        }
    }
}

/// The source uv for `spriteBatch.Draw(tex, position, _frame | _borderFrame,
/// color)` (`UIImageButton.cs:51,54`): the frame sub-rect inside the sheet, or
/// the whole sheet when the frame is `null` (`_frame`/`_borderFrame`,
/// `:19-21`, are `Rectangle?` defaults). `assets::uv_rect` clamps the frame
/// to the sheet (atlas neighbour guard).
#[allow(dead_code)]
fn image_button_uv(
    lookups: &assets::Lookups,
    sheet: &SheetRect,
    frame: Option<[u32; 4]>,
) -> [f32; 4] {
    match frame {
        Some([fx, fy, fw, fh]) => {
            assets::uv_rect(sheet, lookups.atlas_size, fx as i32, fy as i32, fw, fh)
        }
        None => lookups.hud_uv(Some(sheet)).unwrap_or([0.0; 4]),
    }
}

/// The destination `[x, y, w, h]` of `spriteBatch.Draw(tex, position, frame |
/// null, color)` (`UIImageButton.cs:51,54`): the overload without a
/// destination rectangle draws the source frame (or the whole sheet when the
/// frame is `null`) at its **native pixel size** at `dimensions.Position()` —
/// XNA never stretches it to the element's resolved width/height. Split out of
/// the draw so `mod tests` can pin it without a renderer.
#[allow(dead_code)]
fn image_button_dst(rect: [f32; 4], sheet: &SheetRect, frame: Option<[u32; 4]>) -> [f32; 4] {
    let (w, h) = match frame {
        Some([_, _, fw, fh]) => (fw as f32, fh as f32),
        None => (sheet.width as f32, sheet.height as f32),
    };
    [rect[0], rect[1], w, h]
}

// --- UIColoredImageButton ----------------------------------------------------

/// The top-left `[x, y, w, h]` of a centre-origin sprite: the C# draws at
/// `position = dimensions.Position() + dimensions.Size() / 2f` (`:71`) with
/// origin `tex.Size() / 2f` (`:72-89`), so the sprite's top-left is the centre
/// minus half its own sheet — not the element rect's corner.
fn centred_dst(cx: f32, cy: f32, w: f32, h: f32) -> [f32; 4] {
    [cx - w * 0.5, cy - h * 0.5, w, h]
}

/// One centre-origin sprite from a whole sheet (`UIColoredImageButton.cs:
/// 79-96`): `spriteBatch.Draw(tex, position, null, color, 0f, tex.Size() / 2f,
/// scale, ...)` with `position = dimensions.Position() + dimensions.Size() /
/// 2f` (`:73`). XNA's origin is unscaled, so the destination is
/// `size * scale` centred on `(cx, cy)`.
fn push_centred(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: &SheetRect,
    cx: f32,
    cy: f32,
    scale: f32,
    color: [f32; 4],
) {
    let uv = lookups.hud_uv(Some(sheet)).unwrap_or([0.0; 4]);
    let dst = centred_dst(
        cx,
        cy,
        sheet.width as f32 * scale,
        sheet.height as f32 * scale,
    );
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, color);
}

/// `UIColoredImageButton.DrawSelf`'s scale (`UIColoredImageButton.cs:74-78`):
/// `float scale = 1f; if (RescaleToSize) scale = dimensions.Width /
/// _backPanelTexture.Size().X;`. `back` is `_backPanelTexture` (the
/// SmallPanel/CategoryPanel picked by `isSmall`, `:37-44`); a missing sheet
/// cannot occur in the C# and keeps scale 1, as does a zero width.
fn colored_button_scale(rect: [f32; 4], back: Option<SheetRect>, rescale_to_size: bool) -> f32 {
    match (rescale_to_size, back) {
        (true, Some(back)) if back.width > 0 => rect[2] / back.width as f32,
        _ => 1.0,
    }
}

/// `UIColoredImageButton.DrawSelf` (`UIColoredImageButton.cs:70-97`) with the
/// default `RescaleToSize = false` (`:31`): the wrapper for the callers whose
/// button keeps scale 1. The full form with the `RescaleToSize` flag is
/// [`draw_colored_image_button_scaled`].
#[allow(clippy::too_many_arguments)]
pub fn draw_colored_image_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    small: bool,
    rect: [f32; 4],
    middle: Option<SheetRect>,
    icon: Option<SheetRect>,
    icon_color: [u8; 4],
    selected: bool,
    hovered: bool,
) {
    draw_colored_image_button_scaled(
        r, lookups, small, rect, middle, icon, icon_color, selected, hovered, false,
    );
}

/// `UIColoredImageButton.DrawSelf` (`UIColoredImageButton.cs:70-97`): the back
/// panel (`:79`), then the border sheet when **hovered** (`:81-84`), then the
/// highlight sheet when **selected** (`:85-88`), then the middle texture
/// (`:89-92`), then the tinted icon (`:93-96`) — all centre-origin at
/// `rect`'s centre. `rescale_to_size` is `RescaleToSize` (`:31`, `:74-78`):
/// when true every sprite's scale is `dimensions.Width /
/// _backPanelTexture.Size().X` = `rect[2] / back.width`; its origin stays
/// `tex.Size() / 2f`, so the dst is `size * scale`. The back panel dims to
/// `Color.White * 0.4` when not hovered (`:79`, `:25`); the
/// border/highlight/middle/icon draw at full strength. Missing sheets draw
/// nothing (Review Focus 7). The five draws' order and tints are the pure
/// [`colored_button_sprites`] list, which `mod tests` asserts.
#[allow(clippy::too_many_arguments)]
pub fn draw_colored_image_button_scaled(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    small: bool,
    rect: [f32; 4],
    middle: Option<SheetRect>,
    icon: Option<SheetRect>,
    icon_color: [u8; 4],
    selected: bool,
    hovered: bool,
    rescale_to_size: bool,
) {
    // `Vector2 position = dimensions.Position() + new Vector2(dimensions.Width,
    // dimensions.Height) / 2f;` (`:73`).
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    for (sheet, scale, color) in colored_button_sprites(
        lookups,
        small,
        rect,
        middle.as_ref(),
        icon.as_ref(),
        icon_color,
        selected,
        hovered,
        rescale_to_size,
    ) {
        if let Some(sheet) = sheet {
            push_centred(r, lookups, sheet, cx, cy, scale, color);
        }
    }
}

/// The five `spriteBatch.Draw` calls of `UIColoredImageButton.DrawSelf`
/// (`UIColoredImageButton.cs:79-96`) in draw order, as `(sheet, scale, color)`
/// — a `None` sheet is a call the C# does not make this frame (missing
/// texture, not hovered, not selected). Pure so `mod tests` can pin the order
/// and tints without a renderer:
/// 1. back panel (`:79`), `Color.White * (IsMouseHovering ? _visibilityActive :
///    _visibilityInactive)` (`:25`, `:79`);
/// 2. border (`:81-84`) only when `_hovered`, `Color.White`;
/// 3. highlight (`:85-88`) only when `_selected`, `Color.White`;
/// 4. middle texture (`:89-92`), `Color.White`;
/// 5. icon (`:93-96`), `_color` (the caller's tint).
/// Every sprite takes the same `scale` (`:74-78`, [`colored_button_scale`]).
fn colored_button_sprites<'a>(
    lookups: &'a assets::Lookups,
    small: bool,
    rect: [f32; 4],
    middle: Option<&'a SheetRect>,
    icon: Option<&'a SheetRect>,
    icon_color: [u8; 4],
    selected: bool,
    hovered: bool,
    rescale_to_size: bool,
) -> [(Option<&'a SheetRect>, f32, [f32; 4]); 5] {
    // The back panel: SmallPanel 32x32 vs CategoryPanel 44x44 (`:37-44`).
    let back = if small {
        lookups.cc_small_panel.as_ref()
    } else {
        lookups.cc_panel.as_ref()
    };
    // `float scale = 1f; if (RescaleToSize) scale = dimensions.Width /
    // _backPanelTexture.Size().X;` (`:74-78`).
    let scale = colored_button_scale(rect, back.copied(), rescale_to_size);
    // `Color.White * (IsMouseHovering ? _visibilityActive : _visibilityInactive)`
    // (`:79`; `_visibilityActive = 1f`, `_visibilityInactive = 0.4f`, `:23-25`).
    let a = if hovered { 1.0 } else { 0.4 };
    // `:81-84` — SmallPanelBorder vs CategoryPanelBorder (`:48-55`).
    let border = if small {
        lookups.cc_small_panel_border.as_ref()
    } else {
        lookups.cc_panel_border.as_ref()
    };
    [
        (back, scale, [a, a, a, a]),
        (if hovered { border } else { None }, scale, [1.0; 4]),
        // `:85-88` — CategoryPanelHighlight (both sizes, `:47`).
        (if selected { lookups.cc_panel_highlight.as_ref() } else { None }, scale, [1.0; 4]),
        (middle, scale, [1.0; 4]),
        (icon, scale, super::color::tint(icon_color)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values hand-derived from the C# (`UI/UIElement.cs:312-328`,
    // `Utils.cs:2743-2762`, `UITextPanel.cs:92-134`, `Main.cs:892,984-990`,
    // `ID/Colors.cs:91-95`) — never from this code.

    const ROOT: [f32; 4] = [475.0, 220.0, 650.0, 680.0]; // `UICharacterSelect.cs:38-42`

    #[test]
    fn resolve_lands_the_select_screen_children() {
        // The New button copies Back via `CopyStyle` (`UICharacterSelect.cs:76-78`),
        // which copies `Top` and `VAlign` (`UI/UIElement.cs:403,412`), so it
        // inherits `Top.Set(-45f)` + `VAlign = 1f` and only overrides `HAlign = 1f`:
        // w = 0.5*650 - 10 = 315, x = 475 + (650 - 315) = 810,
        // y = 220 + (680 - 50) - 45 = 805.
        let new_button = resolve(
            ROOT,
            Style::px(0.0),
            Style::px(-45.0),
            Style::new(-10.0, 0.5),
            Style::px(50.0),
            1.0,
            1.0,
            0.0,
            0.0,
            ROOT[2],
            [0.0; 4],
        );
        assert_eq!(new_button, [810.0, 805.0, 315.0, 50.0]);

        // The same width centred (h_align 0.5): x = 475 + 0.5*(650-315) = 642.5.
        let centred = resolve(
            ROOT,
            Style::px(0.0),
            Style::px(0.0),
            Style::new(-10.0, 0.5),
            Style::px(50.0),
            0.5,
            0.0,
            0.0,
            0.0,
            ROOT[2],
            [0.0; 4],
        );
        assert_eq!(centred, [642.5, 220.0, 315.0, 50.0]);

        // The Back button: `Top.Set(-45f)` + `VAlign = 1f` (`:66-74`) —
        // y = 220 + (680 - 50) - 45 = 805.
        let back = resolve(
            ROOT,
            Style::px(0.0),
            Style::px(-45.0),
            Style::new(-10.0, 0.5),
            Style::px(50.0),
            0.0,
            1.0,
            0.0,
            0.0,
            ROOT[2],
            [0.0; 4],
        );
        assert_eq!(back, [475.0, 805.0, 315.0, 50.0]);
    }

    #[test]
    fn resolve_margins_align_the_inflated_box_then_shrink() {
        // Hand-computed C# case (`UIElement.cs:321-326` + `:299-302`):
        // parent [0,0,200,100], Width 50, Height 20, HAlign 0.5, VAlign 0.5,
        // margins L10 T4 R6 B8.
        //   :321-322 clamp: W=50, H=20;  :323-324 inflate: W=50+16=66, H=20+12=32;
        //   :325 x = 0 + 200*0.5 - 66*0.5 = 67;  :326 y = 100*0.5 - 32*0.5 = 34;
        //   :299-302 shrink: x=67+10=77, y=34+4=38, W=66-16=50, H=32-12=20.
        let boxed = resolve_with_margins(
            [0.0, 0.0, 200.0, 100.0],
            Style::px(0.0),
            Style::px(0.0),
            Style::px(50.0),
            Style::px(20.0),
            0.5,
            0.5,
            0.0,
            0.0,
            200.0,
            100.0,
            [10.0, 4.0, 6.0, 8.0],
            [0.0; 4],
        );
        assert_eq!(boxed, [77.0, 38.0, 50.0, 20.0]);
        // The naive "shrink then centre" would give x=75, y=40 — the inflate
        // BEFORE the align shift (`:323-325` order) is the half-margin delta.
        let unaligned = resolve_with_margins(
            [0.0, 0.0, 200.0, 100.0],
            Style::px(0.0),
            Style::px(0.0),
            Style::px(50.0),
            Style::px(20.0),
            0.0,
            0.0,
            0.0,
            0.0,
            200.0,
            100.0,
            [10.0, 4.0, 6.0, 8.0],
            [0.0; 4],
        );
        // No alignment: pure `:299-300` offset, size back to the style values.
        assert_eq!(unaligned, [10.0, 4.0, 50.0, 20.0]);
    }

    #[test]
    fn resolve_margins_clamp_the_content_size_before_inflating() {
        // `:321-322` clamps against Min/Max BEFORE `:323-324` inflates: a 10 px
        // width with MinWidth 30 and margins 5+5 resolves W = 30 (not 10+10-10),
        // and the align shift sees 40. x = 0 + 100*0.5 - 40*0.5 = 30, +5 = 35.
        let clamped = resolve_with_margins(
            [0.0, 0.0, 100.0, 100.0],
            Style::px(0.0),
            Style::px(0.0),
            Style::px(10.0),
            Style::px(10.0),
            0.5,
            0.0,
            30.0,
            0.0,
            100.0,
            100.0,
            [5.0, 0.0, 5.0, 0.0],
            [0.0; 4],
        );
        assert_eq!(clamped, [35.0, 0.0, 30.0, 10.0]);
    }

    #[test]
    fn resolve_zero_margins_matches_the_hand_derived_rects() {
        // Every existing P6 caller leaves the margins 0 — the delegation must
        // not move a single rect (the `+0.0/-0.0` steps are exact). The
        // expected rects are hand-derived from `UIElement.cs:312-328`, never
        // re-derived from `resolve` (a self-comparison cannot catch a margin
        // regression).
        let cases = [
            (Style::new(-10.0, 0.5), Style::px(50.0), 1.0, 0.0, [810.0, 220.0, 315.0, 50.0]),
            (Style::new(-10.0, 0.5), Style::px(50.0), 0.5, 0.5, [642.5, 535.0, 315.0, 50.0]),
            (Style::px(0.0), Style::px(-45.0), 0.0, 1.0, [475.0, 900.0, 0.0, 0.0]),
            (Style::pct(0.25), Style::px(340.0), 0.25, 0.75, [596.875, 475.0, 162.5, 340.0]),
        ];
        for (w, h, ha, va, expected) in cases {
            let rect = resolve(ROOT, Style::px(0.0), Style::px(0.0), w, h, ha, va, 0.0, 0.0, ROOT[2], [0.0; 4]);
            assert_eq!(rect, expected);
        }
    }

    /// `UIElement.cs:35`/`:317-322`: the default `MaxHeight = Fill` clamps
    /// `Height` to the parent height (F7).
    #[test]
    fn resolve_clamps_height_to_the_parent() {
        let r = resolve(
            [0.0, 0.0, 100.0, 100.0],
            Style::px(0.0),
            Style::px(0.0),
            Style::px(50.0),
            Style::pct(2.0),
            0.0,
            0.0,
            0.0,
            0.0,
            100.0,
            [0.0; 4],
        );
        assert_eq!(r[3], 100.0, "height clamped to the parent's Fill");
    }

    #[test]
    fn resolve_clamps_min_width_before_aligning() {
        // A 100 px-wide element with MinWidth 315 grows first, then aligns:
        // x = 475 + (650 - 315) = 810 — not 475 + (650 - 100) = 1025.
        let clamped = resolve(
            ROOT,
            Style::px(0.0),
            Style::px(0.0),
            Style::px(100.0),
            Style::px(50.0),
            1.0,
            0.0,
            315.0,
            0.0,
            ROOT[2],
            [0.0; 4],
        );
        assert_eq!(clamped, [810.0, 220.0, 315.0, 50.0]);

        // MaxWidth shrinks too (the root's own `MaxWidth.Set(650f, 0f)` case,
        // `UICharacterSelect.cs:38-42`): a 1280-wide 80% root stays 650.
        let root = resolve(
            [0.0, 0.0, 1600.0, 900.0], // the UserInterface's screen rect
            Style::px(0.0),            // no Left set (`StyleDimension.Empty`)
            Style::px(220.0),          // `Top.Set(220f, 0f)`
            Style::new(0.0, 0.8),      // `Width.Set(0f, 0.8f)`
            Style::new(-220.0, 1.0),   // `Height.Set(-220f, 1f)`
            0.5,                       // `HAlign = 0.5f`
            0.0,
            0.0,
            0.0,
            650.0, // `MaxWidth.Set(650f, 0f)`
            [0.0; 4],
        );
        // w = min(1280, 650) = 650, x = 0 + 0.5*(1600 - 650) = 475;
        // h = -220 + 900 = 680, y = 220.
        assert_eq!(root, [475.0, 220.0, 650.0, 680.0]);
    }

    #[test]
    fn resolve_padding_shrinks_the_inner_rect_only() {
        let outer = resolve(
            ROOT,
            Style::px(0.0),
            Style::px(0.0),
            Style::px(315.0),
            Style::px(50.0),
            1.0,
            0.0,
            0.0,
            0.0,
            ROOT[2],
            [12.0; 4],
        );
        assert_eq!(outer, [810.0, 220.0, 315.0, 50.0]);
        // `UIPanel.cs:32`'s SetPadding(12): the inner rect the children see.
        assert_eq!(inner(outer, [12.0; 4]), [822.0, 232.0, 291.0, 26.0]);
        // Asymmetric padding (the `right` column's PaddingTop 8 / Bottom 12,
        // `UIWorldCreation.cs:195-196`).
        assert_eq!(inner([550.0, 202.0, 500.0, 298.0], [0.0, 8.0, 0.0, 12.0]), [550.0, 210.0, 500.0, 278.0]);
    }

    #[test]
    fn list_total_height_keeps_the_trailing_padding() {
        // `UIList.cs:118-130`: `num2 = (Count == 1) ? 0 : ListPadding` is added
        // for EVERY row (`:127`), so the last row's trailing padding is part of
        // `_innerListHeight` — the scroll range includes it.
        // The achievements rows: 102 px + ListPadding 5 (`UIAchievementsMenu.cs:55`).
        assert_eq!(list_total_height(&[102.0; 137], 5.0), 137.0 * 107.0);
        // The select screens' cards: 96 + 5 (`UICharacterSelect.cs:52`).
        assert_eq!(list_total_height(&[96.0; 6], 5.0), 606.0);
        // The single-item list drops the padding (`:124`).
        assert_eq!(list_total_height(&[96.0], 5.0), 96.0);
        assert_eq!(list_total_height(&[102.0], 5.0), 102.0);
        // An empty list totals 0 (`num` starts at 0 and the loop never runs).
        assert_eq!(list_total_height(&[], 5.0), 0.0);
        // Mixed heights accumulate each row's own outer height (`:127`'s
        // `GetOuterDimensions().Height`), the emotes group rows' case
        // (`UIEmotesMenu.cs:67`'s ListPadding 14).
        assert_eq!(list_total_height(&[50.0, 86.0, 50.0], 14.0), 50.0 + 86.0 + 50.0 + 42.0);
    }

    #[test]
    fn resolve_in_list_gives_the_child_an_infinite_parent_height() {
        // `UIElement.cs:294-297`: a `UIList` child resolves its vertical styles
        // against `float.MaxValue`, not the list's own height. The list here is
        // 626x546 at (487, 232).
        let list_inner = [487.0, 232.0, 626.0, 546.0];
        // A pixel-height row at `Top 0` (the `UICharacterListItem`,
        // `UICharacterListItem.cs:62-63`): the ∞ parent changes nothing.
        let row = resolve_in_list(
            list_inner,
            Style::px(0.0),
            Style::px(0.0),
            Style::new(0.0, 1.0),
            Style::px(96.0),
            0.0,
            0.0,
            0.0,
            0.0,
            list_inner[2],
            [0.0; 4],
        );
        assert_eq!(row, [487.0, 232.0, 626.0, 96.0]);
        // `Top` as a percent of the *list* would be 546 px; against the ∞
        // parent it is `float::MAX`. The C# rows set pixel `Top`s (the
        // `UIList.RecalculateChildren` stacking, `UIList.cs:121-127`), so the
        // ∞ only shows up in exactly these percent/`VAlign` styles.
        let pct_top = resolve_in_list(
            list_inner,
            Style::px(0.0),
            Style::pct(0.5),
            Style::px(10.0),
            Style::px(10.0),
            0.0,
            0.0,
            0.0,
            0.0,
            list_inner[2],
            [0.0; 4],
        );
        assert_eq!(pct_top[1], 232.0 + f32::MAX * 0.5);
        // `VAlign 1` with a pixel height: `y += parentH − h` (`:326`).
        let bottom_aligned = resolve_in_list(
            list_inner,
            Style::px(0.0),
            Style::px(0.0),
            Style::px(22.0),
            Style::px(22.0),
            0.0,
            1.0,
            0.0,
            0.0,
            list_inner[2],
            [0.0; 4],
        );
        assert_eq!(bottom_aligned[1], 232.0 + f32::MAX - 22.0);
        // A hundred-percent height is the ∞ itself (`Height.GetValue(∞)`),
        // clamped by `MaxHeight = Fill = ∞` — the C#'s `Set(0f, 1f)` inside a
        // list is therefore unbounded, which is why `UIGrid` sets a pixel height
        // (`UICharacterCreation.cs:284-289`).
        let full = resolve_in_list(
            list_inner,
            Style::px(0.0),
            Style::px(0.0),
            Style::px(100.0),
            Style::pct(1.0),
            0.0,
            0.0,
            0.0,
            0.0,
            list_inner[2],
            [0.0; 4],
        );
        assert_eq!(full[3], f32::MAX);
        // `resolve` (the plain form) keeps the list's real height.
        let not_in_list = resolve(
            list_inner,
            Style::px(0.0),
            Style::px(0.0),
            Style::px(100.0),
            Style::pct(1.0),
            0.0,
            0.0,
            0.0,
            0.0,
            list_inner[2],
            [0.0; 4],
        );
        assert_eq!(not_in_list[3], 546.0);
    }

    #[test]
    fn spliced_rects_match_draw_spliced_panel() {
        // `Utils.DrawSplicedPanel(sb, tex, 100, 200, 150, 120, 10, 10, 10, 10, c)`
        // with the sheet at the same 150x120 size as the box (the plan's table).
        let (dst, src) =
            spliced_rects([100.0, 200.0, 150.0, 120.0], 10.0, 10.0, 10.0, 10.0, 150.0, 120.0);
        assert_eq!(dst[0], [100.0, 200.0, 10.0, 10.0]); // TL
        assert_eq!(src[0], [0.0, 0.0, 10.0, 10.0]);
        assert_eq!(dst[1], [110.0, 200.0, 130.0, 10.0]); // top edge
        assert_eq!(src[1], [10.0, 0.0, 130.0, 10.0]); // `texture.Width - 20`
        // The `Utils.cs:2755` quirk: the top-right corner is drawn with the
        // destination size `(topEnd, rightEnd)` — at 10/10/10/10 it is
        // shape-neutral, but the formula is literal.
        assert_eq!(dst[2], [240.0, 200.0, 10.0, 10.0]);
        assert_eq!(src[2], [140.0, 0.0, 10.0, 10.0]); // `texture.Width - rightEnd`
        assert_eq!(dst[3], [100.0, 210.0, 10.0, 100.0]); // left edge
        assert_eq!(src[3], [0.0, 10.0, 10.0, 100.0]);
        assert_eq!(dst[4], [110.0, 210.0, 130.0, 100.0]); // centre
        assert_eq!(src[4], [10.0, 10.0, 130.0, 100.0]);
        assert_eq!(dst[5], [240.0, 210.0, 10.0, 100.0]); // right edge
        assert_eq!(src[5], [140.0, 10.0, 10.0, 100.0]);
        assert_eq!(dst[6], [100.0, 310.0, 10.0, 10.0]); // BL
        assert_eq!(src[6], [0.0, 110.0, 10.0, 10.0]);
        assert_eq!(dst[7], [110.0, 310.0, 130.0, 10.0]); // bottom edge
        assert_eq!(src[7], [10.0, 110.0, 130.0, 10.0]);
        assert_eq!(dst[8], [240.0, 310.0, 10.0, 10.0]); // BR
        assert_eq!(src[8], [140.0, 110.0, 10.0, 10.0]);
    }

    #[test]
    fn spliced_rects_top_right_quirk_is_visible_when_asymmetric() {
        // With distinct ends the quirk shows: the top-right corner is `top`
        // wide and `right` tall, while the right edge below it keeps `right`.
        let (dst, src) =
            spliced_rects([0.0, 0.0, 100.0, 100.0], 8.0, 12.0, 6.0, 14.0, 100.0, 100.0);
        assert_eq!(dst[2], [88.0, 0.0, 6.0, 12.0]); // `:2755` — (topEnd, rightEnd)
        assert_eq!(src[2], [88.0, 0.0, 12.0, 6.0]); // the source stays (rightEnd, topEnd)
        assert_eq!(dst[5], [88.0, 6.0, 12.0, 80.0]); // the right edge is `right` wide
    }

    #[test]
    fn spliced_rects_on_the_44x44_sheet_map_one_to_one() {
        // `PanelGrayscale` spliced at 10/10/10/10 (`GroupOptionButton.cs:126`):
        // with the box equal to the sheet, dest and source agree piecewise.
        let (dst, src) = spliced_rects([0.0, 0.0, 44.0, 44.0], 10.0, 10.0, 10.0, 10.0, 44.0, 44.0);
        assert_eq!(dst[1], [10.0, 0.0, 24.0, 10.0]);
        assert_eq!(src[1], [10.0, 0.0, 24.0, 10.0]);
        assert_eq!(dst[4], [10.0, 10.0, 24.0, 24.0]);
        assert_eq!(src[4], [10.0, 10.0, 24.0, 24.0]);
        assert_eq!(dst[8], [34.0, 34.0, 10.0, 10.0]);
        assert_eq!(src[8], [34.0, 34.0, 10.0, 10.0]);
    }

    #[test]
    fn spliced_rects_clamp_the_box_to_the_ends() {
        // `Utils.cs:2745-2752`: a 12 px box with 10 px ends becomes 20 px, so
        // the middle pieces collapse to zero width/height (and draw nothing).
        let (dst, _) = spliced_rects([0.0, 0.0, 12.0, 12.0], 10.0, 10.0, 10.0, 10.0, 24.0, 24.0);
        assert_eq!(dst[1][2], 0.0); // top edge squeezed away
        assert_eq!(dst[4], [10.0, 10.0, 0.0, 0.0]); // centre squeezed away
        assert_eq!(dst[8], [10.0, 10.0, 10.0, 10.0]); // BR sits at the clamped box's corner
    }

    #[test]
    fn colour_table_matches_the_vanilla_literals() {
        // `ID/Colors.cs:91-95` + `Main.cs:892,984-990`.
        assert_eq!(FANCY_UI_FAT_BUTTON_MOUSE_OVER, OUR_FAVORITE_COLOR);
        assert_eq!(OUR_FAVORITE_COLOR, [255, 231, 69, 255]);
        assert_eq!(INVENTORY_DEFAULT_COLOR, [63, 65, 151, 255]);
        assert_eq!(MC_COLOR, [255, 153, 0, 255]);
        assert_eq!(HC_COLOR, [255, 38, 25, 255]);
        assert_eq!(CREATIVE_MODE_COLOR, [255, 120, 187, 255]);
        assert_eq!(LEGENDARY_MODE_COLOR, [50, 205, 50, 255]);
        assert_eq!(CREATION_SEPARATOR_COLOR, [81, 83, 149, 229]);
    }

    #[test]
    fn colour_bytes_are_recomputed_through_the_xna_maths() {
        // Truncating float->byte conversions (positive values only here, so
        // Rust's `as u8` matches C#'s `(byte)`).
        // `Main.hcColor = new Color(1f, 0.15f, 0.1f)` (`Main.cs:986`).
        let byte = |v: f32| v as u8;
        assert_eq!(
            [byte(1.0 * 255.0), byte(0.15f32 * 255.0), byte(0.1f32 * 255.0)],
            [255, 38, 25]
        );
        // `Main.creativeModeColor = Color.Lerp(HotPink, White, 0.1f)`
        // (`Main.cs:988`); HotPink = (255, 105, 180).
        let lerp = |a: f32, b: f32| (a + (b - a) * 0.1f32) as u8;
        assert_eq!(
            [lerp(255.0, 255.0), lerp(105.0, 255.0), lerp(180.0, 255.0)],
            [255, 120, 187]
        );
        // The separator: `Lerp(White, (63,65,151), 0.85)` truncates to bytes
        // FIRST, then `* 0.9` truncates again (`UICharacterCreation.cs:448`).
        let lerp85 = |a: f32, b: f32| (a + (b - a) * 0.85f32) as u8;
        let step1 = [
            lerp85(255.0, 63.0),
            lerp85(255.0, 65.0),
            lerp85(255.0, 151.0),
            255u8,
        ];
        assert_eq!(step1, [91, 93, 166, 255]);
        assert_eq!(super::super::color::mul(step1, 0.9), CREATION_SEPARATOR_COLOR);
        // `UIPanel.BackgroundColor = (63, 82, 151) * 0.7f` (`UIPanel.cs:20`).
        assert_eq!(TEXT_PANEL_BG, super::super::color::mul([63, 82, 151, 255], 0.7));
        // `FadedMouseOut`'s restore is the 0.8 twin (`UIReportsPage.cs:226`).
        assert_eq!(
            FADED_MOUSE_OUT_BG,
            super::super::color::mul([63, 82, 151, 255], 0.8)
        );
        assert_eq!(FADED_MOUSE_OUT_BG, [50, 65, 120, 204]);
    }

    /// K9-11/K9-12: the panel starts at the ctor colour, the first hover
    /// latches the 0.8 `FadedMouseOut`, and the latch survives the pointer
    /// leaving — the C# `BackgroundColor` is a field, not a per-frame value.
    #[test]
    fn the_faded_latch_keeps_the_post_hover_rest() {
        assert!(!faded_after(false, false));
        assert!(faded_after(false, true)); // the first hover latches
        assert!(faded_after(true, false)); // stays after leaving
        assert!(faded_after(true, true));
        assert_eq!(faded_panel_bg(TEXT_PANEL_BG, false), TEXT_PANEL_BG);
        assert_eq!(faded_panel_bg(TEXT_PANEL_BG, true), FADED_MOUSE_OUT_BG);
        // Character select restores the 0.7 ctor colour, not this
        // constant (`UICharacterSelect.cs:129-133`).
        assert_ne!(FADED_MOUSE_OUT_BG, TEXT_PANEL_BG);
    }

    #[test]
    fn text_panel_rect_applies_the_settext_minimums_to_the_hint_box() {
        // The Select Player header style: `0.8f` large with `SetPadding(15f)`
        // (`UICharacterSelect.cs:59-64`). The `(475, 180, 650, 55.6)` hint box
        // below is a SYNTHETIC wide fixture, not the C# header's rect: the C#
        // header sets no Width/Height and is MinWidth-sized and centred
        // (`char_select.rs:125`, `:251-252`), so it is never 650 wide. The box
        // only exercises `text_panel_rect`'s `max(hint, SetText minimums)`.
        let header = TextPanelStyle {
            text_scale: 0.8,
            large: true,
            padding: 15.0,
            bg: FADED_MOUSE_OVER_BG,
            border: TEXT_PANEL_BORDER,
        };
        // MinWidth = 100*0.8 + 15 + 15 = 110 <= 650; MinHeight = 32*0.8 + 30 =
        // 55.6 — the hint box already satisfies both (`UITextPanel.cs:133-134`).
        assert_eq!(
            text_panel_rect(&header, 100.0, [475.0, 180.0, 650.0, 55.6]),
            [475.0, 180.0, 650.0, 55.6]
        );
        // A too-narrow hint grows to MinWidth.
        assert_eq!(
            text_panel_rect(&header, 100.0, [475.0, 180.0, 100.0, 55.6]),
            [475.0, 180.0, 110.0, 55.6]
        );
        // A too-short hint grows to MinHeight (the 55.6 the layout table pins).
        assert_eq!(
            text_panel_rect(&header, 100.0, [475.0, 180.0, 650.0, 40.0]),
            [475.0, 180.0, 650.0, 55.6]
        );
        // The 50 px Back/New buttons (`0.7f` large, padding 12): MinHeight =
        // 32*0.7 + 24 = 46.4 < 50, MinWidth for "Back" at ~70 px is 94 <= 315.
        let button = TextPanelStyle {
            text_scale: 0.7,
            large: true,
            padding: 12.0,
            bg: TEXT_PANEL_BG,
            border: TEXT_PANEL_BORDER,
        };
        assert_eq!(
            text_panel_rect(&button, 70.0, [475.0, 805.0, 315.0, 50.0]),
            [475.0, 805.0, 315.0, 50.0]
        );
    }

    #[test]
    fn xna_clamp_keeps_the_min_when_min_exceeds_max() {
        // `MathHelper.Clamp` is two comparisons (`value > max`, `value < min`) —
        // with min > max XNA returns min; Rust's `f32::clamp` would panic.
        assert_eq!(xna_clamp(50.0, 100.0, 20.0), 100.0);
        assert_eq!(xna_clamp(10.0, 0.0, 20.0), 10.0);
        assert_eq!(xna_clamp(30.0, 0.0, 20.0), 20.0);
        assert_eq!(xna_clamp(-5.0, 0.0, 20.0), 0.0);
        // A NaN value fails both comparisons and stays NaN; a NaN min or max
        // fails only its own comparison (it is NOT `Math.Min`/`Math.Max`), so
        // the finite 5.0 comes back unchanged.
        assert!(xna_clamp(f32::NAN, 0.0, 20.0).is_nan());
        assert_eq!(xna_clamp(5.0, f32::NAN, 20.0), 5.0);
        assert_eq!(xna_clamp(5.0, 0.0, f32::NAN), 5.0);
    }

    /// `UICharacterSelect.cs:122-127` (+ the four K9 screens' `FadedMouseIn`):
    /// hovering swaps the panel's own `(bg, border)` for the faded pair.
    #[test]
    fn text_panel_colors_swap_to_the_faded_pair_on_hover() {
        let style = TextPanelStyle {
            text_scale: 0.8,
            large: true,
            padding: 15.0,
            bg: TEXT_PANEL_BG_AFTER_HOVER_OUT,
            border: TEXT_PANEL_BORDER,
        };
        // Idle: the caller's `FadedMouseOut` restore, untouched.
        assert_eq!(
            text_panel_colors(&style, false),
            (TEXT_PANEL_BG_AFTER_HOVER_OUT, TEXT_PANEL_BORDER)
        );
        // Hovered: `(73, 94, 171)` + `Colors.FancyUIFatButtonMouseOver`.
        assert_eq!(
            text_panel_colors(&style, true),
            (FADED_MOUSE_OVER_BG, FANCY_UI_FAT_BUTTON_MOUSE_OVER)
        );
        assert_eq!(text_panel_colors(&style, true).0, [73, 94, 171, 255]);
    }

    /// `UIImageButton.cs:51` + `:13-15`: hover draws at `Color * 1f`, idle at
    /// `Color * 0.4f`, alpha included.
    #[test]
    fn image_button_tint_keeps_the_colour_when_hovered_and_dims_to_four_tenths() {
        let white = [1.0, 1.0, 1.0, 1.0];
        assert_eq!(image_button_tint(white, true), white);
        assert_eq!(image_button_tint(white, false), [0.4, 0.4, 0.4, 0.4]);
        // Per channel, alpha too (`this.Color` carries the caller's tint).
        let tint = [0.8f32, 0.4, 0.2, 1.0];
        let dim = image_button_tint(tint, false);
        for (i, c) in tint.iter().enumerate() {
            assert!((dim[i] - c * 0.4).abs() < 1e-7, "channel {i}: {}", dim[i]);
        }
    }

    /// `UIImageButton.cs:51,54`: `spriteBatch.Draw(tex, position, _frame,
    /// ...)` and `_borderFrame` take the source sub-rect inside the sheet; a
    /// `null` frame uses the whole sheet (`:19-21`).
    #[test]
    fn image_button_uv_maps_the_frame_sub_rect_or_the_whole_sheet() {
        let mut l = assets::Lookups::default();
        l.atlas_size = (1000, 500);
        let sheet = SheetRect {
            x: 100,
            y: 50,
            width: 64,
            height: 32,
            plain_frame: (0, 0),
        };
        // `_frame = new Rectangle(4, 8, 16, 12)` inside the 64x32 sheet:
        // atlas (104, 58)..(120, 70).
        let frame = image_button_uv(&l, &sheet, Some([4, 8, 16, 12]));
        let expect = [104.0 / 1000.0, 58.0 / 500.0, 120.0 / 1000.0, 70.0 / 500.0];
        for (i, e) in expect.iter().enumerate() {
            assert!((frame[i] - e).abs() < 1e-6, "channel {i}: {} != {e}", frame[i]);
        }
        // `_frame == null` draws the whole sheet, identical to the full rect.
        let whole = image_button_uv(&l, &sheet, None);
        let full = image_button_uv(&l, &sheet, Some([0, 0, 64, 32]));
        assert_eq!(whole, full);
        assert_ne!(whole, frame, "the frame is a strict sub-rect");
    }

    /// `UIImageButton.cs:51,54`: `Draw(tex, dimensions.Position(), frame, color)`
    /// has no destination rectangle, so the frame (or the whole sheet when
    /// `null`) is drawn at its native pixel size at the element's position — a
    /// rect wider/taller than the frame is NOT stretched to it.
    #[test]
    fn image_button_dst_uses_the_frame_pixel_size_not_the_rect_size() {
        let sheet = SheetRect {
            x: 0,
            y: 0,
            width: 64,
            height: 32,
            plain_frame: (0, 0),
        };
        // `_frame = (4, 8, 16, 12)`: 16x12 at the rect's position, despite the
        // 200x90 resolved element rect.
        assert_eq!(
            image_button_dst([10.0, 20.0, 200.0, 90.0], &sheet, Some([4, 8, 16, 12])),
            [10.0, 20.0, 16.0, 12.0]
        );
        // `_frame == null`: the whole 64x32 sheet at its native size.
        assert_eq!(
            image_button_dst([10.0, 20.0, 200.0, 90.0], &sheet, None),
            [10.0, 20.0, 64.0, 32.0]
        );
        // The common case (the element sized from `_frame`, `:31-32`): rect == frame.
        assert_eq!(
            image_button_dst([10.0, 20.0, 16.0, 12.0], &sheet, Some([4, 8, 16, 12])),
            [10.0, 20.0, 16.0, 12.0]
        );
    }

    /// `UIColoredImageButton.cs:70-97`: `position = dimensions.Position() +
    /// dimensions.Size() / 2f` drawn origin-`tex.Size() / 2f`, so a sheet
    /// equal to the rect lands exactly on it and a smaller one is centred.
    #[test]
    fn centred_dst_puts_the_sprite_centre_on_the_rect_centre() {
        // The 44x44 CategoryPanel in a 44x44 rect at (78, 178).
        assert_eq!(centred_dst(100.0, 200.0, 44.0, 44.0), [78.0, 178.0, 44.0, 44.0]);
        // The 32x32 SmallPanel centred inside the same rect.
        assert_eq!(centred_dst(100.0, 200.0, 32.0, 32.0), [84.0, 184.0, 32.0, 32.0]);
        // The state-icon sheets (`UIColoredImageButton.cs:72-89`) are not
        // square: the offset is per-axis, never `w` for both.
        assert_eq!(centred_dst(50.0, 60.0, 24.0, 16.0), [38.0, 52.0, 24.0, 16.0]);
    }

    /// `UIColoredImageButton.cs:79-96`: the five draws in order — back panel
    /// (`Color.White * 1f` hovered, `* 0.4f` idle), border only when hovered,
    /// highlight only when selected, middle, tinted icon — all at the one
    /// `RescaleToSize` scale (`:74-78`). Pure list, no renderer needed.
    #[test]
    fn colored_button_sprites_keep_the_csharp_draw_order_and_tints() {
        let sheet = |x: u32| SheetRect {
            x,
            y: 0,
            width: 44,
            height: 44,
            plain_frame: (0, 0),
        };
        let mut l = assets::Lookups::default();
        l.cc_panel = Some(sheet(0));
        l.cc_panel_border = Some(sheet(44));
        l.cc_panel_highlight = Some(sheet(88));
        let middle = sheet(132);
        let icon = sheet(176);
        let rect = [10.0, 20.0, 88.0, 44.0];
        let icon_color = [255, 128, 0, 255];
        let tint = super::super::color::tint(icon_color);
        let id = |s: &SheetRect| (s.x, s.y, s.width, s.height);

        // Hovered + selected, RescaleToSize on: scale = 88 / 44 = 2 on all five.
        let all = colored_button_sprites(&l, false, rect, Some(&middle), Some(&icon), icon_color, true, true, true);
        assert_eq!(all[0].0.map(id), Some(id(&sheet(0)))); // back panel `:79`
        assert_eq!(all[0].2, [1.0; 4]); // hovered: White * 1f
        assert_eq!(all[1].0.map(id), Some(id(&sheet(44)))); // border `:81-84`
        assert_eq!(all[1].2, [1.0; 4]);
        assert_eq!(all[2].0.map(id), Some(id(&sheet(88)))); // highlight `:85-88`
        assert_eq!(all[2].2, [1.0; 4]);
        assert_eq!(all[3].0.map(id), Some(id(&middle))); // middle `:89-92`
        assert_eq!(all[3].2, [1.0; 4]);
        assert_eq!(all[4].0.map(id), Some(id(&icon))); // icon `:93-96`, `_color` tint
        assert_eq!(all[4].2, tint);
        for (s, scale, _) in all {
            assert!(s.is_some());
            assert_eq!(scale, 2.0);
        }

        // Idle + not selected, scale 1: only back panel (0.4 dim), middle, icon.
        let idle = colored_button_sprites(&l, false, rect, Some(&middle), Some(&icon), icon_color, false, false, false);
        assert_eq!(idle[0].0.map(id), Some(id(&sheet(0))));
        assert_eq!(idle[0].2, [0.4, 0.4, 0.4, 0.4]); // `:23-25`, `:79`
        assert!(idle[1].0.is_none()); // no border when not hovered
        assert!(idle[2].0.is_none()); // no highlight when not selected
        assert_eq!(idle[3].0.map(id), Some(id(&middle)));
        assert_eq!(idle[4].0.map(id), Some(id(&icon)));
        assert!(idle.iter().all(|(_, scale, _)| *scale == 1.0));

        // Small buttons pick SmallPanel / SmallPanelBorder (`:39`, `:50`).
        l.cc_small_panel = Some(SheetRect { width: 32, height: 32, ..sheet(220) });
        l.cc_small_panel_border = Some(SheetRect { width: 32, height: 32, ..sheet(264) });
        let small = colored_button_sprites(&l, true, rect, None, None, icon_color, false, true, false);
        assert_eq!(small[0].0.map(id), Some((220, 0, 32, 32)));
        assert_eq!(small[1].0.map(id), Some((264, 0, 32, 32)));
        assert!(small[2].0.is_none());
        assert!(small[3].0.is_none());
        assert!(small[4].0.is_none());
        // A headless `Lookups` (every sheet `None`) draws none of the five.
        let headless = assets::Lookups::default();
        let none = colored_button_sprites(&headless, false, rect, None, None, icon_color, true, true, true);
        assert!(none.iter().all(|(s, _, _)| s.is_none()));
    }

    /// `UIColoredImageButton.cs:74-78`: `float scale = 1f; if (RescaleToSize)
    /// scale = dimensions.Width / _backPanelTexture.Size().X;` — the flag is
    /// the field default `false` (`:31`) except where set (the multiplayer
    /// connect options), and all five draws (`:79-96`) receive `scale`.
    #[test]
    fn colored_button_scale_rescales_to_rect_width_only_when_enabled() {
        let panel = SheetRect {
            x: 0,
            y: 0,
            width: 44,
            height: 44,
            plain_frame: (0, 0),
        };
        let rect = [10.0, 20.0, 88.0, 40.0];
        // RescaleToSize defaults false -> scale 1 (the 44x44 panel stays 44).
        assert_eq!(colored_button_scale(rect, Some(panel), false), 1.0);
        // Set: dimensions.Width / CategoryPanel.Size().X = 88 / 44 = 2.
        assert_eq!(colored_button_scale(rect, Some(panel), true), 2.0);
        // The SmallPanel twin: 32x32 in a 64-wide rect -> 2.
        let small = SheetRect { width: 32, height: 32, ..panel };
        assert_eq!(
            colored_button_scale([0.0, 0.0, 64.0, 64.0], Some(small), true),
            2.0
        );
        // No back sheet (headless Lookups) or a zero-width sheet: keep 1.
        assert_eq!(colored_button_scale(rect, None, true), 1.0);
        let zero = SheetRect { width: 0, height: 44, ..panel };
        assert_eq!(colored_button_scale(rect, Some(zero), true), 1.0);
    }

    #[test]
    fn lookups_default_keeps_every_p6_sheet_none() {
        // Review Focus 7: `Lookups::default()` is all-`None`; the P6 fields
        // exist and are empty, so every draw helper's `Option` guard holds.
        let l = assets::Lookups::default();
        assert!(l.card_buttons.iter().all(|s| s.is_none()));
        assert!(l.card_cloud.iter().all(|s| s.is_none()));
        assert!(l.ui_divider.is_none());
        assert!(l.ui_inner_panel.is_none());
        assert!(l.ui_player_background.is_none());
        assert!(l.ui_world_icon.is_none());
        assert!(l.ui_icon_completion.is_none());
        assert!(l.ui_icon_mixed_seed.is_none());
        assert!(l.ui_icon_played_before.is_none());
        assert!(l.ui_icon_newly_generated.is_none());
        assert!(l.cc_panel.is_none());
        assert!(l.cc_panel_border.is_none());
        assert!(l.cc_panel_highlight.is_none());
        assert!(l.cc_panel_gray.is_none());
        assert!(l.cc_small_panel.is_none());
        assert!(l.cc_small_panel_border.is_none());
        assert!(l.cc_char_info.is_none());
        assert!(l.cc_hair_style.is_none());
        assert!(l.cc_hair_arrow.is_none());
        assert!(l.cc_colors.iter().all(|s| s.is_none()));
        assert!(l.cc_copy_paste_random.iter().all(|s| s.is_none()));
        assert!(l.cc_cloth_styles.iter().all(|s| s.is_none()));
        assert!(l.cc_voice.is_none());
        assert!(l.wc_preview_border.is_none());
        assert!(l.wc_icons.iter().all(|s| s.is_none()));
        assert!(l.wc_size_icons.iter().all(|s| s.is_none()));
        assert!(l.wc_difficulty_icons.iter().all(|s| s.is_none()));
        assert!(l.wc_evil_icons.iter().all(|s| s.is_none()));
        assert!(l.wc_preview_bg.iter().all(|s| s.is_none()));
        assert!(l.wc_preview_bunny.iter().all(|s| s.is_none()));
        assert!(l.wc_preview_evil.iter().all(|s| s.is_none()));
        assert!(l.wc_preview_size.iter().all(|s| s.is_none()));
        assert!(l.vk_shift.is_none());
        assert!(l.vk_backspace.is_none());
    }

    /// `Main.PreDrawMenu` (`Main.cs:53683-53700`): `num = screenHeight/900f`,
    /// floored at 1; `PlayerInput.SetZoom_UI` (`PlayerInput.cs:2537-2540`,
    /// `:2579-2587`) divides the physical pointer by it.
    #[test]
    fn the_menu_ui_scale_is_the_csharp_height_over_900() {
        assert_eq!(menu_ui_scale(900.0), 1.0);
        assert_eq!(menu_ui_scale(720.0), 1.0, "the < 1 floor");
        assert_eq!(menu_ui_scale(1080.0), 1.2);
        assert_eq!(menu_ui_scale(1440.0), 1.6);
        // `Main.cs:53691-53694`: SettingDontScaleMainMenuUp forces 1.
        assert_eq!(menu_ui_scale_with(1440.0, true), 1.0);
        assert_eq!(menu_ui_scale_with(1440.0, false), 1.6);
        // `Main.mouseY = (int)(original * invScale)` (`PlayerInput.cs:2583-2584`)
        // truncates: 450/1.6 = 281.25 -> 281.
        assert_eq!(menu_pointer(glam::Vec2::new(800.0, 450.0), 1440.0), glam::Vec2::new(500.0, 281.0));
        assert_eq!(
            menu_pointer(glam::Vec2::new(800.0, 450.0), 900.0),
            glam::Vec2::new(800.0, 450.0),
            "scale 1 is the identity"
        );
        // 16:10 monitor at 2560x1600: UIScale 1600/900 = 1.777..., logical
        // 1440x900; the centre maps to the centre.
        let (w, h, s) = front_grid(2560.0, 1600.0);
        assert!((s - 1600.0 / 900.0).abs() < 1e-6);
        assert!((w - 1440.0).abs() < 1e-4);
        assert!((h - 900.0).abs() < 1e-4);
        assert_eq!(
            menu_pointer(glam::Vec2::new(1280.0, 800.0), 1600.0),
            glam::Vec2::new(720.0, 450.0)
        );
        // c2078 — `Main.UIScale`'s setter clamps to `UIScaleMax`
        // (`Main.cs:2762-2782`): 800x1200 -> max(1, min(2.0, 1.0)) = 1.0
        // (not 1200/900 = 1.333), logical grid stays 800x1200.
        let (w, h, s) = front_grid(800.0, 1200.0);
        assert_eq!(s, 1.0, "a narrow tall window clamps to UIScaleMax 1");
        assert!((w - 800.0).abs() < 1e-4);
        assert!((h - 1200.0).abs() < 1e-4);
    }
}
