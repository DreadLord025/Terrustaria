//! W4-g23 — the Main.cs `PlaySound` census, batch 3 of 3 (code-only).
//!
//! The lane split is line-order thirds over the **272** `SoundEngine.PlaySound`
//! call sites of `decompiled/Terraria/Main.cs` (ascending line order, first
//! `:3456`, last `:68097`): g21 owns sites 1-90 (`:3456`-`:45076`), g22 owns
//! sites 91-180 (`:45085`-`:51054`), **g23 owns sites 181-272
//! (`:51067`-`:68097`)**. All three branch from `a725acb0`. The split is the
//! W4-g21 claim (`7e8a7946`, `docs/ANALYSIS.md`).
//!
//! The cues split by their C# location:
//!
//! 1. **The `DrawMenu` `menuMode` branch chain** (`:51058`-`:52431`, the 75
//!    census sites). `DrawMenu` itself runs `Main.cs:49547`-`:53674`
//!    (`protected void DrawMenu(GameTime gameTime)` up to `PostDrawMenu`) and
//!    holds 150 `PlaySound` sites, so this census covers 75 of them, not all
//!    150. Every census row is a menu-row activation playing legacy id 10
//!    (open), 11 (back/close) or 12 (tick/toggle). The rows and toggles
//!    themselves are ALREADY ported (`menu/pages.rs` + `menu/actions.rs`); the
//!    per-site cue seam that replaces the blanket `Menu_Tick` is **W4-g22's
//!    `Menu::pending_cue`** (landed `e0f81135`, merged into this branch by the
//!    union phase). This lane does NOT re-port that seam — it records the 75
//!    sites as a census ([`DRAW_MENU_CUE_CENSUS`]) the union replayed against
//!    g22's mapping (the W4-g18 `e8`-keeps-the-single-copy precedent): 70 rows
//!    are covered by the legacy pages, and 5 rows are marked `ported: false` —
//!    the four front-end rows (menuMode 16/1000000/1000001) plus the menuMode
//!    4000 LAN-search Back row (see the union notes in ANALYSIS.md). Audit 3
//!    c0725/c0726 regenerated the line keys from the current 1.4.6.2 `Main.cs`
//!    (including the new menuMode 3000 credits and 4000 LAN-search arms and
//!    the two extra menuMode 11 hub rows; the four menuMode 12 rows that do
//!    not exist in 1.4.6.2 were removed).
//!
//! 2. **The rest of `DrawMenu`** — the colour focus/button and volume hover
//!    ticks (`:52660`/`:52772`/`:52959`), the menu-row hover tick (`:53221`)
//!    and the password/IP arms (`:53339`/`:53460`) all sit INSIDE
//!    `:49547`-`:53674`, not outside it. The menu-row hover tick is landed
//!    (`app/loop.rs`'s `m.hover != before`); the rest are ported here as
//!    their *pure* cue-decision halves, unwired behind witnesses (the
//!    `npc_ai_style59` precedent).
//!
//! 3. **The tail after `DrawMenu`** (`:53675`+): Thunder (`:60395`) is landed
//!    (`rain.rs::thunder_step` + `ambient_sound::thunder_cue_pick`); the
//!    star-game hit pair, the click-pan toggle, the unity-potion map hover,
//!    the fullscreen-map close, the chat `NewText` tail and the
//!    `SelectPlayer` cue arms are ported here as their pure cue-decision
//!    halves.
//!
//! RNG: the only gameplay draws in this window are the star-game hit pair
//! (`:64884` case 38 then `:64885` case 37). Both ride `Main.rand` in the
//! `DrawStar` statement order (the sky draw pass), slot first then pitch, and
//! only past the audibility gate (`LegacySoundPlayer.cs:369` —
//! `soundVolume == 0` returns null for type > 35). Every other g23 site is a
//! draw-free legacy id (10/11/12) or the already-landed case-43 thunder. The
//! hover ticks and cue arms draw NOTHING.
#![allow(dead_code)] // census pins + deferred machines — the wired halves ride Menu::pending_cue / pending_ticks (g22 union)

/// One `DrawMenu` inline-cue site: the C# line, the `menuMode` branch it sits
/// in, the legacy id it plays, and whether the row/toggle is already ported.
/// The cue ids are 10 = `Menu_Open`, 11 = `Menu_Close`, 12 = `Menu_Tick`
/// (`LegacySoundPlayer.cs:750-782`). `ported` is true when `menu/pages.rs`
/// carries the row (the activation exists); the cue itself rides g22's
/// `pending_cue` seam, not this lane.
pub struct DrawMenuCueSite {
    pub line: u32,
    pub menu_mode: i32,
    pub cue: u32,
    pub ported: bool,
}

