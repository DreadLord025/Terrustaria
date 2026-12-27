//! The `UserInterface` pointer machine (`Terraria/UI/UserInterface.cs`): the
//! per-button caches that turn raw press/release edges into `MouseDown`/`MouseUp`/
//! click/`LeftDoubleClick`, the 500 ms double-click window and the 200 ms
//! state-change click disable.
//!
//! Screen-model ruling (plan §"Chosen Approach"): this is a **pure** port — no
//! `UserInterface` object, no gamepad. History/`GoBack` lives in
//! `ui/state_stack.rs` (`UserInterface.cs:280-326`); its `GoBack` is verified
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
//! `UserInterface.GoBack` (`UserInterface.cs:309-317`), so the `_history`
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
    /// `InputPointerCache.WasDown` (`:19`) — the button's state at the previous
    /// observation, which makes the press/release edges (`HandleClick`'s
    /// `isDown && !cache.WasDown`, `:236`).
    pub(crate) was_down: bool,
    /// `InputPointerCache.LastDown` (`:21`) — the element that took the press.
    pub(crate) last_down: Option<u32>,
    /// `InputPointerCache.LastClicked` (`:23`) — the last *clicked* element, the
    /// double-click comparison (`:240`).
    pub(crate) last_clicked: Option<u32>,
    /// The pressed element's rect at press time — the C#'s `LastDown` object
    /// reference. The release's `lastDown.ContainsPoint` test
    /// (`UserInterface.cs:250`) reads the element, not the current hit table,
    /// so the rect must be captured on the press (`low finding 3`).
    pub(crate) last_down_rect: Option<[f32; 4]>,
    /// The C# fires `MouseDownEvent` **and** `DoubleClickEvent` on the same
    /// (second) press (`UserInterface.cs:236-246`); the port keeps the single
    /// `PointerEvent` and exposes the paired `Down` through this flag so a
    /// `LeftMouseDown` consumer can replay it. The flag is **per button**, like
    /// the cache itself — a Right press must not clear a Left pairing.
    pub(crate) last_press_also_down: bool,
    /// The C# fires `ClickEvent` **and** `MouseUpEvent` on the same release
    /// inside the down element (`UserInterface.cs:250-255`); the port keeps
    /// the single `PointerEvent` and exposes the paired `Up` through this flag
    /// so a `MouseUp` consumer can replay it. The flag is **per button**, like
    /// the cache itself — a Right release must not disturb a Left pairing.
    pub(crate) last_release_also_up: bool,
    /// `InputPointerCache.LastTimeDown` (`:17`) — ms of the last press.
    pub(crate) last_time_down_ms: f64,
}

impl Default for PointerCache {
    fn default() -> Self {
        Self {
            was_down: false,
            last_down: None,
            last_clicked: None,
            last_down_rect: None,
            last_press_also_down: false,
            last_release_also_up: false,
            last_time_down_ms: f64::NEG_INFINITY,
        }
    }
}

impl PointerCache {
    /// `InputPointerCache.Clear()` (`:33-38`) — drops `LastClicked`/`LastDown` and
    /// resets `LastTimeDown`. `WasDown` is *not* touched here: the C#'s
    /// `ImmediatelyUpdateInputPointers` (`:159-163`) re-syncs it from the live
    /// buttons right after, which is what `PointerState::reset_on_state_change`
    /// ports. The paired-`Down`/paired-`Up` flags have no C# field (the port's
    /// stand-ins for the two delegates fired in one edge arm) and are cleared
    /// with the cache.
    pub(crate) fn clear(&mut self) {
        self.last_clicked = None;
        self.last_down = None;
        self.last_down_rect = None;
        self.last_press_also_down = false;
        self.last_release_also_up = false;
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
    /// `element.LeftClick/RghtClick(evt)` (`UserInterface.cs:252`) — the release
    /// inside the down element. The C# also fires `cache.MouseUpEvent(lastDown)`
    /// unconditionally on that same release (`:255`), so a `Click` carries the
    /// paired `Up` exposed through [`PointerState::last_release_also_up`]. The
    /// event carries no id: the target is the pressed element, readable through
    /// [`PointerState::last_clicked`] (the C# fires the handler on its
    /// `lastDown`, `:249-253`).
    Click,
    /// `element.LeftDoubleClick/RghtDoubleClick(evt)` (`:242`).
    DoubleClick,
    /// `element.ScrollWheel(UIScrollWheelEvent)` (`UserInterface.cs:225`): the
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
    /// `PlayerInput.ScrollWheelDeltaForUI` (`:223-227`) — the wheel delta the
    /// input layer accumulates and `Update` consumes **once** per frame.
    scroll_delta_for_ui: i32,
}

impl Default for PointerState {
    fn default() -> Self {
        Self {
            left: PointerCache::default(),
            right: PointerCache::default(),
            click_disabled_ms: 0.0,
            scroll_delta_for_ui: 0,
        }
    }
}

impl PointerState {
    /// `UserInterface.cs:207-208` — the lockout countdown, in ms, before the
    /// handles that consume it.
    pub fn tick(&mut self, dt_ms: f64) {
        self.click_disabled_ms = (self.click_disabled_ms - dt_ms).max(0.0);
    }

