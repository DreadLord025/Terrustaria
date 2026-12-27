//! The menu screens' row tables — [`Menu::items`]'s one `Main.DrawMenu`
//! arm per page (A7: extracted from `menu.rs`), plus the vanilla row-name
//! constants the screens and their toggles share.

use super::actions::{Act, Action, Toggle};
use super::{Item, Layout, Menu, Page};

/// The connecting overlay's layout (`Main.cs:49948-49958`): `num2 = 300`
/// over the vanilla `num4 = 80` default (`Main.cs:49767`), not the current
/// page's layout.
pub(super) const CONNECTING_LAYOUT: Layout = Layout { y0: 300.0, row: 80.0, scale: 1.0 };

/// The menuMode 27 `Lang.menu` indices (`Main.cs:51875-51888`):
/// `[74]..[85]`, `[120]`, `[130]`.
const KEYBIND_MENU: [usize; 14] = [74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 120, 130];

/// The menuMode 272727 `Lang.menu` indices (`Main.cs:51785-51790`):
/// `[106]..[111]`.
const MAP_KEY_MENU: [usize; 6] = [106, 107, 108, 109, 110, 111];

/// The nine `MinimapFrameManager` option keys in `CreateAndAdd` order
/// (`MinimapFrameManager.cs:25-33`) — the same order as
/// `ui::minimap::FRAME_STYLES`, so the stored key stays the live renderer's
/// input (`main.rs` maps it through `ui::minimap::style_index`).
pub(crate) const MINIMAP_FRAME_KEYS: [&str; 9] = [
    "Default",
    "Golden",
    "Remix",
    "Sticks",
    "StoneGold",
    "TwigLeaf",
    "Leaf",
    "Retro",
    "Valkyrie",
];

/// The six `PlayerResourceSetsManager` set keys in load order
/// (`PlayerResourceSetsManager.cs:42-47`).
pub(crate) const RESOURCE_SET_KEYS: [&str; 6] = [
    "New",
    "Default",
    "HorizontalBarsWithFullText",
    "HorizontalBarsWithText",
    "HorizontalBars",
    "NewWithText",
];

/// The `UI.HealthManaStyle_*` values (`en-US.json`), keyed by the set key —
/// the menuMode 1112 row composes `UI.SelectHealthStyle` with
/// `ActiveSetKeyName` (`Main.cs:51314-51316`).
/// The stored `SelectionHolder` key name as the `UI.HealthManaStyle_{key}`
/// json key spells it (the label lookup, not the human text).
fn resource_set_label_name(key: &str) -> &str {
    if RESOURCE_SET_KEYS.contains(&key) {
        key
    } else {
        RESOURCE_SET_KEYS[0]
    }
}

/// `SelectionHolder.CycleSelection` (`SelectionHolder.cs:44-58`) and its
/// `CycleResourceSet` twin (`PlayerResourceSetsManager.cs:84-101`): walk the
/// options, remember the last one *before* the active selection and activate
/// it — the cycle runs **backwards** through the registration order, and the
/// first option wraps to the last (`lastFrame == null -> Values.Last()`). An
/// unknown current key normalizes to the first option first
/// (`SetActiveFrame(string)`, `SelectionHolder.cs:67-78`), which also wraps to
/// the last.
pub(crate) fn cycle_previous(order: &[&str], current: &str) -> String {
    match order.iter().position(|key| *key == current) {
        Some(0) | None => order[order.len() - 1].to_string(),
        Some(i) => order[i - 1].to_string(),
    }
}

/// The `Main.cUp..cMount` defaults (`Main.cs:2161-2187`), restored by
/// `ResetKeyBindings` (`Main.cs:53909-53925`).
pub(super) fn default_keybinds() -> [String; 14] {
    // The one table (`Main.cs:51866-51870` menuMode 27 row order) —
    // `crate::input_map` owns it so the Reset row and the input pass cannot
    // drift.
    crate::input_map::default_binds()
}

/// The `Main.cMap*` defaults (`Main.cs:2233-2243`), restored inline by the
/// menuMode 272727 Reset row (`Main.cs:51809-51819`).
pub(super) fn default_map_binds() -> [String; 6] {
    crate::input_map::default_map_binds()
}


/// The menuMode 131 Accept gate (`Main.cs:52283-52301`): `array2[2]` stays
/// `true` unless `Convert.ToInt32(Main.getPort)` lands in `1..=65535`.
/// `Convert.ToInt32` accepts surrounding whitespace and a sign
/// (`NumberStyles.Integer`), so the port trims before parsing.
pub(super) fn port_is_valid(text: &str) -> bool {
    parse_port(text).is_some()
}

/// The parsed port when `Convert.ToInt32(Main.getPort)` lands in
/// `1..=65535` (`Main.cs:52289-52293`). `OnSubmitServerPort` connects on the
/// parsed INTEGER (`Netplay.ListenPort = ushort.Parse(candidatePort)`,
/// `Main.cs:53448-53455`), so the join address is built from this value —
/// never from the raw text (`" 5 "` would make `to_socket_addrs` reject
/// `"host: 5 "`).
pub(super) fn parse_port(text: &str) -> Option<u16> {
    text.trim()
        .parse::<i32>()
        .ok()
        .filter(|port| *port > 0 && *port <= 65535)
        .map(|port| port as u16)
}

/// The password row text of the menuMode 30/31 screens
/// (`Main.cs:50036-50044` / `:49913-49921`): the raw `Netplay.ServerPassword`,
/// or one `*` per UTF-16 code unit while `Main.HidePassword` (`Main.cs:274`)
/// is set — the C# loop counts `Netplay.ServerPassword.Length`, the number of
/// UTF-16 code units, not Unicode scalar values — before the blinker suffix
/// is appended.
fn password_display(m: &Menu) -> String {
    let value = match m.page {
        Page::HostPassword => &m.server_password,
        _ => &m.join_password,
    };
    if m.settings.hide_password {
        "*".repeat(value.encode_utf16().count())
    } else {
        value.clone()
    }
}

/// `Lang.menu[index].Value` for a bind row (`Main.cs:51875-51888`,
/// `:51785-51790`). A missing key stays the bare `LegacyMenu.N` key, like
/// `LanguageManager.GetTextValue` (`LanguageManager.cs:458-465`).
fn bind_row_prefix(index: usize) -> String {
    crate::lang::menu(index)
}

/// `Main.DrawMenu`'s on/off row label pair, shared by the settings arms.
/// The `GameUI.Enabled`/`GameUI.Disabled`-style key a two-state format row's
/// `{0}` argument resolves to.
fn on_off_key(b: bool, on: &'static str, off: &'static str) -> &'static str {
    if b { on } else { off }
}

fn on_off(b: bool, on: &str, off: &str) -> String {
    if b { on.to_string() } else { off.to_string() }
}

/// One line of the credits page's author list — the `LocalizedTextSegment`s
/// the vanilla credits roll scrolls (`CreditsRollComposer.cs:278-291`).
/// `title` marks a category row (`…_Creator.1`), which
/// is the category name itself in the resource files.
/// `category` is the index into [`CREDITS_CATEGORY_KEYS`]: the timeline groups
/// rows by this index, not by `title` (A08-0255).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CreditsLine {
    pub text: String,
    pub title: bool,
    pub category: usize,
}

/// The `CreditsRollCategory_*` keys in `CreditsRollComposer.FillSegments`
/// order (`CreditsRollComposer.cs:75-121`). Each category's `Language.FindAll`
/// filter is `key + "."` (`:282`); row `1` is the category caption and the
/// rest are the names. `Dialog`/`Playtesting`/`Localization` are the long
/// tables, so the page scrolls them like the original roll.
pub(super) const CREDITS_CATEGORY_KEYS: [&str; 18] = [
    "CreditsRollCategory_Creator",                 // `:75`
    "CreditsRollCategory_ExecutiveProducer",       // `:78`
    "CreditsRollCategory_Designer",                // `:81`
    "CreditsRollCategory_Programming",             // `:84`
    "CreditsRollCategory_Graphics",                // `:87`
    "CreditsRollCategory_Music",                   // `:91`
    "CreditsRollCategory_Sound",                   // `:94`
    "CreditsRollCategory_Dialog",                  // `:97`
    "CreditsRollCategory_QualityAssurance",        // `:100`
    "CreditsRollCategory_BusinessDevelopment",     // `:104`
    "CreditsRollCategory_Marketing",               // `:107`
    "CreditsRollCategory_PublicRelations",         // `:110`
    "CreditsRollCategory_Webmaster",               // `:113`
    "CreditsRollCategory_Playtesting",             // `:115`
    "CreditsRollCategory_Localization",            // `:117`
    "CreditsRollCategory_SpecialThanksto",         // `:118`
    "CreditsRollCategory_Dedication",              // `:119`
    "CreditsRollCategory_EndingNotes",             // `:121`
];

