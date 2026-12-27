//! HUD text: the original `Mouse_Text`/`ItemStack` fonts when the retail assets are
//! present, the built-in bitmap font otherwise.

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;

/// The two UTF-16 code units the font walkers compare literally (C# `char`
/// constants `'\n'` / `'\r'`).
const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;

/// `DynamicSpriteFont.GetCharacterData(char)` (`DynamicSpriteFont.cs:267-270`):
/// a UTF-16 code unit looks up its BMP scalar; a lone surrogate (half of a
/// non-BMP scalar) misses the table and maps to the fallback glyph — the same
/// rule as `text_wrap::glyph_for_unit`.
fn glyph_for_unit(font: &assets::UiFont, u: u16) -> Option<&assets::FontGlyph> {
    char::from_u32(u as u32)
        .and_then(|c| font.glyphs.get(&c))
        .or_else(|| font.glyphs.get(&font.fallback))
}

/// `DynamicSpriteFont.MeasureString` (`DynamicSpriteFont.cs:272-318`): the
/// **widest** line of the whole text. A `\n` commits the current line's width
/// (including its trailing `z`) into the running maximum and resets the pen
/// (`:289-296`); the final `x` is `max(last line, previous lines)` (`:314-316`).
pub(crate) fn font_width(font: &assets::UiFont, text: &str, scale: f32) -> f32 {
    let mut w = 0.0;
    let mut max_w = 0.0f32;
    let mut max_z = 0.0f32;
    let mut first = true;
    for u in text.encode_utf16() {
        match u {
            LF => {
                max_w = max_w.max(w + max_z.max(0.0) * scale);
                w = 0.0;
                max_z = 0.0;
                first = true;
                continue;
            }
            CR => continue,
            _ => {}
        }
        let Some(g) = glyph_for_unit(font, u) else { continue };
        let mut bearing = g.kerning[0];
        if first {
            bearing = bearing.max(0.0);
        } else {
            w += (font.spacing + max_z) * scale;
        }
        w += (bearing + g.kerning[1]) * scale;
        max_z = g.kerning[2];
        first = false;
    }
    (w + max_z.max(0.0) * scale).max(max_w)
}

/// `DynamicSpriteFont.DrawString`: the pen advances by `spacing + kerning.X`, the
/// glyph is drawn at `pen + padding`, then the pen advances by `kerning.Y + kerning.Z`.
pub(crate) fn push_font_text(
    r: &mut SpriteRenderer,
    font: &assets::UiFont,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &str,
) {
    let mut pen = Vec2::new(x, y);
    let mut first = true;
    for u in text.encode_utf16() {
        match u {
            LF => {
                pen.x = x;
                pen.y += font.line_spacing * scale;
                first = true;
                continue;
            }
            CR => continue,
            _ => {}
        }
        let Some(g) = glyph_for_unit(font, u) else { continue };
        let mut bearing = g.kerning[0];
        if first {
            bearing = bearing.max(0.0);
        } else {
            pen.x += font.spacing * scale;
        }
        pen.x += bearing * scale;
        r.push_font_glyph(
            [pen.x + g.pad[0] * scale, pen.y + g.pad[1] * scale],
            [g.w * scale, g.h * scale],
            g.uv,
            color,
            g.layer,
        );
        pen.x += (g.kerning[1] + g.kerning[2]) * scale;
        first = false;
    }
}

/// `DynamicSpriteFont.DrawString` with a `Vector2` scale — the achievement
/// description's `vector3 = (0.92, clampedY)` (`UIAchievementListItem.cs:101`,
/// `:109-112`, `:130`): X advances at `scale.X`, the line step and glyph
/// height at `scale.Y`. The uniform [`push_font_text`] is the `scale.X ==
/// scale.Y` special case.
#[allow(clippy::too_many_arguments)]
pub(super) fn push_font_text_xy(
    r: &mut SpriteRenderer,
    font: &assets::UiFont,
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    color: [f32; 4],
    text: &str,
) {
    let mut pen = Vec2::new(x, y);
    let mut first = true;
    for u in text.encode_utf16() {
        match u {
            LF => {
                pen.x = x;
                pen.y += font.line_spacing * scale_y;
                first = true;
                continue;
            }
            CR => continue,
            _ => {}
        }
        let Some(g) = glyph_for_unit(font, u) else { continue };
        let mut bearing = g.kerning[0];
        if first {
            bearing = bearing.max(0.0);
        } else {
            pen.x += font.spacing * scale_x;
        }
        pen.x += bearing * scale_x;
        r.push_font_glyph(
            [pen.x + g.pad[0] * scale_x, pen.y + g.pad[1] * scale_y],
            [g.w * scale_x, g.h * scale_y],
            g.uv,
            color,
            g.layer,
        );
        pen.x += (g.kerning[1] + g.kerning[2]) * scale_x;
        first = false;
    }
}

/// UI label with the original `Mouse_Text` font, or the built-in bitmap font when
/// the retail fonts are unavailable (PNG-only fallback).
pub(crate) fn hud_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &str,
) {
    match &lookups.ui_font {
        Some(f) => push_font_text(r, f, x, y, scale, color, text),
        None => r.push_text(x, y, scale, color, text),
    }
}

