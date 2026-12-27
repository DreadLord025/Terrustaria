//! The input-profile data the manage-controls screen edits — W4-d86:
//! `GameInput/PlayerInputProfile.cs:9-354`, `GameInput/KeyConfiguration.cs`
//! (`SetupKeys` `:22-29`), `GameInput/PlayerInput.cs` (the profile registry
//! `Initialize` `:726-759`, `SetSelectedProfile` `:717-724`, the preset seed
//! tables `Reset` `:2081-2535`, `KnownTriggers` `:230-238`),
//! `GameInput/InputMode.cs:3-10`, `ButtonControlMode.cs:3-9`,
//! `Player.Settings.DashPreference` (`Player.cs:348-352`, `:366`) and
//! `Utils.CycleControlControl_OffOnClickHold` (`Utils.cs:159-176`) +
//! `UILinksInitializer.HandleSliderHorizontalInput` (`:86-91`).
//!
//! The screen itself is [`crate::ui::manage_controls`]; the five
//! `UIKeybinding*ListItem` row elements are d83's `ui/keybinding_rows.rs`
//! (research/18b rows 40-44) — at merge keep ONE `InputMode` (d83's copy and
//! this one cite the same `InputMode.cs`; this module is the data-layer home).
//!
//! Deliberate gaps (code-only lane, recorded in ANALYSIS "The manage-controls
//! screen"): the `input profiles.json` persistence ([`ProfileRegistry::save_to`]
//! / [`ProfileRegistry::load_from`], `PlayerInput.Save/Load` `:769-818`,
//! `Main.cs:2003`) IS wired — the registry hydrates in `App::new` (the
//! `Main.LoadSettings` `:4881` point) and is written from
//! `IngameOptions::close` (the `Main.SaveSettings` `:4475` point).
//! The `TriggersSet` runtime consumption (`Processkey`/`CopyKeyState`,
//! `KeyConfiguration.cs:31-56`) stays with the input pass, which today reads
//! the 14+6 bind strings in [`crate::input_map`] — the screen's keyboard
//! edits reach that table at the wiring follow-up, not here.

#![allow(dead_code)] // wiring deferred — the screen mount + input_map feed are the follow-up

use std::collections::BTreeMap;

/// `InputMode` (`GameInput/InputMode.cs:3-10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMode {
    Keyboard,
    KeyboardUi,
    Mouse,
    XBoxGamepad,
    XBoxGamepadUi,
}

impl InputMode {
    /// The four `KeyConfiguration` slots of a profile
    /// (`PlayerInputProfile.cs:11-29` — the dictionary has NO `Mouse` entry;
    /// the C# would throw on `InputModes[Mouse]`, the port returns `None`).
    pub fn slot(self) -> Option<usize> {
        match self {
            Self::Keyboard => Some(0),
            Self::KeyboardUi => Some(1),
            Self::XBoxGamepad => Some(2),
            Self::XBoxGamepadUi => Some(3),
            Self::Mouse => None,
        }
    }

    /// The gamepad pair (`UIKeybindingListItem.cs:81`).
    pub fn is_gamepad(self) -> bool {
        matches!(self, Self::XBoxGamepad | Self::XBoxGamepadUi)
    }
}

/// `ButtonControlMode` (`ButtonControlMode.cs:3-9`) — the pan-control cycle
/// states. Discriminants are the persisted `config.json` integers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonControlMode {
    #[default]
    Hold,
    Click,
    OnAlways,
    OffAlways,
    /// Out-of-range persisted integer (e.g. `4`, `-1`): C# stores the raw
    /// `(ButtonControlMode)(long)value` cast and only folds it to `Hold` when
    /// cycled (`Utils.cs:161-165` default arm) — `PlayerInputProfile.cs:196`/`:200`.
    Unknown(i32),
}

/// `Utils.CycleControlControl_OffOnClickHold` (`Utils.cs:159-176`): the
/// four-state ring Hold → Click → OnAlways → OffAlways → Hold (the `default`
/// arm lands on Hold). The sp21/sp22 rows click through it
/// (`UIManageControls.cs:669`, `:685`).
pub fn cycle_control_off_on_click_hold(mode: ButtonControlMode) -> ButtonControlMode {
    match mode {
        ButtonControlMode::Hold => ButtonControlMode::Click,
        ButtonControlMode::Click => ButtonControlMode::OnAlways,
        ButtonControlMode::OnAlways => ButtonControlMode::OffAlways,
        ButtonControlMode::OffAlways => ButtonControlMode::Hold,
        // `Utils.cs:163-165` — the `default` arm lands on Hold.
        ButtonControlMode::Unknown(_) => ButtonControlMode::Hold,
    }
}

/// `Player.Settings.DashPreference` (`Player.cs:348-352`); the static default
/// is `AllowDoubleTap` (`Player.cs:366`). Persisted as `"DashControlMode"`
/// (`Main.cs:4461`/`:4804`) through `Settings::dash_control` (0/1); the
/// Manage Controls sp20 toggle writes it and the per-tick player mirror feeds
/// `Player.dash_control` (`Player.cs:21722`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DashPreference {
    #[default]
    AllowDoubleTap,
    OnlyThroughHotkeys,
}

/// The sp20 toggle (`UIManageControls.cs:651-666`): the two-state flip, no
/// `AllowEditing` gate (unlike sp14-sp17).
pub fn cycle_dash_control(dash: DashPreference) -> DashPreference {
    match dash {
        DashPreference::AllowDoubleTap => DashPreference::OnlyThroughHotkeys,
        DashPreference::OnlyThroughHotkeys => DashPreference::AllowDoubleTap,
    }
}

/// `PresetProfiles` (`GameInput/PresetProfiles.cs:3-10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetProfiles {
    None,
    Redigit,
    Yoraiz0r,
    ConsolePs,
    ConsoleXBox,
}

/// `PlayerInput.KnownTriggers` (`PlayerInput.cs:230-238`), in source order —
/// `KeyConfiguration.SetupKeys` seeds one empty list per name
/// (`KeyConfiguration.cs:22-29`).
pub const KNOWN_TRIGGERS: [&str; 60] = [
    "MouseLeft", "MouseRight", "Up", "Down", "Left", "Right", "Jump", "Throw", "Inventory", "Grapple",
    "SmartSelect", "SmartCursor", "QuickMount", "QuickHeal", "QuickMana", "QuickBuff", "MapZoomIn", "MapZoomOut", "MapAlphaUp", "MapAlphaDown",
    "MapFull", "MapStyle", "Hotbar1", "Hotbar2", "Hotbar3", "Hotbar4", "Hotbar5", "Hotbar6", "Hotbar7", "Hotbar8",
    "Hotbar9", "Hotbar10", "HotbarMinus", "HotbarPlus", "DpadRadial1", "DpadRadial2", "DpadRadial3", "DpadRadial4", "RadialHotbar", "RadialQuickbar",
    "DpadSnap1", "DpadSnap2", "DpadSnap3", "DpadSnap4", "MenuUp", "MenuDown", "MenuLeft", "MenuRight", "LockOn", "ViewZoomIn",
    "ViewZoomOut", "Loadout1", "Loadout2", "Loadout3", "PreviousLoadout", "NextLoadout", "ToggleCameraMode", "ToggleCreativeMenu", "ArmorSetAbility", "Dash",
];

/// One mode's `KeyConfiguration.KeyStatus` (`KeyConfiguration.cs:8`) — a
/// trigger → bound-key-names map. `BTreeMap` keeps the iteration deterministic;
/// `write_preferences` restores the C# `Dictionary` insertion order
/// (`KNOWN_TRIGGERS`) when the profile is saved.
pub type KeyStatus = BTreeMap<String, Vec<String>>;

/// `PlayerInputProfile` (`PlayerInputProfile.cs:9-65`) — the field defaults
/// are the C# field initializers (`:31-61`).
#[derive(Clone, Debug)]
pub struct PlayerInputProfile {
    /// `InputModes` (`:11-29`) — the four slots, [`InputMode::slot`] order.
    pub input_modes: [KeyStatus; 4],
    /// `Name` (`:31`).
    pub name: String,
    /// `AllowEditing` (`:33`, default true).
    pub allow_editing: bool,
    /// `HotbarRadialHoldTimeRequired` (`:35`, default 16; -1 = radial off).
    pub hotbar_radial_hold_time_required: i32,
    /// `TriggersDeadzone` (`:37`, default 0.3).
    pub triggers_deadzone: f32,
    /// `InterfaceDeadzoneX` (`:39`, default 0.2).
    pub interface_deadzone_x: f32,
    /// `LeftThumbstickDeadzoneX` (`:41`, default 0.25).
    pub left_thumbstick_deadzone_x: f32,
    /// `LeftThumbstickDeadzoneY` (`:43`, default 0.4).
    pub left_thumbstick_deadzone_y: f32,
    /// `RightThumbstickDeadzoneX` (`:45`, default 0).
    pub right_thumbstick_deadzone_x: f32,
    /// `RightThumbstickDeadzoneY` (`:47`, default 0).
    pub right_thumbstick_deadzone_y: f32,
    /// `LeftThumbstickInvertX` (`:49`).
    pub left_thumbstick_invert_x: bool,
    /// `LeftThumbstickInvertY` (`:51`).
    pub left_thumbstick_invert_y: bool,
    /// `RightThumbstickInvertX` (`:53`).
    pub right_thumbstick_invert_x: bool,
    /// `RightThumbstickInvertY` (`:55`).
    pub right_thumbstick_invert_y: bool,
    /// `InventoryMoveCD` (`:57`, default 6).
    pub inventory_move_cd: i32,
    /// `PanControl_Keyboard` (`:59`, default `Hold` = 0).
    pub pan_control_keyboard: ButtonControlMode,
    /// `PanControl_Gamepad` (`:61`, default `OnAlways`).
    pub pan_control_gamepad: ButtonControlMode,
}

impl PlayerInputProfile {
    /// The ctor (`:67-70`) + field initializers; the maps start empty (the
    /// C# `KeyConfiguration`s are empty until `Initialize`).
    pub fn new(name: &str) -> Self {
        Self {
            input_modes: Default::default(),
            name: name.to_string(),
            allow_editing: true,
            hotbar_radial_hold_time_required: 16,
            triggers_deadzone: 0.3,
            interface_deadzone_x: 0.2,
            left_thumbstick_deadzone_x: 0.25,
            left_thumbstick_deadzone_y: 0.4,
            right_thumbstick_deadzone_x: 0.0,
            right_thumbstick_deadzone_y: 0.0,
            left_thumbstick_invert_x: false,
            left_thumbstick_invert_y: false,
            right_thumbstick_invert_x: false,
            right_thumbstick_invert_y: false,
            inventory_move_cd: 6,
            pan_control_keyboard: ButtonControlMode::Hold,
            pan_control_gamepad: ButtonControlMode::OnAlways,
        }
    }

    /// `ShowName => Name` (`:63`).
    pub fn show_name(&self) -> &str {
        &self.name
    }

