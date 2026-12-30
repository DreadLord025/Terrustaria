//! The Select Player screen (`Main.menuMode == 888`'s character half): a faithful
//! immediate port of `UICharacterSelect` + `UICharacterListItem` + the
//! `UICharacter` preview chrome.
//!
//! Same shape as `ui/crafting.rs`: a pure [`layout`] resolving the source's
//! `StyleDimension`s through the shared `uistate::resolve` pass, one
//! [`card_layout`] behind both the hit-tests and the draw (Review Focus 2), and
//! a [`draw`] that replays the source's child order. Nothing panics with
//! `Lookups::default()` — every sheet is an `Option` guard (Review Focus 7).
//!
//! The player sprite inside the 59x58 preview is Task 7's `draw_player_preview`;
//! until then the preview draws the `PlayerBackground` only and the sprite draw
//! site is a documented no-op (plan Task 3 step 3).
//!
//! Every pub item here is live since Task 5: the App-flow surface drives
//! `App.front = FrontScreen::CharSelect` (`main.rs` — `resolved_layout` +
//! `hit` for the clicks, `draw` for the frame, `sort_players` for the re-list).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::select_hit;
use super::color;
use super::hover_pair;
use super::in_rect;
use super::panel;
use super::push_whole;
use super::save_list;
use super::text::{
    border_string, draw_border_string_faded, hud_text_width, large_text_width, BorderFont,
    BORDER_STRING_SHADOW,
};
use super::uistate::{self, Style};
use crate::assets;

// --- Source strings (Localization `UI.*` / `GameUI.*`, English) ---------------

/// `UI.SelectPlayer` — the header text (`UICharacterSelect.cs:59`).
pub fn select_player() -> String {
    crate::lang::text("UI.SelectPlayer")
}
/// `UI.Back` (`UICharacterSelect.cs:65`).
pub fn back() -> String {
    crate::lang::text("UI.Back")
}
/// `UI.New` (`UICharacterSelect.cs:76`).
pub fn new_button() -> String {
    crate::lang::text("UI.New")
}
/// `GameUI.PlayerLifeMax` — `" HP"` (`UICharacterListItem.cs:338`).
pub fn life_suffix() -> String {
    crate::lang::text("GameUI.PlayerLifeMax")
}
/// `GameUI.PlayerManaMax` — `" MP"` (`UICharacterListItem.cs:342`).
pub fn mana_suffix() -> String {
    crate::lang::text("GameUI.PlayerManaMax")
}

// --- Card metrics ------------------------------------------------------------

/// The card height, `base.Height.Set(96f, 0f)` (`UICharacterListItem.cs:61`).
pub const CARD_H: f32 = 96.0;
/// `this._playerList.ListPadding = 5f` (`UICharacterSelect.cs:52`) — the row
/// pitch is [`CARD_H`] + this (`UIList.cs:120-128`'s running offset).
pub const LIST_PADDING: f32 = 5.0;
/// One row's vertical step: 96 + 5 = 101.
pub const CARD_PITCH: f32 = CARD_H + LIST_PADDING;
/// `UIPanel.cs:32`'s default `SetPadding(12)` — the container panel's inner rect.
pub const PANEL_PADDING: [f32; 4] = [12.0; 4];
/// `base.SetPadding(6f)` (`UICharacterListItem.cs:63`) — the card's inner rect.
pub const CARD_PADDING: [f32; 4] = [6.0; 4];

/// The card buttons in ctor order (`UICharacterListItem.cs:71-121`); the cloud
/// button sits between the favourite and the rename (`:90-101` — present on
/// retail because `SocialAPI.Cloud != null`, `SocialAPI.cs:81-86`/`:107`).
/// These ordinals key only the [`button_label`] table — the `card_buttons`
/// sheet array is a different order, mapped by [`button_sheet`].
pub const BUTTON_PLAY: usize = 0;
/// The favourite toggle (`:80-87`).
pub const BUTTON_FAVORITE: usize = 1;
/// The cloud-save button ordinal (`:90-100`) — kept only for
/// [`button_label_with_cloud`], the full C# label table; the button itself is
/// not created in the port (`SocialAPI.Cloud == null`, `a11-cs-01-1`).
pub const BUTTON_CLOUD: usize = 2;
/// The rename button (`:101-107`).
pub const BUTTON_RENAME: usize = 3;
/// The delete button (`:109-121`) — right-aligned, label on the right.
pub const BUTTON_DELETE: usize = 4;

// --- Colours -------------------------------------------------------------------

/// `uIPanel.BackgroundColor = new Color(33, 43, 79) * 0.8f`
/// (`UICharacterSelect.cs:46`); XNA truncation `(26, 34, 63, 204)`.
pub const CONTAINER_PANEL_BG: [u8; 4] = [26, 34, 63, 204];
/// `base.BorderColor = new Color(89, 116, 213) * 0.7f`
/// (`UICharacterListItem.cs:51`, restored by `MouseOut` `:306`) — the rest card
/// border; XNA `(byte)(213*0.7) = 149`.
pub const CARD_BORDER_REST: [u8; 4] = [62, 81, 149, 178];
/// `new Color(89, 116, 213)` (`UICharacterListItem.cs:298`) — the hovered card border.
pub const CARD_BORDER_HOVER: [u8; 4] = [89, 116, 213, 255];
/// `new Color(63, 82, 151) * 0.7f` (`UICharacterListItem.cs:305`) — the rest card
/// background, the same truncation as `UIPanel`'s default (`uistate::TEXT_PANEL_BG`).
pub const CARD_BG_REST: [u8; 4] = [44, 57, 105, 178];
/// `Color.Gray` (`UICharacterListItem.cs:327`) — the un-loadable player's name.
pub const GRAY: [u8; 4] = [128, 128, 128, 255];

// --- Screen layout -------------------------------------------------------------

/// Every static rect of the screen, resolved through `uistate::resolve` exactly
/// as the source's construction order does (`UICharacterSelect.cs:35-86`).
/// `list`'s width carries the caller's `list_w` (626 detached / 601 attached);
/// `scrollbar` is the attach position — it only exists as a panel child while
/// [`scrollbar_attaches`] holds (`Recalculate`, `:88-106`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The 80%-wide, 650-max root (`:37-42`).
    pub root: [f32; 4],
    /// The cyan container panel, `Height (-110, 1)` (`:43-48`).
    pub panel: [f32; 4],
    /// The `UIList`, `Width (0, 1)` / `(-25, 1)` (`:49-53`, `:96`, `:102`).
    pub list: [f32; 4],
    /// The `UIScrollbar` attach rect — `Width 20` (`UIScrollbar.cs:58-59`),
    /// `HAlign 1` of the panel inner, `Height (0, 1)` (`:54-58`).
    pub scrollbar: [f32; 4],
    /// The `Select Player` header — sized only by `SetText`'s minimums
    /// (`:59-64`, `UITextPanel.cs:132-134`).
    pub header: [f32; 4],
    /// The fat Back button (`:65-75`).
    pub back: [f32; 4],
    /// The fat New button — `CopyStyle(back)` + `HAlign 1` (`:76-84`).
    pub new: [f32; 4],
    /// `UIScrollbar.ViewPosition` / `UIList`'s `_innerList.Top` (`UIList.cs:181`):
    /// the list's scroll offset in px. `0` is the top; [`max_scroll`] is the
    /// bottom. Both the row rects (via [`Layout::inner_list`]) and the
    /// scrollbar handle ([`panel::scrollbar_handle_at`]) read it, so a scrolled
    /// row and its hit-test stay one rect (Review Focus 2).
    ///
    /// Divergence (`a11-cs-02-5`): the source lifts the rows only in
    /// `DrawSelf` (`UIList.cs:179-186`), i.e. AFTER `UserInterface.Update`'s
    /// hit-test (`:206`) and `ScrollWheel` (`:225`), so a click/hover always
    /// sees the PREVIOUSLY drawn offset. [`Layout::drawn_scroll`] carries that
    /// snapshot when the App supplies it ([`Layout::with_drawn_scroll`]) and
    /// [`Layout::input_list`] / [`Layout::input_scroll`] resolve the hit-tests
    /// from it; the draw keeps reading `scroll`.
    pub scroll: f32,
    /// The offset the LAST draw used (`UIList.DrawSelf`'s `GetValue()`), or
    /// `None` while the App has not snapshotted one — then the live `scroll`
    /// is the input offset too. `a11-cs-02-5`'s in-file half; the App-side
    /// wiring (capture after the draw) lives in `app/flow.rs`.
    pub drawn_scroll: Option<f32>,
}

impl Layout {
    /// `UIInnerList`'s translated rect — `_innerList.Top.Set(0f - GetValue(), 0f)`
    /// (`UIList.cs:181`): the rows ride at `list.y - scroll` while the list
    /// itself stays the viewport the draw clips and the hit-test filters by
    /// (`UIList.cs:59`'s `OverflowHidden`, `framework.rs`'s `viewport`).
    pub fn inner_list(&self) -> [f32; 4] {
        self.list_at(self.scroll)
    }

    /// [`Layout::inner_list`] at the hit-test offset — the last drawn
    /// `UIScrollbar.ViewPosition` (`a11-cs-02-5`: `UserInterface.Update`'s
    /// `GetElementAt` runs before `UIList.DrawSelf` lifts the rows).
    pub fn input_list(&self) -> [f32; 4] {
        self.list_at(self.input_scroll())
    }

    /// The scroll the input pass must test against: the drawn snapshot when the
    /// App set one, else the live value.
    pub fn input_scroll(&self) -> f32 {
        self.drawn_scroll.unwrap_or(self.scroll)
    }

    fn list_at(&self, scroll: f32) -> [f32; 4] {
        [self.list[0], self.list[1] - scroll, self.list[2], self.list[3]]
    }

    /// The screen with `scroll` applied and clamped by `UIList.UpdateScrollbar`'s
    /// `SetView` (`UIList.cs:130-137` -> `UIScrollbar.cs:72-78`): the view is the
    /// list's inner height, the max view the content height, and the position is
    /// pinned into `[0, maxViewSize - viewSize]` (`UIScrollbar.cs:75`).
    pub fn with_scroll(&self, scroll: f32, cards: usize) -> Layout {
        let mut l = *self;
        l.scroll = clamp_scroll(scroll, l.list[3], list_content_height(cards));
        l
    }

    /// [`Layout::with_scroll`] plus the `a11-cs-02-5` snapshot: `drawn_scroll`
    /// is the `UIScrollbar.ViewPosition` the last draw resolved, so the
    /// hit-tests ([`Layout::input_list`], [`scrollbar_hit`]) see the previous
    /// frame's offset while the wheel and the drag write the live one — the
    /// `UserInterface.Update` (hit-test `:206`) before `UIList.DrawSelf`
    /// (`:179-186`) order. The App passes its `front_scroll_drawn` here.
    pub fn with_drawn_scroll(&self, drawn_scroll: f32, cards: usize) -> Layout {
        let mut l = *self;
        l.drawn_scroll = Some(clamp_scroll(
            drawn_scroll,
            l.list[3],
            list_content_height(cards),
        ));
        l
    }
}

/// The root element's rect (`UICharacterSelect.cs:37-42`): `Width (0, 0.8)`,
/// `MaxWidth 650`, `Top 220`, `Height (-220, 1)`, `HAlign 0.5`.
fn root_rect(screen: Vec2) -> [f32; 4] {
    uistate::resolve(
        super::state_root::root_rect([0.0, 0.0, screen.x, screen.y]), // `UIState.cs:9-11`
        Style::px(0.0),          // Left unset (`StyleDimension.Empty`)
        Style::px(220.0),        // `uIElement.Top.Set(220f, 0f)` (`:40`)
        Style::new(0.0, 0.8),    // `Width.Set(0f, 0.8f)` (`:38`)
        Style::new(-220.0, 1.0), // `Height.Set(-220f, 1f)` (`:41`)
        0.5,                     // `HAlign = 0.5f` (`:42`)
        0.0,
        0.0,
        0.0,
        650.0, // `MaxWidth.Set(650f, 0f)` (`:39`)
        [0.0; 4],
    )
}

/// The container panel's rect (`UICharacterSelect.cs:43-48`): `Width (0, 1)`,
/// `Height (-110, 1)` of the root.
fn panel_rect(root: [f32; 4]) -> [f32; 4] {
    uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(0.0, 1.0),   // `uIPanel.Width.Set(0f, 1f)` (`:44`)
        Style::new(-110.0, 1.0), // `uIPanel.Height.Set(-110f, 1f)` (`:45`)
        0.0,
        0.0,
        0.0,
        0.0,
        root[2],
        [0.0; 4],
    )
}

/// The whole screen: `header_w` is the measured `Select Player` width (Death
/// font, unscaled — the only font-dependent input, the P3 `title_width`
/// convention) and `list_w` the `UIList` width (626 detached at 1600x900, 601
/// when the scrollbar is attached — [`detached_list_width`] /
/// [`attach_scrollbar`]).
///
/// The header has no `Width`/`Height` — `SetText`'s minimums are its size
/// (`UITextPanel.cs:132-134`): `MinWidth = header_w*0.8 + PaddingLeft +
/// PaddingRight` (the `SetPadding(15)` of `:62`) and `MinHeight =
/// (32 if large)*0.8 + 30` = 55.6, so a 650-wide hint would be wrong — the
/// MinWidth-sized header is the lesson of the T1 review.
pub fn layout(screen: Vec2, header_w: f32, list_w: f32) -> Layout {
    let root = root_rect(screen);
    let panel = panel_rect(root);
    // The list and the scrollbar resolve against the panel's INNER dimensions
    // (`UIPanel.cs:32`'s padding 12; `UIElement.cs:287-288`).
    let panel_inner = uistate::inner(panel, PANEL_PADDING);
    // `_playerList`: `Width (0, 1)` / `(-25, 1)` (`:50`, `:96`, `:102`),
    // `Height (0, 1)` (`:51`) — the caller's `list_w` carries the branch.
    let list = [panel_inner[0], panel_inner[1], list_w, panel_inner[3]];
    // `_scrollbar`: `Width.Set(20f)` + `MaxWidth 20` (`UIScrollbar.cs:58-59`),
    // `HAlign = 1f` (`:57`), `Height (0, 1)` (`:56`).
    let scrollbar = uistate::resolve(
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
    );
    // The header: `HAlign 0.5`, `Top -40`, `SetPadding(15)`, no Width/Height —
    // `SetText`'s minimums size it (`:59-64`, `UITextPanel.cs:132-134`).
    let header = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-40.0), // `uITextPanel.Top.Set(-40f, 0f)` (`:61`)
        Style::px(0.0),   // no Width set — the hint is 0 wide
        Style::px(0.0),   // no Height set
        0.5,              // `uITextPanel.HAlign = 0.5f` (`:60`)
        0.0,
        // `MinWidth = _textSize.X + PaddingLeft + PaddingRight`
        // (`UITextPanel.cs:133`): `header_w * 0.8 + 15 + 15`.
        header_w * 0.8 + 30.0,
        // `MinHeight = (32 if large)*scale + PaddingTop + PaddingBottom`
        // (`UITextPanel.cs:134`): `32*0.8 + 30`.
        32.0 * 0.8 + 30.0,
        root[2],
        [0.0; 4],
    );
    // `_backPanel`: `Width (-10, 0.5)`, `Height 50`, `VAlign 1`, `Top -45`
    // (`:66-69`) — bottom of the root, 45 px up.
    let back = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-45.0),
        Style::new(-10.0, 0.5),
        Style::px(50.0),
        0.0,
        1.0,
        0.0,
        0.0,
        root[2],
        [0.0; 4],
    );
    // `_newPanel`: `CopyStyle(back)` + `HAlign 1` (`:77-78`).
    let new = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-45.0),
        Style::new(-10.0, 0.5),
        Style::px(50.0),
        1.0,
        1.0,
        0.0,
        0.0,
        root[2],
        [0.0; 4],
    );
    Layout {
        root,
        panel,
        list,
        scrollbar,
        header,
        back,
        new,
        // A freshly built screen is unscrolled; the wheel and the scrollbar
        // write the offset through [`Layout::with_scroll`], the App snapshots
        // it through [`Layout::with_drawn_scroll`].
        scroll: 0.0,
        drawn_scroll: None,
    }
}

/// The detached `UIList` width: `Width.Set(0f, 1f)` (`:50`, `:96`) over the
/// panel inner — 626 at 1600x900.
pub fn detached_list_width(screen: Vec2) -> f32 {
    uistate::inner(panel_rect(root_rect(screen)), PANEL_PADDING)[2]
}

/// The `UIList` content height (`UIList.cs:120-128`): every row's outer height
/// plus one `ListPadding` per row (`:122`'s per-item `num2`; the single-row list
/// drops it). N cards = N*(96+5); one card = 96; none = 0. The shared port is
/// `uistate::list_total_height`; the uniform-height closed form below is its
/// exact sum (`n*(CARD_H+5)` for n≥2) without the per-draw allocation — the
/// `scrollbar_branch_attaches_at_six_cards` witness pins the equivalence.
pub fn list_content_height(cards: usize) -> f32 {
    match cards {
        0 => 0.0,
        1 => CARD_H,
        n => n as f32 * CARD_PITCH,
    }
}

/// `UserInterface`'s wheel accumulator is XNA's raw counter, so one detent is
/// 120 units (`PlayerInput.cs:898-899` copies `ScrollWheelValue -
/// ScrollWheelValueOld` into `ScrollWheelDeltaForUI`) — and `UIList.ScrollWheel`
/// spends it 1:1 on `ViewPosition` (`UIList.cs:112`). The port's pointer machine
/// carries notches (winit `LineDelta`), so the px travel is `notches * 120`.
pub const WHEEL_STEP: f32 = 120.0;

/// The scroll range — `UIScrollbar.SetView`'s clamp upper bound
/// `maxViewSize - viewSize` (`UIScrollbar.cs:75`): the content height the
/// `UIList` reports (`UIList.cs:130-137`) minus the list's own inner height.
pub fn max_scroll(view_h: f32, content_h: f32) -> f32 {
    (content_h - view_h).max(0.0)
}

/// [`max_scroll`] as a clamp — `ViewPosition`'s setter (`UIScrollbar.cs:43-46`)
/// and `SetView` (`:75`) pin the offset into the same range.
pub fn clamp_scroll(scroll: f32, view_h: f32, content_h: f32) -> f32 {
    scroll.clamp(0.0, max_scroll(view_h, content_h))
}

/// `UIList.ScrollWheel` (`UIList.cs:107-114`): `_scrollbar.ViewPosition -=
/// evt.ScrollWheelValue`. The port's `delta` is in notches (positive = wheel
/// up), so one notch up walks the view back [`WHEEL_STEP`] px (`:112`'s `-=`),
/// clamped by `SetView` (`UIScrollbar.cs:75`).
pub fn scroll_wheel(scroll: f32, delta: i32, view_h: f32, content_h: f32) -> f32 {
    clamp_scroll(scroll - delta as f32 * WHEEL_STEP, view_h, content_h)
}

