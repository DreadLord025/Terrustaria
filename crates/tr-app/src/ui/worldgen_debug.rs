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
//! a new `FrontScreen` variant — the pass-list surface (the rows, their state
//! colours, icons, titles). A08-0020 wires the row/snapshot click entry point
//! (`hit_at` / `left_click_at` / `right_click_at` + `OverlayState`): Alt+click
//! toggles the persisted highlight (`dev-worldgen.json`), Enable/Disable
//! (with Shift ranges) set `GenPass.Enabled` overrides on the live job, and
//! the snapshot button draw/hit-test is gated by the `Snapshots` slice. The
//! controller actions that need the resumable `GenerationRunner` + the
//! snapshot machinery (pause / step / reset / run-to-end / snapshot store,
//! `UIWorldGenDebug.cs:928-1013`) stay d86 scope; the abort rides the loading
//! screen's own Inventory trigger. The drunk-world `Main.rand` arms
//! (`UIGenProgressBar.cs:63-67`, `UIWorldLoad.cs:93-103`) stay deferred with
//! the RNG-order rule (ANALYSIS "The loading screen") — this driver draws
//! no RNG.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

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
    /// `GenPass.Enabled` overrides clicked on the overlay's pass rows
    /// (`UIWorldGenDebug.cs:690-713` → `WorldGenJob::set_pass_enabled`),
    /// `GenPassNameID` → enabled; empty until a row click toggles a pass
    /// (A08-0020).
    pub enabled_overrides: Vec<(String, bool)>,
}

impl DebugFeed {
    /// The clicked `GenPass.Enabled` override for `name`, `None` when the row
    /// keeps its seed-derived default (`pass_disabled_by_dual_dungeons`).
    pub(crate) fn pass_enabled_override(&self, name: &str) -> Option<bool> {
        self.enabled_overrides
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, enabled)| *enabled)
    }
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
    /// The scrollbar rect (`UIScrollbar`, `:1066-1072`: `Top = 34f`,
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