/// The 75-site `DrawMenu` `menuMode` branch-chain census, in C# line order
/// (`Main.cs:51058-52431`). `DrawMenu` itself spans `:49547`-`:53674` and holds
/// 150 `PlaySound` sites, so this census covers 75 of them, not the whole
/// function. Census only — the rows are landed, the cue seam is
/// g22's `pending_cue` (the union replay verified every row resolves to the
/// id recorded here; the new menuMode 3000/4000 arms and the two extra hub
/// rows were added by audit 3 c0725, the non-existent menuMode 12 rows dropped
/// by c0726; 5 unported rows are documented in ANALYSIS.md).
pub const DRAW_MENU_CUE_CENSUS: &[DrawMenuCueSite] = &[
    // menuMode 3000 — Credits (`Main.cs:51058-51070`, new in 1.4.6.2).
    DrawMenuCueSite { line: 51067, menu_mode: 3000, cue: 11, ported: true }, // Back -> 0
    // menuMode 11 — the Settings hub (`Main.cs:51071-51139`, 8 rows).
    DrawMenuCueSite { line: 51085, menu_mode: 11, cue: 10, ported: true }, // -> 112 General
    DrawMenuCueSite { line: 51092, menu_mode: 11, cue: 10, ported: true }, // -> 1112 Interface
    DrawMenuCueSite { line: 51099, menu_mode: 11, cue: 10, ported: true }, // -> 1111 Video
    DrawMenuCueSite { line: 51106, menu_mode: 11, cue: 11, ported: true }, // -> 26 Volume
    DrawMenuCueSite { line: 51113, menu_mode: 11, cue: 10, ported: true }, // -> 1125 Cursor
    DrawMenuCueSite { line: 51120, menu_mode: 11, cue: 10, ported: true }, // -> 1127 Controls
    DrawMenuCueSite { line: 51127, menu_mode: 11, cue: 10, ported: true }, // -> 1213 Language
    DrawMenuCueSite { line: 51135, menu_mode: 11, cue: 11, ported: true }, // Back -> 0 + SaveSettings
    // menuMode 112 — General (`:51140-51235`).
    DrawMenuCueSite { line: 51161, menu_mode: 112, cue: 12, ported: true }, // autoSave
    DrawMenuCueSite { line: 51182, menu_mode: 112, cue: 12, ported: true }, // autoPause
    DrawMenuCueSite { line: 51203, menu_mode: 112, cue: 12, ported: true }, // mapEnabled
    DrawMenuCueSite { line: 51217, menu_mode: 112, cue: 12, ported: true }, // HidePassword
    DrawMenuCueSite { line: 51224, menu_mode: 112, cue: 12, ported: true }, // PlayWhenUnfocused
    DrawMenuCueSite { line: 51233, menu_mode: 112, cue: 11, ported: true }, // Back -> 11
    // menuMode 1112 — Interface (`:51236-51355`).
    DrawMenuCueSite { line: 51257, menu_mode: 1112, cue: 12, ported: true }, // showItemText
    DrawMenuCueSite { line: 51271, menu_mode: 1112, cue: 12, ported: true }, // invasionProgressMode
    DrawMenuCueSite { line: 51282, menu_mode: 1112, cue: 12, ported: true }, // placementPreview
    DrawMenuCueSite { line: 51289, menu_mode: 1112, cue: 12, ported: true }, // HighlightNewItems
    DrawMenuCueSite { line: 51296, menu_mode: 1112, cue: 12, ported: true }, // MouseShowBuildingGrid
    DrawMenuCueSite { line: 51303, menu_mode: 1112, cue: 12, ported: true }, // GamepadDisableInstructions
    DrawMenuCueSite { line: 51331, menu_mode: 1112, cue: 12, ported: true }, // CycleNPCPortraitMode
    DrawMenuCueSite { line: 51344, menu_mode: 1112, cue: 12, ported: true }, // FlashyEffectsInterface
    DrawMenuCueSite { line: 51353, menu_mode: 1112, cue: 11, ported: true }, // Back -> 11
    // menuMode 1111 — Video (`:51356-51465`).
    DrawMenuCueSite { line: 51363, menu_mode: 1111, cue: 10, ported: true }, // -> 111 Resolution
    DrawMenuCueSite { line: 51370, menu_mode: 1111, cue: 11, ported: true }, // -> 28 Parallax
    DrawMenuCueSite { line: 51377, menu_mode: 1111, cue: 12, ported: true }, // CycleFrameSkipMode
    DrawMenuCueSite { line: 51384, menu_mode: 1111, cue: 12, ported: true }, // NextLightMode
    DrawMenuCueSite { line: 51405, menu_mode: 1111, cue: 12, ported: true }, // qaStyle
    DrawMenuCueSite { line: 51415, menu_mode: 1111, cue: 12, ported: true }, // BackgroundEnabled
    DrawMenuCueSite { line: 51422, menu_mode: 1111, cue: 12, ported: true }, // ChildSafety
    DrawMenuCueSite { line: 51429, menu_mode: 1111, cue: 12, ported: true }, // MinersWobble
    DrawMenuCueSite { line: 51436, menu_mode: 1111, cue: 12, ported: true }, // TilesSwayInWind
    DrawMenuCueSite { line: 51443, menu_mode: 1111, cue: 11, ported: true }, // -> 2008 Effects
    DrawMenuCueSite { line: 51454, menu_mode: 1111, cue: 11, ported: true }, // Back -> 11 + SaveSettings
    // menuMode 2008 — Effects (`:51466-51537`).
    DrawMenuCueSite { line: 51485, menu_mode: 2008, cue: 12, ported: true }, // UseStormEffects
    DrawMenuCueSite { line: 51492, menu_mode: 2008, cue: 12, ported: true }, // ForegroundSunlightEffects
    DrawMenuCueSite { line: 51499, menu_mode: 2008, cue: 12, ported: true }, // UseHeatDistortion
    DrawMenuCueSite { line: 51512, menu_mode: 2008, cue: 12, ported: true }, // WaveQuality
    DrawMenuCueSite { line: 51519, menu_mode: 2008, cue: 12, ported: true }, // UseScreenShake
    DrawMenuCueSite { line: 51526, menu_mode: 2008, cue: 12, ported: true }, // FlashyEffectsWorld
    DrawMenuCueSite { line: 51533, menu_mode: 2008, cue: 11, ported: true }, // Back -> 1111
    // menuMode 111 — Resolution (`:51538-51611`).
    DrawMenuCueSite { line: 51550, menu_mode: 111, cue: 12, ported: true }, // resolution cycle
    DrawMenuCueSite { line: 51570, menu_mode: 111, cue: 12, ported: true }, // PendingBorderlessState
    DrawMenuCueSite { line: 51594, menu_mode: 111, cue: 11, ported: true }, // Apply -> 1111
    DrawMenuCueSite { line: 51607, menu_mode: 111, cue: 11, ported: true }, // Back -> 1111
    // menuMode 1125 — Cursor (`:51612-51687`).
    DrawMenuCueSite { line: 51626, menu_mode: 1125, cue: 10, ported: true }, // -> 25 MouseColor
    DrawMenuCueSite { line: 51635, menu_mode: 1125, cue: 10, ported: true }, // -> 252 BorderColor
    DrawMenuCueSite { line: 51644, menu_mode: 1125, cue: 12, ported: true }, // cSmartCursorModeIsToggleAndNotHold
    DrawMenuCueSite { line: 51651, menu_mode: 1125, cue: 12, ported: true }, // SmartAxeAfterPickaxe
    DrawMenuCueSite { line: 51658, menu_mode: 1125, cue: 12, ported: true }, // SmartBlocksEnabled
    DrawMenuCueSite { line: 51676, menu_mode: 1125, cue: 12, ported: true }, // LockOnHelper.CycleUseModes
    DrawMenuCueSite { line: 51685, menu_mode: 1125, cue: 11, ported: true }, // Back -> 11
    // menuMode 25 / 252 / 26 / 28 — the colour/parallax Back rows.
    DrawMenuCueSite { line: 51707, menu_mode: 25, cue: 11, ported: true }, // Back -> 1125
    DrawMenuCueSite { line: 51729, menu_mode: 252, cue: 11, ported: true }, // Back -> 1125
    DrawMenuCueSite { line: 51748, menu_mode: 26, cue: 11, ported: true }, // Back -> 11
    DrawMenuCueSite { line: 51768, menu_mode: 28, cue: 11, ported: true }, // Back -> 1111
    // menuMode 272727 / 27 — the map/gameplay keybind lists.
    DrawMenuCueSite { line: 51807, menu_mode: 272727, cue: 11, ported: true }, // Back -> 11
    DrawMenuCueSite { line: 51818, menu_mode: 272727, cue: 11, ported: true }, // ResetKeys (map)
    DrawMenuCueSite { line: 51905, menu_mode: 27, cue: 11, ported: true }, // Back -> 11
    DrawMenuCueSite { line: 51911, menu_mode: 27, cue: 11, ported: true }, // ResetKeys (gameplay)
    // menuMode 1127 — Controls (`:51986-52046`).
    DrawMenuCueSite { line: 52000, menu_mode: 1127, cue: 12, ported: true }, // ReversedUpDownArmorSetBonuses
    DrawMenuCueSite { line: 52014, menu_mode: 1127, cue: 12, ported: true }, // quick-trash cycle
    DrawMenuCueSite { line: 52034, menu_mode: 1127, cue: 10, ported: true }, // -> 888 ManageControls
    DrawMenuCueSite { line: 52044, menu_mode: 1127, cue: 11, ported: true }, // Back -> 11
    // menuMode 13 / 131 — the join IP/port input screens (`:52055-52343`);
    // the menuMode 12 block (`:52047-52054`) has no PlaySound in 1.4.6.2.
    DrawMenuCueSite { line: 52103, menu_mode: 13, cue: 11, ported: true }, // gamepad Back -> 1
    DrawMenuCueSite { line: 52117, menu_mode: 13, cue: 12, ported: true }, // getIP text change
    DrawMenuCueSite { line: 52185, menu_mode: 13, cue: 11, ported: true }, // keyboard Back -> 1
    // menuMode 4000 — the LAN-search list (`:52207-52262`, new in 1.4.6.2);
    // the port has no legacy Page for it, so `ported: false`.
    DrawMenuCueSite { line: 52257, menu_mode: 4000, cue: 11, ported: false }, // Back -> 1
    DrawMenuCueSite { line: 52280, menu_mode: 131, cue: 12, ported: true }, // getPort text change
    DrawMenuCueSite { line: 52336, menu_mode: 131, cue: 11, ported: true }, // Back -> 1
    // menuMode 16 / 1000000 / 1000001 — world-size + the status/rejection tails.
    // NOT legacy `Page`s: the port replaces 16 with the `ui/world_creation.rs`
    // size row and 1000000/1000001 with the front-screen rejection notice
    // (`app/flow.rs:379-384`), so these rows are unported in the legacy menu
    // (`ported: false`); the cues ride the front-end seam instead.
    DrawMenuCueSite { line: 52363, menu_mode: 16, cue: 11, ported: false }, // Back -> 6
    DrawMenuCueSite { line: 52384, menu_mode: 16, cue: 10, ported: false }, // world size -> -7
    DrawMenuCueSite { line: 52399, menu_mode: 1000000, cue: 11, ported: false }, // Back -> 6
    DrawMenuCueSite { line: 52431, menu_mode: 1000001, cue: 11, ported: false }, // Back -> 0 (no ExitAction)
];