    /// `Update`'s `flag2` (`:208`) — the click lockout is live.
    pub fn clicks_disabled(&self) -> bool {
        self.click_disabled_ms > 0.0
    }

    /// The C#'s paired second-press delegates: the last **left** `press_at`
    /// produced `MouseDownEvent` and `DoubleClickEvent`
    /// (`UserInterface.cs:239-244`). Convenience wrapper over
    /// [`PointerState::last_press_also_down_for`] for the left-button release
    /// paths (`app/loop.rs`, `app/flow.rs`); both caches carry their own flag
    /// (`:53-91`).
    pub fn last_press_also_down(&self) -> bool {
        self.last_press_also_down_for(PointerButton::Left)
    }

    /// The paired-`Down` flag of `button`'s cache: the last press on that button
    /// produced `MouseDownEvent` and `DoubleClickEvent`
    /// (`UserInterface.cs:239-244`). The two `InputPointerCache` instances are
    /// independent (`:53-91`), so a Right press never clears a Left pairing and
    /// a Left press never clears a Right one.
    pub fn last_press_also_down_for(&self, button: PointerButton) -> bool {
        match button {
            PointerButton::Left => self.left.last_press_also_down,
            PointerButton::Right => self.right.last_press_also_down,
        }
    }

    /// The paired-`Up` flag of `button`'s cache: the last release on that button
    /// returned [`PointerEvent::Click`] and the C# also fired
    /// `cache.MouseUpEvent(lastDown)` on that same release
    /// (`UserInterface.cs:252-255`). A release outside the pressed element
    /// raises only `MouseUpEvent` (`:255`) and clears the flag.
    pub fn last_release_also_up(&self, button: PointerButton) -> bool {
        match button {
            PointerButton::Left => self.left.last_release_also_up,
            PointerButton::Right => self.right.last_release_also_up,
        }
    }

    /// `InputPointerCache.LastDown` (`UserInterface.cs:21`) — the element that
    /// took `button`'s press, `None` between releases. The C# resolves the
    /// release handlers from this `lastDown` (`:249-256`), so a caller holding
    /// only the bare [`PointerEvent::Click`] can act on the pressed element
    /// through this id instead of re-hitting the live pointer (the a12-s03-1
    /// stored-rect click).
    pub fn last_down(&self, button: PointerButton) -> Option<u32> {
        match button {
            PointerButton::Left => self.left.last_down,
            PointerButton::Right => self.right.last_down,
        }
    }

    /// `InputPointerCache.LastClicked` (`UserInterface.cs:23`) — the element the
    /// last [`PointerEvent::Click`] fired on (`cache.LastClicked = cache.LastDown`,
    /// `:253`), cleared by the next double-click press (`:243`). Read it after a
    /// `Click` to dispatch to the element that took the press rather than to
    /// whatever is under the live pointer.
    pub fn last_clicked(&self, button: PointerButton) -> Option<u32> {
        match button {
            PointerButton::Left => self.left.last_clicked,
            PointerButton::Right => self.right.last_clicked,
        }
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
        self.click_disabled_ms = self.click_disabled_ms.max(STATE_CHANGE_CLICK_DISABLE_MS);
    }

