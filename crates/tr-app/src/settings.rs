//! `Main.SaveSettings`: the options behind the settings screens.
//!
//! The original stores them in `config.json` (`Main.SaveSettings`, `Preferences`), so the
//! same file name and key names are used here; unknown keys are ignored and missing keys
//! keep their default, which makes a vanilla `config.json` readable.

use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Settings {
    /// `Language.ActiveCulture.Name` — the saved `GameCulture` name
    /// ("en-US", "ru-RU", …). Vanilla persists it under `"Language"`
    /// (`Put` `Main.cs:4099`, read back by `LoadSettings`'s
    /// `LanguageManager.SetLanguage(text)` `:4345`); the port applies it at
    /// startup (`lang::init`) and on the language-menu click.
    ///
    /// `LoadSettings` accepts the pre-1.4 **integer** form too:
    /// `int.TryParse(text)` routes through `LanguageManager.SetLanguage(int)`
    /// → `GameCulture.FromLegacyId` (`Main.cs:4336-4345`; ids 1..12,
    /// `GameCulture.cs:49-64`). [`Settings::parse`] maps such an id to the
    /// matching culture name, and an unknown id to `"en-US"`
    /// (`FromLegacyId`'s out-of-table fallback to `DefaultCulture`,
    /// `GameCulture.cs:40-46`).
    pub language: String,
    /// `Main.autoSave`.
    pub auto_save: bool,
    /// `Main.autoPause`.
    pub auto_pause: bool,
    /// `Main.graphics.IsFullScreen`, persisted as `"Fullscreen"` (`Put`
    /// `Main.cs:4111`) and read back into `Main.startFullscreen` (`Get`
    /// `:4292`) — the boot `Main.FullscreenStartup()` arm (`:66439-66447`).
    /// The static default is **false** (`Main.cs:2149`, a plain static bool).
    pub fullscreen: bool,
    /// `Main.screenMaximized`, persisted as `"WindowMaximized"` (`Put`
    /// `Main.cs:4112`, `Get` `:4293`). Static default **true**
    /// (`Main.cs:67004`); applied only when neither borderless nor fullscreen
    /// (`:4305-4309`).
    pub window_maximized: bool,
    /// `Main.screenBorderless`, persisted as `"WindowBorderless"` (`Put`
    /// `Main.cs:4113`, `Get` `:4294`, mirrored into
    /// `Main.PendingBorderlessState` at `:4296`). Static default **true**
    /// (`Main.cs:67005`): vanilla's first run is a borderless window covering
    /// the monitor (`SetDisplayModeAsBorderless`, `:52315-52338`).
    pub window_borderless: bool,
    /// `Main.graphics.PreferredBackBufferWidth`, persisted as `"DisplayWidth"`
    /// (`Put` `Main.cs:4115/4128`, `Get` `:4316-4318` into
    /// `Main.LastLoadedResolution`). The C# seeds the local from the live
    /// backbuffer before the `Get`, so a missing key keeps the window size; the
    /// port's boot window is 1600x900 (`app/loop.rs`).
    pub display_width: i32,
    /// `Main.graphics.PreferredBackBufferHeight` — `"DisplayHeight"` (`Put`
    /// `Main.cs:4129`, `Get` `:4317-4319`).
    pub display_height: i32,
    /// `Main.mapEnabled`.
    pub map_enabled: bool,
    /// `Main.HidePassword`. Vanilla persists it under `"HidePasswords"` — plural
    /// (`Put` `Main.cs:4144`, `Get` `:4422`); the port wrote the singular
    /// `"HidePassword"` before this parity pass, so `parse` reads **both**
    /// spellings (vanilla-last) while `to_json` writes only the vanilla name.
    pub hide_password: bool,
    /// `Main.SettingPlayWhenUnfocused`: default **false** — `static Main()`
    /// (`Main.cs:66512`), persisted under `"PlayWhenUnfocused"` (`Put`
    /// `Main.cs:4217`, `Get` `:4352`). The menuMode 11 row inverts it into the
    /// "Pause When Unfocused" label ("Off" when the flag is true).
    pub play_when_unfocused: bool,
    /// `Main.showItemText`, persisted under `"ShowItemText"` (`Put`
    /// `Main.cs:4135`, `Get` `:4409`) — the port's old key was `"PickupText"`.
    pub pickup_text: bool,
    /// `Main.invasionProgressMode`: 0 off, 1 timed, 2 on; default **2** (On) —
    /// `static Main()` (`Main.cs:67080`). Vanilla persists it under
    /// `"InvasionBarMode"` (`Put` `Main.cs:4096`, `Get` `:4332`) — the port's
    /// old key was `"InvasionProgressMode"`.
    pub event_progress: u8,
    /// `Main.placementPreview`.
    pub placement_preview: bool,
    /// `ItemSlot.Options.HighlightNewItems`.
    pub highlight_new_items: bool,
    /// `Main.MouseShowBuildingGrid`.
    pub tile_grid: bool,
    /// "Gamepad instructions shown" — the negation of
    /// `Main.GamepadDisableInstructionsDisplay` (`Main.cs:285`, default `false`),
    /// which is persisted under that key (`Put` `Main.cs:4151`, `Get` `:4427`);
    /// the port's old key was `"GamepadInstructions"`. `parse`/`to_json` invert
    /// at the boundary so the field stays "shown" (true prints `menu[242]` "On",
    /// `Main.cs:49935`), matching the row in `menu/pages.rs:333`.
    pub gamepad_instructions: bool,
    /// `Main.bgScroll` (`Main.cs:2429`, a plain static): the "Parallax" slider
    /// value, 0..=100 — the bar stores `(int)(value * 100f)` (`Main.cs:51642`)
    /// and the backdrop scrolls by `caveParallax = 1 - bgScroll / 500`
    /// (`Main.cs:50383`, `:51643`). Vanilla persists it under "BackgroundParallax"
    /// (`:4134`, read back at `:4407`). A fresh config still starts at 60, not 0:
    /// `static Main()` seeds `caveParallax = 0.88f` (`Main.cs:66809`), the
    /// `Get("Parallax", ref caveParallax)` finds no key so 0.88 survives, then
    /// `bgScroll = (int)((1f - 0.88f) * 500f)` = 60 and the trailing
    /// `Get("BackgroundParallax", ref bgScroll)` keeps it (`Main.cs:4405-4408`)
    /// — the screen shows "Parallax: 60" with the 0.88 backdrop factor.
    ///
    /// The pre-1.3 `"Parallax"` (float `caveParallax`) arm is a fallback:
    /// `LoadSettings` always derives `bgScroll` from it first and then lets
    /// `"BackgroundParallax"` overwrite (`Main.cs:4405-4408`). [`Settings::parse`]
    /// reproduces that order-independently by applying it only when the
    /// `"BackgroundParallax"` key did not parse.
    pub parallax_scroll: u8,
    /// `Main.FrameSkipMode`: 0 off, 1 on, 2 subtle (`FrameSkipMode.cs:3-8`);
    /// default **2** (Subtle) — `static Main()` (`Main.cs:67204`).
    pub frame_skip: u8,
    /// `Lighting.Mode` in the **port's internal** order (`LightMode.cs:3-9`'s
    /// mirror, `tr-core/src/lighting/params.rs:12-17`): 0 Color, 1 White,
    /// 2 Retro, 3 Trippy. The *persisted* value is the C# ordinal instead —
    /// `LightMode` in the original is `{White=0, Retro=1, Trippy=2, Color=3}`
    /// (`Terraria/Graphics/Light/LightMode.cs:3-9`), so `parse`/`to_json`
    /// translate in both directions and every in-memory reader sees this port
    /// order.
    pub light_mode: u8,
    /// `Main.qaStyle`: 0 auto, 1 high, 2 medium, 3 low. Vanilla persists it
    /// under `"GraphicsQuality"` (`Put` `Main.cs:4130`, `Get` `:4371`) — the
    /// port's old key was `"Quality"`.
    pub quality: u8,
    /// `Main.Setting_UseReducedMaxLiquids` (`Main.cs:1665`): default
    /// **false** (`static Main()`, `Main.cs:67008`). NOT a config.json key
    /// — the only vanilla writer is the `slowliquids=1` command-line
    /// argument (`Main.cs:5079-5083`), which [`Settings::apply_launch_args`]
    /// mirrors; `parse`/`to_json` never touch it. Consumers: the liquid
    /// `curMaxLiquid` 5000 cap (`Liquid.cs:98-101`, `Main.cs:17080-17083`/
    /// `:17108-17111`) + the `numLiquid > 2000` quickFall arm
    /// (`Liquid.cs:1057-1060`).
    pub reduced_max_liquids: bool,
    /// `Main.BackgroundEnabled`.
    pub background: bool,
    /// `ChildSafety.Disabled` (blood and gore), persisted under
    /// `"GoreVisualsAllowed"` (`Put` `Main.cs:4101`, `Get` `:4349`) — the port's
    /// old key was `"BloodAndGore"`.
    pub blood: bool,
    /// `Main.SettingsEnabled_MinersWobble`, persisted under the same name (`Put`
    /// `Main.cs:4153`, `Get` `:4540`) — the port's old key was
    /// `"MinersWobble"`.
    pub miners_wobble: bool,
    /// `Main.SettingsEnabled_TilesSwayInWind`, persisted under the same name
    /// (`Put` `Main.cs:4157`, `Get` `:4543`) — the port's old key was
    /// `"TilesSwayInWind"`.
    pub tiles_sway: bool,
    /// `Player.Settings.CraftFromNearbyChests` (`Player.cs:360`), defaulted
    /// true (`Player.cs:406`): the crafting pulls ingredients from the world
    /// chests in range.
    pub craft_from_nearby_chests: bool,
    /// `Player.Settings.StackToChestsPreferredMode` (`Player.cs:358`): the
    /// quick-stack button's mode — 0 QuickStackToNearbyChests (the default,
    /// `Player.cs:405`), 1 SmartStackToNearbyChests. The right-click arm cycles
    /// it (`CycleQuickStackMode`, `Player.cs:374-377`; `Main.cs:41854`).
    /// Persisted under `"StackToChestsPreferredMode"` (`Main.cs:4212/:4549`).
    pub stack_to_chests_mode: u8,
    /// `Main.GameZoomTarget` (`Zoom`): 1.0..=2.0, only changed in the settings UI.
    /// `LoadSettings` stores the persisted value **unclamped**
    /// (`Main.GameZoomTarget = configuration.Get("Zoom", 1f)`, `Main.cs:4483`);
    /// the 1..2 bound is applied where the value is used (the +/- keys,
    /// `:16801-16813`, and the draw matrix `:61999`). The port applies the same
    /// clamp when it copies the value into `App.zoom` (`app/loop.rs:381`,
    /// `app/mod.rs:5328`), so a hand-edited `Zoom` stays raw in `Settings`.
    pub zoom: f32,
    /// `Main._uiScaleWanted` (`Main.cs:251`), the persisted **wanted** UI scale
    /// — the value `Main.SaveSettings` writes under `"UIScale"`
    /// (`Put` `Main.cs:4201`, read back by `LoadSettings` `:4487`). The setter
    /// (`Main.UIScale`, `:2557-2573`) stores the raw `value` here and clamps only
    /// the *used* value to `UIScaleMax` (`:2566-2571`, `:2576-2583`), so the
    /// wanted and the applied scale can differ; [`Settings::applied_ui_scale`]
    /// is the used value. A 100 %-scaling desktop's `GetScaling()` is 1.0, which
    /// is the port's default (the vanilla's `newDefaultUIScale` pick at
    /// `:4257-4265` is version-gated and needs a live display — see
    /// docs/ANALYSIS.md).
    pub ui_scale: f32,
    /// `Main.musicVolume`: default **1f** — `static Main()` (`Main.cs:66857`).
    /// Persisted under `"VolumeMusic"` (`Put` `Main.cs:4107`, `Get` `:4357`) —
    /// the port's old key was `"MusicVolume"`.
    pub music_volume: f32,
    /// `Main.soundVolume`: default **1f** — `static Main()` (`Main.cs:66859`).
    /// Persisted under `"VolumeSound"` (`Put` `Main.cs:4105`, `Get` `:4355`) —
    /// the port's old key was `"SoundVolume"`.
    pub sound_volume: f32,
    /// `Main.ambientVolume`: default **1f** — `static Main()` (`Main.cs:66858`).
    /// Persisted under `"VolumeAmbient"` (`Put` `Main.cs:4106`, `Get` `:4356`) —
    /// the port's old key was `"AmbientVolume"`.
    pub ambient_volume: f32,
    /// `Main.MapScale`: saved as "MapScale" (`Main.cs:4202`), load-clamped
    /// [0.5, 1] (`:4494`), default 1 (`:67298`). P4 draws the reference 1.0
    /// only (the whole-UI P4 plan, Uncertainty 5 ruling).
    pub map_scale: f32,
    /// `MinimapFrameManager.cs:13-18`: the active minimap frame style key
    /// (`"Default"`, `"Golden"`, ...; unknown names fall back to index 0).
    pub minimap_frame: String,
    /// `Main.mouseColor` (`Main.cs:67199`, default `new Color(255, 50, 95)`):
    /// the cursor colour the menuMode 25 screen edits (`Main.cs:50324`).
    /// Vanilla persists R/G/B only (`:4164-4176`, `:4448-4460`), so the alpha
    /// byte stays 255.
    pub mouse_color: [u8; 4],
    /// `Main.MouseBorderColor` (`Main.cs:66514`, default
    /// `new Color(64, 64, 64, 64)`): the smart-cursor border colour the
    /// menuMode 252 screen edits (`Main.cs:50346`). Vanilla persists R/G/B/A
    /// (`:4179-4197`, `:4462-4478`).
    pub mouse_border_color: [u8; 4],
    /// `Main.cSmartCursorModeIsToggleAndNotHold` (`Main.cs:67178`, default
    /// true): the "Smart Cursor Mode" row of menuMode 1125
    /// (`Main.cs:50269-50277`).
    pub smart_cursor_toggle: bool,
    /// `Player.SmartCursorSettings.SmartAxeAfterPickaxe` (`Player.cs:334`, a
    /// plain static: default false): the "Smart Cursor Priority" row
    /// (`Main.cs:50278-50285`).
    pub smart_axe_first: bool,
    /// `Player.SmartCursorSettings.SmartBlocksEnabled` (`Player.cs:331`, a
    /// plain static: default false): the "Smart Block Placement" row
    /// (`Main.cs:50286-50293`).
    pub smart_blocks: bool,
    /// `DoorOpeningHelper.PreferenceSettings` (`DoorOpeningHelper.cs:216`,
    /// default `Disabled` = 0): the "Smart Doors" row of the in-game options
    /// (`IngameOptions.cs:644-657`). Persisted as `"DoorAutoOpeningMode"`
    /// (`Main.cs:4208`/`:4545`).
    pub smart_doors: u8,
    /// `Player.Settings.HoverControl` (`Player.cs:362`, default
    /// `ButtonControlMode.Hold` = 0 at `Player.cs:407`): the "Hover Controls"
    /// row (`IngameOptions.cs:659-675`). Persisted as `"HoverControlMode"`
    /// (`Main.cs:4209`/`:4546`).
    pub hover_control: u8,
    /// `Main.SettingsEnabled_AutoReuseAllItems` (`Main.cs:261`, default false):
    /// the "Autofire" row (`IngameOptions.cs:677-684`). Persisted as
    /// `"SettingsEnabled_AutoReuseAllItems"` (`Main.cs:4158`/`:4544`).
    pub auto_reuse_all: bool,
    /// `LockOnHelper.UseMode` (`LockOnHelper.cs:24`): 0 FocusTarget,
    /// 1 TargetClosest, 2 ThreeDS. Default **2**, not the enum's 0:
    /// `LoadSettings` runs the `"LockOnPriority"` chain on every boot
    /// (`Main.cs:4496-4505`), clamps to 0..=2 and remaps FocusTarget to
    /// ThreeDS, so a fresh config boots into ThreeDS.
    pub lock_on_priority: u8,
    /// `Main.UseStormEffects` (`Main.cs:429`, default true at `:66572`): the
    /// "Storm Effects" row of menuMode 2008 (`Main.cs:50113-50118`). Vanilla
    /// persists it under `"UseStormEffect"` — singular (`Put` `:4159`, `Get`
    /// `:4435`).
    pub use_storm_effects: bool,
    /// `Main.ForegroundSunlightEffects` (`Main.cs:433`, default true at
    /// `:66574`): the "Sunlight Effects" row (`Main.cs:50120-50125`). Vanilla
    /// key `"ForegroundSunlightEffects"` (`Put` `:4161`, `Get` `:4436`).
    pub foreground_sunlight: bool,
    /// `Main.UseHeatDistortion` (`Main.cs:431`, default true at `:66573`): the
    /// "Heat Distortion" row (`Main.cs:50127-50132`). Vanilla key
    /// `"UseHeatDistortion"` (`Put` `:4160`, `Get` `:4437`).
    pub use_heat_distortion: bool,
    /// `Main.WaveQuality` (`Main.cs:427`, default 3 at `:66571`): the "Waves
    /// Quality" row cycles `(q + 1) % 4` (`Main.cs:50144`); the label reads
    /// 1 Low, 2 Medium, 3 High, anything else Off (`Main.cs:50134-50143`).
    /// Vanilla key `"WaveQuality"` (`Put` `:4162`), load-clamped to 0..=3
    /// (`:4438-4445`).
    pub wave_quality: u8,
    /// `Main.UseScreenShake` (`Main.cs:435`, default true at `:66575`): the
    /// "Screen Shake" row (`Main.cs:50150-50155`). Vanilla key
    /// `"UseScreenShake"` (`Put` `:4218`, `Get` `:4552`).
    pub use_screen_shake: bool,
    /// `Main.FlashyEffectsWorld` (`Main.cs:437`, default true at `:66576`): the
    /// "Thunder Effects" row (`Main.cs:50157-50162`). Vanilla key
    /// `"FlashyEffectsWorld"` (`Put` `:4215`, `Get` `:4350`).
    pub flashy_effects_world: bool,
    /// `Main.ReversedUpDownArmorSetBonuses` (`Main.cs:273`, a plain static:
    /// default false): the "Activate Set Bonuses" row of menuMode 1127
    /// (`Main.cs:50647-50656`). Vanilla key `"ReverseUpDownForArmorSetBonuses"`
    /// (`Put` `:4145`, `Get` `:4424`).
    pub reversed_armor_bonuses: bool,
    /// `ItemSlot.Options.DisableLeftShiftTrashCan` (`ItemSlot.cs:28`, default
    /// true in the `static Options()` ctor `:36`): the menuMode 1127
    /// "Quick Trash" row's Left Control state (`Main.cs:50656-50687`). Vanilla
    /// key `"DisableLeftShiftTrashCan"` (`Put` `:4141`, `Get` `:4416`).
    pub disable_left_shift_trash: bool,
    /// `ItemSlot.Options.DisableQuickTrash` (`ItemSlot.cs:30`, default false at
    /// `:37`): the same row's Disabled state. Vanilla key
    /// `"DisableQuickTrash"` (`Put` `:4142`, `Get` `:4420`).
    pub quick_trash: bool,
    /// `PlayerResourceSetsManager._activeSetConfigKey`: the health/mana style
    /// of the menuMode 1112 "Health and Mana Style" row
    /// (`Main.cs:49948-49952`). Vanilla key `"PlayerResourcesSet"`
    /// (`Put` `PlayerResourceSetsManager.cs:37`, `Get` `:28` — default
    /// `"New"`); the port's default is `"Default"` because the port renders
    /// the Classic set, so the row must show "Classic" like the HUD does
    /// (the deviation is recorded for Task 7).
    ///
    /// `SetActive` resolves a key that is not one of the six registered sets
    /// to `_sets.Values.First()` (`PlayerResourceSetsManager.cs:67-83`, the
    /// dictionary is filled New-first at `:42-47`), and `SetActiveFrame` then
    /// rewrites `_activeSetConfigKey` to the resolved set (`:86-91`) — so an
    /// unknown key normalises to `"New"` on load and a later save writes the
    /// normalised value. [`Settings::parse`] reproduces that.
    pub resource_sets: String,
    /// `Main.DialoguePortraitPreference` (`Main.cs:2331`, a plain static:
    /// default 0 Detailed): the `DialoguePortraitDrawOption` of the menuMode
    /// 1112 "Portraits Style" row (`Main.cs:49954-49965`) — 0 Detailed,
    /// 1 CloseUp, 2 FullBodyRetro, 3 Disabled (`Main.cs:186-189`). Vanilla key
    /// `"PortraitPreference"` (`Put` `:4220`, `Get` `:4551`).
    pub portrait_preference: u8,
    /// `BigProgressBarSystem.ShowText` (`BigProgressBarSystem.cs:42`): the
    /// menuMode 1112 "Boss Health Bar Numbers" row (`Main.cs:49967-49971`).
    /// The default is **true** — the static constructor sets it
    /// (`BigProgressBarSystem.cs:259`), so the field's `false` never shows.
    /// Vanilla key `"ShowBossBarHealthText"` (`Put` `:231`, `Get` `:236`).
    /// Stored only: P4's boss bar draws the numbers unconditionally.
    pub boss_bar_text: bool,
    /// `Main.FlashyEffectsInterface` (`Main.cs:439`, default true in the
    /// static block `:66578`): the menuMode 1112 "Inventory Effects" row
    /// (`Main.cs:49973-49979`). Vanilla key `"FlashyEffectsInterface"`
    /// (`Put` `:4216`, `Get` `:4351`).
    pub flashy_effects_interface: bool,
    /// `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`Main.cs:269`, default
    /// **true** at `:66513`): the Interface page's "Hover Text Boxes" row
    /// (`IngameOptions.cs:832-840`). Vanilla key
    /// `"SettingsEnabled_OpaqueBoxBehindTooltips"` (`Put` `Main.cs:4155`,
    /// `Get` `:4542`). With it off the item tooltip draws its lines without
    /// the `DrawInvBG` box (`Main.cs:20398-20403`).
    pub opaque_tooltip_box: bool,
    /// `Player.Settings.ShowLoadoutShareHint` (`Player.cs:372`, static-ctor
    /// default **true** `:412`): the "Alt+click to share an item across
    /// loadouts" tooltip hint. `ToggleLoadoutShare`'s turn-ON arm calls
    /// `DisableLoadoutShareHint` (`ItemSlot.cs:886` → `Player.cs:394-401`),
    /// which clears it and re-saves the config. Persisted under
    /// `"ShowLoadoutShareHint"` (`Put` `Main.cs:4219`, `Get` `:4553`). The
    /// hint LINE itself (`Main.cs:21312-21316`) rides the tooltip lane.
    pub show_loadout_share_hint: bool,
    /// `Main.cUp`..`Main.cMount` (`Main.cs:67163-67176`): the 14 gameplay
    /// binds of the menuMode 27 list, in the **UI row order** the screen prints
    /// and `Main.setKey` writes back (`cUp, cDown, cLeft, cRight, ...`,
    /// `Main.cs:50505-50520`'s `array11`) — not the static seed's declaration
    /// order (`Main.cs:67163-67176` assigns `cUp, cLeft, cDown, cRight`); see
    /// [`crate::input_map`], whose `Action::ALL` carries this order.
    ///
    /// Vanilla keeps them as plain strings and reads them back from
    /// `config.json` under the `Key*` names (`Main.LoadSettings`,
    /// `Main.cs:4582-4595`), handing them to `PlayerInput.CurrentProfile`'s
    /// `KeyStatus` table (`:4602-4625`). The port writes the same names so a
    /// vanilla config round-trips. See [`crate::input_map`] for the lookups.
    pub keybinds: [String; crate::input_map::BIND_COUNT],
    /// `Main.cMapStyle`..`Main.cMapAlphaDown` (`Main.cs:67190-67195`): the 6
    /// map binds of the menuMode 272727 list (`:4596-4600`).
    pub map_binds: [String; crate::input_map::MAP_BIND_COUNT],
    /// `Main._lastLoadedPacks` / `SaveResourcePacks` (`Main.cs:6523-6536`):
    /// the `"ResourcePacks"` config array — one `{FileName, Enabled,
    /// SortingOrder}` entry per pack (`ResourcePackList.ToJson`,
    /// `IO/ResourcePackList.cs:47-53`). The selection menu's Back writes
    /// the live list here (`ApplyListChanges` + `Main.SaveSettings`,
    /// `UIResourcePackSelectionMenu.cs:476-488`). Kept as raw JSON: the
    /// line-based [`Settings::parse`] cannot walk an array, so [`load`]
    /// extracts it from the whole file and [`to_json`] writes it compact
    /// on one line (docs/ANALYSIS.md "The Workshop/ResourcePack screens").
    pub resource_packs: serde_json::Value,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "en-US".to_string(),
            auto_save: true,
            auto_pause: false,
            // The display statics: `Main.startFullscreen` is a plain bool
            // (default false, `Main.cs:2149`), `screenMaximized`/`screenBorderless`
            // are true (`Main.cs:67004-67005`); the pending resolution is the
            // live backbuffer at `LoadSettings` time — the port's boot window is
            // 1600x900 (`app/loop.rs`).
            fullscreen: false,
            window_maximized: true,
            window_borderless: true,
            display_width: 1600,
            display_height: 900,
            map_enabled: true,
            hide_password: false,
            // `Main.SettingPlayWhenUnfocused = false` (`Main.cs:66512`).
            play_when_unfocused: false,
            pickup_text: true,
            // `Main.invasionProgressMode = 2` (`Main.cs:67080`) — the
            // "Event Progress Bar: On" row of menuMode 1112.
            event_progress: 2,
            placement_preview: true,
            highlight_new_items: true,
            tile_grid: false,
            // `!Main.GamepadDisableInstructionsDisplay` — the C# field defaults
            // to `false` (`Main.cs:285`) and `:49935` prints `menu[242]` "On"
            // for it; the port stores the shown bit.
            gamepad_instructions: true,
            parallax_scroll: 60,
            // `Main.FrameSkipMode = FrameSkipMode.Subtle` (`Main.cs:67204`), i.e.
            // the enum's 2 (`Terraria/Enums/FrameSkipMode.cs:3-8`).
            frame_skip: 2,
            light_mode: 0,
            quality: 0,
            // `Main.Setting_UseReducedMaxLiquids = false` (`Main.cs:67008`).
            reduced_max_liquids: false,
            background: true,
            blood: true,
            miners_wobble: true,
            tiles_sway: true,
            craft_from_nearby_chests: true,
            stack_to_chests_mode: 0,
            zoom: 1.0,
            // `LoadSettings`' `Get("UIScale", GetScaling())` (`Main.cs:4487`) — a
            // 100 %-scaling desktop returns 1.0.
            ui_scale: 1.0,
            // `Main.musicVolume = 1f` (`Main.cs:66857`), `Main.ambientVolume =
            // 1f` (`:66858`), `Main.soundVolume = 1f` (`:66859`) — the
            // `static Main()` values, not the 0.75 the port used before.
            music_volume: 1.0,
            sound_volume: 1.0,
            ambient_volume: 1.0,
            map_scale: 1.0,
            minimap_frame: "Default".to_string(),
            mouse_color: [255, 50, 95, 255],      // Main.cs:67199
            mouse_border_color: [64, 64, 64, 64], // Main.cs:66514
            smart_cursor_toggle: true,            // Main.cs:67178
            smart_axe_first: false,               // Player.cs:334
            smart_blocks: false,                  // Player.cs:331
            smart_doors: 0,                       // DoorOpeningHelper.cs:216 (Disabled)
            hover_control: 0,                     // Player.cs:407 (Hold)
            auto_reuse_all: false,                // Main.cs:261
            lock_on_priority: 2,                  // Main.cs:4496-4505
            use_storm_effects: true,              // Main.cs:66572
            foreground_sunlight: true,            // Main.cs:66574
            use_heat_distortion: true,            // Main.cs:66573
            wave_quality: 3,                      // Main.cs:66571
            use_screen_shake: true,               // Main.cs:66575
            flashy_effects_world: true,           // Main.cs:66576
            reversed_armor_bonuses: false,        // Main.cs:273
            disable_left_shift_trash: true,       // ItemSlot.cs:36
            quick_trash: false,                   // ItemSlot.cs:37
            resource_sets: "Default".to_string(), // the deviation recorded for Task 7
            portrait_preference: 0,               // Main.cs:2331 (Detailed)
            boss_bar_text: true,                  // BigProgressBarSystem.cs:259
            flashy_effects_interface: true,       // Main.cs:66578
            opaque_tooltip_box: true,             // Main.cs:66513
            // `Player.Settings.ShowLoadoutShareHint = true` (static ctor,
            // `Player.cs:412`).
            show_loadout_share_hint: true,
            keybinds: crate::input_map::default_binds(),
            map_binds: crate::input_map::default_map_binds(),
            // `prefs.Get("ResourcePacks", new JArray())` (`Main.cs:6525`).
            resource_packs: serde_json::Value::Array(vec![]),
        }
    }
}

