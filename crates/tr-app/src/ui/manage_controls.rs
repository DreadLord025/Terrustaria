//! The manage-controls screen — `UIManageControls`
//! (`GameContent/UI/States/UIManageControls.cs:20-1098`), W4-d86.
//!
//! The screen's own state machine: the keyboard/gamepad × gameplay/UI tab
//! pair (`OnKeyboard`/`OnGameplay`, `:82-84`), the four bind-panel groups
//! (`AssembleBindPanels` `:274-320` + the row pairing `CreateElementGroup`
//! `:394-439`), the 22 special-control rows (`CreatePanel` `:441-703`), the
//! dpad snap/radial toggle pair (`SnapButtonClick`/`RadialButtonClick`
//! `:751-821`), the border hover colours (`:839-901`) and the profile/glyph
//! button labels. The profile DATA the rows edit lives in
//! [`crate::input_profiles`] (`PlayerInputProfile`/`ProfileRegistry`); the
//! five `UIKeybinding*ListItem` row ELEMENTS are d83's `ui/keybinding_rows.rs`
//! (research/18b rows 40-44) — this module cites their behaviour and stays
//! self-contained until the merge; the merger keeps d83's row module.
//!
//! Deliberate gaps (code-only lane, ANALYSIS "The manage-controls screen
//! (W4-d86)"): the sprite draw + `UIList` scrolling ride the shared UI seams
//! at the wiring follow-up (the layout below is the state half only);
//! `SetupGamepadPoints` (`:961-1097`), `OnActivate`'s `ChangePoint(3002)`
//! (`:717-720`) and the `ForceMoveTo` static (`:69`, `:1092-1096`) are the
//! Stage-1 gamepad exclusion; `GoBackClick`'s `menuMode = 1127` +
//! `IngameFancyUI.Close()` (`:949-953`) returns the caller's routing value —
//! 1127 is the legacy Controls menu (`Main.cs:51121`, `:51986`).

#![allow(dead_code)] // wiring deferred — the front-end mount + input_map feed are the follow-up

use glam::Vec2;

use crate::input_profiles::{
    ButtonControlMode, DashPreference, InputMode, ProfileRegistry, cycle_control_off_on_click_hold,
    cycle_dash_control, cycle_glyph_style, handle_slider_horizontal_input,
};
use crate::ui::char_creation::lerp_rgb;
use crate::ui::color;
use crate::ui::uistate::{self, FANCY_UI_FAT_BUTTON_MOUSE_OVER, OUR_FAVORITE_COLOR, Style};
use tr_core::scene::get_lerp_value;
/// The 22 special-control row ids (`UIManageControls.SpecialControls`,
/// `:22-67`) — the `sp1`..`sp22` strings the bind lists carry.
pub const SPECIAL_CONTROLS: [&str; 22] = [
    "sp1", "sp2", "sp3", "sp4", "sp5", "sp6", "sp7", "sp8", "sp9", "sp10", "sp11", "sp12", "sp13",
    "sp14", "sp15", "sp16", "sp17", "sp18", "sp19", "sp20", "sp21", "sp22",
];

/// The keyboard gameplay rows that map onto the port's live
/// [`crate::input_map::Action`] table (`Main.cUp`..`Main.cMount`,
/// `Main.cs:2161-2187` / the menuMode-27 row order `Main.cs:51866-51870`).
/// The remaining vanilla triggers (`ToggleCreativeMenu`, `Hotbar*`,
/// `Loadout*`, `ViewZoom*`, `ToggleCameraMode`) are profile-only until the
/// extended trigger table lands (ANALYSIS "The manage-controls screen").
pub const ACTION_BINDS: [(&str, crate::input_map::Action); 14] = [
    ("Up", crate::input_map::Action::Up),
    ("Down", crate::input_map::Action::Down),
    ("Left", crate::input_map::Action::Left),
    ("Right", crate::input_map::Action::Right),
    ("Jump", crate::input_map::Action::Jump),
    ("Throw", crate::input_map::Action::Throw),
    ("Inventory", crate::input_map::Action::Inventory),
    ("QuickHeal", crate::input_map::Action::QuickHeal),
    ("QuickMana", crate::input_map::Action::QuickMana),
    ("QuickBuff", crate::input_map::Action::QuickBuff),
    ("Grapple", crate::input_map::Action::Hook),
    ("SmartSelect", crate::input_map::Action::Torch),
    ("SmartCursor", crate::input_map::Action::Smart),
    ("QuickMount", crate::input_map::Action::Mount),
];

/// The map group's six live rows (`bindings4` minus the `sp11` reset row,
/// `UIManageControls.cs:293`) that write the port's
/// [`crate::input_map::MapAction`] table (`Main.cMapZoomIn`..`Main.cMapStyle`,
/// `Main.cs:2233-2243`, read through `App.map_binds`/`settings.map_binds`).
/// Consumed by [`ManageControlsState::sync_map_binds`]: the profile row alone
/// does not reach gameplay.
pub const MAP_ACTION_BINDS: [(&str, crate::input_map::MapAction);
    crate::input_map::MAP_BIND_COUNT] = [
    ("MapZoomIn", crate::input_map::MapAction::ZoomIn),
    ("MapZoomOut", crate::input_map::MapAction::ZoomOut),
    ("MapAlphaUp", crate::input_map::MapAction::AlphaUp),
    ("MapAlphaDown", crate::input_map::MapAction::AlphaDown),
    ("MapFull", crate::input_map::MapAction::Full),
    ("MapStyle", crate::input_map::MapAction::Style),
];

/// `_BindingsFullLine` (field initializer `:73-78`) — the rows that take the
/// whole line even when the pairing pass would halve them.
pub const BINDINGS_FULL_LINE: [&str; 26] = [
    "Throw",
    "Inventory",
    "RadialHotbar",
    "RadialQuickbar",
    "LockOn",
    "ToggleCreativeMenu",
    "Loadout1",
    "Loadout2",
    "Loadout3",
    "ToggleCameraMode",
    "sp3",
    "sp4",
    "sp5",
    "sp6",
    "sp7",
    "sp8",
    "sp18",
    "sp19",
    "sp9",
    "sp10",
    "sp11",
    "sp12",
    "sp13",
    "ArmorSetAbility",
    "sp22",
    "sp21",
];

/// `_BindingsHalfSingleLine` (`:80`) — half-width but ALONE on their line
/// (the reset rows + the dash toggle); checked BEFORE the full-line list, so
/// `sp9`..`sp13` land here despite also being in `_BindingsFullLine`.
pub const BINDINGS_HALF_SINGLE_LINE: [&str; 6] = ["sp9", "sp10", "sp11", "sp12", "sp13", "sp20"];

/// `AssembleBindPanels`' six bind lists (`:276-299`), in source order.
/// The keyboard gameplay list (`bindings`, `:276-281`) — also the
/// keyboard-UI list's source (`:311`).
pub const GAMEPLAY_BINDS_KEYBOARD: [&str; 30] = [
    "MouseLeft",
    "MouseRight",
    "Up",
    "Down",
    "Left",
    "Right",
    "Jump",
    "Grapple",
    "SmartSelect",
    "SmartCursor",
    "QuickMount",
    "QuickHeal",
    "QuickMana",
    "QuickBuff",
    "Throw",
    "Inventory",
    "ToggleCreativeMenu",
    "ViewZoomIn",
    "ViewZoomOut",
    "Loadout1",
    "Loadout2",
    "Loadout3",
    "NextLoadout",
    "PreviousLoadout",
    "ToggleCameraMode",
    "ArmorSetAbility",
    "Dash",
    "sp20",
    "sp21",
    "sp9",
];

/// The gamepad gameplay list (`bindings2`, `:282-287`) — LockOn replaces
/// QuickBuff/Throw's slot order, sp22 replaces sp21.
pub const GAMEPLAY_BINDS_GAMEPAD: [&str; 28] = [
    "MouseLeft",
    "MouseRight",
    "Up",
    "Down",
    "Left",
    "Right",
    "Jump",
    "Grapple",
    "SmartSelect",
    "SmartCursor",
    "QuickMount",
    "QuickHeal",
    "QuickMana",
    "QuickBuff",
    "LockOn",
    "Throw",
    "Inventory",
    "Loadout1",
    "Loadout2",
    "Loadout3",
    "NextLoadout",
    "PreviousLoadout",
    "ToggleCameraMode",
    "ArmorSetAbility",
    "Dash",
    "sp20",
    "sp22",
    "sp9",
];

/// The hotbar list (`bindings3`, `:288-292`).
pub const HOTBAR_BINDS: [&str; 13] = [
    "HotbarMinus",
    "HotbarPlus",
    "Hotbar1",
    "Hotbar2",
    "Hotbar3",
    "Hotbar4",
    "Hotbar5",
    "Hotbar6",
    "Hotbar7",
    "Hotbar8",
    "Hotbar9",
    "Hotbar10",
    "sp10",
];

/// The map list (`bindings4`, `:293`).
pub const MAP_BINDS: [&str; 7] = [
    "MapZoomIn",
    "MapZoomOut",
    "MapAlphaUp",
    "MapAlphaDown",
    "MapFull",
    "MapStyle",
    "sp11",
];

/// The gamepad radial/dpad list (`bindings5`, `:294`).
pub const GAMEPAD_BINDS: [&str; 5] = ["sp1", "sp2", "RadialHotbar", "RadialQuickbar", "sp12"];

/// The gamepad advanced list (`bindings6`, `:295-299`).
pub const GAMEPAD_ADVANCED_BINDS: [&str; 13] = [
    "sp3", "sp4", "sp5", "sp6", "sp7", "sp8", "sp14", "sp15", "sp16", "sp17", "sp18", "sp19",
    "sp13",
];

/// `CreateBindingGroup`'s per-group tint (`:342-359`): the PRE-multiply colour
/// `new Color(33, 43, 79) * 0.8f` lerped 0.18 toward the group's accent. It is
/// passed to `CreateElementGroup` for the ROWS (`:360`) and is the input to
/// the panel's own `MultiplyRGBA` (`:361`).
/// The XNA named colours: Green (0,128,0), Goldenrod (218,165,32),
/// HotPink (255,105,180), Indigo (75,0,130), Turquoise (64,224,208).
pub fn group_panel_color(element_index: usize) -> [u8; 4] {
    let base = color::mul([33, 43, 79, 255], 0.8);
    let accent = match element_index {
        0 => [0, 128, 0, 255],
        1 => [218, 165, 32, 255],
        2 => [255, 105, 180, 255],
        3 => [75, 0, 130, 255],
        4 => [64, 224, 208, 255],
        _ => return base,
    };
    lerp_rgb(base, accent, 0.18)
}

/// The group PANEL colour (`UIManageControls.cs:361`): the group tint
/// AFTER `uIPanel.BackgroundColor = ...MultiplyRGBA(new Color(111, 111, 111))`
/// — XNA's per-channel `(byte)((a * b) / 255)` integer multiply (the same op
/// `slot.rs`'s shadow tint documents for `MultiplyRGBA(Color.Black)`).
pub fn row_color(element_index: usize) -> [u8; 4] {
    let c = group_panel_color(element_index);
    // `MultiplyRGBA(new Color(111, 111, 111))`: the 3-arg `Color` ctor has
    // A = 255, so `MultiplyRGBA` preserves the alpha (`Utils.cs:2108-2110`).
    let f = |x: u8| ((x as u32 * 111) / 255) as u8;
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

/// `CreateBindingGroup`'s title key (`:362-380`): group 0 splits gameplay
/// (`Lang.menu[164]`) vs menu (`Lang.menu[243]`) by mode; the rest are fixed.
pub fn group_title_menu_index(element_index: usize, mode: InputMode) -> Option<usize> {
    match element_index {
        0 => Some(
            if matches!(mode, InputMode::Keyboard | InputMode::XBoxGamepad) {
                164
            } else {
                243
            },
        ),
        1 => Some(165),
        2 => Some(166),
        3 => Some(167),
        4 => Some(198),
        _ => None,
    }
}

/// One placed row of a bind group — the `CreateElementGroup` output
/// (`:394-439`): the bind id, the width style and the snap-point name.
/// Thin rows pair two-per-line (`Width.Set(-5f, 0.5f)`, second `HAlign=1`);
/// half-single rows sit alone at half width centred; full rows take the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedRow {
    pub bind: &'static str,
    pub width: Style,
    pub h_align: f32,
    /// `"Wide"` for half-single/full rows, `"Thin"` for the paired ones
    /// (`:410`, `:419`, `:426`, `:435`).
    pub snap: &'static str,
}