pub(super) fn hud_item_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &str,
) {
    match &lookups.item_font {
        Some(f) => push_font_text(r, f, x, y, scale, color, text),
        None => r.push_text(x, y, scale, color, text),
    }
}

/// One `MouseText` row step (`line_spacing`): the `LineSpacing` that
/// `ChatManager.LayoutSnippets` advances per `\n` (`ChatManager.cs:171`), or
/// the built-in bitmap fallback's 8 px. It is the lower bound of
/// `MeasureString(text).Y`, NOT the text box when a glyph's `Padding.Height`
/// exceeds the line spacing (A08-0389): callers measuring a concrete text use
/// [`ui_font_text_height`] (`text_wrap::measure_string`,
/// `DynamicSpriteFont.cs:311`).
pub(crate) fn line_height(lookups: &assets::Lookups) -> f32 {
    match &lookups.ui_font {
        Some(f) => f.line_spacing,
        None => 8.0,
    }
}

/// One `ChatManager.LayoutSnippets` positioned run at the live pen: draw the
/// text and return its advance. The chat row/snippet draw walks its spans
/// with this (`ChatManager.cs:130-177`, `:223-236`).
pub(crate) fn hud_text_run(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &str,
) -> f32 {
    let width = hud_text_width(r, lookups, text, scale);
    hud_text(r, lookups, x, y, scale, color, text);
    width
}

/// Width of a [`hud_text`] run: the `Mouse_Text` sheet's metrics, or the
/// built-in bitmap fallback's 8 px stand-in when the retail font is missing.
///
/// The bitmap fallback matches [`text_wrap`]'s `measure_string`:
/// `SpriteRenderer::text_width` returns the widest line (8 px per glyph, `\n`
/// starts a new row, `\r` skipped), like `SpriteRenderer::push_text`'s newline
/// commit (crates/tr-render/src/sprite.rs:2174, :2227).
pub(crate) fn hud_text_width(r: &SpriteRenderer, lookups: &assets::Lookups, text: &str, scale: f32) -> f32 {
    match &lookups.ui_font {
        Some(f) => font_width(f, text, scale),
        None => r.text_width(text, scale),
    }
}

/// Item-font twin of [`hud_text_width`] (`Item_Stack` sheet); the bitmap
/// fallback is the same `SpriteRenderer::text_width`.
pub(crate) fn hud_item_text_width(
    r: &SpriteRenderer,
    lookups: &assets::Lookups,
    text: &str,
    scale: f32,
) -> f32 {
    match &lookups.item_font {
        Some(f) => font_width(f, text, scale),
        None => r.text_width(text, scale),
    }
}

// --- The `Utils.DrawBorderString` family ----------------------------------------

/// Which game font a bordered string draws with. All three fall back to the
/// built-in bitmap font (`SpriteRenderer::push_text`) when the retail sheet is
/// missing (PNG-only runs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BorderFont {
    /// `Mouse_Text` (`Lookups::ui_font`) — `Utils.DrawBorderString`'s font.
    Ui,
    /// `Item_Stack` (`Lookups::item_font`) — `Utils.DrawBorderStringFourWay`'s
    /// font.
    Item,
    /// `Death` (`Lookups::death_font`) — `Utils.DrawBorderStringBig`'s font, the
    /// `UITextPanel` label font.
    Death,
}

/// `Color.Black` — the **opaque** border of the four-way and big bordered-string
/// styles: `Utils.DrawBorderStringFourWay` (Utils.cs:2625-2657) passes
/// `Color.Black` and `Utils.DrawBorderStringBig` (Utils.cs:2682-2698) draws its
/// 3×3 ring in `Color.Black`. The *generic* `Utils.DrawBorderString`
/// (Utils.cs:2671-2680) instead fades its shadow with the text alpha — see
/// [`draw_border_string_faded`].
const BORDER_BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// `ChatManager.DrawColorCodedStringWithShadow`'s shadow (`ChatManager.cs:335`)
/// is `baseColor.MultiplyRGBA(Color.Black)` = `(0, 0, 0, baseColor.A)`, so a
/// generic bordered string's border alpha rides the text alpha.
const fn border_shadow(color: [f32; 4]) -> [f32; 4] {
    [0.0, 0.0, 0.0, color[3]]
}

/// One pass of a bordered string through [`BorderFont`]'s font.
fn push_border_pass(
    font: BorderFont,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &str,
) {
    let sheet = match font {
        BorderFont::Ui => &lookups.ui_font,
        BorderFont::Item => &lookups.item_font,
        BorderFont::Death => &lookups.death_font,
    };
    match sheet {
        Some(f) => push_font_text(r, f, x, y, scale, color, text),
        None => r.push_text(x, y, scale, color, text),
    }
}