/// Whether the wheel reaches the list at `mouse` — `UserInterface.Update`
/// dispatches the wheel to `GetElementAt` (`:219-221`), and the `UIList`'s inner
/// list answers `ContainsPoint` with `true` (`UIList.cs:16-19`), so the whole
/// list rect (gaps included) scrolls. The attached `UIScrollbar` is a separate
/// element with no `ScrollWheel` override (`UIScrollbar.cs`), so a notch over
/// the bar bubbles to the panel/root and never scrolls the list (B5/F3). The
/// header panel is appended above the list and swallows the wheel over the
/// strip they share (`UICharacterSelect.cs:59-64`).
pub fn wheel_target(l: &Layout, _cards: usize, mouse: Vec2) -> bool {
    in_rect(mouse, l.list) && !in_rect(mouse, l.header)
}

/// What a press on the attached scrollbar does (`UIScrollbar.LeftMouseDown`,
/// `UIScrollbar.cs:126-143`): `(new view position, drag latch)`. `Some(offset)`
/// is the `_isDragging` half — `_dragYOffset = mouse.Y - handle.Y` (`:134-135`);
/// `None` is the track jump, which needs no latch (`:137-141`). `None` as a whole
/// means the press was not the scrollbar's (detached bar, or outside it).
pub fn scrollbar_press(l: &Layout, cards: usize, mouse: Vec2) -> Option<(f32, Option<f32>)> {
    let content_h = list_content_height(cards);
    if !scrollbar_attaches(l.list[3], content_h) || !in_rect(mouse, l.scrollbar) {
        return None;
    }
    // A08-0295 — `LeftMouseDown` calls `GetHandleRectangle()` at the LIVE
    // `_viewPosition` (`UIScrollbar.cs:132`; the wheel writes it immediately,
    // `UIList.cs:112-114`), not at the row snapshot `a11-cs-02-5` keeps.
    let handle = panel::scrollbar_handle_at(l.scrollbar, l.list[3], content_h, l.scroll);
    if in_rect(mouse, handle) {
        // `:134-135` — the grab keeps the pointer's offset inside the handle
        // and leaves `_viewPosition` untouched: keep the live (clamped) value,
        // never the stale drawn `input_scroll()`.
        return Some((l.scroll, Some(mouse.y - handle[1])));
    }
    // `:140` — a track press centres the handle under the pointer.
    Some((
        panel::scrollbar_jump_value(l.scrollbar, l.list[3], content_h, handle[3], mouse.y),
        None,
    ))
}

/// The drag frame (`UIScrollbar.DrawSelf`, `UIScrollbar.cs:109-112`): while
/// `_isDragging` the position follows the pointer with the latched offset.
pub fn scrollbar_drag(l: &Layout, cards: usize, drag_offset: f32, mouse_y: f32) -> f32 {
    let content_h = list_content_height(cards);
    panel::scrollbar_drag_value(l.scrollbar, l.list[3], content_h, drag_offset, mouse_y)
}

/// The `Recalculate` scrollbar branch's `CanScroll` half (`UICharacterSelect.cs:
/// 92/98`): `UIList.UpdateScrollbar` (`UIList.cs:130-136`) calls
/// `SetView(viewHeight, innerListHeight)`, whose clamp pins the view into
/// `[0, maxViewSize]` (`UIScrollbar.cs:78`) before `CanScroll` compares
/// (`UIScrollbar.cs:49`) — so the clamped-equal cases (empty list, one card, a
/// short list) never scroll and the 546 px view scrolls from 6 cards up
/// (Review Focus 3).
pub fn scrollbar_attaches(view_h: f32, content_h: f32) -> bool {
    panel::scrollbar_can_scroll(view_h.min(content_h), content_h)
}

/// The `Recalculate` branch itself (`UICharacterSelect.cs:88-106`): attaching
/// flips the list width to `Width.Set(-25f, 1f)` (`:102`) — the detached width
/// this `Layout` carries shrinks by 25 — and the scrollbar becomes a panel
/// child at `l.scrollbar`; detaching restores `Width.Set(0f, 1f)` (`:96`).
/// The branch is ported and unit-tested on a synthetic tall list, never
/// deleted (Review Focus 3).
pub fn attach_scrollbar(mut l: Layout, attached: bool) -> Layout {
    if attached {
        l.list[2] -= 25.0; // `:102`
    }
    l
}

/// The screen as `Recalculate` leaves it for `cards` cards: [`layout`] at the
/// detached width plus the [`scrollbar_attaches`] branch. `draw` and `card_hit`
/// both build the screen through this so their geometry agrees by construction
/// (Review Focus 2).
pub fn resolved_layout(screen: Vec2, header_w: f32, cards: usize) -> Layout {
    let l = layout(screen, header_w, detached_list_width(screen));
    attach_scrollbar(l, scrollbar_attaches(l.list[3], list_content_height(cards)))
}

/// A08-0294 — `UIScrollbar.SetView`'s PERSISTENT clamp (`UIScrollbar.cs:72-78`
/// via `UIList.UpdateScrollbar`, `UIList.cs:130-137`): the stored
/// `_viewPosition` (`App.front_scroll`) is pinned into `[0, maxViewSize -
/// viewSize]` on every `Recalculate`, so a shrunken list (Delete) or a taller
/// window does not leave a stale deep offset that reappears when it grows.
/// The `UIList`'s view height is the panel's inner height, which never depends
/// on `header_w` (the header is a sibling element).
pub fn clamp_persisted_scroll(scroll: f32, screen: Vec2, cards: usize) -> f32 {
    let l = resolved_layout(screen, 0.0, cards);
    clamp_scroll(scroll, l.list[3], list_content_height(cards))
}

// --- Card geometry -------------------------------------------------------------

/// One card's geometry (Review Focus 2's single layout function). `row_rect` is
/// the card list's rect — the `UIList` the 96 px rows stack in — and `index`
/// picks the row: card i sits at `(list.x, list.y + i*101, list.w, 96)` (the
/// 96 px card, `UICharacterListItem.cs:61`, plus one 5 px `ListPadding` per row,
/// `UICharacterSelect.cs:52`). Every button/label/panel below derives from that
/// one rect, so the hit-tests and the draw cannot drift apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardLayout {
    /// The card `UIPanel` itself — `Width (0, 1)`, `Height 96`, `SetPadding(6)`
    /// (`:61-63`).
    pub card: [f32; 4],
    /// `UICharacter` 59x58, `Left 4` (`:66-67`, `UICharacter.cs:43-44`).
    pub preview: [f32; 4],
    /// `ButtonPlay` 22x22, `Left 4`, `VAlign 1` (`:71-79`).
    pub play: [f32; 4],
    /// `ButtonFavorite*` 22x22, `Left 28` (`:80-88`).
    pub favorite: [f32; 4],
    /// `ButtonRename` 22x22, `Left 52` — the no-cloud branch
    /// (`UICharacterListItem.cs:90-101`: `SocialAPI.Cloud == null` in the port,
    /// so the cloud slot is skipped and rename takes its position) (`a11-cs-01-1`).
    pub rename: [f32; 4],
    /// `ButtonDelete` 22x22, `HAlign 1` + `VAlign 1` (`:109-113`).
    pub delete: [f32; 4],
    /// The hover label, `Left num` where the ctor's `num` is
    /// 4 + 24*4 + 4 = 104 (`:71-127`), `Top -3`, `VAlign 1` (`:122-127`);
    /// the empty `UIText` is 0 wide and 16 tall (`UIText.cs:186-189`).
    pub label: [f32; 4],
    /// The delete hover label, `Left -30`, `HAlign 1`, `Top -3`, `VAlign 1`
    /// (`:128-133`) — its right edge is the anchor; the text grows leftward.
    pub delete_label: [f32; 4],
    /// `DrawBorderString` name position: `num + 6, dimensions.Y - 2` where `num`
    /// is the preview's right edge (`:322`, `:330`).
    pub name_pos: [f32; 2],
    /// The `Divider` strip at `(num, inner.Y + 21)`, stretched to the card's
    /// **outer** right edge (`:331` and the plan's correction — the width source
    /// is `GetDimensions()`, not the inner one), 8x4 texture.
    pub divider: [f32; 4],
    /// The life/mana panel: `num + 6, inner.Y + 29`, 200 px, the 27 px
    /// `InnerPanelBackground` height (`:332-335`).
    pub life_panel: [f32; 4],
    /// `TextureAssets.Heart` 22x22 at `+ (5, 2)` (`:336`).
    pub heart: [f32; 4],
    /// The life text: `+ 10 + 22` on x, `+3` on y (`:337-338`).
    pub life_text: [f32; 2],
    /// `vector2.X += 65`, then `Mana` 22x24 at `+ (5, 2)` (`:339-340`).
    pub mana_icon: [f32; 4],
    /// The mana text: `+ 10 + Mana.Width()` on x (22), `+3` on y (`:341-342`).
    pub mana_text: [f32; 2],
    /// The difficulty panel: `+ (200 + 5)`, 140 px — or 180 px under the
    /// Russian culture, which also pushes the play-time plate 40 px right
    /// (`:346-351`, `:378`).
    pub difficulty_panel: [f32; 4],
    /// The play-time panel: the rest of the inner width (`:372-375`).
    pub playtime_panel: [f32; 4],
}

/// The difficulty plate's width (`UICharacterListItem.cs:346-351`): 140 px, or
/// 180 px while the Russian culture is active. The play-time plate follows at
/// `+ (width + 5)` (`:378`).
fn difficulty_width(russian: bool) -> f32 {
    if russian {
        180.0
    } else {
        140.0
    }
}

/// Row `index`'s card geometry. See [`CardLayout`] for the field-by-field cites.
pub fn card_layout(row_rect: [f32; 4], index: usize) -> CardLayout {
    let shift = index as f32 * CARD_PITCH; // 96 px card + 5 px ListPadding
    let card = [row_rect[0], row_rect[1] + shift, row_rect[2], CARD_H]; // `:61-62`
    let inner = uistate::inner(card, CARD_PADDING); // `SetPadding(6)` (`:63`)
    let (ix, iy, iw) = (inner[0], inner[1], inner[2]);
    let bottom = iy + inner[3]; // the `VAlign 1` anchor

    // `this._playerPanel.Left.Set(4f, 0f)` (`:67`); the 59x58 `UICharacter`
    // (`UICharacter.cs:43-44`), Top unset (0).
    let preview = [ix + 4.0, iy, 59.0, 58.0];
    let preview_right = preview[0] + preview[2]; // DrawSelf's `num` (`:322`)

    // The ctor's `num` walk (`:71-127`) on the no-cloud branch
    // (`SocialAPI.Cloud == null`): 4 (play), +24 (favorite at 28), the cloud
    // `:90-101` block is skipped, +24 (rename at 52), +24 (the delete slot),
    // +4 -> the label at 80.
    let num = 4.0 + 24.0 * 3.0 + 4.0;
    // `UIText` is 16 tall at scale 1 and 0 wide while empty (`UIText.cs:186-189`).
    let label_h = 16.0;
    let label_y = bottom - label_h - 3.0; // `Top.Set(-3f)` + `VAlign 1`

    // `:346-351` / `:378` — the difficulty plate is 140 px, or 180 px under the
    // Russian culture, and the play-time plate starts `num3 + 5` after it. The
    // active culture is the process-wide `Language.ActiveCulture`
    // ([`crate::lang::active_culture`]) — the C# `GameCulture...IsActive`.
    let difficulty_w = difficulty_width(
        crate::lang::active_culture() == tr_core::localization::GameCulture::Russian,
    );

    CardLayout {
        card,
        preview,
        // The 22x22 image buttons, `VAlign 1` (`:73/:81/:94/:102/:111`).
        play: [ix + 4.0, bottom - 22.0, 22.0, 22.0],
        favorite: [ix + 28.0, bottom - 22.0, 22.0, 22.0],
        rename: [ix + 52.0, bottom - 22.0, 22.0, 22.0],
        // `HAlign = 1f` + `VAlign = 1f` (`:110-112`).
        delete: [ix + iw - 22.0, bottom - 22.0, 22.0, 22.0],
        label: [ix + num, label_y, 0.0, label_h],
        // `Left.Set(-30f)` + `HAlign 1` — the right edge anchors 30 px in.
        delete_label: [ix + iw - 30.0, label_y, 0.0, label_h],
        // `new Vector2(num + 6f, dimensions.Y - 2f)` (`:330`).
        name_pos: [preview_right + 6.0, preview[1] - 2.0],
        // `:331` — y = `innerDimensions.Y + 21f`, width to the card's OUTER
        // right (`GetDimensions()`), the 8x4 `Divider` scaled by `dx / 8f`.
        divider: [
            preview_right,
            iy + 21.0,
            card[0] + card[2] - preview_right,
            4.0,
        ],
        // `new Vector2(num + 6f, innerDimensions.Y + 29f)`, `num2 = 200f` (`:332-334`).
        life_panel: [preview_right + 6.0, iy + 29.0, 200.0, 27.0],
        // `vector2 + new Vector2(5f, 2f)`, the 22x22 Heart (`:336`).
        heart: [preview_right + 11.0, iy + 31.0, 22.0, 22.0],
        // `vector2.X += 10f + Heart.Width()` from the panel x, text `+3` (`:337-338`).
        life_text: [preview_right + 6.0 + 10.0 + 22.0, iy + 32.0],
        // `vector2.X += 65f`, `Mana` 22x24 at `+ (5, 2)` (`:339-340`).
        mana_icon: [preview_right + 6.0 + 32.0 + 65.0 + 5.0, iy + 31.0, 22.0, 24.0],
        // `vector2.X += 10f + Mana.Width()` — the retail sheet is 22 px wide
        // (`Images/Mana` decodes at 22x24), text `+3` (`:341-342`).
        mana_text: [preview_right + 6.0 + 32.0 + 65.0 + 10.0 + 22.0, iy + 32.0],
        // `vector.X += num2 + 5f`, `num3` = 140 (RU: 180, `:345-351`).
        difficulty_panel: [preview_right + 6.0 + 205.0, iy + 29.0, difficulty_w, 27.0],
        // `vector.X += num3 + 5f`, `num4 = inner right - vector4.X` (`:372-374`).
        playtime_panel: [
            preview_right + 6.0 + 205.0 + difficulty_w + 5.0,
            iy + 29.0,
            ix + iw - (preview_right + 6.0 + 205.0 + difficulty_w + 5.0),
            27.0,
        ],
    }
}

// --- Sort / colours / labels -----------------------------------------------------

/// `UICharacterSelect.UpdatePlayersList` (`UICharacterSelect.cs:146-157`):
/// favourite desc, then `LastPlayed` desc (`PlayerFileData.cs:38`'s
/// `lastTimePlayerWasSaved`, read by `player_file`), then Name, then filename.
/// The implementation lives in `save_list`; this re-export keeps one copy of
/// the chain — the App's re-list and the favourite toggle call it through this
/// path (Task 5).
pub use super::save_list::sort_players;

/// Hover colours (`MouseOver` `:294-300` / `MouseOut` `:302-308`): the card
/// background/border pair as pre-tint bytes — hover `(73,94,171)` /
/// `(89,116,213)`, rest `(63,82,151)*0.7` / `(89,116,213)*0.7` (XNA byte
/// truncation). Both colours pick through `ui::hover_pair`.
pub fn card_colors(hovered: bool) -> ([u8; 4], [u8; 4]) {
    (
        hover_pair(CARD_BG_REST, uistate::FADED_MOUSE_OVER_BG, hovered),
        hover_pair(CARD_BORDER_REST, CARD_BORDER_HOVER, hovered),
    )
}

/// `DrawSelf`'s difficulty switch (`UICharacterListItem.cs:353-370`): the
/// `UI.Softcore/Mediumcore/Hardcore/Creative` label and its colour
/// (`White` / `Main.mcColor` / `Main.hcColor` / `Main.creativeModeColor`).
pub fn difficulty_text(difficulty: u8) -> (String, [u8; 4]) {
    match difficulty {
        0 => (crate::lang::text("UI.Softcore"), [255, 255, 255, 255]),
        1 => (crate::lang::text("UI.Mediumcore"), uistate::MC_COLOR),
        2 => (crate::lang::text("UI.Hardcore"), uistate::HC_COLOR),
        3 => (crate::lang::text("UI.Creative"), uistate::CREATIVE_MODE_COLOR),
        // `UICharacterListItem.cs:351-371`'s switch has no default arm: a
        // difficulty outside 0..3 leaves `text2` as `""` (colour White).
        _ => (String::new(), [255, 255, 255, 255]),
    }
}

/// `DrawSelf`'s play-time string (`UICharacterListItem.cs:376-378`):
/// `num5 = Days*24 + Hours`, zero-padded to two digits when under 10, then
/// `playTime.ToString("\:mm\:ss")` — `"HH:MM:SS"` with the hours riding past
/// 24 into the day count. The card feeds it the saved `.plr` ticks (`B3`,
/// [`save_list::PlayerEntry::play_time_ticks`]).
pub fn playtime_text(total_seconds: u64) -> String {
    let days = total_seconds / 86_400;
    let hours = (total_seconds % 86_400) / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    let seconds = total_seconds % 60;
    let num5 = days * 24 + hours; // `:377`
    let pad = if num5 < 10 { "0" } else { "" }; // `:378`
    format!("{pad}{num5}:{minutes:02}:{seconds:02}")
}

// --- UICharacterListItem's missing halves (W4-d81 census row 17) ----------------
//
// The card geometry/colours/labels/hit table/draw are landed above; these port
// CompareTo, the rename-finish trim and the unplayable-name prefix.

/// `CompareTo` (`UICharacterListItem.cs:285-292`): another card compares by
/// `_orderInList` — the ctor's insertion index (`:49`, `:65`), the list's
/// build order, NOT the favourite/LastPlayed chain (that is
/// `UICharacterSelect.UpdatePlayersList`, [`sort_players`]).
pub fn compare_card_order(a: usize, b: usize) -> std::cmp::Ordering {
    a.cmp(&b) // `:289`
}

/// `OnFinishedSettingName` (`UICharacterListItem.cs:208-214`): the keyboard's
/// result is `name.Trim()` (`:210`) before `PlayerFileData.Rename` — C#
/// `string.Trim` strips Unicode whitespace both ends, like Rust's `trim`.
/// The rename itself + `menuMode = 10` + re-open are App flow (`:211-213`).
pub fn renamed_player_name(keyboard_result: &str) -> String {
    keyboard_result.trim().to_string() // `:210`
}

/// `StatusID.Search.GetName` (`ID/StatusID.cs:25-32` over
/// `IdDictionary.Create<StatusID, int>`, `ReLogic.Reflection/IdDictionary.cs:
/// 84-94` — the public static int fields' names keyed by value). `GetName`
/// throws on an unknown id (`IdDictionary.cs:45`); the port maps only the
/// seven declared ids and returns `None` otherwise.
pub fn load_status_name(status: i32) -> Option<&'static str> {
    Some(match status {
        0 => "Ok",                // `StatusID.cs:25`
        1 => "LaterVersion",      // `:26`
        2 => "UnknownError",      // `:27`
        3 => "EmptyFile",         // `:28`
        4 => "DecryptionError",   // `:29`
        5 => "BadSectionPointer", // `:30`
        6 => "BadFooter",         // `:31`
        _ => return None,
    })
}

/// `DrawSelf`'s name line (`UICharacterListItem.cs:324-330`): an Ok
/// `loadStatus` draws the plain name in White; anything else prefixes
/// `"(" + StatusID.Search.GetName(loadStatus) + ") "` (`:328`) and draws Gray.
/// Returns `(text, is_gray)`; the draw picks [`GRAY`] on `!playable` or a
/// non-zero status (D3-4).
pub fn card_name_text(name: &str, load_status: i32) -> (String, bool) {
    if load_status == 0 {
        (name.to_string(), false) // `:323-324`, Color.White
    } else {
        let status = load_status_name(load_status).unwrap_or("");
        (format!("({status}) {name}"), true) // `:327-328`, Color.Gray
    }
}

