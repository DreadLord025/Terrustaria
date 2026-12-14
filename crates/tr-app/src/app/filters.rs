//! The screen-filter driver — `SceneState.ApplyVisuals`'s port
//! (`SceneState.cs:64-253`, M1 subset). Per frame it steps the filter board's
//! fades (the `Filters.Scene.Update` half, `Main.cs:17041`), evaluates the
//! `ManageSpecialBiomeVisuals` conditions, refreshes the storm shader state
//! and assembles the winning filter's uniform for the post pass. The pure
//! state machines (board, storm shaders, parameter formulas) live in
//! `tr_core::scene`; this module owns the uniform assembly because
//! `FilterParams` is a render type.
//!
//! The C# routine reads `Main.*` statics; the port passes them per frame
//! through [`SceneVisualInputs`]. The `Noir` parameter block is ported and
//! unit-tested but has no M1 activation path (the monolith is M4 content).
//! HeatDistortion/WaterDistortion ARE ported (phase 4: the board slots, the
//! `heat_zone_flags`/`heat_distortion_intensity`/`water_distortion_intensity`
//! formulas, the WGSL distortion passes 8/9 + the water mask); the compiled
//! HLSL amplitudes are visual approximations and the WaterDistortion
//! entity-wave/ripple buffer is not ported (the mask is the liquid coverage).
//! Aurora is a `SkyManager` visual, not a filter. W4-d70 DOC-SWEEP: the
//! HeatDistortion branches read the live `sun_scorch_counter`.

use tr_core::scene::{
    EffectPriority, FilterBoard, FilterId, Sandstorm, SceneMetrics, SceneState, WaterShader,
    blizzard_foreground_params, blood_moon_opacity, graveyard_progress, heat_distortion_active,
    heat_distortion_intensity, heat_zone_flags, is_desert_bg_style, noir_image_offset,
    noir_intensity, sandstorm_background_opacity, sandstorm_foreground_params,
    water_distortion_active, water_distortion_intensity,
};
use tr_render::{FilterParams, FilterPass, PassId};

/// `Main.WaveQuality` default (`Main.cs:66571`, the static constructor).
const DEFAULT_WAVE_QUALITY: i32 = 3;

/// `TR_WAVES=<0..3>`: pins `Main.WaveQuality` (clamped to its load range,
/// `Main.cs:4439-4446`); unset/garbage is no pin.
fn pin_wave_quality(raw: Option<&str>) -> Option<i32> {
    raw.and_then(|v| v.trim().parse::<i32>().ok())
        .map(|q| q.clamp(0, 3))
}

/// [`pin_wave_quality`] resolved against the retail default 3.
fn parse_wave_quality(raw: Option<&str>) -> i32 {
    pin_wave_quality(raw).unwrap_or(DEFAULT_WAVE_QUALITY)
}

/// `TR_HEAT=0|1`: pins `Main.UseHeatDistortion`; only an explicit `0` turns
/// it off, any other value pins it on, unset is no pin.
fn pin_use_heat(raw: Option<&str>) -> Option<bool> {
    raw.map(|v| v.trim() != "0")
}

/// [`pin_use_heat`] resolved against the retail default true (`Main.cs:66573`).
fn parse_use_heat(raw: Option<&str>) -> bool {
    pin_use_heat(raw).unwrap_or(true)
}

/// `TR_STORM`: pins `Main.UseStormEffects`; `0` pins it off, any other value
/// (including empty) pins it on, unset is no pin.
fn pin_use_storm(raw: Option<&str>) -> Option<bool> {
    raw.map(|v| v.trim() != "0")
}

/// The deterministic `TR_STORM` / `TR_WAVES` / `TR_HEAT` overrides for
/// screenshots: a set pin beats the live `Settings` value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct EnvPins {
    storm: Option<bool>,
    waves: Option<i32>,
    heat: Option<bool>,
}

impl EnvPins {
    pub(crate) fn from_env() -> Self {
        Self::from_lookup(crate::env::lookup())
    }

    /// The injectable body of [`EnvPins::from_env`].
    pub(crate) fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            storm: pin_use_storm(lookup("TR_STORM").as_deref()),
            waves: pin_wave_quality(lookup("TR_WAVES").as_deref()),
            heat: pin_use_heat(lookup("TR_HEAT").as_deref()),
        }
    }
}

/// `Player.sunScorchCounter` — W4-d70 DOC-SWEEP: the vampire seed's
/// sunlight-burn ramp is ported (`Player::update_sun_scorch`); the
/// HeatDistortion branches that read it (`SceneState.cs:98,146`) take the
/// live counter through [`SceneVisualInputs::sun_scorch_counter`].

/// The `Main.*` statics and per-frame values `ApplyVisuals` reads
/// (`SceneState.cs:64-253`).
pub(crate) struct SceneVisualInputs<'a> {
    /// `Sandstorm` (the event state; `Severity` feeds the storm parameters).
    pub(crate) storm: &'a Sandstorm,
    /// `Main.windSpeedCurrent` (`SandstormShaderData.cs:12`).
    pub(crate) wind_speed_current: f32,
    /// `Main.cloudAlpha` — the Blizzard block's `num8` (`SceneState.cs:169`).
    pub(crate) cloud_alpha: f32,
    /// `Main.remixWorld` (`SceneState.cs:170`, `BloodMoonScreenShaderData.cs:16`):
    /// the remix cloudAlpha=0.4 override and the blood-moon depth formula.
    pub(crate) remix: bool,
    /// `Main.shimmerAlpha` (`BloodMoonScreenShaderData.cs:20-23`): the blood-moon
    /// opacity is multiplied by `1 - shimmerAlpha`.
    pub(crate) shimmer_alpha: f32,
    /// `SceneState._deerclopsBlizzardSmoothedEffect` (`SceneState.cs:174`): the
    /// Deerclops-near blizzard fade.
    pub(crate) deerclops_smoothed: f32,
    /// Frame elapsed — the board's 1/s fades and the storm texture scroll.
    pub(crate) dt: f32,
    /// The `SceneState.skipTransitions` value captured before
    /// `SceneState::update` (vanilla reads it inside `Update` before the
    /// `:62` flip) — the first-frame snap.
    pub(crate) skip_transitions: bool,
    /// `Main.screenPosition.Y + Main.screenHeight / 2` — the view centre the
    /// BloodMoon depth probe reads (`BloodMoonScreenShaderData.cs:15`), in
    /// world pixels. Also the uniform's view anchor.
    pub(crate) view_center: [f32; 2],
    /// The view size in screen pixels and the render zoom — the uniform's
    /// `uScreenResolution = UnscaledScreenSize` (`ScreenShaderData.cs:96`).
    pub(crate) screen: [f32; 2],
    pub(crate) zoom: f32,
    /// `Main.worldSurface` / `Main.rockLayer` / `Main.maxTilesX` / `Main.maxTilesY`.
    pub(crate) world_surface: f64,
    pub(crate) rock_layer: f64,
    pub(crate) max_tiles_x: i32,
    pub(crate) max_tiles_y: i32,
    /// `Main.maxRaining` — the WaterDistortion rain term (`SceneState.cs:129`).
    pub(crate) max_raining: f32,
    /// `Main.tileColor` — the frame's tile tint; only the Noir formula reads
    /// its brightness (`SceneState.cs:117`).
    pub(crate) tile_color: [f32; 3],
    /// `Main.bgStyle` / `Main.bgDelay` — `Sandstorm.ShowSandstormVisuals`'s
    /// desert-variant gate (`Sandstorm.cs:131-138`).
    pub(crate) bg_style: i32,
    pub(crate) bg_delay: i32,
    /// `Main.GlobalTimeWrappedHourly` (`ScreenShaderData.cs:146`).
    pub(crate) global_time: f32,
    /// The NPC rows `MoonLordScreenShaderData.UpdateMoonLordIndex` reads
    /// (`MoonLordScreenShaderData.cs:30-68`): the core (398) and deathray eyes
    /// (400). Filled by `update_scene` from the live NPC list (W4-d70).
    pub(crate) moon_lord_npcs: &'a [tr_core::scene::MoonLordShaderNpc],
    /// `Player.sunScorchCounter` (`Player.cs:2356`) — the HeatDistortion
    /// branches' third term (`SceneState.cs:98,146`). W4-d70 DOC-SWEEP.
    pub(crate) sun_scorch_counter: i32,
}

/// `SceneMetrics.NPCEventZoneRadius` (`SceneMetrics.cs:942`): the radius the
/// four `CloseEnoughTo*Tower` probes use (`SceneMetrics.cs:276-282`).
const NPCEVENT_ZONE_RADIUS: f64 = 4000.0;

/// The celestial pillars' `FilterTower` rows (`ScreenEffectInitializer.cs:14-17`),
/// in the `ManageSpecialBiomeVisuals` call order (`SceneState.cs:81-84`):
/// (NPC type, `UseColor`, `UseOpacity`). The single [`FilterId::Tower`] slot
/// renders the last row whose `CloseEnoughTo*Tower` probe hits — vanilla's
/// same-priority activation tie-break (`FilterManager.cs:70-76`).
const TOWER_ROWS: [(usize, [f32; 3], f32); 4] = [
    (493, [0.0, 0.5, 1.0], 0.5),  // Stardust (`:16`)
    (507, [1.0, 0.0, 0.9], 0.35), // Nebula   (`:14`)
    (422, [0.0, 0.7, 0.7], 0.5),  // Vortex   (`:17`)
    (517, [1.0, 0.7, 0.0], 0.3),  // Solar    (`:15`)
];