/// `Utils.DrawBorderString*`'s shared shape (`Utils.cs:2625-2698`): the `ring`'s
/// black border passes around `(x, y)`, then the colour pass on top. The ring
/// picks the style — the four ±1.5 px shadow passes of `DrawBorderString`
/// (`ChatManager.cs:335-345`, spread 1.5), the four ±2 px side passes of
/// `DrawBorderStringFourWay`, the 3x3 ring of `DrawBorderStringBig` — and
/// `ChatManager`'s shadow is the same shape at its own spread.
pub(crate) fn draw_border_string(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    font: BorderFont,
    x: f32,
    y: f32,
    scale: f32,
    ring: &[[f32; 2]],
    color: [f32; 4],
    text: &str,
) {
    draw_border_string_shadow(
        r,
        lookups,
        font,
        x,
        y,
        scale,
        ring,
        BORDER_BLACK,
        color,
        text,
    );
}

/// [`draw_border_string`] for the **generic** `Utils.DrawBorderString`
/// (`Utils.cs:2671-2680`, reached through
/// `ChatManager.DrawColorCodedStringWithShadow`, `ChatManager.cs:335-345`):
/// its shadow is `color.MultiplyRGBA(Color.Black)` (`:337`), i.e.
/// `(0, 0, 0, color.A)`, so the border fades with the text's alpha. The
/// four-way / big styles keep the opaque [`BORDER_BLACK`] (`Utils.cs:2625-2657`,
/// `:2682-2698`).
pub(crate) fn draw_border_string_faded(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    font: BorderFont,
    x: f32,
    y: f32,
    scale: f32,
    ring: &[[f32; 2]],
    color: [f32; 4],
    text: &str,
) {
    draw_border_string_shadow(
        r,
        lookups,
        font,
        x,
        y,
        scale,
        ring,
        border_shadow(color),
        color,
        text,
    );
}

/// [`draw_border_string`] with an explicit border colour — `UIText.ShadowColor`
/// (`UIText.cs:68-75`) can be swapped at runtime (the creative sliders'
/// `Button_OnMouseOver` sets `Main.OurFavoriteColor`, `CreativePowers.cs:952`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_border_string_shadow(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    font: BorderFont,
    x: f32,
    y: f32,
    scale: f32,
    ring: &[[f32; 2]],
    shadow: [f32; 4],
    color: [f32; 4],
    text: &str,
) {
    for [dx, dy] in ring {
        push_border_pass(font, r, lookups, x + dx, y + dy, scale, shadow, text);
    }
    push_border_pass(font, r, lookups, x, y, scale, color, text);
}

/// `Utils.DrawBorderString` (`Utils.cs:2671-2680`) shadow directions at its
/// `spread = 1.5f`: `ChatManager.ShadowDirections` (`ChatManager.cs:30-36`)
/// is `-X, +X, -Y, +Y`, each scaled by the spread (`:343`). The generic
/// `DrawBorderString` arm therefore draws four ±1.5 px black passes, not a
/// single `(+1, +1)` corner (K8-15).
pub(crate) const BORDER_STRING_SHADOW: [[f32; 2]; 4] = [
    [-1.5, 0.0],
    [1.5, 0.0],
    [0.0, -1.5],
    [0.0, 1.5],
];

/// `Utils.DrawBorderString` (`Utils.cs:2671-2680`) at scale 1 through the ui
/// font: the four `ChatManager.DrawColorCodedStringWithShadow` passes at
/// `spread = 1.5` ([`BORDER_STRING_SHADOW`], `ChatManager.cs:335-345`), then
/// the colour — the same convention as `uistate::draw_text_panel`.
pub(crate) fn border_string(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    tint: [f32; 4],
    text: &str,
) {
    draw_border_string_faded(
        r,
        lookups,
        BorderFont::Ui,
        x,
        y,
        1.0,
        &BORDER_STRING_SHADOW,
        tint,
        text,
    );
}

/// `FontAssets.MouseText.MeasureString(text).X` at `scale` when the retail sheet
/// is loaded (the renderer-free twin of [`hud_text_width`]).
pub(crate) fn ui_font_width(lookups: &assets::Lookups, text: &str, scale: f32) -> Option<f32> {
    lookups.ui_font.as_ref().map(|f| font_width(f, text, scale))
}

/// `MouseText`'s bare `LineSpacing * scale` — the lower bound of
/// `MeasureString(text).Y` and the row step (`ChatManager.LayoutSnippets`'s
/// `pos.Y += font.LineSpacing * scale.Y`). For a concrete text box, which
/// floors the line with the glyph `Padding.Height` (`DynamicSpriteFont.cs:311`,
/// A08-0390), use [`ui_font_text_height`].
pub(crate) fn ui_font_height(lookups: &assets::Lookups, scale: f32) -> Option<f32> {
    lookups.ui_font.as_ref().map(|f| f.line_spacing * scale)
}

/// `FontAssets.MouseText.MeasureString(text).Y` at `scale` when the retail
/// sheet is loaded — the full multi-line box including the per-line glyph
/// `Padding.Height` floor (`DynamicSpriteFont.cs:311`,
/// `text_wrap::measure_string`). `None` in the bitmap-only fallback (callers
/// keep their 8 px estimate). Text-bearing twin of [`ui_font_height`]
/// (A08-0389 / A08-0390).
pub(crate) fn ui_font_text_height(
    lookups: &assets::Lookups,
    text: &str,
    scale: f32,
) -> Option<f32> {
    lookups
        .ui_font
        .as_ref()
        .map(|f| super::text_wrap::measure_string(Some(f), text).1 * scale)
}

