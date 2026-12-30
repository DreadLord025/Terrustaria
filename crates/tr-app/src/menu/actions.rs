//! The menu's input semantics — the [`Action`]/[`Toggle`]/[`Act`] row
//! behaviours and the keyboard/activate handlers behind them (A7:
//! extracted from `menu.rs`).

use super::pages::{
    cycle_previous, default_keybinds, default_map_binds, parse_port,
    MINIMAP_FRAME_KEYS, RESOURCE_SET_KEYS,
};
use super::{Menu, Page, MAX_ITEMS};

pub enum Action {
    None,
    Singleplayer,
    Host { port: u16, password: String },
    Join { addr: String, password: String },
    Quit,
    /// The confirm pages' Yes row (`selectedMenu == 1`, `Main.cs:50773`,
    /// `:50820`, `:51046`) — the App runs the erase and reopens the screen the
    /// confirm came from.
    ConfirmYes,
    /// The confirm pages' No row (`selectedMenu == 2`) — also the target of
    /// the screens' gamepad Back, which the port maps to Escape (`flag5`
    /// ORs into the No branch, `Main.cs:50779-50784`, `:50826-50832`,
    /// `:51052-51056`).
    ConfirmNo,
    /// `Lang.menu[131]`'s row (`Main.cs:50275-50281`): `menuMode = 888` +
    /// `Main.MenuUI.SetState(Main.AchievementsMenu)` — the port opens the
    /// `UIAchievementsMenu` overlay over the live menu (M6-ACH-2).
    Achievements,
    /// menuMode 0 row 3's no-Workshop branch (`Main.cs:50297-50302`):
    /// `UI.ResourcePacks` → `Main.OpenResourcePacksMenu(null)` — the port
    /// opens `FrontScreen::ResourcePackSelection` (W4-d84 row 5).
    ResourcePacks,
    /// `menuMode = 12` (`Main.cs:50268-50273`, `:52047-52054`), also the
    /// `UIMultiplayerLobby` Back (`UIMultiplayerLobby.cs:1543-1551`):
    /// `LoadPlayers(); menuMultiplayer = true;
    /// ClearPendingPlayerSelectCallbacks();
    /// _pendingCharacterSelect = OpenMPLobbyUI_SetJoinPage; menuMode = 1`.
    /// The App (`clicks.rs::begin_multiplayer`) opens `FrontScreen::CharSelect`
    /// with the pending join-page callback; picking a character then opens the
    /// multiplayer lobby's Join page (`OpenMPLobbyUI_SetJoinPage`,
    /// `Main.cs:53754-53759`).
    Multiplayer,
    /// The lobby Join page's `UI.New` row (`NewWorldClick`,
    /// `UIMultiplayerLobby.cs:1512`, `:1524-1534`: 10 + `menuMode = 888` +
    /// `new UIWorldCreation()`). The port's host-chain stand-in (DEVIATION
    /// c0753): keeps `Main.menuServer = true` intent and opens
    /// `FrontScreen::CharSelect`; its `HostPassword` page is the accepted
    /// stand-in for the unported `UIMultiplayerHostOptions` (docs/ANALYSIS.md
    /// a13-042).
    HostAndPlay,
    /// menuMode 131 Back / `flag5` (`Main.cs:52333-52338`): `PlaySound(11)`
    /// + `menuMode = 1` (OpenCharacterSelectUI — the character select).
    CharSelect,
    /// menuMode 30 Back / `flag5` (`Main.cs:50061-50065` -> `ExitServerPasswordMenu`
    /// `Main.cs:53419-53430`): SILENT; `Netplay.ServerPassword = ""`;
    /// `menuMode = 889` when `SocialAPI.Network != null`, else `menuMode = 6`
    /// (GoToWorldSelect). The port has no Steam network -> the mode-6 branch:
    /// the App opens `FrontScreen::WorldSelect`.
    ExitServerPassword,
    /// menuMode 889 Back (`Main.cs:50149-50152`): `PlaySound(11)` +
    /// `menuMode = 6` (GoToWorldSelect) — the App opens `FrontScreen::WorldSelect`.
    OpenWorldSelect,
    /// menuMode 111 row 0 (`Main.cs:51547-51563`): the resolution row's
    /// click. The row shows `PendingResolutionWidth/Height` and advances the
    /// pending pair through the adapter's `displayWidth[]`/`displayHeight[]`
    /// (`Main.cs:10978-10999`, `:51551-51562`); the App
    /// (`clicks.rs::apply_menu_action`) owns the pending snapshot and this
    /// arm queues 12 (`:51550`).
    CycleResolution,
    /// menuMode 111 row 1 (`Main.cs:51565-51574`): toggles
    /// `Main.PendingBorderlessState` through
    /// `ui::ingame_options::toggle_borderless` (sound 12, `:51570`).
    ToggleBorderless,
    /// menuMode 111 row 2 (`Main.cs:51575-51579`): `Main.ToggleFullScreen`
    /// through `ui::ingame_options::toggle_fullscreen`; `SetDisplayMode`
    /// has NO `PlaySound` (`:68117-68281`).
    ToggleFullscreen,
    /// menuMode 111 row 3 (`Main.cs:51581-51596`): Apply — the App calls
    /// `ui::ingame_options::apply_display` (`Main.SetResolution` with the
    /// pending borderless flag), plays 11 (`:51594`) and opens 1111.
    ApplyDisplay,
    /// The in-world keybinds screen's Back/Escape (`IngameFancyUI.Close`,
    /// `IngameFancyUI.cs:162-188`): the menu closes and gameplay resumes —
    /// only reachable on the menu the options window's Keybinds row opened
    /// (`Menu::in_game_keybinds`).
    ReturnToWorld,
    /// W4-g22 DOC-SWEEP — the connecting overlay's Cancel. The two C# sites
    /// are DIFFERENT: menuMode 14 (`Main.cs:49948-49985`, cancel at
    /// `:49961-49980`) runs `Netplay.InvalidateAllOngoingIPSetAttempts`,
    /// `Netplay.Disconnect = true`, the socket close, `PlaySound(11)`,
    /// `OpenMPLobbyUI()` and `tServer.Kill()` — it writes NO
    /// `menuMode`/`netMode` (the overlay is driven by `netMode == 1` /
    /// `menuMode == 14`, exit via `OpenMPLobbyUI` `:53761-53765`); menuMode 15
    /// (`:50155-50171`, cancel at `:50163-50169`) is
    /// `Netplay.Disconnect = true` + 11 + `menuMode = 0` + `netMode = 0` (no
    /// socket close). The port applies the 14th body to both sites
    /// (`app/clicks.rs::cancel_connect`: `net = Off` — also dropping any
    /// in-process host server, the `tServer.Kill` analogue — `join_target =
    /// None`, `page = Multiplayer` = the `OpenMPLobbyUI` lobby stand-in).
    /// The 11 rides `pending_cue`.
    CancelConnect,
    /// menuMode 31 Back / `flag5` (`Main.cs:49938-49942` ->
    /// `CanceledGivingServerPassword`, `Main.cs:53337-53343`): 11 + menuMode 0
    /// + `Netplay.Disconnect = true` + clear the password. Distinct from
    /// [`Action::CancelConnect`]: the connecting overlay's Cancel (menuMode 14)
    /// keeps the lobby, while this one returns to the title (menuMode 0).
    CancelGivingPassword,
    /// W4-g22 DOC-SWEEP — menuMode 200's "Load Backup" row
    /// (`Main.cs:50182-50198`): the `.bak` probe decides — restore + 10 +
    /// `WorldGen.playWorld` (`:50188-50190`) or 11 + menuMode 0
    /// (`:50194-50196`). The App owns the file moves.
    LoadBackup,
    /// W4-g22 DOC-SWEEP — menuMode 200's Cancel / 201's Back
    /// (`Main.cs:50199-50205`, `:50218-50224`): 11 + menuMode 0 +
    /// netMode 0. The `flag5` OR rides the same branch.
    CancelLoadFailed,
    /// menuMode 1127 row 2 (`Main.cs:52031-52037`, AUDIT 4 c6732):
    /// `Lang.menu[222]` plays 10 (`:52034`) and opens the menuMode 888
    /// `ManageControlsMenu` UIState (`:52035-52036`). The App mounts the
    /// ported `UIManageControls` panel (`ui/manage_controls.rs`) over the
    /// Controls page; Back returns to menuMode 1127 (`UIManageControls.cs:951`).
    ManageControls,
}

