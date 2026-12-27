//! The bestiary screen's chrome draws (W4-e23): the top strip's
//! page/range/sort/filter/search controls (`UIBestiaryTest.cs:220-300`),
//! the sorting/filtering option grids (`UIBestiarySortingOptionsGrid.cs`,
//! `UIBestiaryFilteringOptionsGrid.cs`) and the wrapped search bar
//! (`UIWrappedSearchBar.cs`). The state + geometry live in
//! [`super::bestiary_screen`]; the grid/info-page draws in
//! [`super::bestiary`].

use glam::Vec2;
use tr_render::SpriteRenderer;

use tr_core::bestiary::WorldBestiary;

use crate::assets::Lookups;
use crate::bestiary_filter as bf;
use crate::ui::{color, elements::GroupOptionButtonState, in_rect, panel, push_whole, text, uistate};

use super::bestiary as layout;
use super::bestiary_screen::{self as screen, BestiaryUi, OptionsGrid};

/// `UITextBox._frameCount % 40 <= 20` (`UITextBox.cs:99-100`). The counter
/// itself is the per-bar `SearchBar::caret_frames` field (`UITextBox._frameCount`,
/// `UITextBox.cs:13`) — one per search bar instance as in C#, not a shared
/// static.
fn caret_visible(frame: u32) -> bool {
    frame % 40 <= 20
}

/// The `UITextBox` text origin inside the 24 px `UISearchBar` box
/// (`UISearchBar.cs:52-62`; A08-0110): the box's `Height = 100%` (24 px) is
/// clamped up to the panel's `MinHeight = 16 * 0.8 + 12 + 12 = 36.8`
/// (`UITextPanel.cs:132-134`, `UIElement.cs:319-326`), so `VAlign = 0.5`
/// shifts it by `(24 - 36.8) * 0.5 = -6.4`. The inner origin is `+12` padding
/// minus `2f * TextScale = 1.6` (`UITextPanel.cs:96-106`):
/// `box.y - 6.4 + 12 - 1.6 = box.y + 4.0 = box.y + box.h * 0.5 - 8.0`.
fn search_text_origin(box_rect: [f32; 4]) -> [f32; 2] {
    [
        box_rect[0] + 12.0,
        box_rect[1] + box_rect[3] * 0.5 - 8.0,
    ]
}

/// `UITextBox.DrawSelf`'s caret seat (`UITextBox.cs:92,107-108`): the
/// `UITextPanel.TextDrawPosition` ([`search_text_origin`])
/// plus the measured drawn prefix (`Font.MeasureString(text) * TextScale`)
/// plus `6f - (IsLarge ? 8f : 4f) * TextScale` with `IsLarge = false`,
/// `TextScale = 0.8`.
fn search_caret_pos(box_rect: [f32; 4], text_w: f32) -> [f32; 2] {
    let origin = search_text_origin(box_rect);
    [origin[0] + text_w + 6.0 - 4.0 * 0.8, origin[1]]
}

/// One `UIImageButton` (`UIImageButton.cs:48-56`): the base texture at
/// `Color * (hovered ? active : inactive)`, the hover frame OVER it while
/// hovered. The bestiary's buttons all `SetVisibility(1, 1)`
/// (`UIBestiaryTest.cs:224`/`:233`/`:266`/`:286`).
fn image_button(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    rect: [f32; 4],
    base: Option<tr_render::SheetRect>,
    border: Option<tr_render::SheetRect>,
    hovered: bool,
) {
    if let Some(base) = base {
        push_whole(r, lookups, &base, rect, [1.0; 4]);
    }
    if hovered {
        if let Some(border) = border {
            push_whole(r, lookups, &border, rect, [1.0; 4]);
        }
    }
}