    /// The press edge of `HandleClick` (`UserInterface.cs:236-246`): the
    /// `MouseDown` delegate, the double-click test and the `LastTimeDown` write.
    /// `now_ms` is the clock, `hit` the element under the pointer (`None` = no
    /// element, the C#'s `mouseElement == null` guard at `:236`).
    ///
    /// Id-only test/legacy helper (no release point or rect). A press that has
    /// the pressed element's geometry must use [`PointerState::press_at`] so the
    /// release can run the C#'s `lastDown.ContainsPoint(MousePosition)`.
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
    /// the press (`UserInterface.cs:250`) instead of the live hit table.
    ///
    /// A press that arrives while the button's cache is already down is not an
    /// edge (`isDown && !cache.WasDown`, `UserInterface.cs:236`) and returns
    /// `None` without touching the cache — the same no-op the C#'s per-frame
    /// `HandleClick` takes on held frames.
    pub fn press_at(
        &mut self,
        now_ms: f64,
        button: PointerButton,
        hit: Option<u32>,
        hit_rect: Option<[f32; 4]>,
    ) -> Option<PointerEvent> {
        // The C# fires `MouseDownEvent` and then `DoubleClickEvent` on the
        // second press (`UserInterface.cs:239-242`); the port keeps the single
        // `PointerEvent` but exposes the paired `Down` through this flag so a
        // `UIElement.LeftMouseDown` consumer can still dispatch it. The flag is
        // per button: this press clears only its own button's pairing.
        let cache = match button {
            PointerButton::Left => &mut self.left,
            PointerButton::Right => &mut self.right,
        };
        // `isDown && !cache.WasDown` (`UserInterface.cs:236`): a repeated press
        // while the cache is already down is not an edge. `WasDown` is already
        // true, so nothing changes (the C# still writes `cache.WasDown = isDown`
        // at `:258`, which leaves it true).
        if cache.was_down {
            return None;
        }
        cache.last_press_also_down = false;
        // `if (isDown && !cache.WasDown && mouseElement != null)` (`:236`).
        if !hit.is_some() {
            cache.was_down = true;
            cache.last_down_rect = None;
            return None;
        }
        let element = hit.expect("checked above");
        // `if (cache.LastClicked == mouseElement && time - cache.LastTimeDown < 500)` (`:240`).
        // A08-0156 / UserInterface.cs:240 — C#'s `TotalGameTime` is monotonic,
        // but the port's `anim_time` wraps at 3600 s (`app/frame.rs:379`), so a
        // backward clock step made the delta negative and `< 500` true. A
        // non-negative delta keeps a wrap/step back a plain press, as in C#.
        let double = cache.last_clicked == Some(element)
            && now_ms >= cache.last_time_down_ms
            && now_ms - cache.last_time_down_ms < DOUBLE_CLICK_MS;
        cache.last_down = Some(element);
        cache.last_down_rect = hit_rect;
        if double {
            // `cache.DoubleClickEvent(...); cache.LastClicked = null;` (`:242-243`).
            cache.last_clicked = None;
            cache.was_down = true;
            cache.last_time_down_ms = now_ms;
            cache.last_press_also_down = true;
            return Some(PointerEvent::DoubleClick);
        }
        // `cache.MouseDownEvent(...)` (`:239`) + `cache.LastTimeDown = time` (`:245`).
        cache.was_down = true;
        cache.last_time_down_ms = now_ms;
        Some(PointerEvent::Down)
    }

    /// The release edge of `HandleClick` (`UserInterface.cs:247-256`): the click is
    /// produced only when the pointer is still inside the element that took the
    /// press (`lastDown.ContainsPoint(this.MousePosition)`, `:250`), then the
    /// `MouseUp` delegate (`:255`, fired on every release — paired with the click
    /// through [`PointerState::last_release_also_up`]) and `LastDown = null`
    /// (`:256`).
    ///
    /// This is the id-only pair with [`PointerState::press`]; a press that
    /// carried a rect ([`PointerState::press_at`]) must be released through
    /// [`PointerState::release_at`], which can test that rect.
    ///
    /// Approximation (no rect): `hit == Some(last_down)` stands in for
    /// `lastDown.ContainsPoint(MousePosition)` (`:250`), so it diverges when
    /// another element is hit while the pointer is still inside `lastDown`'s
    /// rect (C# clicks `lastDown`, this returns `Up`). Tests/legacy only —
    /// production releases go through [`PointerState::release_at_live`], which
    /// tests the live rect.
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
        // Mixed-pair guard: `press_at` stores the pressed element's rect and
        // only `release_at` can test it against the release point. Releasing a
        // rect-carrying press here would drop the stored rect silently.
        debug_assert!(
            cache.last_down_rect.is_none(),
            "a press_at must be released through release_at"
        );
        // `else if (!isDown && cache.WasDown && cache.LastDown != null)` (`:247`).
        if cache.last_down.is_none() {
            cache.was_down = false;
            cache.last_release_also_up = false;
            return None;
        }
        let last_down = cache.last_down.expect("checked above");
        // `if (lastDown.ContainsPoint(this.MousePosition))` (`:250`) — id-only
        // fallback: the element still under the pointer stands in for the rect
        // test (see the approximation note above; tests/legacy only).
        let clicked = hit == Some(last_down);
        if clicked {
            // `cache.ClickEvent(...); cache.LastClicked = cache.LastDown;` (`:252-253`).
            cache.last_clicked = cache.last_down;
        }
        let _ = now_ms;
        cache.last_down = None;
        cache.last_down_rect = None;
        cache.was_down = false;
        // `cache.MouseUpEvent(lastDown, ...)` (`:255`) runs on every release arm,
        // after `ClickEvent` when clicked: `Click` is the pair Click + Up, and the
        // paired `Up` is exposed through `last_release_also_up`.
        cache.last_release_also_up = clicked;
        if clicked {
            Some(PointerEvent::Click)
        } else {
            Some(PointerEvent::Up)
        }
    }