/// Looks up one census site by its C# line. `None` for a line outside the
/// census's `menuMode` branch chain (the merger uses this to assert coverage).
pub fn draw_menu_cue(line: u32) -> Option<&'static DrawMenuCueSite> {
    DRAW_MENU_CUE_CENSUS.iter().find(|s| s.line == line)
}

/// The colour-screen focus-change tick (`Main.cs:52660-52663`): after the four
/// HSL bars run, `if (num52 != Main.focusColor) SoundEngine.PlaySound(12)`.
/// `num52` is the focus captured at the block head; the tick fires once when
/// the focused slider/bar changed this frame (enter AND leave). Draw-free
/// legacy id 12. **W4-g23: WIRED** — `menu/mod.rs::draw_color_screen_chrome`
/// runs the capture/reset (`:52496-52497`), maps the highlight flags to the
/// focus ids (`:52528`/`:52562`/`:52601`/`:52640`) and queues through
/// `Menu::pending_ticks`; the frame loop drains after `Menu::draw`.
pub fn color_focus_tick(focus_before: i32, focus_after: i32) -> bool {
    focus_before != focus_after // `:52660`
}

/// The colour +/- button hover tick (`Main.cs:52772-52776`): inside a button's
/// hover rect, `if (Main.focusColor != (num72 + 1) * (num73 + 10))
/// SoundEngine.PlaySound(12)` before `focusColor` is set to that id. `num72`
/// is the row (0 = minus, 1 = plus), `num73` the channel (0 R, 1 G, 2 B), so
/// the ids are 10/11/12 (minus) and 20/22/24 (plus). Fires once on the
/// hover-enter edge. Draw-free id 12.
///
/// **W4-g23 wiring census: DEAD ARM — stays unwired.** The RGB block's
/// `else if (flag)` at `:52670` follows the HSL block's `if (flag)` at
/// `:52489` — the same `flag`, so the branch is unreachable in vanilla
/// (the `:52671-52863` RGB labels/buttons/`colorDelay` machine never runs).
/// The port must NOT wire this cue: there is no live C# call position.
pub fn color_button_hover_tick(focus_color: i32, row: i32, channel: i32) -> bool {
    let id = (row + 1) * (channel + 10); // `:52772`/`:52776`
    focus_color != id
}

