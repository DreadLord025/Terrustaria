//! `Main.SaveSettings`: the options behind the settings screens.
//!
//! The original stores them in `config.json` (`Main.SaveSettings`, `Preferences`), so the
//! same file name and key names are used here; unknown keys are ignored and missing keys
//! keep their default, which makes a vanilla `config.json` readable.

use std::path::PathBuf;

/// `DataStructures/ColorSlidersSet.cs:5-49` — the float HSL(+A) state behind the
/// cursor-colour and border-colour screens (`Main.mouseColorSlider`
/// `Main.cs:2247`, `Main.mouseBorderColorSlider` `:2249`).
///
/// Vanilla drags the channels as `float` and quantises only in `GetColor`
/// (`ColorSlidersSet.cs:30-35`), so a drag never round-trips through the
/// persisted R/G/B(/A) bytes. The port keeps the two sets on [`Settings`]
/// (seeded at load from the colours it just read, `Main.cs:4892-4894`) instead
/// of re-deriving HSL from `mouse_color`/`mouse_border_color` on every bar
/// read — see [`Settings::color_slider_value`] / [`Settings::set_color_slider_value`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorSlidersSet {
    /// `Hue` (`ColorSlidersSet.cs:7`).
    pub hue: f32,
    /// `Saturation` (`:9`).
    pub saturation: f32,
    /// `Luminance` (`:11`).
    pub luminance: f32,
    /// `Alpha = 1f` (`:13`); only the border set's bar drives it.
    pub alpha: f32,
}

impl ColorSlidersSet {
    /// The field initialisers (`ColorSlidersSet.cs:7-13`): every channel 0 with
    /// `Alpha = 1f`.
    pub const fn new() -> Self {
        Self {
            hue: 0.0,
            saturation: 0.0,
            luminance: 0.0,
            alpha: 1.0,
        }
    }

    /// `SetHSL(Color)` (`ColorSlidersSet.cs:15-21`): `Main.rgbToHsl` into H/S/L.
    /// `Alpha` is left at its `1f` initialiser — the border seed sets it
    /// separately (`Main.cs:4894`).
    pub fn from_rgb(rgb: [u8; 4]) -> Self {
        let (h, s, l) = crate::ui::color::rgb_to_hsl(rgb);
        Self {
            hue: h as f32,
            saturation: s as f32,
            luminance: l as f32,
            ..Self::new()
        }
    }

    /// `LoadSettings`'s seed (`Main.cs:4892-4894`): `SetHSL(color)` plus the
    /// border set's `Alpha = (float)color.A / 255f`.
    pub fn from_color(color: [u8; 4]) -> Self {
        let mut me = Self::from_rgb(color);
        me.alpha = f32::from(color[3]) / 255.0;
        me
    }

    /// `SetHSL(Vector3)` (`ColorSlidersSet.cs:23-28`) is the same three field
    /// assignments; the port keeps the fields public instead of a second setter.
    ///
    /// `GetColor` (`:30-35`): `Main.hslToRgb(Hue, Saturation, Luminance)` with
    /// `A = (byte)(Alpha * 255f)` — the only quantisation step of the pair.
    pub fn color(&self) -> [u8; 4] {
        crate::ui::color::hsl_to_rgb(
            f64::from(self.hue),
            f64::from(self.saturation),
            f64::from(self.luminance),
            (self.alpha * 255.0) as u8,
        )
    }
}

impl Default for ColorSlidersSet {
    fn default() -> Self {
        Self::new()
    }
}

/// The four float fields of a [`ColorSlidersSet`] (`ColorSlidersSet.cs:7-13`),
/// named the way the colour screens address them (`hSLVector.X/Y/Z` plus the
/// border's alpha bar, `IngameOptions.cs:1124`/`:1160`/`:1197`/`:1334`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSliderChannel {
    /// `Hue` — the `hSLVector.X` bar.
    Hue,
    /// `Saturation` — the `hSLVector.Y` bar.
    Saturation,
    /// `Luminance` — the `hSLVector.Z` bar.
    Luminance,
    /// `Alpha` — the border screen's fourth bar.
    Alpha,
}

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
    /// `GameCulture.cs:49-60`, id table `:67-121`). [`Settings::parse`] maps such an id to the
    /// matching culture name, and an unknown id to `"en-US"`
    /// (`FromLegacyId`'s out-of-table fallback to `DefaultCulture`,
    /// `GameCulture.cs:55-58`).
    pub language: String,
    /// `Main.autoSave`.
    pub auto_save: bool,
    /// `Main.autoPause`.
    pub auto_pause: bool,
    /// `Main.WorldRollingBackupsCountToKeep`: how many world `.bak`/`.bak2`…
    /// rolling backups the save path keeps. Vanilla seeds it to 2
    /// (`Main.cs:1206`), round-trips it through the settings file as
    /// `"WorldRollbacksToKeep"` (`Put` `Main.cs:4374`, `Get` `:4686`) and
    /// applies the live value when the world save writes its backups.
    pub world_rollbacks_to_keep: i32,
    /// `Main.teamNamePlateDistance` (`Main.cs:1762`, default 2000), persisted
    /// as `"TeamNameplateDistance"` (`Put` `Main.cs:4375`, `Get` `:4687`):
    /// the multiplayer close-players team name-plate radius
    /// (`NewMultiplayerClosePlayersOverlay.cs:98-106`, <= 0 hides the overlay).
    pub team_nameplate_distance: i32,
    /// `Main.multiplayerNPCSmoothingRange` (`Main.cs:1764`, default 300),
    /// persisted as `"MultiplayerNPCSmoothingRange"` (`Put` `Main.cs:4376`,
    /// `Get` `:4690`): the window inside which a networked position snap
    /// accrues visual lag (`MessageBuffer.cs:1058`, `:1688`, `NPC.cs:91545`,
    /// `:91556`).
    pub multiplayer_npc_smoothing_range: i32,
    /// `Main.graphics.IsFullScreen`, persisted as `"Fullscreen"` (`Put`
    /// `Main.cs:4383`) and read back into `Main.startFullscreen` (`Get`
    /// `:4548`) — the boot `Main.FullscreenStartup()` arm (`:66439-66447`).
    /// The static default is **false** (`Main.cs:2331`, a plain static bool).
    pub fullscreen: bool,
    /// `Main.screenMaximized`, persisted as `"WindowMaximized"` (`Put`
    /// `Main.cs:4384`, `Get` `:4549`). Static default **true**
    /// (`Main.cs:1756`); applied only when neither borderless nor fullscreen
    /// (`:4554-4569`).
    pub window_maximized: bool,
    /// `Main.screenBorderless`, persisted as `"WindowBorderless"` (`Put`
    /// `Main.cs:4385`, `Get` `:4550`, mirrored into
    /// `Main.PendingBorderlessState` at `:4552`). Static default **true**
    /// (`Main.cs:1758`): vanilla's first run is a borderless window covering
    /// the monitor (`SetDisplayModeAsBorderless`, `:52315-52338`).
    pub window_borderless: bool,
    /// `Main.graphics.PreferredBackBufferWidth`, persisted as `"DisplayWidth"`
    /// (`Put` `Main.cs:4115/4128`, `Get` `:4316-4318` into
    /// `Main.LastLoadedResolution`). The C# seeds the local from the live
    /// backbuffer before the `Get`, so a missing key keeps the window size;
    /// the port's headless default is 1600x900 and `app/loop.rs::resumed`
    /// calls `ui::ingame_options::sync_display` once the window exists so the
    /// live bounds replace it (c2279).
    pub display_width: i32,
    /// `Main.graphics.PreferredBackBufferHeight` — `"DisplayHeight"` (`Put`
    /// `Main.cs:4129`, `Get` `:4317-4319`).
    pub display_height: i32,
    /// `Main.mapEnabled`.
    pub map_enabled: bool,
    /// `Main.HidePassword`. Vanilla persists it under `"HidePasswords"` — plural
    /// (`Put` `Main.cs:4416`, `Get` `:4679`); the port wrote the singular
    /// `"HidePassword"` before this parity pass, so `parse` reads **both**
    /// spellings (vanilla-last) while `to_json` writes only the vanilla name.
    pub hide_password: bool,
    /// `Main.SettingPlayWhenUnfocused`: default **false** — `static Main()`
    /// (`Main.cs:270`), persisted under `"PlayWhenUnfocused"` (`Put`
    /// `Main.cs:4468`, `Get` `:4609`). The menuMode 11 row inverts it into the
    /// "Pause When Unfocused" label ("Off" when the flag is true).
    pub play_when_unfocused: bool,
    /// `Main.ThrottleWhenInactive` (`Main.cs:2275`, default **true**),
    /// persisted under `"ThrottleWhenInactive"` (`Put` `Main.cs:4457`, `Get`
    /// `:4784`): an inactive window runs the fixed-step 20 ms throttle
    /// (`IsFixedTimeStep = ThrottleWhenInactive && !IsActive`,
    /// `InactiveSleepTime`, `Main.cs:17228`/`:17236`) only while this is set.
    pub throttle_when_inactive: bool,
    /// `Main.showItemText`, persisted under `"ShowItemText"` (`Put`
    /// `Main.cs:4135`, `Get` `:4409`) — the port's old key was `"PickupText"`.
    pub pickup_text: bool,
    /// `Main.invasionProgressMode`: 0 off, 1 timed, 2 on; default **2** (On) —
    /// `Main.cs:2029`. Vanilla persists it under
    /// `"InvasionBarMode"` (`Put` `Main.cs:4368`, `Get` `:4589`) — the port's
    /// old key was `"InvasionProgressMode"`. Kept as the raw `int` the C#
    /// `Get(ref int)` stores (an out-of-range file value survives; the port
    /// clamps only the `Lang.menu[124 + mode]` label lookup, `Main.cs:51268`).
    pub event_progress: i32,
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
    /// `Main.bgScroll` (`Main.cs:2625`, a plain static): the "Parallax" slider
    /// value, 0..=100 — the bar stores `(int)(value * 100f)` (`Main.cs:51642`)
    /// and the backdrop scrolls by `caveParallax = 1 - bgScroll / 500`
    /// (`Main.cs:50383`, `:51643`). Vanilla persists it under "BackgroundParallax"
    /// (`:4406`, read back at `:4664`). A fresh config still starts at 60, not 0:
    /// `caveParallax = 0.88f` (`Main.cs:1212`), the
    /// `Get("Parallax", ref caveParallax)` finds no key so 0.88 survives, then
    /// `bgScroll = (int)((1f - 0.88f) * 500f)` = 60 and the trailing
    /// `Get("BackgroundParallax", ref bgScroll)` keeps it (`Main.cs:4662-4665`)
    /// — the screen shows "Parallax: 60" with the 0.88 backdrop factor.
    ///
    /// The pre-1.3 `"Parallax"` (float `caveParallax`) arm is a fallback:
    /// `LoadSettings` always derives `bgScroll` from it first and then lets
    /// `"BackgroundParallax"` overwrite (`Main.cs:4662-4665`). [`Settings::parse`]
    /// reproduces that order-independently by applying it only when the
    /// `"BackgroundParallax"` key did not parse.
    pub parallax_scroll: i32,
    /// `Main.FrameSkipMode`: 0 off, 1 on, 2 subtle (`FrameSkipMode.cs:3-8`);
    /// default **2** (Subtle) — `Main.cs:2271`.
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
    /// under `"GraphicsQuality"` (`Put` `Main.cs:4130`, `Get` `:4628`) — the
    /// port's old key was `"Quality"`. Kept as the raw `int` (`Get(ref int)`);
    /// only the label match clamps.
    pub quality: i32,
    /// `Main.Setting_UseReducedMaxLiquids` (`Main.cs:1766`): default
    /// **false** (`static Main()`, `Main.cs:67008`). NOT a config.json key
    /// — the only vanilla writer is the `slowliquids=1` line of the
    /// dedicated-server config file (`Main.LoadDedConfig`,
    /// `Main.cs:5345-5349`, reached from `LaunchInitializer.cs:201-205`
    /// under `Main.dedServ`); the client argv never sets it and the port has
    /// no DedServ bootstrap (`main.rs`), so `parse`/`to_json` never touch it.
    /// Consumers: the liquid `curMaxLiquid` 5000 cap (`Liquid.cs:98-101`,
    /// `Main.cs:17080-17083`/`:17108-17111`) + the `numLiquid > 2000`
    /// quickFall arm (`Liquid.cs:1057-1060`).
    pub reduced_max_liquids: bool,
    /// `Main.BackgroundEnabled`.
    pub background: bool,
    /// `ChildSafety.Disabled` (blood and gore), persisted under
    /// `"GoreVisualsAllowed"` (`Put` `Main.cs:4373`, `Get` `:4606`) — the port's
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
    /// Raw `int` (the C# `Get(ref int)`), so an out-of-range file value stays.
    pub stack_to_chests_mode: i32,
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
    /// (`Put` `Main.cs:4452`, read back by `LoadSettings` `:4744`). The setter
    /// (`Main.UIScale`, `:2755-2772`) stores the raw `value` here and clamps only
    /// the *used* value to `UIScaleMax` (`:2764-2768`, getter `:2774-2782`), so the
    /// wanted and the applied scale can differ; [`Settings::applied_ui_scale`]
    /// is the used value. A 100 %-scaling desktop's `GetScaling()` is 1.0, which
    /// is the port's default; the vanilla's `newDefaultUIScale` pick
    /// (`:4509-4518`) is [`Settings::try_picking_default_ui_scale`] and wins
    /// over a stored value while `shouldSetDefaultUIScale` is set.
    pub ui_scale: f32,
    /// `Main.shouldSetDefaultUIScale` (`Main.cs:2323`, initialised **true**):
    /// the "pick a `UIScale` from the display height" hint that
    /// `TryPickingDefaultUIScale` consumes and clears (`:4509-4518`, the pick is
    /// `displayHeight / 1080f * 1.1f`). Persisted as `"ResetDefaultUIScale"`:
    /// `LoadSettings` reads the stored value straight into the flag (`:4547`),
    /// while `SaveSettings` always writes the literal `false` (`:4364`) — the
    /// state the boot pick leaves behind. A stored `true` therefore asks the
    /// *next* boot to re-pick the scale.
    pub reset_default_ui_scale: bool,
    /// `Main.musicVolume`: default **1f** — `static Main()` (`Main.cs:1456`).
    /// Persisted under `"VolumeMusic"` (`Put` `Main.cs:4379`, `Get` `:4614`) —
    /// the port's old key was `"MusicVolume"`.
    pub music_volume: f32,
    /// `Main.soundVolume`: default **1f** — `static Main()` (`Main.cs:1460`).
    /// Persisted under `"VolumeSound"` (`Put` `Main.cs:4377`, `Get` `:4612`) —
    /// the port's old key was `"SoundVolume"`.
    pub sound_volume: f32,
    /// `Main.ambientVolume`: default **1f** — `static Main()` (`Main.cs:1458`).
    /// Persisted under `"VolumeAmbient"` (`Put` `Main.cs:4378`, `Get` `:4613`) —
    /// the port's old key was `"AmbientVolume"`.
    pub ambient_volume: f32,
    /// `Main.MapScale`: saved as "MapScale" (`Main.cs:4202`), load-clamped
    /// [0.5, 1] (`:4494`), default 1 (`:67298`). P4 draws the reference 1.0
    /// only (the whole-UI P4 plan, Uncertainty 5 ruling).
    pub map_scale: f32,
    /// `MinimapFrameManager.cs:13-18`: the active minimap frame style key
    /// (`"Default"`, `"Golden"`, ...; unknown names fall back to index 0).
    pub minimap_frame: String,
    /// `Main.mouseColor` (`Main.cs:2251`, default `new Color(255, 50, 95)`):
    /// the cursor colour the menuMode 25 screen edits (`Main.cs:50324`).
    /// Vanilla persists R/G/B only (`:4164-4176`, `:4448-4460`), so the alpha
    /// byte stays 255.
    pub mouse_color: [u8; 4],
    /// `Main.MouseBorderColor` (`Main.cs:278`, default
    /// `new Color(64, 64, 64, 64)`): the smart-cursor border colour the
    /// menuMode 252 screen edits (`Main.cs:50346`). Vanilla persists R/G/B/A
    /// (`:4179-4197`, `:4462-4478`).
    pub mouse_border_color: [u8; 4],
    /// `Main.mouseColorSlider` (`Main.cs:2247`, a `ColorSlidersSet`): the float
    /// HSL state of the cursor-colour screen's three bars. Vanilla keeps it in
    /// memory and seeds it from the persisted R/G/B at load
    /// (`mouseColorSlider.SetHSL(mouseColor)`, `Main.cs:4892`), so a drag stays
    /// float-exact instead of re-deriving HSL from the quantised bytes. NOT
    /// persisted — `SaveSettings` writes R/G/B only (`Main.cs:4164-4176`).
    pub mouse_color_sliders: ColorSlidersSet,
    /// `Main.mouseBorderColorSlider` (`Main.cs:2249`): the border-colour
    /// screen's set, seeded from the persisted RGBA at load (`:4893-4894`,
    /// alpha included). Not persisted (`Main.cs:4179-4197`).
    pub mouse_border_color_sliders: ColorSlidersSet,
    /// `Main.cSmartCursorModeIsToggleAndNotHold` (`Main.cs:2191`, default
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
    /// `DoorOpeningHelper.PreferenceSettings` (`DoorOpeningHelper.cs:216`):
    /// the static initialiser is `EnabledForEverything` = 2, not the enum's
    /// first member — `Disabled` 0, `EnabledForGamepadOnly` 1,
    /// `EnabledForEverything` 2 (`DoorOpeningHelper.cs:10-15`). The "Smart
    /// Doors" row of the in-game options
    /// (`IngameOptions.cs:644-657`). Persisted as `"DoorAutoOpeningMode"`
    /// (`Main.cs:4208`/`:4545`). Raw `int` (the C# `Get(ref int)`).
    pub smart_doors: i32,
    /// `Player.Settings.HoverControl` (`Player.cs:362`, default
    /// `ButtonControlMode.Hold` = 0 at `Player.cs:407`): the "Hover Controls"
    /// row (`IngameOptions.cs:659-675`). Persisted as `"HoverControlMode"`
    /// (`Main.cs:4209`/`:4546`). Raw `int` (the C# `Get(ref int)`).
    pub hover_control: i32,
    /// `Player.Settings.DashControl` (`Player.cs:366`, default
    /// `AllowDoubleTap` = 0; `OnlyThroughHotkeys` = 1): the double-tap dash
    /// gate (`Player.cs:21722`'s `flag`) and the Manage Controls "sp20"
    /// toggle (`UIManageControls.cs:651-666`). Persisted as
    /// `"DashControlMode"` (`Main.cs:4461`/`:4804`); the C# enum is `int`
    /// (`Player.cs:348-352`) and `Preferences.Get<DashPreference>` converts
    /// through `Enum.GetUnderlyingType` (`IO/Preferences.cs:209-211`), so
    /// `-1`/`300` survive; the raw `i32` keeps that round-trip (c2287).
    pub dash_control: i32,
    /// `GlyphTagHandler.GlyphStyle` (`Main.cs:4386`/`:4621-4624`, default
    /// -1 = auto): the controller-glyph style the Manage Controls button
    /// cycles (`UIManageControls.cs:903-921`; 0 Xbox, 1 PlayStation, 2
    /// Switch). `LoadSettings` resets any value outside -1..=2 to -1
    /// (`Main.cs:4622-4624`).
    pub glyph_style: i32,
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
    /// `Main.UseStormEffects` (`Main.cs:437`, default true): the
    /// "Storm Effects" row of menuMode 2008 (`Main.cs:50113-50118`). Vanilla
    /// persists it under `"UseStormEffect"` — singular (`Put` `:4159`, `Get`
    /// `:4435`).
    pub use_storm_effects: bool,
    /// `Main.ForegroundSunlightEffects` (`Main.cs:441`, default true): the
    /// "Sunlight Effects" row (`Main.cs:50120-50125`). Vanilla
    /// key `"ForegroundSunlightEffects"` (`Put` `:4161`, `Get` `:4436`).
    pub foreground_sunlight: bool,
    /// `Main.UseHeatDistortion` (`Main.cs:439`, default true): the
    /// "Heat Distortion" row (`Main.cs:50127-50132`). Vanilla key
    /// `"UseHeatDistortion"` (`Put` `:4160`, `Get` `:4437`).
    pub use_heat_distortion: bool,
    /// `Main.WaveQuality` (`Main.cs:435`, default 3): the "Waves
    /// Quality" row cycles `(q + 1) % 4` (`Main.cs:50144`); the label reads
    /// 1 Low, 2 Medium, 3 High, anything else Off (`Main.cs:50134-50143`).
    /// Vanilla key `"WaveQuality"` (`Put` `:4162`), load-clamped to 0..=3
    /// (`:4438-4445`).
    pub wave_quality: u8,
    /// `Main.UseScreenShake` (`Main.cs:443`, default true): the
    /// "Screen Shake" row (`Main.cs:50150-50155`). Vanilla key
    /// `"UseScreenShake"` (`Put` `:4218`, `Get` `:4552`).
    pub use_screen_shake: bool,
    /// `Main.FlashyEffectsWorld` (`Main.cs:445`, default true): the
    /// "Thunder Effects" row (`Main.cs:50157-50162`). Vanilla key
    /// `"FlashyEffectsWorld"` (`Put` `:4215`, `Get` `:4350`).
    pub flashy_effects_world: bool,
    /// `Main.ReversedUpDownArmorSetBonuses` (`Main.cs:276`, a plain static:
    /// default false): the "Activate Set Bonuses" row of menuMode 1127
    /// (`Main.cs:50647-50656`). Vanilla key `"ReverseUpDownForArmorSetBonuses"`
    /// (`Put` `:4145`, `Get` `:4424`).
    pub reversed_armor_bonuses: bool,
    /// `ItemSlot.Options.DisableLeftShiftTrashCan` (`ItemSlot.cs:28`, default
    /// true): the menuMode 1127
    /// "Quick Trash" row's Left Control state (`Main.cs:50656-50687`). Vanilla
    /// key `"DisableLeftShiftTrashCan"` (`Put` `:4141`, `Get` `:4416`).
    pub disable_left_shift_trash: bool,
    /// `ItemSlot.Options.DisableQuickTrash` (`ItemSlot.cs:30`, default false):
    /// the same row's Disabled state. Vanilla key
    /// `"DisableQuickTrash"` (`Put` `:4142`, `Get` `:4420`).
    pub quick_trash: bool,
    /// `Main.cFavoriteKey` / `Main.FavoriteKey` (`Main.cs:2189` seed
    /// `"LeftAlt"`, `:2245` seed `Keys.LeftAlt`): the raw
    /// `"KeyFavoriteModifier"` config string (`Put` `Main.cs:4382`, `Get` +
    /// `Enum.TryParse<Keys>` `:4616-4619`, where an unparseable name leaves
    /// `FavoriteKey` at its `Keys.LeftAlt` seed). The live key is
    /// `input_map::parse_key(&favorite_key)` with the `AltLeft` fallback
    /// (`app/clicks.rs` `favorite_key_held`; `lang.rs`
    /// `InputTriggerUI_FavoriteItem`).
    pub favorite_key: String,
    /// `PlayerResourceSetsManager._activeSetConfigKey`: the health/mana style
    /// of the menuMode 1112 "Health and Mana Style" row
    /// (`Main.cs:49948-49952`). Vanilla key `"PlayerResourcesSet"`
    /// (`Put` `PlayerResourceSetsManager.cs:37`, `Get` `:28` — default
    /// `"New"`); the port's default is the same `"New"`.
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
    /// `"PortraitPreference"` (`Put` `:4220`, `Get` `:4551`). Raw `int`.
    pub portrait_preference: i32,
    /// `BigProgressBarSystem.ShowText` (`BigProgressBarSystem.cs:42`): the
    /// menuMode 1112 "Boss Health Bar Numbers" row (`Main.cs:49967-49971`).
    /// The default is **true** — the static constructor sets it
    /// (`BigProgressBarSystem.cs:42`), so the field's `false` never shows.
    /// Vanilla key `"ShowBossBarHealthText"` (`Put` `:153`, `Get` `:158`).
    /// Stored only: P4's boss bar draws the numbers unconditionally.
    pub boss_bar_text: bool,
    /// `Main.FlashyEffectsInterface` (`Main.cs:447`, default true): the
    /// menuMode 1112 "Inventory Effects" row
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
    /// `Player.Settings.ShowLoadoutShareHint` (`Player.cs:368`, static-ctor
    /// default **true**): the "Alt+click to share an item across
    /// loadouts" tooltip hint. `ToggleLoadoutShare`'s turn-ON arm calls
    /// `DisableLoadoutShareHint` (`ItemSlot.cs:886` → `Player.cs:394-401`),
    /// which clears it and re-saves the config. Persisted under
    /// `"ShowLoadoutShareHint"` (`Put` `Main.cs:4470`, `Get` `:4810`). The
    /// hint LINE itself (`Main.cs:21312-21316`) rides the tooltip lane.
    pub show_loadout_share_hint: bool,
    /// `Main.cUp`..`Main.cMount` (`Main.cs:2161-2187`): the 14 gameplay
    /// binds of the menuMode 27 list, in the **UI row order** the screen prints
    /// and `Main.setKey` writes back (`cUp, cDown, cLeft, cRight, ...`,
    /// `Main.cs:50505-50520`'s `array11`) — not the static seed's declaration
    /// order (`Main.cs:2161-2187` assigns `cUp, cLeft, cDown, cRight`); see
    /// [`crate::input_map`], whose `Action::ALL` carries this order.
    ///
    /// Vanilla keeps them as plain strings. A **pre-1.3** (`<= 162`) config's
    /// `Key*` rows are read back by `Main.LoadSettings` (`Main.cs:4838-4879`)
    /// into `PlayerInput.CurrentProfile`'s `KeyStatus` table
    /// (`:4860-4879`); a current config loads binds from `input profiles.json`
    /// via `PlayerInput.Load()` (`:4881`). The port reads/writes the same names
    /// so a vanilla config round-trips. See [`crate::input_map`] for the lookups.
    pub keybinds: [String; crate::input_map::BIND_COUNT],
    /// `Main.cMapStyle`..`Main.cMapAlphaDown` (`Main.cs:2233-2243`): the 6
    /// map binds of the menuMode 272727 list (`:4596-4600`).
    pub map_binds: [String; crate::input_map::MAP_BIND_COUNT],
    /// A08-0073 — the raw `LastLaunchedVersion` `Main.LoadSettings` read
    /// (`Main.cs:4539`, before `load_from` rewrites the file to 329): gates
    /// the pre-1.3 `Key*` profile seed (`:4838-4880`) and
    /// `PlayerInput.ManageVersion_1_3` (`:4882-4891`). 0 for a missing,
    /// unreadable or line-walk config (`currentValue = 0`), like the C#.
    pub(crate) last_launched_version: i32,
    /// A08-0073 — which of the 20 `config.json` `Key*` rows (`Main.cs:4840-4859`,
    /// `Action::CONFIG_KEYS` then `MapAction::CONFIG_KEYS` order) were present
    /// with a string-convertible scalar value: `ManageVersion_1_3`
    /// (`PlayerInput.cs:850`) only writes rows `configuration.Get(key, ref
    /// null)` returned non-null (`Preferences.Get<string>`, `IO/Preferences.cs:193-229`).
    pub(crate) legacy_key_rows_present: [bool; 20],
    /// `Main._needsLanguageSelect` (`Main.cs:2453`, initialised **true**):
    /// `LoadSettings` sets it to `!configuration.Contains("Language")`
    /// (`:4592`) — a config without the key has to show the first-run language
    /// picker before the title (`:10941`, menuMode 1212 = `Page::LanguageInitial`).
    /// Derived from the file on load and never persisted (`SaveSettings` does
    /// not `Put` it), so [`Settings::parse`] leaves this field alone and only
    /// [`Settings::load`]'s whole-file pass sets it. `App::new` seeds
    /// `Page::LanguageInitial` from it (`app/mod.rs`) and the pick clears it
    /// (`menu/actions.rs`).
    pub needs_language_select: bool,
    /// `Main.titleMusicStyle` (`Main.cs:2371`, default `Current`): the
    /// `"TitleMusic"` option (`Put` `:4421`, `Get` `:4767`). The menu tail
    /// picks the title track from it (`Main.cs:12758-12784`).
    pub title_music_style: crate::audio::TitleMusicStyle,
    /// `Main.titleMusicStyleRandom` (`Main.cs:2373`): the once-per-load
    /// `Next(3)` pick when `title_music_style == Random` (`:4770-4773`).
    /// Not persisted; recomputed by [`Settings::parse`].
    pub title_music_random: crate::audio::TitleMusicStyle,
    /// `Main._lastLoadedPacks` / `SaveResourcePacks` (`Main.cs:6806-6821`):
    /// the `"ResourcePacks"` config array — one `{FileName, Enabled,
    /// SortingOrder}` entry per pack (`ResourcePackList.ToJson`,
    /// `IO/ResourcePackList.cs:47-53`). The selection menu's Back writes
    /// the live list here (`ApplyListChanges` + `Main.SaveSettings`,
    /// `UIResourcePackSelectionMenu.cs:476-488`). Kept as raw JSON: the
    /// line-based [`Settings::parse`] cannot walk an array, so [`load`]
    /// extracts it from the whole file and [`to_json`] writes it compact
    /// on one line (docs/ANALYSIS.md "The Workshop/ResourcePack screens").
    pub resource_packs: serde_json::Value,
    /// `SecretSeedsTracker.GetStringsToSave` / `SetstringsFromConfig`
    /// (`Main.cs:4472`/`:4816`, `SecretSeedsTracker.cs:16-19,57-60`): the
    /// `"SecretSeeds"` config array — every seed's
    /// `TextThatWasUsedToUnlock`, i.e. the rows the Advanced tab's secret-seed
    /// list keeps offering after a restart (`SeedsForInterface`,
    /// `SecretSeedsTracker.cs:21-40`). `SecretSeed.Enable` appends through
    /// `AddSeedToTrack` + `Main.SaveSettings` (`WorldGen.cs:510-519`) and
    /// `Disable` never removes (`:527-534`). A JSON array, so [`load`]
    /// extracts it whole and [`to_json`] writes it compact on one line.
    pub secret_seeds: Vec<String>,
    /// Unmodelled `config.json` entries loaded from the file — the vanilla
    /// `SaveSettings` keys this port has no field for (`UPnPEnabled`,
    /// `ClientUUID`, `Support4K`, `DisplayScreen`, `CraftingControlMode`, …,
    /// `Main.cs:4364-4472`) plus any hand-added key. Kept verbatim and merged
    /// back by [`Settings::to_json`], so a save never drops them from a file a
    /// vanilla install also reads. Empty for a fresh default.
    pub extra_config: serde_json::Map<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "en-US".to_string(),
            auto_save: true,
            auto_pause: false,
            // `Main.WorldRollingBackupsCountToKeep = 2` (`Main.cs:1206`).
            world_rollbacks_to_keep: 2,
            // `Main.teamNamePlateDistance = 2000` (`Main.cs:1762`).
            team_nameplate_distance: 2000,
            // `Main.multiplayerNPCSmoothingRange = 300` (`Main.cs:1764`).
            multiplayer_npc_smoothing_range: 300,
            // The display statics: `Main.startFullscreen` is a plain bool
            // (default false, `Main.cs:2331`), `screenMaximized`/`screenBorderless`
            // are true (`Main.cs:1756`/`:1758`). C# initialises the pending
            // resolution to 800x600 (`Main.cs:2009-2011`), seeds it from the
            // live `graphics.PreferredBackBufferWidth/Height`
            // (`Main.cs:4572-4575`) and, on the default borderless boot,
            // `SetDisplayModeAsBorderless` replaces it with the monitor bounds
            // (`Main.cs:53722-53724`). The port has no live backbuffer before
            // the window exists, so 1600x900 is only its headless boot-window
            // placeholder; after the window is created `app/loop.rs::resumed`
            // runs `ui::ingame_options::sync_display`, which applies the saved
            // pair / borderless monitor bounds (c2279) into this pair.
            fullscreen: false,
            window_maximized: true,
            window_borderless: true,
            display_width: 1600,
            display_height: 900,
            map_enabled: true,
            hide_password: false,
            // `Main.SettingPlayWhenUnfocused = false` (`Main.cs:270`).
            play_when_unfocused: false,
            // `Main.ThrottleWhenInactive = true` (`Main.cs:2275`).
            throttle_when_inactive: true,
            pickup_text: true,
            // `Main.invasionProgressMode = 2` (`Main.cs:2029`) — the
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
            // `Main.FrameSkipMode = FrameSkipMode.Subtle` (`Main.cs:2271`), i.e.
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
            // `Main.shouldSetDefaultUIScale = true` (`Main.cs:2323`) — the
            // fresh-install state before the first `TryPickingDefaultUIScale`.
            reset_default_ui_scale: true,
            // `Main.musicVolume = 1f` (`Main.cs:1456`), `Main.ambientVolume =
            // 1f` (`:1458`), `Main.soundVolume = 1f` (`:1460`) — the
            // `static Main()` values, not the 0.75 the port used before.
            music_volume: 1.0,
            sound_volume: 1.0,
            ambient_volume: 1.0,
            // `Main.titleMusicStyle = TitleMusicStyle.Current` (`Main.cs:2371`),
            // `titleMusicStyleRandom = TitleMusicStyle.Current` (`:2373`).
            title_music_style: crate::audio::TitleMusicStyle::Current,
            title_music_random: crate::audio::TitleMusicStyle::Current,
            map_scale: 1.0,
            minimap_frame: "Default".to_string(),
            mouse_color: [255, 50, 95, 255],      // Main.cs:2251
            mouse_border_color: [64, 64, 64, 64], // Main.cs:278
            // The same seed `LoadSettings` applies to the two `ColorSlidersSet`
            // statics after the reads (`Main.cs:4892-4894`): `SetHSL(color)`,
            // plus the border set's `Alpha = A / 255f`.
            mouse_color_sliders: ColorSlidersSet::from_rgb([255, 50, 95, 255]),
            mouse_border_color_sliders: ColorSlidersSet::from_color([64, 64, 64, 64]),
            smart_cursor_toggle: true,            // Main.cs:2191
            smart_axe_first: false,               // Player.cs:334
            smart_blocks: false,                  // Player.cs:331
            smart_doors: 2,                       // DoorOpeningHelper.cs:216 (EnabledForEverything)
            hover_control: 0,                     // Player.cs:407 (Hold)
            dash_control: 0,                      // Player.cs:366 (AllowDoubleTap)
            glyph_style: crate::input_profiles::DEFAULT_GLYPH_STYLE, // Main.cs:4621 (-1)
            auto_reuse_all: false,                // Main.cs:264
            lock_on_priority: 2,                  // Main.cs:4496-4505
            use_storm_effects: true,              // Main.cs:437
            foreground_sunlight: true,            // Main.cs:441
            use_heat_distortion: true,            // Main.cs:439
            wave_quality: 3,                      // Main.cs:435
            use_screen_shake: true,               // Main.cs:443
            flashy_effects_world: true,           // Main.cs:445
            reversed_armor_bonuses: false,        // Main.cs:276
            disable_left_shift_trash: true,       // ItemSlot.cs:28
            quick_trash: false,                   // ItemSlot.cs:30
            favorite_key: "LeftAlt".into(),       // Main.cs:2189,2245
            resource_sets: "New".to_string(), // PlayerResourceSetsManager.cs:28 (missing key -> "New")
            portrait_preference: 0,               // Main.cs:2331 (Detailed)
            boss_bar_text: true,                  // BigProgressBarSystem.cs:42
            flashy_effects_interface: true,       // Main.cs:447
            opaque_tooltip_box: true,             // Main.cs:272
            // `Player.Settings.ShowLoadoutShareHint = true` (static ctor,
            // `Player.cs:368`).
            show_loadout_share_hint: true,
            keybinds: crate::input_map::default_binds(),
            map_binds: crate::input_map::default_map_binds(),
            // A08-0073 — a fresh/missing config reads as `currentValue = 0`
            // (`Main.cs:4538-4539`) with no `Key*` rows present.
            last_launched_version: 0,
            legacy_key_rows_present: [false; 20],
            // `Main._needsLanguageSelect` starts `true` (`Main.cs:2453`); a
            // loaded file clears it when it carries a `"Language"` key (`:4592`).
            needs_language_select: true,
            // `prefs.Get("ResourcePacks", new JArray())` (`Main.cs:6810`).
            resource_packs: serde_json::Value::Array(vec![]),
            // `SecretSeedsTracker._seedsForConfig` starts empty
            // (`SecretSeedsTracker.cs:8`); `PrepareInterface` fills it from the
            // config only once something unlocked (`:21-40`).
            secret_seeds: Vec::new(),
            extra_config: serde_json::Map::new(),
        }
    }
}