/// The active pillar's tint row, or `None` if no pillar is within
/// [`NPCEVENT_ZONE_RADIUS`]. The last probe in call order wins the single
/// `FilterId::Tower` slot (vanilla ties by later activation).
fn active_tower(metrics: &SceneMetrics) -> Option<(usize, [f32; 3], f32)> {
    TOWER_ROWS.iter().copied().rev().find(|&(npc_type, _, _)| {
        metrics.within_range_of_npc(npc_type, NPCEVENT_ZONE_RADIUS)
    })
}

/// `ActiveMonolithType` → its `FilterMiniTower` `UseColor`/`UseOpacity` row
/// (`ScreenEffectInitializer.cs:18-21`; the type→row order is `SceneState.cs:87-90`:
/// 0 Vortex, 1 Nebula, 2 Stardust, 3 Solar). Type 4 is the Moon Lord monolith,
/// which rides the `FilterMoonLord` pass instead (`:91`), so it is `None` here.
fn monolith_tint(active_monolith_type: i32) -> Option<([f32; 3], f32)> {
    match active_monolith_type {
        0 => Some(([0.0, 0.7, 0.7], 0.5)),  // MonolithVortex
        1 => Some(([1.0, 0.0, 0.9], 0.35)), // MonolithNebula
        2 => Some(([0.0, 0.5, 1.0], 0.5)),  // MonolithStardust
        3 => Some(([1.0, 0.7, 0.0], 0.3)),  // MonolithSolar
        _ => None,
    }
}

/// The `ApplyVisuals` driver: filter board + storm shader state + the last
/// winner uniform. Lives on `App`; `world_sim::scene_scan::update_scene`
/// calls [`FilterDriver::apply_visuals`] once per drawn frame, and the post
/// branch consumes [`FilterDriver::output`].
pub(crate) struct FilterDriver {
    /// The `Filters.Scene`/`Overlays.Scene` M1 entries (actives + fades).
    pub(crate) board: FilterBoard,
    /// `SandstormShaderData` state (direction + scrolling texture position).
    sandstorm_fx: tr_core::scene::StormShader,
    /// `BlizzardShaderData` state (smoothed wind + scroll).
    blizzard_fx: tr_core::scene::StormShader,
    /// `Main.UseStormEffects`: the graphics toggle the Sandstorm/Blizzard
    /// gates read (`SceneState.cs:96-97`). Retail default is **true** — the
    /// static constructor overrides the `:429` field initializer
    /// (`Main.cs:66572`). Fed from `Settings` each frame by
    /// [`FilterDriver::sync_settings`]; `TR_STORM` pins it.
    pub(crate) use_storm_effects: bool,
    /// `Main.WaveQuality` (default 3, `Main.cs:66571`): `> 0` activates
    /// WaterDistortion (`SceneState.cs:105`). Fed from `Settings`;
    /// `TR_WAVES=<0..3>` pins it.
    pub(crate) wave_quality: i32,
    /// `Main.UseHeatDistortion` (default true, `Main.cs:66573`). Fed from
    /// `Settings`; `TR_HEAT=0|1` pins it.
    pub(crate) use_heat_distortion: bool,
    /// The `TR_*` overrides, re-applied over every settings sync.
    pins: EnvPins,
    /// `WaterShaderData` state: the progress clock + last `UseIntensity`.
    water_fx: WaterShader,
    /// `Filters.Scene["HeatDistortion"].GetShader().Intensity` — the
    /// initializer's `UseIntensity(4f)` (`ScreenEffectInitializer.cs:41`)
    /// until `ApplyVisuals` sets it, then it persists while inactive.
    heat_intensity: f32,
    /// The winning tint filter's uniform this frame (`None` = no tint runs).
    /// Distortions do not compete for it — see [`FilterDriver::chain`].
    pub(crate) output: Option<FilterParams>,
    /// The board id behind `output` (its priority orders the chain).
    winner: Option<FilterId>,
    /// HeatDistortion's uniform while its filter is visible.
    pub(crate) heat: Option<FilterParams>,
    /// WaterDistortion's uniform while its filter is visible.
    pub(crate) water: Option<FilterParams>,
    /// `Main.tileColor` (`ApplyColorOfTheSkiesToTiles`, `Main.cs:64891-64899`)
    /// — the frame's tile tint, cached for consumers outside the world update
    /// (the keyboard's text lerp, `UIVirtualKeyboard.cs:875-878`).
    pub(crate) tile_color: [f32; 3],
    /// `Filters.Scene["MoonLordShake"].GetShader().Intensity` — the
    /// `UseIntensity` the ritual tick feeds (`Main.cs:64980`, S1-G-6); it
    /// persists while the filter is inactive, like the C# shader state.
    pub(crate) moon_lord_shake_intensity: Option<f32>,
    /// The activation gate: `NPC.MoonLordCountdown > 0` (`Main.cs:64976`).
    pub(crate) moon_lord_shake_wanted: bool,
    /// MoonLordShake's uniform while its filter is visible.
    pub(crate) moon_lord_shake: Option<FilterParams>,
    /// `Overlays.Scene["Sandstorm"]`'s uniform while its overlay is visible:
    /// the storm's background side renders inside the scene
    /// (`SceneState.cs:140`), never in the `EndCapture` pick
    /// (`FilterManager.cs:154-180`).
    pub(crate) sandstorm_overlay: Option<FilterParams>,
    /// `Overlays.Scene["Blizzard"]`'s uniform while its overlay is visible
    /// (`SceneState.cs:169-178`).
    pub(crate) blizzard_overlay: Option<FilterParams>,
    /// The last storm `(UseIntensity, UseOpacity, overlay UseOpacity)` the
    /// sandstorm writes produced while `Filters.Scene["Sandstorm"].IsActive()`
    /// held (`SceneState.cs:177-182`): those writes sit inside the `IsActive`
    /// block, so after the deactivate edge vanilla keeps the values frozen
    /// while only the 1 s board fade drains (`FilterManager.cs:109-116`).
    sandstorm_freeze: Option<(f32, f32, f32)>,
    /// The celestial-pillar `Filters.Scene["…"]` uniform while `Tower` is
    /// visible (`SceneState.cs:81-84`). A plain `Filters.Scene` row, so it
    /// applies its own pass instead of competing for the single tint slot.
    pub(crate) tower: Option<FilterParams>,
    /// The monolith mini-tower uniform while `MiniTower` is visible
    /// (`SceneState.cs:87-90`).
    pub(crate) minitower: Option<FilterParams>,
    /// The `MoonLord`/`MonolithMoonLord` uniform while `MoonLord` is visible
    /// (`SceneState.cs:85,91`).
    pub(crate) moon_lord: Option<FilterParams>,
    /// W4-c40: the `SceneState.cs:97` condition
    /// (`Main.UseStormEffects && Sandstorm.ShowSandstormVisuals()`) — the
    /// SAME boolean the Sandstorm filter manage reads; the SkyManager half
    /// of `ManageSpecialBiomeVisuals` (`:313-321`) flips
    /// `App::sandstorm_sky` on its edge in `update_scene`.
    pub(crate) sandstorm_visuals_on: bool,
    /// `MoonLordScreenShaderData.LatestFilterStrength`
    /// (`MoonLordScreenShaderData.cs:10`, static ctor `:98-101` starts at 1):
    /// the value `Main.GetMoonLordColoring` (`Main.cs:26325`) lerps the Moon
    /// Lord's parts toward `(183, 255, 255)` with. Refreshed by the shake's
    /// `Apply` each frame it runs (W4-d70).
    pub(crate) latest_filter_strength: f32,
}

impl FilterDriver {
    /// A fresh driver: the gates start at the `Settings` defaults (the
    /// `Main.cs:66571-66573` values) under the process's `TR_*` pins.
    pub(crate) fn new() -> Self {
        Self::with_pins(EnvPins::from_env())
    }

    /// [`FilterDriver::new`] with explicit pins (the testable constructor).
    pub(crate) fn with_pins(pins: EnvPins) -> Self {
        let mut driver = Self {
            board: FilterBoard::new(),
            sandstorm_fx: tr_core::scene::StormShader::new(),
            blizzard_fx: tr_core::scene::StormShader::new(),
            use_storm_effects: true,
            wave_quality: DEFAULT_WAVE_QUALITY,
            use_heat_distortion: true,
            pins,
            water_fx: WaterShader::new(),
            tile_color: [1.0, 1.0, 1.0],
            heat_intensity: 4.0,
            output: None,
            winner: None,
            heat: None,
            moon_lord_shake_intensity: None,
            moon_lord_shake_wanted: false,
            moon_lord_shake: None,
            sandstorm_overlay: None,
            blizzard_overlay: None,
            sandstorm_freeze: None,
            tower: None,
            minitower: None,
            moon_lord: None,
            sandstorm_visuals_on: false,
            // `MoonLordScreenShaderData.cs:98-101`: the static ctor starts
            // `LatestFilterStrength` at 1.
            latest_filter_strength: 1.0,
            water: None,
        };
        driver.sync_settings(&crate::settings::Settings::default());
        driver
    }

    /// Feeds the three graphics gates from `Settings` (so the menu toggles take
    /// effect live); a set `TR_*` pin overrides its setting.
    pub(crate) fn sync_settings(&mut self, settings: &crate::settings::Settings) {
        self.use_storm_effects = self.pins.storm.unwrap_or(settings.use_storm_effects);
        self.use_heat_distortion = self.pins.heat.unwrap_or(settings.use_heat_distortion);
        self.wave_quality = self
            .pins
            .waves
            .unwrap_or(i32::from(settings.wave_quality).clamp(0, 3));
    }

