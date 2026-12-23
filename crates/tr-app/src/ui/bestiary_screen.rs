//! The bestiary screen's working-set state (W4-e23): the
//! `UIBestiaryTest` machine over the [`crate::bestiary_filter`] engine —
//! `UpdateBestiaryContents` (`UIBestiaryTest.cs:436-448`), the grid's page
//! offset (`UIBestiaryEntryGrid.FixBestiaryRange`/`OffsetLibraryByPages`),
//! the sort/filter option grids' open/close arms (`:398-462`) and the
//! wrapped search bar's contents wiring (`:104-113`, `:311-315`).
//!
//! The layout rects live in [`super::bestiary`] (`top_strip`/`middle_rect`/
//! `bestiary_space`/`info_page_rect`); the draw halves in
//! [`super::bestiary_screen_draw`]. This module is state + geometry +
//! clicks, no renderer — the witness tests run headless.

use glam::Vec2;

use tr_core::bestiary::WorldBestiary;

use crate::bestiary_filter::{self as bf, EntryFilterer, EntrySorter, SortStep, SORT_STEPS};
use crate::ui::search_bar::{SearchTheme, WrappedSearchBar};

use super::bestiary as layout;

/// Which option grid overlays the bestiary space — the C# appends one of
/// the two grids as a child of `_bestiarySpace` (`:401-415`); at most one
/// is attached at a time (each open arm removes both first).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OptionsGrid {
    #[default]
    None,
    Sorting,
    Filtering,
}

/// The UIElement under the pointer for the bestiary screen's
/// `UserInterface.HandleClick` machine (`UserInterface.cs:232-258`): the
/// press latches the element (`LastDown`) and the release fires
/// `OnLeftClick`/`OnRightClick` only when the pointer is still inside it.
/// The ids mirror the C# element identities the port's controls resolve to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BestiaryClick {
    /// `UIWrappedSearchBar._searchCancelButton` (`OnLeftClick`).
    SearchCancel,
    /// The magnifier button / box panel (`OnLeftClick`, `Click_SearchArea`).
    SearchArea,
    /// The sort / filter top-strip buttons (`OnLeftClick`).
    SortButton,
    FilterButton,
    /// `MakeButtonGoByOffset` page buttons (`OnLeftClick`).
    PageBack,
    PageForward,
    /// The option-grid panel itself (`Click_CloseSortingGrid`/`Click_CloseFilteringGrid`).
    CloseOptionsPanel,
    /// The box panel's `OnRightClick` (`SearchBox_OnRightClick:230-237`).
    SearchBox,
    /// An entry-grid card (`Click_SelectEntryButton`).
    Card(usize),
    /// A `GroupOptionButton` sort step (`OnLeftClick`, `ClickOption`).
    SortOption(usize),
    /// An available filter button (`OnLeftClick`, `ClickOption`).
    FilterOption(usize),
    /// An unavailable (`-2`) filter button: `LeftMouseDown` ticks sound 12,
    /// but it carries no `OnLeftClick` handler (`UIBestiaryFilteringOptionsGrid.
    /// cs:119-147`).
    UnavailableFilter,
}