/// One settings row. Every variant is a `Main`/`ItemSlot` field the screens toggle.
#[derive(Clone, Copy)]
pub(super) enum Toggle {
    AutoSave,
    AutoPause,
    MapEnabled,
    HidePassword,
    PlayWhenUnfocused,
    PickupText,
    EventProgress,
    PlacementPreview,
    HighlightNew,
    TileGrid,
    GamepadInstructions,
    FrameSkip,
    LightMode,
    Quality,
    Background,
    Blood,
    MinersWobble,
    TilesSway,
    // The menuMode 1125 rows (`Main.cs:51612-51687`).
    SmartCursorToggle,
    SmartAxeFirst,
    SmartBlocks,
    LockOnPriority,
    // The menuMode 2008 rows (`Main.cs:51466-51537`).
    UseStormEffects,
    ForegroundSunlight,
    UseHeatDistortion,
    WaveQuality,
    UseScreenShake,
    FlashyEffectsWorld,
    // The menuMode 1127 rows (`Main.cs:51986-52046`).
    ReversedArmorBonuses,
    QuickTrash,
    // The menuMode 1112 selector rows (`Main.cs:51236-51355`).
    MinimapFrame,
    ResourceSets,
    PortraitPreference,
    BossBarText,
    FlashyEffectsInterface,
    // The menuMode 889 "Steam Multiplayer" row (`Main.cs:50129-50132`): the
    // `ServerMode.Lobby` toggle. Menu state, not a config setting.
    ServerLobby,
    // The menuMode 889 Allowed-Users rows (`Main.cs:50133-50140`): the
    // `ServerMode.FriendsCanJoin` / `FriendsOfFriends` toggles. Menu state.
    ServerFriendsCanJoin,
    ServerFriendsOfFriends,
}

pub(super) enum Act {
    None,
    Nav(Page),
    /// The menuMode 1125 colour rows (`Main.cs:51623-51639`): seed
    /// `Main.selColor` from the stored colour, then open 25 or 252.
    PickColor(Page),
    Out(Action),
    Toggle(Toggle),
    /// The menuMode 27/272727 bind rows (`Main.cs:51913-51916`,
    /// `:51820-51823`): `Main.setKey = this.selectedMenu` — the row shows
    /// `"_"` and [`Menu::key`] fills the capture. The map twin is told apart
    /// by the page the row lives on.
    BindKey { index: usize },
    /// The "Reset to Default" rows (`Main.cs:51907-51912` / `:51809-51819`):
    /// restore the default binds and close the capture.
    ResetKeys { map: bool },
    /// A vanilla screen that is not ported yet: clicking shows the reason.
    Hint(&'static str),
    /// The language rows (`Main.cs:49864-49870`, `:49830-49837`):
    /// `LanguageManager.SetLanguage(legacy id)` + `Main.SaveSettings()`, the
    /// row index being the `GameCulture` legacy id (1..=12).
    SetLanguage(i32),
}

impl Menu {
    pub(super) fn parent(page: Page) -> Option<Page> {
        match page {
            Page::Main => None,
            Page::Settings => Some(Page::Main),
            Page::General | Page::Interface | Page::Video => Some(Page::Settings),
            Page::Multiplayer => Some(Page::Main),
            // The Escape targets of the Task 2-6 screens — for the multiplayer
            // chain these are the port's own Back rows, which vanilla routes
            // through the character/world selects instead (Task 6 deviations).
            Page::Volume | Page::Cursor | Page::Language | Page::Controls
            | Page::Keybindings | Page::MapKeys => Some(Page::Settings),
            Page::Parallax | Page::Resolution | Page::Effects => Some(Page::Video),
            Page::CursorColor | Page::BorderColor => Some(Page::Cursor),
            Page::LanguageInitial => None, // the first-launch picker has no Back
            Page::JoinIp => Some(Page::Multiplayer),
            // 131/30/31/889 Back targets are explicit actions in `Menu::key`
            // (not plain page walks in 1.4.6.2): `Action::CharSelect` (mode 1),
            // `Action::ExitServerPassword` (`:53419-53430`),
            // `Action::CancelConnect` (`CanceledGivingServerPassword`,
            // `:53337-53343`), `Action::OpenWorldSelect` (mode 6).
            Page::JoinPort | Page::HostPassword | Page::JoinPassword
            | Page::ServerSettings => None,
            // The confirms have no Back row and no parent: their nav happens
            // through the Yes/No actions, Escape included — vanilla's
            // gamepad Back (`flag5`) ORs into the No branch
            // (`Main.cs:50779-50784`, `:50826-50832`, `:51052-51056`).
            Page::ConfirmDeletePlayer | Page::ConfirmDeleteWorld | Page::ConfirmDiscard => None,
            // menuMode 3000's Back row (`flag5` included) returns to
            // menuMode 0 (`Main.cs:51064-51069`).
            Page::Credits => Some(Page::Main),
            // W4-g22 DOC-SWEEP — 200/201 walk no parent: the gamepad Back
            // ORs into the Cancel/Back row (the `activate(2)` arm above).
            Page::LoadFailedBackup | Page::LoadFailedNoBackup => None,
        }
    }

