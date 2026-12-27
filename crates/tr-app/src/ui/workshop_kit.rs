//! The shared pieces of the Workshop/ResourcePack screen cluster (W4-d84,
//! research/18 rows 1-6): the list-screen chrome the four workshop screens
//! share, the `UIResourcePack` card, the `UIIconTextButton` Publish button and
//! the `UIText` word-wrap the hub/info descriptions ride.
//!
//! Every geometry helper cites its C# block; the screens
//! (`workshop_hub.rs`, `workshop_publish.rs`, `resource_packs.rs`,
//! `resource_pack_info.rs`) build their layouts through these so the draw and
//! the click table cannot drift apart (Review Focus 2).

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::resource_pack::ResourcePack;
use crate::ui::text;
use crate::ui::uistate::{self, Style};
use crate::ui::{color, panel};

/// `new Color(33, 43, 79) * 0.8f` — the cluster's container panel background
/// (`UIWorkshopHub.cs:66`, `UIResourcePackSelectionMenu.cs:305`, the three
/// workshop lists' `:48/:51/:54`); XNA byte truncation `(26, 34, 63, 204)`.
pub(crate) const CLUSTER_PANEL_BG: [u8; 4] = [26, 34, 63, 204];

/// `new Color(73, 94, 171)` — the cluster's title-panel background
/// (`UIWorkshopHub.cs:75`, `UIResourcePackSelectionMenu.cs:378`, the workshop
/// titles' `:68/:65/:71`).
pub(crate) const TITLE_BG: [u8; 4] = [73, 94, 171, 255];

/// The workshop list screens' shared root (`UIWorkshopSelectResourcePackToPublish.cs:42-47`,
/// `UIWorkshopSelectWorldToPublish.cs:39-44`, `UIWorkshopWorldImport.cs:45-50`):
/// `Width (0, 0.8)`, `MaxWidth 650`, `Top 220`, `Height (-220, 1)`, `HAlign 0.5`.
pub(crate) fn workshop_root(screen: Vec2) -> [f32; 4] {
    uistate::resolve(
        [0.0, 0.0, screen.x, screen.y],
        Style::px(0.0),
        Style::px(220.0),
        Style::new(0.0, 0.8),
        Style::new(-220.0, 1.0),
        0.5,
        0.0,
        0.0,
        0.0,
        650.0,
        [0.0; 4],
    )
}

/// The workshop list screens' container panel (`:48-51` etc.): `Width (0, 1)`,
/// `Height (-110, 1)` of the root, `UIPanel`'s 12 px padding.
pub(crate) fn workshop_panel(root: [f32; 4]) -> [f32; 4] {
    uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(0.0, 1.0),
        Style::new(-110.0, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        root[2],
        [0.0; 4],
    )
}

/// The workshop list screens' title panel (`UIWorkshopSelectResourcePackToPublish.cs:64-68`
/// and twins): `UITextPanel` 0.8 large, `HAlign 0.5`, `Top -40`,
/// `SetPadding(15)`, bg `TITLE_BG` — sized only by `SetText`'s minimums
/// (`UITextPanel.cs:132-134`). `text_w` is the unscaled Death-font width.
pub(crate) fn workshop_title(root: [f32; 4], text_w: f32) -> [f32; 4] {
    uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-40.0),
        Style::px(0.0),
        Style::px(0.0),
        0.5,
        0.0,
        text_w * 0.8 + 30.0,
        32.0 * 0.8 + 30.0,
        root[2],
        [0.0; 4],
    )
}

/// The workshop list screens' centred Back panel (`:70-75` and twins):
/// `Width (-10, 0.5)`, `Height 50`, `VAlign 1`, `HAlign 0.5`, `Top -45`.
pub(crate) fn workshop_back(root: [f32; 4]) -> [f32; 4] {
    uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-45.0),
        Style::new(-10.0, 0.5),
        Style::px(50.0),
        0.5,
        1.0,
        0.0,
        0.0,
        root[2],
        [0.0; 4],
    )
}

