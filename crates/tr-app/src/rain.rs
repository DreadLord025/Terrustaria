//! Rain: `Rain.MakeRain` / `Rain.Update` / `Main.DrawRain`.
//!
//! Weather follows the original's shape: a target intensity (`Main.maxRaining`) that
//! `cloudAlpha` ramps toward at `0.0005 * max(1, dayRate)` per 60 Hz tick, a countdown
//! that ends the event, and one drop per `MakeRain` spawn slot per tick with the
//! original fall velocity (`wind * 18, 14` px/tick). Drops are drawn rotated around
//! their top-left origin with the local light colour, and die on solid or wet tiles
//! (`Collision.SolidCollision`/`WetCollision`, `Rain.cs:120`) with a splash — the
//! gfx-quality-gated `Dust.NewDust(position - velocity, 2, 2, Dust.dustWater())`
//! recipe (`Rain.cs:123-133`, g67 `40128e5d` transplanted onto this branch's
//! verbatim core, `docs/research/83-weather-reconcile.md` §3) drained into the
//! App's shared `DustPool` (the d50 contract), the water-style splash family
//! (33/98..105/123/288) whose per-tick physics is the `Dust.cs:1909-1949` arm
//! in the shared `dust_physics::type_chain`. The ambient snowfall is NOT this
//! rig's: vanilla's `Main.snowing()`
//! (`Main.cs:13297-13386`) spawns `Dust` type 76 into the shared pool wherever the
//! scene metrics count snow tiles at the surface — `crate::snow` owns that spawn,
//! AI and draw (W4-d130); the old biome-gated flake approximation is retired.
//! W4-g11: the ambient flakes are the verbatim `Main.snowing()` port
//! (`main_dust.rs`, `Main.cs:13297-13386`) spawning type-76 dust into the shared
//! `DustPool` — the retired session-local `Snowflake` vector stand-in is gone
//! (the `:17513` slot runs once per `Main.Update` on the bare `Main.rand`, NOT
//! per rain tick; `world_sim::scene_scan::update_scene` owns the call).
//!
//! Since M1.4-BG-22 the event lifecycle is the vanilla `UpdateTime` rain section
//! (`Main.cs:66658-66787`) — the `ladyBugRainBoost` drain, the `rainTime` drain with
//! the strength-change roll while raining, and the ×5.75/×4.25/ladybug start rolls
//! with the `86400/dayRate` denominators plus `StartRain`/`ChangeRain`/`StopRain` —
//! driven once per 60 Hz world tick (`world_sim::weather::update_world_tick`); the
//! old session-local schedule is retired. Those event rolls belong to the named
//! `UpdateTime` stream (`using (SwapRandom("UpdateTime"))`, `Main.cs:18075-18077`):
//! the weather tick passes `app.rngs.stream(RngKey::UpdateTime)` through
//! `update_time_named` (a20-s10-1), and Rain's own splitmix serves only the drop
//! sim (the documented drop-stream deviation) and the legacy no-App test entry.
//!
//! Storms also thicken the cloud deck (`Background_112/113` layered behind the
//! mountains) and, above 0.65 intensity, throw random lightning flashes.
//! `TR_RAIN=<intensity>` pins the weather for screenshots; `TR_NO_WEATHER` disables
//! the scheduler.
//!
//! M5-SEED-2 / E3-10: the two lightning micro seeds
//! (`moreLightning`/`noLightning`, `WorldGen.cs:580-586`) gate
//! `WorldGen.SpawnStormLightning` (`WorldGen.cs:71864-71884`), NOT the
//! ambient `Main.UpdateWeather` chain [`Rain::thunder_step`] ports. That
//! seed chain's port stand-in lives in `storm_lightning.rs` (not called from
//! production); the ambient chain is gated only on `Main.IsItStorming` (and
//! the graveyard arm), per `Main.cs:60416-60467`. Deferred with the separate
//! chain: the thunder-bolt projectile arms (`Projectile.cs:12776`'s `1090`
//! heal/colour pair, `:14823`'s `1091` colour and `:39871`'s
//! `!Main.moreLightningSeed && Main.noLightningSeed` skip) — the port spawns
//! no thunder-bolt projectile, so those three arms have no seam yet.

use glam::Vec2;
use tr_core::UnifiedRandom;
use tr_core::World;
use tr_core::lighting::LightMap;
use tr_core::tiledata as td;
use tr_render::sprite::SpriteRenderer;

use crate::assets;

/// `Main.maxRain` (`Main.cs:1148`).
const MAX_DROPS: usize = 750;
const TICKS_PER_SEC: f32 = 60.0;
/// `cloudAlpha` change per tick while raining (vanilla `0.0005 * dayRate`).
const RAMP_PER_TICK: f32 = 0.0005;
/// The `cloudBGAlpha` ramp step (`Main.cs:61029/61037`) — the C# moves it by
/// `0.0005f * dayRate` per DRAW inside `DrawSurfaceBG`'s surface gate, toward
/// 1 while `cloudBGActive > 0f` and toward 0 otherwise; the port runs it in
/// [`Rain::cloud_bg_draw_step`] at the draw head (W4-g69 deviation fix — the
/// retired session schedule's 10×-per-tick intensity chase is gone).
const CLOUD_BG_RAMP_PER_DRAW: f32 = 0.0005;
const DROP_W: f32 = 2.0;
const DROP_H: f32 = 40.0;

#[derive(Clone, Copy, Debug, Default)]
struct Drop {
    active: bool,
    pos: Vec2,
    vel: Vec2,
    scale: f32,
    rot: f32,
    /// Rain frame type (`waterStyle * 3 + rand(3)`, `Rain.cs:210`).
    kind: u8,
}

/// One `WaterfallManager.TrySparkling` particle: `Dust.NewDust(..., 43, ...)`
/// with the velocity zeroed (`WaterfallManager.cs:1061-1062`), drawn from the
/// `Dust` sheet's frame 43. The fields mirror `Dust`'s type-43 state so the
/// `Dust.cs:1477-1523` AI and the `GetAlpha` chain (`:2502-2810`) run
/// verbatim: `alpha` is the C# fade counter (0 opaque, 255 invisible), NOT an
/// opacity multiplier.
#[derive(Clone, Copy, Debug)]
struct Sparkle {
    pos: Vec2,
    /// `Dust.scale` — grows 0.09/tick until 1 (`alpha` then snaps to 255),
    /// then shrinks while the dust survives on its light emission.
    scale: f32,
    /// `Dust.alpha` (`Dust.cs:170` pass-through; TrySparkling passes 254).
    alpha: f32,
    /// `Dust.rotation` (`Dust.cs:1479`: `+= 0.1 * scale` per tick).
    rotation: f32,
    /// `Dust.frame.Y` — `10 * Main.rand.Next(3)` at spawn (`Dust.cs:175`).
    frame_y: u8,
}

pub struct Rain {
    /// `Main.cloudAlpha`: current visible intensity, 0..~1.5.
    intensity: f32,
    /// `Main.maxRaining`: intensity the event ramps toward.
    target: f32,
    /// `Main.oldMaxRaining` (`Main.cs:1300`, static initial 0): the previous
    /// `UpdateTime`'s `maxRaining` sample, kept across ticks so an outside
    /// change (creative rain power, debug) is detected on the next
    /// `Main.UpdateTime` (`Main.cs:66789-66796`).
    old_max_raining: f32,
    raining: bool,
    /// `Main.rainTime`: ticks left in the current event (`Main.cs:66710` drains it
    /// by `dayRate` per world tick); 0 outside an event.
    rain_time: i32,
    /// `FreezeRainPower.Enabled` (`CreativePowers.cs:1507-1538`): the world
    /// tick copies the power in per step (`Main.cs:66702`/`:66730` read the
    /// manager live; the port snapshots like the other cross-system inputs).
    freeze_rain: bool,
    /// `Main.ladyBugRainBoost` (`Main.cs:66669-66672`): the ladybug-death rain
    /// window, drained by `dayRate` per tick and gating the third start arm
    /// (`Main.cs:66757`). The setter side (M4 ladybug deaths) is not ported — the
    /// field is inert until then.
    lady_bug_rain_boost: i32,
    /// TR_NO_WEATHER: the port's scheduler switch — with it the C#-shaped rolls
    /// never run (the retired session schedule honoured the same switch).
    calm: bool,
    /// `Main.cloudBGAlpha`: storm cloud-bank opacity, 0..1 - ramped per draw
    /// by [Rain::cloud_bg_draw_step] (`Main.cs:61027-61042`, W4-g69).
    cloud_bg: f32,
    /// `Main.lightning`: the flash brightness ramping up via `lightningSpeed`
    /// and decaying via `lightningDecay`, 0..1.
    flash: f32,
    /// `Main.thunderDelay`: ticks until the thunder sound.
    thunder_delay: i32,
    /// `Main.thunderDistance`: the thunder sound's world offset.
    thunder_distance: i32,
    /// `Main.lightningSpeed`: the flash rise rate.
    lightning_speed: f32,
    /// `Main.lightningDecay`: the flash fall rate.
    lightning_decay: f32,
    /// Pending extra `Lighting.LightTiles` calls queued by `Main.UpdateWeather`'s
    /// lightning arm (`Main.cs:60407-60408` rise, `:60413-60414` decay): each
    /// tick with an active flash calls `LightTiles` twice. Drained by the modern
    /// light-cycle emulation (`app/frame/draw.rs`, A06-0020).
    lightning_light_steps: u32,
    /// `Main.thunderSkipSound` (`Main.cs:60361`): set by `NewLightning`'s
    /// `skipSound` parameter, read by the strike cue gate (`:60393`).
    thunder_skip_sound: bool,
    /// `Main.rain` — the 750-slot pool (`Main.cs:1148`): slot order IS the
    /// `DrawRain`/`Update` walk order and `NewRain` takes the first inactive
    /// slot (`Rain.cs:192-199`), so the pool keeps fixed slots, never compacts.
    drops: Vec<Drop>,
    sparkles: Vec<Sparkle>,
    /// F-13 (deep_worldsim) — the C#'s `Rain.NewRain`/`Rain.Update` draw the
    /// bare `Main.rand` stream (`Rain.cs:56-57,123,162-165,207-210`). The
    /// production entry points route the drop machine and the splash pool
    /// rolls onto that shared stream (`update_with_rng` /
    /// `new_rain_forced` are handed `app.rngs.global()` /
    /// `app.rngs.stream(UpdatePlayers)`); this private `UnifiedRandom` is
    /// only the legacy no-App entry's fallback (`update`, `update_drops`,
    /// `EventRng::None`). The generator IS the C#
    /// `Terraria.Utilities.UnifiedRandom` (`UnifiedRandom.cs:28-89`), so
    /// `range`/`rand01`/the `DustRng` seam produce the C# values draw-for-draw
    /// from the same state.
    rng: tr_core::UnifiedRandom,
    forced: Option<f32>,
    accum: f32,
    /// `FocusHelper.AllowRain` (`FocusHelper.cs:57` = `GameplayActive` =
    /// `IsSelectedApplication && !Main.gamePaused`): the spawn gate
    /// (`Main.cs:17495`) and every active drop's `Update` inside `DrawRain`
    /// (`Main.cs:39868-39871`) sit behind it. Default `true` (the world-tick
    /// tests drive the drop sim without a window); `world_sim/weather.rs::
    /// update_rain` snapshots the live predicate through
    /// [`Rain::set_allow_rain`] once per frame. Two separate C# methods read
    /// the same property, hence the setter rather than a per-call argument.
    allow_rain: bool,
}

/// The cross-system inputs of the vanilla lightning chain
/// (`Main.UpdateWeather`, `Main.cs:60418-60467`): the vanilla reads them
/// from Main statics.
#[derive(Clone, Copy)]
pub struct ThunderInputs {
    /// `Main.IsItStorming` (the Wind sticky flag).
    pub storming: bool,
    /// `Main.windSpeedTarget` (the tier thresholds 0.5/0.6/0.7).
    pub wind_target: f32,
    /// `Main.maxRaining` (the tier thresholds 0.6/0.7/0.8).
    pub max_raining: f32,
    /// `Main.atmo == 1f` — the atmosphere factor reached the surface band.
    pub atmo: f32,
    /// `SceneMetrics.TileCenter.Y < Main.rockLayer`.
    pub above_rock_layer: bool,
    /// `Main.GraveyardVisualIntensity` (the >= 0.9 graveyard strikes).
    pub graveyard_intensity: f32,
    /// `Main.shimmerAlpha` (mutes `NewLightning`).
    pub shimmer_alpha: f32,
    /// `Main.thunderSkipSound` (`Main.cs:60361`): the strike's cue is
    /// skipped. Only `NewLightning(instant: true, skipSound: true)`
    /// (`ParticleOrchestrator.cs:1043`, unported) sets it, so it stays false
    /// in the port — carried here because the strike gate reads it.
    pub thunder_skip_sound: bool,
    /// `FocusHelper.UpdateBackgroundThunder` (`FocusHelper.cs:73-83`):
    /// `true` while the game is the selected application, else
    /// `Main.SettingPlayWhenUnfocused`. The strike's cue is gated on it
    /// (`Main.cs:60375/60393`); the caller gathers
    /// `window_focused || settings.play_when_unfocused` (`world_sim/weather.rs`).
    pub update_background_thunder: bool,
    /// `Main.SceneMetrics.Center` (`Main.cs:60381`): the strike's origin.
    pub scene_center: [f32; 2],
    /// `Main.worldSurface * 16` (`Main.cs:60388`'s `num2`): the strike's y
    /// clamp.
    pub world_surface_px: f32,
    /// E3-9: `Main.FlashyEffectsWorld` — the "Thunder Effects" setting. The
    /// whole `NewLightning` body is gated on it (`Main.cs:60344`).
    pub flashy_effects_world: bool,
    /// E3-9: `Main.remixWorld` — the storm-arm else-if appends
    /// `!Main.remixWorld` (`Main.cs:60416`).
    pub remix_world: bool,
}

impl Default for ThunderInputs {
    fn default() -> Self {
        // The C# defaults: `FlashyEffectsWorld` true, `remixWorld` false, the
        // strike cue enabled. Tests that pin the chain start from a classic
        // world.
        Self {
            storming: false,
            wind_target: 0.0,
            max_raining: 0.0,
            atmo: 0.0,
            above_rock_layer: false,
            graveyard_intensity: 0.0,
            shimmer_alpha: 0.0,
            thunder_skip_sound: false,
            update_background_thunder: true,
            scene_center: [0.0, 0.0],
            world_surface_px: 0.0,
            flashy_effects_world: true,
            remix_world: false,
        }
    }
}

/// One thunder strike cue (`Main.cs:60376-60397`), produced by
/// [`Rain::thunder_step`] and played by the weather tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThunderStrike {
    /// The `Sounds/Thunder_<0..5>` cue family (`LegacySoundPlayer.cs:454`).
    pub cue: &'static str,
    /// The picked `SoundInstanceThunder` slot (`LegacySoundPlayer.cs:455`'s
    /// `num12`, re-rolled while playing) — the engine's sink to replace.
    pub slot: u32,
    /// The strike position in world pixels (already the C#'s `(int)` cast).
    pub x: f32,
    pub y: f32,
    /// `Main.rand.Next(-10, 11) * 0.01` (`LegacySoundPlayer.cs:471`): the
    /// instance pitch jitter, in XNA octaves — the engine applies it as a
    /// playback-rate resample (`2^pitch`).
    pub pitch: f32,
}

/// The per-tick `Main` statics `MakeRain`/`NewRain`/`Rain.Update` read
/// (`Rain.cs:30-133`): the port gathers them once per frame in
/// `world_sim::weather::update_rain` — vanilla reads them live inside the
/// spawn/draw, the values are constant across one frame.
#[derive(Clone, Copy, Debug)]
pub struct RainInputs {
    /// `Main.screenPosition` — the view's world-px CENTRE (the port's camera).
    pub camera: Vec2,
    /// `Main.screenWidth`/`screenHeight` — the UI size.
    pub screen: Vec2,
    /// The view zoom (the port draws at `zoom` inside the same pixels).
    pub zoom: f32,
    /// `Main.dayRate` — the visual-ramp scale.
    pub day_rate: i32,
    /// `Main.windSpeedCurrent` — the live wind (`Rain.cs:56/96`).
    pub wind_speed_current: f32,
    /// `Main.player[Main.myPlayer].velocity` — the spawn-window shaping
    /// (`Rain.cs:49-59`); zero when no player exists.
    pub player_velocity: Vec2,
    /// `Main.shimmerAlpha` (`Rain.cs:32`).
    pub shimmer_alpha: f32,
    /// `Main.atmo` (`Rain.cs:182-186`).
    pub atmo: f32,
    /// `Main.SceneMetrics.SnowTileCount` (`Rain.cs:184`).
    pub snow_tile_count: i32,
    /// `WorldGen.Skyblock.lowTiles` — the `SnowTileThreshold` skyblock arm
    /// (`SceneMetrics.cs:154-163`: 300 low-tiles / 1500 normal). The port
    /// gathers `World.skyblock_low_tiles` here (g67 `f8c4b659` fold,
    /// research/134 R5 — adapted to the `RainInputs` seam).
    pub skyblock_low_tiles: bool,
    /// `Main.SceneMetrics.ZoneRain` (`Rain.cs:32`).
    pub zone_rain: bool,
    /// `Main.waterStyle` (`Rain.cs:165/210` — the frame type).
    pub water_style: u32,
    /// `NPC.AnyDanger(quickBossNPCCheck: true)` (`Rain.cs:39-47`).
    pub any_danger: bool,
    /// `Main.gfxQuality` (`Rain.cs:123/179-183`).
    pub gfx_quality: f32,
    /// `Main.remixWorld` (`Rain.cs:86/113-119`).
    pub remix_world: bool,
    /// `Main.gameMenu` (`Rain.cs:32/86/106-112`, g67b `d2dd8989` fold): the
    /// `Rain.Update` kill-only arm (+2000, no gate roll, no splash) and the
    /// `MakeRain` early-out (`Rain.cs:32`; the `:86` gameMenu disjunct is
    /// dead). C#-faithful menu predicate — an in-world keyboard overlay
    /// (`FrontScreen::Keyboard` chest/sign/debug tail) is `Main.InGameUI`,
    /// NOT a menu, so it does not set this flag.
    pub game_menu: bool,
    /// `Main.netMode == 2` (host/server role, `NetRole::Host`): `MakeRain`
    /// returns immediately on the host (`Rain.cs:32`), while `Rain.Update`
    /// (`DrawRain`) still runs for its drops.
    pub is_host_netmode2: bool,
}

/// The event-roll source (`a20-s10-1`): `Some` is the named `UpdateTime`
/// stream the C# draws from inside `using (SwapRandom("UpdateTime"))`
/// (`Main.cs:18075-18077`) — there is no `Main.rand` read in
/// `Main.UpdateTime`. `None` is Rain's own splitmix, the legacy entry the
/// signal tests pin (they run `update_time` without an `App`).
type EventRng<'a> = Option<&'a mut UnifiedRandom>;

/// `Random.Next(min, max)` from the event source; one `Sample()` per call on
/// both paths, so the draw COUNT never depends on which stream is wired.
fn event_range(ev: &mut EventRng<'_>, rain: &mut Rain, lo: u32, hi: u32) -> u32 {
    match ev {
        Some(rng) => rng.next_range(lo as i32, hi as i32) as u32,
        None => rain.range(lo, hi),
    }
}

/// Bridges the event source into [`tr_core::loot::DropRng`] for `Luck.RollLuck`
/// (`Main.cs:66487`): `Random.Next(min,max)` / `NextFloat()` semantics over
/// the named stream (or Rain's `range`/`rand01` on the legacy path).
struct EventLoot<'a, 'b> {
    ev: &'a mut EventRng<'b>,
    rain: &'a mut Rain,
}

impl tr_core::loot::DropRng for EventLoot<'_, '_> {
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        event_range(&mut *self.ev, self.rain, min.max(0) as u32, max.max(0) as u32) as i32
    }
    fn next_float(&mut self) -> f32 {
        match self.ev {
            Some(rng) => rng.next_float(),
            None => self.rain.rand01(),
        }
    }
}

impl Rain {
    pub fn new(seed: u64) -> Self {
        let forced = crate::env::rain_forced().map(|v| v.clamp(0.0, 1.75));
        let start_calm = crate::env::no_weather();
        Self::with_forced(seed, forced, start_calm)
    }

    /// The injectable constructor (a test hook, not a behaviour — the
    /// world-tick tests pin `max_raining` through it; scene_scan precedent).
    pub(crate) fn with_forced(seed: u64, forced: Option<f32>, start_calm: bool) -> Self {
        let rng = tr_core::UnifiedRandom::new(seed as i32);
        Self {
            intensity: 0.0,
            target: 0.0,
            old_max_raining: 0.0,
            raining: false,
            rain_time: 0,
            freeze_rain: false,
            lady_bug_rain_boost: 0,
            calm: start_calm,
            cloud_bg: 0.0,
            flash: 0.0,
            thunder_delay: 0,
            thunder_distance: 0,
            lightning_speed: 0.0,
            // `Main.cs:2687`: `private static float lightningDecay = 1f;`.
            lightning_decay: 1.0,
            lightning_light_steps: 0,
            thunder_skip_sound: false,
            drops: vec![Drop::default(); MAX_DROPS],
            sparkles: Vec::with_capacity(64),
            rng,
            forced,
            accum: 0.0,
            allow_rain: true,
        }
    }

    /// `Main.maxRaining`: the intensity the event ramps toward (the
    /// WaterDistortion rain term reads it, `SceneState.cs:129`).
    pub fn max_raining(&self) -> f32 {
        self.target
    }

    /// `Main.oldMaxRaining` (`Main.cs:1300`), the persistent previous-tick
    /// sample the `Main.cs:66789-66796` change check compares against.
    pub(crate) fn old_max_raining(&self) -> f32 {
        self.old_max_raining
    }

    pub(crate) fn set_old_max_raining(&mut self, value: f32) {
        self.old_max_raining = value;
    }

    /// `Main.cs:66669-66672`: the `ladyBugRainBoost` head drain — runs for
    /// every role, BEFORE the `:66682` net/menu gate, so a `netMode == 1`
    /// client drains too. `Rain::update_time_inner`'s legacy `update_time`
    /// entry keeps its own drain; the weather tick calls this once per
    /// `UpdateTime` ahead of `update_time_named` (which skips it).
    pub(crate) fn drain_lady_bug_boost(&mut self, day_rate: i32) {
        if self.lady_bug_rain_boost > 0 {
            self.lady_bug_rain_boost -= day_rate;
        }
    }

    /// `Main.cloudAlpha` clamped to the range the sky tint uses.
    pub fn visual_alpha(&self) -> f32 {
        self.intensity.clamp(0.0, 1.0)
    }

    /// `Main.cloudAlpha` RAW - the cloud spawn/kill gates read the unclamped
    /// intensity (`Cloud.cs:116,128-136`; W4-g69); the
    /// snowfall's intensity/budget reads it too (`Main.cs:13309-13314`).
    pub fn raw_alpha(&self) -> f32 {
        self.intensity
    }

    /// The d130-name alias of [Self::raw_alpha] (batch-K compose: the
    /// snow/scene feeds keep the d130 accessor name).
    pub fn cloud_alpha(&self) -> f32 {
        self.intensity
    }

    /// `Main.cs:17461-17464`: `if (netMode == 2) { cloudAlpha = maxRaining; }`
    /// — the host (`netMode == 2`) snaps its visible cloud intensity to the
    /// event target right after `UpdateWindyDayState` every update (the
    /// draw-half `cloudAlpha` ramp only runs on a client; c1892).
    pub(crate) fn snap_cloud_alpha_to_max_raining(&mut self) {
        self.intensity = self.target;
    }

    /// `Main.lightning` (`Main.cs:2685`): the flash brightness the sky tint's
    /// lerp-to-white reads (`SetBackColor`, `:65624-65633`). W4-g70 lane 8.
    pub fn flash(&self) -> f32 {
        self.flash
    }

    /// Drains the pending extra `Lighting.LightTiles` calls queued by the
    /// lightning arms of `Main.UpdateWeather` (`Main.cs:60407-60414`, A06-0020):
    /// two per tick while the flash rises or decays.
    pub(crate) fn take_lightning_light_steps(&mut self) -> u32 {
        std::mem::take(&mut self.lightning_light_steps)
    }

    /// `Main.cloudAlpha` RAW (W4-g11): `Main.snowing()`'s formulas read the
    /// unclamped value (`Main.cs:13309-13314` — the event can push it past 1).
    pub(crate) fn intensity_value(&self) -> f32 {
        self.intensity
    }

    /// `Main.raining`: the toggle the tile-light scanner reads for the water
    /// fountain (`tile.frameX == 90`) case.
    pub fn is_raining(&self) -> bool {
        self.raining
    }

    /// `Main.IsItRaining` (`Main.cs:2796`: `cloudAlpha > 0f`) — g67b
    /// `112d1b20`'s census fix: the ambience scheduler's sunny/calm gates
    /// (`AmbienceServer.cs:32/:50`), the ambient-sky entity aborts
    /// (`AmbientSky.cs:216` passim), the music rain branches
    /// (`Main.cs:12351/:12383/:12424/:12439`), the town quiet-sky gate
    /// (`:12670/:12674`) and the storm-lightning relaxation
    /// (`WorldGen.cs:71871`) all read the CLOUD, not the event flag — a
    /// post-`StopRain` cloud ramp still counts as raining for them.
    pub fn is_it_raining(&self) -> bool {
        self.intensity > 0.0
    }

    /// `Rain.ClearRain` (`Rain.cs:22-28`, g67b `5c9398ea` fold): deactivate
    /// every drop. The C# calls it from `SaveAndQuitCallBack`
    /// (`WorldGen.cs:6672`) and `genWorldCallBack` (`:6747`); the port's
    /// save-and-quit funnel calls it, and a freshly generated world boots a
    /// fresh `Rain` (empty drops) so the gen-side call is a no-op there.
    pub(crate) fn clear_rain(&mut self) {
        for d in &mut self.drops {
            d.active = false;
        }
    }

    /// `Main.ClearVisualPostProcessEffects`'s tail (`Main.cs:53650-53651`):
    /// `maxRaining = 0f; raining = false;` — the event latch and the ramp
    /// target drop. `cloudAlpha` (`intensity`) and `rainTime` are NOT touched
    /// by the C# clear.
    pub(crate) fn clear_raining_state(&mut self) {
        self.raining = false;
        self.target = 0.0;
    }

    /// `Main.rainTime`: ticks left in the event (`Main.cs:66710` drains it).
    pub(crate) fn rain_time(&self) -> i32 {
        self.rain_time
    }

    /// `Main.IsRainingForever` (`Main.cs:3256`): `rainTime >= 5184000`.
    /// Derived from the saved `rainTime` (`restore_saved`; the year-long
    /// `rainsForAYear` save keeps its timer, `WorldFile.FixEndlessRainWorlds`,
    /// `WorldFile.cs:3334`), not a separate field.
    pub(crate) fn is_raining_forever(&self) -> bool {
        self.rain_time >= 5_184_000
    }

    /// The world tick's per-step copy of `FreezeRainPower.Enabled`
    /// (`Main.cs:66702`/`:66730` read the manager live).
    pub(crate) fn set_freeze_rain(&mut self, frozen: bool) {
        self.freeze_rain = frozen;
    }

    /// `ModifyRainPower.UpdateInfoFromSliderValueCache`
    /// (`CreativePowers.cs:1320-1330`): cache 0 → `StopRain(instant: true)`,
    /// else `StartRain(instant: true, strengthOverride: cache)`. The full
    /// `StartRain` ladder still rolls (`Main.cs:66496-66543`) on the shared
    /// `ev` stream (`Main.rand` — the Journey power slider passes the app's
    /// global stream); the override only replaces `ChangeRain`'s strength
    /// draw; `instant` snaps `cloudAlpha := maxRaining` (`:66572-66575`).
    pub(crate) fn set_rain_power(
        &mut self,
        ev: &mut EventRng<'_>,
        cache: f32,
        world: &mut World,
        remix_world: bool,
        player_luck: f32,
    ) {
        if cache == 0.0 {
            self.stop_rain_instant(world); // `:1324`
        } else {
            self.start_rain_power(ev, world, remix_world, player_luck, true, Some(cache)); // `:1328`
        }
    }

    /// S1-P-i35 — `Main.ladyBugRainBoost += NPC.ladyBugRainTime` clamped at
    /// `NPC.maximumAmountOfTimesLadyBugRainCanStack` (`NPC.cs:81568-81572`,
    /// the `LadyBugKilled` writer): a consumed ladybug bait (4361/4362) adds
    /// its rain boost. The cap is `crate::luck::LADYBUG_RAIN_CAP`.
    pub(crate) fn add_lady_bug_rain_boost(&mut self, add: i32) {
        self.lady_bug_rain_boost =
            (self.lady_bug_rain_boost + add).min(crate::luck::LADYBUG_RAIN_CAP);
    }

    /// `SetOngoingToTemps` (`WorldFile.cs:159-162`): the load applies the
    /// save-time snapshot — the event state comes back and `Main.cloudAlpha`
    /// := `maxRaining`. The triple rode the `.trwld` v14 block (S1-J-7).
    pub(crate) fn restore_saved(&mut self, raining: bool, rain_time: i32, max_raining: f32) {
        self.raining = raining;
        self.rain_time = rain_time;
        self.target = max_raining;
        self.intensity = max_raining;
    }

