//! The `UIWorldGenDebug` driver — W4-f23 closeout item 1: the F5 debug
//! pass-list overlay over the loading screen (`UIWorldLoad.cs:50-53`'s
//! `DebugOptions.enableDebugCommands && F5` → `UIWorldGenDebug.Open()`).
//!
//! The screen's nested element halves landed in the census lane
//! (`ui/worldgen_debug_elements.rs` — `PassState`, the colour machine, the
//! title/description builders, the icon factories; `ui/worldgen_pass_icons.rs`
//! - the 108-row `passIcons` table + `get_pass_icon`). This is the DRIVER the
//! 4-point contract (research/126 §5) parked: it feeds `PassState` per
//! registered vanilla pass (`Controller.Passes`, `UIWorldGenDebug.cs:1055-1065`)
//! from the live generation job, names the rows with the canonical
//! `GenPassNameID` strings (`pass.Name`, `:458`), looks the icon up through
//! `get_pass_icon`, and paints the pass list.
//!
//! Scope (the d85 dev-screens co-lane owns the full `UIWorldGenDebug` screen):
//! the port lands the driver as an OVERLAY over `FrontScreen::WorldLoad`, not
//! a new `FrontScreen` variant — the read-only pass-list surface (the rows,
//! their state colours, icons, titles). The controller actions (pause / step /
//! reset / snapshots, `UIWorldGenDebug.cs:928-1013`) need the resumable
//! `GenerationRunner` + the snapshot machinery (d86 scope); the abort rides
//! the loading screen's own Inventory trigger. The drunk-world `Main.rand`
//! arms (`UIGenProgressBar.cs:63-67`, `UIWorldLoad.cs:93-103`) stay deferred
//! with the RNG-order rule (ANALYSIS "The loading screen") — this driver draws
//! no RNG.

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::color;
use super::in_rect;
use super::panel;
use super::text::{self, hud_text, BorderFont};
use super::worldgen_debug_elements::{
    self as elements, PassIconEntry, PassState,
};
use super::worldgen_pass_icons::{self, IconSpec};
use crate::assets;
use tr_core::worldgen::pipeline::ExecutedStep;

/// The driver's per-frame feed — the live job's snapshot plus the executed
/// pipeline's descriptors. `None` when no generation job runs (the
/// `TR_UI=worldload` screenshot preset parks a fixed snapshot with no worker).
#[derive(Clone, Debug)]
pub(crate) struct DebugFeed {
    /// The executed steps in execution order (`pipeline::executed_steps`).
    pub steps: Vec<ExecutedStep>,
    /// `Controller.CurrentPass.Name` (`UIWorldGenDebug.cs:241`) — "" between
    /// steps.
    pub current_step: String,
    /// `WorldGen.Manifest.GenPassResults.Count` (`UIWorldGenDebug.cs:243`).
    pub completed_steps: usize,
    /// The job's secret seeds (`pipeline::pass_disabled_by_special_seeds` /
    /// the registration gates) — a01-s16-3's real-flag skip count.
    pub micro_flags: tr_core::seeds::MicroSeedFlags,
    pub classic_flags: tr_core::seeds::SeedFlags,
}

/// `GenPassElement`'s row geometry as the pass list builds it
/// (`UIWorldGenDebug.cs:1057-1062`): `Height.Set(32f)` overrides the ctor's
/// 96 (`:446`), `PaddingLeft = 7f`, `Width = -4f` (the list width minus 4).
pub const ROW_HEIGHT: f32 = 32.0;
pub const ROW_PADDING_LEFT: f32 = 7.0;

/// The overlay's layout — the `controlListArea` (`UIWorldGenDebug.cs:907-913`:
/// 450 wide, `Height = -60f + 1f`, `Top = 30f`, `Left = 10f`) minus the control
/// panel the port does not draw (the controller actions are d86 scope). The
/// pass list fills the area; the scrollbar rides its right edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    /// The `scrollPanel` outer rect (`UIPanel`, `:1012-1025`: 300 px wide,
    /// `Top = 52`, `Height = -52 + 100%` of the `controlListArea`) — the
    /// panel background/border draw.
    pub panel: [f32; 4],
    /// The pass-list rect (the `GenPassList`, `:1044-1053`).
    pub list: [f32; 4],
    /// The failure scrollbar rect (`UIScrollbar`, `:1066-1072`: `Top = 34f`,
    /// `Height = -38f + 1f`, `Left = -1f`, `HAlign = 1f`).
    pub scrollbar: [f32; 4],
    /// The `UIWrappedSearchBar` rect (`:1026-1042`: `Left = -2f`,
    /// `Top = -2f`, `Height = 28f`, `Width = (0, 1)` of the `scrollPanel`'s
    /// inner rect) — the 30 px slot above `GenPassList`.
    pub search_bar: [f32; 4],
}

/// Resolve the overlay layout at `screen` — the `controlListArea`'s
/// StyleDimensions through the screen height (`Height = -60f + 1f`).
pub(crate) fn layout(screen: Vec2) -> Layout {
    // `controlListArea`: Left 10, Top 30, Width 450, Height = screenH - 60.
    let area = [10.0, 30.0, 450.0, (screen.y - 60.0).max(0.0)];
    // The control panel's 50 px slot + 2 gap (`num = controlPanel.Height.Pixels
    // + 2f`, `:1011`) offsets the `scrollPanel`: `Top = 52`, `Height = -52 +
    // 100%` (`:1015-1016`), `Width = 300` (`:1014`), `Left = controlPanel.Left`
    // (`:1017`). The panel itself stays undrawn (d86 scope), but its C#
    // geometry is kept. Padding 8 top/bottom, 4 left/right (`:1021-1024`).
    let panel = [
        area[0],
        area[1] + 52.0,
        300.0,
        (area[3] - 52.0).max(0.0),
    ];
    let inner = [
        panel[0] + 4.0,
        panel[1] + 8.0,
        panel[2] - 8.0,
        (panel[3] - 16.0).max(0.0),
    ];
    // `GenPassList` (`:1043-1053`) inside the `scrollPanel` inner rect:
    // `Top = 30f`, `Width = -20f + 100%` (= 272), `Height = -30f + 100%`.
    let list = [
        inner[0],
        inner[1] + 30.0,
        inner[2] - 20.0,
        (inner[3] - 30.0).max(0.0),
    ];
    // `UIScrollbar`: child of `scrollPanel` (`:1075`), HAlign 1 (right edge),
    // Left -1, Top 34, Height = -38 + 100% relative to the inner rect.
    let scrollbar = [
        inner[0] + inner[2] - 20.0 - 1.0,
        inner[1] + 34.0,
        20.0,
        (inner[3] - 38.0).max(0.0),
    ];
    // `searchBar` (`:1026-1042`): child of `scrollPanel` (`Left -2`, `Top -2`,
    // `Height 28`, `Width = (0, 1)` of the parent's inner width).
    let search_bar = [inner[0] - 2.0, inner[1] - 2.0, inner[2], 28.0];
    Layout {
        panel,
        list,
        scrollbar,
        search_bar,
    }
}