/// The volume value-bar hover tick (`Main.cs:52959-52962`): after the
/// three bars run and `rightLock` latches, `if (IngameOptions.rightHover !=
/// rightHover) SoundEngine.PlaySound(12)`. `right_hover_before` is the
/// persistent static captured at the block head (`:52913`, `-1` when none);
/// `right_hover_after` is this frame's hovered bar. Fires once when the
/// hovered bar changed — ENTER, bar-to-bar moves AND LEAVE (the comparison
/// is `!=`, not `!= -1`). Draw-free id 12.
///
/// **W4-g23 wiring census correction:** the parallax block (`:52964-53036`)
/// has NO `PlaySound` of its own — the earlier "same shape covers parallax"
/// note was wrong. Only the menuMode 26 volume block ticks. Wired in
/// `menu/mod.rs::volume_drag_pass` (the `Menu::pending_ticks` drain).
pub fn value_bar_hover_tick(right_hover_before: i32, right_hover_after: i32) -> bool {
    right_hover_before != right_hover_after // `:52959`
}

/// `Main.CanceledGivingServerPassword` (`Main.cs:53337-53343`): the join
/// password screen's cancel plays id 11 (`:53339`) then drops to menuMode 0
/// and disconnects. **W4-g23: WIRED (g22 union)** — the JoinPassword Back
/// row (`:49938-49942`, `selectedMenu == 3`) rides g22's `pending_cue`
/// `password_back` arm in `menu/actions.rs` (the union fixed g22's tuple to
/// the row's actual `JoinIp` target); the port's Back deviates from the
/// vanilla disconnect, the cue id is the C#'s. This helper pins the id.
pub fn canceled_giving_server_password_cue() -> u32 {
    11 // `:53339`
}

/// `Main.OnSubmitServerIP` (`Main.cs:53457-53463`): submitting the join IP
/// plays id 12 (`:53460`) then opens menuMode 131. **W4-g23: WIRED (g22
/// union)** — both the Accept row (`menu/actions.rs`'s `Act::Nav`
/// `ip_submit` arm, `:52188-52191`) and the Enter path
/// (`Menu::submit_join_ip`) queue `"Menu_Tick"` on g22's `pending_cue`;
/// the event loop's single activation drain plays it. This helper pins
/// the id.
///
/// The sibling text-change ticks (`:52117` getIP, `:52280` getPort,
/// `:49897`/`:50020` the password screens — `GetInputText`'s per-frame
/// string compare) ride g22's `character`/backspace change-diff arms on
/// the same queue (the union census replay confirmed the ids match).
pub fn on_submit_server_ip_cue() -> u32 {
    12 // `:53460`
}