    pub(super) fn activate(&mut self, index: usize) -> Action {
        let items = self.items();
        let Some(item) = items.get(index) else {
            return Action::None;
        };
        // W4-g22 DOC-SWEEP / AUDIT 4 c6699 — while the connecting overlay is
        // live the C# draws ONLY the status + Cancel rows (`Main.cs:49948-
        // 49970`, menuMode 14 / netMode 1): row 0 is the status text with
        // `array[0] = true` (`:49951-49952`, a header the mouse hit-test
        // skips, `:53176-53180`), row 1 is `Lang.menu[6]` Cancel, and only
        // `(selectedMenu == 1) | flag5` (`:49961`) disconnects and plays 11
        // (`:49967`). Every other row is inert; `Menu::items` swaps the page
        // rows for the overlay's own two-row layout (`connecting_items`,
        // `Main.cs:49951-49958`).
        if self.connecting {
            if index == 1 {
                self.pending_cue = Some("Menu_Close"); // `:49967`
                return Action::CancelConnect;
            }
            return Action::None;
        }
        if item.header {
            return Action::None;
        }
        self.hint = None;
        // W4-g22 — every activation starts cue-less; the arms below queue
        // the C# site's own `PlaySound` (the g22 window `Main.cs:49785-
        // 53474`). The App drains `pending_cue` after the click/key.
        self.pending_cue = None;
        match &item.act {
            Act::None => Action::None,
            Act::Nav(page) => {
                // `menuMode = 0` row 1 (`Lang.menu[13]`, `Main.cs:50268-50273`):
                // 10 + `menuMode = 12`, whose arm (`Main.cs:52047-52054`) is a
                // redirect into the character select (`OpenMPLobbyUI_SetJoinPage`
                // pending), not a drawn page. The App runs the transition.
                if self.page == Page::Main && *page == Page::Multiplayer {
                    self.pending_cue = Some("Menu_Open"); // `:50271` sound 10
                    return Action::Multiplayer;
                }
                // Lobby Join page `UI.Connect` → `ConnectClick`
                // (`UIMultiplayerLobby.cs:1522-1529`): `Main.getIP = ""`,
                // `Main.getPort = "7777"`, `Netplay.ServerPassword = ""`
                // before `OpenMPConnect()`. The port's connect screen is the
                // menuMode 13 `Page::JoinIp` stand-in, so the fields reset on
                // the hop.
                if self.page == Page::Multiplayer && *page == Page::JoinIp {
                    self.get_ip.clear();
                    self.get_port = "7777".into();
                    self.server_password.clear();
                    self.join_password.clear();
                }
                // The in-world keybinds screen's Back row returns to gameplay
                // (`IngameFancyUI.Close`) instead of opening menuMode 11.
                if self.in_game_keybinds {
                    // W4-g22 — `IngameFancyUI.Close`'s loud arm plays 11
                    // (`IngameFancyUI.cs:167`).
                    self.pending_cue = Some("Menu_Close");
                    return Action::ReturnToWorld;
                }
                // W4-g22 — the nav cue is the C# site's own `PlaySound`:
                // forward opens play 10 (`:50263`/`:50271`/`:50278`/
                // `:50300`/`:51085`/`:51113`), Back rows play 11 (`:51135`/
                // `:51067`/`:51533`/`:52336`/`:50221`). A Back row is
                // `Act::Nav(parent)` — the CURRENT page's parent is the
                // target. The exceptions are per-site, not per-relation:
                //  * the Settings→Volume row plays 11 (`:51106`, the C#
                //    quirk — a forward open with the close cue);
                //  * the input screens' Accept rows play NOTHING
                //    (`OnSubmitServerPort` `:53446-53455` and the password
                //    submits `:53331-53335`/`HostAndPlay` `:53359-53417`
                //    have no `PlaySound`) — EXCEPT the IP Accept, below;
                //  * the input screens' Back rows play 11 in vanilla
                //    (`:52185`/`:52336`, `CanceledGivingServerPassword`
                //    `:53339`, `ExitServerPasswordMenu` `:53419-53430` is
                //    SILENT) — the port's Back targets are documented
                //    deviations but the cue follows the vanilla row.
                // W4-g23 union — the IP Accept row (`:52188-52191`,
                // `selectedMenu == 9`) calls `OnSubmitServerIP`, whose
                // `PlaySound(12)` (`:53460`) is g23's tail site. g22 left
                // this arm cue-less for g23's seam; the union lands it on
                // THIS queue (one activation drain), the Enter twin queues
                // the same id in `submit_join_ip`.
                let ip_submit = self.page == Page::JoinIp && *page == Page::JoinPort;
                let back = Self::parent(self.page) == Some(*page);
                // The IP Back row (`OpenMPLobbyUI()`, `Main.cs:52182-52187`)
                // plays 11: it is `parent == Multiplayer` (the lobby stand-in),
                // so `back` covers it.
                let password_back = matches!((self.page, *page), (Page::JoinIp, Page::Multiplayer));
                // W4-g23 union — the two Video-page forward opens that play
                // the CLOSE cue in vanilla: Parallax (`:51370`) and Effects
                // (`:51443`), the `:51106` Volume quirk's twins the g22
                // census diff surfaced (the 75-site replay).
                let close_quirk = (self.page == Page::Settings && *page == Page::Volume)
                    || (self.page == Page::Video
                        && matches!(*page, Page::Parallax | Page::Effects));
                self.pending_cue = if ip_submit {
                    Some("Menu_Tick") // sound 12, `:53460`
                } else if back || password_back || close_quirk {
                    Some("Menu_Close") // sound 11
                } else {
                    Some("Menu_Open") // sound 10
                };
                self.nav_to(*page);
                Action::None
            }
            Act::PickColor(page) => {
                // `Main.selColor = Main.mouseColor; ... Main.menuMode = 25;`
                // (`Main.cs:51626-51630`) / `Main.selColor =
                // Main.MouseBorderColor; ... Main.menuMode = 252;`
                // (`:51635-51639`). The `ColorSlidersSet.SetHSL` calls there
                // are gamepad chrome and are not ported.
                // W4-g22 — both opens play 10 (`:51626`/`:51635`).
                self.pending_cue = Some("Menu_Open");
                self.sel_color = match page {
                    Page::CursorColor => self.settings.mouse_color,
                    _ => self.settings.mouse_border_color,
                };
                self.nav_to(*page);
                Action::None
            }
            Act::Out(action) => match action {
                // W4-g22 — `Main.cs:50260-50266`: the Singleplayer row plays
                // 10 BEFORE `menuMode = 1` (the char-select open).
                Action::Singleplayer => {
                    self.pending_cue = Some("Menu_Open");
                    Action::Singleplayer
                }
                // `Main.cs:50320-50324`: the Quit row sets
                // `GameAskedToQuit = true` (`:50323`) — NO `PlaySound`.
                Action::Quit => Action::Quit,
                Action::Host { port, password } => {
                    // `HostAndPlay` (`Main.cs:53414`): `statusText = Lang.menu[8].Value`.
                    self.set_host_status();
                    Action::Host { port: *port, password: password.clone() }
                }
                Action::Join { addr, password } => {
                    // `OnSubmitServerPort` (`Main.cs:53454`): `menuMode = 14`,
                    // `statusText = Language.GetTextValue("Net.ConnectingTo", getIP)`.
                    self.set_connecting_status();
                    Action::Join { addr: addr.clone(), password: password.clone() }
                }
                // `Main.cs:52333-52338` (menuMode 131 Back): 11 + menuMode = 1.
                Action::CharSelect => {
                    self.pending_cue = Some("Menu_Close"); // `:52336` sound 11
                    Action::CharSelect
                }
                // `ExitServerPasswordMenu` (`Main.cs:53419-53430`): SILENT,
                // clears `Netplay.ServerPassword`; Steam 889 else menuMode 6.
                Action::ExitServerPassword => {
                    self.server_password.clear(); // `:53429`
                    Action::ExitServerPassword
                }
                // `Main.cs:50149-50152` (menuMode 889 Back): 11 + menuMode 6.
                Action::OpenWorldSelect => {
                    self.pending_cue = Some("Menu_Close"); // `:50151` sound 11
                    Action::OpenWorldSelect
                }
                Action::None => Action::None,
                // The confirm pages' rows: the App resolves the page against
                // its front state (the erase and the reopen, `Main.cs
                // :50773-50784`, `:50820-50832`, `:51046-51056`).
                // W4-g22 — Yes plays 10 (`:50776`/`:50823`/`:51049`), No
                // plays 11 (`:50782`/`:50829`/`:51054`); the gamepad-Back
                // `flag5` OR rides the No branch, so Escape queues 11 too.
                Action::ConfirmYes => {
                    self.pending_cue = Some("Menu_Open");
                    Action::ConfirmYes
                }
                Action::ConfirmNo => {
                    self.pending_cue = Some("Menu_Close");
                    Action::ConfirmNo
                }
                // `Lang.menu[131]`'s row: the App opens the
                // `UIAchievementsMenu` overlay (M6-ACH-2).
                // W4-g22 — `Main.cs:50278`: the row plays 10.
                Action::Achievements => {
                    self.pending_cue = Some("Menu_Open");
                    Action::Achievements
                }
                // menuMode 1127 row 2 (`Main.cs:52031-52037`, AUDIT 4 c6732):
                // `Lang.menu[222]` plays 10 (`:52034`) then opens the menuMode
                // 888 `ManageControlsMenu` UIState (`:52035-52036`).
                Action::ManageControls => {
                    self.pending_cue = Some("Menu_Open"); // `:52034` sound 10
                    Action::ManageControls
                }
                // menuMode 0 row 3 (`Main.cs:50297-50302`): `SoundEngine.
                // PlaySound(10)` then `OpenResourcePacksMenu(null)` — the App
                // opens the pack-selection screen (W4-d84).
                Action::ResourcePacks => {
                    self.pending_cue = Some("Menu_Open"); // `:50300`
                    Action::ResourcePacks
                }
                // `UIMultiplayerLobby.GoBackClick` (`UIMultiplayerLobby.cs:1543-
                // 1551`): 11 + the same `menuMode = 12` transition back into the
                // character select with the pending join page.
                Action::Multiplayer => {
                    self.pending_cue = Some(if self.page == Page::Multiplayer {
                        "Menu_Close" // `:1545` sound 11
                    } else {
                        "Menu_Open"
                    });
                    Action::Multiplayer
                }
                // Lobby Join page `UI.New` → `NewWorldClick`
                // (`UIMultiplayerLobby.cs:1524-1534`): 10 + `menuMode = 888` +
                // `new UIWorldCreation()`. The port's host-chain stand-in
                // (DEVIATION c0753) plays 10 and the App sets `menuServer`
                // and opens the character select; the menu stays on the lobby
                // page and is parked by `enter_front`.
                Action::HostAndPlay => {
                    self.pending_cue = Some("Menu_Open");
                    Action::HostAndPlay
                }
                // menuMode 111's display rows (`Main.cs:51538-51611`): the
                // two pending edits play 12 (`:51550`/`:51570`), the
                // fullscreen toggle is silent (`SetDisplayMode`, `:68117-
                // 68281`), and Apply plays 11 (`:51594`).
                Action::CycleResolution => {
                    self.pending_cue = Some("Menu_Tick"); // `:51550`
                    Action::CycleResolution
                }
                Action::ToggleBorderless => {
                    self.pending_cue = Some("Menu_Tick"); // `:51570`
                    Action::ToggleBorderless
                }
                Action::ToggleFullscreen => Action::ToggleFullscreen,
                Action::ApplyDisplay => {
                    self.pending_cue = Some("Menu_Close"); // `:51594`
                    Action::ApplyDisplay
                }
                // No row carries it — only the in-game keybinds' Back/Escape
                // arms produce it. W4-g22 — `IngameFancyUI.Close`'s loud arm
                // plays 11 (`IngameFancyUI.cs:167`).
                Action::ReturnToWorld => {
                    self.pending_cue = Some("Menu_Close");
                    Action::ReturnToWorld
                }
                // menuMode 14 Cancel (`Main.cs:49886-49900`,
                // `CanceledGivingServerPassword` 11 + Disconnect): the
                // connecting overlay's Cancel — 11 rides `pending_cue`, the
                // App's `cancel_connect` does the disconnect + lobby reset.
                Action::CancelConnect => {
                    self.pending_cue = Some("Menu_Close"); // sound 11
                    Action::CancelConnect
                }
                // No row carries it — the connecting-overlay guard above
                // `activate` produces it (W4-g22 DOC-SWEEP).
                // `CanceledGivingServerPassword` (`Main.cs:53337-53343`): the
                // menuMode 31 Back row — 11 (`:53339`) + menuMode 0 + disconnect
                // + clear the password.
                Action::CancelGivingPassword => {
                    self.pending_cue = Some("Menu_Close");
                    self.join_password.clear();
                    Action::CancelGivingPassword
                }
                // W4-g22 DOC-SWEEP — menuMode 200's Load Backup
                // (`Main.cs:50182-50198`): the cue is per-branch (10 when
                // the `.bak` exists, 11 when it does not) and the App
                // owns the probe + the file moves, so the row queues
                // NOTHING here — the App plays after the probe.
                Action::LoadBackup => Action::LoadBackup,
                // W4-g22 DOC-SWEEP — 200's Cancel / 201's Back play 11
                // (`:50202`/`:50221`) before menuMode 0.
                Action::CancelLoadFailed => {
                    self.pending_cue = Some("Menu_Close");
                    Action::CancelLoadFailed
                }
            },
            Act::Toggle(toggle) => {
                // W4-g22 — every settings toggle row plays 12 before the
                // flip (the menuMode 1112/2008/1125/1127 arms, e.g.
                // `Main.cs:51257`/`:51485`/`:51512`/`:51644`/`:51676`/
                // `:52000`); the 889 lobby XORs are the same cue
                // (`:50131`/`:50135`/`:50139`). The cycle rows that play
                // NOTHING in the C# (`:51311` MinimapFrame, `:51319`
                // ResourceSets, `:51338` BossBarText — the cycle helpers draw
                // no sound) keep the cue-less activation.
                if !matches!(
                    toggle,
                    Toggle::MinimapFrame | Toggle::ResourceSets | Toggle::BossBarText
                ) {
                    self.pending_cue = Some("Menu_Tick");
                }
                self.toggle(*toggle);
                Action::None
            }
            // The menuMode 27/272727 bind rows (`Main.cs:51913-51916`,
            // `:51820-51823`): the clicked row opens the capture.
            Act::BindKey { index } => {
                self.set_key = Some(*index);
                Action::None
            }
            // The "Reset to Default" rows: `Main.ResetKeyBindings()` and
            // `setKey = -1` (`Main.cs:51907-51912`), or the map twin restoring
            // the `:51811-51816` seeds inline (`:51809-51819`).
            Act::ResetKeys { map } => {
                // W4-g23 union — BOTH Reset rows play 11 (`:51818` map /
                // `:51911` gameplay — the 75-site census rows g22's window
                // ended before); the restore itself draws nothing.
                self.pending_cue = Some("Menu_Close");
                if *map {
                    self.map_binds = default_map_binds();
                } else {
                    self.keybinds = default_keybinds();
                }
                self.set_key = None;
                Action::None
            }
            Act::Hint(message) => {
                // W4-g23 union — the not-ported rows keep their vanilla
                // activation cue (the C# plays BEFORE the unported body;
                // the cue follows the vanilla row even where the port's
                // action deviates — g22's Back-target principle):
                //  * ManageControls `:52034` plays 10.
                // The `Page::Resolution` rows carry no `Hint` — their
                // 12/12/11 cues ride the `Act::Out` arms above
                // (`Action::CycleResolution`/`ToggleBorderless`/
                // `ApplyDisplay`, `:51550`/`:51570`/`:51594`), so the old
                // Resolution 11/12 arms here were dead and are gone.
                if self.page == Page::Controls {
                    self.pending_cue = Some("Menu_Open"); // `:52034`
                }
                self.hint = Some((*message).to_string());
                Action::None
            }
            Act::SetLanguage(legacy_id) => {
                // `Main.changeTheTitle = true; SetLanguage; SaveSettings`
                // (`Main.cs:49864-49870`). 1213 stays on the language page so
                // the rows redraw in the new language; the first-launch 1212
                // jumps to the title (`Main.cs:49830-49837`).
                // W4-g22 — the cue splits by page: the first-launch picker
                // plays 10 (`:49835`), the settings language page plays 12
                // (`:49868`).
                self.pending_cue = Some(if self.page == Page::LanguageInitial {
                    "Menu_Open"
                } else {
                    "Menu_Tick"
                });
                // A08-0247 / `Main.cs:49866` (1213) and `:49832` (1212):
                // `changeTheTitle = true` — the App re-rolls `SetTitle()`
                // (`:17171-17175` -> `:6675-6681`) after this action.
                self.change_title = true;
                let culture = crate::lang::culture_from_legacy_id(*legacy_id);
                crate::lang::set_language(culture);
                // A08-0261 — the credits cache holds resolved `String`s, while
                // C#'s `LocalizedTextSegment`s point at the live `LocalizedText`
                // objects `ReloadLanguage` rewrites (`LanguageManager.cs:316`).
                // Drop it so the next `step_credits` re-resolves the new culture.
                self.credits = None;
                self.settings.language = culture.name().to_string();
                // C# `SaveSettings` reads the live graphics state
                // (`Main.cs:4383-4401`), not the pre-edit clone: mirror the
                // menu's `display` snapshot over the four display fields
                // before persisting, the same step `toggle()` takes
                // (`:656-658`), so a language pick after
                // `Action::ApplyDisplay` cannot resurrect a stale
                // Fullscreen/Borderless/DisplayWidth/DisplayHeight block
                // (AUDIT 3 c0751).
                let d = self.display;
                d.write_to(&mut self.settings);
                if self.persist {
                    let _ = self.settings.save();
                }
                if self.page == Page::LanguageInitial {
                    // The first-run pick is done: the C# only reads
                    // `_needsLanguageSelect` at `Initialize` (`Main.cs:10941`),
                    // and the port rebuilds `Menu` on every return to the title,
                    // so clear the boot flag to keep the picker a one-shot
                    // (a19-settings-load-9).
                    self.settings.needs_language_select = false;
                    self.nav_to(Page::Main);
                }
                Action::None
            }
        }
    }

