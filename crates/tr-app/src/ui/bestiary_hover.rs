//! The bestiary screen's hover-sound ticks (W4-e23 remainder 4): the
//! per-hover `SoundEngine.PlaySound(12)` edges the immediate draw did not
//! tick. The d81/d82 structs pin the latch
//! (`elements.rs::GroupOptionButtonState::hover_sound_tick`,
//! `GroupOptionButton.cs:212-223`); this module wires it to the screen's
//! controls.
//!
//! Two latch shapes, both the C#'s:
//! * the **draw-side one-shot** (`GroupOptionButton.DrawSelf:212-223`):
//!   while hovered the first draw sounds and latches, every later hovered
//!   draw is silent, an unhovered draw re-arms. The option-grid buttons use
//!   it (their `_soundedHover` is per-button, so moving between two buttons
//!   sounds each). Because only an unhovered `DrawSelf` clears the latch, a
//!   grid that is detached (not drawn) keeps its latches across the detach
//!   (`UIBestiaryTest.cs:405-407`/`:417-419`), and the sorting grid — built
//!   once in its ctor (`UIBestiarySortingOptionsGrid.cs:34,37-87`) on the
//!   persistent `Main.BestiaryUI` (`Main.cs:6866`) — keeps its latches across
//!   closing the screen too (close is `SetState(null)`: only `MouseOut`,
//!   `UIElement.cs:529-540`, never a draw; `UserInterface.cs:165-179`).
//! * the **MouseOver edge** (`UIImageButton.MouseOver:58-62`,
//!   `UIBestiaryEntryButton.MouseOver:150-152`,
//!   `UIWrappedSearchBar.searchCancelButton_OnMouseOver:166-169`): the sound
//!   fires once when the pointer enters the element. The port models it as
//!   a hovered-last-frame flag — the rising edge of the hover test is the
//!   MouseOver event. The search cancel button is a `UIImageButton` with
//!   `OnMouseOver += searchCancelButton_OnMouseOver`
//!   (`UIWrappedSearchBar.cs:143-150`), so C# plays sound 12 TWICE per
//!   entry — `UIImageButton.MouseOver:60-61` calls `base.MouseOver` (which
//!   raises `OnMouseOver`, `UIElement.cs:516-527`) and then plays, and the
//!   handler plays again (`:167-170`). [`tick`] flags that second cue on
//!   [`BestiaryHoverSounds::search_cancel_extra`] and the caller plays a
//!   second `Menu_Tick` for the entry frame (`app/frame/world.rs`).
//!
//! The state lives on [`super::bestiary_screen::BestiaryUi`]; the App ticks
//! it once per frame while the screen is open (the `GroupOptionButton`
//! DrawSelf cadence) and plays the returned cue.

use glam::Vec2;

use tr_core::bestiary::WorldBestiary;

use crate::bestiary_filter as bf;
use crate::ui::elements::GroupOptionButtonState;

use super::bestiary as layout;
use super::bestiary_screen::{self as screen, OptionsGrid};