/// The fullscreen-map unity-potion hover tick (`Main.cs:57491-57498`): while
/// the pointer is over a same-team player's head icon and the local player
/// holds a Unity Potion (netMode 1, not already hovering, wormhole not
/// cancelled), `if (!unityMouseOver) SoundEngine.PlaySound(12)` then
/// `unityMouseOver = true`. Fires once on the hover-enter edge. `eligible`
/// folds the team/potion/netMode/wormhole gates (`:57491`); `was_hovering` is
/// `unityMouseOver`. Draw-free id 12.
///
/// **W4-g23 wiring census: DEFERRED — no live consumer.** The port's
/// fullscreen map draws only the LOCAL player's head icon
/// (`app/frame/draw.rs`'s `draw_player_map_icon`); the remote-player head
/// loop (`Main.cs:57461-57507`), `HasUnityPotion` and `cancelWormHole` are
/// unported. Wiring the cue would invent a call position; the machine
/// stays unwired behind witnesses until the remote heads land.
pub fn unity_map_hover_tick(eligible: bool, was_hovering: bool) -> bool {
    eligible && !was_hovering // `:57491` + `:57494`
}

/// The fullscreen-map close-icon click (`Main.cs:57556-57564`): the bottom-left
/// `MapIcon` button, on `mouseLeft && mouseLeftRelease`, plays id 10
/// (`:57563`) then `mapFullscreen = false`. `hovered` is the inclusive rect
/// test (`:57556`), `click_edge` the press. Returns the cue id when the close
/// fires.
///
/// **W4-g23 wiring census: DEFERRED — no live consumer.** The port's
/// fullscreen map has no close icon (the `MapIcon[num87]` button at
/// `(10, screenHeight - 40)` is undrawn); the port closes via Escape/`M`
/// (`app/loop.rs`), whose C# arms (`Player.ToggleInv`/`TryOpeningFullscreenMap`)
/// play NO sound — wiring 10 there would invent a cue. Stays unwired until
/// the icon lands.
pub fn fullscreen_map_close_cue(hovered: bool, click_edge: bool) -> Option<u32> {
    if hovered && click_edge {
        Some(10) // `:57563`
    } else {
        None
    }
}

/// The click-pan control toggle (`Main.cs:64510-64513`, inside
/// `GetPlayerControlledCameraPan`): when the pan button mode is `Click`, the
/// player can toggle pan-with-interact, and the right button just became true
/// (`flag`), `SoundEngine.PlaySound(12)` then `hasClickPanOn = !hasClickPanOn`.
/// Returns the new `hasClickPanOn` when the toggle fires (cue 12), `None`
/// otherwise. `mode_is_click` folds `buttonControlMode == Click`,
/// `can_toggle` is `CanTogglePanControlModeWithInteract()`, `right_just_pressed`
/// is the `Utils.JustBecameTrue(Main.mouseRight, ...)` edge (`:64464`).
///
/// **W4-g23 wiring census: WIRED (E6-9).** The port's
/// `world_sim/camera.rs::get_player_controlled_camera_pan` reads the
/// `PlayerInput.CurrentProfile.PanControl_Keyboard` mode, `GetPanControlValues`
/// (the held-item pan factors) and the `_panControlKeyAvailable` latch, then
/// calls this helper and, on `Some(new_state)`, plays `Menu_Tick`
/// (`app.audio.play_menu`, `:64512`) and stores `has_click_pan_on = new_state`.
pub fn click_pan_toggle(
    mode_is_click: bool,
    can_toggle: bool,
    right_just_pressed: bool,
    has_click_pan_on: bool,
) -> Option<bool> {
    if mode_is_click && can_toggle && right_just_pressed {
        Some(!has_click_pan_on) // `:64513`, cue 12 at `:64512`
    } else {
        None
    }
}

/// `Main.NewText` / `NewTextMultiline`'s cue tail (`Main.cs:66451-66461`):
/// both overloads push the line to `chatMonitor` then `SoundEngine.PlaySound(12)`
/// (`:66454` / `:66460`). **W4-g23: WIRED** — centralized in
/// `chat.rs::ChatMonitor::new_text` (the `pending_cues` queue); the frame
/// loop drains once per frame (`app/frame.rs`) and the achievement
/// subscriber drains its own lines inline (`app/mod.rs`), so every append
/// plays exactly one 12, in append order.
pub fn new_text_cue() -> u32 {
    12 // `:66454` / `:66460`
}

/// `Main.SelectPlayer`'s cue arms (`Main.cs:68049-68100`): with no pending
/// callback, the multiplayer branch plays id 10 (`:68066`) and the
/// single-player tail plays id 10 (`:68097`). Both are the constant 10.
/// **W4-g23: LANDED-BY-EQUIVALENT** — the port plays `Menu_Open` on the
/// front-screen `CharPlay` click (`app/flow.rs:1269`), the port's
/// `SelectPlayer` call position; no new wiring needed. Recorded for the
/// census. `multiplayer` selects the branch (both draw nothing, both 10).
pub fn select_player_cue(multiplayer: bool) -> u32 {
    let _ = multiplayer; // both arms play 10 (`:68066` / `:68097`)
    10
}

/// One star-game hit's case-38 (coin) decisions
/// (`LegacySoundPlayer.cs:1348-1361`): `Main.starGame` cuts the volume ×0.15
/// (`:1350-1353`), `Main.rand.Next(5)` (`:1354`) picks the `SoundCoin[0..4]`
/// slot, `Main.rand.Next(-40, 41) * 0.002` (`:1358`) rolls the pitch — TWO
/// draws, slot first. This is the SAME case the landed
/// `sound::coin_pickup_case38` models; the star hit reaches it through
/// `PlaySound(38)` (`Main.cs:64884`). Re-exported as a thin wrapper so the
/// star pair reads as one unit; the draw order is slot then pitch.
pub fn star_hit_case38(rng: &mut dyn FnMut(i32, i32) -> i32) -> (i32, f32, f32) {
    crate::sound::coin_pickup_case38(true, rng) // starGame is always on here
}