/// The `UIBestiaryTest` state the port keeps on `App` — the working set,
/// the page offset, the option-grid latch and the search bar. The C#
/// rebuilds `_workingSetEntries` on every `UpdateBestiaryContents`; the
/// port stores the filtered+sorted roster indices and recomputes them at
/// the same sites (open, search change, option click, grid close).
#[derive(Clone, Debug)]
pub struct BestiaryUi {
    /// `_filterer` (`UIBestiaryTest.cs:31`).
    pub filterer: EntryFilterer,
    /// `_sorter` (`:33`).
    pub sorter: EntrySorter,
    /// `_workingSetEntries` (`:27`) — indices into `ENTRIES`, filtered then
    /// sorted (`FilterEntries`/`SortEntries`, `:314-333`).
    pub working: Vec<usize>,
    /// `_entryGrid._atEntryIndex` (`UIBestiaryEntryGrid.cs:15`) — the page
    /// start into `working`.
    pub at: usize,
    /// The attached option grid (`_sortingGrid.Parent != null` /
    /// `_filteringGrid.Parent != null`, `:396`/`:408`).
    pub options: OptionsGrid,
    /// `_sortingGrid._currentSelected` (`UIBestiarySortingOptionsGrid.cs:18`)
    /// — set to the post-fallback value (`_currentSelected = num`, `:109`):
    /// a re-click of the selected step sets it to `_defaultStepIndex` 0, so
    /// the next click of the same button selects it again.
    pub sort_selected: i32,
    /// The wrapped search bar (`:103-112`) — the Blue theme, the
    /// `UI.PlayerNameSlot` placeholder (`UIWrappedSearchBar.cs:80`).
    pub search: WrappedSearchBar,
    /// The filter-availability snapshot `UIBestiaryFilteringOptionsGrid.
    /// UpdateAvailability` computes (`UIBestiaryFilteringOptionsGrid.cs:80-150`)
    /// and only refreshes from `UpdateBestiaryContents` (`UIBestiaryTest.cs:438`):
    /// available filters get `OptionValue = i` + `OnLeftClick += ClickOption`
    /// (`:94-105`), unavailable ones a `-2` button with no handler (`:119-147`).
    /// The draw and the click test must read this snapshot, not the live
    /// tracker (c2419).
    pub filter_available: [bool; bf::FILTER_COUNT],
    /// Whether `OnOpenPage` has built the working set for the current open
    /// (the env-driven `TR_BESTIARY` open and any future open path rebuild
    /// through the frame gate; the click-open calls `on_open` directly).
    pub opened: bool,
    /// The screen size the working set was last built for. `UIBestiaryTest.
    /// Recalculate` → `FillBestiarySpaceWithEntries` re-clamps the page (and
    /// deselects) whenever the layout changes, so the open frame compares
    /// against this and re-runs the resize arm on a layout change (K6-19);
    /// that arm does NOT rebuild the working set or the filter snapshot
    /// (c2417).
    pub last_screen: Option<Vec2>,
    /// The info-page scrollbar's `ViewPosition`
    /// (`UIBestiaryEntryInfoPage._scrollbar`, `UIScrollbar.cs:17`) — the
    /// wheel's `UpdateScrollbar` (`:59-65`) and the thumb drag write it;
    /// the draw clamps it through `SetView` (`UIScrollbar.cs:72-78`).
    /// W4-e23 remainder (the scrollbar thumb).
    pub info_scroll: f32,
    /// The thumb drag's `_dragYOffset` (`UIScrollbar.cs:27`) — `Some` while
    /// `_isDragging` (`:23`), cleared on the left release (`:145-149`).
    pub info_scroll_drag: Option<f32>,
    /// The screen's hover-sound latches (W4-e23 remainder 4) — the
    /// per-hover `PlaySound(12)` edges the immediate draw did not tick
    /// (`GroupOptionButton.DrawSelf:212-223`, `UIImageButton.MouseOver:61`).
    pub hover_sounds: super::bestiary_hover::BestiaryHoverSounds,
    /// The active world's `Main.expertMode` (K6-13r): Expert AND Master
    /// worlds read true. The EoW/Pirate stat adjustments and the `ByStat`
    /// sorts read it through `bestiary_stats`/`working_set`.
    pub expert: bool,
    /// The active world's `Main.Difficulty` (`Main.cs:2901-2927`: Journey
    /// 0.5 / Classic 1 / Expert 2 / Master 3, +1 for getGoodWorld). The stat
    /// card's `ScaleStats_ByDifficulty` curves (`NPC.cs:18215-18224`) key on
    /// it — Expert ×2 HP / ×2 damage, Master ×3, Journey ×0.5.
    pub difficulty: f32,
    /// The active world's `WorldGen.crimson` (the live `World.crimson`
    /// field): `BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement.
    /// cs:22-28` picks the crimson underground-desert provider when the world
    /// is crimson, the corrupt one otherwise (the Desert Djinn 533 / Tomb
    /// Crawler 529 portrait backdrops, `a11-best-07-1`).
    pub crimson: bool,
    /// `Main.hardMode` (the `NPC.ScaleStats_ForExpertHardmode` gate,
    /// `NPC.cs:18195`): the stat card's Expert+hardmode bump.
    pub hard_mode: bool,
    /// `NPC.downedPlantBoss` (the bump's `num2` 80→100, `NPC.cs:18589-18593`).
    pub downed_plant_boss: bool,
    /// `Main.getGoodWorld` (`SeedFlags::FOR_THE_WORTHY`): the twin-boss
    /// `ScaleStats` arms (`NPC.cs:18232-18261`/`:18561-18575`).
    pub get_good_world: bool,
    /// The live active NPCs' `type` ids — `NPC.AnyNPCs(type)`
    /// (`NPC.cs:91133-91143`), read by the getGoodWorld tweaks.
    pub live_npcs: Vec<i32>,
    /// `Main.netMode` (`NPC.GetActivePlayerCount`, `NPC.cs:18540-18555`):
    /// 0 singleplayer, 1 client, 2 host.
    pub net_mode: i32,
    /// The `(active, ghost)` player slots `NPC.GetActivePlayerCount` sweeps
    /// for the Expert+ player-count boss scaling: the local player (when
    /// loaded) plus the remote mirrors.
    pub player_slots: Vec<(bool, bool)>,
    /// The live world snapshot the drop-row `ShouldShowItem` /
    /// `CanShowItemDropInUI` gate reads (`ItemDropBestiaryInfoElement.cs:31-46`).
    pub drop_world: bf::DropUiWorld,
    /// `InputPointerCache.LastDown` for the left button (`UserInterface.cs:19`):
    /// the element the press latched; the release dispatches its
    /// `OnLeftClick` only while the pointer is still inside it (`:247-256`).
    pub click_left: Option<BestiaryClick>,
    /// `InputPointerCache.LastDown` for the right button (`:19`, `:82-89`).
    pub click_right: Option<BestiaryClick>,
}

impl Default for BestiaryUi {
    fn default() -> Self {
        Self {
            filterer: EntryFilterer::default(),
            sorter: EntrySorter::default(),
            working: Vec::new(),
            at: 0,
            options: OptionsGrid::None,
            sort_selected: -1, // `:18`
            search: WrappedSearchBar::new(&crate::lang::text("UI.PlayerNameSlot"), SearchTheme::Blue),
            filter_available: [false; bf::FILTER_COUNT],
            opened: false,
            last_screen: None,
            info_scroll: 0.0,
            info_scroll_drag: None,
            hover_sounds: super::bestiary_hover::BestiaryHoverSounds::default(),
            expert: false,
            difficulty: 1.0,
            crimson: false,
            hard_mode: false,
            downed_plant_boss: false,
            get_good_world: false,
            live_npcs: Vec::new(),
            net_mode: 0,
            player_slots: Vec::new(),
            drop_world: bf::DropUiWorld::default(),
            click_left: None,
            click_right: None,
        }
    }
}

