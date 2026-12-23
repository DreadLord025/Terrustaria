//! The search-bar element — W4-d83 (research/18b row 49): `UISearchBar`
//! (`GameContent/UI/Elements/UISearchBar.cs:11-202`). The crafting filter's
//! immediate draw (`crafting.rs`, the `UIWrappedSearchBar` variant, row 63)
//! pre-dates this port; here is the base bar's *state machine*: the
//! placeholder/contents swap, the display-trim loop, the input-taking latch.
//! The inner `UITextBox` (row 54) and the IME/`Main.GetInputText` plumbing
//! stay the caller's seams.

use std::cell::Cell;

/// `Utils.TrimUserString` (`Utils.cs:3002-3013`): truncate to `length`
/// **UTF-16 code units** (C# `string.Length`), backing off one unit when the
/// cut would leave a dangling high surrogate (`:3008-3011`). Shared by the
/// search bars and `UITextBox.SetText` (`UITextBox.cs:44-49`).
pub fn trim_user_string(s: &str, length: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() <= length {
        return s.to_string(); // `:3004-3007`
    }
    let mut length = length;
    // `char.IsHighSurrogate(s[length - 1])` — 0xD800..=0xDBFF.
    if length > 0 && (0xD800..=0xDBFF).contains(&units[length - 1]) {
        length -= 1; // `:3010`
    }
    String::from_utf16_lossy(&units[..length]) // `:3012` Substring
}

/// `Utils.TrimLastCharacter` (`Utils.cs:3015-3018`):
/// `TrimUserString(s, s.Length - 1)` in UTF-16 units — an emoji costs two.
/// Deliberate guard deviation: C# computes `TrimUserString("", -1)` and
/// `Substring(0, -1)` throws `ArgumentOutOfRangeException`; every vanilla
/// caller guards non-empty (`UITextBox.cs:58`, `UISearchBar.cs:103`), so the
/// port saturates to `""` instead of panicking (the test pins that guard, not
/// C# parity).
pub fn trim_last_character(s: &str) -> String {
    let len = s.encode_utf16().count();
    trim_user_string(s, len.saturating_sub(1))
}

/// `UISearchBar` (`UISearchBar.cs:11-202`), research/18b row 49 (W4-d83).
/// The port keeps `actualContents`, the display text the inner `UITextBox`
/// shows (placeholder when empty), the 50-char cap and the input latch.
/// `actualContents` starts `null` (`:17`) and the wrapper ctor's
/// `SetContents(null, forced: true)` (`UIWrappedSearchBar.cs:86`) leaves it
/// `null`; the port keeps `actual_contents` as `""` and tracks the C# null
/// state in `contents_unset`, so the comparison `:69` still treats the first
/// unforced `SetContents("", false)` as a change (`null != ""`) and fires
/// `OnContentsChanged`.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchBar {
    /// `actualContents` (`:17`) — the raw query, `""` when showing the
    /// placeholder (C#'s `null` is normalised to `""`, see the struct doc).
    pub actual_contents: String,
    /// True while C#'s `actualContents` is `null`: the ctor state (`:17`,
    /// `UIWrappedSearchBar.cs:86`) and after `SetContents(null)` (the
    /// wrapper's cancel/right-click, `UIWrappedSearchBar.cs:158`/`:233`).
    /// `null == contents` is false for any non-null `contents`, so the first
    /// unforced write (even `""`) enters the `:69` branch.
    pub contents_unset: bool,
    /// The inner box's `Text` — the placeholder or the (trimmed) contents.
    pub display_text: String,
    /// `_textScale` (`:19`, ctor `:51`).
    pub text_scale: f32,
    /// `_maxInputLength` (`:21`) — the ctor sets 50 (`:63`).
    pub max_input_length: usize,
    /// `IsWritingText` (`:25`); `ShowInputTicker` mirrors it (`:172`).
    pub is_writing_text: bool,
    /// `UITextBox._frameCount` (`UITextBox.cs:13,99-100`) — per instance, 0
    /// for each new bar (like the fresh `UITextBox` in `UISearchBar`), advanced
    /// only while `ShowInputTicker` (`is_writing_text`) is on; the caret
    /// draws at `% 40 <= 20`.
    pub caret_frames: Cell<u32>,
    /// The ctor's empty-content label (`_textToShowWhenEmpty`, `:13`).
    pub empty_text: String,
    /// `_text.TextColor` (`:74`, `:79`) — assigned once per `SetContents`
    /// branch from the pre-trim input (Gray for empty, White otherwise);
    /// `TrimDisplayIfOverElementDimensions` (`:91-114`) never changes it.
    pub text_color: [u8; 4],
}