/// One star-game hit's case-37 (item) decisions
/// (`LegacySoundPlayer.cs:1337-1347`): `Main.rand.Next(57, 59)` (`:1339`)
/// picks the `SoundItem[57..58]` slot, the volume is cut ×0.15 while
/// `Main.starGame` (`:1340` — the star hit always has it on), then
/// `Main.rand.Next(-40, 41) * 0.01` (`:1344`) rolls the pitch — TWO draws,
/// slot first. NOT the case-2 item family (`sound::legacy_family_pitch`'s
/// `Item(_)` default is `Next(-6,7)*0.01`); case 37 is its own arm with the
/// wider ±0.40 window at ×0.01. The caller gates on audibility BEFORE drawing.
pub fn star_hit_case37(rng: &mut dyn FnMut(i32, i32) -> i32) -> (i32, f32, f32) {
    let slot = rng(57, 59); // `:1339`
    let tweak = 0.15; // `:1340`, starGame on
    let pitch = rng(-40, 41) as f32 * 0.01; // `:1344`
    (slot, tweak, pitch)
}

/// The star-game hit's `fallSpeed` reflection (`Main.cs:64874-64883`): when
/// `Main.starGame`, the star is falling (`fallSpeed.Y > 0`) and the pointer is
/// within 70 px, `starsHit++`, then `fallSpeed = (starPos - mouse).Normalize()
/// * 10`, and if the result still points down (`Y > 0`) it is flipped up
/// (`Y *= -1`). Returns the reflected velocity; the caller bumps `starsHit`
/// and plays the case-38 then case-37 pair (`:64884-64885`). `within_70` is
/// the `Vector2.Distance(mouse, starPos) < 70f` gate (`:64874`).
///
/// **W4-g23 wiring census: DEFERRED — hit branch not yet in the sky draw.**
/// `Main.starGame` is set only by `WorldGen.Reset`'s everything-seed arm
/// (`WorldGen.cs:11238-11241`) and cleared outside worldgen
/// (`Main.cs:64615`); the falling-star machine HAS landed (`star_field.rs`'s
/// `Star.falling`/`fall_speed_*`/`update_star`, `world_sim/weather.rs`'s
/// ZENITH launch and `render/sky.rs`'s falling trail), but the draw loop
/// still takes `stars: &[Star]` with no mouse, `star_game`, RNG stream or
/// audio handle, so this hit/reflect branch is not called there yet. The
/// exact RNG slots (case 38 then 37) are pinned by the witnesses below.
pub fn star_hit_reflect(
    star_pos: [f32; 2],
    mouse: [f32; 2],
    fall_speed_y: f32,
    within_70: bool,
    star_game: bool,
) -> Option<[f32; 2]> {
    if !(star_game && fall_speed_y > 0.0 && within_70) {
        return None; // `:64874`
    }
    let dx = star_pos[0] - mouse[0]; // `:64877`
    let dy = star_pos[1] - mouse[1];
    // `:64878` Normalize — XNA's `Vector2.Normalize` is `v * (1 / sqrt(x*x + y*y))`,
    // so a zero-length delta (a star exactly on the mouse, allowed by the `< 70`
    // gate) gives `0 * inf = NaN`, exactly as C#; `NaN > 0` is false, so `:64880`
    // does not flip it.
    let inv_len = 1.0 / (dx * dx + dy * dy).sqrt();
    let mut nx = dx * inv_len;
    let mut ny = dy * inv_len;
    nx *= 10.0; // `:64879`
    ny *= 10.0;
    if ny > 0.0 {
        ny *= -1.0; // `:64880-64883`
    }
    Some([nx, ny])
}

