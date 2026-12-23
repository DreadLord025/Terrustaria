//! `Main.cUp`..`Main.cMount` and `Main.cMapStyle`..`Main.cMapAlphaDown`: the
//! keyboard bind table the settings screens edit and the input pass reads.
//!
//! The vanilla keeps the 14 gameplay binds and the 6 map binds as plain
//! strings (`Main.cs:2161-2187` / `:2233-2243`) and hands them to
//! `PlayerInput.CurrentProfile`'s `KeyStatus` map (`Main.cs:4860-4879`), so a
//! rebind is just a string swap. The port keeps the same shape: the strings
//! live in [`crate::settings::Settings`] (persisted under the vanilla
//! `config.json` names, which `Main.LoadSettings` reads back at
//! `Main.cs:4840-4859`), and every input site asks this module whether a
//! `KeyCode` is bound to an [`Action`].
//!
//! The names are XNA `Microsoft.Xna.Framework.Input.Keys` spellings ("W",
//! "Space", "LeftShift", "Add", "PageUp", …), not winit's, because that is
//! what the vanilla writes into `config.json` and what the settings screen
//! prints.

use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// The 14 gameplay rows of the menuMode 27 list, in the vanilla's own **UI**
/// order (`Main.cs:51866-51870`'s `array11` and the `Main.setKey` chain at
/// `:51925-51980`): `cUp, cDown, cLeft, cRight, cJump, cThrowItem, cInv,
/// cHeal, cMana, cBuff, cHook, cTorch, cSmart, cMount`.
///
/// That is *not* the declaration order of the static seed
/// (`Main.cs:2161-2187`, which assigns `cUp, cLeft, cDown, cRight`); the
/// screen's row indices — and therefore `Main.setKey` — follow `array11`.
pub const BIND_COUNT: usize = 14;

/// The 6 map rows of the menuMode 272727 list (`Main.cs:2233-2243`):
/// `cMapStyle, cMapFull, cMapZoomIn, cMapZoomOut, cMapAlphaUp, cMapAlphaDown`.
pub const MAP_BIND_COUNT: usize = 6;

/// One gameplay bind row. [`Action::index`] is the position in [`Action::ALL`]
/// (the menuMode 27 row order), so `Action::ALL[i]` is the action of
/// `binds[i]`; the enum discriminant is **not** the bind-row index — it keeps
/// the vanilla static seed's declaration order (`Up, Left, Down, Right`, …).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// `Main.cUp` — `Player.controlUp`.
    Up,
    /// `Main.cLeft` — `Player.controlLeft`.
    Left,
    /// `Main.cDown` — `Player.controlDown`.
    Down,
    /// `Main.cRight` — `Player.controlRight`.
    Right,
    /// `Main.cJump` — `Player.controlJump`.
    Jump,
    /// `Main.cThrowItem` — `Player.controlThrow`.
    Throw,
    /// `Main.cHeal` — `Player.controlQuickHeal`.
    QuickHeal,
    /// `Main.cMana` — `Player.controlQuickMana`.
    QuickMana,
    /// `Main.cBuff` — `Player.controlQuickBuff`.
    QuickBuff,
    /// `Main.cHook` — `Player.controlHook`.
    Hook,
    /// `Main.cTorch` — `Player.controlTorch` (auto-select).
    Torch,
    /// `Main.cInv` — `Player.controlInv`.
    Inventory,
    /// `Main.cSmart` — `Player.controlSmart`.
    Smart,
    /// `Main.cMount` — `Player.controlMount`.
    Mount,
}

impl Action {
    /// The row order of the menuMode 27 list (`Main.cs:51866-51870`) — the
    /// order the screen prints and `Main.setKey` writes back.
    pub const ALL: [Action; BIND_COUNT] = [
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
        Action::Jump,
        Action::Throw,
        Action::Inventory,
        Action::QuickHeal,
        Action::QuickMana,
        Action::QuickBuff,
        Action::Hook,
        Action::Torch,
        Action::Smart,
        Action::Mount,
    ];

    /// The `config.json` key `Main.LoadSettings` reads this row from
    /// (`Main.cs:4840-4853`), in the same order as [`Action::ALL`].
    pub const CONFIG_KEYS: [&'static str; BIND_COUNT] = [
        "KeyUp",
        "KeyDown",
        "KeyLeft",
        "KeyRight",
        "KeyJump",
        "KeyThrowItem",
        "KeyInventory",
        "KeyQuickHeal",
        "KeyQuickMana",
        "KeyQuickBuff",
        "KeyUseHook",
        "KeyAutoSelect",
        "KeySmartCursor",
        "KeyMount",
    ];

    /// The row index, i.e. the position in [`default_binds`].
    pub fn index(self) -> usize {
        Action::ALL.iter().position(|a| *a == self).expect("every action is in ALL")
    }
}

/// One map bind row, in the menuMode 272727 order (`Main.cs:2233-2243`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapAction {
    /// `Main.cMapStyle` — the map's frame style cycle.
    Style,
    /// `Main.cMapFull` — `Main.TryOpeningFullscreenMap`.
    Full,
    /// `Main.cMapZoomIn`.
    ZoomIn,
    /// `Main.cMapZoomOut`.
    ZoomOut,
    /// `Main.cMapAlphaUp`.
    AlphaUp,
    /// `Main.cMapAlphaDown`.
    AlphaDown,
}