    /// The pass chain for this frame, in vanilla stack order
    /// (`FilterManager.EndCapture`, `FilterManager.cs:154-200`: ascending
    /// `EffectPriority`): HeatDistortion (Low), the `Overlays.Scene` storm
    /// twins (the scene-side layer), the tint winner (Medium/High), the
    /// tower/monolith/MoonLord rows (Medium/High/VeryHigh) and finally
    /// WaterDistortion/MoonLordShake (VeryHigh). Empty = no filter (the caller
    /// runs the passthrough). `water_in_view` = the liquid pass drew at least
    /// one rect; without water the distortion is the identity by construction,
    /// so its pass (and the mask target) is skipped.
    pub(crate) fn chain(&self, water_in_view: bool) -> Vec<FilterPass> {
        let mut items: Vec<(EffectPriority, FilterPass)> = Vec::with_capacity(6);
        let mut push = |priority, params: FilterParams, pass: PassId| {
            items.push((priority, FilterPass { params, pass }));
        };
        if let Some(p) = self.heat {
            push(
                FilterId::HeatDistortion.priority(),
                p,
                PassId::HEAT_DISTORTION,
            );
        }
        // The `Overlays.Scene` storm twins: vanilla draws them inside the scene
        // (`SceneState.cs:140,169-178`), before `EndCapture` stacks the filters.
        if let Some(p) = self.sandstorm_overlay {
            push(
                FilterId::SandstormOverlay.priority(),
                p,
                PassId::SANDSTORM_BACKGROUND,
            );
        }
        if let Some(p) = self.blizzard_overlay {
            push(
                FilterId::BlizzardOverlay.priority(),
                p,
                PassId::BLIZZARD_BACKGROUND,
            );
        }
        if let (Some(p), Some(id)) = (self.output, self.winner) {
            push(id.priority(), p, PassId(p.pass_index));
        }
        // The tower/monolith/MoonLord rows are ordinary `Filters.Scene` entries
        // (`ScreenEffectInitializer.cs:14-24`) that stack in the `EndCapture`
        // list at their own priorities (`FilterManager.cs:154-180`) — they never
        // compete for the single tint slot.
        if let Some(p) = self.tower {
            push(FilterId::Tower.priority(), p, PassId::TOWER);
        }
        if let Some(p) = self.minitower {
            push(FilterId::MiniTower.priority(), p, PassId::MINI_TOWER);
        }
        if let Some(p) = self.moon_lord {
            push(FilterId::MoonLord.priority(), p, PassId::MOON_LORD);
        }
        if let (Some(p), true) = (self.water, water_in_view) {
            push(
                FilterId::WaterDistortion.priority(),
                p,
                PassId::WATER_DISTORTION,
            );
        }
        if let Some(p) = self.moon_lord_shake {
            push(
                FilterId::MoonLordShake.priority(),
                p,
                PassId::MOON_LORD_SHAKE,
            );
        }
        // Stable: equal priorities keep insertion order.
        items.sort_by_key(|(priority, _)| *priority);
        items.into_iter().map(|(_, pass)| pass).collect()
    }

    /// Whether the WaterDistortion filter is visible this frame (active or
    /// fading, not hidden) — the frame renders the water mask only then.
    pub(crate) fn water_wanted(&self) -> bool {
        self.water.is_some()
    }

