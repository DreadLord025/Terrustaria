//! The screen-filter driver — `SceneState.ApplyVisuals`'s port
//! (`SceneState.cs:68-299`, M1 subset). Per frame it steps the filter board's
//! fades (the `Filters.Scene.Update` half, `Main.cs:17316`), evaluates the
//! `ManageSpecialBiomeVisuals` conditions, refreshes the storm shader state
//! and assembles the visible filters' uniforms for the post pass. The pure
//! state machines (board, storm shaders, parameter formulas) live in
//! `tr_core::scene`; this module owns the uniform assembly because
//! `FilterParams` is a render type. `FilterManager.EndCapture`
//! (`FilterManager.cs:154-195`) applies every visible filter in the
//! `_activeFilters` list order — the tints stack instead of competing for
//! one winner.
//!
//! The C# routine reads `Main.*` statics; the port passes them per frame
//! through [`SceneVisualInputs`]. The `Noir`/Sepia/CRT/Test2 monolith rows
//! activate from the scanned monolith metrics and the worn-item shader flags.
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

/// `Main.WaveQuality` default (`Main.cs:435`, field initializer — no static ctor).
const DEFAULT_WAVE_QUALITY: i32 = 3;

/// `TR_WAVES=<0..3>`: pins `Main.WaveQuality` (clamped to its load range,
/// `Main.cs:4695-4703`); unset/garbage is no pin.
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

/// [`pin_use_heat`] resolved against the retail default true (`Main.cs:439`).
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
/// HeatDistortion branches that read it (`SceneState.cs:122,187`) take the
/// live counter through [`SceneVisualInputs::sun_scorch_counter`].

/// The 672 `DD2ElderWins` marker's filter-driving state (A07-0016 /
/// `Projectile.cs:36955-37022`): `state` = `localAI[1]` (0 ramp, 1 hold,
/// 2 vortex, 3 deactivate), `local_ai0` = `localAI[0]`, `center` = `Center`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CrystalDestructionInput {
    pub(crate) state: i32,
    pub(crate) local_ai0: f32,
    pub(crate) center: [f32; 2],
}

/// The `Main.*` statics and per-frame values `ApplyVisuals` reads
/// (`SceneState.cs:68-299`).
pub(crate) struct SceneVisualInputs<'a> {
    /// `Sandstorm` (the event state; `Severity` feeds the storm parameters).
    pub(crate) storm: &'a Sandstorm,
    /// `Main.windSpeedCurrent` (`SandstormShaderData.cs:12`).
    pub(crate) wind_speed_current: f32,
    /// `Main.cloudAlpha` — the Blizzard block's `num10` (`SceneState.cs:214`).
    pub(crate) cloud_alpha: f32,
    /// `Main.remixWorld` (`SceneState.cs:215`, `BloodMoonScreenShaderData.cs:16`):
    /// the remix cloudAlpha=0.4 override and the blood-moon depth formula.
    pub(crate) remix: bool,
    /// `Main.shimmerAlpha` (`BloodMoonScreenShaderData.cs:20-23`): the blood-moon
    /// opacity is multiplied by `1 - shimmerAlpha`.
    pub(crate) shimmer_alpha: f32,
    /// `SceneState._deerclopsBlizzardSmoothedEffect` (`SceneState.cs:220`): the
    /// Deerclops-near blizzard fade.
    pub(crate) deerclops_smoothed: f32,
    /// Frame elapsed — the board's 1/s fades and the storm texture scroll.
    pub(crate) dt: f32,
    /// The `SceneState.skipTransitions` value captured before
    /// `SceneState::update` (vanilla reads it inside `Update` before the
    /// `:65` flip) — the first-frame snap.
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
    /// `Main.maxRaining` — the WaterDistortion rain term (`SceneState.cs:163`).
    pub(crate) max_raining: f32,
    /// `Main.tileColor` — the frame's tile tint; only the Noir formula reads
    /// its brightness (`SceneState.cs:143`).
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
    /// `Player.sunScorchCounter` (`Player.cs:2340`) — the HeatDistortion
    /// branches' third term (`SceneState.cs:122,187`). W4-d70 DOC-SWEEP.
    pub(crate) sun_scorch_counter: i32,
    /// `perspectivePlayer.bloodMoonMonolithShader` (`Player.cs:2018`,
    /// `ApplyShader` 4054 `:14354-14356`): the third term of
    /// `ManageSpecialBiomeVisuals("BloodMoon", ...)` (`SceneState.cs:116`).
    pub(crate) blood_moon_monolith_shader: bool,
    /// `perspectivePlayer.vortexMonolithShader` (`Player.cs:2012`,
    /// `ApplyShader` 3536): `SceneState.cs:111` term.
    pub(crate) vortex_monolith_shader: bool,
    /// `perspectivePlayer.nebulaMonolithShader` (`:2010`, 3537): `:112`.
    pub(crate) nebula_monolith_shader: bool,
    /// `perspectivePlayer.stardustMonolithShader` (`:2008`, 3538): `:113`.
    pub(crate) stardust_monolith_shader: bool,
    /// `perspectivePlayer.solarMonolithShader` (`:2014`, 3539): `:114`.
    pub(crate) solar_monolith_shader: bool,
    /// `perspectivePlayer.moonLordMonolithShader` (`:2016`, 4318): `:115`.
    pub(crate) moon_lord_monolith_shader: bool,
    /// `perspectivePlayer.noirShader` (`Player.cs:1990`, 5655): `:126`.
    pub(crate) noir_shader: bool,
    /// `perspectivePlayer.dontStarveShader` (`:1988`, 5113): `:125`.
    pub(crate) dont_starve_shader: bool,
    /// `perspectivePlayer.CRTMonolithShader` (`:2022`, 5598): `:127`.
    pub(crate) crt_monolith_shader: bool,
    /// `perspectivePlayer.retroMonolithShader` (`:2024`, 5599): `:128`.
    pub(crate) retro_monolith_shader: bool,
    /// `Main.onlyDontStarveWorld` (`Main.cs:2861-2871`): `:125`.
    pub(crate) only_dont_starve_world: bool,
    /// `Main.dayTime` / `Main.time` / `Main.moonPhase` / `Main.starGame` /
    /// `Main.starsHit` — the `SepiaScreenShaderData.Update` inputs
    /// (`SepiaScreenShaderData.cs:14-64`).
    pub(crate) day_time: bool,
    pub(crate) world_time: f64,
    pub(crate) moon_phase: i32,
    pub(crate) star_game: bool,
    pub(crate) stars_hit: i32,
    /// `FocusHelper.GameplayActive` (`FocusHelper.cs:11-17`): the window is
    /// selected and the game is not paused. `FocusHelper.UpdateVisualEffects`
    /// gates the Sandstorm/Blizzard texture scroll (`SandstormShaderData.cs:15-18`,
    /// `BlizzardShaderData.cs:27-30`) and `FocusHelper.PauseLiquidRenderer =
    /// !GameplayActive` gates `WaterShaderData.Update`'s progress
    /// (`WaterShaderData.cs:119-128`).
    pub(crate) update_visual_effects: bool,
    /// `DD2Event.Ongoing` (`DD2Event.cs:197-202`): while false the three DD2
    /// crystal filters deactivate (`UpdateTime`).
    pub(crate) dd2_ongoing: bool,
    /// The live 672 defeat-scene marker (`Projectile.cs:36955-37022`), if any.
    pub(crate) crystal_destruction: Option<CrystalDestructionInput>,
    /// The drawing winning Eternia crystal 548 (`Main.cs:24501-24515`):
    /// `(progress = clamp(ai[0]/450, 0, 1), center)`.
    pub(crate) crystal_win: Option<(f32, [f32; 2])>,
}

/// `SceneMetrics.NPCEventZoneRadius` (`SceneMetrics.cs:130`): the radius the
/// four `CloseEnoughTo*Tower` probes use (`SceneMetrics.cs:276-282`).
const NPCEVENT_ZONE_RADIUS: f64 = 4000.0;

/// The celestial pillars' `FilterTower` rows (`ScreenEffectInitializer.cs:14-17`),
/// in the `ManageSpecialBiomeVisuals` call order (`SceneState.cs:105-108`):
/// (NPC type, `UseColor`, `UseOpacity`). Each row is its own `Filters.Scene`
/// entry with its own `Active`/opacity fade (`Filter.cs:8,44-47`;
/// `FilterManager.cs:109-116`).
const TOWER_ROWS: [(usize, [f32; 3], f32); 4] = [
    (493, [0.0, 0.5, 1.0], 0.5),  // Stardust (`:16`)
    (507, [1.0, 0.0, 0.9], 0.35), // Nebula   (`:14`)
    (422, [0.0, 0.7, 0.7], 0.5),  // Vortex   (`:17`)
    (517, [1.0, 0.7, 0.0], 0.3),  // Solar    (`:15`)
];

/// The monolith mini-tower rows, indexed by `ActiveMonolithType` 0..=3
/// (`SceneState.cs:111-114`: 0 Vortex, 1 Nebula, 2 Stardust, 3 Solar):
/// (`UseColor`, `UseOpacity`) from `ScreenEffectInitializer.cs:18-21`. Type 4
/// is the Moon Lord monolith, which rides the `FilterMoonLord` pass instead
/// (`:115`).
const MINITOWER_ROWS: [([f32; 3], f32); 4] = [
    ([0.0, 0.7, 0.7], 0.5),  // MonolithVortex   (`:21`)
    ([1.0, 0.0, 0.9], 0.35), // MonolithNebula   (`:18`)
    ([0.0, 0.5, 1.0], 0.5),  // MonolithStardust (`:20`)
    ([1.0, 0.7, 0.0], 0.3),  // MonolithSolar    (`:19`)
];

/// The two `FilterMoonLord` rows (`ScreenEffectInitializer.cs:22,24`,
/// `SceneState.cs:109,115`): the VeryHigh boss `MoonLord` filter
/// (`aimAtPlayer:false`) and the separate Medium `MonolithMoonLord` filter
/// (`aimAtPlayer:true`).
const MOON_LORD_ROW_BOSS: usize = 0;
const MOON_LORD_ROW_MONOLITH: usize = 1;

/// `FilterManager._filterLimit` (`FilterManager.cs:15`, the `FilterLimit`
/// preference default 16 at `:37`; the preference itself is not ported) and
/// `_priorityThreshold` (`:17`, the `FilterPriorityThreshold` preference
/// default `VeryLow` at `:38`): only nodes with `Priority >= threshold` count
/// towards `_activeFilterCount`, and only the last `FILTER_LIMIT` counted
/// nodes of `_activeFilters` get `Filter.Update`, the fade-in and the
/// `EndCapture` application (`:100-108,161-164`).
const FILTER_LIMIT: usize = 16;
const PRIORITY_THRESHOLD: EffectPriority = EffectPriority::VeryLow;

/// One `Filters.Scene` row's own state (`Filter.cs:8,44-47`,
/// `FilterManager.cs:109-116`): `Active`, the 1/s `Opacity` fade (the
/// shader's `UseGlobalOpacity`, `Filter.cs:20-24`) and the last
/// `UseTargetPosition` value (`Filter.cs:37-42`, `SceneState.cs:387`), which
/// survives the fade-out because `Deactivate` only clears `Active`.
#[derive(Clone, Copy, Debug, Default)]
struct RowState {
    active: bool,
    opacity: f32,
    /// `ScreenShaderData._globalOpacity` (`Filter.Update`, `Filter.cs:20-24`):
    /// latched from `Opacity` BEFORE the 1/s fade step (`FilterManager.cs:105`
    /// ahead of `:111-116`) and on `Filter.Activate` (`Filter.cs:37-42`) — the
    /// rendered/`IsVisible` fade, one frame behind the live `Opacity`.
    global_opacity: f32,
    anchor: [f32; 2],
}

/// One `_activeFilters` row node's `Filter.Update` + `FilterManager.Update`
/// step (`FilterManager.cs:103-116`): inside the priority/count window the
/// row latches `_globalOpacity` (`Filter.cs:20-24`, `FilterManager.cs:105`)
/// and ramps its 1/s `Opacity`; outside the window `value.Update` is skipped
/// and `Active & flag` is false, so `Opacity` drains with the latched global
/// opacity frozen.
fn step_row(row: &mut RowState, dt: f32, in_window: bool) {
    if !in_window {
        row.opacity = (row.opacity - dt).max(0.0);
        return;
    }
    // `Filter.Update` (`Filter.cs:20-24`) latches
    // `UseGlobalOpacity(Opacity)` BEFORE `FilterManager.Update`
    // steps `Opacity` (`FilterManager.cs:105,111-116`); the rendered
    // row fade therefore trails the 1/s ramp by one frame.
    row.global_opacity = row.opacity;
    if row.active {
        row.opacity = (row.opacity + dt).min(1.0);
    } else {
        row.opacity = (row.opacity - dt).max(0.0);
    }
}

/// One node of the port's `FilterManager._activeFilters` list
/// (`FilterManager.cs:13,44-81`): an ordinary `Filters.Scene` entry or a
/// per-row tower/mini-tower/`FilterMoonLord` entry (those rows keep their own
/// state rather than sharing the coarse [`FilterId::Tower`]/[`FilterId::MiniTower`]/
/// [`FilterId::MoonLord`] board slots, which only feed the `can_capture` proxy).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ActiveEntry {
    Filter(FilterId),
    TowerRow(usize),
    MiniTowerRow(usize),
    MoonLordRow(usize),
}

impl ActiveEntry {
    /// `GameEffect.Priority` (`GameEffect.cs:15`) of the entry.
    fn priority(self) -> EffectPriority {
        match self {
            ActiveEntry::Filter(id) => id.priority(),
            // `ScreenEffectInitializer.cs:14-17`: each FilterTower row is High.
            ActiveEntry::TowerRow(_) => EffectPriority::High,
            // `:18-21`: each FilterMiniTower row is Medium.
            ActiveEntry::MiniTowerRow(_) => EffectPriority::Medium,
            // `:22,24`: `MoonLord` is VeryHigh, `MonolithMoonLord` Medium.
            ActiveEntry::MoonLordRow(i) => {
                if i == MOON_LORD_ROW_MONOLITH {
                    EffectPriority::Medium
                } else {
                    EffectPriority::VeryHigh
                }
            }
        }
    }
}

/// `FilterManager.OnActivate`'s insertion (`FilterManager.cs:66-80`): insert
/// the new entry after the FIRST node whose priority is `>=` its own
/// (`effect.Priority <= value.Priority`), else append. An equal-priority
/// entry therefore lands after the first equal node, not at the tail of its
/// tie group.
fn insert_active(list: &mut Vec<ActiveEntry>, entry: ActiveEntry) {
    for i in 0..list.len() {
        if entry.priority() <= list[i].priority() {
            list.insert(i + 1, entry);
            return;
        }
    }
    list.push(entry);
}

/// `SceneState.ManageSpecialBiomeVisuals`'s `Filters.Scene` row half
/// (`SceneState.cs:370-389`) plus the `skipTransitions` tail (`:401-411`) for
/// one per-row filter: flip `Active` on an edge, insert per [`insert_active`]
/// on activation, snap the fade when `skip_transitions`, and refresh the
/// row's `UseTargetPosition` anchor on every active frame
/// (`SceneState.cs:105-108,387`).
fn manage_row(
    list: &mut Vec<ActiveEntry>,
    entry: ActiveEntry,
    row: &mut RowState,
    in_zone: bool,
    skip_transitions: bool,
    anchor: [f32; 2],
) {
    if in_zone != row.active {
        if in_zone {
            // `FilterManager.OnActivate` (`FilterManager.cs:44-57`): a
            // re-activation while the row still fades removes the old list
            // node first (its opacity is not reset while it is still listed).
            list.retain(|&e| e != entry);
            insert_active(list, entry);
            // `Filter.Activate` (`Filter.cs:37-42`): `UseGlobalOpacity(Opacity)`
            // BEFORE the `skipTransitions` snap below; a fresh activation
            // latches 0, a re-activation latches the preserved Opacity.
            row.global_opacity = row.opacity;
        }
        row.active = in_zone;
    }
    if skip_transitions {
        row.opacity = if in_zone { 1.0 } else { 0.0 };
    }
    if in_zone {
        // `Filter.Activate(position)` and the active-frame
        // `UseTargetPosition(activationSource)` (`Filter.cs:37-42`,
        // `SceneState.cs:387`).
        row.anchor = anchor;
    }
}