/// The `UIWrappedSearchBar`'s `_searchBoxPanel` rect after `HideSearchButton()`
/// (`UIWrappedSearchBar.cs:89-94`: `Width = (-3, 1)`, `HAlign 1`,
/// `Height = (0, 1)`, `VAlign 0.5`) — the box fills the bar minus 3 px,
/// right-aligned.
pub(crate) fn search_box_rect(bar: [f32; 4]) -> [f32; 4] {
    [bar[0] + 3.0, bar[1], (bar[2] - 3.0).max(0.0), bar[3]]
}

/// The cancel `UIImageButton` rect (`UIWrappedSearchBar.cs:143-148`): child of
/// the box panel, `HAlign 1`, `Left -2`, `VAlign 0.5`, the texture-sized 24x24
/// `Images/UI/SearchCancel` sheet (`UIImageButton.cs:30-33`).
pub(crate) fn search_cancel_rect(box_rect: [f32; 4]) -> [f32; 4] {
    [
        box_rect[0] + box_rect[2] - 24.0 - 2.0,
        box_rect[1] + (box_rect[3] - 24.0) * 0.5,
        24.0,
        24.0,
    ]
}

/// The search bar's click target (`UIWrappedSearchBar.cs:136-151`,
/// `:223-238`, `UIWorldGenDebug.cs:1026-1042`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchClick {
    /// The box panel (not a child): `Click_SearchArea` -> `ToggleTakingText`
    /// (the port opens the virtual keyboard).
    Search,
    /// The cancel cross: `searchCancelButton_OnClick` — clear with sound 11,
    /// or sound 12 when `HasContents` is false.
    Cancel,
    None,
}

/// The search bar's click table at `screen`.
pub(crate) fn click_at(screen: Vec2, mouse: Vec2) -> SearchClick {
    let bar = layout(screen).search_bar;
    let box_rect = search_box_rect(bar);
    if in_rect(mouse, box_rect) {
        if in_rect(mouse, search_cancel_rect(box_rect)) {
            return SearchClick::Cancel;
        }
        return SearchClick::Search;
    }
    SearchClick::None
}

/// `SearchBox_OnRightClick` (`UIWrappedSearchBar.cs:231-238`): only the box
/// panel subscribes `OnRightClick`.
pub(crate) fn search_box_hit(screen: Vec2, mouse: Vec2) -> bool {
    let box_rect = search_box_rect(layout(screen).search_bar);
    in_rect(mouse, box_rect) && !in_rect(mouse, search_cancel_rect(box_rect))
}

/// The `GenPassList` row count after `UpdateFilter` (`UIWorldGenDebug.cs:
/// 1379-1410`): `MatchesSearch(allPass.Pass)` while the search text is
/// non-empty on a visible search bar; an empty/whitespace query matches every
/// row (`matches_search` short-circuits true), so the filter is total.
pub(crate) fn visible_row_count(feed: &DebugFeed, search: &str) -> usize {
    pass_rows(feed)
        .iter()
        .filter(|r| elements::matches_search(r.name, search))
        .count()
}

/// The pass list's content height — `UIList`'s inner list sums the row heights
/// (`ListPadding = 0f`, `:1053`): `rows * 32`.
pub(crate) fn content_height(rows: usize) -> f32 {
    rows as f32 * ROW_HEIGHT
}

/// One `GenPassList` row — `UIWorldGenDebug.cs:1055-1065` walks
/// `Controller.Passes`, so each row is one REGISTERED vanilla pass named by
/// its canonical `GenPassNameID` string (`GenPass.Name` / `Step::vanilla`,
/// `UIWorldGenDebug.cs:458`). The port's executed pipeline splits some
/// vanilla passes across several steps (Terrain ×2, Shell Piles ×2,
/// Micro Biomes ×6) and carries port-only steps (`vanilla == ""`): the split
/// steps collapse into their one pass row and the port-only steps draw no
/// row. Registration-gated passes (`WorldGen.cs:14823-14826`,
/// `:12464-12467`, `:11543-11550`) exist only when registered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PassRow {
    /// The canonical `GenPassNameID` name (`Step::vanilla`, `pass.Name`).
    pub name: &'static str,
    /// First executed step running this pass.
    pub first_step: usize,
    /// Last executed step running this pass.
    pub last_step: usize,
    /// `GenPass.Enabled` — false only when `DisablePassesForSpecialSeeds`
    /// disabled the pass (the dualDungeons list, `WorldGen.cs:22691-22707`);
    /// the skyblock gates are pass-body checks, so those rows stay enabled.
    pub enabled: bool,
}

/// Whether `pass` is registered into `Controller.Passes` for this world
/// (`WorldGen.AddPasses`, `WorldGen.cs:11536-22689`): the conditional sites
/// are the skyblock slot (`:11543-11550`), the classic Jungle
/// (`:12464-12467`) and the dual-dungeons dither snake (`:14823-14826`).
fn pass_registered(step: &ExecutedStep, feed: &DebugFeed) -> bool {
    if step.vanilla.is_empty() {
        return false;
    }
    if tr_core::worldgen::pipeline::pass_registration_gate_closed_for(
        step.vanilla,
        feed.micro_flags,
        feed.classic_flags,
    ) {
        return false;
    }
    if tr_core::worldgen::pipeline::jungle_registration_gate_closed(
        step.vanilla,
        feed.classic_flags,
    ) {
        return false;
    }
    if step.vanilla == "Skyblock"
        && !feed
            .classic_flags
            .contains(tr_core::seeds::SeedFlags::SKYBLOCK)
    {
        return false;
    }
    true
}

/// Whether the pipeline actually applies this executed step (`apply_step`,
/// `pipeline.rs:10335-10366`): port-only steps always run; a step is skipped
/// (no `begin_step`/`end_step` hook, no `completed_steps` bump) only when the
/// dualDungeons `Disable()` set disabled the pass or a registration gate
/// closed it. The skyblock gates are pass-body checks: `apply_step` still
/// fires the bookends (`WorldGenerator.cs:500`/`:509`), so those steps count.
fn step_applies(step: &ExecutedStep, feed: &DebugFeed) -> bool {
    !tr_core::worldgen::pipeline::pass_disabled_by_dual_dungeons(
        step.vanilla,
        feed.micro_flags,
    ) && !tr_core::worldgen::pipeline::pass_registration_gate_closed_for(
        step.vanilla,
        feed.micro_flags,
        feed.classic_flags,
    ) && !tr_core::worldgen::pipeline::jungle_registration_gate_closed(
        step.vanilla,
        feed.classic_flags,
    )
}