impl Settings {
    /// `Documents/My Games/Terrustaria/config.json` — the game root, not `Worlds/`,
    /// matching `Main.SaveSettings`' location in the original.
    pub fn path() -> Option<PathBuf> {
        tr_core::save::default_world_dir()
            .and_then(|d| d.parent().map(|root| root.join("config.json")))
    }

    /// `Main.UIScale`'s *used* value: the setter clamps the wanted value down to
    /// `UIScaleMax` and never below it (`Main.cs:2563-2572`). See
    /// [`ui_scale_max`].
    pub fn applied_ui_scale(&self, real_screen_w: f32, real_screen_h: f32) -> f32 {
        self.ui_scale
            .min(ui_scale_max(real_screen_w, real_screen_h))
    }

    /// The vanilla launch-argument arms this port consumes
    /// (`Main.cs:5079-5083`): `slowliquids=1` raises
    /// `Setting_UseReducedMaxLiquids`. The C# matches the prefix
    /// case-insensitively and the value against the exact string `"1"`;
    /// any other argument is ignored here (the other launch arms —
    /// `secure=`/`upnp=`/`npcstream=` — are netplay/out-of-scope).
    pub fn apply_launch_args(&mut self, args: &[String]) {
        for arg in args {
            let lower = arg.to_lowercase();
            if let Some(value) = lower.strip_prefix("slowliquids=") {
                if value == "1" {
                    self.reduced_max_liquids = true;
                }
            }
        }
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let mut me = Self::parse(&text);
        // `LoadResourcePacks` (`Main.cs:6523-6526`): `prefs.Get("ResourcePacks",
        // new JArray())`. The line-based [`Self::parse`] cannot walk a JSON
        // array, so the whole-file parse extracts it here; a malformed file or
        // a non-array value keeps the empty default (the `Get` fallback).
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(packs) = v.get("ResourcePacks") {
                if packs.is_array() {
                    me.resource_packs = packs.clone();
                }
            }
        }
        me
    }

    /// Reads the `config.json` subset this port stores. Unknown keys are ignored and
    /// missing keys keep their default.
    ///
    /// Two spellings are accepted for the eleven keys this port renamed during the
    /// parity pass (`HidePassword`→`HidePasswords` `Main.cs:4144` plus the ten
    /// `SaveSettings` renames `:4096-4157`): the vanilla name comes first and the
    /// port's pre-parity name second, so a file carrying both spellings still
    /// resolves the vanilla line (the parser's "last line wins"). None of the
    /// eleven legacy spellings exists in the decompiled source (grep-verified),
    /// so the alias set is purely the restore path for the port's own configs.
    ///
    /// Boolean tokens follow `Preferences.Get<bool>`
    /// (`Terraria/IO/Preferences.cs:171-192`): a JSON `true`/`false` is taken
    /// as-is, a number is `!= 0`, a `"true"`/`"True"` string converts through
    /// `Convert.ToBoolean`, and a `null`/unconvertible token keeps the field's
    /// current value (the C# `try`/`catch` default arm). Each arm passes the
    /// field itself as that default, so a dirty file cannot reset a
    /// `true`-defaulting option (`craft_from_nearby_chests`, `blood`, …).
    pub fn parse(text: &str) -> Self {
        let mut me = Self::default();
        // `LoadSettings` reads `LastLaunchedVersion` first (`Main.cs:4282`) and
        // gates several legacy reads on it; `<= 162` enables the pre-1.3
        // colour/`ThickMouseEdges` block (`:4566-4578`).
        let mut last_launched_version = 0i32;
        let mut legacy_thick_mouse = false;
        let mut legacy_packed_color: Option<u32> = None;
        let mut legacy_mouse_rgb: [Option<u8>; 3] = [None, None, None];
        let mut legacy_parallax: Option<f32> = None;
        let mut background_parallax_seen = false;
        let mut frame_skip_mode_seen = false;
        // The one-line dict arms (`"MouseColor": {"R": …}`) and the
        // Json.NET-indented multi-line form both have to read: `Preferences`
        // saves with `Formatting.Indented` (`IO/Preferences.cs:49-52`), so a
        // real vanilla `config.json` puts each colour channel on its own line.
        // `Some(border)` means we are inside `MouseColor` (false) or
        // `MouseBorderColor` (true).
        let mut color_dict: Option<bool> = None;
        for line in text.lines() {
            let line = line.trim().trim_end_matches(',');
            let Some((key, value)) = line.split_once(':') else {
                if color_dict.is_some() && line.starts_with('}') {
                    color_dict = None;
                }
                continue;
            };
            let key = key.trim().trim_matches('"');
            let value = value.trim();
            if let Some(border) = color_dict {
                let v = value.trim_end_matches(',').trim();
                if let Some(slot) = match key {
                    "R" => Some(0usize),
                    "G" => Some(1),
                    "B" => Some(2),
                    "A" => Some(3),
                    _ => None,
                } {
                    if let Ok(byte) = v.parse::<u8>() {
                        if border {
                            me.mouse_border_color[slot] = byte;
                        } else if slot < 3 {
                            me.mouse_color[slot] = byte;
                        }
                    }
                }
                if value.ends_with('}') {
                    color_dict = None;
                }
                continue;
            }
            match key {
                "AutoSave" => me.auto_save = pref_bool(value, me.auto_save),
                "AutoPause" => me.auto_pause = pref_bool(value, me.auto_pause),
                // `Main.cs:4111-4129` (`SaveSettings`) / `:4292-4319`
                // (`LoadSettings`): the display block is three bools + two ints.
                // The ints are `Preferences.Get`'s `Convert.ChangeType` parse; a
                // malformed token keeps the default (the `Get` failure arm).
                "Fullscreen" => me.fullscreen = pref_bool(value, me.fullscreen),
                "WindowMaximized" => me.window_maximized = pref_bool(value, me.window_maximized),
                "WindowBorderless" => me.window_borderless = pref_bool(value, me.window_borderless),
                "DisplayWidth" => {
                    if let Ok(v) = value.trim_matches(',').parse::<i32>() {
                        me.display_width = v;
                    }
                }
                "DisplayHeight" => {
                    if let Ok(v) = value.trim_matches(',').parse::<i32>() {
                        me.display_height = v;
                    }
                }
                // `configuration.Put("Language", Language.ActiveCulture.Name)`
                // (`Main.cs:4099`) writes a quoted string, but `LoadSettings`
                // also accepts the legacy integer id (`:4336-4345`):
                // `int.TryParse(text)` → `SetLanguage(int)` →
                // `GameCulture.FromLegacyId`. An id outside the 1..12 table
                // (and an id below 1, which `FromLegacyId` clamps to 1) resolves
                // to English (`GameCulture.cs:32-46`).
                "Language" => {
                    let v = value.trim();
                    let bare = v
                        .strip_prefix('"')
                        .and_then(|rest| rest.split_once('"').map(|(s, _)| s))
                        .unwrap_or(v);
                    me.language = match bare.parse::<i32>() {
                        Ok(id) => legacy_language_name(id).to_string(),
                        Err(_) => bare.to_string(),
                    };
                }
                // `LoadSettings` reads this before anything else (`Main.cs:4282`)
                // and treats `currentValue < 219` as a pre-1.4 file; the port
                // only needs it for the pre-1.3 legacy arms below, but stores
                // the same value the C# `Put` writes (`:4136`, 326).
                "LastLaunchedVersion" => {
                    if let Ok(v) = value.parse::<i32>() {
                        last_launched_version = v;
                    }
                }
                "MapEnabled" => me.map_enabled = pref_bool(value, me.map_enabled),
                // `configuration.Put("HidePasswords", Main.HidePassword)`
                // (`Main.cs:4144`) and `Get` `:4422`. The port wrote the
                // singular `"HidePassword"` before this pass, so both spellings
                // are read and the vanilla name comes last: a file carrying
                // both still resolves vanilla (the file's "last line wins").
                "HidePassword" => me.hide_password = pref_bool(value, me.hide_password),
                "HidePasswords" => me.hide_password = pref_bool(value, me.hide_password),
                // `configuration.Put("PlayWhenUnfocused",
                // Main.SettingPlayWhenUnfocused)` (`Main.cs:4217`, read back at
                // `:4352`). The port's old `"SettingPlayWhenUnfocused"` was its
                // own invention and stays as the alias, with the port's name
                // first so the vanilla spelling wins a file carrying both
                // (the parser's "last line wins").
                "SettingPlayWhenUnfocused" => {
                    me.play_when_unfocused = pref_bool(value, me.play_when_unfocused)
                }
                "PlayWhenUnfocused" => {
                    me.play_when_unfocused = pref_bool(value, me.play_when_unfocused)
                }
                // `configuration.Put("ShowItemText", Main.showItemText)`
                // (`Main.cs:4135`), read back at `:4409`; the port's old key
                // `"PickupText"` was its own invention (vanilla has no such key).
                "ShowItemText" => me.pickup_text = pref_bool(value, me.pickup_text),
                "PickupText" => me.pickup_text = pref_bool(value, me.pickup_text),
                // `configuration.Put("InvasionBarMode", Main.invasionProgressMode)`
                // (`Main.cs:4096`), read back at `:4332`; the port's old key was
                // `"InvasionProgressMode"`. `LoadSettings` reads the int
                // unchecked (no clamp), so `3..=255` is kept as stored — only
                // `Preferences.Get`'s own parse failure keeps the default.
                "InvasionBarMode" => me.event_progress = value.parse().unwrap_or(me.event_progress),
                "InvasionProgressMode" => {
                    me.event_progress = value.parse().unwrap_or(me.event_progress)
                }
                "PlacementPreview" => me.placement_preview = pref_bool(value, me.placement_preview),
                "HighlightNewItems" => {
                    me.highlight_new_items = pref_bool(value, me.highlight_new_items)
                }
                "MouseShowBuildingGrid" => me.tile_grid = pref_bool(value, me.tile_grid),
                // `configuration.Put("GamepadDisableInstructionsDisplay",
                // Main.GamepadDisableInstructionsDisplay)` (`Main.cs:4151`),
                // read back at `:4427`. The stored flag is "disable" while this
                // field is "shown" (true prints `menu[242]` "On", `:49935`), so
                // the vanilla key inverts at the boundary. The port's old key
                // `"GamepadInstructions"` appears nowhere in the original —
                // like every other legacy spelling paired here, it was the
                // port's own invention — and it already meant "shown", so it
                // keeps the direct read.
                "GamepadDisableInstructionsDisplay" => {
                    me.gamepad_instructions = !pref_bool(value, !me.gamepad_instructions)
                }
                "GamepadInstructions" => {
                    me.gamepad_instructions = pref_bool(value, me.gamepad_instructions)
                }
                // `configuration.Get("BackgroundParallax", ref Main.bgScroll)`
                // (`Main.cs:4407`); the slider only writes 0..=100 (`:51642`),
                // but `LoadSettings` reads the int unchecked — a hand-edited
                // 101..=255 stays as stored (a port default of 60 otherwise).
                "BackgroundParallax" => {
                    if let Ok(v) = value.parse::<u8>() {
                        me.parallax_scroll = v;
                        background_parallax_seen = true;
                    }
                }
                // The pre-1.3 float (`Main.cs:4405-4408`): the C# derives
                // `bgScroll = (int)((1f - caveParallax) * 500f)` and then lets a
                // `"BackgroundParallax"` key overwrite it, regardless of file
                // order. Applied after the walk (`legacy_parallax`).
                "Parallax" => {
                    legacy_parallax = value.parse::<f32>().ok();
                }
                // `FrameSkipMode` is the one load value the C# **does** clamp:
                // `if (< 0) 0; if (> 2) 2` (`Main.cs:4387-4397`), after reading
                // the enum default as its starting value. So a stored `-1`
                // becomes Off (0), not the port default Subtle (2).
                "FrameSkipMode" => {
                    let v = value
                        .parse::<i32>()
                        .unwrap_or(i32::from(me.frame_skip))
                        .clamp(0, 2);
                    me.frame_skip = v as u8;
                    frame_skip_mode_seen = true;
                }
                // The pre-1.3 bool (`Main.cs:4374-4386`): a key present at all
                // wins over the default; `false` = Subtle (2), `true` = On (1).
                // The C# applies it *before* `"FrameSkipMode"`, so a file that
                // carries both resolves through the mode key regardless of
                // order (`frame_skip_mode_seen`).
                "FrameSkip" => {
                    if !frame_skip_mode_seen {
                        me.frame_skip = if pref_bool(value, false) { 1 } else { 2 };
                    }
                }
                // `LoadSettings` casts the stored int to the enum unchecked —
                // `Lighting.Mode = (LightMode)currentValue6` (`Main.cs:4403`),
                // which would make a 9 an undefined mode. The port instead
                // falls back to the default for anything outside the four C#
                // members; a deliberate robustness deviation, recorded here
                // (`LightMode.cs:3-9`).
                "LightingMode" => {
                    if let Some(v) = value.parse::<u8>().ok().and_then(light_mode_from_vanilla) {
                        me.light_mode = v;
                    }
                }
                // `configuration.Put("GraphicsQuality", Main.qaStyle)`
                // (`Main.cs:4130`), read back at `:4371`; the port's old key was
                // `"Quality"`.
                "GraphicsQuality" => me.quality = value.parse().unwrap_or(me.quality),
                "Quality" => me.quality = value.parse().unwrap_or(me.quality),
                "BackgroundEnabled" => me.background = pref_bool(value, me.background),
                // `configuration.Put("GoreVisualsAllowed", ChildSafety.Disabled)`
                // (`Main.cs:4101`), read back at `:4349`; the port's old key was
                // `"BloodAndGore"`.
                "GoreVisualsAllowed" => me.blood = pref_bool(value, me.blood),
                "BloodAndGore" => me.blood = pref_bool(value, me.blood),
                // `configuration.Put("SettingsEnabled_MinersWobble",
                // Main.SettingsEnabled_MinersWobble)` (`Main.cs:4153`), read back
                // at `:4540`; the port's old key was `"MinersWobble"`.
                "SettingsEnabled_MinersWobble" => {
                    me.miners_wobble = pref_bool(value, me.miners_wobble)
                }
                "MinersWobble" => me.miners_wobble = pref_bool(value, me.miners_wobble),
                // `configuration.Put("SettingsEnabled_TilesSwayInWind",
                // Main.SettingsEnabled_TilesSwayInWind)` (`Main.cs:4157`), read
                // back at `:4543`; the port's old key was `"TilesSwayInWind"`.
                "SettingsEnabled_TilesSwayInWind" => {
                    me.tiles_sway = pref_bool(value, me.tiles_sway)
                }
                "TilesSwayInWind" => me.tiles_sway = pref_bool(value, me.tiles_sway),
                // `LoadSettings` stores the persisted zoom unclamped
                // (`Main.cs:4483`); the 1..2 range is applied by the +/- keys
                // (`:16801-16813`) and the draw matrix (`:61999`). The port
                // clamps at its use site (`app/loop.rs:381`).
                "Zoom" => me.zoom = value.parse::<f32>().unwrap_or(me.zoom),
                // `configuration.Put("UIScale", Main._uiScaleWanted)`
                // (`Main.cs:4201`), read back by `Main.UIScale =
                // configuration.Get("UIScale", GetScaling())` (`:4487`). The
                // stored value is the **wanted** scale (the setter clamps only
                // the used value, `:2563-2572`), so it is not clamped here.
                "UIScale" => me.ui_scale = value.parse().unwrap_or(me.ui_scale),
                // The audio trio: `configuration.Put("VolumeSound", ...)`,
                // `"VolumeAmbient"` / `"VolumeMusic"` (`Main.cs:4105-4107`), read
                // back at `:4355-4357`; the port's old keys were
                // `"SoundVolume"`, `"AmbientVolume"`, `"MusicVolume"` (note the
                // swapped order of the noun and "Volume").
                "VolumeSound" => me.sound_volume = value.parse().unwrap_or(me.sound_volume),
                "SoundVolume" => me.sound_volume = value.parse().unwrap_or(me.sound_volume),
                "VolumeAmbient" => me.ambient_volume = value.parse().unwrap_or(me.ambient_volume),
                "AmbientVolume" => me.ambient_volume = value.parse().unwrap_or(me.ambient_volume),
                "VolumeMusic" => me.music_volume = value.parse().unwrap_or(me.music_volume),
                "MusicVolume" => me.music_volume = value.parse().unwrap_or(me.music_volume),
                "MapScale" => me.map_scale = value.parse::<f32>().unwrap_or(1.0).clamp(0.5, 1.0),
                "MinimapFrame" => {
                    // `Preferences.Put` writes `"MinimapFrame": "Default"`
                    // (`MinimapFrameManager.cs:18`); the string runs between
                    // the quotes.
                    let v = value.trim();
                    me.minimap_frame = v
                        .strip_prefix('"')
                        .and_then(|rest| rest.split_once('"').map(|(s, _)| s))
                        .unwrap_or(v)
                        .to_string();
                }
                // `configuration.Put("MouseColor", ...)` (`Main.cs:4164-4176`)
                // is an R/G/B dict; `LoadSettings` reads the entries
                // individually and leaves the alpha alone (`:4448-4460`). A
                // `Preferences`-saved file is Json.NET-indented, so `value` may
                // be just `{` and the channels arrive on the following lines
                // (`color_dict` above).
                "MouseColor" => {
                    if value == "{" {
                        color_dict = Some(false);
                    } else {
                        if let Some(v) = dict_byte(value, "R") {
                            me.mouse_color[0] = v;
                        }
                        if let Some(v) = dict_byte(value, "G") {
                            me.mouse_color[1] = v;
                        }
                        if let Some(v) = dict_byte(value, "B") {
                            me.mouse_color[2] = v;
                        }
                    }
                }
                // The `"MouseBorderColor"` twin, with an `A` byte
                // (`Main.cs:4179-4197`, `:4462-4478`).
                "MouseBorderColor" => {
                    if value == "{" {
                        color_dict = Some(true);
                    } else {
                        if let Some(v) = dict_byte(value, "R") {
                            me.mouse_border_color[0] = v;
                        }
                        if let Some(v) = dict_byte(value, "G") {
                            me.mouse_border_color[1] = v;
                        }
                        if let Some(v) = dict_byte(value, "B") {
                            me.mouse_border_color[2] = v;
                        }
                        if let Some(v) = dict_byte(value, "A") {
                            me.mouse_border_color[3] = v;
                        }
                    }
                }
                // The pre-1.3 `ThickMouseEdges` block (`Main.cs:4566-4578`):
                // only read for a file at version <= 162. `PackedValue` is the
                // XNA RGBA layout (R in the low byte) and the later
                // `MouseColorR/G/B` entries override the *cursor* colour, not
                // the border colour. Stored here and applied after the walk so
                // the version gate is independent of key order.
                "ThickMouseEdges" => legacy_thick_mouse = pref_bool(value, false),
                "ThickMouseEdgesPackedColor" => {
                    if let Ok(v) = value.parse::<u32>() {
                        legacy_packed_color = Some(v);
                    }
                }
                "MouseColorR" => {
                    if let Ok(v) = value.parse::<u8>() {
                        legacy_mouse_rgb[0] = Some(v);
                    }
                }
                "MouseColorG" => {
                    if let Ok(v) = value.parse::<u8>() {
                        legacy_mouse_rgb[1] = Some(v);
                    }
                }
                "MouseColorB" => {
                    if let Ok(v) = value.parse::<u8>() {
                        legacy_mouse_rgb[2] = Some(v);
                    }
                }
                // `configuration.Put("SmartCursorToggle", ...)` (`Main.cs:4094`,
                // read back at `:4330`).
                "SmartCursorToggle" => {
                    me.smart_cursor_toggle = pref_bool(value, me.smart_cursor_toggle)
                }
                // The menuMode 2008 effect toggles, in `Main.SaveSettings`'s
                // `Put` order. `configuration.Put("UseStormEffect",
                // Main.UseStormEffects)` — singular (`Main.cs:4159`), read back
                // at `:4435`.
                "UseStormEffect" => me.use_storm_effects = pref_bool(value, me.use_storm_effects),
                // `configuration.Put("UseHeatDistortion", ...)` (`Main.cs:4160`,
                // read back at `:4437`).
                "UseHeatDistortion" => {
                    me.use_heat_distortion = pref_bool(value, me.use_heat_distortion)
                }
                // `configuration.Put("ForegroundSunlightEffects", ...)`
                // (`Main.cs:4161`, read back at `:4436`).
                "ForegroundSunlightEffects" => {
                    me.foreground_sunlight = pref_bool(value, me.foreground_sunlight)
                }
                // `configuration.Put("WaveQuality", ...)` (`Main.cs:4162`);
                // `LoadSettings` clamps the stored value to 0..=3 — values
                // above 3 to 3, negatives to 0 (`:4438-4445`).
                "WaveQuality" => {
                    if let Ok(v) = value.parse::<i32>() {
                        me.wave_quality = v.clamp(0, 3) as u8;
                    }
                }
                // `configuration.Put("FlashyEffectsWorld", ...)`
                // (`Main.cs:4215`, read back at `:4350`).
                "FlashyEffectsWorld" => {
                    me.flashy_effects_world = pref_bool(value, me.flashy_effects_world)
                }
                // `configuration.Put("UseScreenShake", ...)` (`Main.cs:4218`,
                // read back at `:4552`).
                "UseScreenShake" => me.use_screen_shake = pref_bool(value, me.use_screen_shake),
                // `configuration.Put("UseSmartAxeAfterSmartPickaxe",
                // Player.SmartCursorSettings.SmartAxeAfterPickaxe)`
                // (`Main.cs:4139`, read back at `:4412`).
                "UseSmartAxeAfterSmartPickaxe" => {
                    me.smart_axe_first = pref_bool(value, me.smart_axe_first)
                }
                // `configuration.Put("UseSmartCursorForCommonBlocks",
                // Player.SmartCursorSettings.SmartBlocksEnabled)`
                // (`Main.cs:4138`, read back at `:4411`).
                "UseSmartCursorForCommonBlocks" => {
                    me.smart_blocks = pref_bool(value, me.smart_blocks)
                }
                // `configuration.Put("DoorAutoOpeningMode",
                // DoorOpeningHelper.PreferenceSettings)` (`Main.cs:4208`, read
                // back at `:4545`); the enum is Disabled/GamepadOnly/Everything.
                // `LoadSettings` casts the int unchecked, so an out-of-range
                // value is kept (the enum arm's `_`/default decides on use).
                "DoorAutoOpeningMode" => {
                    if let Ok(v) = value.parse::<u8>() {
                        me.smart_doors = v;
                    }
                }
                // `configuration.Put("HoverControlMode",
                // Player.Settings.HoverControl)` (`Main.cs:4209`/`:4546`).
                "HoverControlMode" => {
                    if let Ok(v) = value.parse::<u8>() {
                        me.hover_control = v;
                    }
                }
                // `configuration.Put("SettingsEnabled_AutoReuseAllItems",
                // Main.SettingsEnabled_AutoReuseAllItems)` (`Main.cs:4158`).
                "SettingsEnabled_AutoReuseAllItems" => {
                    me.auto_reuse_all = pref_bool(value, me.auto_reuse_all)
                }
                // `configuration.Put("CraftFromNearbyChests",
                // Player.Settings.CraftFromNearbyChests)` (`Main.cs:4213`), the
                // `Player.Settings` control pair read back through the same
                // group; the port wrote no key for it before.
                "CraftFromNearbyChests" => {
                    me.craft_from_nearby_chests = pref_bool(value, me.craft_from_nearby_chests)
                }
                // `configuration.Get("StackToChestsPreferredMode", ...)`
                // (`Main.cs:4549`): the quick-stack mode byte, read unchecked
                // (only the `== 1` smart arm is meaningful).
                "StackToChestsPreferredMode" => {
                    if let Ok(v) = value.parse::<u8>() {
                        me.stack_to_chests_mode = v;
                    }
                }
                // `configuration.Get("LockOnPriority", ...)` (`Main.cs:4496-4505`):
                // the stored value clamps to 0..=2 and FocusTarget (0) reloads
                // as ThreeDS (2), so 0 never survives a boot.
                "LockOnPriority" => {
                    if let Ok(v) = value.parse::<u8>() {
                        me.lock_on_priority = match v.min(2) {
                            0 => 2,
                            other => other,
                        };
                    }
                }
                // `configuration.Put("ReverseUpDownForArmorSetBonuses",
                // Main.ReversedUpDownArmorSetBonuses)` (`Main.cs:4145`, read
                // back at `:4424`).
                "ReverseUpDownForArmorSetBonuses" => {
                    me.reversed_armor_bonuses = pref_bool(value, me.reversed_armor_bonuses)
                }
                // `configuration.Put("DisableLeftShiftTrashCan",
                // ItemSlot.Options.DisableLeftShiftTrashCan)` (`Main.cs:4141`,
                // read back at `:4416`) and the `"DisableQuickTrash"` twin
                // (`:4142`, `:4420`).
                "DisableLeftShiftTrashCan" => {
                    me.disable_left_shift_trash = pref_bool(value, me.disable_left_shift_trash)
                }
                "DisableQuickTrash" => me.quick_trash = pref_bool(value, me.quick_trash),
                // `PlayerResourceSetsManager.Configuration_OnSave` writes
                // `"PlayerResourcesSet"` (`PlayerResourceSetsManager.cs:37`);
                // `Configuration_OnLoad` defaults the missing key to `"New"`
                // (`:28`) and then `SetActive`/`SetActiveFrame` resolve and
                // re-store the active key (`:57-91`). An unknown name therefore
                // normalises to the first set (`"New"`) on load, and a later
                // save writes the normalised value.
                "PlayerResourcesSet" => {
                    // `"PlayerResourcesSet": "Default"` — the string runs
                    // between the quotes. An unknown key resolves to the first
                    // registered set (`SetActive`, `PlayerResourceSetsManager.cs:67-83`)
                    // and that resolved key is what a later save writes
                    // (`SetActiveFrame`, `:86-91`); `_sets` is filled New-first
                    // (`:42-47`), so the fallback is `"New"`.
                    let v = value.trim();
                    let bare = v
                        .strip_prefix('"')
                        .and_then(|rest| rest.split_once('"').map(|(s, _)| s))
                        .unwrap_or(v);
                    me.resource_sets = if crate::menu::RESOURCE_SET_KEYS.contains(&bare) {
                        bare.to_string()
                    } else {
                        crate::menu::RESOURCE_SET_KEYS[0].to_string()
                    };
                }
                // `configuration.Put("PortraitPreference",
                // Main.DialoguePortraitPreference)` (`Main.cs:4220`, read back
                // at `:4551`). `LoadSettings` reads the int unchecked; the
                // draw's switch `_` arm renders anything above 3 as Detailed
                // (`IngameOptions.cs:808-814`), so `4..=255` must be kept.
                "PortraitPreference" => {
                    me.portrait_preference = value.parse().unwrap_or(me.portrait_preference)
                }
                // `BigProgressBarSystem.Configuration_Save` writes
                // `"ShowBossBarHealthText"` (`BigProgressBarSystem.cs:231`),
                // read back at `:236` — a missing key keeps the static-ctor
                // `true` (`:259`).
                "ShowBossBarHealthText" => me.boss_bar_text = pref_bool(value, me.boss_bar_text),
                // `configuration.Put("FlashyEffectsInterface",
                // Main.FlashyEffectsInterface)` (`Main.cs:4216`, read back at
                // `:4351`).
                "FlashyEffectsInterface" => {
                    me.flashy_effects_interface = pref_bool(value, me.flashy_effects_interface)
                }
                // `configuration.Put("SettingsEnabled_OpaqueBoxBehindTooltips",
                // ...)` (`Main.cs:4155`, read back at `:4542`).
                "SettingsEnabled_OpaqueBoxBehindTooltips" => {
                    me.opaque_tooltip_box = pref_bool(value, me.opaque_tooltip_box)
                }
                // `configuration.Get("ShowLoadoutShareHint", ref
                // Player.Settings.ShowLoadoutShareHint)` (`Main.cs:4553`);
                // the static-ctor default true (`Player.cs:412`) survives a
                // missing key.
                "ShowLoadoutShareHint" => {
                    me.show_loadout_share_hint = pref_bool(value, me.show_loadout_share_hint)
                }
                // The 14 gameplay binds (`Main.cs:4582-4595`) and the 6 map
                // binds (`:4596-4600`). A name the reader does not know keeps
                // the row's default, like the vanilla `Get` leaving the field
                // untouched when the key is absent.
                "KeyUp" | "KeyLeft" | "KeyDown" | "KeyRight" | "KeyJump" | "KeyThrowItem"
                | "KeyQuickHeal" | "KeyQuickMana" | "KeyQuickBuff" | "KeyUseHook"
                | "KeyAutoSelect" | "KeyInventory" | "KeySmartCursor" | "KeyMount" => {
                    me.set_keybind(key, json_bare_string(value))
                }
                "KeyMapStyle" | "KeyFullscreenMap" | "KeyMapZoomIn" | "KeyMapZoomOut"
                | "KeyMapAlphaUp" | "KeyMapAlphaDown" => {
                    me.set_map_bind(key, json_bare_string(value))
                }
                _ => {}
            }
        }
        // The pre-1.3 migrations whose ordering matters; `LoadSettings`
        // (`Main.cs:4405-4408`, `:4566-4578`) applies them after the reads.
        if !background_parallax_seen {
            if let Some(cave_parallax) = legacy_parallax {
                // `Main.bgScroll = (int)((1f - caveParallax) * 500f)`; the C#
                // field is an int, the port stores a u8, so saturate rather
                // than let Rust's `as` wrap an out-of-range legacy value.
                let scroll = ((1.0 - cave_parallax) * 500.0) as i32;
                me.parallax_scroll = scroll.clamp(0, 255) as u8;
            }
        }
        if last_launched_version <= 162 && legacy_thick_mouse {
            if let Some(packed) = legacy_packed_color {
                // XNA `Color.PackedValue`: R is the low byte, A the high byte.
                me.mouse_border_color = [
                    packed as u8,
                    (packed >> 8) as u8,
                    (packed >> 16) as u8,
                    (packed >> 24) as u8,
                ];
            }
            for (slot, value) in legacy_mouse_rgb.iter().enumerate() {
                if let Some(v) = value {
                    me.mouse_color[slot] = *v;
                }
            }
        }
        me
    }

    /// `Main.SaveSettings`: written to `config.json` next to the worlds.
    ///
    /// The key names are the **vanilla** `SaveSettings` `Put` names
    /// (`Main.cs:4089-4231`) so a vanilla `config.json` round-trips; the port's
    /// own pre-parity names are only accepted as aliases by [`Self::parse`].
    /// The order stays as written here (this port's long-standing Put order,
    /// with `LastLaunchedVersion`/`ResetDefaultUIScale` placed where the C#
    /// writes them). `LastLaunchedVersion` is what makes a vanilla install
    /// treat this file as current instead of pre-219: `LoadSettings` skips the
    /// display/volume/quality/zoom/UIScale reads when it is below 219
    /// (`Main.cs:4282-4295`, `:4369-4373`, `:4481-4488`).
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_json())
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"ResetDefaultUIScale\": false,\n  \"AutoSave\": {},\n  \"AutoPause\": {},\n  \"Language\": \"{}\",\n  \
             \"Fullscreen\": {},\n  \"WindowMaximized\": {},\n  \
             \"WindowBorderless\": {},\n  \"DisplayWidth\": {},\n  \"DisplayHeight\": {},\n  \
             \"MapEnabled\": {},\n  \
             \"HidePasswords\": {},\n  \"PlayWhenUnfocused\": {},\n  \"ShowItemText\": {},\n  \
             \"LastLaunchedVersion\": 326,\n  \"InvasionBarMode\": {},\n  \"PlacementPreview\": {},\n  \
             \"HighlightNewItems\": {},\n  \"MouseShowBuildingGrid\": {},\n  \
             \"GamepadDisableInstructionsDisplay\": {},\n  \"BackgroundParallax\": {},\n  \
             \"FrameSkipMode\": {},\n  \
             \"LightingMode\": {},\n  \"GraphicsQuality\": {},\n  \"BackgroundEnabled\": {},\n  \
             \"GoreVisualsAllowed\": {},\n  \"SettingsEnabled_MinersWobble\": {},\n  \
             \"SettingsEnabled_TilesSwayInWind\": {},\n  \
             \"UseStormEffect\": {},\n  \"UseHeatDistortion\": {},\n  \
             \"ForegroundSunlightEffects\": {},\n  \"WaveQuality\": {},\n  \
             \"FlashyEffectsWorld\": {},\n  \"UseScreenShake\": {},\n  \
             \"Zoom\": {:.3},\n  \"UIScale\": {:.3},\n  \"VolumeMusic\": {:.3},\n  \"VolumeSound\": {:.3},\n  \
             \"VolumeAmbient\": {:.3},\n  \"MapScale\": {:.3},\n  \
             \"MouseColor\": {{\"R\": {}, \"G\": {}, \"B\": {}}},\n  \
             \"MouseBorderColor\": {{\"R\": {}, \"G\": {}, \"B\": {}, \"A\": {}}},\n  \
             \"SmartCursorToggle\": {},\n  \"UseSmartAxeAfterSmartPickaxe\": {},\n  \
             \"UseSmartCursorForCommonBlocks\": {},\n  \"DoorAutoOpeningMode\": {},\n  \
             \"HoverControlMode\": {},\n  \"SettingsEnabled_AutoReuseAllItems\": {},\n  \
             \"CraftFromNearbyChests\": {},\n  \
             \"StackToChestsPreferredMode\": {},\n  \
             \"LockOnPriority\": {},\n  \
             \"ReverseUpDownForArmorSetBonuses\": {},\n  \
             \"DisableLeftShiftTrashCan\": {},\n  \"DisableQuickTrash\": {},\n  \
             \"PlayerResourcesSet\": \"{}\",\n  \"PortraitPreference\": {},\n  \
             \"ShowBossBarHealthText\": {},\n  \"FlashyEffectsInterface\": {},\n  \
             \"SettingsEnabled_OpaqueBoxBehindTooltips\": {},\n  \
             \"ShowLoadoutShareHint\": {},\n  \
             \"ResourcePacks\": {},\n  \
             \"MinimapFrame\": \"{}\"{}\n}}\n",
            self.auto_save,
            self.auto_pause,
            self.language,
            self.fullscreen,
            self.window_maximized,
            self.window_borderless,
            self.display_width,
            self.display_height,
            self.map_enabled,
            self.hide_password,
            self.play_when_unfocused,
            self.pickup_text,
            self.event_progress,
            self.placement_preview,
            self.highlight_new_items,
            self.tile_grid,
            // The field is "shown"; the key stores "disable" (`Main.cs:4151`).
            !self.gamepad_instructions,
            self.parallax_scroll,
            self.frame_skip,
            // The stored byte is the C# ordinal, so Color (the port's 0) goes
            // out as 3 (`LightMode.cs:3-9`).
            light_mode_to_vanilla(self.light_mode),
            self.quality,
            self.background,
            self.blood,
            self.miners_wobble,
            self.tiles_sway,
            // The menuMode 2008 toggles, written under the vanilla keys in the
            // `Main.SaveSettings` `Put` order (`Main.cs:4159-4162`, `:4215`,
            // `:4218`).
            self.use_storm_effects,
            self.use_heat_distortion,
            self.foreground_sunlight,
            self.wave_quality,
            self.flashy_effects_world,
            self.use_screen_shake,
            self.zoom,
            self.ui_scale,
            self.music_volume,
            self.sound_volume,
            self.ambient_volume,
            self.map_scale,
            // `configuration.Put("MouseColor", new Dictionary<string, byte> ...)`
            // (`Main.cs:4164-4176`) — one-line R/G/B dict, `A` only on the
            // border colour (`:4179-4197`).
            self.mouse_color[0],
            self.mouse_color[1],
            self.mouse_color[2],
            self.mouse_border_color[0],
            self.mouse_border_color[1],
            self.mouse_border_color[2],
            self.mouse_border_color[3],
            self.smart_cursor_toggle,
            self.smart_axe_first,
            self.smart_blocks,
            // `DoorOpeningHelper.PreferenceSettings`, `Player.Settings.HoverControl`
            // and `Main.SettingsEnabled_AutoReuseAllItems` (`Main.cs:4208`,
            // `:4209`, `:4158`) — the three rows the options window drew as
            // "Parked" because the port carried no field for them.
            self.smart_doors,
            self.hover_control,
            self.auto_reuse_all,
            // `configuration.Put("CraftFromNearbyChests",
            // Player.Settings.CraftFromNearbyChests)` (`Main.cs:4213`); the port
            // keeps its own position in this list (Phase 2 only renames keys, it
            // does not reorder the writer).
            self.craft_from_nearby_chests,
            // `configuration.Put("StackToChestsPreferredMode",
            // Player.Settings.StackToChestsPreferredMode)` (`Main.cs:4212`).
            self.stack_to_chests_mode,
            self.lock_on_priority,
            // The Task 5 keys, written under the vanilla names (`Main.cs:4145`,
            // `:4141`, `:4142`, `:4220`; `BigProgressBarSystem.cs:231`;
            // `Main.cs:4216`; `PlayerResourceSetsManager.cs:37`).
            self.reversed_armor_bonuses,
            self.disable_left_shift_trash,
            self.quick_trash,
            self.resource_sets,
            self.portrait_preference,
            self.boss_bar_text,
            self.flashy_effects_interface,
            self.opaque_tooltip_box,
            self.show_loadout_share_hint,
            // `SaveResourcePacks` (`Main.cs:6528-6536`): the live pack list's
            // `ToJson` — compact on one line so [`Self::parse`]'s line walk
            // stays intact (the field's doc).
            self.resource_packs,
            self.minimap_frame,
            self.bind_block(),
        )
    }

    /// The `Key*` rows of `config.json`, as a comma-prefixed JSON fragment.
    ///
    /// Vanilla reads these back (`Main.cs:4582-4600`) but never writes them
    /// from `SaveSettings`; the port writes them because its bind table lives
    /// in `Settings` (the vanilla keeps the authority in
    /// `PlayerInput.CurrentProfile`, a file the port does not have). The names
    /// are the vanilla's, so a vanilla `config.json` still parses.
    fn bind_block(&self) -> String {
        let mut out = String::new();
        for (i, action) in crate::input_map::Action::ALL.iter().enumerate() {
            out.push_str(&format!(
                ",
  \"{}\": \"{}\"",
                crate::input_map::Action::CONFIG_KEYS[i],
                self.keybinds[action.index()]
            ));
        }
        for (i, action) in crate::input_map::MapAction::ALL.iter().enumerate() {
            out.push_str(&format!(
                ",
  \"{}\": \"{}\"",
                crate::input_map::MapAction::CONFIG_KEYS[i],
                self.map_binds[action.index()]
            ));
        }
        out
    }

    /// One `Key*` row of [`Settings::parse`]. The row index comes from the
    /// `config.json` name, so the two tables cannot drift.
    ///
    /// The value is accepted when the input map knows the name ([`crate::input_map::is_bind_name`],
    /// which includes the keyboard names and the `Mouse1`-`Mouse5` capture names),
    /// so a rebind made in the settings screen survives the reload. A name the
    /// port does not know (a hand edit) would bind nothing, so the row keeps its
    /// default instead of going dead.
    fn set_keybind(&mut self, key: &str, value: String) {
        for (i, name) in crate::input_map::Action::CONFIG_KEYS.iter().enumerate() {
            if *name == key {
                if crate::input_map::is_bind_name(&value.trim()) {
                    self.keybinds[i] = value.trim().to_string();
                }
                return;
            }
        }
    }

    fn set_map_bind(&mut self, key: &str, value: String) {
        for (i, name) in crate::input_map::MapAction::CONFIG_KEYS.iter().enumerate() {
            if *name == key {
                if crate::input_map::is_bind_name(&value.trim()) {
                    self.map_binds[i] = value.trim().to_string();
                }
                return;
            }
        }
    }
}

