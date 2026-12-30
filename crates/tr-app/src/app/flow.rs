//! The front-end flow state machine — the `Main.menuMode == 888` half of
//! the single-mode invariant (`Main.cs:52438-52448`): the screen enum, the
//! keyboard session payloads, the flow-state table and the `TR_UI` presets.
//! (A5: extracted from `main.rs`; the behaviour trait that routes the
//! screens lives in this module too.)

use crate::app::App;
use crate::assets;
use crate::menu;
use crate::render::entities::PlayerAssets;
use crate::ui;
use crate::ui::text::font_width;
use glam::Vec2;
use tr_render::SpriteRenderer;
use winit::event::KeyEvent;
use winit::keyboard::{KeyCode, PhysicalKey};

/// The modern front-end screens (`Main.menuMode == 888`, `Main.cs:52438-
/// 52448`). `App.front` owns one of these while `App.menu` is `None` — the
/// same single variable `Main.menuMode` is; exactly one side is live, never
/// both (Review Focus 1). The Task 6-8 screens join as their own variants.
/// The Keyboard payload keeps the live textbox state, so the enum is
/// `Clone`-only (`CharCreation`/`WorldCreation` payloads make it so anyway).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FrontScreen {
    /// `_characterSelectMenu` — the one `UICharacterSelect` singleton
    /// (`Main.cs:1134`); the port's list lives on `App.players`.
    CharSelect,
    /// `_worldSelectMenu` (`Main.cs:1136`); the list lives on `App.worlds`.
    WorldSelect,
    /// Task 7's `UICharacterCreation` — the draft plus the screen state the
    /// C# keeps on the `UIState` itself (`_selectedPicker`, `_lastSelected-
    /// Hairstyle`'s gate, the slider lock). The payload is the exact value the
    /// mode-40 round-trip parks in `App.front_backup`
    /// (`UICharacterCreation.BackupConfirmationState`, `:152`, parked at `:1242`).
    CharCreation(ui::char_creation::CreationState),
    /// Task 8's `UIWorldCreation` — the draft carries every option the screen
    /// edits (`_optionwWorldName`/`_optionSeed` and the size/difficulty/evil
    /// picks, `UIWorldCreation.cs:51-143`); the C# keeps no other screen state
    /// (the description panel swaps draw-side from the hover), so the payload
    /// is the plain draft.
    WorldCreation(ui::world_creation::NewWorldDraft),
    /// Task 6's `UIVirtualKeyboard` — the plan Task 5 enum arm, live now:
    /// the card renames and `TR_UI=vk` open it. Boxed: the session's `back`
    /// target is another `FrontScreen`.
    Keyboard(Box<KeyboardSession>),
    /// S1-E-17's `UIWorldLoad` (`UIWorldLoad.cs:16`) — the world-generation
    /// progress screen (`WorldGen.CreateNewWorld`, `WorldGen.cs:6553-6560`).
    /// The payload is the screen's own state (`UIWorldLoad.cs:18-22`'s
    /// `_progressBar`/`_progressMessage`/`_progress`); the live generation
    /// job rides `App.world_gen_job` (the `WorldGenerator.CurrentController`
    /// statics). The completion tail hops to the world select
    /// (`worldGenCallback`'s `menuMode = 6`, `WorldGen.cs:6537-6551` →
    /// `Main.cs:50834-50837`).
    WorldLoad(Box<ui::world_load::WorldLoadState>),
    /// W4-d85's `UIReportsPage` (`UIReportsPage.cs:16`) — the Workshop
    /// issue-log screen `Main.OpenReportsMenu` opens (`Main.cs:53796-
    /// 53807`). The payload carries the reporters' log (empty in the
    /// port — no issue-report pipeline), the live scroll (the ctor's
    /// `GoToBottom`, `:125`) and the Back target (`_previousUIState` +
    /// `_menuIdToGoBackTo`, `:36-41`).
    Reports(Box<ReportsState>),
    /// W4-d85's `UIWorldCreationAdvanced` (`UIWorldCreationAdvanced.cs:17`)
    /// — the Advanced seed tab `ClickAdvancedSeedMenu` opens
    /// (`UIWorldCreation.cs:509-515`). The payload is the shared draft
    /// (the C#'s `_creationState` reference — the toggles write through).
    WorldCreationAdvanced(ui::world_creation::NewWorldDraft),
    /// W4-d85's `UIWorldCreationAdvancedSecretSeedsList`
    /// (`UIWorldCreationAdvancedSecretSeedsList.cs:17`) — the unlocked
    /// micro-seed toggles. The payload carries the shared draft and the
    /// list's own `UIScrollbar.ViewPosition`.
    SecretSeedsList(Box<SecretSeedsState>),
    /// W4-d84 row 6's `UIResourcePackInfoMenu` (`UIResourcePackInfoMenu.cs:15`)
    /// — the pack-info screen the selection menu's info button opens
    /// (`UIResourcePackSelectionMenu.Click_Info`, `:266-273`). The payload is
    /// the screen's own state (`_pack`/`_resourceMenu`/the scrollbar); Back
    /// restores the exact parent selection screen (`GoBackClick`, `:170-173`
    /// — `SetState(_resourceMenu)`, no re-list).
    ResourcePackInfo(Box<ui::resource_pack_info::PackInfoState>),
    /// W4-d84 row 5's `UIResourcePackSelectionMenu`
    /// (`UIResourcePackSelectionMenu.cs:17`) — the two-list pack screen
    /// (`Main.OpenResourcePacksMenu`, `Main.cs:53820-53824`). The payload is
    /// the screen's own state (`_packsList` + the two list scrolls + the
    /// `_uiStateToGoBackTo` target); `enter_front` re-lists from the config
    /// (`AssetInitializer.CreateResourcePackList`), the ctor's
    /// `PopulatePackList` (`:57`).
    ResourcePackSelection(Box<ui::resource_packs::PackSelectionState>),
    /// W4-d84 row 2's `UIWorkshopSelectResourcePackToPublish`
    /// (`UIWorkshopSelectResourcePackToPublish.cs:17`) — the publishable
    /// pack list the hub's Publish-Packs button opens
    /// (`Click_OpenResourcePackPublishMenu`, `UIWorkshopHub.cs:160-164`).
    /// The payload is the screen's own state (`_entries` + the list
    /// scroll + the `_menuToGoBackTo` target); `enter_front` re-lists
    /// (`OnActivate` → `PopulateEntries`, `:128-151`).
    WorkshopPublishPacks(Box<ui::workshop_publish::PublishPacksState>),
    /// W4-d84 row 3's `UIWorkshopSelectWorldToPublish`
    /// (`UIWorkshopSelectWorldToPublish.cs:16`) — the valid-world publish
    /// list the hub's Publish-Worlds button opens
    /// (`Click_OpenWorldPublishMenu`, `UIWorkshopHub.cs:174-178`). The
    /// payload is the screen's own state (`_entryList` + the list scroll +
    /// the `_menuToGoBackTo` target); `enter_front` re-lists (`OnActivate`
    /// → `PopulateEntries`, `:125-149`: `Main.LoadWorlds`, drop `!IsValid`,
    /// the favourite/name/file sort).
    WorkshopPublishWorlds(Box<ui::workshop_publish::PublishWorldsState>),
    /// W4-d84 row 4's `UIWorkshopWorldImport` (`UIWorkshopWorldImport.cs:18`)
    /// — the subscribed-world import list the hub's Import-Worlds button
    /// opens (`Click_OpenWorldImportMenu`, `UIWorkshopHub.cs:146-150`). The
    /// payload is the screen's own state (`_worldList` + the list scroll +
    /// the `_uiStateToGoBackTo` target); `enter_front` re-lists
    /// (`OnActivate`, `:131-140` — `UpdateWorkshopWorldList` is always empty
    /// without Steam, `:142-153`).
    WorkshopImportWorlds(Box<ui::workshop_publish::ImportWorldsState>),
    /// W4-d84 row 1's `UIWorkshopHub` (`UIWorkshopHub.cs:14`) — the 2x2
    /// button grid over the workshop screens. The menuMode 0 main-menu row
    /// opens it only with Steam (`Main.cs:50283-50294`); the no-Steam port
    /// reaches it through `TR_UI=wshub`. The payload is `_previousUIState`
    /// (`:16`) — null from the menu row, so Back closes to `menuMode = 0`
    /// (`HandleBackButtonUsage`, `:334-344`).
    WorkshopHub(Box<ui::workshop_hub::HubState>),
    /// W4-d86's `AWorkshopPublishInfoState<T>` (the two 46-line subclasses) —
    /// the publish-info form `Publish` / a publish-row click opens. The
    /// payload is the form's own data machine plus the parked select screen
    /// (`_previousUIState`, `AWorkshopPublishInfoState.cs:23`). K9-6.
    WorkshopPublishInfo {
        state: Box<ui::workshop_publish_info::WorkshopPublishInfoState>,
        back: Option<Box<FrontScreen>>,
    },
}

/// The `UIWorldCreationAdvancedSecretSeedsList` payload — the shared
/// draft plus the screen's scroll (`_scrollbar`, `:27`) and the persistent
/// `SecretSeedsTracker.SeedsForInterface` row set (the `"SecretSeeds"` config
/// list, seeded at [`crate::app::mod::App::enter_front`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SecretSeedsState {
    pub(crate) draft: ui::world_creation::NewWorldDraft,
    pub(crate) scroll: f32,
    /// `SecretSeedsTracker._seedsForConfig` (`SecretSeedsTracker.cs:8`): the
    /// `TextThatWasUsedToUnlock` strings the player has unlocked across
    /// sessions. `interface_rows_with_tracker` widens the draft's row set with
    /// them, and enabling a row appends through
    /// `Settings::track_secret_seed` (`WorldGen.cs:510-519`).
    pub(crate) tracked: Vec<String>,
    /// The Apply panel's `FadedMouseOut` latch (`UIWorldCreationAdvancedSecret
    /// SeedsList.cs:376-377`, `:404-409`): false keeps the ctor 0.7 until the
    /// pointer first enters, then the panel holds the C#-persistent 0.8
    /// (`SecretSeedsTracker`'s `_backButton.BackgroundColor`). Fresh `false`
    /// per `SecretSeedsOpen`, like the C# `new UIWorldCreationAdvancedSecret
    /// SeedsList` state (`UIWorldCreationAdvanced.cs:209`). c1149/c1150.
    pub(crate) back_faded: bool,
}

/// The `UIReportsPage` payload — the screen's own state
/// (`UIReportsPage.cs:18-34`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReportsState {
    /// The merged reporter log (`PopulateLogs`'s time-ordered rows).
    pub(crate) reports: Vec<ui::reports::Report>,
    /// `UIScrollbar.ViewPosition` — the `GoToBottom` open position
    /// (`detached_content - view`, clamped, A08-0053; `UIReportsPage.cs:125`).
    pub(crate) scroll: f32,
    /// `_previousUIState` — the front screen Back returns to.
    pub(crate) back_front: Option<FrontScreen>,
    /// `_menuIdToGoBackTo` — the legacy page Back returns to when the
    /// reports opened over a menu page (`Main.menuMode` at the open).
    pub(crate) back_page: Option<menu::Page>,
    /// The Back panel's `FadedMouseOut` latch (`UIReportsPage.cs:224-228`):
    /// false keeps the ctor 0.7 until the pointer first enters, then the
    /// panel settles at the C#-persistent 0.8.
    pub(crate) back_faded: bool,
    /// `_isScrollbarAttached` (`UIReportsPage.cs:23`) — sticky: once the bar
    /// has attached, a later detach uses the `(0, 1)` list width (`:198`),
    /// never the ctor `(-10, 1)` (`c1191`).
    pub(crate) ever_attached: bool,
}

/// The App-side payload of `FrontScreen::Keyboard` — the plan's
/// `KeyboardRequest` (`label`, `initial`, on-submit target) split into the
/// [`ui::keyboard::Request`] ctor args, the live [`ui::keyboard::KeyboardState`]
/// both the on-screen keys and the physical keyboard edit, and the screen the
/// Cancel/Submit tails return to (the `_cancelAction` target,
/// `UIVirtualKeyboard.cs:88-90`; the tails reopen the select screens,
/// `UICharacterListItem.cs:209-220`, `UIWorldListItem.cs:419-429`). `None`
/// backs the in-game chest rename — the tail returns to gameplay
/// (`IngameFancyUI.Close`'s `inFancyUI = false`, `:162-188`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeyboardSession {
    pub(crate) request: ui::keyboard::Request,
    pub(crate) state: ui::keyboard::KeyboardState,
    pub(crate) back: Option<FrontScreen>,
    /// Which submit tail runs — the card renames (research/19 M1) or the
    /// character creator's naming flows (`Click_Naming` -> `OnFinishedNaming`,
    /// `UICharacterCreation.cs:1681-1687`; `Click_NamingAndCreating` ->
    /// `OnFinishedNamingAndCreating` -> `FinishCreatingCharacter`, `:1689-1703`).
    pub(crate) tail: KeyboardTail,
    /// The card index the rename tails write back to — `RenameButtonClick`'s
    /// `this._data` (`UICharacterListItem.cs:197-207`, `UIWorldListItem.cs:
    /// 407-417`): the keyboard belongs to ONE card, so the submit does not
    /// search the list by name (`App.players`/`App.worlds` index). `None` on
    /// every non-rename session.
    pub(crate) rename_index: Option<usize>,
    /// The `_textBox.TextColor`/`_label.TextColor` tint
    /// (`UIVirtualKeyboard.cs:875-878`): assigned at the tail of `DrawSelf`,
    /// and the children draw in `DrawChildren` AFTER `DrawSelf`
    /// (`UIElement.cs:224-234`), so the frame's own textbox/label use this
    /// frame's tint (A08-0207). Updated before the draw pass reads it.
    pub(crate) text_tint: [f32; 4],
}

/// The keyboard's on-submit behaviour (`UIVirtualKeyboard.cs:88-90`'s event pair).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum KeyboardTail {
    /// The character-card rename (`UICharacterListItem.OnFinishedSettingName`,
    /// `:209-215`): the trimmed name lands through `PlayerFileData.Rename`
    /// (`IO/PlayerFileData.cs:210-217` — the `.plr` read-modify-write,
    /// research/19 M1), then `OpenCharacterSelectUI` re-lists.
    Rename,
    /// The world-card rename (`UIWorldListItem.OnFinishedSettingName`,
    /// `:419-424`): the trimmed name lands through `WorldFileData.Rename` ->
    /// `WorldGen.RenameWorld` (`IO/WorldFileData.cs:447-456`,
    /// `WorldGen.cs:6667-6671` — the world file's header rewrite), then the
    /// rename callback's `menuMode = 6` reopens the world select.
    WorldRename,
    /// `Click_Naming` (`:1681-1687`): the name lands in the draft through
    /// `OnFinishedNaming` (`:1705-1710`), the creation screen returns; a cancel
    /// keeps the old name (`OnCanceledNaming`, `:1712-1715`).
    Name,
    /// `Click_NamingAndCreating` with an empty name (`:1689-1698`): the name
    /// lands, then `FinishCreatingCharacter` runs (`:1701`).
    NameAndCreate,
    /// `Click_SetName`'s submit (`UIWorldCreation.cs:693-699` ->
    /// `OnFinishedSettingName`, `:730-735`): the trimmed name lands in the
    /// world draft, the creation screen returns.
    WorldName,
    /// `OpenSeedInputMenu`'s submit (`:706-712` -> `OnFinishedSettingSeed`,
    /// `:821-902`): the trimmed seed lands in the draft, the classic-option
    /// select + micro-seed enable arms run (W4-d85; the ring particles stay
    /// unported), the creation screen (or Advanced tab) returns.
    WorldSeed,
    /// `Click_NamingAndCreating` with an empty name (`UIWorldCreation.cs:
    /// 714-723`): the name lands, then `FinishCreatingWorld` runs.
    WorldNameAndCreate,
    /// The chest rename (`IngameFancyUI.cs:147-156`): submit runs
    /// `ChestUI.RenameChestSubmit` + `Close(quiet: true)`, cancel runs
    /// `ChestUI.RenameChestCancel` + `Close(quiet: true)` — both tails land
    /// back in gameplay.
    ChestRename,
    /// The sign editor (`IngameFancyUI.cs:136-145`): submit runs
    /// `Main.SubmitSignText` + `Close(quiet: true)` (`Main.cs:41774-41784`
    /// — sound 12, `Sign.TextSign`, the netMode-1 `47` send), cancel runs
    /// `Main.InputTextSignCancel` + `Close(quiet: true)` (`:20097-20106` —
    /// the cancel cache parks the live text, `npcChatText` re-reads the
    /// stored record). Both tails land back in gameplay. W4-f22.
    SignEdit,
    /// The debug commands list's search bar (`UIWrappedSearchBar.cs:172-198`):
    /// submit runs `SubmitVirtualText` (`SetContents(text.Trim())` +
    /// `GoBackFromVirtualKeyboard` — `SetState(this)` restores the list),
    /// cancel restores the list unchanged. Both tails land back on the
    /// overlay (`back: None` — the overlay lives on the App, not the flow).
    DebugCommandSearch,
    /// The loadouts list's search bar — the same `UIWrappedSearchBar`
    /// pair, plus the static `_lastSearch` latch
    /// (`UIDebugLoadoutsList.cs:94`).
    DebugLoadoutSearch,
    /// `UIWorldGenDebug`'s pass-list search bar (`UIWorldGenDebug.cs:1026-
    /// 1042`): `SubmitVirtualText` (`UIWrappedSearchBar.cs:185-189`) trims the
    /// text into `searchText` and `SetState(this)` returns to the loading
    /// screen with the overlay still open (`back: Some(WorldLoad)`); cancel
    /// returns with the query unchanged. The F5 overlay line hides the rows
    /// `MatchesSearch` rejects (`:1370-1410`).
    WorldGenDebugSearch,
    /// W4-d84 row 4's world import (`UIWorkshopImportWorldListItem.cs:
    /// 102-121`): submit runs `OnFinishedSettingName` — without
    /// `SocialAPI.Workshop` the import is a no-op and the keyboard stays
    /// open (the port surfaces the documented notice); cancel runs
    /// `GoBackHere` (sound 11 + the parked import screen).
    WorldImport,
}

/// One click into the front-end flow — the rows of the
/// [`next_flow_state`] table. The card actions carry the clicked index where
/// the App needs it (`FlowClick::CharDelete(i)` parks the confirm target the
/// way `Main.selectedPlayer` is parked, `UICharacterListItem.cs:246-249`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlowClick {
    /// `GoBackClick`: `menuMode = 0` (`UICharacterSelect.cs:116-120`).
    CharBack,
    /// `UILinksInitializer.FancyExit` case 1 (`:2312-2319`): the screens whose
    /// draw installs `UILinkPointNavigator.Shortcuts.BackButtonCommand = 1`
    /// (reports `UIReportsPage.cs:238`, pack-info `UIResourcePackInfoMenu.cs:196`)
    /// close the front-end to the main menu with sound 11 — NOT the silent
    /// Back *click* those screens own.
    FrontBackToMain,
    /// `NewCharacterClick` (`:108-114`): `Main.PendingPlayer = new Player()`,
    /// `menuMode = 888` + `SetState(new UICharacterCreation(...))` — a fresh
    /// draft on the creation screen.
    CharNew,
    /// `PlayGame` (`UICharacterListItem.cs:257-262`) -> `SelectPlayer`'s
    /// single-player tail `menuMode = 6` (`Main.cs:68094-68099`) -> 888 world
    /// select (`GoToWorldSelect`, `Main.cs:49515-49524`; the mode-6 arm is
    /// `Main.cs:50834-50837`). The card index rides along for the double-click
    /// arm (`UICharacterListItem.cs:69-70`); `apply_front_flow` uses it to read
    /// the card's `.plr` (`read_player_file`), hydrate research/favorites/
    /// powers/player name/session difficulty, park `play_player`, and — with
    /// `pending_mp_join` set (mode 12) — run the pending
    /// `OpenMPLobbyUI_SetJoinPage` callback (`Main.cs:68058-68063`) to open
    /// `Page::Multiplayer` instead of the world select.
    CharPlay(usize),
    /// `DeleteButtonClick` (`UICharacterListItem.cs:243-255`): `menuMode = 5`.
    CharDelete(usize),
    /// `GoBackClick`: `menuMode = (!menuMultiplayer) ? 1 : 12`
    /// (`UIWorldSelect.cs:118-122`). Modes 1 and 12 both land on
    /// `FrontScreen::CharSelect`: in 1.4.6.2 the mode-12 arm
    /// (`Main.cs:52047-52054`) is a one-frame switch into the multiplayer
    /// character select (`LoadPlayers`, `menuMultiplayer = true`,
    /// `_pendingCharacterSelect = OpenMPLobbyUI_SetJoinPage`, `menuMode = 1`),
    /// never a drawn page: `apply_front_flow` lands on `FrontScreen::CharSelect`
    /// and parks `pending_mp_join` when `menu_server` so the next CharPlay
    /// opens the lobby Join page.
    WorldBack,
    /// `PlayGame` (`UIWorldListItem.cs:361-377`): the launch. `WorldGen.
    /// playWorld` + `UIWorldLoad` are the out-of-scope loading flow (spec
    /// §9.4), so the port closes everything and plays the loaded world. The
    /// card index selects the launched world's path in `apply_front_flow`:
    /// single-player parks `play_world`, while `menu_server` (Host & Play)
    /// parks `host_world` + `host_pending` and opens `Page::HostPassword`
    /// (the `OpenMPHost` stand-in, `UIWorldListItem.cs:369-373`). The index
    /// also rides the double-click arm (`UIWorldListItem.cs:69`/`:99`).
    WorldPlay(usize),
    /// `DeleteButtonClick` (`UIWorldListItem.cs:347-359`): `menuMode = 9`.
    WorldDelete(usize),
    /// `NewWorldClick` (`UIWorldSelect.cs:110-116`): the stand-in world name
    /// reads `Main.WorldList.Count + 1` (`:113`) and the Journey default
    /// reads the active player's difficulty (`UIWorldCreation.cs:320-323`),
    /// so the variant carries both. `menuMode = 888` +
    /// `SetState(new UIWorldCreation())`.
    WorldNew(usize, u8),
    /// `Click_GoBack` -> `GoBack` -> `Main.OpenWorldSelectUI()`
    /// (`UIWorldCreation.cs:669-678`) — straight back to world select (with
    /// `menu_server`/`menuMultiplayer` live, `OpenWorldSelectUI` calls
    /// `OpenMPLobbyUI()` instead, `Main.cs:53809-53818`).
    WorldCreateBack,
    /// `Click_NamingAndCreating` (`:714-728`) with a filled name ->
    /// `FinishCreatingWorld` (`UIWorldCreation.cs:981-1005`): the
    /// App generates + saves the `.trwld` first, then the table's re-list of
    /// world select takes over (the vanilla tail is the out-of-scope
    /// `UIWorldLoad` flow, spec §9.4).
    WorldCreate,
    /// `UIReportsPage.GoBackClick` (`UIReportsPage.cs:210-215`):
    /// `MenuUI.SetState(_previousUIState)` + sound 11 + `menuMode =
    /// _menuIdToGoBackTo` — the parked front screen or legacy page returns.
    ReportsBack,
    /// `ClickAdvancedSeedMenu` (`UIWorldCreation.cs:509-515`): the seed
    /// icon opens the Advanced tab over the live draft.
    WorldAdvancedOpen,
    /// `UIWorldCreationAdvanced.GoBack` (`UIWorldCreationAdvanced.cs:
    /// 479-485`): sound 11, the base creation screen returns.
    WorldAdvancedBack,
    /// `SecretSeedButton_OnLeftClick` (`:207-212`): sound 12, the
    /// secret-seeds list opens.
    SecretSeedsOpen,
    /// `UIWorldCreationAdvancedSecretSeedsList.GoBack` (`:389-394`):
    /// sound 11, the Advanced tab returns.
    SecretSeedsBack,
    /// The confirm pages' Yes row (`selectedMenu == 1`: mode 5
    /// `Main.cs:50766-50778`, mode 40 `:50806-50825`, mode 9
    /// `:51039-51051`).
    ConfirmYes,
    /// The No row (`selectedMenu == 2`) — Escape's `flag5` target on the
    /// confirms (`Main.cs:50779-50784`, `:50826-50832`, `:51052-51056`).
    ConfirmNo,
    /// `UIResourcePackInfoMenu.GoBackClick` (`UIResourcePackInfoMenu.cs:170-173`):
    /// `SetState(_resourceMenu)` — the exact parked selection screen returns
    /// (the payload's `back`), no `OnActivate` re-list.
    PackInfoBack,
    /// `UIResourcePackSelectionMenu.HandleBackButtonUsage`
    /// (`UIResourcePackSelectionMenu.cs:480-492`): `ApplyListChanges` +
    /// `Main.SaveSettings`, then the `_uiStateToGoBackTo` target (the hub)
    /// or `menuMode = 0` when null.
    PackSelectionBack,
    /// `Click_Info` (`UIResourcePackSelectionMenu.cs:266-273`): the info
    /// screen opens over the live selection screen (parked as its back
    /// target). The store index rides along.
    PackInfo(usize),
    /// The three workshop list screens' `HandleBackButtonUsage`
    /// (`UIWorkshopSelectResourcePackToPublish.cs:109-113` and twins):
    /// sound 11 + `SetState(_menuToGoBackTo)` — the parked hub returns
    /// verbatim (no `OnActivate` re-list on the hub).
    WorkshopListBack,
    /// `UIWorkshopHub.HandleBackButtonUsage` (`UIWorkshopHub.cs:334-344`):
    /// the `_previousUIState` target, or `menuMode = 0` when null (the
    /// menu row's ctor passes null, `Main.cs:50290`). Sound 11.
    WorkshopHubBack,
    /// `Click_OpenWorldImportMenu` (`UIWorkshopHub.cs:146-150`): sound 10 +
    /// `SetState(new UIWorkshopWorldImport(this))` — the hub parks as the
    /// import screen's back target.
    HubOpenImport,
    /// `Click_OpenWorldPublishMenu` (`:174-178`): sound 10 + the world
    /// publish screen over the parked hub.
    HubOpenPublishWorlds,
    /// `Click_OpenResourcePackPublishMenu` (`:160-164`): sound 10 + the
    /// pack publish screen over the parked hub.
    HubOpenPublishPacks,
    /// `Click_OpenResourcePacksMenu` (`:132-136`): sound 10 +
    /// `Main.OpenResourcePacksMenu(this)` (`Main.cs:53820-53824`) — the
    /// pack-selection screen with the hub parked as its back target.
    HubOpenUsePacks,
    /// `PublishButtonClick_ImportResourcePackToLocalFiles`
    /// (`UIWorkshopPublishResourcePackListItem.cs:125-131`) /
    /// `PublishButtonClick_ImportWorldToLocalFiles`
    /// (`UIWorkshopPublishWorldListItem.cs:74-79`):
    /// `SetState(new WorkshopPublishInfoStateFor*<T>(this, data))` — the
    /// publish-info form opens over the live select screen. K9-6.
    WorkshopPublishInfo(ui::workshop_publish_info::PublishedObjectKind, usize),
    /// `HandleBackButtonUsage` of the form (`AWorkshopPublishInfoState.cs:
    /// 597-606`): the parked select screen returns (menuMode 888), or the
    /// menu closes when it is null. Silent. K9-6.
    WorkshopPublishInfoBack,
    /// `Click_Publish` → `GoToPublishConfirmation` (both subclasses
    /// `:27-35`): the Steam publish is gated on `Workshop != null`; the
    /// return to `_previousUIState` is unconditional. Silent. K9-6.
    WorkshopPublishInfoPublish,
}

/// The harness's deterministic world-name composition seed (BUG-12):
/// `assign_random_world_name_with`'s caller owns the stream, so a `TR_SHOT`
/// run pins the seed to the world-list count — the same seed the
/// `ui::world_creation::NewWorldDraft::new` shot path uses. Read raw
/// (`env::var_raw`): `shot_set()` is a live read too (`env.rs:1281`, no
/// OnceLock), so a flow test's late `TR_SHOT` pin is seen either way.
fn pinned_world_name_rng(world_count: usize) -> Option<tr_core::UnifiedRandom> {
    crate::env::var_raw("TR_SHOT")
        .map(|_| tr_core::UnifiedRandom::new(world_count as i32 + 1))
}

/// One hop of the `Main.menuMode` alternation as a pure table — the plan's
/// `next_state(action) -> (front, menu)` flow-state function, returning
/// `(front, front_backup, menu)`. The parked backup rides along so the
/// mode-40 round-trip is assertable in one place (`App.front_backup` is
/// `UICharacterCreation.BackupConfirmationState`, parked at
/// `UICharacterCreation.cs:1242`). At most one of `front`/`menu` is `Some` in
/// every result (the `WorldPlay` launch closes both — loading is out of
/// scope) — the callers hold the same invariant on the way in
/// (Review Focus 1).
pub(crate) fn next_flow_state(
    front: Option<FrontScreen>,
    backup: Option<FrontScreen>,
    page: Option<menu::Page>,
    click: FlowClick,
) -> (Option<FrontScreen>, Option<FrontScreen>, Option<menu::Page>) {
    use menu::Page as P;
    match click {
        FlowClick::CharBack => (None, backup, Some(P::Main)),
        // `UILinksInitializer.FancyExit` case 1 (`:2312-2319`): the front-end
        // closes to `Main.menuMode = 0` (the main menu), discarding the parked
        // selection instance under the reports/pack-info page.
        FlowClick::FrontBackToMain => (None, backup, Some(P::Main)),
        // `NewCharacterClick` (`UICharacterSelect.cs:108-114`): a fresh
        // `PendingPlayer`, the creation screen opens in 888.
        FlowClick::CharNew => (
            Some(FrontScreen::CharCreation(
                ui::char_creation::CreationState::new(),
            )),
            None,
            None,
        ),
        FlowClick::CharPlay(_) => (Some(FrontScreen::WorldSelect), None, None),
        // `menuMode = 5` clears the 888 state (`Main.cs:52445-52447`'s else
        // branch — `MenuUI.SetState(null)`).
        FlowClick::CharDelete(_) => (None, backup, Some(P::ConfirmDeletePlayer)),
        FlowClick::WorldBack => (Some(FrontScreen::CharSelect), None, None),
        // The launch closes both sides (the loading flow is out of scope).
        FlowClick::WorldPlay(_) => (None, None, None),
        FlowClick::WorldDelete(_) => (None, backup, Some(P::ConfirmDeleteWorld)),
        // `NewWorldClick` (`UIWorldSelect.cs:110-116`): the world creator
        // opens with the stand-in name and the Normal default, or Creative for
        // a difficulty-3 active player (`SetDefaultOptions`,
        // `UIWorldCreation.cs:314-327`: it first installs a fresh
        // `WorldFileData`, whose plain-int `GameMode` is 0, so the
        // `Main.GameMode` getter reads Normal before the Creative write).
        // `AssignRandomWorldName` (`UIWorldCreation.cs:1002-1025`) → `Value`:
        // the live re-draw runs on `rngs.global()`; an empty result (missing
        // pools) stays empty so Create opens the name keyboard (A08-0401).
        // `NewWorldDraft::new` already draws the default name (its `TR_SHOT`
        // pin) and only the shot path keeps the stand-in fallback; no second
        // re-roll here (c1127).
        FlowClick::WorldNew(worlds, active) => (
            Some(FrontScreen::WorldCreation(
                ui::world_creation::NewWorldDraft::new(worlds, active),
            )),
            None,
            None,
        ),
        // `GoBack` (`UIWorldCreation.cs:669-678`): `OpenWorldSelectUI` — no
        // discard confirm on this screen (its draft is choice-only).
        FlowClick::WorldCreateBack => (Some(FrontScreen::WorldSelect), None, None),
        // Modes 5/9: Yes and No both reopen the screen the confirm came from
        // (`Main.cs:50766-50785`, `:51039-51056`).
        FlowClick::ConfirmYes | FlowClick::ConfirmNo if page == Some(P::ConfirmDeletePlayer) => {
            (Some(FrontScreen::CharSelect), None, None)
        }
        FlowClick::ConfirmYes | FlowClick::ConfirmNo if page == Some(P::ConfirmDeleteWorld) => {
            (Some(FrontScreen::WorldSelect), None, None)
        }
        // Mode 40 Yes: `BackupConfirmationState = null` +
        // `OpenCharacterSelectUI` (`Main.cs:50820-50825`).
        FlowClick::ConfirmYes if page == Some(P::ConfirmDiscard) => {
            (Some(FrontScreen::CharSelect), None, None)
        }
        // Mode 40 No: `menuMode = 888` + `SetState(BackupConfirmationState)`
        // (`Main.cs:50826-50832`) — the exact parked screen returns and the
        // parked backup stays set (only the Yes branch nulls it, `:50822`).
        FlowClick::ConfirmNo if page == Some(P::ConfirmDiscard) => {
            (backup.clone(), backup, None)
        }
        // `UIReportsPage.GoBackClick` (`:210-215`): the parked state
        // returns — the front screen when one was live, else the legacy
        // page id (`_menuIdToGoBackTo`; the port parks the `menu::Page`).
        // The single-mode invariant: a parked front screen wins, so a
        // synthetic state carrying both drops the stale page id.
        FlowClick::ReportsBack => match front {
            Some(FrontScreen::Reports(state)) => {
                let back_page = if state.back_front.is_some() {
                    None
                } else {
                    state.back_page
                };
                (state.back_front, backup, back_page)
            }
            other => (other, backup, page),
        },
        // `ClickAdvancedSeedMenu` (`UIWorldCreation.cs:505-511`): the
        // draft rides into the Advanced tab (the C# keeps the reference).
        FlowClick::WorldAdvancedOpen => match front {
            Some(FrontScreen::WorldCreation(draft)) => {
                (Some(FrontScreen::WorldCreationAdvanced(draft)), backup, page)
            }
            other => (other, backup, page),
        },
        // `UIWorldCreationAdvanced.GoBack` (`:475-481`): the base screen
        // returns with the toggled draft.
        FlowClick::WorldAdvancedBack => match front {
            Some(FrontScreen::WorldCreationAdvanced(draft)) => {
                (Some(FrontScreen::WorldCreation(draft)), backup, page)
            }
            other => (other, backup, page),
        },
        // `SecretSeedButton_OnLeftClick` (`:206-211`): the seeds list
        // opens over the same draft.
        FlowClick::SecretSeedsOpen => match front {
            Some(FrontScreen::WorldCreationAdvanced(draft)) => (
                Some(FrontScreen::SecretSeedsList(Box::new(SecretSeedsState {
                    draft,
                    scroll: 0.0,
                    // `SecretSeedsTracker.SeedsForInterface`: seeded from the
                    // `"SecretSeeds"` config in `enter_front` (the ctor's
                    // `PrepareInterface`) — the flow table is pure and has no
                    // settings handle (a11-seed-01-4).
                    tracked: Vec::new(),
                    back_faded: false,
                }))),
                backup,
                page,
            ),
            other => (other, backup, page),
        },
        // `UIWorldCreationAdvancedSecretSeedsList.GoBack` (`:386-391`).
        FlowClick::SecretSeedsBack => match front {
            Some(FrontScreen::SecretSeedsList(state)) => {
                (Some(FrontScreen::WorldCreationAdvanced(state.draft)), backup, page)
            }
            other => (other, backup, page),
        },
        // `UIResourcePackInfoMenu.GoBackClick` (`:170-173`): the payload's
        // `_resourceMenu` returns verbatim — the selection screen keeps its
        // unapplied edits (no `OnActivate` re-list on that screen). A null
        // `back` is the C# `SetState(null)` (menuMode 888, null UIState,
        // gameMenu true); DEVIATION (A08-0204): the port's `(None, None, None)`
        // closes front and menu (the App treats it as in-game). Only the
        // TR_UI presets build a null `back` — every live opener parks one.
        FlowClick::PackInfoBack => {
            let back = match &front {
                Some(FrontScreen::ResourcePackInfo(state)) => {
                    state.back.as_deref().cloned()
                }
                _ => None,
            };
            (back, None, None)
        }
        // `UIResourcePackSelectionMenu.HandleBackButtonUsage` (`:476-488`):
        // the `_uiStateToGoBackTo` target returns (the hub), or `menuMode = 0`
        // when null. The ApplyListChanges + SaveSettings side effects run in
        // the click arm before the hop (the settings write needs the App).
        FlowClick::PackSelectionBack => {
            let back = match &front {
                Some(FrontScreen::ResourcePackSelection(state)) => {
                    state.back.as_deref().cloned()
                }
                _ => None,
            };
            match back {
                Some(target) => (Some(target), None, None),
                None => (None, None, Some(P::Main)),
            }
        }
        // `Click_Info` (`:263-270`): the info screen opens with the pack and
        // the live selection screen parked as its back target.
        FlowClick::PackInfo(index) => {
            let Some(current) = front.clone() else {
                return (front, backup, page);
            };
            let info = match &current {
                FrontScreen::ResourcePackSelection(state) => {
                    state.packs.packs.get(index).map(|pack| {
                        // L2-4 — the C# parks the SAME live selection
                        // instance (`_resourceMenu = this`), whose class has
                        // no `OnActivate`; mark the Rust clone so
                        // `enter_front` skips the ctor re-list and keeps the
                        // unapplied enable/disable/reorder edits + both
                        // scroll positions.
                        let mut parked = current.clone();
                        if let FrontScreen::ResourcePackSelection(s) = &mut parked {
                            s.restored = true;
                        }
                        ui::resource_pack_info::PackInfoState {
                            pack: Some(pack.clone()),
                            scroll: 0.0,
                            back: Some(Box::new(parked)),
                            back_faded: false,
                        }
                    })
                }
                _ => None,
            };
            match info {
                Some(state) => (
                    Some(FrontScreen::ResourcePackInfo(Box::new(state))),
                    None,
                    None,
                ),
                None => (front, backup, page),
            }
        }
        // The workshop list screens' Back (`UIWorkshopSelectResourcePackToPublish
        // .cs:109-113`, `UIWorkshopSelectWorldToPublish.cs:106-110`,
        // `UIWorkshopWorldImport.cs:112-116`): `SetState(target)` is
        // unconditional — there is no `menuMode = 0` null branch (that
        // exists only on `UIResourcePackSelectionMenu`/`UIWorkshopHub`/
        // `AWorkshopPublishInfoState`). A null target (synthetic — every
        // live opener is the hub) is `SetState(null)`: the C# keeps
        // `menuMode` 888 with a null UIState (gameMenu true, blank menu).
        // DEVIATION (A08-0204): the port returns `(None, None, None)`, which
        // the App reads as the in-game branch (`game_menu` false); only the
        // TR_UI presets build a null `back`, so live flows never hit it.
        FlowClick::WorkshopListBack => {
            let back = match &front {
                Some(FrontScreen::WorkshopPublishPacks(state)) => state.back.as_deref().cloned(),
                Some(FrontScreen::WorkshopPublishWorlds(state)) => state.back.as_deref().cloned(),
                Some(FrontScreen::WorkshopImportWorlds(state)) => state.back.as_deref().cloned(),
                _ => None,
            };
            (back, None, None)
        }
        // `UIWorkshopHub.HandleBackButtonUsage` (`:329-339`): the parked
        // target returns, or `menuMode = 0` when null (the live menu-row
        // entry). Sound 11 rides the click table's cue arm.
        FlowClick::WorkshopHubBack => {
            let back = match &front {
                Some(FrontScreen::WorkshopHub(state)) => state.back.as_deref().cloned(),
                _ => None,
            };
            match back {
                Some(target) => (Some(target), None, None),
                None => (None, None, Some(P::Main)),
            }
        }
        // `PublishButtonClick_Import*ToLocalFiles` (both list items): the
        // form opens over the live select screen, which parks as
        // `_previousUIState`. The two list states carry the clicked row; the
        // form's data object is that row's display name
        // (`GetPublishedObjectDisplayName`, subclasses `:18-25`). K9-6.
        FlowClick::WorkshopPublishInfo(kind, row) => {
            // `SetState(new WorkshopPublishInfoStateFor*<T>(this, data))`
            // (`UIWorkshopPublishResourcePackListItem.cs:125-131` /
            // `UIWorkshopPublishWorldListItem.cs:73-79`): the form is built
            // only over the live list screen (it is the `_ownerState`); from
            // any other front the click is a no-op like `PackInfo`/`HubOpen*`.
            let Some(current) = front.clone() else {
                return (front, backup, page);
            };
            let (name, parked) = match &current {
                FrontScreen::WorkshopPublishPacks(state) => (
                    state
                        .rows()
                        .get(row)
                        .map(|&i| state.packs.packs[i].name.clone())
                        .unwrap_or_default(),
                    front.clone(),
                ),
                FrontScreen::WorkshopPublishWorlds(state) => (
                    state
                        .worlds
                        .get(row)
                        .map(|w| w.name.clone())
                        .unwrap_or_default(),
                    front.clone(),
                ),
                _ => return (front, backup, page),
            };
            let tags = ui::workshop_publish_info::supported_tags(kind);
            let form = ui::workshop_publish_info::WorkshopPublishInfoState::new(
                kind,
                Some(name),
                parked.is_some(),
                tags,
                None,
            );
            (
                Some(FrontScreen::WorkshopPublishInfo {
                    state: Box::new(form),
                    back: parked.map(Box::new),
                }),
                None,
                None,
            )
        }
        // `HandleBackButtonUsage` (`AWorkshopPublishInfoState.cs:592-606`):
        // restores `_previousUIState` (menuMode 888); without one the menu
        // closes (`menuMode = 0`). K9-6.
        FlowClick::WorkshopPublishInfoBack => {
            let back = match &front {
                Some(FrontScreen::WorkshopPublishInfo { back, .. }) => back.as_deref().cloned(),
                _ => None,
            };
            match back {
                Some(target) => (Some(target), None, None),
                None => (None, None, Some(P::Main)),
            }
        }
        // A08-0212 — `GoToPublishConfirmation`
        // (`WorkshopPublishInfoStateForWorld.cs:27-35`,
        // `WorkshopPublishInfoStateForResourcePack.cs:27-35`):
        // `Main.menuMode = 888; Main.MenuUI.SetState(_previousUIState);`
        // unconditionally — there is no `menuMode = 0` null branch (that
        // belongs to Back only). A null previous state is the C#
        // `SetState(null)` (menuMode 888, null UIState). DEVIATION
        // (A08-0204): the port's `(None, None, None)` closes front and menu
        // (the App reads it as the in-game branch); only synthetic TR_UI
        // presets build a null `back`.
        FlowClick::WorkshopPublishInfoPublish => {
            let back = match &front {
                Some(FrontScreen::WorkshopPublishInfo { back, .. }) => back.as_deref().cloned(),
                _ => None,
            };
            match back {
                Some(target) => (Some(target), None, None),
                None => (None, None, None),
            }
        }
        // The hub's three workshop openers (`:142-174`): each parks the
        // live hub as the new screen's back target. The Use-Packs opener
        // (`Click_OpenResourcePacksMenu`, `:128-132`) routes through
        // `Main.OpenResourcePacksMenu(this)` — the pack-selection screen
        // with the hub parked (`enter_front` re-lists from the config).
        FlowClick::HubOpenImport
        | FlowClick::HubOpenPublishWorlds
        | FlowClick::HubOpenPublishPacks
        | FlowClick::HubOpenUsePacks => {
            let Some(current @ FrontScreen::WorkshopHub(_)) = front.clone() else {
                return (front, backup, page);
            };
            let parked = Some(Box::new(current));
            let next = match click {
                FlowClick::HubOpenImport => FrontScreen::WorkshopImportWorlds(Box::new(
                    ui::workshop_publish::ImportWorldsState { back: parked, ..Default::default() },
                )),
                FlowClick::HubOpenPublishWorlds => FrontScreen::WorkshopPublishWorlds(Box::new(
                    ui::workshop_publish::PublishWorldsState { back: parked, ..Default::default() },
                )),
                FlowClick::HubOpenUsePacks => FrontScreen::ResourcePackSelection(Box::new(
                    ui::resource_packs::PackSelectionState { back: parked, ..Default::default() },
                )),
                _ => FrontScreen::WorkshopPublishPacks(Box::new(
                    ui::workshop_publish::PublishPacksState { back: parked, ..Default::default() },
                )),
            };
            (Some(next), None, None)
        }
        // Any other combination is a no-op (a click kind its screen never
        // sends); the state passes through unchanged.
        _ => (front, backup, page),
    }
}

/// The `TR_UI=<screen>` presets (the plan Task 5 hook table): the front-end
/// screens plus the legacy pages their clicks park onto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TrUiPreset {
    CharSelect,
    WorldSelect,
    /// Task 7's screen — parsed now, presettable when its variant lands.
    CharNew,
    /// Task 8's screen.
    WorldNew,
    /// Task 6's keyboard.
    Keyboard,
    /// S1-E-17's loading screen (`UIWorldLoad`).
    WorldLoad,
    /// W4-d85's reports page (`UIReportsPage`).
    Reports,
    /// W4-d85's Advanced seed tab (`UIWorldCreationAdvanced`).
    WorldAdvanced,
    /// W4-d85's secret-seeds list (`UIWorldCreationAdvancedSecretSeedsList`).
    SecretSeeds,
    /// W4-d84 row 5's pack-selection screen (`UIResourcePackSelectionMenu`).
    Packs,
    /// W4-d84 row 6's pack-info screen (`UIResourcePackInfoMenu`).
    PackInfo,
    /// W4-d84 row 2's pack-publish list (`UIWorkshopSelectResourcePackToPublish`).
    WsPublishPacks,
    /// W4-d84 row 3's world-publish list (`UIWorkshopSelectWorldToPublish`).
    WsPublishWorlds,
    /// W4-d84 row 4's world-import list (`UIWorkshopWorldImport`).
    WsImportWorlds,
    /// W4-d86's publish-info form (`AWorkshopPublishInfoState<T>`).
    WsPublishInfo,
    /// W4-d84 row 1's workshop hub (`UIWorkshopHub`) — the no-Steam port's
    /// screenshot entry (the menu row needs Steam, `Main.cs:48937`).
    WsHub,
    /// menuMode 3000.
    Credits,
    /// menuMode 5.
    DelPlayer,
    /// menuMode 9.
    DelWorld,
    /// menuMode 40.
    Discard,
}

/// The `TR_UI` name table (the `TR_PAGE` pattern, `menu.rs`
/// `page_from_name`): the plan Task 5 hook list, case-insensitive; unknown
/// names resolve to nothing.
pub(crate) fn tr_ui_preset(name: &str) -> Option<TrUiPreset> {
    Some(match name.to_ascii_lowercase().as_str() {
        "charsel" => TrUiPreset::CharSelect,
        "worldsel" => TrUiPreset::WorldSelect,
        "charnew" => TrUiPreset::CharNew,
        "worldnew" => TrUiPreset::WorldNew,
        "vk" => TrUiPreset::Keyboard,
        "worldload" => TrUiPreset::WorldLoad,
        "reports" => TrUiPreset::Reports,
        "worldadvanced" => TrUiPreset::WorldAdvanced,
        "secretseeds" => TrUiPreset::SecretSeeds,
        "packs" => TrUiPreset::Packs,
        "packinfo" => TrUiPreset::PackInfo,
        "wspublishpacks" => TrUiPreset::WsPublishPacks,
        "wspublishworlds" => TrUiPreset::WsPublishWorlds,
        "wsimportworlds" => TrUiPreset::WsImportWorlds,
        "wspublishinfo" => TrUiPreset::WsPublishInfo,
        "wshub" => TrUiPreset::WsHub,
        "credits" => TrUiPreset::Credits,
        "delplayer" => TrUiPreset::DelPlayer,
        "delworld" => TrUiPreset::DelWorld,
        "discard" => TrUiPreset::Discard,
        _ => return None,
    })
}

// --- the behaviour trait (the C# `UIState` shape) ---------------------------

/// The frame's shared draw context for the front screens — the pieces of
/// `frame()`'s destructure the draw pass reads (the `Main.MenuUI` draw
/// environment; the arm bodies are the `DrawSelf` ports).
pub(crate) struct FrontDraw<'a> {
    pub(crate) renderer: &'a mut SpriteRenderer,
    pub(crate) lookups: &'a assets::Lookups,
    pub(crate) screen: Vec2,
    /// `_characterSelectMenu`'s card list (`App.players` — the enum doc's
    /// note).
    pub(crate) players: &'a [ui::save_list::PlayerEntry],
    /// `_worldSelectMenu`'s card list (`App.worlds`).
    pub(crate) worlds: &'a [ui::save_list::WorldEntry],
    /// A08-0209 — `App.world_seed_copied`: the card whose seed button
    /// latched `UI.SeedCopied` into `_buttonLabel` (`UIWorldListItem.cs:
    /// 452-456`), drawn as the seed button's label until `ButtonMouseOut`.
    pub(crate) world_seed_copied: Option<usize>,
    /// `Main.ActivePlayerFileData.Player.difficulty` (`UIWorldSelect.cs:179`):
    /// the active player's difficulty, gating the card grey-out so it matches
    /// the sort key (`App::active_player_difficulty`).
    pub(crate) active_difficulty: u8,
    pub(crate) player_assets: &'a PlayerAssets,
    /// `Main.GlobalTimeWrappedHourly`'s port — the creation preview's clock.
    pub(crate) anim_time: f32,
    pub(crate) mouse: Vec2,
    /// `Main.mouseLeft`'s port for the front screens — the HSL drags ride
    /// off it (`Main.cs:51101`'s role).
    pub(crate) front_mouse_down: bool,
    /// The two list screens' live `UIScrollbar.ViewPosition` (`App.front_scroll`):
    /// the draw lifts the rows by it (`UIList.cs:181`) and paints the handle at
    /// it (`UIScrollbar.cs:93`), so the painted list is the clickable list.
    pub(crate) scroll: f32,
    /// `App.front_scroll_drawn` as it stands during the draw: the offset the
    /// PREVIOUS draw used (`UIList.DrawSelf` had not yet lifted the rows when
    /// `UserInterface.Update` resolved the hover, `UserInterface.cs:206-215`;
    /// A08-0300). The card hover reads this snapshot, the rows paint at `scroll`.
    pub(crate) scroll_drawn: f32,
    /// `App.front_scroll_drag.is_some()` — `UIScrollbar._isDragging`, which
    /// paints the handle full white (`UIScrollbar.cs:122`).
    pub(crate) scroll_drag: bool,
    /// `App.front_scroll_drag_enabled` — which of the two resource-pack
    /// selection bars the drag latch belongs to (`false` = available list,
    /// `true` = enabled list; `UIResourcePackSelectionMenu.cs:379-418`).
    pub(crate) scroll_drag_enabled: bool,
    /// `Main.cursorScale` (`Main.cs:52491`) — the live `CursorColor` pulse
    /// `App.cursor.scale()` (`Main.cs:53927-53946`): `Main.DrawCursor` reads
    /// the live static every frame (`Main.cs:49379`), so the loading-screen
    /// gamepad cursor reads this per draw, not the key-press snapshot (c1137).
    pub(crate) cursor_scale: f32,
    /// `TR_VK_GRID=1` — the keyboard's 50-key grid layer (Review Focus 6).
    pub(crate) vk_grid: bool,
    /// The caret's `UITextBox._frameCount`.
    pub(crate) frame_count: u64,
    /// `UIVirtualKeyboard._cancelCacheSign` (`App.sign_cancel_cache`) — the
    /// sign context's `CanRestore` read (`:581-592`). W4-f22.
    pub(crate) sign_cancel_cache: &'a str,
    /// `NPCChatPanel`'s `_textDisplayCache.AmountOfLines` — the wrapped line
    /// count of the sign dialogue text (`ui::npc_chat::panel_lines`): the
    /// gamepad sign `OffsetDown = AmountOfLines * 30 - 85` input
    /// (`NPCChatPanel.cs:180-187`).
    pub(crate) sign_chat_lines: usize,
    /// The Advanced tab's Everything-icon glitch state
    /// (`App.world_advanced_glitch` — the `ProvideUIElement` closure).
    pub(crate) everything_glitch: ui::world_creation_advanced::EverythingGlitch,
    /// The Select World list's per-card icon animation state
    /// (`App.world_icon_state`): each Zenith card's `UpdateGlitchAnimation`
    /// walker plus the per-activation `UICyclingImage` frame counter.
    pub(crate) world_icon_state: &'a ui::world_select::WorldIconState,
    /// `App.settings.secret_seeds` — the persisted
    /// `SecretSeedsTracker.SeedsForInterface` snapshot: the Advanced tab's
    /// `RefreshSecretSeedButton` flag first term (`UIWorldCreationAdvanced.cs:
    /// 167`).
    pub(crate) secret_seeds: &'a [String],
    /// W4-e10 — the creation screen's voice-picker audio seam (the pitch
    /// bar's Menu_Tick + the `PlayVoicePreview` hurt cue); W4-g22 DOC-SWEEP
    /// — the same seam carries the HSL bars' DrawSelf-time cues
    /// (`UIColoredSlider`'s hover/usage latches play inside the draw pass
    /// in the C#, `UIColoredSlider.cs:85`/`:136`). The other screens leave
    /// it untouched.
    pub(crate) audio: &'a mut crate::audio::Audio,
    /// W4-e10 — the bare-`Main.rand` stand-in for the creation screen's voice
    /// plays (the front end runs outside every world swap).
    pub(crate) rng_global: &'a mut tr_core::UnifiedRandom,
    /// The `UIWorldGenDebug` driver's pass-list feed (W4-f23 closeout item 1):
    /// the live job's per-step snapshot + the executed pipeline's descriptors,
    /// `None` when no generation job runs (the `TR_UI=worldload` preset). The
    /// debug overlay (`App.worldgen_debug_open`, the F5 arm) reads it.
    pub(crate) worldgen_debug: Option<ui::worldgen_debug::DebugFeed>,
    /// `UIWorldGenDebug.IsActive` (`App.worldgen_debug_open`) — the F5 debug
    /// pass-list overlay draws over the loading screen while true.
    pub(crate) worldgen_debug_open: bool,
    /// `UIWorldGenDebug.searchText` (`App.worldgen_debug_search`) — the live
    /// pass-list search query: the `UIWrappedSearchBar` contents and the
    /// `UpdateFilter`/`MatchesSearch` filter (UIWorldGenDebug.cs:739,
    /// :1037-1042, :1370-1410; c23651/c23652).
    pub(crate) worldgen_debug_search: &'a str,
    /// `App.worldgen_debug_ui` — the F5 overlay's `Config.HighlightedPassNames`
    /// set (row highlight colours, `UIWorldGenDebug.cs:271`) and click latches
    /// (A08-0020).
    pub(crate) worldgen_debug_overlay: &'a ui::worldgen_debug::OverlayState,
    /// `App.front_hint` — `Main.statusText`'s port. The pack-selection draw
    /// feeds it the hovered button's `DisplayMouseTextIfHovered` key
    /// (`UIResourcePackSelectionMenu.cs:503-535`), which the C# shows on
    /// `Main.MouseText` every hovered frame.
    pub(crate) hint: &'a mut Option<String>,
    /// `Main.mouseTextColor` — the pulsing 190..=255 byte; the creation
    /// screen's hover tooltip tints its centre pass with it
    /// (`UICharacterCreation.cs:2017`).
    pub(crate) mouse_text_color: u8,
    /// `Main.tileColor` (`ApplyColorOfTheSkiesToTiles`, `Main.cs:64891-64899`)
    /// — the frame's tile tint bytes; the keyboard's text/caret/label lerp
    /// reads its R channel (`UIVirtualKeyboard.cs:875-878`, A08-0206). Fed
    /// from the live frame sky every draw, not the world-scan filter cache.
    pub(crate) tile_color: [u8; 3],
    /// `Main.keyState.PressingShift()` — the physical Shift keys, live
    /// (`Main.cs:20051`); feeds `UIWorldGenDebug`'s tooltip description
    /// (`UIWorldGenDebug.cs:641`, c23656).
    pub(crate) shift_pressed: bool,
    /// The live per-frame UI pulse (`Main.mouseTextColor`, `miscCounter`,
    /// `GlobalTimeWrappedHourly`, item-animation tick, disco/glow clocks) —
    /// feeds `[i:]`/`[g:]` snippets in the front screens' `UIText` (A08-0375).
    pub(crate) pulse: ui::UiPulse,
    /// `GlyphTagHandler.GlyphStyle` — `settings.glyph_style` (`ControllerGlyphs`),
    /// the `[g:...]` row when the tag carries no forced style (A08-0375).
    pub(crate) glyph_style: i32,
}

/// Every [`FrontScreen`] variant's behaviour surface — the C# `UIState` shape: the
/// header, `DrawSelf`, the `Click_*` handler table and the physical-key path
/// per screen, instead of App-sized match arms. The [`FrontScreen`] enum
/// stays the state carrier (`App.front` — each variant is one screen), so
/// the trait is implemented for the enum and every method's match is the
/// per-screen override, exhaustive over the variants.
pub(crate) trait FrontScreenBehaviours {
    /// The screen's static header text — `UITextPanel`'s label ("Select
    /// Player" / "Select World"). The creation screens and the keyboard draw
    /// their own title pieces (the keyboard's label is the session's
    /// [`ui::keyboard::Request::label`]), so they have none.
    fn header(&self) -> String;

    /// The header's Death-font width (`UITextPanel.cs:126-131`, the
    /// `App::front_header_w` convention) measured over the draw pass — the
    /// select screens' draw prologue.
    fn header_w(&self, d: &FrontDraw<'_>) -> f32 {
        match &d.lookups.death_font {
            Some(f) => font_width(f, &self.header(), 1.0),
            None => d.renderer.text_width(&self.header(), 1.0),
        }
    }

    /// `UIState.DrawSelf` — the draw pass over the world backdrop the frame
    /// already rendered (`Main.menuMode == 888`'s branch,
    /// `Main.cs:52438-52444`).
    fn draw(&mut self, d: &mut FrontDraw<'_>);

    /// The screen's click table (the `Click_*` handlers) — one left click on
    /// the live screen (`Main.MouseUI`'s click while `MenuUI` is live). The
    /// screen payload mutates through `app.front` (the live slot), the list
    /// screens mutate `App`'s lists; a returned click routes through
    /// [`App::apply_front_flow`].
    /// `double_click` is the pointer machine's `DoubleClick` for this press
    /// (`UserInterface.cs:236-240`) — the same element hit twice inside 500 ms —
    /// which is what the card tables turn into `PlayGame`
    /// (`UICharacterListItem.cs:69-70`). `pressed` is the element id the
    /// pointer machine recorded for the press when this call came from a
    /// pointer edge: the C# `ClickEvent` targets `lastDown`
    /// (`UserInterface.cs:249-253`), never a re-hit at the release pointer.
    /// `None` keeps the `mouse` hit-test for direct callers/tests.
    fn click(
        &self,
        app: &mut App,
        screen: Vec2,
        mouse: Vec2,
        double_click: bool,
        pressed: Option<u32>,
    ) -> Option<FlowClick>;

    /// A08-0210 — the release-edge `OnLeftClick` handlers on a screen whose
    /// controls are otherwise press-activated: the C# still raises
    /// `ClickEvent(lastDown)` on the release over the pressed element
    /// (`UserInterface.cs:247-253`). `UIWorldCreationAdvanced`'s secret-seeds
    /// cell is the one such subscriber (`UIWorldCreationAdvanced.cs:193`,
    /// `SecretSeedButton_OnLeftClick` `:207-212`); default: none.
    fn release_click(
        &self,
        _app: &mut App,
        _screen: Vec2,
        _mouse: Vec2,
        _pressed: Option<u32>,
    ) -> Option<FlowClick> {
        None
    }

    /// The physical-key path while the screen is live (`Main.GetInputText`
    /// feeding the focused text box). Default: nothing — the keyboard
    /// session is the one text box; the world controls stay parked.
    fn key(&self, _app: &mut App, _event: &KeyEvent) {}

    /// The mouse press edge of the screen's `Inventory` (Back / `FancyExit`)
    /// row: `PlayerInput.KeyboardInput` joins `MouseKeys` onto the scanned
    /// list (`PlayerInput.cs:1511-1539`), so a `KeyboardUI` row rebound to
    /// `Mouse1`-`Mouse5` backs out like Escape. Returns whether the press
    /// matched the row.
    fn key_mouse(&self, _app: &mut App, _button: winit::event::MouseButton) -> bool {
        false
    }
}

/// `KeyConfiguration.Processkey`'s `UsedMovementKey` gate
/// (`KeyConfiguration.cs:41-44`): `Up || Down || Left || Right ||
/// HotbarPlus || HotbarMinus || ((Main.gameMenu || Main.ingameOptionsWindow)
/// && (MenuUp || MenuDown || MenuLeft || MenuRight))`. The rows are read from
/// the active `InputMode.KeyboardUI` profile (`PlayerInput.cs:1506-1510`
/// selects it while `Main.gameMenu && !WritingText`; the loading screen is a
/// front-end screen with no text field, so `Main.gameMenu` is true —
/// `Main.cs:1969`, cleared only on world entry — and the Menu* branch
/// applies). The default KeyboardUI rows carry `W/S/A/D` plus the arrow keys
/// (`KB_UI`), so the arrows need no separate literals. The triggers are not
/// in the 14-row [`Action`] table; they are read from the controls-profile
/// registry (`input_profiles`) like `App::creative_menu_bound` (A08-0215).
///
/// DEVIATION (documented, keyboard stand-in): in C# the loading-screen cursor
/// and the link point 3000 are armed only in gamepad mode (`UIWorldLoad.cs:
/// 37-44` `PlayerInput.UsingGamepadUI`; cursor draw `Main.cs:49337`
/// `ShowGamepadCursor`). The port never reports a gamepad, so keyboard
/// movement keys drive that cursor instead (see docs/ANALYSIS.md).
fn world_load_movement_key(app: &App, code: KeyCode) -> bool {
    let registry_bound = |trigger: &str| {
        app.ingame_options
            .controls
            .registry
            .current()
            .keys(crate::input_profiles::InputMode::KeyboardUi, trigger)
            .iter()
            .any(|k| crate::input_map::parse_key(k) == Some(code))
    };
    registry_bound("Up")
        || registry_bound("Down")
        || registry_bound("Left")
        || registry_bound("Right")
        || registry_bound("HotbarPlus")
        || registry_bound("HotbarMinus")
        || registry_bound("MenuUp")
        || registry_bound("MenuDown")
        || registry_bound("MenuLeft")
        || registry_bound("MenuRight")
}

/// The key arm's half (`KeyConfiguration.cs:41-44` -> `UsedMovementKey`):
/// arm the loading-screen cursor and seed `PlayerInput.MouseX/Y` at the mouse.
/// It captures `Main.cursorScale` (`Main.cs:52491`) and
/// `Main.MouseBorderColor` (`Main.cs:66514`) for the gamepad draw
/// (`Main.cs:48039-48041`). The per-frame chase is
/// [`FrontScreen::WorldLoad`]'s draw arm calling
/// [`ui::world_load::WorldLoadState::tick_cursor`].
fn world_load_cursor_activate(app: &mut App) {
    let mouse = app.front_pointer();
    let scale = app.cursor.scale();
    let border = app.settings.mouse_border_color;
    if let Some(FrontScreen::WorldLoad(state)) = app.front.as_mut() {
        state.activate_cursor([mouse.x, mouse.y], scale, border);
    }
}

/// Legacy test seam: the old draw-pass chase (`UIWorldLoad.UpdateGamepadSquiggle`
/// + `UILinkPointNavigator.Update` `:394-417`; the production path now runs
/// [`WorldLoadState::tick_cursor_chase`] in `update_world_load` and stores the
/// link point in the draw arm via `update_gamepad_squiggle`, c1146/c1147).
#[cfg(test)]
fn world_load_tick_cursor(app: &mut App) {
    let (sw, sh) = app.front_screen_size();
    let time = app.anim_time;
    if let Some(FrontScreen::WorldLoad(state)) = app.front.as_mut() {
        state.tick_cursor(time, [sw, sh]);
    }
}

/// `UIWorldGenDebug`'s own progress bar/message (`UIWorldGenDebug.cs:874-900`):
/// a fresh `UIGenProgressBar` at `Top = 20` (`:878-885`) plus a `UIHeader` at
/// its default `Top = 0` (`:886-892`), fed from
/// `WorldGenerator.CurrentGenerationProgress` — `Message`, or `UI.Canceling`
/// while `QueuedAbort` (`:895-900`). The secret-seed message overrides belong
/// to `UIWorldLoad.DrawSelf` only (`suppress_message_overrides`), while the
/// bar's `WorldGen.drunkWorldGen` flicker (`UIGenProgressBar.cs:63-67`) is
/// live on this state too (A08-0050); the two header-colour flags stay.
fn worldgen_debug_progress_state(
    state: &ui::world_load::WorldLoadState,
) -> ui::world_load::WorldLoadState {
    let mut dbg = ui::world_load::WorldLoadState::new();
    dbg.bar_top = 20.0; // `:882` `Top = StyleDimension.FromPixels(20f)`
    dbg.message_top = 0.0; // `UIHeader` default `Top` (`:886-892`)
    dbg.progress = state.progress.clone();
    dbg.queued_abort = state.queued_abort;
    dbg.evil_crimson = state.evil_crimson;
    dbg.random_evil = state.random_evil;
    dbg.flags = ui::world_load::WorldLoadFlags {
        tenth_anniversary_world_gen: state.flags.tenth_anniversary_world_gen,
        zenith_world: state.flags.zenith_world,
        // A08-0050 — `UIWorldGenDebug`'s `UIGenProgressBar.DrawSelf` rolls the
        // drunk evil flicker (`UIGenProgressBar.cs:63-67`); the text
        // overrides stay suppressed below.
        drunk_world_gen: state.flags.drunk_world_gen,
        ..Default::default()
    };
    dbg.suppress_message_overrides = true;
    dbg
}

/// `UIWorldListItem.PlayGame`'s gate (`UIWorldListItem.cs:360-385`): a Play
/// click (button press or `OnLeftDoubleClick`) enters only for a valid world
/// that passes `TryMovingToRejectionMenuIfNeeded`. An invalid world's click is
/// silent (`base._data.IsValid` false, `:362`); a rejection plays the menu cue
/// (`SoundEngine.PlaySound(10)` `:383/:392/:399`), sets the notice
/// (`Main.statusText`, surfaced through `App::front_hint`) and stops before
/// `SetAsActive`/`WorldGen.playWorld`.
fn world_play_click(app: &mut App, i: usize) -> Option<FlowClick> {
    let (valid, game_mode) = match app.worlds.get(i) {
        Some(w) => (w.valid, w.difficulty),
        None => return None,
    };
    if !valid {
        return None; // `base._data.IsValid` (`:362`) - a dead click
    }
    match ui::world_select::rejection_key(app.active_player_difficulty() == 3, game_mode) {
        Some(key) => {
            app.audio.play_menu("Menu_Open"); // `SoundEngine.PlaySound(10)`
            app.front_hint = Some(crate::lang::text(key));
            None
        }
        None => Some(FlowClick::WorldPlay(i)),
    }
}

/// W4-e10 — `PlayVoicePreview`'s audio drain (`UICharacterCreation.cs:1539-
/// 1549`): resolve the draft's voice through the SAME `PlayHurtSound` tail
/// the world drain uses ([`ui::char_creation::preview_voice`]) and play it
/// unpositioned (`(-1,-1)`, the C#'s position swap). The gameplay draws ride
/// the bare-`Main.rand` stand-in (the creation screen runs outside every
/// world swap); the style façades' `GetRandomPitch` NextFloat rides the
/// audio-only stream inside `play_voice_style`. Shared by the draw-side
/// debounce preview and the click-side cycle/play/gender previews.
pub(crate) fn drain_voice_preview(
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
    draft: &ui::char_creation::NewPlayerDraft,
) {
    match ui::char_creation::preview_voice(draft) {
        Some(crate::player::HurtVoice::Male(pitch)) => {
            audio.play_hurt_sound(pitch, rng);
        }
        Some(crate::player::HurtVoice::Female(pitch)) => {
            audio.play_female_hurt_sound(pitch, rng);
        }
        Some(crate::player::HurtVoice::Style(name, pitch)) => {
            audio.play_voice_style(name, -1.0, -1.0, pitch, rng);
        }
        // A fresh draft never reaches the stoned/override/mount/chicken/Npc
        // arms (`preview_voice` runs only the default tail); an unhandled
        // variant falls through silently like the C#.
        _ => {}
    }
}

impl FrontScreenBehaviours for FrontScreen {
    fn header(&self) -> String {
        match self {
            FrontScreen::CharSelect => ui::char_select::select_player(),
            FrontScreen::WorldSelect => ui::world_select::select_world(),
            // The creation screens and the keyboard draw their own title
            // pieces; no static `UITextPanel`.
            _ => String::new(),
        }
    }

    fn draw(&mut self, d: &mut FrontDraw<'_>) {
        // `UIList.DrawSelf` -> `Recalculate` -> `SetView` re-clamps
        // `ViewPosition` to `[0, content - view]` every frame
        // (`UIList.cs:179-186`, `UIScrollbar.cs:72-78`, c1203): write the
        // clamped offset back so the hit/press/drag reads agree with the
        // painted list when the window grows.
        match self {
            FrontScreen::WorkshopPublishPacks(state) => {
                let rows = state.rows().len();
                let l = ui::workshop_publish::list_layout(d.screen, rows, 82.0);
                let content = ui::workshop_publish::content_height(rows, 82.0);
                state.scroll = state.scroll.clamp(0.0, (content - l.list[3]).max(0.0));
            }
            FrontScreen::WorkshopPublishWorlds(state) => {
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(d.screen, rows, 82.0);
                let content = ui::workshop_publish::content_height(rows, 82.0);
                state.scroll = state.scroll.clamp(0.0, (content - l.list[3]).max(0.0));
            }
            FrontScreen::WorkshopImportWorlds(state) => {
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(d.screen, rows, 96.0);
                let content = ui::workshop_publish::content_height(rows, 96.0);
                state.scroll = state.scroll.clamp(0.0, (content - l.list[3]).max(0.0));
            }
            FrontScreen::Reports(state) => {
                let container = ui::reports::container_rect(d.screen);
                let panel = ui::reports::panel_rect(&container);
                let log = ui::reports::log_rect(&panel);
                let rows: Vec<&ui::reports::Report> = state.reports.iter().collect();
                let (attached, content, _) = ui::reports::log_content_latched(
                    &log,
                    &rows,
                    d.lookups,
                    state.ever_attached,
                );
                if attached {
                    state.ever_attached = true;
                }
                state.scroll = state.scroll.clamp(0.0, (content - log[3]).max(0.0));
            }
            FrontScreen::SecretSeedsList(state) => {
                let rows = ui::secret_seeds_list::interface_rows_with_tracker(
                    &state.draft,
                    &state.tracked,
                );
                let root = ui::secret_seeds_list::root_rect(d.screen);
                let panel = ui::secret_seeds_list::panel_rect(&root);
                let inner = ui::secret_seeds_list::list_container_inner(&panel);
                let content = ui::secret_seeds_list::content_height(rows.len());
                state.scroll = state.scroll.clamp(0.0, (content - inner[3]).max(0.0));
            }
            _ => {}
        }
        match self {
            FrontScreen::CharSelect => {
                let header_w = self.header_w(d);
                ui::char_select::draw(
                    d.renderer,
                    d.lookups,
                    d.player_assets,
                    d.screen,
                    header_w,
                    d.players,
                    d.scroll,
                    d.scroll_drawn,
                    d.mouse,
                    d.anim_time,
                    d.scroll_drag,
                );
            }
            FrontScreen::WorldSelect => {
                let header_w = self.header_w(d);
                // The active player's difficulty for the joinable grey-out
                // (`Main.ActivePlayerFileData.Player.difficulty`,
                // `UIWorldSelect.cs:179`): the session character's
                // (`App::active_player_difficulty`) — the same key the sort
                // uses, so the grey-out and the order agree.
                ui::world_select::draw(
                    d.renderer,
                    d.lookups,
                    d.screen,
                    header_w,
                    d.worlds,
                    d.active_difficulty,
                    d.scroll,
                    // A08-0416: the hover snapshot (`front_scroll_drawn`), same
                    // as `char_select::draw`'s `d.scroll_drawn`.
                    d.scroll_drawn,
                    d.mouse,
                    // `UICyclingImage` ticks once per UI update (45
                    // frames/step), restarted when the list is rebuilt
                    // (`WorldIconState::cycle_time`).
                    d.world_icon_state.cycle_time(),
                    // `UIScrollbar._isDragging` (`UIScrollbar.cs:122`): the
                    // handle stays full white while the world bar is dragged.
                    d.scroll_drag,
                    // The Zenith cards' `UpdateGlitchAnimation` walkers.
                    &d.world_icon_state.glitch,
                    // A08-0209: `UI.SeedCopied` on the clicked card's
                    // `_buttonLabel` until `ButtonMouseOut`.
                    d.world_seed_copied,
                );
            }
            FrontScreen::CharCreation(state) => {
                // `Main.MenuUI.Draw`'s `UICharacterCreation` state
                // (`:1876-2022`'s Draw): the panel, the animated preview
                // (`GlobalTimeWrappedHourly`'s clock — `anim_time`), the
                // categories, the one middle menu, Back/Create and the hover
                // tooltip. The HSL drag runs inside (the `CurrentLockedSlider`
                // latch) off `front_mouse_down`.
                // `Main.mouseTextColor` (`:2017`): the hover tooltip's centre
                // pulse (190..=255) — the App ticks it, the state carries it.
                state.mouse_text_color = d.mouse_text_color;
                let (cues, highlight) = ui::char_creation::draw(
                    d.renderer,
                    d.lookups,
                    d.player_assets,
                    state,
                    d.screen,
                    d.anim_time,
                    d.mouse,
                    d.front_mouse_down,
                );
                // W4-e10 — the voice-picker cues: the pitch bar's Menu_Tick
                // (12) and the `PlayVoicePreview` hurt cue (`:1539-1549`),
                // both on the bare-`Main.rand` stand-in (the front end runs
                // outside every world swap).
                if cues.menu_tick {
                    d.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                }
                if cues.preview {
                    drain_voice_preview(d.audio, d.rng_global, &state.draft);
                }
                // W4-g22 DOC-SWEEP — the HSL bars' DrawSelf cue latches
                // (`UIColoredSlider.cs:136` hover-enter / `:85` drag-start,
                // 12 each): the highlight the drag pass just derived feeds
                // `hsl_slider_cues`, the plays run here (the draw itself
                // stays audio-free, the App owns the seam).
                let hsl_cues = ui::char_creation::hsl_slider_cues(
                    state,
                    highlight,
                    d.front_mouse_down,
                );
                for _ in 0..hsl_cues {
                    d.audio.play_menu("Menu_Tick");
                }
            }
            FrontScreen::WorldCreation(draft) => {
                // `Main.MenuUI.Draw`'s `UIWorldCreation` state (`:1030-1037`,
                // minus the `SetupGamepadPoints` snap points and the
                // `DrawSeedSystems` special-seed ring — both out of scope):
                // the panel, the plates + preview, the three option rows, the
                // description panel and Back/Create.
                ui::world_creation::draw(d.renderer, d.lookups, draft, d.screen, d.mouse);
            }
            FrontScreen::Keyboard(session) => {
                // `Main.MenuUI.Draw`'s keyboard state
                // (`UIVirtualKeyboard.DrawSelf`, `:757-879`): the desktop
                // layer by default (`ShowGamepadHints` is false without a
                // gamepad), the 50-key grid under `TR_VK_GRID=1` (Review
                // Focus 6). `frame_count` is the caret's
                // `UITextBox._frameCount`. The sign context parks the
                // textbox/label off-screen (`:203`) and its bottom row
                // follows the cancel cache (`CanRestore`, `:581-592`).
                let can_restore = session.request.context.editing_sign()
                    && !d.sign_cancel_cache.is_empty();
                let l = ui::keyboard::layout_with_widths(
                    d.screen,
                    d.vk_grid,
                    session.request.context,
                    false, // `PlayerInput.UsingGamepad` — no gamepad input in the port
                    d.sign_chat_lines,
                    ui::text::death_font_width(d.lookups, &session.state.text)
                        .unwrap_or(0.0),
                    ui::text::death_font_width(d.lookups, &session.request.label).unwrap_or(0.0),
                );
                // A08-0206 — the live frame `Main.tileColor` bytes
                // (`ApplyColorOfTheSkiesToTiles` + `ProcessTileColor`).
                let tint = ui::keyboard::text_color(d.tile_color);
                // A08-0207 — `UIVirtualKeyboard.DrawSelf` assigns the tint at
                // `:875-878` and `UIElement.Draw` runs `DrawChildren` AFTER
                // `DrawSelf` (`UIElement.cs:224-234`), so the same frame's
                // textbox/label draw with it (no one-frame lag).
                session.text_tint = tint;
                ui::keyboard::draw(
                    d.renderer,
                    d.lookups,
                    &mut session.state,
                    &session.request,
                    &l,
                    d.vk_grid,
                    d.mouse,
                    d.frame_count,
                    can_restore,
                    session.text_tint,
                );
            }
            FrontScreen::WorldLoad(state) => {
                // `Main.MenuUI.Draw`'s `UIWorldLoad` state
                // (`UIWorldLoad.cs:67-120`): the progress latch (`:69`),
                // the null-progress hide (`:70-73`), then DrawSelf's bar +
                // message. The live job's snapshot/flags ride the App (the
                // `WorldGenerator.Current*` statics); the draw reads them
                // through the state the frame updated (`update_world_load`).
                //
                // `UIWorldLoad.Update`'s F5 arm (`UIWorldLoad.cs:50-53`) calls
                // `UIWorldGenDebug.Open()`, whose `SetState(new UIWorldGenDebug())`
                // (`UIWorldGenDebug.cs:847-852`) REPLACES the state: the two
                // screens are mutually exclusive. The debug state appends its own
                // `progressBar`/`progressMessage` (`:878-896`: Top 20, message
                // `Message`/`UI.Canceling`) and draws its pass list after them.
                // The driver reads the live job's per-step feed; the scroll rides
                // `App.front_scroll`.
                if d.worldgen_debug_open {
                    let mut dbg = worldgen_debug_progress_state(state);
                    ui::world_load::draw(d.renderer, d.lookups, &mut dbg, d.screen, d.rng_global);
                    if let Some(feed) = d.worldgen_debug.as_ref() {
                        let hover_ticks = ui::worldgen_debug::draw(
                            d.renderer,
                            d.lookups,
                            d.screen,
                            feed,
                            d.worldgen_debug_overlay,
                            // No snapshot store / pause controller in the
                            // read-only driver (d86 scope): C# `NotVisible`.
                            None,
                            d.worldgen_debug_search,
                            d.scroll,
                            d.mouse,
                            d.shift_pressed,
                            d.scroll_drag,
                            &mut state.worldgen_scroll_handle_hover,
                            // A08-0421: live `Main.mouseTextColor`/`ThickMouse`
                            // pulse for the hovered row's fake-item tooltip.
                            d.pulse,
                        );
                        for _ in 0..hover_ticks {
                            // `SoundEngine.PlaySound(12)` (`UIScrollbar.cs:118-121`)
                            d.audio.play_menu("Menu_Tick");
                        }
                    }
                } else {
                    ui::world_load::draw(d.renderer, d.lookups, state, d.screen, d.rng_global);
                    // `Main.cursorScale` is the live `CursorColor` pulse
                    // (`Main.cs:52491`, `:53927-53946`): `DrawCursor` reads the
                    // static every frame (`Main.cs:49379`), so refresh it here
                    // instead of keeping the key-press snapshot (c1137).
                    state.cursor_scale = d.cursor_scale;
                    // `UIWorldLoad.DrawSelf`'s tail (`UIWorldLoad.cs:119-127`):
                    // `UpdateGamepadSquiggle` sets the link point 3000 for the
                    // current `GlobalTimeWrappedHourly`; the 0.3 chase runs in
                    // the Update phase (`update_world_load` -> `tick_cursor_chase`,
                    // `Main.cs:18658` `UILinkPointNavigator.Update`
                    // `:394-417`) toward the point THIS draw set last frame
                    // (c1146/c1147). F5 swaps to `UIWorldGenDebug` in the C#
                    // (`UIWorldLoad.cs:50-53`), so the overlay suppresses both.
                    state.update_gamepad_squiggle(d.anim_time, [d.screen.x, d.screen.y]);
                    // `Main.DrawMenu`'s cursor tail (`Main.cs:53273`): the
                    // gamepad cursor on the squiggle link point.
                    ui::world_load::draw_cursor(d.renderer, d.lookups, state);
                }
            }
            FrontScreen::ResourcePackInfo(state) => {
                // `UIResourcePackInfoMenu.Draw` (`:188-192`): the header,
                // the divider, the wrapped description list and Back.
                ui::resource_pack_info::draw(
                    d.renderer,
                    d.lookups,
                    state,
                    d.screen,
                    d.mouse,
                    d.scroll_drag,
                    d.pulse,
                    d.glyph_style,
                );
            }
            FrontScreen::ResourcePackSelection(state) => {
                // `UIResourcePackSelectionMenu.Draw` (`:541-545`): the two
                // pack lists, the titles, the header and Back/Open Folder.
                // The returned key is the hovered button's MouseText
                // (`DisplayMouseTextIfHovered`, `:532-539`), fed through the
                // port's `front_hint` notice channel; the tick count is the
                // `GroupOptionButton.DrawSelf` hover-enter 12 latch
                // (`GroupOptionButton.cs:212-223`, c23047) played through the
                // front-end audio seam like the other screens' hover cues.
                let (key, hover_ticks) = ui::resource_packs::draw(
                    d.renderer,
                    d.lookups,
                    state,
                    d.screen,
                    d.mouse,
                    d.scroll_drag,
                    d.scroll_drag_enabled,
                );
                for _ in 0..hover_ticks {
                    d.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                }
                *d.hint = key.map(crate::lang::text);
            }
            FrontScreen::WorkshopPublishPacks(state) => {
                // `UIWorkshopSelectResourcePackToPublish.Draw` (`:153-162`):
                // the chrome + the publishable pack rows.
                ui::workshop_publish::draw_publish_packs(
                    d.renderer,
                    d.lookups,
                    state,
                    d.screen,
                    d.mouse,
                    d.scroll_drag,
                );
            }
            FrontScreen::WorkshopPublishWorlds(state) => {
                // `UIWorkshopSelectWorldToPublish.Draw` (`:151-160`):
                // the chrome + the valid-world publish rows.
                ui::workshop_publish::draw_publish_worlds(
                    d.renderer,
                    d.lookups,
                    state,
                    d.screen,
                    d.mouse,
                    d.scroll_drag,
                );
            }
            FrontScreen::WorkshopImportWorlds(state) => {
                // `UIWorkshopWorldImport.Draw` (`:168-177`): the chrome +
                // the subscribed-world import rows (always none — no Steam).
                ui::workshop_publish::draw_import_worlds(
                    d.renderer,
                    d.lookups,
                    state,
                    d.screen,
                    d.mouse,
                    d.scroll_drag,
                );
            }
            FrontScreen::WorkshopHub(state) => {
                // `UIWorkshopHub.Draw` (`:346-350`): the grid, the hover
                // description, the title, Back/Logs.
                ui::workshop_hub::draw(d.renderer, d.lookups, state, d.screen, d.mouse);
            }
            FrontScreen::WorkshopPublishInfo { state, .. } => {
                // `AWorkshopPublishInfoState.Draw` (`:766-770`, minus the
                // gamepad snap points): the form's element tree.
                ui::workshop_publish_info::draw_form(
                    d.renderer,
                    d.lookups,
                    state,
                    d.screen,
                    d.mouse,
                    d.scroll_drag,
                );
            }
            FrontScreen::Reports(state) => {
                // `UIReportsPage.Draw` (`:226-230`, minus the gamepad snap
                // points): the panel, the header, the log rows + the
                // attach-on-overflow scrollbar, Back.
                ui::reports::draw_screen(
                    d.renderer,
                    d.lookups,
                    d.screen,
                    &state.reports,
                    state.scroll,
                    &mut state.back_faded,
                    &mut state.ever_attached,
                    d.mouse,
                    d.scroll_drag,
                );
            }
            FrontScreen::WorldCreationAdvanced(draft) => {
                // `UIWorldCreationAdvanced.Draw` (`:500-505`, minus the
                // gamepad points and DrawSeedSystems). The Everything
                // icon's frame state rides the draw env (the App ticks it
                // per UI update, `frame.rs`).
                ui::world_creation_advanced::draw_screen_with_tracker(
                    d.renderer,
                    d.lookups,
                    draft,
                    d.secret_seeds,
                    d.screen,
                    d.mouse,
                    d.everything_glitch,
                );
            }
            FrontScreen::SecretSeedsList(state) => {
                // `UIWorldCreationAdvancedSecretSeedsList.Draw`
                // (`:434-439`, minus the gamepad points and the particle
                // systems). The Apply panel's hover-out latch rides the
                // screen state (C# keeps it in the panel's BackgroundColor,
                // `:404-409`) — c1149/c1150.
                ui::secret_seeds_list::draw_screen_with_faded(
                    d.renderer,
                    d.lookups,
                    &state.draft,
                    &state.tracked,
                    d.screen,
                    state.scroll,
                    &mut state.back_faded,
                    d.mouse,
                    d.scroll_drag,
                );
            }
        }
    }

    fn click(
        &self,
        app: &mut App,
        screen: Vec2,
        mouse: Vec2,
        double_click: bool,
        pressed: Option<u32>,
    ) -> Option<FlowClick> {
        match self {
            FrontScreen::CharSelect => {
                let l = app.select_layout(screen, &self.header(), app.players.len());
                let favorites: Vec<bool> = app.players.iter().map(|p| p.is_favorite).collect();
                // `UserInterface.cs:249-253`: the `ClickEvent` targets the
                // pressed `lastDown`, so a release over a child button after a
                // press on the card body still resolves the body.
                let action = match pressed {
                    Some(id) => ui::char_select::card_hit_id(&l, &favorites, id, double_click).1,
                    None => ui::char_select::card_hit(&l, &favorites, mouse, double_click).1,
                };
                // A `DoubleClick` press raises only `OnLeftDoubleClick`
                // (`UICharacterListItem.cs:69-70`) — the card body/preview's
                // `PlayGame`, never a button's `OnLeftClick` action, so a
                // double-click on a button activates it twice, not three
                // times (c1151).
                if double_click
                    && !matches!(
                        action,
                        Some(ui::char_select::CardAction::DoubleClickPlay(_))
                    )
                {
                    return None;
                }
                match action {
                    Some(ui::char_select::CardAction::Back) => Some(FlowClick::CharBack),
                    // `NewCharacterClick` (`:108-114`): a fresh `PendingPlayer`
                    // and the creation screen (`FlowClick::CharNew`).
                    Some(ui::char_select::CardAction::New) => Some(FlowClick::CharNew),
                    // `PlayGame` (`:256-261`): only a playable entry reaches
                    // `SelectPlayer` (`loadStatus == Ok`); the rest is a dead
                    // click, like the source.
                    Some(ui::char_select::CardAction::Play(i))
                        if app.players.get(i).is_some_and(|p| p.playable) =>
                    {
                        Some(FlowClick::CharPlay(i))
                    }
                    // `OnLeftDoubleClick += PlayGame`
                    // (`UICharacterListItem.cs:69-70`): the same card, the
                    // second press inside 500 ms. Routing only — the port has
                    // no per-card selection state (spec §9.4).
                    Some(ui::char_select::CardAction::DoubleClickPlay(i))
                        if app.players.get(i).is_some_and(|p| p.playable) =>
                    {
                        Some(FlowClick::CharPlay(i))
                    }
                    // `FavoriteButtonClick` (`UICharacterListItem.cs:264-283`):
                    // `_data.ToggleFavorite()` (`IO/FileData.cs:38-41`) ->
                    // `SetFavorite(!IsFavorite)` (`:48-54`) ->
                    // `FavoritesFile.SaveFavorite` (`IO/FavoritesFile.cs:27-36`)
                    // saves the store at once — outside the `.plr`, whose own
                    // favourite flag is dead in the vanilla (`FileMetadata.cs:41`).
                    // The port's store is the `<stem>.trfav` sidecar, the same
                    // carrier the world's toggle writes (`:900-911`), so the star
                    // survives a re-list and any future `.plr` re-save.
                    Some(ui::char_select::CardAction::ToggleFavorite(i)) => {
                        if let Some(p) = app.players.get_mut(i) {
                            p.is_favorite = !p.is_favorite;
                            if let Some(path) = &p.path {
                                if let Err(e) = crate::player_file::set_favorite_marker(
                                    path,
                                    p.is_favorite,
                                ) {
                                    log::warn!("character favourite write failed: {e}");
                                }
                            }
                        }
                        // `UICharacterSelect.Draw` runs `UpdateFavoritesCache`
                        // (`:166-170`) and a changed `IsFavorite` calls
                        // `UpdatePlayersList` (`:175-217`), which re-sorts
                        // `IsFavorite descending, LastPlayed descending, Name`
                        // (`:146-157`) — the star click moves the card to the
                        // front on the next frame. `UpdateOrder`'s
                        // `_orderInList` sort (`UICharacterListItem.cs:279-292`)
                        // is the no-op the old comment stopped at.
                        ui::char_select::sort_players(&mut app.players);
                        None
                    }
                    // `RenameButtonClick` (`:196-206`): the virtual keyboard
                    // opens over the card's name — `Lang.menu[45]` "Enter
                    // Character Name:", `allowEmpty: true`, the ctor's
                    // 20-character cap (`:199`, `UIVirtualKeyboard.cs:159`).
                    // Submit runs `OnFinishedSettingName`'s `.plr` rename
                    // (`KeyboardTail::Rename`, research/19 M1).
                    Some(ui::char_select::CardAction::Rename(i)) => {
                        // `RenameButtonClick` (`UICharacterListItem.cs:196-198`)
                        // starts with `SoundEngine.PlaySound(10)` before the
                        // keyboard opens.
                        app.audio.play_menu("Menu_Open");
                        let name = app
                            .players
                            .get(i)
                            .map(|p| p.name.clone())
                            .unwrap_or_default();
                        app.open_keyboard(
                            ui::keyboard::Request {
                                label: ui::keyboard::enter_character_name(),
                                initial: name,
                                allow_empty: true,
                                max_length: 20,
                                context: ui::keyboard::Context::Text,
                            },
                            FrontScreen::CharSelect,
                        );
                        // `this._data` rides the session — the submit writes
                        // back to THIS card, not a name search.
                        if let Some(FrontScreen::Keyboard(session)) = app.front.as_mut() {
                            session.rename_index = Some(i);
                        }
                        None
                    }
                    // `DeleteButtonClick` (`:243-255`): parks the target, then
                    // `menuMode = 5`. The favourited gate never subscribed the
                    // handler (`:114-117`), so only `deletable` entries reach
                    // it — and the implicit session entry has no file. The
                    // confirm page re-reads the parked name from the list
                    // (`apply_front_flow`).
                    Some(ui::char_select::CardAction::Delete(i))
                        if app.players.get(i).is_some_and(|p| p.deletable) =>
                    {
                        Some(FlowClick::CharDelete(i))
                    }
                    // The port-only session card (`app/session.rs`: `deletable:
                    // false`, `path: None`) has no file to erase, so it cannot
                    // reach the confirm. Answering with nothing made the button
                    // look broken (UI-INPUT-RUST §5.2 break 1) — the port's own
                    // notice says why, the way `Menu.hint` does (ours, not in
                    // the original).
                    Some(ui::char_select::CardAction::Delete(_)) => {
                        app.front_hint = Some(
                            "Cannot Delete: this entry has no save file".to_string(),
                        );
                        None
                    }
                    _ => None,
                }
            }
            FrontScreen::CharCreation(_) => {
                // The creator's click table (`UICharacterCreation`'s handlers
                // through the App): the categories, the Back/Create pair, and
                // the live middle menu's controls. The HSL rows drag in the
                // draw pass, not here (`UIColoredSlider`'s lock latch).
                let l = ui::char_creation::layout(screen, 0.0);
                // The screen-state mutations run under the borrow; the
                // navigation clicks clone the payload they need and drop it.
                enum Nav {
                    None,
                    Name(ui::char_creation::CreationState),
                    Create(ui::char_creation::CreationState),
                    Back(ui::char_creation::CreationState),
                }
                // W4-e10 — the voice-preview request the click arms raise
                // (the cycle/play/gender handlers); drained after the borrow
                // through the audio seam. The per-frame latch lives on the
                // state (`play_voice_preview`).
                let mut voice_preview = false;
                // W4-g22 DOC-SWEEP — the per-site inline cue
                // (`UICharacterCreation.cs`'s `Click_*` `PlaySound`s,
                // `click_cue`'s census): the categories and the cloth
                // variant play 12 before their state write. The click
                // resolves against the live category first; the play runs
                // before the borrow block (the audio seam needs the App).
                let (category, hair_scroll) = match app.front.as_ref() {
                    Some(FrontScreen::CharCreation(state)) => {
                        (state.category, state.hair_scroll)
                    }
                    _ => return None,
                };
                // W4-f37 — the hair tab's `UIList` is scrolled by
                // `_scrollbar.ViewPosition`; the click must resolve against
                // the PAINTED rows (`UIList.cs:181`), so the scrolled hit
                // test replaces the unscrolled one (`UIScrollbar.cs:75`).
                let click = ui::char_creation::click_at_scrolled(
                    &l,
                    category,
                    mouse,
                    hair_scroll,
                );
                if let Some(id) = ui::char_creation::click_cue(click) {
                    crate::chest::play_menu_sound(app, id);
                }
                let nav = {
                    let Some(FrontScreen::CharCreation(state)) = app.front.as_mut() else {
                        return None;
                    };
                    match click {
                        // `SelectColorPicker`/`Click_*` (`:1810-1833`): the
                        // picker selects and the middle menu follows
                        // (`middle_for`), seeding `_currentColorHSL` from the
                        // live colour — the draw re-derives it.
                        ui::char_creation::Click::Category(id) => {
                            state.category = id;
                            // `SelectColorPicker` seeds `_currentColorHSL` from
                            // the picked colour (`:1834-1859`); categories 0..2
                            // return through their `Click_*` handlers first.
                            if id >= 3 {
                                ui::char_creation::select_color_picker(state, id);
                            }
                            Nav::None
                        }
                        // `UIDifficultyButton.LeftMouseDown`
                        // (`UIDifficultyButton.cs:67-71`).
                        ui::char_creation::Click::Difficulty(d) => {
                            state.draft.difficulty = d;
                            Nav::None
                        }
                        // `UIHairStyleButton.LeftMouseDown` (`UIHairStyleButton.
                        // cs:66-70`) + `RecordThatHairWasSelected` (`:306-309`):
                        // the auto-assign gate closes.
                        ui::char_creation::Click::Hair(h) => {
                            state.draft.hair = h;
                            state.hair_picked = true;
                            Nav::None
                        }
                        // `Click_CharClothStyle` (`:1304-1318`): only the
                        // variant lands and `UpdateSelectedGender` (`:1317`)
                        // runs the voice auto-switch + preview (W4-e10); the
                        // hair auto-assign is NOT part of the click — C# runs
                        // `TryAutoAssigningHair` (`:630-636`) from the per-frame
                        // preview preparation (`PreparePreview_Main`/
                        // `PreparePreview_ClothStyle`, `:616-628`), which the
                        // port mirrors in `char_creation::draw` (`preview_hair`,
                        // `:4205`). The one Menu_Tick is already played from
                        // `click_cue` (`:1315`), not again here.
                        ui::char_creation::Click::ClothStyle(v) => {
                            // `Click_CharClothStyle`'s armour guard (`:1306-
                            // 1310`): the guard runs BEFORE its `PlaySound(12)`,
                            // so `EquipArmorNone`'s 12 (`:533`) is the same
                            // single cue that `click_cue(Click::ClothStyle)`
                            // already played above. No second play here.
                            if state.male_armor != [0; 3] {
                                state.male_armor = [0; 3];
                                state.female_armor = [0; 3];
                                Nav::None
                            } else {
                                state.draft.skin_variant = v;
                                ui::char_creation::update_selected_gender(
                                    &mut state.draft,
                                    &mut state.old_male_for_voice,
                                );
                                voice_preview = ui::char_creation::play_voice_preview(state);
                                Nav::None
                            }
                        }
                        // The five preview-armour buttons (`EquipArmor*`,
                        // `:530-613`): every handler plays 12 (from
                        // `click_cue`) and writes both gender assignments;
                        // `UpdatePreviewItems` (`:637-647`) then picks the
                        // live gender's trio for the preview.
                        ui::char_creation::Click::Armor(k) => {
                            let handler = ui::char_creation::ARMOR_LAYOUT_HANDLERS[k];
                            let male = ui::char_creation::armor_assignment(handler, true);
                            let female = ui::char_creation::armor_assignment(handler, false);
                            state.male_armor = [male.0 as u16, male.1 as u16, male.2 as u16];
                            state.female_armor =
                                [female.0 as u16, female.1 as u16, female.2 as u16];
                            Nav::None
                        }
                        // W4-e10 — `Click_VoiceCycleBack`/`Forward`
                        // (`:1529-1539`): `CycleVoiceStyle(±1)` + the preview.
                        ui::char_creation::Click::VoicePrev => {
                            state.draft.voice_variant =
                                ui::char_creation::cycle_voice_style(state.draft.voice_variant, -1);
                            voice_preview = ui::char_creation::play_voice_preview(state);
                            Nav::None
                        }
                        ui::char_creation::Click::VoiceNext => {
                            state.draft.voice_variant =
                                ui::char_creation::cycle_voice_style(state.draft.voice_variant, 1);
                            voice_preview = ui::char_creation::play_voice_preview(state);
                            Nav::None
                        }
                        // W4-e10 — `Click_VoicePlay` (`:1512-1515`): the
                        // preview alone.
                        ui::char_creation::Click::VoicePlay => {
                            voice_preview = ui::char_creation::play_voice_preview(state);
                            Nav::None
                        }
                        ui::char_creation::Click::Name => Nav::Name(state.clone()),
                        ui::char_creation::Click::Create => Nav::Create(state.clone()),
                        ui::char_creation::Click::Back => Nav::Back(state.clone()),
                        // `Click_CopyHex` (`:1358-1362`): the live
                        // `_hslHexText` readout to the clipboard — the text is
                        // `UpdateHexText(ScaledHslToRgb(_currentColorHSL))`
                        // (`:1885`, `:1150`, `:1372`, `:1810`), not the stored
                        // RGB bytes (the HSL round-trip can differ by a channel).
                        ui::char_creation::Click::CopyHex => {
                            let hex = ui::char_creation::hex_text(
                                ui::char_creation::hsl_to_rgb_scaled(state.color_hsl),
                            );
                            ui::clipboard::set_text(&hex);
                            Nav::None
                        }
                        // `Click_PasteHex` (`:1337-1347`): a clipboard hex
                        // colour lands on the active category.
                        ui::char_creation::Click::PasteHex => {
                            let category = state.category;
                            if let Some(text) = ui::clipboard::get_text() {
                                if let Some(hsl) =
                                    ui::char_creation::paste_hex(&mut state.draft, category, &text)
                                {
                                    // `Click_PasteHex` also assigns the parsed
                                    // vector to `_currentColorHSL` (`:1343`).
                                    state.color_hsl = hsl;
                                }
                            }
                            Nav::None
                        }
                        // `Click_RandomizeSingleColor` (`:1779-1787`): the
                        // random colour lands on the active category.
                        ui::char_creation::Click::RandomizeColor => {
                            let category = state.category;
                            let (color, hsl) = ui::char_creation::randomize_single_color(
                                app.rngs.global(),
                            );
                            state.draft.set_color_of(category, color);
                            // `Click_RandomizeSingleColor` parks the raw vector
                            // in `_currentColorHSL` (`:1784`).
                            state.color_hsl = hsl;
                            Nav::None
                        }
                        // `Click_CopyPlayerTemplate` (`:1408-1412`).
                        ui::char_creation::Click::CopyTemplate => {
                            ui::clipboard::set_text(&ui::char_creation::player_template(
                                &state.draft,
                            ));
                            Nav::None
                        }
                        // `Click_PastePlayerTemplate` (`:1414-1510`): the
                        // clipboard template lands on the draft (validated).
                        ui::char_creation::Click::PasteTemplate => {
                            let applied = if let Some(text) = ui::clipboard::get_text() {
                                ui::char_creation::apply_player_template(
                                    &mut state.draft,
                                    &mut state.hair_picked,
                                    &text,
                                )
                            } else {
                                false
                            };
                            if applied {
                                // `Click_PastePlayerTemplate` ends with
                                // `Click_CharClothStyle(null, null)` (`:1526`)
                                // only after a successful parse. The handler's
                                // armour guard (`:1306-1310`) runs
                                // `EquipArmorNone` instead when a preview set
                                // is live; otherwise one Menu_Tick (`:1315`)
                                // and `UpdateSelectedGender` (`:1332`).
                                app.audio.play_menu("Menu_Tick"); // `:1526` -> `:1315`
                                if state.male_armor != [0; 3] {
                                    state.male_armor = [0; 3];
                                    state.female_armor = [0; 3];
                                } else {
                                    ui::char_creation::update_selected_gender(
                                        &mut state.draft,
                                        &mut state.old_male_for_voice,
                                    );
                                    voice_preview = ui::char_creation::play_voice_preview(state);
                                }
                            }
                            Nav::None
                        }
                        // `Click_RandomizePlayer` (`:1567-1678`): the whole
                        // random draft, `Main.rand`-driven.
                        ui::char_creation::Click::RandomizePlayer => {
                            // `Click_RandomizePlayer` runs on the front end —
                            // outside every world swap: the bare-`Main.rand`
                            // stand-in (`app/rng.rs`'s `global`). The first 12
                            // rides `click_cue` (`:1569`).
                            ui::char_creation::randomize_player(
                                app.rngs.global(),
                                &mut state.draft,
                                &mut state.hair_picked,
                            );
                            // The tail (`:1675-1678`): the armour reset, then
                            // `Click_CharClothStyle` (`:1676` -> `:1304-1318`)
                            // plays a second 12 (`:1315`) and runs
                            // `UpdateSelectedGender`; then `:1677` runs it
                            // again (the per-frame preview
                            // latch folds the two requests into one play).
                            state.male_armor = [0; 3];
                            state.female_armor = [0; 3];
                            app.audio.play_menu("Menu_Tick"); // `:1315`
                            let _ = ui::char_creation::randomize_player_voice_tail(state);
                            voice_preview = ui::char_creation::play_voice_preview(state);
                            Nav::None
                        }
                        ui::char_creation::Click::None => Nav::None,
                    }
                };
                // W4-e10 — drain the click-side voice preview after the
                // borrow (the audio seam needs `app` free).
                if voice_preview {
                    if let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() {
                        drain_voice_preview(&mut app.audio, app.rngs.global(), &state.draft);
                    }
                }
                match nav {
                    Nav::None => {}
                    Nav::Name(state) => {
                        // `Click_Naming` (`:1681-1687`): only the cue + a fresh
                        // `UIVirtualKeyboard(..., "", OnFinishedNaming,
                        // OnCanceledNaming, ...)` — it never touches
                        // `_player.name`, so the parked draft keeps its name
                        // until `OnFinishedNaming` replaces it (`:1705-1710`);
                        // a cancel (`OnCanceledNaming`, `:1712-1715`) restores
                        // the screen with the old name intact.
                        let back = FrontScreen::CharCreation(state);
                        app.open_keyboard_with_tail(
                            ui::keyboard::Request {
                                label: ui::keyboard::enter_character_name(),
                                initial: String::new(),
                                allow_empty: true,
                                max_length: ui::char_creation::MAX_NAME_LENGTH,
                                context: ui::keyboard::Context::Text,
                            },
                            Some(back),
                            KeyboardTail::Name,
                        );
                    }
                    Nav::Create(state) => {
                        // `Click_NamingAndCreating` (`:1668-1682`): an empty
                        // name opens the naming keyboard (no `allowEmpty` —
                        // the ctor default `false`), a filled one finishes.
                        if state.draft.name.is_empty() {
                            let back = FrontScreen::CharCreation(state);
                            app.open_keyboard_with_tail(
                                ui::keyboard::Request {
                                    label: ui::keyboard::enter_character_name(),
                                    initial: String::new(),
                                    allow_empty: false,
                                    max_length: ui::char_creation::MAX_NAME_LENGTH,
                                    context: ui::keyboard::Context::Text,
                                },
                                Some(back),
                                KeyboardTail::NameAndCreate,
                            );
                        } else {
                            app.finish_creating_character();
                        }
                    }
                    Nav::Back(state) => {
                        // `GoBack` (`:1210-1222`): dirty parks the exact
                        // screen for the mode-40 round trip
                        // (`BackupConfirmationState`, `:1215`); clean goes
                        // straight back to the char select
                        // (`OpenCharacterSelectUI`).
                        if state.draft.dirty {
                            let name =
                                (!state.draft.name.is_empty()).then(|| state.draft.name.clone());
                            app.front = None;
                            app.front_backup = Some(FrontScreen::CharCreation(state));
                            app.park_menu();
                            app.menu =
                                Some(menu::Menu::open_confirm_discard(app.settings.clone(), name));
                        } else {
                            app.front = None;
                            app.enter_front(FrontScreen::CharSelect);
                        }
                    }
                }
                None
            }
            FrontScreen::WorldCreation(_) => {
                // The world creator's click table (`UIWorldCreation`'s
                // handlers through the App): the two plate icons, the two
                // plates, the three option rows and the Back/Create pair.
                let l = ui::world_creation::layout(screen, 0.0);
                // The draft mutations run under the borrow; the keyboard
                // clicks clone the draft and drop it, and the navigation
                // clicks ride the flow table like the select arms do.
                enum Nav {
                    None,
                    Name(ui::world_creation::NewWorldDraft),
                    Seed(ui::world_creation::NewWorldDraft),
                    NameAndCreate(ui::world_creation::NewWorldDraft),
                }
                let world_count = app.worlds.len();
                let mut nav = Nav::None;
                let mut flow = None;
                let mut create_draft: Option<ui::world_creation::NewWorldDraft> = None;
                // W4-g22 DOC-SWEEP — the per-site inline cue
                // (`UIWorldCreation.cs`'s handlers + the GroupOptionButton
                // 12, `click_cue`'s census) plays before the state write;
                // Back's 11 rides the flow hop instead (Bug 17).
                let click = ui::world_creation::click_at(&l, mouse);
                if let Some(id) = ui::world_creation::click_cue(click) {
                    crate::chest::play_menu_sound(app, id);
                }
                {
                    let Some(FrontScreen::WorldCreation(draft)) = app.front.as_mut() else {
                        return None;
                    };
                    match click {
                        // `ClickRandomizeName` (`:497-503`) -> `AssignRandomWorldName`
                        // (`:1007-1028`): every `Language.SelectRandom(...)` draw is
                        // `(random ?? Main.rand).Next(num)` (`LanguageManager.cs:414`),
                        // so the live arm draws from the shared global stream (the
                        // front-end bare-`Main.rand` stand-in); only a `TR_SHOT`
                        // capture pins the deterministic seed.
                        ui::world_creation::Click::RandomName => {
                            match pinned_world_name_rng(world_count) {
                                Some(mut rng) => draft.assign_random_world_name_with(&mut rng),
                                None => draft.assign_random_world_name_with(app.rngs.global()),
                            }
                        }
                        // `ClickSizeOption`/`ClickDifficultyOption`/
                        // `ClickEvilOption` (`:541-575`): the pick lands and
                        // `UpdatePreviewPlate` re-derives draw-side.
                        ui::world_creation::Click::Size(size) => draft.size = size,
                        ui::world_creation::Click::Difficulty(difficulty) => {
                            draft.difficulty = difficulty;
                        }
                        ui::world_creation::Click::Evil(evil) => draft.evil = evil,
                        // `Click_SetName` (`:693-699`): `Lang.menu[48]`,
                        // `allowEmpty: true`, the 27 cap (`:693`).
                        ui::world_creation::Click::Name => nav = Nav::Name(draft.clone()),
                        // `Click_SetSeed` -> `OpenSeedInputMenu` (`:706-712`):
                        // "UI.EnterSeed", `allowEmpty: true`, no cap (the
                        // source's `int.MaxValue`).
                        ui::world_creation::Click::Seed => nav = Nav::Seed(draft.clone()),
                        // `ClickAdvancedSeedMenu` (`:505-511`): the
                        // Advanced tab opens over the live draft (W4-d85).
                        ui::world_creation::Click::AdvancedSeed => {
                            flow = Some(FlowClick::WorldAdvancedOpen);
                        }
                        // Legacy degraded arm: `click_at` now emits
                        // `AdvancedSeed`, so only the alias can reach here.
                        ui::world_creation::Click::SeedIcon => {
                            nav = Nav::Seed(draft.clone())
                        }
                        // `Click_NamingAndCreating` (`:714-728`): an empty
                        // name opens the naming keyboard (`allowEmpty: false`,
                        // 27), a filled one finishes (`:722`).
                        ui::world_creation::Click::Create => {
                            if draft.name.is_empty() {
                                nav = Nav::NameAndCreate(draft.clone());
                            } else {
                                // `FinishCreatingWorld` runs below — it opens
                                // the loading screen itself (S1-E-17).
                                create_draft = Some(draft.clone());
                            }
                        }
                        // `Click_GoBack` -> `GoBack` -> `OpenWorldSelectUI`
                        // (`:669-678`) — no discard confirm on this screen.
                        ui::world_creation::Click::Back => {
                            flow = Some(FlowClick::WorldCreateBack);
                        }
                        ui::world_creation::Click::None => {}
                    }
                }
                match nav {
                    Nav::None => {}
                    Nav::Name(draft) => {
                        // The ctor's `startingText` is "" — the box opens
                        // empty even on a renamed draft (`:693`).
                        app.open_keyboard_with_tail(
                            ui::keyboard::Request {
                                label: ui::keyboard::enter_world_name(),
                                initial: String::new(),
                                allow_empty: true,
                                max_length: ui::world_creation::MAX_NAME_LENGTH,
                                context: ui::keyboard::Context::Text,
                            },
                            Some(FrontScreen::WorldCreation(draft)),
                            KeyboardTail::WorldName,
                        );
                    }
                    Nav::Seed(draft) => {
                        // `UI.EnterSeed` ("Enter Seed (Leave Blank For
                        // Random)"), `allowEmpty: true`, `int.MaxValue`
                        // (`UIWorldCreation.cs:706`); the starting text is ""
                        // there too (`:706`).
                        app.open_keyboard_with_tail(
                            ui::keyboard::Request {
                                label: ui::keyboard::enter_seed(),
                                initial: String::new(),
                                allow_empty: true,
                                max_length: i32::MAX as usize,
                                context: ui::keyboard::Context::Text,
                            },
                            Some(FrontScreen::WorldCreation(draft)),
                            KeyboardTail::WorldSeed,
                        );
                    }
                    Nav::NameAndCreate(draft) => {
                        app.open_keyboard_with_tail(
                            ui::keyboard::Request {
                                label: ui::keyboard::enter_world_name(),
                                initial: String::new(),
                                allow_empty: false,
                                max_length: ui::world_creation::MAX_NAME_LENGTH,
                                context: ui::keyboard::Context::Text,
                            },
                            Some(FrontScreen::WorldCreation(draft)),
                            KeyboardTail::WorldNameAndCreate,
                        );
                    }
                }
                // `FinishCreatingWorld` (`UIWorldCreation.cs:981-1005`) →
                // `WorldGen.CreateNewWorld`: the generation runs on the
                // worker task and the loading screen opens (S1-E-17); the
                // completion tail hops to the world select, so no table row
                // rides this click.
                if let Some(draft) = create_draft {
                    app.finish_creating_world(draft);
                }
                flow
            }
            FrontScreen::WorldSelect => {
                // The world screen's ctor is the char select's twin
                // (`UIWorldSelect.cs:40-87`), so the shared `resolved_layout`
                // lives on `char_select` and serves both hit-tests — including
                // the live scroll offset.
                let l = app.select_layout(screen, &self.header(), app.worlds.len());
                // a11-wsel-02-5/03-3: the entry-fed hit table also models the
                // played-before / newly-generated status icons, so a double
                // click on either bubbles to the card without launching
                // (`UIWorldListItem.cs:183-200`, `PlayGame :363`).
                // `UserInterface.cs:249-253`: dispatch on the pressed
                // `lastDown` id, not the release pointer.
                let action = match pressed {
                    Some(id) => {
                        ui::world_select::card_hit_id_worlds(&l, &app.worlds, id, double_click).1
                    }
                    None => {
                        ui::world_select::card_hit_worlds(&l, &app.worlds, mouse, double_click).1
                    }
                };
                // A `DoubleClick` press raises only `OnLeftDoubleClick`
                // (`UIWorldListItem.cs:70`/`:100`) — the card body/preview's
                // `PlayGame`, never a button's `OnLeftClick` action (c1151).
                if double_click
                    && !matches!(
                        action,
                        Some(ui::world_select::CardAction::DoubleClickPlay(_))
                    )
                {
                    return None;
                }
                match action {
                    Some(ui::world_select::CardAction::Back) => Some(FlowClick::WorldBack),
                    // `NewWorldClick` (`:110-116`): the stand-in name reads
                    // `Main.WorldList.Count + 1` and the Journey default reads
                    // the active player's difficulty (`UIWorldCreation.cs:
                    // 319-322`) — the session entry's.
                    Some(ui::world_select::CardAction::New) => Some(FlowClick::WorldNew(
                        app.worlds.len(),
                        // `UIWorldCreation.SetDefaultOptions` reads the ACTIVE
                        // player's difficulty (`UIWorldSelect.cs:179`,
                        // `UIWorldCreation.cs:319-322`) — the card `CharPlay`
                        // selected, not a session stand-in.
                        app.active_player_difficulty(),
                    )),
                    // `PlayGame` (`:360-385`): `_data.IsValid` then
                    // `TryMovingToRejectionMenuIfNeeded` gate the launch. An
                    // invalid world's click is dead; a Journey mismatch sets
                    // the notice and refuses (the port has no `menuMode
                    // 1000000` page — ANALYSIS "World select (S1-H-10)").
                    Some(ui::world_select::CardAction::Play(i)) => world_play_click(app, i),
                    // `OnLeftDoubleClick += PlayGame`
                    // (`UIWorldListItem.cs:70`/`:100`): the same card, the
                    // second press inside 500 ms, through the same gate.
                    Some(ui::world_select::CardAction::DoubleClickPlay(i)) => {
                        world_play_click(app, i)
                    }
                    // `FavoriteButtonClick` (`:431-450`): `ToggleFavorite`
                    // saves (`FileData.cs:38-40`). `UIWorldSelect.Draw` runs
                    // `UpdateWorldsCache` (`:197,206-249`) and a changed
                    // `IsFavorite` calls `UpdateWorldsList` (`:153-166`), which
                    // re-sorts `IsFavorite descending, LastPlayed descending,
                    // Name` (`UIWorldListItem.cs:279-292` is the no-op the old
                    // comment stopped at) — the row moves on the next frame,
                    // exactly like the character twin (`flow.rs:1301-1310`).
                    // The port's marker is the `.trfav` sidecar
                    // (`save_list::WorldEntry::is_favorite`'s reader).
                    Some(ui::world_select::CardAction::ToggleFavorite(i)) => {
                        if let Some(w) = app.worlds.get_mut(i) {
                            w.is_favorite = !w.is_favorite;
                            // The world twin of the character favourite write
                            // (`flow.rs:1362-1367`): the shared `.trfav` helper
                            // reports the failure instead of dropping it, and
                            // the flag reverts so the list never diverges from
                            // the on-disk marker.
                            let path = w.path.clone();
                            if let Some(path) = &path {
                                if let Err(e) = crate::player_file::set_favorite_marker(
                                    path,
                                    w.is_favorite,
                                ) {
                                    log::warn!("world favourite write failed: {e}");
                                    w.is_favorite = !w.is_favorite;
                                }
                            }
                        }
                        app.resort_worlds();
                        None
                    }
                    // `RenameButtonClick` (`UIWorldListItem.cs:407-417`): the
                    // world twin — `Lang.menu[48]` "Enter World Name:",
                    // `allowEmpty: true`, the 27-character cap (`:411`).
                    Some(ui::world_select::CardAction::Rename(i)) => {
                        // `RenameButtonClick` (`UIWorldListItem.cs:407-417`)
                        // plays sound 10 (`Menu_Open`) before the keyboard.
                        app.audio.play_menu("Menu_Open");
                        let name = app
                            .worlds
                            .get(i)
                            .map(|w| w.name.clone())
                            .unwrap_or_default();
                        app.open_keyboard_with_tail(
                            ui::keyboard::Request {
                                label: ui::keyboard::enter_world_name(),
                                initial: name,
                                allow_empty: true,
                                max_length: 27,
                                context: ui::keyboard::Context::Text,
                            },
                            Some(FrontScreen::WorldSelect),
                            KeyboardTail::WorldRename,
                        );
                        // `this._data` rides the session (`UIWorldListItem.cs:
                        // 407-417`) — the submit rewrites THIS world's header.
                        if let Some(FrontScreen::Keyboard(session)) = app.front.as_mut() {
                            session.rename_index = Some(i);
                        }
                        None
                    }
                    // `DeleteButtonClick` (`:347-359`): parks the target, then
                    // `menuMode = 9`. The confirm page re-reads the parked
                    // name from the list (`apply_front_flow`).
                    Some(ui::world_select::CardAction::Delete(i))
                        if app.worlds.get(i).is_some_and(|w| w.path.is_some()) =>
                    {
                        Some(FlowClick::WorldDelete(i))
                    }
                    // The world twin: a `TR_FAKE_WORLDS` card carries `path:
                    // None`, so there is nothing to delete — say so instead of
                    // dropping the click (UI-INPUT-RUST §5.2 break 1).
                    Some(ui::world_select::CardAction::Delete(_)) => {
                        app.front_hint = Some(
                            "Cannot Delete: this entry has no save file".to_string(),
                        );
                        None
                    }
                    // `SeedButtonClick` (`UIWorldListItem.cs:452-456`): the
                    // clipboard takes the uncropped `GetFullSeedText()` and
                    // `_buttonLabel` latches `UI.SeedCopied` until the seed
                    // button's `ButtonMouseOut` (`:132-133,321-324`) clears it
                    // (A08-0209) — the card's own label, not statusText.
                    Some(ui::world_select::CardAction::Seed(i)) => {
                        if let Some(w) = app.worlds.get(i) {
                            let text =
                                ui::world_select::full_seed_text_from_entry(w, &w.seed_text);
                            ui::clipboard::set_text(&text);
                            app.world_seed_copied = Some(i);
                        }
                        None
                    }
                    _ => None,
                }
            }
            FrontScreen::Keyboard(_) => {
                // The keyboard's own click table (`UIVirtualKeyboard`'s
                // handlers): the on-screen keys type, the toggles cycle the
                // `KeyState`, Submit re-checks the validation, Cancel runs
                // the `_cancelAction`.
                // `NPCChatPanel`'s `AmountOfLines` (`NPCChatPanel.cs:180-187`),
                // read before the mutable `app.front` borrow.
                let sign_chat_lines =
                    ui::npc_chat::panel_lines(&app.lookups, app.chat_display_text()).len();
                let Some(FrontScreen::Keyboard(session)) = app.front.as_mut() else {
                    return None;
                };
                let can_restore = session.request.context.editing_sign()
                    && !app.sign_cancel_cache.is_empty();
                let l = ui::keyboard::layout_with_widths(
                    screen,
                    app.vk_grid,
                    session.request.context,
                    false, // `PlayerInput.UsingGamepad` — no gamepad input in the port
                    sign_chat_lines,
                    ui::text::death_font_width(&app.lookups, &session.state.text)
                        .unwrap_or(0.0),
                    ui::text::death_font_width(&app.lookups, &session.request.label).unwrap_or(0.0),
                );
                let click = ui::keyboard::click_at(
                    &session.state,
                    &l,
                    app.vk_grid,
                    mouse,
                    session.request.context,
                    can_restore,
                );
                // W4-g22 DOC-SWEEP — the on-screen keys' own cues
                // (`UIVirtualKeyboard.cs`): Shift/Symbol/letter keys/Space/
                // Backspace play 12 BEFORE the edit (`:252`/`:286`/`:525`/
                // `:499`/`:394`); Submit/Cancel play their 10/11 inside
                // `keyboard_submit`/`keyboard_cancel` already (the
                // validation gate decides), so they queue nothing here.
                match click {
                    ui::keyboard::Click::Char(_)
                    | ui::keyboard::Click::Shift
                    | ui::keyboard::Click::Symbol
                    | ui::keyboard::Click::Space
                    | ui::keyboard::Click::Backspace => {
                        app.audio.play_menu("Menu_Tick");
                    }
                    _ => {}
                }
                match click {
                    ui::keyboard::Click::Char(c) => ui::keyboard::type_char(&mut session.state, c),
                    // The shift button: `(keyState != Shift) ? Shift : Default`
                    // (`:250-254`).
                    ui::keyboard::Click::Shift => {
                        let next = if session.state.key_state == ui::keyboard::KeyState::Shift {
                            ui::keyboard::KeyState::Default
                        } else {
                            ui::keyboard::KeyState::Shift
                        };
                        session.state.set_key_state(next);
                    }
                    // The symbol button: `(keyState != Symbol) ? Symbol : Default`
                    // (`:284-289`).
                    ui::keyboard::Click::Symbol => {
                        let next = if session.state.key_state == ui::keyboard::KeyState::Symbol {
                            ui::keyboard::KeyState::Default
                        } else {
                            ui::keyboard::KeyState::Symbol
                        };
                        session.state.set_key_state(next);
                    }
                    // `PressSpace` writes without the Shift unlatch (`:491-502`).
                    ui::keyboard::Click::Space => ui::keyboard::write_str(&mut session.state, " "),
                    // The sign newline key (`:462-467`): sound 12 +
                    // `_textBox.Write("\n")` — no Shift unlatch, no submit.
                    ui::keyboard::Click::Newline => {
                        app.audio.play_menu("Menu_Tick");
                        ui::keyboard::write_str(&mut session.state, "\n");
                    }
                    // The restore key (`:476-484`): sound 12 +
                    // `RestoreCanceledInput(1)` — the cache returns to the
                    // box and empties (the row rebuilds without it).
                    ui::keyboard::Click::Restore => {
                        app.audio.play_menu("Menu_Tick");
                        crate::signs::restore_canceled_sign_input(app);
                    }
                    // The backspace key pops (`:392-397`).
                    ui::keyboard::Click::Backspace => session.state.backspace(),
                    // The desktop pair's handler checks the validation first
                    // (`:358-365`); the small pair's `InternalSubmit` re-checks
                    // too (`:970-978`) — the invalid click is dead either way.
                    // The chest context is always valid (`:692-703`'s
                    // `_editingChest` gate).
                    ui::keyboard::Click::Submit => {
                        if ui::keyboard::text_valid_for(
                            &session.state.text,
                            session.request.allow_empty,
                            session.request.context,
                        ) {
                            app.keyboard_submit();
                        }
                    }
                    // `_cancelAction` (`:319-323`, `:385-389`).
                    ui::keyboard::Click::Cancel => front_keyboard_cancel(app),
                    ui::keyboard::Click::None => {}
                }
                None
            }
            // `UIWorldLoad` has no click handlers (`UIWorldLoad.cs` — no
            // `Click_*`); the abort rides the Inventory trigger in Update
            // (`:54-58`), the port's key path below. The F5 overlay's
            // `UIWorldGenDebug` search bar keeps its click subscriptions
            // (`UIWorldGenDebug.cs:1026-1042`, `UIWrappedSearchBar.cs:223-238`):
            // a box click opens the text input (`Click_SearchArea` ->
            // `ToggleTakingText` -> `OpenVirtualKeyboardWhenNeeded`, the port's
            // virtual keyboard), the cancel cross clears the query with sound
            // 11 (or ticks 12 when `HasContents` is false).
            FrontScreen::WorldLoad(_) => {
                if app.worldgen_debug_open {
                    match ui::worldgen_debug::click_at(screen, mouse) {
                        ui::worldgen_debug::SearchClick::Search => {
                            let initial = app.worldgen_debug_search.clone();
                            app.open_keyboard_with_tail(
                                ui::keyboard::Request {
                                    label: crate::lang::text("UI.PlayerNameSlot"),
                                    initial,
                                    allow_empty: true,
                                    max_length: 50,
                                    context: ui::keyboard::Context::Text,
                                },
                                Some(self.clone()),
                                KeyboardTail::WorldGenDebugSearch,
                            );
                        }
                        ui::worldgen_debug::SearchClick::Cancel => {
                            if app.worldgen_debug_search.trim().is_empty() {
                                app.audio.play_menu("Menu_Tick"); // sound 12 (`:163`)
                            } else {
                                app.worldgen_debug_search.clear();
                                app.audio.play_menu("Menu_Close"); // sound 11 (`:159`)
                            }
                        }
                        // A08-0020: the pass rows and their snapshot buttons
                        // (`UIWorldGenDebug.cs:472-538`).
                        ui::worldgen_debug::SearchClick::None => {
                            app.worldgen_debug_left_click(screen, mouse);
                        }
                    }
                }
                None
            }
            // `UIReportsPage`'s one handler: the Back panel
            // (`GoBackClick`, `:210-215`). The log rows are read-only.
            FrontScreen::Reports(_) => {
                if ui::reports::back_hit(screen, mouse) {
                    Some(FlowClick::ReportsBack)
                    } else {
                        None
                    }
                }
            FrontScreen::ResourcePackInfo(_) => {
                // `GoBackClick` (`UIResourcePackInfoMenu.cs:170-173`) — the
                // one handler. The Back rect is wrap-independent, so the
                // detached layout is the click table's geometry (with the
                // `UITextPanel.SetText` minimum from the measured label).
                let back_label_w = app.front_header_w(&crate::lang::text("UI.Back"));
                let l = ui::resource_pack_info::layout_with_back_label(screen, 0.0, back_label_w);
                if ui::resource_pack_info::click_at(&l, mouse) {
                    Some(FlowClick::PackInfoBack)
                } else {
                    None
                }
            }
            FrontScreen::WorldCreationAdvanced(_) => {
                // The Advanced tab's click table (`UIWorldCreationAdvanced`'s
                // handlers through the draft): the randomize icon, the seed
                // plate, the option grid, the secret cell, Apply. The hit
                // resolves under a short borrow; the handlers re-borrow.
                let click = {
                    let Some(FrontScreen::WorldCreationAdvanced(draft)) = app.front.as_ref() else {
                        return None;
                    };
                    // `RefreshSecretSeedButton` (`UIWorldCreationAdvanced.cs:
                    // 165-169`): the flag reads the persisted
                    // `SecretSeedsTracker.SeedsForInterface`, i.e.
                    // `settings.secret_seeds`, not only the draft's in-session
                    // lists.
                    ui::world_creation_advanced::click_at_with_tracker(
                        draft,
                        &app.settings.secret_seeds,
                        screen,
                        mouse,
                    )
                };
                match click {
                    // `ClickRandomizeSeed` (`:441-445`) → `RandomizeSeed`
                    // (`UIWorldCreation.cs:532-539`): `Main.rand.Next()` —
                    // the bare global stand-in (the front end runs outside
                    // every swap).
                    ui::world_creation_advanced::Click::Randomize => {
                        // L2-2 — the icon is a `GroupOptionButton`, whose
                        // `LeftMouseDown` plays 12 before `ClickRandomizeSeed`
                        // (`UIWorldCreationAdvanced.cs:406-419`,
                        // `GroupOptionButton.cs:253-256`). The handler itself
                        // is silent.
                        app.audio.play_menu("Menu_Tick");
                        let seed = app.rngs.global().next().to_string();
                        if let Some(FrontScreen::WorldCreationAdvanced(draft)) = app.front.as_mut() {
                            draft.seed = seed;
                            draft.is_special_seed_text = false;
                        }
                        None
                    }
                    // `Click_SetSeed` → `OpenSeedInputMenu` (`:447-450`):
                    // the same keyboard the base screen opens, returning
                    // to the Advanced tab (`GoBackHere` → `_goBackTarget`).
                    // L2-2 — `OpenSeedInputMenu` plays 10 itself
                    // (`UIWorldCreation.cs:706-712`).
                    ui::world_creation_advanced::Click::Seed => {
                        app.audio.play_menu("Menu_Open");
                        // `_goBackTarget` is the SAME live Advanced instance
                        // (`UIWorldCreation.cs:509-515`, `:970-973`), so the
                        // Everything icon's glitch walker (captured once by
                        // `ProvideUIElement`, `WorldSeedOption_Everything.cs:
                        // 70-92`) survives the keyboard round trip
                        // (`keyboard_submit`/`keyboard_cancel` re-enter via
                        // `enter_front`).
                        app.world_advanced_keep_glitch = true;
                        let Some(front) = app.front.clone() else {
                            return None;
                        };
                        app.open_keyboard_with_tail(
                            ui::keyboard::Request {
                                label: ui::keyboard::enter_seed(),
                                initial: String::new(),
                                allow_empty: true,
                                max_length: i32::MAX as usize,
                                context: ui::keyboard::Context::Text,
                            },
                            Some(front),
                            KeyboardTail::WorldSeed,
                        );
                        None
                    }
                    // `ClickSeedOption` (`:255-260`): the toggle runs the
                    // Enabled cascades; sound 12 (`GroupOptionButton.
                    // LeftMouseDown`, `:253-257`).
                    ui::world_creation_advanced::Click::Option(i) => {
                        app.audio.play_menu("Menu_Tick");
                        if let Some(FrontScreen::WorldCreationAdvanced(draft)) = app.front.as_mut() {
                            draft.toggle_seed_option(tr_core::seeds::OPTION_TABLE[i].id);
                        }
                        None
                    }
                    // A08-0210 — the secret-seeds cell is a `GroupOptionButton`
                    // whose `LeftMouseDown` plays 12 on the PRESS
                    // (`GroupOptionButton.cs:253-257`). Its own handler
                    // `SecretSeedButton_OnLeftClick` is an `OnLeftClick`
                    // (`UIWorldCreationAdvanced.cs:193`, `:207-212`): it runs
                    // on the RELEASE (second 12 + list hop) in `release_click`,
                    // never here on the press.
                    ui::world_creation_advanced::Click::SecretSeeds => {
                        app.audio.play_menu("Menu_Tick");
                        None
                    }
                    // `Click_GoBack` → `GoBack` (`:470-481`): sound 11 +
                    // the base creation screen.
                    ui::world_creation_advanced::Click::Apply => {
                        Some(FlowClick::WorldAdvancedBack)
                    }
                    ui::world_creation_advanced::Click::None => None,
                }
            }
            FrontScreen::SecretSeedsList(_) => {
                let (rows, attached, scroll) = {
                    let Some(FrontScreen::SecretSeedsList(state)) = app.front.as_ref() else {
                        return None;
                    };
                    let rows = ui::secret_seeds_list::interface_rows_with_tracker(
                        &state.draft,
                        &state.tracked,
                    );
                    let root = ui::secret_seeds_list::root_rect(screen);
                    let panel = ui::secret_seeds_list::panel_rect(&root);
                    let inner = ui::secret_seeds_list::list_container_inner(&panel);
                    let attached = ui::secret_seeds_list::content_height(rows.len()) > inner[3];
                    (rows, attached, state.scroll)
                };
                let click = ui::secret_seeds_list::click_at(
                    screen,
                    mouse,
                    rows.len(),
                    scroll,
                    attached,
                );
                match click {
                    // `ClickSecretSeed` (`:219-236`): the toggle + sound 12.
                    ui::secret_seeds_list::Click::Row(i) => {
                        app.secret_seeds_row_click(i);
                        None
                    }
                    // `GoBack` (`:386-391`): sound 11 + the Advanced tab.
                    ui::secret_seeds_list::Click::Apply => Some(FlowClick::SecretSeedsBack),
                    ui::secret_seeds_list::Click::None => None,
                }
            }
            FrontScreen::ResourcePackSelection(_) => {
                // The selection menu's click table (`PopulatePackList`'s
                // handlers + `GoBackClick`/`OpenFoldersClick`). The mutations
                // run under the borrow; the navigation clicks ride the flow
                // table. Every button plays sound 12 itself (`:152/:159/:200`
                // etc.) — the flow's generic cue is suppressed for this
                // screen (the `front_click_cue` gate below).
                let header_w = app.front_header_w(&crate::lang::text("UI.ResourcePacks"));
                let l = ui::resource_packs::layout(screen, header_w);
                let divider_h = app.lookups.ui_divider.map_or(4.0, |s| s.height as f32);
                let Some(FrontScreen::ResourcePackSelection(state)) = app.front.as_mut() else {
                    return None;
                };
                let (available, enabled) = (state.available(), state.enabled());
                let click = ui::resource_packs::click_at(
                    &l, &available, &enabled,
                    state.available_scroll, state.enabled_scroll, divider_h, mouse,
                );
                match click {
                    ui::resource_packs::Click::Back => {
                        // `HandleBackButtonUsage` (`:480-492`): sound 11,
                        // ApplyListChanges (the enabled-only list becomes the
                        // active one, `AssetSourceController.cs:38-63` — the
                        // port stores it in the config), Main.SaveSettings.
                        app.audio.play_menu("Menu_Close");
                        commit_resource_pack_selection(app);
                        Some(FlowClick::PackSelectionBack)
                    }
                    ui::resource_packs::Click::OpenFolder => {
                        // `OpenFoldersClick` (`UIResourcePackSelectionMenu.cs:
                        // 468-473`): sound 12 then `Utils.OpenFolder` on
                        // `Main.SavePath/ResourcePacks` (`AssetInitializer.cs:
                        // 58-63`). `open_resource_packs_folder` creates the
                        // folder (`TryCreatingDirectory`) and fire-and-forgets
                        // the OS shell open (`Utils.cs:1187-1206`).
                        app.audio.play_menu("Menu_Tick");
                        if let Err(e) = ui::resource_packs::open_resource_packs_folder() {
                            log::warn!("opening the resource-pack folder failed: {e}");
                            // `FancyErrorPrinter.ShowDirectoryCreationFailError`
                            // (`FancyErrorPrinter.cs:80-112`) via the notice channel.
                            if let Some(msg) = crate::resource_pack::resource_packs_dir()
                                .and_then(|d| ui::resource_packs::directory_creation_fail_message(&e, &d))
                            {
                                app.front_hint = Some(msg);
                            }
                        }
                        None
                    }
                    ui::resource_packs::Click::Enable(i) | ui::resource_packs::Click::Disable(i) => {
                        // The toggle (`:198-205`): the `GroupOptionButton`
                        // `LeftMouseDown` (`GroupOptionButton.cs:253-256`)
                        // plays 12 and the handler plays 12 again (c1171),
                        // then flip IsEnabled,
                        // SetResourcePackAsTopPriority, PopulatePackList.
                        app.audio.play_menu("Menu_Tick");
                        app.audio.play_menu("Menu_Tick");
                        state.packs.packs[i].is_enabled = !state.packs.packs[i].is_enabled;
                        state.packs.set_top_priority(i);
                        state.populate();
                        // K9-1r: the row moved across lists, so both stale
                        // scroll offsets clamp to the new content - view.
                        ui::resource_packs::clamp_scrolls(state, &l);
                        None
                    }
                    ui::resource_packs::Click::Info(i) => {
                        // `Click_Info` (`:266-273`): sound 10, the info
                        // screen opens over the parked selection screen.
                        app.audio.play_menu("Menu_Open");
                        Some(FlowClick::PackInfo(i))
                    }
                    ui::resource_packs::Click::OrderUp(i) => {
                        // `CreateOffsetButton(-1)` (`:148-164`): sound 12
                        // from `LeftMouseDown` + 12 from the handler (c1171);
                        // the dead-end gate (`:131`, SortingOrder == 0)
                        // plays the cue without moving.
                        app.audio.play_menu("Menu_Tick");
                        app.audio.play_menu("Menu_Tick");
                        if state.packs.packs[i].sorting_order != 0 {
                            state.packs.offset_priority(i, -1);
                            state.populate();
                            ui::resource_packs::clamp_scrolls(state, &l);
                        }
                        None
                    }
                    ui::resource_packs::Click::OrderDown(i) => {
                        // `CreateOffsetButton(1)`: the bottom-end gate
                        // (`:131`, SortingOrder == count - 1); the handler's
                        // 12 plus the `LeftMouseDown` 12 (c1171).
                        app.audio.play_menu("Menu_Tick");
                        app.audio.play_menu("Menu_Tick");
                        if state.packs.packs[i].sorting_order != state.enabled().len() as i32 - 1 {
                            state.packs.offset_priority(i, 1);
                            state.populate();
                            ui::resource_packs::clamp_scrolls(state, &l);
                        }
                        None
                    }
                    ui::resource_packs::Click::None => None,
                }
            }
            FrontScreen::WorkshopPublishPacks(_) => {
                // `GoBackClick` (`:104-107`) + the Publish button /
                // card double-click (`PublishButtonClick_ImportResourcePack
                // ToLocalFiles`, `UIWorkshopPublishResourcePackListItem.cs:
                // 125-131`). The Publish button plays 12 itself
                // (`UIIconTextButton.LeftMouseDown`, `:102-106`); the tail
                // is the documented notice (the Steam publish form is out
                // of the d84 range).
                let Some(FrontScreen::WorkshopPublishPacks(state)) = app.front.as_mut() else {
                    return None;
                };
                let rows = state.rows().len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                let scroll = state.scroll;
                let lookups = &app.lookups;
                let action = |rr: [f32; 4], i: usize| {
                    ui::workshop_publish::pack_action_rect(lookups, rr, i)
                };
                let icon = |rr: [f32; 4], i: usize| {
                    ui::workshop_publish::pack_icon_rect(lookups, rr, i)
                };
                let title = "UI.WorkshopSelectResourcePackToPublishMenuTitle";
                let click = ui::workshop_publish::click_at(
                    &l, lookups, title, rows, 82.0, scroll, action, icon, mouse, double_click, false,
                );
                match click {
                    ui::workshop_publish::Click::Back => Some(FlowClick::WorkshopListBack),
                    ui::workshop_publish::Click::Publish(row) => {
                        // `:127` — the `evt.Target` gate: the button's own
                        // click or the icon/body double-click. `canPublish`
                        // is always true (no zips), so the rejection menu
                        // (`:133-147`) never runs. A08-0211: the 12 cue is the
                        // button's `LeftMouseDown` (`UIIconTextButton.cs:
                        // 103-107`) and already fired on the PRESS edge through
                        // `App::front_press_click`; this release handler
                        // (`PublishButtonClick_ImportResourcePackToLocalFiles`,
                        // `:125-131`) is silent, as is the body double-click.
                        // Open the publish-info form over this select screen.
                        // K9-6.
                        Some(FlowClick::WorkshopPublishInfo(
                            ui::workshop_publish_info::PublishedObjectKind::ResourcePack,
                            row,
                        ))
                    }
                    _ => None,
                }
            }
            FrontScreen::WorkshopPublishWorlds(_) => {
                // `GoBackClick` (`UIWorkshopSelectWorldToPublish.cs:101-104`)
                // + the Publish button / card double-click
                // (`PublishButtonClick_ImportWorldToLocalFiles`,
                // `UIWorkshopPublishWorldListItem.cs:35/:41/:42`). The tail
                // is the documented notice (`WorkshopPublishInfoStateForWorld`,
                // `:77`, is out of the d84 range).
                let Some(FrontScreen::WorkshopPublishWorlds(state)) = app.front.as_mut() else {
                    return None;
                };
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                let scroll = state.scroll;
                let lookups = &app.lookups;
                let action = |rr: [f32; 4], i: usize| {
                    ui::workshop_publish::world_action_rect(lookups, rr, i)
                };
                let icon = |rr: [f32; 4], i: usize| {
                    ui::workshop_publish::world_icon_rect(lookups, rr, i)
                };
                let title = "UI.WorkshopSelectWorldToPublishMenuTitle";
                let click = ui::workshop_publish::click_at(
                    &l, lookups, title, rows, 82.0, scroll, action, icon, mouse, double_click, false,
                );
                match click {
                    ui::workshop_publish::Click::Back => Some(FlowClick::WorkshopListBack),
                    ui::workshop_publish::Click::Publish(row) => {
                        // `:75` — the `evt.Target` gate: the button's own
                        // click or the icon/body double-click. Every row is
                        // valid (PopulateEntries' RemoveAll, `:139`), so no
                        // IsValid gate here. A08-0211: the 12 cue is the
                        // button's `LeftMouseDown` (`UIIconTextButton.cs:
                        // 103-107`), already played on the PRESS edge
                        // (`App::front_press_click`); the release handler
                        // (`PublishButtonClick_ImportWorldToLocalFiles`,
                        // `:73-79`) is silent. Open the publish-info form. K9-6.
                        Some(FlowClick::WorkshopPublishInfo(
                            ui::workshop_publish_info::PublishedObjectKind::World,
                            row,
                        ))
                    }
                    _ => None,
                }
            }
            FrontScreen::WorkshopImportWorlds(_) => {
                // `GoBackClick` (`UIWorkshopWorldImport.cs:107-110`) + the
                // play button / card double-click
                // (`ImportButtonClick_ImportWorldToLocalFiles`,
                // `UIWorkshopImportWorldListItem.cs:96-105`). Without Steam
                // the list is always empty (`UpdateWorkshopWorldList`,
                // `:142-153`), so only Back is reachable live.
                let Some(FrontScreen::WorkshopImportWorlds(state)) = app.front.as_mut() else {
                    return None;
                };
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 96.0);
                let scroll = state.scroll;
                let lookups = &app.lookups;
                let action = |rr: [f32; 4], i: usize| {
                    ui::workshop_publish::import_action_rect(lookups, rr, i)
                };
                let icon = |rr: [f32; 4], i: usize| {
                    ui::workshop_publish::import_icon_rect(lookups, rr, i)
                };
                let title = "UI.WorkshopImportWorld";
                let click = ui::workshop_publish::click_at(
                    &l, lookups, title, rows, 96.0, scroll, action, icon, mouse, double_click, true,
                );
                match click {
                    ui::workshop_publish::Click::Back => Some(FlowClick::WorkshopListBack),
                    ui::workshop_publish::Click::Import(row) => {
                        // `:98-104`: the IsValid gate + sound 10, then the
                        // rename keyboard over the parked import screen.
                        // The submit tail (`OnFinishedSettingName`,
                        // `:107-114`) needs `SocialAPI.Workshop` — the
                        // documented no-Steam notice.
                        let Some(entry) = state.worlds.get(row) else { return None };
                        if !entry.valid {
                            return None;
                        }
                        let name = entry.name.clone();
                        let parked = (**state).clone();
                        app.audio.play_menu("Menu_Open");
                        app.open_keyboard_with_tail(
                            ui::keyboard::Request {
                                label: crate::lang::text("Workshop.EnterNewNameForImportedWorld"),
                                initial: name,
                                allow_empty: true,
                                max_length: 27,
                                context: ui::keyboard::Context::Text,
                            },
                            Some(FrontScreen::WorkshopImportWorlds(Box::new(parked))),
                            KeyboardTail::WorldImport,
                        );
                        None
                    }
                    _ => None,
                }
            }
            FrontScreen::WorkshopHub(_) => {
                // The hub's handlers (`UIWorkshopHub.cs:128-174`,
                // `:294-305`). The grid openers play 10 themselves; Back
                // plays 11 (`:297` + `:343` — the vanilla plays it twice,
                // the port once through the cue arm); Logs plays 10 and
                // opens the reports page (d85 row 10 — the notice).
                let title = crate::lang::text("UI.WorkshopHub");
                let title_w = app.front_header_w(&title);
                let sep_h = app.lookups.ui_separator.map_or(2.0, |s| s.height as f32);
                let l = ui::workshop_hub::layout(screen, title_w, sep_h);
                match ui::workshop_hub::click_at(&l, mouse) {
                    ui::workshop_hub::Click::Back => Some(FlowClick::WorkshopHubBack),
                    ui::workshop_hub::Click::Logs => {
                        // `GoLogsClick` (`UIWorkshopHub.cs:300-305`):
                        // `Main.IssueReporterIndicator.Hide()` then
                        // `Main.OpenReportsMenu()`, sound 10. The reports page
                        // is live (`reports.rs`); `open_reports` parks the hub
                        // as its Back target exactly like `OpenReportsMenu`
                        // parks the live `UIState`. K9-5.
                        app.audio.play_menu("Menu_Open");
                        app.issue_indicator.hide();
                        app.open_reports();
                        None
                    }
                    ui::workshop_hub::Click::Button(ui::workshop_hub::BTN_IMPORT) => {
                        Some(FlowClick::HubOpenImport)
                    }
                    ui::workshop_hub::Click::Button(ui::workshop_hub::BTN_USE) => {
                        Some(FlowClick::HubOpenUsePacks)
                    }
                    ui::workshop_hub::Click::Button(ui::workshop_hub::BTN_PUBLISH_WORLDS) => {
                        Some(FlowClick::HubOpenPublishWorlds)
                    }
                    ui::workshop_hub::Click::Button(ui::workshop_hub::BTN_PUBLISH_PACKS) => {
                        Some(FlowClick::HubOpenPublishPacks)
                    }
                    _ => None,
                }
            }
            FrontScreen::WorkshopPublishInfo { .. } => {
                // The trait method borrows `self`; the click handlers mutate
                // the live form, so take the App's mutable front like the
                // other workshop arms do.
                let Some(FrontScreen::WorkshopPublishInfo { state, .. }) =
                    app.front.as_mut()
                else {
                    return None;
                };
                // `AWorkshopPublishInfoState`'s release-click handlers:
                // Back (`Click_GoBack`, `:592-595`) and Publish
                // (`Click_Publish`, `:608-633`) are silent in the source (the
                // generic cue arm below lists both as silent). K9-6.
                // Preview (`Click_SetPreviewImage`, `:206-210`), Publicity
                // (`ClickPublicityOption`, `:485-494`), Tag (`ClickTagOption`,
                // `:478-483`) and Disclaimer (`:216`) are `OnLeftMouseDown`
                // controls (`:172`/`:396`/`:428`) and already fired on the
                // press through `App::front_press_click` (c1173).
                let tag_count = state.tags.len();
                let l = ui::workshop_publish_info::form_layout(screen, tag_count);
                match ui::workshop_publish_info::click_at(&l, tag_count, state.scroll, mouse) {
                    Some(ui::workshop_publish_info::FormClick::Back) => {
                        Some(FlowClick::WorkshopPublishInfoBack)
                    }
                    Some(ui::workshop_publish_info::FormClick::Publish) => {
                        Some(FlowClick::WorkshopPublishInfoPublish)
                    }
                    // The `OnLeftMouseDown` controls already fired on the
                    // press (`App::front_press_click`); the release click is
                    // a no-op for them.
                    _ => None,
                }
            }
        }
    }

    fn release_click(
        &self,
        app: &mut App,
        screen: Vec2,
        mouse: Vec2,
        pressed: Option<u32>,
    ) -> Option<FlowClick> {
        // A08-0210 — `SecretSeedButton_OnLeftClick`
        // (`UIWorldCreationAdvanced.cs:193,207-212`) is the one `OnLeftClick`
        // subscriber on the press-activated Advanced tab: the release over
        // the pressed cell (`lastDown.ContainsPoint`, `UserInterface.cs:250`)
        // plays 12 and opens the secret-seeds list. The press already played
        // the `GroupOptionButton.LeftMouseDown` 12 in `click`.
        let FrontScreen::WorldCreationAdvanced(draft) = self else {
            return None;
        };
        if pressed != Some(WCA_SECRET_SEEDS) {
            return None;
        }
        if ui::world_creation_advanced::click_at_with_tracker(
            draft,
            &app.settings.secret_seeds,
            screen,
            mouse,
        ) != ui::world_creation_advanced::Click::SecretSeeds
        {
            return None;
        }
        app.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` `:211`
        Some(FlowClick::SecretSeedsOpen)
    }

    fn key(&self, app: &mut App, event: &KeyEvent) {
        self.screen_key(app, Some(event), None);
    }

    fn key_mouse(&self, app: &mut App, button: winit::event::MouseButton) -> bool {
        let ui_profile = !matches!(self, FrontScreen::Keyboard(_));
        let back = if ui_profile {
            app.is_bound_ui_mouse(crate::input_map::Action::Inventory, button)
        } else {
            app.is_bound_mouse(crate::input_map::Action::Inventory, button)
        };
        if back {
            self.screen_key(app, None, Some(button));
        }
        back
    }
}

impl FrontScreen {
    /// Shared body of [`FrontScreenBehaviours::key`] and
    /// [`FrontScreenBehaviours::key_mouse`]: the keyboard arm passes
    /// `Some(event)`; the mouse arm passes `Some(button)` for the joined
    /// `MouseKeys` press (`PlayerInput.cs:1511-1539`), so a front-screen
    /// `Inventory` (Back) row rebound to `Mouse1`-`Mouse5` fires like Escape.
    fn screen_key(
        &self,
        app: &mut App,
        event: Option<&KeyEvent>,
        mouse: Option<winit::event::MouseButton>,
    ) {
        // `UILinksInitializer.FancyExit` (`UILinksInitializer.cs:2312-2347`)
        // is driven by `PlayerInput.Triggers.JustPressed.Inventory` (default
        // Escape, `input_profiles.rs`). Every front screen routes its Back
        // through this one predicate (F1). `PlayerInput.cs:1506-1510` selects
        // `InputMode.KeyboardUI` (its own `Inventory` row) while
        // `Main.gameMenu && !WritingText`; the virtual keyboard (`!WritingText`
        // false) keeps the gameplay Keyboard table.
        let ui_profile = !matches!(self, FrontScreen::Keyboard(_));
        let back = match (event, mouse) {
            (Some(event), _) => matches!(
                event.physical_key,
                PhysicalKey::Code(code) if if ui_profile {
                    app.is_bound_ui(crate::input_map::Action::Inventory, code)
                } else {
                    app.is_bound(crate::input_map::Action::Inventory, code)
                }
            ),
            (None, Some(button)) => if ui_profile {
                app.is_bound_ui_mouse(crate::input_map::Action::Inventory, button)
            } else {
                app.is_bound_mouse(crate::input_map::Action::Inventory, button)
            },
            (None, None) => false,
        };
        match self {
            // The keyboard is the one front screen with text input:
            // `Main.GetInputText` edits its text every frame
            // (`UIVirtualKeyboard.DrawSelf`, `:757-879`), Enter submits
            // through `CanSubmit` (`:840-842`) and Escape runs the cancel
            // (`:848`'s `TryEscapingMenu`). The SIGN context's Enter
            // appends a newline instead (`:828-830` — `text += "\n"`, the
            // multi-line sign edit); the submit rides the Save button or
            // the dialog's Save interaction.
            FrontScreen::Keyboard(_) => {
                // L2-5 — `Main.GetInputText`'s clipboard/edit accelerators
                // (`Main.cs:20290-20342`) live ONLY in `front_keyboard_input`
                // (`loop.rs`, which runs first on every pressed key through
                // `KeyboardState::get_input_text`); the old duplicate here was
                // unreachable and is deleted (c1183).
                // `FancyExit` case 6 (`UILinksInitializer.cs:2336-2339`): the
                // keyboard cancels on the rebindable Inventory trigger as well
                // as the literal `Main.inputTextEscape` Escape (F3/B7).
                // The printable-text append lives ONLY in
                // `front_keyboard_input` (`Main.GetInputText`'s
                // `!(Ctrl && !Alt)` gate, `loop.rs`); the old copy here was
                // unreachable for printable input and lacked that gate (F4).
                // The Ctrl && !Alt branch (`Main.cs:20309-20328`) skips the
                // key loop that sets `inputTextEnter`/`inputTextEscape`
                // (`:20347-20358`), so Enter/Escape do nothing while Ctrl is
                // held without Alt; Backspace is handled after the if/else
                // (`:20369-20392`) and stays live (c1178-c1182).
                let held = |c: KeyCode| app.physical_keys.contains(&c);
                let ctrl_only = (held(KeyCode::ControlLeft) || held(KeyCode::ControlRight))
                    && !(held(KeyCode::AltLeft) || held(KeyCode::AltRight));
                // A08-0213 — Ctrl without Alt skips the key loop, so the
                // Inventory trigger must not cancel from the keyboard either
                // (`Main.cs:20309-20358`, `PlayerInput.cs:1516-1519`); the
                // mouse path (`key_mouse`, event None) keeps `MouseKeys`.
                if keyboard_back_cancels(back, event.is_none(), ctrl_only) {
                    front_keyboard_cancel(app);
                    return;
                }
                let Some(event) = event else { return; };
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Backspace) => app.keyboard_backspace(),
                    PhysicalKey::Code(KeyCode::Escape) if !ctrl_only => {
                        front_keyboard_cancel(app)
                    }
                    PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) if !ctrl_only => {
                        if app.sign_editing() {
                            app.keyboard_character('\n'); // `:828-830`
                        } else {
                            app.keyboard_enter();
                        }
                    }
                    _ => {}
                }
            }
            // `UIWorldLoad.Update`'s Inventory-abort arm
            // (`UIWorldLoad.cs:54-58`): the Inventory trigger queues the
            // abort once and plays sound 11. The port reads the press edge
            // here (the C# polls `Triggers.Current.Inventory` every Update;
            // the `!QueuedAbort` gate makes the held key a no-op after the
            // first). The F5 debug arm (`:50-53`) opens `UIWorldGenDebug`
            // while `DebugOptions.enableDebugCommands` — the port's
            // `TR_DEBUG` stand-in (W4-f23 closeout item 1: the driver lands
            // as an overlay over the loading screen, not a new FrontScreen).
            FrontScreen::WorldLoad(_) => {
                // A08-0214 — after F5 opens `UIWorldGenDebug`
                // (`UIWorldGenDebug.cs:847-852` swaps the state), only
                // `UIWorldGenDebug.Update` runs: Inventory queues the abort
                // silently (`:1241-1244`, no sound 11) and movement keys do
                // not arm the loading screen's gamepad cursor (`:1254-1261`
                // steps passes instead — the port job has no step control,
                // so the key is inert here).
                if app.worldgen_debug_open {
                    if back {
                        app.worldgen_debug_queue_abort();
                    }
                    return;
                }
                let Some(event) = event else {
                    if back {
                        app.world_load_queue_abort();
                    }
                    return;
                };
                if let PhysicalKey::Code(code) = event.physical_key {
                    // `UIWorldGenDebug.Open()` (`:52`) is an independent `if`
                    // in `UIWorldLoad.Update` (`:50-58`) — not an `else` of the
                    // Inventory abort — and the swap to the new state
                    // (`UIWorldGenDebug.cs:847-857`) stops `UIWorldLoad.Update`
                    // from running, so F5 only ever OPENS: a repeat re-opens
                    // (a fresh state) and never closes. The close is the
                    // generation-end tail (`WorldGenerator.cs:462`), cleared by
                    // `update_world_load`.
                    if code == KeyCode::F5 && crate::env::debug() && !app.worldgen_debug_open {
                        // Guarded so the write is open-only: the C# never
                        // closes here (the state swap stops `UIWorldLoad`).
                        app.worldgen_debug_toggle();
                    }
                    if app.is_bound_ui(crate::input_map::Action::Inventory, code) {
                        app.world_load_queue_abort();
                    } else if world_load_movement_key(app, code) {
                        // `UILinkPointNavigator.Update` (`:394-417`) runs while
                        // `PlayerInput.Triggers.Current.UsedMovementKey` — set
                        // by a movement key (`KeyConfiguration.cs:41-44`). The
                        // link point is the `UpdateGamepadSquiggle` lemniscate
                        // (`UIWorldLoad.cs:122-127`), so the cursor chases the
                        // infinity under the progress bar.
                        world_load_cursor_activate(app);
                    }
                }
            }
            // The other screens take no keys: the world controls stay parked
            // while a front screen is live (the gamepad snap points are out
            // of scope, §J.3). The W4-d85 screens' `IHaveBackButtonCommand`
            // Escape arms run through the same Back hops their Apply/Back
            // panels use (the port's Escape stand-in, the keyboard's
            // `TryEscapingMenu` pattern). `UIReportsPage` is a plain
            // `UIState` with NO `IHaveBackButtonCommand` (`UIReportsPage.cs:
            // 16`), but its Draw still installs
            // `BackButtonCommand = 1` (`:238`), so `FancyExit` case 1 plays 11
            // and sets `Main.menuMode = 0` (F2).
            FrontScreen::Reports(_) => {
                if back {
                    app.audio.play_menu("Menu_Close");
                    app.apply_front_flow(self.clone(), FlowClick::FrontBackToMain);
                }
            }
            FrontScreen::WorldCreationAdvanced(_) => {
                if back {
                    app.audio.play_menu("Menu_Close");
                    if let Some(front) = app.front.clone() {
                        app.apply_front_flow(front, FlowClick::WorldAdvancedBack);
                    }
                }
            }
            FrontScreen::SecretSeedsList(_) => {
                if back {
                    app.audio.play_menu("Menu_Close");
                    if let Some(front) = app.front.clone() {
                        app.apply_front_flow(front, FlowClick::SecretSeedsBack);
                    }
                }
            }
            // `UILinksInitializer.FancyExit` (`:2312-2347`): every front
            // screen's Back route (F1). The screens without an
            // `IHaveBackButtonCommand` use their own click handler's cue.
            FrontScreen::CharSelect => {
                if back {
                    // `UICharacterSelect.GoBackClick` (`:116-120`): 11 + mode 0.
                    app.audio.play_menu("Menu_Close");
                    app.apply_front_flow(self.clone(), FlowClick::CharBack);
                }
            }
            FrontScreen::WorldSelect => {
                if back {
                    // `UIWorldSelect.GoBackClick` (`:118-122`): 11 + mode
                    // 1/12 (the multiplayer split rides `apply_front_flow`).
                    app.audio.play_menu("Menu_Close");
                    app.apply_front_flow(self.clone(), FlowClick::WorldBack);
                }
            }
            FrontScreen::WorldCreation(_) => {
                if back {
                    // `GoBack` (`UIWorldCreation.cs:670-674`): 11 + the world
                    // select (no discard confirm on this screen).
                    app.audio.play_menu("Menu_Close");
                    app.apply_front_flow(self.clone(), FlowClick::WorldCreateBack);
                }
            }
            FrontScreen::CharCreation(_) => {
                if back {
                    // `HandleBackButtonUsage` (`UICharacterCreation.cs:2391-
                    // 2405`): a non-CharInfo category plays 12 and re-selects
                    // CharInfo; on CharInfo it falls through to `GoBack`
                    // (`:1237-1249` — dirty parks the mode-40 confirm, clean
                    // reopens the char select).
                    let mut reset = false;
                    let mut go_back = false;
                    if let Some(FrontScreen::CharCreation(state)) = app.front.as_mut() {
                        if state.category != 0 {
                            state.category = 0;
                            reset = true;
                        } else {
                            go_back = true;
                        }
                    }
                    if reset {
                        app.audio.play_menu("Menu_Tick"); // `:2395` sound 12
                    } else if go_back {
                        app.audio.play_menu("Menu_Close"); // `GoBack`, `:1239`
                        let state = match app.front.as_ref() {
                            Some(FrontScreen::CharCreation(s)) => Some(s.clone()),
                            _ => None,
                        };
                        if let Some(state) = state {
                            if state.draft.dirty {
                                let name = (!state.draft.name.is_empty())
                                    .then(|| state.draft.name.clone());
                                app.front = None;
                                app.front_backup = Some(FrontScreen::CharCreation(state));
                                app.park_menu();
                                app.menu = Some(menu::Menu::open_confirm_discard(
                                    app.settings.clone(),
                                    name,
                                ));
                            } else {
                                app.front = None;
                                app.enter_front(FrontScreen::CharSelect);
                            }
                        }
                    }
                }
            }
            FrontScreen::ResourcePackSelection(_) => {
                if back {
                    // `HandleBackButtonUsage` (`:476-488`): 11,
                    // ApplyListChanges (the enabled-only list becomes the
                    // active one) and Main.SaveSettings, then the hub /
                    // `menuMode 0` target.
                    app.audio.play_menu("Menu_Close");
                    commit_resource_pack_selection(app);
                    app.apply_front_flow(self.clone(), FlowClick::PackSelectionBack);
                }
            }
            // `UIResourcePackInfoMenu.GoBackClick` (`:170-173`) is silent, but
            // its Draw installs `BackButtonCommand = 1` (`:196`) — the
            // Escape/Inventory key runs `FancyExit` case 1 (`:2219-2224`):
            // sound 11 + `Main.menuMode = 0`, not the silent click hop (F1/B2).
            FrontScreen::ResourcePackInfo(_) => {
                if back {
                    app.audio.play_menu("Menu_Close");
                    app.apply_front_flow(self.clone(), FlowClick::FrontBackToMain);
                }
            }
            FrontScreen::WorkshopHub(state) => {
                if back {
                    // `UIWorkshopHub.HandleBackButtonUsage` (`:329-339`): 11
                    // only when a previous state is parked (`:338`); a null
                    // target closes to mode 0 silently.
                    if state.back.is_some() {
                        app.audio.play_menu("Menu_Close");
                    }
                    app.apply_front_flow(self.clone(), FlowClick::WorkshopHubBack);
                }
            }
            FrontScreen::WorkshopPublishPacks(_)
            | FrontScreen::WorkshopPublishWorlds(_)
            | FrontScreen::WorkshopImportWorlds(_) => {
                if back {
                    // The three lists' `HandleBackButtonUsage` (`:109-113`
                    // and twins): 11 + the parked hub.
                    app.audio.play_menu("Menu_Close");
                    app.apply_front_flow(self.clone(), FlowClick::WorkshopListBack);
                }
            }
            FrontScreen::WorkshopPublishInfo { .. } => {
                if back {
                    // `AWorkshopPublishInfoState.HandleBackButtonUsage`
                    // (`:592-601`) plays NO sound: the previous state returns
                    // (or `menuMode 0`).
                    app.apply_front_flow(self.clone(), FlowClick::WorkshopPublishInfoBack);
                }
            }
            _ => {}
        }
    }
}

/// `UIResourcePackSelectionMenu.HandleBackButtonUsage` (`:476-488`):
/// ApplyListChanges writes the enabled-only list into the config and
/// `Main.SaveSettings` persists it. Shared by the click Back and the Escape
/// (Back) arm so the save cannot be skipped (F1).
fn commit_resource_pack_selection(app: &mut App) {
    let Some(FrontScreen::ResourcePackSelection(state)) = app.front.as_ref() else {
        return;
    };
    let enabled_only = crate::resource_pack::ResourcePackList {
        packs: state
            .enabled()
            .iter()
            .map(|&i| state.packs.packs[i].clone())
            .collect(),
    };
    app.settings.resource_packs = enabled_only.to_json();
    if let Err(e) = app.settings.save() {
        log::warn!("resource pack config save failed: {e}");
    }
}

/// The virtual keyboard's cancel (`UIVirtualKeyboard.Cancel`,
/// `UIVirtualKeyboard.cs:1084-1091`): play 11, then run the session's
/// `_cancelAction`. The card lists' `GoBackHere` (`UICharacterListItem.cs:
/// 214-216`, `UIWorldListItem.cs:426-429`) restores the screen silently, but
/// the workshop import list's `GoBackHere` (`UIWorkshopImportWorldListItem.cs:
/// 117-122`) plays `SoundEngine.PlaySound(11)` a SECOND time before restoring
/// `_ownerState` — so `KeyboardTail::WorldImport` plays two 11s.
/// A08-0213 — whether the virtual keyboard's Inventory-Back cancels:
/// `Main.GetInputText`'s Ctrl-without-Alt branch (`Main.cs:20309-20328`)
/// skips the key loop, so `inputTextEscape` stays false and `WritingText`
/// clears the scanned keyboard keys (`PlayerInput.cs:1516-1519`); only the
/// mouse half (`key_mouse`, `event == None`) keeps `MouseKeys`
/// (`PlayerInput.cs:1520-1521`) and still backs out.
fn keyboard_back_cancels(back: bool, mouse_path: bool, ctrl_only: bool) -> bool {
    back && (mouse_path || !ctrl_only)
}

fn front_keyboard_cancel(app: &mut App) {
    let world_import = matches!(
        app.front.as_ref(),
        Some(FrontScreen::Keyboard(session)) if session.tail == KeyboardTail::WorldImport
    );
    app.keyboard_cancel();
    if world_import {
        app.audio.play_menu("Menu_Close"); // `UIWorkshopImportWorldListItem.cs:119`
    }
}

// The flat-table screens' element identities (`front_hit`). `UserInterface.
// HandleClick` (`UserInterface.cs:247-255`) fires a click only when the pressed
// element's `ContainsPoint` is true on release; one shared id per screen would
// let a press on A released over B activate B, so every control gets its own.
/// `UIWorldGenDebug`'s search box and cancel cross (`UIWorldGenDebug.cs:1026-
/// 1042`, `UIWrappedSearchBar.cs:136-151`) — the two `OnLeftClick` targets.
const WGD_SEARCH_BOX: u32 = 5000;
const WGD_SEARCH_CANCEL: u32 = 5001;
/// `UIWorldGenDebug`'s `GenPassElement` rows and their snapshot buttons
/// (`UIWorldGenDebug.cs:472-553`, A08-0020): id = base + the row's index in
/// `pass_rows` (`GenPassElement.Index`, `:239`).
const WGD_ROW_BASE: u32 = 5100;
const WGD_SNAPSHOT_BASE: u32 = 5300;
const RP_BACK_ID: u32 = 4002;
const RP_OPEN_FOLDER_ID: u32 = 4003;
const RP_ROW_BASE: u32 = 10000;
const WCA_BASE: u32 = 4300;
const WCA_OPTION_BASE: u32 = 4310;
const WCA_SECRET_SEEDS: u32 = 4330;
const SECRET_SEEDS_APPLY: u32 = 4400;
const SECRET_SEEDS_ROW_BASE: u32 = 4410;

/// `ui::resource_packs::Click` -> the front-element id (`front_hit`).
fn resource_pack_click_id(click: ui::resource_packs::Click) -> Option<u32> {
    use ui::resource_packs::Click;
    Some(match click {
        Click::None => return None,
        Click::Back => RP_BACK_ID,
        Click::OpenFolder => RP_OPEN_FOLDER_ID,
        // One id per store row and action (`UIResourcePack`'s toggle/info/
        // order buttons, `UIResourcePackSelectionMenu.cs:68-119`/`:176-261`).
        Click::Enable(i) | Click::Disable(i) => RP_ROW_BASE + i as u32 * 4,
        Click::Info(i) => RP_ROW_BASE + i as u32 * 4 + 1,
        Click::OrderUp(i) => RP_ROW_BASE + i as u32 * 4 + 2,
        Click::OrderDown(i) => RP_ROW_BASE + i as u32 * 4 + 3,
    })
}

/// `ui::world_creation_advanced::Click` -> the front-element id (`front_hit`).
fn world_creation_advanced_click_id(click: ui::world_creation_advanced::Click) -> Option<u32> {
    use ui::world_creation_advanced::Click;
    Some(match click {
        Click::None => return None,
        Click::Apply => WCA_BASE,
        Click::Randomize => WCA_BASE + 1,
        Click::Seed => WCA_BASE + 2,
        Click::Option(i) => WCA_OPTION_BASE + i as u32,
        Click::SecretSeeds => WCA_SECRET_SEEDS,
    })
}

/// Whether the pointer sits on an attached `UIScrollbar`'s handle
/// (`UIScrollbar.cs:113-120`'s `handleRectangle.Contains(new Point((int)mouse.X,
/// (int)mouse.Y))`) — the hover identity `front_hit` feeds so the DrawSelf 12
/// fires (B2). `ui::in_rect` truncates both rect and point like XNA.
fn scrollbar_handle_hovered(
    bar: [f32; 4],
    view_h: f32,
    content_h: f32,
    scroll: f32,
    mouse: Vec2,
) -> bool {
    crate::ui::in_rect(
        mouse,
        ui::panel::scrollbar_handle_at(bar, view_h, content_h, scroll),
    )
}

impl App {
    /// The live list screen's `(card count, header text)` — `UICharacterSelect`'s
    /// `_playerList` or `UIWorldSelect`'s `_worldList`; `None` when the live
    /// front screen has no `UIList`.
    fn front_list(&self) -> Option<(usize, String)> {
        let front = self.front.as_ref()?;
        match front {
            FrontScreen::CharSelect => Some((self.players.len(), front.header())),
            FrontScreen::WorldSelect => Some((self.worlds.len(), front.header())),
            _ => None,
        }
    }

    /// `Main.OpenReportsMenu` (`Main.cs:53796-53807`): the reporters'
    /// merged log (`Main.IssueReporter` + the Steam Workshop reporter
    /// when live — the port's `Workshop == null` arm passes only the
    /// general log), the current front/menu state parked as the Back
    /// target, `menuMode = 888` + `SetState(state)`. `BuildPage`'s
    /// `uIElement4.Append(uIList)` (`UIReportsPage.cs:117`) lays the list out
    /// before `SetScrollbar` (`:124`) feeds `SetView(view, content)`, so
    /// `GoToBottom` (`:125`) lands `ViewPosition` at `content - view` (clamped
    /// at 0 by the setter, `UIScrollbar.cs:45`): the page opens at the bottom
    /// of the detached-layout content (the later attach re-wrap, `:190-208`,
    /// only clamps the value). A08-0053.
    pub(crate) fn open_reports(&mut self) {
        let back_front = self.front.clone();
        let back_page = self.menu.as_ref().map(|m| m.page);
        let reports = ui::reports::merged_reports(self.issue_reporter.get_reports(), None);
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let container = ui::reports::container_rect(screen);
        let panel = ui::reports::panel_rect(&container);
        let log = ui::reports::log_rect(&panel);
        let rows: Vec<&ui::reports::Report> = reports.iter().collect();
        let (attached, _, detached_content) =
            ui::reports::log_content_latched(&log, &rows, &self.lookups, false);
        // `GoToBottom` (`UIReportsPage.cs:125`) on the `SetScrollbar` view/max
        // of the detached layout (`UIList.cs:132-138`, `UIScrollbar.cs:51-54`).
        let scroll = ui::reports::go_to_bottom(log[3], detached_content);
        self.enter_front(FrontScreen::Reports(Box::new(ReportsState {
            reports,
            scroll,
            back_front,
            back_page,
            back_faded: false,
            ever_attached: attached,
        })));
    }

    /// The secret-seeds list's wheel (`UIList.ScrollWheel` through the
    /// attach-on-overflow scrollbar, `Recalculate` `:343-361`). The attached
    /// `UIScrollbar` is a sibling of `_worldList` (`:358-360`) with no
    /// `ScrollWheel` override (`UIScrollbar.cs`): `UIElement.ScrollWheel`
    /// (`UIElement.cs:542-551`) bubbles to `_containerPanel`, so a notch over
    /// the bar never reaches the list — only the list's own rect scrolls.
    pub(crate) fn secret_seeds_wheel(&mut self, delta: i32) -> bool {
        if !matches!(self.front, Some(FrontScreen::SecretSeedsList(_))) {
            return false;
        }
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        let Some(FrontScreen::SecretSeedsList(state)) = self.front.as_mut() else {
            return false;
        };
        let rows = ui::secret_seeds_list::interface_rows_with_tracker(
            &state.draft,
            &state.tracked,
        )
        .len();
        let root = ui::secret_seeds_list::root_rect(screen);
        let panel = ui::secret_seeds_list::panel_rect(&root);
        let inner = ui::secret_seeds_list::list_container_inner(&panel);
        let content = ui::secret_seeds_list::content_height(rows);
        let attached = content > inner[3];
        let list = ui::secret_seeds_list::list_rect(&inner, attached);
        if crate::ui::in_rect(mouse, list) {
            state.scroll = ui::char_select::scroll_wheel(state.scroll, delta, inner[3], content);
        }
        true
    }

    /// `IssueReportsIndicator.AttemptLettingPlayerKnow`
    /// (`IssueReportsIndicator.cs:20-25`) — the producer-side notify: the
    /// show latch + the `DD2_ExplosiveTrapExplode` cue. The C#'s callers are
    /// the resource-pack music failure (`LegacyAudioSystem.cs:118`) and the
    /// Steam reporter's notify event (`WorkshopSocialModule.cs:42-46`);
    /// neither pipeline exists in the port, so this seam is reached only by
    /// a future producer (or a test) — the indicator stays hidden exactly
    /// as vanilla on a pack-free, no-Steam install.
    pub(crate) fn issue_report_notify(&mut self) {
        self.issue_indicator.attempt_letting_player_know();
        self.audio.play_issue_report_notify();
    }

    /// The indicator's click (`IssueReportsIndicator.Draw`, `:64-68`):
    /// `OpenUI` (`:33-37` — `Main.OpenReportsMenu`) + `Hide` (`:27-31`).
    /// The C# reads `Main.mouseLeft` (the HELD flag) inside the hover every
    /// Draw frame; this is the press-edge trigger (plus the per-frame
    /// [`Self::issue_indicator_held_click`] for the held case, c1189/c1190).
    /// The draw site is `DrawMenu`'s tail (`Main.cs:53272`), which covers
    /// BOTH the legacy pages and the 888 front screens (`MenuUI.Draw` at
    /// `:51063` precedes it). Returns whether the click landed.
    pub(crate) fn issue_indicator_click(&mut self) -> bool {
        if (self.menu.is_none() && self.front.is_none())
            || self.issue_indicator.display_up_percent == 0.0
        {
            return false;
        }
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let center = ui::reports::indicator_center(screen, self.issue_indicator.display_up_percent);
        let Some(sheet) = self.lookups.ui_issue_button else {
            return false;
        };
        let size = Vec2::new(sheet.width as f32, sheet.height as f32);
        if !ui::reports::indicator_hit(center, size, self.front_pointer()) {
            return false;
        }
        self.open_reports();
        self.issue_indicator.hide();
        true
    }

    /// The per-frame held-left trigger (`IssueReportsIndicator.Draw`,
    /// `:60-70`): the C# tests `if (Main.mouseLeft)` inside the hover every
    /// drawn frame, so a press held elsewhere dragged onto the button — or
    /// the button sliding under a held cursor — opens the reports page.
    /// Called after each frame's draw (`loop.rs` RedrawRequested).
    pub(crate) fn issue_indicator_held_click(&mut self) -> bool {
        if !self.mouse_down {
            return false;
        }
        self.issue_indicator_click()
    }

    /// `UIReportsPage`'s wheel (`UIList.ScrollWheel` through
    /// `UserInterface.Update`'s arm): the log's scrollbar owns the notch
    /// while the page is live; the accumulator is consumed whatever the
    /// hit (`:222`). The scroll lives on the screen payload, not
    /// `front_scroll` (the reports list's `SetView` is the log height).
    pub(crate) fn reports_wheel(&mut self, delta: i32) -> bool {
        if !matches!(self.front, Some(FrontScreen::Reports(_))) {
            return false;
        }
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        let container = ui::reports::container_rect(screen);
        let panel = ui::reports::panel_rect(&container);
        let log = ui::reports::log_rect(&panel);
        // The content height needs the wrapped line counts — the shared
        // renderer-free `log_content` runs the same two-pass `Recalculate`
        // (the detached list decides the attach; the attached list re-wraps
        // 15 px narrower) as the draw.
        let Some(FrontScreen::Reports(state)) = self.front.as_mut() else {
            return false;
        };
        let rows: Vec<&ui::reports::Report> = state.reports.iter().collect();
        let (attached, content, _) = ui::reports::log_content_latched(
            &log,
            &rows,
            &self.lookups,
            state.ever_attached,
        );
        if attached {
            state.ever_attached = true;
        }
        if ui::reports::wheel_target_latched(
            screen,
            mouse,
            log[3],
            content,
            state.ever_attached,
        ) {
            state.scroll = ui::char_select::scroll_wheel(state.scroll, delta, log[3], content);
        }
        true
    }

    /// The two list screens' live layout: `Recalculate`'s result plus the
    /// `UIScrollbar.ViewPosition` the wheel and the bar write, clamped by
    /// `SetView` (`UIScrollbar.cs:72-78`). The hit-test, the click table and the
    /// draw all build the screen through this, so a scrolled row, its
    /// clickable rect and its pixels stay one rect (Review Focus 2).
    ///
    /// a11-cs-02-5: `scroll` stays the live value (the draw's own path), while
    /// `drawn_scroll` carries the offset the LAST draw used — the C# lifts the
    /// rows only in `UIList.DrawSelf` (`:179-186`), after
    /// `UserInterface.Update`'s hit-test (`:206`), so the input side resolves
    /// its rects from the snapshot.
    pub(crate) fn select_layout(
        &self,
        screen: Vec2,
        header: &str,
        cards: usize,
    ) -> ui::char_select::Layout {
        ui::char_select::resolved_layout(screen, self.front_header_w(header), cards)
            .with_scroll(self.front_scroll, cards)
            .with_drawn_scroll(self.front_scroll_drawn, cards)
    }

    /// A08-0294 — `UIList.DrawSelf` runs `Recalculate` -> `UpdateScrollbar` ->
    /// `UIScrollbar.SetView` (`UIList.cs:103-106,130-137,179-186`;
    /// `UIScrollbar.cs:72-78`) every draw, which persists the clamped
    /// `_viewPosition`. `App.front_scroll` is that persistent field for the
    /// two select lists, so pin it against the current card count and screen
    /// size: a Delete or a taller window must not leave a stale deep offset
    /// that resurfaces when the list grows again. Other front screens return
    /// untouched (`front_scroll` doubles as the worldgen-debug pass-list scroll).
    pub(crate) fn clamp_front_scroll(&mut self) {
        let cards = match self.front.as_ref() {
            Some(FrontScreen::CharSelect) => self.players.len(),
            Some(FrontScreen::WorldSelect) => self.worlds.len(),
            _ => return,
        };
        let (sw, sh) = self.front_screen_size();
        self.front_scroll = ui::char_select::clamp_persisted_scroll(
            self.front_scroll,
            Vec2::new(sw, sh),
            cards,
        );
    }

    /// `UIList.ScrollWheel` (`UIList.cs:107-114`) for the live list screen:
    /// `UserInterface.Update` hands the wheel to the element under the pointer
    /// (`:219-221`) and zeroes the accumulator whatever the hit (`:222`), so the
    /// return value is "a list screen was live" — the hotbar arm must not also
    /// consume the notch. `_scrollbar.ViewPosition -= evt.ScrollWheelValue`
    /// (`:112`), clamped by `SetView` (`UIScrollbar.cs:75`).
    pub(crate) fn front_wheel(&mut self, delta: i32) -> bool {
        // The pack screens carry their own list scrolls (the selection
        // screen's two lists, the info screen's description list) — the
        // single-list `front_list` path below does not cover them.
        if self.front_pack_wheel(delta) {
            return true;
        }
        // The `UIWorldGenDebug` pass-list overlay scrolls its own list while
        // active (W4-f23 closeout item 1) — the `GenPassList`'s `UIList.
        // ScrollWheel` (`UIList.cs:107-114`), clamped by `SetView`.
        if self.worldgen_debug_open {
            if let Some(feed) = self.worldgen_debug_feed() {
                let (sw, sh) = self.front_screen_size();
                let l = ui::worldgen_debug::layout(Vec2::new(sw, sh));
                // c1192/c1193/c1194: the drawn list is `pass_rows(feed)` (one
                // row per `Controller.Passes` entry, `UIWorldGenDebug.cs:1055-
                // 1065`), not the executed steps (port-only + split steps);
                // c23651/c23652: `UpdateFilter` (`:1379-1410`) narrows it to the
                // `MatchesSearch` rows.
                let content_h = ui::worldgen_debug::content_height(
                    ui::worldgen_debug::visible_row_count(
                        &feed,
                        &self.worldgen_debug_search,
                    ),
                );
                let mouse = self.front_pointer();
                // The scrollbar is a later sibling of `GenPassList`
                // (`:1074-1075`), so a notch over it never reaches the list.
                if ui::in_rect(mouse, l.list) && !ui::in_rect(mouse, l.scrollbar) {
                    self.front_scroll = ui::char_select::scroll_wheel(
                        self.front_scroll,
                        delta,
                        l.list[3],
                        content_h,
                    );
                }
                return true;
            }
        }
        // W4-f37 — the character creator's hair tab is a `UIList` with its
        // own `UIScrollbar` (`MakeHairstylesMenu`, `UICharacterCreation.cs:
        // 254-304`, list `:267-273`, bar `:274-282`); the wheel
        // over the list/bar scrolls it (`UIList.ScrollWheel`,
        // `UIList.cs:107-114`) before the select-screen fallback below.
        // (Screen/mouse reads first: `state` borrows `self.front` mutably.)
        let (sw, sh) = self.front_screen_size();
        let mouse = self.front_pointer();
        if let Some(FrontScreen::CharCreation(state)) = self.front.as_mut() {
            let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
            if ui::char_creation::hair_wheel(state, &l, mouse, delta) {
                return true;
            }
        }
        let Some((cards, header)) = self.front_list() else {
            return false;
        };
        let (sw, sh) = self.front_screen_size();
        let l = self.select_layout(Vec2::new(sw, sh), &header, cards);
        // The `UIList`'s inner list answers `ContainsPoint` with `true`
        // (`UIList.cs:16-19`), so the whole list rect scrolls. The attached
        // scrollbar is a sibling with no `ScrollWheel` override, so a notch
        // over the bar never scrolls the list (B5/F3/B1).
        if ui::char_select::wheel_target(&l, cards, self.front_pointer()) {
            self.front_scroll = ui::char_select::scroll_wheel(
                l.scroll,
                delta,
                l.list[3],
                ui::char_select::list_content_height(cards),
            );
        }
        true
    }

    /// `UIList.ScrollWheel` for the pack screens' own lists — the selection
    /// screen's two `UIList`s (`UIResourcePackSelectionMenu.cs:335-353`) and
    /// the info screen's description list (`UIResourcePackInfoMenu.cs:119-130`).
    /// Returns whether a pack screen was live (the wheel is consumed).
    fn front_pack_wheel(&mut self, delta: i32) -> bool {
        if self.front_workshop_wheel(delta) {
            return true;
        }
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        let header_w = self.front_header_w(&crate::lang::text("UI.ResourcePacks"));
        let info = match self.front.as_ref() {
            Some(FrontScreen::ResourcePackInfo(state)) => state.pack.as_ref().map(|pack| {
                let l = self.pack_info_layout(screen, pack);
                let desc_h = self.pack_info_desc_height(pack, l.list[2]);
                (l, desc_h)
            }),
            _ => None,
        };
        match self.front.as_mut() {
            Some(FrontScreen::ResourcePackSelection(state)) => {
                let l = ui::resource_packs::layout(screen, header_w);
                let avail_h = ui::workshop_kit::pack_content_height(state.available().len());
                let en_h = ui::workshop_kit::pack_content_height(state.enabled().len());
                // The wheel goes to the list under the pointer (the inner
                // list's ContainsPoint is true, `UIList.cs:16-19`). The
                // attached bar is a SIBLING with no `ScrollWheel` override
                // (`UIScrollbar.cs:9-150`), so a notch over the bar bubbles to
                // the panel and never scrolls the list (B1).
                if crate::ui::in_rect(mouse, l.available_list) {
                    state.available_scroll = ui::char_select::scroll_wheel(
                        state.available_scroll, delta, l.available_list[3], avail_h,
                    );
                } else if crate::ui::in_rect(mouse, l.enabled_list) {
                    state.enabled_scroll = ui::char_select::scroll_wheel(
                        state.enabled_scroll, delta, l.enabled_list[3], en_h,
                    );
                }
                true
            }
            Some(FrontScreen::ResourcePackInfo(state)) => {
                // The description height needs the renderer for the wrap
                // measure; the wheel only needs the list rect + the content
                // height. The renderer-free measure uses the font when present.
                let Some((l, desc_h)) = info else { return true };
                if ui::resource_pack_info::wheel_target(&l, mouse) {
                    state.scroll = ui::char_select::scroll_wheel(
                        state.scroll, delta, l.container[3], desc_h,
                    );
                }
                true
            }
            _ => false,
        }
    }

    /// The info screen's resolved layout without a renderer borrow — the
    /// wrap measure rides the font directly (the draw's `resolved_layout`
    /// twin for the scroll paths).
    fn pack_info_layout(
        &self,
        screen: Vec2,
        pack: &crate::resource_pack::ResourcePack,
    ) -> ui::resource_pack_info::Layout {
        // The detached layout first, then the attach branch on the measured
        // height (the same two-pass `resolved_layout` does with a renderer).
        let back_label_w = self.front_header_w(&crate::lang::text("UI.Back"));
        let detached =
            ui::resource_pack_info::layout_with_back_label(screen, 0.0, back_label_w);
        let desc_h = self.pack_info_desc_height(pack, detached.list[2]);
        let l = ui::resource_pack_info::layout_with_back_label(screen, desc_h, back_label_w);
        if l.attached {
            let desc_h2 = self.pack_info_desc_height(pack, l.list[2]);
            return ui::resource_pack_info::layout_with_back_label(screen, desc_h2, back_label_w);
        }
        l
    }

    /// The wrapped description's content height over the font metrics (the
    /// renderer-free twin of `resource_pack_info::description_height`).
    fn pack_info_desc_height(
        &self,
        pack: &crate::resource_pack::ResourcePack,
        list_w: f32,
    ) -> f32 {
        ui::resource_pack_info::description_height(&self.lookups, pack, list_w)
    }

    /// `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`): a press on the
    /// attached bar grabs the handle (`:134-135`, `_dragYOffset = mouse.Y -
    /// handle.Y`) or jumps the track (`:137-141`). Returns whether the bar took
    /// the press — the same press must not also reach a card button, exactly as
    /// the C#'s `evt.Target == this` keeps it on the bar.
    pub(crate) fn front_scrollbar_press(&mut self) -> bool {
        // `UIWorldGenDebug`'s attached bar (`UIWorldGenDebug.cs:1066-1075`,
        // `UIScrollbar.LeftMouseDown` `:126-143`): grab the handle or jump the
        // track over the pass list's own layout.
        if self.worldgen_debug_open {
            if let Some(feed) = self.worldgen_debug_feed() {
                let (sw, sh) = self.front_screen_size();
                let l = ui::worldgen_debug::layout(Vec2::new(sw, sh));
                let mouse = self.front_pointer();
                let content = ui::worldgen_debug::content_height(
                    ui::worldgen_debug::visible_row_count(
                        &feed,
                        &self.worldgen_debug_search,
                    ),
                );
                if crate::ui::in_rect(mouse, l.scrollbar) {
                    let handle = ui::panel::scrollbar_handle_at(
                        l.scrollbar, l.list[3], content, self.front_scroll,
                    );
                    if crate::ui::in_rect(mouse, handle) {
                        self.front_scroll_drag = Some(mouse.y - handle[1]);
                    } else {
                        self.front_scroll = ui::panel::scrollbar_jump_value(
                            l.scrollbar, l.list[3], content, handle[3], mouse.y,
                        );
                        self.front_scroll_drag = None;
                    }
                    return true;
                }
            }
        }
        if self.front_workshop_scrollbar_press() {
            return true;
        }
        if self.front_pack_scrollbar_press() {
            return true;
        }
        if self.front_reports_scrollbar_press() {
            return true;
        }
        if self.front_secret_seeds_scrollbar_press() {
            return true;
        }
        let Some((cards, header)) = self.front_list() else {
            return false;
        };
        let (sw, sh) = self.front_screen_size();
        let l = self.select_layout(Vec2::new(sw, sh), &header, cards);
        let Some((scroll, drag)) = ui::char_select::scrollbar_press(&l, cards, self.front_pointer())
        else {
            return false;
        };
        self.front_scroll = scroll;
        self.front_scroll_drag = drag;
        true
    }

    /// `UIScrollbar.LeftMouseDown` for the pack screens' bars — the selection
    /// screen's two (`UIResourcePackSelectionMenu.cs:379-386`/`:412-418`) and
    /// the info screen's attached one (`UIResourcePackInfoMenu.cs:131-136`).
    /// The drag latch records which list it belongs to
    /// (`front_scroll_drag_enabled`).
    fn front_pack_scrollbar_press(&mut self) -> bool {
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        // The bar press maths (`UIScrollbar.cs:126-143`) over one bar rect:
        // the handle grab keeps the pointer offset, the track press jumps.
        let bar_press = |bar: [f32; 4], view_h: f32, content_h: f32, scroll: f32|
            -> Option<(f32, Option<f32>)> {
            if !crate::ui::in_rect(mouse, bar) {
                return None;
            }
            let handle = ui::panel::scrollbar_handle_at(bar, view_h, content_h, scroll);
            if crate::ui::in_rect(mouse, handle) {
                Some((scroll, Some(mouse.y - handle[1])))
            } else {
                Some((
                    ui::panel::scrollbar_jump_value(bar, view_h, content_h, handle[3], mouse.y),
                    None,
                ))
            }
        };
        let header_w = self.front_header_w(&crate::lang::text("UI.ResourcePacks"));
        let info = match self.front.as_ref() {
            Some(FrontScreen::ResourcePackInfo(state)) => state.pack.as_ref().map(|pack| {
                let l = self.pack_info_layout(screen, pack);
                let desc_h = self.pack_info_desc_height(pack, l.list[2]);
                (l, desc_h)
            }),
            _ => None,
        };
        match self.front.as_mut() {
            Some(FrontScreen::ResourcePackSelection(state)) => {
                let l = ui::resource_packs::layout(screen, header_w);
                let avail_h = ui::workshop_kit::pack_content_height(state.available().len());
                let en_h = ui::workshop_kit::pack_content_height(state.enabled().len());
                if let Some((scroll, drag)) =
                    bar_press(l.available_bar, l.available_list[3], avail_h, state.available_scroll)
                {
                    state.available_scroll = scroll;
                    self.front_scroll_drag = drag;
                    self.front_scroll_drag_enabled = false;
                    return true;
                }
                if let Some((scroll, drag)) =
                    bar_press(l.enabled_bar, l.enabled_list[3], en_h, state.enabled_scroll)
                {
                    state.enabled_scroll = scroll;
                    self.front_scroll_drag = drag;
                    self.front_scroll_drag_enabled = true;
                    return true;
                }
                false
            }
            Some(FrontScreen::ResourcePackInfo(state)) => {
                let Some((l, desc_h)) = info else { return false };
                if !l.attached {
                    return false;
                }
                if let Some((scroll, drag)) =
                    bar_press(l.scrollbar, l.container[3], desc_h, state.scroll)
                {
                    state.scroll = scroll;
                    self.front_scroll_drag = drag;
                    self.front_scroll_drag_enabled = false;
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    /// The drag frame (`UIScrollbar.DrawSelf`'s `_isDragging` arm,
    /// `UIScrollbar.cs:109-112`): the position follows the pointer with the
    /// latched grab offset while the button is held.
    pub(crate) fn front_scrollbar_drag(&mut self) {
        let Some(offset) = self.front_scroll_drag else {
            return;
        };
        if self.worldgen_debug_open {
            if let Some(feed) = self.worldgen_debug_feed() {
                let (sw, sh) = self.front_screen_size();
                let l = ui::worldgen_debug::layout(Vec2::new(sw, sh));
                let content = ui::worldgen_debug::content_height(
                    ui::worldgen_debug::visible_row_count(
                        &feed,
                        &self.worldgen_debug_search,
                    ),
                );
                self.front_scroll = ui::panel::scrollbar_drag_value(
                    l.scrollbar,
                    l.list[3],
                    content,
                    offset,
                    self.front_pointer().y,
                );
                return;
            }
        }
        if self.front_workshop_scrollbar_drag(offset) {
            return;
        }
        if self.front_pack_scrollbar_drag(offset) {
            return;
        }
        if self.front_reports_scrollbar_drag(offset) {
            return;
        }
        if self.front_secret_seeds_scrollbar_drag(offset) {
            return;
        }
        let Some((cards, header)) = self.front_list() else {
            return;
        };
        let (sw, sh) = self.front_screen_size();
        let l = self.select_layout(Vec2::new(sw, sh), &header, cards);
        self.front_scroll = ui::char_select::scrollbar_drag(&l, cards, offset, self.front_pointer().y);
    }

    /// The drag frame for the pack screens' latched bar
    /// (`UIScrollbar.DrawSelf`'s `_isDragging` arm, `:109-112`).
    fn front_pack_scrollbar_drag(&mut self, offset: f32) -> bool {
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse_y = self.front_pointer().y;
        let enabled = self.front_scroll_drag_enabled;
        let header_w = self.front_header_w(&crate::lang::text("UI.ResourcePacks"));
        let info = match self.front.as_ref() {
            Some(FrontScreen::ResourcePackInfo(state)) => state.pack.as_ref().map(|pack| {
                let l = self.pack_info_layout(screen, pack);
                let desc_h = self.pack_info_desc_height(pack, l.list[2]);
                (l, desc_h)
            }),
            _ => None,
        };
        match self.front.as_mut() {
            Some(FrontScreen::ResourcePackSelection(state)) => {
                let l = ui::resource_packs::layout(screen, header_w);
                let (bar, view_h, content_h) = if enabled {
                    (l.enabled_bar, l.enabled_list[3],
                     ui::workshop_kit::pack_content_height(state.enabled().len()))
                } else {
                    (l.available_bar, l.available_list[3],
                     ui::workshop_kit::pack_content_height(state.available().len()))
                };
                let value = ui::panel::scrollbar_drag_value(bar, view_h, content_h, offset, mouse_y);
                if enabled {
                    state.enabled_scroll = value;
                } else {
                    state.available_scroll = value;
                }
                true
            }
            Some(FrontScreen::ResourcePackInfo(state)) => {
                let Some((l, desc_h)) = info else { return false };
                if !l.attached {
                    return false;
                }
                state.scroll =
                    ui::panel::scrollbar_drag_value(l.scrollbar, l.container[3], desc_h, offset, mouse_y);
                true
            }
            _ => false,
        }
    }

    /// `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-145`) for
    /// `UIReportsPage`'s attached bar (`UIReportsPage.cs:119-124`): the bar is
    /// appended to the log container on overflow (`Recalculate`, `:200-204`)
    /// and is a sibling of the `UIList`; the press grabs the handle or jumps
    /// the track, and the same press must not reach the Back panel.
    fn front_reports_scrollbar_press(&mut self) -> bool {
        if !matches!(self.front, Some(FrontScreen::Reports(_))) {
            return false;
        }
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        let container = ui::reports::container_rect(screen);
        let panel = ui::reports::panel_rect(&container);
        let log = ui::reports::log_rect(&panel);
        let press = {
            let Some(FrontScreen::Reports(state)) = self.front.as_ref() else {
                return false;
            };
            let rows: Vec<&ui::reports::Report> = state.reports.iter().collect();
            let (attached, content, _) = ui::reports::log_content_latched(
                &log,
                &rows,
                &self.lookups,
                state.ever_attached,
            );
            if !attached {
                None
            } else {
                let bar = ui::reports::scrollbar_rect(&log);
                if !crate::ui::in_rect(mouse, bar) {
                    None
                } else {
                    let handle =
                        ui::panel::scrollbar_handle_at(bar, log[3], content, state.scroll);
                    if crate::ui::in_rect(mouse, handle) {
                        // `:134-135` — the grab keeps the pointer's offset in
                        // the handle.
                        Some((state.scroll, Some(mouse.y - handle[1])))
                    } else {
                        // `:137-141` — the track press centres the handle
                        // under the pointer.
                        Some((
                            ui::panel::scrollbar_jump_value(
                                bar, log[3], content, handle[3], mouse.y,
                            ),
                            None,
                        ))
                    }
                }
            }
        };
        let Some((scroll, drag)) = press else {
            return false;
        };
        let Some(FrontScreen::Reports(state)) = self.front.as_mut() else {
            return false;
        };
        state.scroll = scroll;
        self.front_scroll_drag = drag;
        true
    }

    /// The drag frame for `UIReportsPage`'s latched bar
    /// (`UIScrollbar.DrawSelf`'s `_isDragging` arm, `UIScrollbar.cs:109-112`).
    fn front_reports_scrollbar_drag(&mut self, offset: f32) -> bool {
        if !matches!(self.front, Some(FrontScreen::Reports(_))) {
            return false;
        }
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse_y = self.front_pointer().y;
        let container = ui::reports::container_rect(screen);
        let panel = ui::reports::panel_rect(&container);
        let log = ui::reports::log_rect(&panel);
        let Some(FrontScreen::Reports(state)) = self.front.as_mut() else {
            return false;
        };
        let rows: Vec<&ui::reports::Report> = state.reports.iter().collect();
        let (attached, content, _) = ui::reports::log_content_latched(
            &log,
            &rows,
            &self.lookups,
            state.ever_attached,
        );
        if attached {
            state.ever_attached = true;
        }
        if !attached {
            return false;
        }
        state.scroll = ui::panel::scrollbar_drag_value(
            ui::reports::scrollbar_rect(&log),
            log[3],
            content,
            offset,
            mouse_y,
        );
        true
    }

    /// `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-145`) for
    /// `UIWorldCreationAdvancedSecretSeedsList`'s attached bar: `Recalculate`
    /// appends it to `_containerPanel` on overflow (`:358-360`) and
    /// `_worldList`'s `SetScrollbar` feeds it the list's view/content
    /// (`UIList.cs:130-137`).
    fn front_secret_seeds_scrollbar_press(&mut self) -> bool {
        if !matches!(self.front, Some(FrontScreen::SecretSeedsList(_))) {
            return false;
        }
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        let Some(FrontScreen::SecretSeedsList(state)) = self.front.as_mut() else {
            return false;
        };
        let rows = ui::secret_seeds_list::interface_rows_with_tracker(
            &state.draft,
            &state.tracked,
        )
        .len();
        let root = ui::secret_seeds_list::root_rect(screen);
        let panel = ui::secret_seeds_list::panel_rect(&root);
        let inner = ui::secret_seeds_list::list_container_inner(&panel);
        let content = ui::secret_seeds_list::content_height(rows);
        if content <= inner[3] {
            return false;
        }
        let bar = ui::secret_seeds_list::scrollbar_rect(&inner);
        if !crate::ui::in_rect(mouse, bar) {
            return false;
        }
        let handle = ui::panel::scrollbar_handle_at(bar, inner[3], content, state.scroll);
        if crate::ui::in_rect(mouse, handle) {
            self.front_scroll_drag = Some(mouse.y - handle[1]);
        } else {
            state.scroll =
                ui::panel::scrollbar_jump_value(bar, inner[3], content, handle[3], mouse.y);
            self.front_scroll_drag = None;
        }
        true
    }

    /// The drag frame for the secret-seeds list's latched bar
    /// (`UIScrollbar.DrawSelf`'s `_isDragging` arm, `UIScrollbar.cs:109-112`).
    fn front_secret_seeds_scrollbar_drag(&mut self, offset: f32) -> bool {
        if !matches!(self.front, Some(FrontScreen::SecretSeedsList(_))) {
            return false;
        }
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse_y = self.front_pointer().y;
        let Some(FrontScreen::SecretSeedsList(state)) = self.front.as_mut() else {
            return false;
        };
        let rows = ui::secret_seeds_list::interface_rows_with_tracker(
            &state.draft,
            &state.tracked,
        )
        .len();
        let root = ui::secret_seeds_list::root_rect(screen);
        let panel = ui::secret_seeds_list::panel_rect(&root);
        let inner = ui::secret_seeds_list::list_container_inner(&panel);
        let content = ui::secret_seeds_list::content_height(rows);
        if content <= inner[3] {
            return false;
        }
        let bar = ui::secret_seeds_list::scrollbar_rect(&inner);
        state.scroll =
            ui::panel::scrollbar_drag_value(bar, inner[3], content, offset, mouse_y);
        true
    }

    /// `UIList.ScrollWheel` for the workshop list screens' single list
    /// (`UIWorkshopSelectResourcePackToPublish.cs:54-63` and twins) — the
    /// whole list rect scrolls (the inner list's `ContainsPoint` is true,
    /// `UIList.cs:16-19`). The attached bar is a sibling with no
    /// `ScrollWheel` override, so a notch over it never scrolls the list
    /// (B1). A08-0216 — the centred title panel is appended after the
    /// container (`UIWorkshopSelectResourcePackToPublish.cs:64-69`) and wins
    /// `GetElementAt`'s reverse walk over the ~3.6 px overlap strip at the
    /// list top, so that strip does not scroll either. Returns whether a
    /// workshop list screen was live.
    fn front_workshop_wheel(&mut self, delta: i32) -> bool {
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        let lookups = &self.lookups;
        let wheel = |l: &ui::workshop_publish::ListLayout,
                     title_key: &str,
                     rows: usize,
                     row_h: f32,
                     scroll: &mut f32| {
            let title = ui::workshop_publish::title_rect(l, lookups, title_key);
            let content = ui::workshop_publish::content_height(rows, row_h);
            if crate::ui::in_rect(mouse, l.list) && !crate::ui::in_rect(mouse, title) {
                *scroll = ui::char_select::scroll_wheel(*scroll, delta, l.list[3], content);
            }
        };
        match self.front.as_mut() {
            Some(FrontScreen::WorkshopPublishPacks(state)) => {
                let rows = state.rows().len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                wheel(
                    &l,
                    "UI.WorkshopSelectResourcePackToPublishMenuTitle",
                    rows,
                    82.0,
                    &mut state.scroll,
                );
                true
            }
            Some(FrontScreen::WorkshopPublishWorlds(state)) => {
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                wheel(
                    &l,
                    "UI.WorkshopSelectWorldToPublishMenuTitle",
                    rows,
                    82.0,
                    &mut state.scroll,
                );
                true
            }
            Some(FrontScreen::WorkshopImportWorlds(state)) => {
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 96.0);
                wheel(
                    &l,
                    "UI.WorkshopImportWorld",
                    rows,
                    96.0,
                    &mut state.scroll,
                );
                true
            }
            Some(FrontScreen::WorkshopPublishInfo { state, .. }) => {
                let l = ui::workshop_publish_info::form_layout(screen, state.tags.len());
                ui::workshop_publish_info::wheel(&l, state, mouse, delta);
                true
            }
            _ => false,
        }
    }

    /// `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`) for the
    /// workshop list screens' attached bar — the handle grab keeps the
    /// pointer offset, the track press jumps. The drag latch records no
    /// list flag (these screens have one list).
    fn front_workshop_scrollbar_press(&mut self) -> bool {
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        let bar_press = |bar: [f32; 4], view_h: f32, content_h: f32, scroll: f32|
            -> Option<(f32, Option<f32>)> {
            if !crate::ui::in_rect(mouse, bar) {
                return None;
            }
            let handle = ui::panel::scrollbar_handle_at(bar, view_h, content_h, scroll);
            if crate::ui::in_rect(mouse, handle) {
                Some((scroll, Some(mouse.y - handle[1])))
            } else {
                Some((
                    ui::panel::scrollbar_jump_value(bar, view_h, content_h, handle[3], mouse.y),
                    None,
                ))
            }
        };
        match self.front.as_mut() {
            Some(FrontScreen::WorkshopPublishPacks(state)) => {
                let rows = state.rows().len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                if !l.attached {
                    return false;
                }
                let content = ui::workshop_publish::content_height(rows, 82.0);
                if let Some((scroll, drag)) =
                    bar_press(l.scrollbar, l.list[3], content, state.scroll)
                {
                    state.scroll = scroll;
                    self.front_scroll_drag = drag;
                    return true;
                }
                false
            }
            Some(FrontScreen::WorkshopPublishWorlds(state)) => {
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                if !l.attached {
                    return false;
                }
                let content = ui::workshop_publish::content_height(rows, 82.0);
                if let Some((scroll, drag)) =
                    bar_press(l.scrollbar, l.list[3], content, state.scroll)
                {
                    state.scroll = scroll;
                    self.front_scroll_drag = drag;
                    return true;
                }
                false
            }
            Some(FrontScreen::WorkshopImportWorlds(state)) => {
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 96.0);
                if !l.attached {
                    return false;
                }
                let content = ui::workshop_publish::content_height(rows, 96.0);
                if let Some((scroll, drag)) =
                    bar_press(l.scrollbar, l.list[3], content, state.scroll)
                {
                    state.scroll = scroll;
                    self.front_scroll_drag = drag;
                    return true;
                }
                false
            }
            Some(FrontScreen::WorkshopPublishInfo { state, .. }) => {
                // `AWorkshopPublishInfoState.AddUIList` (`:336-348`) attaches
                // its own `UIScrollbar`; `UIScrollbar.LeftMouseDown`
                // (`:126-143`) grabs the handle or jumps the track. K9-6
                // review.
                let l = ui::workshop_publish_info::form_layout(screen, state.tags.len());
                if l.content_height <= l.list[3] {
                    return false;
                }
                if let Some((scroll, drag)) =
                    bar_press(l.scrollbar, l.list[3], l.content_height, state.scroll)
                {
                    state.scroll = scroll;
                    self.front_scroll_drag = drag;
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    /// The drag frame for the workshop list screens' latched bar
    /// (`UIScrollbar.DrawSelf`'s `_isDragging` arm, `:109-112`).
    fn front_workshop_scrollbar_drag(&mut self, offset: f32) -> bool {
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse_y = self.front_pointer().y;
        match self.front.as_mut() {
            Some(FrontScreen::WorkshopPublishPacks(state)) => {
                let rows = state.rows().len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                if !l.attached {
                    return false;
                }
                let content = ui::workshop_publish::content_height(rows, 82.0);
                state.scroll =
                    ui::panel::scrollbar_drag_value(l.scrollbar, l.list[3], content, offset, mouse_y);
                true
            }
            Some(FrontScreen::WorkshopPublishWorlds(state)) => {
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                if !l.attached {
                    return false;
                }
                let content = ui::workshop_publish::content_height(rows, 82.0);
                state.scroll =
                    ui::panel::scrollbar_drag_value(l.scrollbar, l.list[3], content, offset, mouse_y);
                true
            }
            Some(FrontScreen::WorkshopImportWorlds(state)) => {
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 96.0);
                if !l.attached {
                    return false;
                }
                let content = ui::workshop_publish::content_height(rows, 96.0);
                state.scroll =
                    ui::panel::scrollbar_drag_value(l.scrollbar, l.list[3], content, offset, mouse_y);
                true
            }
            Some(FrontScreen::WorkshopPublishInfo { state, .. }) => {
                // The attached form bar's drag (`UIScrollbar.cs:109-112`).
                let l = ui::workshop_publish_info::form_layout(screen, state.tags.len());
                if l.content_height <= l.list[3] {
                    return false;
                }
                state.scroll = ui::panel::scrollbar_drag_value(
                    l.scrollbar,
                    l.list[3],
                    l.content_height,
                    offset,
                    mouse_y,
                );
                true
            }
            _ => false,
        }
    }

    /// The element id under the pointer on the live front screen — the
    /// framework's `GetElementAt` (`UIElement.cs:324-352`), fed to the pointer
    /// machine so its `LastClicked` compares elements and a card's double-click
    /// is recognised (`UICharacterListItem.cs:69-70`). Also feeds the Bug-17
    /// hover edge on the creation screens and the keyboard (W4-g22
    /// DOC-SWEEP). `None` when no front screen is live.
    pub(crate) fn front_hit(&self) -> Option<u32> {
        let front = self.front.as_ref()?;
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        match front {
            FrontScreen::CharSelect => {
                let header = front.header();
                // The scrolled layout (`UIList.cs:181`'s `_innerList.Top`): the
                // rows the draw paints are the rows this hit-test addresses.
                let l = self.select_layout(screen, &header, self.players.len());
                let favorites: Vec<bool> = self.players.iter().map(|p| p.is_favorite).collect();
                ui::char_select::hit_element(&l, &favorites, self.front_pointer())
            }
            FrontScreen::WorldSelect => {
                let header = front.header();
                let l = self.select_layout(screen, &header, self.worlds.len());
                ui::world_select::hit_element_worlds(&l, &self.worlds, self.front_pointer())
            }
            // W4-g22 DOC-SWEEP — the creator's hover-sounding elements
            // (`hover_element`'s census: the DrawSelf-latched buttons +
            // the FadedMouseOver panels + the UIColoredImageButtons). The
            // +1000 base keeps the ids off the select screens' `select_hit`
            // range so a screen switch never reads a stale latch as the
            // same element. The loop's Bug-17 edge plays the 12.
            FrontScreen::CharCreation(state) => {
                let l = ui::char_creation::layout(screen, 0.0);
                // A08-0291 — the Voice play button's corner `UIText` number is
                // a child of the `UIColoredImageButton` (`UICharacterCreation.cs:
                // 492-503`): its hit rect follows the measured text width (the
                // button rect stays the fallback without a renderer).
                let voice_number = self.renderer.as_ref().map(|r| {
                    let number =
                        ui::char_creation::voice_number(state.draft.voice_variant).to_string();
                    let w = ui::text::hud_text_width(r, &self.lookups, &number, 0.85);
                    ui::char_creation::voice_number_rect(l.voice_button, w)
                });
                // W4-f37 — the hair grid's hover must follow the painted rows
                // after a scroll (`UIList.cs:181`), same as the click.
                ui::char_creation::hover_element_scrolled_with_voice(
                    &l,
                    state.category,
                    self.front_pointer(),
                    state.hair_scroll,
                    voice_number,
                )
                .map(|id| id + 1000)
            }
            // W4-g22 DOC-SWEEP — the world creator's hover census (the
            // GroupOptionButton/plate DrawSelf latches + FadedMouseOver).
            // The +2000 base keeps the ids off both other screens' ranges.
            FrontScreen::WorldCreation(_) => {
                let l = ui::world_creation::layout(screen, 0.0);
                ui::world_creation::hover_element(&l, self.front_pointer()).map(|id| id + 2000)
            }
            // W4-g22 DOC-SWEEP / c1255 — the keyboard's pointer hit ids:
            // every key is a real `UIElement` child with its `OnLeftClick`
            // (`UIVirtualKeyboard.cs:251-252`), so the production
            // `front_hit`/`front_press` path can click it. The hover SOUND
            // census stays Submit/Cancel only (`front_hit_sounds`). The
            // +3000 base keeps the ids separate.
            FrontScreen::Keyboard(session) => {
                let l = ui::keyboard::layout_with_widths(
                    screen,
                    self.vk_grid,
                    session.request.context,
                    false, // `PlayerInput.UsingGamepad` — no gamepad input in the port
                    ui::npc_chat::panel_lines(&self.lookups, self.chat_display_text()).len(),
                    ui::text::death_font_width(&self.lookups, &session.state.text)
                        .unwrap_or(0.0),
                    ui::text::death_font_width(&self.lookups, &session.request.label).unwrap_or(0.0),
                );
                let can_restore = session.request.context.editing_sign()
                    && !self.sign_cancel_cache.is_empty();
                ui::keyboard::hit_element(
                    &l,
                    self.vk_grid,
                    self.front_pointer(),
                    session.request.context,
                    can_restore,
                )
                .map(|id| id + 3000)
            }
            FrontScreen::WorkshopPublishPacks(state) => {
                // The publish rows' double-click identity
                // (`UIWorkshopPublishResourcePackListItem.cs:56/:82`).
                let rows = state.rows().len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                let mouse = self.front_pointer();
                // The attached bar's handle is its own hover identity
                // (`UIScrollbar.cs:113-120`, B2).
                let content = ui::workshop_publish::content_height(rows, 82.0);
                if l.attached
                    && content > l.list[3]
                    && scrollbar_handle_hovered(
                        l.scrollbar, l.list[3], content, state.scroll, mouse,
                    )
                {
                    return Some(ui::select_hit::SCROLLBAR);
                }
                ui::workshop_publish::hit_element(
                    &l,
                    &self.lookups,
                    "UI.WorkshopSelectResourcePackToPublishMenuTitle",
                    rows,
                    82.0,
                    state.scroll,
                    |rr, i| ui::workshop_publish::pack_action_rect(&self.lookups, rr, i),
                    |rr, i| ui::workshop_publish::pack_icon_rect(&self.lookups, rr, i),
                    mouse,
                )
            }
            FrontScreen::WorkshopPublishWorlds(state) => {
                // The world publish rows' double-click identity
                // (`UIWorkshopPublishWorldListItem.cs:35/:42`).
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 82.0);
                let mouse = self.front_pointer();
                let content = ui::workshop_publish::content_height(rows, 82.0);
                if l.attached
                    && content > l.list[3]
                    && scrollbar_handle_hovered(
                        l.scrollbar, l.list[3], content, state.scroll, mouse,
                    )
                {
                    return Some(ui::select_hit::SCROLLBAR);
                }
                ui::workshop_publish::hit_element(
                    &l,
                    &self.lookups,
                    "UI.WorkshopSelectWorldToPublishMenuTitle",
                    rows,
                    82.0,
                    state.scroll,
                    |rr, i| ui::workshop_publish::world_action_rect(&self.lookups, rr, i),
                    |rr, i| ui::workshop_publish::world_icon_rect(&self.lookups, rr, i),
                    mouse,
                )
            }
            FrontScreen::WorkshopImportWorlds(state) => {
                // The import rows' double-click identity
                // (`UIWorkshopImportWorldListItem.cs:39/:46`).
                let rows = state.worlds.len();
                let l = ui::workshop_publish::list_layout(screen, rows, 96.0);
                let mouse = self.front_pointer();
                let content = ui::workshop_publish::content_height(rows, 96.0);
                if l.attached
                    && content > l.list[3]
                    && scrollbar_handle_hovered(
                        l.scrollbar, l.list[3], content, state.scroll, mouse,
                    )
                {
                    return Some(ui::select_hit::SCROLLBAR);
                }
                ui::workshop_publish::hit_element(
                    &l,
                    &self.lookups,
                    "UI.WorkshopImportWorld",
                    rows,
                    96.0,
                    state.scroll,
                    |rr, i| ui::workshop_publish::import_action_rect(&self.lookups, rr, i),
                    |rr, i| ui::workshop_publish::import_icon_rect(&self.lookups, rr, i),
                    mouse,
                )
            }
            FrontScreen::WorkshopHub(_) => {
                // The hub's hover identity. Back/Logs are `FadedMouseOver`
                // (sound 12); the four grid buttons only recolour
                // (`SetColorsToHovered`, `:315-320`), so `front_hit_sounds`
                // filters those ids out (F2).
                let title = crate::lang::text("UI.WorkshopHub");
                let title_w = self.front_header_w(&title);
                let sep_h = self.lookups.ui_separator.map_or(2.0, |s| s.height as f32);
                let l = ui::workshop_hub::layout(screen, title_w, sep_h);
                ui::workshop_hub::hit_element(&l, self.front_pointer())
            }
            FrontScreen::WorkshopPublishInfo { state, .. } => {
                // Every form element is a `GroupOptionButton`/faded panel:
                // its mouse-over plays 12 (`GroupOptionButton.cs:212-221`,
                // `FadedMouseOver` `:610-615`). Identify by the same hit
                // table the click uses; None off every element.
                let l = ui::workshop_publish_info::form_layout(screen, state.tags.len());
                ui::workshop_publish_info::hit_id(
                    &l,
                    state.tags.len(),
                    state.scroll,
                    self.front_pointer(),
                )
            }
            // L2-6 — the six screens the W4-g22 hover census skipped. Their
            // interactive elements are `UITextPanel`s with `FadedMouseOver`
            // (`UIReportsPage.cs:213-217`, `UIResourcePackInfoMenu.cs:
            // 175-179`, `UIResourcePackSelectionMenu.cs:490-495`,
            // `UIWorldCreationAdvanced.cs:483-487`, `...SecretSeedsList.cs:
            // 393-406`) or `GroupOptionButton`s (`GroupOptionButton.cs:
            // 212-223`), so every click-table hit is a sounding element.
            FrontScreen::Reports(state) => {
                let mouse = self.front_pointer();
                // The log's attached bar handle is its own hover identity
                // (`UIScrollbar.cs:113-120`, B2).
                let container = ui::reports::container_rect(screen);
                let panel = ui::reports::panel_rect(&container);
                let log = ui::reports::log_rect(&panel);
                let rows: Vec<&ui::reports::Report> = state.reports.iter().collect();
                let (attached, content, _) = ui::reports::log_content_latched(
                    &log,
                    &rows,
                    &self.lookups,
                    state.ever_attached,
                );
                if attached
                    && content > log[3]
                    && scrollbar_handle_hovered(
                        ui::reports::scrollbar_rect(&log),
                        log[3],
                        content,
                        state.scroll,
                        mouse,
                    )
                {
                    return Some(ui::select_hit::SCROLLBAR);
                }
                ui::reports::back_hit(screen, mouse).then_some(4000)
            }
            FrontScreen::ResourcePackInfo(state) => {
                let mouse = self.front_pointer();
                // The description list's attached bar handle (B2).
                if let Some(pack) = state.pack.as_ref() {
                    let l = self.pack_info_layout(screen, pack);
                    let desc_h = self.pack_info_desc_height(pack, l.list[2]);
                    if l.attached
                        && desc_h > l.container[3]
                        && scrollbar_handle_hovered(
                            l.scrollbar,
                            l.container[3],
                            desc_h,
                            state.scroll,
                            mouse,
                        )
                    {
                        return Some(ui::select_hit::SCROLLBAR);
                    }
                }
                let back_label_w = self.front_header_w(&crate::lang::text("UI.Back"));
                let l = ui::resource_pack_info::layout_with_back_label(screen, 0.0, back_label_w);
                ui::resource_pack_info::click_at(&l, mouse).then_some(4001)
            }
            FrontScreen::ResourcePackSelection(state) => {
                let header_w = self.front_header_w(&crate::lang::text("UI.ResourcePacks"));
                let l = ui::resource_packs::layout(screen, header_w);
                let mouse = self.front_pointer();
                let (available, enabled) = (state.available(), state.enabled());
                // The two bars are appended unconditionally and never set
                // `AutoHide` (`UIResourcePackSelectionMenu.cs:382-389`/
                // `:416-422`, `UIScrollbar.cs:29`), so `!AutoHide || CanScroll`
                // (`:105`) always runs the DrawSelf handle-hover probe — no
                // overflow gate.
                let avail_h = ui::workshop_kit::pack_content_height(available.len());
                if scrollbar_handle_hovered(
                    l.available_bar,
                    l.available_list[3],
                    avail_h,
                    state.available_scroll,
                    mouse,
                ) {
                    return Some(ui::select_hit::SCROLLBAR);
                }
                let en_h = ui::workshop_kit::pack_content_height(enabled.len());
                if scrollbar_handle_hovered(
                    l.enabled_bar,
                    l.enabled_list[3],
                    en_h,
                    state.enabled_scroll,
                    mouse,
                ) {
                    return Some(ui::select_hit::SCROLLBAR);
                }
                let divider_h = self.lookups.ui_divider.map_or(4.0, |s| s.height as f32);
                let click = ui::resource_packs::click_at(
                    &l,
                    &available,
                    &enabled,
                    state.available_scroll,
                    state.enabled_scroll,
                    divider_h,
                    mouse,
                );
                resource_pack_click_id(click)
            }
            FrontScreen::WorldCreationAdvanced(draft) => {
                // `RefreshSecretSeedButton` (`UIWorldCreationAdvanced.cs:167`):
                // the persisted `SecretSeedsTracker.SeedsForInterface`
                // (`settings.secret_seeds`) is the first term of the flag.
                let click = ui::world_creation_advanced::click_at_with_tracker(
                    draft,
                    &self.settings.secret_seeds,
                    screen,
                    self.front_pointer(),
                );
                world_creation_advanced_click_id(click)
            }
            FrontScreen::SecretSeedsList(state) => {
                // The same tracker-merged row set the draw and the click use
                // (a11-seed-01-4) — a draft-only count would shift the hit
                // lattice whenever a persisted seed adds a row.
                let rows = ui::secret_seeds_list::interface_rows_with_tracker(
                    &state.draft,
                    &state.tracked,
                );
                let root = ui::secret_seeds_list::root_rect(screen);
                let panel = ui::secret_seeds_list::panel_rect(&root);
                let inner = ui::secret_seeds_list::list_container_inner(&panel);
                let content = ui::secret_seeds_list::content_height(rows.len());
                let attached = content > inner[3];
                let mouse = self.front_pointer();
                // The attached bar is a `_containerPanel` sibling appended
                // after `_worldList` (`Recalculate`, `:358-360`); its handle
                // owns the hover identity (`UIScrollbar.cs:113-120`, B2).
                if attached {
                    let bar = ui::secret_seeds_list::scrollbar_rect(&inner);
                    let handle =
                        ui::panel::scrollbar_handle_at(bar, inner[3], content, state.scroll);
                    if crate::ui::in_rect(mouse, handle) {
                        return Some(ui::select_hit::SCROLLBAR);
                    }
                }
                let click = ui::secret_seeds_list::click_at(
                    screen,
                    mouse,
                    rows.len(),
                    state.scroll,
                    attached,
                );
                match click {
                    ui::secret_seeds_list::Click::Row(i) => {
                        Some(SECRET_SEEDS_ROW_BASE + i as u32)
                    }
                    ui::secret_seeds_list::Click::Apply => Some(SECRET_SEEDS_APPLY),
                    ui::secret_seeds_list::Click::None => None,
                }
            }
            FrontScreen::WorldLoad(_) => {
                // `UIWorldGenDebug`'s search bar (`UIWorldGenDebug.cs:1026-
                // 1042`, c23651/c23652): the box and the cancel cross are
                // distinct elements (`UIWrappedSearchBar.cs:136-151`), so the
                // pointer machine's `LastClicked` compare fires `ClickEvent`
                // for them on release (the search bar/appended before the list).
                if !self.worldgen_debug_open {
                    return None;
                }
                let mouse = self.front_pointer();
                match ui::worldgen_debug::click_at(screen, mouse) {
                    ui::worldgen_debug::SearchClick::Search => return Some(WGD_SEARCH_BOX),
                    ui::worldgen_debug::SearchClick::Cancel => return Some(WGD_SEARCH_CANCEL),
                    ui::worldgen_debug::SearchClick::None => {}
                }
                // A08-0020: the pass rows and their snapshot buttons
                // (`GenPassElement` appended after the search bar, `:1055-
                // 1065`; no snapshot store/pause controller → no snapshot hit).
                let feed = self.worldgen_debug_feed()?;
                let rows = ui::worldgen_debug::pass_rows(&feed);
                match ui::worldgen_debug::hit_at(
                    screen,
                    mouse,
                    &rows,
                    &self.worldgen_debug_search,
                    self.front_scroll,
                    None,
                ) {
                    ui::worldgen_debug::OverlayHit::None => None,
                    ui::worldgen_debug::OverlayHit::Row(i) => Some(WGD_ROW_BASE + i as u32),
                    ui::worldgen_debug::OverlayHit::Snapshot(i) => {
                        Some(WGD_SNAPSHOT_BASE + i as u32)
                    }
                }
            }
            _ => None,
        }
    }

    /// The pressed element's rect (`front_hit`'s id) — `LastDown`'s
    /// `ContainsPoint` reference (`UserInterface.cs:246`). Only the two select
    /// screens carry card-size rects where the live-table comparison differs;
    /// the other front screens fall back to the id compare in
    /// [`crate::ui::pointer::PointerState::release_at`].
    pub(crate) fn front_press_rect(&self, hit: Option<u32>) -> Option<[f32; 4]> {
        let id = hit?;
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        match self.front.as_ref()? {
            FrontScreen::CharSelect => {
                let header = self.front.as_ref()?.header();
                let l = self.select_layout(screen, &header, self.players.len());
                let favorites: Vec<bool> = self.players.iter().map(|p| p.is_favorite).collect();
                ui::char_select::element_rect(&l, &favorites, id)
            }
            FrontScreen::WorldSelect => {
                let header = self.front.as_ref()?.header();
                let l = self.select_layout(screen, &header, self.worlds.len());
                ui::world_select::element_rect_worlds(&l, &self.worlds, id)
            }
            _ => None,
        }
    }

    /// Whether the pointer is on the attached scrollbar's handle of the live
    /// select list screen (`CharSelect`/`WorldSelect`) — `UIScrollbar.DrawSelf`'s
    /// `_isHoveringOverHandle` probe at the LIVE `_viewPosition` (`UIScrollbar.cs:
    /// 114-121`; A08-0298). The other front screens keep their own latches.
    pub(crate) fn front_select_scrollbar_handle_hovered(&self) -> bool {
        let cards = match self.front.as_ref() {
            Some(FrontScreen::CharSelect) => self.players.len(),
            Some(FrontScreen::WorldSelect) => self.worlds.len(),
            _ => return false,
        };
        let header = self.front.as_ref().map_or_else(String::new, |f| f.header());
        let (sw, sh) = self.front_screen_size();
        let l = self.select_layout(Vec2::new(sw, sh), &header, cards);
        ui::char_select::scrollbar_handle_hovered_at(
            &l,
            cards,
            self.front_scroll,
            self.front_pointer(),
        )
    }

    /// W4-g22 DOC-SWEEP — whether the element id [`App::front_hit`]
    /// answers SOUNDS on hover. The select screens' card BODIES are
    /// silent (`UICharacterListItem.MouseOver` `:294-300` /
    /// `UIWorldListItem.MouseOver` `:475-479` swap colours only — the
    /// tick belongs to the child `UIImageButton.MouseOver`
    /// `UIImageButton.cs:61` and the Back/New `FadedMouseOver`); the world
    /// header strip and the mixed-seed overlays are `UIImage`/`UITextPanel`
    /// with no `OnMouseOver` (F3); the workshop hub's fancy buttons and the
    /// publish/import row bodies only recolour (`SetColorsToHovered`, F2).
    pub(crate) fn front_hit_sounds(&self, hit: u32) -> bool {
        match self.front.as_ref() {
            Some(FrontScreen::CharSelect) => {
                if hit == ui::select_hit::BACK || hit == ui::select_hit::NEW {
                    return true; // `FadedMouseOver` (`:124`/`:126`)
                }
                // A08-0298 — the attached bar's `GetElementAt` identity is the
                // whole 20x546 rect (`UIElement.cs:360-363`), but sound 12 is
                // `UIScrollbar.DrawSelf`'s handle-enter edge (`:115-121`): the
                // handle latch lives in `front_hover_tick`, so the bar id is
                // silent here (the track never ticks).
                if hit == ui::select_hit::SCROLLBAR {
                    return false;
                }
                // The header and the card's extra preview/label children have
                // no `OnMouseOver` subscription (`UICharacterSelect.cs:59-64`,
                // `UICharacterListItem.cs:66-133`).
                if hit == ui::select_hit::HEADER {
                    return false;
                }
                if hit >= ui::select_hit::CARD_BASE {
                    let extra_base = ui::select_hit::CARD_BASE
                        + self.players.len() as u32 * ui::select_hit::PARTS;
                    if hit >= extra_base {
                        return false;
                    }
                    let part = (hit - ui::select_hit::CARD_BASE) % ui::select_hit::PARTS;
                    return part != ui::select_hit::PART_BODY;
                }
                false
            }
            Some(FrontScreen::WorldSelect) => {
                let cards = self.worlds.len();
                if hit == ui::select_hit::BACK || hit == ui::select_hit::NEW {
                    return true;
                }
                // Same A08-0298 rule as CharSelect: the bar id is silent, the
                // handle-enter sound rides the `front_hover_tick` latch.
                if hit == ui::select_hit::SCROLLBAR {
                    return false;
                }
                if hit == ui::select_hit::HEADER {
                    return false;
                }
                if hit >= ui::select_hit::CARD_BASE {
                    // The mixed-seed overlay block sits after every card's
                    // `PARTS` slice and is a child `UIImage` with no
                    // `OnMouseOver` (F3). Those ids are only world-select and
                    // span exactly `cards` entries.
                    if matches!(self.front.as_ref(), Some(FrontScreen::WorldSelect)) {
                        let overlay_base =
                            ui::select_hit::CARD_BASE + cards as u32 * ui::select_hit::PARTS;
                        if cards > 0 && hit >= overlay_base && hit < overlay_base + cards as u32 {
                            return false;
                        }
                        // The played/newly status icons (`UIWorldListItem.cs:173-200`)
                        // are plain `UIImage`s whose handlers only swap the hover
                        // label (`HasPlayedMouseOver`/`NewlyGeneratedMouseOver`,
                        // `:311-319`): no sound on the enter edge.
                        let status_base = ui::world_select::played_icon_id(0, cards);
                        if cards > 0
                            && hit >= status_base
                            && hit < status_base + cards as u32 * 2
                        {
                            return false;
                        }
                        // The seed button (`UIWorldListItem.cs:126-136`) is a
                        // `UIImageButton` whose `MouseOver` plays sound 12
                        // (`UIImageButton.cs:58-62`). Its block
                        // (`seed_button_id`) follows the status icons and must
                        // not fall into the card-part `% PARTS` rule.
                        let seed_base = ui::world_select::seed_button_id(0, cards);
                        if cards > 0 && hit >= seed_base && hit < seed_base + cards as u32 {
                            return true;
                        }
                        // The world icon (`UIWorldListItem.cs:69-71`) is a
                        // `UICyclingImage` / `UIImageFramed` with no
                        // `OnMouseOver` subscription: silent on hover like the
                        // card body. Its block (`world_icon_id`) follows the
                        // seed buttons and must not fall into the `% PARTS` rule.
                        let icon_base = ui::world_select::world_icon_id(0, cards);
                        if cards > 0 && hit >= icon_base && hit < icon_base + cards as u32 {
                            return false;
                        }
                    }
                    let part = (hit - ui::select_hit::CARD_BASE) % ui::select_hit::PARTS;
                    return part != ui::select_hit::PART_BODY;
                }
                false
            }
            // The hub's fancy buttons (`SetColorsToHovered`, `UIWorkshopHub.cs:
            // 315-320`) are colour-only; Back/Logs are `FadedMouseOver`.
            Some(FrontScreen::WorkshopHub(_)) => {
                hit == ui::workshop_hub::BACK || hit == ui::workshop_hub::LOGS
            }
            // The publish/import rows' bodies are colour-only
            // (`UIWorkshopPublishWorldListItem.cs:90-94` and twins); only the
            // action button sounds (`UIIconTextButton.cs:84`). Back is a
            // `FadedMouseOver` panel.
            Some(
                FrontScreen::WorkshopPublishPacks(_)
                | FrontScreen::WorkshopPublishWorlds(_)
                | FrontScreen::WorkshopImportWorlds(_),
            ) => {
                if hit == ui::workshop_publish::BACK {
                    return true;
                }
                if hit == ui::select_hit::SCROLLBAR {
                    return true; // `UIScrollbar.cs:117-119`
                }
                // The inert title panel has no `OnMouseOver` (c1204/c1206).
                if hit == ui::workshop_publish::TITLE {
                    return false;
                }
                hit >= ui::workshop_publish::ROW_BASE
                    && (hit - ui::workshop_publish::ROW_BASE) % ui::workshop_publish::ROW_PARTS
                        == ui::workshop_publish::PART_ACTION
            }
            // The keyboard: ONLY the Submit/Cancel pair sounds on hover
            // (`FadedMouseOver`, `UIVirtualKeyboard.cs:1071`); the grid keys'
            // `OnMouseOver` swaps colours only (`:637-644`). The desktop
            // layer's `_cancelButton2` (`:395-418`) has no `FadedMouseOver`
            // either — only the grid `_cancelButton` (`:352`) and both Submit
            // panels (`:299`, `:384`) sound. Ids are `ui::keyboard::hit_element`'s
            // 0/1 + the `front_hit` 3000 base.
            Some(FrontScreen::Keyboard(session)) => {
                hit == 3000
                    || (hit == 3001
                        && (self.vk_grid || session.request.context.in_game()))
            }
            // A08-0020: `GenPassElement` rows are `UIPanel`s with no
            // `OnMouseOver` subscription (colour-only hover, `:608-620`), so
            // they stay silent; the snapshot `UIImageButton` plays 12
            // (`UIImageButton.cs:58-62`). A08-0218: the search-field panel
            // (`UIWrappedSearchBar.cs:136-137`) has no `OnMouseOver` either —
            // only the cancel cross does (`:149-150`).
            Some(FrontScreen::WorldLoad(_)) => {
                hit != WGD_SEARCH_BOX && !(hit >= WGD_ROW_BASE && hit < WGD_SNAPSHOT_BASE)
            }
            // The creation/keyboard/keyboard-less hit-tables list sounding
            // elements only (the scrollbar handle id included, B2).
            _ => true,
        }
    }

    /// Whether [`App::front_hit`]'s `hit` carries an `OnLeftDoubleClick`
    /// handler. The second press inside 500 ms raises `MouseDownEvent` and
    /// `DoubleClickEvent` (`UserInterface.cs:236-240`), and `LeftDoubleClick`
    /// invokes only the `OnLeftDoubleClick` subscribers (`UIElement.cs:456-466`),
    /// never the `OnLeftClick`-wired buttons: the card body/preview `PlayGame`
    /// (`UICharacterListItem.cs:69-70`, `UIWorldListItem.cs:69-70`) and the
    /// workshop publish/import row bodies (`UIWorkshopPublishResourcePackListItem
    /// .cs:56/:82` and twins).
    fn front_double_click_target(&self, hit: u32) -> bool {
        match self.front.as_ref() {
            Some(FrontScreen::CharSelect) => {
                if hit < ui::select_hit::CARD_BASE {
                    return false;
                }
                let cards = self.players.len() as u32;
                let extra_base =
                    ui::select_hit::CARD_BASE + cards * ui::select_hit::PARTS;
                if hit >= extra_base {
                    let off = hit - extra_base;
                    return off / ui::select_hit::EXTRA_PARTS < cards
                        && off % ui::select_hit::EXTRA_PARTS
                            == ui::select_hit::EXTRA_PREVIEW;
                }
                (hit - ui::select_hit::CARD_BASE) % ui::select_hit::PARTS
                    == ui::select_hit::PART_BODY
            }
            Some(FrontScreen::WorldSelect) => {
                let cards = self.worlds.len() as u32;
                // The world icon's own `OnLeftDoubleClick += PlayGame`
                // (`UIWorldListItem.cs:70`) — its id block follows the seed
                // buttons (`world_icon_id`).
                if cards > 0 {
                    let icon_base = ui::world_select::world_icon_id(0, cards as usize);
                    if hit >= icon_base && hit < icon_base + cards {
                        return true;
                    }
                }
                hit >= ui::select_hit::CARD_BASE
                    && hit < ui::select_hit::CARD_BASE + cards * ui::select_hit::PARTS
                    && (hit - ui::select_hit::CARD_BASE) % ui::select_hit::PARTS
                        == ui::select_hit::PART_BODY
            }
            Some(
                FrontScreen::WorkshopPublishPacks(_)
                | FrontScreen::WorkshopPublishWorlds(_)
                | FrontScreen::WorkshopImportWorlds(_),
            ) => {
                if hit == ui::workshop_publish::TITLE
                    || hit < ui::workshop_publish::ROW_BASE
                {
                    return false;
                }
                let part =
                    (hit - ui::workshop_publish::ROW_BASE) % ui::workshop_publish::ROW_PARTS;
                part == ui::workshop_publish::PART_BODY
                    || part == ui::workshop_publish::PART_ICON
            }
            _ => false,
        }
    }

    /// `ClickSecretSeed` (`UIWorldCreationAdvancedSecretSeedsList.cs:219-238`):
    /// the row toggle with its sound/tracker side effects. Shared by the
    /// press-edge `Click::Row` arm and the `MouseOverSeed` held-button
    /// re-click (`:169-180`). Sound 12 is the row's
    /// `GroupOptionButton.LeftMouseDown` (`GroupOptionButton.cs:253-256`).
    pub(crate) fn secret_seeds_row_click(&mut self, i: usize) {
        let row = {
            let Some(FrontScreen::SecretSeedsList(state)) = self.front.as_ref() else {
                return;
            };
            let rows = ui::secret_seeds_list::interface_rows_with_tracker(
                &state.draft,
                &state.tracked,
            );
            let Some(row) = rows.get(i) else {
                return;
            };
            row.clone()
        };
        self.audio.play_menu("Menu_Tick");
        // `WorldGen.SecretSeed.Enable(seed, playSound: true)`
        // (`WorldGen.cs:527-541`) plays `SoundID.MenuAccept`
        // when the seed unlocks; a disable is silent (B6).
        if !row.enabled {
            self.audio
                .play_tracked_global(crate::audio::menu_accept_style());
        }
        if let Some(FrontScreen::SecretSeedsList(state)) = self.front.as_mut() {
            ui::secret_seeds_list::toggle_row(&mut state.draft, &row);
        }
        if !row.enabled {
            // `ClickSecretSeed` → `SpawnParticles` (`UIWorldCreationAdvanced
            // SecretSeedsList.cs:231-344`, c1170): the enable branch's
            // `Main.rand` draws — `NextVector2Circular(10,2)` (2) +
            // `Spawn_RainbowRodHit` (272) + 9 `Spawn_BestReforge` (67 each) =
            // 877. The `ParticleRenderer`/`UIDust` visuals stay the documented
            // deviation (docs/ANALYSIS.md W4-d85); the shared stream advances
            // like the C#.
            crate::prefix::secret_seeds_enable_particle_draws(self.rngs.global());
        }
        // `WorldGen.SecretSeed.Enable` (`WorldGen.cs:510-525`)
        // → `SecretSeedsTracker.AddSeedToTrack` (`:47-55`):
        // the unlock text joins the persisted list and
        // `Main.SaveSettings` writes it, so the row survives a
        // restart. A disable never removes it (`:527-534`).
        if !row.enabled && self.settings.track_secret_seed(&row.unlock_text) {
            if let Err(e) = self.settings.save() {
                log::warn!("secret seed config save failed: {e}");
            }
            // The screen's own tracker snapshot keeps the row an
            // `interface_rows_with_tracker` input, exactly like
            // the C# static list (`SecretSeedsTracker.cs:14`).
            if let Some(FrontScreen::SecretSeedsList(state)) = self.front.as_mut() {
                state.tracked = self.settings.secret_seeds.clone();
            }
        }
    }

    /// `MouseOverSeed` (`UIWorldCreationAdvancedSecretSeedsList.cs:169-180`):
    /// on the hover-enter edge of a row while `Main.mouseLeft` is held, C#
    /// calls `listeningElement.LeftMouseDown(evt)` →
    /// `GroupOptionButton.LeftMouseDown` (sound 12) → `ClickSecretSeed`
    /// (`:221-238`). `hit` is [`App::front_hit`]'s element id for the hovered
    /// element (`SECRET_SEEDS_ROW_BASE + row`); the caller fires only on the
    /// hover change (`UserInterface.cs:209-217`), never per frame.
    pub(crate) fn secret_seeds_hover_reclick(&mut self, hit: Option<u32>) {
        if !self.front_mouse_down
            || !matches!(&self.front, Some(FrontScreen::SecretSeedsList(_)))
        {
            return;
        }
        if let Some(i) = hit.and_then(|h| h.checked_sub(SECRET_SEEDS_ROW_BASE)) {
            self.secret_seeds_row_click(i as usize);
        }
    }

    /// `UIWorldGenDebug`'s pass-row / snapshot left click
    /// (`UIWorldGenDebug.cs:472-538`, A08-0020): dispatches through
    /// `ui::worldgen_debug::left_click_at`. Alt+click toggles the pass
    /// highlight in `dev-worldgen.json` (`ToggleHighlight` → `Config.Save`,
    /// `:715-726`); a disabled row's `RangePassClickEvent(x => x.Enable())`
    /// (`:525-531`) becomes a `GenPass.Enabled` override on the live job
    /// (`WorldGenJob::set_pass_enabled`). `TryRunToEndOfPass` (`:535`) and the
    /// snapshot store actions (`:472-514`, `:690-713`) need the resumable
    /// controller/snapshot machinery (d86 scope) and only log here.
    pub(crate) fn worldgen_debug_left_click(&mut self, screen: Vec2, mouse: Vec2) {
        let Some(feed) = self.worldgen_debug_feed() else { return };
        let rows = ui::worldgen_debug::pass_rows(&feed);
        let space = self.keys.contains(&KeyCode::Space);
        let alt = self.keys.contains(&KeyCode::AltLeft)
            || self.keys.contains(&KeyCode::AltRight);
        let shift = self.keys.contains(&KeyCode::ShiftLeft)
            || self.keys.contains(&KeyCode::ShiftRight);
        let click = ui::worldgen_debug::left_click_at(
            screen,
            mouse,
            &feed,
            &rows,
            &mut self.worldgen_debug_ui,
            None,
            &self.worldgen_debug_search,
            self.front_scroll,
            space,
            alt,
            shift,
        );
        use ui::worldgen_debug::LeftClick;
        match click {
            LeftClick::None => {}
            LeftClick::Highlight { .. } => {
                // `Config.Save()` (`:725`): `dev-worldgen.json` in `Main.SavePath`.
                let path = ui::worldgen_debug::dev_worldgen_config_path();
                if let Err(e) = self.worldgen_debug_ui.save_highlights(path.as_deref()) {
                    log::warn!("dev-worldgen.json save failed: {e}");
                }
            }
            LeftClick::Enable { rows: enabled } => {
                if let Some(job) = self.world_gen_job.as_ref() {
                    for i in enabled {
                        if let Some(row) = rows.get(i) {
                            job.set_pass_enabled(row.name, true);
                        }
                    }
                }
            }
            LeftClick::RunToEnd { pass, .. } => {
                log::debug!(
                    "worldgen debug: run-to-end '{pass}' needs the resumable controller (d86 scope)"
                );
            }
            LeftClick::Snapshot { pass, action, .. } => {
                log::debug!(
                    "worldgen debug: snapshot {action:?} for '{pass}' needs the snapshot store (d86 scope)"
                );
            }
        }
    }

    /// `UIWorldGenDebug`'s pass-row / snapshot right click
    /// (`UIWorldGenDebug.cs:506-514`, `:539-553`, A08-0020): a deleted
    /// snapshot has no store to act on (d86 scope); an enabled row's
    /// `RangePassClickEvent(x => x.Disable())` becomes a `GenPass.Enabled =
    /// false` override on the live job.
    pub(crate) fn worldgen_debug_right_click(&mut self, screen: Vec2, mouse: Vec2) {
        let Some(feed) = self.worldgen_debug_feed() else { return };
        let rows = ui::worldgen_debug::pass_rows(&feed);
        let shift = self.keys.contains(&KeyCode::ShiftLeft)
            || self.keys.contains(&KeyCode::ShiftRight);
        let click = ui::worldgen_debug::right_click_at(
            screen,
            mouse,
            &feed,
            &rows,
            &mut self.worldgen_debug_ui,
            None,
            &self.worldgen_debug_search,
            self.front_scroll,
            shift,
        );
        use ui::worldgen_debug::RightClick;
        match click {
            RightClick::None | RightClick::SuppressConsumed { .. } => {}
            RightClick::SnapshotDelete { pass, .. } => {
                log::debug!(
                    "worldgen debug: snapshot delete for '{pass}' needs the snapshot store (d86 scope)"
                );
            }
            RightClick::Disable { rows: disabled, .. } => {
                if let Some(job) = self.world_gen_job.as_ref() {
                    for i in disabled {
                        if let Some(row) = rows.get(i) {
                            job.set_pass_enabled(row.name, false);
                        }
                    }
                }
            }
        }
    }

    /// One left click on a live front screen: the card-hit table routed into
    /// the flow (`UICharacterSelect.cs:108-133` / `UIWorldSelect.cs:110-135`'s
    /// handlers through the App). A character favourite toggle re-lists through
    /// `UpdateFavoritesCache`/`UpdatePlayersList` (`UICharacterSelect.cs:146-157,
    /// 166-217`) — the star click moves the card to the front; the world twin
    /// re-lists the same way through `App::resort_worlds` in its toggle arm
    /// (`UIWorldSelect.cs:153-166`).
    pub(crate) fn handle_front_click(&mut self) {
        // `UserInterface.Update`'s click gate (`UserInterface.cs:207-208`,
        // `:218-222`): the press or release that lands inside the 200 ms window
        // after a screen switch is dropped, exactly as the C# skips both
        // `HandleClick` calls while `_clickDisabledTimeRemaining > 0`.
        if self.pointer.clicks_disabled() {
            self.pointer_event = None;
            return;
        }
        // The machine's `DoubleClick` for this press (`:236-240`), consumed
        // here like the C#'s delegate fires once.
        let event = self.pointer_event;
        let double_click = event == Some(ui::pointer::PointerEvent::DoubleClick);
        self.pointer_event = None;
        // The C# `ClickEvent(lastDown)` dispatches to the element that took the
        // press (`UserInterface.cs:249-253`), never a re-hit at the release
        // pointer: a release `Click` carries the pressed id through
        // `LastClicked` (`:253`), a press `Down`/`DoubleClick` through
        // `LastDown` (`:238`). Direct calls with no pointer edge (`_`) keep the
        // live-pointer fallback.
        let pressed = match event {
            Some(ui::pointer::PointerEvent::Click) => {
                self.pointer.last_clicked(ui::pointer::PointerButton::Left)
            }
            Some(
                ui::pointer::PointerEvent::Down | ui::pointer::PointerEvent::DoubleClick,
            ) => self.pointer.last_down(ui::pointer::PointerButton::Left),
            _ => None,
        };
        // `FrontScreen` stopped being `Copy` when the keyboard variant grew a
        // payload — the snapshot clones instead of moving out of `self`.
        let Some(front) = self.front.clone() else {
            return;
        };
        // `Main.statusText` (the port's `front_hint`) has no clearing
        // assignment in `Main.cs` (only set on rejections/progress); an idle
        // click on empty space must not dismiss it (F5).
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        // The `UIState` dispatch: the live screen owns its `Click_*` table.
        // A `DoubleClick` press still raises the paired `MouseDownEvent`
        // first (`UserInterface.cs:239-243`), so a press-activated screen
        // (`OnLeftMouseDown` controls: CharCreation / WorldCreation /
        // WorldCreationAdvanced / SecretSeedsList — the `loop.rs`
        // `front_activates_on_press` set) runs its press click table again on
        // the second press (A08-0054). On the `OnLeftClick`-wired screens the
        // `DoubleClick` press fires only `OnLeftDoubleClick`
        // (`UIElement.cs:456-466`): the click table waits for the release
        // `ClickEvent` unless the hit is a double-click card.
        let press_activated = matches!(
            &front,
            FrontScreen::CharCreation(_)
                | FrontScreen::WorldCreation(_)
                | FrontScreen::WorldCreationAdvanced(_)
                | FrontScreen::SecretSeedsList(_)
        );
        let click = if double_click && press_activated {
            // The paired `MouseDownEvent`: `OnLeftMouseDown` handlers fire,
            // never an `OnLeftClick` arm.
            front.click(self, screen, mouse, false, pressed)
        } else if double_click
            && !self
                .front_hit()
                .is_some_and(|h| self.front_double_click_target(h))
        {
            None
        } else {
            front.click(self, screen, mouse, double_click, pressed)
        };
        if let Some(click) = click {
            // A real flow hop is a state change, so the port's overlay (the
            // C# draws `statusText` on its own mode-1000000 page) goes away
            // then — never on an idle click (F5).
            self.front_hint = None;
            // Bug 17: the activation cue — the vanilla clicks play the menu
            // open (10) on activation and the menu close (11) on the Back
            // hops (`UICharacterSelect.cs:110/:118`, `UIWorldListItem.cs:366`).
            // `PackInfoBack` is silent: `UIResourcePackInfoMenu.GoBackClick`
            // (`:170-173`) plays no sound (only its hover plays 12).
            // `PackSelectionBack`/`PackInfo` already played their own cue in
            // the selection screen's click arm (`:478`'s 11, `:267`'s 10).
            // `WorkshopListBack` is the workshop lists' `HandleBackButtonUsage`
            // (`:109-113` and twins) — sound 11, the same Back cue.
            // `WorkshopHubBack`'s *click* is `GoBackClick` (`:289-293`): the
            // handler's 11 (only with a parked target, `:338`) plus the
            // method's own unconditional 11 — two same-frame calls, so the
            // click plays a second cue when `back` is `Some` (F4).
            if matches!(
                click,
                FlowClick::PackInfoBack
                    | FlowClick::PackSelectionBack
                    | FlowClick::PackInfo(_)
                    // K5-5: the Advanced-seed icon's `GroupOptionButton` already
                    // played its own 12 in the creator's click arm; the state
                    // change itself is silent in C# (no generic 10).
                    | FlowClick::WorldAdvancedOpen
                    // L2-3: the secret-seeds button + handler play 12 in the
                    // click arm; the hop is silent, never the generic 10.
                    | FlowClick::SecretSeedsOpen
                    // K9-6: `Publish` opens the form with no cue (the list
                    // item's own button already played 12); the form's
                    // Back/Publish handlers play nothing in the source.
                    | FlowClick::WorkshopPublishInfo(_, _)
                    | FlowClick::WorkshopPublishInfoBack
                    | FlowClick::WorkshopPublishInfoPublish
            ) {
                // no cue — the screen owns it
            } else if matches!(
                click,
                FlowClick::CharBack
                    | FlowClick::WorldBack
                    | FlowClick::WorldCreateBack
                    | FlowClick::ReportsBack
                    | FlowClick::WorldAdvancedBack
                    | FlowClick::SecretSeedsBack
                    | FlowClick::ConfirmNo
                    | FlowClick::WorkshopListBack
                    | FlowClick::WorkshopHubBack
            ) {
                self.audio.play_menu("Menu_Close"); // `SoundEngine.PlaySound(11)`
                // `GoBackClick`'s unconditional second 11 (`UIWorkshopHub.cs:
                // 292`) on top of `HandleBackButtonUsage`'s (`:338`).
                if matches!(click, FlowClick::WorkshopHubBack)
                    && matches!(&front, FrontScreen::WorkshopHub(state) if state.back.is_some())
                {
                    self.audio.play_menu("Menu_Close");
                }
            } else {
                self.audio.play_menu("Menu_Open"); // `SoundEngine.PlaySound(10)`
                // A08-0284 / `UICharacterCreation.cs:233,1297`: the new
                // screen's `BuildPage` tail `Click_CharInfo(null, null)` plays
                // 12 on top of `NewCharacterClick`'s 10 (`:109`).
                if matches!(click, FlowClick::CharNew) {
                    self.audio.play_menu("Menu_Tick");
                }
            }
            self.apply_front_flow(front, click);
        }
    }

    /// A08-0210 — the release-edge `ClickEvent` dispatch on a press-activated
    /// screen: the press path (`handle_front_click`) handled the
    /// `OnLeftMouseDown` controls, while `UserInterface.cs:247-253` still
    /// raises `ClickEvent(lastDown)` on the release over the pressed element
    /// and `UIWorldCreationAdvanced`'s secret-seeds cell listens to
    /// `OnLeftClick` (`UIWorldCreationAdvanced.cs:193`). `SecretSeedButton_
    /// OnLeftClick` (`:207-212`) plays its own 12 inside `release_click` and
    /// the hop is silent (no generic 10).
    pub(crate) fn handle_front_release_click(&mut self) {
        if self.pointer.clicks_disabled() {
            self.pointer_event = None;
            return;
        }
        let event = self.pointer_event;
        self.pointer_event = None;
        if event != Some(ui::pointer::PointerEvent::Click) {
            return;
        }
        let pressed = self.pointer.last_clicked(ui::pointer::PointerButton::Left);
        let Some(front) = self.front.clone() else {
            return;
        };
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        if let Some(click) = front.release_click(self, screen, mouse, pressed) {
            self.front_hint = None;
            self.apply_front_flow(front, click);
        }
    }

    /// The click tables' shared flow-apply tail: one [`next_flow_state`]
    /// hop lands on the App state. Review Focus 1: the table result IS the
    /// App's state — `front` is written on every hop, so the page arms below
    /// (`menuMode = 5` / `= 0`) clear the 888 side (`Main.cs:52438-52448`'s
    /// else branch) and the legacy page goes live instead of hiding under the
    /// front screen.
    pub(crate) fn apply_front_flow(&mut self, front: FrontScreen, click: FlowClick) {
        // A08-0209 — a flow hop rebuilds the screen (`SetState`): the card's
        // `_buttonLabel` UI.SeedCopied latch is dropped with it.
        self.world_seed_copied = None;
        if matches!(click, FlowClick::CharBack) {
            // A08-0219 — `menuMode = 0` clears `_pendingCharacterSelect` and
            // `menuMultiplayer`/`menuServer`/`menuLAN` (`Main.cs:50245-50254`),
            // so a Back out of the character select drops the parked join
            // callback and the Host&Play intent.
            self.pending_mp_join = false;
            self.menu_server = false;
            self.host_pending = false;
            self.host_world = None;
        }
        if matches!(click, FlowClick::WorldBack) && self.menu_server {
            // `UIWorldSelect.GoBackClick`'s mode-12 arm (`Main.cs:52047-52054`):
            // `LoadPlayers(); menuMultiplayer = true;
            // ClearPendingPlayerSelectCallbacks();
            // _pendingCharacterSelect = OpenMPLobbyUI_SetJoinPage; menuMode = 1`.
            // The hop lands on `FrontScreen::CharSelect`; park the pending join
            // callback so the next CharPlay opens the lobby Join page.
            self.pending_mp_join = true;
        }
        if matches!(click, FlowClick::WorldCreateBack) && self.menu_server {
            // `UIWorldCreation.GoBack` (`UIWorldCreation.cs:669-678`) →
            // `Main.OpenWorldSelectUI` (`Main.cs:53809-53818`): with
            // `menuMultiplayer` live it calls `OpenMPLobbyUI()` (menuMode 888,
            // `_multiplayerLobby`) instead of the world select. The port's
            // `Page::Multiplayer` is the lobby Join-page stand-in (DEVIATION c0753).
            self.save_front_scroll();
            self.front_backup = None;
            self.front = None;
            self.park_menu();
            let mut m = menu::Menu::new(self.settings.clone(), self.player_name.clone());
            m.page = menu::Page::Multiplayer;
            self.menu = Some(m);
            return;
        }
        let delete_index = match click {
            FlowClick::CharDelete(i) | FlowClick::WorldDelete(i) => Some(i),
            _ => None,
        };
        // L2-8 — the secret-seeds Back restores the SAME live Advanced state
        // (`UIWorldCreationAdvancedSecretSeedsList.cs:386-391`), so
        // `enter_front` must not rebuild its glitch walker.
        if matches!(click, FlowClick::SecretSeedsBack) {
            self.world_advanced_keep_glitch = true;
        }
        // `UICharacterListItem.PlayGame` (`:256-261`) → `SelectPlayer`: the
        // card's `.plr` is the active player. The port's CharPlay was
        // routing-only (spec §9.4); the Journey research counts ride the
        // same file (`Player.cs:54911`'s creativeTracker block), so the
        // card's file is read here and its research pairs hydrate the
        // tracker — the W4-f44 seam's `PlayerFile.research` shape. The
        // favourites hydrate too (BUG-03's card→session half).
        if let FlowClick::CharPlay(i) = click {
            // A09-0009/A09-0010 — `SelectPlayer` → `SetAsActive()` replaces
            // `Main.ActivePlayerFileData` with the clicked card BEFORE its
            // `.plr` is read (`Main.cs:68049-68057`, `PlayerFileData.cs:62-66`):
            // drop the previous character's loaded-path marker and park this
            // card's path first so `apply_loaded_character` keys the play-time
            // base / active difficulty off the right character.
            self.loaded_player_path = None;
            if let Some(path) = self.players.get(i).and_then(|p| p.path.clone()) {
                self.play_player = Some(path.clone());
                // A09-0160 / `Main.cs:68049-68057`: `SelectPlayer`'s
                // `SetAsActive()` makes the picked card's `.plr` the active
                // player; a creation draft left after `finish_creating_character`
                // must not survive a choice of another disk-backed card (it
                // would override the saved `.plr`'s name/difficulty).
                self.session_draft = None;
                // A08-0055 — `Main.LoadPlayers` already paid every card's
                // rejected-prefix re-rolls on `Main.rand` (`Main.cs:4225`,
                // `Item.cs:522`) when `enter_front(CharSelect)` listed
                // (`list_players_with_rng`, A01-0059). The C# `SelectPlayer`
                // (`Main.cs:68049-68100`) uses the already-loaded
                // `PlayerFileData` and never re-reads the `.plr`, so the
                // hydration re-read here must not consume the shared stream.
                if let Ok(file) = crate::player_file::read_player_file(&path) {
                    // A09-0001: `SelectPlayer` → `SetAsActive()` puts the loaded
                    // `.plr` Player on `Main.player[Main.myPlayer]` BEFORE the
                    // join burst (`Main.cs:68049-68057`, `PlayerFileData.cs:62-66`).
                    // A Multiplayer Join never rebuilds through `App::new`, so the
                    // live body, inventory, equipment, banks, purse, favourites,
                    // research and powers all hydrate here (research/creative
                    // powers/name/difficulty also rode this file before).
                    self.apply_loaded_character(&file);
                }
            }
        }
        // `UIWorldListItem.PlayGame` (`:361-377`): the single-player arm calls
        // `WorldGen.playWorld()` immediately; the multiplayer arm calls
        // `Main.OpenMPHost()` (`Main.cs:53767-53773`: `menuMode = 888`,
        // `MenuUI.SetState(_multiplayerHost)`) and does NOT load yet. The
        // port mirrors that split exactly — a selecting page must never swap
        // the background or spawn the character before the password submit.
        if let FlowClick::WorldPlay(i) = click {
            if let Some(path) = self.worlds.get(i).and_then(|w| w.path.clone()) {
                if self.menu_server {
                    // `:369-373`: only `_data.SetAsActive()` +
                    // `Main.OpenMPHost()`; `Main.HostAndPlay`
                    // (`Main.cs:53359-53417`) is the load after the password
                    // state (`menuMode = 30`, `Main.cs:50146`).
                    self.host_world = Some(path);
                    self.host_pending = true;
                    self.play_world = None;
                } else {
                    // `:376-381`: the single-player launch loads here (the
                    // frame-boundary swap, BUG-04).
                    self.host_world = None;
                    self.host_pending = false;
                    self.play_world = Some(path);
                }
            }
        }
        // `UICharacterListItem.PlayGame` (`:256-261`) → `Main.SelectPlayer`
        // (`Main.cs:68049-68100`): the played card's file becomes the
        // active player. The port parks the `.plr` path; the world swap's
        // fresh `App::new` re-reads it and hydrates the live Player
        // (research/132 §2c — character-load FIRST, sidecar second).
        // A disk-less card (a `TR_FAKE_CHARS` screenshot fake) parks `None`
        // and keeps the implicit session character; real cards (the only
        // production entries since BUG-06) always carry a path.
        if let FlowClick::CharPlay(i) = click {
            self.play_player = self.players.get(i).and_then(|p| p.path.clone());
            if self.pending_mp_join {
                // `SelectPlayer` (`Main.cs:68058-68063`): a pending
                // `_pendingCharacterSelect` runs INSTEAD of the menuMode 6
                // single-player tail — sound 10 (already played by the shared
                // click tail, A08-0220), then
                // `OpenMPLobbyUI_SetJoinPage` (`Main.cs:53754-53759`), which
                // opens `_multiplayerLobby` on its Join page. The port's
                // `Page::Multiplayer` is the lobby Join-page stand-in (DEVIATION c0753).
                self.pending_mp_join = false;
                self.save_front_scroll();
                self.front = None;
                self.park_menu();
                let mut m = menu::Menu::new(self.settings.clone(), self.player_name.clone());
                m.page = menu::Page::Multiplayer;
                self.menu = Some(m);
                return;
            }
            // A09-0076 — `Main.SelectPlayer`'s autoJoin arm (`Main.cs:68067-
            // 68076`): the launch `-j`/`-join` opens its socket HERE, after the
            // character card is picked (`menuMode = 10`,
            // `Netplay.StartTcpClient()`), never in `App::new`.
            if matches!(self.net, crate::app::NetRole::Off) {
                if let Some((addr, password)) = self.join_target.take() {
                    // C0687 — `SelectPlayer` plays sound 10 ONCE (`Main.cs:68066`);
                    // the shared click tail already played `Menu_Open`, and the
                    // `if (autoJoin)` arm (`:68067-68077`) opens the socket with
                    // no second cue.
                    self.save_front_scroll();
                    self.front = None;
                    self.park_menu();
                    let mut m =
                        menu::Menu::new(self.settings.clone(), self.player_name.clone());
                    match crate::net::Client::connect(&addr) {
                        Ok(client) => {
                            log::info!("joining {addr}");
                            self.net = crate::app::NetRole::Client(client);
                            self.join_target = Some((addr, password));
                            self.net_state = crate::net::client_state::NOT_CONNECTED;
                            self.net_last_recv = std::time::Instant::now();
                            self.net_dropped = false;
                            m.connecting = true;
                            m.error = None;
                        }
                        Err(e) => {
                            m.connecting = false;
                            m.error = Some(format!("connect failed: {e}"));
                        }
                    }
                    self.menu = Some(m);
                    return;
                }
            }
        }
        // `UIWorldSelect.GoBackClick` (`:118-122`) and the Escape twin
        // (`Initializers/UILinksInitializer.cs:2320-2322`) set
        // `menuMode = ((!Main.menuMultiplayer) ? 1 : 12)`. In 1.4.6.2 the
        // mode-12 arm (`Main.cs:52047-52054`) is a one-frame switch into the
        // multiplayer character select (`menuMultiplayer = true`, a pending
        // Join page, `menuMode = 1`), never a drawn page, so both cases fall
        // through to the character select (mode 12 parks `pending_mp_join`
        // above).
        let (front, backup, page) =
            next_flow_state(Some(front), self.front_backup.clone(), None, click);
        self.front_backup = backup;
        // The select screens' singleton scrollbars keep their `ViewPosition`
        // across the hop (B3) — snapshot before the destination replaces them.
        self.save_front_scroll();
        self.front = front.clone();
        // K9-6 — the publish-info form's Back/Publish restore the parked list
        // instance (`AWorkshopPublishInfoState.cs:604-605`): keep its scrollbar
        // `ViewPosition` across the return's `PopulateEntries` re-list.
        if matches!(
            click,
            FlowClick::WorkshopPublishInfoBack | FlowClick::WorkshopPublishInfoPublish
        ) && matches!(
            front.as_ref(),
            Some(
                FrontScreen::WorkshopPublishPacks(_) | FrontScreen::WorkshopPublishWorlds(_)
            )
        ) {
            self.publish_list_keep_scroll = true;
        }
        match page {
            // Mode 5 opens with the parked name/index (`Main.selectedPlayer`,
            // `UICharacterListItem.cs:246-249`) — re-read from the list, which
            // the click gate snapshot identically (`players` is untouched
            // between the gate and this hop).
            Some(menu::Page::ConfirmDeletePlayer) => {
                self.park_menu();
                let name = self
                    .players
                    .get(delete_index.unwrap_or(0))
                    .map(|p| p.name.clone());
                let mut m = menu::Menu::open_confirm_delete_player(
                    self.settings.clone(),
                    name.unwrap_or_default(),
                );
                m.confirm_index = delete_index.unwrap_or(0);
                self.menu = Some(m);
            }
            // Mode 9 (`Main.selectedWorld`, `UIWorldListItem.cs:350-353`).
            Some(menu::Page::ConfirmDeleteWorld) => {
                self.park_menu();
                let name = self
                    .worlds
                    .get(delete_index.unwrap_or(0))
                    .map(|w| w.name.clone());
                let mut m = menu::Menu::open_confirm_delete_world(
                    self.settings.clone(),
                    name.unwrap_or_default(),
                );
                m.confirm_index = delete_index.unwrap_or(0);
                self.menu = Some(m);
            }
            Some(p) => {
                // A plain legacy page (the Back row's `menuMode = 0`).
                self.park_menu();
                let mut m = menu::Menu::new(self.settings.clone(), self.player_name.clone());
                m.page = p;
                self.menu = Some(m);
            }
            None => match front {
                Some(f) => self.enter_front(f),
                None => {
                    // The launch: everything closes and the settings apply
                    // (`close_menu`'s tail).
                    self.front = None;
                    self.park_menu();
                }
            },
        }
        // `SetDefaultOptions` → `AssignRandomWorldName` (`UIWorldCreation.cs:
        // 316`, `:1007-1028`): the default name draws from the shared
        // `Main.rand` stream (`Language.SelectRandom`'s `random ?? Main.rand`),
        // not a clock RNG (`wld::identity_rng`). `next_flow_state` is pure, so
        // the live draw lands here on `rngs.global()` right after the creator
        // opened; the `TR_SHOT` pin stays deterministic (c1160).
        if matches!(click, FlowClick::WorldNew(_, _)) && !crate::env::shot_set() {
            if let Some(FrontScreen::WorldCreation(draft)) = self.front.as_mut() {
                draft.assign_random_world_name_with(self.rngs.global());
            }
        }
        // `UIWorldCreation.SetDefaultOptions` → `ClearSeed` →
        // `PreparePreviouslyUnlockedSecretSeeds` (`UIWorldCreation.cs:318`,
        // `:532`, `:201-204`): `SecretSeedsTracker.PrepareInterface()` cleans
        // and sorts the raw loaded `"SecretSeeds"` list when the creator opens.
        if matches!(click, FlowClick::WorldNew(_, _)) {
            self.settings.prepare_secret_seeds();
        }
        // `UIWorldListItem.PlayGame`'s Host-&-Play arm (`UIWorldListItem.cs:
        // 369-373`): vanilla calls `Main.OpenMPHost()` (`Main.cs:53767-53773`,
        // `menuMode = 888`, `MenuUI.SetState(_multiplayerHost)` =
        // `UIMultiplayerHostOptions`) before any `WorldGen.playWorld`. That
        // screen is unported: the port's stand-in opens the legacy
        // `Page::HostPassword` (`menuMode = 30`) HERE, over the selection
        // screen's backdrops (accepted deviation a13-042). The selected world
        // waits on `App::host_world`; `Main.HostAndPlay` (`Main.cs:53359-53417`)
        // is the load/enter after the password submit. Guarded on
        // `self.front.is_none()`: only the `WorldPlay` hop (which closes the
        // front) opens the password page — `ExitServerPasswordMenu`
        // (`Main.cs:53419-53430`) is a plain menuMode change with no hidden
        // pending flag that could reopen mode 30 over an unrelated screen.
        if self.host_pending
            && self.host_world.is_some()
            && self.menu.is_none()
            && self.front.is_none()
        {
            let mut m = menu::Menu::new(self.settings.clone(), self.player_name.clone());
            m.page = menu::Page::HostPassword;
            self.menu = Some(m);
        }
    }
}

#[cfg(test)]
pub(crate) mod front_flow_tests {

    /// DW-2.4 — `Settings::blood` arms the pool's `ChildSafety` gate at
    /// spawn: blood OFF arms the gate (`Disabled = false`) and a dangerous
    /// type (227, one of `ChildSafety.cs:13`'s `SafeDust` set, built with
    /// `SetFactory.CreateBoolSet` at `SetFactory.cs:97-109`) re-types or
    /// deactivates per the spawn arm (`Dust.cs:194-213`); blood ON — the
    /// vanilla default — leaves the dangerous type untouched. The spawn-site
    /// gate, not the draw.
    #[test]
    fn s1_e_1_the_blood_setting_arms_the_spawn_gate() {
        let mut app = flow_app(None, vec![], vec![]);
        let world = World::new("blood".into(), 8, 8);
        let ctx = crate::app::spawn_ctx_from(
            false,
            false,
            glam::Vec2::new(0.0, 0.0),
            glam::Vec2::new(1600.0, 900.0),
            1.0,
            6000,
        );
        let spawn = |app: &mut App| {
            let mut rng = tr_core::UnifiedRandom::new(7);
            app.dust.new_dust(
                &mut rng,
                &ctx,
                &world,
                glam::Vec2::new(100.0, 100.0),
                1,
                1,
                227,
                0.0,
                0.0,
                0,
                tr_core::particles::Color::default(),
                1.0,
            )
        };
        // Blood OFF — the gate arms and the dangerous spawn is rewritten.
        app.settings.blood = false;
        app.sync_child_safety(None);
        assert!(!app.dust.child_safety.disabled, "the gate armed");
        let idx = spawn(&mut app);
        assert_ne!(idx, tr_core::particles::DUST_SENTINEL);
        let d = app.dust.slot(idx);
        assert!(
            !d.active || d.dust_type != 227,
            "the dangerous blood type was rewritten (re-type 16 or deactivation)"
        );
        // Blood ON — the vanilla default: the gate is skipped.
        app.settings.blood = true;
        app.sync_child_safety(None);
        assert!(app.dust.child_safety.disabled, "the gate skipped");
        let idx = spawn(&mut app);
        assert_ne!(idx, tr_core::particles::DUST_SENTINEL);
        let d = app.dust.slot(idx);
        assert!(d.active && d.dust_type == 227, "the blood type untouched");
    }

    use super::*;
    use crate::*;

    // A7 moved `App`/`NetRole` and their satellite types into `crate::app`
    // (and the render/rng modules); the crate-root glob no longer carries
    // them, so the headless-App fixture imports them directly.
    use crate::app::{App, NamedRngs, NetRole};
    use crate::item::{EMPTY_SLOT, HOTBAR};
    use crate::rain::Rain;
    use crate::render::debug::{DebugCache, StatsAcc};
    use crate::render::entities::NpcAssets;
    use crate::render::sky::SkyAssets;
    use crate::render::tiles::{DrawScratch, TileDrawStats};
    use crate::world_sim::step::FixedStepper;
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::time::Instant;
    use tr_core::World;
    use tr_core::lighting::{LightMap, LightMode};
    use tr_core::liquid::LiquidSystem;

    use crate::menu::Page as P;

    /// W4-d85 row 10 — `UIReportsPage.GoBackClick` (`:210-215`): the
    /// parked front screen returns; a legacy-page open returns the page.
    #[test]
    fn w4_d85_the_reports_back_returns_the_parked_state() {
        let state = ReportsState {
            reports: Vec::new(),
            scroll: 0.0,
            back_front: Some(FrontScreen::WorldSelect),
            back_page: None,
            back_faded: false,
            ever_attached: false,
        };
        let (front, backup, page) = next_flow_state(
            Some(FrontScreen::Reports(Box::new(state))),
            None,
            None,
            FlowClick::ReportsBack,
        );
        assert_eq!(front, Some(FrontScreen::WorldSelect));
        assert!(backup.is_none());
        assert!(page.is_none());
        // The legacy-page arm (`_menuIdToGoBackTo`).
        let state = ReportsState {
            reports: Vec::new(),
            scroll: 0.0,
            back_front: None,
            back_page: Some(P::Main),
            back_faded: false,
            ever_attached: false,
        };
        let (front, _, page) = next_flow_state(
            Some(FrontScreen::Reports(Box::new(state))),
            None,
            None,
            FlowClick::ReportsBack,
        );
        assert!(front.is_none());
        assert_eq!(page, Some(P::Main));
    }

    /// W4-d85 row 10 — the Back panel's hit box at 1600x900
    /// (`UIReportsPage.cs:126-134`: W 240 centred, y 805..855).
    #[test]
    fn w4_d85_the_reports_back_click_routes() {
        let state = ReportsState {
            reports: Vec::new(),
            scroll: 0.0,
            back_front: Some(FrontScreen::WorldSelect),
            back_page: None,
            back_faded: false,
            ever_attached: false,
        };
        let front = FrontScreen::Reports(Box::new(state));
        let mut app = flow_app(Some(front.clone()), vec![], vec![]);
        let screen = Vec2::new(1600.0, 900.0);
        assert_eq!(
            front.click(&mut app, screen, Vec2::new(800.0, 820.0), false, None),
            Some(FlowClick::ReportsBack)
        );
        assert_eq!(front.click(&mut app, screen, Vec2::new(800.0, 400.0), false, None), None);
    }

    /// W4-d85 FINAL — the indicator's notify → click → open chain
    /// (`IssueReportsIndicator.cs:20-25/:64-68` → `Main.OpenReportsMenu`):
    /// the notify latches the show + plays the cue, the hovered click opens
    /// the reports page over the parked menu and hides the indicator; an
    /// unhovered or hidden click does nothing.
    #[test]
    fn w4_d85_the_indicator_click_opens_the_reports_and_hides() {
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = Some(menu::Menu::new(app.settings.clone(), "p".into()));
        // The notify: the latch + the cue (the played-count seam).
        let before = app.audio.played_count();
        app.issue_report_notify();
        assert!(app.issue_indicator.should_be_showing);
        assert_eq!(app.audio.played_count(), before + 1, "the notify cue played");
        // The percent must be up for the button to draw/click — one drawn
        // frame's tick (`Draw`, `:48`).
        assert!(!app.issue_indicator_click(), "percent 0 — nothing draws yet");
        app.issue_indicator.tick_draw();
        assert_eq!(app.issue_indicator.display_up_percent, 1.0);
        // The slid-in centre at the headless 1280x720: (1240, 640). The
        // headless Lookups carry no sheet, so the hit box is absent — pin
        // a 34x34 sheet stand-in for the geometry (the retail size is
        // decoded at runtime; the box maths is size-driven).
        app.lookups.ui_issue_button = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 34,
            height: 34,
            plain_frame: (0, 0),
        });
        app.mouse_pos = Vec2::new(640.0, 360.0);
        assert!(!app.issue_indicator_click(), "off the button — no open");
        assert!(app.menu.is_some(), "the menu stays live");
        app.mouse_pos = Vec2::new(1240.0, 640.0);
        assert!(app.issue_indicator_click(), "the hovered click lands");
        assert!(matches!(app.front, Some(FrontScreen::Reports(_))), "the reports page opened");
        assert!(app.menu.is_none(), "the menu parked (OpenReportsMenu's 888)");
        assert!(!app.issue_indicator.should_be_showing, "Hide ran");
        assert_eq!(app.issue_indicator.display_up_percent, 0.0, "the percent snapped");
        // The Back target is the parked menu page (`_menuIdToGoBackTo`).
        let Some(FrontScreen::Reports(state)) = app.front.as_ref() else {
            panic!("the reports page is live");
        };
        assert!(state.back_front.is_none());
        assert_eq!(state.back_page, Some(menu::Page::Main));
    }

    /// W4-d85 FINAL — the indicator over a FRONT screen (`DrawMenu`'s tail
    /// draws at `DrawMenu`'s tail, `Main.cs:53272`, after `MenuUI.Draw`): the click opens
    /// the reports page with the live screen as the parked Back target
    /// (`OpenReportsMenu`'s `Main.MenuUI.CurrentState`).
    #[test]
    fn w4_d85_the_indicator_over_a_front_screen_parks_it_as_back() {
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![]);
        app.issue_report_notify();
        app.issue_indicator.tick_draw();
        app.lookups.ui_issue_button = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 34,
            height: 34,
            plain_frame: (0, 0),
        });
        app.mouse_pos = Vec2::new(1240.0, 640.0);
        assert!(app.issue_indicator_click());
        let Some(FrontScreen::Reports(state)) = app.front.as_ref() else {
            panic!("the reports page opened over the front screen");
        };
        assert_eq!(state.back_front, Some(FrontScreen::WorldSelect));
        assert!(state.back_page.is_none());
        // The in-world regime (no menu, no front) never draws the indicator —
        // `DrawMenu` does not run (`if (gameMenu)`, `Main.cs:63822`).
        let mut app = flow_app(None, vec![], vec![]);
        app.issue_report_notify();
        app.issue_indicator.tick_draw();
        app.lookups.ui_issue_button = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 34,
            height: 34,
            plain_frame: (0, 0),
        });
        app.mouse_pos = Vec2::new(1240.0, 640.0);
        assert!(!app.issue_indicator_click(), "no menu regime — no click");
        assert!(app.front.is_none());
    }

    /// c1189/c1190 — the indicator opens on the HELD `Main.mouseLeft`
    /// (`IssueReportsIndicator.Draw`, `:60-70`), not only on the press edge.
    #[test]
    fn the_indicator_held_click_opens_while_left_is_held() {
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![]);
        app.issue_report_notify();
        app.issue_indicator.tick_draw();
        app.lookups.ui_issue_button = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 34,
            height: 34,
            plain_frame: (0, 0),
        });
        app.mouse_pos = Vec2::new(1240.0, 640.0);
        assert!(!app.issue_indicator_held_click(), "not held — no open");
        app.mouse_down = true;
        assert!(app.issue_indicator_held_click(), "held over the button opens");
        assert!(matches!(app.front, Some(FrontScreen::Reports(_))));
        assert!(!app.issue_indicator.should_be_showing, "Hide ran");
    }

    /// W4-d85 rows 11-12 — the Advanced-tab hops carry the draft through:
    /// base → Advanced (`ClickAdvancedSeedMenu`), Advanced → base
    /// (`GoBack`), Advanced → seeds list → Advanced.
    #[test]
    fn w4_d85_the_advanced_hops_carry_the_draft() {
        let mut draft = ui::world_creation::NewWorldDraft::new(0, 0);
        draft.seed = "fortheworthy".into();
        draft.toggle_seed_option(tr_core::seeds::SeedOptionId::Drunk);
        let (front, _, _) = next_flow_state(
            Some(FrontScreen::WorldCreation(draft.clone())),
            None,
            None,
            FlowClick::WorldAdvancedOpen,
        );
        assert_eq!(front, Some(FrontScreen::WorldCreationAdvanced(draft.clone())));
        // The seeds-list hop.
        let (front, _, _) = next_flow_state(front, None, None, FlowClick::SecretSeedsOpen);
        let Some(FrontScreen::SecretSeedsList(state)) = front.clone() else {
            panic!("the seeds list opened");
        };
        assert_eq!(state.draft, draft);
        assert_eq!(state.scroll, 0.0);
        // Back to the Advanced tab, then to the base screen.
        let (front, _, _) = next_flow_state(front, None, None, FlowClick::SecretSeedsBack);
        assert_eq!(front, Some(FrontScreen::WorldCreationAdvanced(draft.clone())));
        let (front, _, _) = next_flow_state(front, None, None, FlowClick::WorldAdvancedBack);
        assert_eq!(front, Some(FrontScreen::WorldCreation(draft)));
    }

    /// L2-2 — the Advanced tab's randomize icon is a `GroupOptionButton`
    /// (`LeftMouseDown` → 12, `UIWorldCreationAdvanced.cs:406-419`,
    /// `GroupOptionButton.cs:253-256`) and the seed plate's
    /// `OpenSeedInputMenu` plays 10 (`UIWorldCreation.cs:706-712`). Both were
    /// silent in the port.
    #[test]
    fn l2_2_the_advanced_randomize_and_seed_play_their_cues() {
        let mut app = flow_app(None, vec![], vec![]);
        let draft = ui::world_creation::NewWorldDraft::new(0, 0);
        let front = FrontScreen::WorldCreationAdvanced(draft);
        app.front = Some(front.clone());
        let (sw, sh) = app.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let root = ui::world_creation_advanced::root_rect(screen);
        let info = ui::world_creation_advanced::info_rect(
            &ui::world_creation_advanced::panel_rect(&root),
        );
        // Randomize icon → one 12.
        let before = app.audio.played_count();
        assert_eq!(
            front.click(
                &mut app,
                screen,
                centre(ui::world_creation_advanced::random_rect(&info)),
                false,
                None,
            ),
            None
        );
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the randomize icon's GroupOptionButton tick"
        );
        // Seed plate → 10 + the keyboard opens over the Advanced tab.
        let before = app.audio.played_count();
        assert_eq!(
            front.click(
                &mut app,
                screen,
                centre(ui::world_creation_advanced::seed_plate_rect(&info)),
                false,
                None,
            ),
            None
        );
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "OpenSeedInputMenu's sound 10"
        );
        assert!(matches!(app.front, Some(FrontScreen::Keyboard(_))));
    }

    /// L2-3 / A08-0210 — the secret-seeds cell is a `GroupOptionButton` whose
    /// `LeftMouseDown` plays 12 on the PRESS (`UIWorldCreationAdvanced.cs:
    /// 172-193`, `GroupOptionButton.cs:253-257`), while its handler
    /// `SecretSeedButton_OnLeftClick` (`:207-212`) is an `OnLeftClick`: the
    /// second 12 and the list hop fire on the RELEASE over the pressed cell
    /// (`UserInterface.cs:247-253`). The hop must NOT fall through to the
    /// generic `Menu_Open` (10).
    #[test]
    fn a08_0210_secret_seeds_button_plays_tick_on_press_and_opens_on_release() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut draft = ui::world_creation::NewWorldDraft::new(0, 0);
        draft.secret_texts.push("secret".into());
        let front = FrontScreen::WorldCreationAdvanced(draft);
        app.front = Some(front.clone());
        let (sw, sh) = app.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let root = ui::world_creation_advanced::root_rect(screen);
        let info = ui::world_creation_advanced::info_rect(
            &ui::world_creation_advanced::panel_rect(&root),
        );
        let list = ui::world_creation_advanced::list_rect(&info);
        let rect = ui::world_creation_advanced::secret_rect(
            &list,
            tr_core::seeds::OPTION_TABLE.len(),
        );
        // Press edge (`OnLeftMouseDown`): one 12 from the button, no hop.
        let before = app.audio.played_count();
        assert_eq!(
            front.click(&mut app, screen, centre(rect), false, None),
            None,
            "the press never opens the list (OnLeftClick fires on release)"
        );
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "one 12 from the button's LeftMouseDown on the press"
        );
        // Full press → release pair through the pointer machine: the release
        // over the pressed cell raises ClickEvent(lastDown) and opens the list
        // with the handler's second 12, never the generic Menu_Open 10.
        app.front = Some(front);
        app.pointer.tick(300.0);
        app.mouse_pos = centre(rect);
        let hit = app.front_hit();
        assert_eq!(hit, Some(WCA_SECRET_SEEDS));
        let before = app.audio.played_count();
        app.pointer_event =
            app.pointer
                .press_at(1000.0, ui::pointer::PointerButton::Left, hit, None);
        assert_eq!(app.pointer_event, Some(ui::pointer::PointerEvent::Down));
        app.handle_front_click();
        assert_eq!(app.audio.played_count(), before + 1, "press 12");
        assert!(
            matches!(app.front, Some(FrontScreen::WorldCreationAdvanced(_))),
            "the press leaves the Advanced tab live"
        );
        app.pointer_event = app.pointer.release_at_live(
            1050.0,
            ui::pointer::PointerButton::Left,
            centre(rect),
            hit,
            None,
        );
        assert_eq!(app.pointer_event, Some(ui::pointer::PointerEvent::Click));
        app.handle_front_release_click();
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "the release handler's 12 — never the generic Menu_Open 10"
        );
        assert!(matches!(app.front, Some(FrontScreen::SecretSeedsList(_))));
    }

    /// L2-5 — the virtual keyboard honours `Main.GetInputText`'s Ctrl+Z
    /// clear (`Main.cs:20309-20314`) instead of only the printable/backspace
    /// edges. (The copy/paste halves ride the same `ui::clipboard` bridge as
    /// the creator buttons and are exercised by the binding tests.)
    #[test]
    fn l2_5_the_keyboard_text_shortcuts_edit_the_box() {
        let mut app = flow_app(None, vec![], vec![]);
        app.open_keyboard(
            ui::keyboard::Request {
                label: "Name".into(),
                initial: "abc".into(),
                allow_empty: true,
                max_length: 20,
                context: ui::keyboard::Context::Text,
            },
            FrontScreen::WorldSelect,
        );
        // c1183: the dead `front_keyboard_shortcut` duplicate is deleted; the
        // live path is `front_keyboard_input` -> `KeyboardState::get_input_text`
        // (`Main.GetInputText`, `Main.cs:20309-20314`).
        let before = app.audio.played_count();
        let keys = ui::keyboard::InputKeys {
            control: true,
            z_pressed: true,
            ..Default::default()
        };
        let Some(FrontScreen::Keyboard(s)) = app.front.as_mut() else {
            panic!("the keyboard is live");
        };
        let (_, copy) = s.state.get_input_text(&keys, "", false);
        assert!(copy.is_none());
        assert!(s.state.text.is_empty(), "Ctrl+Z clears the box");
        // The edit pass runs without a per-key cue.
        assert_eq!(app.audio.played_count(), before);
    }

    /// The front-screen single click is a **release** action: the C#
    /// `ClickEvent` fires only after `lastDown.ContainsPoint(MousePosition)`
    /// (`UI/UserInterface.cs:249-252`). The press alone must not launch the world.
    #[test]
    fn w5_front_play_activates_on_release_not_press() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        open_world_select(&mut app, vec![world_entry("W1")]);
        frames(&mut app, 13);
        let (_, l, _) = world_screen(&app);
        let play = centre(ui::world_select::card_layout(l.list, 0, false).play);
        app.mouse_pos = play;
        let hit = app.front_hit();
        let now = app.anim_time as f64 * 1000.0;
        let rect = app.front_press_rect(hit);
        app.pointer_event = app
            .pointer
            .press_at(now, ui::pointer::PointerButton::Left, hit, rect);
        assert_eq!(
            app.front,
            Some(FrontScreen::WorldSelect),
            "the press only arms the click; the C# activates on release"
        );
        let mouse = app.front_pointer();
        app.pointer_event = app.pointer.release_at(
            now + 50.0,
            ui::pointer::PointerButton::Left,
            mouse,
            hit,
        );
        assert_eq!(app.pointer_event, Some(ui::pointer::PointerEvent::Click));
        app.handle_front_click();
        assert_eq!(app.front, None, "the release click launches the world");
    }

    /// `UIWorldSelect.GoBackClick` (`:118-122`) and the Escape twin
    /// (`Initializers/UILinksInitializer.cs:2320-2322`): after Host & Play
    /// (`Main.menuMultiplayer == true`) the Back sets `menuMode = 12`, whose
    /// 1.4.6.2 arm (`Main.cs:52047-52054`) is a one-frame switch into the
    /// multiplayer character select (`menuMode = 1`), not a drawn page.
    #[test]
    fn w5_world_back_after_host_and_play_lands_on_the_character_select() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        app.front = Some(FrontScreen::WorldSelect);
        app.menu_server = true;
        app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldBack);
        assert!(
            matches!(app.front, Some(FrontScreen::CharSelect)),
            "menuMode 12 falls through to the multiplayer character select"
        );
        assert!(app.menu.is_none(), "no drawn multiplayer page");
        assert!(app.menu_server, "menuMultiplayer stays true");
        assert!(
            app.pending_mp_join,
            "mode 12 sets `_pendingCharacterSelect = OpenMPLobbyUI_SetJoinPage`"
        );
        // The next Play runs the pending callback: sound 10 + lobby Join page
        // (`SelectPlayer`, `Main.cs:68058-68063`), not the world select.
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(0));
        assert!(!app.pending_mp_join, "`SelectPlayer` clears the pending callback");
        assert!(app.front.is_none(), "the character select closes onto the lobby");
        assert_eq!(
            app.menu.as_ref().map(|m| m.page),
            Some(menu::Page::Multiplayer),
            "OpenMPLobbyUI_SetJoinPage opens the lobby Join page (stand-in, DEVIATION c0753)"
        );
    }

    /// A09-0012 / `Main.AutoHost` (`Main.cs:5429-5435`, `LaunchInitializer.cs:53-56`):
    /// `-host` only sets `menuMultiplayer`/`menuServer` and `menuMode = 1`
    /// (character select). It does not boot `net::Server` (that happens at
    /// `HostAndPlay` on the selected world) and does not skip the menu; after a
    /// character is played the menu_server flag routes to the world select.
    #[test]
    fn a09_0012_auto_host_only_arms_host_intent_and_char_select() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        assert!(matches!(app.net, NetRole::Off), "boot App has no listen server");
        app.apply_auto_host();
        assert!(app.menu_server, "menuMultiplayer/menuServer armed");
        assert!(!app.pending_mp_join, "ClearPendingPlayerSelectCallbacks");
        assert!(
            matches!(app.front, Some(FrontScreen::CharSelect)),
            "menuMode = 1 lands on the character select"
        );
        assert!(
            matches!(app.net, NetRole::Off),
            "AutoHost never starts net::Server by itself"
        );
        // CharPlay with the host intent live routes to the world select
        // (not the lobby Join page), where WorldPlay opens the host flow.
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(0));
        assert!(
            matches!(app.front, Some(FrontScreen::WorldSelect)),
            "host intent keeps the char select -> world select chain"
        );
        // Wiring pin: App::new no longer skips the menu for auto_host and no
        // longer boots the server itself.
        let src = include_str!("mod.rs");
        let skip = src.find("let skip_menu =").expect("skip_menu");
        let skip_end = skip + src[skip..].find(';').expect("skip_menu end");
        assert!(
            !src[skip..skip_end].contains("auto_host"),
            "auto_host must not force skip_menu"
        );
        assert!(
            !src.contains("net::Server::start(port, String::new())"),
            "App::new must not start the listen server for -host"
        );
        assert!(
            !src.contains("env::auto_host") && !src.contains("app.apply_auto_host()"),
            "App::new must not apply AutoHost (a swap_world rebuild would bounce back to CharSelect)"
        );
        let main_src = include_str!("../main.rs");
        assert!(
            main_src.contains("app.apply_auto_host()"),
            "the boot path applies AutoHost once"
        );
    }

    /// `UIWorldCreation.GoBack` (`UIWorldCreation.cs:669-678`) →
    /// `Main.OpenWorldSelectUI` (`Main.cs:53809-53818`): with
    /// `menuMultiplayer` live (`menu_server`, Host & Play) it calls
    /// `OpenMPLobbyUI()` (`menuMode = 888`, `_multiplayerLobby`) instead of
    /// the world select — the `Page::Multiplayer` stand-in here
    /// (DEVIATION c0753). Single-player Back stays on the world select.
    #[test]
    fn world_create_back_under_host_and_play_opens_the_lobby_stand_in() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        app.front = Some(FrontScreen::WorldCreation(
            ui::world_creation::NewWorldDraft::new(0, 0),
        ));
        app.menu_server = true;
        app.apply_front_flow(
            FrontScreen::WorldCreation(ui::world_creation::NewWorldDraft::new(0, 0)),
            FlowClick::WorldCreateBack,
        );
        assert!(app.front.is_none(), "the creator closes onto the lobby");
        assert_eq!(
            app.menu.as_ref().map(|m| m.page),
            Some(menu::Page::Multiplayer),
            "OpenWorldSelectUI's menuMultiplayer branch opens the lobby (stand-in, DEVIATION c0753)"
        );
        // Single-player: the same Back reopens the world select.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        app.front = Some(FrontScreen::WorldCreation(
            ui::world_creation::NewWorldDraft::new(0, 0),
        ));
        app.apply_front_flow(
            FrontScreen::WorldCreation(ui::world_creation::NewWorldDraft::new(0, 0)),
            FlowClick::WorldCreateBack,
        );
        assert!(matches!(app.front, Some(FrontScreen::WorldSelect)));
        assert!(app.menu.is_none());
    }

    /// Stale `host_pending` must not reopen HostPassword over an unrelated
    /// front screen: `ExitServerPasswordMenu` (`Main.cs:53419-53430`) only
    /// changes `menuMode` (no hidden pending flag).
    #[test]
    fn stale_host_pending_does_not_reopen_host_password() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        app.host_pending = true;
        app.host_world = Some(std::path::PathBuf::from("host-world.trwld"));
        app.front = Some(FrontScreen::WorldSelect);
        app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldBack);
        assert!(matches!(app.front, Some(FrontScreen::CharSelect)));
        assert!(
            !matches!(app.menu.as_ref().map(|m| m.page), Some(menu::Page::HostPassword)),
            "the stale park must not reopen HostPassword over CharSelect"
        );
    }

    /// L2-6 — the reports page's Back panel is a `FadedMouseOver` target
    /// (`UIReportsPage.cs:217-222`), so hovering it must answer a sounding
    /// hit for the loop's 12.
    #[test]
    fn l2_6_the_reports_back_panel_is_a_hover_target() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = Some(FrontScreen::Reports(Box::new(ReportsState {
            reports: Vec::new(),
            scroll: 0.0,
            back_front: None,
            back_page: None,
            back_faded: false,
            ever_attached: false,
        })));
        let (sw, sh) = app.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let back = ui::reports::back_rect(&ui::reports::container_rect(screen));
        app.mouse_pos = Vec2::new(back[0] + back[2] * 0.5, back[1] + back[3] * 0.5);
        assert_eq!(app.front_hit(), Some(4000));
        app.mouse_pos = Vec2::new(1.0, 1.0);
        assert_eq!(app.front_hit(), None, "off every element");
    }

    /// L2-8 — the secret-seeds Back restores the SAME Advanced instance
    /// (`UIWorldCreationAdvancedSecretSeedsList.cs:386-391`): its Everything
    /// glitch walker keeps its phase; opening the tab from the base creator
    /// still starts a fresh walker.
    #[test]
    fn l2_8_the_secret_seeds_back_keeps_the_advanced_glitch() {
        let mut app = flow_app(None, vec![], vec![]);
        let draft = ui::world_creation::NewWorldDraft::new(0, 0);
        let seeds = FrontScreen::SecretSeedsList(Box::new(SecretSeedsState {
            draft: draft.clone(),
            scroll: 0.0,
            tracked: Vec::new(),
            back_faded: false,
        }));
        app.front = Some(seeds.clone());
        app.world_advanced_glitch =
            ui::world_creation_advanced::EverythingGlitch { counter: 4, frame: 9, variation: 2 };
        app.apply_front_flow(seeds, FlowClick::SecretSeedsBack);
        assert_eq!(
            app.world_advanced_glitch,
            ui::world_creation_advanced::EverythingGlitch { counter: 4, frame: 9, variation: 2 },
            "the live instance's glitch phase survives the Back"
        );
        // A fresh open from the base creator rebuilds it at the ctor default.
        let base = FrontScreen::WorldCreation(draft);
        app.front = Some(base.clone());
        app.apply_front_flow(base, FlowClick::WorldAdvancedOpen);
        assert_eq!(
            app.world_advanced_glitch,
            ui::world_creation_advanced::EverythingGlitch::default(),
            "a new UIWorldCreationAdvanced starts the glitch at 0"
        );
    }

    /// L1-8 / L1-9 — world entry sets `instantBGTransitionCounter = 10`
    /// (`Main.cs:64270`, `Player.cs:37917`) and does NOT re-zero
    /// `Main.tileFrame`/`tileFrameCounter` (load-only defaults, not a
    /// world-entry write; `Main.cs:8393-8394` is the unrelated
    /// `tileLavaDeath` table).
    #[test]
    fn l1_8_l1_9_world_entry_arms_bg_instant_and_keeps_tile_frames() {
        let mut app = flow_app(None, vec![], vec![]);
        app.bg_instant = 2;
        app.tile_anim.tile_frame[4] = 7;
        app.tile_anim.tile_frame_counter[4] = 3;
        app.tile_anim.weather_vane_bobframe = 5;
        app.enter_loaded_world();
        assert_eq!(app.bg_instant, 10, "Main.cs:64270");
        assert_eq!(app.tile_anim.tile_frame[4], 7, "tileFrame is process state");
        assert_eq!(app.tile_anim.tile_frame_counter[4], 3);
        assert_eq!(app.tile_anim.weather_vane_bobframe, 5);
    }

    /// W4-d85 row 11 — an option click toggles through the draft and the
    /// Apply panel routes back; the seed plate opens the keyboard with
    /// the Advanced tab as the return target. Geometry at the headless
    /// 1280x720: root (390, 202, 500, 400), info (400, 210, 480, 278),
    /// list (424, 254, 432, 140).
    #[test]
    fn w4_d85_the_advanced_click_table_toggles_and_routes() {
        let draft = ui::world_creation::NewWorldDraft::new(0, 0);
        let front = FrontScreen::WorldCreationAdvanced(draft);
        let mut app = flow_app(Some(front.clone()), vec![], vec![]);
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        // Option 0 (Normal) centre (454, 287): toggling Normal off leaves
        // every option off (the subscriber re-derives Normal = all-off →
        // true, so the flip is a no-op — the C#'s own behaviour).
        let _ = front.click(&mut app, screen, Vec2::new(454.0, 287.0), false, None);
        // Option 2 (Drunk) centre: x = 424 + 372*2/5 + 30 = 602.8.
        let _ = front.click(&mut app, screen, Vec2::new(602.0, 287.0), false, None);
        let Some(FrontScreen::WorldCreationAdvanced(d)) = app.front.as_ref() else {
            panic!("the tab stays live");
        };
        assert!(d.options_enabled[2], "Drunk toggled on");
        assert!(!d.options_enabled[0], "Normal cleared");
        // Apply routes back (y = 202 + 400 - 93 = 509..559).
        assert_eq!(
            front.click(&mut app, screen, Vec2::new(640.0, 520.0), false, None),
            Some(FlowClick::WorldAdvancedBack)
        );
        // The seed plate opens the keyboard returning to the tab.
        let _ = front.click(&mut app, screen, Vec2::new(700.0, 220.0), false, None);
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the keyboard opened");
        };
        assert_eq!(session.tail, KeyboardTail::WorldSeed);
        assert!(matches!(session.back, Some(FrontScreen::WorldCreationAdvanced(_))));
    }

    /// A08-0409 — the seed keyboard opens through `Main.MenuUI.SetState`
    /// (`UserInterface.cs:290-299`): the hovered seed plate's `MouseOut` runs
    /// `ClearOptionDescription` (`UIWorldCreationAdvanced.cs:397-400`), so
    /// after the round trip the still-hovered plate shows "Info"
    /// (`UI.WorldDescriptionDefault_Title`) instead of the ctor's long
    /// `UI.WorldDescriptionDefault` title.
    #[test]
    fn a08_0409_seed_keyboard_cancel_clears_the_stuck_plate_title() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let screen = Vec2::new(1280.0, 720.0);
        let root = ui::world_creation_advanced::root_rect(screen);
        let info = ui::world_creation_advanced::info_rect(
            &ui::world_creation_advanced::panel_rect(&root),
        );
        let plate = ui::world_creation_advanced::seed_plate_rect(&info);
        let over_plate = Vec2::new(plate[0] + 30.0, plate[1] + 20.0);
        let mut draft = ui::world_creation::NewWorldDraft::new(0, 0);
        // The first hover ever is the seed plate (no `_Title` key): the title
        // stays at the ctor's long default.
        let (title, body) = ui::world_creation_advanced::hover_description(
            false,
            &root,
            over_plate,
            "-",
            &mut draft.advanced_hover,
        );
        assert_eq!(title, crate::lang::text("UI.WorldDescriptionDefault"));
        assert_eq!(body, crate::lang::text("UI.WorldDescriptionSeed"));
        let front = FrontScreen::WorldCreationAdvanced(draft);
        let mut app = flow_app(Some(front.clone()), vec![], vec![]);
        let _ = front.click(&mut app, screen, over_plate, false, None);
        assert!(
            matches!(app.front, Some(FrontScreen::Keyboard(_))),
            "the seed plate opens the keyboard"
        );
        app.keyboard_cancel();
        let Some(FrontScreen::WorldCreationAdvanced(d)) = app.front.as_mut() else {
            panic!("the Advanced tab returns");
        };
        let (title, body) = ui::world_creation_advanced::hover_description(
            false,
            &root,
            over_plate,
            "-",
            &mut d.advanced_hover,
        );
        assert_eq!(title, crate::lang::text("UI.WorldDescriptionDefault_Title"));
        assert_eq!(body, crate::lang::text("UI.WorldDescriptionSeed"));
    }

    #[test]
    fn the_flow_table_routes_every_front_hop() {
        // Char select Back -> menuMode 0 (`UICharacterSelect.cs:116-120`).
        let (front, backup, page) = next_flow_state(
            Some(FrontScreen::CharSelect),
            None,
            None,
            FlowClick::CharBack,
        );
        assert_eq!(
            (front.is_some(), backup.is_some(), page),
            (false, false, Some(P::Main))
        );
        // Play -> the world select (`Main.SelectPlayer`, `Main.cs:68049-68099`,
        // then mode 6 `Main.cs:50834-50836`).
        let (front, backup, page) = next_flow_state(
            Some(FrontScreen::CharSelect),
            None,
            None,
            FlowClick::CharPlay(0),
        );
        assert_eq!(
            (front, backup.is_some(), page.is_some()),
            (Some(FrontScreen::WorldSelect), false, false)
        );
        // Delete -> mode 5 clears the 888 state (`UICharacterListItem.cs:
        // 243-255`, `Main.cs:50766-50785`).
        let (front, backup, page) = next_flow_state(
            Some(FrontScreen::CharSelect),
            None,
            None,
            FlowClick::CharDelete(2),
        );
        assert_eq!(
            (front.is_some(), backup.is_some(), page),
            (false, false, Some(P::ConfirmDeletePlayer))
        );
        // World Back -> the char select (`UIWorldSelect.cs:118-122`, the
        // single-player arm of `menuMode = (!menuMultiplayer) ? 1 : 12`).
        let (front, backup, page) = next_flow_state(
            Some(FrontScreen::WorldSelect),
            None,
            None,
            FlowClick::WorldBack,
        );
        assert_eq!(
            (front, backup.is_some(), page.is_some()),
            (Some(FrontScreen::CharSelect), false, false)
        );
        // World Play launches: both sides close (the loading flow is out of
        // scope, spec §9.4).
        let (front, backup, page) = next_flow_state(
            Some(FrontScreen::WorldSelect),
            None,
            None,
            FlowClick::WorldPlay(0),
        );
        assert_eq!(
            (front.is_some(), backup.is_some(), page.is_some()),
            (false, false, false)
        );
        // World Delete -> mode 9 (`UIWorldListItem.cs:347-359`,
        // `Main.cs:51039-51056`).
        let (front, backup, page) = next_flow_state(
            Some(FrontScreen::WorldSelect),
            None,
            None,
            FlowClick::WorldDelete(1),
        );
        assert_eq!(
            (front.is_some(), backup.is_some(), page),
            (false, false, Some(P::ConfirmDeleteWorld))
        );
    }

    #[test]
    fn confirm_resolutions_reopen_their_screen() {
        // Mode 5: both branches reopen the char select (`Main.cs:50766-50785`).
        for click in [FlowClick::ConfirmYes, FlowClick::ConfirmNo] {
            let (front, backup, page) =
                next_flow_state(None, None, Some(P::ConfirmDeletePlayer), click);
            assert_eq!(front, Some(FrontScreen::CharSelect), "{click:?}");
            assert!((backup.is_none()) && page.is_none(), "{click:?}");
        }
        // Mode 9: the world select (`Main.cs:51039-51056`).
        for click in [FlowClick::ConfirmYes, FlowClick::ConfirmNo] {
            let (front, backup, page) =
                next_flow_state(None, None, Some(P::ConfirmDeleteWorld), click);
            assert_eq!(front, Some(FrontScreen::WorldSelect), "{click:?}");
            assert!((backup.is_none()) && page.is_none(), "{click:?}");
        }
        // Mode 40 Yes: the parked state drops and the char select reopens
        // (`BackupConfirmationState = null` + `OpenCharacterSelectUI`,
        // `Main.cs:50820-50825`).
        let (front, backup, page) = next_flow_state(
            None,
            Some(FrontScreen::CharSelect),
            Some(P::ConfirmDiscard),
            FlowClick::ConfirmYes,
        );
        assert_eq!(
            (front.is_some(), backup.is_some(), page.is_some()),
            (true, false, false)
        );
    }

    #[test]
    fn the_mode_40_no_branch_restores_the_exact_parked_screen() {
        // `Main.cs:50826-50832`: `menuMode = 888` +
        // `SetState(BackupConfirmationState)` — the parked value returns
        // untouched and the backup stays set (only the Yes branch nulls it,
        // `Main.cs:50822`; Review Focus 1's round-trip; `App.front_backup` is
        // the port's `BackupConfirmationState`). The creation screen joins
        // with Task 7: its draft/category/grab payload is exactly what
        // `GoBack` parks (`UICharacterCreation.cs:1242`).
        let mut creation = ui::char_creation::CreationState::new();
        creation.category = 4;
        creation.draft.name = "Zealot".into();
        creation.hsl_grab = 2;
        for parked in [
            FrontScreen::CharSelect,
            FrontScreen::WorldSelect,
            FrontScreen::CharCreation(creation),
            FrontScreen::WorldCreation(ui::world_creation::NewWorldDraft::new(1, 0)),
        ] {
            let (front, backup, page) = next_flow_state(
                None,
                Some(parked.clone()),
                Some(P::ConfirmDiscard),
                FlowClick::ConfirmNo,
            );
            assert_eq!(front, Some(parked.clone()), "the exact parked screen returns");
            assert_eq!(backup, Some(parked), "the backup stays set like C#");
            assert!(page.is_none());
        }
    }

    /// W4-g22 DOC-SWEEP wiring witness — a category click on the live
    /// creator plays ONE Menu_Tick (`Click_CharInfo`'s 12,
    /// `UICharacterCreation.cs:1295-1301` at `:1297`) and the category lands;
    /// a dead click on the panel plays nothing.
    #[test]
    fn doc_sweep_a_category_click_plays_one_tick() {
        let mut app = flow_app(
            Some(FrontScreen::CharCreation(ui::char_creation::CreationState::new())),
            Vec::new(),
            Vec::new(),
        );
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        // The Clothing category button (id 1).
        app.mouse_pos = centre(l.categories[1]);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 12 on the category");
        assert!(matches!(
            app.front,
            Some(FrontScreen::CharCreation(ref s)) if s.category == 1
        ));
        // A click on empty panel space is silent.
        app.mouse_pos = Vec2::new(l.panel[0] + 4.0, l.panel[1] + 4.0);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before, "a dead click is silent");
    }

    /// W4-g22 DOC-SWEEP wiring witness — the naming plate plays ONE
    /// Menu_Open (`Click_Naming`'s 10, `UICharacterCreation.cs:1681-1687` at
    /// `:1683`) and opens the keyboard; Back on a clean draft plays ONE
    /// Menu_Close (`GoBack`'s 11, `:1237-1249` at `:1239`) and returns to the
    /// char select — no second cue from the hop.
    #[test]
    fn doc_sweep_naming_and_back_play_their_own_cues_once() {
        let mut app = flow_app(
            Some(FrontScreen::CharCreation(ui::char_creation::CreationState::new())),
            Vec::new(),
            Vec::new(),
        );
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        app.mouse_pos = centre(l.info_name);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 10 on the name plate");
        assert!(matches!(app.front, Some(FrontScreen::Keyboard(_))));
        // Cancel back to the creator (the keyboard's own 11), then Back.
        app.keyboard_cancel();
        app.pointer.tick(300.0);
        app.mouse_pos = centre(l.back);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 11 on Back");
        assert!(matches!(app.front, Some(FrontScreen::CharSelect)));
    }

    /// W4-g22 DOC-SWEEP wiring witness — a difficulty row plays ONE
    /// Menu_Tick (`UIDifficultyButton.LeftMouseDown`, `UIDifficultyButton.cs:
    /// 82-87` at `:85`) and the pick lands; the randomize-player button plays
    /// ONE Menu_Tick (`Click_RandomizePlayer`, `UICharacterCreation.cs:1567-1569`
    /// at `:1569`).
    #[test]
    fn doc_sweep_difficulty_and_randomize_play_the_tick_counts() {
        let mut app = flow_app(
            Some(FrontScreen::CharCreation(ui::char_creation::CreationState::new())),
            Vec::new(),
            Vec::new(),
        );
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        // The Mediumcore row (display index 2 -> id 1, `UICharacterCreation.cs:
        // 899`; `DIFFICULTY_IDS = [3, 0, 1, 2]`).
        app.mouse_pos = centre(l.difficulty_buttons[2]);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 12 on the row");
        assert!(matches!(
            app.front,
            Some(FrontScreen::CharCreation(ref s)) if s.draft.difficulty == 1
        ));
        // The Clothing category's randomize button.
        app.mouse_pos = centre(l.categories[1]);
        front_press(&mut app);
        app.mouse_pos = centre(l.template_buttons[2]);
        let before = app.audio.played_count();
        front_press(&mut app);
        // `Click_RandomizePlayer` plays `:1569`, then the
        // `Click_CharClothStyle` tail `:1315`, then the one voice preview
        // (`UpdateSelectedGender` -> `PlayVoicePreview`, `:1332-1336`,
        // `:1539-1549`).
        assert_eq!(app.audio.played_count(), before + 3, "two 12s + voice");
    }

    /// W4-g22 DOC-SWEEP wiring witness — the creator's hover edge plays one
    /// Menu_Tick per enter through the loop's Bug-17 latch (`front_hit` now
    /// answers the creator's sounding elements), staying inside is silent,
    /// and re-entering after an exit plays again (the DrawSelf
    /// `_soundedHover` reset, `UIHairStyleButton.cs:51-53`).
    #[test]
    fn doc_sweep_creator_hover_edge_ticks_once_per_enter() {
        let mut app = flow_app(
            Some(FrontScreen::CharCreation(ui::char_creation::CreationState::new())),
            Vec::new(),
            Vec::new(),
        );
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        // The loop's cursor-moved path (`app/loop.rs`'s Bug-17 block):
        // drive the production `App::front_hover_tick` latch (gate included).
        let hover = |app: &mut App| {
            let hit = app.front_hit();
            app.front_hover_tick(hit);
        };
        app.mouse_pos = centre(l.categories[2]);
        let before = app.audio.played_count();
        hover(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one tick on enter");
        hover(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "no repeat inside");
        // Exit to the preview (silent), then re-enter: the latch re-arms.
        app.mouse_pos = centre(l.preview);
        hover(&mut app);
        app.mouse_pos = centre(l.categories[2]);
        hover(&mut app);
        assert_eq!(app.audio.played_count(), before + 2, "re-enter ticks again");
        // Moving to a DIFFERENT sounding element is a fresh enter.
        app.mouse_pos = centre(l.back);
        hover(&mut app);
        assert_eq!(app.audio.played_count(), before + 3, "a new element ticks");
        // c22138: a hair-grid button (id 20 + 1000) ticks TWICE on enter
        // (`UIImageButton.MouseOver` + `UIHairStyleButton.DrawSelf`).
        let before = app.audio.played_count();
        app.front_hover_tick(Some(1020));
        assert_eq!(app.audio.played_count(), before + 2, "hair button ticks twice");
    }

    /// W4-g22 DOC-SWEEP wiring witness — a size row on the live world
    /// creator plays ONE Menu_Tick (the GroupOptionButton 12) and the pick
    /// lands; the seed plate plays ONE Menu_Open (`OpenSeedInputMenu`'s 10,
    /// `UIWorldCreation.cs:706-712` at `:708`) and opens the keyboard; Back
    /// plays ONE Menu_Close (the hop's 11, `GoBack` `:674-678` at `:676`) —
    /// never doubled.
    #[test]
    fn doc_sweep_world_creator_rows_and_plates_play_once() {
        let mut app = flow_app(
            Some(FrontScreen::WorldCreation(ui::world_creation::NewWorldDraft::new(0, 0))),
            Vec::new(),
            Vec::new(),
        );
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let l = ui::world_creation::layout(Vec2::new(sw, sh), 0.0);
        app.mouse_pos = centre(l.size_buttons[2]);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 12 on the size row");
        assert!(matches!(
            app.front,
            Some(FrontScreen::WorldCreation(ref d)) if d.size == 2
        ));
        app.mouse_pos = centre(l.seed_plate);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 10 on the seed plate");
        assert!(matches!(app.front, Some(FrontScreen::Keyboard(_))));
        app.keyboard_cancel();
        app.pointer.tick(300.0);
        app.mouse_pos = centre(l.back);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 11 on Back, not two");
        assert!(matches!(app.front, Some(FrontScreen::WorldSelect)));
    }

    /// W4-g22 DOC-SWEEP witness — the seed submit's special-seed cue
    /// (`UIWorldCreation.cs:838`'s 24): a seed text resolving a generation
    /// option plays Chat ON TOP of the submit's 10; a plain text plays
    /// only the submit's 10.
    #[test]
    fn doc_sweep_special_seed_submit_plays_the_chat_cue() {
        for (text, extra) in [("for the worthy", 1u64), ("hello world", 0)] {
            let mut app = flow_app(
                Some(FrontScreen::WorldCreation(ui::world_creation::NewWorldDraft::new(0, 0))),
                Vec::new(),
                Vec::new(),
            );
            app.pointer.tick(300.0);
            let (sw, sh) = app.screen_size();
            let l = ui::world_creation::layout(Vec2::new(sw, sh), 0.0);
            app.mouse_pos = centre(l.seed_plate);
            front_press(&mut app);
            let Some(FrontScreen::Keyboard(s)) = app.front.as_mut() else {
                panic!("the seed keyboard opened");
            };
            ui::keyboard::write_str(&mut s.state, text);
            let before = app.audio.played_count();
            app.keyboard_submit();
            assert_eq!(
                app.audio.played_count(),
                before + 1 + extra,
                "seed {text:?}: the submit's 10 plus {extra} Chat"
            );
            assert!(matches!(
                app.front,
                Some(FrontScreen::WorldCreation(ref d)) if d.seed == text
            ));
        }
    }

    /// W4-g22 DOC-SWEEP wiring witness — the on-screen keyboard keys play
    /// ONE Menu_Tick each (`UIVirtualKeyboard.cs:251-252`/`594-602` TypeText,
    /// shift `:278-282`, backspace `:419-425`): a letter key, the shift
    /// toggle and backspace; the dead space outside the layer stays silent.
    #[test]
    fn doc_sweep_keyboard_keys_tick_once() {
        let mut app = flow_app(
            Some(FrontScreen::CharCreation(ui::char_creation::CreationState::new())),
            Vec::new(),
            Vec::new(),
        );
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let cl = ui::char_creation::layout(screen, 0.0);
        app.mouse_pos = centre(cl.info_name);
        front_press(&mut app);
        // The grid layer (the port's `ShowGamepadHints` = `TR_VK_GRID=1`):
        // every key carries a pointer hit id (`ui::keyboard::hit_element`),
        // so the production `front_press` path drives the clicks (c1255).
        app.vk_grid = true;
        let l = ui::keyboard::layout(screen, true, ui::keyboard::Context::Text);
        // `Click_Naming`'s `SetState` runs `ResetState` (`UserInterface.cs:299`),
        // arming the 200 ms click lockout (`:178`), so the key press inside
        // that window is swallowed (c1253/c1254).
        app.mouse_pos = centre(ui::keyboard::key_rect(l.grid_origin, 0, 0, 1));
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(
            app.audio.played_count(),
            before,
            "the 200 ms lockout swallows the key"
        );
        // Past the lockout the keys click through the pointer path.
        app.pointer.tick(300.0);
        // A letter key (0, 0).
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 12 on the key");
        // The shift toggle.
        app.mouse_pos = centre(ui::keyboard::key_rect(l.grid_origin, 0, 4, 1));
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 12 on shift");
        // Backspace.
        app.mouse_pos = centre(ui::keyboard::key_rect(l.grid_origin, 8, 4, 2));
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "one 12 on backspace");
        // Outside the layer: silent.
        app.mouse_pos = Vec2::new(10.0, 10.0);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(app.audio.played_count(), before);
    }

    /// W4-g22 DOC-SWEEP witness — the hover-sound census across the
    /// screens: the select card BODIES are silent (colour-only MouseOver),
    /// their buttons and Back/New sound; every creation/keyboard id the
    /// hit-tables answer sounds.
    #[test]
    fn doc_sweep_card_bodies_do_not_tick_but_buttons_do() {
        let players = vec![entry("Alpha", true)];
        let mut app = flow_app(Some(FrontScreen::CharSelect), players, Vec::new());
        use ui::select_hit as sh;
        assert!(!app.front_hit_sounds(sh::card_part(0, sh::PART_BODY)));
        assert!(app.front_hit_sounds(sh::card_part(0, sh::PART_PLAY)));
        assert!(app.front_hit_sounds(sh::card_part(0, sh::PART_FAVORITE)));
        assert!(app.front_hit_sounds(sh::card_part(0, sh::PART_RENAME)));
        assert!(app.front_hit_sounds(sh::card_part(0, sh::PART_DELETE)));
        assert!(app.front_hit_sounds(sh::BACK));
        assert!(app.front_hit_sounds(sh::NEW));
        // The world screen mirrors it.
        let mut app = flow_app(Some(FrontScreen::WorldSelect), Vec::new(), Vec::new());
        assert!(!app.front_hit_sounds(sh::card_part(3, sh::PART_BODY)));
        assert!(app.front_hit_sounds(sh::card_part(3, sh::PART_PLAY)));
        // The creation screens' tables list sounding elements only.
        let mut app = flow_app(
            Some(FrontScreen::CharCreation(ui::char_creation::CreationState::new())),
            Vec::new(),
            Vec::new(),
        );
        assert!(app.front_hit_sounds(1000));
        // The loop's edge with the gate: a card body enter plays nothing.
        let players = vec![entry("Alpha", true)];
        let mut app = flow_app(Some(FrontScreen::CharSelect), players, Vec::new());
        let (sw, sh2) = app.screen_size();
        let screen = Vec2::new(sw, sh2);
        let l = ui::char_select::resolved_layout(screen, app.front_header_w("Select Player"), 1);
        let c0 = ui::char_select::card_layout(l.list, 0);
        // A point inside the card but off every button (the name strip).
        app.mouse_pos = Vec2::new(c0.card[0] + c0.card[2] * 0.5, c0.card[1] + 4.0);
        let hit = app.front_hit();
        assert_eq!(hit, Some(ui::select_hit::card_part(0, ui::select_hit::PART_BODY)));
        let before = app.audio.played_count();
        app.front_hover_tick(hit);
        assert_eq!(app.audio.played_count(), before, "the body enter is silent");
    }

    #[test]
    fn pack_info_back_restores_the_exact_parent_screen() {
        // `UIResourcePackInfoMenu.GoBackClick` (`:170-173`): `SetState(
        // _resourceMenu)` — the parked parent returns verbatim, no re-list.
        // The selection screen lands with row 5; until then the mechanism is
        // pinned with a char-select back target (any `FrontScreen` rides the
        // same `back` slot).
        let parent = FrontScreen::CharSelect;
        let info = FrontScreen::ResourcePackInfo(Box::new(
            ui::resource_pack_info::PackInfoState {
                pack: None,
                scroll: 0.0,
                back: Some(Box::new(parent.clone())),
                back_faded: false,
            },
        ));
        let (front, backup, page) =
            next_flow_state(Some(info), None, None, FlowClick::PackInfoBack);
        assert_eq!(front, Some(parent), "the exact parent returns");
        assert!(backup.is_none() && page.is_none());
        // A missing back target is the C# `SetState(null)` (`:172`) — menuMode
        // 888 with a null UIState. DEVIATION (A08-0204): the port's result
        // `(None, None, None)` closes front and menu (the App reads it as the
        // in-game branch); only the synthetic TR_UI preset states reach this.
        let orphan = FrontScreen::ResourcePackInfo(Box::new(
            ui::resource_pack_info::PackInfoState::default(),
        ));
        let (front, _, page) =
            next_flow_state(Some(orphan), None, None, FlowClick::PackInfoBack);
        assert!(front.is_none() && page.is_none());
    }

    #[test]
    fn pack_selection_back_returns_to_the_parked_target_or_menu() {
        // `HandleBackButtonUsage` (`UIResourcePackSelectionMenu.cs:480-492`):
        // a null `_uiStateToGoBackTo` runs `menuMode = 0`; a parked target
        // (the hub) returns verbatim.
        let null_back = FrontScreen::ResourcePackSelection(Box::new(
            ui::resource_packs::PackSelectionState::new(),
        ));
        let (front, backup, page) =
            next_flow_state(Some(null_back), None, None, FlowClick::PackSelectionBack);
        assert!(front.is_none() && backup.is_none());
        assert_eq!(page, Some(P::Main), "the null target opens menuMode 0");
        // A parked char-select target (any FrontScreen rides the back slot;
        // the live openers park the row-1 hub).
        let mut state = ui::resource_packs::PackSelectionState::new();
        state.back = Some(Box::new(FrontScreen::CharSelect));
        let parked = FrontScreen::ResourcePackSelection(Box::new(state));
        let (front, _, page) =
            next_flow_state(Some(parked), None, None, FlowClick::PackSelectionBack);
        assert_eq!(front, Some(FrontScreen::CharSelect));
        assert!(page.is_none());
    }

    #[test]
    fn workshop_list_back_returns_to_the_parked_target_or_menu() {
        // `HandleBackButtonUsage` (`UIWorkshopSelectResourcePackToPublish.cs:
        // 109-113`): sound 11 + `SetState(_menuToGoBackTo)` — the parked
        // hub returns verbatim (the row-1 hub parks through the HubOpen*
        // rows; any FrontScreen rides the same back slot).
        let mut state = ui::workshop_publish::PublishPacksState::default();
        state.back = Some(Box::new(FrontScreen::CharSelect));
        let parked = FrontScreen::WorkshopPublishPacks(Box::new(state));
        let (front, backup, page) =
            next_flow_state(Some(parked), None, None, FlowClick::WorkshopListBack);
        assert_eq!(front, Some(FrontScreen::CharSelect));
        assert!(backup.is_none() && page.is_none());
        // A null target (synthetic — every live opener is the hub) is the
        // C# `SetState(null)` (`UIWorkshopSelectResourcePackToPublish.cs:112`)
        // — menuMode 888, null UIState, no `menuMode = 0` fallback.
        // DEVIATION (A08-0204): `(None, None, None)` closes front and menu,
        // which the App reads as the in-game branch; TR_UI presets only.
        let orphan = FrontScreen::WorkshopPublishPacks(Box::new(
            ui::workshop_publish::PublishPacksState::default(),
        ));
        let (front, backup, page) =
            next_flow_state(Some(orphan), None, None, FlowClick::WorkshopListBack);
        assert!(front.is_none() && backup.is_none() && page.is_none());
        // Row 3's twin (`UIWorkshopSelectWorldToPublish.cs:106-110`) rides
        // the same FlowClick and the same parked-target slot.
        let mut worlds = ui::workshop_publish::PublishWorldsState::default();
        worlds.back = Some(Box::new(FrontScreen::CharSelect));
        let parked = FrontScreen::WorkshopPublishWorlds(Box::new(worlds));
        let (front, backup, page) =
            next_flow_state(Some(parked), None, None, FlowClick::WorkshopListBack);
        assert_eq!(front, Some(FrontScreen::CharSelect));
        assert!(backup.is_none() && page.is_none());
        // Row 4's twin (`UIWorkshopWorldImport.cs:112-116`) rides the same
        // FlowClick and the same parked-target slot.
        let mut import = ui::workshop_publish::ImportWorldsState::default();
        import.back = Some(Box::new(FrontScreen::CharSelect));
        let parked = FrontScreen::WorkshopImportWorlds(Box::new(import));
        let (front, backup, page) =
            next_flow_state(Some(parked), None, None, FlowClick::WorkshopListBack);
        assert_eq!(front, Some(FrontScreen::CharSelect));
        assert!(backup.is_none() && page.is_none());
    }

    #[test]
    fn the_hub_openers_park_the_hub_and_back_restores_it() {
        // `Click_Open*` (`UIWorkshopHub.cs:128-174`): each opener parks the
        // live hub as the new screen's back target; the lists' Back
        // (`WorkshopListBack`) restores it verbatim.
        let hub = FrontScreen::WorkshopHub(Box::new(ui::workshop_hub::HubState::default()));
        for click in [
            FlowClick::HubOpenImport,
            FlowClick::HubOpenPublishWorlds,
            FlowClick::HubOpenPublishPacks,
            FlowClick::HubOpenUsePacks,
        ] {
            let (front, backup, page) =
                next_flow_state(Some(hub.clone()), None, None, click);
            assert!(backup.is_none() && page.is_none());
            let back_target = match &front {
                Some(FrontScreen::WorkshopImportWorlds(s)) => s.back.as_deref(),
                Some(FrontScreen::WorkshopPublishWorlds(s)) => s.back.as_deref(),
                Some(FrontScreen::WorkshopPublishPacks(s)) => s.back.as_deref(),
                Some(FrontScreen::ResourcePackSelection(s)) => s.back.as_deref(),
                other => panic!("{click:?} opened {other:?}"),
            };
            assert_eq!(back_target, Some(&hub), "the exact hub parks");
            // The list Back restores the hub verbatim (the selection
            // screen's Back rides PackSelectionBack).
            let back_click = if matches!(front, Some(FrontScreen::ResourcePackSelection(_))) {
                FlowClick::PackSelectionBack
            } else {
                FlowClick::WorkshopListBack
            };
            let (front, _, page) = next_flow_state(front, None, None, back_click);
            assert_eq!(front, Some(hub.clone()));
            assert!(page.is_none());
        }
        // `HandleBackButtonUsage` (`:329-339`): the null target (the menu
        // row's ctor) closes to menuMode 0; a parked target returns.
        let (front, _, page) =
            next_flow_state(Some(hub.clone()), None, None, FlowClick::WorkshopHubBack);
        assert!(front.is_none());
        assert_eq!(page, Some(P::Main));
        let parked_hub = FrontScreen::WorkshopHub(Box::new(ui::workshop_hub::HubState {
            back: Some(Box::new(FrontScreen::CharSelect)),
            ..Default::default()
        }));
        let (front, _, page) =
            next_flow_state(Some(parked_hub), None, None, FlowClick::WorkshopHubBack);
        assert_eq!(front, Some(FrontScreen::CharSelect));
        assert!(page.is_none());
    }

    /// K9-6: `PublishButtonClick_ImportWorldToLocalFiles`
    /// (`UIWorkshopPublishWorldListItem.cs:74-80`) opens the publish-info
    /// form over the live select screen; the form's Back/Publish restore the
    /// exact select screen (`_previousUIState`, `AWorkshopPublishInfoState.cs:
    /// 597-606` + subclass `:27-35`).
    #[test]
    fn the_publish_form_opens_over_the_select_screen_and_returns() {
        let mut worlds = ui::workshop_publish::PublishWorldsState::default();
        worlds.worlds = vec![world_entry("My World")];
        let select = FrontScreen::WorkshopPublishWorlds(Box::new(worlds));
        let (front, backup, page) = next_flow_state(
            Some(select.clone()),
            None,
            None,
            FlowClick::WorkshopPublishInfo(
                ui::workshop_publish_info::PublishedObjectKind::World,
                0,
            ),
        );
        assert!(backup.is_none() && page.is_none());
        let Some(FrontScreen::WorkshopPublishInfo { state, back }) = &front else {
            panic!("the form opens: {front:?}");
        };
        assert_eq!(state.display_name(), "My World");
        assert_eq!(state.tags.len(), ui::workshop_publish_info::WORLD_TAGS.len());
        assert_eq!(state.option_publicity, ui::workshop_publish_info::WorkshopItemPublicSettingId::Public);
        assert_eq!(back.as_deref(), Some(&select), "the select screen parks");
        // Back re-enters the parked select screen; its `OnActivate`
        // (`UIWorkshopSelect*ToPublish.cs:125-128`) re-lists like the C#.
        let (restored, _, page) =
            next_flow_state(front.clone(), None, None, FlowClick::WorkshopPublishInfoBack);
        assert_eq!(restored, Some(select.clone()));
        assert!(page.is_none());
        // Publish returns the same target (the no-Steam gate drops only the
        // Steam call; the C# return is unconditional).
        let (restored, _, page) =
            next_flow_state(front, None, None, FlowClick::WorkshopPublishInfoPublish);
        assert_eq!(restored, Some(select));
        assert!(page.is_none());
        // A null previous state closes menuMode 0 on Back
        // (`AWorkshopPublishInfoState.cs:599-602`).
        let orphan = FrontScreen::WorkshopPublishInfo {
            state: Box::new(ui::workshop_publish_info::WorkshopPublishInfoState::new(
                ui::workshop_publish_info::PublishedObjectKind::ResourcePack,
                Some("Pack".into()),
                false,
                Vec::new(),
                None,
            )),
            back: None,
        };
        let (front, _, page) =
            next_flow_state(Some(orphan.clone()), None, None, FlowClick::WorkshopPublishInfoBack);
        assert!(front.is_none());
        assert_eq!(page, Some(P::Main));
        // A08-0212 — Publish with a null previous state is `menuMode = 888`
        // + `SetState(null)` (`GoToPublishConfirmation`), never menuMode 0:
        // the port's A08-0204 `(None, None, None)` leaves no page.
        let (front, _, page) = next_flow_state(
            Some(orphan),
            None,
            None,
            FlowClick::WorkshopPublishInfoPublish,
        );
        assert!(front.is_none());
        assert!(page.is_none(), "Publish must not open the main menu");
    }

    /// A08-0212 — `GoToPublishConfirmation` (`WorkshopPublishInfoStateForWorld
    /// .cs:27-35`, `WorkshopPublishInfoStateForResourcePack.cs:27-35`) sets
    /// `menuMode = 888` + `SetState(_previousUIState)` unconditionally, while
    /// only `HandleBackButtonUsage` (`AWorkshopPublishInfoState.cs:597-606`)
    /// has the `menuMode = 0` null branch. The two flow clicks must not share
    /// one handler: a null-back Publish is silent-empty, not `Page::Main`.
    #[test]
    fn a08_0212_publish_with_null_back_does_not_open_the_main_menu() {
        let orphan = FrontScreen::WorkshopPublishInfo {
            state: Box::new(ui::workshop_publish_info::WorkshopPublishInfoState::new(
                ui::workshop_publish_info::PublishedObjectKind::World,
                Some("W".into()),
                false,
                Vec::new(),
                None,
            )),
            back: None,
        };
        let (front, backup, page) = next_flow_state(
            Some(orphan.clone()),
            None,
            None,
            FlowClick::WorkshopPublishInfoPublish,
        );
        assert!(front.is_none() && backup.is_none() && page.is_none());
        let (front, backup, page) =
            next_flow_state(Some(orphan), None, None, FlowClick::WorkshopPublishInfoBack);
        assert!(front.is_none() && backup.is_none());
        assert_eq!(page, Some(P::Main), "Back keeps its menuMode 0 null arm");
    }

    /// A08-0213 — while Ctrl is held without Alt, `Main.GetInputText` skips
    /// the key loop (`Main.cs:20309-20358`) and `WritingText` clears the
    /// scanned keyboard keys (`PlayerInput.cs:1516-1519`): Ctrl+Escape (the
    /// default Inventory key) must keep the virtual keyboard open. The mouse
    /// path (`key_mouse`) keeps its `MouseKeys` (`:1520-1521`).
    #[test]
    fn a08_0213_keyboard_ctrl_does_not_cancel() {
        assert!(!keyboard_back_cancels(true, false, true), "Ctrl+Escape stays");
        assert!(keyboard_back_cancels(true, false, false), "plain Escape cancels");
        assert!(
            keyboard_back_cancels(true, true, true),
            "a mouse Inventory press still cancels under Ctrl"
        );
        assert!(!keyboard_back_cancels(false, false, false));
        let src = include_str!("flow.rs");
        let body = src
            .split("fn screen_key(")
            .nth(1)
            .expect("the shared front key body");
        let kb_arm = body
            .split("FrontScreen::Keyboard(_) => {")
            .nth(1)
            .expect("the keyboard key arm")
            .split("FrontScreen::WorldLoad(_) => {")
            .next()
            .expect("the keyboard arm end");
        assert!(
            kb_arm.contains("keyboard_back_cancels(back, event.is_none(), ctrl_only)"),
            "the keyboard Back must pass through the Ctrl-only gate"
        );
        assert!(
            !kb_arm.contains("if back {\n                    front_keyboard_cancel"),
            "the old ungated Back cancel must be gone"
        );
    }

    /// A08-0214 — once F5 opens `UIWorldGenDebug`
    /// (`UIWorldGenDebug.cs:847-852` swaps the state), `UIWorldLoad.Update`
    /// stops: Inventory only sets `Controller.QueuedAbort` (`:1241-1244`),
    /// with no sound 11 (`UIWorldLoad.cs:54-58`).
    #[test]
    fn a08_0214_worldgen_debug_inventory_abort_is_silent() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let dir = std::env::temp_dir().join(format!("tr-a08-0214-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let opts = tr_core::worldgen::GenOptions {
            name: "dbg".into(),
            width: 512,
            height: 512,
            seed: 7,
            ..Default::default()
        };
        let seed_text = opts.seed.to_string();
        let job = crate::app::worldgen_job::WorldGenJob::spawn(
            opts,
            dir.join("dbg.trwld"),
            ui::world_load::WorldLoadFlags::default(),
            false,
            false,
            seed_text,
        );
        app.world_gen_job = Some(job);
        app.enter_front(FrontScreen::WorldLoad(Box::new(
            ui::world_load::WorldLoadState::new(),
        )));
        app.worldgen_debug_toggle();
        assert!(app.worldgen_debug_open);
        let before = app.audio.played_count();
        app.worldgen_debug_queue_abort();
        assert!(app.world_gen_job.as_ref().unwrap().queued_abort());
        assert_eq!(
            app.audio.played_count(),
            before,
            "UIWorldGenDebug has no `SoundEngine.PlaySound(11)`"
        );
        if let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() {
            assert!(state.queued_abort, "the screen flag mirrors the controller");
        }
        // A second call is the `!QueuedAbort` no-op.
        app.worldgen_debug_queue_abort();
        assert_eq!(app.audio.played_count(), before);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        loop {
            app.update_world_load();
            if app.world_gen_job.is_none() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the worker must finish");
            std::thread::yield_now();
        }
        assert_eq!(app.front, Some(FrontScreen::WorldSelect));
        let _ = std::fs::remove_dir_all(&dir);
        // Source guard: the WorldLoad key arm checks the open overlay before
        // the `UIWorldLoad.Update` abort/cursor path.
        let src = include_str!("flow.rs");
        let body = src
            .split("fn screen_key(")
            .nth(1)
            .expect("the shared front key body");
        let arm = body
            .split("FrontScreen::WorldLoad(_) => {")
            .nth(1)
            .expect("the world load key arm")
            .split("FrontScreen::Reports(_) => {")
            .next()
            .expect("the world load arm end");
        let dbg_pos = arm
            .find("if app.worldgen_debug_open")
            .expect("the debug overlay branch");
        let abort_pos = arm
            .find("app.world_load_queue_abort()")
            .expect("the loading screen abort arm");
        assert!(dbg_pos < abort_pos);
        assert!(arm.contains("app.worldgen_debug_queue_abort()"));
    }

    /// A08-0215 — the loading screen's `UsedMovementKey` rows come from the
    /// active `InputMode.KeyboardUI` profile (`PlayerInput.cs:1506-1510`),
    /// not the gameplay Keyboard table.
    #[test]
    fn a08_0215_world_load_movement_keys_use_keyboard_ui() {
        let mut app = flow_app(None, vec![], vec![]);
        // Defaults: KeyboardUI rows carry W/S/A/D + arrows.
        assert!(world_load_movement_key(&app, KeyCode::KeyW));
        assert!(world_load_movement_key(&app, KeyCode::ArrowUp));
        let sel = app.ingame_options.controls.registry.selected.clone();
        let kb = crate::input_profiles::InputMode::Keyboard.slot().unwrap();
        let kui = crate::input_profiles::InputMode::KeyboardUi.slot().unwrap();
        {
            let profile = app
                .ingame_options
                .controls
                .registry
                .profiles
                .iter_mut()
                .find(|p| p.name == sel)
                .expect("the selected profile");
            profile.input_modes[kb].get_mut("Up").unwrap().clear();
            profile.input_modes[kb].get_mut("Up").unwrap().push("I".into());
        }
        assert!(
            world_load_movement_key(&app, KeyCode::KeyW),
            "the KeyboardUI Up row is still W"
        );
        assert!(
            !world_load_movement_key(&app, KeyCode::KeyI),
            "the gameplay Keyboard row is not read on the loading screen"
        );
        {
            let profile = app
                .ingame_options
                .controls
                .registry
                .profiles
                .iter_mut()
                .find(|p| p.name == sel)
                .expect("the selected profile");
            profile.input_modes[kui].get_mut("Up").unwrap().clear();
            profile.input_modes[kui].get_mut("Up").unwrap().push("I".into());
        }
        assert!(world_load_movement_key(&app, KeyCode::KeyI));
        assert!(!world_load_movement_key(&app, KeyCode::KeyW));
        assert!(!world_load_movement_key(&app, KeyCode::KeyP));
    }

    /// A08-0216 — the centred title panel is appended after the container
    /// (`UIWorkshopSelectWorldToPublish.cs` twin of
    /// `UIWorkshopSelectResourcePackToPublish.cs:64-69`) and swallows wheel
    /// notches over its ~3.6 px overlap strip at the list top.
    #[test]
    fn a08_0216_workshop_wheel_title_overlap_does_not_scroll() {
        let mut state = ui::workshop_publish::PublishWorldsState::default();
        state.worlds = (0..12).map(|i| world_entry(&format!("W{i}"))).collect();
        let mut app = flow_app(
            Some(FrontScreen::WorkshopPublishWorlds(Box::new(state))),
            vec![],
            vec![],
        );
        let (sw, sh) = app.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::workshop_publish::list_layout(screen, 12, 82.0);
        let title = ui::workshop_publish::title_rect(
            &l,
            &app.lookups,
            "UI.WorkshopSelectWorldToPublishMenuTitle",
        );
        let x = title[0] + title[2] * 0.5;
        let y = l.list[1] + 1.0;
        assert!(crate::ui::in_rect(Vec2::new(x, y), l.list));
        assert!(
            crate::ui::in_rect(Vec2::new(x, y), title),
            "the point lies in the list/title overlap strip"
        );
        app.mouse_pos = Vec2::new(x, y);
        assert!(app.front_wheel(-1), "the list screen consumes the notch");
        let Some(FrontScreen::WorkshopPublishWorlds(state)) = app.front.as_ref() else {
            panic!("the publish-worlds screen stays live");
        };
        assert_eq!(state.scroll, 0.0, "the title panel swallows the notch");
        // Below the title panel the same list scrolls.
        app.mouse_pos = Vec2::new(x, title[1] + title[3] + 20.0);
        assert!(app.front_wheel(-1));
        let Some(FrontScreen::WorkshopPublishWorlds(state)) = app.front.as_ref() else {
            panic!("the publish-worlds screen stays live");
        };
        assert!(state.scroll > 0.0, "the list below the title scrolls");
    }

    /// A08-0218 — the `UIWorldGenDebug` search field is a `UIPanel` with no
    /// `OnMouseOver` (`UIWrappedSearchBar.cs:136-137`); only the cancel cross
    /// subscribes (`:149-150`). Hovering the field must not tick 12.
    #[test]
    fn a08_0218_worldgen_search_field_hover_is_silent() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = Some(FrontScreen::WorldLoad(Box::new(
            ui::world_load::WorldLoadState::new(),
        )));
        assert!(
            !app.front_hit_sounds(WGD_SEARCH_BOX),
            "the search field panel has no OnMouseOver"
        );
        assert!(
            app.front_hit_sounds(WGD_SEARCH_CANCEL),
            "the cancel cross plays 12 on MouseOver"
        );
        let before = app.audio.played_count();
        app.front_hover_tick(Some(WGD_SEARCH_BOX));
        assert_eq!(app.audio.played_count(), before, "no tick on the field");
        app.front_hover_tick(Some(WGD_SEARCH_CANCEL));
        assert_eq!(app.audio.played_count(), before + 1, "the cross ticks 12");
    }

    /// A08-0209 — `SeedButtonClick` (`UIWorldListItem.cs:452-456`) latches
    /// `UI.SeedCopied` into the card's `_buttonLabel` (not the statusText
    /// notice), and `ButtonMouseOut` (`:132-133,321-324`) clears it when the
    /// pointer leaves the seed button. The App keeps the card index in
    /// `world_seed_copied`; `front_hint` stays `None`; the hover pass drops
    /// the latch on the leave edge; a flow hop drops it too.
    #[test]
    fn a08_0209_seed_copied_latch_clears_on_mouse_out() {
        let world = ui::save_list::WorldEntry {
            name: "Seeded".into(),
            valid: true,
            has_seed: true,
            seed_text: "1.2.3.4".into(),
            ..Default::default()
        };
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![world]);
        let screen = Vec2::new(1280.0, 720.0);
        let header = app.front.as_ref().expect("front").header();
        let l = app.select_layout(screen, &header, app.worlds.len());
        let seed_id = ui::world_select::seed_button_id(0, app.worlds.len());
        let rect = ui::world_select::element_rect_worlds(&l, &app.worlds, seed_id)
            .expect("seed button rect");
        app.mouse_pos = Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        assert_eq!(app.front_hit(), Some(seed_id));
        app.handle_front_click();
        assert_eq!(
            app.world_seed_copied,
            Some(0),
            "the seed button latched UI.SeedCopied on the card"
        );
        assert!(
            app.front_hint.is_none(),
            "not the sticky statusText hint channel"
        );
        // Pointer stays on the seed button: the latch survives the hover pass.
        app.front_hover_tick(Some(seed_id));
        assert_eq!(app.world_seed_copied, Some(0));
        // `ButtonMouseOut` (`:321-324`): leaving the seed button clears it.
        app.front_hover_tick(Some(ui::select_hit::BACK));
        assert_eq!(app.world_seed_copied, None);
        // A flow hop rebuilds the screen and drops the latch as well.
        app.world_seed_copied = Some(0);
        app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldBack);
        assert_eq!(app.world_seed_copied, None);
    }

    /// K9-6 — the publish-info form's Back restores the same list instance
    /// (`AWorkshopPublishInfoState.cs:604-605`), whose `UIScrollbar.ViewPosition`
    /// survives `PopulateEntries` (only clamped, `UIScrollbar.cs:72-78`); the
    /// return must not zero the list scroll.
    #[test]
    fn publish_info_back_keeps_the_list_scroll() {
        let mut worlds = ui::workshop_publish::PublishWorldsState::default();
        worlds.worlds = vec![world_entry("My World")];
        worlds.scroll = 42.0;
        let select = FrontScreen::WorkshopPublishWorlds(Box::new(worlds));
        let mut app = flow_app(Some(select.clone()), Vec::new(), Vec::new());
        app.apply_front_flow(
            select,
            FlowClick::WorkshopPublishInfo(
                ui::workshop_publish_info::PublishedObjectKind::World,
                0,
            ),
        );
        let Some(form @ FrontScreen::WorkshopPublishInfo { .. }) = app.front.clone() else {
            panic!("the publish form opens");
        };
        app.apply_front_flow(form, FlowClick::WorkshopPublishInfoBack);
        let Some(FrontScreen::WorkshopPublishWorlds(state)) = app.front.as_ref() else {
            panic!("the parked list returns");
        };
        assert_eq!(state.scroll, 42.0, "the ViewPosition survives the return");
    }

    /// K9-5: `GoLogsClick` (`UIWorkshopHub.cs:300-305`) hides the issue
    /// indicator and opens `UIReportsPage` with the hub parked as Back.
    #[test]
    fn the_hub_logs_button_opens_the_reports_page() {
        let hub = FrontScreen::WorkshopHub(Box::new(ui::workshop_hub::HubState::default()));
        let mut app = flow_app(Some(hub.clone()), Vec::new(), Vec::new());
        app.pointer.tick(300.0);
        let (sw, sh) = app.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let title = crate::lang::text("UI.WorkshopHub");
        let title_w = app.front_header_w(&title);
        let sep_h = app.lookups.ui_separator.map_or(2.0, |s| s.height as f32);
        let l = ui::workshop_hub::layout(screen, title_w, sep_h);
        app.mouse_pos = Vec2::new(l.logs[0] + l.logs[2] * 0.5, l.logs[1] + l.logs[3] * 0.5);
        app.handle_front_click();
        let Some(FrontScreen::Reports(state)) = &app.front else {
            panic!("the reports page opens: {:?}", app.front);
        };
        assert_eq!(state.back_front.as_ref(), Some(&hub));
        assert!(app.front_hint.is_none(), "no more not-ported notice");
    }

    #[test]
    fn pack_info_opens_over_the_parked_selection_screen() {
        // `Click_Info` (`UIResourcePackSelectionMenu.cs:266-273`): the info
        // screen opens with the named pack and the live selection screen
        // parked as its back target; `PackInfoBack` restores it verbatim
        // (the unapplied edits survive — no OnActivate re-list).
        let mut state = ui::resource_packs::PackSelectionState::new();
        state.packs.packs = vec![crate::resource_pack::ResourcePack {
            file_name: "a".into(),
            full_path: "a".into(),
            name: "Alpha".into(),
            description: "d".into(),
            author: "au".into(),
            version: crate::resource_pack::PackVersion { major: 1, minor: 0 },
            is_enabled: true,
            sorting_order: 0,
            is_compressed: false,
        }];
        // An unapplied edit: the pack is disabled in the live store but the
        // config was never written (Back not pressed yet).
        state.packs.packs[0].is_enabled = false;
        let packs = state.packs.clone();
        let selection = FrontScreen::ResourcePackSelection(Box::new(state));
        let (front, _, page) =
            next_flow_state(Some(selection.clone()), None, None, FlowClick::PackInfo(0));
        assert!(page.is_none());
        let Some(FrontScreen::ResourcePackInfo(info)) = &front else {
            panic!("the info screen opens");
        };
        assert_eq!(info.pack.as_ref().unwrap().name, "Alpha");
        // The parked copy is the live instance plus the L2-4 `restored`
        // marker (`SetState(this._resourceMenu)` — no `OnActivate` re-list).
        let Some(FrontScreen::ResourcePackSelection(parked)) = info.back.as_deref() else {
            panic!("the exact parent parks");
        };
        assert!(parked.restored, "the back target is the parked instance");
        assert_eq!(parked.packs, packs, "the live store parks verbatim");
        assert!(
            !parked.packs.packs[0].is_enabled,
            "the unapplied disable survives the park"
        );
        // Back restores the parked selection screen verbatim.
        let (front, _, page) = next_flow_state(front, None, None, FlowClick::PackInfoBack);
        assert!(page.is_none());
        let Some(FrontScreen::ResourcePackSelection(s)) = &front else {
            panic!("the parked instance returns");
        };
        assert!(s.restored, "the parked instance returns");
        assert!(
            !s.packs.packs[0].is_enabled,
            "the unapplied disable survives the return"
        );
    }

    /// L2-4 — Back from the pack-info screen returns the **parked, still
    /// editable** selection screen. `UIResourcePackInfoMenu.GoBackClick`
    /// (`:170-173`) calls `Main.MenuUI.SetState(this._resourceMenu)`, i.e.
    /// the same live instance; `UIResourcePackSelectionMenu` declares no
    /// `OnActivate` override, so nothing re-lists and the two `UIScrollbar`
    /// positions plus the not-yet-applied toggles survive.
    #[test]
    fn l2_4_pack_info_back_keeps_the_parked_scroll_and_edits() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut state = ui::resource_packs::PackSelectionState::new();
        state.packs.packs = vec![crate::resource_pack::ResourcePack {
            file_name: "a".into(),
            full_path: "a".into(),
            name: "Alpha".into(),
            description: "d".into(),
            author: "au".into(),
            version: crate::resource_pack::PackVersion { major: 1, minor: 0 },
            is_enabled: true,
            sorting_order: 0,
            is_compressed: false,
        }];
        // An unapplied disable + a scrolled list.
        state.packs.packs[0].is_enabled = false;
        state.available_scroll = 37.0;
        state.enabled_scroll = 12.0;
        let selection = FrontScreen::ResourcePackSelection(Box::new(state));
        let (info, _, _) =
            next_flow_state(Some(selection), None, None, FlowClick::PackInfo(0));
        let (back, _, _) = next_flow_state(info, None, None, FlowClick::PackInfoBack);
        let Some(back) = back else {
            panic!("the parked selection returns");
        };
        // The flow hands the target to `enter_front` exactly like
        // `apply_front_flow` (`:3354-3355`).
        app.enter_front(back);
        let Some(FrontScreen::ResourcePackSelection(s)) = &app.front else {
            panic!("the selection screen is live");
        };
        assert_eq!(s.available_scroll, 37.0, "the available list's scroll survives");
        assert_eq!(s.enabled_scroll, 12.0, "the enabled list's scroll survives");
        assert!(!s.packs.packs[0].is_enabled, "the unapplied toggle survives");
        // Control: a fresh entry (the menu row / hub opener, `restored ==
        // false`) still builds the list and resets the scrollbars.
        let mut fresh = ui::resource_packs::PackSelectionState::new();
        fresh.available_scroll = 37.0;
        app.enter_front(FrontScreen::ResourcePackSelection(Box::new(fresh)));
        let Some(FrontScreen::ResourcePackSelection(s)) = &app.front else {
            panic!("the selection screen is live");
        };
        assert_eq!(s.available_scroll, 0.0, "a fresh open starts at the top");
        assert_eq!(s.enabled_scroll, 0.0);
    }

    #[test]
    fn bug17_a_front_click_plays_the_activation_cue() {
        // Bug 17: the front-end clicks play the menu open (10) — the vanilla
        // `UICharacterListItem.PlayGame` (`UICharacterListItem.cs:257-263`) ->
        // `Main.SelectPlayer` (`Main.cs:68049-68099`, 10 at `:68060`/`:68066`/
        // `:68097`) and `UIWorldListItem.PlayGame` (`UIWorldListItem.cs:361-366`,
        // 10 at `:366`) cues.
        let players = vec![entry("Alpha", true), entry("Beta", true)];
        let mut app = flow_app(Some(FrontScreen::CharSelect), players, Vec::new());
        // The 200 ms entry lockout from `enter_front` must be gone first.
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::char_select::resolved_layout(screen, app.front_header_w("Select Player"), 2);
        let c0 = ui::char_select::card_layout(l.list, 0);
        let before = app.audio.played_count();
        // The double-click on the card body runs the play flow
        // (`Main.SelectPlayer`'s `PlaySound(10)`, `Main.cs:68060`/`:68066`/
        // `:68097`).
        app.mouse_pos = Vec2::new(c0.card[0] + c0.card[2] * 0.5, c0.card[1] + c0.card[3] * 0.5);
        app.pointer_event = Some(ui::pointer::PointerEvent::DoubleClick);
        app.handle_front_click();
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "one activation cue (10) per activation"
        );
        assert!(matches!(app.front, Some(FrontScreen::WorldSelect)));
    }

    #[test]
    fn a08_0284_new_character_plays_open_then_char_info_tick() {
        // `UICharacterSelect.NewCharacterClick` (`:108-114`) plays 10, then
        // the `UICharacterCreation` ctor's `BuildPage` tail
        // `Click_CharInfo(null, null)` (`UICharacterCreation.cs:233,1297`)
        // plays 12.
        let mut app = flow_app(Some(FrontScreen::CharSelect), Vec::new(), Vec::new());
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::char_select::resolved_layout(screen, app.front_header_w("Select Player"), 0);
        app.mouse_pos = Vec2::new(
            l.new[0] + l.new[2] * 0.5,
            l.new[1] + l.new[3] * 0.5,
        );
        let before = app.audio.played_count();
        front_press(&mut app);
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "NewCharacterClick's 10 + BuildPage's Click_CharInfo 12"
        );
        assert!(matches!(app.front, Some(FrontScreen::CharCreation(_))));
    }

    #[test]
    fn bug17_the_hover_edge_plays_the_menu_tick_once() {
        // Bug 17: the hover edge — entering an element plays one Menu_Tick
        // (`UICharacterSelect.cs:124`'s `FadedMouseOver`), staying inside
        // plays nothing more.
        let mut app = flow_app(Some(FrontScreen::CharSelect), Vec::new(), Vec::new());
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::char_select::resolved_layout(screen, app.front_header_w("Select Player"), 0);
        // The Back/New buttons' rect is the hover target.
        let back = l.back;
        app.mouse_pos = Vec2::new(back[0] + back[2] * 0.5, back[1] + back[3] * 0.5);
        let before = app.audio.played_count();
        // The production hover edge (`App::front_hover_tick`,
        // loop.rs): the enter ticks once through the
        // `front_hit_sounds` gate — calling the real latch, not inlining it.
        let hit = app.front_hit();
        assert!(hit.is_some(), "the pointer is over an element");
        app.front_hover_tick(hit);
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "one tick on the enter"
        );
        // A second hover inside the same element is silent.
        let hit2 = app.front_hit();
        app.front_hover_tick(hit2);
        assert_eq!(app.audio.played_count(), before + 1, "no repeat inside");
    }

    #[test]
    fn front_and_menu_are_never_both_some() {
        // Review Focus 1: every row of the flow table keeps the single-mode
        // invariant `Main.menuMode` carries (`Main.cs:52438-52448` — 888
        // draws `MenuUI`, every other mode has `SetState(null)`). The matrix
        // covers every live `FrontScreen` variant — the keyboard session was
        // the Task 6 gap, the creation screen joins with Task 7.
        let session = || {
            let request = ui::keyboard::Request {
                label: ui::keyboard::enter_character_name(),
                initial: String::new(),
                allow_empty: true,
                max_length: 20,
                context: ui::keyboard::Context::Text,
            };
            let state = ui::keyboard::KeyboardState::new(&request);
            Box::new(KeyboardSession {
                request,
                state,
                back: Some(FrontScreen::CharSelect),
                tail: KeyboardTail::Rename,
                rename_index: None,
                text_tint: [1.0; 4],
            })
        };
        let fronts = [
            None,
            Some(FrontScreen::CharSelect),
            Some(FrontScreen::WorldSelect),
            Some(FrontScreen::CharCreation(
                ui::char_creation::CreationState::new(),
            )),
            // The world creator joins with Task 8.
            Some(FrontScreen::WorldCreation(
                ui::world_creation::NewWorldDraft::new(0, 0),
            )),
            Some(FrontScreen::Keyboard(session())),
            // S1-E-17: the loading screen joins the invariant matrix.
            Some(FrontScreen::WorldLoad(Box::new(
                ui::world_load::WorldLoadState::new(),
            ))),
            // W4-d84 row 6: the pack-info screen joins the matrix.
            Some(FrontScreen::ResourcePackInfo(Box::new(
                ui::resource_pack_info::PackInfoState::default(),
            ))),
            // W4-d84 row 5: the pack-selection screen joins the matrix.
            Some(FrontScreen::ResourcePackSelection(Box::new(
                ui::resource_packs::PackSelectionState::new(),
            ))),
            // W4-d84 row 2: the pack-publish screen joins the matrix.
            Some(FrontScreen::WorkshopPublishPacks(Box::new(
                ui::workshop_publish::PublishPacksState::default(),
            ))),
            // W4-d84 row 3: the world-publish screen joins the matrix.
            Some(FrontScreen::WorkshopPublishWorlds(Box::new(
                ui::workshop_publish::PublishWorldsState::default(),
            ))),
            // W4-d84 row 4: the world-import screen joins the matrix.
            Some(FrontScreen::WorkshopImportWorlds(Box::new(
                ui::workshop_publish::ImportWorldsState::default(),
            ))),
            // W4-d84 row 1: the workshop hub joins the matrix.
            Some(FrontScreen::WorkshopHub(Box::new(
                ui::workshop_hub::HubState::default(),
            ))),
            // W4-d85: the reports page joins the matrix (both back slots set —
            // `ReportsBack` must keep the single-mode invariant).
            Some(FrontScreen::Reports(Box::new(ReportsState {
                reports: Vec::new(),
                scroll: 0.0,
                back_front: Some(FrontScreen::WorldSelect),
                back_page: Some(P::Main),
                back_faded: false,
                ever_attached: false,
            }))),
            // W4-d85: the Advanced seed tab joins the matrix.
            Some(FrontScreen::WorldCreationAdvanced(
                ui::world_creation::NewWorldDraft::new(0, 0),
            )),
            // W4-d85: the secret-seeds list joins the matrix.
            Some(FrontScreen::SecretSeedsList(Box::new(SecretSeedsState {
                draft: ui::world_creation::NewWorldDraft::new(0, 0),
                scroll: 0.0,
                tracked: Vec::new(),
                back_faded: false,
            }))),
            // W4-d86: the publish-info form joins the matrix.
            Some(FrontScreen::WorkshopPublishInfo {
                state: Box::new(ui::workshop_publish_info::WorkshopPublishInfoState::new(
                    ui::workshop_publish_info::PublishedObjectKind::ResourcePack,
                    None,
                    false,
                    Vec::new(),
                    None,
                )),
                back: None,
            }),
        ];
        let backs = [
            None,
            Some(FrontScreen::CharSelect),
            Some(FrontScreen::WorldSelect),
            Some(FrontScreen::CharCreation(
                ui::char_creation::CreationState::new(),
            )),
            Some(FrontScreen::WorldCreation(
                ui::world_creation::NewWorldDraft::new(0, 0),
            )),
            Some(FrontScreen::Keyboard(session())),
        ];
        let pages = [
            None,
            Some(P::Main),
            Some(P::ConfirmDeletePlayer),
            Some(P::ConfirmDeleteWorld),
            Some(P::ConfirmDiscard),
            Some(P::Credits),
        ];
        let clicks = [
            FlowClick::CharBack,
            FlowClick::FrontBackToMain,
            FlowClick::CharNew,
            FlowClick::CharPlay(0),
            FlowClick::CharDelete(0),
            FlowClick::WorldBack,
            FlowClick::WorldPlay(0),
            FlowClick::WorldDelete(0),
            FlowClick::WorldNew(0, 0),
            FlowClick::WorldCreateBack,
            FlowClick::WorldCreate,
            FlowClick::ReportsBack,
            FlowClick::WorldAdvancedOpen,
            FlowClick::WorldAdvancedBack,
            FlowClick::SecretSeedsOpen,
            FlowClick::SecretSeedsBack,
            FlowClick::ConfirmYes,
            FlowClick::ConfirmNo,
            FlowClick::PackInfoBack,
            FlowClick::PackSelectionBack,
            FlowClick::PackInfo(0),
            FlowClick::WorkshopListBack,
            FlowClick::WorkshopHubBack,
            FlowClick::HubOpenImport,
            FlowClick::HubOpenPublishWorlds,
            FlowClick::HubOpenPublishPacks,
            FlowClick::HubOpenUsePacks,
            FlowClick::WorkshopPublishInfo(
                ui::workshop_publish_info::PublishedObjectKind::ResourcePack,
                0,
            ),
            FlowClick::WorkshopPublishInfoBack,
            FlowClick::WorkshopPublishInfoPublish,
        ];
        // Compile-time exhaustiveness: a new `FrontScreen`/`FlowClick`
        // variant fails the build here until it joins the matrix above.
        fn all_fronts(s: &FrontScreen) {
            match s {
                FrontScreen::CharSelect
                | FrontScreen::WorldSelect
                | FrontScreen::CharCreation(_)
                | FrontScreen::WorldCreation(_)
                | FrontScreen::Keyboard(_)
                | FrontScreen::WorldLoad(_)
                | FrontScreen::Reports(_)
                | FrontScreen::WorldCreationAdvanced(_)
                | FrontScreen::SecretSeedsList(_)
                | FrontScreen::ResourcePackInfo(_)
                | FrontScreen::ResourcePackSelection(_)
                | FrontScreen::WorkshopPublishPacks(_)
                | FrontScreen::WorkshopPublishWorlds(_)
                | FrontScreen::WorkshopImportWorlds(_)
                | FrontScreen::WorkshopHub(_)
                | FrontScreen::WorkshopPublishInfo { .. } => {}
            }
        }
        fn all_clicks(c: &FlowClick) {
            match c {
                FlowClick::CharBack
                | FlowClick::FrontBackToMain
                | FlowClick::CharNew
                | FlowClick::CharPlay(_)
                | FlowClick::CharDelete(_)
                | FlowClick::WorldBack
                | FlowClick::WorldPlay(_)
                | FlowClick::WorldDelete(_)
                | FlowClick::WorldNew(_, _)
                | FlowClick::WorldCreateBack
                | FlowClick::WorldCreate
                | FlowClick::ReportsBack
                | FlowClick::WorldAdvancedOpen
                | FlowClick::WorldAdvancedBack
                | FlowClick::SecretSeedsOpen
                | FlowClick::SecretSeedsBack
                | FlowClick::ConfirmYes
                | FlowClick::ConfirmNo
                | FlowClick::PackInfoBack
                | FlowClick::PackSelectionBack
                | FlowClick::PackInfo(_)
                | FlowClick::WorkshopListBack
                | FlowClick::WorkshopHubBack
                | FlowClick::HubOpenImport
                | FlowClick::HubOpenPublishWorlds
                | FlowClick::HubOpenPublishPacks
                | FlowClick::HubOpenUsePacks
                | FlowClick::WorkshopPublishInfo(_, _)
                | FlowClick::WorkshopPublishInfoBack
                | FlowClick::WorkshopPublishInfoPublish => {}
            }
        }
        all_fronts(&FrontScreen::CharSelect);
        all_clicks(&FlowClick::CharBack);
        assert_eq!(fronts.len(), 17, "every FrontScreen variant plus None");
        assert_eq!(clicks.len(), 30, "every FlowClick variant");
        for front in &fronts {
            for backup in &backs {
                for page in &pages {
                    // The invariant holds on the way in: the App never parks
                    // both sides, so front+page inputs are unreachable.
                    if front.is_some() && page.is_some() {
                        continue;
                    }
                    for click in &clicks {
                        let (front, backup, menu) =
                            next_flow_state(front.clone(), backup.clone(), *page, click.clone());
                        assert!(
                            !(front.is_some() && menu.is_some()),
                            "{click:?} from front {front:?}/page {page:?} left both sides live"
                        );
                        let _ = backup;
                    }
                }
            }
        }
    }

    #[test]
    fn dw_2_3_a_double_click_press_routes_to_play() {
        // `UICharacterListItem.cs:69-70`: the second press of the same card
        // inside 500 ms (`UserInterface.cs:240`) fires `PlayGame`. The
        // machine's `DoubleClick` reaches
        // the screen through `App::pointer_event`, and the card table turns it
        // into the play flow (routing only — the port has no per-card selection
        // state, spec §9.4).
        let players = vec![entry("Alpha", true), entry("Beta", true)];
        let mut app = flow_app(Some(FrontScreen::CharSelect), players.clone(), Vec::new());
        // The 200 ms entry lockout from `enter_front` must be gone first.
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::char_select::resolved_layout(screen, app.front_header_w("Select Player"), 2);
        let c0 = ui::char_select::card_layout(l.list, 0);
        // The first press on the card body: a plain selection, no card action.
        app.mouse_pos = Vec2::new(c0.card[0] + c0.card[2] * 0.5, c0.card[1] + c0.card[3] * 0.5);
        app.pointer_event = Some(ui::pointer::PointerEvent::Down);
        app.handle_front_click();
        assert!(app.front_hint.is_none());
        // The second press, marked `DoubleClick` by the machine: the play flow.
        app.pointer_event = Some(ui::pointer::PointerEvent::DoubleClick);
        app.handle_front_click();
        assert!(matches!(app.front, Some(FrontScreen::WorldSelect)));
    }

    #[test]
    fn tr_ui_names_map_the_hook_table() {
        // The plan Task 5 hook list (the `TR_PAGE` pattern); unknown names
        // resolve to nothing and the match is case-insensitive.
        assert_eq!(tr_ui_preset("charsel"), Some(TrUiPreset::CharSelect));
        assert_eq!(tr_ui_preset("worldsel"), Some(TrUiPreset::WorldSelect));
        assert_eq!(tr_ui_preset("charnew"), Some(TrUiPreset::CharNew));
        assert_eq!(tr_ui_preset("worldnew"), Some(TrUiPreset::WorldNew));
        assert_eq!(tr_ui_preset("vk"), Some(TrUiPreset::Keyboard));
        assert_eq!(tr_ui_preset("packs"), Some(TrUiPreset::Packs));
        assert_eq!(tr_ui_preset("credits"), Some(TrUiPreset::Credits));
        assert_eq!(tr_ui_preset("delplayer"), Some(TrUiPreset::DelPlayer));
        assert_eq!(tr_ui_preset("delworld"), Some(TrUiPreset::DelWorld));
        assert_eq!(tr_ui_preset("discard"), Some(TrUiPreset::Discard));
        assert_eq!(tr_ui_preset("CHARSEL"), Some(TrUiPreset::CharSelect));
        assert_eq!(tr_ui_preset("nonsense"), None);
    }

    // --- App-level click tests (Review Focus 1's regression) -----------------
    //
    // `next_flow_state` is pure — the bug these tests pin was in the
    // *application* of its result: `handle_front_click` set `menu` but never
    // the table's `front`, so the opened page lived under the still-live
    // screen.

    /// `frame()`'s clock advance: the pointer machine's 200 ms state-change
    /// lockout decays with the frame step (`UserInterface.cs:207-208`), which
    /// `frame()` calls through [`App::tick_pointer_clock`] on **every** frame —
    /// whichever UI side is live, the C#'s `Main.UpdateUIStates` reach.
    fn frames(app: &mut App, n: usize) {
        for _ in 0..n {
            app.anim_time += 1.0 / 60.0;
            app.tick_pointer_clock(1.0 / 60.0);
        }
    }

    /// `app/loop.rs`'s front-screen `MouseInput` arm — the production click:
    /// the press feeds the pointer machine (outside the state-change lockout),
    /// then a double-click dispatches on the press; otherwise the release
    /// `ClickEvent` runs the screen's table (the C# `HandleClick` pairs).
    fn front_press(app: &mut App) {
        let now = app.anim_time as f64 * 1000.0;
        let hit = app.front_hit();
        if !app.pointer.clicks_disabled() {
            let rect = app.front_press_rect(hit);
            app.pointer_event = app
                .pointer
                .press_at(now, ui::pointer::PointerButton::Left, hit, rect);
        }
        if app.pointer_event == Some(ui::pointer::PointerEvent::DoubleClick) {
            app.handle_front_click();
        }
        front_release(app);
    }

    /// The machine's release edge (`app/loop.rs`'s release arm). The C# gates
    /// both `HandleClick` calls — press AND release — behind the 200 ms
    /// state-change lockout (`UserInterface.cs:207-208`, `:218-222`), so the
    /// release feed is skipped too while `clicks_disabled()`. A trailing
    /// release `Click` after a `DoubleClick` press still dispatches
    /// (`UserInterface.cs:247-254`) through the production predicate
    /// [`crate::app::r#loop::front_release_should_click`].
    fn front_release(app: &mut App) {
        if app.pointer.clicks_disabled() {
            app.pointer_event = None;
            return;
        }
        let now = app.anim_time as f64 * 1000.0;
        let hit = app.front_hit();
        let mouse = app.front_pointer();
        let pressed_id = app.pointer.last_down(ui::pointer::PointerButton::Left);
        let live_rect = app.front_press_rect(pressed_id);
        app.pointer_event = app
            .pointer
            .release_at_live(now, ui::pointer::PointerButton::Left, mouse, hit, live_rect);
        if crate::app::r#loop::front_release_should_click(app.pointer_event) {
            app.handle_front_click();
        }
    }

    /// A centre point inside `rect`, aimed the way the tests point the mouse.
    fn centre(rect: [f32; 4]) -> Vec2 {
        Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)
    }

    /// The world screen's card geometry and its hit table, built exactly as the
    /// click handler (`app/flow.rs:765-775`) does.
    fn world_screen(app: &App) -> (Vec2, ui::char_select::Layout, Vec<bool>) {
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::world_select::resolved_layout(
            screen,
            app.front_header_w("Select World"),
            app.worlds.len(),
        );
        let favorites: Vec<bool> = app.worlds.iter().map(|w| w.is_favorite).collect();
        (screen, l, favorites)
    }

    /// Enters world select through the real opener and pins the listed worlds
    /// to the fixture. `enter_front` runs `OnActivate`'s re-list from the
    /// player's real `Worlds` directory (`app/mod.rs:1105-1113`), which other
    /// tests leave files in — the click table must read the fixture, not
    /// whatever the disk held, so the list is overwritten after the entry.
    fn open_world_select(app: &mut App, worlds: Vec<ui::save_list::WorldEntry>) {
        app.enter_front(FrontScreen::WorldSelect);
        app.worlds = worlds;
    }

    #[test]
    fn world_select_play_answers_after_the_entry_lockout_expires() {
        // The owner's report: world select opens and every row is dead. The
        // entry arms the 200 ms state-change disable
        // (`UserInterface.cs:178` through `App::enter_front`), and the countdown
        // that clears it used to sit inside the gameplay-only branch of
        // `frame()`, so `clicks_disabled()` stayed true forever.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        open_world_select(&mut app, vec![world_entry("W1")]);
        let (screen, l, favorites) = world_screen(&app);
        let c0 = ui::world_select::card_layout(l.list, 0, false);
        let play = centre(c0.play);
        app.mouse_pos = play;
        assert_eq!(
            ui::world_select::card_hit(&l, &favorites, &[], play, false).1,
            Some(ui::world_select::CardAction::Play(0)),
            "the play button's rect is the element the click table reads"
        );

        // Inside the window: the press is dropped, exactly as the C# skips
        // `HandleClick` while `_clickDisabledTimeRemaining > 0`
        // (`UserInterface.cs:207-208`, `:218-221`).
        assert!(
            app.pointer.clicks_disabled(),
            "the entry locks the first press (UserInterface.cs:178)"
        );
        front_press(&mut app);
        assert!(
            matches!(app.front, Some(FrontScreen::WorldSelect)),
            "a press inside the 200 ms window must not launch the world"
        );
        front_release(&mut app);

        // Past the window the screen answers: `PlayGame`
        // (`UIWorldListItem.cs:361-377`) routes the launch.
        frames(&mut app, 13);
        assert!(
            !app.pointer.clicks_disabled(),
            "the 200 ms lockout must expire while the front screen is live"
        );
        front_press(&mut app);
        assert_eq!(
            app.front, None,
            "`FlowClick::WorldPlay` closes both sides — the world launches"
        );
        let _ = screen;
    }

    #[test]
    fn world_select_card_body_and_back_answer_after_the_lockout() {
        // Both directions of the card table: the body's plain press is a
        // selection, not a launch (`card_hit`'s `(Some(card), None)`), and the
        // fat Back row hops to the character select
        // (`UIWorldSelect.cs:118-122` → `FlowClick::WorldBack`).
        let mut app = flow_app(None, Vec::new(), Vec::new());
        open_world_select(&mut app, vec![world_entry("W1")]);
        frames(&mut app, 13);
        assert!(!app.pointer.clicks_disabled());

        let (_, l, favorites) = world_screen(&app);
        let body = centre(ui::world_select::card_layout(l.list, 0, false).card);
        app.mouse_pos = body;
        assert_eq!(
            ui::world_select::card_hit(&l, &favorites, &[], body, false),
            (Some(0), None),
            "the card body is a plain selection"
        );
        front_press(&mut app);
        assert!(
            matches!(app.front, Some(FrontScreen::WorldSelect)),
            "selecting a card must not leave world select"
        );
        front_release(&mut app);

        let back = centre(l.back);
        app.mouse_pos = back;
        assert_eq!(
            ui::world_select::card_hit(&l, &favorites, &[], back, false).1,
            Some(ui::world_select::CardAction::Back),
            "the Back row's element id is the table row the click reads"
        );
        front_press(&mut app);
        assert_eq!(
            app.front,
            Some(FrontScreen::CharSelect),
            "Back hops to the character select"
        );
    }

    /// c22170 — the C# `ClickEvent` targets `lastDown` (`UserInterface.cs:
    /// 249-253`), so pressing the card body and releasing over its Play button
    /// resolves the body (no `OnLeftClick`, `UICharacterListItem.cs:50-139`),
    /// never the child button under the release pointer.
    #[test]
    fn c22170_a_body_press_released_over_play_does_not_play() {
        let players = vec![entry("Alpha", true)];
        let mut app = flow_app(Some(FrontScreen::CharSelect), players, Vec::new());
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::char_select::resolved_layout(
            screen,
            app.front_header_w("Select Player"),
            1,
        );
        let c0 = ui::char_select::card_layout(l.list, 0);
        let body = Vec2::new(c0.name_pos[0] + 30.0, c0.card[1] + 8.0);
        app.mouse_pos = body;
        let hit = app.front_hit();
        assert_eq!(
            hit,
            Some(ui::select_hit::card_part(0, ui::select_hit::PART_BODY)),
            "the press lands on the card body, not a child button"
        );
        let now = app.anim_time as f64 * 1000.0;
        let rect = app.front_press_rect(hit);
        app.pointer_event = app.pointer.press_at(
            now,
            ui::pointer::PointerButton::Left,
            hit,
            rect,
        );
        // The pointer moves onto the Play button before the release; the
        // pressed body's live rect still contains it.
        app.mouse_pos = centre(c0.play);
        let release_hit = app.front_hit();
        assert_eq!(
            release_hit,
            Some(ui::select_hit::card_part(0, ui::select_hit::PART_PLAY))
        );
        let pressed_id = app.pointer.last_down(ui::pointer::PointerButton::Left);
        assert_eq!(pressed_id, hit);
        let live_rect = app.front_press_rect(pressed_id);
        let mouse = app.front_pointer();
        app.pointer_event = app.pointer.release_at_live(
            now + 50.0,
            ui::pointer::PointerButton::Left,
            mouse,
            release_hit,
            live_rect,
        );
        assert_eq!(app.pointer_event, Some(ui::pointer::PointerEvent::Click));
        app.handle_front_click();
        assert_eq!(
            app.front,
            Some(FrontScreen::CharSelect),
            "the body press resolves to no action, not the Play button"
        );
    }

    #[test]
    fn world_select_play_gates_validity_and_the_journey_mismatch() {
        // `UIWorldListItem.PlayGame` (`:361-377`): `base._data.IsValid` then
        // `TryMovingToRejectionMenuIfNeeded` (`:379-405`). Vanilla sets
        // `Main.statusText` + `menuMode = 1000000` (the modal status page,
        // `Main.cs:52388-52403`); the port's accepted stand-in (ANALYSIS
        // "World select (S1-H-10)") surfaces the same wording through
        // `App::front_hint` over the live select and must not park a world.
        let reject = crate::lang::text("UI.PlayerIsCreativeAndWorldIsNotCreative");

        // A Journey player on a Classic world: refused, notice set, cue played.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        open_world_select(&mut app, vec![world_entry("Classic")]);
        app.session_draft = Some(ui::char_creation::NewPlayerDraft {
            difficulty: 3,
            ..Default::default()
        });
        frames(&mut app, 13);
        assert!(!app.pointer.clicks_disabled());
        let (_, l, _) = world_screen(&app);
        app.mouse_pos = centre(ui::world_select::card_layout(l.list, 0, false).play);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert!(
            matches!(app.front, Some(FrontScreen::WorldSelect)),
            "a Journey mismatch must not leave world select"
        );
        assert!(
            app.play_world.is_none(),
            "no world is parked on a rejection"
        );
        assert_eq!(
            app.front_hint.as_deref(),
            Some(reject.as_str()),
            "`Main.statusText` carries the source's rejection wording"
        );
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the rejection plays `SoundEngine.PlaySound(10)`"
        );

        // The mirror: a Classic player on a Journey world.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        let mut journey = world_entry("Journey");
        journey.difficulty = 3;
        open_world_select(&mut app, vec![journey]);
        frames(&mut app, 13);
        let (_, l, _) = world_screen(&app);
        app.mouse_pos = centre(ui::world_select::card_layout(l.list, 0, false).play);
        front_press(&mut app);
        assert!(matches!(app.front, Some(FrontScreen::WorldSelect)));
        assert_eq!(
            app.front_hint.as_deref(),
            Some(crate::lang::text("UI.PlayerIsNotCreativeAndWorldIsCreative").as_str())
        );

        // An invalid world's Play is a silent dead click (`:363`): no notice,
        // no cue, no launch.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        let mut broken = world_entry("Broken");
        broken.valid = false;
        open_world_select(&mut app, vec![broken]);
        frames(&mut app, 13);
        let (_, l, _) = world_screen(&app);
        app.mouse_pos = centre(ui::world_select::card_layout(l.list, 0, false).play);
        let before = app.audio.played_count();
        front_press(&mut app);
        assert!(matches!(app.front, Some(FrontScreen::WorldSelect)));
        assert!(app.play_world.is_none());
        assert!(app.front_hint.is_none(), "an invalid world notices nothing");
        assert_eq!(app.audio.played_count(), before);

        // The agreeing pair still launches (Classic + Classic).
        let mut app = flow_app(None, Vec::new(), Vec::new());
        open_world_select(&mut app, vec![world_entry("Classic")]);
        frames(&mut app, 13);
        let (_, l, _) = world_screen(&app);
        app.mouse_pos = centre(ui::world_select::card_layout(l.list, 0, false).play);
        front_press(&mut app);
        assert_eq!(
            app.front, None,
            "a joinable world launches (`FlowClick::WorldPlay`)"
        );
    }

    #[test]
    fn world_select_rename_row_opens_the_keyboard_after_the_lockout() {
        // The owner's dead Rename row: `RenameButtonClick`
        // (`UIWorldListItem.cs:407-417`) opens the world-naming keyboard.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        open_world_select(&mut app, vec![world_entry("W1")]);
        frames(&mut app, 13);
        assert!(!app.pointer.clicks_disabled());
        let (_, l, _) = world_screen(&app);
        let c0 = ui::world_select::card_layout(l.list, 0, false);
        app.mouse_pos = centre(c0.rename);
        front_press(&mut app);
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("Rename opens the world-naming keyboard");
        };
        // `UIWorldListItem.cs:411`: `Lang.menu[48]`, the card's name,
        // `allowEmpty: true`, the 27 cap; `this._data` rides the session.
        assert_eq!(session.request.label, ui::keyboard::enter_world_name());
        assert_eq!(session.request.initial, "W1");
        assert!(session.request.allow_empty);
        assert_eq!(session.request.max_length, 27);
        assert_eq!(session.tail, KeyboardTail::WorldRename);
        assert_eq!(session.rename_index, Some(0));
        assert_eq!(session.back, Some(FrontScreen::WorldSelect));
    }

    #[test]
    fn world_rename_submit_rewrites_the_file_and_reopens_the_select() {
        // `OnFinishedSettingName` (`UIWorldListItem.cs:419-424`) ->
        // `WorldGen.RenameWorldCallBack` (`WorldGen.cs:6673-6699`): the header
        // name is rewritten; the callback's cue (10) and `menuMode = 6` live in
        // `WorldFileData.GetRenameCallback` (`IO/WorldFileData.cs:469-480`, sound
        // at `:476`) and `Rename` (`:447-456`, `menuMode = 6` at `:453`), which
        // reopen the world select, whose `OnActivate` re-list reads the new name.
        let dir = crate::test_world_helpers::test_scratch("flow-world-rename");
        let path = dir.join("w1.trwld");
        tr_core::save::save(
            &path,
            &World::new("W1".into(), 8, 8),
            &tr_core::save::WorldSide::default(),
        )
        .unwrap();
        let mut w = world_entry("W1");
        w.path = Some(path.clone());
        let request = ui::keyboard::Request {
            label: ui::keyboard::enter_world_name(),
            initial: "W1".into(),
            allow_empty: true,
            max_length: 27,
            context: ui::keyboard::Context::Text,
        };
        let state = ui::keyboard::KeyboardState::new(&request);
        let mut app = flow_app(
            Some(FrontScreen::Keyboard(Box::new(KeyboardSession {
                request,
                state,
                back: Some(FrontScreen::WorldSelect),
                tail: KeyboardTail::WorldRename,
                rename_index: Some(0),
                text_tint: [1.0; 4],
            }))),
            vec![],
            vec![w],
        );
        app.keyboard_character('Z');
        let before = app.audio.played_count();
        app.keyboard_submit();
        assert_eq!(app.front, Some(FrontScreen::WorldSelect));
        assert!(app.menu.is_none(), "the invariant holds");
        assert!(
            app.audio.played_count() >= before + 2,
            "the submit cue (10) + the rename callback's cue (10, WorldFileData.cs:476)"
        );
        // The file's header carries the trimmed typed name; the stem stays.
        let raw = std::fs::read(&path).unwrap();
        let (world, _) = tr_core::save::parse(&raw).unwrap();
        assert_eq!(world.name, "W1Z");
        assert!(path.exists(), "the file keeps its stem");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn world_select_delete_row_parks_the_confirm_page_after_the_lockout() {
        // `DeleteButtonClick` (`UIWorldListItem.cs:347-359`) parks the target
        // and sets `menuMode = 9`; its handler is subscribed only while the
        // entry is not a favourite (`:152-155`), and `FavoriteButtonClick`
        // (`:439`/`:444`) clears/sets that subscription on each toggle.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        let mut w = world_entry("W1");
        w.is_favorite = true;
        open_world_select(&mut app, vec![w]);
        let dir = crate::test_world_helpers::test_scratch("flow-delete-gate");
        for w in &mut app.worlds {
            w.path = Some(dir.join("terrustaria-delete-gate.trwld"));
        }
        frames(&mut app, 13);
        assert!(!app.pointer.clicks_disabled());
        let (_, l, _) = world_screen(&app);
        let c0 = ui::world_select::card_layout(l.list, 0, false);
        app.mouse_pos = centre(c0.delete);
        front_press(&mut app);
        assert!(
            app.menu.is_none() && matches!(app.front, Some(FrontScreen::WorldSelect)),
            "a favourited row never subscribes DeleteButtonClick (`:152-155`)"
        );
        // `FavoriteButtonClick` (`:439`) un-favourites the row, re-subscribing
        // the delete handler (`:444`); the next Delete click parks mode 9.
        app.mouse_pos = centre(c0.favorite);
        front_press(&mut app);
        assert!(
            !app.worlds[0].is_favorite,
            "the star click toggles the favourite marker"
        );
        app.mouse_pos = centre(c0.delete);
        front_press(&mut app);
        assert!(
            matches!(app.menu, Some(ref m) if m.page == menu::Page::ConfirmDeleteWorld),
            "Delete parks the mode-9 confirm page"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn world_select_new_and_favorite_rows_answer_after_the_lockout() {
        // The owner's New and Favorite rows: `NewWorldClick`
        // (`UIWorldSelect.cs:110-116`) opens the creator, whose `SetDefaultOptions`
        // (`UIWorldCreation.cs:300,314-327`) replaces the name with the
        // `AssignRandomWorldName` composition (`:1007-1028`); `FavoriteButtonClick`
        // (`UIWorldListItem.cs:431-450`) toggles
        // the list's favourite marker. The fixture entry keeps `path: None`,
        // so the toggle writes nothing to `favorites.json` anywhere.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        open_world_select(&mut app, vec![world_entry("W1")]);
        frames(&mut app, 13);
        assert!(!app.pointer.clicks_disabled());
        let (_, l, favorites) = world_screen(&app);
        assert!(!favorites[0]);

        let c0 = ui::world_select::card_layout(l.list, 0, false);
        app.mouse_pos = centre(c0.favorite);
        front_press(&mut app);
        assert!(
            app.worlds[0].is_favorite,
            "Favorite toggles the entry's marker (`ToggleFavorite`)"
        );
        front_release(&mut app);

        app.mouse_pos = centre(l.new);
        front_press(&mut app);
        assert!(
            matches!(app.front, Some(FrontScreen::WorldCreation(_))),
            "New opens the world creator"
        );
    }

    #[test]
    fn entry_lockout_expires_on_a_live_front_screen() {
        // The regression itself, stripped of the click table: the countdown
        // must advance while the 888 side is live. It used to sit inside
        // `frame()`'s `menu.is_none() && front.is_none()` branch, which a live
        // front screen makes unreachable — every button of every front screen
        // was then permanently dead.
        let mut app = flow_app(None, Vec::new(), Vec::new());
        open_world_select(&mut app, vec![world_entry("W1")]);
        assert!(app.pointer.clicks_disabled());
        assert!(
            app.menu.is_none() && app.front.is_some(),
            "the regime the bug lives in: a live front screen, no menu"
        );
        frames(&mut app, 13);
        assert!(!app.pointer.clicks_disabled());
    }

    /// One list entry for the flow tests: playable, optionally deletable (the
    /// `DeleteButtonClick` gate, `UICharacterListItem.cs:243-255`).
    fn entry(name: &str, deletable: bool) -> ui::save_list::PlayerEntry {
        ui::save_list::PlayerEntry {
            name: name.into(),
            difficulty: 0,
            life_max: 100,
            mana_max: 20,
            is_favorite: false,
            playable: true,
            load_status: 0,
            deletable,
            path: None,
            appearance: ui::save_list::Appearance::default(),
            inv_favorites: 0,
            // A fake card carries no `.plr` tail: no play time/`LastPlayed`.
            play_time_ticks: 0,
            last_played: 0,
        }
    }

    /// A headless App for the flow tests: no window/GPU/renderer, the audio
    /// pair without a content dir, an 8x8 world — everything the flow state
    /// does not read stays at its cheap default. `screen_size()` falls back
    /// to the deterministic 1280x720, so the tests aim the pointer through
    /// the same layout the click handler builds.
    /// Swap the flow fixture's 8x8 stub world for a vanilla-scale 220x220 one
    /// (plus its dependent liquid/map-section state) before a test runs the
    /// in-world frame branch. `WorldGen.UpdateWorld`'s growth picks draw
    /// `Next(10, maxTilesX - 10)` and `Next((int)worldSurface - 1,
    /// maxTilesY - 20)` (`WorldGen.cs:72342`, `:72378-72391`); on an 8x8 stub that
    /// range inverts (`min > max`) and `UnifiedRandom::next_range`'s
    /// `UnifiedRandom.cs:121-133` parity assert fires, while every real
    /// Terraria world is at least 200 tiles tall.
    pub(crate) fn install_frame_world(app: &mut App) {
        app.world = World::new("frame".into(), 220, 220);
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        app.section_manager = crate::map_sections::MapSections::new(220, 220);
        if app.player.is_some() {
            app.player = Some(crate::player::Player::spawn(&app.world));
        }
    }

    pub(crate) fn flow_app(
        front: Option<FrontScreen>,
        players: Vec<ui::save_list::PlayerEntry>,
        worlds: Vec<ui::save_list::WorldEntry>,
    ) -> App {
        let world = World::new("flow".into(), 8, 8);
        let liquids = LiquidSystem::new(&world);
        let world_seed = world.seed;
        let liquid_rand = tr_core::UnifiedRandom::new(world_seed as i32);
        let section_manager = crate::map_sections::MapSections::new(world.width, world.height);
        // `Main.cs:6763-6765` (`OnWorldLoad`): `new AmbienceServer()` pays
        // `ResetSpawnTime()`'s `Main.rand.Next(600, 7200)` at world load
        // (`AmbienceServer.cs:57-59`, `:131-138`) on the world's global stream.
        // A09-0072: `NamedRngs` is built before the cloud load rolls so
        // `weatherCounter` (`WorldFile.cs:777`) draws on the bare `global()`.
        let mut rngs = NamedRngs::new(world_seed as i32);
        let mut cloud_field = crate::cloud::CloudField::new(world.seed);
        cloud_field.arm_weather_counter(rngs.global()); // L1-7 (`WorldFile.cs:777`)
        let mut ambience = crate::ambience::Ambience::new_at_world_load(
            rngs.global(),
            world
                .seeds
                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
        );
        let mut app = App {
            capture_frame_buffer: None,
            chat_opened_frame: 0,
            counts_as_host: false,
            counts_as_host_slots: [false; 256],
            destroyer_hb: std::cell::Cell::new(Vec2::ZERO),
            capture_scaled_buffer: None,
            capture_family: None,
            // The `Main.cs:2383-2387` load reset (strength 0, x/y -1).
            ambient_waterfall: (0.0, -1.0, -1.0),
            ambient_lavafall: (0.0, -1.0, -1.0),
            ambient_lava: (0.0, -1.0, -1.0),
            ambient_counter: 0.0,
            craft_filter: None,
            craft_opened_without_filter: true,
            craft_filters: crate::craft_filter::FilterBoard::default(),
            bestiary: tr_core::bestiary::WorldBestiary::new(),
            research: crate::research::ResearchTracker::default(),
            play_time_base_ticks: 0,
            play_time_started: None,
            last_research_version: 0,
            town_rooms: crate::town::TownRooms::new(),
            shimmered_npcs: crate::town::ShimmeredTownNpcs::new(),
            bestiary_open: false,
            bestiary_selected: None,
            bestiary_ui: crate::ui::bestiary_screen::BestiaryUi::default(),
            bestiary_button_mouse_over: false,
            chat: crate::chat::ChatMonitor::default(),
            achievements: crate::achievements::AchievementManager::registry(),
            achievements_open: crate::env::achievements_open(),
            achievements_scroll: 0.0,
            achievements_order: Vec::new(),
            achievement_advisor_mouse_over: false,
            achievements_categories: [true; 4],
            debug_commands_open: false,
            debug_commands_search: String::new(),
            debug_commands_scroll: 0.0,
            debug_commands_scroll_drag: None,
            debug_commands_back_sounded: false,
            debug_commands_back_faded: false,
            debug_commands_handle_hover: false,
            debug_commands_search_button_hover: false,
            debug_commands_cancel_hover: false,
            debug_commands_click_left: None,
            debug_commands_right_down: false,
            debug_loadouts_open: false,
            debug_loadouts: Vec::new(),
            debug_loadouts_search: String::new(),
            debug_loadouts_last_search: String::new(),
            debug_loadouts_scroll: 0.0,
            debug_loadouts_scroll_drag: None,
            debug_loadouts_back_sounded: false,
            debug_loadouts_back_faded: false,
            debug_loadouts_handle_hover: false,
            debug_loadouts_search_button_hover: false,
            debug_loadouts_cancel_hover: false,
            debug_loadouts_click_left: None,
            debug_loadouts_right_down: false,
            world_advanced_glitch: ui::world_creation_advanced::EverythingGlitch::default(),
            world_icon_state: ui::world_select::WorldIconState::default(),
            world_advanced_keep_glitch: false,
            publish_list_keep_scroll: false,
            issue_reporter: ui::reports::GeneralIssueReporter::default(),
            issue_indicator: ui::reports::IssueIndicator::default(),
            achievements_scroll_drag: None,
            achievements_click_left: None,
            achievements_back_sounded: false,
            achievements_back_faded: false,
            achievements_handle_hover: false,
            notifications: ui::notifications::NotificationsTracker::default(),
            emotes: crate::emotes::EmoteSystem::default(),
            emote_scroll_drag: None,
            emotes_click_left: None,
            banners: crate::banners::BannerSystem::default(),
            fake_cursor: crate::banners::FakeCursorItem::default(),
            net_stores: crate::app::netmodules::NetStores::default(),
            town_look_timer: 0.0,
            town_arrival: crate::town_arrival::ArrivalState::new(),
            town_spawn: crate::town_spawn::TownSpawnStatics::default(),
            town_spawn_requests: Vec::new(),
            reuse_delay: 0.0,
            pending_item_reuse: false,
            alt_function_use: 0,
            window: None,
            gpu: None,
            renderer: None,
            post: None,
            noise_tex: None,
            noir_noise_tex: None,
            dst_noise_tex: None,
            water_mask: None,
            targets: None,
            target_compositor: None,
            // `Main.cs:958`: the twin of `App::new` — 99 = "refresh no layer
            // group" until the lighting phase cycle publishes one.
            layer_render_count: 99,
            capture_light_params: None,
            scene_state: tr_core::scene::SceneState::new(),
            sandstorm: tr_core::scene::Sandstorm::new(),
            sandstorm_sky: crate::render::sandstorm_sky::SandstormSky::default(),
            filter_driver: crate::app::filters::FilterDriver::new(),
            atlas: None,
            combat_texts: Vec::new(),
            popup_texts: crate::popup_text::Pool::default(),
            static_sheets: None,
            fonts_cache: None,
            font_atlas: None,
            requested_tile_sheets: Default::default(),
            requested_wall_sheets: Default::default(),
            world,
            lookups: assets::Lookups::default(),
            cloud_field,
            sky: SkyAssets::default(),
            bg_style: 0,
            bg_delay: 0,
            // `Main.instantBGTransitionCounter = 2` (`Main.cs:816`).
            bg_instant: 2,
            black_fade_in: 0,
            render_now: false,
            // `Main.bgAlphaFrontLayer[0]`/`bgAlphaFarBackLayer[0]` = 1f
            // (`Main.cs:6891-6892`), the same boot state as `App::new`.
            bg_alpha_front: {
                let mut a = [0.0; 16];
                a[0] = 1.0;
                a
            },
            bg_alpha_far: {
                let mut a = [0.0; 16];
                a[0] = 1.0;
                a
            },
            forest_hills: [[7, 8]; 4],
            forest_bg_anim: Default::default(),
            bg_flash: Default::default(),
            stars: crate::star_field::StarField::new(world_seed),
            player_assets: PlayerAssets::default(),
            player: None,
            follow_player: false,
            player_step: FixedStepper::new(1.0 / 60.0, 8),
            npc_step: FixedStepper::new(1.0 / 60.0, 8),
            npcs: Vec::new(),
            talk_npc: None,
            npc_chat_text: String::new(),
            chat_text_override: None,
            tracked_boss: std::cell::Cell::new(None),
            npc_chat_last_hovered: -1,
            sign_cancel_cache: String::new(),
            sign_inline: None,
            sign_hover: -1, // `Main.cs:2231`
            sign_bubble: false,
            sign_x: 0,
            sign_y: 0,
            prevent_joja_cola_dialog: false,
            reroll_dryad_text: 0,
            npc_assets: NpcAssets::default(),
            npc_timer: 0.0,
            next_worm_id: 1,
            next_npc_uid: 1,
            plant_boss_uid: 0,
            shop_npc: None,
            shop_index: 0,
            shop_stock: Vec::new(),
            shop_sellback: crate::shop::SellbackHelper::default(),
            in_reforge_menu: false,
            reforge_slot: crate::item::EMPTY_SLOT,
            reforge_favorite: false,
            reforge_cooldown: 0,
            mouse_reforge: false,
            reforge_scale: 0.8, // `Main.cs:2129`
            // W4-f37 — the hair window's boot state (the App::new twin).
            hair_window: false,
            old_hair_style: 0,
            old_hair_color: [0, 0, 0],
            hair_start: 0,
            hair_h_bar: -1.0,
            hair_s_bar: -1.0,
            hair_l_bar: 1.0,
            hair_buy_hover: false,
            hair_cancel_hover: false,
            hair_grab_slider: 0,
            revenge_markers: Vec::new(),
            revenge_tick: 0,
            revenge_next_id: 0,
            shop_mood: 1.0,
            npc_chat_portrait_frame_counter: 0,
            discount_available: false,
            shop_closed_flag: false,
            creative_powers: crate::creative::CreativePowers::new(),
            game_mode_difficulty_override: None,
            journey: ui::journey::JourneyMenu::default(),
            #[cfg(feature = "debug")]
            debug_panel: tr_debug::Panel::new(),
            favorite_slots: Vec::new(),
            play_world: None,
            world_gen_job: None,
            newly_generated_world: None,
            capture: crate::capture::CaptureManager::default(),
            invasion_spawn_timer: 0.0,
            spawn_no_cycle: false,
            attack_cd: 0.0,
            inventory: std::array::from_fn(|_| EMPTY_SLOT),
            equip: inv::EquipSlots::empty(),
            equip_page: 0,
            // `Main.EquipPageSelected` (`Main.cs:832`, set at `:43984`/`:43988`) —
            // the page the player picked with the tabs, which
            // `resolve_equip_page()` feeds back into `equip_page` every frame.
            equip_page_selected: 0,
            dye_swap_counter: 0,
            equip_share_flags: 0,
            loadout_change_time: 0.0,
            loadout_mouse_over: -1,
            selected: 0,
            selection: crate::hotbar::SelectionState::new(),
            block_mouse: false,
            // `Main.hotbarScale` (`Main.cs:1782`): slot 0 = 1.0, the rest 0.75.
            hotbar_scales: {
                let mut s = [0.75; HOTBAR];
                s[0] = 1.0;
                s
            },
            inventory_open: false,
            crafting_open: false,
            in_guide_craft_menu: false,
            world_chests: Vec::new(),
            chest_scroll_row: 0,
            chest_button_scales: [0.0; 7],
            chest_button_hovered: [false; 7],
            stack_split: 0,
            quick_craft_stack_split: false,
            stack_delay: 7,
            stack_counter: 0,
            super_fast_stack: 0,
            times_tried_to_fast_stack: 0,
            cursor_override: -1,
            chest_default_name: String::new(),
            text_blinker: ui::chest::TextBlinker::default(),
            npc_chat_blinker: ui::chest::TextBlinker::default(),
            coin_slot: crate::ui::coin_slot::CoinSlotState::new(),
            menu: None,
            front,
            front_backup: None,
            players,
            worlds,
            front_hint: None,
            front_hover_hit: None,
            world_seed_copied: None,
            front_mouse_down: false,
            front_scroll: 0.0,
            front_scroll_drawn: 0.0,
            char_select_scroll: 0.0,
            world_select_scroll: 0.0,
            front_scroll_drag: None,
            front_scroll_drag_enabled: false,
            front_scroll_handle_hover: false,
            session_draft: None,
            play_player: None,
            loaded_player_path: None,
            menu_server: false,
            pending_mp_join: false,
            host_pending: false,
            host_world: None,
            vk_grid: false,
            settings: settings::Settings::default(),
            player_name: "flow".into(),
            net: NetRole::Off,
            remote_players: HashMap::new(),
            local_id: 0,
            nearby_active_npcs: HashMap::new(),
            net_timer: 0.0,
            net_state: crate::net::client_state::NOT_CONNECTED,
            net_pending_sections: Vec::new(),
            net_info: None,
            server_max_net_players: 255,
            server_remote_endpoint: None,
            platform_users: std::collections::HashMap::new(),
            net_status_text: String::new(),
            net_status_max: 0,
            net_status_count: 0,
            net_status_flags: 0,
            net_last_recv: std::time::Instant::now(),
            net_dropped: false,
            net_dispatch_mode: None,
            net_unacked_teleports: std::collections::HashMap::new(),
            net_npcs: std::collections::HashMap::new(),
            net_npcs_dirty: false,
            net_pending_damages: Vec::new(),
            net_npc_states: std::collections::HashMap::new(),
            net_npc_outbox: Vec::new(),
            net_npc_despawns: Vec::new(),
            net_npc_uid_slot: std::collections::HashMap::new(),
            net_npc_last_info: std::collections::HashMap::new(),
            proj_sync: crate::app::net_proj_sync::ProjSync::default(),
            net_proj_outbox: Vec::new(),
            net_proj_prev: std::collections::HashMap::new(),
            net_sync_cadence_timer: 0.0,
            net_player_presync_timer: 0.0,
            net_player_presync_done: false,
            net_interp_timer: 0.0,
            npc_offset_delay_time: 60,
            net_npc_gen: std::collections::HashMap::new(),
            net_items: std::collections::HashMap::new(),
            net_items_dirty: false,
            net_item_last: std::collections::HashMap::new(),
            net_item_tweaks_outbox: Vec::new(),
            net_instanced_outbox: Vec::new(),
            net_reserved: std::collections::HashMap::new(),
            net_reserved_age: std::collections::HashMap::new(),
            net_ps_last: crate::net::PlayerState::default(),
            net_controls_state: crate::net::PlayerState::default(),
            net_client_clone: crate::app::net_player_sync::ClientClone::default(),
            net_clone_items: std::collections::HashMap::new(),
            net_client_counter: 0,
            net_player_outbox: Vec::new(),
            net_play_counter: 0,
            last_item_update: 0,
            net_npc_slots: Vec::new(),
            net_ping_at: None,
            net_ping_waiting: false,
            net_rtt_ms: 0,
            last_ping_pos: Vec2::ZERO,
            last_ping_at: None,
            join_target: None,
            auto_pass: false,
            map: None,
            map_queue: crate::map::MapUpdateQueue::default(),
            section_manager,
            debug_unlock_map: 0,
            map_grab: None,
            map_wheel_pending: 0.0,
            hotbar_wheel_pending: 0,
            minimap_hover: None,
            minimap_button_flag: None,
            map_style: 1,
            // `Main.teamCooldown` starts clear (0); `teamCooldownLen = 300`
            // (`Main.cs:1048-1050`).
            team_cooldown: 0,
            pvp_icons_forced: false,
            audio: audio::Audio::new(None),
            music: audio::MusicSystem::new(None),
            autosave_elapsed: std::time::Duration::ZERO,
            autosave_start: None,
            autosave_toon_done: false,
            anim_clock_anchor: None,
            mouse_item: EMPTY_SLOT,
            mouse_favorited: false,
            delay_use_item: false,
            quick_mana_prev: true,
            mouse_npc_index: -1,
            mouse_npc_type: -1,
            ui_left_press: false,
            ui_right_press: false,
            map_left_press: false,
            unity_mouse_over: false,
            capture_left_release: false,
            ui_right_release: false,
            control_throw: false,
            drop_right_edge: false,
            raw_right_press: false,
            no_throw: 0,
            block_interaction_with_projectiles: 3,
            last_mouse_interface: false,
            chat_mouse_interface: false,
            fullmap_close_mouse_claim: false,
            void_lens_selection: Vec::new(),
            slot_glow: crate::ui::glow::GlowState::default(),
            new_and_shiny: [false; crate::inv::INV_SLOTS],
            // `Main.mouseRightRelease` starts false (`Main.cs:1790`).
            ui_right_release_latch: false,
            ui_left_release: false,
            buff_alpha: [0.0; crate::buffs::MAX_BUFFS],
            buff_removals: Vec::new(),
            focus_recipe: 0,
            selected_recipe: None,
            craft_last_available: Vec::new(),
            craft_grid_entries: Vec::new(),
            craft_grid_shown: Vec::new(),
            craft_reset_for_guide_item: None,
            craft_scroll: 0.0,
            craft_scroll_drag: None,
            craft_scroll_hover: false,
            nearby_crafting_mouse_over: false,
            current_recipe_being_crafted: -1,
            prevent_craft_click: false,
            pointer: ui::pointer::PointerState::default(),
            pointer_ms: 0.0,
            pointer_event: None,
            mouse_pos: Vec2::ZERO,
            // S1-W4-g81 residuals — the WiresUI state the App::new ctor
            // carries (`WiresUI.cs:23`/`:92-95` — the static ctor seeds
            // ToolMode = Red; the radial starts closed), mirrored here so
            // the test ctor matches (the two-literal census, the c42
            // fold-133 wire_tool_mode precedent).
            wire_tool_mode: ui::wires_ui::TOOL_MODE_DEFAULT,
            wires_radial: ui::wires_ui::WiresRadial::default(),
            cursor: ui::cursor::CursorState::default(),
            // S1-W4-g81 residuals — the held-tool cursor-icon latch +
            // the 10-frame cache (`Main.cs:2597-2601`, `ItemIconCacheUpdate`
            // `:47754-47758`), both start off.
            item_icon_cache_pos: Vec2::ZERO,
            item_icon_cache_kind: 0,
            item_icon_cache_time: 0,
            cursor_item_icon_enabled: false,
            // W4-g86 research/244 phase 1 — the four cursorItemIcon fields
            // (`Player.cs:1834-1842`, the C# defaults 0/""/0/false).
            cursor_item_icon_id: 0,
            cursor_item_icon_text: String::new(),
            cursor_item_icon_push: 0,
            cursor_item_icon_reversed: false,
            os_cursor_hidden: None,
            mine_down: false,
            place_down: false,
            mine_target: None,
            mine_timer: 0.0,
            mine_hardness: 0.0,
            mine_wall_hits: 0,
            mine_crack_styles: crate::render::tile_cracks::CrackStyles::new(),
            mine_crack_rng: tr_core::UnifiedRandom::new(world_seed as i32),
            tile_draw_rand: tr_core::UnifiedRandom::new(world_seed as i32),
            place_prev_down: false,
            place_released: false,
            mine_prev_down: false,
            mine_released: false,
            item_time: 0.0,
            item_time_max: 0.0,
            tool_time: 0.0,
            hit_tile: tr_core::hit_tile::HitTile::new(),
            hit_replace: tr_core::hit_tile::HitTile::new(),
            pound_release: false,
            mining_can_hit_walls: true,
            edit_target: None,
            smart_cursor: Default::default(),
            smart_cursor_used: false,
            smart_interact: Default::default(),
            ingame_options: crate::ui::ingame_options::IngameOptions::new(),
            world_path: PathBuf::new(),
            dev_break: None,
            dev_place: Vec::new(),
            camera: Vec2::ZERO,
            camera_state: Default::default(),
            camera_modifiers: Default::default(),
            gfx_quality: Default::default(),
            world_events: Default::default(),
            debug_shared: Default::default(),
            stop_timeouts: false,
            event_skies: crate::event_skies::EventSkies::new(world_seed),
            event_skies_accumulator: 0.0,
            zoom: 1.0,
            last_draw_zoom: 1.0,
            zoom_pinned: false,
            debug: false,
            debug_overlay: false,
            draw_diag: 0,
            net_diag: false,
            show_frame_rate: false,
            draw_release: true,
            net_release: true,
            frame_release: true,
            rgb_release: true,
            text_backspace_repeat: Default::default(),
            text_backspace_old: false,
            alt_enter_latch: true,
            release_inventory: true,
            all_chest_stack_hover: false,
            inventory_sort_hover: false,
            hotbar_lock_hover: false,
            toggle_acc_hover: -1,
            house_banners: Vec::new(),
            worldgen_debug_open: false,
            worldgen_debug_search: String::new(),
            worldgen_debug_ui: ui::worldgen_debug::OverlayState::default(),
            can_show_meteor_fall: false,
            guide_item: crate::item::EMPTY_SLOT,
            wheel_accum: (0, 0.0),
            keys: HashSet::new(),
            physical_keys: HashSet::new(),
            keybinds: crate::input_map::default_binds(),
            map_binds: crate::input_map::default_map_binds(),
            mount_prev: true,
            quick_heal_prev: true,
            // S1-B-3 (the `App::new` comment carries the citations): an
            // unpaused, focused boot with the counter at the C# reset value.
            game_paused: false,
            window_focused: true,
            ime_composition: false,
            sign_ime_anchor: None,
            mouse_back_held: false,
            mouse_middle_held: false,
            mouse_forward_held: false,
            game_update_count: 65536,
            stepper: crate::world_stepper::WorldUpdateStepper::new(),
            step_input_down: false,
            step_input_was: false,
            mouse_down: false,
            mouse_prev_down: false,
            mouse_tick_prev: Vec2::ZERO,
            mouse_tick_delta: Vec2::ZERO,
            last_frame: Instant::now(),
            frame_history: VecDeque::new(),
            last_stats: tr_render::sprite::RenderStats::default(),
            bench_frames: None,
            bench_samples: Vec::new(),
            frame_count: 0,
            shot_path: None,
            shot_at: 0,
            atlas_stats: (0, 0, 0, 0),
            light: LightMap::new(),
            scratch: DrawScratch::default(),
            tile_stats: TileDrawStats::default(),
            stats_on: false,
            stats_acc: StatsAcc::default(),
            debug_cache: DebugCache::default(),
            light_mode: LightMode::Color,
            legacy_light: None,
            // `public static byte mouseTextColor;` (`Main.cs:1784`) defaults to 0.
            mouse_text_color: 0,
            mouse_text_color_dir: 1,
            eclipse_light: 0.0,
            mushroom_light_influence: 0.0,
            // `Main.invAlpha = 1f; Main.invDir = 1f` (`Main.cs:1386-1388`).
            inv_pulse: crate::ui::inv_pulse::InvPulse::default(),
            hide_ui: false,
            release_ui: true,
            release_map_style: false,
            demon_torch: 1.0,
            demon_torch_dir: 1.0,
            master_color: 1.0, // `Main.cs:1334-1336`
            master_color_dir: 1,
            // `Main.cs:1330-1332`: martianLight 1, dir 1.
            martian_light: 1.0,
            martian_light_dir: 1.0,
            disco: [255, 0, 0],
            disco_style: 0,
            light_rng_seed: world_seed | 1,
            anim_time: 0.0,
            time_for_visuals: 0.0,
            liquids,
            liquid_step: FixedStepper::new(1.0 / 60.0, 8),
            liquid_clock: tr_core::liquid_draw::LiquidAnimClock::default(),
            waterfall: tr_core::waterfall::WaterfallManager::new(),
            waterfall_step: FixedStepper::new(1.0 / 60.0, 8),
            tile_anim: tr_core::drawdata_anim::TileAnimator::new(),
            tile_anim_step: FixedStepper::new(1.0 / 60.0, 8),
            temporary_animations: crate::drawdata_cases_b::TemporaryAnimations::new(),
            cages: tr_core::drawdata_cages::CritterCageAnimator::new(world_seed as i32),
            critter_cage: false,
            wiring: tr_core::wiring::Wiring::new(),
            golf_state: tr_core::golf_state::GolfState::new(),
            wiring_step: FixedStepper::new(1.0 / 60.0, 8),
            portal_points: [[-1, -1]; 256],
            portal_any_at_all: false,
            portal_cooldown_players: [0; 256],
            portal_cooldown_npcs: [0; 200],
            te_step: FixedStepper::new(1.0 / 60.0, 8),
            growth_step: FixedStepper::new(1.0 / 60.0, 8),
            ore_tiers: tr_core::ores::SavedOreTiers::new(),
            rain: Rain::new(world_seed),
            sand: crate::sand::Sand::new(1),
            dust: {
                // The `Main.dust[6001]` init with the type-34 wet probe (see
                // App::new — S1-E-1 phase 2).
                let mut dust = tr_core::particles::DustPool::new();
                dust.set_wet_probe(Box::new(crate::player::wet_collision));
                dust
            },
            // `Main.waterStyle`'s static default (research/116 gap 4).
            water_style: 0,
            wind: tr_core::wind::Wind::new(world_seed as u32),
            world_tick_step: FixedStepper::new(1.0 / 60.0, 8),
            time_step: FixedStepper::new(1.0 / 60.0, 8),
            world_phase_step: FixedStepper::new(1.0 / 60.0, 8),
            // `Main.atmo` starts at its surface value (`App::new`), unlike the
            // declaration default 0 (`Main.cs:2701`); recomputed per draw.
            atmo: 1.0,
            scene_metrics: tr_core::scene::SceneMetrics::new(),
            ambience,
            slime_sky: crate::slime_sky::SlimeSky::new(world_seed),
            lantern_sky: crate::render::lantern_sky::LanternSky::new(world_seed),
            lantern_sky_step: FixedStepper::new(1.0 / 60.0, 8),
            tree_wind_counter: 0.0,
            grass_wind_counter: 0.0,
            sunflower_wind_counter: 0.0,
            sunflower_wind_step: FixedStepper::new(1.0 / 60.0, 8),
            vine_wind_counter: 0.0,
            gore: tr_core::gore::GorePool::new(),
            ambient_wind: crate::world_sim::ambient_wind::AmbientWindSystem::new(
                world_seed as i32,
            ),
            entity_lights: crate::entity_lights::EntityLights::default(),
            ess_scale: 1.0,
            ess_dir: -1,
            liquid_alpha: [0.0; 15],
            items: Vec::new(),
            rngs,
            item_step: FixedStepper::new(1.0 / 60.0, 8),
            dust_step: FixedStepper::new(1.0 / 60.0, 8),
            swing: 0.0,
            swing_style: 0,
            swing_kind: 0,
            swing_aim: 0.0,
            shot_fired: false,
            swing_max: 0.0,
            whip_snake_refire: false,
            coins: 0,
            projectiles: crate::projectile::ProjectilePool::new(),
            lost_coins: 0,
            lost_coin_string: String::new(),
            death_text: String::new(),
            respawn_skip_frames: 0,
            respawn_skip_available: false,
            invasion_progress: 0,
            invasion_progress_max: 0,
            invasion_progress_icon: 0,
            invasion_progress_wave: 0,
            invasion_progress_display_left: 0,
            invasion_progress_alpha: 0.0,
            invasion_progress_near: false,
            npc_damage_trackers: crate::npc_damage_tracker::NpcDamageTrackerSet::default(),
            music_pitch: 0.0,
            world_evil_good: 0,
            world_evil_evil: 0,
            world_evil_blood: 0,
            tomb_texts: Vec::new(),
            projectile_step: FixedStepper::new(1.0 / 60.0, 8),
            dev_throw: false,
            summon_shot: false,
            world_key: None,
            hell_black_box_bottom: 0.0,
            shopping_settings: crate::happiness::ShoppingSettings::default(),
            custom_currency_for_savings: crate::custom_currency::CURRENCY_NONE,
            net_te_anchors: HashMap::new(),
            net_armor_last: [0; 20],
            liquid_rand,
            ug_back: crate::render::bg_styles::UgBackState {
                style: 0,
                old_style: 0,
                transition: 0.0,
            },
        };
        app.achievements_order =
            crate::ui::achievements::sorted_row_snapshot(&app.achievements);
        app
    }

    #[test]
    fn back_click_lands_the_legacy_main_page_with_the_front_cleared() {
        // The Back row's `menuMode = 0` hop (`UICharacterSelect.cs:116-120`
        // through the table) must clear the 888 side (`Main.cs:52445-52447`'s
        // else branch): the port used to leave `front` live, so the Main page
        // was invisible under the screen and the invariant broke.
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("flow", false)],
            vec![],
        );
        let l = ui::char_select::resolved_layout(
            Vec2::new(1280.0, 720.0),
            app.front_header_w(&ui::char_select::select_player()),
            app.players.len(),
        );
        app.mouse_pos = Vec2::new(l.back[0] + l.back[2] * 0.5, l.back[1] + l.back[3] * 0.5);
        app.handle_front_click();
        // Review Focus 1's invariant: exactly one side is live, and it is the
        // legacy page.
        assert!(app.front.is_none(), "the 888 state clears");
        let m = app.menu.as_ref().expect("the legacy page opens");
        assert_eq!(m.page, P::Main);
    }

    #[test]
    fn char_select_favorite_click_writes_the_sidecar_and_the_relist_reads_it() {
        // The star's live path (A8/F3): `FavoriteButtonClick`
        // (`UICharacterListItem.cs:265-284`) -> `FileData.ToggleFavorite`
        // (`IO/FileData.cs:38-41`) -> `FavoritesFile.SaveFavorite`
        // (`IO/FavoritesFile.cs:27-36`) writes the central `SavePath/favorites.json`
        // (`Main.cs:368`) as `{ "Player": { "Belsin.plr": true } }`, not into
        // the `.plr`; the next re-list (a re-entry into the screen) reads it
        // back. Before the fix the click only flipped the in-memory flag.
        let dir = crate::test_world_helpers::test_scratch("flow-char-fav");
        let path = dir.join("Belsin.plr");
        let mut inventory = [(0i32, 0i32, 0u8); 58];
        inventory[0] = (3507, 1, 0);
        crate::player_file::write_player_file(
            &path,
            &crate::player_file::PlayerFileWrite {
                name: "Belsin".into(),
                difficulty: 0,
                skin_variant: 0,
                hair: 0,
                life: 100,
                life_max: 100,
                mana: 20,
                mana_max: 20,
                ate_artisan_bread: false,
                used_aegis_crystal: false,
                used_arcane_crystal: false,
                used_galaxy_pearl: false,
                used_gummy_worm: false,
                used_ambrosia: false,
                hair_color: [215, 90, 55],
                skin_color: [255, 125, 90],
                eye_color: [105, 90, 75],
                shirt_color: [175, 165, 140],
                undershirt_color: [160, 180, 215],
                pants_color: [255, 230, 175],
                shoe_color: [160, 105, 60],
                inventory,
                inv_favorites: 0,
                used_aegis_fruit: false,
                last_saved_binary: 0,
                ..Default::default()
            },
        )
        .unwrap();

        let mut belsin = entry("Belsin", true);
        belsin.path = Some(path.clone());
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Aaron", true), belsin],
            Vec::new(),
        );
        let layout = |app: &App| {
            ui::char_select::resolved_layout(
                Vec2::new(1280.0, 720.0),
                app.front_header_w(&ui::char_select::select_player()),
                app.players.len(),
            )
        };

        // Belsin is card 1 in the fixture order (Aaron first by name); its
        // star is the hit target.
        let l = layout(&app);
        app.mouse_pos = centre(ui::char_select::card_layout(l.list, 1).favorite);
        app.handle_front_click();

        // The port re-sorts eagerly in the click handler; C# only calls
        // `UIList.UpdateOrder` (a no-op on the unchanged `_orderInList`,
        // `UICharacterListItem.cs:280-292`) and re-lists in
        // `UICharacterSelect.Draw`'s `UpdateFavoritesCache` (`:166-170,175-217`)
        // -> `UpdatePlayersList` (`:146-157`) on the next frame.
        assert!(app.players[0].is_favorite, "the click flips the card");
        assert_eq!(app.players[0].name, "Belsin", "the row re-sorts favourites first");
        assert_eq!(app.players[1].name, "Aaron", "the plain row drops to second");
        let fav_file = crate::player_file::favorites_file_path(&path);
        assert_eq!(fav_file, dir.join("favorites.json"));
        let fav_json = std::fs::read_to_string(&fav_file).expect("favorites.json written");
        assert!(
            fav_json.contains("\"Player\"") && fav_json.contains("\"Belsin.plr\": true"),
            "the click wrote the C# FavoritesFile map: {fav_json}"
        );
        assert!(
            !crate::player_file::favorite_marker_path(&path).exists(),
            "the legacy `<stem>.trfav` sidecar is no longer written"
        );
        let relisted = ui::save_list::list_players(Some(&dir), None, 0);
        assert_eq!(relisted.len(), 1);
        assert!(
            relisted[0].is_favorite,
            "a fresh listing (the screen re-entry) reads the star back"
        );

        // The second click takes it off: the JSON entry turns false (C#
        // `SaveFavorite` stores the bool), the re-list agrees.
        let l = layout(&app);
        app.mouse_pos = centre(ui::char_select::card_layout(l.list, 0).favorite);
        app.handle_front_click();
        assert_eq!(app.players[0].name, "Aaron", "the re-list drops Belsin back");
        assert!(!app.players[1].is_favorite);
        let fav_json = std::fs::read_to_string(&fav_file).expect("favorites.json");
        assert!(
            fav_json.contains("\"Belsin.plr\": false"),
            "SaveFavorite stores the false entry: {fav_json}"
        );
        assert!(!crate::player_file::favorite_marker_path(&path).exists());
        assert!(!ui::save_list::list_players(Some(&dir), None, 0)[0].is_favorite);

        // A vanilla-written `favorites.json` (BOM + `Type -> { file: bool }`)
        // is read without any `.trfav` marker.
        let vdir = dir.join("vanilla");
        std::fs::create_dir_all(&vdir).unwrap();
        let vpath = vdir.join("W.trwld");
        std::fs::write(&vpath, b"").unwrap();
        std::fs::write(
            vdir.join("favorites.json"),
            "\u{feff}{\"World\":{\"W.trwld\":true}}",
        )
        .unwrap();
        assert!(
            crate::player_file::is_favorite_marker(&vpath),
            "a vanilla favorites.json entry marks the world favourite"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_click_opens_the_mode_5_confirm_with_the_front_cleared() {
        // `DeleteButtonClick` (`UICharacterListItem.cs:243-255`) -> `menuMode
        // = 5`: the confirm opens alone, parking the target name/index
        // (`Main.selectedPlayer`).
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Bob", true)],
            vec![],
        );
        let l = ui::char_select::resolved_layout(
            Vec2::new(1280.0, 720.0),
            app.front_header_w(&ui::char_select::select_player()),
            app.players.len(),
        );
        let delete = ui::char_select::card_layout(l.list, 0).delete;
        app.mouse_pos = Vec2::new(delete[0] + delete[2] * 0.5, delete[1] + delete[3] * 0.5);
        app.handle_front_click();
        assert!(app.front.is_none(), "mode 5 clears the 888 state");
        let m = app.menu.as_ref().expect("the confirm opens");
        assert_eq!(m.page, P::ConfirmDeletePlayer);
        assert_eq!(m.confirm_name.as_deref(), Some("Bob"));
        assert_eq!(m.confirm_index, 0);
    }

    #[test]
    fn world_delete_click_opens_the_mode_9_confirm_with_the_front_cleared() {
        // `DeleteButtonClick` (`UIWorldListItem.cs:347-359`) -> `menuMode = 9`
        // — the world twin of the mode-5 hop.
        let mut app = flow_app(
            Some(FrontScreen::WorldSelect),
            vec![],
            vec![ui::save_list::WorldEntry {
                name: "World 1".into(),
                difficulty: 0,
                size_id: 0,
                is_favorite: false,
                valid: true,
                has_been_played: false,
                path: Some(PathBuf::from("World 1.trwld")),
                ..ui::save_list::WorldEntry::default()
            }],
        );
        let l = ui::char_select::resolved_layout(
            Vec2::new(1280.0, 720.0),
            app.front_header_w(&ui::world_select::select_world()),
            app.worlds.len(),
        );
        let delete = ui::world_select::card_layout(l.list, 0, false).delete;
        app.mouse_pos = Vec2::new(delete[0] + delete[2] * 0.5, delete[1] + delete[3] * 0.5);
        app.handle_front_click();
        assert!(app.front.is_none(), "mode 9 clears the 888 state");
        let m = app.menu.as_ref().expect("the confirm opens");
        assert_eq!(m.page, P::ConfirmDeleteWorld);
        assert_eq!(m.confirm_name.as_deref(), Some("World 1"));
        assert_eq!(m.confirm_index, 0);
    }

    #[test]
    fn f1_delete_on_a_card_without_a_save_file_explains_instead_of_dropping_the_click() {
        // WAVE2/F1. The delete click reached the table but the `p.deletable`
        // arm dropped it with `_ => None` — and `enter_front` always prepends a
        // session entry with `deletable: false` (`app/session.rs`), so its
        // Delete button was dead with **no** feedback at all (`UI-INPUT-RUST`
        // §5.2 break 1). C# subscribes `DeleteButtonClick` only when
        // `!_data.IsFavorite` (`UICharacterListItem.cs:115-118`; toggled at
        // `:270-279`, favourites show `UI.CannotDeleteFavorited`, `:177-180`)
        // and every `PlayerFileData` in `Main.PlayerList` is loaded from disk:
        // C# has no file-less "Session" card. The `front_hint` notice
        // (`Menu.hint` is the port's stand-in) is therefore a **port-only**
        // answer for the port's synthetic session card, not a C# behaviour.
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Session", false)],
            vec![],
        );
        let l = ui::char_select::resolved_layout(
            Vec2::new(1280.0, 720.0),
            app.front_header_w(&ui::char_select::select_player()),
            app.players.len(),
        );
        let delete = ui::char_select::card_layout(l.list, 0).delete;
        app.mouse_pos = Vec2::new(delete[0] + delete[2] * 0.5, delete[1] + delete[3] * 0.5);
        app.handle_front_click();
        assert!(
            app.front.is_some(),
            "no confirm page: the click cannot open mode 5 without a file"
        );
        assert!(
            app.front_hint.is_some(),
            "the dead delete must say why, not drop the click silently"
        );
    }

    #[test]
    fn f1_delete_on_a_favorite_card_opens_no_confirm() {
        // C# gates the delete subscription on `!_data.IsFavorite`
        // (`UICharacterListItem.cs:115-118`, re-wired on the favourite toggle
        // `:270-279`): a favourited card's button stays silent and its hover
        // reads `UI.CannotDeleteFavorited` (`:177-180`). The port's hit table
        // returns `DeleteBlocked`, so the click opens no mode-5 confirm.
        let mut fav = entry("Belsin", true);
        fav.is_favorite = true;
        let mut app = flow_app(Some(FrontScreen::CharSelect), vec![fav], vec![]);
        let l = ui::char_select::resolved_layout(
            Vec2::new(1280.0, 720.0),
            app.front_header_w(&ui::char_select::select_player()),
            app.players.len(),
        );
        let delete = ui::char_select::card_layout(l.list, 0).delete;
        app.mouse_pos = Vec2::new(delete[0] + delete[2] * 0.5, delete[1] + delete[3] * 0.5);
        app.handle_front_click();
        assert!(app.menu.is_none(), "no mode-5 confirm for a favourite card");
        assert_eq!(
            app.front,
            Some(FrontScreen::CharSelect),
            "the card list stays live"
        );
        assert!(
            app.front_hint.is_none(),
            "the silent favourite button is not the session-card notice"
        );
    }

    #[test]
    fn f1_delete_on_a_world_without_a_path_explains_instead_of_dropping_the_click() {
        // The world twin: `w.path == None` (`TR_FAKE_WORLDS` cards) dropped
        // `CardAction::Delete(i)` the same silent way (`UI-INPUT-RUST` §5.2).
        let mut app = flow_app(
            Some(FrontScreen::WorldSelect),
            vec![],
            vec![world_entry("Fake 1")],
        );
        let l = ui::char_select::resolved_layout(
            Vec2::new(1280.0, 720.0),
            app.front_header_w(&ui::world_select::select_world()),
            app.worlds.len(),
        );
        let delete = ui::world_select::card_layout(l.list, 0, false).delete;
        app.mouse_pos = Vec2::new(delete[0] + delete[2] * 0.5, delete[1] + delete[3] * 0.5);
        app.handle_front_click();
        assert!(app.front.is_some(), "no confirm page for a path-less world");
        assert!(
            app.front_hint.is_some(),
            "the dead delete must say why, not drop the click silently"
        );
    }

    // --- Task 8: the world creator's flow hops --------------------------------

    /// One fake world entry for the creator's flow tests.
    fn world_entry(name: &str) -> ui::save_list::WorldEntry {
        ui::save_list::WorldEntry {
            name: name.into(),
            difficulty: 0,
            size_id: 1,
            is_favorite: false,
            valid: true,
            has_been_played: false,
            path: None,
            ..ui::save_list::WorldEntry::default()
        }
    }

    fn world_creation_app() -> App {
        flow_app(
            Some(FrontScreen::WorldCreation(
                ui::world_creation::NewWorldDraft::new(1, 0),
            )),
            vec![],
            vec![world_entry("World 1")],
        )
    }

    /// The click handler's layout at the flow tests' deterministic 1280x720.
    fn world_creation_layout(app: &App) -> ui::world_creation::Layout {
        let (sw, sh) = app.screen_size();
        ui::world_creation::layout(Vec2::new(sw, sh), 0.0)
    }

    #[test]
    fn world_new_click_opens_the_creator_with_the_composed_name() {
        // `NewWorldClick` (`UIWorldSelect.cs:110-116`) -> `SetDefaultOptions`
        // (`UIWorldCreation.cs:314-327`): the draft's name is the vanilla
        // `AssignRandomWorldName` composition (`:1007-1028`), not the old
        // `World N` stand-in. `TR_SHOT` pins the composition seed to the
        // world-list count (`pinned_world_name_rng`), so seed 3 is fixed: the
        // literal golden below comes independently from the C# draw order
        // (English `RandomWorldName_*` pools, 4 x `Next(n)` then `Next(10000)`).
        // The seam call stays only as a wiring check. The composition pools
        // need the shipped resources loaded.
        let _lang = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let worlds = vec![world_entry("Alpha"), world_entry("Beta")];
        let mut wiring = ui::world_creation::NewWorldDraft::new(worlds.len(), 0);
        wiring.assign_random_world_name_with(&mut tr_core::UnifiedRandom::new(
            worlds.len() as i32 + 1,
        ));
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], worlds);
        let l = ui::char_select::resolved_layout(
            Vec2::new(1280.0, 720.0),
            app.front_header_w(&ui::world_select::select_world()),
            app.worlds.len(),
        );
        let new = l.new;
        app.mouse_pos = Vec2::new(new[0] + new[2] * 0.5, new[1] + new[3] * 0.5);
        crate::app::tr_hooks::with_pin("TR_SHOT", "1", || app.handle_front_click());
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the New click opens the world creator");
        };
        assert_eq!(
            draft.name, "Fragile Cosmos",
            "golden for pinned seed 3: composition 6 + adjective Fragile + location Cosmos"
        );
        assert_eq!(draft.name, wiring.name, "wiring: the pinned seed reaches the seam");
        assert_ne!(draft.name, ui::world_creation::NewWorldDraft::stand_in_name(2));
        // `SetDefaultOptions` (`UIWorldCreation.cs:314-327`): the Classic
        // session player seeds Normal/Medium/Random.
        assert_eq!(draft.size, 1);
        assert_eq!(draft.difficulty, 0);
        assert_eq!(draft.evil, 0);
        assert!(app.menu.is_none(), "the invariant holds");
    }

    #[test]
    fn resort_worlds_uses_the_active_players_difficulty() {
        // `UpdateWorldsList`'s first key (`UIWorldSelect.cs:156`) is
        // `CanWorldBeJoinedByActivePlayer` (`:177-180`): the active player's
        // Journey flag (difficulty 3) must match the world's GameMode 3.
        // `enter_front`'s re-list and the favourite toggle both ride
        // `App::resort_worlds`, so the key is no longer the hardcoded `false`.
        fn world(name: &str, difficulty: u8) -> ui::save_list::WorldEntry {
            ui::save_list::WorldEntry {
                difficulty,
                ..world_entry(name)
            }
        }
        // A Classic session player (`difficulty 0`, the default): the Classic
        // world joins, the Journey world does not, so Classic sorts first.
        let mut app = flow_app(
            Some(FrontScreen::WorldSelect),
            vec![],
            vec![world("Journey", 3), world("Classic", 0)],
        );
        app.resort_worlds();
        let names: Vec<&str> = app.worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["Classic", "Journey"],
            "a Classic player joins Classic worlds first"
        );
        // A Journey session player (`Main.ActivePlayerFileData.Player.difficulty
        // == 3`): the Journey world sorts first.
        app.session_draft = Some(ui::char_creation::NewPlayerDraft {
            difficulty: 3,
            ..Default::default()
        });
        app.worlds = vec![world("Classic", 0), world("Journey", 3)];
        app.resort_worlds();
        let names: Vec<&str> = app.worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["Journey", "Classic"],
            "a Journey player joins Journey worlds first"
        );
    }

    #[test]
    fn world_creation_back_click_reopens_world_select() {
        // `Click_GoBack` -> `GoBack` -> `OpenWorldSelectUI`
        // (`UIWorldCreation.cs:669-678`) — no discard confirm on this screen.
        let mut app = world_creation_app();
        let l = world_creation_layout(&app);
        app.mouse_pos = Vec2::new(l.back[0] + l.back[2] * 0.5, l.back[1] + l.back[3] * 0.5);
        app.handle_front_click();
        assert_eq!(app.front, Some(FrontScreen::WorldSelect));
        assert!(app.menu.is_none(), "the invariant holds");
    }

    #[test]
    fn world_creation_option_clicks_update_the_draft() {
        // `ClickSizeOption`/`ClickDifficultyOption`/`ClickEvilOption`/
        // `ClickRandomizeName` (`UIWorldCreation.cs:497-575`): the picks land
        // in the draft; the display order maps Journey/Classic/Expert/Master
        // to the ids 3/0/1/2.
        let _lang = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = world_creation_app();
        let l = world_creation_layout(&app);
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        app.mouse_pos = centre(l.difficulty_buttons[2]); // Expert
        app.handle_front_click();
        app.mouse_pos = centre(l.size_buttons[2]); // Large
        app.handle_front_click();
        app.mouse_pos = centre(l.evil_buttons[1]); // Corruption
        app.handle_front_click();
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the options clicked on the live creator");
        };
        assert_eq!(draft.difficulty, 1);
        assert_eq!(draft.size, 2);
        assert_eq!(draft.evil, 1);
        // Give the draft a non-default name so a no-op click cannot match the
        // golden reroll below.
        if let Some(FrontScreen::WorldCreation(draft)) = app.front.as_mut() {
            draft.name = "Stale Name".into();
        }
        // `ClickRandomizeName` (`UIWorldCreation.cs:497-503`) draws a fresh
        // `AssignRandomWorldName` (`:1007-1028`); `TR_SHOT` pins the
        // composition seed to the list count (`pinned_world_name_rng`), so
        // seed 2's golden is literal — derived from the C# draw order, not
        // from calling the seam under test.
        let mut wiring: ui::world_creation::NewWorldDraft = match app.front.as_ref() {
            Some(FrontScreen::WorldCreation(d)) => (*d).clone(),
            _ => unreachable!(),
        };
        wiring.assign_random_world_name_with(&mut tr_core::UnifiedRandom::new(
            app.worlds.len() as i32 + 1,
        ));
        app.mouse_pos = centre(l.random_name_icon);
        crate::app::tr_hooks::with_pin("TR_SHOT", "1", || app.handle_front_click());
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(
            draft.name, "The Repugnant Slice of Ale",
            "golden for pinned seed 2: composition 1 + Repugnant + Slice + Ale"
        );
        assert_ne!(draft.name, "Stale Name", "the icon actually rerolls");
        assert_eq!(draft.name, wiring.name, "wiring: the pinned seed reaches the seam");
        assert_ne!(draft.name, ui::world_creation::NewWorldDraft::stand_in_name(1));
    }

    #[test]
    fn world_creation_name_click_opens_the_naming_keyboard() {
        // `Click_SetName` (`UIWorldCreation.cs:693-699`): `Lang.menu[48]`,
        // empty start, `allowEmpty: true`, the 27 cap; the tail lands the
        // trimmed name back in the draft (`OnFinishedSettingName`, `:730-735`).
        let mut app = world_creation_app();
        let l = world_creation_layout(&app);
        app.mouse_pos = Vec2::new(
            l.name_button[0] + l.name_button[2] * 0.5,
            l.name_button[1] + l.name_button[3] * 0.5,
        );
        app.handle_front_click();
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the name plate opens the keyboard");
        };
        assert_eq!(session.request.label, ui::keyboard::enter_world_name());
        assert!(session.request.initial.is_empty(), "the box opens empty");
        assert!(session.request.allow_empty);
        assert_eq!(session.request.max_length, 27);
        assert_eq!(session.tail, KeyboardTail::WorldName);
        // The submit tail: the name lands, the creator returns (`:734`).
        app.keyboard_character('P');
        app.keyboard_submit();
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the creator returns");
        };
        assert_eq!(draft.name, "P");
        assert!(app.menu.is_none(), "the invariant holds");
    }

    #[test]
    fn world_creation_seed_click_opens_the_seed_keyboard() {
        // `OpenSeedInputMenu` (`UIWorldCreation.cs:706-712`, the keyboard at
        // `:710`): "UI.EnterSeed", `allowEmpty: true`, `int.MaxValue`; the
        // seed plate routes here (the icon opens the Advanced tab since W4-d85).
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = world_creation_app();
        let l = world_creation_layout(&app);
        app.mouse_pos = Vec2::new(
            l.seed_plate[0] + l.seed_plate[2] * 0.5,
            l.seed_plate[1] + l.seed_plate[3] * 0.5,
        );
        app.handle_front_click();
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the seed plate opens the keyboard");
        };
        assert_eq!(session.request.label, "Enter Seed (Leave Blank For Random)");
        assert_eq!(session.request.label, crate::lang::text("UI.EnterSeed"));
        assert!(session.request.allow_empty);
        assert_eq!(
            session.request.max_length,
            i32::MAX as usize,
            "int.MaxValue (`UIWorldCreation.cs:710`)"
        );
        assert_eq!(session.tail, KeyboardTail::WorldSeed);
        // The submit tail: the trimmed seed lands (`OnFinishedSettingSeed`,
        // `:821-823`), the creator returns. W4-g24 — the plain "51" carries
        // no micro seed, so no tracked MenuAccept lands (the classic-option
        // 24 of `:838` is a UIWorldCreation site outside this wave).
        app.keyboard_character('5');
        app.keyboard_character('1');
        app.keyboard_submit();
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the creator returns");
        };
        assert_eq!(draft.seed, "51");
        assert_eq!(
            app.audio
                .tracked_count_for(&crate::audio::menu_accept_style()),
            0,
            "a plain seed plays no MenuAccept"
        );
        // The title is the `UI.EnterSeed` key, not a literal: the keyboard
        // header follows the culture. The expected text is the game's own
        // `Terraria.Localization.Content.ru-RU.json` row (the `UI` section's
        // `"EnterSeed"`, no trailing colon — `{$LegacyMenu}` has the other one),
        // read by `Language.GetTextValue("UI.EnterSeed")`
        // (`UIWorldCreation.cs:706-712`).
        crate::lang::set_language(tr_core::localization::GameCulture::Russian);
        assert_eq!(
            ui::keyboard::enter_seed(),
            "Введите сид (оставьте пустым для случайного выбора)"
        );
        crate::lang::set_language(tr_core::localization::GameCulture::English);
    }

    /// W4-g24 — `OnFinishedSettingSeed`'s secret-seed cue
    /// (`UIWorldCreation.cs:824`/`:845` → `WorldGen.SecretSeed.Enable`,
    /// `WorldGen.cs:510-525`): a seed text carrying a micro seed plays the
    /// tracked `MenuAccept` ONCE per submit (`TryApplyingCopiedSeed`'s loop
    /// flips `playSound` false after the first Enable,
    /// `WorldFileData.cs:271-275`); a plain seed plays nothing.
    #[test]
    fn w4_g24_the_seed_submit_plays_menu_accept_once_for_a_micro_seed() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = world_creation_app();
        let l = world_creation_layout(&app);
        app.mouse_pos = Vec2::new(
            l.seed_plate[0] + l.seed_plate[2] * 0.5,
            l.seed_plate[1] + l.seed_plate[3] * 0.5,
        );
        app.handle_front_click();
        // A genuine copied-seed string: `size.gameMode.evil.sum.text`, with
        // the two leading micro seeds parsed by `TryParseSecretSeed`
        // (`WorldFileData.cs:219-274`). ONE MenuAccept (the first Enable only
        // — the tail loop flips playSound false after the first). The silent
        // test cue lets the tracked path run headless (the pool add follows
        // the cue gate; no output device is needed).
        app.audio.insert_test_cue("menu_accept");
        for c in "1.1.1.0.pumpkinseason|arachnophobia|12345".chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
        let style = crate::audio::menu_accept_style();
        assert_eq!(
            app.audio.tracked_count_for(&style),
            1,
            "the first secret seed's Enable plays ONE tracked MenuAccept"
        );
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the creator returns");
        };
        assert_eq!(draft.seed, "12345", "the processed base seed");
        assert_eq!(
            draft.secret_texts.len(),
            2,
            "both parsed micro seeds enabled"
        );
        // The state change re-arms the 200 ms click lockout (`UserInterface.
        // cs:207-208`), so the next open waits it out.
        frames(&mut app, 13);
        // A plain seed submit: the arm's gate is false — no tracked call.
        let count_before = app.audio.tracked_count_for(&style);
        app.mouse_pos = Vec2::new(
            l.seed_plate[0] + l.seed_plate[2] * 0.5,
            l.seed_plate[1] + l.seed_plate[3] * 0.5,
        );
        app.handle_front_click();
        for c in "5162020".chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
        assert_eq!(
            app.audio.tracked_count_for(&style),
            count_before,
            "a classic seed plays no MenuAccept"
        );
    }

    /// W4-g24 FINAL — `OnFinishedSettingSeed`'s classic-option arm
    /// (`UIWorldCreation.cs:830-838`): a seed text naming a classic option
    /// ("for the worthy") takes the ELSE branch's `SelectOption` +
    /// `SoundEngine.PlaySound(24)` (`SoundID.Chat`, case 24 draw-free).
    /// The arm is exclusive with the micro-seed MenuAccept: a joined
    /// micro-seed text plays ONE tracked MenuAccept and NO Chat; a plain
    /// numeric text plays neither (the `InternalSubmit` 10 is the
    /// keyboard's own, `UIVirtualKeyboard.cs:1079`, present on every submit).
    #[test]
    fn w4_g24_the_classic_option_seed_plays_the_chat_cue() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = world_creation_app();
        let l = world_creation_layout(&app);
        let seed_plate = Vec2::new(
            l.seed_plate[0] + l.seed_plate[2] * 0.5,
            l.seed_plate[1] + l.seed_plate[3] * 0.5,
        );
        app.audio.insert_test_cue("menu_accept");
        let style = crate::audio::menu_accept_style();
        // The classic-option text: one Chat play (:838), no MenuAccept.
        app.mouse_pos = seed_plate;
        app.handle_front_click();
        let before = app.audio.played_count();
        for c in "for the worthy".chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "the submit 10 + the classic-option 24 (:838)"
        );
        assert_eq!(
            app.audio.tracked_count_for(&style),
            0,
            "the classic arm plays no MenuAccept"
        );
        // A pipe-joined text without the copied-seed prefix is NOT a micro
        // seed: `TryApplyingCopiedSeed` needs the three dot values first
        // (`WorldFileData.cs:219-274`) and the fallback's
        // `CheckInputForSecretSeed` normalises the whole string, so no cue
        // fires and nothing enables. The submit 10 is the only play.
        frames(&mut app, 13);
        app.mouse_pos = seed_plate;
        app.handle_front_click();
        let before = app.audio.played_count();
        for c in "pumpkinseason|5162020".chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the submit 10 only — no Chat on the pipe text"
        );
        assert_eq!(app.audio.tracked_count_for(&style), 0, "no MenuAccept");
        // A10-2: a bare numeric ALIAS is a classic option text too — the C#
        // `GetOptionFromSeedText` matches `WorldSeedOption_Drunk`'s
        // `SpecialSeedValues` (`5162020`), so the submit plays the Chat cue
        // and enables Drunk. Red-before: the retired `!numeric` gate sent
        // this down the plain arm (+1, no Chat).
        frames(&mut app, 13);
        app.mouse_pos = seed_plate;
        app.handle_front_click();
        let before = app.audio.played_count();
        for c in "5162020".chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "the submit 10 + the drunk alias's Chat 24"
        );
        assert_eq!(app.audio.tracked_count_for(&style), 0, "no MenuAccept");
        // A plain numeric text (not an alias): the submit 10 only, neither
        // arm fires.
        frames(&mut app, 13);
        app.mouse_pos = seed_plate;
        app.handle_front_click();
        let before = app.audio.played_count();
        for c in "12345".chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
        assert_eq!(app.audio.played_count(), before + 1, "the submit 10 only");
        assert_eq!(app.audio.tracked_count_for(&style), 0, "no new MenuAccept");
        // The SINGLE (unjoined) micro-seed text (`:836-841`): the plain
        // "pumpkinseason" submit enables it through
        // `CheckInputForSecretSeed` and plays ONE tracked MenuAccept.
        frames(&mut app, 13);
        app.mouse_pos = seed_plate;
        app.handle_front_click();
        let before = app.audio.played_count();
        for c in "pumpkinseason".chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
        assert_eq!(app.audio.played_count(), before + 1, "the submit 10 only");
        assert_eq!(
            app.audio.tracked_count_for(&style),
            1,
            "the single micro seed's Enable plays MenuAccept (:845)"
        );
    }

    #[test]
    fn world_creation_create_with_an_empty_name_opens_the_naming_keyboard() {
        // `Click_NamingAndCreating` (`UIWorldCreation.cs:714-722`): the empty
        // branch opens `Lang.menu[48]` with `allowEmpty: false`; the filled
        // branch's save is covered by the module-level temp-dir test (the
        // App click would write the real world directory).
        let mut app = world_creation_app();
        if let Some(FrontScreen::WorldCreation(draft)) = app.front.as_mut() {
            // The stand-in name is non-empty (`SetDefaultOptions`'s
            // `AssignRandomWorldName`); the empty branch needs the C#'s
            // `string.IsNullOrEmpty(this._optionwWorldName)` (`:713`).
            draft.name = String::new();
        }
        let l = world_creation_layout(&app);
        app.mouse_pos = Vec2::new(
            l.create[0] + l.create[2] * 0.5,
            l.create[1] + l.create[3] * 0.5,
        );
        app.handle_front_click();
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the empty-name Create opens the naming keyboard");
        };
        assert!(!session.request.allow_empty);
        assert_eq!(session.tail, KeyboardTail::WorldNameAndCreate);
        assert!(app.menu.is_none(), "the invariant holds");
    }

    // --- S1-E-17: the loading screen's flow hops ------------------------------

    /// `FinishCreatingWorld` → `WorldGen.CreateNewWorld`
    /// (`UIWorldCreation.cs:981-1005`, `WorldGen.cs:6553-6571`): the filled
    /// Create click starts the worker job and opens `UIWorldLoad` (not the
    /// world select — the round-1 stand-in reopened the select). The job's
    /// flags/evil mirror the draft's seed resolution.
    #[test]
    fn s1_e_17_create_opens_the_loading_screen_with_a_live_job() {
        // The language lock: the worker reads `lang::text` and the test
        // drains it before returning, so the culture stays pinned against
        // the tooltip tests' register→read sequence.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Pin the user profile to a scratch root: `finish_creating_world` →
        // `WorldGenJob::start` resolves `default_world_dir()` (the real
        // `Documents/My Games/Terrustaria/Worlds` unless pinned), so an
        // unpinned run would spawn a live 6400x1800 job into the developer's
        // Worlds folder and the cleanup could delete a user world.
        let dir = crate::test_world_helpers::test_scratch("s1-e-17-create-flow");
        std::fs::create_dir_all(dir.join("Documents/My Games/Terrustaria/Worlds")).unwrap();
        crate::app::tr_hooks::with_pin("USERPROFILE", dir.to_str().unwrap(), || {
        let mut app = world_creation_app();
        if let Some(FrontScreen::WorldCreation(draft)) = app.front.as_mut() {
            draft.name = "LoadTest".into();
            draft.evil = 2; // Crimson — the bar's colour pick
        }
        let l = world_creation_layout(&app);
        app.mouse_pos = Vec2::new(
            l.create[0] + l.create[2] * 0.5,
            l.create[1] + l.create[3] * 0.5,
        );
        app.handle_front_click();
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the filled Create opens the loading screen");
        };
        assert!(app.world_gen_job.is_some(), "the worker job is live");
        assert!(state.evil_crimson, "the crimson choice reaches the bar");
        assert!(!state.random_evil, "an explicit evil is not random");
        assert!(app.menu.is_none(), "the invariant holds");
        // The abort path: the Inventory key queues the abort once + sound 11.
        let before = app.audio.played_count();
        app.world_load_queue_abort();
        assert!(app.world_gen_job.as_ref().unwrap().queued_abort());
        assert_eq!(app.audio.played_count(), before + 1);
        // A second press is a no-op (the `!QueuedAbort` gate, `:54`).
        app.world_load_queue_abort();
        assert_eq!(app.audio.played_count(), before + 1);
        // Drain the worker so the test leaves no thread running: the abort
        // was queued before the click returned, so the loop-top poll breaks
        // after the first pass (`WorldGenerator.cs:433-437`) — no full
        // generation. `update_world_load` polls the result and hops.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        loop {
            app.update_world_load();
            if app.world_gen_job.is_none() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the worker must finish");
            std::thread::yield_now();
        }
        // The completion tail hops to the world select (`menuMode = 6`).
        assert_eq!(app.front, Some(FrontScreen::WorldSelect));
        assert!(app.world_gen_job.is_none(), "the job drops on completion");
        // Any generated file landed inside the scratch profile only (the
        // abort saves nothing, but a race where the first pass completed
        // before the abort landed still saves — the C# has the same race);
        // the scratch root is removed below, never the user's Worlds dir.
        });
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-f23 closeout item 1 — the F5 debug arm (`UIWorldLoad.cs:50-53`):
    /// F5 only ever **opens** the pass-list overlay — `UIWorldGenDebug.Open()`
    /// (`UIWorldGenDebug.cs:847-857`) swaps the state, so `UIWorldLoad.Update`
    /// stops running and a second F5 cannot close it; closure is the
    /// generation-end `UIWorldGenDebug.Close()` (`UIWorldGenDebug.cs:859-872`,
    /// `WorldGenerator.cs:462`), cleared in `update_world_load`.
    /// `worldgen_debug_toggle` is the port-only flip helper (a11-wgd-01-6,
    /// `session.rs:316-322`), and `DebugOptions.enableDebugCommands` is the
    /// port's `TR_DEBUG` stand-in at the key path. The driver feeds `PassState`
    /// per executed step from the live job; the overlay scrolls its own list.
    #[test]
    fn the_f5_debug_overlay_opens_and_feeds_the_pass_list() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let dir = std::env::temp_dir().join(format!("tr-w4-f23-dbg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let opts = tr_core::worldgen::GenOptions {
            name: "dbg".into(),
            width: 512,
            height: 512,
            seed: 3,
            ..Default::default()
        };
        let seed_text = opts.seed.to_string();
        let job = crate::app::worldgen_job::WorldGenJob::spawn(
            opts,
            dir.join("dbg.trwld"),
            ui::world_load::WorldLoadFlags::default(),
            false,
            false,
            seed_text,
        );
        app.world_gen_job = Some(job);
        app.enter_front(FrontScreen::WorldLoad(Box::new(ui::world_load::WorldLoadState::new())));
        // The overlay starts closed; the port-only helper opens it (C#
        // `UIWorldGenDebug.Open`, open-only — a second F5 does nothing).
        assert!(!app.worldgen_debug_open);
        app.worldgen_debug_toggle();
        assert!(app.worldgen_debug_open);
        // The driver's feed carries the executed pipeline + the job's snapshot.
        let feed = app.worldgen_debug_feed().expect("the live job feeds the driver");
        assert!(!feed.steps.is_empty(), "the executed pipeline has steps");
        assert_eq!(
            feed.steps.len(),
            tr_core::worldgen::pipeline::executed_steps(tr_core::seeds::MicroSeedFlags::none()).len()
        );
        // The wheel scrolls the overlay's list (the GenPassList's UIList).
        let (sw, sh) = app.screen_size();
        let l = ui::worldgen_debug::layout(Vec2::new(sw, sh));
        app.mouse_pos = Vec2::new(l.list[0] + 10.0, l.list[1] + 10.0);
        let ch = ui::worldgen_debug::content_height(
            ui::worldgen_debug::pass_rows(&feed).len(),
        );
        if ch > l.list[3] {
            assert!(app.front_wheel(-1), "the overlay consumes the notch");
            assert!(app.front_scroll > 0.0, "the list scrolled down");
            assert!(
                app.front_scroll <= ch - l.list[3],
                "the wheel clamps to the drawn pass rows, not the executed steps"
            );
        }
        // The overlay stays open while the job runs; the generation-end
        // `UIWorldGenDebug.Close()` (`WorldGenerator.cs:462`) clears it in
        // `update_world_load` when the job drains below.
        // Drain the worker so the test leaves no thread running.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        loop {
            app.update_world_load();
            if app.world_gen_job.is_none() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the worker must finish");
            std::thread::yield_now();
        }
        assert!(
            !app.worldgen_debug_open,
            "the completion tail closes the overlay (Close, WorldGenerator.cs:462)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The abort completion tail: a queued abort drains to `JobResult::Aborted`
    /// and the screen still hops to the world select (`worldGenCallback`'s
    /// `menuMode = 6` runs on both arms, `WorldGen.cs:6537-6551` with
    /// `menuMode = 6` at `:6545-6548`), with no world saved.
    #[test]
    fn s1_e_17_the_abort_tail_reopens_the_world_select() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        // A small world through the job's own spawn (the draft path would
        // generate a 6400x1800 world — too slow for the abort race).
        let dir = std::env::temp_dir().join(format!("tr-s1-e-17-flow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let opts = tr_core::worldgen::GenOptions {
            name: "abortflow".into(),
            width: 512,
            height: 512,
            seed: 5,
            ..Default::default()
        };
        let seed_text = opts.seed.to_string();
        let job = crate::app::worldgen_job::WorldGenJob::spawn(
            opts,
            dir.join("abortflow.trwld"),
            ui::world_load::WorldLoadFlags::default(),
            false,
            false,
            seed_text,
        );
        job.queue_abort();
        app.world_gen_job = Some(job);
        app.enter_front(FrontScreen::WorldLoad(Box::new(
            ui::world_load::WorldLoadState::new(),
        )));
        // Poll until the abort lands, then the completion tail.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            app.update_world_load();
            if app.world_gen_job.is_none() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the abort must finish");
            std::thread::yield_now();
        }
        assert_eq!(app.front, Some(FrontScreen::WorldSelect));
        assert!(!dir.join("abortflow.trwld").exists(), "the abort saves nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `TR_UI=worldload` presets the loading screen with a deterministic
    /// mid-generation snapshot (no worker — the shot is SHA256-stable).
    #[test]
    fn s1_e_17_tr_ui_worldload_presets_the_loading_screen() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        app.preset_ui(TrUiPreset::WorldLoad);
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the preset opens the loading screen");
        };
        assert!(state.draws(), "the snapshot is latched");
        assert!(app.world_gen_job.is_none(), "no worker for the screenshot");
        let p = state.progress.as_ref().unwrap();
        assert_eq!(p.total_progress, 0.425);
        assert_eq!(p.value, 0.6);
        assert!(app.menu.is_none(), "the invariant holds");
    }

    /// The world-creation progress screen's gamepad-cursor easter egg:
    /// movement keys set `UsedMovementKey` (`KeyConfiguration.cs:41-44`) and
    /// the cursor chases the lemniscate link point
    /// (`UILinkPointNavigator.cs:394-417` + `UIWorldLoad.cs:122-127`).
    #[test]
    fn the_arrow_keys_chase_the_progress_lemniscate_with_the_gamepad_cursor() {
        let mut app = flow_app(None, vec![], vec![]);
        app.enter_front(FrontScreen::WorldLoad(Box::new(
            ui::world_load::WorldLoadState::new(),
        )));
        app.anim_time = 0.0;
        app.mouse_pos = Vec2::new(400.0, 300.0);
        let (sw, sh) = app.screen_size();
        // The link point at t=0 from the C# formula (`UIWorldLoad.cs:122-127`:
        // `(cos(2πt)·30, sin(4πt)·15) + (0, 20)` on the screen centre), written
        // out by hand so a wrong frequency or amplitude cannot pass — the old
        // check compared `squiggle_point` against itself (c1319).
        let target = [sw / 2.0 + 30.0, sh / 2.0 + 20.0];
        assert_eq!(ui::world_load::squiggle_point(0.0, [sw, sh]), target);
        // t=0.125: cos(π/4)·30 = 21.2132…, sin(π/2)·15 + 20 = 35.
        let p = ui::world_load::squiggle_point(0.125, [sw, sh]);
        assert!((p[0] - (sw / 2.0 + 21.213_203)).abs() < 1e-3, "t=0.125 x: {p:?}");
        assert!((p[1] - (sh / 2.0 + 35.0)).abs() < 1e-3, "t=0.125 y: {p:?}");
        // t=0.5: cos(π)·30 = -30, sin(2π)·15 + 20 = 20.
        let p = ui::world_load::squiggle_point(0.5, [sw, sh]);
        assert!((p[0] - (sw / 2.0 - 30.0)).abs() < 1e-3, "t=0.5 x: {p:?}");
        assert!((p[1] - (sh / 2.0 + 20.0)).abs() < 1e-3, "t=0.5 y: {p:?}");
        // Arrow keys and the default `W/S/A/D` rows are the movement keys;
        // an unrelated key is not (`KeyConfiguration.cs:41-44`).
        assert!(world_load_movement_key(&app, KeyCode::ArrowUp));
        assert!(world_load_movement_key(&app, KeyCode::ArrowLeft));
        assert!(world_load_movement_key(&app, KeyCode::KeyW));
        assert!(world_load_movement_key(&app, KeyCode::KeyS));
        assert!(!world_load_movement_key(&app, KeyCode::KeyP));
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the loading screen is live");
        };
        assert!(
            state.show_gamepad_cursor,
            "ShowGamepadCursor is on before any movement key (PlayerInput.cs:72-86)"
        );
        assert!(
            state.used_movement_key,
            "TriggersSet.UsedMovementKey defaults to true (TriggersSet.cs:13)"
        );
        assert!(!state.cursor_active, "no movement key armed the cursor yet");
        // Mouse input clears the latch and returns to mouse mode
        // (`PlayerInput.cs:1460-1464`); the key arm then seeds
        // `PlayerInput.MouseX/Y` at the mouse (`PlayerInput.cs:1426-1427`).
        app.clear_world_load_movement_latch();
        // The key arm only arms + seeds (`KeyConfiguration.cs:41-44`); it does
        // not move the cursor itself.
        world_load_cursor_activate(&mut app);
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the loading screen is live");
        };
        assert!(state.cursor_active);
        assert_eq!(state.cursor, [400.0, 300.0], "armed at the mouse");
        // Per-frame seam: two ticks with no new input keep chasing at 0.3.
        world_load_tick_cursor(&mut app);
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the loading screen is live");
        };
        // 0.3 lerp from the mouse seed [400, 300] to [670, 380]:
        // (481.0, 324.0), truncated by the `(int)` store (`PlayerInput.cs:915-916`).
        let first = [481.0, 324.0];
        assert_eq!(state.cursor, first);
        world_load_tick_cursor(&mut app);
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the loading screen is live");
        };
        assert_eq!(
            state.cursor,
            [537.0, 340.0],
            "frame 2 chased without a new key event"
        );
        assert_ne!(state.cursor, first);
        // The link point keeps moving with GlobalTimeWrappedHourly, so the
        // next frame chases the new point ([610, 380] at t=0.5), not the
        // stale one: 537 + (610-537)*0.3 = 558.9 and 340 + (380-340)*0.3 =
        // 352, truncated by the `(int)` store.
        app.anim_time = 0.5;
        world_load_tick_cursor(&mut app);
        let Some(FrontScreen::WorldLoad(state)) = app.front.as_ref() else {
            panic!("the loading screen is live");
        };
        assert_eq!(
            state.cursor,
            [558.0, 352.0],
            "frame 3 chases the moved link point"
        );
    }

    // --- Task 6: the keyboard's flow hops ------------------------------------

    /// An App with the keyboard front live over the char select — the session
    /// `RenameButtonClick` builds (`UICharacterListItem.cs:196-206`).
    fn keyboard_app() -> App {
        let request = ui::keyboard::Request {
            label: ui::keyboard::enter_character_name(),
            initial: "Bob".into(),
            allow_empty: true,
            max_length: 20,
            context: ui::keyboard::Context::Text,
        };
        let state = ui::keyboard::KeyboardState::new(&request);
        flow_app(
            Some(FrontScreen::Keyboard(Box::new(KeyboardSession {
                request,
                state,
                back: Some(FrontScreen::CharSelect),
                tail: KeyboardTail::Rename,
                rename_index: None,
                text_tint: [1.0; 4],
            }))),
            vec![entry("Bob", false)],
            vec![],
        )
    }

    #[test]
    fn rename_click_opens_the_keyboard_session() {
        // `RenameButtonClick` (`:196-206`): `Lang.menu[45]`, the card's name,
        // `allowEmpty: true`, the ctor's 20-character cap; the cancel target
        // is the screen the keyboard came from.
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Bob", false)],
            vec![],
        );
        let l = ui::char_select::resolved_layout(
            Vec2::new(1280.0, 720.0),
            app.front_header_w(&ui::char_select::select_player()),
            app.players.len(),
        );
        let rename = ui::char_select::card_layout(l.list, 0).rename;
        app.mouse_pos = Vec2::new(rename[0] + rename[2] * 0.5, rename[1] + rename[3] * 0.5);
        app.handle_front_click();
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the rename click opens the keyboard");
        };
        assert_eq!(session.request.label, ui::keyboard::enter_character_name());
        assert_eq!(session.request.initial, "Bob");
        assert!(session.request.allow_empty);
        assert_eq!(session.request.max_length, 20);
        assert_eq!(session.back, Some(FrontScreen::CharSelect));
        // `this._data` rides the session — the submit writes card 0.
        assert_eq!(session.rename_index, Some(0));
        assert_eq!(session.tail, KeyboardTail::Rename);
        // The state seeds from the request (`UIVirtualKeyboard.cs:457-461`) —
        // a non-empty start stays Default.
        assert_eq!(session.state.text, "Bob");
        assert_eq!(session.state.key_state, ui::keyboard::KeyState::Default);
        // Review Focus 1: the menu side stayed closed while the keyboard is up.
        assert!(app.menu.is_none());
    }

    #[test]
    fn keyboard_cancel_click_reopens_the_parked_screen() {
        // `_cancelAction` -> `GoBackHere` (`:214-216`): the reopen, no notice.
        let mut app = keyboard_app();
        let (sw, sh) = app.screen_size();
        let l = ui::keyboard::layout(Vec2::new(sw, sh), false, ui::keyboard::Context::Text);
        app.mouse_pos = Vec2::new(
            l.cancel[0] + l.cancel[2] * 0.5,
            l.cancel[1] + l.cancel[3] * 0.5,
        );
        app.handle_front_click();
        assert_eq!(app.front, Some(FrontScreen::CharSelect));
        assert!(app.front_hint.is_none(), "cancel notices nothing");
        assert!(app.menu.is_none(), "the invariant holds");
    }

    #[test]
    fn keyboard_submit_renames_the_card_and_reopens() {
        // The rename tail (`UICharacterListItem.OnFinishedSettingName`,
        // `:208-214`): the trimmed name lands on the parked card
        // (`rename_index` — `this._data`), then `OpenCharacterSelectUI`
        // reopens. The seam write itself:
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Bob", false)],
            vec![],
        );
        app.rename_player_entry(Some(0), "  Bobby  ".trim());
        assert_eq!(app.players[0].name, "Bobby", "the trimmed name lands");
        assert!(app.front_hint.is_none(), "the rename writes, no notice");
        // The full submit tail: the keyboard closes back to the char select
        // (the re-list rebuilds the disk-less fake from `TR_FAKE_CHARS`, the
        // same shape as the fake erase — the disk-backed rename persists
        // through the `.plr` write, witnessed in `player_file::tests`).
        let mut app = keyboard_app();
        if let Some(FrontScreen::Keyboard(session)) = app.front.as_mut() {
            session.rename_index = Some(0);
            session.state.text = "Bobby".into();
        }
        app.keyboard_submit();
        assert_eq!(app.front, Some(FrontScreen::CharSelect));
        assert!(app.menu.is_none(), "the invariant holds");
    }

    #[test]
    fn keyboard_enter_gates_on_the_validation() {
        // `:840-843`: `Main.inputTextEnter && CanSubmit` — an empty text with
        // `allowEmpty: false` keeps the keyboard up; typing fixes it.
        let request = ui::keyboard::Request {
            label: ui::keyboard::enter_character_name(),
            initial: String::new(),
            allow_empty: false,
            max_length: 20,
            context: ui::keyboard::Context::Text,
        };
        let state = ui::keyboard::KeyboardState::new(&request);
        let mut app = flow_app(
            Some(FrontScreen::Keyboard(Box::new(KeyboardSession {
                request,
                state,
                back: Some(FrontScreen::CharSelect),
                tail: KeyboardTail::Rename,
                rename_index: None,
                text_tint: [1.0; 4],
            }))),
            vec![],
            vec![],
        );
        // The empty start seeds Shift (`:458-461`).
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the keyboard is live");
        };
        assert_eq!(session.state.key_state, ui::keyboard::KeyState::Shift);
        app.keyboard_enter();
        assert!(
            matches!(app.front, Some(FrontScreen::Keyboard(_))),
            "the invalid Enter is dead"
        );
        // The physical path never unlatches the seeded Shift (`:855-865`);
        // only the static `Write` (`:1101-1104`) does.
        app.keyboard_character('N');
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the keyboard stays live");
        };
        assert_eq!(session.state.text, "N");
        assert_eq!(session.state.key_state, ui::keyboard::KeyState::Shift);
        app.keyboard_enter();
        assert_eq!(
            app.front,
            Some(FrontScreen::CharSelect),
            "the valid Enter submits"
        );
    }

    #[test]
    fn tr_ui_vk_presets_the_keyboard_now() {
        // Task 5 parsed `vk` without presetting; Task 6's variant is live.
        // The label reads the process-global language twice (preset + the
        // assert's `enter_character_name()`); take the lang test lock and
        // pin English so a sibling culture flip cannot land between them.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        app.preset_ui(TrUiPreset::Keyboard);
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("TR_UI=vk presets the keyboard");
        };
        assert_eq!(session.request.label, ui::keyboard::enter_character_name());
        assert!(
            session.state.text.is_empty(),
            "the fresh name is empty (`Player.cs:812`)"
        );
        assert_eq!(
            session.state.key_state,
            ui::keyboard::KeyState::Shift,
            "the empty text seeds Shift (`UIVirtualKeyboard.cs:458-461`)"
        );
        assert!(matches!(session.back, Some(FrontScreen::CharCreation(_))));
        assert_eq!(session.tail, KeyboardTail::Name);
    }

    #[test]
    fn the_chest_keyboards_save_click_submits_the_empty_text() {
        // `:834-840`'s gate with the ctx-2 `TextIsValidForSubmit`
        // (`:692-703` — `_editingChest` lifts the empty rule): the empty
        // session text submits, and the `ChestUI.RenameChestSubmit` +
        // `Close(quiet: true)` tail (`IngameFancyUI.cs:148-156`) closes into
        // gameplay even on the chest<0 no-op (`ChestUI.cs:844-848`).
        let request = ui::keyboard::Request {
            label: ui::keyboard::enter_new_name(),
            initial: String::new(),
            allow_empty: false,
            max_length: 20,
            context: ui::keyboard::Context::Chest,
        };
        let state = ui::keyboard::KeyboardState::new(&request);
        let mut app = flow_app(
            Some(FrontScreen::Keyboard(Box::new(KeyboardSession {
                request,
                state,
                back: None,
                tail: KeyboardTail::ChestRename,
                rename_index: None,
                text_tint: [1.0; 4],
            }))),
            vec![],
            vec![],
        );
        let (sw, sh) = app.screen_size();
        let l = ui::keyboard::layout(Vec2::new(sw, sh), false, ui::keyboard::Context::Chest);
        app.mouse_pos = Vec2::new(
            l.submit[0] + l.submit[2] * 0.5,
            l.submit[1] + l.submit[3] * 0.5,
        );
        app.handle_front_click();
        assert_eq!(app.front, None, "the Save click closed into gameplay");
        assert!(
            app.world_chests.iter().all(|c| c.name.is_empty()),
            "chest < 0 wrote nothing"
        );
        assert!(app.menu.is_none(), "the single-mode invariant holds");
    }

    // --- Task 7: the character creator's flow hops ---------------------------

    /// One creation screen for the flow tests, optionally pre-dirtied.
    fn creation_app(dirty: bool) -> App {
        let mut state = ui::char_creation::CreationState::new();
        if dirty {
            state.draft.name = "Zealot".into();
            state.draft.refresh_dirty();
        }
        flow_app(Some(FrontScreen::CharCreation(state)), vec![], vec![])
    }

    /// Aims the pointer at a char-creation rect's centre and clicks.
    fn click_creation(app: &mut App, rect: [f32; 4]) {
        app.mouse_pos = Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        app.handle_front_click();
    }

    #[test]
    fn new_click_opens_a_fresh_creation_screen() {
        // `NewCharacterClick` (`UICharacterSelect.cs:108-114`): a fresh
        // `PendingPlayer`, the creation screen live alone.
        let mut app = flow_app(Some(FrontScreen::CharSelect), vec![], vec![]);
        let (sw, sh) = app.screen_size();
        let l = ui::char_select::resolved_layout(
            Vec2::new(sw, sh),
            app.front_header_w(&ui::char_select::select_player()),
            app.players.len(),
        );
        click_creation(&mut app, l.new);
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the New click opens the creator");
        };
        assert_eq!(state.draft, ui::char_creation::NewPlayerDraft::new());
        assert_eq!(state.category, 0, "the CharInfo menu seeds (`:233`)");
        assert!(app.menu.is_none(), "the invariant holds");
        assert!(app.front_hint.is_none());
    }

    #[test]
    fn tr_ui_charnew_presets_the_creation_screen() {
        // The Task 5 hook table's `charnew` now presets the real screen.
        let mut app = flow_app(None, vec![], vec![]);
        app.preset_ui(TrUiPreset::CharNew);
        assert!(matches!(app.front, Some(FrontScreen::CharCreation(_))));
        assert!(app.menu.is_none());
    }

    #[test]
    fn creation_clicks_mutate_the_draft() {
        // Category 4 (Eye) switches the picker; a difficulty row sets the
        // byte (`UIDifficultyButton.cs:67-71`); a cloth-style button maps
        // through `_validClothStyles` and sets `skinVariant` (`:1304-1318`);
        // the hair auto-assign rides the preview preparation (`:630-636`).
        let mut app = creation_app(false);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        // The Info menu is live (category 0): a difficulty row sets the byte.
        click_creation(&mut app, l.difficulty_buttons[3]);
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(state.draft.difficulty, 2, "the Hardcore row");
        // `Click_ClothStyles` (`UICharacterCreation.cs:1277-1284`) appends
        // `_clothStylesContainer` only when the Clothing category is selected;
        // while CharInfo is live the cloth buttons are not in the element tree.
        click_creation(&mut app, l.categories[1]);
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(state.category, 1, "the Clothing category");
        // `_validClothStyles[5] == 9` (`:58`); `Click_CharClothStyle`
        // (`:1304-1318`) writes `_player.skinVariant = clothStyleId`; the
        // untouched hair then takes the `_defaultHairstylesForClothStyle`
        // entry `{ 9, 68 }` (`:60-72`) in `TryAutoAssigningHair` (`:630-636`).
        click_creation(&mut app, l.cloth_buttons[5]);
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(state.draft.skin_variant, 9);
        // `Click_CharClothStyle` (`:1304-1318`) writes only `skinVariant`;
        // `TryAutoAssigningHair` (`:630-636`) is the per-frame preview
        // preparation's (`PreparePreview_Main`, `:616-621`), which the draw
        // pass runs through `preview_hair`. The click alone leaves the hair
        // alone (c1323).
        assert_eq!(state.draft.hair, 0, "the click does not auto-assign the hair");
        let Some(FrontScreen::CharCreation(state)) = app.front.as_mut() else {
            panic!("the creator stays live");
        };
        ui::char_creation::preview_hair(&mut state.draft, state.hair_picked);
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(
            state.draft.hair,
            ui::char_creation::default_hairstyle_for_cloth_style(9).unwrap_or_default(),
            "the preview preparation auto-assigns the untouched hair"
        );
        assert_eq!(state.draft.hair, 68);
        // Category 4 (Eye) switches the picker (`Click_ColorPicker`).
        click_creation(&mut app, l.categories[4]);
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(state.category, 4);
    }

    #[test]
    fn clean_creation_back_reopens_the_char_select() {
        // `GoBack`'s not-dirty branch (`UICharacterCreation.cs:1245-1248`):
        // `OpenCharacterSelectUI`, no backup, no confirm.
        let mut app = creation_app(false);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        click_creation(&mut app, l.back);
        assert_eq!(app.front, Some(FrontScreen::CharSelect));
        assert!(app.front_backup.is_none());
        assert!(app.menu.is_none(), "the invariant holds");
    }

    #[test]
    fn dirty_creation_back_parks_the_mode_40_round_trip() {
        // `GoBack`'s dirty branch (`UICharacterCreation.cs:1240-1243`): the exact screen parks in
        // `front_backup` (`BackupConfirmationState`) and menuMode 40 opens —
        // the header carries the draft's name (`:49441-49445`).
        let mut app = creation_app(true);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        click_creation(&mut app, l.back);
        assert!(app.front.is_none(), "mode 40 clears the 888 state");
        let Some(FrontScreen::CharCreation(parked)) = app.front_backup.as_ref() else {
            panic!("the creation screen parks");
        };
        assert_eq!(parked.draft.name, "Zealot");
        assert_eq!(parked.draft.dirty, true);
        let m = app.menu.as_ref().expect("mode 40 opens");
        assert_eq!(m.page, menu::Page::ConfirmDiscard);
        assert_eq!(m.confirm_name.as_deref(), Some("Zealot"));
        // The No branch's restore is the flow table's (`Main.cs:50826-50832`,
        // the backup stays parked like C#), and Yes drops the parked state
        // for the char select (`Main.cs:50820-50825`).
        let (front, backup, page) = next_flow_state(
            app.front.clone(),
            app.front_backup.clone(),
            Some(menu::Page::ConfirmDiscard),
            FlowClick::ConfirmNo,
        );
        assert_eq!(front, Some(FrontScreen::CharCreation(parked.clone())));
        assert_eq!(
            backup,
            Some(FrontScreen::CharCreation(parked.clone())),
            "the parked backup stays set like C#"
        );
        assert!(page.is_none());
        let (front, backup, page) = next_flow_state(
            app.front.clone(),
            app.front_backup.clone(),
            Some(menu::Page::ConfirmDiscard),
            FlowClick::ConfirmYes,
        );
        assert_eq!(front, Some(FrontScreen::CharSelect));
        assert!(backup.is_none() && page.is_none());
    }

    #[test]
    fn naming_keyboard_round_trips_into_the_draft() {
        // `Click_Naming` (`:1681-1687`) -> `OnFinishedNaming` (`:1705-1710`):
        // the keyboard opens with `allowEmpty: true` and `initial: ""`, the
        // trimmed name lands in the parked draft and the creation screen
        // returns.
        let mut app = creation_app(false);
        if let Some(FrontScreen::CharCreation(state)) = app.front.as_mut() {
            state.draft.name = "Former".into();
        }
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        click_creation(&mut app, l.info_name);
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the name plate opens the keyboard");
        };
        assert!(session.request.allow_empty);
        assert!(session.request.initial.is_empty(), "`\"\"` (`:1685`)");
        assert_eq!(
            session.request.max_length,
            ui::char_creation::MAX_NAME_LENGTH
        );
        assert!(matches!(session.back, Some(FrontScreen::CharCreation(_))));
        assert_eq!(session.tail, KeyboardTail::Name);
        // `Click_Naming` never writes `_player.name` (`:1681-1687`): the
        // parked draft still carries the name the keyboard opened over.
        if let Some(FrontScreen::CharCreation(back)) = &session.back {
            assert_eq!(back.draft.name, "Former");
        }
        if let Some(FrontScreen::Keyboard(session)) = app.front.as_mut() {
            ui::keyboard::write_str(&mut session.state, "  Zealot ");
        }
        app.keyboard_submit();
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creation screen returns");
        };
        assert_eq!(state.draft.name, "Zealot", "`name.Trim()` (`:1707`)");
        assert!(app.menu.is_none(), "the invariant holds");
    }

    #[test]
    fn naming_from_a_named_draft_keeps_it_until_submit() {
        // `Click_Naming` (`:1681-1687`) constructs the keyboard only; it never
        // writes `_player.name`, so the parked draft keeps the old name and a
        // cancel (`OnCanceledNaming`, `:1712-1715`) restores it.
        let mut app = creation_app(true);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        click_creation(&mut app, l.info_name);
        let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
            panic!("the name plate opens the keyboard");
        };
        let Some(FrontScreen::CharCreation(back)) = &session.back else {
            panic!("the creation screen is parked behind the keyboard");
        };
        assert_eq!(
            back.draft.name, "Zealot",
            "the parked draft is untouched (`:1681-1687`)"
        );
        // `OnCanceledNaming` (`:1712-1715`) just re-sets the state: the name
        // survives a cancel instead of coming back empty.
        app.keyboard_cancel();
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creation screen returns");
        };
        assert_eq!(state.draft.name, "Zealot", "the cancel keeps the name");
    }

    #[test]
    fn k4_cloth_style_and_randomize_play_the_vanilla_tick_counts() {
        // `Click_CharClothStyle` plays exactly one 12 (`UICharacterCreation.cs:1315`); the port used
        // to play it twice (the `click_cue` plus a handler-side play).
        let mut app = creation_app(false);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        click_creation(&mut app, l.categories[1]); // Clothing
        // Guard path (`UICharacterCreation.cs:1306-1310`): a live armour set is cleared and the
        // style/gender do NOT change; the guard sits before `PlaySound(12)`,
        // so the `click_cue` play above is the one single tick.
        click_creation(&mut app, l.armor_buttons[1]); // Hallowed
        let before = app.audio.played_count();
        click_creation(&mut app, l.cloth_buttons[5]); // style 9
        assert_eq!(app.audio.played_count(), before + 1, "guard: one tick");
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(state.male_armor, [0; 3], "the guard clears the preview set");
        assert_eq!(state.draft.skin_variant, 0, "the guard does not set style 9");
        // Normal path: one style Menu_Tick (`:1315`) + the
        // `UpdateSelectedGender` voice preview (`:1332-1356`) — NOT an old second
        // tick.
        let before = app.audio.played_count();
        click_creation(&mut app, l.cloth_buttons[5]);
        assert_eq!(app.audio.played_count(), before + 2, "one style tick + voice");
        // `Click_RandomizePlayer` plays `:1569`, the `Click_CharClothStyle`
        // tail `:1315`, and requests the voice preview. The per-frame latch
        // is still set from the style click above (the port's draw pass clears
        // it), so the preview plays once per frame — here only the two ticks.
        let before = app.audio.played_count();
        click_creation(&mut app, l.template_buttons[2]);
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "two randomize ticks (voice latched)"
        );
    }

    #[test]
    fn k4_armour_buttons_write_both_preview_trios() {
        // `EquipArmorHallowed` (`:569-578`) writes the male and female
        // assignments identically; `UpdatePreviewItems` (`:637-647`) later
        // picks by gender. Enter the Clothing menu first (`:1250-1257`).
        let mut app = creation_app(false);
        let (sw, sh) = app.screen_size();
        let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
        click_creation(&mut app, l.categories[1]);
        click_creation(&mut app, l.armor_buttons[1]); // Hallowed
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(state.male_armor, [5660, 551, 552]);
        assert_eq!(state.female_armor, [5660, 551, 552]);
        // None resets both (`EquipArmorNone`, `:530-534`).
        click_creation(&mut app, l.armor_buttons[0]);
        let Some(FrontScreen::CharCreation(state)) = app.front.as_ref() else {
            panic!("the creator stays live");
        };
        assert_eq!(state.male_armor, [0; 3]);
        assert_eq!(state.female_armor, [0; 3]);
    }

    #[test]
    fn create_with_an_empty_name_opens_the_naming_keyboard() {
        // `Click_NamingAndCreating`'s empty branch (`:1689-1703`): the
        // keyboard opens WITHOUT `allowEmpty` (the ctor default `false`), and
        // the submit tail finishes the creation (`OnFinishedNamingAnd-
        // Creating`, `:1696-1702`). The tail writes a real `.plr`
        // (`PlayerFileData.CreateAndSave`), so pin a scratch profile: an
        // unpinned run would write `Zealot.plr` into the developer's (or a
        // parallel test's) Documents folder.
        let dir = crate::test_world_helpers::test_scratch("charcreate-empty-name");
        std::fs::create_dir_all(
            dir.join("Documents/My Games/Terrustaria/Players"),
        )
        .unwrap();
        crate::app::tr_hooks::with_pin("USERPROFILE", dir.to_str().unwrap(), || {
            let mut app = creation_app(false);
            let (sw, sh) = app.screen_size();
            let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
            click_creation(&mut app, l.create);
            let Some(FrontScreen::Keyboard(session)) = app.front.as_ref() else {
                panic!("Create with no name opens the keyboard");
            };
            assert!(!session.request.allow_empty);
            assert_eq!(session.tail, KeyboardTail::NameAndCreate);
            if let Some(FrontScreen::Keyboard(session)) = app.front.as_mut() {
                ui::keyboard::write_str(&mut session.state, "Zealot");
            }
            app.keyboard_submit();
            assert_eq!(
                app.front,
                Some(FrontScreen::CharSelect),
                "`menuMode = 1` (`:1710`)"
            );
            assert!(app.menu.is_none());
        });
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn create_with_a_name_writes_a_real_players_entry() {
        // BUG-06: `FinishCreatingCharacter` (`:1725-1732`) runs
        // `PlayerFileData.CreateAndSave` (`PlayerFileData.cs:50-63`), then
        // `Main.LoadPlayers` re-lists ONLY `*.plr` files (`Main.cs:4001-4032`).
        // The old ghost session entry masked a failed/absent write; the list is
        // now empty until the real file exists, so pin `USERPROFILE` and assert
        // the created card is disk-backed.
        let dir = crate::test_world_helpers::test_scratch("charcreate-real-plr");
        let players = dir.join("Documents/My Games/Terrustaria/Players");
        std::fs::create_dir_all(&players).unwrap();
        crate::app::tr_hooks::with_pin("USERPROFILE", dir.to_str().unwrap(), || {
            let mut app = creation_app(false);
            if let Some(FrontScreen::CharCreation(state)) = app.front.as_mut() {
                state.draft.name = "Zealot".into();
                state.draft.difficulty = 2;
                state.category = 0;
            }
            let (sw, sh) = app.screen_size();
            let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
            click_creation(&mut app, l.create);
            assert_eq!(app.front, Some(FrontScreen::CharSelect));
            assert!(app.front_backup.is_none(), "the backup drops");
            let Some(draft) = app.session_draft.as_ref() else {
                panic!("the draft records");
            };
            assert_eq!(draft.name, "Zealot");
            assert_eq!(draft.difficulty, 2);
            // `Main.LoadPlayers`'s disk scan lists the created real `.plr`.
            let entry = app
                .players
                .iter()
                .find(|p| p.name == "Zealot")
                .expect("the created character is a real list entry");
            assert!(entry.path.is_some(), "the card is disk-backed, not a ghost");
            assert!(entry.deletable, "a real `.plr` erases through Main.ErasePlayer");
            assert_eq!(entry.difficulty, 2);
            assert!(players.join("Zealot.plr").exists(), "CreateAndSave wrote the file");
        });
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn char_select_never_synthesizes_a_ghost_card() {
        // BUG-06: `Main.LoadPlayers` (`Main.cs:4001-4032`) lists ONLY `*.plr`
        // files. The removed `session_entry` ghost used to synthesize a row
        // from the seeded session name (even with a recorded creation draft),
        // which is the "this entry has no save file" card. The disk scan is
        // empty here; the integration path must still produce no disk-less
        // card.
        let dir = crate::test_world_helpers::test_scratch("charselect-empty");
        let players = dir.join("Documents/My Games/Terrustaria/Players");
        std::fs::create_dir_all(&players).unwrap();
        crate::app::tr_hooks::with_pin("USERPROFILE", dir.to_str().unwrap(), || {
            let mut app = flow_app(None, vec![], vec![]);
            app.session_draft = Some(ui::char_creation::NewPlayerDraft {
                name: "Ghost".into(),
                ..Default::default()
            });
            app.enter_front(FrontScreen::CharSelect);
            assert_eq!(app.front, Some(FrontScreen::CharSelect));
            assert!(
                ui::save_list::list_players(Some(&players), None, 0).is_empty(),
                "the pinned Players dir holds no `.plr`"
            );
            assert!(
                app.players.iter().all(|p| p.path.is_some()),
                "no ghost: every card is disk-backed; got {:?}",
                app.players
                    .iter()
                    .map(|p| (p.name.clone(), p.path.clone()))
                    .collect::<Vec<_>>()
            );
        });
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// 1.4.6.2 Multiplayer redirect: `Action::Multiplayer` → `begin_multiplayer`
    /// (`Main.cs:52047-52054`) re-lists and opens the character select with
    /// the pending `OpenMPLobbyUI_SetJoinPage` callback; `CharPlay` runs the
    /// callback (`SelectPlayer`, `:68058-68063`) — sound 10 — and opens the
    /// lobby Join page's stand-in (`Page::Multiplayer`) instead of the world
    /// select. Back clears the pending callback (`menuMode = 0`, `:50245`).
    #[test]
    fn multiplayer_redirect_opens_the_char_select_then_the_lobby_stand_in() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        app.begin_multiplayer();
        assert!(
            app.pending_mp_join,
            "`_pendingCharacterSelect = OpenMPLobbyUI_SetJoinPage`"
        );
        assert!(!app.menu_server, "Host & Play intent is not set by the join redirect");
        assert!(matches!(app.front, Some(FrontScreen::CharSelect)));
        assert!(app.menu.is_none(), "the title menu is parked");
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(0));
        assert!(!app.pending_mp_join, "`SelectPlayer` clears the pending callback");
        assert!(app.front.is_none(), "the character select closes onto the lobby");
        assert_eq!(
            app.menu.as_ref().map(|m| m.page),
            Some(menu::Page::Multiplayer),
            "OpenMPLobbyUI_SetJoinPage opens the lobby Join page (stand-in, DEVIATION c0753)"
        );
        // Back out of the multiplayer character select clears the pending
        // callback (`menuMode = 0` clears it, `Main.cs:50245`).
        let mut app = flow_app(None, Vec::new(), Vec::new());
        app.begin_multiplayer();
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharBack);
        assert!(!app.pending_mp_join);
        assert_eq!(app.menu.as_ref().map(|m| m.page), Some(menu::Page::Main));
    }

    /// A08-0219 — `UICharacterSelect.GoBackClick` sets `menuMode = 0`
    /// (`UICharacterSelect.cs:116-120`), whose arm clears `menuMultiplayer`,
    /// `menuServer` and `menuLAN` (`Main.cs:50245-50254`). The port's
    /// `menu_server` (Host&Play intent) must not survive CharBack.
    #[test]
    fn a08_0219_char_back_clears_host_intent() {
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Torch", false)],
            vec![],
        );
        app.menu_server = true;
        app.host_pending = true;
        app.host_world = Some(std::path::PathBuf::from("Worlds/W.wld"));
        app.pending_mp_join = true;
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharBack);
        assert!(!app.pending_mp_join, "`menuMode = 0` clears `_pendingCharacterSelect`");
        assert!(!app.menu_server, "`menuMode = 0` clears `menuServer`/`menuMultiplayer`");
        assert!(
            !app.host_pending && app.host_world.is_none(),
            "the host park is dropped"
        );
        assert_eq!(app.menu.as_ref().map(|m| m.page), Some(menu::Page::Main));
    }

    /// A08-0220 — `SelectPlayer`'s pending callback plays sound 10 once
    /// (`Main.cs:68058-68063`); the shared click tail already plays
    /// Menu_Open, so the CharPlay arm must not play a second one.
    #[test]
    fn a08_0220_pending_mp_join_char_play_plays_one_menu_open() {
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Torch", true)],
            vec![],
        );
        app.pending_mp_join = true;
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::char_select::resolved_layout(screen, app.front_header_w("Select Player"), 1);
        app.mouse_pos = centre(ui::char_select::card_layout(l.list, 0).play);
        let before = app.audio.played_count();
        app.handle_front_click();
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "one Menu_Open (sound 10) on the pending join"
        );
        assert_eq!(
            app.menu.as_ref().map(|m| m.page),
            Some(menu::Page::Multiplayer)
        );
        assert!(!app.pending_mp_join);
    }

    /// C0687 — `SelectPlayer`'s autoJoin arm (`Main.cs:68066-68077`): the
    /// launch `-j`/`-join` click plays Menu_Open once (the shared click tail),
    /// not a second time when the autoJoin socket opens.
    #[test]
    fn a5_c0687_auto_join_char_play_plays_one_menu_open() {
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Torch", true)],
            vec![],
        );
        app.join_target = Some(("127.0.0.1:1".into(), "secret".into()));
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::char_select::resolved_layout(screen, app.front_header_w("Select Player"), 1);
        app.mouse_pos = centre(ui::char_select::card_layout(l.list, 0).play);
        let before = app.audio.played_count();
        app.handle_front_click();
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "one Menu_Open (sound 10) on the auto-join launch"
        );
        assert!(
            matches!(app.net, crate::app::NetRole::Client(_)),
            "the autoJoin arm still opens the socket"
        );
        assert!(app.menu.as_ref().is_some_and(|m| m.connecting));
    }

    /// A09-0001: `CharPlay` hydrates the live body from the card's `.plr`
    /// (`Main.SelectPlayer` → `data.SetAsActive()` → `Main.player[Main.myPlayer]
    /// = Player`, `Main.cs:68049-68057`): a pure Multiplayer Join never
    /// rebuilds through `App::new`, so the boot-default body (100 HP, starter
    /// kit) must be replaced here — before the join burst and the world
    /// install.
    #[test]
    fn a09_0001_char_play_hydrates_the_live_player_from_the_plr() {
        let dir = crate::test_world_helpers::test_scratch("a09-0001-charplay");
        let plr = dir.join("Bee.plr");
        let mut file = crate::player_file::PlayerFileWrite {
            name: "Bee".into(),
            life: 300,
            life_max: 320,
            mana: 80,
            mana_max: 100,
            ..Default::default()
        };
        file.inventory[0] = (24, 1, 0);
        file.inventory[50] = (73, 5, 0); // 5 gold in coin slot 0
        crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");
        let mut card = entry("Bee", true);
        card.path = Some(plr.clone());
        let mut app = flow_app(Some(FrontScreen::CharSelect), vec![card], vec![]);
        // A real boot App carries the fresh spawn (`App::new` sets `player`);
        // `flow_app` leaves it None.
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(0));
        let p = app.player.as_ref().expect("the player");
        assert_eq!((p.hp, p.life_max_base, p.max_hp), (300, 320, 320));
        assert_eq!((p.mana, p.mana_max), (80, 100));
        assert_eq!(app.inventory[0].kind, 24, "grid slot 0 hydrated from the .plr");
        assert_eq!((app.equip.coins[0].kind, app.equip.coins[0].count), (73, 5));
        assert_eq!(app.coins, 50_000, "the aggregate purse follows the coin stacks");
        assert_eq!(app.play_player.as_deref(), Some(plr.as_path()));
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0160 / `Main.cs:68049-68057`: `SelectPlayer`'s `SetAsActive` picks
    /// the disk-backed card — a creation draft left by
    /// `finish_creating_character` is dropped, so its name cannot override the
    /// chosen card's `.plr` on the next save.
    #[test]
    fn a09_0160_char_play_disk_card_clears_the_stale_creation_draft() {
        let dir = crate::test_world_helpers::test_scratch("a09-0160-charplay");
        let plr = dir.join("B.plr");
        let file = crate::player_file::PlayerFileWrite {
            name: "B".into(),
            ..Default::default()
        };
        crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");
        let mut card = entry("B", true);
        card.path = Some(plr.clone());
        let mut app = flow_app(Some(FrontScreen::CharSelect), vec![card], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.session_draft = Some(ui::char_creation::NewPlayerDraft {
            name: "A".into(),
            difficulty: 2,
            ..Default::default()
        });
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(0));
        assert!(
            app.session_draft.is_none(),
            "a disk-backed card drops the creation draft"
        );
        assert_eq!(
            app.player_name, "B",
            "the hydrated card's name is the active identity"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A08-0055 — `Main.LoadPlayers` paid every card's rejected-prefix re-roll
    /// on `Main.rand` when the character select listed (`Main.cs:4225`,
    /// `Item.cs:522`; port `list_players_with_rng`, A01-0059).
    /// `Main.SelectPlayer` (`Main.cs:68049-68100`) reuses the loaded
    /// `PlayerFileData` and draws nothing, so `CharPlay`'s hydration re-read
    /// must leave the shared global stream untouched.
    #[test]
    fn a08_0055_char_play_hydration_re_read_does_not_draw_on_global_rand() {
        let dir = crate::test_world_helpers::test_scratch("a08-0055-charplay-rng");
        let plr = dir.join("Reject.plr");
        let mut file = crate::player_file::PlayerFileWrite {
            name: "Reject".into(),
            ..Default::default()
        };
        // Copper Watch (15) with prefix 5: damage 1.15 rounds -1 * 1.15 -> -1
        // (invisible on the accessory -> rejected, `Item.cs:1058-1061`), so the
        // load re-rolls it on the stream (`prefix.rs` c1507).
        file.inventory[0] = (15, 1, 5);
        crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");
        let mut card = entry("Reject", true);
        card.path = Some(plr.clone());
        let mut app = flow_app(Some(FrontScreen::CharSelect), vec![card], vec![]);
        // The listing point (`enter_front(CharSelect)` -> `list_players_with_rng`)
        // draws on `global` for the rejected prefix ...
        let before_listing = app.rngs.global().clone();
        let listed = ui::save_list::list_players_with_rng(Some(&dir), None, 0, app.rngs.global());
        assert_eq!(listed.len(), 1);
        assert_ne!(
            *app.rngs.global(),
            before_listing,
            "the LoadPlayers listing pays the rejected-prefix re-roll"
        );
        // ... while `CharPlay` (`SelectPlayer`) must not draw again.
        let after_listing = app.rngs.global().clone();
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(0));
        assert_eq!(
            *app.rngs.global(),
            after_listing,
            "SelectPlayer re-reads the card without consuming Main.rand"
        );
        assert_eq!(app.inventory[0].kind, 15, "the card still hydrates (A09-0001)");
        assert_eq!(app.loaded_player_path.as_deref(), Some(plr.as_path()));
        crate::test_world_helpers::remove_scratch(&dir);
    }

    #[test]
    fn host_and_play_world_play_parks_the_password_page_accepted_deviation() {
        // Accepted deviation (a13-042). Vanilla `UIWorldListItem.PlayGame`
        // (`UIWorldListItem.cs:369-372`) calls `Main.OpenMPHost()`
        // (`Main.cs:53767-53773`: `menuMode = 888`, clears
        // `Netplay.ServerPassword`, `MenuUI.SetState(_multiplayerHost)` =
        // `UIMultiplayerHostOptions`). That screen's `HostClick` calls
        // `Main.HostAndPlay()` directly (`UIMultiplayerHostOptions.cs:511-514`)
        // and its password row opens the optional `UIVirtualKeyboard`
        // (`Click_Password`, `:548-554`). The port does not model
        // `UIMultiplayerHostOptions`; `WorldPlay` opens the legacy
        // `menuMode = 30` HostPassword page as the host-options stand-in (one
        // optional password field whose Accept runs `HostAndPlay`). The pin
        // below documents the substituted flow: the selection page loads
        // nothing, the world parks on `host_world`, and the password page opens.
        let path = std::path::PathBuf::from("host-world.trwld");
        let world = ui::save_list::WorldEntry {
            name: "Host World".into(),
            difficulty: 0,
            size_id: 1,
            is_favorite: false,
            valid: true,
            has_been_played: false,
            path: Some(path.clone()),
            ..ui::save_list::WorldEntry::default()
        };
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![world]);
        app.menu_server = true;
        app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldPlay(0));
        assert!(
            app.play_world.is_none(),
            "accepted deviation: the HostPassword stand-in must not load the world before its submit"
        );
        assert_eq!(
            app.host_world.as_deref(),
            Some(path.as_path()),
            "the selected world waits for the HostPassword stand-in's submit"
        );
        assert!(app.host_pending, "the HostPassword stand-in is pending");
        assert!(
            app.front.is_none(),
            "the world select closes onto the HostPassword stand-in"
        );
        assert_eq!(
            app.menu.as_ref().map(|m| m.page),
            Some(menu::Page::HostPassword),
            "accepted deviation: menuMode 30 HostPassword stands in for UIMultiplayerHostOptions (vanilla OpenMPHost, Main.cs:53767-53773)"
        );

        // A plain single-player Play keeps the immediate launch arm
        // (`:374-375`): `WorldGen.playWorld()`, no password page, no park.
        let world = ui::save_list::WorldEntry {
            name: "Solo".into(),
            difficulty: 0,
            size_id: 1,
            is_favorite: false,
            valid: true,
            has_been_played: false,
            path: Some(std::path::PathBuf::from("solo.trwld")),
            ..ui::save_list::WorldEntry::default()
        };
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![world]);
        app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldPlay(0));
        assert!(!app.host_pending);
        assert!(app.host_world.is_none());
        assert!(app.play_world.is_some());
        assert!(app.menu.is_none(), "single-player has no password stage");
    }

    #[test]
    fn world_new_reads_the_selected_cards_difficulty() {
        // `UIWorldCreation.SetDefaultOptions` (`UIWorldCreation.cs:314-323`):
        // the creator's default difficulty is Creative (3) ONLY for a
        // difficulty-3 active player; 0/1/2 leave the fresh draft at
        // Normal/Classic (0) — the card `CharPlay` parked, not the
        // pre-BUG-06 session stand-in.
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![]);
        let mut card = entry("Journey", true);
        card.difficulty = 3;
        card.path = Some(std::path::PathBuf::from("journey.plr"));
        app.play_player = card.path.clone();
        app.players = vec![card];
        assert_eq!(app.active_player_difficulty(), 3);
        assert_eq!(
            app.session_entry().difficulty,
            0,
            "the session stand-in is no longer the source"
        );
        for (active, expected) in [(0u8, 0u8), (1, 0), (2, 0), (3, 3)] {
            let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![]);
            app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldNew(0, active));
            let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
                panic!("WorldNew opens the creation screen");
            };
            assert_eq!(
                draft.difficulty, expected,
                "SetDefaultOptions: active difficulty {active} -> draft {expected}"
            );
        }
    }

    // -- M3-REFORGE-1 / S1-P-i45: the reforge action
    // (`Main.ReforgeItemInReforgeSlot`, `Main.cs:43000-43031`) + the slot
    // transfer (`ItemSlot.Handle` ctx 5, `ItemSlot.cs:1493-1498`/`:991-1078`) --

    fn reforge_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.coins = 100_000;
        // The reforge menu is its own chat action (`NPCChatText_TinkererReforge`,
        // `Main.cs:41090-41097`), not tied to the shop: with a shop open
        // (`shop_npc != 0`) the C# force-close (`Main.cs:42667-42671`) closes
        // it and returns the item. The fixture keeps the inventory open and no
        // shop (the menu's live state).
        app.shop_npc = None;
        app.inventory_open = true;
        app.in_reforge_menu = true;
        // A09-0063: the C# reforge gate closes on `talkNPC == -1`
        // (`Main.cs:42667`); an open menu holds a live talk latch.
        app.talk_npc = Some(0);
        app.reforge_slot = crate::item::ItemSlot {
            kind: 1, // the Iron Pickaxe — value 2000, the swords table
            name: "Iron Pickaxe",
            count: 1,
            prefix: 0,
        };
        app
    }

    #[test]
    fn the_reforge_charge_precedes_the_roll() {
        // The purse gate: a short purse leaves everything untouched
        // (`BuyItem(num53)` fails → no `ReforgeItemInReforgeSlot`).
        let mut app = reforge_app();
        app.coins = 100; // the 2000-value pickaxe costs 666
        app.reforge_click();
        assert_eq!(app.coins, 100);
        assert_eq!(
            app.reforge_slot.prefix, 0,
            "the failed charge re-rolls nothing"
        );

        // The funded click: the charge, the roll (Prefix(-2) — never none,
        // on the swords table), the top-tier cooldown.
        let mut app = reforge_app();
        app.reforge_click();
        assert_eq!(app.coins, 100_000 - 666);
        let p = app.reforge_slot.prefix;
        assert_ne!(p, 0, "Prefix(-2) never lands none");
        assert!(
            crate::prefix::PREFIXES_FOR_SWORDS.contains(&p),
            "the pickaxe rolls from the swords table"
        );
        if p == 81 {
            assert_eq!(
                app.reforge_cooldown, 60,
                "the top tier arms the 60-tick lock"
            );
        } else {
            assert_eq!(app.reforge_cooldown, 0);
        }
    }

    #[test]
    fn the_reforge_roll_consumes_the_global_stand_in() {
        // `Prefix(-2)` (`Main.cs:43002-43003`) + the presentation tail
        // (`Main.cs:43004-43030`) draw from `Main.rand` — the menu path's
        // bare-`Main.rand` stand-in (`global()`, DW-4.2), never a stage
        // stream. The replay mirrors the roll THEN the tail (the sound's
        // case-2 pitch roll / the top-tier particle draws).
        let mut app = reforge_app();
        // The pristine baselines come from the fixture's OWN registry: in C#
        // every `SwapRandom` key is seeded `_sessionRngSeed ^ key.GetHashCode()`
        // (`Main.cs:3424`); the port seeds them from the world seed (recorded
        // deviation a13-rng-01-1, `app/rng.rs`), so a `new(0)` stream is not
        // the untouched state. The bare-`Main.rand` reforge stand-in is the
        // registry's `global`.
        let mut expect = app.rngs.global().clone();
        let npcs_before = app.rngs.stream(crate::app::RngKey::UpdateNpcs).clone();
        let spawn_before = app.rngs.stream(crate::app::RngKey::SpawnNpc).clone();
        let (expected, top) = crate::prefix::reforge_roll(app.reforge_slot.kind, &mut expect);
        let mut expect_audio = crate::audio::Audio::new(None);
        crate::prefix::reforge_presentation_tail(top, &mut expect, &mut expect_audio);
        app.reforge_click();
        assert_eq!(app.reforge_slot.prefix, expected);
        // The global stand-in paid exactly the roll's + the tail's draws.
        assert_eq!(
            *app.rngs.global(),
            expect,
            "the global stand-in paid the reforge roll's + tail's draws"
        );
        // The npcs pass's streams must not advance (the reforge rides the
        // global stand-in).
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            npcs_before,
            "UpdateNPCs untouched"
        );
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::SpawnNpc),
            spawn_before,
            "SpawnNPC untouched"
        );
    }

    #[test]
    fn the_reforge_cooldown_blocks_the_next_click() {
        let mut app = reforge_app();
        app.reforge_cooldown = 10;
        let coins = app.coins;
        app.reforge_click();
        assert_eq!(app.coins, coins, "the cooldown gates the charge");
    }

    #[test]
    fn the_reforge_charge_honours_the_discount_card() {
        // `Main.cs:42679-42685`: the Discount Card's ×0.8 runs before the
        // mood multiply and the /3. The 2000-value pickaxe costs 666 without
        // the card and 533 with it (2000×0.8 = 1600 → /3 = 533).
        let mut app = reforge_app();
        app.discount_available = true;
        app.reforge_click();
        assert_eq!(app.coins, 100_000 - 533, "the discounted charge");
        assert_ne!(app.reforge_slot.prefix, 0, "the roll still ran");

        // Without the card the same fixture pays 666.
        let mut app = reforge_app();
        app.discount_available = false;
        app.reforge_click();
        assert_eq!(app.coins, 100_000 - 666);
    }

    /// W4-g58: the reforge price reads the TALK-OPEN LATCH
    /// (`Main.cs:42684` — `currentShoppingSettings.PriceAdjustment`), NOT
    /// the shop-open `shop_mood` capture: the vanilla opens the menu
    /// through the Tinkerer's chat button (`NPCChatText_TinkererReforge`,
    /// `Main.cs:41090-41097`), so the latch from `SetTalkNPC`
    /// (`Player.cs:4363-4377`) is the live value. A
    /// stale shop capture and a post-latch mood change must not move the
    /// charge.
    #[test]
    fn the_reforge_charge_reads_the_talk_latch_not_the_shop_capture() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = reforge_app();
        // A HOMELESS Tinkerer: the NoHome sentinel rides the 1.5 ceiling.
        let mut tink = crate::npc::Npc::new(crate::npc::NpcKind::GoblinTinkerer, 32.0, 100.0, 1, 0.0);
        tink.hp = tink.max_hp;
        tink.home = None;
        tink.homeless = true; // A08-0068: NoHome sentinel from `npc.homeless`
        app.npcs.push(tink);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.set_talk_npc(Some(0)); // the latch (`Player.cs:4363-4377`)
        assert_eq!(app.shopping_settings.price_adjustment, 1.5);
        // The stale shop capture says 1.0 — the C# charge ignores it:
        // 2000 × 1.5 = 3000 → /3 = 1000 (not 666).
        app.shop_mood = 1.0;
        app.reforge_click();
        assert_eq!(app.coins, 100_000 - 1000, "the latched 1.5 prices the roll");
        // House him AFTER the latch: a fresh mood pass would drop the
        // sentinel, but the charge still reads the latch. The first roll
        // re-valued the instance (the prefix's ×value²), so the expected
        // charge rides the LIVE prefixed value at the latched 1.5.
        app.npcs[0].home = Some((2, 6));
        app.npcs[0].homeless = false;
        app.reforge_cooldown = 0;
        let value = crate::prefix::prefixed_stats(app.reforge_slot.kind, app.reforge_slot.prefix)
            .map(|s| s.value)
            .unwrap_or(2000);
        let expect = crate::shop::reforge_cost(value, 1, 1.5, false);
        let coins = app.coins;
        app.reforge_click();
        assert_eq!(
            app.coins,
            coins - expect,
            "the post-latch mood change is inert (the latched 1.5 still prices)"
        );
    }

    #[test]
    fn the_reforge_hit_boxes_match_the_csharp_geometry() {
        // `Main.cs:42767` (slot) and `:42733-42735` (button): the slot is
        // `[50, 50+52*0.85] x [270, 270+52*0.85]` inclusive, the button the
        // strict open interval `(105,135) x (295,325)`. Neither rides mH.
        use crate::ui::inventory::{reforge_button_hit, reforge_slot_hit};
        let cell = 52.0;
        // Slot interior + the inclusive left/top edges; the right/bottom
        // bound is `50 + 52*0.85 = 94.2` / `270 + 52*0.85 = 314.2` — points
        // safely inside pass, points safely outside fail (the exact f32
        // boundary is not pinned to avoid a rounding-direction assumption).
        assert!(reforge_slot_hit(Vec2::new(50.0, 270.0), cell));
        assert!(reforge_slot_hit(Vec2::new(94.0, 314.0), cell));
        assert!(!reforge_slot_hit(Vec2::new(95.0, 314.0), cell));
        assert!(!reforge_slot_hit(Vec2::new(49.0, 270.0), cell));
        // The old port rect (106 x 326, +mH) wrongly covered this point.
        assert!(!reforge_slot_hit(Vec2::new(100.0, 320.0), cell));
        // Button centre in, the integer edges strictly out.
        assert!(reforge_button_hit(Vec2::new(120.0, 310.0)));
        assert!(!reforge_button_hit(Vec2::new(105.0, 310.0)), "left edge excluded");
        assert!(!reforge_button_hit(Vec2::new(135.0, 310.0)), "right edge excluded");
        assert!(!reforge_button_hit(Vec2::new(120.0, 295.0)), "top edge excluded");
        assert!(!reforge_button_hit(Vec2::new(120.0, 325.0)), "bottom edge excluded");
        // The old port rect (120..150 x 310..340) wrongly covered this point.
        assert!(!reforge_button_hit(Vec2::new(140.0, 330.0)));
    }

    /// DW-4.2: the char-creation randomize draws the bare-`Main.rand`
    /// stand-in — the front end runs outside every world swap
    /// (`Click_RandomizePlayer`, `:1567-1678`): the global stream pays
    /// exactly the replay's draws and no stage stream moves.
    #[test]
    fn test_dw_4_2_char_randomize_draws_the_global_stand_in() {
        let run = |hit: bool| {
            let mut app = creation_app(false);
            let (sw, sh) = app.screen_size();
            let l = ui::char_creation::layout(Vec2::new(sw, sh), 0.0);
            // The pristine baselines. Deviation witness (a13-rng-01-1): the
            // port seeds the global/session streams from the world seed
            // (deterministic), while C# seeds `Main.rand` from
            // `DateTime.Now.Ticks` (`Main.cs:6744-6747`) and each `SwapRandom`
            // key from `_sessionRngSeed ^ key.GetHashCode()` (`Main.cs:3424`).
            // So the untouched state is this fixture registry's own streams,
            // not a fixed `UnifiedRandom::new(0)`.
            let global_before = app.rngs.global().clone();
            let before: Vec<_> = crate::app::RngKey::ALL
                .iter()
                .map(|&key| app.rngs.stream(key).clone())
                .collect();
            // The Clothing menu (category 1) holds the template row with the
            // whole-draft Randomize button.
            click_creation(&mut app, l.categories[1]);
            click_creation(&mut app, l.template_buttons[2]);
            let state = match app.front.as_ref() {
                Some(FrontScreen::CharCreation(state)) => state.clone(),
                other => panic!("the creator stays live: {other:?}"),
            };
            let global = app.rngs.global().clone();
            let after: Vec<_> = crate::app::RngKey::ALL
                .iter()
                .map(|&key| app.rngs.stream(key).clone())
                .collect();
            (state.draft.hair, global, global_before, before, after, hit)
        };
        // Deviation witness (a13-rng-01-1), not C# parity: two runs replay
        // byte-equal drafts and stream states because the port seeds every
        // stream from the world seed (C# re-seeds from the clock each session).
        let a = run(false);
        let b = run(false);
        assert_eq!(a.0, b.0, "the randomize replayed byte-equal");
        assert_eq!(a.1, b.1, "the global stand-in replayed identically");
        // The global stream actually drew (the draft's hair rolls land there).
        assert_ne!(a.1, a.2, "global drew");
        // No stage stream moved (the front end never touches the swaps): the
        // live streams are the pristine snapshot taken before the click.
        for ((key, before), after) in crate::app::RngKey::ALL.iter().copied().zip(&a.3).zip(&a.4) {
            assert_eq!(before, after, "{} pristine", key.name());
        }
    }

    #[test]
    fn the_reforge_slot_transfer_follows_the_vanilla_split() {
        // The ctx-5 movement gate (`ItemSlot.cs:1493-1498`) accepts only a
        // prefixable cursor; the action-1 arms (`:991-1078`) then swap a
        // single item both ways (`:992-1015`, gated on `IsNotTheSameAs`)
        // and clone ONE from a stack into the empty slot (`:1050-1055`).
        let mut app = reforge_app();
        app.mouse_item = crate::item::ItemSlot {
            kind: 4, // Iron Broadsword — prefixable, distinct from the pickaxe
            name: "Iron Broadsword",
            count: 1,
            prefix: 3,
        };
        app.reforge_slot_click();
        assert_eq!(app.reforge_slot.kind, 4);
        assert_eq!(
            app.reforge_slot.prefix, 3,
            "the carried prefix moves with the item"
        );
        assert_eq!(app.mouse_item.kind, 1, "the pickaxe returns to the cursor");

        // The clone-1 arm into the EMPTY slot. Vanilla's prefixable kinds
        // all carry maxStack 1, so a >1 prefixable cursor is unrepresentable
        // in a real session — the arm (`:1050-1055`) reads `mouseItem.stack`
        // regardless, and this synthetic stack pins its logic (the gate
        // checks prefixability, not the stack size).
        let mut app = reforge_app();
        app.reforge_slot = crate::item::EMPTY_SLOT;
        app.mouse_item = crate::item::ItemSlot {
            kind: 1, // Iron Pickaxe — prefixable
            name: "Iron Pickaxe",
            count: 5,
            prefix: 0,
        };
        app.reforge_slot_click();
        assert_eq!(app.reforge_slot.count, 1);
        assert_eq!(app.mouse_item.count, 4);
        // A stack cannot merge into a held slot — nothing moves.
        app.reforge_slot_click();
        assert_eq!(app.reforge_slot.count, 1);
        assert_eq!(app.mouse_item.count, 4);
    }

    #[test]
    fn the_reforge_slot_refuses_a_non_prefixable_cursor() {
        // `ItemSlot.cs:1493-1498`: ctx 5 → action 1 only when the cursor
        // `CanHavePrefixes()` or is air; a non-prefixable cursor (action -1)
        // refuses the move (`:899-904`). Wood (9) and Flaming Arrow (41) have
        // no rollable table, so neither enters the slot nor swaps the held
        // pickaxe out.
        let mut app = reforge_app();
        app.mouse_item = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 1,
            prefix: 0,
        };
        app.reforge_slot_click();
        assert_eq!(app.reforge_slot.kind, 1, "the held pickaxe stays");
        assert_eq!(app.mouse_item.kind, 9, "the wood stays on the cursor");

        // A stack of a non-prefixable kind also refuses the clone-1 arm.
        let mut app = reforge_app();
        app.reforge_slot = crate::item::EMPTY_SLOT;
        app.mouse_item = crate::item::ItemSlot {
            kind: 41,
            name: "Flaming Arrow",
            count: 5,
            prefix: 0,
        };
        app.reforge_slot_click();
        assert_eq!(app.reforge_slot.count, 0, "nothing enters the empty slot");
        assert_eq!(app.mouse_item.count, 5);
    }

    #[test]
    fn the_reforge_slot_air_cursor_takes_the_held_item_out() {
        // `ItemSlot.cs:1016-1031`: an air cursor + a held item swaps the item
        // out to the cursor (the air cursor passes the ctx-5 gate).
        let mut app = reforge_app();
        app.mouse_item = crate::item::EMPTY_SLOT;
        app.reforge_slot_click();
        assert_eq!(app.mouse_item.kind, 1, "the pickaxe moves to the cursor");
        assert_eq!(app.reforge_slot.count, 0, "the slot empties");
    }

    #[test]
    fn closing_the_shop_returns_the_reforge_item() {
        // `Main.cs:42667-42671`'s force-close: the slot item drops back into
        // the inventory.
        let mut app = reforge_app();
        app.close_shop();
        assert!(!app.in_reforge_menu);
        assert_eq!(app.reforge_slot.count, 0);
        assert!(
            app.inventory.iter().any(|sl| sl.kind == 1 && sl.count == 1),
            "the pickaxe landed in the first free slot"
        );
    }

    #[test]
    fn closing_the_shop_with_a_full_inventory_spawns_the_overflow_drop() {
        // `Player.GetOrDropItem` (`Player.cs:7180-7187`): when `GetItem`
        // cannot take the item, `Item.RequestNewItem(..., item2.prefix, ...)`
        // spawns it at `base.Center` WITH the rolled prefix — the old port
        // destroyed the item instead. Fill every grid slot with a
        // non-mergeable kind, reforge the pickaxe to a non-zero prefix, then
        // close: the drop carries that exact prefix (no fresh roll).
        let mut app = reforge_app();
        for sl in app.inventory.iter_mut() {
            *sl = crate::item::ItemSlot {
                kind: 2, // dirt — never merges with the pickaxe
                name: "Dirt Block",
                count: 9999,
                prefix: 0,
            };
        }
        app.reforge_click();
        let rolled = app.reforge_slot.prefix;
        assert_ne!(rolled, 0, "Prefix(-2) never lands none");
        let drops_before = app.items.len();
        let global_before = app.rngs.global().clone();
        app.close_shop();
        assert_eq!(app.reforge_slot.count, 0, "the slot empties either way");
        assert_eq!(app.items.len(), drops_before + 1, "the overflow spawned");
        let drop = app.items.last().unwrap();
        assert_eq!(drop.kind, 1);
        assert_eq!(drop.count, 1);
        assert_eq!(drop.prefix, rolled, "the rolled prefix rides the drop");
        // The spawn's velocity/phase triplet drew the global stand-in (the
        // close runs outside every swap); no stage stream moved.
        assert_ne!(*app.rngs.global(), global_before, "the spawn drew");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            tr_core::UnifiedRandom::new(0),
            "UpdateNPCs untouched"
        );
    }

    #[test]
    fn the_reforge_hover_scale_and_unhovered_cooldown_clear() {
        // `Main.cs:42652-42666`: hovered → scale +0.02/frame toward 1;
        // unhovered → cooldown = 0 + scale −0.02 toward 1. The hover latch
        // resolves from the button hit box (`:42733-42760`).
        let mut app = reforge_app();
        app.reforge_cooldown = 30;
        app.reforge_scale = 0.8;
        // Unhovered (the mouse is far from the button): the cooldown clears
        // and the scale stays at 0.8 (the −0.02 arm only fires above 1).
        app.mouse_pos = Vec2::new(500.0, 500.0);
        app.update_reforge_menu();
        assert!(!app.mouse_reforge);
        assert_eq!(app.reforge_cooldown, 0, "the unhovered button clears it");
        assert_eq!(app.reforge_scale, 0.8);
        assert!(app.in_reforge_menu, "no container or shop open — no force-close");
        // Hovered (the mouse on the button centre): the hover latch resolves
        // from the button hit box at the end of the frame
        // (`Main.cs:42735-42760`), while the scale/cooldown step reads the
        // STORED `mouseReforge` from the previous frame (`Main.cs:42652-42666`)
        // — so the ramp starts on the next frame.
        app.mouse_pos = Vec2::new(120.0, 310.0);
        app.reforge_cooldown = 30;
        app.update_reforge_menu();
        assert!(app.mouse_reforge);
        assert_eq!(app.reforge_cooldown, 0, "the previous false latch clears it");
        assert_eq!(app.reforge_scale, 0.8, "no ramp on the latch-arm frame");
        app.reforge_cooldown = 30;
        app.update_reforge_menu();
        assert!(app.mouse_reforge);
        assert!((app.reforge_scale - 0.82).abs() < 1e-6, "+0.02 toward 1");
        assert_eq!(app.reforge_cooldown, 30, "hovered keeps the cooldown");
        // The scale approaches 1 without overshoot. `Main.cs:42652-42657`
        // adds +0.02 while `reforgeScale < 1f` with NO min-clamp — 0.99 +
        // 0.02f = 1.01 (f32), and the hovered arm never decreases, so the
        // value settles at 1.01 (gate V4 re-pin: the i45 witness expected a
        // clamp the C# does not have; the unhovered −0.02 arm above 1 is
        // the only decay).
        app.reforge_scale = 0.99;
        app.update_reforge_menu();
        assert!((app.reforge_scale - 1.01).abs() < 1e-5, "0.99 + 0.02f");
        app.update_reforge_menu();
        assert!((app.reforge_scale - 1.01).abs() < 1e-5, "no further growth above 1");
    }

    #[test]
    fn the_reforge_menu_force_closes_and_returns_the_item() {
        // `Main.cs:42667-42671`: a container opening force-closes the menu
        // and `dropItemCheck` returns the slot item (`Player.cs:5118-5122`).
        let mut app = reforge_app();
        // Open a chest (the port's container state) → the next frame closes.
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.player.as_mut().unwrap().chest = 0;
        app.update_reforge_menu();
        assert!(!app.in_reforge_menu, "the chest opening force-closed");
        assert_eq!(app.reforge_slot.count, 0);
        assert!(
            app.inventory.iter().any(|sl| sl.kind == 1 && sl.count == 1),
            "the pickaxe returned to the inventory"
        );
    }

    #[test]
    fn the_reforge_menu_closes_with_an_open_shop() {
        // C# `Main.Update` (`Main.cs:42667-42671`): `npcShop != 0` force-closes
        // `InReforgeMenu` and `dropItemCheck` returns the slot item; `OpenShop`
        // never sets the reforge menu.
        let mut app = reforge_app();
        app.shop_npc = Some(0);
        app.update_reforge_menu();
        assert!(!app.in_reforge_menu);
        assert_eq!(app.reforge_slot.count, 0);
    }

    // -- W4-g57: the reforge reveal wiring (PopupText spawn/update/draw) --

    /// `Main.cs:43004`: the roll spawns the new-prefix popup at the player's
    /// centre — VISUAL only, the global stream still pays exactly the roll +
    /// tail draws (the spawn itself draws nothing, `PopupText.cs:194-412`).
    #[test]
    fn w4_g57_the_reforge_reveal_spawns_without_extra_draws() {
        let mut app = reforge_app();
        app.player = Some(crate::player::Player::spawn(&app.world));
        let (cx, cy) = app.player.as_ref().unwrap().center();
        // The pristine baseline is the fixture's OWN bare-`Main.rand` stand-in:
        // `flow_app` already paid the world-load `AmbienceServer` ctor draw
        // (`AmbienceServer.cs:57-59`: `Next(600, 7200)`) on `global()`, so a
        // fresh `new(0)` stream is not the pre-click state (same as
        // `the_reforge_roll_consumes_the_global_stand_in`).
        let mut expect = app.rngs.global().clone();
        let (expected, top) = crate::prefix::reforge_roll(app.reforge_slot.kind, &mut expect);
        let mut expect_audio = crate::audio::Audio::new(None);
        crate::prefix::reforge_presentation_tail(top, &mut expect, &mut expect_audio);
        app.reforge_click();
        assert_eq!(app.reforge_slot.prefix, expected);
        assert_eq!(
            *app.rngs.global(),
            expect,
            "the popup spawn added NO draws to the i45 tail"
        );
        let t = app
            .popup_texts
            .texts
            .iter()
            .find(|t| t.active)
            .expect("the reveal popup spawned");
        let name = crate::lang::prefixed_item_name(1, expected);
        assert_eq!(t.name, name);
        assert_eq!(t.display_text, name, "stack 1 carries no suffix");
        assert!(!t.no_stack, "ResetText leaves NoStack false (`PopupText.cs:101`)");
        assert_eq!(t.velocity, [0.0, -7.0]);
        assert_eq!(t.life_time, 60);
        // Centred on the player: the measured text's half subtracted
        // (`PopupText.cs:321-322`). The fixture has no font sheet, so the
        // bitmap estimate (8 px/char, 8 px line) stands in.
        let w = name.chars().count() as f32 * 8.0;
        assert_eq!(t.position, [cx - w * 0.5, cy - 4.0]);
        assert_eq!(
            t.context,
            if top {
                crate::popup_text::Context::ItemReforgeBest
            } else {
                crate::popup_text::Context::ItemReforge
            }
        );
    }

    /// The `Main.showItemText` gate (`PopupText.cs:196-199`): with the
    /// pickup-text setting off the reveal never spawns — but the roll, the
    /// charge and the tail's draws still run.
    #[test]
    fn w4_g57_the_pickup_text_setting_gates_the_reveal() {
        let mut app = reforge_app();
        app.settings.pickup_text = false;
        app.reforge_click();
        assert_ne!(app.reforge_slot.prefix, 0, "the roll still ran");
        assert!(
            !app.popup_texts.texts.iter().any(|t| t.active),
            "showItemText off: no popup"
        );
    }

    /// `Main.cs:18358`: `PopupText.UpdateItemText` ticks the pool on the
    /// world step — one frame after the click the popup has risen (vy ×0.86)
    /// and its scale ramped +0.1 toward the target.
    #[test]
    fn w4_g57_the_world_step_ticks_the_reveal() {
        let mut app = reforge_app();
        // The frame ticks the growth walker (`WorldGen.cs:71619`), whose pick
        // range the 8x8 flow stub inverts; run on a vanilla-scale world.
        install_frame_world(&mut app);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // Pin dt to 1/60 (the TR_SHOT convention) so exactly one world step
        // runs — the wall-clock dt would make the tick count nondeterministic.
        app.shot_path = Some(std::path::PathBuf::from("w4-g57-witness.png"));
        app.reforge_click();
        let y0 = app.popup_texts.texts[0].position[1];
        app.frame();
        let t = &app.popup_texts.texts[0];
        assert!(t.active);
        assert_eq!(t.frames_since_spawn, 1, "one update tick");
        assert!(t.position[1] < y0, "the popup rose");
        assert!((t.velocity[1] - (-7.0 * 0.86)).abs() < 1e-4);
        assert!(t.scale > 0.0, "the scale ramp started");
        assert_eq!(app.popup_texts.num_active, 1, "numActive refreshed");
    }

    #[test]
    fn the_inventory_close_returns_the_reforge_item() {
        // `Main.DrawInterface_26_InterfaceLogic3` (`Main.cs:46896-46911`,
        // `:46906`):
        // with the inventory closed, `InReforgeMenu = false` and the slot
        // item returns through `dropItemCheck`. The frame head runs it.
        let mut app = reforge_app();
        // The frame ticks the growth walker (`WorldGen.cs:71619`), whose pick
        // range the 8x8 flow stub inverts; run on a vanilla-scale world.
        install_frame_world(&mut app);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory_open = false;
        app.frame();
        assert!(!app.in_reforge_menu, "the closed inventory cleared the menu");
        assert_eq!(app.reforge_slot.count, 0);
        assert!(
            app.inventory.iter().any(|sl| sl.kind == 1 && sl.count == 1),
            "the pickaxe returned to the inventory"
        );
    }

    /// The front end's Play parks the selected world's file on the App
    /// (`UIWorldListItem.PlayGame` → `Main.LoadWorld`, BUG-04) — the click
    /// used to close the screens without loading anything, so the boot world
    /// played no matter which card was pressed.
    #[test]
    fn world_play_parks_the_selected_file() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        let mut w0 = world_entry("Alpha");
        w0.path = Some(std::path::PathBuf::from("saves/Alpha.trwld"));
        let mut w1 = world_entry("Beta");
        w1.path = Some(std::path::PathBuf::from("saves/Beta.trwld"));
        open_world_select(&mut app, vec![w0, w1]);
        app.pointer.tick(300.0);
        let (_screen, l, _favorites) = world_screen(&app);
        let c1 = ui::world_select::card_layout(l.list, 1, false);
        app.mouse_pos = centre(c1.play);
        app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldPlay(1));
        assert_eq!(
            app.play_world.as_deref(),
            Some(std::path::Path::new("saves/Beta.trwld")),
            "the pressed card's file rides the swap"
        );
        assert!(
            app.front.is_none(),
            "the launch arm closes the front screens"
        );
    }

    /// `UIWorldListItem.PlayGame`'s tail: the loaded world is entered, not
    /// re-listed (`Main.LoadWorld` leaves `Main.gameMenu` false).
    ///
    /// The select-world Play used to load the world and then draw the lobby over
    /// it: `swap_world` rebuilds the App through `App::new`, whose boot default
    /// opens the legacy menu (`menu_state`), and nothing closed it afterwards —
    /// while the multiplayer install ran `client_install_world`'s "close the
    /// menu" tail and therefore worked. Both paths now end on
    /// `App::enter_loaded_world`.
    #[test]
    fn entering_a_loaded_world_clears_both_front_end_sides() {
        let mut app = flow_app(Some(FrontScreen::WorldSelect), Vec::new(), Vec::new());
        app.front_backup = Some(FrontScreen::CharSelect);
        app.front_hint = Some("world load failed: x".into());
        // The state `App::new`'s boot default leaves behind (the fresh App a
        // `swap_world` builds starts with the legacy main page open).
        app.menu = Some(menu::Menu::new(app.settings.clone(), "flow".into()));
        assert!(app.menu.is_some() && app.front.is_some());

        app.enter_loaded_world();

        assert!(app.menu.is_none(), "the lobby page must not come back");
        assert!(app.front.is_none(), "the 888 side clears too");
        assert!(app.front_backup.is_none());
        assert!(app.front_hint.is_none());
    }

    /// W4-f44 SEAL — `CharPlay` parks the played card's `.plr` path
    /// (`Main.SelectPlayer` → `data.SetAsActive`, `Main.cs:68049-68100`):
    /// the world swap's fresh `App::new` re-reads it for the hydration.
    /// A disk-backed card parks its path; the disk-less session stand-in
    /// parks `None` (the implicit session character keeps running).
    #[test]
    fn w4_f44_char_play_parks_the_cards_plr_path() {
        let mut disk = entry("Disk", true);
        disk.path = Some(std::path::PathBuf::from("Players/Disk.plr"));
        let session = entry("Session", false); // path: None
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![disk, session],
            Vec::new(),
        );
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(0));
        assert_eq!(
            app.play_player.as_deref(),
            Some(std::path::Path::new("Players/Disk.plr")),
            "the disk card's file becomes the active player"
        );
        assert!(matches!(app.front, Some(FrontScreen::WorldSelect)));
        // The session stand-in: no file, the park clears back to None.
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(1));
        assert!(app.play_player.is_none(), "the disk-less card parks None");
    }

    /// The favourites survive the save/load round (BUG-03): two slots
    /// toggled, flattened into the App's internal `favorite_slots`/
    /// `inv_favorites` u64 slot mask (serialized to `.plr` as one bool
    /// `favorited` after `prefix` per item, `Player.cs:55547-55553`/
    /// `56085-56088`) and read back, land on the same two slots — the App's
    /// `favorite_slots` used to be UI state with no file representation.
    #[test]
    fn the_favorites_round_trip_through_the_slot_mask() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        app.hydrate_favorites(0);
        assert_eq!(app.toggle_favorite(3), 12, "the menu tick id");
        assert!(app.is_favorite(3));
        app.toggle_favorite(9);
        let bits = app.favorite_bits();
        assert_eq!(bits, 1 << 3 | 1 << 9, "the two stars land in the internal slot mask");
        // The load half: a fresh App hydrates the same two slots.
        let mut loaded = flow_app(None, Vec::new(), Vec::new());
        loaded.hydrate_favorites(bits);
        assert!(loaded.is_favorite(3) && loaded.is_favorite(9));
        assert!(!loaded.is_favorite(4), "the untouched slot stays unstarred");
        // The toggle is reversible and the bits follow it.
        loaded.toggle_favorite(3);
        assert_eq!(loaded.favorite_bits(), 1 << 9);
    }

    /// The front-end half of the audio clock (BUG-01): with a front screen
    /// live, the per-frame `update_menu_music` decides the title track
    /// (`Main.cs:12719-12796`'s `gameMenu` arm), so `cur_music` leaves 0
    /// before any world is entered.
    #[test]
    fn the_front_screen_ticks_the_menu_music() {
        let mut app = flow_app(Some(FrontScreen::WorldSelect), Vec::new(), Vec::new());
        app.front = Some(FrontScreen::WorldSelect);
        assert_eq!(app.music.cur_music, 0, "the boot state is silent");
        app.update_menu_music();
        assert_eq!(
            app.music.cur_music, 51,
            "the world-select screen plays the title track"
        );
        // The menu env is the menu arm regardless of which screen is up.
        let mut no_menu = flow_app(None, Vec::new(), Vec::new());
        no_menu.update_menu_music();
        assert_eq!(
            no_menu.music.cur_music, 51,
            "no front screen: the plain track"
        );
    }

    /// The creation screens do NOT feed the menu ladder: `WorldGen.Reset`
    /// writes the seed statics when GENERATION starts (`WorldGen.cs:11115-
    /// 11138`), so the menu arm sees the previous/default values and plays
    /// the plain title (`Main.cs:12762-12784`). The seed theme starts on
    /// `UIWorldLoad`, where the running job holds the resolved flags (see
    /// `App::update_menu_music`).
    #[test]
    fn the_creation_screens_seed_drives_the_menu_track() {
        let draft = ui::world_creation::NewWorldDraft::new(1, 0);
        let mut app = flow_app(
            Some(FrontScreen::WorldCreation(draft)),
            Vec::new(),
            Vec::new(),
        );
        if let Some(FrontScreen::WorldCreation(d)) = &mut app.front {
            d.seed = "5162020".into(); // the drunk world's seed text
        }
        app.update_menu_music();
        assert_eq!(
            app.music.cur_music, 51,
            "the plain title until generation writes the statics"
        );
        if let Some(FrontScreen::WorldCreation(d)) = &mut app.front {
            d.seed = "celebrationmk10".into(); // the anniversary seed text
        }
        app.update_menu_music();
        assert_eq!(
            app.music.cur_music, 51,
            "the creation draft is not the WorldGen static"
        );
    }

    #[test]
    fn f1_the_wheel_scrolls_the_list_and_the_last_delete_opens_the_confirm() {
        // `flow_app` runs at the deterministic 1280x720, so the 6-card list is
        // [327,232,601,366] over 606 px of rows: 240 px of travel
        // (`UIScrollbar.cs:75`). Two notches down (2 * 120 px, `UIList.cs:112`)
        // reach the bottom, where card 5's Delete sits at y 565-587 — inside
        // the 598 px view — and the click opens menuMode 5 (`:243-255`).
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("P", true); 6],
            vec![],
        );
        app.mouse_pos = Vec2::new(600.0, 400.0); // over the list, on no button
        assert!(app.front_wheel(-1), "the list screen consumes the wheel");
        assert_eq!(app.front_scroll, 120.0);
        assert!(app.front_wheel(-1));
        assert_eq!(app.front_scroll, 240.0, "clamped to 606 - 366");
        // a11-cs-02-5: the rows move only in `UIList.DrawSelf`, so a click
        // resolves against the offset the last draw used — the real loop draws
        // between the wheel event and the click, so snapshot it here.
        app.front_scroll_drawn = app.front_scroll;
        let screen = Vec2::new(1280.0, 720.0);
        let l = app.select_layout(screen, &ui::char_select::select_player(), app.players.len());
        let delete = ui::char_select::card_layout(l.input_list(), 5).delete;
        assert_eq!(delete, [900.0, 565.0, 22.0, 22.0]);
        app.mouse_pos = Vec2::new(delete[0] + 11.0, delete[1] + 11.0);
        app.handle_front_click();
        assert!(app.front.is_none(), "mode 5 clears the 888 state");
        let m = app.menu.as_ref().expect("the confirm opens");
        assert_eq!(m.page, P::ConfirmDeletePlayer);
        assert_eq!(m.confirm_index, 5);
    }

    #[test]
    fn f1_a_scrollbar_press_on_the_track_jumps_the_list_and_takes_the_press() {
        // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`) on the track
        // below the handle jumps the view; the same press must not also fire a
        // card button (`evt.Target == this`). 8 players at 1280x720: view 366,
        // content 808, inner 237..593 (356 tall), handle 168 tall
        // (356*366/808 truncated + 7) from y 234, so y 500 is track and jumps to
        // (500 - 237 - 84) / 356 * 808 = 406.27.
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("P", true); 8],
            vec![],
        );
        let screen = Vec2::new(1280.0, 720.0);
        let bar = app
            .select_layout(screen, &ui::char_select::select_player(), app.players.len())
            .scrollbar;
        assert_eq!(bar, [933.0, 232.0, 20.0, 366.0]);
        app.mouse_pos = Vec2::new(bar[0] + 10.0, 500.0);
        assert!(app.front_scrollbar_press(), "the bar takes the press");
        assert_eq!(app.front_scroll_drag, None, "a track press does not drag");
        assert!((app.front_scroll - 406.27).abs() < 0.1, "{}", app.front_scroll);
        assert!(app.front.is_some(), "no card click fired");
    }

    /// F2 — the world-select Back falls through to the character select (1) in
    /// both sessions: after Host-&-Play `GoBackClick` sets `menuMode = 12`
    /// (`UIWorldSelect.cs:118-122`), which 1.4.6.2 turns into a one-frame
    /// switch to the multiplayer character select (`Main.cs:52047-52054`).
    #[test]
    fn f2_world_back_goes_to_the_character_select_after_host_and_play() {
        let mut app = flow_app(None, vec![], vec![]);
        app.menu_server = true;
        app.front = Some(FrontScreen::WorldSelect);
        app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldBack);
        assert!(
            matches!(app.front, Some(FrontScreen::CharSelect)),
            "menuMode = 12 → 1, the multiplayer character select"
        );
        assert!(app.menu.is_none(), "no drawn multiplayer page");
        assert!(app.menu_server, "menuMultiplayer stays true");

        let mut app = flow_app(None, vec![], vec![]);
        app.menu_server = false;
        app.front = Some(FrontScreen::WorldSelect);
        app.apply_front_flow(FrontScreen::WorldSelect, FlowClick::WorldBack);
        assert!(
            matches!(app.front, Some(FrontScreen::CharSelect)),
            "menuMode = 1 in single-player"
        );
    }

    /// F3 — `UICharacterSelect.OnActivate` resets the active player
    /// (`UICharacterSelect.cs:135-139`): re-entering the char select drops the
    /// previous card's difficulty stand-ins.
    #[test]
    fn f3_entering_the_character_select_clears_the_active_player() {
        let mut app = flow_app(None, vec![], vec![]);
        app.play_player = Some(std::path::PathBuf::from("Players/Someone.plr"));
        app.session_draft = Some(ui::char_creation::NewPlayerDraft {
            difficulty: 3,
            ..Default::default()
        });
        app.enter_front(FrontScreen::CharSelect);
        assert!(app.play_player.is_none(), "ActivePlayerFileData = new");
        assert!(app.session_draft.is_none(), "the difficulty stand-in resets");
        assert_eq!(app.active_player_difficulty(), 0, "the fresh default");
    }

    /// F1 — every front screen's Escape/Back arm routes through its existing
    /// Back click (`UILinksInitializer.FancyExit`, `:2217-2252`). Reports is
    /// a plain `UIState` with no `IHaveBackButtonCommand`, so it stays silent.
    #[test]
    fn f1_escape_back_is_wired_for_every_front_screen() {
        let src = include_str!("flow.rs");
        let key = src
            .split("fn key(&self, app: &mut App, event: &KeyEvent)")
            .nth(1)
            .expect("the screen key arm");
        let key = key
            .split("fn commit_resource_pack_selection")
            .next()
            .expect("the key arm's tail");
        for (screen, click) in [
            ("FrontScreen::CharSelect =>", "FlowClick::CharBack"),
            ("FrontScreen::WorldSelect =>", "FlowClick::WorldBack"),
            ("FrontScreen::WorldCreation(_) =>", "FlowClick::WorldCreateBack"),
            ("FrontScreen::CharCreation(_) =>", "FlowClick::CharBack"),
            (
                "FrontScreen::ResourcePackSelection(_) =>",
                "FlowClick::PackSelectionBack",
            ),
            (
                "FrontScreen::WorkshopHub(state) =>",
                "FlowClick::WorkshopHubBack",
            ),
            (
                "FrontScreen::WorkshopPublishPacks(_)",
                "FlowClick::WorkshopListBack",
            ),
            (
                "FrontScreen::WorkshopPublishInfo { .. } =>",
                "FlowClick::WorkshopPublishInfoBack",
            ),
            // `UIReportsPage` has no `IHaveBackButtonCommand` (`:16`) but its
            // Draw installs `BackButtonCommand = 1` (`:234`), so `FancyExit`
            // case 1 (`UILinksInitializer.cs:2219-2224`) plays 11 and returns
            // to the main menu (F2).
            ("FrontScreen::Reports(_) =>", "FlowClick::FrontBackToMain"),
        ] {
            assert!(key.contains(screen), "missing the Back arm for {screen}");
            assert!(key.contains(click), "missing {click} in the {screen} arm");
        }
    }

    /// F4 — the printable-text append lives ONLY in `front_keyboard_input`
    /// (`Main.GetInputText`'s `!(Ctrl && !Alt)` gate, `loop.rs`); the old
    /// duplicate in `FrontScreenBehaviours::key` is deleted.
    #[test]
    fn f4_the_keyboard_text_append_lives_only_in_front_keyboard_input() {
        let src = include_str!("flow.rs");
        let key = src
            .split("fn key(&self, app: &mut App, event: &KeyEvent)")
            .nth(1)
            .expect("the screen key arm");
        let key = key
            .split("fn commit_resource_pack_selection")
            .next()
            .expect("the key arm's tail");
        assert!(
            !key.contains("event.text"),
            "the dead text append must not ride front.key"
        );
    }

    /// a13-112 - the `UIWorldGenDebug` state is a replacement screen
    /// (`UIWorldLoad.cs:50-53`, `UIWorldGenDebug.cs:847-852`), not the
    /// `UIWorldLoad` overlay: its progress bar/message are the ctor's own
    /// (`:878-896`: bar `Top = 20`, header default `Top = 0`, message
    /// `Message`/`UI.Canceling`) without the loading screen's secret-seed
    /// message overrides.
    #[test]
    fn worldgen_debug_progress_state_is_the_debug_screens_own_bar() {
        let mut state = ui::world_load::WorldLoadState::new();
        state.bar_top = 320.0;
        state.message_top = 250.0;
        state.queued_abort = true;
        state.evil_crimson = true;
        state.flags.not_the_bees = true;
        state.flags.get_good_world_gen = true;
        state.flags.tenth_anniversary_world_gen = true;
        state.flags.zenith_world = true;
        let dbg = worldgen_debug_progress_state(&state);
        assert_eq!(dbg.bar_top, 20.0, "`Top = FromPixels(20f)` (`:882`)");
        assert_eq!(dbg.message_top, 0.0, "UIHeader default Top (`:886-892`)");
        assert!(dbg.queued_abort, "UI.Canceling arm (`:897-900`)");
        assert!(dbg.evil_crimson, "bar colour input");
        assert!(dbg.progress.is_none(), "progress mirror");
        assert!(dbg.flags.tenth_anniversary_world_gen && dbg.flags.zenith_world);
        assert!(
            !dbg.flags.not_the_bees && !dbg.flags.get_good_world_gen,
            "the secret-seed message overrides belong to UIWorldLoad only"
        );
    }

    /// A08-0050 — `UIWorldGenDebug` appends its own `UIGenProgressBar`
    /// (`UIWorldGenDebug.cs:878-885`), whose `DrawSelf` still runs the
    /// `WorldGen.drunkWorldGen` flicker and rolls `Main.rand`
    /// (`UIGenProgressBar.cs:63-67`); its header is `Message`/`UI.Canceling`
    /// only (`:893-900`), never the `UIWorldLoad.DrawSelf` text overrides.
    #[test]
    fn a08_0050_worldgen_debug_bar_flickers_without_message_overrides() {
        let mut state = ui::world_load::WorldLoadState::new();
        state.progress = Some(ui::world_load::GenerationProgress {
            total_progress: 0.5,
            value: 0.25,
            message: "Generating structures".into(),
        });
        state.flags.drunk_world_gen = true;
        let mut dbg = worldgen_debug_progress_state(&state);
        assert!(dbg.flags.drunk_world_gen, "the bar keeps the drunk gate");
        assert!(dbg.suppress_message_overrides);
        // Header: the pass Message, no random-digit override and no rolls.
        let mut header_rand = tr_core::UnifiedRandom::new(42);
        let before = header_rand.peek();
        assert_eq!(
            dbg.draw_self_message(dbg.flags, &mut header_rand),
            "Generating structures"
        );
        assert_eq!(
            header_rand.peek(),
            before,
            "the debug header makes no Main.rand draws"
        );
        // Bar: the drunk flicker rolls in source order (seed 1: outer 0,
        // inner 0 -> crimson, inner 1 -> not random evil).
        let mut bar_rand = tr_core::UnifiedRandom::new(1);
        let frame = dbg.bar.draw_frame(
            dbg.evil_crimson,
            dbg.random_evil,
            dbg.flags.drunk_world_gen,
            &mut bar_rand,
        );
        assert_eq!(frame.overall_color, 4286836223, "crimson re-roll");
        assert_ne!(
            bar_rand.peek(),
            tr_core::UnifiedRandom::new(1).peek(),
            "the debug bar draws Main.rand"
        );
        // The live loading screen keeps the drunk text override (control).
        let mut live = ui::world_load::WorldLoadState::new();
        live.progress = state.progress.clone();
        live.flags = state.flags;
        let text = live.draw_self_message(live.flags, &mut tr_core::UnifiedRandom::new(42));
        assert!(!text.is_empty() && text.chars().all(|c| c.is_ascii_digit()));
    }

    /// a13-134 (flow.rs half) - the played/newly status icons are hit-testable
    /// `UIImage`s with label-only hover handlers (`UIWorldListItem.cs:173-200`,
    /// `:311-319`), so their hover edge is silent (no `FadedMouseOver` 12).
    #[test]
    fn world_select_status_icon_hover_ids_are_silent() {
        let worlds: Vec<_> = (0..6).map(|_| world_entry("W")).collect();
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], worlds);
        let cards = app.worlds.len();
        assert_eq!(cards, 6);
        // For six cards the status block starts at 39; the old generic
        // `part != PART_BODY` rule read 39 -> PART_PLAY and ticked.
        let played = ui::world_select::played_icon_id(0, cards);
        let newly = ui::world_select::newly_generated_id(0, cards);
        assert_eq!(played, 39);
        assert!(!app.front_hit_sounds(played));
        assert!(!app.front_hit_sounds(newly));
        for i in 0..cards {
            assert!(!app.front_hit_sounds(ui::world_select::played_icon_id(i, cards)));
            assert!(!app.front_hit_sounds(ui::world_select::newly_generated_id(i, cards)));
        }
        // The real card buttons still sound.
        assert!(app.front_hit_sounds(ui::select_hit::card_part(0, ui::select_hit::PART_PLAY)));
    }

    /// c1213-c1219 — the seed button is a `UIImageButton`
    /// (`UIWorldListItem.cs:126-136`) whose `MouseOver` always plays sound 12
    /// (`UIImageButton.cs:58-62`); its id block sits after the status icons and
    /// must not fall into the card-part `% PARTS` rule.
    #[test]
    fn world_select_seed_button_hover_ids_sound() {
        for cards in [3usize, 5, 6] {
            let worlds: Vec<_> = (0..cards).map(|_| world_entry("W")).collect();
            let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], worlds);
            for i in 0..cards {
                let id = ui::world_select::seed_button_id(i, cards);
                assert_eq!(id, 3 + 8 * cards as u32 + i as u32);
                assert!(
                    app.front_hit_sounds(id),
                    "seed id {id} (cards={cards}, card={i}) sounds on hover"
                );
            }
            // Control: the silently excluded blocks stay silent.
            let cards_u = cards as u32;
            assert!(!app.front_hit_sounds(
                ui::select_hit::mixed_overlay(0, cards)
            ));
            assert!(!app.front_hit_sounds(
                ui::world_select::played_icon_id(0, cards)
            ));
            assert!(app.front_hit_sounds(ui::world_select::seed_button_id(0, cards) + cards_u - 1));
            // The world icon (`UIWorldListItem.cs:69-71`) sits after the seed
            // buttons (`world_icon_id`): a `UICyclingImage`/`UIImageFramed`
            // with no `OnMouseOver` (silent) and its own
            // `OnLeftDoubleClick += PlayGame` target.
            for i in 0..cards {
                let icon = ui::world_select::world_icon_id(i, cards);
                assert!(!app.front_hit_sounds(icon));
                assert!(app.front_double_click_target(icon));
            }
        }
    }

    /// c1221 — the `DoubleClick` press raises only `OnLeftDoubleClick`
    /// (`UIElement.cs:456-466`): the `OnLeftClick`-wired favourite star must not
    /// toggle on the press (it fires on the release `ClickEvent` only).
    #[test]
    fn double_click_press_does_not_fire_on_left_click_buttons() {
        let players = vec![entry("Alpha", true)];
        let mut app = flow_app(Some(FrontScreen::CharSelect), players, Vec::new());
        app.pointer.tick(300.0);
        let (sw, sh) = app.screen_size();
        let l = ui::char_select::resolved_layout(
            Vec2::new(sw, sh),
            app.front_header_w("Select Player"),
            1,
        );
        let c0 = ui::char_select::card_layout(l.list, 0);
        app.mouse_pos = centre(c0.favorite);
        let before = app.players[0].is_favorite;
        app.pointer_event = Some(ui::pointer::PointerEvent::DoubleClick);
        app.handle_front_click();
        assert_eq!(
            app.players[0].is_favorite, before,
            "a double-click press does not toggle favourite (OnLeftClick only)"
        );
        assert!(matches!(app.front, Some(FrontScreen::CharSelect)));
    }

    /// A08-0054 — the second press inside 500 ms raises `MouseDownEvent`
    /// before `DoubleClickEvent` (`UserInterface.cs:239-243`), so an
    /// `OnLeftMouseDown` control on a press-activated screen (here
    /// UIWorldCreation's size option buttons) fires again on the `DoubleClick`
    /// press; the `OnLeftClick` suppression must not drop it.
    #[test]
    fn a08_0054_double_click_press_reruns_press_activated_controls() {
        let front = FrontScreen::WorldCreation(ui::world_creation::NewWorldDraft::default());
        let mut app = flow_app(Some(front), Vec::new(), Vec::new());
        app.pointer.tick(300.0); // clear the 200 ms entry lockout
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::world_creation::layout(screen, 0.0);
        // First press: plain Down edge (Small, size id 0).
        app.mouse_pos = centre(l.size_buttons[0]);
        app.pointer_event = Some(ui::pointer::PointerEvent::Down);
        app.handle_front_click();
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the world creation screen stays live");
        };
        assert_eq!(draft.size, 0);
        // Second press inside the window: DoubleClick still fires the paired
        // MouseDownEvent, so the option button activates again (Large, 2).
        app.mouse_pos = centre(l.size_buttons[2]);
        app.pointer_event = Some(ui::pointer::PointerEvent::DoubleClick);
        app.handle_front_click();
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the world creation screen stays live");
        };
        assert_eq!(
            draft.size, 2,
            "the DoubleClick press runs the OnLeftMouseDown control"
        );
    }

    /// A08-0053 — a short (non-overflowing) log still opens at scroll 0:
    /// `GoToBottom` (`UIReportsPage.cs:125`) on the detached `SetView` sizes
    /// yields `(content - view).max(0) = 0`; the empty log's initial message
    /// is the vanilla no-pack/no-Steam state.
    #[test]
    fn reports_open_at_scroll_zero_when_the_log_does_not_overflow() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        app.open_reports();
        let Some(FrontScreen::Reports(state)) = app.front.as_ref() else {
            panic!("open_reports opens the reports page");
        };
        assert_eq!(state.scroll, 0.0, "a non-overflowing log stays at the top");
    }

    /// A08-0053 — `BuildPage` appends the list (`UIReportsPage.cs:117`) before
    /// `SetScrollbar` (`:124`), so the list is laid out when `SetView` runs and
    /// `GoToBottom` (`:125`) lands `ViewPosition` at `detached_content - view`
    /// (the attach re-wrap `:190-208` only re-clamps it). With an overflowing
    /// log the page opens on the newest (bottom) entries.
    #[test]
    fn a08_0053_reports_open_scrolled_to_the_bottom() {
        let mut app = flow_app(None, Vec::new(), Vec::new());
        let text = format!("{} b", "a".repeat(52));
        for _ in 0..12 {
            app.issue_reporter.add_report(text.clone());
        }
        app.open_reports();
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let container = ui::reports::container_rect(screen);
        let panel = ui::reports::panel_rect(&container);
        let log = ui::reports::log_rect(&panel);
        let Some(FrontScreen::Reports(state)) = app.front.as_ref() else {
            panic!("open_reports opens the reports page");
        };
        let rows: Vec<&ui::reports::Report> = state.reports.iter().collect();
        let (attached, settled, detached) =
            ui::reports::log_content_latched(&log, &rows, &app.lookups, false);
        assert!(attached, "twelve rows overflow the log");
        assert!(detached > log[3], "the detached pass already overflows");
        assert_eq!(state.scroll, ui::reports::go_to_bottom(log[3], detached));
        assert!(state.scroll > 0.0, "the page opens at the bottom");
        assert!(
            state.scroll <= ui::reports::go_to_bottom(log[3], settled),
            "the attach re-wrap only clamps the GoToBottom value"
        );
    }

    /// a13-131 - `UIReportsPage`'s attached bar handles `UIScrollbar.LeftMouseDown`
    /// (`UIScrollbar.cs:126-145`): a track press jumps the view, a handle grab
    /// latches `_isDragging` and the drag frame follows the pointer (`:109-112`).
    #[test]
    fn reports_scrollbar_track_and_handle_presses_scroll_the_log() {
        let reports: Vec<ui::reports::Report> = (0..12)
            .map(|i| ui::reports::Report::new(format!("report {i}")))
            .collect();
        let state = ReportsState {
            reports,
            scroll: 0.0,
            back_front: None,
            back_page: None,
            back_faded: false,
            ever_attached: false,
        };
        let mut app = flow_app(Some(FrontScreen::Reports(Box::new(state))), vec![], vec![]);
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let container = ui::reports::container_rect(screen);
        let panel = ui::reports::panel_rect(&container);
        let log = ui::reports::log_rect(&panel);
        let (attached, content) = {
            let Some(FrontScreen::Reports(state)) = app.front.as_ref() else {
                panic!("the reports page stays live");
            };
            let rows: Vec<&ui::reports::Report> = state.reports.iter().collect();
            ui::reports::log_content(&log, &rows, &app.lookups)
        };
        assert!(attached, "twelve rows overflow the log; the bar attaches");
        let bar = ui::reports::scrollbar_rect(&log);
        let handle = ui::panel::scrollbar_handle_at(bar, log[3], content, 0.0);
        // Track press below the handle: `:137-141` centres the handle there.
        app.mouse_pos = Vec2::new(bar[0] + 10.0, bar[1] + log[3] - 4.0);
        assert!(!crate::ui::in_rect(app.mouse_pos, handle), "off the handle");
        assert!(app.front_scrollbar_press(), "the bar takes the press");
        assert!(app.front_scroll_drag.is_none(), "a track press does not drag");
        let Some(FrontScreen::Reports(state)) = app.front.as_ref() else {
            panic!("the reports page stays live");
        };
        assert!(state.scroll > 0.0, "the track jump moved the view");
        // Handle grab: `:134-135` latches the offset, `:109-112` drags.
        if let Some(FrontScreen::Reports(state)) = app.front.as_mut() {
            state.scroll = 0.0;
        }
        let handle = ui::panel::scrollbar_handle_at(bar, log[3], content, 0.0);
        app.mouse_pos = centre(handle);
        assert!(app.front_scrollbar_press(), "the handle takes the press");
        assert!(app.front_scroll_drag.is_some(), "the grab latches the drag");
        app.mouse_pos.y += 30.0;
        app.front_scrollbar_drag();
        let Some(FrontScreen::Reports(state)) = app.front.as_ref() else {
            panic!("the reports page stays live");
        };
        assert!(state.scroll > 0.0, "the drag moved the view");
    }

    /// a13-132 - the flat-table screens (resource packs, Advanced tab, secret
    /// seeds list) give every control its own element id so a press on A
    /// released over B is cancelled (`UserInterface.cs:247-255`), and the
    /// secret-seeds handle owns the scrollbar id.
    #[test]
    fn flat_front_screens_use_distinct_element_ids() {
        let (sw, sh) = (1280.0, 720.0);
        let screen = Vec2::new(sw, sh);
        // WorldCreationAdvanced: option cells + Apply have distinct ids.
        let mut app = flow_app(
            Some(FrontScreen::WorldCreationAdvanced(
                ui::world_creation::NewWorldDraft::new(0, 0),
            )),
            vec![],
            vec![],
        );
        let root = ui::world_creation_advanced::root_rect(screen);
        let info = ui::world_creation_advanced::info_rect(
            &ui::world_creation_advanced::panel_rect(&root),
        );
        let list = ui::world_creation_advanced::list_rect(&info);
        app.mouse_pos = centre(ui::world_creation_advanced::option_rect(&list, 0));
        assert_eq!(app.front_hit(), Some(WCA_OPTION_BASE));
        app.mouse_pos = centre(ui::world_creation_advanced::option_rect(&list, 1));
        assert_eq!(app.front_hit(), Some(WCA_OPTION_BASE + 1));
        app.mouse_pos = centre(ui::world_creation_advanced::apply_rect(&root));
        assert_eq!(app.front_hit(), Some(WCA_BASE));
        // SecretSeedsList: Apply vs the first row.
        let mut draft = ui::world_creation::NewWorldDraft::new(0, 0);
        draft.add_seed_from_seedmenu("pumpkinseason");
        let mut app = flow_app(
            Some(FrontScreen::SecretSeedsList(Box::new(SecretSeedsState {
                draft,
                scroll: 0.0,
                tracked: Vec::new(),
                back_faded: false,
            }))),
            vec![],
            vec![],
        );
        let root = ui::secret_seeds_list::root_rect(screen);
        app.mouse_pos = centre(ui::secret_seeds_list::apply_rect(&root));
        assert_eq!(app.front_hit(), Some(SECRET_SEEDS_APPLY));
        let panel = ui::secret_seeds_list::panel_rect(&root);
        let inner = ui::secret_seeds_list::list_container_inner(&panel);
        let list = ui::secret_seeds_list::list_rect(&inner, false);
        app.mouse_pos = centre(ui::secret_seeds_list::row_rect(&list, 0));
        assert_eq!(app.front_hit(), Some(SECRET_SEEDS_ROW_BASE));
        // ResourcePackSelection: Back vs Open Folder.
        let mut app = flow_app(
            Some(FrontScreen::ResourcePackSelection(Box::new(
                ui::resource_packs::PackSelectionState::new(),
            ))),
            vec![],
            vec![],
        );
        let l = ui::resource_packs::layout(screen, 0.0);
        app.mouse_pos = centre(l.back);
        assert_eq!(app.front_hit(), Some(RP_BACK_ID));
        app.mouse_pos = centre(l.open_folder);
        assert_eq!(app.front_hit(), Some(RP_OPEN_FOLDER_ID));
    }

    /// a13-136 — the pack-selection bars are appended unconditionally and
    /// never set `AutoHide` (`UIResourcePackSelectionMenu.cs:382-389`/
    /// `:416-422`, `UIScrollbar.cs:29`), so `UIScrollbar.DrawSelf`'s
    /// `!AutoHide || CanScroll` (`:105`) always runs the handle-hover probe
    /// and plays 12 on the enter edge — even when the list does not overflow.
    #[test]
    fn resource_pack_selection_scrollbar_hover_ignores_the_overflow_gate() {
        let screen = Vec2::new(1280.0, 720.0);
        let mut app = flow_app(
            Some(FrontScreen::ResourcePackSelection(Box::new(
                ui::resource_packs::PackSelectionState::new(),
            ))),
            vec![],
            vec![],
        );
        let l = ui::resource_packs::layout(screen, 0.0);
        assert!(
            ui::workshop_kit::pack_content_height(0) <= l.available_list[3],
            "the empty lists do not overflow — the old gate skipped both bars"
        );
        // The empty-list handle is the full-height bar (`SetView` clamps the
        // view to max, `UIScrollbar.cs:72-78` + `:93`): aim at its centre.
        let available_handle =
            ui::panel::scrollbar_handle_at(l.available_bar, l.available_list[3], 0.0, 0.0);
        app.mouse_pos = centre(available_handle);
        assert_eq!(app.front_hit(), Some(ui::select_hit::SCROLLBAR));
        let before = app.audio.played_count();
        app.front_hover_tick(Some(ui::select_hit::SCROLLBAR));
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the handle enter edge plays 12 (`UIScrollbar.cs:117-119`)"
        );
        let enabled_handle =
            ui::panel::scrollbar_handle_at(l.enabled_bar, l.enabled_list[3], 0.0, 0.0);
        app.mouse_pos = centre(enabled_handle);
        assert_eq!(app.front_hit(), Some(ui::select_hit::SCROLLBAR));
    }

    /// a13-141 - `UIWorkshopImportWorldListItem.GoBackHere` plays 11 a second
    /// time after `UIVirtualKeyboard.Cancel`'s own 11
    /// (`UIVirtualKeyboard.cs:1084-1091`, `UIWorkshopImportWorldListItem.cs:
    /// 117-122`).
    #[test]
    fn world_import_keyboard_cancel_plays_both_menu_closes() {
        let request = ui::keyboard::Request {
            label: "Workshop.EnterNewNameForImportedWorld".into(),
            initial: "World".into(),
            allow_empty: true,
            max_length: 27,
            context: ui::keyboard::Context::Text,
        };
        let state = ui::keyboard::KeyboardState::new(&request);
        let mut app = flow_app(
            Some(FrontScreen::Keyboard(Box::new(KeyboardSession {
                request,
                state,
                back: Some(FrontScreen::WorkshopImportWorlds(Box::new(
                    ui::workshop_publish::ImportWorldsState::default(),
                ))),
                tail: KeyboardTail::WorldImport,
                rename_index: None,
                text_tint: [1.0; 4],
            }))),
            vec![],
            vec![],
        );
        let (sw, sh) = app.screen_size();
        let l = ui::keyboard::layout(Vec2::new(sw, sh), false, ui::keyboard::Context::Text);
        app.mouse_pos = centre(l.cancel);
        let before = app.audio.played_count();
        app.handle_front_click();
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "Cancel's 11 + GoBackHere's 11"
        );
        assert!(matches!(
            app.front,
            Some(FrontScreen::WorkshopImportWorlds(_))
        ));
    }

    /// A09-0076 — `Main.SelectPlayer`'s autoJoin arm (`Main.cs:68067-68076`):
    /// a pending launch join (`join_target` while the socket is still Off) opens
    /// in `CharPlay`, not before the card pick; the connecting overlay replaces
    /// the character select and no world select is opened.
    #[test]
    fn a09_0076_auto_join_connects_at_char_play() {
        let mut app = flow_app(
            Some(FrontScreen::CharSelect),
            vec![entry("Torch", false)],
            vec![],
        );
        assert!(matches!(app.net, crate::app::NetRole::Off));
        app.join_target = Some(("127.0.0.1:1".into(), "secret".into()));
        app.apply_front_flow(FrontScreen::CharSelect, FlowClick::CharPlay(0));
        assert!(
            matches!(app.net, crate::app::NetRole::Client(_)),
            "the socket opens on the card pick"
        );
        assert!(app.front.is_none(), "the character select closes");
        assert!(
            app.play_world.is_none(),
            "no world select opens for auto-join"
        );
        let m = app.menu.as_ref().expect("the connecting overlay opens");
        assert!(m.connecting, "menuMode 10 connecting overlay");
        assert_eq!(
            app.join_target,
            Some(("127.0.0.1:1".into(), "secret".into())),
            "the autoPass password is kept for PasswordRequest"
        );
    }

    /// A08-0206 — the front-end keyboard text tint reads the live per-frame
    /// `Main.tileColor` bytes (`tile_bytes` from
    /// `apply_sky_to_tiles`/`process_tile_color`), not the stale world-scan
    /// `filter_driver.tile_color`.
    #[test]
    fn a08_0206_keyboard_tint_reads_the_live_frame_tile_color() {
        let src = include_str!("frame/draw.rs");
        assert!(
            src.contains("tile_color: tile_bytes,"),
            "FrontDraw.tile_color comes from the frame's tile_bytes"
        );
        assert!(
            !src.contains("tile_color: filter_driver.tile_color"),
            "never the stale FilterDriver cache"
        );
        assert!(
            include_str!("flow.rs").contains("pub(crate) tile_color: [u8; 3],"),
            "FrontDraw carries the exact Main.tileColor bytes"
        );
    }

    /// A08-0207 — `UIVirtualKeyboard.DrawSelf` assigns the tint at `:875-878`
    /// and the children draw in `DrawChildren` after `DrawSelf`
    /// (`UIElement.cs:224-234`): the port assigns `session.text_tint` before
    /// calling `ui::keyboard::draw` (same frame, no one-frame lag).
    #[test]
    fn a08_0207_keyboard_tint_is_assigned_before_the_draw() {
        let src = include_str!("flow.rs");
        let arm = src
            .split("FrontScreen::Keyboard(session) => {")
            .nth(1)
            .expect("the keyboard draw arm");
        let set = arm
            .find("session.text_tint = tint;")
            .expect("tint assignment");
        let call = arm
            .find("ui::keyboard::draw(")
            .expect("keyboard draw call");
        assert!(
            set < call,
            "the same frame's textbox/label draw with the live tint"
        );
    }
}