/// `SearchBox_OnRightClick` (`UIWrappedSearchBar.cs:231-238`): the box panel
/// subscribes `OnRightClick`; the cancel cross is a `UIImageButton` with only
/// `OnLeftClick`, so a right click there bubbles to the panel
/// (`UIElement.RightClick`, `UIElement.cs:492-502`) — the whole box rect
/// hits (A08-0418).
pub(crate) fn search_box_hit(screen: Vec2, mouse: Vec2) -> bool {
    let box_rect = search_box_rect(layout(screen).search_bar);
    in_rect(mouse, box_rect)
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
    // A08-0020: a row click's `Pass.Enable()`/`Pass.Disable()` override wins
    // over the dual-dungeons default, exactly like `apply_step` in the worker
    // (`pipeline.rs`, `UIWorldGenDebug.cs:690-713`).
    let disabled = match feed.pass_enabled_override(step.vanilla) {
        Some(enabled) => !enabled,
        None => tr_core::worldgen::pipeline::pass_disabled_by_dual_dungeons(
            step.vanilla,
            feed.micro_flags,
        ),
    };
    !disabled
        && !tr_core::worldgen::pipeline::pass_registration_gate_closed_for(
            step.vanilla,
            feed.micro_flags,
            feed.classic_flags,
        )
        && !tr_core::worldgen::pipeline::jungle_registration_gate_closed(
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
                enabled: feed.pass_enabled_override(step.vanilla).unwrap_or(
                    !tr_core::worldgen::pipeline::pass_disabled_by_dual_dungeons(
                        step.vanilla,
                        feed.micro_flags,
                    ),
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
/// later applied step ended). `IsHighlighted` is
/// `Config.Instance.HighlightedPassNames.Contains(Pass.Name)` (`:271`) — the
/// `dev-worldgen.json` set [`pass_state_with`] receives; the bare
/// [`pass_state`] keeps the empty set (no file loaded). `CurrentTargetPass`
/// (`:577`, `:597`) is the controller's `PauseAfterPass` — the read-only
/// driver has no pause target (d86 scope), so `is_target` stays false.
pub(crate) fn pass_state(row: &PassRow, feed: &DebugFeed, search: &str) -> PassState {
    pass_state_with(row, feed, search, None)
}

/// [`pass_state`] with the live `Config.HighlightedPassNames` set (Alt+click
/// toggles, `UIWorldGenDebug.cs:520-524`, `:715-726`): `PassState.highlighted`
/// is `set.contains(row.name)` (A08-0020).
pub(crate) fn pass_state_with(
    row: &PassRow,
    feed: &DebugFeed,
    search: &str,
    highlighted: Option<&HashSet<String>>,
) -> PassState {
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
        highlighted: highlighted.is_some_and(|set| set.contains(row.name)),
        is_target: false,
        matches_search: elements::matches_search(row.name, search),
    }
}

/// `OnUpdate`'s pass-list auto-scroll (`UIWorldGenDebug.cs:901-905`,
/// `EnsurePassVisible` `:1079-1094`): when the completed-pass count changes,
/// the row at that index (the next pass, `allPasses[GenPassResults.Count]`) is
/// scrolled into view if it is about to fall off the bottom of the scroll
/// panel and is visible under the search filter. `*last_pass_index` is the
/// `LassPassIndex` latch; returns the new `UIScrollbar.ViewPosition` clamped
/// by `SetView` (`UIScrollbar.cs:72-78`). `A08-0419`.
pub(crate) fn ensure_pass_visible(
    screen: Vec2,
    feed: &DebugFeed,
    search: &str,
    scroll: f32,
    last_pass_index: &mut usize,
) -> f32 {
    let rows = pass_rows(feed);
    // `GenPassResults.Count` — one result per completed pass row (disabled
    // rows append Skipped once the runner reaches them, `WorldGenerator.cs:
    // 451-454`, exactly `pass_state`'s `completed`).
    let count = rows
        .iter()
        .filter(|r| pass_state(*r, feed, "").completed)
        .count();
    if count == *last_pass_index {
        return scroll;
    }
    *last_pass_index = count;
    if count >= rows.len() {
        return scroll;
    }
    let row = &rows[count];
    // `searchVisible` is always true (`:767`); empty/whitespace matches all.
    if !search.is_empty() && !elements::matches_search(row.name, search) {
        return scroll;
    }
    let l = layout(screen);
    let height = l.panel[3]; // `scrollPanel.GetDimensions().Height` (`:1088`)
    // The row's `Top.Pixels`: its slot in the filtered `GenPassList`.
    let top = rows[..count]
        .iter()
        .filter(|r| elements::matches_search(r.name, search))
        .count() as f32
        * ROW_HEIGHT;
    if ROW_HEIGHT * 2.0 + top > scroll + height - 8.0 && top <= scroll + height - 8.0 {
        let visible = rows
            .iter()
            .filter(|r| elements::matches_search(r.name, search))
            .count();
        return super::char_select::clamp_scroll(
            top - (height - 8.0) + ROW_HEIGHT * 2.0,
            l.list[3],
            content_height(visible),
        );
    }
    scroll
}

/// `Dev-worldgen.json` — `UIWorldGenDebug.Config` (`UIWorldGenDebug.cs:59-85`):
/// `Path.Combine(Main.SavePath, "dev-worldgen.json")` (`:61`); `Main.SavePath` is
/// `Main.WorldPath`'s parent (`Main.cs:1993`, `tr_core::save::default_world_dir`).
pub(crate) fn dev_worldgen_config_path() -> Option<PathBuf> {
    Some(
        tr_core::save::default_world_dir()?
            .parent()?
            .join("dev-worldgen.json"),
    )
}

/// `Config.Load()` (`UIWorldGenDebug.cs:72-84`): reads
/// `HighlightedPassNames` from `dev-worldgen.json`; a missing or corrupt file
/// leaves the empty set (the C# swallows the exception at `:81-83`).
pub(crate) fn load_highlighted(path: &Path) -> HashSet<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashSet::new();
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return HashSet::new();
    };
    v.get("HighlightedPassNames")
        .and_then(|names| names.as_array())
        .map(|names| {
            names
                .iter()
                .filter_map(|n| n.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// `Config.Save()` (`UIWorldGenDebug.cs:67-70`): writes
/// `JsonConvert.SerializeObject((object)Instance)` — the single
/// `HighlightedPassNames` array. The names are sorted so the file bytes are
/// deterministic (the C# `HashSet` order is arbitrary too).
pub(crate) fn save_highlighted(path: &Path, names: &HashSet<String>) -> std::io::Result<()> {
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort();
    let json = serde_json::json!({ "HighlightedPassNames": sorted });
    std::fs::write(path, serde_json::to_string(&json).unwrap_or_else(|_| "{}".to_string()))
}

/// `RangePassClickEvent`'s action kind (`UIWorldGenDebug.cs:1144-1172`): the C#
/// compares `Item2.Method` of the two lambdas (`x => x.Enable()` `:527-531` vs
/// `x => x.Disable()` `:547-551`), so only clicks of the same kind range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RangeClickKind {
    Enable,
    Disable,
}

/// `_previousRangePassClickEvent` (`UIWorldGenDebug.cs:771`): the previous
/// range-click row (`GenPassElement` — its index in `pass_rows`/`Controller.
/// Passes`) and the delegate kind it carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RangeAnchor {
    pub row: usize,
    pub kind: RangeClickKind,
}

/// The overlay's interactive state — the `UIWorldGenDebug` instance fields that
/// outlive a frame: the on-disk highlight set (`Config.HighlightedPassNames`,
/// `UIWorldGenDebug.cs:65`, loaded by `Config.Load` in `OnActivate` `:1184`),
/// the `_previousRangePassClickEvent` anchor (`:771`) and the per-row
/// `SuppressPassRightClick` latch (`:235`). `Default` is a freshly opened
/// screen with no config file.
#[derive(Clone, Debug, Default)]
pub(crate) struct OverlayState {
    /// `Config.Instance.HighlightedPassNames` (`:65`) — `PassState.highlighted`
    /// reads it (`:271`).
    pub highlighted: HashSet<String>,
    /// `_previousRangePassClickEvent` (`:771`).
    pub range_anchor: Option<RangeAnchor>,
    /// `GenPassElement.SuppressPassRightClick` (`:235`) — the row whose next
    /// right click is swallowed after its snapshot icon deleted a snapshot
    /// (`:506-514`, `:541-544`).
    pub suppress_right_click: Option<usize>,
    /// `UIWorldGenDebug.LassPassIndex` (`:769`, `:901-905`): the completed
    /// pass count seen on the previous update — the `GenPassResults.Count !=
    /// LassPassIndex` trigger of `EnsurePassVisible` (A08-0419).
    pub last_pass_index: usize,
}

impl OverlayState {
    /// A fresh `UIWorldGenDebug` opened over the loading screen: `OnActivate`
    /// calls `Config.Load()` (`:1184`), so the highlight set comes from
    /// `dev-worldgen.json`.
    pub(crate) fn opened(path: Option<&Path>) -> OverlayState {
        OverlayState {
            highlighted: path.map(load_highlighted).unwrap_or_default(),
            ..Default::default()
        }
    }

    /// Persist the highlight set (`Config.Save`, `UIWorldGenDebug.cs:725`).
    pub(crate) fn save_highlights(&self, path: Option<&Path>) -> std::io::Result<()> {
        match path {
            Some(p) => save_highlighted(p, &self.highlighted),
            None => Ok(()),
        }
    }
}

/// The controller slice the per-row snapshot button reads
/// (`UIWorldGenDebug.cs:257`, `:472-514`, `:690-713`): `Controller.
/// GetSnapshot(pass)` per `GenPassNameID`, `Controller.LastCompletedPass ==
/// Pass` (`:492`), `Controller.CurrentPass != null` (`:496`) and `Controller.
/// Paused` (`:496`), plus the `ButtonBacking` texture size the button rect is
/// sized by (`UIImageButton.cs:31-32`). The read-only driver has no snapshot
/// store and no pause controller (d86 scope), so it passes `None`: with no
/// snapshot and no paused pass `snapshot_button_enabled` is false and the C#
/// icon is `NotVisible` (`:496`).
#[derive(Clone, Debug)]
pub(crate) struct Snapshots<'a> {
    /// `Controller.GetSnapshot(pass)`.
    pub by_pass: &'a std::collections::HashMap<&'static str, elements::SnapshotState>,
    /// `Controller.LastCompletedPass`'s pass name (`:492`, `:496`, `:664`).
    pub last_completed_pass: Option<&'static str>,
    /// `Controller.CurrentPass != null` (`:496`).
    pub current_pass_active: bool,
    /// `Controller.Paused` (`:496`).
    pub paused: bool,
    /// `Images/UI/ButtonBacking` size (`UIImageButton.cs:31-32`).
    pub backing_size: [i32; 2],
}

impl Snapshots<'_> {
    fn snapshot(&self, pass: &str) -> Option<elements::SnapshotState> {
        self.by_pass.get(pass).copied()
    }

    fn is_last_completed(&self, pass: &str) -> bool {
        self.last_completed_pass == Some(pass)
    }

    /// `SetButtonState(..., Enabled)` gate (`:496`, `:472-514`).
    fn button_enabled(&self, row: &PassRow) -> bool {
        elements::snapshot_button_enabled(
            row.enabled,
            self.snapshot(row.name),
            self.is_last_completed(row.name),
            self.current_pass_active,
            self.paused,
        )
    }
}

/// Which overlay element is under the pointer — `UIElement.GetElementAt`
/// (`UIElement.cs:330-358`) over `GenPassList` → `GenPassElement` → its
/// snapshot button child. The index is the row's position in [`pass_rows`]
/// (`GenPassElement.Index`, `UIWorldGenDebug.cs:239`), not the visible slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OverlayHit {
    None,
    Row(usize),
    Snapshot(usize),
}

/// `GenPassElement.GetInnerDimensions()`: the row rect minus the panel padding
/// (`SetPadding(2f)` `:445` with `PaddingLeft = 7f` `:1061`) — children (the
/// snapshot button, `:472`/`:515`) position inside it.
fn inner_rect(row: [f32; 4]) -> [f32; 4] {
    [
        row[0] + ROW_PADDING_LEFT,
        row[1] + 2.0,
        (row[2] - ROW_PADDING_LEFT - 2.0).max(0.0),
        (row[3] - 2.0 - 2.0).max(0.0),
    ]
}

/// The overlay's clamped scroll — the same `clamp_scroll` `draw` applies.
fn overlay_scroll(screen: Vec2, rows: &[PassRow], search: &str, scroll: f32) -> f32 {
    let l = layout(screen);
    let visible = rows
        .iter()
        .filter(|r| elements::matches_search(r.name, search))
        .count();
    super::char_select::clamp_scroll(scroll, l.list[3], content_height(visible))
}