/// The workshop list screens' scrollbar attach rect (`:59-62` and twins):
/// `UIScrollbar` `Width 20` (`UIScrollbar.cs:58-59`), `Height (0, 1)`,
/// `HAlign 1` of the panel inner.
pub(crate) fn workshop_scrollbar(panel_inner: [f32; 4]) -> [f32; 4] {
    uistate::resolve(
        panel_inner,
        Style::px(0.0),
        Style::px(0.0),
        Style::px(20.0),
        Style::new(0.0, 1.0),
        1.0,
        0.0,
        0.0,
        0.0,
        20.0,
        [0.0; 4],
    )
}

/// The workshop publish rows' `UIList` content height (`UIList.cs:120-128`):
/// the 82 px row (`UIWorkshopPublishResourcePackListItem.cs:97`) plus one
/// 5 px `ListPadding` per row (`:57`); a single row drops the padding.
pub(crate) fn publish_content_height(rows: usize) -> f32 {
    match rows {
        0 => 0.0,
        1 => 82.0,
        n => n as f32 * 87.0,
    }
}

/// The `UIResourcePack` card's content height: 102 px rows
/// (`UIResourcePack.cs:20`, `:46`) + the selection menu's 5 px `ListPadding`
/// (`UIResourcePackSelectionMenu.cs:342/351`).
pub(crate) fn pack_content_height(rows: usize) -> f32 {
    match rows {
        0 => 0.0,
        1 => 102.0,
        n => n as f32 * 107.0,
    }
}

/// `UIResourcePack`'s four static colours (`UIResourcePack.cs:24-30`), XNA
/// byte truncation applied: rest bg `(26,40,89)*0.8` = `(20,32,71,204)`, rest
/// border `(13,20,44)*0.8` = `(10,16,35,204)`, hover bg `(46,60,119)`, hover
/// border `(20,30,56)`.
pub(crate) const PACK_BG_REST: [u8; 4] = [20, 32, 71, 204];
pub(crate) const PACK_BORDER_REST: [u8; 4] = [10, 16, 35, 204];
pub(crate) const PACK_BG_HOVER: [u8; 4] = [46, 60, 119, 255];
pub(crate) const PACK_BORDER_HOVER: [u8; 4] = [20, 30, 56, 255];

/// One `UIResourcePack` card's geometry (`UIResourcePack.cs:40-96`): the
/// 102 px panel (`:46-48`), `SetPadding(5)` (`:51`), the icon block
/// (`DrawIcon`, `:109-114`) and the `ContentPanel` button strip
/// (`BuildChildren`, `:87-95`). `row_rect` is the scrolled list rect; `index`
/// picks the row at the 107 px pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PackCard {
    /// The card panel itself.
    pub card: [f32; 4],
    /// The 64x64 icon at `inner + (4, 14)` (`:112`).
    pub icon: [f32; 4],
    /// The 72x72 `Achievement_Borders` frame at `inner + (0, 10)` (`:113`).
    pub icon_border: [f32; 4],
    /// The name `UIText` position — `Left 77`, `Top 4` (`:59-65`).
    pub name_pos: [f32; 2],
    /// The author line position — `Top 4 + 16 + 6 = 26` (`:67-72`), scale 0.7.
    pub author_pos: [f32; 2],
    /// The divider strip — `Left 72`, `Top 26 + 16*0.7 + 10 = 47.2`,
    /// `Width (-80, 1)` (`:74-83`); the sheet's own height.
    pub divider: [f32; 4],
    /// The `ContentPanel` — `Left 77`, `Top 47.2 + divider_h + 5`,
    /// `Height 92 - top`, `Width (-77, 1)` (`:86-95`).
    pub content: [f32; 4],
}

