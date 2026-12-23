//! The keybinding settings rows — W4-d83 (research/18b rows 40-44):
//! `UIKeybindingCycleListItem` (`UIKeybindingCycleListItem.cs:10-49`),
//! `UIKeybindingListItem` (`UIKeybindingListItem.cs:12-187`),
//! `UIKeybindingSimpleListItem` (`UIKeybindingSimpleListItem.cs:9-41`),
//! `UIKeybindingSliderItem` (`UIKeybindingSliderItem.cs:11-111`) and
//! `UIKeybindingToggleListItem` (`UIKeybindingToggleListItem.cs:10-57`).
//!
//! All five draw the same settings-row chrome: a `Utils.DrawSettingsPanel`
//! strip (`Utils.cs:2764-2767` → `DrawPanel(tex, 2, 0)`, the
//! `panel::separator_rects` three-piece geometry) at `Width + 1`, a 0.8-scale
//! `FontAssets.ItemStack` title at `(X + 8, Y + 2 + 6)` and a right-aligned
//! value. The shared colour pair is ported once ([`row_base_color`] /
//! [`row_panel_tint`]) — the house rule since the 2026-11-01 refactor. The
//! text draws themselves ride `ChatManager.DrawColorCodedStringWithShadow`;
//! this module carries the state machines + geometry as pure code.

use super::char_creation::lerp_rgb;
use super::color::multiply_rgba;

/// `InputMode` (`GameInput/InputMode.cs:3-10`) — the five profile slots a
/// keybinding row reads/writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMode {
    Keyboard,
    KeyboardUi,
    Mouse,
    XBoxGamepad,
    XBoxGamepadUi,
}

impl InputMode {
    /// The gamepad pair (`UIKeybindingListItem.cs:81-84`, `:99-100`): the value
    /// text is glyph tags and the row shifts the value up 3 px.
    pub fn is_gamepad(self) -> bool {
        matches!(self, Self::XBoxGamepad | Self::XBoxGamepadUi)
    }
}

/// The shared `baseColor` (`UIKeybindingListItem.cs:53-61`,
/// `UIKeybindingCycleListItem.cs:33`, `UIKeybindingSimpleListItem.cs:29`,
/// `UIKeybindingToggleListItem.cs:43-45`, `UIKeybindingSliderItem.cs:80-82`):
/// `Lerp(listening ? Gold : (hover ? White : Silver), White, hover ? 0.5 : 0)`.
/// The toggle/slider rows' `(0 != 0) ? Gold` arm is dead — they pass
/// `listening = false`.
pub fn row_base_color(hovering: bool, listening: bool) -> [u8; 4] {
    let gold = [255, 215, 0, 255]; // `Color.Gold`
    let silver = [192, 192, 192, 255]; // `Color.Silver`
    let white = [255, 255, 255, 255];
    let base = if listening {
        gold
    } else if hovering {
        white
    } else {
        silver
    };
    lerp_rgb(base, white, if hovering { 0.5 } else { 0.0 })
}

/// The shared panel tint (`UIKeybindingListItem.cs:62` and siblings):
/// `hover ? _color : _color.MultiplyRGBA(new Color(180, 180, 180))` — the
/// resting rows dim through the byte-product multiply (`Utils.cs:2108-2111`;
/// the 3-byte ctor's alpha is 255, so alpha survives).
pub fn row_panel_tint(color: [u8; 4], hovering: bool) -> [u8; 4] {
    if hovering {
        color
    } else {
        multiply_rgba(color, [180, 180, 180, 255])
    }
}

/// The shared row geometry (`UIKeybindingListItem.cs:45-48`, `:65-67`, `:80-84` and
/// siblings): panel width `Width + 1`, title at `(X + 8, Y + 2 + 6)`, value
/// right-aligned at `(X + Width - stringW - 10, Y + 2 + 6)` with the gamepad
/// pair shifting the value `(0, -3)`. Text scale 0.8 (`Vector2(0.8f)`).
pub struct RowGeometry {
    /// `num2` — the `DrawSettingsPanel` width (`:48`).
    pub panel_width: f32,
    /// The title's draw position (`:65-67`).
    pub title_pos: [f32; 2],
    /// The value's draw position (`:80-84`); `value_width` is the measured
    /// `ChatManager.GetStringSize(..., 0.8).X`.
    pub value_pos: [f32; 2],
}

/// The row layout for a rect `[x, y, w, h]` (the `GetDimensions()` floats).
/// `gamepad` applies the `(0, -3)` value shift (`UIKeybindingListItem.cs:81-84`;
/// the other rows never shift — pass `false`).
pub fn row_geometry(rect: [f32; 4], value_width: f32, gamepad: bool) -> RowGeometry {
    let num = 6.0; // `float num = 6f`
    let mut value_pos = [rect[0] + rect[2] - value_width - 10.0, rect[1] + 2.0 + num];
    if gamepad {
        value_pos[1] -= 3.0; // `position += new Vector2(0f, -3f)`
    }
    RowGeometry {
        panel_width: rect[2] + 1.0,
        title_pos: [rect[0] + 8.0, rect[1] + 2.0 + num],
        value_pos,
    }
}

