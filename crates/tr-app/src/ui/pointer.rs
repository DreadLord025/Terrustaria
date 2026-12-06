//! The `UserInterface` pointer machine (`Terraria/UI/UserInterface.cs`): the
//! per-button caches that turn raw press/release edges into `MouseDown`/`MouseUp`/
//! click/`LeftDoubleClick`, the 500 ms double-click window and the 200 ms
//! state-change click disable.
//!
//! Screen-model ruling (plan §"Chosen Approach"): this is a **pure** port — no
//! `UserInterface` object, no gamepad. History/`GoBack` lives in
//! `ui/state_stack.rs` (`UserInterface.cs:276-322`); its `GoBack` is verified
//! dead code in 1.4.5.8 (2026-11-20 grep: all 8 `GoBack()` hits are screens'
//! own private helpers, e.g. `UIWorldCreation.cs:670-674` →
//! `Main.OpenWorldSelectUI()`, never `UserInterface.GoBack`). The machine holds
//! the *timing* half of the C# and is fed
//! `UserInterface` object, no history/`GoBack`, no gamepad. The `GoBack`
//! dead-code claim is VERIFIED (W4-d85 doc-sweep, 2026-11-21): a full
//! `decompiled/` + `decompiled-libs/` sweep for `.GoBack()` finds 8 call
//! sites, every one a UIState's OWN private/static `GoBack` method
//! (`UICharacterCreation.cs:1207/:2378`, `UIWorldCreation.cs:667/:1375`,
//! `UIWorldCreationAdvanced.cs:472/:530`,
//! `UIWorldCreationAdvancedSecretSeedsList.cs:383/:410`) — zero callers of
//! `UserInterface.GoBack` (`UserInterface.cs:305-313`), so the `_history`
//! list (`:51`, appended by `SetState` `:317-321`) is write-only in
//! 1.4.5.8. The machine holds the *timing* half of the C# and is fed
//! element ids by its callers, so the screens keep drawing and hit-testing
//! themselves (the immediate-mode shape of the rest of the `ui` kit).
//!
//! Two call paths share this code:
//! * the in-game path is frame-ticked — `app/frame.rs` advances the clock and the
//!   handlers, which is the C#'s `Update` (`:190-228`);
//! * the front screens (`Main.menuMode == 888`) are event-driven — `app/loop.rs`
//!   hands the machine the press/release as they arrive, like the C# reads
//!   `Main.mouseLeft` inside `Update`'s `HandleClick` (`:214-218`).
//!
//! The clock is `App::anim_time` in milliseconds. `TR_SHOT` pins the frame step to
//! 1/60 (`app/frame.rs:92-104`), so the machine stays deterministic across a
//! screenshot double-run — the C#'s `GameTime.TotalGameTime.TotalMilliseconds`
//! analogue.

/// `UserInterface.cs:41` — `private const double DOUBLE_CLICK_TIME = 500.0;`.
pub const DOUBLE_CLICK_MS: f64 = 500.0;

/// `UserInterface.cs:43` — `private const double STATE_CHANGE_CLICK_DISABLE_TIME = 200.0;`.
pub const STATE_CHANGE_CLICK_DISABLE_MS: f64 = 200.0;

/// One of the two pointer caches (`UserInterface.InputPointerCache`, `:15-39`).
/// The element identity the C# holds as object references is a `u32` id here —
/// the screens assign ids in Phase 2; `None` is the C#'s null `LastDown`/
/// `LastClicked`/`mouseElement`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerCache {
    /// `InputPointerCache.WasDown` (`:17`) — the button's state at the previous
    /// observation, which makes the press/release edges (`HandleClick`'s
    /// `isDown && !cache.WasDown`, `:232`).
    pub(crate) was_down: bool,
    /// `InputPointerCache.LastDown` (`:19`) — the element that took the press.
    pub(crate) last_down: Option<u32>,
    /// `InputPointerCache.LastClicked` (`:21`) — the last *clicked* element, the
    /// double-click comparison (`:236`).
    pub(crate) last_clicked: Option<u32>,
    /// The pressed element's rect at press time — the C#'s `LastDown` object
    /// reference. The release's `lastDown.ContainsPoint` test
    /// (`UserInterface.cs:246`) reads the element, not the current hit table,
    /// so the rect must be captured on the press (`low finding 3`).
    pub(crate) last_down_rect: Option<[f32; 4]>,
    /// `InputPointerCache.LastTimeDown` (`:15`) — ms of the last press.
    pub(crate) last_time_down_ms: f64,
}

