//! The virtual keyboard (`Main.menuMode == 888`'s naming state): a faithful
//! immediate port of `UIVirtualKeyboard`
//! (`GameContent/UI/States/UIVirtualKeyboard.cs`).
//!
//! Same shape as `ui/char_select.rs`: a pure [`layout`] resolving the source's
//! `StyleDimension`s through the shared `uistate::resolve` pass, [`key_rect`]
//! behind both the hit-tests and the draw (Review Focus 2), and a [`draw`]
//! that replays the source's child order. Nothing panics with
//! `Lookups::default()` — every sheet is an `Option` guard (Review Focus 7).
//!
//! **Two layers** (Review Focus 6). `DrawSelf` (`UIVirtualKeyboard.cs:757-879`)
//! keeps `outerLayer1` — the 50-key `UITextPanel` grid inside the cyan panel
//! plus the small 0.4 Submit/Cancel pair — only while
//! `PlayerInput.SettingsForUI.ShowGamepadHints`; without a gamepad that is
//! false, so the *visible* screen is `outerLayer2` (the 0.72 Silver-text
//! Submit/Cancel pair) with the textbox and label shifted down 50 px
//! (`:793-801`, the `+= 50f` at `:797-798`). The layer swap lives **inside `if (Main.gameMenu)`**
//! (`UIVirtualKeyboard.cs:759-804`, 1.4.6.2): while a sign/chest is edited
//! in-game the block is skipped and `outerLayer1` stays the only appended
//! layer (the `IngameFancyUI` path, `:86-156`), while `UpdateOffsetDown`
//! (`:903-918`) slides the whole state by `OffsetDown`: `9999` on desktop
//! in-game (`Main.cs:42921-42927`, `NPCChatPanel.cs:178-188`), which puts the
//! grid off-screen. Both layers are ported: the grid is pure geometry
//! ([`key_rect`]), and the effective layer is [`grid_visible`] —
//! `show_gamepad_hints` for the front-end screens (`TR_VK_GRID=1` is the
//! debug override for screenshots), kept on for the in-game sign/chest
//! contexts (they never swap to `outerLayer2`) with [`offset_down`] carrying
//! the vertical slide.
//!
//! Input: the on-screen keys type through [`type_char`] (the `TypeText`
//! handler, `:594-610` — it auto-unlatches a seeded Shift), while the physical
//! keyboard edits the text through [`write_str`] (the `Main.GetInputText` path,
//! `:827-865`, which never touches `KeyState`); `Backspace` pops
//! (`:420-425`); Enter submits only when [`text_valid`] holds
//! (`:386-393`, `:1074-1082`).
//!
//! The layout stays font-free (the plan-wide `title_width` rule), but the
//! `UITextPanel`/`UIText` `MinWidth` growth **is** ported:
//! [`layout_with_widths`] resolves `UITextPanel.cs:133`'s textbox min from the
//! measured `death_font_width * scale + 24` px and the bare `UIText` label's
//! `*0.75` min, and `app/flow.rs` feeds both live from
//! `state.text`/`request.label` every frame (the `_textBox.Recalculate()` at
//! `:817`). Documented deviation: the `:815-817` `HAlign` switch is dead at
//! this width (it fires only when the box outgrows the 1600 px state root).

use glam::Vec2;
use tr_render::{SheetRect, SpriteRenderer};

use super::color;
use super::hover_pair;
use super::in_rect;
use super::panel;
use super::text::{draw_border_string, large_text_width, BorderFont};
use super::uistate::{self, Style};
use crate::assets;

// --- Source strings (Localization `UI.*` / `LegacyMenu.*`, English) -----------

/// `Language.GetText("UI.Submit")` (`UIVirtualKeyboard.cs:319`, `:355`).
pub fn submit() -> String { crate::lang::text("UI.Submit") }
/// `Language.GetText("UI.Cancel")` (`:342`, `:395`).
pub fn cancel() -> String { crate::lang::text("UI.Cancel") }
/// `Language.GetText("UI.SpaceButton")` (`:480`).
pub fn space() -> String { crate::lang::text("UI.SpaceButton") }
/// The symbol toggle's own label (`CreateKeyboardButton("@%", 1, 4, 1)`, `:291`).
pub const SYMBOL_BUTTON_LABEL: &str = "@%";
/// `Lang.menu[45]` — the character-name keyboard's label
/// (`UICharacterListItem.cs:199`, `LegacyMenu.45`).
pub fn enter_character_name() -> String { crate::lang::menu(45) }
/// `Lang.menu[48]` — the world-name keyboard's label
/// (`UIWorldListItem.cs:418`, `LegacyMenu.48`).
pub fn enter_world_name() -> String { crate::lang::menu(48) }
/// `Language.GetText("UI.EnterSeed")` — the seed keyboard's label
/// (`UIWorldCreation.cs:706`).
pub fn enter_seed() -> String { crate::lang::text("UI.EnterSeed") }
/// `Language.GetText("UI.EnterNewName")` — the chest-rename keyboard's label
/// (`IngameFancyUI.cs:100`).
pub fn enter_new_name() -> String { crate::lang::text("UI.EnterNewName") }
/// `Language.GetText("UI.EnterMessage")` — the sign keyboard's label
/// (`IngameFancyUI.cs:96`).
pub fn enter_message() -> String { crate::lang::text("UI.EnterMessage") }
/// `Language.GetText("UI.EnterButton")` — the sign context's newline key
/// (`UIVirtualKeyboard.cs:489`).
pub fn enter_button() -> String { crate::lang::text("UI.EnterButton") }
/// `Language.GetText("UI.RestoreButton")` — the cancel-cache restore key
/// (`UIVirtualKeyboard.cs:503`).
pub fn restore_button() -> String { crate::lang::text("UI.RestoreButton") }
/// `Language.GetText("UI.Save")` — the desktop submit pair's label for the
/// sign/chest contexts (`(this._editingSign || this._editingChest) ?
/// Language.GetText("UI.Save") : Language.GetText("UI.Submit")`,
/// `UIVirtualKeyboard.cs:319`, `:355`).
pub fn submit_save() -> String { crate::lang::text("UI.Save") }

/// The default key labels, column bands of 10 (`DEFAULT_KEYS`, `:32`): the
/// grid loop reads `DEFAULT_KEYS[index]` with `index = j * 10 + i` (`:250`), so the string is
/// row-major — band 0 `1234567890`, band 1 `qwertyuiop`, band 2 `asdfghjkl'`,
/// band 3 `zxcvbnm,.?`.
const DEFAULT_KEYS: &str = "1234567890qwertyuiopasdfghjkl'zxcvbnm,.?";
/// `SHIFT_KEYS` (`:34`) — the uppercase twin.
const SHIFT_KEYS: &str = "1234567890QWERTYUIOPASDFGHJKL'ZXCVBNM,.?";
/// `SYMBOL_KEYS` (`:36`) — band 1 `!@#$%^&*()`, band 2 `-_+=/\{}[]`,
/// band 3 `<>;:"` + backtick + `|~£¥`.
const SYMBOL_KEYS: &str = "1234567890!@#$%^&*()-_+=/\\{}[]<>;:\"`|~£¥";

// --- The geometry literals (`CreateKeyboardButton`, `:732-750`) ---------------

/// `KEY_WIDTH = 48f` (`:40`).
const KEY_WIDTH: f32 = 48.0;
/// `KEY_HEIGHT = 37f` (`:42`).
const KEY_HEIGHT: f32 = 37.0;
/// `KEY_SPACING = 4f` (`:38`) — the column pitch is `48 + 4 = 52`, the row
/// pitch `37 + 4 = 41`.
const KEY_SPACING: f32 = 4.0;
/// The textbox's scale (`new UITextBox("", 0.78f, large: true)`, `:237`).
const TEXTBOX_SCALE: f32 = 0.78;
/// The label's scale (`new UIText(labelText, 0.75f, large: true)`, `:436`).
const LABEL_SCALE: f32 = 0.75;
/// The on-screen keys'/small pair's scale (`:319`, `:342`, `:735`).
const KEY_TEXT_SCALE: f32 = 0.4;
/// The desktop Submit/Cancel pair's idle scale (`:355`, `:369`).
const SUBMIT2_SCALE: f32 = 0.72;
/// The desktop pair's hover scale (`:364`, `:400`).
const SUBMIT2_HOVER_SCALE: f32 = 0.85;
/// `UIPanel.cs:32` — every keyboard panel/box keeps the 12 px default padding
/// (the keys zero only the sides they zero, cited at the use sites).
const UI_PANEL_PADDING: [f32; 4] = [12.0; 4];
/// The keyboard panel: `BackgroundColor = new Color(23, 33, 69) * 0.7f` (`:233`).
const PANEL_BG: [u8; 4] = [16, 23, 48, 178];
/// `_internalBorderColor = new Color(89, 116, 213)` (`:70`).
const INTERNAL_BORDER_COLOR: [u8; 4] = [89, 116, 213, 255];
/// `Color.Gray` — the disabled Submit text (`:680`).
const GRAY: [u8; 4] = [128, 128, 128, 255];
/// `Color.Silver` — the desktop pair's idle text (`:356`, `:396`).
const SILVER: [u8; 4] = [192, 192, 192, 255];

// --- Model --------------------------------------------------------------------

/// The ctor's `inputMode` — the static `KeyboardContext` (`:174-184`, `:186`,
/// `:188`; the `_editingSign`/`_editingChest` flags at `:193-194`). The port
/// serves the text keyboards (0), the sign editor (1)
/// and the chest rename (2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Context {
    /// `inputMode = 0` — the character/world-name keyboards.
    #[default]
    Text = 0,
    /// `inputMode = 1` — the sign editor (`IngameFancyUI.cs:136-145`).
    Sign = 1,
    /// `inputMode = 2` — the chest rename (`IngameFancyUI.cs:147-156`).
    Chest = 2,
}

impl Context {
    /// `this._editingChest = this._keyboardContext == 2` (`:194`).
    pub fn editing_chest(self) -> bool {
        self == Context::Chest
    }

    /// `this._editingSign = this._keyboardContext == 1` (`:193`).
    pub fn editing_sign(self) -> bool {
        self == Context::Sign
    }

    /// The in-game contexts (`Main.gameMenu == false`): `IngameFancyUI`'s
    /// sign/chest keyboards (`IngameFancyUI.cs:86-156`). Only these may swap
    /// the keyboard's outer layers, and only in the menu (`:759-804`).
    pub fn in_game(self) -> bool {
        self.editing_sign() || self.editing_chest()
    }
}

/// `UIVirtualKeyboard.ShouldShowKeyboard` (`:752-755`, 1.4.6.2) + the
/// `Main.gameMenu` gate around the outer-layer swap (`:759-804`): in the
/// menu the visible layer follows
/// `PlayerInput.SettingsForUI.ShowGamepadHints`; while editing a sign/chest
/// in-game the swap block is skipped entirely, so `outerLayer1` (the 50-key
/// grid) stays the only appended layer regardless of the hint setting. The
/// slide off-screen on desktop is not a layer swap — it is [`offset_down`]
/// (`UpdateOffsetDown`, `:903-918`). `TR_VK_GRID` (`show_gamepad_hints`)
/// remains the debug override for the front-end screens.
fn grid_visible(show_gamepad_hints: bool, context: Context) -> bool {
    show_gamepad_hints || context.in_game()
}

/// `UIVirtualKeyboard.OffsetDown` (`UIVirtualKeyboard.cs:94`, 1.4.6.2) as
/// `UpdateOffsetDown` applies it (`:903-918`): `Top.Pixels` converges to the
/// static (`:915`), so the entire state — the outer layer, its keys and the
/// Submit/Cancel pair — slides vertically. In the menu the static stays 0
/// (`:190` ctor reset, `:820` after each frame). While a sign/chest is
/// edited in-game the callers set it every frame, keyed on
/// `PlayerInput.UsingGamepad` — **not** on `ShowGamepadHints`:
///   * chest HUD pass (`Main.cs:42921-42927`): `9999` when
///     `!PlayerInput.UsingGamepad`, else `0`;
///   * sign dialogue (`NPCChatPanel.cs:180-187`): `9999` on desktop, else
///     `120 + AmountOfLines * 30 + 30 - 235 = AmountOfLines * 30 - 85`.
/// The port's input profile has no gamepad (`PlayerInput.UsingGamepad` is
/// always `false`), so the live path (`using_gamepad == false`) is the
/// `!UsingGamepad` arm: the whole in-game state sits at `9999` regardless of
/// `show_gamepad_hints` (which only selects the layer/hide gate above). The
/// gamepad arms — `0` for the chest (`Main.cs:42921-42927`) and
/// `AmountOfLines * 30 - 85` for the sign (`NPCChatPanel.cs:180-187`), with
/// `sign_lines` the chat panel's wrapped-line count (`AmountOfLines`, at
/// least 1, `Utils.cs:876-877`) — are modelled here for the gamepad input
/// path.
fn offset_down(using_gamepad: bool, context: Context, sign_lines: usize) -> f32 {
    if context.in_game() && !using_gamepad {
        9999.0
    } else if context.editing_sign() && using_gamepad {
        sign_lines.max(1) as f32 * 30.0 - 85.0
    } else {
        0.0
    }
}

/// `_textBox.HideSelf` (`UIVirtualKeyboard.cs:905`, `UITextBox.cs:82-85`):
/// the in-game callers pass `UIVirtualKeyboard.ShouldHideText =
/// !PlayerInput.SettingsForUI.ShowGamepadHints` every frame — `Main.cs:42922`
/// for the chest HUD pass, `NPCChatPanel.cs:182` for the sign dialogue — and
/// `UpdateOffsetDown` copies it into the textbox. Only the box's text/caret
/// hide; the key layer is never gated. A gamepad keeps the box visible; on
/// desktop the live text rides its own HUD surface (the `ChestUI.DrawName`
/// arm in `app/frame/draw.rs`, the `npc_chat` sign dialog), so this binding
/// blanks the box and its label exactly like the source's tucked-away
/// keyboard. Menu contexts never hide (`ShouldHideText` defaults false,
/// `:191`).
fn live_text_hidden(show_gamepad_hints: bool, context: Context) -> bool {
    context.in_game() && !show_gamepad_hints
}

/// What the keyboard edits — the `UIVirtualKeyboard` ctor args (`:186`).
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The `UIText` label above the box (`:436`): `Lang.menu[45]`
    /// ([`ENTER_CHARACTER_NAME`]) / `Lang.menu[48]` ([`ENTER_WORLD_NAME`]) /
    /// `UI.EnterNewName` ([`ENTER_NEW_NAME`]).
    pub label: String,
    /// `startingText` — `this.Text = startingText` (`:457`).
    pub initial: String,
    /// `_allowEmpty` (`:189`, ctor arg `:186`): the rename keyboards open with
    /// `allowEmpty: true` (`UICharacterListItem.cs:199`,
    /// `UIWorldListItem.cs:419`); the chest context passes the ctor default
    /// `false` (`IngameFancyUI.cs:147-156`).
    pub allow_empty: bool,
    /// `SetTextMaxLength(maxLength)` (`:456`; the ctor default is 20, `:186`;
    /// the world rename passes 27, `UIWorldListItem.cs:419`).
    pub max_length: usize,
    /// The `inputMode` (`:186`, `:188`) — [`Context::Text`] unless the chest rename
    /// opened the keyboard.
    pub context: Context,
}

/// The `KeyState` enum (`:19-24`; the port orders the variants Default, Shift,
/// Symbol after the plan, the C# numbers them Default, Symbol, Shift).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyState {
    /// `KeyState.Default` — the lowercase letters.
    Default,
    /// `KeyState.Shift` — the uppercase letters (latched by the shift button).
    Shift,
    /// `KeyState.Symbol` — the symbol bands.
    Symbol,
}

/// The live keyboard state: the `_textBox` string, its caret plus the
/// `_keyState` the label tables hang off (`:86`, `:612-660`).
#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardState {
    /// `Text` (`:114-125`) — the `_textBox.Text` the box renders.
    pub text: String,
    /// `UITextBox._cursor` (`UITextBox.cs:11`, 1.4.6.2): a **UTF-16 code-unit**
    /// caret. `DrawSelf` pins it to `Text.Length` every drawn frame (`:86`),
    /// after the `HideSelf` early return (`:82-85`); `SetText` only clamps
    /// (`_cursor = Math.Min(Text.Length, _cursor)`, `:48`) and `Write`
    /// advances it by the inserted `text.Length` past that clamp (`:41`).
    pub cursor: usize,
    /// `_keyState` (`:86`).
    pub key_state: KeyState,
    /// `_maxLength` (`UITextBox.cs:15`) — from the [`Request`].
    pub max_length: usize,
    /// `UITextBox._frameCount` (`UITextBox.cs:13`): the per-textbox caret
    /// blink phase. Starts at 0 when the keyboard opens and advances once
    /// per drawn frame while `ShowInputTicker` holds (`:99-108`), NOT the
    /// global App frame (K8-22).
    pub frame_count: u32,
    /// `Main.backSpaceRate`/`backSpaceCount` (`Main.cs:1949-1951`): the
    /// per-text-field held-Backspace machine `GetInputText` steps
    /// (`:20369-20387`). K8-21.
    pub repeat: BackspaceRepeat,
    /// `Main.inputText.IsKeyDown(Back)` from the previous pass — the
    /// `held_old` half of the repeat machine (`:20369`).
    pub backspace_held: bool,
    /// `Main.imeCompositionActive` (`Main.cs:20393`): `!string.IsNullOrEmpty(
    /// Platform.Get<IImeService>().CompositionString)` as the previous pass
    /// left it. Fed from winit's `WindowEvent::Ime` preedit/commit events
    /// (`set_ime_composition`); gates the held-Backspace repeat and the
    /// press-edge trim (`:20369`, `:20388`).
    pub ime_composition: bool,
    /// `UITextPanel.HideContents` (`UITextPanel.cs:24`): the password
    /// keyboards set it from `Main.HidePassword` (`Main.cs:49887`/`:50010`,
    /// `UIVirtualKeyboard.cs:158`), masking the drawn text and the caret
    /// prefix with `'*'` per UTF-16 unit (`UITextPanel.cs:149-155`,
    /// `UITextBox.cs:103-107`). The port's password pages mask in the legacy
    /// menu (`menu/pages.rs:152`), so the live keyboard keeps the default.
    pub hide_contents: bool,
}