/// The credits page's body rows: every `CreditsRollCategory_*` line in the
/// composer's order (`CreditsRollComposer.cs:75-121`), ending on vanilla's
/// "Thank you for playing!" (`:121`, then `num6`/`endTime` at `:161-163`).
/// The retail rows come straight from the active culture's
/// resource file through `Language.FindAll` semantics — `dialog_row` preserves
/// the file's insertion order, so `Playtesting` stays 1, 2, … 79 instead of a
/// lexical mis-sort. No name is invented here.
pub(super) fn credits_lines() -> Vec<CreditsLine> {
    let mut lines = Vec::new();
    for (category, key) in CREDITS_CATEGORY_KEYS.iter().enumerate() {
        let prefix = format!("{key}.");
        let count = crate::lang::dialog_count(&prefix);
        for i in 0..count {
            let text = crate::lang::dialog_row(&prefix, i);
            // A08-0255: every `FindAll` row counts toward the segment's
            // `array.Length * 55 - 55` (`CreditsRollComposer.cs:332-340`), even
            // an empty value; the category index (not the `title` flag) keeps
            // the `FillSegments` blocks aligned.
            lines.push(CreditsLine { text, title: i == 0, category });
        }
    }
    lines
}

impl Menu {
    /// The menuMode 14 / 15 connecting overlay (`Main.cs:49948-49985`,
    /// `:50155-50171`): the page's rows are replaced by two rows — the
    /// status line (header, `array[0] = true`, `:49951-49952`) and the
    /// Cancel row (`Lang.menu[6]`, `:49958`; slot 1 is the only active row,
    /// `:49961`). Every other click is inert (`Menu::activate`).
    fn connecting_items(&self) -> Vec<Item> {
        // `Main.cs:49951-49958`: `array9[0] = statusText`, `array[0] = true`,
        // `num11 = statusText.Split('\n').Length - 1`,
        // `array7[0] = 1f - num11 * 0.04f`, `array4[0] = num11 * -18`,
        // `array4[1] = num11 * 28`, `array9[1] = Lang.menu[6].Value`.
        // `statusText` starts as "" (`Main.cs:1254`).
        let status = self.status.clone().unwrap_or_default();
        let num11 = status.split('\n').count().saturating_sub(1) as f32;
        vec![
            Item::new(status, Act::None)
                .heading()
                .at(num11 * -18.0)
                .scaled(1.0 - num11 * 0.04),
            Item::new(crate::lang::menu(6), Act::None).at(num11 * 28.0),
        ]
    }

    /// The rows of the current screen, in `Main.DrawMenu` order.
    pub(super) fn items(&self) -> Vec<Item> {
        if self.connecting {
            return self.connecting_items();
        }
        match self.page {
            Page::Main => self.main_items(),
            Page::Settings => self.settings_items(),
            Page::General => self.general_items(),
            Page::Interface => self.interface_items(),
            Page::Video => self.video_items(),
            Page::Multiplayer => self.multiplayer_items(),
            Page::JoinIp => self.join_ip_items(),
            Page::Volume => self.volume_items(),
            Page::Parallax => self.parallax_items(),
            Page::Cursor => self.cursor_items(),
            Page::CursorColor => self.cursor_color_items(),
            Page::BorderColor => self.border_color_items(),
            Page::Resolution => self.resolution_items(),
            Page::Effects => self.effects_items(),
            Page::Language => self.language_items(),
            Page::LanguageInitial => self.language_initial_items(),
            Page::Controls => self.controls_items(),
            Page::Keybindings => self.keybindings_items(),
            Page::MapKeys => self.map_keys_items(),
            Page::JoinPort => self.join_port_items(),
            Page::HostPassword => self.host_password_items(),
            Page::JoinPassword => self.join_password_items(),
            Page::ServerSettings => self.server_settings_items(),
            Page::ConfirmDeletePlayer => self.confirm_delete_player_items(),
            Page::ConfirmDeleteWorld => self.confirm_delete_world_items(),
            Page::ConfirmDiscard => self.confirm_discard_items(),
            Page::Credits => self.credits_items(),
            Page::LoadFailedBackup => self.load_failed_backup_items(),
            Page::LoadFailedNoBackup => self.load_failed_no_backup_items(),
        }
    }

    // `menuMode == 0` (`Main.cs:50242-50326`): `num12 = 0`, `num2 = 220`,
    // `num4 = 52`, `num5 = 7` (`:50256-50259`).
    fn main_items(&self) -> Vec<Item> {
        vec![
            // `Lang.menu[12]`/`[13]`/`[131]` + `UI.ResourcePacks`, `Lang.menu[14]`,
            // `UI.Credits`, `Lang.menu[15]` (`Main.cs:50260-50325`).
            Item::new(crate::lang::menu(12), Act::Out(Action::Singleplayer)),
            Item::new(crate::lang::menu(13), Act::Nav(Page::Multiplayer)),
            // `Lang.menu[131]` (`Main.cs:50275-50281`): `menuMode = 888`,
            // `Main.MenuUI.SetState(Main.AchievementsMenu)` — the
            // achievements menu overlay (M6-ACH-2).
            Item::new(crate::lang::menu(131), Act::Out(Action::Achievements)),
            // menuMode 0 row 3 (`Main.cs:50297-50302`): the no-Steam else
            // branch — `UI.ResourcePacks` opens `OpenResourcePacksMenu(null)`
            // (W4-d84 row 5; the Steam `UI.Workshop` hub row needs Steam).
            Item::new(
                crate::lang::text("UI.ResourcePacks"),
                Act::Out(Action::ResourcePacks),
            ),
            Item::new(crate::lang::menu(14), Act::Nav(Page::Settings)),
            // Row 5 (`Main.cs:50312-50318`): `UI.Credits` sets
            // `menuMode = 3000` (`:50316-50317`); the
            // `SkyManager.Activate("CreditsRoll")` cinematic is the
            // documented deviation — the port's credits page draws the
            // world backdrop + the Back row.
            Item::new(crate::lang::text("UI.Credits"), Act::Nav(Page::Credits)),
            Item::new(crate::lang::menu(15), Act::Out(Action::Quit)),
        ]
    }

    // `menuMode == 11` (`Main.cs:51071-51139`): `num2 = 210`, `num4 = 37`,
    // `num5 = 8`, `array4[7] = 8`, every `array7` 0.75 (`:51073-51080`).
    fn settings_items(&self) -> Vec<Item> {
        vec![
            // `Lang.menu[114]`/`[210]`/`[63]`/`[65]`/`[218]`/`[219]`/`[103]`/`[5]`
            // (`Main.cs:51082-51131`).
            Item::new(crate::lang::menu(114), Act::Nav(Page::General)).scaled(0.75),
            Item::new(crate::lang::menu(210), Act::Nav(Page::Interface)).scaled(0.75),
            Item::new(crate::lang::menu(63), Act::Nav(Page::Video)).scaled(0.75),
            Item::new(crate::lang::menu(65), Act::Nav(Page::Volume)).scaled(0.75),
            // menuMode 11 row 4 (`Main.cs:51110-51115`): opens 1125
            // (`Main.cs:51680-51686` is the 1125 Back twin).
            Item::new(crate::lang::menu(218), Act::Nav(Page::Cursor)).scaled(0.75),
            // Row 5 (`Main.cs:51117-51122`): `Lang.menu[219]` opens 1127.
            Item::new(crate::lang::menu(219), Act::Nav(Page::Controls)).scaled(0.75),
            // Row 6 (`Main.cs:51124-51129`): `Lang.menu[103]` opens 1213.
            Item::new(crate::lang::menu(103), Act::Nav(Page::Language)).scaled(0.75),
            Item::new(crate::lang::menu(5), Act::Nav(Page::Main)).scaled(0.75).at(8.0),
        ]
    }

