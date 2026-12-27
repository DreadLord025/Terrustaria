//! `UIResourcePackInfoMenu` (`GameContent/UI/States/UIResourcePackInfoMenu.cs:
//! 15-210`) — the pack-info screen: the name/author/version header, the
//! divider, the wrapped description in a scrollable list and the centred
//! Back panel. W4-d84 row 6; `FrontScreen::ResourcePackInfo`.
//!
//! The description wraps through `ChatManager.LayoutSnippets`' walk over
//! `DynamicSpriteFont.CreateWrappedText` (`ChatManager.cs:153-174`) using the
//! shared `text_wrap::create_wrapped_text` port, and `GetStringSize`
//! (`ChatManager.cs:191-199`) measures the rows including their trailing
//! spaces.
//!
//! Deviations (docs/ANALYSIS.md "The Workshop/ResourcePack screens"):
//! - The scrollbar handle's hover tint is derived here from the live handle
//!   rect; its drag tint (`UIScrollbar.cs:123`, `_isDragging`) awaits the
//!   `App.front_scroll_drag` flag from `app/flow.rs` (c2562 PARTIAL).
//! - The gamepad snap points (`SetupGamepadPoints`, `:194-209`) are out of
//!   scope (§J.3).

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::chat::{ChatSpan, ChatSnippetKind};
use crate::resource_pack::ResourcePack;
use crate::ui::text::{self, font_width};
use crate::ui::uistate::{self, Style};
use crate::ui::{color, panel, workshop_kit as kit};

/// The screen's own state — `_pack` (`UIResourcePackInfoMenu.cs:19`) plus the
/// `_scrollbar.ViewPosition` the wheel/drag write, and the `_resourceMenu`
/// back target (`:17`). The back target is the exact parent selection screen
/// (the C# `SetState(this._resourceMenu)` restores the live instance — the
/// selection menu has no `OnActivate` re-list, so its unapplied pack edits
/// survive the info round-trip). Boxed: the target is another `FrontScreen`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PackInfoState {
    /// `_pack` (`:19`) — the pack the info button named
    /// (`UIResourcePackSelectionMenu.Click_Info`, `:263-270`).
    pub pack: Option<ResourcePack>,
    /// `_scrollbar.ViewPosition` (`:131-136`) — the description list's offset.
    pub scroll: f32,
    /// `_resourceMenu` (`:17`) — the selection screen Back returns to.
    pub back: Option<Box<crate::app::flow::FrontScreen>>,
    /// The Back panel's `FadedMouseOut` latch (`:182-185`): false keeps the
    /// ctor 0.7 until the pointer first enters, then the panel settles at
    /// the C#-persistent 0.8.
    pub back_faded: bool,
}

/// Every static rect of the screen (`BuildPage`, `:40-148`), resolved through
/// `uistate::resolve` in construction order. `desc_h` is the wrapped
/// description's content height (the `UIList`'s inner height,
/// `UIList.cs:120-128`); the scrollbar attaches only while it exceeds the
/// list view (`Recalculate`, `:150-168`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    /// The 80%-wide, 500-max/300-min root (`:43-50`).
    pub root: [f32; 4],
    /// The container panel, `Height (-110, 1)` (`:51-55`).
    pub panel: [f32; 4],
    /// The 52 px header block (`:62-68`): name centred, author bottom-left,
    /// version bottom-right (`:69-90`).
    pub header: [f32; 4],
    /// The divider image — `Top 52`, full panel-inner width (`SetPadding(6)`
    /// does not affect `UIImage.DrawSelf`), `Width (0, 1)`, `ScaleToFit`
    /// (`:91-100`).
    pub divider: [f32; 4],
    /// `_container` — `VAlign 1`, `Height (-74, 1)` of the panel inner
    /// (`:101-109`).
    pub container: [f32; 4],
    /// The description `UIList` (`:119-130`): `Width (0, 1)` detached /
    /// `(-25, 1)` attached (`:158/:164`), `PaddingRight 20`.
    pub list: [f32; 4],
    /// The scrollbar attach rect (`:131-135`): `Width 20`, `HAlign 1`,
    /// `Height (0, 1)` of the container.
    pub scrollbar: [f32; 4],
    /// The centred Back panel (`:137-142`): `Width (-10, 0.5)`, `Height 50`,
    /// `VAlign 1`, `HAlign 0.5`, `Top -45`.
    pub back: [f32; 4],
    /// Whether the scrollbar is attached (`Recalculate`'s `CanScroll`,
    /// `:154-165`).
    pub attached: bool,
}

/// The screen's layout for `desc_h` px of wrapped description. The root's
/// `MinWidth 300` (`:46`) rides `resolve`'s `min_w`.
pub(crate) fn layout(screen: Vec2, desc_h: f32) -> Layout {
    layout_with_back_label(screen, desc_h, 0.0)
}

/// [`layout`] with the measured unscaled Death-font width of the Back label:
/// `UITextPanel.SetText` (`UITextPanel.cs:132-134`) pins the Back panel's
/// `MinWidth = 0.7 * label_w + 24` and `MinHeight = 32 * 0.7 + 24 = 46.4`
/// (`UIResourcePackInfoMenu.cs:137-142`), exactly like the selection
/// screen's `fat_button_min` (`resource_packs.rs:357-363,554-582`). The hit
/// tables in `app/flow.rs` pass the live label width so the click rect
/// matches the drawn one; `layout`'s 0 keeps the bare 24 px minimum.
pub(crate) fn layout_with_back_label(screen: Vec2, desc_h: f32, back_label_w: f32) -> Layout {
    // The renderer-free twin keeps the 4 px fallback height: the divider is
    // not a click target, so the hit tables in `app/flow.rs` do not need the
    // sheet height. The draw path (`resolved_layout`) passes the real
    // `asset.Height()` instead.
    layout_with_divider(screen, desc_h, 4.0, back_label_w)
}