/// `CreateElementGroup` (`:394-439`) as data: walk the bind list, emit the
/// rows with their pairing. The `i++` inside the thin arm consumes the
/// second row of the pair; an odd tail emits a single thin row.
pub fn place_rows(bindings: &[&'static str]) -> Vec<PlacedRow> {
    let mut rows = Vec::new();
    let mut i = 0;
    while i < bindings.len() {
        let bind = bindings[i];
        if BINDINGS_HALF_SINGLE_LINE.contains(&bind) {
            rows.push(PlacedRow {
                bind,
                width: Style::new(0.0, 0.5),
                h_align: 0.5,
                snap: "Wide",
            });
            i += 1;
            continue;
        }
        if BINDINGS_FULL_LINE.contains(&bind) {
            rows.push(PlacedRow {
                bind,
                width: Style::new(0.0, 1.0),
                h_align: 0.0,
                snap: "Wide",
            });
            i += 1;
            continue;
        }
        rows.push(PlacedRow {
            bind,
            width: Style::new(-5.0, 0.5),
            h_align: 0.0,
            snap: "Thin",
        });
        i += 1;
        if i < bindings.len() {
            rows.push(PlacedRow {
                bind: bindings[i],
                width: Style::new(-5.0, 0.5),
                h_align: 1.0,
                snap: "Thin",
            });
            i += 1;
        }
    }
    rows
}

/// One assembled bind group — `CreateBindingGroup` (`:322-392`): the mode,
/// the placed rows and the group's resolved height. The C# builds a
/// `UISortableElement` of 2000 px, recalculates, then sets
/// `Height = GetTotalHeight() + 30 + 16` (`:390`); `GetTotalHeight` is
/// `UIList.RecalculateChildren`'s sum (`UIList.cs:118-130`): every row is
/// 30 px (`:401`), `ListPadding = 5` (`:339`), and the padding is added
/// AFTER every item including the last — `rows * 35` exactly.
#[derive(Clone, Debug)]
pub struct BindGroup {
    pub element_index: usize,
    pub mode: InputMode,
    pub rows: Vec<PlacedRow>,
}

impl BindGroup {
    /// The group's resolved outer height (`:390`): total list height + the
    /// 30 px title plate + the 16 px panel inset. `UIList.RecalculateChildren`
    /// (`UIList.cs:118-130`) adds `ListPadding` after EVERY item — except a
    /// single-item list, where `num2 = 0` (`:124`).
    pub fn height(&self) -> f32 {
        // One 30-px sortable row per PAIR of thin rows / per wide row
        // (`:399-403` — the sortable wrapper is created once per loop pass).
        let lines = self.rows.iter().filter(|r| r.h_align != 1.0).count();
        let padding = if lines == 1 { 0.0 } else { 5.0 };
        let total = lines as f32 * (30.0 + padding);
        total + 30.0 + 16.0
    }
}

/// `AssembleBindPanels` (`:274-320`): the four mode lists. Keyboard and
/// keyboard-UI carry groups 0/1/2; the gamepads add 3 (radial) and 4
/// (advanced). Group 0's bind list differs by device, not by UI-vs-gameplay.
pub fn assemble_groups(mode: InputMode) -> Vec<BindGroup> {
    let gameplay: &[&'static str] = match mode {
        InputMode::Keyboard | InputMode::KeyboardUi => &GAMEPLAY_BINDS_KEYBOARD,
        _ => &GAMEPLAY_BINDS_GAMEPAD,
    };
    let mut groups = vec![
        BindGroup {
            element_index: 0,
            mode,
            rows: place_rows(gameplay),
        },
        BindGroup {
            element_index: 1,
            mode,
            rows: place_rows(&MAP_BINDS),
        },
        BindGroup {
            element_index: 2,
            mode,
            rows: place_rows(&HOTBAR_BINDS),
        },
    ];
    if mode.is_gamepad() {
        groups.push(BindGroup {
            element_index: 3,
            mode,
            rows: place_rows(&GAMEPAD_BINDS),
        });
        groups.push(BindGroup {
            element_index: 4,
            mode,
            rows: place_rows(&GAMEPAD_ADVANCED_BINDS),
        });
    }
    groups
}

/// The screen state — `UIManageControls`' instance fields (`:82-128` minus
/// the UIElement tree (the draw seam's half). `OnKeyboard`/`OnGameplay`
/// default true (`:82-84`); the profile registry + the dash preference +
/// the glyph style are the statics the rows edit (`PlayerInput.Profiles`,
/// `Player.Settings.DashControl`, `GlyphTagHandler.GlyphStyle`).
#[derive(Clone, Debug)]
pub struct ManageControlsState {
    pub on_keyboard: bool,
    pub on_gameplay: bool,
    pub registry: ProfileRegistry,
    /// `Player.Settings.DashControl` (`Player.cs:366`, default AllowDoubleTap).
    pub dash_control: DashPreference,
    /// `GlyphTagHandler.GlyphStyle` (`GlyphTagHandler.cs:158`, default -1).
    pub glyph_style: i32,
    /// `UILinkPointNavigator.Shortcuts.INV_MOVE_OPTION_CD` — the sp19
    /// gamepad-step cooldown (`:633-649`). Gamepad-only; 0 at rest.
    pub inv_move_option_cd: i32,
    /// `OnActivate`'s container styles (`:705-721`): gameMenu → top 220 /
    /// height -220, in-game → top 120 / height -120.
    pub outer_top: Style,
    pub outer_height: Style,
    /// `_uilist`'s live `UIScrollbar.ViewPosition` in px (`:236-252`): the
    /// draw lifts the groups by it (the port's direct content offset).
    pub scroll: f32,
    /// `PlayerInput.ListeningTrigger` + `_listeningInputMode`
    /// (`PlayerInput.cs:248`/`:250`, `:481-485`): the row awaiting its next key. Set
    /// by an `UIKeybindingListItem` click (`UIKeybindingListItem.cs:28-41`).
    pub listening: Option<(&'static str, InputMode)>,
    /// `UIScrollbar._isDragging` + `_dragYOffset` (`UIScrollbar.cs:15-16`,
    /// `:126-149`): `Some(offset)` while the handle is held, so the wheel
    /// follows the pointer instead of jumping again.
    pub scroll_drag: Option<f32>,
    /// `UIKeybindingSliderItem`'s `rightLock == _sliderIDInPage`
    /// (`UIKeybindingSliderItem.cs:52-59`/`:94-105`): the bar id whose value follows
    /// the held pointer (`IngameOptions.rightLock`).
    pub slider_lock: Option<&'static str>,
    /// The previous frame's `_buttonBack` hover, for `FadedMouseOver`'s
    /// sound-12 edge (`UIManageControls.cs:936-941`; the C# event fires on the
    /// false→true transition).
    pub back_was_hover: bool,
    /// `UIScrollbar._isHoveringOverHandle` (`UIScrollbar.cs:15`, refreshed by
    /// `DrawSelf` `:113-120`): the truncated-pointer handle hover latch.
    /// `Cell` because `draw_screen` reads and writes it through `&self`.
    pub scroll_hover: std::cell::Cell<bool>,
    /// The handle hover's false→true edge — `UIScrollbar.cs:118`'s
    /// `SoundEngine.PlaySound(12)`. `draw_screen` records it, the host drains
    /// it through [`Self::take_scroll_hover_cue`].
    pub scroll_hover_edge: std::cell::Cell<bool>,
    /// `SnapButtonClick`/`RadialButtonClick`'s `SoundEngine.PlaySound(12)`
    /// (`UIManageControls.cs:755`/`:791`): `click_screen` records the cue, the
    /// host drains it through [`Self::take_click_cue`].
    pub click_cue: bool,
    /// The trigger + listening mode the last accepted bind wrote
    /// (`PlayerInput.cs:1622-1644`/`:1667-1673`/`:1685-1691` write only that
    /// one row of that one `InputModes[mode]` table). Consumed by
    /// [`Self::sync_action_binds`] / [`Self::sync_map_binds`].
    pub last_bound: Option<(&'static str, InputMode)>,
    /// The `FixDerpedRebinds` trio rows (`PlayerInput.cs:1562-1580`) whose
    /// Keyboard table actually changed during the last [`Self::bind_key`]
    /// beyond `last_bound`. Drained by [`Self::sync_action_binds`] so the live
    /// table follows the profile's side edits (e.g. `Inventory` restored when
    /// `MouseLeft`/`MouseRight` collide with it).
    pub changed_binds: Vec<&'static str>,
    /// Set by the sp9 reset row in `Keyboard` mode: the whole live gameplay
    /// table is re-read from the profile on the next sync
    /// (`CopyKeysFrom`, `PlayerInputProfile.cs:338-348`).
    pub resync_actions: bool,
    /// Set by the sp11 reset row in `Keyboard` mode: the live map table is
    /// re-read from the profile on the next sync.
    pub resync_maps: bool,
    /// The two tab-border colours of each pair. The C# stores them on the
    /// `_buttonBorder*` elements and mutates them only inside the hover
    /// `On`/`Off` handlers (`UIManageControls.cs:839-901`), so a
    /// click leaves the previous colours until the pointer leaves. The ctor
    /// starts `(Silver, Transparent)` (`:171`/`:179`, `:205`/`:213`).
    /// `Cell` because the hover is read during `draw_screen` (`&self`).
    pub kb_borders: std::cell::Cell<([u8; 4], [u8; 4])>,
    pub vs_borders: std::cell::Cell<([u8; 4], [u8; 4])>,
    /// The pair's previous hover target (`None` = neither button), so only a
    /// transition repaints the pair.
    pub kb_hover: std::cell::Cell<Option<bool>>,
    pub vs_hover: std::cell::Cell<Option<bool>>,
}

impl Default for ManageControlsState {
    fn default() -> Self {
        Self::new()
    }
}

impl ManageControlsState {
    /// The field initializers (`:82-84`) + the `OnInitialize` container
    /// (`:130-142`: outer container `:136-142`, width 80% max 600, top 220,
    /// height -200) — `OnActivate`
    /// overrides top/height on entry.
    pub fn new() -> Self {
        Self {
            on_keyboard: true,
            on_gameplay: true,
            registry: ProfileRegistry::new(),
            dash_control: DashPreference::AllowDoubleTap,
            glyph_style: crate::input_profiles::DEFAULT_GLYPH_STYLE,
            inv_move_option_cd: 0,
            outer_top: Style::px(220.0),
            outer_height: Style::new(-200.0, 1.0),
            scroll: 0.0,
            listening: None,
            scroll_drag: None,
            slider_lock: None,
            back_was_hover: false,
            scroll_hover: std::cell::Cell::new(false),
            scroll_hover_edge: std::cell::Cell::new(false),
            click_cue: false,
            last_bound: None,
            changed_binds: Vec::new(),
            resync_actions: false,
            resync_maps: false,
            kb_borders: std::cell::Cell::new(([192, 192, 192, 255], [0, 0, 0, 0])),
            vs_borders: std::cell::Cell::new(([192, 192, 192, 255], [0, 0, 0, 0])),
            kb_hover: std::cell::Cell::new(None),
            vs_hover: std::cell::Cell::new(None),
        }
    }

    /// Drain the click cue [`Self::click_cue`] recorded by `click_screen`.
    pub fn take_click_cue(&mut self) -> bool {
        std::mem::take(&mut self.click_cue)
    }

    /// Drain the scrollbar handle-hover cue [`Self::scroll_hover_edge`]
    /// (`UIScrollbar.cs:118`'s sound 12).
    pub fn take_scroll_hover_cue(&self) -> bool {
        self.scroll_hover_edge.replace(false)
    }

    /// `OnActivate` (`:705-721`): the container re-styles by `Main.gameMenu`.
    /// The `ChangePoint(3002)` gamepad arm (`:717-720`) is the Stage-1
    /// exclusion. The source keeps its listen/drag latches across activation
    /// (`PlayerInput._listeningTrigger` is global and cleared only by a
    /// completed bind, `PlayerInput.cs:1630`/`:1675`/`:1693`), so this must not clear
    /// them here.
    pub fn on_activate(&mut self, game_menu: bool) {
        if game_menu {
            self.outer_top = Style::px(220.0);
            self.outer_height = Style::new(-220.0, 1.0);
        } else {
            self.outer_top = Style::px(120.0);
            self.outer_height = Style::new(-120.0, 1.0);
        }
    }

    /// The outer container's width style (`:137-138`): 80% of the screen,
    /// max 600 px.
    pub fn outer_width(&self) -> (Style, f32) {
        (Style::new(0.0, 0.8), 600.0)
    }

    /// `FillList`'s selection (`:733-749`): the active mode from the two
    /// tab flags. The list itself is rebuilt by [`assemble_groups`].
    pub fn active_mode(&self) -> InputMode {
        match (self.on_keyboard, self.on_gameplay) {
            (true, true) => InputMode::Keyboard,
            (false, true) => InputMode::XBoxGamepad,
            (true, false) => InputMode::KeyboardUi,
            (false, false) => InputMode::XBoxGamepadUi,
        }
    }

    /// `KeyboardButtonClick`/`GamepadButtonClick` (`:823-837`): set the tab
    /// and refill. The frame swaps are the draw seam's half.
    pub fn click_keyboard_tab(&mut self) {
        self.on_keyboard = true;
    }

    pub fn click_gamepad_tab(&mut self) {
        self.on_keyboard = false;
    }

    /// `VsGameplayButtonClick`/`VsMenuButtonClick` (`:863-877`).
    pub fn click_gameplay_tab(&mut self) {
        self.on_gameplay = true;
    }

    pub fn click_menu_tab(&mut self) {
        self.on_gameplay = false;
    }

    /// `UIList.Recalculate` → `UpdateScrollbar` → `UIScrollbar.SetView`
    /// (`UIList.cs:132-139`, `UIScrollbar.cs:72-78`): a tab refill clamps the
    /// stored `ViewPosition` to the new content's max, not only a local copy —
    /// a shorter tab must not keep the old larger scroll.
    pub fn clamp_scroll(&mut self, list: [f32; 4]) {
        let content = place(self, list);
        self.scroll = self.scroll.clamp(0.0, scroll_max(&content, list));
    }

    /// The keyboard/gamepad border pair (`ManageBorderKeyboardOn/Off` +
    /// `ManageBorderGamepadOn/Off`, `:839-861`) — returns
    /// `(border1, border2)`. Hovering one button paints it
    /// `Main.OurFavoriteColor`; the resting colours are Silver on the
    /// ACTIVE tab and Black on the inactive one — except the very first
    /// frame, where the inactive border is still Transparent (the source
    /// only paints Black from the first hover-out).
    pub fn keyboard_borders(&self, hover: Option<bool>) -> ([u8; 4], [u8; 4]) {
        tab_borders(self.on_keyboard, hover, &self.kb_borders, &self.kb_hover)
    }

    /// The gameplay/menu border pair (`:879-901`) — the same rule over
    /// `OnGameplay`.
    pub fn gameplay_borders(&self, hover: Option<bool>) -> ([u8; 4], [u8; 4]) {
        tab_borders(self.on_gameplay, hover, &self.vs_borders, &self.vs_hover)
    }

    /// `profileButtonClick` (`:923-934`) — the registry's cycle. The C#
    /// `SetSelectedProfile` (`PlayerInput.cs:717-724`) swaps `_currentProfile`
    /// while `Processkey` reads `CurrentProfile.InputModes[Keyboard]` live
    /// (`:1506`), so a switch must re-push both live tables from the new
    /// profile on the next sync (`resync_actions`/`resync_maps`).
    pub fn click_profile(&mut self) {
        self.registry.cycle_profile();
        self.resync_actions = true;
        self.resync_maps = true;
    }

    /// `controllerGlyphButtonClick` (`:914-921`).
    pub fn click_glyph_style(&mut self) {
        self.glyph_style = cycle_glyph_style(self.glyph_style);
    }

    /// The glyph button's label key (`controllerGlyphStyle`, `:903-912`).
    pub fn glyph_label_key(&self) -> &'static str {
        crate::input_profiles::glyph_style_key(self.glyph_style)
    }

    /// `GoBackClick` (`:949-953`): `Main.menuMode = 1127` +
    /// `IngameFancyUI.Close()`. The port returns the menu mode for the
    /// caller's flow routing (1127 = the legacy Controls menu,
    /// `Main.cs:51121`).
    pub fn click_back(&self) -> i32 {
        1127
    }

    /// `UIKeybindingListItem.OnClickMethod` (`UIKeybindingListItem.cs:28-41`)
    /// / `KeybindingRow::on_click`: arm `PlayerInput.ListenFor`. A click on the
    /// row already listening is swallowed; a non-editing profile listens for
    /// `null` (cancel). Returns whether the row is now listening.
    pub fn begin_bind(&mut self, bind: &'static str, mode: InputMode) -> bool {
        // `:30` compares the trigger name only; a row listening under another
        // mode is a no-op (the recorded mode is kept).
        if self.listening.is_some_and(|(listening, _)| listening == bind) {
            return true; // `:30` — no re-arm
        }
        if !self.registry.current().allow_editing {
            self.listening = None; // `:38` ListenFor(null)
            return false;
        }
        self.listening = Some((bind, mode)); // `:34`
        true
    }

    /// `PlayerInput.CheckRebindingProcessKeyboard` (`PlayerInput.cs:1655-1704`,
    /// its Keyboard arm `:1662-1679`) over the port's one-key bind model: a key
    /// already on the trigger toggles OFF (`:1667-1670`), otherwise the list is
    /// replaced with it (`:1673`). Only `Keyboard`/`KeyboardUI` rows accept a
    /// keyboard key (`:1662`/`:1680`); a gamepad row is rebound by
    /// `CheckRebindingProcessGamepad` (`:1610-1653`), so a keyboard key leaves
    /// its listener armed. The listening latch clears on acceptance, then
    /// `FixDerpedRebinds` (`:1698`) keeps MouseLeft/MouseRight/Inventory bound.
    /// Returns whether a keyboard/UI-mode listener accepted the key
    /// (`CheckRebindingProcessKeyboard`'s `:1662`/`:1680` arms) — a
    /// gamepad-mode listener returns `false` so the caller lets the key pass
    /// through to the normal routes (c2045).
    pub fn bind_key(&mut self, key: &str) -> bool {
        let Some((bind, mode)) = self.listening else {
            return false;
        };
        // `PlayerInput.cs:1662`/`:1680`: the keyboard path has no gamepad
        // branch — a gamepad-mode listener is not completed by a keyboard key
        // (`CheckRebindingProcessGamepad`, `:1610-1653`, owns those rows).
        // A08-0340 / `PlayerInput.cs:1698`: `FixDerpedRebinds` still runs on
        // that mode mismatch before the function returns.
        if !matches!(mode, InputMode::Keyboard | InputMode::KeyboardUi) {
            self.fix_derped_rebinds_recording_keyboard();
            return false;
        }
        self.listening = None;
        let Some(slot) = mode.slot() else {
            return false;
        };
        const TRIO: [&str; 3] = ["MouseLeft", "MouseRight", "Inventory"];
        let before_trio = if mode == InputMode::Keyboard {
            TRIO.map(|t| self.registry.current().keys(InputMode::Keyboard, t).to_vec())
        } else {
            [Vec::new(), Vec::new(), Vec::new()]
        };
        let cur = self.registry.current_mut();
        let list = cur.input_modes[slot]
            .entry(bind.to_string())
            .or_default();
        if let Some(pos) = list.iter().position(|k| k == key) {
            list.remove(pos); // `:1667-1670`
        } else {
            *list = vec![key.to_string()]; // `:1673`
        }
        self.last_bound = Some((bind, mode));
        self.fix_derped_rebinds();
        // `FixDerpedRebinds` (`PlayerInput.cs:1562-1580`) edits the trio rows
        // in place; in the C# the live table IS the profile, so record every
        // Keyboard trio row it changed for the live-table push.
        self.resync_actions = false;
        self.resync_maps = false;
        if mode == InputMode::Keyboard {
            for (i, trigger) in TRIO.into_iter().enumerate() {
                if before_trio[i] != self.registry.current().keys(InputMode::Keyboard, trigger)
                    && !self.changed_binds.contains(&trigger)
                {
                    self.changed_binds.push(trigger);
                }
            }
        }
        true
    }

    /// `PlayerInput.CheckRebindingProcessGamepad` (`PlayerInput.cs:1610-1653`)
    /// over the port's one-button bind model: a gamepad-mode listener toggles
    /// the button off when the trigger already has it, otherwise replaces the
    /// list (`:1622-1629`/`:1637-1644`), clears the listener (`:1630`/`:1645`)
    /// and runs `FixDerpedRebinds` (`:1647`). A `Keyboard`/`KeyboardUI`
    /// listener is not completed by a gamepad button (`:1617`/`:1632`), so it
    /// returns false and stays armed. Returns whether a gamepad-mode listener
    /// accepted the button (the caller then plays sound 12, `:1621`/`:1636`).
    pub fn bind_pad(&mut self, button: &str) -> bool {
        let Some((bind, mode)) = self.listening else {
            return false;
        };
        // A08-0340 / `PlayerInput.cs:1647`: a non-gamepad listener still runs
        // `FixDerpedRebinds` before the early return.
        if !matches!(mode, InputMode::XBoxGamepad | InputMode::XBoxGamepadUi) {
            self.fix_derped_rebinds_recording_keyboard();
            return false;
        }
        let Some(slot) = mode.slot() else {
            return false;
        };
        self.listening = None;
        let cur = self.registry.current_mut();
        let list = cur.input_modes[slot]
            .entry(bind.to_string())
            .or_default();
        if let Some(pos) = list.iter().position(|k| k == button) {
            list.remove(pos); // `:1622-1624`/`:1637-1639`
        } else {
            *list = vec![button.to_string()]; // `:1628`/`:1643`
        }
        self.last_bound = Some((bind, mode));
        // `FixDerpedRebinds` (`:1647`) also edits the Keyboard trio in C#'s
        // live profile; record those side edits for the live-table push.
        self.fix_derped_rebinds_recording_keyboard();
        self.resync_actions = false;
        self.resync_maps = false;
        true
    }

    /// `CheckRebindingProcessKeyboard` writes the live
    /// `PlayerInput.CurrentProfile.KeyStatus` (`PlayerInput.cs:1667-1673`) —
    /// the table `Processkey` reads immediately — only for the ONE rebound
    /// trigger and ONLY when the row's mode is `InputMode.Keyboard`
    /// (`:1662-1679`); a `KeyboardUI` row writes `InputModes[KeyboardUI]`
    /// (`:1680-1697`), which the in-game `Processkey` read
    /// (`:1506-1510` reads `Keyboard` outside the menu) never consults. The
    /// port keeps the live gameplay table in `settings.keybinds`/`App.keybinds`,
    /// so push the row [`Self::bind_key`] changed in the Keyboard table PLUS
    /// every Keyboard trio row `FixDerpedRebinds` (`PlayerInput.cs:1562-1580`)
    /// edited in place (the C# live table IS the profile), and the whole table
    /// after the sp9 reset row (`CopyGameplaySettingsFrom`,
    /// `PlayerInputProfile.cs:287-296`). Untouched rows stay untouched so
    /// config binds that legitimately differ from the boot-seeded profile are
    /// kept (and the unseeded `Throw` is not cleared).
    /// `KeyboardUI`/gamepad edits stay in the profile (`registry.current()`).
    /// Returns whether a row changed (the caller then re-seeds `App.keybinds`).
    pub fn sync_action_binds(
        &mut self,
        out: &mut [String; crate::input_map::BIND_COUNT],
    ) -> bool {
        let mut binds: Vec<&'static str> = Vec::new();
        if self.resync_actions {
            self.resync_actions = false;
            binds.extend(ACTION_BINDS.iter().map(|(b, _)| *b));
        }
        // `PlayerInput.cs:1662-1679` vs `:1506-1510`: only the Keyboard-mode
        // table feeds the live gameplay keybinds.
        if let Some((bind, InputMode::Keyboard)) = self.last_bound {
            binds.push(bind);
        }
        // `FixDerpedRebinds` Keyboard side edits — including the mode-mismatch
        // path (`PlayerInput.cs:1647`/`:1698`) — reach the live table too.
        binds.extend(self.changed_binds.drain(..));
        let cur = self.registry.current();
        let mut changed = false;
        for bind in binds {
            let Some(&(_, action)) = ACTION_BINDS.iter().find(|(b, _)| *b == bind) else {
                continue;
            };
            let name = cur.input_modes[0]
                .get(bind)
                .and_then(|keys| keys.first())
                .cloned()
                .unwrap_or_default();
            if out[action.index()] != name {
                out[action.index()] = name;
                changed = true;
            }
        }
        changed
    }

    /// The map-group half of the live-table push: `bindings4`'s six rows edit
    /// the same `PlayerInput.CurrentProfile` the gameplay read consults
    /// (`UIKeybindingListItem.cs:28-41` → `PlayerInput.cs:1673` writes
    /// `InputModes[Keyboard].KeyStatus`, `PlayerInput.cs:1539` reads it), so the
    /// port must push the changed row into `settings.map_binds`/`App.map_binds`
    /// just like [`Self::sync_action_binds`] does for `ACTION_BINDS`, and the
    /// whole map table after the sp11 reset row (`CopyMapSettingsFrom`,
    /// `PlayerInputProfile.cs:308-311`). A `KeyboardUI` edit writes
    /// `InputModes[KeyboardUI]` (`:1685-1691`) and must not touch the gameplay
    /// map table. Returns whether a row changed (the caller then re-seeds
    /// `App.map_binds`).
    pub fn sync_map_binds(
        &mut self,
        out: &mut [String; crate::input_map::MAP_BIND_COUNT],
    ) -> bool {
        let mut binds: Vec<&'static str> = Vec::new();
        if self.resync_maps {
            self.resync_maps = false;
            binds.extend(MAP_ACTION_BINDS.iter().map(|(b, _)| *b));
        }
        if let Some((bind, InputMode::Keyboard)) = self.last_bound {
            binds.push(bind);
        }
        let cur = self.registry.current();
        let mut changed = false;
        for bind in binds {
            let Some(&(_, action)) = MAP_ACTION_BINDS.iter().find(|(b, _)| *b == bind) else {
                continue;
            };
            let name = cur.input_modes[0]
                .get(bind)
                .and_then(|keys| keys.first())
                .cloned()
                .unwrap_or_default();
            if out[action.index()] != name {
                out[action.index()] = name;
                changed = true;
            }
        }
        changed
    }

    /// `PlayerInput.FixDerpedRebinds` (`PlayerInput.cs:1562-1580`): the
    /// MouseLeft/MouseRight/Inventory trio must stay bound in every non-Mouse
    /// mode — shared keys are removed from both lists (`FixKeysConflict`,
    /// `:1582-1597`) and a trigger left empty is restored from the copyable
    /// original (`ResetKeyBinding`, `:1599-1608`).
    fn fix_derped_rebinds(&mut self) {
        const TRIO: [&str; 3] = ["MouseLeft", "MouseRight", "Inventory"];
        let name = self.registry.copyable_profile_name().to_string();
        let original = self.registry.original(&name).clone();
        let cur = self.registry.current_mut();
        for mode in [
            InputMode::Keyboard,
            InputMode::KeyboardUi,
            InputMode::XBoxGamepad,
            InputMode::XBoxGamepadUi,
        ] {
            let Some(slot) = mode.slot() else { continue };
            for i in 0..TRIO.len() {
                for j in (i + 1)..TRIO.len() {
                    let shared: Vec<String> = cur.input_modes[slot]
                        .get(TRIO[i])
                        .map(|a| {
                            // `Enumerable.Intersect` yields each shared key
                            // once (A08-0341).
                            let mut shared: Vec<String> = Vec::new();
                            for k in a {
                                if !shared.contains(k)
                                    && cur.input_modes[slot]
                                        .get(TRIO[j])
                                        .is_some_and(|b| b.iter().any(|x| x == k))
                                {
                                    shared.push(k.clone());
                                }
                            }
                            shared
                        })
                        .unwrap_or_default();
                    for key in shared {
                        // `List.Remove` removes the FIRST occurrence only
                        // (A08-0341 / `PlayerInput.cs:1590-1594`).
                        for trigger in [TRIO[i], TRIO[j]] {
                            if let Some(list) = cur.input_modes[slot].get_mut(trigger) {
                                if let Some(pos) = list.iter().position(|k| *k == key) {
                                    list.remove(pos);
                                }
                            }
                        }
                    }
                }
            }
            for trigger in TRIO {
                let empty = cur.input_modes[slot]
                    .get(trigger)
                    .is_none_or(|l| l.is_empty());
                if empty {
                    let restored = original.keys(mode, trigger).to_vec();
                    cur.input_modes[slot].insert(trigger.to_string(), restored);
                }
            }
        }
    }

    /// `FixDerpedRebinds` on the non-matching listener paths
    /// (`PlayerInput.cs:1647`/`:1698`) and on a gamepad bind (`:1647`): the C#
    /// repairs the profile even when the pressed input did not complete the
    /// listener, and its live table IS the profile. Records the Keyboard trio
    /// rows it changed so [`Self::sync_action_binds`] pushes them live.
    fn fix_derped_rebinds_recording_keyboard(&mut self) {
        const TRIO: [&str; 3] = ["MouseLeft", "MouseRight", "Inventory"];
        let before =
            TRIO.map(|t| self.registry.current().keys(InputMode::Keyboard, t).to_vec());
        self.fix_derped_rebinds();
        for (i, trigger) in TRIO.into_iter().enumerate() {
            if before[i] != self.registry.current().keys(InputMode::Keyboard, trigger)
                && !self.changed_binds.contains(&trigger)
            {
                self.changed_binds.push(trigger);
            }
        }
    }

    /// `UIScrollbar.LeftMouseUp` (`UIScrollbar.cs:145-149`) + the slider row's
    /// lock release (`UIKeybindingSliderItem.cs:48-51`): the pointer let go.
    pub fn release_drag(&mut self) {
        self.scroll_drag = None;
        self.slider_lock = None;
    }

    /// `FadedMouseOver`'s hover-enter cue (`UIManageControls.cs:936-941`):
    /// `SoundEngine.PlaySound(12)` fires when the Back plate gains the mouse.
    /// Returns the edge for the caller's audio.
    pub fn back_hover_tick(&mut self, hovering: bool) -> bool {
        let edge = !self.back_was_hover && hovering;
        self.back_was_hover = hovering;
        edge
    }

    /// `UIKeybindingSliderItem.DrawSelf` (`:106-109`): every frame the row is
    /// RAW-hovered (`IsMouseHovering` — not the lock-forced `flag`, `:63-71`)
    /// and the profile allows editing, its `_SlideGamepadAction` runs. The
    /// menu's gamepad `_SlideGamepadAction` for sp3..sp8 is
    /// `HandleSliderHorizontalInput(value, 0, 0.95, deadzone, 0.35)` (`:457-504`),
    /// sp18 is the 3-arg form (`:615-624`), sp19 the `INV_MOVE_OPTION_CD`
    /// cooldown step (`:633-650`) — the port's `step_*` methods. `stick_x` is
    /// the caller's left-stick poll (`GamepadThumbstickLeft.X`); the port has
    /// no gamepad axis source yet, so the host passes `0.0` (the no-deflection
    /// value: `HandleSliderHorizontalInput` leaves the value unchanged).
    pub fn slide_gamepad_hovered(&mut self, screen: Vec2, mouse: Vec2, stick_x: f32) {
        if !self.registry.current().allow_editing {
            return;
        }
        let l = layout(screen, self);
        let content = place(self, l.list);
        let in_list = crate::ui::in_rect(mouse, l.list);
        if !in_list {
            return;
        }
        let Some(bind) = content
            .rows
            .iter()
            .find(|r| row_action(r.bind) == RowAction::Slider && crate::ui::in_rect(mouse, r.rect))
            .map(|r| r.bind)
        else {
            return;
        };
        match bind {
            "sp18" => self.step_radial_hold(stick_x),
            "sp19" => self.step_inventory_move(stick_x),
            "sp3" | "sp4" | "sp5" | "sp6" | "sp7" | "sp8" => {
                self.step_deadzone_slider(bind, stick_x);
            }
            _ => {}
        }
    }

    /// `UIScrollbar.DrawSelf`'s drag (`UIScrollbar.cs:109-112`) and the locked
    /// slider row's `:94-100` write: while the left button is held, the latched
    /// handle/bar value re-derives from the pointer every frame. A slider row's
    /// `_SlideKeyboardAction` runs only once `rightLock == _sliderIDInPage`
    /// (`:97`), i.e. the held frame after the frame that latched it (the press
    /// inside the bar, or a held frame whose pointer enters the bar).
    pub fn drag(&mut self, screen: Vec2, mouse: Vec2, mouse_left: bool) {
        if !mouse_left {
            self.release_drag();
            return;
        }
        let l = layout(screen, self);
        let content = place(self, l.list);
        if let Some(offset) = self.scroll_drag {
            let view = list_view(l.list).max(1.0);
            let max_view = content.height.max(view);
            self.scroll = crate::ui::panel::scrollbar_drag_value(
                l.scrollbar,
                view,
                max_view,
                offset,
                mouse.y,
            );
            return;
        }
        let Some(bind) = self.slider_lock else {
            // `UIKeybindingSliderItem.cs:94-105`: DrawSelf runs every held frame
            // and latches `rightHover = _sliderIDInPage` → `rightLock =
            // rightHover` whenever the pointer is inside the bar (`inBar`), even
            // when the press began outside it and even while `AllowEditing` is
            // false (`:102-105` sits outside the `:106` gate). Latch only: the
            // write requires `rightLock == _sliderIDInPage`, so it starts on
            // the next held frame (the `:97` test precedes the `:102` latch).
            self.slider_lock = content
                .rows
                .iter()
                .filter(|r| {
                    row_action(r.bind) == RowAction::Slider
                        && r.rect[1] + r.rect[3] > l.list[1]
                        && r.rect[1] < l.list[1] + l.list[3]
                })
                .find(|r| {
                    let (_, hit) = crate::ui::sliders::value_bar_rects_at(
                        r.rect[0] + r.rect[2] - 10.0,
                        r.rect[1] + 10.0 + 6.0,
                        1.0,
                    );
                    crate::ui::in_rect(mouse, hit)
                })
                .map(|r| r.bind);
            return;
        };
        // `UIKeybindingSliderItem.cs:97`: the held-pointer write requires
        // `MouseLeft` (the caller's `mouse_left`), `AllowEditing` and
        // `rightLock == _sliderIDInPage` (the lock latched above / by the press).
        if !self.registry.current().allow_editing {
            return;
        }
        let Some(row) = content.rows.iter().find(|r| r.bind == bind) else {
            return;
        };
        // `UIKeybindingSliderItem.cs:91`: `valuePosition = (X + W - 10,
        // Y + 10 + 6)`; `DrawValueBar` centres the 16 px bar on that Y.
        let (rect, _) = crate::ui::sliders::value_bar_rects_at(
            row.rect[0] + row.rect[2] - 10.0,
            row.rect[1] + 10.0 + 6.0,
            1.0,
        );
        let value = crate::ui::sliders::value_bar_value(rect, mouse.x);
        self.apply_slider_value(bind, value);
    }

    /// `UIKeybindingSliderItem.cs:97-100`'s `_SlideKeyboardAction(obj)`: the
    /// mouse setter behind each slider row's bind id.
    fn apply_slider_value(&mut self, bind: &str, value: f32) {
        match bind {
            "sp18" => self.set_radial_hold_fraction(value),
            "sp19" => self.set_inventory_move_fraction(value),
            sp => {
                self.set_deadzone_slider(sp, value);
            }
        }
    }

    /// `SnapButtonClick` (sp1, `:751-785`): gated on `AllowEditing`, plays
    /// sound 12 (the returned flag — the caller owns the side effect, the
    /// `world_load.rs` convention). If the Snap family is fully bound in
    /// BOTH gamepad modes, clear it; otherwise clear the Radial family and
    /// bind Snap to the canonical directions in both modes.
    pub fn click_snap_toggle(&mut self) -> bool {
        if !self.registry.current().allow_editing {
            return false;
        }
        let cur = self.registry.current_mut();
        if cur.using_dpad_movekeys() {
            clear_dpad_family(cur, "DpadSnap");
        } else {
            clear_dpad_family(cur, "DpadRadial");
            bind_dpad_family(cur, "DpadSnap");
        }
        true
    }

    /// `RadialButtonClick` (sp2, `:787-821`): the mirror image — the Radial
    /// family toggles, the Snap family is the one cleared on enable.
    pub fn click_radial_toggle(&mut self) -> bool {
        if !self.registry.current().allow_editing {
            return false;
        }
        let cur = self.registry.current_mut();
        if cur.using_dpad_hotbar() {
            clear_dpad_family(cur, "DpadRadial");
        } else {
            clear_dpad_family(cur, "DpadSnap");
            bind_dpad_family(cur, "DpadRadial");
        }
        true
    }

    /// The sp9-sp13 reset rows (`:505-554`): copy from
    /// `OriginalProfiles[GetCopyableProfileName()]` in the row's mode. A
    /// `Keyboard`-mode sp9/sp11 reset marks the live table for a re-push
    /// (`CopyKeysFrom` replaces every row in the C# profile, which IS the live
    /// table). Returns false when the row id is not a reset row.
    pub fn click_reset_row(&mut self, sp: &str, mode: InputMode) -> bool {
        let name = self.registry.copyable_profile_name().to_string();
        let source = self.registry.original(&name).clone();
        let cur = self.registry.current_mut();
        match sp {
            "sp9" => cur.copy_gameplay_settings_from(&source, mode),
            "sp10" => cur.copy_hotbar_settings_from(&source, mode),
            "sp11" => cur.copy_map_settings_from(&source, mode),
            "sp12" => cur.copy_gamepad_settings_from(&source, mode),
            "sp13" => cur.copy_gamepad_advanced_settings_from(&source, mode),
            _ => return false,
        }
        if mode == InputMode::Keyboard {
            match sp {
                "sp9" => self.resync_actions = true,
                "sp11" => self.resync_maps = true,
                _ => {}
            }
        }
        true
    }

    /// The sp14-sp17 invert toggles (`:555-602`): `AllowEditing`-gated flips.
    pub fn click_invert_toggle(&mut self, sp: &str) -> bool {
        let cur = self.registry.current_mut();
        if !cur.allow_editing {
            return false;
        }
        match sp {
            "sp14" => cur.left_thumbstick_invert_x = !cur.left_thumbstick_invert_x,
            "sp15" => cur.left_thumbstick_invert_y = !cur.left_thumbstick_invert_y,
            "sp16" => cur.right_thumbstick_invert_x = !cur.right_thumbstick_invert_x,
            "sp17" => cur.right_thumbstick_invert_y = !cur.right_thumbstick_invert_y,
            _ => return false,
        }
        true
    }

    /// The sp20 dash toggle (`:651-667`): the two-state flip, NO
    /// `AllowEditing` gate (it edits `Player.Settings`, not the profile).
    pub fn click_dash_toggle(&mut self) {
        self.dash_control = cycle_dash_control(self.dash_control);
    }

    /// The sp21/sp22 pan-control cycles (`:668-699`):
    /// `Utils.CycleControlControl_OffOnClickHold`, no editing gate.
    pub fn click_pan_cycle(&mut self, sp: &str) -> bool {
        let cur = self.registry.current_mut();
        match sp {
            "sp21" => {
                cur.pan_control_keyboard = cycle_control_off_on_click_hold(cur.pan_control_keyboard)
            }
            "sp22" => {
                cur.pan_control_gamepad = cycle_control_off_on_click_hold(cur.pan_control_gamepad)
            }
            _ => return false,
        }
        true
    }

    /// The sp21/sp22 label key (`:670-677`/`:686-693`).
    pub fn pan_label_key(mode: ButtonControlMode) -> &'static str {
        match mode {
            ButtonControlMode::OnAlways => "UI.PanControlMode_OnAlways",
            ButtonControlMode::OffAlways => "UI.PanControlMode_OffAlways",
            ButtonControlMode::Hold => "UI.PanControlMode_Hold",
            ButtonControlMode::Click => "UI.PanControlMode_Click",
            ButtonControlMode::Unknown(_) => "???",
        }
    }

    /// The sp3-sp8 deadzone sliders' mouse set (`:457-504`): the value is
    /// the raw fraction; the label appends the `"P1"` percent. The gamepad
    /// step is [`Self::step_deadzone_slider`].
    pub fn set_deadzone_slider(&mut self, sp: &str, value: f32) -> bool {
        let cur = self.registry.current_mut();
        match sp {
            "sp3" => cur.triggers_deadzone = value,
            "sp4" => cur.interface_deadzone_x = value,
            "sp5" => cur.left_thumbstick_deadzone_x = value,
            "sp6" => cur.left_thumbstick_deadzone_y = value,
            "sp7" => cur.right_thumbstick_deadzone_x = value,
            "sp8" => cur.right_thumbstick_deadzone_y = value,
            _ => return false,
        }
        true
    }

    /// The sp3-sp8 gamepad step (`:463`, `:471`, `:479` etc.): all six ride
    /// `HandleSliderHorizontalInput(value, 0, 0.95, deadZone, 0.35)` — sp4
    /// uses the CONSTANT 0.35 deadzone, the other five the profile's
    /// `InterfaceDeadzoneX`. `stick_x` is the caller's gamepad poll.
    pub fn step_deadzone_slider(&mut self, sp: &str, stick_x: f32) -> bool {
        // `UIKeybindingSliderItem.cs:106`: the gamepad step runs only while
        // `AllowEditing`.
        if !self.registry.current().allow_editing {
            return false;
        }
        let cur = self.registry.current_mut();
        let deadzone = if sp == "sp4" {
            0.35
        } else {
            cur.interface_deadzone_x
        };
        let value = match sp {
            "sp3" => cur.triggers_deadzone,
            "sp4" => cur.interface_deadzone_x,
            "sp5" => cur.left_thumbstick_deadzone_x,
            "sp6" => cur.left_thumbstick_deadzone_y,
            "sp7" => cur.right_thumbstick_deadzone_x,
            "sp8" => cur.right_thumbstick_deadzone_y,
            _ => return false,
        };
        let stepped = handle_slider_horizontal_input(value, 0.0, 0.95, deadzone, 0.35, stick_x);
        self.set_deadzone_slider(sp, stepped)
    }

    /// The sp18 radial-hold slider (`:603-624`): the fraction maps to
    /// `(int)(f * 301)` ticks; a full 301 lands on -1 (radial OFF). The
    /// getter reads -1 as 1.0.
    pub fn set_radial_hold_fraction(&mut self, f: f32) {
        let cur = self.registry.current_mut();
        cur.hotbar_radial_hold_time_required = (f * 301.0) as i32;
        if cur.hotbar_radial_hold_time_required as f32 == 301.0 {
            cur.hotbar_radial_hold_time_required = -1;
        }
    }

    /// The sp18 getter fraction (`:608`): -1 → 1, else ticks/301.
    pub fn radial_hold_fraction(&self) -> f32 {
        let t = self.registry.current().hotbar_radial_hold_time_required;
        if t == -1 { 1.0 } else { t as f32 / 301.0 }
    }

    /// The sp18 gamepad step (`:615-624`): the 3-arg
    /// `HandleSliderHorizontalInput` form — deadzone = `InterfaceDeadzoneX`,
    /// sensitivity = the 0.5 default.
    pub fn step_radial_hold(&mut self, stick_x: f32) {
        if !self.registry.current().allow_editing {
            return;
        }
        let deadzone = self.registry.current().interface_deadzone_x;
        let f = handle_slider_horizontal_input(
            self.radial_hold_fraction(),
            0.0,
            1.0,
            deadzone,
            0.5,
            stick_x,
        );
        self.set_radial_hold_fraction(f);
    }

    /// The sp19 inventory-move slider's mouse set (`:630-633`):
    /// `(int)Math.Round(MathHelper.Lerp(4, 12, f))` — banker's rounding.
    pub fn set_inventory_move_fraction(&mut self, f: f32) {
        let lerped = 4.0 + (12.0 - 4.0) * f;
        self.registry.current_mut().inventory_move_cd =
            tr_core::damage::round_bankers(lerped as f64) as i32;
    }

    /// The sp19 getter fraction (`:630`): `GetLerpValue(4, 12, cd, clamped)`.
    pub fn inventory_move_fraction(&self) -> f32 {
        get_lerp_value(
            4.0,
            12.0,
            self.registry.current().inventory_move_cd as f32,
            true,
        )
    }

    /// The sp19 gamepad step (`:633-650`): the INV_MOVE_OPTION_CD cooldown
    /// decrements first; at 0 the slider steps and, when the fraction
    /// actually moved, the cooldown re-arms to 8 and the CD moves ONE tick
    /// toward the step, clamped 4..12.
    pub fn step_inventory_move(&mut self, stick_x: f32) {
        if !self.registry.current().allow_editing {
            return;
        }
        if self.inv_move_option_cd > 0 {
            self.inv_move_option_cd -= 1;
        }
        if self.inv_move_option_cd == 0 {
            let deadzone = self.registry.current().interface_deadzone_x;
            let lerp_value = self.inventory_move_fraction();
            let num = handle_slider_horizontal_input(lerp_value, 0.0, 1.0, deadzone, 0.5, stick_x);
            if lerp_value != num {
                self.inv_move_option_cd = 8;
                let sign = (num - lerp_value).signum() as i32;
                let cd = self.registry.current().inventory_move_cd + sign;
                self.registry.current_mut().inventory_move_cd = cd.clamp(4, 12);
            }
        }
    }
}

/// The shared border rule of the four `ManageBorder*` handlers
/// (`:839-901`): `hover` = None (no hover), Some(true) (first
/// button hovered), Some(false) (second hovered). The C# only repaints the
/// pair on a hover transition — `ManageBorder*On` on enter, `...Off` on leave
/// — and the click handlers (`:823-837`, `:863-877`) never touch a colour, so
/// a click while hovered leaves the OLD active tab's Silver until hover-out.
/// Silver (192,192,192) marks the active tab at rest, Black the inactive; the
/// hovered border is `Main.OurFavoriteColor` regardless. Until the pair's
/// first hover the inactive border stays `Color.Transparent` (`:171`/`:179`).
fn tab_borders(
    first_active: bool,
    hover: Option<bool>,
    borders: &std::cell::Cell<([u8; 4], [u8; 4])>,
    latched_hover: &std::cell::Cell<Option<bool>>,
) -> ([u8; 4], [u8; 4]) {
    const SILVER: [u8; 4] = [192, 192, 192, 255];
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    let previous = latched_hover.get();
    if previous != hover {
        let resting = |active: bool| if active { SILVER } else { BLACK };
        let next = match hover {
            // `ManageBorderKeyboardOn`/`ManageBorderGameplayOn` (`:839-843`,
            // `:879-883`) and their gamepad/menu twins (`:851-855`, `:895`).
            Some(true) => (OUR_FAVORITE_COLOR, resting(!first_active)),
            Some(false) => (resting(first_active), OUR_FAVORITE_COLOR),
            // The `Off` handlers (`:845-849`, `:857-861`, `:885-889`,
            // `:897-901`) all leave the pair at its resting colours.
            None => (resting(first_active), resting(!first_active)),
        };
        borders.set(next);
        latched_hover.set(hover);
    }
    borders.get()
}

/// The `Buttons.DPad*` names in family order 1..4 (`SnapButtonClick`
/// `:776-783`): Up, Right, Down, Left.
const DPAD_DIRS: [&str; 4] = ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"];

/// Clear one dpad family in BOTH gamepad modes (`:758-775` etc.).
fn clear_dpad_family(profile: &mut crate::input_profiles::PlayerInputProfile, family: &str) {
    for mode in [InputMode::XBoxGamepad, InputMode::XBoxGamepadUi] {
        let slot = mode.slot().expect("gamepad modes have slots");
        for i in 1..=4 {
            profile.input_modes[slot]
                .get_mut(&format!("{family}{i}"))
                .expect("SetupKeys seeded every known trigger")
                .clear();
        }
    }
}

/// Bind one dpad family to the canonical directions in BOTH gamepad modes
/// (`:776-783` etc.) — a fresh single-element list per trigger.
fn bind_dpad_family(profile: &mut crate::input_profiles::PlayerInputProfile, family: &str) {
    for mode in [InputMode::XBoxGamepad, InputMode::XBoxGamepadUi] {
        let slot = mode.slot().expect("gamepad modes have slots");
        for (i, dir) in DPAD_DIRS.iter().enumerate() {
            profile.input_modes[slot]
                .insert(format!("{family}{}", i + 1), vec![(*dir).to_string()]);
        }
    }
}

// --- The row labels (the lang reads the rows draw) ----------------------------

/// The sp3-sp8 slider labels (`:458`, `:466`, `:474`, `:482`, `:486`,
/// `:490`, `:498`): `Lang.menu[199..204] + " (" + value.ToString("P1") + ")"`.
pub fn deadzone_label(sp: &str, value: f32) -> Option<String> {
    let menu = match sp {
        "sp3" => 199,
        "sp4" => 200,
        "sp5" => 201,
        "sp6" => 202,
        "sp7" => 203,
        "sp8" => 204,
        _ => return None,
    };
    Some(format!(
        "{} ({})",
        crate::lang::menu(menu),
        format_percent_p1(value)
    ))
}

/// The sp18 label (`:604-608`): -1 → `Lang.menu[228]` (radial off), else
/// `Lang.menu[227] + " (" + (ticks/60).ToString("F2") + "s)"`.
pub fn radial_hold_label(ticks: i32) -> String {
    if ticks == -1 {
        crate::lang::menu(228)
    } else {
        format!(
            "{} ({}s)",
            crate::lang::menu(227),
            format_fixed_f2(ticks as f32 / 60.0)
        )
    }
}

/// The sp19 label (`:626-630`): `Lang.menu[252] + " (" + (cd/60).ToString("F2") + "s)"`.
pub fn inventory_move_label(cd: i32) -> String {
    format!(
        "{} ({}s)",
        crate::lang::menu(252),
        format_fixed_f2(cd as f32 / 60.0)
    )
}

/// The active culture's `NumberDecimalSeparator` — `, ` on the shipped
/// de/it/fr/es/ru/pt/pl cultures, `.` elsewhere (`LanguageManager.cs:95-98`
/// applies the game language as `Thread.CurrentThread.CurrentCulture`), the
/// same split `ui/journey.rs::format_f2` uses.
fn culture_decimal_separator() -> char {
    use tr_core::localization::GameCulture;
    match crate::lang::active_culture() {
        GameCulture::German
        | GameCulture::Italian
        | GameCulture::French
        | GameCulture::Spanish
        | GameCulture::Russian
        | GameCulture::Portuguese
        | GameCulture::Polish => ',',
        _ => '.',
    }
}

/// .NET Framework's `Single.ToString()` rounds the float to 7 significant
/// decimal digits first (the `G7` representation), then the format specifier
/// scales and rounds half-away-from-zero; widening the exact binary f32 to
/// f64 instead makes `0.9565f` (exact 0.9564999938…) format one tenth low.
fn single_g7(value: f32) -> f64 {
    let v = value as f64;
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let exp = v.abs().log10().floor();
    let scale = 10f64.powf(6.0 - exp);
    (v * scale).round() / scale
}

/// .NET's `"P1"` percent format on the deadzone floats: ×100, one decimal,
/// `%` appended — the same half-away-from-zero custom-format rounding the
/// loading screen's `"0.0%"` documents (`generation_progress::format_percent`).
/// `P1` is a STANDARD specifier, so the separator before `%` follows the
/// active culture's `PercentPositivePattern` (0 = `"n %"`).
pub fn format_percent_p1(value: f32) -> String {
    let scaled = (single_g7(value) * 100.0 * 10.0).round() / 10.0;
    let text = format!("{scaled:.1}");
    let text = if culture_decimal_separator() == ',' {
        text.replace('.', ",")
    } else {
        text
    };
    if crate::lang::active_culture().percent_positive_pattern() == 0 {
        format!("{text} %")
    } else {
        format!("{text}%")
    }
}

/// .NET's `"F2"` fixed format: two decimals, half-away-from-zero on the
/// scaled value (the custom-format rule, as `"P1"` above), with the culture's
/// decimal separator.
pub fn format_fixed_f2(value: f32) -> String {
    let scaled = (single_g7(value) * 100.0).round() / 100.0;
    let text = format!("{scaled:.2}");
    if culture_decimal_separator() == ',' {
        text.replace('.', ",")
    } else {
        text
    }
}

/// The Back button's hover pair (`FadedMouseOver`/`FadedMouseOut`,
/// `:936-947`): over → `(73, 94, 171)` + `Colors.FancyUIFatButtonMouseOver`
/// (sound 12 is the caller's side effect); out → `(63, 82, 151) * 0.7f` +
/// black. Returns `(background, border)`.
pub fn back_button_colors(hover: bool) -> ([u8; 4], [u8; 4]) {
    if hover {
        ([73, 94, 171, 255], FANCY_UI_FAT_BUTTON_MOUSE_OVER)
    } else {
        (
            color::mul([63, 82, 151, 255], 0.7),
            uistate::TEXT_PANEL_BORDER,
        )
    }
}

/// The profile/style buttons' base colour (`:216`, `:226`):
/// `new Color(73, 94, 171, 255) * 0.9f`.
pub fn simple_button_color() -> [u8; 4] {
    color::mul([73, 94, 171, 255], 0.9)
}

// ---------------------------------------------------------------------------
// The screen's geometry — `UIManageControls.OnInitialize` (`:130-272`)
// ---------------------------------------------------------------------------
//
// The C# appends a UIElement tree; the port resolves the same styles through
// `uistate::resolve` (`UIElement.cs:306-322`) so the header, list and footer
// share the source's constants. `UIPanel`'s ctor pads by `_cornerSize = 12`
// (`UIPanel.cs:29`), the outer list pads 20 between groups (`:241`), each group
// list 5 between rows (`:339`).

/// `UIPanel`'s `SetPadding(_cornerSize)` (`UIPanel.cs:29`).
pub const PANEL_PADDING: f32 = 12.0;
/// The group title plate (`:381-386`, the `Height.Set(totalHeight + 30f + 16f)`
/// at `:390`).
pub const GROUP_TITLE_H: f32 = 30.0;
/// The title plate's `UITextPanel` `MinHeight` (`UITextPanel.cs:132-134`):
/// `(large ? 32 : 16) * 0.7 + PaddingTop + PaddingBottom` — `large` defaults
/// false in the ctor at `UIManageControls.cs:381`, padding is the `UIPanel`
/// ctor's 12 (`UIPanel.cs:32`), so `11.2 + 24 = 35.2`.
pub const GROUP_TITLE_PLATE_H: f32 = 16.0 * 0.7 + 24.0;
/// The group panel's bottom inset (`:330`/`:390`).
pub const GROUP_INSET: f32 = 16.0;
/// One sortable row (`uISortableElement.Height.Set(30f, 0f)`, `:401`).
pub const ROW_H: f32 = 30.0;
/// The group list's `ListPadding` (`:339`).
pub const ROW_PADDING: f32 = 5.0;
/// The outer list's `ListPadding` (`:241`).
pub const GROUP_PADDING: f32 = 20.0;
/// `_uilist.Width.Set(-25f, 1f)` (`:237`) — the scrollbar gutter.
pub const LIST_GUTTER: f32 = 25.0;
/// The row title/value text scale (`Vector2(0.8f)`, `UIKeybindingListItem.cs:57`).
pub const ROW_TEXT_SCALE: f32 = 0.8;

/// The resolved screen rects (`:130-272`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsLayout {
    /// The `_outerContainer` (`:136-142`).
    pub outer: [f32; 4],
    /// The `UIPanel` (`:143-147`).
    pub panel: [f32; 4],
    /// The `UI.Keybindings` plate (`:253-259`), centred above the panel.
    pub title: [f32; 4],
    /// The `UI.Back` plate (`:260-270`), centred below the panel.
    pub back: [f32; 4],
    /// The scrolling bind list (`:236-242`), already a scrolling viewport:
    /// `[x, y, w, h]` where `h` is the list height, not the content.
    pub list: [f32; 4],
    /// The scrollbar gutter (`:245-252`).
    pub scrollbar: [f32; 4],
    /// The keyboard / gamepad tab cells (`:148-165`).
    pub keyboard: [f32; 4],
    pub gamepad: [f32; 4],
    /// The gameplay / menu tab cells (`:182-199`).
    pub gameplay: [f32; 4],
    pub menu: [f32; 4],
    /// The controller-glyph style button (`:216-225`) and the profile button
    /// (`:226-235`).
    pub glyph: [f32; 4],
    pub profile: [f32; 4],
    /// The panel's inner rect (the 12 px `UIPanel` padding).
    pub inner: [f32; 4],
}