    /// Shared body of [`Act::Nav`] / [`Act::PickColor`].
    pub(super) fn nav_to(&mut self, page: Page) {
        self.page = page;
        self.selected = self.first_selectable();
        // `Main.cs:52479`: `focusMenu = -1` is rebuilt from the pointer every
        // `DrawMenu`, so the previous page's hovered row index must not survive
        // the page change - it names a different row (or none) on the new page
        // and, being `hover.or(selected)`, would shadow the keyboard cursor in
        // `Menu::draw`'s `focus` until the pointer moves.
        self.hover = None;
        // AUDIT 4 c6569: the mouse click that navigated here ran through
        // `update_hover`, which latches `focus_keyboard = true` while the
        // pointer is over a row (`Main.cs:53175-53180` only recomputes
        // `focusMenu` from the pointer every `DrawMenu`, there is no
        // mouse-derived keyboard latch). Clear it so `draw` does not
        // synthesise a focus highlight on the new page's first row until the
        // keyboard (arrow keys) re-arms it.
        self.focus_keyboard = false;
        self.keyboard_selected = false;
        // `Main.cs:52453-52472`: a `menuMode` change snaps every
        // `menuItemScale` slot back to 0.8 before the new page's rows draw, so
        // the previous page's focused index cannot carry full size/brightness
        // onto the new page.
        self.item_scale = [0.8; MAX_ITEMS];
        // `Main.cs:50312-50318`: the UI.Credits row sets `menuMode = 3000` and
        // calls `SkyManager.Instance.Activate("CreditsRoll")`; `Activate`
        // resets `_currentTime` only when `_opacity == 0` (`CreditsRollSky.cs:
        // 110-119`, A08-0083). Leaving the page clears `_wantsToBeSeen` through
        // `step_credits`'s `CanPlayCreditsRoll` check (`:53-65`), not here.
        if page == Page::Credits {
            self.activate_credits();
        }
        // Vanilla clears the password on every entry to the password screens:
        // 31 is entered only through the demand, which resets
        // `Netplay.ServerPassword` first (`MessageBuffer.cs:2212-2214`), and 30
        // only through the 889 Start row, which does the same
        // (`Main.cs:50142-50147`).
        match page {
            Page::HostPassword => self.server_password.clear(),
            Page::JoinPassword => self.join_password.clear(),
            _ => {}
        }
        // A grab never follows a page change (vanilla resets `rightLock`
        // in the `!Main.mouseLeft` guard of whichever screen runs next).
        self.bar_grab = None;
        // `if (menuMode != num6) { ... blockMouse = true; ... }`
        // (`Main.cs:52454-52460`): a `menuMode` change arms the colour
        // screen's grab latch, cleared only on release inside the colour block
        // (`:52491-52495`) — so the opening click cannot grab a slider.
        self.color_block_mouse = true;
        self.error = None;
    }