    /// `HotbarAllowsRadial => HotbarRadialHoldTimeRequired != -1` (`:65`).
    pub fn hotbar_allows_radial(&self) -> bool {
        self.hotbar_radial_hold_time_required != -1
    }

    /// `Initialize` (`:72-79`): `SetupKeys` (one empty list per known
    /// trigger) then the preset `Reset` adds, per mode.
    pub fn initialize(&mut self, style: PresetProfiles) {
        for mode in [
            InputMode::Keyboard,
            InputMode::KeyboardUi,
            InputMode::XBoxGamepad,
            InputMode::XBoxGamepadUi,
        ] {
            let slot = mode.slot().expect("the four profile modes");
            self.input_modes[slot] = KNOWN_TRIGGERS
                .iter()
                .map(|t| ((*t).to_string(), Vec::new()))
                .collect();
            for (trigger, key) in preset_adds(style, mode) {
                self.input_modes[slot]
                    .get_mut(*trigger)
                    .expect("SetupKeys seeded every known trigger")
                    .push((*key).to_string());
            }
        }
    }

    /// One mode's bound keys for a trigger (the `KeyStatus[bind]` reads the
    /// rows draw). Unknown triggers read empty — the C# would throw; every
    /// screen bind is a known trigger.
    pub fn keys(&self, mode: InputMode, trigger: &str) -> &[String] {
        mode.slot()
            .and_then(|s| self.input_modes[s].get(trigger))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// `KeyConfiguration.DoGrappleAndInteractShareTheSameKey`
    /// (`KeyConfiguration.cs:10-20`): the mode's `Grapple` list is non-empty
    /// and its first key is also bound to `MouseRight`. This is the per-mode
    /// seed of `PlayerInput.GrappleAndInteractAreShared`
    /// (`PlayerInput.cs:881`, read for the XBox gamepad mode).
    pub fn do_grapple_and_interact_share_the_same_key(&self, mode: InputMode) -> bool {
        let Some(grapple) = self.keys(mode, "Grapple").first() else {
            return false;
        };
        self.keys(mode, "MouseRight").iter().any(|key| key == grapple)
    }

    /// `CopyKeysFrom` (`:338-348`): per key, only when the SOURCE has the
    /// trigger — clear the target list and append the source's names.
    fn copy_keys_from(&mut self, profile: &PlayerInputProfile, mode: InputMode, keys: &[&str]) {
        let Some(slot) = mode.slot() else { return };
        for key in keys {
            if let Some(value) = profile.input_modes[slot].get(*key) {
                let target = self.input_modes[slot]
                    .get_mut(*key)
                    .expect("SetupKeys seeded every known trigger");
                target.clear();
                target.extend(value.iter().cloned());
            }
        }
    }

    /// `CopyGameplaySettingsFrom` (`:287-296`) - the 27 gameplay keys, the
    /// sp9 reset row (`UIManageControls.cs:505-514`).
    pub fn copy_gameplay_settings_from(&mut self, profile: &PlayerInputProfile, mode: InputMode) {
        self.copy_keys_from(profile, mode, &GAMEPLAY_KEYS);
    }

    /// `CopyHotbarSettingsFrom` (`:298-305`) - sp10 (`UIManageControls.cs:515-524`).
    pub fn copy_hotbar_settings_from(&mut self, profile: &PlayerInputProfile, mode: InputMode) {
        self.copy_keys_from(profile, mode, &HOTBAR_KEYS);
    }

    /// `CopyMapSettingsFrom` (`:308-311`) - sp11 (`UIManageControls.cs:525-534`).
    pub fn copy_map_settings_from(&mut self, profile: &PlayerInputProfile, mode: InputMode) {
        self.copy_keys_from(profile, mode, &MAP_KEYS);
    }

    /// `CopyGamepadSettingsFrom` (`:314-319`) - sp12: the 10 radial/dpad keys
    /// across BOTH gamepad modes (the `mode` argument is ignored by the C#).
    pub fn copy_gamepad_settings_from(&mut self, profile: &PlayerInputProfile, _mode: InputMode) {
        self.copy_keys_from(profile, InputMode::XBoxGamepad, &GAMEPAD_KEYS);
        self.copy_keys_from(profile, InputMode::XBoxGamepadUi, &GAMEPAD_KEYS);
    }

    /// `CopyGamepadAdvancedSettingsFrom` (`:321-336`) - sp13: the deadzone /
    /// invert / move-CD / pan fields, NOT the keys.
    pub fn copy_gamepad_advanced_settings_from(&mut self, profile: &PlayerInputProfile, _mode: InputMode) {
        self.triggers_deadzone = profile.triggers_deadzone;
        self.interface_deadzone_x = profile.interface_deadzone_x;
        self.left_thumbstick_deadzone_x = profile.left_thumbstick_deadzone_x;
        self.left_thumbstick_deadzone_y = profile.left_thumbstick_deadzone_y;
        self.right_thumbstick_deadzone_x = profile.right_thumbstick_deadzone_x;
        self.right_thumbstick_deadzone_y = profile.right_thumbstick_deadzone_y;
        self.left_thumbstick_invert_x = profile.left_thumbstick_invert_x;
        self.left_thumbstick_invert_y = profile.left_thumbstick_invert_y;
        self.right_thumbstick_invert_x = profile.right_thumbstick_invert_x;
        self.right_thumbstick_invert_y = profile.right_thumbstick_invert_y;
        self.inventory_move_cd = profile.inventory_move_cd;
        self.pan_control_keyboard = profile.pan_control_keyboard;
        self.pan_control_gamepad = profile.pan_control_gamepad;
    }

    /// `UsingDpadMovekeys` (`:359-366`) - the sp1 toggle's status: all four
    /// `DpadSnap*` bound to their canonical direction in BOTH gamepad modes.
    pub fn using_dpad_movekeys(&self) -> bool {
        dpad_family_bound(self, "DpadSnap")
    }

    /// `UsingDpadHotbar` (`:350-357`) - the sp2 toggle's status, `DpadRadial*`.
    pub fn using_dpad_hotbar(&self) -> bool {
        dpad_family_bound(self, "DpadRadial")
    }

    /// `KeyConfiguration.WritePreferences` (`KeyConfiguration.cs:74-93`): only
    /// non-empty lists are written, then the two fallbacks seed `MouseLeft` =
    /// Mouse1 / `Inventory` = Escape when the player cleared them.
    fn write_preferences(&self, mode: InputMode) -> serde_json::Map<String, serde_json::Value> {
        let mut out = serde_json::Map::new();
        if let Some(slot) = mode.slot() {
            let status = &self.input_modes[slot];
            // `KeyConfiguration.cs:76-83` — `KeyStatus` is a `Dictionary` seeded
            // by `SetupKeys` (`:22-29`) in `PlayerInput.KnownTriggers` order, so
            // the saved keys follow that order, not the BTreeMap's sorting.
            for trigger in KNOWN_TRIGGERS {
                let Some(keys) = status.get(trigger) else { continue };
                if keys.is_empty() {
                    continue;
                }
                let list = keys
                    .iter()
                    .map(|k| serde_json::Value::String(k.clone()))
                    .collect();
                out.insert(trigger.to_string(), serde_json::Value::Array(list));
            }
            // Triggers outside `KNOWN_TRIGGERS` cannot come from `SetupKeys`,
            // but the map is pub — keep them after the known ones, sorted.
            for (trigger, keys) in status {
                if KNOWN_TRIGGERS.contains(&trigger.as_str()) || keys.is_empty() {
                    continue;
                }
                let list = keys
                    .iter()
                    .map(|k| serde_json::Value::String(k.clone()))
                    .collect();
                out.insert(trigger.clone(), serde_json::Value::Array(list));
            }
        }
        // `:84-91` — the fallbacks run after the loop, so they also fill a
        // trigger the profile never seeded.
        for (trigger, key) in [("MouseLeft", "Mouse1"), ("Inventory", "Escape")] {
            let present = matches!(
                out.get(trigger),
                Some(serde_json::Value::Array(list)) if !list.is_empty()
            );
            if !present {
                out.insert(
                    trigger.to_string(),
                    serde_json::Value::Array(vec![serde_json::Value::String(key.to_string())]),
                );
            }
        }
        out
    }

    /// `KeyConfiguration.ReadPreferences` (`KeyConfiguration.cs:58-72`): a
    /// KNOWN trigger's list is replaced; unknown names are skipped (the C#
    /// `!ContainsKey → continue`).
    fn read_preferences(
        &mut self,
        mode: InputMode,
        dict: &serde_json::Map<String, serde_json::Value>,
    ) {
        let Some(slot) = mode.slot() else { return };
        for (trigger, value) in dict {
            let (Some(target), Some(names)) =
                (self.input_modes[slot].get_mut(trigger), value.as_array())
            else {
                continue;
            };
            target.clear();
            target.extend(names.iter().filter_map(|n| n.as_str().map(str::to_string)));
        }
    }

    /// `PlayerInputProfile.Save` (`PlayerInputProfile.cs:210-236`): the
    /// `Last Launched Version` 329 stamp (any value >= 265 skips every `Load`
    /// migration, so the exact 1.4.5.8 constant cannot change the result), the
    /// `Settings` block and the four `WritePreferences` maps.
    pub fn save_value(&self) -> serde_json::Value {
        let mut settings = serde_json::Map::new();
        settings.insert(
            "Edittable".into(),
            serde_json::Value::Bool(self.allow_editing),
        );
        settings.insert(
            "Gamepad - HotbarRadialHoldTime".into(),
            serde_json::Value::from(self.hotbar_radial_hold_time_required),
        );
        settings.insert(
            "Gamepad - LeftThumbstickDeadzoneX".into(),
            serde_json::Value::from(self.left_thumbstick_deadzone_x as f64),
        );
        settings.insert(
            "Gamepad - LeftThumbstickDeadzoneY".into(),
            serde_json::Value::from(self.left_thumbstick_deadzone_y as f64),
        );
        settings.insert(
            "Gamepad - RightThumbstickDeadzoneX".into(),
            serde_json::Value::from(self.right_thumbstick_deadzone_x as f64),
        );
        settings.insert(
            "Gamepad - RightThumbstickDeadzoneY".into(),
            serde_json::Value::from(self.right_thumbstick_deadzone_y as f64),
        );
        settings.insert(
            "Gamepad - LeftThumbstickInvertX".into(),
            serde_json::Value::Bool(self.left_thumbstick_invert_x),
        );
        settings.insert(
            "Gamepad - LeftThumbstickInvertY".into(),
            serde_json::Value::Bool(self.left_thumbstick_invert_y),
        );
        settings.insert(
            "Gamepad - RightThumbstickInvertX".into(),
            serde_json::Value::Bool(self.right_thumbstick_invert_x),
        );
        settings.insert(
            "Gamepad - RightThumbstickInvertY".into(),
            serde_json::Value::Bool(self.right_thumbstick_invert_y),
        );
        settings.insert(
            "Gamepad - TriggersDeadzone".into(),
            serde_json::Value::from(self.triggers_deadzone as f64),
        );
        settings.insert(
            "Gamepad - InterfaceDeadzoneX".into(),
            serde_json::Value::from(self.interface_deadzone_x as f64),
        );
        settings.insert(
            "Gamepad - PanControl".into(),
            serde_json::Value::from(button_control_mode_to_i32(self.pan_control_gamepad)),
        );
        settings.insert(
            "Mouse And Keyboard - PanControl".into(),
            serde_json::Value::from(button_control_mode_to_i32(self.pan_control_keyboard)),
        );
        settings.insert(
            "Gamepad - InventoryMoveCD".into(),
            serde_json::Value::from(self.inventory_move_cd),
        );
        let mut out = serde_json::Map::new();
        out.insert("Last Launched Version".into(), serde_json::Value::from(329));
        out.insert("Settings".into(), serde_json::Value::Object(settings));
        out.insert(
            "Mouse And Keyboard".into(),
            serde_json::Value::Object(self.write_preferences(InputMode::Keyboard)),
        );
        out.insert(
            "Gamepad".into(),
            serde_json::Value::Object(self.write_preferences(InputMode::XBoxGamepad)),
        );
        out.insert(
            "Mouse And Keyboard UI".into(),
            serde_json::Value::Object(self.write_preferences(InputMode::KeyboardUi)),
        );
        out.insert(
            "Gamepad UI".into(),
            serde_json::Value::Object(self.write_preferences(InputMode::XBoxGamepadUi)),
        );
        serde_json::Value::Object(out)
    }

    /// The same `PlayerInputProfile.Save` object (`PlayerInputProfile.cs:210-236`)
    /// as a [`PrefJson`] tree: keeps the six `float` settings as `f32`
    /// (`:217-226` boxes them as `float`, serialized by Newtonsoft at
    /// `Preferences.cs:135` as `0.3` — `serde_json::Value` would widen them to
    /// `f64` and print `0.30000001192092896`, c0664). Every key/value pair keeps
    /// `Save`'s insertion order.
    fn save_json(&self) -> PrefJson {
        let settings = PrefJson::Obj(vec![
            ("Edittable".into(), PrefJson::Bool(self.allow_editing)),
            (
                "Gamepad - HotbarRadialHoldTime".into(),
                PrefJson::Int(i64::from(self.hotbar_radial_hold_time_required)),
            ),
            (
                "Gamepad - LeftThumbstickDeadzoneX".into(),
                PrefJson::Float(self.left_thumbstick_deadzone_x),
            ),
            (
                "Gamepad - LeftThumbstickDeadzoneY".into(),
                PrefJson::Float(self.left_thumbstick_deadzone_y),
            ),
            (
                "Gamepad - RightThumbstickDeadzoneX".into(),
                PrefJson::Float(self.right_thumbstick_deadzone_x),
            ),
            (
                "Gamepad - RightThumbstickDeadzoneY".into(),
                PrefJson::Float(self.right_thumbstick_deadzone_y),
            ),
            (
                "Gamepad - LeftThumbstickInvertX".into(),
                PrefJson::Bool(self.left_thumbstick_invert_x),
            ),
            (
                "Gamepad - LeftThumbstickInvertY".into(),
                PrefJson::Bool(self.left_thumbstick_invert_y),
            ),
            (
                "Gamepad - RightThumbstickInvertX".into(),
                PrefJson::Bool(self.right_thumbstick_invert_x),
            ),
            (
                "Gamepad - RightThumbstickInvertY".into(),
                PrefJson::Bool(self.right_thumbstick_invert_y),
            ),
            (
                "Gamepad - TriggersDeadzone".into(),
                PrefJson::Float(self.triggers_deadzone),
            ),
            (
                "Gamepad - InterfaceDeadzoneX".into(),
                PrefJson::Float(self.interface_deadzone_x),
            ),
            (
                "Gamepad - PanControl".into(),
                PrefJson::Int(i64::from(button_control_mode_to_i32(self.pan_control_gamepad))),
            ),
            (
                "Mouse And Keyboard - PanControl".into(),
                PrefJson::Int(i64::from(button_control_mode_to_i32(self.pan_control_keyboard))),
            ),
            (
                "Gamepad - InventoryMoveCD".into(),
                PrefJson::Int(i64::from(self.inventory_move_cd)),
            ),
        ]);
        let prefs = |mode: InputMode| {
            let entries: Vec<(String, PrefJson)> = self
                .write_preferences(mode)
                .into_iter()
                .map(|(trigger, value)| {
                    let items: Vec<PrefJson> = match value {
                        serde_json::Value::Array(list) => list
                            .into_iter()
                            .filter_map(|v| v.as_str().map(|s| PrefJson::Str(s.to_string())))
                            .collect(),
                        _ => Vec::new(),
                    };
                    (trigger, PrefJson::Arr(items))
                })
                .collect();
            PrefJson::Obj(entries)
        };
        PrefJson::Obj(vec![
            ("Last Launched Version".into(), PrefJson::Int(329)),
            ("Settings".into(), settings),
            ("Mouse And Keyboard".into(), prefs(InputMode::Keyboard)),
            ("Gamepad".into(), prefs(InputMode::XBoxGamepad)),
            ("Mouse And Keyboard UI".into(), prefs(InputMode::KeyboardUi)),
            ("Gamepad UI".into(), prefs(InputMode::XBoxGamepadUi)),
        ])
    }

    /// `PlayerInputProfile.Load` (`PlayerInputProfile.cs:81-208`): the inverse
    /// of [`Self::save_value`], including the four `Last Launched Version`
    /// re-seeds (`:114-142`). Returns true like the C# (`:207`), or false for
    /// a non-object / non-integer `Last Launched Version` (A08-0241).
    pub fn load_value(&mut self, dict: &serde_json::Value) -> bool {
        let Some(dict) = dict.as_object() else {
            return false;
        };
        // A08-0241 — `:93-97`: `int num = 0; if (dict.TryGetValue("Last
        // Launched Version", out var value)) num = (int)(long)value;`. A
        // missing version reads as 0 (the pre-190 upgrade path); a present
        // non-integer makes the C# `(long)` cast throw before any read or
        // migration, so reject the profile instead of running the migrations
        // with version 0 (which would overwrite six re-seeded keys and add
        // Mouse1 to KeyboardUI MouseLeft).
        let version = match dict.get("Last Launched Version") {
            None => 0,
            Some(value) => match value.as_i64() {
                Some(v) => v as i32,
                None => return false,
            },
        };
        for (key, mode) in [
            ("Mouse And Keyboard", InputMode::Keyboard),
            ("Gamepad", InputMode::XBoxGamepad),
            ("Mouse And Keyboard UI", InputMode::KeyboardUi),
            ("Gamepad UI", InputMode::XBoxGamepadUi),
        ] {
            if let Some(serde_json::Value::Object(map)) = dict.get(key) {
                self.read_preferences(mode, map);
            }
        }
        // `:114-142` — every re-seed copies from the Redigit original
        // (`PlayerInput.OriginalProfiles["Redigit's Pick"]`); rebuilt here
        // because a profile holds no registry handle.
        let mut redigit = PlayerInputProfile::new("Redigit's Pick");
        redigit.initialize(PresetProfiles::Redigit);
        if version < 190 {
            reseed_from_redigit(self, &redigit, "ViewZoomIn");
            reseed_from_redigit(self, &redigit, "ViewZoomOut");
        }
        if version < 218 {
            reseed_from_redigit(self, &redigit, "ToggleCreativeMenu");
        }
        if version < 227 {
            // `:126-134` — the UI keyboard's MouseLeft gains Mouse1.
            if let Some(list) = self.input_modes[1].get_mut("MouseLeft") {
                if !list.iter().any(|k| k == "Mouse1") {
                    list.push("Mouse1".to_string());
                }
            }
        }
        if version < 265 {
            for trigger in ["Loadout1", "Loadout2", "Loadout3", "ToggleCameraMode"] {
                reseed_from_redigit(self, &redigit, trigger);
            }
        }
        if let Some(serde_json::Value::Object(settings)) = dict.get("Settings") {
            let int = |key: &str| settings.get(key).and_then(serde_json::Value::as_i64);
            let float = |key: &str| settings.get(key).and_then(serde_json::Value::as_f64);
            let boolean = |key: &str| settings.get(key).and_then(serde_json::Value::as_bool);
            if let Some(value) = boolean("Edittable") {
                self.allow_editing = value;
            }
            if let Some(value) = int("Gamepad - HotbarRadialHoldTime") {
                self.hotbar_radial_hold_time_required = value as i32;
            }
            if let Some(value) = float("Gamepad - LeftThumbstickDeadzoneX") {
                self.left_thumbstick_deadzone_x = value as f32;
            }
            if let Some(value) = float("Gamepad - LeftThumbstickDeadzoneY") {
                self.left_thumbstick_deadzone_y = value as f32;
            }
            if let Some(value) = float("Gamepad - RightThumbstickDeadzoneX") {
                self.right_thumbstick_deadzone_x = value as f32;
            }
            if let Some(value) = float("Gamepad - RightThumbstickDeadzoneY") {
                self.right_thumbstick_deadzone_y = value as f32;
            }
            if let Some(value) = boolean("Gamepad - LeftThumbstickInvertX") {
                self.left_thumbstick_invert_x = value;
            }
            if let Some(value) = boolean("Gamepad - LeftThumbstickInvertY") {
                self.left_thumbstick_invert_y = value;
            }
            if let Some(value) = boolean("Gamepad - RightThumbstickInvertX") {
                self.right_thumbstick_invert_x = value;
            }
            if let Some(value) = boolean("Gamepad - RightThumbstickInvertY") {
                self.right_thumbstick_invert_y = value;
            }
            if let Some(value) = float("Gamepad - TriggersDeadzone") {
                self.triggers_deadzone = value as f32;
            }
            if let Some(value) = float("Gamepad - InterfaceDeadzoneX") {
                self.interface_deadzone_x = value as f32;
            }
            if let Some(value) = int("Gamepad - PanControl") {
                self.pan_control_gamepad = button_control_mode_from_i32(value);
            }
            if let Some(value) = int("Mouse And Keyboard - PanControl") {
                self.pan_control_keyboard = button_control_mode_from_i32(value);
            }
            if let Some(value) = int("Gamepad - InventoryMoveCD") {
                self.inventory_move_cd = value as i32;
            }
        }
        true
    }
}

/// The shared `Contains` chain of `UsingDpadHotbar`/`UsingDpadMovekeys`
/// (`PlayerInputProfile.cs:339-341`/`:348-350`): family index 1..4 must
/// contain DPadUp/Right/Down/Left in both gamepad modes.
fn dpad_family_bound(profile: &PlayerInputProfile, family: &str) -> bool {
    const DIRS: [&str; 4] = ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"];
    for mode in [InputMode::XBoxGamepad, InputMode::XBoxGamepadUi] {
        for (i, dir) in DIRS.iter().enumerate() {
            let trigger = format!("{family}{}", i + 1);
            if !profile.keys(mode, &trigger).iter().any(|k| k == dir) {
                return false;
            }
        }
    }
    true
}

/// `PlayerInputProfile.Load`'s `num < 190/218/265` re-seeds (`:116-141`): one
/// keyboard trigger is replaced by the Redigit original's list.
fn reseed_from_redigit(profile: &mut PlayerInputProfile, redigit: &PlayerInputProfile, trigger: &str) {
    let keys = redigit.keys(InputMode::Keyboard, trigger).to_vec();
    if let Some(list) = profile.input_modes[0].get_mut(trigger) {
        list.clear();
        list.extend(keys);
    }
}

/// The persisted `ButtonControlMode` integer (`ButtonControlMode.cs:3-9`).
fn button_control_mode_to_i32(mode: ButtonControlMode) -> i32 {
    match mode {
        ButtonControlMode::Hold => 0,
        ButtonControlMode::Click => 1,
        ButtonControlMode::OnAlways => 2,
        ButtonControlMode::OffAlways => 3,
        // C# `Save` (`PlayerInputProfile.cs:227-228`) writes the raw enum
        // value back verbatim until the player cycles the control.
        ButtonControlMode::Unknown(value) => value,
    }
}

/// The C# reads the enum with `(ButtonControlMode)(long)value`
/// (`PlayerInputProfile.cs:196`/`:200`): an out-of-range number is kept raw
/// (as the unchecked `int` cast does) and saved back unchanged; it folds to
/// `Hold` only in [`cycle_control_off_on_click_hold`] (`Utils.cs:161-165`).
fn button_control_mode_from_i32(value: i64) -> ButtonControlMode {
    match value {
        0 => ButtonControlMode::Hold,
        1 => ButtonControlMode::Click,
        2 => ButtonControlMode::OnAlways,
        3 => ButtonControlMode::OffAlways,
        other => ButtonControlMode::Unknown(other as i32),
    }
}

/// `CopyGameplaySettingsFrom`'s 27-key list (`PlayerInputProfile.cs:289-295`).
pub const GAMEPLAY_KEYS: [&str; 27] = [
    "MouseLeft", "MouseRight", "Up", "Down", "Left", "Right", "Jump", "Grapple", "SmartSelect", "SmartCursor",
    "QuickMount", "QuickHeal", "QuickMana", "QuickBuff", "Throw", "Inventory", "ViewZoomIn", "ViewZoomOut", "Loadout1", "Loadout2",
    "Loadout3", "NextLoadout", "PreviousLoadout", "ToggleCreativeMenu", "ToggleCameraMode", "ArmorSetAbility", "Dash",
];

/// `CopyHotbarSettingsFrom`'s 12-key list (`:300-304`).
pub const HOTBAR_KEYS: [&str; 12] = [
    "HotbarMinus", "HotbarPlus", "Hotbar1", "Hotbar2", "Hotbar3", "Hotbar4", "Hotbar5", "Hotbar6", "Hotbar7", "Hotbar8",
    "Hotbar9", "Hotbar10",
];

/// `CopyMapSettingsFrom`'s 6-key list (`:310`).
pub const MAP_KEYS: [&str; 6] = ["MapZoomIn", "MapZoomOut", "MapAlphaUp", "MapAlphaDown", "MapFull", "MapStyle"];

/// `CopyGamepadSettingsFrom`'s 10-key list (`:316`).
pub const GAMEPAD_KEYS: [&str; 10] = [
    "RadialHotbar", "RadialQuickbar", "DpadSnap1", "DpadSnap2", "DpadSnap3", "DpadSnap4", "DpadRadial1", "DpadRadial2", "DpadRadial3", "DpadRadial4",
];

// --- The preset seed tables (PlayerInput.Reset, :2081-2535) ------------------
// Each table is the (trigger, key) ADD sequence of one preset+mode arm, in
// source order (the order matters: a trigger with two adds keeps that order).
// The Keyboard arm is byte-identical in all four presets (:2088-2127 =
// :2201-2240 = :2313-2352 = :2425-2464) and so is KeyboardUI (:2128-2145 =
// :2241-2258; the Console twins :2353-2370/:2465-2482 add Menu* before
// Inventory, but each trigger's list is unchanged) — one shared table each.

const KB: &[(&str, &str)] = &[
    ("MouseLeft", "Mouse1"), ("MouseRight", "Mouse2"), ("Up", "W"), ("Down", "S"), ("Left", "A"), ("Right", "D"),
    ("Jump", "Space"), ("Inventory", "Escape"), ("Grapple", "E"), ("SmartSelect", "LeftShift"), ("SmartCursor", "LeftControl"),
    ("QuickMount", "R"), ("QuickHeal", "H"), ("QuickMana", "J"), ("QuickBuff", "B"), ("MapStyle", "Tab"), ("MapFull", "M"),
    ("MapZoomIn", "Add"), ("MapZoomOut", "Subtract"), ("MapAlphaUp", "PageUp"), ("MapAlphaDown", "PageDown"),
    ("Hotbar1", "D1"), ("Hotbar2", "D2"), ("Hotbar3", "D3"), ("Hotbar4", "D4"), ("Hotbar5", "D5"),
    ("Hotbar6", "D6"), ("Hotbar7", "D7"), ("Hotbar8", "D8"), ("Hotbar9", "D9"), ("Hotbar10", "D0"),
    ("ViewZoomOut", "OemMinus"), ("ViewZoomIn", "OemPlus"), ("ToggleCreativeMenu", "C"),
    ("Loadout1", "F1"), ("Loadout2", "F2"), ("Loadout3", "F3"), ("ToggleCameraMode", "F4"),
];

const KB_UI: &[(&str, &str)] = &[
    ("MouseLeft", "Mouse1"), ("MouseLeft", "Space"), ("MouseRight", "Mouse2"),
    ("Up", "W"), ("Up", "Up"), ("Down", "S"), ("Down", "Down"), ("Left", "A"), ("Left", "Left"), ("Right", "D"), ("Right", "Right"),
    ("Inventory", "Escape"), ("MenuUp", "DPadUp"), ("MenuDown", "DPadDown"), ("MenuLeft", "DPadLeft"), ("MenuRight", "DPadRight"),
];

/// Redigit's gamepad arm (`PlayerInput.cs:2146-2168`).
const REDIGIT_GP: &[(&str, &str)] = &[
    ("MouseLeft", "RightTrigger"), ("MouseRight", "B"),
    ("Up", "LeftThumbstickUp"), ("Down", "LeftThumbstickDown"), ("Left", "LeftThumbstickLeft"), ("Right", "LeftThumbstickRight"),
    ("Jump", "LeftTrigger"), ("Inventory", "Y"), ("Grapple", "B"), ("LockOn", "X"), ("QuickMount", "A"),
    ("SmartSelect", "RightStick"), ("SmartCursor", "LeftStick"), ("HotbarMinus", "LeftShoulder"), ("HotbarPlus", "RightShoulder"),
    ("MapFull", "Start"), ("DpadSnap1", "DPadUp"), ("DpadSnap3", "DPadDown"), ("DpadSnap4", "DPadLeft"), ("DpadSnap2", "DPadRight"),
    ("MapStyle", "Back"),
];

/// Redigit's gamepad-UI arm (`:2169-2193`).
const REDIGIT_GP_UI: &[(&str, &str)] = &[
    ("MouseLeft", "A"), ("MouseRight", "LeftShoulder"), ("SmartCursor", "RightShoulder"),
    ("Up", "LeftThumbstickUp"), ("Down", "LeftThumbstickDown"), ("Left", "LeftThumbstickLeft"), ("Right", "LeftThumbstickRight"),
    ("Inventory", "B"), ("Inventory", "Y"), ("HotbarMinus", "LeftTrigger"), ("HotbarPlus", "RightTrigger"),
    ("Grapple", "X"), ("MapFull", "Start"), ("SmartSelect", "Back"), ("QuickMount", "RightStick"),
    ("DpadSnap1", "DPadUp"), ("DpadSnap3", "DPadDown"), ("DpadSnap4", "DPadLeft"), ("DpadSnap2", "DPadRight"),
    ("MenuUp", "DPadUp"), ("MenuDown", "DPadDown"), ("MenuLeft", "DPadLeft"), ("MenuRight", "DPadRight"),
];

/// Yoraiz0r's gamepad arm (`:2259-2280`) — Grapple/Smart sticks/QuickMount/
/// QuickHeal/RadialHotbar differ from Redigit; no LockOn.
const YORAIZ0R_GP: &[(&str, &str)] = &[
    ("MouseLeft", "RightTrigger"), ("MouseRight", "B"),
    ("Up", "LeftThumbstickUp"), ("Down", "LeftThumbstickDown"), ("Left", "LeftThumbstickLeft"), ("Right", "LeftThumbstickRight"),
    ("Jump", "LeftTrigger"), ("Inventory", "Y"), ("Grapple", "LeftShoulder"), ("SmartSelect", "LeftStick"), ("SmartCursor", "RightStick"),
    ("QuickMount", "X"), ("QuickHeal", "A"), ("RadialHotbar", "RightShoulder"), ("MapFull", "Start"),
    ("DpadSnap1", "DPadUp"), ("DpadSnap3", "DPadDown"), ("DpadSnap4", "DPadLeft"), ("DpadSnap2", "DPadRight"),
    ("MapStyle", "Back"),
];

/// Yoraiz0r's gamepad-UI arm (`:2281-2305`) — Redigit's plus LockOn=B, and
/// Inventory keeps only Y (no B).
const YORAIZ0R_GP_UI: &[(&str, &str)] = &[
    ("MouseLeft", "A"), ("MouseRight", "LeftShoulder"), ("SmartCursor", "RightShoulder"),
    ("Up", "LeftThumbstickUp"), ("Down", "LeftThumbstickDown"), ("Left", "LeftThumbstickLeft"), ("Right", "LeftThumbstickRight"),
    ("LockOn", "B"), ("Inventory", "Y"), ("HotbarMinus", "LeftTrigger"), ("HotbarPlus", "RightTrigger"),
    ("Grapple", "X"), ("MapFull", "Start"), ("SmartSelect", "Back"), ("QuickMount", "RightStick"),
    ("DpadSnap1", "DPadUp"), ("DpadSnap3", "DPadDown"), ("DpadSnap4", "DPadLeft"), ("DpadSnap2", "DPadRight"),
    ("MenuUp", "DPadUp"), ("MenuDown", "DPadDown"), ("MenuLeft", "DPadLeft"), ("MenuRight", "DPadRight"),
];

/// Console (Playstation)'s gamepad arm (`:2371-2392`).
const CONSOLE_PS_GP: &[(&str, &str)] = &[
    ("MouseLeft", "RightShoulder"), ("MouseRight", "B"),
    ("Up", "LeftThumbstickUp"), ("Down", "LeftThumbstickDown"), ("Left", "LeftThumbstickLeft"), ("Right", "LeftThumbstickRight"),
    ("Jump", "A"), ("LockOn", "X"), ("Inventory", "Y"), ("Grapple", "LeftShoulder"),
    ("SmartSelect", "LeftStick"), ("SmartCursor", "RightStick"), ("HotbarMinus", "LeftTrigger"), ("HotbarPlus", "RightTrigger"),
    ("MapFull", "Start"), ("DpadRadial1", "DPadUp"), ("DpadRadial3", "DPadDown"), ("DpadRadial4", "DPadLeft"), ("DpadRadial2", "DPadRight"),
    ("QuickMount", "Back"),
];

/// Console (Playstation)'s gamepad-UI arm (`:2393-2417`); the Console (Xbox)
/// UI arm (`:2505-2529`) is byte-identical — one shared table.
const CONSOLE_GP_UI: &[(&str, &str)] = &[
    ("MouseLeft", "A"), ("MouseRight", "LeftShoulder"), ("SmartCursor", "RightShoulder"),
    ("Up", "LeftThumbstickUp"), ("Down", "LeftThumbstickDown"), ("Left", "LeftThumbstickLeft"), ("Right", "LeftThumbstickRight"),
    ("Inventory", "B"), ("Inventory", "Y"), ("HotbarMinus", "LeftTrigger"), ("HotbarPlus", "RightTrigger"),
    ("Grapple", "X"), ("MapFull", "Start"), ("SmartSelect", "Back"), ("QuickMount", "RightStick"),
    ("DpadRadial1", "DPadUp"), ("DpadRadial3", "DPadDown"), ("DpadRadial4", "DPadLeft"), ("DpadRadial2", "DPadRight"),
    ("MenuUp", "DPadUp"), ("MenuDown", "DPadDown"), ("MenuLeft", "DPadLeft"), ("MenuRight", "DPadRight"),
];

/// Console (Xbox)'s gamepad arm (`:2483-2504`).
const CONSOLE_XBOX_GP: &[(&str, &str)] = &[
    ("MouseLeft", "RightTrigger"), ("MouseRight", "B"),
    ("Up", "LeftThumbstickUp"), ("Down", "LeftThumbstickDown"), ("Left", "LeftThumbstickLeft"), ("Right", "LeftThumbstickRight"),
    ("Jump", "A"), ("LockOn", "X"), ("Inventory", "Y"), ("Grapple", "LeftTrigger"),
    ("SmartSelect", "LeftStick"), ("SmartCursor", "RightStick"), ("HotbarMinus", "LeftShoulder"), ("HotbarPlus", "RightShoulder"),
    ("MapFull", "Start"), ("DpadRadial1", "DPadUp"), ("DpadRadial3", "DPadDown"), ("DpadRadial4", "DPadLeft"), ("DpadRadial2", "DPadRight"),
    ("QuickMount", "Back"),
];

/// `PlayerInput.Reset(c, style, mode)` (`PlayerInput.cs:2081-2535`) as data:
/// the add sequence for one preset+mode. `None`/`Mouse` add nothing (the
/// `Mouse` arms are empty `break`s, `:2194-2195` etc.).
pub fn preset_adds(style: PresetProfiles, mode: InputMode) -> &'static [(&'static str, &'static str)] {
    match mode {
        InputMode::Keyboard => {
            if style == PresetProfiles::None { &[] } else { KB }
        }
        InputMode::KeyboardUi => {
            if style == PresetProfiles::None { &[] } else { KB_UI }
        }
        InputMode::XBoxGamepad => match style {
            PresetProfiles::Redigit => REDIGIT_GP,
            PresetProfiles::Yoraiz0r => YORAIZ0R_GP,
            PresetProfiles::ConsolePs => CONSOLE_PS_GP,
            PresetProfiles::ConsoleXBox => CONSOLE_XBOX_GP,
            PresetProfiles::None => &[],
        },
        InputMode::XBoxGamepadUi => match style {
            PresetProfiles::Redigit => REDIGIT_GP_UI,
            PresetProfiles::Yoraiz0r => YORAIZ0R_GP_UI,
            PresetProfiles::ConsolePs | PresetProfiles::ConsoleXBox => CONSOLE_GP_UI,
            PresetProfiles::None => &[],
        },
        InputMode::Mouse => &[],
    }
}