/// `UIText.DrawSelf`'s shadowed label (`UIText.cs:156-159`) and the
/// `UITextBox`/`UITextPanel` small arm (`UITextPanel.cs:160-169` →
/// `Utils.DrawBorderString`, `Utils.cs:2679`): the four `ShadowDirections`
/// passes at `spread = 1.5f` (`ChatManager.cs:335-345`) in
/// `_shadowColor * (color.A / 255)` (default `_shadowColor = Color.Black`,
/// `UIText.cs:25`) through `FontAssets.MouseText`, then the colour pass.
/// Same shape as the info page's `shadowed_ui_text` (`bestiary.rs`).
fn ui_text(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text_in: &str,
) {
    text::draw_border_string_faded(
        r,
        lookups,
        text::BorderFont::Ui,
        x,
        y,
        scale,
        &text::BORDER_STRING_SHADOW,
        color,
        text_in,
    );
}

/// The top strip: Back/Forward page buttons, the range panel, the
/// sort/filter toggles with their live labels, the wrapped search bar.
pub fn draw_top_strip(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    scr: Vec2,
    ui: &BestiaryUi,
    mouse: Vec2,
) {
    // `AddBackAndForwardButtons` (`UIBestiaryTest.cs:220-255`).
    let (back, forward) = screen::page_buttons_rects(scr);
    image_button(r, lookups, back, lookups.ui_bestiary_page_back, lookups.ui_bestiary_page_border, in_rect(mouse, back));
    image_button(r, lookups, forward, lookups.ui_bestiary_page_forward, lookups.ui_bestiary_page_border, in_rect(mouse, forward));
    // The range panel: a `UIPanel` with BackgroundColor = BorderColor =
    // `(35, 40, 83)` and `SetPadding(0)` (`UIBestiaryTest.cs:240-250`);
    // `UIPanel.DrawSelf` (`UIPanel.cs:68-77`) 9-slices the panel background
    // then the border (corner 12, bar 4). The old flat white quad skipped
    // both textures and the corners (c2420). The range text centres at
    // scale 0.8 (`:251-257`).
    let range_panel = screen::range_panel_rect(scr);
    let dark = color::tint([35, 40, 83, 255]);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, range_panel, dark);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, range_panel, dark);
    let range = ui.range_text(scr);
    let rw = text::hud_text_width(r, lookups, &range, 0.8);
    // The `UIText` box height, not the font's line spacing: `InternalSetText`
    // pins `_textSize.Y = 16f * _textScale` for the small font (`UIText.cs:187`)
    // and `DrawSelf` centres by it (`:155`).
    let rh = 16.0 * 0.8;
    ui_text(
        r,
        lookups,
        range_panel[0] + (range_panel[2] - rw) * 0.5,
        range_panel[1] + (range_panel[3] - rh) * 0.5 - 2.0 * 0.8, // `UIText.DrawSelf` (`:138`, K6-16)
        0.8,
        [1.0; 4],
        &range,
    );

    // `AddSortAndFilterButtons` (`:257-300`): the two 114x28 toggles with
    // the wide hover border and the live label texts (`_sortingText` =
    // `sorter.GetDisplayName()`, `_filteringText` = `filterer.GetDisplayName()`,
    // `UpdateBestiaryContents:435-436`).
    let (sort_btn, filter_btn) = screen::sort_filter_buttons_rects(scr);
    image_button(r, lookups, sort_btn, lookups.ui_bestiary_sort_button, lookups.ui_bestiary_wide_border, in_rect(mouse, sort_btn));
    image_button(r, lookups, filter_btn, lookups.ui_bestiary_filter_button, lookups.ui_bestiary_wide_border, in_rect(mouse, filter_btn));
    // Same `UIText` 16 px box (`UIText.cs:187`), scale 0.8.
    let lh = 16.0 * 0.8;
    let sort_label = ui.sorter.display_name();
    let p = screen::button_label_pos(sort_btn, lh);
    ui_text(r, lookups, p[0], p[1], 0.8, [1.0; 4], &sort_label);
    let filter_label = ui.filterer.display_name();
    let p = screen::button_label_pos(filter_btn, lh);
    ui_text(r, lookups, p[0], p[1], 0.8, [1.0; 4], &filter_label);

    draw_search_bar(r, lookups, scr, ui, mouse);
}