/// The element under `mouse` (`GetElementAt`, `UIElement.cs:330-358`): a
/// parent only descends when it contains the point, so the list clip gates
/// every row ([`draw`]'s `is_hover`); the snapshot button is a child of the
/// row and wins over it when `snapshot_button_enabled` (otherwise it
/// `IgnoresMouseInteraction`, `:844`). `A08-0020`.
pub(crate) fn hit_at(
    screen: Vec2,
    mouse: Vec2,
    rows: &[PassRow],
    search: &str,
    scroll: f32,
    snapshots: Option<&Snapshots<'_>>,
) -> OverlayHit {
    let l = layout(screen);
    if !in_rect(mouse, l.list) {
        return OverlayHit::None;
    }
    let scroll = super::char_select::clamp_scroll(
        scroll,
        l.list[3],
        content_height(
            rows.iter()
                .filter(|r| elements::matches_search(r.name, search))
                .count(),
        ),
    );
    let mut slot = 0usize;
    for (i, row) in rows.iter().enumerate() {
        if !elements::matches_search(row.name, search) {
            continue;
        }
        let y = l.list[1] + slot as f32 * ROW_HEIGHT - scroll;
        slot += 1;
        if y + ROW_HEIGHT < l.list[1] || y > l.list[1] + l.list[3] {
            continue;
        }
        let rect = [l.list[0], y, l.list[2] - 4.0, ROW_HEIGHT];
        if !in_rect(mouse, rect) {
            continue;
        }
        if let Some(snaps) = snapshots {
            if snaps.button_enabled(row) {
                let btn = elements::snapshot_icon_rect(inner_rect(rect), snaps.backing_size);
                if in_rect(mouse, btn) {
                    return OverlayHit::Snapshot(i);
                }
            }
        }
        return OverlayHit::Row(i);
    }
    OverlayHit::None
}

/// What a left click on the overlay did (`UIWorldGenDebug.cs:472-538`). The
/// highlight toggle, the range anchor and the suppress latch are applied to
/// [`OverlayState`] here; the remaining arms are the controller actions the
/// read-only driver hands to its caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LeftClick {
    /// Nothing was hit, the space guard swallowed the click (`:518`), or the
    /// snapshot button's Alt arm ignored it (`:474`).
    None,
    /// Alt+click: `ToggleHighlight` (`:520-524`, `:715-726`). The set in
    /// [`OverlayState::highlighted`] changed; the caller runs `Config.Save`
    /// (`dev-worldgen.json`).
    Highlight {
        row: usize,
        pass: &'static str,
        highlighted: bool,
    },
    /// Disabled row: `RangePassClickEvent(x => x.Enable())` (`:525-531`).
    /// `rows` are the rows whose `Enable()` guard (`!HasCompleted` and the
    /// pass lock, `:690-700`) allowed the change — one row, or the Shift range
    /// (`:1144-1172`).
    Enable { rows: Vec<usize> },
    /// Enabled row: `Controller.TryRunToEndOfPass(pass, !PressingShift())`
    /// (`:533-536`).
    RunToEnd {
        row: usize,
        pass: &'static str,
        ignore_snapshots: bool,
    },
    /// Snapshot icon left click (`:472-485`): create / reset / ignore.
    Snapshot {
        row: usize,
        pass: &'static str,
        action: elements::SnapshotLeftClick,
    },
}

/// What a right click on the overlay did (`UIWorldGenDebug.cs:506-514`,
/// `:539-553`). The `OnRightClick` event bubbles from the snapshot button to
/// the row (`UIElement.RightClick`, `UIElement.cs:492-502`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RightClick {
    None,
    /// Row right click swallowed by the `SuppressPassRightClick` latch
    /// (`:541-544`); the latch is cleared.
    SuppressConsumed { row: usize },
    /// Enabled row: `RangePassClickEvent(x => x.Disable())` (`:545-551`), after
    /// the `Disable()` guard (`:702-713`).
    Disable {
        row: usize,
        pass: &'static str,
        rows: Vec<usize>,
    },
    /// Snapshot icon right click with a snapshot (`:506-514`): delete it, then
    /// set the row's `SuppressPassRightClick` — the bubbling row handler
    /// consumes the latch (`:541-544`), so the pass stays enabled.
    SnapshotDelete { row: usize, pass: &'static str },
}

/// `RangePassClickEvent`'s row set (`UIWorldGenDebug.cs:1144-1172`): when the
/// previous anchor has the same kind, points at another row and Shift is held,
/// the visible rows (`GenPassList` children after `UpdateFilter`) from the
/// anchor to `target` inclusive — walked in list order until both are seen,
/// so an anchor hidden by the search filter falls through to `target..end`,
/// exactly like the C# `foreach`. Otherwise just `target`. The anchor is
/// then stored as `(target, kind)`.
fn range_rows(
    rows: &[PassRow],
    search: &str,
    overlay: &mut OverlayState,
    target: usize,
    kind: RangeClickKind,
    shift: bool,
) -> Vec<usize> {
    let visible: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| elements::matches_search(r.name, search))
        .map(|(i, _)| i)
        .collect();
    let result = match overlay.range_anchor {
        Some(anchor) if anchor.kind == kind && anchor.row != target && shift => {
            let mut out = Vec::new();
            let mut num = 0;
            for &idx in &visible {
                if idx == anchor.row || idx == target {
                    num += 1;
                }
                if num > 0 {
                    out.push(idx);
                }
                if num == 2 {
                    break;
                }
            }
            out
        }
        _ => vec![target],
    };
    overlay.range_anchor = Some(RangeAnchor { row: target, kind });
    result
}