/// `font.MeasureString(text)` at scale 1 as an `[x, y]` pair through
/// [`super::text_wrap::measure_string`]: the width is the widest line and the
/// height carries the per-line glyph `Padding.Height` floor
/// (`DynamicSpriteFont.cs:311`), empty text measures `[0.0, 0.0]`. Replaces
/// the `[font_width(f, &text, 1.0), f.line_spacing]` pairs that dropped the
/// floor and the newline rows (A09-0386). Retail sheets only — callers keep
/// their own bitmap-only fallback for `None`.
pub(crate) fn font_text_size(font: &assets::UiFont, text: &str) -> [f32; 2] {
    let (w, h) = super::text_wrap::measure_string(Some(font), text);
    [w, h]
}

/// `FontAssets.DeathText.MeasureString(text).X` (`Main.DrawSettingButton`'s
/// `vector3.X`, `Main.cs::DrawSettingButton`) when the retail sheet is loaded.
pub(crate) fn death_font_width(lookups: &assets::Lookups, text: &str) -> Option<f32> {
    lookups.death_font.as_ref().map(|f| font_width(f, text, 1.0))
}

/// The Death-font width a large `UITextPanel` measures (`UITextPanel.cs:126-131`),
/// or the bitmap fallback's.
pub(crate) fn large_text_width(r: &SpriteRenderer, lookups: &assets::Lookups, text: &str) -> f32 {
    match &lookups.death_font {
        Some(f) => font_width(f, text, 1.0),
        None => r.text_width(text, 1.0),
    }
}

/// `(float)(Main.screenWidth / 2) - width / 2f`
/// (`Main.cs::DrawInterface_35_YouDied`): `Main.screenWidth` is an `int`, so the
/// midpoint is an integer division; only the measured half-width is a float
/// subtraction.
fn death_center_x(screen_x: f32, w: f32) -> f32 {
    (screen_x as i32 / 2) as f32 - w / 2.0
}

/// The death screen's centered line through the Death font —
/// `Main.DrawDeathText`'s `DrawString(DeathText, ...)` shape
/// (`Main.cs::DrawInterface_35_YouDied`, 46498): the text centered at the screen's midpoint X at
/// the given Y, the death-tint alpha applied by the caller. This is a single
/// glyph pass — the source's `SpriteBatch.DrawString` draws no border/shadow
/// (`DynamicSpriteFontExtensionMethods.DrawString` → `InternalDraw`).
pub(crate) fn draw_death_string(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen_x: f32,
    y: f32,
    color: [f32; 4],
    text: &str,
) {
    let w = match &lookups.death_font {
        Some(f) => font_width(f, text, 1.0),
        None => r.text_width(text, 1.0),
    };
    let x = death_center_x(screen_x, w);
    push_border_pass(BorderFont::Death, r, lookups, x, y, 1.0, color, text);
}

/// The Death font's bare `LineSpacing` (the lower bound of
/// `MeasureString(text).Y`, or the 26 px fallback) — a row step, not the
/// measured height of a concrete text; use [`death_font_text_height`] for
/// that (A08-0389).
pub(crate) fn death_line_height(lookups: &assets::Lookups) -> f32 {
    lookups.death_font.as_ref().map_or(26.0, |f| f.line_spacing)
}

/// `FontAssets.DeathText.MeasureString(text).Y` with the glyph
/// `Padding.Height` floor (`DynamicSpriteFont.cs:311`; A08-0389), or `None`
/// in the bitmap-only fallback. Text-bearing twin of [`death_line_height`].
pub(crate) fn death_font_text_height(lookups: &assets::Lookups, text: &str) -> Option<f32> {
    lookups
        .death_font
        .as_ref()
        .map(|f| super::text_wrap::measure_string(Some(f), text).1)
}

/// The death screen's scaled line — `ChatManager.DrawColorCodedString` at the
/// skip prompt's `(1 + num5) * num2` scale
/// (`Main.cs::DrawInterface_35_YouDied`, 46533-46536), centred
/// like [`draw_death_string`]. `DrawColorCodedString` is a single
/// `SpriteBatch.DrawString` per snippet — no shadow (`ChatManager.cs:218-237`).
pub(crate) fn draw_death_string_scaled(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen_x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &str,
) {
    let w = match &lookups.death_font {
        Some(f) => font_width(f, text, scale),
        None => r.text_width(text, scale),
    };
    let x = death_center_x(screen_x, w);
    push_border_pass(BorderFont::Death, r, lookups, x, y, scale, color, text);
}

/// The death screen's small "Dropped coins" line — the `MouseText` font
/// (`Main.cs::DrawInterface_35_YouDied`, 46502-46503), centered like the big line above and also a single
/// `SpriteBatch.DrawString` pass (no four-way border shadow).
pub(crate) fn draw_dropped_coins(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen_x: f32,
    y: f32,
    color: [f32; 4],
    text: &str,
) {
    let w = hud_text_width(r, lookups, text, 1.0);
    let x = death_center_x(screen_x, w);
    push_border_pass(BorderFont::Ui, r, lookups, x, y, 1.0, color, text);
}