impl Default for PointerCache {
    fn default() -> Self {
        Self {
            was_down: false,
            last_down: None,
            last_clicked: None,
            last_down_rect: None,
            last_time_down_ms: f64::NEG_INFINITY,
        }
    }
}

impl PointerCache {
    /// `InputPointerCache.Clear()` (`:33-38`) — drops `LastClicked`/`LastDown` and
    /// resets `LastTimeDown`. `WasDown` is *not* touched here: the C#'s
    /// `ImmediatelyUpdateInputPointers` (`:159-163`) re-syncs it from the live
    /// buttons right after, which is what `PointerState::reset_on_state_change`
    /// ports.
    pub(crate) fn clear(&mut self) {
        self.last_clicked = None;
        self.last_down = None;
        self.last_down_rect = None;
        self.last_time_down_ms = f64::NEG_INFINITY;
    }
}

/// The mouse button — the C#'s `LeftMouse`/`RightMouse` caches (`:53-91`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    Left,
    Right,
}

/// What the machine produced for one observation (`HandleClick`'s four
/// delegates, `UserInterface.cs:55-70`): `MouseDownEvent`, `MouseUpEvent`,
/// `ClickEvent` or `DoubleClickEvent`. Only one is produced per edge, exactly as
/// the C# fires at most one delegate pair per `HandleClick` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerEvent {
    /// `element.LeftMouseDown/RghtMouseDown(evt)` (`:55-58`, `:75-79`).
    Down,
    /// `element.LeftMouseUp/RghtMouseUp(evt)` (`:59-62`, `:80-83`).
    Up,
    /// `element.LeftClick/RghtClick(evt)` — the release inside the down element
    /// (`:249`).
    Click,
    /// `element.LeftDoubleClick/RghtDoubleClick(evt)` (`:238`).
    DoubleClick,
    /// `element.ScrollWheel(UIScrollWheelEvent)` (`UserInterface.cs:221`): the
    /// one-shot wheel dispatch, fired only when an element is under the pointer.
    /// The delta is the accumulated `PlayerInput.ScrollWheelDeltaForUI` the
    /// machine consumed.
    ScrollWheel { delta: i32 },
}

/// The whole machine (`UserInterface`'s pointer half). The `CurrentState`, hover
/// tracking and visibility live with the callers; this is only what turns buttons
/// and element ids into `PointerEvent`s.
#[derive(Clone, Debug)]
pub struct PointerState {
    left: PointerCache,
    right: PointerCache,
    /// `_clickDisabledTimeRemaining` (`:97`) — ms left of the state-change
    /// lockout.
    click_disabled_ms: f64,
    /// `PlayerInput.ScrollWheelDeltaForUI` (`:219-222`) — the wheel delta the
    /// input layer accumulates and `Update` consumes **once** per frame.
    scroll_delta_for_ui: i32,
    /// The C#'s second-press delegate pair (`UserInterface.cs:234-240`): true
    /// when the last `press_at` fired `MouseDown` **and** `DoubleClick`. The
    /// port returns only `DoubleClick`; a `LeftMouseDown` consumer reads this
    /// flag to replay the missing `Down`.
    last_press_also_down: bool,
}

impl Default for PointerState {
    fn default() -> Self {
        Self {
            left: PointerCache::default(),
            right: PointerCache::default(),
            click_disabled_ms: 0.0,
            scroll_delta_for_ui: 0,
            last_press_also_down: false,
        }
    }
}