/// The `Controller.Passes` rows derived from the executed pipeline: one per
/// registered vanilla pass, in execution order, collapsing the split steps
/// and hiding the port-only ones. C#'s list is built once from
/// `Controller.Passes` (`UIWorldGenDebug.cs:1055-1065`).
pub(crate) fn pass_rows(feed: &DebugFeed) -> Vec<PassRow> {
    let mut rows: Vec<PassRow> = Vec::new();
    for (idx, step) in feed.steps.iter().enumerate() {
        if !pass_registered(step, feed) {
            continue;
        }
        if let Some(row) = rows.iter_mut().find(|r| r.name == step.vanilla) {
            row.last_step = idx;
        } else {
            rows.push(PassRow {
                name: step.vanilla,
                first_step: idx,
                last_step: idx,
                enabled: !tr_core::worldgen::pipeline::pass_disabled_by_dual_dungeons(
                    step.vanilla,
                    feed.micro_flags,
                ),
            });
        }
    }
    rows
}

/// Applied executed steps through `index` inclusive (the `completed_steps`
/// basis: `end_step` bumps only for applied steps, while C#'s
/// `GenPassResults.Count` counts one result per registered pass including a
/// disabled pass's `Skipped` result, `WorldGenerator.cs:488-509`).
fn applied_through(feed: &DebugFeed, index: usize) -> usize {
    let end = (index + 1).min(feed.steps.len());
    feed.steps[..end]
        .iter()
        .filter(|s| step_applies(s, feed))
        .count()
}

/// The executed step index whose display name is `name` ("" between steps).
fn step_index(feed: &DebugFeed, name: &str) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    feed.steps.iter().position(|s| s.name == name)
}

/// `GenPassElement`'s state for one `Controller.Passes` row
/// (`UIWorldGenDebug.cs:239-271`): `IsRunning` = `Controller.CurrentPass ==
/// Pass` (`:241`, the port's current executed step mapped through
/// `pass_name_id`), `HasCompleted` = `GenPassResults.Count > Index` (`:243`),
/// `Skipped` = the result's flag (`:245-255`), `Enabled` = `GenPass.Enabled`.
///
/// Completion: an enabled split pass completes when its last executed step
/// ended (`end_step` bumps `completed_steps` for every applied step,
/// including the skyblock body-gated ones). A dualDungeons-`Disable()`d pass
/// appends its `Skipped` result only once the runner reaches it
/// (`WorldGenerator.cs:451-454`, `:488-497`); the runner skips disabled
/// steps with no hook, so the row completes once the applied steps ahead of
/// it ended AND the runner has moved past it (a later step is running or a
/// later applied step ended). `IsHighlighted` / `CurrentTargetPass` are the
/// controller's alt-click highlight / pause target — both off in the
/// read-only driver (d86 scope).
pub(crate) fn pass_state(row: &PassRow, feed: &DebugFeed, search: &str) -> PassState {
    let completed = if row.enabled {
        applied_through(feed, row.last_step) <= feed.completed_steps
    } else {
        let applied_before = applied_through(feed, row.first_step);
        feed.completed_steps > applied_before
            || step_index(feed, &feed.current_step).is_some_and(|c| c > row.last_step)
    };
    let running =
        tr_core::worldgen::pipeline::pass_name_id(&feed.current_step) == Some(row.name);
    PassState {
        running,
        completed,
        skipped: !row.enabled && completed,
        enabled: row.enabled,
        highlighted: false,
        is_target: false,
        matches_search: elements::matches_search(row.name, search),
    }
}

/// The pass row's icon spec — `GetPassIcon` (`UIWorldGenDebug.cs:414-425`)
/// keyed on the canonical `GenPass.Name` (`GenPassNameID` string); an
/// unmapped name takes the bestiary-64 fallback.
pub(crate) fn pass_icon(pass_name: &str) -> IconSpec {
    worldgen_pass_icons::get_pass_icon(pass_name)
}

/// The icon's draw rect inside a row — `AddIcon` (`UIWorldGenDebug.cs:427-439`):
/// the `UIImage` child centred in the 26 px box with integer halving
/// (`icon_child_offsets`), positioned in the panel's padded inner area
/// (PaddingLeft 7 `:1061`, PaddingTop 2 `:445`). Returns
/// `(left, top, width, height)` relative to the row origin.
pub(crate) fn icon_rect(spec: IconSpec, tex_size: [i32; 2]) -> [f32; 4] {
    let entry = match spec {
        IconSpec::Bestiary(i) => PassIconEntry::from_bestiary_icon(i, tex_size),
        IconSpec::Item(i) => PassIconEntry::from_item(i, tex_size),
        IconSpec::ImageFrame(img, i, rows, cols) => {
            PassIconEntry::from_image_frame(img, i, rows, cols, tex_size)
        }
    };
    let (ox, oy) = elements::icon_child_offsets(&entry);
    [
        // The panel's inner area starts at PaddingLeft 7 (`:1061` overrides
        // the ctor's SetPadding(2) left), PaddingTop 2 (`:445`); the UIImage
        // child's Left/Top (`:434-435`) ride the inner area.
        ROW_PADDING_LEFT + ox as f32,
        2.0 + oy as f32,
        entry.width as f32,
        entry.height as f32,
    ]
}

/// `UIPanel`'s default colours (`UIPanel.cs:18-20`): `BorderColor =
/// Color.Black`, `BackgroundColor = new Color(63, 82, 151) * 0.7f` (XNA
/// `Color * float` truncates every channel, alpha included). The scroll panel
/// (`UIWorldGenDebug.cs:1012-1024`) leaves both at the defaults — no
/// `ShiftBlueToCyanTheme` and no crafting-panel border tint.
pub(crate) fn default_panel_colors() -> ([f32; 4], [f32; 4]) {
    (
        color::tint(color::mul([63, 82, 151, 255], 0.7)),
        color::tint([0, 0, 0, 255]),
    )
}