    /// `Main`/`ItemSlot` toggles. Every row changes the stored setting in the
    /// menu's clone; `App::sync_menu_live_render_settings` mirrors the live
    /// renderer gates (`BackgroundEnabled`/`PlayWhenUnfocused`/`TilesSway`)
    /// back after every action (A08-0075), the rest fold on menu close.
    pub(super) fn toggle(&mut self, toggle: Toggle) {
        let s = &mut self.settings;
        match toggle {
            Toggle::AutoSave => s.auto_save = !s.auto_save,
            Toggle::AutoPause => s.auto_pause = !s.auto_pause,
            Toggle::MapEnabled => s.map_enabled = !s.map_enabled,
            Toggle::HidePassword => s.hide_password = !s.hide_password,
            Toggle::PlayWhenUnfocused => s.play_when_unfocused = !s.play_when_unfocused,
            Toggle::PickupText => s.pickup_text = !s.pickup_text,
            // `Main.cs:51272-51276`: `invasionProgressMode++; if (>= 3) { = 0; }`.
            // Increment-and-clamp, not `% 3`, so a stored out-of-range value
            // (settings keeps the raw enum int) resets to 0 like C#.
            Toggle::EventProgress => {
                s.event_progress = s.event_progress.wrapping_add(1);
                if s.event_progress >= 3 {
                    s.event_progress = 0;
                }
            }
            Toggle::PlacementPreview => s.placement_preview = !s.placement_preview,
            Toggle::HighlightNew => s.highlight_new_items = !s.highlight_new_items,
            Toggle::TileGrid => s.tile_grid = !s.tile_grid,
            Toggle::GamepadInstructions => {
                s.gamepad_instructions = !s.gamepad_instructions
            }
            Toggle::FrameSkip => s.frame_skip = (s.frame_skip + 1) % 3,
            Toggle::LightMode => s.light_mode = (s.light_mode + 1) % 4,
            // `Main.cs:51406-51409`: `if (++qaStyle > 3) { qaStyle = 0; }` —
            // increment-and-wrap, not `% 4`, for out-of-range stored values.
            Toggle::Quality => {
                s.quality = s.quality.wrapping_add(1);
                if s.quality > 3 {
                    s.quality = 0;
                }
            }
            Toggle::Background => s.background = !s.background,
            Toggle::Blood => s.blood = !s.blood,
            Toggle::MinersWobble => s.miners_wobble = !s.miners_wobble,
            Toggle::TilesSway => s.tiles_sway = !s.tiles_sway,
            // The menuMode 1125 rows (`Main.cs:51612-51687`).
            // `Main.cSmartCursorModeIsToggleAndNotHold = !...` (`:51641-51646`).
            Toggle::SmartCursorToggle => s.smart_cursor_toggle = !s.smart_cursor_toggle,
            // `Player.SmartCursorSettings.SmartAxeAfterPickaxe = !...`
            // (`Main.cs:51648-51653`).
            Toggle::SmartAxeFirst => s.smart_axe_first = !s.smart_axe_first,
            // `Player.SmartCursorSettings.SmartBlocksEnabled = !...`
            // (`Main.cs:51655-51660`).
            Toggle::SmartBlocks => s.smart_blocks = !s.smart_blocks,
            // `LockOnHelper.CycleUseModes()` (`Main.cs:51674-51678`): the
            // vanilla quirk — ThreeDS cycles back to TargetClosest, not
            // FocusTarget (`LockOnHelper.cs:103-116`).
            Toggle::LockOnPriority => {
                s.lock_on_priority = match s.lock_on_priority {
                    0 => 1, // FocusTarget -> TargetClosest
                    1 => 2, // TargetClosest -> ThreeDS
                    _ => 1, // ThreeDS -> TargetClosest
                };
            }
            // The menuMode 2008 rows (`Main.cs:51466-51537`).
            // `Main.UseStormEffects = !Main.UseStormEffects` (`:51485-51486`).
            Toggle::UseStormEffects => s.use_storm_effects = !s.use_storm_effects,
            // `Main.ForegroundSunlightEffects = !...` (`:51492-51493`).
            Toggle::ForegroundSunlight => s.foreground_sunlight = !s.foreground_sunlight,
            // `Main.UseHeatDistortion = !...` (`:51499-51500`).
            Toggle::UseHeatDistortion => s.use_heat_distortion = !s.use_heat_distortion,
            // `Main.WaveQuality = (Main.WaveQuality + 1) % 4` (`:51513`).
            Toggle::WaveQuality => s.wave_quality = (s.wave_quality + 1) % 4,
            // `Main.UseScreenShake = !...` (`:51519-51520`).
            Toggle::UseScreenShake => s.use_screen_shake = !s.use_screen_shake,
            // `Main.FlashyEffectsWorld = !...` (`:51526-51527`).
            Toggle::FlashyEffectsWorld => s.flashy_effects_world = !s.flashy_effects_world,
            // The menuMode 1127 rows (`Main.cs:51986-52046`).
            // `Main.ReversedUpDownArmorSetBonuses = !...` (`:51998-52002`).
            Toggle::ReversedArmorBonuses => s.reversed_armor_bonuses = !s.reversed_armor_bonuses,
            // The three-state quick-trash cycle (`:52012-52029`): Left Control
            // -> Left Shift -> Disabled -> Left Control.
            Toggle::QuickTrash => {
                if s.quick_trash {
                    s.quick_trash = false;
                    s.disable_left_shift_trash = true;
                } else if s.disable_left_shift_trash {
                    s.disable_left_shift_trash = false;
                } else {
                    s.quick_trash = true;
                    s.disable_left_shift_trash = false;
                }
            }
            // The menuMode 1112 selector rows (`Main.cs:51236-51355`).
            // `CycleSelection` activates the option *before* the current one,
            // wrapping the first to the last (`SelectionHolder.cs:44-58`); the
            // stored key feeds `ui::minimap::style_index` live.
            Toggle::MinimapFrame => {
                s.minimap_frame = cycle_previous(&MINIMAP_FRAME_KEYS, &s.minimap_frame)
            }
            // `CycleResourceSet` — the same backwards walk
            // (`PlayerResourceSetsManager.cs:84-101`).
            Toggle::ResourceSets => {
                s.resource_sets = cycle_previous(&RESOURCE_SET_KEYS, &s.resource_sets)
            }
            // `Main.CycleNPCPortraitMode()` (`Main.cs:41367-41386`): Detailed
            // -> CloseUp -> FullBodyRetro -> Disabled -> Detailed. The C#
            // switch has no default arm, so an out-of-range stored value stays
            // unchanged (A08-0248).
            Toggle::PortraitPreference => {
                s.portrait_preference = match s.portrait_preference {
                    0 => 1,
                    1 => 2,
                    2 => 3,
                    3 => 0,
                    other => other,
                }
            }
            // `BigProgressBarSystem.ToggleShowText()`
            // (`BigProgressBarSystem.cs:239-242`). Stored only — consumed by
            // the boss bar in P4.
            Toggle::BossBarText => s.boss_bar_text = !s.boss_bar_text,
            // `Main.FlashyEffectsInterface = !...` (`:51344-51345`).
            Toggle::FlashyEffectsInterface => {
                s.flashy_effects_interface = !s.flashy_effects_interface
            }
            // The menuMode 889 rows XOR `Main.MenuServerMode` bits
            // (`Main.cs:50127-50140`, `:1462`) — `Main` statics, not config
            // values, so nothing is persisted. While the Lobby bit is off the
            // C# resets `MenuServerMode = ServerMode.None` (`:50087`), which
            // drops both friend bits.
            Toggle::ServerLobby => {
                self.server_lobby = !self.server_lobby;
                if !self.server_lobby {
                    self.server_friends_can_join = false;
                    self.server_friends_of_friends = false;
                }
                return;
            }
            Toggle::ServerFriendsCanJoin => {
                self.server_friends_can_join = !self.server_friends_can_join;
                return;
            }
            Toggle::ServerFriendsOfFriends => {
                self.server_friends_of_friends = !self.server_friends_of_friends;
                return;
            }
        }
        if self.persist {
            // The C# snapshots the settings ONCE on Back, after every edit
            // (`Main.cs:51131-51138` SaveSettings / `:51454-51455`), and
            // `SaveSettings` reads the LIVE display mode (`:4111-4129`). The
            // menuMode 111 rows write their display result to `App.settings`
            // (`ui/ingame_options.rs`), not to this clone, while the menu
            // only mirrors them into `self.display` (`app/clicks.rs:6409`
            // `copy_display_to_menu`) — so a per-toggle `save()` of the bare
            // clone would resurrect a stale Fullscreen/Borderless/
            // DisplayWidth/DisplayHeight block. Write the mirrored snapshot
            // over the four display fields first.
            let d = self.display;
            d.write_to(s);
            let _ = s.save();
        }
    }