/// Row `index`'s card geometry. `divider_h` is the `Images/UI/Divider` sheet
/// height (the C# `asset.Height()`, `:80`); 4 when the sheet is absent.
pub(crate) fn pack_card(row_rect: [f32; 4], index: usize, divider_h: f32) -> PackCard {
    let card = [row_rect[0], row_rect[1] + index as f32 * 107.0, row_rect[2], 102.0];
    let inner = uistate::inner(card, [5.0; 4]);
    // `BuildChildren`'s top walk (`:59-86`): name at 4 (16 tall, `UIText.cs:186`),
    // author at 4+16+6=26 (16*0.7 tall), divider at 26+11.2+10=47.2.
    let divider_top = 26.0 + 16.0 * 0.7 + 10.0;
    let content_top = divider_top + divider_h + 5.0;
    PackCard {
        card,
        // A08-0393 / UIResourcePack.cs:112-113: `(int)innerDimensions.X/Y`
        // truncates the inner origin before the integer offsets.
        icon: [inner[0].trunc() + 4.0, inner[1].trunc() + 4.0 + 10.0, 64.0, 64.0],
        icon_border: [inner[0].trunc(), inner[1].trunc() + 10.0, 72.0, 72.0],
        name_pos: [inner[0] + 77.0, inner[1] + 4.0],
        author_pos: [inner[0] + 77.0, inner[1] + 26.0],
        divider: [inner[0] + 72.0, inner[1] + divider_top, inner[2] - 80.0, divider_h],
        content: [
            inner[0] + 77.0,
            inner[1] + content_top,
            inner[2] - 77.0,
            92.0 - content_top,
        ],
    }
}

/// `UIIconTextButton` (`UIIconTextButton.cs:36-76`) as the Publish button uses
/// it (`UIWorkshopPublishResourcePackListItem.cs:78`): the ctor's 44x34 is
/// replaced by `SetText`'s icon branch (`:71-75`) — `Width = title_w +
/// icon_w + 26`, `Height = max(title_h, icon_h) + 16`. The title is a scale-1
/// `UIText` (16 tall, `UIText.cs:186`); `icon` is `Images/UI/Workshop/Publish`.
/// Returns `(width, height)`; the sheet-less fallback keeps the ctor's 44x34.
pub(crate) fn publish_button_size(
    r: &SpriteRenderer,
    lookups: &assets::Lookups,
) -> [f32; 2] {
    let title = crate::lang::text("Workshop.Publish");
    let title_w = text::hud_text_width(r, lookups, &title, 1.0);
    match lookups.workshop_publish_icon {
        Some(icon) => [
            title_w + icon.width as f32 + 26.0,
            16.0f32.max(icon.height as f32) + 16.0,
        ],
        None => [44.0, 34.0],
    }
}