impl MapAction {
    pub const ALL: [MapAction; MAP_BIND_COUNT] = [
        MapAction::Style,
        MapAction::Full,
        MapAction::ZoomIn,
        MapAction::ZoomOut,
        MapAction::AlphaUp,
        MapAction::AlphaDown,
    ];

    /// The `config.json` keys (`Main.cs:4854-4859`).
    pub const CONFIG_KEYS: [&'static str; MAP_BIND_COUNT] = [
        "KeyMapStyle",
        "KeyFullscreenMap",
        "KeyMapZoomIn",
        "KeyMapZoomOut",
        "KeyMapAlphaUp",
        "KeyMapAlphaDown",
    ];

    pub fn index(self) -> usize {
        MapAction::ALL.iter().position(|a| *a == self).expect("every map action is in ALL")
    }
}

/// `Main.cUp`..`Main.cMount`'s static seed (`Main.cs:2161-2187`), arranged in
/// the menuMode 27 row order (`array11`, `Main.cs:51866-51870`): `W, S, A, D`
/// — the source assigns `cUp = "W"`, `cLeft = "A"`, `cDown = "S"`,
/// `cRight = "D"`, and the screen lists Up, Down, Left, Right.
///
/// `cThrowItem = "T"` (`Main.cs:2171`; `ResetKeyBindings` restores it at
/// `Main.cs:53910-53924`). A fresh config has no `LastLaunchedVersion`
/// (currentValue stays 0 <= 162), so `LoadSettings` runs the legacy block
/// (`Main.cs:4838-4865`): `KeyThrowItem` is absent, `cThrowItem` keeps `"T"`,
/// and `KeyStatus["Throw"] = new List<string> { cThrowItem }` (`:4865`) binds
/// the throw key to `T` (the later `PlayerInput.Reset` omission is overwritten
/// by that load path, and `SaveSettings` persists it). The legacy menuMode 27
/// row reads `cThrowItem` directly (`Main.cs:51868`, `:51880`).
pub fn default_binds() -> [String; BIND_COUNT] {
    [
        "W",           // cUp
        "S",           // cDown
        "A",           // cLeft
        "D",           // cRight
        "Space",       // cJump
        "T",           // cThrowItem (`Main.cs:2171`, `:53916`)
        "Escape",      // cInv
        "H",           // cHeal
        "J",           // cMana
        "B",           // cBuff
        "E",           // cHook
        "LeftShift",   // cTorch
        "LeftControl", // cSmart
        "R",           // cMount
    ]
    .map(String::from)
}

/// `Main.cMapStyle`..`Main.cMapAlphaDown`'s static seed (`Main.cs:2233-2243`).
pub fn default_map_binds() -> [String; MAP_BIND_COUNT] {
    ["Tab", "M", "Add", "Subtract", "PageUp", "PageDown"].map(String::from)
}