/// The C#'s `_uilist` height is `(container height - 50)` and the scrollbar is
/// `(container height - 67)` with an 11 px bottom margin (`:238`, `:247-250`).
pub fn layout(screen: Vec2, state: &ManageControlsState) -> ControlsLayout {
    let parent = [0.0, 0.0, screen.x, screen.y];
    let (width, max_w) = state.outer_width();
    let outer = uistate::resolve(
        parent,
        Style::px(0.0),
        state.outer_top,
        width,
        state.outer_height,
        0.5, // HAlign = 0.5f (`:136`)
        0.0,
        0.0,
        0.0,
        max_w, // MaxWidth = (600, 0) (`:133`)
        [0.0; 4],
    );
    let panel = uistate::resolve(
        outer,
        Style::px(0.0),
        Style::px(0.0),
        Style::pct(1.0),
        Style::new(-110.0, 1.0), // `Height.Set(-110f, 1f)` (`:140`)
        0.0,
        0.0,
        0.0,
        0.0,
        outer[2],
        [0.0; 4],
    );
    let inner = uistate::inner(panel, [PANEL_PADDING; 4]);
    let list_w = (inner[2] - LIST_GUTTER).max(0.0);
    let list_h = (inner[3] - 50.0).max(0.0);
    // `_uilist.VAlign = 1f` (`:239`): bottom-anchored inside the panel's inner.
    let list = [inner[0], inner[1] + inner[3] - list_h, list_w, list_h];
    let bar_h = (inner[3] - 67.0).max(0.0);
    let scrollbar = [
        inner[0] + inner[2] - 20.0,
        inner[1] + inner[3] - 11.0 - bar_h,
        20.0,
        bar_h,
    ];
    // The tab buttons are the `Settings_Inputs` frames: `UIImageFramed` sizes
    // itself to the source frame (`UIImageFramed.cs:20-21`). The retail
    // `Settings_Inputs` sheet is 136x68, so its 2x2 cells are 68x34; the vs
    // pair's `Settings_Inputs_2` is 68x68 → 34x34 cells. The Left offsets are
    // the C# 0 / 76 / 172 / 212 (`UIManageControls.cs:151,160,185,194`).
    let tab = |dx: f32, size: [f32; 2]| [inner[0] + dx, inner[1] + 8.0, size[0], size[1]];
    let keyboard = tab(0.0, [68.0, 34.0]);
    let gamepad = tab(76.0, [68.0, 34.0]);
    let gameplay = tab(172.0, [34.0, 34.0]);
    let menu = tab(212.0, [34.0, 34.0]);
    // HAlign=1 with MarginRight (`:216-235`).
    let glyph = [
        inner[0] + inner[2] - 100.0 - 220.0,
        inner[1] + 8.0,
        100.0,
        30.0,
    ];
    let profile = [
        inner[0] + inner[2] - 180.0 - 30.0,
        inner[1] + 8.0,
        180.0,
        30.0,
    ];
    // `UITextPanel` title: HAlign 0.5, `Left.Set(-10f)` (`:256`), Top -45,
    // Padding 15 (`:253-259`); the plate's min size is the large-font text
    // (`UITextPanel.cs:132-134`). The C# sets no `Width` (`:253-259`), so
    // `Recalculate` clamps the width up to `MinWidth` (`UIElement.cs:315`); the
    // 220 here is only the HAlign centre anchor and the drawn plate uses the
    // measured minimum (`draw_screen`, F11).
    let title_h = 32.0 * 0.7 + 30.0;
    let title_w = 220.0;
    let title = [
        outer[0] - 10.0 + outer[2] * 0.5 - title_w * 0.5,
        outer[1] - 45.0,
        title_w,
        title_h,
    ];
    // Back: width = half - 10, height 50, VAlign 1, HAlign 0.5, Top -45
    // (`:260-270`).
    let back_w = (outer[2] * 0.5 - 10.0).max(0.0);
    let back = [
        outer[0] + outer[2] * 0.5 - back_w * 0.5,
        outer[1] + outer[3] - 50.0 - 45.0,
        back_w,
        50.0,
    ];
    ControlsLayout {
        outer,
        panel,
        title,
        back,
        list,
        scrollbar,
        keyboard,
        gamepad,
        gameplay,
        menu,
        glyph,
        profile,
        inner,
    }
}