impl BestiaryUi {
    /// The live stat-card scaling inputs (`NPC.ScaleStats`): the world flags
    /// the open screen snapshots on `App::bestiary_open_latch`.
    pub fn stats_scaling(&self) -> layout::StatsScaling<'_> {
        layout::StatsScaling {
            difficulty: self.difficulty,
            hard_mode: self.hard_mode,
            downed_plant_boss: self.downed_plant_boss,
            get_good_world: self.get_good_world,
            live_npcs: &self.live_npcs,
            drop_world: self.drop_world,
        }
    }

    /// `UpdateBestiaryContents` (`UIBestiaryTest.cs:436-448`): the
    /// availability refresh + label texts ride the draw; the state half is
    /// filter → sort → fill. `FillBestiarySpaceWithEntries` (`:338-346`)
    /// deselects the entry button (the caller clears
    /// `App::bestiary_selected` — the port keeps the selection on App) and
    /// re-clamps the page (`UIBestiaryEntryGrid.FillBestiarySpaceWithEntries:37-42`
    /// runs `FixBestiaryRange(0, capacity)`).
    pub fn update_contents(&mut self, tracker: &WorldBestiary, screen: Vec2) {
        // `UpdateBestiaryContents` (`UIBestiaryTest.cs:436-448`) runs
        // `_filteringGrid.UpdateAvailability()` first; that pass snapshots
        // every filter's availability once (`UIBestiaryFilteringOptionsGrid.
        // cs:80-150`) and removes every unavailable filter from `ActiveFilters`
        // (`:118-120`) — K6-21. The draw and the click hit-test read the
        // snapshot (c2419), not the live tracker.
        for i in 0..bf::FILTER_COUNT {
            self.filter_available[i] = bf::filter_available(i, tracker);
        }
        let available = self.filter_available;
        self.filterer.active.retain(|&i| available.get(i).copied().unwrap_or(false));
        self.filterer.drop_world = self.drop_world;
        self.working = bf::working_set_with_scaling(
            tracker,
            &self.filterer,
            &self.sorter,
            bf::SortScaling {
                difficulty: self.difficulty,
                hard_mode: self.hard_mode,
                get_good_world: self.get_good_world,
                downed_plant_boss: self.downed_plant_boss,
                net_mode: self.net_mode,
            },
            &self.live_npcs,
            &self.player_slots,
        );
        let capacity = grid_capacity(screen);
        self.at = layout::fix_grid_range(self.at, 0, capacity, self.working.len());
        // The refill recreates every card button (`UIBestiaryEntryGrid.cs:37-71`),
        // so the new hovered card fires a fresh `MouseOver`/sound 12 even when
        // the pointer did not move (K6-25).
        self.hover_sounds.card_slot = None;
        // `UpdateAvailability` (`UIBestiaryFilteringOptionsGrid.cs:83-85`) removes
        // every filter button (`_filterButtons.Clear()`) and builds brand-new
        // `GroupOptionButton`s, so each `_soundedHover` is false again and the
        // rebuilt grid re-fires sound 12 under a stationary pointer
        // (a11-bhov-01-2). The sort grid is built once, so `sort_sounded` stays.
        for b in self.hover_sounds.filter_sounded.iter_mut() {
            *b = false;
        }
        // `FillInfoForEntry` rebuilds the info page's rows the same way, so the
        // drop-row latch re-arms too (`UIBestiaryInfoItemLine.MouseOver`).
        self.hover_sounds.info_row = None;
    }

    /// `OnOpenPage` (`:63-66`): the open rebuilds the contents.
    pub fn on_open(&mut self, tracker: &WorldBestiary, screen: Vec2) {
        self.opened = true;
        self.last_screen = Some(screen);
        self.click_left = None;
        self.click_right = None;
        self.update_contents(tracker, screen);
    }

    /// `UIBestiaryTest.Recalculate` (`:353-357`) → `base.Recalculate()` +
    /// `FillBestiarySpaceWithEntries` (`:338-346`) → `FixBestiaryRange(0,
    /// capacity)` + `DeselectEntryButton`: a window resize re-clamps the page
    /// and clears the selection (K6-19). It does NOT call
    /// `UpdateBestiaryContents` (`:436-448`): `_filteringGrid.
    /// UpdateAvailability` is not re-run, the working set stays, and the
    /// filter-grid/info-row `_soundedHover` latches are not reset (c2417).
    /// Only the grid's card buttons are rebuilt, so only `card_slot` re-arms
    /// (`UIBestiaryEntryGrid.FillBestiarySpaceWithEntries:37-71`, K6-25).
    /// Returns `true` when the layout changed (the caller deselects).
    pub fn on_resize(&mut self, tracker: &WorldBestiary, screen: Vec2) -> bool {
        let _ = tracker; // `UpdateBestiaryContents` is NOT re-run on resize (c2417)
        if !self.opened || self.last_screen == Some(screen) {
            return false;
        }
        self.last_screen = Some(screen);
        let capacity = grid_capacity(screen);
        self.at = layout::fix_grid_range(self.at, 0, capacity, self.working.len());
        self.hover_sounds.card_slot = None;
        true
    }

    /// The filter-availability snapshot from the last `UpdateBestiaryContents`
    /// (`UIBestiaryFilteringOptionsGrid.UpdateAvailability`, `:80-150`).
    pub fn filter_available(&self, i: usize) -> bool {
        self.filter_available.get(i).copied().unwrap_or(false)
    }

    /// `OnSearchContentsChanged` (`:311-315`): the filterer takes the raw
    /// payload, then the contents rebuild.
    pub fn on_search_changed(&mut self, contents: &str, tracker: &WorldBestiary, screen: Vec2) {
        self.filterer.set_search(contents);
        self.update_contents(tracker, screen);
    }

    /// `MakeButtonGoByOffset`/`OffsetLibraryByPages`
    /// (`UIBestiaryEntryGrid.cs:97-109`) → `OffsetLibrary` (`:111-116`) →
    /// `FixBestiaryRange` (`:118-125`) +
    /// `UIBestiaryEntryGrid.FillBestiarySpaceWithEntries` (`:37-71`): ±1 page.
    /// That fill only recreates the card buttons (a fresh `MouseOver` under a
    /// stationary pointer, K6-25); it does NOT deselect the entry button or
    /// reset the info scroll. The C# `DeselectEntryButton` lives in
    /// `UIBestiaryTest.FillBestiarySpaceWithEntries` (`UIBestiaryTest.cs:338-346`,
    /// call at `:342`), reached from `UpdateBestiaryContents` (`:436-443`) /
    /// `Recalculate` (`:353-356`), never from `OffsetLibraryByPages` — a page
    /// turn keeps the selected entry and the info-page scroll (c2418: the
    /// Back/Forward click arms in `app/clicks.rs` just call `page`, no
    /// deselect).
    pub fn page(&mut self, pages: i64, screen: Vec2) {
        let capacity = grid_capacity(screen);
        self.at =
            layout::offset_library_by_pages(self.at, pages, capacity, self.working.len());
        // `UIBestiaryEntryGrid.FillBestiarySpaceWithEntries` recreates the
        // card buttons (a fresh `MouseOver` under a stationary pointer,
        // K6-25); it does not touch the selection.
        self.hover_sounds.card_slot = None;
    }

    /// `TryMovingPages` (`UIBestiaryTest.cs:855-858`) — the gamepad/wheel
    /// page step: `_entryGrid.OffsetLibraryByPages(direction)`, the same
    /// offset arm (no deselect / no scroll reset).
    pub fn try_moving_pages(&mut self, direction: i64, screen: Vec2) {
        self.page(direction, screen);
    }

    /// `OpenOrCloseSortingOptions` (`:398-408`): attached → close (which
    /// rebuilds the contents, `CloseSortingGrid:458-462`); else attach,
    /// removing the filtering grid first.
    pub fn toggle_sorting(&mut self, tracker: &WorldBestiary, screen: Vec2) {
        if self.options == OptionsGrid::Sorting {
            self.options = OptionsGrid::None;
            self.update_contents(tracker, screen); // `CloseSortingGrid`
        } else {
            self.options = OptionsGrid::Sorting;
        }
    }

    /// `OpenOrCloseFilteringGrid` (`:410-420`) + `CloseFilteringGrid`
    /// (`:430-434`).
    pub fn toggle_filtering(&mut self, tracker: &WorldBestiary, screen: Vec2) {
        if self.options == OptionsGrid::Filtering {
            self.options = OptionsGrid::None;
            self.update_contents(tracker, screen);
        } else {
            self.options = OptionsGrid::Filtering;
        }
    }

    /// `Click_CloseSortingGrid`/`Click_CloseFilteringGrid` (`:450-456`,
    /// `:422-428`): a click whose TARGET is the grid panel itself (not an
    /// option button) closes it. The caller resolves the target.
    pub fn close_options_on_panel_click(&mut self, tracker: &WorldBestiary, screen: Vec2) {
        if self.options != OptionsGrid::None {
            self.options = OptionsGrid::None;
            self.update_contents(tracker, screen);
        }
    }

    /// `UIBestiarySortingOptionsGrid.ClickOption` (`:89-115`): the re-click
    /// fallback (`sort_click_option`), then `SetPrioritizedStepIndex` +
    /// `OnClickingOption` → `UpdateBestiaryContents` (`:150`).
    pub fn click_sort_option(&mut self, step_index: i32, tracker: &WorldBestiary, screen: Vec2) {
        let num = layout::sort_click_option(step_index, self.sort_selected, 0);
        self.sort_selected = num;
        self.sorter.set_prioritized(num as usize);
        self.update_contents(tracker, screen);
    }

    /// `UIBestiaryFilteringOptionsGrid.ClickOption` (`:226-235`):
    /// `ToggleFilter` + `OnClickingOption` → `UpdateBestiaryContents`
    /// (`:153`). The selection colours re-derive from `filterer.is_active`.
    pub fn click_filter_option(&mut self, filter_index: usize, tracker: &WorldBestiary, screen: Vec2) {
        self.filterer.toggle(filter_index);
        self.update_contents(tracker, screen);
    }

    /// The working-set entry under a grid slot, or `None` past the page's
    /// end (`FillBestiarySpaceWithEntries`' `num2 >= list.Count` break,
    /// `UIBestiaryEntryGrid.cs:57-60`).
    pub fn entry_at_slot(&self, slot: usize) -> Option<usize> {
        self.working.get(self.at + slot).copied()
    }

    /// `GetRangeText` (`UIBestiaryEntryGrid.cs:88-95`) over the working set.
    pub fn range_text(&self, screen: Vec2) -> String {
        layout::grid_range_text(self.at, grid_capacity(screen), self.working.len())
    }
}