/// `layout` with the divider's real height (`asset.Height()`, `:95`) and a
/// 4 px fallback while the sheet is absent — the same expression as the
/// selection screen (`resource_packs.rs`). `back_label_w` feeds the Back
/// `UITextPanel`'s `SetText` minimums (`UITextPanel.cs:132-134`).
fn layout_with_divider(screen: Vec2, desc_h: f32, divider_h: f32, back_label_w: f32) -> Layout {
    // `:43-50` — Width (0, 0.8), MaxWidth 500, MinWidth 300, Top 230,
    // Height (-230, 1), HAlign 0.5.
    let root = uistate::resolve(
        [0.0, 0.0, screen.x, screen.y],
        Style::px(0.0),
        Style::px(230.0),
        Style::new(0.0, 0.8),
        Style::new(-230.0, 1.0),
        0.5,
        0.0,
        300.0,
        0.0,
        500.0,
        [0.0; 4],
    );
    // `:51-55` — Width (0, 1), Height (-110, 1).
    let panel = kit::workshop_panel(root);
    let panel_inner = uistate::inner(panel, [12.0; 4]);
    // `:56-61` — the fill element; `:62-68` — the 52 px header block.
    let header = [panel_inner[0], panel_inner[1], panel_inner[2], 52.0];
    // `:91-100` — the divider at Top 52. `SetPadding(6f)` does NOT inset the
    // draw: `UIImage.DrawSelf` uses `GetDimensions()`, not the padded inner
    // rect (`UIImage.cs:70-85`), so the sheet spans the full panel-inner
    // width at y = inner.Y + 52. Its height is the sheet's own height
    // (`asset.Height()`, `:95`), not a fixed 4 px.
    let divider = [
        panel_inner[0],
        panel_inner[1] + 52.0,
        panel_inner[2],
        divider_h,
    ];
    // `:101-109` — _container: HAlign 0.5, VAlign 1, Width (0, 1),
    // Height (-74, 1).
    let container = uistate::resolve(
        panel_inner,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(0.0, 1.0),
        Style::new(-74.0, 1.0),
        0.5,
        1.0,
        0.0,
        0.0,
        panel_inner[2],
        [0.0; 4],
    );
    // `Recalculate` (`:150-168`): the scrollbar attaches while the content
    // exceeds the view; the list width drops 25 when attached (`:164`). The
    // `UIList` is `HAlign 0.5` (`:119-130`), so it centres inside the
    // container: x = container.x detached, container.x + 12.5 attached
    // (`UIElement.cs:319`).
    let attached = kit::list_scrollbar_attaches(container[3], desc_h);
    let list_w = container[2] - if attached { 25.0 } else { 0.0 };
    let list = [
        container[0] + if attached { 12.5 } else { 0.0 },
        container[1],
        list_w,
        container[3],
    ];
    let scrollbar = kit::workshop_scrollbar(container);
    // `:137-142` — the Back panel of the ROOT (not the panel);
    // `UITextPanel.SetText` (`UITextPanel.cs:132-134`) clamps it to the
    // label's `MinWidth`/`MinHeight`.
    let (back_min_w, back_min_h) = super::resource_packs::fat_button_min(back_label_w);
    let back = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-45.0),
        Style::new(-10.0, 0.5),
        Style::px(50.0),
        0.5,
        1.0,
        back_min_w,
        back_min_h,
        root[2],
        [0.0; 4],
    );
    Layout {
        root,
        panel,
        header,
        divider,
        container,
        list,
        scrollbar,
        back,
        attached,
    }
}

/// One `ChatManager.LayoutSnippets` positioned snippet's width at `scale`
/// (`ChatManager.cs:140-164`): `[i:...]` is the `ItemSnippet.UniqueDraw`
/// `32 * 0.75 * scale` box (`ItemTagHandler.cs:41-49`), `[g:...]` the
/// `26 * scale` glyph box (`GlyphTagHandler.cs:143`), every other snippet its
/// text measured in the `UIText`'s font (`large` = DeathText else MouseText,
/// `UIText.cs:157,178`).
fn snippet_width(
    r: &SpriteRenderer,
    lookups: &assets::Lookups,
    span: &ChatSpan,
    scale: f32,
    large: bool,
) -> f32 {
    match span.kind {
        ChatSnippetKind::Item => 24.0 * scale,
        ChatSnippetKind::Glyph { .. } => 26.0 * scale,
        _ => {
            let font = if large {
                lookups.death_font.as_ref()
            } else {
                lookups.ui_font.as_ref()
            };
            match font {
                Some(f) => font_width(f, &span.text, scale),
                None => r.text_width(&span.text, scale),
            }
        }
    }
}

/// The wrapped description's laid-out rows — `UIText.InternalSetText`
/// (`UIText.cs:176-180`): `ChatManager.ParseMessage(description, White)` →
/// `ConvertNormalSnippets` (the plain `TextSnippet` → `PlainSnippet` swap
/// keeps text and colour) → `ChatManager.LayoutSnippets(MouseText,
/// snippets, Vector2.One, innerW)` (`ChatManager.cs:132-179`), the shared
/// `layout_snippets` walk over `DynamicSpriteFont.CreateWrappedText`. Tags
/// such as `[c/HEX:...]`/`[i:...]` are therefore interpreted and stripped
/// from the metrics instead of drawn literally. `num2 > 0` yields no snippet
/// for an empty paragraph, so trailing empty rows add no height while an
/// interior empty row still advances `pos.Y` (kept as an empty line). Empty
/// text lays out no rows: `GetStringSize` is `(0, 0)` (`ChatManager.cs:191-199`).
fn description_rows(
    lookups: &assets::Lookups,
    description: &str,
    max_w: f32,
) -> Vec<Vec<ChatSpan>> {
    let spans = crate::chat::parse_message(description, [255, 255, 255]);
    let mut rows = crate::chat::layout_snippets(
        lookups.ui_font.as_ref(),
        &spans,
        max_w,
        usize::MAX,
        crate::lang::active_culture(),
    );
    while rows.last().is_some_and(|row| row.is_empty()) {
        rows.pop();
    }
    rows
}

/// [`description_rows`]' tag-free row text — the plain lines the wrap tests
/// compare (each layout row's visible span text joined).
fn description_lines(lookups: &assets::Lookups, description: &str, max_w: f32) -> Vec<String> {
    description_rows(lookups, description, max_w)
        .iter()
        .map(|row| row.iter().map(|span| span.text.as_str()).collect())
        .collect()
}