// --- UIText (the element half, W4-d83 research/18b row 53) --------------------
//
// `GameContent/UI/Elements/UIText.cs:13-195`. The immediate draws above
// already mirror its draw offsets (`crafting.rs:93-95`, `keyboard.rs:809`);
// this is the element's *state machine*: the InternalSetText metrics, the
// min-size pins and the DrawSelf position/scale maths as pure code. The
// snippet layout (`ChatManager.LayoutSnippets`) is the caller's — the
// measured width comes in, the wrap itself is `bestiary.rs::wrap_text`'s
// greedy pass.

/// `OnInternalTextChange` subscribers (`UIText.cs:80`, `:191-194`): the
/// callbacks fire after every `InternalSetText` recompute. Shared behind
/// `Rc<RefCell<_>>` so `TextElement` keeps `Clone`/`Debug`/`PartialEq`
/// (equality compares the metric fields, and clones share the subscribers
/// like event delegates on one element).
#[derive(Clone, Default)]
struct TextChangeListeners(std::rc::Rc<std::cell::RefCell<Vec<Box<dyn FnMut()>>>>);

impl std::fmt::Debug for TextChangeListeners {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TextChangeListeners(..)")
    }
}

impl PartialEq for TextChangeListeners {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// `UIText` (`UIText.cs:13-195`), research/18b row 53 (W4-d83): the label
/// element every screen appends. The port keeps the fields the draw and the
/// layout read; the parsed snippet list is the caller's (the port's screens
/// draw plain strings). A08-0391 closes the element half: `OnInternalTextChange`
/// ([`Self::on_internal_text_change`]), `Recalculate` ([`Self::recalculate`])
/// and `DrawSelf` ([`Self::draw_self`]) are modelled alongside the pure
/// geometry; no screen instantiates it yet (the bestiary draws directly).
#[derive(Clone, Debug, PartialEq)]
pub struct TextElement {
    /// `_text.ToString()` (`:15`, `:35`).
    pub text: String,
    /// `_textScale = 1f` (`:17`).
    pub text_scale: f32,
    /// `_isLarge` (`:21`) — DeathText font when true, MouseText otherwise
    /// (`:157`, `:178`).
    pub large: bool,
    /// `_color = Color.White` (`:23`) / `TextColor` (`:56-66`).
    pub color: [u8; 4],
    /// `_shadowColor = Color.Black` (`:25`) / `ShadowColor` (`:68-78`).
    pub shadow_color: [u8; 4],
    /// `_isWrapped` (`:27`) — set through [`Self::set_is_wrapped`], which
    /// re-runs InternalSetText (`:43-53`).
    is_wrapped: bool,
    /// `DynamicallyScaleDownToWidth` (`:29`).
    pub dynamically_scale_down_to_width: bool,
    /// `TextOriginX = 0.5f` (`:37`, ctor `:84`).
    pub text_origin_x: f32,
    /// `TextOriginY = 0f` (`:39`, ctor `:85`).
    pub text_origin_y: f32,
    /// `WrappedTextBottomPadding = 20f` (`:41`, ctor `:87`).
    pub wrapped_text_bottom_padding: f32,
    /// `_textSize` (`:19`) — the InternalSetText result.
    pub text_size: [f32; 2],
    /// `MinWidth`/`MinHeight` pixels (`:189-190`).
    pub min_size: [f32; 2],
    /// `on_internal_text_change` handlers (`:80`, `:191-194`).
    text_change_listeners: TextChangeListeners,
}

impl TextElement {
    /// The ctor (`:82-89`): origins (0.5, 0), wrap off, bottom padding 20,
    /// then `InternalSetText`. `measured_w` is the caller's
    /// `ChatManager.GetStringSize` width at `text_scale` (the wrapped case
    /// passes the laid-out block's size).
    pub fn new(text: &str, text_scale: f32, large: bool, measured: [f32; 2]) -> Self {
        let mut t = Self {
            text: String::new(),
            text_scale,
            large,
            color: [255, 255, 255, 255],
            shadow_color: [0, 0, 0, 255],
            is_wrapped: false,
            dynamically_scale_down_to_width: false,
            text_origin_x: 0.5,
            text_origin_y: 0.0,
            wrapped_text_bottom_padding: 20.0,
            text_size: [0.0, 0.0],
            min_size: [0.0, 0.0],
            text_change_listeners: TextChangeListeners::default(),
        };
        t.internal_set_text(text, text_scale, large, measured, [0.0; 4]);
        t
    }