/// `PlayerInput.Profiles` + `OriginalProfiles` + `_selectedProfile`
/// (`PlayerInput.cs:252-256`, `Initialize` `:726-759`): five editable
/// profiles in insertion order, four immutable originals (no "Custom"), and
/// "Custom" selected at boot (`:757`). The `Load` override (`:780-818`) is
/// ported by [`ProfileRegistry::save_to`]/[`ProfileRegistry::load_from`] below.
#[derive(Clone, Debug)]
pub struct ProfileRegistry {
    /// `Profiles` — insertion-ordered (the `profileButtonClick` cycle walks
    /// `Profiles.Keys.ToList()`, `UIManageControls.cs:926`).
    pub profiles: Vec<PlayerInputProfile>,
    /// `OriginalProfiles` (`:745-756`) — the reset rows' copy sources.
    pub originals: Vec<PlayerInputProfile>,
    /// `_selectedProfile` (`:721`).
    pub selected: String,
}

/// The five profile names in `Initialize`'s insertion order (`:730-744`).
pub const PROFILE_NAMES: [&str; 5] = [
    "Redigit's Pick",
    "Yoraiz0r's Pick",
    "Console (Playstation)",
    "Console (Xbox)",
    "Custom",
];

/// One JSON value for the hand-rolled Newtonsoft-compatible emitter: the
/// profile tree is tiny, and `serde_json::Value` cannot carry an `f32`
/// without widening it to `f64` (c0664).
enum PrefJson {
    Bool(bool),
    Int(i64),
    Float(f32),
    Str(String),
    Arr(Vec<PrefJson>),
    Obj(Vec<(String, PrefJson)>),
}