impl KeyboardState {
    /// The ctor tail (`UIVirtualKeyboard.cs:456-465`, 1.4.6.2): the text
    /// trims to the max length (`SetText` → `Utils.TrimUserString` in UTF-16
    /// code units, `UITextBox.cs:44-49`), and an empty result seeds
    /// `KeyState.Shift` (`:458-461`).
    ///
    /// c2515: C#'s ctor leaves `_cursor` at 0 (`UITextBox.cs:11`, `:48`) and
    /// only a drawn, non-hidden `DrawSelf` pins it to `Text.Length` (`:86`).
    /// The port seeds the caret at the trimmed UTF-16 end — the state the
    /// live box is in once it has drawn its first frame, before any on-screen
    /// `Write` can fire (`UIVirtualKeyboard.cs:604`, `:528`). The only
    /// unpinned C# caret is the `HideSelf` desktop in-game box (`:82-85`),
    /// whose grid is off-screen (`OffsetDown = 9999`, [`offset_down`]);
    /// [`KeyboardState::pin_cursor`] re-pins on every drawn visible frame.
    pub fn new(request: &Request) -> Self {
        let text = trim_user_string_utf16(&request.initial, request.max_length);
        let seeded = text.is_empty();
        let cursor = text.encode_utf16().count();
        Self {
            text,
            cursor,
            key_state: if seeded { KeyState::Shift } else { KeyState::Default },
            max_length: request.max_length,
            frame_count: 0,
            repeat: BackspaceRepeat::default(),
            backspace_held: false,
            ime_composition: false,
            hide_contents: false,
        }
    }

    /// `Main.imeCompositionActive = !string.IsNullOrEmpty(
    /// Platform.Get<IImeService>().CompositionString)` (`Main.cs:20393`): the
    /// App's winit `WindowEvent::Ime` snapshot, copied in before each keyboard
    /// pass; [`KeyboardState::get_input_text`] reads it.
    pub fn set_ime_composition(&mut self, active: bool) {
        self.ime_composition = active;
    }

    /// `UITextBox.DrawSelf`'s caret pin (`UITextBox.cs:82-86`, 1.4.6.2):
    /// `_cursor = Text.Length` (UTF-16 code units) every drawn frame, AFTER
    /// the `HideSelf` early return (`:82-85`) — a hidden box never pins.
    /// Called only at the head of [`draw`]'s live-textbox block; a physical
    /// edit pass ([`KeyboardState::get_input_text`]) lands through `SetText`
    /// (clamp only, `UITextBox.cs:48`), never through this pin (c22701).
    pub fn pin_cursor(&mut self) {
        self.cursor = self.text.encode_utf16().count();
    }

    /// `Main.GetInputText` (`Main.cs:20290-20395`) over the live keyboard
    /// text — the physical-keyboard edit pass `UIVirtualKeyboard` runs every
    /// frame (`:827-865`). Maps `KeyboardState` onto the field-less
    /// [`TextField`] binding, returns the edited string and the copy/cut
    /// payload the caller writes to the OS clipboard. K8-21.
    pub fn get_input_text(
        &mut self,
        keys: &InputKeys,
        clipboard: &str,
        allow_multi_line: bool,
    ) -> (InputTextResult, Option<String>) {
        let mut field = TextField::new(&self.text, self.max_length);
        let (mut result, copy_out) = get_input_text_with_ime(
            &mut field,
            keys,
            &mut self.repeat,
            clipboard,
            allow_multi_line,
            self.ime_composition,
        );
        // `SetText` caps by `text.Length`, i.e. UTF-16 code units (K8-23):
        // the field binding counts the same unit, so this re-cap is a no-op
        // for the plain path but keeps the keyboard's own string length-bound.
        // `Text = text` lands through `SetText`, which only clamps the caret
        // to `Text.Length` (`UITextBox.cs:48`); the pin to `Text.Length`
        // (`:86`) happens at the NEXT drawn `DrawSelf`, so it is NOT applied
        // here — an on-screen key click before that draw inserts at the
        // clamped old caret exactly like the C# (c22701).
        self.set_text(&field.text);
        self.backspace_held = keys.backspace;
        result.text = self.text.clone();
        (result, copy_out)
    }

    /// `SetText(TrimUserString(...))` (`UITextBox.cs:44-49`, 1.4.6.2) — the
    /// caller's edited string landing without the `Write` insert:
    /// `Utils.TrimUserString` to `_maxLength`, then
    /// `_cursor = Math.Min(Text.Length, _cursor)` (`:48`).
    pub fn set_text(&mut self, text: &str) {
        self.text = trim_user_string_utf16(text, self.max_length);
        self.cursor = self.cursor.min(self.text.encode_utf16().count());
    }

    /// `UITextBox.Backspace` (`UITextBox.cs:56-62`, 1.4.6.2) through the
    /// on-screen backspace key's handler (`UIVirtualKeyboard.cs:420-425`):
    /// a no-op at caret 0 (`:58`), else `SetText(Utils.TrimLastCharacter(Text))`
    /// — the C# trims the string's tail regardless of where the caret sits,
    /// then `SetText` clamps the caret (`:48`).
    pub fn backspace(&mut self) {
        if self.cursor != 0 {
            let trimmed = trim_last_character(&self.text);
            self.set_text(&trimmed);
        }
    }

    /// `CycleSymbols` (`:1037-1054`): Default -> Shift -> Symbol -> Default.
    /// The static method is the gamepad path (`PlayerInput`'s cycle, §J.3) —
    /// the App's shift/symbol *clicks* go through [`KeyboardState::
    /// set_key_state`] with the buttons' own `(state != X) ? X : Default`
    /// rule (`:278-282`, `:312-316`), so only the tests consume the cycle.
    #[allow(dead_code)] // The plan Task 6 interface; the click sites route
    // through `set_key_state` (see above).
    pub fn toggle_key_state(&mut self) {
        let next = match self.key_state {
            KeyState::Default => KeyState::Shift,
            KeyState::Shift => KeyState::Symbol,
            KeyState::Symbol => KeyState::Default,
        };
        self.set_key_state(next);
    }

    /// `SetKeyState`'s tail (`:651-659`): the state flips (`:655`) and the latched
    /// button's colour follows (`:658`).
    pub fn set_key_state(&mut self, next: KeyState) {
        self.key_state = next;
    }
}

/// `TypeText` (`:594-610`) — the on-screen letter keys' path: write the
/// character, then unlatch a seeded Shift once the first character lands
/// (`flag && Text.Length > 0 && _keyState == Shift`, `:606-609`).
pub fn type_char(state: &mut KeyboardState, c: char) {
    let was_empty = state.text.is_empty();
    write_str(state, c.to_string().as_str());
    if was_empty && !state.text.is_empty() && state.key_state == KeyState::Shift {
        state.set_key_state(KeyState::Default);
    }
}

/// The no-unlatch write: `_textBox.Write` (`UITextBox.cs:38-42`, 1.4.6.2) as
/// the space bar's `PressSpace` (`UIVirtualKeyboard.cs:528`), the letter
/// keys' `TypeText` (`:604`) and the static `Write` (`:1099`) call it, and as
/// the port's physical-keyboard text/Enter/paste routes land — none of them
/// touches `KeyState`. `Write` inserts at the tracked UTF-16 caret
/// (`Text.Insert(_cursor, text)`), `SetText` re-trims to the max length and
/// clamps the caret (`:46-48`), then the caret advances past that clamp
/// (`_cursor += text.Length`, `:41`). The caret is pinned to the end only
/// where `DrawSelf` pins it (`:86`), which skips while `HideSelf` (`:82-85`),
/// so an unpinned caret inserts mid-string / at the front exactly like the C#
/// (c2515).
pub fn write_str(state: &mut KeyboardState, s: &str) {
    let joined = insert_at_utf16(&state.text, state.cursor, s);
    state.set_text(&joined);
    state.cursor += s.encode_utf16().count();
}

/// `Text.Insert(_cursor, text)` in UTF-16 code units: clamp the caret to the
/// string defensively (C# `string.Insert` throws `ArgumentOutOfRangeException`
/// past the end; the port clamps, matching the `TextField::write` binding) and
/// insert at the raw code-unit index — even between a high and a low surrogate,
/// exactly like C# `string.Insert` (`CursorLeft`/`CursorRight` walk code
/// units). Rust's `String` cannot hold the two lone halves, so the lossy
/// rejoin yields U+FFFD for each: the documented residual deviation
/// (docs/ANALYSIS.md); the insert index and the cursor match the C#.
fn insert_at_utf16(text: &str, cursor: usize, s: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let ins: Vec<u16> = s.encode_utf16().collect();
    let at = cursor.min(units.len());
    let mut joined = units[..at].to_vec();
    joined.extend_from_slice(&ins);
    joined.extend_from_slice(&units[at..]);
    String::from_utf16_lossy(&joined)
}

/// `UITextBox.DrawSelf`'s ticker (`UITextBox.cs:99-108`): increment the
/// per-textbox `_frameCount`, wrap at 40, and return
/// `_frameCount <= 20` (draw the caret). K8-22.
pub(crate) fn tick_caret(frame_count: &mut u32) -> bool {
    *frame_count = frame_count.wrapping_add(1) % 40;
    *frame_count <= 20
}

/// `Utils.TrimUserString` (`Utils.cs:3002-3013`, 1.4.6.2) over **UTF-16 code
/// units** (`string.Length`): truncate to `length`, backing off one unit when
/// that would split a surrogate pair. The `KeyboardState` half of K8-23.
fn trim_user_string_utf16(s: &str, length: usize) -> String {
    super::search_bar::trim_user_string(s, length)
}

// --- Text-entry bindings (W4-c25) ------------------------------------------------
//
// The field-less text-entry layer the crafting search box and the chest rename
// consume: a faithful port of the C# text field's semantics. NOTE: the 1.4.5.8
// decompilation has no `UITextField.cs` — the caret/selection/backspace/repeat/
// maxlen/paste semantics live in three places, all ported here:
//   * `UITextBox.cs` — the caret (`_cursor`), `Write` (insert at caret),
//     `SetText` (the `Utils.TrimUserString` cap + caret clamp), `Backspace`,
//     `CursorLeft`/`CursorRight`;
//   * `Main.GetInputText` (`Main.cs:20290-20395`) — the physical-keyboard edit
//     pass: Ctrl+Z/X/C/V and Shift+Del/Ins, the typed-char filter, the Enter/
//     Escape flags and the held-Backspace repeat machine (`:20369-20387`);
//   * `ReLogic.OS.Base.Clipboard.SanitizeClipboardText`
//     (`Clipboard.cs:21-32`) — the paste filter.
// There is no ranged selection anywhere in those sources: the "selection" is
// the whole string (copy/cut operate on the entire text, `Main.cs:20037`,
// `:20042`, `:20055`). Pure bindings — no `UIElement`, no draw, no App wiring.

/// The text field — `UITextBox`'s editable state (`UITextBox.cs:11-78`) minus
/// the draw: the string, the caret and the max length. `max_length` defaults
/// to 20 (`_maxLength = 20`, `:15`); the crafting search passes 50
/// (`UISearchBar.cs:63`), the chest rename 20 (`Chest.cs:70` — the keyboard
/// session's [`Request::max_length`]).
///
/// The same element's UTF-16-indexed port lived in `ui::text_box::TextBox`,
/// retired from the build by a12-s15-1 (the duplicate). This binding is the
/// single live owner ([`KeyboardState::get_input_text`], the chat box); its
/// `cursor` now counts UTF-16 code units like the C# `_cursor`
/// (`UITextBox.cs:11`, `string.Length`), so an astral char costs two — the
/// same unit [`trim_user_string`] caps by.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub struct TextField {
    /// `Text` — the `UITextPanel<string>` payload (`UITextBox.cs:9`).
    pub text: String,
    /// `_cursor` (`:11`) — a UTF-16 code-unit index, like C# `string.Length`.
    pub cursor: usize,
    /// `_maxLength` (`:15`), set through `SetTextMaxLength` (`:51-54`).
    pub max_length: usize,
}

#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
impl TextField {
    fn utf16_len(s: &str) -> usize {
        s.encode_utf16().count()
    }

    /// `new UITextBox(text, ...)` + `SetTextMaxLength` — the ctor runs
    /// `SetText`, so the initial text is trimmed to `max_length`; the caret
    /// starts at the trimmed end (the live `_cursor = Text.Length` pin,
    /// `UITextBox.cs:86`) because this binding is rebuilt from the box text
    /// every pass — the C# ctor's own `SetText` leaves the transient 0
    /// (`:44-49`).
    pub fn new(text: &str, max_length: usize) -> Self {
        let text = trim_user_string(text, max_length);
        let cursor = Self::utf16_len(&text);
        Self { text, cursor, max_length }
    }

    /// `Write` (`UITextBox.cs:38-42`, 1.4.6.2):
    /// `SetText(Text.Insert(_cursor, text))` first — so the insert trims to
    /// the max length and the caret clamps — then `_cursor += text.Length`
    /// **past** that clamp (`:40` then `:41`). A write past the cap swallows
    /// the overflow exactly like the C# (insert first, trim after) and leaves
    /// the caret past the text end.
    pub fn write(&mut self, s: &str) {
        let joined = insert_at_utf16(&self.text, self.cursor, s);
        self.set_text(&joined);
        self.cursor += Self::utf16_len(s);
    }

    /// `SetText` (`UITextBox.cs:44-49`): `Utils.TrimUserString` to the max
    /// length, then `_cursor = Math.Min(Text.Length, _cursor)`.
    pub fn set_text(&mut self, text: &str) {
        self.text = trim_user_string(text, self.max_length);
        self.cursor = self.cursor.min(Self::utf16_len(&self.text));
    }

    /// `SetTextMaxLength` (`UITextBox.cs:51-54`) — the setter only stores the
    /// cap; the NEXT `SetText`/`Write` enforces it (the C# does not re-trim on
    /// the setter itself).
    pub fn set_max_length(&mut self, max_length: usize) {
        self.max_length = max_length;
    }

    /// `Backspace` (`UITextBox.cs:56-62`): a no-op at caret 0, else
    /// `SetText(TrimLastCharacter(Text))` — the C# trims the string's tail
    /// regardless of where the caret sits (the caret is pinned to the end by
    /// `DrawSelf` every frame, `:86`); the caret clamp in `SetText` follows.
    pub fn backspace(&mut self) {
        if self.cursor != 0 {
            let trimmed = trim_last_character(&self.text);
            self.set_text(&trimmed);
        }
    }

    /// `CursorLeft` (`UITextBox.cs:64-70`).
    pub fn cursor_left(&mut self) {
        if self.cursor != 0 {
            self.cursor -= 1;
        }
    }

    /// `CursorRight` (`UITextBox.cs:72-78`).
    pub fn cursor_right(&mut self) {
        if self.cursor < Self::utf16_len(&self.text) {
            self.cursor += 1;
        }
    }
}

/// `Utils.TrimUserString` (`Utils.cs:3002-3013`, 1.4.6.2): cap to `length`
/// **UTF-16 code units** (`string.Length`), dropping a dangling high surrogate
/// at the cut — the same unit `UITextBox.SetText` caps by (`UITextBox.cs:44-49`).
/// Delegates to the shared unit-based helper; the [`TextField`] caret also counts
/// UTF-16 code units now (`TextField::set_text` clamps against the same unit).
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub fn trim_user_string(s: &str, length: usize) -> String {
    super::search_bar::trim_user_string(s, length)
}

/// `Utils.TrimLastCharacter` (`Utils.cs:3015-3018`, 1.4.6.2):
/// `TrimUserString(s, s.Length - 1)` in UTF-16 code units — an emoji costs two.
/// For `s == ""` the C# computes `TrimUserString("", -1)` → `s.Substring(0, -1)`
/// (`Utils.cs:3012`) and throws `ArgumentOutOfRangeException`; every C# caller
/// guards the empty input (`Main.cs:20388`'s `text.Length > 0`,
/// `UITextBox.cs:58`'s `_cursor != 0`). The shared Rust helper keeps the
/// saturating defensive no-op for `""` — documented divergence (c2517).
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub fn trim_last_character(s: &str) -> String {
    super::search_bar::trim_last_character(s)
}

/// `Clipboard.SanitizeClipboardText` (`ReLogic.OS.Base/Clipboard.cs:21-32`):
/// keep chars `>= ' '` except DEL, plus `'\n'` when `allow_newline`
/// (`MultiLineValue`, the sign path; the single-line `Value` strips it).
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub fn sanitize_clipboard_text(text: &str, allow_newline: bool) -> String {
    text.chars()
        .filter(|&c| (c >= ' ' && c != '\u{7f}') || (allow_newline && c == '\n'))
        .collect()
}

/// What one `GetInputText` pass reports — the `Main.inputTextEnter` /
/// `Main.inputTextEscape` flags (`Main.cs:20020-20021`, `:20071-20078`) plus
/// the edited string. Neither flag set means keep editing.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub struct InputTextResult {
    /// The edited string (`GetInputText`'s return, `Main.cs:20114`).
    pub text: String,
    /// `Main.inputTextEnter` — a `13` in the typed queue (`:20071-20074`).
    pub enter: bool,
    /// `Main.inputTextEscape` — a `27` in the typed queue (`:20075-20078`).
    /// The non-Windows physical-Escape edge (`:20063-20066`) is not modelled
    /// here; the App routes Escape directly to `keyboard_cancel`, so cancel
    /// still fires on every platform without this flag.
    pub escape: bool,
}

/// The per-frame physical-keyboard snapshot `GetInputText` reads — the
/// `Main.inputText`/`oldInputText` pair (`Main.cs:1897-1899`, the edge tests
/// `IsKeyDown && !old.IsKeyDown`) plus the typed-char queue
/// (`Main.keyInt`/`keyString`, `:20067-20083`). The App fills it from winit;
/// the bindings stay OS-free.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub struct InputKeys {
    /// Control held this frame (`PressingControl`, `:20029`).
    pub control: bool,
    /// Alt held this frame (`!PressingAlt` gates the Ctrl arm, `:20029`).
    pub alt: bool,
    /// Shift held this frame (`PressingShift`, `:20051`).
    pub shift: bool,
    /// Backspace held this frame (`Keys.Back`, `:20369`).
    pub backspace: bool,
    /// Backspace held last frame (`oldInputText.IsKeyDown(Back)`).
    pub backspace_old: bool,
    /// The Z/X/C/V/Insert/Delete press edges (`:20031-20059`) — `true` only on
    /// the down-edge frame (`IsKeyDown && !old.IsKeyDown`).
    pub z_pressed: bool,
    pub x_pressed: bool,
    pub c_pressed: bool,
    pub v_pressed: bool,
    pub insert_pressed: bool,
    pub delete_pressed: bool,
    /// The typed-character queue (`Main.keyInt[i]`, `:20069`): 13 Enter,
    /// 27 Escape, `>= 32 && != 127` printable appends. The caller passes the
    /// platform's char codes (winit's `ReceivedCharacter`/`Ime` text).
    pub typed: Vec<u32>,
    /// Active IME composition (`Main.imeCompositionActive`, `Main.cs:20369`,
    /// `:20388`, set after each pass from
    /// `Platform.Get<IImeService>().CompositionString` at `:20393`): the App
    /// fills it from winit `WindowEvent::Ime` (non-empty `Ime::Preedit`).
    /// Gates both the held-Backspace repeat arm and the press-edge trim.
    pub ime_composition: bool,
}