impl SearchBar {
    /// The state after the wrapper ctor: the base ctor (`:48-65`) builds the
    /// inner box with empty text (`new UITextBox("", scale)` at `:52`, cap 50
    /// at `:63`, ticker off at `:61`) and does NOT show the placeholder —
    /// that happens when `UIWrappedSearchBar.cs:86` calls
    /// `SetContents(null, forced: true)`, whose empty branch (`:72-75`) sets
    /// `_text.TextColor = Color.Gray` and calls `_text.SetText(_textToShowWhenEmpty.Value, ...)`.
    /// `UITextBox.SetText` trims to the 50-unit cap (`UITextBox.cs:44-49`),
    /// so this constructor folds that forced empty `SetContents` in: the
    /// placeholder is shown in Gray from the start.
    pub fn new(empty_text: &str, scale: f32) -> Self {
        let max_input_length = 50;
        Self {
            actual_contents: String::new(),
            contents_unset: true, // `:17` — C# `actualContents` starts null
            // `UISearchBar.cs:75` (inside `SetContents`):
            // `_text.SetText(_textToShowWhenEmpty.Value, _textScale, large: false)`
            // → `UITextBox.SetText` overrides and does
            // `Utils.TrimUserString(text ?? "", _maxLength)` first
            // (`UITextBox.cs:44-47`).
            display_text: trim_user_string(empty_text, max_input_length),
            text_scale: scale,
            max_input_length,
            is_writing_text: false,
            caret_frames: Cell::new(0), // `:13` — per-UITextBox `_frameCount`
            empty_text: empty_text.to_string(),
            text_color: [128, 128, 128, 255], // `:74` Color.Gray
        }
    }

    /// `UITextBox.DrawSelf` (`UITextBox.cs:99-100`): `_frameCount++` then
    /// `_frameCount %= 40`, run each draw while `ShowInputTicker` is on
    /// (`UISearchBar.cs:172` mirrors `IsWritingText` into it). Returns the new
    /// wrapped frame count.
    pub fn advance_caret_frame(&self) -> u32 {
        let f = (self.caret_frames.get() + 1) % 40;
        self.caret_frames.set(f);
        f
    }

    /// `HasContents` (`:23`): `!string.IsNullOrWhiteSpace(actualContents)`.
    pub fn has_contents(&self) -> bool {
        !self.actual_contents.trim().is_empty()
    }

    /// The inner box's `TextColor` (`:74`, `:79`) — stored state assigned in
    /// [`Self::set_contents`] from the pre-trim branch (Gray while the
    /// placeholder shows, White otherwise), not re-derived from the trimmed
    /// `actual_contents` (`TrimDisplayIfOverElementDimensions` never touches
    /// it).
    pub fn text_color(&self) -> [u8; 4] {
        self.text_color
    }

    /// `SetContents` (`:67-89`): a same-string write without `forced` is a
    /// no-op (returns `false`, no `OnContentsChanged`); otherwise the
    /// contents swap, an empty string shows the placeholder in Gray, a
    /// non-empty one goes through the box's max-length trim and reads back
    /// (`:81` `actualContents = _text.Text`). Both `_text.SetText` calls go
    /// through `UITextBox.SetText`'s `TrimUserString(..., _maxLength)`
    /// (`UITextBox.cs:44-49`), so the placeholder is capped too (`:75`).
    /// Returns `true` when the change event fires. This is only the `:67-82`
    /// half of the body: the `:83` `TrimDisplayIfOverElementDimensions(0)`
    /// needs the caller's measurement, so [`Self::set_contents_trimmed`] is the
    /// one-call port for callers that can measure at set time; the live
    /// bestiary input path in `app/mod.rs` routes through
    /// [`WrappedSearchBar::set_contents_trimmed`] with the box geometry and
    /// the text measure. The C# null comparison (`actualContents == null` vs
    /// non-null `contents`) is `!self.contents_unset` (see [`Self::contents_unset`]).
    pub fn set_contents(&mut self, contents: &str, forced: bool) -> bool {
        if !self.contents_unset && self.actual_contents == contents && !forced {
            return false; // `:69` — C# `null == contents` is false while unset
        }
        self.contents_unset = false;
        self.actual_contents = contents.to_string();
        if self.actual_contents.is_empty() {
            // `:74-75`: `_text.TextColor = Color.Gray;` then
            // `_text.SetText(_textToShowWhenEmpty.Value, ...)` —
            // `UITextBox.SetText` trims to the 50-unit cap (`UITextBox.cs:44-47`).
            self.text_color = [128, 128, 128, 255]; // `:74` `Color.Gray`
            self.display_text = trim_user_string(&self.empty_text, self.max_input_length);
        } else {
            // `:79-81`: `_text.TextColor = Color.White;` then
            // `SetText` → `Utils.TrimUserString(text, _maxLength)`
            // (`UITextBox.cs:44-49`), then the read-back (`:81`).
            self.text_color = [255, 255, 255, 255]; // `:79` `Color.White`
            self.display_text = trim_user_string(&self.actual_contents, self.max_input_length);
            self.actual_contents = self.display_text.clone();
        }
        true // `:84-87` OnContentsChanged
    }

    /// `SetContents(null, forced)` (`UISearchBar.cs:67-89`) — the wrapper's
    /// `searchCancelButton_OnClick` (`UIWrappedSearchBar.cs:158`) and
    /// `SearchBox_OnRightClick` (`:233`) clear through C# `null`, leaving
    /// `actualContents == null` (unlike `SetContents("")` which leaves `""`).
    /// The port keeps `actual_contents` as `""` and marks
    /// [`Self::contents_unset`]; the empty branch is identical (`null` is
    /// IsNullOrEmpty), so the placeholder shows in Gray.
    pub fn set_contents_null(&mut self, forced: bool) -> bool {
        if self.contents_unset && !forced {
            return false; // `:69` — null == null
        }
        self.contents_unset = true;
        self.actual_contents = String::new();
        self.text_color = [128, 128, 128, 255]; // `:74` `Color.Gray`
        self.display_text = trim_user_string(&self.empty_text, self.max_input_length);
        true // `:84-87` OnContentsChanged(null)
    }