/// `UIIconTextButton.DrawSelf` (`UIIconTextButton.cs:78-100`): the
/// `PanelGrayscale` 10-slice at `Color.Lerp(Black, _color, FadeFromBlack=1) *
/// _opacity` (rest: `InventoryDefaultColor` at 1.0, `:47`/`:118`; hover:
/// `Lerp(InventoryDefaultColor, White, 0.7)` at 0.7, `:111`), the icon at
/// `right - icon_w - 5`, vertically centred (`:98`), then the title `UIText`
/// (`SetText`, `:60-67`: `Left 10`, `VAlign 0.5`, white). The hover border
/// sheet (`CategoryPanelHighlight`) is loaded (`:42`) but never drawn by this
/// version's `DrawSelf` — kept out, like the source.
pub(crate) fn draw_publish_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    hover: bool,
) {
    let (base, opacity) = if hover {
        // `MouseOver` (`:111`): Lerp(InventoryDefaultColor, White, 0.7), 0.7.
        (color::lerp(uistate::INVENTORY_DEFAULT_COLOR, [255; 4], 0.7), 0.7)
    } else {
        // `SetColor(Lerp(Black, InventoryDefaultColor, 1), 1)` (`:47`).
        (uistate::INVENTORY_DEFAULT_COLOR, 1.0)
    };
    let tint = color::tint(color::mul(base, opacity));
    uistate::draw_spliced_panel(
        r, lookups, lookups.cc_panel_gray, rect, 10.0, 10.0, 10.0, 10.0, tint,
    );
    let title = crate::lang::text("Workshop.Publish");
    if let Some(icon) = lookups.workshop_publish_icon {
        // `:98` — Lerp(color, White, 0.7) * opacity, right-anchored, centred.
        let icon_tint = color::tint(color::mul(color::lerp(base, [255; 4], 0.7), opacity));
        let ix = rect[0] + rect[2] - icon.width as f32 - 5.0;
        let iy = rect[1] + rect[3] * 0.5 - (icon.height / 2) as f32;
        crate::ui::push_whole(
            r,
            lookups,
            &icon,
            [ix, iy, icon.width as f32, icon.height as f32],
            icon_tint,
        );
    }
    // The title `UIText` (`:60-67` + `UIText.DrawSelf`, `UIText.cs:126-159`):
    // `Left 10`, `VAlign 0.5` against the 16 px text height, `TextOriginX 0`.
    let ty = rect[1] + (rect[3] - 16.0) * 0.5 - 2.0;
    text::border_string(r, lookups, rect[0] + 10.0, ty, [1.0; 4], &title);
}

/// `UIText.IsWrapped`'s word wrap (`UIText.cs:178-179`): `ChatManager.
/// LayoutSnippets` passes each snippet through
/// `DynamicSpriteFont.CreateWrappedText` at the inner width, so the shared
/// [`crate::ui::text_wrap::create_wrapped_text`] builder (`WrappedTextBuilder`:
/// `\n` hard break, hyphenated over-wide words, the CJK break rules) produces
/// the rows. `large` picks `FontAssets.DeathText` over `MouseText`
/// (`UIText.cs:157,178`); the builder measures in unscaled glyph units, so
/// the screen-px width is divided by `scale` (`DynamicSpriteFont.cs:326`,
/// the same convention as `bestiary.rs::wrap_text` / `char_creation.rs`).
pub(crate) fn wrap_text(
    _r: &SpriteRenderer,
    lookups: &assets::Lookups,
    text_in: &str,
    scale: f32,
    max_w: f32,
    large: bool,
) -> Vec<String> {
    wrap_text_lookups(lookups, text_in, scale, max_w, large)
}

/// The renderer-free core of [`wrap_text`]: `font` is the same
/// `large ? DeathText : MouseText` choice (`UIText.cs:178`), so the builder
/// owns the lines and the callers' `lines.len()` heights follow it.
fn wrap_text_lookups(
    lookups: &assets::Lookups,
    text_in: &str,
    scale: f32,
    max_w: f32,
    large: bool,
) -> Vec<String> {
    let font = if large {
        lookups.death_font.as_ref()
    } else {
        lookups.ui_font.as_ref()
    };
    let max_w = if scale > 0.0 { max_w / scale } else { max_w };
    layout_rows(&crate::ui::text_wrap::create_wrapped_text(
        font,
        text_in,
        max_w,
        crate::lang::active_culture(),
    ))
}

/// `ChatManager.LayoutSnippets`' row split (`ChatManager.cs:154-174`): the
/// wrapped string is walked by '\n' and `if (num2 > 0)` yields only
/// non-empty runs, so trailing empty paragraphs add no row (and no height)
/// while an interior empty paragraph still advances `pos.Y` (kept as an
/// empty line). Empty text yields zero rows — `GetStringSize` over no
/// snippets is `(0, 0)` (`:189-199`).
fn layout_rows(wrapped: &str) -> Vec<String> {
    let mut lines: Vec<String> = wrapped.split('\n').map(str::to_string).collect();
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}