    /// `SceneState.ApplyVisuals` (`SceneState.cs:64-253`), phase subset.
    /// Contract (plan `**Produces:**`): returns the active filter's
    /// parameters, `None` when nothing runs. The `pass_index` field carries
    /// the WGSL pass — the post branch forwards it to `apply_filter`.
    pub(crate) fn apply_visuals(
        &mut self,
        metrics: &SceneMetrics,
        state: &mut SceneState,
        inputs: &SceneVisualInputs<'_>,
    ) -> Option<FilterParams> {
        // `Main.Update` runs `Filters.Scene.Update(gameTime)` (`Main.cs:17041`)
        // before `UpdateWorld`'s `SceneState.Update` (`:17816`): the fades step
        // first, then the conditions and parameters.
        self.board.update(inputs.dt);
        // `Main.tileColor` (`ApplyColorOfTheSkiesToTiles`, `Main.cs:64891-64899`)
        // is a Main static in the C#; cache it so consumers outside this pass
        // (the keyboard text lerp) see the same frame value.
        self.tile_color = inputs.tile_color;
        // `WaterShaderData.Update` (`WaterShaderData.cs:117-134`) rides the
        // same list walk; its clock uses the previous frame's UseIntensity.
        if self.board.in_list(FilterId::WaterDistortion) {
            self.water_fx.update(inputs.dt);
        }
        // The storm shaders' `Update` runs every frame their filter sits in
        // the active list — `FilterManager.Update` → `Filter.Update` →
        // `_shader.Update` (`FilterManager.cs:105`, `Filter.cs:20-24`) —
        // including during fade-out.
        if self.board.in_list(FilterId::Sandstorm) {
            self.sandstorm_fx
                .update_sandstorm(inputs.wind_speed_current, inputs.dt);
        }
        if self.board.in_list(FilterId::Blizzard) {
            self.blizzard_fx
                .update_blizzard(inputs.wind_speed_current, inputs.dt);
        }

        // The `ManageSpecialBiomeVisuals` subset, in the source's call order
        // (the activation order is the same-priority tie-break). Aurora (`:95`)
        // and Sepia/CRT/Test2 (`:101,103-104`) have no activation reader. Noir
        // (`:102`) has a scanned `noir_monolith` metric but no board manage
        // call either — its pass + parameter block are ported, the activation
        // reader is the gap (W4-d70 DOC-SWEEP census, research/111).
        let (heat_underworld, heat_desert) = heat_zone_flags(
            metrics.tile_center.1,
            inputs.max_tiles_y,
            inputs.world_surface,
            metrics.zone_desert,
            metrics.zone_rain,
            metrics.zone_sandstorm,
        );
        // `:81-84`: the four Celestial Pillar tints — `Filters.Scene["Nebula"]`/
        // `["Solar"]`/`["Stardust"]`/`["Vortex"]`, each `FilterTower`, High. The
        // port keeps ONE `FilterId::Tower` board slot; the active pillar's
        // `UseColor`/`UseOpacity` row rides `build_params`.
        let tower_close = [493, 507, 422, 517]
            .iter()
            .any(|&t| metrics.within_range_of_npc(t, NPCEVENT_ZONE_RADIUS));
        self.board
            .manage(FilterId::Tower, tower_close, inputs.skip_transitions);
        // `:85`: `ClosestNPCPosition[398] != Vector2.Zero` — the Moon Lord tint.
        // `:91`'s `MonolithMoonLord` shares the same `FilterMoonLord` pass; the
        // single `FilterId::MoonLord` slot covers both rows.
        let moon_lord_seen = metrics
            .closest_npc_position
            .get(398)
            .map_or(false, |&p| p != [0.0, 0.0]);
        let monolith_moon_lord = !tower_close && metrics.active_monolith_type == 4;
        self.board.manage(
            FilterId::MoonLord,
            moon_lord_seen || monolith_moon_lord,
            inputs.skip_transitions,
        );
        // `:87-90`: the four monolith mini-tower tints (`FilterMiniTower`,
        // Medium), gated on `ActiveMonolithType` and suppressed while a tower is
        // close (`flag4`). The `perspectivePlayer.*MonolithShader` term of each
        // row is not ported (no player monolith-shader state, ANALYSIS).
        let minitower_on = !tower_close && matches!(metrics.active_monolith_type, 0..=3);
        self.board
            .manage(FilterId::MiniTower, minitower_on, inputs.skip_transitions);
        // `:92`: `Main.bloodMoon || BloodMoonMonolith || bloodMoonMonolithShader`.
        self.board.manage(
            FilterId::BloodMoon,
            state.blood_moon || metrics.blood_moon_monolith,
            inputs.skip_transitions,
        );
        // `:96`: `Main.UseStormEffects & (ZoneRain && ZoneSnow)` — the Filter
        // and its overlay twin are one manage call in vanilla.
        let blizzard_zone = metrics.zone_rain && metrics.zone_snow;
        let blizzard_on = self.use_storm_effects && blizzard_zone;
        self.board
            .manage(FilterId::Blizzard, blizzard_on, inputs.skip_transitions);
        self.board.manage(
            FilterId::BlizzardOverlay,
            blizzard_on,
            inputs.skip_transitions,
        );
        // `:97`: `Main.UseStormEffects && Sandstorm.ShowSandstormVisuals()`.
        let sandstorm_on = self.use_storm_effects
            && inputs.storm.show_sandstorm_visuals(
                metrics.zone_sandstorm,
                is_desert_bg_style(inputs.bg_style),
                inputs.bg_delay,
            );
        // W4-c40: the SkyManager half of the same `ManageSpecialBiomeVisuals`
        // call (`SceneState.cs:313-321`) reads the SAME condition — the
        // caller flips `App::sandstorm_sky` on its edge.
        self.sandstorm_visuals_on = sandstorm_on;
        self.board
            .manage(FilterId::Sandstorm, sandstorm_on, inputs.skip_transitions);
        self.board.manage(
            FilterId::SandstormOverlay,
            sandstorm_on,
            inputs.skip_transitions,
        );
        // `:98-99`: `UseHeatDistortion & ((flag2 | flag3) || sunScorch > 0)`.
        self.board.manage(
            FilterId::HeatDistortion,
            heat_distortion_active(
                self.use_heat_distortion,
                heat_underworld,
                heat_desert,
                inputs.sun_scorch_counter,
            ),
            inputs.skip_transitions,
        );
        // `:100`: `Main.GraveyardVisualIntensity > 0`.
        self.board.manage(
            FilterId::Graveyard,
            state.graveyard_visual_intensity > 0.0,
            inputs.skip_transitions,
        );
        // `:105`: `Main.WaveQuality > 0`.
        self.board.manage(
            FilterId::WaterDistortion,
            water_distortion_active(self.wave_quality),
            inputs.skip_transitions,
        );
        // S1-G-6: the MoonLordShake gate — `NPC.MoonLordCountdown > 0`
        // (`Main.cs:66810-66823`); the direct `Filters.Scene.Activate/Deactivate`
        // calls there are the same active-edge flip the board's `manage`
        // performs. `Deactivate` only clears `Filter.Active` (`Filter.cs:44-47`):
        // the opacity then drains at 1/s (`FilterManager.cs:109-116`) and
        // `EndCapture` keeps applying every `IsVisible` filter (`:164`), so the
        // pass must survive the ~1 s fade-out — gate on `is_visible`, not
        // `is_active`.
        self.board.manage(
            FilterId::MoonLordShake,
            self.moon_lord_shake_wanted,
            inputs.skip_transitions,
        );
        self.moon_lord_shake = if self.board.is_visible(FilterId::MoonLordShake) {
            Some(self.build_params(FilterId::MoonLordShake, metrics, state, inputs))
        } else {
            None
        };
        // `:126-133`: the WaterDistortion `UseIntensity` (the shader keeps it
        // after deactivation, so the fade-out reuses the last value).
        if self.board.is_active(FilterId::WaterDistortion) {
            self.water_fx.intensity = water_distortion_intensity(
                metrics.tile_center,
                inputs.max_tiles_x,
                inputs.max_tiles_y,
                inputs.wind_speed_current,
                inputs.max_raining,
                inputs.world_surface,
                inputs.rock_layer,
            );
        }
        // `:142-162`: HeatDistortion's intensity and `IsHidden = intensity <= 0`.
        if self.board.is_active(FilterId::HeatDistortion) {
            self.heat_intensity = heat_distortion_intensity(
                inputs.sun_scorch_counter,
                heat_underworld,
                heat_desert,
                metrics.tile_center.1,
                inputs.max_tiles_y,
                state.outside_weather_effect_intensity,
                inputs.cloud_alpha,
                inputs.tile_color,
            );
            self.board
                .set_hidden(FilterId::HeatDistortion, self.heat_intensity <= 0.0);
        }

        // The parameter updates (`:107-188`) apply to shader objects that keep
        // their values; only the visible rows' uniforms are rendered, so the
        // driver rebuilds each of them fresh every frame (the tint winner plus
        // the stacked tower/overlay rows below). The storm `Use*` writes sit
        // inside `Filters.Scene["Sandstorm"].IsActive()` (`SceneState.cs:177-182`),
        // so after the deactivate edge vanilla stops updating them and only the
        // 1 s board fade drains (`FilterManager.cs:109-116`); the cached triple
        // below replays the last active-frame values through that window. The
        // Blizzard writes are gated on the rain+snow `flag` (`:212-227`), not on
        // the filter, so they keep tracking the live inputs while it fades.
        // `Filter.IsVisible` folds the shader's own opacity in (`Filter.cs:65`),
        // so the pick sees each filter's `CombinedOpacity` for this frame.
        let weather = state.outside_weather_effect_intensity;
        if self.board.is_active(FilterId::Sandstorm) {
            self.sandstorm_freeze = Some(self.sandstorm_shader_values(weather, inputs));
        }
        self.winner = self
            .board
            .winner_by(|id| self.combined_opacity(metrics, id, weather, inputs));
        self.output = self
            .winner
            .map(|id| self.build_params(id, metrics, state, inputs));
        // The tower/monolith/MoonLord rows are ordinary `Filters.Scene` entries
        // (`ScreenEffectInitializer.cs:14-24`): each visible one applies its own
        // pass in the `EndCapture` stack (`FilterManager.cs:154-180`) instead of
        // competing for the single tint slot, so build their uniforms from the
        // board state and let `chain` stack them (they are absent from
        // `FilterId::FILTERS`, which only pools the tint competitors).
        // `Filter.IsVisible` is the same `CombinedOpacity > 0` test as the pick
        // (`Filter.cs:63-70`): a drained shader opacity ships no pass.
        let tower_visible = self.combined_opacity(metrics, FilterId::Tower, weather, inputs) > 0.0;
        let minitower_visible =
            self.combined_opacity(metrics, FilterId::MiniTower, weather, inputs) > 0.0;
        let moon_lord_visible =
            self.combined_opacity(metrics, FilterId::MoonLord, weather, inputs) > 0.0;
        let sandstorm_overlay_visible =
            self.combined_opacity(metrics, FilterId::SandstormOverlay, weather, inputs) > 0.0;
        let blizzard_overlay_visible =
            self.combined_opacity(metrics, FilterId::BlizzardOverlay, weather, inputs) > 0.0;
        self.tower = if tower_visible {
            Some(self.build_params(FilterId::Tower, metrics, state, inputs))
        } else {
            None
        };
        self.minitower = if minitower_visible {
            Some(self.build_params(FilterId::MiniTower, metrics, state, inputs))
        } else {
            None
        };
        self.moon_lord = if moon_lord_visible {
            Some(self.build_params(FilterId::MoonLord, metrics, state, inputs))
        } else {
            None
        };
        // The `Overlays.Scene` storm twins keep their own slot: the background
        // side fades in as the foreground `UseOpacity` drains behind a backwall
        // (`SceneState.cs:140,169-178`, `Filter.cs:63-70`), and it renders in
        // the scene layer rather than through the tint pick.
        self.sandstorm_overlay = if sandstorm_overlay_visible {
            Some(self.build_params(FilterId::SandstormOverlay, metrics, state, inputs))
        } else {
            None
        };
        self.blizzard_overlay = if blizzard_overlay_visible {
            Some(self.build_params(FilterId::BlizzardOverlay, metrics, state, inputs))
        } else {
            None
        };
        // The distortions chain on top of the tint winner (vanilla stacks every
        // visible filter, `FilterManager.EndCapture`); see `chain`.
        self.heat = self.board.is_visible(FilterId::HeatDistortion).then(|| {
            // `UseImage("Images/Misc/noise")`, `UseIntensity(4f)` base
            // (`ScreenEffectInitializer.cs:41`); the intensity is the
            // `:160` value.
            let mut p = Self::base_params(inputs);
            p.intensity = self.heat_intensity;
            p.opacity = self.board.opacity(FilterId::HeatDistortion);
            p
        });
        self.water = self.board.is_visible(FilterId::WaterDistortion).then(|| {
            // `WaterShaderData.Apply` (`WaterShaderData.cs:361-376`): progress
            // (`UseProgress(_progress)`) and the intensity above. The
            // target-position/image-offset terms align `Main.waterTarget` and
            // the ripple buffer with the screen; the mask is view-aligned and
            // the ripple buffer is the neutral `_noDistortionTexture`, so both
            // stay zero (ANALYSIS: the entity-wave buffer is not ported).
            let mut p = Self::base_params(inputs);
            p.intensity = self.water_fx.intensity;
            p.progress = self.water_fx.progress;
            p.opacity = self.board.opacity(FilterId::WaterDistortion);
            p.target_pos = [0.0, 0.0];
            p
        });
        self.output
    }

    /// The `ScreenShaderData.Apply` parameters every pass receives
    /// (`ScreenShaderData.cs:139-187`): time, view size/position and the
    /// noise image size at scale 1.
    fn base_params(inputs: &SceneVisualInputs<'_>) -> FilterParams {
        let mut params = FilterParams::NEUTRAL;
        // `uTime = GlobalTimeWrappedHourly` (`:146`).
        params.time = inputs.global_time;
        // `uScreenResolution = UnscaledScreenSize` (`ScreenShaderData.cs:96`):
        // `screen / RenderZoom`, where `RenderZoom = ForcedMinimumZoom *
        // Clamp(GameZoomTarget, 1, 2)` (`Main.cs:61998-61999`). `inputs.zoom`
        // is already the clamped GameZoomTarget; the port was missing the
        // big-window `ForcedMinimumZoom` factor (J6-7), which stretched every
        // image-space pass on viewports above 1920×1200.
        let render_zoom =
            super::App::forced_minimum_zoom((inputs.screen[0], inputs.screen[1])) * inputs.zoom;
        params.screen_resolution = [
            inputs.screen[0] / render_zoom,
            inputs.screen[1] / render_zoom,
        ];
        params.screen_position = [
            inputs.view_center[0] - params.screen_resolution[0] * 0.5,
            inputs.view_center[1] - params.screen_resolution[1] * 0.5,
        ];
        // `uImageSize[1] = image dims × scale` (`:183`); `Images/Misc/noise`
        // is 256x256.
        params.image_size = [256.0, 256.0];
        params
    }

    /// `Filters.Scene["Sandstorm"].GetShader()`'s `(UseIntensity, UseOpacity)`
    /// plus the `Overlays.Scene["Sandstorm"]` `UseOpacity`
    /// (`SceneState.cs:177-182`): the live values while the foreground filter
    /// is active, the cached triple once it deactivated — vanilla's writes sit
    /// inside the `IsActive` block, so the shader keeps its last values while
    /// only the board fade drains (`FilterManager.cs:109-116`).
    fn sandstorm_shader_values(
        &self,
        weather: f32,
        inputs: &SceneVisualInputs<'_>,
    ) -> (f32, f32, f32) {
        if !self.board.is_active(FilterId::Sandstorm) {
            if let Some(frozen) = self.sandstorm_freeze {
                return frozen;
            }
        }
        let (intensity, fg) = sandstorm_foreground_params(inputs.storm.severity, weather);
        (
            intensity,
            fg,
            sandstorm_background_opacity(inputs.storm.severity, weather),
        )
    }