/// One laid-out row's `GetStringSize` Y contribution (`ChatManager.cs:197`):
/// every non-unique snippet measures `font.MeasureString(...).Y` = one
/// `Mouse_Text` line spacing, while a `UniqueDraw` snippet sizes itself:
/// `32 * 0.75 = 24` for `[i:...]` (`ItemTagHandler.cs:41-49`) and `26` for
/// `[g:...]` (`GlyphTagHandler.cs:143`) — both under the 29 px line spacing.
/// A08-0374: a trailing row of only unique snippets is 3-5 px shorter than a
/// plain line; a row with plain text keeps the line spacing.
fn row_height(lookups: &assets::Lookups, row: &[ChatSpan]) -> f32 {
    let line = text::line_height(lookups);
    row.iter().fold(0.0f32, |acc, span| {
        let h = match span.kind {
            ChatSnippetKind::Item => 24.0,
            ChatSnippetKind::Glyph { .. } => 26.0,
            _ => line,
        };
        acc.max(h)
    })
}

/// `ChatManager.GetStringSize`'s Y over the wrapped layout
/// (`ChatManager.cs:191-199`): each row's `Position.Y` advances by one line
/// spacing (`:145,:171`) and the total is `max(Position.Y + Size.Y)`, so all
/// rows before the last contribute one line height and the last row its own
/// [`row_height`] (trailing empty rows are already dropped by
/// [`description_rows`]).
fn rows_height(lookups: &assets::Lookups, rows: &[Vec<ChatSpan>]) -> f32 {
    let Some((last, head)) = rows.split_last() else {
        return 0.0;
    };
    head.len() as f32 * text::line_height(lookups) + row_height(lookups, last)
}

/// The wrapped description's content height — the `UIList`'s single wrapped
/// `UIText` child (`:110-128`): `WrappedTextBottomPadding = 0` (`:117`), so
/// the height is `ChatManager.GetStringSize`'s Y over the laid-out rows
/// (`ChatManager.cs:191-199`, A08-0374).
pub(crate) fn description_height(
    lookups: &assets::Lookups,
    pack: &ResourcePack,
    list_w: f32,
) -> f32 {
    // The list's `PaddingRight 20` (`:125`) shrinks the wrap width.
    let rows = description_rows(lookups, &pack.description, list_w - 20.0);
    rows_height(lookups, &rows)
}

/// The screen as `Recalculate` leaves it: the description height depends on
/// the list width, which depends on the attach branch — the C# converges in
/// one `Recalculate` pass because the wrap re-runs after the width flip; the
/// port resolves the detached width first, then re-measures if attached.
pub(crate) fn resolved_layout(
    lookups: &assets::Lookups,
    screen: Vec2,
    pack: &ResourcePack,
) -> Layout {
    // `asset.Height()` (`:95`) — the sheet's real height, 4 px fallback while
    // it is absent (the selection screen reads it the same way).
    let divider_h = lookups.ui_divider.map_or(4.0, |s| s.height as f32);
    // `UITextPanel.SetText` (`UITextPanel.cs:132-134`) measures `UI.Back` on
    // the Death font; without the retail sheet the 24 px minimum never binds.
    let back_label_w = text::death_font_width(lookups, &crate::lang::text("UI.Back")).unwrap_or(0.0);
    let detached = layout_with_divider(screen, 0.0, divider_h, back_label_w);
    let desc_h = description_height(lookups, pack, detached.list[2]);
    let l = layout_with_divider(screen, desc_h, divider_h, back_label_w);
    if l.attached {
        // The attached list is 25 narrower — the wrap may grow a line.
        let desc_h2 = description_height(lookups, pack, l.list[2]);
        return layout_with_divider(screen, desc_h2, divider_h, back_label_w);
    }
    l
}

/// `UIScrollbar.DrawSelf`'s handle-hover probe (`UIScrollbar.cs:114-123`):
/// `handleRectangle.Contains(new Point((int)mouse.X, (int)mouse.Y))` over the
/// live `_viewPosition` — the handle rect is truncated in
/// `GetHandleRectangle` (`:93`) and `in_rect` truncates the pointer like
/// `Point.ToPoint`.
fn handle_hovered(l: &Layout, desc_h: f32, scroll: f32, mouse: Vec2) -> bool {
    crate::ui::in_rect(
        mouse,
        panel::scrollbar_handle_at(l.scrollbar, l.container[3], desc_h, scroll),
    )
}

/// `ChatManager.DrawColorCodedStringShadow` (`ChatManager.cs:202-208`) for a
/// laid-out row at `(x, y)`: the four `ShadowDirections * 1.5` passes of
/// `UIText.DrawSelf` (`UIText.cs:156-158`) in the shadow colour
/// (`_shadowColor * A/255` = opaque black). Unique `[i:...]`/`[g:...]` draws
/// are skipped in the shadow pass (`color == Color.Black`,
/// `ItemTagHandler.cs:42`, `GlyphTagHandler.cs:123`) while keeping their box
/// advance.
#[allow(clippy::too_many_arguments)]
fn draw_row_shadow(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    font: text::BorderFont,
    x: f32,
    y: f32,
    scale: f32,
    large: bool,
    spans: &[ChatSpan],
) {
    for [dx, dy] in text::BORDER_STRING_SHADOW {
        let mut pen = x + dx;
        for span in spans {
            match span.kind {
                ChatSnippetKind::Item => pen += 24.0 * scale,
                ChatSnippetKind::Glyph { .. } => pen += 26.0 * scale,
                _ => {
                    text::draw_border_string_faded(
                        r,
                        lookups,
                        font,
                        pen,
                        y + dy,
                        scale,
                        &[],
                        [0.0, 0.0, 0.0, 1.0],
                        &span.text,
                    );
                    pen += snippet_width(r, lookups, span, scale, large);
                }
            }
        }
    }
}