/// The XNA `Keys` spellings for a winit `KeyCode` that [`key_name`]'s compact
/// match omits (letters, digits, `F1`-`F12` and the common punctuation are in
/// that match; `F13`-`F35` fall through to the debug fallback). [`key_name`] and
/// [`parse_key`] both read this one list, so every row round-trips in both
/// directions.
///
/// The name is the XNA `Keys` member when the framework has a distinct key for
/// it — vanilla persists `Keys.ToString()` (`string.Concat(pressedKeys[0])`,
/// `Main.cs:51922`), so a `config.json` written by the C# is read back verbatim.
/// A winit-only key with no `Keys` member keeps its winit spelling.
const EXTRA_KEY_NAMES: &[(KeyCode, &str)] = &[
    // The OEM keys XNA names but the compact match omits.
    (KeyCode::IntlBackslash, "OemBackslash"),
    (KeyCode::IntlRo, "OemCopy"),
    (KeyCode::IntlYen, "Oem8"),
    // Locks, the Windows/Apps keys, and the other named navigation keys.
    (KeyCode::CapsLock, "CapsLock"),
    (KeyCode::PrintScreen, "PrintScreen"),
    (KeyCode::ScrollLock, "Scroll"),
    (KeyCode::Pause, "Pause"),
    (KeyCode::NumLock, "NumLock"),
    (KeyCode::ContextMenu, "Apps"),
    (KeyCode::SuperLeft, "LeftWindows"),
    (KeyCode::SuperRight, "RightWindows"),
    (KeyCode::Help, "Help"),
    // The numpad keys XNA names with a dedicated member.
    (KeyCode::NumpadDecimal, "Decimal"),
    (KeyCode::NumpadComma, "Separator"),
    (KeyCode::NumpadClear, "OemClear"),
    // Numpad keys with no XNA member — the winit spelling is the port's name.
    (KeyCode::NumpadBackspace, "NumpadBackspace"),
    (KeyCode::NumpadClearEntry, "NumpadClearEntry"),
    (KeyCode::NumpadEqual, "NumpadEqual"),
    (KeyCode::NumpadHash, "NumpadHash"),
    (KeyCode::NumpadMemoryAdd, "NumpadMemoryAdd"),
    (KeyCode::NumpadMemoryClear, "NumpadMemoryClear"),
    (KeyCode::NumpadMemoryRecall, "NumpadMemoryRecall"),
    (KeyCode::NumpadMemoryStore, "NumpadMemoryStore"),
    (KeyCode::NumpadMemorySubtract, "NumpadMemorySubtract"),
    (KeyCode::NumpadParenLeft, "NumpadParenLeft"),
    (KeyCode::NumpadParenRight, "NumpadParenRight"),
    (KeyCode::NumpadStar, "NumpadStar"),
    // The IME / Japanese / Sun keys.
    (KeyCode::Convert, "ImeConvert"),
    (KeyCode::NonConvert, "ImeNoConvert"),
    (KeyCode::KanaMode, "Kana"),
    (KeyCode::Lang1, "Lang1"),
    (KeyCode::Lang2, "Lang2"),
    (KeyCode::Lang3, "Lang3"),
    (KeyCode::Lang4, "Lang4"),
    (KeyCode::Lang5, "Lang5"),
    (KeyCode::Hiragana, "Hiragana"),
    (KeyCode::Katakana, "Katakana"),
    (KeyCode::Fn, "Fn"),
    (KeyCode::FnLock, "FnLock"),
    (KeyCode::Again, "Again"),
    (KeyCode::Copy, "Copy"),
    (KeyCode::Cut, "Cut"),
    (KeyCode::Find, "Find"),
    (KeyCode::Open, "Open"),
    (KeyCode::Paste, "Paste"),
    (KeyCode::Props, "Props"),
    (KeyCode::Select, "Select"),
    (KeyCode::Undo, "Undo"),
    (KeyCode::Meta, "Meta"),
    (KeyCode::Hyper, "Hyper"),
    (KeyCode::Turbo, "Turbo"),
    (KeyCode::Abort, "Abort"),
    (KeyCode::Resume, "Resume"),
    (KeyCode::Suspend, "Suspend"),
    // Browser / media / launch keys.
    (KeyCode::BrowserBack, "BrowserBack"),
    (KeyCode::BrowserForward, "BrowserForward"),
    (KeyCode::BrowserRefresh, "BrowserRefresh"),
    (KeyCode::BrowserStop, "BrowserStop"),
    (KeyCode::BrowserSearch, "BrowserSearch"),
    (KeyCode::BrowserFavorites, "BrowserFavorites"),
    (KeyCode::BrowserHome, "BrowserHome"),
    (KeyCode::Eject, "Eject"),
    (KeyCode::LaunchApp1, "LaunchApplication1"),
    (KeyCode::LaunchApp2, "LaunchApplication2"),
    (KeyCode::LaunchMail, "LaunchMail"),
    (KeyCode::MediaPlayPause, "MediaPlayPause"),
    (KeyCode::MediaSelect, "SelectMedia"),
    (KeyCode::MediaStop, "MediaStop"),
    (KeyCode::MediaTrackNext, "MediaNextTrack"),
    (KeyCode::MediaTrackPrevious, "MediaPreviousTrack"),
    (KeyCode::Power, "Power"),
    (KeyCode::Sleep, "Sleep"),
    (KeyCode::WakeUp, "WakeUp"),
    (KeyCode::AudioVolumeDown, "VolumeDown"),
    (KeyCode::AudioVolumeMute, "VolumeMute"),
    (KeyCode::AudioVolumeUp, "VolumeUp"),
];

/// [`key_name`]'s fallback for a key outside its compact match.
fn extra_key_name(code: KeyCode) -> String {
    EXTRA_KEY_NAMES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| format!("{code:?}"))
}

/// [`parse_key`]'s fallback for a name outside its compact match.
fn extra_key_code(name: &str) -> Option<KeyCode> {
    EXTRA_KEY_NAMES
        .iter()
        .find(|(_, n)| *n == name)
        .map(|(code, _)| *code)
}