    // `menuMode == 112` (`Main.cs:51140-51235`): `num2 = 250`, `num4 = 52`,
    // `num5 = 6`, `array4[5] = 18`, every `array7` 0.78 (`:51142-51149`).
    fn general_items(&self) -> Vec<Item> {
        let s = &self.settings;
        vec![
            Item::new(on_off(s.auto_save, &crate::lang::menu(67), &crate::lang::menu(68)), Act::Toggle(Toggle::AutoSave)).scaled(0.78),
            Item::new(on_off(s.auto_pause, &crate::lang::menu(69), &crate::lang::menu(70)), Act::Toggle(Toggle::AutoPause)).scaled(0.78),
            Item::new(on_off(s.map_enabled, &crate::lang::menu(112), &crate::lang::menu(113)), Act::Toggle(Toggle::MapEnabled)).scaled(0.78),
            Item::new(on_off(s.hide_password, &crate::lang::menu(212), &crate::lang::menu(211)), Act::Toggle(Toggle::HidePassword)).scaled(0.78),
            Item::new(on_off(s.play_when_unfocused, &crate::lang::text("UI.PlayWhenUnfocusedOn"), &crate::lang::text("UI.PlayWhenUnfocusedOff")), Act::Toggle(Toggle::PlayWhenUnfocused)).scaled(0.78),
            Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).scaled(0.78).at(18.0),
        ]
    }

    // `menuMode == 1112` (`Main.cs:51236-51355`): `num2 = 210`, `num4 = 28`,
    // `num5 = 12`, `array4[11] = 16`, every `array7` 0.6 (`:51238-51245`).
    fn interface_items(&self) -> Vec<Item> {
        let s = &self.settings;
        vec![
            Item::new(on_off(s.pickup_text, &crate::lang::menu(71), &crate::lang::menu(72)), Act::Toggle(Toggle::PickupText)).scaled(0.6),
            Item::new(
                format!(
                    "{} {}",
                    crate::lang::menu(123),
                    crate::lang::menu({
                        // C# indexes `Lang.menu[124 + invasionProgressMode]`
                        // unchecked (`Main.cs:51268`): 3 reads [127], -1 reads
                        // [123]; a value below the table falls back to 0.
                        let idx = 124i32.wrapping_add(s.event_progress);
                        if idx < 0 { 0 } else { idx as usize }
                    })
                ),
                Act::Toggle(Toggle::EventProgress),
            ).scaled(0.6),
            Item::new(on_off(s.placement_preview, &crate::lang::menu(128), &crate::lang::menu(129)), Act::Toggle(Toggle::PlacementPreview)).scaled(0.6),
            Item::new(on_off(s.highlight_new_items, &crate::lang::text("LegacyInterface.117"), &crate::lang::text("LegacyInterface.116")), Act::Toggle(Toggle::HighlightNew)).scaled(0.6),
            Item::new(on_off(s.tile_grid, &crate::lang::menu(229), &crate::lang::menu(230)), Act::Toggle(Toggle::TileGrid)).scaled(0.6),
            Item::new(on_off(s.gamepad_instructions, &crate::lang::menu(242), &crate::lang::menu(241)), Act::Toggle(Toggle::GamepadInstructions)).scaled(0.6),
            // Row 6 (`Main.cs:51307-51312`): `UI.SelectMapBorder`
            // ("Minimap Border: {0}") with the active `UI.MinimapFrame_*`
            // name; the click calls `CycleSelection` with no sound. The
            // stored key feeds `ui::minimap::style_index` live, so the
            // minimap frame re-renders as the row cycles.
            Item::new(
                crate::lang::text_args(
                    "UI.SelectMapBorder",
                    &[crate::lang::text(&format!(
                        "UI.MinimapFrame_{}",
                        if MINIMAP_FRAME_KEYS.contains(&s.minimap_frame.as_str()) {
                            s.minimap_frame.as_str()
                        } else {
                            MINIMAP_FRAME_KEYS[0]
                        }
                    ))],
                ),
                Act::Toggle(Toggle::MinimapFrame),
            )
            .scaled(0.6),
            // Row 7 (`Main.cs:51314-51320`): `UI.SelectHealthStyle` with
            // `UI.HealthManaStyle_{ActiveSetKeyName}`; no click sound.
            Item::new(
                crate::lang::text_args("UI.SelectHealthStyle", &[crate::lang::text(&format!("UI.HealthManaStyle_{}", resource_set_label_name(&s.resource_sets)))]),
                Act::Toggle(Toggle::ResourceSets),
            )
            .scaled(0.6),
            // Row 8 (`Main.cs:51322-51333`): the plain `UI.Portraits*`
            // labels — the `switch`'s `_` arm reads Detailed; the click
            // runs `CycleNPCPortraitMode` (`Main.cs:41367-41386`).
            Item::new(
                crate::lang::text(match s.portrait_preference {
                    1 => "UI.PortraitsCloseUp",
                    2 => "UI.PortraitsFullBody",
                    3 => "UI.PortraitsDisabled",
                    _ => "UI.PortraitsDetailed",
                }),
                Act::Toggle(Toggle::PortraitPreference),
            )
            .scaled(0.6),
            // Row 9 (`Main.cs:51335-51339`): `BigProgressBarSystem.
            // ToggleShowText()` with no sound. The flag is stored only —
            // P4's boss bar owns the numbers rendering.
            Item::new(
                on_off(
                    s.boss_bar_text,
                    &crate::lang::text("UI.ShowBossLifeTextOn"),
                    &crate::lang::text("UI.ShowBossLifeTextOff"),
                ),
                Act::Toggle(Toggle::BossBarText),
            )
            .scaled(0.6),
            // Row 10 (`Main.cs:51341-51346`): the
            // `UI.FlashyEffectsInterfaceOn/Off` pair.
            Item::new(
                on_off(
                    s.flashy_effects_interface,
                    &crate::lang::text("UI.FlashyEffectsInterfaceOn"),
                    &crate::lang::text("UI.FlashyEffectsInterfaceOff"),
                ),
                Act::Toggle(Toggle::FlashyEffectsInterface),
            )
            .scaled(0.6),
            Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).scaled(0.6).at(16.0),
        ]
    }

    // `menuMode == 1111` (`Main.cs:51356-51465`): `num2 = 186`, `num4 = 30`,
    // ten 0.6 rows plus the `Lang.menu[5]` Back at index 10, `array4[10] = 8`
    // (`:51447-51464`). The Back row keeps the 1.0 default — only the first
    // ten `array7` entries are set to 0.6 (`array7[0..9]`) — so Back is bigger.
    fn video_items(&self) -> Vec<Item> {
        let s = &self.settings;
        vec![
            // Row 0 (`Main.cs:51360-51365`): `Lang.menu[51]` opens 111.
            Item::new(crate::lang::menu(51), Act::Nav(Page::Resolution)).scaled(0.6),
            // menuMode 1111 row 1 (`Main.cs:51367-51372`): `Lang.menu[52]`
            // opens the parallax slider (28).
            Item::new(crate::lang::menu(52), Act::Nav(Page::Parallax)).scaled(0.6),
            Item::new(crate::lang::menu(247 + s.frame_skip.min(2) as usize), Act::Toggle(Toggle::FrameSkip)).scaled(0.6),
            Item::new(crate::lang::text(match s.light_mode {
        1 => "UI.LightMode_White",
        2 => "UI.LightMode_Retro",
        3 => "UI.LightMode_Trippy",
        _ => "UI.LightMode_Color",
    }), Act::Toggle(Toggle::LightMode)).scaled(0.6),
            // `Main.cs:51388-51402`: `switch (qaStyle)` maps 0->[59], 1->[60],
            // 2->[61] and everything else (including a negative config value)
            // to [62].
            Item::new(
                crate::lang::menu(match s.quality {
                    0 => 59,
                    1 => 60,
                    2 => 61,
                    _ => 62,
                }),
                Act::Toggle(Toggle::Quality),
            )
            .scaled(0.6),
            Item::new(on_off(s.background, &crate::lang::menu(100), &crate::lang::menu(101)), Act::Toggle(Toggle::Background)).scaled(0.6),
            Item::new(on_off(s.blood, &crate::lang::menu(132), &crate::lang::menu(133)), Act::Toggle(Toggle::Blood)).scaled(0.6),
            Item::new(on_off(s.miners_wobble, &crate::lang::menu(250), &crate::lang::menu(251)), Act::Toggle(Toggle::MinersWobble)).scaled(0.6),
            Item::new(on_off(s.tiles_sway, &crate::lang::text("UI.TilesSwayInWindOn"), &crate::lang::text("UI.TilesSwayInWindOff")), Act::Toggle(Toggle::TilesSway)).scaled(0.6),
            // Row 9 (`Main.cs:51440-51445`): `UI.Effects` opens 2008.
            Item::new(crate::lang::text("UI.Effects"), Act::Nav(Page::Effects)).scaled(0.6),
            Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).at(8.0),
        ]
    }

    // Lobby Join page — the row-list STAND-IN for `UIMultiplayerLobby`'s Join
    // category (DEVIATION AUDIT 3 c0753, AUDIT 4 c6657/c6658). C# 1.4.6.2 has
    // no `DrawMenu` arm for mode 12: the main-menu row `Lang.menu[13]` sets
    // `menuMode = 12` (`Main.cs:50268-50273`), whose arm
    //   `LoadPlayers(); menuMultiplayer = true;
    //    ClearPendingPlayerSelectCallbacks();
    //    _pendingCharacterSelect = OpenMPLobbyUI_SetJoinPage; menuMode = 1;`
    //   (`Main.cs:52047-52054`)
    // redirects into the character select; picking a player runs the pending
    // callback (`SelectPlayer`, `Main.cs:68058-68063`), i.e.
    // `OpenMPLobbyUI_SetJoinPage` (`Main.cs:53754-53759` → `menuMode = 888`,
    // `_multiplayerLobby` in the Join category). The port routes the row
    // through that transition (`Action::Multiplayer` → `begin_multiplayer` →
    // `FrontScreen::CharSelect` with `App.pending_mp_join`); this page is the
    // stand-in for the lobby state, reached only from that callback.
    //
    // The rows are the 1.4.6.2 lobby's OWN controls (`UIMultiplayerLobby.cs`,
    // `OnInitialize` `:1434-1521` + `RefreshGames` `:1275-1289`), not a
    // removed pre-1.4.6.2 table (`Lang.menu[146]`/`[145]`/`[88]` have no
    // 1.4.6.2 references):
    //   0 title   `Lang.menu[13]` panel (`:1488`);
    //   1 notice  `Crossplay.NoGameToJoin` (`:1461`; set when the server list
    //             is empty, `:1283` — the port browses no servers);
    //   2 Connect `UI.Connect` (`:1505`) → `ConnectClick` (`:1522-1529`):
    //             `PlaySound(10)`, `getIP = ""`, `getPort = "7777"`,
    //             `ServerPassword = ""`, `OpenMPConnect()` (`:53775-53780` →
    //             `UIMultiplayerConnect`). The port's connect-options stand-in
    //             is the menuMode 13 Join IP screen (`Page::JoinIp`, the
    //             `UIMultiplayerConnectOptions` substitution; `JoinIp` →
    //             `JoinPort` → `JoinPassword`);
    //   3 New     `UI.New` (`:1512`) → `NewWorldClick` (`:1524-1534`):
    //             `PlaySound(10)` + `menuMode = 888` + `new UIWorldCreation()`.
    //             The port's host chain stand-in (`Action::HostAndPlay` →
    //             character select → world select → `HostPassword`, the
    //             `UIMultiplayerHostOptions`/`UIWorldCreation` substitute);
    //   4 Back    `UI.Back` (`:1494`) → `GoBackClick` (`:1543-1551`):
    //             `PlaySound(11)` + the mode-12 transition back into the
    //             character select with the pending join page
    //             (`Action::Multiplayer`).
    // The Join/Host category tabs (`UI.LobbyCategoryJoin`/`Host`, `:1338-1372`)
    // have no Host category in the port and are not rows.
    fn multiplayer_items(&self) -> Vec<Item> {
        vec![
            Item::new(crate::lang::menu(13), Act::None).heading(),
            Item::new(crate::lang::text("Crossplay.NoGameToJoin"), Act::None).heading(),
            Item::new(crate::lang::text("UI.Connect"), Act::Nav(Page::JoinIp)),
            Item::new(crate::lang::text("UI.New"), Act::Out(Action::HostAndPlay)),
            Item::new(crate::lang::text("UI.Back"), Act::Out(Action::Multiplayer)),
        ]
    }

    // `menuMode == 13` (`Main.cs:52055-52206`): `num5 = 11`, `num2 = 180`,
    // `num4 = 30` (`:52119-52121`). Row 0 is the `Lang.menu[89]` header
    // (`:52122-52123`), row 1 the input text with the blinker cursor
    // (`:52124-52135`), rows 2-8 the recent servers at scale 0.6
    // (`:52155-52169` — the port keeps no recents, so they stay the
    // blank non-clickable rows), row 9 `Lang.menu[4]` "Accept"
    // (`:52136-52138`) and row 10 `Lang.menu[5]` "Back" (`:52153-52154`).
    fn join_ip_items(&self) -> Vec<Item> {
            // `array9[1] = Main.getIP` plus `|` on the blink frame — the
            // `|` frame also nudges the row one pixel right
            // (`array5[1] = 1`, `:52124-52135`).
            let input = if self.blink_on {
                Item::new(format!("{}|", self.get_ip), Act::None).at(19.0).heading().offset_x(1.0)
            } else {
                Item::new(format!("{} ", self.get_ip), Act::None).at(19.0).heading()
            };
            // `array2[9]` disables Accept while the IP is blank or a lone
            // space (`:52139-52151`); the branch also clears the text when it
            // starts with a space (`:52141-52144`).
            let accept_ready =
                !self.get_ip.is_empty() && !self.get_ip.starts_with(' ');
            vec![
                Item::new(crate::lang::menu(89), Act::None).heading(),
                input,
                // Rows 2-8 (`:52155-52169`): `array4 = 40`, `array7 = 0.6`,
                // blank + `array[i] = true` without a recent entry.
                Item::new("", Act::None).at(40.0).heading().scaled(0.6),
                Item::new("", Act::None).at(40.0).heading().scaled(0.6),
                Item::new("", Act::None).at(40.0).heading().scaled(0.6),
                Item::new("", Act::None).at(40.0).heading().scaled(0.6),
                Item::new("", Act::None).at(40.0).heading().scaled(0.6),
                Item::new("", Act::None).at(40.0).heading().scaled(0.6),
                Item::new("", Act::None).at(40.0).heading().scaled(0.6),
                // Row 9 (`:52136-52138`): `array4[9] = 44`; a disabled
                // Accept row is non-clickable like a header
                // (`Main.cs:51790-51796` covers `array2` too).
                if accept_ready {
                    Item::new(crate::lang::menu(4), Act::Nav(Page::JoinPort)).at(44.0)
                } else {
                    Item::new(crate::lang::menu(4), Act::None).at(44.0).heading()
                },
                // Row 10 (`:52153-52154`): vanilla's `array4[10] = 64` (row y
                // 544, a 50 px Accept -> Back pitch). Strict 1:1: keep the
                // vanilla anchor even though the focused text scale makes the
                // two 50 px rows tight. Vanilla's row 10 calls
                // `OpenMPLobbyUI()` (`Main.cs:52182-52187`); the port's Back
                // returns to the lobby stand-in `Page::Multiplayer` (the same
                // documented deviation, pinned by the escape test).
                Item::new(crate::lang::menu(5), Act::Nav(Page::Multiplayer)).at(64.0),
            ]
    }

    // `menuMode == 26` (`Main.cs:51732-51750`): `num5 = 3`, `array9[0] = ""`,
    // `array9[1] = Lang.menu[65]` with `array4[1] = 10` and
    // `array[1] = true`, `array9[2] = Lang.menu[5]` with
    // `array4[2] = 250`; Back opens 11 (`:51744-51749`).
    fn volume_items(&self) -> Vec<Item> {
        vec![
            Item::new("", Act::None),
            Item::new(crate::lang::menu(65), Act::None).at(10.0).heading(),
            Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).at(250.0),
        ]
    }

    // `menuMode == 28` (`Main.cs:51751-51770`): the branch refreshes
    // `Main.caveParallax = 1 - bgScroll / 500` (`:51753`), `num2 = 240`,
    // `num4 = 60`, `num5 = 3`, `array9[1] = Lang.menu[52]` (header),
    // `array4[2] = 170`; Back opens 1111 (`:51767`).
    fn parallax_items(&self) -> Vec<Item> {
        vec![
            Item::new("", Act::None),
            Item::new(crate::lang::menu(52), Act::None).at(10.0).heading(),
            Item::new(crate::lang::menu(5), Act::Nav(Page::Video)).at(170.0),
        ]
    }

    // `menuMode == 1125` (`Main.cs:51612-51687`): `num2 = 232`, `num4 = 38`,
    // `num5 = 7`, `array4[6] = 18` (`:51614-51617`), every `array7` 0.73
    // (`:51618-51621`). Rows 0-1 seed `Main.selColor` from the stored colour
    // and open 25 / 252 (`:51623-51639`); Back opens 11 (`:51680-51685`).
    fn cursor_items(&self) -> Vec<Item> {
        let s = &self.settings;
        vec![
            // Rows 0-1 (`Main.cs:51623-51639`): the colour rows seed
            // `Main.selColor` from the stored colour, then open 25 / 252.
            Item::new(crate::lang::menu(64), Act::PickColor(Page::CursorColor)).scaled(0.73),
            Item::new(crate::lang::menu(217), Act::PickColor(Page::BorderColor)).scaled(0.73),
            // Row 2 (`Main.cs:51641-51647`):
            // `cSmartCursorModeIsToggleAndNotHold ? Lang.menu[121] : [122]`.
            Item::new(
                on_off(
                    s.smart_cursor_toggle,
                    &crate::lang::menu(121),
                    &crate::lang::menu(122),
                ),
                Act::Toggle(Toggle::SmartCursorToggle),
            )
            .scaled(0.73),
            // Row 3 (`Main.cs:51648-51654`):
            // `SmartAxeAfterPickaxe ? Lang.menu[214] : [213]`.
            Item::new(
                on_off(
                    s.smart_axe_first,
                    &crate::lang::menu(214),
                    &crate::lang::menu(213),
                ),
                Act::Toggle(Toggle::SmartAxeFirst),
            )
            .scaled(0.73),
            // Row 4 (`Main.cs:51655-51661`):
            // `SmartBlocksEnabled ? Lang.menu[215] : [216]`.
            Item::new(
                on_off(
                    s.smart_blocks,
                    &crate::lang::menu(215),
                    &crate::lang::menu(216),
                ),
                Act::Toggle(Toggle::SmartBlocks),
            )
            .scaled(0.73),
            // Row 5 (`Main.cs:51662-51678`): the `LockOnHelper.UseMode`
            // switch — FocusTarget [232], TargetClosest [233], ThreeDS [234]
            // (`LockOnHelper.cs:13-17`). FocusTarget only shows if the
            // stored value is 0, which `LoadSettings` rewrites to ThreeDS
            // (`Main.cs:4502-4505`).
            Item::new(
                crate::lang::menu(match s.lock_on_priority {
                    0 => 232,
                    1 => 233,
                    _ => 234,
                }),
                Act::Toggle(Toggle::LockOnPriority),
            )
            .scaled(0.73),
            // Row 6 (`Main.cs:51680-51686`): Back opens 11.
            Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).scaled(0.73).at(18.0),
        ]
    }

    // `menuMode == 25` (`Main.cs:51688-51709`): `num5 = 3`, `array9[0] = ""`,
    // `array9[1] = Lang.menu[64]` with `array4[1] = 10` and
    // `array[1] = true`, `array4[2] = 250`; the colour sliders draw before
    // the rows and Back opens 1125 (`:51702-51707`).
    fn cursor_color_items(&self) -> Vec<Item> {
        vec![
            Item::new("", Act::None),
            Item::new(crate::lang::menu(64), Act::None).at(10.0).heading(),
            Item::new(crate::lang::menu(5), Act::Nav(Page::Cursor)).at(250.0),
        ]
    }

    // `menuMode == 252` (`Main.cs:51710-51731`): the `Lang.menu[217]` twin —
    // same rows, full-range luminosity and the alpha bar; Back opens 1125
    // (`:51725-51730`).
    fn border_color_items(&self) -> Vec<Item> {
        vec![
            Item::new("", Act::None),
            Item::new(crate::lang::menu(217), Act::None).at(10.0).heading(),
            Item::new(crate::lang::menu(5), Act::Nav(Page::Cursor)).at(250.0),
        ]
    }

    // menuMode 111 (`Main.cs:51538-51611`): `num2 = 210`, `num4 = 55`
    // (`:51544-51545`), every `array7` 0.85 (`:51540-51543`), `array4 = 100`
    // on Apply (`:51581`) and Back (`:51599`). The rows read the shared
    // `ui::ingame_options::DisplayState` (`Main.PendingResolutionWidth/Height`
    // + `PendingBorderlessState` + `graphics.IsFullScreen`, `Main.cs:1901-1905`)
    // and emit display actions the App forwards to the in-game page's helpers,
    // so both screens drive one implementation.
    fn resolution_items(&self) -> Vec<Item> {
        let mut rows = vec![
            // Row 0 (`Main.cs:51547-51563`): `Lang.menu[73] + ": " +
            // PendingResolutionWidth + "x" + PendingResolutionHeight`; the
            // click cycles the display modes (`Main.SetResolution` via the
            // shared `cycle_resolution`) and plays 12 (`:51550`).
            Item::new(
                format!(
                    "{}: {}x{}",
                    crate::lang::menu(73),
                    self.display.width,
                    self.display.height
                ),
                Act::Out(Action::CycleResolution),
            )
            .scaled(0.85),
        ];
        // Row 1 (`Main.cs:51565-51573`): `Lang.menu[245]` while
        // `PendingBorderlessState`, else `[246]`; the click toggles it
        // and plays 12 (`:51570`). C# emits the row only while
        // `IsBorderlessDisplayAvailable()` holds (`Platform.IsWindows`,
        // `:53707-53715`), advancing `num32` so the later rows shift too.
        if crate::ui::ingame_options::borderless_available() {
            rows.push(
                Item::new(
                    crate::lang::menu(if self.display.borderless { 245 } else { 246 }),
                    Act::Out(Action::ToggleBorderless),
                )
                .scaled(0.85),
            );
        }
        rows.push(
            // Row 2 (`Main.cs:51575-51580`): `Lang.menu[49]` while
            // fullscreen, else `[50]`; the click calls `ToggleFullScreen` ->
            // `SetDisplayMode`, which has NO `PlaySound`.
            Item::new(
                crate::lang::menu(if self.display.fullscreen { 49 } else { 50 }),
                Act::Out(Action::ToggleFullscreen),
            )
            .scaled(0.85),
        );
        rows.push(
            // Row 3 (`Main.cs:51581-51596`): `array4 = 100`, label
            // `Lang.menu[134]` "Apply"; applies the pending mode
            // (`Main.SetResolution` with `PendingBorderlessState`,
            // `:51587-51592`), plays 11 (`:51594`) and opens 1111.
            Item::new(crate::lang::menu(134), Act::Out(Action::ApplyDisplay))
                .scaled(0.85)
                .at(100.0),
        );
        rows.push(
            // Row 4 (`Main.cs:51598-51608`): `array4 = 100`; Back resets
            // the pending state to the live window and opens 1111 (`:51606`),
            // playing 11 (`:51607`).
            Item::new(crate::lang::menu(5), Act::Nav(Page::Video)).scaled(0.85).at(100.0),
        );
        rows
    }

    // `menuMode == 2008` (`Main.cs:51466-51537`): `num2 = 210`, `num4 = 28`,
    // `num5 = 9`, `array4[8] = 24`, every `array7` 0.6 (`:51468-51475`). The
    // header forces `array[0] = true`, 0.7 and `array4[0] -= 8`
    // (`:51477-51480`); Back opens 1111 (`:51530-51535`).
    fn effects_items(&self) -> Vec<Item> {
        let s = &self.settings;
        vec![
            // Row 0 (`Main.cs:51477-51480`): the `UI.Effects` header,
            // `array[0] = true`, `array7 = 0.7`, `array4 -= 8`.
            Item::new(crate::lang::text("UI.Effects"), Act::None).at(-8.0).heading().scaled(0.7),
            // Row 1 (`Main.cs:51482-51487`):
            // `GameUI.StormEffects` with `GameUI.Enabled`/`Disabled`.
            Item::new(
                crate::lang::text_args("GameUI.StormEffects", &[crate::lang::text(on_off_key(s.use_storm_effects, "GameUI.Enabled", "GameUI.Disabled"))]),
                Act::Toggle(Toggle::UseStormEffects),
            )
            .scaled(0.6),
            // Row 2 (`Main.cs:51489-51494`): `GameUI.ForegroundSunlightEffects`.
            Item::new(
                crate::lang::text_args("GameUI.ForegroundSunlightEffects", &[crate::lang::text(on_off_key(s.foreground_sunlight, "GameUI.Enabled", "GameUI.Disabled"))]),
                Act::Toggle(Toggle::ForegroundSunlight),
            )
            .scaled(0.6),
            // Row 3 (`Main.cs:51496-51501`): `GameUI.HeatDistortion`.
            Item::new(
                crate::lang::text_args("GameUI.HeatDistortion", &[crate::lang::text(on_off_key(s.use_heat_distortion, "GameUI.Enabled", "GameUI.Disabled"))]),
                Act::Toggle(Toggle::UseHeatDistortion),
            )
            .scaled(0.6),
            // Row 4 (`Main.cs:51503-51514`): `GameUI.WaveQuality` with
            // 1 Low, 2 Medium, 3 High, anything else Off (`_` arm).
            Item::new(
                crate::lang::text_args(
                    "GameUI.WaveQuality",
                    &[crate::lang::text(match s.wave_quality {
                        1 => "GameUI.QualityLow",
                        2 => "GameUI.QualityMedium",
                        3 => "GameUI.QualityHigh",
                        _ => "GameUI.QualityOff",
                    })],
                ),
                Act::Toggle(Toggle::WaveQuality),
            )
            .scaled(0.6),
            // Row 5 (`Main.cs:51516-51521`): `GameUI.ScreenShake`.
            Item::new(
                crate::lang::text_args("GameUI.ScreenShake", &[crate::lang::text(on_off_key(s.use_screen_shake, "GameUI.Enabled", "GameUI.Disabled"))]),
                Act::Toggle(Toggle::UseScreenShake),
            )
            .scaled(0.6),
            // Row 6 (`Main.cs:51523-51528`): `UI.FlashyEffectsWorldOn` /
            // `UI.FlashyEffectsWorldOff` ("Thunder Effects: On/Reduced").
            Item::new(
                on_off(s.flashy_effects_world, &crate::lang::text("UI.FlashyEffectsWorldOn"), &crate::lang::text("UI.FlashyEffectsWorldOff")),
                Act::Toggle(Toggle::FlashyEffectsWorld),
            )
            .scaled(0.6),
            // Row 7 (`Main.cs:51530-51535`): Back opens 1111.
            Item::new(crate::lang::menu(5), Act::Nav(Page::Video)).scaled(0.6),
        ]
    }

    // `menuMode == 1213` (`Main.cs:49839-49881`): the `Lang.menu[102]`
    // header at `array4[0] = -20` (`:49873`), the twelve `Language.*` rows,
    // then `array9[13] = Lang.menu[5]` Back with `array4[13] = 9`
    // (`:49855-49856`, `:49874`) — draw y `200 + 26*13 + 9` = 547.
    // `array7` 0.65, header 0.85, Back 0.8 (`:49875-49880`). A row calls
    // `LanguageManager.SetLanguage` (`:49864-49870`).
    fn language_items(&self) -> Vec<Item> {
        // `array9[0] = Lang.menu[102]` (`Main.cs:49841`) and the twelve
        // `Language.GetTextValue("Language.*")` rows in the `:49843-49854`
        // order, then `Lang.menu[5]` Back (`:49856`). A row calls
        // `LanguageManager.SetLanguage(selectedMenu)` (`:49864-49869`) — the
        // `GameCulture` legacy id — and the page stays up so the rows redraw
        // localized.
        let mut rows = vec![
            Item::new(crate::lang::menu(102), Act::None)
                .at(-20.0)
                .heading()
                .scaled(0.85),
        ];
        for culture in crate::lang::cultures() {
            rows.push(
                Item::new(
                    crate::lang::text(culture.language_key()),
                    Act::SetLanguage(culture.legacy_id()),
                )
                .scaled(0.65),
            );
        }
        rows.push(Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).scaled(0.8).at(9.0));
        rows
    }

    // `menuMode == 1212` (`Main.cs:49804-49838`): the first-launch picker —
    // the `Lang.menu[102]` header (`array4[0] = -20`, `:49810`) and twelve
    // `Language.*` rows at `num2 = 200`, `num4 = 30` (`:49807-49808`), no
    // Back row, `array7[0] = 1f` (`:49829`), languages 0.65. The original
    // enters it on first launch (`Main.cs:10655`); here it is reachable only
    // via `TR_PAGE=1212`. A row `SetLanguage`s and jumps to menuMode 0
    // (`:49830-49837`).
    fn language_initial_items(&self) -> Vec<Item> {
        // menuMode 1212 (`Main.cs:49804-49838`): the same `Lang.menu[102]`
        // header and twelve `Language.*` rows, no Back row; a row
        // `SetLanguage`s and jumps to the title (`:49830-49837`).
        let mut rows = vec![
            Item::new(crate::lang::menu(102), Act::None).at(-20.0).heading(),
        ];
        for culture in crate::lang::cultures() {
            rows.push(
                Item::new(
                    crate::lang::text(culture.language_key()),
                    Act::SetLanguage(culture.legacy_id()),
                )
                .scaled(0.65),
            );
        }
        rows
    }

    // `menuMode == 1127` (`Main.cs:51986-52046`): `num2 = 250`, `num4 = 52`,
    // `num5 = 4`, `array4[3] = 18`, every `array7` 0.78 (`:51988-51995`):
    // the reversed-bonus row (`:51997`), the three-state quick-trash row
    // (`:52004-52011`), `Lang.menu[222]` (`:52031`) and Back (`:52039`),
    // which opens 11 (`:52043`).
    fn controls_items(&self) -> Vec<Item> {
        let s = &self.settings;
        vec![
            // Row 0 (`Main.cs:51997-52002`):
            // `ReversedUpDownArmorSetBonuses ? [220] : [221]`.
            Item::new(
                on_off(
                    s.reversed_armor_bonuses,
                    &crate::lang::menu(220),
                    &crate::lang::menu(221),
                ),
                Act::Toggle(Toggle::ReversedArmorBonuses),
            )
            .scaled(0.78),
            // Row 1 (`Main.cs:52004-52029`): the three-state quick-trash
            // cycle — `DisableQuickTrash ? [253] : (DisableLeftShiftTrashCan
            // ? [224] : [223])`.
            Item::new(
                if s.quick_trash {
                    crate::lang::menu(253)
                } else if s.disable_left_shift_trash {
                    crate::lang::menu(224)
                } else {
                    crate::lang::menu(223)
                },
                Act::Toggle(Toggle::QuickTrash),
            )
            .scaled(0.78),
            // Row 2 (`Main.cs:52031-52037`): `Lang.menu[222]` plays 10
            // (`:52034`) and opens the menuMode 888 `ManageControlsMenu`
            // UIState (`:52035-52036`). The port mounts the ported
            // `UIManageControls` panel (`ui/manage_controls.rs`) over this
            // page from the `Action::ManageControls` arm (AUDIT 4 c6732).
            Item::new(crate::lang::menu(222), Act::Out(Action::ManageControls)).scaled(0.78),
            // Row 3 (`Main.cs:52039-52045`): Back opens 11.
            Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).scaled(0.78).at(18.0),
        ]
    }

    // `menuMode == 27` (`Main.cs:51861-51985`): `num2 = 176`, `num4 = 22`,
    // `num5 = 16`. Rows 0-13 are the bind list — the raw `Lang.menu`
    // value (trailing spaces kept) + the bind name (`:51875-51888`),
    // left-aligned at `array5 = -80` with scale 0.45 (`:51889-51894`); the
    // row being rebound shows `"_"` instead of its bind (`:51871-51874`).
    // Row 14 is the reset (`array7` 0.8, `array4 = 6`, `:51895-51896`), row
    // 15 Back (`:51898-51899`) opens 11 (`:51904`). Unreachable upstream —
    // no `menuMode = 27` assignment exists under `decompiled/` (the
    // Settings "Controls" row opens 1127, whose Keybindings row opens
    // the 888 UIState) — `TR_PAGE=27` only.
    fn keybindings_items(&self) -> Vec<Item> {
            let mut rows = Vec::new();
            for i in 0..KEYBIND_MENU.len() {
                let bind =
                    if self.set_key == Some(i) { "_" } else { self.keybinds[i].as_str() };
                let prefix = bind_row_prefix(KEYBIND_MENU[i]);
                rows.push(
                    Item::new(format!("{prefix}{bind}"), Act::BindKey { index: i })
                        .scaled(0.45)
                        .offset_x(-80.0)
                        .left(),
                );
            }
            // Row 14 (`Main.cs:51895-51897`): `array7` 0.8,
            // `array4 = 6`; resets the binds and closes the capture
            // (`:51907-51912`).
            rows.push(
                Item::new(crate::lang::menu(86), Act::ResetKeys { map: false }).scaled(0.8).at(6.0),
            );
            // Row 15 (`Main.cs:51898-51905`): Back opens 11.
            rows.push(Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).scaled(0.8).at(16.0));
            rows
    }

    // `menuMode == 272727` (`Main.cs:51771-51860`): `num2 = 200`,
    // `num4 = 30`, `num5 = 14` — but only rows 0-7 get labels (the null
    // entries are skipped by the draw loop), so the screen shows eight
    // rows. The six map binds are left-aligned at `array5 = -140`, scale
    // 0.55 (`:51791-51796`), labels [106..111] + bind (`:51785-51790`);
    // the row being rebound shows `"_"` (`:51781-51784`). Unreachable
    // upstream — `TR_PAGE=272727` only.
    fn map_keys_items(&self) -> Vec<Item> {
            let mut rows = Vec::new();
            for i in 0..MAP_KEY_MENU.len() {
                let bind = if self.set_key == Some(i) { "_" } else { self.map_binds[i].as_str() };
                let prefix = bind_row_prefix(MAP_KEY_MENU[i]);
                rows.push(
                    Item::new(format!("{prefix}{bind}"), Act::BindKey { index: i })
                        .scaled(0.55)
                        .offset_x(-140.0)
                        .left(),
                );
            }
            // Row 6 (`Main.cs:51797-51800`): `array7[6] = 0.8` twice,
            // `array4 = 6`; restores the `:2233-2243` seeds
            // (`:51811-51816`).
            rows.push(
                Item::new(crate::lang::menu(86), Act::ResetKeys { map: true }).scaled(0.8).at(6.0),
            );
            // Row 7 (`Main.cs:51801-51808`): `array4 = 16` but `array7[7]`
            // is never set here (the branch sets `array7[6]` twice,
            // `:51797-51798`), so Back keeps the 1.0 default — unlike the
            // mode-27 twin's 0.8 (`:51898`).
            rows.push(Item::new(crate::lang::menu(5), Act::Nav(Page::Settings)).at(16.0));
            rows
    }

    // menuMode 131 (`Main.cs:52263-52343`): the join port screen —
    // `Lang.menu[90]` header, the port input, "Accept" and "Back".
    fn join_port_items(&self) -> Vec<Item> {
            // `array2[2]` disables Accept unless the text parses to a port
            // in 1..=65535 (`:52283-52301`).
            let accept_ready = port_is_valid(&self.get_port);
            vec![
                Item::new(crate::lang::menu(90), Act::None).heading(),
                // `array9[1] = Main.getPort` plus the blinker cursor and
                // the `array5[1] = 1` nudge (`:52316-52325`).
                if self.blink_on {
                    Item::new(format!("{}|", self.get_port), Act::None)
                        .at(-20.0)
                        .heading()
                        .offset_x(1.0)
                } else {
                    Item::new(format!("{} ", self.get_port), Act::None).at(-20.0).heading()
                },
                if accept_ready {
                    // `OnSubmitServerPort(getPort)` (`Main.cs:52339-52342` ->
                    // `:53446-53455`): connect straight to `getIP` on the
                    // parsed port (menuMode 14), no password (autoPass =
                    // false); the password screen (31) is opened ONLY by the
                    // server's 37 request (`MessageBuffer.cs:2278-2289`).
                    Item::new(
                        crate::lang::menu(4),
                        Act::Out(Action::Join {
                            addr: self.join_addr(),
                            password: String::new(),
                        }),
                    )
                    .at(20.0)
                } else {
                    Item::new(crate::lang::menu(4), Act::None).at(20.0).heading()
                },
                // Row 3 (`Main.cs:52333-52338`): Back plays 11 and sets
                // `menuMode = 1` (the character select).
                Item::new(crate::lang::menu(5), Act::Out(Action::CharSelect)),
            ]
    }

    // menuMode 30 (`Main.cs:50005-50070`): the host password screen —
    // `num5 = 4` over the 250/80 defaults, the `Lang.menu[7]` header
    // (`:50022`), the masked input (`:50036-50053`), "Accept"
    // (`:50058`) and "Back" (`:50059`). Accept runs
    // `HostAndPlay` (`:50066-50069`), whose listen port is fixed at
    // 7777 (`Main.cs:53411`) — the plan's `Action::Host { port: 7777 }`.
    fn host_password_items(&self) -> Vec<Item> {
        vec![
            Item::new(crate::lang::menu(7), Act::None).heading(),
            // `array9[1] = Netplay.ServerPassword`, `*`-masked while
            // `Main.HidePassword` is set (`:50036-50053`).
            if self.blink_on {
                Item::new(format!("{}|", password_display(self)), Act::None)
                    .at(-20.0)
                    .heading()
                    .offset_x(1.0)
            } else {
                Item::new(format!("{} ", password_display(self)), Act::None).at(-20.0).heading()
            },
            Item::new(
                crate::lang::menu(4),
                Act::Out(Action::Host {
                    port: 7777, // `Netplay.ListenPort = 7777` (`Main.cs:53411`)
                    password: self.server_password.clone(),
                }),
            )
            .at(20.0),
            // Row 3 (`Main.cs:50061-50065`): `ExitServerPasswordMenu`
            // (`:53419-53430`) — silent; clears `Netplay.ServerPassword`;
            // menuMode 889 when `SocialAPI.Network != null`, else menuMode 6
            // (the world select — the port has no Steam network).
            Item::new(crate::lang::menu(5), Act::Out(Action::ExitServerPassword)),
        ]
    }

    // menuMode 31 (`Main.cs:49882-49947`): the join twin — the
    // `Lang.menu[3]` header (`:49899`), the masked input
    // (`:49913-49930`), "Accept" (`:49935`) and "Back"
    // (`:49936`). Accept answers the demand (`:49943-49946`,
    // `OnSubmitServerPasswordFromRequest` `:53325-53335`); vanilla
    // reaches the screen only when a server demands a password
    // (`MessageBuffer.cs:2214`, port `netglue.rs` `S2c::PasswordRequest`).
    fn join_password_items(&self) -> Vec<Item> {
        vec![
            Item::new(crate::lang::menu(3), Act::None).heading(),
            if self.blink_on {
                Item::new(format!("{}|", password_display(self)), Act::None)
                    .at(-20.0)
                    .heading()
                    .offset_x(1.0)
            } else {
                Item::new(format!("{} ", password_display(self)), Act::None).at(-20.0).heading()
            },
            Item::new(
                crate::lang::menu(4),
                Act::Out(Action::Join {
                    // `OnSubmitServerPasswordFromRequest` (`Main.cs:53331-
                    // 53335`): `NetMessage.SendData(38)` + `menuMode = 14`;
                    // the address is the one `OnSubmitServerPort` stored
                    // (parsed port, `:53448`).
                    addr: self.join_addr(),
                    password: self.join_password.clone(),
                }),
            )
            .at(20.0),
            // Row 3 (`Main.cs:49938-49942`): Back / `flag5` runs
            // `CanceledGivingServerPassword` (`:53337-53343`): 11 +
            // menuMode 0 + disconnect + clear the password.
            Item::new(crate::lang::menu(5), Act::Out(Action::CancelGivingPassword)),
        ]
    }

    // menuMode 889 (`Main.cs:50071-50154`): `num2 = 200`, `num4 = 60`
    // (`:50073-50074`), `array4 = [_, 30, 30, 30, 70, 70]`
    // (`:50075-50079`). The `Lang.menu[135]` header (`:50081`,
    // `array[0] = true` at `:50084`), the Lobby toggle row
    // (`:50085-50096`), the two Allowed-Users rows (`:50097-50120`),
    // `Lang.menu[144]` "Start" (`:50082`) and "Back" (`:50083`).
    fn server_settings_items(&self) -> Vec<Item> {
        // Rows 2-3 (`Main.cs:50085-50120`): blank and non-clickable headers
        // only while the Lobby bit is clear (C# resets `MenuServerMode` to
        // `None` at `:50087`); with Lobby set they show the friend arms
        // `Lang.menu[138..143]` and XOR the bits (`:50133-50140`).
        let (row2, row3) = if !self.server_lobby {
            (
                Item::new("", Act::None).at(30.0).heading(),
                Item::new("", Act::None).at(30.0).heading(),
            )
        } else {
            let (label2, label3) = if self.server_friends_can_join {
                (
                    crate::lang::menu(139),
                    if self.server_friends_of_friends {
                        crate::lang::menu(143)
                    } else {
                        crate::lang::menu(142)
                    },
                )
            } else {
                (
                    crate::lang::menu(138),
                    if self.server_friends_of_friends {
                        crate::lang::menu(141)
                    } else {
                        crate::lang::menu(140)
                    },
                )
            };
            (
                Item::new(label2, Act::Toggle(Toggle::ServerFriendsCanJoin)).at(30.0),
                Item::new(label3, Act::Toggle(Toggle::ServerFriendsOfFriends)).at(30.0),
            )
        };
        vec![
            Item::new(crate::lang::menu(135), Act::None).heading(),
            // Row 1: `Lang.menu[136]` "Steam Multiplayer: Disabled", or
            // [137] "…: Enabled" while the Lobby bit is set. The click
            // XORs the flag (`:50129-50132`).
            Item::new(
                on_off(
                    self.server_lobby,
                    &crate::lang::menu(137),
                    &crate::lang::menu(136),
                ),
                Act::Toggle(Toggle::ServerLobby),
            )
            .at(30.0),
            row2,
            row3,
            // Row 4 (`:50082`, `array4[4] = 70`): "Start" clears the
            // password and opens the host password screen
            // (`:50141-50148`).
            Item::new(crate::lang::menu(144), Act::Nav(Page::HostPassword)).at(70.0),
            // Row 5 (`:50083`, `array4[5] = 70`): "Back" — 11 + menuMode 6
            // (`:50149-50152`, GoToWorldSelect / world select).
            Item::new(crate::lang::menu(5), Act::Out(Action::OpenWorldSelect)).at(70.0),
        ]
    }

    // menuMode 5 (`Main.cs:50766-50785`): the player twin — the header is
    // `Lang.menu[46] + " " + Main.PlayerList[Main.selectedPlayer].Name + "?"`
    // (`:50768`), the Yes/No rows `Lang.menu[104]`/`[105]` (`:50770-50771`).
    fn confirm_delete_player_items(&self) -> Vec<Item> {
        vec![
            Item::new(
                format!(
                    "{} {}?",
                    crate::lang::menu(46),
                    self.confirm_name.as_deref().unwrap_or_default()
                ),
                Act::None,
            )
            .heading(),
            Item::new(crate::lang::menu(104), Act::Out(Action::ConfirmYes)),
            Item::new(crate::lang::menu(105), Act::Out(Action::ConfirmNo)),
        ]
    }

    // menuMode 9 (`Main.cs:51039-51056`): the world twin — the header names
    // `Main.WorldList[Main.selectedWorld].Name` (`:51041`), the same
    // `Lang.menu[46]`/`[104]`/`[105]` rows (`:51042-51044`).
    fn confirm_delete_world_items(&self) -> Vec<Item> {
        vec![
            Item::new(
                format!(
                    "{} {}?",
                    crate::lang::menu(46),
                    self.confirm_name.as_deref().unwrap_or_default()
                ),
                Act::None,
            )
            .heading(),
            Item::new(crate::lang::menu(104), Act::Out(Action::ConfirmYes)),
            Item::new(crate::lang::menu(105), Act::Out(Action::ConfirmNo)),
        ]
    }

    // menuMode 40 (`Main.cs:50806-50833`): the discard confirm —
    // `UI.PlayerCreateDiscardWarningNoName` while the draft has no
    // name, `UI.PlayerCreateDiscardWarningWithName` ("Discard {0}?")
    // otherwise (`:50808-50815`), rows `…WarningYes`
    // "Yes, discard edits!" (`:50817`) and `…WarningNo`
    // "No, keep editing..." (`:50818`).
    fn confirm_discard_items(&self) -> Vec<Item> {
        vec![
            Item::new(
                match &self.confirm_name {
                    Some(name) => crate::lang::text_args(
                        "UI.PlayerCreateDiscardWarningWithName",
                        &[name.clone()],
                    ),
                    None => crate::lang::text("UI.PlayerCreateDiscardWarningNoName"),
                },
                Act::None,
            )
            .heading(),
            Item::new(
                crate::lang::text("UI.PlayerCreateDiscardWarningYes"),
                Act::Out(Action::ConfirmYes),
            ),
            Item::new(
                crate::lang::text("UI.PlayerCreateDiscardWarningNo"),
                Act::Out(Action::ConfirmNo),
            ),
        ]
    }

    // menuMode 3000 (`Main.cs:51058-51070`): `num5 = 1`, `num2 = 500`,
    // `array7[0] = 0.9f`, `array9[0] = Lang.menu[5]` "Back" — the
    // click (or `flag5`) returns to menuMode 0 (`:51064-51068`).
    // The author roll is NOT a `DrawMenu` row: vanilla runs it as the
    // `SkyManager` "CreditsRoll" event (`:50316-50317`), so the port draws
    // [`credits_lines`] as the page body in [`Menu::draw_credits`] and keeps
    // this table at the single vanilla Back row.
    fn credits_items(&self) -> Vec<Item> {
        vec![Item::new(crate::lang::menu(5), Act::Nav(Page::Main)).scaled(0.9)]
    }

    // W4-g22 DOC-SWEEP — menuMode 200 (`Main.cs:50172-50205`): the header
    // `Lang.menu[9]` "Load failed!" (`:50175`), row 1 `Lang.menu[10]`
    // "Load Backup" at `array4[1] = 70` (`:50178-50180`), row 2
    // `Lang.menu[6]` "Cancel" at `array4[2] = 50` (`:50179`, `:50181`). The Yes arm
    // moves `.wld` -> `.bad` + `.bak` -> `.wld` and plays 10 (`:50186-50189`)
    // when the backup exists, else 11 + menuMode 0 (`:50194-50196`); Cancel (or
    // `flag5`) plays 11 + menuMode 0 (`:50202-50204`). The port's `.trwld`
    // rolling backups are not written (research-90 42-3), so the backup
    // probe is the `.bak` sidecar's existence — the same `FileUtilities.
    // Exists` shape (`:50184`).
    fn load_failed_backup_items(&self) -> Vec<Item> {
        vec![
            Item::new(crate::lang::menu(9), Act::None).heading(),
            Item::new(crate::lang::menu(10), Act::Out(Action::LoadBackup)).at(70.0),
            Item::new(crate::lang::menu(6), Act::Out(Action::CancelLoadFailed)).at(50.0),
        ]
    }

    // W4-g22 DOC-SWEEP — menuMode 201 (`Main.cs:50207-50225`): the same
    // header (`:50210`), row 1 `Lang.menu[11]` "No backup found" NON-clickable
    // (`array[1] = true`, `:50212`) at `array4[1] = -30` (`:50214`), row 2
    // `Lang.menu[5]` "Back" at `array4[2] = 50` (`:50215`, `:50217`) — the click (or
    // `flag5`) plays 11 + menuMode 0 (`:50218-50223`).
    fn load_failed_no_backup_items(&self) -> Vec<Item> {
        vec![
            Item::new(crate::lang::menu(9), Act::None).heading(),
            Item::new(crate::lang::menu(11), Act::None).heading().at(-30.0),
            Item::new(crate::lang::menu(5), Act::Out(Action::CancelLoadFailed)).at(50.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use tr_core::localization::GameCulture;

    fn menu(page: Page) -> Menu {
        let mut m = Menu::new(Settings::default(), "Test".into());
        m.page = page;
        m
    }

    #[test]
    fn password_mask_counts_utf16_code_units() {
        // `Main.cs:50036-50044` / `:49913-49921`: the mask loop walks
        // `Netplay.ServerPassword.Length`, i.e. UTF-16 code units — a
        // surrogate pair gets two `*`, not one.
        let mut m = menu(Page::HostPassword);
        m.settings.hide_password = true;
        m.server_password = "a\u{1F600}b".into(); // 3 scalars, 4 UTF-16 units
        assert_eq!(password_display(&m), "****");
        m.page = Page::JoinPassword;
        m.join_password = "\u{1F600}".into(); // 1 scalar, 2 UTF-16 units
        assert_eq!(password_display(&m), "**");
    }

    #[test]
    fn video_quality_label_matches_the_qa_style_switch() {
        // `Main.cs:51388-51402`: `switch (qaStyle)` — cases 0/1/2 pick
        // `Lang.menu[59..61]`; every other value (a negative config value
        // included) takes the `default` arm `Lang.menu[62]`.
        let mut m = menu(Page::Video);
        for (quality, index) in
            [(0, 59), (1, 60), (2, 61), (3, 62), (4, 62), (-1, 62), (-10, 62)]
        {
            m.settings.quality = quality;
            assert_eq!(m.items()[4].label, crate::lang::menu(index), "quality {quality}");
        }
    }

    #[test]
    fn interface_event_progress_label_mirrors_unchecked_menu_index() {
        // `Main.cs:51268`: `Lang.menu[124 + invasionProgressMode]` is an
        // unchecked int index — stored 3 reads `menu[127]`, -1 reads
        // `menu[123]`; a value below the table falls back to 0.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut m = menu(Page::Interface);
        for (stored, index) in [(0, 124), (1, 125), (2, 126), (3, 127), (-1, 123), (-124, 0), (-200, 0)] {
            m.settings.event_progress = stored;
            assert_eq!(
                m.items()[1].label,
                format!("{} {}", crate::lang::menu(123), crate::lang::menu(index)),
                "event_progress {stored}"
            );
        }
    }

    #[test]
    fn bind_row_prefixes_follow_the_active_culture() {
        // `Main.cs:51875-51888` (mode 27: `Lang.menu[74..85]`, `[120]`,
        // `[130]`) and `:51785-51790` (mode 272727: `Lang.menu[106..111]`).
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let keys = menu(Page::Keybindings);
        let items = keys.items();
        for i in 0..14 {
            let index = KEYBIND_MENU[i];
            assert_eq!(
                items[i].label,
                format!("{}{}", crate::lang::menu(index), keys.keybinds[i]),
                "keybind row {i} must use Lang.menu[{index}]"
            );
        }
        let map = menu(Page::MapKeys);
        let items = map.items();
        for i in 0..6 {
            let index = MAP_KEY_MENU[i];
            assert_eq!(
                items[i].label,
                format!("{}{}", crate::lang::menu(index), map.map_binds[i]),
                "map row {i} must use Lang.menu[{index}]"
            );
        }
        // Under a non-English culture the rows must follow `Lang.menu`, not
        // the en-US text.
        crate::lang::set_language(GameCulture::Russian);
        let keys = menu(Page::Keybindings);
        let map = menu(Page::MapKeys);
        if crate::lang::exists("LegacyMenu.74") {
            let key_items = keys.items();
            let map_items = map.items();
            assert_eq!(
                key_items[0].label,
                format!("{}{}", crate::lang::menu(74), keys.keybinds[0])
            );
            assert_eq!(
                map_items[0].label,
                format!("{}{}", crate::lang::menu(106), map.map_binds[0])
            );
            assert_ne!(
                key_items[0].label,
                format!("{}{}", "Up                ", keys.keybinds[0])
            );
            assert_ne!(
                map_items[0].label,
                format!("{}{}", "Toggle Map Style           ", map.map_binds[0])
            );
        }
        crate::lang::set_language(GameCulture::English);
    }

    #[test]
    fn a08_0263_bind_row_missing_key_stays_key() {
        // `LanguageManager.GetTextValue` (`LanguageManager.cs:458-465`) and
        // `Lang.menu` (`Lang.cs:510-513`): a key the active culture lacks
        // resolves to the bare key, never an en-US fallback.
        assert_eq!(bind_row_prefix(999_999), "LegacyMenu.999999");
    }

    #[test]
    fn a08_0086_connecting_overlay_layout_and_rows() {
        // `Main.cs:49948-49958`: `num2 = 300` over the default `num4 = 80`,
        // `num11 = statusText.Split('\n').Length - 1`, status scale
        // `1 - num11 * 0.04`, `array4[0] = num11 * -18`,
        // `array4[1] = num11 * 28`.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            (CONNECTING_LAYOUT.y0, CONNECTING_LAYOUT.row, CONNECTING_LAYOUT.scale),
            (300.0, 80.0, 1.0)
        );
        let mut m = menu(Page::JoinPort);
        m.connecting = true;
        m.status = Some("Connecting to 127.0.0.1".into());
        let items = m.items();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].label, "Connecting to 127.0.0.1");
        assert!(items[0].header, "array[0] = true");
        assert_eq!(items[0].scale, 1.0);
        assert_eq!(items[0].y, 0.0);
        assert_eq!(items[1].label, crate::lang::menu(6));
        assert_eq!(items[1].y, 0.0);
        assert_eq!(CONNECTING_LAYOUT.y0 + items[0].y, 300.0);
        assert_eq!(CONNECTING_LAYOUT.y0 + CONNECTING_LAYOUT.row + items[1].y, 380.0);
        // Multi-line status (num11 = 2).
        m.status = Some("line1\nline2\nline3".into());
        let items = m.items();
        assert_eq!(items[0].label, "line1\nline2\nline3");
        assert_eq!(items[0].y, -36.0);
        assert!((items[0].scale - 0.92).abs() < 1e-6);
        assert_eq!(items[1].y, 56.0);
        assert_eq!(CONNECTING_LAYOUT.y0 + items[0].y, 264.0);
        assert_eq!(CONNECTING_LAYOUT.y0 + CONNECTING_LAYOUT.row + items[1].y, 436.0);
        // `Main.statusText` defaults to "" (`Main.cs:1254`).
        m.status = None;
        assert_eq!(m.items()[0].label, "");
    }
}