/// The screen's hover-sound latches. The option grids keep one
/// `_soundedHover` per button (`GroupOptionButton.cs:38`); the fixed
/// controls (page/sort/filter/search buttons, the grid card) keep a
/// hovered-last-frame flag whose rising edge is the `MouseOver` event.
#[derive(Clone, Debug, Default)]
pub struct BestiaryHoverSounds {
    /// The sorting grid's per-button `_soundedHover` (the visible steps,
    /// `UIBestiarySortingOptionsGrid.BuildGrid:63-81`).
    pub sort_sounded: Vec<bool>,
    /// The filtering grid's per-button `_soundedHover`
    /// (`UIBestiaryFilteringOptionsGrid`, all `FILTER_COUNT` buttons —
    /// the unavailable ones still draw and tick, `:118-146`).
    pub filter_sounded: Vec<bool>,
    /// The Back page button's hovered-last-frame (`UIImageButton.MouseOver`).
    pub page_back: bool,
    /// The Forward page button's hovered-last-frame.
    pub page_forward: bool,
    /// The sort toggle's hovered sub-element last frame: 0 = none, 1 =
    /// button body, 2 = its child label `UIText` (`UIBestiaryTest.cs:293-301`).
    /// Crossing body <-> label changes the hovered element and replays sound
    /// 12 (`UserInterface.cs:206-217`, `UIElement.cs:516-527`).
    pub sort_toggle: u8,
    /// The filter toggle's hovered sub-element last frame (0/1/2, same shape;
    /// `UIBestiaryTest.cs:273-281`).
    pub filter_toggle: u8,
    /// The sort toggle's child label `UIText` width at scale 0.8
    /// (`MinWidth = _textSize.X`, `UIText.cs:187-190`). The caller sets it
    /// from the live sorter display name (it needs the font metrics).
    pub sort_label_w: f32,
    /// The filter toggle's child label `UIText` width at scale 0.8.
    pub filter_label_w: f32,
    /// The search magnifier's hovered-last-frame.
    pub search_button: bool,
    /// The search cancel button's hovered-last-frame
    /// (`searchCancelButton_OnMouseOver:166-169`).
    pub search_cancel: bool,
    /// True on the frame the search cancel button's rising edge fired: the
    /// C# plays sound 12 twice (`UIImageButton.MouseOver:61` plus the
    /// `OnMouseOver` handler `UIWrappedSearchBar.cs:167-170`), so the caller
    /// plays a second `Menu_Tick`. Cleared at the start of every [`tick`].
    pub search_cancel_extra: bool,
    /// The info-page scrollbar handle's `_isHoveringOverHandle`
    /// (`UIScrollbar.cs:115-120`: the handle mouse-over plays sound 12 on the
    /// rising edge). The handle rect needs the list metrics, so the caller
    /// resolves the hover and passes it to [`tick`] (K6-20).
    pub info_scrollbar: bool,
    /// The hovered grid card's working-set slot last frame
    /// (`UIBestiaryEntryButton.MouseOver:150-152` sounds on entry; moving
    /// to a different card is a fresh MouseOver). `None` = no card hovered.
    pub card_slot: Option<usize>,
    /// The Back panel's hovered-last-frame (`MakeExitButton`,
    /// `UIBestiaryTest.cs:368-383`: a `UITextPanel<LocalizedText>` whose
    /// `OnMouseOver += FadedMouseOver` plays sound 12 at `:464-469`).
    pub back_panel: bool,
    /// The info-page drop row target hovered last frame: `(row, lock_icon)`
    /// — the row index in the current entry's list stack, plus whether the
    /// pointer is on that locked row's `Icon_Locked` child (A08-0280).
    /// `UIBestiaryInfoItemLine`'s ctor wires `OnMouseOver += MouseOver`
    /// unconditionally (`:32`) and that handler opens with
    /// `SoundEngine.PlaySound(12)` (`:161-165`), so entering a row sounds
    /// once. Below tier 3 the row appends a full-size container holding a
    /// `UIImage` lock icon (`:36-55`), neither with `IgnoresMouseInteraction`
    /// (unlike the unlocked arm's `UIItemIcon`/`UITextPanel` at `:59-77`), so
    /// `UIElement.GetElementAt` alternates the topmost target between the
    /// container and the `UIImage`; each crossing bubbles MouseOut/MouseOver
    /// to the row and replays sound 12. The row rects need the list metrics,
    /// so the caller resolves the hovered target and passes it to
    /// [`tick_info_row`] (same shape as `info_scrollbar`, K6-20).
    #[allow(dead_code)] // the frame tick adopts `tick_info_row` with the cross-file wiring
    pub info_row: Option<(usize, bool)>,
}

impl BestiaryHoverSounds {
    /// Size the option-grid latch vecs to the button counts (the sort grid
    /// to the visible steps, the filter grid to `FILTER_COUNT`). Idempotent.
    pub fn ensure_sizes(&mut self) {
        let sort_n = screen::visible_sort_steps().len();
        if self.sort_sounded.len() != sort_n {
            self.sort_sounded.resize(sort_n, false);
        }
        if self.filter_sounded.len() != bf::FILTER_COUNT {
            self.filter_sounded.resize(bf::FILTER_COUNT, false);
        }
    }

    /// Clear the screen-scoped latches (the screen closed). The sorting
    /// grid's per-button `_soundedHover` is NOT cleared: the grid is built
    /// once in the ctor (`UIBestiarySortingOptionsGrid.cs:34,37-87`) on the
    /// persistent `Main.BestiaryUI` (`Main.cs:6866`), closing the screen is
    /// `SetState(null)` → only `MouseOut` (`UIElement.cs:529-540`; the
    /// `_hovered=false` write, no `DrawSelf`), so `_soundedHover` survives the
    /// close and only an unhovered draw re-arms it (`GroupOptionButton.cs:212-223`).
    /// The filter grid's buttons are rebuilt fresh by `UpdateAvailability`
    /// (`UIBestiaryFilteringOptionsGrid.cs:83-85`) on every
    /// `UpdateBestiaryContents` — including `OnOpenPage` (`UIBestiaryTest.cs:
    /// 64-66`, `:436-444`) — so their latches restart false on open; clearing
    /// them here matches that rebuild (`bestiary_screen::update_contents`
    /// also re-arms them at the rebuild moment).
    pub fn reset(&mut self) {
        for b in self.filter_sounded.iter_mut() {
            *b = false;
        }
        self.page_back = false;
        self.page_forward = false;
        self.sort_toggle = 0;
        self.filter_toggle = 0;
        self.search_button = false;
        self.search_cancel = false;
        self.search_cancel_extra = false;
        self.info_scrollbar = false;
        self.card_slot = None;
        self.back_panel = false;
        self.info_row = None;
    }
}