/// `ChatManager.DrawColorCodedString` (`ChatManager.cs:220-239`) for a
/// laid-out row: each snippet in its own `GetVisibleColor()` (the parsed
/// `[c/HEX:]`/`[a:]`/`[n:]` tints), `[i:...]`/`[g:...]` through their unique
/// draws (`ItemTagHandler.cs:35-51`, `GlyphTagHandler.cs:120-145`).
/// `pulse`/`glyph_style` are the live `Main.*`/`GlyphHandler.GlyphStyle`
/// clocks (`[i:]` `ItemSlot.Draw` animation, the `[g:]` index-25 blink on
/// `GlobalTimeWrappedHourly` and the `ControllerGlyphs` row) — A08-0375.
#[allow(clippy::too_many_arguments)]
fn draw_row_colors(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    font: text::BorderFont,
    x: f32,
    y: f32,
    scale: f32,
    large: bool,
    spans: &[ChatSpan],
    pulse: super::UiPulse,
    glyph_style: i32,
) {
    let mut pen = x;
    for span in spans {
        let c = span_visible_color(span, pulse.text);
        match span.kind {
            ChatSnippetKind::Item => {
                super::draw_chat_item_icon(r, lookups, span, pen, y, scale, pulse);
                pen += 24.0 * scale;
            }
            ChatSnippetKind::Glyph { index, style } => {
                super::draw_chat_glyph(
                    r,
                    lookups,
                    index,
                    style,
                    pen,
                    y,
                    scale,
                    glyph_style,
                    pulse.global_time,
                    c,
                );
                pen += 26.0 * scale;
            }
            _ => {
                text::draw_border_string_faded(
                    r,
                    lookups,
                    font,
                    pen,
                    y,
                    scale,
                    &[],
                    c,
                    &span.text,
                );
                pen += snippet_width(r, lookups, span, scale, large);
            }
        }
    }
}

/// `ChatManager.DrawColorCodedString`'s per-snippet colour (`ChatManager.cs:229`)
/// over `TextSnippet.GetVisibleColor` (`TextSnippet.cs:41-48`), A08-0376:
/// after `ConvertNormalSnippets` (`ChatManager.cs:46-56`) the plain / `[c/]` /
/// `[n/]` / unknown snippets are `PlainSnippet`s returning their `Color`
/// unchanged, while `GlyphSnippet` and `AchievementSnippet` keep `WaveColor`
/// (`ChatManager.cs:38-44`) over `Main.mouseTextColor` (`mouse_text * 255`).
fn span_visible_color(span: &ChatSpan, mouse_text: f32) -> [f32; 4] {
    match span.kind {
        ChatSnippetKind::Glyph { .. } | ChatSnippetKind::Achievement => {
            let m = (mouse_text * 255.0).round().clamp(0.0, 255.0) as u8;
            super::chat_wave_color(span.color, m)
        }
        _ => [
            span.color[0] as f32 / 255.0,
            span.color[1] as f32 / 255.0,
            span.color[2] as f32 / 255.0,
            1.0,
        ],
    }
}