    /// A09-0131 / `MessageBuffer.cs:558-559` (`case 7`): the in-world header
    /// sets only `Main.maxRaining` and `Main.raining = maxRaining > 0f`. It does
    /// NOT touch `Main.cloudAlpha` (`intensity`) — `UpdateWeather` ramps that
    /// (`Main.cs:63615-63641`); only the state-4 join snaps `cloudAlpha :=
    /// maxRaining` (`Netplay.cs:751`, the install's [`Self::restore_saved`]).
    pub(crate) fn set_event_from_wire(&mut self, raining: bool, max_raining: f32) {
        self.raining = raining;
        self.target = max_raining;
    }

    /// Fresh-world install: `SecretSeed.DoRainsForAYear`'s `moreLightning`
    /// arm pins `Main.cloudAlpha = 0.9f` after `ChangeRain(instant: true, 1f)`
    /// set it to `maxRaining` (1.0) (`WorldGen.cs:1872-1873`). The plain arm
    /// leaves `cloudAlpha == maxRaining`, so this only overrides when the
    /// generated world carries a distinct value.
    pub(crate) fn restore_cloud_alpha(&mut self, alpha: f32) {
        self.intensity = alpha;
    }

    /// A test hook (not a behaviour): sets `Main.raining` for the scene-scan
    /// tests without running the event machine (`Main.cs:66545`'s setter).
    #[cfg(test)]
    pub(crate) fn set_raining_for_test(&mut self, raining: bool) {
        self.raining = raining;
    }

    /// A test hook (not a behaviour): a copy of the Rain stream state, for the
    /// W4-f39 gate witnesses' draw-count pins (the stream is private).
    #[cfg(test)]
    pub(crate) fn rng_state_for_test(&self) -> tr_core::UnifiedRandom {
        self.rng.clone()
    }

    /// A test hook (not a behaviour): arms a running rain event for the
    /// W4-f39 ladder/lantern witnesses (`Main.raining`/`rainTime`/
    /// `maxRaining` are private; the C# state is set by `StartRain`).
    #[cfg(test)]
    pub(crate) fn arm_raining_for_test(&mut self, rain_time: i32, target: f32) {
        self.raining = true;
        self.rain_time = rain_time;
        self.target = target;
    }

    /// A test hook (not a behaviour): `Main.rainTime` for the W4-f39
    /// lantern-stop witness (the field is private).
    #[cfg(test)]
    pub(crate) fn rain_time_for_test(&self) -> i32 {
        self.rain_time
    }

    /// A test hook (not a behaviour): `Main.ladyBugRainBoost` for the
    /// ladybug-death witnesses (`NPC.cs:82560-82564`; the field is private).
    #[cfg(test)]
    pub(crate) fn lady_bug_rain_boost_for_test(&self) -> i32 {
        self.lady_bug_rain_boost
    }

    /// A test hook (not a behaviour): arms `Main.ladyBugRainBoost` for the
    /// cap-clamp witness (`NPC.cs:82561-82564`).
    #[cfg(test)]
    pub(crate) fn set_lady_bug_rain_boost_for_test(&mut self, value: i32) {
        self.lady_bug_rain_boost = value;
    }

    /// Live drops (`Rain.active` slots) - the debug readout.
    pub fn drop_count(&self) -> usize {
        self.drops.iter().filter(|d| d.active).count()
    }

    /// `FocusHelper.AllowRain` (`FocusHelper.cs:57` = `GameplayActive`) — the
    /// spawn + drop-advance gate. Snapshot by `world_sim/weather.rs::
    /// update_rain` once per frame; default `true` keeps the world-tick
    /// witnesses (which have no window) driving the drop sim.
    pub(crate) fn set_allow_rain(&mut self, allow: bool) {
        self.allow_rain = allow;
    }

    /// Storm cloud-bank opacity (`Main.cloudBGAlpha`).
    pub fn cloud_bg(&self) -> f32 {
        self.cloud_bg
    }

    /// `WorldFile.cs:2169` (`LoadWorldFlags`): `Main.cloudBGAlpha =
    /// ((double)cloudBGActive < 1.0) ? 0f : 1f`. Seed the overcast deck from
    /// the SAVED bank on a load, before the first [`Rain::cloud_bg_draw_step`]
    /// ramp (a17-cld-01-3); the `:2170` re-roll of `cloudBGActive` then
    /// evolves it through the normal draw path.
    pub(crate) fn seed_cloud_bg_from_saved(&mut self, cloud_bg_active: i32) {
        self.cloud_bg = if (cloud_bg_active as f64) < 1.0 {
            0.0
        } else {
            1.0
        };
    }

    /// `DrawSurfaceBG`'s `cloudBGAlpha` ramp (`Main.cs:61027-61042`), verbatim:
    /// `cloudBGActive > 0f` → `+= 0.0005f * dayRate` capped at 1, else
    /// `-= 0.0005f * dayRate` floored at 0. Runs once per DRAW at the draw
    /// head (`app/frame/draw.rs`), inside the C#'s own gate chain —
    /// `!drunkWorldGen && ShouldDrawSurfaceBackground() && screenPosition.Y/16
    /// <= worldSurface + 10` (`:61023`) AND `BackgroundEnabled` (`:61025`);
    /// the caller evaluates the gates. `dayRate` is the RAW value (no
    /// `max(1, …)` — the C# multiplies the unclamped static, so dayRate 0
    /// freezes the deck). W4-g69 deviation fix: the retired session schedule
    /// chased the rain intensity at 10× per tick instead.
    pub(crate) fn cloud_bg_draw_step(&mut self, cloud_bg_active: f32, day_rate: i32) {
        // `Main.cs:61029-61034`.
        if cloud_bg_active > 0.0 {
            self.cloud_bg += CLOUD_BG_RAMP_PER_DRAW * day_rate as f32;
            if self.cloud_bg > 1.0 {
                self.cloud_bg = 1.0;
            }
        } else {
            // `Main.cs:61035-61042`.
            self.cloud_bg -= CLOUD_BG_RAMP_PER_DRAW * day_rate as f32;
            if self.cloud_bg < 0.0 {
                self.cloud_bg = 0.0;
            }
        }
    }

    /// The two-arm `Main.cloudAlpha` ramp (`Main.cs:63615-63641`): while
    /// raining, chase `maxRaining` in BOTH directions with the overshoot snap;
    /// while dry, decay toward 0 UNCONDITIONALLY (`maxRaining` is not read —
    /// the earlier single clamp-toward-target was observation-equal only
    /// because `StopRain` zeroes the target). `num5 = 0.0005 * max(1, dayRate)`
    /// per step (`:63605-63609`), `*= 20` under `Main.gameMenu`
    /// (`:63611-63614`).
    fn ramp_cloud_alpha(&mut self, day_rate: i32, game_menu: bool) {
        let rate = day_rate.max(1) as f32;
        let mut ramp = RAMP_PER_TICK * rate;
        // `:63611-63614`: `if (gameMenu) num5 *= 20f`.
        if game_menu {
            ramp *= 20.0;
        }
        if self.raining {
            // `:63617-63632`.
            if self.intensity > self.target {
                self.intensity -= ramp;
                if self.intensity < self.target {
                    self.intensity = self.target;
                }
            } else if self.intensity < self.target {
                self.intensity += ramp;
                if self.intensity > self.target {
                    self.intensity = self.target;
                }
            }
        } else {
            // `:63634-63641`: the dry decay, floor 0.
            self.intensity -= ramp;
            if self.intensity < 0.0 {
                self.intensity = 0.0;
            }
        }
    }

    /// The per-drawn-frame `cloudAlpha` ramp (`Main.cs:63605-63641`): the C#
    /// ramp sits at `DoDraw` method level (no `gamePaused` return), so it
    /// steps ONCE per drawn frame — paused frames and front screens included
    /// (`app/frame/draw.rs` calls this at the draw head). `game_menu` is the
    /// `Main.gameMenu` x20 factor (`:63611-63614`).
    pub(crate) fn cloud_alpha_paused_step(&mut self, day_rate: i32, game_menu: bool) {
        if self.forced.is_some() {
            return;
        }
        self.ramp_cloud_alpha(day_rate, game_menu);
    }

    fn rand01(&mut self) -> f32 {
        // `Utils.NextFloat` = `(float)NextDouble()` (`Utils.cs:1225-1228`).
        self.rng.next_float()
    }

    /// `Main.NewLightning` (`Main.cs:60342-60369`): the whole body is gated
    /// on `Main.FlashyEffectsWorld && !(Main.shimmerAlpha > 0f)` (E3-9), then
    /// the tiered thunder delay, the distance copy, and the flash rise/decay
    /// rates.
    fn new_lightning(
        &mut self,
        flashy_effects_world: bool,
        shimmer_alpha: f32,
        instant: bool,
        skip_sound: bool,
        rng: &mut UnifiedRandom,
    ) {
        if !flashy_effects_world || shimmer_alpha > 0.0 {
            return;
        }
        self.thunder_delay = if rng.next_range(0, 3) == 0 {
            rng.next_range(1, 31)
        } else if rng.next_range(0, 2) == 0 {
            rng.next_range(31, 121)
        } else {
            rng.next_range(11, 61)
        };
        self.thunder_distance = self.thunder_delay;
        // `:60359-60360`: `rand.NextFloat()` — a continuous 0..1 sample, not
        // the old 1/1000 lattice (`Next(1000) / 1000.0`).
        self.lightning_decay = rng.next_float() * 0.05 + 0.008;
        self.lightning_speed = rng.next_float() * 0.05 + 0.05;
        // `:60361-60367`: the skip flag, then the instant override AFTER the
        // default rolls (speed 0.2, delay 1, distance 0).
        self.thunder_skip_sound = skip_sound;
        if instant {
            self.lightning_speed = 0.2;
            self.thunder_delay = 1;
            self.thunder_distance = 0;
        }
    }

    fn range(&mut self, lo: u32, hi: u32) -> u32 {
        // `Main.rand.Next(lo, hi)` (`UnifiedRandom.cs:121-133`): the C#
        // Sample() multiply, not a modulo.
        self.rng.next_range(lo as i32, hi as i32) as u32
    }

    /// Fixed 60 Hz stepping, independent of frame rate — the drop sim only.
    /// The event lifecycle moved onto the shared world tick (`update_time`,
    /// driven by `world_sim::weather::update_world_tick`) and the lightning
    /// chain runs there too (`thunder_step`). The `cloudAlpha` ramp is NOT
    /// here: `Main.cs:63605-63641` sits at `DoDraw` method level once per
    /// drawn frame, ported as [`Self::cloud_alpha_paused_step`] at the draw
    /// head (`app/frame/draw.rs`, with the `gameMenu` x20 factor).
    ///
    /// `pool` is the splash drain seam (g67 `40128e5d`, transplanted per
    /// `docs/research/83-weather-reconcile.md` §3): `Some((DustPool, SpawnCtx))`
    /// from the world pass (the d50 contract — collision splashes spawn
    /// through `DustPool::new_dust` on Rain's own stream); `None` keeps the
    /// gate rolling with the spawn dropped (the drop-sim tests).
    pub fn update(
        &mut self,
        world: &World,
        inputs: &RainInputs,
        dt: f32,
        pool: Option<(
            &mut tr_core::particles::DustPool,
            &tr_core::particles::SpawnCtx,
        )>,
    ) {
        let mut local = std::mem::replace(&mut self.rng, UnifiedRandom::new(0));
        self.advance(world, inputs, dt, pool, &mut local);
        self.rng = local;
    }

    /// [`Self::update`] on the bare `Main.rand` stream the C# `Rain.MakeRain`/
    /// `Rain.Update` draw from (`Rain.cs:56-57,123,162-165,207-210`):
    /// production passes `app.rngs.global()`, so the drop spawn / impact gate /
    /// splash `Dust.NewDust` rolls advance the shared stream like vanilla.
    pub(crate) fn update_with_rng(
        &mut self,
        world: &World,
        inputs: &RainInputs,
        dt: f32,
        pool: Option<(
            &mut tr_core::particles::DustPool,
            &tr_core::particles::SpawnCtx,
        )>,
        rng: &mut UnifiedRandom,
    ) {
        self.advance(world, inputs, dt, pool, rng);
    }

    fn advance(
        &mut self,
        world: &World,
        inputs: &RainInputs,
        dt: f32,
        mut pool: Option<(
            &mut tr_core::particles::DustPool,
            &tr_core::particles::SpawnCtx,
        )>,
        rng: &mut UnifiedRandom,
    ) {
        let step = 1.0 / TICKS_PER_SEC;
        let mut acc = self.accum + dt.min(0.25);
        let mut steps = 0;
        while acc >= step && steps < 12 {
            self.tick(
                world,
                inputs,
                pool.as_mut().map(|(p, c)| (&mut **p, &**c)),
                rng,
            );
            acc -= step;
            steps += 1;
        }
        self.accum = acc.min(step * 12.0);
    }

    fn tick(
        &mut self,
        world: &World,
        i: &RainInputs,
        mut pool: Option<(&mut tr_core::particles::DustPool, &tr_core::particles::SpawnCtx)>,
        rng: &mut UnifiedRandom,
    ) {
        if let Some(f) = self.forced {
            self.intensity = f;
            self.target = f;
            self.raining = f > 0.01;
        }
        // M1.4-BG-22 phase 2: the session schedule (timer rolls) is retired —
        // the vanilla state machine (`update_time`) runs on the shared world
        // tick. The `cloudAlpha` ramp is NOT here: `Main.cs:63605-63641` sits
        // at `DoDraw` method level, once per drawn frame, ported as
        // [`Self::cloud_alpha_paused_step`] at the draw head (`app/frame/draw.rs`).

        // `cloudBGAlpha` no longer ramps here: the C# walks it per DRAW inside
        // `DrawSurfaceBG` (`Main.cs:61027-61042`), ported as
        // `cloud_bg_draw_step` at the draw head (W4-g69 deviation fix).

        // The lightning chain (`Main.UpdateWeather`'s
        // `currentDayRateIteration == 0` arm) is stepped once per world tick —
        // `thunder_step`, called from `world_sim::weather::update_world_tick`
        // — not here with the drop sim.

        // `Main.DrawRain` (`Main.cs:39867-39871`) draws each drop at its
        // current position and only THEN calls `rain.Update()` (`Rain.cs:105`
        // `position += velocity`), while `Rain.MakeRain()` runs earlier in
        // `Main.Update` (`Main.cs:17495-17498`). The port's 60 Hz tick owns
        // both halves: the drops' `Update` runs FIRST so a drop spawned on this
        // tick is still at its spawn position on its first drawn frame (c2039)
        // — the C# spawn-draw-move phase; the spawn closes the tick.
        // Both halves sit behind `FocusHelper.AllowRain`
        // (`IsSelectedApplication && !gamePaused`, `FocusHelper.cs:57`), the
        // frame's snapshot in `self.allow_rain` (`a17-rain-02-4`).
        if self.allow_rain {
            self.update_drops_rng(
                world,
                i,
                pool.as_mut().map(|(p, c)| (&mut **p, &**c)),
                rng,
            );
        }
        if self.allow_rain && self.intensity > 0.0 {
            self.spawn(world, i, rng);
        }
        // The splash particles are `DustPool` slots now (g67's lane,
        // transplanted) — the shared `update_dust` pass ticks them
        // (`dust_physics::type_chain`), nothing to advance here.
        // Each tick advances the drops at the original 60 Hz velocity.
        // `Dust.cs:1477-1523` — the type-43 sparkle: hand the pending
        // `WaterfallManager.TrySparkling` spawns to the shared `Main.dust` pool
        // (the C# `Dust.NewDust` target, `WaterfallManager.cs:1063`) so the
        // pool's `type_chain` type-43 arm runs the spin, the grow-to-alpha-255
        // ramp and the light-threshold death (`:1510-1513`, `num78/79/80 <
        // 0.05`), and the `dust_lights_b` second-chain feed emits the
        // `Lighting.AddLight` (`:1516`). The old rain-local retire-at-255 lane
        // is gone.
        if let Some((p, _ctx)) = pool.as_mut() {
            for s in self.sparkles.drain(..) {
                let Some(d) = p
                    .slots_mut()
                    .iter_mut()
                    .take(tr_core::particles::DUST_SENTINEL)
                    .find(|d| !d.active)
                else {
                    break;
                };
                // `Dust.NewDust` field writes (`Dust.cs:171-200`) for Type 43,
                // Alpha 254, Color.White, Scale 0.5 (`WaterfallManager.cs:1063`)
                // — the draws already ran in `try_sparkling`; the velocity is
                // zeroed (`:1064`).
                d.fade_in = 0.0;
                d.active = true;
                d.dust_type = 43;
                d.no_gravity = false;
                d.color = tr_core::particles::Color::WHITE;
                d.alpha = 254;
                d.position = s.pos;
                d.velocity = Vec2::ZERO;
                d.frame_x = 430; // `10 * Type` (`:181`; 43 < 100)
                d.frame_y = s.frame_y as i32; // `10 * Next(3)` (`:182`)
                d.frame_w = 8;
                d.frame_h = 8;
                d.custom_color = None;
                d.custom_npc = None;
                d.custom_vec = None;
                d.custom_int = None;
                d.custom_player = false;
                d.custom_projectile = None;
                d.no_light_emittance = false;
                d.full_bright = false;
                d.rotation = 0.0;
                d.scale = s.scale;
                d.no_light = false;
                d.first_frame = true;
                d.light_scale_sample = s.scale;
                d.lit = false;
            }
        } else {
            // Pool-less unit-test seam (`update` / `update_drops`): keep the
            // grow ramp in the local lane (no light sink without the pool).
            for s in &mut self.sparkles {
                s.rotation += 0.1 * s.scale; // `:1479`
                if s.alpha < 255.0 {
                    s.scale += 0.09; // `:1492`
                    if s.scale >= 1.0 {
                        s.scale = 1.0; // `:1493-1495`
                        s.alpha = 255.0; // `:1496`
                    }
                }
            }
            self.sparkles.retain(|s| s.alpha < 255.0);
        }
    }

    /// `Main.UpdateWeather`'s lightning chain (`Main.cs:60371-60468`) — the
    /// `currentDayRateIteration == 0` arm vanilla runs ONCE per `Main.Update`
    /// (`Main.cs:17503-17506`), so the world tick calls this once per 60 Hz
    /// step, never per dayRate iteration. The thunder-sound delay counts
    /// down; the flash rises via `lightningSpeed` and decays via
    /// `lightningDecay`; at delay 0 the storming roll re-arms with the
    /// rain/wind tier multipliers. `weather` carries the cross-system inputs
    /// the vanilla reads from Main statics.
    ///
    /// Returns the thunder strike cue when the delay reaches 0 this tick
    /// (`Main.cs:60381-60396`, M6-AUDIO-1) — the position, the focus/skip
    /// gate and the cue-slot/pitch rolls all resolve inside Rain's own
    /// stream like the vanilla's `Main.rand` draws. `is_playing(slot)` is
    /// the engine's `SoundInstanceThunder[slot].State == Playing` — the
    /// case-43 re-roll loop reads it live (`LegacySoundPlayer.cs:456-464`).
    ///
    /// This zero-argument-gate wrapper keeps the historical signature for
    /// the unit witnesses; production uses [`Self::thunder_step_gated`].
    #[cfg(test)]
    pub(crate) fn thunder_step(
        &mut self,
        weather: ThunderInputs,
        is_playing: &dyn Fn(u32) -> bool,
    ) -> Option<ThunderStrike> {
        let mut rng = std::mem::replace(&mut self.rng, UnifiedRandom::new(0));
        let strike = self.thunder_step_gated(weather, is_playing, &|_, _| true, &mut rng);
        self.rng = rng;
        strike
    }

    /// B8 — [`Self::thunder_step`] with the `PlaySound` audibility prologue
    /// (`LegacySoundPlayer.cs:369-436`). Case 43's slot/pitch draws sit
    /// AFTER that prologue, so a muted / out-of-range strike consumes the
    /// flip draw (`Main.cs:60383`, before `PlaySound` at `:60395`) but none
    /// of the cue draws; `audible(x, y)` reports whether the prologue keeps
    /// the strike audible at its computed position.
    ///
    /// `a17-rain-02-1` closure: vanilla reaches this chain only through
    /// `for (i = 0; i < dayRate; i++) UpdateWeather(...)` (`Main.cs:17503-17505`),
    /// so a frozen `dayRate` (0) skips it — the caller's `if day_rate > 0`
    /// guard (`world_sim/weather.rs`) is the loop's entry condition. The same
    /// `Main.cs:60373` outer gate also has `netMode != 2`, which excludes only
    /// the C# dedicated server process: Host & Play's netMode-1 client
    /// (`Netplay.cs:707`) runs the delay/flash/NewLightning chain (A09-0213;
    /// the caller's `thunder_chain_runs`, `world_sim/weather.rs`, owns that
    /// half — c2040).
    pub(crate) fn thunder_step_gated(
        &mut self,
        weather: ThunderInputs,
        is_playing: &dyn Fn(u32) -> bool,
        audible: &dyn Fn(f32, f32) -> bool,
        rng: &mut UnifiedRandom,
    ) -> Option<ThunderStrike> {
        let mut strike = None;
        // `Main.thunderSkipSound` (`Main.cs:60361`) lives on Rain (set by
        // `NewLightning`); mirror it into the inputs the `thunder_strike` cue
        // gate reads (`Main.cs:60393`).
        let mut weather = weather;
        weather.thunder_skip_sound = self.thunder_skip_sound;
        // `Main.cs:60379-60397`: the strike step is ONE implementation —
        // `ambient_sound::thunder_strike` owns the delay tick, the flip roll,
        // the position and the focus/skip gate; this method adds only the
        // audible prologue and the case-43 cue family (c0187). Every draw is
        // the bare `Main.rand` (`rng`), the same stream `updateCloudLayer`
        // consumes.
        let mut delay = self.thunder_delay;
        let thunder_distance = self.thunder_distance;
        let strike_pos = crate::ambient_sound::thunder_strike(
            &mut delay,
            thunder_distance,
            (weather.scene_center[0], weather.scene_center[1]),
            weather.world_surface_px,
            &weather,
            &mut |hi| rng.next_range(0, hi as i32) as u32,
        );
        self.thunder_delay = delay;
        if let Some((x, y)) = strike_pos {
            if audible(x, y) {
                let mut cue_roll = |lo: i32, hi: i32| rng.next_range(lo, hi);
                let (cue, slot, pitch) =
                    crate::ambient_sound::thunder_cue_pick(&mut cue_roll, is_playing);
                strike = Some(ThunderStrike {
                    cue,
                    slot,
                    x,
                    y,
                    pitch,
                });
            }
        }
        if self.lightning_speed > 0.0 {
            // `:60399-60406`: the flash rise, capped at 1.
            self.flash += self.lightning_speed;
            if self.flash >= 1.0 {
                self.flash = 1.0;
                self.lightning_speed = 0.0;
            }
            // `:60407-60408`: `Lighting.LightTiles(GetAreaToLight())` twice.
            self.lightning_light_steps = self.lightning_light_steps.saturating_add(2);
        } else if self.flash > 0.0 {
            // `:60410-60415`: the flash decay — no floor in the C#; the value
            // may go slightly negative and the next strike's rise starts from
            // it (`SetBackColor`'s `lightning > 0` gate hides the tick).
            self.flash -= self.lightning_decay;
            // `:60413-60414`: `Lighting.LightTiles(GetAreaToLight())` twice.
            self.lightning_light_steps = self.lightning_light_steps.saturating_add(2);
        } else if self.thunder_delay <= 0
            && weather.above_rock_layer
            && weather.atmo >= 1.0
            && !weather.remix_world
        {
            // `Main.cs:60416-60468`: the ambient chain gated ONLY on
            // `IsItStorming` (plus the graveyard arm). E3-10: the
            // `noLightning`/`moreLightning` seed gates belong to
            // `WorldGen.SpawnStormLightning` (`WorldGen.cs:71866-71881`),
            // a DIFFERENT chain that the port's `storm_lightning.rs`
            // stand-in models and production does not call. E3-9:
            // `!Main.remixWorld` sits on the outer else-if (`:60416`).
            if weather.storming {
                // `:60418-60459`: the storming roll. The tier multipliers
                // shrink the delay window with heavier rain and stronger
                // wind targets. The C# widens the f32 to double before each
                // compare (`(double)maxRaining > 0.8`, `:60422`), so 0.8f
                // (0.800000011920929) DOES clear the 0.8 tier — compare in
                // f64, not f32.
                let mut num3 = 600.0f32;
                let mut num4 = 1600.0f32;
                if (weather.max_raining as f64) > 0.8 {
                    num3 *= 0.6;
                    num4 *= 0.8;
                }
                if (weather.max_raining as f64) > 0.7 {
                    num3 *= 0.7;
                    num4 *= 0.9;
                }
                if (weather.max_raining as f64) > 0.6 {
                    num3 *= 0.8;
                    num4 *= 0.95;
                }
                if (weather.wind_target.abs() as f64) > 0.7 {
                    num3 *= 0.6;
                    num4 *= 0.8;
                }
                if (weather.wind_target.abs() as f64) > 0.6 {
                    num3 *= 0.7;
                    num4 *= 0.9;
                }
                if (weather.wind_target.abs() as f64) > 0.5 {
                    num3 *= 0.8;
                    num4 *= 0.95;
                }
                let num5 = rng.next_range(num3 as i32, num4 as i32) as f32
                    * ((1.0 - weather.max_raining + 1.0) / 2.0)
                    * ((1.0 - weather.wind_target + 1.0) / 2.0);
                if rng.next_range(0, num5.max(1.0) as i32) == 0 {
                    self.new_lightning(
                        weather.flashy_effects_world,
                        weather.shimmer_alpha,
                        false,
                        false,
                        rng,
                    );
                }
            } else if (weather.graveyard_intensity as f64) >= 0.9 && rng.next_range(0, 120) == 0 {
                // `:60460-60467`: the graveyard lightning. C# compares
                // `(double)GraveyardVisualIntensity >= 0.9`; the field is f32,
                // so 0.9f widens to 0.899999976 and does NOT clear the gate —
                // widen to f64 like the C# (c2041).
                self.new_lightning(
                    weather.flashy_effects_world,
                    weather.shimmer_alpha,
                    false,
                    false,
                    rng,
                );
            }
        }
        strike
    }