    /// `ScreenShaderData.CombinedOpacity` (`:84`) of a tint filter this frame:
    /// the board fade times the shader's `UseOpacity` value
    /// (`SceneState.cs:136-188`). A storm reports only its own side — the
    /// foreground `Filter` folds in `UseOpacity` (whose weather factor goes to 0
    /// behind a backwall), the `Overlays.Scene` twin the background complement;
    /// the overlay never enters the pick (`FilterId::FILTERS`), it renders from
    /// its own board slot (`FilterManager.cs:154-180`).
    fn combined_opacity(
        &self,
        metrics: &SceneMetrics,
        id: FilterId,
        weather: f32,
        inputs: &SceneVisualInputs<'_>,
    ) -> f32 {
        let fade = |f: FilterId| self.board.opacity(f);
        match id {
            // `FilterTower`/`FilterMiniTower`: the board fade × the initializer's
            // per-row `UseOpacity` (`ScreenEffectInitializer.cs:14-21`).
            FilterId::Tower => fade(id) * active_tower(metrics).map_or(0.0, |(_, _, o)| o),
            FilterId::MiniTower => {
                fade(id) * monolith_tint(metrics.active_monolith_type).map_or(0.0, |(_, o)| o)
            }
            FilterId::BloodMoon => {
                let depth = inputs.view_center[1] / 16.0;
                fade(id)
                    * blood_moon_opacity(
                        depth,
                        inputs.world_surface,
                        inputs.rock_layer,
                        inputs.remix,
                        inputs.shimmer_alpha,
                    )
            }
            // `SceneState.cs:136-138`: the foreground `Filter`'s
            // `UseOpacity = Min(1, Severity * 1.5) * outsideWeatherEffectIntensity`
            // — the background side is a different entry and never feeds this.
            // The cached value stands in once the filter deactivated (`:177-182`
            // sits inside the `IsActive` block).
            FilterId::Sandstorm => {
                let (_, fg, _) = self.sandstorm_shader_values(weather, inputs);
                fg * fade(FilterId::Sandstorm)
            }
            // `SceneState.cs:140`: the overlay's complement opacity.
            FilterId::SandstormOverlay => {
                let (_, _, bg) = self.sandstorm_shader_values(weather, inputs);
                bg * fade(FilterId::SandstormOverlay)
            }
            // `SceneState.cs:169-178`: remix pins cloudAlpha to 0.4 and the
            // Deerclops fade scales both terms.
            FilterId::Blizzard => {
                let cloud_alpha = if inputs.remix { 0.4 } else { inputs.cloud_alpha };
                let (_, fg, _) = blizzard_foreground_params(
                    cloud_alpha,
                    weather,
                    inputs.deerclops_smoothed,
                );
                fg * fade(FilterId::Blizzard)
            }
            FilterId::BlizzardOverlay => {
                let cloud_alpha = if inputs.remix { 0.4 } else { inputs.cloud_alpha };
                let (_, _, bg) = blizzard_foreground_params(
                    cloud_alpha,
                    weather,
                    inputs.deerclops_smoothed,
                );
                bg * fade(FilterId::BlizzardOverlay)
            }
            _ => fade(id),
        }
    }

    /// Assembles the winner's uniform: the shared `Apply` parameters
    /// (`ScreenShaderData.cs:139-187`) plus the per-filter block.
    fn build_params(
        &mut self,
        id: FilterId,
        metrics: &SceneMetrics,
        state: &mut SceneState,
        inputs: &SceneVisualInputs<'_>,
    ) -> FilterParams {
        let mut params = Self::base_params(inputs);
        // `CombinedOpacity = uOpacity × global opacity` (`:84`): the board's
        // fade multiplies every filter's own `UseOpacity` value.
        params.opacity = self.board.opacity(id);

        match id {
            FilterId::MoonLordShake => {
                // S1-G-6: `UseIntensity` (the tick driver) over the
                // `ScreenShaderData` default 1 (`:17`).
                params.pass_index = tr_render::PassId::MOON_LORD_SHAKE.0;
                params.intensity = self.moon_lord_shake_intensity.unwrap_or(1.0);
                // W4-d70: `MoonLordScreenShaderData.Apply`
                // (`MoonLordScreenShaderData.cs:81-96`) — the `aimAtPlayer:
                // false` row tracks the NPC anchor (`UpdateMoonLordIndex`) and
                // publishes `LatestFilterStrength` (the `GetMoonLordColoring`
                // input). While the countdown runs no Moon Lord exists, so the
                // anchor is Zero and the strength fades by its distance from
                // the scene centre — the S1-G-6 "unreachable target" note, now
                // computed rather than assumed.
                let (target, strength) = tr_core::scene::moon_lord_shader_apply(
                    false,
                    metrics.center,
                    inputs.moon_lord_npcs,
                );
                params.target_pos = target;
                self.latest_filter_strength = strength;
            }
            FilterId::Graveyard => {
                // `SceneState.cs:107-114` (`:113`'s UseIntensity(1.2) is a
                // constant; `:109`'s progress ramps with the intensity).
                params.pass_index = tr_render::PassId::GRAVEYARD.0;
                params.target_pos = [metrics.center[0], metrics.center[1]];
                params.progress = graveyard_progress(state.graveyard_visual_intensity);
                params.intensity = 1.2;
            }
            FilterId::Noir => {
                // `SceneState.cs:115-125`. Unreachable in M1 (no monolith) —
                // kept complete so the pass stays faithful once the reader
                // lands.
                params.pass_index = tr_render::PassId::NOIR.0;
                params.target_pos = [metrics.center[0], metrics.center[1]];
                params.intensity = noir_intensity(
                    inputs.tile_color,
                    inputs.world_surface as i32,
                    metrics.tile_center.1,
                    inputs.max_tiles_y - 200, // `Main.UnderworldLayer`, Main.cs:2790
                );
                params.image_offset = noir_image_offset(inputs.global_time);
            }
            FilterId::BloodMoon => {
                // `ScreenEffectInitializer.cs:27`'s UseColor(2, -0.8, -0.6) +
                // `BloodMoonScreenShaderData.Update`'s depth opacity (`:15,24`).
                params.pass_index = tr_render::PassId::BLOOD_MOON.0;
                params.color = [2.0, -0.8, -0.6, 0.0];
                let depth = inputs.view_center[1] / 16.0;
                params.opacity *= blood_moon_opacity(
                    depth,
                    inputs.world_surface,
                    inputs.rock_layer,
                    inputs.remix,
                    inputs.shimmer_alpha,
                );
            }
            FilterId::Sandstorm | FilterId::SandstormOverlay => {
                // Initializer colors (`ScreenEffectInitializer.cs:30-33`).
                params.color = [1.1, 1.0, 0.5, 0.0];
                params.secondary_color = [0.7, 0.5, 0.3, 0.0];
                let weather = state.outside_weather_effect_intensity;
                // Each storm entry carries its own shader opacity
                // (`SceneState.cs:136-141`): the foreground `Filter` the open-air
                // side, the `Overlays.Scene` twin the behind-backwall complement.
                // The pair is frozen once the filter deactivates (`:177-182`).
                let (fg_intensity, fg_shader, bg_shader) =
                    self.sandstorm_shader_values(weather, inputs);
                if id == FilterId::Sandstorm {
                    params.pass_index = tr_render::PassId::SANDSTORM_FOREGROUND.0;
                    params.intensity = fg_intensity;
                    params.opacity = fg_shader * self.board.opacity(FilterId::Sandstorm);
                } else {
                    // The overlay's intensity stays at the initializer's 0.4 —
                    // `ApplyVisuals` never re-sets it (`:140`).
                    params.pass_index = tr_render::PassId::SANDSTORM_BACKGROUND.0;
                    params.intensity = 0.4;
                    params.opacity =
                        bg_shader * self.board.opacity(FilterId::SandstormOverlay);
                }
                // Both storm shaders force `UseTargetPosition(_texturePosition)`
                // at Apply time (`SandstormShaderData.cs:25-29`).
                params.target_pos = self.sandstorm_fx.texture_pos();
                params.direction = self.sandstorm_fx.direction();
                params.image_scale = [1.0, 1.0];
            }
            FilterId::Blizzard | FilterId::BlizzardOverlay => {
                // Initializer colors + image scale (`:34-39`).
                params.color = [1.0, 1.0, 1.0, 0.0];
                params.secondary_color = [0.7, 0.7, 1.0, 0.0];
                params.image_scale = [3.0, 0.75];
                let weather = state.outside_weather_effect_intensity;
                let cloud_alpha = if inputs.remix { 0.4 } else { inputs.cloud_alpha };
                let (fg_intensity, fg_shader, bg_shader) = blizzard_foreground_params(
                    cloud_alpha,
                    weather,
                    inputs.deerclops_smoothed,
                );
                if id == FilterId::Blizzard {
                    params.pass_index = tr_render::PassId::BLIZZARD_FOREGROUND.0;
                    params.intensity = fg_intensity;
                    params.opacity = fg_shader * self.board.opacity(FilterId::Blizzard);
                } else {
                    // `UseOpacity(1 - num9)` on the `Overlays.Scene` twin
                    // (`SceneState.cs:177`); its intensity stays at 0.4.
                    params.pass_index = tr_render::PassId::BLIZZARD_BACKGROUND.0;
                    params.intensity = 0.4;
                    params.opacity = bg_shader * self.board.opacity(FilterId::BlizzardOverlay);
                }
                params.target_pos = self.blizzard_fx.texture_pos();
                params.direction = self.blizzard_fx.direction();
            }
            FilterId::Tower => {
                // `SceneState.cs:81-84`: `Filters.Scene["Nebula"]`/`["Solar"]`/
                // `["Stardust"]`/`["Vortex"]`, each `ScreenShaderData("FilterTower")`
                // with its `UseColor`/`UseOpacity` row (`ScreenEffectInitializer.cs:14-17`).
                // `UseTargetPosition(ClosestNPCPosition[type] - (0,10))` pins the
                // wash to the pillar. The single slot renders the row of the last
                // `CloseEnoughTo*Tower` probe that hits (vanilla's same-priority
                // tie-break, `FilterManager.cs:70-76`).
                params.pass_index = tr_render::PassId::TOWER.0;
                if let Some((npc_type, color, use_opacity)) = active_tower(metrics) {
                    params.color = [color[0], color[1], color[2], 0.0];
                    params.opacity = self.board.opacity(id) * use_opacity;
                    let anchor = metrics
                        .closest_npc_position
                        .get(npc_type)
                        .copied()
                        .unwrap_or(metrics.center);
                    params.target_pos = [anchor[0], anchor[1] - 10.0];
                }
            }
            FilterId::MiniTower => {
                // `SceneState.cs:87-90`: `Filters.Scene["MonolithVortex"]`/…, each
                // `ScreenShaderData("FilterMiniTower")` (`ScreenEffectInitializer.cs:18-21`).
                // The rows pass no activation source, so `uTargetPosition` stays
                // default (pass 12 does not read it).
                params.pass_index = tr_render::PassId::MINI_TOWER.0;
                if let Some((color, use_opacity)) = monolith_tint(metrics.active_monolith_type) {
                    params.color = [color[0], color[1], color[2], 0.0];
                    params.opacity = self.board.opacity(id) * use_opacity;
                }
            }
            FilterId::MoonLord => {
                // `SceneState.cs:85`/`:91`: `Filters.Scene["MoonLord"]`
                // (`MoonLordScreenShaderData`, aimAtPlayer:false) and
                // `["MonolithMoonLord"]` (aimAtPlayer:true), both `FilterMoonLord`
                // (`ScreenEffectInitializer.cs:22-24`). No `UseColor`/`UseOpacity`
                // row: `uColor` stays One (the pass carries its own tint) and the
                // pass fades by the anchor distance.
                params.pass_index = tr_render::PassId::MOON_LORD.0;
                let moon_lord_seen = metrics
                    .closest_npc_position
                    .get(398)
                    .map_or(false, |&p| p != [0.0, 0.0]);
                let (target, strength) = if moon_lord_seen {
                    // The boss row tracks the `UpdateMoonLordIndex` anchor
                    // (`MoonLordScreenShaderData.cs:20-79`).
                    tr_core::scene::moon_lord_shader_apply(
                        false,
                        metrics.center,
                        inputs.moon_lord_npcs,
                    )
                } else {
                    // `MonolithMoonLord` — aimAtPlayer:true targets the scene
                    // centre with full strength (`MoonLordScreenShaderData.cs:83-87`).
                    (metrics.center, 1.0)
                };
                params.target_pos = target;
                self.latest_filter_strength = strength;
            }
            // Never tint winners (`FilterBoard::winner` pools `FILTERS`):
            // their uniforms are built in `apply_visuals`.
            FilterId::HeatDistortion | FilterId::WaterDistortion => {}
        }
        // `uImageSize[1] = image dims × scale` (`ScreenShaderData.cs:183`);
        // the noise image is 256×256 (`Images/Misc/noise`).
        params.image_size = [256.0 * params.image_scale[0], 256.0 * params.image_scale[1]];
        params
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::scene::SceneMetrics;

    /// Default inputs: the view centre sits at (1600, 400) world px, a
    /// 1280×720 view at zoom 1, surface 100 / rock 180, a 400-tall world.
    fn inputs_with(storm: &Sandstorm) -> SceneVisualInputs<'_> {
        SceneVisualInputs {
            storm,
            wind_speed_current: 0.0,
            cloud_alpha: 0.0,
            remix: false,
            shimmer_alpha: 0.0,
            deerclops_smoothed: 0.0,
            dt: 1.0 / 60.0,
            skip_transitions: false,
            view_center: [1600.0, 400.0],
            screen: [1280.0, 720.0],
            zoom: 1.0,
            world_surface: 100.0,
            rock_layer: 180.0,
            max_tiles_x: 1000,
            max_tiles_y: 400,
            max_raining: 0.0,
            tile_color: [1.0, 1.0, 1.0],
            bg_style: 0,
            bg_delay: 0,
            global_time: 12.5,
            moon_lord_npcs: &[],
            sun_scorch_counter: 0,
        }
    }