    /// [`PointerState::release`] against the **pressed element's stored rect**:
    /// `lastDown.ContainsPoint(this.MousePosition)` (`UserInterface.cs:250`)
    /// on the truncated XNA rect/point. `hit` is only the legacy fallback for
    /// presses that did not carry a rect ([`PointerState::press`]).
    ///
    /// The stored rect is the press-time capture; a caller that can resolve the
    /// pressed element's **current** rect at release should use
    /// [`PointerState::release_at_live`] instead (the C#'s `lastDown` is a live
    /// `UIElement`, `:249-250`).
    pub fn release_at(
        &mut self,
        now_ms: f64,
        button: PointerButton,
        mouse: glam::Vec2,
        hit: Option<u32>,
    ) -> Option<PointerEvent> {
        self.release_at_live(now_ms, button, mouse, hit, None)
    }

    /// [`PointerState::release_at`] with the pressed element's **live rect**,
    /// resolved by the caller at release time (`front_press_rect(last_down)`
    /// on the port's front path). The C#'s `lastDown.ContainsPoint(...)`
    /// (`UserInterface.cs:250`) reads the `UIElement`'s current `_dimensions`,
    /// not a press-time snapshot, so `live_rect` takes precedence over the
    /// rect captured by [`PointerState::press_at`]; `None` keeps that capture
    /// (and the `hit` id compare when the press carried no rect at all).
    pub fn release_at_live(
        &mut self,
        now_ms: f64,
        button: PointerButton,
        mouse: glam::Vec2,
        hit: Option<u32>,
        live_rect: Option<[f32; 4]>,
    ) -> Option<PointerEvent> {
        let cache = match button {
            PointerButton::Left => &mut self.left,
            PointerButton::Right => &mut self.right,
        };
        if cache.last_down.is_none() {
            cache.was_down = false;
            cache.last_release_also_up = false;
            return None;
        }
        let last_down = cache.last_down.expect("checked above");
        let clicked = match live_rect.or(cache.last_down_rect) {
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
        // `cache.ClickEvent(lastDown); ... cache.MouseUpEvent(lastDown);`
        // (`:252-255`): a click release is the pair Click + Up, reported as the
        // single `Click` event plus the paired `Up` through this flag.
        cache.last_release_also_up = clicked;
        if clicked {
            Some(PointerEvent::Click)
        } else {
            Some(PointerEvent::Up)
        }
    }

    /// Focus-loss release of both button caches (A09-0049): `UserInterface.
    /// HandleClick`'s release arm (`UserInterface.cs:247-258`) with
    /// `isDown = false` — while unfocused the C# `MouseInfo` is all-`Released`
    /// (`PlayerInput.cs:1412-1416`), keeping the frozen `MousePosition`, so a
    /// latched `LastDown` inside its element raises `Click` (+ paired `Up`,
    /// `LastClicked = LastDown`), else `Up`; then `LastDown = null` and
    /// `WasDown = false` unconditionally (`:258`). Returns the event of the
    /// left button first, else the right (the port's single-event model).
    pub fn release_on_focus_loss(
        &mut self,
        mouse: glam::Vec2,
        hit: Option<u32>,
        live_rect: Option<[f32; 4]>,
    ) -> Option<PointerEvent> {
        let mut event = None;
        for (button, rect) in [
            (PointerButton::Left, live_rect),
            (PointerButton::Right, None),
        ] {
            let cache = match button {
                PointerButton::Left => &mut self.left,
                PointerButton::Right => &mut self.right,
            };
            if cache.was_down && cache.last_down.is_some() {
                let last_down = cache.last_down.expect("checked above");
                // `if (lastDown.ContainsPoint(MousePosition))` (`:250`).
                let clicked = match rect.or(cache.last_down_rect) {
                    Some(r) => crate::ui::in_rect_i32(mouse, r),
                    None => hit == Some(last_down),
                };
                if clicked {
                    // `cache.ClickEvent(...); cache.LastClicked = cache.LastDown;`
                    // (`:252-253`).
                    cache.last_clicked = cache.last_down;
                }
                cache.last_down = None;
                cache.last_down_rect = None;
                // `cache.MouseUpEvent(lastDown, ...)` (`:255`) runs on every
                // release arm; `Click` carries the paired `Up` via
                // `last_release_also_up`.
                cache.last_release_also_up = clicked;
                if event.is_none() {
                    event = Some(if clicked {
                        PointerEvent::Click
                    } else {
                        PointerEvent::Up
                    });
                }
            } else {
                cache.last_release_also_up = false;
            }
            cache.was_down = false;
        }
        event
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

    /// `PlayerInput.MouseInput`'s raw wheel accumulator (`ScrollWheelValue +=
    /// MouseInfo.ScrollWheelValue`, `PlayerInput.cs:1419`; reset each
    /// `UpdateInput` at `:877-878`), which the same update copies into
    /// `ScrollWheelDeltaForUI = ScrollWheelDelta` (`:902-903`). `UserInterface.Update`
    /// reads that field at `:223`. The port models it as one per-frame sum: the
    /// callers (`app/loop.rs`) queue the notches and consume them immediately
    /// in the same wheel arm, so two notches in one frame add — as they do in
    /// C#'s `ScrollWheelValue`.
    pub fn queue_scroll(&mut self, delta: i32) {
        self.scroll_delta_for_ui += delta;
    }

    /// `Update`'s scroll arm (`UserInterface.cs:223-227`): the pending delta is
    /// dispatched to the element under the pointer (`hit` is `GetElementAt`'s
    /// result) and the accumulator is zeroed **whatever the hit**
    /// (`PlayerInput.ScrollWheelDeltaForUI = 0`, `:226`). A zero delta fires
    /// nothing (`:223`'s `!= 0` guard) and leaves nothing pending.
    pub fn scroll_wheel(&mut self, hit: Option<u32>) -> Option<PointerEvent> {
        let delta = self.scroll_delta_for_ui;
        self.scroll_delta_for_ui = 0;
        if delta == 0 {
            return None;
        }
        // `uIElement?.ScrollWheel(...)` (`:225`) — the null-conditional means a
        // miss raises no event, but the `= 0` above still consumed the delta.
        hit.map(|_| PointerEvent::ScrollWheel { delta })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values hand-derived from `UserInterface.cs:234-259` / `:165-179` /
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
        // `HandleClick`'s press arm (`:236-246`): `LastDown = element`,
        // `MouseDownEvent`, `LastTimeDown = now`.
        assert_eq!(
            m.press(1000.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        // The release arm (`:247-256`): the pointer still inside element 7 → click.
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
        // DoubleClickEvent and clears `LastClicked` (`:240-243`).
        assert_eq!(
            m.press(1300.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::DoubleClick)
        );
        // A press while still held is not an edge (`isDown && !cache.WasDown`,
        // `:236`); the button has to come up first (`!isDown && cache.WasDown`,
        // `:247`). Releasing outside `lastDown` (`ContainsPoint` false, `:250`)
        // leaves `LastClicked` null, so the next press is a plain MouseDown.
        assert_eq!(
            m.press(1350.0, PointerButton::Left, Some(7)),
            None,
            "still held: not a press edge"
        );
        assert_eq!(
            m.release(1360.0, PointerButton::Left, Some(9)),
            Some(PointerEvent::Up)
        );
        assert_eq!(
            m.press(1400.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
    }

    #[test]
    fn dw_1_1_the_same_pair_past_500ms_is_click_then_down() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Left, 1000.0, 7);
        // `time - cache.LastTimeDown < 500.0` (`:240`) — 600 ms past the press.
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
        // (`:240`) → a plain MouseDown, and no double-click.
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
        // false (`:250`) → `MouseUpEvent` only, `LastDown = null`.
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
        // (`:218-222`) — the caller must gate on `clicks_disabled()`.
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
        // `:247`) whose `LastDown == null` → nothing fires, and `WasDown` goes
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
        // `Math.Max(0.0, remaining - elapsed)` (`:207`) — never negative.
        m.tick(150.0);
        assert!(!m.clicks_disabled());
        m.tick(1000.0);
        assert!(!m.clicks_disabled());
    }

    #[test]
    fn a_press_with_no_element_under_the_pointer_fires_nothing() {
        let mut m = PointerState::default();
        // `isDown && !cache.WasDown && mouseElement != null` (`:236`) — the C#'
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
        // Exactly 500 ms is *not* inside the window (`< 500.0`, `:240`).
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

    /// S1-H-4: `Update`'s scroll arm (`UserInterface.cs:223-227`) — the
    /// accumulated `PlayerInput.ScrollWheelDeltaForUI` is dispatched to the
    /// element under the pointer and consumed **once**.
    #[test]
    fn dw_1_4_the_scroll_wheel_fires_once_on_the_element_under_the_pointer() {
        let mut m = PointerState::default();
        // Two notches in one input update: C# sums them in the raw
        // `ScrollWheelValue` (`+=` at `PlayerInput.cs:1419`) and then assigns
        // `ScrollWheelDeltaForUI = ScrollWheelDelta` once (`:902-903`); the
        // port's `queue_scroll` is that raw sum.
        m.queue_scroll(1);
        m.queue_scroll(2);
        // `uIElement?.ScrollWheel(new UIScrollWheelEvent(..., delta))` (`:225`)
        // with the summed delta.
        assert_eq!(
            m.scroll_wheel(Some(7)),
            Some(PointerEvent::ScrollWheel { delta: 3 })
        );
        // `PlayerInput.ScrollWheelDeltaForUI = 0` (`:226`) — the next read in
        // the same frame fires nothing (the `!= 0` guard at `:223`).
        assert_eq!(m.scroll_wheel(Some(7)), None);
    }

    #[test]
    fn dw_1_4_a_scroll_with_no_element_still_consumes_the_delta() {
        let mut m = PointerState::default();
        m.queue_scroll(-1);
        // `uIElement?.` (`:225`): a `GetElementAt` miss raises nothing...
        assert_eq!(m.scroll_wheel(None), None);
        // ... but the trailing `= 0` still ran: no stale delta leaks into the
        // next read.
        assert_eq!(m.scroll_wheel(Some(7)), None);
    }

    #[test]
    fn dw_1_4_a_zero_delta_fires_nothing() {
        let mut m = PointerState::default();
        // The `!= 0` guard (`:223`) skips the whole arm for a zero wheel.
        assert_eq!(m.scroll_wheel(Some(7)), None);
        m.queue_scroll(0);
        assert_eq!(m.scroll_wheel(Some(7)), None);
    }

    /// The release's click test is `lastDown.ContainsPoint(MousePosition)`
    /// (`UserInterface.cs:250`) — against the **pressed element's** rect, not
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

    /// The C#'s `lastDown` is a live `UIElement`, so `ContainsPoint`
    /// (`UserInterface.cs:250`) reads its **current** `_dimensions`: the live
    /// rect resolved at release wins over the press-time capture.
    #[test]
    fn w5_release_uses_the_live_rect_when_the_caller_supplies_one() {
        let mut m = PointerState::default();
        m.press_at(
            1000.0,
            PointerButton::Left,
            Some(7),
            Some([10.0, 10.0, 20.0, 20.0]),
        );
        // The card moved before the release: the live rect (100..120)
        // contains the pointer, the stored rect (10..30) does not.
        assert_eq!(
            m.release_at_live(
                1050.0,
                PointerButton::Left,
                glam::Vec2::new(110.0, 110.0),
                Some(9),
                Some([100.0, 100.0, 20.0, 20.0]),
            ),
            Some(PointerEvent::Click)
        );
        // The reverse: inside the press capture but outside the live rect →
        // MouseUp only (the C# would see `ContainsPoint == false`).
        let mut n = PointerState::default();
        n.press_at(
            1000.0,
            PointerButton::Left,
            Some(7),
            Some([10.0, 10.0, 20.0, 20.0]),
        );
        assert_eq!(
            n.release_at_live(
                1050.0,
                PointerButton::Left,
                glam::Vec2::new(20.0, 20.0),
                Some(7),
                Some([100.0, 100.0, 20.0, 20.0]),
            ),
            Some(PointerEvent::Up)
        );
    }

    /// The C# keeps the target on its caches (`LastDown`/`LastClicked`,
    /// `UserInterface.cs:21-23`); the port's event is id-less, so the caller
    /// resolves it from these read accessors.
    #[test]
    fn w5_the_pressed_and_clicked_ids_are_readable() {
        let mut m = PointerState::default();
        assert_eq!(m.last_down(PointerButton::Left), None);
        assert_eq!(
            m.press(1000.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        assert_eq!(m.last_down(PointerButton::Left), Some(7));
        assert_eq!(m.last_clicked(PointerButton::Left), None);
        assert_eq!(
            m.release(1050.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Click)
        );
        // `LastDown = null` after the release, `LastClicked = LastDown` set.
        assert_eq!(m.last_down(PointerButton::Left), None);
        assert_eq!(m.last_clicked(PointerButton::Left), Some(7));
        // The caches are per button: the right button never saw that press.
        assert_eq!(m.last_clicked(PointerButton::Right), None);
    }

    /// The C# second press raises `MouseDown` **and** `DoubleClick`
    /// (`UserInterface.cs:236-242`); the single-event port exposes the paired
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
        // The release arm (`!isDown && cache.WasDown && cache.LastDown != null`,
        // `:247`) clears `WasDown`, so the next press is an edge again.
        assert_eq!(
            m.release(1250.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Click)
        );
        // A later plain press clears the flag again (500 ms from the double
        // press — outside the `< 500.0` window, `:240`).
        assert_eq!(
            m.press(1700.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        assert!(!m.last_press_also_down());
    }

    /// The release **after** a `DoubleClick`: the C# raises the second press's
    /// `DoubleClickEvent` and clears `LastClicked` (`UserInterface.cs:242-243`),
    /// then the trailing release is an ordinary `ClickEvent` on the same
    /// element (`:250-253`) and re-sets `LastClicked = LastDown`. The caller
    /// suppresses the duplicate dispatch (`app/loop.rs`'s `last_press_also_down`
    /// gate), so the machine's own edge must stay a `Click`.
    #[test]
    fn w5_release_after_a_double_press_still_clicks() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Left, 1000.0, 7);
        assert_eq!(
            m.press_at(
                1200.0,
                PointerButton::Left,
                Some(7),
                Some([10.0, 10.0, 20.0, 20.0])
            ),
            Some(PointerEvent::DoubleClick)
        );
        // `cache.LastClicked = null` (`:243`) — the pair is consumed.
        assert_eq!(m.left.last_clicked, None);
        // The release inside the pressed element's rect is still a click and
        // restores `LastClicked` (`:253`).
        assert_eq!(
            m.release_at(1250.0, PointerButton::Left, glam::Vec2::new(20.0, 20.0), Some(7)),
            Some(PointerEvent::Click)
        );
        assert_eq!(m.left.last_clicked, Some(7));
        assert_eq!(m.left.last_down, None);
    }

    /// The paired-`Down` flag is a per-`PointerCache` field, so a Right press
    /// clears only the Right pairing and a Left double-press pairing survives.
    /// The C# keeps the two `InputPointerCache` instances independent
    /// (`UserInterface.cs:53-91`).
    #[test]
    fn w5_a_right_press_keeps_the_left_double_press_pairing() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Left, 1000.0, 7);
        assert_eq!(
            m.press(1200.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::DoubleClick)
        );
        assert!(m.last_press_also_down());
        // A Right press on its own cache must not clear the Left pairing.
        assert_eq!(
            m.press(1230.0, PointerButton::Right, Some(4)),
            Some(PointerEvent::Down)
        );
        assert!(m.last_press_also_down(), "the Left pairing survives");
        // A state change still clears both caches' flags.
        m.reset_on_state_change([false, false]);
        assert!(!m.last_press_also_down());
    }

    /// A Right double press raises the paired `Down` on its own cache: C#'s
    /// `RightMouse` has the same `MouseDownEvent` + `DoubleClickEvent` pair as
    /// `LeftMouse` (`UserInterface.cs:53-91`, `:239-243`). The flag is per
    /// button, so the parameterized accessor reads the Right cache and the
    /// left convenience wrapper stays untouched.
    #[test]
    fn w5_a_right_double_press_reports_its_own_also_down_flag() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Right, 1000.0, 4);
        assert!(!m.last_press_also_down_for(PointerButton::Right));
        assert_eq!(
            m.press(1200.0, PointerButton::Right, Some(4)),
            Some(PointerEvent::DoubleClick)
        );
        assert!(m.last_press_also_down_for(PointerButton::Right));
        assert!(!m.last_press_also_down_for(PointerButton::Left));
        assert!(
            !m.last_press_also_down(),
            "the left convenience wrapper reads only the Left cache"
        );
        // The flag survives the release (read by the release handler) and is
        // cleared by a state change (`Clear()`).
        assert_eq!(
            m.release(1250.0, PointerButton::Right, Some(4)),
            Some(PointerEvent::Click)
        );
        assert!(m.last_press_also_down_for(PointerButton::Right));
        m.reset_on_state_change([false, false]);
        assert!(!m.last_press_also_down_for(PointerButton::Right));
    }

    /// C# `HandleClick` gates the press arm on `isDown && !cache.WasDown`
    /// (`UserInterface.cs:236`) and writes `cache.WasDown = isDown` at `:258`.
    /// A repeated press while the cache is already down is not an edge: it
    /// fires nothing, leaves `LastTimeDown`/`LastDown` alone and keeps
    /// `WasDown` true.
    #[test]
    fn w5_a_press_while_already_down_is_not_an_edge() {
        let mut m = PointerState::default();
        assert_eq!(
            m.press(1000.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        assert_eq!(
            m.press(1100.0, PointerButton::Left, Some(7)),
            None,
            "the button is still down (`WasDown == true`)"
        );
        assert_eq!(
            m.press(1300.0, PointerButton::Left, Some(7)),
            None,
            "no Down/DoubleClick repeats while held"
        );
        assert!(!m.last_press_also_down());
        // The release edge is still the one armed at t=1000: Click, and
        // `LastTimeDown` stayed 1000 (400 ms before the next press, `< 500.0`).
        assert_eq!(
            m.release(1350.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Click)
        );
        assert_eq!(
            m.press(1400.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::DoubleClick)
        );
    }

    /// C# fires `ClickEvent` and then the unconditional `MouseUpEvent` on the
    /// same release (`UserInterface.cs:252-255`). The single-event port reports
    /// `Click` and pairs the `Up` through `last_release_also_up`; a release
    /// outside `lastDown` raises only `MouseUpEvent` (`Up`, flag false).
    #[test]
    fn w5_a_click_release_also_reports_the_up_event() {
        let mut m = PointerState::default();
        assert!(!m.last_release_also_up(PointerButton::Left));
        assert_eq!(
            m.press(1000.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down)
        );
        assert_eq!(
            m.release(1050.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Click)
        );
        assert!(m.last_release_also_up(PointerButton::Left));
        // Per-cache: the Right button saw no release.
        assert!(!m.last_release_also_up(PointerButton::Right));

        // The rect-based release path sets the same flag.
        m.press_at(
            2000.0,
            PointerButton::Left,
            Some(7),
            Some([10.0, 10.0, 20.0, 20.0]),
        );
        assert_eq!(
            m.release_at(
                2050.0,
                PointerButton::Left,
                glam::Vec2::new(20.0, 20.0),
                Some(9),
            ),
            Some(PointerEvent::Click)
        );
        assert!(m.last_release_also_up(PointerButton::Left));

        // Outside the pressed rect: `ContainsPoint` false (`:250`) → the bare
        // `MouseUpEvent` (`:255`), so no paired Up beyond the returned `Up`.
        m.press_at(
            3000.0,
            PointerButton::Left,
            Some(7),
            Some([10.0, 10.0, 20.0, 20.0]),
        );
        assert_eq!(
            m.release_at(
                3050.0,
                PointerButton::Left,
                glam::Vec2::new(30.0, 20.0),
                Some(7),
            ),
            Some(PointerEvent::Up)
        );
        assert!(!m.last_release_also_up(PointerButton::Left));

        // The Right cache keeps its own paired-Up flag.
        assert_eq!(
            m.press(4000.0, PointerButton::Right, Some(4)),
            Some(PointerEvent::Down)
        );
        assert_eq!(
            m.release(4050.0, PointerButton::Right, Some(4)),
            Some(PointerEvent::Click)
        );
        assert!(m.last_release_also_up(PointerButton::Right));
        assert!(!m.last_release_also_up(PointerButton::Left));
    }

    /// A09-0049 — `UserInterface.HandleClick` (`UserInterface.cs:247-258`) runs
    /// with `isDown = false` while unfocused (`PlayerInput.cs:1412-1416`): a
    /// latched `LastDown` inside its rect fires `Click` (+ paired `Up`,
    /// `LastClicked = LastDown`), outside fires `Up`; either way `LastDown =
    /// null` and `WasDown = false`, so the next press is a fresh edge.
    #[test]
    fn a09_0049_release_on_focus_loss_mirrors_the_release_arm() {
        let rect = [10.0f32, 10.0, 20.0, 20.0];
        let mut m = PointerState::default();
        assert_eq!(
            m.press_at(1000.0, PointerButton::Left, Some(7), Some(rect)),
            Some(PointerEvent::Down)
        );
        // Cursor still inside (frozen `MousePosition`): Click + paired Up.
        assert_eq!(
            m.release_on_focus_loss(glam::Vec2::new(15.0, 15.0), Some(7), Some(rect)),
            Some(PointerEvent::Click)
        );
        assert_eq!(m.last_clicked(PointerButton::Left), Some(7));
        assert_eq!(m.last_down(PointerButton::Left), None);
        assert!(m.last_release_also_up(PointerButton::Left));
        assert!(!m.mouse_captured(), "WasDown re-synced to false (`:258`)");
        // The next press is a fresh edge, not a held no-op. `LastClicked = 7`
        // and `LastTimeDown = 1000` survived the release, so push it past the
        // 500 ms double-click window to get a plain `Down` (inside the window
        // C# `UserInterface.cs:240-243` would fire `DoubleClick`).
        assert_eq!(
            m.press_at(1600.0, PointerButton::Left, Some(7), Some(rect)),
            Some(PointerEvent::Down)
        );
        // Cursor outside the pressed rect: bare Up, no LastClicked update.
        assert_eq!(
            m.release_on_focus_loss(glam::Vec2::new(15.0, 15.0), Some(7), Some([0.0, 0.0, 5.0, 5.0])),
            Some(PointerEvent::Up)
        );
        assert_eq!(m.last_clicked(PointerButton::Left), Some(7));
        assert_eq!(m.last_down(PointerButton::Left), None);
        assert!(!m.last_release_also_up(PointerButton::Left));
        // Idle caches: nothing fires.
        assert_eq!(
            m.release_on_focus_loss(glam::Vec2::new(0.0, 0.0), None, None),
            None
        );
    }

    /// A08-0156 — `UserInterface.cs:240` compares against the non-wrapping
    /// `GameTime.TotalGameTime`; the port's `anim_time` wraps at 3600 s
    /// (`app/frame.rs:379`). A press after a backward clock step on the same
    /// element must be a plain `Down`, never a negative-delta `DoubleClick`.
    #[test]
    fn a08_0156_backward_clock_step_is_not_a_double_click() {
        let mut m = PointerState::default();
        click(&mut m, PointerButton::Left, 3_599_900.0, 7);
        assert_eq!(
            m.press(100.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Down),
            "3600 s wrap: now - last_time_down is negative, not < 500 ms"
        );
        // The normal forward window still double-clicks after the wrap.
        assert_eq!(
            m.release(150.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::Click)
        );
        assert_eq!(
            m.press(400.0, PointerButton::Left, Some(7)),
            Some(PointerEvent::DoubleClick)
        );
    }
}