/// The hover-label table (`UICharacterListItem.cs:140-194`): the `UI.*` string
/// a hovered button shows. The favourite arm flips (`:146-156`), the cloud arm
/// flips on `_data.IsCloudSave` (`CloudMouseOver`, `:158-168`) and the delete
/// arm is the favourited gate's label (`DeleteMouseOver`, `:175-185`) — drawn
/// on the right-hand [`CardLayout::delete_label`], not the left one.
///
/// The port's cards carry no cloud flag (`PlayerEntry` is always local,
/// `a11-cs-01-1`), so [`button_label`] fixes `is_cloud_save = false`
/// (`UI.MoveToCloud`); [`button_label_with_cloud`] keeps the full C# table.
pub fn button_label(button: usize, is_favorite: bool) -> String {
    button_label_with_cloud(button, is_favorite, false)
}

/// [`button_label`] with the `CloudMouseOver` branch (`:160-167`):
/// `_data.IsCloudSave` selects `UI.MoveOffCloud` (`:162`) or `UI.MoveToCloud`
/// (`:166`).
pub fn button_label_with_cloud(
    button: usize,
    is_favorite: bool,
    is_cloud_save: bool,
) -> String {
    match button {
        BUTTON_PLAY => crate::lang::text("UI.Play"), // `UI.Play` (`:172`)
        BUTTON_FAVORITE => {
            if is_favorite {
                crate::lang::text("UI.Unfavorite") // `UI.Unfavorite` (`:150`)
            } else {
                crate::lang::text("UI.Favorite") // `UI.Favorite` (`:154`)
            }
        }
        BUTTON_CLOUD => {
            if is_cloud_save {
                crate::lang::text("UI.MoveOffCloud") // `UI.MoveOffCloud` (`:162`)
            } else {
                crate::lang::text("UI.MoveToCloud") // `UI.MoveToCloud` (`:166`)
            }
        }
        BUTTON_RENAME => crate::lang::text("UI.Rename"), // `UI.Rename` (`:143`)
        BUTTON_DELETE => {
            if is_favorite {
                crate::lang::text("UI.CannotDeleteFavorited") // `UI.CannotDeleteFavorited` (`:179`)
            } else {
                crate::lang::text("UI.Delete") // `UI.Delete` (`:183`)
            }
        }
        _ => String::new(),
    }
}

// The sheet index into `Lookups::card_buttons` (assets.rs:956-963 —
// `[ButtonPlay, ButtonFavoriteActive, ButtonFavoriteInactive, ButtonRename,
// ButtonDelete]`) for the `BUTTON_*` ctor ordinals above — the key of
// [`button_label`]'s table — is `ui::cards::button_sheet`: the favourite owns
// two sheets, so the rename ordinal (3) lands on sheet 3 and the delete on
// sheet 4. Indexing the array with a raw ordinal drew the wrong sprite
// (Task 3b review fix 1), so every card button draw resolves its sheet there.
// The cloud button has no `card_buttons` sheet and is not created under
// `SocialAPI.Cloud == null`; `Lookups::card_cloud` stays unused.

// --- Hit-testing -----------------------------------------------------------------

/// What a click does (`UICharacterSelect.cs:108-121`, `UICharacterListItem.cs:
/// 196-254` + the card handlers). `Play` reaches the App only for a playable
/// entry (`loadStatus == Ok`, `:258`); `Rename` opens the virtual keyboard with
/// `Lang.menu[45]` "Enter Character Name:" (`:200`); `Delete` routes to the
/// Task 5 confirm (`menuMode = 5`, `:250`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardAction {
    Play(usize),
    ToggleFavorite(usize),
    Rename(usize),
    Delete(usize),
    /// The favourited card's delete click: `:114-117` never *subscribes* the
    /// handler, so the click is dead — the hit-test surfaces that as
    /// `DeleteBlocked` instead of skipping the button (Review Focus 4), and the
    /// `Cannot Delete (Favorited)` label already explains why.
    DeleteBlocked,
    New,
    Back,
    /// `OnLeftDoubleClick` → `PlayGame` (`UICharacterListItem.cs:68-69`): the
    /// second press of the same card inside 500 ms.
    DoubleClickPlay(usize),
}

/// The screen's snap points: every card button (`UICharacterListItem.cs:135-138`):
/// each present button calls `SetSnapPoint("Play"|"Favorite"|"Rename"|"Delete",
/// orderInList)` (the cloud `:99` exists only when `SocialAPI.Cloud != null`,
/// absent in the port) with the default centre anchor and zero offset
/// (`UIElement.cs:128-139`, `SnapPoint.cs:19-25`). `orderInList` is the card's
/// row index (`UICharacterSelect.cs:152-156`: `new UICharacterListItem(item,
/// num++)`), not the element id; the returned table is keyed by the button's
/// hit-table id ([`select_hit::card_part`]) and ordered per card in
/// `UICharacterListItem` append order (`:67-121`: Play, Favorite, Rename,
/// Delete), so `ui::snap::get_snap_points_all` reproduces the C#
/// `GetSnapPoints()` pre-order.
///
/// Screen level (`UICharacterSelect.cs:73`/`:83`): the Back panel registers
/// `SetSnapPoint("Back", 0)` and then the SAME panel overwrites it with
/// `SetSnapPoint("New", 0)` (`:83` names `uITextPanel2`, the Back panel, not
/// the New panel; `UIElement.SetSnapPoint` assigns the single `_snapPoint`
/// field, `UIElement.cs:128-139`). The live C# table therefore carries one
/// screen-level point — `"New"` id 0, anchored at the Back panel's centre —
/// appended after every card's points (the root's child order, `:48-85`).
///
/// The link lattice (`UICharacterSelect.SetupGamepadPoints`, `:219-310`)
/// still waits on the unported `UILinkPointNavigator`
/// (`ui/snap.rs` module note).
pub fn card_snap_points(cards: usize) -> Vec<(u32, super::snap::SnapPoint)> {
    let mut out = Vec::with_capacity(cards * 4 + 1);
    for i in 0..cards {
        let order = i as i32;
        out.push((
            select_hit::card_part(i, select_hit::PART_PLAY),
            super::snap::SnapPoint::set("Play", order, None, None),
        ));
        out.push((
            select_hit::card_part(i, select_hit::PART_FAVORITE),
            super::snap::SnapPoint::set("Favorite", order, None, None),
        ));
        out.push((
            select_hit::card_part(i, select_hit::PART_RENAME),
            super::snap::SnapPoint::set("Rename", order, None, None),
        ));
        out.push((
            select_hit::card_part(i, select_hit::PART_DELETE),
            super::snap::SnapPoint::set("Delete", order, None, None),
        ));
    }
    // `UICharacterSelect.cs:73`/`:83`: "Back" is overwritten by "New" on the
    // same Back panel (`UIElement.cs:128-139`). Keyed by the BACK element so
    // the point calculates against the Back panel's rect, exactly as the C#
    // `SnapPoint.Calculate(uITextPanel2)` does.
    out.push((
        select_hit::BACK,
        super::snap::SnapPoint::set("New", 0, None, None),
    ));
    out
}

/// The screen's click table. `favorites` carries one flag per card — the
/// delete gate needs it (Review Focus 4), so it replaces the plan's bare
/// `cards: usize` (the count is `favorites.len()`). Returns `(hovered card,
/// action)`: a card body without a button is `(Some(i), None)`; `Back`/`New`
/// come back without a card. The caller passes a [`resolved_layout`] so the
/// attached-scrollbar card widths agree with the draw. A `double_click` press
/// resolves to the card's `DoubleClickPlay` — `UICharacterListItem.cs:68-69`'s
/// `OnLeftDoubleClick += PlayGame`, which fires on the second press of the same
/// element inside 500 ms and is the only double-click user in 1.4.5.8.
///
/// The order is `ui::framework::get_element_at` (`UIElement.cs:324-352`): the
/// elements are listed in the source's **append** order — the card bodies,
/// their extra preview/label children and their buttons (`UICharacterListItem.cs:
/// 66-133`), then the header (`UICharacterSelect.cs:59-64`), then Back (`:75`),
/// then New (`:84`) — and the reverse walk makes the last-appended element take
/// the click, so wherever the rects overlap (the last card's rows run under the
/// fat buttons once the list scrolls, 6+ players) it is theirs, not the card's
/// (Task 3b review fix 2). New and Back are disjoint, so their relative order is
/// cosmetic; inside a card the buttons are disjoint too, and they precede the
/// body they sit on.
pub fn card_hit(
    l: &Layout,
    favorites: &[bool],
    mouse: Vec2,
    double_click: bool,
) -> (Option<usize>, Option<CardAction>) {
    let table = elements(l, favorites);
    let Some(id) = super::framework::get_element_at(&table, mouse) else {
        return (None, None);
    };
    card_action_at(&table, favorites, id, double_click)
}

/// The C# `ClickEvent(lastDown)` target (`UserInterface.cs:249-253`): the action
/// for the element `id` that took the press, without re-hitting the release
/// pointer. A press on the card body and a release over a child button stays
/// the body's `(Some(card), None)` — the panel has no `OnLeftClick`
/// (`UICharacterListItem.cs:50-139`). A stale `id` not in the live table
/// resolves to `(None, None)`.
pub fn card_hit_id(
    l: &Layout,
    favorites: &[bool],
    id: u32,
    double_click: bool,
) -> (Option<usize>, Option<CardAction>) {
    let table = elements(l, favorites);
    if !table.iter().any(|e| e.id == id) {
        return (None, None);
    }
    card_action_at(&table, favorites, id, double_click)
}

/// The hit-table walk shared by [`card_hit`] and [`card_hit_id`]: the clicked
/// element `id` in the screen's append-ordered table.
fn card_action_at(
    table: &[super::framework::Element],
    favorites: &[bool],
    id: u32,
    double_click: bool,
) -> (Option<usize>, Option<CardAction>) {
    // The header has no subscribed handler (`UICharacterSelect.cs:59-64`); its
    // append position makes it topmost over the list's top strip, so the click
    // is dead.
    if id == select_hit::HEADER {
        return (None, None);
    }
    if id == select_hit::NEW {
        return (None, Some(CardAction::New)); // `NewCharacterClick` (`:108-114`)
    }
    if id == select_hit::SCROLLBAR {
        // The attached bar is its own target (`UIScrollbar.LeftMouseDown`,
        // `UIScrollbar.cs:126-143`) — never a card action.
        return (None, None);
    }
    if id == select_hit::BACK {
        return (None, Some(CardAction::Back)); // `GoBackClick` (`:116-120`)
    }
    // The cloud button (`UICharacterListItem.cs:90-100`) is created only when
    // `SocialAPI.Cloud != null`; the port has no cloud account, so the button
    // is absent (`a11-cs-01-1`, `docs/ANALYSIS.md` "No cloud favourite
    // buttons, Rename at card Left 52") and rename owns its position.
    // The card's extra children (`UICharacterListItem.cs:66-133`), appended
    // after the five-part block: the 59x58 `UICharacter` preview and its two
    // hover labels. A preview double-click is its own `PlayGame` subscription
    // (`:68`); the labels have no handler, so their event only bubbles to the
    // card and never plays (`PlayGame` requires `listeningElement ==
    // evt.Target`, `:258`).
    let extra_base = select_hit::card_extra(0, favorites.len(), 0);
    if id >= extra_base {
        let card = ((id - extra_base) / select_hit::EXTRA_PARTS) as usize;
        let slot = (id - extra_base) % select_hit::EXTRA_PARTS;
        if slot == select_hit::EXTRA_PREVIEW && double_click {
            return (Some(card), Some(CardAction::DoubleClickPlay(card)));
        }
        return (Some(card), None);
    }
    // The child→parent bubble (`UIElement.cs:444-447`): a click on one of the
    // card's buttons is raised on the button and then on its `UICharacterListItem`
    // panel, so the chain's last id is the card that owns the part.
    let chain = super::framework::bubble_chain(table, id);
    let panel = *chain.last().expect("the chain starts at the hit id");
    let card = ((panel - select_hit::CARD_BASE) / select_hit::PARTS) as usize;
    let part = (id - select_hit::CARD_BASE) % select_hit::PARTS;
    if part == select_hit::PART_BODY {
        if double_click {
            return (Some(card), Some(CardAction::DoubleClickPlay(card)));
        }
        return (Some(card), None);
    }
    let action = match part {
        select_hit::PART_PLAY => Some(CardAction::Play(card)),
        select_hit::PART_FAVORITE => Some(CardAction::ToggleFavorite(card)),
        select_hit::PART_RENAME => Some(CardAction::Rename(card)),
        // The favourite-gated delete returns `DeleteBlocked` rather than
        // nothing (Review Focus 4).
        _ if favorites.get(card).copied().unwrap_or(false) => Some(CardAction::DeleteBlocked),
        _ => Some(CardAction::Delete(card)),
    };
    (Some(card), action)
}

/// The screen's flat element list in the C#'s append order. The rows carry the
/// `UIList`'s viewport: `GetElementAt` cannot descend into a row whose ancestors
/// do not contain the point (`UIElement.cs:327-341`) and the draw clips at the
/// same rect (`OverflowHidden`, `:222-237`), so a row scrolled fully past the
/// list's bottom edge is neither painted nor clickable, while a row straddling
/// the edge is half-painted and still hit above it.
fn elements(l: &Layout, favorites: &[bool]) -> Vec<super::framework::Element> {
    let mut out = Vec::with_capacity(
        favorites.len() * (select_hit::PARTS + select_hit::EXTRA_PARTS + 1) as usize + 3,
    );
    // The rows ride on the translated inner list (`UIList.cs:181`); the
    // viewport stays the `UIList`'s own rect (`UIList.cs:59`). The hit table
    // uses the LAST DRAWN offset when the App snapshotted one (`a11-cs-02-5`).
    let rows = l.input_list();
    for i in 0..favorites.len() {
        let c = card_layout(rows, i);
        // The body first: the buttons are the card's appended children
        // (`UICharacterListItem.cs:71-121`), so the reverse walk tests them
        // before the panel they sit on. Each button carries the panel as its
        // `Parent` so a click on one bubbles to the card (`UIElement.cs:444-447`).
        let body = select_hit::card_part(i, select_hit::PART_BODY);
        out.push(super::framework::Element::row(c.card, body, l.list));
        // The preview (`:66-70`) is the ctor's first child; it owns its own
        // double-click (`:68`) but bubbles single clicks to the card.
        out.push(super::framework::Element::row_child(
            c.preview,
            select_hit::card_extra(i, favorites.len(), select_hit::EXTRA_PREVIEW),
            body,
            l.list,
        ));
        out.push(super::framework::Element::row_child(
            c.play,
            select_hit::card_part(i, select_hit::PART_PLAY),
            body,
            l.list,
        ));
        out.push(super::framework::Element::row_child(
            c.favorite,
            select_hit::card_part(i, select_hit::PART_FAVORITE),
            body,
            l.list,
        ));
        out.push(super::framework::Element::row_child(
            c.rename,
            select_hit::card_part(i, select_hit::PART_RENAME),
            body,
            l.list,
        ));
        out.push(super::framework::Element::row_child(
            c.delete,
            select_hit::card_part(i, select_hit::PART_DELETE),
            body,
            l.list,
        ));
        // The two hover labels (`:123-133`) are appended last. Their rects are
        // the empty-`UIText` zero-width bounds (`UIText.cs:186-189`); the flat
        // table has no live text metrics, so they never capture a click here —
        // they exist to keep the preview/body identities distinct, and map to
        // the card's dead single/double click.
        out.push(super::framework::Element::row_child(
            c.label,
            select_hit::card_extra(i, favorites.len(), select_hit::EXTRA_LABEL),
            body,
            l.list,
        ));
        out.push(super::framework::Element::row_child(
            c.delete_label,
            select_hit::card_extra(i, favorites.len(), select_hit::EXTRA_DELETE_LABEL),
            body,
            l.list,
        ));
    }
    // The header is appended after the container (the list/cards) and before
    // Back/New (`UICharacterSelect.cs:59-64`), so it wins the ~3.6 px overlap
    // over the first card's top; the reverse walk below reproduces that order.
    out.push(super::framework::Element::hit(l.header, select_hit::HEADER));
    out.push(super::framework::Element::hit(l.back, select_hit::BACK));
    out.push(super::framework::Element::hit(l.new, select_hit::NEW));
    out
}

/// The element under the pointer — `UIElement.GetElementAt` (`:324-352`).
pub fn hit_element(l: &Layout, favorites: &[bool], mouse: Vec2) -> Option<u32> {
    // The attached `UIScrollbar` is appended after the list (`Recalculate`,
    // `UICharacterSelect.cs:92-106`); `UIElement.ContainsPoint` is its whole
    // 20x546 rect (`UIElement.cs:360-363`), so the track is the bar's target
    // too (A08-0298). The handle-only sound/alpha probe stays [`scrollbar_hit`].
    if let Some(bar) = scrollbar_element_hit(l, favorites.len(), mouse) {
        return Some(bar);
    }
    super::framework::get_element_at(&elements(l, favorites), mouse)
}

/// The attached scrollbar's `GetElementAt` identity (`select_hit::SCROLLBAR`)
/// anywhere on its rect — `UIScrollbar` does not override `ContainsPoint`
/// (`UIElement.cs:360-363`), so C# returns the bar on the track as well as on
/// the handle (A08-0298).
pub fn scrollbar_element_hit(l: &Layout, cards: usize, mouse: Vec2) -> Option<u32> {
    let content_h = list_content_height(cards);
    if !scrollbar_attaches(l.list[3], content_h) {
        return None;
    }
    in_rect(mouse, l.scrollbar).then_some(select_hit::SCROLLBAR)
}

/// Whether `mouse` is over the attached bar's handle at the explicit `scroll`
/// — `UIScrollbar.GetHandleRectangle()` (`UIScrollbar.cs:85-94`) at the live
/// `_viewPosition` for `DrawSelf`'s `_isHoveringOverHandle` latch and handle
/// tint (`:114-123`), or at the drawn snapshot for the input pass. `false`
/// when the bar is detached (`Recalculate`, `UICharacterSelect.cs:88-106`).
pub fn scrollbar_handle_hovered_at(l: &Layout, cards: usize, scroll: f32, mouse: Vec2) -> bool {
    let content_h = list_content_height(cards);
    if !scrollbar_attaches(l.list[3], content_h) {
        return false;
    }
    let handle = panel::scrollbar_handle_at(l.scrollbar, l.list[3], content_h, scroll);
    in_rect(mouse, handle)
}

/// The attached scrollbar handle's hit id (`select_hit::SCROLLBAR`) when the
/// pointer is inside it — the input pass's handle probe at the drawn offset
/// (`a11-cs-02-5`; `UIScrollbar.cs:113-120`). The bar's GetElementAt identity
/// is wider ([`scrollbar_element_hit`]); this handle-only form drives the
/// handle sound-12 edge and the `scrollbar_handle_tint` alpha.
pub fn scrollbar_hit(l: &Layout, cards: usize, mouse: Vec2) -> Option<u32> {
    scrollbar_handle_hovered_at(l, cards, l.input_scroll(), mouse).then_some(select_hit::SCROLLBAR)
}