    /// [`Self::set_contents_null`] plus the `:83`
    /// `TrimDisplayIfOverElementDimensions(0)`, mirroring
    /// [`Self::set_contents_trimmed`].
    pub fn set_contents_null_trimmed(
        &mut self,
        forced: bool,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) -> bool {
        if !self.set_contents_null(forced) {
            return false; // `:69` — no content change, no trim
        }
        self.trim_display_if_over_dimensions(elem_rect, text_x, padding, measure);
        true
    }

    /// `SetContents` (`:67-89`) **as a whole**: the contents swap and then
    /// the `:83` `TrimDisplayIfOverElementDimensions(0)`, in the C# order —
    /// the trim runs inside the `if` (no trim on the `:69` same-string
    /// no-op) and before the caller dispatches `OnContentsChanged`
    /// (`:84-87`), so the event's payload is still the raw `contents`
    /// (`:86`). Returns `true` when the change event fires.
    /// [`Self::set_contents`] stays available for callers that can only
    /// measure at draw time.
    pub fn set_contents_trimmed(
        &mut self,
        contents: &str,
        forced: bool,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) -> bool {
        if !self.set_contents(contents, forced) {
            return false; // `:69` — no content change, no trim
        }
        self.trim_display_if_over_dimensions(elem_rect, text_x, padding, measure);
        true // `:84-87` OnContentsChanged
    }

    /// `TrimDisplayIfOverElementDimensions` (`:91-114`): while the text
    /// box's right edge (`text_x + measured MinWidth`) passes the element's
    /// right edge minus `padding`, drop the last character and re-measure;
    /// every trim writes back to `actualContents` (`:111`). Both rects are
    /// built from **int-truncated** positions/sizes (`:96-102`), so the
    /// comparison is `text_x + min_w > elem_x + elem_w - padding` in ints.
    /// `measure` returns the box's `MinWidth.Pixels` for a display text
    /// (the `SetText` minimum, `UITextPanel.cs:133`); a zero-sized element
    /// skips the loop (`:94`).
    pub fn trim_display_if_over_dimensions(
        &mut self,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        mut measure: impl FnMut(&str) -> f32,
    ) {
        if elem_rect[2] == 0.0 && elem_rect[3] == 0.0 {
            return; // `:94` — the || keeps any non-zero dimension alive
        }
        let elem_right = elem_rect[0] as i32 + elem_rect[2] as i32; // `:96-98`
        let text_x = text_x as i32; // `:100`
        while !self.display_text.is_empty() {
            let min_w = measure(&self.display_text) as i32; // `:101` cast
            if text_x + min_w <= elem_right - padding {
                break; // `:103` the while's negation
            }
            self.display_text = trim_last_character(&self.display_text); // `:105`
            self.actual_contents = self.display_text.clone(); // `:111`
            self.contents_unset = false; // `actualContents = _text.Text` (non-null)
        }
    }

    /// `ToggleTakingText` (`:169-188`): flip the latch, mirror the ticker,
    /// `Main.clrInput()` (the caller's), then fire exactly one of the
    /// start/end events — the end arm also drops `PlayerInput.WritingText`.
    /// Returns the new latch value.
    pub fn toggle_taking_text(&mut self) -> bool {
        self.is_writing_text = !self.is_writing_text;
        self.is_writing_text
    }

    /// `OnDeactivate` (`:190-196`): leaving the screen while writing toggles
    /// the input off; returns `true` when it fired.
    pub fn on_deactivate(&mut self) -> bool {
        if self.is_writing_text {
            self.toggle_taking_text();
            true
        } else {
            false
        }
    }

    /// `OnActivate` (`:198-201`): `SetContents(actualContents, forced: true)`
    /// — the same-string forced pass fires `OnContentsChanged`. This is the
    /// unmeasured state swap; callers that can measure use
    /// [`Self::on_activate_trimmed`] (C# `SetContents` runs the `:83` trim).
    pub fn on_activate(&mut self) -> bool {
        self.on_activate_trimmed([0.0; 4], 0.0, 0, |_| 0.0)
    }

    /// [`Self::on_activate`] with the `:83`
    /// `TrimDisplayIfOverElementDimensions(0)` that the forced `SetContents`
    /// always runs before `OnContentsChanged` (`:83-87`). Returns `true`
    /// (the change event fires).
    pub fn on_activate_trimmed(
        &mut self,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) -> bool {
        if self.contents_unset {
            self.set_contents_null(true); // `SetContents(null, forced)`
        } else {
            let contents = self.actual_contents.clone();
            self.set_contents(&contents, true);
        }
        self.trim_display_if_over_dimensions(elem_rect, text_x, padding, measure);
        true // `:84-87`
    }
}

/// `UIWrappedSearchBar.ColorTheme` (`UIWrappedSearchBar.cs:14-18`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchTheme {
    #[default]
    Blue,
    Red,
}