/// `UIResourcePackInfoMenu.Draw` (`:188-192` → `base.Draw` → the children's
/// `DrawSelf`s). `mouse` drives the Back panel's `FadedMouseOver`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &mut PackInfoState,
    screen: Vec2,
    mouse: Vec2,
    scroll_drag: bool,
    pulse: super::UiPulse,
    glyph_style: i32,
) {
    let Some(pack) = &state.pack else { return };
    let l = resolved_layout(lookups, screen, pack);
    // The container panel (`:51-55`), bg (33,43,79)*0.8.
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, color::tint(kit::CLUSTER_PANEL_BG));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.panel, color::tint(uistate::TEXT_PANEL_BORDER));

    // The header block (`:69-90`): the name (0.7 large, Gold, centred),
    // the author (0.9, bottom-left, Top -6) and the version (0.9, Silver,
    // bottom-right, Top -6). Each is a `UIText` whose `InternalSetText`
    // (`UIText.cs:176-180`) parses markup with `ChatManager.ParseMessage`
    // and lays out the snippets (`LayoutSnippets`).
    let name_spans = crate::chat::parse_message(&pack.name, [255, 215, 0]); // Color.Gold
    let name_w: f32 = name_spans
        .iter()
        .map(|span| snippet_width(r, lookups, span, 0.7, true))
        .sum();
    let name_x = l.header[0] + (l.header[2] - name_w) * 0.5;
    // `UIText.DrawSelf` large: Y -= 10*scale (`UIText.cs:134`).
    let name_y = l.header[1] - 10.0 * 0.7;
    // The shadow is `ChatManager.DrawColorCodedStringShadow(..., spread: 1.5f)`
    // (`UIText.cs:156-159`) — four ±1.5 px passes from `ShadowDirections`
    // (`ChatManager.cs:202-207`), not a single (+1, +1) corner (K8-15); its
    // colour is `_shadowColor * A/255` (`UIText.cs:156`), i.e. the faded form.
    draw_row_shadow(
        r, lookups, text::BorderFont::Death, name_x, name_y, 0.7, true, &name_spans,
    );
    draw_row_colors(
        r, lookups, text::BorderFont::Death, name_x, name_y, 0.7, true, &name_spans,
        pulse, glyph_style,
    );
    let author = kit::author_line(pack);
    // The baseline rides the element's outer height, not a measured line: a
    // non-wrapped `UIText` pins `_textSize.Y` to `(large ? 32 : 16) * scale`
    // (`UIText.cs:185-189`) and that value becomes `MinHeight`, so VAlign 1
    // puts the top at `header.bottom - 16*0.9`; `Top -6` and the small
    // `Y -= 2*scale` complete the pen (`:76-90`, `UIText.cs:134-138`).
    let line_y = l.header[1] + l.header[3] - 16.0 * 0.9 - 6.0 - 2.0 * 0.9;
    let author_spans = crate::chat::parse_message(&author, [255, 255, 255]);
    draw_row_shadow(
        r, lookups, text::BorderFont::Ui, l.header[0], line_y, 0.9, false, &author_spans,
    );
    draw_row_colors(
        r, lookups, text::BorderFont::Ui, l.header[0], line_y, 0.9, false, &author_spans,
        pulse, glyph_style,
    );
    let version = kit::version_line(pack);
    let version_spans = crate::chat::parse_message(&version, [192, 192, 192]); // Color.Silver
    let version_w: f32 = version_spans
        .iter()
        .map(|span| snippet_width(r, lookups, span, 0.9, false))
        .sum();
    let version_x = l.header[0] + l.header[2] - version_w;
    draw_row_shadow(
        r, lookups, text::BorderFont::Ui, version_x, line_y, 0.9, false, &version_spans,
    );
    draw_row_colors(
        r, lookups, text::BorderFont::Ui, version_x, line_y, 0.9, false, &version_spans,
        pulse, glyph_style,
    );

    // The divider (`:91-100`): the sheet stretched over the padding-6 box.
    // `UIImage.DrawSelf`'s `ScaleToFit` path draws through
    // `dimensions.ToRectangle()` (`UIImage.cs:86-89`, `CalculatedStyle.cs:
    // 15-18`), truncating X/Y/W/H to ints — the same `trunc_rect` the
    // selection screen's card divider uses (`resource_packs.rs:1366`).
    if let Some(sheet) = lookups.ui_divider {
        crate::ui::push_whole(r, lookups, &sheet, l.divider.map(f32::trunc), [1.0; 4]);
    }

    // The description list (`:110-130`): the wrapped UIText at the list's
    // inner top, lifted by the scroll (`UIList.cs:181`), clipped to the
    // container (`UIList.cs:59`'s OverflowHidden — the port's row filter).
    let rows = description_rows(lookups, &pack.description, l.list[2] - 20.0);
    let line_h = text::line_height(lookups);
    // `UIScrollbar.SetView` re-clamps `ViewPosition` every frame
    // (`UIScrollbar.cs:72-78`, driven by `UIList.Recalculate`
    // `UIList.cs:103-107` / `UpdateScrollbar` `:132-139`), so the drawn
    // offset never exceeds `content - view` even when a resize shrinks the
    // list. The port only clamped on the input paths before.
    // `ChatManager.GetStringSize`'s Y over the same laid-out rows
    // (`ChatManager.cs:191-199`, `UIText.cs:179-183`): the row positions
    // advance by one line spacing, the last row keeps its own unique-draw
    // height (`rows_height`, A08-0374), `WrappedTextBottomPadding = 0`
    // (`:117`).
    let desc_h = rows_height(lookups, &rows);
    state.scroll =
        crate::ui::char_select::clamp_scroll(state.scroll, l.container[3], desc_h);
    let ty = l.list[1] - state.scroll - 2.0; // UIText small: Y -= 2*scale
    // The `UIList`'s `OverflowHidden` scissor (`UIList.cs:54-60`,
    // `UIElement.cs:222-237`) reads the list's inner rect — the `PaddingRight
    // 20` (`:125`) narrows it. K9-3.
    r.push_clip(uistate::inner(l.list, [0.0, 0.0, 20.0, 0.0]));
    // `UIText.DrawSelf` shifts the whole layout by
    // `(innerDimensions.Width - textSize.X) * TextOriginX` (`UIText.cs:154`),
    // and `textSize.X` is the WIDEST line (`ChatManager.GetStringSize`,
    // `ChatManager.cs:191-199`: `max(pos.X + size.X)`, so a wrapped row's
    // trailing space is part of its measure). The wrapped rows all sit at
    // `Position.X = 0` (`ChatManager.cs:170-172`) and draw at
    // `position + snippet.Position` (`:225-232`), so the block shares one left
    // edge instead of centring each row. K9-9.
    let block_w = rows.iter().fold(0.0f32, |acc, row| {
        acc.max(
            row.iter()
                .map(|span| snippet_width(r, lookups, span, 1.0, false))
                .sum::<f32>(),
        )
    });
    let tx = l.list[0] + (l.list[2] - 20.0 - block_w) * 0.5;
    // The viewport filter: a line fully outside the container is skipped
    // (the scissor's draw-side equivalent). `UIText.DrawSelf` draws the
    // shadow ring of the whole `_textLayout` first, then the colour pass
    // (`UIText.cs:158-159`, `ChatManager.cs:202-239`).
    let in_view = |y: f32| y + line_h > l.container[1] && y < l.container[1] + l.container[3];
    let mut y = ty;
    for row in &rows {
        if in_view(y) {
            draw_row_shadow(r, lookups, text::BorderFont::Ui, tx, y, 1.0, false, row);
        }
        y += line_h;
    }
    let mut y = ty;
    for row in &rows {
        if in_view(y) {
            draw_row_colors(
                r, lookups, text::BorderFont::Ui, tx, y, 1.0, false, row, pulse, glyph_style,
            );
        }
        y += line_h;
    }
    r.pop_clip();

    // The scrollbar (`:131-136`, attached only while CanScroll). `new
    // UIScrollbar()` takes the default **Blue** theme — `Images/UI/Scrollbar`
    // (`UIScrollbar.cs:56-66`), not the Cyan `Scrollbar2` default of
    // `panel::draw_scrollbar` (`panel.rs:362-369`).
    if l.attached {
        // `UIScrollbar.DrawSelf` (`UIScrollbar.cs:113-123`): the hover test is
        // `handleRectangle.Contains(new Point((int)mouse.X, (int)mouse.Y))`
        // and the handle tint is `Color.White * ((_isDragging ||
        // _isHoveringOverHandle) ? 1f : 0.85f)`. Hovering is derived here from
        // the live handle rect; the drag latch (`App.front_scroll_drag`) is
        // passed in as `scroll_drag` (c2562/c1141).
        let hovering = handle_hovered(&l, desc_h, state.scroll, mouse);
        panel::draw_scrollbar_themed(
            r,
            lookups,
            l.scrollbar,
            l.container[3],
            desc_h,
            state.scroll,
            false,
            lookups.ui_scrollbar_blue,
            panel::scrollbar_handle_tint(scroll_drag, hovering)[0],
        );
    }

    // The Back panel (`:137-147`): 0.7 large, FadedMouseOver/Out. The C#
    // panel starts at the ctor 0.7 and settles at 0.8 after the first
    // mouse-out (`:188-192`), so it keeps its own latch.
    let back_text = crate::lang::text("UI.Back");
    let back_w = match &lookups.death_font {
        Some(f) => font_width(f, &back_text, 1.0),
        None => r.text_width(&back_text, 1.0),
    };
    uistate::draw_faded_text_panel(
        r,
        lookups,
        l.back,
        &uistate::TextPanelStyle {
            text_scale: 0.7,
            large: true,
            padding: 12.0,
            bg: uistate::TEXT_PANEL_BG,
            border: uistate::TEXT_PANEL_BORDER,
        },
        &back_text,
        back_w,
        &mut state.back_faded,
        mouse,
    );
}

/// The screen's click table — `GoBackClick` (`:170-173`):
/// `Main.MenuUI.SetState(this._resourceMenu)`. The port returns the Back
/// click; the flow table reopens the selection menu. No sound here — the
/// C# `GoBackClick` plays none (the `FadedMouseOver` hover cue is the 12).
pub(crate) fn click_at(l: &Layout, mouse: Vec2) -> bool {
    crate::ui::in_rect(mouse, l.back)
}