fn push_json_indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

impl PrefJson {
    /// `JsonConvert.SerializeObject(data, Formatting.Indented)`
    /// (`Preferences.cs:52-59`, `:135`): two-space indentation, `\r\n`
    /// newlines, one array item per line, `": "` name separators. The
    /// `f32` scalars go through `serde_json::to_string(&f32)` (ryu's shortest
    /// f32 form: `0.3`, matching Newtonsoft's boxed `float` at
    /// `PlayerInputProfile.cs:217-226`).
    fn write_indented(&self, out: &mut String, depth: usize) -> Result<(), serde_json::Error> {
        match self {
            Self::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Self::Int(i) => out.push_str(&i.to_string()),
            Self::Float(f) => out.push_str(&serde_json::to_string(f)?),
            Self::Str(s) => out.push_str(&serde_json::to_string(s)?),
            Self::Obj(entries) => {
                if entries.is_empty() {
                    out.push_str("{}");
                    return Ok(());
                }
                out.push_str("{\r\n");
                for (i, (key, value)) in entries.iter().enumerate() {
                    push_json_indent(out, depth + 1);
                    out.push_str(&serde_json::to_string(key)?);
                    out.push_str(": ");
                    value.write_indented(out, depth + 1)?;
                    if i + 1 < entries.len() {
                        out.push(',');
                    }
                    out.push_str("\r\n");
                }
                push_json_indent(out, depth);
                out.push('}');
            }
            Self::Arr(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return Ok(());
                }
                out.push_str("[\r\n");
                for (i, item) in items.iter().enumerate() {
                    push_json_indent(out, depth + 1);
                    item.write_indented(out, depth + 1)?;
                    if i + 1 < items.len() {
                        out.push(',');
                    }
                    out.push_str("\r\n");
                }
                push_json_indent(out, depth);
                out.push(']');
            }
        }
        Ok(())
    }
}