/// The box panel's base colour (`UIWrappedSearchBar.cs:117-118`):
/// `(35, 40, 83)` for both bg and border; the Red theme shifts it through
/// `Utils.ShiftBlueToCyanTheme` (`:119-123`, `color::shift_blue_to_cyan`).
pub fn search_box_color(theme: SearchTheme) -> [u8; 4] {
    let base = [35, 40, 83, 255];
    match theme {
        SearchTheme::Blue => base,
        SearchTheme::Red => super::color::shift_blue_to_cyan(base),
    }
}

/// `UIWrappedSearchBar` (`UIWrappedSearchBar.cs:12-247`), research/18b
/// row 63 (W4-d83): the magnifier-button + box-panel + cancel-button
/// wrapper around a [`SearchBar`]. The crafting filter's immediate draw is
/// landed (`crafting.rs:756-838`, the Red theme + geometry); this carries
/// the wrapper's state machine: the input-focus border swap, the cancel /
/// right-click / outside-click arms and the virtual-keyboard submit trim.
#[derive(Clone, Debug, PartialEq)]
pub struct WrappedSearchBar {
    /// The inner `_searchBar` (`:24`) — scale 0.8 (`:126`), the ctor's
    /// `SetContents(null, forced: true)` shows the placeholder (`:85`).
    pub bar: SearchBar,
    /// `_theme` (`:36`).
    pub theme: SearchTheme,
    /// `_searchString` (`:32`) — the last `OnContentsChanged` payload
    /// (`:213-220`), the virtual keyboard's seed text (`:173`).
    pub search_string: String,
    /// The box panel's live `BorderColor` — the theme colour at rest,
    /// `Main.OurFavoriteColor` while taking input (`:199-211`).
    pub border_color: [u8; 4],
    /// `HideSearchButton` (`:88-93`): the magnifier removed, the box grows
    /// to `Width (-3, 1)` instead of `(-buttonW-3, 1)` (`:112`).
    pub search_button_hidden: bool,
}

impl WrappedSearchBar {
    /// The ctor (`:76-86`): 24 px tall, full width, padding 0; the empty
    /// text defaults to `UI.PlayerNameSlot` (`:80`) — the caller passes the
    /// resolved string. The inner bar's cap stays 50.
    pub fn new(empty_text: &str, theme: SearchTheme) -> Self {
        Self {
            bar: SearchBar::new(empty_text, 0.8),
            theme,
            search_string: String::new(),
            border_color: search_box_color(theme),
            search_button_hidden: false,
        }
    }

    /// The box panel's width style (`:112`, `:91`): `(0 - buttonW - 3, 1)`
    /// normally, `(-3, 1)` after `HideSearchButton`. Returns the pixel part
    /// (the percent is 1 either way); `button_w` is the magnifier's
    /// `Width.Pixels` (22, `UIImageButton.cs:31-32`).
    pub fn box_width_pixels(&self, button_w: f32) -> f32 {
        if self.search_button_hidden {
            -3.0 // `:91`
        } else {
            -button_w - 3.0 // `:112`
        }
    }

    /// `SetContents` (`:56-59`) + `UpdateSearchContents` (`:213-220`): the
    /// inner swap, then `_searchString` takes the **raw** payload (before
    /// the inner trim). Returns the inner's change-event flag. This is the
    /// unmeasured `:67-82` half only; callers with element geometry use
    /// [`Self::set_contents_trimmed`], which adds the `:83` trim.
    pub fn set_contents(&mut self, contents: &str, forced: bool) -> bool {
        let changed = self.bar.set_contents(contents, forced);
        if changed {
            self.search_string = contents.to_string(); // `:215`
        }
        changed
    }

    /// `WrappedSearchBar.SetContents(null, forced)` through the inner
    /// `UISearchBar.SetContents(null, forced)` (`UISearchBar.cs:67-89`):
    /// `UpdateSearchContents(null)` (`:214-221`) stores C#'s null `_searchString`
    /// (normalised to `""` here). Returns the inner's change-event flag.
    pub fn set_contents_null(&mut self, forced: bool) -> bool {
        let changed = self.bar.set_contents_null(forced);
        if changed {
            self.search_string.clear(); // `:215` — `_searchString = null`
        }
        changed
    }

    /// [`Self::set_contents_null`] with the inner `:83`
    /// `TrimDisplayIfOverElementDimensions(0)` before `UpdateSearchContents`.
    pub fn set_contents_null_trimmed(
        &mut self,
        forced: bool,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) -> bool {
        let changed = self.set_contents_null(forced);
        if changed {
            self.bar
                .trim_display_if_over_dimensions(elem_rect, text_x, padding, measure);
        }
        changed
    }

    /// `UIWrappedSearchBar.SetContents` (`:56-59`) with the inner
    /// `UISearchBar.SetContents` trim (`UISearchBar.cs:83`) — the trim runs
    /// before `UpdateSearchContents` (`:213-220`), so `search_string` keeps
    /// the **raw** payload while the inner box's display/contents carry the
    /// trimmed text (exactly as C# splits `_searchString` from `_text.Text`).
    pub fn set_contents_trimmed(
        &mut self,
        contents: &str,
        forced: bool,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) -> bool {
        let changed = self.set_contents(contents, forced);
        if changed {
            self.bar
                .trim_display_if_over_dimensions(elem_rect, text_x, padding, measure);
        }
        changed
    }