/// The wrapped search bar (`UIWrappedSearchBar.cs:95-150`), the Blue theme:
/// the `Button_Search` magnifier (full White either way, `:108`), the
/// `(35, 40, 83)` box panel (the focus border swaps to OurFavoriteColor,
/// `:199-211`), the placeholder/contents text and the 24x24 cancel button
/// (0.4 dim at rest, `UIImageButton.cs:15`).
fn draw_search_bar(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    scr: Vec2,
    ui: &BestiaryUi,
    mouse: Vec2,
) {
    let bar = screen::search_bar_rect(scr);
    let (button, box_rect, cancel) = screen::search_pieces(bar);
    image_button(r, lookups, button, lookups.ui_search_icon_blue, lookups.ui_search_border, in_rect(mouse, button));
    // The box: bg + border panels, the border takes the live focus colour.
    let bg = color::tint([35, 40, 83, 255]);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, box_rect, bg);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, box_rect, color::tint(ui.search.border_color));
    // The inner bar's text (`UISearchBar.DrawSelf` → the UITextBox):
    // Gray placeholder / White contents (`SearchBar::text_color`); the
    // origin carries the MinHeight/VAlign lift (`search_text_origin`,
    // A08-0110 / `UITextPanel.cs:96-106,132-134`, `UIElement.cs:319-326`).
    let tc = color::tint(ui.search.bar.text_color());
    // `SetContents` always ends with `TrimDisplayIfOverElementDimensions(0)`
    // (`UISearchBar.cs:83`, body `:91-114`), which writes the surviving prefix
    // back into `actualContents`/`display_text` (`:111`; the bestiary input
    // path routes through `WrappedSearchBar::set_contents_trimmed`), so the
    // stored display text is already the trimmed string drawn here.
    let shown = &ui.search.bar.display_text;
    let origin = search_text_origin(box_rect);
    ui_text(r, lookups, origin[0], origin[1], 0.8, tc, shown);
    // `UISearchBar.ToggleTakingText` mirrors `IsWritingText` into the inner
    // box's `ShowInputTicker` (`UISearchBar.cs:172`); `UITextBox.DrawSelf`
    // (`UITextBox.cs:88-114`) advances `_frameCount` each draw while the
    // ticker is on and, at `_frameCount % 40 <= 20` (`:99-100`), draws "|" in
    // `TextColor` after the measured text (`Text.Substring(0, _cursor)` with
    // `_cursor = Text.Length`, plus `6f - 4f * TextScale`, `:107-108`; on an
    // empty query `Text` IS the grey placeholder, `UISearchBar.cs:72-75`).
    if ui.search.bar.is_writing_text {
        let frame = ui.search.bar.advance_caret_frame();
        if caret_visible(frame) {
            let w = text::hud_text_width(r, lookups, shown, 0.8);
            let pos = search_caret_pos(box_rect, w);
            ui_text(r, lookups, pos[0], pos[1], 0.8, tc, "|");
        }
    }
    // The cancel button: never SetVisibility — 0.4 at rest, White hovered.
    let cancel_tint = if in_rect(mouse, cancel) {
        [1.0; 4]
    } else {
        color::tint(color::mul([255, 255, 255, 255], 0.4))
    };
    if let Some(sheet) = lookups.ui_search_cancel {
        push_whole(r, lookups, &sheet, cancel, cancel_tint);
    }
}

/// The attached option grid over the bestiary space. A hovered filter button
/// only queues its label through `ShowButtonName` → `MouseText`
/// (`UIBestiaryFilteringOptionsGrid.cs:218-225`): `MouseText` fills
/// `_mouseTextCache` (`Main.cs:20447-20466`) and `DrawPendingMouseText` paints
/// it after the whole state (`Main.cs:46102-46103`, `:46185-46198`), so the
/// grid returns the label for `ui/bestiary.rs` to replay at the tail with the
/// live `UiPulse` (A08-0283; c2423 pulse colour via `draw_info_hover`,
/// `Main.cs:20536-20537`, `:20489`).
pub fn draw_option_grid_pulsed(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    scr: Vec2,
    _tracker: &WorldBestiary,
    ui: &BestiaryUi,
    mouse: Vec2,
) -> Option<String> {
    match ui.options {
        OptionsGrid::None => None,
        OptionsGrid::Sorting => {
            draw_sorting_grid(r, lookups, scr, ui, mouse);
            None
        }
        OptionsGrid::Filtering => draw_filtering_grid(r, lookups, scr, ui, mouse),
    }
}