/// `PlayerInput.PrettyPrintProfiles` (`PlayerInput.cs:2051-2070`): moves a
/// nested object's opening brace onto its own line (keeping the key's
/// indentation and the `": "` separator), collapses the `WritePreferences`
/// string arrays to one line with `", "` separators and keeps the `\r\n`
/// newlines Newtonsoft emitted (`Preferences.cs:135-140` runs the hook on the
/// serialized text only when `OnProcessText` is set; `PlayerInput.Initialize`
/// subscribes it at `:728`).
pub(crate) fn pretty_print_profiles(text: &mut String) {
    let lines: Vec<String> = text.split("\r\n").map(str::to_string).collect();
    for line in lines {
        if line.contains(": {") {
            let indent = &line[..line.find('"').unwrap_or(0)];
            let old = format!("{line}\r\n  ");
            let new = old.replace(": {\r\n  ", &format!(": \r\n{indent}{{\r\n  "));
            *text = text.replace(&old, &new);
        }
    }
    *text = text.replace("[\r\n        ", "[");
    *text = text.replace("[\r\n      ", "[");
    *text = text.replace("\"\r\n      ", "\"");
    *text = text.replace("\",\r\n        ", "\", ");
    *text = text.replace("\",\r\n      ", "\", ");
    *text = text.replace("\r\n    ]", "]");
}

/// The registry's `PlayerInput.Save` view (`PlayerInput.cs:769-778`):
/// `Selected Profile` first, then one `PlayerInputProfile.Save` object per
/// profile.
impl ProfileRegistry {
    fn save_json(&self) -> PrefJson {
        let mut entries = vec![(
            "Selected Profile".to_string(),
            PrefJson::Str(self.selected.clone()),
        )];
        for profile in &self.profiles {
            entries.push((profile.name.clone(), profile.save_json()));
        }
        PrefJson::Obj(entries)
    }
}

/// The registry's file name — `Main.InputProfiles = new Preferences(SavePath +
/// "/input profiles.json")` (`Main.cs:2003`), a sibling of `config.json`.
pub const INPUT_PROFILES_FILE_NAME: &str = "input profiles.json";

/// `Main.SavePath + "input profiles.json"` (`Main.cs:2003`): the file the
/// registry hydrates from at boot (`PlayerInput.Load`, `:4881`) and writes on
/// every `SaveSettings` (`Main.cs:4475` → `PlayerInput.Save`, `:769-778`).
/// Sited beside [`crate::settings::Settings::path`]'s `config.json`.
pub fn path() -> Option<std::path::PathBuf> {
    crate::settings::Settings::path()
        .and_then(|p| p.parent().map(|dir| dir.join(INPUT_PROFILES_FILE_NAME)))
}

impl Default for ProfileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfileRegistry {
    /// `PlayerInput.Initialize`'s profile half (`:730-757`): each preset
    /// seeds one editable profile; the first four presets seed the originals
    /// again; "Custom" initializes from Redigit and is selected.
    pub fn new() -> Self {
        let presets = [
            PresetProfiles::Redigit,
            PresetProfiles::Yoraiz0r,
            PresetProfiles::ConsolePs,
            PresetProfiles::ConsoleXBox,
            PresetProfiles::Redigit, // "Custom" (`:743`)
        ];
        let profiles: Vec<PlayerInputProfile> = PROFILE_NAMES
            .iter()
            .zip(presets)
            .map(|(name, preset)| {
                let mut p = PlayerInputProfile::new(name);
                p.initialize(preset);
                p
            })
            .collect();
        let originals = profiles[..4].to_vec();
        Self {
            profiles,
            originals,
            selected: "Custom".to_string(),
        }
    }

    /// `SetSelectedProfile` (`:717-724`): only a known name switches.
    pub fn set_selected_profile(&mut self, name: &str) {
        if self.profiles.iter().any(|p| p.name == name) {
            self.selected = name.to_string();
        }
    }