impl Settings {
    /// `Documents/My Games/Terrustaria/config.json` — the game root, not `Worlds/`,
    /// matching `Main.SaveSettings`' location in the original.
    ///
    /// Under `cfg(test)` the path is a per-process temp directory instead:
    /// headless tests drive the production save paths (`Settings::save`,
    /// `IngameOptions::close`, `signs::open_sign`), which must never overwrite
    /// the user's real `config.json` / `input profiles.json`
    /// (`input_profiles::path()` derives from this one).
    pub fn path() -> Option<PathBuf> {
        #[cfg(test)]
        {
            Some(
                std::env::temp_dir()
                    .join(format!("terrustaria-test-{}", std::process::id()))
                    .join("config.json"),
            )
        }
        #[cfg(not(test))]
        {
            tr_core::save::default_world_dir()
                .and_then(|d| d.parent().map(|root| root.join("config.json")))
        }
    }

    /// `Main.UIScale`'s *used* value: the setter clamps the wanted value down to
    /// `UIScaleMax` and never below it (`Main.cs:2761-2771`). See
    /// [`ui_scale_max`].
    pub fn applied_ui_scale(&self, real_screen_w: f32, real_screen_h: f32) -> f32 {
        self.ui_scale
            .min(ui_scale_max(real_screen_w, real_screen_h))
    }

    /// `Main.TryPickingDefaultUIScale` (`Main.cs:4509-4518`): the boot pick that
    /// replaces a stored `"UIScale"` when `Main.shouldSetDefaultUIScale` is set
    /// — a fresh install (`:2323`) or a config that asked for a reset
    /// (`"ResetDefaultUIScale": true`, `:4547`). The pick is
    /// `displayHeight / 1080f * 1.1f`, cleared afterwards; it lands on the
    /// **wanted** scale (`:4513-4518`), so the `UIScaleMax` clamp stays in
    /// [`Settings::applied_ui_scale`] (`:2764-2768`, applied at `:4746-4750`).
    /// `startFullscreen` skips the whole pick (`:4577-4585`).
    ///
    /// `Settings` cannot see the boot display, so the caller runs this once
    /// before it applies the loaded [`ui_scale`](Self::ui_scale) — the boot
    /// call sits in `main.rs` after `Settings::load()`. `main.rs`'s
    /// `ui_scale_pick_height` supplies the actual boot height the C# reads:
    /// the primary monitor height for a borderless boot
    /// (`SetDisplayModeAsBorderless`, `Main.cs:53722-53725`) and the saved
    /// `DisplayHeight` for a plain windowed boot (`Main.cs:4583-4584`).
    pub fn try_picking_default_ui_scale(&mut self, display_height: f32) {
        if self.reset_default_ui_scale {
            self.ui_scale = display_height / 1080.0 * 1.1;
            self.reset_default_ui_scale = false;
        }
    }

    /// The `Main.mouseColorSlider` / `Main.mouseBorderColorSlider` set
    /// (`Main.cs:2247-2249`); `border` picks the second.
    #[allow(dead_code)] // the `ui::ingame_options` colour bars delegate here next
    pub fn color_sliders(&self, border: bool) -> &ColorSlidersSet {
        if border {
            &self.mouse_border_color_sliders
        } else {
            &self.mouse_color_sliders
        }
    }

    /// The same set, mutable, *without* the `SetHSL` + `GetColor` commit
    /// (`IngameOptions.cs:1219-1220`, `:1379-1381`); use
    /// [`Settings::set_color_slider_value`] to write one channel and re-derive
    /// the colour.
    #[allow(dead_code)] // the `ui::ingame_options` colour bars delegate here next
    pub fn color_sliders_mut(&mut self, border: bool) -> &mut ColorSlidersSet {
        if border {
            &mut self.mouse_border_color_sliders
        } else {
            &mut self.mouse_color_sliders
        }
    }

    /// One raw `0..1` float channel of a set — `ColorSlidersSet.GetHSLVector`
    /// (`ColorSlidersSet.cs:37-40`) plus the `Alpha` field (`:13`). This is the
    /// HSL source the colour bars draw from (`IngameOptions.cs:1100`, `:1225`)
    /// and the drop-in replacement for the `rgb_to_hsl(mouse_color)` read in
    /// `ui/ingame_options.rs`'s `color_bar_value`.
    #[allow(dead_code)] // the `ui::ingame_options` colour bars delegate here next
    pub fn color_slider_value(&self, border: bool, channel: ColorSliderChannel) -> f32 {
        let set = self.color_sliders(border);
        match channel {
            ColorSliderChannel::Hue => set.hue,
            ColorSliderChannel::Saturation => set.saturation,
            ColorSliderChannel::Luminance => set.luminance,
            ColorSliderChannel::Alpha => set.alpha,
        }
    }

    /// `hSLVector.X/Y/Z = x; slider.SetHSL(hSLVector); Main.mouseColor =
    /// slider.GetColor();` (`IngameOptions.cs:1124`/`:1160`/`:1197`/`:1252`/
    /// `:1288`/`:1324`, `:1219-1220`; the border twin at `:1379-1381`): write
    /// one float channel of the set and re-derive that colour from it. The
    /// cursor colour keeps alpha 255 (`GetColor` with the untouched `Alpha =
    /// 1f`), the border colour's alpha rides its own bar (`ColorSlidersSet.cs:33`).
    ///
    /// The bar-fraction mapping (`x * 0.85f + 0.15f`, the `0.15f` luminance
    /// floor, `:1170`/`:1188-1191`) stays at the call site — the set stores the
    /// raw channel, like the C# vector.
    #[allow(dead_code)] // the `ui::ingame_options` colour bars delegate here next
    pub fn set_color_slider_value(
        &mut self,
        border: bool,
        channel: ColorSliderChannel,
        v: f32,
    ) {
        let color = {
            let set = self.color_sliders_mut(border);
            match channel {
                ColorSliderChannel::Hue => set.hue = v,
                ColorSliderChannel::Saturation => set.saturation = v,
                ColorSliderChannel::Luminance => set.luminance = v,
                ColorSliderChannel::Alpha => set.alpha = v,
            }
            set.color()
        };
        if border {
            self.mouse_border_color = color;
        } else {
            // `GetColor`'s `A` is the set's `Alpha`, untouched at 1f for the
            // cursor set, so the stored cursor colour stays opaque.
            self.mouse_color = [color[0], color[1], color[2], 255];
        }
    }

    /// Re-seed both sets from the stored colours — `LoadSettings`'s pair
    /// (`Main.cs:4892-4894`) and the legacy menu-mode re-seeds
    /// (`mouseColorSlider.SetHSL(mouseColor)`, `:51628`, `:51695`). Needed
    /// whenever the bytes are assigned directly (`menu/mod.rs`'s
    /// `draw_color_screen_chrome` copies `sel_color` in, `Main.cs:50324`/`:50346`),
    /// so the float state never drifts from `mouse_color`/`mouse_border_color`.
    #[allow(dead_code)] // the legacy colour screens re-seed through it next
    pub fn reseed_color_sliders(&mut self) {
        self.mouse_color_sliders = ColorSlidersSet::from_rgb(self.mouse_color);
        self.mouse_border_color_sliders = ColorSlidersSet::from_color(self.mouse_border_color);
    }

    pub fn load() -> Self {
        match Self::path() {
            Some(path) => Self::load_from(&path),
            None => Self::default(),
        }
    }