/// `GlyphTagHandler.GenerateTag(string)` (`GlyphTagHandler.cs:286-293`) over
/// the static `GlyphIndexes` table (`:160-260`): a known button name becomes
/// `[g:index]`, anything else passes through. `GenerateTag(int)` (`:280-284`)
/// formats `[g:{index}]`.
pub fn glyph_tag(keyname: &str) -> String {
    let index = match keyname {
        "A" => 0,
        "B" => 1,
        "X" => 2,
        "Y" => 3,
        "Back" => 4,
        "Start" => 5,
        "LeftShoulder" => 6,
        "RightShoulder" => 7,
        "LeftTrigger" => 8,
        "RightTrigger" => 9,
        "LeftStick" => 10,
        "RightStick" => 11,
        "RightStickAxis" => 12,
        "DPadRight" => 13,
        "DPadLeft" => 14,
        "DPadDown" => 15,
        "DPadUp" => 16,
        "LeftThumbstickLeft" => 17,
        "LeftThumbstickRight" => 18,
        "LeftThumbstickUp" => 19,
        "LeftThumbstickDown" => 20,
        "RightThumbstickLeft" => 21,
        "RightThumbstickRight" => 22,
        "RightThumbstickUp" => 23,
        "RightThumbstickDown" => 24,
        "LR" => 25,
        _ => return keyname.to_string(), // `:292` the miss returns the name
    };
    format!("[g:{index}]") // `GenerateTag(int)`, `:280-284`
}

/// `UIKeybindingCycleListItem` (`UIKeybindingCycleListItem.cs:10-49`),
/// research/18b row 40 (W4-d83): the title/value cycle row (the cursor-colour
/// style cycler etc.). The two `Func<string>` seeds are the caller's; the port
/// carries the ctor's `"???"` fallbacks and the draw plan. The
/// `position.X -= 17f` at `:41` is **dead** — `:44` reassigns the position
/// before the value draws; not ported.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeybindingCycleRow {
    /// `_color` (`:12`, ctor `:20`) — the row's panel colour.
    pub color: [u8; 4],
}

impl KeybindingCycleRow {
    /// The ctor's colour half (`:18-23`). A null `getTitle`/`getValue` reads
    /// `"???"` (`:21-22`) — [`Self::text_or_placeholder`] mirrors the fallback.
    pub fn new(color: [u8; 4]) -> Self {
        Self { color }
    }

    /// The null-function fallback (`:21-22`): `None` (a null `Func`) reads
    /// `"???"`.
    pub fn text_or_placeholder(text: Option<&str>) -> &str {
        text.unwrap_or("???")
    }

    /// The `DrawSelf` plan (`:25-48`): the shared chrome plus the value's
    /// `GlyphsScale = 0.85` window (`:45-47` — the title draws at scale 1,
    /// only the value's glyphs shrink, then the static resets to 1).
    pub fn draw_plan(&self, rect: [f32; 4], hovering: bool, value_width: f32) -> CycleDraw {
        CycleDraw {
            geometry: row_geometry(rect, value_width, false),
            base_color: row_base_color(hovering, false),
            panel_tint: row_panel_tint(self.color, hovering),
            value_glyphs_scale: 0.85,
        }
    }
}

/// The cycle row's draw outputs (`UIKeybindingCycleListItem.cs:29-47`).
pub struct CycleDraw {
    pub geometry: RowGeometry,
    pub base_color: [u8; 4],
    pub panel_tint: [u8; 4],
    /// `GlyphTagHandler.GlyphsScale` while the value draws (`:45`); the
    /// caller restores 1 after (`:47`).
    pub value_glyphs_scale: f32,
}

/// `UIKeybindingListItem` (`UIKeybindingListItem.cs:12-187`), research/18b
/// row 41 (W4-d83): the rebindable key row. The port carries the click
/// listen-latch, `GenInput`'s join, `GetFriendlyName`'s key table and the
/// draw's listening/empty-text colour arms; `PlayerInput.ListenFor` itself
/// is the caller's (the input-capture machine is unported).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeybindingRow {
    /// `_keybind` (`:18`) — the trigger name.
    pub keybind: String,
    /// `_inputmode` (`:14`).
    pub mode: InputMode,
    /// `_color` (`:16`).
    pub color: [u8; 4],
}

impl KeybindingRow {
    /// The ctor (`:20-26`): the fields plus the `OnLeftClick` subscription
    /// (the caller wires [`Self::on_click`]).
    pub fn new(keybind: &str, mode: InputMode, color: [u8; 4]) -> Self {
        Self {
            keybind: keybind.to_string(),
            mode,
            color,
        }
    }