/// The overlay draw — `UIWorldGenDebug.DrawChildren` (`:1422-1428`) over the
/// loading screen: the `Controller.Passes` rows in execution order, each a
/// `UIPanel` (`pass_panel_colors`) with its icon, index and canonical name
/// (`pass_text_color`), lifted by the scroll position and clipped to the list
/// rect. The hovered row publishes its title/description tooltip
/// (`TooltipElement`, `:41-56`).
///
/// `scroll` is the live `UIScrollbar.ViewPosition`; `mouse` feeds the hover.
/// `search` is the live `UIWorldGenDebug.searchText` (`UIWorldGenDebug.cs:739`,
/// written by `searchBar.OnSearchContentsChanged`, `:1037-1040`): the search
/// bar draws in the reserved 30 px slot and `UpdateFilter` (`:1379-1410`) hides
/// the rows `MatchesSearch` rejects (`:1370-1377`). `shift_held` is the live
/// `Main.keyState.PressingShift()` (the description's orange must-be-paused
/// line, `UIWorldGenDebug.cs:641`); `scroll_drag` is `UIScrollbar._isDragging`
/// and `handle_hover` the `_isHoveringOverHandle` latch (`UIScrollbar.cs:116-
/// 123`). Returns the number of hover-enter ticks (`SoundEngine.PlaySound(12)`,
/// `:118-121`) to play. The drunk-world RNG arms are NOT drawn here (the
/// RNG-order rule).
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    feed: &DebugFeed,
    search: &str,
    scroll: f32,
    mouse: Vec2,
    shift_held: bool,
    scroll_drag: bool,
    handle_hover: &mut bool,
) -> u32 {
    let l = layout(screen);
    let rows = pass_rows(feed);
    // `UpdateFilter` (`:1379-1410`): the visible rows are the `MatchesSearch`
    // ones; the content height is the filtered list's.
    let visible = rows
        .iter()
        .filter(|r| elements::matches_search(r.name, search))
        .count();
    let content_h = content_height(visible);
    let scroll = super::char_select::clamp_scroll(scroll, l.list[3], content_h);

    // The search panel's background (`UIPanel`, `:1012-1025`) — the default
    // panel colours (`UIPanel.cs:18-20`), unshifted.
    let (bg, border) = default_panel_colors();
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, bg);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.panel, border);

    // The `UIWrappedSearchBar` (`:1026-1042`), appended to `scrollPanel`
    // before `GenPassList` — the box + the (hidden-magnifier) contents + the
    // cancel cross (`HideSearchButton`, `UIWrappedSearchBar.cs:89-94`).
    draw_search_bar(r, lookups, l.search_bar, search, mouse);

    // The rows, clipped to the list (`UIList`'s OverflowHidden, `UIList.cs:59`).
    r.push_clip(l.list);
    let mut hovered: Option<(String, String)> = None;
    let mut slot = 0usize;
    for (i, pass_row) in rows.iter().enumerate() {
        if !elements::matches_search(pass_row.name, search) {
            continue; // `UpdateFilter` hides the non-matching rows
        }
        let y = l.list[1] + slot as f32 * ROW_HEIGHT - scroll;
        slot += 1;
        // Cull rows outside the list (the straddling rows draw clipped).
        if y + ROW_HEIGHT < l.list[1] || y > l.list[1] + l.list[3] {
            continue;
        }
        // `GenPassElement.Width = -4f` (`:1059`): each row is the GenPassList
        // width minus 4.
        let row = [l.list[0], y, l.list[2] - 4.0, ROW_HEIGHT];
        let state = pass_state(pass_row, feed, search);
        // A row can straddle the list edge while scrolled; it draws clipped
        // and cannot be hovered outside the list (`GetElementAt`,
        // `UIElement.cs:330-358`, only descends into a parent that contains
        // the point — the search-bar/panel strip above `GenPassList` never
        // hits a row).
        let is_hover = in_rect(mouse, l.list) && in_rect(mouse, row);
        let (row_bg, row_border) = elements::pass_panel_colors(&state, is_hover);
        panel::draw_panel(r, lookups, lookups.ui_panel_bg, row, color::tint(row_bg));
        panel::draw_panel(r, lookups, lookups.ui_panel_border, row, color::tint(row_border));

        // The icon (`AddIcon`, `:427-439`) — the bestiary tags sheet for the
        // bestiary specs; the item specs draw the item icon; the image-frame
        // specs' 0-width entry draws nothing.
        let spec = pass_icon(pass_row.name);
        draw_icon(r, lookups, spec, [row[0], row[1]]);

        // The index (`UIText(this.Index.ToString(), 0.5f)`, Left 2, Top 2,
        // `:451-456`) and the name (`UIText(pass.Name)`, Left 32, Top 4,
        // `:458-463`), both in `pass_text_color` (`:464-469`) — child
        // positions ride the panel's padded inner area (PaddingLeft 7,
        // PaddingTop 2, `:1061`/`:445`).
        let text_col = color::tint(elements::pass_text_color(&state));
        let ix = row[0] + ROW_PADDING_LEFT;
        let iy = row[1] + 2.0;
        // Small `UIText.DrawSelf` (`UIText.cs:131-139`) draws at `Top -
        // 2 * _textScale`: the 0.5-scale index at +2 - 1 = +1, the 1.0-scale
        // name at +4 - 2 = +2.
        hud_text(r, lookups, ix + 2.0, iy + 2.0 - 2.0 * 0.5, 0.5, text_col, &i.to_string());
        hud_text(
            r,
            lookups,
            ix + 32.0,
            iy + 4.0 - 2.0 * 1.0,
            1.0,
            text_col,
            pass_row.name,
        );

        if is_hover {
            // `TooltipElement` (`:41-56`): the title + description publish
            // while the row is hovered. `CanSubmitActions` is false (the
            // read-only driver has no paused controller, d86 scope); the
            // orange must-be-paused line still follows the live
            // `Main.keyState.PressingShift()` (`:641`).
            let title = elements::pass_title(pass_row.name, &state);
            let desc = elements::pass_description(&state, false, shift_held);
            hovered = Some((title, desc));
        }
    }
    r.pop_clip();

    // The scrollbar (`UIScrollbar`, `:1066-1072`) at the live view. The C#
    // ctor is the default `new UIScrollbar()` — `ColorTheme.Blue`
    // (`Images/UI/Scrollbar` = `lookups.ui_scrollbar_blue`,
    // `UIScrollbar.cs:56-66`) — and `AutoHide` defaults false (`:29`), so the
    // track draws even when the list fits (`:105`). `DrawSelf` recomputes
    // `_isHoveringOverHandle` from the handle rect each frame, plays 12 on the
    // false→true edge (`:116-121`) and paints the handle at
    // `Color.White * ((_isDragging || _isHoveringOverHandle) ? 1f : 0.85f)`
    // (`:123`).
    let (hovering, hover_tick) = panel::scrollbar_hover_tick(
        l.scrollbar,
        l.list[3],
        content_h,
        scroll,
        mouse,
        *handle_hover,
    );
    *handle_hover = hovering;
    panel::draw_scrollbar_themed(
        r,
        lookups,
        l.scrollbar,
        l.list[3],
        content_h,
        scroll,
        false,
        lookups.ui_scrollbar_blue,
        panel::scrollbar_handle_tint(scroll_drag, hovering)[0],
    );

    // The hovered row's tooltip — `TooltipElement.DrawSelf` (`:41-56`) sets a
    // fake `Main.DisplayAndGetFakeItem(ItemRarityColor.StrongRed10)` item
    // (`Main.cs:20423-20434`) whose name override is the title and whose
    // `ItemTooltip.FromHardcodedText` line is the description (`:52-54`); the
    // engine then draws it through `Main.MouseText_DrawItemTooltip`
    // (`Main.cs:20718-20843`). The port draws
    // that same item-tooltip box with the name in the rarity colour and the
    // description line(s) in white.
    if let Some((title, desc)) = hovered {
        draw_fake_item_tooltip(r, lookups, mouse, &title, &desc, screen);
    }
    if hover_tick { 1 } else { 0 }
}