/// [`wrap_text`] over an injected measure — the renderer-free core the tests
/// and `flow.rs`'s pack-info height twin drive. The measure is the per-glyph
/// additive width (`font_width(ui_font, s, 1.0)` or the 8 px/char bitmap
/// fallback), so probing each unique glyph reconstructs the metrics-only
/// `UiFont` the shared builder consumes: the wrap itself is still
/// `text_wrap::create_wrapped_text` (`UIText.cs:178-179`,
/// `ChatManager.cs:153-174`), not a separate greedy pass.
pub(crate) fn wrap_text_with(
    text_in: &str,
    max_w: f32,
    width: impl Fn(&str) -> f32,
) -> Vec<String> {
    let space_w = width(" ");
    let mut font = assets::UiFont::default();
    let mut seen = std::collections::HashSet::new();
    // The tokenizer measures every glyph in the text plus the hard-break
    // hyphen (`AppendWithHardBreaks`, `WrappedTextBuilder.cs:117-149`).
    for c in text_in.chars().chain([' ', '-']) {
        if c < ' ' || !seen.insert(c) {
            continue;
        }
        let w = width(&c.to_string());
        font.glyphs.insert(
            c,
            assets::FontGlyph {
                uv: [0.0; 4],
                w: 0.0,
                h: 0.0,
                pad: [0.0; 4],
                kerning: [0.0, w, 0.0],
                layer: 0,
            },
        );
    }
    // `CharacterSpacing`: recovered from a two-space probe (additive
    // measure), clamped to the builder's non-negative spacing.
    font.spacing = (width("  ") - 2.0 * space_w).max(0.0);
    font.line_spacing = 16.0;
    font.fallback = ' ';
    layout_rows(&crate::ui::text_wrap::create_wrapped_text(
        Some(&font),
        text_in,
        max_w,
        crate::lang::active_culture(),
    ))
}

/// The wrapped description's total height — `ChatManager.GetStringSize`'s Y
/// over the wrapped layout (`UIText.cs:179-183`): one line spacing per line
/// plus `WrappedTextBottomPadding * scale` (the ctor default 20,
/// `UIText.cs:87`). The info menu's scrollbar view reads it.
pub(crate) fn wrapped_height(
    lookups: &assets::Lookups,
    lines: usize,
    scale: f32,
    large: bool,
    bottom_padding: f32,
) -> f32 {
    let line = if large {
        text::death_line_height(lookups) * scale
    } else {
        text::line_height(lookups) * scale
    };
    lines as f32 * line + bottom_padding * scale
}

/// `UIWorkshopPublishResourcePackListItem.DrawSelf`'s two info panels
/// (`:182-214`): the `InnerPanelBackground` 10-slice plates behind the
/// author/version lines, each `num2 = (inner_w - 22 - icon_w - button_w) / 2`
/// wide at the button's height, bottom-aligned. Shared by the world twin
/// (`UIWorkshopPublishWorldListItem.cs:102-138`, the difficulty/size plates).
pub(crate) fn draw_info_plate(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
) {
    uistate::draw_spliced_panel(
        r, lookups, lookups.ui_inner_panel, rect, 10.0, 10.0, 10.0, 10.0, [1.0; 4],
    );
}

/// The pack's author line — `Language.GetTextValue("UI.Author", Author)`
/// (`UIResourcePack.cs:68`, `UIResourcePackInfoMenu.cs:76`).
pub(crate) fn author_line(pack: &ResourcePack) -> String {
    crate::lang::text_args("UI.Author", &[pack.author.clone()])
}

/// The pack's version line — `UI.Version` with `GetFormattedVersion`
/// (`UIResourcePackInfoMenu.cs:83`, `ResourcePackVersion.cs:84-87`).
pub(crate) fn version_line(pack: &ResourcePack) -> String {
    crate::lang::text_args("UI.Version", &[pack.version.formatted()])
}