    /// `OnStartTakingInput`/`OnEndTakingInput` (`:199-211`): the border
    /// swaps to `Main.OurFavoriteColor` (255, 231, 69) while writing, back
    /// to the theme colour after. Call after the inner bar's toggle.
    pub fn sync_focus_border(&mut self) {
        self.border_color = if self.bar.is_writing_text {
            [255, 231, 69, 255] // `:201`
        } else {
            search_box_color(self.theme) // `:206-210`
        };
    }

    /// `UISearchBar.OnDeactivate` (`UISearchBar.cs:190-196`) through the
    /// wrapper: a writing latch toggles off and `OnEndTakingInput`
    /// (`UIWrappedSearchBar.cs:205-212`) restores the theme border.
    pub fn on_deactivate(&mut self) -> bool {
        let fired = self.bar.on_deactivate();
        if fired {
            self.sync_focus_border();
        }
        fired
    }

    /// `UISearchBar.OnActivate` (`UISearchBar.cs:198-201`) through the
    /// wrapper: `SetContents(actualContents, forced: true)` fires
    /// `UpdateSearchContents` (`UIWrappedSearchBar.cs:214-221`) so
    /// `search_string` re-takes the contents, and the border re-syncs. This
    /// is the unmeasured state swap; callers with geometry use
    /// [`Self::on_activate_trimmed`].
    pub fn on_activate(&mut self) -> bool {
        self.on_activate_trimmed([0.0; 4], 0.0, 0, |_| 0.0)
    }

    /// [`Self::on_activate`] with the `:83` `TrimDisplayIfOverElementDimensions`
    /// that C# `OnActivate` -> forced `SetContents` runs before the change
    /// event (padding 0). When C# `actualContents` is still null it passes
    /// null to `SetContents`, keeping the null state.
    pub fn on_activate_trimmed(
        &mut self,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) -> bool {
        let changed = if self.bar.contents_unset {
            self.set_contents_null_trimmed(true, elem_rect, text_x, padding, measure)
        } else {
            let contents = self.bar.actual_contents.clone();
            self.set_contents_trimmed(&contents, true, elem_rect, text_x, padding, measure)
        };
        self.sync_focus_border();
        changed
    }

    /// `searchCancelButton_OnClick` (`:153-164`): with contents, clear and
    /// play sound **11**; without, just sound **12**. Returns the sound id.
    /// Unmeasured convenience; callers with geometry use
    /// [`Self::cancel_click_trimmed`].
    pub fn cancel_click(&mut self) -> i32 {
        self.cancel_click_trimmed([0.0; 4], 0.0, 0, |_| 0.0)
    }

    /// [`Self::cancel_click`] with the `:83` display trim. C# clears via
    /// `SetContents(null, forced: true)` (`UIWrappedSearchBar.cs:158`), so
    /// the inner `actualContents` returns to C#'s null state (`c23124`).
    pub fn cancel_click_trimmed(
        &mut self,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) -> i32 {
        if self.bar.has_contents() {
            self.set_contents_null_trimmed(true, elem_rect, text_x, padding, measure); // `:157-158`
            11
        } else {
            12
        }
    }

    /// `SearchBox_OnRightClick` (`:230-237`): clear (forced), then start
    /// taking input if not already. Returns `true` when the toggle fired.
    /// Unmeasured convenience; callers with geometry use
    /// [`Self::right_click_trimmed`].
    pub fn right_click(&mut self) -> bool {
        self.right_click_trimmed([0.0; 4], 0.0, 0, |_| 0.0)
    }

    /// [`Self::right_click`] with the `:83` display trim on the forced
    /// `SetContents(null)` (`UIWrappedSearchBar.cs:233`).
    pub fn right_click_trimmed(
        &mut self,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) -> bool {
        self.set_contents_null_trimmed(true, elem_rect, text_x, padding, measure); // `:233`
        if !self.bar.is_writing_text {
            self.bar.toggle_taking_text();
            self.sync_focus_border();
            true
        } else {
            false
        }
    }

    /// `Click_SearchArea` (`:222-228`): the magnifier/panel click toggles
    /// input **unless** the event target's parent is the box panel (a
    /// click on the cancel button or the inner bar — those don't toggle).
    /// Returns `true` when the toggle fired.
    pub fn search_area_click(&mut self, target_parent_is_box: bool) -> bool {
        if !target_parent_is_box {
            self.bar.toggle_taking_text();
            self.sync_focus_border();
            true
        } else {
            false
        }
    }

    /// `Update`'s outside-click close (`:239-246`): while writing, a left
    /// or right press with **no** child hovered toggles the input off.
    /// Returns `true` when the toggle fired.
    pub fn update_outside_click(
        &mut self,
        mouse_left: bool,
        mouse_right: bool,
        any_child_hovering: bool,
    ) -> bool {
        if self.bar.is_writing_text && (mouse_left || mouse_right) && !any_child_hovering {
            self.bar.toggle_taking_text();
            self.sync_focus_border();
            true
        } else {
            false
        }
    }

    /// `SubmitVirtualText` (`:184-188`): the keyboard's text is trimmed
    /// before the contents swap; `GoBackFromVirtualKeyboard` (`:190-197`)
    /// then closes the input latch if still open. Unmeasured; callers with
    /// geometry use [`Self::submit_virtual_text_trimmed`].
    pub fn submit_virtual_text(&mut self, text: &str) {
        self.submit_virtual_text_trimmed(text, [0.0; 4], 0.0, 0, |_| 0.0);
    }