/// The rect of the element `id` in the live hit table — the press-time
/// `LastDown` rect the release's `ContainsPoint` compares
/// (`UserInterface.cs:246`).
pub fn element_rect(l: &Layout, favorites: &[bool], id: u32) -> Option<[f32; 4]> {
    elements(l, favorites)
        .into_iter()
        .find(|e| e.id == id)
        .map(|e| e.rect)
}

/// The flat form of [`card_hit`]: just the action, if any.
pub fn hit(l: &Layout, favorites: &[bool], mouse: Vec2) -> Option<CardAction> {
    card_hit(l, favorites, mouse, false).1
}

// --- Draw ------------------------------------------------------------------------

/// The card pieces shared with `ui/world_select.rs` (the mirrored
/// `UIWorldListItem` card): the `UITextPanel` styles, the 3-piece
/// `DrawPanel` info panel (`UICharacterListItem.cs:310-315`), the image
/// button and the ctor-order-to-sheet mapper. `inner_panel_rects` stays
/// re-exported — it was this module's pub surface before the dedup.
pub use super::cards::inner_panel_rects;

use super::cards::{button_sheet, draw_card_button, draw_inner_panel, fat_button_style, header_style};

/// The preview inputs the card derives from the entry's `.plr` appearance: the
/// female composite-row flag (`Player.Male` inverted, `Player.cs:3405-3409`)
/// and the hairstyle (`TextureAssets.PlayerHair[hair]`). Pure so K4-3's
/// variant mapping is unit-testable without a live `SpriteRenderer`.
fn preview_variant_inputs(appearance: &save_list::Appearance) -> (bool, i32) {
    (
        !crate::ui::char_creation::is_male(appearance.skin_variant),
        appearance.hair,
    )
}

/// A5-C0109 — the per-variant part of the card preview read straight from the
/// pre-cached `Lookups` player/hair tables (the C#
/// `TextureAssets.Players[skinVar, part]` / `PlayerHair[style]` arrays) over a
/// clone of the once-built global `PlayerAssets` (armor/accessory/coat
/// tables), mirroring the creation screen's `variant_preview_parts` (A08-0293)
/// instead of rebuilding `variant_player_assets` (hundreds of `format!` +
/// hash lookups) every frame per card.
fn build_card_preview_assets(
    lookups: &assets::Lookups,
    globals: &crate::render::entities::PlayerAssets,
    variant: u8,
    hair: i32,
) -> crate::render::entities::PlayerAssets {
    let sheets = lookups.player_sheets.get(variant as usize);
    let part = |p: usize| sheets.and_then(|s| s.get(p).copied().flatten());
    let mut a = globals.clone();
    a.head = part(0);
    a.eye_whites = part(1);
    a.eyes = part(2);
    // `torso` keeps the base's 80x224 crop (the two columns `torso_cell`
    // reaches), mapped onto the variant sheet's uv rect (`merge_variant_assets`).
    a.torso = part(3).map(|t| {
        let du = (t.uv[2] - t.uv[0]) / t.w.max(1.0);
        let dv = (t.uv[3] - t.uv[1]) / t.h.max(1.0);
        crate::render::BgTex {
            uv: [t.uv[0], t.uv[1], t.uv[0] + 80.0 * du, t.uv[1] + 224.0 * dv],
            w: 80.0,
            h: 224.0,
        }
    });
    a.torso_undershirt = part(4);
    a.undershirt = part(5);
    a.shirt = part(6);
    a.arm = part(7);
    a.under_arm = part(8);
    a.arm_hand = part(9);
    a.legs = part(10);
    a.pants = part(11);
    a.shoes = part(12);
    a.arm_shirt = part(13);
    a.eyelid = part(15);
    let hair_idx = usize::try_from(hair).ok();
    a.hair = hair_idx.and_then(|i| lookups.player_hair_sheets.get(i).copied().flatten());
    a.hair_alt =
        hair_idx.and_then(|i| lookups.player_hair_alt_sheets.get(i).copied().flatten());
    a
}

/// A5-C0109 — memoized [`build_card_preview_assets`] per
/// `(globals, lookups, variant, hair)`: the character list is static, so each
/// card's merged `PlayerAssets` is built once instead of every frame.
fn with_card_preview_assets<R>(
    lookups: &assets::Lookups,
    globals: &crate::render::entities::PlayerAssets,
    variant: i32,
    hair: i32,
    f: impl FnOnce(&crate::render::entities::PlayerAssets) -> R,
) -> R {
    struct Entry {
        key: (usize, usize, usize, u8, i32),
        assets: crate::render::entities::PlayerAssets,
    }
    const CAP: usize = 64;
    thread_local! {
        static CACHE: std::cell::RefCell<Vec<Entry>> = std::cell::RefCell::new(Vec::new());
    }
    let v = variant.clamp(0, 11) as u8;
    let key = (
        globals as *const _ as usize,
        lookups.player_sheets.as_ptr() as usize,
        lookups.player_hair_sheets.as_ptr() as usize,
        v,
        hair,
    );
    CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some(idx) = cache.iter().position(|e| e.key == key) {
            return f(&cache[idx].assets);
        }
        if cache.len() >= CAP {
            cache.remove(0);
        }
        cache.push(Entry {
            key,
            assets: build_card_preview_assets(lookups, globals, v, hair),
        });
        f(&cache.last().expect("just pushed").assets)
    })
}

/// A5-C0523 — `UIList.UIInnerList.DrawChildren` (`UIList.cs:21-34`) draws a
/// child only when its AABB collides with the list's own rect. Cards share
/// the list's x/width, so the vertical overlap is the whole test.
fn card_intersects_list(list: [f32; 4], card: [f32; 4]) -> bool {
    card[1] < list[1] + list[3] && card[1] + card[3] > list[1]
}

/// The card hover `UserInterface.Update`'s `GetElementAt` produces
/// (`UserInterface.cs:206-215`): the header/Back/New are appended above the
/// list (`UICharacterSelect.cs:59-84`) and the scrollbar is a `_containerPanel`
/// child only while `_scrollbar.CanScroll` (`:92-103`) — a detached scrollbar
/// is not in the tree (the port still resolves its attach rect, [`layout`]),
/// so the right 20 px of a card stay the card's own hover.
fn card_hovered(l: &Layout, cards: usize, card: [f32; 4], mouse: Vec2) -> bool {
    let scrollbar_attached = scrollbar_attaches(l.list[3], list_content_height(cards));
    in_rect(mouse, card)
        && in_rect(mouse, l.list)
        && !in_rect(mouse, l.header)
        && !in_rect(mouse, l.back)
        && !in_rect(mouse, l.new)
        && !(scrollbar_attached && in_rect(mouse, l.scrollbar))
}

/// Which card button owns the pointer while the card is `hovered` (ctor order,
/// `:73-121`; no cloud button under `SocialAPI.Cloud == null`). Delete keeps
/// its own right-hand [`CardLayout::delete_label`].
fn hovered_card_button(mouse: Vec2, hovered: bool, c: &CardLayout) -> Option<usize> {
    if !hovered {
        return None;
    }
    if in_rect(mouse, c.play) {
        Some(BUTTON_PLAY)
    } else if in_rect(mouse, c.favorite) {
        Some(BUTTON_FAVORITE)
    } else if in_rect(mouse, c.rename) {
        Some(BUTTON_RENAME)
    } else if in_rect(mouse, c.delete) {
        Some(BUTTON_DELETE)
    } else {
        None
    }
}

/// The hover flags `draw_card` paints from (`(card hovered, hovered button)`):
/// `UserInterface.Update` raises MouseOver in `GetElementAt` (`:206-215`)
/// BEFORE `UIList.DrawSelf` lifts the rows to the live scroll (`UIList.cs:
/// 179-186`), so the hover is resolved at the LAST DRAWN offset
/// ([`Layout::input_list`], the same snapshot the input pass tests,
/// `a11-cs-02-5`) while the card itself is painted at the live
/// [`Layout::inner_list`] offset (c22175/c22176).
fn hover_state(l: &Layout, cards: usize, index: usize, mouse: Vec2) -> (bool, Option<usize>) {
    let c_in = card_layout(l.input_list(), index);
    let hovered = card_hovered(l, cards, c_in.card, mouse);
    (hovered, hovered_card_button(mouse, hovered, &c_in))
}

/// The pet dummy's sprite top-left for the `UICharacter` preview
/// (`UICharacter.cs:139-147` + the generic `DrawProjDirect` draw,
/// `Main.cs:30888-30890`): the dummy's hitbox `hitbox.0 x hitbox.1`
/// (`projectile.width/height`) sits at `anchor + (20, 42 - height)` and the
/// sprite frame (`frame.0 x frame.1`, the `proj_frame` row) is centred on the
/// dummy's `Center` (`origin = frame.Size() / 2`).
fn pet_preview_sprite_top_left(
    anchor: [f32; 2],
    hitbox: (f32, f32),
    frame: (f32, f32),
) -> [f32; 2] {
    let dummy = crate::ui::char_creation::preview_pet_position(anchor, hitbox.1);
    let center = [
        dummy[0] + hitbox.0 * 0.5,
        dummy[1] + hitbox.1 * 0.5,
    ];
    [center[0] - frame.0 * 0.5, center[1] - frame.1 * 0.5]
}

/// One card, in the source's z-order (`UIElement.cs:199-230`): the card's own
/// `DrawSelf` first (the `UIPanel` slice, then the name/divider/info-panel
/// extras of `:317-380`), then the appended children — the preview and the
/// buttons/labels.
fn draw_card(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    globals: &crate::render::entities::PlayerAssets,
    l: &Layout,
    cards: usize,
    index: usize,
    entry: &save_list::PlayerEntry,
    mouse: Vec2,
    time: f32,
) {
    let c = card_layout(l.inner_list(), index);
    // The hover is the ELEMENT under the pointer: `UserInterface.Update` raises
    // MouseOver on exactly one `GetElementAt` hit (`UserInterface.cs:206-215`),
    // so the header/Back/New chrome that overlaps a card keeps it unhovered
    // (`a11-cs-01-5`) and the attached scrollbar takes its own strip, while a
    // detached bar is not a panel child (`UICharacterSelect.cs:92-103`). It is
    // resolved at the LAST DRAWN scroll (`hover_state`), not the live one the
    // paint below uses (`a11-cs-02-5`, c22175/c22176).
    let (hovered, hovered_button) = hover_state(l, cards, index, mouse);
    let (bg, border) = card_colors(hovered);
    // `UIPanel.DrawSelf` (`UIPanel.cs:68-76`): background, then border.
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, c.card, color::tint(bg));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, c.card, color::tint(border));

    // DrawSelf extras (`:317-380`).
    // The name: `DrawBorderString` at `(num + 6, dimensions.Y - 2)`; a non-Ok
    // `loadStatus` draws Gray with a `"(Status) "` prefix
    // (`UICharacterListItem.cs:324-330`, D3-4).
    let (name, is_gray) = card_name_text(&entry.name, entry.load_status);
    let name_tint = if is_gray || !entry.playable {
        color::tint(GRAY)
    } else {
        [1.0; 4]
    };
    border_string(r, lookups, c.name_pos[0], c.name_pos[1], name_tint, &name);
    // The `Divider` 8x4 stretched to the card's outer right (`:331`).
    if let Some(sheet) = lookups.ui_divider {
        push_whole(r, lookups, &sheet, c.divider, [1.0; 4]);
    }
    // Life/mana panel + icons + texts (`:332-342`).
    draw_inner_panel(r, lookups, c.life_panel[0], c.life_panel[1], c.life_panel[2]);
    if let Some(sheet) = lookups.ui_heart {
        push_whole(r, lookups, &sheet, c.heart, [1.0; 4]);
    }
    border_string(
        r,
        lookups,
        c.life_text[0],
        c.life_text[1],
        [1.0; 4],
        &format!("{}{}", entry.life_max, life_suffix()),
    );
    if let Some(sheet) = lookups.ui_mana {
        push_whole(r, lookups, &sheet, c.mana_icon, [1.0; 4]);
    }
    border_string(
        r,
        lookups,
        c.mana_text[0],
        c.mana_text[1],
        [1.0; 4],
        &format!("{}{}", entry.mana_max, mana_suffix()),
    );
    // Difficulty panel (`:343-371`), text centred at `+ (num3/2 - w/2, 3)`.
    draw_inner_panel(
        r,
        lookups,
        c.difficulty_panel[0],
        c.difficulty_panel[1],
        c.difficulty_panel[2],
    );
    let (diff_text, diff_color) = difficulty_text(entry.difficulty);
    let diff_w = hud_text_width(r, lookups, &diff_text, 1.0);
    // `UICharacterListItem.cs:374-377`: scale-to-fit against `num4 = num3 - 6`
    // and centre with the SCALED width (`num3 * 0.5 - x * num5 * 0.5`), then
    // draw at `num5` (`a11-cs-01-3`).
    let diff_max_w = c.difficulty_panel[2] - 6.0;
    let diff_scale = if diff_w > diff_max_w {
        diff_max_w / diff_w
    } else {
        1.0
    };
    draw_border_string_faded(
        r,
        lookups,
        BorderFont::Ui,
        c.difficulty_panel[0] + c.difficulty_panel[2] * 0.5 - diff_w * diff_scale * 0.5,
        c.difficulty_panel[1] + 3.0,
        diff_scale,
        &BORDER_STRING_SHADOW,
        color::tint(diff_color),
        &diff_text,
    );
    // Play-time panel (`:372-379`) — the saved `playTime` formatted as
    // `Days*24+Hours:mm:ss`, centred the same way (`UICharacterListItem.cs:
    // 376-379`). Ticks are 100 ns, so 10_000_000 ticks = one second.
    draw_inner_panel(
        r,
        lookups,
        c.playtime_panel[0],
        c.playtime_panel[1],
        c.playtime_panel[2],
    );
    let playtime = playtime_text(entry.play_time_ticks.max(0) as u64 / 10_000_000);
    let time_w = hud_text_width(r, lookups, &playtime, 1.0);
    border_string(
        r,
        lookups,
        c.playtime_panel[0] + c.playtime_panel[2] * 0.5 - time_w * 0.5,
        c.playtime_panel[1] + 3.0,
        [1.0; 4],
        &playtime,
    );

    // Children, in append order (`:66-133`).
    // The 59x58 `UICharacter`: the `PlayerBackground` sheet whole
    // (`UICharacter.cs:100-103`), then the player sprite
    // (`:104-119`'s `Main.PlayerRenderer.DrawPlayer` half — BUG-02): the
    // same `draw_player_preview` the creation screen uses, at the card's
    // `characterScale = 1` (`UICharacterListItem.cs:170`) with the static
    // animation row 0 (`UICharacter.cs:89`) and the entry's `.plr` colours.
    if let Some(sheet) = lookups.ui_player_background {
        push_whole(r, lookups, &sheet, c.preview, [1.0; 4]);
    }
    // `PreparePetProjectiles` (`UICharacter.cs:55-66`): the equipped pet
    // (`miscEquips[0]`, unless `hideMisc[0]` or air) becomes a preview dummy;
    // `GetPlayerPosition` shifts the player 10 px left when it exists
    // (`:122-130`) and `DrawPets` (`:132-152`) draws it at
    // `playerPosition + (20, height - projectile.height)` BEFORE the player.
    let pet_shoot = entry.appearance.pet_shoot();
    let anchor =
        crate::ui::char_creation::preview_anchor_with_pet(c.preview, pet_shoot.is_some());
    if let Some(shoot) = pet_shoot {
        let kind = shoot.max(0) as u16;
        if let Some((uv, w, h)) = lookups.proj_frame(kind, 0) {
            // The dummy hitbox is `projectile.width/height` (`SetDefaults`
            // via `proj_data`, e.g. Bunny 111 is 18x18), NOT the sprite-sheet
            // row height (sheet_h / proj_frames); the sprite frame draws
            // centred on `projectile.Center` (DrawProjDirect). The
            // per-type `CharacterPreviewAnimations` stays the documented
            // ANALYSIS deviation (frame 0).
            let (hit_w, hit_h) =
                crate::projectile::proj_data(kind).map_or((w, h), |d| (d.w, d.h));
            let pet_pos = pet_preview_sprite_top_left(anchor, (hit_w, hit_h), (w, h));
            r.push_ui_sprite(pet_pos, [w, h], uv, [1.0; 4]);
        }
    }
    // `UICharacterListItem.cs:66` builds the inner `UICharacter` from
    // `data.Player`, so the card reads the entry's own `skinVariant`/`hair`
    // (`Player.cs:3405-3409`) through the per-variant
    // `TextureAssets.Players[variant, part]` chain — the shared `Player_0_*`
    // set was always the male starter (K4-3). `draw_card_character` draws the
    // full `PlayerRenderer` layer set from the `.plr` look: armor/vanity, the
    // visible accessories, their dyes and the body-set capes
    // (`UICharacter.cs:104-119`, c22177).
    let (female, hair) = preview_variant_inputs(&entry.appearance);
    with_card_preview_assets(
        lookups,
        globals,
        entry.appearance.skin_variant,
        hair,
        |assets| {
            crate::ui::char_creation::draw_card_character(
                r,
                assets,
                &entry.appearance,
                anchor,
                // `MouseOver` sets the inner `UICharacter` animated (`:294-300`);
                // `MouseOut` freezes it back to row 0 (`:302-308`), and the animated
                // row is `(GlobalTimeWrappedHourly/0.07)%14+6` (`UICharacter.cs:85-95`).
                if hovered {
                    crate::ui::char_creation::animated_frame_row(time)
                } else {
                    0
                },
                // `UICharacter.DrawSelf`'s `UpdateMiscCounter` (`UICharacter.cs:106`).
                crate::ui::char_creation::preview_misc_counter(time),
                hair,
                female,
            );
        },
    );
    // The buttons (`:71-121`), each `VAlign 1` except delete's `HAlign 1` —
    // sheets resolve through [`button_sheet`], never a raw ordinal.
    let play_hover = hovered_button == Some(BUTTON_PLAY);
    let fav_hover = hovered_button == Some(BUTTON_FAVORITE);
    let rename_hover = hovered_button == Some(BUTTON_RENAME);
    let delete_hover = hovered_button == Some(BUTTON_DELETE);
    draw_card_button(
        r,
        lookups,
        lookups.card_buttons[button_sheet(BUTTON_PLAY, entry.is_favorite)],
        c.play,
        play_hover,
        0.4,
    );
    // The favourite sheet flips with the flag, idle 0.8 when favourited (`:80`, `:86`).
    draw_card_button(
        r,
        lookups,
        lookups.card_buttons[button_sheet(BUTTON_FAVORITE, entry.is_favorite)],
        c.favorite,
        fav_hover,
        if entry.is_favorite { 0.8 } else { 0.4 },
    );
    // The cloud button (`:90-100`) is not created when `SocialAPI.Cloud ==
    // null` (the port's state), so render/rename/label own the Left 52 slot
    // (`a11-cs-01-1`).
    // Rename is ctor ordinal 3 but sheet 3 — the favourite's second sheet
    // shifts it ([`button_sheet`], Task 3b review fix 1).
    draw_card_button(
        r,
        lookups,
        lookups.card_buttons[button_sheet(BUTTON_RENAME, entry.is_favorite)],
        c.rename,
        rename_hover,
        0.4,
    );
    // The delete button draws (and labels) even while favourited — only its
    // click is dead (`:114-119`, Review Focus 4).
    draw_card_button(
        r,
        lookups,
        lookups.card_buttons[button_sheet(BUTTON_DELETE, entry.is_favorite)],
        c.delete,
        delete_hover,
        0.4,
    );

    // The hover labels (`:140-194`): the left label for play/favorite/rename,
    // the right-aligned one for delete (`DeleteMouseOver` sets
    // `_deleteButtonLabel`, `:175-185`). `UIText.DrawSelf` (`UIText.cs:136-166`)
    // shifts the text up `2*scale` from the element rect.
    if let Some(button) = hovered_button {
        let text = button_label(button, entry.is_favorite);
        if button == BUTTON_DELETE {
            // `Left -30, HAlign 1` (`:128-133`): the right edge anchors, the
            // text grows leftward.
            let w = hud_text_width(r, lookups, &text, 1.0);
            border_string(
                r,
                lookups,
                c.delete_label[0] - w,
                c.delete_label[1] - 2.0,
                [1.0; 4],
                &text,
            );
        } else {
            border_string(r, lookups, c.label[0], c.label[1] - 2.0, [1.0; 4], &text);
        }
    }
}