    /// `OnClickMethod` (`:28-41`): clicking the row that is *already*
    /// listening does nothing; otherwise `ListenFor(AllowEditing ? _keybind
    /// : null, _inputmode)`. Returns the trigger to listen for (`None` =
    /// the null cancel-listen), or `None` when the click is swallowed —
    /// the caller distinguishes via the returned `Option<Option<&str>>`.
    pub fn on_click<'a>(
        &'a self,
        listening_trigger: Option<&str>,
        allow_editing: bool,
    ) -> Option<Option<&'a str>> {
        if listening_trigger == Some(self.keybind.as_str()) {
            return None; // `:30` — already listening: no re-arm
        }
        Some(if allow_editing {
            Some(self.keybind.as_str()) // `:34`
        } else {
            None // `:38` ListenFor(null)
        })
    }

    /// `GenInput` (`:90-122`): an empty bind list reads `""`; the gamepad
    /// pair joins glyph tags with `/`, keyboard/mouse join the raw names
    /// with `/`.
    pub fn gen_input(&self, keys: &[String]) -> String {
        if keys.is_empty() {
            return String::new(); // `:92-95`
        }
        let mut text = if self.mode.is_gamepad() {
            glyph_tag(&keys[0]) // `:102`
        } else {
            keys[0].clone() // `:113`
        };
        for key in &keys[1..] {
            text.push('/');
            if self.mode.is_gamepad() {
                text.push_str(&glyph_tag(key)); // `:105`
            } else {
                text.push_str(key); // `:116`
            }
        }
        text
    }

    /// `GetFriendlyName` (`:124-186`): the trigger → localized label table;
    /// an unmapped trigger shows its own name (`:184`).
    pub fn friendly_name(&self) -> String {
        let menu = crate::lang::menu;
        let ui = crate::lang::text;
        match self.keybind.as_str() {
            "MouseLeft" => menu(162),
            "MouseRight" => menu(163),
            "Up" => menu(148),
            "Down" => menu(149),
            "Left" => menu(150),
            "Right" => menu(151),
            "Jump" => menu(152),
            "Throw" => menu(153),
            "Inventory" => menu(154),
            "Grapple" => menu(155),
            "SmartSelect" => menu(160),
            "SmartCursor" => menu(161),
            "QuickMount" => menu(158),
            "QuickHeal" => menu(159),
            "QuickMana" => menu(156),
            "QuickBuff" => menu(157),
            "MapZoomIn" => menu(168),
            "MapZoomOut" => menu(169),
            "MapAlphaUp" => menu(171),
            "MapAlphaDown" => menu(170),
            "MapFull" => menu(173),
            "MapStyle" => menu(172),
            "Hotbar1" => menu(176),
            "Hotbar2" => menu(177),
            "Hotbar3" => menu(178),
            "Hotbar4" => menu(179),
            "Hotbar5" => menu(180),
            "Hotbar6" => menu(181),
            "Hotbar7" => menu(182),
            "Hotbar8" => menu(183),
            "Hotbar9" => menu(184),
            "Hotbar10" => menu(185),
            "HotbarMinus" => menu(174),
            "HotbarPlus" => menu(175),
            "DpadRadial1" => menu(186),
            "DpadRadial2" => menu(187),
            "DpadRadial3" => menu(188),
            "DpadRadial4" => menu(189),
            "RadialHotbar" => menu(190),
            "RadialQuickbar" => menu(244),
            "DpadSnap1" => menu(191),
            "DpadSnap2" => menu(192),
            "DpadSnap3" => menu(193),
            "DpadSnap4" => menu(194),
            "LockOn" => menu(231),
            "ViewZoomIn" => ui("UI.ZoomIn"),
            "ViewZoomOut" => ui("UI.ZoomOut"),
            "ToggleCreativeMenu" => ui("UI.ToggleCreativeMenu"),
            "Loadout1" => ui("UI.Loadout1"),
            "Loadout2" => ui("UI.Loadout2"),
            "Loadout3" => ui("UI.Loadout3"),
            "Dash" => ui("UI.Dash"),
            "NextLoadout" => ui("UI.NextLoadout"),
            "PreviousLoadout" => ui("UI.PreviousLoadout"),
            "ArmorSetAbility" => ui("UI.ArmorSetAbility"),
            "ToggleCameraMode" => ui("UI.ToggleCameraMode"),
            _ => self.keybind.clone(), // `:184`
        }
    }

    /// The `DrawSelf` plan (`:43-88`): the listening flag swaps the title
    /// base to Gold; an empty bind text reads `Lang.menu[195]` ("Unbound")
    /// whose VALUE dims to `(80, 80, 80)` unless listening (the title keeps
    /// its colour, `:67` before `:76`); the gamepad pair shifts the value up
    /// 3 and draws its glyphs at 0.85.
    pub fn draw_plan(
        &self,
        rect: [f32; 4],
        hovering: bool,
        listening: bool,
        keys: &[String],
        value_width: f32,
    ) -> KeybindDraw {
        let base_color = row_base_color(hovering, listening); // `:53-61`
        let mut value_color = base_color;
        let mut text = self.gen_input(keys); // `:70`
        if text.is_empty() {
            text = crate::lang::menu(195); // `:73`
            if !listening {
                // `:76` - only the VALUE turns (80,80,80); the title keeps
                // the `:67` colour it was drawn with.
                value_color = [80, 80, 80, 255];
            }
        }
        KeybindDraw {
            geometry: row_geometry(rect, value_width, self.mode.is_gamepad()),
            base_color,
            value_color,
            panel_tint: row_panel_tint(self.color, hovering),
            text,
            value_glyphs_scale: 0.85, // `:85`
        }
    }
}

/// The key row's draw outputs (`UIKeybindingListItem.cs:50-87`).
pub struct KeybindDraw {
    pub geometry: RowGeometry,
    /// The title's colour (`:67` - drawn BEFORE the empty-bind fallback).
    pub base_color: [u8; 4],
    /// The value's colour (`:86`); dims to (80,80,80) on an unbound,
    /// non-listening row (`:76`), while the title keeps `base_color`.
    pub value_color: [u8; 4],
    pub panel_tint: [u8; 4],
    /// The value string after the empty-bind fallback (`:70-78`).
    pub text: String,
    pub value_glyphs_scale: f32,
}