    /// [`Self::submit_virtual_text`] with the `:83` display trim on
    /// `SetContents(text.Trim())` (`UIWrappedSearchBar.cs:186-187`).
    pub fn submit_virtual_text_trimmed(
        &mut self,
        text: &str,
        elem_rect: [f32; 4],
        text_x: f32,
        padding: i32,
        measure: impl FnMut(&str) -> f32,
    ) {
        self.set_contents_trimmed(text.trim(), false, elem_rect, text_x, padding, measure); // `:186`
        if self.bar.is_writing_text {
            self.bar.toggle_taking_text(); // `:192-195`
            self.sync_focus_border();
        }
    }
}

#[cfg(test)]
mod wrapped_tests {
    use super::*;

    /// The theme colours + focus border (`UIWrappedSearchBar.cs:117-123`,
    /// `:199-211`): Blue keeps (35,40,83), Red shifts through the cyan
    /// helper; writing swaps the border to OurFavoriteColor and back.
    #[test]
    fn the_wrapped_bar_swaps_the_focus_border_per_theme() {
        let mut w = WrappedSearchBar::new("Name:", SearchTheme::Blue);
        assert_eq!(w.border_color, [35, 40, 83, 255]);
        assert_eq!(w.bar.text_scale, 0.8);
        assert_eq!(w.box_width_pixels(22.0), -25.0);
        w.search_button_hidden = true;
        assert_eq!(w.box_width_pixels(22.0), -3.0);
        w.search_area_click(false);
        assert!(w.bar.is_writing_text);
        assert_eq!(w.border_color, [255, 231, 69, 255]);
        assert!(!w.search_area_click(true), "a box-child click never toggles");
        w.update_outside_click(true, false, false);
        assert!(!w.bar.is_writing_text);
        assert_eq!(w.border_color, [35, 40, 83, 255]);
        let red = WrappedSearchBar::new("", SearchTheme::Red);
        assert_eq!(
            red.border_color,
            super::super::color::shift_blue_to_cyan([35, 40, 83, 255])
        );
    }

    /// The cancel/right-click/submit arms (`:153-164`, `:230-237`,
    /// `:184-197`): cancel sounds 11 with contents / 12 without, the
    /// right-click clears + opens, the virtual submit trims and closes.
    #[test]
    fn the_cancel_and_submit_arms_match_the_sounds_and_trims() {
        let mut w = WrappedSearchBar::new("Name:", SearchTheme::Blue);
        assert_eq!(w.cancel_click(), 12, "empty: just the tick");
        w.set_contents("sword", false);
        assert_eq!(w.search_string, "sword");
        assert_eq!(w.cancel_click(), 11);
        assert!(!w.bar.has_contents());
        assert_eq!(w.bar.display_text, "Name:");
        assert!(w.right_click(), "the right-click opens the input");
        assert!(w.bar.is_writing_text);
        assert!(!w.right_click(), "already writing: no second toggle");
        w.submit_virtual_text("  axe  ");
        assert_eq!(w.bar.actual_contents, "axe", "the trim (`:186`)");
        assert!(!w.bar.is_writing_text, "the go-back closes the latch");
        assert_eq!(w.border_color, [35, 40, 83, 255]);
    }

    /// `UISearchBar.OnActivate`/`OnDeactivate` (`UISearchBar.cs:190-201`):
    /// deactivate closes the writing latch and restores the theme border
    /// (`OnEndTakingInput`, `UIWrappedSearchBar.cs:205-212`); activate
    /// re-sets the contents with `forced: true`, refreshing `search_string`
    /// through `UpdateSearchContents` (`:214-221`).
    #[test]
    fn the_activate_and_deactivate_hooks_sync_the_latch_and_border() {
        let mut w = WrappedSearchBar::new("Name:", SearchTheme::Blue);
        w.set_contents("sword", false);
        w.search_area_click(false);
        assert!(w.bar.is_writing_text);
        assert_eq!(w.border_color, [255, 231, 69, 255]);
        assert!(w.on_deactivate(), "leaving while writing toggles it off");
        assert!(!w.bar.is_writing_text);
        assert_eq!(w.border_color, [35, 40, 83, 255]);
        assert!(!w.on_deactivate(), "idle deactivate does nothing");
        // `OnActivate`: `SetContents(actualContents, forced: true)`.
        w.search_string.clear();
        assert!(w.on_activate());
        assert_eq!(w.bar.actual_contents, "sword");
        assert_eq!(w.bar.display_text, "sword");
        assert_eq!(w.search_string, "sword");
        assert_eq!(w.border_color, [35, 40, 83, 255]);
    }