    /// `InternalSetText`'s metrics half (`:170-195`): `_textSize` keeps the
    /// measured width; the height is the wrapped block's height **+
    /// WrappedTextBottomPadding * scale** (`:181-183`) or the fixed
    /// `(large ? 32 : 16) * scale` (`:187`). `MinWidth` is 0 when wrapped or
    /// dynamically scaled, else `_textSize.X + padding L+R`; `MinHeight` is
    /// always `_textSize.Y + padding T+B` (`:189-190`). `padding` is
    /// `[left, right, top, bottom]`.
    pub fn internal_set_text(
        &mut self,
        text: &str,
        text_scale: f32,
        large: bool,
        measured: [f32; 2],
        padding: [f32; 4],
    ) {
        self.text = text.to_string();
        self.text_scale = text_scale;
        self.large = large;
        let mut size = measured;
        if self.is_wrapped {
            size[1] += self.wrapped_text_bottom_padding * text_scale; // `:183`
        } else {
            size[1] = (if large { 32.0 } else { 16.0 }) * text_scale; // `:187`
        }
        self.text_size = size;
        self.min_size = [
            if self.is_wrapped || self.dynamically_scale_down_to_width {
                0.0
            } else {
                size[0] + padding[0] + padding[1] // `:189`
            },
            size[1] + padding[2] + padding[3], // `:190`
        ];
        // `:191-194` — `if (OnInternalTextChange != null) OnInternalTextChange();`
        // A08-0391: the bestiary panels subscribe to sync their height with
        // `MinHeight` (`FlavorTextBestiaryInfoElement.cs:48-53`).
        for handler in self.text_change_listeners.0.borrow_mut().iter_mut() {
            handler();
        }
    }

    /// `OnInternalTextChange += handler` (`UIText.cs:80`): registers a
    /// callback fired after every `InternalSetText` recompute (`:191-194`).
    pub fn on_internal_text_change(&mut self, handler: impl FnMut() + 'static) {
        self.text_change_listeners.0.borrow_mut().push(Box::new(handler));
    }

    /// `Recalculate()` (`UIText.cs:100-104`): re-runs `InternalSetText` with
    /// the stored text/scale/large. The caller re-supplies `measured` because
    /// the snippet layout is the caller's seam.
    pub fn recalculate(&mut self, measured: [f32; 2], padding: [f32; 4]) {
        let text = self.text.clone();
        self.internal_set_text(&text, self.text_scale, self.large, measured, padding);
    }

    /// `SetText(text)` (`:106-109`): keeps the current scale/large; the
    /// caller re-measures.
    pub fn set_text(&mut self, text: &str, measured: [f32; 2], padding: [f32; 4]) {
        self.internal_set_text(text, self.text_scale, self.large, measured, padding);
    }

    /// `IsWrapped` setter (`:43-54`): assigns the flag and re-runs
    /// `InternalSetText` (`:52`), mirroring the C# property setter so the
    /// wrapped metrics can never go stale.
    pub fn set_is_wrapped(&mut self, value: bool, measured: [f32; 2], padding: [f32; 4]) {
        self.is_wrapped = value;
        let text = self.text.clone();
        self.internal_set_text(&text, self.text_scale, self.large, measured, padding);
    }

    /// `DrawSelf`'s geometry (`:126-160`). `inner` is
    /// `GetInnerDimensions()` `[x, y, w, h]`. Returns the draw position, the
    /// effective scale and the shadow tint:
    /// - y starts at `inner.y - (large ? 10 : 2) * scale` (`:132-139`);
    /// - `DynamicallyScaleDownToWidth` with `_textSize.X > inner.W` shrinks
    ///   scale and textSize by `inner.W / _textSize.X` (`:143-153`);
    /// - the origins centre what's left: `x += (W - textSize.X) * OriginX`,
    ///   `y += (H - textSize.Y) * OriginY` (`:154-155`);
    /// - the shadow is `_shadowColor * ((float)(int)_color.A / 255f)`
    ///   (`:156`) — the text's alpha fades the shadow with it.
    pub fn draw_geometry(&self, inner: [f32; 4]) -> ([f32; 2], f32, [u8; 4]) {
        let mut scale = self.text_scale;
        let mut size = self.text_size;
        let mut pos = [
            inner[0],
            inner[1] - (if self.large { 10.0 } else { 2.0 }) * self.text_scale,
        ];
        if self.dynamically_scale_down_to_width && size[0] > inner[2] {
            let num = inner[2] / size[0]; // `:145`
            scale *= num; // `:151`
            size = [size[0] * num, size[1] * num]; // `:152`
        }
        pos[0] += (inner[2] - size[0]) * self.text_origin_x; // `:154`
        pos[1] += (inner[3] - size[1]) * self.text_origin_y; // `:155`
        let shadow = super::color::mul(self.shadow_color, self.color[3] as f32 / 255.0);
        (pos, scale, shadow)
    }

    /// `DrawSelf` (`:126-160`): the geometry from [`Self::draw_geometry`],
    /// the four `spread = 1.5` shadow passes in the faded shadow colour and
    /// the fill in `color`, through `MouseText` or `DeathText` when `large`
    /// (`:157-159`). A08-0391.
    pub fn draw_self(
        &self,
        r: &mut SpriteRenderer,
        lookups: &assets::Lookups,
        inner: [f32; 4],
    ) {
        let (pos, scale, shadow) = self.draw_geometry(inner);
        let font = if self.large {
            BorderFont::Death
        } else {
            BorderFont::Ui
        };
        draw_border_string_shadow(
            r,
            lookups,
            font,
            pos[0],
            pos[1],
            scale,
            &BORDER_STRING_SHADOW,
            super::color::tint(shadow),
            super::color::tint(self.color),
            &self.text,
        );
    }
}

#[cfg(test)]
mod element_tests {
    use super::*;