/// `GetEntriesToShow`'s capacity over the bestiary space
/// (`UIBestiaryEntryGrid.cs:79-85`).
pub fn grid_capacity(screen: Vec2) -> usize {
    let panel = layout::panel_rect(screen);
    let space = layout::bestiary_space(&panel);
    let (cols, rows) = layout::grid_metrics(&space);
    cols * rows
}

// --- the top strip's button geometry (UIBestiaryTest.cs:220-300) ---------------

/// The Back/Forward page buttons (`AddBackAndForwardButtons`, `:222-236`):
/// the 28x28 `Button_Back` at the strip's left edge, `Button_Forward` at
/// `Left = back.Width + 1`. Both `SetVisibility(1, 1)` — full White hovered
/// or not, the `Button_Border` frame over the base on hover
/// (`UIImageButton.cs:48-56`).
pub fn page_buttons_rects(screen: Vec2) -> ([f32; 4], [f32; 4]) {
    let strip = layout::top_strip(&layout::panel_rect(screen));
    let back = [strip[0], strip[1], 28.0, 28.0];
    let forward = [strip[0] + 28.0 + 1.0, strip[1], 28.0, 28.0];
    (back, forward)
}

/// The range panel (`:237-254`): `Left = 28 + 1 + 28 + 3 = 60`,
/// `Width 135`, `Height (0, 1)`, `VAlign 0.5`, bg/border `(35, 40, 83)`,
/// padding 0; the range `UIText` centres in it at scale 0.8.
pub fn range_panel_rect(screen: Vec2) -> [f32; 4] {
    let strip = layout::top_strip(&layout::panel_rect(screen));
    let h = strip[3];
    [strip[0] + 60.0, strip[1] + (strip[3] - h) * 0.5, 135.0, h]
}

/// The filter/sort toggle buttons (`AddSortAndFilterButtons`, `:257-300`):
/// both 114x28, `HAlign 1`; the filtering button's
/// `Left = -infoW - 17 = -247`, the sorting button's
/// `Left = -infoW - 114 - 3 - 17 = -364` (`num = 17`, `:259`).
pub fn sort_filter_buttons_rects(screen: Vec2) -> (/*sort*/ [f32; 4], /*filter*/ [f32; 4]) {
    let strip = layout::top_strip(&layout::panel_rect(screen));
    let right = strip[0] + strip[2];
    let filter = [right - 247.0 - 114.0, strip[1], 114.0, 28.0];
    let sort = [right - 364.0 - 114.0, strip[1], 114.0, 28.0];
    (sort, filter)
}