    /// [`Self::load`] for an explicit file (the test seam): a missing or
    /// unreadable file is the default, like the empty-`Preferences` arm.
    /// A readable file whose `LastLaunchedVersion` is not `329` is rewritten
    /// in place after the read — `LoadSettings` ends with
    /// `if (currentValue != 329) { SaveSettings(); }` (`Main.cs:4895-4898`) —
    /// so old configs are migrated to v329 immediately and a malformed file's
    /// defaults are saved over it (`Preferences.Load`'s `catch` leaves the
    /// empty data, `IO/Preferences.cs:105-108`, and `currentValue` stays 0).
    fn load_from(path: &std::path::Path) -> Self {
        // A09-0190 / `File.ReadAllText` (`IO/Preferences.cs:78`): the bytes are
        // decoded by their BOM (UTF-8 / UTF-16 LE/BE / UTF-32 LE/BE), no-BOM
        // bytes fall back to UTF-8 with .NET's U+FFFD replacement; a kept
        // UTF-8 U+FEFF would make `serde_json` reject the whole document.
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = decode_config_text(&bytes);
                let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                let parsed = serde_json::from_str::<serde_json::Value>(text);
                let me = match &parsed {
                    Ok(v) => Self::from_config_value(v),
                    Err(_) => Self::default(),
                };
                let version = parsed
                    .as_ref()
                    .map(last_launched_version_from_value)
                    .unwrap_or(0);
                if version != 329 {
                    // `SaveSettings()` (`Main.cs:4897`): best-effort, like the
                    // C# call which never inspects Preferences.Save's boolean.
                    let _ = me.save_to(path);
                }
                me
            }
            Err(_) => {
                // `Preferences.Load` returns false for a missing/unreadable file
                // (`IO/Preferences.cs:70-73`), leaving `currentValue` 0, so
                // `LoadSettings` still calls `SaveSettings()` (`Main.cs:4895-4898`).
                let me = Self::default();
                let _ = me.save_to(path);
                me
            }
        }
    }

    /// One loaded `config.json`: the line walk plus the whole-file keys.
    ///
    /// `Preferences.Load` (`Terraria/IO/Preferences.cs:64-108`) deserialises the
    /// file in a `try` and, on any exception, returns `false` with `_data` left
    /// empty — `LoadSettings` ignores that boolean, so a malformed file leaves
    /// **every** option at its default. The port mirrors that: a file the JSON
    /// reader rejects is not partially applied, it is ignored wholesale.
    /// Reader for the whole-file tests (the production path is [`Self::load_from`],
    /// which needs the parsed `Value` for the v329 migration check as well).
    #[cfg(test)]
    fn from_config_text(text: &str) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        match serde_json::from_str::<serde_json::Value>(text) {
            Ok(v) => Self::from_config_value(&v),
            Err(_) => Self::default(),
        }
    }

    /// The whole-file pass over an already parsed `serde_json::Value` (shared
    /// with [`Self::load_from`]'s `LastLaunchedVersion` migration check, so the
    /// document is parsed once).
    ///
    /// `Preferences.Load` (`Terraria/IO/Preferences.cs:78-79`) reads the whole
    /// text into `JsonConvert.DeserializeObject<Dictionary<string, object>>`
    /// and `Preferences.Get` indexes that dictionary by key, so any JSON
    /// whitespace layout is accepted — including a single-line compact
    /// document. The line walk therefore runs over one canonical `Key: value`
    /// line per top-level entry rebuilt from the parsed value, not over the
    /// raw file bytes.
    fn from_config_value(v: &serde_json::Value) -> Self {
        let mut me = Self::parse_lines(&value_lines(v));
        // `LoadResourcePacks` (`Main.cs:6806-6811`): `prefs.Get("ResourcePacks",
        // new JArray())`. The line-based [`Self::parse`] cannot walk a JSON
        // array, so the whole-file parse extracts it here; a non-array value
        // keeps the empty default (the `Get` fallback).
        me.resource_packs = resource_packs_from_value(v);
        // `SecretSeedsTracker.SetstringsFromConfig` (`Main.cs:4816`): the
        // `"SecretSeeds"` array feeds `PrepareInterface`'s row list
        // (`SecretSeedsTracker.cs:16-40`); a missing/non-array key keeps the
        // empty default.
        me.secret_seeds = secret_seeds_from_value(v);
        // Keep the top-level entries the port does not model (the ~24 vanilla
        // `SaveSettings` keys without a port field) verbatim for the write-back.
        me.extra_config = extra_config_from_value(v);
        // `_needsLanguageSelect = !configuration.Contains("Language")`
        // (`Main.cs:4592`): key presence, not a usable value, decides it.
        me.needs_language_select = v.get("Language").is_none();
        // A08-0073 — the version `LoadSettings` read (`Main.cs:4539`) and the
        // `Key*` row presence behind the pre-1.3 input-profile migration
        // (`:4838-4891`, `PlayerInput.cs:820-856`).
        me.last_launched_version = last_launched_version_from_value(v);
        me.legacy_key_rows_present = legacy_key_rows_presence_from_value(v);
        me
    }

    /// Reads the `config.json` subset this port stores. Unknown keys are ignored and
    /// missing keys keep their default.
    ///
    /// Two spellings are accepted for the twelve keys this port renamed during
    /// the parity pass (`HidePassword`→`HidePasswords` `Main.cs:4416` plus the
    /// eleven `SaveSettings` renames `:4366-4470`). C# reads only the vanilla
    /// key, so whenever both spellings appear in one hand-edited file the
    /// vanilla key wins regardless of line order (`alias_vanilla_key`); the
    /// alias is applied only when the vanilla key is absent, and the writer
    /// emits only the vanilla spelling.
    /// None of the legacy spellings exists in the decompiled source
    /// (grep-verified), so the alias set is purely the restore path for the
    /// port's own configs.
    ///
    /// Boolean tokens follow `Preferences.Get<bool>`
    /// (`Terraria/IO/Preferences.cs:193-224`): a JSON `true`/`false` is taken
    /// as-is, a number is `!= 0`, a `"true"`/`"True"` string converts through
    /// `Convert.ToBoolean`, and a `null`/unconvertible token keeps the field's
    /// current value (the C# `try`/`catch` default arm). Each arm passes the
    /// field itself as that default, so a dirty file cannot reset a
    /// `true`-defaulting option (`craft_from_nearby_chests`, `blood`, …).
    pub fn parse(text: &str) -> Self {
        // `Preferences.Load` (`IO/Preferences.cs:78-79`) deserialises the whole
        // document; a valid JSON document is therefore parsed layout-agnostically
        // (a compact one-line file works too), while raw `Key: value` lines that
        // are not a JSON document fall through to the line walk.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        match serde_json::from_str::<serde_json::Value>(text) {
            Ok(v) => Self::from_config_value(&v),
            Err(_) => Self::parse_lines(text),
        }
    }

    fn parse_lines(text: &str) -> Self {
        let mut me = Self::default();
        // `LoadSettings` reads `LastLaunchedVersion` first (`Main.cs:4539`) and
        // gates a block of display/audio/quality/lighting/zoom reads on
        // `currentValue >= 219` (`:4541-4551`): a pre-1.4 file's stored values
        // for those keys are deliberately ignored and re-derived from the live
        // device. The gate must not depend on line order, so the version is
        // pre-scanned; `<= 162` also enables the pre-1.3 colour/`ThickMouseEdges`
        // block (`:4824-4837`).
        let last_launched_version = text
            .lines()
            .rev()
            .find_map(|line| {
                let (key, value) = line.trim().trim_end_matches(',').split_once(':')?;
                (key.trim().trim_matches('"') == "LastLaunchedVersion").then_some(value)
            })
            .and_then(pref_num_opt::<i32>)
            .unwrap_or(0);
        // `bool flag = currentValue < 219` (`Main.cs:4540-4544`).
        let legacy_pre_219 = last_launched_version < 219;
        let mut legacy_thick_mouse = false;
        // `uint currentValue10 = 0u` (`Main.cs:4827`): the pre-1.3 packed
        // colour seed is 0, so a missing/unconvertible key zeroes the border.
        let mut legacy_packed_color: u32 = 0;
        let mut legacy_mouse_rgb: [Option<u8>; 3] = [None, None, None];
        let mut legacy_parallax: Option<f32> = None;
        let mut background_parallax_seen = false;
        let mut frame_skip_mode_seen = false;
        // The one-line dict arms (`"MouseColor": {"R": …}`) and the
        // Json.NET-indented multi-line form both have to read: `Preferences`
        // saves with `Formatting.Indented` (`IO/Preferences.cs:49-52`), so a
        // real vanilla `config.json` puts each colour channel on its own line.
        // `Some(border)` means we are inside `MouseColor` (false) or
        // `MouseBorderColor` (true); `color_channels` buffers the four raw
        // channel tokens until the closing `}` so the dict is applied
        // atomically, like the C# `Dictionary<string, byte>` deserialisation
        // (`Main.cs:4704-4735`, `IO/Preferences.cs:205-222`).
        let mut color_dict: Option<bool> = None;
        let mut color_channels: [Option<&str>; 4] = [None; 4];
        // Unknown keys of an indented colour object still have to convert to a
        // `byte` (`Dictionary<string, byte>`, `Main.cs:4704-4735`); a later
        // duplicate replaces the earlier value (last-wins, `IO/Preferences.cs:78-79`).
        let mut color_other: Vec<(&str, &str)> = Vec::new();
        // `Preferences.Load` deserialises the whole document into a
        // `Dictionary<string, object>` (`IO/Preferences.cs:78-79`): a repeated
        // JSON key keeps the **last** value, and `LoadSettings` then reads each
        // key exactly once, so a failed `Convert.ChangeType` keeps the field's
        // static default rather than an earlier line's value (`Get`'s
        // `defaultValue` is the current field, `IO/Preferences.cs:193-224`).
        // Precompute the last occurrence of each top-level key (channel lines
        // inside an indented colour dict are skipped, like the walk below) and
        // apply only that occurrence.
        let lines: Vec<&str> = text.lines().collect();
        let mut last_line_of: std::collections::HashMap<&str, usize> =
            std::collections::HashMap::new();
        {
            let mut in_color_dict = false;
            for (idx, raw) in lines.iter().enumerate() {
                let line = raw.trim().trim_end_matches(',');
                if in_color_dict {
                    if line.starts_with('}') || line.ends_with('}') {
                        in_color_dict = false;
                    }
                    continue;
                }
                let Some((key, value)) = line.split_once(':') else {
                    continue;
                };
                let key = key.trim().trim_matches('"');
                last_line_of.insert(key, idx);
                if value.trim() == "{" {
                    in_color_dict = true;
                }
            }
        }
        for (line_index, raw_line) in lines.iter().enumerate() {
            let line = raw_line.trim().trim_end_matches(',');
            let Some((key, value)) = line.split_once(':') else {
                if let Some(border) = color_dict {
                    if line.starts_with('}') {
                        if color_other.iter().all(|(_, t)| dict_channel_byte(t).is_some()) {
                            apply_buffered_color_channels(&mut me, border, color_channels);
                        }
                        color_dict = None;
                        color_other.clear();
                    }
                }
                continue;
            };
            let key = key.trim().trim_matches('"');
            let value = value.trim();
            if let Some(border) = color_dict {
                let v = value.trim_end_matches(',').trim();
                match key {
                    "R" => color_channels[0] = Some(v),
                    "G" => color_channels[1] = Some(v),
                    "B" => color_channels[2] = Some(v),
                    "A" => color_channels[3] = Some(v),
                    _ => {
                        if let Some(slot) = color_other.iter_mut().find(|pair| pair.0 == key) {
                            slot.1 = v;
                        } else {
                            color_other.push((key, v));
                        }
                    }
                }
                if value.ends_with('}') {
                    if color_other.iter().all(|(_, t)| dict_channel_byte(t).is_some()) {
                        apply_buffered_color_channels(&mut me, border, color_channels);
                    }
                    color_dict = None;
                    color_other.clear();
                }
                continue;
            }
            // `Preferences.Load`'s dictionary keeps the last duplicate
            // (`IO/Preferences.cs:78-79`); skip every earlier occurrence so a
            // failed conversion falls back to the field's default.
            if last_line_of.get(key) != Some(&line_index) {
                continue;
            }
            // C# reads only the vanilla key, so its legacy port alias is
            // applied only when the vanilla key is absent (c21193).
            if alias_vanilla_key(key).is_some_and(|vanilla| last_line_of.contains_key(vanilla)) {
                continue;
            }
            match key {
                "AutoSave" => me.auto_save = pref_bool(value, me.auto_save),
                "AutoPause" => me.auto_pause = pref_bool(value, me.auto_pause),
                // `Main.cs:4374` (`Put`) / `:4686` (`Get`):
                // `configuration.Get("WorldRollbacksToKeep", ref
                // WorldRollingBackupsCountToKeep)` goes through
                // `Preferences.Get<int>` (`IO/Preferences.cs:193-224`):
                // `Convert.ChangeType` rounds a JSON float with
                // `Convert.ToInt32`'s banker's rounding, converts a bool to
                // 1/0 and parses a quoted numeric string; an unconvertible
                // token keeps the field (`ref` default).
                "WorldRollbacksToKeep" => {
                    me.world_rollbacks_to_keep = pref_num::<i32>(value, me.world_rollbacks_to_keep);
                }
                // `Main.cs:4375` (`Put`) / `:4687` (`Get`): `Main.teamNamePlateDistance`.
                "TeamNameplateDistance" => {
                    me.team_nameplate_distance =
                        pref_num::<i32>(value, me.team_nameplate_distance);
                }
                // `Main.cs:4376` (`Put`) / `:4690` (`Get`):
                // `Main.multiplayerNPCSmoothingRange`, read only inside
                // `if (currentValue < 230)` (`:4688-4691`): a modern config
                // keeps the static 300 (`Main.cs:1764`). A09-0191.
                "MultiplayerNPCSmoothingRange" => {
                    if last_launched_version < 230 {
                        me.multiplayer_npc_smoothing_range =
                            pref_num::<i32>(value, me.multiplayer_npc_smoothing_range);
                    }
                }
                // `Main.cs:4383-4385` (`SaveSettings`) / `:4545-4551`
                // (`LoadSettings`): the display block is three bools + two ints.
                // The bools sit inside `if (!flag)` (`currentValue >= 219`), so a
                // pre-1.4 file's stored window state is ignored; the ints are
                // `Preferences.Get`'s `Convert.ChangeType` parse (`:4574-4575`,
                // **not** gated), and a malformed token keeps the default.
                "Fullscreen" => {
                    if !legacy_pre_219 {
                        me.fullscreen = pref_bool(value, me.fullscreen)
                    }
                }
                "WindowMaximized" => {
                    if !legacy_pre_219 {
                        me.window_maximized = pref_bool(value, me.window_maximized)
                    }
                }
                "WindowBorderless" => {
                    if !legacy_pre_219 {
                        me.window_borderless = pref_bool(value, me.window_borderless)
                    }
                }
                "DisplayWidth" => {
                    me.display_width = pref_num::<i32>(value, me.display_width);
                }
                "DisplayHeight" => {
                    me.display_height = pref_num::<i32>(value, me.display_height);
                }
                // `configuration.Put("Language", Language.ActiveCulture.Name)`
                // (`Main.cs:4371`) writes a quoted string, but `LoadSettings`
                // also accepts the legacy integer id (`:4592-4604`):
                // `int.TryParse(text)` (it trims whitespace) → `SetLanguage(int)`
                // → `GameCulture.FromLegacyId`. A non-integer goes through
                // `SetLanguage(string)` → `GameCulture.FromName`
                // (`LanguageManager.cs:61-65`, `GameCulture.cs:62-65`), which
                // matches the twelve registered culture names exactly and falls
                // back to `DefaultCulture` (en-US); `SaveSettings` writes the
                // normalised `Language.ActiveCulture.Name` (`Main.cs:4371`).
                "Language" => {
                    let bare = json_bare_string(value);
                    // `Preferences.Get<string>` (`IO/Preferences.cs:213`) converts a
                    // JSON number through `Convert.ChangeType(double, typeof(string))`,
                    // so `6.0` becomes `"6"` and `int.TryParse` (`Main.cs:4595`)
                    // still sees the legacy id; a quoted token is unchanged.
                    let id_text = if value.trim().starts_with('"') {
                        bare.trim().to_string()
                    } else if let Ok(n) = bare.trim().parse::<f64>() {
                        if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 {
                            format!("{}", n as i64)
                        } else {
                            bare.trim().to_string()
                        }
                    } else {
                        bare.trim().to_string()
                    };
                    me.language = match id_text.parse::<i32>() {
                        Ok(id) => legacy_language_name(id).to_string(),
                        Err(_) => language_from_name(&bare).to_string(),
                    };
                }
                // `LoadSettings` reads this before anything else (`Main.cs:4539`)
                // and treats `currentValue < 219` as a pre-1.4 file; the port
                // pre-scans it above so the gate is order-independent. Stored
                // only to document the value the C# `Put` writes (`:4408`,
                // `curRelease` 329 — `Main.cs:224`); the arm is a no-op.
                "LastLaunchedVersion" => {}
                "MapEnabled" => me.map_enabled = pref_bool(value, me.map_enabled),
                // `configuration.Put("HidePasswords", Main.HidePassword)`
                // (`Main.cs:4416`) and `Get` `:4679`. The port wrote the
                // singular `"HidePassword"` before this pass, so both spellings
                // are read; the vanilla key wins over its alias when both
                // appear and the writer emits only the vanilla name.
                "HidePassword" => me.hide_password = pref_bool(value, me.hide_password),
                "HidePasswords" => me.hide_password = pref_bool(value, me.hide_password),
                // `configuration.Put("PlayWhenUnfocused",
                // Main.SettingPlayWhenUnfocused)` (`Main.cs:4468`, read back at
                // `:4609`). The port's old `"SettingPlayWhenUnfocused"` was its
                // own invention and stays as the alias; the vanilla key wins
                // when both are present.
                "SettingPlayWhenUnfocused" => {
                    me.play_when_unfocused = pref_bool(value, me.play_when_unfocused)
                }
                "PlayWhenUnfocused" => {
                    me.play_when_unfocused = pref_bool(value, me.play_when_unfocused)
                }
                // `configuration.Put("ThrottleWhenInactive", ThrottleWhenInactive)`
                // (`Main.cs:4457`), read back with default true (`:4784`) inside
                // `if (!flag)` (`:4780`): a pre-219 file ignores the key and
                // keeps the static true (`:2275`). A09-0192.
                "ThrottleWhenInactive" => {
                    if !legacy_pre_219 {
                        me.throttle_when_inactive = pref_bool(value, me.throttle_when_inactive)
                    }
                }
                // `configuration.Put("ShowItemText", Main.showItemText)`
                // (`Main.cs:4407`), read back at `:4666`; the port's old key
                // `"PickupText"` was its own invention (vanilla has no such key).
                "ShowItemText" => me.pickup_text = pref_bool(value, me.pickup_text),
                "PickupText" => me.pickup_text = pref_bool(value, me.pickup_text),
                // `configuration.Put("InvasionBarMode", Main.invasionProgressMode)`
                // (`Main.cs:4368`), read back at `:4589`; the port's old key was
                // `"InvasionProgressMode"`. `LoadSettings` reads the int
                // unchecked (no clamp), so any stored int is kept — only
                // `Preferences.Get`'s own parse failure keeps the default.
                "InvasionBarMode" => {
                    me.event_progress = pref_num::<i32>(value, me.event_progress)
                }
                "InvasionProgressMode" => {
                    me.event_progress = pref_num::<i32>(value, me.event_progress)
                }
                "PlacementPreview" => me.placement_preview = pref_bool(value, me.placement_preview),
                "HighlightNewItems" => {
                    me.highlight_new_items = pref_bool(value, me.highlight_new_items)
                }
                "MouseShowBuildingGrid" => me.tile_grid = pref_bool(value, me.tile_grid),
                // `configuration.Put("GamepadDisableInstructionsDisplay",
                // Main.GamepadDisableInstructionsDisplay)` (`Main.cs:4423`),
                // read back at `:4684`. The stored flag is "disable" while this
                // field is "shown" (true prints `menu[242]` "On", `:51300`), so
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
                // (`Main.cs:4664`); the slider only writes 0..=100 (`:51642`),
                // but `LoadSettings` reads the int unchecked — any stored int
                // (negative included) stays as stored, and only the slider/draw
                // consumers clamp.
                "BackgroundParallax" => {
                    if let Some(v) = pref_num_opt::<i32>(value) {
                        me.parallax_scroll = v;
                        background_parallax_seen = true;
                    }
                }
                // The pre-1.3 float (`Main.cs:4662-4665`): the C# derives
                // `bgScroll = (int)((1f - caveParallax) * 500f)` and then lets a
                // `"BackgroundParallax"` key overwrite it, regardless of file
                // order. Applied after the walk (`legacy_parallax`).
                "Parallax" => {
                    legacy_parallax = pref_num_opt::<f32>(value);
                }
                // `FrameSkipMode` is the one load value the C# **does** clamp:
                // `if (< 0) 0; if (> 2) 2` (`Main.cs:4646-4653`), after reading
                // the enum default as its starting value. So a stored `-1`
                // becomes Off (0), not the port default Subtle (2). A token
                // `Convert.ChangeType` rejects leaves the `FrameSkip`-derived
                // value and must **not** mark the mode key seen (`:4644-4654`).
                "FrameSkipMode" => {
                    if let Some(v) = pref_num_opt::<i32>(value) {
                        me.frame_skip = v.clamp(0, 2) as u8;
                        frame_skip_mode_seen = true;
                    }
                }
                // The pre-1.3 bool (`Main.cs:4631-4643`): a key present at all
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
                // `Lighting.Mode = (LightMode)currentValue6` (`Main.cs:4655-4660`),
                // inside the `!flag` block, which would make a 9 an undefined
                // mode. The port instead falls back to the default for anything
                // outside the four C# members (`LightMode.cs:3-9`); a deliberate
                // robustness deviation recorded in docs/ANALYSIS.md (M6-SETTINGS).
                "LightingMode" => {
                    if !legacy_pre_219 {
                        if let Some(v) = light_mode_from_vanilla(pref_u8(value, 0xff)) {
                            me.light_mode = v;
                        }
                    }
                }
                // `configuration.Put("GraphicsQuality", Main.qaStyle)`
                // (`Main.cs:4402`), read back at `:4628` inside `!flag`; the
                // port's old key was `"Quality"`.
                "GraphicsQuality" => {
                    if !legacy_pre_219 {
                        me.quality = pref_num::<i32>(value, me.quality)
                    }
                }
                "Quality" => {
                    if !legacy_pre_219 {
                        me.quality = pref_num::<i32>(value, me.quality)
                    }
                }
                "BackgroundEnabled" => {
                    if !legacy_pre_219 {
                        me.background = pref_bool(value, me.background)
                    }
                }
                // `configuration.Put("GoreVisualsAllowed", ChildSafety.Disabled)`
                // (`Main.cs:4373`), read back at `:4606`; the port's old key was
                // `"BloodAndGore"` (not version-gated).
                "GoreVisualsAllowed" => me.blood = pref_bool(value, me.blood),
                "BloodAndGore" => me.blood = pref_bool(value, me.blood),
                // `configuration.Put("SettingsEnabled_MinersWobble",
                // Main.SettingsEnabled_MinersWobble)` (`Main.cs:4425`), read back
                // at `:4797`; the port's old key was `"MinersWobble"`.
                "SettingsEnabled_MinersWobble" => {
                    me.miners_wobble = pref_bool(value, me.miners_wobble)
                }
                "MinersWobble" => me.miners_wobble = pref_bool(value, me.miners_wobble),
                // `configuration.Put("SettingsEnabled_TilesSwayInWind",
                // Main.SettingsEnabled_TilesSwayInWind)` (`Main.cs:4429`), read
                // back at `:4800`; the port's old key was `"TilesSwayInWind"`.
                "SettingsEnabled_TilesSwayInWind" => {
                    me.tiles_sway = pref_bool(value, me.tiles_sway)
                }
                "TilesSwayInWind" => me.tiles_sway = pref_bool(value, me.tiles_sway),
                // `LoadSettings` stores the persisted zoom unclamped
                // (`Main.cs:4740`); the 1..2 range is applied by the +/- keys
                // (`:16801-16813`) and the draw matrix (`:61999`). The port
                // clamps at its use site (`app/loop.rs:381`). Gated by `!flag`
                // (`:4738`), so a pre-1.4 file keeps 1.0.
                "Zoom" => {
                    if !legacy_pre_219 {
                        me.zoom = pref_num::<f32>(value, me.zoom)
                    }
                }
                // `configuration.Put("UIScale", Main._uiScaleWanted)`
                // (`Main.cs:4452`), read back by `Main.UIScale =
                // configuration.Get("UIScale", GetScaling())` (`:4744`), inside
                // `!flag` (`:4742`). The stored value is the **wanted** scale
                // (the setter clamps only the used value, `:2764-2768`), so it
                // is not clamped here.
                "UIScale" => {
                    if !legacy_pre_219 {
                        me.ui_scale = pref_num::<f32>(value, me.ui_scale)
                    }
                }
                // `configuration.Get("ResetDefaultUIScale", ref
                // shouldSetDefaultUIScale)` (`Main.cs:4547`), inside the
                // `!flag` block: a pre-1.4 file keeps the static `true`
                // (`:2323`) and a current file's stored value is read back.
                "ResetDefaultUIScale" => {
                    if !legacy_pre_219 {
                        me.reset_default_ui_scale =
                            pref_bool(value, me.reset_default_ui_scale)
                    }
                }
                // The audio trio: `configuration.Put("VolumeSound", ...)`,
                // `"VolumeAmbient"` / `"VolumeMusic"` (`Main.cs:4377-4379`), read
                // back at `:4612-4614` inside `!flag` (`:4610`); the port's old
                // keys were `"SoundVolume"`, `"AmbientVolume"`, `"MusicVolume"`
                // (note the swapped order of the noun and "Volume").
                "VolumeSound" => {
                    if !legacy_pre_219 {
                        me.sound_volume = pref_num::<f32>(value, me.sound_volume)
                    }
                }
                "SoundVolume" => {
                    if !legacy_pre_219 {
                        me.sound_volume = pref_num::<f32>(value, me.sound_volume)
                    }
                }
                "VolumeAmbient" => {
                    if !legacy_pre_219 {
                        me.ambient_volume = pref_num::<f32>(value, me.ambient_volume)
                    }
                }
                "AmbientVolume" => {
                    if !legacy_pre_219 {
                        me.ambient_volume = pref_num::<f32>(value, me.ambient_volume)
                    }
                }
                "VolumeMusic" => {
                    if !legacy_pre_219 {
                        me.music_volume = pref_num::<f32>(value, me.music_volume)
                    }
                }
                "MusicVolume" => {
                    if !legacy_pre_219 {
                        me.music_volume = pref_num::<f32>(value, me.music_volume)
                    }
                }
                // `MathHelper.Clamp(configuration.Get("MapScale",
                // InitialMapScale), 0.5f, 1f)` (`Main.cs:4751`) — not gated.
                "MapScale" => me.map_scale = pref_num::<f32>(value, me.map_scale).clamp(0.5, 1.0),
                "MinimapFrame" => {
                    // `MinimapFrameManager.Configuration_OnLoad` reads the key
                    // (`MinimapFrameManager.cs:13`); `SelectionHolder`
                    // `SetActiveMinimapFromLoadedConfigKey`/`SetActiveFrame`
                    // resolves an unknown name to `Options.Values.First()`
                    // (`SelectionHolder.cs:67-88`) and stores that canonical
                    // key back into `ActiveSelectionConfigKey`, so a later
                    // `Configuration_Save` writes `"Default"` (the first
                    // `CreateAndAdd`, `MinimapFrameManager.cs:34-42`).
                    let bare = json_bare_string(value);
                    me.minimap_frame =
                        if crate::menu::MINIMAP_FRAME_KEYS.contains(&bare.as_str()) {
                            bare
                        } else {
                            crate::menu::MINIMAP_FRAME_KEYS[0].to_string()
                        };
                }
                // `configuration.Put("MouseColor", ...)` (`Main.cs:4436-4441`)
                // is an R/G/B dict; `LoadSettings` reads the entries
                // individually and leaves the alpha alone (`:4704-4718`). A
                // `Preferences`-saved file is Json.NET-indented, so `value` may
                // be just `{` and the channels arrive on the following lines
                // (`color_dict` above). The whole dict is deserialised as
                // `Dictionary<string, byte>`: one bad channel rejects every
                // channel (`:4704-4717`, `IO/Preferences.cs:205-222`).
                "MouseColor" => {
                    if value == "{" {
                        color_dict = Some(false);
                        color_channels = [None; 4];
                        color_other.clear();
                    } else if let Some(channels) = dict_channels(value) {
                        apply_color_channels(&mut me, false, channels);
                    }
                }
                // The `"MouseBorderColor"` twin, with an `A` byte
                // (`Main.cs:4442-4448`, `:4719-4735`).
                "MouseBorderColor" => {
                    if value == "{" {
                        color_dict = Some(true);
                        color_channels = [None; 4];
                        color_other.clear();
                    } else if let Some(channels) = dict_channels(value) {
                        apply_color_channels(&mut me, true, channels);
                    }
                }
                // The pre-1.3 `ThickMouseEdges` block (`Main.cs:4824-4837`):
                // only read for a file at version <= 162. `PackedValue` is the
                // XNA RGBA layout (R in the low byte) and the later
                // `MouseColorR/G/B` entries override the *cursor* colour, not
                // the border colour. Stored here and applied after the walk so
                // the version gate is independent of key order.
                "ThickMouseEdges" => legacy_thick_mouse = pref_bool(value, false),
                "ThickMouseEdgesPackedColor" => {
                    // `uint currentValue10 = 0u; configuration.Get(
                    // "ThickMouseEdgesPackedColor", ref currentValue10)`
                    // (`Main.cs:4827-4831`): a quoted numeric string converts
                    // through `Convert.ChangeType` (`IO/Preferences.cs:209-213`);
                    // an unconvertible token keeps the 0 seed.
                    if let Some(v) = pref_num_opt::<u32>(value) {
                        legacy_packed_color = v;
                    }
                }
                "MouseColorR" => {
                    legacy_mouse_rgb[0] = pref_u8_opt(value);
                }
                "MouseColorG" => {
                    legacy_mouse_rgb[1] = pref_u8_opt(value);
                }
                "MouseColorB" => {
                    legacy_mouse_rgb[2] = pref_u8_opt(value);
                }
                // `configuration.Put("SmartCursorToggle", ...)` (`Main.cs:4366`,
                // read back at `:4587`).
                "SmartCursorToggle" => {
                    me.smart_cursor_toggle = pref_bool(value, me.smart_cursor_toggle)
                }
                // The menuMode 2008 effect toggles, in `Main.SaveSettings`'s
                // `Put` order. `configuration.Put("UseStormEffect",
                // Main.UseStormEffects)` — singular (`Main.cs:4431`), read back
                // at `:4692`.
                "UseStormEffect" => me.use_storm_effects = pref_bool(value, me.use_storm_effects),
                // `configuration.Put("UseHeatDistortion", ...)` (`Main.cs:4432`,
                // read back at `:4694`).
                "UseHeatDistortion" => {
                    me.use_heat_distortion = pref_bool(value, me.use_heat_distortion)
                }
                // `configuration.Put("ForegroundSunlightEffects", ...)`
                // (`Main.cs:4433`, read back at `:4693`).
                "ForegroundSunlightEffects" => {
                    me.foreground_sunlight = pref_bool(value, me.foreground_sunlight)
                }
                // `configuration.Put("WaveQuality", ...)` (`Main.cs:4434`);
                // `LoadSettings` clamps the stored value to 0..=3 — values
                // above 3 to 3, negatives to 0 (`:4695-4703`).
                "WaveQuality" => {
                    if let Some(v) = pref_num_opt::<i32>(value) {
                        me.wave_quality = v.clamp(0, 3) as u8;
                    }
                }
                // `configuration.Put("FlashyEffectsWorld", ...)`
                // (`Main.cs:4466`, read back at `:4607`).
                "FlashyEffectsWorld" => {
                    me.flashy_effects_world = pref_bool(value, me.flashy_effects_world)
                }
                // `configuration.Put("UseScreenShake", ...)` (`Main.cs:4469`,
                // read back at `:4809`).
                "UseScreenShake" => me.use_screen_shake = pref_bool(value, me.use_screen_shake),
                // `configuration.Put("UseSmartAxeAfterSmartPickaxe",
                // Player.SmartCursorSettings.SmartAxeAfterPickaxe)`
                // (`Main.cs:4411`, read back at `:4669`).
                "UseSmartAxeAfterSmartPickaxe" => {
                    me.smart_axe_first = pref_bool(value, me.smart_axe_first)
                }
                // `configuration.Put("UseSmartCursorForCommonBlocks",
                // Player.SmartCursorSettings.SmartBlocksEnabled)`
                // (`Main.cs:4410`, read back at `:4668`).
                "UseSmartCursorForCommonBlocks" => {
                    me.smart_blocks = pref_bool(value, me.smart_blocks)
                }
                // `configuration.Put("DoorAutoOpeningMode",
                // DoorOpeningHelper.PreferenceSettings)` (`Main.cs:4459`, read
                // back at `:4802`); the enum is Disabled/GamepadOnly/Everything.
                // `LoadSettings` casts the int unchecked, so an out-of-range
                // value is kept (the enum arm's `_`/default decides on use).
                "DoorAutoOpeningMode" => {
                    me.smart_doors = pref_num::<i32>(value, me.smart_doors);
                }
                // `configuration.Put("HoverControlMode",
                // Player.Settings.HoverControl)` (`Main.cs:4460`/`:4803`).
                "HoverControlMode" => {
                    me.hover_control = pref_num::<i32>(value, me.hover_control);
                }
                // `configuration.Put("DashControlMode",
                // Player.Settings.DashControl)` (`Main.cs:4461`, read back at
                // `:4804`); `AllowDoubleTap` 0 / `OnlyThroughHotkeys` 1
                // (`Player.cs:348-352`, `:366`), a `DashPreference : int`
                // (`Player.cs:348-352`). `Preferences.Get<DashPreference>`
                // converts through `Enum.GetUnderlyingType` → `int`
                // (`IO/Preferences.cs:209-211`), so the C# keeps `-1`/`300`;
                // the raw `i32` round-trips them (c2287).
                "DashControlMode" => {
                    me.dash_control = pref_num::<i32>(value, me.dash_control);
                }
                // `GlyphTagHandler.GlyphStyle = configuration.Get(
                // "ControllerGlyphs", -1);` (`Main.cs:4621`) then the
                // `:4622-4624` clamp: anything outside -1..=2 resets to -1.
                "ControllerGlyphs" => {
                    let v = pref_num::<i32>(value, me.glyph_style);
                    me.glyph_style = if (-1..=2).contains(&v) { v } else { -1 };
                }
                // `configuration.Put("SettingsEnabled_AutoReuseAllItems",
                // Main.SettingsEnabled_AutoReuseAllItems)` (`Main.cs:4430`).
                "SettingsEnabled_AutoReuseAllItems" => {
                    me.auto_reuse_all = pref_bool(value, me.auto_reuse_all)
                }
                // `configuration.Put("CraftFromNearbyChests",
                // Player.Settings.CraftFromNearbyChests)` (`Main.cs:4464`, Get
                // `:4807`), the
                // `Player.Settings` control pair read back through the same
                // group; the port wrote no key for it before.
                "CraftFromNearbyChests" => {
                    me.craft_from_nearby_chests = pref_bool(value, me.craft_from_nearby_chests)
                }
                // `configuration.Get("StackToChestsPreferredMode", ...)`
                // (`Main.cs:4806`): the quick-stack mode int, read unchecked
                // (only the `== 1` smart arm is meaningful).
                "StackToChestsPreferredMode" => {
                    me.stack_to_chests_mode = pref_num::<i32>(value, me.stack_to_chests_mode);
                }
                // `configuration.Get("LockOnPriority", ...)` (`Main.cs:4752-4766`):
                // the stored value clamps to 0..=2 and FocusTarget (0) reloads
                // as ThreeDS (2), so 0 never survives a boot.
                "LockOnPriority" => {
                    let v = pref_num::<i32>(value, i32::from(me.lock_on_priority)).clamp(0, 2);
                    me.lock_on_priority = match v {
                        0 => 2,
                        other => other as u8,
                    };
                }
                // `configuration.Get("TitleMusic", "Current")` +
                // `Enum.TryParse<TitleMusicStyle>` (`Main.cs:4767-4774`): an
                // unknown name leaves the `Current` default.
                "TitleMusic" => {
                    if let Some(style) =
                        crate::audio::TitleMusicStyle::parse(&json_bare_string(value))
                    {
                        me.title_music_style = style;
                    }
                }
                // `configuration.Put("ReverseUpDownForArmorSetBonuses",
                // Main.ReversedUpDownArmorSetBonuses)` (`Main.cs:4417`, read
                // back at `:4681`).
                "ReverseUpDownForArmorSetBonuses" => {
                    me.reversed_armor_bonuses = pref_bool(value, me.reversed_armor_bonuses)
                }
                // `configuration.Put("DisableLeftShiftTrashCan",
                // ItemSlot.Options.DisableLeftShiftTrashCan)` (`Main.cs:4413`,
                // read back at `:4673`) and the `"DisableQuickTrash"` twin
                // (`:4414`, `:4677`). Both reads sit inside `if (!flag)`
                // (`:4671-4678`), so a pre-1.4 file keeps the statics.
                "DisableLeftShiftTrashCan" => {
                    if !legacy_pre_219 {
                        me.disable_left_shift_trash =
                            pref_bool(value, me.disable_left_shift_trash)
                    }
                }
                "DisableQuickTrash" => {
                    if !legacy_pre_219 {
                        me.quick_trash = pref_bool(value, me.quick_trash)
                    }
                }
                // `configuration.Get("KeyFavoriteModifier", ref cFavoriteKey)`
                // (`Main.cs:4616`): the raw string is kept verbatim (saved back
                // by `Put` at `:4382`); `Enum.TryParse<Keys>` (`:4617-4619`)
                // only updates `FavoriteKey` on success, so an unknown name
                // falls back to the `Keys.LeftAlt` seed at the use sites.
                "KeyFavoriteModifier" => {
                    me.favorite_key = json_bare_string(value);
                }
                // `PlayerResourceSetsManager.Configuration_OnSave` writes
                // `"PlayerResourcesSet"` (`PlayerResourceSetsManager.cs:37`);
                // `Configuration_OnLoad` defaults the missing key to `"New"`
                // (`:28`) and then `SetActive`/`SetActiveFrame` resolve and
                // re-store the active key (`:57-77`). An unknown name therefore
                // normalises to the first set (`"New"`) on load, and a later
                // save writes the normalised value.
                "PlayerResourcesSet" => {
                    // `"PlayerResourcesSet": "Default"` — the JSON string is
                    // decoded like Json.NET's reader. An unknown key resolves to
                    // the first registered set (`SetActive`,
                    // `PlayerResourceSetsManager.cs:62-77`) and that resolved
                    // key is what a later save writes (`SetActiveFrame`, `:72-77`);
                    // `_sets` is filled New-first (`:47-52`), so the fallback is
                    // `"New"`.
                    let bare = json_bare_string(value);
                    me.resource_sets = if crate::menu::RESOURCE_SET_KEYS.contains(&bare.as_str()) {
                        bare
                    } else {
                        crate::menu::RESOURCE_SET_KEYS[0].to_string()
                    };
                }
                // `configuration.Put("PortraitPreference",
                // Main.DialoguePortraitPreference)` (`Main.cs:4471`, read back
                // at `:4808`). `LoadSettings` reads the int unchecked; the
                // draw's switch `_` arm renders anything above 3 as Detailed
                // (`IngameOptions.cs:823-829`), so any stored int is kept.
                "PortraitPreference" => {
                    me.portrait_preference = pref_num::<i32>(value, me.portrait_preference)
                }
                // `BigProgressBarSystem.Configuration_Save` writes
                // `"ShowBossBarHealthText"` (`BigProgressBarSystem.cs:153`),
                // read back at `:158` — a missing key keeps the static-ctor
                // `true` (`:42`).
                "ShowBossBarHealthText" => me.boss_bar_text = pref_bool(value, me.boss_bar_text),
                // `configuration.Put("FlashyEffectsInterface",
                // Main.FlashyEffectsInterface)` (`Main.cs:4467`, read back at
                // `:4608`).
                "FlashyEffectsInterface" => {
                    me.flashy_effects_interface = pref_bool(value, me.flashy_effects_interface)
                }
                // `configuration.Put("SettingsEnabled_OpaqueBoxBehindTooltips",
                // ...)` (`Main.cs:4427`, read back at `:4799`).
                "SettingsEnabled_OpaqueBoxBehindTooltips" => {
                    me.opaque_tooltip_box = pref_bool(value, me.opaque_tooltip_box)
                }
                // `configuration.Get("ShowLoadoutShareHint", ref
                // Player.Settings.ShowLoadoutShareHint)` (`Main.cs:4810`);
                // the static-ctor default true (`Player.cs:368`) survives a
                // missing key.
                "ShowLoadoutShareHint" => {
                    me.show_loadout_share_hint = pref_bool(value, me.show_loadout_share_hint)
                }
                // The 14 gameplay binds (`Main.cs:4840-4859`, only for a
                // `<= 162` config) and the 6 map binds (`:4854-4859`). A name
                // the reader does not know keeps the row's default, like the
                // vanilla `Get` leaving the field untouched when the key is
                // absent.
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
        // (`Main.cs:4662-4665`, `:4824-4837`) applies them after the reads.
        if !background_parallax_seen {
            if let Some(cave_parallax) = legacy_parallax {
                // `Main.bgScroll = (int)((1f - caveParallax) * 500f)`; the C#
                // field is an int and stores the derived value unclamped.
                // A09-0381 / `Main.cs:4663`: the whole expression is f32
                // (`1f`/`500f`), so 0.4 → 300 (f64 math would truncate to 299).
                me.parallax_scroll = ((1.0f32 - cave_parallax) * 500.0f32) as i32;
            }
        }
        if last_launched_version <= 162 && legacy_thick_mouse {
            // `uint currentValue10 = 0u; configuration.Get(
            // "ThickMouseEdgesPackedColor", ref currentValue10);
            // MouseBorderColor.PackedValue = currentValue10;`
            // (`Main.cs:4827-4832`): the packed colour is always assigned, so a
            // missing or unconvertible key zeroes the border colour.
            let packed = legacy_packed_color;
            // XNA `Color.PackedValue`: R is the low byte, A the high byte.
            me.mouse_border_color = [
                packed as u8,
                (packed >> 8) as u8,
                (packed >> 16) as u8,
                (packed >> 24) as u8,
            ];
            for (slot, value) in legacy_mouse_rgb.iter().enumerate() {
                if let Some(v) = value {
                    me.mouse_color[slot] = *v;
                }
            }
        }
        // `LoadSettings` ends by seeding the two slider sets from the colours it
        // just read (`Main.cs:4892-4894`): `SetHSL(mouseColor)` /
        // `SetHSL(MouseBorderColor)` plus the border set's `Alpha = A / 255f`.
        // The cursor set's alpha keeps its `1f` field initialiser
        // (`ColorSlidersSet.cs:13`) — the opaque 255 the screen shows.
        me.mouse_color_sliders = ColorSlidersSet::from_rgb(me.mouse_color);
        me.mouse_border_color_sliders = ColorSlidersSet::from_color(me.mouse_border_color);
        // `if (titleMusicStyle == TitleMusicStyle.Random) titleMusicStyleRandom =
        // (TitleMusicStyle)new UnifiedRandom((int)DateTime.Now.Ticks).Next(3);`
        // (`Main.cs:4770-4773`): rolled once per load, resolving to
        // Current/Old/Console.
        if me.title_music_style == crate::audio::TitleMusicStyle::Random {
            let ticks = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| (d.as_secs() as i64 * 10_000_000 + d.subsec_nanos() as i64 / 100) as i32)
                .unwrap_or(0);
            let mut rng = tr_core::UnifiedRandom::new(ticks);
            me.title_music_random = match rng.next_max(3) {
                0 => crate::audio::TitleMusicStyle::Current,
                1 => crate::audio::TitleMusicStyle::Old,
                _ => crate::audio::TitleMusicStyle::Console,
            };
        }
        me
    }

    /// `Main.SaveSettings`: written to `config.json` next to the worlds.
    ///
    /// The key names are the **vanilla** `SaveSettings` `Put` names
    /// (`Main.cs:4364-4471`) so a vanilla `config.json` round-trips; the port's
    /// own pre-parity names are only accepted as aliases by [`Self::parse`].
    /// The order stays as written here (this port's long-standing Put order,
    /// with `LastLaunchedVersion`/`ResetDefaultUIScale` placed where the C#
    /// writes them). `LastLaunchedVersion` is what makes a vanilla install
    /// treat this file as current instead of pre-219: `LoadSettings` skips the
    /// display/volume/quality/lighting/trash/zoom/UIScale reads when it is
    /// below 219 (`Main.cs:4545-4551`, `:4610-4630`, `:4656-4659`,
    /// `:4671-4678`, `:4738-4744`).
    pub fn save(&self) -> std::io::Result<()> {
        match Self::path() {
            Some(path) => self.save_to(&path),
            None => Ok(()),
        }
    }

    /// A09-0379 — `TryPickingDefaultUIScale`'s
    /// `Configuration.Put("UIScale", newDefaultUIScale); Configuration.Save();`
    /// (`Main.cs:4515-4516`): `Preferences.Save` serialises the loaded `_data`
    /// dictionary, NOT `SaveSettings`'s `Clear()` + `Put` set. Only `"UIScale"`
    /// changes, so a v329 file that asked for the pick keeps its stored
    /// `"ResetDefaultUIScale": true` (or its absence, which leaves the static
    /// `true`, `:2323`) and picks again on the next boot, as in C#.
    pub fn save_ui_scale_pick(&self) -> std::io::Result<()> {
        match Self::path() {
            Some(path) => self.save_ui_scale_pick_to(&path),
            None => Ok(()),
        }
    }

    fn save_ui_scale_pick_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        let existing = std::fs::read(path)
            .ok()
            .map(|bytes| decode_config_text(&bytes));
        let data = existing.as_deref().and_then(|text| {
            let text = text.strip_prefix('\u{feff}').unwrap_or(text);
            match serde_json::from_str::<serde_json::Value>(text) {
                Ok(serde_json::Value::Object(map)) => Some(map),
                _ => None,
            }
        });
        let Some(mut data) = data else {
            // No loaded `_data` to patch: the full save still persists the pick.
            return self.save_to(path);
        };
        let value = serde_json::from_str::<serde_json::Value>(&json_f32(self.ui_scale))
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        data.insert("UIScale".to_string(), value);
        let mut text = serde_json::to_string_pretty(&serde_json::Value::Object(data))
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        text.push('\n');
        write_config_text(path, &text)
    }

    /// [`Self::save`] for an explicit file (the test seam): creates the parent
    /// directory then writes the config document.
    fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        // `Main.SaveSettings` (`Main.cs:4360-4472`) writes the whole vanilla key
        // set; the port models only a subset, so re-emit the unmodelled vanilla
        // keys of the file being replaced instead of dropping them.
        const UNMODELLED: [&str; 19] = [
            "UPnPEnabled",
            "UnlockMusicSwap",
            "UseExperimentalFeatures",
            "ClientUUID",
            "SmartCursorHoldCanReleaseMidUse",
            "AllowUnfocusedInputOnGamepad",
            "InvisibleCursorForGamepad",
            "SettingsUnlock_WorldEvil",
            "SettingBlockGamepadsEntirely",
            "SettingDontScaleMainMenuUp",
            "Support4K",
            "QuickLaunch",
            "AssetFileWatcherEnabled",
            "FlashIconForEvents",
            "Display",
            "DisplayScreen",
            "UnpinFromCore0",
            "CraftingControlMode",
            "WaterfallDrawLimit",
        ];
        let mut text = self.to_json();
        if let Ok(existing) = std::fs::read(path).map(|bytes| decode_config_text(&bytes)) {
            let existing = existing.strip_prefix('\u{feff}').unwrap_or(&existing);
            if let (Ok(serde_json::Value::Object(old)), Ok(serde_json::Value::Object(emitted))) = (
                serde_json::from_str::<serde_json::Value>(existing),
                serde_json::from_str::<serde_json::Value>(&text),
            ) {
                if text.ends_with("\n}\n") {
                    let mut extra = String::new();
                    for key in UNMODELLED {
                        if emitted.contains_key(key) {
                            continue;
                        }
                        if let Some(value) = old.get(key) {
                            if let (Ok(k), Ok(v)) =
                                (serde_json::to_string(key), serde_json::to_string(value))
                            {
                                extra.push_str(&format!(",\n  {k}: {v}"));
                            }
                        }
                    }
                    if !extra.is_empty() {
                        text.truncate(text.len() - "\n}\n".len());
                        text.push_str(&extra);
                        text.push_str("\n}\n");
                    }
                }
            }
        }
        write_config_text(path, &text)
    }

    /// A08-0331 — `Main.Support4K` (`Main.cs:1923`, saved at `:4435`, read at
    /// `:4793`): default true. The key rides [`Self::extra_config`] (preserved
    /// verbatim and merged back by [`Self::to_json`]), so a vanilla
    /// `"Support4K": false` is honoured by the graphics-profile cap without
    /// adding a modelled writer row.
    pub fn support_4k(&self) -> bool {
        match self.extra_config.get("Support4K") {
            Some(v) => pref_bool(&v.to_string(), true),
            None => true,
        }
    }

    /// `Main.SaveSettings` (`Main.cs:4360-4478`): the C# `Clear()` + `Put` set
    /// on the port's key list, in this port's long-standing write order.
    ///
    /// `ResetDefaultUIScale` stays the literal `false` the C# writes (`:4364`)
    /// rather than [`Self::reset_default_ui_scale`]: `SaveSettings` puts that
    /// constant, and only `LoadSettings` (`:4547`) reads a stored `true`. The
    /// interpolated strings (language, resource set, minimap frame, the `Key*`
    /// names) pass through [`json_escape`] so a hand-edited value cannot break
    /// the document the line parser reads. The six `f32` settings (`Zoom`,
    /// `UIScale`, the audio trio, `MapScale`) go through [`json_f32`] — the
    /// net40 .NET Framework `"R"` text (G7/G9, Newtonsoft's
    /// `EnsureDecimalPlace` included), matching `Preferences.Save`'s
    /// `JsonConvert.SerializeObject` (`IO/Preferences.cs:135`; the live floats
    /// are `Put` at `Main.cs:4377-4379`, `:4451-4453`) — rounding to 3
    /// decimals would lose the stored value.
    pub fn to_json(&self) -> String {
        // `SaveSettings` writes the vanilla `Put` set; unmodelled keys loaded
        // from the file ride along verbatim after the port's bind rows.
        let trailing = format!("{}{}", self.bind_block(), self.extra_block());
        format!(
            "{{\n  \"ResetDefaultUIScale\": false,\n  \"AutoSave\": {},\n  \"AutoPause\": {},\n  \"WorldRollbacksToKeep\": {},\n  \"TeamNameplateDistance\": {},\n  \"MultiplayerNPCSmoothingRange\": {},\n  \"Language\": \"{}\",\n  \"KeyFavoriteModifier\": \"{}\",\n  \
             \"Fullscreen\": {},\n  \"WindowMaximized\": {},\n  \
             \"WindowBorderless\": {},\n  \"ControllerGlyphs\": {},\n  \"DisplayWidth\": {},\n  \"DisplayHeight\": {},\n  \
             \"ThrottleWhenInactive\": {},\n  \
             \"MapEnabled\": {},\n  \
             \"HidePasswords\": {},\n  \"PlayWhenUnfocused\": {},\n  \"ShowItemText\": {},\n  \
             \"LastLaunchedVersion\": 329,\n  \"InvasionBarMode\": {},\n  \"PlacementPreview\": {},\n  \
             \"HighlightNewItems\": {},\n  \"MouseShowBuildingGrid\": {},\n  \
             \"GamepadDisableInstructionsDisplay\": {},\n  \"BackgroundParallax\": {},\n  \
             \"FrameSkipMode\": {},\n  \
             \"LightingMode\": {},\n  \"GraphicsQuality\": {},\n  \"BackgroundEnabled\": {},\n  \
             \"GoreVisualsAllowed\": {},\n  \"SettingsEnabled_MinersWobble\": {},\n  \
             \"SettingsEnabled_TilesSwayInWind\": {},\n  \
             \"UseStormEffect\": {},\n  \"UseHeatDistortion\": {},\n  \
             \"ForegroundSunlightEffects\": {},\n  \"WaveQuality\": {},\n  \
             \"FlashyEffectsWorld\": {},\n  \"UseScreenShake\": {},\n  \
             \"Zoom\": {},\n  \"UIScale\": {},\n  \"VolumeMusic\": {},\n  \"VolumeSound\": {},\n  \
             \"VolumeAmbient\": {},\n  \"MapScale\": {},\n  \
             \"MouseColor\": {{\"R\": {}, \"G\": {}, \"B\": {}}},\n  \
             \"MouseBorderColor\": {{\"R\": {}, \"G\": {}, \"B\": {}, \"A\": {}}},\n  \
             \"SmartCursorToggle\": {},\n  \"UseSmartAxeAfterSmartPickaxe\": {},\n  \
             \"UseSmartCursorForCommonBlocks\": {},\n  \"DoorAutoOpeningMode\": {},\n  \
             \"HoverControlMode\": {},\n  \"DashControlMode\": {},\n  \"SettingsEnabled_AutoReuseAllItems\": {},\n  \
             \"CraftFromNearbyChests\": {},\n  \
             \"StackToChestsPreferredMode\": {},\n  \
             \"LockOnPriority\": {},\n  \"TitleMusic\": \"{}\",\n  \
             \"ReverseUpDownForArmorSetBonuses\": {},\n  \
             \"DisableLeftShiftTrashCan\": {},\n  \"DisableQuickTrash\": {},\n  \
             \"PlayerResourcesSet\": \"{}\",\n  \"PortraitPreference\": {},\n  \
             \"ShowBossBarHealthText\": {},\n  \"FlashyEffectsInterface\": {},\n  \
             \"SettingsEnabled_OpaqueBoxBehindTooltips\": {},\n  \
             \"ShowLoadoutShareHint\": {},\n  \
             \"ResourcePacks\": {},\n  \
             \"SecretSeeds\": {},\n  \
             \"MinimapFrame\": \"{}\"{}\n}}\n",
            self.auto_save,
            self.auto_pause,
            self.world_rollbacks_to_keep,
            self.team_nameplate_distance,
            self.multiplayer_npc_smoothing_range,
            json_escape(&self.language),
            json_escape(&self.favorite_key),
            self.fullscreen,
            self.window_maximized,
            self.window_borderless,
            self.glyph_style,
            self.display_width,
            self.display_height,
            self.throttle_when_inactive,
            self.map_enabled,
            self.hide_password,
            self.play_when_unfocused,
            self.pickup_text,
            self.event_progress,
            self.placement_preview,
            self.highlight_new_items,
            self.tile_grid,
            // The field is "shown"; the key stores "disable" (`Main.cs:4423`).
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
            // `Main.SaveSettings` `Put` order (`Main.cs:4431-4433`, `:4466`,
            // `:4469`).
            self.use_storm_effects,
            self.use_heat_distortion,
            self.foreground_sunlight,
            self.wave_quality,
            self.flashy_effects_world,
            self.use_screen_shake,
            json_f32(self.zoom),
            json_f32(self.ui_scale),
            json_f32(self.music_volume),
            json_f32(self.sound_volume),
            json_f32(self.ambient_volume),
            json_f32(self.map_scale),
            // `configuration.Put("MouseColor", new Dictionary<string, byte> ...)`
            // (`Main.cs:4436-4441`) — one-line R/G/B dict, `A` only on the
            // border colour (`:4442-4448`).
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
            // and `Main.SettingsEnabled_AutoReuseAllItems` (`Main.cs:4459`,
            // `:4460`, `:4430`) — the three rows the options window drew as
            // "Parked" because the port carried no field for them.
            self.smart_doors,
            self.hover_control,
            self.dash_control,
            self.auto_reuse_all,
            // `configuration.Put("CraftFromNearbyChests",
            // Player.Settings.CraftFromNearbyChests)` (`Main.cs:4464`); the port
            // keeps its own position in this list (Phase 2 only renames keys, it
            // does not reorder the writer).
            self.craft_from_nearby_chests,
            // `configuration.Put("StackToChestsPreferredMode",
            // Player.Settings.StackToChestsPreferredMode)` (`Main.cs:4463`).
            self.stack_to_chests_mode,
            self.lock_on_priority,
            // `configuration.Put("TitleMusic", titleMusicStyle.ToString())`
            // (`Main.cs:4421`): the persisted Title Music style.
            self.title_music_style.as_str(),
            // The Task 5 keys, written under the vanilla names (`Main.cs:4417`,
            // `:4413`, `:4414`, `:4471`, `:4467`, `:4427`, `:4470`;
            // `BigProgressBarSystem.cs:153`; `PlayerResourceSetsManager.cs:37`).
            self.reversed_armor_bonuses,
            self.disable_left_shift_trash,
            self.quick_trash,
            json_escape(&self.resource_sets),
            self.portrait_preference,
            self.boss_bar_text,
            self.flashy_effects_interface,
            self.opaque_tooltip_box,
            self.show_loadout_share_hint,
            // `SaveResourcePacks` (`Main.cs:6813-6821`): the live pack list's
            // `ToJson` — compact on one line so [`Self::parse`]'s line walk
            // stays intact (the field's doc).
            self.resource_packs,
            // `configuration.Put("SecretSeeds", SecretSeedsTracker.GetStringsToSave())`
            // (`Main.cs:4472`): the tracker's unlock texts as a compact JSON
            // array on one line (the field's doc).
            secret_seeds_json(&self.secret_seeds),
            json_escape(&self.minimap_frame),
            trailing,
        )
    }

    /// The loaded unmodelled `config.json` entries ([`Self::extra_config`]) as
    /// comma-prefixed `"Key": <compact JSON value>` lines appended after the
    /// modelled keys, so [`Settings::to_json`] keeps the vanilla keys the port
    /// does not model (`Main.cs:4364-4472`).
    fn extra_block(&self) -> String {
        let mut out = String::new();
        for (key, value) in &self.extra_config {
            out.push_str(&format!(",\n  \"{}\": {}", json_escape(key), value));
        }
        out
    }

    /// `SecretSeedsTracker.PrepareInterface` (`SecretSeedsTracker.cs:21-40`) as
    /// called from `UIWorldCreation`'s `ClearSeed` →
    /// `PreparePreviouslyUnlockedSecretSeeds` (`UIWorldCreation.cs:318`/`:532`,
    /// `:201-204`): resolve every stored text through
    /// `CheckInputForSecretSeed`, drop the unknown ones, de-duplicate by
    /// registry seed (`Distinct()`), replace each entry with the canonical
    /// `TextThatWasUsedToUnlock` and sort. The load path keeps the raw list
    /// (`SetstringsFromConfig`), so this runs when the world creation UI opens.
    pub fn prepare_secret_seeds(&mut self) {
        self.secret_seeds = normalise_secret_seeds(&self.secret_seeds);
    }

    /// `SecretSeedsTracker.AddSeedToTrack` (`SecretSeedsTracker.cs:47-55`):
    /// append a newly unlocked seed's `TextThatWasUsedToUnlock` to the
    /// `"SecretSeeds"` list. `SeedHasSecret` gates it (`:49` — an unknown input
    /// is ignored) and an already-tracked seed is a no-op (`:49`); the caller
    /// saves, mirroring the `Main.SaveSettings()` at `:53`. `Disable` never
    /// removes an entry (`WorldGen.cs:527-534`), so the row survives as
    /// disabled until the config is edited. The stored text is the
    /// `CheckInputForSecretSeed` alnum+space-filtered input
    /// (`WorldGen.cs:505-506`, `:51`) and the row is appended **unsorted**
    /// (`_seedsForConfig.Add`, `:51`); `PrepareInterface` sorts the list later
    /// (`:38`). Returns whether the list changed.
    pub fn track_secret_seed(&mut self, text: &str) -> bool {
        let Some(id) = tr_core::seeds::check_input_for_secret_seed(text) else {
            return false; // `SeedHasSecret` false (`:49`)
        };
        let already = self.secret_seeds.iter().any(|t| {
            tr_core::seeds::check_input_for_secret_seed(t).is_some_and(|other| other == id)
        });
        if already {
            return false; // `_seedsForInterface.Contains(seed)` (`:49`)
        }
        self.secret_seeds.push(secret_seed_unlock_text(text));
        true
    }

    /// The `Key*` rows of `config.json`, as a comma-prefixed JSON fragment.
    ///
    /// Vanilla reads these rows back only for a **pre-1.3** config: the
    /// `if (currentValue <= 162)` block at `Main.cs:4838-4879` fills the
    /// `KeyStatus` table, while a current config loads them from
    /// `input profiles.json` via `PlayerInput.Load()` (`:4881`). `SaveSettings`
    /// never writes them (the runtime `Main.setKey` does). The port writes them
    /// because its bind table lives in `Settings` (vanilla keeps the authority
    /// in `PlayerInput.CurrentProfile`, a file the port does not have). The
    /// names are the vanilla's, so a vanilla `config.json` still parses — even
    /// though a modern vanilla build would ignore those rows on load.
    fn bind_block(&self) -> String {
        let mut out = String::new();
        for (i, action) in crate::input_map::Action::ALL.iter().enumerate() {
            out.push_str(&format!(
                ",
  \"{}\": \"{}\"",
                crate::input_map::Action::CONFIG_KEYS[i],
                json_escape(&self.keybinds[action.index()])
            ));
        }
        for (i, action) in crate::input_map::MapAction::ALL.iter().enumerate() {
            out.push_str(&format!(
                ",
  \"{}\": \"{}\"",
                crate::input_map::MapAction::CONFIG_KEYS[i],
                json_escape(&self.map_binds[action.index()])
            ));
        }
        out
    }

    /// One `Key*` row of [`Settings::parse`]. The row index comes from the
    /// `config.json` name, so the two tables cannot drift.
    ///
    /// The value is accepted when the input map knows the name ([`crate::input_map::is_bind_name`],
    /// which includes the keyboard names, the `Mouse1`-`Mouse5` capture names and
    /// the empty string for an explicitly unbound row), so a rebind — or an
    /// unbind — made in the settings screen survives the reload. A name the
    /// port does not know (a hand edit) would bind nothing, so the row keeps its
    /// default instead of going dead (deliberate robustness deviation, recorded
    /// in docs/ANALYSIS.md "Unknown legacy `Key*` names", c21163; vanilla stores
    /// the raw string, `Main.cs:4838-4879`).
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

    /// A08-0073 — the 20 `config.json` `Key*` values `Main.LoadSettings`'s
    /// pre-1.3 block reads (`Main.cs:4840-4859`) paired with the `KeyStatus`
    /// trigger names it and `PlayerInput.ManageVersion_1_3`
    /// (`PlayerInput.cs:825-844`) write (`:4860-4879`), in source order.
    /// The string is the port bind value (the C# `ref` defaults when the row
    /// was absent); the flag is whether the loaded config carried the row
    /// (`legacy_key_rows_present`).
    pub fn legacy_pre_1_3_profile_binds(&self) -> Vec<(&'static str, String, bool)> {
        const TRIGGERS: [&str; 20] = [
            "Up", "Down", "Left", "Right", "Jump", "Throw", "Inventory", "QuickHeal",
            "QuickMana", "QuickBuff", "Grapple", "SmartSelect", "SmartCursor", "QuickMount",
            "MapStyle", "MapFull", "MapZoomIn", "MapZoomOut", "MapAlphaUp", "MapAlphaDown",
        ];
        let mut out: Vec<(&'static str, String, bool)> = Vec::with_capacity(20);
        for (slot, trigger) in TRIGGERS.iter().enumerate() {
            let value = if slot < crate::input_map::BIND_COUNT {
                self.keybinds[slot].as_str()
            } else {
                self.map_binds[slot - crate::input_map::BIND_COUNT].as_str()
            };
            out.push((*trigger, value.to_string(), self.legacy_key_rows_present[slot]));
        }
        out
    }
}