/// `Main.UIScaleMax` (`Main.cs:2576-2583`): `Math.Max(1f, Math.Min(h / 600f,
/// w / 800f))` over the *real* (pre-zoom) screen size
/// (`PlayerInput.RealScreenWidth`/`RealScreenHeight`). The `UIScale` setter
/// clamps a wanted scale down to this and never below the `1f` floor.
pub fn ui_scale_max(real_screen_w: f32, real_screen_h: f32) -> f32 {
    1.0f32.max((real_screen_h / 600.0).min(real_screen_w / 800.0))
}

/// `Preferences.Get<bool>` (`Terraria/IO/Preferences.cs:171-192`) for one raw
/// JSON token: a JSON bool is itself, a number is `!= 0` (both integer and
/// floating forms, `Convert.ToBoolean`), a quoted `"true"`/`"false"` converts
/// case-insensitively, and anything else (`null`, `"maybe"`) keeps `default` —
/// the C# `Convert.ChangeType` failure falls into the `catch`/default arm.
fn pref_bool(token: &str, default: bool) -> bool {
    let t = token.trim();
    if t.eq_ignore_ascii_case("true") {
        return true;
    }
    if t.eq_ignore_ascii_case("false") {
        return false;
    }
    if let Ok(n) = t.parse::<i64>() {
        return n != 0;
    }
    if let Ok(n) = t.parse::<f64>() {
        return n != 0.0;
    }
    // A JSON string keeps its quotes in this line parser; `Convert.ToBoolean`
    // accepts only "True"/"False" (case-insensitive), never `"1"`.
    let inner = t
        .strip_prefix('"')
        .and_then(|rest| rest.split_once('"').map(|(s, _)| s));
    if let Some(s) = inner {
        if s.eq_ignore_ascii_case("true") {
            return true;
        }
        if s.eq_ignore_ascii_case("false") {
            return false;
        }
    }
    default
}