/// The scrollbar attach test the cluster's `Recalculate` overrides share
/// (`UIWorkshopSelectResourcePackToPublish.cs:84-102` and twins):
/// `UIList.UpdateScrollbar`'s `SetView(view, content)` then `CanScroll`
/// (`UIScrollbar.cs:49`) — the same clamp the select screens port
/// (`char_select::scrollbar_attaches`).
pub(crate) fn list_scrollbar_attaches(view_h: f32, content_h: f32) -> bool {
    panel::scrollbar_can_scroll(view_h.min(content_h), content_h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `UIResourcePack.cs:24-30` — the four static colours' XNA truncation.
    #[test]
    fn pack_card_colours_match_the_xna_truncation() {
        assert_eq!(PACK_BG_REST, color::mul([26, 40, 89, 255], 0.8));
        assert_eq!(PACK_BORDER_REST, color::mul([13, 20, 44, 255], 0.8));
        assert_eq!(PACK_BG_HOVER, [46, 60, 119, 255]);
        assert_eq!(PACK_BORDER_HOVER, [20, 30, 56, 255]);
    }

    /// `UIResourcePack.BuildChildren` (`:57-95`): the top walk 4 -> 26 ->
    /// 47.2 -> content, the icon block at `inner + (4, 14)` / `(0, 10)`.
    #[test]
    fn pack_card_geometry_follows_the_buildchildren_walk() {
        let list = [100.0, 200.0, 300.0, 500.0];
        let c = pack_card(list, 1, 4.0);
        assert_eq!(c.card, [100.0, 307.0, 300.0, 102.0]); // 107 pitch
        // inner = card + 5 padding.
        assert_eq!(c.icon, [109.0, 326.0, 64.0, 64.0]);
        assert_eq!(c.icon_border, [105.0, 322.0, 72.0, 72.0]);
        assert_eq!(c.name_pos, [182.0, 316.0]);
        assert_eq!(c.author_pos, [182.0, 338.0]);
        assert_eq!(c.divider, [177.0, 359.2, 210.0, 4.0]);
        // content top = 47.2 + 4 + 5 = 56.2; height 92 - 56.2 = 35.8.
        assert_eq!(c.content[0], 182.0);
        assert!((c.content[1] - 368.2).abs() < 1e-3);
        assert_eq!(c.content[2], 213.0);
        assert!((c.content[3] - 35.8).abs() < 1e-3);
    }

    /// A08-0393 / `UIResourcePack.cs:112-113`: `(int)innerDimensions.X/Y`
    /// truncates the inner origin before the icon/border offsets.
    #[test]
    fn a08_0393_pack_card_icon_rects_truncate_inner_origin() {
        let list = [100.5, 200.5, 300.0, 500.0];
        let c = pack_card(list, 0, 4.0);
        // inner = [105.5, 205.5, 290.0, 92.0] -> truncated (105, 205).
        assert_eq!(c.icon, [109.0, 219.0, 64.0, 64.0]);
        assert_eq!(c.icon_border, [105.0, 215.0, 72.0, 72.0]);
    }

    /// `UIList.cs:120-128` — the content heights: one row drops the padding.
    #[test]
    fn content_heights_drop_the_padding_for_a_single_row() {
        assert_eq!(publish_content_height(0), 0.0);
        assert_eq!(publish_content_height(1), 82.0);
        assert_eq!(publish_content_height(3), 261.0);
        assert_eq!(pack_content_height(0), 0.0);
        assert_eq!(pack_content_height(1), 102.0);
        assert_eq!(pack_content_height(3), 321.0);
    }

    /// `Color.Lerp` per byte with truncation — the `UIIconTextButton` hover
    /// tint (`:111`): Lerp((63,65,151), White, 0.7) = (197,198,223).
    #[test]
    fn color_lerp_truncates_like_xna() {
        assert_eq!(
            color::lerp([63, 65, 151, 255], [255; 4], 0.7),
            [197, 198, 223, 255]
        );
        assert_eq!(color::lerp([0; 4], [255; 4], 0.0), [0; 4]);
        assert_eq!(color::lerp([0; 4], [255; 4], 1.0), [255; 4]);
    }

    /// A synthetic metrics-only font: every ASCII glyph 8 px wide
    /// (`kerning (0, 8, 0)`), spacing 0 — the same table `text_wrap`'s tests
    /// use. `w` sets the per-glyph advance (8 for Mouse_Text, 16 for a
    /// Death-text stand-in).
    fn flat_font(w: f32) -> assets::UiFont {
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
                    w,
                    h: 12.0,
                    pad: [0.0; 4],
                    kerning: [0.0, w, 0.0],
                    layer: 1,
                },
            );
        }
        f
    }

    /// c2607 — `UIText.IsWrapped` (`UIText.cs:178-179`) goes through
    /// `ChatManager.LayoutSnippets` (`ChatManager.cs:153-174`) and the
    /// ReLogic `WrappedTextBuilder`: '\n' is a hard break, an over-wide word
    /// is hyphenated, and an empty text yields no rows (`num2 > 0` guards
    /// every yield). The old greedy `split_whitespace` pass kept an
    /// over-long word whole and returned `[""]` for "".
    #[test]
    fn wrap_text_matches_the_layout_snippets_builder() {
        let width = |s: &str| s.chars().count() as f32 * 8.0;
        // Greedy fit: "aa bb" = 40 fits exactly (`num <= maxWidth`), "cc" wraps.
        let lines = wrap_text_with("aa bb cc", 40.0, width);
        assert_eq!(lines, vec!["aa bb", "cc"]);
        // `ChatManager.LayoutSnippets` (`ChatManager.cs:156-168`): `num2 > 0`
        // guards the yield, so "" lays out zero rows (`GetStringSize` is
        // `(0, 0)`), and a trailing '\n' emits no empty tail row.
        assert!(wrap_text_with("", 40.0, width).is_empty());
        assert_eq!(wrap_text_with("one\n", 1000.0, width), vec!["one"]);
        // `WrappedTextBuilder.AppendWithHardBreaks` (`:117-149`): an
        // over-wide word breaks with '-' (4 chars + '-' = 40 px); the
        // committed row keeps its trailing space ("a ").
        let lines = wrap_text_with("a abcdefghij b", 40.0, width);
        assert_eq!(lines, vec!["a ", "abcd-", "efgh-", "ij b"]);
        // Explicit '\n' is a hard break (`WrappedTextBuilder.Build`, `:155-167`).
        assert_eq!(wrap_text_with("one\ntwo", 1000.0, width), vec!["one", "two"]);
    }

    /// c2607 — `wrap_text` picks `FontAssets.DeathText` for `large`
    /// (`UIText.cs:157,178`) and hands the builder the screen-px width
    /// divided by `scale` (`DynamicSpriteFont.cs:326`). At 80 px: the 8 px
    /// Mouse_Text fits "aa bb cc" (8 chars = 64 <= 80), the 16 px death
    /// stand-in wraps after "aa bb" (5 chars = 80).
    #[test]
    fn wrap_text_uses_the_font_choice_and_divides_the_width_by_scale() {
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(flat_font(8.0));
        lookups.death_font = Some(flat_font(16.0));
        assert_eq!(
            wrap_text_lookups(&lookups, "aa bb cc", 1.0, 80.0, false),
            vec!["aa bb cc"]
        );
        assert_eq!(
            wrap_text_lookups(&lookups, "aa bb cc", 1.0, 80.0, true),
            vec!["aa bb", "cc"]
        );
        // Scale 0.5 in a 40 px box = 80 unscaled units: the whole Mouse_Text
        // line fits (the old code wrapped against the builder in px).
        assert_eq!(
            wrap_text_lookups(&lookups, "aa bb cc", 0.5, 40.0, false),
            vec!["aa bb cc"]
        );
    }
}