    #[test]
    fn test_driver_uniform_fill_matches_apply() {
        // `ScreenShaderData.Apply` (`:139-187`): the shared parameters every
        // pass receives, filled from the inputs.
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        let mut driver = FilterDriver::new();
        // Activate the graveyard by pinning the intensity; the first call is
        // the world-load (skip) frame, so the fade snaps to 1.
        state.graveyard_visual_intensity = 1.0;
        inputs.skip_transitions = true;
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("graveyard active");
        assert!((params.time - 12.5).abs() < 1e-6, "uTime");
        assert_eq!(
            params.screen_resolution,
            [1280.0, 720.0],
            "uScreenResolution = screen / zoom"
        );
        assert_eq!(
            params.screen_position,
            [1600.0 - 640.0, 400.0 - 360.0],
            "uScreenPosition = view top-left"
        );
        assert_eq!(params.image_size, [256.0, 256.0], "noise dims × scale");
        // The graveyard block (`SceneState.cs:107-114`).
        assert_eq!(params.pass_index, tr_render::PassId::GRAVEYARD.0);
        assert_eq!(
            params.target_pos,
            [1600.0, 400.0],
            "UseTargetPosition(Center)"
        );
        assert!((params.progress - 0.75).abs() < 1e-6, "Lerp(0, 0.75, 1.0)");
        assert_eq!(params.intensity, 1.2, "UseIntensity(1.2)");
        assert_eq!(params.opacity, 1.0, "no UseOpacity call, fade snapped");
    }