    /// `Main.GetInputText`'s Ctrl arm (`Main.cs:20309-20328`) and Shift arm
    /// (`:20331-20342`) over the input screen's string (AUDIT 4 c6568):
    /// Ctrl+Z clears, Ctrl+X copies+clears (`:20315-20319`), Ctrl+C /
    /// Ctrl+Insert copy (`:20320-20323`), Ctrl+V and Shift+Insert paste the
    /// sanitized OS clipboard (`PasteTextIn`, `:20397-20401`, no multi-line),
    /// Shift+Delete copies+clears (`:20333-20337`). Returns `Some(changed)`
    /// when the chord was consumed.
    fn input_text_shortcut(
        &mut self,
        code: winit::keyboard::KeyCode,
        control: bool,
        shift: bool,
        alt: bool,
    ) -> Option<bool> {
        use winit::keyboard::KeyCode as K;
        let target = match self.page {
            Page::JoinIp => &mut self.get_ip,
            Page::JoinPort => &mut self.get_port,
            Page::HostPassword => &mut self.server_password,
            Page::JoinPassword => &mut self.join_password,
            _ => return None,
        };
        let paste = |target: &mut String| {
            if let Some(text) = crate::ui::clipboard::get_text() {
                let text = crate::ui::keyboard::sanitize_clipboard_text(&text, false);
                if !text.is_empty() {
                    target.push_str(&text);
                    return true;
                }
            }
            false
        };
        if control && !alt {
            match code {
                K::KeyZ => {
                    let changed = !target.is_empty();
                    target.clear();
                    Some(changed)
                }
                // A08-0250 / `Main.cs:20315-20323`: the clipboard write is
                // unconditional (`Value = oldString` even for an empty field);
                // only the text change is diff-gated for the 12 cue.
                K::KeyX => {
                    let changed = !target.is_empty();
                    crate::ui::clipboard::set_text(target.as_str());
                    target.clear();
                    Some(changed)
                }
                K::KeyC | K::Insert => {
                    crate::ui::clipboard::set_text(target.as_str());
                    Some(false)
                }
                K::KeyV => Some(paste(target)),
                _ => None,
            }
        } else if shift {
            match code {
                K::Delete => {
                    let changed = !target.is_empty();
                    crate::ui::clipboard::set_text(target.as_str()); // `:20335`
                    target.clear();
                    Some(changed)
                }
                K::Insert => Some(paste(target)),
                _ => None,
            }
        } else {
            None
        }
    }

    pub fn key(&mut self, code: winit::keyboard::KeyCode) -> Action {
        let back = code == winit::keyboard::KeyCode::Escape;
        self.key_with_modifiers(code, false, false, false, back)
    }