    /// `CurrentProfile` (`:368`-area getter) — the selected profile.
    pub fn current(&self) -> &PlayerInputProfile {
        self.profiles
            .iter()
            .find(|p| p.name == self.selected)
            .expect("SetSelectedProfile keeps a known name")
    }

    /// The mutable `CurrentProfile`.
    pub fn current_mut(&mut self) -> &mut PlayerInputProfile {
        let selected = self.selected.clone();
        self.profiles
            .iter_mut()
            .find(|p| p.name == selected)
            .expect("SetSelectedProfile keeps a known name")
    }

    /// `UIManageControls.profileButtonClick` (`UIManageControls.cs:923-934`):
    /// `IndexOf(name) + 1`, wrap at the count, `SetSelectedProfile`.
    pub fn cycle_profile(&mut self) {
        // `IndexOf` returns -1 for an unknown name (both `profiles` and
        // `selected` are pub), so the C# `num++` lands on index 0 — the FIRST
        // profile — rather than on 1.
        let idx = self
            .profiles
            .iter()
            .position(|p| p.name == self.selected)
            .map(|i| i as i32)
            .unwrap_or(-1);
        let len = self.profiles.len() as i32;
        let mut next = idx + 1;
        if next >= len {
            next -= len;
        }
        let name = self.profiles[next as usize].name.clone();
        self.set_selected_profile(&name);
    }

    /// `UIManageControls.GetCopyableProfileName` (`:723-731`): the current
    /// name when it is an original preset, else "Redigit's Pick" ("Custom"
    /// resets from Redigit).
    pub fn copyable_profile_name(&self) -> &str {
        if self.originals.iter().any(|p| p.name == self.selected) {
            &self.selected
        } else {
            "Redigit's Pick"
        }
    }

    /// The original the reset rows copy from (`OriginalProfiles[name]`,
    /// `UIManageControls.cs:505` etc.).
    pub fn original(&self, name: &str) -> &PlayerInputProfile {
        self.originals
            .iter()
            .find(|p| p.name == name)
            .expect("GetCopyableProfileName only returns original names")
    }

    /// `PlayerInput.Save` (`PlayerInput.cs:769-778`): `Selected Profile`
    /// first, then one object per profile under its own name.
    pub fn save_value(&self) -> serde_json::Value {
        let mut out = serde_json::Map::new();
        out.insert(
            "Selected Profile".into(),
            serde_json::Value::String(self.selected.clone()),
        );
        for profile in &self.profiles {
            out.insert(profile.name.clone(), profile.save_value());
        }
        serde_json::Value::Object(out)
    }

    /// `PlayerInput.Load` (`PlayerInput.cs:780-818`): every non-empty object
    /// under a name becomes a profile seeded with `PresetProfiles::None`; an
    /// empty file leaves the fresh-boot registry alone (the C#
    /// `dictionary.Count > 0` guard).
    pub fn load_value(&mut self, dict: &serde_json::Value) -> bool {
        let Some(dict) = dict.as_object() else {
            return false;
        };
        let selected = dict
            .get("Selected Profile")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let mut loaded = Vec::new();
        for (name, value) in dict {
            if name == "Selected Profile" || name.is_empty() {
                continue;
            }
            if !value.as_object().is_some_and(|fields| !fields.is_empty()) {
                continue;
            }
            let mut profile = PlayerInputProfile::new(name);
            profile.initialize(PresetProfiles::None);
            if profile.load_value(value) {
                loaded.push(profile);
            }
        }
        if loaded.is_empty() {
            return false;
        }
        self.profiles = loaded;
        if !selected.is_empty() && self.profiles.iter().any(|p| p.name == selected) {
            self.selected = selected.to_string();
        } else {
            self.selected = self.profiles[0].name.clone();
        }
        true
    }

    /// The `Preferences`-style `input profiles.json` beside `config.json`
    /// (`Main.cs:2003`, written from `Main.cs:4475` → `PlayerInput.Save`).
    /// Indented like `IO/Preferences.cs:49-61` (`Formatting.Indented`), with the
    /// C# post-pass `PrettyPrintProfiles` (`PlayerInput.cs:2051-2070`) and
    /// Newtonsoft's `\r\n` newlines; the float settings serialize as `f32`
    /// (c0664/c0665).
    pub fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // `Preferences.cs:129-132` — `File.SetAttributes(_path, FileAttributes.Normal)`
        // before writing, so a read-only file is still overwritten.
        if let Ok(metadata) = std::fs::metadata(path) {
            let mut permissions = metadata.permissions();
            permissions.set_readonly(false);
            std::fs::set_permissions(path, permissions)?;
        }
        let mut text = String::new();
        self.save_json()
            .write_indented(&mut text, 0)
            .map_err(std::io::Error::other)?;
        pretty_print_profiles(&mut text);
        std::fs::write(path, text)?;
        // `Preferences.cs:141` — `File.SetAttributes(_path, FileAttributes.Normal)`.
        let mut permissions = std::fs::metadata(path)?.permissions();
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions)
    }

    /// `Main.cs:4881` → `PlayerInput.Load` (`:780-818`). A missing file or
    /// malformed JSON keeps the registry as seeded — the C# `Load` then exits
    /// on its `dictionary.Count > 0` guard.
    pub fn load_from(&mut self, path: &std::path::Path) -> std::io::Result<()> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        // `Preferences.cs:78` — `File.ReadAllText` uses a BOM-detecting
        // `StreamReader`, which strips a leading UTF-8 BOM; `serde_json` rejects
        // the U+FEFF as a syntax error, so strip it here.
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
            return Ok(());
        };
        self.load_value(&value);
        Ok(())
    }

    /// A08-0073 — `Main.LoadSettings`'s pre-1.3 block (`Main.cs:4840-4879`):
    /// the 20 `config.json` `Key*` values replace the Keyboard KeyStatus rows
    /// of the boot `CurrentProfile` ("Custom") BEFORE `PlayerInput.Load`
    /// (`:4881`) can swap the registry for `input profiles.json`.
    pub fn apply_pre_1_3_keyboard_binds(&mut self, binds: &[(&str, &str)]) {
        let current = self.current_mut();
        for (trigger, key) in binds {
            if let Some(list) = current.input_modes[0].get_mut(*trigger) {
                list.clear();
                list.push((*key).to_string());
            }
        }
    }

    /// A08-0073 — `PlayerInput.ManageVersion_1_3` (`PlayerInput.cs:820-856`):
    /// for each `Key*` row present in `config.json` (`Some`), write its value
    /// into `Profiles["Custom"]`'s Keyboard AND KeyboardUI KeyStatus. An
    /// absent "Custom" profile is skipped (the C# KeyNotFoundException is
    /// swallowed by `Main.LoadSettings` `:4884-4890`).
    pub fn manage_version_1_3(&mut self, rows: &[(&str, Option<&str>)]) {
        let Some(custom) = self.profiles.iter_mut().find(|p| p.name == "Custom") else {
            return;
        };
        for (trigger, value) in rows {
            let Some(value) = value else { continue };
            for slot in [0usize, 1] {
                if let Some(list) = custom.input_modes[slot].get_mut(*trigger) {
                    list.clear();
                    list.push(value.to_string());
                }
            }
        }
    }
}

/// `UILinksInitializer.HandleSliderHorizontalInput`
/// (`UILinksInitializer.cs:86-91`): the gamepad slider step. `stick_x` is
/// `PlayerInput.GamepadThumbstickLeft.X` passed in (the port has no gamepad
/// poll yet — Stage-1 exclusion — so the caller supplies it, 0 at rest).
/// Defaults: `deadZone = 0.2`, `sensitivity = 0.5` (the sp18/sp19 rows use
/// the 4-arg form).
pub fn handle_slider_horizontal_input(
    current_value: f32,
    min: f32,
    max: f32,
    dead_zone: f32,
    sensitivity: f32,
    stick_x: f32,
) -> f32 {
    // `:89` — inside the deadzone the step is 0; outside it lerps
    // 0..sensitivity/60 by the normalized overshoot, signed.
    let x = if !(stick_x < -dead_zone) && !(stick_x > dead_zone) {
        0.0
    } else {
        let t = (stick_x.abs() - dead_zone) / (1.0 - dead_zone);
        (sensitivity / 60.0) * t * stick_x.signum()
    };
    // `:90` — MathHelper.Clamp is the `if (value > max) … else if (value < min)`
    // form, which passes NaN through; `f32::min`/`max` would instead map NaN to
    // a range end, so spell it out for exact parity.
    let v = (current_value - min) / (max - min) + x;
    let frac = if v > 1.0 {
        1.0
    } else if v < 0.0 {
        0.0
    } else {
        v
    };
    frac * (max - min) + min
}

/// `GlyphTagHandler.GlyphStyle` (`GlyphTagHandler.cs:156` `DefaultGlyphStyle`,
/// `:158` the static field): default -1 (auto). The style button cycles ++ then
/// wraps `> 2 → -1` (`UIManageControls.cs:914-921`).
pub const DEFAULT_GLYPH_STYLE: i32 = -1;

/// `controllerGlyphButtonClick` (`UIManageControls.cs:914-921`).
pub fn cycle_glyph_style(style: i32) -> i32 {
    let next = style + 1;
    if next > 2 { -1 } else { next }
}