/// The option grids' shared panel chrome: the full-space `(35, 40, 83) *
/// 0.5` backdrop (both ctors, `UIBestiarySortingOptionsGrid.cs:30-31` /
/// `UIBestiaryFilteringOptionsGrid.cs:36-37`) + the container's
/// `(89, 116, 213) * 0.9` border / `(73, 94, 171) * 0.9` bg pair
/// (`:58-59` / `:55-56`).
fn option_panel_chrome(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    scr: Vec2,
    container: [f32; 4],
) {
    let space = layout::bestiary_space(&layout::panel_rect(scr));
    let half = color::tint(color::mul([35, 40, 83, 255], 0.5));
    // Both option grids are `UIPanel`s with `BackgroundColor = BorderColor =
    // new Color(35, 40, 83) * 0.5f` (`UIBestiarySortingOptionsGrid.cs:30-31`,
    // `UIBestiaryFilteringOptionsGrid.cs:36-37`); `UIPanel.DrawSelf`
    // (`UIPanel.cs:68-77`) draws the default `PanelBackground` then
    // `PanelBorder` 9-slices (corner 12, bar 4) over the full space (the grid
    // ctor's `SetPadding(0)` leaves the rect untouched). The old flat white
    // quad skipped both textures and the 9-slice corners.
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, space, half);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, space, half);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, container, color::tint(color::mul([73, 94, 171, 255], 0.9)));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, container, color::tint(color::mul([89, 116, 213, 255], 0.9)));
}

/// One `GroupOptionButton` fill/border/icon stack
/// (`GroupOptionButton.cs:233-249`) over the shared colour state — the
/// bestiary grids keep `ShowHighlightWhenSelected = false`
/// (`UIBestiarySortingOptionsGrid.cs:75`, `UIBestiaryFilteringOptionsGrid.cs:106`),
/// so the selected rim never draws; the hover border does.
fn option_button(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    rect: [f32; 4],
    state: &GroupOptionButtonState,
    selected: bool,
    hovered: bool,
) {
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_gray,
        rect,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(state.fill_color(selected)),
    );
    if hovered {
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rect,
            10.0,
            10.0,
            10.0,
            10.0,
            color::tint(state.hover_border_color()),
        );
    }
}

/// `UIBestiarySortingOptionsGrid` (`:37-115`): the 126-wide container at
/// `Left -118`, one 114x26 button per visible step at `Top 5 + 28n`, the
/// step's display name centred at scale 0.8, the selection colour pair
/// `(152, 175, 235)` @ 1 / InventoryDefaultColor @ 0.7.
fn draw_sorting_grid(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    scr: Vec2,
    ui: &BestiaryUi,
    mouse: Vec2,
) {
    let container = screen::sort_grid_rect(scr);
    option_panel_chrome(r, lookups, scr, container);
    for (n, step) in screen::visible_sort_steps().into_iter().enumerate() {
        let rect = layout::sort_button_rect(container, n);
        // `ClickOption`'s SetCurrentOption walk (`:96-108`): the button
        // whose OptionValue == _currentSelected is selected.
        let selected = ui.sort_selected == step as i32;
        let (c, opacity) = layout::sort_button_colors(selected);
        let mut state = GroupOptionButtonState::default();
        state.set_color(c, opacity);
        let hovered = in_rect(mouse, rect);
        option_button(r, lookups, rect, &state, selected, hovered);
        // The title UIText (`:68`): scale 0.8, HAlign 0.5 (the ctor
        // default), VAlign 0.5, Width (-10, 1) — centred in the button.
        let label = crate::lang::text(bf::step_display_name_key(screen::step_of(step)));
        let lw = text::hud_text_width(r, lookups, &label, 0.8);
        // The title `UIText`'s 16 px box (`UIText.cs:187`), scale 0.8.
        let lh = 16.0 * 0.8;
        ui_text(
            r,
            lookups,
            rect[0] + (rect[2] - lw) * 0.5,
            rect[1] + (rect[3] - lh) * 0.5 - 2.0 * 0.8, // `UIText.DrawSelf` (`:138`, K6-16)
            0.8,
            [1.0; 4],
            &label,
        );
    }
}