    /// `Main.GetInputText` (`Main.cs:20290-20395`)'s Ctrl/Shift arms for the
    /// four legacy input screens (13/131/30/31): Ctrl+Z/X/C/V, Ctrl/Shift+Insert
    /// and Shift+Delete, handed the live modifier snapshot by the event loop
    /// (AUDIT 4 c6568). `back` is `flag5` (`Main.cs:49785`, A08-0252): the
    /// event loop's rebound `Inventory` Back key (Escape on the text-entry
    /// pages); `key` keeps the no-modifier Escape-as-Back entry point for
    /// tests.
    pub fn key_with_modifiers(
        &mut self,
        code: winit::keyboard::KeyCode,
        control: bool,
        shift: bool,
        alt: bool,
        back: bool,
    ) -> Action {
        use winit::keyboard::KeyCode as K;
        // The menuMode 27/272727 capture (`Main.cs:51917-51985`,
        // `:51824-51860`): while `setKey` is open, the first pressed key is
        // stored under its name and the capture closes. Navigation keys are
        // captured too — vanilla's `GetPressedKeys` sees them first (only
        // XNA's `Keys.None` is skipped at `:51923`/`:51830`, which has no
        // winit equivalent).
        //
        // The name is the XNA `Keys` spelling (`string.Concat(pressedKeys[0])`,
        // `:51922`), not winit's debug name: the same string is what
        // `config.json` carries and what [`crate::input_map`] matches against.
        if self.set_key.is_some() && matches!(self.page, Page::Keybindings | Page::MapKeys) {
            let index = self.set_key.unwrap();
            let name = crate::input_map::key_name(code);
            if self.page == Page::Keybindings {
                if let Some(slot) = self.keybinds.get_mut(index) {
                    *slot = name;
                }
            } else if let Some(slot) = self.map_binds.get_mut(index) {
                *slot = name;
            }
            self.set_key = None;
            // `Main.cs:51901-51906` runs the Back branch (`selectedMenu == 15 |
            // flag5`) BEFORE the capture block (`:51917-51925`), and `flag5` is
            // the rebound Inventory Back key (`UILinksInitializer.cs:119-129`,
            // A08-0252). So the Back key stores the bind and then still closes
            // the screen to Settings; the other keys only store. The in-world
            // ManageControls screen is a different UI state, so it keeps the
            // plain capture there.
            if !back || self.in_game_keybinds {
                return Action::None;
            }
        }
        // `Main.GetInputText`'s Ctrl arm (`:20309-20328`) and Shift arm
        // (`:20331-20342`): the clipboard/edit chords are consumed here before
        // any row navigation (AUDIT 4 c6568).
        if !self.connecting
            && matches!(
                self.page,
                Page::JoinIp | Page::JoinPort | Page::HostPassword | Page::JoinPassword
            )
        {
            if let Some(changed) = self.input_text_shortcut(code, control, shift, alt) {
                if changed {
                    self.pending_cue = Some("Menu_Tick");
                }
                return Action::None;
            }
            // A08-0249 / `Main.cs:20309-20364`: while Ctrl (without Alt) is
            // held the `else` arm — the key loop that sets `inputTextEnter`
            // (:20351-20354) and `inputTextEscape` (:20355-20358) — never
            // runs, so an unhandled Ctrl chord must not fall through to the
            // Enter/Escape arms below. Backspace lives outside that if/else
            // (:20369) and stays live.
            if control && !alt && code != K::Backspace {
                return Action::None;
            }
        }
        // The four text-entry pages own the keyboard (`Main.GetInputText` in
        // modes 13/131/30/31, `Main.cs:52111-52114`/`:52276-52281`/
        // `:49891-49898`/`:50014-50021`): W/S and the arrows type into the
        // field and must not move the row cursor or arm `focus_keyboard`. The
        // connecting overlay (`:49948-49985`) has no keyboard row navigation
        // either (AUDIT 4 c6541).
        let row_nav = !self.connecting
            && !matches!(
                self.page,
                Page::JoinIp | Page::JoinPort | Page::HostPassword | Page::JoinPassword
            );
        let count = self.items().len();
        // A5 C0246 — `Main.cs:49785`/`:51132-51138`/`:51901-51906`: the
        // rebound Inventory Back key (`flag5`, the `back` flag) is checked
        // BEFORE the row-navigation and text-edit arms (and after the capture
        // block above, as in `:51901` vs `:51917`), so a Back key rebound to
        // W/S/Arrow/Backspace still reaches the `_ if back` arm instead of
        // moving the cursor or trimming the field.
        match code {
            K::ArrowUp | K::KeyW if row_nav && !back => {
                if count > 0 {
                    self.selected = self.next_selectable(self.selected, -1);
                    self.focus_keyboard = true;
                    self.keyboard_selected = true;
                }
                return Action::None;
            }
            K::ArrowDown | K::KeyS if row_nav && !back => {
                if count > 0 {
                    self.selected = self.next_selectable(self.selected, 1);
                    self.focus_keyboard = true;
                    self.keyboard_selected = true;
                }
                return Action::None;
            }
            K::Backspace if !back => {
                // `Main.GetInputText` pops the last character of the string the
                // screen edits (`Main.cs:20290-20395`, called at `:52114`,
                // `:52277`, `:50017`, `:49894`).
                if !self.connecting {
                    let target = match self.page {
                        Page::JoinIp => Some(&mut self.get_ip),
                        Page::JoinPort => Some(&mut self.get_port),
                        Page::HostPassword => Some(&mut self.server_password),
                        Page::JoinPassword => Some(&mut self.join_password),
                        _ => None,
                    };
                    if let Some(target) = target {
                        // W4-g22 — the change-diff cue (`Main.cs:52115-52118`
                        // / `:52278-52281` / `:50018-50021` / `:49895-49898`):
                        // 12 iff the trim CHANGED the string; an empty-string
                        // backspace is silent.
                        // A08-0251 / `Main.cs:20388-20392`: the Backspace trim
                        // parses the line as `ChatManager.ParseMessage` and
                        // drops a completed `DeleteWhole` tag (`[i:…]`/`[g:…]`)
                        // as a unit, else one character (`delete_last_token`).
                        let before = target.len();
                        crate::chat::delete_last_token(target);
                        if target.len() != before {
                            self.pending_cue = Some("Menu_Tick");
                        }
                    }
                }
                return Action::None;
            }
            // A08-0252 / `Main.cs:49785`: `flag5`
            // (`UILinkPointNavigator.Shortcuts.BackButtonInUse`) is the
            // rebound Inventory trigger, not a literal Escape.
            _ if back => {
                // W4-g22 DOC-SWEEP — the connecting overlay's gamepad Back
                // (`flag5` ORs into the Cancel branch, `Main.cs:49961`):
                // disconnect + 11 (`:49965-49967`), before every other arm.
                if self.connecting {
                    self.pending_cue = Some("Menu_Close");
                    return Action::CancelConnect;
                }
                // The in-world keybinds screen closes back to gameplay
                // (`IngameFancyUI.Close`'s GoBack).
                if self.in_game_keybinds {
                    // W4-g22 — the loud close plays 11
                    // (`IngameFancyUI.cs:167`).
                    self.pending_cue = Some("Menu_Close");
                    return Action::ReturnToWorld;
                }
                // `UIMultiplayerLobby.HandleBackButtonUsage` (`:1538-1551`):
                // the lobby's gamepad Back is `GoBackClick` — 11 + the
                // `menuMode = 12` transition into the character select with the
                // pending join page, not the main menu.
                if self.page == Page::Multiplayer {
                    self.pending_cue = Some("Menu_Close");
                    return Action::Multiplayer;
                }
                // The confirm pages walk no parent: vanilla's gamepad Back
                // (`flag5`) ORs into the No branch (`Main.cs:50779-50784`,
                // `:50826-50832`, `:51052-51056`), so Escape resolves the No
                // row and the App handles it per page.
                if matches!(
                    self.page,
                    Page::ConfirmDeletePlayer | Page::ConfirmDeleteWorld | Page::ConfirmDiscard
                ) {
                    return self.activate(2);
                }
                // W4-g22 DOC-SWEEP — 200/201's gamepad Back ORs into the
                // Cancel/Back row (`Main.cs:50199`/`:50218`'s `| flag5`),
                // the third row on both pages.
                if matches!(self.page, Page::LoadFailedBackup | Page::LoadFailedNoBackup) {
                    return self.activate(2);
                }
                // The 1.4.6.2 Back/Escape targets that are NOT plain page
                // walks (`flag5` ORs into each screen's Back row):
                match self.page {
                    // `Main.cs:52333-52338`: 11 + menuMode = 1 (char select).
                    Page::JoinPort => {
                        self.pending_cue = Some("Menu_Close");
                        return Action::CharSelect;
                    }
                    // `Main.cs:49938-49942` -> `CanceledGivingServerPassword`
                    // (`:53337-53343`): 11 + menuMode 0 + disconnect + clear.
                    Page::JoinPassword => {
                        self.pending_cue = Some("Menu_Close");
                        self.join_password.clear();
                        return Action::CancelGivingPassword;
                    }
                    // `Main.cs:50061-50065` -> `ExitServerPasswordMenu`
                    // (`:53419-53430`): SILENT; clears the password; Steam 889,
                    // else menuMode 6 (world select — the port has no Steam).
                    Page::HostPassword => {
                        self.server_password.clear();
                        return Action::ExitServerPassword;
                    }
                    // `Main.cs:50149-50152`: 11 + menuMode 6 (world select).
                    Page::ServerSettings => {
                        self.pending_cue = Some("Menu_Close");
                        return Action::OpenWorldSelect;
                    }
                    _ => {}
                }
                if let Some(parent) = Self::parent(self.page) {
                    // W4-g22 — Escape stands in for the gamepad Back
                    // (`flag5`, `Main.cs:49785`): every Back arm it ORs into
                    // plays 11 (`:51135`/`:50151`/`:52336`/`:51067`/...) —
                    // EXCEPT HostPassword, whose menuMode 30 Back/`flag5` arm
                    // calls `ExitServerPasswordMenu` (`Main.cs:50061-50065`
                    // -> `:53419-53430`) with NO `PlaySound` (AUDIT 3 c0752;
                    // the same silent row as the click arm's
                    // `host_password_back`).
                    if self.page != Page::HostPassword {
                        self.pending_cue = Some("Menu_Close");
                    }
                    // AUDIT 4 c6543-c6546: route the hop through `nav_to` so
                    // the reset matches the click-Back path — `selected =
                    // first_selectable()` (JoinIp row 0 is a heading), `error
                    // = None`, the password clears and the credits scroll.
                    self.hint = None;
                    self.nav_to(parent);
                }
                return Action::None;
            }
            K::Enter | K::NumpadEnter => {
                // W4-g22 DOC-SWEEP / AUDIT 4 c6547 — while the connecting
                // overlay is live (menuMode 14 / netMode 1, `Main.cs:49948-
                // 49985`) `inputTextEnter` is never read in that arm: only
                // Cancel (`selectedMenu == 1`, `:49961`) or the gamepad Back
                // (`flag5`, the Escape arm) cancels. Enter is inert here.
                if self.connecting {
                    return Action::None;
                }
                // The input screens submit on Enter no matter which row the
                // cursor sits on (`Main.inputTextEnter`): 13 calls
                // `OnSubmitServerIP` (`:52188-52191` — the `!array2[2]` of the
                // guard is a vanilla quirk that never disables it, since
                // `array2[2]` is only ever set on 131), 131 keeps its
                // `!array2[2]` gate (`:52339`), and 30/31 submit
                // unconditionally (`:50066`, `:49943`).
                match self.page {
                    Page::JoinIp => {
                        self.submit_join_ip();
                        return Action::None;
                    }
                    Page::JoinPort => {
                        // `Main.cs:52339-52342` (`!array2[2] && inputTextEnter`)
                        // -> `OnSubmitServerPort` (`:53446-53455`): connect at
                        // once (menuMode 14), no PlaySound; the parsed port is
                        // the one the address carries.
                        self.pending_cue = None;
                        return match parse_port(&self.get_port) {
                            Some(_) => {
                                // `OnSubmitServerPort` (`Main.cs:53454`):
                                // `statusText = Language.GetTextValue(
                                // "Net.ConnectingTo", getIP)`.
                                self.set_connecting_status();
                                Action::Join {
                                    addr: self.join_addr(),
                                    password: String::new(), // autoPass = false
                                }
                            }
                            None => Action::None,
                        };
                    }
                    // `Main.cs:50061-50068`: Enter is `inputTextEnter` and
                    // runs `HostAndPlay`; the `selectedMenu == 3` / `flag5`
                    // Back arm is click-based (`selectedMenu` is assigned only
                    // on the left-click release, `Main.cs:53185-53188`) or
                    // gamepad Back (`flag5` = the Escape arm above), so a
                    // merely hovered Back row must not turn Enter into
                    // `ExitServerPasswordMenu` (A08-0077).
                    Page::HostPassword => return self.host_and_play(),
                    Page::JoinPassword => return self.send_join_password(),
                    _ => {}
                }
            }
            _ => return Action::None,
        }
        // A08-0077 / `Main.cs:53185-53188`: plain Enter is inert on the
        // non-input DrawMenu pages (`inputTextEnter` is read only in modes
        // 13/131/30/31) — keep it for the row chosen with the arrow keys
        // (`keyboard_selected`), never for a row the mouse merely hovers.
        if self.keyboard_selected {
            return self.activate(self.selected);
        }
        Action::None
    }