    /// `InternalSetText` (`UIText.cs:181-190`): unwrapped height is the
    /// fixed (16/32)*scale, wrapped adds 20*scale to the measured block;
    /// MinWidth zeroes for wrapped/dynamic, MinHeight always adds padding.
    #[test]
    fn the_text_metrics_pin_the_min_sizes() {
        let t = TextElement::new("Hi", 1.0, false, [20.0, 99.0]);
        assert_eq!(t.text_size, [20.0, 16.0], "the measured height is replaced");
        assert_eq!(t.min_size, [20.0, 16.0]);
        let big = TextElement::new("Hi", 0.8, true, [20.0, 99.0]);
        assert_eq!(big.text_size, [20.0, 25.6]); // 32 * 0.8
        let mut w = TextElement::new("a b c", 1.0, false, [40.0, 32.0]);
        w.set_is_wrapped(true, [40.0, 32.0], [2.0, 2.0, 1.0, 1.0]);
        assert_eq!(w.text_size, [40.0, 52.0], "32 + 20*1 (`:183`)");
        assert_eq!(w.min_size, [0.0, 54.0], "wrapped MinWidth 0 (`:189`)");
        let mut d = TextElement::new("long", 1.0, false, [80.0, 16.0]);
        d.dynamically_scale_down_to_width = true;
        d.internal_set_text("long", 1.0, false, [80.0, 16.0], [0.0; 4]);
        assert_eq!(d.min_size, [0.0, 16.0], "dynamic MinWidth 0 too");
    }

    /// `DrawSelf` (`UIText.cs:131-156`): the -2*scale shift, the 0.5
    /// horizontal centre, the dynamic shrink when the text overflows, and
    /// the shadow riding the text alpha (Black * 128/255 truncates to
    /// alpha 128).
    #[test]
    fn the_draw_geometry_centres_shrinks_and_fades_the_shadow() {
        let t = TextElement::new("Hi", 1.0, false, [20.0, 16.0]);
        let (pos, scale, shadow) = t.draw_geometry([100.0, 50.0, 60.0, 16.0]);
        // y = 50 - 2; x = 100 + (60-20)*0.5 = 120; OriginY 0 adds nothing.
        assert_eq!(pos, [120.0, 48.0]);
        assert_eq!(scale, 1.0);
        assert_eq!(shadow, [0, 0, 0, 255]);
        let mut d = TextElement::new("long", 1.0, false, [80.0, 16.0]);
        d.dynamically_scale_down_to_width = true;
        d.color = [255, 255, 255, 128];
        let (pos, scale, shadow) = d.draw_geometry([0.0, 0.0, 40.0, 16.0]);
        assert_eq!(scale, 0.5, "40/80 shrink (`:145-151`)");
        assert_eq!(pos, [0.0, -2.0], "the shrunk size fills the width");
        assert_eq!(shadow, [0, 0, 0, 128], "the alpha fades the shadow (`:156`)");
        // The large font shifts -10*scale instead (`:134`).
        let big = TextElement::new("Hi", 1.0, true, [20.0, 32.0]);
        assert_eq!(big.draw_geometry([0.0, 20.0, 20.0, 32.0]).0, [0.0, 10.0]);
    }

    /// `Utils.DrawBorderString` (`Utils.cs:2671-2680`) rides
    /// `ChatManager.DrawColorCodedStringWithShadow` with `spread = 1.5f`
    /// over the four `ShadowDirections` (`ChatManager.cs:30-36`). The
    /// generic label is not a single (+1,+1) corner shadow (K8-15).
    #[test]
    fn the_border_string_shadow_is_four_way_at_one_and_a_half() {
        assert_eq!(
            BORDER_STRING_SHADOW,
            [[-1.5, 0.0], [1.5, 0.0], [0.0, -1.5], [0.0, 1.5]]
        );
    }