/// The buttons' label `UIText` position (`:270-277`/`:290-297`):
/// `Left 34`, `Top 2`, `VAlign 0.5`, `TextOriginX/Y 0`, scale 0.8 — the
/// text's top sits at `button.y + 2 + (28 - textH) / 2`.
pub fn button_label_pos(button: [f32; 4], text_h: f32) -> [f32; 2] {
    // `UIText.DrawSelf` lifts the inner position by `2*textScale`
    // (`UIText.cs:126-139`, K6-16).
    [
        button[0] + 34.0,
        button[1] + 2.0 + (button[3] - text_h) * 0.5 - 2.0 * 0.8,
    ]
}

/// The wrapped search bar (`:103-112`): `Width = infoW = 230`, `HAlign 1`
/// in the top strip, 24 px tall (`UIWrappedSearchBar.cs:81`).
pub fn search_bar_rect(screen: Vec2) -> [f32; 4] {
    let strip = layout::top_strip(&layout::panel_rect(screen));
    [strip[0] + strip[2] - 230.0, strip[1], 230.0, 24.0]
}

/// The search bar's three pieces (`UIWrappedSearchBar.AddSearchBar`,
/// `:95-150`): the 22x22 magnifier at the left (`VAlign 0.5`), the box
/// panel `Width (-22 - 3, 1)` right-aligned, the 24x24 cancel button
/// inside the box at `HAlign 1`, `Left -2`, `VAlign 0.5`.
pub fn search_pieces(bar: [f32; 4]) -> (/*button*/ [f32; 4], /*box*/ [f32; 4], /*cancel*/ [f32; 4]) {
    let button = [bar[0], bar[1] + (bar[3] - 22.0) * 0.5, 22.0, 22.0];
    let box_w = bar[2] - 22.0 - 3.0;
    let bx = bar[0] + bar[2] - box_w;
    let panel = [bx, bar[1], box_w, bar[3]];
    let cancel = [
        bx + box_w - 24.0 - 2.0,
        bar[1] + (bar[3] - 24.0) * 0.5,
        24.0,
        24.0,
    ];
    (button, panel, cancel)
}

// --- the option grids' geometry -------------------------------------------------

/// The sorting grid's container (`UIBestiarySortingOptionsGrid.BuildGrid`,
/// `:49-57`): 126 wide, `visibleCount * 28 + 8` tall, `HAlign 1`,
/// `Left -118` inside the bestiary space — the container's right edge sits
/// 118 px left of the space's right edge (over the grid, beside the info
/// page).
pub fn sort_grid_rect(screen: Vec2) -> [f32; 4] {
    let space = layout::bestiary_space(&layout::panel_rect(screen));
    let visible = SORT_STEPS.iter().filter(|s| !bf::step_hidden(**s)).count();
    let size = layout::sort_grid_container_size(visible);
    [
        space[0] + space[2] - 118.0 - size[0],
        space[1],
        size[0],
        size[1],
    ]
}

/// The visible sort steps in registration order — the button rows'
/// `OptionValue`s are the STEP indices (`BuildGrid:63-81` keeps `j`).
pub fn visible_sort_steps() -> Vec<usize> {
    SORT_STEPS
        .iter()
        .enumerate()
        .filter(|(_, s)| !bf::step_hidden(**s))
        .map(|(i, _)| i)
        .collect()
}

/// The filtering grid's container (`UIBestiaryFilteringOptionsGrid.
/// BuildContainer`, `:43-59`): `perRow * 34 + 10` wide, `rows * 34 + 10`
/// tall, `HAlign 1`, `VAlign 0`, `Left/Top 0` — flush with the space's
/// top-right corner.
pub fn filter_grid_rect(screen: Vec2) -> [f32; 4] {
    let space = layout::bestiary_space(&layout::panel_rect(screen));
    let size = layout::filter_grid_container_size(bf::FILTER_COUNT);
    [space[0] + space[2] - size[0], space[1], size[0], size[1]]
}

/// Filter button `i`'s rect inside the filtering container
/// (`UpdateAvailability:95-103`): 32x32 at the shared lattice.
pub fn filter_button_rect(screen: Vec2, i: usize) -> [f32; 4] {
    let container = filter_grid_rect(screen);
    let tl = layout::filter_button_top_left(i);
    [container[0] + tl[0], container[1] + tl[1], 32.0, 32.0]
}

/// The option grid's own inner container — the 126-wide sorting panel or the
/// 12-per-row filtering panel. Both grids are full-bestiary-space `UIPanel`s
/// with this container as a child (`UIBestiarySortingOptionsGrid.cs:49-61`,
/// `UIBestiaryFilteringOptionsGrid.cs:43-59`).
pub fn options_container_rect(screen: Vec2, options: OptionsGrid) -> Option<[f32; 4]> {
    match options {
        OptionsGrid::None => None,
        OptionsGrid::Sorting => Some(sort_grid_rect(screen)),
        OptionsGrid::Filtering => Some(filter_grid_rect(screen)),
    }
}

/// A press on the option grid's CONTAINER — the option-button checks run
/// first, so this resolves the container's own padding. The C# `GetElementAt`
/// targets the container itself there, which has no click handler — the press
/// is swallowed and nothing happens (`Click_CloseSortingGrid`'s
/// `evt.Target == this._sortingGrid` fails, `UIBestiaryTest.cs:450-456`). K6-6.
pub fn options_container_hit(screen: Vec2, mouse: Vec2, options: OptionsGrid) -> bool {
    options_container_rect(screen, options).is_some_and(|c| super::in_rect(mouse, c))
}