/// `Main.UIScaleMax` (`Main.cs:2774-2782`): `Math.Max(1f, Math.Min(h / 600f,
/// w / 800f))` over the *real* (pre-zoom) screen size
/// (`PlayerInput.RealScreenWidth`/`RealScreenHeight`). The `UIScale` setter
/// clamps a wanted scale down to this and never below the `1f` floor.
pub fn ui_scale_max(real_screen_w: f32, real_screen_h: f32) -> f32 {
    1.0f32.max((real_screen_h / 600.0).min(real_screen_w / 800.0))
}

/// `Math.Round`'s midpoint rule, which `Convert.ToInt32(double)` uses
/// (`MidpointRounding.ToEven`): `2.5` → 2, `3.5` → 4, negatives symmetric.
fn round_half_even(value: f64) -> f64 {
    let floor = value.floor();
    let fraction = value - floor;
    if fraction > 0.5 {
        floor + 1.0
    } else if fraction < 0.5 {
        floor
    } else if floor % 2.0 == 0.0 {
        floor
    } else {
        floor + 1.0
    }
}

/// `Convert.ChangeType`'s numeric target: `Preferences.Get<T>` converts a JSON
/// number, a quoted number string or a bool to `T`
/// (`Terraria/IO/Preferences.cs:201-217`); `None` is the `catch` arm's
/// conversion failure.
trait PrefNum: Copy {
    /// `Convert.ChangeType(jsonNumber, typeof(Self))`: `.NET`'s `double → int`
    /// / `double → uint` / `double → float` conversions round a `double` with
    /// `Math.Round`'s banker's rounding and throw (→ default) outside range.
    fn from_f64(value: f64) -> Option<Self>;
    /// `Convert.ChangeType(jsonString, typeof(Self))`: `.NET` parses the string
    /// with the target type's `Parse` (`Int32.Parse` / `UInt32.Parse` /
    /// `Single.Parse`), which rejects a fractional or exponent string for the
    /// integer targets (`"2.5"` throws `FormatException`, it is not rounded).
    fn from_str(text: &str) -> Option<Self>;
}

impl PrefNum for i32 {
    fn from_f64(value: f64) -> Option<Self> {
        let rounded = round_half_even(value);
        // `Convert.ToInt32(double)` throws (→ default) outside the i32 range.
        if rounded >= f64::from(i32::MIN) && rounded <= f64::from(i32::MAX) {
            Some(rounded as i32)
        } else {
            None
        }
    }
    fn from_str(text: &str) -> Option<Self> {
        text.trim().parse::<i32>().ok()
    }
}

impl PrefNum for u32 {
    fn from_f64(value: f64) -> Option<Self> {
        let rounded = round_half_even(value);
        // `Convert.ToUInt32(double)` throws (→ default) for a negative or
        // out-of-range result.
        if rounded >= 0.0 && rounded <= f64::from(u32::MAX) {
            Some(rounded as u32)
        } else {
            None
        }
    }
    fn from_str(text: &str) -> Option<Self> {
        text.trim().parse::<u32>().ok()
    }
}

impl PrefNum for f32 {
    fn from_f64(value: f64) -> Option<Self> {
        Some(value as f32)
    }
    fn from_str(text: &str) -> Option<Self> {
        // A09-0383 / `IO/Preferences.cs:213,219-222`: .NET Framework
        // `Single.Parse` throws `OverflowException` on a numeric literal that
        // overflows (`"1e999"` → false → the `ref` default), but still accepts
        // the non-finite symbol spellings `json_f32` writes back (`"NaN"`,
        // `"Infinity"`, `"-Infinity"`). Rust's `f32::from_str` returns `inf`
        // for both, so only those literal symbols may stay non-finite.
        let t = text.trim();
        let v: f32 = t.parse().ok()?;
        if v.is_finite()
            || t.eq_ignore_ascii_case("nan")
            || t.eq_ignore_ascii_case("infinity")
            || t.eq_ignore_ascii_case("+infinity")
            || t.eq_ignore_ascii_case("-infinity")
        {
            Some(v)
        } else {
            None
        }
    }
}

/// `Preferences.Get<T>`'s numeric arm, `None` on a failed conversion.
///
/// The stored dictionary value is typed (`IO/Preferences.cs:78-79`): a quoted
/// JSON **string** goes through `Convert.ChangeType(value, typeof(T))` → the
/// target's `Parse` (`:209-213`), a JSON number through
/// `Convert.ChangeType(number, typeof(T))` (the `double → integer` cast
/// rounds), and a JSON bool maps to 1/0 (`Convert.ToInt32(bool)`).
fn pref_num_opt<T: PrefNum>(token: &str) -> Option<T> {
    let t = token.trim();
    if t.starts_with('"') {
        return T::from_str(&json_bare_string(t));
    }
    if t.eq_ignore_ascii_case("true") {
        return T::from_f64(1.0);
    }
    if t.eq_ignore_ascii_case("false") {
        return T::from_f64(0.0);
    }
    T::from_f64(t.parse::<f64>().ok()?)
}

/// `Preferences.Get<T>`'s numeric arm with the `ref` default: a quoted number,
/// a float stored for an int field (`.NET` rounds) or a JSON bool converts;
/// anything `Convert.ChangeType` rejects keeps `default`.
fn pref_num<T: PrefNum>(token: &str, default: T) -> T {
    pref_num_opt(token).unwrap_or(default)
}

/// [`pref_num`] for a `byte` field: `Convert.ChangeType` to `byte` throws
/// outside `0..=255`, so such a token keeps the field (the C#'s u8 consumer).
fn pref_u8_opt(token: &str) -> Option<u8> {
    pref_num_opt::<i32>(token).and_then(|v| u8::try_from(v).ok())
}

fn pref_u8(token: &str, default: u8) -> u8 {
    pref_u8_opt(token).unwrap_or(default)
}

/// `Preferences.Get<bool>` (`Terraria/IO/Preferences.cs:193-224`) for one raw
/// JSON token: a JSON bool is itself, a number is `!= 0` (both integer and
/// floating forms, `Convert.ToBoolean`), a quoted `"true"`/`"false"` converts
/// case-insensitively, and anything else (`null`, `"maybe"`) keeps `default` —
/// the C# `Convert.ChangeType` failure falls into the `catch`/default arm.
fn pref_bool(token: &str, default: bool) -> bool {
    let t = token.trim();
    if t.starts_with('"') {
        // `Convert.ToBoolean(string)` trims and accepts only "True"/"False"
        // (case-insensitive), never `"1"`; the JSON escapes decode through
        // [`json_bare_string`] like Json.NET's reader.
        let s = json_bare_string(t);
        let s = s.trim();
        if s.eq_ignore_ascii_case("true") {
            return true;
        }
        if s.eq_ignore_ascii_case("false") {
            return false;
        }
        return default;
    }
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
    default
}

/// `GameCulture.FromLegacyId` (`GameCulture.cs:49-60` + the id table
/// `:67-121`): ids 1..12 name a culture, an id below 1 is clamped to 1, and an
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

/// `GameCulture.FromName` (`GameCulture.cs:62-65` + the registered cultures
/// `:69-119`): the twelve culture names match exactly, anything else resolves
/// to `DefaultCulture` (`en-US`). `LoadSettings` passes `configuration.Get(
/// "Language", "en-US")` through `LanguageManager.SetLanguage(string)`
/// (`Main.cs:4593-4604`, `LanguageManager.cs:61-65`), and `SaveSettings`
/// writes the resolved `Language.ActiveCulture.Name` (`Main.cs:4371`).
fn language_from_name(name: &str) -> &'static str {
    match name {
        "en-US" => "en-US",
        "de-DE" => "de-DE",
        "it-IT" => "it-IT",
        "fr-FR" => "fr-FR",
        "es-ES" => "es-ES",
        "ru-RU" => "ru-RU",
        "zh-Hans" => "zh-Hans",
        "pt-BR" => "pt-BR",
        "pl-PL" => "pl-PL",
        "ja-JP" => "ja-JP",
        "ko-KR" => "ko-KR",
        "zh-Hant" => "zh-Hant",
        _ => "en-US",
    }
}

/// The decoded text of a JSON string token, as Json.NET reads it through
/// `Preferences.Load` (`IO/Preferences.cs:78-79`): a quoted token ends at the
/// first unescaped `"` and decodes the JSON escapes (`\"`, `\\`, `\/`, `\b`,
/// `\f`, `\n`, `\r`, `\t`, `\uXXXX` incl. surrogate pairs) that
/// [`json_escape`] writes; an unquoted token is returned trimmed as-is (the
/// line parser's raw form, e.g. a legacy unquoted `Language` id).
fn json_bare_string(value: &str) -> String {
    let v = value.trim();
    let Some(rest) = v.strip_prefix('"') else {
        return v.to_string();
    };
    let chars: Vec<char> = rest.chars().collect();
    let mut out = String::with_capacity(rest.len());
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '"' => break,
            '\\' => {
                i += 1;
                let Some(&esc) = chars.get(i) else {
                    out.push('\\');
                    break;
                };
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000c}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let mut code = 0u32;
                        let mut digits = 0;
                        while digits < 4 {
                            let Some(&h) = chars.get(i + 1 + digits) else {
                                break;
                            };
                            let Some(d) = h.to_digit(16) else {
                                break;
                            };
                            code = (code << 4) | d;
                            digits += 1;
                        }
                        if digits != 4 {
                            // A malformed escape: keep the raw text as-is.
                            out.push_str("\\u");
                        } else {
                            i += 4;
                            // A UTF-16 surrogate pair `\uD83D\uDE00`.
                            let mut paired = false;
                            if (0xD800..=0xDBFF).contains(&code)
                                && chars.get(i + 1) == Some(&'\\')
                                && chars.get(i + 2) == Some(&'u')
                            {
                                let mut low = 0u32;
                                let mut low_digits = 0;
                                while low_digits < 4 {
                                    let Some(&h) = chars.get(i + 3 + low_digits) else {
                                        break;
                                    };
                                    let Some(d) = h.to_digit(16) else {
                                        break;
                                    };
                                    low = (low << 4) | d;
                                    low_digits += 1;
                                }
                                if low_digits == 4 && (0xDC00..=0xDFFF).contains(&low) {
                                    let cp = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                    if let Some(c) = char::from_u32(cp) {
                                        out.push(c);
                                        i += 6;
                                        paired = true;
                                    }
                                }
                            }
                            if !paired {
                                out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                            }
                        }
                    }
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// One `f32` setting as JSON `Preferences.Save` writes through
/// `JsonConvert.SerializeObject` (`IO/Preferences.cs:135`): Newtonsoft's
/// `JsonConvert.ToString(float)` calls `EnsureDecimalPlace(value,
/// value.ToString("R"))`, and the 1.4.6.2 build targets `net40`
/// (`Terraria.csproj:7`), where .NET Framework's `"R"` is `"G7"` when the
/// 7-digit text round-trips, else `"G9"` (e.g. `1.2345679f` → `1.23456788`,
/// `0.33333334f` → `0.333333343`; `EnsureDecimalPlace` appends `.0` to a whole
/// number). Non-finite values are the quoted JSON strings Json.NET's default
/// `FloatFormatHandling.String` emits (`"NaN"`, `"Infinity"`, `"-Infinity"`),
/// so `config.json` stays valid JSON for the next load (`PrefNum::from_str`
/// parses those spellings back as `f32`).
fn json_f32(value: f32) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "\"NaN\"".to_string()
        } else if value.is_sign_negative() {
            "\"-Infinity\"".to_string()
        } else {
            "\"Infinity\"".to_string()
        };
    }
    let mut text = net40_general_f32(value, 7);
    if text
        .parse::<f32>()
        .map_or(true, |back| back.to_bits() != value.to_bits())
    {
        text = net40_general_f32(value, 9);
    }
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