impl PointerState {
    /// `UserInterface.cs:203-204` — the lockout countdown, in ms, before the
    /// handles that consume it.
    pub fn tick(&mut self, dt_ms: f64) {
        self.click_disabled_ms = (self.click_disabled_ms - dt_ms).max(0.0);
    }

    /// `Update`'s `flag2` (`:204`) — the click lockout is live.
    /// The left button's held state (`UserInterface`'s `MouseLeft`) — the
    /// window's bar drag reads it while the lock is armed (`:424`).
    pub fn left_held(&self) -> bool {
        self.left.was_down
    }

    pub fn clicks_disabled(&self) -> bool {
        self.click_disabled_ms > 0.0
    }

    /// The C#'s paired second-press delegates: the last `press_at` produced
    /// `MouseDownEvent` and `DoubleClickEvent` (`UserInterface.cs:234-240`).
    pub fn last_press_also_down(&self) -> bool {
        self.last_press_also_down
    }

    /// `UserInterface.cs:165-179` — `ResetState`, the `SetState` tail. `held` is
    /// `ImmediatelyUpdateInputPointers`'s snapshot of the two buttons (`:159-163`):
    /// a button held across the switch must not look like a fresh press edge on
    /// the next observation, so `WasDown` is re-synced **before** the caches are
    /// cleared and the lockout armed.
    pub fn reset_on_state_change(&mut self, held: [bool; 2]) {
        self.left.was_down = held[0];
        self.right.was_down = held[1];
        self.left.clear();
        self.right.clear();
        self.last_press_also_down = false;
        self.click_disabled_ms = self.click_disabled_ms.max(STATE_CHANGE_CLICK_DISABLE_MS);
    }

    /// The press edge of `HandleClick` (`UserInterface.cs:232-242`): the
    /// `MouseDown` delegate, the double-click test and the `LastTimeDown` write.
    /// `now_ms` is the clock, `hit` the element under the pointer (`None` = no
    /// element, the C#'s `mouseElement == null` guard at `:232`).
    pub fn press(
        &mut self,
        now_ms: f64,
        button: PointerButton,
        hit: Option<u32>,
    ) -> Option<PointerEvent> {
        self.press_at(now_ms, button, hit, None)
    }

    /// [`PointerState::press`] with the pressed element's rect. The production
    /// front path passes the rect so the release can run the C#'s
    /// `lastDown.ContainsPoint(MousePosition)` against the element that took
    /// the press (`UserInterface.cs:246`) instead of the live hit table.
    pub fn press_at(
        &mut self,
        now_ms: f64,
        button: PointerButton,
        hit: Option<u32>,
        hit_rect: Option<[f32; 4]>,
    ) -> Option<PointerEvent> {
        // The C# fires `MouseDownEvent` and then `DoubleClickEvent` on the
        // second press (`UserInterface.cs:234-240`); the port keeps the single
        // `PointerEvent` but exposes the paired `Down` through this flag so a
        // `UIElement.LeftMouseDown` consumer can still dispatch it.
        self.last_press_also_down = false;
        let cache = match button {
            PointerButton::Left => &mut self.left,
            PointerButton::Right => &mut self.right,
        };
        // `if (isDown && !cache.WasDown && mouseElement != null)` (`:232`).
        if !hit.is_some() {
            cache.was_down = true;
            cache.last_down_rect = None;
            return None;
        }
        let element = hit.expect("checked above");
        // `if (cache.LastClicked == mouseElement && time - cache.LastTimeDown < 500)` (`:236`).
        let double = cache.last_clicked == Some(element)
            && now_ms - cache.last_time_down_ms < DOUBLE_CLICK_MS;
        cache.last_down = Some(element);
        cache.last_down_rect = hit_rect;
        if double {
            // `cache.DoubleClickEvent(...); cache.LastClicked = null;` (`:238-239`).
            cache.last_clicked = None;
            cache.was_down = true;
            cache.last_time_down_ms = now_ms;
            self.last_press_also_down = true;
            return Some(PointerEvent::DoubleClick);
        }
        // `cache.MouseDownEvent(...)` (`:235`) + `cache.LastTimeDown = time` (`:241`).
        cache.was_down = true;
        cache.last_time_down_ms = now_ms;
        Some(PointerEvent::Down)
    }