/// One group's resolved geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGroup {
    pub index: usize,
    /// The `UIPanel` (`:328-333`, `VAlign = 1f`, height `group - 16`).
    pub panel: [f32; 4],
    /// The title plate (`:381-386`), centred at the group's top.
    pub title: [f32; 4],
    /// The group's full height (`totalHeight + 30 + 16`, `:390`).
    pub height: f32,
}

/// One bind row's resolved geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedBindRow {
    pub group: usize,
    pub row: usize,
    pub bind: &'static str,
    /// The row's `UISortableElement` (`:394-439`): 30 px tall, full / half /
    /// half-centred by the row's placement.
    pub rect: [f32; 4],
    /// `CreateElementGroup`'s group colour (`:360`).
    pub color: [u8; 4],
}

/// The list's placed content — the groups + rows at the current scroll.
#[derive(Clone, Debug, Default)]
pub struct ControlsContent {
    pub groups: Vec<PlacedGroup>,
    pub rows: Vec<PlacedBindRow>,
    /// `UIList.GetTotalHeight()` of the outer list (the scroll clamp).
    pub height: f32,
}

/// `BindGroup::height()` with the C# `totalHeight + 30 + 16` (`:388-390`).
fn group_height(group: &BindGroup) -> f32 {
    let lines = group.rows.iter().filter(|r| r.h_align != 1.0).count();
    let padding = if lines == 1 { 0.0 } else { ROW_PADDING };
    lines as f32 * (ROW_H + padding) + GROUP_TITLE_H + GROUP_INSET
}

/// `UIList`'s inner (viewport) height: the list's `PaddingBottom = 5`
/// (`UIManageControls.cs:240`) shrinks `GetInnerDimensions().Height`
/// (`UIElement.cs:301`), which is what `UpdateScrollbar` feeds `SetView`
/// (`UIList.cs:134-135`).
pub fn list_view(list: [f32; 4]) -> f32 {
    (list[3] - 5.0).max(0.0)
}

/// Lay the active mode's groups out inside `list`, scrolled by
/// `state.scroll`. Mirrors the C#'s `UIList` stacking: groups 20 px apart, rows
/// 30+5, the row list starting 36 px into each group (title 30 + the panel's
/// 6 px top inset after its 12 px padding and 8 px list inset).
pub fn place(state: &ManageControlsState, list: [f32; 4]) -> ControlsContent {
    let mode = state.active_mode();
    let groups = assemble_groups(mode);
    // `UIList.RecalculateChildren`'s total: every group plus its 20 px padding.
    let total_h: f32 = groups.iter().map(|g| group_height(g) + GROUP_PADDING).sum();
    let scroll = state.scroll.clamp(0.0, (total_h - list_view(list)).max(0.0));
    let mut out = ControlsContent::default();
    let mut cursor = 0.0f32;
    for group in groups.iter() {
        let h = group_height(group);
        let group_top = list[1] + cursor - scroll;
        out.groups.push(PlacedGroup {
            index: group.element_index,
            panel: [
                list[0],
                group_top + GROUP_INSET,
                list[2],
                (h - GROUP_INSET).max(0.0),
            ],
            title: [list[0], group_top, list[2], GROUP_TITLE_H],
            height: h,
        });
        let rows_top = group_top + GROUP_TITLE_H + GROUP_TITLE_H / 5.0;
        // The rows are children of the group `UIPanel`'s inner `UIList`
        // (`UIManageControls.cs:328-340`): `UIPanel.SetPadding(12)` in its ctor
        // (`UIPanel.cs:32`) shrinks the row parent to the panel's **inner**
        // rect, so the row origin/width come from there, not from the outer
        // list rect (`:423-437`). `Width.Set(-5f, 0.5f)` is `0.5*W - 5` over
        // that inner width; the half-single-line branch is a bare `0.5*W`
        // (`:404-412`).
        let rows_x = list[0] + PANEL_PADDING;
        let row_w = (list[2] - PANEL_PADDING * 2.0).max(0.0);
        let thin_w = (row_w * 0.5 - ROW_PADDING).max(0.0);
        let single_w = (row_w * 0.5).max(0.0);
        let mut line = 0usize;
        let mut i = 0usize;
        while i < group.rows.len() {
            let placed = group.rows[i];
            // `CreateElementGroup` puts a thin pair's two rows in ONE
            // `UISortableElement` (`:423-437`): the `HAlign = 1` partner shares
            // the previous line's y.
            let row_line = if placed.h_align == 1.0 {
                line.saturating_sub(1)
            } else {
                line
            };
            let y = rows_top + row_line as f32 * (ROW_H + ROW_PADDING);
            let (x, w) = match (placed.h_align, placed.width.px) {
                // `_BindingsHalfSingleLine`: `Width.Set(0f, 0.5f)`, HAlign 0.5
                // (`:404-412`) — a bare half-width element centred in the inner
                // rect.
                (0.5, 0.0) => (rows_x + (row_w - single_w) * 0.5, single_w),
                // Thin partner: `HAlign = 1f` right-aligns `0.5W - 5`
                // (`:431-436`).
                (1.0, _) => (rows_x + row_w - thin_w, thin_w),
                // Thin first half: default HAlign 0 (`:423-427`).
                (_, p) if p < 0.0 => (rows_x, thin_w),
                // Full line: `Width.Set(0f, 1f)` (`:414-422`).
                _ => (rows_x, row_w),
            };
            out.rows.push(PlacedBindRow {
                group: group.element_index,
                row: i,
                bind: placed.bind,
                rect: [x, y, w, ROW_H],
                color: group_panel_color(group.element_index),
            });
            if placed.h_align != 1.0 {
                line += 1;
            }
            i += 1;
        }
        cursor += h + GROUP_PADDING;
    }
    out.height = cursor;
    out
}

/// The scroll clamp (`UIList.UpdateScrollbar`'s `ViewPosition` range over the
/// list's inner height, `UIList.cs:134-135` + `UIScrollbar.SetView` `:74-75`).
pub fn scroll_max(content: &ControlsContent, list: [f32; 4]) -> f32 {
    (content.height - list_view(list)).max(0.0)
}

/// `UIList.ScrollWheel`'s `ViewPosition` step; `delta` is the wheel's notches
/// (one notch = the XNA 120 px `ScrollWheelValue`).
pub fn scroll_by(
    state: &mut ManageControlsState,
    content: &ControlsContent,
    list: [f32; 4],
    delta: f32,
) {
    let max = scroll_max(content, list);
    // `UIList.ScrollWheel` subtracts the raw XNA `ScrollWheelValue`
    // (`UIList.cs:112`): one notch is 120 px (`Main.cs:17413`, the same
    // `WHEEL_STEP` convention as `ui/char_select.rs:318`), not 3 rows.
    state.scroll =
        (state.scroll - delta * crate::ui::char_select::WHEEL_STEP).clamp(0.0, max);
}

/// The row text colour pair — `row_base_color` with the shared state colour
/// (`UIKeybindingListItem.cs:52`).
fn row_text_color(hovering: bool, listening: bool) -> [f32; 4] {
    let c = crate::ui::keybinding_rows::row_base_color(hovering, listening);
    crate::ui::color::tint(c)
}

/// `ChatManager.LayoutSnippets`'s normal-snippet word wrap
/// (`ChatManager.cs:151-174` → `DynamicSpriteFont.CreateWrappedText`): the
/// row elements always pass `maxWidth = dimensions.Width + 1` to
/// `ChatManager.DrawColorCodedStringWithShadow` (`UIKeybindingListItem.cs:48`,
/// `:67`, `:86`; `UIKeybindingToggleListItem.cs:51`;
/// `UIKeybindingSliderItem.cs:61`, `:88`; `UIKeybindingCycleListItem.cs:40`,
/// `:46`; `UIKeybindingSimpleListItem.cs:26`, `:39`), which selects the snippet
/// path (`ChatManager.cs:338-354`) and wraps the plain run at `maxWidth / scale`
/// in font space from `pos.X = 0` (`:153`). The port has no chat-tag parsing in
/// these rows, so the whole label is that one normal snippet.
fn wrap_item_text(
    lookups: &crate::assets::Lookups,
    text: &str,
    scale: f32,
    max_width: f32,
) -> String {
    if max_width < 0.0 || scale <= 0.0 {
        return text.to_string();
    }
    crate::ui::text_wrap::create_wrapped_text(
        lookups.item_font.as_ref(),
        text,
        max_width / scale,
        crate::lang::active_culture(),
    )
}

/// The item-stack font pass with `ChatManager.DrawColorCodedStringWithShadow`'s
/// four-way shadow (`UIKeybindingListItem.cs:58`/`:76`, default `spread = 2`,
/// `ChatManager.cs:333-343`): ±2 px black passes, then the colour. `max_width`
/// is the C# `num2 = dimensions.Width + 1` the row passes to the draw.
fn item_text(
    r: &mut tr_render::SpriteRenderer,
    lookups: &crate::assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    max_width: f32,
    text: &str,
) {
    let wrapped = wrap_item_text(lookups, text, scale, max_width);
    crate::ui::text::draw_border_string(
        r,
        lookups,
        crate::ui::text::BorderFont::Item,
        x,
        y,
        scale,
        &[[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]],
        color,
        &wrapped,
    );
}

/// `GlyphTagHandler.GlyphsScale` while a keybinding row's value draws
/// (`UIKeybindingListItem.cs:85-87`): the value's glyph frames shrink to 0.85
/// and the static resets to 1 after the value pass.
const ROW_GLYPHS_SCALE: f32 = 0.85;

/// `ChatManager.GetStringSize(FontAssets.ItemStack, text, 0.8)` of the row
/// value (`UIKeybindingListItem.cs:79`), measured BEFORE the `GlyphsScale =
/// 0.85` window (`:85`): an `[g:N]` glyph snippet reserves `26 * scale` px
/// (`GlyphTagHandler.cs:143`) and each plain run measures with the item font.
fn row_value_width(
    r: &tr_render::SpriteRenderer,
    lookups: &crate::assets::Lookups,
    text: &str,
    scale: f32,
) -> f32 {
    crate::chat::parse_message(text, [255, 255, 255])
        .iter()
        .map(|span| match span.kind {
            crate::chat::ChatSnippetKind::Glyph { .. } => 26.0 * scale,
            crate::chat::ChatSnippetKind::Item => 24.0 * scale,
            _ => crate::ui::text::hud_item_text_width(r, lookups, &span.text, scale),
        })
        .sum()
}

/// `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:335-355`) for
/// the keybinding row VALUE (`UIKeybindingListItem.cs:86`) inside its
/// `GlyphsScale = 0.85` window: the four ±2 black shadow passes first (plain
/// runs only — `GlyphSnippet.UniqueDraw` skips the sprite for `Color.Black`,
/// `GlyphTagHandler.cs:123`, while keeping its box), then the colour pass
/// where an `[g:N]` snippet draws its `Glyphs_0` frame via
/// `ui::draw_chat_glyph` (`GlyphTagHandler.cs:120-145`) and advances `26 *
/// scale * GlyphsScale`. The row draw has no `UiPulse`, so the LR (index 25)
/// blink frame stays 17.
#[allow(clippy::too_many_arguments)]
fn row_value_text(
    r: &mut tr_render::SpriteRenderer,
    lookups: &crate::assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    max_width: f32,
    text: &str,
    glyph_style: i32,
) {
    let spans = crate::chat::parse_message(text, [255, 255, 255]);
    let glyph_scale = scale * ROW_GLYPHS_SCALE;
    for [dx, dy] in [[-2.0f32, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]] {
        let mut pen = x;
        for span in &spans {
            match span.kind {
                crate::chat::ChatSnippetKind::Glyph { .. } => pen += 26.0 * glyph_scale,
                crate::chat::ChatSnippetKind::Item => pen += 24.0 * scale,
                _ => {
                    let wrapped = wrap_item_text(lookups, &span.text, scale, max_width);
                    crate::ui::text::hud_item_text(
                        r,
                        lookups,
                        pen + dx,
                        y + dy,
                        scale,
                        [0.0, 0.0, 0.0, 1.0],
                        &wrapped,
                    );
                    pen += crate::ui::text::hud_item_text_width(r, lookups, &span.text, scale);
                }
            }
        }
    }
    let mut pen = x;
    for span in &spans {
        match span.kind {
            crate::chat::ChatSnippetKind::Glyph { index, style } => {
                super::draw_chat_glyph(
                    r,
                    lookups,
                    index,
                    style,
                    pen,
                    y,
                    glyph_scale,
                    glyph_style,
                    0.0,
                    color,
                );
                pen += 26.0 * glyph_scale;
            }
            crate::chat::ChatSnippetKind::Item => pen += 24.0 * scale,
            _ => {
                let wrapped = wrap_item_text(lookups, &span.text, scale, max_width);
                crate::ui::text::hud_item_text(r, lookups, pen, y, scale, color, &wrapped);
                pen += crate::ui::text::hud_item_text_width(r, lookups, &span.text, scale);
            }
        }
    }
}

/// A row's title and value, from the live profile. The special controls carry
/// the C# label keys (`CreatePanel`, `:441-703`); the plain binds read
/// `UIKeybindingListItem.GetFriendlyName` (`UIKeybindingListItem.cs:114-176`).
pub fn row_text(state: &ManageControlsState, bind: &str, mode: InputMode) -> (String, String) {
    let k = state.registry.current();
    let enabled = |on: bool| {
        crate::lang::text(if on {
            "GameUI.Enabled"
        } else {
            "GameUI.Disabled"
        })
    };
    match bind {
        "sp1" => (crate::lang::menu(196), enabled(k.using_dpad_movekeys())),
        "sp2" => (crate::lang::menu(197), enabled(k.using_dpad_hotbar())),
        "sp3" => (
            deadzone_label("sp3", k.triggers_deadzone).unwrap_or_default(),
            String::new(),
        ),
        "sp4" => (
            deadzone_label("sp4", k.interface_deadzone_x).unwrap_or_default(),
            String::new(),
        ),
        "sp5" => (
            deadzone_label("sp5", k.left_thumbstick_deadzone_x).unwrap_or_default(),
            String::new(),
        ),
        "sp6" => (
            deadzone_label("sp6", k.left_thumbstick_deadzone_y).unwrap_or_default(),
            String::new(),
        ),
        "sp7" => (
            deadzone_label("sp7", k.right_thumbstick_deadzone_x).unwrap_or_default(),
            String::new(),
        ),
        "sp8" => (
            deadzone_label("sp8", k.right_thumbstick_deadzone_y).unwrap_or_default(),
            String::new(),
        ),
        "sp9" | "sp10" | "sp11" | "sp12" | "sp13" => (crate::lang::menu(86), String::new()),
        "sp14" => (crate::lang::menu(205), enabled(k.left_thumbstick_invert_x)),
        "sp15" => (crate::lang::menu(206), enabled(k.left_thumbstick_invert_y)),
        "sp16" => (crate::lang::menu(207), enabled(k.right_thumbstick_invert_x)),
        "sp17" => (crate::lang::menu(208), enabled(k.right_thumbstick_invert_y)),
        "sp18" => (
            radial_hold_label(k.hotbar_radial_hold_time_required),
            String::new(),
        ),
        "sp19" => (inventory_move_label(k.inventory_move_cd), String::new()),
        "sp20" => (
            crate::lang::text("UI.DoubleTapDash"),
            enabled(state.dash_control == DashPreference::AllowDoubleTap),
        ),
        "sp21" => (
            crate::lang::text("UI.PanControlMode"),
            crate::lang::text(ManageControlsState::pan_label_key(k.pan_control_keyboard)),
        ),
        "sp22" => (
            crate::lang::text("UI.PanControlMode"),
            crate::lang::text(ManageControlsState::pan_label_key(k.pan_control_gamepad)),
        ),
        _ => {
            let kb_mode = match mode {
                InputMode::Keyboard => crate::ui::keybinding_rows::InputMode::Keyboard,
                InputMode::KeyboardUi => crate::ui::keybinding_rows::InputMode::KeyboardUi,
                InputMode::XBoxGamepad => crate::ui::keybinding_rows::InputMode::XBoxGamepad,
                InputMode::XBoxGamepadUi => crate::ui::keybinding_rows::InputMode::XBoxGamepadUi,
                // The mouse slot shares the keyboard table (keys(mode, ..)).
                InputMode::Mouse => crate::ui::keybinding_rows::InputMode::Keyboard,
            };
            let row =
                crate::ui::keybinding_rows::KeybindingRow::new(bind, kb_mode, [63, 65, 151, 255]);
            let keys = k.keys(mode, bind);
            // `UIKeybindingListItem.GenInput` (`:90-122`) + the empty-bind
            // fallback (`:70-73`): an unbound row reads `Lang.menu[195]`; the
            // gamepad modes emit `[g:N]` glyph tags (`GlyphTagHandler.GenerateTag`
            // `:286-293`), the keyboard/mouse modes join the raw key names.
            let value = if keys.is_empty() {
                crate::lang::menu(195)
            } else {
                row.gen_input(keys)
            };
            (row.friendly_name(), value)
        }
    }
}