/// The held-Backspace repeat machine — `Main.backSpaceRate`/`backSpaceCount`
/// (`Main.cs:1949-1951`, driven at `:20369-20387`). The press frame takes the
/// C# `else` (rate 7 / count 15, no fire) — the press edge is the caller's OR
/// arm (`:20388`) — because `oldInputText` is empty on that first frame; the
/// 0/0 statics only ever fire when both held bits are already true (a stale
/// `oldInputText`), where the first step reloads `round(0) = 0` and fires.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub struct BackspaceRepeat {
    /// `backSpaceRate` — starts 0, reset to 7 on release (`:20385`).
    rate: f32,
    /// `backSpaceCount` — starts 0, reset to 15 on release (`:20386`).
    count: i32,
}

#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
impl BackspaceRepeat {
    /// One frame of `:20369-20387` with no IME composition (`step_ime(held,
    /// held_old, false)`).
    pub fn step(&mut self, held: bool, held_old: bool) -> bool {
        self.step_ime(held, held_old, false)
    }

    /// One frame of `Main.cs:20369-20387`: while Backspace stays held **and**
    /// `!imeCompositionActive`, the rate decays 0.05/frame (floored at 0) and
    /// a repeat fires when the counter runs out, reloading it with
    /// `Math.Round(rate)` — .NET's default is banker's rounding
    /// (`MidpointRounding.ToEven`). The C# gate is part of the `if`
    /// condition, so an active IME composition takes the `else` arm: rate 7 /
    /// count 15 and no fire. Released resets 7/15 too. Returns `flag` — the
    /// repeat-fire bit the backspace gate ORs with the press edge (`:20388`).
    pub fn step_ime(&mut self, held: bool, held_old: bool, ime_composition: bool) -> bool {
        let mut fire = false;
        if held && held_old && !ime_composition {
            self.rate -= 0.05;
            if self.rate < 0.0 {
                self.rate = 0.0;
            }
            if self.count <= 0 {
                self.count = round_to_even(self.rate);
                fire = true;
            }
            self.count -= 1;
        } else {
            self.rate = 7.0;
            self.count = 15;
        }
        fire
    }
}

/// `Math.Round(float)` — banker's rounding (`MidpointRounding.ToEven`), the
/// `(int)` cast's truncation after (`Main.cs:20378`).
fn round_to_even(v: f32) -> i32 {
    let floor = v.floor();
    let frac = v - floor;
    let rounded = if frac > 0.5 {
        floor + 1.0
    } else if frac < 0.5 {
        floor
    } else if (floor as i64) % 2 == 0 {
        floor
    } else {
        floor + 1.0
    };
    rounded as i32
}

/// `Main.GetInputText` (`Main.cs:20290-20395`) over a [`TextField`] — the
/// physical-keyboard edit pass, in the source's order: the Ctrl arm
/// (Z clears, X copies+clears, C/Insert copies, V pastes; `:20309-20328`),
/// else the Shift arm (Delete copies+clears, Insert pastes; `:20331-20342`)
/// and the typed-char queue (`:20347-20363`); then the append (`:20366`) and
/// the Backspace edge/repeat trim (`:20369-20392`). The clipboard is the
/// caller-supplied pre-call snapshot (`clipboard`, the App reads
/// `ui::clipboard`), EXCEPT that C#'s Shift+Delete writes `oldString` to the
/// live `Platform.Get<IClipboard>().Value` (`:20335`) and the same call's
/// Shift+Insert then pastes that just-written value (`PasteTextIn`,
/// `:20397-20401`, reads `Platform.Get<IClipboard>().Value` at `:20399`) —
/// reproduced through the local `clip` below (c2518). Copy side-effects come
/// back as the second return value so the binding stays pure.
/// `allow_multi_line` selects `MultiLineValue` vs `Value` sanitization
/// (`PasteTextIn`, `:20399`). The max-length cap applies at the end through
/// `SetText` (`UITextBox.cs:44-49`) — the consumers' boxes all cap
/// (search 50, chest 20), so the pass lands through [`TextField::set_text`].
/// Returns the flags+text and, when a copy/cut fired, the string to write to
/// the OS clipboard (`Platform.Get<IClipboard>().Value = oldString`).
///
/// The Backspace trim is snippet-aware: `Main.cs:20390-20391` parses the line
/// with `ChatManager.ParseMessage` and drops the last snippet's whole
/// `TextOriginal` when it carries `DeleteWhole` (`[i:…]` / `[g:…]` tags),
/// else `Utils.TrimLastCharacter` — see [`crate::chat::delete_last_token`].
/// This wrapper passes `keys.ime_composition` (the App's IME composition
/// snapshot, `Main.imeCompositionActive`).
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub fn get_input_text(
    field: &mut TextField,
    keys: &InputKeys,
    repeat: &mut BackspaceRepeat,
    clipboard: &str,
    allow_multi_line: bool,
) -> (InputTextResult, Option<String>) {
    get_input_text_with_ime(
        field,
        keys,
        repeat,
        clipboard,
        allow_multi_line,
        keys.ime_composition,
    )
}

/// [`get_input_text`] with the `Main.imeCompositionActive` snapshot
/// (`Main.cs:20369`, `:20388`, assigned after the pass at `:20393` from
/// `Platform.Get<IImeService>().CompositionString`). While `ime_composition`
/// holds, the held-Backspace machine takes its reset arm (rate 7 / count 15,
/// no fire) and the press-edge term is suppressed, so neither the edge nor a
/// repeat trims the text under an active composition window. The caller passes
/// the value as the C# static holds it at the pass head (the previous frame's
/// composition state); the App feeds it from winit `WindowEvent::Ime`
/// ([`InputKeys::ime_composition`]).
#[allow(dead_code)] // W4-c25 bindings; the search/rename consumers attach later.
pub fn get_input_text_with_ime(
    field: &mut TextField,
    keys: &InputKeys,
    repeat: &mut BackspaceRepeat,
    clipboard: &str,
    allow_multi_line: bool,
    ime_composition: bool,
) -> (InputTextResult, Option<String>) {
    let old_string = field.text.clone();
    let mut text = old_string.clone();
    let mut new_keys = String::new();
    let mut result = InputTextResult::default();
    let mut copy_out = None;
    // The live clipboard value: starts as the caller's snapshot and follows
    // the Shift+Delete write (`Main.cs:20335`) so the same call's
    // Shift+Insert reads the overwritten value (`:20340` -> `:20399`).
    let mut clip = clipboard;
    if keys.control && !keys.alt {
        // `:20309-20328` — the else-if chain: one shortcut per frame.
        if keys.z_pressed {
            text = String::new();
        } else if keys.x_pressed {
            copy_out = Some(old_string.clone());
            text = String::new();
        } else if keys.c_pressed || keys.insert_pressed {
            copy_out = Some(old_string.clone());
        } else if keys.v_pressed {
            new_keys = sanitize_clipboard_text(clip, allow_multi_line);
        }
    } else {
        if keys.shift {
            // `:20331-20342` — two independent ifs (not else-if).
            if keys.delete_pressed {
                copy_out = Some(old_string.clone());
                // `Platform.Get<IClipboard>().Value = oldString` (`:20335`).
                clip = old_string.as_str();
                text = String::new();
            }
            if keys.insert_pressed {
                new_keys = sanitize_clipboard_text(clip, allow_multi_line);
            }
        }
        // `:20347-20363` — the typed queue.
        for &code in &keys.typed {
            if code == 13 {
                result.enter = true;
            } else if code == 27 {
                result.escape = true;
            } else if code >= 32 && code != 127 {
                if let Some(c) = char::from_u32(code) {
                    new_keys.push(c);
                }
            }
        }
    }
    text += &new_keys; // `:20086`
    // The Backspace machine (`Main.cs:20369-20387`) then the trim gate
    // (`:20388-20392`): the press edge OR the repeat fire, and only a
    // non-empty string trims. Both the repeat arm (`:20369`'s
    // `!imeCompositionActive`) and the press-edge term (`:20388`) are gated
    // by the IME composition snapshot. The trim parses the live line as
    // `ChatManager.ParseMessage` and drops the last snippet's whole
    // `TextOriginal` when it carries `DeleteWhole` (`:20390-20391`, the item
    // `[i:…]` / glyph `[g:…]` tags), else trims one character — the virtual
    // keyboard's SYMBOL table can type `[`, `]` and `:`, so the snippet arm
    // is reachable there (c2516).
    let fire = repeat.step_ime(keys.backspace, keys.backspace_old, ime_composition);
    if ((keys.backspace && !keys.backspace_old && !ime_composition) || fire) && !text.is_empty() {
        crate::chat::delete_last_token(&mut text);
    }
    // The consumers' `SetText` cap (`UITextBox.cs:44-49` via
    // `UISearchBar.SetContents` `:80-81` / the keyboard's `this.Text = text`
    // `UIVirtualKeyboard.cs:778-788`): trim + caret clamp.
    field.set_text(&text);
    result.text = field.text.clone();
    (result, copy_out)
}

// --- The label tables ----------------------------------------------------------

/// The three label tables (`SetKeyState`, `:562-570`) — 40 characters in the
/// source's row-major order: index `row * 10 + col`, matching the grid fill
/// `DEFAULT_KEYS[j * 10 + i]` (`:223`).
pub fn key_labels(state: KeyState) -> [char; 40] {
    let table = match state {
        KeyState::Default => DEFAULT_KEYS,
        KeyState::Shift => SHIFT_KEYS,
        KeyState::Symbol => SYMBOL_KEYS,
    };
    std::array::from_fn(|i| table.chars().nth(i).unwrap_or('\0'))
}

// --- Geometry -------------------------------------------------------------------

/// `CreateKeyboardButton` (`:655-673`): key `(x, y, width)` -> outer rect.
///
/// `Width.Pixels = 48*w + 4*(w-1)`, `Height.Pixels = 37`, `Left (52*x - 258,
/// 0.5)`, `Top.Pixels = 41*y` — resolved against the panel's **inner** rect
/// (`UIPanel.cs:32`'s 12 px padding), whose `0.5 * 516 = 258` cancels the
/// `-258` exactly. So the columns step 52 px and the rows 41 px from
/// `grid_origin` — the (0, 0) key's top-left — and the grid fills the panel
/// inner flush: the last key's right edge is `542 + 516` and the bottom row's
/// bottom edge `282 + 201`.
pub fn key_rect(grid_origin: [f32; 2], x: usize, y: usize, width: usize) -> [f32; 4] {
    let w = KEY_WIDTH * width as f32 + KEY_SPACING * (width as f32 - 1.0);
    [
        grid_origin[0] + (KEY_WIDTH + KEY_SPACING) * x as f32,
        grid_origin[1] + (KEY_HEIGHT + KEY_SPACING) * y as f32,
        w,
        KEY_HEIGHT,
    ]
}

/// Every static rect of the visible screen, resolved through `uistate::resolve`
/// exactly as the source's construction order does (`:180-425`).
///
/// `submit`/`cancel` are the pair the mode makes visible: the 37 px-tall 0.4
/// pair at the layer's bottom on the gamepad layer (`:291-326`), the 60 px-tall
/// 0.72 pair of `outerLayer2` on the desktop (`:327-390`). `panel` and
/// `grid_origin` describe `outerLayer1` — static geometry the draw only
/// replays when `show_gamepad_hints` holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// `outerLayer1`/`outerLayer2` (`:181-194`): `Width 516+8+16 = 540`,
    /// `Top 270`, `Height 266`, `HAlign 0.5`.
    pub layer: [f32; 4],
    /// The key panel (`:196-207`): `Width 1.0` of the layer, `Height 225`,
    /// bg `(23, 33, 69) * 0.7`.
    pub panel: [f32; 4],
    /// The textbox (`:210-218`): `Width 516`, `Top -50 + 270 - 10 = 210`
    /// (`+50` without hints, `:716-725`), `Height 37` clamped up to
    /// `SetText`'s `MinHeight = 32*0.78 + 12 + 12 = 48.96`
    /// (`UITextPanel.cs:133-134` over `UIPanel.cs:32`'s padding).
    pub textbox: [f32; 4],
    /// The label (`:408-425`): `Width 516`, `Top -50 - 37 - 4 + 270 = 179`
    /// (`+50`), `Height 37` (`MinHeight 32*0.75 = 24` loses).
    pub label: [f32; 4],
    /// The visible Submit rect (mode-dependent, see the struct doc).
    pub submit: [f32; 4],
    /// The visible Cancel rect.
    pub cancel: [f32; 4],
    /// The (0, 0) key's top-left — `(542, 282)`; only meaningful with hints.
    pub grid_origin: [f32; 2],
}

/// The whole layout at `screen` (the state root is the full window — the
/// `UIState`'s `GetInnerDimensions`). [`grid_visible`] picks which layer
/// `DrawSelf` keeps alive (`:684-726`): with it, `outerLayer1` and the
/// textbox/label sit at their unshifted pixel tops; without it, `outerLayer2`
/// and the `+50` shift (`:716-725`). `context` feeds the sign offset
/// `num3 = -5000 * _editingSign.ToInt()` (`UIVirtualKeyboard.cs:203`, 1.4.6.2)
/// and keeps `outerLayer1` appended for the in-game sign/chest keyboards (the
/// `Main.gameMenu` gate, `UIVirtualKeyboard.cs:759`). [`offset_down`] then
/// slides every resolved rect by `OffsetDown` (`:903-918`) — `9999` on
/// desktop in-game (`Main.cs:42921-42927`, `NPCChatPanel.cs:178-188`), which
/// puts the whole keyboard including the grid below the screen; the sign
/// context additionally parks the textbox/label by `-5000` — the sign text
/// edits in the `NPCChatPanel` dialog instead (`IngameFancyUI.Draw`'s
/// `GUIChatDraw`, `:212-215`). `sign_lines` is the sign chat panel's
/// `AmountOfLines` (`NPCChatPanel.cs:180-187`), used for the gamepad sign
/// offset (`OffsetDown = sign_lines * 30 - 85`).
pub fn layout(screen: Vec2, show_gamepad_hints: bool, context: Context) -> Layout {
    // No gamepad input in the port; one wrapped line (`AmountOfLines` is
    // never 0, `Utils.cs:876-877`).
    layout_with_widths(screen, show_gamepad_hints, context, false, 1, 0.0, 0.0)
}

/// [`layout`] with the live `UITextPanel` string widths: `SetText`
/// (`UITextPanel.cs:132-134`) sets `MinWidth = MeasureString * scale +
/// PaddingL + PaddingR` from the textbox's LIVE text (`UIVirtualKeyboard`
/// calls `_textBox.Recalculate()` every frame, `:740`, after `Main.GetInputText`
/// rewrites `Text`), so typing widens/shrinks the box frame by frame (B1).
/// `textbox_text_w`/`label_text_w` are the unscaled `MeasureString` widths.
/// `using_gamepad` is `PlayerInput.UsingGamepad` and `sign_lines` the sign
/// chat panel's `AmountOfLines` (`NPCChatPanel.cs:180-187`).
pub fn layout_with_widths(
    screen: Vec2,
    show_gamepad_hints: bool,
    context: Context,
    using_gamepad: bool,
    sign_lines: usize,
    textbox_text_w: f32,
    label_text_w: f32,
) -> Layout {
    // The visible outer layer (`:680-727`): the in-game sign/chest contexts
    // keep `outerLayer1` even without gamepad hints (the swap is menu-only).
    let grid = grid_visible(show_gamepad_hints, context);
    // `num3` (`:176`) — -5000 for the sign context, 0 otherwise.
    let sign_offset = if context.editing_sign() { -5000.0 } else { 0.0 };
    // `Top.Pixels += num2` (`UIVirtualKeyboard.cs:915`, 1.4.6.2): the
    // in-game callers drive `OffsetDown` every frame (`Main.cs:42921-42927`,
    // `NPCChatPanel.cs:178-188`) and `UpdateOffsetDown` slides the whole
    // state — children included — by it. Resolve every rect off the shifted
    // root so the desktop in-game keyboard sits 9999 px below the screen.
    // The port's `PlayerInput.UsingGamepad` is always `false` (mouse/keyboard
    // input only), independent of `show_gamepad_hints` (c22691/c22693); the
    // callers pass it explicitly so the gamepad arms stay modelled.
    let offset = offset_down(using_gamepad, context, sign_lines);
    let mut root = super::state_root::root_rect([0.0, 0.0, screen.x, screen.y]); // `UIState.cs:9-11`
    root[1] += offset;
    // `outerLayer1` == `outerLayer2` — the identical initializer (`:180-195`).
    let layer = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(270.0),      // `num2 = 270f` -> `Top.Pixels` (`:177`, `:183`)
        Style::px(540.0),      // `num4 + 8f + 16f` = 516 + 24 (`:179`, `:181`)
        Style::px(266.0),      // `:184`
        0.5,                   // `uIElement.HAlign = 0.5f` (`:185`)
        0.0,
        0.0,
        0.0,
        root[2],
        [0.0; 4],              // `uIElement.SetPadding(0f)` (`:186`)
    );
    // The key panel: `Width.Precent = 1`, `Height.Pixels = 225` (`:198-205`),
    // a child of `outerLayer1` with its own `UIPanel` padding 12.
    let layer_inner = uistate::inner(layer, [0.0; 4]);
    let panel = uistate::resolve(
        layer_inner,
        Style::px(0.0),
        Style::px(0.0),
        Style::pct(1.0),
        Style::px(225.0),
        0.0,
        0.0,
        0.0,
        0.0,
        layer_inner[2],
        [0.0; 4],
    );
    let panel_inner = uistate::inner(panel, UI_PANEL_PADDING);
    // The (0, 0) key — `Left (52*0 - 258, 0.5)`, `Top 41*0` (`:661-663`).
    let key00 = uistate::resolve(
        panel_inner,
        Style::new(-258.0, 0.5), // `Left.Pixels = 52*x - num*0.5`, `Left.Precent = 0.5`
        Style::px(0.0),
        Style::px(KEY_WIDTH),
        Style::px(KEY_HEIGHT),
        0.0,
        0.0,
        0.0,
        0.0,
        panel_inner[2],
        [0.0; 4],
    );
    let grid_origin = [key00[0], key00[1]];
    // The DrawSelf shift (`:716-725`): `+50` px on both tops when the desktop
    // layer is the live one.
    let shift = if grid { 0.0 } else { 50.0 };
    // The textbox (`:210-218`): `Top.Pixels = num5 + num2 - 10 + num3` with
    // `num5 = -50`, `num2 = 270`, `num3` the sign offset (`:176`) -> 210
    // (or -4790 while editing a sign).
    // `UITextPanel.cs:133`: `MinWidth = MeasureString*scale + 12 + 12`.
    let textbox_min_w = (textbox_text_w * TEXTBOX_SCALE + 24.0).max(24.0);
    // `UIVirtualKeyboard.cs:815-817`: every DrawSelf, HAlign is 1f (right
    // aligned) while the textbox's MinWidth-driven outer width exceeds its
    // parent's (the UIState root) inner width, else 0.5f.
    let textbox_align = if textbox_min_w > root[2] { 1.0 } else { 0.5 };
    let textbox = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(210.0 + shift + sign_offset),
        Style::px(516.0), // `num4` (`:214`)
        Style::px(37.0),  // `:217`
        textbox_align,    // `_textBox.HAlign = flag ? 1f : 0.5f` (`:815-816`)
        0.0,
        textbox_min_w,
        32.0 * TEXTBOX_SCALE + 24.0, // MinHeight (`UITextPanel.cs:134`)
        root[2],
        [0.0; 4],
    );
    // The label (`:408-425`): `Top.Pixels = num5 - 37 - 4 + num2 + num3` -> 179
    // (or -4821 while editing a sign).
    let label = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(179.0 + shift + sign_offset),
        Style::px(516.0), // `Width.Pixels = num4` (`:413`)
        Style::px(37.0),  // `:422`
        0.5,              // `HAlign = 0.5f` (`:410`)
        0.0,
        // `UIText`'s MinWidth: `MeasureString*0.75` (bare element, padding 0).
        label_text_w * LABEL_SCALE,
        32.0 * LABEL_SCALE, // MinHeight, padding 0 (`UIText` is a bare `UIElement`)
        root[2],
        [0.0; 4],
    );
    // The mode's Submit/Cancel pair (see the struct doc).
    let (submit, cancel) = if grid {
        // `_submitButton`/`_cancelButton` (`:291-326`): `Width 0.4`, `Height
        // 37`, `VAlign 1`, `HAlign 1` / default 0 — the layer's bottom corners.
        (
            uistate::resolve(
                layer_inner,
                Style::px(0.0),
                Style::px(0.0),
                Style::pct(0.4),
                Style::px(37.0),
                1.0,
                1.0,
                0.0,
                0.0,
                layer_inner[2],
                [0.0; 4],
            ),
            uistate::resolve(
                layer_inner,
                Style::px(0.0),
                Style::px(0.0),
                Style::pct(0.4),
                Style::px(37.0),
                0.0,
                1.0,
                0.0,
                0.0,
                layer_inner[2],
                [0.0; 4],
            ),
        )
    } else {
        // `_submitButton2`/`_cancelButton2` (`:327-390`): `Width 0.4`,
        // `Height 60`, `Top 50` / `114`, `HAlign 0.5`, `VAlign 0`.
        (
            uistate::resolve(
                layer_inner,
                Style::px(0.0),
                Style::px(50.0),
                Style::pct(0.4),
                Style::px(60.0),
                0.5,
                0.0,
                0.0,
                0.0,
                layer_inner[2],
                [0.0; 4],
            ),
            uistate::resolve(
                layer_inner,
                Style::px(0.0),
                Style::px(114.0),
                Style::pct(0.4),
                Style::px(60.0),
                0.5,
                0.0,
                0.0,
                0.0,
                layer_inner[2],
                [0.0; 4],
            ),
        )
    };
    Layout {
        layer,
        panel,
        textbox,
        label,
        submit,
        cancel,
        grid_origin,
    }
}