    /// `Main.UpdateTime`'s rain section (`Main.cs:66658-66787`), driven once per
    /// 60 Hz world tick from `world_sim::weather::update_world_tick` — after the
    /// dayRate wind loop, before `Sandstorm.UpdateTime` (`Main.cs:66803`).
    ///
    /// C# order: the lanterns-up storm-deck head clamp (`:66661-66668`,
    /// W4-c39 graft), the `ladyBugRainBoost` drain (`:66669-66672`), the outer
    /// `(netMode != 1 && !gameMenu) && (isThereAWorldSurface || remixWorld)` gate
    /// (`:66682` — netMode 0 and an in-game tick make the first conjunct true;
    /// for a netMode == 1 CLIENT the whole block is skipped), the raining branch
    /// (`:66700-66725`), then the not-raining start arms (`:66726-66761`). The
    /// slime-rain block after them (`:66762-66787`) is the weather tick's
    /// (W4-f39). `FreezeRainPower` does not exist in the port — its gates
    /// resolve to the C# shape with false. There is no `Main.dayTime` gate on
    /// the start arms (only the slime roll is day-gated).
    ///
    /// KNOWN GAP (a20-s17-1) — CLOSED: the `netMode != 1` conjunct (and the
    /// `netMode == 2` host arm, which `!is_client` also satisfies) is applied
    /// by the caller (`world_sim/weather.rs::update_world_time`, `not_client`
    /// gating this call), so an MP client never runs this machine. The
    /// surface half stays here (the C# `&&` second conjunct).
    ///
    /// W4-f39 (folded, final phase): `slime_rain`/`lanterns_up`/
    /// `next_night_lanterns` are `Main.slimeRain` / `LanternNight.LanternsUp` /
    /// `LanternNight.NextNightIsLanternNight` sampled at the branch entry —
    /// the `:66704-66707` lanterns-up `StopRain` arm inside the raining
    /// branch, and the `:66726` `!slimeRain && !LanternsUp &&
    /// !NextNightIsLanternNight` gate on the start arms.
    ///
    /// `cloud_bg_active`/`num_clouds` are the live `CloudField` statics
    /// (`Main.cloudBGActive`/`Main.numClouds`) the ×4.25 gate and `ChangeRain`'s
    /// band ladder read (W4-g69 deviation fix — the stand-ins are retired).
    ///
    /// a20-s10-1: every event roll below rides the named `UpdateTime` stream
    /// ([`Self::update_time_named`]) — the C# runs the whole `UpdateTime`
    /// inside `using (SwapRandom("UpdateTime"))` (`Main.cs:18075-18077`), so
    /// it never touches Rain's drop-stream splitmix. [`Self::update_time`]
    /// keeps the legacy private-stream entry for the signal tests (and any
    /// caller without an `App`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_time(
        &mut self,
        day_rate: i32,
        world: &mut World,
        any_player_120: bool,
        remix_world: bool,
        player_luck: f32,
        slime_rain: bool,
        lanterns_up: bool,
        next_night_lanterns: bool,
        cloud_bg_active: f32,
        num_clouds: i32,
    ) {
        self.update_time_inner(
            None,
            day_rate,
            world,
            any_player_120,
            remix_world,
            player_luck,
            slime_rain,
            lanterns_up,
            next_night_lanterns,
            cloud_bg_active,
            num_clouds,
            true,
        );
    }

    /// `Main.UpdateTime`'s rain section on the named stream (`a20-s10-1`):
    /// the weather tick passes `app.rngs.stream(RngKey::UpdateTime)`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_time_named(
        &mut self,
        event_rng: &mut UnifiedRandom,
        day_rate: i32,
        world: &mut World,
        any_player_120: bool,
        remix_world: bool,
        player_luck: f32,
        slime_rain: bool,
        lanterns_up: bool,
        next_night_lanterns: bool,
        cloud_bg_active: f32,
        num_clouds: i32,
    ) {
        self.update_time_inner(
            Some(event_rng),
            day_rate,
            world,
            any_player_120,
            remix_world,
            player_luck,
            slime_rain,
            lanterns_up,
            next_night_lanterns,
            cloud_bg_active,
            num_clouds,
            // The weather tick drains `lady_bug_rain_boost` itself, for every
            // role, before the `if not_client` gate (`weather.rs`).
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn update_time_inner(
        &mut self,
        mut ev: EventRng<'_>,
        day_rate: i32,
        world: &mut World,
        any_player_120: bool,
        remix_world: bool,
        player_luck: f32,
        slime_rain: bool,
        lanterns_up: bool,
        next_night_lanterns: bool,
        cloud_bg_active: f32,
        num_clouds: i32,
        drain_boost: bool,
    ) {
        // TR_RAIN pin / TR_NO_WEATHER: port-only scheduler switches — the pin
        // overrides the state machine exactly as the retired session schedule was
        // skipped under it, and `start_calm` disabled that schedule too.
        if self.forced.is_some() || self.calm {
            return;
        }
        // W4-c39 / F1: `Main.cs:66661-66668` — `UpdateTime`'s head, BEFORE
        // the ladybug drain: while the lanterns are up `Main.cloudBGActive`
        // is cleared and `numClouds` caps at 30. `cloudBGActive` is the
        // overcast state machine's INPUT (the `:66753` gate and ChangeRain's
        // band ladder read it), NOT the drawn `cloudBGAlpha` opacity — the
        // latter only ramps in `DrawSurfaceBG` (`:61029-61042`), so it must
        // keep its value and fade out per draw. The weather tick already
        // applies the same clamp to the live `CloudField` before this call
        // (`world_sim/weather.rs`); clamping the local copies here keeps
        // `update_time` correct on its own.
        let (cloud_bg_active, num_clouds) = if lanterns_up {
            (0.0, num_clouds.min(30))
        } else {
            (cloud_bg_active, num_clouds)
        };
        // `Main.cs:66669-66672`.
        if drain_boost {
            self.drain_lady_bug_boost(day_rate);
        }
        // `Main.cs:2998`: `isThereAWorldSurface => worldSurface > 50.0`; the
        // `remixWorld` half reads Wind's stand-in field.
        let world_surface_ok = world.world_surface > 50.0;
        if !(world_surface_ok || remix_world) {
            return;
        }
        if self.raining {
            // `Main.cs:66700-66725` — the drain and the strength-change roll,
            // the whole block behind `!FreezeRainPower.Enabled` (`:66702`).
            if !self.freeze_rain {
                // W4-f39: `Main.cs:66704-66707` — a lantern night ends the rain
                // at once (no drain, no strength roll); the else arm is the
                // `rainTime` drain + the strength-change roll (`:66708-66724`).
                if lanterns_up {
                    self.stop_rain(world); // `:66706`
                } else {
                    // `Main.cs:66710` — the drain.
                    self.rain_time -= day_rate;
                    if day_rate > 0 {
                        // `:66711` — always true today (`day_rate()` is 60|1); the
                        // gate is the C# shape.
                        let num = 86400 / day_rate / 24; // `:66713`
                        if self.rain_time <= 0 {
                            self.stop_rain(world); // `:66716`
                        } else if event_range(&mut ev, self, 0, (num * 2) as u32) == 0 {
                            // `:66718-66721` (W4-g69 live gate).
                            self.change_rain_live_named(ev.as_deref_mut(), cloud_bg_active, num_clouds);
                        }
                    }
                }
            }
        } else if !slime_rain && !lanterns_up && !next_night_lanterns {
            // `Main.cs:66726`: `!Main.slimeRain && !LanternNight.LanternsUp &&
            // !LanternNight.NextNightIsLanternNight` (W4-f39 — the live event
            // flags, sampled at the branch entry by the caller).
            let num2 = 86400 / if day_rate == 0 { 1 } else { day_rate }; // `:66728`
            // `:66730`: `!FreezeRainPower.Enabled && Main.dayRate != 0`.
            let mut flag = !self.freeze_rain && day_rate != 0;
            if flag && !any_player_120 {
                // `:66731-66746`: the 255-player `statLifeMax >= 120` scan; the
                // port has one player and the tick computes the bool.
                flag = false;
            }
            if flag {
                // The start arms in C# order — each gate short-circuits before
                // its roll, exactly like the `&&` chains.
                if event_range(&mut ev, self, 0, ((num2 as f64) * 5.75) as u32) == 0 {
                    self.start_rain_live_named(
                        &mut ev,
                        world,
                        remix_world,
                        player_luck,
                        cloud_bg_active,
                        num_clouds,
                    ); // `:66749-66751`
                } else if cloud_bg_active >= 1.0
                    && event_range(&mut ev, self, 0, ((num2 as f64) * 4.25) as u32) == 0
                {
                    // `:66753-66755`: `cloudBGActive >= 1f` — the live
                    // overcast state machine's value (`CloudField`, W4-g69).
                    self.start_rain_live_named(
                        &mut ev,
                        world,
                        remix_world,
                        player_luck,
                        cloud_bg_active,
                        num_clouds,
                    );
                } else if self.lady_bug_rain_boost > 0
                    && event_range(&mut ev, self, 0, num2 as u32) == 0
                {
                    self.start_rain_live_named(
                        &mut ev,
                        world,
                        remix_world,
                        player_luck,
                        cloud_bg_active,
                        num_clouds,
                    ); // `:66757-66759`
                }
            }
        }
    }

    /// `Main.StartRain` (`Main.cs:66478-66546`). The `instant`/`strengthOverride`
    /// params default to the C# values (the scheduler's callers never pass
    /// them; the rain power's slider does — `CreativePowers.cs:1328`), and
    /// `IsRainingForever` derives from `rain_time` (`Main.cs:3256`) — both
    /// cited inline. `player_luck`
    /// is `GetPlayerWithHighestLuck().luck` (`Player.cs:18213-18229` — the
    /// port's single player; a fresh `Player()` with luck 0 when none).
    pub(crate) fn start_rain(&mut self, world: &mut World, remix_world: bool, player_luck: f32) {
        self.start_rain_with(&mut None, world, remix_world, player_luck, false, None);
    }

    /// The weather scheduler's `StartRain` (`Main.cs:66749/:66753/:66757`):
    /// the tail `ChangeRain` reads the LIVE `Main.cloudBGActive`/
    /// `Main.numClouds` (`:66555`), threaded from the caller's `CloudField`
    /// snapshot (W4-g69). The parameterised power path keeps the pinned
    /// stand-in via [`Rain::start_rain_with`].
    pub(crate) fn start_rain_live(
        &mut self,
        world: &mut World,
        remix_world: bool,
        player_luck: f32,
        cloud_bg_active: f32,
        num_clouds: i32,
    ) {
        self.start_rain_live_named(
            &mut None,
            world,
            remix_world,
            player_luck,
            cloud_bg_active,
            num_clouds,
        );
    }

    /// The weather scheduler's `StartRain` on the named `UpdateTime` stream
    /// (`a20-s10-1`): the same body as [`Self::start_rain_live`], with the
    /// event rolls drawn from `ev`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start_rain_live_named(
        &mut self,
        ev: &mut EventRng<'_>,
        world: &mut World,
        remix_world: bool,
        player_luck: f32,
        cloud_bg_active: f32,
        num_clouds: i32,
    ) {
        let coin = self.start_rain_impl(
            ev.as_deref_mut(),
            world,
            remix_world,
            player_luck,
            false,
            None,
            Some((cloud_bg_active, num_clouds)),
        );
        if let Some(coin) = coin {
            world.coin_rain = coin;
        }
    }

    /// The parameterised `StartRain(instant, strengthOverride)` — the rain
    /// power's `UpdateInfoFromSliderValueCache` arm (`CreativePowers.cs:1328`).
    /// `cloud_bg_active`/`num_clouds` feed the `ChangeRain` tail (the live
    /// `Main.cloudBGActive`/`Main.numClouds` statics, W4-g69); the callers
    /// without a live snapshot fall through to the same `ChangeRain` tail
    /// with the clear-sky band inputs (both the test hook and the power path
    /// carry a `strengthOverride`, which replaces the ladder outright).
    #[allow(clippy::too_many_arguments)]
    fn start_rain_impl(
        &mut self,
        mut ev: EventRng<'_>,
        world: &World,
        remix_world: bool,
        player_luck: f32,
        instant: bool,
        strength_override: Option<f32>,
        live_cloud: Option<(f32, i32)>,
    ) -> Option<i32> {
        let mut coin_out: Option<i32> = None;
        // `Main.cs:66480`.
        if !remix_world && world.world_surface > 50.0 && !self.raining {
            // `Main.cs:66482-66487`: `range = 25`; the tenth-anniversary
            // world (not getGood) narrows it to 5 (W4-f39 Phase B compose —
            // the port HAS the anniversary seed now). The roll's DRAW COUNT
            // is unchanged at luck 0 (one `Next(range)`); only the
            // denominator moves.
            let anniversary = world.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
                && !world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
            let range = if anniversary { 5 } else { 25 };
            // `Main.cs:66487`: `GetPlayerWithHighestLuck().RollLuck(range)` —
            // consumed on the `UpdateTime` stream like every rain roll; a
            // hit branch draws 2 more, exactly like the C# branch shape.
            let hit = {
                let mut loot_rng = EventLoot {
                    ev: &mut ev,
                    rain: &mut *self,
                };
                tr_core::loot::roll_luck(&mut loot_rng, player_luck, range) == 0
            };
            if hit {
                // `Main.cs:66488-66494`: the coin-rain value — W4-f45 stores it
                // into `World.coin_rain` (the `.wld` flags block carries it,
                // `:1423`); the coin projectiles themselves are unported
                // (M2/M4), so the value round-trips without a spawn.
                let num = world.width as f32 / 4200.0; // `Main.maxTilesX`
                let coin_rain = event_range(&mut ev, self, 75, 151) as i32 * 100 * 100;
                coin_out = Some((coin_rain as f32 * num) as i32);
            }
        }
        // `Main.cs:66496-66522`: the `rainTime` ladder.
        let num3 = 86400 / 24; // `num2`/`num3` at `:66496-66497`
        let mut num4 = event_range(&mut ev, self, (num3 * 8) as u32, 86400) as i64; // `:66498`
        if event_range(&mut ev, self, 0, 3) == 0 {
            num4 += event_range(&mut ev, self, 0, num3 as u32) as i64; // `:66499-66502`
        }
        if event_range(&mut ev, self, 0, 4) == 0 {
            num4 += event_range(&mut ev, self, 0, (num3 * 2) as u32) as i64; // `:66503-66506`
        }
        if event_range(&mut ev, self, 0, 5) == 0 {
            num4 += event_range(&mut ev, self, 0, (num3 * 2) as u32) as i64; // `:66507-66510`
        }
        if event_range(&mut ev, self, 0, 6) == 0 {
            num4 += event_range(&mut ev, self, 0, (num3 * 3) as u32) as i64; // `:66511-66514`
        }
        if event_range(&mut ev, self, 0, 7) == 0 {
            num4 += event_range(&mut ev, self, 0, (num3 * 4) as u32) as i64; // `:66515-66518`
        }
        if event_range(&mut ev, self, 0, 8) == 0 {
            num4 += event_range(&mut ev, self, 0, (num3 * 5) as u32) as i64; // `:66519-66522`
        }
        // `Main.cs:66523-66539`: the strength ladder.
        let mut num5 = 1.0f32;
        if event_range(&mut ev, self, 0, 2) == 0 {
            num5 += 0.05;
        }
        if event_range(&mut ev, self, 0, 3) == 0 {
            num5 += 0.1;
        }
        if event_range(&mut ev, self, 0, 4) == 0 {
            num5 += 0.15;
        }
        if event_range(&mut ev, self, 0, 5) == 0 {
            num5 += 0.2;
        }
        // `Main.cs:66540-66543`: `if (!IsRainingForever) rainTime = ...` — a
        // forever-rain world (`rainTime >= 5184000`, `:3256`) keeps its timer.
        if !self.is_raining_forever() {
            self.rain_time = (num4 as f32 * num5) as i32; // `:66542` `(int)((float)num4 * num5)`
        }
        {
            // `:66544` — the single `ChangeRain` tail. Callers without a live
            // cloud snapshot (the test hook and the power path) pass the
            // clear-sky band inputs; the power path always carries a
            // `strengthOverride`, which replaces the ladder outright, so the
            // band inputs only matter for the band-3 draws of the test hook
            // (`numClouds` 0 and 100 select the same band).
            let (cloud_bg_active, num_clouds) = live_cloud.unwrap_or((0.0, 100));
            self.change_rain_live_with(&mut ev, instant, strength_override, cloud_bg_active, num_clouds);
        }
        self.raining = true; // `:66545`
        coin_out
    }

    /// `StartRain` (W4-f45 coin lane): the weather path owns a `&mut World`,
    /// so the coin-rain roll's value is stored into `World.coin_rain`
    /// (`:66488-66494`). The RNG draws are identical to the power path.
    /// `ev` is the shared `Main.rand` stream (`Some`); `None` keeps Rain's
    /// private splitmix for the legacy no-App test wrappers.
    pub(crate) fn start_rain_with(
        &mut self,
        ev: &mut EventRng<'_>,
        world: &mut World,
        remix_world: bool,
        player_luck: f32,
        instant: bool,
        strength_override: Option<f32>,
    ) {
        let coin = self.start_rain_impl(
            ev.as_deref_mut(),
            world,
            remix_world,
            player_luck,
            instant,
            strength_override,
            None,
        );
        if let Some(coin) = coin {
            world.coin_rain = coin;
        }
    }

    /// `StartRain` from the Journey power slider (`CreativePowers.cs:1328` →
    /// `Main.StartRain(instant: true, _sliderCurrentValueCache)`): the coin
    /// block is `if ((range == 0) | guaranteeCoinRain)` and runs independent of
    /// `instant`/`strengthOverride` (`:66488-66494`), so the rolled value must
    /// land in `World.coin_rain` exactly as the weather path does.
    fn start_rain_power(
        &mut self,
        ev: &mut EventRng<'_>,
        world: &mut World,
        remix_world: bool,
        player_luck: f32,
        instant: bool,
        strength_override: Option<f32>,
    ) {
        self.start_rain_with(ev, world, remix_world, player_luck, instant, strength_override);
    }

    /// `Main.ChangeRain` (`Main.cs:66548-66576`) — the band ladder every
    /// `StartRain` arm shares; [`Self::change_rain_live_with`] adds the
    /// `instant`/`strengthOverride` parameters.
    ///
    /// `cloud_bg_active` is `Main.cloudBGActive` and `num_clouds` is
    /// `Main.numClouds` — the LIVE `CloudField` statics (W4-g69 deviation fix:
    /// the pinned `NUM_CLOUDS_STAND_IN`/`cloud_bg` stand-ins are retired).
    /// The compares are the C#'s `(double)numClouds > 150.0` / `> 100.0`.
    pub(crate) fn change_rain_live(&mut self, cloud_bg_active: f32, num_clouds: i32) {
        self.change_rain_live_named(None, cloud_bg_active, num_clouds)
    }

    /// `Main.ChangeRain` on the named `UpdateTime` stream (`a20-s10-1`).
    pub(crate) fn change_rain_live_named(
        &mut self,
        mut ev: EventRng<'_>,
        cloud_bg_active: f32,
        num_clouds: i32,
    ) {
        let val = if cloud_bg_active >= 1.0 || (num_clouds as f64) > 150.0 {
            // `Main.cs:66555` band 1: `Next(40,91)` / `Next(20,91)` ×0.01.
            if event_range(&mut ev, self, 0, 3) != 0 {
                event_range(&mut ev, self, 40, 91) as f32 * 0.01
            } else {
                event_range(&mut ev, self, 20, 91) as f32 * 0.01
            }
        } else if (num_clouds as f64) > 100.0 {
            // Band 2: `Next(20,61)` / `Next(10,71)` ×0.01 — live now that
            // numClouds walks past 100 on overcast/rain days.
            if event_range(&mut ev, self, 0, 3) != 0 {
                event_range(&mut ev, self, 20, 61) as f32 * 0.01
            } else {
                event_range(&mut ev, self, 10, 71) as f32 * 0.01
            }
        } else {
            // Band 3: `Next(5,31)` / `Next(5,41)` ×0.01.
            if event_range(&mut ev, self, 0, 3) != 0 {
                event_range(&mut ev, self, 5, 31) as f32 * 0.01
            } else {
                event_range(&mut ev, self, 5, 41) as f32 * 0.01
            }
        };
        // `Main.cs:66567-66570`: the `IsRainingForever` floor —
        // `val = Math.Max(val, 0.1f)`.
        let val = if self.is_raining_forever() { val.max(0.1) } else { val };
        self.target = val; // `:66571` `Main.maxRaining = val`
    }

    /// The live `ChangeRain` tail with the power-path parameters: the
    /// `strengthOverride` arm still replaces the whole band ladder
    /// (`Main.cs:66551-66554`), the `instant` arm snaps `cloudAlpha`
    /// (`:66572-66575`), and without an override the live static ladder runs.
    #[allow(clippy::too_many_arguments)]
    fn change_rain_live_with(
        &mut self,
        ev: &mut EventRng<'_>,
        instant: bool,
        strength_override: Option<f32>,
        cloud_bg_active: f32,
        num_clouds: i32,
    ) {
        if let Some(v) = strength_override {
            // `Main.cs:66551-66554` then `:66567-66570`: the override replaces
            // the ladder, then the `IsRainingForever` floor still applies
            // (`val = Math.Max(val, 0.1f)` before `maxRaining = val`).
            self.target = if self.is_raining_forever() { v.max(0.1) } else { v };
        } else {
            self.change_rain_live_named(ev.as_deref_mut(), cloud_bg_active, num_clouds);
        }
        if instant {
            self.intensity = self.target;
        }
    }

    /// `StopRain(instant: true)` — the rain power's cache-0 arm
    /// (`CreativePowers.cs:1324`): `cloudAlpha := maxRaining` (0) at once.
    /// `StopRain` clears `Main.coinRain` in EVERY arm (`Main.cs:66470`), so
    /// the instant path clears `World.coin_rain` too (F2).
    pub(crate) fn stop_rain_instant(&mut self, world: &mut World) {
        if self.stop_rain_with(true) {
            world.coin_rain = 0; // `:66470`
        }
    }

    /// `Main.StopRain`'s body (`Main.cs:66465-66475`): the whole arm sits
    /// behind `if (!IsRainingForever)` (`:66465`), so a forever-rain world
    /// (`rainTime >= 5184000`, `:3256`) never clears. Returns whether the
    /// clear ran — the caller's `coinRain = 0` is inside the same gate.
    fn stop_rain_with(&mut self, instant: bool) -> bool {
        if self.is_raining_forever() {
            return false; // `:66465` `if (!IsRainingForever)`
        }
        self.rain_time = 0; // `:66467`
        self.raining = false; // `:66468`
        self.target = 0.0; // `:66469` `Main.maxRaining = 0f`
        // `:66471-66474`: the `instant` arm snaps `cloudAlpha` to `maxRaining`.
        if instant {
            self.intensity = self.target;
        }
        true
    }

    /// `Main.StopRain` (`Main.cs:66463-66476`): the event clears and
    /// `cloudAlpha` decays through the visual ramp. Runs the canonical
    /// `stop_rain_with(false)` ramp AND clears `World.coin_rain` (`:66470`,
    /// W4-f45) - the union's two bodies merged. A forever rain (`:66465`)
    /// leaves both the event and `coinRain` untouched.
    pub(crate) fn stop_rain(&mut self, world: &mut World) {
        if self.stop_rain_with(false) {
            world.coin_rain = 0; // `:66470` `Main.coinRain = 0` (W4-f45)
        }
    }

    /// Takes a batch of `WaterfallManager.TrySparkling` spawns (world pixels).
    /// The spawn carries the `Dust.NewDust` frame row and initial scale
    /// (`Dust.cs:170-191`); the 254 alpha is the C# fade counter TrySparkling
    /// passes (`WaterfallManager.cs:1061`).
    pub fn spawn_sparkles(
        &mut self,
        spawns: impl IntoIterator<Item = tr_core::waterfall::SparkleSpawn>,
    ) {
        for s in spawns {
            // `WaterfallManager.cs:1063` calls `Dust.NewDust(..., 43, ...)`
            // into the shared 6000-slot `Main.dust` pool (`Main.cs:1106`
            // `maxDust = 6000`; `Dust.cs:110` scans `0..6000`) with NO separate
            // sparkle cap — align the port's vec with that pool capacity
            // (c2045; the old 256 silently dropped extra spawns).
            if self.sparkles.len() >= tr_core::particles::DUST_SENTINEL {
                break;
            }
            self.sparkles.push(Sparkle {
                pos: Vec2::new(s.x, s.y),
                scale: s.scale,
                alpha: 254.0,
                rotation: 0.0,
                frame_y: s.frame_y,
            });
        }
    }

    /// `Rain.Update` (`Rain.cs:99-136`) over the fixed pool, in slot order —
    /// the C# runs it inside `DrawRain` per active slot (`Main.cs:39868-39871`);
    /// the port's 60 Hz accumulator owns the cadence (the draw stays pure).
    /// `gamePaused` folds into the caller's pause gate (`Rain.cs:101-104`);
    /// `gameMenu` never holds in-world. The death probes are the real
    /// `Collision.SolidCollision`/`WetCollision` 2x2 boxes (`:120`); the
    /// `:123` impact roll fires for ALL THREE `:120` kills (below-screen
    /// included) and NEVER for the remix kill-only arm (`:113-119`).
    ///
    /// `pool` is the splash drain seam (g67): the world tick hands it the
    /// App's `DustPool` + `SpawnCtx` (the d50 contract — the spawn rides
    /// `DustPool::new_dust` and Rain's own stream); the drop-sim tests pass
    /// `None` (no pool — the gate still rolls, the spawn is dropped).
    #[cfg(test)]
    fn update_drops(
        &mut self,
        world: &World,
        i: &RainInputs,
        pool: Option<(&mut tr_core::particles::DustPool, &tr_core::particles::SpawnCtx)>,
    ) {
        let mut local = std::mem::replace(&mut self.rng, UnifiedRandom::new(0));
        self.update_drops_rng(world, i, pool, &mut local);
        self.rng = local;
    }

    fn update_drops_rng(
        &mut self,
        world: &World,
        i: &RainInputs,
        mut pool: Option<(&mut tr_core::particles::DustPool, &tr_core::particles::SpawnCtx)>,
        rng: &mut UnifiedRandom,
    ) {
        // `:115/:120`: `screenPosition.Y + screenHeight + 100f` — the C# uses
        // the UNSCALED `Main.screenPosition` (the camera centre minus half the
        // backbuffer, `PlayerFocusedScreenPosition`) and the raw `screenHeight`,
        // so the kill line is zoom-independent (`Camera.cs:8-14`). The port's
        // camera is the same centre; no `/zoom` term.
        let view_bottom = i.camera.y + i.screen.y * 0.5;
        let bottom = view_bottom + 100.0;
        for slot in 0..MAX_DROPS {
            let mut d = self.drops[slot];
            if !d.active {
                continue;
            }
            // `:105`: `position += velocity` — runs under EVERY arm, the
            // menu/remix kill-only ones included.
            d.pos += d.vel;
            // `:106-119`: the gameMenu (+2000f) / remixWorld (+100f) kill-only
            // arms — `active = false` and NOTHING else: the :123 impact roll
            // sits inside the :120 else-if, so these arms never roll and
            // never probe collisions. The menu arm is g67b `d2dd8989`'s
            // (the earlier "gameMenu never holds in-world" fold dropped it).
            let die = if i.game_menu {
                d.pos.y > view_bottom + 2000.0
            } else if i.remix_world {
                d.pos.y > bottom
            } else {
                // `:120`: solid OR bottom OR wet — the C# `||` short-circuits,
                // so the wet probe runs only when dry AND on-screen.
                let solid =
                    crate::player::Player::solid_collision(world, d.pos.x, d.pos.y, 2.0, 2.0);
                let below = d.pos.y > bottom;
                let wet = !solid
                    && !below
                    && crate::player::wet_collision(world, d.pos.x, d.pos.y, 2.0, 2.0);
                if solid || below || wet {
                    // `:122` first: the drop dies BEFORE the roll/spawn.
                    d.active = false;
                    // `:123-133`: ONE combined branch — the gate rolls
                    // `Main.rand.Next(100)` for ALL THREE kills, the
                    // below-screen one included (`:123` sits outside the
                    // NewDust call). The g67 reading is correct (006bc04d /
                    // 40128e5d); the earlier collision-only gate was WRONG
                    // and is fixed here (docs/research/83). The gate rolls
                    // even when the dust would cull or no pool is handed;
                    // the spawn is g67's real DustPool recipe (§3 union).
                    if (rng.next_range(0, 100) as f32) < i.gfx_quality * 100.0 {
                        if let Some((p, ctx)) = pool.as_mut() {
                            self.spawn_splash(
                                p,
                                ctx,
                                world,
                                i.water_style as i32,
                                d.pos,
                                d.vel,
                                rng,
                            );
                        }
                    }
                }
                solid || below || wet
            };
            if die {
                d.active = false;
            }
            self.drops[slot] = d;
        }
    }

    /// `Rain.MakeRain` (`Rain.cs:30-92`) + `Rain.NewRain` (`:169-212`),
    /// verbatim: the attempt rate `screenWidth / MaxWorldViewSize.X * 25 *
    /// (0.25 + cloudAlpha)` with the `NPC.AnyDanger` 0.05 throttle, the
    /// player-velocity spawn window, the wind lead (`windSpeedCurrent * 15 *
    /// 40`) and the open-sky gate; per attempt `NewRain` budgets the FIRST
    /// inactive slot within `maxRain * cloudAlpha` scaled by gfxQuality, the
    /// snow-tile suppression `(1 - (snow/threshold)^2)` and `atmo^9`.
    /// RNG order per attempt: x-window roll, y roll, then (on an open tile)
    /// the scale roll and the frame roll — exactly `Rain.cs:56-57` + `:207-210`.
    fn spawn(&mut self, world: &World, i: &RainInputs, rng: &mut UnifiedRandom) {
        // `:32`: `Main.netMode == 2 || Main.gamePaused || Main.gameMenu ||
        // !ZoneRain || shimmerAlpha > 0f` early-out (the pause gate lives on
        // `allow_rain` in `tick`, `Rain.cs:32`'s other four conjuncts here).
        if !i.zone_rain
            || i.shimmer_alpha > 0.0
            || i.game_menu
            || i.is_host_netmode2
        {
            return;
        }
        // `:36`: `screenWidth / MaxWorldViewSize.X * 25f * (0.25f + cloudAlpha)`
        // - MaxWorldViewSize.X = 1920 (`Main.cs:762`).
        let mut num = i.screen.x / 1920.0 * 25.0 * (0.25 + 1.0 * self.intensity);
        // `:37-45`: the AnyDanger 0.05 cut with the >1 → <1 floor.
        if i.any_danger {
            let num2 = num;
            num *= 0.05;
            if num2 > 1.0 && num < 1.0 {
                num = 1.0;
            }
        }
        // `Main.screenPosition` — the UNSCALED view top-left (`Camera.cs:8-14`:
        // the zoom only moves the drawn region, not the spawn window).
        let view_min = i.camera - i.screen * 0.5;
        let mut attempt = 0.0_f32;
        while attempt < num {
            attempt += 1.0;
            // `:51-55`: the window widens while the player rises.
            let mut num3 = 600;
            if i.player_velocity.y < 0.0 {
                num3 += (i.player_velocity.y.abs() * 30.0) as i32;
            }
            // `:56-57`: the two window rolls (X then Y — the C# order); both on
            // the bare `Main.rand` stream (`Rain.cs:56-57`).
            let mut x = rng.next_range(
                view_min.x as i32 - num3,
                view_min.x as i32 + i.screen.x as i32 + num3,
            ) as f32;
            let y = view_min.y - rng.next_range(20, 100) as f32;
            // `:58-59`: the wind lead and the player-velocity lead.
            x -= i.wind_speed_current * 15.0 * 40.0;
            x += i.player_velocity.x * 40.0;
            // `:60-67`: the world-edge clamps.
            if x < 0.0 {
                x = 0.0;
            }
            let max_x = ((world.width - 1) * 16) as f32;
            if x > max_x {
                x = max_x;
            }
            // `:68-85`: the tile indices, clamped to the world.
            let num4 = ((x as i32) / 16).clamp(0, world.width - 1);
            let num5 = ((y as i32) / 16).clamp(0, world.height - 1);
            // `:86`: remixWorld spawns anywhere; else open sky only —
            // `!SolidTile && wall <= 0`. The `Main.gameMenu` disjunct at
            // `Rain.cs:86` is dead in C# because `:32` already returned (the
            // port's `spawn` head mirrors that early-out), so it is not a live
            // spawn-through-solids bypass here.
            let open = i.remix_world || {
                let t = world.tile(num4, num5);
                let solid = t.is_some_and(|t| {
                    t.active()
                        && !t.inactive()
                        && td::TILE_SOLID.has(t.kind)
                        && !td::TILE_SOLID_TOP.has(t.kind)
                        && !t.half_brick()
                        && t.slope() == 0
                });
                !solid && t.is_some_and(|t| t.wall == 0)
            };
            if !open {
                continue;
            }
            // `:88-89`: `NewRain(GetRainFallVelocity(), vector)` — the budget
            // rolls no RNG; the scale + frame rolls fire only on a taken slot.
            self.new_rain(Vec2::new(x, y), i, rng);
        }
    }

    /// `Rain.NewRain` (`Rain.cs:169-212`): the slot budget then the drop
    /// fields. `GetRainFallVelocity` (`:94-97`) is `(windSpeedCurrent * 18, 14)`.
    fn new_rain(&mut self, position: Vec2, i: &RainInputs, rng: &mut UnifiedRandom) {
        // `:171-175`: `num2 = (int)(maxRain * cloudAlpha)`, capped at maxRain.
        let mut num2 = (MAX_DROPS as f32 * self.intensity) as i32;
        if num2 > MAX_DROPS as i32 {
            num2 = MAX_DROPS as i32;
        }
        // `:176-178`: the depth factor is COMPUTED AND DISCARDED in the C#
        // (a bare `Math.Max(...)` statement) — no effect, kept as a note.
        // `:179-183`: the gfxQuality scale below 0.9.
        let num4 = (1.0 + i.gfx_quality) / 2.0;
        if (num4 as f64) < 0.9 {
            num2 = (num2 as f32 * num4) as i32;
        }
        // `:184-186`: the snow-tile suppression, then `atmo^9`.
        // `SceneMetrics.SnowTileThreshold` is skyblock-aware (300 low-tiles /
        // 1500 normal, `SceneMetrics.cs:154-163`); the flag rides
        // `RainInputs.skyblock_low_tiles` ← `World.skyblock_low_tiles`
        // (g67 `f8c4b659` fold, research/134 R5 — the census
        // `World::scan_skyblock_low_tiles` fills it at load/gen).
        let snow_threshold = tr_core::scene::snow_tile_threshold(i.skyblock_low_tiles) as f32;
        let num5 = (i.snow_tile_count as f32 / snow_threshold).clamp(0.0, 1.0);
        num2 = (((num2 as f32) * (1.0 - num5 * num5)) as i32 as f64
            * (i.atmo as f64).powf(9.0)) as i32;
        // `:187-191`: below 0.4 atmo nothing spawns.
        if (i.atmo as f64) < 0.4 {
            num2 = 0;
        }
        // `:192-199`: the first inactive slot within the budget.
        let mut slot = None;
        for (s, d) in self.drops.iter().enumerate().take(num2.max(0) as usize) {
            if !d.active {
                slot = Some(s);
                break;
            }
        }
        let Some(s) = slot else {
            return;
        };
        // `:205-210`: the drop fields — scale roll then frame roll (`Main.rand`).
        let scale = 1.0 + rng.next_range(-20, 21) as f32 * 0.01;
        // `:96`: `GetRainFallVelocity` — the LIVE wind, no sine term.
        let vel = Vec2::new(i.wind_speed_current * 18.0, 14.0) * scale;
        let kind = (i.water_style * 3 + rng.next_max(3) as u32) as u8;
        self.drops[s] = Drop {
            active: true,
            pos: position,
            vel,
            scale,
            // `:209`: `atan2(velocity.X, 0f - velocity.Y)`.
            rot: vel.x.atan2(-vel.y),
            kind,
        };
    }
    // W4-g11: `update_snow`/`spawn_snow` (the session-local `Snowflake`
    // vector stand-in) are retired — the ambient flakes are `Main.snowing()`
    // (`Main.cs:13297-13386`, the `main_dust.rs` port) spawning type-76 dust
    // into the shared `DustPool` at the `Main.cs:17513` slot; the pool's
    // generic `UpdateDust` pass integrates them (the 76 physics arm is the
    // d50 `dust_physics` lane's).

    /// `Rain.NewRainForced` (`Rain.cs:138-167`, g67b `5c9398ea` fold): the
    /// Eyebrella vanity drip (`Player.DoEyebrellaRainEffect`,
    /// `Player.cs:14308-14331` — the `UpdateEquips` arm `:13083-13087`,
    /// g67 `356a1ac0` fold, drained in `world_sim/player.rs`). Unlike
    /// `NewRain` it ignores cloudAlpha/snow/atmo: the budget is `maxRain` cut
    /// by the gfx `(1+q)/2` when q<0.9 (`:142-146`), then the first inactive
    /// slot takes the spawn. Returns the slot index, or `maxRain` when full
    /// (`:155-158`). RNG order: scale roll then frame roll (`:162-165`).
    pub(crate) fn new_rain_forced(
        &mut self,
        i: &RainInputs,
        position: Vec2,
        velocity: Vec2,
        rng: &mut UnifiedRandom,
    ) -> usize {
        let mut num2 = MAX_DROPS as i32; // `:141`
        let num3 = (1.0 + i.gfx_quality) / 2.0; // `:142`
        if num3 < 0.9 {
            num2 = (num2 as f32 * num3) as i32; // `:143-146`
        }
        // `:147-158`: the first inactive slot under the budget (the fixed
        // 750-slot pool keeps its holes — the same scan `new_rain` runs).
        let mut slot = None;
        for (s, d) in self.drops.iter().enumerate().take(num2.max(0) as usize) {
            if !d.active {
                slot = Some(s);
                break;
            }
        }
        let Some(s) = slot else {
            return MAX_DROPS;
        };
        // `:162-165`: scale, velocity, rotation, frame type. c26659/c26660 —
        // both rolls ride the caller's live `Main.rand` stream
        // (`UpdatePlayers` under the C# `Player.Update` swap, `Rain.cs:162/165`),
        // NOT Rain's private rng.
        let scale = 1.0 + rng.next_range(-20, 21) as f32 * 0.01;
        let vel = velocity * scale;
        let kind = (i.water_style * 3 + rng.next_max(3) as u32) as u8;
        self.drops[s] = Drop {
            active: true,
            pos: position,
            vel,
            scale,
            rot: vel.x.atan2(-vel.y),
            kind,
        };
        s
    }

    /// The `Rain.Update` splash recipe (`Rain.cs:122-134`, g67 `40128e5d`
    /// transplanted per docs/research/83 §3): one
    /// `Dust.NewDust(position - velocity, 2, 2, Dust.dustWater())` through the
    /// shared pool (the d50 contract — its rolls ride Rain's `UnifiedRandom`
    /// stream via the `DustRng` impl), then the eight
    /// slot writes on the returned index — the refused sentinel included
    /// (`Main.dust[6000]`, the sand.rs convention). The caller rolled the
    /// `Next(100) < gfxQuality * 100` gate (`:123`).
    fn spawn_splash(
        &mut self,
        pool: &mut tr_core::particles::DustPool,
        ctx: &tr_core::particles::SpawnCtx,
        world: &World,
        water_style: i32,
        pos: Vec2,
        vel: Vec2,
        rng: &mut UnifiedRandom,
    ) {
        // `Dust.dustWater()` (`Dust.cs:410-426`): the per-water-style splash id.
        let idx = pool.new_dust(
            rng,
            ctx,
            world,
            pos - vel,
            2,
            2,
            tr_core::particles::dust_water(water_style),
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        let d = pool.slot_mut(idx);
        // `:126-133` — the eight writes, in order.
        d.position.x -= 2.0;
        d.position.y += 2.0;
        d.alpha = 38;
        d.velocity *= 0.1;
        d.velocity += -vel * 0.025;
        d.velocity.y -= 2.0;
        d.scale = 0.6;
        d.no_gravity = true;
    }

    /// `Main.DrawRain` (`Main.cs:39849-39875`) — the drop pass, verbatim
    /// colour math: the 2x40 frame at `type * 4`, the light sampled at
    /// `(int)(position + 4) >> 4` per axis (`:39862`), the `* 0.85` tint and
    /// the shimmer `* (1 - shimmerAlpha)` (`:39863-39866`), drawn rotated
    /// about the top-left origin (`:39867`, `origin = Vector2.Zero`).
    /// Drawn in the always-rebuilt world-effect range (screen space, under
    /// the map batches and the interface), so the cached world instance
    /// range (G6) is unaffected by the moving drops. The C#'s in-draw
    /// `rain.Update()` (`:39868-39871`) rides the 60 Hz accumulator instead
    /// (`update_drops`) — the recorded cadence deviation.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        r: &mut SpriteRenderer,
        lookups: &assets::Lookups,
        light: &LightMap,
        brightness: f32,
        camera: Vec2,
        zoom: f32,
        screen: Vec2,
        shimmer_alpha: f32,
    ) {
        // The splash dust draws through the pool's own `DrawDust` entry
        // (`draw_splashes`, the g67 seam). `Main.DrawRain` itself has no
        // early-out beyond the drop walk: the waterfall sparkles are
        // independent `Dust` 43 slots (`Main.cs:39877-40095`) drawn by
        // `Main.DrawDust` after `DrawGore` (`Main.cs:63987`/`:63998`), so they
        // no longer draw here — [`Self::draw_sparkles`] runs at the DrawDust
        // point. The lightning flash only lerps the sky colour (`SetBackColor`,
        // `Main.cs:65624-65633`), so it is NOT a reason to draw here.
        if self.drop_count() == 0 {
            return;
        }
        let to_screen = |p: Vec2| {
            [
                (p.x - camera.x) * zoom + screen.x * 0.5,
                (p.y - camera.y) * zoom + screen.y * 0.5,
            ]
        };
        // `:39862`: `Lighting.GetColor((int)(pos.X + 4f) >> 4, ...)` — the
        // tile containing `pos + 4`, NOT the dust convention's bare `pos/16`
        // (g67d `7aaf66f0`'s census re-pin: the two differ in each cell's
        // 12..15 px band).
        let light_tile = |p: Vec2| {
            let (lx, ly) = rain_light_tile(p);
            light.get(lx, ly)
        };
        for d in &self.drops {
            if !d.active {
                continue;
            }
            let Some(uv) = lookups.rain_uv(d.kind) else {
                continue;
            };
            let c = light_tile(d.pos);
            // `:39862-39866`: the XNA byte chain (GetColor → *0.85 → shimmer).
            let tint = rain_tint(c, brightness, shimmer_alpha);
            r.push_fx_sprite_rot(
                to_screen(d.pos),
                [DROP_W * d.scale * zoom, DROP_H * d.scale * zoom],
                uv,
                tint,
                d.rot,
            );
        }
        // W4-g11: the snow-flake draw retired with the `Snowflake` vector —
        // the type-76 pool slots draw through the dust lane (`Main.DrawDust`,
        // the d50 draw pass), not here.
    }

    /// `Main.DrawDust`'s generic path (`Main.cs:39877-40095`) for the
    /// `WaterfallManager.TrySparkling` `Dust` 43 sparkles: `GetAlpha`'s
    /// type-43 arm (`Dust.cs:2762-2765`) and
    /// `GetVisualScale`/`GetVisualRotation` (`Dust.cs:2852-2865`), drawn at
    /// the `(4, 4)` origin. Runs at the `Main.DrawDust` position after
    /// `DrawGore` (`Main.cs:63987`/`:63998`) — NOT from `Rain::draw` — with
    /// the shared cull-rect deactivation (`:39881`/`:39896` +
    /// `:40087-40090`), the `Main.maxDustToDraw` scan bound (`:39885`) and
    /// the `Color.Black` kill (`:40082-40085`), exactly like [`draw_splashes`].
    /// The private `Vec<Sparkle>` lane still orders its entries apart from
    /// the shared `Main.dust` slots (documented deviation).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_sparkles(
        &mut self,
        r: &mut SpriteRenderer,
        lookups: &assets::Lookups,
        light: &LightMap,
        brightness: f32,
        camera: Vec2,
        zoom: f32,
        screen: Vec2,
        max_dust_to_draw: i32,
    ) {
        // `:39881`: the cull rect off `Main.screenPosition` (same as
        // [`draw_splashes`]).
        let cull = splash_cull_rect(camera - screen * 0.5, screen);
        // `Main.cs:39885`: the scan is bounded by `Main.maxDustToDraw`.
        let limit = (max_dust_to_draw.max(0) as usize).min(tr_core::particles::DUST_SENTINEL);
        let to_screen = |p: Vec2| {
            [
                (p.x - camera.x) * zoom + screen.x * 0.5,
                (p.y - camera.y) * zoom + screen.y * 0.5,
            ]
        };
        let mut idx = 0usize;
        self.sparkles.retain(|s| {
            let i = idx;
            idx += 1;
            // Past `maxDustToDraw`: outside DrawDust's scan (the C# leaves
            // those slots untouched — neither drawn nor deactivated).
            if i >= limit {
                return true;
            }
            // `:39896` + `:40087-40090`: off-rect → deactivate, no draw.
            if !dust_in_cull_rect(s.pos, cull) {
                return false;
            }
            // The spawn row (`Dust.cs:175-182`): `frame.X = 10 * Type` (430 for
            // type 43) and `frame.Y = 10 * Next(3)`, already in SHEET PIXELS —
            // `s.frame_y` stores the `frame.Y` value verbatim, so pass it as-is
            // (the old `* 10` sampled rows 0/100/200 instead of 0/10/20).
            let Some(uv) = lookups.dust_uv(430, s.frame_y as i32, 8, 8) else {
                return true;
            };
            // `:40035`: `Lighting.GetColor((int)(pos.X + 4) / 16, …)` bytes.
            let raw = light_at(light, s.pos + Vec2::splat(4.0));
            let num = brightness * 255.0;
            let byte = |v: f32| ((v * num) as i32).min(255).max(0) as u8;
            let new_color = tr_core::particles::Color::new(
                byte(raw[0]),
                byte(raw[1]),
                byte(raw[2]),
                255,
            );
            // `WaterfallManager.cs:1063`: `Dust.NewDust(..., 43, ..., 254,
            // Color.White, 0.5f)` — the spawn colour is `Color.White` (packed
            // non-zero), so the generic `DrawDust` path (`Main.cs:40040`
            // `GetAlpha`, then `:40073-40080` the `GetColor` overlay) draws the
            // type-43 sparkle TWICE: the base quad and its identical White
            // overlay (c2046).
            let d = tr_core::particles::Dust {
                dust_type: 43,
                color: tr_core::particles::Color::WHITE,
                alpha: s.alpha as i32,
                scale: s.scale,
                rotation: s.rotation,
                ..Default::default()
            };
            let tint_color = tr_core::dust_table::get_alpha(&d, new_color);
            let normalise = |c: tr_core::particles::Color| {
                [
                    c.r as f32 / 255.0,
                    c.g as f32 / 255.0,
                    c.b as f32 / 255.0,
                    c.a as f32 / 255.0,
                ]
            };
            let tint = normalise(tint_color);
            // The `(4, 4)` origin (`:40072`), same rotated-anchor emulation as
            // the splash pass.
            let anchor = to_screen(s.pos);
            let origin = 4.0 * s.scale * zoom;
            let (sin, cos) = s.rotation.sin_cos();
            let pos = [
                anchor[0] - (origin * cos - origin * sin),
                anchor[1] - (origin * sin + origin * cos),
            ];
            let size = [8.0 * s.scale * zoom, 8.0 * s.scale * zoom];
            r.push_fx_sprite_rot(pos, size, uv, tint, s.rotation);
            // `:40073-40080`: `dust.color.PackedValue != 0` (White) → the
            // `GetColor(newColor)` overlay pass at the same quad (`Dust.cs`
            // `GetColor` with White returns `newColor` itself).
            if d.color != tr_core::particles::Color::default() {
                let overlay = tr_core::dust_table::get_color(&d, tint_color);
                if overlay != tr_core::particles::Color::default() {
                    r.push_fx_sprite_rot(pos, size, uv, normalise(overlay), s.rotation);
                }
            }
            // `:40082-40085`: `newColor == Color.Black` deactivates.
            tint_color != tr_core::particles::Color::new(0, 0, 0, 255)
        });
    }
}