/// The rising-edge hover test — the `MouseOver` event model: sound when the
/// element is hovered now and was not last frame. Returns whether to play
/// and stores the new hovered state.
fn mouse_over_edge(hovered: bool, last: &mut bool) -> bool {
    let play = hovered && !*last;
    *last = hovered;
    play
}

/// The sort/filter toggle's child label `UIText` hit rect
/// (`UIBestiaryTest.cs:273-281`/`:293-301`: `Left 34`, `Top 2`, `VAlign 0.5`,
/// `TextOriginX/Y 0`, scale 0.8). The label never sets
/// `IgnoresMouseInteraction`, so it is a real hit target inside the
/// `UIImageButton` (`UIText.cs:82-98`): width = the measured display name
/// (`MinWidth = _textSize.X`, `:187-190`, padding 0), height = `16 * 0.8`.
fn toggle_label_rect(button: [f32; 4], label_w: f32) -> [f32; 4] {
    let lh = 16.0 * 0.8;
    [
        button[0] + 34.0,
        button[1] + 2.0 + (button[3] - lh) * 0.5,
        label_w,
        lh,
    ]
}

/// The hovered sub-element of a sort/filter toggle: 0 = none, 1 = the
/// `UIImageButton` body, 2 = its child label `UIText` (the topmost child
/// wins, `UIElement.GetElementAt:330-358`). Crossing body <-> label changes
/// the hovered element, so `UserInterface.Update:209-216` re-raises
/// `MouseOver`, bubbling from the label to the parent `UIImageButton`
/// (`UIElement.cs:516-527`), which plays sound 12 (`UIImageButton.cs:58-62`).
///
/// A08-0279: `GetElementAt` resolves the child `UIText` only after the
/// parent `UIImageButton.ContainsPoint` succeeds (`UIElement.cs:336-347`),
/// so a label wider than the button does not extend the hit target past the
/// button's edge (it would otherwise catch the 3 px gap / the filter button).
fn toggle_hover_target(mouse: Vec2, button: [f32; 4], label: [f32; 4]) -> u8 {
    if !crate::ui::in_rect(mouse, button) {
        0
    } else if crate::ui::in_rect(mouse, label) {
        2
    } else {
        1
    }
}

/// The info-page drop-row `MouseOver` edge (`UIBestiaryInfoItemLine.cs:32`
/// `OnMouseOver += MouseOver;` is unconditional — the locked variant's
/// `_hideMouseOver` only gates the tooltip, `:118-121` — and the handler at
/// `:161-165` starts with `SoundEngine.PlaySound(12)`). `hovered` is the
/// target under the pointer in the current entry's `UIList` stack,
/// `(row index, lock_icon)` (A08-0280): `lock_icon` is true when the pointer
/// is on a locked row's mouse-interactive `UIImage` (`:48-55`), which is a
/// distinct topmost element from the row's full-size container (`:40-47`).
/// The caller resolves it from `info_page_rect` + `info_page_row_layout` +
/// `info_scroll` exactly as `draw_info_page` stacks them. Returns whether to
/// play; any target change (row change or crossing body <-> lock icon) sounds
/// once, staying on the same target latches.
///
/// The C# fires the cue when the element under the pointer changes, so the
/// caller must clear the latch (`sounds.info_row = None`) whenever the list is
/// rebuilt for a new entry (`FillInfoForEntry` / `update_contents`).
pub fn tick_info_row(sounds: &mut BestiaryHoverSounds, hovered: Option<(usize, bool)>) -> bool {
    let play = hovered.is_some() && hovered != sounds.info_row;
    sounds.info_row = hovered;
    play
}