    /// c23320/c23321 — the font walkers iterate UTF-16 code units like
    /// `DynamicSpriteFont.MeasureString`/`InternalDrawFast` (`foreach (char c)`),
    /// so U+1F600 is its surrogate pair D83D DE00 and each unit takes the `'?'`
    /// fallback: 2 x 8 = 16 px, not one 8 px glyph.
    #[test]
    fn non_bmp_scalars_measure_as_two_utf16_units() {
        let mut f = assets::UiFont {
            line_spacing: 16.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        for c in ' '..='~' {
            f.glyphs.insert(
                c,
                assets::FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad: [0.0; 4],
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        assert_eq!(font_width(&f, "?", 1.0), 8.0);
        assert_eq!(font_width(&f, "😀", 1.0), 16.0);
        assert_eq!(font_width(&f, "a😀b", 1.0), 32.0);
    }

    /// A flat 8x12 ASCII font (line spacing 16) whose `W` carries a 20 px
    /// `Padding.Height` (`pad[3]`), so `MeasureString("W").Y` exceeds the line.
    fn padded_font() -> assets::UiFont {
        let mut f = assets::UiFont {
            line_spacing: 16.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        for c in ' '..='~' {
            let pad = if c == 'W' { [0.0, 0.0, 8.0, 20.0] } else { [0.0; 4] };
            f.glyphs.insert(
                c,
                assets::FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad,
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        f
    }

    /// A08-0389 / `DynamicSpriteFont.cs:311` (`zero.Y = Math.Max(zero.Y,
    /// Padding.Height)`): the text-aware height helper applies the glyph
    /// `Padding.Height` floor over the `LineSpacing` baseline, while the bare
    /// `line_height`/`ui_font_height` stay the row-step lower bound.
    #[test]
    fn a08_0389_text_height_floors_line_with_padding_height() {
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(padded_font());
        assert_eq!(line_height(&lookups), 16.0);
        assert_eq!(ui_font_height(&lookups, 1.0), Some(16.0));
        assert_eq!(ui_font_text_height(&lookups, "a", 1.0), Some(16.0));
        assert_eq!(ui_font_text_height(&lookups, "W", 1.0), Some(20.0));
        assert_eq!(ui_font_text_height(&lookups, "W", 0.5), Some(10.0));
        // `MeasureString("W\na")`: the floor is per line, plus 16 per newline.
        assert_eq!(ui_font_text_height(&lookups, "W\na", 1.0), Some(32.0));
        lookups.ui_font = None;
        assert_eq!(ui_font_text_height(&lookups, "W", 1.0), None);
    }

    /// A08-0390 / `ChatManager.GetStringSize` (`ChatManager.cs:162`, `:197`)
    /// and `MeasureString`'s `zero.Y` floor: the text-aware MouseText and
    /// DeathText height helpers both apply the glyph `Padding.Height`, and the
    /// death fallback stays 26 px when the retail sheet is absent.
    #[test]
    fn a08_0390_ui_and_death_text_heights_include_padding_floor() {
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(padded_font());
        lookups.death_font = Some(padded_font());
        assert_eq!(ui_font_text_height(&lookups, "W", 1.0), Some(20.0));
        assert_eq!(ui_font_text_height(&lookups, "A", 0.5), Some(8.0));
        assert_eq!(death_font_text_height(&lookups, "W"), Some(20.0));
        assert_eq!(death_font_text_height(&lookups, "A"), Some(16.0));
        assert_eq!(death_line_height(&lookups), 16.0);
        lookups.death_font = None;
        assert_eq!(death_font_text_height(&lookups, "W"), None);
        assert_eq!(death_line_height(&lookups), 26.0);
    }

    /// A09-0386 / `DynamicSpriteFont.MeasureString` (`DynamicSpriteFont.cs:
    /// 272-318`): the `[x, y]` pair replaces the old
    /// `[font_width, line_spacing]` arithmetic — the height floors each line
    /// with the glyph `Padding.Height`, adds `LineSpacing` per newline and is
    /// zero for empty text.
    #[test]
    fn a09_0386_font_text_size_matches_measure_string() {
        let f = padded_font();
        assert_eq!(font_text_size(&f, "a"), [8.0, 16.0]);
        assert_eq!(font_text_size(&f, "W"), [8.0, 20.0]);
        assert_eq!(font_text_size(&f, "W\na"), [8.0, 32.0]);
        assert_eq!(font_text_size(&f, ""), [0.0, 0.0]);
    }

    /// A08-0391 / `UIText.cs:191-194`: `OnInternalTextChange` fires after
    /// every `InternalSetText` recompute (`SetText`, `IsWrapped`,
    /// `Recalculate`) and `Recalculate` re-runs the metrics pass.
    #[test]
    fn a08_0391_internal_text_change_event_fires_and_recalculate_reruns() {
        use std::cell::Cell;
        use std::rc::Rc;
        let fired = Rc::new(Cell::new(0u32));
        let mut t = TextElement::new("Hi", 1.0, false, [16.0, 16.0]);
        let counter = Rc::clone(&fired);
        t.on_internal_text_change(move || counter.set(counter.get() + 1));
        t.set_text("Hello", [40.0, 16.0], [0.0; 4]);
        assert_eq!(fired.get(), 1, "SetText -> InternalSetText fires (`:108`)");
        t.set_is_wrapped(true, [40.0, 32.0], [0.0; 4]);
        assert_eq!(fired.get(), 2, "IsWrapped setter re-runs it (`:52`)");
        t.recalculate([40.0, 48.0], [2.0, 2.0, 1.0, 1.0]);
        assert_eq!(fired.get(), 3, "Recalculate re-runs it (`:102`)");
        assert_eq!(t.text_size, [40.0, 68.0]); // 48 + 20 wrapped bottom padding
        assert_eq!(t.min_size, [0.0, 70.0]); // wrapped MinWidth 0, + T/B padding
        // Clones keep working (callbacks are shared through the Rc).
        let clone = t.clone();
        assert_eq!(clone.text_size, t.text_size);
    }
}