/// `Main.DrawRain`'s light-sample tile (`Main.cs:39862`):
/// `Lighting.GetColor((int)(rain.position.X + 4f) >> 4, (int)(…Y + 4f) >> 4)` —
/// the tile containing `pos + 4`, arithmetic-shifted. Differs from the dust
/// convention (`:40035`'s `(pos+4)/16`, [`light_at`]) in the 12..15 px band of
/// each cell, where the `+4` crosses the tile edge. (g67d `7aaf66f0`'s
/// `rain_light_tile`, extracted so the draw closure and the witness share it —
/// the d130 retire compose; the semantics were already in the inline closure.)
pub(crate) fn rain_light_tile(p: Vec2) -> (i32, i32) {
    (((p.x + 4.0) as i32) >> 4, ((p.y + 4.0) as i32) >> 4)
}

/// `Main.DrawRain`'s colour chain (`Main.cs:39862-39866`) as XNA bytes:
/// `Lighting.GetColor` truncates `light * 255` per channel and clamps at 255
/// (`Lighting.cs:222-250`, alpha 255), `* 0.85f` byte-casts every channel,
/// then `shimmerAlpha > 0` multiplies by `1 - shimmerAlpha` with another byte
/// cast. Returns the normalised `[f32; 4]` the sprite pipeline consumes.
pub(crate) fn rain_tint(light: [f32; 3], brightness: f32, shimmer_alpha: f32) -> [f32; 4] {
    // `Lighting.GetColor` multiplies the raw sample by `GlobalBrightness`
    // before the `*255` (`Lighting.cs:230`, the `:39862` call site).
    let num = brightness * 255.0;
    let byte = |v: f32| ((v * num).min(255.0) as i32) as u8;
    let c = [byte(light[0]), byte(light[1]), byte(light[2]), 255u8];
    let mut out = [0.0; 4];
    for k in 0..4 {
        let mut b = (c[k] as f32 * 0.85) as i32 as u8;
        if shimmer_alpha > 0.0 {
            b = (b as f32 * (1.0 - shimmer_alpha)) as i32 as u8;
        }
        out[k] = b as f32 / 255.0;
    }
    out
}

/// The splash-dust family — every id `Dust.dustWater()` (`Dust.cs:410-426`)
/// can return: the water-style-0 default 33 and the per-style rows
/// 98..=105 / 123 / 288. The `DrawDust` entry ([`draw_splashes`]) filters on
/// it; the per-tick physics is the shared `tr_core::dust_physics::type_chain`
/// (the `update_dust` loop, `particles.rs:465`).
pub(crate) fn is_splash_type(t: i32) -> bool {
    matches!(t, 33 | 98..=105 | 123 | 288)
}

/// `Main.DrawDust`'s generic path (`Main.cs:39877-40095`, g67 `40128e5d`
/// transplanted) over the pool's splash-family slots (`dustWater()`,
/// [`is_splash_type`]): the light sample at `(position + 4) / 16`
/// (`:40035`), the `GetAlpha` tint (`:40040`, the default formula for the
/// whole family — `dust_table`), the `(4, 4)` origin rotated draw at
/// `GetVisualScale` (`:40072`), the `GetColor` overlay when the spawn colour
/// is non-zero (`:40073-40080`, never for rain — `default(Color)`), and the
/// full-dark kill (`:40082`). The scan is bounded by the live
/// `Main.maxDustToDraw` (`:39885`, `:17341-17348`), exactly like DrawDust.
///
/// The 4×4 on-screen cull rect (`:39881`/`:39896`) is ported verbatim
/// (g67b `2c452eddb` fold — the earlier "documented widening" was WRONG):
/// `Main.DrawDust`'s live rect is the ±1000/±1050 slack box
/// (`screenPosition + (-1000, -1050, screenWidth+2000, screenHeight+2100)`
/// — `:39881` overwrites `:39880`'s ±500/±50 box; the trail types'
/// `rectangle = rectangle2` restore at `:39894` is a no-op because both
/// hold the same wide rect). A dust whose 4×4 box misses it is DEACTIVATED
/// (`:40087-40090`'s else arm), not merely skipped. The rect is world-px
/// (no zoom term), mapped through the camera-centred view's top-left.
pub(crate) fn draw_splashes(
    pool: &mut tr_core::particles::DustPool,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    max_dust_to_draw: i32,
) {
    // `Main.cs:39885` walks `i < Main.maxDustToDraw` (6000 -> 1000 by gfx
    // quality, `:17341-17348`), never the whole pool.
    let limit = (max_dust_to_draw.max(0) as usize).min(tr_core::particles::DUST_SENTINEL);
    for i in 0..limit {
        draw_splash_slot(pool, i, r, lookups, light, brightness, camera, zoom, screen);
    }
}

/// One slot of the splash-dust pass (the `Main.DrawDust` loop body,
/// `Main.cs:39896-40090`): `draw.rs` calls this from the single slot-ordered
/// `DrawDust` walk so the splashes share the C# slot order with the other
/// families. Inactive / non-[`is_splash_type`] slots are a no-op.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_splash_slot(
    pool: &mut tr_core::particles::DustPool,
    i: usize,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) {
    // `:39881`: the cull rect off `Main.screenPosition` (the UNSCALED view
    // top-left — `Camera.cs:8-14`; the rect is zoom-independent).
    let screen_pos = camera - screen * 0.5;
    let cull = splash_cull_rect(screen_pos, screen);
    if !pool.slot(i).active || !is_splash_type(pool.slot(i).dust_type) {
        return;
    }
    let d = *pool.slot(i);
    // `:39896` + `:40087-40090`: outside the rect → deactivate, no draw.
    if !dust_in_cull_rect(d.position, cull) {
        pool.slot_mut(i).active = false;
        return;
    }
        // `:40035`: `Lighting.GetColor((int)((double)pos.X + 4.0) / 16, …)`
        // as XNA bytes (the gore-pass convention, `render/gore.rs`).
        let raw = light_at(light, d.position + Vec2::splat(4.0));
        // `Lighting.GetColor`'s `GlobalBrightness` multiply (`Lighting.cs:230`).
        let num = brightness * 255.0;
        let byte = |v: f32| ((v * num) as i32).min(255).max(0) as u8;
        let new_color = tr_core::particles::Color::new(
            byte(raw[0]),
            byte(raw[1]),
            byte(raw[2]),
            255,
        );
        let tint = tr_core::dust_table::get_alpha(&d, new_color);
        // `:40087`/`:40072`: the visual scale and rotation (304-only pins
        // never fire for this family).
        let scale = tr_core::dust_table::get_visual_scale(&d);
        let rot = tr_core::dust_table::get_visual_rotation(&d);
        let Some(uv) = lookups.dust_uv(d.frame_x, d.frame_y, d.frame_w as u32, d.frame_h as u32)
        else {
            return;
        };
        // The `(4, 4)` origin (`:40072`): XNA rotates about `position` with
        // the origin scaled by scale·zoom — the rotated top-left is
        // `anchor − R(rot)·(origin·scale·zoom)` (the gore `plan_quad`
        // emulation, `render/gore.rs:190-200`).
        let anchor = [
            (d.position.x - camera.x) * zoom + screen.x * 0.5,
            (d.position.y - camera.y) * zoom + screen.y * 0.5,
        ];
        let origin = 4.0 * scale * zoom;
        let (s, co) = rot.sin_cos();
        let pos = [
            anchor[0] - (origin * co - origin * s),
            anchor[1] - (origin * s + origin * co),
        ];
        let size = [
            d.frame_w as f32 * scale * zoom,
            d.frame_h as f32 * scale * zoom,
        ];
        let tint_f = [
            tint.r as f32 / 255.0,
            tint.g as f32 / 255.0,
            tint.b as f32 / 255.0,
            tint.a as f32 / 255.0,
        ];
        r.push_fx_sprite_rot(pos, size, uv, tint_f, rot);
        // `:40073-40080`: the overlay only when the spawn colour is packed
        // non-zero — rain spawns `default(Color)`, so this arm is dead here
        // but kept verbatim for the family's other future spawners.
        if d.color != tr_core::particles::Color::default() {
            let overlay = tr_core::dust_table::get_color(&d, tint);
            if overlay != tr_core::particles::Color::default() {
                r.push_fx_sprite_rot(
                    pos,
                    size,
                    uv,
                    [
                        overlay.r as f32 / 255.0,
                        overlay.g as f32 / 255.0,
                        overlay.b as f32 / 255.0,
                        overlay.a as f32 / 255.0,
                    ],
                    rot,
                );
            }
        }
        // `:40082-40085`: `newColor == Color.Black` deactivates — XNA's
        // Black is `(0, 0, 0, 255)` (packed 0xFF000000), so only an
        // alpha-0 dust in full dark dies; a faded dust in the dark draws
        // invisibly and survives, exactly like the C#.
        if tint == tr_core::particles::Color::new(0, 0, 0, 255) {
            pool.slot_mut(i).active = false;
        }
}

/// `Main.DrawDust`'s on-screen cull rect (`Main.cs:39881`, g67b `2c452eddb`
/// fold): the ±1000/±1050 slack box off `Main.screenPosition` —
/// `(screenX-1000, screenY-1050, screenWidth+2000, screenHeight+2100)`.
/// `:39880`'s ±500/±50 box is overwritten before the loop; the trail
/// types' `:39894` restore copies the SAME wide rect back, so one rect
/// covers the whole family. World px, no zoom term. Returns `(x, y, w, h)`.
pub(crate) fn splash_cull_rect(screen_pos: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    (
        cull_i32(screen_pos.x).wrapping_sub(1000),
        cull_i32(screen_pos.y).wrapping_sub(1050),
        screen.x as i32 + 2000,
        screen.y as i32 + 2100,
    )
}

/// The C# unchecked `(int)` cast for the DrawDust geometry (`Main.cs:39881`,
/// `:39896`): NaN and any out-of-range value become `i32::MIN` like the x86
/// `cvttss2si` the vanilla runs (`particles::csharp_int_cast` is the private
/// tr-core twin; `dust_draw::cull_i32` delegates here). Rust's `as i32`
/// saturates instead (a18-dd1-4).
pub(crate) fn cull_i32(x: f32) -> i32 {
    if (-2147483648.0..2147483648.0).contains(&x) {
        x as i32
    } else {
        i32::MIN
    }
}

/// `Main.cs:39896`: `new Rectangle((int)pos.X, (int)pos.Y, 4, 4).Intersects(rect)`
/// — XNA's strict-`<` intersection on both axes (the `Dust.cs:98` spawn-cull
/// convention). A miss means the `:40087-40090` else arm deactivates the dust.
pub(crate) fn dust_in_cull_rect(position: Vec2, rect: (i32, i32, i32, i32)) -> bool {
    let (rx, ry, rw, rh) = rect;
    let sx = cull_i32(position.x);
    let sy = cull_i32(position.y);
    rx < sx + 4 && sx < rx + rw && ry < sy + 4 && sy < ry + rh
}
// W4-g11: the `rain_zone` surface approximation retired with `spawn_snow` —
// `Main.snowing()` gates on `SceneMetrics.SnowTileCount`/`SurfaceAtmospherics`
// (`Main.cs:13305`), not a camera-column probe.