/// Left click at `mouse` over the overlay (`UIWorldGenDebug.cs:472-538`): the
/// row handler's `if (genPassElement == evt.Target && !spaceWasPressed)` is
/// [`elements::pass_left_click`] with `target_is_self = true` (the hit row is
/// the event target; a press on the snapshot button never reaches the row's
/// left handler because `evt.Target` is the child, `:518`). Alt+click toggles
/// the highlight (`:520-524`); a disabled row enables through the range click
/// (`:525-531`); an enabled row runs to the end of the pass with
/// `ignoreSnapshots = !shift` (`:533-536`). A snapshot hit runs the child's
/// `:472-485` (`snapshot_left_click`).
pub(crate) fn left_click_at(
    screen: Vec2,
    mouse: Vec2,
    feed: &DebugFeed,
    rows: &[PassRow],
    overlay: &mut OverlayState,
    snapshots: Option<&Snapshots<'_>>,
    search: &str,
    scroll: f32,
    space_pressed: bool,
    alt_pressed: bool,
    shift_pressed: bool,
) -> LeftClick {
    let scroll = overlay_scroll(screen, rows, search, scroll);
    match hit_at(screen, mouse, rows, search, scroll, snapshots) {
        OverlayHit::None => LeftClick::None,
        OverlayHit::Snapshot(i) => {
            let row = &rows[i];
            let snap = snapshots.and_then(|s| s.snapshot(row.name));
            LeftClick::Snapshot {
                row: i,
                pass: row.name,
                action: elements::snapshot_left_click(snap, alt_pressed),
            }
        }
        OverlayHit::Row(i) => {
            let row = &rows[i];
            let state = pass_state_with(row, feed, search, Some(&overlay.highlighted));
            match elements::pass_left_click(&state, true, space_pressed, alt_pressed, shift_pressed) {
                elements::PassLeftClick::Ignore => LeftClick::None,
                elements::PassLeftClick::ToggleHighlight => {
                    // `ToggleHighlight` (`:715-726`): `IsHighlighted` is the
                    // config set membership, so flip both the PassState bit
                    // (through the element helper) and the set.
                    let mut toggled = state;
                    let highlighted = elements::toggle_highlight(&mut toggled);
                    if highlighted {
                        overlay.highlighted.insert(row.name.to_string());
                    } else {
                        overlay.highlighted.remove(row.name);
                    }
                    LeftClick::Highlight {
                        row: i,
                        pass: row.name,
                        highlighted,
                    }
                }
                elements::PassLeftClick::Enable => {
                    let range =
                        range_rows(rows, search, overlay, i, RangeClickKind::Enable, shift_pressed);
                    // The `x => { x.Enable(); x.RefreshColors(); }` lambda
                    // (`:527-531`): `Enable` on every row in the range.
                    let enabled = range
                        .into_iter()
                        .filter(|&r| {
                            let mut st = pass_state_with(
                                &rows[r],
                                feed,
                                search,
                                Some(&overlay.highlighted),
                            );
                            elements::enable_pass(&mut st)
                        })
                        .collect();
                    LeftClick::Enable { rows: enabled }
                }
                elements::PassLeftClick::RunToEnd { ignore_snapshots } => LeftClick::RunToEnd {
                    row: i,
                    pass: row.name,
                    ignore_snapshots,
                },
            }
        }
    }
}