/// `UIBestiaryFilteringOptionsGrid` (`:43-207`): the 12-per-row 32x32
/// button lattice; available filters carry their icon (the tag frame or
/// the rank star), unavailable ones the `-2` shadow button at
/// `FadeFromBlack 0.5` with the `(0, 4)` tag frame at White * 0.2. The
/// hovered button's display name (`ShowButtonName:217-224`) is returned —
/// never painted inline — for the deferred `DrawPendingMouseText` replay
/// (`Main.cs:46102-46103`, A08-0283).
fn draw_filtering_grid(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    scr: Vec2,
    ui: &BestiaryUi,
    mouse: Vec2,
) -> Option<String> {
    let container = screen::filter_grid_rect(scr);
    option_panel_chrome(r, lookups, scr, container);
    let mut hover_label: Option<String> = None;
    for i in 0..bf::FILTER_COUNT {
        let rect = screen::filter_button_rect(scr, i);
        let hovered = in_rect(mouse, rect);
        let f = bf::filter_at(i);
        // c2419 — the availability is the `UpdateAvailability` snapshot
        // (`UIBestiaryFilteringOptionsGrid.cs:80-150`), not a live tracker test.
        let available = ui.filter_available(i);
        if available {
            let active = ui.filterer.is_active(i);
            let (c, opacity, _) = layout::filter_button_selection(active, i as i32);
            let mut state = GroupOptionButtonState::default();
            state.set_color(c, opacity);
            option_button(r, lookups, rect, &state, active, hovered);
            // The icon (`GetImage`): centred in the button (HAlign/VAlign
            // 0.5) at (-1, -1) (`UpdateAvailability:112-113`). The C#
            // constructs the button with `iconTexturePath = null` and appends
            // the filter image as an ordinary `UIImageFramed` child, so its
            // `Color` stays White — the selection/hover colour chain never
            // tints it (`GroupOptionButton.cs:233-249`, K6-11).
            let tint = [1.0; 4];
            match bf::filter_icon_frame(f) {
                Some(frame) => {
                    if let Some(sheet) = lookups.ui_bestiary_tag_icons {
                        let dst = tag_icon_dst(rect, [sheet.width as f32 / 16.0, sheet.height as f32 / 5.0]);
                        draw_tag_frame(r, lookups, &sheet, frame, dst, tint);
                    }
                }
                None => {
                    // ByRareCreature's whole Icon_Rank_Light (`Filters.cs:107-115`).
                    if let Some(sheet) = lookups.ui_bestiary_star_light {
                        let dst = tag_icon_dst(rect, [sheet.width as f32, sheet.height as f32]);
                        push_whole(r, lookups, &sheet, dst, tint);
                    }
                }
            }
            if hovered {
                hover_label = Some(crate::lang::text(bf::filter_display_name_key(f)));
            }
        } else {
            // The unavailable button (`:118-146`): option -2 (never
            // selected), FadeFromBlack 0.5, the shadow frame (0, 4) at
            // White * 0.2 — the icon is a UIImageFramed CHILD, so the
            // button's colour chain does not tint it.
            let (option, fade, icon_tint) = layout::unavailable_filter_button();
            let _ = option;
            let mut state = GroupOptionButtonState::default();
            state.fade_from_black = fade;
            option_button(r, lookups, rect, &state, false, hovered);
            if let Some(sheet) = lookups.ui_bestiary_tag_icons {
                let dst = tag_icon_dst(rect, [sheet.width as f32 / 16.0, sheet.height as f32 / 5.0]);
                draw_tag_frame(r, lookups, &sheet, 4 * 16, dst, color::tint(icon_tint));
            }
        }
    }
    hover_label
}