/// .NET Framework `Single.ToString("G<digits>")` for a finite value: round to
/// `digits` significant digits, emit fixed-point while the decimal exponent is
/// in `-4..digits` and scientific (`E+0X`) outside, with trailing zeros and a
/// bare decimal point stripped.
fn net40_general_f32(value: f32, digits: usize) -> String {
    let sci = format!("{:.*e}", digits - 1, value);
    let (mantissa, exp_text) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exponent: i32 = exp_text.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let mantissa = mantissa.trim_start_matches('-');
    let (int_part, frac_part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut all: String = format!("{int_part}{frac_part}");
    while all.len() > 1 && all.ends_with('0') {
        all.pop();
    }
    let sign = if negative { "-" } else { "" };
    if exponent >= -4 && exponent < digits as i32 {
        if exponent < 0 {
            let zeros = "0".repeat((-exponent - 1) as usize);
            format!("{sign}0.{zeros}{all}")
        } else {
            let point = exponent as usize + 1;
            if all.len() <= point {
                let pad = point - all.len();
                let mut out = all;
                out.push_str(&"0".repeat(pad));
                format!("{sign}{out}")
            } else {
                format!("{sign}{}.{}", &all[..point], &all[point..])
            }
        }
    } else {
        let mut m = all[..1].to_string();
        if all.len() > 1 {
            m.push('.');
            m.push_str(&all[1..]);
        }
        let exp_sign = if exponent < 0 { '-' } else { '+' };
        format!("{sign}{m}E{exp_sign}{:02}", exponent.abs())
    }
}

/// The JSON string *body* for a value [`Settings::to_json`] interpolates
/// between its own quotes: escapes `"`, `\` and the control characters, so a
/// hand-edited value (a `Language` with an embedded newline, a bind name) can
/// never break the document. The writer's keys are compile-time constants and
/// need no escaping.
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// The vanilla spelling that owns a port-only legacy alias (c21193): C#
/// `LoadSettings` reads only the vanilla key (`Main.cs:4614`, `:4606`, …), so
/// when both spellings appear in one file the vanilla key wins regardless of
/// line order and the alias is skipped.
fn alias_vanilla_key(key: &str) -> Option<&'static str> {
    match key {
        "HidePassword" => Some("HidePasswords"),
        "SettingPlayWhenUnfocused" => Some("PlayWhenUnfocused"),
        "PickupText" => Some("ShowItemText"),
        "InvasionProgressMode" => Some("InvasionBarMode"),
        "GamepadInstructions" => Some("GamepadDisableInstructionsDisplay"),
        "Quality" => Some("GraphicsQuality"),
        "BloodAndGore" => Some("GoreVisualsAllowed"),
        "MinersWobble" => Some("SettingsEnabled_MinersWobble"),
        "TilesSwayInWind" => Some("SettingsEnabled_TilesSwayInWind"),
        "SoundVolume" => Some("VolumeSound"),
        "AmbientVolume" => Some("VolumeAmbient"),
        "MusicVolume" => Some("VolumeMusic"),
        _ => None,
    }
}

/// The stored `LightingMode` byte (`Terraria.Graphics.Light.LightMode`:
/// White 0, Retro 1, Trippy 2, Color 3 — `LightMode.cs:3-9`) → the port's
/// internal `LightMode` order (`Color` 0, `White` 1, `Retro` 2, `Trippy` 3,
/// `tr-core/src/lighting/params.rs:12-17`). `None` for anything outside the
/// four enum members: a deliberate robustness deviation from C#'s unchecked
/// cast (`Main.cs:4655-4660`), recorded in docs/ANALYSIS.md (M6-SETTINGS).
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

/// One parsed top-level JSON object rendered as `"Key": <compact value>` lines
/// for the line-based [`Settings::parse`] walk. `JsonConvert.DeserializeObject
/// <Dictionary<string, object>>` (`IO/Preferences.cs:78-79`) is layout-
/// agnostic, so a valid one-line document parses exactly like the indented
/// `Preferences.Save` form. A non-object value yields no lines: the C#
/// deserialiser throws and `Preferences.Load`'s `catch` (`IO/Preferences.cs:
/// 105-108`) leaves the empty data, i.e. every option at its default.
fn value_lines(v: &serde_json::Value) -> String {
    let Some(map) = v.as_object() else {
        return String::new();
    };
    let mut out = String::new();
    for (key, value) in map {
        out.push_str(&serde_json::Value::String(key.clone()).to_string());
        out.push_str(": ");
        out.push_str(&value.to_string());
        out.push('\n');
    }
    out
}

/// `LoadResourcePacks` (`Main.cs:6806-6811`): the `"ResourcePacks"` array out
/// of the whole-file value; a non-array (or missing) key keeps the empty
/// `new JArray()` fallback [`Settings::default`] seeds.
fn resource_packs_from_value(v: &serde_json::Value) -> serde_json::Value {
    v.get("ResourcePacks")
        .filter(|packs| packs.is_array())
        .cloned()
        .unwrap_or_else(|| serde_json::Value::Array(vec![]))
}

/// `SecretSeedsTracker.GetStringsToSave` (`SecretSeedsTracker.cs:57-60`) as the
/// JSON array [`Settings::to_json`] interpolates: compact, one line, so the
/// line-based [`Settings::parse`] walk is never confused by a multi-line array
/// (the `"ResourcePacks"` convention).
fn secret_seeds_json(seeds: &[String]) -> String {
    serde_json::Value::Array(
        seeds
            .iter()
            .map(|s| serde_json::Value::String(s.clone()))
            .collect(),
    )
    .to_string()
}

/// `SecretSeed.TextThatWasUsedToUnlock` (`WorldGen.cs:505-506`):
/// `Regex.Replace(worldSeed, "[^a-zA-Z0-9 ]+", "")`.
fn secret_seed_unlock_text(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .collect()
}

/// `List<string>.Sort()` / `String.CompareTo` (`SecretSeedsTracker.cs:37-39`):
/// the culture-sensitive compare the port approximates with a case-folded
/// primary key and an ordinal tie-break (the same rule
/// `ui::secret_seeds_list::sort_rows` uses for `CustomSort`).
fn sort_secret_seed_texts(texts: &mut [String]) {
    texts.sort_by(|a, b| {
        a.to_ascii_lowercase()
            .cmp(&b.to_ascii_lowercase())
            .then_with(|| a.cmp(b))
    });
}