/// `GameCulture.FromLegacyId` (`GameCulture.cs:32-46` + the id table
/// `:49-64`): ids 1..12 name a culture, an id below 1 is clamped to 1, and an
/// unknown id falls back to `DefaultCulture` (English).
fn legacy_language_name(id: i32) -> &'static str {
    match id {
        2 => "de-DE",
        3 => "it-IT",
        4 => "fr-FR",
        5 => "es-ES",
        6 => "ru-RU",
        7 => "zh-Hans",
        8 => "pt-BR",
        9 => "pl-PL",
        10 => "ja-JP",
        11 => "ko-KR",
        12 => "zh-Hant",
        _ => "en-US",
    }
}

/// The bare text of a JSON string value, as the `parse` pass sees it (the
/// value arrives including its quotes, e.g. `\"W\"` -> `W`).
fn json_bare_string(value: &str) -> String {
    let v = value.trim();
    v.strip_prefix('"')
        .and_then(|rest| rest.split_once('"').map(|(s, _)| s))
        .unwrap_or(v)
        .to_string()
}

/// The stored `LightingMode` byte (`Terraria.Graphics.Light.LightMode`:
/// White 0, Retro 1, Trippy 2, Color 3 — `LightMode.cs:3-9`) → the port's
/// internal `LightMode` order (`Color` 0, `White` 1, `Retro` 2, `Trippy` 3,
/// `tr-core/src/lighting/params.rs:12-17`). `None` for anything outside the
/// four enum members, which is the robustness deviation noted on the
/// `"LightingMode"` arm of `parse`.
fn light_mode_from_vanilla(stored: u8) -> Option<u8> {
    match stored {
        0 => Some(1), // White
        1 => Some(2), // Retro
        2 => Some(3), // Trippy
        3 => Some(0), // Color
        _ => None,
    }
}