/// The XNA `Keys` name of a winit `KeyCode`. The compact match covers the flags,
/// letters, digits, `F1`-`F12` and the common punctuation; the remaining keys
/// come from [`EXTRA_KEY_NAMES`], which [`parse_key`] reads back. `F13`-`F35`
/// fall through to the winit spelling (the same text XNA uses for `F13`-`F24`).
pub fn key_name(code: KeyCode) -> String {
    use KeyCode::*;
    let s = match code {
        KeyA => "A",
        KeyB => "B",
        KeyC => "C",
        KeyD => "D",
        KeyE => "E",
        KeyF => "F",
        KeyG => "G",
        KeyH => "H",
        KeyI => "I",
        KeyJ => "J",
        KeyK => "K",
        KeyL => "L",
        KeyM => "M",
        KeyN => "N",
        KeyO => "O",
        KeyP => "P",
        KeyQ => "Q",
        KeyR => "R",
        KeyS => "S",
        KeyT => "T",
        KeyU => "U",
        KeyV => "V",
        KeyW => "W",
        KeyX => "X",
        KeyY => "Y",
        KeyZ => "Z",
        Digit0 => "D0",
        Digit1 => "D1",
        Digit2 => "D2",
        Digit3 => "D3",
        Digit4 => "D4",
        Digit5 => "D5",
        Digit6 => "D6",
        Digit7 => "D7",
        Digit8 => "D8",
        Digit9 => "D9",
        F1 => "F1",
        F2 => "F2",
        F3 => "F3",
        F4 => "F4",
        F5 => "F5",
        F6 => "F6",
        F7 => "F7",
        F8 => "F8",
        F9 => "F9",
        F10 => "F10",
        F11 => "F11",
        F12 => "F12",
        Space => "Space",
        Escape => "Escape",
        Enter => "Enter",
        Tab => "Tab",
        Backspace => "Back",
        ShiftLeft => "LeftShift",
        ShiftRight => "RightShift",
        ControlLeft => "LeftControl",
        ControlRight => "RightControl",
        AltLeft => "LeftAlt",
        AltRight => "RightAlt",
        ArrowUp => "Up",
        ArrowDown => "Down",
        ArrowLeft => "Left",
        ArrowRight => "Right",
        PageUp => "PageUp",
        PageDown => "PageDown",
        Home => "Home",
        End => "End",
        Insert => "Insert",
        Delete => "Delete",
        NumpadAdd => "Add",
        NumpadSubtract => "Subtract",
        NumpadMultiply => "Multiply",
        NumpadDivide => "Divide",
        NumpadEnter => "Enter",
        Numpad0 => "NumPad0",
        Numpad1 => "NumPad1",
        Numpad2 => "NumPad2",
        Numpad3 => "NumPad3",
        Numpad4 => "NumPad4",
        Numpad5 => "NumPad5",
        Numpad6 => "NumPad6",
        Numpad7 => "NumPad7",
        Numpad8 => "NumPad8",
        Numpad9 => "NumPad9",
        Semicolon => "OemSemicolon",
        Equal => "OemPlus",
        Comma => "OemComma",
        Minus => "OemMinus",
        Period => "OemPeriod",
        Slash => "OemQuestion",
        Backquote => "OemTilde",
        BracketLeft => "OemOpenBrackets",
        Backslash => "OemPipe",
        BracketRight => "OemCloseBrackets",
        Quote => "OemQuotes",
        _ => return extra_key_name(code),
    };
    s.to_string()
}

/// The inverse of [`key_name`]. It accepts every spelling [`key_name`] produces
/// — including the [`EXTRA_KEY_NAMES`] table — so a rebind captured by the
/// settings screen survives the `config.json` round trip (`Main.cs:4838-4859`).
/// A name the port does not know returns `None`, which the settings parser
/// treats as "keep the default" (the vanilla's `Get` leaves the field untouched
/// when the key is absent).
pub fn parse_key(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    let n = name.trim();
    // The single-letter rows are the common case.
    if n.len() == 1 {
        let c = n.chars().next()?.to_ascii_uppercase();
        if c.is_ascii_uppercase() {
            return Some(match c {
                'A' => KeyA,
                'B' => KeyB,
                'C' => KeyC,
                'D' => KeyD,
                'E' => KeyE,
                'F' => KeyF,
                'G' => KeyG,
                'H' => KeyH,
                'I' => KeyI,
                'J' => KeyJ,
                'K' => KeyK,
                'L' => KeyL,
                'M' => KeyM,
                'N' => KeyN,
                'O' => KeyO,
                'P' => KeyP,
                'Q' => KeyQ,
                'R' => KeyR,
                'S' => KeyS,
                'T' => KeyT,
                'U' => KeyU,
                'V' => KeyV,
                'W' => KeyW,
                'X' => KeyX,
                'Y' => KeyY,
                _ => KeyZ,
            });
        }
    }
    // `D0`..`D9` and `F1`..`F12` are the two numbered families.
    if let Some(d) = n.strip_prefix('D').and_then(|d| d.parse::<u8>().ok()) {
        return Some(match d {
            0 => Digit0,
            1 => Digit1,
            2 => Digit2,
            3 => Digit3,
            4 => Digit4,
            5 => Digit5,
            6 => Digit6,
            7 => Digit7,
            8 => Digit8,
            9 => Digit9,
            _ => return None,
        });
    }
    if let Some(f) = n.strip_prefix('F').and_then(|f| f.parse::<u8>().ok()) {
        return Some(match f {
            1 => F1,
            2 => F2,
            3 => F3,
            4 => F4,
            5 => F5,
            6 => F6,
            7 => F7,
            8 => F8,
            9 => F9,
            10 => F10,
            11 => F11,
            12 => F12,
            13 => F13,
            14 => F14,
            15 => F15,
            16 => F16,
            17 => F17,
            18 => F18,
            19 => F19,
            20 => F20,
            21 => F21,
            22 => F22,
            23 => F23,
            24 => F24,
            25 => F25,
            26 => F26,
            27 => F27,
            28 => F28,
            29 => F29,
            30 => F30,
            31 => F31,
            32 => F32,
            33 => F33,
            34 => F34,
            35 => F35,
            _ => return None,
        });
    }
    Some(match n {
        "Space" => Space,
        "Escape" => Escape,
        "Enter" => Enter,
        "Tab" => Tab,
        "Back" => Backspace,
        "LeftShift" => ShiftLeft,
        "RightShift" => ShiftRight,
        "LeftControl" => ControlLeft,
        "RightControl" => ControlRight,
        "LeftAlt" => AltLeft,
        "RightAlt" => AltRight,
        "Up" => ArrowUp,
        "Down" => ArrowDown,
        "Left" => ArrowLeft,
        "Right" => ArrowRight,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        "Home" => Home,
        "End" => End,
        "Insert" => Insert,
        "Delete" => Delete,
        "Add" => NumpadAdd,
        "Subtract" => NumpadSubtract,
        "Multiply" => NumpadMultiply,
        "Divide" => NumpadDivide,
        "NumPad0" => Numpad0,
        "NumPad1" => Numpad1,
        "NumPad2" => Numpad2,
        "NumPad3" => Numpad3,
        "NumPad4" => Numpad4,
        "NumPad5" => Numpad5,
        "NumPad6" => Numpad6,
        "NumPad7" => Numpad7,
        "NumPad8" => Numpad8,
        "NumPad9" => Numpad9,
        "OemSemicolon" => Semicolon,
        "OemPlus" => Equal,
        "OemComma" => Comma,
        "OemMinus" => Minus,
        "OemPeriod" => Period,
        "OemQuestion" => Slash,
        "OemTilde" => Backquote,
        "OemOpenBrackets" => BracketLeft,
        "OemPipe" => Backslash,
        "OemCloseBrackets" => BracketRight,
        "OemQuotes" => Quote,
        _ => return extra_key_code(n),
    })
}