/// `SecretSeedsTracker.PrepareInterface` (`SecretSeedsTracker.cs:21-40`):
/// resolve every stored text through `CheckInputForSecretSeed`, drop the
/// unknown ones, de-duplicate by registry seed (`Distinct()`), replace each
/// entry with the seed's `TextThatWasUsedToUnlock` and sort.
fn normalise_secret_seeds(seeds: &[String]) -> Vec<String> {
    let mut resolved: Vec<(&'static str, String)> = Vec::new();
    for text in seeds {
        let Some(id) = tr_core::seeds::check_input_for_secret_seed(text) else {
            continue;
        };
        let unlock = secret_seed_unlock_text(text);
        if let Some(entry) = resolved.iter_mut().find(|(other, _)| *other == id) {
            // `CheckInputForSecretSeed` writes the text on the shared registry
            // object, so a later duplicate spelling overwrites it while
            // `Distinct()` keeps the first slot (`:26-31`, `WorldGen.cs:505-506`).
            entry.1 = unlock;
        } else {
            resolved.push((id, unlock));
        }
    }
    let mut out: Vec<String> = resolved.into_iter().map(|(_, text)| text).collect();
    sort_secret_seed_texts(&mut out);
    out
}

/// `SecretSeedsTracker.SetstringsFromConfig` (`Main.cs:4816`): the
/// `"SecretSeeds"` string array out of the whole-file value, kept **raw**
/// (`_seedsForConfig.AddRange(seedStrings)`, `SecretSeedsTracker.cs:16-19`):
/// the resolve/drop/dedupe/canonical/sort cleanup only runs in
/// `PrepareInterface` ([`Settings::prepare_secret_seeds`]) when the world
/// creation UI opens (`UIWorldCreation.cs:532`, `:201-204`). A missing key or
/// a non-array keeps the empty start (`SecretSeedsTracker.cs:8`).
fn secret_seeds_from_value(v: &serde_json::Value) -> Vec<String> {
    v.get("SecretSeeds")
        .and_then(|seeds| seeds.as_array())
        .map(|seeds| {
            seeds
                .iter()
                // A09-0384 / `Main.cs:4816`: Json.NET `JArray.ToObject<List<string>>()`
                // converts each scalar element with `Convert.ToString` (number →
                // its text, bool → "True"/"False"), so a numeric/boolean entry
                // survives the round trip instead of being dropped. Null stays
                // out: `SecretSeed.TryGet(null)` resolves to no seed
                // (`WorldGen.cs:475-477`) and `Vec<String>` cannot hold it.
                .filter_map(|s| match s {
                    serde_json::Value::String(text) => Some(text.clone()),
                    serde_json::Value::Number(n) => Some(n.to_string()),
                    serde_json::Value::Bool(true) => Some("True".to_string()),
                    serde_json::Value::Bool(false) => Some("False".to_string()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Keeps every top-level `config.json` entry the port does not model (the ~24
/// vanilla `SaveSettings` keys with no port field, `Main.cs:4364-4472`), so
/// [`Settings::to_json`] can write them back verbatim instead of dropping them.
fn extra_config_from_value(v: &serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    if let Some(map) = v.as_object() {
        for (key, value) in map {
            if !config_key_modelled(key) {
                out.insert(key.clone(), value.clone());
            }
        }
    }
    out
}

/// The `config.json` keys [`Settings::parse`] / [`Settings::to_json`] own: the
/// modelled vanilla names, the port's legacy aliases and the `Key*` bind rows.
/// Everything else loaded from a file is preserved in
/// [`Settings::extra_config`].
fn config_key_modelled(key: &str) -> bool {
    matches!(
        key,
        "ResetDefaultUIScale"
            | "AutoSave"
            | "AutoPause"
            | "WorldRollbacksToKeep"
            | "TeamNameplateDistance"
            | "MultiplayerNPCSmoothingRange"
            | "Language"
            | "KeyFavoriteModifier"
            | "Fullscreen"
            | "WindowMaximized"
            | "WindowBorderless"
            | "ControllerGlyphs"
            | "DisplayWidth"
            | "DisplayHeight"
            | "ThrottleWhenInactive"
            | "MapEnabled"
            | "HidePasswords"
            | "HidePassword"
            | "PlayWhenUnfocused"
            | "SettingPlayWhenUnfocused"
            | "ShowItemText"
            | "PickupText"
            | "LastLaunchedVersion"
            | "InvasionBarMode"
            | "InvasionProgressMode"
            | "PlacementPreview"
            | "HighlightNewItems"
            | "MouseShowBuildingGrid"
            | "GamepadDisableInstructionsDisplay"
            | "GamepadInstructions"
            | "BackgroundParallax"
            | "Parallax"
            | "FrameSkipMode"
            | "FrameSkip"
            | "LightingMode"
            | "GraphicsQuality"
            | "Quality"
            | "BackgroundEnabled"
            | "GoreVisualsAllowed"
            | "BloodAndGore"
            | "SettingsEnabled_MinersWobble"
            | "MinersWobble"
            | "SettingsEnabled_TilesSwayInWind"
            | "TilesSwayInWind"
            | "UseStormEffect"
            | "UseHeatDistortion"
            | "ForegroundSunlightEffects"
            | "WaveQuality"
            | "FlashyEffectsWorld"
            | "UseScreenShake"
            | "Zoom"
            | "UIScale"
            | "VolumeMusic"
            | "MusicVolume"
            | "VolumeSound"
            | "SoundVolume"
            | "VolumeAmbient"
            | "AmbientVolume"
            | "MapScale"
            | "MouseColor"
            | "MouseBorderColor"
            | "SmartCursorToggle"
            | "UseSmartAxeAfterSmartPickaxe"
            | "UseSmartCursorForCommonBlocks"
            | "DoorAutoOpeningMode"
            | "HoverControlMode"
            | "DashControlMode"
            | "SettingsEnabled_AutoReuseAllItems"
            | "CraftFromNearbyChests"
            | "StackToChestsPreferredMode"
            | "LockOnPriority"
            | "TitleMusic"
            | "ReverseUpDownForArmorSetBonuses"
            | "DisableLeftShiftTrashCan"
            | "DisableQuickTrash"
            | "PlayerResourcesSet"
            | "PortraitPreference"
            | "ShowBossBarHealthText"
            | "FlashyEffectsInterface"
            | "SettingsEnabled_OpaqueBoxBehindTooltips"
            | "ShowLoadoutShareHint"
            | "ResourcePacks"
            | "SecretSeeds"
            | "MinimapFrame"
            | "ThickMouseEdges"
            | "ThickMouseEdgesPackedColor"
            | "MouseColorR"
            | "MouseColorG"
            | "MouseColorB"
            | "KeyUp"
            | "KeyDown"
            | "KeyLeft"
            | "KeyRight"
            | "KeyJump"
            | "KeyThrowItem"
            | "KeyInventory"
            | "KeyQuickHeal"
            | "KeyQuickMana"
            | "KeyQuickBuff"
            | "KeyUseHook"
            | "KeyAutoSelect"
            | "KeySmartCursor"
            | "KeyMount"
            | "KeyMapStyle"
            | "KeyFullscreenMap"
            | "KeyMapZoomIn"
            | "KeyMapZoomOut"
            | "KeyMapAlphaUp"
            | "KeyMapAlphaDown"
    )
}

/// Converts one entry of a colour `Dictionary<string, byte>`
/// (`Main.cs:4704-4735`, `IO/Preferences.cs:205-207`) the way Json.NET's
/// `Convert.ChangeType` does: an in-range JSON number (integer, float or
/// exponent — `Convert.ToByte(double)` rounds half-to-even and throws outside
/// `0..=255`) or bool (`true` → 1, `false` → 0), or a quoted integer string
/// parsed by `Byte.Parse`. `None` when the conversion throws — Json.NET then
/// rejects the whole dictionary.
fn color_dict_byte(value: &serde_json::Value) -> Option<u8> {
    match value {
        serde_json::Value::Number(n) => pref_u8_opt(&n.to_string()),
        serde_json::Value::String(s) => {
            let v: i32 = s.trim().parse().ok()?;
            u8::try_from(v).ok()
        }
        serde_json::Value::Bool(b) => Some(u8::from(*b)),
        _ => None,
    }
}

/// One R/G/B/A token of an indented colour dict as a `byte` (the one-line
/// form goes through [`dict_channels`]). Parses the token as a JSON value so
/// numbers, quoted strings and bools follow [`color_dict_byte`].
fn dict_channel_byte(token: &str) -> Option<u8> {
    let t = token.trim().trim_end_matches('}').trim();
    let value: serde_json::Value = serde_json::from_str(t).ok()?;
    color_dict_byte(&value)
}

/// The present R/G/B/A channels of a one-line colour dict
/// (`"MouseColor": {"R": 255, ...}`). Json.NET deserialises the whole value
/// as `Dictionary<string, byte>` (`Main.cs:4704-4735`,
/// `IO/Preferences.cs:205-207`): every entry, including an unknown key, must
/// convert to a `byte` (see [`color_dict_byte`]) or the whole dict is
/// rejected — `Preferences.Get` catches and returns the empty default dict,
/// so `LoadSettings` applies none of the channels (`:205-222`) — and a later
/// duplicate key overwrites the earlier one. A partial dict still keeps the
/// untouched channels (`TryGetValue`, `:4706-4735`).
fn dict_channels(dict: &str) -> Option<[Option<u8>; 4]> {
    let dict = dict.trim();
    if !dict.starts_with('{') || !dict.ends_with('}') {
        return None;
    }
    let parsed: serde_json::Value = serde_json::from_str(dict).ok()?;
    let map = parsed.as_object()?;
    let mut channels = [None; 4];
    for (key, value) in map {
        let byte = color_dict_byte(value)?;
        match key.as_str() {
            "R" => channels[0] = Some(byte),
            "G" => channels[1] = Some(byte),
            "B" => channels[2] = Some(byte),
            "A" => channels[3] = Some(byte),
            _ => {}
        }
    }
    Some(channels)
}

/// Writes the parsed channels of one colour dict into `me`: the border dict
/// carries R/G/B/A, the cursor dict only R/G/B (`Main.cs:4704-4735`).
fn apply_color_channels(me: &mut Settings, border: bool, channels: [Option<u8>; 4]) {
    for (slot, byte) in channels.into_iter().enumerate() {
        let Some(byte) = byte else { continue };
        if border {
            me.mouse_border_color[slot] = byte;
        } else if slot < 3 {
            me.mouse_color[slot] = byte;
        }
    }
}

/// Buffered channels of one indented (`Preferences.Save` `Formatting.Indented`)
/// colour dict: parsed atomically, so a single invalid present channel rejects
/// the whole dict (`Main.cs:4704-4735`, `IO/Preferences.cs:205-222`).
fn apply_buffered_color_channels(me: &mut Settings, border: bool, tokens: [Option<&str>; 4]) {
    let mut channels = [None; 4];
    for (slot, token) in tokens.into_iter().enumerate() {
        let Some(token) = token else { continue };
        let Some(byte) = dict_channel_byte(token) else {
            return;
        };
        channels[slot] = Some(byte);
    }
    apply_color_channels(me, border, channels);
}

/// `configuration.Get("LastLaunchedVersion", ref currentValue)` with
/// `currentValue = 0` (`Main.cs:4538-4539`): `Preferences.Get<int>`
/// (`IO/Preferences.cs:193-224`) keeps 0 for a missing or unconvertible value,
/// rounds a JSON float through `Convert.ToInt32(double)`, parses a quoted
/// numeric string and maps a bool to 1/0.
fn last_launched_version_from_value(v: &serde_json::Value) -> i32 {
    match v.get("LastLaunchedVersion") {
        Some(serde_json::Value::Number(n)) => pref_num_opt::<i32>(&n.to_string()).unwrap_or(0),
        Some(serde_json::Value::String(s)) => s.trim().parse::<i32>().unwrap_or(0),
        Some(serde_json::Value::Bool(b)) => i32::from(*b),
        _ => 0,
    }
}

/// `Preferences.cs:129-141` — clear the read-only attribute, write the file,
/// then set it back to `Normal` (the C# `File.SetAttributes` calls).
fn write_config_text(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if let Ok(metadata) = std::fs::metadata(path) {
        let mut permissions = metadata.permissions();
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions)?;
    }
    std::fs::write(path, text)?;
    let mut permissions = std::fs::metadata(path)?.permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(path, permissions)
}

/// A09-0190 — `File.ReadAllText` (`IO/Preferences.cs:78`) / `StreamReader`
/// BOM detection: a UTF-32/UTF-16 BOM selects that encoding (the 4-byte
/// UTF-32 forms are checked before the 2-byte UTF-16 form they start with); a
/// UTF-8 BOM is left in as U+FEFF for the caller's `strip_prefix`; with no BOM
/// the bytes are UTF-8 decoded with .NET's replacement fallback, so an invalid
/// byte becomes U+FFFD instead of making the whole config unreadable.
fn decode_config_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFFu8, 0xFE, 0x00, 0x00][..]) {
        return decode_utf32(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0x00u8, 0x00, 0xFE, 0xFF][..]) {
        return decode_utf32(rest, false);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFFu8, 0xFE][..]) {
        return decode_utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFEu8, 0xFF][..]) {
        return decode_utf16(rest, false);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    char::decode_utf16(bytes.chunks_exact(2).map(|c| {
        if little_endian {
            u16::from_le_bytes([c[0], c[1]])
        } else {
            u16::from_be_bytes([c[0], c[1]])
        }
    }))
    .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
    .collect()
}

fn decode_utf32(bytes: &[u8], little_endian: bool) -> String {
    bytes
        .chunks_exact(4)
        .map(|c| {
            let n = if little_endian {
                u32::from_le_bytes([c[0], c[1], c[2], c[3]])
            } else {
                u32::from_be_bytes([c[0], c[1], c[2], c[3]])
            };
            char::from_u32(n).unwrap_or(char::REPLACEMENT_CHARACTER)
        })
        .collect()
}

/// A08-0073 — the presence of the 20 legacy `Key*` rows in a parsed config:
/// `Preferences.Get<string>(key, null)` returns non-null only for a present
/// scalar (`Convert.ChangeType` to `string`), leaving `null` for an absent
/// key, JSON `null`, an object or an array (`IO/Preferences.cs:193-229`).
fn legacy_key_rows_presence_from_value(v: &serde_json::Value) -> [bool; 20] {
    let present = |key: &str| {
        matches!(
            v.get(key),
            Some(serde_json::Value::String(_))
                | Some(serde_json::Value::Number(_))
                | Some(serde_json::Value::Bool(_))
        )
    };
    let mut out = [false; 20];
    for (slot, key) in crate::input_map::Action::CONFIG_KEYS.iter().enumerate() {
        out[slot] = present(key);
    }
    for (slot, key) in crate::input_map::MapAction::CONFIG_KEYS.iter().enumerate() {
        out[crate::input_map::BIND_COUNT + slot] = present(key);
    }
    out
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
        // `Main.SettingPlayWhenUnfocused = false` (`Main.cs:270`) — the
        // port's `true` was a plain parity break.
        assert!(!s.play_when_unfocused);
        assert!(s.placement_preview);
        assert!(!s.tile_grid);
        // `Main.bgScroll` is a plain static (`Main.cs:2625`) that a fresh config
        // seeds to 60: `caveParallax = 0.88f` (`Main.cs:1212`) survives the
        // keyless `Get("Parallax", ...)`, then `(int)((1f - 0.88f) * 500f)` = 60
        // and the keyless `Get("BackgroundParallax", ...)` keeps it
        // (`Main.cs:4662-4665`).
        assert_eq!(s.parallax_scroll, 60);
        // `Main.FrameSkipMode = FrameSkipMode.Subtle` (`Main.cs:2271`), the
        // enum's 2 (`FrameSkipMode.cs:3-8`) — the port's 0 (Off) was wrong.
        assert_eq!(s.frame_skip, 2);
        assert_eq!(s.light_mode, 0);
        assert_eq!(s.quality, 0);
        // `Main.Setting_UseReducedMaxLiquids = false` (`Main.cs:67008`) —
        // dedicated-server-config-only, no config key.
        assert!(!s.reduced_max_liquids);
        assert!(s.background);
        assert!(s.blood);
        // `Main.invasionProgressMode = 2` (`Main.cs:2029`).
        assert_eq!(s.event_progress, 2);
        // `Main.musicVolume = 1f` (`Main.cs:1456`), `Main.soundVolume = 1f`
        // (`:1460`), `Main.ambientVolume = 1f` (`:1458`).
        assert_eq!(s.music_volume, 1.0);
        assert_eq!(s.sound_volume, 1.0);
        assert_eq!(s.ambient_volume, 1.0);
        assert_eq!(s.map_scale, 1.0);
        assert_eq!(s.minimap_frame, "Default");
        // `Main.mouseColor = new Color(255, 50, 95)` (`Main.cs:2251`) and
        // `Main.MouseBorderColor = new Color(64, 64, 64, 64)` (`:278`): the
        // static-initializer defaults, not field declarations.
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        assert_eq!(s.mouse_border_color, [64, 64, 64, 64]);
        // `Main.cSmartCursorModeIsToggleAndNotHold = true` (`:2191`); the two
        // `SmartCursorSettings` statics are plain bools (`Player.cs:331-334`).
        assert!(s.smart_cursor_toggle);
        assert!(!s.smart_axe_first);
        assert!(!s.smart_blocks);
        // `DoorOpeningHelper.PreferenceSettings = EnabledForEverything`
        // (`DoorOpeningHelper.cs:216`), `Player.Settings.HoverControl = Hold`
        // (`Player.cs:358/407`), `SettingsEnabled_AutoReuseAllItems = false`
        // (`Main.cs:264`), `StackToChestsPreferredMode =
        // QuickStackToNearbyChests` (`Player.cs:354/405`) and
        // `SettingsEnabled_OpaqueBoxBehindTooltips = true` (`Main.cs:272`).
        assert_eq!(s.smart_doors, 2);
        assert_eq!(s.hover_control, 0);
        assert!(!s.auto_reuse_all);
        assert_eq!(s.stack_to_chests_mode, 0);
        assert!(s.opaque_tooltip_box);
        // `LockOnHelper.UseMode` boots into ThreeDS: `LoadSettings` clamps the
        // keyless -1 to 0 and remaps FocusTarget to ThreeDS
        // (`Main.cs:4752-4766`).
        assert_eq!(s.lock_on_priority, 2);
        // The menuMode 2008 statics (`Main.cs:435-445`), not the field
        // declarations (`Main.cs:427-433`).
        assert!(s.use_storm_effects);
        assert!(s.foreground_sunlight);
        assert!(s.use_heat_distortion);
        assert_eq!(s.wave_quality, 3);
        assert!(s.use_screen_shake);
        assert!(s.flashy_effects_world);
        // The Task 5 statics: `Main.ReversedUpDownArmorSetBonuses` is a plain
        // static (`Main.cs:276`), the `ItemSlot.Options` defaults live in the
        // `static Options()` ctor (`ItemSlot.cs:36-37`), the resource-set key
        // defaults to vanilla's `"New"` (`PlayerResourceSetsManager.cs:28`),
        // the portrait enum's 0 is Detailed (`Main.cs:186-189`), `ShowText`
        // is true from the static ctor (`BigProgressBarSystem.cs:42`) and
        // `FlashyEffectsInterface` defaults true (`Main.cs:447`).
        assert!(!s.reversed_armor_bonuses);
        assert!(s.disable_left_shift_trash);
        assert!(!s.quick_trash);
        assert_eq!(s.resource_sets, "New");
        assert_eq!(s.portrait_preference, 0);
        assert!(s.boss_bar_text, "the static ctor sets ShowText = true");
        assert!(s.flashy_effects_interface);
        // `Player.Settings.ShowLoadoutShareHint = true` (static ctor,
        // `Player.cs:368`).
        assert!(s.show_loadout_share_hint);
    }

    /// `Main.SaveSettings`'s display block (`Main.cs:4400-4401`) and
    /// `LoadSettings`'s read-back (`:4574-4575`): the vanilla key names, the
    /// static defaults and `Preferences.Get`'s keep-the-default parse failure.
    #[test]
    fn the_display_block_reads_the_vanilla_keys() {
        // `screenMaximized`/`screenBorderless` are true (`Main.cs:1756`/`:1758`),
        // `startFullscreen` is a plain false bool (`:2331`); C#'s static
        // `PendingResolutionWidth/Height` are 800x600 (`:2009-2011`), while the
        // port's 1600x900 is its headless boot-window placeholder (`app/loop.rs`).
        let d = Settings::default();
        assert!(!d.fullscreen);
        assert!(d.window_maximized);
        assert!(d.window_borderless);
        assert_eq!((d.display_width, d.display_height), (1600, 900));
        // The vanilla names (a current file: the display bools are gated on
        // `LastLaunchedVersion >= 219`, `:4545-4551`).
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 329,\n  \"Fullscreen\": true,\n  \
             \"WindowMaximized\": false,\n  \"WindowBorderless\": false,\n  \
             \"DisplayWidth\": 1920,\n  \"DisplayHeight\": 1080\n}\n",
        );
        assert!(s.fullscreen);
        assert!(!s.window_maximized);
        assert!(!s.window_borderless);
        assert_eq!((s.display_width, s.display_height), (1920, 1080));
        // A malformed int keeps the default (the `Get` Convert.ChangeType arm);
        // a float for an int field rounds like `Convert.ToInt32` (`9.5` → 10).
        let bad = Settings::parse(
            "\"LastLaunchedVersion\": 329,\n\"DisplayWidth\": NULL,\n\"DisplayHeight\": 9.5\n",
        );
        assert_eq!(bad.display_width, 1600);
        assert_eq!(bad.display_height, 10, "Convert.ToInt32(9.5) rounds");
        // A quoted number is the `string` `Convert.ChangeType` parses.
        let quoted = Settings::parse(
            "\"LastLaunchedVersion\": 329,\n\"DisplayWidth\": \"1680\",\n\"DisplayHeight\": \"1050\"\n",
        );
        assert_eq!((quoted.display_width, quoted.display_height), (1680, 1050));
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
        // `Main.cs:4400-4401`: the display block.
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
        s.smart_doors = 1;
        s.hover_control = 1;
        s.auto_reuse_all = true;
        s.stack_to_chests_mode = 1;
        s.opaque_tooltip_box = false;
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
        // `Main.cs:4400-4401`: the display block round-trips.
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
        assert_eq!(back.smart_doors, 1);
        assert_eq!(back.hover_control, 1);
        assert!(back.auto_reuse_all);
        assert_eq!(back.stack_to_chests_mode, 1);
        assert!(!back.opaque_tooltip_box);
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

    /// `SaveResourcePacks`/`LoadResourcePacks` (`Main.cs:6806-6821`): the
    /// `"ResourcePacks"` array round-trips through `to_json` + the whole-file
    /// parse (`Preferences.Load` deserialises the document, so the array is
    /// read like every other key).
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
        let back = Settings::parse(&text);
        assert_eq!(
            back.resource_packs,
            s.resource_packs,
            "parse deserialises the whole document like `Preferences.Load` (`IO/Preferences.cs:78-79`)"
        );
        // The `load` extraction step (`LoadResourcePacks`, `:6810`) through the
        // helper `load` itself calls, not a copy of its body.
        let loaded = Settings::from_config_text(&text);
        assert_eq!(loaded.resource_packs, s.resource_packs);
        // A non-array value keeps the `new JArray()` default (`:6810`).
        let v: serde_json::Value = serde_json::from_str("{\"ResourcePacks\": 7}").unwrap();
        assert_eq!(
            resource_packs_from_value(&v),
            serde_json::Value::Array(vec![])
        );
        // A readable-but-malformed file is ignored wholesale, like
        // `Preferences.Load`'s `catch` (`IO/Preferences.cs:105-108`): no
        // partially applied option and no half-read pack list.
        let broken = Settings::from_config_text("{\n \"AutoSave\": false, \"ResourcePacks\": [");
        assert!(broken.auto_save, "the truncated file is not partially applied");
        assert_eq!(broken.resource_packs, serde_json::Value::Array(vec![]));
        // `Settings::path()` is `config.json` under the save root (the world
        // dir's parent, `Main.SavePath`).
        if let Some(p) = Settings::path() {
            assert_eq!(p.file_name().and_then(|n| n.to_str()), Some("config.json"));
        }
    }

    /// `SecretSeedsTracker` persistence (`Main.cs:4472`/`:4816`,
    /// `SecretSeedsTracker.cs:47-60`): the `"SecretSeeds"` array round-trips
    /// through `to_json` + the whole-file extraction, `track_secret_seed`
    /// dedupes by resolved registry id (`AddSeedToTrack`'s
    /// `!_seedsForInterface.Contains(seed)`) and ignores unknown input.
    #[test]
    fn secret_seeds_array_round_trips_and_track_dedupes() {
        let mut s = Settings::default();
        // `SecretSeed.Enable` → `AddSeedToTrack` (`WorldGen.cs:518`).
        assert!(s.track_secret_seed("pumpkin season"));
        assert!(!s.track_secret_seed("pumpkinseason"), "same registry id");
        assert!(!s.track_secret_seed("not a seed"), "`SeedHasSecret` false");
        assert_eq!(s.secret_seeds, ["pumpkin season"]);
        let text = s.to_json();
        assert!(
            text.contains("\"SecretSeeds\": [\"pumpkin season\"]"),
            "compact one-line array"
        );
        assert_eq!(
            Settings::parse(&text).secret_seeds,
            ["pumpkin season"],
            "parse deserialises the whole document like `Preferences.Load` (`IO/Preferences.cs:78-79`)"
        );
        assert_eq!(
            Settings::from_config_text(&text).secret_seeds,
            ["pumpkin season"]
        );
        // A non-array keeps the empty start (`SecretSeedsTracker.cs:8`).
        let v: serde_json::Value = serde_json::from_str("{\"SecretSeeds\": 7}").unwrap();
        assert!(secret_seeds_from_value(&v).is_empty());
    }

    /// A09-0384 / `Main.cs:4811-4817`: `JArray.ToObject<List<string>>()`
    /// converts scalar elements with `Convert.ToString`, so a numeric or
    /// boolean entry survives the load/save round trip instead of being
    /// dropped; nulls resolve to no seed anyway (`WorldGen.cs:475-477`).
    #[test]
    fn a09_0384_secret_seeds_keep_scalar_elements_as_strings() {
        let v: serde_json::Value = serde_json::from_str(
            "{\"SecretSeeds\":[123, \"not the bees\", true, false, null, 1.5]}",
        )
        .unwrap();
        assert_eq!(
            secret_seeds_from_value(&v),
            ["123", "not the bees", "True", "False", "1.5"]
        );
        let s = Settings::from_config_text("{\"SecretSeeds\":[123, true]}");
        assert_eq!(s.secret_seeds, ["123", "True"]);
        serde_json::from_str::<serde_json::Value>(&s.to_json())
            .expect("the rewritten config stays valid JSON");
        assert!(s.to_json().contains("\"SecretSeeds\": [\"123\",\"True\"]"));
    }

    /// c2291: `SecretSeedsTracker.PrepareInterface`
    /// (`SecretSeedsTracker.cs:21-40`) resolves every stored text through
    /// `CheckInputForSecretSeed` (`WorldGen.cs:505-506` sets
    /// `TextThatWasUsedToUnlock = Regex.Replace(input, "[^a-zA-Z0-9 ]+", "")`),
    /// drops unknown seeds, keeps one entry per registry seed (`Distinct()`),
    /// replaces the text with the canonical `TextThatWasUsedToUnlock` and
    /// sorts; `SetstringsFromConfig` (`:16-19`) keeps the raw list and
    /// `AddSeedToTrack` (`:47-55`) appends the filtered text unsorted.
    #[test]
    fn secret_seeds_normalise_like_prepare_interface() {
        let v: serde_json::Value = serde_json::from_str(
            "{\"SecretSeeds\":[\"unknown seed\",\"Pumpkin Season!!\",\"arachnophobia\",\
             \"pumpkinseason\",\"ARACHNOPHOBIA?\"]}",
        )
        .unwrap();
        // `SetstringsFromConfig` stores the config array raw (`AddRange`).
        assert_eq!(
            secret_seeds_from_value(&v),
            [
                "unknown seed",
                "Pumpkin Season!!",
                "arachnophobia",
                "pumpkinseason",
                "ARACHNOPHOBIA?"
            ]
        );
        let mut loaded = Settings::from_config_text(
            "{\"SecretSeeds\":[\"unknown seed\",\"ARACHNOPHOBIA?\"]}",
        );
        assert_eq!(loaded.secret_seeds, ["unknown seed", "ARACHNOPHOBIA?"]);
        // `Pumpkin Season!!` and `pumpkinseason` are the same registry seed
        // (`Distinct()` keeps one); `CheckInputForSecretSeed` writes the text
        // on the shared registry object, so the later spelling wins; the
        // result is sorted like `_seedsForConfig.Sort()`. `PrepareInterface`
        // runs when the world creation UI opens (`UIWorldCreation.cs:532`).
        loaded.prepare_secret_seeds();
        assert_eq!(loaded.secret_seeds, ["ARACHNOPHOBIA"]);
        let mut s = Settings::default();
        assert!(s.track_secret_seed("pumpkin season"));
        assert!(s.track_secret_seed("Arachnophobia!!"));
        assert_eq!(
            s.secret_seeds,
            ["pumpkin season", "Arachnophobia"],
            "AddSeedToTrack appends unsorted (`SecretSeedsTracker.cs:51`)"
        );
        assert!(!s.track_secret_seed("arachnophobia"), "same registry seed");
        s.prepare_secret_seeds();
        assert_eq!(s.secret_seeds, ["Arachnophobia", "pumpkin season"]);
    }

    /// a19-settings-tests-1-1 — `Settings::save`/`load` driven end to end
    /// through a scratch file (the real `config.json` is never touched): the
    /// document the writer emits is what the reader parses, including the
    /// `ResourcePacks` array the line parser cannot walk.
    #[test]
    fn save_and_load_round_trip_through_a_file() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "terrustaria-settings-{}-{stamp}",
            std::process::id()
        ));
        let path = dir.join("config.json");
        let mut s = Settings::default();
        s.auto_save = false;
        s.parallax_scroll = 300; // the widened int survives the round trip
        s.event_progress = 300; // the raw enum int too (a19-settings-load-7)
        s.resource_packs = serde_json::json!([
            {"FileName": "alpha", "Enabled": true, "SortingOrder": 1},
        ]);
        s.save_to(&path).expect("the scratch save");
        let back = Settings::load_from(&path);
        assert_eq!(back.auto_save, s.auto_save);
        assert_eq!(back.parallax_scroll, 300);
        assert_eq!(back.event_progress, 300);
        assert_eq!(back.resource_packs, s.resource_packs);
        assert!(
            !back.needs_language_select,
            "the writer emits a Language key, so the picker stays off"
        );
        // A missing file keeps every default (`load`'s read-failure arm).
        let missing = Settings::load_from(&dir.join("absent.json"));
        assert!(missing.auto_save);
        assert!(missing.needs_language_select);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// c2281: `LoadSettings` ends with `if (currentValue != 329) { SaveSettings(); }`
    /// (`Main.cs:4895-4898`): a config at another version, with no version key
    /// (default 0, `:4538-4539`) or unreadable (Preferences.Load catch leaves
    /// empty data → 0) is rewritten in place as a v329 file with the values the
    /// load resolved; a v329 file that has already cleared `ResetDefaultUIScale`
    /// skips both the `SaveSettings` and the `TryPickingDefaultUIScale` save
    /// (`Main.cs:4509-4518`) and is left untouched. A v329 file *without* that
    /// key still reaches `TryPickingDefaultUIScale` → `Configuration.Save()`
    /// inside C#'s `LoadSettings` (`:4577-4584`); the port defers that pick and
    /// save to `main.rs` right after `load` (same end state, c21184).
    #[test]
    fn load_migrates_and_saves_a_config_that_is_not_v329() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "terrustaria-settings-migrate-{}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let path = dir.join("config.json");
        // An old config: parsed first, then migrated and saved as v329.
        std::fs::write(
            &path,
            "{\n  \"LastLaunchedVersion\": 200,\n  \"AutoSave\": false,\n  \"Language\": \"klingon\"\n}\n",
        )
        .expect("old config write");
        let loaded = Settings::load_from(&path);
        assert!(!loaded.auto_save, "the old file's value is loaded first");
        assert_eq!(loaded.language, "en-US", "unknown language normalises");
        let rewritten = std::fs::read_to_string(&path).expect("rewritten config");
        assert!(
            rewritten.contains("\"LastLaunchedVersion\": 329"),
            "SaveSettings rewrote the file at v329"
        );
        assert!(rewritten.contains("\"AutoSave\": false"));
        assert!(rewritten.contains("\"Language\": \"en-US\""));

        // No version key: `currentValue` starts 0 (`Main.cs:4538`) != 329.
        std::fs::write(&path, "{\n  \"AutoSave\": false\n}\n").expect("keyless write");
        let keyless = Settings::load_from(&path);
        assert!(!keyless.auto_save);
        let rewritten = std::fs::read_to_string(&path).expect("keyless rewrite");
        assert!(rewritten.contains("\"LastLaunchedVersion\": 329"));

        // Malformed JSON: Preferences.Load's catch leaves empty data, so the
        // defaults are saved over the file (`IO/Preferences.cs:105-108`).
        std::fs::write(&path, "not json").expect("broken write");
        let broken = Settings::load_from(&path);
        assert!(broken.auto_save, "a malformed file is the default");
        let rewritten = std::fs::read_to_string(&path).expect("broken rewrite");
        assert!(rewritten.contains("\"LastLaunchedVersion\": 329"));

        // A v329 file whose reset hint is already false is not rewritten:
        // `currentValue == 329` skips `SaveSettings` (`Main.cs:4895-4898`) and
        // `TryPickingDefaultUIScale` (`:4509-4518`) only saves when
        // `shouldSetDefaultUIScale` is set (`:4547` reads the stored false).
        let current_text =
            "{\n  \"LastLaunchedVersion\": 329,\n  \"ResetDefaultUIScale\": false,\n  \"AutoSave\": false\n}\n";
        std::fs::write(&path, current_text).expect("v329 write");
        let current = Settings::load_from(&path);
        assert!(!current.auto_save);
        assert!(!current.reset_default_ui_scale);
        assert_eq!(
            std::fs::read_to_string(&path).expect("v329 read"),
            current_text,
            "currentValue == 329 with no reset pick skips both saves"
        );
        // A v329 file with no `ResetDefaultUIScale` key: C# keeps
        // `shouldSetDefaultUIScale = true` (`Main.cs:2323`) and
        // `startFullscreen = false` (`:2331`), so `TryPickingDefaultUIScale`
        // (`:4577-4584` → `:4509-4518`) calls `Configuration.Put("UIScale", …)`
        // + `Configuration.Save()` and rewrites `config.json` even though
        // `SaveSettings` is skipped. The port's `load_from` has no display
        // height, so `main.rs` runs that pick + save right after `load`; the
        // pick save is `Preferences.Save` (the loaded `_data` only, A09-0379),
        // so UIScale is persisted and the absent hint key stays absent (static
        // `true` again on the next boot), not `"ResetDefaultUIScale": false`.
        let no_key = "{\n  \"LastLaunchedVersion\": 329,\n  \"AutoSave\": false\n}\n";
        std::fs::write(&path, no_key).expect("v329 no-key write");
        let mut deferred = Settings::load_from(&path);
        assert!(deferred.reset_default_ui_scale, "Main.cs:2323 static true");
        assert_eq!(
            std::fs::read_to_string(&path).expect("v329 no-key read"),
            no_key,
            "load_from defers the pick and its save to main.rs"
        );
        deferred.try_picking_default_ui_scale(1080.0);
        deferred
            .save_ui_scale_pick_to(&path)
            .expect("pick save");
        let picked = std::fs::read_to_string(&path).expect("picked read");
        assert!(
            picked.contains("\"UIScale\": 1.1"),
            "the pick persisted UIScale: {picked}"
        );
        assert!(
            !picked.contains("ResetDefaultUIScale"),
            "Preferences.Save does not run SaveSettings' Clear+Put(false): {picked}"
        );
        assert!(
            picked.contains("\"AutoSave\": false"),
            "the loaded keys survive the pick save: {picked}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `Main.cs:2453` / `:4592` / `:10941`: the first-run language picker is
    /// driven by key presence, not by the value.
    #[test]
    fn a_config_without_a_language_key_asks_for_the_language_picker() {
        assert!(Settings::default().needs_language_select);
        assert!(!Settings::from_config_text("{\"Language\": \"ru-RU\"}").needs_language_select);
        assert!(!Settings::from_config_text("{\n \"Language\": \"\"\n}").needs_language_select);
        assert!(Settings::from_config_text("{\"AutoSave\": true}").needs_language_select);
        assert!(Settings::from_config_text("not json").needs_language_select);
    }

    /// c2282: `Preferences.Load` deserialises the whole file as a dictionary
    /// (`IO/Preferences.cs:78-79`), so a valid compact single-line
    /// `config.json` (`{"LastLaunchedVersion":329,"DisplayWidth":1920,...}`)
    /// must apply every key, not just the indented writer layout.
    #[test]
    fn compact_one_line_config_loads_every_key() {
        let text = concat!(
            "{\"LastLaunchedVersion\":329,\"DisplayWidth\":1920,",
            "\"DisplayHeight\":1080,\"AutoSave\":false,\"HidePasswords\":true,",
            "\"MouseColor\":{\"R\":1,\"G\":2,\"B\":3},\"Language\":\"ru-RU\"}"
        );
        let s = Settings::from_config_text(text);
        assert_eq!((s.display_width, s.display_height), (1920, 1080));
        assert!(!s.auto_save);
        assert!(s.hide_password);
        assert_eq!(
            (s.mouse_color[0], s.mouse_color[1], s.mouse_color[2]),
            (1, 2, 3)
        );
        assert_eq!(s.language, "ru-RU");
        assert!(!s.needs_language_select);
        // The `LastLaunchedVersion` gate is read from the same parsed value:
        // a compact pre-219 config still skips the gated display bools.
        let old = Settings::from_config_text(
            "{\"LastLaunchedVersion\":200,\"Fullscreen\":true,\"VolumeMusic\":0.25}",
        );
        assert!(!old.fullscreen);
        assert_eq!(old.music_volume, 1.0);
        // A non-object document is rejected wholesale like the C# `catch`
        // (`IO/Preferences.cs:105-108`): defaults, no partial apply.
        let array = Settings::from_config_text("[{\"AutoSave\":false}]");
        assert!(array.auto_save);
        assert!(array.language == Settings::default().language);
    }

    #[test]
    fn effect_keys_read_the_vanilla_names() {
        // The vanilla keys verified against `Main.SaveSettings`/`LoadSettings`:
        // "UseStormEffect" is singular (`Main.cs:4431`, `:4692`),
        // "UseHeatDistortion" (`:4432`, `:4694`),
        // "ForegroundSunlightEffects" (`:4433`, `:4693`), "WaveQuality"
        // (`:4434`) load-clamped to 0..=3 (`:4696-4703`),
        // "FlashyEffectsWorld" (`:4466`, `:4607`), "UseScreenShake" (`:4469`,
        // `:4809`).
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
        // The load clamp (`Main.cs:4696-4703`).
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
        // C# casts 9 unchecked to an undefined `LightMode` (`Main.cs:4655-4660`);
        // the port deliberately keeps the default Color instead — a documented
        // robustness deviation (docs/ANALYSIS.md M6-SETTINGS; see the
        // `"LightingMode"` arm), not vanilla behaviour.
        assert_eq!(s.light_mode, 0, "out of range keeps the default (port deviation)");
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
            let text = format!("{{\n \"LastLaunchedVersion\": 329,\n \"LightingMode\": {stored}\n}}");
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

        // A non-default port mode survives a full `to_json` + `parse` round
        // trip: Trippy (the port's 3) is written as the C# 2 and read back.
        let mut w = Settings::default();
        w.light_mode = 3;
        assert_eq!(Settings::parse(&w.to_json()).light_mode, 3);

        // Out of range keeps the port's default Color: this is a deliberate
        // robustness deviation from C#, which stores the unchecked enum value
        // (`(LightMode)currentValue6`, `Main.cs:4655-4660`; 4/255/-1 stay in
        // `Lighting.Mode`), recorded in docs/ANALYSIS.md (M6-SETTINGS). Only
        // values inside the stored byte reach the translation; the non-numeric
        // tokens (`"x"`/`null`) fall through `Preferences.Get`'s catch to the
        // default in C# too (`IO/Preferences.cs:219-222`).
        for bad in ["4", "255", "-1", "\"x\"", "null"] {
            let text =
                format!("{{\n \"LastLaunchedVersion\": 329,\n \"LightingMode\": {bad}\n}}");
            let s = Settings::parse(&text);
            assert_eq!(
                s.light_mode, 0,
                "{bad} falls back to the default (port deviation)"
            );
        }
    }

    #[test]
    fn craft_from_nearby_chests_round_trips_the_vanilla_key() {
        // `configuration.Put("CraftFromNearbyChests",
        // Player.Settings.CraftFromNearbyChests)` (`Main.cs:4464`, `Get`
        // `:4807`) — the field
        // existed with no key, so it never survived a config round-trip.
        assert!(
            Settings::default().craft_from_nearby_chests,
            "Player.cs:356"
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
        // `Preferences.Get` (`Terraria/IO/Preferences.cs:193-229`): a JSON
        // `true`/`false` is itself, a number is `!= 0` (`Convert.ToBoolean`),
        // and a token `Convert.ChangeType` rejects (`null`, `"maybe"`) keeps
        // `currentValue` — the `catch` arm returns the `ref` default. The
        // field defaults true (`Player.cs:356`), so a dirty file leaves it on.
        // (The wave6 c1124 port replaced the old port-wide "anything but
        // `true` is false" coercion with this `pref_bool` arm.)
        for (token, expected) in [
            ("true", true),
            ("false", false),
            ("\"True\"", true),
            ("\"true\"", true),
            // `Convert.ToBoolean` trims the converted string.
            ("\" true \"", true),
            ("\" false \"", false),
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
        // Every rejected token above expects `true`, the field's own default,
        // so it cannot tell the `catch` arm from a wrong "coerce to true".
        // Repeat them on a `false`-default bool: `Main.HidePassword` starts
        // false (`Main.cs:274`) and `Convert.ToBoolean("1")` throws.
        for token in ["\"1\"", "\"maybe\"", "null", "TRUE!"] {
            let text = format!("{{\n \"HidePasswords\": {token}\n}}");
            assert!(
                !Settings::parse(&text).hide_password,
                "{token} keeps the false default of Preferences.Get<bool>"
            );
        }
        // c2293: `Preferences.Load` deserialises into
        // `Dictionary<string, object>` (`IO/Preferences.cs:78-79`), so a
        // repeated key keeps the LAST value; `configuration.Get(name, ref
        // Player.Settings.CraftFromNearbyChests)` (`Main.cs:4807`) then reads
        // it once and a failed `Convert.ChangeType` returns the `ref` default —
        // the static `true` (`Player.cs:356`), not the earlier line's `false`.
        let s = Settings::parse(
            "{\n \"CraftFromNearbyChests\": false,\n \
             \"CraftFromNearbyChests\": \"maybe\"\n}",
        );
        assert!(
            s.craft_from_nearby_chests,
            "the last duplicate wins and its failed convert keeps the static true"
        );
        // A key absent from the file leaves the default alone.
        assert!(
            Settings::parse("{}").craft_from_nearby_chests,
            "Player.cs:356"
        );
    }

    /// c2293: `Preferences.Load` deserialises the document into
    /// `Dictionary<string, object>` (`IO/Preferences.cs:78-79`) — one entry
    /// per key, the last JSON occurrence wins — and `LoadSettings` reads each
    /// key once via `Get(name, ref field)` (`IO/Preferences.cs:193-224`), so a
    /// failed conversion keeps the static default instead of an earlier line.
    #[test]
    fn duplicate_keys_keep_the_last_value_before_conversion() {
        // The last duplicate is a valid value: it wins over the earlier one.
        let s = Settings::parse(
            "{\n \"WorldRollbacksToKeep\": 5,\n \"WorldRollbacksToKeep\": 7\n}",
        );
        assert_eq!(s.world_rollbacks_to_keep, 7);
        // The last duplicate is unconvertible: `Get<int>` catches and returns
        // the seed (`WorldRollingBackupsCountToKeep = 2`, `Main.cs:1206`).
        let s = Settings::parse(
            "{\n \"WorldRollbacksToKeep\": 5,\n \"WorldRollbacksToKeep\": \"many\"\n}",
        );
        assert_eq!(s.world_rollbacks_to_keep, 2);
        // The whole-file reader gets the same result through serde_json's
        // last-wins map.
        let s = Settings::from_config_text(
            "{\"WorldRollbacksToKeep\":5,\"WorldRollbacksToKeep\":\"many\"}",
        );
        assert_eq!(s.world_rollbacks_to_keep, 2);
        // Distinct alias spellings are two dictionary keys, but the vanilla
        // spelling wins over its legacy alias regardless of line order.
        let s = Settings::parse(
            "{\n \"HidePassword\": false,\n \"HidePasswords\": true\n}",
        );
        assert!(s.hide_password);
    }

    #[test]
    fn parallax_scroll_reads_the_vanilla_key() {
        // `Main.SaveSettings` writes "BackgroundParallax" (`Main.cs:4406`) and
        // `LoadSettings` reads it back with `configuration.Get(..., ref
        // Main.bgScroll)` (`:4664`) after seeding it from the legacy float
        // (`:4662-4665`). That `Get` does not clamp: the slider only writes
        // 0..=100 (`:51642`), but any hand-edited int survives as stored
        // (the i32 field keeps a 256..=9999 token too, a19-settings-parse-save-5).
        // (The wave6 c1124 pass removed the port's old non-C# `.min(100)`.)
        let s = Settings::parse("{\n \"BackgroundParallax\": 50\n}");
        assert_eq!(s.parallax_scroll, 50);
        let s = Settings::parse("{\n \"BackgroundParallax\": 200\n}");
        assert_eq!(s.parallax_scroll, 200, "no C# clamp on the persisted int");
        // The i32 field keeps the C# int, so 256+ parses (the old u8 dropped it).
        let s = Settings::parse("{\n \"BackgroundParallax\": 500\n}");
        assert_eq!(s.parallax_scroll, 500, "the C# int field keeps 500");
        let s = Settings::parse("{\n \"BackgroundParallax\": 90\n}");
        assert_eq!(s.parallax_scroll, 90);
        // The pre-1.3 float still seeds the same field when the key is absent:
        // `Main.bgScroll = (int)((1f - caveParallax) * 500f)` (`:4663`).
        let s = Settings::parse("{\n \"Parallax\": 0.5\n}");
        assert_eq!(s.parallax_scroll, 250, "legacy float seeds bgScroll");
    }

    /// A09-0381 / `Main.cs:4662-4665`: the pre-1.3 `Parallax` migration is
    /// f32 arithmetic like the C# `(int)((1f - caveParallax) * 500f)`; in f64
    /// most decimals truncate one step lower (0.4 → 299, not 300).
    #[test]
    fn a09_0381_legacy_parallax_seeds_bgscroll_in_f32() {
        for (parallax, expected) in [
            ("0.4", 300),
            ("0.2", 400),
            ("0.1", 450),
            ("0.3", 350),
            ("0.05", 475),
            ("0.5", 250),
        ] {
            let s = Settings::parse(&format!(
                "{{\n \"LastLaunchedVersion\": 162,\n \"Parallax\": {parallax}\n}}"
            ));
            assert_eq!(s.parallax_scroll, expected, "Parallax {parallax}");
        }
        // A `BackgroundParallax` key still wins (`Main.cs:4664`).
        let s = Settings::parse(
            "{\n \"LastLaunchedVersion\": 162,\n \"Parallax\": 0.4,\n \
             \"BackgroundParallax\": 10\n}",
        );
        assert_eq!(s.parallax_scroll, 10);
    }

    #[test]
    fn colour_keys_read_the_vanilla_dictionaries() {
        // `Main.SaveSettings` writes the `"MouseColor"` R/G/B dictionary
        // (`Main.cs:4436-4441`) and `"MouseBorderColor"` with an `A` byte
        // (`:4442-4448`). The vanilla writer is `Formatting.Indented`
        // (`IO/Preferences.cs:48-53`) while the port writes one-line dicts (the
        // reader accepts both). `LoadSettings` reads the entries individually
        // (`:4704-4735`) and leaves the cursor colour's alpha alone.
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
        // A negative/exponent/over-range channel overflows `byte` in the C#
        // deserialiser, so the `Get` failure keeps the field: `-1` must not
        // become 1 and `1e3`/`300` must not become 1/255.
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": -1, \"G\": 1e3, \"B\": 300}\n}");
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        // A JSON string for a byte channel converts through Json.NET's
        // `Convert.ChangeType` (`IO/Preferences.cs:205-207`), so `"10"` is 10.
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": \"10\", \"G\": 20, \"B\": 30}\n}");
        assert_eq!(s.mouse_color, [10, 20, 30, 255]);
    }

    /// `Main.cs:4704-4735` + `IO/Preferences.cs:205-222`: `LoadSettings`
    /// deserialises the whole `MouseColor` / `MouseBorderColor` value as one
    /// `Dictionary<string, byte>`; Json.NET throws on any invalid channel,
    /// `Preferences.Get` catches and returns the empty default dict, so NO
    /// channel of that dict is applied. Both the one-line and the indented
    /// `Preferences.Save` form parse atomically.
    #[test]
    fn colour_dicts_are_applied_atomically_like_json_net() {
        // One bad + two valid channels (the finding's mixed case): all three
        // are ignored, the cursor colour keeps its default.
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": -1, \"G\": 20, \"B\": 30}\n}");
        assert_eq!(
            s.mouse_color,
            [255, 50, 95, 255],
            "one bad channel rejects the whole MouseColor dict"
        );
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": \"x\", \"G\": 20, \"B\": 30}\n}");
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        // A bad channel in the border dict rejects its valid R/G/B too.
        let s = Settings::parse(
            "{\n \"MouseBorderColor\": {\"R\": 40, \"G\": 50, \"B\": 60, \"A\": 300}\n}",
        );
        assert_eq!(s.mouse_border_color, [64, 64, 64, 64]);
        // The cursor dict's `A` still takes part in the byte conversion even
        // though `LoadSettings` only reads R/G/B from it (`TryGetValue` guards
        // at `:4706-4717`; the dictionary itself deserialises every entry).
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": 10, \"G\": 20, \"B\": 30, \"A\": -1}\n}");
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        // The indented `Preferences.Save` form is the same JSON object.
        let s = Settings::parse(
            "{\n  \"MouseColor\": {\n    \"R\": -1,\n    \"G\": 22,\n    \"B\": 23\n  }\n}\n",
        );
        assert_eq!(
            s.mouse_color,
            [255, 50, 95, 255],
            "the buffered indented dict is all-or-nothing"
        );
        let s = Settings::parse(
            "{\n  \"MouseBorderColor\": {\n    \"R\": 24,\n    \"G\": 25,\n    \
             \"B\": 26,\n    \"A\": 300\n  }\n}\n",
        );
        assert_eq!(s.mouse_border_color, [64, 64, 64, 64]);
    }

    /// c21171-c21179: Json.NET deserialises the colour value as
    /// `Dictionary<string, byte>`: in-range float/exponent numbers round
    /// half-to-even (`Convert.ToByte(double)`), bools map to 1/0, every entry
    /// (even an unknown key) must convert or the whole dict is rejected, and a
    /// duplicate key keeps the last value (`Main.cs:4704-4735`,
    /// `IO/Preferences.cs:205-207`).
    #[test]
    fn colour_dicts_follow_json_net_byte_conversion() {
        let s = Settings::parse(
            "{\n \"MouseBorderColor\": {\"R\": 10.0, \"G\": 1e2, \"B\": 127.5, \"A\": true}\n}",
        );
        assert_eq!(s.mouse_border_color, [10, 100, 128, 1]);
        let s = Settings::parse("{\n \"MouseBorderColor\": {\"R\": 5, \"R\": 20}\n}");
        assert_eq!(s.mouse_border_color, [20, 64, 64, 64]);
        // An unknown key with an unconvertible value rejects the whole dict ...
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": 10, \"X\": 300}\n}");
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": 10, \"X\": -1}\n}");
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": 10, \"X\": \"bogus\"}\n}");
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        // ... but a convertible unknown key is accepted (`Dictionary<string, byte>`).
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": 10, \"X\": 1}\n}");
        assert_eq!(s.mouse_color, [10, 50, 95, 255]);
        // Quoted non-integer strings stay invalid (`Byte.Parse`).
        let s = Settings::parse("{\n \"MouseColor\": {\"R\": \"10.5\", \"G\": 20, \"B\": 30}\n}");
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
    }

    /// c21143: the indented line-fallback walk validates unknown keys of the
    /// colour object too (each must convert to a `byte`, last duplicate wins,
    /// `Main.cs:4704-4735`, `IO/Preferences.cs:205-207`). Inputs omit the outer
    /// closing brace so `Settings::parse` takes the `parse_lines` fallback.
    #[test]
    fn indented_colour_dict_validates_unknown_keys() {
        let s = Settings::parse(
            "{\n  \"MouseColor\": {\n    \"R\": 10,\n    \"X\": \"bad\"\n  }\n",
        );
        assert_eq!(s.mouse_color, [255, 50, 95, 255]);
        let s = Settings::parse("{\n  \"MouseColor\": {\n    \"R\": 10,\n    \"X\": 1\n  }\n");
        assert_eq!(s.mouse_color, [10, 50, 95, 255]);
        let s = Settings::parse(
            "{\n  \"MouseColor\": {\n    \"R\": 10,\n    \"X\": \"bad\",\n    \"X\": 2\n  }\n",
        );
        assert_eq!(s.mouse_color, [10, 50, 95, 255]);
        let s = Settings::parse(
            "{\n  \"MouseBorderColor\": {\n    \"R\": 10.5,\n    \"G\": true,\n    \
             \"B\": \"30\",\n    \"A\": false\n  }\n",
        );
        assert_eq!(s.mouse_border_color, [10, 1, 30, 0]);
    }

    /// The Json.NET-indented form `Preferences.Save` actually writes
    /// (`IO/Preferences.cs:49-52`, `Formatting.Indented`): the `{` opener on the
    /// key's line, one channel per following line, then a `}` close
    /// (`Main.cs:4704-4735`). This is the `color_dict` state machine's only
    /// coverage — the per-line channel arm, the cursor dict's `A` guard and the
    /// close that clears the state.
    #[test]
    fn colour_keys_read_the_indented_json_net_form() {
        let s = Settings::parse(
            "{\n  \"MouseColor\": {\n    \"R\": 21,\n    \"G\": 22,\n    \"B\": 23,\n    \
             \"A\": 99\n  },\n  \"MouseBorderColor\": {\n    \"R\": 24,\n    \"G\": 25,\n    \
             \"B\": 26,\n    \"A\": 27\n  },\n  \"SmartCursorToggle\": false\n}\n",
        );
        // `LoadSettings` reads the cursor dict's R/G/B only and leaves its alpha
        // alone (`Main.cs:4704-4717`); the border dict carries all four (`:4718-4735`).
        assert_eq!(s.mouse_color, [21, 22, 23, 255], "the cursor A stays 255");
        assert_eq!(s.mouse_border_color, [24, 25, 26, 27]);
        // The `}` close clears `color_dict`; a stuck state would eat this key.
        assert!(!s.smart_cursor_toggle, "the dict close resets the state");
    }

    /// `DataStructures/ColorSlidersSet.cs:5-49` — the float state the cursor and
    /// border colour bars drag (`Main.mouseColorSlider`
    /// `Main.cs:2247`, `Main.mouseBorderColorSlider` `:2249`). It now lives on
    /// `Settings` and is seeded from the persisted bytes at load, exactly like
    /// the C# statics (`Main.cs:4892-4894`).
    #[test]
    fn colour_sliders_keep_the_float_hsl_state() {
        // The default seed: `Main.mouseColor = new Color(255, 50, 95)` and
        // `Main.MouseBorderColor = new Color(64, 64, 64, 64)` (`Main.cs:278`,
        // default from `Main.cs:2251`'s cursor colour) through `SetHSL` (`LoadSettings` `:4892-4893`).
        let s = Settings::default();
        let (h, sat, l) = crate::ui::color::rgb_to_hsl([255, 50, 95, 255]);
        assert!((f64::from(s.mouse_color_sliders.hue) - h).abs() < 1e-6);
        assert!((f64::from(s.mouse_color_sliders.saturation) - sat).abs() < 1e-6);
        assert!((f64::from(s.mouse_color_sliders.luminance) - l).abs() < 1e-6);
        // `GetColor` (`ColorSlidersSet.cs:30-35`) needs the untouched
        // `Alpha = 1f` (`:13`) to reproduce the opaque cursor colour.
        assert_eq!(s.mouse_color_sliders.alpha, 1.0);
        let col = s.mouse_color_sliders.color();
        for (got, want) in col.iter().zip([255u8, 50, 95, 255].iter()) {
            assert!(
                got.abs_diff(*want) <= 1,
                "GetColor {col:?} reproduces [255, 50, 95, 255]"
            );
        }
        // The border seed also sets `Alpha = (float)A / 255f` (`Main.cs:4894`).
        assert!((s.mouse_border_color_sliders.alpha - 64.0 / 255.0).abs() < 1e-6);
        let border = s.mouse_border_color_sliders.color();
        assert_eq!([border[0], border[1], border[2]], [64, 64, 64]);
        assert!(
            border[3].abs_diff(64) <= 1,
            "A = (byte)(Alpha * 255f): {border:?}"
        );

        // A load re-seeds from the file's dicts: the pair runs *after* the
        // R/G/B/A reads (`Main.cs:4892-4894`), so the sets match the bytes.
        let s = Settings::parse(
            "{\n \"MouseColor\": {\"R\": 10, \"G\": 20, \"B\": 30},\n \
             \"MouseBorderColor\": {\"R\": 40, \"G\": 50, \"B\": 60, \"A\": 70}\n}",
        );
        let (h, sat, l) = crate::ui::color::rgb_to_hsl(s.mouse_color);
        assert!((f64::from(s.mouse_color_sliders.hue) - h).abs() < 1e-6);
        assert!((f64::from(s.mouse_color_sliders.saturation) - sat).abs() < 1e-6);
        assert!((f64::from(s.mouse_color_sliders.luminance) - l).abs() < 1e-6);
        assert!((s.mouse_border_color_sliders.alpha - 70.0 / 255.0).abs() < 1e-6);
        // A keyless file keeps the defaults' seed.
        let d = Settings::parse("{}");
        assert_eq!(d.mouse_color_sliders, Settings::default().mouse_color_sliders);
    }

    /// The bar write (`IngameOptions.cs:1219-1220`, `:1379-1381`): a drag writes
    /// the *float* channel and re-derives the colour, so the stored channel is
    /// the exact value the user set — no HSL→byte→HSL drift between frames.
    #[test]
    fn colour_slider_writes_stay_float_exact() {
        let mut s = Settings::default();
        // `hSLVector.X = x` (`:1124`) hands the raw channel to `SetHSL`; the
        // old per-frame `rgb_to_hsl(mouse_color)` read quantised it to a byte.
        for v in [0.0, 0.123_456_79, 0.5, 0.999] {
            s.set_color_slider_value(false, ColorSliderChannel::Hue, v);
            assert_eq!(s.color_slider_value(false, ColorSliderChannel::Hue), v);
        }
        s.set_color_slider_value(false, ColorSliderChannel::Saturation, 0.25);
        assert_eq!(
            s.color_slider_value(false, ColorSliderChannel::Saturation),
            0.25
        );
        // The stored luminance is the raw vector Z; the bar fraction mapping
        // (`x * 0.85f + 0.15f`, `IngameOptions.cs:1197`) belongs to the call site.
        s.set_color_slider_value(false, ColorSliderChannel::Luminance, 0.42);
        assert_eq!(
            s.color_slider_value(false, ColorSliderChannel::Luminance),
            0.42
        );
        // `GetColor` still commits the quantised colour (`:1220`), cursor A 255.
        let out = crate::ui::color::hsl_to_rgb(
            f64::from(s.mouse_color_sliders.hue),
            f64::from(s.mouse_color_sliders.saturation),
            f64::from(s.mouse_color_sliders.luminance),
            255,
        );
        assert_eq!(s.mouse_color, out, "the cursor A stays 255");

        // The border alpha bar writes the set's `Alpha` and the A byte
        // (`ColorSlidersSet.cs:33`, truncation).
        s.set_color_slider_value(true, ColorSliderChannel::Alpha, 0.5);
        assert_eq!(s.color_slider_value(true, ColorSliderChannel::Alpha), 0.5);
        assert_eq!(s.mouse_border_color[3], 127);

        // A direct byte assignment is re-seeded by `reseed_color_sliders`
        // (`Main.cs:51628`/`:51695`), so the float state cannot drift.
        s.mouse_color = [1, 2, 3, 255];
        s.reseed_color_sliders();
        let (h, _, _) = crate::ui::color::rgb_to_hsl([1, 2, 3, 255]);
        let re_hue = s.color_slider_value(false, ColorSliderChannel::Hue);
        assert!((f64::from(re_hue) - h).abs() < 1e-6);

        // The HSL state is memory-only: `SaveSettings` puts R/G/B(/A) only
        // (`Main.cs:4436-4448`), so no new `config.json` key appears.
        let json = Settings::default().to_json();
        assert!(
            !json.contains("Hue") && !json.contains("Slider") && !json.contains("Saturation"),
            "the float slider state is not persisted: {json}"
        );
    }

    /// The save→load round trip of a gradual drag. `SaveSettings` writes the
    /// quantised R/G/B(/A) bytes only (`Main.cs:4436-4448`) and `LoadSettings`
    /// re-seeds the float sets from those bytes (`:4892-4894`), so a reload
    /// carries the drag forward at the nearest representable colour instead of
    /// losing it — and never invents a `config.json` key of its own.
    #[test]
    fn colour_slider_state_round_trips_through_the_saved_bytes() {
        let mut s = Settings::default();
        // A mid-drag hue (no byte triple reproduces this float exactly) plus a
        // half-open border alpha, as the bars write them (`IngameOptions.cs:1124`,
        // `:1334`).
        let dragged_hue = 0.123_456_79;
        s.set_color_slider_value(false, ColorSliderChannel::Hue, dragged_hue);
        s.set_color_slider_value(true, ColorSliderChannel::Alpha, 0.5);
        let saved_cursor = s.mouse_color;
        let saved_border = s.mouse_border_color;
        assert_eq!(saved_cursor[3], 255, "the cursor set keeps alpha 1f -> 255");
        assert_eq!(saved_border[3], 127, "GetColor truncates 0.5 * 255f");

        let back = Settings::parse(&s.to_json());
        // The persisted bytes survive the round trip ...
        assert_eq!(back.mouse_color, saved_cursor);
        assert_eq!(back.mouse_border_color, saved_border);
        // ... and the loaded sets are `SetHSL(bytes)` / `A / 255f`, exactly the
        // seed `LoadSettings` applies after the reads (`Main.cs:4892-4894`).
        let (h, sat, l) = crate::ui::color::rgb_to_hsl(saved_cursor);
        assert!((f64::from(back.mouse_color_sliders.hue) - h).abs() < 1e-6);
        assert!((f64::from(back.mouse_color_sliders.saturation) - sat).abs() < 1e-6);
        assert!((f64::from(back.mouse_color_sliders.luminance) - l).abs() < 1e-6);
        assert_eq!(back.mouse_color_sliders.alpha, 1.0, "cursor Alpha = 1f (:13)");
        let (h, sat, l) = crate::ui::color::rgb_to_hsl(saved_border);
        assert!((f64::from(back.mouse_border_color_sliders.hue) - h).abs() < 1e-6);
        assert!((f64::from(back.mouse_border_color_sliders.saturation) - sat).abs() < 1e-6);
        assert!((f64::from(back.mouse_border_color_sliders.luminance) - l).abs() < 1e-6);
        assert!((back.mouse_border_color_sliders.alpha - 127.0 / 255.0).abs() < 1e-6);
        // And `GetColor` of the reloaded set reproduces the stored colour (the
        // HSL->byte step allows the same 1-bit slack as the default seed).
        let repainted = back.mouse_border_color_sliders.color();
        for (got, want) in repainted.iter().zip(saved_border.iter()) {
            assert!(
                got.abs_diff(*want) <= 1,
                "GetColor {repainted:?} reproduces {saved_border:?}"
            );
        }
    }

    #[test]
    fn lock_on_priority_loads_through_the_vanilla_chain() {
        // `Main.cs:4752-4766`: the stored value clamps to 0..=2 and FocusTarget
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
        // (`Main.cs:4417`/`:4681`), "DisableLeftShiftTrashCan" (`:4413`/
        // `:4673`), "DisableQuickTrash" (`:4414`/`:4677`),
        // "PlayerResourcesSet" (`PlayerResourceSetsManager.cs:37`/`:28`),
        // "PortraitPreference" (`Main.cs:4471`/`:4808`),
        // "ShowBossBarHealthText" (`BigProgressBarSystem.cs:153`/`:158`),
        // "FlashyEffectsInterface" (`Main.cs:4467`/`:4608`).
        let s = Settings::parse(
            "{\n \"LastLaunchedVersion\": 329,\n \
             \"ReverseUpDownForArmorSetBonuses\": true,\n \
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
        // Main.DialoguePortraitPreference)` (`Main.cs:4808`) reads the int
        // unchecked; the draw's switch `_` arm renders values above 3 as
        // Detailed (`IngameOptions.cs:823-829`), so 4..=255 must be kept.
        // (The wave6 c1124 pass removed the port's old non-C# `.min(3)`.)
        let s = Settings::parse(
            "{\n \"LastLaunchedVersion\": 329,\n \"PortraitPreference\": 9\n}",
        );
        assert_eq!(s.portrait_preference, 9);
        // `PlayerResourceSetsManager.Configuration_OnLoad` defaults a missing
        // key to "New" (`:28`); `SetActive` resolves an unknown name to the
        // first registered set (`:62-70`) — "New" is inserted first (`:47`) —
        // and `SetActiveFrame` stores that resolved key (`:72-77`).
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

    /// A vanilla-shaped `config.json`: the ten renames (`Main.cs:4364-4471`),
    /// the `"HidePasswords"` spelling (`:4416`) and the already-verified keys.
    fn vanilla_renamed_config() -> &'static str {
        "{\n  \"LastLaunchedVersion\": 329,\n  \"AutoSave\": false,\n  \"AutoPause\": true,\n \
         \"Language\": \"ru-RU\",\n \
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
        // `HidePasswords` (`Main.cs:4416`, `Get` `:4679`).
        assert!(s.hide_password);
        assert!(s.play_when_unfocused);
        // `ShowItemText` (`:4407`, `Get` `:4666`).
        assert!(!s.pickup_text);
        // `InvasionBarMode` (`:4368`, `Get` `:4589`).
        assert_eq!(s.event_progress, 1);
        assert!(!s.placement_preview);
        assert!(!s.highlight_new_items);
        assert!(s.tile_grid);
        // `GamepadDisableInstructionsDisplay` (`Put` `:4423`, `Get` `:4684`):
        // the stored flag is "disable"; the port field is "shown" (`!disable`,
        // prints `menu[242]` "On" at `:51300`), so a config `false` reads
        // back as shown = true.
        assert!(s.gamepad_instructions);
        assert_eq!(s.parallax_scroll, 25);
        assert_eq!(s.frame_skip, 1);
        // The Phase 1 ordinal translation still rides on top of the renames:
        // vanilla's 1 is Retro, the port's 2.
        assert_eq!(s.light_mode, 2);
        // `GraphicsQuality` (`:4402`, `Get` `:4628`).
        assert_eq!(s.quality, 2);
        assert!(!s.background);
        // `GoreVisualsAllowed` (`:4373`, `Get` `:4606`).
        assert!(!s.blood);
        // `SettingsEnabled_MinersWobble` (`:4425`, `Get` `:4797`) and
        // `SettingsEnabled_TilesSwayInWind` (`:4429`, `Get` `:4800`).
        assert!(!s.miners_wobble);
        assert!(!s.tiles_sway);
        // The audio trio (`:4377-4379`, `Get` `:4612-4614`) — note the noun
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
        // Phase 1's key (`Main.cs:4464`, `Get` `:4807`) reads through the same file.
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
    fn tr_zoom_load_is_not_clamped_s1_b_5() {
        // S1-B-5 / Main.cs:16801-16815: the view-zoom keys clamp
        // GameZoomTarget to 1.0..2.0, and the draw matrix clamps it again
        // (`:61999`). The persisted value itself is **not** clamped on load:
        // `Main.GameZoomTarget = configuration.Get("Zoom", 1f)` (`:4740`)
        // (gated on a `>= 219` file, `:4738`) assigns the plain static float, so
        // a hand-edited 9.0/0.1 is stored raw and only clamped at those use
        // sites — in the port that is where the value is copied into `App.zoom`
        // (`app/loop.rs:381`), not here.
        // (The wave6 c1124 pass removed the port's old non-C# `.clamp(1.0, 2.0)`
        // on the read; the name says what the body proves.)
        let s = Settings::parse("{\n  \"LastLaunchedVersion\": 329,\n  \"Zoom\": 9.0\n}\n");
        assert_eq!(s.zoom, 9.0, "LoadSettings stores the persisted zoom raw");
        let s = Settings::parse("{\n  \"LastLaunchedVersion\": 329,\n  \"Zoom\": 0.1\n}\n");
        assert_eq!(s.zoom, 0.1, "LoadSettings stores the persisted zoom raw");
        let s = Settings::parse("{\n  \"LastLaunchedVersion\": 329,\n  \"Zoom\": 1.5\n}\n");
        assert_eq!(s.zoom, 1.5, "an in-range value is untouched");
    }

    #[test]
    fn reset_default_ui_scale_reads_the_vanilla_hint() {
        // `Main.shouldSetDefaultUIScale` starts `true` (`Main.cs:2323`), the
        // stored key overwrites it (`:4547`, gated on a `>= 219` file) and
        // `SaveSettings` writes the literal `false` the boot pick leaves behind
        // (`:4364`).
        assert!(Settings::default().reset_default_ui_scale, "Main.cs:2323");
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 329,\n  \"ResetDefaultUIScale\": true\n}\n",
        );
        assert!(s.reset_default_ui_scale, "the stored hint is read back");
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 329,\n  \"ResetDefaultUIScale\": false\n}\n",
        );
        assert!(!s.reset_default_ui_scale);
        // A missing key keeps the static default.
        assert!(Settings::parse("{}").reset_default_ui_scale);
        // A pre-1.4 file never reads the key (`:4545-4551`).
        assert!(
            Settings::parse(
                "{\n  \"LastLaunchedVersion\": 200,\n  \"ResetDefaultUIScale\": false\n}\n"
            )
            .reset_default_ui_scale,
            "the pre-219 gate keeps the static true"
        );
        // The writer emits the C# constant, not the loaded hint.
        assert!(
            Settings::default()
                .to_json()
                .contains("\"ResetDefaultUIScale\": false,"),
            "SaveSettings puts the literal false (Main.cs:4364)"
        );
    }

    /// c2077 — `Main.ThrottleWhenInactive` (`Main.cs:2275`, `:4457`, `:4784`):
    /// default true, the persisted key is read back and written out.
    #[test]
    fn throttle_when_inactive_round_trips_the_vanilla_key() {
        assert!(Settings::default().throttle_when_inactive, "Main.cs:2275");
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 329,\n  \"ThrottleWhenInactive\": false\n}\n",
        );
        assert!(!s.throttle_when_inactive, "the stored false is read back");
        assert!(Settings::parse("{}").throttle_when_inactive, "missing keeps true");
        assert!(
            Settings::default()
                .to_json()
                .contains("\"ThrottleWhenInactive\": true,"),
            "SaveSettings writes the key (Main.cs:4457)"
        );
        let mut s = Settings::default();
        s.throttle_when_inactive = false;
        assert!(!Settings::parse(&s.to_json()).throttle_when_inactive);
    }

    /// `Main.TryPickingDefaultUIScale` (`Main.cs:4509-4518`): the fresh-install
    /// / reset pick is `displayHeight / 1080f * 1.1f`, clamped by `UIScaleMax`,
    /// then the flag is cleared so a second boot keeps the stored scale.
    #[test]
    fn try_picking_the_default_ui_scale_matches_the_c_sharp() {
        let mut s = Settings::default();
        s.try_picking_default_ui_scale(1080.0);
        assert!((s.ui_scale - 1.1).abs() < 1e-6, "1080/1080*1.1");
        assert!(!s.reset_default_ui_scale, "the pick clears the flag");
        // The pick writes the **wanted** scale raw (`:4513-4518`); the setter
        // only clamps a too-large value *down* to `UIScaleMax`
        // (`:2764-2768`), never up, so the applied value is the raw pick here.
        let mut s = Settings::default();
        s.try_picking_default_ui_scale(720.0);
        assert!((s.ui_scale - 720.0 / 1080.0 * 1.1).abs() < 1e-6);
        assert!(
            (s.applied_ui_scale(1280.0, 720.0) - s.ui_scale).abs() < 1e-6,
            "0.733 is below the 1.2 max on a 1280x720 screen"
        );
        // c2280: the pick uses the height the caller passes, not the saved
        // `display_height`. `SetDisplayModeAsBorderless` calls
        // `TryPickingDefaultUIScale(height)` with `Screen.FromPoint(form.Location)
        // .Bounds.Height` (`Main.cs:53722-53725`); `main.rs::ui_scale_pick_height`
        // supplies the primary monitor height on a borderless boot, so a saved
        // 1600x900 pair must not pin the scale to 900/1080*1.1.
        let mut s = Settings::default();
        s.display_width = 1600;
        s.display_height = 900;
        s.window_borderless = true;
        s.try_picking_default_ui_scale(1440.0);
        assert!(
            (s.ui_scale - 1440.0 / 1080.0 * 1.1).abs() < 1e-6,
            "the supplied monitor height, not the saved pair, sets UIScale"
        );
        assert!(
            (s.ui_scale - 900.0 / 1080.0 * 1.1).abs() > 1e-3,
            "not the saved display_height's 0.9167"
        );
        // No reset request: the stored scale survives.
        let mut s = Settings::default();
        s.reset_default_ui_scale = false;
        s.ui_scale = 0.8;
        s.try_picking_default_ui_scale(1080.0);
        assert!((s.ui_scale - 0.8).abs() < 1e-6);
    }

    /// c2285: `LoadSettings` routes `Language` through
    /// `int.TryParse(text)` (whitespace allowed) → `SetLanguage(int)` or
    /// `SetLanguage(string)` → `GameCulture.FromName` (`Main.cs:4593-4604`,
    /// `LanguageManager.cs:55-65`, `GameCulture.cs:49-65`); an unknown string
    /// falls back to `DefaultCulture` (en-US), which `SaveSettings` then writes
    /// (`Main.cs:4371`).
    #[test]
    fn language_normalises_to_the_twelve_cultures_like_game_culture() {
        assert_eq!(
            Settings::parse("{\n \"Language\": \"ru-RU\"\n}").language,
            "ru-RU"
        );
        // `int.TryParse(" 6 ")` trims the whitespace → `FromLegacyId(6)`.
        assert_eq!(
            Settings::parse("{\n \"Language\": \" 6 \"\n}").language,
            "ru-RU"
        );
        assert_eq!(Settings::parse("{\n \"Language\": 12\n}").language, "zh-Hant");
        assert_eq!(
            Settings::parse("{\n \"Language\": -3\n}").language,
            "en-US",
            "FromLegacyId clamps an id below 1 to 1 (English)"
        );
        assert_eq!(
            Settings::parse("{\n \"Language\": 97\n}").language,
            "en-US",
            "an unknown legacy id falls back to DefaultCulture"
        );
        // `FromName` is an exact match on the twelve culture names.
        assert_eq!(
            Settings::parse("{\n \"Language\": \"klingon\"\n}").language,
            "en-US"
        );
        assert_eq!(
            Settings::parse("{\n \"Language\": \"ru-ru\"\n}").language,
            "en-US"
        );
        assert_eq!(
            Settings::parse("{\n \"Language\": \"\"\n}").language,
            "en-US"
        );
    }

    /// c2284: `configuration.Get("WorldRollbacksToKeep", ref
    /// WorldRollingBackupsCountToKeep)` (`Main.cs:4686`) goes through
    /// `Preferences.Get<int>` (`IO/Preferences.cs:193-224`): a JSON float is
    /// rounded by `Convert.ToInt32` (banker's rounding), a bool is 1/0 and a
    /// quoted numeric string parses; a rejected token keeps the ref default
    /// (the field's current value, 2 at `Main.cs:1206`).
    #[test]
    fn world_rollbacks_to_keep_follows_preferences_get_int() {
        assert_eq!(
            Settings::parse("{\n \"WorldRollbacksToKeep\": 5\n}").world_rollbacks_to_keep,
            5
        );
        assert_eq!(
            Settings::parse("{\n \"WorldRollbacksToKeep\": 2.5\n}").world_rollbacks_to_keep,
            2,
            "banker's rounding: 2.5 -> 2"
        );
        assert_eq!(
            Settings::parse("{\n \"WorldRollbacksToKeep\": 3.5\n}").world_rollbacks_to_keep,
            4,
            "banker's rounding: 3.5 -> 4"
        );
        assert_eq!(
            Settings::parse("{\n \"WorldRollbacksToKeep\": true\n}").world_rollbacks_to_keep,
            1
        );
        assert_eq!(
            Settings::parse("{\n \"WorldRollbacksToKeep\": false\n}").world_rollbacks_to_keep,
            0
        );
        assert_eq!(
            Settings::parse("{\n \"WorldRollbacksToKeep\": \"7\"\n}").world_rollbacks_to_keep,
            7
        );
        assert_eq!(
            Settings::parse("{\n \"WorldRollbacksToKeep\": \"many\"\n}").world_rollbacks_to_keep,
            2,
            "an unconvertible token keeps the default"
        );
    }

    #[test]
    fn test_DW_2_2_legacy_port_names_load_through_the_aliases() {
        // The port's own pre-parity config (all twelve old spellings) must keep
        // every value it stored; the alias arms exist for exactly this file.
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 329,\n  \"PickupText\": false,\n  \"MusicVolume\": 0.3,\n  \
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
        // `"HidePasswords"` (`Main.cs:4416`, `Get` `:4679`); the port wrote the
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
    fn test_DW_2_2_vanilla_key_wins_over_its_alias_regardless_of_order() {
        // C# `LoadSettings` reads only the vanilla key (`MusicVolume`,
        // `GoreVisualsAllowed`, `HidePasswords`; `Main.cs:4614`, `:4606`,
        // `:4679`), so a mixed hand-edited file that also carries the port's
        // legacy alias resolves to the vanilla value in both orders; the alias
        // is only a port restore path.
        let vanilla_last = "{\n  \"HidePassword\": false,\n  \"HidePasswords\": true\n}";
        assert!(Settings::parse(vanilla_last).hide_password);
        let alias_last = "{\n  \"HidePasswords\": false,\n  \"HidePassword\": true\n}";
        assert!(!Settings::parse(alias_last).hide_password);

        let vanilla_last =
            "{\n  \"LastLaunchedVersion\": 329,\n  \"MusicVolume\": 0.9,\n  \"VolumeMusic\": 0.1\n}";
        assert_eq!(Settings::parse(vanilla_last).music_volume, 0.1);
        let alias_last =
            "{\n  \"LastLaunchedVersion\": 329,\n  \"VolumeMusic\": 0.9,\n  \"MusicVolume\": 0.1\n}";
        assert_eq!(Settings::parse(alias_last).music_volume, 0.9);

        let vanilla_last = "{\n  \"BloodAndGore\": true,\n  \"GoreVisualsAllowed\": false\n}";
        assert!(!Settings::parse(vanilla_last).blood);
        let alias_last = "{\n  \"GoreVisualsAllowed\": false,\n  \"BloodAndGore\": true\n}";
        assert!(!Settings::parse(alias_last).blood);
    }

    /// M7-UI-5: the bind table round-trips through `config.json` under the
    /// vanilla `Key*` names, and a vanilla file's rows win over the defaults
    /// (`Main.LoadSettings`, `Main.cs:4838-4879` for a `<= 162` config).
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
        // An unreadable name keeps the default rather than going dead: a
        // deliberate port deviation from C#, which stores the raw string via
        // `Preferences.Get<string>` (`Main.cs:4844`) and copies it into
        // `KeyStatus["Jump"]` (`:4864`), documented in docs/ANALYSIS.md
        // ("Unknown legacy `Key*` names", c21163).
        let back = Settings::parse(
            "{
  \"KeyJump\": \"NotAKey\"
}",
        );
        assert_eq!(
            back.keybinds[crate::input_map::Action::Jump.index()],
            "Space",
            "port deviation: unknown Key* names keep the default"
        );
    }

    /// W4-f28 salvage (research/128 §5-e16.4, e16
    /// `w4_e16_the_loadout_share_hint_round_trips`):
    /// `Player.Settings.ShowLoadoutShareHint` round-trips under the vanilla
    /// key (`Main.cs:4470` Put / `:4810` Get); the static-ctor default is
    /// true (`Player.cs:368`), a missing key keeps it.
    #[test]
    fn w4_f28_the_loadout_share_hint_round_trips() {
        let s = Settings::parse("{\n \"ShowLoadoutShareHint\": false\n}");
        assert!(!s.show_loadout_share_hint);
        let mut w = Settings::default();
        w.show_loadout_share_hint = false;
        assert!(w.to_json().contains("\"ShowLoadoutShareHint\": false,"));
        assert!(Settings::parse("{}").show_loadout_share_hint, "Player.cs:368");
    }

    /// A19-input-profiles-1 — the two Manage Controls statics persist in
    /// `config.json`: `DashControlMode` (`Main.cs:4461`/`:4804`,
    /// `Player.Settings.DashControl`) and `ControllerGlyphs`
    /// (`Main.cs:4386`/`:4621-4624`, `GlyphTagHandler.GlyphStyle`) with the
    /// load-time `-1..=2` clamp. The in-memory owner of both stays the
    /// `ManageControlsState` statics (the C# statics' port); this struct only
    /// owns the config round-trip.
    #[test]
    fn a19_dash_and_glyph_style_round_trip() {
        assert_eq!(
            Settings::default().dash_control,
            0,
            "Player.cs:366 AllowDoubleTap"
        );
        assert_eq!(Settings::default().glyph_style, -1, "Main.cs:4621 auto");
        assert_eq!(
            Settings::parse("{\n \"DashControlMode\": 1\n}").dash_control,
            1
        );
        let mut w = Settings::default();
        w.dash_control = 1;
        w.glyph_style = 2;
        let json = w.to_json();
        assert!(json.contains("\"DashControlMode\": 1,"), "{json}");
        assert!(json.contains("\"ControllerGlyphs\": 2,"), "{json}");
        let back = Settings::parse(&json);
        assert_eq!(back.dash_control, 1);
        assert_eq!(back.glyph_style, 2);
        // The load clamp (`Main.cs:4622-4624`): -1..=2 survive, else -1.
        assert_eq!(
            Settings::parse("{\n \"ControllerGlyphs\": 3\n}").glyph_style,
            -1
        );
        assert_eq!(
            Settings::parse("{\n \"ControllerGlyphs\": -5\n}").glyph_style,
            -1
        );
        assert_eq!(
            Settings::parse("{\n \"ControllerGlyphs\": -1\n}").glyph_style,
            -1
        );
        assert_eq!(
            Settings::parse("{\n \"ControllerGlyphs\": 0\n}").glyph_style,
            0
        );
    }

    /// A08-0331 — `Main.Support4K` (`Main.cs:1923`, `:4435` Put, `:4793` Get):
    /// a vanilla `"Support4K": false` loaded from `config.json` is honoured (and
    /// kept verbatim in `extra_config` so a save writes it back); absent or
    /// malformed keeps the true default.
    #[test]
    fn a08_0331_support_4k_reads_the_persisted_flag_defaulting_true() {
        assert!(Settings::default().support_4k());
        assert!(!Settings::from_config_text("{\"Support4K\": false}").support_4k());
        let s = Settings::from_config_text("{\n \"Support4K\": false\n}");
        assert!(!s.support_4k());
        assert!(
            s.to_json().contains("\"Support4K\": false"),
            "the loaded key survives the save verbatim"
        );
        assert!(Settings::from_config_text("{\"Support4K\": \"maybe\"}").support_4k());
        assert!(!Settings::from_config_text("{\"Support4K\": 0}").support_4k());
    }

    #[test]
    fn test_DW_2_3_to_json_writes_the_vanilla_key_names() {
        let json = Settings::default().to_json();
        // The exact key sequence, in the writer's own order (the port's
        // long-standing `Put` order, under the vanilla `SaveSettings` names).
        // The ~19 engine-only keys `Main.SaveSettings` writes and the port does
        // not model (`UPnPEnabled`, `ClientUUID`, `Support4K`, `QuickLaunch`,
        // `Display`, `WaterfallDrawLimit`, …) are not emitted for a default
        // config; `Settings` keeps them in `extra_config` and `to_json` writes
        // them back verbatim, so a port save keeps every `Main.SaveSettings`
        // key (`Main.cs:4360-4472`).
        // The brace-aware reader keeps the two colour dicts as single pairs.
        let keys = json_keys(&json);
        assert_eq!(keys.len(), 90, "70 vanilla rows + the 20 Key* rows");
        // The first 70 rows are the port's modelled subset of the vanilla
        // `SaveSettings` keys (its own order); the trailing 20 `Key*` rows are
        // NOT vanilla `SaveSettings` output — C# 1.4.6.2 writes none of them
        // (`SaveSettings` ends with `PlayerInput.Save()` at `Main.cs:4475`;
        // keybinds live in `input profiles.json`) and only reads them back for
        // a pre-1.3 file (`Main.cs:4838-4859`). They are the port's legacy
        // persistence bridge (`Settings::bind_block`), asserted separately.
        let binds = keys[keys.len() - 20..].to_vec();
        let vanilla = keys[..keys.len() - 20].to_vec();
        assert_eq!(
            vanilla,
            [
                "ResetDefaultUIScale",
                "AutoSave",
                "AutoPause",
                // `configuration.Put("WorldRollbacksToKeep",
                // WorldRollingBackupsCountToKeep)`, `Main.cs:4374` (read back at
                // `:4686`). The port writes it right after `AutoPause`, matching
                // the port's own writer order.
                "WorldRollbacksToKeep",
                "TeamNameplateDistance",
                "MultiplayerNPCSmoothingRange",
                "Language",
                // `configuration.Put("KeyFavoriteModifier", cFavoriteKey)`
                // (`Main.cs:4382`): the `Main.FavoriteKey` config string.
                "KeyFavoriteModifier",
                "Fullscreen",
                "WindowMaximized",
                "WindowBorderless",
                "ControllerGlyphs",
                "DisplayWidth",
                "DisplayHeight",
                // `configuration.Put("ThrottleWhenInactive", …)` (`Main.cs:4457`).
                "ThrottleWhenInactive",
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
                "DashControlMode",
                "SettingsEnabled_AutoReuseAllItems",
                "CraftFromNearbyChests",
                "StackToChestsPreferredMode",
                "LockOnPriority",
                "TitleMusic",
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
                // `configuration.Put("SecretSeeds", …)` (`Main.cs:4472`): the
                // tracker's unlock texts, written after the pack list.
                "SecretSeeds",
                "MinimapFrame",
            ]
        );
        assert_eq!(
            binds,
            [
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
        // what the port wrote. This tail covers only the two aliased fields
        // `json_round_trips` does not set (`pickup_text`,
        // `gamepad_instructions`); the other nine renames are asserted below in
        // `test_DW_2_1`.
        let s = Settings::parse(vanilla_renamed_config());
        let back = Settings::parse(&s.to_json());
        assert_eq!(back.pickup_text, s.pickup_text);
        assert_eq!(back.gamepad_instructions, s.gamepad_instructions);
    }

    #[test]
    fn renamed_keys_are_read_unchecked() {
        // Boundary/dirty data on the renamed arms. The wave6 c1124 pass removed
        // the port's own clamps that the C# does not have (B4): `GraphicsQuality`
        // (`Main.cs:4628`), `InvasionBarMode` (`:4589`) and `PortraitPreference`
        // (`:4808`) all go through `Preferences.Get(name, ref field)` unchanged.
        // The booleans now follow `Preferences.Get<bool>`
        // (`Terraria/IO/Preferences.cs:193-224`), not the old port-wide
        // "anything but `true` is false" coercion. Both spellings must agree.
        // (`LastLaunchedVersion` 329 keeps the version-gated arms live.)
        for key in ["GraphicsQuality", "Quality"] {
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": 9\n}}"
                ))
                .quality,
                9,
                "{key}: Main.qaStyle reads the stored int unchecked"
            );
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": 255\n}}"
                ))
                .quality,
                255
            );
            // c2293: `Preferences.Load` deserialises into
            // `Dictionary<string, object>` (`IO/Preferences.cs:78-79`), so the
            // repeated key's LAST value (`"x"`) is the one read; its failed
            // `Convert.ChangeType` throws inside `Get` and returns the `ref`
            // default — `qaStyle` is still its static 0 (`Main.cs:776`,
            // `:4628`), not the earlier line's `1`.
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": 1,\n \"{key}\": \"x\"\n}}"
                ))
                .quality,
                0,
                "the last duplicate wins and its failed convert keeps 0"
            );
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": \"x\"\n}}"
                ))
                .quality,
                0,
                "a lone bad token keeps the default"
            );
        }
        for key in ["InvasionBarMode", "InvasionProgressMode"] {
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": 3\n}}"
                ))
                .event_progress,
                3,
                "{key}: Main.invasionProgressMode reads the stored int unchecked"
            );
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": \"x\"\n}}"
                ))
                .event_progress,
                2,
                "the default (On) survives"
            );
            // a19-settings-load-7: the i32 field keeps an out-of-range int
            // (the C# `Get(ref int)` never converts to byte).
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": 300\n}}"
                ))
                .event_progress,
                300,
                "{key}: a 300 token is kept raw, not dropped"
            );
        }
        assert_eq!(
            Settings::parse("{\n \"LastLaunchedVersion\": 329,\n \"PortraitPreference\": 9\n}")
                .portrait_preference,
            9,
            "Main.DialoguePortraitPreference reads the stored int unchecked"
        );
        for key in ["VolumeMusic", "MusicVolume"] {
            // Garbage falls back to the previous/default value, as before.
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": \"loud\"\n}}"
                ))
                .music_volume,
                1.0
            );
            assert_eq!(
                Settings::parse(&format!(
                    "{{\n \"LastLaunchedVersion\": 329,\n \"{key}\": 0\n}}"
                ))
                .music_volume,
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
        // c2293: `Preferences.Load` keeps the LAST duplicate key's value
        // (`IO/Preferences.cs:78-79`); `"TRUE!"` fails `Convert.ToBoolean`, so
        // `Get("GoreVisualsAllowed", ref ChildSafety.Disabled)` (`Main.cs:4606`)
        // returns the `ref` default — the static `ChildSafety.Disabled = true`
        // (`ChildSafety.cs:15`), not the earlier `false`.
        let text = "{\n \"GoreVisualsAllowed\": false,\n \
                    \"GoreVisualsAllowed\": \"TRUE!\"\n}";
        assert!(
            Settings::parse(text).blood,
            "the failed convert keeps the static true"
        );
        // A key absent from the file keeps the default.
        assert!(Settings::parse("{}").blood);
        assert!(Settings::parse("{}").pickup_text);
        assert!(
            !Settings::parse("{}").hide_password,
            "`Main.HidePassword` default"
        );
    }

    /// `Preferences.Get<T>`'s numeric `Convert.ChangeType` path
    /// (`IO/Preferences.cs:201-217`): quoted numbers, float→int rounding
    /// (`Math.Round`'s to-even rule, `Convert.ToInt32`) and bool→0/1; a token
    /// the conversion rejects keeps the `ref` default.
    #[test]
    fn numeric_arms_follow_convert_change_type() {
        let s = Settings::parse(
            "{\n \"LastLaunchedVersion\": 329,\n \"DisplayWidth\": \"1680\",\n \
             \"DisplayHeight\": 1080.6,\n \"Zoom\": \"1.5\",\n \
             \"VolumeMusic\": false,\n \"VolumeSound\": 0.25,\n \"UIScale\": true\n}",
        );
        assert_eq!(s.display_width, 1680, "a quoted string parses");
        assert_eq!(s.display_height, 1081, "Convert.ToInt32 rounds .6 up");
        assert_eq!(s.zoom, 1.5, "a quoted float parses");
        assert_eq!(s.music_volume, 0.0, "false -> 0");
        assert_eq!(s.sound_volume, 0.25);
        assert_eq!(s.ui_scale, 1.0, "true -> 1");
        // Midpoints use `Math.Round`'s to-even rule (`2.5 -> 2`, `3.5 -> 4`).
        assert_eq!(pref_num::<i32>("2.5", 0), 2);
        assert_eq!(pref_num::<i32>("3.5", 0), 4);
        assert_eq!(pref_num::<i32>("-2.5", 0), -2);
        // `Convert.ChangeType` rejections keep the default.
        assert_eq!(pref_num::<i32>("\"x\"", 7), 7);
        assert_eq!(pref_num::<f32>("null", 1.0), 1.0);
        assert_eq!(pref_u8("300", 9), 9, "byte overflow throws in .NET");
        assert_eq!(pref_u8("-1", 9), 9, "a negative byte throws in .NET");
        assert_eq!(pref_u8("\"42\"", 9), 42, "a quoted byte parses");
        // c2294: a quoted JSON string goes through `Convert.ChangeType(string,
        // typeof(int))` → `Int32.Parse` (`IO/Preferences.cs:209-213`), which
        // throws `FormatException` for `"2.5"`; only a JSON number is rounded by
        // `Convert.ToInt32(double)`.
        assert_eq!(pref_num::<i32>("\"2.5\"", 7), 7, "string int parse rejects .5");
        assert_eq!(pref_num::<i32>("\"3.5\"", 7), 7);
        assert_eq!(pref_num::<i32>("\"1e3\"", 7), 7, "Int32.Parse rejects exponent");
        assert_eq!(pref_num::<i32>("\" 7 \"", 0), 7, "Int32.Parse trims whitespace");
        assert_eq!(pref_num::<i32>("\"true\"", 5), 5, "string \"true\" is not bool 1");
        assert_eq!(pref_u8("\"42.5\"", 9), 9, "Byte.Parse rejects a fraction");
        assert_eq!(pref_num::<f32>("\"1.5\"", 0.0), 1.5, "Single.Parse accepts .5");
        // A malformed `FrameSkipMode` must not suppress the `FrameSkip`
        // fallback (`Main.cs:4631-4654`): the mode arm leaves the seen flag
        // clear, so the later bool still resolves On (1).
        let s = Settings::parse("{\n \"FrameSkipMode\": \"x\",\n \"FrameSkip\": true\n}");
        assert_eq!(s.frame_skip, 1, "the failed mode convert leaves FrameSkip live");
        // A quoted mode, by contrast, converts and wins.
        let s = Settings::parse("{\n \"FrameSkip\": true,\n \"FrameSkipMode\": \"2\"\n}");
        assert_eq!(s.frame_skip, 2, "a quoted FrameSkipMode converts (Subtle)");
    }

    /// A09-0383 / `IO/Preferences.cs:213,219-222`: .NET Framework
    /// `Single.Parse` throws `OverflowException` for a quoted numeric literal
    /// outside f32 range (`"1e999"`, `"1e39"`), so `Preferences.Get` keeps the
    /// default; the literal `"NaN"`/`"Infinity"`/`"-Infinity"` symbols still
    /// parse (and are what `json_f32` writes back).
    #[test]
    fn a09_0383_quoted_float_overflow_keeps_the_default() {
        assert_eq!(pref_num::<f32>("\"1e999\"", 1.0), 1.0);
        assert_eq!(pref_num::<f32>("\"-1e999\"", 1.0), 1.0);
        assert_eq!(pref_num::<f32>("\"1e39\"", 1.0), 1.0, "f32 overflow");
        assert_eq!(pref_num::<f32>("\"Inf\"", 1.0), 1.0, "not a .NET symbol");
        assert!(pref_num::<f32>("\"Infinity\"", 1.0).is_infinite());
        assert_eq!(pref_num::<f32>("\" -Infinity \"", 1.0), f32::NEG_INFINITY);
        assert!(pref_num::<f32>("\"nan\"", 1.0).is_nan());
        let d = Settings::default();
        let s = Settings::parse(
            "{\n \"LastLaunchedVersion\": 329,\n \"Zoom\": \"1e999\",\n \
             \"VolumeMusic\": \"1e999\",\n \"UIScale\": \"-1e39\"\n}",
        );
        assert_eq!(s.zoom, d.zoom, "overflow keeps the default zoom");
        assert_eq!(s.music_volume, d.music_volume);
        assert_eq!(s.ui_scale, d.ui_scale);
    }

    /// `Main.LoadSettings`'s `bool flag = currentValue < 219`
    /// (`Main.cs:4540-4544`): a pre-1.4 config skips the window/audio/quality/
    /// lighting/trash/zoom/UIScale reads (`:4545-4551`, `:4610-4630`,
    /// `:4656-4659`, `:4671-4678`, `:4738-4744`) while `DisplayWidth/Height`
    /// stay ungated (`:4574-4575`).
    #[test]
    fn pre_219_configs_skip_the_version_gated_reads() {
        let text = "{\n \"LastLaunchedVersion\": 200,\n \"Fullscreen\": true,\n \
                    \"WindowMaximized\": false,\n \"WindowBorderless\": false,\n \
                    \"ResetDefaultUIScale\": false,\n \"VolumeSound\": 0.1,\n \
                    \"VolumeAmbient\": 0.2,\n \"VolumeMusic\": 0.3,\n \
                    \"GraphicsQuality\": 3,\n \"BackgroundEnabled\": false,\n \
                    \"LightingMode\": 2,\n \"DisableLeftShiftTrashCan\": false,\n \
                    \"DisableQuickTrash\": true,\n \"Zoom\": 2.0,\n \"UIScale\": 1.5,\n \
                    \"DisplayWidth\": 1920,\n \"DisplayHeight\": 1080\n}";
        let s = Settings::parse(text);
        assert!(!s.fullscreen);
        assert!(s.window_maximized);
        assert!(s.window_borderless);
        assert!(s.reset_default_ui_scale);
        assert_eq!(s.sound_volume, 1.0);
        assert_eq!(s.ambient_volume, 1.0);
        assert_eq!(s.music_volume, 1.0);
        assert_eq!(s.quality, 0);
        assert!(s.background);
        assert_eq!(s.light_mode, 0);
        assert!(s.disable_left_shift_trash);
        assert!(!s.quick_trash);
        assert_eq!(s.zoom, 1.0);
        assert_eq!(s.ui_scale, 1.0);
        // The two resolution ints are read outside the gate.
        assert_eq!((s.display_width, s.display_height), (1920, 1080));
        // The same file at 329 applies every value.
        let current = text.replace("\"LastLaunchedVersion\": 200", "\"LastLaunchedVersion\": 329");
        let s = Settings::parse(&current);
        assert!(s.fullscreen);
        assert!(!s.window_maximized);
        assert_eq!(s.music_volume, 0.3);
        assert_eq!(s.quality, 3);
        assert_eq!(s.light_mode, 3, "stored 2 is Trippy in the port order");
        assert!(!s.disable_left_shift_trash);
        assert!(s.quick_trash);
        assert_eq!(s.zoom, 2.0);
        assert_eq!(s.ui_scale, 1.5);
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
        // Port-only leniency, NOT C# parity: a bare non-JSON line still parses
        // because the port's line walk trims each line. C#
        // `Preferences.Load` calls `JsonConvert.DeserializeObject`
        // (`IO/Preferences.cs:79`), which throws on the missing braces, is
        // caught (`:105-108`) and leaves `_data` empty — every option keeps its
        // static default (`ChildSafety.Disabled` true, `Main.cs:4606`).
        // Recorded as a deliberate robustness deviation in docs/ANALYSIS.md.
        assert!(!Settings::parse("   \"GoreVisualsAllowed\" : false   ").blood);
    }

    /// S1-H-3: the vanilla UI-scale factor (`Main.UIScaleMax`, `Main.cs:2774-2782`
    /// — `Math.Max(1f, Math.Min(h / 600f, w / 800f))`) and the setter's clamp
    /// (`Main.cs:2764-2768`). The three probe values are the verify row's
    /// 0.8 / 1.0 / 1.2.
    #[test]
    fn ui_scale_max_and_the_applied_clamp_match_the_c_sharp() {
        // `Math.Max(1f, Math.Min(h / 600f, w / 800f))`, `Main.cs:2779-2780`.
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
        // (`:2764-2768`). On the 1280x720 max of 1.2 the three probe values pass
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
        // The wanted value is what persists, unclamped (`Put("UIScale",
        // _uiScaleWanted)`, `Main.cs:4452`).
        assert!((s.ui_scale - 1.2).abs() < 1e-6);
    }

    /// c2286: `MinimapFrameManager.Configuration_OnLoad` reads
    /// `Get("MinimapFrame", "Default")` (`MinimapFrameManager.cs:13`), then
    /// `SelectionHolder.SetActiveFrame` resolves the name against `Options`
    /// (filled Default-first, `:34-42`) and falls back to
    /// `Options.Values.First()` = `"Default"` (`SelectionHolder.cs:73-88`),
    /// storing that canonical key back so a later save writes it. An unknown
    /// name therefore normalises to `"Default"` on load.
    #[test]
    fn minimap_frame_normalises_unknown_names_to_default() {
        assert_eq!(
            Settings::parse("{\n \"MinimapFrame\": \"Golden\"\n}").minimap_frame,
            "Golden"
        );
        assert_eq!(
            Settings::parse("{\n \"MinimapFrame\": \"Valkyrie\"\n}").minimap_frame,
            "Valkyrie"
        );
        for bad in ["\"Nope\"", "\"\"", "5", "null", "true"] {
            let s = Settings::parse(&format!("{{\n \"MinimapFrame\": {bad}\n}}"));
            assert_eq!(
                s.minimap_frame, "Default",
                "{bad} resolves to the first registered frame"
            );
            assert!(
                s.to_json().contains("\"MinimapFrame\": \"Default\""),
                "{bad} saves the canonical key"
            );
        }
        let compact = Settings::from_config_text("{\"MinimapFrame\":\"Nope\"}");
        assert_eq!(compact.minimap_frame, "Default");
    }

    /// c2288: the pre-1.3 `ThickMouseEdges` block (`Main.cs:4824-4837`):
    /// `uint currentValue10 = 0u; configuration.Get(
    /// "ThickMouseEdgesPackedColor", ref currentValue10);
    /// MouseBorderColor.PackedValue = currentValue10;` — the packed colour is
    /// assigned unconditionally, so a missing/unconvertible key becomes 0
    /// (`[0, 0, 0, 0]`), and a quoted numeric string converts through
    /// `Convert.ChangeType` (`IO/Preferences.cs:209-213`).
    #[test]
    fn legacy_thick_mouse_edges_packed_color_defaults_to_zero() {
        let missing = Settings::parse(
            "{\n \"LastLaunchedVersion\": 162,\n \"ThickMouseEdges\": true\n}",
        );
        assert_eq!(missing.mouse_border_color, [0, 0, 0, 0]);
        // 1234 = 0x000004D2: R in the low byte, G next (XNA PackedValue).
        let packed = 1234u32;
        let quoted = Settings::parse(
            "{\n \"LastLaunchedVersion\": 162,\n \"ThickMouseEdges\": true,\n \
             \"ThickMouseEdgesPackedColor\": \"1234\"\n}",
        );
        assert_eq!(
            quoted.mouse_border_color,
            [
                packed as u8,
                (packed >> 8) as u8,
                (packed >> 16) as u8,
                (packed >> 24) as u8,
            ]
        );
        // A bad token keeps the 0 `ref` seed.
        let bad = Settings::parse(
            "{\n \"LastLaunchedVersion\": 162,\n \"ThickMouseEdges\": true,\n \
             \"ThickMouseEdgesPackedColor\": \"not a number\"\n}",
        );
        assert_eq!(bad.mouse_border_color, [0, 0, 0, 0]);
        // `ThickMouseEdges` false skips the whole block; a v329 file never
        // enters it (`currentValue <= 162`).
        let off = Settings::parse(
            "{\n \"LastLaunchedVersion\": 162,\n \"ThickMouseEdges\": false,\n \
             \"ThickMouseEdgesPackedColor\": 99\n}",
        );
        assert_eq!(off.mouse_border_color, [64, 64, 64, 64]);
        let current = Settings::parse(
            "{\n \"LastLaunchedVersion\": 329,\n \"ThickMouseEdges\": true,\n \
             \"ThickMouseEdgesPackedColor\": 99\n}",
        );
        assert_eq!(current.mouse_border_color, [64, 64, 64, 64]);
    }

    /// c2289: `SaveSettings` puts the live `float`s (`Main.cs:4377-4379`,
    /// `:4451-4453`) and `Preferences.Save` serialises `_data` through
    /// `JsonConvert.SerializeObject` (`IO/Preferences.cs:135`), which is not
    /// `{:.3}`: Newtonsoft calls `value.ToString("R")`, and the 1.4.6.2 build
    /// targets `net40` (`Terraria.csproj:7`), where .NET Framework's `"R"` is
    /// G7 when that text round-trips, else G9 (e.g. `1.2345679f` →
    /// `1.23456788`, `0.33333334f` → `0.333333343`). The 1440p pick
    /// `1440f / 1080f * 1.1f` (`Main.cs:4513`) is `1.4666667`, not `1.467`.
    #[test]
    fn float_settings_save_full_f32_precision() {
        let mut s = Settings::default();
        s.ui_scale = 1440.0f32 / 1080.0 * 1.1;
        s.zoom = 1.234_567_9;
        s.music_volume = 0.1;
        s.sound_volume = 0.333_333_34;
        s.ambient_volume = 0.123_456_79;
        s.map_scale = 0.7;
        let json = s.to_json();
        assert!(
            json.contains("\"UIScale\": 1.4666667,"),
            "the 1440p pick keeps its full f32 value: {json}"
        );
        assert!(
            !json.contains("\"UIScale\": 1.467"),
            "not rounded to 3 decimals"
        );
        // Newtonsoft's `EnsureDecimalPlace` writes the default `1f` as `1.0`.
        assert!(
            Settings::default().to_json().contains("\"Zoom\": 1.0,"),
            "a whole f32 keeps its decimal place"
        );
        // .NET Framework net40 `Single.ToString("R")` text (G7 when it
        // round-trips, else G9 — `1.46666670` trims to `1.4666667`).
        for (key, expected) in [
            ("Zoom", "1.23456788"),
            ("VolumeMusic", "0.1"),
            ("VolumeSound", "0.333333343"),
            ("VolumeAmbient", "0.123456791"),
            ("MapScale", "0.7"),
        ] {
            assert!(
                json.contains(&format!("\"{key}\": {expected},")),
                "{key} writes the net40 \"R\" text: {json}"
            );
        }
        let back = Settings::parse(&json);
        assert_eq!(back.ui_scale, s.ui_scale);
        assert_eq!(back.zoom, s.zoom);
        assert_eq!(back.music_volume, s.music_volume);
        assert_eq!(back.sound_volume, s.sound_volume);
        assert_eq!(back.ambient_volume, s.ambient_volume);
        assert_eq!(back.map_scale, s.map_scale);
    }

    /// c2290: `Preferences.Save` serialises with `JsonConvert.SerializeObject`
    /// (`IO/Preferences.cs:135`) and `Preferences.Load` deserialises with
    /// `JsonConvert.DeserializeObject` (`:79`), so the escapes [`json_escape`]
    /// writes must decode symmetrically on the parse side.
    #[test]
    fn json_strings_escape_and_unescape_symmetrically() {
        for text in [
            "plain",
            "a\"b",
            "a\\b",
            "line1\nline2",
            "tab\there",
            "cr\r",
            "\u{0001}",
        ] {
            let encoded = format!("\"{}\"", json_escape(text));
            assert_eq!(json_bare_string(&encoded), text, "round trip {text:?}");
        }
        // JSON `\uXXXX` and a surrogate pair decode like Json.NET's reader.
        assert_eq!(json_bare_string("\"\\u0041\\u00e9\""), "Aé");
        assert_eq!(json_bare_string("\"\\ud83d\\ude00\""), "😀");
        // The string arms use the decoded text: `Gol\u0064en` is `"Golden"`.
        assert_eq!(
            Settings::parse("{\n \"MinimapFrame\": \"Gol\\u0064en\"\n}").minimap_frame,
            "Golden"
        );
        assert_eq!(
            Settings::parse("{\n \"PlayerResourcesSet\": \"Horizontal\\u0042ars\"\n}")
                .resource_sets,
            "HorizontalBars"
        );
        // An unquoted token stays raw (the line parser's legacy form).
        assert_eq!(json_bare_string("174"), "174");
    }

    /// A09-0190 — `File.ReadAllText` (`IO/Preferences.cs:78`) decodes a BOM'd
    /// UTF-16/UTF-32 config, and a no-BOM non-UTF-8 byte goes through .NET's
    /// replacement fallback; the port used to treat all of them as unreadable
    /// and overwrite the file with defaults.
    #[test]
    fn a09_0190_loads_utf16_utf32_and_non_utf8_configs_like_read_all_text() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "terrustaria-settings-a09-0190-{}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let path = dir.join("config.json");
        let body = "{\n  \"LastLaunchedVersion\": 329,\n  \"AutoSave\": false,\n  \"ResetDefaultUIScale\": false,\n  \"KeyFavoriteModifier\": \"XéY\"\n}\n";

        // UTF-16 LE with BOM (old Notepad "Unicode" / PowerShell Out-File).
        let mut utf16le = vec![0xFFu8, 0xFE];
        for u in body.encode_utf16() {
            utf16le.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(&path, &utf16le).expect("utf16le write");
        let loaded = Settings::load_from(&path);
        assert!(!loaded.auto_save, "UTF-16LE config is decoded, not reset");
        assert_eq!(loaded.favorite_key, "XéY");
        assert_eq!(
            std::fs::read(&path).expect("utf16 read"),
            utf16le,
            "a v329 config is not rewritten"
        );

        // UTF-16 BE with BOM.
        let mut utf16be = vec![0xFEu8, 0xFF];
        for u in body.encode_utf16() {
            utf16be.extend_from_slice(&u.to_be_bytes());
        }
        std::fs::write(&path, &utf16be).expect("utf16be write");
        assert_eq!(Settings::load_from(&path).favorite_key, "XéY");

        // UTF-32 LE with BOM.
        let mut utf32le = vec![0xFFu8, 0xFE, 0x00, 0x00];
        for c in body.chars() {
            utf32le.extend_from_slice(&(c as u32).to_le_bytes());
        }
        std::fs::write(&path, &utf32le).expect("utf32le write");
        assert!(
            !Settings::load_from(&path).auto_save,
            "UTF-32LE config is decoded"
        );

        // A non-UTF-8 byte without a BOM: .NET's UTF-8 decoder replaces it
        // with U+FFFD, so the document still loads instead of being reset.
        let mut raw = body.replace("XéY", "X?Y").into_bytes();
        let q = raw.iter().position(|&b| b == b'?').expect("placeholder");
        raw[q] = 0xFF;
        std::fs::write(&path, &raw).expect("raw write");
        let loaded = Settings::load_from(&path);
        assert!(!loaded.auto_save, "invalid UTF-8 without BOM still parses");
        assert_eq!(
            loaded.favorite_key, "X\u{fffd}Y",
            "the invalid byte decodes to U+FFFD like .NET"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A09-0191 — `Main.cs:4688-4691`: `MultiplayerNPCSmoothingRange` is read
    /// only when `currentValue < 230`; a modern config keeps the static 300.
    #[test]
    fn a09_0191_multiplayer_npc_smoothing_range_reads_only_pre_230() {
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 329,\n  \"MultiplayerNPCSmoothingRange\": 120\n}\n",
        );
        assert_eq!(
            s.multiplayer_npc_smoothing_range, 300,
            "v329 keeps the static 300"
        );
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 230,\n  \"MultiplayerNPCSmoothingRange\": 120\n}\n",
        );
        assert_eq!(
            s.multiplayer_npc_smoothing_range, 300,
            "the gate is strict < 230"
        );
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 229,\n  \"MultiplayerNPCSmoothingRange\": 120\n}\n",
        );
        assert_eq!(
            s.multiplayer_npc_smoothing_range, 120,
            "a pre-230 config reads the stored value"
        );
        let s = Settings::parse("{\n  \"MultiplayerNPCSmoothingRange\": 120\n}\n");
        assert_eq!(
            s.multiplayer_npc_smoothing_range, 120,
            "a missing version is 0 < 230"
        );
    }

    /// A09-0192 — `Main.cs:4540-4544`, `:4780-4784`: `ThrottleWhenInactive`
    /// sits inside `if (!flag)` (`currentValue >= 219`), so a pre-219 config
    /// ignores it and keeps the default true.
    #[test]
    fn a09_0192_throttle_when_inactive_ignores_pre_219_configs() {
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 200,\n  \"ThrottleWhenInactive\": false\n}\n",
        );
        assert!(s.throttle_when_inactive, "pre-219 ignores the key");
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 219,\n  \"ThrottleWhenInactive\": false\n}\n",
        );
        assert!(!s.throttle_when_inactive, "219 is current");
        let s = Settings::parse(
            "{\n  \"LastLaunchedVersion\": 329,\n  \"ThrottleWhenInactive\": false\n}\n",
        );
        assert!(!s.throttle_when_inactive);
    }

    /// A09-0379 — `TryPickingDefaultUIScale` saves via `Configuration.Save()`
    /// (`Main.cs:4515-4516`, `Preferences.Save` serialises the loaded `_data`),
    /// not `SaveSettings`: a v329 file that asked for the pick keeps
    /// `"ResetDefaultUIScale": true` (or its absence, which leaves the static
    /// `true`, `:2323`) and picks again on the next boot.
    #[test]
    fn a09_0379_ui_scale_pick_save_preserves_reset_hint() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "terrustaria-settings-a09-0379-{}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let path = dir.join("config.json");

        // Stored true: the pick-save updates UIScale only, the hint stays true.
        let text = "{\n  \"LastLaunchedVersion\": 329,\n  \"ResetDefaultUIScale\": true,\n  \"AutoSave\": false\n}\n";
        std::fs::write(&path, text).expect("hint write");
        let mut s = Settings::load_from(&path);
        assert!(s.reset_default_ui_scale);
        s.try_picking_default_ui_scale(1080.0);
        s.save_ui_scale_pick_to(&path).expect("pick save");
        let after = std::fs::read_to_string(&path).expect("hint read");
        assert!(
            after.contains("\"ResetDefaultUIScale\": true"),
            "the stored true survives the pick save: {after}"
        );
        assert!(after.contains("\"UIScale\": 1.1"), "{after}");
        assert!(
            after.contains("\"AutoSave\": false"),
            "the other loaded keys survive: {after}"
        );
        assert!(
            Settings::load_from(&path).reset_default_ui_scale,
            "the next boot picks again like C#"
        );

        // No hint key: `Preferences.Save` does not add one (static true stays).
        let no_key = "{\n  \"LastLaunchedVersion\": 329,\n  \"AutoSave\": false\n}\n";
        std::fs::write(&path, no_key).expect("no-key write");
        let mut s = Settings::load_from(&path);
        assert!(s.reset_default_ui_scale);
        s.try_picking_default_ui_scale(1440.0);
        s.save_ui_scale_pick_to(&path).expect("pick save 2");
        let after = std::fs::read_to_string(&path).expect("no-key read");
        assert!(
            !after.contains("ResetDefaultUIScale"),
            "the pick save invents no hint key: {after}"
        );
        assert!(after.contains("\"UIScale\": 1.4666667"), "{after}");
        assert!(
            Settings::load_from(&path).reset_default_ui_scale,
            "still the static true on the next boot"
        );

        // A regular `SaveSettings` still writes the literal false.
        s.save_to(&path).expect("full save");
        let full = std::fs::read_to_string(&path).expect("full read");
        assert!(
            full.contains("\"ResetDefaultUIScale\": false"),
            "SaveSettings clears the hint: {full}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