/// The draw pass's layout: the live `scroll` lifts the painted rows and the
/// handle (`UIList.DrawSelf`, `UIList.cs:179-186`), while `drawn_scroll` is the
/// offset the PREVIOUS draw used — the one `UserInterface.Update`'s hover pass
/// resolved the element under the pointer at (`UserInterface.cs:206-215`), so
/// `hover_state` reads it through [`Layout::input_list`] even on the frame a
/// wheel/drag write moved the live offset (A08-0300).
fn draw_layout(
    screen: Vec2,
    header_w: f32,
    cards: usize,
    scroll: f32,
    drawn_scroll: f32,
) -> Layout {
    resolved_layout(screen, header_w, cards)
        .with_scroll(scroll, cards)
        .with_drawn_scroll(drawn_scroll, cards)
}

/// The whole screen in the source's z-order: the container panel's `UIPanel`
/// slice, the cards (the list's children), the attached scrollbar, then the
/// root's header / Back / New. `header_w` is the measured `Select Player` width
/// (Death font, unscaled) — the same input [`layout`] took, so the header text
/// centres on the rect the layout produced.
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    // The App's once-built global `PlayerAssets` (armor/accessory/coat
    // tables); each card overlays its entry's variant sheets from `lookups`
    // (A5-C0109).
    player_assets: &crate::render::entities::PlayerAssets,
    screen: Vec2,
    header_w: f32,
    players: &[save_list::PlayerEntry],
    scroll: f32,
    // `App.front_scroll_drawn` BEFORE this draw's snapshot: the offset the
    // previous draw used, which `UserInterface.Update`'s hover pass read
    // (`UserInterface.cs:206-215`; A08-0300).
    drawn_scroll: f32,
    mouse: Vec2,
    time: f32,
    // `App.front_scroll_drag`: `UIScrollbar._isDragging` (`UIScrollbar.cs:109-122`).
    scroll_drag: bool,
) {
    let l = draw_layout(screen, header_w, players.len(), scroll, drawn_scroll);
    // `_containerPanel`: bg `(33, 43, 79) * 0.8` (`:46`), border the `UIPanel`
    // default black (`UIPanel.cs:18`).
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, color::tint(CONTAINER_PANEL_BG));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.panel, color::tint(uistate::TEXT_PANEL_BORDER));

    // The cards, in list order, inside the `UIList`'s `OverflowHidden` scissor
    // (`UIElement.cs:222-237`, `UIList.cs:59`): a row straddling the list's
    // bottom edge is painted only down to that edge, exactly as the C# device
    // scissor clips it. The scissor is the list's OUTER rect, not the inner one:
    // `GetClippingRectangle` reads `_innerDimensions` (`:254`), which for the
    // zero-padding `UIList` is the same rect.
    r.push_clip(l.list);
    for (i, entry) in players.iter().enumerate() {
        // A5-C0523 — `UIList.UIInnerList.DrawChildren` (`UIList.cs:29`) skips a
        // card whose AABB misses the list viewport, so scrolled-out rows are
        // neither painted nor assembled.
        if !card_intersects_list(l.list, card_layout(l.inner_list(), i).card) {
            continue;
        }
        draw_card(r, lookups, player_assets, &l, players.len(), i, entry, mouse, time);
    }
    r.pop_clip();
    // The scrollbar draws only while attached (a `Recalculate`-appended panel
    // child, `:100`), the view over the content height `UIList.UpdateScrollbar`
    // fed it (`UIList.cs:130-136`).
    let content_h = list_content_height(players.len());
    if scrollbar_attaches(l.list[3], content_h) {
        // `UIScrollbar.DrawSelf` (`:103-124`) draws the handle at the live
        // `_viewPosition` — the same value `UIList.cs:181` lifts the rows by.
        // `UICharacterSelect.cs:54` is a default `new UIScrollbar()` (Blue
        // `"Images/UI/Scrollbar"`, `UIScrollbar.cs:56-66`), not Scrollbar2.
        // The handle tint is `White * ((_isDragging || _isHoveringOverHandle)
        // ? 1f : 0.85f)` (`:122`); `DrawSelf` tests the handle rectangle at the
        // LIVE `_viewPosition` (`:114-117`), not the hover snapshot, so the bar
        // identity on the track (`scrollbar_element_hit`) never brightens it.
        let handle_hover = scrollbar_handle_hovered_at(&l, players.len(), l.scroll, mouse);
        let handle_alpha = if scroll_drag || handle_hover { 1.0 } else { 0.85 };
        panel::draw_scrollbar_themed(
            r,
            lookups,
            l.scrollbar,
            l.list[3],
            content_h,
            l.scroll,
            false,
            lookups.ui_scrollbar_blue,
            handle_alpha,
        );
    }

    // The header never hovers — no `OnMouseOver` is subscribed (`:59-64`).
    uistate::draw_text_panel(
        r,
        lookups,
        l.header,
        &header_style(),
        &select_player(),
        header_w,
        false,
    );
    // Back/New: `FadedMouseOver`/`FadedMouseOut` (`:70-71`, `:79-80`) — the
    // hover pair `uistate::draw_text_panel` swaps, the idle pair the style
    // carries.
    uistate::draw_text_panel(
        r,
        lookups,
        l.back,
        &fat_button_style(),
        &back(),
        large_text_width(r, lookups, &back()),
        in_rect(mouse, l.back),
    );
    uistate::draw_text_panel(
        r,
        lookups,
        l.new,
        &fat_button_style(),
        &new_button(),
        large_text_width(r, lookups, &new_button()),
        in_rect(mouse, l.new),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center(r: [f32; 4]) -> Vec2 {
        Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
    }

    // Expected values hand-derived from the C# (`UICharacterSelect.cs:35-157`,
    // `UICharacterListItem.cs:49-380`, `UICharacter.cs:34-130`,
    // `UITextPanel.cs:126-134`, `UIText.cs:175-189`, `UIList.cs:120-136`,
    // `UIScrollbar.cs:49-82`) — never from this code.
    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);
    const LIST: [f32; 4] = [487.0, 232.0, 626.0, 546.0];

    #[test]
    fn layout_matches_the_source_table_at_1600x900() {
        // `layout(Vec2::new(1600, 900), 100.0, 626.0)` — the plan's oracle.
        let l = layout(SCREEN, 100.0, 626.0);
        // Root: Width 0.8*1600 = 1280 -> MaxWidth 650, HAlign .5 -> x 475;
        // Height -220 + 900 = 680, Top 220 (`UICharacterSelect.cs:38-42`).
        assert_eq!(l.root, [475.0, 220.0, 650.0, 680.0]);
        // Panel: Height -110 + 680 = 570 (`:44-45`).
        assert_eq!(l.panel, [475.0, 220.0, 650.0, 570.0]);
        // List: the panel inner (padding 12), 626 wide detached (`:50-52`).
        assert_eq!(l.list, [487.0, 232.0, 626.0, 546.0]);
        // Scrollbar attach rect: HAlign 1 of the panel inner, 20 wide (`:54-57`).
        assert_eq!(l.scrollbar, [1093.0, 232.0, 20.0, 546.0]);
        // Header: MinWidth-sized — 100*0.8 + 30 = 110, centred on 800; height
        // 32*0.8 + 30 = 55.6 (`:59-64`, `UITextPanel.cs:132-134`). Not a
        // 650-wide hint rect.
        assert_eq!(l.header, [745.0, 180.0, 110.0, 55.6]);
        // Back/New: Width 0.5*650 - 10 = 315, H 50, bottom of root - 45
        // (`:65-84`).
        assert_eq!(l.back, [475.0, 805.0, 315.0, 50.0]);
        assert_eq!(l.new, [810.0, 805.0, 315.0, 50.0]);
        // The detached width is screen-derived: 650 - 24.
        assert_eq!(detached_list_width(SCREEN), 626.0);
    }

    #[test]
    fn header_grows_from_the_measured_text() {
        // A wider measurement moves both the MinWidth size and the HAlign-0.5
        // centre (`:59-64`).
        let l = layout(SCREEN, 200.0, 626.0);
        assert_eq!(l.header, [475.0 + (650.0 - 190.0) * 0.5, 180.0, 190.0, 55.6]);
    }

    #[test]
    fn scrollbar_branch_attaches_at_six_cards() {
        // Review Focus 3: the attach/detach branch is ported and unit-tested
        // on a synthetic tall list, not deleted.
        let l = layout(SCREEN, 100.0, detached_list_width(SCREEN));
        assert_eq!(l.list[2], 626.0);
        // The `UIList` content heights (`UIList.cs:120-128`) — the closed form
        // is the verbatim `list_total_height` sum's exact value.
        assert_eq!(list_content_height(0), 0.0);
        assert_eq!(list_content_height(1), 96.0);
        assert_eq!(list_content_height(5), 505.0);
        assert_eq!(list_content_height(6), 606.0);
        for n in [0usize, 1, 2, 5, 6, 8] {
            assert_eq!(
                list_content_height(n),
                uistate::list_total_height(&vec![CARD_H; n], LIST_PADDING)
            );
        }
        // 5 cards: 505 < 546 — `SetView` clamps the view onto the content, so
        // `CanScroll` is false (`UIScrollbar.cs:78`, `:49`) — it never attaches
        // below 6 cards.
        assert!(!scrollbar_attaches(546.0, list_content_height(5)));
        // 6 cards: 606 > 546 — attached.
        assert!(scrollbar_attaches(546.0, list_content_height(6)));
        // The empty list clamps to 0 == 0 (`SetView(546, 0)`).
        assert!(!scrollbar_attaches(546.0, list_content_height(0)));
        // The plan's synthetic 700-tall list.
        assert!(scrollbar_attaches(546.0, 700.0));
        // Attached: `Width.Set(-25f, 1f)` -> 601, and the scrollbar rect stands
        // ready at the panel's right edge (`:100-102`).
        let attached = attach_scrollbar(l, true);
        assert_eq!(attached.list, [487.0, 232.0, 601.0, 546.0]);
        assert_eq!(attached.scrollbar, [1093.0, 232.0, 20.0, 546.0]);
        // Detached: `Width.Set(0f, 1f)` -> 626 (`:92-96`).
        assert_eq!(attach_scrollbar(l, false).list[2], 626.0);
        // `resolved_layout` applies the branch from the card count.
        assert_eq!(resolved_layout(SCREEN, 100.0, 5).list[2], 626.0);
        assert_eq!(resolved_layout(SCREEN, 100.0, 6).list[2], 601.0);
    }

    #[test]
    fn dw_2_3_a_double_click_on_a_card_body_yields_double_click_play() {
        // `UICharacterListItem.cs:68-69`: `OnLeftDoubleClick += PlayGame`. The
        // single-click press of the same body stays a bare selection.
        let (sw, _sh) = (1600.0_f32, 900.0_f32);
        let l = resolved_layout(
            Vec2::new(sw, 900.0),
            100.0,
            7,
        );
        let favorites = [false; 7];
        let c0 = card_layout(l.list, 0);
        assert_eq!(
            card_hit(&l, &favorites, center(c0.card), false),
            (Some(0), None)
        );
        assert_eq!(
            card_hit(&l, &favorites, center(c0.card), true),
            (Some(0), Some(CardAction::DoubleClickPlay(0)))
        );
    }

    #[test]
    fn dw_2_3_the_fat_buttons_do_not_double_click_into_play() {
        // The double-click arm is a card-body handler; a second press on `New`
        // or `Back` stays that button's own action.
        let l = resolved_layout(Vec2::new(1600.0, 900.0), 100.0, 7);
        let favorites = [false; 7];
        assert_eq!(
            card_hit(&l, &favorites, center(l.new), true),
            (None, Some(CardAction::New))
        );
        assert_eq!(
            card_hit(&l, &favorites, center(l.back), true),
            (None, Some(CardAction::Back))
        );
    }

    #[test]
    fn card_layout_matches_the_source_rows() {
        // The culture drives `num3` (`:346-351`), so pin English for the oracle.
        let _lang = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `card_layout([487, 232, 626, 96], 0)` — the plan's one-arg oracle as
        // the index-0 call.
        let c = card_layout([487.0, 232.0, 626.0, 96.0], 0);
        // The card + its 6 px inner (`:61-63`).
        assert_eq!(c.card, [487.0, 232.0, 626.0, 96.0]);
        assert_eq!(uistate::inner(c.card, CARD_PADDING), [493.0, 238.0, 614.0, 84.0]);
        // The 59x58 preview at Left 4 (`:66-67`).
        assert_eq!(c.preview, [497.0, 238.0, 59.0, 58.0]);
        // The buttons: VAlign 1 -> bottom of the inner 322 - 22; pitch 24 with
        // the cloud slot skipped (`SocialAPI.Cloud == null`, `:90-101`), so
        // rename is at 52 (`:102-108`); delete HAlign 1 (`:109-113`).
        assert_eq!(c.play, [497.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.favorite, [521.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.rename, [545.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.delete, [1085.0, 300.0, 22.0, 22.0]);
        // The labels: Left 80 (4+24*3+4, `:71-127`), Top -3 + VAlign 1 with
        // the 16-tall empty `UIText` (`UIText.cs:186-189`); the delete label's
        // right edge anchors 30 px in (`:128-133`).
        assert_eq!(c.label, [573.0, 303.0, 0.0, 16.0]);
        assert_eq!(c.delete_label, [1077.0, 303.0, 0.0, 16.0]);
        // DrawSelf extras (`:317-380`).
        assert_eq!(c.name_pos, [562.0, 236.0]); // preview right 556 + 6 / 238 - 2
        assert_eq!(c.divider, [556.0, 259.0, 557.0, 4.0]); // to the OUTER right 1113
        assert_eq!(c.life_panel, [562.0, 267.0, 200.0, 27.0]);
        assert_eq!(c.heart, [567.0, 269.0, 22.0, 22.0]);
        assert_eq!(c.life_text, [594.0, 270.0]);
        assert_eq!(c.mana_icon, [664.0, 269.0, 22.0, 24.0]);
        assert_eq!(c.mana_text, [691.0, 270.0]); // the 22-px Mana sheet
        assert_eq!(c.difficulty_panel, [767.0, 267.0, 140.0, 27.0]);
        assert_eq!(c.playtime_panel, [912.0, 267.0, 195.0, 27.0]); // inner right 1107 - 912
    }

    #[test]
    fn card_layout_row_3_shifts_every_rect() {
        // `num3` reads the active culture (`:346-351`) — pin English.
        let _lang = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        let a = card_layout(LIST, 0);
        let b = card_layout(LIST, 3);
        let dy = 3.0 * CARD_PITCH; // 3*101 = 303
        assert_eq!(b.card, [a.card[0], a.card[1] + dy, a.card[2], a.card[3]]);
        assert_eq!(b.preview, [a.preview[0], a.preview[1] + dy, 59.0, 58.0]);
        assert_eq!(b.play, [a.play[0], a.play[1] + dy, 22.0, 22.0]);
        assert_eq!(b.favorite, [a.favorite[0], a.favorite[1] + dy, 22.0, 22.0]);
        assert_eq!(b.rename, [a.rename[0], a.rename[1] + dy, 22.0, 22.0]);
        assert_eq!(b.delete, [a.delete[0], a.delete[1] + dy, 22.0, 22.0]);
        assert_eq!(b.label, [a.label[0], a.label[1] + dy, 0.0, 16.0]);
        assert_eq!(b.delete_label, [a.delete_label[0], a.delete_label[1] + dy, 0.0, 16.0]);
        assert_eq!(b.name_pos, [a.name_pos[0], a.name_pos[1] + dy]);
        assert_eq!(b.divider, [a.divider[0], a.divider[1] + dy, a.divider[2], 4.0]);
        assert_eq!(b.life_panel, [a.life_panel[0], a.life_panel[1] + dy, 200.0, 27.0]);
        assert_eq!(b.heart, [a.heart[0], a.heart[1] + dy, 22.0, 22.0]);
        assert_eq!(b.life_text, [a.life_text[0], a.life_text[1] + dy]);
        assert_eq!(b.mana_icon, [a.mana_icon[0], a.mana_icon[1] + dy, 22.0, 24.0]);
        assert_eq!(b.mana_text, [a.mana_text[0], a.mana_text[1] + dy]);
        assert_eq!(
            b.difficulty_panel,
            [a.difficulty_panel[0], a.difficulty_panel[1] + dy, 140.0, 27.0]
        );
        assert_eq!(
            b.playtime_panel,
            [a.playtime_panel[0], a.playtime_panel[1] + dy, a.playtime_panel[2], 27.0]
        );
        // Absolute anchor: row 3's card top is 232 + 303.
        assert_eq!(b.card, [487.0, 535.0, 626.0, 96.0]);
    }

    #[test]
    fn difficulty_plate_widens_for_russian_and_pushes_the_play_time_plate() {
        // `:346-351`, `:378`: `GameCulture...Russian.IsActive` sets `num3` =
        // 180 (40 px wider), and `vector.X += num3 + 5f` moves the play-time
        // plate 40 px right.
        let _lang = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(difficulty_width(false), 140.0);
        assert_eq!(difficulty_width(true), 180.0);
        assert_eq!(difficulty_width(true) - difficulty_width(false), 40.0);
        let en = card_layout([487.0, 232.0, 626.0, 96.0], 0);
        assert_eq!(en.difficulty_panel[2], 140.0);
        assert_eq!(
            en.playtime_panel[0],
            en.difficulty_panel[0] + en.difficulty_panel[2] + 5.0
        );
        // `card_layout` reads the live culture (`:348`), so switch to Russian
        // and call it again — not just the pure `difficulty_width` helper.
        crate::lang::init(tr_core::localization::GameCulture::Russian);
        let ru = card_layout([487.0, 232.0, 626.0, 96.0], 0);
        assert_eq!(ru.difficulty_panel[2], 180.0);
        assert_eq!(
            ru.playtime_panel[0],
            ru.difficulty_panel[0] + ru.difficulty_panel[2] + 5.0
        );
        assert_eq!(ru.playtime_panel[2], en.playtime_panel[2] - 40.0);
        assert_eq!(ru.playtime_panel[0] - en.playtime_panel[0], 40.0);
        // Leave the process-wide culture as the English default.
        crate::lang::init(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn the_cloud_button_is_absent_and_rename_owns_the_slot() {
        // `UICharacterListItem.cs:90-101`: the cloud button exists only when
        // `SocialAPI.Cloud != null`; the port has no cloud account
        // (`a11-cs-01-1`), so the slot is skipped and rename sits at Left 52.
        let l = resolved_layout(Vec2::new(1600.0, 900.0), 100.0, 7);
        let favorites = [false; 7];
        let c0 = card_layout(l.list, 0);
        assert_eq!(c0.rename[0], c0.favorite[0] + 24.0);
        assert_eq!(c0.label[0], c0.rename[0] + 24.0 + 4.0);
        assert_eq!(
            card_hit(&l, &favorites, center(c0.rename), false),
            (Some(0), Some(CardAction::Rename(0)))
        );
        // The old cloud centre is now the rename button, never an inert hit.
        assert_eq!(
            hit_element(&l, &favorites, center(c0.rename)),
            Some(select_hit::card_part(0, select_hit::PART_RENAME))
        );
    }

    #[test]
    fn c2447_card_snap_points_match_the_csharp_table_and_order() {
        // `UICharacterListItem.cs:135-138`: each present button registers
        // `SetSnapPoint("Play"|"Favorite"|"Rename"|"Delete", orderInList)` with
        // the `UIElement.SetSnapPoint` defaults (`UIElement.cs:128-139`:
        // centre anchor, zero offset; the cloud `:99` is absent under
        // `SocialAPI.Cloud == null`); `orderInList` is the row index
        // (`UICharacterSelect.cs:152-156`). Screen level: `UICharacterSelect.cs:73`
        // sets "Back" on the Back panel and `:83` overwrites that same panel's
        // single `_snapPoint` with "New" (`uITextPanel2`, the Back panel — a
        // source typo), so the live table ends with one "New" point id 0.
        let cards = 2usize;
        let l = resolved_layout(SCREEN, 100.0, cards);
        let favorites = vec![false; cards];
        let points = card_snap_points(cards);
        let table: Vec<(u32, &str, i32)> = points
            .iter()
            .map(|(id, p)| (*id, p.name.as_str(), p.id))
            .collect();
        assert_eq!(
            table,
            vec![
                (select_hit::card_part(0, select_hit::PART_PLAY), "Play", 0),
                (select_hit::card_part(0, select_hit::PART_FAVORITE), "Favorite", 0),
                (select_hit::card_part(0, select_hit::PART_RENAME), "Rename", 0),
                (select_hit::card_part(0, select_hit::PART_DELETE), "Delete", 0),
                (select_hit::card_part(1, select_hit::PART_PLAY), "Play", 1),
                (select_hit::card_part(1, select_hit::PART_FAVORITE), "Favorite", 1),
                (select_hit::card_part(1, select_hit::PART_RENAME), "Rename", 1),
                (select_hit::card_part(1, select_hit::PART_DELETE), "Delete", 1),
                (select_hit::BACK, "New", 0),
            ]
        );
        for (_, p) in &points {
            assert_eq!(p.anchor, [0.5, 0.5]);
            assert_eq!(p.offset, [0.0, 0.0]);
        }
        // `ui::snap::get_snap_points_all` over the flat table walks the
        // points in the C# `GetSnapPoints()` pre-order and calculates each
        // from its button's `GetDimensions()` box (`SnapPoint.cs:27-31`).
        let resolved =
            super::super::snap::get_snap_points_all(&elements(&l, &favorites), &points, &[]);
        let order: Vec<(&str, i32)> = resolved
            .iter()
            .map(|p| (p.name.as_str(), p.id))
            .collect();
        assert_eq!(
            order,
            vec![
                ("Play", 0),
                ("Favorite", 0),
                ("Rename", 0),
                ("Delete", 0),
                ("Play", 1),
                ("Favorite", 1),
                ("Rename", 1),
                ("Delete", 1),
                ("New", 0),
            ]
        );
        let c0 = card_layout(l.list, 0);
        let mid = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        assert_eq!(resolved[0].position, mid(c0.play));
        assert_eq!(resolved[1].position, mid(c0.favorite));
        assert_eq!(resolved[2].position, mid(c0.rename));
        assert_eq!(resolved[3].position, mid(c0.delete));
        // The screen-level "New" point sits on the BACK panel (`:83`): its
        // position is the Back rect centre, not the New panel's.
        assert_eq!(resolved[8].position, mid(l.back));
    }

    #[test]
    fn card_layout_follows_the_attached_list_width() {
        // Review Focus 3: the scrollbar changes the LIST width, and the card
        // widths (so the HAlign-1 delete and the divider) follow it.
        let l = resolved_layout(SCREEN, 100.0, 6); // attached
        assert_eq!(l.list[2], 601.0);
        let c = card_layout(l.list, 0);
        assert_eq!(c.card, [487.0, 232.0, 601.0, 96.0]);
        assert_eq!(c.delete, [487.0 + 601.0 - 6.0 - 22.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.divider[2], 487.0 + 601.0 - 556.0);
    }

    #[test]
    fn inner_panel_rects_are_the_three_piece_draw_panel() {
        // `UICharacterListItem.cs:310-315`: 8 px edges, the middle stretched to
        // width - 16, all pieces the sheet's full height at draw time. NOT the
        // 9-slice `Utils.DrawSplicedPanel`.
        let rects = inner_panel_rects(562.0, 267.0, 200.0);
        assert_eq!(rects[0], [562.0, 267.0, 8.0, 0.0]);
        assert_eq!(rects[1], [570.0, 267.0, 184.0, 0.0]);
        assert_eq!(rects[2], [754.0, 267.0, 8.0, 0.0]);
    }

    #[test]
    fn card_colors_match_the_xna_truncations() {
        // MouseOut (`:302-308`): `(63,82,151)*0.7` and `(89,116,213)*0.7`,
        // XNA byte truncation — `(44,57,105,178)` and `(62,81,149,178)` (213*0.7
        // = 149.1 -> 149).
        assert_eq!(card_colors(false), ([44, 57, 105, 178], [62, 81, 149, 178]));
        assert_eq!([44, 57, 105, 178], color::mul([63, 82, 151, 255], 0.7));
        assert_eq!([62, 81, 149, 178], color::mul([89, 116, 213, 255], 0.7));
        // MouseOver (`:294-300`): `(73,94,171)` / `(89,116,213)`, opaque.
        assert_eq!(card_colors(true), ([73, 94, 171, 255], [89, 116, 213, 255]));
    }

    #[test]
    fn difficulty_texts_follow_the_switch() {
        // `:353-370` + `Main.cs:984-988` (`mcColor`/`hcColor`/`creativeModeColor`).
        assert_eq!(difficulty_text(0), (crate::lang::text("UI.Softcore"), [255, 255, 255, 255]));
        assert_eq!(difficulty_text(1), (crate::lang::text("UI.Mediumcore"), uistate::MC_COLOR));
        assert_eq!(difficulty_text(2), (crate::lang::text("UI.Hardcore"), uistate::HC_COLOR));
        assert_eq!(difficulty_text(3), (crate::lang::text("UI.Creative"), uistate::CREATIVE_MODE_COLOR));
        // The C# switch has no default arm - an unknown difficulty leaves the
        // label empty (White).
        assert_eq!(difficulty_text(9), (String::new(), [255, 255, 255, 255]));
    }

    #[test]
    fn button_labels_match_the_hover_table() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `UICharacterListItem.cs:140-194`.
        assert_eq!(button_label(BUTTON_PLAY, false), "Play");
        assert_eq!(button_label(BUTTON_FAVORITE, false), "Favorite");
        assert_eq!(button_label(BUTTON_FAVORITE, true), "Unfavorite");
        assert_eq!(button_label(BUTTON_RENAME, false), "Rename");
        assert_eq!(button_label(BUTTON_DELETE, false), "Delete");
        assert_eq!(button_label(BUTTON_DELETE, true), "Cannot Delete (Favorited)");
        // `CloudMouseOver` (`UICharacterListItem.cs:158-168`): `_data.IsCloudSave`
        // selects `UI.MoveOffCloud` (`:162`) / `UI.MoveToCloud` (`:166`); the
        // port has no cloud saves, so `button_label` takes the local branch.
        assert_eq!(button_label(BUTTON_CLOUD, false), "Move to cloud");
        assert_eq!(button_label(BUTTON_CLOUD, true), "Move to cloud");
        assert_eq!(
            button_label_with_cloud(BUTTON_CLOUD, false, false),
            "Move to cloud"
        );
        assert_eq!(
            button_label_with_cloud(BUTTON_CLOUD, true, true),
            "Move off cloud"
        );
        // The delete arm is explicit (`BUTTON_DELETE`), not the `_` catch-all.
        assert_eq!(button_label(BUTTON_DELETE + 1, false), "");
    }

    #[test]
    fn button_sheets_map_the_ctor_ordinals_to_the_sheet_array() {
        // The BUTTON_* ordinals are the ctor's append order (`:71-121`) — the
        // label table's key — while `Lookups::card_buttons` is
        // `[Play, FavoriteActive, FavoriteInactive, Rename, Delete]`
        // (assets.rs:956-963): the favourite's second sheet shifts Rename and
        // Delete one later, so indexing with a raw `BUTTON_RENAME` ordinal
        // drew the `FavoriteInactive` sprite (Task 3b review fix 1). Only the
        // favourite's own sheet flips with the flag — the others ignore it.
        assert_eq!(button_sheet(BUTTON_PLAY, true), 0);
        assert_eq!(button_sheet(BUTTON_RENAME, true), 3);
        assert_eq!(button_sheet(BUTTON_DELETE, true), 4);
        // The primary mapping, sheet names per `assets.rs:956-963`:
        assert_eq!(button_sheet(BUTTON_PLAY, false), 0); // ButtonPlay
        assert_eq!(button_sheet(BUTTON_FAVORITE, true), 1); // ButtonFavoriteActive
        assert_eq!(button_sheet(BUTTON_FAVORITE, false), 2); // ButtonFavoriteInactive
        assert_eq!(button_sheet(BUTTON_RENAME, false), 3); // ButtonRename — not 2!
        assert_eq!(button_sheet(BUTTON_DELETE, false), 4); // ButtonDelete
    }

    #[test]
    fn card_hit_routes_the_button_centres() {
        let l = resolved_layout(SCREEN, 100.0, 2); // 2 cards -> detached, 626 wide
        let center = |rect: [f32; 4]| Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        let c0 = card_layout(l.list, 0);
        let c1 = card_layout(l.list, 1);
        let favorites = [false, true];
        assert_eq!(
            card_hit(&l, &favorites, center(c0.play), false),
            (Some(0), Some(CardAction::Play(0)))
        );
        assert_eq!(
            card_hit(&l, &favorites, center(c0.favorite), false),
            (Some(0), Some(CardAction::ToggleFavorite(0)))
        );
        assert_eq!(
            card_hit(&l, &favorites, center(c0.rename), false),
            (Some(0), Some(CardAction::Rename(0)))
        );
        // Card 0 is not favourited -> the delete click routes to the confirm.
        assert_eq!(
            card_hit(&l, &favorites, center(c0.delete), false),
            (Some(0), Some(CardAction::Delete(0)))
        );
        // Card 1 IS favourited -> `DeleteBlocked`, not `Delete` (Review Focus 4:
        // `:114-117` never subscribes the handler).
        assert_eq!(
            card_hit(&l, &favorites, center(c1.delete), false),
            (Some(1), Some(CardAction::DeleteBlocked))
        );
        // A card body away from every button: hovered, but no action.
        let body = Vec2::new(c0.name_pos[0] + 30.0, c0.card[1] + 8.0);
        assert_eq!(card_hit(&l, &favorites, body, false), (Some(0), None));
        // The fat buttons.
        assert_eq!(
            card_hit(&l, &favorites, center(l.back), false),
            (None, Some(CardAction::Back))
        );
        assert_eq!(
            card_hit(&l, &favorites, center(l.new), false),
            (None, Some(CardAction::New))
        );
        // Off-screen: nothing.
        assert_eq!(card_hit(&l, &favorites, Vec2::new(10.0, 10.0), false), (None, None));
        // The flat form.
        assert_eq!(hit(&l, &favorites, center(c0.play)), Some(CardAction::Play(0)));
        assert_eq!(hit(&l, &favorites, Vec2::new(10.0, 10.0)), None);
    }

    #[test]
    fn back_and_new_beat_the_cards_in_the_overlap_zone() {
        // `GetElementAt`'s reverse-append priority (`UIElement.cs:324-334`)
        // is observable: with 6 players the scrollbar attaches and the last
        // card's rows run under the fat buttons — card 5 spans y 737-833
        // while Back/New sit at y 805-855 — and a click at y >= 805 in the
        // overlap is Back's/New's, never the card's (Task 3b review fix 2).
        let l = resolved_layout(SCREEN, 100.0, 6); // attached
        let c5 = card_layout(l.list, 5);
        assert_eq!(c5.card, [487.0, 737.0, 601.0, 96.0]); // y 737-833
        assert_eq!(l.back, [475.0, 805.0, 315.0, 50.0]); // y 805-855
        assert_eq!(l.new, [810.0, 805.0, 315.0, 50.0]);
        let favorites = [false; 6];
        // Card 5's rename button and Back share (550, 815) — Back wins.
        // On the no-cloud branch rename sits at `Left 52`
        // (`UICharacterListItem.cs:90-108`); card 5's inner x is 493, so rename
        // spans 545-567 (and the old cloud slot is not drawn at all).
        let p = Vec2::new(550.0, 815.0);
        assert!(in_rect(p, c5.rename));
        assert!(in_rect(p, l.back));
        assert_eq!(card_hit(&l, &favorites, p, false), (None, Some(CardAction::Back)));
        // Card 5's delete button and New share (1070, 815) — New wins.
        let p = Vec2::new(1070.0, 815.0);
        assert!(in_rect(p, c5.delete));
        assert!(in_rect(p, l.new));
        assert_eq!(card_hit(&l, &favorites, p, false), (None, Some(CardAction::New)));
        // Just above the fat buttons but past the list's bottom edge (778):
        // card 5's rect still covers y 800, yet the C# cannot reach it —
        // `GetElementAt` filters every child by `ContainsPoint` on the way down
        // (`UIElement.cs:327-333`), and the click lands outside the `UIList`'s
        // own rect, so the list is skipped and the point falls through to
        // nothing. The draw agrees: `OverflowHidden` clips card 5 at 778
        // (`:222-237`).
        assert_eq!(
            card_hit(&l, &favorites, Vec2::new(550.0, 800.0), false),
            (None, None)
        );
        // One pixel above the edge the same card is hit.
        assert_eq!(
            card_hit(&l, &favorites, Vec2::new(550.0, 777.0), false),
            (Some(5), None)
        );
    }

    #[test]
    fn clicks_below_the_list_bottom_never_reach_a_card() {
        // The `OverflowHidden` break gate (Task 3/4 review fix): with 6
        // players the list scrolls, card 6 would start at y 838 — past the
        // list bottom 778 — and the draw never paints it, so the hit-test
        // must not answer for it either. (550, 860) is inside that phantom
        // row and below Back's hit box (y 805-855).
        let l = resolved_layout(SCREEN, 100.0, 6); // attached
        assert_eq!(l.list[1] + l.list[3], 778.0);
        assert_eq!(card_layout(l.list, 6).card[1], 838.0, "the phantom row's top");
        assert!(!in_rect(Vec2::new(550.0, 860.0), l.back), "below Back too");
        assert_eq!(card_hit(&l, &[false; 7], Vec2::new(550.0, 860.0), false), (None, None));
        // Card 5 straddles the bottom (top 737 < 778) and stays hit — the
        // same rows the draw still paints.
        let favorites = [false; 6];
        assert_eq!(
            card_hit(&l, &favorites, Vec2::new(550.0, 777.0), false),
            (Some(5), None)
        );
    }

    #[test]
    fn sort_players_is_the_save_list_implementation() {
        // T2 owns the `UpdatePlayersList` ordering; the re-export keeps one copy
        // instead of duplicating the chain.
        let mut players = vec![
            save_list::PlayerEntry {
                name: "B".into(),
                difficulty: 0,
                life_max: 100,
                mana_max: 20,
                is_favorite: false,
                playable: true,
                load_status: 0,
                deletable: true,
                path: None,
                appearance: save_list::Appearance::default(),
                inv_favorites: 0,
                play_time_ticks: 0,
                last_played: 0,
            },
            save_list::PlayerEntry {
                name: "A".into(),
                difficulty: 0,
                life_max: 100,
                mana_max: 20,
                is_favorite: true,
                playable: true,
                load_status: 0,
                deletable: true,
                path: None,
                appearance: save_list::Appearance::default(),
                inv_favorites: 0,
                play_time_ticks: 0,
                last_played: 0,
            },
        ];
        sort_players(&mut players);
        assert_eq!(
            players.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            vec!["A", "B"]
        );
    }

    // --- WAVE2/F1: the list's scroll offset (`UIList._innerList.Top`) ----------
    //
    // Every expected number below is the A6 geometry harness's (`_a6_geom.py`,
    // `UI-INPUT-RUST` §5.3) or hand-derived from `UIList.cs`/`UIScrollbar.cs`:
    // list rects 1280x720 [327,232,626,366], 1600x900 [487,232,626,546],
    // 1920x1080 [647,232,626,726]; a card is 96 tall on a 101 px pitch; the
    // attached list is 25 px narrower (`UICharacterSelect.cs:102`).

    #[test]
    fn f1_max_scroll_is_the_content_height_minus_the_view() {
        // `UIScrollbar.SetView` clamps the position into `[0, maxViewSize -
        // viewSize]` (`UIScrollbar.cs:75`), with `viewSize` the `UIList`'s inner
        // height and `maxViewSize` its `_innerListHeight` (`UIList.cs:130-137`).
        assert_eq!(
            resolved_layout(Vec2::new(1280.0, 720.0), 100.0, 4).list,
            [327.0, 232.0, 601.0, 366.0] // attached: 626 - 25
        );
        assert_eq!(
            resolved_layout(SCREEN, 100.0, 6).list,
            [487.0, 232.0, 601.0, 546.0]
        );
        assert_eq!(
            resolved_layout(Vec2::new(1920.0, 1080.0), 100.0, 8).list,
            [647.0, 232.0, 601.0, 726.0]
        );
        // 4 cards: 404 px of rows in a 366 px view -> 38 px of travel.
        assert_eq!(list_content_height(4), 404.0);
        assert_eq!(max_scroll(366.0, list_content_height(4)), 38.0);
        // 6 cards at 1600x900: 606 - 546.
        assert_eq!(max_scroll(546.0, list_content_height(6)), 60.0);
        // 8 cards at 1920x1080: 808 - 726.
        assert_eq!(max_scroll(726.0, list_content_height(8)), 82.0);
        // A list shorter than its view cannot scroll (`CanScroll`, `:49`):
        // 5 cards (505 px) and a single card (96 px) both sit at 0.
        assert_eq!(max_scroll(546.0, list_content_height(5)), 0.0);
        assert_eq!(max_scroll(546.0, list_content_height(1)), 0.0);
        // The clamp itself is `ViewPosition`'s setter (`UIScrollbar.cs:43-46`).
        assert_eq!(clamp_scroll(500.0, 546.0, 606.0), 60.0);
        assert_eq!(clamp_scroll(-40.0, 546.0, 606.0), 0.0);
    }

    #[test]
    fn f1_the_wheel_moves_the_view_120_px_per_notch_and_clamps() {
        // `UIList.ScrollWheel` (`UIList.cs:107-114`) spends the C# wheel value
        // 1:1 on `ViewPosition` (`:112`), and that value is XNA's raw counter —
        // 120 units per detent (`PlayerInput.cs:898-899` copies
        // `ScrollWheelValue - ScrollWheelValueOld` into `ScrollWheelDeltaForUI`).
        assert_eq!(WHEEL_STEP, 120.0);
        // One notch down from the top of the 6-card 1600x900 list: 120 px is
        // clamped to the 60 px range (`UIScrollbar.cs:45`).
        assert_eq!(scroll_wheel(0.0, -1, 546.0, 606.0), 60.0);
        // One notch up from the bottom returns to the top.
        assert_eq!(scroll_wheel(60.0, 1, 546.0, 606.0), 0.0);
        // 8 cards at 1280x720 (366 px view over 808 px of rows): 120, then
        // 240, then 400 clamped to the 442 px range.
        assert_eq!(scroll_wheel(0.0, -1, 366.0, 808.0), 120.0);
        assert_eq!(scroll_wheel(120.0, -1, 366.0, 808.0), 240.0);
        assert_eq!(scroll_wheel(400.0, -1, 366.0, 808.0), 442.0);
        // Nothing to scroll: the wheel is inert.
        assert_eq!(scroll_wheel(0.0, -1, 546.0, 505.0), 0.0);
    }

    #[test]
    fn f1_the_last_cards_delete_hits_delete_not_new() {
        // A6: at 1600x900 with 6 cards the list is 546 tall while the content is
        // 606, so card 5 spans y 737-833 and its `ButtonDelete` sits at
        // y 805-827 — below the list bottom 778. `GetElementAt` cannot descend
        // into it (`framework.rs:128`'s viewport, `UIElement.cs:327-341`) and the
        // point lands on the fat `New` button (y 805-855): the A6 harness
        // measured `hit_id=1`, so Delete opened the creation screen.
        let l = resolved_layout(SCREEN, 100.0, 6);
        assert_eq!(l.new, [810.0, 805.0, 315.0, 50.0]);
        assert_eq!(card_layout(l.list, 5).delete, [1060.0, 805.0, 22.0, 22.0]);
        assert_eq!(l.scroll, 0.0, "a fresh screen starts at the top");
        let favorites = [false; 6];
        assert_eq!(
            card_hit(&l, &favorites, Vec2::new(1071.0, 816.0), false),
            (None, Some(CardAction::New))
        );
        // Scrolled to the bottom `UIList.cs:181` lifts the rows by the scroll
        // value, 606 - 546 = 60 px: the same button sits at y 745-767, inside
        // the view (bottom 778), and the click is the card's own handler
        // (`UICharacterListItem.cs:242-254`).
        let l = l.with_scroll(60.0, 6);
        assert_eq!(l.scroll, 60.0);
        assert_eq!(l.inner_list(), [487.0, 172.0, 601.0, 546.0]);
        assert_eq!(
            card_layout(l.inner_list(), 5).delete,
            [1060.0, 745.0, 22.0, 22.0]
        );
        assert_eq!(
            card_hit(&l, &favorites, Vec2::new(1071.0, 756.0), false),
            (Some(5), Some(CardAction::Delete(5)))
        );
    }

    #[test]
    fn f1_every_resolution_reaches_the_last_cards_delete_after_scrolling() {
        // The A6 table, one row per resolution: with no scroll the last card's
        // Delete is below the view (or, where the fat buttons overlap, lands on
        // `New`); at the maximum scroll it is inside the view and routes to
        // `Delete`. `delete_x` is the attached list's HAlign-1 column
        // (`ix + iw - 22`, `UICharacterListItem.cs:109-113`).
        struct Case {
            screen: Vec2,
            cards: usize,
            max: f32,
            delete_x: f32,
            blocked_y: f32,
            blocked: (Option<usize>, Option<CardAction>),
            scrolled_y: f32,
        }
        let cases = [
            // 1280x720, 4 cards: delete y 603-625 vs the 598 px view bottom —
            // a dead click (A6 `hit_id=None`).
            Case {
                screen: Vec2::new(1280.0, 720.0),
                cards: 4,
                max: 38.0,
                delete_x: 911.0,
                blocked_y: 614.0,
                blocked: (None, None),
                scrolled_y: 576.0,
            },
            // 1600x900, 6 cards: delete y 805-827, below 778 — the fat `New`
            // button's row 805-855 takes it (A6 `hit_id=1`).
            Case {
                screen: SCREEN,
                cards: 6,
                max: 60.0,
                delete_x: 1071.0,
                blocked_y: 816.0,
                blocked: (None, Some(CardAction::New)),
                scrolled_y: 756.0,
            },
            // 1920x1080, 8 cards: delete y 1007-1029 vs the 958 px view — the
            // fat `New` button (y 985-1035) takes it (A6 `hit_id=1`).
            Case {
                screen: Vec2::new(1920.0, 1080.0),
                cards: 8,
                max: 82.0,
                delete_x: 1231.0,
                blocked_y: 1018.0,
                blocked: (None, Some(CardAction::New)),
                scrolled_y: 936.0,
            },
        ];
        for case in cases {
            let favorites = vec![false; case.cards];
            let last = case.cards - 1;
            let l = resolved_layout(case.screen, 100.0, case.cards);
            assert_eq!(
                max_scroll(l.list[3], list_content_height(case.cards)),
                case.max,
                "{:?} {} cards",
                case.screen,
                case.cards
            );
            // Card i's Delete row: 300 + 101*i - scroll .. +22 (`list.y` 232,
            // card padding 6, card 96 tall with VAlign 1 22 px buttons).
            let blocked = Vec2::new(case.delete_x, case.blocked_y);
            assert_eq!(
                card_hit(&l, &favorites, blocked, false),
                case.blocked,
                "{:?} {} cards, unscrolled",
                case.screen,
                case.cards
            );
            let l = l.with_scroll(case.max, case.cards);
            let delete = card_layout(l.inner_list(), last).delete;
            assert_eq!(delete[0], case.delete_x - 11.0);
            assert_eq!(delete[1], case.scrolled_y - 11.0);
            assert_eq!(
                card_hit(
                    &l,
                    &favorites,
                    Vec2::new(case.delete_x, case.scrolled_y),
                    false
                ),
                (Some(last), Some(CardAction::Delete(last))),
                "{:?} {} cards, scrolled to {}",
                case.screen,
                case.cards,
                case.max
            );
        }
    }

    #[test]
    fn f1_the_scrollbar_handle_follows_the_written_position() {
        // `UIScrollbar.GetHandleRectangle` (`UIScrollbar.cs:85-94`): the inner
        // rect drops the 5 px `PaddingTop`/`PaddingBottom` (`:68-69`), the
        // handle top is `inner.Y + inner.H * (pos/maxView) - 3` and its height
        // `inner.H * (view/maxView) + 7`. At 1600x900 the bar is
        // [1093,232,20,546] -> inner y 237, height 536; with 8 cards the view is
        // 546 and the max view 808, so the handle is 369 tall and travels
        // 0..262.
        let l = resolved_layout(SCREEN, 100.0, 8); // attached
        assert_eq!(l.scrollbar, [1093.0, 232.0, 20.0, 546.0]);
        assert_eq!(max_scroll(546.0, list_content_height(8)), 262.0);
        let handle = |pos: f32| panel::scrollbar_handle_at(l.scrollbar, 546.0, 808.0, pos);
        assert_eq!(handle(0.0), [1093.0, 234.0, 20.0, 369.0]);
        // 536 * 82/808 = 54.396 -> trunc 291 - 3.
        assert_eq!(handle(82.0), [1093.0, 288.0, 20.0, 369.0]);
        // 536 * 262/808 = 173.80 -> trunc 410 - 3.
        assert_eq!(handle(262.0), [1093.0, 407.0, 20.0, 369.0]);
    }

    #[test]
    fn f1_a_press_on_the_scrollbar_grabs_the_handle_or_jumps_the_track() {
        // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`): a press on the
        // handle latches `_isDragging` with `_dragYOffset = mouse.Y - handle.Y`
        // (`:134-135`); a track press jumps the view to
        // `(mouse.Y - inner.Y - handle.Height/2) / inner.H * maxView`, clamped
        // to `[0, maxView - view]` (`:140`). The held drag re-derives the
        // position every frame (`:109-112`).
        let l = resolved_layout(SCREEN, 100.0, 8); // view 546, content 808, max 262
        let over_bar = |y: f32| Vec2::new(1103.0, y);
        // The handle at the top spans y 234-603, so a press at y 300 grabs it
        // with a 66 px offset and leaves the view where it was.
        assert_eq!(
            scrollbar_press(&l, 8, over_bar(300.0)),
            Some((0.0, Some(66.0)))
        );
        // A press on the track below the handle (y 700 is inside the inner
        // 237..773) jumps to (700 - 237 - 184) / 536 * 808 = 420.6, clamped to
        // the 262 px range.
        assert_eq!(scrollbar_press(&l, 8, over_bar(700.0)), Some((262.0, None)));
        // 20 cards: 2020 px of rows, so the handle is 151 tall (234..385) and
        // y 500 is track: (500 - 237 - 75) / 536 * 2020 = 708.5075, inside the
        // 1474 px range.
        let tall = resolved_layout(SCREEN, 100.0, 20);
        let Some((jump, None)) = scrollbar_press(&tall, 20, over_bar(500.0)) else {
            panic!("the track press must jump, not drag");
        };
        assert!((jump - 708.5075).abs() < 1e-3, "{jump}");
        // The drag frame with the latched offset: y 600 -> 532.1, clamped; y
        // 250 -> (250 - 237 - 10) / 536 * 808 = 4.522.
        assert_eq!(scrollbar_drag(&l, 8, 10.0, 600.0), 262.0);
        let dragged = scrollbar_drag(&l, 8, 10.0, 250.0);
        assert!((dragged - 4.522_39).abs() < 1e-3, "{dragged}");
        // A press off the bar is not the scrollbar's, and a short list has no
        // attached bar at all (`CanScroll`, `UIScrollbar.cs:49`).
        assert_eq!(scrollbar_press(&l, 8, Vec2::new(500.0, 300.0)), None);
        let short = resolved_layout(SCREEN, 100.0, 2);
        assert_eq!(scrollbar_press(&short, 2, over_bar(300.0)), None);
        // The wheel reaches the list over a gap (`UIInnerList.ContainsPoint` is
        // `true`, `UIList.cs:16-19`), but NOT over the attached bar: the
        // scrollbar is appended to the container (not the list) and has no
        // `ScrollWheel` override, so there the event bubbles to the panel
        // (`UIElement.cs:536-546`). Nor over the header/Back/New.
        assert!(wheel_target(&l, 8, Vec2::new(500.0, 400.0)));
        assert!(!wheel_target(&l, 8, over_bar(400.0)));
        assert!(!wheel_target(&l, 8, Vec2::new(500.0, 830.0)));
    }

    #[test]
    fn a11_cs_02_5_the_hit_test_reads_the_last_drawn_scroll() {
        // `UIList.DrawSelf` (`:179-186`) lifts the rows AFTER
        // `UserInterface.Update`'s hit-test (`:206`), so the input pass must
        // resolve the rows at the previous draw's offset (`a11-cs-02-5`).
        let l = resolved_layout(SCREEN, 100.0, 8);
        let live = l.with_scroll(120.0, 8); // the wheel's write
        assert_eq!((live.scroll, live.input_scroll()), (120.0, 120.0));
        let drawn = live.with_drawn_scroll(40.0, 8); // the App snapshot
        assert_eq!((drawn.scroll, drawn.input_scroll()), (120.0, 40.0));
        assert_eq!(drawn.inner_list()[1], 112.0, "the draw keeps the live offset");
        assert_eq!(drawn.input_list()[1], 192.0, "the hit-test uses the drawn one");
        // A point that only card 0's drawn box covers: the snapshot resolves
        // card 0, the live offset resolves card 1 (232 - 120 + 101 = 213).
        let p = Vec2::new(drawn.input_list()[0] + 300.0, 280.0);
        assert_eq!(card_hit(&drawn, &[false; 8], p, false), (Some(0), None));
        assert_eq!(card_hit(&live, &[false; 8], p, false), (Some(1), None));
    }

    #[test]
    fn a08_0294_setview_clamp_persists_in_the_saved_scroll() {
        // `UIScrollbar.SetView` (`UIScrollbar.cs:72-78`) clamps the persistent
        // `_viewPosition`; after the list shrinks the deep offset must not
        // reappear when cards are added again.
        // 8 cards: content 808 - view 546 = 262; 7 cards: 707 - 546 = 161.
        assert_eq!(clamp_persisted_scroll(262.0, SCREEN, 8), 262.0);
        let shrunk = clamp_persisted_scroll(262.0, SCREEN, 7);
        assert_eq!(shrunk, 161.0);
        assert_eq!(
            clamp_persisted_scroll(shrunk, SCREEN, 8),
            161.0,
            "the clamped value stays put when the list grows back"
        );
        // A short list detaches the bar (`max_scroll` 0) and a negative offset
        // pins to 0 through the `ViewPosition` setter (`UIScrollbar.cs:45`).
        assert_eq!(clamp_persisted_scroll(120.0, SCREEN, 2), 0.0);
        assert_eq!(clamp_persisted_scroll(-5.0, SCREEN, 8), 0.0);
    }

    #[test]
    fn a08_0295_scrollbar_grab_keeps_the_live_wheel_scroll() {
        // `UIList.ScrollWheel` writes the live `ViewPosition` (`UIList.cs:112`)
        // and `LeftMouseDown` tests `GetHandleRectangle()` there
        // (`UIScrollbar.cs:132-136`) without touching it.
        let l = resolved_layout(SCREEN, 100.0, 8); // view 546, content 808, max 262
        let live = l.with_scroll(120.0, 8).with_drawn_scroll(0.0, 8);
        assert_eq!((live.scroll, live.input_scroll()), (120.0, 0.0));
        // Live handle top = trunc(237 + 536*120/808) - 3 = 313; y 330 grabs
        // with offset 17 and KEEPS 120 (the old drawn read returned 0).
        assert_eq!(
            scrollbar_press(&live, 8, Vec2::new(1103.0, 330.0)),
            Some((120.0, Some(17.0)))
        );
        // y 250 was on the DRAWN handle (234..603) but is track at the live
        // handle (313..682), so the press is a track jump, not a grab.
        assert_eq!(
            scrollbar_press(&live, 8, Vec2::new(1103.0, 250.0)),
            Some((0.0, None))
        );
    }

    #[test]
    fn a08_0298_hit_element_covers_the_whole_bar_but_sound_stays_on_the_handle() {
        // `UIScrollbar` has no `ContainsPoint` override (`UIElement.cs:360-363`),
        // so `GetElementAt` returns the bar across its 20x546 rect; the handle
        // probe (`DrawSelf`, `UIScrollbar.cs:114-121`) stays handle-only.
        let l = resolved_layout(SCREEN, 100.0, 8);
        assert_eq!(l.scrollbar, [1093.0, 232.0, 20.0, 546.0]);
        let on_track = Vec2::new(1103.0, 700.0);
        assert_eq!(
            hit_element(&l, &[false; 8], on_track),
            Some(select_hit::SCROLLBAR)
        );
        assert_eq!(
            scrollbar_hit(&l, 8, on_track),
            None,
            "the sound/alpha probe stays handle-only"
        );
        assert!(!scrollbar_handle_hovered_at(&l, 8, 0.0, on_track));
        // Handle at scroll 0: y 234..603.
        let on_handle = Vec2::new(1103.0, 400.0);
        assert_eq!(
            hit_element(&l, &[false; 8], on_handle),
            Some(select_hit::SCROLLBAR)
        );
        assert_eq!(scrollbar_hit(&l, 8, on_handle), Some(select_hit::SCROLLBAR));
        assert!(scrollbar_handle_hovered_at(&l, 8, 0.0, on_handle));
        // The live-scroll probe follows the handle: at scroll 120 it spans
        // y 313..682, so y 300 is track there.
        assert!(!scrollbar_handle_hovered_at(
            &l,
            8,
            120.0,
            Vec2::new(1103.0, 300.0)
        ));
        // Detached bar (2 cards): no bar element in the tree.
        let short = resolved_layout(SCREEN, 100.0, 2);
        assert_eq!(hit_element(&short, &[false; 2], on_track), None);
    }

    #[test]
    fn a08_0300_draw_layout_hovers_at_the_last_drawn_scroll() {
        // `UIList.DrawSelf` lifts the rows only in the draw (`UIList.cs:179-186`);
        // the hover pass in `UserInterface.Update` (`UserInterface.cs:206-215`)
        // resolved the pointer at the PREVIOUS draw's offset. On the wheel frame
        // the card paints at the live 120 but hovers at the drawn 40.
        let l = draw_layout(SCREEN, 100.0, 8, 120.0, 40.0);
        assert_eq!((l.scroll, l.input_scroll()), (120.0, 40.0));
        assert_eq!(l.inner_list()[1], 232.0 - 120.0);
        assert_eq!(l.input_list()[1], 232.0 - 40.0);
        // y 280: card 0's drawn box (192..288) but card 1's live box (213..309).
        let p = Vec2::new(l.input_list()[0] + 300.0, 280.0);
        assert_eq!(hover_state(&l, 8, 0, p).0, true);
        assert_eq!(hover_state(&l, 8, 1, p).0, false);
        // The card itself paints at the live row (y 112..208 for card 0).
        let c0 = card_layout(l.inner_list(), 0);
        assert_eq!(c0.card[1], 112.0);
    }

    // --- W4-d81 batch 7: UICharacterListItem (census row 17) --------------------
    // Written in code-only mode — NOT RUN here. Hand-derived from
    // `UICharacterListItem.cs:208-214`, `:285-292`, `:324-330`, `:382-384`,
    // `ID/StatusID.cs:25-32`.

    #[test]
    fn the_card_order_and_rename_trim_match_the_source() {
        // `CompareTo` (`:285-292`) rides `_orderInList`, the ctor index.
        assert_eq!(compare_card_order(0, 1), std::cmp::Ordering::Less);
        assert_eq!(compare_card_order(3, 3), std::cmp::Ordering::Equal);
        assert_eq!(compare_card_order(5, 2), std::cmp::Ordering::Greater);
        // `OnFinishedSettingName` (`:210`): `name.Trim()` both ends.
        assert_eq!(renamed_player_name("  Bob  "), "Bob");
        assert_eq!(renamed_player_name("\tAlice\n"), "Alice");
        assert_eq!(renamed_player_name(""), "");
    }

    #[test]
    fn the_unplayable_name_prefixes_the_status() {
        // `StatusID` (`ID/StatusID.cs:25-32`): the seven field names.
        assert_eq!(load_status_name(0), Some("Ok"));
        assert_eq!(load_status_name(1), Some("LaterVersion"));
        assert_eq!(load_status_name(3), Some("EmptyFile"));
        assert_eq!(load_status_name(6), Some("BadFooter"));
        assert_eq!(load_status_name(7), None); // GetName would throw
        // `DrawSelf` (`:324-330`): Ok -> plain White; else "(Status) name" Gray.
        assert_eq!(card_name_text("Bob", 0), ("Bob".to_string(), false));
        assert_eq!(
            card_name_text("Bob", 1),
            ("(LaterVersion) Bob".to_string(), true)
        );
        assert_eq!(
            card_name_text("Alice", 3),
            ("(EmptyFile) Alice".to_string(), true)
        );
    }

    #[test]
    fn the_playtime_formatter_rides_days_into_hours() {
        // `:382-384`: num7 = Days*24 + Hours, "0"-padded under 10, then
        // ToString("\:mm\:ss").
        assert_eq!(playtime_text(0), "00:00:00");
        assert_eq!(playtime_text(3_661), "01:01:01");
        assert_eq!(playtime_text(35_999), "09:59:59"); // still padded
        assert_eq!(playtime_text(36_000), "10:00:00"); // pad drops at 10
        // 1 day + 2 h + 3 m + 4 s -> 26:03:04 (`Days*24 + Hours`).
        assert_eq!(playtime_text(86_400 + 7_200 + 180 + 4), "26:03:04");
        // 10 days -> 240 hours, no wrap.
        assert_eq!(playtime_text(864_000), "240:00:00");
    }

    #[test]
    fn k4_3_the_card_preview_follows_the_entries_skin_variant() {
        // K4-3: the card used to draw the shared `Player_0_*` male starter
        // (`female = false`, variant ignored). The fix feeds the entry's own
        // `Player.Male` and hair to `char_creation::variant_player_assets`.
        let male = save_list::Appearance {
            hair: 7,
            skin_variant: 0,
            ..Default::default()
        };
        assert_eq!(preview_variant_inputs(&male), (false, 7));

        let female = save_list::Appearance {
            hair: 7,
            skin_variant: 4,
            ..Default::default()
        };
        assert_eq!(preview_variant_inputs(&female), (true, 7));

        // `PlayerVariantID.Sets.Male` (`ID/PlayerVariantID.cs:20`): these six
        // are the female rows the card must flip.
        for v in [4, 5, 6, 7, 9, 11] {
            let a = save_list::Appearance {
                skin_variant: v,
                ..Default::default()
            };
            assert!(preview_variant_inputs(&a).0, "variant {v} is female");
        }

        // The female starter's torso sheet resolves to `Player_4_3`, not the
        // shared `Player_0_3` (`Player.cs:3409` + `UICharacter.cs:118`).
        assert_eq!(
            format!(
                "Player_{}_{}",
                crate::ui::char_creation::player_texture_source(4, 3),
                3
            ),
            "Player_4_3"
        );
    }

    #[test]
    fn c2449_a_detached_scrollbar_does_not_steal_the_card_hover() {
        // `UICharacterSelect.cs:92-103`: the scrollbar is appended to
        // `_containerPanel` only while `_scrollbar.CanScroll`; when detached it
        // is not in the hit tree, so the list's right 20 px (where the attach
        // rect sits, `layout :263-275`) stays the card's own hover.
        let two = resolved_layout(SCREEN, 100.0, 2); // detached: list 626 wide
        let c0 = card_layout(two.list, 0);
        assert_eq!(two.list, [487.0, 232.0, 626.0, 546.0]);
        // The attach rect (`1093..1113`) overlaps the card's right 20 px.
        let in_strip = Vec2::new(1103.0, 280.0);
        assert!(in_rect(in_strip, c0.card));
        assert!(in_rect(in_strip, two.scrollbar));
        assert!(card_hovered(&two, 2, c0.card, in_strip));
        // The HAlign-1 delete button sits inside that strip: its centre must
        // still hover the card (and hence the delete label).
        assert!(card_hovered(&two, 2, c0.card, center(c0.delete)));
        // A point just left of the strip is hovered too.
        assert!(card_hovered(&two, 2, c0.card, Vec2::new(1080.0, 280.0)));

        // With 6 cards the bar attaches (`UICharacterSelect.cs:98-103`): the
        // list narrows to 601 and the scrollbar column is no longer the card's.
        let six = resolved_layout(SCREEN, 100.0, 6);
        let c6 = card_layout(six.list, 0);
        assert_eq!(six.list, [487.0, 232.0, 601.0, 546.0]);
        assert!(card_hovered(&six, 6, c6.card, Vec2::new(1080.0, 280.0)));
        assert!(!card_hovered(&six, 6, c6.card, Vec2::new(1103.0, 280.0)));
        // Whatever the row width, the ATTACHED bar's own column is excluded:
        // the same point and card rect resolve false once the bar is attached.
        assert!(!card_hovered(&two, 6, c0.card, in_strip));
        // The chrome still beats the card (`UICharacterSelect.cs:59-84`): the
        // header overlaps the first card's top strip (`y 232..235.6`).
        assert!(!card_hovered(&two, 2, c0.card, Vec2::new(800.0, 234.0)));
    }

    #[test]
    fn c2451_hovered_card_buttons_follow_the_ctor_order() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let l = resolved_layout(SCREEN, 100.0, 2);
        let c = card_layout(l.list, 0);
        // `UICharacterListItem.cs:73-121` without the cloud button
        // (`SocialAPI.Cloud == null`): play/favorite/rename/delete only.
        assert_eq!(hovered_card_button(center(c.play), true, &c), Some(BUTTON_PLAY));
        assert_eq!(hovered_card_button(center(c.favorite), true, &c), Some(BUTTON_FAVORITE));
        assert_eq!(hovered_card_button(center(c.rename), true, &c), Some(BUTTON_RENAME));
        assert_eq!(hovered_card_button(center(c.delete), true, &c), Some(BUTTON_DELETE));
        assert_eq!(hovered_card_button(center(c.delete), false, &c), None);
        let button = hovered_card_button(center(c.rename), true, &c).unwrap();
        assert_eq!(button_label(button, false), "Rename");
    }

    #[test]
    fn c22175_the_card_hover_uses_the_last_drawn_scroll() {
        // `UserInterface.Update` resolves the hover BEFORE `UIList.DrawSelf`
        // lifts the rows (`UIList.cs:179-186`), so on a scroll change the
        // highlighted card is the one at the LAST DRAWN offset (`a11-cs-02-5`)
        // while the card is painted at the live one.
        let l = resolved_layout(SCREEN, 100.0, 8);
        let live = l.with_scroll(120.0, 8);
        let drawn = live.with_drawn_scroll(40.0, 8);
        // A point at y 280 is inside card 0's drawn box (232-40=192..288) and
        // card 1's live box (232-120+101=213..309): card 0 is hovered.
        let p = Vec2::new(drawn.input_list()[0] + 300.0, 280.0);
        assert_eq!(hover_state(&drawn, 8, 0, p).0, true);
        assert_eq!(hover_state(&drawn, 8, 1, p).0, false);
        // A point inside the drawn card 1 (293..389) but only card 0's live
        // box: the drawn snapshot picks card 1, not card 0.
        let q = Vec2::new(drawn.input_list()[0] + 300.0, 350.0);
        assert_eq!(hover_state(&drawn, 8, 1, q).0, true);
        assert_eq!(hover_state(&drawn, 8, 0, q).0, false);
        // Without a snapshot the live offset stands (`input_scroll` fallback):
        // q 350 is card 2's live box (314..410), not card 1's (213..309).
        assert_eq!(hover_state(&live, 8, 1, q).0, false);
        assert_eq!(hover_state(&live, 8, 2, q).0, true);
    }

    #[test]
    fn c22178_the_card_preview_pet_shoot_gates_on_hide_misc_and_air() {
        // `PreparePetProjectiles` (`UICharacter.cs:55-66`): `hideMisc[0]` and
        // an air `miscEquips[0]` suppress the pet; otherwise its shoot id is
        // the dummy projectile.
        let mut a = save_list::Appearance::default();
        assert_eq!(a.pet_shoot(), None, "air miscEquips[0] has no pet");
        a.misc[0] = (1959, 0, 0, 0); // Baby Grinch Mischief Whistle -> shoot 353
        assert_eq!(a.pet_shoot(), Some(353), "an equipped pet yields a dummy projectile");
        assert_eq!(a.armor_kinds(), [0, 0, 0]);
        // `Player.cs:35765-35767`: the social column (`armor[10..13]`) overrides
        // the drawn head/body/legs per part; a non-armor social item falls back.
        a.armor[0] = 89; // copper helmet
        assert_eq!(a.armor_kinds(), [89, 0, 0]);
        a.armor[10] = 730; // ebonwood head vanity
        assert_eq!(a.armor_kinds(), [730, 0, 0]);
        a.armor[11] = 2; // Dirt Block: bodySlot -1 -> keeps the functional body
        a.armor[1] = 80;
        assert_eq!(a.armor_kinds(), [730, 80, 0]);
        a.hide_misc = 1;
        assert_eq!(a.pet_shoot(), None, "hideMisc[0] hides the pet");
        // The -10 px shift `GetPlayerPosition` applies with a pet (`:122-130`).
        let preview = [497.0, 238.0, 59.0, 58.0];
        let no_pet = crate::ui::char_creation::preview_anchor_with_pet(preview, false);
        let pet = crate::ui::char_creation::preview_anchor_with_pet(preview, true);
        assert_eq!(no_pet[0] - pet[0], 10.0);
        assert_eq!(no_pet[1], pet[1]);
    }

    #[test]
    fn c22170_card_hit_id_resolves_the_pressed_element_not_the_release_pointer() {
        // `UserInterface.cs:249-253`: `ClickEvent` targets `lastDown`, so a
        // press on the card body and a release over a child button stays the
        // body's `(Some(card), None)` — the panel has no `OnLeftClick`
        // (`UICharacterListItem.cs:50-139`).
        let l = resolved_layout(SCREEN, 100.0, 2);
        let favorites = [false; 2];
        let c0 = card_layout(l.list, 0);
        let body_id = select_hit::card_part(0, select_hit::PART_BODY);
        assert_eq!(card_hit_id(&l, &favorites, body_id, false), (Some(0), None));
        // The release point is the Play centre; the live table resolves Play...
        assert_eq!(
            card_hit(&l, &favorites, center(c0.play), false),
            (Some(0), Some(CardAction::Play(0)))
        );
        // ...but the pressed body id does not.
        assert_ne!(
            card_hit_id(&l, &favorites, body_id, false).1,
            Some(CardAction::Play(0))
        );
        // The preview press owns only the double-click arm (`:68`).
        let preview_id = select_hit::card_extra(0, 2, select_hit::EXTRA_PREVIEW);
        assert_eq!(card_hit_id(&l, &favorites, preview_id, false), (Some(0), None));
        assert_eq!(
            card_hit_id(&l, &favorites, preview_id, true),
            (Some(0), Some(CardAction::DoubleClickPlay(0)))
        );
        // A pressed child button still resolves its own action, and an id not
        // in this table is dropped.
        assert_eq!(
            card_hit_id(
                &l,
                &favorites,
                select_hit::card_part(0, select_hit::PART_PLAY),
                false
            ),
            (Some(0), Some(CardAction::Play(0)))
        );
        assert_eq!(card_hit_id(&l, &favorites, 99_999, false), (None, None));
    }

    #[test]
    fn c22177_the_card_preview_draws_accessories_and_dyes() {
        // `UpdateVisibleAccessories`/`UpdateDyes` (`Player.cs:36753-37340`):
        // Star Cloak (532) in functional slot 3 exposes the back accessory and
        // Red Dye (1007) its dye shader; `hideVisibleAccessory[3]` hides the
        // functional item; vanity slot 13 still shows with its default hide.
        let mut eq = [0u16; 20];
        eq[3] = 532;
        let mut dyes = [0u16; 10];
        dyes[3] = 1007;
        let acc = crate::render::player_layers::preview_accessory_slots(
            &eq,
            &dyes,
            &[false; 10],
            false,
        );
        assert!(acc.back > 0);
        assert_eq!(acc.c_back, crate::dye::shader_id_for(1007));
        let mut hide = [false; 10];
        hide[3] = true;
        let hidden = crate::render::player_layers::preview_accessory_slots(
            &eq,
            &dyes,
            &hide,
            false,
        );
        assert_eq!(hidden.back, -1);
        let mut social = [0u16; 20];
        social[13] = 532;
        let acc_social = crate::render::player_layers::preview_accessory_slots(
            &social,
            &dyes,
            &hide,
            false,
        );
        assert!(acc_social.back > 0);
        assert_eq!(
            acc_social.c_back,
            crate::dye::shader_id_for(1007),
            "vanity slot 13 reads dye slot 3 (`dye[j - 10]`)"
        );
        // The appearance carries the hidden flags from the `.plr`.
        let mut a = save_list::Appearance::default();
        a.armor[3] = 532;
        a.dye[3] = 1007;
        a.hide_visible_accessory[3] = true;
        assert!(a.hide_visible_accessory[3]);
        assert_eq!(a.armor_kinds(), [0, 0, 0]);
    }

    /// A5-C0109 — the character card must read the cached `Lookups`
    /// player/hair tables merged over the global `PlayerAssets` instead of
    /// rebuilding `variant_player_assets` (~860 `format!` + hash lookups) per
    /// card per frame; the merged set is memoized per globals/variant/hair.
    #[test]
    fn a5_c0109_card_preview_uses_cached_lookups_and_memoizes_per_variant() {
        let src = include_str!("char_select.rs").replace("\r\n", "\n");
        let at = src.find("fn draw_card(").expect("draw_card");
        let rest = &src[at + 1..];
        let end = rest.find("\nfn ").map_or(rest.len(), |i| i + 1);
        let card = &rest[..end];
        assert!(
            !card.contains("variant_player_assets("),
            "draw_card must not rebuild the full PlayerAssets every frame"
        );
        assert!(card.contains("with_card_preview_assets("));

        let tex = |w: f32| crate::render::BgTex {
            uv: [0.0, 0.0, 1.0, 1.0],
            w,
            h: 1.0,
        };
        let mut lookups = assets::Lookups::default();
        lookups.player_sheets = vec![[None; 16]; 12];
        lookups.player_sheets[4][0] = Some(tex(41.0));
        lookups.player_sheets[4][3] = Some(tex(80.0));
        lookups.player_sheets[4][15] = Some(tex(15.0));
        lookups.player_hair_sheets = vec![None; crate::assets::PLAYER_HAIR_SHEETS];
        lookups.player_hair_sheets[7] = Some(tex(70.0));
        lookups.player_hair_alt_sheets = vec![None; crate::assets::PLAYER_HAIR_SHEETS];
        lookups.player_hair_alt_sheets[7] = Some(tex(71.0));
        let mut globals = crate::render::entities::PlayerAssets::default();
        globals.armor_head = vec![None, Some(tex(290.0))];
        globals.acc_back[2] = Some(tex(92.0));
        globals.long_coat[3] = Some(tex(93.0));

        let a = build_card_preview_assets(&lookups, &globals, 4, 7);
        assert_eq!(a.head, Some(tex(41.0)), "variant body part overrides base");
        assert_eq!(
            a.torso.map(|t| (t.w, t.h)),
            Some((80.0, 224.0)),
            "variant torso keeps the 80x224 crop"
        );
        assert_eq!(a.eyelid, Some(tex(15.0)));
        assert_eq!(a.hair, Some(tex(70.0)));
        assert_eq!(a.hair_alt, Some(tex(71.0)));
        assert_eq!(a.armor_head.get(1).copied().flatten(), Some(tex(290.0)));
        assert_eq!(a.acc_back[2], Some(tex(92.0)));
        assert_eq!(a.long_coat[3], Some(tex(93.0)));
        // A missing table yields None rather than borrowing another variant.
        let empty = build_card_preview_assets(&assets::Lookups::default(), &globals, 4, 7);
        assert!(empty.head.is_none() && empty.hair.is_none());

        // The merged set is cached: the same globals/variant/hair returns the
        // same stored instance on the next frame; hair is part of the key.
        let p1 = with_card_preview_assets(&lookups, &globals, 4, 7, |x| x as *const _ as usize);
        let p2 = with_card_preview_assets(&lookups, &globals, 4, 7, |x| x as *const _ as usize);
        assert_eq!(p1, p2, "second frame reuses the cached PlayerAssets");
        let p3 = with_card_preview_assets(&lookups, &globals, 4, 8, |x| x as *const _ as usize);
        assert_ne!(p1, p3, "a different hair builds its own entry");
        assert!(with_card_preview_assets(&lookups, &globals, 4, 7, |x| {
            x.head == Some(tex(41.0))
        }));
    }

    /// A5-C0523 — `UIList.UIInnerList.DrawChildren` (`UIList.cs:29`) draws a
    /// card only when its AABB collides with the list viewport; scrolled-out
    /// rows must be skipped before `draw_card`.
    #[test]
    fn a5_c0523_scrolled_out_cards_are_culled_by_the_list_viewport() {
        let src = include_str!("char_select.rs").replace("\r\n", "\n");
        let at = src.find("pub fn draw(\n").expect("draw");
        let rest = &src[at + 1..];
        let end = rest.find("\nfn ").map_or(rest.len(), |i| i + 1);
        let draw_fn = &rest[..end];
        assert!(draw_fn.contains("card_intersects_list("));
        assert!(draw_fn.contains("continue;"));

        let l = draw_layout(SCREEN, 100.0, 10, 0.0, 0.0);
        assert!(card_intersects_list(
            l.list,
            card_layout(l.inner_list(), 0).card
        ));
        let far = card_layout(l.inner_list(), 9).card;
        assert!(!card_intersects_list(l.list, far), "row 9 is below the viewport");
        // Strict AABB overlap: touching edges do not collide.
        assert!(!card_intersects_list(
            [0.0, 100.0, 600.0, 546.0],
            [0.0, 646.0, 600.0, 96.0]
        ));
        assert!(card_intersects_list(
            [0.0, 100.0, 600.0, 546.0],
            [0.0, 645.0, 600.0, 96.0]
        ));
        assert!(!card_intersects_list(
            [0.0, 100.0, 600.0, 546.0],
            [0.0, 0.0, 600.0, 96.0]
        ));
        // At max scroll the last row is inside and row 0 is scrolled out.
        let scrolled = draw_layout(SCREEN, 100.0, 10, 10_000.0, 0.0);
        let row0 = card_layout(scrolled.inner_list(), 0).card;
        assert!(!card_intersects_list(scrolled.list, row0));
        let last = card_layout(scrolled.inner_list(), 9).card;
        assert!(card_intersects_list(scrolled.list, last));
    }

    /// A5-C0973 / `UICharacter.cs:139-147`, `Projectile.cs:2026-2027`,
    /// `Main.cs:30888-30890`: the pet dummy is anchored by its hitbox height
    /// (`projectile.height`, 18 for Bunny 111), not the sprite-sheet row
    /// height, and the frame draws centred on `projectile.Center`.
    #[test]
    fn a5_c0973_pet_preview_uses_hitbox_height_and_centers_frame() {
        let bunny = crate::projectile::proj_data(111).expect("Bunny 111 row");
        assert_eq!((bunny.w, bunny.h), (18.0, 18.0), "C# Projectile.cs:2026-2027");
        let anchor = [19.5, 8.0];
        // Dummy top-left = anchor + (20, 42 - 18) = [39.5, 32.0];
        // Center = [48.5, 41.0]; frame top-left = Center - frame/2.
        let pos = pet_preview_sprite_top_left(anchor, (bunny.w, bunny.h), (40.0, 24.0));
        assert_eq!(pos, [28.5, 29.0]);
        // Using the sprite row height (say 48) as the dummy height would have
        // put the dummy at y = 8 + 42 - 48 = 2 instead of 32.
        let old_like = crate::ui::char_creation::preview_pet_position(anchor, 48.0);
        assert_ne!(old_like[1], 32.0);
    }
}