/// Is `name` a bind string the input map can hold? A keyboard name that
/// [`parse_key`] reads back, one of the mouse names `PlayerInput.MouseKeys`
/// pushes into the rebind capture (`GameInput/PlayerInput.cs:1435-1459`:
/// `Mouse1`-`Mouse5`), or the empty string (an explicitly unbound row: the
/// vanilla `KeyStatus` then holds `{ "" }`, which `List.Contains` never matches,
/// so a Manage-Controls unbind / a legacy `Key* = ""` row round-trips instead
/// of reverting to the default).
/// The settings parser gates on this so a manage-controls mouse rebind survives
/// the `config.json` load instead of reverting to the default — `Mouse1`/`Mouse2`
/// are written by the port's own capture (`app/loop.rs:1036`, `:1285`).
pub fn is_bind_name(name: &str) -> bool {
    let n = name.trim();
    n.is_empty()
        || parse_key(n).is_some()
        || matches!(n, "Mouse1" | "Mouse2" | "Mouse3" | "Mouse4" | "Mouse5")
}

/// The gameplay action bound to `code`, if any. A row whose string does not
/// parse (a hand-edited `config.json`) simply binds nothing, like the vanilla's
/// `KeyStatus` lookup missing the name.
pub fn action_for(binds: &[String; BIND_COUNT], code: KeyCode) -> Option<Action> {
    Action::ALL
        .iter()
        .copied()
        .find(|a| binds[a.index()].as_str() == key_name(code))
}

/// The map action bound to `code`, if any.
pub fn map_action_for(binds: &[String; MAP_BIND_COUNT], code: KeyCode) -> Option<MapAction> {
    MapAction::ALL
        .iter()
        .copied()
        .find(|a| binds[a.index()].as_str() == key_name(code))
}

/// `Player.controlUp`-style hold test: is `code` the row's key?
///
/// Keyboard-only: the row's mouse names can never match a `KeyCode`. The C#
/// does not have this split — `PlayerInput.KeyboardInput` joins `MouseKeys`
/// onto the scanned list (`PlayerInput.cs:1511-1521`) and feeds the joined
/// list to `KeyConfiguration.Processkey` (`:1539`), so a row rebound to
/// `Mouse1`-`Mouse5` fires `TriggersSet.control*` like any key. Live hold
/// sites therefore use [`is_bound_hold`] and the press-edge sites read
/// [`is_bound_mouse`] / `App::world_mouse_press` (`app/loop.rs`) beside this
/// helper (`c5724`-`c5736`). The remaining keyboard-event-only predicates
/// (`app/loop.rs` `front_movement_key`, `app/flow.rs`
/// `world_load_movement_key`) keep `is_bound` because they test a physical
/// key event, not a held trigger.
pub fn is_bound(binds: &[String; BIND_COUNT], action: Action, code: KeyCode) -> bool {
    binds[action.index()].as_str() == key_name(code)
}

/// The `PlayerInput.MouseKeys` spelling of a mouse button
/// (`PlayerInput.cs:1435-1459`): the left button is `Mouse1`, the right `Mouse2`,
/// the middle `Mouse3`, and the two X buttons `Mouse4`/`Mouse5`
/// (`Back`/`Forward`). The vanilla appends `MouseKeys` to the keyboard scan
/// (`PlayerInput.cs:1521`) and compares the joined list against `KeyStatus`, so
/// these names are ordinary bind strings. `MouseButton::Other` has no `Keys`
/// member and names no row — `MouseKeys` never held more than the five.
pub fn mouse_key_name(button: MouseButton) -> Option<&'static str> {
    match button {
        MouseButton::Left => Some("Mouse1"),
        MouseButton::Right => Some("Mouse2"),
        MouseButton::Middle => Some("Mouse3"),
        MouseButton::Back => Some("Mouse4"),
        MouseButton::Forward => Some("Mouse5"),
        _ => None,
    }
}