/// The value fraction a slider row draws (`UIKeybindingSliderItem`'s
/// `_GetValue`, `:452-618`). The six deadzone getters return the raw profile
/// fields with no clamp (`UIManageControls.cs:458-504`), which go straight to
/// `IngameOptions.DrawValueBar(sb, 1f, _GetStatusFunction(), num2)`
/// (`UIKeybindingSliderItem.cs:93`) and the knob `num2 + 167f * scale * perc`
/// (`IngameOptions.cs:1594`); `PlayerInputProfile.Load` reads them unclamped
/// (`PlayerInputProfile.cs:148-192`).
pub fn row_slider_value(state: &ManageControlsState, bind: &str) -> Option<f32> {
    let k = state.registry.current();
    match bind {
        "sp3" => Some(k.triggers_deadzone),
        "sp4" => Some(k.interface_deadzone_x),
        "sp5" => Some(k.left_thumbstick_deadzone_x),
        "sp6" => Some(k.left_thumbstick_deadzone_y),
        "sp7" => Some(k.right_thumbstick_deadzone_x),
        "sp8" => Some(k.right_thumbstick_deadzone_y),
        "sp18" => Some(state.radial_hold_fraction()),
        "sp19" => Some(state.inventory_move_fraction()),
        _ => None,
    }
}

/// A toggle row's state (`CreatePanel`'s `Func<bool>` closures, `:441-703`).
fn row_toggle_on(state: &ManageControlsState, bind: &str) -> bool {
    let k = state.registry.current();
    match bind {
        "sp1" => k.using_dpad_movekeys(),
        "sp2" => k.using_dpad_hotbar(),
        "sp14" => k.left_thumbstick_invert_x,
        "sp15" => k.left_thumbstick_invert_y,
        "sp16" => k.right_thumbstick_invert_x,
        "sp17" => k.right_thumbstick_invert_y,
        "sp20" => state.dash_control == DashPreference::AllowDoubleTap,
        _ => false,
    }
}

/// The bind slot a row edits (`CreatePanel`'s switch, `:441-703` — `None` for
/// the plain binds, whose rebind needs the unported `PlayerInput.ListenFor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowAction {
    Bind,
    Simple,
    Toggle,
    Cycle,
    Slider,
}

fn row_action(bind: &str) -> RowAction {
    match bind {
        "sp9" | "sp10" | "sp11" | "sp12" | "sp13" => RowAction::Simple,
        "sp1" | "sp2" | "sp14" | "sp15" | "sp16" | "sp17" | "sp20" => RowAction::Toggle,
        "sp21" | "sp22" => RowAction::Cycle,
        "sp3" | "sp4" | "sp5" | "sp6" | "sp7" | "sp8" | "sp18" | "sp19" => RowAction::Slider,
        _ => RowAction::Bind,
    }
}

/// The screen's draw — `UIManageControls`' `UIPanel` + `UITextPanel` chrome and
/// the `UIKeybinding*ListItem` rows. Text draws ride the item-stack font; the
/// `Settings_Inputs*` tab icons are absent from `Lookups`, so the cells carry
/// their labels as text (recorded deviation).
pub fn draw_screen(
    r: &mut tr_render::SpriteRenderer,
    lookups: &crate::assets::Lookups,
    state: &ManageControlsState,
    screen: glam::Vec2,
    mouse: glam::Vec2,
) {
    let l = layout(screen, state);
    let content = place(state, l.list);
    let scroll = state.scroll.clamp(0.0, scroll_max(&content, l.list));

    // The `UIPanel` 9-slice (`:143-147`): background `(33, 43, 79) * 0.8`, black
    // border (the `UIPanel` defaults).
    crate::ui::panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_bg,
        l.panel,
        // `UIManageControls.cs:146`: `new Color(33, 43, 79) * 0.8f` — XNA
        // scales every channel (incl. alpha), so RGB is multiplied too.
        crate::ui::color::tint(crate::ui::color::mul([33, 43, 79, 255], 0.8)),
    );
    crate::ui::panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        l.panel,
        [0.0, 0.0, 0.0, 1.0],
    );

    // The `UI.Keybindings` title plate (`:253-259`) and `UI.Back` (`:260-270`).
    let title_style = uistate::TextPanelStyle {
        text_scale: 0.7,
        large: true,
        padding: 15.0,
        bg: [73, 94, 171, 255],
        border: [0, 0, 0, 255],
    };
    let title = crate::lang::text("UI.Keybindings");
    let title_text_w = crate::ui::text::death_font_width(lookups, &title).unwrap_or(120.0);
    // `UITextPanel.SetText` (`UITextPanel.cs:132-134`): `MinWidth =
    // MeasureString * _textScale + PaddingLeft + PaddingRight`. The C# title
    // panel sets no `Width` (`UIManageControls.cs:253-259`), so the layout
    // clamps 0 up to `MinWidth` (`UIElement.cs:315`) — pass a zero width hint so
    // the plate is exactly the measured title + 30, with no 220 px floor (F11).
    let grown = uistate::text_panel_rect(
        &title_style,
        title_text_w,
        [l.title[0], l.title[1], 0.0, l.title[3]],
    );
    // `HAlign = 0.5f` + `Left.Set(-10f)` (`UIManageControls.cs:255-256`): the
    // grown plate is centred on the layout anchor, which is itself the container
    // centre shifted 10 px left by `Left`.
    let title_rect = [
        l.title[0] + (l.title[2] - grown[2]) * 0.5,
        grown[1],
        grown[2],
        grown[3],
    ];
    uistate::draw_text_panel(r, lookups, title_rect, &title_style, &title, title_text_w, false);
    let back_style = uistate::TextPanelStyle {
        text_scale: 0.7,
        large: true,
        // `UIManageControls.cs:260-270` leaves `uITextPanel2` on the
        // `UIPanel` default padding 12; only the title applies 15 (`:257`).
        padding: 12.0,
        bg: uistate::TEXT_PANEL_BG,
        border: uistate::TEXT_PANEL_BORDER,
    };
    let back = crate::lang::text("UI.Back");
    let back_w = crate::ui::text::death_font_width(lookups, &back).unwrap_or(60.0);
    let back_hover = crate::ui::in_rect(mouse, l.back);
    uistate::draw_text_panel(r, lookups, l.back, &back_style, &back, back_w, back_hover);

    // The keyboard/gamepad tabs (`:148-215`) and the gameplay/menu pair
    // (`:182-199`): the `Settings_Inputs` 2x2 frames with the separate border
    // sheet tinted by the `ManageBorder*` rule (`:839-901`). Hovering either
    // sibling paints both borders through the same pair.
    //
    // `UserInterface.Update` hands MouseOver only to the topmost child from
    // `GetElementAt` (`UserInterface.cs:206-215`, `UIElement.cs:330-344`), an
    // exclusive reverse-append scan: `_uilist` > `_buttonProfile` >
    // `_buttonStyle` > the tabs (`UIManageControls.cs:148-242`). Where the
    // glyph/profile plates or the list cover a tab (narrow window), the tab
    // never gets OnMouseOver and `ManageBorder*On` never fires. Same hit-test
    // precedence as `click_screen`.
    let in_list = crate::ui::in_rect(mouse, l.list);
    let profile_hover = !in_list && crate::ui::in_rect(mouse, l.profile);
    let glyph_hover = !in_list && crate::ui::in_rect(mouse, l.glyph);
    let tab_hoverable = !in_list && !profile_hover && !glyph_hover;
    let kb_hover = if !tab_hoverable {
        None
    } else if crate::ui::in_rect(mouse, l.keyboard) {
        Some(true)
    } else if crate::ui::in_rect(mouse, l.gamepad) {
        Some(false)
    } else {
        None
    };
    let (kb_border, gp_border) = state.keyboard_borders(kb_hover);
    tab_icon(
        r,
        lookups,
        lookups.ui_settings_inputs,
        lookups.ui_settings_inputs_border,
        l.keyboard,
        [0, if state.on_keyboard { 0 } else { 1 }],
        crate::ui::color::tint(kb_border),
    );
    tab_icon(
        r,
        lookups,
        lookups.ui_settings_inputs,
        lookups.ui_settings_inputs_border,
        l.gamepad,
        [1, if state.on_keyboard { 1 } else { 0 }],
        crate::ui::color::tint(gp_border),
    );
    let vs_hover = if !tab_hoverable {
        None
    } else if crate::ui::in_rect(mouse, l.gameplay) {
        Some(true)
    } else if crate::ui::in_rect(mouse, l.menu) {
        Some(false)
    } else {
        None
    };
    let (play_border, menu_border) = state.gameplay_borders(vs_hover);
    tab_icon(
        r,
        lookups,
        lookups.ui_settings_inputs_2,
        lookups.ui_settings_inputs_2_border,
        l.gameplay,
        [0, if state.on_gameplay { 0 } else { 1 }],
        crate::ui::color::tint(play_border),
    );
    tab_icon(
        r,
        lookups,
        lookups.ui_settings_inputs_2,
        lookups.ui_settings_inputs_2_border,
        l.menu,
        [1, if state.on_gameplay { 1 } else { 0 }],
        crate::ui::color::tint(menu_border),
    );

    // The glyph-surface + profile buttons (`:216-235`): `UIKeybindingSimpleListItem`
    // rows — `Utils.DrawSettings2Panel` + `FontAssets.ItemStack` at `(X+8, Y+8)`
    // with the hover colour multiply, NOT the `UITextPanel` 9-slice (finding P1).
    let glyph_label = crate::lang::text(state.glyph_label_key());
    draw_simple_button(r, lookups, l.glyph, &glyph_label, glyph_hover);
    let profile_label = state.registry.current().show_name().to_string();
    draw_simple_button(r, lookups, l.profile, &profile_label, profile_hover);

    // The scrolled list is `OverflowHidden = true` (`UIList.cs:56-61`):
    // `UIElement.Draw`'s scissor (`:222-237`) becomes the port's fragment clip,
    // taken from `GetClippingRectangle` over `_innerDimensions` (`:258-262`).
    // `_uilist.PaddingBottom = 5` (`UIManageControls.cs:240`) lifts that bottom
    // edge 5 px above the outer rect.
    r.push_clip([l.list[0], l.list[1], l.list[2], list_view(l.list)]);

    // The group panels + title plates.
    for g in &content.groups {
        // The group panel's colour is the group tint AFTER the
        // `MultiplyRGBA(111)` (`:361`) — `row_color`; the rows get the
        // pre-multiply tint (`:360`, `group_panel_color`).
        crate::ui::panel::draw_panel(
            r,
            lookups,
            lookups.ui_panel_bg,
            [g.panel[0], g.panel[1], g.panel[2], g.panel[3]],
            crate::ui::color::tint(row_color(g.index)),
        );
        // `UIPanel.DrawSelf` also draws the border (`UIPanel.cs:68-77`); the
        // group panels are plain `new UIPanel()` with the black default.
        crate::ui::panel::draw_panel(
            r,
            lookups,
            lookups.ui_panel_border,
            [g.panel[0], g.panel[1], g.panel[2], g.panel[3]],
            [0.0, 0.0, 0.0, 1.0],
        );
        let key = group_title_menu_index(g.index, state.active_mode());
        if let Some(menu) = key {
            let text = crate::lang::menu(menu);
            let w = crate::ui::text::ui_font_width(lookups, &text, 0.7).unwrap_or(80.0);
            // `new UITextPanel<LocalizedText>(text, 0.7f)` (`:381`): the default
            // (large=false) panel — `MinWidth = textSize.X + 24`, `MinHeight =
            // 16 * 0.7 + 24 = 35.2`, `BackgroundColor = (63,82,151)*0.7`
            // (`UITextPanel.cs:132-134`, `UIPanel.cs:20`), black border.
            let plate = [
                g.title[0] + g.title[2] * 0.5 - (w + 24.0) * 0.5,
                g.title[1],
                w + 24.0,
                GROUP_TITLE_PLATE_H,
            ];
            uistate::draw_text_panel(
                r,
                lookups,
                plate,
                &uistate::TextPanelStyle {
                    text_scale: 0.7,
                    large: false,
                    padding: 12.0,
                    bg: uistate::TEXT_PANEL_BG,
                    border: uistate::TEXT_PANEL_BORDER,
                },
                &text,
                w / 0.7,
                false,
            );
        }
    }

    // The rows. `GetElementAt` gates the whole `_uilist` subtree on its own
    // `ContainsPoint` (`UIElement.cs:330`), so the hover test needs that frame
    // too (finding 03-1).
    for row in &content.rows {
        if row.rect[1] + row.rect[3] < l.list[1] || row.rect[1] > l.list[1] + l.list[3] {
            continue;
        }
        draw_row(r, lookups, state, row, mouse, in_list);
    }

    r.pop_clip();

    // The scrollbar (`:245-252`), the `UIScrollbar` **default** Blue theme
    // (`Images/UI/Scrollbar`, `UIScrollbar.cs:56-66`), view = the list's inner
    // height (`UIList.cs:134-135`).
    let view = list_view(l.list).max(1.0);
    let max_view = content.height.max(view);
    // `UIScrollbar.DrawSelf`'s handle hover update (`UIScrollbar.cs:113-120`):
    // the truncated-pointer hit-test refreshes `_isHoveringOverHandle`; the
    // helper also returns the sound-12 false→true edge (see the F9 note in the
    // report — the cue's drain lives in the host's `ingame_options::update`).
    let (hovering, edge) = crate::ui::panel::scrollbar_hover_tick(
        l.scrollbar,
        view,
        max_view,
        scroll,
        mouse,
        state.scroll_hover.get(),
    );
    state.scroll_hover.set(hovering);
    // `UIScrollbar.cs:118-120`: the false→true handle hover plays sound 12; the
    // host drains the latched edge each frame.
    state.scroll_hover_edge.set(edge);
    // `UIScrollbar.cs:122`: `Color.White * ((_isDragging ||
    // _isHoveringOverHandle) ? 1f : 0.85f)`.
    let handle_alpha = if state.scroll_drag.is_some() || hovering {
        1.0
    } else {
        0.85
    };
    crate::ui::panel::draw_scrollbar_themed(
        r,
        lookups,
        l.scrollbar,
        view,
        max_view,
        scroll,
        // `UIScrollbar.AutoHide` defaults `false` and is never set here
        // (`UIScrollbar.cs:29`, `UIManageControls.cs:245-252`).
        false,
        lookups.ui_scrollbar_blue,
        handle_alpha,
    );
}

/// One `UIKeybindingSimpleListItem` (`UIKeybindingSimpleListItem.cs:21-39`):
/// the `DrawSettings2Panel` strip (width + 1), the `Item_Stack` text centred at
/// `(X + W/2 - w/2, Y + 8)`, hover picks White/_color and Silver/_color*180.
fn draw_simple_button(
    r: &mut tr_render::SpriteRenderer,
    lookups: &crate::assets::Lookups,
    rect: [f32; 4],
    label: &str,
    hovering: bool,
) {
    let panel = crate::ui::keybinding_rows::row_panel_tint(simple_button_color(), hovering);
    crate::ui::panel::draw_settings_panel(
        r,
        lookups,
        rect[0],
        rect[1],
        rect[2] + 1.0,
        crate::ui::color::tint(panel),
    );
    let colour = crate::ui::keybinding_rows::row_base_color(hovering, false);
    let w = crate::ui::text::hud_item_text_width(r, lookups, label, ROW_TEXT_SCALE);
    item_text(
        r,
        lookups,
        rect[0] + rect[2] * 0.5 - w * 0.5,
        rect[1] + 2.0 + 6.0,
        ROW_TEXT_SCALE,
        crate::ui::color::tint(colour),
        rect[2] + 1.0,
        label,
    );
}

/// One `UIImageFramed` tab cell (`UIManageControls.cs:143-210`): the 2x2
/// `Settings_Inputs*` frame cell at `frame = (fx, fy)` at its natural size
/// (`UIImageFramed` sizes to the source frame, `UIImageFramed.cs:20-21`), then
/// the whole border sheet at its own size in the ManageBorder* colour. Missing
/// sheets draw the cell's plate so the hit box stays visible (the port's atlas
/// may lack the pair).
fn tab_icon(
    r: &mut tr_render::SpriteRenderer,
    lookups: &crate::assets::Lookups,
    sheet: Option<tr_render::SheetRect>,
    border_sheet: Option<tr_render::SheetRect>,
    rect: [f32; 4],
    frame: [i32; 2],
    border: [f32; 4],
) {
    let Some(sheet) = sheet else {
        crate::ui::panel::draw_panel(
            r,
            lookups,
            lookups.ui_panel_bg,
            rect,
            simple_button_color().map(|b| b as f32 / 255.0),
        );
        crate::ui::panel::draw_panel(r, lookups, lookups.ui_panel_border, rect, border);
        return;
    };
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let fw = (sheet.width / 2) as f32;
    let fh = (sheet.height / 2) as f32;
    let x0 = sheet.x as f32 + frame[0] as f32 * fw;
    let y0 = sheet.y as f32 + frame[1] as f32 * fh;
    // `UIImageFramed` sizes itself to the frame cell (`UIImageFramed.cs:20-21`):
    // `Settings_Inputs` is 136x68 → 68x34 cells, `_2` is 68x68 → 34x34.
    r.push_ui_sprite(
        [rect[0], rect[1]],
        [fw, fh],
        [x0 / aw, y0 / ah, (x0 + fw) / aw, (y0 + fh) / ah],
        [1.0; 4],
    );
    if let Some(border_sheet) = border_sheet {
        // The border is its own single frame at its own size
        // (`Settings_Inputs_Border` 66x32, `_2` 32x32) — not stretched to the
        // tab cell.
        crate::ui::push_whole(
            r,
            lookups,
            &border_sheet,
            [
                rect[0],
                rect[1],
                border_sheet.width as f32,
                border_sheet.height as f32,
            ],
            border,
        );
    }
}