/// The option-grid panel click target — a press anywhere in the bestiary
/// space OUTSIDE the container resolves to the full-space grid panel itself,
/// whose `OnLeftClick` closes it (`Click_CloseSortingGrid`/`Click_CloseFilteringGrid`,
/// `UIBestiaryTest.cs:422-428`/`:450-456`). This includes the entry cards: the
/// grid is appended on top of the space, so a card is unreachable while it is
/// open. K6-6.
pub fn options_panel_hit(screen: Vec2, mouse: Vec2, options: OptionsGrid) -> bool {
    let Some(container) = options_container_rect(screen, options) else {
        return false;
    };
    let space = layout::bestiary_space(&layout::panel_rect(screen));
    super::in_rect(mouse, space) && !super::in_rect(mouse, container)
}

/// The sort step under the cursor, as its STEP index (`ClickOption`'s
/// `OptionValue`, `UIBestiarySortingOptionsGrid.cs:91`).
pub fn sort_step_at(screen: Vec2, mouse: Vec2) -> Option<usize> {
    let container = sort_grid_rect(screen);
    visible_sort_steps().into_iter().enumerate().find_map(|(n, step)| {
        super::in_rect(mouse, layout::sort_button_rect(container, n)).then_some(step)
    })
}

/// The filter under the cursor, as its `AvailableFilters` index, read from
/// the last `UpdateAvailability` snapshot (`ui.filter_available`, c2419);
/// only AVAILABLE filters carry a click handler (`UpdateAvailability:94-105`
/// — the unavailable `-2` buttons never append `ClickOption`, `:119-147`).
///
/// `app/clicks.rs` calls this snapshot helper for filter clicks (c2419).
pub fn filter_at_cursor_cached(screen: Vec2, mouse: Vec2, ui: &BestiaryUi) -> Option<usize> {
    (0..bf::FILTER_COUNT).find(|&i| {
        super::in_rect(mouse, filter_button_rect(screen, i)) && ui.filter_available(i)
    })
}

/// ANY filter button under the cursor (available or the unavailable `-2`
/// cells, `UIBestiaryFilteringOptionsGrid.cs:94-147`): both are live
/// `GroupOptionButton`s whose `LeftMouseDown` plays sound 12
/// (`GroupOptionButton.cs:253-257`) — only the available ones carry
/// `OnLeftClick += ClickOption`. c0600/c0601.
pub fn filter_button_at(screen: Vec2, mouse: Vec2) -> Option<usize> {
    (0..bf::FILTER_COUNT).find(|&i| super::in_rect(mouse, filter_button_rect(screen, i)))
}

/// The filter under the cursor, as its `AvailableFilters` index, tested
/// against the LIVE tracker. NOTE (c2419): the C# `UpdateAvailability`
/// (`UIBestiaryFilteringOptionsGrid.cs:80-150`, called only from
/// `UpdateBestiaryContents`, `UIBestiaryTest.cs:438`) decides availability
/// from the snapshot — production uses [`filter_at_cursor_cached`] (as
/// `app/clicks.rs` does); this live variant is kept as a test oracle only.
#[cfg(test)]
pub fn filter_at_cursor(screen: Vec2, mouse: Vec2, tracker: &WorldBestiary) -> Option<usize> {
    (0..bf::FILTER_COUNT).find(|&i| {
        super::in_rect(mouse, filter_button_rect(screen, i)) && bf::filter_available(i, tracker)
    })
}