/// The full star-game hit sound pair, in C# statement order
/// (`Main.cs:64884-64885`): case 38 FIRST, then case 37. Both draw on
/// `Main.rand` (the `DrawStar` sky pass), slot then pitch, and only when
/// audible (`sound_volume > 0`, the `LegacySoundPlayer.cs:369` guard for
/// type > 35). Returns `None` when silent (no draws), else the two
/// `(slot, volume_tweak, pitch)` results in play order. The four draws are
/// `[Next(5), Next(-40,41)]` (38) then `[Next(57,59), Next(-40,41)]` (37).
pub fn star_hit_sound_pair(
    sound_volume: f32,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> Option<((i32, f32, f32), (i32, f32, f32))> {
    if sound_volume <= 0.0 {
        return None; // `:369` — type 38/37 > 35, silent returns null, NO draws
    }
    let c38 = star_hit_case38(rng); // `:64884`
    let c37 = star_hit_case37(rng); // `:64885`
    Some((c38, c37))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- the DrawMenu census (Main.cs:51058-52431) -----------------------

    #[test]
    fn g23_the_census_holds_the_75_draw_menu_sites_in_line_order() {
        assert_eq!(DRAW_MENU_CUE_CENSUS.len(), 75);
        // Strictly ascending C# line order, first the 1.4.6.2 menuMode 3000
        // Back (:51067), last menuMode 1000001 (:52431).
        assert_eq!(DRAW_MENU_CUE_CENSUS.first().unwrap().line, 51067);
        assert_eq!(DRAW_MENU_CUE_CENSUS.last().unwrap().line, 52431);
        for w in DRAW_MENU_CUE_CENSUS.windows(2) {
            assert!(w[0].line < w[1].line, "line order");
        }
        // Every cue is a draw-free menu id (10/11/12).
        assert!(DRAW_MENU_CUE_CENSUS.iter().all(|s| matches!(s.cue, 10 | 11 | 12)));
        // The 1.4.6.2 DrawMenu menuMode-12 block (:52047-52054) has no
        // PlaySound, so no census row may claim menuMode 12 (c0726).
        assert!(DRAW_MENU_CUE_CENSUS.iter().all(|s| s.menu_mode != 12));
        assert!(draw_menu_cue(52047).is_none());
    }

    #[test]
    fn g23_the_census_ids_match_the_csharp_arms() {
        // Spot-check the id split against the C# branches: the Settings hub
        // opens General with 10 (:51085) but the Volume hop plays 11 (:51106).
        assert_eq!(draw_menu_cue(51085).unwrap().cue, 10);
        assert_eq!(draw_menu_cue(51106).unwrap().cue, 11);
        // The General toggles all tick 12 (:51161 autoSave).
        assert_eq!(draw_menu_cue(51161).unwrap().cue, 12);
        // The Video Effects open is 11 (:51443), not 10 — the C# plays the
        // close cue on that forward hop.
        assert_eq!(draw_menu_cue(51443).unwrap().cue, 11);
        // The Controls ManageControls open is 10 (:52034).
        assert_eq!(draw_menu_cue(52034).unwrap().cue, 10);
        // The new 1.4.6.2 menuMode 3000 and 4000 Back rows play 11.
        assert_eq!(draw_menu_cue(51067).unwrap().cue, 11);
        assert_eq!(draw_menu_cue(52257).unwrap().menu_mode, 4000);
        assert_eq!(draw_menu_cue(52257).unwrap().cue, 11);
        // A line outside the chain resolves to None: the last g22 site
        // (:51054, menuMode 9) and the stale pre-1.4.6.2 keys.
        assert!(draw_menu_cue(51054).is_none());
        assert!(draw_menu_cue(49734).is_none());
        assert!(draw_menu_cue(50711).is_none());
        // Inside DrawMenu, but not a census row (the tail sites start :52662).
        assert!(draw_menu_cue(52662).is_none());
    }

    #[test]
    fn g23_the_world_size_and_status_rows_are_unported_legacy() {
        // menuMode 16/1000000/1000001 have no legacy Page (the front-end
        // replaces them) and menuMode 4000 (the LAN-search list) has none
        // either, so the census marks the five rows unported.
        for line in [52363, 52384, 52399, 52431, 52257] {
            assert!(!draw_menu_cue(line).unwrap().ported, "line {line}");
        }
        // The settings and credits rows ARE ported.
        assert!(draw_menu_cue(51161).unwrap().ported);
        assert!(draw_menu_cue(51067).unwrap().ported);
        // Exactly the five front-end/LAN rows are unported.
        assert_eq!(DRAW_MENU_CUE_CENSUS.iter().filter(|s| !s.ported).count(), 5);
    }

    // ---- colour/volume hover ticks (Main.cs:52662/52774/52961) -----------

    #[test]
    fn g23_the_color_focus_tick_fires_on_the_change_edge() {
        assert!(color_focus_tick(0, 1)); // :52660 num52 != focusColor
        assert!(!color_focus_tick(2, 2)); // unchanged, no tick
        assert!(color_focus_tick(-1, 0)); // first focus
    }

    #[test]
    fn g23_the_color_button_ids_are_row_times_channel_plus_ten() {
        // :52772/:52776 — (num72+1)*(num73+10): minus row 10/11/12, plus
        // row 20/22/24 (num73 is the 0..2 channel index, not a 0..2 addend).
        // The tick fires only when the id differs.
        assert!(color_button_hover_tick(0, 0, 0)); // id 10, was 0
        assert!(!color_button_hover_tick(10, 0, 0)); // already focused 10
        assert!(color_button_hover_tick(10, 1, 2)); // id 24, was 10
        assert!(!color_button_hover_tick(24, 1, 2)); // id 24 unchanged
    }

    #[test]
    fn g23_the_value_bar_hover_tick_fires_on_the_change_edge() {
        assert!(value_bar_hover_tick(-1, 0)); // :52959 first hover
        assert!(!value_bar_hover_tick(1, 1)); // same bar
        assert!(value_bar_hover_tick(0, 2)); // moved bars
        assert!(value_bar_hover_tick(1, -1)); // left the bars
    }

    // ---- password/IP cue arms (Main.cs:53339/53460) ----------------------

    #[test]
    fn g23_the_password_cancel_closes_and_the_ip_submit_ticks() {
        assert_eq!(canceled_giving_server_password_cue(), 11); // :53339
        assert_eq!(on_submit_server_ip_cue(), 12); // :53460
    }

    // ---- unity-map hover + fullscreen close (Main.cs:57496/57563) --------

    #[test]
    fn g23_the_unity_hover_ticks_once_on_entry() {
        assert!(unity_map_hover_tick(true, false)); // :57494 enter edge
        assert!(!unity_map_hover_tick(true, true)); // already hovering
        assert!(!unity_map_hover_tick(false, false)); // not eligible
        assert!(!unity_map_hover_tick(false, true));
    }

    #[test]
    fn g23_the_fullscreen_close_needs_hover_and_the_click_edge() {
        assert_eq!(fullscreen_map_close_cue(true, true), Some(10)); // :57563
        assert_eq!(fullscreen_map_close_cue(true, false), None); // no press
        assert_eq!(fullscreen_map_close_cue(false, true), None); // off-icon
    }

    // ---- click-pan toggle (Main.cs:64512) --------------------------------

    #[test]
    fn g23_the_click_pan_toggles_only_on_the_right_press_edge() {
        // mode Click + can toggle + right just pressed -> flip, cue 12.
        assert_eq!(click_pan_toggle(true, true, true, false), Some(true));
        assert_eq!(click_pan_toggle(true, true, true, true), Some(false));
        // No edge, no toggle.
        assert_eq!(click_pan_toggle(true, true, false, false), None);
        // Not Click mode, or cannot toggle.
        assert_eq!(click_pan_toggle(false, true, true, false), None);
        assert_eq!(click_pan_toggle(true, false, true, false), None);
    }

    // ---- NewText + SelectPlayer (Main.cs:66454/68066/68097) --------------

    #[test]
    fn g23_the_new_text_tail_ticks_and_select_player_opens() {
        assert_eq!(new_text_cue(), 12); // :66454/:66460
        assert_eq!(select_player_cue(true), 10); // :68066 multiplayer
        assert_eq!(select_player_cue(false), 10); // :68097 single-player
    }

    // ---- star-game hit pair (Main.cs:64884-64885) ------------------------

    #[test]
    fn g23_the_star_hit_case38_draws_slot_then_pitch() {
        let mut draws = Vec::new();
        let (slot, tweak, pitch) = star_hit_case38(&mut |lo, hi| {
            draws.push((lo, hi));
            if lo == 0 { 3 } else { 20 }
        });
        // starGame cuts the volume x0.15; slot Next(5), pitch Next(-40,41)*0.002.
        assert_eq!(slot, 3);
        assert!((tweak - 0.15).abs() < 1e-6);
        assert!((pitch - 20.0 * 0.002).abs() < 1e-6);
        assert_eq!(draws, vec![(0, 5), (-40, 41)]); // slot FIRST
    }

    #[test]
    fn g23_the_star_hit_case37_draws_slot_then_pitch_wider_window() {
        let mut draws = Vec::new();
        let (slot, tweak, pitch) = star_hit_case37(&mut |lo, hi| {
            draws.push((lo, hi));
            if lo == 57 { 58 } else { -40 }
        });
        // slot Next(57,59), pitch Next(-40,41)*0.01 (NOT the case-2 *0.002).
        assert_eq!(slot, 58);
        assert!((tweak - 0.15).abs() < 1e-6);
        assert!((pitch - (-40.0 * 0.01)).abs() < 1e-6);
        assert_eq!(draws, vec![(57, 59), (-40, 41)]);
    }

    #[test]
    fn g23_the_star_pair_plays_38_before_37_four_draws_in_order() {
        let mut draws = Vec::new();
        let pair = star_hit_sound_pair(1.0, &mut |lo, hi| {
            draws.push((lo, hi));
            0
        });
        assert!(pair.is_some());
        // case 38's two draws THEN case 37's two — the C# statement order.
        assert_eq!(draws, vec![(0, 5), (-40, 41), (57, 59), (-40, 41)]);
    }

    #[test]
    fn g23_the_star_pair_is_silent_and_draw_free_at_zero_volume() {
        let mut draws = Vec::new();
        let pair = star_hit_sound_pair(0.0, &mut |lo, hi| {
            draws.push((lo, hi));
            0
        });
        // :369 — type 38/37 > 35, soundVolume 0 returns null BEFORE any draw.
        assert!(pair.is_none());
        assert!(draws.is_empty(), "no gameplay draws while silent");
    }

    #[test]
    fn g23_the_star_reflect_normalizes_times_ten_and_flips_down() {
        // Star at (100,100), mouse at (100,170): delta (0,-70), normalize
        // (0,-1), x10 -> (0,-10). Already up, no flip.
        let v = star_hit_reflect([100.0, 100.0], [100.0, 170.0], 1.0, true, true).unwrap();
        assert!((v[0]).abs() < 1e-6);
        assert!((v[1] + 10.0).abs() < 1e-6);
        // Mouse above the star: delta (0,+70) -> (0,+10) -> flipped to (0,-10).
        let v = star_hit_reflect([100.0, 100.0], [100.0, 30.0], 1.0, true, true).unwrap();
        assert!((v[1] + 10.0).abs() < 1e-6, "the down result flips up");
    }

    #[test]
    fn g23_the_star_reflect_gates_on_game_falling_and_proximity() {
        // Not starGame, or not falling, or out of 70px -> no hit.
        assert!(star_hit_reflect([0.0, 0.0], [0.0, 0.0], 1.0, true, false).is_none());
        assert!(star_hit_reflect([0.0, 0.0], [0.0, 0.0], -1.0, true, true).is_none());
        assert!(star_hit_reflect([0.0, 0.0], [0.0, 0.0], 1.0, false, true).is_none());
    }

    #[test]
    fn g23_the_star_reflect_on_a_zero_delta_yields_nan_like_xna() {
        // Star exactly on the mouse (`< 70` admits 0): XNA Normalize is
        // `v * (1 / sqrt(x*x + y*y))` -> 0 * inf = NaN, and `NaN > 0` is false
        // so `:64880` does not flip it.
        let v = star_hit_reflect([50.0, 50.0], [50.0, 50.0], 1.0, true, true).unwrap();
        assert!(v[0].is_nan() && v[1].is_nan(), "XNA Normalize NaN: {v:?}");
    }
}