// --- Colours ---------------------------------------------------------------------

/// Key styling (`StyleKey`, `:628-652` + `SetKeyState`'s latch `:579-582`):
/// rest bg `(63, 82, 151) * 0.7` and border `_internalBorderColor * 0.7`;
/// hover bg `(73, 94, 171) * 0.85` and border
/// `_internalBorderColorSelected * 0.85` (`_internalBorderColorSelected` is
/// `Main.OurFavoriteColor`, `:70`); a latched button's bg is `(93, 114, 191)`
/// (`:581`) and hover does not repaint it (`:237-240`'s `keyState != Shift`
/// gate), though the border still follows the hover. Both colours pick through
/// `ui::hover_pair`; the latch overrides only the background.
pub fn key_colors(latched: bool, hovered: bool) -> ([u8; 4], [u8; 4]) {
    let bg = if latched {
        [93, 114, 191, 255] // `:581`
    } else {
        hover_pair(
            color::mul([63, 82, 151, 255], 0.7),  // `:632`
            color::mul([73, 94, 171, 255], 0.85), // `:639`
            hovered,
        )
    };
    let border = hover_pair(
        color::mul(INTERNAL_BORDER_COLOR, 0.7),        // `:635`
        color::mul(uistate::OUR_FAVORITE_COLOR, 0.85), // `:642`
        hovered,
    );
    (bg, border)
}

/// The shift/symbol buttons' own hover pair (`:234-249`, `:268-283`) — the
/// full `(73, 94, 171)` hover bg (no `* 0.85`) and the full
/// `_internalBorderColorSelected` border, unlike [`key_colors`]' `StyleKey`
/// maths. A latched toggle still paints `(93, 114, 191)` (`:581`).
fn toggle_colors(latched: bool, hovered: bool) -> ([u8; 4], [u8; 4]) {
    let bg = if latched {
        [93, 114, 191, 255] // `:581`
    } else {
        hover_pair(
            color::mul([63, 82, 151, 255], 0.7), // `:232`, `:266`
            [73, 94, 171, 255],                  // `:239`, `:273`
            hovered,
        )
    };
    let border = hover_pair(
        color::mul(INTERNAL_BORDER_COLOR, 0.7), // `:233`, `:267`
        uistate::OUR_FAVORITE_COLOR,            // `:236`, `:270`
        hovered,
    );
    (bg, border)
}

/// `ValidateText` (`:585-613`) + `FadedMouseOver`/`FadedMouseOut`
/// (`:1069-1080`): a valid submit draws White text over the normal pair —
/// hover bg `(73, 94, 171)` (`:593`), idle `(63, 82, 151) * 0.7` (`:597`);
/// an invalid one draws Gray over `(180, 60, 60) * 0.85` (hover, `:606`) /
/// `(150, 40, 40) * 0.85` (idle, `:610`). The border is
/// `FancyUIFatButtonMouseOver` while hovered (both FadedMouseOver calls run
/// before `ValidateText`'s bg write, `:299-308`) and Black otherwise.
/// Returns `(bg, border)`; the text colour is White iff `valid` (`:590`,
/// `:603`). Both colours pick through `ui::hover_pair`, per validity.
pub fn submit_colors(valid: bool, hovered: bool) -> ([u8; 4], [u8; 4]) {
    let bg = hover_pair(
        if valid {
            color::mul([63, 82, 151, 255], 0.7) // `:597`
        } else {
            color::mul([150, 40, 40, 255], 0.85) // `:610`
        },
        if valid {
            [73, 94, 171, 255] // `:593`
        } else {
            color::mul([180, 60, 60, 255], 0.85) // `:606`
        },
        hovered,
    );
    let border = hover_pair(
        [0, 0, 0, 255],                        // `:1079`
        uistate::FANCY_UI_FAT_BUTTON_MOUSE_OVER, // `:1073`
        hovered,
    );
    (bg, border)
}

/// `TextIsValidForSubmit` (`:615-626`) with the custom validator unset: a
/// trimmed-empty string submits iff `_allowEmpty` — but only while neither
/// editor flag holds (`!this._editingSign && !this._editingChest`), so the
/// sign (1) and chest (2) contexts are **always** valid and the text
/// context (0) falls back to `allowEmpty`.
pub fn text_valid_for(text: &str, allow_empty: bool, context: Context) -> bool {
    if text.trim().is_empty() && !context.editing_chest() && !context.editing_sign() {
        return allow_empty;
    }
    true
}

/// [`text_valid_for`] at the text context — the historical signature for the
/// character/world keyboards.
pub fn text_valid(text: &str, allow_empty: bool) -> bool {
    text_valid_for(text, allow_empty, Context::Text)
}

// --- Clicks -----------------------------------------------------------------------

/// What a click on the visible layer does (`:291-326`, `:327-390`, the grid
/// `:219-227`, the bottom row `:228`, `:263`, `:452`, `:391`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    /// A letter/symbol grid key — the character its current label shows.
    Char(char),
    /// The shift button (`:250-254`).
    Shift,
    /// The symbol button (`:284-289`).
    Symbol,
    /// The space bar (`:452-457`).
    Space,
    /// The sign context's newline key (`UI.EnterButton`, `:459-470`): sound
    /// 12 + `_textBox.Write("\n")`.
    Newline,
    /// The cancel-cache restore key (`UI.RestoreButton`, `:473-488`): sound
    /// 12 + `RestoreCanceledInput` + the bottom row rebuilds.
    Restore,
    /// The backspace key (`:391-397`).
    Backspace,
    /// Submit — reported even when the text is invalid; the *handler* re-checks
    /// [`text_valid`] (`:358-365`, `:970-978`).
    Submit,
    /// Cancel (`:319-323`, `:385-389`).
    Cancel,
    /// Nothing.
    None,
}

/// W4-g22 DOC-SWEEP — the hover-sounding element under the pointer: ONLY
/// the Submit/Cancel pair (`FadedMouseOver`, `UIVirtualKeyboard.cs:1071`
/// — 12 on the enter edge). The grid keys' `CreateKeyboardButton`
/// OnMouseOver (`:637-644`) and the shift/symbol handlers (`:234-241`,
/// `:268-275`) swap colours only — NO sound. The desktop layer's
/// `_cancelButton2` (`outerLayer2`, `:395-418`) has no `FadedMouseOver`
/// (colour-only lambdas), so Cancel sounds only when the grid layer
/// (`outerLayer1`, `_cancelButton` `:352`) is visible; Submit sounds on both
/// (`_submitButton` `:299`, `_submitButton2` `:384`). Ids: 0 Submit, 1 Cancel.
pub fn hover_element(l: &Layout, grid_visible: bool, mouse: Vec2) -> Option<u32> {
    if in_rect(mouse, l.submit) {
        return Some(0); // `:1071` via `:299`/`:384`
    }
    if grid_visible && in_rect(mouse, l.cancel) {
        return Some(1); // `:1071` via `:352` (grid layer only)
    }
    None
}

/// The bottom row's space/enter/restore widths (`BuildSpaceBarArea`,
/// `:444-489`): `flag = CanRestore()` (the sign context's
/// `_cancelCacheSign.Length > 0`, `:504-515`), `x = flag ? 4 : 5`,
/// `num = (flag && _editingSign) ? 2 : 3`. The space bar is
/// `(2, 4, _editingSign || (_editingChest && flag) ? num : 6)`; the sign
/// context adds the newline key at `(x, 4, num)` and a non-empty cancel
/// cache adds the restore key at `(6, 4, 2)`. The text context keeps the
/// historical 6-wide space bar with no extra keys. Answers
/// `(space [x, y, w], enter Option<[x, y, w]>, restore visible)`.
pub fn bottom_row(context: Context, can_restore: bool) -> ([usize; 3], Option<[usize; 3]>, bool) {
    let x = if can_restore { 4 } else { 5 };
    let num = if can_restore && context.editing_sign() { 2 } else { 3 };
    let space_w = if context.editing_sign() || (context.editing_chest() && can_restore) {
        num
    } else {
        6
    };
    let enter = context.editing_sign().then_some([x, 4, num]);
    (
        [2, 4, space_w],
        enter,
        can_restore && (context.editing_sign() || context.editing_chest()),
    )
}

/// The pointer hit-test ids of the visible layer — every key is a real
/// `UIElement` child with its own `OnLeftClick` handler
/// (`UIVirtualKeyboard.cs:251-252` `CreateKeyboardButton` +
/// `TypeText`, shift `:278-282`, backspace `:419-425`, ..., Submit/Cancel),
/// so the production `front_hit`/`front_press` path can click them (c1255).
/// Ids: 0 Submit, 1 Cancel, 2 Shift, 3 Symbol, 4 Space, 5 Newline,
/// 6 Restore, 7 Backspace, 8..47 the 40 letter keys row-major. The hover
/// SOUND census stays [`hover_element`]'s (grid keys are colour-only on
/// `OnMouseOver`, `:637-644`).
pub fn hit_element(
    l: &Layout,
    show_gamepad_hints: bool,
    mouse: Vec2,
    context: Context,
    can_restore: bool,
) -> Option<u32> {
    if grid_visible(show_gamepad_hints, context) {
        if in_rect(mouse, key_rect(l.grid_origin, 0, 4, 1)) {
            return Some(2);
        }
        if in_rect(mouse, key_rect(l.grid_origin, 1, 4, 1)) {
            return Some(3);
        }
        let (space, enter, restore) = bottom_row(context, can_restore);
        if in_rect(mouse, key_rect(l.grid_origin, space[0], space[1], space[2])) {
            return Some(4);
        }
        if let Some([ex, ey, ew]) = enter {
            if in_rect(mouse, key_rect(l.grid_origin, ex, ey, ew)) {
                return Some(5);
            }
        }
        if restore && in_rect(mouse, key_rect(l.grid_origin, 6, 4, 2)) {
            return Some(6);
        }
        if in_rect(mouse, key_rect(l.grid_origin, 8, 4, 2)) {
            return Some(7);
        }
        for row in 0..4 {
            for col in 0..10 {
                if in_rect(mouse, key_rect(l.grid_origin, col, row, 1)) {
                    return Some(8 + (row * 10 + col) as u32);
                }
            }
        }
    }
    if in_rect(mouse, l.submit) {
        return Some(0);
    }
    if in_rect(mouse, l.cancel) {
        return Some(1);
    }
    None
}

/// The layer's hit-test — the same [`key_rect`] geometry the draw replays
/// (Review Focus 2). The visible layer's buttons only: `outerLayer1`'s grid
/// and bottom row plus the small Submit/Cancel pair while [`grid_visible`]
/// holds (`:684-704`), just the big pair of `outerLayer2` otherwise
/// (`:705-726`). The in-game contexts keep `outerLayer1`, but on desktop
/// [`layout`] shifts every rect 9999 px down via [`offset_down`]
/// (`Main.cs:42921-42927`, `NPCChatPanel.cs:180-187`), so no on-screen point
/// hits a key or the Submit/Cancel pair (c2514). `can_restore` is the
/// sign/chest cancel cache's non-empty state (`CanRestore`, `:504-515`) — it
/// re-shapes the bottom row exactly as the draw does.
pub fn click_at(
    state: &KeyboardState,
    l: &Layout,
    show_gamepad_hints: bool,
    mouse: Vec2,
    context: Context,
    can_restore: bool,
) -> Click {
    if grid_visible(show_gamepad_hints, context) {
        // The bottom row first (`:228`, `:263`, `:452`, `:391`, `:459-488`).
        if in_rect(mouse, key_rect(l.grid_origin, 0, 4, 1)) {
            return Click::Shift;
        }
        if in_rect(mouse, key_rect(l.grid_origin, 1, 4, 1)) {
            return Click::Symbol;
        }
        let (space, enter, restore) = bottom_row(context, can_restore);
        if in_rect(mouse, key_rect(l.grid_origin, space[0], space[1], space[2])) {
            return Click::Space;
        }
        if let Some([ex, ey, ew]) = enter {
            if in_rect(mouse, key_rect(l.grid_origin, ex, ey, ew)) {
                return Click::Newline;
            }
        }
        if restore && in_rect(mouse, key_rect(l.grid_origin, 6, 4, 2)) {
            return Click::Restore;
        }
        if in_rect(mouse, key_rect(l.grid_origin, 8, 4, 2)) {
            return Click::Backspace;
        }
        // The 40 letter keys (`:219-227`) — labels follow the live `KeyState`.
        let labels = key_labels(state.key_state);
        for row in 0..4 {
            for col in 0..10 {
                if in_rect(mouse, key_rect(l.grid_origin, col, row, 1)) {
                    return Click::Char(labels[row * 10 + col]);
                }
            }
        }
        // The small pair at the layer's bottom (`:313`, `:326`).
        if in_rect(mouse, l.submit) {
            return Click::Submit;
        }
        if in_rect(mouse, l.cancel) {
            return Click::Cancel;
        }
        return Click::None;
    }
    // The desktop layer: only `outerLayer2`'s pair (`:366`, `:390`).
    if in_rect(mouse, l.submit) {
        return Click::Submit;
    }
    if in_rect(mouse, l.cancel) {
        return Click::Cancel;
    }
    Click::None
}

// --- Draw ---------------------------------------------------------------------------

/// `Utils.DrawBorderStringBig`'s 3x3 ring (`Utils.cs:2520-2535`), dy-major
/// like the source's nested loop.
const BIG_RING: [[f32; 2]; 9] = [
    [-1.0, -1.0],
    [0.0, -1.0],
    [1.0, -1.0],
    [-1.0, 0.0],
    [0.0, 0.0],
    [1.0, 0.0],
    [-1.0, 1.0],
    [0.0, 1.0],
    [1.0, 1.0],
];

/// `Utils.DrawBorderStringBig` (`Utils.cs:2520-2535`) through the Death font:
/// the 3x3 black ring, then the colour on top — `ui/text.rs`'s shared pass
/// loop.
fn border_string_big(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &str,
) {
    draw_border_string(
        r,
        lookups,
        BorderFont::Death,
        x,
        y,
        scale,
        &BIG_RING,
        color,
        text,
    );
}

/// `UITextPanel.DrawSelf` (`UITextPanel.cs:139-146`) + `DrawText` (`:161-169`)
/// for the keyboard's panels — bg 9-slice, border 9-slice, then the 0.4-scale
/// Death-font label at `TextDrawPosition` (`:92-108`): centred against the
/// inner width (`TextHAlign = 0.5`, `:22`) with the `10*scale^2` large-font
/// lift, over the caller's `(left, top, right, bottom)` padding (the keyboard
/// zeroes only the sides `StyleKey`/the ctors zero).
#[allow(clippy::too_many_arguments)]
fn draw_panel_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    pad: [f32; 4],
    bg: [u8; 4],
    border: [u8; 4],
    scale: f32,
    text: &str,
    text_color: [f32; 4],
) {
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, rect, color::tint(bg));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, rect, color::tint(border));
    draw_panel_label(r, lookups, rect, pad, scale, text, text_color);
}

/// The `DrawText` half of [`draw_panel_text`] — the text without the panel
/// (`UITextPanel.DrawPanel == false`, `:329`, `:369`).
fn draw_panel_label(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    pad: [f32; 4],
    scale: f32,
    text: &str,
    text_color: [f32; 4],
) {
    let inner = uistate::inner(rect, pad);
    let text_w = large_text_width(r, lookups, text);
    // `TextDrawPosition` (`UITextPanel.cs:92-108`).
    let tx = inner[0] + (inner[2] - text_w * scale) * 0.5;
    let ty = inner[1] - 10.0 * scale * scale;
    border_string_big(r, lookups, tx, ty, scale, text_color, text);
}

/// `UIImage`'s centred draw: the sheet at `ImageScale`, centred on the host
/// rect's centre (`UIImage.DrawSelf` — `position + size/2` origin,
/// `ImageScale` scale). The shift icon is `0.85` (`:255-261`), the backspace
/// icon `0.92` (`:401-406`). `None` sheet draws nothing (Review Focus 7).
fn draw_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<SheetRect>,
    rect: [f32; 4],
    image_scale: f32,
) {
    let Some(sheet) = sheet else { return };
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let w = sheet.width as f32 * image_scale;
    let h = sheet.height as f32 * image_scale;
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let uv = [
        sheet.x as f32 / aw,
        sheet.y as f32 / ah,
        (sheet.x as f32 + sheet.width as f32) / aw,
        (sheet.y as f32 + sheet.height as f32) / ah,
    ];
    r.push_ui_sprite([cx - w * 0.5, cy - h * 0.5], [w, h], uv, [1.0; 4]);
}