/// One `UIKeybinding*ListItem` row: the `DrawSettingsPanel` strip
/// (`Utils.cs:2602-2605`), the title at `(X + 8, Y + 8)` and — by kind — a
/// right-aligned value, a slider or a toggle box (`UIKeybindingListItem.cs:45-77`,
/// `UIKeybindingSliderItem.cs:77-90`, `UIKeybindingToggleListItem.cs:40-46`).
fn draw_row(
    r: &mut tr_render::SpriteRenderer,
    lookups: &crate::assets::Lookups,
    state: &ManageControlsState,
    row: &PlacedBindRow,
    mouse: glam::Vec2,
    in_list: bool,
) {
    // `UIElement.IsMouseHovering` is only set through `UserInterface.GetElementAt`
    // (`UIElement.cs:330-357`), which requires `ContainsPoint` on every ancestor
    // — `_uilist` answers true only inside its own frame (`UIList.cs:14-19`), so
    // a row scrolled partly above the viewport must not light up under a pointer
    // in the panel header/tab band (finding 03-1).
    let hovering = in_list && crate::ui::in_rect(mouse, row.rect);
    let rect = [row.rect[0], row.rect[1], row.rect[2] + 1.0, row.rect[3]];
    // `GetDimensions().Width` — the value/toggle/slider anchors use the row's
    // own width; only the panel strip is `Width + 1` (`:48`).
    let dim_w = row.rect[2];
    let kind = row_action(row.bind);
    // `UIKeybindingListItem.cs:50` sets `flag = PlayerInput.ListeningTrigger
    // == _keybind` — the trigger NAME only, with no mode test (the mode is
    // kept for `bind_key`, `:30`).
    let listening = state.listening.is_some_and(|(bind, _)| bind == row.bind);
    // `UIKeybindingSliderItem.cs:46-71`'s lock machine: `num2 = 1` when THIS
    // row holds `IngameOptions.rightLock` (forces the highlight on), `num2 = 2`
    // when another row holds it (forces it off/dim).
    let bar_state = if kind == RowAction::Slider {
        match state.slider_lock {
            Some(bind) if bind == row.bind => 1,
            Some(_) => 2,
            None => 0,
        }
    } else {
        0
    };
    let flag = match bar_state {
        1 => true,
        2 => false,
        _ => hovering,
    };
    let tint = crate::ui::keybinding_rows::row_panel_tint(row.color, flag);
    // `Utils.DrawSettingsPanel(sb, position, dimensions.Width + 1f, color)`
    // (`UIKeybindingListItem.cs:48-55`): the `Settings_Panel` strip.
    crate::ui::panel::draw_settings_panel(
        r,
        lookups,
        rect[0],
        rect[1],
        rect[2],
        crate::ui::color::tint(tint),
    );

    let (title, value) = row_text(state, row.bind, state.active_mode());
    let title_colour = row_text_color(flag, listening);
    // `UIKeybindingListItem.cs:62-68`: the unbound row's VALUE dims to
    // (80,80,80) unless it is listening (the title drew in the prior colour).
    let value_colour = if kind == RowAction::Bind
        && value == crate::lang::menu(195)
        && !listening
    {
        crate::ui::color::tint([80, 80, 80, 255])
    } else {
        title_colour
    };
    if kind != RowAction::Simple {
        item_text(
            r,
            lookups,
            rect[0] + 8.0,
            rect[1] + 2.0 + 6.0,
            ROW_TEXT_SCALE,
            title_colour,
            rect[2],
            &title,
        );
    }

    match kind {
        RowAction::Simple => {
            // Centred text (`UIKeybindingSimpleListItem.cs:37`), measured with
            // `FontAssets.ItemStack` (`:36`) — the same font `item_text` draws.
            let w = crate::ui::text::hud_item_text_width(r, lookups, &title, ROW_TEXT_SCALE);
            item_text(
                r,
                lookups,
                rect[0] + dim_w * 0.5 - w * 0.5,
                rect[1] + 2.0 + 6.0,
                ROW_TEXT_SCALE,
                title_colour,
                rect[2],
                &title,
            );
        }
        RowAction::Toggle => {
            // `UIKeybindingToggleListItem.cs:44-46`: the `Settings_Toggle`
            // two-frame switch at `(X + W - frameW - 10, Y + 2 + 6)`.
            if let Some(sheet) = lookups.ui_settings_toggle {
                let half = (sheet.width - 2) / 2;
                let src_x = if row_toggle_on(state, row.bind) {
                    half + 2
                } else {
                    0
                };
                let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
                let x0 = sheet.x as f32 + src_x as f32;
                let y0 = sheet.y as f32;
                r.push_ui_sprite(
                    [
                        rect[0] + dim_w - half as f32 - 10.0,
                        rect[1] + 2.0 + 6.0,
                    ],
                    [half as f32, sheet.height as f32],
                    [
                        x0 / aw,
                        y0 / ah,
                        (x0 + half as f32) / aw,
                        (y0 + sheet.height as f32) / ah,
                    ],
                    [1.0; 4],
                );
            }
        }
        RowAction::Slider => {
            if let Some(v) = row_slider_value(state, row.bind) {
                crate::ui::sliders::draw_value_bar_with_lock(
                    r,
                    lookups,
                    rect[0] + dim_w - 10.0,
                    rect[1] + 16.0,
                    v,
                    mouse,
                    1.0,
                    crate::ui::sliders::color_lerp_black_to_white,
                    bar_state,
                );
            }
        }
        RowAction::Cycle | RowAction::Bind => {
            // `UIKeybindingListItem.cs:69` measures with `FontAssets.ItemStack`
            // (`ChatManager.GetStringSize`) before the `GlyphsScale = 0.85`
            // window (`:85`), so the right edge uses the snippet-aware width
            // (`row_value_width`: glyph snippets reserve `26 * scale`).
            let w = row_value_width(r, lookups, &value, ROW_TEXT_SCALE);
            // `UIKeybindingListItem.cs:71-74`: the gamepad pair shifts the value
            // `(0, -3)`.
            let shift = if kind == RowAction::Bind && state.active_mode().is_gamepad() {
                -3.0
            } else {
                0.0
            };
            // `UIKeybindingListItem.cs:85-87`: the value draws with
            // `GlyphTagHandler.GlyphsScale = 0.85` (the `[g:N]` glyph tags from
            // `GenInput`, `:90-122`), then the static resets to 1.
            row_value_text(
                r,
                lookups,
                rect[0] + dim_w - w - 10.0,
                rect[1] + 2.0 + 6.0 + shift,
                ROW_TEXT_SCALE,
                value_colour,
                rect[2],
                &value,
                state.glyph_style,
            );
        }
    }
}

/// The screen's click table: the tabs, the style/profile cycle buttons, the
/// Back plate, the scrollbar and every row's own source action
/// (`UIManageControls.cs:435-941`). Returns `Some(true)` for Back.
pub fn click_screen(
    state: &mut ManageControlsState,
    screen: glam::Vec2,
    mouse: glam::Vec2,
) -> Option<ControlsAction> {
    let l = layout(screen, state);
    let content = place(state, l.list);
    if crate::ui::in_rect(mouse, l.back) {
        return Some(ControlsAction::Back);
    }
    // `UIElement.GetElementAt` scans children in reverse append order
    // (`UIElement.cs:330-344`). `UIManageControls` appends the tab buttons
    // first (`:148-215`), then `_buttonStyle`/`_buttonProfile` (`:216-235`),
    // then `_uilist` (`:236-242`), so `_buttonProfile` > `_buttonStyle` > tabs.
    // On a narrow screenshot (inner width < ~526 px) the glyph button overlaps
    // the gameplay/menu tabs and must win. `_uilist` is appended after the
    // tabs and its inner list answers `ContainsPoint` true (`UIList.cs:14-19`),
    // so a click inside the list rect belongs to the list branch — including
    // the 34 px band where the tab strip overlaps it (F7). The tabs therefore
    // only answer outside the list.
    let in_list = crate::ui::in_rect(mouse, l.list);
    if !in_list && crate::ui::in_rect(mouse, l.profile) {
        state.click_profile();
        return None;
    }
    if !in_list && crate::ui::in_rect(mouse, l.glyph) {
        state.click_glyph_style();
        return None;
    }
    if !in_list && crate::ui::in_rect(mouse, l.keyboard) {
        state.click_keyboard_tab();
        state.clamp_scroll(l.list);
        return None;
    }
    if !in_list && crate::ui::in_rect(mouse, l.gamepad) {
        state.click_gamepad_tab();
        state.clamp_scroll(l.list);
        return None;
    }
    if !in_list && crate::ui::in_rect(mouse, l.gameplay) {
        state.click_gameplay_tab();
        state.clamp_scroll(l.list);
        return None;
    }
    if !in_list && crate::ui::in_rect(mouse, l.menu) {
        state.click_menu_tab();
        state.clamp_scroll(l.list);
        return None;
    }
    // The scrollbar's track/handle jump (`UIScrollbar.LeftMouseDown`, `:126-149`).
    if crate::ui::in_rect(mouse, l.scrollbar) {
        let view = list_view(l.list).max(1.0);
        let max_view = content.height.max(view);
        // `UIScrollbar.ViewPosition` self-clamps on every `SetView`
        // (`UIScrollbar.cs:72-78`); the hit-test must use that value.
        let scroll = state.scroll.clamp(0.0, scroll_max(&content, l.list));
        let handle =
            crate::ui::panel::scrollbar_handle_at(l.scrollbar, view, max_view, scroll);
        if crate::ui::in_rect(mouse, handle) {
            // `UIScrollbar.cs:130-136`: a press ON the handle arms the drag.
            state.scroll_drag = Some((mouse.y - handle[1]).clamp(0.0, handle[3]));
        } else {
            // `:137-143`: a press on the track jumps, no drag latch.
            state.scroll =
                crate::ui::panel::scrollbar_jump_value(l.scrollbar, view, max_view, handle[3], mouse.y);
        }
        return None;
    }
    for row in &content.rows {
        // `UIElement.GetElementAt` only recurses into `_uilist` when the point is
        // inside its rect (`UIElement.cs:330`), and `UIList` clips its children
        // (`OverflowHidden`, `UIList.cs:59-60`): a row outside the viewport is
        // not hittable.
        if !in_list
            || row.rect[1] + row.rect[3] <= l.list[1]
            || row.rect[1] >= l.list[1] + l.list[3]
        {
            continue;
        }
        if !crate::ui::in_rect(mouse, row.rect) {
            continue;
        }
        let mode = state.active_mode();
        match row_action(row.bind) {
            RowAction::Simple => {
                state.click_reset_row(row.bind, mode);
            }
            RowAction::Toggle => match row.bind {
                "sp1" => {
                    let cue = state.click_snap_toggle();
                    state.click_cue |= cue;
                }
                "sp2" => {
                    let cue = state.click_radial_toggle();
                    state.click_cue |= cue;
                }
                "sp20" => state.click_dash_toggle(),
                sp => {
                    state.click_invert_toggle(sp);
                }
            },
            RowAction::Cycle => {
                state.click_pan_cycle(row.bind);
            }
            RowAction::Slider => {
                // `UIKeybindingSliderItem.cs:91`: the value bar's centre is
                // `(X + W - 10, Y + 10 + 6)`; `DrawValueBar` centres it.
                let (rect, hit) = crate::ui::sliders::value_bar_rects_at(
                    row.rect[0] + row.rect[2] - 10.0,
                    row.rect[1] + 10.0 + 6.0,
                    1.0,
                );
                // `IngameOptions.inBar` (`UIKeybindingSliderItem.cs:94`): only a
                // press inside the bar's inflated hit rect grabs the lock — a
                // click on the row's title must not teleport the value.
                if !crate::ui::in_rect(mouse, hit) {
                    return None;
                }
                // `UIKeybindingSliderItem.cs:94-105`: the hover frame before
                // the press already latched `rightLock` (`rightHover =
                // _sliderIDInPage`, then `rightLock = rightHover` while it was
                // -1), so on the press frame `rightLock == _sliderIDInPage` and
                // `_SlideKeyboardAction(obj)` (`:97-100`) writes the clicked
                // value at once, gated on `AllowEditing` and `!UsingGamepad`
                // (mouse-only port: `using_gamepad` is false). Held frames keep
                // writing through `Self::drag`.
                state.slider_lock = Some(row.bind);
                if state.registry.current().allow_editing {
                    let value = crate::ui::sliders::value_bar_value(rect, mouse.x);
                    state.apply_slider_value(row.bind, value);
                }
            }
            // `UIKeybindingListItem.OnClickMethod` (`:28-41`) arms
            // `PlayerInput.ListenFor`; the next key press assigns the bind.
            RowAction::Bind => {
                state.begin_bind(row.bind, mode);
            }
        }
        return None;
    }
    None
}