/// The `SortStep` enum row for a step index (the label reads).
pub fn step_of(index: usize) -> SortStep {
    SORT_STEPS[index]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bestiary::ENTRIES;

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    /// One test's localization load — the manager is process-global and
    /// idempotent for the same culture (`lang::init`), the test_lock keeps
    /// the culture-switching tests from racing these reads.
    fn lang_ready() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        guard
    }

    #[test]
    fn the_top_strip_lays_out_the_six_controls() {
        let _lang = lang_ready();
        // At 1280x720 the panel is [190, 180, 900, 500]; the inner panel
        // loses 90 px height, the (12, 8) padding puts the strip at
        // (202, 188) 876 wide.
        let panel = layout::panel_rect(SCREEN);
        let strip = layout::top_strip(&panel);
        assert_eq!(strip, [202.0, 188.0, 876.0, 24.0]);
        let (back, forward) = page_buttons_rects(SCREEN);
        assert_eq!(back, [202.0, 188.0, 28.0, 28.0]);
        assert_eq!(forward, [231.0, 188.0, 28.0, 28.0]);
        assert_eq!(range_panel_rect(SCREEN), [262.0, 188.0, 135.0, 24.0]);
        // The sort/filter buttons ride HAlign 1 with the -364/-247 offsets.
        let (sort, filter) = sort_filter_buttons_rects(SCREEN);
        assert_eq!(filter, [717.0, 188.0, 114.0, 28.0]);
        assert_eq!(sort, [600.0, 188.0, 114.0, 28.0]);
        // The search bar fills the info page's 230 px at the right edge.
        assert_eq!(search_bar_rect(SCREEN), [848.0, 188.0, 230.0, 24.0]);
        let (button, box_rect, cancel) = search_pieces(search_bar_rect(SCREEN));
        assert_eq!(button, [848.0, 189.0, 22.0, 22.0]);
        assert_eq!(box_rect, [873.0, 188.0, 205.0, 24.0]);
        assert_eq!(cancel, [1052.0, 188.0, 24.0, 24.0]);
    }

    #[test]
    fn the_grid_pages_instead_of_growing() {
        let _lang = lang_ready();
        // The bestiary space at 1280x720: inner panel h = 500 - 90 = 410,
        // minus the (8, 8) padding = 394; middle h = 394 - 50 = 344,
        // space h = 340, w = 876 - 242 = 634 -> 8 cols x 4 rows = 32/page.
        let panel = layout::panel_rect(SCREEN);
        let space = layout::bestiary_space(&panel);
        assert_eq!(space[2], 634.0);
        assert_eq!(space[3], 340.0);
        let (cols, rows) = layout::grid_metrics(&space);
        assert_eq!((cols, rows), (8, 4));
        assert_eq!(grid_capacity(SCREEN), 32);
        // 241 entries page: the last page starts at 241 - 32 = 209.
        let mut ui = BestiaryUi::default();
        let tracker = WorldBestiary::new();
        ui.on_open(&tracker, SCREEN);
        assert_eq!(ui.working.len(), ENTRIES.len());
        assert_eq!(ui.at, 0);
        ui.page(100, SCREEN);
        assert_eq!(ui.at, ENTRIES.len() - 32);
        ui.page(-1000, SCREEN);
        assert_eq!(ui.at, 0);
        // The range text reads the working set.
        assert_eq!(ui.range_text(SCREEN), format!("1-32 ({})", ENTRIES.len()));
    }

    #[test]
    fn the_resize_reclamps_the_page_and_only_once() {
        // `UIBestiaryTest.Recalculate` (`:353-357`) → `FillBestiarySpaceWithEntries`
        // → `FixBestiaryRange(0, capacity)` on every layout change (K6-19).
        let mut ui = BestiaryUi::default();
        let tracker = WorldBestiary::new();
        ui.on_open(&tracker, SCREEN);
        ui.page(1000, SCREEN);
        let at_end = ui.at;
        assert!(at_end > 0);
        // c2417 — Recalculate does NOT run UpdateBestiaryContents: the
        // filter snapshot/active prune, the working set and the filter/info
        // hover latches must survive the resize; only the card buttons are
        // rebuilt (`card_slot` re-arms).
        ui.filterer.active.push(1); // Boss unavailable in a fresh world
        ui.filterer.set_search("zombie");
        let working_before = ui.working.clone();
        ui.hover_sounds.filter_sounded = vec![true; bf::FILTER_COUNT];
        ui.hover_sounds.info_row = Some(3);
        ui.hover_sounds.card_slot = Some(5);
        // A smaller screen has a smaller capacity, so the page start must come
        // back to the new last page.
        let small = Vec2::new(900.0, 600.0);
        let new_cap = grid_capacity(small);
        assert!(ui.on_resize(&tracker, small));
        assert_eq!(ui.at, layout::fix_grid_range(at_end, 0, new_cap, ui.working.len()));
        assert_eq!(ui.working, working_before, "resize keeps the working set");
        assert!(ui.filterer.is_active(1), "resize does not prune ActiveFilters");
        assert!(ui.hover_sounds.filter_sounded.iter().all(|&b| b));
        assert_eq!(ui.hover_sounds.info_row, Some(3));
        assert_eq!(ui.hover_sounds.card_slot, None, "the card buttons rebuild");
        // The same size is a no-op (no per-frame rebuild/deselect).
        assert!(!ui.on_resize(&tracker, small));
    }

    #[test]
    fn the_filter_availability_is_the_update_contents_snapshot() {
        // c2419 — `UpdateAvailability` runs only from `UpdateBestiaryContents`
        // (`UIBestiaryTest.cs:438`; `UIBestiaryFilteringOptionsGrid.cs:80-150`):
        // the available list is a snapshot, not a live tracker test.
        let _lang = lang_ready();
        let mut ui = BestiaryUi::default();
        let mut tracker = WorldBestiary::new();
        ui.on_open(&tracker, SCREEN);
        assert!(ui.filter_available(0), "forced unlock filter (ForcedDisplay=true)");
        assert!(!ui.filter_available(1), "Boss unavailable in a fresh world");
        let f1 = filter_button_rect(SCREEN, 1);
        let f1_center = Vec2::new(f1[0] + 16.0, f1[1] + 16.0);
        assert_eq!(filter_at_cursor_cached(SCREEN, f1_center, &ui), None);
        // A new kill makes Boss available LIVE, but the snapshot only changes
        // on the next UpdateBestiaryContents (open/search/option/close
        // are the rebuild sites; update_contents is the model).
        let eoc = ENTRIES.iter().find(|e| e.net_id == 4).expect("the EoC entry");
        tracker.kills.register_kill(eoc.credit_id);
        assert!(bf::filter_available(1, &tracker), "live tracker now says available");
        assert!(!ui.filter_available(1), "snapshot is stale until UpdateBestiaryContents");
        assert_eq!(filter_at_cursor_cached(SCREEN, f1_center, &ui), None);
        ui.update_contents(&tracker, SCREEN);
        assert!(ui.filter_available(1));
        assert_eq!(filter_at_cursor_cached(SCREEN, f1_center, &ui), Some(1));
    }

    #[test]
    fn the_unavailable_filters_are_pruned_from_the_active_set() {
        // `UpdateAvailability` removes an unavailable filter from
        // `ActiveFilters` on every contents rebuild (K6-21).
        let mut ui = BestiaryUi::default();
        let tracker = WorldBestiary::new();
        ui.on_open(&tracker, SCREEN);
        // Boss is unavailable in a fresh world (nothing known).
        ui.filterer.active.push(1);
        ui.update_contents(&tracker, SCREEN);
        assert!(!ui.filterer.is_active(1));
        assert!(!ui.filter_available(1));
        // The forced unlock filter survives (and is in the snapshot).
        ui.filterer.active.push(0);
        ui.update_contents(&tracker, SCREEN);
        assert!(ui.filterer.is_active(0));
        assert!(ui.filter_available(0));
    }

    #[test]
    fn the_option_grids_are_mutually_exclusive_and_close_rebuilds() {
        let _lang = lang_ready();
        let mut ui = BestiaryUi::default();
        let mut tracker = WorldBestiary::new();
        // The Boss filter is unavailable in a fresh world and the C#
        // `UpdateAvailability` prunes such filters (K6-21), so make one boss
        // known first (the port's click path only reaches available filters).
        let eoc = ENTRIES.iter().find(|e| e.net_id == 4).expect("the EoC entry");
        tracker.kills.register_kill(eoc.credit_id);
        ui.on_open(&tracker, SCREEN);
        ui.toggle_sorting(&tracker, SCREEN);
        assert_eq!(ui.options, OptionsGrid::Sorting);
        // Opening the filtering grid removes the sorting one (:413-415).
        ui.toggle_filtering(&tracker, SCREEN);
        assert_eq!(ui.options, OptionsGrid::Filtering);
        // A filter click rebuilds the working set immediately (:153).
        ui.click_filter_option(1, &tracker, SCREEN); // Boss
        assert!(ui.filterer.is_active(1));
        assert!(ui.working.iter().all(|&i| bf::is_boss_entry(ENTRIES[i].net_id)));
        // Closing rebuilds again (:430-434) — the filter stays active.
        ui.toggle_filtering(&tracker, SCREEN);
        assert_eq!(ui.options, OptionsGrid::None);
        assert!(ui.filterer.is_active(1));
        assert!(!ui.working.is_empty());
    }

    #[test]
    fn the_sort_reclick_falls_back_to_the_default() {
        let _lang = lang_ready();
        // ClickOption (:89-115): clicking the selected step prioritizes the
        // default 0, but _currentSelected takes the FALLBACK value too
        // (`this._currentSelected = num`, :109) — a second re-click of the
        // same button then selects it again (num != currentSelected).
        let mut ui = BestiaryUi::default();
        let tracker = WorldBestiary::new();
        ui.on_open(&tracker, SCREEN);
        ui.click_sort_option(4, &tracker, SCREEN); // ByAttack
        assert_eq!(ui.sort_selected, 4);
        assert_eq!(ui.sorter.prioritized, 4);
        ui.click_sort_option(4, &tracker, SCREEN); // re-click -> default
        assert_eq!(ui.sort_selected, 0);
        assert_eq!(ui.sorter.prioritized, 0);
        ui.click_sort_option(4, &tracker, SCREEN); // 4 != 0 -> selects again
        assert_eq!(ui.sorter.prioritized, 4);
    }

    #[test]
    fn the_search_change_rebuilds_and_the_whitespace_clears() {
        let _lang = lang_ready();
        let mut ui = BestiaryUi::default();
        let tracker = WorldBestiary::new();
        ui.on_open(&tracker, SCREEN);
        // Nothing is known in a fresh world — every provider gates on the
        // tier, so a non-empty search empties the working set.
        ui.on_search_changed("zombie", &tracker, SCREEN);
        assert!(ui.working.is_empty());
        assert_eq!(ui.range_text(SCREEN), "0-0 (0)");
        // Whitespace clears the filter object (EntryFilterer.cs:87-91).
        ui.on_search_changed("   ", &tracker, SCREEN);
        assert_eq!(ui.working.len(), ENTRIES.len());
    }

    #[test]
    fn the_option_panel_hit_skips_the_buttons() {
        let _lang = lang_ready();
        let mut ui = BestiaryUi::default();
        let tracker = WorldBestiary::new();
        ui.on_open(&tracker, SCREEN);
        ui.toggle_sorting(&tracker, SCREEN);
        let container = sort_grid_rect(SCREEN);
        // The full-space grid panel closes on a press anywhere in the bestiary
        // space but outside the inner container (a card included).
        let space = layout::bestiary_space(&layout::panel_rect(SCREEN));
        assert!(options_panel_hit(
            SCREEN,
            Vec2::new(space[0] + 1.0, space[1] + 1.0),
            ui.options
        ));
        // The container's top-left corner is the container (no handler): the
        // press is swallowed and nothing happens.
        assert!(options_container_hit(
            SCREEN,
            Vec2::new(container[0] + 1.0, container[1] + 1.0),
            ui.options
        ));
        assert!(!options_panel_hit(
            SCREEN,
            Vec2::new(container[0] + 1.0, container[1] + 1.0),
            ui.options
        ));
        // A button centre is NOT the panel (it is the button).
        let b = layout::sort_button_rect(container, 0);
        assert!(!options_panel_hit(SCREEN, Vec2::new(b[0] + 10.0, b[1] + 10.0), ui.options));
        assert_eq!(sort_step_at(SCREEN, Vec2::new(b[0] + 10.0, b[1] + 10.0)), Some(1));
        // The filtering grid: button 0's centre hits filter 0 (forced
        // available), the container's 1 px corner is the container, and the
        // space's corner is the closing panel.
        ui.toggle_filtering(&tracker, SCREEN);
        let fc = filter_grid_rect(SCREEN);
        assert!(options_container_hit(SCREEN, Vec2::new(fc[0] + 1.0, fc[1] + 1.0), ui.options));
        assert!(options_panel_hit(SCREEN, Vec2::new(space[0] + 1.0, space[1] + 1.0), ui.options));
        let f0 = filter_button_rect(SCREEN, 0);
        assert_eq!(filter_at_cursor(SCREEN, Vec2::new(f0[0] + 16.0, f0[1] + 16.0), &tracker), Some(0));
        assert_eq!(
            filter_at_cursor_cached(SCREEN, Vec2::new(f0[0] + 16.0, f0[1] + 16.0), &ui),
            Some(0)
        );
        // An unavailable filter (Boss in a fresh world) has no handler.
        let f1 = filter_button_rect(SCREEN, 1);
        assert_eq!(filter_at_cursor(SCREEN, Vec2::new(f1[0] + 16.0, f1[1] + 16.0), &tracker), None);
        assert_eq!(
            filter_at_cursor_cached(SCREEN, Vec2::new(f1[0] + 16.0, f1[1] + 16.0), &ui),
            None
        );
    }

    #[test]
    fn the_info_page_sits_beside_the_grid() {
        let _lang = lang_ready();
        // The side-by-side layout: the space's right edge + 12 = the info
        // page's left edge. `Height (12, 1)` is clamped by the default
        // `MaxHeight = Fill` to the middle's height, so the +12 never shows
        // (`UIElement.cs:35,315-316`).
        let panel = layout::panel_rect(SCREEN);
        let space = layout::bestiary_space(&panel);
        let info = layout::info_page_rect(&panel);
        assert_eq!(info[0], space[0] + space[2] + 12.0);
        assert_eq!(info[2], 230.0);
        let mid = layout::middle_rect(&panel);
        assert_eq!(info[3], mid[3]);
        assert_eq!(info[1], mid[1]);
    }
}