/// Tick the screen's hover sounds for one frame at `mouse`. Returns `true`
/// when any control fired its hover cue (the caller plays sound 12 once — the
/// C# fires one `PlaySound(12)` per hovered element, but
/// `UserInterface.Update:206-217` dispatches `MouseOver` to only the topmost
/// element, so at most one fires per frame); the search cancel button's
/// entry additionally sets [`BestiaryHoverSounds::search_cancel_extra`] for
/// the C# double `PlaySound(12)` (its `OnMouseOver` handler plus
/// `UIImageButton.MouseOver`). The info-page drop rows are
/// resolved by the caller (their rects need the list metrics) and ticked
/// through [`tick_info_row`].
///
/// `options` is the attached option grid; the grid buttons tick only while
/// their grid is attached (the C# draws only the attached grid), and an
/// unhovered draw is what re-arms a button's latch (`GroupOptionButton.cs:
/// 220-223`). A detached grid is never drawn, so its latches persist
/// unchanged (`UIBestiaryTest.cs:405-407`/`:417-419`). The fixed controls
/// tick every open frame.
pub fn tick(
    sounds: &mut BestiaryHoverSounds,
    screen_size: Vec2,
    mouse: Vec2,
    options: OptionsGrid,
    tracker: &WorldBestiary,
    working: &[usize],
    at: usize,
    info_handle_hovered: bool,
) -> bool {
    sounds.ensure_sizes();
    sounds.search_cancel_extra = false;
    let mut play = false;

    // The option-grid buttons (`GroupOptionButton.DrawSelf:212-223`): the
    // per-button draw-side one-shot. Only the attached grid draws.
    match options {
        OptionsGrid::Sorting => {
            let container = screen::sort_grid_rect(screen_size);
            for (n, _step) in screen::visible_sort_steps().into_iter().enumerate() {
                let rect = layout::sort_button_rect(container, n);
                let hovered = crate::ui::in_rect(mouse, rect);
                if GroupOptionButtonState::hover_sound_tick(hovered, &mut sounds.sort_sounded[n]) {
                    play = true;
                }
            }
            // The filtering grid is detached: no DrawSelf runs on its
            // buttons, so their `_soundedHover` latches keep their values
            // (they only clear on an unhovered draw, `GroupOptionButton.cs:
            // 220-223`).
            // The opened grid is the single hover target (`UserInterface.cs:206-217`
            // dispatches MouseOver to the topmost element only), so no card can
            // be entered while it is up.
            sounds.card_slot = None;
        }
        OptionsGrid::Filtering => {
            for i in 0..bf::FILTER_COUNT {
                let rect = screen::filter_button_rect(screen_size, i);
                let hovered = crate::ui::in_rect(mouse, rect);
                if GroupOptionButtonState::hover_sound_tick(hovered, &mut sounds.filter_sounded[i]) {
                    play = true;
                }
            }
            // The sorting grid is detached: its latches persist (above).
            // The opened grid holds the single hover target (`UserInterface.cs:206-217`).
            sounds.card_slot = None;
        }
        OptionsGrid::None => {
            // Neither grid is attached/drawn: no button ticks and no latch
            // clears until the next attached frame.
        }
    }

    // The fixed controls (`UIImageButton.MouseOver:58-62`): the rising edge.
    let (back, forward) = screen::page_buttons_rects(screen_size);
    if mouse_over_edge(crate::ui::in_rect(mouse, back), &mut sounds.page_back) {
        play = true;
    }
    if mouse_over_edge(crate::ui::in_rect(mouse, forward), &mut sounds.page_forward) {
        play = true;
    }
    // The Back panel (`MakeExitButton`, `UIBestiaryTest.cs:368-383`): a
    // `UITextPanel<LocalizedText>` + `FadedMouseOver` (`PlaySound(12)`,
    // `UIBestiaryTest.cs:378,464-469`), a plain rising edge.
    let back_panel_rect = layout::back_rect(&layout::panel_rect(screen_size));
    if mouse_over_edge(crate::ui::in_rect(mouse, back_panel_rect), &mut sounds.back_panel) {
        play = true;
    }
    // The sort/filter toggles each append a label `UIText` child
    // (`UIBestiaryTest.cs:273-281`/`:293-301`) that is its own hit target:
    // entering the button or crossing body <-> label is a fresh `MouseOver`.
    let (sort_btn, filter_btn) = screen::sort_filter_buttons_rects(screen_size);
    let sort_label = toggle_label_rect(sort_btn, sounds.sort_label_w);
    let sort_target = toggle_hover_target(mouse, sort_btn, sort_label);
    if sort_target != 0 && sort_target != sounds.sort_toggle {
        play = true;
    }
    sounds.sort_toggle = sort_target;
    let filter_label = toggle_label_rect(filter_btn, sounds.filter_label_w);
    let filter_target = toggle_hover_target(mouse, filter_btn, filter_label);
    if filter_target != 0 && filter_target != sounds.filter_toggle {
        play = true;
    }
    sounds.filter_toggle = filter_target;
    let bar = screen::search_bar_rect(screen_size);
    let (button, _box, cancel) = screen::search_pieces(bar);
    if mouse_over_edge(crate::ui::in_rect(mouse, button), &mut sounds.search_button) {
        play = true;
    }
    // The cancel button: a `UIImageButton.MouseOver:58-62` (sound 12) PLUS
    // its `searchCancelButton_OnMouseOver` handler (`UIWrappedSearchBar.cs:
    // 149`, `:167-170` — also sound 12, raised by `base.MouseOver`,
    // `UIElement.cs:516-527`), so C# plays sound 12 twice per entry. The
    // caller plays the second `Menu_Tick` off `search_cancel_extra`.
    if mouse_over_edge(crate::ui::in_rect(mouse, cancel), &mut sounds.search_cancel) {
        play = true;
        sounds.search_cancel_extra = true;
    }
    // The info-page scrollbar handle (`UIScrollbar.cs:115-120`).
    if mouse_over_edge(info_handle_hovered, &mut sounds.info_scrollbar) {
        play = true;
    }

    // The grid card (`UIBestiaryEntryButton.MouseOver:151-160`): sound when
    // the hovered card changes (a fresh MouseOver). The slot maps through
    // the page start to the working-set entry; an empty slot is no card.
    //
    // An open option grid is appended over the bestiary space
    // (`UIBestiaryTest.cs:405-407/417-419`) and `UserInterface.Update:206-217`
    // dispatches MouseOver to only the topmost element, so a card under the
    // grid never sees the event — no slot is resolved while the grid is up.
    let hovered_slot = if options == OptionsGrid::None {
        layout::grid_slot_at(screen_size, mouse).filter(|&s| at + s < working.len())
    } else {
        None
    };
    if hovered_slot != sounds.card_slot {
        if hovered_slot.is_some() {
            play = true;
        }
        sounds.card_slot = hovered_slot;
    }
    let _ = tracker;
    play
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    /// The MouseOver edge: sound on the rising edge only.
    #[test]
    fn the_mouse_over_edge_fires_once_per_entry() {
        let mut last = false;
        assert!(mouse_over_edge(true, &mut last)); // enter
        assert!(!mouse_over_edge(true, &mut last)); // stay
        assert!(!mouse_over_edge(false, &mut last)); // leave
        assert!(mouse_over_edge(true, &mut last)); // re-enter
    }

    /// The option-button latch: the d81 one-shot, per button.
    #[test]
    fn the_option_button_latch_is_per_button() {
        let mut a = false;
        let mut b = false;
        // Hovering button A sounds it; B stays silent.
        assert!(GroupOptionButtonState::hover_sound_tick(true, &mut a));
        assert!(!GroupOptionButtonState::hover_sound_tick(false, &mut b));
        // Moving to B sounds B (A re-arms).
        assert!(!GroupOptionButtonState::hover_sound_tick(false, &mut a));
        assert!(GroupOptionButtonState::hover_sound_tick(true, &mut b));
        // Back to A sounds again.
        assert!(GroupOptionButtonState::hover_sound_tick(true, &mut a));
    }

    /// A card change is a fresh MouseOver; staying on the same card is not.
    #[test]
    fn the_card_hover_sounds_on_change_only() {
        let mut sounds = BestiaryHoverSounds::default();
        let tracker = WorldBestiary::new();
        let working: Vec<usize> = (0..32).collect();
        // The first card's centre at 1280x720.
        let panel = layout::panel_rect(SCREEN);
        let space = layout::bestiary_space(&panel);
        let c0 = Vec2::new(space[0] + layout::CELL * 0.5, space[1] + layout::CELL * 0.5);
        let c1 = Vec2::new(space[0] + layout::CELL * 1.5, space[1] + layout::CELL * 0.5);
        // Enter card 0: sounds.
        assert!(tick(&mut sounds, SCREEN, c0, OptionsGrid::None, &tracker, &working, 0, false));
        // Stay on card 0: silent.
        assert!(!tick(&mut sounds, SCREEN, c0, OptionsGrid::None, &tracker, &working, 0, false));
        // Move to card 1: sounds.
        assert!(tick(&mut sounds, SCREEN, c1, OptionsGrid::None, &tracker, &working, 0, false));
        // Off the grid: silent, and re-entering card 1 sounds again.
        let off = Vec2::new(space[0] - 10.0, space[1] - 10.0);
        assert!(!tick(&mut sounds, SCREEN, off, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(tick(&mut sounds, SCREEN, c1, OptionsGrid::None, &tracker, &working, 0, false));
    }

    /// An open option grid holds the single hover target
    /// (`UserInterface.Update:206-217`): a card under it never fires.
    #[test]
    fn an_open_option_grid_blocks_the_card_hover() {
        let mut sounds = BestiaryHoverSounds::default();
        let tracker = WorldBestiary::new();
        let working: Vec<usize> = (0..32).collect();
        let space = layout::bestiary_space(&layout::panel_rect(SCREEN));
        let c0 = Vec2::new(space[0] + layout::CELL * 0.5, space[1] + layout::CELL * 0.5);
        // Over a card, but the sorting grid is up: no slot change, no cue.
        assert!(!tick(&mut sounds, SCREEN, c0, OptionsGrid::Sorting, &tracker, &working, 0, false));
        assert_eq!(sounds.card_slot, None, "the grid holds the hover");
        // Grid closed: the same point is a card again.
        assert!(tick(&mut sounds, SCREEN, c0, OptionsGrid::None, &tracker, &working, 0, false));
        assert_eq!(sounds.card_slot, Some(0));
    }

    /// The Back panel's `MouseOver` edge (`UIBestiaryTest.cs:368-383`,
    /// `FadedMouseOver` `:464-469`).
    #[test]
    fn the_back_panel_sounds_once_per_edge() {
        let mut sounds = BestiaryHoverSounds::default();
        let tracker = WorldBestiary::new();
        let working: Vec<usize> = (0..32).collect();
        let back = layout::back_rect(&layout::panel_rect(SCREEN));
        let on = Vec2::new(back[0] + 5.0, back[1] + 5.0);
        assert!(tick(&mut sounds, SCREEN, on, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(sounds.back_panel, "the entry latches");
        assert!(!tick(&mut sounds, SCREEN, on, OptionsGrid::None, &tracker, &working, 0, false));
        let off = Vec2::new(5.0, 5.0);
        assert!(!tick(&mut sounds, SCREEN, off, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(!sounds.back_panel, "mouse-out re-arms");
        assert!(tick(&mut sounds, SCREEN, on, OptionsGrid::None, &tracker, &working, 0, false));
    }

    /// The info-page drop row fires on a target change only
    /// (`UIBestiaryInfoItemLine.MouseOver:161-165`).
    #[test]
    fn the_info_row_sounds_on_a_row_change_only() {
        let mut sounds = BestiaryHoverSounds::default();
        assert!(tick_info_row(&mut sounds, Some((2, false)))); // enter row 2
        assert_eq!(sounds.info_row, Some((2, false)));
        assert!(!tick_info_row(&mut sounds, Some((2, false)))); // stay
        assert!(tick_info_row(&mut sounds, Some((3, false)))); // new row
        assert!(!tick_info_row(&mut sounds, None)); // off the list
        assert_eq!(sounds.info_row, None);
        assert!(tick_info_row(&mut sounds, Some((2, false)))); // re-enter
    }

    /// A08-0280 — below tier 3 the drop row's lock icon is a
    /// mouse-interactive `UIImage` child inside a full-size container
    /// (`UIBestiaryInfoItemLine.cs:36-55`), so `GetElementAt` alternates the
    /// topmost target between the container and the icon; each crossing
    /// bubbles `MouseOver` to the row and replays `PlaySound(12)` (`:161-165`).
    #[test]
    fn a08_0280_locked_row_icon_replays_the_info_row_cue() {
        let mut sounds = BestiaryHoverSounds::default();
        // Enter the locked row body (its full-size container): sounds.
        assert!(tick_info_row(&mut sounds, Some((2, false))));
        // Move onto the lock icon: the topmost element changed -> sounds again.
        assert!(tick_info_row(&mut sounds, Some((2, true))));
        assert_eq!(sounds.info_row, Some((2, true)));
        // Stay on the icon: silent; back to the body: sounds again.
        assert!(!tick_info_row(&mut sounds, Some((2, true))));
        assert!(tick_info_row(&mut sounds, Some((2, false))));
        // The unlocked arm's children ignore the mouse: one target per row.
        assert!(tick_info_row(&mut sounds, Some((3, false))));
        assert!(!tick_info_row(&mut sounds, Some((3, false))));
        assert!(!tick_info_row(&mut sounds, None));
        assert_eq!(sounds.info_row, None);
    }

    /// c2415 — `GroupOptionButton.DrawSelf:212-223`: `_soundedHover` clears
    /// only on an unhovered draw. The sorting grid is built once
    /// (`UIBestiarySortingOptionsGrid.cs:34,37-87`) on the persistent
    /// `Main.BestiaryUI` (`Main.cs:6866`); detaching it (`OptionsGrid::None`
    /// or `OptionsGrid::Filtering`) and closing the screen (`reset`) run no
    /// draw, so the latch persists and a reattached hover is silent until an
    /// unhovered frame re-arms it.
    #[test]
    fn the_sort_latch_survives_detach_and_reset() {
        let mut sounds = BestiaryHoverSounds::default();
        let tracker = WorldBestiary::new();
        let working: Vec<usize> = (0..32).collect();
        let b0 = layout::sort_button_rect(screen::sort_grid_rect(SCREEN), 0);
        let on = Vec2::new(b0[0] + 10.0, b0[1] + 10.0);
        let off = Vec2::new(1.0, 1.0);
        // Hover sort step 0: the draw-side one-shot fires and latches.
        assert!(tick(&mut sounds, SCREEN, on, OptionsGrid::Sorting, &tracker, &working, 0, false));
        assert!(sounds.sort_sounded[0]);
        assert!(!tick(&mut sounds, SCREEN, on, OptionsGrid::Sorting, &tracker, &working, 0, false));
        // Detach the grid: no DrawSelf runs, the latch keeps its value.
        let _ = tick(&mut sounds, SCREEN, on, OptionsGrid::None, &tracker, &working, 0, false);
        assert!(sounds.sort_sounded[0], "a detached grid keeps its latch");
        // Reattached under the same pointer: still latched, silent.
        assert!(!tick(&mut sounds, SCREEN, on, OptionsGrid::Sorting, &tracker, &working, 0, false));
        assert!(sounds.sort_sounded[0]);
        // Closing the screen (`SetState(null)` -> MouseOut only) also keeps
        // the sort latch; the screen-scoped MouseOver flags re-arm.
        sounds.reset();
        assert!(sounds.sort_sounded[0], "reset keeps the sort grid's _soundedHover");
        assert!(!sounds.page_back, "the fixed MouseOver latches clear");
        // An unhovered attached draw re-arms; re-entry fires again.
        assert!(
            !tick(&mut sounds, SCREEN, off, OptionsGrid::Sorting, &tracker, &working, 0, false)
        );
        assert!(!sounds.sort_sounded[0], "an unhovered draw clears the latch");
        assert!(tick(&mut sounds, SCREEN, on, OptionsGrid::Sorting, &tracker, &working, 0, false));
        assert!(sounds.sort_sounded[0]);
    }

    /// c2415 — the filter grid's buttons carry the same draw-side latch: a
    /// detached grid (here while the sorting grid is attached) keeps its
    /// latches; only an attached unhovered draw re-arms them (`GroupOptionButton.
    /// DrawSelf:212-223`). Rebuilding via `UpdateAvailability` is modeled by
    /// `bestiary_screen::update_contents`.
    #[test]
    fn the_filter_latch_survives_detach() {
        let mut sounds = BestiaryHoverSounds::default();
        let tracker = WorldBestiary::new();
        let working: Vec<usize> = (0..32).collect();
        let f0 = screen::filter_button_rect(SCREEN, 0);
        let on = Vec2::new(f0[0] + 16.0, f0[1] + 16.0);
        let off = Vec2::new(1.0, 1.0);
        assert!(
            tick(&mut sounds, SCREEN, on, OptionsGrid::Filtering, &tracker, &working, 0, false)
        );
        assert!(sounds.filter_sounded[0]);
        assert!(
            !tick(&mut sounds, SCREEN, on, OptionsGrid::Filtering, &tracker, &working, 0, false)
        );
        // Swap to the sorting grid: the filter grid is detached, so its
        // latch is untouched.
        assert!(
            !tick(&mut sounds, SCREEN, off, OptionsGrid::Sorting, &tracker, &working, 0, false)
        );
        assert!(sounds.filter_sounded[0], "a detached filter grid keeps its latch");
        // Reattached under the same pointer: silent.
        assert!(
            !tick(&mut sounds, SCREEN, on, OptionsGrid::Filtering, &tracker, &working, 0, false)
        );
        // An attached unhovered draw re-arms, and re-entry fires.
        assert!(
            !tick(&mut sounds, SCREEN, off, OptionsGrid::Filtering, &tracker, &working, 0, false)
        );
        assert!(!sounds.filter_sounded[0]);
        assert!(
            tick(&mut sounds, SCREEN, on, OptionsGrid::Filtering, &tracker, &working, 0, false)
        );
        assert!(sounds.filter_sounded[0]);
    }

    /// c22045/c22051/c22052 — the cancel button's entry fires sound 12 twice
    /// (`UIImageButton.MouseOver:61` + `searchCancelButton_OnMouseOver:167-170`):
    /// the entry frame sets `search_cancel_extra`, a later frame clears it.
    #[test]
    fn the_search_cancel_entry_flags_the_second_cue() {
        let mut sounds = BestiaryHoverSounds::default();
        let tracker = WorldBestiary::new();
        let working: Vec<usize> = (0..32).collect();
        let bar = screen::search_bar_rect(SCREEN);
        let (_button, _box, cancel) = screen::search_pieces(bar);
        let on = Vec2::new(cancel[0] + 12.0, cancel[1] + 12.0);
        assert!(tick(&mut sounds, SCREEN, on, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(sounds.search_cancel_extra, "the entry flags the second cue");
        assert!(!tick(&mut sounds, SCREEN, on, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(!sounds.search_cancel_extra, "staying hovered is silent");
        let off = Vec2::new(5.0, 5.0);
        assert!(!tick(&mut sounds, SCREEN, off, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(tick(&mut sounds, SCREEN, on, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(sounds.search_cancel_extra, "re-entry flags it again");
    }

    /// c22049 — the sort/filter toggle's child label `UIText` is its own hit
    /// target, so crossing body <-> label replays sound 12
    /// (`UIBestiaryTest.cs:273-281`/`:293-301`, `UIElement.cs:516-527`).
    #[test]
    fn the_toggle_label_crossing_replays_the_hover_cue() {
        let mut sounds = BestiaryHoverSounds::default();
        let tracker = WorldBestiary::new();
        let working: Vec<usize> = (0..32).collect();
        sounds.sort_label_w = 60.0;
        let (sort_btn, _filter_btn) = screen::sort_filter_buttons_rects(SCREEN);
        let label = toggle_label_rect(sort_btn, sounds.sort_label_w);
        let body = Vec2::new(sort_btn[0] + 100.0, sort_btn[1] + 20.0);
        let on_label = Vec2::new(label[0] + 5.0, label[1] + 5.0);
        let off = Vec2::new(5.0, 5.0);
        assert!(tick(&mut sounds, SCREEN, body, OptionsGrid::None, &tracker, &working, 0, false));
        assert_eq!(sounds.sort_toggle, 1, "button body");
        assert!(!tick(&mut sounds, SCREEN, body, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(tick(&mut sounds, SCREEN, on_label, OptionsGrid::None, &tracker, &working, 0, false));
        assert_eq!(sounds.sort_toggle, 2, "child label");
        assert!(!tick(&mut sounds, SCREEN, on_label, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(tick(&mut sounds, SCREEN, body, OptionsGrid::None, &tracker, &working, 0, false));
        assert!(!tick(&mut sounds, SCREEN, off, OptionsGrid::None, &tracker, &working, 0, false));
        assert_eq!(sounds.sort_toggle, 0, "off the toggle");
    }

    /// A08-0279 — the toggle's child label `UIText` is resolved only after
    /// the parent button's `ContainsPoint` succeeds (`UIElement.GetElementAt:
    /// 330-358`), so a label wider than the button does not catch the pointer
    /// outside the button: in the 3 px gap the target is none, over the
    /// neighbouring filter button it is the filter button.
    #[test]
    fn a08_0279_wide_toggle_label_is_clipped_to_its_button() {
        let mut sounds = BestiaryHoverSounds::default();
        let tracker = WorldBestiary::new();
        let working: Vec<usize> = (0..32).collect();
        let (sort_btn, filter_btn) = screen::sort_filter_buttons_rects(SCREEN);
        // A long localised display name: wider than 114 - 34 = 80 px, so the
        // label rect runs past the sort button across the gap and onto the
        // filter button.
        sounds.sort_label_w = 120.0;
        let label = toggle_label_rect(sort_btn, sounds.sort_label_w);
        assert!(
            label[0] + label[2] > sort_btn[0] + sort_btn[2] + 3.0,
            "the label overflows into the filter button"
        );
        let body = Vec2::new(sort_btn[0] + 10.0, sort_btn[1] + 20.0);
        // 1 px left of the filter button: inside the 3 px gap and the label.
        let gap = Vec2::new(filter_btn[0] - 1.0, label[1] + 5.0);
        assert!(!crate::ui::in_rect(gap, sort_btn), "gap is outside the sort button");
        assert!(!crate::ui::in_rect(gap, filter_btn), "gap is outside the filter button");
        assert!(crate::ui::in_rect(gap, label), "gap is covered by the overflowing label");
        assert_eq!(toggle_hover_target(gap, sort_btn, label), 0);
        // Left part of the filter button, under the overflowing sort label.
        let on_filter = Vec2::new(filter_btn[0] + 5.0, label[1] + 5.0);
        assert!(crate::ui::in_rect(on_filter, label), "sort label reaches the filter button");
        assert_eq!(toggle_hover_target(on_filter, sort_btn, label), 0);
        assert_eq!(
            toggle_hover_target(on_filter, filter_btn, toggle_label_rect(filter_btn, 0.0)),
            1,
            "the filter button itself, not its label"
        );
        // Enter the sort body: sounds and latches target 1.
        assert!(tick(&mut sounds, SCREEN, body, OptionsGrid::None, &tracker, &working, 0, false));
        assert_eq!(sounds.sort_toggle, 1, "button body");
        // Cross into the gap on the overflowing label: no target, no cue.
        assert!(!tick(&mut sounds, SCREEN, gap, OptionsGrid::None, &tracker, &working, 0, false));
        assert_eq!(sounds.sort_toggle, 0, "outside the button is not the label");
        // Over the filter button: the filter toggles, the sort stays off.
        assert!(tick(&mut sounds, SCREEN, on_filter, OptionsGrid::None, &tracker, &working, 0, false));
        assert_eq!(sounds.sort_toggle, 0, "filter button is not the sort label");
        assert_eq!(sounds.filter_toggle, 1, "the filter button body");
    }
}