/// The mouse half of [`is_bound`]: is `button` this row's bind? A row rebound to
/// `Mouse1`-`Mouse5` fires off the mouse hold like any keyboard key — the
/// vanilla's `KeyStatus` match sees one joined `pressedKeys + MouseKeys` list
/// (`PlayerInput.cs:1506-1521`), not a keyboard-only one.
pub fn is_bound_mouse(binds: &[String; BIND_COUNT], action: Action, button: MouseButton) -> bool {
    mouse_key_name(button).is_some_and(|name| binds[action.index()].as_str() == name)
}

/// The mouse buttons the port tracks as held state (`App::mouse_down`,
/// `App::place_down`, `App::mouse_back_held`, `App::mouse_middle_held`,
/// `App::mouse_forward_held` - the winit button feed in `app/loop.rs`).
///
/// `MouseInput` appends every pressed button to `MouseKeys`
/// (`PlayerInput.cs:1435-1459`: Left `Mouse1`, Right `Mouse2`, Middle
/// `Mouse3`, XButton1 `Mouse4`, XButton2 `Mouse5`) and `KeyboardInput` runs
/// them through the same `Processkey` / `CheckRebindingProcessKeyboard` pass
/// (`:1521-1539`), so all five are ordinary hold inputs here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseHeld {
    pub left: bool,
    pub right: bool,
    pub back: bool,
    pub middle: bool,
    pub forward: bool,
}

/// The `Player.control*` hold test that sees BOTH halves of the vanilla's
/// joined `pressedKeys + MouseKeys` list (`PlayerInput.cs:1506-1521`):
/// `action` is held when any pressed keyboard key is the row's bind OR the
/// tracked mouse button named by the row is down. Replaces the raw
/// `keys.iter().any(is_bound)` at the live hold sites (drain `a19-input-map-1`).
/// Covers all five tracked buttons (Mouse1-Mouse5).
pub fn is_bound_hold<'a>(
    binds: &[String; BIND_COUNT],
    action: Action,
    keys: impl IntoIterator<Item = &'a KeyCode>,
    mouse: MouseHeld,
) -> bool {
    keys.into_iter().any(|k| is_bound(binds, action, *k))
        || (mouse.left && binds[action.index()].as_str() == "Mouse1")
        || (mouse.right && binds[action.index()].as_str() == "Mouse2")
        || (mouse.middle && binds[action.index()].as_str() == "Mouse3")
        || (mouse.back && binds[action.index()].as_str() == "Mouse4")
        || (mouse.forward && binds[action.index()].as_str() == "Mouse5")
}