    /// The release edge of `HandleClick` (`UserInterface.cs:243-253`): the click is
    /// produced only when the pointer is still inside the element that took the
    /// press (`lastDown.ContainsPoint(this.MousePosition)`, `:246`), then the
    /// `MouseUp` delegate and `LastDown = null`.
    pub fn release(
        &mut self,
        now_ms: f64,
        button: PointerButton,
        hit: Option<u32>,
    ) -> Option<PointerEvent> {
        let cache = match button {
            PointerButton::Left => &mut self.left,
            PointerButton::Right => &mut self.right,
        };
        // `else if (!isDown && cache.WasDown && cache.LastDown != null)` (`:243`).
        if cache.last_down.is_none() {
            cache.was_down = false;
            return None;
        }
        let last_down = cache.last_down.expect("checked above");
        // `if (lastDown.ContainsPoint(this.MousePosition))` (`:246`) — the port's
        // analogue is the element still under the pointer.
        let clicked = hit == Some(last_down);
        if clicked {
            // `cache.ClickEvent(...); cache.LastClicked = cache.LastDown;` (`:248-249`).
            cache.last_clicked = cache.last_down;
        }
        let _ = now_ms;
        cache.last_down = None;
        cache.last_down_rect = None;
        cache.was_down = false;
        if clicked {
            Some(PointerEvent::Click)
        } else {
            Some(PointerEvent::Up)
        }
    }

    /// [`PointerState::release`] against the **pressed element's stored rect**:
    /// `lastDown.ContainsPoint(this.MousePosition)` (`UserInterface.cs:246`)
    /// on the truncated XNA rect/point. `hit` is only the legacy fallback for
    /// presses that did not carry a rect ([`PointerState::press`]).
    pub fn release_at(
        &mut self,
        now_ms: f64,
        button: PointerButton,
        mouse: glam::Vec2,
        hit: Option<u32>,
    ) -> Option<PointerEvent> {
        let cache = match button {
            PointerButton::Left => &mut self.left,
            PointerButton::Right => &mut self.right,
        };
        if cache.last_down.is_none() {
            cache.was_down = false;
            return None;
        }
        let last_down = cache.last_down.expect("checked above");
        let clicked = match cache.last_down_rect {
            Some(rect) => crate::ui::in_rect_i32(mouse, rect),
            None => hit == Some(last_down),
        };
        if clicked {
            cache.last_clicked = cache.last_down;
        }
        let _ = now_ms;
        cache.last_down = None;
        cache.last_down_rect = None;
        cache.was_down = false;
        if clicked {
            Some(PointerEvent::Click)
        } else {
            Some(PointerEvent::Up)
        }
    }

    /// `MouseCaptured` (`UserInterface.cs:113-124`): a press is still held down
    /// AND the press actually latched an element (`WasDown && LastDown != null`),
    /// checked for the left button first, else the right. K10-18.
    pub fn mouse_captured(&self) -> bool {
        if self.left.was_down && self.left.last_down.is_some() {
            return true;
        }
        if self.right.was_down && self.right.last_down.is_some() {
            return true;
        }
        false
    }

    /// `PlayerInput`'s wheel accumulation into `ScrollWheelDeltaForUI` — the sum
    /// `UserInterface.Update` later reads at `:219` (`+=` in
    /// `PlayerInput.HandleInput`, so two notches in one frame add).
    pub fn queue_scroll(&mut self, delta: i32) {
        self.scroll_delta_for_ui += delta;
    }