    /// `UIWrappedSearchBar.SetContents` (`:56-59`) delegates to the inner
    /// `UISearchBar.SetContents` (`UISearchBar.cs:67-89`), whose `:83` trim
    /// precedes `UpdateSearchContents` (`:213-220`) — the raw payload lands
    /// in `search_string`, the trimmed text in the box.
    #[test]
    fn the_wrapped_trim_keeps_the_raw_search_string() {
        let mut w = WrappedSearchBar::new("Name:", SearchTheme::Blue);
        // Element right = 100, text at x=0, 10 px per char: "abcdefghijk"
        // (110) does not fit, so the `:83` trim drops one character.
        assert!(w.set_contents_trimmed(
            "abcdefghijk",
            false,
            [0.0, 0.0, 100.0, 20.0],
            0.0,
            0,
            |t| t.len() as f32 * 10.0
        ));
        assert_eq!(w.bar.display_text, "abcdefghij", "the `:83` trim");
        assert_eq!(
            w.search_string, "abcdefghijk",
            "the raw payload (`:215`) is not trimmed"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `TrimUserString` (`Utils.cs:3002-3013`): the cut is in UTF-16 units
    /// and a dangling high surrogate backs the cut off one more — trimming
    /// an emoji at its middle drops the whole pair.
    #[test]
    fn the_trim_counts_utf16_units_and_drops_dangling_surrogates() {
        assert_eq!(trim_user_string("hello", 10), "hello");
        assert_eq!(trim_user_string("hello", 3), "hel");
        assert_eq!(trim_user_string("a😀b", 2), "a", "the split pair drops");
        assert_eq!(trim_user_string("a😀b", 3), "a😀");
        assert_eq!(trim_last_character("a😀"), "a", "one char = two units");
        assert_eq!(trim_last_character("ab"), "a");
        assert_eq!(trim_last_character(""), "");
    }

    /// `SetContents` (`UISearchBar.cs:67-89`): the same-string no-op, the
    /// Gray placeholder / White contents swap, the 50-unit cap read-back,
    /// and `HasContents`'s whitespace gate.
    #[test]
    fn set_contents_swaps_the_placeholder_and_caps_the_length() {
        let mut bar = SearchBar::new("Name:", 0.8);
        assert_eq!(bar.max_input_length, 50);
        assert_eq!(bar.display_text, "Name:");
        assert_eq!(bar.text_color(), [128, 128, 128, 255]);
        assert!(!bar.has_contents());
        assert!(bar.set_contents("sword", false));
        assert_eq!(bar.text_color(), [255, 255, 255, 255]);
        assert!(!bar.set_contents("sword", false), "same string: no event");
        assert!(bar.set_contents("sword", true), "forced fires anyway");
        assert!(bar.has_contents());
        let long = "x".repeat(60);
        assert!(bar.set_contents(&long, false));
        assert_eq!(bar.actual_contents.len(), 50, "the cap reads back (`:81`)");
        bar.set_contents("   ", false);
        assert!(!bar.has_contents(), "whitespace is not contents (`:23`)");
        bar.set_contents("", false);
        assert_eq!(bar.display_text, "Name:", "empty shows the placeholder");
    }

    /// The placeholder goes through `UITextBox.SetText`'s
    /// `TrimUserString(text ?? "", _maxLength)` (`UITextBox.cs:44-49`) on
    /// both `:75` sites: the ctor state (`UIWrappedSearchBar.cs:86`'s forced
    /// empty `SetContents`) and every later empty write.
    #[test]
    fn the_placeholder_is_capped_by_the_max_input_length() {
        let long = "p".repeat(60);
        let mut bar = SearchBar::new(&long, 0.8);
        assert_eq!(bar.display_text.len(), 50, "ctor placeholder trimmed");
        assert_eq!(bar.empty_text.len(), 60, "the raw localized text stays");
        assert!(bar.set_contents("x", false));
        assert!(bar.set_contents("", false));
        assert_eq!(bar.display_text.len(), 50, "empty write trimmed");
        let mut short = SearchBar::new("Name:", 0.8);
        short.set_contents("", true);
        assert_eq!(short.display_text, "Name:", "fits: unchanged");
    }

    /// The display trim (`:91-114`): the loop drops characters until the
    /// int-truncated text right edge fits, writing each trim back; a
    /// zero-sized element skips it entirely.
    #[test]
    fn the_display_trim_drops_until_the_int_edges_fit() {
        let mut bar = SearchBar::new("", 1.0);
        bar.set_contents("abcdef", false);
        // Element right = 100, text at x=50, 10 px per char, padding 0:
        // "abcdef" measures 60 -> right 110 > 100; trims to "abcde" (100).
        bar.trim_display_if_over_dimensions([0.0, 0.0, 100.0, 20.0], 50.0, 0, |t| {
            t.len() as f32 * 10.0
        });
        assert_eq!(bar.display_text, "abcde");
        assert_eq!(bar.actual_contents, "abcde", "the write-back (`:111`)");
        // Padding shrinks the budget: right must be <= 95 -> "abcd".
        bar.trim_display_if_over_dimensions([0.0, 0.0, 100.0, 20.0], 50.0, 5, |t| {
            t.len() as f32 * 10.0
        });
        assert_eq!(bar.display_text, "abcd");
        // A zero-sized element never trims (`:94`).
        bar.trim_display_if_over_dimensions([0.0, 0.0, 0.0, 0.0], 50.0, 0, |t| {
            t.len() as f32 * 10.0
        });
        assert_eq!(bar.display_text, "abcd");
    }

    /// `SetContents` (`:67-89`) **as a whole**: the `:83`
    /// `TrimDisplayIfOverElementDimensions(0)` runs inside the changed
    /// branch (so the `:69` no-op skips it) and leaves the `:111` write-back
    /// in `actualContents`, before the change event would fire.
    #[test]
    fn set_contents_trimmed_runs_the_display_trim_only_on_change() {
        let mut bar = SearchBar::new("", 1.0);
        // Element right = 100, text at x=0, 10 px per char: "abcdefghijk"
        // (110) does not fit, so the `:83` trim drops one character.
        assert!(bar.set_contents_trimmed(
            "abcdefghijk",
            false,
            [0.0, 0.0, 100.0, 20.0],
            0.0,
            0,
            |t| t.len() as f32 * 10.0
        ));
        assert_eq!(bar.display_text, "abcdefghij", "the `:83` trim");
        assert_eq!(bar.actual_contents, "abcdefghij", "the write-back (`:111`)");
        // Same string without `forced`: the `:69` no-op skips the trim too.
        assert!(!bar.set_contents_trimmed(
            "abcdefghij",
            false,
            [0.0, 0.0, 100.0, 20.0],
            0.0,
            0,
            |t| t.len() as f32 * 10.0
        ));
        assert_eq!(bar.display_text, "abcdefghij");
    }

    /// `UITextBox._frameCount` (`UITextBox.cs:13,99-100`) is per instance: a
    /// new `SearchBar` starts at 0 and the counter wraps at 40.
    #[test]
    fn the_caret_frame_counter_is_per_bar_and_wraps_at_forty() {
        let a = SearchBar::new("", 1.0);
        let b = SearchBar::new("", 1.0);
        assert_eq!(a.caret_frames.get(), 0);
        assert_eq!(a.advance_caret_frame(), 1);
        assert_eq!(b.advance_caret_frame(), 1, "a new bar starts fresh");
        for _ in 0..39 {
            a.advance_caret_frame();
        }
        assert_eq!(a.caret_frames.get(), 0, "40 % 40");
        assert_eq!(a.advance_caret_frame(), 1);
    }

    /// The input latch (`:169-196`): toggle flips, deactivate only fires
    /// while writing.
    #[test]
    fn the_input_latch_toggles_and_deactivate_closes_it() {
        let mut bar = SearchBar::new("", 1.0);
        assert!(!bar.on_deactivate(), "idle deactivate does nothing");
        assert!(bar.toggle_taking_text());
        assert!(bar.is_writing_text);
        assert!(bar.on_deactivate());
        assert!(!bar.is_writing_text);
    }

    /// `actualContents` starts `null` (`UISearchBar.cs:17`): the first
    /// unforced `SetContents("", false)` — and one after the wrapper's cancel
    /// `SetContents(null, forced: true)` (`UIWrappedSearchBar.cs:158`) —
    /// enters the `:69` branch (`null != ""`), fires `OnContentsChanged` and
    /// lands `_searchString = ""` (`:215`); a second empty write is the
    /// same-string no-op.
    #[test]
    fn the_null_contents_state_fires_once_on_the_first_empty_set_contents() {
        let mut bar = SearchBar::new("Name:", 0.8);
        assert!(
            bar.set_contents("", false),
            "null != \"\": the first unforced empty write fires"
        );
        assert!(!bar.set_contents("", false), "now \"\" == \"\": no event");

        let mut w = WrappedSearchBar::new("Name:", SearchTheme::Blue);
        assert!(w.set_contents("sword", false));
        w.cancel_click(); // `SetContents(null, forced: true)` -> C# `actualContents == null`
        assert!(w.bar.contents_unset);
        assert!(
            w.set_contents("", false),
            "null != \"\" after cancel fires OnContentsChanged"
        );
        assert_eq!(w.search_string, "", "UpdateSearchContents(\"\")");
        assert!(!w.set_contents("", false), "\"\" == \"\": the `:69` no-op");
    }

    /// `UISearchBar.OnActivate` (`:198-201`) -> `SetContents(actualContents,
    /// forced: true)` runs the `:83` `TrimDisplayIfOverElementDimensions(0)`
    /// before `OnContentsChanged`: `on_activate_trimmed` re-trims overflowing
    /// contents and writes them back (`:111`), while the wrapper keeps the
    /// raw payload in `search_string` (`UIWrappedSearchBar.cs:215`).
    #[test]
    fn on_activate_trimmed_trims_the_overflowing_contents_like_set_contents() {
        let mut bar = SearchBar::new("", 1.0);
        assert!(bar.set_contents("abcdefghijk", false));
        // Element right = 100, text at x=0, 10 px per char: "abcdefghijk"
        // (110) does not fit, so the `:83` trim drops one character.
        assert!(bar.on_activate_trimmed([0.0, 0.0, 100.0, 20.0], 0.0, 0, |t| {
            t.len() as f32 * 10.0
        }));
        assert_eq!(bar.display_text, "abcdefghij", "the `:83` trim on activate");
        assert_eq!(bar.actual_contents, "abcdefghij", "the write-back (`:111`)");

        let mut w = WrappedSearchBar::new("Name:", SearchTheme::Blue);
        assert!(w.set_contents("abcdefghijk", false));
        assert!(w.on_activate_trimmed([0.0, 0.0, 100.0, 20.0], 0.0, 0, |t| {
            t.len() as f32 * 10.0
        }));
        assert_eq!(w.bar.display_text, "abcdefghij", "the wrapper's `:83` trim");
        assert_eq!(w.bar.actual_contents, "abcdefghij");
        assert_eq!(
            w.search_string, "abcdefghijk",
            "the raw payload (`:215`) is not trimmed"
        );
    }
}