/// Single-row hold test for the non-`Action` rows (`MapAction` and the
/// profile's `ViewZoomIn`/`ViewZoomOut` strings): held when a pressed keyboard
/// key is the bind OR the mouse button the bind names is down.
/// `PlayerInput.KeyboardInput` joins `MouseKeys` onto the pressed keys
/// (`PlayerInput.cs:1511-1521`) and feeds the joined list to
/// `KeyConfiguration.Processkey` (`:1539`), so `Mouse1`-`Mouse5` rebinds fire
/// like keys (c2220).
pub fn bind_name_held<'a>(
    name: &str,
    keys: impl IntoIterator<Item = &'a KeyCode>,
    mouse: MouseHeld,
) -> bool {
    parse_key(name).is_some_and(|k| keys.into_iter().any(|pressed| *pressed == k))
        || (mouse.left && name == "Mouse1")
        || (mouse.right && name == "Mouse2")
        || (mouse.middle && name == "Mouse3")
        || (mouse.back && name == "Mouse4")
        || (mouse.forward && name == "Mouse5")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default table is the vanilla's own seed, in the vanilla's own
    /// declaration order (`Main.cs:2161-2187`) — `cUp = "W"`, `cLeft = "A"`,
    /// `cDown = "S"`, `cRight = "D"`, and `cSmart` is **LeftControl** while
    /// `cTorch` is **LeftShift** (the port had them swapped).
    #[test]
    fn the_default_binds_are_the_c_sharp_seed() {
        let b = default_binds();
        // The menuMode 27 row order (`Main.cs:51866-51870`): Up, Down, Left,
        // Right — so the table reads `W, S, A, D`.
        assert_eq!(b[0], "W");
        assert_eq!(b[1], "S");
        assert_eq!(b[2], "A");
        assert_eq!(b[3], "D");
        assert_eq!(b[Action::Up.index()], "W");
        assert_eq!(b[Action::Left.index()], "A");
        assert_eq!(b[Action::Down.index()], "S");
        assert_eq!(b[Action::Right.index()], "D");
        assert_eq!(b[Action::Jump.index()], "Space");
        // `cThrowItem = "T"` (`Main.cs:2171`; `ResetKeyBindings` :53916). The
        // fresh-config legacy block binds `KeyStatus["Throw"] = { cThrowItem }`
        // (`Main.cs:4838-4865`).
        assert_eq!(b[Action::Throw.index()], "T", "cThrowItem defaults to T");
        assert_eq!(b[Action::QuickHeal.index()], "H");
        assert_eq!(b[Action::QuickMana.index()], "J");
        assert_eq!(b[Action::QuickBuff.index()], "B");
        assert_eq!(b[Action::Hook.index()], "E");
        assert_eq!(b[Action::Torch.index()], "LeftShift");
        assert_eq!(b[Action::Inventory.index()], "Escape");
        assert_eq!(b[Action::Smart.index()], "LeftControl");
        assert_eq!(b[Action::Mount.index()], "R");
        // The map rows (`Main.cs:2233-2243`).
        let m = default_map_binds();
        assert_eq!(m[MapAction::Style.index()], "Tab");
        assert_eq!(m[MapAction::Full.index()], "M");
        assert_eq!(m[MapAction::ZoomIn.index()], "Add");
        assert_eq!(m[MapAction::ZoomOut.index()], "Subtract");
        assert_eq!(m[MapAction::AlphaUp.index()], "PageUp");
        assert_eq!(m[MapAction::AlphaDown.index()], "PageDown");
    }

    /// Every default name parses back to the key it names, and the name of that
    /// key is the same string — the round trip the settings screen relies on.
    #[test]
    fn every_default_name_round_trips() {
        for name in default_binds()
            .iter()
            .chain(default_map_binds().iter())
            .filter(|name| !name.is_empty())
        {
            let code = parse_key(name).unwrap_or_else(|| panic!("{name} parses"));
            assert_eq!(&key_name(code), name, "{name} round-trips");
        }
    }

    /// The 1.4.6.2 default keyboard profile binds `"Throw"` to `T`:
    /// `cThrowItem = "T"` (`Main.cs:2171`) and on a fresh config
    /// `LastLaunchedVersion` is absent (currentValue stays 0 <= 162), so the
    /// legacy `LoadSettings` block writes `KeyStatus["Throw"] = { cThrowItem }`
    /// (`Main.cs:4838-4865`), even though `PlayerInput.Reset(Redigit, Keyboard)`
    /// (`PlayerInput.cs:2089-2126`) has no `KeyStatus["Throw"].Add`. The port's
    /// gameplay default, its `Settings::default` seed, and the menuMode 27 row
    /// (`Main.cs:51868`, `:51880`) must all agree: T throws, and the `Throw`
    /// row shows `T`.
    #[test]
    fn c0661_throw_binds_t_in_the_default_keyboard_profile() {
        let b = default_binds();
        assert_eq!(b[Action::Throw.index()], "T");
        assert!(is_bound(&b, Action::Throw, KeyCode::KeyT), "T throws");
        assert_eq!(action_for(&b, KeyCode::KeyT), Some(Action::Throw), "T is the Throw row");
        // Settings::default seeds from this one table (`settings.rs`).
        let s = crate::settings::Settings::default();
        assert_eq!(s.keybinds[Action::Throw.index()], "T");
        // The Manage Controls preset table omits "Throw" as the C# preset does.
        use crate::input_profiles::{preset_adds, InputMode, PresetProfiles};
        for style in [
            PresetProfiles::Redigit,
            PresetProfiles::Yoraiz0r,
            PresetProfiles::ConsolePs,
            PresetProfiles::ConsoleXBox,
        ] {
            assert!(
                preset_adds(style, InputMode::Keyboard)
                    .iter()
                    .all(|(trigger, _)| *trigger != "Throw"),
                "{style:?}: the preset never binds Throw"
            );
        }
    }

    /// The lookup is by name, so a rebind moves the action with it.
    #[test]
    fn a_rebind_moves_the_action() {
        let mut b = default_binds();
        assert_eq!(action_for(&b, KeyCode::KeyM), None, "M is not a gameplay row");
        b[Action::Inventory.index()] = "M".into();
        assert_eq!(action_for(&b, KeyCode::KeyM), Some(Action::Inventory));
        assert_eq!(action_for(&b, KeyCode::Escape), None, "Escape is free now");
        // The map table is separate: M is still the fullscreen map.
        let m = default_map_binds();
        assert_eq!(map_action_for(&m, KeyCode::KeyM), Some(MapAction::Full));
    }

    /// A mouse rebind is resolved by the same row string `is_bind_name` accepts
    /// (`PlayerInput.cs:1437-1457`), so `Mouse1`/`Mouse2` are not dead names.
    #[test]
    fn a_mouse_rebind_resolves_by_name() {
        let mut b = default_binds();
        assert!(is_bind_name("Mouse1"));
        assert!(!is_bound_mouse(&b, Action::Jump, MouseButton::Left));
        b[Action::Jump.index()] = "Mouse1".into();
        assert!(is_bound_mouse(&b, Action::Jump, MouseButton::Left));
        assert!(!is_bound_mouse(&b, Action::Jump, MouseButton::Right));
        assert_eq!(mouse_key_name(MouseButton::Right), Some("Mouse2"));
        assert_eq!(mouse_key_name(MouseButton::Other(9)), None);
    }

    /// An unparseable row binds nothing rather than panicking.
    #[test]
    fn a_garbage_row_binds_nothing() {
        let mut b = default_binds();
        b[Action::Jump.index()] = "NotAKey".into();
        assert_eq!(action_for(&b, KeyCode::Space), None);
        assert_eq!(parse_key("NotAKey"), None);
    }

    /// c0663 — `PlayerInput.MouseKeys` names all five buttons
    /// (`PlayerInput.cs:1435-1459`), and `is_bind_name` already accepts every
    /// one of them, so a `Mouse3`/`Mouse5` row is a valid bind string and
    /// resolves through `is_bound_mouse` / `is_bound_hold` (`MouseHeld`
    /// carries middle/forward, fed by the winit handler in `app/loop.rs`).
    #[test]
    fn c0663_mouse_key_names_cover_all_five_buttons() {
        assert_eq!(mouse_key_name(MouseButton::Left), Some("Mouse1"));
        assert_eq!(mouse_key_name(MouseButton::Right), Some("Mouse2"));
        assert_eq!(mouse_key_name(MouseButton::Middle), Some("Mouse3"));
        assert_eq!(mouse_key_name(MouseButton::Back), Some("Mouse4"));
        assert_eq!(mouse_key_name(MouseButton::Forward), Some("Mouse5"));
        assert_eq!(mouse_key_name(MouseButton::Other(9)), None);
        for name in ["Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5"] {
            assert!(is_bind_name(name), "{name} is a bind name");
        }
        assert!(!is_bind_name("Mouse6"));
        let mut b = default_binds();
        b[Action::Jump.index()] = "Mouse3".into();
        assert!(is_bound_mouse(&b, Action::Jump, MouseButton::Middle));
        assert!(!is_bound_mouse(&b, Action::Jump, MouseButton::Forward));
        b[Action::Jump.index()] = "Mouse5".into();
        assert!(is_bound_mouse(&b, Action::Jump, MouseButton::Forward));
    }

    /// c0662 — the tracked mouse half of `is_bound_hold` maps the mouse
    /// buttons Mouse1-Mouse5 to the named button (`PlayerInput.cs:1435-1459`
    /// joined list), and a keyboard key of another row never fires it.
    #[test]
    fn c0662_is_bound_hold_matches_the_tracked_mouse_buttons_by_name() {
        let mut b = default_binds();
        b[Action::Torch.index()] = "Mouse1".into();
        // KeyQ is bound to no default row, so the keyboard half stays quiet.
        let idle = [KeyCode::KeyQ];
        assert!(is_bound_hold(
            &b, Action::Torch, idle.iter(), MouseHeld { left: true, ..Default::default() }
        ));
        assert!(!is_bound_hold(
            &b, Action::Torch, idle.iter(), MouseHeld { right: true, ..Default::default() }
        ));
        assert!(!is_bound_hold(
            &b, Action::Torch, [KeyCode::KeyE].iter(), MouseHeld::default()
        ));
        b[Action::Hook.index()] = "Mouse2".into();
        assert!(is_bound_hold(
            &b, Action::Hook, idle.iter(), MouseHeld { right: true, ..Default::default() }
        ));
        b[Action::Jump.index()] = "Mouse4".into();
        assert!(is_bound_hold(
            &b, Action::Jump, idle.iter(), MouseHeld { back: true, ..Default::default() }
        ));
        b[Action::Jump.index()] = "Mouse3".into();
        assert!(is_bound_hold(
            &b, Action::Jump, idle.iter(), MouseHeld { middle: true, ..Default::default() }
        ));
        assert!(!is_bound_hold(
            &b, Action::Jump, idle.iter(), MouseHeld { forward: true, ..Default::default() }
        ));
        b[Action::Jump.index()] = "Mouse5".into();
        assert!(is_bound_hold(
            &b, Action::Jump, idle.iter(), MouseHeld { forward: true, ..Default::default() }
        ));
    }

    /// c5721/c5722 — the empty string is a valid bind value (an unbound row):
    /// C# stores `KeyStatus["Up"] = { "" }` for a legacy `KeyUp = ""` row
    /// (`Main.cs:4840-4859`) and keeps a Manage-Controls unbind empty across a
    /// restart (`PlayerInputProfile.ReadPreferences` into `PresetProfiles.None`),
    /// so the settings round trip must not revert an empty row to the default.
    #[test]
    fn c5722_empty_bind_is_valid_and_round_trips() {
        assert!(is_bind_name(""));
        assert!(is_bind_name("  "));
        assert!(!is_bind_name("NotAKey"));
        let mut s = crate::settings::Settings::default();
        s.keybinds[Action::Jump.index()] = String::new();
        let back = crate::settings::Settings::parse(&s.to_json());
        assert_eq!(back.keybinds[Action::Jump.index()], "");
        assert!(!is_bound(&back.keybinds, Action::Jump, KeyCode::Space));
        // A legacy vanilla config row with an empty value unbinds the action.
        let back = crate::settings::Settings::parse("{\n  \"KeyUp\": \"\"\n}");
        assert_eq!(back.keybinds[Action::Up.index()], "");
        assert!(!is_bound(&back.keybinds, Action::Up, KeyCode::KeyW));
        assert_eq!(action_for(&back.keybinds, KeyCode::KeyW), None);
    }
}