/// `UIKeybindingSimpleListItem` (`UIKeybindingSimpleListItem.cs:9-41`),
/// research/18b row 42 (W4-d83): the centred single-text row (the "Reset to
/// Default" buttons). `DrawSettings2Panel` (`Utils.cs:2769-2772`) is the
/// identical `DrawPanel(SettingsPanel, 2, 0)` call — same chrome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeybindingSimpleRow {
    /// `_color` (`:11`, ctor `:17`).
    pub color: [u8; 4],
}

impl KeybindingSimpleRow {
    /// The ctor's colour half (`:15-19`); the null `getText` reads `"???"`
    /// (`:18`) — [`KeybindingCycleRow::text_or_placeholder`] mirrors it.
    pub fn new(color: [u8; 4]) -> Self {
        Self { color }
    }

    /// The `DrawSelf` plan (`:21-40`): the shared chrome, but the text is
    /// **centred** — `X = dimensions.X + Width/2 - stringSize.X/2` (`:38`),
    /// y stays `Y + 2 + 6`. No glyph-scale window, no right-edge value.
    pub fn draw_plan(&self, rect: [f32; 4], hovering: bool, text_width: f32) -> SimpleDraw {
        SimpleDraw {
            panel_width: rect[2] + 1.0, // `:26`
            text_pos: [
                rect[0] + rect[2] / 2.0 - text_width / 2.0, // `:38` float halves
                rect[1] + 2.0 + 6.0,                        // `:35`
            ],
            base_color: row_base_color(hovering, false), // `:29`
            panel_tint: row_panel_tint(self.color, hovering), // `:31`
        }
    }
}

/// The simple row's draw outputs (`UIKeybindingSimpleListItem.cs:26-38`).
pub struct SimpleDraw {
    pub panel_width: f32,
    pub text_pos: [f32; 2],
    pub base_color: [u8; 4],
    pub panel_tint: [u8; 4],
}

/// `UIKeybindingSliderItem` (`UIKeybindingSliderItem.cs:11-111`), research/18b
/// row 43 (W4-d83): a settings row whose value is a `DrawValueBar` slider.
/// The row *drives* the shared `IngameOptions.rightHover`/`rightLock` statics
/// (`ingame_options.rs`'s fields) — the port takes them by `&mut` so the
/// window's other bars see the same state. The dead `(0 != 0) ? Gold` arm
/// (`:74`) never fires; the base colour is the shared hover pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeybindingSliderRow {
    /// `_color` (`:13`).
    pub color: [u8; 4],
    /// `_sliderIDInPage` (`:23`, ctor `:39`) — this row's bar id.
    pub slider_id: i32,
}

/// The slider row's per-frame outputs (`UIKeybindingSliderItem.cs:42-110`).
pub struct SliderDraw {
    /// `num2` (`:46-59`): 0 free, 1 this row locked, 2 another row locked —
    /// the `DrawValueBar` state argument (`:93`).
    pub bar_state: i32,
    /// `flag` (`:63-71`): the effective hover after the lock overrides.
    pub flag: bool,
    pub base_color: [u8; 4],
    pub panel_tint: [u8; 4],
    /// The title position (`:86-87`).
    pub title_pos: [f32; 2],
    /// `IngameOptions.valuePosition` (`:91-92`): `(X + W - 10, Y + 10 + 6)` —
    /// note **+10**, not the +2 of the text rows.
    pub value_position: [f32; 2],
    /// `:97-100`: fire `_SlideKeyboardAction(value)` this frame.
    pub slide_keyboard: bool,
    /// `:106-109`: fire `_SlideGamepadAction()` this frame.
    pub slide_gamepad: bool,
}

impl KeybindingSliderRow {
    /// The ctor's state half (`:27-40`); the null `Func`/`Action` fallbacks
    /// (`"???"`, `0f`, no-ops) are the caller's defaults.
    pub fn new(color: [u8; 4], slider_id: i32) -> Self {
        Self { color, slider_id }
    }