/// Right click at `mouse` over the overlay (`UIWorldGenDebug.cs:506-514`,
/// `:539-553`): the snapshot icon's handler first (a live snapshot is deleted,
/// `UserInterface.ActiveInstance.ClearPointers()` and the row's
/// `SuppressPassRightClick = true`), then the event bubbles to the row
/// (`UIElement.RightClick`): a set latch is consumed (`:541-544`), otherwise an
/// enabled pass disables through the range click (`:545-551`).
pub(crate) fn right_click_at(
    screen: Vec2,
    mouse: Vec2,
    feed: &DebugFeed,
    rows: &[PassRow],
    overlay: &mut OverlayState,
    snapshots: Option<&Snapshots<'_>>,
    search: &str,
    scroll: f32,
    shift_pressed: bool,
) -> RightClick {
    let scroll = overlay_scroll(screen, rows, search, scroll);
    let hit = hit_at(screen, mouse, rows, search, scroll, snapshots);
    let i = match hit {
        OverlayHit::None => return RightClick::None,
        OverlayHit::Row(i) | OverlayHit::Snapshot(i) => i,
    };
    let row = &rows[i];
    let mut deleted = false;
    if matches!(hit, OverlayHit::Snapshot(_)) {
        let snap = snapshots.and_then(|s| s.snapshot(row.name));
        if elements::snapshot_right_click(snap) {
            overlay.suppress_right_click = Some(i); // `:512`
            deleted = true;
        }
    }
    let state = pass_state_with(row, feed, search, Some(&overlay.highlighted));
    let suppress = overlay.suppress_right_click == Some(i);
    match elements::pass_right_click(&state, suppress) {
        elements::PassRightClick::ConsumeSuppress => {
            overlay.suppress_right_click = None;
            if deleted {
                RightClick::SnapshotDelete { row: i, pass: row.name }
            } else {
                RightClick::SuppressConsumed { row: i }
            }
        }
        elements::PassRightClick::Disable => {
            let range =
                range_rows(rows, search, overlay, i, RangeClickKind::Disable, shift_pressed);
            let disabled = range
                .into_iter()
                .filter(|&r| {
                    let mut st =
                        pass_state_with(&rows[r], feed, search, Some(&overlay.highlighted));
                    elements::disable_pass(&mut st)
                })
                .collect();
            RightClick::Disable {
                row: i,
                pass: row.name,
                rows: disabled,
            }
        }
        elements::PassRightClick::Ignore => {
            if deleted {
                RightClick::SnapshotDelete { row: i, pass: row.name }
            } else {
                RightClick::None
            }
        }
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
/// RNG-order rule). `overlay` carries the live `Config.HighlightedPassNames`
/// set (`PassState.highlighted`, `:271`) plus the click latches; `snapshots`
/// is the controller's snapshot slice (`:472-514`) — `None` in the read-only
/// driver (no snapshot store/pause controller, d86 scope). `pulse` is the
/// frame's live `UiPulse` (`Main.mouseTextColor`/`ThickMouse`, A08-0421) for
/// the hovered row's fake-item tooltip.
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    feed: &DebugFeed,
    overlay: &OverlayState,
    snapshots: Option<&Snapshots<'_>>,
    search: &str,
    scroll: f32,
    mouse: Vec2,
    shift_held: bool,
    scroll_drag: bool,
    handle_hover: &mut bool,
    pulse: super::UiPulse,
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
        let state = pass_state_with(pass_row, feed, search, Some(&overlay.highlighted));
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
        // `UIText.DrawSelf` (`UIText.cs:126-159`) draws the four ±1.5 px
        // shadow passes (`ChatManager.DrawColorCodedStringShadow`, spread
        // 1.5, shadow alpha = text alpha) before the colour pass (A08-0420).
        text::draw_border_string_faded(
            r,
            lookups,
            BorderFont::Ui,
            ix + 2.0,
            iy + 2.0 - 2.0 * 0.5,
            0.5,
            &text::BORDER_STRING_SHADOW,
            text_col,
            &i.to_string(),
        );
        text::draw_border_string_faded(
            r,
            lookups,
            BorderFont::Ui,
            ix + 32.0,
            iy + 4.0 - 2.0 * 1.0,
            1.0,
            &text::BORDER_STRING_SHADOW,
            text_col,
            pass_row.name,
        );

        // The snapshot button (`AddButton(...)`, `:472-515`): appended after
        // the texts, a `UIImageButtonWithExtraIcon` over `ButtonBacking` with
        // the `Camera_4`/`Camera_7` icon (`:486-505`). It only draws while
        // `SetButtonState` is `Enabled` (`:496`); `snapshots` is the
        // controller slice (A08-0020).
        if let Some(snaps) = snapshots {
            if snaps.button_enabled(pass_row) {
                draw_snapshot_icon(r, lookups, row, pass_row, snaps, mouse, l.list);
            }
        }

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
        draw_fake_item_tooltip(r, lookups, mouse, &title, &desc, screen, pulse);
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

/// The final draw colour of one fake-tooltip snippet (A08-0421): the base line
/// colour (title rarity or plain white) is scaled by `mouseTextColor/255` with
/// the raw pulse as alpha (`Main.cs:20802`), while a `[c/HEX:...]` snippet keeps
/// its own opaque colour (A = 255) untouched (`ColorTagHandler.cs:16`).
fn fake_tooltip_span_color(color: [f32; 4], opaque: bool, tint: f32) -> [f32; 4] {
    if opaque {
        [color[0], color[1], color[2], 1.0]
    } else {
        [color[0] * tint, color[1] * tint, color[2] * tint, tint]
    }
}

/// `TooltipElement.DrawSelf`'s fake item (`UIWorldGenDebug.cs:41-56`) drawn the
/// way the C# renders it: `Main.DisplayAndGetFakeItem(StrongRed10)`
/// (`Main.cs:20423-20434`) with a name override and an
/// `ItemTooltip.FromHardcodedText` description, painted by
/// `Main.MouseText_DrawItemTooltip` (`Main.cs:20718-20843`). The name line uses
/// the StrongRed10 rarity colour (`item_name_color(TOOLTIP_ITEM_RARITY)`); each
/// description line is the vanilla hardcoded white. `pulse` is the frame's live
/// `Main.mouseTextColor`/`ThickMouse` (`UiPulse`): the base line colour is
/// scaled by `mouseTextColor/255` with the raw pulse as alpha (`Main.cs:20802`),
/// while a `[c/HEX:...]` snippet keeps its own opaque colour
/// (`ColorTagHandler.cs:16`) — A08-0421.
pub(crate) fn draw_fake_item_tooltip(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    mouse: Vec2,
    title: &str,
    desc: &str,
    screen: Vec2,
    pulse: super::UiPulse,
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
    let mut lines: Vec<Vec<(String, [f32; 4], bool)>> =
        vec![vec![(title.to_string(), name_color, false)]];
    for line in desc.split('\n') {
        if line.is_empty() {
            continue;
        }
        let mut spans: Vec<(String, [f32; 4], bool)> = Vec::new();
        for span in crate::chat::parse_message(line, [255, 255, 255]) {
            if span.text.is_empty() {
                continue;
            }
            let opaque = span.has_opaque_color();
            spans.push((
                span.text,
                [
                    span.color[0] as f32 / 255.0,
                    span.color[1] as f32 / 255.0,
                    span.color[2] as f32 / 255.0,
                    1.0,
                ],
                opaque,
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
            .map(|(text, _, _)| super::text::hud_text_width(r, lookups, text, 1.0))
            .sum();
        w = w.max(line_w);
    }
    let h = lh * lines.len() as f32;
    // `Main.MouseTextInner`: mouse +14, then `ThickMouse` +6/+6
    // (`Main.cs:20482-20493`); `MouseText_DrawItemTooltip` adds the box/text
    // layout (`:20774-20798`). The box is on (the setting defaults true,
    // `Main.cs:272`).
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
        for (text, color, opaque) in spans {
            let line = fake_tooltip_span_color(*color, *opaque, tint);
            // `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:333-344`)
            // at the interface `spread = 2`; the shadow colour is the line
            // base colour times black (`ChatManager.cs:337`), so every snippet
            // shadows at the raw pulse alpha.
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

/// The per-row snapshot button (`UIWorldGenDebug.cs:472-515`): the
/// `UIImageButtonWithExtraIcon` base (`Images/UI/ButtonBacking`, `UIImageButton.
/// cs:50-51`: `White * (hover ? active : inactive)` with the `Enabled`
/// visibility pair 1 / 0.4, `:837-838`) and its `Camera_4`/`Camera_7` icon
/// (`snapshot_button_icon` `:488-495`) drawn inside the button rect via
/// `extra_icon_rect` (`:114-144`) and tinted `snapshot_icon_color`
/// (`PaleVioletRed` while outdated, `:497-504`) times the visibility pair
/// (`extra_icon_tint`, `:145`). `A08-0020`.
fn draw_snapshot_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    row: [f32; 4],
    pass_row: &PassRow,
    snaps: &Snapshots<'_>,
    mouse: Vec2,
    list: [f32; 4],
) {
    let snap = snaps.snapshot(pass_row.name);
    let last = snaps.is_last_completed(pass_row.name);
    let btn = elements::snapshot_icon_rect(inner_rect(row), snaps.backing_size);
    let hovered = in_rect(mouse, list) && in_rect(mouse, btn);
    // `SetButtonState(state, Enabled)` (`:837-838`, `:844`) — the only state
    // the button draws in (`:496`).
    let (active, inactive, _) = elements::set_button_state(true);
    if let Some(backing) = lookups.ui_button_backing.as_ref() {
        let visibility = if hovered { active } else { inactive };
        super::push_whole(
            r,
            lookups,
            backing,
            btn,
            color::tint(color::mul([255, 255, 255, 255], visibility)),
        );
    }
    // `snapshotIcon.OnUpdate` (`:486-505`): `Camera_4` with a snapshot,
    // `Camera_7` on the last completed pass without one.
    let icon = match elements::snapshot_button_icon(snap, last) {
        Some("Images/UI/Camera_4") => lookups.ui_camera_4.as_ref(),
        Some("Images/UI/Camera_7") => lookups.ui_camera_7.as_ref(),
        _ => None,
    };
    let Some(icon) = icon else { return };
    let dst = elements::extra_icon_rect(btn, None, [icon.width as i32, icon.height as i32]);
    let tint = elements::extra_icon_tint(
        elements::snapshot_icon_color(snap),
        hovered,
        active,
        inactive,
    );
    super::push_whole(
        r,
        lookups,
        icon,
        [dst[0] as f32, dst[1] as f32, dst[2] as f32, dst[3] as f32],
        color::tint(tint),
    );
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
            enabled_overrides: Vec::new(),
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
        let sb = search_box_rect(l.search_bar);
        assert_eq!(
            click_at(screen, Vec2::new(sb[0] + 20.0, sb[1] + 14.0)),
            SearchClick::Search
        );
        let cancel = search_cancel_rect(sb);
        assert_eq!(
            click_at(screen, Vec2::new(cancel[0] + 12.0, cancel[1] + 12.0)),
            SearchClick::Cancel
        );
        assert_eq!(click_at(screen, Vec2::new(800.0, 500.0)), SearchClick::None);
        assert!(search_box_hit(screen, Vec2::new(sb[0] + 20.0, sb[1] + 14.0)));
        // A08-0418: the cancel cross bubbles its right click to the box panel
        // (`UIElement.RightClick`, `UIElement.cs:492-502`), so it is part of
        // the right-click hit rect.
        assert!(search_box_hit(screen, Vec2::new(cancel[0] + 12.0, cancel[1] + 12.0)));
        assert!(!search_box_hit(screen, Vec2::new(800.0, 500.0)));
    }

    /// A08-0020 — `GenPassElement.OnLeftClick` / `OnRightClick`
    /// (`UIWorldGenDebug.cs:516-553`): Alt+click toggles the highlight (the
    /// `PassState.highlighted` bit feeds the row colours), the space guard
    /// swallows the click, a right click disables an enabled pass, and
    /// Shift+click ranges between the previous same-kind click and the new
    /// row (`RangePassClickEvent`, `:1144-1172`) while a Shift click of the
    /// other kind does not range (the `Item2.Method` compare).
    #[test]
    fn a08_0020_pass_row_clicks_dispatch_highlight_enable_disable_and_ranges() {
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen);
        let f = feed();
        let rows = pass_rows(&f);
        assert_eq!(rows[0].name, "Terrain");
        let mut overlay = OverlayState::default();

        // Row slot 0 sits at list.y = 120, 32 px tall: (100, 136) is its body.
        let row0 = Vec2::new(100.0, l.list[1] + 16.0);

        // Alt+click: ToggleHighlight (`:520-524`) → set bit + highlights feed.
        let click = left_click_at(
            screen, row0, &f, &rows, &mut overlay, None, "", 0.0, false, true, false,
        );
        assert_eq!(
            click,
            LeftClick::Highlight { row: 0, pass: "Terrain", highlighted: true }
        );
        assert!(overlay.highlighted.contains("Terrain"));
        assert!(
            pass_state_with(&rows[0], &f, "", Some(&overlay.highlighted)).highlighted,
            "PassState.highlighted reads the config set (`:271`)"
        );
        assert!(!pass_state(&rows[0], &f, "").highlighted, "bare pass_state = empty set");
        // Alt+click again toggles it off.
        let click = left_click_at(
            screen, row0, &f, &rows, &mut overlay, None, "", 0.0, false, true, false,
        );
        assert_eq!(
            click,
            LeftClick::Highlight { row: 0, pass: "Terrain", highlighted: false }
        );
        assert!(overlay.highlighted.is_empty());

        // The space guard (`!spaceWasPressed`, `:518`) swallows every row click.
        let click = left_click_at(
            screen, row0, &f, &rows, &mut overlay, None, "", 0.0, true, true, false,
        );
        assert_eq!(click, LeftClick::None);
        assert!(overlay.highlighted.is_empty());
        let click = left_click_at(
            screen, row0, &f, &rows, &mut overlay, None, "", 0.0, true, false, false,
        );
        assert_eq!(click, LeftClick::None);
        assert!(overlay.range_anchor.is_none(), "a swallowed click is no range anchor");

        // Left click on an enabled row: RunToEnd with ignoreSnapshots = !shift
        // (`:535`); shift only flips ignoreSnapshots, never the action.
        let click = left_click_at(
            screen, row0, &f, &rows, &mut overlay, None, "", 0.0, false, false, false,
        );
        assert_eq!(
            click,
            LeftClick::RunToEnd { row: 0, pass: "Terrain", ignore_snapshots: true }
        );
        let click = left_click_at(
            screen, row0, &f, &rows, &mut overlay, None, "", 0.0, false, false, true,
        );
        assert_eq!(
            click,
            LeftClick::RunToEnd { row: 0, pass: "Terrain", ignore_snapshots: false }
        );
        assert!(overlay.range_anchor.is_none(), "RunToEnd is not a RangePassClickEvent");

        // Right click: disabled-range event (`:545-551`) over enabled rows.
        let row_at = |slot: usize| Vec2::new(100.0, l.list[1] + slot as f32 * ROW_HEIGHT + 16.0);
        let click = right_click_at(
            screen, row_at(0), &f, &rows, &mut overlay, None, "", 0.0, false,
        );
        assert_eq!(
            click,
            RightClick::Disable { row: 0, pass: "Terrain", rows: vec![0] }
        );
        assert_eq!(
            overlay.range_anchor,
            Some(RangeAnchor { row: 0, kind: RangeClickKind::Disable })
        );
        // Shift+right-click row 3: rows 0..=3 are the range (inclusive).
        let click = right_click_at(
            screen, row_at(3), &f, &rows, &mut overlay, None, "", 0.0, true,
        );
        assert_eq!(
            click,
            RightClick::Disable { row: 3, pass: rows[3].name, rows: vec![0, 1, 2, 3] }
        );
        // Shift again from row 3 to row 5: rows 3..=5.
        let click = right_click_at(
            screen, row_at(5), &f, &rows, &mut overlay, None, "", 0.0, true,
        );
        assert_eq!(
            click,
            RightClick::Disable { row: 5, pass: rows[5].name, rows: vec![3, 4, 5] }
        );
        // Without Shift a right click is single-row and moves the anchor.
        let click = right_click_at(
            screen, row_at(7), &f, &rows, &mut overlay, None, "", 0.0, false,
        );
        assert_eq!(
            click,
            RightClick::Disable { row: 7, pass: rows[7].name, rows: vec![7] }
        );
        // Out-of-list clicks hit nothing.
        assert_eq!(
            right_click_at(
                screen,
                Vec2::new(800.0, 500.0),
                &f,
                &rows,
                &mut overlay,
                None,
                "",
                0.0,
                true
            ),
            RightClick::None
        );

        // Enable range on a dual-dungeons world (passes `Disable()`d by
        // `DisablePassesForSpecialSeeds`, `WorldGen.cs:22702`): click a
        // disabled row, then Shift+click another disabled row.
        let dual = feed_with(
            SeedFlags::none(),
            MicroSeedFlags::from_sum(MicroSeedFlags::DUAL_DUNGEONS),
        );
        let rows = pass_rows(&dual);
        let disabled: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.enabled)
            .map(|(i, _)| i)
            .collect();
        assert!(disabled.len() >= 2);
        let first = disabled[0];
        let second = *disabled
            .iter()
            .find(|&&i| i > first && i - first <= 20)
            .expect("two disabled passes within one visible window");
        let scroll = overlay_scroll(screen, &rows, "", first as f32 * ROW_HEIGHT - ROW_HEIGHT);
        let click_at_row = |idx: usize| {
            Vec2::new(
                l.list[0] + 20.0,
                l.list[1] + idx as f32 * ROW_HEIGHT - scroll + 16.0,
            )
        };
        let mut overlay = OverlayState::default();
        let click = left_click_at(
            screen,
            click_at_row(first),
            &dual,
            &rows,
            &mut overlay,
            None,
            "",
            scroll,
            false,
            false,
            false,
        );
        assert_eq!(click, LeftClick::Enable { rows: vec![first] });
        assert_eq!(
            overlay.range_anchor,
            Some(RangeAnchor { row: first, kind: RangeClickKind::Enable })
        );
        // A Shift left click on an ENABLED row is RunToEnd, not an enable
        // range, and never touches the anchor (C# doesn't call
        // RangePassClickEvent there, `:535`).
        let enabled_between = (first + 1..second)
            .find(|&i| rows[i].enabled)
            .unwrap_or_else(|| second + 1);
        if rows.get(enabled_between).is_some_and(|r| r.enabled) {
            let click = left_click_at(
                screen,
                click_at_row(enabled_between),
                &dual,
                &rows,
                &mut overlay,
                None,
                "",
                scroll,
                false,
                false,
                true,
            );
            assert!(matches!(click, LeftClick::RunToEnd { .. }));
            assert_eq!(
                overlay.range_anchor,
                Some(RangeAnchor { row: first, kind: RangeClickKind::Enable })
            );
        }
        // Shift+left-click the second disabled row: the whole range enables.
        let click = left_click_at(
            screen,
            click_at_row(second),
            &dual,
            &rows,
            &mut overlay,
            None,
            "",
            scroll,
            false,
            false,
            true,
        );
        assert_eq!(
            click,
            LeftClick::Enable { rows: (first..=second).collect() },
            "RangePassClickEvent applies Enable to every visible row in the range"
        );
        assert_eq!(
            overlay.range_anchor,
            Some(RangeAnchor { row: second, kind: RangeClickKind::Enable })
        );
        // A right click on a still-disabled row is Ignore (no Disable event,
        // anchor untouched).
        let click = right_click_at(
            screen,
            click_at_row(second),
            &dual,
            &rows,
            &mut overlay,
            None,
            "",
            scroll,
            false,
        );
        assert_eq!(click, RightClick::None);
        assert_eq!(
            overlay.range_anchor,
            Some(RangeAnchor { row: second, kind: RangeClickKind::Enable })
        );
    }

    /// A08-0020 — snapshot icon (`UIWorldGenDebug.cs:472-515`): hit-testing
    /// only when `snapshot_button_enabled` (`:496`), left create/reset/ignore
    /// (`:472-485`), right delete + `SuppressPassRightClick` consumed by the
    /// bubbling row handler (`:506-514`, `:541-544`), and the
    /// `dev-worldgen.json` highlight round trip (`Config.Load`/`Save`, `:59-85`).
    #[test]
    fn a08_0020_snapshot_button_clicks_and_highlight_config_round_trip() {
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen);
        let f = feed();
        let rows = pass_rows(&f);
        assert_eq!(rows[0].name, "Terrain");
        // Row 0 inner rect [21, 122, 259, 28]; snapshot button anchored at
        // the inner right edge - 28, top + 3 → [252, 125, 24, 24], centre
        // (264, 137).
        let btn_centre = Vec2::new(264.0, l.list[1] + 5.0 + 12.0);

        // No snapshot store: the C# `NotVisible` gate leaves the row itself
        // under the pointer.
        let mut overlay = OverlayState::default();
        assert_eq!(hit_at(screen, btn_centre, &rows, "", 0.0, None), OverlayHit::Row(0));

        // A live snapshot on row 0 enables the button (`SetButtonState` gate).
        let mut map = std::collections::HashMap::new();
        map.insert(rows[0].name, elements::SnapshotState { outdated: false });
        let snaps = Snapshots {
            by_pass: &map,
            last_completed_pass: None,
            current_pass_active: false,
            paused: false,
            backing_size: [24, 24],
        };
        assert_eq!(
            hit_at(screen, btn_centre, &rows, "", 0.0, Some(&snaps)),
            OverlayHit::Snapshot(0)
        );
        // A point in the row outside the button stays the row.
        assert_eq!(
            hit_at(screen, Vec2::new(100.0, l.list[1] + 16.0), &rows, "", 0.0, Some(&snaps)),
            OverlayHit::Row(0)
        );
        // Left click: Alt ignores, otherwise a non-outdated snapshot resets.
        let click = left_click_at(
            screen, btn_centre, &f, &rows, &mut overlay, Some(&snaps), "", 0.0, false, false,
            false,
        );
        assert_eq!(
            click,
            LeftClick::Snapshot {
                row: 0,
                pass: "Terrain",
                action: elements::SnapshotLeftClick::Reset,
            }
        );
        let click = left_click_at(
            screen, btn_centre, &f, &rows, &mut overlay, Some(&snaps), "", 0.0, false, true,
            false,
        );
        assert_eq!(
            click,
            LeftClick::Snapshot {
                row: 0,
                pass: "Terrain",
                action: elements::SnapshotLeftClick::Ignore,
            }
        );
        // Right click: the child deletes the snapshot, sets
        // SuppressPassRightClick, and the bubbling row handler consumes it —
        // the pass is NOT disabled and the latch is cleared.
        let click = right_click_at(
            screen, btn_centre, &f, &rows, &mut overlay, Some(&snaps), "", 0.0, false,
        );
        assert_eq!(
            click,
            RightClick::SnapshotDelete { row: 0, pass: "Terrain" }
        );
        assert_eq!(overlay.suppress_right_click, None);

        // Outdated snapshot: left click is inert, right click still deletes.
        let mut outdated = std::collections::HashMap::new();
        outdated.insert(rows[0].name, elements::SnapshotState { outdated: true });
        let snaps_old = Snapshots {
            by_pass: &outdated,
            last_completed_pass: None,
            current_pass_active: false,
            paused: false,
            backing_size: [24, 24],
        };
        let click = left_click_at(
            screen, btn_centre, &f, &rows, &mut overlay, Some(&snaps_old), "", 0.0, false, false,
            false,
        );
        assert_eq!(
            click,
            LeftClick::Snapshot {
                row: 0,
                pass: "Terrain",
                action: elements::SnapshotLeftClick::Ignore,
            }
        );
        assert_eq!(
            elements::snapshot_button_icon(Some(elements::SnapshotState { outdated: true }), false),
            Some("Images/UI/Camera_4")
        );
        assert_eq!(
            elements::snapshot_icon_color(Some(elements::SnapshotState { outdated: true })),
            [219, 112, 147, 255],
            "PaleVioletRed (`:499`)"
        );

        // No snapshot, last completed pass, generator paused with no current
        // pass: `Camera_7` button is Enabled. Right click has no snapshot to
        // delete, so the child no-ops and the bubbling row handler disables
        // the enabled pass (`:545-551`).
        let empty = std::collections::HashMap::new();
        let last_done = Snapshots {
            by_pass: &empty,
            last_completed_pass: Some(rows[0].name),
            current_pass_active: false,
            paused: true,
            backing_size: [24, 24],
        };
        assert_eq!(
            elements::snapshot_button_icon(None, true),
            Some("Images/UI/Camera_7")
        );
        assert_eq!(
            hit_at(screen, btn_centre, &rows, "", 0.0, Some(&last_done)),
            OverlayHit::Snapshot(0)
        );
        let click = left_click_at(
            screen, btn_centre, &f, &rows, &mut overlay, Some(&last_done), "", 0.0, false,
            false, false,
        );
        assert_eq!(
            click,
            LeftClick::Snapshot {
                row: 0,
                pass: "Terrain",
                action: elements::SnapshotLeftClick::Create,
            }
        );
        let click = right_click_at(
            screen, btn_centre, &f, &rows, &mut overlay, Some(&last_done), "", 0.0, false,
        );
        assert_eq!(
            click,
            RightClick::Disable { row: 0, pass: "Terrain", rows: vec![0] },
            "RightClick bubbles to the row when the button had no snapshot"
        );
        // Not paused: the same last-completed row hides the button
        // (`snapshot_button_enabled` false) — the click lands on the row.
        let not_paused = Snapshots { paused: false, ..last_done.clone() };
        assert_eq!(hit_at(screen, btn_centre, &rows, "", 0.0, Some(&not_paused)), OverlayHit::Row(0));

        // `dev-worldgen.json` round trip (`Config.Load`/`Save`).
        let path = std::env::temp_dir().join(format!("tr-a08-0020-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        // Missing file → empty set, no panic.
        let mut overlay = OverlayState::opened(Some(&path));
        assert!(overlay.highlighted.is_empty());
        let row0 = Vec2::new(100.0, l.list[1] + 16.0);
        let click = left_click_at(
            screen, row0, &f, &rows, &mut overlay, None, "", 0.0, false, true, false,
        );
        assert_eq!(
            click,
            LeftClick::Highlight { row: 0, pass: "Terrain", highlighted: true }
        );
        overlay.save_highlights(Some(&path)).expect("dev-worldgen.json written");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"HighlightedPassNames\""));
        assert!(text.contains("\"Terrain\""));
        let loaded = OverlayState::opened(Some(&path));
        assert!(loaded.highlighted.contains("Terrain"));
        assert!(!loaded.highlighted.contains("Dunes"));
        // Corrupt / non-JSON file → empty set (`try/catch` at `:74-83`).
        std::fs::write(&path, "{not json").unwrap();
        assert!(load_highlighted(&path).is_empty());
        // Hand-written file (Newtonsoft's `{"HighlightedPassNames":[...]}`).
        std::fs::write(&path, r#"{"HighlightedPassNames":["Dunes","Terrain"]}"#).unwrap();
        let set = load_highlighted(&path);
        assert!(set.contains("Dunes") && set.contains("Terrain"));
        let dunes = rows.iter().find(|r| r.name == "Dunes").unwrap();
        assert!(pass_state_with(dunes, &f, "", Some(&set)).highlighted);
        let _ = std::fs::remove_file(&path);
    }

    /// A08-0020 — the row-click `Pass.Enable()`/`Pass.Disable()` overrides
    /// (`UIWorldGenDebug.cs:690-713`) feed `PassRow.enabled` and `step_applies`
    /// (the worker's `apply_step` reads the same override through
    /// `WorkerHook::pass_enabled_override`, `pipeline.rs`).
    #[test]
    fn a08_0020_enabled_overrides_flip_rows_and_applied_steps() {
        let mut f = feed();
        let rows = pass_rows(&f);
        assert!(rows[0].enabled, "Terrain is enabled by default");
        assert!(step_applies(&f.steps[0], &f));
        // Disable Terrain: both split steps (`terrain height map` + `terrain
        // fill`) stop applying and the row turns disabled.
        f.enabled_overrides = vec![("Terrain".to_string(), false)];
        let rows = pass_rows(&f);
        assert!(!rows[0].enabled, "Pass.Disable() (`:708`)");
        assert!(!step_applies(&f.steps[0], &f));
        assert!(!step_applies(&f.steps[1], &f));
        assert!(step_applies(&f.steps[2], &f), "other passes keep applying");
        // Last override wins (re-enable).
        f.enabled_overrides.push(("Terrain".to_string(), true));
        assert!(pass_rows(&f)[0].enabled);
        assert!(step_applies(&f.steps[0], &f));

        // Dual dungeons: Shimmer is Disabled by special seeds; an Enable
        // override re-enables both the row and its step.
        let mut dual = feed_with(
            SeedFlags::none(),
            MicroSeedFlags::from_sum(MicroSeedFlags::DUAL_DUNGEONS),
        );
        let rows = pass_rows(&dual);
        let shimmer_idx = rows.iter().position(|r| r.name == "Shimmer").unwrap();
        let shimmer = rows[shimmer_idx];
        assert!(!shimmer.enabled);
        assert!(!step_applies(&dual.steps[shimmer.first_step], &dual));
        dual.enabled_overrides = vec![("Shimmer".to_string(), true)];
        let rows = pass_rows(&dual);
        assert!(rows[shimmer_idx].enabled, "Pass.Enable() (`:696`)");
        assert!(step_applies(&dual.steps[shimmer.first_step], &dual));
        // A disabled override on a default-enabled pass skips it as well.
        dual.enabled_overrides.push(("Dunes".to_string(), false));
        let rows = pass_rows(&dual);
        let dunes = *rows.iter().find(|r| r.name == "Dunes").unwrap();
        assert!(!dunes.enabled);
        assert!(!step_applies(&dual.steps[dunes.first_step], &dual));
    }

    /// A08-0419 — `OnUpdate`'s pass-list auto-scroll (`UIWorldGenDebug.cs:901-905`,
    /// `EnsurePassVisible` `:1079-1094`): a completed-count change scrolls the
    /// next row into view only when it is about to fall off the panel's bottom
    /// edge, clamps by `SetView`, and skips rows the search filter hides.
    #[test]
    fn a08_0419_ensure_pass_visible_scrolls_on_completed_count_change() {
        let screen = Vec2::new(1600.0, 900.0);
        let mut f = feed();
        let rows = pass_rows(&f);
        let mut last = 0usize;
        // No completed pass yet: the count has not changed, the scroll stays.
        assert_eq!(ensure_pass_visible(screen, &f, "", 120.0, &mut last), 120.0);
        assert_eq!(last, 0);
        // Complete rows 0..=23: the row at index 24 (`Top = 24 * 32 = 768`) is
        // within 8 px of the panel bottom (`height = 788` → `780`):
        // `32*2 + 768 > 0 + 780 && 768 <= 0 + 780` → `768 - 780 + 64 = 52`.
        f.completed_steps = applied_through(&f, rows[23].last_step);
        assert_eq!(ensure_pass_visible(screen, &f, "", 0.0, &mut last), 52.0);
        assert_eq!(last, 24);
        // Same completed count: nothing moves even if the user scrolled away.
        assert_eq!(ensure_pass_visible(screen, &f, "", 300.0, &mut last), 300.0);
        // A query that filters the row out leaves the scroll alone; the latch
        // still advances.
        let mut last_filtered = 0usize;
        assert_eq!(
            ensure_pass_visible(screen, &f, "zzz-no-such-pass", 0.0, &mut last_filtered),
            0.0
        );
        assert_eq!(last_filtered, 24);
        // All rows completed (`count == rows.len()`): the early return.
        f.completed_steps = usize::MAX;
        let mut last_done = 24usize;
        assert_eq!(ensure_pass_visible(screen, &f, "", 77.0, &mut last_done), 77.0);
        assert_eq!(last_done, rows.len());
    }

    /// A08-0421 — `Main.cs:20751,20802` + `ColorTagHandler.cs:16`: the
    /// fake-item tooltip reads the frame's live `UiPulse` (`mouseTextColor/255`)
    /// for the title and plain description runs, while `[c/HEX:...]` spans keep
    /// their own opaque colour unscaled; the draw no longer pins
    /// `UiPulse::default()` and the driver feeds `d.pulse`.
    #[test]
    fn a08_0421_fake_tooltip_pulses_base_spans_and_not_color_tags() {
        // mouseTextColor = 190, the pulse floor (`Main.cs:18496-18503`).
        let tint = 190.0 / 255.0;
        // Title (StrongRed10 rarity colour) and plain runs scale by the pulse.
        let name = [1.0, 0.2, 0.4, 1.0];
        assert_eq!(
            fake_tooltip_span_color(name, false, tint),
            [1.0 * tint, 0.2 * tint, 0.4 * tint, tint]
        );
        // The orange must-be-paused line (`UIWorldGenDebug.cs:643`).
        let spans =
            crate::chat::parse_message("[c/FFA500:Must be paused] plain", [255, 255, 255]);
        assert_eq!(spans.len(), 2);
        let tag = &spans[0];
        assert!(tag.has_opaque_color());
        let tag_color = [
            tag.color[0] as f32 / 255.0,
            tag.color[1] as f32 / 255.0,
            tag.color[2] as f32 / 255.0,
            1.0,
        ];
        assert_eq!(
            fake_tooltip_span_color(tag_color, tag.has_opaque_color(), tint),
            tag_color
        );
        let plain = [1.0, 1.0, 1.0, 1.0];
        assert_eq!(
            fake_tooltip_span_color(plain, spans[1].has_opaque_color(), tint),
            [tint, tint, tint, tint]
        );
        let src = include_str!("worldgen_debug.rs");
        let start = src
            .find("pub(crate) fn draw_fake_item_tooltip(")
            .expect("tooltip");
        let end = src[start..]
            .find("/// The per-row snapshot button")
            .expect("end")
            + start;
        let body = &src[start..end];
        assert!(body.contains("pulse: super::UiPulse,"));
        assert!(!body.contains("UiPulse::default()"));
        assert!(body.contains("span.has_opaque_color()"));
        let flow = include_str!("../app/flow.rs");
        let call = flow
            .find("ui::worldgen_debug::draw(")
            .expect("draw call");
        let call_end = flow[call..].find(");").expect("call end") + call;
        assert!(flow[call..call_end].contains("d.pulse,"));
    }
}