/// `Lighting.GetColor` for a world-space point. A sample outside the processed
/// light rect returns `Vector3.Zero` in the C# (`LightingEngine.cs:65-74`) —
/// [`LightMap::get`] already does that, so the coordinates are not clamped.
///
/// An empty map (`w/h == 0`, no processed area) reads the same zero: the C#
/// out-of-rect value (`LightingEngine.cs:68-77`), which `Lighting.GetColor`
/// packs to `Color.Black` and the DrawDust black-kill deactivates
/// (`Main.cs:40082-40085`). (a17-rain-05-6 closed: the old `[1.0; 3]`
/// full-bright arm had no C# counterpart.)
pub(crate) fn light_at(light: &LightMap, p: Vec2) -> [f32; 3] {
    if light.w <= 0 || light.h <= 0 {
        return [0.0; 3];
    }
    let tx = (p.x / tr_core::TILE_PX) as i32;
    let ty = (p.y / tr_core::TILE_PX) as i32;
    light.get(tx, ty)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    fn ground() -> World {
        let mut w = World::new("rain".into(), 64, 64);
        for x in 0..64 {
            for y in 30..64 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    /// The per-tick inputs the tests run under: zoom 1, dry wind, no player,
    /// open ZoneRain, full quality — the `MakeRain` gate passes.
    fn inputs() -> RainInputs {
        RainInputs {
            camera: Vec2::new(32.0 * 16.0, 25.0 * 16.0),
            screen: Vec2::new(1600.0, 200.0),
            zoom: 1.0,
            day_rate: 1,
            wind_speed_current: 0.0,
            player_velocity: Vec2::ZERO,
            shimmer_alpha: 0.0,
            atmo: 1.0,
            snow_tile_count: 0,
            skyblock_low_tiles: false,
            zone_rain: true,
            water_style: 0,
            any_danger: false,
            gfx_quality: 1.0,
            remix_world: false,
            game_menu: false,
            is_host_netmode2: false,
        }
    }

    fn run(rain: &mut Rain, w: &World, n: usize) {
        let i = inputs();
        for _ in 0..n {
            rain.update(w, &i, 1.0 / 60.0, None);
        }
    }

    /// The pool + ctx the splash drain needs — the camera-centred view the
    /// `run` helper uses, full dust budget (g67's `splash_ctx`, adapted).
    fn splash_ctx() -> tr_core::particles::SpawnCtx {
        crate::app::spawn_ctx_from(
            false,
            false,
            Vec2::new(32.0 * 16.0, 25.0 * 16.0),
            Vec2::new(1600.0, 200.0),
            1.0,
            6000,
        )
    }

    /// The live splash-dust population (`dustWater()`'s family,
    /// `Dust.cs:410-426`).
    fn splash_count(pool: &tr_core::particles::DustPool) -> usize {
        pool.slots()[..tr_core::particles::DUST_SENTINEL]
            .iter()
            .filter(|d| d.active && is_splash_type(d.dust_type))
            .count()
    }

    /// The PRODUCTION splash-physics arm: `Dust.UpdateDust`'s
    /// `308|33|52|266|98..=105|123|288` block (`Dust.cs:1909-1949`) through
    /// `tr_core::dust_physics::type_chain` — the same copy the shared
    /// `update_dust` loop runs (`particles.rs:465`). The g67 witnesses drive
    /// the executed code instead of a local duplicate.
    fn splash_chain(d: &mut tr_core::particles::Dust, world: &World) {
        let solid = |p: Vec2, w: f32, h: f32| {
            crate::player::Player::solid_collision(world, p.x, p.y, w, h)
        };
        let wet = |p: Vec2, w: f32, h: f32| {
            crate::player::wet_collision(world, p.x, p.y, w, h)
        };
        let light = |_: i32, _: i32| tr_core::particles::Color::default();
        let mut spawns: Vec<tr_core::dust_physics::DustChildSpawn> = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut env = tr_core::dust_physics::DustPhysicsEnv {
            world,
            show_sandstorm_visuals: false,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        tr_core::dust_physics::type_chain(d, &mut rng, &mut env);
    }

    #[test]
    fn forced_rain_spawns_drops_that_die_on_the_ground() {
        let w = ground();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        let i = inputs();
        for _ in 0..120 {
            rain.update(&w, &i, 1.0 / 60.0, Some((&mut pool, &ctx)));
        }
        assert!(rain.drop_count() > 100, "drops {}", rain.drop_count());
        // `ground()` is 64 tall — SolidCollision/WetCollision clamp their
        // scan at `height - 40` (row 24), so the row-30 floor is invisible
        // and the drops die BELOW-SCREEN. The :120 gate rolls for that kill
        // too (the combined :117 branch — W4-d130 reconcile), so at quality
        // 1 the impacts still leave splash dust at a steady state — the
        // spawn's own off-screen cull (margin 400 at dCount 0) keeps the
        // just-below-view dust (`Rain.cs:122`'s `dustWater()` = 33 here).
        assert!(splash_count(&pool) > 0, "impacts should leave splashes");
        assert!(
            pool.slots()[..tr_core::particles::DUST_SENTINEL]
                .iter()
                .any(|d| d.active && d.dust_type == 33),
            "the water-style-0 splash type"
        );
    }


    /// W4-g73 retire phase (re-grafted at batch-K onto d130's RainInputs
    /// shape) — `Rain.NewRain` reads the STORED `Main.waterStyle`
    /// (`Rain.cs:210`: `type = waterStyle*3 + Next(3)`), not a spawn-time
    /// camera re-derivation: the fountain head arm's colour
    /// (`SceneMetrics.cs:485-530`, latched by `update_rain` into
    /// `RainInputs.water_style`) reaches the drop frame types. The fixture
    /// camera derives OCEAN (13) from the 64-wide world's edge rule — a
    /// flowing underground-desert fountain (colour 12) must override it:
    /// every drop kind lands in 36..=38, never 39..=41.
    #[test]
    fn the_stored_fountain_water_style_feeds_the_drop_frame_types() {
        let w = ground();
        let camera = Vec2::new(32.0 * 16.0, 25.0 * 16.0);
        // The fixture world's beach band -> bgStyle 4 -> water 13.
        let mut metrics = tr_core::scene::SceneMetrics::new();
        metrics.tile_center = ((camera.x / 16.0) as i32, (camera.y / 16.0) as i32);
        assert_eq!(crate::biome::calculate_water_style(&w, &metrics, 4), 13);
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        // The `update_rain` latch with a flowing colour-12 fountain.
        let style =
            crate::biome::calculate_water_style_with_fountain(&w, &metrics, 4, 12) as u32;
        assert_eq!(style, 12);
        let i = RainInputs { water_style: style, ..inputs() };
        for _ in 0..120 {
            rain.update(&w, &i, 1.0 / 60.0, None);
        }
        assert!(
            rain.drop_count() > 0,
            "the fixture must spawn drops before the gate is witnessed"
        );
        assert!(
            rain.drops.iter().filter(|d| d.active).all(|d| (36..=38).contains(&d.kind)),
            "every live drop rides the fountain style 12, not the biome's 13"
        );
    }
    #[test]
    fn calm_weather_has_no_drops() {
        // a17-rain-06-2: the calm switch is the load-bearing gate here, so
        // drive the event machine directly instead of a forced, never-spawning
        // instance (the old body could not fail with the switch removed).
        let mut w = rain_world();
        let mut calm = Rain::with_forced(9, None, true);
        let state = calm.rng.clone();
        calm.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(calm.rng, state, "the calm switch skips every event roll");
        assert_eq!(calm.max_raining(), 0.0);
        assert!(!calm.is_raining());
        // The same call without the switch DOES draw the first start roll, so
        // the stream assertion above is not vacuous.
        let mut live = Rain::with_forced(9, None, false);
        let live_state = live.rng.clone();
        live.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert_ne!(live.rng, live_state, "without the switch the first arm rolls");
        assert_eq!(calm.drop_count(), 0);
        assert_eq!(calm.visual_alpha(), 0.0);
    }

    /// One drop pinned into a fixed slot at an exact position, so the NEXT
    /// `update_drops` step moves it to `pos + vel` and the kill arm is
    /// deterministic. `update_drops` is called directly — no spawn, no ramp.
    fn pin_drop(rain: &mut Rain, slot: usize, pos: Vec2, vel: Vec2) {
        rain.drops[slot] = Drop {
            active: true,
            pos,
            vel,
            scale: 1.0,
            rot: 0.0,
            kind: 0,
        };
    }

    /// W4-g11 keep-one: the snow biome suppresses rain drops; the flakes are
    /// `Main.snowing()`'s type-76 pool spawns (`main_dust.rs` witnesses pin
    /// the draw sequence) — Rain itself carries no snow state any more.
    #[test]
    fn the_impact_gate_rolls_for_all_three_kills() {
        // W4-d130 reconcile witness — `Rain.cs:117-131`: the ONE combined
        // branch rolls `Next(100) < gfxQuality*100` for the solid kill, the
        // below-screen kill AND the wet kill. Hand-derived on Rain's stream:
        // each kill consumes exactly ONE gate draw at quality 0 (the gate
        // fails, no splash); g67's 40128e5d reading, re-verified against
        // Rain.cs:99-136 (docs/research/83).
        // (a) below-screen: an all-air world, camera bottom + 100 = 600;
        // the drop steps to y 605 > 600, dry and on-screen-solid-free.
        let mut w = World::new("air".into(), 64, 64);
        let mut rain = Rain::with_forced(7, Some(0.0), false);
        let mut i = inputs();
        i.gfx_quality = 0.0; // the gate FAILS after its one draw — no splash
        pin_drop(&mut rain, 3, Vec2::new(500.0, 591.0), Vec2::new(0.0, 14.0));
        let mut r = StreamReplay(rain.rng.clone());
        let _gate = r.next(0, 100);
        rain.update_drops(&w, &i, None);
        assert!(!rain.drops[3].active, "the below-screen kill fired");
        assert_eq!(rain.rng, r.0, "exactly ONE draw: the gate");
        // (b) quality 0 never splashes but STILL rolls — the positive arm:
        // at quality 1 the same below-screen kill splashes (the real
        // DustPool recipe consumes its six default-block draws behind the
        // gate — g67's lane, transplanted).
        let mut zero = Rain::with_forced(7, Some(0.0), false);
        let mut zi = inputs();
        zi.gfx_quality = 0.0;
        pin_drop(&mut zero, 0, Vec2::new(500.0, 591.0), Vec2::new(0.0, 14.0));
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        let state = zero.rng.clone();
        zero.update_drops(&w, &zi, Some((&mut pool, &ctx)));
        assert_ne!(zero.rng, state, "the gate rolls even at quality 0");
        assert_eq!(splash_count(&pool), 0, "quality 0: no splash");
        let mut one = Rain::with_forced(7, Some(0.0), false);
        pin_drop(&mut one, 0, Vec2::new(500.0, 591.0), Vec2::new(0.0, 14.0));
        one.update_drops(&w, &inputs(), Some((&mut pool, &ctx))); // quality 1
        assert!(
            splash_count(&pool) > 0,
            "the below-screen kill SPLASHES at quality 1"
        );
        // (c) the solid kill: a TALL world — the probes clamp their scan at
        // `height - 40` (`Collision.cs:2708`/`:1594`), so the floor must sit
        // UNDER row 88 (128 - 40). Floor row 80 (y 1280); the drop steps to
        // y 1282 inside it, well above the view bottom (1500).
        let mut tall = World::new("rain-tall".into(), 64, 128);
        for x in 0..64 {
            let idx = tall.index(x, 80);
            tall.tiles[idx] = Tile {
                kind: 1,
                ..Default::default()
            };
            tall.tiles[idx].flags |= FLAG_ACTIVE;
        }
        tall.compute_column_surface();
        tall.compute_chunks();
        let mut solid_rain = Rain::with_forced(7, Some(0.0), false);
        let mut si = inputs();
        si.camera = Vec2::new(512.0, 1300.0);
        si.gfx_quality = 0.0;
        pin_drop(&mut solid_rain, 1, Vec2::new(500.0, 1268.0), Vec2::new(0.0, 14.0));
        let mut r = StreamReplay(solid_rain.rng.clone());
        let _gate = r.next(0, 100);
        solid_rain.update_drops(&tall, &si, None);
        assert!(!solid_rain.drops[1].active, "the solid kill fired");
        assert_eq!(solid_rain.rng, r.0, "solid kill: ONE gate draw");
        // (d) the wet kill: the same floor as a full liquid tile — the wet
        // probe's surface is `tileY + (256-liquid)/32*2` (`Collision.cs`
        // arm, `player.rs::wet_collision`); the drop steps into it dry-solid-
        // free and dies with the SAME single gate draw.
        let mut wet_w = World::new("rain-wet".into(), 64, 128);
        for x in 0..64 {
            let idx = wet_w.index(x, 80);
            wet_w.tiles[idx].liquid = 255;
        }
        wet_w.compute_column_surface();
        wet_w.compute_chunks();
        let mut wet_rain = Rain::with_forced(7, Some(0.0), false);
        pin_drop(&mut wet_rain, 2, Vec2::new(500.0, 1268.0), Vec2::new(0.0, 14.0));
        let mut r = StreamReplay(wet_rain.rng.clone());
        let _gate = r.next(0, 100);
        wet_rain.update_drops(&wet_w, &si, None);
        assert!(!wet_rain.drops[2].active, "the wet kill fired");
        assert_eq!(wet_rain.rng, r.0, "wet kill: ONE gate draw");
        // The quality-0 no-splash arms: one pool shared across (b)'s zero
        // run and these — `None` above spawns nothing, the pool still holds
        // only (b)'s single quality-1 dust, never a quality-0 one.
        assert_eq!(splash_count(&pool), 1, "only the quality-1 kill spawned");
    }

    #[test]
    fn the_remix_kill_arm_never_rolls() {
        // `Rain.cs:110-116`: the remixWorld arm is `active = false` ONLY —
        // the :120 gate sits inside the :117 else-if, which never runs when
        // remixWorld holds. No draw, no splash (g67 folded this arm out;
        // the d130 core keeps it — docs/research/83).
        let w = World::new("air".into(), 64, 64);
        let mut rain = Rain::with_forced(7, Some(0.0), false);
        let mut i = inputs();
        i.remix_world = true;
        pin_drop(&mut rain, 5, Vec2::new(500.0, 591.0), Vec2::new(0.0, 14.0));
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        let state = rain.rng.clone();
        rain.update_drops(&w, &i, Some((&mut pool, &ctx)));
        assert!(!rain.drops[5].active, "the remix bottom kill fired");
        assert_eq!(rain.rng, state, "the remix arm consumes NO roll");
        assert_eq!(splash_count(&pool), 0, "the remix arm never splashes");
    }

    #[test]
    fn snow_tiles_suppress_the_rain_budget_not_the_event() {
        // `Rain.cs:184-186`: `num2 *= 1 - (SnowTileCount/1500)^2` — at the
        // threshold the budget is 0 and NO drops spawn even with ZoneRain up
        // (vanilla's snowfall is `Main.snowing()`'s dust, `crate::snow`, not
        // a rain-rig mode). Half the threshold keeps 3/4 of the budget.
        let w = ground();
        let mut full = Rain::with_forced(17, Some(1.0), false);
        let mut i = inputs();
        i.snow_tile_count = tr_core::scene::thresholds::SNOW_TILE_NORMAL;
        for _ in 0..120 {
            full.update(&w, &i, 1.0 / 60.0, None);
        }
        // The force pin re-arms `raining` every tick, so an `is_raining`
        // assertion here would be tautological (a20-s20-4); the snow arm only
        // scales the slot budget (`Rain.cs:184-186`).
        assert_eq!(full.drop_count(), 0, "the snow suppression zeroes the budget");

        let mut half = Rain::with_forced(17, Some(1.0), false);
        i.snow_tile_count = tr_core::scene::thresholds::SNOW_TILE_NORMAL / 2;
        for _ in 0..120 {
            half.update(&w, &i, 1.0 / 60.0, None);
        }
        assert!(half.drop_count() > 0, "3/4 of the budget still spawns");
    }

    /// The `Rain.NewRain` budget gate (`Rain.cs:184-191`): the `atmo^9` scaling
    /// and the `atmo < 0.4` outright zero. Vanilla has NO snow-mode rain gate —
    /// snow only scales the slot budget (`:184-186`), so this witness pins the
    /// atmo factor alone.
    #[test]
    fn the_atmo_gate_and_power_nine_shape_the_budget() {
        // `Rain.cs:187-191`: `num2 = (int)(num2 * atmo^9)`, and `atmo < 0.4`
        // zeroes it outright. At atmo 0.8 the budget is 750 * 0.8^9 ≈ 100.
        let w = ground();
        let mut low = Rain::with_forced(19, Some(1.0), false);
        let mut i = inputs();
        i.atmo = 0.39;
        for _ in 0..60 {
            low.update(&w, &i, 1.0 / 60.0, None);
        }
        assert_eq!(low.drop_count(), 0, "below 0.4 nothing spawns");
        let mut mid = Rain::with_forced(19, Some(1.0), false);
        i.atmo = 0.8;
        for _ in 0..60 {
            mid.update(&w, &i, 1.0 / 60.0, None);
        }
        let budget = (750.0_f64 * 0.8_f64.powf(9.0)) as usize;
        assert!(mid.drop_count() > 0);
        assert!(
            mid.drop_count() <= budget,
            "drops {} exceed the atmo^9 budget {}",
            mid.drop_count(),
            budget
        );
    }

    #[test]
    fn the_fall_velocity_reads_the_live_wind() {
        // `Rain.cs:94-97` + `:208-209`: `velocity = (windSpeedCurrent * 18,
        // 14) * scale`, `rotation = atan2(v.X, -v.Y)` — the frozen seed-time
        // wind snapshot + sine term are retired (W4-d130).
        let w = ground();
        let mut rain = Rain::with_forced(23, Some(1.0), false);
        let mut i = inputs();
        i.wind_speed_current = 0.5;
        rain.update(&w, &i, 1.0 / 60.0, None);
        // `Rain.cs:36-83` spawns the whole frame batch (`screen/1920 * 25 *
        // (0.25 + cloudAlpha)` candidates) on every tick at intensity 1 —
        // the batch is live immediately, not ramped per tick.
        assert!(rain.drop_count() > 0);
        for _ in 0..600 {
            rain.update(&w, &i, 1.0 / 60.0, None);
        }
        assert!(rain.drop_count() > 0);
        // The C# reads the LIVE `Main.windSpeedCurrent` at spawn (`Rain.cs:96`),
        // so change it between ticks: a construction-time snapshot would leave
        // every later drop on the old value. Free slot 0 so the tick definitely
        // takes one new spawn (the first inactive slot is chosen).
        rain.drops[0].active = false;
        i.wind_speed_current = -0.8;
        rain.update(&w, &i, 1.0 / 60.0, None);
        let mut new_wind_drops = 0;
        for d in rain.drops.iter().filter(|d| d.active) {
            let old = 0.5 * 18.0 * d.scale;
            let new = -0.8 * 18.0 * d.scale;
            assert!(
                (d.vel.x - old).abs() < 1e-4 || (d.vel.x - new).abs() < 1e-4,
                "vx {} is neither wind 0.5 ({}) nor wind -0.8 ({})",
                d.vel.x,
                old,
                new
            );
            if (d.vel.x - new).abs() < 1e-4 {
                new_wind_drops += 1;
            }
            assert!((d.vel.y - 14.0 * d.scale).abs() < 1e-4);
            assert!((d.rot - d.vel.x.atan2(-d.vel.y)).abs() < 1e-6);
            assert!((0.8..=1.2).contains(&d.scale), "scale {}", d.scale);
            assert!(d.kind < 3, "waterStyle 0 frames 0..2, got {}", d.kind);
        }
        assert!(
            new_wind_drops > 0,
            "a drop spawned after the change carries the new wind"
        );
    }

    #[test]
    fn test_DW_d130_make_rain_replay_matches_the_csharp_draw_order() {
        // One pinned tick of `MakeRain`/`NewRain` replayed straight from the
        // C# on the Rain stream: 27 attempts at the 1600-px rate
        // (`1600/1920 * 25 * 1.25 = 26.04`, `i < num` admits i = 0..26), each
        // rolling X then Y (`Rain.cs:56-57`), then — every tile open in the
        // fixture — the scale and frame rolls (`Rain.cs:207`/`:210`). Values AND the
        // exact stream position must match.
        let w = ground();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        let i = inputs();
        rain.update(&w, &i, 1.0 / 60.0, None);
        let mut r = StreamReplay::new(7);
        let view_min_x = (i.camera.x - i.screen.x * 0.5) as i32; // -288
        let view_min_y = i.camera.y - i.screen.y * 0.5; // 300
        let mut want = Vec::new();
        let mut attempt = 0.0_f32;
        let num = 1600.0 / 1920.0 * 25.0 * (0.25 + 1.0);
        while attempt < num {
            attempt += 1.0;
            let mut x = r.next_signed(view_min_x - 600, view_min_x + 1600 + 600) as f32;
            let y = view_min_y - r.next(20, 100) as f32;
            x -= 0.0; // wind 0: the `:56-57` leads are zero
            x = x.clamp(0.0, ((w.width - 1) * 16) as f32);
            // Every (x, y) lands in open sky above the row-30 ground.
            let scale = 1.0 + r.next_signed(-20, 21) as f32 * 0.01;
            let vel = Vec2::new(0.0, 14.0) * scale;
            let kind = r.next(0, 3) as u8;
            want.push((Vec2::new(x, y), vel, scale, kind));
        }
        assert_eq!(want.len(), 27, "the float attempt loop admits 27");
        assert_eq!(rain.drop_count(), 27);
        // c2039 — `Main.DrawRain` draws each drop at its current position and
        // only then calls `rain.Update()` (`Main.cs:39867-39871`, `Rain.cs:105`
        // `position += velocity`), while `Rain.MakeRain()` runs in
        // `Main.Update` (`Main.cs:17495-17498`). The tick now runs
        // `update_drops` BEFORE `spawn`, so a drop spawned this tick is still
        // at its spawn position (its first drawn frame); the slot order is the
        // spawn order.
        let live: Vec<_> = rain.drops.iter().filter(|d| d.active).collect();
        for (d, (pos, vel, scale, kind)) in live.iter().zip(want.iter()) {
            assert_eq!(d.pos, *pos, "spawn position on the first drawn frame");
            assert_eq!(d.vel, *vel);
            assert_eq!(d.scale, *scale);
            assert_eq!(d.kind, *kind);
        }
        assert_eq!(rain.rng, r.0, "exact stream position after the tick");
        // The NEXT tick advances the already-spawned drops by `velocity`
        // (`Rain.cs:105`) before the new spawn batch takes the slots after 26.
        rain.update(&w, &i, 1.0 / 60.0, None);
        for (slot, (pos, vel, _, _)) in want.iter().enumerate() {
            let d = rain.drops[slot];
            assert!(d.active, "slot {slot} survives the second tick");
            assert_eq!(d.pos, *pos + *vel, "one `position += velocity` step");
        }
    }

    #[test]
    fn the_any_danger_throttle_cuts_the_attempt_rate() {
        // `Rain.cs:39-47`: `num *= 0.05` under AnyDanger. At the 1600-px
        // storm rate 26.04 → 1.302 → the float loop admits i = 0,1 → 2
        // attempts (vs 27 open). The `num2 > 1 && num < 1 → num = 1` floor
        // is count-invisible (the loop admits i=0 for any num > 0, floored
        // or not) — the observable is the 27 → 2 cut.
        let w = ground();
        let mut open = Rain::with_forced(29, Some(1.0), false);
        let mut i = inputs();
        open.update(&w, &i, 1.0 / 60.0, None);
        assert_eq!(open.drop_count(), 27, "the open rate");
        let mut rain = Rain::with_forced(29, Some(1.0), false);
        i.any_danger = true;
        rain.update(&w, &i, 1.0 / 60.0, None);
        let throttled = 1600.0 / 1920.0 * 25.0 * 1.25 * 0.05;
        let mut n = 0;
        let mut k = 0.0_f32;
        while k < throttled {
            k += 1.0;
            n += 1;
        }
        assert_eq!(rain.drop_count(), n, "the throttled attempt count");
        assert_eq!(n, 2);
        assert!(n < 27, "throttled below the open rate");
    }

    #[test]
    fn the_gfx_quality_scale_bites_below_09() {
        // `Rain.cs:179-183`: `num4 = (1 + gfxQuality)/2`; below 0.9 the
        // budget scales by it. At quality 0.5 num4 = 0.75 → 750 * 0.75 = 562.
        // An all-air world keeps the drops alive to the bottom kill, so the
        // steady-state population (~675 at the 27/tick rate) reaches past the
        // scaled budget and the cap is observable.
        let w = World::new("air".into(), 64, 64);
        let mut rain = Rain::with_forced(31, Some(1.0), false);
        let mut i = inputs();
        i.gfx_quality = 0.5;
        for _ in 0..240 {
            rain.update(&w, &i, 1.0 / 60.0, None);
        }
        assert!(
            rain.drop_count() <= 562,
            "drops {} exceed the 0.75-scaled budget",
            rain.drop_count()
        );
        // Quality 1.0 leaves num4 = 1.0 — the `< 0.9` gate never fires.
        let mut full = Rain::with_forced(31, Some(1.0), false);
        i.gfx_quality = 1.0;
        for _ in 0..240 {
            full.update(&w, &i, 1.0 / 60.0, None);
        }
        assert!(full.drop_count() > 562, "the full budget fills higher");
    }

    #[test]
    fn the_draw_tint_is_the_xna_byte_chain() {
        // `Main.cs:39862-39866`: GetColor bytes * 0.85 (byte cast), then
        // * (1 - shimmerAlpha) (another byte cast) — two truncations, alpha
        // included (255 * 0.85 = 216).
        let white = [1.0, 1.0, 1.0];
        let t = rain_tint(white, 1.0, 0.0);
        assert_eq!(t, [216.0 / 255.0; 4]);
        let t = rain_tint(white, 1.0, 0.5);
        // 216 * 0.5 = 108 exactly.
        assert_eq!(t, [108.0 / 255.0; 4]);
        // A mid light: (int)(0.5*255) = 127; 127*0.85 = 107.95 → 107;
        // shimmer 0.25: 107*0.75 = 80.25 → 80. Alpha 216*0.75 = 162.
        let t = rain_tint([0.5, 0.5, 0.5], 1.0, 0.25);
        assert_eq!(t[0], 80.0 / 255.0);
        assert_eq!(t[3], 162.0 / 255.0);
        // Overbright light clamps at 255 after the GlobalBrightness multiply,
        // before the scale (`Lighting.cs:234-243`: the >255 clamps).
        let t = rain_tint([1.4, 1.4, 1.4], 1.0, 0.0);
        assert_eq!(t, [216.0 / 255.0; 4]);
        // Zero shimmer alpha skips the second multiply entirely (`> 0f`).
        assert_eq!(rain_tint(white, 1.0, 0.0), rain_tint(white, 1.0, -0.1));
        // PP2: GlobalBrightness 1.2 scales the raw sample before the byte
        // truncation (`Lighting.cs:230-233`): (int)(0.5 * 1.2 * 255) = 153.
        let t = rain_tint([0.5, 0.5, 0.5], 1.2, 0.0);
        assert_eq!(t[0], 130.0 / 255.0, "153 * 0.85 = 130.05 → 130");
    }

    #[test]
    fn storms_ramp_the_cloud_deck_and_lightning_decays() {
        let w = ground();
        let mut rain = Rain::with_forced(23, Some(1.0), false);
        // The deck ramps per DRAW now (`Main.cs:61027-61042` via the
        // draw head, W4-g69) - drive the step alongside the drop-sim tick
        // with the overcast state active, exactly like the wired frame.
        for _ in 0..600 {
            run(&mut rain, &w, 1);
            rain.cloud_bg_draw_step(1.0, 1);
        }
        // 600 draws x 0.0005 = 0.3 at dayRate 1 (the C# rate).
        assert!(
            (rain.cloud_bg() - 0.3).abs() < 1e-4,
            "cloud deck {}",
            rain.cloud_bg()
        );
        rain.flash = 1.0;
        rain.lightning_decay = 0.05; // `NewLightning`'s upper decay rate.
        // The flash rise/decay lives in the lightning chain — `thunder_step`,
        // once per world tick since M1.4-BG-22 — not in the drop sim's tick.
        rain.thunder_step(ThunderInputs::default(), &|_| false);
        assert!(rain.flash < 1.0 && rain.flash > 0.7);
        for _ in 0..30 {
            rain.thunder_step(ThunderInputs::default(), &|_| false);
        }
        // `Main.cs:60410-60415` leaves the decay slightly negative (the next
        // strike's rise starts from it); no floor at zero.
        assert!(
            rain.flash.abs() < 1e-5,
            "flash must decay through zero, got {}",
            rain.flash
        );
    }

    #[test]
    fn thunder_step_emits_one_strike_when_the_delay_runs_out() {
        // M6-AUDIO-1: `Main.cs:60379-60397`'s strike — a delay of 1 fires its
        // cue on the next tick and the strike consumes Rain's own stream
        // (the flip, the slot, the pitch — three draws per strike).
        let mut rain = Rain::with_forced(31, None, false);
        rain.thunder_delay = 1;
        rain.thunder_distance = 4;
        let weather = ThunderInputs {
            scene_center: [800.0, 600.0],
            world_surface_px: 4000.0,
            ..Default::default()
        };
        // Delay 1 → the strike fires with distance 4 → ±60 px off the centre,
        // the y untouched above the surface clamp.
        let strike = rain.thunder_step(weather, &|_| false).expect("a strike");
        assert!(
            (strike.x == 740.0) || (strike.x == 860.0),
            "x = {}",
            strike.x
        );
        assert_eq!(strike.y, 600.0);
        assert!(strike.cue.starts_with("Thunder_"), "cue {}", strike.cue);
        assert!(
            (-0.10..=0.10).contains(&strike.pitch),
            "pitch {}",
            strike.pitch
        );
        assert_eq!(rain.thunder_delay, 0);
        assert_eq!(
            rain.thunder_distance, 4,
            "the C# keeps the distance after a non-instant strike"
        );
        // No delay: no strike, and the stream is untouched.
        assert_eq!(rain.thunder_step(weather, &|_| false), None);
    }

    /// A06-0020 — `Main.UpdateWeather`'s lightning arm (`Main.cs:60407-60408`
    /// rise, `:60413-60414` decay) calls `Lighting.LightTiles` twice per tick
    /// while the flash is active, including the final decay tick that crosses
    /// zero. The draw cycle (`app/frame/draw.rs`) drains this queue.
    #[test]
    fn a06_0020_lightning_arm_queues_two_light_tiles_calls_per_tick() {
        let mut rain = Rain::with_forced(41, None, false);
        // Rise arm: `lightningSpeed > 0f`.
        rain.lightning_speed = 0.2;
        rain.thunder_step(ThunderInputs::default(), &|_| false);
        assert!(rain.flash > 0.0);
        assert_eq!(rain.take_lightning_light_steps(), 2);
        assert_eq!(rain.take_lightning_light_steps(), 0, "drained");
        // Decay arm: `lightning > 0f`, including the tick that crosses zero.
        rain.lightning_speed = 0.0;
        rain.flash = 0.01;
        rain.lightning_decay = 0.05;
        rain.thunder_step(ThunderInputs::default(), &|_| false);
        assert!(rain.flash <= 0.0, "decay crossed zero: {}", rain.flash);
        assert_eq!(
            rain.take_lightning_light_steps(),
            2,
            "the last decay tick still calls LightTiles twice"
        );
        // Idle: neither arm ran, so nothing is queued.
        rain.thunder_step(ThunderInputs::default(), &|_| false);
        assert_eq!(rain.take_lightning_light_steps(), 0);
    }

    // E3-9/E3-10: the ambient `Main.UpdateWeather` chain is gated ONLY on
    // `Main.IsItStorming` (`Main.cs:60416-60467`); the `noLightning` /
    // `moreLightning` seeds belong to `WorldGen.SpawnStormLightning`, and
    // `FlashyEffectsWorld` / `!remixWorld` gate the chain.
    #[test]
    fn e3_9_e3_10_the_ambient_lightning_reads_flashy_and_remix_not_seeds() {
        // The chain's arming inputs: `Main.atmo == 1` (the surface band) and
        // a tile centre above the rock layer, with no pending thunder delay.
        // Every case is counted, not sampled: one arm = the flash's rising
        // edge after `new_lightning` (`Main.cs:60342-60369`).
        let storm = ThunderInputs {
            storming: true,
            atmo: 1.0,
            above_rock_layer: true,
            graveyard_intensity: 0.0,
            ..Default::default()
        };
        let arms = |seed: u64, weather: ThunderInputs| {
            let mut w = Rain::with_forced(seed, None, false);
            let mut n = 0u32;
            let mut up = false;
            for _ in 0..20_000 {
                w.thunder_step(weather, &|_| false);
                if w.flash > 0.0 && !up {
                    n += 1;
                }
                up = w.flash > 0.0;
            }
            n
        };
        let base = arms(41, storm);
        assert!(base > 0, "the classic storm roll armed");
        // `:60344`: the "Thunder Effects" off arm suppresses `NewLightning`.
        assert_eq!(
            arms(
                41,
                ThunderInputs {
                    flashy_effects_world: false,
                    ..storm
                }
            ),
            0,
            "FlashyEffectsWorld off suppresses the chain"
        );
        // The shimmer mute (`:60344`'s `!(shimmerAlpha > 0f)`).
        assert_eq!(
            arms(
                41,
                ThunderInputs {
                    shimmer_alpha: 0.5,
                    ..storm
                }
            ),
            0,
            "shimmer mutes NewLightning"
        );
        // `:60416`: the whole else-if is `&& !Main.remixWorld`.
        assert_eq!(
            arms(
                41,
                ThunderInputs {
                    remix_world: true,
                    ..storm
                }
            ),
            0,
            "remix worlds carry no ambient lightning"
        );
        // The graveyard arm rides the same outer gate and is seed-free.
        let graveyard = ThunderInputs {
            storming: false,
            atmo: 1.0,
            above_rock_layer: true,
            graveyard_intensity: 1.0,
            ..Default::default()
        };
        assert!(arms(41, graveyard) > 0, "the graveyard chain arms");
        assert_eq!(
            arms(
                41,
                ThunderInputs {
                    remix_world: true,
                    ..graveyard
                }
            ),
            0,
            "remix suppresses the graveyard arm too"
        );
        // E3-10: rain alone (no storm) never arms the ambient chain.
        assert_eq!(
            arms(
                41,
                ThunderInputs {
                    storming: false,
                    ..storm
                }
            ),
            0,
            "rain without a storm does not arm the ambient chain"
        );
    }

    #[test]
    fn thunder_step_is_deterministic_per_seed() {
        // The same seed must produce the same strike stream (the
        // per-consumer-stream convention, `rain.rs`'s module doc).
        let play = || {
            let mut rain = Rain::with_forced(37, None, false);
            rain.thunder_delay = 1;
            let weather = ThunderInputs {
                scene_center: [800.0, 600.0],
                world_surface_px: 4000.0,
                ..Default::default()
            };
            (0..3)
                .filter_map(|_| {
                    rain.thunder_delay = 1;
                    rain.thunder_distance = 4;
                    rain.thunder_step(weather, &|_| false)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(play(), play());
    }

    #[test]
    fn max_raining_is_the_ramp_target_not_the_visible_intensity() {
        // `Main.maxRaining` (`Main.cs:66571`, set by `ChangeRain`) is the target
        // the visible `cloudAlpha` ramps toward (`Main.cs:63617-63632`); the
        // WaterDistortion rain term reads the target (`SceneState.cs:129`).
        let w = ground();
        let mut calm = Rain::with_forced(9, None, true);
        run(&mut calm, &w, 10);
        assert_eq!(calm.max_raining(), 0.0, "no event: maxRaining 0");

        let mut ramping = Rain::with_forced(11, None, false);
        ramping.raining = true;
        ramping.target = 0.8;
        run(&mut ramping, &w, 10);
        assert_eq!(ramping.max_raining(), 0.8);
        assert!(ramping.visual_alpha() < 0.8, "intensity still ramping");

        // A forced storm pins both (`TR_RAIN`), and the event end resets it to 0
        // (`Main.cs:66469`, via `StopRain` from `update_time`'s drain).
        let mut forced = Rain::with_forced(13, Some(1.5), false);
        run(&mut forced, &w, 2);
        assert_eq!(forced.max_raining(), 1.5);
        let mut ending = Rain::with_forced(15, None, false);
        ending.raining = true;
        ending.target = 0.8;
        ending.rain_time = 0;
        let mut tall = ground();
        tall.world_surface = 200.0; // `isThereAWorldSurface` (`Main.cs:2998`)
        ending.update_time(1, &mut tall, true, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(ending.max_raining(), 0.0);
        assert!(!ending.is_raining());
    }

    #[test]
    fn intensity_ramps_toward_the_target() {
        let w = ground();
        let mut rain = Rain::with_forced(11, None, false);
        rain.raining = true;
        rain.target = 1.0;
        for _ in 0..600 {
            rain.update(&w, &inputs(), 1.0 / 60.0, None);
            // `Main.cs:63605-63641`: the ramp is per drawn frame.
            rain.cloud_alpha_paused_step(1, false);
        }
        let a = rain.visual_alpha();
        assert!(a > 0.1 && a < 0.5, "ramp {a}");
    }

    /// W4-d130 final — the ramp's TWO arms (`Main.cs:63615-63641`): the
    /// raining arm chases `maxRaining` in BOTH directions with the
    /// overshoot snap; the NOT-raining arm decays toward 0 ignoring
    /// `maxRaining` entirely.
    ///
    /// The ramp is per DRAW (`Main.cs:63605-63641`, `DoDraw` level) with the
    /// `gameMenu` x20 factor (`:63611-63614`): driven through
    /// `cloud_alpha_paused_step`, the draw-head step.
    #[test]
    fn the_ramp_arms_chase_while_raining_and_decay_to_zero_when_dry() {
        let i = inputs(); // dayRate 1 → the 0.0005 step
        let ramp = |r: &mut Rain, game_menu: bool| r.cloud_alpha_paused_step(i.day_rate, game_menu);
        // The rain-start ramp: 0 → target 0.8, one step per drawn frame.
        let mut start = Rain::with_forced(11, None, false);
        start.raining = true;
        start.target = 0.8;
        ramp(&mut start, false);
        assert!((start.intensity - 0.0005).abs() < 1e-9);
        // `:63611-63614`: the gameMenu x20 step.
        let mut menu = Rain::with_forced(11, None, false);
        menu.raining = true;
        menu.target = 0.8;
        ramp(&mut menu, true);
        assert!(
            (menu.intensity - 0.01).abs() < 1e-6,
            "menu x20: {}",
            menu.intensity
        );
        // The ChangeRain DOWN-shift while still raining (`:63617-63623`):
        // intensity 0.8, new target 0.3 — the ramp walks DOWN and snaps
        // at the target (no overshoot below it).
        let mut down = Rain::with_forced(11, None, false);
        down.raining = true;
        down.target = 0.3;
        down.intensity = 0.3002;
        ramp(&mut down, false);
        assert_eq!(down.intensity, 0.3, "the overshoot snap (`:63620-63623`)");
        // The up-shift snap (`:63628-63631`).
        let mut up = Rain::with_forced(11, None, false);
        up.raining = true;
        up.target = 0.3;
        up.intensity = 0.2998;
        ramp(&mut up, false);
        assert_eq!(up.intensity, 0.3, "the up overshoot snap");
        // The rain-STOP decay (`:63634-63641`): NOT raining with a stale
        // NON-ZERO maxRaining — the C# ignores the target and decays to 0.
        // (StopRain zeroes the target in the live flow; this pins the arm
        // itself, the shape the earlier clamp-toward-target lacked.)
        let mut dry = Rain::with_forced(11, None, false);
        dry.raining = false;
        dry.target = 0.8; // stale — the dry arm must NOT chase it
        dry.intensity = 0.001;
        ramp(&mut dry, false);
        assert!((dry.intensity - 0.0005).abs() < 1e-9, "decays DOWN, not up");
        ramp(&mut dry, false);
        assert_eq!(dry.intensity, 0.0, "the 0 floor (`:63637-63640`)");
        // The floor holds — no negative drift on further dry ticks.
        ramp(&mut dry, false);
        assert_eq!(dry.intensity, 0.0);
    }

    #[test]
    fn drops_only_spawn_into_open_sky() {
        let mut w = ground();
        // A wall behind the air blocks rain spawns even with open sky above.
        for x in 0..64 {
            for y in 5..30 {
                let i = w.index(x, y);
                w.tiles[i].wall = 2;
            }
        }
        let mut rain = Rain::with_forced(5, Some(1.0), false);
        run(&mut rain, &w, 120);
        assert_eq!(rain.drop_count(), 0);
    }

    /// W4-d130 final — the sandstorm interplay's downstream half
    /// (`SceneMetrics.cs:698-703` → `Rain.cs:32`): a happening desert
    /// sandstorm clears `ZoneRain`, so `MakeRain`'s early-out stops the
    /// drop spawns — while `Main.raining` itself stays up (the event
    /// keeps draining through the storm) and the intensity keeps ramping.
    /// The zone gate is ONE-WAY: the rain never blocks the sandstorm.
    #[test]
    fn a_suppressed_rain_zone_spawns_no_drops_but_the_event_lives() {
        let w = ground();
        let mut i = inputs();
        i.zone_rain = false; // the sandstorm suppression's output
        let mut rain = Rain::with_forced(5, None, false);
        rain.raining = true;
        rain.target = 1.0;
        rain.rain_time = 50_000;
        for _ in 0..120 {
            rain.update(&w, &i, 1.0 / 60.0, None);
            rain.cloud_alpha_paused_step(i.day_rate, false);
        }
        assert_eq!(rain.drop_count(), 0, "the !ZoneRain early-out (`Rain.cs:32`)");
        assert!(rain.is_raining(), "the event flag survives the storm zone");
        assert!(rain.cloud_alpha() > 0.0, "the intensity ramp is zone-blind");
        // The zone returns (the storm ended) — the same event resumes
        // spawning without a restart.
        i.zone_rain = true;
        for _ in 0..120 {
            rain.update(&w, &i, 1.0 / 60.0, None);
        }
        assert!(rain.drop_count() > 0, "the rain resumes when the zone returns");
    }

    #[test]
    fn test_DW_1_1_thunder_arm_runs_once_per_tick_not_per_day_rate_iteration() {
        // `Main.UpdateWeather`'s lightning chain sits in the
        // `currentDayRateIteration == 0` arm (`Main.cs:60373`), so a dial
        // fast-forward (dayRate 60) must advance it once per world tick —
        // here 3 → 2, not 3 → 0 with a re-arm.
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        app.world.fast_forward_to_dawn = true; // `day_rate()` = 60
        app.rain.thunder_delay = 3;
        crate::world_sim::weather::update_world_tick(&mut app, 1.0 / 60.0);
        assert_eq!(app.rain.thunder_delay, 2, "one decrement per world tick");
        // The flash decay rides the same once-per-tick cadence.
        app.rain.lightning_decay = 0.05;
        app.rain.flash = 1.0;
        crate::world_sim::weather::update_world_tick(&mut app, 1.0 / 60.0);
        // 1.0 - 0.05 = 0.95 exactly once: a per-dayRate 60x decay would drive
        // the flash far past zero and still satisfy a bare `< 1.0`.
        assert!(
            (app.rain.flash - 0.95).abs() < 1e-6,
            "the decay ran exactly once per tick: flash {}",
            app.rain.flash
        );
    }

    /// A09-0213 — `Main.cs:60373` `if (netMode != 2 && currentDayRateIteration == 0)`
    /// + Host & Play (`Main.cs:53415` → `Netplay.cs:707`): `NetRole::Host`
    /// folds the netMode-1 client with the server, so the UpdateWeather thunder
    /// arm still counts `thunderDelay` down on host ticks (the old `!is_host`
    /// gate skipped it, so storms never flashed or thundered for the host).
    #[test]
    fn a09_0213_host_play_runs_the_thunder_arm() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        app.net = crate::app::NetRole::Host(server);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.rain.thunder_delay = 3;
        crate::world_sim::weather::update_world_tick(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.rain.thunder_delay, 2,
            "Host & Play runs the thunder arm (netMode != 2 is the dedicated server only)"
        );
    }

    /// The exact `Rain` stream replay for pinned-seed tests: `with_forced`'s
    /// seed (`UnifiedRandom::new(seed as i32)` — the C# generator) drawn with
    /// the C# `Random.Next(min, max)` semantics `Rain::range` mirrors.
    struct StreamReplay(tr_core::UnifiedRandom);

    impl StreamReplay {
        fn new(seed: u64) -> Self {
            Self(tr_core::UnifiedRandom::new(seed as i32))
        }
        /// `Utils.NextFloat` (`Utils.cs:1225-1228`): `(float)NextDouble()`.
        fn next_float(&mut self) -> f32 {
            self.0.next_float()
        }
        fn next(&mut self, lo: u64, hi: u64) -> u64 {
            self.0.next_range(lo as i32, hi as i32) as u64
        }
        fn next_signed(&mut self, lo: i32, hi: i32) -> i32 {
            self.0.next_range(lo, hi)
        }
    }

    /// A `ground()` world above the `isThereAWorldSurface` gate
    /// (`Main.worldSurface > 50.0`, `Main.cs:2998`) so `update_time` runs.
    fn rain_world() -> World {
        let mut w = ground();
        w.world_surface = 200.0;
        w
    }

    /// Mirrors `Main.StartRain`'s full draw sequence (`Main.cs:66478-66546`)
    /// on the replay stream: the coin arm (`RollLuck(25)` at luck 0 — one
    /// draw — plus the `Next(75,151)` roll on a hit), the `rainTime` ladder
    /// (`:66496-66522`), the strength ladder (`:66523-66539`), then
    /// `ChangeRain`'s lowest band (`:66555-66566` — the replay's callers pass
    /// numClouds 100 / cloudBGActive 0, so `numClouds > 150`/`> 100` are
    /// false). Returns the
    /// expected `(rainTime, maxRaining, final stream state)`.
    /// The coin-rain gate's head (`Main.cs:66483-66494`) as the C# branch
    /// shape: luck 0 takes the plain `Next(25)` (one draw), luck 1.0 always
    /// takes the hit branch (float gate + inner `Next(12, 25)` + outer
    /// `Next(inner)`); the coin value is consumed-but-not-spawned on a
    /// hit either way.
    fn replay_start_rain_head(r: &mut StreamReplay, player_luck: f32) {
        if player_luck > 0.0 {
            let _gate = r.next_float(); // `NextFloat() < luck` — always true at 1.0
            let inner = r.next(12, 25); // `Next(range / 2, range)`
            // `Luck.cs:9`: `Main.rand.Next(Main.rand.Next(range / 2, range))`
            // — the OUTER draw is `Next(inner)` = 0..inner, not inner..25.
            let outer = r.next(0, inner);
            if outer == 0 {
                let _coin = r.next(75, 151); // `Main.cs:66492` — consumed
            }
        } else if r.next(0, 25) == 0 {
            let _coin = r.next(75, 151); // `Main.cs:66492` — consumed
        }
    }

    /// The post-gate rainTime ladder + ChangeRain band (`Main.cs:66498+`),
    /// shared by the luck-0 and luck-1 replays.
    fn replay_start_rain_tail(r: &mut StreamReplay) -> (i32, f32, tr_core::UnifiedRandom) {
        let num3 = 86400 / 24;
        let mut num4 = r.next((num3 * 8) as u64, 86400) as i64; // `:66498`
        if r.next(0, 3) == 0 {
            num4 += r.next(0, num3 as u64) as i64;
        }
        if r.next(0, 4) == 0 {
            num4 += r.next(0, (num3 * 2) as u64) as i64;
        }
        if r.next(0, 5) == 0 {
            num4 += r.next(0, (num3 * 2) as u64) as i64;
        }
        if r.next(0, 6) == 0 {
            num4 += r.next(0, (num3 * 3) as u64) as i64;
        }
        if r.next(0, 7) == 0 {
            num4 += r.next(0, (num3 * 4) as u64) as i64;
        }
        if r.next(0, 8) == 0 {
            num4 += r.next(0, (num3 * 5) as u64) as i64;
        }
        let mut num5 = 1.0f32;
        if r.next(0, 2) == 0 {
            num5 += 0.05;
        }
        if r.next(0, 3) == 0 {
            num5 += 0.1;
        }
        if r.next(0, 4) == 0 {
            num5 += 0.15;
        }
        if r.next(0, 5) == 0 {
            num5 += 0.2;
        }
        // `Main.cs:66565`, band 3.
        let val = if r.next(0, 3) != 0 {
            r.next(5, 31) as f32 * 0.01
        } else {
            r.next(5, 41) as f32 * 0.01
        };
        ((num4 as f32 * num5) as i32, val, r.0.clone())
    }

    fn replay_start_rain(seed: u64) -> (i32, f32, tr_core::UnifiedRandom) {
        let mut r = StreamReplay::new(seed);
        replay_start_rain_head(&mut r, 0.0);
        replay_start_rain_tail(&mut r)
    }

    #[test]
    fn test_DW_2_1_start_rain_ladder_matches_the_csharp_replay() {
        // The ladder of `Main.StartRain` (`Main.cs:66478-66546`) replayed
        // straight from the C# — values AND exact stream position must match
        // at pinned seeds covering both coin-arm outcomes and fired/skipped
        // bonus gates.
        let mut w = rain_world();
        for seed in [42u64, 1337, 90_210, 271_828] {
            let mut rain = Rain::with_forced(seed, None, false);
            rain.start_rain(&mut w, false, 0.0);
            assert!(rain.is_raining(), "seed {seed}");
            assert!(rain.rain_time > 0, "seed {seed}");
            let (want_time, want_target, want_state) = replay_start_rain(seed);
            assert_eq!(rain.rain_time, want_time, "seed {seed}: rainTime ladder");
            assert_eq!(rain.target, want_target, "seed {seed}: ChangeRain band");
            assert_eq!(rain.rng, want_state, "seed {seed}: exact stream position");
            assert!(
                (0.05..0.41).contains(&rain.target),
                "lowest band, seed {seed}"
            );
        }
    }

    #[test]
    fn test_DW_2_1_change_rain_band_gates_pick_by_live_cloud_statics() {
        // `Main.cs:66555`: the bands gate on `cloudBGActive >= 1f ||
        // (double)numClouds > 150.0`, then `(double)numClouds > 100.0` —
        // W4-g69: both inputs are the LIVE CloudField statics now, so all
        // three bands are reachable (the stand-in kept the middle dead).
        // Each case replays its band on an independent stream: values AND
        // exact stream position.
        for seed in [5u64, 77, 1234] {
            // Band 3: clear sky (active 0, numClouds 100 — not > 100).
            let mut calm = Rain::with_forced(seed, None, false);
            calm.change_rain_live(0.0, 100);
            assert!(
                (0.05..0.41).contains(&calm.target),
                "calm band, seed {seed}: {}",
                calm.target
            );
            let mut r = StreamReplay::new(seed);
            let want_calm = if r.next(0, 3) != 0 {
                r.next(5, 31) as f32 * 0.01
            } else {
                r.next(5, 41) as f32 * 0.01
            };
            assert_eq!(calm.target, want_calm, "seed {seed}");
            assert_eq!(calm.rng, r.0, "seed {seed}: band-3 stream position");

            // Band 2: numClouds 101..150 with no overcast (101 > 100, not
            // > 150) — live only since the count walk feeds the ladder.
            let mut mid = Rain::with_forced(seed, None, false);
            mid.change_rain_live(0.0, 120);
            assert!(
                (0.10..0.71).contains(&mid.target),
                "middle band, seed {seed}: {}",
                mid.target
            );
            let mut r = StreamReplay::new(seed);
            let want_mid = if r.next(0, 3) != 0 {
                r.next(20, 61) as f32 * 0.01
            } else {
                r.next(10, 71) as f32 * 0.01
            };
            assert_eq!(mid.target, want_mid, "seed {seed}");
            assert_eq!(mid.rng, r.0, "seed {seed}: band-2 stream position");

            // Band 1 via the count arm: numClouds > 150 alone (active 0).
            let mut heavy = Rain::with_forced(seed, None, false);
            heavy.change_rain_live(0.0, 151);
            let mut r = StreamReplay::new(seed);
            let want_storm = if r.next(0, 3) != 0 {
                r.next(40, 91) as f32 * 0.01
            } else {
                r.next(20, 91) as f32 * 0.01
            };
            assert_eq!(heavy.target, want_storm, "seed {seed}: count arm");
            assert!(
                (0.20..0.91).contains(&heavy.target),
                "storm band, seed {seed}: {}",
                heavy.target
            );

            // Band 1 via the overcast arm: cloudBGActive >= 1 with a LOW
            // count — the C# `||` shape (the old stand-in read cloudBGAlpha).
            let mut storm = Rain::with_forced(seed, None, false);
            storm.change_rain_live(1.0, 0);
            assert_eq!(storm.target, want_storm, "seed {seed}: overcast arm");
            assert_eq!(storm.rng, r.0, "seed {seed}: band-1 stream position");
        }
        // The exact edges: 100 is band 3, 150 is band 2 (the double
        // compares are strict `>`).
        let mut edge = Rain::with_forced(5, None, false);
        edge.change_rain_live(0.0, 150);
        let mut r = StreamReplay::new(5);
        let want_mid = if r.next(0, 3) != 0 {
            r.next(20, 61) as f32 * 0.01
        } else {
            r.next(10, 71) as f32 * 0.01
        };
        assert_eq!(edge.target, want_mid, "150 stays in band 2");
    }

    #[test]
    fn test_DW_2_1_stop_rain_clears_the_event_state() {
        let mut w = rain_world();
        let mut rain = Rain::with_forced(7, None, false);
        rain.raining = true;
        rain.target = 0.8;
        rain.rain_time = 5_000;
        rain.stop_rain(&mut w);
        assert!(!rain.is_raining());
        assert_eq!(rain.max_raining(), 0.0);
        assert_eq!(rain.rain_time, 0);
        // `Main.cs:66471-66474`: without `instant` the visible `cloudAlpha`
        // decays through the ramp — `StopRain` leaves the field alone.
        rain.intensity = 0.5;
        rain.stop_rain(&mut w);
        assert_eq!(rain.intensity, 0.5, "the ramp owns the decay, not StopRain");
    }

    /// c2044 — `Main.StopRain` (`Main.cs:66465-66475`) wraps its whole body
    /// (including `coinRain = 0`) in `if (!IsRainingForever)`, and
    /// `Main.IsRainingForever` is `rainTime >= 5184000` (`Main.cs:3256`,
    /// derived from the saved/restored rain timer): a forever-rain world
    /// (`rainsForAYear`) cannot be stopped, by either arm.
    #[test]
    fn c2044_stop_rain_ignores_a_forever_rain() {
        let mut w = rain_world();
        w.coin_rain = 123;
        let mut rain = Rain::with_forced(7, None, false);
        rain.raining = true;
        rain.target = 0.8;
        rain.intensity = 0.4;
        rain.rain_time = 5_184_000;
        assert!(rain.is_raining_forever(), "the exact boundary is a year");
        rain.stop_rain(&mut w);
        assert!(rain.is_raining(), "StopRain is a no-op while IsRainingForever");
        assert_eq!(rain.rain_time, 5_184_000, "rainTime untouched (`:66467`)");
        assert_eq!(rain.max_raining(), 0.8, "maxRaining untouched (`:66469`)");
        assert_eq!(rain.intensity, 0.4, "cloudAlpha untouched");
        assert_eq!(w.coin_rain, 123, "coinRain untouched (`:66470`)");
        // The instant arm shares the same `!IsRainingForever` gate.
        rain.stop_rain_instant(&mut w);
        assert!(rain.is_raining(), "the instant arm is gated too");
        assert_eq!(rain.intensity, 0.4, "the instant snap did not run");
        assert_eq!(w.coin_rain, 123, "coinRain untouched on the instant arm");
        // One tick below the boundary stops normally (`:66467-66470`).
        rain.rain_time = 5_183_999;
        assert!(!rain.is_raining_forever());
        rain.stop_rain_instant(&mut w);
        assert!(!rain.is_raining());
        assert_eq!(rain.rain_time, 0);
        assert_eq!(rain.intensity, 0.0, "instant snaps cloudAlpha to maxRaining 0");
        assert_eq!(w.coin_rain, 0);
    }

    /// c2044 — the other two `Main.IsRainingForever` sites: `StartRain`'s
    /// `if (!IsRainingForever) rainTime = ...` (`Main.cs:66540-66543`) keeps
    /// the saved timer, and `ChangeRain`'s `val = Math.Max(val, 0.1f)`
    /// (`:66567-66570`) floors the forever-rain strength.
    #[test]
    fn c2044_start_rain_and_change_rain_honour_is_raining_forever() {
        let mut w = rain_world();
        let mut rain = Rain::with_forced(7, None, false);
        rain.rain_time = 5_184_000;
        rain.start_rain(&mut w, false, 0.0);
        assert!(rain.is_raining(), "raining = true (`:66545`)");
        assert_eq!(rain.rain_time, 5_184_000, "StartRain keeps the forever timer (`:66540`)");

        // Find a seed whose ChangeRain band-3 draw falls below the 0.1
        // floor: the non-forever twin reports the raw value, the forever
        // sky floors it to exactly 0.1.
        let mut below = None;
        for seed in 0..1000i32 {
            let mut raw = tr_core::UnifiedRandom::new(seed);
            let mut plain = Rain::with_forced(0, None, false);
            plain.change_rain_live_named(Some(&mut raw), 0.0, 0);
            if plain.max_raining() < 0.1 {
                below = Some((seed, plain.max_raining()));
                break;
            }
        }
        let (seed, raw_val) = below.expect("a band-3 seed draws below 0.1");
        assert!(raw_val < 0.1);
        let mut floored = Rain::with_forced(0, None, false);
        floored.rain_time = 5_184_000;
        let mut raw = tr_core::UnifiedRandom::new(seed);
        floored.change_rain_live_named(Some(&mut raw), 0.0, 0);
        assert_eq!(floored.max_raining(), 0.1, "Math.Max(val, 0.1f) (`:66569`)");
    }

    /// c2043 — `Main.ChangeRain` (`Main.cs:66548-66576`): the
    /// `strengthOverride` arm (`:66551-66554`) and the ladder (`:66555-66566`)
    /// share the trailing `if (IsRainingForever) val = Math.Max(val, 0.1f);`
    /// (`:66567-66570`) before `maxRaining = val` (`:66571`).
    #[test]
    fn c2043_change_rain_strength_override_honours_the_forever_floor() {
        let mut w = rain_world();
        let mut rain = Rain::with_forced(7, None, false);
        rain.rain_time = 5_184_000;
        rain.set_rain_power(&mut None, 0.05, &mut w, false, 0.0);
        assert_eq!(rain.max_raining(), 0.1, "forever: Math.Max(0.05, 0.1f)");
        assert_eq!(
            rain.intensity, 0.1,
            "the instant arm snaps cloudAlpha to maxRaining (`:66572-66575`)"
        );
        // A non-forever world takes the override verbatim (`:66553`/`:66571`).
        let mut plain = Rain::with_forced(7, None, false);
        plain.set_rain_power(&mut None, 0.05, &mut w, false, 0.0);
        assert_eq!(plain.max_raining(), 0.05, "no floor outside IsRainingForever");
        assert_eq!(plain.intensity, 0.05);
    }

    /// c2041 — `Main.UpdateWeather` (`Main.cs:60460`): the graveyard gate is
    /// `else if ((double)GraveyardVisualIntensity >= 0.9)`, widening the float
    /// to double; `0.9f` is `0.899999976...` in double, so the gate is FALSE
    /// at exactly `0.9f` and only arms on the next representable float.
    #[test]
    fn c2041_graveyard_lightning_gate_widens_f32_to_f64_like_csharp() {
        let weather = ThunderInputs {
            storming: false,
            atmo: 1.0,
            above_rock_layer: true,
            remix_world: false,
            graveyard_intensity: 0.9,
            ..Default::default()
        };
        assert!((0.9f32 as f64) < 0.9, "0.9f widens to 0.899999976");
        let mut rain = Rain::with_forced(7, None, false);
        let state = rain.rng.clone();
        assert_eq!(rain.thunder_step(weather, &|_| false), None);
        assert_eq!(rain.flash, 0.0);
        assert_eq!(
            rain.rng, state,
            "gate false at 0.9f: the arm rolls no Next(120) and no strike arms"
        );
        // The next representable f32 above 0.9 widens past 0.9 and rolls.
        let above = ThunderInputs {
            graveyard_intensity: f32::from_bits(0.9f32.to_bits() + 1),
            ..weather
        };
        assert!((above.graveyard_intensity as f64) > 0.9);
        let before = rain.rng.clone();
        let _ = rain.thunder_step(above, &|_| false);
        assert_ne!(rain.rng, before, "the gate consumes Next(120) above 0.9");
    }

    /// c2045 — `WaterfallManager.TrySparkling` (`WaterfallManager.cs:1063`)
    /// spawns `Dust.NewDust(..., 43, ...)` into the shared `Main.dust` pool
    /// with no 256 cap. KNOWN DEVIATION: the port keeps its type-43 sparkles
    /// in a Rain-local lane (`Rain::sparkles`, cap `DUST_SENTINEL` = 6000)
    /// instead of the shared `DustPool`, so they do not compete for the
    /// shared 6000-slot budget and skip `Dust.NewDust`'s screen-rect cull and
    /// 0.5/0.6/0.7/0.8/0.9 `maxDustToDraw` rejection draws (`Dust.cs:102-155`,
    /// which consume `Main.rand` and return the 6000 sentinel). This test pins
    /// only that private lane's capacity (the old 256 cap is gone); it is NOT
    /// a `Main.maxDust` pool-capacity witness — re-route through
    /// `DustPool::new_dust` (type 43) to drop the deviation.
    #[test]
    fn c2045_sparkle_spawns_fill_the_rain_lane_capacity_not_256() {
        let mut rain = Rain::with_forced(7, None, false);
        let spawn = tr_core::waterfall::SparkleSpawn {
            x: 10.0,
            y: 20.0,
            frame_y: 0,
            scale: 0.5,
        };
        rain.spawn_sparkles((0..tr_core::particles::DUST_SENTINEL + 1).map(|_| spawn));
        assert_eq!(
            rain.sparkles.len(),
            tr_core::particles::DUST_SENTINEL,
            "the rain-local lane caps at the DUST_SENTINEL slot count (not the shared pool)"
        );
        assert!(rain.sparkles.len() > 256, "the old 256 cap is gone");
    }

    #[test]
    fn test_DW_2_2_start_denominator_8280_at_day_rate_60_vs_496800_at_1() {
        // `Main.cs:66728` + `:66749`: `num2 = 86400 / max(1, dayRate)`; the
        // first start arm rolls `Next((int)(num2 * 5.75))` — 1440·5.75 = 8280
        // at dayRate 60, 86400·5.75 = 496800 at dayRate 1. A first draw
        // ≡ 0 mod 8280 but not mod 496800 starts the rain only at dayRate 60.
        let mut w = rain_world();
        let fire_at_60 = (1..2_000_000u64)
            .find(|&s| {
                // `Next((int)(num2 * 5.75))` == 0 hits at dayRate 60 (8280)
                // but not at dayRate 1 (496800) — same first sample, two spans.
                StreamReplay::new(s).next(0, 8_280) == 0
                    && StreamReplay::new(s).next(0, 496_800) != 0
            })
            .expect("a 8280-only seed exists");
        let mut fast = Rain::with_forced(fire_at_60, None, false);
        fast.update_time(60, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(fast.is_raining(), "the ×5.75 roll hit at dayRate 60");

        let mut slow = Rain::with_forced(fire_at_60, None, false);
        slow.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(
            !slow.is_raining(),
            "dayRate 1: the 8280-only seed misses the 496800 denominator"
        );

        // A draw ≡ 0 mod 496800 hits BOTH denominators (496800 = 8280 × 60) —
        // dayRate 1 is the plain 86400 shape.
        let fire_at_both = (1..8_000_000u64)
            .find(|&s| StreamReplay::new(s).next(0, 496_800) == 0)
            .expect("a 496800 seed exists");
        let mut both_fast = Rain::with_forced(fire_at_both, None, false);
        both_fast.update_time(60, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(both_fast.is_raining());
        let mut both_slow = Rain::with_forced(fire_at_both, None, false);
        both_slow.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(
            both_slow.is_raining(),
            "the plain 86400 shape fired at dayRate 1"
        );
    }

    #[test]
    fn test_DW_2_2_rain_time_zero_boundary_stops_rain_without_rolling() {
        // `Main.cs:66710-66724`: the drain hits `rainTime <= 0` (exactly 0 is
        // the boundary) → `StopRain`, and the `else if` roll is never
        // evaluated — the stream stays put.
        let mut w = rain_world();
        let mut rain = Rain::with_forced(7, None, false);
        rain.raining = true;
        rain.target = 0.8;
        rain.rain_time = 1;
        let state = rain.rng.clone();
        rain.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(!rain.is_raining());
        assert_eq!(rain.max_raining(), 0.0);
        assert_eq!(rain.rain_time, 0, "StopRain pins rainTime to 0 (`:66467`)");
        assert_eq!(rain.rng, state, "no roll is consumed on the stop arm");

        // One tick above the boundary survives and rolls (`rainTime` 2 → 1).
        let mut alive = Rain::with_forced(7, None, false);
        alive.raining = true;
        alive.target = 0.8;
        alive.rain_time = 2;
        alive.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(alive.is_raining(), "rainTime 1 is still above the boundary");
        assert_eq!(alive.rain_time, 1);
    }

    /// W4-f39 (folded, final phase) — the `:66704-66707` lanterns-up arm:
    /// a lantern night STOPS the rain at once — no `rainTime` drain, no
    /// strength-change roll, the stream untouched.
    #[test]
    fn the_lanterns_up_arm_stops_the_rain_without_draining_or_rolling() {
        let mut w = rain_world();
        let mut rain = Rain::with_forced(7, None, false);
        rain.raining = true;
        rain.target = 0.8;
        rain.rain_time = 50_000;
        let state = rain.rng.clone();
        rain.update_time(1, &mut w, true, false, 0.0, false, true, false, 0.0, 100);
        assert!(!rain.is_raining(), "LanternsUp → StopRain (`:66706`)");
        assert_eq!(rain.max_raining(), 0.0);
        assert_eq!(rain.rain_time, 0, "StopRain pins rainTime, not the drain");
        assert_eq!(rain.rng, state, "no strength roll on the lantern arm");
    }

    /// W4-c39 (graft, research/114 §13) — the `:66661-66668` head's
    /// OBSERVABLE rain-side effects: `UpdateTime`'s head runs BEFORE the
    /// ladybug drain and the rain branches, draw-free, and it leaves the
    /// `cloudBGAlpha` opacity alone (the head clears the `cloudBGActive`
    /// TRIGGER, not the drawn deck — the deck fades through the per-draw
    /// ramp `:61027-61042`). The clamp itself reduces only the
    /// `update_time_inner` locals: with lanterns up the `:66726` start arms
    /// are gated closed and the raining arm takes `StopRain` (`:66704-66707`),
    /// so the reduced `(cloud_bg_active, num_clouds)` have no consumer at this
    /// seam. Its C# side effect on the live statics is observed on the
    /// `CloudField` by
    /// `world_sim::weather::tests::c2914_lantern_clamp_sits_in_update_time_not_in_the_weather_half`
    /// (`cloud_bg_active == 0.0`, `num_clouds == 30`). This witness pins what
    /// IS observable here with the head's triggering deck (`cloudBGActive`
    /// 5.0 >= 1.0, `numClouds` 60 > 30): the opacity stays, the drain runs,
    /// nothing is drawn, and the lantern gate keeps the storm from starting.
    #[test]
    fn w4_c39_the_lantern_head_clamps_the_storm_deck_before_the_drain() {
        let mut w = rain_world();
        let mut rain = Rain::with_forced(7, None, false);
        rain.cloud_bg = 0.8;
        rain.lady_bug_rain_boost = 100;
        let state = rain.rng.clone();
        rain.update_time(1, &mut w, true, false, 0.0, false, true, false, 5.0, 60);
        // `Main.cs:66661-66668` clamps the cloudBGActive TRIGGER, not the
        // `cloudBGAlpha` opacity: the deck keeps its value and fades through
        // the per-draw ramp (`:61027-61042`).
        assert_eq!(rain.cloud_bg(), 0.8, "the lantern head leaves cloudBGAlpha");
        assert_eq!(rain.lady_bug_rain_boost, 99, "the drain still runs");
        assert_eq!(rain.rng, state, "the clamp draws nothing");
        assert!(
            !rain.is_raining(),
            "the lantern head leaves the overcast start gate closed"
        );
        // The contrast arm: no lanterns, the deck keeps its value.
        let mut plain = Rain::with_forced(7, None, false);
        plain.cloud_bg = 0.8;
        plain.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(plain.cloud_bg(), 0.8);
    }

    /// W4-f39 (folded, final phase) — the `:66726` gate on the start arms:
    /// `!slimeRain && !LanternsUp && !NextNightIsLanternNight`. Each flag
    /// closes the arms BEFORE any roll — a fire-seeded stream stays put.
    #[test]
    fn the_64890_gate_flags_close_the_start_arms_before_any_roll() {
        let mut w = rain_world();
        let fire = (1..8_000_000u64)
            .find(|&s| StreamReplay::new(s).next(0, 496_800) == 0)
            .expect("a 496800 seed exists");
        // The control: all flags down, the same seed starts the rain.
        let mut open = Rain::with_forced(fire, None, false);
        open.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(open.is_raining(), "the control fires");
        // Each gate flag alone closes the arms, draw-free.
        for (slime, lantern, next) in [(true, false, false), (false, true, false), (false, false, true)]
        {
            let mut gated = Rain::with_forced(fire, None, false);
            let state = gated.rng.clone();
            gated.update_time(1, &mut w, true, false, 0.0, slime, lantern, next, 0.0, 100);
            assert!(!gated.is_raining(), "the gate ({slime},{lantern},{next}) closes");
            assert_eq!(gated.rng, state, "no roll under the gate");
        }
    }

    #[test]
    fn test_update_time_night_start_roll_fires_without_a_day_time_gate() {
        // `Main.cs:66749-66761`: the start arms carry no `Main.dayTime` gate —
        // only the slime-rain roll at `:66762` is day-gated, and that block is
        // M4. A hit on the ×5.75 bound starts rain regardless of time of day.
        let mut w = rain_world();
        let fire = (1..8_000_000u64)
            .find(|&s| StreamReplay::new(s).next(0, 496_800) == 0)
            .expect("a 496800 seed exists");
        let mut rain = Rain::with_forced(fire, None, false);
        rain.update_time(1, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(rain.is_raining());
        assert!(rain.rain_time > 0);
    }

    #[test]
    fn test_lady_bug_boost_drains_by_day_rate_and_arms_the_third_start_roll() {
        // `Main.cs:66669-66672`: the boost drains by dayRate per tick (the
        // setter side — M4 ladybug deaths — is inert); `:66757-66759`: the
        // third start arm only rolls while the boost is up, after the first
        // arm missed and with the storm gate down (`cloud_bg` 0 skips the
        // second arm's roll entirely).
        let mut w = rain_world();
        let mut drain = Rain::with_forced(7, None, false);
        drain.lady_bug_rain_boost = 120;
        drain.update_time(60, &mut w, false, false, 0.0, false, false, false, 0.0, 100); // no 120-HP player: arms gated
        assert_eq!(drain.lady_bug_rain_boost, 60);
        drain.update_time(60, &mut w, false, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(
            drain.lady_bug_rain_boost, 0,
            "draining stops once <= 0 (the gate is `> 0`; the subtraction is NOT clamped)"
        );
        // The subtraction is unclamped (`Main.cs:66671`): boost 100 with
        // dayRate 60 goes 40 then -20, and the `> 0` gate only stops FURTHER
        // drains (`:66669`) — an implementation that clamped at 0 would fail
        // the -20 assertion.
        let mut over = Rain::with_forced(7, None, false);
        over.lady_bug_rain_boost = 100;
        over.update_time(60, &mut w, false, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(over.lady_bug_rain_boost, 40, "100 - 60");
        over.update_time(60, &mut w, false, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(over.lady_bug_rain_boost, -20, "unclamped: 40 - 60");
        over.update_time(60, &mut w, false, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(over.lady_bug_rain_boost, -20, "the `> 0` gate stops it");

        let fire = (1..200_000u64)
            .find(|&s| {
                // The first draw is arm 1's miss; the third arm's roll is the
                // SECOND stream draw.
                let mut r = StreamReplay::new(s);
                let d1 = r.next(0, 8_280);
                let d2 = r.next(0, 1_440);
                d1 != 0 && d2 == 0
            })
            .expect("a ladybug-arm seed exists");
        let mut rain = Rain::with_forced(fire, None, false);
        rain.lady_bug_rain_boost = 100;
        rain.update_time(60, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(rain.is_raining(), "the ladybug arm fired");

        let mut quiet = Rain::with_forced(fire, None, false);
        quiet.update_time(60, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert!(
            !quiet.is_raining(),
            "boost 0 gates the third arm before its roll"
        );
    }

    #[test]
    fn test_DW_2_3_cloud_alpha_ramp_moves_60x_at_day_rate_60() {
        // `Main.cs:63605-63634`: `num5 = 0.0005 * max(1, dayRate)` per step
        // toward `maxRaining` — one visual tick at dayRate 60 moves 60× the
        // dry constant. The storm deck's own ramp is per-draw now
        // (`cloud_bg_draw_step`, `Main.cs:61027-61042`) — witnessed below.
        let w = ground();
        let step = 1.0 / 60.0;
        let mut i = inputs();
        i.day_rate = 60;

        let mut fast = Rain::with_forced(11, None, false);
        fast.raining = true;
        fast.target = 1.0;
        fast.cloud_alpha_paused_step(i.day_rate, false);
        assert!(
            (fast.visual_alpha() - 0.03).abs() < 1e-6,
            "60× ramp: {}",
            fast.visual_alpha()
        );

        let mut slow = Rain::with_forced(11, None, false);
        slow.raining = true;
        slow.target = 1.0;
        i.day_rate = 1;
        slow.cloud_alpha_paused_step(i.day_rate, false);
        assert!(
            (slow.visual_alpha() - 0.0005).abs() < 1e-9,
            "dry ramp: {}",
            slow.visual_alpha()
        );

        // The storm deck (`cloudBGAlpha`) no longer rides the drop-sim tick:
        // `cloud_bg_draw_step` runs per DRAW at the C# rate —
        // `0.0005 * dayRate` RAW (`Main.cs:61029/61037`), toward 1 while
        // cloudBGActive > 0 and toward 0 otherwise (W4-g69 deviation fix).
        let mut deck = Rain::with_forced(11, None, false);
        i.day_rate = 60;
        deck.update(&w, &i, step, None);
        assert_eq!(deck.cloud_bg(), 0.0, "the tick no longer moves the deck");
        deck.cloud_bg_draw_step(1.0, 60);
        assert!(
            (deck.cloud_bg() - 0.03).abs() < 1e-6,
            "deck at FF: {}",
            deck.cloud_bg()
        );
        let mut dry = Rain::with_forced(11, None, false);
        dry.cloud_bg_draw_step(1.0, 1);
        assert!(
            (dry.cloud_bg() - 0.0005).abs() < 1e-9,
            "deck dry: {}",
            dry.cloud_bg()
        );
    }

    #[test]
    fn w4_g69_cloud_bg_draw_step_replays_the_csharp_ramp() {
        // `Main.cs:61027-61042` verbatim: active > 0 climbs 0.0005*dayRate
        // capped at 1; active <= 0 falls the same step floored at 0; the
        // RAW dayRate 0 freezes it (no max(1, …) — the C# multiplies the
        // unclamped static).
        let mut r = Rain::with_forced(11, None, false);
        // Climb: 100 draws at dayRate 1 = 0.05.
        for _ in 0..100 {
            r.cloud_bg_draw_step(0.5, 1);
        }
        assert!((r.cloud_bg() - 0.05).abs() < 1e-6, "{}", r.cloud_bg());
        // The cap at 1 (2100 draws × 0.0005 = 1.05 -> clamped).
        for _ in 0..2100 {
            r.cloud_bg_draw_step(1.0, 1);
        }
        assert_eq!(r.cloud_bg(), 1.0, "the ramp caps at 1");
        // The fall arm: active <= 0 (the cooldown climb is negative).
        for _ in 0..100 {
            r.cloud_bg_draw_step(-500.0, 1);
        }
        assert!((r.cloud_bg() - 0.95).abs() < 1e-5, "{}", r.cloud_bg());
        // The floor at 0.
        for _ in 0..2100 {
            r.cloud_bg_draw_step(0.0, 1);
        }
        assert_eq!(r.cloud_bg(), 0.0, "the ramp floors at 0");
        // dayRate 0 freezes both arms (the C# multiplies the raw static).
        r.cloud_bg_draw_step(1.0, 0);
        assert_eq!(r.cloud_bg(), 0.0);
        r.cloud_bg = 0.5;
        r.cloud_bg_draw_step(-1.0, 0);
        assert_eq!(r.cloud_bg(), 0.5);
        // The boundary: active exactly 0 takes the FALL arm (`> 0f` strict).
        r.cloud_bg_draw_step(0.0, 60);
        assert!((r.cloud_bg() - 0.47).abs() < 1e-6, "{}", r.cloud_bg());
    }

    #[test]
    fn test_DW_2_4_forced_pin_precedence_over_update_time() {
        // The TR_RAIN pin is the scheduler: `update_time` never runs under it
        // (the retired session schedule skipped the same way) — a dead
        // `rainTime` cannot stop a pinned storm and no roll consumes the
        // stream. TR_NO_WEATHER (`calm`) disables the rolls the same way.
        let mut w = rain_world();
        let mut rain = Rain::with_forced(7, Some(0.8), false);
        rain.rain_time = 0;
        rain.lady_bug_rain_boost = 100;
        let state = rain.rng.clone();
        rain.update_time(60, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(rain.rain_time, 0, "no drain under the pin");
        assert_eq!(rain.lady_bug_rain_boost, 100, "no drain under the pin");
        assert_eq!(rain.rng, state, "no rolls under the pin");
        // The pin still owns the visual state through the drop-sim tick.
        let mut i = inputs();
        i.camera = Vec2::new(512.0, 400.0);
        i.day_rate = 60;
        rain.update(&w, &i, 1.0 / 60.0, None);
        assert_eq!(rain.max_raining(), 0.8);
        assert!(rain.is_raining());

        let mut quiet = Rain::with_forced(9, None, true);
        quiet.lady_bug_rain_boost = 100;
        let state = quiet.rng.clone();
        quiet.update_time(60, &mut w, true, false, 0.0, false, false, false, 0.0, 100);
        assert_eq!(
            quiet.lady_bug_rain_boost, 100,
            "no drain under TR_NO_WEATHER"
        );
        assert_eq!(quiet.rng, state);
    }

    /// W4-f39 Phase B compose (d130 retire) — the anniversary coin-rain range
    /// (`Main.cs:66482-66487`): `tenthAnniversaryWorld && !getGoodWorld`
    /// narrows `RollLuck(range)` from 25 to 5. The DRAW COUNT at luck 0 is
    /// unchanged (one `Next(range)`, plus the coin draw on a hit) — only the
    /// denominator moves. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_f39_compose_the_anniversary_range_is_5_not_25() {
        let mut anniv = rain_world();
        anniv.seeds.insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        // Find a seed whose first draw hits Next(5)==0 but misses Next(25)!=0
        // — the coin arm fires ONLY on the anniversary world.
        let seed = (1..100_000u64)
            .find(|&s| {
                let d = StreamReplay::new(s).next(0, 5);
                let q = StreamReplay::new(s).next(0, 25);
                d == 0 && q != 0
            })
            .expect("a discriminating seed exists");
        let mut a = Rain::with_forced(seed, None, false);
        a.start_rain(&mut anniv, false, 0.0);
        let mut r = StreamReplay::new(seed);
        assert_eq!(r.next(0, 5), 0, "the anniversary roll hits");
        let _coin = r.next(75, 151); // the coin draw was consumed
        let (want_time, want_target, want_state) = replay_start_rain_tail(&mut r);
        assert_eq!(a.rng, want_state, "the anniversary stream position");
        assert_eq!(a.rain_time, want_time);
        assert_eq!(a.target, want_target);
        // The same seed on a classic world misses Next(25) — no coin draw.
        let mut classic = rain_world();
        let mut c = Rain::with_forced(seed, None, false);
        c.start_rain(&mut classic, false, 0.0);
        let mut r = StreamReplay::new(seed);
        assert_ne!(r.next(0, 25), 0, "the classic roll misses");
        let (want_time, want_target, want_state) = replay_start_rain_tail(&mut r);
        assert_eq!(c.rng, want_state, "the classic stream skips the coin draw");
        assert_eq!(c.rain_time, want_time);
        assert_eq!(c.target, want_target);
        // getGood (FOR_THE_WORTHY) cancels the narrowing (`!getGoodWorld`).
        let mut ftw = rain_world();
        ftw.seeds.insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        ftw.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut f = Rain::with_forced(seed, None, false);
        f.start_rain(&mut ftw, false, 0.0);
        assert_eq!(f.rng, c.rng, "anniversary+getGood keeps the 25 range");
    }

    #[test]
    fn test_DW_2_4_coin_rain_roll_is_consumed_without_a_spawn() {
        // `Main.cs:66488-66494`: on a `RollLuck(25)` hit the coin value
        // (`Next(75,151) * 100 * 100 * maxTilesX/4200f`) is stored into
        // `World.coin_rain` (W4-f45). This witness pins the ROLL half: the
        // stream position proves both draws happened and the value lands in
        // the world mirror. The SPEND half — the `Main.coinRain` block
        // (`WorldGen.cs:72571-72620`: `Next(30)`, the position/player rolls,
        // items 71/72/73, `coinRain -= num22`) — is ported in
        // `world_sim::growth::spawn_falling_objects` and witnessed by
        // `test_DW_2_4_coin_rain_drain_spawns_coin_items_in_the_world_tick`
        // below; the test name is kept for its docs/research references.
        let hit = (1..10_000u64)
            .find(|&s| StreamReplay::new(s).next(0, 25) == 0)
            .expect("a RollLuck hit seed exists");
        let mut w = rain_world();
        let mut rain = Rain::with_forced(hit, None, false);
        rain.start_rain(&mut w, false, 0.0);
        assert!(rain.is_raining());
        let (want_time, want_target, want_state) = replay_start_rain(hit);
        assert_eq!(rain.rng, want_state, "the coin draw was consumed");
        assert_eq!(rain.rain_time, want_time);
        assert_eq!(rain.target, want_target);
        // Sanity: the pinned seed really took the coin arm — and the value
        // landed in the world mirror (the `.wld` flags block carries it).
        let mut r = StreamReplay::new(hit);
        assert_eq!(r.next(0, 25), 0, "the seed hits RollLuck(25)");
        let coin = r.next(75, 151);
        let num = 64.0f32 / 4200.0; // `ground()` is 64 tiles wide
        let want_coin_rain = ((coin as i32 * 100 * 100) as f32 * num) as i32;
        assert_eq!(w.coin_rain, want_coin_rain, "coinRain stored (W4-f45)");
        // `StopRain` zeroes it (`Main.cs:66470`).
        rain.stop_rain(&mut w);
        assert_eq!(w.coin_rain, 0, "StopRain clears coinRain");
    }

    /// W4-f45 — the `WorldGen.cs:72571-72620` coin-rain SPEND half: while
    /// `Main.raining && !Main.IsItStorming`, `SpawnFallingObjects` rolls
    /// `Next(30)`; on a hit it spends `num22` from `Main.coinRain` and spawns
    /// one coin item (71/72/73) through `Item.NewItem`. The port lives in
    /// `world_sim::growth::spawn_falling_objects`; this witness drives the
    /// production growth tick until the roll hits.
    #[test]
    fn test_DW_2_4_coin_rain_drain_spawns_coin_items_in_the_world_tick() {
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        // `SpawnFallingObjects` needs a world surface (`:71678-71681`) and the
        // growth pick bands need a width past the 50/100 tile insets.
        app.world = World::new("rain-coin".into(), 200, 150);
        app.rngs.reset(app.world.seed as i32);
        // `isThereAWorldSurface` needs >50, but the growth pass also draws
        // `Next((int)worldSurface - 1, maxTilesY - 20)` (`WorldGen.cs:72388`),
        // so the surface must stay below `height - 20` (130 here).
        app.world.world_surface = 100.0;
        app.wind.storming = false;
        app.rain.raining = true;
        app.world.coin_rain = 1_000_000;
        let mut hit = false;
        for _ in 0..300 {
            crate::world_sim::growth::update_growth(&mut app, 1.0 / 60.0);
            if app.world.coin_rain < 1_000_000 {
                hit = true;
                break;
            }
        }
        assert!(
            hit,
            "a `Next(30)` hit spends coin_rain (1 hit in 300 ticks is certain)"
        );
        assert!(
            app.items.iter().any(|it| matches!(it.kind, 71 | 72 | 73)),
            "the coin-rain hit spawns a coin item (71/72/73)"
        );
        assert!(app.world.coin_rain >= 0, "coinRain never goes negative");
        // The dry arm: `!Main.raining` zeroes the counter (`:72573-72576`).
        app.rain.raining = false;
        app.world.coin_rain = 5;
        crate::world_sim::growth::update_growth(&mut app, 1.0 / 60.0);
        assert_eq!(app.world.coin_rain, 0, "!raining clears coinRain");
    }

    #[test]
    fn test_DW_3_4_coin_rain_luck_selects_the_branch_without_reordering() {
        // DW-3.4 — `Main.cs:66487` rides the real player luck: at luck 1.0
        // the hit branch always fires and consumes its 3 draws (float gate +
        // inner Next(12, 25) + outer Next(inner) — `Luck.cs:9`), where luck 0
        // consumes the single plain Next(25) — the same stream,
        // branch-selected, no reordering; the ladder tail behind the gate is
        // unchanged.
        let mut w = rain_world();
        for seed in [42u64, 1337, 90_210, 271_828] {
            let mut rain = Rain::with_forced(seed, None, false);
            rain.start_rain(&mut w, false, 1.0);
            assert!(rain.is_raining(), "seed {seed}");
            let mut r = StreamReplay::new(seed);
            replay_start_rain_head(&mut r, 1.0);
            let (want_time, want_target, want_state) = replay_start_rain_tail(&mut r);
            assert_eq!(rain.rng, want_state, "seed {seed}: exact stream position");
            assert_eq!(rain.rain_time, want_time, "seed {seed}: rainTime ladder");
            assert_eq!(rain.target, want_target, "seed {seed}: ChangeRain band");
            // And the luck-0 run from the same seed sits elsewhere.
            let mut plain = Rain::with_forced(seed, None, false);
            plain.start_rain(&mut w, false, 0.0);
            assert_ne!(plain.rng, rain.rng, "seed {seed}: the branch differs");
        }
    }

    #[test]
    fn test_DW_2_2_update_time_runs_inside_the_world_tick() {
        // The phase-2 slot: `update_time` runs inside `update_world_tick`
        // after the wind loop and before the sandstorm arm — a dead storm
        // stops in one tick and the sandstorm still decays behind it.
        use crate::app::flow::front_flow_tests::flow_app;
        let mut app = flow_app(None, vec![], vec![]);
        app.rain = Rain::with_forced(7, None, false);
        app.rain.raining = true;
        app.rain.target = 0.8;
        app.rain.rain_time = 0;
        app.world.world_surface = 200.0; // `isThereAWorldSurface`
        app.sandstorm.happening = true;
        app.sandstorm.time_left = 5_000;
        crate::world_sim::weather::update_world_tick(&mut app, 1.0 / 60.0);
        assert!(!app.rain.is_raining(), "StopRain fired inside the tick");
        assert_eq!(app.rain.max_raining(), 0.0);
        assert!(
            app.sandstorm.time_left < 5_000,
            "the sandstorm arm ran after the rain section"
        );
    }

    // ---- g67 transplanted: the rain collision splash → DustPool lane -------
    // g67 `40128e5d`'s seven witnesses, adapted to this branch's fixed
    // 750-slot pool (`pin_drop` instead of the compacted-Vec push, quality
    // through `RainInputs` instead of the `Rain.gfx_quality` field) per
    // docs/research/83 §3. Derived by hand from the C# (`Rain.cs:99-136`,
    // `Dust.cs:75-256`'s default block, `Dust.cs:1909-1949`) over the port's
    // `UnifiedRandom` dust seam (`DustRng for tr_core::UnifiedRandom`): the
    // C# `Next`/`NextFloat` conversions on the 56-int subtractive generator.

    /// A TALL ground world: `Collision.SolidCollision`/`WetCollision` clamp
    /// their scan at `maxTilesY - 40` (`Collision.cs:2721-2722`/`:1597-1598`), so the
    /// 64-tall `ground()`'s row-30 floor is invisible to the real probes —
    /// the collision witnesses need rows under `height - 40` (128 − 40 = 88).
    fn tall_ground() -> World {
        let mut w = World::new("rain-tall".into(), 64, 128);
        for x in 0..64 {
            for y in 30..128 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    /// g67 witness — `Rain.cs:120-135`'s solid-kill splash: the gate roll,
    /// the `NewDust(position - velocity, 2, 2, 33)` defaults and the eight
    /// recipe writes. Hand-derived on seed 7's stream: the gate is
    /// `Next(100)`; the default block's six draws are
    /// `Next(1)`×2 (the min-5 box), `Next(-20,21)`×2 (velocity), `Next(3)`
    /// (frame row), `Next(-20,21)` (scale). Every expected value below is
    /// pinned through the SAME seam the spawn uses, so the test replays the
    /// stream draw-for-draw rather than trusting a snapshot.
    #[test]
    fn w4_g67_solid_impact_spawns_the_recipe_dust_on_rains_stream() {
        let w = tall_ground();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        let i = inputs(); // gfx_quality 1: the gate always passes
        // Impact: pos (500, 470) + vel (0, 14) → (500, 484) — inside the
        // row-30 solid (480..496). `position - velocity` = (500, 470).
        let pos = Vec2::new(500.0, 470.0);
        let vel = Vec2::new(0.0, 14.0);
        pin_drop(&mut rain, 0, pos, vel);
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        // Replay the expected stream on a twin of Rain's seeded state.
        let mut twin = rain.rng.clone();
        // `Rain.cs:123`: the gate is `Main.rand.Next(100) < gfxQuality * 100f`.
        // This draw is the stream advance the twin below must match; at quality
        // 1 the comparison is unconditionally true, so asserting the sample is
        // tautological (`x % 100` is always < 100) — a20-s22-1.
        let _gate = twin.next_max(100);
        // The default block, `Dust.cs:153-193`, over the same UnifiedRandom.
        let jx = twin.next_max(1); // width 2 → min-5 box → Next(1) = 0
        let jy = twin.next_max(1);
        let vx = twin.next_range(-20, 21) as f32 * 0.1;
        let vy = twin.next_range(-20, 21) as f32 * 0.1;
        let row = twin.next_max(3);
        let sc = 1.0 + twin.next_range(-20, 21) as f32 * 0.01;
        // Type 33's spawn tweak (`Dust.cs:237-242`): alpha 170, vel ×0.5,
        // vel.Y += 1 — BEFORE the recipe writes.
        let tweak_v = Vec2::new(vx, vy) * 0.5 + Vec2::new(0.0, 1.0);
        // The eight recipe writes (`Rain.cs:125-133`).
        let want_pos = Vec2::new(500.0 + jx as f32 + 4.0 - 2.0, 470.0 + jy as f32 + 4.0 + 2.0);
        let want_vel = tweak_v * 0.1 + -vel * 0.025 - Vec2::new(0.0, 2.0);
        rain.update_drops(&w, &i, Some((&mut pool, &ctx)));
        assert_eq!(rain.drop_count(), 0, "the solid kill fired");
        assert_eq!(rain.rng, twin, "gate + 6 default-block draws, in order");
        let live: Vec<_> = pool.slots()[..tr_core::particles::DUST_SENTINEL]
            .iter()
            .filter(|d| d.active)
            .collect();
        assert_eq!(live.len(), 1, "one splash dust");
        let d = live[0];
        assert_eq!(
            d.dust_type, 33,
            "dustWater(): the small-world beach style 13 maps to the default 33"
        );
        assert_eq!(d.position, want_pos);
        assert_eq!(d.velocity, want_vel);
        assert_eq!(d.alpha, 38, "`:128` overwrites the tweak's 170");
        assert_eq!(d.scale, 0.6, "`:132` overwrites the rolled scale (twin: {sc})");
        assert!(d.no_gravity, "`:133`");
        assert_eq!(d.frame_x, 330);
        assert_eq!(d.frame_y, 10 * row);
        assert_eq!((d.frame_w, d.frame_h), (8, 8));
        assert_eq!(d.color, tr_core::particles::Color::default());
    }

    /// g67 witness — the gfx gate (`Rain.cs:120`): quality 0 rolls
    /// `Next(100)` and NEVER spawns (the roll still consumes the stream).
    #[test]
    fn w4_g67_the_gfx_gate_rolls_even_when_it_refuses() {
        let w = tall_ground();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        let mut i = inputs();
        i.gfx_quality = 0.0;
        pin_drop(&mut rain, 0, Vec2::new(500.0, 470.0), Vec2::new(0.0, 14.0));
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        let mut twin = rain.rng.clone();
        let _gate = twin.next_max(100);
        rain.update_drops(&w, &i, Some((&mut pool, &ctx)));
        assert_eq!(rain.rng, twin, "exactly ONE draw: the gate");
        assert_eq!(splash_count(&pool), 0, "quality 0: no splash");
    }

    /// g67 witness — `Dust.NewDust`'s OWN paused guard (`Dust.cs:86-89`): a
    /// paused ctx returns the sentinel BEFORE any draw and BEFORE any slot
    /// write. A paused frame never reaches this from `Rain.Update` (C#
    /// returns at `Rain.cs:101-104`, ahead of the gate and the spawn); the
    /// port's `allow_rain` snapshot carries that gate — see
    /// `w4_g67_paused_frame_leaves_drops_rng_and_pool_untouched`.
    #[test]
    fn w4_g67_the_paused_ctx_refuses_inside_new_dust_without_a_draw_or_a_write() {
        let w = tall_ground();
        let paused = tr_core::particles::SpawnCtx {
            game_paused: true,
            ..splash_ctx()
        };
        let mut pool = tr_core::particles::DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        let state = rng.clone();
        let r = pool.new_dust(
            &mut rng,
            &paused,
            &w,
            Vec2::new(500.0, 470.0),
            2,
            2,
            33,
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        assert_eq!(
            r,
            tr_core::particles::DUST_SENTINEL,
            "the paused guard refuses"
        );
        assert_eq!(rng, state, "the guard precedes every draw");
        assert!(!pool.slot(tr_core::particles::DUST_SENTINEL).active);
        assert_eq!(
            pool.slot(tr_core::particles::DUST_SENTINEL).alpha,
            0,
            "no sentinel write: the guard returns before the recipe writes"
        );
        assert_eq!(splash_count(&pool), 0);
        // Control: the same call with the pause lifted allocates the slot
        // (`:105` splits 308/33/52/... onto the splash arm — type 33).
        let live = splash_ctx();
        let mut live_rng = UnifiedRandom::new(7);
        let r = pool.new_dust(
            &mut live_rng,
            &live,
            &w,
            Vec2::new(500.0, 470.0),
            2,
            2,
            33,
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        assert_ne!(
            r,
            tr_core::particles::DUST_SENTINEL,
            "not paused: the slot is allocated"
        );
        assert_eq!(splash_count(&pool), 1);
    }

    /// g67 witness — `Rain.Update`'s paused return (`Rain.cs:101-104`): a
    /// paused frame (`FocusHelper.AllowRain == false`, the port's
    /// `allow_rain` snapshot) leaves every drop where it was, draws nothing
    /// on Rain's stream and spawns no splash. Control: the same frame with
    /// the gate open moves the drop to (500, 484), kills it in the row-30
    /// solid and splashes.
    #[test]
    fn w4_g67_paused_frame_leaves_drops_rng_and_pool_untouched() {
        let w = tall_ground();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        pin_drop(&mut rain, 0, Vec2::new(500.0, 470.0), Vec2::new(0.0, 14.0));
        rain.set_allow_rain(false);
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        let state = rain.rng.clone();
        rain.update(&w, &inputs(), 1.0 / 60.0, Some((&mut pool, &ctx)));
        assert_eq!(rain.rng, state, "no draw on a paused frame (`:101-104`)");
        assert_eq!(
            rain.drops[0].pos,
            Vec2::new(500.0, 470.0),
            "the drop did not move (`:105` is behind the return)"
        );
        assert!(rain.drops[0].active);
        assert_eq!(splash_count(&pool), 0, "no splash on a paused frame");
        // Control: the gate open on the same frame.
        rain.set_allow_rain(true);
        rain.update(&w, &inputs(), 1.0 / 60.0, Some((&mut pool, &ctx)));
        assert_eq!(splash_count(&pool), 1, "the open frame splashes");
    }

    /// g67 witness — the below-screen kill ALSO spawns (`Rain.cs:120`'s
    /// combined branch): a drop past `screenPosition.Y + screenHeight + 100`
    /// rolls the gate and calls NewDust; the off-screen cull
    /// (`Dust.cs:102-105`, margin 400 at dCount 0) is what drops it.
    #[test]
    fn w4_g67_below_screen_kill_rolls_the_gate_and_culls_far_dust() {
        let w = ground();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        let i = inputs();
        // bottom = 400 + 100 + 100 = 600. The drop lands at y 605 — below,
        // dry (the ground rows are solid but the y-clamp `height-40`=24
        // keeps SolidCollision off them) and inside the dust cull box
        // (view y 300..500 + margin 400 → -100..900; 605-14=591 is INSIDE,
        // so this one SURVIVES the cull — the C# spawns it too).
        pin_drop(&mut rain, 0, Vec2::new(500.0, 591.0), Vec2::new(0.0, 14.0));
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        rain.update_drops(&w, &i, Some((&mut pool, &ctx)));
        assert_eq!(rain.drop_count(), 0, "below-screen kill");
        assert_eq!(splash_count(&pool), 1, "the combined branch spawns it");
        // Far below (y 1205 → moved to 1219 → NewDust gets pos-vel = 1219-14
        // = 1205 > 900): the cull refuses.
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        pin_drop(&mut rain, 0, Vec2::new(500.0, 1205.0), Vec2::new(0.0, 14.0));
        let mut pool = tr_core::particles::DustPool::new();
        let mut twin = rain.rng.clone();
        let _gate = twin.next_max(100);
        rain.update_drops(&w, &i, Some((&mut pool, &ctx)));
        assert_eq!(rain.rng, twin, "the cull precedes the default draws");
        assert_eq!(splash_count(&pool), 0, "off-screen dust culled");
    }

    /// g67 witness — the wet-kill arm (`Rain.cs:120`'s WetCollision):
    /// a drop entering a liquid tile dies and splashes; the probe is the
    /// 2×2 inset rect (`Collision.cs:1575-1590`), the surface at
    /// `tileY + (256-liquid)/32*2`.
    #[test]
    fn w4_g67_wet_surface_impact_splashes() {
        let mut w = World::new("wet".into(), 64, 128);
        // A full water tile at (31, 29): surface y = 464, box 464..480.
        let idx = w.index(31, 29);
        w.tiles[idx].liquid = 255;
        w.compute_column_surface();
        w.compute_chunks();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        // The drop's next step lands at (500, 466): the 2×2 probe's inset
        // rect (500..502, 466.5..467.5) overlaps the water surface.
        pin_drop(&mut rain, 0, Vec2::new(500.0, 452.0), Vec2::new(0.0, 14.0));
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        rain.update_drops(&w, &inputs(), Some((&mut pool, &ctx)));
        assert_eq!(rain.drop_count(), 0, "the wet kill fired");
        assert_eq!(splash_count(&pool), 1, "wet impacts splash too");
    }

    /// g67 witness — the production splash arm (`Dust.cs:1909-1949`) through
    /// `tr_core::dust_physics::type_chain` (the executed shared copy), the
    /// no-gravity spray on a dry, still-X splash: the solid probe zeroes
    /// nothing (open air), the spin +0.5 then the −0.01 nibble, the fade
    /// pair (+2 alpha, −0.005 scale), the sign-picked +0.2 spin, the +0.03
    /// grow, the ×1.05 X stretch and the +0.15 sink. No RNG draws. The chain
    /// then layers the generic `Dust.cs:2146-2148` drag (vx ×0.99), the
    /// `Dust.cs:2154-2157` rotation rebuild (`+= vx * 0.5`) and the
    /// `Dust.cs:2196-2205` burn-out (−0.01 scale) — the values below include
    /// them.
    #[test]
    fn w4_g67_the_splash_arm_runs_the_1834_chain() {
        let w = World::new("air".into(), 64, 64);
        let mut d = tr_core::particles::Dust {
            dust_type: 33,
            position: Vec2::new(500.0, 300.0),
            velocity: Vec2::new(0.0, -1.0),
            alpha: 38,
            scale: 0.6,
            rotation: 0.0,
            no_gravity: true,
            active: true,
            ..Default::default()
        };
        // The arm is a bare statement (the FIRST-ladder sentinel is NOT data):
        // it always runs the family ladder and never returns a match flag.
        splash_chain(&mut d, &w);
        // Still X: rotation +0.5, scale −0.01; fade +2/−0.005; noGravity:
        // X ≥ 0 → +0.2 spin, +0.03 scale, ×1.05 X, +0.15 Y.
        assert_eq!(d.alpha, 40);
        assert!((d.scale - (0.6 - 0.01 - 0.005 + 0.03 - 0.01)).abs() < 1e-6);
        assert!((d.rotation - 0.7).abs() < 1e-6);
        assert_eq!(d.velocity.x, 0.0);
        assert!((d.velocity.y - (-1.0 + 0.15)).abs() < 1e-6);
        // Still-X in a SOLID tile (`Dust.cs:1913-1916`): the toggle collapses,
        // and the SAME spin/nibble/fade/no-gravity ladder runs after it.
        let mut ws = World::new("air".into(), 64, 64);
        let idx = ws.index(31, 18); // tile (31,18) covers px 496..512 × 288..304
        ws.tiles[idx].kind = 1; // dirt — TILE_SOLID
        ws.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut d = tr_core::particles::Dust {
            dust_type: 33,
            position: Vec2::new(500.0, 300.0),
            velocity: Vec2::new(0.0, -1.0),
            alpha: 38,
            scale: 0.6,
            rotation: 0.0,
            no_gravity: true,
            active: true,
            ..Default::default()
        };
        splash_chain(&mut d, &ws);
        // 0.0 (solid) − 0.01 (still-X nibble) − 0.005 (fade) + 0.03 (grow)
        // − 0.01 (generic burn-out).
        assert!((d.scale - 0.005).abs() < 1e-6, "scale {}", d.scale);
        assert!((d.rotation - 0.7).abs() < 1e-6, "the spin still runs");
        // Moving X < 0: the −0.2 spin arm, no still-X block; the chain's drag
        // (vx ×0.99) and rotation rebuild (`+= vx * 0.5`) follow.
        let mut d = tr_core::particles::Dust {
            dust_type: 33,
            velocity: Vec2::new(-2.0, 5.0),
            alpha: 38,
            scale: 0.6,
            no_gravity: true,
            active: true,
            ..Default::default()
        };
        splash_chain(&mut d, &w);
        assert!(
            (d.rotation - (-0.2 - 2.1 * 0.99 * 0.5)).abs() < 1e-6,
            "the negative-X spin + the generic rebuild"
        );
        assert!(
            (d.velocity.x - -2.1 * 0.99).abs() < 1e-6,
            "×1.05 then the generic ×0.99 drag"
        );
        assert!(
            (d.velocity.y - 4.15).abs() < 1e-6,
            "the >4 clamp then the +0.15 sink"
        );
        // Wet contact: +20 alpha and −0.1 scale on top of the fade pair.
        let mut ww = World::new("wet".into(), 64, 64);
        let idx = ww.index(31, 18);
        ww.tiles[idx].liquid = 255; // surface y 288..304 — the 4×4 probe at 300 hits
        let mut d = tr_core::particles::Dust {
            dust_type: 33,
            position: Vec2::new(500.0, 300.0),
            velocity: Vec2::new(1.0, 0.0),
            alpha: 38,
            scale: 0.6,
            no_gravity: true,
            active: true,
            ..Default::default()
        };
        splash_chain(&mut d, &ww);
        assert_eq!(d.alpha, 60, "38 + 20 (wet) + 2 (fade)");
        assert!((d.scale - (0.6 - 0.1 - 0.005 + 0.03 - 0.01)).abs() < 1e-6);
        // The alpha-255 kill zeroes the scale (`Dust.cs:1925-1930`).
        let mut d = tr_core::particles::Dust {
            dust_type: 33,
            velocity: Vec2::new(1.0, 0.0),
            alpha: 254,
            scale: 0.6,
            no_gravity: true,
            active: true,
            ..Default::default()
        };
        splash_chain(&mut d, &w);
        assert_eq!(d.alpha, 256);
        assert!(
            (d.scale - 0.02).abs() < 1e-6,
            "zeroed, +0.03 grow, −0.01 burn-out: {}",
            d.scale
        );
        // A non-family type takes NO arm write: type 999 leaves the alpha alone
        // and only the generic tail (burn-out −0.01) touches the scale.
        let mut d = tr_core::particles::Dust {
            dust_type: 999,
            scale: 1.0,
            alpha: 10,
            active: true,
            ..Default::default()
        };
        splash_chain(&mut d, &w);
        assert_eq!(d.alpha, 10, "no splash-arm alpha write");
        assert!(
            (d.scale - 0.99).abs() < 1e-6,
            "only the generic −0.01 burn-out: {}",
            d.scale
        );
    }

    /// g67 witness — the splash family rides the SHARED `update_dust`
    /// loop (the minecart::tick seam): the head move precedes the arm, the
    /// generic no-gravity tail (`Dust.cs:2412-2419`) runs alongside (the arm
    /// returns false), and the scale-floor kill fires below 0.1.
    #[test]
    fn w4_g67_splashes_tick_through_the_shared_pool_loop() {
        let w = World::new("air".into(), 64, 64);
        let mut pool = tr_core::particles::DustPool::new();
        {
            let d = pool.slot_mut(0);
            d.active = true;
            d.dust_type = 33;
            d.position = Vec2::new(500.0, 300.0);
            d.velocity = Vec2::new(0.0, -1.0);
            d.alpha = 38;
            d.scale = 0.6;
            d.no_gravity = true;
            d.frame_x = 330;
            d.frame_w = 8;
            d.frame_h = 8;
        }
        let mut rng = tr_core::UnifiedRandom::new(7);
        crate::minecart::tick(
            &mut pool,
            &mut rng,
            6000,
            Vec2::new(500.0, 300.0),
            Vec2::new(1600.0, 900.0),
            1.0,
            &w,
            crate::minecart::DustPlayerSnap::default(),
            false,
            &tr_core::particles::SpawnCtx::default(),
        );
        let d = pool.slot(0);
        assert!(d.active);
        assert_eq!(d.position, Vec2::new(500.0, 299.0), "the :485 move first");
        // Arm: alpha 40, scale 0.615, rot 0.7, vel (0, -0.85); then the
        // fadeIn-0 burn-out `-0.01` (`Dust.cs:2196-2205`, 33 is not 213/260) and
        // the tail's ×0.92 damp + −0.04 shrink.
        assert_eq!(d.alpha, 40);
        assert!((d.scale - (0.615 - 0.01 - 0.04)).abs() < 1e-6, "arm + tail shrink");
        assert!((d.velocity.y - (-0.85 * 0.92)).abs() < 1e-6, "the tail damp");
        // The scale floor: a 0.11 splash with moving X shrinks under 0.1 in
        // one tick (arm −0.005 + 0.03 = +0.025, tail −0.04 → net −0.015).
        let d = pool.slot_mut(0);
        d.scale = 0.11;
        d.velocity = Vec2::new(1.0, 0.0);
        crate::minecart::tick(
            &mut pool,
            &mut rng,
            6000,
            Vec2::new(500.0, 300.0),
            Vec2::new(1600.0, 900.0),
            1.0,
            &w,
            crate::minecart::DustPlayerSnap::default(),
            false,
            &tr_core::particles::SpawnCtx::default(),
        );
        assert!(!pool.slot(0).active, "0.11 − 0.015 < the 0.1 floor");
    }

    /// g67 witness — the RNG census: N solid impacts consume exactly
    /// N × (1 gate + 6 default-block) draws on Rain's stream, in slot order
    /// (the fixed pool's walk order — the compacted Vec's kill order in
    /// g67); the pool's pressure bands never roll at slot 0..N (dCount 0,
    /// the low band resets it). A second Rain from the same seed replays
    /// the identical stream.
    #[test]
    fn w4_g67_the_splash_draws_ride_rains_stream_in_kill_order() {
        let w = tall_ground();
        let i = inputs();
        let mut a = Rain::with_forced(7, Some(1.0), false);
        let mut b = Rain::with_forced(7, Some(1.0), false);
        for r in [&mut a, &mut b] {
            for k in 0..5 {
                pin_drop(
                    r,
                    k,
                    Vec2::new(400.0 + k as f32 * 32.0, 470.0),
                    Vec2::new(0.0, 14.0),
                );
            }
        }
        let mut pa = tr_core::particles::DustPool::new();
        let mut pb = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        a.update_drops(&w, &i, Some((&mut pa, &ctx)));
        b.update_drops(&w, &i, Some((&mut pb, &ctx)));
        assert_eq!(a.rng, b.rng, "the same seed replays the same draws");
        assert_eq!(splash_count(&pa), 5);
        for idx in 0..tr_core::particles::DUST_SENTINEL {
            assert_eq!(pa.slot(idx), pb.slot(idx), "slot {idx} byte-equal");
        }
        // The census: 5 kills × 7 draws from the seed state.
        let mut twin = Rain::with_forced(7, Some(1.0), false).rng;
        for _ in 0..(5 * 7) {
            twin.next();
        }
        assert_eq!(a.rng, twin, "5 × (gate + 6 defaults), no extra draws");
    }

    // --- g67b residual folds (d2dd8989 / 5c9398ea / 2c452eddb / 112d1b20),
    // re-pinned to the d130 fixed-slot pool + RainInputs shape.

    /// g67b witness (d2dd8989) — the `gameMenu` kill-only arm
    /// (`Rain.cs:106-112`): the drop still MOVES (`:105` runs first), dies
    /// only below `screenPosition.Y + screenHeight + 2000`, and NEITHER the
    /// gfx gate NOR a splash fires (the else-if chain never reaches `:120`).
    /// view bottom = 400 + 100 = 500 → menu bound 2500.
    #[test]
    fn w4_g67_menu_arm_kills_only_below_plus_2000_without_a_roll() {
        // The one-row floor at row 80 (the (c) rig of the impact-gate
        // witness): the probes clamp at height-40 = 88, so row 80 is solid.
        let mut w = World::new("rain-tall".into(), 64, 128);
        for x in 0..64 {
            let idx = w.index(x, 80);
            w.tiles[idx] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[idx].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        w.compute_chunks();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        let mut si = inputs();
        si.game_menu = true;
        si.camera = Vec2::new(512.0, 1300.0); // view bottom 1400 → bound 3400
        // A drop INSIDE the solid floor survives the menu arm — the C#
        // menu branch never probes collisions (steps to 1282, under 3400).
        pin_drop(&mut rain, 0, Vec2::new(500.0, 1268.0), Vec2::new(0.0, 14.0));
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = splash_ctx();
        let state = rain.rng.clone();
        rain.update_drops(&w, &si, Some((&mut pool, &ctx)));
        assert!(rain.drops[0].active, "no collision kill in menu mode");
        assert_eq!(rain.drops[0].pos, Vec2::new(500.0, 1282.0), ":102 moved it");
        assert_eq!(rain.rng, state, "the gate never rolls");
        assert_eq!(splash_count(&pool), 0);
        // Below the +2000 bound: kill-only, still no roll, no splash.
        pin_drop(&mut rain, 0, Vec2::new(500.0, 3390.0), Vec2::new(0.0, 14.0));
        rain.update_drops(&w, &si, Some((&mut pool, &ctx)));
        assert!(!rain.drops[0].active, "3404 > 3400");
        assert_eq!(rain.rng, state, "the menu kill rolls nothing");
        assert_eq!(splash_count(&pool), 0);
    }

    /// g67b witness (5c9398ea) — `NewRainForced` (`Rain.cs:138-167`): the
    /// budget is `maxRain` cut by `(1+q)/2` when q<0.9, ignoring
    /// cloudAlpha/snow/atmo. At q 0 the cap is 375; the 376th spawn refuses
    /// with the `maxRain` sentinel. The spawn takes the `:159-166` shape.
    #[test]
    fn w4_g67_new_rain_forced_budget_and_shape() {
        let mut rain = Rain::with_forced(7, None, false); // intensity 0 — forced ignores it
        let mut i = inputs();
        i.gfx_quality = 0.0; // (1+0)/2 = 0.5 < 0.9 → cap 750*0.5 = 375
        let pos = Vec2::new(500.0, 300.0);
        let vel = Vec2::new(2.0, 9.0);
        let mut rng = UnifiedRandom::new(7);
        let idx = rain.new_rain_forced(&i, pos, vel, &mut rng);
        assert_eq!(idx, 0);
        let d = rain.drops[0];
        assert_eq!(d.pos, pos);
        assert!((d.scale - 1.0).abs() <= 0.2 + 1e-6);
        assert_eq!(d.vel, vel * d.scale, "`:163` velocity * scale");
        assert_eq!(d.rot, d.vel.x.atan2(-d.vel.y), "`:164` rotation");
        // Fill to the cap, then the next refuses.
        let mut n = 1;
        while n < 375 {
            assert_eq!(rain.new_rain_forced(&i, pos, vel, &mut rng), n);
            n += 1;
        }
        assert_eq!(
            rain.new_rain_forced(&i, pos, vel, &mut rng),
            MAX_DROPS,
            "full → maxRain"
        );
        assert_eq!(rain.drop_count(), 375);
    }

    /// g67b witness (112d1b20) — `ClearRain` (`Rain.cs:22-28`) empties the
    /// field; `IsItRaining` (`Main.cs:2796`) follows `cloudAlpha`, NOT the
    /// event flag.
    #[test]
    fn w4_g67_clear_rain_and_is_it_raining_semantics() {
        let w = ground();
        let mut rain = Rain::with_forced(7, Some(1.0), false);
        let i = inputs();
        for _ in 0..60 {
            rain.update(&w, &i, 1.0 / 60.0, None);
        }
        assert!(rain.drop_count() > 0);
        rain.clear_rain();
        assert_eq!(rain.drop_count(), 0, "ClearRain deactivates every drop");
        // The event flag is off but the clouds still linger → IsItRaining true.
        rain.raining = false;
        rain.intensity = 0.5;
        assert!(!rain.is_raining(), "Main.raining is the event flag");
        assert!(rain.is_it_raining(), "cloudAlpha 0.5 > 0 → IsItRaining");
        rain.intensity = 0.0;
        assert!(!rain.is_it_raining(), "cloudAlpha 0 → not raining");
    }

    /// g67b witness (2c452eddb) — the `DrawDust` cull rect (`Main.cs:39881`
    /// / `:39896` / `:40087-40090`): the ±1000/±1050 slack box off
    /// `screenPosition`, the 4×4 strict-`<` intersection, and the else-arm
    /// DEACTIVATION (the old widening dropped the kill). Pure geometry —
    /// both draw loops (splashes + snow 76) apply exactly this test before
    /// drawing each family slot.
    #[test]
    fn w4_g67_drawdust_cull_rect_is_the_wide_box_with_an_else_kill() {
        // screenPosition (0,0), screen 1600×900 → rect (-1000,-1050,3600,3000).
        let rect = splash_cull_rect(Vec2::ZERO, Vec2::new(1600.0, 900.0));
        assert_eq!(rect, (-1000, -1050, 3600, 3000), ":39881's wide box");
        // Inside: a splash near the view centre.
        assert!(dust_in_cull_rect(Vec2::new(800.0, 450.0), rect));
        // The slack margins: just inside the left/top edges still draw.
        assert!(dust_in_cull_rect(Vec2::new(-999.0, -1049.0), rect));
        // Outside → the else arm kills. Past the right edge (x ≥ 2600).
        assert!(!dust_in_cull_rect(Vec2::new(2600.0, 450.0), rect));
        // Past the bottom edge (y ≥ 1950).
        assert!(!dust_in_cull_rect(Vec2::new(800.0, 1950.0), rect));
        // Far left (x + 4 ≤ -1000 → x ≤ -1004).
        assert!(!dust_in_cull_rect(Vec2::new(-1004.0, 450.0), rect));
        // The 4×4 box: a dust at x = -1003 still intersects (−1003+4 > −1000).
        assert!(dust_in_cull_rect(Vec2::new(-1003.0, 450.0), rect));
        // Non-zero screenPosition shifts the box (the camera-centred mapping).
        let shifted = splash_cull_rect(Vec2::new(5000.0, 3000.0), Vec2::new(1600.0, 900.0));
        assert_eq!(shifted, (4000, 1950, 3600, 3000));
        assert!(dust_in_cull_rect(Vec2::new(5000.0, 3000.0), shifted));
        assert!(
            !dust_in_cull_rect(Vec2::new(800.0, 450.0), shifted),
            "the old view is now outside"
        );
        // c21312: the unchecked `(int)` cast — NaN and out-of-range positions
        // become i32::MIN like the C# `cvttss2si`, so they never intersect.
        assert_eq!(cull_i32(f32::NAN), i32::MIN);
        assert_eq!(cull_i32(f32::INFINITY), i32::MIN);
        assert_eq!(cull_i32(2147483648.0), i32::MIN);
        assert!(!dust_in_cull_rect(Vec2::new(f32::NAN, 450.0), rect));
        assert!(!dust_in_cull_rect(Vec2::new(800.0, f32::INFINITY), rect));
        assert_eq!(
            splash_cull_rect(Vec2::new(4360.0, 2640.0), Vec2::new(1280.0, 720.0)),
            (3360, 1590, 3280, 2820)
        );
    }

    /// W4-g67 witness (folded `f8c4b659`, research/134 R5) — the skyblock
    /// snow-threshold arm (`Rain.cs:184` via `SceneMetrics.SnowTileThreshold`,
    /// `SceneMetrics.cs:154-163`): 300 snow tiles fully suppress the budget on
    /// a low-tiles skyblock world (ratio 1 → budget 0) but barely suppress on
    /// a normal world (300/1500 = 0.2 → budget 720 > the 26-attempt spawn).
    /// Adapted to the `RainInputs.skyblock_low_tiles` seam. WRITTEN NOT RUN.
    #[test]
    fn w4_g67_skyblock_low_tiles_lowers_the_snow_threshold() {
        let w = World::new("air".into(), 64, 64);
        let mut i = inputs();
        // The threshold getters the spawn reads.
        assert_eq!(tr_core::scene::snow_tile_threshold(false), 1500);
        assert_eq!(tr_core::scene::snow_tile_threshold(true), 300);
        // A skyblock world with 300+ snow tiles fully suppresses (ratio 1 →
        // budget 0): no drop spawns at all.
        let mut sky = Rain::with_forced(7, Some(1.0), false);
        i.skyblock_low_tiles = true;
        i.snow_tile_count = 300;
        for _ in 0..60 {
            sky.update(&w, &i, 1.0 / 60.0, None);
        }
        assert_eq!(sky.drop_count(), 0, "300 snow tiles fully suppress on skyblock");
        // The same 300 tiles on a normal world: ratio 0.2 → budget 720 > the
        // per-tick attempts, so drops still spawn.
        let mut normal = Rain::with_forced(7, Some(1.0), false);
        i.skyblock_low_tiles = false;
        for _ in 0..60 {
            normal.update(&w, &i, 1.0 / 60.0, None);
        }
        assert!(normal.drop_count() > 0, "300 tiles barely suppress on a normal world");
    }

    /// W4-g67d witness (final phase 3, `7aaf66f0`) — the DrawRain light-sample
    /// tile is `(int)(pos + 4f) >> 4` (`Main.cs:39862`), NOT the dust
    /// convention's bare `pos/16`: in the 12..15 px band of a cell the `+4`
    /// crosses into the NEXT tile. The d130 draw carried the semantics inline
    /// since `ea4863d9`; this pins the extracted helper both share.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_g67d_draw_rain_light_tile_is_pos_plus_four_shifted() {
        // Cell interior: pos 16*3+2 = 50 → (50+4)>>4 = 3 (same tile).
        assert_eq!(rain_light_tile(Vec2::new(50.0, 50.0)), (3, 3));
        // The 12..15 band: pos 16*3+12 = 60 → (60+4)>>4 = 4 (NEXT tile —
        // a bare pos/16 read tile 3 here, one tile early).
        assert_eq!(rain_light_tile(Vec2::new(60.0, 60.0)), (4, 4));
        // The exact edge: pos 63.9 → (int)67.9 = 67 >> 4 = 4.
        assert_eq!(rain_light_tile(Vec2::new(63.9, 63.9)), (4, 4));
        // Negative coords truncate toward zero then arithmetic-shift:
        // pos -1 → (int)3 = 3 >> 4 = 0; pos -5 → (int)(-1) = -1 >> 4 = -1.
        assert_eq!(rain_light_tile(Vec2::new(-1.0, -1.0)), (0, 0));
        assert_eq!(rain_light_tile(Vec2::new(-5.0, -5.0)), (-1, -1));
    }
}