    /// `Main.OnSubmitServerIP` (`Main.cs:53457-53463`): store the text, then
    /// `menuMode = 131` and `clrInput()` (the key-state reset, `:20281-20285`).
    /// No validation — the vanilla quirk above lets a blank IP through.
    /// W4-g23 union: the `PlaySound(12)` (`:53460`) rides g22's `pending_cue`
    /// (ONE activation drain) — the Enter path (`:52188-52191`) queues here;
    /// the Accept row queues the same id in `activate`'s `Act::Nav` arm.
    fn submit_join_ip(&mut self) {
        // `main_sounds_batch3::on_submit_server_ip_cue()` pins the id (12).
        self.pending_cue = Some("Menu_Tick"); // `:53460`
        self.nav_to(Page::JoinPort);
    }

    /// `Main.HostAndPlay` (`Main.cs:53359-53417`) as the port's host action:
    /// the listen port is fixed at 7777 (`:53411`); the password travels with
    /// the request (`OnSubmitServerPassword`, `:53347-53348`).
    fn host_and_play(&mut self) -> Action {
        // `Main.cs:53414`: `statusText = Lang.menu[8].Value`.
        self.set_host_status();
        Action::Host { port: 7777, password: self.server_password.clone() }
    }

    /// `Main.OnSubmitServerPasswordFromRequest` (`Main.cs:53331-53335`): the
    /// join continues with the typed password on the open connection (the
    /// App sends `38 Password`), against the address collected on 13/131
    /// (`OnSubmitServerPort`, `Main.cs:53446-53455`).
    fn send_join_password(&mut self) -> Action {
        // `OnSubmitServerPort` (`Main.cs:53454`) already set `statusText`;
        // keep it filled for the overlay when the submit re-enters mode 14.
        self.set_connecting_status();
        Action::Join {
            addr: self.join_addr(),
            password: self.join_password.clone(),
        }
    }

    /// `statusText = Language.GetTextValue("Net.ConnectingTo", getIP)`
    /// (`Main.cs:52094`, `:52180`, `:53454`): the A08-0085 status row.
    fn set_connecting_status(&mut self) {
        self.status = Some(crate::lang::text_args(
            "Net.ConnectingTo",
            &[self.get_ip.clone()],
        ));
    }

    /// `statusText = Lang.menu[8].Value` (`HostAndPlay`, `Main.cs:53414`).
    fn set_host_status(&mut self) {
        self.status = Some(crate::lang::menu(8));
    }

    /// The join address `getIP + ":" + ListenPort` (`OnSubmitServerPort`,
    /// `Main.cs:53448-53455`): built from the PARSED u16 port — never the raw
    /// `get_port` text (`" 5 "` parses to 5 for the gate, so the address must
    /// say `host:5`, not `host: 5 `) — and a trimmed IP. An IPv6 literal
    /// (`::1`) is bracketed: C# resolves the host separately (`Dns`, `getIP`
    /// is never concatenated), `ToSocketAddrs` needs `[ipv6]:port`.
    pub(super) fn join_addr(&self) -> String {
        let host = self.get_ip.trim();
        let host = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]")
        } else {
            host.to_string()
        };
        match parse_port(&self.get_port) {
            Some(port) => format!("{host}:{port}"),
            None => format!("{host}:{}", self.get_port.trim()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode as K;

    fn menu(page: Page) -> Menu {
        let mut m = Menu::new(crate::settings::Settings::default(), "Test".into());
        m.page = page;
        m.persist = false;
        m
    }

    /// A5 C0246 — `Main.cs:49785`/`:51132-51138`/`:51901-51906`: the rebound
    /// Inventory Back key (`flag5` = `back`) is checked BEFORE the row-nav and
    /// Backspace arms, so a Back key bound to W/S/Arrow/Backspace still runs
    /// the Back branch instead of moving the cursor or trimming the field.
    #[test]
    fn a5_c0246_back_precedes_nav_and_backspace() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // W/S/ArrowUp/ArrowDown as the rebound Back key: each closes JoinPort
        // (menuMode 131 Back -> CharSelect) instead of navigating rows.
        for code in [K::KeyW, K::KeyS, K::ArrowUp, K::ArrowDown] {
            let mut m = menu(Page::JoinPort);
            let selected = m.selected;
            assert!(matches!(
                m.key_with_modifiers(code, false, false, false, true),
                Action::CharSelect
            ));
            assert_eq!(m.selected, selected, "{code:?} with back=true must not navigate");
            assert_eq!(m.take_cue(), Some("Menu_Close"));
        }
        // Backspace as the rebound Back key on a password field: Back wins,
        // the field is not trimmed.
        let mut m = menu(Page::JoinPassword);
        m.join_password = "secret".into();
        assert!(matches!(
            m.key_with_modifiers(K::Backspace, false, false, false, true),
            Action::CancelGivingPassword
        ));
        assert_eq!(m.join_password, "", "the Back branch clears the password, no trim");
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // A page with no Back arm still routes the rebound key to Back, not nav.
        let mut m = menu(Page::Main);
        let selected = m.selected;
        assert!(matches!(
            m.key_with_modifiers(K::KeyS, false, false, false, true),
            Action::None
        ));
        assert_eq!(m.selected, selected, "back must not move Main's cursor");
        // Without `back`, the same keys keep their nav/text meaning.
        let mut m = menu(Page::Main);
        let selected = m.selected;
        m.key_with_modifiers(K::KeyS, false, false, false, false);
        assert_ne!(m.selected, selected, "KeyS still navigates when not Back");
        let mut m = menu(Page::JoinPassword);
        m.join_password = "secret".into();
        m.key_with_modifiers(K::Backspace, false, false, false, false);
        assert_eq!(m.join_password, "secre", "Backspace still trims when not Back");
    }

    /// A5 C0246 — `Main.cs:51901-51906` vs `:51917-51925`: on Keybindings the
    /// Back branch runs before the setKey capture saves-and-closes; the bind
    /// is stored and the page still closes to Settings, even when the current
    /// Back key is W/S/Arrow/Backspace.
    #[test]
    fn a5_c0246_keybind_capture_with_back_key_stores_and_closes() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        for code in [K::KeyW, K::KeyS, K::ArrowUp, K::ArrowDown, K::Backspace] {
            let mut m = menu(Page::Keybindings);
            m.set_key = Some(0);
            m.keybinds[0] = "I".into();
            assert!(matches!(
                m.key_with_modifiers(code, false, false, false, true),
                Action::None
            ));
            assert_eq!(m.keybinds[0], crate::input_map::key_name(code), "the bind was stored");
            assert_eq!(m.set_key, None, "capture closed");
            assert_eq!(m.page, Page::Settings, "{code:?} Back closes Keybindings to Settings");
            assert_eq!(m.take_cue(), Some("Menu_Close"));
        }
        // A non-Back key still stores the bind and stays on Keybindings.
        let mut m = menu(Page::Keybindings);
        m.set_key = Some(0);
        m.key_with_modifiers(K::KeyS, false, false, false, false);
        assert_eq!(m.keybinds[0], "S");
        assert_eq!(m.set_key, None);
        assert_eq!(m.page, Page::Keybindings, "only the Back key closes the page");
        assert_eq!(m.take_cue(), None);
    }
}