/// The `ApplyVisuals` driver: filter board + storm shader state + the visible
/// filters' uniforms. Lives on `App`; `world_sim::scene_scan::update_scene`
/// calls [`FilterDriver::apply_visuals`] once per drawn frame, and the post
/// branch consumes [`FilterDriver::chain`].
pub(crate) struct FilterDriver {
    /// The `Filters.Scene`/`Overlays.Scene` M1 entries (actives + fades).
    pub(crate) board: FilterBoard,
    /// `SandstormShaderData` state (direction + scrolling texture position).
    sandstorm_fx: tr_core::scene::StormShader,
    /// `BlizzardShaderData` state (smoothed wind + scroll).
    blizzard_fx: tr_core::scene::StormShader,
    /// `Main.UseStormEffects`: the graphics toggle the Sandstorm/Blizzard
    /// gates read (`SceneState.cs:117,120-121`). Retail default is **true** —
    /// the field initializer (`Main.cs:437`; there is no static constructor).
    /// Fed from `Settings` each frame by
    /// [`FilterDriver::sync_settings`]; `TR_STORM` pins it.
    pub(crate) use_storm_effects: bool,
    /// `Main.WaveQuality` (default 3, `Main.cs:435`): `> 0` activates
    /// WaterDistortion (`SceneState.cs:129`). Fed from `Settings`;
    /// `TR_WAVES=<0..3>` pins it.
    pub(crate) wave_quality: i32,
    /// `Main.UseHeatDistortion` (default true, `Main.cs:439`). Fed from
    /// `Settings`; `TR_HEAT=0|1` pins it.
    pub(crate) use_heat_distortion: bool,
    /// The `TR_*` overrides, re-applied over every settings sync.
    pins: EnvPins,
    /// `WaterShaderData` state: the progress clock + last `UseIntensity`.
    water_fx: WaterShader,
    /// `Filters.Scene["HeatDistortion"].GetShader().Intensity` — the
    /// initializer's `UseIntensity(4f)` (`ScreenEffectInitializer.cs:40`)
    /// until `ApplyVisuals` sets it, then it persists while inactive.
    heat_intensity: f32,
    /// The last visible tint filter's uniform this frame (`None` = no tint
    /// runs). Vanilla stacks every visible filter (`FilterManager.EndCapture`,
    /// `FilterManager.cs:154-195`); [`FilterDriver::tint`] carries the full
    /// chain and this stays the last applied one.
    pub(crate) output: Option<FilterParams>,
    /// The `Filters.Scene` list in C# `_activeFilters` order
    /// (`FilterManager.cs:44-81`): the priority + insert-after-first-equal
    /// order `EndCapture` applies the filters in (c0090/c0087).
    active_order: Vec<ActiveEntry>,
    /// Scratch buffer for [`FilterDriver::update_window`]: taken out, cleared,
    /// refilled and put back by `update_filters_head` (no per-frame `Vec<bool>`
    /// allocation; `FilterManager.Update` walks `_activeFilters` in place,
    /// `FilterManager.cs:90-127`).
    window_buf: Vec<bool>,
    /// Scratch buffer for [`FilterDriver::apply_visuals_tail`]'s visible tint
    /// ids (reused across frames instead of a fresh `collect`).
    tint_ids_buf: Vec<FilterId>,
    /// The four celestial-pillar rows' own `Active`/opacity/anchor state
    /// (`Filter.cs:8,44-47`, `FilterManager.cs:109-116`).
    tower_rows: [RowState; 4],
    /// The four monolith mini-tower rows' own state (`SceneState.cs:111-114`).
    minitower_rows: [RowState; 4],
    /// The two `FilterMoonLord` rows' own state (`SceneState.cs:109,115`):
    /// [`MOON_LORD_ROW_BOSS`] (`MoonLord`, VeryHigh) and
    /// [`MOON_LORD_ROW_MONOLITH`] (`MonolithMoonLord`, Medium).
    moon_lord_rows: [RowState; 2],
    /// Every visible tint filter's uniform this frame (`FilterId::FILTERS`),
    /// in `active_order` order: one pass each, never collapsed to a winner.
    tint: Vec<(FilterId, FilterParams)>,
    /// Per-row tower uniforms while each row's `IsVisible` holds (`Filter.cs:63-70`).
    tower_row_params: [Option<FilterParams>; 4],
    /// Per-row monolith mini-tower uniforms while each row's `IsVisible` holds.
    minitower_row_params: [Option<FilterParams>; 4],
    /// Per-row `FilterMoonLord` uniforms while each row's `IsVisible` holds.
    moon_lord_row_params: [Option<FilterParams>; 2],
    /// HeatDistortion's uniform while its filter is visible.
    pub(crate) heat: Option<FilterParams>,
    /// WaterDistortion's uniform while its filter is visible.
    pub(crate) water: Option<FilterParams>,
    /// `Main.tileColor` (`ApplyColorOfTheSkiesToTiles`, `Main.cs:64891-64899`)
    /// — the frame's tile tint, cached for consumers outside the world update
    /// (the keyboard's text lerp, `UIVirtualKeyboard.cs:875-878`).
    pub(crate) tile_color: [f32; 3],
    /// `Filters.Scene["MoonLordShake"].GetShader().Intensity` — the
    /// `UseIntensity` the ritual tick feeds (`Main.cs:66818`, S1-G-6); it
    /// persists while the filter is inactive, like the C# shader state.
    pub(crate) moon_lord_shake_intensity: Option<f32>,
    /// The activation gate: `NPC.MoonLordCountdown > 0` (`Main.cs:66810`).
    pub(crate) moon_lord_shake_wanted: bool,
    /// MoonLordShake's uniform while its filter is visible.
    pub(crate) moon_lord_shake: Option<FilterParams>,
    /// `Overlays.Scene["Sandstorm"]`'s uniform while its overlay is visible:
    /// the storm's background side renders inside the scene
    /// (`SceneState.cs:181`), never in the `EndCapture` pick
    /// (`FilterManager.cs:154-180`).
    pub(crate) sandstorm_overlay: Option<FilterParams>,
    /// `Overlays.Scene["Blizzard"]`'s uniform while its overlay is visible
    /// (`SceneState.cs:227`).
    pub(crate) blizzard_overlay: Option<FilterParams>,
    /// `OverlayManager._activeOverlays[High]` (`OverlayManager.cs:12,47`):
    /// the storm overlays in activation order (`OnActivate` `AddLast`), the
    /// order `OverlayManager.Draw` (`:90-112`) draws them in (c1049).
    overlay_order: Vec<FilterId>,
    /// The last storm `(UseIntensity, UseOpacity, overlay UseOpacity)` the
    /// sandstorm writes produced while `Filters.Scene["Sandstorm"].IsActive()`
    /// held (`SceneState.cs:177-182`): those writes sit inside the `IsActive`
    /// block, so after the deactivate edge vanilla keeps the values frozen
    /// while only the 1 s board fade drains (`FilterManager.cs:109-116`).
    sandstorm_freeze: Option<(f32, f32, f32)>,
    /// The last storm `(UseIntensity, foreground UseOpacity, background
    /// UseOpacity)` the Blizzard writes produced while the
    /// `ZoneRain && ZoneSnow` `flag` held (`SceneState.cs:102,212-227`): the
    /// writes sit inside `if (flag)`, so after the zone clears vanilla keeps
    /// the values frozen while only the 1 s board fade drains
    /// (`FilterManager.cs:109-116`; c0092).
    blizzard_freeze: Option<(f32, f32, f32)>,
    /// The last active-frame Graveyard shader triple
    /// `(UseProgress, UseTargetPosition, UseIntensity)` (`SceneState.cs:132-139`):
    /// those writes sit inside `if (Filters.Scene["Graveyard"].IsActive())`,
    /// so after the deactivate edge the shader keeps its last values while
    /// only the 1 s board fade drains (`Filter.cs:44-47`,
    /// `FilterManager.cs:109-116`; c1085-c1089).
    graveyard_freeze: Option<(f32, [f32; 2], f32)>,
    /// The last active-frame Noir shader triple
    /// `(UseTargetPosition, UseIntensity, UseImageOffset)`
    /// (`SceneState.cs:140-156`): active-gated like Graveyard, frozen through
    /// the fade-out.
    noir_freeze: Option<([f32; 2], f32, [f32; 2])>,
    /// The last visible celestial-pillar row uniform this frame (the topmost
    /// in `active_order`); the passes come from [`FilterDriver::chain`].
    pub(crate) tower: Option<FilterParams>,
    /// The last visible monolith mini-tower row uniform this frame
    /// (`SceneState.cs:111-114`).
    pub(crate) minitower: Option<FilterParams>,
    /// The last visible `MoonLord`/`MonolithMoonLord` row uniform this frame
    /// (the topmost in `active_order`; `SceneState.cs:109,115`).
    pub(crate) moon_lord: Option<FilterParams>,
    /// W4-c40: the `SceneState.cs:121` condition
    /// (`Main.UseStormEffects && Sandstorm.ShowSandstormVisuals()`) — the
    /// SAME boolean the Sandstorm filter manage reads; the SkyManager half
    /// of `ManageSpecialBiomeVisuals` (`SceneState.cs:359-369`) flips
    /// `App::sandstorm_sky` on its edge in `update_scene`.
    pub(crate) sandstorm_visuals_on: bool,
    /// `MoonLordScreenShaderData.LatestFilterStrength`
    /// (`MoonLordScreenShaderData.cs:10`, field initializer = 1f — the file
    /// has no static constructor): the value `Main.GetMoonLordColoring`
    /// (`Main.cs:26919-26928`) lerps the Moon Lord's parts toward
    /// `(183, 255, 255)` with. Refreshed by the shake's `Apply` each frame
    /// it runs (W4-d70).
    pub(crate) latest_filter_strength: f32,
    /// `Filters.Scene["CrystalDestructionColor"].GetShader()`'s last
    /// `UseIntensity` write (`Projectile.cs:36966,36992`); `None` = the
    /// initializer's `1f` (`ScreenEffectInitializer.cs:42`).
    crystal_destruction_color_intensity: Option<f32>,
    /// `Filters.Scene["CrystalDestructionVortex"].GetShader()`'s last
    /// `(UseIntensity, UseProgress, UseTargetPosition)` write
    /// (`Projectile.cs:36967-36968,36993-36994,37007`).
    crystal_destruction_vortex: Option<(f32, f32, [f32; 2])>,
    /// `Filters.Scene["CrystalWin"].GetShader()`'s last
    /// `(UseProgress, UseTargetPosition)` write (`Main.cs:24512-24514`).
    crystal_win: Option<(f32, [f32; 2])>,
}

impl FilterDriver {
    /// A fresh driver: the gates start at the `Settings` defaults (the
    /// `Main.cs:435,437,439` values) under the process's `TR_*` pins.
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
            active_order: Vec::new(),
            window_buf: Vec::new(),
            tint_ids_buf: Vec::new(),
            tower_rows: [RowState::default(); 4],
            minitower_rows: [RowState::default(); 4],
            moon_lord_rows: [RowState::default(); 2],
            tint: Vec::new(),
            tower_row_params: [None; 4],
            minitower_row_params: [None; 4],
            moon_lord_row_params: [None; 2],
            heat: None,
            moon_lord_shake_intensity: None,
            moon_lord_shake_wanted: false,
            moon_lord_shake: None,
            sandstorm_overlay: None,
            blizzard_overlay: None,
            overlay_order: Vec::new(),
            sandstorm_freeze: None,
            blizzard_freeze: None,
            graveyard_freeze: None,
            noir_freeze: None,
            tower: None,
            minitower: None,
            moon_lord: None,
            sandstorm_visuals_on: false,
            // `MoonLordScreenShaderData.cs:10`: the field initializer starts
            // `LatestFilterStrength` at 1.
            latest_filter_strength: 1.0,
            water: None,
            crystal_destruction_color_intensity: None,
            crystal_destruction_vortex: None,
            crystal_win: None,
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

    /// `SceneState.ManageSpecialBiomeVisuals`'s `Filters.Scene` half: flips the
    /// board slot and keeps [`FilterDriver::active_order`] in the C#
    /// `FilterManager._activeFilters` list order (`FilterManager.cs:44-81`).
    /// Overlays (`Overlays.Scene`) live in a separate manager and stay out of
    /// the list; the tower/mini-tower rows keep their own per-row state.
    fn manage(&mut self, id: FilterId, in_zone: bool, skip_transitions: bool) {
        if !id.is_overlay() && !matches!(id, FilterId::Tower | FilterId::MiniTower) {
            let was_active = self.board.is_active(id);
            if in_zone && !was_active {
                // `FilterManager.OnActivate` (`FilterManager.cs:44-81`): a
                // still-listed fading filter is removed first, then inserted
                // with the insert-after-first-equal rule.
                let entry = ActiveEntry::Filter(id);
                self.active_order.retain(|&e| e != entry);
                insert_active(&mut self.active_order, entry);
            }
        }
        self.board.manage(id, in_zone, skip_transitions);
    }