/// `controllerGlyphStyle` (`UIManageControls.cs:903-912`): the button's
/// label key — -1 Auto, 1 PlayStation, 2 Switch, anything else (0) Xbox.
pub fn glyph_style_key(style: i32) -> &'static str {
    match style {
        -1 => "UI.ControllerGlyphAuto",
        1 => "UI.ControllerGlyphPlayStation",
        2 => "UI.ControllerGlyphSwitch",
        _ => "UI.ControllerGlyphXbox",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Initialize` (`PlayerInput.cs:730-757`): five profiles, four originals,
    /// "Custom" selected and Redigit-seeded; the Custom keyboard Jump is
    /// Space and the gamepad Grapple is B (Redigit, not Yoraiz0r).
    #[test]
    fn the_registry_boots_like_player_input_initialize() {
        let r = ProfileRegistry::new();
        assert_eq!(r.profiles.len(), 5);
        assert_eq!(r.originals.len(), 4);
        assert_eq!(r.selected, "Custom");
        assert_eq!(r.current().keys(InputMode::Keyboard, "Jump"), ["Space"]);
        assert_eq!(r.current().keys(InputMode::XBoxGamepad, "Grapple"), ["B"]);
        // SetupKeys seeded every trigger, even unbound ones.
        assert_eq!(r.current().input_modes[0].len(), KNOWN_TRIGGERS.len());
        assert!(r.current().keys(InputMode::Keyboard, "Dash").is_empty());
        // The two-add triggers keep their order.
        assert_eq!(r.current().keys(InputMode::KeyboardUi, "MouseLeft"), ["Mouse1", "Space"]);
        assert_eq!(r.current().keys(InputMode::XBoxGamepadUi, "Inventory"), ["B", "Y"]);
    }

    /// The preset differences (`Reset`'s gamepad arms): Yoraiz0r moves
    /// Grapple to LeftShoulder and adds RadialHotbar; the Consoles use the
    /// DpadRadial family and QuickMount=Back; Yoraiz0r's UI Inventory is Y
    /// only while Redigit's is B+Y.
    #[test]
    fn the_preset_tables_keep_their_per_preset_differences() {
        let r = ProfileRegistry::new();
        let yor = &r.profiles[1];
        assert_eq!(yor.keys(InputMode::XBoxGamepad, "Grapple"), ["LeftShoulder"]);
        assert_eq!(yor.keys(InputMode::XBoxGamepad, "RadialHotbar"), ["RightShoulder"]);
        assert!(yor.keys(InputMode::XBoxGamepad, "LockOn").is_empty());
        assert_eq!(yor.keys(InputMode::XBoxGamepadUi, "Inventory"), ["Y"]);
        assert_eq!(yor.keys(InputMode::XBoxGamepadUi, "LockOn"), ["B"]);
        let ps = &r.profiles[2];
        assert_eq!(ps.keys(InputMode::XBoxGamepad, "MouseLeft"), ["RightShoulder"]);
        assert_eq!(ps.keys(InputMode::XBoxGamepad, "DpadRadial1"), ["DPadUp"]);
        assert!(ps.keys(InputMode::XBoxGamepad, "DpadSnap1").is_empty());
        let xb = &r.profiles[3];
        assert_eq!(xb.keys(InputMode::XBoxGamepad, "Grapple"), ["LeftTrigger"]);
        assert_eq!(xb.keys(InputMode::XBoxGamepad, "HotbarMinus"), ["LeftShoulder"]);
        // The Console UI twins are identical.
        assert_eq!(ps.input_modes[3], xb.input_modes[3]);
        // The keyboard arm is shared by all four presets.
        assert_eq!(r.profiles[0].input_modes[0], r.profiles[3].input_modes[0]);
    }

    /// `profileButtonClick` (`UIManageControls.cs:923-934`): the cycle walks
    /// the insertion order and wraps Custom → Redigit's Pick.
    #[test]
    fn the_profile_button_cycles_and_wraps() {
        let mut r = ProfileRegistry::new();
        r.cycle_profile(); // Custom (index 4) wraps to 0
        assert_eq!(r.selected, "Redigit's Pick");
        r.cycle_profile();
        assert_eq!(r.selected, "Yoraiz0r's Pick");
        // GetCopyableProfileName: originals copy from themselves, Custom
        // falls back to Redigit's Pick.
        assert_eq!(r.copyable_profile_name(), "Yoraiz0r's Pick");
        r.set_selected_profile("Custom");
        assert_eq!(r.copyable_profile_name(), "Redigit's Pick");
        r.set_selected_profile("Not A Profile");
        assert_eq!(r.selected, "Custom", "SetSelectedProfile ignores unknown names");
    }

    /// The reset rows (`CopyKeysFrom` `:338-348` + the key lists): a rebind
    /// is undone by sp9, the hotbar/map lists are disjoint, sp12 copies BOTH
    /// gamepad modes, sp13 copies fields not keys.
    #[test]
    fn the_reset_rows_copy_the_source_lists() {
        let mut r = ProfileRegistry::new();
        let redigit = r.original("Redigit's Pick").clone();
        {
            let cur = r.current_mut();
            cur.input_modes[0].get_mut("Jump").unwrap().clear();
            cur.input_modes[0].get_mut("Jump").unwrap().push("Z".into());
            cur.inventory_move_cd = 12;
            cur.triggers_deadzone = 0.9;
        }
        let mode = InputMode::Keyboard;
        let source = redigit.clone();
        r.current_mut().copy_gameplay_settings_from(&source, mode);
        assert_eq!(r.current().keys(mode, "Jump"), ["Space"]);
        assert_eq!(r.current().inventory_move_cd, 12, "sp9 copies keys only");
        r.current_mut().copy_gamepad_advanced_settings_from(&source, mode);
        assert_eq!(r.current().inventory_move_cd, 6);
        assert_eq!(r.current().triggers_deadzone, 0.3);
        // sp12: the radial family lands in both gamepad modes.
        let ps = r.original("Console (Playstation)").clone();
        r.current_mut().copy_gamepad_settings_from(&ps, mode);
        assert_eq!(r.current().keys(InputMode::XBoxGamepad, "DpadRadial2"), ["DPadRight"]);
        assert_eq!(r.current().keys(InputMode::XBoxGamepadUi, "DpadRadial4"), ["DPadLeft"]);
    }

    /// The sp1/sp2 statuses (`UsingDpadMovekeys`/`UsingDpadHotbar`): the
    /// Redigit seed binds the Snap family in both modes (sp1 on, sp2 off);
    /// the Console seed binds Radial (sp2 on, sp1 off).
    #[test]
    fn the_dpad_toggle_statuses_read_both_gamepad_modes() {
        let r = ProfileRegistry::new();
        assert!(r.profiles[0].using_dpad_movekeys());
        assert!(!r.profiles[0].using_dpad_hotbar());
        assert!(!r.profiles[2].using_dpad_movekeys());
        assert!(r.profiles[2].using_dpad_hotbar());
        // One missing direction in ONE mode breaks the chain.
        let mut p = r.profiles[0].clone();
        p.input_modes[3].get_mut("DpadSnap4").unwrap().clear();
        assert!(!p.using_dpad_movekeys());
    }

    /// `HandleSliderHorizontalInput` (`:86-91`): inside the deadzone nothing
    /// moves; a full-deflection stick steps sensitivity/60 per call toward
    /// the clamp; the value never leaves [min, max].
    #[test]
    fn the_slider_step_deadzones_and_clamps() {
        // At rest the value is unchanged (but re-emitted through the clamp).
        assert_eq!(handle_slider_horizontal_input(0.3, 0.0, 0.95, 0.2, 0.35, 0.0), 0.3);
        // Inside the deadzone: no step.
        assert_eq!(handle_slider_horizontal_input(0.3, 0.0, 0.95, 0.2, 0.35, 0.19), 0.3);
        // Full right deflection: (0.35/60) * (1-0.2)/(1-0.2) = 0.35/60 of the range.
        let stepped = handle_slider_horizontal_input(0.0, 0.0, 1.0, 0.2, 0.5, 1.0);
        assert!((stepped - 0.5 / 60.0).abs() < 1e-6, "got {stepped}");
        // Negative stick steps down and clamps at min.
        assert_eq!(handle_slider_horizontal_input(0.0, 0.0, 1.0, 0.2, 0.5, -1.0), 0.0);
        // Top clamp.
        assert_eq!(handle_slider_horizontal_input(1.0, 0.0, 1.0, 0.2, 0.5, 1.0), 1.0);
    }

    /// The cycle rings: pan Hold→Click→OnAlways→OffAlways→Hold
    /// (`Utils.cs:159-176`), dash two-state (`UIManageControls.cs:651-666`),
    /// glyph -1→0→1→2→-1 (`:914-921`) with the label keys (`:903-912`).
    #[test]
    fn the_cycle_rings_walk_their_source_orders() {
        let mut m = ButtonControlMode::Hold;
        for expect in [ButtonControlMode::Click, ButtonControlMode::OnAlways, ButtonControlMode::OffAlways, ButtonControlMode::Hold] {
            m = cycle_control_off_on_click_hold(m);
            assert_eq!(m, expect);
        }
        assert_eq!(cycle_dash_control(DashPreference::AllowDoubleTap), DashPreference::OnlyThroughHotkeys);
        assert_eq!(cycle_dash_control(DashPreference::OnlyThroughHotkeys), DashPreference::AllowDoubleTap);
        let mut g = DEFAULT_GLYPH_STYLE;
        for expect in [0, 1, 2, -1] {
            g = cycle_glyph_style(g);
            assert_eq!(g, expect);
        }
        assert_eq!(glyph_style_key(-1), "UI.ControllerGlyphAuto");
        assert_eq!(glyph_style_key(0), "UI.ControllerGlyphXbox");
        assert_eq!(glyph_style_key(1), "UI.ControllerGlyphPlayStation");
        assert_eq!(glyph_style_key(2), "UI.ControllerGlyphSwitch");
    }

    /// c5747/c5748 — `PlayerInputProfile.Load` keeps an out-of-range persisted
    /// PanControl raw (`PlayerInputProfile.cs:194-201`), `Save` writes it back
    /// (`:227-228`), and only the cycle resets it to Hold (`Utils.cs:163-165`).
    #[test]
    fn out_of_range_pan_control_is_preserved_until_cycled() {
        let mut p = PlayerInputProfile::new("Custom");
        p.initialize(PresetProfiles::None);
        let saved = serde_json::json!({
            "Settings": {
                "Gamepad - PanControl": 4,
                "Mouse And Keyboard - PanControl": -1,
            }
        });
        assert!(p.load_value(&saved));
        assert_eq!(p.pan_control_gamepad, ButtonControlMode::Unknown(4));
        assert_eq!(p.pan_control_keyboard, ButtonControlMode::Unknown(-1));
        let again = p.save_value();
        assert_eq!(again["Settings"]["Gamepad - PanControl"], 4);
        assert_eq!(again["Settings"]["Mouse And Keyboard - PanControl"], -1);
        assert_eq!(
            cycle_control_off_on_click_hold(ButtonControlMode::Unknown(4)),
            ButtonControlMode::Hold
        );
    }

    /// `PlayerInput.Save/Load` (`:769-818`): a registry round-trips through its
    /// saved object — `Selected Profile` plus one `PlayerInputProfile.Save`
    /// object per name (`PlayerInputProfile.cs:210-236` / `:81-208`) — and the
    /// load leaves `OriginalProfiles` alone.
    #[test]
    fn the_registry_round_trips_through_its_saved_object() {
        let before = ProfileRegistry::new();
        let saved = before.save_value();
        assert_eq!(saved["Selected Profile"], "Custom");
        let mut after = ProfileRegistry::new();
        assert!(after.load_value(&saved));
        assert_eq!(after.selected, before.selected);
        assert_eq!(after.profiles.len(), before.profiles.len());
        assert_eq!(after.originals.len(), 4, "Load leaves OriginalProfiles alone");
        assert_eq!(after.current().keys(InputMode::Keyboard, "Jump"), ["Space"]);
        assert_eq!(after.current().keys(InputMode::XBoxGamepadUi, "Inventory"), ["B", "Y"]);
        assert_eq!(after.current().triggers_deadzone, before.current().triggers_deadzone);
        // An empty object keeps the fresh-boot registry (the C#
        // `dictionary.Count > 0` guard).
        let mut untouched = ProfileRegistry::new();
        untouched.set_selected_profile("Yoraiz0r's Pick");
        assert!(!untouched.load_value(&serde_json::Value::Object(serde_json::Map::new())));
        assert_eq!(untouched.selected, "Yoraiz0r's Pick");
    }

    /// c0664 — `PlayerInputProfile.Save` boxes the six settings as `float`
    /// (`PlayerInputProfile.cs:217-226`), which Newtonsoft prints as the short
    /// decimal (`0.3`/`0.2`/`0.25`/`0.4`/`0.0`), not the f32→f64 widening
    /// artifact (`0.30000001192092896`). `save_to` keeps them `f32`.
    #[test]
    fn save_to_writes_the_f32_settings_without_f64_widening() {
        let dir = crate::test_world_helpers::test_scratch("input-profiles-f32");
        let path = dir.join(INPUT_PROFILES_FILE_NAME);
        let r = ProfileRegistry::new();
        r.save_to(&path).expect("the profiles write");
        let text = std::fs::read_to_string(&path).expect("the profiles read");
        assert!(
            text.contains("\"Gamepad - TriggersDeadzone\": 0.3,"),
            "boxed float 0.3f (`PlayerInputProfile.cs:225`)"
        );
        assert!(text.contains("\"Gamepad - InterfaceDeadzoneX\": 0.2,"));
        assert!(text.contains("\"Gamepad - LeftThumbstickDeadzoneX\": 0.25,"));
        assert!(text.contains("\"Gamepad - LeftThumbstickDeadzoneY\": 0.4,"));
        assert!(
            text.contains("\"Gamepad - RightThumbstickDeadzoneX\": 0.0,"),
            "Newtonsoft EnsureDecimalPlace keeps 0.0"
        );
        assert!(!text.contains("0.30000001192092896"));
        assert!(!text.contains("0.20000000298023224"));
        // The round-trip still reads the same f32 values back (`:186-193`).
        let mut loaded = ProfileRegistry::new();
        loaded.load_from(&path).expect("the profiles load");
        assert_eq!(loaded.current().triggers_deadzone, 0.3);
        assert_eq!(loaded.current().interface_deadzone_x, 0.2);
        assert_eq!(loaded.current().left_thumbstick_deadzone_x, 0.25);
        assert_eq!(loaded.current().left_thumbstick_deadzone_y, 0.4);
        assert_eq!(loaded.current().right_thumbstick_deadzone_x, 0.0);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c0665 — `Preferences.Save` runs `PrettyPrintProfiles`
    /// (`PlayerInput.cs:2051-2070`) on the indented JSON
    /// (`Preferences.cs:135-140`): nested opening braces move to their own
    /// line at the key's indentation, arrays collapse to one line with `", "`
    /// separators, and the newlines stay `\r\n`.
    #[test]
    fn save_to_runs_the_pretty_print_profiles_crlf_pipeline() {
        let dir = crate::test_world_helpers::test_scratch("input-profiles-pretty");
        let path = dir.join(INPUT_PROFILES_FILE_NAME);
        let r = ProfileRegistry::new();
        r.save_to(&path).expect("the profiles write");
        let text = std::fs::read_to_string(&path).expect("the profiles read");
        assert!(text.starts_with("{\r\n  \"Selected Profile\": \"Custom\",\r\n"));
        assert!(
            text.contains("\"Custom\": \r\n  {\r\n    \"Last Launched Version\": 329,\r\n"),
            "the profile brace moves to its own line (`PlayerInput.cs:2056-2062`)"
        );
        assert!(
            text.contains("\"Settings\": \r\n    {\r\n      \"Edittable\": true,\r\n"),
            "the Settings brace keeps the four-space key indent"
        );
        assert!(
            text.contains("\"Mouse And Keyboard\": \r\n    {\r\n      \""),
            "the preference map uses the same nested-object form"
        );
        assert!(
            text.contains("\"MouseLeft\": [\"Mouse1\", \"Space\"]"),
            "the array collapses with `\", \"` separators (`:2064-2069`)"
        );
        assert!(!text.contains("[\r\n"), "no array keeps its multi-line form");
        assert!(
            text.split("\r\n").all(|line| !line.contains('\n')),
            "every newline is CRLF (the C# split is on `\\r\\n`, `:2053`)"
        );
        assert!(!text.ends_with('\n'), "no trailing newline, like File.WriteAllText");
        assert!(text.ends_with("}\r\n}"), "the outer object closes raw");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c5749/c5750/c5751 — `Preferences.Save` resets a read-only file to
    /// Normal before and after writing (`Preferences.cs:129-141`), the key
    /// maps serialize in `KnownTriggers` order (`KeyConfiguration.cs:76-91`),
    /// and `File.ReadAllText` strips a UTF-8 BOM (`Preferences.cs:78`).
    #[test]
    fn save_and_load_match_preferences_attributes_order_and_bom() {
        let dir = crate::test_world_helpers::test_scratch("input-profiles-audit");
        let path = dir.join(INPUT_PROFILES_FILE_NAME);
        let r = ProfileRegistry::new();
        r.save_to(&path).expect("the profiles write");
        let text = std::fs::read_to_string(&path).expect("the profiles read");
        let kb = text
            .split("\"Mouse And Keyboard\": \r\n    {\r\n      ")
            .nth(1)
            .unwrap_or("");
        assert!(kb.starts_with("\"MouseLeft\""), "KnownTriggers order: MouseLeft first");
        assert!(
            kb.find("\"Jump\"").unwrap() < kb.find("\"Hotbar1\"").unwrap(),
            "Jump precedes Hotbar1, not alphabetical order"
        );
        // A UTF-8 BOM loads like `File.ReadAllText` (`StreamReader` strips it).
        let bom_path = dir.join("bom-profiles.json");
        std::fs::write(&bom_path, format!("\u{feff}{text}")).expect("the bom write");
        let mut loaded = ProfileRegistry::new();
        loaded.profiles.clear();
        loaded.load_from(&bom_path).expect("the bom load");
        assert_eq!(loaded.profiles.len(), r.profiles.len(), "BOM file is not dropped");
        // A read-only file still saves and comes back non-read-only.
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions).expect("mark read-only");
        r.save_to(&path).expect("read-only file is reset to Normal before writing");
        assert!(!std::fs::metadata(&path).unwrap().permissions().readonly());
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A08-0241 — `PlayerInputProfile.Load` reads `Last Launched Version`
    /// with `(int)(long)value` (`PlayerInputProfile.cs:93-97`): a missing key
    /// is 0 (pre-190 path), a present non-integer throws in C# before any
    /// read/migration, so it must not run the legacy re-seeds with version 0.
    #[test]
    fn a08_0241_non_integer_version_does_not_run_load_migrations() {
        let mut p = PlayerInputProfile::new("Broken");
        p.initialize(PresetProfiles::None);
        let saved = serde_json::json!({
            "Last Launched Version": 329.0,
            "Mouse And Keyboard": {"ViewZoomIn": ["F9"], "Loadout1": ["F5"]},
            "Mouse And Keyboard UI": {"MouseLeft": ["Mouse2"]}
        });
        assert!(!p.load_value(&saved), "a float version is rejected like the C# cast throw");
        assert!(p.keys(InputMode::Keyboard, "ViewZoomIn").is_empty(), "no preferences read / re-seed");
        assert!(p.keys(InputMode::Keyboard, "Loadout1").is_empty());
        assert!(p.keys(InputMode::KeyboardUi, "MouseLeft").is_empty());
        // A string version is rejected the same way.
        let string_version = serde_json::json!({
            "Last Launched Version": "329",
            "Mouse And Keyboard": {"ViewZoomIn": ["F9"]}
        });
        assert!(!p.load_value(&string_version));
        assert!(p.keys(InputMode::Keyboard, "ViewZoomIn").is_empty());
        // Registry-level load skips the malformed profile and keeps the boot seed.
        let mut registry = ProfileRegistry::new();
        let file = serde_json::json!({
            "Selected Profile": "Custom",
            "Custom": {
                "Last Launched Version": 329.0,
                "Mouse And Keyboard": {"Jump": ["Z"]}
            }
        });
        assert!(!registry.load_value(&file));
        assert_eq!(registry.current().keys(InputMode::Keyboard, "Jump"), ["Space"]);
        assert!(registry.current().keys(InputMode::Keyboard, "Throw").is_empty());
    }

    /// A08-0073 — `Main.LoadSettings`'s pre-1.3 block (`Main.cs:4838-4880`)
    /// seeds all 20 Keyboard rows of the boot `CurrentProfile` ("Custom") from
    /// the config `Key*` values (a fresh config binds Throw = T), then
    /// `ManageVersion_1_3` (`PlayerInput.cs:820-856`, `< 165`) copies the
    /// present rows into Custom's Keyboard AND KeyboardUI.
    #[test]
    fn a08_0073_pre_1_3_key_binds_seed_the_custom_profile() {
        let settings = crate::settings::Settings::default();
        let rows = settings.legacy_pre_1_3_profile_binds();
        assert_eq!(rows.len(), 20);
        assert_eq!(rows[5], ("Throw", "T".to_string(), false), "fresh config default: Throw = T");
        assert_eq!(rows[10], ("Grapple", "E".to_string(), false));
        assert_eq!(rows[19], ("MapAlphaDown", "PageDown".to_string(), false));
        let mut registry = ProfileRegistry::new();
        assert!(registry.current().keys(InputMode::Keyboard, "Throw").is_empty());
        if settings.last_launched_version <= 162 {
            let keyboard: Vec<(&str, &str)> = rows.iter().map(|(t, k, _)| (*t, k.as_str())).collect();
            registry.apply_pre_1_3_keyboard_binds(&keyboard);
        }
        assert_eq!(registry.current().keys(InputMode::Keyboard, "Throw"), ["T"]);
        assert_eq!(registry.current().keys(InputMode::Keyboard, "Grapple"), ["E"]);
        // Fresh install has no config Key* rows present: ManageVersion_1_3
        // leaves Custom's KeyboardUI preset alone.
        let none: Vec<(&str, Option<&str>)> =
            rows.iter().map(|(t, _, present)| (*t, (*present).then_some("X"))).collect();
        registry.manage_version_1_3(&none);
        assert_eq!(registry.current().keys(InputMode::KeyboardUi, "Up"), ["W", "Up"]);
        assert!(registry.current().keys(InputMode::KeyboardUi, "Throw").is_empty());
        // A pre-1.3 config carrying KeyUp/KeyThrowItem: ManageVersion_1_3
        // writes both modes of Custom; missing rows stay untouched.
        let present: Vec<(&str, Option<&str>)> = vec![("Up", Some("I")), ("Throw", Some("G"))];
        registry.manage_version_1_3(&present);
        assert_eq!(registry.current().keys(InputMode::Keyboard, "Up"), ["I"]);
        assert_eq!(registry.current().keys(InputMode::KeyboardUi, "Up"), ["I"]);
        assert_eq!(registry.current().keys(InputMode::Keyboard, "Throw"), ["G"]);
        assert_eq!(registry.current().keys(InputMode::KeyboardUi, "Throw"), ["G"]);
        assert_eq!(registry.current().keys(InputMode::KeyboardUi, "Down"), ["S", "Down"]);
        // A registry whose loaded profiles have no "Custom" skips the pass.
        let mut no_custom = ProfileRegistry::new();
        no_custom.profiles.retain(|p| p.name != "Custom");
        no_custom.selected = "Redigit's Pick".to_string();
        no_custom.manage_version_1_3(&present);
        assert_eq!(no_custom.current().keys(InputMode::Keyboard, "Up"), ["W"]);
    }
}