/// `UIList.ScrollWheel` over the description list (`UIList.cs:107-114`):
/// the whole list rect scrolls (the inner list's `ContainsPoint` is true,
/// `UIList.cs:16-19`). The attached `UIScrollbar` is a sibling with no
/// `ScrollWheel` override (`UIScrollbar.cs:9-150`), so a notch over the bar
/// bubbles to the panel and never scrolls the list (B1).
pub(crate) fn wheel_target(l: &Layout, mouse: Vec2) -> bool {
    // `UserInterface.GetElementAt` (`UserInterface.cs:206`, `:223-226`) walks
    // the children last-to-first (`UIElement.cs:330-344`); the attached
    // `UIScrollbar` is appended after the list (`:162`), so its 20-px column
    // (`HAlign 1`, `:131-135`) wins the notch and the list never scrolls
    // there. The list rect ([x+12.5, x+w-12.5]) overlaps the bar by 7.5 px,
    // so that strip must be excluded here too. `UIElement.ContainsPoint`
    // (`UIElement.cs:360-363`) compares `_dimensions.ToRectangle()`
    // (`CalculatedStyle.cs:15-18` truncates to ints) against `point.ToPoint()`
    // — test the bar's truncated rect, not the raw float x (a fractional
    // layout's bar at 900.5 covers pixel 900). c2563.
    crate::ui::in_rect(mouse, l.list)
        && !(l.attached && crate::ui::in_rect(mouse, l.scrollbar))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> ResourcePack {
        ResourcePack {
            file_name: "test".into(),
            full_path: "test".into(),
            name: "Test Pack".into(),
            description: "A short description".into(),
            author: "Author".into(),
            version: crate::resource_pack::PackVersion { major: 1, minor: 2 },
            is_enabled: false,
            sorting_order: 0,
            is_compressed: false,
        }
    }

    /// `BuildPage` (`:43-50`): the root is 80% wide, 500 max / 300 min,
    /// Top 230, Height (-230, 1), centred.
    #[test]
    fn the_root_follows_the_buildpage_dimensions() {
        let l = layout(Vec2::new(1600.0, 900.0), 0.0);
        // 0.8 * 1600 = 1280 -> clamped to 500; x = (1600-500)/2 = 550.
        assert_eq!(l.root, [550.0, 230.0, 500.0, 670.0]);
        // The panel: Height (-110, 1) = 560.
        assert_eq!(l.panel, [550.0, 230.0, 500.0, 560.0]);
        // The divider spans the full panel-inner width (SetPadding(6) does
        // not inset `UIImage.DrawSelf`) at inner.Y + 52 (K9-7).
        assert_eq!(l.divider, [562.0, 294.0, 476.0, 4.0]);
        // A narrow screen clamps to the 300 min (`:46`).
        let l = layout(Vec2::new(300.0, 900.0), 0.0);
        assert_eq!(l.root[2], 300.0);
        assert_eq!(l.root[0], 0.0);
    }

    /// `Recalculate` (`:150-168`): a short description detaches the bar and
    /// the list keeps the full width; a tall one attaches and drops 25.
    /// The `HAlign 0.5` list also shifts right by half the shrink (K9-8).
    #[test]
    fn the_scrollbar_attach_branch_flips_the_list_width() {
        let short = layout(Vec2::new(1600.0, 900.0), 10.0);
        assert!(!short.attached);
        assert_eq!(short.list[2], short.container[2]);
        assert_eq!(short.list[0], short.container[0]);
        let tall = layout(Vec2::new(1600.0, 900.0), 10_000.0);
        assert!(tall.attached);
        assert_eq!(tall.list[2], tall.container[2] - 25.0);
        assert_eq!(tall.list[0], tall.container[0] + 12.5);
    }

    /// `GoBackClick` (`:170-173`): only the Back panel is clickable.
    #[test]
    fn only_the_back_panel_answers_clicks() {
        let l = layout(Vec2::new(1600.0, 900.0), 0.0);
        let back_centre = Vec2::new(l.back[0] + l.back[2] * 0.5, l.back[1] + l.back[3] * 0.5);
        assert!(click_at(&l, back_centre));
        assert!(!click_at(&l, Vec2::new(l.panel[0] + 10.0, l.panel[1] + 10.0)));
    }

    /// The author/version lines ride `UI.Author`/`UI.Version`
    /// (`:76`, `:83`) with the pack's fields.
    #[test]
    fn the_header_lines_format_the_pack_fields() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let p = pack();
        assert_eq!(kit::author_line(&p), "by Author");
        assert_eq!(kit::version_line(&p), "Version 1.2");
    }

    /// A synthetic metrics-only Mouse_Text font: every ASCII glyph 8 px wide
    /// (`kerning (0, 8, 0)`), spacing 0 — the same table `text_wrap`'s tests
    /// use.
    fn flat_font() -> assets::UiFont {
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
        f
    }

    /// c2561 — `ChatManager.LayoutSnippets` (`ChatManager.cs:153-174`) over
    /// `DynamicSpriteFont.CreateWrappedText`: '\n' is a hard break, an
    /// over-wide word is hyphenated, trailing empty paragraphs yield no row
    /// (`num2 > 0`), and a committed row keeps its trailing space so
    /// `ChatManager.GetStringSize` (`ChatManager.cs:191-199`,
    /// `max(pos.X + size.X)`) measures it into `_textSize.X`.
    #[test]
    fn the_description_wraps_like_layout_snippets() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(flat_font());
        // Explicit '\n' is a hard break (`ChatManager.cs:157-173`).
        assert_eq!(
            description_lines(&lookups, "one\ntwo", 1000.0),
            vec!["one", "two"]
        );
        // Over-wide word: hyphen break (`WrappedTextBuilder.cs:117-149`).
        assert_eq!(
            description_lines(&lookups, "aaaaaaaaaa", 40.0),
            vec!["aaaa-", "aaaa-", "aa"]
        );
        // Trailing empty paragraphs add no row; empty text lays out none.
        assert_eq!(description_lines(&lookups, "one\n", 1000.0), vec!["one"]);
        assert!(description_lines(&lookups, "", 1000.0).is_empty());
        // Interior empty paragraph keeps its row (`pos.Y` still advances,
        // `ChatManager.cs:170-172`).
        assert_eq!(
            description_lines(&lookups, "one\n\ntwo", 1000.0),
            vec!["one", "", "two"]
        );
        // A committed row keeps the fitted space token (`"aaaa "` = 40 px,
        // `WrappedTextBuilder.cs:96-100`); the draw's `block_w` measures it
        // (`ChatManager.cs:196` `pos.X + size.X`).
        let lines = description_lines(&lookups, "aaaa bbbb", 40.0);
        assert_eq!(lines, vec!["aaaa ", "bbbb"]);
        let font = lookups.ui_font.as_ref().unwrap();
        let block_w = lines
            .iter()
            .fold(0.0f32, |acc, line| acc.max(text::font_width(font, line, 1.0)));
        assert_eq!(block_w, 40.0);
    }

    /// c23017 — `UIText.InternalSetText` (`UIText.cs:176-180`) runs
    /// `ChatManager.ParseMessage` before layout: a `[c/HEX:...]` tag is
    /// coloured and stripped from the metrics instead of measured/drawn
    /// literally.
    #[test]
    fn the_pack_text_fields_parse_snippet_markup() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(flat_font());
        let rows = description_rows(&lookups, "[c/FF0000:hi]", 1000.0);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].len(), 1);
        assert_eq!(rows[0][0].text, "hi");
        assert_eq!(rows[0][0].color, [255, 0, 0]);
        assert_eq!(
            description_lines(&lookups, "[c/FF0000:hi]", 1000.0),
            vec!["hi"]
        );
    }

    /// c2562 — `UIScrollbar.DrawSelf` (`UIScrollbar.cs:113-123`): the handle
    /// hover probe runs on the live handle rect and brightens the handle to
    /// 1.0; off the handle the resting 0.85 tint stays (216/255).
    #[test]
    fn the_scrollbar_handle_hover_brightens_inside_the_handle_rect() {
        let l = layout(Vec2::new(1600.0, 900.0), 10_000.0);
        assert!(l.attached);
        let handle = panel::scrollbar_handle_at(l.scrollbar, l.container[3], 10_000.0, 0.0);
        let inside = Vec2::new(handle[0] + 10.0, handle[1] + handle[3] * 0.5);
        assert!(handle_hovered(&l, 10_000.0, 0.0, inside));
        assert_eq!(panel::scrollbar_handle_tint(false, true)[0], 1.0);
        let outside = Vec2::new(handle[0] - 1.0, handle[1] + handle[3] * 0.5);
        assert!(!handle_hovered(&l, 10_000.0, 0.0, outside));
        assert_eq!(panel::scrollbar_handle_tint(false, false)[0], 216.0 / 255.0);
    }

    /// c2563 — `UIElement.ContainsPoint` (`UIElement.cs:360-363`) truncates
    /// `_dimensions.ToRectangle()` (`CalculatedStyle.cs:15-18`): on a 1365-px
    /// screen the attached bar's x is 900.5 (`root.x = 432.5`), so C# bounds it
    /// at pixel 900 and the notch at x = 900 is the bar's, not the list's.
    #[test]
    fn wheel_target_uses_the_truncated_scrollbar_rect_on_fractional_layouts() {
        let l = layout(Vec2::new(1365.0, 768.0), 10_000.0);
        assert!(l.attached);
        assert_eq!(l.root[0], 432.5);
        assert_eq!(l.scrollbar[0], 900.5);
        let y = l.list[1] + 10.0;
        // Old float test `mouse.x >= scrollbar[0]` let x = 900 through.
        assert!(!wheel_target(&l, Vec2::new(900.0, y)));
        assert!(wheel_target(&l, Vec2::new(899.0, y)));
        // The bar's truncated rect covers 900..920, which overlaps the list
        // (457..908): the strip 900..908 is the bar's too.
        assert!(!wheel_target(&l, Vec2::new(907.0, y)));
        assert!(!wheel_target(&l, Vec2::new(908.0, y)));
    }

    /// c22996 — the `UIList`'s wrapped `UIText` height (`UIResourcePackInfoMenu
    /// .cs:110-128`, `WrappedTextBottomPadding = 0`): 0 rows measure 0, 1 row
    /// one line height, N rows N × line height (the flat test font is 16 px).
    #[test]
    fn description_height_counts_the_wrapped_lines() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(flat_font());
        let mut p = pack();
        p.description = String::new();
        assert_eq!(description_height(&lookups, &p, 1000.0), 0.0, "empty text lays out no rows");
        p.description = "one".into();
        assert_eq!(description_height(&lookups, &p, 1000.0), 16.0, "one wrapped row");
        p.description = "one\ntwo\nthree".into();
        assert_eq!(description_height(&lookups, &p, 1000.0), 48.0, "N rows = N line heights");
    }

    /// c22996 — `Recalculate` (`UIResourcePackInfoMenu.cs:150-168`):
    /// `resolved_layout` wraps at the detached list width first, attaches the
    /// bar when the content exceeds the view, and re-measures the description
    /// at the 25-px-narrower attached width (the wrap grows a row).
    #[test]
    fn resolved_layout_remeasures_the_description_at_the_attached_width() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(flat_font());
        let screen = Vec2::new(1600.0, 900.0);
        let detached = layout(screen, 0.0);
        let view_h = detached.container[3];
        // 28 short rows + one 55-char word (440 px): one row detached
        // (456 px wrap), two rows attached (431 px wrap) — 29 rows = 464 px
        // overflows the 462-px view, so the bar attaches.
        let mut p = pack();
        let mut desc = "x\n".repeat(28);
        desc.push_str(&"a".repeat(55));
        p.description = desc;
        let h_detached = description_height(&lookups, &p, detached.list[2]);
        assert_eq!(h_detached, 29.0 * 16.0, "29 rows at the detached width");
        assert!(h_detached > view_h, "the description overflows the view");
        let l = resolved_layout(&lookups, screen, &p);
        assert!(l.attached, "the overflow attaches the scrollbar");
        assert_eq!(l.list[2], detached.container[2] - 25.0);
        let h_attached = description_height(&lookups, &p, l.list[2]);
        assert_eq!(h_attached, 30.0 * 16.0, "the 55-char word wraps at 431 px");
        assert!(h_attached > h_detached, "the attach width adds a row");
        // A short description stays detached at the full list width.
        p.description = "A short description".into();
        let l = resolved_layout(&lookups, screen, &p);
        assert!(!l.attached);
        assert_eq!(l.list[2], detached.container[2]);
    }

    /// c22996 — the Back panel's `FadedMouseOut` latch
    /// (`UIResourcePackInfoMenu.cs:182-185`): starts at the ctor 0.7 (false),
    /// latches on the first hover over the resolved `l.back` rect and persists
    /// at the 0.8 `TEXT_PANEL_BG_AFTER_HOVER_OUT` colour after leaving.
    #[test]
    fn the_back_panel_fade_latch_follows_hover_over_its_rect() {
        let l = layout(Vec2::new(1600.0, 900.0), 0.0);
        let centre = Vec2::new(l.back[0] + l.back[2] * 0.5, l.back[1] + l.back[3] * 0.5);
        let outside = Vec2::new(l.back[0] - 5.0, l.back[1]);
        assert!(crate::ui::in_rect(centre, l.back));
        assert!(!crate::ui::in_rect(outside, l.back));
        let mut state = PackInfoState::default();
        assert!(!state.back_faded, "the ctor 0.7 until the first hover");
        assert_eq!(
            uistate::faded_panel_bg(uistate::TEXT_PANEL_BG, state.back_faded),
            uistate::TEXT_PANEL_BG
        );
        state.back_faded =
            uistate::faded_after(state.back_faded, crate::ui::in_rect(centre, l.back));
        assert!(state.back_faded, "FadedMouseOver latches");
        assert_eq!(
            uistate::faded_panel_bg(uistate::TEXT_PANEL_BG, state.back_faded),
            uistate::FADED_MOUSE_OUT_BG
        );
        state.back_faded =
            uistate::faded_after(state.back_faded, crate::ui::in_rect(outside, l.back));
        assert!(state.back_faded, "the latch persists after FadedMouseOut");
    }

    /// A08-0373 — `UITextPanel.SetText` (`UITextPanel.cs:132-134`) pins the
    /// Back panel's `MinWidth = 0.7 * DeathWidth(UI.Back) + 24` and
    /// `MinHeight = 32 * 0.7 + 24 = 46.4` (`UIResourcePackInfoMenu.cs:137-142`).
    /// The `(-10, 0.5)` box clamps up to the label minimum on a narrow root,
    /// while the 50 px height stays above the 46.4 minimum.
    #[test]
    fn a08_0373_back_panel_clamps_to_settext_minimums() {
        let wide = layout_with_back_label(Vec2::new(1600.0, 900.0), 0.0, 100.0);
        assert_eq!(wide.back[2], 240.0, "94 px minimum does not bind the box");
        assert_eq!(wide.back[3], 50.0, "MinHeight 46.4 is under Height 50");
        let clamped = layout_with_back_label(Vec2::new(1600.0, 900.0), 0.0, 600.0);
        assert_eq!(clamped.back[2], 444.0, "0.7 * 600 + 24 = 444 binds 240");
        assert_eq!(clamped.back[0], 578.0, "HAlign 0.5 re-centres the clamped width");
        assert_eq!(clamped.back[3], 50.0);
        let narrow = layout_with_back_label(Vec2::new(300.0, 900.0), 0.0, 400.0);
        assert_eq!(narrow.back[2], 304.0, "0.7 * 400 + 24 = 304 binds 140");
        assert_eq!(narrow.back[0], -2.0, "centred in the 300 px root");
    }

    /// A08-0374 — `ChatManager.GetStringSize`'s Y (`ChatManager.cs:191-199`)
    /// adds the `UniqueDraw` box height for a trailing item/glyph-only row:
    /// 24 for `[i:...]` (`ItemTagHandler.cs:49`), 26 for `[g:...]`
    /// (`GlyphTagHandler.cs:143`), not the Mouse_Text line spacing.
    #[test]
    fn a08_0374_description_height_uses_unique_draw_last_row_height() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(flat_font());
        let mut p = pack();
        p.description = "[i:1]".into();
        assert_eq!(description_height(&lookups, &p, 1000.0), 24.0, "item-only row = 24");
        p.description = "[g:1]".into();
        assert_eq!(description_height(&lookups, &p, 1000.0), 26.0, "glyph-only row = 26");
        p.description = "one\n[i:1]".into();
        assert_eq!(description_height(&lookups, &p, 1000.0), 16.0 + 24.0, "line + 24");
        p.description = "one\n[i:1][g:1]".into();
        assert_eq!(description_height(&lookups, &p, 1000.0), 16.0 + 26.0, "max(24, 26)");
        p.description = "one\ntwo".into();
        assert_eq!(description_height(&lookups, &p, 1000.0), 32.0, "plain rows unchanged");
    }

    /// A08-0376 — `DrawColorCodedString` (`ChatManager.cs:229`) uses
    /// `TextSnippet.GetVisibleColor` (`TextSnippet.cs:41-48`): after
    /// `ConvertNormalSnippets` plain / `[c/...]` snippets keep their stored
    /// colour, while `[g:]`/`[a:]` snippets apply `ChatManager.WaveColor`
    /// (`:38-44`) over `Main.mouseTextColor`.
    #[test]
    fn a08_0376_glyph_and_achievement_snippets_wave_with_mouse_text_color() {
        let glyph = ChatSpan {
            text: "[g:1]".into(),
            color: [255, 255, 255],
            kind: ChatSnippetKind::Glyph { index: 1, style: None },
            delete_whole: true,
            text_original: "[g:1]".into(),
            item: None,
        };
        let achievement = ChatSpan {
            text: "Timber".into(),
            color: crate::chat::COLOR_ACHIEVEMENT,
            kind: ChatSnippetKind::Achievement,
            delete_whole: false,
            text_original: "[a:TIMBER]".into(),
            item: None,
        };
        let plain = ChatSpan {
            text: "hi".into(),
            color: [255, 0, 0],
            kind: ChatSnippetKind::Text,
            delete_whole: false,
            text_original: "[c/FF0000:hi]".into(),
            item: None,
        };
        let m = 190.0 / 255.0;
        assert_eq!(
            span_visible_color(&plain, m),
            [1.0, 0.0, 0.0, 1.0],
            "PlainSnippet returns its stored colour without the wave"
        );
        assert_eq!(
            span_visible_color(&glyph, m),
            crate::ui::chat_wave_color([255, 255, 255], 190)
        );
        assert_eq!(
            span_visible_color(&achievement, m),
            crate::ui::chat_wave_color(crate::chat::COLOR_ACHIEVEMENT, 190)
        );
        assert_eq!(
            span_visible_color(&glyph, 1.0),
            [1.0, 1.0, 1.0, 1.0],
            "mouseTextColor 255 keeps the stored colour"
        );
    }
}