    /// A09-0327 / `Main.cs:63713-63725` (`Main.Draw`'s `gameMenu` block): while
    /// the front end draws a generating Don't Starve world (`dontStarveWorld &&
    /// WorldGen.generatingWorld`) the `Sepia` filter is activated directly
    /// from Draw (`Filters.Scene.Activate("Sepia", default)`) and deactivated
    /// once generation ends. The menu never runs `SceneState.ApplyVisuals`,
    /// so this manages the row and its uniform from the menu's own clock/view
    /// inputs. The WGSL Sepia pass (`post.wgsl::pass_sepia`) reads only
    /// color/intensity/progress/opacity, so the shared base fields stay at
    /// the `ScreenShaderData` defaults (`FilterParams::NEUTRAL`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn manage_menu_sepia(
        &mut self,
        wanted: bool,
        view_center_tile_y: f32,
        world_surface: f32,
        cloud_alpha: f32,
        day_time: bool,
        world_time: f64,
        moon_phase: i32,
        blood_moon: bool,
        star_game: bool,
        stars_hit: i32,
    ) {
        // The direct Draw call is a plain `Activate`/`Deactivate` edge: no
        // `skipTransitions` snap (`Filter.cs:37-47`, `FilterManager.cs:44-81`).
        self.manage(FilterId::Sepia, wanted, false);
        self.tint.retain(|&(id, _)| id != FilterId::Sepia);
        // While the row sits in `_activeFilters` (active or fading out) its
        // shader keeps updating (`FilterManager.Update` → `Filter.Update`,
        // `FilterManager.cs:105`), so rebuild the values through the fade.
        if self.board.is_active(FilterId::Sepia) || self.board.opacity(FilterId::Sepia) > 0.0 {
            let (color, intensity, progress) = tr_core::scene::sepia_shader_params(
                view_center_tile_y,
                world_surface,
                cloud_alpha,
                day_time,
                world_time,
                moon_phase,
                blood_moon,
                star_game,
                stars_hit,
            );
            let mut params = FilterParams::NEUTRAL;
            params.pass_index = tr_render::PassId::SEPIA.0;
            params.opacity = self.board.opacity(FilterId::Sepia);
            params.color = [color[0], color[1], color[2], 0.0];
            params.intensity = intensity;
            params.progress = progress;
            self.tint.push((FilterId::Sepia, params));
        }
    }

    /// `Overlays.Scene` half of `ManageSpecialBiomeVisuals`
    /// (`SceneState.cs:390-400`) plus `OverlayManager.OnActivate`'s
    /// `AddLast` (`OverlayManager.cs:24-49`): records the per-priority
    /// activation order `OverlayManager.Draw` walks (`:90-112`), removing an
    /// overlay once its FadeOut reaches Inactive (`:74-82`; c1049).
    fn manage_overlay(&mut self, id: FilterId, in_zone: bool, skip_transitions: bool) {
        let was_active = self.board.is_active(id);
        self.board.manage(id, in_zone, skip_transitions);
        if !self.board.is_active(id) {
            self.overlay_order.retain(|&x| x != id);
        } else if !was_active {
            // A07-0144 / `OverlayManager.OnActivate` (`OverlayManager.cs:40-47`):
            // every overlay already in the same-priority list switches to
            // FadeOut before the new one is appended (`AddLast`).
            for &other in &self.overlay_order {
                if other != id {
                    self.board.deactivate(other);
                }
            }
            self.overlay_order.retain(|&x| x != id);
            self.overlay_order.push(id);
        }
    }

    /// C# `_activeFilterCount` (`FilterManager.cs:19,52-65,119-122`): the
    /// nodes of `_activeFilters` (the port's [`FilterDriver::active_order`])
    /// whose priority passes `_priorityThreshold`. With the default
    /// `VeryLow` threshold (`:17,38`) every listed node counts.
    fn filter_active_count(&self) -> usize {
        self.active_order
            .iter()
            .filter(|e| e.priority() >= PRIORITY_THRESHOLD)
            .count()
    }

    /// `FilterManager.Update`/`EndCapture`'s priority/count window
    /// (`FilterManager.cs:100-108,161-164`): the node at 0-based list
    /// position `pos` is live when `num > _activeFilterCount - _filterLimit`
    /// (`num` = counted nodes in the list prefix up to `pos`, 1-based), i.e.
    /// `num + FILTER_LIMIT > activeCount`. A position outside the list is not
    /// gated (`true`).
    fn in_window(&self, pos: usize) -> bool {
        let Some(entry) = self.active_order.get(pos) else {
            return true;
        };
        if entry.priority() < PRIORITY_THRESHOLD {
            return false;
        }
        let num = self.active_order[..=pos]
            .iter()
            .filter(|e| e.priority() >= PRIORITY_THRESHOLD)
            .count();
        num + FILTER_LIMIT > self.filter_active_count()
    }

    /// Whether the `Filters.Scene` entry `id` sits in `_activeFilters` and
    /// passes the count window this frame — the `value.Update(gameTime)` /
    /// `EndCapture` eligibility (`FilterManager.cs:103-107,161-164`).
    fn filter_in_window(&self, id: FilterId) -> bool {
        if !self.board.in_list(id) {
            return false;
        }
        match self
            .active_order
            .iter()
            .position(|&e| e == ActiveEntry::Filter(id))
        {
            Some(pos) => self.in_window(pos),
            None => true,
        }
    }

    /// Simulates the `FilterManager.Update` walk (`FilterManager.cs:90-127`):
    /// returns for every `active_order` entry whether it passes the
    /// `num > _activeFilterCount - _filterLimit` window at the moment the walk
    /// reaches it. In C# `_activeFilterCount` drops inline when a drained node
    /// leaves the list (`:117-124`), so a removal early in the walk widens the
    /// window for the nodes after it in the same frame (A07-0145). `dt`
    /// estimates each removal from the pre-update `Active`/`Opacity` state:
    /// `!Active && max(Opacity - dt, 0) == 0`.
    fn update_window(&mut self, dt: f32) -> Vec<bool> {
        let mut active_count = self.filter_active_count() as isize;
        let mut num = 0isize;
        let mut flags = std::mem::take(&mut self.window_buf);
        flags.clear();
        if flags.capacity() < self.active_order.len() {
            flags.reserve(self.active_order.len());
        }
        for &entry in &self.active_order {
            let counted = entry.priority() >= PRIORITY_THRESHOLD;
            let mut flag = false;
            if counted {
                num += 1;
                flag = num + FILTER_LIMIT as isize > active_count;
            }
            flags.push(flag);
            let (active, opacity) = match entry {
                ActiveEntry::Filter(id) => {
                    (self.board.is_active(id), self.board.state_opacity(id))
                }
                ActiveEntry::TowerRow(i) => {
                    (self.tower_rows[i].active, self.tower_rows[i].opacity)
                }
                ActiveEntry::MiniTowerRow(i) => {
                    (self.minitower_rows[i].active, self.minitower_rows[i].opacity)
                }
                ActiveEntry::MoonLordRow(i) => {
                    (self.moon_lord_rows[i].active, self.moon_lord_rows[i].opacity)
                }
            };
            // `FilterManager.cs:117-124`: `!value.Active && value.Opacity == 0f`
            // after the 1/s step; only counted nodes lower the counter (`:119-122`).
            if counted && !active && opacity - dt <= 0.0 {
                active_count -= 1;
            }
        }
        flags
    }

    /// The `FilterManager.Update` window flag of `entry` from this frame's
    /// [`FilterDriver::update_window`] walk (`true` when not listed).
    fn entry_in_window(&self, window: &[bool], entry: ActiveEntry) -> bool {
        match self.active_order.iter().position(|&e| e == entry) {
            Some(pos) => window.get(pos).copied().unwrap_or(true),
            None => true,
        }
    }

    /// Whether the `Filters.Scene` entry `id` sits in `_activeFilters` and is
    /// inside this frame's update window (`Filter.Update`, `FilterManager.cs:103-107`).
    fn filter_update_flag(&self, window: &[bool], id: FilterId) -> bool {
        self.board.in_list(id) && self.entry_in_window(window, ActiveEntry::Filter(id))
    }

    /// [`FilterDriver::in_window`] for a per-row `_activeFilters` node.
    fn row_in_window(&self, entry: ActiveEntry) -> bool {
        match self.active_order.iter().position(|&e| e == entry) {
            Some(pos) => self.in_window(pos),
            None => true,
        }
    }

    /// Pushes this frame's count-window state onto the board before
    /// [`FilterBoard::update`] (`FilterManager.cs:100-116`): a listed
    /// `Filters.Scene` entry outside the last `FILTER_LIMIT` counted nodes is
    /// marked `out_of_window` so its slot skips `Filter.Update` and drains
    /// instead of ramping. The board's own `order` omits the per-row
    /// tower/monolith nodes, so the window is computed over the unified
    /// [`FilterDriver::active_order`] here.
    fn sync_window(&mut self, window: &[bool]) {
        for id in FilterId::ALL {
            self.board.set_out_of_window(id, false);
        }
        for (entry, &flag) in self.active_order.iter().zip(window) {
            if let ActiveEntry::Filter(id) = *entry {
                self.board.set_out_of_window(id, !flag);
            }
        }
    }

    /// The per-row half of `FilterManager.Update` (`FilterManager.cs:90-127`):
    /// each pillar/monolith/`FilterMoonLord` row drains or fills its own 1/s
    /// `Opacity`, and a list entry drops once `!Active && Opacity == 0`
    /// (`:117-124`).
    fn step_rows_and_prune(&mut self, dt: f32, window: &[bool]) {
        // `Main.ClearVisualPostProcessEffects` deactivates the board slots
        // directly (`saveglue.rs`); mirror that onto the per-row `Active` flags
        // so the rows fade out like `Filter.Deactivate` (`Filter.cs:44-47`)
        // instead of staying on.
        if !self.board.is_active(FilterId::Tower) {
            for row in &mut self.tower_rows {
                row.active = false;
            }
        }
        if !self.board.is_active(FilterId::MiniTower) {
            for row in &mut self.minitower_rows {
                row.active = false;
            }
        }
        // The coarse `FilterId::MoonLord` board slot is the proxy for both
        // `FilterMoonLord` rows; `ClearVisualPostProcessEffects`'s sweep
        // (`saveglue.rs`) deactivates it, so mirror that onto the rows.
        if !self.board.is_active(FilterId::MoonLord) {
            for row in &mut self.moon_lord_rows {
                row.active = false;
            }
        }
        // `FilterManager.Update`'s priority/count window
        // (`FilterManager.cs:100-116`): only nodes inside the last
        // `FILTER_LIMIT` counted ones get `Filter.Update` (global-opacity
        // latch) and the `Active & flag` fade-in; rows outside the window
        // (`flag` false) drain even while `Active`.
        let tower_in_window: [bool; 4] =
            std::array::from_fn(|i| self.entry_in_window(window, ActiveEntry::TowerRow(i)));
        let minitower_in_window: [bool; 4] =
            std::array::from_fn(|i| self.entry_in_window(window, ActiveEntry::MiniTowerRow(i)));
        let moon_lord_in_window: [bool; 2] =
            std::array::from_fn(|i| self.entry_in_window(window, ActiveEntry::MoonLordRow(i)));
        for i in 0..4 {
            step_row(&mut self.tower_rows[i], dt, tower_in_window[i]);
            step_row(&mut self.minitower_rows[i], dt, minitower_in_window[i]);
        }
        for i in 0..2 {
            step_row(&mut self.moon_lord_rows[i], dt, moon_lord_in_window[i]);
        }
        let board = &self.board;
        let tower_rows = &self.tower_rows;
        let minitower_rows = &self.minitower_rows;
        let moon_lord_rows = &self.moon_lord_rows;
        self.active_order.retain(|entry| match *entry {
            // `FilterManager.Update` removes a node once `!Active &&
            // Opacity == 0` (`FilterManager.cs:117-124`) — the live fade
            // state, not the one-frame-late latched global opacity.
            ActiveEntry::Filter(id) => board.is_active(id) || board.state_opacity(id) > 0.0,
            ActiveEntry::TowerRow(i) => tower_rows[i].active || tower_rows[i].opacity > 0.0,
            ActiveEntry::MiniTowerRow(i) => {
                minitower_rows[i].active || minitower_rows[i].opacity > 0.0
            }
            ActiveEntry::MoonLordRow(i) => {
                moon_lord_rows[i].active || moon_lord_rows[i].opacity > 0.0
            }
        });
    }

    /// The pass chain for this frame, in vanilla stack order
    /// (`FilterManager.EndCapture`, `FilterManager.cs:154-195`): every visible
    /// filter applies in `_activeFilters` list order (the `OnActivate`
    /// priority + insert-after-first-equal order, `:44-81`). The
    /// `Overlays.Scene` storm twins draw inside the scene first
    /// (`SceneState.cs:181,227`), before the `EndCapture` stack. Empty =
    /// no filter (the caller runs the passthrough). `water_in_view` = the
    /// liquid pass drew at least one rect; without water the distortion is
    /// the identity by construction, so its pass (and the mask target) is
    /// skipped.
    pub(crate) fn chain(&self, water_in_view: bool) -> Vec<FilterPass> {
        let mut passes = Vec::new();
        self.chain_into(water_in_view, &mut passes);
        passes
    }

    /// [`FilterDriver::chain`] into a caller-owned buffer: clears `passes` and
    /// rebuilds this frame's chain with no per-call allocation (the pass walk
    /// mirrors `FilterManager.EndCapture`, `FilterManager.cs:154-195`, which
    /// iterates `_activeFilters` directly). Callers that keep a scratch `Vec`
    /// across frames get an allocation-free chain; `chain` keeps the returning
    /// wrapper for the existing call sites.
    pub(crate) fn chain_into(&self, water_in_view: bool, passes: &mut Vec<FilterPass>) {
        passes.clear();
        // The `Overlays.Scene` storm twins: vanilla draws them inside the
        // scene (`SceneState.cs:181,227`), before `EndCapture` stacks the
        // `Filters.Scene` entries — in `OverlayManager.Draw` order
        // (`OverlayManager.cs:90-112`): the High-priority list's insertion
        // order (`OnActivate` `AddLast`, `:47`), so the later-activated
        // overlay draws last/on top (c1049).
        let mut emitted_sandstorm_overlay = false;
        let mut emitted_blizzard_overlay = false;
        for &id in &self.overlay_order {
            match id {
                FilterId::SandstormOverlay => {
                    emitted_sandstorm_overlay = true;
                    if let Some(p) = self.sandstorm_overlay {
                        passes.push(FilterPass {
                            params: p,
                            pass: PassId::SANDSTORM_BACKGROUND,
                        });
                    }
                }
                FilterId::BlizzardOverlay => {
                    emitted_blizzard_overlay = true;
                    if let Some(p) = self.blizzard_overlay {
                        passes.push(FilterPass {
                            params: p,
                            pass: PassId::BLIZZARD_BACKGROUND,
                        });
                    }
                }
                _ => {}
            }
        }
        // A driver whose overlay slot was filled directly (no
        // `manage_overlay` call) still gets its pass, in the fixed order.
        if !emitted_sandstorm_overlay {
            if let Some(p) = self.sandstorm_overlay {
                passes.push(FilterPass {
                    params: p,
                    pass: PassId::SANDSTORM_BACKGROUND,
                });
            }
        }
        if !emitted_blizzard_overlay {
            if let Some(p) = self.blizzard_overlay {
                passes.push(FilterPass {
                    params: p,
                    pass: PassId::BLIZZARD_BACKGROUND,
                });
            }
        }
        let mut emitted_heat = false;
        let mut emitted_water = false;
        let mut emitted_moon_lord = false;
        let mut emitted_shake = false;
        let mut emitted_tower = false;
        let mut emitted_minitower = false;
        for (pos, &entry) in self.active_order.iter().enumerate() {
            // `FilterManager.EndCapture` (`FilterManager.cs:161-164`): only
            // nodes inside the last `_filterLimit` counted nodes of
            // `_activeFilters` are applied (and only while `IsVisible`).
            let in_window = self.in_window(pos);
            match entry {
                ActiveEntry::Filter(id) => match id {
                    FilterId::HeatDistortion => {
                        emitted_heat = true;
                        if in_window && let Some(p) = self.heat {
                            passes.push(FilterPass {
                                params: p,
                                pass: PassId::HEAT_DISTORTION,
                            });
                        }
                    }
                    FilterId::WaterDistortion => {
                        emitted_water = true;
                        if in_window && water_in_view && let Some(p) = self.water {
                            passes.push(FilterPass {
                                params: p,
                                pass: PassId::WATER_DISTORTION,
                            });
                        }
                    }
                    FilterId::MoonLordShake => {
                        emitted_shake = true;
                        if in_window && let Some(p) = self.moon_lord_shake {
                            passes.push(FilterPass {
                                params: p,
                                pass: PassId::MOON_LORD_SHAKE,
                            });
                        }
                    }
                    FilterId::MoonLord => {
                        emitted_moon_lord = true;
                        if in_window && let Some(p) = self.moon_lord {
                            passes.push(FilterPass {
                                params: p,
                                pass: PassId(p.pass_index),
                            });
                        }
                    }
                    _ => {
                        if in_window
                            && let Some(&(_, p)) = self.tint.iter().find(|(t, _)| *t == id)
                        {
                            passes.push(FilterPass {
                                params: p,
                                pass: PassId(p.pass_index),
                            });
                        }
                    }
                },
                ActiveEntry::TowerRow(i) => {
                    emitted_tower = true;
                    if in_window && let Some(p) = self.tower_row_params[i] {
                        passes.push(FilterPass {
                            params: p,
                            pass: PassId::TOWER,
                        });
                    }
                }
                ActiveEntry::MiniTowerRow(i) => {
                    emitted_minitower = true;
                    if in_window && let Some(p) = self.minitower_row_params[i] {
                        passes.push(FilterPass {
                            params: p,
                            pass: PassId::MINI_TOWER,
                        });
                    }
                }
                ActiveEntry::MoonLordRow(i) => {
                    emitted_moon_lord = true;
                    if in_window && let Some(p) = self.moon_lord_row_params[i] {
                        passes.push(FilterPass {
                            params: p,
                            pass: PassId(p.pass_index),
                        });
                    }
                }
            }
        }
        // A caller/test that drove the board or the single-slot fields
        // directly (no `active_order` entry, e.g. `npcs.rs`'s shake test)
        // still gets its pass, in the old priority order. Fixed-size stack
        // buffer: the six leftover families, no per-call `Vec`.
        let mut leftovers: [Option<(EffectPriority, FilterPass)>; 6] = [None; 6];
        let mut leftover_n = 0usize;
        if !emitted_heat {
            if let Some(p) = self.heat {
                leftovers[leftover_n] = Some((
                    FilterId::HeatDistortion.priority(),
                    FilterPass {
                        params: p,
                        pass: PassId::HEAT_DISTORTION,
                    },
                ));
                leftover_n += 1;
            }
        }
        if !emitted_water && water_in_view {
            if let Some(p) = self.water {
                leftovers[leftover_n] = Some((
                    FilterId::WaterDistortion.priority(),
                    FilterPass {
                        params: p,
                        pass: PassId::WATER_DISTORTION,
                    },
                ));
                leftover_n += 1;
            }
        }
        if !emitted_moon_lord {
            if let Some(p) = self.moon_lord {
                leftovers[leftover_n] = Some((
                    FilterId::MoonLord.priority(),
                    FilterPass {
                        params: p,
                        pass: PassId(p.pass_index),
                    },
                ));
                leftover_n += 1;
            }
        }
        if !emitted_shake {
            if let Some(p) = self.moon_lord_shake {
                leftovers[leftover_n] = Some((
                    FilterId::MoonLordShake.priority(),
                    FilterPass {
                        params: p,
                        pass: PassId::MOON_LORD_SHAKE,
                    },
                ));
                leftover_n += 1;
            }
        }
        if !emitted_tower {
            if let Some(p) = self.tower {
                leftovers[leftover_n] = Some((
                    FilterId::Tower.priority(),
                    FilterPass {
                        params: p,
                        pass: PassId::TOWER,
                    },
                ));
                leftover_n += 1;
            }
        }
        if !emitted_minitower {
            if let Some(p) = self.minitower {
                leftovers[leftover_n] = Some((
                    FilterId::MiniTower.priority(),
                    FilterPass {
                        params: p,
                        pass: PassId::MINI_TOWER,
                    },
                ));
                leftover_n += 1;
            }
        }
        leftovers[..leftover_n].sort_by_key(|o| o.as_ref().map(|(priority, _)| *priority));
        for slot in &leftovers[..leftover_n] {
            if let Some((_, pass)) = *slot {
                passes.push(pass);
            }
        }
    }

    /// Whether the WaterDistortion filter is visible this frame (active or
    /// fading, not hidden) — the frame renders the water mask only then.
    pub(crate) fn water_wanted(&self) -> bool {
        self.water.is_some()
    }

    /// `Filters.Scene.Update(gameTime)` + `Overlays.Scene.Update(gameTime)`
    /// (`Main.cs:17316-17317`): the filter-list walk and shader clocks.
    /// `FilterManager.Update` calls `Filter.Update` (`FilterManager.cs:105`,
    /// `Filter.cs:20-24`) — which latches `UseGlobalOpacity(Opacity)` and runs
    /// `_shader.Update` — BEFORE it steps `Opacity` (`FilterManager.cs:111-116`)
    /// and removes a drained filter (`:117-124`), so the shader updates run for
    /// the list as it stood before the step (the removal frame included).
    /// `FilterManager.Update`'s priority/count window (`FilterManager.cs:100-116`):
    /// sync the board's out-of-window flags from the unified list, and only
    /// listed entries inside the window run `Filter.Update`'s shader update
    /// (`:105`: `WaterShaderData.Update` / the storm shaders). A07-0145: the
    /// window is walked with the live `_activeFilterCount` decrement on early
    /// removals (`FilterManager.cs:90-127`).
    ///
    /// A07-0039: this half runs in the DoUpdate head on every accepted
    /// non-capturing update — above the focus-pause return (`:17402-17413`),
    /// the `gameMenu` return (`:17441-17447`) and the world-stepper gate
    /// (`:17553`) — via `App::frame_head`. Only the `SceneState.Update` /
    /// `ApplyVisuals` manage half stays on the step-gated tail
    /// ([`FilterDriver::apply_visuals_tail`]).
    pub(crate) fn update_filters_head(
        &mut self,
        dt: f32,
        wind_speed_current: f32,
        update_visual_effects: bool,
    ) {
        let window = self.update_window(dt);
        self.sync_window(&window);
        let water_updating = self.filter_update_flag(&window, FilterId::WaterDistortion);
        let sandstorm_updating = self.filter_update_flag(&window, FilterId::Sandstorm);
        let blizzard_updating = self.filter_update_flag(&window, FilterId::Blizzard);
        self.board.update(dt);
        // The per-row pillar/monolith fades step in the same walk, and the
        // list drops inactive rows at opacity 0 (`FilterManager.cs:117-124`).
        self.step_rows_and_prune(dt, &window);
        // Return the reused window buffer to the driver for the next update.
        self.window_buf = window;
        // `WaterShaderData.Update` (`WaterShaderData.cs:112-129`) rides the
        // same list walk; its clock uses the previous frame's UseIntensity and
        // only advances while `!FocusHelper.PauseLiquidRenderer`
        // (`WaterShaderData.cs:119`, i.e. `FocusHelper.GameplayActive`).
        if water_updating && update_visual_effects {
            self.water_fx.update(dt);
        }
        // The storm shaders' `Update` runs every frame their filter sits in
        // the active list — `FilterManager.Update` → `Filter.Update` →
        // `_shader.Update` (`FilterManager.cs:105`, `Filter.cs:20-24`) —
        // including the frame the fade reaches 0 (the pre-step list snapshot);
        // `FocusHelper.UpdateVisualEffects` gates only the texture scroll
        // (`SandstormShaderData.cs:15-18`, `BlizzardShaderData.cs:27-30`).
        if sandstorm_updating {
            self.sandstorm_fx
                .update_sandstorm_at(wind_speed_current, dt, update_visual_effects);
        }
        if blizzard_updating {
            self.blizzard_fx
                .update_blizzard_at(wind_speed_current, dt, update_visual_effects);
        }
    }

    /// `SceneState.ApplyVisuals` (`SceneState.cs:64-253`), phase subset.
    /// Contract (plan `**Produces:**`): returns the last visible tint
    /// filter's parameters (`None` when no tint runs); the full stacked chain
    /// is [`FilterDriver::chain`]. The `pass_index` field carries the WGSL
    /// pass — the post branch forwards it to `apply_filter`.
    /// Fused single-call form (`Filters.Scene.Update` head + `ApplyVisuals`
    /// tail) for direct callers/tests; production runs the head in
    /// `App::frame_head` ([`FilterDriver::update_filters_head`]) and the tail
    /// at the step-gated `SceneState.Update` slot
    /// ([`FilterDriver::apply_visuals_tail`]).
    pub(crate) fn apply_visuals(
        &mut self,
        metrics: &SceneMetrics,
        state: &mut SceneState,
        inputs: &SceneVisualInputs<'_>,
    ) -> Option<FilterParams> {
        // `Main.Update` runs `Filters.Scene.Update(gameTime)` (`Main.cs:17316`)
        // before `SceneState.Update` (`:18096`): the fades step first, then the
        // conditions and parameters.
        self.update_filters_head(
            inputs.dt,
            inputs.wind_speed_current,
            inputs.update_visual_effects,
        );
        self.apply_visuals_tail(metrics, state, inputs)
    }

    /// The `SceneState.Update` → `ApplyVisuals` half only: manages the filter
    /// rows from the scanned metrics and rebuilds the visible uniforms. A07-0039:
    /// the `Filters.Scene.Update`/`Overlays.Scene.Update` stepping already ran
    /// in `App::frame_head` ([`FilterDriver::update_filters_head`]); this half
    /// does not advance any opacity or shader clock.
    pub(crate) fn apply_visuals_tail(
        &mut self,
        metrics: &SceneMetrics,
        state: &mut SceneState,
        inputs: &SceneVisualInputs<'_>,
    ) -> Option<FilterParams> {
        // `Main.tileColor` (`ApplyColorOfTheSkiesToTiles`, `Main.cs:64891-64899`)
        // is a Main static in the C#; cache it so consumers outside this pass
        // (the keyboard text lerp) see the same frame value.
        self.tile_color = inputs.tile_color;
        // S1-G-6: the MoonLordShake gate — `NPC.MoonLordCountdown > 0`
        // (`Main.cs:66810-66823`). `Main.Update` runs `UpdateWorld_Time` (the
        // direct `Filters.Scene.Activate/Deactivate("MoonLordShake")` calls)
        // BEFORE `SceneState.Update` -> `ApplyVisuals` manages the biome
        // filters (`Main.cs:18077,18096`), so on a same-frame activation the
        // shake's `_activeFilters` node is inserted first. Those direct calls
        // are the same active-edge flip the board's `manage` performs.
        // `Deactivate` only clears `Filter.Active` (`Filter.cs:44-47`): the
        // opacity then drains at 1/s (`FilterManager.cs:109-116`) and
        // `EndCapture` keeps applying every `IsVisible` filter (`:164`), so the
        // pass must survive the ~1 s fade-out — gate on `is_visible`, not
        // `is_active`.
        self.manage(
            FilterId::MoonLordShake,
            self.moon_lord_shake_wanted,
            inputs.skip_transitions,
        );

        // The `ManageSpecialBiomeVisuals` subset, in the source's call order
        // (the activation order is the same-priority tie-break). Aurora (`:95`)
        // is a `SkyManager` visual and has no activation reader; the
        // monolith/story rows Sepia/Noir/CRT/Test2 (`:125-128`) are managed
        // below off their scanned monolith metrics and worn-item shader flags.
        let (heat_underworld, heat_desert) = heat_zone_flags(
            metrics.tile_center.1,
            inputs.max_tiles_y,
            inputs.world_surface,
            metrics.zone_desert,
            metrics.zone_rain,
            metrics.zone_sandstorm,
        );
        // `SceneState.cs:105-108`: the four Celestial Pillar tints are separate
        // `Filters.Scene` rows (`Filters.Scene["Stardust"]`/`["Nebula"]`/
        // `["Vortex"]`/`["Solar"]`, each `FilterTower`, High), each with its
        // own `Active` flag and 1 s opacity fade (`Filter.cs:8,44-47`,
        // `FilterManager.cs:109-116`). `UseTargetPosition` is the pillar anchor
        // minus 10 (`SceneState.cs:105-108`); it persists through the fade-out
        // (`Filter.cs:37-47` never touches the shader).
        let mut tower_close = false;
        for i in 0..TOWER_ROWS.len() {
            let (npc_type, _, _) = TOWER_ROWS[i];
            let in_zone = metrics.within_range_of_npc(npc_type, NPCEVENT_ZONE_RADIUS);
            tower_close |= in_zone;
            let anchor = metrics
                .closest_npc_position
                .get(npc_type)
                .copied()
                .unwrap_or(metrics.center);
            manage_row(
                &mut self.active_order,
                ActiveEntry::TowerRow(i),
                &mut self.tower_rows[i],
                in_zone,
                inputs.skip_transitions,
                [anchor[0], anchor[1] - 10.0],
            );
        }
        // Coarse board slot: the "any pillar row in use" proxy for
        // `can_capture` (`draw.rs:6739-6741`); the passes come from the rows.
        self.board
            .manage(FilterId::Tower, tower_close, inputs.skip_transitions);
        // `SceneState.cs:109`: `ManageSpecialBiomeVisuals("MoonLord",
        // ClosestNPCPosition[398] != Vector2.Zero)` — the boss row
        // (`ScreenEffectInitializer.cs:22`, aimAtPlayer:false, VeryHigh), with
        // its own fade and `_activeFilters` entry (`Filter.cs:44-47`). The
        // `MonolithMoonLord` row (`:115`) is a separate Medium filter below
        // (c0088/c0094).
        let moon_lord_seen = metrics
            .closest_npc_position
            .get(398)
            .map_or(false, |&p| p != [0.0, 0.0]);
        manage_row(
            &mut self.active_order,
            ActiveEntry::MoonLordRow(MOON_LORD_ROW_BOSS),
            &mut self.moon_lord_rows[MOON_LORD_ROW_BOSS],
            moon_lord_seen,
            inputs.skip_transitions,
            [0.0, 0.0],
        );
        // `SceneState.cs:111-114`: the four monolith mini-tower tints
        // (`FilterMiniTower`, Medium), gated on `ActiveMonolithType` and
        // suppressed while a tower is close (`flag4`), OR the worn monolith
        // shader (`perspectivePlayer.*MonolithShader`), each its own
        // `Filters.Scene` row with its own fade.
        let mut minitower_on = false;
        for i in 0..MINITOWER_ROWS.len() {
            let player_shader = match i {
                0 => inputs.vortex_monolith_shader,
                1 => inputs.nebula_monolith_shader,
                2 => inputs.stardust_monolith_shader,
                _ => inputs.solar_monolith_shader,
            };
            let in_zone =
                (!tower_close && metrics.active_monolith_type == i as i32) || player_shader;
            minitower_on |= in_zone;
            manage_row(
                &mut self.active_order,
                ActiveEntry::MiniTowerRow(i),
                &mut self.minitower_rows[i],
                in_zone,
                inputs.skip_transitions,
                [0.0, 0.0],
            );
        }
        self.board
            .manage(FilterId::MiniTower, minitower_on, inputs.skip_transitions);
        // `SceneState.cs:115`: `ManageSpecialBiomeVisuals("MonolithMoonLord",
        // (!flag4 && ActiveMonolithType == 4) || perspectivePlayer.moonLordMonolithShader)`
        // — its own `Filters.Scene` row (`ScreenEffectInitializer.cs:24`,
        // aimAtPlayer:true, Medium), separate from the VeryHigh `MoonLord` row
        // (`:22`).
        let monolith_moon_lord = (!tower_close && metrics.active_monolith_type == 4)
            || inputs.moon_lord_monolith_shader;
        manage_row(
            &mut self.active_order,
            ActiveEntry::MoonLordRow(MOON_LORD_ROW_MONOLITH),
            &mut self.moon_lord_rows[MOON_LORD_ROW_MONOLITH],
            monolith_moon_lord,
            inputs.skip_transitions,
            [0.0, 0.0],
        );
        // Coarse board slot: both `FilterMoonLord` rows feed `can_capture`
        // (`draw.rs` `FilterId::ALL`) and `ClearVisualPostProcessEffects`'s
        // deactivation sweep (`saveglue.rs`); the passes come from the rows.
        self.board.manage(
            FilterId::MoonLord,
            moon_lord_seen || monolith_moon_lord,
            inputs.skip_transitions,
        );
        // `SceneState.cs:116`: `Main.bloodMoon || BloodMoonMonolith ||
        // perspectivePlayer.bloodMoonMonolithShader` (the player term is the
        // `ApplyShader` 4054 flag carried by the inputs).
        self.manage(
            FilterId::BloodMoon,
            state.blood_moon
                || metrics.blood_moon_monolith
                || inputs.blood_moon_monolith_shader,
            inputs.skip_transitions,
        );
        // `:96`: `Main.UseStormEffects & (ZoneRain && ZoneSnow)` — the Filter
        // and its overlay twin are one manage call in vanilla.
        let blizzard_zone = metrics.zone_rain && metrics.zone_snow;
        let blizzard_on = self.use_storm_effects && blizzard_zone;
        // `SceneState.cs:102,212-227`: the Blizzard `UseIntensity`/`UseOpacity`
        // writes sit inside `if (flag)` with `flag = ZoneRain && ZoneSnow` —
        // not on the filter's active state — so after the zone clears the
        // shader keeps the last flag-true values while the board fade drains
        // (`FilterManager.cs:109-116`, `Filter.cs:63-70`). Cache that triple;
        // when the flag is false the frozen values replay (c0092).
        if blizzard_zone {
            let weather = state.outside_weather_effect_intensity;
            let cloud_alpha = if inputs.remix { 0.4 } else { inputs.cloud_alpha };
            self.blizzard_freeze = Some(blizzard_foreground_params(
                cloud_alpha,
                weather,
                inputs.deerclops_smoothed,
            ));
        }
        self.manage(FilterId::Blizzard, blizzard_on, inputs.skip_transitions);
        self.manage_overlay(FilterId::BlizzardOverlay, blizzard_on, inputs.skip_transitions);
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
        self.manage(FilterId::Sandstorm, sandstorm_on, inputs.skip_transitions);
        self.manage_overlay(FilterId::SandstormOverlay, sandstorm_on, inputs.skip_transitions);
        // `:98-99`: `UseHeatDistortion & ((flag2 | flag3) || sunScorch > 0)`.
        self.manage(
            FilterId::HeatDistortion,
            heat_distortion_active(
                self.use_heat_distortion,
                heat_underworld,
                heat_desert,
                inputs.sun_scorch_counter,
            ),
            inputs.skip_transitions,
        );
        // `SceneState.cs:124`: `Main.GraveyardVisualIntensity > 0`.
        self.manage(
            FilterId::Graveyard,
            state.graveyard_visual_intensity > 0.0,
            inputs.skip_transitions,
        );
        // `SceneState.cs:125`: `Main.onlyDontStarveWorld ^ (dontStarveShader ||
        // RadioThingMonolith)` (XOR).
        self.manage(
            FilterId::Sepia,
            inputs.only_dont_starve_world
                ^ (inputs.dont_starve_shader || metrics.radio_thing_monolith),
            inputs.skip_transitions,
        );
        // `SceneState.cs:126`: `metrics.NoirMonolith || perspectivePlayer.noirShader`.
        self.manage(
            FilterId::Noir,
            metrics.noir_monolith || inputs.noir_shader,
            inputs.skip_transitions,
        );
        // `SceneState.cs:127`: `metrics.CRTMonolith || perspectivePlayer.CRTMonolithShader`.
        self.manage(
            FilterId::Crt,
            metrics.crt_monolith || inputs.crt_monolith_shader,
            inputs.skip_transitions,
        );
        // `SceneState.cs:128`: `metrics.RetroMonolith || perspectivePlayer.retroMonolithShader`.
        self.manage(
            FilterId::Test2,
            metrics.retro_monolith || inputs.retro_monolith_shader,
            inputs.skip_transitions,
        );
        // `SceneState.cs:129`: `Main.WaveQuality > 0`.
        self.manage(
            FilterId::WaterDistortion,
            water_distortion_active(self.wave_quality),
            inputs.skip_transitions,
        );
        // A07-0016: the DD2 crystal filters are driven outside
        // `ManageSpecialBiomeVisuals`: the 672 defeat-scene marker
        // (`Projectile.cs:36955-37022`) and the winning Eternia crystal's draw
        // (`Main.cs:24501-24515`). `DD2Event.UpdateTime` deactivates all three
        // while the event is not ongoing (`DD2Event.cs:197-202`).
        let dst = inputs.crystal_destruction.filter(|_| inputs.dd2_ongoing);
        let dst_wanted = dst.is_some_and(|c| c.state != 3);
        if let Some(c) = dst {
            match c.state {
                0 => {
                    // `:36965-36968`: intensity ramps to 1 over 120 ticks
                    // (`localAI[0] / 120`); vortex 2x, progress 0, target Center.
                    let num = (c.local_ai0 / 120.0).min(1.0);
                    self.crystal_destruction_color_intensity = Some(num);
                    self.crystal_destruction_vortex = Some((num * 2.0, 0.0, c.center));
                }
                1 => {
                    // `:36991-36994`: intensity pinned to 1 / 2.
                    self.crystal_destruction_color_intensity = Some(1.0);
                    self.crystal_destruction_vortex = Some((2.0, 0.0, c.center));
                }
                2 => {
                    // `:37004-37007`: vortex intensity 2, progress
                    // `(localAI[0] / 300) * 30`; the target persists.
                    let target = self
                        .crystal_destruction_vortex
                        .map_or(c.center, |(_, _, target)| target);
                    self.crystal_destruction_vortex =
                        Some((2.0, (c.local_ai0 / 300.0) * 30.0, target));
                }
                _ => {}
            }
        }
        self.manage(
            FilterId::CrystalDestructionColor,
            dst_wanted,
            inputs.skip_transitions,
        );
        self.manage(
            FilterId::CrystalDestructionVortex,
            dst_wanted,
            inputs.skip_transitions,
        );
        // `Main.cs:24501-24515` (NPC 548 draw, `ai[1] == 2`): CrystalWin
        // activates at the crystal's center; `UseProgress` is written on the
        // already-active frames and `UseTargetPosition` every frame.
        let crystal_win = inputs.crystal_win.filter(|_| inputs.dd2_ongoing);
        if let Some((progress, center)) = crystal_win {
            self.crystal_win = Some((progress, center));
        }
        self.manage(
            FilterId::CrystalWin,
            crystal_win.is_some(),
            inputs.skip_transitions,
        );
        self.moon_lord_shake = if self.board.is_visible(FilterId::MoonLordShake)
            && self.filter_in_window(FilterId::MoonLordShake)
        {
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
        // driver rebuilds each of them fresh every frame (each visible tint
        // in the list, the tower/monolith rows, the overlays below). The storm
        // `Use*` writes sit inside `Filters.Scene["Sandstorm"].IsActive()`
        // (`SceneState.cs:177-182`), so after the deactivate edge vanilla
        // stops updating them and only the 1 s board fade drains
        // (`FilterManager.cs:109-116`); the cached triple below replays the
        // last active-frame values through that window. The Blizzard writes
        // are gated on the rain+snow `flag` (`:212-227`), not on the filter,
        // so they keep tracking the live inputs while it fades.
        let weather = state.outside_weather_effect_intensity;
        if self.board.is_active(FilterId::Sandstorm) {
            self.sandstorm_freeze = Some(self.sandstorm_shader_values(weather, inputs));
        }
        // `SceneState.cs:132-139` / `:140-156`: the Graveyard and Noir shader
        // writes sit inside `if (Filters.Scene["<name>"].IsActive())`. After
        // the deactivate edge vanilla stops writing and the shader keeps the
        // last active-frame values while only the 1 s board fade drains
        // (`FilterManager.cs:109-116`, `Filter.cs:44-47`; c1085-c1089).
        // Cache the active-frame triples; `build_params` replays them while
        // the filter is merely fading.
        if self.board.is_active(FilterId::Graveyard) {
            self.graveyard_freeze = Some((
                graveyard_progress(state.graveyard_visual_intensity),
                [metrics.center[0], metrics.center[1]],
                1.2,
            ));
        }
        if self.board.is_active(FilterId::Noir) {
            self.noir_freeze = Some((
                [metrics.center[0], metrics.center[1]],
                noir_intensity(
                    inputs.tile_color,
                    inputs.world_surface as i32,
                    metrics.tile_center.1,
                    inputs.max_tiles_y - 200, // `Main.UnderworldLayer`, Main.cs:3000
                ),
                noir_image_offset(inputs.global_time),
            ));
        }
        // `FilterManager.EndCapture` (`FilterManager.cs:154-200`) applies EVERY
        // visible filter in `_activeFilters` order — the tint filters stack
        // (BloodMoon + Sandstorm, Graveyard + Sandstorm, ...), they do not
        // compete for one winner. Build one uniform per visible tint in
        // `active_order` (the C# list order); `output` stays the last applied
        // one (`Filter.IsVisible` folds the shader opacity in, `Filter.cs:63-70`).
        let mut tint_ids = std::mem::take(&mut self.tint_ids_buf);
        tint_ids.clear();
        for (pos, entry) in self.active_order.iter().enumerate() {
            if let ActiveEntry::Filter(id) = *entry {
                if FilterId::FILTERS.contains(&id) && self.in_window(pos) {
                    tint_ids.push(id);
                }
            }
        }
        self.tint.clear();
        for &id in &tint_ids {
            if self.combined_opacity(id, weather, inputs) > 0.0 {
                let params = self.build_params(id, metrics, state, inputs);
                self.tint.push((id, params));
            }
        }
        tint_ids.clear();
        self.tint_ids_buf = tint_ids;
        self.output = self.tint.last().map(|&(_, p)| p);
        // Per-row uniforms: `Filter.IsVisible` (`Filter.cs:63-70`) is
        // `CombinedOpacity > 0 && !IsHidden`; a row's `UseOpacity` is the
        // initializer constant and its `UseGlobalOpacity` is the row fade
        // (`FilterManager.cs:109-116`), so a row keeps rendering while its own
        // fade holds, independently of the live scan probe (c0091).
        self.tower_row_params = [None; 4];
        self.minitower_row_params = [None; 4];
        for i in 0..TOWER_ROWS.len() {
            let (_, _, use_opacity) = TOWER_ROWS[i];
            if self.row_in_window(ActiveEntry::TowerRow(i))
                && self.tower_rows[i].global_opacity * use_opacity > 0.0
            {
                let p = self.tower_row_params_at(i, inputs);
                self.tower_row_params[i] = Some(p);
            }
        }
        for i in 0..MINITOWER_ROWS.len() {
            let (_, use_opacity) = MINITOWER_ROWS[i];
            if self.row_in_window(ActiveEntry::MiniTowerRow(i))
                && self.minitower_rows[i].global_opacity * use_opacity > 0.0
            {
                let p = self.minitower_row_params_at(i, inputs);
                self.minitower_row_params[i] = Some(p);
            }
        }
        // The legacy single-slot fields carry the last visible row of each
        // family (the topmost in the C# list).
        self.tower = None;
        self.minitower = None;
        for (pos, &entry) in self.active_order.iter().enumerate() {
            if !self.in_window(pos) {
                continue;
            }
            match entry {
                ActiveEntry::TowerRow(i) => {
                    if self.tower_row_params[i].is_some() {
                        self.tower = self.tower_row_params[i];
                    }
                }
                ActiveEntry::MiniTowerRow(i) => {
                    if self.minitower_row_params[i].is_some() {
                        self.minitower = self.minitower_row_params[i];
                    }
                }
                _ => {}
            }
        }
        let sandstorm_overlay_visible =
            self.combined_opacity(FilterId::SandstormOverlay, weather, inputs) > 0.0;
        let blizzard_overlay_visible =
            self.combined_opacity(FilterId::BlizzardOverlay, weather, inputs) > 0.0;
        // The two `FilterMoonLord` rows (`SceneState.cs:109,115`) keep their
        // own fades; `Filter.IsVisible` folds in the shader's `UseOpacity`
        // (default 1 — no `UseOpacity` call on this shader, `Filter.cs:63-70`),
        // so a row renders while its own fade is non-zero. Build in
        // `_activeFilters` order: `Apply` publishes `LatestFilterStrength`, so
        // the last visible `FilterMoonLord` row in the list wins
        // (`FilterManager.cs:157-195`).
        let mut moon_lord_rows = [0usize; 2];
        let mut moon_lord_row_count = 0usize;
        for (pos, entry) in self.active_order.iter().enumerate() {
            if let ActiveEntry::MoonLordRow(i) = *entry {
                if self.in_window(pos) && moon_lord_row_count < moon_lord_rows.len() {
                    moon_lord_rows[moon_lord_row_count] = i;
                    moon_lord_row_count += 1;
                }
            }
        }
        self.moon_lord_row_params = [None; 2];
        self.moon_lord = None;
        let mut moon_lord_row_strength: [Option<f32>; 2] = [None; 2];
        for &i in &moon_lord_rows[..moon_lord_row_count] {
            if self.moon_lord_rows[i].global_opacity > 0.0 {
                let (params, strength) = self.moon_lord_row_params_at(i, metrics, inputs);
                moon_lord_row_strength[i] = Some(strength);
                self.moon_lord_row_params[i] = Some(params);
                self.moon_lord = Some(params);
            }
        }
        // `MoonLordScreenShaderData.Apply` (`MoonLordScreenShaderData.cs:81-96`)
        // publishes `LatestFilterStrength` once per visible filter and
        // `FilterManager.EndCapture` (`FilterManager.cs:157-195`) applies them in
        // `_activeFilters` order, so the last visible `MoonLordScreenShaderData`
        // node in `active_order` wins — the `MoonLordShake` entry counts at its
        // real list position (not unconditionally before the `FilterMoonLord`
        // rows, and the rows do not always overwrite the shake).
        let mut latest_strength: Option<f32> = None;
        for (pos, &entry) in self.active_order.iter().enumerate() {
            if !self.in_window(pos) {
                continue;
            }
            match entry {
                ActiveEntry::Filter(FilterId::MoonLordShake) => {
                    if self.board.is_visible(FilterId::MoonLordShake) {
                        let (_, strength) = tr_core::scene::moon_lord_shader_apply(
                            false,
                            metrics.center,
                            inputs.moon_lord_npcs,
                        );
                        latest_strength = Some(strength);
                    }
                }
                ActiveEntry::MoonLordRow(i) => {
                    if let Some(strength) = moon_lord_row_strength[i] {
                        latest_strength = Some(strength);
                    }
                }
                _ => {}
            }
        }
        if let Some(strength) = latest_strength {
            self.latest_filter_strength = strength;
        }
        // The `Overlays.Scene` storm twins keep their own slot: the background
        // side fades in as the foreground `UseOpacity` drains behind a backwall
        // (`SceneState.cs:140,169-178`, `Filter.cs:63-70`), and it renders in
        // the scene layer rather than in the `EndCapture` stack.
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
        // The distortions chain with the tint stack (vanilla applies every
        // visible filter, `FilterManager.EndCapture`); see `chain`.
        self.heat = (self.board.is_visible(FilterId::HeatDistortion)
            && self.filter_in_window(FilterId::HeatDistortion))
            .then(|| {
            // `UseImage("Images/Misc/noise")`, `UseIntensity(4f)` base
            // (`ScreenEffectInitializer.cs:41`); the intensity is the
            // `:160` value. `ManageSpecialBiomeVisuals("HeatDistortion", …)`
            // uses the default activation source, so `UseTargetPosition` holds
            // `(0, 0)` (`SceneState.cs:123,357,378,387`; c0093).
            let mut p = Self::base_params(inputs);
            p.intensity = self.heat_intensity;
            p.opacity = self.board.opacity(FilterId::HeatDistortion);
            p.target_pos = [0.0, 0.0];
            p
        });
        self.water = (self.board.is_visible(FilterId::WaterDistortion)
            && self.filter_in_window(FilterId::WaterDistortion))
            .then(|| {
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
        // `screen / RenderZoom`, where `RenderZoom = ZoomMatrix.M11` is
        // `Utils.Round(_zoom / (1f / 128f)) * (1f / 128f)` (`SpriteViewMatrix.cs:149-154`,
        // banker's rounding) over `ForcedMinimumZoom * Clamp(GameZoomTarget, 1, 2)`
        // (`Main.cs:63704`). `inputs.zoom` is the clamped GameZoomTarget; snap the
        // product to 1/128 exactly like `app::frame::snapped_render_zoom` (same as
        // the draw path) instead of dividing by the raw zoom.
        let raw_zoom =
            super::App::forced_minimum_zoom((inputs.screen[0], inputs.screen[1])) * inputs.zoom;
        let render_zoom = (raw_zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0);
        params.screen_resolution = [
            inputs.screen[0] / render_zoom,
            inputs.screen[1] / render_zoom,
        ];
        // Documented coordinate-space deviation (c1096/c1097): C#
        // `ScreenShaderData.Apply` (`ScreenShaderData.cs:142,148-149`) subtracts
        // `Main.offScreenRange` (192 in the padded render-target path,
        // `Main.cs:59802`) from both `uScreenPosition` and `uTargetPosition`.
        // Rust's scene target is unpadded (surface-sized, `PostPipeline`), so
        // the driver passes the view top-left world pixel and raw anchors:
        // `post.wgsl`'s `world_px` adds them directly to the uv-scaled
        // resolution, keeping distance/noise terms internally consistent.
        params.screen_position = [
            inputs.view_center[0] - params.screen_resolution[0] * 0.5,
            inputs.view_center[1] - params.screen_resolution[1] * 0.5,
        ];
        // `uImageSize[1] = image dims × scale` (`:183`); `Images/Misc/noise`
        // is 256x256. C# only writes it when the pass called `UseImage`
        // (`ScreenEffectInitializer.cs:28-41`); the port binds the noise image
        // for every pass and its WGSL approximations (Graveyard/MoonLord/...)
        // consume `image_size`, so it is always filled (documented convention).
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

    /// `SceneState.cs:212-227`: the last `(UseIntensity, foreground
    /// UseOpacity, background UseOpacity)` the Blizzard writes produced while
    /// the `ZoneRain && ZoneSnow` `flag` held (`:102`). Once the flag clears
    /// vanilla stops writing the shader values, so the frozen triple replays
    /// through the board fade (`FilterManager.cs:109-116`, `Filter.cs:63-70`);
    /// before the first write the initializer defaults stand
    /// (`ScreenEffectInitializer.cs:34-39`: `UseIntensity(0.4f)`, default
    /// `UseOpacity` 1).
    fn blizzard_shader_values(&self) -> (f32, f32, f32) {
        self.blizzard_freeze.unwrap_or((0.4, 1.0, 1.0))
    }

    /// `ScreenShaderData.CombinedOpacity` (`:84`) of a filter this frame: the
    /// board fade times the shader's `UseOpacity` value
    /// (`SceneState.cs:136-188`). A storm reports only its own side — the
    /// foreground `Filter` folds in `UseOpacity` (whose weather factor goes to 0
    /// behind a backwall), the `Overlays.Scene` twin the background complement;
    /// the overlay renders from its own scene-side slot and never enters the
    /// `EndCapture` stack (`FilterManager.cs:154-180`). The tower/monolith rows
    /// keep their own opacity state and do not go through this helper.
    fn combined_opacity(
        &self,
        id: FilterId,
        weather: f32,
        inputs: &SceneVisualInputs<'_>,
    ) -> f32 {
        let fade = |f: FilterId| self.board.opacity(f);
        match id {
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
            // Deerclops fade scales both terms. The `Use*` values are frozen
            // once the rain+snow `flag` clears (`:212-227`; c0092).
            FilterId::Blizzard => {
                let (_, fg, _) = self.blizzard_shader_values();
                fg * fade(FilterId::Blizzard)
            }
            FilterId::BlizzardOverlay => {
                let (_, _, bg) = self.blizzard_shader_values();
                bg * fade(FilterId::BlizzardOverlay)
            }
            _ => fade(id),
        }
    }

    /// Assembles one filter's uniform: the shared `Apply` parameters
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
                // `SceneState.cs:132-139`: the writes sit inside
                // `if (Filters.Scene["Graveyard"].IsActive())`; the last
                // active-frame `(progress, target_pos, intensity)` persist
                // through the fade-out (`Filter.cs:44-47`,
                // `FilterManager.cs:109-116`; c1085-c1089).
                params.pass_index = tr_render::PassId::GRAVEYARD.0;
                let frozen = self.graveyard_freeze;
                let (progress, target, intensity) = match frozen {
                    Some(triple) => triple,
                    None => (
                        graveyard_progress(state.graveyard_visual_intensity),
                        [metrics.center[0], metrics.center[1]],
                        1.2,
                    ),
                };
                params.target_pos = target;
                params.progress = progress;
                params.intensity = intensity;
            }
            FilterId::Noir => {
                // `SceneState.cs:140-156`: active-gated writes; the last
                // active-frame `(target_pos, intensity, image_offset)` persist
                // through the fade-out like Graveyard.
                params.pass_index = tr_render::PassId::NOIR.0;
                let frozen = self.noir_freeze;
                let (target, intensity, image_offset) = match frozen {
                    Some(triple) => triple,
                    None => (
                        [metrics.center[0], metrics.center[1]],
                        noir_intensity(
                            inputs.tile_color,
                            inputs.world_surface as i32,
                            metrics.tile_center.1,
                            inputs.max_tiles_y - 200, // `Main.UnderworldLayer`, Main.cs:3000
                        ),
                        noir_image_offset(inputs.global_time),
                    ),
                };
                params.target_pos = target;
                params.intensity = intensity;
                params.image_offset = image_offset;
            }
            FilterId::Sepia => {
                // `SepiaScreenShaderData.Update` (`SepiaScreenShaderData.cs:14-64`):
                // `UseIntensity`, `UseProgress`, `UseColor` rewritten every frame
                // the filter sits in the list (`Filter.Update`).
                params.pass_index = tr_render::PassId::SEPIA.0;
                let (color, intensity, progress) = tr_core::scene::sepia_shader_params(
                    inputs.view_center[1] / 16.0,
                    inputs.world_surface as f32,
                    inputs.cloud_alpha,
                    inputs.day_time,
                    inputs.world_time,
                    inputs.moon_phase,
                    state.blood_moon,
                    inputs.star_game,
                    inputs.stars_hit,
                );
                params.color = [color[0], color[1], color[2], 0.0];
                params.intensity = intensity;
                params.progress = progress;
            }
            FilterId::Crt => {
                // `ScreenShaderData("FilterCRT")` (`ScreenEffectInitializer.cs:47`):
                // no parameter writes beyond the shared `Apply` defaults.
                params.pass_index = tr_render::PassId::CRT.0;
            }
            FilterId::Test2 => {
                // `ScreenShaderData("FilterTest2")` (`ScreenEffectInitializer.cs:46`).
                params.pass_index = tr_render::PassId::TEST2.0;
            }
            FilterId::BloodMoon => {
                // `ScreenEffectInitializer.cs:27`'s UseColor(2, -0.8, -0.6) +
                // `BloodMoonScreenShaderData.Update`'s depth opacity (`:15,24`).
                // `ManageSpecialBiomeVisuals("BloodMoon", …)` passes the default
                // `activationSource = (0, 0)` (`SceneState.cs:116,357,378,387`)
                // and the BloodMoon shader never overrides it (c0093).
                params.pass_index = tr_render::PassId::BLOOD_MOON.0;
                params.color = [2.0, -0.8, -0.6, 0.0];
                params.target_pos = [0.0, 0.0];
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
                let (fg_intensity, fg_shader, bg_shader) = self.blizzard_shader_values();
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
            FilterId::MoonLord => {
                // `SceneState.cs:109` `Filters.Scene["MoonLord"]`
                // (`MoonLordScreenShaderData`, aimAtPlayer:false,
                // `ScreenEffectInitializer.cs:22`). The driver builds the two
                // `FilterMoonLord` rows per row in `moon_lord_row_params_at`;
                // this arm keeps the direct path on the boss Apply branch:
                // `UpdateMoonLordIndex` over the live NPC list, and with no
                // NPCs the target is Zero and the strength is the distance
                // remap (`MoonLordScreenShaderData.cs:84-93`; c0094).
                params.pass_index = tr_render::PassId::MOON_LORD.0;
                let (target, strength) = tr_core::scene::moon_lord_shader_apply(
                    false,
                    metrics.center,
                    inputs.moon_lord_npcs,
                );
                params.target_pos = target;
                self.latest_filter_strength = strength;
            }
            // `ScreenEffectInitializer.cs:42`: UseColor(1, 0, 0.75),
            // UseIntensity(1), UseOpacity(0.8); the 672 marker writes
            // `UseIntensity` (`Projectile.cs:36966,36992`).
            FilterId::CrystalDestructionColor => {
                params.pass_index = tr_render::PassId::CRYSTAL_DESTRUCTION_COLOR.0;
                params.color = [1.0, 0.0, 0.75, 0.0];
                params.intensity = self.crystal_destruction_color_intensity.unwrap_or(1.0);
                params.opacity *= 0.8;
            }
            // `:43`: UseImage(noise); `Projectile.cs:36967-36968,36993-36994,37007`
            // writes `UseIntensity`/`UseProgress`/`UseTargetPosition`.
            FilterId::CrystalDestructionVortex => {
                params.pass_index = tr_render::PassId::CRYSTAL_DESTRUCTION_VORTEX.0;
                let (intensity, progress, target) = self
                    .crystal_destruction_vortex
                    .unwrap_or((1.0, 0.0, [0.0, 0.0]));
                params.intensity = intensity;
                params.progress = progress;
                params.target_pos = target;
            }
            // `:44`: no parameters; `Main.cs:24505-24514` writes `UseProgress`
            // and `UseTargetPosition`.
            FilterId::CrystalWin => {
                params.pass_index = tr_render::PassId::CRYSTAL_WIN.0;
                let (progress, target) = self.crystal_win.unwrap_or((0.0, [0.0, 0.0]));
                params.progress = progress;
                params.target_pos = target;
            }
            // Never tint winners (`FilterBoard::winner` pools `FILTERS`):
            // their uniforms are built in `apply_visuals`; the tower/monolith
            // rows build per-row uniforms via the `*_row_params_at` helpers.
            FilterId::HeatDistortion
            | FilterId::WaterDistortion
            | FilterId::Tower
            | FilterId::MiniTower => {}
        }
        // `uImageSize[1] = image dims × scale` (`ScreenShaderData.cs:183`);
        // the noise image is 256×256 (`Images/Misc/noise`).
        params.image_size = [256.0 * params.image_scale[0], 256.0 * params.image_scale[1]];
        params
    }

    /// One Celestial Pillar row's uniform (`ScreenEffectInitializer.cs:14-17`):
    /// the initializer's fixed `UseColor`/`UseOpacity` and the row's own
    /// `UseGlobalOpacity` fade × stored `UseTargetPosition` anchor. Both
    /// constants and the anchor persist through the 1 s fade-out
    /// (`Filter.cs:37-47`, `FilterManager.cs:109-116`; c0091).
    fn tower_row_params_at(&self, i: usize, inputs: &SceneVisualInputs<'_>) -> FilterParams {
        let (_, color, use_opacity) = TOWER_ROWS[i];
        let row = &self.tower_rows[i];
        let mut params = Self::base_params(inputs);
        params.pass_index = tr_render::PassId::TOWER.0;
        params.color = [color[0], color[1], color[2], 0.0];
        params.opacity = row.global_opacity * use_opacity;
        params.target_pos = row.anchor;
        params
    }

    /// One monolith mini-tower row's uniform (`ScreenEffectInitializer.cs:18-21`).
    /// The rows are managed without an activation source, so
    /// `UseTargetPosition` receives the default `(0, 0)` (`SceneState.cs:111-114,357,378,387`;
    /// c0093), and the row fade/colour persist through the fade-out (c0091).
    fn minitower_row_params_at(&self, i: usize, inputs: &SceneVisualInputs<'_>) -> FilterParams {
        let (color, use_opacity) = MINITOWER_ROWS[i];
        let row = &self.minitower_rows[i];
        let mut params = Self::base_params(inputs);
        params.pass_index = tr_render::PassId::MINI_TOWER.0;
        params.color = [color[0], color[1], color[2], 0.0];
        params.opacity = row.global_opacity * use_opacity;
        params.target_pos = [0.0, 0.0];
        params
    }

    /// One `FilterMoonLord` row's uniform (`ScreenEffectInitializer.cs:22,24`):
    /// row 0 `MoonLord` (aimAtPlayer:false) runs `UpdateMoonLordIndex` over the
    /// live NPC list — with no NPCs (e.g. while the filter fades out after the
    /// boss despawned) the target is Zero and the strength is
    /// `Remap(|Zero - Center|, 4000, 8000, 1, 0)` (`MoonLordScreenShaderData.cs:84-93`,
    /// c0094); row 1 `MonolithMoonLord` (aimAtPlayer:true) targets the scene
    /// centre with strength 1 (`:85-88`). Both passes are `FilterMoonLord`;
    /// no `UseColor`/`UseOpacity` call means `uColor` stays One and the
    /// uniform fades by the row's own `UseGlobalOpacity`. Returns
    /// `(uniform, LatestFilterStrength)`.
    fn moon_lord_row_params_at(
        &self,
        row: usize,
        metrics: &SceneMetrics,
        inputs: &SceneVisualInputs<'_>,
    ) -> (FilterParams, f32) {
        let mut params = Self::base_params(inputs);
        params.pass_index = tr_render::PassId::MOON_LORD.0;
        params.opacity = self.moon_lord_rows[row].global_opacity;
        let aim_at_player = row == MOON_LORD_ROW_MONOLITH;
        let (target, strength) = tr_core::scene::moon_lord_shader_apply(
            aim_at_player,
            metrics.center,
            inputs.moon_lord_npcs,
        );
        params.target_pos = target;
        (params, strength)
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
            blood_moon_monolith_shader: false,
            vortex_monolith_shader: false,
            nebula_monolith_shader: false,
            stardust_monolith_shader: false,
            solar_monolith_shader: false,
            moon_lord_monolith_shader: false,
            noir_shader: false,
            dont_starve_shader: false,
            crt_monolith_shader: false,
            retro_monolith_shader: false,
            only_dont_starve_world: false,
            day_time: true,
            world_time: 0.0,
            moon_phase: 0,
            star_game: false,
            stars_hit: 0,
            update_visual_effects: true,
            dd2_ongoing: false,
            crystal_destruction: None,
            crystal_win: None,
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
        // the world-load (skip) frame. `Filter.Activate` pushes
        // `UseGlobalOpacity(0)` (`Filter.cs:37-42`, Opacity zeroed by
        // `FilterManager.cs:60`) BEFORE the skip tail snaps `Opacity = 1`
        // (`SceneState.cs:401-411`), so the activation/skip frame draws no
        // tint; the next frame's `Filter.Update` latches `Opacity` 1.
        state.graveyard_visual_intensity = 1.0;
        inputs.skip_transitions = true;
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "activation/skip frame pushes global opacity 0"
        );
        inputs.skip_transitions = false;
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("graveyard active");
        assert!((params.time - 12.5).abs() < 1e-6, "uTime");
        assert_eq!(
            params.screen_resolution,
            [1280.0, 720.0],
            "uScreenResolution = screen / zoom"
        );
        // Unpadded-target convention (c1096/c1097; see `base_params`): Rust
        // passes the view top-left world pixel, not C#'s `- offScreenRange`.
        assert_eq!(
            params.screen_position,
            [1600.0 - 640.0, 400.0 - 360.0],
            "uScreenPosition = view top-left (unpadded-target convention)"
        );
        // Always-bound noise convention (`base_params`): C# writes uImageSize[1]
        // only for UseImage passes, while the port's WGSL consumes it everywhere.
        assert_eq!(
            params.image_size,
            [256.0, 256.0],
            "noise dims × scale (always-bound noise convention)"
        );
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
        // The activation/skip frame pushes `_globalOpacity` 0
        // (`Filter.Activate`, `Filter.cs:37-42`), so the tint starts next frame.
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        inputs.skip_transitions = false;
        // The view centre tile y = 400/16 = 25 — above worldSurface + 50 →
        // full opacity 0.75.
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("blood moon active");
        assert_eq!(params.pass_index, tr_render::PassId::BLOOD_MOON.0);
        assert_eq!(params.color, [2.0, -0.8, -0.6, 0.0], "initializer :27");
        assert_eq!(
            params.target_pos,
            [0.0, 0.0],
            "default activationSource (`SceneState.cs:116,378`) — c0093"
        );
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

        // In the open the FOREGROUND filter dominates. The activation/skip
        // frame pushes `_globalOpacity` 0 (`Filter.cs:37-42`), so the storm
        // appears from the next frame on (`Filter.Update` latches Opacity 1).
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        inputs.skip_transitions = false;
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

        // The activation/skip frame pushes `_globalOpacity` 0
        // (`Filter.cs:37-42`); the tint is drawn from the next frame.
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        inputs.skip_transitions = false;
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
        // Activation/skip frame latched `_globalOpacity` 0 (`Filter.cs:37-42`);
        // the next frame's `Filter.Update` publishes Opacity 1.
        driver.apply_visuals(&metrics, &mut state, &inputs);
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
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let mini = driver.minitower.expect("the monolith tint is visible");
        assert_eq!(mini.pass_index, tr_render::PassId::MINI_TOWER.0);
        assert!(
            (mini.opacity - 0.5).abs() < 1e-6,
            "Stardust row UseOpacity 0.5"
        );
        assert_eq!(
            mini.target_pos,
            [0.0, 0.0],
            "default activationSource (`SceneState.cs:111-114,378,387`) — c0093"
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
        driver.apply_visuals(&metrics, &mut state, &inputs);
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
        // The activation/skip frame latches `_globalOpacity` 0 (`Filter.cs:37-42`).
        assert!(driver.apply_visuals(metrics, state, inputs).is_none());
        inputs.skip_transitions = false;
        let p = driver
            .apply_visuals(metrics, state, inputs)
            .expect("graveyard active");
        assert_eq!(p.pass_index, tr_render::PassId::GRAVEYARD.0);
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
        // A: activation frame pushes `_globalOpacity` 0 (`Filter.Activate`,
        // `Filter.cs:37-42`). A+1: `Filter.Update` latches the pre-step
        // Opacity 0 before ramping it to dt (`FilterManager.cs:105,111`), so
        // the moon is still invisible. A+2: it latches dt and draws.
        driver.apply_visuals(&metrics, &mut state, &inputs);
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
        // A storm dying while the graveyard persists: `FilterManager.EndCapture`
        // (`FilterManager.cs:154-200`) stacks EVERY visible filter in
        // `_activeFilters` order, so both passes run — the storm's fade-out
        // drains at 1/s (`FilterManager.cs:109-116`) while the graveyard stays
        // at full strength. (The old single-winner test asserted the storm
        // "won"; that was the c0090 bug.)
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
        // vanilla snaps via `skipTransitions` (`SceneState.cs:401-411`).
        inputs.skip_transitions = true;
        // Activation/skip frame: `Filter.Activate` pushes `_globalOpacity` 0
        // (`Filter.cs:37-42`) before the skip tail snaps `Opacity = 1`.
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        inputs.skip_transitions = false;
        // Next frame: `Filter.Update` latches the snapped Opacity 1.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        // Activation order is the `SceneState.cs` call order: Sandstorm (`:121`)
        // before Graveyard (`:124`). Graveyard (Medium) inserts after the first
        // node with priority >= Medium (Sandstorm, High), so the list is
        // [Sandstorm, Graveyard] (`FilterManager.OnActivate`, `:71-79`) and
        // `EndCapture` applies the storm first, the graveyard last.
        let passes: Vec<u32> = driver.chain(false).iter().map(|p| p.pass.0).collect();
        assert_eq!(
            passes,
            [
                tr_render::PassId::SANDSTORM_FOREGROUND.0,
                tr_render::PassId::GRAVEYARD.0
            ],
            "both visible filters stack in `_activeFilters` order"
        );
        let storm_tint = driver.tint[0].1;
        assert!(
            (storm_tint.opacity - 1.0).abs() < 1e-6,
            "storm snaps at skip frame"
        );

        // The storm ends: the zone clears. The deactivation frame still
        // renders it at full opacity (the board's fade update runs before the
        // manage call, vanilla order) alongside the graveyard.
        metrics.zone_sandstorm = false;
        metrics.zone_desert = false;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let chain = driver.chain(false);
        assert_eq!(chain.len(), 2, "storm still fading alongside graveyard");
        assert_eq!(chain[0].pass, tr_render::PassId::SANDSTORM_FOREGROUND);
        assert!(
            (chain[0].params.opacity - 1.0).abs() < 1e-6,
            "deactivation frame full"
        );
        assert_eq!(chain[1].pass, tr_render::PassId::GRAVEYARD);
        assert!((chain[1].params.opacity - 1.0).abs() < 1e-6);
        // First frame after deactivation: `Filter.Update` latches the pre-step
        // Opacity 1 and only then ramps it down (`FilterManager.cs:105,115`),
        // so the storm still renders at full strength.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let chain = driver.chain(false);
        assert_eq!(chain.len(), 2);
        assert!(
            (chain[0].params.opacity - 1.0).abs() < 1e-6,
            "lagged global opacity: still full one frame after deactivation"
        );
        // The following frame latches the drained pre-step opacity.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let chain = driver.chain(false);
        assert_eq!(chain.len(), 2);
        assert!(chain[0].params.opacity < 1.0, "fading out");

        // Once the storm's opacity drains to 0 it leaves the list (`:117-124`):
        // only the graveyard pass remains, at full strength.
        let mut chain = driver.chain(false);
        for _ in 0..70 {
            driver.apply_visuals(&metrics, &mut state, &inputs);
            chain = driver.chain(false);
            if chain.len() == 1 {
                break;
            }
        }
        assert_eq!(chain.len(), 1, "storm drained out of the chain");
        assert_eq!(chain[0].pass, tr_render::PassId::GRAVEYARD);
        assert!((chain[0].params.opacity - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_DW_4_3_driver_water_params_follow_apply_visuals() {
        // `SceneState.cs:129,157-174` + `WaterShaderData.cs:112-129,362-377`.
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
        // Activation frame: `FilterManager.OnActivate` zeroes `Opacity`, then
        // `Filter.Activate` pushes that 0 into the shader `_globalOpacity`
        // (`Filter.cs:37-42`) and the `skipTransitions` tail only writes
        // `Filter.Opacity = 1` (`SceneState.cs:401-411`); the pass stays
        // invisible until the next `Filter.Update` latches the snapped 1.
        assert!(
            driver.board.is_active(FilterId::WaterDistortion),
            "WaveQuality 3 activates WaterDistortion"
        );
        assert!(driver.water.is_none(), "activation frame latches global opacity 0");
        assert_eq!(
            driver.board.state_opacity(FilterId::WaterDistortion),
            1.0,
            "skip frame snaps the fade"
        );
        assert_eq!(driver.water_fx.progress, 0.0, "not in the active list before frame 1");
        // Next frame: `Filter.Update` pushes the pre-step Opacity (1) and
        // `WaterShaderData.Update` does `_progress += dt * Intensity * 0.75`.
        inputs.skip_transitions = false;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let water = driver.water.expect("still active");
        assert!((water.intensity - expected).abs() < 1e-6, "UseIntensity");
        assert_eq!(water.opacity, 1.0, "rendered opacity = previous Opacity 1");
        assert_eq!(water.target_pos, [0.0, 0.0], "mask is view-aligned");
        assert_eq!(water.image_size, [256.0, 256.0]);
        assert_eq!(water.screen_resolution, [1280.0, 720.0]);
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
        // The skip frame only writes `Filter.Opacity` (`SceneState.cs:401-411`);
        // the next `Filter.Update` pushes it into `_globalOpacity` (`Filter.cs:20-24`).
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
        // `SceneState.cs:103-104,122-123,183-207`.
        let mut metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm); // 400 tall world: underworld Y > 80
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.wave_quality = 0;
        metrics.tile_center = (500, 140); // (140 - 80) / 120 = 0.5 -> 1.0
        driver.apply_visuals(&metrics, &mut state, &inputs);
        // Activation frame: `Filter.Activate` latches `_globalOpacity` 0
        // (`Filter.cs:37-42`) before the `skipTransitions` tail writes
        // `Filter.Opacity = 1` (`SceneState.cs:401-411`), so the pass is not
        // visible yet.
        assert!(driver.board.is_active(FilterId::HeatDistortion));
        assert!(
            driver.heat.is_none(),
            "activation frame latches global opacity 0"
        );
        // Next frame: `Filter.Update` pushes the snapped 1 (`Filter.cs:20-24`).
        inputs.skip_transitions = false;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let heat = driver.heat.expect("underworld activates HeatDistortion");
        assert!((heat.intensity - 1.0).abs() < 1e-6);
        assert_eq!(heat.opacity, 1.0);
        assert_eq!(
            heat.target_pos,
            [0.0, 0.0],
            "default activationSource (`SceneState.cs:123,378,387`) — c0093"
        );
        assert_eq!(driver.chain(false).len(), 1);
        assert_eq!(driver.chain(false)[0].pass, PassId::HEAT_DISTORTION);

        // Deeper: the ramp tops out at 2.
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
        // `FilterManager.EndCapture` (`FilterManager.cs:154-200`) walks
        // `_activeFilters` in list order: `OnActivate` inserts after the FIRST
        // node with priority >= the new one (`:71-79`). This skip frame
        // activates BloodMoon (`SceneState.cs:116`) before HeatDistortion
        // (`:123`) before WaterDistortion (`:129`):
        //   [BloodMoon(Medium)]
        //   HeatDistortion (Low <= Medium) inserts after BloodMoon
        //   WaterDistortion (VeryHigh) appends
        // -> [BloodMoon, HeatDistortion, WaterDistortion].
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
        // The skip frame only writes `Filter.Opacity` (`SceneState.cs:401-411`);
        // the next `Filter.Update` pushes it into `_globalOpacity` (`Filter.cs:20-24`).
        inputs.skip_transitions = false;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let order: Vec<u32> = driver.chain(true).iter().map(|p| p.pass.0).collect();
        assert_eq!(
            order,
            [PassId::BLOOD_MOON.0, 8, 9],
            "blood moon, heat, water (OnActivate list order)"
        );
        // Without water in view the tint and heat remain.
        let order: Vec<u32> = driver.chain(false).iter().map(|p| p.pass.0).collect();
        assert_eq!(order, [PassId::BLOOD_MOON.0, 8]);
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
        inputs.skip_transitions = false;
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
        // `Main.cs:435-439`: storm effects on, heat on, WaveQuality 3 (load
        // clamp 0..=3 at `Main.cs:4696-4703`).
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
        // Activation frame latches `_globalOpacity` 0 (`Filter.cs:37-42`); the
        // next `Filter.Update` pushes the snapped Opacity (`Filter.cs:20-24`).
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none()
        );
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
        // No forces, no zones, no graveyard: no TINT filter activates and the
        // post branch falls back to the passthrough (DW-2.1's identity holds).
        // `WaterDistortion` is the one exception: `Main.WaveQuality` defaults
        // to 3 (`Main.cs:435`) so `SceneState.cs:129` activates it every
        // frame, but it is a distortion pass, never the tint slot, and its
        // activation frame latches `_globalOpacity` 0 (`Filter.cs:37-42`).
        let metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none()
        );
        assert!(driver.output.is_none());
        assert!(
            driver.board.is_active(FilterId::WaterDistortion),
            "WaveQuality 3 activates WaterDistortion from frame 1"
        );
        assert!(
            driver.water.is_none(),
            "activation frame renders no pass (global opacity 0)"
        );
        // Next frame `Filter.Update` pushes the snapped opacity: the water
        // pass exists, still never a tint.
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none()
        );
        assert!(driver.water_wanted(), "water pass visible on the next frame");
        assert!(driver.output.is_none());
    }

    #[test]
    fn visible_tint_filters_stack_in_active_list_order() {
        // c0090 — `FilterManager.EndCapture` (`FilterManager.cs:154-200`)
        // applies EVERY visible filter in sequence; tints do not compete for
        // one slot.
        //
        // (1) BloodMoon + Sandstorm both visible on the skip frame. Activation
        // order is `SceneState.cs`: BloodMoon (`:116`) before Sandstorm
        // (`:121`). BloodMoon (Medium) is first; Sandstorm (High) does not
        // match `High <= Medium`, so it appends: [BloodMoon, Sandstorm].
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
        state.blood_moon = true;
        state.outside_weather_effect_intensity = 1.0;
        let mut driver = FilterDriver::new();
        // The skip frame only snaps `Filter.Opacity` (`SceneState.cs:401-411`);
        // `_globalOpacity` latches on the next `Filter.Update` (`Filter.cs:20-24`).
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "activation frame latches global opacity 0"
        );
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("tint chain");
        // `output` is the last applied tint in list order.
        assert_eq!(params.pass_index, tr_render::PassId::SANDSTORM_FOREGROUND.0);
        let chain: Vec<(u32, f32)> = driver
            .chain(false)
            .iter()
            .map(|p| (p.pass.0, p.params.opacity))
            .collect();
        assert_eq!(
            chain.iter().map(|&(pass, _)| pass).collect::<Vec<_>>(),
            vec![
                tr_render::PassId::BLOOD_MOON.0,
                tr_render::PassId::SANDSTORM_FOREGROUND.0
            ],
            "both visible tints run, in list order"
        );
        assert!(
            (chain[0].1 - 0.75).abs() < 1e-6,
            "blood moon depth opacity"
        );
        assert!((chain[1].1 - 1.0).abs() < 1e-6, "storm foreground");

        // (2) Graveyard + Sandstorm on the skip frame: Sandstorm (`SceneState.cs:121`)
        // activates before Graveyard (`:124`); Graveyard (Medium <= Sandstorm
        // High) inserts AFTER Sandstorm: [Sandstorm, Graveyard]
        // (`FilterManager.OnActivate`, `FilterManager.cs:71-79`).
        let mut state = SceneState::new();
        state.graveyard_visual_intensity = 1.0;
        state.outside_weather_effect_intensity = 1.0;
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = true;
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "activation frame latches global opacity 0"
        );
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("tint chain");
        assert_eq!(params.pass_index, tr_render::PassId::GRAVEYARD.0);
        let passes: Vec<u32> = driver.chain(false).iter().map(|p| p.pass.0).collect();
        assert_eq!(
            passes,
            [
                tr_render::PassId::SANDSTORM_FOREGROUND.0,
                tr_render::PassId::GRAVEYARD.0
            ],
            "graveyard inserts after the first node with priority >= Medium"
        );
    }

    #[test]
    fn tower_rows_crossfade_and_keep_initializer_colour_while_fading() {
        // c0091 — `Filter.Deactivate` only clears `Active` (`Filter.cs:44-47`);
        // `FilterManager.Update` drains `Opacity` at 1/s (`FilterManager.cs:109-116`)
        // and `EndCapture` keeps applying every `IsVisible` filter (`:164`).
        // The row keeps its initializer `UseColor`/`UseOpacity` and its last
        // `UseTargetPosition` anchor through the fade.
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
        // Skip frame: `Filter.Activate` latches `_globalOpacity` 0
        // (`Filter.cs:37-42`) before the `skipTransitions` tail writes
        // `Filter.Opacity = 1` (`SceneState.cs:401-411`).
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "pillar row never claims the tint slot"
        );
        assert!(driver.tower.is_none(), "pillar row invisible on the skip frame");
        assert_eq!(
            driver.tower_rows[0].opacity, 1.0,
            "skip frame snaps the fade"
        );
        inputs.skip_transitions = false;
        // Next frame `Filter.Update` pushes the snapped 1 (`Filter.cs:20-24`).
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver.tower.is_some(), "pillar row visible after snap");

        // The pillar leaves range: the deactivation frame still renders the
        // row at full strength with the stored anchor.
        metrics.closest_npc_position[493] = [0.0, 0.0];
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let tower = driver.tower.expect("still visible on the deactivation frame");
        assert_eq!(tower.color, [0.0, 0.5, 1.0, 0.0], "Stardust initializer :16");
        assert!((tower.opacity - 0.5).abs() < 1e-6, "1.0 * UseOpacity 0.5");
        assert_eq!(tower.target_pos, [1600.0, 290.0], "stored anchor persists");

        // The fade drains 1/s: visible while opacity > 0, gone once drained.
        // `Filter.Update` pushes the PRE-step Opacity (`Filter.cs:20-24`,
        // `FilterManager.cs:105`), so this frame still renders the 1.0 pushed
        // before the first drain step and the next one shows 1 tick of drain.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let held = driver.tower.expect("fading row still renders");
        assert!((held.opacity - 0.5).abs() < 1e-6, "pre-step Opacity 1.0");
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let fading = driver.tower.expect("fading row still renders");
        let drained = fading.opacity;
        assert!(drained < 0.5 && drained > 0.4, "one tick of 1/s drain: {drained}");
        let mut last = drained;
        for _ in 0..70 {
            driver.apply_visuals(&metrics, &mut state, &inputs);
            if let Some(p) = driver.tower {
                assert!(p.opacity <= last + 1e-6, "monotone 1/s drain");
                assert_eq!(p.color, [0.0, 0.5, 1.0, 0.0], "colour stays fixed");
                assert_eq!(p.target_pos, [1600.0, 290.0], "anchor stays fixed");
                last = p.opacity;
            } else {
                break;
            }
        }
        assert!(driver.tower.is_none(), "row drained out of the list");
        assert_eq!(
            driver
                .chain(false)
                .iter()
                .filter(|p| p.pass == tr_render::PassId::TOWER)
                .count(),
            0,
            "no tower pass once drained"
        );

        // (2) Monolith mini-tower cross-fade: type 2 (Stardust) is superseded
        // by type 3 (Solar) — two separate `Filters.Scene` rows
        // (`SceneState.cs:111-114`), so the old row drains while the new one
        // fades in, both drawn in list order.
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        metrics.active_monolith_type = 2;
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver.minitower.is_none(), "monolith row invisible on the skip frame");
        inputs.skip_transitions = false;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert_eq!(driver.minitower.expect("stardust row").color, [0.0, 0.5, 1.0, 0.0]);

        metrics.active_monolith_type = 3; // Solar
        driver.apply_visuals(&metrics, &mut state, &inputs); // deactivation/activation frame
        driver.apply_visuals(&metrics, &mut state, &inputs); // fade tick
        // `Filter.Update` pushes the PRE-step Opacity (`FilterManager.cs:105`):
        // the first fade tick still renders the Stardust 1.0 and the Solar row
        // latched 0 on Activate, so the cross-fade shows one frame later.
        driver.apply_visuals(&metrics, &mut state, &inputs); // pre-step lag frame
        let passes: Vec<(u32, [f32; 4], f32)> = driver
            .chain(false)
            .iter()
            .filter(|p| p.pass == tr_render::PassId::MINI_TOWER)
            .map(|p| (p.pass.0, p.params.color, p.params.opacity))
            .collect();
        assert_eq!(passes.len(), 2, "both monolith rows render mid-crossfade");
        assert_eq!(passes[0].1, [0.0, 0.5, 1.0, 0.0], "old Stardust row drains");
        assert_eq!(passes[1].1, [1.0, 0.7, 0.0, 0.0], "new Solar row fades in");
        assert!(
            passes[0].2 < 0.5 && passes[0].2 > 0.4,
            "stardust draining: {}",
            passes[0].2
        );
        assert!(
            passes[1].2 > 0.0 && passes[1].2 < 0.02,
            "solar ramping from 0: {}",
            passes[1].2
        );

        // After the 1 s cross-fade only the Solar row remains at full opacity.
        for _ in 0..80 {
            driver.apply_visuals(&metrics, &mut state, &inputs);
        }
        let mini = driver.minitower.expect("Solar row");
        assert_eq!(mini.color, [1.0, 0.7, 0.0, 0.0]);
        assert!((mini.opacity - 0.3).abs() < 1e-6, "Solar UseOpacity 0.3");
        assert_eq!(
            driver
                .chain(false)
                .iter()
                .filter(|p| p.pass == tr_render::PassId::MINI_TOWER)
                .count(),
            1,
            "only the live monolith row remains"
        );
    }

    #[test]
    fn tower_rows_insert_after_first_equal_not_call_order_rev() {
        // c0087 — C# `FilterManager.OnActivate` (`FilterManager.cs:71-79`)
        // inserts an equal-priority filter AFTER THE FIRST equal node, so the
        // list for the call order Nebula(`:106`), Vortex(`:107`),
        // Solar(`:108`) (all High) is:
        //   Nebula -> [Nebula]
        //   Vortex -> [Nebula, Vortex]   (after the first equal)
        //   Solar  -> [Nebula, Solar, Vortex] (after the same first equal)
        // EndCapture applies them in that order; the old call-order `rev()`
        // picked Solar as the single winner instead of the list's last row
        // (Vortex).
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        metrics.closest_npc_position[507] = [1500.0, 300.0]; // Nebula
        metrics.closest_npc_position[422] = [1700.0, 300.0]; // Vortex
        metrics.closest_npc_position[517] = [1600.0, 500.0]; // Solar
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
            "pillar rows never claim the tint slot"
        );
        // Skip frame latches `_globalOpacity` 0 (`Filter.cs:37-42`); the next
        // `Filter.Update` pushes the snapped 1 (`Filter.cs:20-24`).
        assert!(driver.tower.is_none(), "pillar rows invisible on the skip frame");
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let tower_passes: Vec<([f32; 4], f32, [f32; 2])> = driver
            .chain(false)
            .iter()
            .filter(|p| p.pass == tr_render::PassId::TOWER)
            .map(|p| (p.params.color, p.params.opacity, p.params.target_pos))
            .collect();
        assert_eq!(
            tower_passes,
            vec![
                // `SceneState.cs:106`: `ClosestNPCPosition[507] - new Vector2(0f, 10f)`.
                ([1.0, 0.0, 0.9, 0.0], 0.35, [1500.0, 290.0]), // Nebula first
                ([1.0, 0.7, 0.0, 0.0], 0.3, [1600.0, 490.0]),  // Solar second
                ([0.0, 0.7, 0.7, 0.0], 0.5, [1700.0, 290.0]),  // Vortex last (top)
            ],
            "insert-after-first-equal list order"
        );
        let top = driver.tower.expect("topmost tower row");
        assert_eq!(top.color, [0.0, 0.7, 0.7, 0.0], "Vortex is the list's last");
        assert_eq!(top.target_pos, [1700.0, 290.0]);
    }

    #[test]
    fn c0088_monolith_moon_lord_is_a_separate_medium_row() {
        // `ScreenEffectInitializer.cs:22,24`: `MoonLord` (aimAtPlayer:false) is
        // VeryHigh; `MonolithMoonLord` (aimAtPlayer:true) is its own Medium
        // `Filters.Scene` entry. `SceneState.cs:109,115` manage them as two
        // separate rows, so they keep separate fades and list entries.
        assert_eq!(
            ActiveEntry::MoonLordRow(MOON_LORD_ROW_BOSS).priority(),
            EffectPriority::VeryHigh
        );
        assert_eq!(
            ActiveEntry::MoonLordRow(MOON_LORD_ROW_MONOLITH).priority(),
            EffectPriority::Medium
        );

        // Build `[Sandstorm(High), Graveyard(Medium)]` (`SceneState.cs:121,124`),
        // then activate the monolith (`:115`). `FilterManager.OnActivate`
        // (`FilterManager.cs:71-79`) inserts Medium after the first node with
        // priority >= Medium — the High Sandstorm — giving
        // `[Sandstorm, MonolithMoonLord, Graveyard]`; the old merged VeryHigh
        // slot appended at the tail (`[Sandstorm, Graveyard, MoonLord]`).
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        metrics.zone_desert = true;
        metrics.zone_sandstorm = true;
        metrics.surface_atmospherics = true;
        let mut state = SceneState::new();
        state.graveyard_visual_intensity = 1.0;
        state.outside_weather_effect_intensity = 1.0;
        let mut storm = Sandstorm::new();
        storm.force_severity(0.8);
        let mut inputs = inputs_with(&storm);
        inputs.bg_style = 2;
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = true;
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        // Skip frame latches `_globalOpacity` 0 (`Filter.cs:37-42`); the next
        // `Filter.Update` pushes the snapped Sandstorm/Graveyard opacities.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        inputs.skip_transitions = false;

        metrics.active_monolith_type = 4; // MonolithMoonLord
        // Activation frame: Opacity starts at 0 (`FilterManager.cs:60`, Update
        // already ran) and `Filter.Activate` latches `_globalOpacity` 0
        // (`Filter.cs:37-42`); the next frame still pushes that 0 and the one
        // after pushes the first 1/60 ramp step.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        driver.apply_visuals(&metrics, &mut state, &inputs);
        driver.apply_visuals(&metrics, &mut state, &inputs);

        let passes: Vec<PassId> = driver.chain(false).iter().map(|p| p.pass).collect();
        assert_eq!(
            passes,
            vec![
                PassId::SANDSTORM_FOREGROUND,
                PassId::MOON_LORD,
                PassId::GRAVEYARD
            ],
            "MonolithMoonLord (Medium) sits after Sandstorm (High), before Graveyard"
        );
        let ml = driver.moon_lord.expect("monolith row visible");
        assert_eq!(ml.pass_index, PassId::MOON_LORD.0);
        assert_eq!(
            ml.target_pos,
            [1600.0, 400.0],
            "aimAtPlayer:true targets SceneMetrics.Center (`MoonLordScreenShaderData.cs:85-88`)"
        );
        assert!((ml.opacity - 1.0 / 60.0).abs() < 1e-6, "own 1/s fade-in");
        assert!((driver.latest_filter_strength - 1.0).abs() < 1e-6);
        assert!(
            !driver.moon_lord_rows[MOON_LORD_ROW_BOSS].active
                && driver.moon_lord_rows[MOON_LORD_ROW_BOSS].opacity == 0.0,
            "the boss row stays off"
        );
        assert!(driver.board.is_active(FilterId::MoonLord), "coarse proxy active");
    }

    #[test]
    fn c0092_blizzard_shader_values_freeze_when_zone_flag_clears() {
        // `SceneState.cs:102,212-227`: the Blizzard `UseIntensity`/`UseOpacity`
        // writes sit inside `if (flag)` (`flag = ZoneRain && ZoneSnow`), so a
        // cleared zone leaves the shader on its last flag-true values while the
        // filter and overlay fades drain (`FilterManager.cs:109-116`).
        let mut metrics = SceneMetrics::new();
        metrics.zone_rain = true;
        metrics.zone_snow = true;
        let mut state = SceneState::new();
        state.outside_weather_effect_intensity = 1.0;
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.cloud_alpha = 0.5;
        inputs.skip_transitions = true; // world-load snap
        let mut driver = FilterDriver::new();
        driver.use_storm_effects = true;
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;

        // Skip frame latches `_globalOpacity` 0 (`Filter.cs:37-42`); the next
        // `Filter.Update` pushes the snapped Opacity (`Filter.cs:20-24`).
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "activation frame is invisible"
        );
        let params = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("blizzard active");
        let (want_intensity, want_fg, _) = blizzard_foreground_params(0.5, 1.0, 0.0);
        assert_eq!(params.pass_index, PassId::BLIZZARD_FOREGROUND.0);
        assert!((params.intensity - want_intensity).abs() < 1e-6);
        assert!((params.opacity - want_fg).abs() < 1e-6);
        inputs.skip_transitions = false;

        // The snow stops (`flag` false) and the live weather inputs swing hard.
        metrics.zone_snow = false;
        inputs.cloud_alpha = 0.0;
        state.outside_weather_effect_intensity = 0.0;
        // Deactivation frame: the board fade is still 1.0 and the shader keeps
        // the frozen flag-true values. Recomputing from the live zeros would
        // drop the foreground to opacity 0 and show the `1 - num9` overlay.
        let fading = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("blizzard still fading");
        assert_eq!(fading.pass_index, PassId::BLIZZARD_FOREGROUND.0);
        assert!(
            (fading.intensity - want_intensity).abs() < 1e-6,
            "frozen UseIntensity"
        );
        assert!(
            (fading.opacity - want_fg).abs() < 1e-6,
            "frozen UseOpacity × board fade"
        );
        assert!(
            driver.blizzard_overlay.is_none(),
            "frozen background UseOpacity is 0"
        );

        // A later fade frame keeps the frozen values; only the board fade drains.
        // `Filter.Update` pushes the PRE-step Opacity (`FilterManager.cs:105`),
        // so this frame still renders the 1.0 pushed before the first drain
        // step and the one after shows 1 tick of drain.
        let held = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("still fading");
        assert!((held.intensity - want_intensity).abs() < 1e-6);
        assert!((held.opacity - want_fg).abs() < 1e-6, "pre-step Opacity 1.0");
        let draining = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("still fading");
        assert!((draining.intensity - want_intensity).abs() < 1e-6);
        let board_opacity = driver.board.opacity(FilterId::Blizzard);
        assert!(board_opacity < 1.0 && board_opacity > 0.9);
        assert!((draining.opacity - want_fg * board_opacity).abs() < 1e-5);
    }

    #[test]
    fn c0094_fading_boss_moon_lord_keeps_boss_apply_branch() {
        // `MoonLordScreenShaderData.cs:84-93`: the `MoonLord` row
        // (aimAtPlayer:false) runs Apply with the live NPC list. Once the boss
        // is gone the list is empty, `_targetPositionInWorld` is Zero and
        // `LatestFilterStrength = Remap(|Zero - Center|, 4000, 8000, 1, 0)`.
        // The fading filter must not flip to the `MonolithMoonLord` variant
        // (scene centre, strength 1).
        let mut metrics = SceneMetrics::new();
        metrics.center = [6000.0, 0.0];
        metrics.closest_npc_position[398] = [6000.0, 0.0];
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let npcs = [tr_core::scene::MoonLordShaderNpc {
            npc_type: 398,
            center: [6000.0, 0.0],
            ai0: 0.0,
            ai1: 0.0,
        }];
        let mut inputs = inputs_with(&storm);
        inputs.moon_lord_npcs = &npcs;
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "MoonLord never claims the tint slot"
        );
        // Skip frame latches `_globalOpacity` 0 (`Filter.cs:37-42`); the next
        // `Filter.Update` pushes the snapped 1 (`Filter.cs:20-24`).
        assert!(driver.moon_lord.is_none(), "boss row invisible on the skip frame");
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let active = driver.moon_lord.expect("boss row visible");
        assert_eq!(active.pass_index, PassId::MOON_LORD.0);
        assert_eq!(active.target_pos, [6000.0, 0.0], "tracks the NPC anchor");
        assert!((driver.latest_filter_strength - 1.0).abs() < 1e-6);
        inputs.skip_transitions = false;

        // Boss despawns: the row deactivates but stays visible through the
        // 1 s fade (`Filter.cs:44-47,63-70`, `FilterManager.cs:109-116`).
        metrics.closest_npc_position[398] = [0.0, 0.0];
        inputs.moon_lord_npcs = &[];
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        let fading = driver.moon_lord.expect("boss row still fading");
        assert_eq!(fading.pass_index, PassId::MOON_LORD.0);
        assert_eq!(
            fading.target_pos, [0.0, 0.0],
            "empty NPC list -> target Zero (`MoonLordScreenShaderData.cs:92-93`)"
        );
        assert!(
            (fading.opacity - 1.0).abs() < 1e-6,
            "deactivation frame stays at full fade"
        );
        assert!(
            (driver.latest_filter_strength - 0.5).abs() < 1e-6,
            "Remap(|Zero - (6000,0)|, 4000, 8000, 1, 0) = 0.5, got {}",
            driver.latest_filter_strength
        );
        assert!(
            !driver.moon_lord_rows[MOON_LORD_ROW_MONOLITH].active
                && driver.moon_lord_rows[MOON_LORD_ROW_MONOLITH].opacity == 0.0,
            "the monolith row never activates"
        );

        // The next fade frame still uses the boss branch, not the centre.
        // `Filter.Update` pushes the PRE-step Opacity (`FilterManager.cs:105`):
        // this frame still renders the 1.0 pushed before the first drain step.
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        let held = driver.moon_lord.expect("still fading");
        assert_eq!(held.target_pos, [0.0, 0.0]);
        assert!((held.opacity - 1.0).abs() < 1e-6, "pre-step Opacity 1.0");
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        let later = driver.moon_lord.expect("still fading");
        assert_eq!(later.target_pos, [0.0, 0.0]);
        assert!(later.opacity < 1.0 && later.opacity > 0.9);
        assert!((driver.latest_filter_strength - 0.5).abs() < 1e-6);
    }

    /// c1075/c1077/c1078: `LatestFilterStrength` follows `_activeFilters`
    /// order (`FilterManager.EndCapture`, `FilterManager.cs:157-195`):
    /// `MoonLordShake` publishes at its real list position, so the last
    /// visible `MoonLordScreenShaderData` wins.
    #[test]
    fn latest_filter_strength_follows_active_order() {
        let mut metrics = SceneMetrics::new();
        metrics.center = [6000.0, 0.0]; // shake strength Remap(6000,4000,8000,1,0) = 0.5
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;

        // MonolithMoonLord (Medium) first, MoonLordShake (VeryHigh) appends
        // after it -> list [MonolithMoonLord, MoonLordShake]; the shake wins.
        metrics.active_monolith_type = 4;
        driver.moon_lord_shake_wanted = false;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        driver.moon_lord_shake_wanted = true;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        // Activation frame latches `_globalOpacity` 0 (`Filter.cs:37-42`), so
        // the shake is visible from the next frame on.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(
            (driver.latest_filter_strength - 0.5).abs() < 1e-6,
            "shake after the monolith row wins, got {}",
            driver.latest_filter_strength
        );

        // Reverse: the shake sits first, MonolithMoonLord (Medium) inserts
        // after the first VeryHigh node (the shake) -> [MoonLordShake,
        // MonolithMoonLord]; the monolith row (aimAtPlayer, strength 1) wins.
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        let mut metrics = SceneMetrics::new();
        metrics.center = [6000.0, 0.0];
        metrics.active_monolith_type = 0;
        driver.moon_lord_shake_wanted = true;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        metrics.active_monolith_type = 4;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        // Activation frame latches `_globalOpacity` 0 (`Filter.cs:37-42`); the
        // next frame pushes the snapped 1 so the monolith row is visible.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(
            (driver.latest_filter_strength - 1.0).abs() < 1e-6,
            "monolith row after the shake wins, got {}",
            driver.latest_filter_strength
        );
    }

    /// c1074: the scanned `noir_monolith` metric activates `Filters.Scene["Noir"]`
    /// between Graveyard and WaterDistortion (`SceneState.cs:124-129`) and the
    /// ported `FilterNoir` pass joins the chain.
    #[test]
    fn noir_monolith_activates_noir() {
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        metrics.noir_monolith = true;
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver.board.is_active(FilterId::Noir));
        // `Filter.Activate` latches `_globalOpacity` 0 (`Filter.cs:37-42`): the
        // pass is visible from the frame after activation.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver
            .chain(false)
            .iter()
            .any(|p| p.pass == tr_render::PassId::NOIR));
    }

    /// c1065/c1067-c1071: the Sepia/Noir/CRT/Test2 monolith rows activate
    /// from the scanned metrics or the worn-item `PerspectivePlayer` shader
    /// flags (`SceneState.cs:111-128`).
    #[test]
    fn monolith_story_filters_and_player_shader_flags_activate() {
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        metrics.crt_monolith = true;
        metrics.retro_monolith = true;
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        inputs.only_dont_starve_world = true;
        inputs.vortex_monolith_shader = true;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver.board.is_active(FilterId::Crt));
        assert!(driver.board.is_active(FilterId::Test2));
        // `onlyDontStarveWorld ^ (dontStarveShader || RadioThingMonolith)`.
        assert!(driver.board.is_active(FilterId::Sepia));
        // `(!flag4 && ActiveMonolithType == 0) || vortexMonolithShader`.
        assert!(driver.minitower_rows[0].active);
        // The XOR flips off once the Radio Thing monolith is nearby.
        metrics.radio_thing_monolith = true;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(!driver.board.is_active(FilterId::Sepia));
    }

    /// c1080/c1081/c1082: `uScreenResolution` divides by the 1/128-quantised
    /// `RenderZoom` (`SpriteViewMatrix.cs:149-154`, banker's rounding).
    #[test]
    fn base_params_snaps_render_zoom_to_128ths() {
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.zoom = 1.02; // raw 1.02 -> 131/128 = 1.0234375
        let params = FilterDriver::base_params(&inputs);
        let snapped = 131.0_f32 / 128.0;
        assert!(
            (params.screen_resolution[0] - 1280.0 / snapped).abs() < 1e-3,
            "got {}",
            params.screen_resolution[0]
        );
        assert!((params.screen_resolution[1] - 720.0 / snapped).abs() < 1e-3);
    }

    /// c1085-c1089: the Graveyard shader writes sit inside
    /// `if (Filters.Scene["Graveyard"].IsActive())` (`SceneState.cs:132-139`);
    /// after the deactivate edge the last active-frame `(progress, target_pos,
    /// intensity)` persist through the opacity fade (`Filter.cs:44-47`,
    /// `FilterManager.cs:109-116`).
    #[test]
    fn graveyard_fade_out_replays_last_active_shader_values() {
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        state.graveyard_visual_intensity = 1.0;
        inputs.skip_transitions = true;
        // Activation/skip frame: `_globalOpacity` latched 0, nothing drawn yet.
        assert!(driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .is_none());
        inputs.skip_transitions = false;
        let active = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("graveyard visible after the latched fade");
        assert!((active.progress - 0.75).abs() < 1e-6, "Lerp(0, 0.75, 1.0)");
        assert_eq!(active.target_pos, [1600.0, 400.0], "UseTargetPosition(Center)");
        assert_eq!(active.intensity, 1.2, "UseIntensity(1.2)");

        // The intensity reaches 0 (`SceneState.cs:124`) and the camera moves:
        // the filter deactivates, and the fade replays the frozen triple.
        state.graveyard_visual_intensity = 0.0;
        metrics.center = [2400.0, 900.0];
        let fading = driver
            .apply_visuals(&metrics, &mut state, &inputs)
            .expect("visible on the frame it deactivates");
        assert!(!driver.board.is_active(FilterId::Graveyard));
        assert!((fading.progress - 0.75).abs() < 1e-6, "frozen progress");
        assert_eq!(fading.target_pos, [1600.0, 400.0], "frozen target");
        assert_eq!(fading.intensity, 1.2, "frozen intensity");
    }

    /// c1049: `OverlayManager.Draw` walks the High-priority list in
    /// activation order (`OverlayManager.cs:47,90-112`), so a storm overlay
    /// activated during another overlay's fade draws after it.
    #[test]
    fn storm_overlay_passes_follow_activation_order() {
        let overlay_only = |driver: &FilterDriver| -> Vec<PassId> {
            driver
                .chain(false)
                .iter()
                .map(|p| p.pass)
                .filter(|p| {
                    *p == PassId::SANDSTORM_BACKGROUND || *p == PassId::BLIZZARD_BACKGROUND
                })
                .collect()
        };

        // Blizzard activates first, Sandstorm during the crossfade:
        // C# draws [Blizzard, Sandstorm].
        let mut metrics = SceneMetrics::new();
        metrics.zone_rain = true;
        metrics.zone_snow = true;
        let mut storm = Sandstorm::new();
        storm.force_severity(0.8);
        let mut state = SceneState::new();
        state.outside_weather_effect_intensity = 0.0;
        let mut inputs = inputs_with(&storm);
        inputs.cloud_alpha = 0.5;
        inputs.bg_style = 2;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        inputs.skip_transitions = true;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        inputs.skip_transitions = false;
        assert!(driver.blizzard_overlay.is_some());
        assert!(driver.sandstorm_overlay.is_none());
        metrics.zone_desert = true;
        metrics.zone_sandstorm = true;
        metrics.surface_atmospherics = true;
        driver.apply_visuals(&metrics, &mut state, &inputs); // Sandstorm activates
        driver.apply_visuals(&metrics, &mut state, &inputs); // its overlay fades in
        assert!(driver.blizzard_overlay.is_some() && driver.sandstorm_overlay.is_some());
        assert_eq!(
            overlay_only(&driver),
            vec![PassId::BLIZZARD_BACKGROUND, PassId::SANDSTORM_BACKGROUND],
            "later-activated Sandstorm draws on top (`OverlayManager.Draw`)"
        );

        // The reverse activation draws [Sandstorm, Blizzard].
        let mut metrics = SceneMetrics::new();
        metrics.zone_desert = true;
        metrics.zone_sandstorm = true;
        metrics.surface_atmospherics = true;
        let mut state = SceneState::new();
        state.outside_weather_effect_intensity = 0.0;
        let mut inputs = inputs_with(&storm);
        inputs.cloud_alpha = 0.5;
        inputs.bg_style = 2;
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        inputs.skip_transitions = true;
        driver.apply_visuals(&metrics, &mut state, &inputs);
        inputs.skip_transitions = false;
        metrics.zone_rain = true;
        metrics.zone_snow = true;
        driver.apply_visuals(&metrics, &mut state, &inputs); // Blizzard activates
        driver.apply_visuals(&metrics, &mut state, &inputs); // its overlay fades in
        assert!(driver.blizzard_overlay.is_some() && driver.sandstorm_overlay.is_some());
        assert_eq!(
            overlay_only(&driver),
            vec![PassId::SANDSTORM_BACKGROUND, PassId::BLIZZARD_BACKGROUND],
            "later-activated Blizzard draws on top (`OverlayManager.Draw`)"
        );
    }

    /// c1044/c1046/c1047: `FilterManager.Update`/`EndCapture` only serve the
    /// last `_filterLimit` (16, `FilterManager.cs:15`) counted nodes of
    /// `_activeFilters`: `num > _activeFilterCount - _filterLimit`
    /// (`:100-108,161-164`). Nodes before that cut skip `Filter.Update`
    /// (global-opacity latch) and drain even while `Active` (`:109-116`), and
    /// their passes are skipped by `EndCapture`.
    #[test]
    fn c1044_filter_limit_window_gates_update_and_end_capture() {
        let mut driver = FilterDriver::new();
        // The coarse proxy slots keep `step_rows_and_prune`'s deactivation
        // mirror from clearing the rows' `Active` flags.
        for id in [FilterId::Tower, FilterId::MiniTower, FilterId::MoonLord] {
            driver.board.manage(id, true, true);
        }
        // 18 `_activeFilters` nodes (8 filters + 4 pillar + 4 mini-tower +
        // 2 FilterMoonLord rows). `activeFilterCount - filterLimit = 2`, so
        // the first two list nodes are outside the window.
        let filters = [
            FilterId::HeatDistortion,
            FilterId::BloodMoon,
            FilterId::Noir,
            FilterId::Sepia,
            FilterId::Graveyard,
            FilterId::Crt,
            FilterId::Test2,
            FilterId::WaterDistortion,
        ];
        for &id in &filters {
            driver.board.manage(id, true, true); // Active, Opacity 1, global 0
        }
        let mut order = vec![ActiveEntry::Filter(FilterId::HeatDistortion)];
        for i in 0..4 {
            driver.tower_rows[i].active = true;
            driver.tower_rows[i].opacity = 0.25;
            driver.tower_rows[i].global_opacity = if i == 0 { 0.0 } else { 0.25 };
            order.push(ActiveEntry::TowerRow(i));
        }
        for i in 0..4 {
            driver.minitower_rows[i].active = true;
            driver.minitower_rows[i].opacity = 0.25;
            order.push(ActiveEntry::MiniTowerRow(i));
        }
        for i in 0..2 {
            driver.moon_lord_rows[i].active = true;
            driver.moon_lord_rows[i].opacity = 0.25;
            order.push(ActiveEntry::MoonLordRow(i));
        }
        for &id in &filters[1..] {
            order.push(ActiveEntry::Filter(id));
        }
        driver.active_order = order;
        // Window boundary: positions 0,1 out (`num` 1,2 <= 18 - 16); 2..=17 in.
        assert!(!driver.in_window(0));
        assert!(!driver.in_window(1));
        assert!(driver.in_window(2));
        assert!(driver.in_window(17));

        let window = driver.update_window(0.25);
        driver.sync_window(&window);
        driver.board.update(0.25);
        driver.step_rows_and_prune(0.25, &window);

        // HeatDistortion (pos 0): `Filter.Update` skipped -> global opacity
        // stays 0 and Opacity drains from the snapped 1 to 0.75.
        assert_eq!(driver.board.opacity(FilterId::HeatDistortion), 0.0);
        assert!((driver.board.state_opacity(FilterId::HeatDistortion) - 0.75).abs() < 1e-6);
        // In-window filter (pos 11): latches global opacity 1 and stays 1.
        assert_eq!(driver.board.opacity(FilterId::BloodMoon), 1.0);
        assert_eq!(driver.board.state_opacity(FilterId::BloodMoon), 1.0);
        // TowerRow(0) (pos 1, out): drains 0.25 -> 0, global latch frozen at 0.
        assert_eq!(driver.tower_rows[0].opacity, 0.0);
        assert_eq!(driver.tower_rows[0].global_opacity, 0.0);
        // TowerRow(1) (pos 2, in): ramps 0.25 -> 0.5 and latches 0.25.
        assert!((driver.tower_rows[1].opacity - 0.5).abs() < 1e-6);
        assert!((driver.tower_rows[1].global_opacity - 0.25).abs() < 1e-6);

        // EndCapture gate (`FilterManager.cs:161-164`): the out-of-window heat
        // pass is skipped even though its uniform exists; the in-window
        // WaterDistortion node still applies.
        driver.heat = Some(FilterParams {
            pass_index: PassId::HEAT_DISTORTION.0,
            ..FilterParams::NEUTRAL
        });
        driver.water = Some(FilterParams {
            pass_index: PassId::WATER_DISTORTION.0,
            ..FilterParams::NEUTRAL
        });
        let passes: Vec<u32> = driver.chain(true).iter().map(|p| p.pass.0).collect();
        assert!(
            !passes.contains(&PassId::HEAT_DISTORTION.0),
            "heat is outside the window"
        );
        assert!(
            passes.contains(&PassId::WATER_DISTORTION.0),
            "water is inside the window"
        );

        // <= 16 counted nodes: the whole list is inside the window.
        driver.active_order.truncate(16);
        assert!(driver.in_window(0));
        assert!(driver.in_window(15));
    }

    /// A07-0016: the DD2 crystal filters are driven by the 672 defeat marker
    /// (`Projectile.cs:36955-37022`) and the winning Eternia crystal's draw
    /// (`Main.cs:24501-24515`); their passes/uniforms reach the chain and
    /// deactivation drains them to invisible.
    #[test]
    fn a07_0016_crystal_filters_activate_and_emit_params() {
        let metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.dd2_ongoing = true;
        inputs.crystal_destruction = Some(CrystalDestructionInput {
            state: 0,
            local_ai0: 60.0,
            center: [100.0, 200.0],
        });
        let mut driver = FilterDriver::new();
        driver.use_heat_distortion = false;
        driver.wave_quality = 0;
        // Activation frame: `Filter.Activate` latches global opacity 0
        // (`Filter.cs:37-42`), so nothing applies yet.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert!(driver.board.is_active(FilterId::CrystalDestructionColor));
        assert!(driver.board.is_active(FilterId::CrystalDestructionVortex));
        assert!(!driver
            .chain(false)
            .iter()
            .any(|p| p.pass == PassId::CRYSTAL_DESTRUCTION_COLOR));

        // Next frame: `Filters.Scene.Update` latches the previous opacity and
        // steps the 1/s ramp (`FilterManager.cs:103-116`); after A07-0039 the
        // tail runs after that head, so the render opacity is non-zero on the
        // third call. State 0, `localAI[0]` 60: `num1017 = min(1, 60/120) = 0.5`.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let passes = driver.chain(false);
        let color = passes
            .iter()
            .find(|p| p.pass == PassId::CRYSTAL_DESTRUCTION_COLOR)
            .expect("CrystalDestructionColor visible");
        let vortex = passes
            .iter()
            .find(|p| p.pass == PassId::CRYSTAL_DESTRUCTION_VORTEX)
            .expect("CrystalDestructionVortex visible");
        assert_eq!(color.params.color, [1.0, 0.0, 0.75, 0.0]);
        assert!((color.params.intensity - 0.5).abs() < 1e-6);
        assert!((color.params.opacity - 0.8 * (1.0 / 60.0)).abs() < 1e-6);
        assert!((vortex.params.intensity - 1.0).abs() < 1e-6);
        assert_eq!(vortex.params.progress, 0.0);
        assert_eq!(vortex.params.target_pos, [100.0, 200.0]);

        // State 1 (`:36991-36994`): intensities pinned to 1 and 2.
        inputs.crystal_destruction = Some(CrystalDestructionInput {
            state: 1,
            local_ai0: 10.0,
            center: [110.0, 210.0],
        });
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let passes = driver.chain(false);
        let color = passes
            .iter()
            .find(|p| p.pass == PassId::CRYSTAL_DESTRUCTION_COLOR)
            .unwrap();
        let vortex = passes
            .iter()
            .find(|p| p.pass == PassId::CRYSTAL_DESTRUCTION_VORTEX)
            .unwrap();
        assert_eq!(color.params.intensity, 1.0);
        assert_eq!(vortex.params.intensity, 2.0);
        assert_eq!(vortex.params.progress, 0.0);
        assert_eq!(vortex.params.target_pos, [110.0, 210.0]);

        // State 2 (`:37004-37007`): vortex progress = (localAI[0]/300)*30,
        // target persists; `CrystalWin` (`Main.cs:24501-24515`) carries the
        // clamped progress and the crystal centre.
        inputs.crystal_destruction = Some(CrystalDestructionInput {
            state: 2,
            local_ai0: 150.0,
            center: [999.0, 999.0],
        });
        inputs.crystal_win = Some((0.5, [40.0, 50.0]));
        driver.apply_visuals(&metrics, &mut state, &inputs);
        driver.apply_visuals(&metrics, &mut state, &inputs);
        // CrystalWin activates on the first call; the third call latches dt
        // into its render opacity (same one-frame trail as the head/tail split).
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let passes = driver.chain(false);
        let vortex = passes
            .iter()
            .find(|p| p.pass == PassId::CRYSTAL_DESTRUCTION_VORTEX)
            .unwrap();
        assert_eq!(vortex.params.intensity, 2.0);
        assert!((vortex.params.progress - 15.0).abs() < 1e-6);
        assert_eq!(vortex.params.target_pos, [110.0, 210.0]);
        let win = passes
            .iter()
            .find(|p| p.pass == PassId::CRYSTAL_WIN)
            .expect("CrystalWin visible");
        assert_eq!(win.params.progress, 0.5);
        assert_eq!(win.params.target_pos, [40.0, 50.0]);

        // State 3 (`:37018-37022`): both destruction filters deactivate and
        // drain to invisible within ~1 s.
        inputs.crystal_destruction = Some(CrystalDestructionInput {
            state: 3,
            local_ai0: 0.0,
            center: [0.0, 0.0],
        });
        for _ in 0..70 {
            driver.apply_visuals(&metrics, &mut state, &inputs);
        }
        let passes = driver.chain(false);
        assert!(!passes
            .iter()
            .any(|p| p.pass == PassId::CRYSTAL_DESTRUCTION_COLOR));
        assert!(!passes
            .iter()
            .any(|p| p.pass == PassId::CRYSTAL_DESTRUCTION_VORTEX));
        assert!(!driver
            .active_order
            .contains(&ActiveEntry::Filter(FilterId::CrystalDestructionColor)));
        assert!(!driver
            .active_order
            .contains(&ActiveEntry::Filter(FilterId::CrystalDestructionVortex)));

        // `DD2Event.UpdateTime` (`DD2Event.cs:197-202`): `!Ongoing`
        // deactivates CrystalWin too.
        inputs.crystal_destruction = None;
        inputs.dd2_ongoing = false;
        for _ in 0..70 {
            driver.apply_visuals(&metrics, &mut state, &inputs);
        }
        assert!(!driver.board.is_active(FilterId::CrystalWin));
        assert!(!driver
            .chain(false)
            .iter()
            .any(|p| p.pass == PassId::CRYSTAL_WIN));
    }

    /// A07-0144: `OverlayManager.OnActivate` (`OverlayManager.cs:40-47`)
    /// switches every already-listed overlay of the same priority to FadeOut
    /// when a new one activates.
    #[test]
    fn a07_0144_overlay_activation_fades_out_previous_overlay() {
        let mut driver = FilterDriver::new();
        driver.manage_overlay(FilterId::SandstormOverlay, true, true);
        assert!(driver.board.is_active(FilterId::SandstormOverlay));
        // Activating Blizzard while Sandstorm is active: Sandstorm -> FadeOut.
        driver.manage_overlay(FilterId::BlizzardOverlay, true, true);
        assert_eq!(
            driver.overlay_order,
            vec![FilterId::SandstormOverlay, FilterId::BlizzardOverlay]
        );
        driver.board.update(0.25);
        assert!(
            (driver.board.state_opacity(FilterId::SandstormOverlay) - 0.75).abs() < 1e-6,
            "old overlay fades out"
        );
        assert_eq!(
            driver.board.state_opacity(FilterId::BlizzardOverlay),
            1.0,
            "new overlay stays on"
        );
        // The old overlay drains to Inactive and leaves the list.
        for _ in 0..4 {
            driver.board.update(0.25);
        }
        assert!(!driver.board.is_active(FilterId::SandstormOverlay));
        driver.manage_overlay(FilterId::SandstormOverlay, false, false);
        assert_eq!(driver.overlay_order, vec![FilterId::BlizzardOverlay]);
    }

    /// A07-0145: `FilterManager.Update` decrements `_activeFilterCount`
    /// inline when a drained node leaves the list (`FilterManager.cs:117-124`),
    /// widening `num > _activeFilterCount - _filterLimit` (`:100-108`) for the
    /// nodes after it in the same walk.
    #[test]
    fn a07_0145_filter_window_uses_live_active_count_during_update() {
        let mut driver = FilterDriver::new();
        for id in [FilterId::Tower, FilterId::MiniTower, FilterId::MoonLord] {
            driver.board.manage(id, true, true);
        }
        // Position 0: an inactive filter whose opacity drains to 0 this tick
        // (`!Active && Opacity - dt <= 0`), so C# removes it inline and lowers
        // `_activeFilterCount` from 18 to 17.
        driver.board.manage(FilterId::HeatDistortion, true, true);
        driver.board.deactivate(FilterId::HeatDistortion);
        driver.board.update(0.99);
        assert!(!driver.board.is_active(FilterId::HeatDistortion));
        assert!((driver.board.state_opacity(FilterId::HeatDistortion) - 0.01).abs() < 1e-6);

        // 17 more counted nodes -> 18 total; static window: num 1, 2 outside
        // (`1+16 <= 18`, `2+16 <= 18`), num >= 3 inside.
        let filters = [
            FilterId::BloodMoon,
            FilterId::Noir,
            FilterId::Sepia,
            FilterId::Graveyard,
            FilterId::Crt,
            FilterId::Test2,
            FilterId::WaterDistortion,
        ];
        for &id in &filters {
            driver.board.manage(id, true, true); // Active, Opacity 1, global 0
        }
        driver.tower_rows[0].active = true;
        driver.tower_rows[0].opacity = 0.25;
        let mut order = vec![
            ActiveEntry::Filter(FilterId::HeatDistortion),
            ActiveEntry::TowerRow(0),
        ];
        for i in 1..4 {
            driver.tower_rows[i].active = true;
            driver.tower_rows[i].opacity = 0.25;
            order.push(ActiveEntry::TowerRow(i));
        }
        for i in 0..4 {
            driver.minitower_rows[i].active = true;
            driver.minitower_rows[i].opacity = 0.25;
            order.push(ActiveEntry::MiniTowerRow(i));
        }
        for i in 0..2 {
            driver.moon_lord_rows[i].active = true;
            driver.moon_lord_rows[i].opacity = 0.25;
            order.push(ActiveEntry::MoonLordRow(i));
        }
        for &id in &filters {
            order.push(ActiveEntry::Filter(id));
        }
        assert_eq!(order.len(), 18);
        driver.active_order = order;
        // The post-Update (EndCapture) window still sees both early nodes out.
        assert!(!driver.in_window(0));
        assert!(!driver.in_window(1));

        let window = driver.update_window(0.25);
        // Pos 0 is outside (and removed); pos 1 sees the lowered count (17):
        // `2 + 16 > 17` -> inside, unlike the static `2 + 16 <= 18`.
        assert!(!window[0]);
        assert!(window[1], "early removal widens the window for the next node");
        assert!(window[2]);
        driver.sync_window(&window);
        driver.board.update(0.25);
        driver.step_rows_and_prune(0.25, &window);

        // TowerRow(0) (pos 1) was in the window: ramps 0.25 -> 0.5, latches 0.25.
        assert!((driver.tower_rows[0].opacity - 0.5).abs() < 1e-6);
        assert!((driver.tower_rows[0].global_opacity - 0.25).abs() < 1e-6);
        // BloodMoon latches global opacity 1 and stays 1.
        assert_eq!(driver.board.state_opacity(FilterId::BloodMoon), 1.0);
        assert_eq!(driver.board.opacity(FilterId::BloodMoon), 1.0);
        // The drained HeatDistortion node left the list.
        assert!(!driver
            .active_order
            .contains(&ActiveEntry::Filter(FilterId::HeatDistortion)));
        assert_eq!(driver.active_order.len(), 17);
    }

    /// A07-0039 — `Filters.Scene.Update`/`Overlays.Scene.Update` (`Main.cs:17316-17317`)
    /// is the DoUpdate-head half: `update_filters_head` steps the board and
    /// latches `UseGlobalOpacity`, while `apply_visuals_tail` (the step-gated
    /// `SceneState.Update` → `ApplyVisuals` slot) only manages/rebuilds params
    /// and never advances an opacity on its own.
    #[test]
    fn a07_0039_filters_head_steps_and_tail_only_manages() {
        let mut metrics = SceneMetrics::new();
        metrics.center = [1600.0, 400.0];
        let mut state = SceneState::new();
        state.graveyard_visual_intensity = 1.0;
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        let mut driver = FilterDriver::new();
        // Activation/skip frame: manage only latches global opacity 0.
        assert!(
            driver
                .apply_visuals(&metrics, &mut state, &inputs)
                .is_none(),
            "activation frame draws no filter (`Filter.cs:37-42`)"
        );
        // The tail alone never steps `Filter.Update` / `_globalOpacity`.
        inputs.skip_transitions = false;
        assert!(
            driver
                .apply_visuals_tail(&metrics, &mut state, &inputs)
                .is_none(),
            "apply_visuals_tail does not step the board"
        );
        assert!(
            driver
                .apply_visuals_tail(&metrics, &mut state, &inputs)
                .is_none(),
            "still not stepped after a second tail-only call"
        );
        // The head steps the active filter; the tail then reports it visible.
        driver.update_filters_head(inputs.dt, inputs.wind_speed_current, true);
        let params = driver
            .apply_visuals_tail(&metrics, &mut state, &inputs)
            .expect("the head stepped the active filter");
        assert_eq!(params.pass_index, tr_render::PassId::GRAVEYARD.0);
        assert_eq!(params.opacity, 1.0);
    }

    /// A09-0327 / `Main.cs:63713-63725`: Draw's `gameMenu` block activates
    /// `Sepia` directly while a Don't Starve world generates and deactivates
    /// it once generation ends (the fade steps through `Filters.Scene.Update`).
    /// The port's menu never runs `SceneState.ApplyVisuals`, so
    /// `manage_menu_sepia` owns both the row and its uniform; the pass is
    /// emitted while active/fading and gone after the 1 s fade-out.
    #[test]
    fn a09_0327_menu_dont_starve_generation_toggles_sepia() {
        let mut driver = FilterDriver::new();
        // Not generating: the plain menu has no Sepia row.
        driver.manage_menu_sepia(false, 100.0, 200.0, 0.0, true, 13500.0, 0, false, false, 0);
        assert!(!driver.board.is_active(FilterId::Sepia));
        assert!(driver.chain(false).is_empty());

        // Don't Starve generation live: activate directly from Draw.
        let args = (100.0_f32, 200.0_f32, 0.0_f32, true, 13500.0_f64, 0, false, false, 0);
        driver.manage_menu_sepia(true, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, args.8);
        assert!(driver.board.is_active(FilterId::Sepia));
        assert!(driver
            .active_order
            .contains(&ActiveEntry::Filter(FilterId::Sepia)));
        // `Filter.Activate` latches `_globalOpacity` 0; two `Filters.Scene.Update`
        // steps bring the latched render opacity to 0.5 (one-frame trail).
        driver.update_filters_head(0.5, 0.0, true);
        driver.update_filters_head(0.5, 0.0, true);
        driver.manage_menu_sepia(true, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, args.8);
        let chain = driver.chain(false);
        let sepia = chain
            .iter()
            .find(|p| p.pass == tr_render::PassId::SEPIA)
            .expect("Sepia pass while generating");
        assert!((sepia.params.opacity - 0.5).abs() < 1e-6, "latched 0.5, got {}", sepia.params.opacity);
        let (color, intensity, progress) = tr_core::scene::sepia_shader_params(
            args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, args.8,
        );
        assert_eq!(sepia.params.color, [color[0], color[1], color[2], 0.0]);
        assert_eq!(sepia.params.intensity, intensity);
        assert_eq!(sepia.params.progress, progress);

        // Generation ended: Deactivate → the fade-out keeps the (rebuilt)
        // uniform until the row drains at 0 (`FilterManager.cs:109-124`).
        driver.manage_menu_sepia(false, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, args.8);
        assert!(!driver.board.is_active(FilterId::Sepia));
        driver.update_filters_head(0.25, 0.0, true);
        driver.manage_menu_sepia(false, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, args.8);
        assert!(
            driver.chain(false).iter().any(|p| p.pass == tr_render::PassId::SEPIA),
            "fade-out still renders the Sepia pass"
        );
        for _ in 0..3 {
            driver.update_filters_head(0.25, 0.0, true);
            driver.manage_menu_sepia(false, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, args.8);
        }
        assert!(driver.chain(false).is_empty(), "fade drained: no pass");
        assert!(!driver
            .active_order
            .contains(&ActiveEntry::Filter(FilterId::Sepia)));

        // Wiring: the menu Draw block reads the running job's resolved seed
        // flags (the sentinel menu world does not carry DONT_STARVE).
        let draw = include_str!("frame/draw.rs").replace("\r\n", "\n");
        assert!(draw.contains("filter_driver.manage_menu_sepia("));
        assert!(draw.contains("j.seed_flags\n                                    .contains(tr_core::seeds::SeedFlags::DONT_STARVE)"));
    }

    /// C0685/C0686: the filter update/tail/chain scratch buffers are reused
    /// across frames (no fresh `Vec` per frame) instead of allocating like the
    /// C# in-place `_activeFilters` walks (`FilterManager.cs:90-127,154-195`).
    #[test]
    fn a5_c0685_filter_scratch_buffers_are_reused() {
        let mut metrics = SceneMetrics::new();
        let mut state = SceneState::new();
        let storm = Sandstorm::new();
        let mut inputs = inputs_with(&storm);
        inputs.skip_transitions = true;
        state.graveyard_visual_intensity = 1.0;
        let mut driver = FilterDriver::new();
        driver.board.manage(FilterId::Graveyard, true, true);
        driver.active_order.push(ActiveEntry::Filter(FilterId::Graveyard));

        // update_window: caller-owned buffer reused via window_buf.
        let w1 = driver.update_window(0.25);
        assert_eq!(w1.len(), 1);
        assert!(w1[0]);
        let wptr = w1.as_ptr();
        let wcap = w1.capacity();
        driver.window_buf = w1;
        let w2 = driver.update_window(0.25);
        assert_eq!(w2.as_ptr(), wptr);
        assert_eq!(w2.capacity(), wcap);
        driver.window_buf = w2;

        // apply_visuals_tail: tint_ids_buf reused across frames.
        driver.apply_visuals(&metrics, &mut state, &inputs);
        let tptr = driver.tint_ids_buf.as_ptr();
        let tcap = driver.tint_ids_buf.capacity();
        assert!(tcap >= 1, "one visible tint id collected");
        driver.apply_visuals(&metrics, &mut state, &inputs);
        assert_eq!(driver.tint_ids_buf.as_ptr(), tptr);
        assert_eq!(driver.tint_ids_buf.capacity(), tcap);

        // chain_into rebuilds into a caller-owned pass buffer.
        let mut buf = Vec::new();
        driver.chain_into(false, &mut buf);
        assert_eq!(buf.len(), driver.chain(false).len());
        let bptr = buf.as_ptr();
        let bcap = buf.capacity();
        driver.chain_into(false, &mut buf);
        assert_eq!(buf.as_ptr(), bptr);
        assert_eq!(buf.capacity(), bcap);
    }
}