/// `UIVirtualKeyboard.DrawSelf`'s text tint (`UIVirtualKeyboard.cs:875-878`):
/// `byte b = (byte)((255 + Main.tileColor.R * 2) / 3); Color v = new Color(b,
/// b, b, 255); _textBox.TextColor = _label.TextColor = Color.Lerp(White, v,
/// 0.2f);`. XNA's `Color.Lerp` truncates each channel (`(int)(a + (b - a) *
/// amount)`), so the port truncates too. `tile_color` is `Main.tileColor`
/// (`ApplyColorOfTheSkiesToTiles`, `Main.cs:64891-64899`; the live frame's
/// `FrontDraw.tile_color` bytes, A08-0206). a12-s22-2: [`draw`] takes the
/// resulting `text_tint` from its caller (`app/flow.rs`), which builds it
/// from the frame's `tile_color` just before the draw (A08-0207).
pub fn text_color(tile_color: [u8; 3]) -> [f32; 4] {
    // `(255 + R*2) / 3`, the C#'s integer division, then the byte cast.
    let dim = ((255 + tile_color[0] as u32 * 2) / 3) as f32;
    // `Color.Lerp(White, (dim,dim,dim), 0.2f)` — the truncating channel lerp.
    let channel = (255.0 + (dim - 255.0) * 0.2) as u8 as f32 / 255.0;
    [channel, channel, channel, 1.0]
}