/// The `UIWrappedSearchBar` (`UIWorldGenDebug.cs:1026-1042`): the `(35,40,83)`
/// box panel (padding 0, `HideSearchButton` width `-3 + 100%`, right-aligned,
/// `UIWrappedSearchBar.cs:89-94`, `:111-126`), the `UISearchBar` contents at
/// `(box.x + 12, box.y + box.height/2 - 8)` (Gray placeholder when empty,
/// White contents otherwise, `UISearchBar.cs:67-89`, `UITextPanel.cs:92-134`),
/// and the 24x24 `Images/UI/SearchCancel` cross at the box's right edge
/// (`:143-151`, `White * 0.4` idle / `White` hovered, `UIImageButton.cs:15`,
/// `:51`). The magnifier button is removed by `HideSearchButton`
/// (`UIWorldGenDebug.cs:1041`).
fn draw_search_bar(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    bar: [f32; 4],
    search: &str,
    mouse: Vec2,
) {
    let box_rect = search_box_rect(bar);
    let box_color = color::tint([35, 40, 83, 255]); // `UIWrappedSearchBar.cs:118-119`
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, box_rect, box_color);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, box_rect, box_color);
    let placeholder = crate::lang::text("UI.PlayerNameSlot");
    let (contents, tint) = if search.is_empty() {
        (placeholder, color::tint([128, 128, 128, 255])) // `UISearchBar.cs:74` Gray
    } else {
        (search.to_string(), [1.0; 4]) // `:79` White
    };
    // `TrimDisplayIfOverElementDimensions(0)` (`UISearchBar.cs:83`, `:91-114`):
    // `_text.MinWidth` carries the panel's 12 px padding on both sides, so the
    // shown string trims to `box.width - 24` (debug_commands's draw twin).
    let shown = super::crafting::trim_search_display(
        &contents,
        (box_rect[2] - 24.0).max(0.0),
        r,
        lookups,
        0.8,
    );
    text::draw_border_string_faded(
        r,
        lookups,
        BorderFont::Ui,
        box_rect[0] + 12.0,
        box_rect[1] + box_rect[3] * 0.5 - 8.0,
        0.8,
        &text::BORDER_STRING_SHADOW,
        tint,
        &shown,
    );
    let cancel = search_cancel_rect(box_rect);
    if let Some(sheet) = lookups.ui_search_cancel {
        let hovered = in_rect(mouse, cancel);
        super::push_whole(
            r,
            lookups,
            &sheet,
            cancel,
            if hovered {
                [1.0; 4]
            } else {
                color::tint(color::mul([255, 255, 255, 255], 0.4))
            },
        );
    }
}

/// `Main.cs:20798` (the item-tooltip box; `:20713` is the chat-status box):
/// `new Color(23, 25, 81, 255) * 0.925f`, the `DrawInvBG`
/// tooltip fill (`tooltip::TOOLTIP_BG` is private to that module). XNA's
/// `Color * float` stores each channel in a byte, so the multiply truncates
/// per channel (`23*0.925 -> 21`, `25 -> 23`, `81 -> 74`, `255 -> 235`); the
/// raw fractional product is not what the sprite batch sees.
const FAKE_TOOLTIP_BG: [f32; 4] = [21.0 / 255.0, 23.0 / 255.0, 74.0 / 255.0, 235.0 / 255.0];

/// `TooltipElement.DrawSelf`'s fake item (`UIWorldGenDebug.cs:41-56`) drawn the
/// way the C# renders it: `Main.DisplayAndGetFakeItem(StrongRed10)`
/// (`Main.cs:20423-20434`) with a name override and an
/// `ItemTooltip.FromHardcodedText` description, painted by
/// `Main.MouseText_DrawItemTooltip` (`Main.cs:20718-20843`). The name line uses
/// the StrongRed10 rarity colour (`item_name_color(TOOLTIP_ITEM_RARITY)`); each
/// description line is the vanilla hardcoded white. The live
/// `Main.ThickMouse`/`mouseTextColor` pulse is the front-end `UiPulse::default()`
/// stand-in (this driver is handed no live pulse — same as the sibling
/// front-end tooltips).
pub(crate) fn draw_fake_item_tooltip(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    mouse: Vec2,
    title: &str,
    desc: &str,
    screen: Vec2,
) {
    // `ItemTooltip.FromHardcodedText`: the name override plus the description's
    // newline-split lines. An empty description adds no blank row. Each line is
    // parsed into `[c/HEX:...]` snippets — the C# hands the hardcoded text to
    // `ChatManager.DrawColorCodedStringWithShadow` (`Main.cs:20839`), which
    // renders the description's `[c/FFA500:...]` (elements `:647`) in orange
    // rather than printing the markup.
    let name_color = super::tooltip::item_name_color_dyn(
        elements::TOOLTIP_ITEM_RARITY,
        0,
        &super::tooltip_lines2::TooltipWorld::STOCK,
    );
    let mut lines: Vec<Vec<(String, [f32; 4])>> = vec![vec![(title.to_string(), name_color)]];
    for line in desc.split('\n') {
        if line.is_empty() {
            continue;
        }
        let mut spans: Vec<(String, [f32; 4])> = Vec::new();
        for span in crate::chat::parse_message(line, [255, 255, 255]) {
            if span.text.is_empty() {
                continue;
            }
            spans.push((
                span.text,
                [
                    span.color[0] as f32 / 255.0,
                    span.color[1] as f32 / 255.0,
                    span.color[2] as f32 / 255.0,
                    1.0,
                ],
            ));
        }
        lines.push(spans);
    }
    let lh = super::text::line_height(lookups);
    let mut w = 0.0f32;
    for spans in &lines {
        // `ChatManager.GetStringSize` sums the tag-free snippet widths
        // (`ChatManager.cs:118-128`).
        let line_w: f32 = spans
            .iter()
            .map(|(text, _)| super::text::hud_text_width(r, lookups, text, 1.0))
            .sum();
        w = w.max(line_w);
    }
    let h = lh * lines.len() as f32;
    // `Main.MouseTextInner`: mouse +14, then `ThickMouse` +6/+6
    // (`Main.cs:20482-20493`); `MouseText_DrawItemTooltip` adds the box/text
    // layout (`:20774-20798`). The box is on (the setting defaults true,
    // `Main.cs:272`).
    let pulse = super::UiPulse::default();
    let thick = if pulse.thick_mouse { 6.0 } else { 0.0 };
    let (rect, tx, ty) =
        super::tooltip::item_tooltip_layout(mouse + Vec2::splat(thick), w, h, screen, true);
    if let Some(rect) = rect {
        super::tooltip::draw_inv_bg(r, lookups, rect, FAKE_TOOLTIP_BG);
    }
    let tint = pulse.text;
    let mut line_y = 0.0;
    for spans in &lines {
        let mut pen = tx;
        for (text, color) in spans {
            let line = [color[0] * tint, color[1] * tint, color[2] * tint, tint];
            // `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:333-344`)
            // at the interface `spread = 2`.
            for dir in [(-2.0f32, 0.0f32), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                hud_text(
                    r,
                    lookups,
                    pen + dir.0,
                    ty + line_y + dir.1,
                    1.0,
                    [0.0, 0.0, 0.0, tint],
                    text,
                );
            }
            pen += super::text::hud_text_run(r, lookups, pen, ty + line_y, 1.0, line, text);
        }
        line_y += lh;
    }
}