    /// `Update`'s scroll arm (`UserInterface.cs:219-223`): the pending delta is
    /// dispatched to the element under the pointer (`hit` is `GetElementAt`'s
    /// result) and the accumulator is zeroed **whatever the hit**
    /// (`PlayerInput.ScrollWheelDeltaForUI = 0`, `:222`). A zero delta fires
    /// nothing (`:219`'s `!= 0` guard) and leaves nothing pending.
    pub fn scroll_wheel(&mut self, hit: Option<u32>) -> Option<PointerEvent> {
        let delta = self.scroll_delta_for_ui;
        self.scroll_delta_for_ui = 0;
        if delta == 0 {
            return None;
        }
        // `uIElement?.ScrollWheel(...)` (`:221`) — the null-conditional means a
        // miss raises no event, but the `= 0` above still consumed the delta.
        hit.map(|_| PointerEvent::ScrollWheel { delta })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values hand-derived from `UserInterface.cs:230-255` / `:165-179` /
    // `:41,43` — never from this code. The clock is ms like the C#'s
    // `GameTime.TotalGameTime.TotalMilliseconds`; `now = 1000` is the "now" the C#
    // reads from its `time` argument.

    /// One full click: press at `t`, release at the same element at `t + 50`.
    fn click(machine: &mut PointerState, button: PointerButton, t: f64, hit: u32) {
        let down = machine.press(t, button, Some(hit));
        assert_eq!(down, Some(PointerEvent::Down));
        let up = machine.release(t + 50.0, button, Some(hit));
        assert_eq!(up, Some(PointerEvent::Click));
    }

    #[test]
    fn dw_1_1_press_fires_mouse_down_and_a_release_inside_fires_click() {
        let mut m = PointerState::default();
        // `HandleClick`'s press arm (`:232-242`): `LastDown = element`,
        // `MouseDownEvent`, `LastTimeDown = now`.
        assert_eq!(
            m.press(1000.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        // The release arm (`:243-253`): the pointer still inside element 7 → click.
        assert_eq!(
            m.release(1050.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Click)
        );
    }

    #[test]
    fn dw_1_1_a_second_press_within_500ms_is_a_double_click_and_clears_last_clicked() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Left, 1000.0, 7);
        // The second press at 1000 + 300 ms on the same element: the C# fires
        // DoubleClickEvent and clears `LastClicked` (`:236-240`).
        assert_eq!(
            m.press(1300.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::DoubleClick)
        );
        // `LastClicked = null` → a third press is a plain MouseDown again.
        assert_eq!(
            m.press(1400.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
    }

    #[test]
    fn dw_1_1_the_same_pair_past_500ms_is_click_then_down() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Left, 1000.0, 7);
        // `time - cache.LastTimeDown < 500.0` (`:236`) — 600 ms past the press.
        assert_eq!(
            m.press(1600.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
    }

    #[test]
    fn dw_1_1_double_click_requires_the_same_element() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Left, 1000.0, 7);
        // A press on a different element inside the window: `LastClicked != element`
        // (`:236`) → a plain MouseDown, and no double-click.
        assert_eq!(
            m.press(1200.0, PointerButton::Left, Some(9)),
            Some(PointerEvent::Down)
        );
    }

    #[test]
    fn dw_1_2_release_outside_the_down_element_fires_mouse_up_and_no_click() {
        let mut m = PointerState::default();
        assert_eq!(
            m.press(1000.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        // The pointer moved to element 9 before the release: `ContainsPoint` is
        // false (`:246`) → `MouseUpEvent` only, `LastDown = null`.
        assert_eq!(
            m.release(1050.0, PointerButton::Left, Some(9)),
            Some(PointerEvent::Up)
        );
        // And no click is remembered, so the next press on 9 is a MouseDown.
        assert_eq!(
            m.press(1100.0, PointerButton::Left, Some(9)),
            Some(PointerEvent::Down)
        );
    }

    #[test]
    fn dw_1_2_the_state_change_disable_swallows_the_next_press() {
        let mut m = PointerState::default();
        // `ResetState` (`:178`) arms the 200 ms lockout on a state change.
        m.reset_on_state_change([false, false]);
        assert!(m.clicks_disabled());
        // `HandleClick` is not called at all while `_clickDisabledTimeRemaining > 0`
        // (`:214-218`) — the caller must gate on `clicks_disabled()`.
        // After the countdown the press passes again.
        m.tick(200.0);
        assert!(!m.clicks_disabled());
        assert_eq!(
            m.press(1200.0, PointerButton::Left, Some(3)),
            Some(PointerEvent::Down)
        );
    }

    #[test]
    fn dw_1_2_the_right_button_behaves_like_the_left() {
        let mut m = PointerState::default();
        assert_eq!(
            m.press(1000.0, PointerButton::Right, Some(4)),
            Some(PointerEvent::Down)
        );
        assert_eq!(
            m.release(1050.0, PointerButton::Right, Some(4)),
            Some(PointerEvent::Click)
        );
        assert_eq!(
            m.press(1200.0, PointerButton::Right, Some(4)),
            Some(PointerEvent::DoubleClick)
        );
        // The left cache is untouched by the right button's traffic.
        assert_eq!(m.left.last_down, None);
        assert_eq!(m.left.last_clicked, None);
    }

    #[test]
    fn dw_1_3_reset_state_clears_a_stale_was_down() {
        let mut m = PointerState::default();
        // A button held across a `SetState`: the press already happened on the old
        // screen, so `ImmediatelyUpdateInputPointers` (`:159-163`) syncs
        // `WasDown = true` and `ClearPointers` drops `LastDown`.
        m.reset_on_state_change([true, false]);
        // The very next observation is a *release* (`HandleClick`'s else-if,
        // `:243`) whose `LastDown == null` → nothing fires, and `WasDown` goes
        // false, so the following real press is a fresh edge.
        assert_eq!(m.release(1000.0, PointerButton::Left, None), None);
        assert_eq!(
            m.press(1100.0, PointerButton::Left, Some(5)),
            Some(PointerEvent::Down)
        );
    }

    #[test]
    fn dw_1_3_the_disable_countdown_decays_to_zero_and_clamps() {
        let mut m = PointerState::default();
        m.reset_on_state_change([false, false]);
        m.tick(150.0);
        assert!(m.clicks_disabled());
        // `Math.Max(0.0, remaining - elapsed)` (`:203`) — never negative.
        m.tick(150.0);
        assert!(!m.clicks_disabled());
        m.tick(1000.0);
        assert!(!m.clicks_disabled());
    }

    #[test]
    fn a_press_with_no_element_under_the_pointer_fires_nothing() {
        let mut m = PointerState::default();
        // `isDown && !cache.WasDown && mouseElement != null` (`:232`) — the C#'
        // `GetElementAt` miss. `WasDown` is still synced so the release stays an
        // edge-less no-op.
        assert_eq!(m.press(1000.0, PointerButton::Left, None), None);
        assert_eq!(m.release(1050.0, PointerButton::Left, None), None);
        assert!(!m.mouse_captured());
    }

    #[test]
    fn mouse_captured_tracks_any_held_button() {
        let mut m = PointerState::default();
        assert_eq!(
            m.press(1000.0, PointerButton::Left, Some(1)),
            Some(PointerEvent::Down)
        );
        assert!(m.mouse_captured());
        m.release(1050.0, PointerButton::Left, Some(1));
        // `MouseCaptured` reads `WasDown` (`:113-124`) — never latched true.
        assert!(!m.mouse_captured());
    }

    #[test]
    fn the_double_click_window_boundary_is_exclusive() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Left, 1000.0, 2);
        // Exactly 500 ms is *not* inside the window (`< 500.0`, `:236`).
        assert_eq!(
            m.press(1500.0, PointerButton::Left, Some(2)),
            Some(PointerEvent::Down)
        );
        // One ms inside is.
        let mut n = PointerState::default();
        click(&mut n, PointerButton::Left, 1000.0, 2);
        assert_eq!(
            n.press(1499.0, PointerButton::Left, Some(2)),
            Some(PointerEvent::DoubleClick)
        );
    }

    /// S1-H-4: `Update`'s scroll arm (`UserInterface.cs:219-223`) — the
    /// accumulated `PlayerInput.ScrollWheelDeltaForUI` is dispatched to the
    /// element under the pointer and consumed **once**.
    #[test]
    fn dw_1_4_the_scroll_wheel_fires_once_on_the_element_under_the_pointer() {
        let mut m = PointerState::default();
        // Two notches in one frame `+=` into `ScrollWheelDeltaForUI`.
        m.queue_scroll(1);
        m.queue_scroll(2);
        // `uIElement?.ScrollWheel(new UIScrollWheelEvent(..., delta))` (`:221`)
        // with the summed delta.
        assert_eq!(
            m.scroll_wheel(Some(7)),
            Some(PointerEvent::ScrollWheel { delta: 3 })
        );
        // `PlayerInput.ScrollWheelDeltaForUI = 0` (`:222`) — the next read in
        // the same frame fires nothing (the `!= 0` guard at `:219`).
        assert_eq!(m.scroll_wheel(Some(7)), None);
    }

    #[test]
    fn dw_1_4_a_scroll_with_no_element_still_consumes_the_delta() {
        let mut m = PointerState::default();
        m.queue_scroll(-1);
        // `uIElement?.` (`:221`): a `GetElementAt` miss raises nothing...
        assert_eq!(m.scroll_wheel(None), None);
        // ... but the trailing `= 0` still ran: no stale delta leaks into the
        // next read.
        assert_eq!(m.scroll_wheel(Some(7)), None);
    }

    #[test]
    fn dw_1_4_a_zero_delta_fires_nothing() {
        let mut m = PointerState::default();
        // The `!= 0` guard (`:219`) skips the whole arm for a zero wheel.
        assert_eq!(m.scroll_wheel(Some(7)), None);
        m.queue_scroll(0);
        assert_eq!(m.scroll_wheel(Some(7)), None);
    }

    /// The release's click test is `lastDown.ContainsPoint(MousePosition)`
    /// (`UserInterface.cs:246`) — against the **pressed element's** rect, not
    /// the live hit table. An overlay can be on top at release and the C#
    /// still clicks the original element.
    #[test]
    fn w5_release_uses_the_stored_down_rect_not_the_live_hit() {
        let mut m = PointerState::default();
        assert_eq!(
            m.press_at(
                1000.0,
                PointerButton::Left,
                Some(7),
                Some([10.0, 10.0, 20.0, 20.0])
            ),
            Some(PointerEvent::Down)
        );
        // Inside the stored rect (10..30) but a different element (9) is the
        // live hit: the C# clicks the stored `lastDown` (7).
        assert_eq!(
            m.release_at(1050.0, PointerButton::Left, glam::Vec2::new(20.0, 20.0), Some(9)),
            Some(PointerEvent::Click)
        );
        // Outside the stored rect (the exclusive right edge) → MouseUp only.
        let mut n = PointerState::default();
        n.press_at(
            1000.0,
            PointerButton::Left,
            Some(7),
            Some([10.0, 10.0, 20.0, 20.0]),
        );
        assert_eq!(
            n.release_at(1050.0, PointerButton::Left, glam::Vec2::new(30.0, 20.0), Some(7)),
            Some(PointerEvent::Up)
        );
    }

    /// The C# second press raises `MouseDown` **and** `DoubleClick`
    /// (`UserInterface.cs:234-240`); the single-event port exposes the paired
    /// `Down` through `last_press_also_down`.
    #[test]
    fn w5_a_double_press_also_reports_the_down_event() {
        let mut m = PointerState::default();
        assert_eq!(
            m.press(1000.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        assert!(!m.last_press_also_down(), "a plain Down is not a double");
        assert_eq!(
            m.release(1050.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Click)
        );
        assert_eq!(
            m.press(1200.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::DoubleClick)
        );
        assert!(
            m.last_press_also_down(),
            "the double press pairs MouseDown with DoubleClick"
        );
        // A later plain press clears the flag again.
        assert_eq!(
            m.press(1700.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        assert!(!m.last_press_also_down());
    }
}