/// The whole screen in the source's draw order. The `base` children append in
/// ctor order — the textbox (`:218`), the label (`:425`), then the live layer
/// (`:427`/`:710`) — and `DrawSelf` swaps the layers on
/// `ShowGamepadHints` (`:684-726`). The caret blink rides the per-keyboard
/// `KeyboardState::frame_count` (`UITextBox._frameCount`, `UITextBox.cs:99-108`,
/// K8-22); the App frame is no longer the phase.
///
/// The textbox text, caret and label all draw in `text_tint` — `DrawSelf`'s
/// `b = (255 + Main.tileColor.R*2)/3`, `Color.Lerp(White, (b,b,b), 0.2f)`
/// (`UIVirtualKeyboard.cs:875-878`), built by [`text_color`] from the live
/// frame's `Main.tileColor` (`ApplyColorOfTheSkiesToTiles`,
/// `Main.cs:64891-64899`) and threaded in by the `app/flow.rs` caller before
/// the children draw (a12-s22-2 / A08-0206 / A08-0207).
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &mut KeyboardState,
    request: &Request,
    l: &Layout,
    show_gamepad_hints: bool,
    mouse: Vec2,
    _frame: u64,
    can_restore: bool,
    text_tint: [f32; 4],
) {
    // `UITextBox.DrawSelf` early-returns while `HideSelf` is set
    // (`UITextBox.cs:82-85`); the in-game callers pass
    // `ShouldHideText = !PlayerInput.SettingsForUI.ShowGamepadHints`
    // every frame (`Main.cs:42922` — the chest HUD pass; `NPCChatPanel.cs:182`
    // — the sign dialogue), and `UpdateOffsetDown` copies it into the textbox
    // (`UIVirtualKeyboard.cs:905`). On desktop the live text rides its own
    // surface: the chest name via `ChestUI.DrawName` (`ChestUI.cs:107-185`,
    // the `ChestUI.DrawName` arm in `app/frame/draw.rs`) and the sign text in
    // the `npc_chat` dialog (`IngameFancyUI.Draw`, `:212-215`; the
    // `KeyboardTail::SignEdit` arm). A gamepad keeps the box visible.
    // The desktop in-game whole-state shift is modelled in [`layout`]:
    // `OffsetDown = 9999` (`Main.cs:42921-42927`, `NPCChatPanel.cs:180-187`)
    // slides the key layer off-screen too, so this hide is the `HideSelf`
    // early return on top of an already off-screen box.
    if !live_text_hidden(show_gamepad_hints, request.context) {
        // `UITextBox.DrawSelf` (`UITextBox.cs:80-86`, 1.4.6.2): the live box
        // pins `_cursor = Text.Length` every drawn frame, AFTER the
        // `HideSelf` early return (`:82-85`) — a hidden box never reaches the
        // pin (c2515).
        state.pin_cursor();
        // The textbox (`UITextBox.DrawSelf`, `UITextBox.cs:80-108`): a
        // transparent panel (`:211-212`) so only the text shows, centred, with
        // the caret.
        // `UITextPanel.DrawText` (`UITextPanel.cs:149-157`): under
        // `HideContents` the drawn string is `'*'` per UTF-16 unit, while the
        // panel position still centres the unmasked `_textSize`
        // (`UITextPanel.cs:98`, `:132`).
        let shown = if state.hide_contents {
            "*".repeat(state.text.encode_utf16().count())
        } else {
            state.text.clone()
        };
        let inner = uistate::inner(l.textbox, UI_PANEL_PADDING);
        let text_w = large_text_width(r, lookups, &state.text);
        let tx = inner[0] + (inner[2] - text_w * TEXTBOX_SCALE) * 0.5;
        let ty = inner[1] - 10.0 * TEXTBOX_SCALE * TEXTBOX_SCALE;
        border_string_big(r, lookups, tx, ty, TEXTBOX_SCALE, text_tint, &shown);
        // The caret (`UITextBox.cs:96-108`): `_cursor` was just pinned to
        // `Text.Length` (`:86`), the blink is the per-textbox `_frameCount`
        // (`:99-108`), the offset `+6 - 8*scale` x and `+2*scale` y from the
        // text position. `_frameCount++` then `%= 40` (K8-22) — start at 0
        // when the keyboard opens, not the global App frame. A hidden box
        // skips the pin and the tick exactly like the `HideSelf` early return.
        // `:107` measures the shown (masked) prefix, the whole pinned string.
        if tick_caret(&mut state.frame_count) {
            let caret_w = large_text_width(r, lookups, &shown);
            border_string_big(
                r,
                lookups,
                tx + caret_w * TEXTBOX_SCALE + (6.0 - 8.0 * TEXTBOX_SCALE),
                ty + 2.0 * TEXTBOX_SCALE,
                TEXTBOX_SCALE,
                text_tint,
                "|",
            );
        }
        // The label (`UIText.DrawSelf`, `UIText.cs:137-166`): `TextOriginX 0.5`
        // centres it, the large font lifts `10*scale`, the ChatManager shadow
        // is 4 directional passes at spread 1.5 (`ChatManager.cs:200-205`,
        // `:376-383`; `_shadowColor` Black `UIText.cs:25`).
        let label_w = large_text_width(r, lookups, &request.label);
        let lx = l.label[0] + (l.label[2] - label_w * LABEL_SCALE) * 0.5;
        let ly = l.label[1] - 10.0 * LABEL_SCALE;
        draw_border_string(
            r,
            lookups,
            BorderFont::Death,
            lx,
            ly,
            LABEL_SCALE,
            &[[-1.5, 0.0], [1.5, 0.0], [0.0, -1.5], [0.0, 1.5]],
            text_tint,
            &request.label,
        );
    }

    if grid_visible(show_gamepad_hints, request.context) {
        // `outerLayer1` (`:684-704`): the panel, its keys in append order —
        // the 40 letters (`:219-227`), shift (`:262`), symbol (`:289`), space
        // (`:290`), backspace (`:407`) — then the small Submit/Cancel pair
        // (`:313`, `:326`).
        panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, color::tint(PANEL_BG));
        panel::draw_panel(
            r,
            lookups,
            lookups.ui_panel_border,
            l.panel,
            color::tint(uistate::TEXT_PANEL_BORDER),
        );
        // The letter keys: `StyleKey`'d (`:664-666` -> `:630-631` zeroes the
        // side padding; top/bottom keep the 12 px default).
        let labels = key_labels(state.key_state);
        for row in 0..4 {
            for col in 0..10 {
                let rect = key_rect(l.grid_origin, col, row, 1);
                let (bg, border) = key_colors(false, in_rect(mouse, rect));
                draw_panel_text(
                    r,
                    lookups,
                    rect,
                    [0.0, 12.0, 0.0, 12.0],
                    bg,
                    border,
                    KEY_TEXT_SCALE,
                    &labels[row * 10 + col].to_string(),
                    [1.0; 4],
                );
            }
        }
        // The shift button (`:228-262`): no text, the `VK_Shift` icon at
        // `ImageScale 0.85`, latched while `KeyState::Shift`.
        let shift_rect = key_rect(l.grid_origin, 0, 4, 1);
        let (bg, border) = toggle_colors(state.key_state == KeyState::Shift, in_rect(mouse, shift_rect));
        draw_panel_text(
            r,
            lookups,
            shift_rect,
            [0.0; 4],
            bg,
            border,
            KEY_TEXT_SCALE,
            "",
            [1.0; 4],
        );
        draw_icon(r, lookups, lookups.vk_shift, shift_rect, 0.85);
        // The symbol button (`:263-289`): the "@%" label, latched while
        // `KeyState::Symbol`.
        let symbol_rect = key_rect(l.grid_origin, 1, 4, 1);
        let (bg, border) =
            toggle_colors(state.key_state == KeyState::Symbol, in_rect(mouse, symbol_rect));
        draw_panel_text(
            r,
            lookups,
            symbol_rect,
            [0.0, 12.0, 0.0, 12.0],
            bg,
            border,
            KEY_TEXT_SCALE,
            SYMBOL_BUTTON_LABEL,
            [1.0; 4],
        );
        // The bottom row's space/enter/restore trio (`BuildSpaceBarArea`,
        // `:444-489`): the widths follow `CanRestore()` + the context.
        let (space_key, enter, restore) = bottom_row(request.context, can_restore);
        // The space bar (`:452-457`): the `UI.SpaceButton` label.
        let space_rect = key_rect(l.grid_origin, space_key[0], space_key[1], space_key[2]);
        let (bg, border) = key_colors(false, in_rect(mouse, space_rect));
        draw_panel_text(
            r,
            lookups,
            space_rect,
            [0.0, 12.0, 0.0, 12.0],
            bg,
            border,
            KEY_TEXT_SCALE,
            &space(),
            [1.0; 4],
        );
        // The sign context's newline key (`:459-470`): `UI.EnterButton`.
        if let Some([ex, ey, ew]) = enter {
            let enter_rect = key_rect(l.grid_origin, ex, ey, ew);
            let (bg, border) = key_colors(false, in_rect(mouse, enter_rect));
            draw_panel_text(
                r,
                lookups,
                enter_rect,
                [0.0, 12.0, 0.0, 12.0],
                bg,
                border,
                KEY_TEXT_SCALE,
                &enter_button(),
                [1.0; 4],
            );
        }
        // The restore key (`:473-488`): `UI.RestoreButton`, (6, 4, 2).
        if restore {
            let restore_rect = key_rect(l.grid_origin, 6, 4, 2);
            let (bg, border) = key_colors(false, in_rect(mouse, restore_rect));
            draw_panel_text(
                r,
                lookups,
                restore_rect,
                [0.0, 12.0, 0.0, 12.0],
                bg,
                border,
                KEY_TEXT_SCALE,
                &restore_button(),
                [1.0; 4],
            );
        }
        // The backspace key (`:391-407`): the `VK_Backspace` icon at
        // `ImageScale 0.92`, 2 keys wide.
        let backspace_rect = key_rect(l.grid_origin, 8, 4, 2);
        let (bg, border) = key_colors(false, in_rect(mouse, backspace_rect));
        draw_panel_text(
            r,
            lookups,
            backspace_rect,
            [0.0; 4],
            bg,
            border,
            KEY_TEXT_SCALE,
            "",
            [1.0; 4],
        );
        draw_icon(r, lookups, lookups.vk_backspace, backspace_rect, 0.92);
        // The small pair: Submit carries `ValidateText`'s colours (`:298`,
        // `:585-613`), Cancel is `StyleKey(external: true)`'d — the border
        // stays the `UIPanel` default Black (`:315`, `:634-636`'s `!external`).
        // The label is `UI.Save` for the sign/chest contexts (`:291`).
        let valid = text_valid_for(&state.text, request.allow_empty, request.context);
        let submit_label = if request.context.editing_sign() || request.context.editing_chest() {
            submit_save()
        } else {
            submit()
        };
        let (bg, border) = submit_colors(valid, in_rect(mouse, l.submit));
        draw_panel_text(
            r,
            lookups,
            l.submit,
            [0.0, 12.0, 0.0, 12.0],
            bg,
            border,
            KEY_TEXT_SCALE,
            &submit_label,
            if valid { [1.0; 4] } else { color::tint(GRAY) },
        );
        let (bg, border) = if in_rect(mouse, l.cancel) {
            ([73, 94, 171, 255], uistate::FANCY_UI_FAT_BUTTON_MOUSE_OVER) // `:1072-1073`
        } else {
            (color::mul([63, 82, 151, 255], 0.7), [0, 0, 0, 255]) // `:1078-1079`
        };
        draw_panel_text(
            r,
            lookups,
            l.cancel,
            [0.0, 12.0, 0.0, 12.0],
            bg,
            border,
            KEY_TEXT_SCALE,
            &cancel(),
            [1.0; 4],
        );
    } else {
        // `outerLayer2` (`:705-726`): the 0.72 pair only — `DrawPanel` is
        // false (`:329`, `:369`), so they are text: Silver at 0.72, White at
        // 0.85 while hovered (`:334-343`, `:370-379`). The submit label is
        // `UI.Save` for the sign/chest contexts (`:327`).
        let submit_label = if request.context.editing_chest() || request.context.editing_sign() {
            submit_save()
        } else {
            submit()
        };
        let submit_hover = in_rect(mouse, l.submit);
        draw_panel_label(
            r,
            lookups,
            l.submit,
            [0.0, 12.0, 0.0, 12.0],
            if submit_hover { SUBMIT2_HOVER_SCALE } else { SUBMIT2_SCALE },
            &submit_label,
            if submit_hover { [1.0; 4] } else { color::tint(SILVER) },
        );
        let cancel_hover = in_rect(mouse, l.cancel);
        draw_panel_label(
            r,
            lookups,
            l.cancel,
            [0.0, 12.0, 0.0, 12.0],
            if cancel_hover { SUBMIT2_HOVER_SCALE } else { SUBMIT2_SCALE },
            &cancel(),
            if cancel_hover { [1.0; 4] } else { color::tint(SILVER) },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values hand-derived from the C# (`UIVirtualKeyboard.cs:159-746`,
    // `UITextPanel.cs:92-134`, `UIPanel.cs:18-32`, `Utils.cs:2520-2535`,
    // `UITextBox.cs:57-108`, `ChatManager.cs:200-205,376-383`) — never from
    // this code.

    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);

    /// W4-g22 DOC-SWEEP witness — the keyboard's hover census: ONLY the
    /// Submit/Cancel pair sounds (`FadedMouseOver`, `:1071`); the grid
    /// keys and the textbox are colour-only (`:637-644`, `:234-241`).
    #[test]
    fn doc_sweep_only_submit_cancel_hover_sounds() {
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        for grid in [false, true] {
            let l = layout(SCREEN, grid, Context::Text);
            assert_eq!(hover_element(&l, grid, centre(l.submit)), Some(0));
            // Desktop cancel (`_cancelButton2`, `:395-418`) has no
            // FadedMouseOver; only the grid `_cancelButton` (`:352`) sounds.
            assert_eq!(
                hover_element(&l, grid, centre(l.cancel)),
                if grid { Some(1) } else { None }
            );
            assert_eq!(hover_element(&l, grid, centre(l.textbox)), None);
            assert_eq!(hover_element(&l, grid, centre(key_rect(l.grid_origin, 0, 0, 1))), None);
            assert_eq!(hover_element(&l, grid, centre(key_rect(l.grid_origin, 0, 4, 1))), None);
            assert_eq!(hover_element(&l, grid, Vec2::new(10.0, 10.0)), None);
        }
    }

    #[test]
    fn layout_matches_the_source_table_at_1600x900() {
        // The desktop layer (`show_gamepad_hints == false`) — the screen the
        // port always shows (Review Focus 6).
        let l = layout(SCREEN, false, Context::Text);
        // outerLayer: Width 516+8+16 = 540, Top 270, Height 266, HAlign .5
        // (`:181-185`) -> x = 800 - 270 = 530.
        assert_eq!(l.layer, [530.0, 270.0, 540.0, 266.0]);
        // The panel: Width 1.0 of the zero-padded layer, Height 225 (`:196-207`).
        assert_eq!(l.panel, [530.0, 270.0, 540.0, 225.0]);
        // The textbox: Top -50+270-10 = 210, +50 on the desktop layer
        // (`:716-725`) -> 260; the Height 37 clamps up to SetText's
        // MinHeight = 32*0.78 + 12 + 12 = 48.96 (`UITextPanel.cs:133-134`).
        assert_eq!(l.textbox, [542.0, 260.0, 516.0, 48.96]);
        // The label: Top -50-37-4+270 = 179, +50 -> 229; MinHeight 24 loses
        // to the 37 (`:408-425`).
        assert_eq!(l.label, [542.0, 229.0, 516.0, 37.0]);
        // The 0.72 pair of outerLayer2: W 0.4*540 = 216, Top 50/114, HAlign .5
        // (`:327-344`, `:367-390`).
        assert_eq!(l.submit, [692.0, 320.0, 216.0, 60.0]);
        assert_eq!(l.cancel, [692.0, 384.0, 216.0, 60.0]);
        // The grid origin: the (0,0) key over the panel inner (padding 12) —
        // `Left (-258, 0.5)` cancels against `0.5*516` -> panel x + 12 = 542;
        // `Top 41*0` -> panel y + 12 = 282 (`:661-663`, `UIPanel.cs:32`).
        assert_eq!(l.grid_origin, [542.0, 282.0]);

        // The gamepad layer (`show_gamepad_hints == true`): the tops lose the
        // +50 and the small 37-tall pair sits at the layer's bottom
        // (`:291-326`).
        let g = layout(SCREEN, true, Context::Text);
        assert_eq!(g.textbox, [542.0, 210.0, 516.0, 48.96]);
        assert_eq!(g.label, [542.0, 179.0, 516.0, 37.0]);
        // Submit: W 216, H 37, HAlign 1 + VAlign 1 of the 540x266 layer
        // -> (530 + 540 - 216, 270 + 266 - 37).
        assert_eq!(g.submit, [854.0, 499.0, 216.0, 37.0]);
        assert_eq!(g.cancel, [530.0, 499.0, 216.0, 37.0]);
        // The grid geometry is mode-independent.
        assert_eq!(g.grid_origin, l.grid_origin);
        assert_eq!(g.panel, l.panel);
    }

    #[test]
    fn key_rect_matches_the_create_keyboard_button_oracle() {
        let origin = [542.0, 282.0];
        // `Width 48*w + 4*(w-1)`, `Height 37`, `Left 52*x - 258 (+0.5*516)`,
        // `Top 41*y` (`:655-673`).
        assert_eq!(key_rect(origin, 0, 0, 1), [542.0, 282.0, 48.0, 37.0]);
        assert_eq!(key_rect(origin, 9, 3, 1), [1010.0, 405.0, 48.0, 37.0]);
        // The grid fills the panel inner flush: the last key's right edge is
        // 542 + 516, the bottom row's bottom edge 282 + 201.
        assert_eq!(key_rect(origin, 9, 0, 1)[0] + 48.0, 542.0 + 516.0);
        assert_eq!(key_rect(origin, 0, 4, 1)[1] + 37.0, 282.0 + 201.0);
        // The bottom row: shift (0,4), symbol (1,4), space (2,4,6), backspace
        // (8,4,2) (`:228`, `:263`, `:452`, `:391`).
        assert_eq!(key_rect(origin, 0, 4, 1), [542.0, 446.0, 48.0, 37.0]);
        assert_eq!(key_rect(origin, 1, 4, 1), [594.0, 446.0, 48.0, 37.0]);
        assert_eq!(key_rect(origin, 2, 4, 6), [646.0, 446.0, 308.0, 37.0]);
        assert_eq!(key_rect(origin, 8, 4, 2), [958.0, 446.0, 100.0, 37.0]);
    }

    #[test]
    fn key_labels_match_the_set_key_state_tables() {
        // `SetKeyState`'s three strings (`:562-570`), read row-major like the
        // grid fill `DEFAULT_KEYS[j * 10 + i]` (`:223`).
        let d = key_labels(KeyState::Default);
        assert_eq!(&d[0..10], &['1', '2', '3', '4', '5', '6', '7', '8', '9', '0']);
        assert_eq!(d[10], 'q');
        assert_eq!(d[19], 'p');
        assert_eq!(d[20], 'a');
        assert_eq!(d[29], '\'');
        assert_eq!(d[30], 'z');
        assert_eq!(d[39], '?');
        // Shift is the uppercase twin (`:34`).
        let s = key_labels(KeyState::Shift);
        assert_eq!(&s[0..10], &['1', '2', '3', '4', '5', '6', '7', '8', '9', '0']);
        assert_eq!(s[10], 'Q');
        assert_eq!(s[39], '?');
        // Symbol band 1 is `!@#$%^&*()` (`:36`).
        let y = key_labels(KeyState::Symbol);
        assert_eq!(&y[10..20], &['!', '@', '#', '$', '%', '^', '&', '*', '(', ')']);
        assert_eq!(&y[20..30], &['-', '_', '+', '=', '/', '\\', '{', '}', '[', ']']);
        assert_eq!(y[39], '¥');
    }

    #[test]
    fn key_colors_recompute_through_the_xna_byte_maths() {
        // Rest: `(63,82,151)*0.7` / `(89,116,213)*0.7` (`:632`, `:635`).
        assert_eq!(
            key_colors(false, false),
            (color::mul([63, 82, 151, 255], 0.7), color::mul([89, 116, 213, 255], 0.7))
        );
        assert_eq!(key_colors(false, false).0, [44, 57, 105, 178]);
        assert_eq!(key_colors(false, false).1, [62, 81, 149, 178]);
        // Hover: `(73,94,171)*0.85` / `OurFavoriteColor*0.85` (`:639`, `:642`).
        assert_eq!(
            key_colors(false, true),
            (color::mul([73, 94, 171, 255], 0.85), color::mul([255, 231, 69, 255], 0.85))
        );
        assert_eq!(key_colors(false, true).0, [62, 79, 145, 216]);
        assert_eq!(key_colors(false, true).1, [216, 196, 58, 216]);
        // Latched: `(93,114,191)` wins over the hover repaint (`:581`,
        // `:237-240`); the border still follows the hover (`:642`).
        assert_eq!(key_colors(true, false).0, [93, 114, 191, 255]);
        assert_eq!(key_colors(true, true).0, [93, 114, 191, 255]);
        // The toggle buttons' own pair: the full `(73,94,171)` hover and the
        // full `_internalBorderColorSelected` border (`:239`, `:236`).
        assert_eq!(toggle_colors(false, true), ([73, 94, 171, 255], [255, 231, 69, 255]));
        assert_eq!(toggle_colors(true, true).0, [93, 114, 191, 255]);
        assert_eq!(toggle_colors(false, false).0, [44, 57, 105, 178]);
    }

    #[test]
    fn submit_colors_match_validate_text() {
        // Valid: White text over the normal pair (`:590-598`).
        assert_eq!(submit_colors(true, false).0, [44, 57, 105, 178]);
        assert_eq!(submit_colors(true, false).1, [0, 0, 0, 255]);
        assert_eq!(submit_colors(true, true).0, [73, 94, 171, 255]);
        assert_eq!(submit_colors(true, true).1, [255, 231, 69, 255]);
        // Invalid: Gray text over the red pair (`:603-611`); the border stays
        // the FadedMouseOver pair while hovered (`:299-308`).
        assert_eq!(submit_colors(false, false).0, color::mul([150, 40, 40, 255], 0.85));
        assert_eq!(submit_colors(false, false).0, [127, 34, 34, 216]);
        assert_eq!(submit_colors(false, true).0, color::mul([180, 60, 60, 255], 0.85));
        assert_eq!(submit_colors(false, true).0, [153, 51, 51, 216]);
        assert_eq!(submit_colors(false, true).1, [255, 231, 69, 255]);
    }

    #[test]
    fn text_valid_follows_the_trim_rule() {
        // `TextIsValidForSubmit` (`UIVirtualKeyboard.cs:692-703`): the trimmed
        // length decides.
        assert!(!text_valid("", false));
        assert!(!text_valid("   ", false));
        assert!(text_valid("a", false));
        assert!(text_valid("", true));
        assert!(text_valid("  ", true));
    }

    #[test]
    fn text_valid_for_always_validates_the_chest_context() {
        // `UIVirtualKeyboard.cs:692-703` — the empty rule is gated on
        // `!_editingSign && !_editingChest`, so both in-game contexts (Sign 1,
        // Chest 2) submit every text; the text context (0) keeps the
        // `allowEmpty` fallback.
        assert!(text_valid_for("", false, Context::Chest));
        assert!(text_valid_for("   ", false, Context::Chest));
        assert!(text_valid_for("Chest", false, Context::Chest));
        assert!(!text_valid_for("", false, Context::Text));
        assert!(text_valid_for("a", false, Context::Text));
        // Both in-game contexts are always-valid arms (`Context::Sign` is
        // covered by `sign_context_is_always_valid_for_submit`).
        assert!(text_valid_for("", false, Context::Sign));
        assert!(Context::Sign.editing_sign());
        assert!(!Context::Text.editing_sign());
        assert!(!Context::Text.editing_chest());
        assert!(Context::Chest.editing_chest());
    }

    #[test]
    fn new_state_seeds_shift_on_empty_text() {
        // `:429-433` — empty starting text seeds `KeyState.Shift`.
        let seeded = KeyboardState::new(&Request {
            label: enter_character_name(),
            initial: String::new(),
            allow_empty: true,
            max_length: 20,
            context: Context::Text,
        });
        assert_eq!(seeded.key_state, KeyState::Shift);
        assert_eq!(seeded.text, "");
        // A non-empty start stays Default.
        let named = KeyboardState::new(&Request {
            label: enter_world_name(),
            initial: "World 1".into(),
            allow_empty: true,
            max_length: 27,
            context: Context::Text,
        });
        assert_eq!(named.key_state, KeyState::Default);
        assert_eq!(named.text, "World 1");
        // The initial trims to the max length (`UITextBox.cs:64-68`).
        let capped = KeyboardState::new(&Request {
            label: String::new(),
            initial: "0123456789".into(),
            allow_empty: false,
            max_length: 4,
            context: Context::Text,
        });
        assert_eq!(capped.text, "0123");
    }

    #[test]
    fn type_char_unlatches_the_seeded_shift_after_the_first_char() {
        // `TypeText` (`:526-532`): the first character lands, then the seeded
        // Shift drops; later characters keep it down.
        let mut state = KeyboardState::new(&Request {
            label: String::new(),
            initial: String::new(),
            allow_empty: true,
            max_length: 20,
            context: Context::Text,
        });
        type_char(&mut state, 'h');
        assert_eq!(state.text, "h");
        assert_eq!(state.key_state, KeyState::Default);
        type_char(&mut state, 'i');
        assert_eq!(state.text, "hi");
        assert_eq!(state.key_state, KeyState::Default);
        // `backspace` pops (`:392-397`) and never re-latches.
        state.backspace();
        assert_eq!(state.text, "h");
        assert_eq!(state.key_state, KeyState::Default);
        // Empty is a no-op (`UITextBox.cs:76-81`).
        state.backspace();
        state.backspace();
        assert_eq!(state.text, "");
    }

    #[test]
    fn write_str_never_unlatches_and_caps_the_length() {
        // The `PressSpace`/`Main.GetInputText` path (`:491-502`, `:778-788`)
        // writes without touching `KeyState`.
        let mut state = KeyboardState::new(&Request {
            label: String::new(),
            initial: String::new(),
            allow_empty: true,
            max_length: 8,
            context: Context::Text,
        });
        assert_eq!(state.key_state, KeyState::Shift);
        write_str(&mut state, "ab");
        assert_eq!(state.text, "ab");
        assert_eq!(state.key_state, KeyState::Shift, "the physical path keeps Shift");
        // `SetTextMaxLength` caps (`UITextBox.cs:64-68`) — and the space the
        // cap swallows stays swallowed (`:491-502` writes through the same
        // `SetText`).
        write_str(&mut state, "cdefghij");
        assert_eq!(state.text, "abcdefgh");
        write_str(&mut state, " ");
        assert_eq!(state.text, "abcdefgh");
    }

    /// c2515 (a04-146) — `UITextBox.Write` (`UITextBox.cs:38-42`, 1.4.6.2):
    /// `SetText(Text.Insert(_cursor, text))` then `_cursor += text.Length`.
    /// `_cursor = Text.Length` only happens in `DrawSelf` (`:86`), which
    /// early-returns while `HideSelf` (`:82-85`), so the caret can sit
    /// anywhere (the C# ctor's `SetText` leaves 0, `:48`; a hidden box never
    /// pins). `write_str` inserts at the tracked UTF-16 caret instead of
    /// always appending.
    #[test]
    fn write_str_inserts_at_the_cursor_like_uit_textbox_write() {
        let req = |initial: &str, max_length| Request {
            label: String::new(),
            initial: initial.into(),
            allow_empty: true,
            max_length,
            context: Context::Text,
        };
        // Seeded at the trimmed end (the first drawn frame's pin; the eager
        // end-seed in `new` is a documented port deviation, docs/ANALYSIS.md): appends.
        let mut s = KeyboardState::new(&req("ac", 20));
        assert_eq!(s.cursor, 2);
        // An unpinned / moved caret inserts in the middle.
        s.cursor = 1;
        write_str(&mut s, "b");
        assert_eq!(s.text, "abc");
        assert_eq!(s.cursor, 2, "`_cursor += text.Length` (`:41`)");
        // Caret 0 (the C# ctor's `_cursor = 0`, `:11`/`:48` — the hidden box
        // never pins): insert at the front.
        s.cursor = 0;
        write_str(&mut s, "X");
        assert_eq!(s.text, "Xabc");
        assert_eq!(s.cursor, 1);
        // Write past the cap: the insert is trimmed by `SetText` (`:46-48`),
        // then `_cursor += text.Length` steps past the clamp (`:41`).
        let mut full = KeyboardState::new(&req("abcd", 4));
        write_str(&mut full, "XY");
        assert_eq!(full.text, "abcd");
        assert_eq!(full.cursor, 6, "clamp to 4 then += 2");
        // The next insert clamps the out-of-range caret to the end
        // defensively — a deliberate port deviation: C# `string.Insert(6, ..)`
        // throws `ArgumentOutOfRangeException` (docs/ANALYSIS.md); the trim
        // still holds.
        write_str(&mut full, "z");
        assert_eq!(full.text, "abcd");
        assert_eq!(full.cursor, 5);
        // UTF-16 units: an astral char costs two, and a caret between its
        // halves inserts at the raw index like C# `string.Insert`; the two
        // lone halves rejoin lossily as U+FFFD (docs/ANALYSIS.md deviation).
        let mut emoji = KeyboardState::new(&req("😀", 4));
        assert_eq!(emoji.cursor, 2);
        emoji.cursor = 1;
        write_str(&mut emoji, "x");
        assert_eq!(emoji.text, "\u{FFFD}x\u{FFFD}");
        assert_eq!(emoji.cursor, 2);
    }

    /// c2515 — the caret model around `write_str`: `KeyboardState::new`
    /// eagerly seeds the trimmed UTF-16 end (the state the box reaches on the
    /// first visible `DrawSelf` pin, `UITextBox.cs:86`; the eager seed is a
    /// documented port deviation, docs/ANALYSIS.md, since the C# ctor leaves
    /// `_cursor` at 0), [`KeyboardState::pin_cursor`] is that pin, `SetText`
    /// clamps (`:48`) and `Backspace` is a no-op at caret 0 (`:56-62`).
    #[test]
    fn keyboard_state_cursor_pin_clamp_and_backspace() {
        let req = |initial: &str, max_length| Request {
            label: String::new(),
            initial: initial.into(),
            allow_empty: true,
            max_length,
            context: Context::Text,
        };
        // `new` seeds the trimmed end in UTF-16 units (an astral char = 2) —
        // the eager-seed deviation, docs/ANALYSIS.md.
        let mut s = KeyboardState::new(&req("a😀", 20));
        assert_eq!(s.cursor, 3);
        s.cursor = 0;
        s.pin_cursor();
        assert_eq!(s.cursor, 3, "`_cursor = Text.Length` (`UITextBox.cs:86`)");
        // `SetText` clamps to Text.Length, never grows (`:48`).
        s.set_text("ab");
        assert_eq!(s.cursor, 2);
        s.set_text("abcdef");
        assert_eq!(s.cursor, 2, "min(len, cursor) keeps the smaller");
        // `Backspace` is a no-op at caret 0 (`:58`) and trims the tail after.
        s.cursor = 0;
        s.set_text("ab");
        s.cursor = 0;
        s.backspace();
        assert_eq!(s.text, "ab", "caret 0 is a no-op");
        s.pin_cursor();
        s.backspace();
        assert_eq!(s.text, "a");
        assert_eq!(s.cursor, 1);
        // `Main.GetInputText` + `Text = text` (`UIVirtualKeyboard.cs:859`)
        // lands through `SetText`, which only clamps the caret
        // (`UITextBox.cs:48`); the pin to `Text.Length` (`:86`) is the next
        // drawn `DrawSelf`'s job, so the edit pass leaves the caret at the
        // clamped old position and an on-screen `Write` before that draw
        // inserts there (c22701).
        let mut typed = KeyboardState::new(&req("ab", 20));
        let keys = InputKeys { typed: vec!['c' as u32], ..Default::default() };
        let (res, _) = typed.get_input_text(&keys, "", false);
        assert_eq!(res.text, "abc");
        assert_eq!(typed.cursor, 2, "SetText clamps only; the draw pins");
        write_str(&mut typed, "d");
        assert_eq!(typed.text, "abdc", "`Text.Insert(_cursor, text)` at the clamped caret");
        assert_eq!(typed.cursor, 3);
        typed.pin_cursor();
        assert_eq!(typed.cursor, 4, "the next drawn box pins to `Text.Length`");
    }

    #[test]
    fn toggle_key_state_cycles_default_shift_symbol() {
        // `CycleSymbols` (`:933-950`).
        let mut state = KeyboardState::new(&Request {
            label: String::new(),
            initial: "x".into(),
            allow_empty: false,
            max_length: 20,
            context: Context::Text,
        });
        assert_eq!(state.key_state, KeyState::Default);
        state.toggle_key_state();
        assert_eq!(state.key_state, KeyState::Shift);
        state.toggle_key_state();
        assert_eq!(state.key_state, KeyState::Symbol);
        state.toggle_key_state();
        assert_eq!(state.key_state, KeyState::Default);
        // `set_key_state` is the direct route (`SetKeyState`, `:535-583`).
        state.set_key_state(KeyState::Symbol);
        assert_eq!(state.key_state, KeyState::Symbol);
    }

    #[test]
    fn click_at_maps_every_visible_key_centre() {
        let l = layout(SCREEN, true, Context::Text);
        let mut state = KeyboardState::new(&Request {
            label: String::new(),
            initial: String::new(),
            allow_empty: true,
            max_length: 20,
            context: Context::Text,
        });
        let centre = |rect: [f32; 4]| Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        // The grid's corners and a middle key (`:219-227`) — the letters read
        // the live `KeyState`, so pin Default first.
        state.set_key_state(KeyState::Default);
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 0, 0, 1)), Context::Text, false),
            Click::Char('1')
        );
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 9, 3, 1)), Context::Text, false),
            Click::Char('?')
        );
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 4, 2, 1)), Context::Text, false),
            Click::Char('g')
        );
        // The labels follow the live `KeyState` (`:574-577`).
        state.set_key_state(KeyState::Shift);
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 0, 1, 1)), Context::Text, false),
            Click::Char('Q')
        );
        state.set_key_state(KeyState::Symbol);
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 3, 1, 1)), Context::Text, false),
            Click::Char('$')
        );
        state.set_key_state(KeyState::Default);
        // The bottom row (`:228`, `:263`, `:452`, `:391`).
        assert_eq!(click_at(&state, &l, true, centre(key_rect(l.grid_origin, 0, 4, 1)), Context::Text, false), Click::Shift);
        assert_eq!(click_at(&state, &l, true, centre(key_rect(l.grid_origin, 1, 4, 1)), Context::Text, false), Click::Symbol);
        assert_eq!(click_at(&state, &l, true, centre(key_rect(l.grid_origin, 2, 4, 6)), Context::Text, false), Click::Space);
        assert_eq!(click_at(&state, &l, true, centre(key_rect(l.grid_origin, 8, 4, 2)), Context::Text, false), Click::Backspace);
        // The small pair (`:313`, `:326`) — Submit reports even when invalid;
        // the handler re-checks (`:358-365`).
        assert_eq!(click_at(&state, &l, true, centre(l.submit), Context::Text, false), Click::Submit);
        assert_eq!(click_at(&state, &l, true, centre(l.cancel), Context::Text, false), Click::Cancel);
        assert_eq!(click_at(&state, &l, true, Vec2::new(100.0, 100.0), Context::Text, false), Click::None);

        // The desktop layer: only the big pair answers (`:366`, `:390`); the
        // hidden grid is dead.
        let d = layout(SCREEN, false, Context::Text);
        assert_eq!(click_at(&state, &d, false, centre(key_rect(d.grid_origin, 0, 0, 1)), Context::Text, false), Click::None);
        assert_eq!(click_at(&state, &d, false, centre(d.submit), Context::Text, false), Click::Submit);
        assert_eq!(click_at(&state, &d, false, centre(d.cancel), Context::Text, false), Click::Cancel);
        assert_eq!(click_at(&state, &d, false, Vec2::new(100.0, 100.0), Context::Text, false), Click::None);
    }

    // --- Text-entry bindings (W4-c25) — hand-derived from `UITextBox.cs`,
    // `Main.cs:20290-20397`, `Utils.cs:2839-2855`, ReLogic `Clipboard.cs:21-32`.

    #[test]
    fn text_field_ctor_trims_and_pins_the_caret() {
        // `UITextBox.cs:44-49` — the ctor's SetText trims to `_maxLength`; the
        // caret starts at the (trimmed) end, the live `_cursor = Text.Length`
        // pin (`:86`) the per-pass field rebuild relies on (the C# ctor's own
        // SetText leaves the transient 0, `:48`).
        let f = TextField::new("0123456789", 4);
        assert_eq!(f.text, "0123");
        assert_eq!(f.cursor, 4);
        let e = TextField::new("", 20);
        assert_eq!(e.cursor, 0);
        assert_eq!(e.max_length, 20); // `_maxLength = 20` (`:15`)
    }

    #[test]
    fn text_field_write_inserts_at_the_caret_and_caps() {
        // `Write` (`:38-42`): SetText(Insert(_cursor)) trims, then caret += len.
        let mut f = TextField::new("ac", 20);
        f.cursor_left(); // caret 1
        f.write("b");
        assert_eq!(f.text, "abc");
        assert_eq!(f.cursor, 2);
        // The cap swallows the overflow AFTER the insert (`:40` then `:46`).
        let mut g = TextField::new("abcd", 4);
        g.cursor = 0;
        g.write("XY");
        assert_eq!(g.text, "XYab");
        assert_eq!(g.cursor, 2); // SetText's clamp (0) then `+= 2` (`:41`)
        // A write at the end of a full box is fully swallowed by the text,
        // but the caret still advances past the clamp (`:41`).
        let mut h = TextField::new("abcd", 4);
        h.write("z");
        assert_eq!(h.text, "abcd");
        assert_eq!(h.cursor, 5);
    }

    #[test]
    fn text_field_backspace_and_cursor_edges() {
        // `Backspace` (`:56-62`): caret 0 is a no-op; else trim the tail and
        // clamp the caret. `CursorLeft`/`Right` (`:64-78`) clamp at 0/len.
        let mut f = TextField::new("abc", 20);
        f.cursor_left();
        f.cursor_left();
        f.cursor_left();
        f.cursor_left(); // clamped at 0
        assert_eq!(f.cursor, 0);
        f.backspace(); // no-op at caret 0
        assert_eq!(f.text, "abc");
        f.cursor_right();
        f.backspace();
        assert_eq!(f.text, "ab");
        assert_eq!(f.cursor, 1);
        f.cursor_right();
        f.cursor_right(); // clamped at len
        assert_eq!(f.cursor, 2);
        f.backspace();
        f.backspace();
        f.backspace(); // empty is a no-op
        assert_eq!(f.text, "");
        assert_eq!(f.cursor, 0);
    }

    #[test]
    fn set_max_length_stores_without_retrimming() {
        // `SetTextMaxLength` (`UITextBox.cs:51-54`) only stores the cap; the
        // next SetText/Write enforces it (the C# setter does not re-trim).
        let mut f = TextField::new("abcdef", 20);
        f.set_max_length(3);
        assert_eq!(f.text, "abcdef", "the setter itself does not trim");
        f.set_text(&f.text.clone());
        assert_eq!(f.text, "abc");
        assert_eq!(f.cursor, 3);
    }

    #[test]
    fn trim_helpers_match_utils() {
        // `Utils.TrimUserString` (`Utils.cs:3002-3013`, 1.4.6.2) /
        // `TrimLastCharacter` (`:3015-3018`): `TrimUserString(s, s.Length - 1)`
        // in UTF-16 units — an emoji costs two (`s[length-1]` high surrogate
        // backs off, `:3008-3011`).
        assert_eq!(trim_user_string("abc", 5), "abc");
        assert_eq!(trim_user_string("abc", 2), "ab");
        assert_eq!(trim_user_string("abc", 0), "");
        assert_eq!(trim_last_character("abc"), "ab");
        assert_eq!(trim_last_character("a😀"), "a");
        // c2517 (a04-148): for `s == ""` C# computes `TrimUserString("", -1)`
        // -> `s.Substring(0, -1)` (`Utils.cs:3012`) and throws
        // `ArgumentOutOfRangeException`. Every C# caller guards the empty
        // input (`Main.cs:20388`'s `text.Length > 0`, `UITextBox.cs:58`'s
        // `_cursor != 0`). The Rust helper keeps the saturating defensive
        // no-op (`search_bar::trim_last_character`), so only non-empty inputs
        // are pinned here (documented divergence).
    }

    /// `Utils.TrimUserString` counts **UTF-16 code units** (`string.Length`),
    /// and backs off a split surrogate pair (`:2843-2848`). `KeyboardState`
    /// used to count Rust `char` scalars (K8-23).
    #[test]
    fn keyboard_state_caps_by_utf16_code_units() {
        let req = |initial: &str, max_length| Request {
            label: String::new(),
            initial: initial.into(),
            allow_empty: true,
            max_length,
            context: Context::Text,
        };
        // Two astral chars = 4 UTF-16 units. A 3-unit cap must drop the
        // second pair whole (never leave a dangling high surrogate).
        let mut state = KeyboardState::new(&req("😀😀", 3));
        assert_eq!(state.text, "😀");
        assert_eq!(state.text.encode_utf16().count(), 2);
        // A 4-unit cap keeps both.
        let state = KeyboardState::new(&req("😀😀", 4));
        assert_eq!(state.text, "😀😀");
        // `write_str` re-trims after appending (`SetText`, `UITextBox.cs:64-68`).
        let mut state = KeyboardState::new(&req("😀", 3));
        write_str(&mut state, "😀");
        assert_eq!(state.text, "😀");
        // 21 BMP chars cap at 20 (one unit each).
        let state = KeyboardState::new(&req(&"a".repeat(21), 20));
        assert_eq!(state.text.chars().count(), 20);
    }

    /// `UITextBox._frameCount` (`UITextBox.cs:99-108`): a per-textbox ticker
    /// that starts at 0 on open and wraps at 40, not the global App frame
    /// (K8-22). After `++` and `%= 40`, the caret draws for 0..=20 and hides
    /// for 21..=39.
    #[test]
    fn the_caret_ticker_starts_at_zero_and_wraps_at_forty() {
        let mut n = 0u32;
        assert!(tick_caret(&mut n), "first draw: 1");
        assert_eq!(n, 1);
        for _ in 0..19 {
            assert!(tick_caret(&mut n), "1..=20 visible");
        }
        assert_eq!(n, 20);
        assert!(!tick_caret(&mut n), "21 hidden");
        for _ in 21..39 {
            assert!(!tick_caret(&mut n), "22..=39 hidden");
        }
        assert_eq!(n, 39);
        assert!(tick_caret(&mut n), "39 -> 40 %= 40 -> 0, visible");
        assert_eq!(n, 0);
        // A fresh keyboard state lives at 0 until the first drawn frame.
        let req = Request {
            label: String::new(),
            initial: "x".into(),
            allow_empty: true,
            max_length: 20,
            context: Context::Text,
        };
        assert_eq!(KeyboardState::new(&req).frame_count, 0);
    }

    #[test]
    fn sanitize_clipboard_filters_control_chars() {
        // `Clipboard.SanitizeClipboardText` (`Clipboard.cs:21-32`): >= ' '
        // except DEL; '\n' only with allowNewLine.
        assert_eq!(sanitize_clipboard_text("a\tb\nc\u{7f}d", false), "abcd");
        assert_eq!(sanitize_clipboard_text("a\tb\nc\u{7f}d", true), "ab\ncd");
        assert_eq!(sanitize_clipboard_text("\r\n", true), "\n");
    }

    #[test]
    fn backspace_repeat_matches_the_rate_machine() {
        // `Main.cs:20369-20387`, statics seeded 0/0 (`:1949-1951`).
        let mut r = BackspaceRepeat::default();
        // The press frame resets 7/15 and does not fire the repeat bit (the
        // press edge is the caller's OR arm).
        assert!(!r.step(true, false));
        // 15 held frames drain the counter without firing.
        for _ in 0..15 {
            assert!(!r.step(true, true));
        }
        // Frame 16 of the hold: count hit 0 -> fire, reload round(7-0.05*16)
        // = round(6.2) = 6, then decrement to 5.
        assert!(r.step(true, true));
        for _ in 0..5 {
            assert!(!r.step(true, true));
        }
        assert!(r.step(true, true)); // the next reload fires 6 frames later
        // Release resets 7/15 (`:20385-20386`).
        assert!(!r.step(false, true));
        assert!(!r.step(true, false));
        for _ in 0..15 {
            assert!(!r.step(true, true));
        }
        assert!(r.step(true, true));
        // Banker's rounding (`Math.Round` default ToEven).
        assert_eq!(round_to_even(6.5), 6);
        assert_eq!(round_to_even(7.5), 8);
        assert_eq!(round_to_even(6.2), 6);
    }

    #[test]
    fn get_input_text_types_and_flags() {
        // The typed queue (`Main.cs:20347-20363`): >= 32 && != 127 appends,
        // 13/27 set the flags, controls are dropped.
        let mut f = TextField::new("ab", 20);
        let mut r = BackspaceRepeat::default();
        let keys = InputKeys {
            typed: vec!['c' as u32, 9, 127, 13, 27],
            ..Default::default()
        };
        let (res, copy) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "abc");
        assert!(res.enter);
        assert!(res.escape);
        assert!(copy.is_none());
        // The press edge trims one char (`:20388`), even on the flag frame.
        let keys = InputKeys { backspace: true, ..Default::default() };
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "ab");
        assert!(!res.enter, "the flags reset every pass (`:20300-20301`)");
    }

    #[test]
    fn get_input_text_ctrl_and_shift_arms() {
        let mut r = BackspaceRepeat::default();
        // Ctrl+Z clears (`:20311-20314`).
        let mut f = TextField::new("abc", 20);
        let keys = InputKeys { control: true, z_pressed: true, ..Default::default() };
        let (res, copy) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "");
        assert!(copy.is_none());
        // Ctrl+X copies the OLD string and clears (`:20315-20319`).
        let mut f = TextField::new("abc", 20);
        let keys = InputKeys { control: true, x_pressed: true, ..Default::default() };
        let (res, copy) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "");
        assert_eq!(copy.as_deref(), Some("abc"));
        // Ctrl+C copies without clearing (`:20320-20323`); Alt kills the arm.
        let mut f = TextField::new("abc", 20);
        let keys = InputKeys { control: true, c_pressed: true, ..Default::default() };
        let (res, copy) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "abc");
        assert_eq!(copy.as_deref(), Some("abc"));
        let keys = InputKeys { control: true, alt: true, z_pressed: true, ..Default::default() };
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "abc");
        // Ctrl+V pastes sanitized (`:20324-20327`, `PasteTextIn` `:20397-20401`).
        let mut f = TextField::new("a", 20);
        let keys = InputKeys { control: true, v_pressed: true, ..Default::default() };
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "b\tc\nd", false);
        assert_eq!(res.text, "abcd");
        // Shift+Delete cuts, Shift+Insert pastes (`Main.cs:20333-20341`) — two
        // independent ifs, so one call can cut then paste. The C# Delete writes
        // `Platform.Get<IClipboard>().Value = oldString` (`:20335`) and the
        // same call's `PasteTextIn` reads that live clipboard (`:20340` ->
        // `:20397-20401`), so the paste inserts the just-cut "old", not the
        // pre-call snapshot "new" (c2518 a04-149).
        let mut f = TextField::new("old", 20);
        let keys = InputKeys {
            shift: true,
            delete_pressed: true,
            insert_pressed: true,
            ..Default::default()
        };
        let (res, copy) = get_input_text(&mut f, &keys, &mut r, "new", false);
        assert_eq!(copy.as_deref(), Some("old"));
        assert_eq!(
            res.text, "old",
            "PasteTextIn reads the clipboard Delete just overwrote (`Main.cs:20335`, `:20399`)"
        );
        // Shift+Insert alone pastes the caller's pre-call snapshot (`:20399`).
        let mut f = TextField::new("old", 20);
        let keys = InputKeys {
            shift: true,
            insert_pressed: true,
            ..Default::default()
        };
        let (res, copy) = get_input_text(&mut f, &keys, &mut r, "new", false);
        assert_eq!(copy, None);
        assert_eq!(res.text, "oldnew");
        // The paste rides the max-length cap (the consumers' SetText).
        let mut f = TextField::new("", 4);
        let keys = InputKeys { control: true, v_pressed: true, ..Default::default() };
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "abcdef", false);
        assert_eq!(res.text, "abcd");
        // Multi-line paste keeps '\n' (`MultiLineValue`).
        let mut f = TextField::new("", 20);
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "a\nb", true);
        assert_eq!(res.text, "a\nb");
    }

    /// c2516 (a04-145) — `Main.cs:20388-20392`: Backspace parses the line as
    /// `ChatManager.ParseMessage` and drops the whole `TextOriginal` when the
    /// last snippet carries `DeleteWhole` (`[i:…]`/`[g:…]`), else trims one
    /// character. Reachable from the virtual keyboard: the on-screen SYMBOL
    /// table carries `[`, `]` and `:`.
    #[test]
    fn get_input_text_backspace_drops_a_whole_delete_whole_tag() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let keys = InputKeys { backspace: true, ..Default::default() };
        // The item `[i:2]` tag trims as a unit (`ItemTagHandler.cs:24-26`).
        let mut f = TextField::new("name [i:2]", 50);
        let mut r = BackspaceRepeat::default();
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "name ", "the whole item tag is one token");
        // A glyph tag goes the same way; a plain tail still trims one char.
        let mut f = TextField::new("a[g:0]", 50);
        let mut r = BackspaceRepeat::default();
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "a");
        let mut f = TextField::new("abc", 50);
        let mut r = BackspaceRepeat::default();
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "ab");
        // A tag that is not at the tail is not a snippet boundary: the plain
        // trailing char trims instead of the tag.
        let mut f = TextField::new("[i:2]ab", 50);
        let mut r = BackspaceRepeat::default();
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert_eq!(res.text, "[i:2]a");
    }

    /// c2516 (a04-144) — `Main.cs:20369`/`:20388`: `imeCompositionActive`
    /// gates both the held-Backspace repeat arm (the C# falls into the `else`
    /// reset: rate 7 / count 15, no fire) and the press-edge trim.
    #[test]
    fn get_input_text_ime_composition_gates_backspace() {
        let mut f = TextField::new("abc", 20);
        let mut r = BackspaceRepeat::default();
        let press = InputKeys { backspace: true, ..Default::default() };
        // IME active: the press edge does not trim and the machine resets
        // (`Main.cs:20369-20387` else arm, `:20388` `!imeCompositionActive`).
        let (res, _) = get_input_text_with_ime(&mut f, &press, &mut r, "", false, true);
        assert_eq!(res.text, "abc");
        // Held frames under the active composition never fire either.
        let held = InputKeys {
            backspace: true,
            backspace_old: true,
            ..Default::default()
        };
        for _ in 0..20 {
            let (res, _) = get_input_text_with_ime(&mut f, &held, &mut r, "", false, true);
            assert_eq!(res.text, "abc");
        }
        // Composition ends: the press edge trims again.
        let (res, _) = get_input_text(&mut f, &press, &mut r, "", false);
        assert_eq!(res.text, "ab");
        // The machine restarted at the 15-frame seed, so the 16th held frame
        // is the first repeat fire (`:20376-20381`).
        for _ in 0..15 {
            let (res, _) = get_input_text(&mut f, &held, &mut r, "", false);
            assert_eq!(res.text, "ab");
        }
        let (res, _) = get_input_text(&mut f, &held, &mut r, "", false);
        assert_eq!(res.text, "a");
    }

    // --- SEAL witnesses (W4-c25 retire, research/281) — WRITTEN NOT RUN.
    // The chat/sign/text-input compose boundary: the sign editor keeps the
    // KeyboardState path (f22's lane), the search box keeps c24's event.text
    // seam until a consumer attaches; these pin the c25 half's contract at
    // the exact seams those consumers will wire to. All three tests call
    // ONLY c25-half symbols (no layout/click_at/draw/Context::Sign) so they
    // compose verbatim into the f22 merge (research/281 §2).

    #[test]
    fn seal_sign_enter_appends_the_newline_outside_get_input_text() {
        // `UIVirtualKeyboard.DrawSelf` (`UIVirtualKeyboard.cs:827-831`):
        // `GetInputText(this.Text, this._editingSign)` — the pass itself
        // never inserts '\n' for code 13 (only the flag, `Main.cs:20351-
        // 20353`); the sign arm appends it AFTER, then `this.Text = text`
        // (`:859`) re-trims at the 1200 cap (`IngameFancyUI.cs:145`).
        let mut f = TextField::new("line one", 1200);
        let mut r = BackspaceRepeat::default();
        let keys = InputKeys { typed: vec![13], ..Default::default() };
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", true);
        assert!(res.enter);
        assert_eq!(res.text, "line one", "13 sets the flag, never a char");
        // The sign consumer's append + the SetText cap.
        f.write("\n");
        assert_eq!(f.text, "line one\n");
        // A full 1200 box swallows the newline (insert first, trim after —
        // `UITextBox.cs:40` then `:46`).
        let mut full = TextField::new(&"x".repeat(1200), 1200);
        full.write("\n");
        assert_eq!(full.text.chars().count(), 1200);
        assert!(!full.text.ends_with('\n'));
    }

    #[test]
    fn seal_textfield_at_the_pinned_caret_matches_keyboardstate() {
        // The sign session edits through `KeyboardState`/`write_str` (f22's
        // signs.rs opens `KeyboardState::new`, the physical Enter's newline
        // rides `write_str`), NOT the caret field: `UITextBox.DrawSelf`
        // pins `_cursor = Text.Length` every frame (`UITextBox.cs:86`), so
        // at the pinned caret the two halves agree char-for-char — the
        // keep-both compose (research/281 §2) has no behavioural seam.
        let req = Request {
            label: String::new(),
            initial: "stored".into(),
            allow_empty: false,
            max_length: 1200, // `IngameFancyUI.cs:145`'s sign cap
            context: Context::Text,
        };
        let mut state = KeyboardState::new(&req);
        let mut field = TextField::new("stored", 1200);
        // Append (the sign dialog's typing / `CopyTextToSign`'s source).
        write_str(&mut state, " text");
        field.write(" text");
        assert_eq!(state.text, field.text);
        // Backspace at the pinned caret (`UITextBox.cs:86`'s per-frame pin).
        for _ in 0..3 {
            state.backspace();
            field.cursor = field.text.chars().count();
            field.backspace();
            assert_eq!(state.text, field.text);
        }
        // The physical Enter's newline (`:751-754`).
        write_str(&mut state, "\n");
        field.write("\n");
        assert_eq!(state.text, field.text);
        assert!(state.text.ends_with('\n'));
        // The 1200 cap agrees on overflow (f22's signs.rs witness pins the
        // write_str 1300→1200 arm; this pins the TextField twin).
        let big = "x".repeat(1300);
        write_str(&mut state, &big);
        field.write(&big);
        assert_eq!(state.text.chars().count(), 1200);
        assert_eq!(field.text, state.text);
    }

    #[test]
    fn seal_search_box_seam_matches_the_50_cap_and_stop_flags() {
        // `UISearchBar.DrawSelf` (`UISearchBar.cs:145-167`): GetInputText
        // over actualContents, Enter/Escape ToggleTakingText (`:156-164`),
        // SetContents ALWAYS runs (`:165`) — the cap applies on the flag
        // frame too (`SetText`, `:80-81`; MaxInputLength 50, `:63`). The
        // c24 stand-in (app/loop.rs's search_writing arm) stops on the
        // flags and caps at 50; the binding reproduces both, plus the
        // queue-order append the stand-in's per-char push also keeps.
        let mut f = TextField::new(&"a".repeat(49), 50);
        let mut r = BackspaceRepeat::default();
        let keys = InputKeys { typed: vec!['b' as u32, 'c' as u32, 13], ..Default::default() };
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert!(res.enter, "the stop flag fires on the same frame");
        assert_eq!(
            res.text,
            "a".repeat(49) + "b",
            "the 50 cap trims 'c' even on the Enter frame (`:165`)"
        );
        // Escape keeps the text (the seam stops without reverting).
        let keys = InputKeys { typed: vec![27], ..Default::default() };
        let (res, _) = get_input_text(&mut f, &keys, &mut r, "", false);
        assert!(res.escape);
        assert_eq!(res.text.chars().count(), 50);
    }

    #[test]
    fn panel_bg_truncates_to_the_xna_bytes() {
        // `new Color(23, 33, 69) * 0.7f` (`:206`).
        assert_eq!(PANEL_BG, color::mul([23, 33, 69, 255], 0.7));
        assert_eq!(PANEL_BG, [16, 23, 48, 178]);
    }

    /// W4-f22 + c2514 — `num3 = -5000 * _editingSign.ToInt()`
    /// (`UIVirtualKeyboard.cs:203`, 1.4.6.2) parks the sign textbox and label
    /// 5000 px above their normal tops (the text edits in the NPCChatPanel
    /// dialog instead, `IngameFancyUI.cs:212-215`). The in-game contexts skip
    /// the `Main.gameMenu` swap (`UIVirtualKeyboard.cs:759-804`), so they keep
    /// `outerLayer1` (`outerLayer2` is never appended in-game), and
    /// `UpdateOffsetDown` (`:903-918`) slides the whole state down by
    /// `OffsetDown`: `Main.cs:42921-42927` sets `9999` on desktop
    /// (`!PlayerInput.UsingGamepad`), `NPCChatPanel.cs:178-188` sets `9999`
    /// for the sign dialogue on desktop and keeps the chat-line offset on a
    /// gamepad.
    #[test]
    fn sign_context_parks_the_textbox_and_label_offscreen() {
        let t = layout(SCREEN, false, Context::Text);
        let s = layout(SCREEN, false, Context::Sign);
        // Desktop in-game OffsetDown = 9999 (`Main.cs:42921-42927`): every
        // resolved rect — layer, keys, textbox, label, pair — moves down.
        assert_eq!(s.layer, [t.layer[0], t.layer[1] + 9999.0, t.layer[2], t.layer[3]]);
        assert_eq!(s.panel, [t.panel[0], t.panel[1] + 9999.0, t.panel[2], t.panel[3]]);
        assert_eq!(
            s.textbox[1],
            210.0 - 5000.0 + 9999.0,
            "unshifted in-game top + the sign park + OffsetDown"
        );
        assert_eq!(s.label[1], 179.0 - 5000.0 + 9999.0);
        assert_eq!(s.textbox[0], t.textbox[0], "the x/width/height stay");
        assert_eq!(s.textbox[3], t.textbox[3]);
        assert_eq!(s.grid_origin, [t.grid_origin[0], t.grid_origin[1] + 9999.0]);
        // Gamepad hints (`show_gamepad_hints == true`) are NOT
        // `PlayerInput.UsingGamepad`: the `!UsingGamepad` arm (`9999`) still
        // applies to the whole state, textbox/label stay parked at -5000 on
        // top of it (c22691/c22693/c22696).
        let g = layout(SCREEN, true, Context::Sign);
        assert_eq!(g.layer, [t.layer[0], t.layer[1] + 9999.0, t.layer[2], t.layer[3]]);
        assert_eq!(g.panel, [t.panel[0], t.panel[1] + 9999.0, t.panel[2], t.panel[3]]);
        assert_eq!(g.grid_origin, [t.grid_origin[0], t.grid_origin[1] + 9999.0]);
        assert_eq!(g.textbox[1], 210.0 - 5000.0 + 9999.0);
        assert_eq!(g.label[1], 179.0 - 5000.0 + 9999.0);
        // The chest context is in-game too: no +50 shift, small pair, and
        // the desktop OffsetDown 9999 on the whole state.
        let c = layout(SCREEN, false, Context::Chest);
        assert_eq!(c.textbox[1], 210.0 + 9999.0);
        assert_eq!(c.label[1], 179.0 + 9999.0);
        assert_eq!(c.submit, g.submit, "outerLayer1's small pair, shifted by OffsetDown");
        assert_eq!(c.cancel, g.cancel);
        // Gamepad (`PlayerInput.UsingGamepad == true`): the sign dialogue
        // drives `OffsetDown = AmountOfLines * 30 - 85` (`NPCChatPanel.cs:180-
        // 187`; `120 + lines*30 + 30 - 235`), not 0 and not 9999: -55 for one
        // wrapped line, 65 for five. The chest gamepad arm stays 0
        // (`Main.cs:42921-42927`).
        let g1 = layout_with_widths(SCREEN, false, Context::Sign, true, 1, 0.0, 0.0);
        assert_eq!(g1.layer, [t.layer[0], t.layer[1] - 55.0, t.layer[2], t.layer[3]]);
        assert_eq!(g1.grid_origin, [t.grid_origin[0], t.grid_origin[1] - 55.0]);
        assert_eq!(g1.textbox[1], 210.0 - 5000.0 - 55.0);
        assert_eq!(g1.label[1], 179.0 - 5000.0 - 55.0);
        let g5 = layout_with_widths(SCREEN, true, Context::Sign, true, 5, 0.0, 0.0);
        assert_eq!(g5.grid_origin, [t.grid_origin[0], t.grid_origin[1] + 65.0]);
        let cg = layout_with_widths(SCREEN, true, Context::Chest, true, 1, 0.0, 0.0);
        assert_eq!(cg.layer, t.layer);
        assert_eq!(cg.grid_origin, t.grid_origin);
    }

    /// c2514 (a04-147) — on desktop in-game the keyboard sits `9999` px below
    /// the screen (`OffsetDown = 9999`, `Main.cs:42921-42927`;
    /// `NPCChatPanel.cs:180-187`), so no on-screen point hits a grid key, the
    /// Submit/Cancel pair or the hover census. Gamepad hints (`hints = true`)
    /// select the grid layer but `UsingGamepad` is still false in the port, so
    /// the state stays at 9999; the relative hit geometry of the selected
    /// layer still resolves inside the shifted rects (c22691).
    #[test]
    fn in_game_desktop_keyboard_is_click_dead_off_screen() {
        let state = KeyboardState::new(&Request {
            label: String::new(),
            initial: "x".into(),
            allow_empty: false,
            max_length: 20,
            context: Context::Sign,
        });
        let centre = |rect: [f32; 4]| Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        let text_layout = layout(SCREEN, false, Context::Text);
        for context in [Context::Sign, Context::Chest] {
            let off = layout(SCREEN, false, context);
            // The pre-c2514 on-screen key/pair spots are dead now.
            for point in [
                centre(key_rect(text_layout.grid_origin, 0, 0, 1)),
                centre(key_rect(text_layout.grid_origin, 2, 4, 6)),
                centre(text_layout.submit),
                centre(text_layout.cancel),
            ] {
                assert_eq!(
                    click_at(&state, &off, false, point, context, false),
                    Click::None
                );
                assert_eq!(hover_element(&off, false, point), None);
            }
            // A gamepad / TR_VK_GRID layer keeps the grid live.
            let on = layout(SCREEN, true, context);
            assert_eq!(
                click_at(&state, &on, true, centre(key_rect(on.grid_origin, 0, 0, 1)), context, false),
                Click::Char('1')
            );
            assert_eq!(
                click_at(&state, &on, true, centre(on.submit), context, false),
                Click::Submit
            );
            assert_eq!(hover_element(&on, true, centre(on.submit)), Some(0));
        }
    }

    /// W4-f22 — `TextIsValidForSubmit` (`UIVirtualKeyboard.cs:692-703`): the `_editingSign` gate
    /// makes the sign context always valid, even for an empty text with
    /// `allowEmpty: false` (the sign open passes exactly that pair,
    /// `IngameFancyUI.cs:145`).
    #[test]
    fn sign_context_is_always_valid_for_submit() {
        assert!(text_valid_for("", false, Context::Sign));
        assert!(text_valid_for("   ", false, Context::Sign));
        assert!(text_valid_for("hi", false, Context::Sign));
        // The text context keeps the allowEmpty fallback.
        assert!(!text_valid_for("", false, Context::Text));
        assert!(text_valid_for("", true, Context::Text));
    }

    /// a12-s22-1 — `ShouldHideText = !ShowGamepadHints` for the in-game
    /// callers only (`Main.cs:42922`, `NPCChatPanel.cs:182`): the menu
    /// keyboards never hide, and a gamepad keeps the in-game box visible.
    #[test]
    fn in_game_live_text_hides_only_without_gamepad_hints() {
        assert!(live_text_hidden(false, Context::Chest));
        assert!(live_text_hidden(false, Context::Sign));
        assert!(!live_text_hidden(true, Context::Chest));
        assert!(!live_text_hidden(true, Context::Sign));
        // The menu contexts are never hidden (`ShouldHideText` ctor false).
        assert!(!live_text_hidden(false, Context::Text));
        assert!(!live_text_hidden(true, Context::Text));
    }

    /// a12-s22-2 — `UIVirtualKeyboard.cs:875-878`: `b = (255 + R*2)/3`,
    /// `Color.Lerp(White, (b,b,b), 0.2f)` (the truncating channel lerp). Only
    /// the `R` channel feeds the dim; a full-white tile colour keeps White.
    #[test]
    fn keyboard_text_colour_lerps_toward_the_sky_tile_colour() {
        // `[0,0,0]`: b = 85, so the channel is 255 - 0.2*(255 - 85) = 221.
        let dark = text_color([0, 0, 0]);
        assert!((dark[0] * 255.0 - 221.0).abs() <= 1.0, "got {}", dark[0]);
        assert_eq!(dark[0], dark[1]);
        assert_eq!(dark[0], dark[2]);
        assert_eq!(dark[3], 1.0);
        // A white sky leaves the lerp at White.
        assert_eq!(text_color([255, 255, 255]), [1.0, 1.0, 1.0, 1.0]);
        // `(255 + tileColor.R * 2)` — G and B never enter the dim.
        assert_eq!(text_color([12, 200, 90]), text_color([12, 0, 0]));
        // The tint darkens the text, never brightens it.
        assert!(text_color([0, 0, 0])[0] < 1.0);
    }

    /// W4-f22 — `BuildSpaceBarArea` (`UIVirtualKeyboard.cs:472-517`): the sign row without a
    /// cancel cache is space (2,4,3) + enter (5,4,3); with one it is space
    /// (2,4,2) + enter (4,4,2) + restore (6,4,2). The text context keeps the
    /// 6-wide space bar and no extras.
    #[test]
    fn sign_bottom_row_follows_the_restore_flag() {
        assert_eq!(
            bottom_row(Context::Sign, false),
            ([2, 4, 3], Some([5, 4, 3]), false)
        );
        assert_eq!(
            bottom_row(Context::Sign, true),
            ([2, 4, 2], Some([4, 4, 2]), true)
        );
        assert_eq!(bottom_row(Context::Text, false), ([2, 4, 6], None, false));
        assert_eq!(bottom_row(Context::Text, true), ([2, 4, 6], None, false));
        // The chest row only shrinks with a cache (`_editingChest & flag`).
        assert_eq!(bottom_row(Context::Chest, false), ([2, 4, 6], None, false));
        assert_eq!(bottom_row(Context::Chest, true), ([2, 4, 3], None, true));
    }

    /// W4-f22 — the sign row's click map: the newline key answers
    /// `Click::Newline`, the restore key `Click::Restore`, and the shrunk
    /// space bar keeps its own rect.
    #[test]
    fn sign_bottom_row_clicks_map_to_newline_and_restore() {
        let l = layout(SCREEN, true, Context::Sign);
        let state = KeyboardState::new(&Request {
            label: String::new(),
            initial: String::new(),
            allow_empty: false,
            max_length: 1200,
            context: Context::Sign,
        });
        let centre = |rect: [f32; 4]| Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        // No cache: space (2,4,3), enter (5,4,3).
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 2, 4, 3)), Context::Sign, false),
            Click::Space
        );
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 5, 4, 3)), Context::Sign, false),
            Click::Newline
        );
        // The old 6-wide space bar's tail columns are dead now (the enter
        // key owns 5..8; column 8+ is backspace).
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 8, 4, 2)), Context::Sign, false),
            Click::Backspace
        );
        // With a cache: space (2,4,2), enter (4,4,2), restore (6,4,2).
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 2, 4, 2)), Context::Sign, true),
            Click::Space
        );
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 4, 4, 2)), Context::Sign, true),
            Click::Newline
        );
        assert_eq!(
            click_at(&state, &l, true, centre(key_rect(l.grid_origin, 6, 4, 2)), Context::Sign, true),
            Click::Restore
        );
    }

    // -- K8-21: KeyboardState's GetInputText wiring -------------------------

    fn keyboard_state(text: &str, max_length: usize) -> KeyboardState {
        KeyboardState::new(&Request {
            label: String::new(),
            initial: text.into(),
            allow_empty: true,
            max_length,
            context: Context::Text,
        })
    }

    /// `Main.GetInputText` (`Main.cs:20309-20327`) over the live keyboard
    /// text: Ctrl+V pastes the sanitized clipboard, Ctrl+C/X return the copy
    /// payload (X also clears), Ctrl+Z clears.
    #[test]
    fn keyboard_state_get_input_text_ctrl_arms() {
        let mut state = keyboard_state("ab", 20);
        let keys = InputKeys {
            control: true,
            v_pressed: true,
            ..Default::default()
        };
        let (result, copy) = state.get_input_text(&keys, "X\nY", false);
        assert_eq!(result.text, "abXY", "the single-line paste drops '\\n'");
        assert_eq!(copy, None);
        let keys = InputKeys {
            control: true,
            c_pressed: true,
            ..Default::default()
        };
        let (_, copy) = state.get_input_text(&keys, "", false);
        assert_eq!(copy.as_deref(), Some("abXY"));
        assert_eq!(state.text, "abXY", "copy leaves the text");
        let keys = InputKeys {
            control: true,
            x_pressed: true,
            ..Default::default()
        };
        let (_, copy) = state.get_input_text(&keys, "", false);
        assert_eq!(copy.as_deref(), Some("abXY"));
        assert!(state.text.is_empty(), "cut clears");
        state.set_text("keep");
        let keys = InputKeys {
            control: true,
            z_pressed: true,
            ..Default::default()
        };
        state.get_input_text(&keys, "", false);
        assert!(state.text.is_empty(), "Ctrl+Z clears");
    }

    /// `:20333-20341`: Shift+Insert pastes, Shift+Delete copies+clears; the
    /// multi-line flag keeps '\n' (`PasteTextIn`, `:20397-20401`).
    #[test]
    fn keyboard_state_get_input_text_shift_arms_and_typed_queue() {
        let mut state = keyboard_state("", 20);
        let keys = InputKeys {
            shift: true,
            insert_pressed: true,
            ..Default::default()
        };
        state.get_input_text(&keys, "a\nb", true);
        assert_eq!(state.text, "a\nb", "the sign path keeps newlines");
        let keys = InputKeys {
            shift: true,
            delete_pressed: true,
            ..Default::default()
        };
        let (_, copy) = state.get_input_text(&keys, "", false);
        assert_eq!(copy.as_deref(), Some("a\nb"));
        assert!(state.text.is_empty());
        // The typed queue (`:20347-20363`): printable codes append.
        let keys = InputKeys {
            typed: vec!['h' as u32, 'i' as u32],
            ..Default::default()
        };
        state.get_input_text(&keys, "", false);
        assert_eq!(state.text, "hi");
        // UTF-16 cap (`UITextBox.SetText`, K8-23).
        let mut state = keyboard_state("", 1);
        let keys = InputKeys {
            typed: vec!['\u{1F600}' as u32],
            ..Default::default()
        };
        state.get_input_text(&keys, "", false);
        // `TrimUserString` backs off the dangling surrogate pair (K8-23).
        assert!(state.text.is_empty());
    }

    /// `Main.cs:20369-20387`: the held-Backspace machine seeds 15, then fires
    /// every `round(rate)` updates while the key stays held.
    #[test]
    fn keyboard_state_backspace_repeat_machine() {
        let mut state = keyboard_state("abcdef", 20);
        let keys = InputKeys {
            backspace: true,
            ..Default::default()
        };
        state.get_input_text(&keys, "", false);
        assert_eq!(state.text, "abcde", "the press edge trims once");
        let held = InputKeys {
            backspace: true,
            backspace_old: true,
            ..Default::default()
        };
        for _ in 0..15 {
            state.get_input_text(&held, "", false);
        }
        assert_eq!(state.text, "abcde", "15 held frames only seed");
        state.get_input_text(&held, "", false);
        assert_eq!(state.text, "abcd", "the 16th held frame fires");
        let released = InputKeys::default();
        state.get_input_text(&released, "", false);
        assert_eq!(state.text, "abcd");
    }

    /// `UITextPanel.SetText` (`UITextPanel.cs:132-134`): the textbox/label
    /// `MinWidth` grows from the measured string + padding; a long starting
    /// text must widen the box past the fixed 516 px.
    #[test]
    fn w5_text_panel_min_width_follows_the_starting_text() {
        let plain = layout(SCREEN, false, Context::Text);
        assert_eq!(plain.textbox[2], 516.0);
        assert_eq!(plain.label[2], 516.0);
        let grown = layout_with_widths(SCREEN, false, Context::Text, false, 1, 2000.0, 2000.0);
        assert!(grown.textbox[2] > 516.0, "the textbox grows to its text");
        assert!(grown.label[2] > 516.0, "the label grows to its text");
    }
}