/// The filter icon's destination: the frame centred in the button
/// (`HAlign/VAlign 0.5`) shifted (-1, -1) (`UpdateAvailability:112-113`).
fn tag_icon_dst(button: [f32; 4], size: [f32; 2]) -> [f32; 4] {
    [
        button[0] + (button[2] - size[0]) * 0.5 - 1.0,
        button[1] + (button[3] - size[1]) * 0.5 - 1.0,
        size[0],
        size[1],
    ]
}

/// One `Icon_Tags_Shadow` frame — the 16x5 sheet sliced by the linear
/// frame index (`FilterProviderInfoElement.cs:27-28`: `X = frame % 16`,
/// `Y = frame / 16`). Shared with the info page's spawn-condition rows
/// (`GetFilterImage`, `:31-39` — the same framed sheet).
pub(super) fn draw_tag_frame(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet: &tr_render::SheetRect,
    frame: u32,
    dst: [f32; 4],
    tint: [f32; 4],
) {
    let fw = sheet.width / 16;
    let fh = sheet.height / 5;
    let x0 = sheet.x + (frame % 16) * fw;
    let y0 = sheet.y + (frame / 16) * fh;
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let uv = [
        x0 as f32 / aw,
        y0 as f32 / ah,
        (x0 + fw) as f32 / aw,
        (y0 + fh) as f32 / ah,
    ];
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, tint);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_caret_blinks_every_forty_frames_and_sits_after_the_text() {
        // `UITextBox.DrawSelf` (`UITextBox.cs:99-100`): `_frameCount++; if
        // ((_frameCount %= 40) <= 20) DrawText("|", ...)` — the modulo wraps
        // 40 back to 0, which draws: 1..=20 and 40 (→0) visible, 21..=39
        // hidden.
        assert!(caret_visible(1));
        assert!(caret_visible(20));
        assert!(!caret_visible(21));
        assert!(!caret_visible(39));
        assert!(caret_visible(40));
        assert!(caret_visible(0));
        // `UITextBox.cs:92,107-108`: after the measured prefix `* TextScale`
        // plus `6f - 4f * 0.8` (IsLarge false, TextScale 0.8), at the box's
        // text origin (`search_text_origin`: `box.y + 12 - 6.4 - 1.6 = 192.0`
        // after the MinHeight/VAlign lift, A08-0110).
        let box_rect = [873.0, 188.0, 205.0, 24.0];
        let pos = search_caret_pos(box_rect, 40.0);
        assert!((pos[0] - (873.0 + 12.0 + 40.0 + 6.0 - 3.2)).abs() < 1e-3);
        assert!((pos[1] - 192.0).abs() < 1e-3, "188 + 12 - 6.4 - 1.6");
        // The empty-query placeholder ("Name:"): the caret still rides the
        // placeholder's measured width (`_text.Text` IS the placeholder then).
        let pos = search_caret_pos(box_rect, 0.0);
        assert!((pos[0] - (873.0 + 12.0 + 6.0 - 3.2)).abs() < 1e-3);
    }

    #[test]
    fn the_tag_icon_centres_with_the_minus_one_shift() {
        // A 30x30 frame in a 32x32 button at (100, 50): centre (101, 51)
        // minus (1, 1) -> (100, 50)... the frame's top-left = button + 1 - 1.
        let dst = tag_icon_dst([100.0, 50.0, 32.0, 32.0], [30.0, 30.0]);
        assert_eq!(dst, [100.0, 50.0, 30.0, 30.0]);
        // A 14x14 star: (32-14)/2 - 1 = 8.
        let dst = tag_icon_dst([100.0, 50.0, 32.0, 32.0], [14.0, 14.0]);
        assert_eq!(dst, [108.0, 58.0, 14.0, 14.0]);
    }

    #[test]
    fn the_unavailable_shadow_frame_is_row_four_col_zero() {
        // `asset.Frame(16, 5, 0, 4)` (`UIBestiaryFilteringOptionsGrid.cs:135`)
        // — linear frame 64 on the 480x150 sheet: (0, 120) 30x30.
        let sheet = tr_render::SheetRect { x: 0, y: 0, width: 480, height: 150, plain_frame: (0, 0) };
        let frame = 4 * 16u32;
        let fw = sheet.width / 16;
        let fh = sheet.height / 5;
        assert_eq!((fw, fh), (30, 30));
        assert_eq!((frame % 16) * fw, 0);
        assert_eq!((frame / 16) * fh, 120);
        // The unlock filter's (14, 3) frame: linear 62 -> (420, 90).
        let f = bf::filter_icon_frame(bf::Filter::UnlockState).unwrap();
        assert_eq!(((f % 16) * fw, (f / 16) * fh), (420, 90));
    }

    #[test]
    fn the_top_strip_uses_the_panel_9slice_and_shadowed_ui_text() {
        // c2420 — the range panel is a `UIPanel` (`UIBestiaryTest.cs:240-250`:
        // BackgroundColor = BorderColor = (35, 40, 83), SetPadding(0));
        // `UIPanel.DrawSelf` (`UIPanel.cs:68-77`) 9-slices the background then
        // the border. Every text is a `UIText` (`UIText.cs:156-159`: four
        // 1.5 px shadow passes before the colour) or `UITextBox`/`UITextPanel`
        // (`UITextPanel.cs:160-169` -> `Utils.DrawBorderString`, `Utils.cs:2679`,
        // same spread through `ChatManager.cs:335-345`).
        let src = include_str!("bestiary_screen_draw.rs");
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let top = slice(src, "pub fn draw_top_strip(", "/// The wrapped search bar");
        assert!(top.contains("panel::draw_panel(r, lookups, lookups.ui_panel_bg, range_panel, dark)"));
        assert!(top.contains("panel::draw_panel(r, lookups, lookups.ui_panel_border, range_panel, dark)"));
        assert!(!top.contains("r.white_uv()"), "the flat white quad is gone");
        assert!(!top.contains("text::hud_text("), "top-strip texts are shadowed");
        assert_eq!(top.matches("ui_text(").count(), 3, "range + sort + filter labels");
        let search = slice(src, "fn draw_search_bar(", "/// The attached option grid");
        assert!(!search.contains("text::hud_text("));
        assert_eq!(search.matches("ui_text(").count(), 2, "contents + caret");
        let sorting = slice(src, "fn draw_sorting_grid(", "/// `UIBestiaryFilteringOptionsGrid`");
        assert!(!sorting.contains("text::hud_text("));
        assert_eq!(sorting.matches("ui_text(").count(), 1, "sort step label");
        let helper = slice(src, "fn ui_text(", "/// The top strip");
        assert!(helper.contains("text::draw_border_string_faded("));
        assert!(helper.contains("text::BORDER_STRING_SHADOW"));
        assert!(helper.contains("text::BorderFont::Ui"));
    }

    #[test]
    fn the_filter_tooltip_reads_the_passed_pulse_not_the_default() {
        // c2423 / A08-0283 — `ShowButtonName`
        // (`UIBestiaryFilteringOptionsGrid.cs:218-225`) calls `MouseText` ->
        // `MouseTextInner` (`Main.cs:20536-20537`), whose base colour is the
        // pulsing `Main.mouseTextColor` and whose `+6/+6` offset reads
        // `Main.ThickMouse` (`:20489`). `MouseText` only fills
        // `_mouseTextCache`; `DrawPendingMouseText` paints it after the state
        // (`Main.cs:46102-46103`, `:46185-46198`). The grid therefore returns
        // the label and `draw_screen_pulsed` replays it at the tail through
        // `draw_info_hover`, which forwards the live pulse and the opaque-box
        // setting — never `UiPulse::default()` and never an inline draw.
        let src = include_str!("bestiary_screen_draw.rs");
        let start = src.find("fn draw_filtering_grid(").expect("draw_filtering_grid");
        let rest = &src[start..];
        let end = rest.find("/// The filter icon's destination").expect("end marker");
        let body = &rest[..end];
        assert!(body.contains("-> Option<String>"));
        assert!(body.contains("hover_label"));
        assert!(
            !body.contains("draw_mouse_text("),
            "the filter tooltip must be queued, not painted inline"
        );
        assert!(!body.contains("UiPulse::default()"));
        // c2419 — availability is the UpdateAvailability snapshot, not live.
        assert!(body.contains("ui.filter_available(i)"));
        assert!(!body.contains("bf::filter_available"));
        // c22076 — the only production caller (`ui/bestiary.rs`) replays the
        // returned label in the deferred tail with the live pulse; the old
        // `draw_option_grid` wrapper is gone. Check the production half only:
        // the test literal below would otherwise match itself.
        let prod = &src[..src.find("#[cfg(test)]").unwrap_or(src.len())];
        assert!(prod.contains("pub fn draw_option_grid_pulsed("));
        assert!(!prod.contains("fn draw_option_grid("));
        assert!(prod.contains("OptionsGrid::Filtering => draw_filtering_grid(r, lookups, scr, ui, mouse)"));
        assert!(include_str!("bestiary.rs")
            .contains("super::bestiary_screen_draw::draw_option_grid_pulsed("));
    }

    #[test]
    fn a08_0110_search_text_origin_accounts_for_minheight_valign() {
        // `UISearchBar`'s `_text` UITextBox (`UISearchBar.cs:52-62`):
        // `Height = 100%` of the 24 px box is clamped up to
        // `MinHeight = 16*0.8 + 12 + 12 = 36.8` (`UITextPanel.cs:132-134`,
        // `UIElement.cs:319-326`), so `VAlign = 0.5` lifts Y by
        // `(24 - 36.8) * 0.5 = -6.4`; the inner origin (+12 padding) minus
        // `2*0.8` (`UITextPanel.cs:96-106`) gives `box.y + 4.0`, not the old
        // `box.y + 10.4`.
        let box_rect = [873.0, 188.0, 205.0, 24.0];
        let origin = search_text_origin(box_rect);
        assert!((origin[0] - 885.0).abs() < 1e-3, "box.x + 12");
        assert!((origin[1] - 192.0).abs() < 1e-3, "box.y + 24*0.5 - 8.0");
        // The caret shares the same lifted origin (A08-0110).
        let pos = search_caret_pos(box_rect, 0.0);
        assert!((pos[1] - origin[1]).abs() < 1e-6);
    }

    #[test]
    fn a08_0283_filter_tooltip_is_replayed_in_the_pending_mouse_text_tail() {
        // `ShowButtonName` only calls `MouseText`
        // (`UIBestiaryFilteringOptionsGrid.cs:218-225`), which fills
        // `_mouseTextCache`; `DrawPendingMouseText` paints it after the
        // state's interface layers (`Main.cs:46102-46103`, `:46185-46198`).
        let draw_src = include_str!("bestiary_screen_draw.rs");
        let prod = &draw_src[..draw_src.find("#[cfg(test)]").unwrap_or(draw_src.len())];
        let start = prod.find("fn draw_filtering_grid(").expect("draw_filtering_grid");
        let body = &prod[start..];
        assert!(
            !body.contains("draw_mouse_text("),
            "the filter grid must not paint its tooltip inline"
        );
        assert!(body.contains("-> Option<String>"));
        let bestiary = include_str!("bestiary.rs");
        let screen = &bestiary[bestiary.find("pub fn draw_screen_pulsed(").expect("pulsed")..];
        let screen = &screen[..screen.find("fn draw_panel_chrome(").expect("end")];
        assert!(screen.contains("let option_hover = super::bestiary_screen_draw::draw_option_grid_pulsed("));
        let back = screen.find("`MakeExitButton` (`:368-383`)").expect("back panel");
        let replay = screen
            .find("if let Some(label) = option_hover")
            .expect("deferred option replay");
        assert!(replay > back, "the option hover replays after the Back panel");
        let stmt = &screen[replay..];
        let stmt = &stmt[..stmt.find('}').expect("replay block")];
        assert!(stmt.contains(
            "draw_info_hover(r, lookups, mouse, screen, InfoHover::Text(label), pulse, opaque_tooltip_box)"
        ));
    }
}