/// One pass icon (`AddIcon`'s `UIImage`, `:427-439`): the bestiary specs frame
/// the `Icon_Tags_Shadow` sheet; the item specs draw the item icon; the
/// image-frame specs resolve to a 0 px wide `Images/Tiles_3` entry and draw
/// nothing (C# `UIImage` width 0 shows no pixels — the port packs no
/// `Tiles_3` sheet). Missing sheets draw nothing.
fn draw_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    spec: IconSpec,
    row_origin: [f32; 2],
) {
    match spec {
        IconSpec::Bestiary(i) => {
            let Some(sheet) = lookups.ui_bestiary_tags_shadow else { return };
            let tex = [sheet.width as i32, sheet.height as i32];
            let rect = icon_rect(spec, tex);
            // `FromBestiaryIcon` frames 16×5 at (i % 16, i / 16) (`:185`).
            let cell_w = sheet.width / 16;
            let cell_h = sheet.height / 5;
            let sx = (i % 16) as u32 * cell_w;
            let sy = (i / 16) as u32 * cell_h;
            let uv = assets::uv_rect(&sheet, lookups.atlas_size, sx as i32, sy as i32, cell_w, cell_h);
            r.push_ui_sprite(
                [row_origin[0] + rect[0], row_origin[1] + rect[1]],
                [rect[2], rect[3]],
                uv,
                [1.0; 4],
            );
        }
        IconSpec::Item(i) => {
            // `FromItem` (`:191-209`): the item's own sheet at the 20 px fit.
            let Some((uv, w, h)) = lookups.item_icon(i as u16) else { return };
            let rect = icon_rect(spec, [w as i32, h as i32]);
            r.push_ui_sprite(
                [row_origin[0] + rect[0], row_origin[1] + rect[1]],
                [rect[2], rect[3]],
                uv,
                [1.0; 4],
            );
        }
        IconSpec::ImageFrame(_, _, _, _) => {
            // `FromImageFrame` (`:211-228`, `:321`/`:379`/`:392`/`:396`): the
            // four `Images/Tiles_3` rows frame an 18×810 region on the 810 px
            // sheet, so the 20 px fit truncates `Width = (int)(18 * 20/810)`
            // to 0 (`:225`; `worldgen_debug_elements.rs` pins `(0, 20)`). The
            // C# `UIImage` (`:427-439`) is then 0 px wide and shows no pixels
            // — draw nothing (the port packs no Tiles_3 sheet), never
            // substitute a `Bestiary(i)` cell (c23661-c23665).
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::seeds::{MicroSeedFlags, SeedFlags};

    fn feed() -> DebugFeed {
        feed_with(SeedFlags::none(), MicroSeedFlags::none())
    }

    fn feed_with(classic_flags: SeedFlags, micro_flags: MicroSeedFlags) -> DebugFeed {
        DebugFeed {
            steps: tr_core::worldgen::pipeline::executed_steps(micro_flags),
            current_step: String::new(),
            completed_steps: 0,
            micro_flags,
            classic_flags,
        }
    }

    /// c2634 — `UIPanel`'s default `BackgroundColor`/`BorderColor`
    /// (`UIPanel.cs:18-20`): `new Color(63, 82, 151) * 0.7f` truncates every
    /// channel (`[44, 57, 105, 178]`) and pure `Color.Black` — the scroll
    /// panel neither shifts blue→cyan nor uses the crafting border.
    #[test]
    fn c2634_the_scroll_panel_uses_the_uipanel_defaults() {
        let (bg, border) = default_panel_colors();
        assert_eq!(bg, color::tint([44, 57, 105, 178]));
        assert_eq!(border, color::tint([0, 0, 0, 255]));
    }

    /// c2637 — the fake-item tooltip fill (`Main.cs:20798`):
    /// `new Color(23, 25, 81, 255) * 0.925f` byte-truncates per channel
    /// (`[21, 23, 74, 235]`), the same fill as `tooltip::TOOLTIP_BG`.
    #[test]
    fn c2637_the_fake_tooltip_fill_truncates_per_channel() {
        assert_eq!(color::mul([23, 25, 81, 255], 0.925), [21, 23, 74, 235]);
        assert_eq!(FAKE_TOOLTIP_BG, color::tint([21, 23, 74, 235]));
    }

    /// c2635 — the pass-list rows are `Controller.Passes`
    /// (`UIWorldGenDebug.cs:1055-1065`), one per registered vanilla pass with
    /// the canonical `GenPassNameID` string (`:458`): port-only and split
    /// steps vanish, and registration-gated rows follow the world flags.
    #[test]
    fn c2635_the_rows_are_the_registered_canonical_passes() {
        let f = feed();
        let rows = pass_rows(&f);
        // A classic world registers the 106 unconditional AddPasses sites.
        assert_eq!(rows.len(), 106);
        let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        assert_eq!(names[0], "Terrain", "Terrain is the first AddPasses site");
        for (i, name) in names.iter().enumerate() {
            assert!(!names[..i].contains(name), "one row per pass ({name} duplicated)");
        }
        // Port-only and split step names are not rows.
        for port_only in [
            "terrain height map",
            "terrain fill",
            "plan biome spans",
            "constant lava layer",
            "hell forts",
            "seed finish",
            "world tail",
            "spike pits",
            "micro biomes",
        ] {
            assert!(
                !names.contains(&port_only),
                "'{port_only}' is not a GenPassNameID row"
            );
        }
        // Split vanilla passes collapse into their one canonical row.
        for pass in ["Terrain", "Shell Piles", "Micro Biomes"] {
            assert_eq!(names.iter().filter(|n| **n == pass).count(), 1, "{pass}");
        }
        assert_eq!(rows[0].first_step, 0);
        assert_eq!(rows[0].last_step, 1, "Terrain = height map + fill");
        // Gate-closed registrations are hidden on a classic world.
        assert!(names.contains(&"Jungle"));
        assert!(!names.contains(&"Skyblock"), "skyblockWorldGen false");
        assert!(!names.contains(&"Dual Dungeons Dither Snake"));
        // Skyblock world: the Skyblock slot registers, the classic Jungle
        // registration is closed, the dither snake needs !denyAllGeneration.
        let sky = feed_with(SeedFlags::from(SeedFlags::SKYBLOCK), MicroSeedFlags::none());
        let sky_rows = pass_rows(&sky);
        let sky_names: Vec<&str> = sky_rows.iter().map(|r| r.name).collect();
        assert_eq!(sky_rows.len(), 106);
        assert!(sky_names.contains(&"Skyblock"));
        assert!(!sky_names.contains(&"Jungle"));
        assert!(!sky_names.contains(&"Dual Dungeons Dither Snake"));
        // Dual-dungeons classic world registers the dither snake.
        let dual = feed_with(
            SeedFlags::none(),
            MicroSeedFlags::from_sum(MicroSeedFlags::DUAL_DUNGEONS),
        );
        let dual_names: Vec<&str> = pass_rows(&dual).iter().map(|r| r.name).collect();
        assert_eq!(dual_names.len(), 107);
        assert!(dual_names.contains(&"Dual Dungeons Dither Snake"));
    }

    /// The pass-state machine over the canonical rows: `IsRunning` maps the
    /// current executed step through `pass_name_id`; `HasCompleted` waits for
    /// the whole split pass; a disabled row shows Skipped once reached.
    #[test]
    fn the_pass_state_tracks_the_live_job() {
        let mut f = feed();
        let rows = pass_rows(&f);
        let terrain = rows[0];
        assert_eq!(terrain.name, "Terrain");
        // Before any step: nothing running, nothing completed.
        let s0 = pass_state(&terrain, &f, "");
        assert!(!s0.running && !s0.completed);
        // The first split step runs: the Terrain row is running.
        f.current_step = f.steps[0].name.to_string();
        let s0 = pass_state(&terrain, &f, "");
        assert!(s0.running, "CurrentPass == Pass (`:241`)");
        assert!(!s0.completed);
        // Between the two Terrain steps the pass is still running/incomplete.
        f.completed_steps = 1;
        f.current_step = f.steps[1].name.to_string();
        let s0 = pass_state(&terrain, &f, "");
        assert!(s0.running && !s0.completed, "split pass waits for its last step");
        // Both Terrain steps completed; the port-only `plan biome spans` step
        // runs no row and Terrain is completed.
        f.completed_steps = 2;
        f.current_step = f.steps[2].name.to_string();
        let s0 = pass_state(&terrain, &f, "");
        assert!(s0.completed && !s0.running, "port-only step runs no row");
        // The next registered row (Dunes) completes only after its prefix.
        let dunes = *rows.iter().find(|r| r.name == "Dunes").unwrap();
        assert!(!pass_state(&dunes, &f, "").completed);
        // The gate-closed Skyblock step ahead of Dunes is not registered on a
        // classic world (`WorldGen.cs:11539-11550`: `AddGenerationPass` sits
        // inside `if (skyblockWorldGen)`), so it appends no result: the
        // Terrain pair + the port-only spans planner are the first 3 results.
        f.completed_steps = 3;
        assert!(!pass_state(&dunes, &f, "").completed);
        f.completed_steps = 4; // Dunes itself ended
        assert!(pass_state(&dunes, &f, "").completed);
        // Disabled rows: special-seed pruned passes stay in the list and
        // report Skipped once the run reaches them (`:245-255`).
        let sky = feed_with(SeedFlags::from(SeedFlags::SKYBLOCK), MicroSeedFlags::none());
        let sky_rows = pass_rows(&sky);
        let dunes_sky = *sky_rows.iter().find(|r| r.name == "Dunes").unwrap();
        // Dunes is added unconditionally (`WorldGen.cs:11551`) and runs its
        // dungeon-setup prefix before its own `!Skyblock.denyAllGeneration`
        // gate (`:11553-11560`), so skyblock keeps it enabled (body-gated).
        assert!(dunes_sky.enabled, "skyblock keeps Dunes enabled (body gate)");
        let mut sky = sky;
        let before = pass_state(&dunes_sky, &sky, "");
        assert!(!before.completed && !before.skipped);
        // Skyblock: steps 0,1 (Terrain), 2 (plan spans), 3 (Skyblock) apply
        // before the Dunes step; Dunes itself is the fifth applied step.
        sky.completed_steps = 4;
        let reached = pass_state(&dunes_sky, &sky, "");
        assert!(reached.enabled && !reached.completed && !reached.skipped);
        sky.completed_steps = 5;
        let done = pass_state(&dunes_sky, &sky, "");
        assert!(done.enabled && done.completed && !done.skipped);
    }

    /// Every row resolves its icon through `GetPassIcon(pass.Name)`
    /// (`UIWorldGenDebug.cs:414-425`): the table keys are the canonical
    /// `GenPassNameID` strings, never the port display names.
    #[test]
    fn every_pass_row_resolves_a_canonical_icon() {
        let f = feed();
        // `GetPassIcon` keys on the `GenPassNameID` string (`:414-425`).
        assert_eq!(pass_icon("Terrain"), IconSpec::Bestiary(1));
        for row in pass_rows(&f) {
            assert!(
                worldgen_pass_icons::PASS_ICONS
                    .iter()
                    .any(|(name, _)| *name == row.name),
                "'{}' is not a GenPassNameID icon key",
                row.name
            );
            assert_eq!(pass_icon(row.name), worldgen_pass_icons::get_pass_icon(row.name));
        }
    }

    /// The search filter (`MatchesSearch`, `:1370-1377`): whitespace matches
    /// all, a substring narrows, case-insensitive, over `pass.Name`.
    #[test]
    fn the_search_filter_dims_non_matching_rows() {
        let f = feed();
        let terrain = *pass_rows(&f).iter().find(|r| r.name == "Terrain").unwrap();
        assert!(pass_state(&terrain, &f, "  ").matches_search);
        assert!(pass_state(&terrain, &f, " TERRAIN ").matches_search);
        assert!(!pass_state(&terrain, &f, "lava").matches_search);
    }

    /// c2633 — the `scrollPanel` geometry (`UIWorldGenDebug.cs:1011-1075`):
    /// the panel is 300 wide at `(area.x, area.y + 52)` with padding 4/8; the
    /// list (`Top 30`, `Width -20 + 100%`, `Height -30 + 100%`) and the
    /// right-aligned scrollbar (`Top 34`, `Height -38 + 100%`, `Left -1`) ride
    /// its inner rect.
    #[test]
    fn c2633_the_scroll_panel_geometry_rides_the_inner_rect() {
        let l = layout(Vec2::new(1600.0, 900.0));
        // controlListArea = (10, 30, 450, 840); scrollPanel Top = 50 + 2.
        assert_eq!(l.panel, [10.0, 82.0, 300.0, 788.0]);
        // inner = (14, 90, 292, 772).
        assert_eq!(l.list, [14.0, 120.0, 272.0, 742.0]);
        assert_eq!(l.scrollbar, [285.0, 124.0, 20.0, 734.0]);
    }

    /// The row geometry: 32 px tall, the content height sums the rows, the
    /// scroll clamps into `[0, content - view]`.
    #[test]
    fn the_row_geometry_and_scroll_clamp() {
        let f = feed();
        let rows = pass_rows(&f);
        let l = layout(Vec2::new(1600.0, 900.0));
        let ch = content_height(rows.len());
        assert_eq!(ch, rows.len() as f32 * 32.0);
        assert!(ch > l.list[3], "the full pass list scrolls");
        assert_eq!(crate::ui::char_select::clamp_scroll(99999.0, l.list[3], ch), ch - l.list[3]);
        assert_eq!(crate::ui::char_select::clamp_scroll(-5.0, l.list[3], ch), 0.0);
    }

    /// c23647-c23650 — a dualDungeons `Disable()`d row shows Disabled/Skipped
    /// only after the runner reaches it (`WorldGenerator.cs:451-454`,
    /// `:488-497`), while a skyblock body-pruned pass stays `GenPass.Enabled`
    /// (`WorldGen.cs:22691-22707`: only dualDungeons calls `Disable()`).
    #[test]
    fn c23649_disabled_rows_wait_for_the_runner_and_skyblock_rows_stay_enabled() {
        let mut dual = feed_with(
            SeedFlags::none(),
            MicroSeedFlags::from_sum(MicroSeedFlags::DUAL_DUNGEONS),
        );
        let rows = pass_rows(&dual);
        let shimmer = *rows.iter().find(|r| r.name == "Shimmer").unwrap();
        assert!(!shimmer.enabled, "dualDungeons Disable() (`WorldGen.cs:22702`)");
        // The applied pass before Shimmer ended: its Skipped result is not
        // recorded yet (C# `GenPassResults.Count > Index` is still false).
        dual.completed_steps = applied_through(&dual, shimmer.first_step);
        let before = pass_state(&shimmer, &dual, "");
        assert!(!before.completed && !before.skipped, "not reached yet");
        // The runner moves to the next applied step (folding the disabled
        // steps with no hook): the pass was reached, its result is Skipped.
        let after_idx = (shimmer.last_step + 1..dual.steps.len())
            .find(|&i| step_applies(&dual.steps[i], &dual))
            .expect("an applied step follows Shimmer");
        dual.current_step = dual.steps[after_idx].name.to_string();
        let reached = pass_state(&shimmer, &dual, "");
        assert!(reached.completed && reached.skipped, "reached: Skipped result");
        // Skyblock body-pruned rows stay Enabled and never report Skipped.
        let sky = feed_with(SeedFlags::from(SeedFlags::SKYBLOCK), MicroSeedFlags::none());
        let flowers = *pass_rows(&sky).iter().find(|r| r.name == "Flowers").unwrap();
        assert!(flowers.enabled, "skyblock gate is in the pass body");
        let mut sky_done = sky;
        sky_done.completed_steps = usize::MAX;
        assert!(!pass_state(&flowers, &sky_done, "").skipped, "never Skipped");
    }

    /// c23651/c23652 — the `UIWrappedSearchBar` slot (`UIWorldGenDebug.cs:
    /// 1026-1042`), the `UpdateFilter` row set (`:1379-1410`) and the click
    /// table (`UIWrappedSearchBar.cs:223-238`): the bar fills the 30 px slot
    /// above `GenPassList` (`inner.x - 2`, `inner.y - 2`, width 100%, height
    /// 28), the query filters rows through `MatchesSearch` (empty/whitespace
    /// keeps all), and the box/cancel cross split the press.
    #[test]
    fn c23652_the_search_bar_filters_rows_in_the_reserved_slot() {
        let l = layout(Vec2::new(1600.0, 900.0));
        // inner = (14, 90, 292, 772); searchBar Left -2, Top -2, 100%, 28.
        assert_eq!(l.search_bar, [12.0, 88.0, 292.0, 28.0]);
        // HideSearchButton: box Width (-3, 1) right-aligned, VAlign 0.5.
        assert_eq!(search_box_rect(l.search_bar), [15.0, 88.0, 289.0, 28.0]);
        // Cancel cross: HAlign 1, Left -2, VAlign 0.5, 24x24.
        assert_eq!(search_cancel_rect([15.0, 88.0, 289.0, 28.0]), [278.0, 90.0, 24.0, 24.0]);
        let f = feed();
        assert_eq!(visible_row_count(&f, ""), pass_rows(&f).len());
        assert_eq!(visible_row_count(&f, "  "), pass_rows(&f).len());
        assert_eq!(visible_row_count(&f, "terrain"), 1);
        assert_eq!(visible_row_count(&f, "zzz-no-such-pass"), 0);
        let screen = Vec2::new(1600.0, 900.0);
        let box = search_box_rect(l.search_bar);
        assert_eq!(
            click_at(screen, Vec2::new(box[0] + 20.0, box[1] + 14.0)),
            SearchClick::Search
        );
        let cancel = search_cancel_rect(box);
        assert_eq!(
            click_at(screen, Vec2::new(cancel[0] + 12.0, cancel[1] + 12.0)),
            SearchClick::Cancel
        );
        assert_eq!(click_at(screen, Vec2::new(800.0, 500.0)), SearchClick::None);
        assert!(search_box_hit(screen, Vec2::new(box[0] + 20.0, box[1] + 14.0)));
        assert!(!search_box_hit(screen, Vec2::new(cancel[0] + 12.0, cancel[1] + 12.0)));
    }
}