/// The port `LightMode` byte → the stored `LightingMode` ordinal, the inverse
/// of [`light_mode_from_vanilla`]. Anything outside the four port variants
/// writes `Color` (3), the vanilla default (`Lighting.cs:96`).
fn light_mode_to_vanilla(port: u8) -> u8 {
    match port {
        1 => 0, // White
        2 => 1, // Retro
        3 => 2, // Trippy
        _ => 3, // Color
    }
}

/// One byte of a vanilla one-line colour dict (`"MouseColor": {"R": 255, ...}`):
/// finds `"key"` and reads the decimal number that follows it. `LoadSettings`
/// reads the same entries individually out of the deserialized dictionary
/// (`Main.cs:4448-4478`).
fn dict_byte(dict: &str, key: &str) -> Option<u8> {
    let rest = dict.split_once(&format!("\"{key}\""))?.1;
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_vanilla_options() {
        let s = Settings::default();
        assert!(s.auto_save);
        assert!(!s.auto_pause);
        assert!(s.map_enabled);
        assert!(!s.hide_password);
        // `Main.SettingPlayWhenUnfocused = false` (`Main.cs:66512`) — the
        // port's `true` was a plain parity break.
        assert!(!s.play_when_unfocused);
        assert!(s.placement_preview);
        assert!(!s.tile_grid);
        // `Main.bgScroll` is a plain static (`Main.cs:2429`) that a fresh config
        // seeds to 60: `caveParallax = 0.88f` (`Main.cs:66809`) survives the
        // keyless `Get("Parallax", ...)`, then `(int)((1f - 0.88f) * 500f)` = 60
        // and the keyless `Get("BackgroundParallax", ...)` keeps it
        // (`Main.cs:4405-4408`).
        assert_eq!(s.parallax_scroll, 60);
        // `Main.FrameSkipMode = FrameSkipMode.Subtle` (`Main.cs:67204`), the
        // enum's 2 (`FrameSkipMode.cs:3-8`) — the port's 0 (Off) was wrong.
        assert_eq!(s.frame_skip, 2);
        assert_eq!(s.light_mode, 0);
        assert_eq!(s.quality, 0);
        // `Main.Setting_UseReducedMaxLiquids = false` (`Main.cs:67008`) —
        // launch-flag-only, no config key.
        assert!(!s.reduced_max_liquids);
        assert!(s.background);
        assert!(s.blood);
        // `Main.invasionProgressMode = 2` (`Main.cs:67080`).
        assert_eq!(s.event_progress, 2);
        // `Main.musicVolume = 1f` (`Main.cs:66857`), `Main.soundVolume = 1f`
        // (`:66859`), `Main.ambientVolume = 1f` (`:66858`).
        assert_eq!(s.music_volume, 1.0);
        assert_eq!(s.sound_volume, 1.0);
        assert_eq!(s.ambient_volume, 1.0);
        assert_eq!(s.map_scale, 1.0);
        assert_eq!(s.minimap_frame, "Default");
        // `Main.mouseColor = new Color(255, 50, 95)` (`Main.cs:67199`) and
        // `Main.MouseBorderColor = new Color(64, 64, 64, 64)` (`:66514`): the
        // static-initializer defaults, not field declarations.
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        assert_eq!(s.mouse_border_color, [64, 64, 64, 64]);
        // `Main.cSmartCursorModeIsToggleAndNotHold = true` (`:67178`); the two
        // `SmartCursorSettings` statics are plain bools (`Player.cs:331-334`).
        assert!(s.smart_cursor_toggle);
        assert!(!s.smart_axe_first);
        assert!(!s.smart_blocks);
        // `LockOnHelper.UseMode` boots into ThreeDS: `LoadSettings` clamps the
        // keyless -1 to 0 and remaps FocusTarget to ThreeDS
        // (`Main.cs:4496-4505`).
        assert_eq!(s.lock_on_priority, 2);
        // The menuMode 2008 statics (`Main.cs:66571-66576`), not the field
        // declarations (`Main.cs:427-437`).
        assert!(s.use_storm_effects);
        assert!(s.foreground_sunlight);
        assert!(s.use_heat_distortion);
        assert_eq!(s.wave_quality, 3);
        assert!(s.use_screen_shake);
        assert!(s.flashy_effects_world);
        // The Task 5 statics: `Main.ReversedUpDownArmorSetBonuses` is a plain
        // static (`Main.cs:273`), the `ItemSlot.Options` defaults live in the
        // `static Options()` ctor (`ItemSlot.cs:36-37`), the resource-set key
        // deviates from vanilla's `"New"` (recorded for Task 7), the portrait
        // enum's 0 is Detailed (`Main.cs:186-189`), `ShowText` is set true by
        // the static ctor (`BigProgressBarSystem.cs:259`) and
        // `FlashyEffectsInterface` closes the `:66571-66578` block.
        assert!(!s.reversed_armor_bonuses);
        assert!(s.disable_left_shift_trash);
        assert!(!s.quick_trash);
        assert_eq!(s.resource_sets, "Default");
        assert_eq!(s.portrait_preference, 0);
        assert!(s.boss_bar_text, "the static ctor sets ShowText = true");
        assert!(s.flashy_effects_interface);
        // `Player.Settings.ShowLoadoutShareHint = true` (static ctor,
        // `Player.cs:412`).
        assert!(s.show_loadout_share_hint);
    }

    /// W4-g47 — `Main.cs:5079-5083`: the `slowliquids=1` launch arm —
    /// case-insensitive prefix, exact `"1"` value; anything else leaves
    /// the flag at its false default (`Main.cs:67008`). Written, NOT run
    /// (code-only mode).
    #[test]
    fn slowliquids_launch_flag_sets_reduced_max_liquids() {
        let mut s = Settings::default();
        s.apply_launch_args(&["game.exe".into(), "SlowLiquids=1".into()]);
        assert!(s.reduced_max_liquids, "the case-insensitive prefix match");
        // Non-"1" values and other args never raise it.
        let mut s2 = Settings::default();
        s2.apply_launch_args(&["slowliquids=0".into(), "slowliquids=true".into()]);
        assert!(!s2.reduced_max_liquids, "only the exact \"1\" value fires");
        // The flag has no config.json key: a round trip cannot resurrect it.
        let mut s3 = Settings::default();
        s3.reduced_max_liquids = true;
        let back = Settings::parse(&s3.to_json());
        assert!(!back.reduced_max_liquids, "launch-only, never persisted");
    }

    /// `Main.SaveSettings`'s display block (`Main.cs:4111-4113`, `:4128-4129`) and
    /// `LoadSettings`'s read-back (`:4292-4320`): the vanilla key names, the
    /// static defaults and `Preferences.Get`'s keep-the-default parse failure.
    #[test]
    fn the_display_block_reads_the_vanilla_keys() {
        // `screenMaximized`/`screenBorderless` are true (`Main.cs:67004-67005`),
        // `startFullscreen` is a plain false bool (`:2149`); the pending size is
        // the boot backbuffer (the port's 1600x900, `app/loop.rs`).
        let d = Settings::default();
        assert!(!d.fullscreen);
        assert!(d.window_maximized);
        assert!(d.window_borderless);
        assert_eq!((d.display_width, d.display_height), (1600, 900));
        // The vanilla names.
        let s = Settings::parse(
            "{\n  \"Fullscreen\": true,\n  \"WindowMaximized\": false,\n  \
             \"WindowBorderless\": false,\n  \"DisplayWidth\": 1920,\n  \
             \"DisplayHeight\": 1080\n}\n",
        );
        assert!(s.fullscreen);
        assert!(!s.window_maximized);
        assert!(!s.window_borderless);
        assert_eq!((s.display_width, s.display_height), (1920, 1080));
        // A malformed int keeps the default (the `Get` Convert.ChangeType arm).
        let bad = Settings::parse("\"DisplayWidth\": NULL,\n\"DisplayHeight\": 9.5\n");
        assert_eq!((bad.display_width, bad.display_height), (1600, 900));
        // The writer emits each vanilla key exactly once.
        let json = s.to_json();
        for key in [
            "Fullscreen",
            "WindowMaximized",
            "WindowBorderless",
            "DisplayWidth",
            "DisplayHeight",
        ] {
            assert_eq!(
                json.matches(&format!("\"{key}\"")).count(),
                1,
                "`{key}` is written once"
            );
        }
        // ... and round-trips through the whole-file parse.
        let back = Settings::parse(&json);
        assert_eq!(back.fullscreen, s.fullscreen);
        assert_eq!(back.window_maximized, s.window_maximized);
        assert_eq!(back.window_borderless, s.window_borderless);
        assert_eq!(back.display_width, s.display_width);
        assert_eq!(back.display_height, s.display_height);
    }

    #[test]
    fn json_round_trips() {
        let mut s = Settings::default();
        s.auto_save = false;
        s.auto_pause = true;
        // `Main.cs:4111-4129`: the display block.
        s.fullscreen = true;
        s.window_maximized = false;
        s.window_borderless = false;
        s.display_width = 1280;
        s.display_height = 720;
        s.map_enabled = false;
        s.hide_password = true;
        s.event_progress = 2;
        s.frame_skip = 2;
        // The port's Trippy, written as the C# 2 and read back as 3 — the
        // ordinal translation (`LightMode.cs:3-9` vs `params.rs:12-17`).
        s.light_mode = 3;
        s.quality = 1;
        s.background = false;
        s.blood = false;
        s.miners_wobble = false;
        s.tiles_sway = false;
        s.music_volume = 0.4;
        s.sound_volume = 0.2;
        s.ambient_volume = 0.9;
        s.parallax_scroll = 37;
        s.map_scale = 0.5;
        s.ui_scale = 0.8;
        s.minimap_frame = "Golden".to_string();
        s.mouse_color = [1, 2, 3, 255];
        s.mouse_border_color = [4, 5, 6, 7];
        s.smart_cursor_toggle = false;
        s.smart_axe_first = true;
        s.smart_blocks = true;
        s.craft_from_nearby_chests = false;
        s.lock_on_priority = 1;
        s.use_storm_effects = false;
        s.foreground_sunlight = false;
        s.use_heat_distortion = false;
        s.wave_quality = 1;
        s.use_screen_shake = false;
        s.flashy_effects_world = false;
        s.reversed_armor_bonuses = true;
        s.disable_left_shift_trash = false;
        s.quick_trash = true;
        s.resource_sets = "HorizontalBars".to_string();
        s.portrait_preference = 2;
        s.boss_bar_text = false;
        s.flashy_effects_interface = false;
        s.show_loadout_share_hint = false;
        let back = Settings::parse(&s.to_json());
        assert_eq!(back.auto_save, s.auto_save);
        assert_eq!(back.auto_pause, s.auto_pause);
        // `Main.cs:4111-4129`: the display block round-trips.
        assert_eq!(back.fullscreen, s.fullscreen);
        assert_eq!(back.window_maximized, s.window_maximized);
        assert_eq!(back.window_borderless, s.window_borderless);
        assert_eq!(back.display_width, s.display_width);
        assert_eq!(back.display_height, s.display_height);
        assert_eq!(back.map_enabled, s.map_enabled);
        assert_eq!(back.hide_password, s.hide_password);
        assert_eq!(back.event_progress, s.event_progress);
        assert_eq!(back.frame_skip, s.frame_skip);
        assert_eq!(back.light_mode, s.light_mode);
        assert_eq!(back.quality, s.quality);
        assert_eq!(back.background, s.background);
        assert_eq!(back.blood, s.blood);
        assert_eq!(back.miners_wobble, s.miners_wobble);
        assert_eq!(back.tiles_sway, s.tiles_sway);
        assert!((back.music_volume - s.music_volume).abs() < 1e-3);
        assert!((back.sound_volume - s.sound_volume).abs() < 1e-3);
        assert!((back.ambient_volume - s.ambient_volume).abs() < 1e-3);
        assert_eq!(back.parallax_scroll, 37);
        assert!((back.map_scale - s.map_scale).abs() < 1e-3);
        assert!((back.ui_scale - s.ui_scale).abs() < 1e-3);
        assert_eq!(back.minimap_frame, s.minimap_frame);
        assert_eq!(back.mouse_color, [1, 2, 3, 255]);
        assert_eq!(back.mouse_border_color, [4, 5, 6, 7]);
        assert!(!back.smart_cursor_toggle);
        assert!(back.smart_axe_first);
        assert!(back.smart_blocks);
        assert!(!back.craft_from_nearby_chests);
        assert_eq!(back.lock_on_priority, 1);
        assert!(!back.use_storm_effects);
        assert!(!back.foreground_sunlight);
        assert!(!back.use_heat_distortion);
        assert_eq!(back.wave_quality, 1);
        assert!(!back.use_screen_shake);
        assert!(!back.flashy_effects_world);
        assert!(back.reversed_armor_bonuses);
        assert!(!back.disable_left_shift_trash);
        assert!(back.quick_trash);
        assert_eq!(back.resource_sets, "HorizontalBars");
        assert_eq!(back.portrait_preference, 2);
        assert!(!back.boss_bar_text);
        assert!(!back.flashy_effects_interface);
        assert!(!back.show_loadout_share_hint);
    }

    /// `SaveResourcePacks`/`LoadResourcePacks` (`Main.cs:6519-6536`): the
    /// `"ResourcePacks"` array round-trips through `to_json`/`load`-style
    /// extraction; the line parser alone cannot walk it (the field's doc).
    #[test]
    fn resource_packs_array_round_trips_through_the_whole_file_parse() {
        let mut s = Settings::default();
        s.resource_packs = serde_json::json!([
            {"FileName": "alpha", "Enabled": true, "SortingOrder": 1},
            {"FileName": "beta", "Enabled": false, "SortingOrder": 0},
        ]);
        let text = s.to_json();
        // The compact one-line write keeps the line parser's other keys alive.
        assert!(text.contains("\"ResourcePacks\": [{"), "compact array line");
        let mut back = Settings::parse(&text);
        assert_eq!(
            back.resource_packs,
            serde_json::Value::Array(vec![]),
            "the line parser leaves the array alone"
        );
        // The `load` extraction step (`LoadResourcePacks`, `:6525`).
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(packs) = v.get("ResourcePacks") {
                if packs.is_array() {
                    back.resource_packs = packs.clone();
                }
            }
        }
        assert_eq!(back.resource_packs, s.resource_packs);
        // A non-array value keeps the `new JArray()` default (`:6525`).
        let v: serde_json::Value = serde_json::from_str("{\"ResourcePacks\": 7}").unwrap();
        assert!(!v["ResourcePacks"].is_array());
    }

    #[test]
    fn effect_keys_read_the_vanilla_names() {
        // The vanilla keys verified against `Main.SaveSettings`/`LoadSettings`:
        // "UseStormEffect" is singular (`Main.cs:4159`, `:4435`),
        // "UseHeatDistortion" (`:4160`, `:4437`),
        // "ForegroundSunlightEffects" (`:4161`, `:4436`), "WaveQuality"
        // (`:4162`) load-clamped to 0..=3 (`:4438-4445`),
        // "FlashyEffectsWorld" (`:4215`, `:4350`), "UseScreenShake" (`:4218`,
        // `:4552`).
        let s = Settings::parse(
            "{\n \"UseStormEffect\": false,\n \"UseHeatDistortion\": false,\n \
             \"ForegroundSunlightEffects\": false,\n \"WaveQuality\": 2,\n \
             \"FlashyEffectsWorld\": false,\n \"UseScreenShake\": false\n}",
        );
        assert!(!s.use_storm_effects);
        assert!(!s.use_heat_distortion);
        assert!(!s.foreground_sunlight);
        assert_eq!(s.wave_quality, 2);
        assert!(!s.flashy_effects_world);
        assert!(!s.use_screen_shake);
        // The load clamp (`Main.cs:4439-4445`).
        let s = Settings::parse("{\n \"WaveQuality\": 9\n}");
        assert_eq!(s.wave_quality, 3);
        let s = Settings::parse("{}");
        assert_eq!(s.wave_quality, 3, "a missing key keeps the default");
    }

    #[test]
    fn unknown_keys_and_garbage_are_ignored() {
        let s =
            Settings::parse("{\n \"Nope\": true,\n \"AutoSave\": false,\n \"LightingMode\": 9\n}");
        assert!(!s.auto_save);
        // Vanilla would cast 9 to an undefined mode (`Main.cs:4403`); the port
        // keeps the default instead (see the `"LightingMode"` arm).
        assert_eq!(s.light_mode, 0, "out of range keeps the default");
    }

    #[test]
    fn lighting_mode_uses_the_vanilla_ordinal() {
        // The C# enum is White 0, Retro 1, Trippy 2, Color 3
        // (`Terraria/Graphics/Light/LightMode.cs:3-9`) while the port's
        // `LightMode` is Color 0, White 1, Retro 2, Trippy 3
        // (`tr-core/src/lighting/params.rs:12-17`). The persisted byte is the
        // C# ordinal, so the two directions below are the whole translation.
        let cases = [(0u8, 1u8), (1, 2), (2, 3), (3, 0)];
        for (stored, port) in cases {
            let text = format!("{{\n \"LightingMode\": {stored}\n}}");
            let s = Settings::parse(&text);
            assert_eq!(s.light_mode, port, "stored {stored} reads as port {port}");

            let mut w = Settings::default();
            w.light_mode = port;
            let json = w.to_json();
            assert!(
                json.contains(&format!("\"LightingMode\": {stored},")),
                "port {port} writes back as {stored}: {json}"
            );
        }

        // DW-1.2's fixture: a vanilla-shaped config's Color.
        let s = Settings::parse("{\n \"LightingMode\": 3\n}");
        assert_eq!(s.light_mode, 0, "vanilla 3 is Color, the port's 0");
        let json = Settings::default().to_json();
        assert!(
            json.contains("\"LightingMode\": 3,"),
            "the default Color writes vanilla's 3: {json}"
        );

        // Out of range (above the enum) keeps the default — vanilla casts
        // unchecked (`Main.cs:4398-4403`), which is the deviation this arm
        // avoids. Only u8-parseable values reach the translation; anything the
        // `-1` byte range cannot hold fails `parse::<u8>()` instead.
        for bad in ["4", "255", "-1", "\"x\"", "null"] {
            let text = format!("{{\n \"LightingMode\": {bad}\n}}");
            let s = Settings::parse(&text);
            assert_eq!(s.light_mode, 0, "{bad} falls back to the default");
        }
    }

    #[test]
    fn craft_from_nearby_chests_round_trips_the_vanilla_key() {
        // `configuration.Put("CraftFromNearbyChests",
        // Player.Settings.CraftFromNearbyChests)` (`Main.cs:4213`) — the field
        // existed with no key, so it never survived a config round-trip.
        assert!(
            Settings::default().craft_from_nearby_chests,
            "Player.cs:406"
        );
        for stored in [true, false] {
            let text = format!("{{\n \"CraftFromNearbyChests\": {stored}\n}}");
            let s = Settings::parse(&text);
            assert_eq!(s.craft_from_nearby_chests, stored);
            let mut w = Settings::default();
            w.craft_from_nearby_chests = stored;
            let json = w.to_json();
            assert!(
                json.contains(&format!("\"CraftFromNearbyChests\": {stored},")),
                "the writer persists the key: {json}"
            );
        }
        // `Preferences.Get` (`Terraria/IO/Preferences.cs:165-199`): a JSON
        // `true`/`false` is itself, a number is `!= 0` (`Convert.ToBoolean`),
        // and a token `Convert.ChangeType` rejects (`null`, `"maybe"`) keeps
        // `currentValue` — the `catch` arm returns the `ref` default. The
        // field defaults true (`Player.cs:406`), so a dirty file leaves it on.
        // (The wave6 c1124 port replaced the old port-wide "anything but
        // `true` is false" coercion with this `pref_bool` arm.)
        for (token, expected) in [
            ("true", true),
            ("false", false),
            ("\"True\"", true),
            ("\"true\"", true),
            ("\"False\"", false),
            ("\"false\"", false),
            ("1", true),
            ("0", false),
            // `Convert.ToBoolean("1")` throws; the quoted token keeps the field.
            ("\"1\"", true),
            ("\"maybe\"", true),
            ("7", true),
            ("null", true),
            ("TRUE!", true),
        ] {
            let text = format!("{{\n \"CraftFromNearbyChests\": {token}\n}}");
            let s = Settings::parse(&text);
            assert_eq!(
                s.craft_from_nearby_chests, expected,
                "{token} follows Preferences.Get<bool>"
            );
        }
        // A rejected token keeps the value an earlier line set, not a constant:
        // `configuration.Get(name, ref Player.Settings.CraftFromNearbyChests)`
        // passes the field itself as the default (`Main.cs:4550`).
        let s = Settings::parse(
            "{\n \"CraftFromNearbyChests\": false,\n \
             \"CraftFromNearbyChests\": \"maybe\"\n}",
        );
        assert!(
            !s.craft_from_nearby_chests,
            "the failed convert keeps the earlier false"
        );
        // A key absent from the file leaves the default alone.
        assert!(
            Settings::parse("{}").craft_from_nearby_chests,
            "Player.cs:406"
        );
    }

    #[test]
    fn parallax_scroll_reads_the_vanilla_key() {
        // `Main.SaveSettings` writes "BackgroundParallax" (`Main.cs:4134`) and
        // `LoadSettings` reads it back with `configuration.Get(..., ref
        // Main.bgScroll)` (`:4407`) after seeding it from the legacy float
        // (`:4405-4406`). That `Get` does not clamp: the slider only writes
        // 0..=100 (`:51642`), but a hand-edited 101..=255 survives as stored.
        // (The wave6 c1124 pass removed the port's old non-C# `.min(100)`.)
        let s = Settings::parse("{\n \"BackgroundParallax\": 50\n}");
        assert_eq!(s.parallax_scroll, 50);
        let s = Settings::parse("{\n \"BackgroundParallax\": 200\n}");
        assert_eq!(s.parallax_scroll, 200, "no C# clamp on the persisted int");
        // The port stores the value in a u8, so a 256+ token fails the parse
        // and keeps the default 60 (the C# int field would keep 500).
        let s = Settings::parse("{\n \"BackgroundParallax\": 500\n}");
        assert_eq!(s.parallax_scroll, 60, "u8 parse fails, the default stays");
        let s = Settings::parse("{\n \"BackgroundParallax\": 90\n}");
        assert_eq!(s.parallax_scroll, 90);
        // The pre-1.3 float still seeds the same field when the key is absent:
        // `Main.bgScroll = (int)((1f - caveParallax) * 500f)` (`:4406`).
        let s = Settings::parse("{\n \"Parallax\": 0.5\n}");
        assert_eq!(s.parallax_scroll, 250, "legacy float seeds bgScroll");
    }

    #[test]
    fn colour_keys_read_the_vanilla_dictionaries() {
        // `Main.SaveSettings` writes one-line `"MouseColor": {"R": .., "G": ..,
        // "B": ..}` (`Main.cs:4164-4176`) and `"MouseBorderColor"` with an `A`
        // byte (`:4179-4197`); `LoadSettings` reads the entries individually
        // and leaves the cursor colour's alpha alone (`:4448-4478`).
        let s = Settings::parse(
            "{\n \"MouseColor\": {\"R\": 10, \"G\": 20, \"B\": 30},\n \
             \"MouseBorderColor\": {\"R\": 40, \"G\": 50, \"B\": 60, \"A\": 70}\n}",
        );
        assert_eq!(s.mouse_color, [10, 20, 30, 255]);
        assert_eq!(s.mouse_border_color, [40, 50, 60, 70]);
        // A partial dict keeps the untouched channels, like the C#
        // `TryGetValue` guards.
        let s = Settings::parse("{\n \"MouseColor\": {\"G\": 90}\n}");
        assert_eq!(s.mouse_color, [255, 90, 95, 255]);
    }

    #[test]
    fn lock_on_priority_loads_through_the_vanilla_chain() {
        // `Main.cs:4496-4505`: the stored value clamps to 0..=2 and FocusTarget
        // (0) reloads as ThreeDS (2); a missing key falls through -1 -> 0 -> 2.
        let s = Settings::parse("{}");
        assert_eq!(s.lock_on_priority, 2, "a fresh config boots into ThreeDS");
        let s = Settings::parse("{\n \"LockOnPriority\": 0\n}");
        assert_eq!(s.lock_on_priority, 2);
        let s = Settings::parse("{\n \"LockOnPriority\": 1\n}");
        assert_eq!(s.lock_on_priority, 1);
        let s = Settings::parse("{\n \"LockOnPriority\": 9\n}");
        assert_eq!(s.lock_on_priority, 2, "clamped to 0..=2");
    }

    #[test]
    fn task_5_keys_read_the_vanilla_names() {
        // Verified against the savers/loaders: "ReverseUpDownForArmorSetBonuses"
        // (`Main.cs:4145`/`:4424`), "DisableLeftShiftTrashCan" (`:4141`/
        // `:4416`), "DisableQuickTrash" (`:4142`/`:4420`),
        // "PlayerResourcesSet" (`PlayerResourceSetsManager.cs:37`/`:28`),
        // "PortraitPreference" (`Main.cs:4220`/`:4551`),
        // "ShowBossBarHealthText" (`BigProgressBarSystem.cs:231`/`:236`),
        // "FlashyEffectsInterface" (`Main.cs:4216`/`:4351`).
        let s = Settings::parse(
            "{\n \"ReverseUpDownForArmorSetBonuses\": true,\n \
             \"DisableLeftShiftTrashCan\": false,\n \"DisableQuickTrash\": true,\n \
             \"PlayerResourcesSet\": \"New\",\n \"PortraitPreference\": 3,\n \
             \"ShowBossBarHealthText\": false,\n \"FlashyEffectsInterface\": false\n}",
        );
        assert!(s.reversed_armor_bonuses);
        assert!(!s.disable_left_shift_trash);
        assert!(s.quick_trash);
        assert_eq!(s.resource_sets, "New", "a vanilla config keeps its own set");
        assert_eq!(s.portrait_preference, 3);
        assert!(!s.boss_bar_text);
        assert!(!s.flashy_effects_interface);
        // `configuration.Get("PortraitPreference", ref
        // Main.DialoguePortraitPreference)` (`Main.cs:4551`) reads the int
        // unchecked; the draw's switch `_` arm renders values above 3 as
        // Detailed (`IngameOptions.cs:808-814`), so 4..=255 must be kept.
        // (The wave6 c1124 pass removed the port's old non-C# `.min(3)`.)
        let s = Settings::parse("{\n \"PortraitPreference\": 9\n}");
        assert_eq!(s.portrait_preference, 9);
        // `PlayerResourceSetsManager.Configuration_OnLoad` defaults a missing
        // key to "New" (`:28`); `SetActive` resolves an unknown name to the
        // first registered set (`:59-63`) — "New" is inserted first (`:42`) —
        // and `SetActiveFrame` stores that resolved key (`:67-71`).
        let s = Settings::parse("{\n \"PlayerResourcesSet\": \"Nope\"\n}");
        assert_eq!(
            s.resource_sets, "New",
            "an unknown set resolves to the first registered set"
        );
    }

    // ------------------------------------------------------------------
    // Phase 2 — the vanilla key names (writer) and the alias arms (reader).
    // ------------------------------------------------------------------

    /// The key names of a `to_json()` document, in file order. The writer's one
    /// `"key": value` per line makes a line split enough: the one-line
    /// `"MouseColor"` / `"MouseBorderColor"` dicts yield a single key each,
    /// and their inner `"R"`/`"G"`/`"B"`/`"A"` entries never start a line.
    /// (Only the bare `{` / `}` lines are skipped.)
    fn json_keys(json: &str) -> Vec<&str> {
        json.lines()
            .map(|line| line.trim().trim_end_matches(','))
            .filter_map(|line| line.strip_prefix('"'))
            .filter_map(|line| line.split_once("\":"))
            .map(|(key, _)| key)
            .collect()
    }

    /// A vanilla-shaped `config.json`: the ten renames (`Main.cs:4096-4157`),
    /// the `"HidePasswords"` spelling (`:4144`) and the already-verified keys.
    fn vanilla_renamed_config() -> &'static str {
        "{\n  \"AutoSave\": false,\n  \"AutoPause\": true,\n  \"Language\": \"ru-RU\",\n \
         \"MapEnabled\": false,\n  \"HidePasswords\": true,\n \
         \"PlayWhenUnfocused\": true,\n  \"ShowItemText\": false,\n \
         \"InvasionBarMode\": 1,\n  \"PlacementPreview\": false,\n \
         \"HighlightNewItems\": false,\n  \"MouseShowBuildingGrid\": true,\n \
         \"GamepadDisableInstructionsDisplay\": false,\n \
         \"BackgroundParallax\": 25,\n  \"FrameSkipMode\": 1,\n  \"LightingMode\": 1,\n \
         \"GraphicsQuality\": 2,\n  \"BackgroundEnabled\": false,\n \
         \"GoreVisualsAllowed\": false,\n  \"SettingsEnabled_MinersWobble\": false,\n \
         \"SettingsEnabled_TilesSwayInWind\": false,\n  \"UseStormEffect\": true,\n \
         \"UseHeatDistortion\": true,\n  \"ForegroundSunlightEffects\": true,\n \
         \"WaveQuality\": 1,\n  \"FlashyEffectsWorld\": false,\n  \"UseScreenShake\": false,\n \
         \"Zoom\": 1.5,\n  \"VolumeMusic\": 0.25,\n  \"VolumeSound\": 0.5,\n \
         \"VolumeAmbient\": 0.75,\n  \"MapScale\": 0.75,\n \
         \"MouseColor\": {\"R\": 11, \"G\": 12, \"B\": 13},\n \
         \"MouseBorderColor\": {\"R\": 14, \"G\": 15, \"B\": 16, \"A\": 17},\n \
         \"SmartCursorToggle\": false,\n  \"UseSmartAxeAfterSmartPickaxe\": true,\n \
         \"UseSmartCursorForCommonBlocks\": true,\n  \"CraftFromNearbyChests\": false,\n \
         \"LockOnPriority\": 1,\n  \"ReverseUpDownForArmorSetBonuses\": true,\n \
         \"DisableLeftShiftTrashCan\": false,\n  \"DisableQuickTrash\": true,\n \
         \"PlayerResourcesSet\": \"HorizontalBars\",\n  \"PortraitPreference\": 3,\n \
         \"ShowBossBarHealthText\": false,\n  \"FlashyEffectsInterface\": false,\n \
         \"MinimapFrame\": \"Golden\"\n}\n"
    }

    #[test]
    fn test_DW_2_1_vanilla_fixture_reads_the_renamed_keys() {
        // A real `Main.SaveSettings` file: the port must read the renamed keys
        // without the aliases. Every non-default value below has to survive.
        let s = Settings::parse(vanilla_renamed_config());
        assert!(!s.auto_save);
        assert!(s.auto_pause);
        assert_eq!(s.language, "ru-RU");
        assert!(!s.map_enabled);
        // `HidePasswords` (`Main.cs:4144`, `Get` `:4422`).
        assert!(s.hide_password);
        assert!(s.play_when_unfocused);
        // `ShowItemText` (`:4135`, `Get` `:4409`).
        assert!(!s.pickup_text);
        // `InvasionBarMode` (`:4096`, `Get` `:4332`).
        assert_eq!(s.event_progress, 1);
        assert!(!s.placement_preview);
        assert!(!s.highlight_new_items);
        assert!(s.tile_grid);
        // `GamepadDisableInstructionsDisplay` (`:4151`, `Get` `:4427`): the
        // stored flag is "disable"; the port field is "shown" (`!disable`,
        // prints `menu[242]` "On" at `:49935`), so a config `false` reads
        // back as shown = true.
        assert!(s.gamepad_instructions);
        assert_eq!(s.parallax_scroll, 25);
        assert_eq!(s.frame_skip, 1);
        // The Phase 1 ordinal translation still rides on top of the renames:
        // vanilla's 1 is Retro, the port's 2.
        assert_eq!(s.light_mode, 2);
        // `GraphicsQuality` (`:4130`, `Get` `:4371`).
        assert_eq!(s.quality, 2);
        assert!(!s.background);
        // `GoreVisualsAllowed` (`:4101`, `Get` `:4349`).
        assert!(!s.blood);
        // `SettingsEnabled_MinersWobble` (`:4153`, `Get` `:4540`) and
        // `SettingsEnabled_TilesSwayInWind` (`:4157`, `Get` `:4543`).
        assert!(!s.miners_wobble);
        assert!(!s.tiles_sway);
        // The audio trio (`:4105-4107`, `Get` `:4355-4357`) — note the noun
        // comes first, so the port's old names do not appear at all.
        assert_eq!(s.music_volume, 0.25);
        assert_eq!(s.sound_volume, 0.5);
        assert_eq!(s.ambient_volume, 0.75);
        assert!((s.zoom - 1.5).abs() < 1e-3);
        assert!((s.map_scale - 0.75).abs() < 1e-3);
        assert_eq!(s.mouse_color, [11, 12, 13, 255]);
        assert_eq!(s.mouse_border_color, [14, 15, 16, 17]);
        assert!(!s.smart_cursor_toggle);
        assert!(s.smart_axe_first);
        assert!(s.smart_blocks);
        // Phase 1's key (`Main.cs:4213`) reads through the same file.
        assert!(!s.craft_from_nearby_chests);
        assert_eq!(s.lock_on_priority, 1);
        assert!(s.reversed_armor_bonuses);
        assert!(!s.disable_left_shift_trash);
        assert!(s.quick_trash);
        assert_eq!(s.resource_sets, "HorizontalBars");
        assert_eq!(s.portrait_preference, 3);
        assert!(!s.boss_bar_text);
        assert!(!s.flashy_effects_interface);
        assert_eq!(s.minimap_frame, "Golden");
    }

    #[test]
    fn tr_zoom_clamp_stays_in_vanilla_range_s1_b_5() {
        // S1-B-5 / Main.cs:16801-16815: the view-zoom keys clamp
        // GameZoomTarget to 1.0..2.0, and the draw matrix clamps it again
        // (`:61999`). The persisted value itself is **not** clamped on load:
        // `Main.GameZoomTarget = configuration.Get("Zoom", 1f)` (`:4483`)
        // assigns the plain static float, so a hand-edited 9.0/0.1 is stored
        // raw and only clamped at those use sites. (The wave6 c1124 pass
        // removed the port's old non-C# `.clamp(1.0, 2.0)` on the read.)
        assert_eq!(0.25f32.clamp(1.0, 2.0), 1.0);
        assert_eq!(8.0f32.clamp(1.0, 2.0), 2.0);
        assert_eq!(1.0f32.clamp(1.0, 2.0), 1.0);
        assert_eq!(2.0f32.clamp(1.0, 2.0), 2.0);
        assert_eq!(1.5f32.clamp(1.0, 2.0), 1.5);
        let s = Settings::parse("{\n  \"Zoom\": 9.0\n}\n");
        assert_eq!(s.zoom, 9.0, "LoadSettings stores the persisted zoom raw");
        let s = Settings::parse("{\n  \"Zoom\": 0.1\n}\n");
        assert_eq!(s.zoom, 0.1, "LoadSettings stores the persisted zoom raw");
    }

    #[test]
    fn test_DW_2_2_legacy_port_names_load_through_the_aliases() {
        // The port's own pre-parity config (all twelve old spellings) must keep
        // every value it stored; the alias arms exist for exactly this file.
        let s = Settings::parse(
            "{\n  \"PickupText\": false,\n  \"MusicVolume\": 0.3,\n  \
             \"SoundVolume\": 0.4,\n  \"AmbientVolume\": 0.5,\n  \"Quality\": 3,\n \
             \"BloodAndGore\": false,\n  \"MinersWobble\": false,\n \
             \"TilesSwayInWind\": false,\n  \"GamepadInstructions\": false,\n \
             \"InvasionProgressMode\": 0,\n  \"SettingPlayWhenUnfocused\": true,\n  \
             \"HidePassword\": true\n}\n",
        );
        assert!(!s.pickup_text);
        assert!((s.music_volume - 0.3).abs() < 1e-3);
        assert!((s.sound_volume - 0.4).abs() < 1e-3);
        assert!((s.ambient_volume - 0.5).abs() < 1e-3);
        assert_eq!(s.quality, 3);
        assert!(!s.blood);
        assert!(!s.miners_wobble);
        assert!(!s.tiles_sway);
        assert!(!s.gamepad_instructions);
        assert_eq!(s.event_progress, 0);
        assert!(s.play_when_unfocused, "the old spelling still loads");
        assert!(s.hide_password);
    }

    #[test]
    fn test_DW_2_2_hide_password_reads_the_vanilla_and_port_names() {
        // The one alias the task spells out: `Main.HidePassword` is persisted as
        // `"HidePasswords"` (`Main.cs:4144`, `Get` `:4422`); the port wrote the
        // singular before the parity pass, so both spellings load.
        for spelling in ["HidePasswords", "HidePassword"] {
            let text = format!("{{\n  \"{spelling}\": true\n}}");
            assert!(
                Settings::parse(&text).hide_password,
                "{spelling}: true reads"
            );
            let text = format!("{{\n  \"{spelling}\": false\n}}");
            assert!(
                !Settings::parse(&text).hide_password,
                "{spelling}: false reads"
            );
        }
    }

    #[test]
    fn test_DW_2_2_both_spellings_in_one_file_last_line_wins() {
        // The parser's existing semantics — the last line for a key wins —
        // carries over to the alias pairs: whatever comes last is the value the
        // field keeps, so the ordering must be spelled out in a comment.
        let vanilla_last = "{\n  \"HidePassword\": false,\n  \"HidePasswords\": true\n}";
        assert!(Settings::parse(vanilla_last).hide_password);
        let port_last = "{\n  \"HidePasswords\": false,\n  \"HidePassword\": true\n}";
        assert!(Settings::parse(port_last).hide_password);

        let vanilla_last = "{\n  \"MusicVolume\": 0.9,\n  \"VolumeMusic\": 0.1\n}";
        assert_eq!(Settings::parse(vanilla_last).music_volume, 0.1);
        let port_last = "{\n  \"VolumeMusic\": 0.9,\n  \"MusicVolume\": 0.1\n}";
        assert_eq!(Settings::parse(port_last).music_volume, 0.1);

        let vanilla_last = "{\n  \"BloodAndGore\": true,\n  \"GoreVisualsAllowed\": false\n}";
        assert!(!Settings::parse(vanilla_last).blood);
        let port_last = "{\n  \"GoreVisualsAllowed\": false,\n  \"BloodAndGore\": true\n}";
        assert!(Settings::parse(port_last).blood);
    }

    #[test]
    /// M7-UI-5: the bind table round-trips through `config.json` under the
    /// vanilla `Key*` names, and a vanilla file's rows win over the defaults
    /// (`Main.LoadSettings`, `Main.cs:4582-4600`).
    #[test]
    fn m7_ui_5_the_binds_round_trip_through_the_config() {
        let mut s = Settings::default();
        s.keybinds[crate::input_map::Action::Jump.index()] = "F".into();
        s.keybinds[crate::input_map::Action::Smart.index()] = "Q".into();
        s.map_binds[crate::input_map::MapAction::Full.index()] = "Tab".into();
        let back = Settings::parse(&s.to_json());
        assert_eq!(back.keybinds, s.keybinds, "the 14 gameplay rows");
        assert_eq!(back.map_binds, s.map_binds, "the 6 map rows");
        // A vanilla config that only carries a couple of rows keeps the rest.
        let back = Settings::parse(
            "{
  \"KeyQuickHeal\": \"Tab\",
  \"KeyFullscreenMap\": \"F1\"
}",
        );
        assert_eq!(
            back.keybinds[crate::input_map::Action::QuickHeal.index()],
            "Tab"
        );
        assert_eq!(
            back.map_binds[crate::input_map::MapAction::Full.index()],
            "F1"
        );
        assert_eq!(
            back.keybinds[crate::input_map::Action::Mount.index()],
            "R",
            "an absent row keeps the default"
        );
        // An unreadable name keeps the default rather than going dead.
        let back = Settings::parse(
            "{
  \"KeyJump\": \"NotAKey\"
}",
        );
        assert_eq!(
            back.keybinds[crate::input_map::Action::Jump.index()],
            "Space"
        );
    }

    /// W4-f28 salvage (research/128 §5-e16.4, e16
    /// `w4_e16_the_loadout_share_hint_round_trips`):
    /// `Player.Settings.ShowLoadoutShareHint` round-trips under the vanilla
    /// key (`Main.cs:4219` Put / `:4553` Get); the static-ctor default is
    /// true (`Player.cs:412`), a missing key keeps it.
    #[test]
    fn w4_f28_the_loadout_share_hint_round_trips() {
        assert!(Settings::default().show_loadout_share_hint, "Player.cs:412");
        let s = Settings::parse("{\n \"ShowLoadoutShareHint\": false\n}");
        assert!(!s.show_loadout_share_hint);
        let mut w = Settings::default();
        w.show_loadout_share_hint = false;
        assert!(w.to_json().contains("\"ShowLoadoutShareHint\": false,"));
        assert!(Settings::parse("{}").show_loadout_share_hint);
    }

    #[test]
    fn test_DW_2_3_to_json_writes_the_vanilla_key_names() {
        let json = Settings::default().to_json();
        // The exact key sequence, in the writer's own order (the order the port
        // has always written; only the names changed, plus the two keys the
        // vanilla `SaveSettings` writes and the port used to omit:
        // `ResetDefaultUIScale` at the head and `LastLaunchedVersion` after
        // `ShowItemText`, `Main.cs:4093`, `:4136`). The brace-aware reader
        // keeps the two colour dicts as single pairs.
        assert_eq!(
            json_keys(&json),
            [
                "ResetDefaultUIScale",
                "AutoSave",
                "AutoPause",
                "Language",
                "Fullscreen",
                "WindowMaximized",
                "WindowBorderless",
                "DisplayWidth",
                "DisplayHeight",
                "MapEnabled",
                "HidePasswords",
                "PlayWhenUnfocused",
                "ShowItemText",
                "LastLaunchedVersion",
                "InvasionBarMode",
                "PlacementPreview",
                "HighlightNewItems",
                "MouseShowBuildingGrid",
                "GamepadDisableInstructionsDisplay",
                "BackgroundParallax",
                "FrameSkipMode",
                "LightingMode",
                "GraphicsQuality",
                "BackgroundEnabled",
                "GoreVisualsAllowed",
                "SettingsEnabled_MinersWobble",
                "SettingsEnabled_TilesSwayInWind",
                "UseStormEffect",
                "UseHeatDistortion",
                "ForegroundSunlightEffects",
                "WaveQuality",
                "FlashyEffectsWorld",
                "UseScreenShake",
                "Zoom",
                "UIScale",
                "VolumeMusic",
                "VolumeSound",
                "VolumeAmbient",
                "MapScale",
                "MouseColor",
                "MouseBorderColor",
                "SmartCursorToggle",
                "UseSmartAxeAfterSmartPickaxe",
                "UseSmartCursorForCommonBlocks",
                "DoorAutoOpeningMode",
                "HoverControlMode",
                "SettingsEnabled_AutoReuseAllItems",
                "CraftFromNearbyChests",
                "StackToChestsPreferredMode",
                "LockOnPriority",
                "ReverseUpDownForArmorSetBonuses",
                "DisableLeftShiftTrashCan",
                "DisableQuickTrash",
                "PlayerResourcesSet",
                "PortraitPreference",
                "ShowBossBarHealthText",
                "FlashyEffectsInterface",
                "SettingsEnabled_OpaqueBoxBehindTooltips",
                "ShowLoadoutShareHint",
                "ResourcePacks",
                "MinimapFrame",
                // `Main.cUp`..`Main.cMount` (`Main.cs:67163-67176`) and the 6
                // map binds (`:67190-67195`), written under the names
                // `Main.LoadSettings` reads back (`:4582-4600`).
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
                "KeyMapStyle",
                "KeyFullscreenMap",
                "KeyMapZoomIn",
                "KeyMapZoomOut",
                "KeyMapAlphaUp",
                "KeyMapAlphaDown",
            ]
        );
        // Vanilla names only: the port's twelve pre-parity spellings never
        // appear in the document, not even as a substring of a value.
        for old in [
            "\"HidePassword\"",
            "\"PickupText\"",
            "\"InvasionProgressMode\"",
            "\"GamepadInstructions\"",
            "\"Quality\"",
            "\"BloodAndGore\"",
            "\"MinersWobble\"",
            "\"TilesSwayInWind\"",
            "\"MusicVolume\"",
            "\"SoundVolume\"",
            "\"AmbientVolume\"",
            "\"SettingPlayWhenUnfocused\"",
        ] {
            assert!(!json.contains(old), "{old} must not be written: {json}");
        }
        // The eleven renames as whole `"key":` pairs plus `HidePasswords`, so the
        // alias check above cannot pass on a new name containing an old one.
        for new in [
            "\"HidePasswords\":",
            "\"PlayWhenUnfocused\":",
            "\"ShowItemText\":",
            "\"InvasionBarMode\":",
            "\"GamepadDisableInstructionsDisplay\":",
            "\"GraphicsQuality\":",
            "\"GoreVisualsAllowed\":",
            "\"SettingsEnabled_MinersWobble\":",
            "\"SettingsEnabled_TilesSwayInWind\":",
            "\"VolumeMusic\":",
            "\"VolumeSound\":",
            "\"VolumeAmbient\":",
        ] {
            assert!(json.contains(new), "{new} is the vanilla spelling: {json}");
        }
        // The values sit on the new names, so a vanilla `config.json` reads back
        // what the port wrote (the round-trip is the point of the rename).
        let s = Settings::parse(vanilla_renamed_config());
        let back = Settings::parse(&s.to_json());
        assert_eq!(back.hide_password, s.hide_password);
        assert_eq!(back.pickup_text, s.pickup_text);
        assert_eq!(back.event_progress, s.event_progress);
        assert_eq!(back.gamepad_instructions, s.gamepad_instructions);
        assert_eq!(back.quality, s.quality);
        assert_eq!(back.blood, s.blood);
        assert_eq!(back.miners_wobble, s.miners_wobble);
        assert_eq!(back.tiles_sway, s.tiles_sway);
        assert_eq!(back.music_volume, s.music_volume);
        assert_eq!(back.sound_volume, s.sound_volume);
        assert_eq!(back.ambient_volume, s.ambient_volume);
    }

    #[test]
    fn renamed_keys_keep_the_port_clamps_and_coercions() {
        // Boundary/dirty data on the renamed arms. The wave6 c1124 pass removed
        // the port's own clamps that the C# does not have (B4): `GraphicsQuality`
        // (`Main.cs:4371`), `InvasionBarMode` (`:4332`) and `PortraitPreference`
        // (`:4551`) all go through `Preferences.Get(name, ref field)` unchanged.
        // The booleans now follow `Preferences.Get<bool>`
        // (`Terraria/IO/Preferences.cs:165-199`), not the old port-wide
        // "anything but `true` is false" coercion. Both spellings must agree.
        // (The test's historical name predates those removals.)
        for key in ["GraphicsQuality", "Quality"] {
            assert_eq!(
                Settings::parse(&format!("{{\n \"{key}\": 9\n}}")).quality,
                9,
                "{key}: Main.qaStyle reads the stored int unchecked"
            );
            assert_eq!(
                Settings::parse(&format!("{{\n \"{key}\": 255\n}}")).quality,
                255
            );
            assert_eq!(
                Settings::parse(&format!("{{\n \"{key}\": \"x\"\n}}")).quality,
                0,
                "an unparseable byte keeps the default"
            );
        }
        for key in ["InvasionBarMode", "InvasionProgressMode"] {
            assert_eq!(
                Settings::parse(&format!("{{\n \"{key}\": 3\n}}")).event_progress,
                3,
                "{key}: Main.invasionProgressMode reads the stored int unchecked"
            );
            assert_eq!(
                Settings::parse(&format!("{{\n \"{key}\": \"x\"\n}}")).event_progress,
                2,
                "the default (On) survives"
            );
        }
        assert_eq!(
            Settings::parse("{\n \"PortraitPreference\": 9\n}").portrait_preference,
            9,
            "Main.DialoguePortraitPreference reads the stored int unchecked"
        );
        for key in ["VolumeMusic", "MusicVolume"] {
            // Garbage falls back to the previous/default value, as before.
            assert_eq!(
                Settings::parse(&format!("{{\n \"{key}\": \"loud\"\n}}")).music_volume,
                1.0
            );
            assert_eq!(
                Settings::parse(&format!("{{\n \"{key}\": 0\n}}")).music_volume,
                0.0
            );
        }
        // `Preferences.Get<bool>`: `"True"`/`"False"` convert case-insensitively,
        // a number is `!= 0`, and a token `Convert.ChangeType` rejects keeps
        // the current field value (the `catch` arm returns the `ref` default).
        for (key, token, expected) in [
            ("GoreVisualsAllowed", "\"True\"", true),
            ("BloodAndGore", "\"true\"", true),
            ("GoreVisualsAllowed", "\"False\"", false),
            ("BloodAndGore", "1", true),
            ("GoreVisualsAllowed", "0", false),
            ("BloodAndGore", "null", true),
            ("GoreVisualsAllowed", "TRUE!", true),
        ] {
            let text = format!("{{\n \"{key}\": {token}\n}}");
            assert_eq!(
                Settings::parse(&text).blood,
                expected,
                "{key}={token} follows Preferences.Get<bool>"
            );
        }
        // The rejected token keeps the value an earlier line set — `Get(name,
        // ref currentValue)` passes the field itself as the default.
        let text = "{\n \"GoreVisualsAllowed\": false,\n \
                    \"GoreVisualsAllowed\": \"TRUE!\"\n}";
        assert!(!Settings::parse(text).blood, "the failed convert keeps false");
        // A key absent from the file keeps the default.
        assert!(Settings::parse("{}").blood);
        assert!(Settings::parse("{}").pickup_text);
        assert!(
            !Settings::parse("{}").hide_password,
            "`Main.HidePassword` default"
        );
    }

    #[test]
    fn empty_and_blank_files_and_unknown_keys_keep_the_defaults() {
        // Dirty-input robustness of the whole parser: an empty file, a blank
        // file, a file of only braces and a file of unknown keys all yield the
        // defaults (a missing key never moves a field).
        let d = Settings::default();
        for text in [
            "",
            "\n\n",
            "{}",
            "{ }",
            "{\n}",
            "garbage",
            "{\n \"Nope\": 1\n}",
        ] {
            let s = Settings::parse(text);
            assert_eq!(s.auto_save, d.auto_save, "{text:?}");
            assert_eq!(s.auto_pause, d.auto_pause, "{text:?}");
            assert_eq!(s.quality, d.quality, "{text:?}");
            assert_eq!(s.event_progress, d.event_progress, "{text:?}");
            assert_eq!(s.light_mode, d.light_mode, "{text:?}");
            assert_eq!(s.music_volume, d.music_volume, "{text:?}");
            assert_eq!(s.pickup_text, d.pickup_text, "{text:?}");
            assert_eq!(s.blood, d.blood, "{text:?}");
            assert_eq!(s.language, d.language, "{text:?}");
        }
        // Blank-ish whitespace around a real key still parses (the parser
        // trims each line).
        assert!(!Settings::parse("   \"GoreVisualsAllowed\" : false   ").blood);
    }

    /// S1-H-3: the vanilla UI-scale factor (`Main.UIScaleMax`, `Main.cs:2576-2583`
    /// — `Math.Max(1f, Math.Min(h / 600f, w / 800f))`) and the setter's clamp
    /// (`Main.cs:2563-2572`). The three probe values are the verify row's
    /// 0.8 / 1.0 / 1.2.
    #[test]
    fn ui_scale_max_and_the_applied_clamp_match_the_c_sharp() {
        // `Math.Max(1f, Math.Min(h / 600f, w / 800f))`, `Main.cs:2581`.
        assert!(
            (ui_scale_max(800.0, 600.0) - 1.0).abs() < 1e-6,
            "600/600 = 800/800 = 1"
        );
        assert!(
            (ui_scale_max(1280.0, 720.0) - 1.2).abs() < 1e-6,
            "min(1.2, 1.6) = 1.2"
        );
        assert!(
            (ui_scale_max(1920.0, 1080.0) - 1.8).abs() < 1e-6,
            "min(1.8, 2.4) = 1.8"
        );
        // The `1f` floor: a tiny screen cannot push the max below 1.
        assert!(
            (ui_scale_max(640.0, 480.0) - 1.0).abs() < 1e-6,
            "the 1f floor wins"
        );

        // `Main.UIScale = value` clamps `value > UIScaleMax` down, but never up
        // (`:2566-2571`). On the 1280x720 max of 1.2 the three probe values pass
        // through unchanged; on a 1.0-capped screen 1.2 drops to 1.0.
        let mut s = Settings::default();
        for v in [0.8f32, 1.0, 1.2] {
            s.ui_scale = v;
            assert!(
                (s.applied_ui_scale(1280.0, 720.0) - v).abs() < 1e-6,
                "{v} <= 1.2"
            );
        }
        s.ui_scale = 1.2;
        assert!(
            (s.applied_ui_scale(800.0, 600.0) - 1.0).abs() < 1e-6,
            "1.2 clamps to 1.0"
        );
        // The wanted value is what persists, unclamped (`Main.cs:4201`).
        assert!((s.ui_scale - 1.2).abs() < 1e-6);
    }
}