    /// One `DrawSelf` pass (`:42-110`) against the shared bar statics.
    /// `in_bar` is `IngameOptions.inBar` after the caller's `DrawValueBar`
    /// (`:94`); `mouse_left_trigger` is `PlayerInput.Triggers.Current.MouseLeft`
    /// (`:97`, the *trigger*, not `Main.mouseLeft` which gates the unlock).
    pub fn draw_frame(
        &self,
        rect: [f32; 4],
        hovering: bool,
        mouse_left: bool,
        mouse_left_trigger: bool,
        allow_editing: bool,
        using_gamepad: bool,
        in_bar: bool,
        right_hover: &mut i32,
        right_lock: &mut i32,
    ) -> SliderDraw {
        *right_hover = -1; // `:47`
        if !mouse_left {
            *right_lock = -1; // `:48-51`
        }
        let bar_state = if *right_lock == self.slider_id {
            1 // `:52-55`
        } else if *right_lock != -1 {
            2 // `:56-59`
        } else {
            0
        };
        let mut flag = hovering; // `:63`
        if bar_state == 1 {
            flag = true; // `:64-67`
        }
        if bar_state == 2 {
            flag = false; // `:68-71`
        }
        let mut slide_keyboard = false;
        if in_bar || *right_lock == self.slider_id {
            *right_hover = self.slider_id; // `:94-96`
            if mouse_left_trigger && allow_editing && !using_gamepad && *right_lock == self.slider_id
            {
                slide_keyboard = true; // `:97-100`
            }
        }
        if *right_hover != -1 && *right_lock == -1 {
            *right_lock = *right_hover; // `:102-105`
        }
        SliderDraw {
            bar_state,
            flag,
            base_color: row_base_color(flag, false), // `:73-82`
            panel_tint: row_panel_tint(self.color, flag), // `:83`
            title_pos: [rect[0] + 8.0, rect[1] + 2.0 + 6.0], // `:86-87`
            value_position: [rect[0] + rect[2] - 10.0, rect[1] + 10.0 + 6.0], // `:91-92`
            slide_keyboard,
            slide_gamepad: hovering && allow_editing, // `:106-109` — the RAW hover
        }
    }
}

/// `UIKeybindingToggleListItem` (`UIKeybindingToggleListItem.cs:10-57`),
/// research/18b row 44 (W4-d83): the on/off row with the `Settings_Toggle`
/// two-frame switch on the right edge. The dead `(0 != 0) ? Gold` arm
/// (`:37`) never fires; the `X -= 17` at `:52` is dead too (the toggle's
/// position is rebuilt at `:55`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeybindingToggleRow {
    /// `_color` (`:12`).
    pub color: [u8; 4],
}

/// The toggle row's draw outputs (`UIKeybindingToggleListItem.cs:30-55`).
pub struct ToggleDraw {
    pub panel_width: f32,
    pub title_pos: [f32; 2],
    pub base_color: [u8; 4],
    pub panel_tint: [u8; 4],
    /// The `Settings_Toggle` source frame (`:53`): half the sheet minus the
    /// 2 px seam, **integer** division; the on frame starts 2 px further
    /// right (`(W-2)/2 + 2`).
    pub toggle_src: [i32; 4],
    /// The toggle's draw position (`:55`): `(X + W - frameW - 10, Y + 2 + 6)`,
    /// scale 1, `Color.White` — the toggle never dims with the row.
    pub toggle_pos: [f32; 2],
}

impl KeybindingToggleRow {
    /// The ctor's colour half (`:20-26`); the null fallbacks read `"???"`
    /// and `false` (`:24-25`).
    pub fn new(color: [u8; 4]) -> Self {
        Self { color }
    }