    #[test]
    fn test_DW_3_1_blood_moon_params_matrix_and_depth() {
        let metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        let mut driver = FilterDriver::new();
        state.force("BLOODMOON", 1.0);
        inputs.skip_transitions = true; // the world-load frame snaps the fade
        // The view centre tile y = 400/16 = 25 — above worldSurface + 50 →
        // full opacity 0.75.
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("blood moon active");
        assert_eq!(params.pass_index, tr_render::PassId::BLOOD_MOON.0);
        assert_eq!(params.color, [2.0, -0.8, -0.6, 0.0], "initializer :27");
        assert!((params.opacity - 0.75).abs() < 1e-6);

        // Descend to just above rockLayer + 100: the depth term drains the
        // opacity but the filter is still visible (`CombinedOpacity > 0`).
        inputs.view_center[1] = 279.5 * 16.0;
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("still the winner while barely visible");
        assert!(params.opacity < 0.01, "deep underground the tint fades");

        // At rockLayer + 100 the opacity is 0: `IsVisible` is false, no tint.
        inputs.view_center[1] = 300.0 * 16.0;
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none()
        );
    }

    #[test]
    fn test_DW_3_3_sandstorm_foreground_background_split() {
        let mut metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let mut storm = Sandstorm::new();
        storm.force_severity(0.8);
        let mut inputs = inputs_with(&storm);
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = true;
        state.outside_weather_effect_intensity = 1.0;
        inputs.bg_style = 2; // a desert bg variant
        inputs.skip_transitions = true; // the world-load frame snaps the fade
        inputs.bg_delay = 0;
        // The zone needs a desert-surface scan with the storm happening.
        metrics.zone_desert = true;
        metrics.zone_sandstorm = true;
        metrics.surface_atmospherics = true;

        // In the open the FOREGROUND filter dominates.
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("storm active");
        assert_eq!(params.pass_index, tr_render::PassId::SANDSTORM_FOREGROUND.0);
        assert_eq!(params.color, [1.1, 1.0, 0.5, 0.0]);
        assert_eq!(params.secondary_color, [0.7, 0.5, 0.3, 0.0]);
        let (intensity, opacity) = sandstorm_foreground_params(0.8, 1.0);
        assert!((params.intensity - intensity).abs() < 1e-6);
        assert!((params.opacity - opacity).abs() < 1e-6);
        // The scroll rides the shader state (uTargetPosition).
        assert_eq!(params.target_pos, driver.sandstorm_fx.texture_pos());
        // In the open the background complement is 0: no overlay pass.
        assert!(
            driver.sandstorm_overlay.is_none(),
            "1 - weather = 0 in the open"
        );

        // Behind a backwall the weather intensity drains: the foreground
        // `Filter`'s `UseOpacity` goes to 0, so `Filter.IsVisible` is false and
        // it drops out of the pick (`Filter.cs:63-70`) instead of shadowing a
        // later filter. The `Overlays.Scene` twin keeps its complement opacity
        // from its own slot (`SceneState.cs:140`).
        state.outside_weather_effect_intensity = 0.0;
        let params = driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(
            params.is_none(),
            "the foreground Filter is not visible at weather 0"
        );
        let bg = sandstorm_background_opacity(0.8, 0.0);
        let overlay = driver
            .sandstorm_overlay
            .expect("the overlay slot draws the background side");
        assert_eq!(
            overlay.pass_index,
            tr_render::PassId::SANDSTORM_BACKGROUND.0
        );
        assert!((overlay.opacity - bg).abs() < 1e-6);
        assert!(
            (overlay.intensity - 0.4).abs() < 1e-6,
            "initializer intensity"
        );
        assert!(
            driver
                .chain(false)
                .iter()
                .any(|p| p.pass == tr_render::PassId::SANDSTORM_BACKGROUND),
            "the background pass rides the chain"
        );

        // With the graphics toggle off nothing activates.
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = false;
        state.outside_weather_effect_intensity = 1.0;
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none()
        );
    }

    #[test]
    fn test_DW_3_3_blizzard_params_and_split() {
        let mut metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = true;
        state.outside_weather_effect_intensity = 1.0;
        inputs.skip_transitions = true; // the world-load frame snaps the fade
        inputs.cloud_alpha = 0.5;
        metrics.zone_rain = true;
        metrics.zone_snow = true;

        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("blizzard active");
        assert_eq!(params.pass_index, tr_render::PassId::BLIZZARD_FOREGROUND.0);
        assert_eq!(params.color, [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(params.secondary_color, [0.7, 0.7, 1.0, 0.0]);
        assert_eq!(params.image_scale, [3.0, 0.75], "initializer :36");
        assert_eq!(params.image_size, [768.0, 192.0], "dims × scale (`:183`)");
        let (intensity, fg, _bg) = blizzard_foreground_params(0.5, 1.0, 0.0);
        assert!((params.intensity - intensity).abs() < 1e-6);
        assert!((params.opacity - fg).abs() < 1e-6);
        assert_eq!(params.target_pos, driver.blizzard_fx.texture_pos());
        assert!(
            driver.blizzard_overlay.is_none(),
            "1 - num9 = 0 in the open"
        );

        // Behind a backwall the foreground `UseOpacity` (num9) drains to 0 —
        // the Filter is not visible (`Filter.cs:63-70`) — and the
        // `Overlays.Scene` twin carries `1 - num9` from its own slot.
        state.outside_weather_effect_intensity = 0.0;
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "the foreground Filter is not visible at weather 0"
        );
        let overlay = driver
            .blizzard_overlay
            .expect("the overlay slot draws the background side");
        assert_eq!(overlay.pass_index, tr_render::PassId::BLIZZARD_BACKGROUND.0);
        assert!(
            (overlay.opacity - 1.0).abs() < 1e-6,
            "1 - num9 at ow=0"
        );
    }

    #[test]
    fn tower_minitower_and_moon_lord_rows_ride_the_chain() {
        // `ScreenEffectInitializer.cs:14-24`: the tower/monolith/MoonLord rows
        // are ordinary `Filters.Scene` entries that stack in `EndCapture`
        // (`FilterManager.cs:154-180`), so their passes must be reachable even
        // though the single tint slot only pools `FilterId::FILTERS`.
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        metrics.closest_npc_position[493] = [1600.0, 300.0]; // Stardust pillar
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "the tower never claims the tint slot"
        );
        let tower = driver.tower.expect("the pillar tint is visible");
        assert_eq!(tower.pass_index, tr_render::PassId::TOWER.0);
        assert!((tower.opacity - 0.5).abs() < 1e-6, "Stardust UseOpacity 0.5");
        assert_eq!(tower.color, [0.0, 0.5, 1.0, 0.0]);
        assert_eq!(tower.target_pos, [1600.0, 290.0], "anchor - (0, 10)");
        assert!(
            driver
                .chain(false)
                .iter()
                .any(|p| p.pass == tr_render::PassId::TOWER),
            "the tower pass is in the chain"
        );

        // The monolith mini-towers (`:87-90`) with no pillar in range.
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        metrics.active_monolith_type = 2; // MonolithStardust
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        let mini = driver.minitower.expect("the monolith tint is visible");
        assert_eq!(mini.pass_index, tr_render::PassId::MINI_TOWER.0);
        assert!(
            (mini.opacity - 0.5).abs() < 1e-6,
            "Stardust row UseOpacity 0.5"
        );
        assert!(driver
            .chain(false)
            .iter()
            .any(|p| p.pass == tr_render::PassId::MINI_TOWER));

        // `MonolithMoonLord` (`:91`) rides the `FilterMoonLord` pass.
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        metrics.active_monolith_type = 4;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        let ml = driver.moon_lord.expect("the Moon Lord tint is visible");
        assert_eq!(ml.pass_index, tr_render::PassId::MOON_LORD.0);
        assert_eq!(
            ml.target_pos,
            [1600.0, 400.0],
            "the monolith aims at the scene centre with strength 1"
        );
        assert!(driver
            .chain(false)
            .iter()
            .any(|p| p.pass == tr_render::PassId::MOON_LORD));
    }

    /// A driver whose graveyard has been live since a snapped first frame.
    fn graveyard_driver(
        metrics: &SceneMetrics,
        state: &mut SceneState,
        inputs: &mut SceneVisualInputs<'_>,
    ) -> FilterDriver {
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = true;
        state.graveyard_visual_intensity = 1.0;
        inputs.skip_transitions = true;
        let p = driver
            .apply_visuals(metrics, state, inputs)
            .expect("graveyard active");
        assert_eq!(p.pass_index, tr_render::PassId::GRAVEYARD.0);
        inputs.skip_transitions = false;
        driver
    }

    #[test]
    fn invisible_blood_moon_does_not_shadow_graveyard() {
        // `Filter.IsVisible` folds the shader opacity in (`Filter.cs:65`): a
        // later blood moon below rockLayer + 100 has opacity 0 and is skipped.
        let metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.view_center[1] = 300.0 * 16.0; // below rock (180) + 100
        let mut driver = graveyard_driver(&metrics, &mut state, &mut inputs);
        state.blood_moon = true;
        for _ in 0..5 {
            let p = driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .expect("graveyard stays visible");
            assert_eq!(p.pass_index, tr_render::PassId::GRAVEYARD.0);
            assert_eq!(p.opacity, 1.0);
        }
    }

    #[test]
    fn visible_later_blood_moon_still_wins() {
        let metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm); // tile y 25: full 0.75 opacity
        let mut driver = graveyard_driver(&metrics, &mut state, &mut inputs);
        state.blood_moon = true;
        // The activation frame fades from 0 (`FilterManager.Update` runs
        // before the manage call), so the moon is visible from the next frame.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let p = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("blood moon visible");
        assert_eq!(p.pass_index, tr_render::PassId::BLOOD_MOON.0);
    }

    #[test]
    fn zero_opacity_storm_does_not_shadow_graveyard() {
        let mut metrics = SceneMetrics::new();
        metrics.zone_desert = true;
        metrics.zone_sandstorm = true;
        metrics.surface_atmospherics = true;
        let mut state = SceneState::new();
        state.outside_weather_effect_intensity = 1.0;
        let mut storm = Sandstorm::new();
        storm.force_severity(0.5);
        storm.severity = 0.0; // happening, but both fg and bg opacity are 0
        let mut inputs = inputs_with(&storm);
        inputs.bg_style = 2;
        let mut driver = graveyard_driver(&metrics, &mut state, &mut inputs);
        let p = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("graveyard stays visible");
        assert!(driver.board.is_active(FilterId::Sandstorm), "storm active");
        assert_eq!(p.pass_index, tr_render::PassId::GRAVEYARD.0);
    }

    #[test]
    fn test_DW_3_4_driver_switch_crossfade() {
        // A storm dying while the graveyard persists: the winner swaps from
        // the storm pass to the graveyard pass, each at its own fade opacity.
        let mut metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let mut storm = Sandstorm::new();
        storm.force_severity(0.8);
        let mut inputs = inputs_with(&storm);
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = true;
        metrics.zone_desert = true;
        metrics.zone_sandstorm = true;
        metrics.surface_atmospherics = true;
        inputs.bg_style = 2;
        state.graveyard_visual_intensity = 1.0;

        // Both activate on the first (skip) frame — the world-load frame
        // vanilla snaps via `skipTransitions` (`SceneState.cs:355-365`); the
        // storm (High) wins at once.
        inputs.skip_transitions = true;
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("storm active");
        assert_eq!(params.pass_index, tr_render::PassId::SANDSTORM_FOREGROUND.0);
        assert!((params.opacity - 1.0).abs() < 1e-6, "skip frame snaps");
        inputs.skip_transitions = false;

        // The storm ends: the zone clears, the storm slot fades out over 1 s
        // while the graveyard (still active) waits; the storm stays the winner
        // until it drains (the f32 fade tail can linger a frame past 60 —
        // vanilla accumulates the same way).
        metrics.zone_sandstorm = false;
        metrics.zone_desert = false;
        // The deactivation frame itself still renders at full opacity (the
        // board's fade update runs before the manage call, vanilla order).
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("storm still the winner");
        assert_eq!(params.pass_index, tr_render::PassId::SANDSTORM_FOREGROUND.0);
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("storm fading");
        assert!(params.opacity < 1.0, "fading out");

        // Once the storm's opacity drains, the graveyard pass takes over at
        // full strength.
        let mut params = None;
        for _ in 0..70 {
            params = driver.apply_visuals(&metrics, &mut state, &inputs);
            if params.map_or(false, |p| p.pass_index == tr_render::PassId::GRAVEYARD.0) {
                break;
            }
        }
        let params = params.expect("graveyard takes over");
        assert_eq!(params.pass_index, tr_render::PassId::GRAVEYARD.0);
        assert!((params.opacity - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_DW_4_3_driver_water_params_follow_apply_visuals() {
        // `SceneState.cs:126-133` + `WaterShaderData.cs:117-134,361-376`.
        let mut metrics = SceneMetrics::new();
        metrics.tile_center = (500, 100);
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.wind_speed_current = 0.4;
        inputs.max_raining = 0.5;
        let mut driver = FilterDriver::new();
        driver.wave_quality = 3;
        inputs.skip_transitions = true;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let expected = water_distortion_intensity((500, 100), 1000, 400, 0.4, 0.5, 100.0, 180.0);
        let water = driver
            .water
            .expect("WaveQuality 3 activates WaterDistortion");
        assert!((water.intensity - expected).abs() < 1e-6, "UseIntensity");
        assert_eq!(water.opacity, 1.0, "skip frame snaps the fade");
        assert_eq!(water.progress, 0.0, "not in the active list before frame 1");
        assert_eq!(water.target_pos, [0.0, 0.0], "mask is view-aligned");
        assert_eq!(water.image_size, [256.0, 256.0]);
        assert_eq!(water.screen_resolution, [1280.0, 720.0]);
        // Next frame: `_progress += dt * Intensity * 0.75`.
        inputs.skip_transitions = false;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let water = driver.water.expect("still active");
        let want = (1.0 / 60.0) * expected * 0.75;
        assert!(
            (water.progress - want).abs() < 1e-7,
            "{} vs {want}",
            water.progress
        );
        // WaterDistortion never claims the tint slot.
        assert!(driver.output.is_none());
    }

    #[test]
    fn test_DW_4_4_wave_quality_zero_drops_the_water_pass() {
        let metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.wave_quality = 0;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(
            driver.water.is_none(),
            "WaveQuality 0 deactivates the filter"
        );
        assert!(!driver.water_wanted());
        assert!(
            driver.chain(true).is_empty(),
            "no pass even with water in view"
        );

        // With the default quality, water out of view still runs no pass
        // (identity by construction), and water in view runs exactly one.
        let mut driver = FilterDriver::new();
        driver.wave_quality = 3;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver.water_wanted());
        assert!(
            driver.chain(false).is_empty(),
            "no water in view -> no pass"
        );
        let chain = driver.chain(true);
        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].pass, PassId::WATER_DISTORTION);
        assert_eq!(
            chain[0].params.pass_index, 0,
            "apply_filters stamps the index"
        );
    }

    #[test]
    fn test_DW_4_1_driver_heat_underworld_and_hidden() {
        // `SceneState.cs:98-99,142-162`.
        let mut metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm); // 400 tall world: underworld Y > 80
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.wave_quality = 0;
        metrics.tile_center = (500, 140); // (140 - 80) / 120 = 0.5 -> 1.0
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let heat = driver.heat.expect("underworld activates HeatDistortion");
        assert!((heat.intensity - 1.0).abs() < 1e-6);
        assert_eq!(heat.opacity, 1.0);
        assert_eq!(driver.chain(false).len(), 1);
        assert_eq!(driver.chain(false)[0].pass, PassId::HEAT_DISTORTION);

        // Deeper: the ramp tops out at 2.
        inputs.skip_transitions = false;
        metrics.tile_center = (500, 300);
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!((driver.heat.expect("active").intensity - 2.0).abs() < 1e-6);

        // The desert-surface branch under a cloudy sky has intensity 0:
        // `IsHidden = true` removes the pass although the filter is active.
        let mut driver = FilterDriver::new();
        driver.wave_quality = 0;
        metrics.zone_desert = true;
        metrics.tile_center = (500, 50);
        inputs.cloud_alpha = 0.6;
        inputs.skip_transitions = true;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver.board.is_active(FilterId::HeatDistortion));
        assert!(driver.heat.is_none(), "hidden at intensity 0");
        // Clear sky: 1 * 4 * 0.5 * brightness(1) = 2.
        inputs.cloud_alpha = 0.0;
        inputs.skip_transitions = false;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!((driver.heat.expect("visible again").intensity - 2.0).abs() < 1e-6);
    }

    #[test]
    fn test_DW_4_1_heat_toggle_and_env_pins() {
        let mut metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        metrics.tile_center = (500, 300);
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false; // TR_HEAT=0 / the graphics toggle
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver.heat.is_none());
        // Pins: `Main.WaveQuality` defaults to 3 and clamps to 0..=3; the heat
        // toggle defaults on.
        assert_eq!(parse_wave_quality(None), 3);
        assert_eq!(parse_wave_quality(Some("0")), 0);
        assert_eq!(parse_wave_quality(Some(" 2 ")), 2);
        assert_eq!(parse_wave_quality(Some("9")), 3);
        assert_eq!(parse_wave_quality(Some("-4")), 0);
        assert_eq!(parse_wave_quality(Some("x")), 3);
        assert!(parse_use_heat(None));
        assert!(parse_use_heat(Some("1")));
        assert!(!parse_use_heat(Some("0")));
    }

    #[test]
    fn test_DW_4_1_chain_order_heat_tint_water() {
        // Vanilla stack order = ascending priority: Low heat, Medium tint,
        // VeryHigh water (`ScreenEffectInitializer.cs:41-42`,
        // `FilterManager.EndCapture`).
        let mut metrics = SceneMetrics::new();
        metrics.tile_center = (500, 300);
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        state.force("BLOODMOON", 1.0);
        let mut driver = FilterDriver::new();
        driver.wave_quality = 3;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let order: Vec<u32> = driver.chain(true).iter().map(|p| p.pass.0).collect();
        assert_eq!(
            order,
            [8, PassId::BLOOD_MOON.0, 9],
            "heat, blood moon, water"
        );
        // Without water in view the tint and heat remain.
        let order: Vec<u32> = driver.chain(false).iter().map(|p| p.pass.0).collect();
        assert_eq!(order, [8, PassId::BLOOD_MOON.0]);
        // A High-priority storm still sorts below the water pass.
        let mut storm = Sandstorm::new();
        storm.force_severity(0.8);
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        inputs.bg_style = 2;
        metrics.zone_desert = true;
        metrics.zone_sandstorm = true;
        metrics.surface_atmospherics = true;
        metrics.tile_center = (500, 50);
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = true;
        driver.wave_quality = 3;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let order: Vec<u32> = driver.chain(true).iter().map(|p| p.pass.0).collect();
        assert_eq!(*order.last().unwrap(), 9, "water is last");
        assert!(order.contains(&PassId::SANDSTORM_FOREGROUND.0));
    }

    fn pins(vars: &[(&str, &str)]) -> EnvPins {
        EnvPins::from_lookup(|var| {
            vars.iter()
                .find(|(k, _)| *k == var)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn test_settings_defaults_feed_the_driver_gates() {
        // `Main.cs:66571-66573`: storm effects on, heat on, WaveQuality 3.
        let driver = FilterDriver::with_pins(EnvPins::default());
        assert!(driver.use_storm_effects, "UseStormEffects = true");
        assert!(driver.use_heat_distortion, "UseHeatDistortion = true");
        assert_eq!(driver.wave_quality, 3, "WaveQuality = 3");
    }

    #[test]
    fn test_settings_toggle_flips_the_gate_live() {
        let mut driver = FilterDriver::with_pins(EnvPins::default());
        let mut settings = crate::settings::Settings::default();
        settings.use_storm_effects = false;
        settings.use_heat_distortion = false;
        settings.wave_quality = 1;
        driver.sync_settings(&settings);
        assert!(!driver.use_storm_effects);
        assert!(!driver.use_heat_distortion);
        assert_eq!(driver.wave_quality, 1);

        // The Sandstorm gate actually follows: storm zone + toggle off = none.
        let mut metrics = SceneMetrics::new();
        metrics.zone_desert = true;
        metrics.zone_sandstorm = true;
        metrics.surface_atmospherics = true;
        let mut state = SceneState::new();
        let mut storm = Sandstorm::new();
        storm.force_severity(0.8);
        let mut inputs = inputs_with(&storm);
        inputs.bg_style = 2;
        inputs.skip_transitions = true;
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none()
        );
        settings.use_storm_effects = true;
        driver.sync_settings(&settings);
        assert!(driver.use_storm_effects, "toggling back re-enables");
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_some()
        );
    }

    #[test]
    fn test_env_pins_override_settings() {
        let mut settings = crate::settings::Settings::default();
        settings.use_storm_effects = false;
        settings.use_heat_distortion = true;
        settings.wave_quality = 3;
        let mut driver = FilterDriver::with_pins(pins(&[
            ("TR_STORM", "1"),
            ("TR_HEAT", "0"),
            ("TR_WAVES", "1"),
        ]));
        driver.sync_settings(&settings);
        assert!(
            driver.use_storm_effects,
            "TR_STORM pins on over the setting"
        );
        assert!(!driver.use_heat_distortion, "TR_HEAT=0 pins off");
        assert_eq!(driver.wave_quality, 1, "TR_WAVES pins the quality");
        // The pin survives every later sync.
        settings.wave_quality = 2;
        driver.sync_settings(&settings);
        assert_eq!(driver.wave_quality, 1);
        // TR_STORM=0 pins off over an enabled setting; garbage pins nothing.
        let mut driver = FilterDriver::with_pins(pins(&[("TR_STORM", "0"), ("TR_WAVES", "x")]));
        settings.use_storm_effects = true;
        driver.sync_settings(&settings);
        assert!(!driver.use_storm_effects);
        assert_eq!(driver.wave_quality, 2, "garbage TR_WAVES falls to settings");
    }

    #[test]
    fn driver_without_conditions_is_identity() {
        // No forces, no zones, no graveyard: nothing activates and the post
        // branch falls back to the passthrough (DW-2.1's identity holds).
        let metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let inputs = inputs_with(&storm);
        let mut driver = FilterDriver::new();
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none()
        );
        assert!(driver.output.is_none());
    }
}