/// What the host must do after a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsAction {
    /// `GoBackClick` (`:949-953`): `IngameFancyUI.Close()` — the caller returns
    /// to gameplay.
    Back,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `AssembleBindPanels` (`:274-320`): keyboard modes carry 3 groups,
    /// gamepads 5; group 0's list differs by device (LockOn only on the
    /// gamepad list, ToggleCreativeMenu only on the keyboard one).
    #[test]
    fn the_groups_assemble_per_mode() {
        let kb = assemble_groups(InputMode::Keyboard);
        assert_eq!(kb.len(), 3);
        assert_eq!(kb[0].rows.iter().filter(|r| r.bind == "LockOn").count(), 0);
        assert_eq!(
            kb[0]
                .rows
                .iter()
                .filter(|r| r.bind == "ToggleCreativeMenu")
                .count(),
            1
        );
        let gp = assemble_groups(InputMode::XBoxGamepad);
        assert_eq!(gp.len(), 5);
        assert_eq!(gp[0].rows.iter().filter(|r| r.bind == "LockOn").count(), 1);
        assert_eq!(gp[3].rows[0].bind, "sp1");
        assert_eq!(gp[4].rows[0].bind, "sp3");
        // The UI twins share the group shape.
        assert_eq!(assemble_groups(InputMode::KeyboardUi).len(), 3);
        assert_eq!(assemble_groups(InputMode::XBoxGamepadUi).len(), 5);
    }

    /// `CreateElementGroup` (`:394-439`): the thin pairs, the half-single
    /// rows (sp9/sp20 checked BEFORE the full-line list) and the full rows.
    /// The map list pairs its 6 binds into 3 thin lines + sp11 half-single.
    #[test]
    fn the_row_pairing_walks_the_source_lists() {
        let rows = place_rows(&MAP_BINDS);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0].snap, "Thin");
        assert_eq!(rows[0].h_align, 0.0);
        assert_eq!(rows[1].h_align, 1.0);
        assert_eq!(rows[6].bind, "sp11");
        assert_eq!(rows[6].snap, "Wide");
        assert_eq!(rows[6].width, Style::new(0.0, 0.5));
        assert_eq!(rows[6].h_align, 0.5);
        // sp20 is half-single in the lists, but the thin-pair arm consumes
        // its partner WITHOUT re-checking the lists (`:428-437`) — Dash
        // pairs with sp20 as a thin row. sp21 IS full-line; sp9 half-single.
        let gp = place_rows(&GAMEPLAY_BINDS_KEYBOARD);
        let dash = gp.iter().position(|r| r.bind == "Dash").unwrap();
        assert_eq!(gp[dash].snap, "Thin");
        assert_eq!(gp[dash + 1].bind, "sp20");
        assert_eq!(
            gp[dash + 1].snap,
            "Thin",
            "the pair arm does not re-check the lists"
        );
        assert_eq!(gp[dash + 1].h_align, 1.0);
        let sp21 = gp.iter().find(|r| r.bind == "sp21").unwrap();
        assert_eq!(sp21.width, Style::new(0.0, 1.0));
        // The hotbar list: 12 thin binds pair into 6 lines, sp10 alone.
        let hb = place_rows(&HOTBAR_BINDS);
        assert_eq!(hb.len(), 13);
        assert_eq!(hb[12].bind, "sp10");
        assert_eq!(hb[12].snap, "Wide");
    }

    /// `CreateBindingGroup`'s height (`:388-390` + `UIList.cs:118-130`):
    /// lines × (30 + 5) + 30 + 16. The map group: 4 lines → 186.
    #[test]
    fn the_group_height_sums_the_list_padding() {
        let groups = assemble_groups(InputMode::Keyboard);
        assert_eq!(groups[1].height(), 4.0 * 35.0 + 46.0);
        // The hotbar group: 7 lines (6 pairs + sp10).
        assert_eq!(groups[2].height(), 7.0 * 35.0 + 46.0);
    }

    /// The group tints (`:342-359`): base (33,43,79)*0.8 = (26,34,63,204),
    /// lerped 0.18 toward the accent, then MultiplyRGBA(111) for the rows.
    #[test]
    fn the_group_colours_lerp_then_multiply() {
        let base = color::mul([33, 43, 79, 255], 0.8);
        assert_eq!(base, [26, 34, 63, 204]);
        let g0 = group_panel_color(0);
        assert_eq!(g0, lerp_rgb(base, [0, 128, 0, 255], 0.18));
        let r0 = row_color(0);
        assert_eq!(r0[0], ((g0[0] as u32 * 111) / 255) as u8);
        // `MultiplyRGBA(new Color(111, 111, 111))` (`UIManageControls.cs:361`)
        // uses the 3-arg Color ctor whose A is 255 (`Utils.cs:2108-2110`), so
        // the lerped alpha 213 survives instead of shrinking to 92.
        assert_eq!(r0[3], 213);
        // An unknown index keeps the base (the switch has no default arm).
        assert_eq!(group_panel_color(9), base);
    }

    /// The tab flags → `FillList`'s mode (`:733-749`) and the border rule
    /// (`:839-861`): Silver on the active tab, Black on the inactive,
    /// OurFavoriteColor on the hovered one.
    #[test]
    fn the_tabs_select_the_mode_and_paint_the_borders() {
        let mut s = ManageControlsState::new();
        assert_eq!(s.active_mode(), InputMode::Keyboard);
        s.click_gamepad_tab();
        assert_eq!(s.active_mode(), InputMode::XBoxGamepad);
        s.click_menu_tab();
        assert_eq!(s.active_mode(), InputMode::XBoxGamepadUi);
        s.click_keyboard_tab();
        assert_eq!(s.active_mode(), InputMode::KeyboardUi);
        s.click_gameplay_tab();
        assert_eq!(s.active_mode(), InputMode::Keyboard);
        let silver = [192, 192, 192, 255];
        let black = [0, 0, 0, 255];
        // Before any hover the borders rest at the ctor colours: Silver for
        // the active keyboard tab and `Color.Transparent` for the inactive
        // gamepad one (`UIManageControls.cs:171,179`).
        assert_eq!(s.keyboard_borders(None), (silver, [0, 0, 0, 0]));
        assert_eq!(
            s.keyboard_borders(Some(false)),
            (silver, OUR_FAVORITE_COLOR)
        );
        s.click_gamepad_tab();
        assert_eq!(s.keyboard_borders(None), (black, silver));
        assert_eq!(s.keyboard_borders(Some(true)), (OUR_FAVORITE_COLOR, silver));
    }

    /// `SnapButtonClick`/`RadialButtonClick` (`:751-821`): the Redigit
    /// seed has Snap bound (sp1 on) — clicking sp1 clears it; clicking sp2
    /// then clears Snap (already empty) and binds Radial in BOTH modes.
    /// AllowEditing=false blocks both (no sound).
    #[test]
    fn the_dpad_toggles_swap_the_families() {
        let mut s = ManageControlsState::new();
        assert!(s.registry.current().using_dpad_movekeys());
        assert!(s.click_snap_toggle()); // sound 12
        assert!(!s.registry.current().using_dpad_movekeys());
        assert!(
            s.registry
                .current()
                .keys(InputMode::XBoxGamepad, "DpadSnap1")
                .is_empty()
        );
        assert!(s.click_radial_toggle());
        assert!(s.registry.current().using_dpad_hotbar());
        assert_eq!(
            s.registry
                .current()
                .keys(InputMode::XBoxGamepadUi, "DpadRadial2"),
            ["DPadRight"]
        );
        // sp2 again clears the radial family.
        assert!(s.click_radial_toggle());
        assert!(!s.registry.current().using_dpad_hotbar());
        // The editing gate.
        s.registry.current_mut().allow_editing = false;
        assert!(!s.click_snap_toggle());
        assert!(!s.click_radial_toggle());
    }

    /// The sp18 slider (`:603-624`): the fraction maps through (int)(f*301)
    /// truncation; a full 1.0 lands on -1; the getter reads -1 back as 1.
    #[test]
    fn the_radial_hold_slider_truncates_and_wraps_to_off() {
        let mut s = ManageControlsState::new();
        assert_eq!(s.registry.current().hotbar_radial_hold_time_required, 16);
        s.set_radial_hold_fraction(0.5);
        assert_eq!(s.registry.current().hotbar_radial_hold_time_required, 150);
        s.set_radial_hold_fraction(1.0);
        assert_eq!(s.registry.current().hotbar_radial_hold_time_required, -1);
        assert_eq!(s.radial_hold_fraction(), 1.0);
        assert!(!s.registry.current().hotbar_allows_radial());
        s.set_radial_hold_fraction(0.0);
        assert_eq!(s.registry.current().hotbar_radial_hold_time_required, 0);
    }

    /// The sp19 slider (`:625-650`): the mouse set rounds banker's
    /// (Lerp(4,12,0.5)=8 exact; 0.0625→4.5→4 ties-to-even); the gamepad
    /// step moves ONE tick and re-arms the 8-tick cooldown.
    #[test]
    fn the_inventory_move_slider_rounds_and_cools_down() {
        let mut s = ManageControlsState::new();
        s.set_inventory_move_fraction(0.0625); // 4.5 → 4 (banker's)
        assert_eq!(s.registry.current().inventory_move_cd, 4);
        s.set_inventory_move_fraction(0.1875); // 5.5 → 6 (banker's)
        assert_eq!(s.registry.current().inventory_move_cd, 6);
        s.set_inventory_move_fraction(1.0);
        assert_eq!(s.registry.current().inventory_move_cd, 12);
        // Full-deflection stick: the fraction moves, CD steps down by 1,
        // cooldown 8; the next 8 calls only decrement.
        s.step_inventory_move(-1.0);
        assert_eq!(s.registry.current().inventory_move_cd, 11);
        assert_eq!(s.inv_move_option_cd, 8);
        for _ in 0..7 {
            s.step_inventory_move(-1.0);
        }
        assert_eq!(s.registry.current().inventory_move_cd, 11);
        assert_eq!(s.inv_move_option_cd, 1);
        s.step_inventory_move(-1.0);
        assert_eq!(s.registry.current().inventory_move_cd, 10);
        // At the floor the clamp holds 4.
        s.set_inventory_move_fraction(0.0);
        s.inv_move_option_cd = 0;
        s.step_inventory_move(-1.0);
        assert_eq!(s.registry.current().inventory_move_cd, 4);
    }

    /// The sp3-sp8 gamepad step (`:463` etc.): sp4 uses the constant 0.35
    /// deadzone, sp3 the profile's InterfaceDeadzoneX; at rest nothing moves.
    #[test]
    fn the_deadzone_sliders_step_with_their_own_deadzones() {
        let mut s = ManageControlsState::new();
        s.registry.current_mut().interface_deadzone_x = 0.9;
        // sp3's deadzone is 0.9 — a 0.5 stick is inside it, no step (the
        // value still rides the clamp round-trip, so compare with tolerance).
        let before = s.registry.current().triggers_deadzone;
        s.step_deadzone_slider("sp3", 0.5);
        assert!((s.registry.current().triggers_deadzone - before).abs() < 1e-6);
        // sp4's deadzone is the constant 0.35 — the same stick steps.
        let before = s.registry.current().interface_deadzone_x;
        s.step_deadzone_slider("sp4", 0.5);
        assert!(s.registry.current().interface_deadzone_x > before);
        assert!(!s.step_deadzone_slider("sp99", 1.0));
    }

    /// The reset rows (`:505-554`) route through GetCopyableProfileName;
    /// the invert toggles gate on AllowEditing while sp20/sp21/sp22 do not.
    #[test]
    fn the_reset_and_toggle_rows_keep_their_gates() {
        let mut s = ManageControlsState::new();
        s.registry.current_mut().input_modes[0]
            .get_mut("Jump")
            .unwrap()
            .clear();
        assert!(s.click_reset_row("sp9", InputMode::Keyboard));
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "Jump"),
            ["Space"]
        );
        assert!(!s.click_reset_row("sp1", InputMode::Keyboard));
        assert!(s.click_invert_toggle("sp14"));
        assert!(s.registry.current().left_thumbstick_invert_x);
        s.registry.current_mut().allow_editing = false;
        assert!(!s.click_invert_toggle("sp14"));
        assert!(
            s.registry.current().left_thumbstick_invert_x,
            "the gate blocked the flip"
        );
        // sp20 has no gate; sp21/sp22 cycle the pan rings.
        s.click_dash_toggle();
        assert_eq!(s.dash_control, DashPreference::OnlyThroughHotkeys);
        assert!(s.click_pan_cycle("sp21"));
        assert_eq!(
            s.registry.current().pan_control_keyboard,
            ButtonControlMode::Click
        );
        assert!(s.click_pan_cycle("sp22"));
        assert_eq!(
            s.registry.current().pan_control_gamepad,
            ButtonControlMode::OffAlways
        );
    }

    /// `OnActivate` (`:705-721`), the glyph cycle (`:903-921`), the profile
    /// cycle (`:923-934`) and `GoBackClick`'s 1127 (`:949-953`).
    #[test]
    fn the_screen_buttons_route_their_source_targets() {
        let mut s = ManageControlsState::new();
        s.on_activate(true);
        assert_eq!(s.outer_top, Style::px(220.0));
        assert_eq!(s.outer_height, Style::new(-220.0, 1.0));
        s.on_activate(false);
        assert_eq!(s.outer_top, Style::px(120.0));
        assert_eq!(s.outer_height, Style::new(-120.0, 1.0));
        assert_eq!(s.glyph_label_key(), "UI.ControllerGlyphAuto");
        s.click_glyph_style();
        assert_eq!(s.glyph_label_key(), "UI.ControllerGlyphXbox");
        s.click_profile();
        assert_eq!(s.registry.selected, "Redigit's Pick");
        assert_eq!(s.click_back(), 1127);
    }

    /// The label formats: `"P1"` ×100 one decimal half-away-from-zero,
    /// `"F2"` two decimals; the sp18 -1 arm reads Lang.menu[228]. Both are
    /// STANDARD specifiers, so they follow the active culture's
    /// `PercentPositivePattern` + decimal separator.
    #[test]
    fn the_labels_format_like_the_dotnet_specifiers() {
        use tr_core::localization::GameCulture;
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        assert_eq!(format_percent_p1(0.3), "30.0%");
        assert_eq!(format_percent_p1(0.95), "95.0%");
        // .NET Framework Single formatting rounds to 7 significant digits
        // first: measured (0.9565f).ToString("P1") == "95.7%" on 4.8.
        assert_eq!(format_percent_p1(0.9565), "95.7%");
        assert_eq!(format_percent_p1(0.9705), "97.1%");
        assert_eq!(format_percent_p1(0.4075), "40.8%");
        assert_eq!(format_percent_p1(0.1855), "18.6%");
        assert_eq!(format_fixed_f2(16.0 / 60.0), "0.27");
        assert_eq!(format_fixed_f2(0.5), "0.50");
        assert_eq!(format_fixed_f2(6.0 / 60.0), "0.10");
        // de-DE: `PercentPositivePattern == 0` ("n %") and a comma decimal
        // separator (`LanguageManager.cs:95-98` sets the thread culture).
        crate::lang::init(GameCulture::German);
        assert_eq!(format_percent_p1(0.95), "95,0 %");
        assert_eq!(format_fixed_f2(0.5), "0,50");
        crate::lang::init(GameCulture::English);
        assert_eq!(radial_hold_label(-1), crate::lang::menu(228));
        assert_eq!(
            radial_hold_label(16),
            format!("{} (0.27s)", crate::lang::menu(227))
        );
        assert_eq!(
            inventory_move_label(6),
            format!("{} (0.10s)", crate::lang::menu(252))
        );
        assert_eq!(
            deadzone_label("sp3", 0.3),
            Some(format!("{} (30.0%)", crate::lang::menu(199)))
        );
        assert_eq!(deadzone_label("sp9", 0.3), None);
    }

    /// The Back button's faded pair (`:936-947`) and the simple buttons'
    /// 0.9 base (`:216`, `:226`).
    #[test]
    fn the_button_colours_match_the_faded_pair() {
        let (bg, border) = back_button_colors(true);
        assert_eq!(bg, [73, 94, 171, 255]);
        assert_eq!(border, OUR_FAVORITE_COLOR);
        let (bg, border) = back_button_colors(false);
        assert_eq!(bg, [44, 57, 105, 178]);
        assert_eq!(border, [0, 0, 0, 255]);
        assert_eq!(simple_button_color(), [65, 84, 153, 229]);
    }

    // -----------------------------------------------------------------------
    // The resolved screen (`OnInitialize`, `:130-272`) and the list pass
    // -----------------------------------------------------------------------

    /// The container styles (`:136-142`): 80% wide capped at 600, HAlign 0.5,
    /// top 120 in-game / 220 in the menu (`:705-721`), the panel `-110` tall
    /// (`:145`), Back half-minus-10 at the bottom (`:260-270`).
    #[test]
    fn the_screen_resolves_the_c_sharp_container() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        let l = layout(Vec2::new(1920.0, 1080.0), &s);
        // 0.8 * 1920 = 1536 capped at 600, centred: (1920 - 600) / 2 = 660.
        assert_eq!(l.outer, [660.0, 120.0, 600.0, 960.0]);
        assert_eq!(l.panel[3], 850.0, "`Height.Set(-110f, 1f)`");
        assert_eq!(
            l.inner,
            [672.0, 132.0, 576.0, 826.0],
            "the 12 px UIPanel padding"
        );
        // Back: 290 wide (half - 10), 50 tall, centred, 45 above the bottom.
        assert_eq!(l.back, [660.0 + 300.0 - 145.0, 985.0, 290.0, 50.0]);
        // The title plate sits 45 px above the container (`Top.Set(-45f)`) and
        // its HAlign anchor is the container centre shifted left 10
        // (`Left.Set(-10f)`, `:256`). `title_w = 220` is only that anchor: the
        // C# sets no `Width` (`:253-259`), so `draw_screen` re-centres the
        // measured `MinWidth` plate (`UITextPanel.cs:132-134`) on this centre.
        assert_eq!(l.title[1], 75.0);
        assert_eq!(
            l.title[0] + l.title[2] * 0.5,
            l.outer[0] + l.outer[2] * 0.5 - 10.0
        );
        // The list is the panel inner minus the 25 px gutter, bottom-anchored.
        assert_eq!(l.list[2], 576.0 - LIST_GUTTER);
        assert_eq!(l.list[1] + l.list[3], l.inner[1] + l.inner[3]);
        // `UIList.PaddingBottom = 5` shrinks the scroll viewport (`UIList.cs:134`).
        assert_eq!(list_view(l.list), 771.0);
        // The scrollbar is `inner height - 67`, bottom margin 11 (`:247-250`).
        assert_eq!(l.scrollbar, [1228.0, 188.0, 20.0, 759.0]);
        // `UIImageFramed` sizes the cells to the frame (`UIImageFramed.cs:20-21`,
        // `:148-165`): `Settings_Inputs` 136x68 → 68x34 halves (`_2` 68x68 →
        // 34x34). The C# Left offsets stay 0 / 76 / 172 / 212.
        assert_eq!(l.keyboard, [672.0, 140.0, 68.0, 34.0]);
        assert_eq!(l.gamepad, [748.0, 140.0, 68.0, 34.0]);
        assert_eq!(l.gameplay, [844.0, 140.0, 34.0, 34.0]);
        assert_eq!(l.menu, [884.0, 140.0, 34.0, 34.0]);
        // The menu container moves the panel down (`:705-721`).
        s.on_activate(true);
        let l = layout(Vec2::new(1920.0, 1080.0), &s);
        assert_eq!(l.outer[1], 220.0);
        assert_eq!(l.outer[3], 860.0);
    }

    /// `CreateElementGroup`'s row pairing at the resolved widths (`:394-439`):
    /// the first line is the MouseLeft/MouseRight thin pair, the second row
    /// right-halved with the 5 px gap. The rows start 36 px into the group
    /// (title 30 + the panel/list insets).
    #[test]
    fn the_list_places_the_vanilla_groups_and_rows() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen, &s);
        let c = place(&s, l.list);
        assert_eq!(c.groups.len(), 3, "keyboard gameplay + map + hotbar");
        assert_eq!(c.groups[0].index, 0);
        assert_eq!(c.rows[0].bind, "MouseLeft");
        assert_eq!(c.rows[1].bind, "MouseRight");
        // K3-9: the rows are the group panel's inner list, not the outer list
        // (`UIPanel.SetPadding(12)`, `UIManageControls.cs:328-340`): 527 wide
        // at x 524 for the 1600x900 [512,182,551,596] list.
        let rows_x = l.list[0] + PANEL_PADDING;
        let row_w = l.list[2] - PANEL_PADDING * 2.0;
        let thin = row_w * 0.5 - ROW_PADDING;
        assert_eq!(rows_x, 524.0);
        assert_eq!(row_w, 527.0);
        assert_eq!(c.rows[0].rect, [rows_x, l.list[1] + 36.0, thin, ROW_H]);
        assert_eq!(
            c.rows[1].rect,
            [rows_x + row_w - thin, l.list[1] + 36.0, thin, ROW_H]
        );
        // The group pitch is its height + the outer list's 20 px padding.
        assert!(
            (c.groups[1].title[1] - (l.list[1] + c.groups[0].height + GROUP_PADDING)).abs() < 1e-4
        );
        // The content is taller than the viewport, so the list scrolls.
        assert!(scroll_max(&c, l.list) > 0.0);
    }

    /// The wheel/Page keys move the view and clamp to the last page
    /// (`UIList.ScrollWheel`, `UIList.cs:109-116`).
    #[test]
    fn the_list_scrolls_and_clamps() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen, &s);
        let c = place(&s, l.list);
        let max = scroll_max(&c, l.list);
        scroll_by(&mut s, &c, l.list, -1.0);
        // `UIList.ScrollWheel` subtracts the raw `ScrollWheelDeltaForUI`
        // (`UIList.cs:114`, `PlayerInput.cs:898-899`) - one XNA notch is
        // 120 px, not three 30 px rows.
        assert!(
            (s.scroll - crate::ui::char_select::WHEEL_STEP).abs() < 1e-4,
            "one notch = the 120 px wheel delta"
        );
        for _ in 0..100 {
            scroll_by(&mut s, &c, l.list, -100.0);
        }
        assert_eq!(s.scroll, max, "clamped at the last page");
        scroll_by(&mut s, &c, l.list, 100.0);
        assert_eq!(s.scroll, 0.0);
    }

    /// The click table: the tabs switch the list, a toggle row runs its own
    /// source action (`sp20` = `click_dash_toggle`, `:651-667`) and Back
    /// reports `GoBackClick` (`:949-953`).
    #[test]
    fn the_click_table_routes_the_tabs_rows_and_back() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen, &s);
        // Gamepad tab -> the gamepad gameplay list.
        let p = Vec2::new(l.gamepad[0] + 4.0, l.gamepad[1] + 4.0);
        assert_eq!(click_screen(&mut s, screen, p), None);
        assert_eq!(s.active_mode(), InputMode::XBoxGamepad);
        // Back to keyboard, then scroll to the bottom and click the sp20 toggle
        // (Dash's partner — the special rows close the gameplay list).
        let p = Vec2::new(l.keyboard[0] + 4.0, l.keyboard[1] + 4.0);
        click_screen(&mut s, screen, p);
        assert_eq!(s.active_mode(), InputMode::Keyboard);
        let c = place(&s, l.list);
        let max_scroll = scroll_max(&c, l.list);
        let sp20_y = c
            .rows
            .iter()
            .find(|r| r.bind == "sp20")
            .expect("the dash toggle row")
            .rect[1];
        s.scroll = (sp20_y - l.list[1] - 100.0).clamp(0.0, max_scroll);
        let c = place(&s, l.list);
        let row = c
            .rows
            .iter()
            .find(|r| r.bind == "sp20")
            .expect("the dash toggle row");
        assert!(
            row.rect[1] >= l.list[1] && row.rect[1] < l.list[1] + l.list[3],
            "the scrolled row is inside the viewport: {row:?}"
        );
        let centre = Vec2::new(
            row.rect[0] + row.rect[2] * 0.5,
            row.rect[1] + row.rect[3] * 0.5,
        );
        let before = s.dash_control;
        assert_eq!(click_screen(&mut s, screen, centre), None);
        assert_ne!(s.dash_control, before, "`DashControl` flips");
        // The Back plate.
        let p = Vec2::new(l.back[0] + l.back[2] * 0.5, l.back[1] + l.back[3] * 0.5);
        assert_eq!(click_screen(&mut s, screen, p), Some(ControlsAction::Back));
    }

    /// `UIKeybindingListItem.OnClickMethod` (`:28-41`) +
    /// `CheckRebindingProcessKeyboard` (`PlayerInput.cs:1655-1704`): the click
    /// arms the listening latch; the next key replaces the list, a repeat key
    /// toggles it off, and a non-editing profile never arms.
    #[test]
    fn the_bind_rows_listen_and_take_the_next_key() {
        let mut s = ManageControlsState::new();
        assert!(s.begin_bind("Jump", InputMode::Keyboard));
        assert_eq!(s.listening, Some(("Jump", InputMode::Keyboard)));
        s.bind_key("X");
        assert_eq!(s.listening, None, "the latch clears after the bind");
        assert_eq!(s.registry.current().keys(InputMode::Keyboard, "Jump"), ["X"]);
        // The same key toggles the trigger off (`:1667-1669`).
        s.begin_bind("Jump", InputMode::Keyboard);
        s.bind_key("X");
        assert!(s.registry.current().keys(InputMode::Keyboard, "Jump").is_empty());
        // `:30`: clicking the row already listening does not re-arm.
        s.begin_bind("Jump", InputMode::Keyboard);
        assert!(s.begin_bind("Jump", InputMode::Keyboard));
        assert_eq!(s.listening, Some(("Jump", InputMode::Keyboard)));
        // The AllowEditing gate listens for null instead (`:38`).
        s.release_drag();
        s.listening = None;
        s.registry.current_mut().allow_editing = false;
        assert!(!s.begin_bind("Jump", InputMode::Keyboard));
        assert_eq!(s.listening, None);
    }

    /// c2520 (`PlayerInput.cs:1610-1704`): `CheckRebindingProcessKeyboard`
    /// completes only `InputMode.Keyboard` (`:1662`) and `KeyboardUI` (`:1680`)
    /// rows; gamepad rows are handled by `CheckRebindingProcessGamepad`
    /// (`:1610-1653`), so a keyboard key leaves their listener armed and the
    /// profile tables untouched.
    #[test]
    fn c2520_keyboard_keys_do_not_bind_gamepad_rows() {
        let mut s = ManageControlsState::new();
        let keyboard_jump = s
            .registry
            .current()
            .keys(InputMode::Keyboard, "Jump")
            .to_vec();
        let gamepad_jump = s
            .registry
            .current()
            .keys(InputMode::XBoxGamepad, "Jump")
            .to_vec();
        let gamepad_ui_jump = s
            .registry
            .current()
            .keys(InputMode::XBoxGamepadUi, "Jump")
            .to_vec();
        for (mode, seeded) in [
            (InputMode::XBoxGamepad, &gamepad_jump),
            (InputMode::XBoxGamepadUi, &gamepad_ui_jump),
        ] {
            assert!(s.begin_bind("Jump", mode));
            s.bind_key("X");
            assert_eq!(
                s.listening,
                Some(("Jump", mode)),
                "gamepad listener stays armed (`:1662` has no gamepad arm)"
            );
            assert_eq!(
                s.registry.current().keys(mode, "Jump"),
                seeded.as_slice(),
                "the gamepad table is not overwritten by a keyboard key"
            );
            assert_eq!(
                s.registry.current().keys(InputMode::Keyboard, "Jump"),
                keyboard_jump.as_slice()
            );
            assert_eq!(s.last_bound, None);
            s.listening = None;
        }
    }

    /// c2522 (`UIManageControls.cs:458-504`, `UIKeybindingSliderItem.cs:93`):
    /// sp3..sp8 return the raw profile fields — no `MathHelper.Clamp` — and
    /// `DrawValueBar` places the knob at `num2 + 167f * scale * perc`
    /// (`IngameOptions.cs:1594`) from that raw value.
    #[test]
    fn c2522_deadzone_sliders_report_raw_profile_values() {
        let mut s = ManageControlsState::new();
        {
            let k = s.registry.current_mut();
            k.triggers_deadzone = 1.25;
            k.interface_deadzone_x = -0.25;
            k.left_thumbstick_deadzone_x = 1.5;
            k.left_thumbstick_deadzone_y = 0.95;
            k.right_thumbstick_deadzone_x = 0.0;
            k.right_thumbstick_deadzone_y = 0.05;
        }
        assert_eq!(row_slider_value(&s, "sp3"), Some(1.25));
        assert_eq!(row_slider_value(&s, "sp4"), Some(-0.25));
        assert_eq!(row_slider_value(&s, "sp5"), Some(1.5));
        assert_eq!(row_slider_value(&s, "sp6"), Some(0.95));
        assert_eq!(row_slider_value(&s, "sp7"), Some(0.0));
        assert_eq!(row_slider_value(&s, "sp8"), Some(0.05));
    }

    /// c2523 (`UIKeybindingListItem.cs:48`, `:67`, `:86`;
    /// `ChatManager.cs:338-354`): the row's `maxWidth = dimensions.Width + 1`
    /// selects the snippet path, whose `LayoutSnippets` wraps the normal run
    /// through `CreateWrappedText` at `maxWidth / scale` font px (`:153`).
    #[test]
    fn c2523_row_text_wraps_at_width_plus_one() {
        let lookups = crate::assets::Lookups::default();
        assert_eq!(
            wrap_item_text(&lookups, "Jump", ROW_TEXT_SCALE, 81.0),
            "Jump",
            "a label that fits is unchanged"
        );
        let wrapped = wrap_item_text(&lookups, "alpha beta gamma delta", ROW_TEXT_SCALE, 81.0);
        assert!(wrapped.contains('\n'), "over-wide label wraps: {wrapped:?}");
        assert!(wrapped.starts_with("alpha"), "{wrapped:?}");
        assert_eq!(
            wrap_item_text(&lookups, "alpha beta gamma delta", ROW_TEXT_SCALE, -1.0),
            "alpha beta gamma delta",
            "the -1 default skips wrapping"
        );
    }

    /// c2524 (`UIManageControls.cs:216-235`, `UIElement.cs:330-344`):
    /// `_buttonStyle`/`_buttonProfile` are appended after the tabs and before
    /// `_uilist`, so the reverse `GetElementAt` scan hits the glyph plate
    /// first where a narrow inner width makes it overlap the gameplay tab.
    #[test]
    fn c2524_glyph_button_wins_over_tabs_when_they_overlap() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        // 80% of 600 = 480 outer, minus 2*12 padding = 456 inner: the glyph
        // plate (inner.x + 136..236) overlaps the gameplay tab (172..206).
        let screen = Vec2::new(600.0, 600.0);
        let l = layout(screen, &s);
        let overlap_l = l.glyph[0].max(l.gameplay[0]);
        let overlap_r = (l.glyph[0] + l.glyph[2]).min(l.gameplay[0] + l.gameplay[2]);
        assert!(
            overlap_l < overlap_r,
            "test geometry must overlap: glyph={:?} gameplay={:?}",
            l.glyph,
            l.gameplay
        );
        let p = Vec2::new((overlap_l + overlap_r) * 0.5, l.glyph[1] + 15.0);
        assert!(crate::ui::in_rect(p, l.gameplay) && crate::ui::in_rect(p, l.glyph));
        let before_style = s.glyph_style;
        let before_mode = s.active_mode();
        assert_eq!(click_screen(&mut s, screen, p), None);
        assert_ne!(s.glyph_style, before_style, "the glyph button owns the overlap");
        assert_eq!(s.active_mode(), before_mode, "the gameplay tab was not clicked");
    }

    /// The map group writes the live map table: `bindings4`'s six rows edit
    /// `InputModes[Keyboard].KeyStatus` (`PlayerInput.cs:1673`) — the same
    /// profile `Processkey` reads (`PlayerInput.cs:1539`) — so the port must
    /// push the changed row into `settings.map_binds`/`App.map_binds`
    /// (finding 01-1).
    #[test]
    fn the_map_rows_push_the_live_map_table() {
        let mut s = ManageControlsState::new();
        let mut out = crate::input_map::default_map_binds();
        assert!(!s.sync_map_binds(&mut out), "nothing bound yet");
        assert!(s.begin_bind("MapStyle", InputMode::Keyboard));
        s.bind_key("K");
        assert!(s.sync_map_binds(&mut out));
        assert_eq!(out[crate::input_map::MapAction::Style.index()], "K");
        // A gameplay row is not in the map table and changes nothing there.
        assert!(s.begin_bind("Jump", InputMode::Keyboard));
        s.bind_key("Q");
        assert!(!s.sync_map_binds(&mut out));
    }

    /// c2521 (`PlayerInput.cs:1662-1697`) — the bind row's mode picks the
    /// `InputModes[mode]` table: a `KeyboardUI` row writes
    /// `InputModes[KeyboardUI]` (`:1680-1693`) and must not overwrite the live
    /// gameplay `settings.keybinds`/`map_binds` tables (the in-game
    /// `Processkey` read consults `InputModes[Keyboard]`, `:1506-1510`).
    #[test]
    fn c2521_keyboard_ui_rebinds_stay_out_of_the_live_gameplay_tables() {
        let mut s = ManageControlsState::new();
        let keyboard_jump = s
            .registry
            .current()
            .keys(InputMode::Keyboard, "Jump")
            .to_vec();
        let mut actions = crate::input_map::default_binds();
        let before_actions = actions.clone();
        // A KeyboardUI gameplay row writes slot 1 only.
        assert!(s.begin_bind("Jump", InputMode::KeyboardUi));
        s.bind_key("Z");
        assert_eq!(
            s.registry.current().keys(InputMode::KeyboardUi, "Jump"),
            ["Z"]
        );
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "Jump"),
            keyboard_jump.as_slice(),
            "the Keyboard slot is untouched"
        );
        assert!(!s.sync_action_binds(&mut actions));
        assert_eq!(actions, before_actions, "gameplay keybinds unchanged");
        // The Keyboard row still updates the live table (existing path).
        assert!(s.begin_bind("Jump", InputMode::Keyboard));
        s.bind_key("Q");
        assert!(s.sync_action_binds(&mut actions));
        assert_eq!(actions[crate::input_map::Action::Jump.index()], "Q");
        // A KeyboardUI map row writes slot 1 and leaves `map_binds` alone.
        let mut map = crate::input_map::default_map_binds();
        let before_map = map.clone();
        assert!(s.begin_bind("MapStyle", InputMode::KeyboardUi));
        s.bind_key("L");
        assert_eq!(
            s.registry.current().keys(InputMode::KeyboardUi, "MapStyle"),
            ["L"]
        );
        assert!(!s.sync_map_binds(&mut map));
        assert_eq!(map, before_map, "gameplay map binds unchanged");
        // The Keyboard map row still updates the live table.
        assert!(s.begin_bind("MapStyle", InputMode::Keyboard));
        s.bind_key("K");
        assert!(s.sync_map_binds(&mut map));
        assert_eq!(map[crate::input_map::MapAction::Style.index()], "K");
    }

    /// `FixDerpedRebinds` (`PlayerInput.cs:1562-1580`): a rebind that removes
    /// Mouse1 from MouseLeft and leaves both mouse rows empty restores the
    /// trio from the copyable original, so those triggers never go unbound.
    #[test]
    fn the_mouse_and_inventory_trio_is_never_left_unbound() {
        let mut s = ManageControlsState::new();
        let original_mouse_left = s
            .registry
            .original("Redigit's Pick")
            .keys(InputMode::Keyboard, "MouseLeft")
            .to_vec();
        let original_inventory = s
            .registry
            .original("Redigit's Pick")
            .keys(InputMode::Keyboard, "Inventory")
            .to_vec();
        assert_eq!(original_mouse_left, ["Mouse1"]);
        assert_eq!(original_inventory, ["Escape"]);
        // The shared-key conflict pass empties both mouse rows, then the
        // restore arm refills them from the original.
        s.registry.current_mut().input_modes[0]
            .insert("MouseLeft".into(), vec!["Mouse1".into()]);
        s.registry.current_mut().input_modes[0]
            .insert("MouseRight".into(), vec!["Mouse1".into()]);
        s.registry.current_mut().input_modes[0]
            .insert("Inventory".into(), Vec::new());
        s.fix_derped_rebinds();
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "MouseLeft"),
            ["Mouse1"]
        );
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "MouseRight"),
            ["Mouse2"]
        );
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "Inventory"),
            ["Escape"]
        );
    }

    /// The Back plate's hover-entered cue (`UIManageControls.cs:936-941`,
    /// `FadedMouseOver`'s `SoundEngine.PlaySound(12)`): only the false→true
    /// transition fires.
    #[test]
    fn the_back_hover_cue_fires_only_on_enter() {
        let mut s = ManageControlsState::new();
        assert!(s.back_hover_tick(true), "enter fires");
        assert!(!s.back_hover_tick(true), "staying does not");
        assert!(!s.back_hover_tick(false), "leaving is silent");
        assert!(s.back_hover_tick(true), "re-entering fires");
    }

    /// `UIScrollbar.LeftMouseDown`/`DrawSelf` (`UIScrollbar.cs:109-143`): a
    /// press on the handle latches the drag; moving the held pointer follows
    /// it instead of jumping; the release clears (`:145-149`).
    #[test]
    fn the_scrollbar_handle_drags_instead_of_jumping() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen, &s);
        let c = place(&s, l.list);
        let max = scroll_max(&c, l.list);
        s.scroll = max * 0.5;
        let handle = crate::ui::panel::scrollbar_handle_at(
            l.scrollbar,
            list_view(l.list).max(1.0),
            c.height.max(list_view(l.list).max(1.0)),
            s.scroll,
        );
        let press = Vec2::new(handle[0] + 2.0, handle[1] + handle[3] * 0.5);
        click_screen(&mut s, screen, press);
        assert!(s.scroll_drag.is_some(), "the press on the handle latches");
        let mid = s.scroll;
        s.drag(
            screen,
            Vec2::new(press.x, press.y + handle[3] * 3.0),
            true,
        );
        assert!(s.scroll > mid, "the held handle follows the pointer down");
        assert!(s.scroll <= max);
        s.release_drag();
        assert_eq!(s.scroll_drag, None);
        // A press on the TRACK (not the handle) jumps with no latch.
        s.scroll = 0.0;
        let below = Vec2::new(l.scrollbar[0] + 2.0, l.scrollbar[1] + l.scrollbar[3] - 2.0);
        click_screen(&mut s, screen, below);
        assert_eq!(s.scroll_drag, None);
        assert!(s.scroll > 0.0);
    }

    /// `UIKeybindingSliderItem.cs:48-51`, `:94-105`: the hover frame before
    /// the press latches `rightLock` (`rightHover = _sliderIDInPage`, then
    /// `rightLock = rightHover` while it was -1), so on the press frame
    /// `rightLock == _sliderIDInPage` and the write (`_SlideKeyboardAction(obj)`,
    /// `:97-100`) fires at the clicked x. Held frames keep writing, and a held
    /// pointer dragged into the bar latches `rightLock` even when the press
    /// began outside it.
    #[test]
    fn the_slider_row_drags_after_the_press() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        s.click_gamepad_tab(); // the advanced group carries sp3
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen, &s);
        let c = place(&s, l.list);
        let max = scroll_max(&c, l.list);
        let row = c
            .rows
            .iter()
            .find(|r| r.bind == "sp3")
            .expect("the triggers deadzone slider");
        s.scroll = (row.rect[1] - l.list[1] - 100.0).clamp(0.0, max);
        let c = place(&s, l.list);
        let row = c.rows.iter().find(|r| r.bind == "sp3").unwrap();
        let (bar, _) = crate::ui::sliders::value_bar_rects_at(
            row.rect[0] + row.rect[2] - 10.0,
            row.rect[1] + 16.0,
            1.0,
        );
        let press = Vec2::new(bar[0] + bar[2] * 0.25, bar[1] + bar[3] * 0.5);
        click_screen(&mut s, screen, press);
        assert_eq!(s.slider_lock, Some("sp3"));
        assert!(
            (s.registry.current().triggers_deadzone - 0.25).abs() < 0.02,
            "the press frame writes `_SlideKeyboardAction(obj)` (`:97-100`)"
        );
        // The next held frame keeps writing from the pointer.
        s.drag(screen, Vec2::new(bar[0] + bar[2] * 0.8, press.y), true);
        assert!((s.registry.current().triggers_deadzone - 0.8).abs() < 0.02);
        s.release_drag();
        assert_eq!(s.slider_lock, None);
        // A held pointer dragged into the bar latches `rightLock` even when the
        // press began outside it (`:102-105`); the latch frame writes nothing
        // and the next held frame writes (`:97` precedes `:102`).
        let seeded = s.registry.current().triggers_deadzone;
        let outside = Vec2::new(bar[0] - 40.0, press.y);
        assert!(crate::ui::in_rect(outside, row.rect));
        s.drag(screen, outside, true);
        assert_eq!(s.slider_lock, None, "outside the bar nothing latches");
        s.drag(screen, press, true);
        assert_eq!(s.slider_lock, Some("sp3"));
        assert_eq!(
            s.registry.current().triggers_deadzone,
            seeded,
            "the latch frame writes nothing (`:97` before `:102`)"
        );
        s.drag(screen, press, true);
        assert!((s.registry.current().triggers_deadzone - 0.25).abs() < 0.02);
        s.release_drag();
        assert_eq!(s.slider_lock, None);
    }

    /// The row label table (`CreatePanel`, `:441-703`): the special rows carry
    /// their `Lang.menu`/`UI.*` keys, the plain binds the friendly-name table.
    #[test]
    fn the_row_text_table_reads_the_source_keys() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let s = ManageControlsState::new();
        assert_eq!(
            row_text(&s, "sp1", InputMode::Keyboard).0,
            crate::lang::menu(196)
        );
        assert_eq!(
            row_text(&s, "sp2", InputMode::Keyboard).0,
            crate::lang::menu(197)
        );
        assert_eq!(
            row_text(&s, "sp9", InputMode::Keyboard).0,
            crate::lang::menu(86)
        );
        assert_eq!(
            row_text(&s, "sp14", InputMode::Keyboard).0,
            crate::lang::menu(205)
        );
        assert_eq!(
            row_text(&s, "sp20", InputMode::Keyboard).0,
            crate::lang::text("UI.DoubleTapDash")
        );
        assert_eq!(
            row_text(&s, "sp21", InputMode::Keyboard).0,
            crate::lang::text("UI.PanControlMode")
        );
        // A plain bind's value is its key list; "Jump" defaults to Space.
        let (title, value) = row_text(&s, "Jump", InputMode::Keyboard);
        assert_eq!(value, "Space");
        assert!(!title.is_empty());
        // The sliders report their fraction.
        assert!(row_slider_value(&s, "sp3").is_some());
        assert!(row_slider_value(&s, "sp20").is_none());
        // The toggle states read the same profile flags the click arms flip.
        assert!(row_toggle_on(&s, "sp1"), "the seed profile binds Snap");
        let mut flipped = s.clone();
        flipped.click_snap_toggle();
        assert!(!row_toggle_on(&flipped, "sp1"));
        assert_eq!(
            row_toggle_on(&flipped, "sp20"),
            flipped.dash_control == DashPreference::AllowDoubleTap
        );
    }

    /// c22752 (`PlayerInput.cs:1610-1653`): `CheckRebindingProcessGamepad`
    /// completes a gamepad-mode listener with a gamepad button — toggle off
    /// when the trigger already has it, else replace the list, clear the
    /// listener and run `FixDerpedRebinds` (`:1647`). A keyboard key still
    /// leaves the gamepad listener armed (`bind_key` false), and a gamepad
    /// button leaves a keyboard listener armed (`:1617`).
    #[test]
    fn c22752_gamepad_rows_bind_a_gamepad_button() {
        let mut s = ManageControlsState::new();
        for mode in [InputMode::XBoxGamepad, InputMode::XBoxGamepadUi] {
            assert!(s.begin_bind("Jump", mode));
            assert!(!s.bind_key("X"), "a keyboard key skips a gamepad row");
            assert_eq!(s.listening, Some(("Jump", mode)));
            assert!(s.bind_pad("DPadUp"));
            assert_eq!(s.listening, None, "the gamepad listener clears (`:1630`/`:1645`)");
            assert_eq!(
                s.registry.current().keys(mode, "Jump"),
                ["DPadUp"],
                "the gamepad table takes the button (`:1628`/`:1643`)"
            );
            // The same button toggles the trigger off (`:1622-1624`).
            assert!(s.begin_bind("Jump", mode));
            assert!(s.bind_pad("DPadUp"));
            assert!(s.registry.current().keys(mode, "Jump").is_empty());
            s.registry.current_mut().input_modes[mode.slot().unwrap()]
                .insert("Jump".into(), vec!["Space".into()]);
            // Gamepad edits never feed the live keyboard tables.
            let mut out = crate::input_map::default_binds();
            assert!(!s.sync_action_binds(&mut out));
        }
        // A gamepad button does not complete a keyboard listener (`:1617`).
        assert!(s.begin_bind("Jump", InputMode::Keyboard));
        assert!(!s.bind_pad("DPadUp"));
        assert_eq!(s.listening, Some(("Jump", InputMode::Keyboard)));
        assert!(s.bind_key("X"));
        assert_eq!(s.listening, None);
    }

    /// c22753 (`PlayerInput.cs:1562-1580`): the live table IS the profile in
    /// the C#, so `FixDerpedRebinds` side edits (and the sp9/sp11 reset rows)
    /// reach `settings.keybinds`/`map_binds` too, not only `last_bound`.
    #[test]
    fn c22753_derped_and_reset_rows_reach_the_live_tables() {
        let mut s = ManageControlsState::new();
        let mut out = crate::input_map::default_binds();
        // Inventory -> Q through the Keyboard row: the live table takes Q.
        assert!(s.begin_bind("Inventory", InputMode::Keyboard));
        assert!(s.bind_key("Q"));
        assert!(s.sync_action_binds(&mut out));
        assert_eq!(out[crate::input_map::Action::Inventory.index()], "Q");
        // MouseLeft -> Q collides with Inventory; `FixDerpedRebinds` removes
        // Q from both and restores them from the original. MouseLeft is not in
        // ACTION_BINDS, yet the live Inventory row must become Escape again.
        assert!(s.begin_bind("MouseLeft", InputMode::Keyboard));
        assert!(s.bind_key("Q"));
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "Inventory"),
            ["Escape"]
        );
        assert!(s.sync_action_binds(&mut out));
        assert_eq!(out[crate::input_map::Action::Inventory.index()], "Escape");
        // sp9 reset: the profile rows are replaced without a bind; the live
        // table follows (`CopyGameplaySettingsFrom`, `PlayerInputProfile.cs:287-296`).
        s.registry.current_mut().input_modes[0]
            .insert("Jump".into(), vec!["Z".into()]);
        out[crate::input_map::Action::Jump.index()] = "Z".into();
        assert!(s.click_reset_row("sp9", InputMode::Keyboard));
        assert!(s.sync_action_binds(&mut out));
        assert_eq!(out[crate::input_map::Action::Jump.index()], "Space");
        // sp11 reset: the map rows are replaced and pushed.
        let mut map = crate::input_map::default_map_binds();
        s.registry.current_mut().input_modes[0]
            .insert("MapStyle".into(), vec!["K".into()]);
        map[crate::input_map::MapAction::Style.index()] = "K".into();
        assert!(s.click_reset_row("sp11", InputMode::Keyboard));
        assert!(s.sync_map_binds(&mut map));
        assert_eq!(map[crate::input_map::MapAction::Style.index()], "Tab");
    }

    /// c22762 (`UIList.cs:132-139`): a shorter tab refill clamps the stored
    /// `ViewPosition` (`UIScrollbar.SetView`), so returning to or wheeling on
    /// the shorter tab does not start from the stale larger scroll.
    #[test]
    fn c22762_tab_switch_clamps_the_stored_scroll() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        let screen = Vec2::new(1600.0, 900.0);
        s.click_gamepad_tab();
        let l = layout(screen, &s);
        let long_max = scroll_max(&place(&s, l.list), l.list);
        s.scroll = long_max;
        let mut probe = s.clone();
        probe.click_keyboard_tab();
        let short_max = scroll_max(&place(&probe, l.list), l.list);
        assert!(short_max < long_max, "the keyboard tab is shorter");
        let p = Vec2::new(l.keyboard[0] + 4.0, l.keyboard[1] + 4.0);
        assert_eq!(click_screen(&mut s, screen, p), None);
        assert_eq!(s.active_mode(), InputMode::Keyboard);
        assert_eq!(
            s.scroll, short_max,
            "SetView clamps the stored ViewPosition to the new content max"
        );
        let c = place(&s, l.list);
        scroll_by(&mut s, &c, l.list, 1.0);
        assert_eq!(
            s.scroll,
            (short_max - crate::ui::char_select::WHEEL_STEP).max(0.0),
            "one wheel notch up moves at once from the clamped scroll"
        );
    }

    /// c22765/c22766 (`UIKeybindingListItem.cs:90-107`): the gamepad bind
    /// row's value uses `GenInput`'s `[g:N]` glyph tags (`GlyphTagHandler.GenerateTag`)
    /// so the value draws controller glyphs, not raw trigger names.
    #[test]
    fn c22765_gamepad_row_text_emits_glyph_tags() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let s = ManageControlsState::new();
        // Redigit's gamepad arm binds Jump to LeftTrigger -> glyph index 8.
        let (_, value) = row_text(&s, "Jump", InputMode::XBoxGamepad);
        assert_eq!(value, "[g:8]");
        // A multi-key row joins the tags with `/` (`:99-106`).
        assert_eq!(
            crate::ui::keybinding_rows::KeybindingRow::new(
                "Jump",
                crate::ui::keybinding_rows::InputMode::XBoxGamepad,
                [0; 4]
            )
            .gen_input(&["LeftTrigger".to_string(), "A".to_string()]),
            "[g:8]/[g:0]"
        );
    }

    /// c22776/c22777 (`UIKeybindingSliderItem.cs:106-109`): a hovered slider
    /// row runs its gamepad `_SlideGamepadAction` every frame while
    /// `AllowEditing` — the port's per-frame `slide_gamepad_hovered` dispatches
    /// on the row bind.
    #[test]
    fn c22776_hovered_slider_row_steps_from_the_gamepad_hook() {
        let mut s = ManageControlsState::new();
        s.on_activate(false);
        s.click_gamepad_tab(); // the advanced group carries sp3
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen, &s);
        let c = place(&s, l.list);
        let max = scroll_max(&c, l.list);
        let row_y = c.rows.iter().find(|r| r.bind == "sp3").unwrap().rect[1];
        s.scroll = (row_y - l.list[1] - 100.0).clamp(0.0, max);
        let c = place(&s, l.list);
        let row = c.rows.iter().find(|r| r.bind == "sp3").unwrap();
        let p = Vec2::new(row.rect[0] + 20.0, row.rect[1] + row.rect[3] * 0.5);
        assert!(crate::ui::in_rect(p, l.list) && crate::ui::in_rect(p, row.rect));
        let before = s.registry.current().triggers_deadzone;
        s.slide_gamepad_hovered(screen, p, 1.0);
        assert!(
            s.registry.current().triggers_deadzone > before,
            "the hovered sp3 row runs its gamepad step"
        );
        // A point outside every row changes nothing.
        let after = s.registry.current().triggers_deadzone;
        s.slide_gamepad_hovered(screen, Vec2::new(l.back[0] + 2.0, l.back[1] + 2.0), 1.0);
        assert_eq!(s.registry.current().triggers_deadzone, after);
    }

    /// A08-0340 (`PlayerInput.cs:1647`/`:1698`): a listener mode mismatch
    /// still runs `FixDerpedRebinds` in C# before returning false. A loaded
    /// profile with a conflicted trio is repaired in both directions (a key
    /// while a gamepad row listens, a button while a keyboard row listens)
    /// and the Keyboard repair reaches the live table.
    #[test]
    fn a08_0340_mode_mismatch_still_runs_fix_derped_rebinds() {
        // Keyboard key while a gamepad row listens.
        let mut s = ManageControlsState::new();
        s.registry.current_mut().input_modes[0]
            .insert("MouseLeft".into(), vec!["Q".into()]);
        s.registry.current_mut().input_modes[0]
            .insert("Inventory".into(), vec!["Q".into()]);
        assert!(s.begin_bind("Jump", InputMode::XBoxGamepad));
        assert!(!s.bind_key("X"));
        assert_eq!(
            s.listening,
            Some(("Jump", InputMode::XBoxGamepad)),
            "the listener stays armed"
        );
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "MouseLeft"),
            ["Mouse1"],
            "the conflicted trio is restored even on a mode mismatch"
        );
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "Inventory"),
            ["Escape"]
        );
        let mut out = crate::input_map::default_binds();
        out[crate::input_map::Action::Inventory.index()] = "Q".into();
        assert!(s.sync_action_binds(&mut out));
        assert_eq!(out[crate::input_map::Action::Inventory.index()], "Escape");

        // Gamepad button while a keyboard row listens.
        let mut s = ManageControlsState::new();
        s.registry.current_mut().input_modes[0]
            .insert("MouseLeft".into(), vec!["Q".into()]);
        s.registry.current_mut().input_modes[0]
            .insert("Inventory".into(), vec!["Q".into()]);
        assert!(s.begin_bind("Jump", InputMode::Keyboard));
        assert!(!s.bind_pad("DPadUp"));
        assert_eq!(s.listening, Some(("Jump", InputMode::Keyboard)));
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "Inventory"),
            ["Escape"]
        );
        let mut out = crate::input_map::default_binds();
        out[crate::input_map::Action::Inventory.index()] = "Q".into();
        assert!(s.sync_action_binds(&mut out));
        assert_eq!(out[crate::input_map::Action::Inventory.index()], "Escape");
    }

    /// A08-0341 (`PlayerInput.cs:1590-1594`): `FixKeysConflict` removes only
    /// the FIRST occurrence of each shared key from both lists (`List.Remove`)
    /// and iterates over `Intersect`'s distinct keys. A duplicated key that
    /// collides with another trio row keeps its second occurrence, so the row
    /// is not empty and is not restored from the original.
    #[test]
    fn a08_0341_fix_keys_conflict_removes_only_first_occurrence() {
        let mut s = ManageControlsState::new();
        s.registry.current_mut().input_modes[0]
            .insert("MouseLeft".into(), vec!["Q".into(), "Q".into()]);
        s.registry.current_mut().input_modes[0]
            .insert("MouseRight".into(), vec!["Q".into()]);
        s.fix_derped_rebinds();
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "MouseLeft"),
            ["Q"],
            "only the first `Q` is removed (List.Remove), the duplicate stays"
        );
        assert_eq!(
            s.registry.current().keys(InputMode::Keyboard, "MouseRight"),
            ["Mouse2"],
            "the emptied row is restored from the original"
        );
    }

    /// C0532 — `profileButtonClick` → `SetSelectedProfile` (`PlayerInput.cs:
    /// 717-724`) swaps the live profile; the 14-action and 6-map tables the
    /// port mirrors in `settings`/`App` must re-copy from the new profile on
    /// the click's `sync_controls_binds()`, not keep the old profile's keys.
    #[test]
    fn a5_c0532_profile_switch_resyncs_live_binds() {
        let mut s = ManageControlsState::new();
        // The boot selection is "Custom"; the first cycle lands on "Redigit's
        // Pick". Give it distinct Keyboard rows so the switch has something
        // observable to push into both live tables.
        let next = s
            .registry
            .profiles
            .iter_mut()
            .find(|p| p.name == "Redigit's Pick")
            .expect("profile exists");
        next.input_modes[0].insert("Jump".into(), vec!["V".into()]);
        next.input_modes[0].insert("MapStyle".into(), vec!["Y".into()]);
        let mut actions = crate::input_map::default_binds();
        let mut maps = crate::input_map::default_map_binds();
        // Both tables currently match the old ("Custom") profile.
        let old_jump = s.registry.current().keys(InputMode::Keyboard, "Jump")[0].clone();
        actions[crate::input_map::Action::Jump.index()] = old_jump;
        let old_style = s.registry.current().keys(InputMode::Keyboard, "MapStyle")[0].clone();
        maps[crate::input_map::MapAction::Style.index()] = old_style;

        s.click_profile();
        assert_eq!(s.registry.selected, "Redigit's Pick");
        assert!(s.sync_action_binds(&mut actions));
        assert_eq!(actions[crate::input_map::Action::Jump.index()], "V");
        assert!(s.sync_map_binds(&mut maps));
        assert_eq!(maps[crate::input_map::MapAction::Style.index()], "Y");
        // The one-shot resync flags are consumed.
        assert!(!s.sync_action_binds(&mut actions));
        assert!(!s.sync_map_binds(&mut maps));
    }
}