    /// The `DrawSelf` plan (`:28-56`). `toggle_size` is the `Settings_Toggle`
    /// sheet's `[w, h]` in pixels.
    pub fn draw_plan(
        &self,
        rect: [f32; 4],
        hovering: bool,
        is_on: bool,
        toggle_size: [i32; 2],
    ) -> ToggleDraw {
        let half = (toggle_size[0] - 2) / 2; // `:53` integer division
        let src = [if is_on { half + 2 } else { 0 }, 0, half, toggle_size[1]];
        ToggleDraw {
            panel_width: rect[2] + 1.0,                              // `:33`
            title_pos: [rect[0] + 8.0, rect[1] + 2.0 + 6.0],         // `:49-50`
            base_color: row_base_color(hovering, false),             // `:43-45`
            panel_tint: row_panel_tint(self.color, hovering),        // `:46`
            toggle_src: src,
            toggle_pos: [
                rect[0] + rect[2] - src[2] as f32 - 10.0, // `:54-55`
                rect[1] + 2.0 + 6.0,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shared colour pair (`UIKeybindingListItem.cs:53-62`): rest is
    /// Silver and the panel dims through MultiplyRGBA(180); hover bases
    /// White (the lerp to White is a no-op) and the panel keeps its colour;
    /// listening bases Gold → Lerp(Gold, White, 0.5) = (255,235,127).
    #[test]
    fn the_row_colour_pair_matches_the_lerps_and_multiply() {
        assert_eq!(row_base_color(false, false), [192, 192, 192, 255]);
        assert_eq!(row_base_color(true, false), [255, 255, 255, 255]);
        assert_eq!(row_base_color(false, true), [255, 215, 0, 255]);
        assert_eq!(row_base_color(true, true), [255, 235, 127, 255]);
        let inv = [63, 65, 151, 255];
        assert_eq!(row_panel_tint(inv, true), inv);
        assert_eq!(row_panel_tint(inv, false), [44, 45, 106, 255]);
    }

    /// The row geometry (`UIKeybindingCycleListItem.cs:27-44`): panel width
    /// W+1, title (X+8, Y+8), value right-aligned at X+W-strW-10; the
    /// gamepad shift is -3 on y only (`UIKeybindingListItem.cs:81-84`).
    #[test]
    fn the_row_geometry_walks_the_shared_constants() {
        let g = row_geometry([100.0, 50.0, 400.0, 30.0], 60.0, false);
        assert_eq!(g.panel_width, 401.0);
        assert_eq!(g.title_pos, [108.0, 58.0]);
        assert_eq!(g.value_pos, [430.0, 58.0]);
        let gp = row_geometry([100.0, 50.0, 400.0, 30.0], 60.0, true);
        assert_eq!(gp.value_pos, [430.0, 55.0]);
    }

    /// `GenInput` (`UIKeybindingListItem.cs:90-122`): empty → "", keyboard
    /// joins raw names, gamepad joins glyph tags; unknown gamepad names pass
    /// through (`GlyphTagHandler.cs:292`).
    #[test]
    fn gen_input_joins_names_or_glyph_tags_per_mode() {
        let kb = KeybindingRow::new("Jump", InputMode::Keyboard, [63, 65, 151, 255]);
        assert_eq!(kb.gen_input(&[]), "");
        assert_eq!(kb.gen_input(&["Space".into()]), "Space");
        assert_eq!(kb.gen_input(&["Space".into(), "W".into()]), "Space/W");
        let gp = KeybindingRow::new("Jump", InputMode::XBoxGamepad, [63, 65, 151, 255]);
        assert_eq!(gp.gen_input(&["A".into(), "LR".into()]), "[g:0]/[g:25]");
        assert_eq!(gp.gen_input(&["Mystery".into()]), "Mystery");
        assert_eq!(glyph_tag("RightThumbstickDown"), "[g:24]");
    }

    /// `OnClickMethod` (`:28-41`): the already-listening click is swallowed;
    /// editing arms the row's trigger, non-editing sends the null listen.
    #[test]
    fn the_click_latch_skips_the_listening_row() {
        let row = KeybindingRow::new("Jump", InputMode::Keyboard, [63, 65, 151, 255]);
        assert_eq!(row.on_click(Some("Jump"), true), None);
        assert_eq!(row.on_click(Some("Inventory"), true), Some(Some("Jump")));
        assert_eq!(row.on_click(None, true), Some(Some("Jump")));
        assert_eq!(row.on_click(None, false), Some(None));
    }

    /// The draw's colour arms (`:53-86`): an unbound row reads the menu[195]
    /// key with only its VALUE dimmed (80,80,80) (`:76` runs after the title
    /// was drawn at `:67`); listening keeps the Gold lerp; a bound row keeps
    /// the shared pair on both. The friendly-name table maps the trigger to
    /// its Lang key and falls back to the raw name (`:184`).
    #[test]
    fn the_unbound_row_dims_and_the_friendly_name_maps_keys() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let row = KeybindingRow::new("Jump", InputMode::Keyboard, [63, 65, 151, 255]);
        let d = row.draw_plan([0.0, 0.0, 400.0, 30.0], false, false, &[], 40.0);
        assert_eq!(d.value_color, [80, 80, 80, 255]);
        // The title was drawn before the dim arm, so it keeps (192,192,192).
        assert_eq!(d.base_color, [192, 192, 192, 255]);
        // The loaded en-US `LegacyMenu.195` row is `<Unbound>`.
        assert_eq!(d.text, "<Unbound>");
        let listening = row.draw_plan([0.0, 0.0, 400.0, 30.0], true, true, &[], 40.0);
        assert_eq!(listening.base_color, [255, 235, 127, 255]);
        assert_eq!(listening.value_color, [255, 235, 127, 255]);
        let bound = row.draw_plan(
            [0.0, 0.0, 400.0, 30.0],
            false,
            false,
            &["Space".into()],
            40.0,
        );
        assert_eq!(bound.text, "Space");
        assert_eq!(bound.base_color, [192, 192, 192, 255]);
        assert_eq!(bound.value_color, [192, 192, 192, 255]);
        let name = row.friendly_name();
        assert!(name == "Jump" || name == "LegacyMenu.152", "got {name}");
        let raw = KeybindingRow::new("SomeModdedTrigger", InputMode::Mouse, [0, 0, 0, 255]);
        assert_eq!(raw.friendly_name(), "SomeModdedTrigger");
        assert_eq!(KeybindingCycleRow::text_or_placeholder(None), "???");
        assert_eq!(KeybindingCycleRow::text_or_placeholder(Some("Style")), "Style");
    }

    /// The simple row centres its text (`UIKeybindingSimpleListItem.cs:38`):
    /// X + W/2 - strW/2 with float halves (odd widths keep the half pixel),
    /// y stays Y+8; the chrome pair is the shared one.
    #[test]
    fn the_simple_row_centres_its_text() {
        let row = KeybindingSimpleRow::new([63, 65, 151, 255]);
        let d = row.draw_plan([100.0, 50.0, 401.0, 30.0], false, 61.0);
        assert_eq!(d.panel_width, 402.0);
        assert_eq!(d.text_pos, [100.0 + 200.5 - 30.5, 58.0]);
        assert_eq!(d.base_color, [192, 192, 192, 255]);
        assert_eq!(d.panel_tint, [44, 45, 106, 255]);
        let h = row.draw_plan([100.0, 50.0, 401.0, 30.0], true, 61.0);
        assert_eq!(h.base_color, [255, 255, 255, 255]);
        assert_eq!(h.panel_tint, [63, 65, 151, 255]);
    }

    /// The slider row's lock machine (`UIKeybindingSliderItem.cs:46-110`):
    /// no mouse-left unlocks; a free in-bar hover grabs the lock; the locked
    /// row forces flag=true even unhovered and fires the keyboard action;
    /// another row's lock forces flag=false. The gamepad action reads the
    /// RAW hover, not the flag.
    #[test]
    fn the_slider_row_grabs_and_overrides_the_shared_lock() {
        let row = KeybindingSliderRow::new([63, 65, 151, 255], 3);
        let rect = [0.0, 0.0, 400.0, 30.0];
        let (mut hover, mut lock) = (-1, -1);
        // Free, hovered, in the bar, mouse held: the hover grabs the lock.
        let d = row.draw_frame(rect, true, true, true, true, false, true, &mut hover, &mut lock);
        assert_eq!(d.bar_state, 0);
        assert!(d.flag);
        assert_eq!(lock, 3, "the in-bar hover grabs (`:102-105`)");
        assert!(!d.slide_keyboard, "no action before the lock existed");
        assert_eq!(d.value_position, [390.0, 16.0], "+10 not +2 (`:91`)");
        // Locked, NOT hovered: flag forced true, keyboard action fires.
        let d = row.draw_frame(rect, false, true, true, true, false, false, &mut hover, &mut lock);
        assert_eq!(d.bar_state, 1);
        assert!(d.flag);
        assert!(d.slide_keyboard);
        assert!(!d.slide_gamepad, "raw hover false");
        // Another row's lock: flag forced false even while hovered.
        lock = 7;
        let d = row.draw_frame(rect, true, true, true, true, false, true, &mut hover, &mut lock);
        assert_eq!(d.bar_state, 2);
        assert!(!d.flag);
        assert_eq!(d.panel_tint, [44, 45, 106, 255], "flag=false dims");
        assert!(d.slide_gamepad, "raw hover true + AllowEditing (`:106`)");
        assert_eq!(lock, 7, "the other lock survives");
        // Mouse released: the lock drops (`:48-51`).
        let _ = row.draw_frame(rect, false, false, false, true, false, false, &mut hover, &mut lock);
        assert_eq!(lock, -1);
        assert_eq!(hover, -1);
        // Gamepad in use blocks the keyboard action (`:97`).
        lock = 3;
        let d = row.draw_frame(rect, false, true, true, true, true, false, &mut hover, &mut lock);
        assert!(!d.slide_keyboard);
    }

    /// The toggle frame (`UIKeybindingToggleListItem.cs:53-55`): a 30x14
    /// sheet halves to 14 (integer (30-2)/2), the on frame starts at 16
    /// (14+2); the switch rides the right edge at scale 1 and never dims.
    #[test]
    fn the_toggle_frame_halves_with_the_seam() {
        let row = KeybindingToggleRow::new([63, 65, 151, 255]);
        let off = row.draw_plan([100.0, 50.0, 400.0, 30.0], false, false, [30, 14]);
        assert_eq!(off.toggle_src, [0, 0, 14, 14]);
        assert_eq!(off.toggle_pos, [100.0 + 400.0 - 14.0 - 10.0, 58.0]);
        let on = row.draw_plan([100.0, 50.0, 400.0, 30.0], true, true, [30, 14]);
        assert_eq!(on.toggle_src, [16, 0, 14, 14]);
        assert_eq!(on.base_color, [255, 255, 255, 255]);
        // An odd width keeps integer truncation: (31-2)/2 = 14, on at 16.
        let odd = row.draw_plan([0.0, 0.0, 100.0, 30.0], false, true, [31, 14]);
        assert_eq!(odd.toggle_src, [16, 0, 14, 14]);
    }

    /// The cycle row's `DrawSelf` (`UIKeybindingCycleListItem.cs:25-48`): the
    /// shared chrome at `row_geometry(..., false)` (no gamepad shift), the
    /// base/panel colour pair and the 0.85 value glyph window.
    #[test]
    fn the_cycle_row_draws_the_shared_chrome_at_glyph_scale_085() {
        let row = KeybindingCycleRow::new([63, 65, 151, 255]);
        let rect = [100.0, 50.0, 400.0, 30.0];
        let d = row.draw_plan(rect, false, 60.0);
        assert_eq!(d.geometry.panel_width, 401.0);
        assert_eq!(d.geometry.title_pos, [108.0, 58.0]);
        assert_eq!(d.geometry.value_pos, [430.0, 58.0]);
        assert_eq!(d.base_color, [192, 192, 192, 255]);
        assert_eq!(d.panel_tint, [44, 45, 106, 255]);
        assert_eq!(d.value_glyphs_scale, 0.85);
        let h = row.draw_plan(rect, true, 60.0);
        assert_eq!(h.base_color, [255, 255, 255, 255]);
        assert_eq!(h.panel_tint, [63, 65, 151, 255]);
        assert_eq!(h.value_glyphs_scale, 0.85);
    }

    /// `GlyphIndexes` (`GlyphTagHandler.cs:160-260`): all 26 entries map to
    /// their `[g:index]` tag via `GenerateTag(string)` (`:286-293`).
    #[test]
    fn glyph_tag_maps_every_index_table_entry() {
        let table = [
            ("A", 0),
            ("B", 1),
            ("X", 2),
            ("Y", 3),
            ("Back", 4),
            ("Start", 5),
            ("LeftShoulder", 6),
            ("RightShoulder", 7),
            ("LeftTrigger", 8),
            ("RightTrigger", 9),
            ("LeftStick", 10),
            ("RightStick", 11),
            ("RightStickAxis", 12),
            ("DPadRight", 13),
            ("DPadLeft", 14),
            ("DPadDown", 15),
            ("DPadUp", 16),
            ("LeftThumbstickLeft", 17),
            ("LeftThumbstickRight", 18),
            ("LeftThumbstickUp", 19),
            ("LeftThumbstickDown", 20),
            ("RightThumbstickLeft", 21),
            ("RightThumbstickRight", 22),
            ("RightThumbstickUp", 23),
            ("RightThumbstickDown", 24),
            ("LR", 25),
        ];
        assert_eq!(table.len(), 26);
        for (name, index) in table {
            assert_eq!(glyph_tag(name), format!("[g:{index}]"), "{name}");
        }
        assert_eq!(glyph_tag("Mystery"), "Mystery");
    }

    /// `GenInput` (`UIKeybindingListItem.cs:90-122`) across all five
    /// `InputMode` arms (`InputMode.cs:3-10`): only the two gamepad modes
    /// glyph-tag their keys; Keyboard/KeyboardUI/Mouse join raw names.
    #[test]
    fn gen_input_covers_all_five_input_modes() {
        let keys = ["A".to_string(), "Space".to_string()];
        for mode in [InputMode::Keyboard, InputMode::KeyboardUi, InputMode::Mouse] {
            let row = KeybindingRow::new("Jump", mode, [0, 0, 0, 255]);
            assert_eq!(row.gen_input(&keys), "A/Space", "{mode:?}");
            assert_eq!(row.gen_input(&[]), "", "{mode:?}");
        }
        for mode in [InputMode::XBoxGamepad, InputMode::XBoxGamepadUi] {
            let row = KeybindingRow::new("Jump", mode, [0, 0, 0, 255]);
            assert_eq!(row.gen_input(&keys), "[g:0]/Space", "{mode:?}");
            assert_eq!(row.gen_input(&[]), "", "{mode:?}");
        }
    }

    /// `GetFriendlyName` (`UIKeybindingListItem.cs:124-186`): the whole
    /// trigger table, including the `UI.*` text keys and the raw fallback.
    #[test]
    fn the_friendly_name_table_maps_every_trigger() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let menu_table = [
            ("MouseLeft", 162),
            ("MouseRight", 163),
            ("Up", 148),
            ("Down", 149),
            ("Left", 150),
            ("Right", 151),
            ("Jump", 152),
            ("Throw", 153),
            ("Inventory", 154),
            ("Grapple", 155),
            ("SmartSelect", 160),
            ("SmartCursor", 161),
            ("QuickMount", 158),
            ("QuickHeal", 159),
            ("QuickMana", 156),
            ("QuickBuff", 157),
            ("MapZoomIn", 168),
            ("MapZoomOut", 169),
            ("MapAlphaUp", 171),
            ("MapAlphaDown", 170),
            ("MapFull", 173),
            ("MapStyle", 172),
            ("Hotbar1", 176),
            ("Hotbar2", 177),
            ("Hotbar3", 178),
            ("Hotbar4", 179),
            ("Hotbar5", 180),
            ("Hotbar6", 181),
            ("Hotbar7", 182),
            ("Hotbar8", 183),
            ("Hotbar9", 184),
            ("Hotbar10", 185),
            ("HotbarMinus", 174),
            ("HotbarPlus", 175),
            ("DpadRadial1", 186),
            ("DpadRadial2", 187),
            ("DpadRadial3", 188),
            ("DpadRadial4", 189),
            ("RadialHotbar", 190),
            ("RadialQuickbar", 244),
            ("DpadSnap1", 191),
            ("DpadSnap2", 192),
            ("DpadSnap3", 193),
            ("DpadSnap4", 194),
            ("LockOn", 231),
        ];
        let ui_table = [
            ("ViewZoomIn", "UI.ZoomIn"),
            ("ViewZoomOut", "UI.ZoomOut"),
            ("ToggleCreativeMenu", "UI.ToggleCreativeMenu"),
            ("Loadout1", "UI.Loadout1"),
            ("Loadout2", "UI.Loadout2"),
            ("Loadout3", "UI.Loadout3"),
            ("Dash", "UI.Dash"),
            ("NextLoadout", "UI.NextLoadout"),
            ("PreviousLoadout", "UI.PreviousLoadout"),
            ("ArmorSetAbility", "UI.ArmorSetAbility"),
            ("ToggleCameraMode", "UI.ToggleCameraMode"),
        ];
        for (keybind, index) in menu_table {
            let row = KeybindingRow::new(keybind, InputMode::Keyboard, [0, 0, 0, 255]);
            assert_eq!(row.friendly_name(), crate::lang::menu(index), "{keybind}");
        }
        for (keybind, key) in ui_table {
            let row = KeybindingRow::new(keybind, InputMode::Keyboard, [0, 0, 0, 255]);
            assert_eq!(row.friendly_name(), crate::lang::text(key), "{keybind}");
        }
        let raw = KeybindingRow::new("SomeModdedTrigger", InputMode::Keyboard, [0, 0, 0, 255]);
        assert_eq!(raw.friendly_name(), "SomeModdedTrigger");
    }
}
