//! Weather (plan stage A4): the rain field's per-frame update. M1.4-BG-22
//! adds the shared 60 Hz world tick ([`update_world_tick`]) — the dayRate
//! cluster vanilla runs inside one `Main.Update`, on one `FixedStepper`
//! (`App.world_tick_step`).
//!
//! M5-SEED-2 seam — `rainsForAYear` (`SecretSeed.DoRainsForAYear`,
//! `WorldGen.cs:1865-1881`, called from `WorldGen.Reset` `:11259-11262`) is
//! wired through the `World`: `worldgen::reset_genvars` returns
//! `RainsForAYear` (raining, rainTime 1892160000, numClouds 200, ChangeRain's
//! maxRaining/cloudAlpha, and the `±0.8` wind target under moreLightning) and
//! the pipeline stamps `World.raining`/`rain_time`/`max_raining`/`cloud_alpha`/
//! `num_clouds`/`wind_speed_target`; the app install restores `Rain`
//! (`restore_saved` + a `cloudAlpha` 0.9 override), the cloud deck
//! (`World.num_clouds`) and the wind target (`World.wind_speed_target`).

use glam::Vec2;

use crate::app::App;
use tr_core::{UnifiedRandom, TILE_PX};

/// `Main.gameMenu`: a front-end menu is open. The in-game chest/sign/debug
/// keyboard overlay is `Main.InGameUI` and never sets `Main.gameMenu`
/// (`IngameFancyUI` only reads it), matching `app/frame.rs`'s `autosave_tick`
/// predicate. A05-0085.
fn weather_game_menu(app: &App) -> bool {
    let in_world_keyboard = matches!(
        app.front.as_ref(),
        Some(crate::app::flow::FrontScreen::Keyboard(s))
            if matches!(
                s.tail,
                crate::app::flow::KeyboardTail::ChestRename
                    | crate::app::flow::KeyboardTail::SignEdit
                    | crate::app::flow::KeyboardTail::DebugCommandSearch
                    | crate::app::flow::KeyboardTail::DebugLoadoutSearch
            )
    );
    app.menu.is_some() || (app.front.is_some() && !in_world_keyboard)
}

/// `Main.atmo` for the rain/thunder inputs: the
/// `UpdateAtmosphereTransparencyToSkyColor` formula (`Main.cs:64901-64913`)
/// plus the `if (gameMenu || netMode == 2) atmo = 1f` override
/// (`Main.cs:64914-64917`). `netMode == 2` is the port's `NetRole::Host`
/// role; `gameMenu` is [`weather_game_menu`] (in-world keyboards excluded).
fn weather_atmo(app: &App) -> f32 {
    let game_menu = weather_game_menu(app);
    let is_host = matches!(app.net, crate::app::NetRole::Host(_));
    if game_menu || is_host {
        1.0
    } else {
        // A07-0223: the shared formula (`tr_core::sky::atmosphere_transparency`)
        // — the local regrouped copy is gone.
        tr_core::sky::atmosphere_transparency(
            app.camera.y,
            app.world.world_surface,
            app.world.width,
        )
    }
}

/// Rain runs on its own 60 Hz accumulator; drops are simulated at the original
/// per-tick velocity regardless of frame rate. The visual ramps scale by
/// `max(1, day_rate)` (`Main.cs:6482-6509`).
pub(crate) fn update_rain(app: &mut App, dt: f32, screen: Vec2) {
    let day_rate = weather_day_rate(app);
    let is_host = matches!(app.net, crate::app::NetRole::Host(_));
    // `Rain.cs`'s per-call Main statics, gathered once per frame (the vanilla
    // reads them live inside MakeRain/NewRain/Update — constant per frame).
    let inputs = crate::rain::RainInputs {
        camera: app.camera,
        screen,
        zoom: app.zoom,
        day_rate,
        // `Rain.cs:56/93`: the LIVE `Main.windSpeedCurrent` (the frozen
        // seed-time snapshot + sine term retired, W4-d130).
        wind_speed_current: app.wind.speed_current,
        player_velocity: app
            .player
            .as_ref()
            .map_or(Vec2::ZERO, |p| Vec2::new(p.vx, p.vy)),
        shimmer_alpha: app.scene_state.shimmer_alpha,
        atmo: weather_atmo(app),
        snow_tile_count: app.scene_metrics.snow_tile_count,
        // The skyblock low-tiles flag (`WorldGen.Skyblock.lowTiles` — the
        // `SnowTileThreshold` arm, g67 `f8c4b659` fold).
        skyblock_low_tiles: app.world.skyblock_low_tiles,
        zone_rain: app.scene_metrics.zone_rain,
        // `Main.waterStyle` (`Main.cs:57475`) — the frame-type selector.
        // `Main.waterStyle` (`Main.cs:57475`) - the frame-type selector; the
        // fountain head arm included (`Main.cs:57390-57393`, the g73 KEEP).
        water_style: app.water_style() as u32,
        // `NPC.AnyDanger(quickBossNPCCheck: true)` (`NPC.cs:81218-81263`):
        // the countdown/invasion/moon/DD2 flags plus the boss/danger scan
        // (`NPC.ActiveBoss || DangerThatPreventsOtherDangers`) via the shared
        // `world_sim::npcs::any_danger` helper.
        any_danger: crate::world_sim::npcs::any_danger(app),
        gfx_quality: app.gfx_quality.quality,
        remix_world: app.wind.remix_world,
        // `Main.gameMenu` (g67b fold): `menu || front`, minus the in-world
        // keyboard overlay (`Main.InGameUI`, not a menu). A05-0085.
        game_menu: weather_game_menu(app),
        // `Main.netMode == 2` (`Rain.cs:32` host early-out in `MakeRain`).
        is_host_netmode2: is_host,
    };
    // g67's splash drain (transplanted, docs/research/83 §3): the collision
    // splashes drain into the shared `DustPool` (the d50 contract) —
    // `Rain.Update`'s `Dust.NewDust` (`Rain.cs:122`) rides Rain's own stream
    // inside `new_dust`, the ctx is the whole-App spawn snapshot (`Main`
    // statics, `Dust.cs:77-98`).
    let ctx = app.spawn_ctx();
    // `FocusHelper.AllowRain` (`FocusHelper.cs:57` = `GameplayActive` =
    // `IsSelectedApplication && !Main.gamePaused`): the `Rain.MakeRain` spawn
    // gate (`Main.cs:17495`) and the per-drop `Update` inside `DrawRain`
    // (`Main.cs:39868-39871`). The pause half is already implied by the weather
    // cluster's `!paused` gate; the focus half is the missing conjunct
    // (a17-rain-02-4). The setter keeps the two C# read sites in one snapshot.
    app.rain
        .set_allow_rain(app.window_focused && !app.game_paused);
    // The drop-spawn / impact-gate / splash `Dust.NewDust` rolls draw the bare
    // `Main.rand` stream (`Rain.cs:56-57,123,162-165,207-210`): `app.rngs.global()`.
    app.rain.update_with_rng(
        &app.world,
        &inputs,
        dt,
        Some((&mut app.dust, &ctx)),
        app.rngs.global(),
    );
}

/// The cross-system inputs of the vanilla lightning chain
/// (`Main.UpdateWeather`, `Main.cs:60373-60468`): the vanilla reads them
/// from Main statics; the port gathers them from `App` once per frame (the
/// same values `update_rain` used to feed `Rain::update` directly).
fn thunder_inputs(app: &App) -> crate::rain::ThunderInputs {
    crate::rain::ThunderInputs {
        storming: app.wind.storming,
        wind_target: app.wind.speed_target,
        max_raining: app.rain.max_raining(),
        atmo: weather_atmo(app),
        above_rock_layer: (app.scene_metrics.tile_center.1 as f64) < app.world.rock_layer,
        graveyard_intensity: app.scene_state.graveyard_visual_intensity,
        shimmer_alpha: app.scene_state.shimmer_alpha,
        // `Main.thunderSkipSound` (`Main.cs:2695`, set at `:60361`): only the unported
        // `ParticleOrchestrator.cs:1043` sets it true, so the port pins it.
        thunder_skip_sound: false,
        // `FocusHelper.UpdateBackgroundThunder` (`FocusHelper.cs:73-83`):
        // `IsSelectedApplication || Main.SettingPlayWhenUnfocused` — the
        // strike's cue gate (`Main.cs:60375/60393`, a17-rain-02-2).
        update_background_thunder: app.window_focused || app.settings.play_when_unfocused,
        // The thunder strike's position inputs (`Main.cs:60381-60391`):
        // the scene centre and `Main.worldSurface * 16`.
        scene_center: [
            app.scene_metrics.center[0],
            app.scene_metrics.center[1],
        ],
        world_surface_px: app.world.world_surface as f32 * TILE_PX,
        // E3-9: `Main.cs:60344` gates the whole `NewLightning` body on
        // `Main.FlashyEffectsWorld` (the "Thunder Effects" setting), and
        // `:60416` appends `!Main.remixWorld` to the outer else-if.
        flashy_effects_world: app.settings.flashy_effects_world,
        remix_world: app.wind.remix_world,
    }
}

/// The shared 60 Hz world tick (M1.4-BG-22): one `FixedStepper` on `App`
/// (`world_tick_step`, 60 Hz, cap 8) drives, in the exact C# per-tick order,
/// the dayRate cluster vanilla runs inside one `Main.Update`:
///
/// ```text
/// for (int i = 0; i < Main.dayRate; i++) { UpdateWeather(gameTime, i); }
/// ```                                                    // Main.cs:17503-17506
///
/// 1. the thunder arm — `UpdateWeather`'s `currentDayRateIteration == 0`
///    branch (`Main.cs:60373-60468`) — runs ONCE per tick, never per
///    iteration, and only when `dayRate > 0`: the loop is its sole entry, so
///    a frozen `Main.dayRate` skips the delay/flash/`NewLightning` chain
///    wholesale (`a17-rain-02-1`);
/// 2. the wind part (`Main.cs:60470-60591`) runs once per iteration, i.e.
///    `world.day_rate()` times per tick, fed the real `Main.maxRaining`
///    (`:60472` `windSpeedTarget * (1 + 5/9 * maxRaining)`);
/// 3. `Rain::update_time` (`Main.cs:66669-66787`) — `Main.UpdateTime`'s rain
///    section: the `ladyBugRainBoost` drain, the `rainTime` drain + the
///    strength-change roll while raining, the ×5.75/×4.25/ladybug start rolls
///    when not, and `StartRain`/`ChangeRain`/`StopRain`;
/// 4. `Sandstorm.UpdateTime` follows as `Sandstorm.UpdateTime();`
///    (`Main.cs:66803`), reading `Main.dayRate` internally
///    (`Sandstorm.cs:42/45/62`); the port passes it explicitly as
///    `update_time`'s first parameter. While the TR_SANDSTORM pin holds
///    (`scene_state.forced_severity`) the state machine stays frozen — the
///    same gate `scene_scan` used before the call moved here.
///
/// Headless sessions (no gpu/renderer) tick too: the old draw-block wind tick
/// never ran there, the accumulator does. `frame()` calls this once per frame
/// with the raw dt, before `update_rain`.
/// `Main.cs:66961-66962`: the crossing predicate `num4 < boundary && Main.time >=
/// boundary`, where `num4` is the pre-add value and `Main.time` the post-add
/// one.
#[inline]
fn crossed_boundary(pre_add: f64, post_add: f64, boundary: f64) -> bool {
    pre_add < boundary && post_add >= boundary
}

/// `UpdateWeather`'s early return (`Main.cs:60490-60493`), negated:
/// `!(netMode == 1 || (netMode != 2 && gameMenu))`. Also the combined
/// `updateCloudLayer` gate — the call site's `if (netMode != 1)` (`:17499`)
/// and the body's `if (netMode == 1 || (netMode == 0 && gameMenu)) return;`
/// (`:13445-13448`). Host is `netMode == 2`, client `netMode == 1`, `Off`
/// single-player `netMode == 0`.
#[inline]
fn weather_after_early_return(is_client: bool, is_host: bool, game_menu: bool) -> bool {
    !is_client && (is_host || !game_menu)
}

/// `Main.cs:60373`: the thunder chain runs inside `UpdateWeather`'s
/// `if (netMode != 2 && currentDayRateIteration == 0)` arm. The `netMode == 2`
/// guard belongs only to the C# dedicated server process, which the port does
/// not run: `NetRole::Host` folds Host & Play's netMode-1 client
/// (`Main.cs:53415` `Netplay.StartTcpClient`, `Netplay.cs:707`) with the
/// server, so the host's local player runs the delay/flash/`NewLightning`
/// chain like SP/Client (A09-0213 / A09-0008). The `for (i < dayRate)` loop
/// entry (`:17503-17506`) skips it at `dayRate == 0`.
#[inline]
fn thunder_chain_runs(day_rate: i32) -> bool {
    day_rate > 0
}

/// `Star.Fall`'s gate (`Star.cs:162`):
/// `if (!WorldGen.SecretSeed.anySecretSeedIsActive || Main.starGame)`.
/// `any_secret_seed` is the micro-seed counter (`MicroSeedFlags::bits != 0`);
/// `star_game` is the Everything seed's `Main.starGame` (`WorldGen.cs:11238-11241`).
#[inline]
fn star_fall_allowed(any_secret_seed: bool, star_game: bool) -> bool {
    !any_secret_seed || star_game
}

/// `LanternNight.UpdateTime`'s sky edge (`LanternNight.cs:133-150`): on the
/// edge a non-host (`netMode != 2`) activates/deactivates the local
/// `LanternSky` (`Some(up)`); a host sends `NetMessage.SendData(7)` instead
/// (counted by the caller) and leaves its sky alone (`None`).
#[inline]
fn lantern_sky_edge(is_host: bool, edge: Option<bool>) -> Option<bool> {
    if is_host {
        None
    } else {
        edge
    }
}

/// The `Main.time` value the clock will hold after `time_phase` runs this
/// frame: `Main.time += dayRate` (`Main.cs:66797-66799`, `Main.UpdateTime`).
/// The weather tick runs before that add (E3-1), so the
/// post-add comparisons the C# makes inside `Main.UpdateTime` need this
/// predicted value. A pinned/frozen clock does not advance.
pub(crate) fn post_tick_time(app: &App, dt: f32) -> f64 {
    if crate::env::day_pinned() {
        return app.world.time;
    }
    // `Main.cs:6484-6488`: `UpdateTimeRate` returns `dayRate = 60` for a dial
    // fast-forward BEFORE it reads the ModifyTimeRate slider, and the real add
    // (`frame/world.rs`, `clock::advance_time_with_events`) applies the same
    // rule — so a fast-forward must neutralise the slider here too or the
    // predicted post-add clock and the actual one disagree by `time_rate`
    // (`a20-s09-1`).
    let rate = if app.world.is_fast_forwarding() {
        1.0
    } else {
        app.creative_powers.time_rate()
    };
    if rate <= 0.0 {
        return app.world.time;
    }
    // A05-0084 / `Main.cs:66798-66799`: `time += dayRate` adds ONE integer
    // `dayRate` per tick. The caller folds the creative `time_rate` into the
    // tick (`frame/world.rs` passes `s * rate`; `clock::post_add_time`), so the
    // base 60/5/1 rate is the add — `World::day_rate()` already carries the
    // Journey slider (`weather_day_rate` stamps it) and would square it.
    // `Main.cs:66798-66799`: one integer `dayRate` per whole 60 Hz tick, the
    // same tick quantization `clock::post_add_time` applies to the real add.
    let ticks = (dt as f64 * 60.0).round();
    app.world.time + ticks * rate as f64 * app.world.base_day_rate() as f64
}

/// The effective `Main.dayRate` the weather / `UpdateTime` halves read:
/// `World::base_day_rate`'s fast-forward-60 / all-asleep-5 / fallback-1 base
/// folded with the Journey creative powers exactly as `Main.UpdateTimeRate`
/// (`Main.cs:6482-6509`). `World::base_day_rate` deliberately keeps the
/// creative branches on `creative_powers`, and `update_world_weather` stamps
/// this folded value onto `World::main_day_rate` each tick so every raw
/// `World::day_rate()` consumer sees it too; otherwise the per-iteration
/// counts, the slime/rain clocks and the
/// `27000/dayRate` / `450000/dayRate` roll denominators ignore Journey's
/// `ModifyTimeRate` slider and keep ticking while `FreezeTime` holds
/// `Main.dayRate == 0` (`Main.cs:6490-6502`). The dial fast-forward wins first
/// (60, before the powers); otherwise the creative slider × the all-asleep
/// factor, 0 under `FreezeTime`.
pub(crate) fn weather_day_rate(app: &App) -> i32 {
    let base = app.world.base_day_rate();
    // `Main.cs:6484-6488`: the dial fast-forward wins before the powers —
    // 60 regardless of the slider or FreezeTime.
    if app.world.is_fast_forwarding() {
        return base;
    }
    // `:6490-6502`: FreezeTime forces 0; otherwise `targetTimeRate` (the
    // slider, folded into `time_rate`) times the ×5 all-asleep factor that
    // `day_rate` already carries as its 5-vs-1 asymmetry.
    let rate = app.creative_powers.time_rate();
    if rate <= 0.0 {
        return 0;
    }
    (rate * base as f32) as i32
}

pub(crate) fn update_world_tick(app: &mut App, dt: f32) {
    // Test-compat combined driver (the weather + UpdateTime halves in one
    // call). Production calls the two halves at their own phase slots:
    // `update_world_weather` pre-gate in `weather_cluster`, `update_world_time`
    // inside the step-gated `time_phase` (F-06).
    update_world_weather(app, dt);
    if dt > 0.0 {
        update_world_time(app, dt);
    }
}

/// The pre-gate weather half of `update_world_tick`: `Rain.MakeRain`
/// (`Main.cs:17497`), `updateCloudLayer` (`:17501`), the `UpdateWeather`
/// dayRate walk (`:17503-17506`), `Star.UpdateStars` (`:17528`)
/// and `Cloud.UpdateClouds` (`:17529`). Runs BEFORE the entity step
/// (F-06a); the `Main.UpdateTime` half lives in [`update_world_time`].
pub(crate) fn update_world_weather(app: &mut App, dt: f32) {
    let weather = thunder_inputs(app);
    let any_player_120 = app.player.as_ref().is_some_and(|p| p.max_hp >= 120)
        || app.remote_players.values().any(|p| p.max_hp >= 120);
    app.wind.any_player_120_life = any_player_120;
    app.wind.frozen = app.creative_powers.freeze_wind();
    app.wind.lanterns_up = crate::world_events::lanterns_up(&app.world_events);
    // The combined `Main.dayRate` (`Main.cs:6482-6509`): fast-forward 60,
    // FreezeTime 0, else the slider × the asleep factor. `World::day_rate`
    // omits the creative branches, so read the folded value once per tick.
    let day_rate = weather_day_rate(app);
    let is_client = app.is_client();
    let is_host = matches!(app.net, crate::app::NetRole::Host(_));
    let game_menu = weather_game_menu(app);
    // A07-0045 / `Cloud.cs:352-392`: the drunk-menu cloud override keys on
    // the generation-only `WorldGen` statics, owned by the loading screen's
    // generation job — empty outside `FrontScreen::WorldLoad`.
    let gen_flags = crate::app::generation_seed_flags(
        app.front.as_ref(),
        app.world_gen_job.as_ref().map(|j| j.seed_flags),
    );
    // Stamp the folded `Main.dayRate` (`Main.cs:6482-6509`) on the World so
    // every raw `World::day_rate()` reader (NPC/item despawn, DD2 star
    // spawner, invasion march, draw/cloud ramps) sees the C# value: the
    // `gameMenu` arm pins 1 (`:6504-6508`) unless a dial fast-forward returned
    // 60 first (`:6484-6488`).
    let main_day_rate = if game_menu && !app.world.is_fast_forwarding() {
        1
    } else {
        day_rate
    };
    app.world.main_day_rate = Some(main_day_rate);
    // `Main.netMode` (`0` single-player, `1` client, `2` host/server).
    let net_mode = if is_host { 2 } else if is_client { 1 } else { 0 };
    // `UpdateWeather`'s early return (`Main.cs:60490-60493`):
    // `if (netMode == 1 || (netMode != 2 && gameMenu)) return;` — the
    // `windSpeedCurrent` drift (`:60470-60489`) runs first for every role;
    // then a client, or a non-host in the menu, skips the wind target walk
    // (`:60494-60591`) and the cloud-count tail (`:60592-60672`). The same
    // role/menu test gates the `updateCloudLayer` call-site (`:17499-17502`)
    // together with its own head (`:13445-13448`).
    let weather_tail_ok = weather_after_early_return(is_client, is_host, game_menu);
    let App {
        world_tick_step,
        world,
        rain,
        wind,
        ..
    } = app;
    let mut weather_repushes = 0u32;
    world_tick_step.tick(dt, |_| {
        rain.set_freeze_rain(app.creative_powers.freeze_rain());
        // (1b) `Main.cs:17501`: `updateCloudLayer` — the overcast state machine
        // runs ONCE per tick, BEFORE the dayRate loop / `UpdateWeather`, on the
        // bare `Main.rand` stream (outside every SwapRandom block). W4-g69.
        // `Main.cs:17499-17502`: the call is `if (netMode != 1)`; the body
        // repeats the gate (`:13445-13448`: `netMode == 1 || (netMode == 0 &&
        // gameMenu)`) — together `weather_tail_ok`. The real `netMode` is
        // passed so the host's three `NetMessage.SendData(7)` re-pushes
        // (`:13465-13468`/`:13487-13498`) are counted.
        if weather_tail_ok {
            weather_repushes += app.cloud_field.update_cloud_layer_with_net_mode(
                app.rngs.global(),
                rain.raw_alpha(),
                day_rate,
                rain.is_raining(),
                wind.storming,
                net_mode,
                game_menu,
            );
        }
        // W4-c39: `Main.cs:60496-60499` — the lantern night freezes the
        // wind walk on its own flag (the drift towards the target still
        // runs inside `update_rain`). The C# reads `LanternsUp` live per
        // iteration; the port snapshots it once per tick (the flag only
        // flips at the boundaries/UpdateTime, never mid-loop).
        let lanterns_up = crate::world_events::lanterns_up(&app.world_events);
        // (2) `Main.cs:17503-17506` + `:60470-60591`: the `UpdateWeather`
        // dayRate walk — the wind walk runs once per dayRate iteration, with
        // the real `Main.maxRaining` (`:60472`). The lantern-night gate
        // (`Main.cs:60496-60499`) rides INSIDE `update_rain` after its
        // unconditional drift, exactly as the C#; do not guard the call here
        // or `windSpeedCurrent` stops easing towards the target.
        let max_raining = rain.max_raining();
        for iteration in 0..day_rate {
            // (1) `Main.cs:60373`: `currentDayRateIteration == 0` — the
            // thunder chain is the FIRST arm of `UpdateWeather`, AFTER
            // `updateCloudLayer` (`Main.cs:17499-17506`), drawing on the same
            // bare `Main.rand` stream (`app.rngs.global()`).
            // M6-AUDIO-1: the strike returns its cue and position
            // (`Main.cs:60381-60396`), played here against the current listener.
            // S1-E-25: the case-43 re-roll loop reads the engine's live thunder
            // instances (`LegacySoundPlayer.cs:456-464`), and the pick replaces
            // the slot's instance (`:466-476`'s Stop() + CreateInstance).
            // a17-rain-02-1: the C# reaches `UpdateWeather` ONLY through
            // `for (int i = 0; i < dayRate; i++) UpdateWeather(gameTime, i);`
            // (`Main.cs:17503-17506`), so a frozen `Main.dayRate`
            // (`UpdateTimeRate`, `Main.cs:6498-6502`) never runs the
            // `currentDayRateIteration == 0` arm at all — the delay countdown,
            // the flash rise/decay and `NewLightning` all freeze. `day_rate > 0`
            // is the loop's own entry condition.
            // `Main.cs:60373`: `if (netMode != 2 && currentDayRateIteration == 0)`
            // — only the C# dedicated server process (`netMode == 2`) skips the
            // delay/flash/NewLightning chain; Host & Play's netMode-1 client
            // runs it (A09-0213), as do SP and Client (the wind drift and walk
            // below still run for every role).
            if iteration == 0 && thunder_chain_runs(day_rate) {
                if let Some(strike) = rain.thunder_step_gated(
                    weather,
                    &|slot| app.audio.thunder_playing(slot),
                    // B8 — `LegacySoundPlayer.PlaySound`'s audibility prologue
                    // (`:369-436`): a muted or out-of-range case-43 play draws no
                    // slot/pitch (`sound::play_sound` is the same math).
                    &|x, y| {
                        let listener = crate::sound::Listener {
                            camera_center: (app.camera.x, app.camera.y),
                            sound_volume: app.settings.sound_volume,
                            ambient_volume: app.settings.ambient_volume,
                            // `FocusHelper.cs:109`: `QuietAmbientSounds => !IsSelectedApplication`.
                            quiet_ambient_sounds: !app.window_focused,
                            game_menu,
                            generating_or_loading: false,
                            // A09-0008/A09-0213 / `LegacySoundPlayer.cs:386-389`:
                            // the Host & Play player is the netMode-1 client
                            // (`Main.cs:53415`, `Netplay.cs:707`), never the
                            // netMode-2 dedicated server, so the strike is not
                            // `server`-gated.
                            server: false,
                        };
                        crate::sound::play_sound(43, x, y, listener, 1.0).is_some()
                    },
                    app.rngs.global(),
                ) {
                    app.audio
                        .play_thunder(strike.slot, strike.cue, strike.x, strike.y, strike.pitch);
                }
            }
            if weather_tail_ok {
                wind.update_rain(max_raining);
            } else {
                // `Main.cs:60470-60493`: the `windSpeedCurrent` drift runs
                // for every role before the client/menu early return; the
                // target walk below it does not. `Wind::frozen` is the port's
                // drift-only seam (`tr-core/src/wind.rs:243`).
                let frozen = wind.frozen;
                wind.frozen = true;
                wind.update_rain(max_raining);
                wind.frozen = frozen;
            }
            // (2b) `UpdateWeather`'s cloud-count tail (`Main.cs:60592-60676`)
            // rides the same per-iteration walk, right after the wind part —
            // behind the `:60490` early return, and the lantern-night `return`
            // (`Main.cs:60496-60499`) aborts the whole call before it, so skip
            // the tail whenever the lanterns are up and the wind is not
            // creative-frozen (`Wind::update_rain`'s two early-outs, in C#
            // order). W4-c1330. The host's two `NetMessage.SendData(7)`
            // re-pushes (`:60642-60645`/`:60673-60676`) are counted.
            if weather_tail_ok && (wind.frozen || !lanterns_up) {
                weather_repushes += app.cloud_field.update_num_clouds_with_net_mode(
                    app.rngs.global(),
                    rain.raw_alpha(),
                    rain.cloud_bg(),
                    net_mode,
                );
            }
        }
        // (2c) `Main.cs:17526-17530`: the above-surface branch runs
        // `Star.UpdateStars` FIRST, then `Cloud.UpdateClouds` — the
        // `:17528-17529` order. Both are gated on the view being above the
        // surface line (`Main.screenPosition.Y < worldSurface * 16 + 16`);
        // `screenPosition.Y` is the UNSCALED view top (`camera.y - sh * 0.5`,
        // the port's own convention below — no `/zoom`). Star's pinned twinkle
        // stream, Cloud's private `Cloud.rand`. The screen size reads the gpu
        // config directly (the closure holds disjoint field borrows). The
        // whole branch sits under `if (netMode != 2)` (`Main.cs:17524-17550`):
        // a host skips it, a client runs it.
        let (sw, sh) = app
            .gpu
            .as_ref()
            .map_or((1280.0, 720.0), |g| (g.config.width as f32, g.config.height as f32));
        if !is_host {
            let view_top = app.camera.y - sh * 0.5;
            if view_top < world.world_surface as f32 * TILE_PX + 16.0 {
                // `Star.UpdateStars()` (`Main.cs:17528`): the live pool's
                // twinkle/rotation/fadeIn/falling walk + the noon respawn scan.
                app.stars.update_stars(
                    world.day_time,
                    world.time,
                    day_rate,
                    // A07-0105: `Main.starGame` is generation-only.
                    gen_flags.contains(tr_core::seeds::SeedFlags::ZENITH),
                );
                // `Cloud.UpdateClouds()` (`Main.cs:17529`): once per tick on the
                // pool's own private stream.
                let mut env = crate::cloud::CloudEnv::gather(
                    world,
                    Vec2::new(sw, sh),
                    wind.speed_current,
                    app.player.as_ref().map(|p| p.vx).unwrap_or(0.0),
                    game_menu,
                    day_rate,
                    rain.raw_alpha(),
                    app.bg_alpha_front[4],
                )
                // A07-0045.
                .with_gen_flags(gen_flags);
                env.net_mode = net_mode;
                app.cloud_field.update_clouds(&env, &app.lookups);
            } else if app.scene_state.shimmer_alpha > 0.0 {
                // `Main.cs:17531-17549`: below the surface line the shimmer
                // still runs `Star.UpdateStars()` plus the falling-star scan —
                // one `Next(numStars)` index, a 1-in-90 `Main.rand` roll, the
                // target's `Fall()` (two draws, gated on
                // `!anySecretSeedIsActive || Main.starGame`), then a respawn of
                // every hidden slot.
                app.stars.update_stars(
                    world.day_time,
                    world.time,
                    day_rate,
                    // A07-0105: `Main.starGame` is generation-only.
                    gen_flags.contains(tr_core::seeds::SeedFlags::ZENITH),
                );
                let star_rng = app.rngs.global();
                let num = star_rng.next_max(app.stars.stars.len() as i32) as usize;
                if star_rng.next_max(90) == 0 {
                    // `Star.Fall` gates on `if (!WorldGen.SecretSeed.anySecretSeedIsActive
                    // || Main.starGame)` (`Star.cs:162`): the secret counter only
                    // increments for the 37 registered MICRO seeds
                    // (`WorldGen.cs:419/514`) — the classic `SeedFlags` registry
                    // is separate (`a17-star-01-2`) — and `Main.starGame` is set
                    // by the Everything seed only while generation runs
                    // (`WorldGen.cs:11238-11241`, cleared by `DrawSunAndMoon`
                    // `Main.cs:64615`, A07-0105): the running job's ZENITH bit.
                    let any_seed = world.micro_seeds.bits() != 0;
                    let star_game =
                        gen_flags.contains(tr_core::seeds::SeedFlags::ZENITH);
                    let live = app
                        .stars
                        .stars
                        .get(num)
                        .is_some_and(|s| !s.hidden && !s.falling);
                    if live && star_fall_allowed(any_seed, star_game) {
                        // `Star.Fall()` (`Star.cs:160-169`).
                        let s = &mut app.stars.stars[num];
                        s.fall_time = 0;
                        s.falling = true;
                        s.fall_speed_y = star_rng.next_range(700, 1001) as f32 * 0.01;
                        s.fall_speed_x = star_rng.next_range(-400, 401) as f32 * 0.01;
                    }
                    for j in 0..app.stars.stars.len() {
                        if app.stars.stars[j].hidden {
                            app.stars.spawn_stars(Some(j));
                        }
                    }
                }
            }
        }
    });
    world_tick_step.cap_backlog();
    // Host `NetMessage.SendData(7)` re-pushes raised by the tick's cloud
    // transitions (`updateCloudLayer` `:13465-13468`/`:13487-13498`, the
    // `UpdateWeather` cloud tail `:60642-60645`/`:60673-60676`), emitted
    // after the field borrows end (`App::net_world_repush` is host-only).
    for _ in 0..weather_repushes {
        app.net_world_repush();
    }
}

/// The `Main.UpdateTime` half of `update_world_tick` (F-06b/F-07): the
/// slime clock, `Rain::update_time`, the event walks, the slime roll, the
/// travel/homeless scheduling and the boundary rolls. Runs once per
/// step-gated `time_phase`, AFTER the entity half, matching
/// `Main.UpdateWorld_Time` (`Main.cs:18083` -> `Main.UpdateTime`).
pub(crate) fn update_world_time(app: &mut App, dt: f32) {
    // `Main.cs:66661-66668`: the first statements of `Main.UpdateTime` — a
    // lantern night clears the overcast and caps the cloud deck at 30. Runs
    // after the pre-gate weather + Star/Cloud block (`Main.cs:17503-17550`),
    // for every role (`:66661` sits outside the `:66682` net/menu gate).
    if crate::world_events::lanterns_up(&app.world_events) {
        app.cloud_field.cloud_bg_active = 0.0;
        if app.cloud_field.num_clouds > 30 {
            app.cloud_field.num_clouds = 30;
        }
    }
    // E3-1 remainder: the post-add clock (`Main.cs:66798-66799`) for every
    // post-add gate below (travelling merchant / homeless bounds/crossings).
    let post = post_tick_time(app, dt);
    // `Main.cs:66734-66741`: every active slot with `statLifeMax >= 120`
    // counts — the local slot plus the connected peers' synced `max_hp`.
    let any_player_120 = app.player.as_ref().is_some_and(|p| p.max_hp >= 120)
        || app.remote_players.values().any(|p| p.max_hp >= 120);
    let night_pre = app.world.time < 16200.0;
    let mut night_raining = false;
    let mut max_raining_changed = false;
    let mut homeless_events = 0u32;
    let mut homeless_arrivals: Vec<crate::npc::NpcKind> = Vec::new();
    let not_client = !app.is_client();
    let is_host = matches!(app.net, crate::app::NetRole::Host(_));
    let party_server = match &app.net {
        crate::app::NetRole::Host(server) => Some(server),
        _ => None,
    };
    let (scr_w, scr_h) = app.screen_size();
    // A05-0088 / `Main.UpdateTime` (`Main.cs:66658-66799`): the slime / rain
    // block (`:66682-66788`) reads the `Main.dayRate` field set by the
    // PREVIOUS tick's `UpdateTimeRate` — the fresh recompute happens only at
    // `:66797`, AFTER the block. `update_world_weather` stamps that cached
    // value onto `World::main_day_rate` before `players_phase`; capture it
    // here (a bare World / direct test call falls back to `World::day_rate`).
    let prev_day_rate = app.world.day_rate();
    // The fresh `Main.UpdateTimeRate` (`Main.cs:6482-6509`, `:66797`): the
    // rate for the event walks / `Sandstorm.UpdateTime` / DD2 / mystic /
    // travel / homeless / Deerclops below (0 under FreezeTime). Stamped onto
    // `World::main_day_rate` at its `:66797` slot below.
    let day_rate = weather_day_rate(app);
    // `Main.cs:66669-66672`: the `ladyBugRainBoost` head drain runs for every
    // role, ahead of the `:66682` net/menu gate (`a20-s09-2`) and ahead of
    // `UpdateTimeRate` (`:66797`), so it reads the previous tick's rate.
    app.rain.drain_lady_bug_boost(prev_day_rate);
    // `Main.cs:66673-66681`: the moon-event exclusivity clears (also
    // unconditional, before the net/menu gate).
    if app.world.pumpkin_moon {
        app.world.blood_moon = false;
        app.world.snow_moon = false;
    }
    if app.world.snow_moon {
        app.world.blood_moon = false;
    }
    // `App::world_difficulty()` (`Main.Difficulty`, `Main.cs:2901-2923`): the
    // travel-shop expert gate (`Chest.cs:1295-1298`) reads the live difficulty
    // including the Journey override, so capture it before the field borrows.
    let travel_difficulty = app.world_difficulty();
    // `NetMessage.SendData(7)` re-pushes raised inside the tick (slime-rain
    // start/stop, the maxRaining change, the party farewell, the LanternNight
    // edge) — emitted after the destructured field borrows end.
    let mut world_repushes = 0u32;
    // The `CultistRitual` recheck window's `NPC.AnyDanger()` arm
    // (`NPC.cs:81218-81263`): the full boss/danger scan (`npc.boss ||
    // DangerThatPreventsOtherDangers`). Read before the destructured field
    // borrows below (`any_danger` takes `&App`).
    let any_danger = crate::world_sim::npcs::any_danger(app);
    let mut pending_travel_latch_remap: Option<(Option<u32>, Option<u32>, Option<u32>)> = None;
    let mut pending_homeless_latch_remap: Option<(Option<u32>, Option<u32>, Option<u32>)> = None;
    {
        let App {
            world,
            rain,
            wind,
            sandstorm,
            scene_state,
            ..
        } = app;
        // W4-f39 (folded, final phase): `Main.cs:66682`'s outer gate -
        // `(isThereAWorldSurface || remixWorld)` (`isThereAWorldSurface` =
        // `worldSurface > 50.0`, `Main.cs:2998`) wraps the WHOLE slime-clock
        // + rain + slime-roll block (`:66683-66788`). `Rain::update_time`
        // carries its own copy of the gate; the slime clock and the morning
        // roll ride this one.
        let surface_ok = world.world_surface > 50.0 || wind.remix_world;
        // `Main.cs:66682`'s first conjunct `((netMode != 1 && !gameMenu) ||
        // netMode == 2)` (`a20-s09-2`). The port's `not_client` is
        // `netMode != 1`; `NetRole::Host` is `netMode == 2`, so it satisfies
        // the conjunct through `not_client` as well. The `gameMenu` term is
        // folded: this half only runs in-game (the menu front-ends never
        // reach `time_phase`), so it is always false here.
        let time_clock_ok = not_client && surface_ok;
        // `Main.cs:66684-66699`: the slime-rain clock runs FIRST, ahead of
        // the rain section — the positive duration decays dayRate-scaled to
        // the stop (`StopSlimeRain` at <= 0, `:66689`), the negative cooldown
        // climbs back to zero (the overshoot snaps to exactly 0, `:66695-66698`).
        // The expiry's `StopSlimeRain` draw precedes the rain section's
        // draws on `UpdateTime` (the C# statement order).
        if time_clock_ok {
            if world.slime_rain_time > 0.0 {
                world.slime_rain_time -= prev_day_rate as f64;
                if world.slime_rain_time <= 0.0 {
                    // The expiry's `StopSlimeRain` runs inside
                    // `Main.UpdateTime`'s slime clock (`Main.cs:66689`) —
                    // the `UpdateTime` stream. On a host the C# `StopSlimeRain`
                    // sends `NetMessage.SendData(7)` (`Main.cs:66651-66655`).
                    let was_up = world.slime_rain;
                    stop_slime_rain(world, app.rngs.stream(crate::app::RngKey::UpdateTime));
                    if was_up && !world.slime_rain && is_host {
                        world_repushes += 1;
                    }
                }
            } else if world.slime_rain_time < 0.0 {
                world.slime_rain_time += prev_day_rate as f64;
                if world.slime_rain_time > 0.0 {
                    world.slime_rain_time = 0.0;
                }
            }
        }
        // (3) `Main.cs:66669-66787`: Main.UpdateTime's rain section — the
        // `ladyBugRainBoost` drain (`:66669-66672`), the `rainTime` drain +
        // strength-change roll while raining (`:66708-66725`), the
        // ×5.75/×4.25/ladybug start rolls when not (`:66747-66761`, the
        // `86400/dayRate` denominators), and `StartRain`/`ChangeRain`/`StopRain`.
        // Runs after the weather loop, before Sandstorm.UpdateTime
        // (`Main.cs:66803`); `remixWorld` reads Wind's stand-in field.
        // W4-f39: the branch-entry `Main.raining` sample — the C#'s
        // `if (Main.raining) … else if (!slimeRain …)` ladder (`:66700` /
        // `:66726`) picks its arm ONCE; a rain that ENDS inside this tick
        // (the `rainTime` expiry, `:66714-66716`) does not open the start arms
        // or the slime roll until the next tick.
        let was_raining = rain.is_raining();
        // W4-f39: the `:66726` gate inputs sampled at the branch entry —
        // the C# reads `Main.slimeRain`/`LanternNight.LanternsUp`/
        // `NextNightIsLanternNight` live at `:66704`/`:66726`, BEFORE
        // `LanternNight.UpdateTime` (`:66802`, step (4) below) can move
        // them; the slime roll at `:66762` reads the SAME pre-update values.
        let slime_rain_entry = world.slime_rain;
        let lanterns_up = crate::world_events::lanterns_up(&app.world_events);
        let next_night_lanterns = app.world_events.next_night_is_lantern_night;
        // `Main.cs:66491`: a coin-rain start broadcasts `Lang.gen[93]`
        // (`LegacyWorldGen.93`) before the amount is rolled. Detect the
        // transition here — StartRain only runs while not raining and
        // StopRain clears the value, so `0 -> >0` is the hit.
        let coin_before = world.coin_rain;
        // `Main.cs:66682`'s first conjunct also wraps this section — a
        // `netMode == 1` client never drains/rolls rain (`a20-s09-2`).
        if not_client {
            rain.update_time_named(
                // a20-s10-1: the C# runs the whole `Main.UpdateTime` inside
                // `using (SwapRandom("UpdateTime"))` (`Main.cs:18075-18077`),
                // so the rain event rolls share the named stream with the
                // slime clock above (statement order = draw order).
                app.rngs.stream(crate::app::RngKey::UpdateTime),
                prev_day_rate,
                world,
                any_player_120,
                wind.remix_world,
                // `GetPlayerWithHighestLuck().luck` for the coin-rain roll
                // (`Main.cs:66487`) — the port's single player, 0 when none
                // (the C# falls back to a fresh `Player()`).
                app.player.as_ref().map(|p| p.luck()).unwrap_or(0.0),
                // W4-f39: `Main.cs:66726`'s `!Main.slimeRain &&
                // !LanternNight.LanternsUp && !LanternNight.NextNightIsLanternNight`
                // gate on the start arms, and `:66704-66706`'s `LanternsUp →
                // StopRain()` arm.
                slime_rain_entry,
                lanterns_up,
                next_night_lanterns,
                // `Main.cloudBGActive`/`Main.numClouds` — the LIVE cloud statics
                // the ×4.25 start gate (`:66753`) and ChangeRain's band ladder
                // (`:66555-66566`) read (W4-g69 deviation fix).
                app.cloud_field.cloud_bg_active,
                app.cloud_field.num_clouds,
            );
        }
        // The `StartRain` coin-rain chat line (`Main.cs:66491`,
        // `ChatHelper.BroadcastChatMessage(..., new Color(255, 200, 150))`).
        // `app` is usable here: the destructured search set borrows only the
        // fields it binds, and `chat` is disjoint.
        if coin_before == 0 && world.coin_rain > 0 {
            app.chat
                .new_text(crate::lang::world_gen(93), [255, 200, 150]);
        }
        // W4-g52 audit — the maxRaining change check (`Main.cs:66789-66796`)
        // runs right after the rain section, BEFORE `UpdateTimeRate`/the
        // time add; it compares against the PERSISTENT `Main.oldMaxRaining`
        // (kept on `Rain`, initial 0), so an outside change (creative rain
        // power, debug) is seen on the next `UpdateTime`. The re-push itself
        // fires after the tick closure (the header needs the whole App).
        if rain.max_raining() != rain.old_max_raining() {
            max_raining_changed = true;
            rain.set_old_max_raining(rain.max_raining());
        }
        // (5) The Slime Rain morning roll (`Main.cs:66762-66786`) — inside the
        // `:66726` else-if arm and BEFORE the `:66800` event walks (C1057/
        // C1063: the C# statement order draws the slime roll ahead of
        // CultistRitual/BirthdayParty/LanternNight, whose FTW cultist spawn
        // draws `UpdateTime`). W4-f39 (folded, final phase): it runs only when
        // the tick entered NOT raining (`was_raining`), with no slime rain up
        // and no lantern night (live or next), under the same `:66682` surface
        // gate as the clock above (which ran BEFORE the rain section). The C#
        // ladder picks its arm once: a rain that ended inside
        // `Rain::update_time` this tick does NOT open the roll until the next
        // tick.
        // `Main.cs:66762`'s own gate: `!Main.raining` (LIVE — a `StartRain`
        // hit in the start arms closes it) `&& !NPC.BusyWithAnyInvasionOfSorts()`
        // (`NPC.cs:7022-7029` = `slimeRainTime == 0 && !bloodMoon && !eclipse
        // && !snowMoon && !pumpkinMoon && invasionType == 0 && !DD2Event.Ongoing`),
        // then `dayTime && time < 27000 && dayRate > 0`.
        // `Main.cs:66682`'s net/menu conjunct wraps this arm too (`a20-s09-2`).
        if time_clock_ok
            && !was_raining
            && !slime_rain_entry
            && !lanterns_up
            && !next_night_lanterns
            && !rain.is_raining()
            && world.slime_rain_time == 0.0
            && !world.blood_moon
            && !world.eclipse
            && !world.snow_moon
            && !world.pumpkin_moon
            && world.invasion_type == 0
            && !world.dd2_event_ongoing
            && world.day_time
            && world.time < 27000.0
            && prev_day_rate > 0
        {
            // A05-0087 / `AnyPlayerReadyToFightKingSlime` (`Main.cs:67007-67017`):
            // every active slot with `statLifeMax > 140 && statDefense > 8`
            // — both EXCLUSIVE: the local player plus the connected peers'
            // synced `max_hp`/`stat_defense` (`PlayerNet`).
            let ready = app
                .player
                .as_ref()
                .is_some_and(|p| p.max_hp > 140 && p.stat_defense > 8)
                || app
                    .remote_players
                    .values()
                    .any(|p| p.max_hp > 140 && p.stat_defense > 8);
            // The roll + `StartSlimeRain` ride `UpdateTime` (`Main.cs:66782-66784`
            // inside the rain section of `Main.UpdateTime`). `StartSlimeRain`
            // re-checks the rain/gate arms itself (`:66582-66621`).
            if slime_rain_roll_at(
                &world,
                ready,
                prev_day_rate,
                // `Main.expertMode => Main.Difficulty >= Expert`
                // (`Main.cs:2899`) — the live difficulty incl. Journey
                // override (`App::world_difficulty`, captured at the top).
                travel_difficulty,
                app.rngs.stream(crate::app::RngKey::UpdateTime),
            ) {
                let started = start_slime_rain(
                    world,
                    rain.is_raining(),
                    app.rngs.stream(crate::app::RngKey::UpdateTime),
                );
                // `Main.cs:66615-66619`: `StartSlimeRain`'s non-SP announce arm
                // sends `NetMessage.SendData(7)` on a host (`netMode == 2`).
                if started && is_host {
                    world_repushes += 1;
                }
            }
        }
        // (4) `Main.cs:66800-66803`: the event walks — CultistRitual
        // (the delay decay + the recheck window's AnyDanger arm),
        // BirthdayParty/LanternNight (the persistence clears riding the
        // sky edges), then Sandstorm (`:66803`, moved to (5b) below the
        // `:66762` slime roll); the TR_SANDSTORM pin freezes the
        // state machine (the periodic intention roll would fight the pin —
        // phase-1 glue doc). S1-F-14.
        // The cultist delay's decay: the `recheck` window's `AnyDanger()`
        // arm (`CultistRitual.cs:37-47` → `NPC.AnyDanger()`,
        // `NPC.cs:81218-81263`) — the Moon-Lord countdown, an invasion, the
        // snow/pumpkin moons, DD2, and the danger/boss NPC scan (precomputed
        // above through `world_sim::npcs::any_danger`).
        // `CultistRitual.UpdateTime` (`CultistRitual.cs:21-49`): the head
        // `if (Main.netMode == 1) return;` (`:23-26`) skips the whole decay and
        // recheck window on a client.
        if not_client {
            if crate::world_events::update_time_cultist(&mut app.world_events, day_rate, any_danger) {
                // `CultistRitual.UpdateTime` (`CultistRitual.cs:37-47`): the
                // window just re-armed `recheck`; only the NON-danger arm calls
                // `TrySpawning(Main.dungeonX, Main.dungeonY)`.
                if !any_danger {
                    // C# `PlayerLOS` scans every active `Main.player` slot
                    // (audit 4 c26020): the local player plus the active
                    // `remote_players` snapshots (live hitbox, C1064).
                    let players =
                        player_los_roster(app.player.as_ref(), &app.remote_players, app.local_id);
                    let gates = crate::world_events::CultistGates {
                        delay: app.world_events.cultist_delay,
                        hard_mode: world.hard_mode,
                        downed_golem: world.downed_golem,
                        downed_skeletron: world.downed_skeletron,
                    };
                    if let Some(tablet) = crate::world_events::try_spawning_cultist(
                        world,
                        &app.npcs,
                        &players,
                        gates,
                        // A05-0047 — `NPC.NewNPC`'s For-the-Worthy `Next(3)`
                        // rides the `Main.UpdateTime` stream (`CultistRitual.cs:75`).
                        app.rngs.stream(crate::app::RngKey::UpdateTime),
                    ) {
                        // A05-0073 — `NPC.NewNPC` -> `GetAvailableNPCSlot`
                        // (`NPC.cs:81776-81807`): append while below 200 live
                        // rows, else overwrite the first replaceable row, else
                        // spawn nothing (`:81773`).
                        crate::npc::place_new_npc(&mut app.npcs, tablet);
                    }
                }
            }
        }
        // `BirthdayParty.UpdateTime` (`BirthdayParty.cs:183-219`): the
        // `_wasCelebrating` edge + the celebrating-roster prune. The edge
        // drives the party sky's activate/deactivate (the returned flag;
        // `:185-197`, `netMode != 2` only); the roster prune + farewell run
        // only off a client (`:198-216`, `netMode != 1`), and an emptied
        // roster sends `NetMessage.SendData(7)` (`:213`).
        let celebrating_before = app.world_events.celebrating_npcs.len();
        let manual_party = app.world_events.manual_party;
        // `BirthdayParty.UpdateTime`'s prune (`BirthdayParty.cs:198-216`) only
        // runs on the `_wasCelebrating` edge with a non-empty roster; skip the
        // roster scan / Vec allocation on the common empty-roster tick (C1065).
        let partyable: Vec<usize> = if celebrating_before == 0 {
            Vec::new()
        } else if not_client {
            app.npcs
                .iter()
                .filter(|n| crate::world_events::can_npc_party(n))
                .map(|n| n.uid as usize)
                .collect()
        } else {
            // `:198`: a `netMode == 1` client skips the prune block. Passing
            // the stored ids themselves as partyable makes `update_time_party`'s
            // prune a no-op while its `_wasCelebrating` edge/update still run.
            app.world_events.celebrating_npcs.clone()
        };
        let party_edge = crate::world_events::update_time_party(
            &mut app.world_events,
            &partyable,
            &mut app.chat,
            party_server,
            !not_client,
        );
        // `:213`: the `SendData(7)` after the farewell broadcast — the port's
        // host-only re-push (`App::net_world_repush`) broadcasts the live
        // `WorldInfo` header to the host's peers. Collected as a count and
        // emitted after the destructured field borrows (`app.net_world_repush`
        // takes `&self`, so it cannot run while `world`/`rain`/… are borrowed).
        if not_client
            && celebrating_before > 0
            && app.world_events.celebrating_npcs.is_empty()
            && !manual_party
        {
            world_repushes += 1;
        }
        // `LanternNight.UpdateTime`'s persistence gate: the lanterns ride
        // the night (`LanternsCanPersist` = `!dayTime && LanternsCanStart()`,
        // `LanternNight.cs:49-56` — W4-c39 graft, research/114 §13: the full
        // gate, not the bare `!dayTime`; the manual lanterns persist
        // regardless — only `GenuineLanterns` reads it).
        let lantern_gates = crate::world_events::LanternGates::from_world(world, &app.npcs);
        let lantern_can_persist =
            !world.day_time && crate::world_events::lanterns_can_start(&lantern_gates);
            let lantern_edge = crate::world_events::update_time_lanterns(
                &mut app.world_events,
                lantern_can_persist,
            );
        // W4-c39 — the `SkyManager.Activate/Deactivate` edge for the party
        // sky (`BirthdayParty.cs:185-197`): the party-up flip regenerates
        // (or starts leaving) the balloon field. The lantern half is f40's
        // `lantern_sky` (activated by the f40 block below). The per-tick
        // sky update rides the frame's `event_skies_phase` (the
        // `SkyManager.Update` slot).
        let sky_ctx = crate::event_skies::SkyCtx {
            // `Main.screenPosition.Y` is the UNSCALED view top (`world.rs:1021-
            // 1026`, B6): no `/zoom` here (`a17-evsky-01-3`).
            screen_position_y: app.camera.y - scr_h * 0.5,
            screen_height: scr_h,
            max_tiles_x: world.width,
            max_tiles_y: world.height,
            world_surface: world.world_surface,
        };
        // `BirthdayParty.cs:185-197`: the sky Activate/Deactivate is gated on
        // `netMode != 2` (the host does not drive the local party sky).
        if !is_host {
            if let Some(up) = party_edge {
                if up {
                    app.event_skies.activate_party(&sky_ctx);
                } else {
                    app.event_skies.deactivate_party();
                }
            }
        }
        // W4-f40: `LanternNight.UpdateTime`'s sky edges (`LanternNight.cs:
        // 133-150`): the up-edge activates the `LanternSky`, the down-edge
        // deactivates it (the leaving latch). The C# calls
        // `SkyManager.Activate/Deactivate("Lantern")`; the port drives the
        // sky's own activate/deactivate. The activate reads the live view
        // band (`Main.screenPosition.Y`/`screenHeight`, `LanternSky.cs:93`).
        // A host (`netMode == 2`) does NOT drive its local sky — it sends
        // `NetMessage.SendData(7)` instead (`LanternNight.cs:135-149`).
        let (_sw, sh) = (scr_w, scr_h);
        if is_host && lantern_edge.is_some() {
            world_repushes += 1;
        }
        match lantern_sky_edge(is_host, lantern_edge) {
            Some(true) => app.lantern_sky.activate(
                world.width,
                world.height,
                app.camera.y - sh * 0.5,
                sh,
                world.world_surface,
            ),
            Some(false) => app.lantern_sky.deactivate(),
            None => {}
        }
        night_raining = rain.is_raining();
        // `Main.cs:66797`: `UpdateTimeRate()` — the fresh `Main.dayRate`
        // lands here, after the slime/rain block (`:66682-66788`) and before
        // the time add and the event walks (`:66800-66806`). Stamp it on the
        // World so every raw `World::day_rate()` reader (DD2 / sandstorm /
        // travel / homeless tails) sees the new value from this point on.
        world.main_day_rate = Some(day_rate);
        // (5b) `Main.cs:66803`: `Sandstorm.UpdateTime` — drawn AFTER the
        // `:66762` slime roll and BEFORE `mysticLogsEvent.UpdateTime`
        // (`:66806`, block (5c) below). The port used to run it in the (4)
        // group, ahead of the roll, which consumed the shared `UpdateTime`
        // stream (`Main.rand`) out of C# order (scene_1509).
        // The TR_SANDSTORM pin freezes the state machine (the periodic
        // intention roll would fight the pin — phase-1 glue doc).
        if scene_state.forced_severity.is_none() {
            // W4-c40: the hardMode start-delay denominator
            // (`Sandstorm.cs:58-59`) reads the live world flag.
            // `Sandstorm.cs:34`: `if (Main.netMode != 1) { ... }` — a client
            // skips the whole state machine and its `Main.rand` draws, only
            // `UpdateSeverity()` (`:76`) runs (`tr-core scene.rs
            // update_time_for_net`; F134 c3138 caller wiring).
            // `Sandstorm.cs:93-96`: every `ChangeSeverityIntentions` hit (the
            // 1/18000 roll `:71-74`, `StartSandstorm` `:122`, `StopSandstorm`
            // `:129`) sends `NetMessage.SendData(7)` off a client — count the
            // host re-push here.
            let sandstorm_repush = sandstorm.update_time_for_net(
                day_rate,
                app.rngs.stream(crate::app::RngKey::UpdateTime),
                wind.speed_current,
                world.hard_mode,
                !not_client,
            );
            if sandstorm_repush {
                world_repushes += 1;
            }
        }
    }
    // A05-0074 / `Main.cs:66804`: `DD2Event.UpdateTime()` runs in
    // `Main.UpdateTime` right after `Sandstorm.UpdateTime` (`:66803`) and
    // before `CreditsRollEvent.UpdateTime` (`:66805`) / `mysticLogsEvent.UpdateTime`
    // (`:66806`). The time-half (no-crystal StopInvasion + spawn-hold decay /
    // wave announce / SummonBetsy on the `UpdateTime` stream) runs here so its
    // draws precede the mystic fairy rolls below (C0615 order fix).
    crate::world_sim::npcs::update_dd2_event_time(app);
    {
        let App { world, rain, .. } = app;
        // (5c) A05-0086 / `Main.cs:66806` — `WorldGen.mysticLogsEvent.UpdateTime()`:
        // the 60-tick attempt delay decay and the `TrySpawningFairies` rolls on
        // the `UpdateTime` stream (`MysticLogFairiesEvent.cs:44-125`; the
        // C# `netMode != 1` head is the `not_client` gate). Runs AFTER
        // `Sandstorm.UpdateTime` (`:66803`) and `DD2Event.UpdateTime`
        // (`:66804`) so the shared stream draw order is sandstorm's
        // `Next(18000)` first, then DD2's draws, then the fairy rolls
        // (`CreditsRollEvent` `:66805` draws nothing in the port). A05-0119:
        // C# runs `time += dayRate` (`:66799`) before this call, so pass the
        // post-add clock `post` — the pre-add `world.time` would open/close
        // the 6480..25920 window a tick late.
        if not_client {
            // `MysticLogFairiesEvent.UpdateTime` (`MysticLogFairiesEvent.cs:44-55`)
            // returns at its head unless `_canSpawnFairies && IsAGoodTime()`
            // (the `_delayUntilNextAttempt` decay only runs inside that gate).
            // Check the same cheap gate here so the common shut-gate tick does
            // no gates snapshot / player roster allocation (C1065).
            let mystic_good_time = !world.day_time
                && (world
                    .seeds
                    .contains(tr_core::seeds::SeedFlags::REMIX)
                    || (post >= 6480.0000965595245 && post <= 25920.000386238098));
            if app.world_events.mystic_can_spawn_fairies && mystic_good_time {
                // `PlayerLOS` is only read after the delay decay hits zero and
                // the rolls land (`MysticLogFairiesEvent.cs:98-100`): skip the
                // roster Vec on decay-only ticks (C1065).
                let players =
                    if app.world_events.mystic_delay_until_next_attempt <= day_rate {
                        player_los_roster(
                            app.player.as_ref(),
                            &app.remote_players,
                            app.local_id,
                        )
                    } else {
                        Vec::new()
                    };
                let mystic_gates = crate::world_events::MysticFairiesGates {
                    max_raining: rain.max_raining(),
                    blood_moon: world.blood_moon,
                    moon_lord_countdown: world.moon_lord_countdown,
                    snow_moon: world.snow_moon,
                    pumpkin_moon: world.pumpkin_moon,
                    invasion_type: world.invasion_type,
                };
                let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
                let spawned_fairies = crate::world_events::update_time_mystic_log(
                    world,
                    post,
                    &mut app.world_events,
                    &mystic_gates,
                    &players,
                    day_rate,
                    rng,
                );
                for fairy in spawned_fairies {
                    // A05-0073 - per-fairy `NPC.NewNPC` (`MysticLogFairiesEvent.cs:118`)
                    // -> `GetAvailableNPCSlot` (`NPC.cs:81776-81807`): at the cap
                    // each call overwrites the first replaceable row, else spawns
                    // nothing (the rolls already ran).
                    crate::npc::place_new_npc(&mut app.npcs, fairy);
                }
            }
        }
    }
    // `Main.cs:66825-66841`: the Moon Lord countdown (398 `SpawnOnPlayer` on
    // the last tick) and the tax pump run after the event/mystic block and
    // before `UpdateSlimeRainWarning`/travel. The pump is `netMode != 2`.
    crate::world_sim::lunar::update_moon_lord_countdown(app);
    crate::world_sim::clock::update_taxes_for(
        &mut app.world,
        day_rate,
        is_host,
        false,
    );
    {
        // The remaining `UpdateTime` blocks only need the World half.
        let world = &mut app.world;
        // `Main.UpdateSlimeRainWarning` (`Main.cs:67345-67363`'s body, called
        // from `Main.cs:66842-66845` inside `if (netMode != 1)`): the armed
        // countdown's announcement — a client never counts it down.
        if not_client {
            if let Some(key) = update_slime_rain_warning(world) {
                // A09-0204 / `Main.cs:67356`/`:67360`: `ChatHelper.
                // BroadcastChatMessage(NetworkText.FromKey(Lang.gen[74|75].Key),
                // ChatColors.World)` — keyed host fan-out.
                let host = match &app.net {
                    crate::app::NetRole::Host(server) => Some(server),
                    _ => None,
                };
                crate::chat::broadcast_world_wire(
                    &mut app.chat,
                    host,
                    !not_client,
                    &crate::chat::WireText::key(key, Vec::new()),
                    crate::chat::COLOR_WORLD,
                );
            }
        }
        // (7) `Main.cs:66846-66881`: the Travelling Merchant's visit cycle,
        // the whole block inside `if (netMode != 1)`. `NPC.travelNPC`
        // (`NPC.cs:6541`) is raised alive while a 368 exists
        // (`NPC.cs:90314-90317`) and this block consumes it once per tick;
        // the departure runs first, the morning roll second (the C#'s
        // if/else-if ladder).
        if not_client {
            let travel_idx = app
                .npcs
                .iter()
                .position(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::TravellingMerchant);
            if let Some(idx) = travel_idx {
                if !world.day_time || post > 48600.0 {
                    // A5-C0616 / `WorldGen.UnspawnTravelNPC` (`WorldGen.cs:4910-4941`):
                    // the merchant stays while any active player overlaps his
                    // safe box. When one does, the call is a pure no-op, so
                    // skip the roster snapshot / remap work as well; only a
                    // real departure re-keys the pins and latches.
                    let (cx, cy) = app.npcs[idx].center();
                    let (safe_x, safe_y) = crate::spawner::last_safe_range();
                    let safe_box = merchant_safe_box(
                        (cx / tr_core::TILE_PX) as i32,
                        (cy / tr_core::TILE_PX) as i32,
                        safe_x,
                        safe_y,
                    );
                    let will_depart = !any_player_overlaps_safe_box(
                        app.player.as_ref(),
                        &app.remote_players,
                        safe_box,
                    );
                    if will_depart {
                        let talk_uid = app.talk_npc.and_then(|i| app.npcs.get(i)).map(|n| n.uid);
                        let shop_uid = app.shop_npc.and_then(|i| app.npcs.get(i)).map(|n| n.uid);
                        let minion_uid = app
                            .player
                            .as_ref()
                            .filter(|p| p.minion_attack_target_npc >= 0)
                            .and_then(|p| app.npcs.get(p.minion_attack_target_npc as usize))
                            .map(|n| n.uid);
                        // A02-0013: re-key the aiStyle-113 `ai[1]` pins to the
                        // compacted slots (`remap_sticker_pins`).
                        let npc_uids: Vec<u32> = app.npcs.iter().map(|n| n.uid).collect();
                        // A09-0204: `UnspawnTravelNPC`'s `Lang.misc[35]` broadcast
                        // fans out keyed to the host's clients.
                        let host = match &app.net {
                            crate::app::NetRole::Host(server) => Some(server),
                            _ => None,
                        };
                        unspawn_travel_npc_with_players(
                            &mut app.npcs,
                            app.player.as_ref(),
                            &app.remote_players,
                            &mut app.chat,
                            host,
                            !not_client,
                        );
                        crate::npc_buffs::remap_sticker_pins(
                            &mut app.projectiles,
                            &npc_uids,
                            &app.npcs,
                        );
                        pending_travel_latch_remap = Some((talk_uid, shop_uid, minion_uid));
                    }
                }
            } else if !world.is_fast_forwarding()
                && world.day_time
                && post < 27000.0
                && travel_visit_roll_at(day_rate, app.rngs.stream(crate::app::RngKey::UpdateTime))
            {
                // `:66869`'s resident gate: `npc[j].active && npc[j].townNPC
                // && type != 37 && type != 453` — the Old Man (37) is ported
                // and carries the townNPC flag (`is_town_resident`), so he is
                // excluded here; the Skeleton Merchant (453) never carries
                // `townNPC`. A dead slot (`hp <= 0`) is not `active`.
                let residents = app
                    .npcs
                    .iter()
                    .filter(|n| {
                        n.hp > 0
                            && n.kind.is_town_resident()
                            && n.kind != crate::npc::NpcKind::OldMan
                    })
                    .count();
                if residents >= 2 {
                    // `WorldGen.SpawnTravelNPC` is called from
                    // `Main.UpdateTime` (`Main.cs:66876`) — the visit roll,
                    // the stock regeneration and the site pick all ride
                    // `UpdateTime`. A09-0204: `SpawnTravelNPC`'s
                    // `Announcement.HasArrived` fans out keyed to the host's
                    // clients.
                    let host = match &app.net {
                        crate::app::NetRole::Host(server) => Some(server),
                        _ => None,
                    };
                    spawn_travel_npc_with_players(
                        world,
                        &mut app.npcs,
                        &app.town_rooms,
                        app.rngs.stream(crate::app::RngKey::UpdateTime),
                        app.player.as_ref(),
                        &app.remote_players,
                        &mut app.chat,
                        travel_difficulty,
                        host,
                        !not_client,
                    );
                }
            }
        }
        // (7b) `Main.cs:66882-66901`: the HOMELESS arrival/departure pair,
        // right after the travel block (W4-d119 phase 2). The departure
        // runs at night / past 48600; the arrival rolls
        // `Next(27000/dayRate) == 0` over the first half of the day, gated
        // on `!IsFastForwardingTime() && GetWorldUpdateRate() > 0` — the
        // roll AND the whole `SpawnHomelessNPC` body ride `UpdateTime`.
        // The NO_HOBO notifications accumulate and fire after the closure
        // (the `notify_progression_net` borrow seam, the growth precedent).
        if not_client && (!app.world.day_time || post > 48600.0) {
            // A5-C0616 / `WorldGen.UnspawnHomelessNPC` (`WorldGen.cs:5114-5128`):
            // the C# returns at its head when no active `homelessDespawn` row
            // exists — the usual whole-night state. Skip the roster snapshot
            // and remap work unless a candidate exists, and only re-key the
            // pins / latches when a row was actually removed (a blocked or
            // invalid candidate only clears its flag, `:5129-5133`).
            if app
                .npcs
                .iter()
                .any(|n| n.hp > 0 && n.homeless_despawn)
            {
                let talk_uid = app.talk_npc.and_then(|i| app.npcs.get(i)).map(|n| n.uid);
                let shop_uid = app.shop_npc.and_then(|i| app.npcs.get(i)).map(|n| n.uid);
                let minion_uid = app
                    .player
                    .as_ref()
                    .filter(|p| p.minion_attack_target_npc >= 0)
                    .and_then(|p| app.npcs.get(p.minion_attack_target_npc as usize))
                    .map(|n| n.uid);
                // A02-0013: pre-removal uids re-key the aiStyle-113 `ai[1]` pins
                // after the homeless despawn below (`remap_sticker_pins`).
                let npc_uids: Vec<u32> = app.npcs.iter().map(|n| n.uid).collect();
                let len_before = app.npcs.len();
                crate::town_spawn::unspawn_homeless_npc(
                    &mut app.npcs,
                    app.player.as_ref(),
                    &app.remote_players,
                    &mut app.chat,
                );
                if app.npcs.len() != len_before {
                    crate::npc_buffs::remap_sticker_pins(
                        &mut app.projectiles,
                        &npc_uids,
                        &app.npcs,
                    );
                    pending_homeless_latch_remap = Some((talk_uid, shop_uid, minion_uid));
                }
            }
        } else if not_client
            && app.world.day_time
            && post < 27000.0
            && !app.world.is_fast_forwarding()
            // `GetWorldUpdateRate() > 0` (`WorldGen.cs:72020-72030`): the
            // FreezeTime power / a zero time-rate slider stop it.
            && app.creative_powers.time_rate() > 0.0
        {
            // `:66890-66896`: `num9 = max(dayRate, 1)`,
            // `maxValue = (int)(27000.0 / num9)`, `Next(maxValue) == 0`.
            let num8 = day_rate.max(1);
            let max_value = (27000.0 / num8 as f64) as i32;
            let fired = app
                .rngs
                .stream(crate::app::RngKey::UpdateTime)
                .next_max(max_value)
                == 0;
            if fired {
                // A05-0010 — the C# homeless block (`Main.cs:66882-66901`)
                // runs BEFORE `UpdateTime_SpawnTownNPCs` (`:66994`), and the
                // port now runs the town check in `time_phase` after this
                // phase; `SpawnHomelessNPC` reads the current (pre-check)
                // `prioritizedTownNPCType` directly — no snapshot swap.
                // c21858: the `:4973` `LastFoundHouse` retry returns only on
                // `Successful`, which arms `homelessSpawnTimeout = 54000`
                // (`WorldGen.cs:4973-4976`). Detect that arrival here so the
                // caller fires its event 18 / roster-achievement tail
                // (`:5488-5518`), which spawn_town_npc leaves to the caller.
                let npcs_before_homeless = app.npcs.len();
                let timeout_before_homeless = app.town_spawn.homeless_spawn_timeout;
                homeless_events += crate::town_spawn::spawn_homeless_npc(
                    &mut app.world,
                    &mut app.npcs,
                    &mut app.town_rooms,
                    &mut app.town_arrival,
                    &mut app.town_spawn,
                    app.player.as_ref(),
                    &app.remote_players,
                    app.rngs.stream(crate::app::RngKey::UpdateTime),
                    &app.shimmered_npcs,
                    &mut app.chat,
                );
                if app.town_spawn.homeless_spawn_timeout == 54000
                    && timeout_before_homeless != 54000
                {
                    if let Some(kind) = app.npcs.get(npcs_before_homeless).map(|n| n.kind) {
                        homeless_arrivals.push(kind);
                    }
                }
            }
        }
    }
    if let Some((talk_uid, shop_uid, minion_uid)) = pending_travel_latch_remap {
        app.remap_npc_latches(talk_uid, shop_uid, minion_uid);
    }
    if let Some((talk_uid, shop_uid, minion_uid)) = pending_homeless_latch_remap {
        app.remap_npc_latches(talk_uid, shop_uid, minion_uid);
    }
    // The homeless-arrival NO_HOBO rows (`WorldGen.cs:5460`/`:5780`), after
    // the mutable pass releases the field borrows.
    for _ in 0..homeless_events {
        let _ = app.notify_progression_net(8);
    }
    // c21858 — the `Successful` `LastFoundHouse` retry's `SpawnTownNPC` tail
    // (`WorldGen.cs:5488-5518`): Truffle fires IT_CAN_TALK (18) + the host
    // world repush (`SendData(7)`), and every arrival re-runs the roster
    // achievement.
    for kind in homeless_arrivals {
        if kind == crate::npc::NpcKind::Truffle {
            let _ = app.notify_progression_net(18);
            app.net_world_repush();
        }
        crate::app::achievement_hooks::check_real_estate_and_town_slimes(app);
    }
    // (6) The Deerclops arm (`Main.cs:66961-66975`): the tick that steps
    // past 16200 while raining; the roll + the player gates ride
    // `deerclops_roll`, the spawn `SpawnOnPlayer`'s shape. The whole arm sits
    // inside `if (!Main.dayTime)` (`Main.cs:66903`) and under
    // `if (Main.netMode != 1)` (`:66959`) and the
    // `if (!Main.IsFastForwardingTime() && !stopEvents)` guard (`:66906`),
    // so a day-time 16200 pass, a client, a dial fast-forward or a
    // stop-events state never spawns it. `stopEvents =
    // Main.ShouldNormalEventsBeAbleToStart()` (`:66902`), true when lanterns /
    // the lunar apocalypse / the Moon-Lord countdown hold events.
    let crossed = !app.world.day_time
        && !app.is_client()
        && !app.world.is_fast_forwarding()
        && !crate::world_sim::clock::should_normal_events_be_able_to_start(app)
        && night_pre
        && crossed_boundary(app.world.time, post, 16200.0)
        && night_raining;
    // W4-g52 audit — the maxRaining-change `SendData(7)` (`Main.cs:66789-66796`,
    // `netMode == 2`): one header re-push per changed tick batch (after the
    // destructured `world` borrow's last read above). The slime-rain
    // start/stop, party-farewell and LanternNight-edge pushes share the same
    // host-only path (`App::net_world_repush`; SP/client is a no-op).
    if max_raining_changed {
        world_repushes += 1;
    }
    for _ in 0..world_repushes {
        app.net_world_repush();
    }
    // `Main.cs:66903-66958`: the pending `spawnEye`/`spawnHardBoss` block
    // runs on the night branch AFTER travel/homeless and BEFORE Deerclops
    // (`:66961`) and `HandleMeteorFall` (`:66982`). `spawn_pending_night_bosses`
    // clears the armed flags, so the later `advance_time_with_events` /
    // `time_phase` call sites become no-ops on this tick (C1060). The
    // helper's `time > 4860` gate reads the pre-add `world.time`; use the
    // post-add clock on the crossing tick where only `post` is past 4860.
    if (app.world.spawn_eye || app.world.spawn_hard_boss > 0)
        && !app.world.day_time
        && post > 4860.0
    {
        let crossing_4860 = app.world.time <= 4860.0;
        let pre_add_time = app.world.time;
        if crossing_4860 {
            app.world.time = post;
        }
        crate::world_sim::clock::spawn_pending_night_bosses(app);
        if crossing_4860 {
            app.world.time = pre_add_time;
        }
    }
    if crossed {
        // A05-0087 limitation: the C# loop (`Main.cs:66966-66974`) scans all
        // 255 `Main.player` slots. Only the local player is evaluated here:
        // the port's `SpawnOnPlayer(n, 668)` path (`spawn_deerclops`) reads
        // the local player's spawn context and hardcodes target 0, so a
        // remote peer (whose synced `PlayerNet.zone`/`town_npcs`/life/defense
        // could satisfy the gate) does not trigger Deerclops yet.
        let zone_snow = app.scene_metrics.zone_snow;
        let town_npcs = app.scene_metrics.town_npc_count;
        let can_spawn_enemies = app
            .player
            .as_ref()
            .is_some_and(|p| crate::world_sim::npcs::can_spawn_enemies_near(app, p));
        let any_danger = crate::world_sim::npcs::any_danger(app);
        let passed = deerclops_roll(
            &app.world,
            app.player.as_ref(),
            zone_snow,
            town_npcs,
            can_spawn_enemies,
            any_danger,
            // `Main.cs:66961-66975` runs inside `Main.UpdateTime` — the
            // `UpdateTime` stream.
            app.rngs.stream(crate::app::RngKey::UpdateTime),
        );
        if passed {
            let at = app.player.as_ref().map(|p| p.center());
            crate::world_sim::weather::spawn_deerclops(app, at);
        }
    }
    // `Main.HandleMeteorFall` (`Main.cs:67310-67343`) is called only inside
    // `UpdateTime`'s `if (!Main.dayTime)` branch (`:66903-66983`, the call at
    // `:66982`), after the time add. A `spawn_meteor` raised by the dusk
    // `UpdateTime_StartNight` roll (`:67073`, now in
    // `clock::start_night_prelude`) or a daytime orb-boss death therefore
    // waits for the next night's `time > 16200` window instead of landing in
    // daylight. The roll itself is NOT here — it must sit inside StartNight
    // before the natural EoC/mech/blood draws (B1).
    if app.world.spawn_meteor && !app.world.day_time {
        // `Main.cs:66978-66982`: the night branch calls
        // `UpdateTime_StartDay(ref stopEvents)` when `time > 32400` FIRST
        // — that zeroes `Main.time` (`:67223`) and flips `dayTime` — and only
        // then `HandleMeteorFall()`. On the dawn tick the handler therefore
        // reads `time == 0`: the `time < 15000` arm raises `_canShowMeteorFall`
        // and the `time > 16200` drop is false, so the meteor waits for the
        // next night instead of landing at dawn (`a20-s10-2`).
        let meteor_time = if post > 32400.0 { 0.0 } else { post };
        // `Main.cs:67312-67330`: the `_canShowMeteorFall` latch — raised while
        // `time < 15000`, and on the later night consumed in the
        // `15000..=16200` window by `AmbienceServer.ForceEntitySpawn`
        // (`SkyEntityType.Meteor`, target -1); host/SP only (`netMode != 1`).
        if !app.is_client() {
            if meteor_time < 15000.0 {
                app.can_show_meteor_fall = true;
            } else {
                if app.can_show_meteor_fall && meteor_time <= 16200.0 {
                    app.ambience
                        .force_spawn(crate::ambience::SkyEntityType::Meteor, -1);
                }
                app.can_show_meteor_fall = false;
            }
        }
        // `:6384-6397` — the impact box's entity vetoes: players carry the
        // spawn-protection rect around their centre — `NPC.sWidth + 2*safeRangeX`
        // x `NPC.sHeight + 2*safeRangeY` from the static `NPC.safeRangeX/Y`
        // (`NPC.GetSpawnArea`, `NPC.cs:936-960`: 62/39 base, inflated by a
        // held Sniper 1254 / Binoculars 1299 or scope) — NPCs their own hitbox
        // in pixels (`left, top, w, h`). `WorldGen.dropMeteor` calls
        // `meteor(num8, l)` with the default `ignorePlayers = false`
        // (`WorldGen.cs:6282`/`:6305`).
        // A05-0087 / `WorldGen.cs:6322-6334`: the safe-box scan covers every
        // active `Main.player` slot — the local player plus the connected
        // peers' synced positions with their live hitboxes. C1061: the C#
        // reads the STATIC `NPC.safeRangeX/Y` pair (`spawner::last_safe_range`)
        // for every player, not a live hotbar recompute.
        let players = meteor_player_boxes(app);
        let occupied: Vec<[f32; 4]> = app
            .npcs
            .iter()
            .filter(|n| n.hp > 0)
            .map(|n| {
                let (cx, cy) = n.center();
                let (w, h) = n.size();
                [cx - w * 0.5, cy - h * 0.5, w, h]
            })
            .collect();
        if app.is_client() {
            // `Main.HandleMeteorFall` (`Main.cs:67331-67342`) is NOT
            // netMode-gated: a client clears the flag and runs the failed
            // `!WorldGen.dropMeteor()` arm, where `dropMeteor` returns false at
            // its head `if (Main.netMode == 1) return false;`
            // (`WorldGen.cs:6188-6191`) before any RNG, and the `Next(3) == 0`
            // shower roll still draws (`:67338`). No site pick, no stamp.
            if meteor_time > 16200.0 {
                app.world.spawn_meteor = false;
                let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
                let shower = if app.world.skyblock_low_tiles {
                    tr_core::worldgen::meteor::start_meteor_shower(&mut app.world, rng);
                    true
                } else if rng.next_max(3) == 0 {
                    tr_core::worldgen::meteor::start_meteor_shower(&mut app.world, rng);
                    true
                } else {
                    false
                };
                // `WorldGen.cs:6180`: `StartMeteorShower` broadcasts
                // `Lang.gen[92]` with `ChatColors.World` (50, 255, 130).
                if shower {
                    app.chat.new_text(crate::lang::world_gen(92), [50, 255, 130]);
                }
            }
        } else {
            let (_, landed, shower, stamp) = tr_core::worldgen::meteor::resolve_outcome_landed(
                &mut app.world,
                meteor_time,
                app.rngs.stream(crate::app::RngKey::UpdateTime),
                &occupied,
                &players,
                false,
            );
            // The crater's `KillTile`/`SquareTileFrame` cascade records resolve
            // into drops before the chat line (`WorldGen.cs:6487-6489`).
            let mut tile_square = None;
            if let Some(stamp) = stamp {
                tile_square = Some((stamp.x, stamp.y));
                if !stamp.kills.is_empty() {
                    crate::world_sim::editing::resolve_weather_edit_kills(app, stamp.kills);
                }
            }
            // The two vanilla chat broadcasts: `Lang.gen[59]` at the end of
            // `WorldGen.meteor` (`WorldGen.cs:6489`) and `Lang.gen[92]` in
            // `StartMeteorShower` (`:6180`), both `ChatColors.World`
            // (50, 255, 130).
            if landed {
                app.chat.new_text(crate::lang::world_gen(59), [50, 255, 130]);
            }
            if shower {
                app.chat.new_text(crate::lang::world_gen(92), [50, 255, 130]);
            }
            // `WorldGen.cs:6490-6493` — `NetMessage.SendTileSquare(-1, i, j,
            // centeredSquareSize)` (75): the centred form's origin is
            // `(i - (75-1)/2, j - 37)` (`NetMessage.cs:2781-2784`), host-only
            // broadcast (`send_tile_square_echo` is a no-op in SP/client).
            if let Some((sx, sy)) = tile_square {
                app.send_tile_square_echo(sx - 37, sy - 37, 75, 75);
            }
        }
    }
}


/// `Main.cs:66762-66786`'s roll shape: `num3 = (int)(450000.00000000006 /
/// dayRate)` (`:66764`) — halved before the first King (INTEGER division,
/// `:66765-66767`), then the `WorldGen.Skyblock.lowTiles` `/5` arm
/// (`:66768-66770` — the flag now rides `World.skyblock_low_tiles`, the g67
/// R5 census; f39's tip left this documented-false, the d130 compose
/// activates it), x1.5 hardmode after (the ELSE-if, `:66773-66776`), x5
/// without a fight-ready player (`:66777-66780`); the classic requires ready
/// (`(flag3 || expertMode)` / `Next(num3) == 0`, `:66782`) — the gate:
/// * `Main.UpdateTime_StartNight`'s meteor bookend (`Main.cs:67071-67078`,
///   W4-g85 final):
/// * `:67071`: `Main.rand.Next(50) == 0 && netMode != 1 && downedBoss2` —
///   the DRAW runs unconditionally (leftmost operand; the boss flag and
///   the client check only gate the raise). The boss-2 flag is armed by
///   the orb-boss DEATHS (`NPC.cs:80410-80414`'s shared `downedBoss2`, npcs.rs)
///   — a 3-orb smash alone never meteors; the summoned EoW/Brain must
///   die first (its death raises the flag directly, the guaranteed
///   first) or a later night rolls 1/50.
/// * `:67075-67078`: `!isThereAWorldSurface` (`Main.cs:2998`:
///   `worldSurface <= 50.0` — the remix/FTW inversion) CANCELS the raise
///   immediately after the roll. Boundary-only: a mid-day boss-death
///   flag survives to the next morning's `HandleMeteorFall`.
pub(crate) fn meteor_night_bookend(app: &mut App) {
    let is_client = app.is_client();
    let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
    crate::world_sim::clock::meteor_night_roll(&mut app.world, rng, is_client);
}

/// `Main.cs:66762-66786`'s roll shape: `num3 = (int)(450000.00000000006 /
/// dayRate)` — halved before the first King, x1.5 hardmode after, x5 without
/// a fight-ready player; the classic requires `(flag3 || expertMode)`, the
/// roll is `Main.rand.Next(num3) == 0` — one `Next(num3)` draw, consumed
/// only when the gates pass (`&&` order). E3-8: `Main.expertMode`
/// (`Main.cs:2899`, `Difficulty >= Expert`) is the live `Main.Difficulty`
/// (override + Expert/Master + the FTW `getGoodWorld` bump, `:2901-2923`).
#[cfg(test)]
pub(crate) fn slime_rain_roll(
    world: &tr_core::World,
    ready: bool,
    rng: &mut UnifiedRandom,
) -> bool {
    // Non-Journey default of `App::world_difficulty` (no override in the
    // test wrapper): GameMode 1 -> 2.0, 2 -> 3.0, else 1.0, +1.0 for FTW.
    let base = match world.game_mode {
        1 => 2.0,
        2 => 3.0,
        _ => 1.0,
    } + if world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        1.0
    } else {
        0.0
    };
    slime_rain_roll_at(world, ready, world.day_rate(), base, rng)
}

/// `slime_rain_roll` fed the caller's effective `Main.dayRate` (the
/// Journey `ModifyTimeRate` / `FreezeTime` fold, [`weather_day_rate`]) and
/// the live `Main.Difficulty` (`App::world_difficulty`, including the Journey
/// `_gameModeDifficultyOverride`) so the `450000/dayRate` denominator and the
/// `expertMode` term match `Main.cs:66762-66786`.
fn slime_rain_roll_at(
    world: &tr_core::World,
    ready: bool,
    day_rate: i32,
    difficulty: f32,
    rng: &mut UnifiedRandom,
) -> bool {
    let mut num3 = (450000.00000000006f64 / (day_rate.max(1) as f64)) as i32;
    if !world.downed_slime_king {
        num3 /= 2;
        // `:66768-66770`: the low-tiles skyblock arm — inside the pre-King
        // half (integer division again).
        if world.skyblock_low_tiles {
            num3 /= 5;
        }
    } else if world.hard_mode {
        num3 = (num3 as f64 * 1.5) as i32;
    }
    if !ready {
        num3 *= 5;
    }
    // `Main.expertMode => Difficulty >= GameDifficultyLevel.Expert`
    // (`Main.cs:2899`): `Difficulty` reads `_gameModeDifficultyOverride`
    // first (the Journey difficulty slider, set in
    // `UpdateCreativeGameModeOverride`, `Main.cs:17571-17577`), then
    // GameMode 1 -> Expert / 2 -> Master (`:2912-2919`), then the
    // `getGoodWorld` +1 (`:2920-2923`) — all folded into
    // `App::world_difficulty()`.
    let expert = difficulty >= 2.0;
    (ready || expert) && num3 > 0 && rng.next_max(num3) == 0
}

/// `Main.StopSlimeRain()` (`Main.cs:66623-66656`): the single-player arm —
/// the flag down, the clock set to the negative cooldown
/// `-Next(3024, 6048) * 100` (`:66641`, it climbs back to zero in the tick's
/// slime clock), and the announcement armed (`slimeWarningTime =
/// slimeWarningDelay`, `:66647`). The kill counter is NOT cleared here — the
/// C# only resets it in `StartSlimeRain`. A no-op when the rain is already
/// down (`:66625-66628`), so the guard draws nothing.
pub(crate) fn stop_slime_rain(world: &mut tr_core::World, rng: &mut UnifiedRandom) {
    if !world.slime_rain {
        return;
    }
    world.slime_rain_time = -(rng.next_range(3024, 6048) as f64) * 100.0;
    world.slime_rain = false;
    world.slime_warning_time = SLIME_WARNING_DELAY;
}

/// `Main.slimeWarningDelay` (`Main.cs:1152`'s `420`).
pub(crate) const SLIME_WARNING_DELAY: i32 = 420;

/// `Main.UpdateSlimeRainWarning` (`Main.cs:67345-67363`): the 420-tick
/// countdown after a start/stop, then the announcement — `Lang.gen[74]`
/// ("Slime is falling from the sky!") while the rain clock is still
/// positive, `Lang.gen[75]` once it has gone negative. Returns the message
/// key to broadcast, if the countdown just expired.
pub(crate) fn update_slime_rain_warning(world: &mut tr_core::World) -> Option<&'static str> {
    if world.slime_warning_time <= 0 {
        return None;
    }
    world.slime_warning_time -= 1;
    if world.slime_warning_time > 0 {
        return None;
    }
    Some(if world.slime_rain_time > 0.0 {
        "LegacyWorldGen.74"
    } else {
        "LegacyWorldGen.75"
    })
}

/// `StartSlimeRain` (`Main.cs:66578-66621`) — the single-player arm the
/// port models: the `remixWorld`/`isThereAWorldSurface`/already-raining/
/// `Main.raining` gates (`:66582`, `:66599-66604`), the `slimeRainTime <= 0`
/// re-arm to `Next(32400, 54000)` (`:66601-66604`), the flag + the kill
/// counter reset and the announcement arm. `announce` is the C# optional
/// parameter (`:66578`'s `bool announce = true`): the 420-tick warning arms
/// only inside `if (announce)` (`:66610-66618`), so the save-load path's
/// `Main.StartSlimeRain(announce: false)` (`WorldFile.cs:783-786`) must not
/// re-announce a mid-rain save (`a20-s11-2`). Returns whether the rain
/// started.
pub(crate) fn start_slime_rain_announce(
    world: &mut tr_core::World,
    raining: bool,
    announce: bool,
    rng: &mut UnifiedRandom,
) -> bool {
    if world.slime_rain {
        return false;
    }
    // `Main.remixWorld || !Main.isThereAWorldSurface` (`:66580`): W4-f39
    // (folded, final phase) — the remix seed refuses outright, and
    // `isThereAWorldSurface` is `worldSurface > 50.0` (`Main.cs:2998`),
    // EXCLUSIVE — the earlier `<= 0.0` check let a 1..50-tile surface
    // through.
    if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) || world.world_surface <= 50.0 {
        return false;
    }
    if raining {
        return false;
    }
    // `:66601-66604`: re-arm only from a spent clock — a running duration or
    // a live cooldown keeps its value (`StartSlimeRain(announce: false)` from
    // the save/network path relies on that).
    if world.slime_rain_time <= 0.0 {
        world.slime_rain_time = rng.next_range(32400, 54000) as f64;
    }
    world.slime_rain = true;
    world.slime_rain_kills = 0;
    // `:66610-66613`: the announcement arm — inside `if (announce)` only.
    if announce {
        world.slime_warning_time = SLIME_WARNING_DELAY;
    }
    true
}

/// The `announce: true` default of [`start_slime_rain_announce`] — the
/// morning roll's call (`Main.cs:66784`'s `StartSlimeRain()`).
pub(crate) fn start_slime_rain(
    world: &mut tr_core::World,
    raining: bool,
    rng: &mut UnifiedRandom,
) -> bool {
    start_slime_rain_announce(world, raining, true, rng)
}

/// `Main.cs:66959-66976`'s midnight-crossing arm: the instantaneous
/// `num4 < 16200 && time >= 16200` crossing while raining, the
/// `!downedDeerclops || Next(4) == 0` repeat roll (`:66964` — the first
/// encounter is guaranteed and draws nothing; afterwards one `Next(4)`
/// draw, 1-in-4; the pre-P2 arm had this polarity flipped and now resolves
/// toward the C#), and the player gates in the C# order:
/// `!dead`, `!(position.Y >= worldSurface*16)`, `ZoneSnow`,
/// `townNPCs <= 0`, `(statLifeMax2 >= 200 || statDefense >= 9)`,
/// `CanSpawnEnemiesNear`, `!AnyDanger` (`:66969`). E3-7: the town count is
/// `Player.townNPCs` (`Player.cs:16692` = `SceneMetrics.TownNPCCount`), the
/// life threshold is the EFFECTIVE `stat_life_max2` (Lifeforce raises it),
/// and the two NPC scans are `world_sim::npcs` helpers.
pub(crate) fn deerclops_roll(
    world: &tr_core::World,
    player: Option<&crate::player::Player>,
    zone_snow: bool,
    town_npcs: i32,
    can_spawn_enemies: bool,
    any_danger: bool,
    rng: &mut UnifiedRandom,
) -> bool {
    if world.downed_deerclops && rng.next_max(4) != 0 {
        return false;
    }
    let Some(p) = player else {
        return false;
    };
    if p.dead
        || p.y >= (world.world_surface * 16.0) as f32
        || !zone_snow
        || town_npcs > 0
        || !(p.stat_life_max2 >= 200 || p.stat_defense >= 9)
        || !can_spawn_enemies
        || any_danger
    {
        return false;
    }
    true
}

/// `NPC.SpawnOnPlayer(plr, 668)` (`Main.cs:66971`) → `NPC.SpawnBoss`
/// (`NPC.cs:81640-81693`): 668 is not one of the 245/370/398 special arms, so
/// the generic 500×50 `Main.rand` candidate scan (`NPC.cs:81542-81611`,
/// `spawner::spawn_on_player_tile`) picks the ground tile `(num10, num11)` from
/// `GetSpawnArea` and `SpawnBoss` places the boss at `(num10*16 + 8,
/// num11*16)` — `NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81749`), top-left
/// `(sx*16 + 8 - w*0.5, sy*16 - h)` — or spawns nothing when every candidate
/// refuses (`flag` stays false). The scan rides the `UpdateTime` stream
/// (`SpawnOnPlayer` runs inside `Main.UpdateTime`); on a found tile
/// `NewNPC`'s For-the-Worthy roll (`NPC.cs:81731-81741`) draws one
/// `Main.rand.Next(3)` afterwards. `SpawnBoss` passes the summoning player as
/// `target` (`NPC.cs:81655`, `:81760`), marks the host spawn for syncing
/// (`spawnNeedsSyncing`, `Main.netMode == 2` only, `:81762-81765` — the port's
/// `net_update`), scales `timeLeft` by 20 (`:81665`) and broadcasts
/// `Announcement.HasAwoken` (`:81682`, 668 is not in the silent switch list).
pub(crate) fn spawn_deerclops(app: &mut App, player: Option<(f32, f32)>) {
    // `Main.player[plr]` must exist (the C# loop's `player.active` gate).
    if player.is_none() || app.player.is_none() {
        return;
    }
    let (pcx, pcy, px, py, life_max, luck) = {
        let Some(p) = app.player.as_ref() else {
            return;
        };
        let (pcx, pcy) = p.center();
        (pcx, pcy, p.x, p.y, p.max_hp, p.luck())
    };
    // `Main.player[0..255]`'s active slots for `CheckNotSpawningOnScreen`
    // (`NPC.cs:5456-5467`): the local player plus the live remote peers.
    let dual = app
        .world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    // A5-C0617 / `NPC.cs:81553` -> `Spawner.GetSpawnArea(Main.player[plr],
    // ...)` (`NPC.cs:932-968`): the live summoner inputs — held item 1254
    // (Sniper Rifle) / 1299 (Binoculars), `player.scope`, the dual-dungeons
    // micro seed and the `ZoneOverworldHeight`/`ZoneSkyHeight` bands — pick
    // the spawn/safe rects whose ranges feed `Next(left, right)` / `Next(top,
    // bottom)`. `Default` would silently run the bare base rects.
    let area_inputs = match app.player.as_ref() {
        Some(p) => crate::spawner::SpawnAreaInputs {
            selected_item: p.held_item_kind,
            scope: p.scope,
            dual_dungeons_seed: dual,
            zone_overworld_height: app.scene_metrics.zone_overworld_height,
            zone_sky_height: app.scene_metrics.zone_sky_height,
        },
        None => crate::spawner::SpawnAreaInputs::default(),
    };
    let mut screen_players: Vec<crate::spawner::ScreenPlayer> = Vec::new();
    if let Some(p) = app.player.as_ref() {
        screen_players.push(crate::spawner::ScreenPlayer {
            center: p.center(),
            inside_unbreakable_walls: dual && app.scene_metrics.inside_unbreakable_walls,
        });
    }
    let mut ids: Vec<u32> = app.remote_players.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        let peer = &app.remote_players[&id];
        // `NPC.cs:5456-5467`: `Main.player[i].Center` reads the live
        // width/height (`PlayerNet::hitbox`, C1064).
        let (_, _, pw, ph) = peer.hitbox();
        let center = (
            peer.x + pw as f32 * 0.5,
            peer.y + ph as f32 * 0.5,
        );
        screen_players.push(crate::spawner::ScreenPlayer {
            center,
            inside_unbreakable_walls: dual
                && tr_core::scene::inside_unbreakable_walls(
                    &app.world,
                    (center.0 / tr_core::TILE_PX) as i32,
                    (center.1 / tr_core::TILE_PX) as i32,
                ),
        });
    }
    let get_good_world = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let tile = {
        let ctx = crate::spawner::SpawnContext {
            world: &app.world,
            player_center: (pcx, pcy),
            player_pos: (px, py),
            nearby_active_npcs: 0.0,
            town_npcs: 0,
            active_players: 1,
            screen_players: &screen_players,
            day_time: app.world.day_time,
            player_life_max: life_max,
            luck,
            flags: crate::spawner::SpawnFlags::default(),
            bound_goblin_ok: false,
            bound_wizard_ok: false,
            bound_mech_ok: false,
            invaders: false,
            downed_golem: false,
            downed_martians: false,
            invasion_type: 0,
            invasion_summoner_alive: false,
            invasion_captain_alive: false,
            invasion_walker_alive: false,
            invasion_saucer_alive: false,
            invasion_progress_30: false,
            invasion_size: 0,
            invasion_size_start: 0,
            any_danger: false,
            probe_exists: false,
            wyvern_exists: false,
            sky_behind_player: false,
            moon_boss_cap_count: 0.0,
            moon_npc_counts: &[],
            downed_boss1: app.world.downed_eoc,
            sandstorm_happening: app.sandstorm.happening,
            area_inputs,
            chum_rects: &[],
            spike_ball_rects: &[],
        };
        let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
        crate::spawner::spawn_on_player_tile(&ctx, &mut *rng, 668).map(|(sx, sy)| {
            // `NPC.NewNPC`'s For-the-Worthy roll (`NPC.cs:81731-81741`): one
            // `Main.rand.Next(3)` once the slot resolved.
            if get_good_world {
                let _ = rng.next_max(3);
            }
            (sx, sy)
        })
    };
    let Some((sx, sy)) = tile else {
        return;
    };
    let (w, h) = crate::npc::NpcKind::Deerclops.size();
    let mut d = crate::npc::Npc::new(
        crate::npc::NpcKind::Deerclops,
        sx as f32 * tr_core::TILE_PX + 8.0 - w * 0.5,
        sy as f32 * tr_core::TILE_PX - h,
        1,
        0.0,
    );
    d.hp = d.max_hp;
    // `NPC.NewNPC`'s `Target` is `targetPlayerIndex` (`NPC.cs:81655`,
    // `:81760`); the port's local player is slot 0.
    d.target = 0;
    // `spawnNeedsSyncing` only when `Main.netMode == 2` (`NPC.cs:81762-81765`).
    d.net_update = matches!(app.net, crate::app::NetRole::Host(_));
    // A5-C0618 / `NPC.cs:81742-81773`: `NPC.NewNPC` -> `GetAvailableNPCSlot`
    // appends while fewer than 200 live rows exist, else overwrites the first
    // `CanBeReplacedByOtherNPCs` row, else returns `Main.maxNPCs`. `SpawnBoss`
    // (`:81657-81660`) returns on that miss BEFORE `timeLeft *= 20` and the
    // `Announcement.HasAwoken` broadcast — so only a placed Deerclops gets the
    // tail (`:81665`, `:81682`).
    d.despawn_timer = 937 * 20; // `NPC.cs:81751` × `:81665`.
    if !crate::npc::place_new_npc(&mut app.npcs, d) {
        return;
    }
    if let Some((text, color)) = crate::spawner::boss_awoken_text(668) {
        crate::chat::broadcast_death_text(&mut app.chat, &text, color);
    }
}

/// `Main.cs:66855-66864`'s day-rate roll shape: `num6 = (int)(27000 /
/// dayRate)` and `Main.rand.Next(num6 * 4) == 0` — one `Next(num6*4)` draw
/// per tick over the first half of the day.
#[cfg(test)]
pub(crate) fn travel_visit_roll(world: &tr_core::World, rng: &mut UnifiedRandom) -> bool {
    travel_visit_roll_at(world.day_rate(), rng)
}

/// `travel_visit_roll` fed the caller's effective `Main.dayRate` (the
/// Journey `ModifyTimeRate` / `FreezeTime` fold, [`weather_day_rate`]) so the
/// `27000/dayRate` denominator matches `Main.cs:66855-66864`.
fn travel_visit_roll_at(day_rate: i32, rng: &mut UnifiedRandom) -> bool {
    let num6 = (27000.0 / (day_rate.max(1) as f64)) as i32;
    rng.next_max(num6 * 4) == 0
}

/// `Main.cs:66869`'s resident count: `npc[j].townNPC && type != 37 &&
/// type != 453`. The port's `is_town_resident` is the `townNPC` flag — the
/// Old Man (37) carries it and is excluded here; the Skeleton Merchant (453)
/// never carries it.
fn travel_residents(npcs: &[crate::npc::Npc]) -> usize {
    npcs.iter()
        .filter(|n| {
            n.hp > 0 && n.kind.is_town_resident() && n.kind != crate::npc::NpcKind::OldMan
        })
        .count()
}

/// `NPC.sWidth`/`sHeight` (`NPC.cs:6798-6800`): the 1920×1200 design box the
/// town safe range is measured from.
const NPC_S_WIDTH: i32 = 1920;
const NPC_S_HEIGHT: i32 = 1200;

/// `WorldGen.PlayerLOS`'s player roster (`WorldGen.cs:70200-70205`): the
/// local slot plus every connected peer (`remote_players` membership is
/// `Main.player[i].active`). Peers use their live [`PlayerNet::hitbox`]
/// width/height — the mount `PlayerSize` override / height boost — because the
/// C# reads the live `Main.player[i].width/height` (C1064).
fn player_los_roster(
    player: Option<&crate::player::Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    local_id: u32,
) -> Vec<(bool, f32, f32, f32, f32)> {
    let mut players: Vec<(bool, f32, f32, f32, f32)> = Vec::with_capacity(1 + peers.len());
    if let Some(p) = player {
        players.push((true, p.x, p.y, p.width, p.height));
    }
    for (&id, p) in peers.iter() {
        if id == local_id {
            continue;
        }
        let (_, _, w, h) = p.hitbox();
        players.push((true, p.x, p.y, w as f32, h as f32));
    }
    players
}

/// `WorldGen.cs:6326`'s meteor spawn-protection rectangle for one player:
/// origin `(int)(center.X - NPC.sWidth/2 - safeRangeX)`,
/// `(int)(center.Y - NPC.sHeight/2 - safeRangeY)`, size
/// `NPC.sWidth + 2*safeRangeX` x `NPC.sHeight + 2*safeRangeY`.
fn meteor_safe_box(cx: f32, cy: f32, safe_x: i32, safe_y: i32) -> [f32; 4] {
    let left = (cx - NPC_S_WIDTH as f32 * 0.5 - safe_x as f32) as i32 as f32;
    let top = (cy - NPC_S_HEIGHT as f32 * 0.5 - safe_y as f32) as i32 as f32;
    [
        left,
        top,
        (NPC_S_WIDTH + safe_x * 2) as f32,
        (NPC_S_HEIGHT + safe_y * 2) as f32,
    ]
}

/// `WorldGen.meteor`'s `Main.player[0..255]` protection boxes
/// (`WorldGen.cs:6322-6332`): every active player — local plus connected
/// peers — with the STATIC `NPC.safeRangeX/Y` (`spawner::last_safe_range`,
/// C1061) and the peer's live hitbox centre/width/height (C1064).
fn meteor_player_boxes(app: &App) -> Vec<[f32; 4]> {
    let (safe_x, safe_y) = crate::spawner::last_safe_range();
    let mut players: Vec<[f32; 4]> = Vec::with_capacity(1 + app.remote_players.len());
    if let Some(p) = app.player.as_ref() {
        let (cx, cy) = p.center();
        players.push(meteor_safe_box(cx, cy, safe_x, safe_y));
    }
    for (&id, peer) in app.remote_players.iter() {
        if id == app.local_id {
            continue;
        }
        let (_, _, w, h) = peer.hitbox();
        let cx = peer.x + w as f32 * 0.5;
        let cy = peer.y + h as f32 * 0.5;
        players.push(meteor_safe_box(cx, cy, safe_x, safe_y));
    }
    players
}

/// The `NPC.safeRangeX/Y` pair `GetSpawnArea` computes (`NPC.cs:932-968`,
/// set at `:936-937`/`:959-960`): the base `(int)((sWidth/16)*0.52)` /
/// `(int)((sHeight/16)*0.52)` (62 × 39) inflated while a Sniper Rifle (1254)
/// or Binoculars (1299) is held OR the player is scoped (`player.scope`):
/// `num3` is 1.25 for Sniper + scope, 1.5 for Sniper or Binoculars (with or
/// without scope), 2.0 for scope alone. `None` yields the bare base.
#[cfg(test)]
fn merchant_safe_range(player: Option<&crate::player::Player>) -> (i32, i32) {
    crate::spawner::safe_range_for(player)
}

/// The `WorldGen.cs:4925`/`:5070`/`:5141`/`:5278`/`:5403`/`:5444` merchant
/// safe box around the `(tx, ty)` centre tile: `tx*16 + 8 - sWidth/2 -
/// safeRangeX`, `ty*16 + 8 - sHeight/2 - safeRangeY`, width `sWidth +
/// safeRangeX*2`, height `sHeight + safeRangeY*2`.
fn merchant_safe_box(tx: i32, ty: i32, safe_x: i32, safe_y: i32) -> (i32, i32, i32, i32) {
    (
        tx * 16 + 8 - NPC_S_WIDTH / 2 - safe_x,
        ty * 16 + 8 - NPC_S_HEIGHT / 2 - safe_y,
        NPC_S_WIDTH + safe_x * 2,
        NPC_S_HEIGHT + safe_y * 2,
    )
}

/// `new Rectangle((int)player.position.X, (int)player.position.Y,
/// player.width, player.height).Intersects(box)` (`WorldGen.cs:4928`/`:5281`):
/// the live player hitbox (mounts resize `player.width`/`player.height`,
/// `tile_entities.rs:15-19`, int-truncated) against the merchant safe box.
fn player_overlaps_safe_box(
    player: &crate::player::Player,
    safe_box: (i32, i32, i32, i32),
) -> bool {
    let (bx, by, bw, bh) = safe_box;
    let px = player.x as i32;
    let py = player.y as i32;
    let pw = player.width as i32;
    let ph = player.height as i32;
    px < bx + bw && bx < px + pw && py < by + bh && by < py + ph
}

/// The `for (int j = 0; j < 255; j++)` / `for (int num13 = 0; num13 < 255;
/// num13++)` overlap loops (`WorldGen.cs:4926-4933`/`:5279-5286`): every
/// ACTIVE player's live hitbox vetoes the box — the local player plus each
/// connected remote peer. `remote_players` membership IS `Main.player[j].active`
/// (removed only on disconnect/leave), so a dead peer still blocks like the C#
/// (which checks only `active`, not life — C1062); the live hitbox of a peer
/// includes its synced mount size (C1064).
fn any_player_overlaps_safe_box(
    player: Option<&crate::player::Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    safe_box: (i32, i32, i32, i32),
) -> bool {
    if player.is_some_and(|p| player_overlaps_safe_box(p, safe_box)) {
        return true;
    }
    let (bx, by, bw, bh) = safe_box;
    peers.values().any(|peer| {
        let (px, py, pw, ph) = peer.hitbox();
        px < bx + bw && bx < px + pw && py < by + bh && by < py + ph
    })
}

/// `WorldGen.cs:5269`'s floor test of `SpawnTravelNPC`'s surface scan:
/// `!Main.tile[num7, num8].nactive() || !Main.tileSolid[type]` continues the
/// walk. `nactive()` is `active() && !inActive` (`Tile.cs:240-246`), so an
/// actuated tile is not a standable floor (the roofline walks at
/// `WorldGen.cs:5061`/`:5435` read the same predicate).
fn travel_floor_solid(world: &tr_core::World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind)
    })
}

/// `WorldGen.SpawnTravelNPC` (`WorldGen.cs:5159-5315`): the merchant's
/// arrival — the gates, the stock regeneration, the home pick and the
/// surface scan. `difficulty` is the live `Main.Difficulty`
/// (`App::world_difficulty`), the `Main.expertMode` input of the stock's
/// `Chest.cs:1295-1298` roll.
pub(crate) fn spawn_travel_npc(
    world: &mut tr_core::World,
    npcs: &mut Vec<crate::npc::Npc>,
    town_rooms: &crate::town::TownRooms,
    rng: &mut UnifiedRandom,
    player: Option<&crate::player::Player>,
    chat: &mut crate::chat::ChatMonitor,
    difficulty: f32,
) {
    let peers = std::collections::HashMap::new();
    spawn_travel_npc_with_players(
        world,
        npcs,
        town_rooms,
        rng,
        player,
        &peers,
        chat,
        difficulty,
        None,
        false,
    );
}

/// The host-aware arm: the `Main.player[0..255]` active set is the local
/// player plus the live `RemotePlayers` peers (`WorldGen.cs:5279-5286`).
/// `server`/`is_client` carry the `ChatHelper.BroadcastChatMessage` fan-out
/// (A09-0204).
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_travel_npc_with_players(
    world: &mut tr_core::World,
    npcs: &mut Vec<crate::npc::Npc>,
    town_rooms: &crate::town::TownRooms,
    rng: &mut UnifiedRandom,
    player: Option<&crate::player::Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    chat: &mut crate::chat::ChatMonitor,
    difficulty: f32,
    server: Option<&crate::net::Server>,
    is_client: bool,
) {
    // `:5161-5164`'s gates: the eclipse, the daylight, and an invasion that
    // has actually started (`invasionDelay == 0 && invasionSize > 0`).
    // W4-d122 fifth round: `Main.eclipse` IS ported (`World.eclipse`, the
    // Steampunker/Cyborg shop gates read it) — the spawn refuses under it
    // like the C# (was a constants-off gap).
    if world.eclipse
        || !world.day_time
        || (world.invasion_type > 0 && world.invasion_delay == 0 && world.invasion_size > 0)
    {
        return;
    }
    // `:5165-5171`'s single-merchant early return (`Main.npc[i].active && type == 368`).
    if npcs
        .iter()
        .any(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::TravellingMerchant)
    {
        return;
    }
    // `:5172-5173`: `Chest.SetupTravelShop()` then `NetMessage.SendTravelShop(-1)`.
    // The expert roll (`Chest.cs:1295-1298`) reads `Main.expertMode` =
    // `Main.Difficulty >= 2` (`Main.cs:2899`), which the caller resolves from
    // the live App (`App::world_difficulty`, including the Journey override).
    // The `72 TravelShop` broadcast is queued on the world
    // (`travel_shop_sync_pending`) and drained by `net_tick`'s host arm.
    let luck = player.map_or(0.0, |p| p.luck());
    world.travel_shop =
        crate::shop::setup_travel_shop_with_difficulty(world, difficulty, luck, rng);
    world.travel_shop_sync_pending = true;
    // `:5175-5187` (`WorldGen.cs:5181`): the anchored homes of the resident
    // town NPCs (the port carries the home on `Npc.home`) —
    // `nPC.townNPC && nPC.type != 37 && !nPC.homeless`: the Old Man (37) is
    // excluded. A03-0001: `!homeless` is the gate (a homeless NPC's stale
    // home pair must not anchor the pick); a missing pair is `(-1, -1)`.
    let mut homes: Vec<(usize, (i32, i32))> = npcs
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            n.hp > 0
                && n.kind.is_town_resident()
                && n.kind != crate::npc::NpcKind::OldMan
                && !n.homeless
        })
        .map(|(i, n)| (i, n.home.unwrap_or((-1, -1))))
        .collect();
    // `:5188-5204` (`WorldGen.cs:5193`): with no resident housed, the
    // homeless town NPCs that own a room anywhere — `TownManager.HasRoom(nPC2.type,
    // out roomPosition)` (`WorldGen.cs:5196`), the port's room registry
    // (`a20-s11-4`). The old scan re-derived a home with `quick_find_home`,
    // which scores a fresh room instead of reading the saved one. The C# also
    // excludes the Old Man (37) here.
    if homes.is_empty() {
        for (i, n) in npcs.iter().enumerate() {
            if n.hp <= 0
                || !n.kind.is_town_resident()
                || n.kind == crate::npc::NpcKind::OldMan
            {
                continue;
            }
            if let Some(h) = town_rooms.has_room(n.kind.net_id()) {
                homes.push((i, h));
            }
        }
    }
    if homes.is_empty() {
        return;
    }
    // `Main.rand.Next(num)` over the anchored homes (`WorldGen.cs:5209`).
    let pick = rng.next_max(homes.len() as i32) as usize;
    let (_, (home_x, home_y)) = homes[pick];
    let mut best_x = home_x;
    let best_y = home_y;
    // `:5214-5226` (W5-NPC-ACTIVE — review deep_ws_npcs #8): the
    // `SpawnHomelessNPC` roofline walk is the SAME shape as `SpawnTravelNPC`:
    // continue while the FLOOR cell is `SolidTile || tileSolidTop` and the
    // three cells above are each `!active || !tileSolid || tileSolidTop`.
    // The branch's inline `solid(x, y-1..3)` OR-chain was inverted; reuse the
    // already-correct `town_spawn::roofline_span` (zero draws).
    let (min_x, max_x) = crate::town_spawn::roofline_span(world, best_x, best_y);
    // `:5227-5243`: the 30-attempt pick inside that span — the first 20
    // attempts reject the ±1 band around the home tile, the last 10 accept
    // anything but the exact home tile.
    for attempt in 0..30 {
        let roll = rng.next_range(min_x, max_x + 1);
        if attempt < 20 {
            if roll < best_x - 1 || roll > best_x + 1 {
                best_x = roll;
                break;
            }
        } else if roll != best_x {
            best_x = roll;
            break;
        }
    }
    // `:5244-5300`: the surface scan — only when the home sits above the
    // surface line; the scan steps outward from the home row and picks the
    // first clear spot with no player in the box. The `NPC.safeRangeX/Y`
    // statics (`:5278`) are the pair `GetSpawnArea` last computed (not a
    // live recompute from the current hotbar).
    let (safe_x, safe_y) = crate::spawner::last_safe_range();
    let mut spawn_x = best_x;
    let mut spawn_y = best_y;
    let mut found = false;
    if !found && (spawn_y as f64) <= world.world_surface {
        for n in 20..500 {
            for side in 0..2 {
                let cand_x = if side != 0 {
                    best_x - n * 2
                } else {
                    best_x + n * 2
                };
                // `:5253-5254`: `num7` is assigned before the in-bounds check, so
                // the failure path spawns at the last attempted column.
                spawn_x = cand_x;
                if cand_x <= 10 || cand_x >= world.width as i32 - 10 {
                    continue;
                }
                let top = (best_y - n).max(10);
                let bottom = ((best_y + n) as f64).min(world.world_surface) as i32;
                let mut y = top;
                while y < bottom {
                    spawn_y = y;
                    if !travel_floor_solid(world, cand_x, y) {
                        y += 1;
                        continue;
                    }
                    let liquid = (0..3).any(|k| {
                        world
                            .tile(cand_x, y - 1 - k)
                            .is_some_and(|t| t.liquid > 0)
                    });
                    // `:5273` — the C# also breaks on
                    // `Collision.SolidTiles(num7-1, num7+1, num8-3, num8-1)`
                    // (the branch-only liquid test missed it).
                    if liquid
                        || tr_core::tree::solid_tiles(
                            world,
                            cand_x - 1,
                            cand_x + 1,
                            y - 3,
                            y - 1,
                        )
                    {
                        break;
                    }
                    // `:5269-5286`: reject the spot when any active player
                    // overlaps the safe box, then stop the column walk
                    // (`flag = false` + the unconditional `break`, `:5287`);
                    // the x scan continues.
                    let safe_box = merchant_safe_box(cand_x, y, safe_x, safe_y);
                    if any_player_overlaps_safe_box(player, peers, safe_box) {
                        break;
                    }
                    found = true;
                    spawn_x = cand_x;
                    break;
                }
                if found {
                    break;
                }
            }
            if found {
                break;
            }
        }
    }
    // `:5301-5314`: the spawn, the home tiles, `homeless` and the facing.
    let direction = if spawn_x < best_x {
        1
    } else if spawn_x > best_x {
        -1
    } else {
        1
    };
    // `WorldGen.cs:5301` → `NPC.NewNPC(..., num7 * 16, num8 * 16, 368, 1)`:
    // `NPC.NewNPC` sets `Bottom = (X, Y)` (`NPC.cs:81749`, `Entity.cs:130`),
    // so the top-left is `(num7*16 - 9, num8*16 - 40)` (size 18×40,
    // `NPC.cs:13717-13718`) — bottom-centre, the same convention as
    // `world_sim/town_spawn.rs:503-512` / `world_sim/npcs.rs:1147`.
    // `WorldGen.cs:5313`: `netUpdate = true`.
    let (w, h) = crate::npc::NpcKind::TravellingMerchant.size();
    let mut m = crate::npc::Npc::new(
        crate::npc::NpcKind::TravellingMerchant,
        spawn_x as f32 * tr_core::TILE_PX - w * 0.5,
        spawn_y as f32 * tr_core::TILE_PX - h,
        direction,
        0.0,
    );
    m.hp = m.max_hp;
    m.net_update = true;
    // `:5302-5304`: the C# writes `homeTileX/Y = bestX/bestY` and then
    // `homeless = true`. The port folds `NPC.homeless` into `home == None`
    // (`npc.rs`), so the merchant is stored homeless; the raw home pair
    // survives on `home_anchor` (A02-0065; read by `find_good_resting_spot`,
    // the walk prediction's home band, flag23 and the `:53909` stamp gate).
    m.home = None;
    m.home_anchor = Some((best_x, best_y)); // `:5302-5303`
    m.homeless = true; // `:5304`
    // `NPC.NewNPC` → `GiveTownUniqueDataToNPCsThatNeedIt` (`NPC.cs:81748`,
    // `:81823-81827`): the merchant names himself from
    // `TravelingMerchantNames` — a legacy profile (`TownNPCProfiles.cs:133-136`),
    // variation 0. `SpawnTravelNPC` runs inside `Main.UpdateTime`
    // (`Main.cs:66876`), where `WorldGen.genRand` aliases `Main.rand`
    // (`WorldGen.cs:4349`) = the active UpdateTime stream, so BOTH name draws
    // ride `rng` (single stream; `world.frame_rng` untouched — the same shape
    // as `town_arrival_pets.rs:680`).
    // `NPC.NewNPC`'s For-the-Worthy roll (`NPC.cs:81731-81741`): one
    // `Main.rand.Next(3)` on the UpdateTime stream, BEFORE
    // `GiveTownUniqueDataToNPCsThatNeedIt`'s name draws (`:81748`).
    if world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        let _ = rng.next_max(3);
    }
    crate::town_arrival_pets::spawn_town_tail_unique_data(&mut m, false, rng);
    // A5-C0618 / `WorldGen.cs:5301` -> `NPC.NewNPC` -> `GetAvailableNPCSlot`
    // (`NPC.cs:81742-81773`): append below 200 live rows, else overwrite the
    // first `CanBeReplacedByOtherNPCs` row; with no slot the NPC (and its
    // `Announcement.HasArrived` broadcast, `WorldGen.cs:5314`) never happens.
    let wire = crate::chat::WireText::key(
        "Announcement.HasArrived",
        vec![crate::world_sim::npcs::full_net_name_wire(&m)],
    );
    if !crate::npc::place_new_npc(npcs, m) {
        return;
    }
    // `:5314`: `ChatHelper.BroadcastChatMessage(NetworkText.FromKey(
    // "Announcement.HasArrived", Main.npc[num14].GetFullNetName()),
    // ChatColors.NPCTravel)` — keyed host fan-out (A09-0204).
    crate::chat::broadcast_world_wire(chat, server, is_client, &wire, crate::chat::COLOR_NPC_TRAVEL);
}

/// `WorldGen.UnspawnTravelNPC` (`WorldGen.cs:4907-4941`): the merchant leaves
/// at night once no player stands in his box — the safe-range rect around his
/// centre tile.
pub(crate) fn unspawn_travel_npc(
    npcs: &mut Vec<crate::npc::Npc>,
    player: Option<&crate::player::Player>,
    chat: &mut crate::chat::ChatMonitor,
) {
    let peers = std::collections::HashMap::new();
    unspawn_travel_npc_with_players(npcs, player, &peers, chat, None, false);
}

/// The host-aware arm: the `Main.player[0..255]` active set is the local
/// player plus the live `RemotePlayers` peers (`WorldGen.cs:4926-4933`).
/// `server`/`is_client` carry the `ChatHelper.BroadcastChatMessage` fan-out
/// (A09-0204).
pub(crate) fn unspawn_travel_npc_with_players(
    npcs: &mut Vec<crate::npc::Npc>,
    player: Option<&crate::player::Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    chat: &mut crate::chat::ChatMonitor,
    server: Option<&crate::net::Server>,
    is_client: bool,
) {
    // `WorldGen.cs:4910-4917`: the first ACTIVE merchant (`npc.active && type == 368`).
    let Some(idx) = npcs
        .iter()
        .position(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::TravellingMerchant)
    else {
        return;
    };
    let n = &npcs[idx];
    let (cx, cy) = n.center();
    let tx = (cx / tr_core::TILE_PX) as i32;
    let ty = (cy / tr_core::TILE_PX) as i32;
    // `NPC.safeRangeX/Y` (`NPC.cs:932-968`, set at `:936-937`/`:959-960`)
    // over the 1920×1200 design box: the statics hold the last pair
    // `GetSpawnArea` computed (not a live recompute from the current hotbar).
    let (safe_x, safe_y) = crate::spawner::last_safe_range();
    let safe_box = merchant_safe_box(tx, ty, safe_x, safe_y);
    if any_player_overlaps_safe_box(player, peers, safe_box) {
        return;
    }
    // `:4936`: `Lang.misc[35]` ("{0} has departed!", `Lang.cs:487-489` →
    // `LegacyMisc.35`) with `GetFullNetName`, in `ChatColors.NPCTravel` —
    // the broadcast runs BEFORE the deactivation (`:4937-4938`), and A09-0204
    // carries the keyed `NetworkText.FromKey(Lang.misc[35].Key, fullNetName)`
    // to the host's clients.
    let wire = crate::chat::WireText::key(
        "LegacyMisc.35",
        vec![crate::world_sim::npcs::full_net_name_wire(&npcs[idx])],
    );
    npcs.remove(idx);
    crate::chat::broadcast_world_wire(chat, server, is_client, &wire, crate::chat::COLOR_NPC_TRAVEL);
}


#[cfg(test)]
mod tests {
    // W4-d129 census witnesses (written-not-run, code-only lane): the
    // any_player_120_life writer boundary, its per-frame RNG-free write and
    // the 0.35 walk cap it feeds.
    #[path = "../../weather_w4_d129.rs"]
    mod weather_w4_d129;
    // W4-f39 census witnesses (written-not-run, code-only lane): the
    // UpdateTime slime-clock slots - the :66682 surface gate, the
    // clock-before-rain order, the branch-entry ladder sampling, the
    // lantern arms and the StartSlimeRain gate edges.
    #[path = "../../weather_w4_f39.rs"]
    mod weather_w4_f39;

    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::rain::Rain;

    /// One 60 Hz step, as `frame()` feeds the tick on a shot run.
    const STEP: f32 = 1.0 / 60.0;

    /// Mirror `Sandstorm.UpdateTime`'s `UpdateTime`-stream draws
    /// (`Main.cs:66803`, after the slime roll): the `Next(18000)` severity
    /// gate and, on a hit, `ChangeSeverityIntentions`' tail. scene_1509 moved
    /// the sandstorm onto the shared stream, so every tick consumes this
    /// baseline between the slime roll and the travel roll. A client skips
    /// the whole state machine and its draws (`Sandstorm.cs:34`
    /// `if (Main.netMode != 1)`; `update_time_for_net(..., is_client)`), so
    /// the twin is a non-client baseline only. A fresh sandstorm
    /// is exact for these fixtures — none lets a storm run
    /// (`windSpeedCurrent` stays below `HasSufficientWind`'s 0.6).
    fn twin_sandstorm(app: &App, twin: &mut UnifiedRandom) {
        let mut sand = tr_core::scene::Sandstorm::new();
        sand.update_time(
            weather_day_rate(app),
            twin,
            app.wind.speed_current,
            app.world.hard_mode,
        );
    }

    /// Mirror `Main.UpdateTime`'s rain start arms (`Main.cs:66726-66761`) on
    /// the shared `UpdateTime` stream: `num2 = 86400 / dayRate`
    /// (`:66728-66729`); the ×5.75 roll (`:66749`) ALWAYS draws once the
    /// `!slimeRain && !LanternsUp && !NextNightIsLanternNight` gate
    /// (`:66726`) and the `FreezeRain`/`dayRate`/`statLifeMax >= 120` flag
    /// (`:66730-66746`) open; the ×4.25 arm draws only after a miss with the
    /// LIVE `cloudBGActive >= 1f` (`:66753`); the ladybug arm only with
    /// `ladyBugRainBoost > 0` (`:66757` — every fixture here starts at 0,
    /// `Rain::with_forced`). Returns whether an arm fired (`StartRain`).
    fn twin_rain_start_arms(
        day_rate: i32,
        cloud_bg_active: f32,
        twin: &mut UnifiedRandom,
    ) -> bool {
        let num2 = 86400 / if day_rate == 0 { 1 } else { day_rate };
        if twin.next_max(((num2 as f64) * 5.75) as i32) == 0 {
            return true;
        }
        if cloud_bg_active >= 1.0
            && twin.next_max(((num2 as f64) * 4.25) as i32) == 0
        {
            return true;
        }
        false
    }

    fn arm_sandstorm(app: &mut App, time_left: i32) {
        app.sandstorm.happening = true;
        app.sandstorm.time_left = time_left;
    }

    /// A snow-biome player above the surface at `Main.time = 16199`, raining.
    /// `day_time` toggles the C# `if (!Main.dayTime)` gate (`Main.cs:66903`).
    fn deerclops_crossing_app(day_time: bool) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut big = tr_core::World::new("t".into(), 64, 200);
        for x in 0..64 {
            for y in 120..200 {
                let i = big.index(x, y);
                big.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                big.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        big.compute_column_surface();
        big.world_surface = 120.0;
        big.day_time = day_time;
        big.time = 16199.0;
        let mut player = crate::player::Player::spawn(&big);
        player.x = 30.0 * 16.0;
        player.y = 100.0 * 16.0;
        player.max_hp = 200;
        player.stat_life_max2 = 200;
        app.player = Some(player);
        app.world = big;
        app.scene_metrics.zone_snow = true;
        app.rain.arm_raining_for_test(5000, 0.8);
        app
    }

    /// The drop-sim inputs the pin-materializing ticks run under (the values
    /// only matter for the forced intensity — the spawn gates stay open).
    fn test_inputs(app: &App, day_rate: i32) -> crate::rain::RainInputs {
        crate::rain::RainInputs {
            camera: app.camera,
            screen: Vec2::new(1600.0, 900.0),
            zoom: 1.0,
            day_rate,
            wind_speed_current: app.wind.speed_current,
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

    #[test]
    fn test_DW_1_1_wind_loop_runs_before_the_sandstorm_in_one_tick() {
        // Order pin through real behavior: with `maxRaining` 0.8 the wind
        // drift (`Main.cs:60472`'s `5/9 * maxRaining` boost) lifts
        // `speed_current` across the sandstorm's 0.6 gate
        // (`Sandstorm.cs:22-25`) INSIDE this tick, so `UpdateTime` must see
        // sufficient wind and decay exactly `day_rate` — not the
        // `15 * day_rate` dead-wind penalty a sandstorm-first order would add.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.fast_forward_to_dawn = true; // day_rate 60
        app.rain = Rain::with_forced(7, Some(0.8), false); // maxRaining 0.8
        // The forced pin materializes inside `Rain::tick` — run one drop-sim
        // tick so `max_raining()` really reads 0.8.
        // A real-height probe world: `Player::solid_collision` clamps the
        // bottom scan to `height - 40` (`Collision.cs:2700-2734`), so the
        // 8x8 `flow_app` world cannot take the drop sim. The forced pin
        // itself only needs the tick, not the app's world.
        let probe_world = tr_core::World::new("flow".into(), 64, 128);
        app.rain.update(
            &probe_world,
            &test_inputs(&app, 1),
            STEP,
            None,
        );
        assert_eq!(app.rain.max_raining(), 0.8);
        app.wind.speed_current = 0.55;
        app.wind.speed_target = 0.8;
        // No windCounter walk: only the drift moves current — the freeze
        // POWER is the source now (the tick copies it into `wind.frozen`).
        app.creative_powers.set(
            crate::creative::PowerId::FreezeWind,
            crate::creative::PowerState::Toggle(true),
        );
        arm_sandstorm(&mut app, 10_000);
        update_world_tick(&mut app, STEP);
        assert!(
            app.wind.speed_current >= 0.6,
            "the drift crossed the gate inside the tick: {}",
            app.wind.speed_current
        );
        assert_eq!(
            app.sandstorm.time_left,
            10_000 - 60,
            "sufficient wind: decay = dayRate"
        );
    }

    #[test]
    fn test_DW_1_1_sandstorm_gets_the_dead_wind_penalty_at_day_rate_1() {
        // The contrast arm: at dayRate 1 the same drift stays under the gate,
        // so `UpdateTime` applies the 15×/tick penalty (`Sandstorm.cs:44-46`).
        let mut app = flow_app(None, vec![], vec![]);
        app.rain = Rain::with_forced(7, Some(0.8), false);
        // Materialize the forced pin (`Rain::tick` applies it) — see the 60×
        // test above.
        // A real-height probe world: `Player::solid_collision` clamps the
        // bottom scan to `height - 40` (`Collision.cs:2700-2734`), so the
        // 8x8 `flow_app` world cannot take the drop sim. The forced pin
        // itself only needs the tick, not the app's world.
        let probe_world = tr_core::World::new("flow".into(), 64, 128);
        app.rain.update(
            &probe_world,
            &test_inputs(&app, 1),
            STEP,
            None,
        );
        app.wind.speed_current = 0.55;
        app.wind.speed_target = 0.8;
        app.creative_powers.set(
            crate::creative::PowerId::FreezeWind,
            crate::creative::PowerState::Toggle(true),
        );
        arm_sandstorm(&mut app, 10_000);
        update_world_tick(&mut app, STEP);
        assert!(app.wind.speed_current < 0.6);
        assert_eq!(app.sandstorm.time_left, 10_000 - 1 - 15);
    }


    /// `Main.cs:66855-66864`'s day roll shape: `num6 = (int)(27000/dayRate)`
    /// and `Main.rand.Next(num6 * 4) == 0` — the fast-forward (dayRate 60)
    /// puts one hit per 1800 ticks; the seed-42 stream's 20000 draws land 14
    /// hits (the splitmix seed hunt re-pinned to the named-stream prefix,
    /// S1-A-11 P2). The afternoon refuses through the caller's gate (the
    /// DW-2.1 tick pins pin that arm).
    #[test]
    fn the_travel_merchant_roll_is_day_rate_scaled() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.fast_forward_to_dawn = true; // dayRate 60 -> num6 = 450
        let mut rng = UnifiedRandom::new(42);
        let mut hits = 0;
        for _ in 0..20_000 {
            if super::travel_visit_roll(&app.world, &mut rng) {
                hits += 1;
            }
        }
        assert_eq!(hits, 14, "the Next(1800) hit count on the seed-42 prefix");
        let mut r = UnifiedRandom::new(5);
        app.world.fast_forward_to_dawn = false;
        // a20-s12-2 — pin the dayRate-1 outcome itself instead of the
        // vacuous `|| true`: `num6 = (int)(27000/1)` and one
        // `Next(num6 * 4)` (`Main.cs:66862-66864`), so the twin advanced by
        // exactly that draw must equal the caller's stream.
        let day_rate = app.world.day_rate().max(1);
        let mut twin = UnifiedRandom::new(5);
        let want = twin.next_max((27000 / day_rate) * 4) == 0;
        let got = super::travel_visit_roll(&app.world, &mut r);
        assert_eq!(got, want, "the dayRate-1 roll is Next(num6 * 4) == 0");
        assert_eq!(r, twin, "the roll consumed exactly one Next(num6 * 4)");
        // The afternoon gate: the arm's `world.time < 27000` refuses — the
        // caller reads it, so the shape is asserted through the tick below.
    }

    /// `WorldGen.SpawnTravelNPC` (`WorldGen.cs:5159-5315`): the spawn needs a
    /// housed town-NPC anchor, regenerates the 40-slot stock and lands the
    /// merchant homeless-but-anchored with the arrival announcement; a second
    /// call is a no-op and the all-day gate holds.
    #[test]
    fn the_travelling_merchant_spawns_with_his_stock() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let mut first = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 64.0, 64.0, 1, 0.0);
        first.home = Some((4, 4));
        let mut second = crate::npc::Npc::new(crate::npc::NpcKind::Merchant, 80.0, 64.0, 1, 0.0);
        second.home = Some((5, 4));
        app.npcs.push(first);
        app.npcs.push(second);
        let mut rng = UnifiedRandom::new(12345);
        let difficulty = app.world_difficulty();
        super::spawn_travel_npc(
            &mut app.world,
            &mut app.npcs,
            &app.town_rooms,
            &mut rng,
            app.player.as_ref(),
            &mut app.chat,
            difficulty,
        );
        assert!(
            app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::TravellingMerchant),
            "the merchant arrives"
        );
        // The stock: the generated 40 slots (a non-zero run, no duplicates).
        let stock: Vec<u16> = app.world.travel_shop.iter().copied().filter(|v| *v != 0).collect();
        assert!(!stock.is_empty(), "the stock is generated");
        for (i, id) in stock.iter().enumerate() {
            assert!(!stock[i + 1..].contains(id), "no duplicate {id}");
        }
        // The arrival announcement — `Announcement.HasArrived` with the
        // merchant's FULL name ("X the Travelling Merchant", `Game.NPCTitle`)
        // in `ChatColors.NPCTravel` (`WorldGen.cs:5314`).
        let merchant = app
            .npcs
            .iter()
            .find(|n| n.kind == crate::npc::NpcKind::TravellingMerchant)
            .unwrap();
        // c2923 — `WorldGen.cs:5301` → `NPC.NewNPC` sets `Bottom = (num7*16,
        // num8*16)` (`NPC.cs:81749`, `Entity.cs:130`) and `netUpdate = true`
        // (`WorldGen.cs:5313`): the 18×40 merchant (`NPC.cs:13717-13718`)
        // sits at top-left `(num7*16 - 9, num8*16 - 40)`, so its bottom-centre
        // X and bottom Y land on tile edges, not 9/40 px past them.
        let (w, h) = crate::npc::NpcKind::TravellingMerchant.size();
        assert_eq!((w, h), (18.0, 40.0), "`NPC.cs:13717-13718`");
        let bottom_x = merchant.x + w * 0.5;
        let bottom_y = merchant.y + h;
        assert_eq!(bottom_x % tr_core::TILE_PX, 0.0, "bottom-centre X is a tile edge");
        assert_eq!(bottom_y % tr_core::TILE_PX, 0.0, "bottom Y is a tile edge");
        assert!(merchant.net_update, "netUpdate = true (`WorldGen.cs:5313`)");
        assert!(!merchant.given_name.is_empty(), "the arrival names himself");
        let expected = crate::lang::text_args(
            "Announcement.HasArrived",
            &[crate::npc_names::full_name(merchant)],
        );
        assert!(expected.ends_with(" the Traveling Merchant has arrived!"));
        assert!(
            app.chat
                .messages
                .iter()
                .any(|m| m.text == expected && m.color == crate::chat::COLOR_NPC_TRAVEL),
            "the Announcement.HasArrived broadcast"
        );
        // A second call is the vanilla's 368-alive early return.
        let count = app.npcs.len();
        let difficulty = app.world_difficulty();
        super::spawn_travel_npc(
            &mut app.world,
            &mut app.npcs,
            &app.town_rooms,
            &mut rng,
            app.player.as_ref(),
            &mut app.chat,
            difficulty,
        );
        assert_eq!(app.npcs.len(), count, "no second merchant");
    }

    /// A03-0001 / `WorldGen.cs:5181`: `!nPC.homeless` is the anchor gate. A
    /// homeless NPC that still carries a stale home tile pair is NOT a housed
    /// anchor; with no other resident and an empty room book (`:5193`'s
    /// `HasRoom` fallback finds nothing) the Traveller does not spawn.
    #[test]
    fn a03_0001_homeless_stale_home_is_not_a_travel_anchor() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let mut ghost = crate::npc::Npc::new(crate::npc::NpcKind::Merchant, 80.0, 64.0, 1, 0.0);
        ghost.home = Some((5, 4)); // stale pair stays on a homeless NPC
        ghost.homeless = true;
        ghost.hp = ghost.max_hp;
        app.npcs.push(ghost);
        let mut rng = UnifiedRandom::new(12345);
        let difficulty = app.world_difficulty();
        super::spawn_travel_npc(
            &mut app.world,
            &mut app.npcs,
            &app.town_rooms,
            &mut rng,
            app.player.as_ref(),
            &mut app.chat,
            difficulty,
        );
        assert!(
            !app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::TravellingMerchant),
            "a homeless NPC's stale home pair is not a housed anchor (`WorldGen.cs:5181`)"
        );
    }

    /// A02-0065 / `WorldGen.cs:5302-5304` — `SpawnTravelNPC` writes
    /// `homeTileX/Y = bestX/bestY` then `homeless = true`. The port stores the
    /// merchant homeless (`home == None`) with the raw home pair preserved on
    /// `home_anchor`, so the grounded `NPC.cs:53909` tick does not re-stamp
    /// the home at the spawn column and the resting-spot / walk-prediction
    /// reads use the picked home tile.
    #[test]
    fn a02_0065_travel_merchant_keeps_the_picked_home_anchor() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let mut first = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 64.0, 64.0, 1, 0.0);
        first.home = Some((4, 4));
        let mut second = crate::npc::Npc::new(crate::npc::NpcKind::Merchant, 80.0, 64.0, 1, 0.0);
        second.home = Some((5, 4));
        app.npcs.push(first);
        app.npcs.push(second);
        let mut rng = UnifiedRandom::new(12345);
        let difficulty = app.world_difficulty();
        super::spawn_travel_npc(
            &mut app.world,
            &mut app.npcs,
            &app.town_rooms,
            &mut rng,
            app.player.as_ref(),
            &mut app.chat,
            difficulty,
        );
        let m = app
            .npcs
            .iter()
            .find(|n| n.kind == crate::npc::NpcKind::TravellingMerchant)
            .expect("merchant arrived");
        assert!(m.homeless, "`:5304` homeless = true");
        assert_eq!(m.home, None, "the port fold keeps homeless in `home == None`");
        let anchor = m
            .home_anchor
            .expect("`WorldGen.cs:5302-5303` homeTileX/Y = bestX/bestY");
        assert!(
            anchor == (4, 4) || anchor == (5, 4),
            "the anchor is the picked resident home tile, got {anchor:?}"
        );
    }

    /// c2921 — `NPC.GetSpawnArea` (`NPC.cs:932-968`, safeRange at
    /// `:936-937`/`:959-960`): the safe-range rect is
    /// the bare 62×39 unless a Sniper Rifle (1254) or Binoculars (1299) is
    /// held OR `player.scope` is set, with `num3` = 1.25 (1254 + scope), 1.5
    /// (1254 or 1299, with or without scope) or 2.0 (scope alone), adding
    /// `(int)((sWidth/16) * 0.5 / num3)` per axis.
    #[test]
    fn c2921_merchant_safe_range_scope_rules() {
        let world = tr_core::World::new("t".into(), 64, 128);
        let mut p = crate::player::Player::spawn(&world);
        p.held_item_kind = 0;
        p.scope = false;
        assert_eq!(super::merchant_safe_range(None), (62, 39), "bare base");
        assert_eq!(super::merchant_safe_range(Some(&p)), (62, 39));
        // Sniper alone: num3 = 1.5 → +40 / +25.
        p.held_item_kind = 1254;
        assert_eq!(super::merchant_safe_range(Some(&p)), (102, 64));
        // Sniper + scope: num3 = 1.25 → +48 / +30.
        p.scope = true;
        assert_eq!(super::merchant_safe_range(Some(&p)), (110, 69));
        // Binoculars (even with scope): num3 = 1.5 → +40 / +25.
        p.held_item_kind = 1299;
        assert_eq!(super::merchant_safe_range(Some(&p)), (102, 64));
        // Scope alone: num3 = 2.0 → +30 / +18 (37.5 / 2 truncates).
        p.held_item_kind = 0;
        assert_eq!(super::merchant_safe_range(Some(&p)), (92, 57));
    }

    /// W4-d122 fifth round — `WorldGen.SpawnTravelNPC`'s eclipse gate
    /// (`WorldGen.cs:5161`'s `Main.eclipse` disjunct): the merchant never
    /// arrives under a solar eclipse, even with the daylight + the housed
    /// anchors + the invasion clear. `World.eclipse` is ported (the
    /// Steampunker/Cyborg shop gates read it), so the spawn refuses it.
    /// Written, not run (code-only).
    #[test]
    fn the_travelling_merchant_refuses_the_eclipse() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut first = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 64.0, 64.0, 1, 0.0);
        first.home = Some((4, 4));
        let mut second = crate::npc::Npc::new(crate::npc::NpcKind::Merchant, 80.0, 64.0, 1, 0.0);
        second.home = Some((5, 4));
        app.npcs.push(first);
        app.npcs.push(second);
        app.world.day_time = true;
        app.world.eclipse = true;
        let stock_before = app.world.travel_shop;
        let mut rng = UnifiedRandom::new(12345);
        let difficulty = app.world_difficulty();
        super::spawn_travel_npc(
            &mut app.world,
            &mut app.npcs,
            &app.town_rooms,
            &mut rng,
            app.player.as_ref(),
            &mut app.chat,
            difficulty,
        );
        assert!(
            !app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::TravellingMerchant),
            "the eclipse refuses the arrival (`:5161`)"
        );
        assert_eq!(app.world.travel_shop, stock_before, "no stock roll under the eclipse");
        // The same fixture with the eclipse clear: he arrives (the gate is
        // the ONLY thing that changed).
        app.world.eclipse = false;
        let difficulty = app.world_difficulty();
        super::spawn_travel_npc(
            &mut app.world,
            &mut app.npcs,
            &app.town_rooms,
            &mut rng,
            app.player.as_ref(),
            &mut app.chat,
            difficulty,
        );
        assert!(
            app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::TravellingMerchant),
            "the clear-day arrival stands"
        );
    }

    /// `Main.cs:66846-66854`'s departure and `Main.cs:66855-66879`'s daylight
    /// roll: the night/late-day call arms `UnspawnTravelNPC`
    /// (`WorldGen.cs:4907-4941`), which keeps the merchant while a player
    /// stands in his safe-range rect and drops him once they walk away.
    #[test]
    fn the_travelling_merchant_leaves_at_night_when_clear() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let mut m = crate::npc::Npc::new(
            crate::npc::NpcKind::TravellingMerchant,
            64.0,
            64.0,
            1,
            0.0,
        );
        m.home = Some((4, 4));
        m.given_name = "Wilbur".into();
        app.npcs.push(m);
        // A player standing on the merchant: the safe-range rect (2044 x 1278
        // px: sWidth/sHeight 1920x1200 + safeRangeX/Y 62/39 px, half-extents
        // 1022x639 px ~ 64x40 tiles) keeps him.
        app.player = Some(crate::player::Player::spawn(&app.world));
        super::unspawn_travel_npc(&mut app.npcs, app.player.as_ref(), &mut app.chat);
        assert_eq!(app.npcs.len(), 1, "the nearby player keeps him");
        // Walk the player far away and the merchant leaves.
        if let Some(p) = app.player.as_mut() {
            p.x = 5000.0;
            p.y = 5000.0;
        }
        super::unspawn_travel_npc(&mut app.npcs, app.player.as_ref(), &mut app.chat);
        assert!(app.npcs.is_empty(), "the merchant left");
        // `Lang.misc[35]` = "{0} has departed!" (`LegacyMisc.35`) with the
        // full name, in `ChatColors.NPCTravel` (`WorldGen.cs:4936`).
        assert!(
            app.chat
                .messages
                .iter()
                .any(|m| m.text == "Wilbur the Traveling Merchant has departed!"
                    && m.color == crate::chat::COLOR_NPC_TRAVEL),
            "the Lang.misc[35] broadcast"
        );
        // The whole per-tick arm: the night + the far player drops him
        // through `update_world_tick` (`Main.cs:66846-66854`).
        let mut m = crate::npc::Npc::new(
            crate::npc::NpcKind::TravellingMerchant,
            64.0,
            64.0,
            1,
            0.0,
        );
        app.npcs.push(m);
        app.world.day_time = false;
        app.world.time = 5000.0;
        app.chat.messages.clear();
        update_world_tick(&mut app, STEP);
        assert!(
            app.npcs
                .iter()
                .all(|n| n.kind != crate::npc::NpcKind::TravellingMerchant),
            "the night tick departs him"
        );
    }

    #[test]
    fn w4_c39_the_lantern_night_wires_the_wind_and_rain_gates_through_the_tick() {
        // The live wiring: `world_events.manual_lanterns` up → the tick
        // freezes the wind walk (`Main.cs:60496-60499`), clears the storm
        // deck (`:66661-66668`) and blocks the rain start arms
        // (`:66726`) — the same fire-seeded stream that starts rain with
        // the gates down stays dry with them up.
        // `Main.cs:66749`: the ×5.75 start arm on the app-owned `UpdateTime`
        // stream (`a20-s10-1`) — dayRate 1 ⇒ num2 = 86400 ⇒ 496800.
        let fire = (1..2_000_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(496_800) == 0)
            .expect("a fire seed exists");
        let mut app = flow_app(None, vec![], vec![]);
        app.world.world_surface = 200.0;
        app.world.day_time = false; // night: the genuine lanterns persist
        app.rain = Rain::with_forced(fire as u64, None, false);
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 120;
        app.player = Some(player);
        app.wind.counter = 60;
        app.world_events.manual_lanterns = true;
        update_world_tick(&mut app, STEP);
        // W4-d130 retired the `Wind.lantern_night` field; the gate rides
        // `wind.update_rain` (the frozen counter + blocked start below are
        // the observable outcomes).
        assert_eq!(app.wind.wind_counter(), 60, "the walk is frozen");
        assert!(!app.rain.is_raining(), "the start arms are blocked");
        // The contrast arm: the same seed with the lanterns down starts
        // the rain and walks the wind.
        let mut plain = flow_app(None, vec![], vec![]);
        plain.world.world_surface = 200.0;
        plain.world.day_time = false;
        plain.rain = Rain::with_forced(fire as u64, None, false);
        *plain.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
        let mut player = crate::player::Player::spawn(&plain.world);
        player.max_hp = 120;
        plain.player = Some(player);
        plain.wind.counter = 60;
        update_world_tick(&mut plain, STEP);
        assert!(plain.rain.is_raining(), "the gates-down twin starts rain");
        assert_eq!(plain.wind.wind_counter(), 59);
    }

    #[test]
    fn e3_5_the_lantern_night_clears_the_overcast_and_caps_the_cloud_deck() {
        // `Main.cs:66661-66668`: the first statements of `Main.UpdateTime` —
        // after the weather/Star/Cloud block, before the rain section.
        let mut app = flow_app(None, vec![], vec![]);
        app.world_events.manual_lanterns = true;
        app.cloud_field.cloud_bg_active = 5.0;
        // `update_num_clouds` may walk the counter inside the tick; the arm
        // must still leave it at <= 30.
        app.cloud_field.num_clouds = 60;
        update_world_tick(&mut app, STEP);
        assert_eq!(
            app.cloud_field.cloud_bg_active, 0.0,
            "the lantern night clears `Main.cloudBGActive`"
        );
        assert!(
            app.cloud_field.num_clouds <= 30,
            "the cloud deck caps at 30, got {}",
            app.cloud_field.num_clouds
        );
    }

    #[test]
    fn test_DW_1_2_wind_counter_walk_fires_within_one_tick_at_60_not_at_1() {
        // `Main.windCounter--` runs once per dayRate iteration
        // (`Main.cs:60500`): armed at 60, one 60× tick walks the target and
        // resets the counter into its 900..2701 window (`Main.cs:60335`); at
        // dayRate 1 the same tick leaves 59 — the walk is 900+ ticks away.
        let mut fast = flow_app(None, vec![], vec![]);
        fast.world.fast_forward_to_dawn = true;
        fast.wind.counter = 60;
        update_world_tick(&mut fast, STEP);
        assert!(
            fast.wind.wind_counter() >= 900,
            "the walk fired within one 60× tick: {}",
            fast.wind.wind_counter()
        );

        let mut slow = flow_app(None, vec![], vec![]);
        slow.wind.counter = 60;
        update_world_tick(&mut slow, STEP);
        assert_eq!(
            slow.wind.wind_counter(),
            59,
            "one decrement at dayRate=1 — no walk"
        );
    }

    #[test]
    fn w4_g69_tick_walks_the_cloud_count_on_the_bare_stream() {
        // `Main.cs:17501-17506` + `:60592-60672`: `updateCloudLayer` once per
        // tick, then the numClouds tail once per dayRate iteration, both on
        // the bare `Main.rand` stand-in. State pin: an independent replay of
        // the same walks lands on the same counters AND the same stream
        // position after the cloud draws (the wind walk uses its own RNG).
        let mut app = flow_app(None, vec![], vec![]);
        app.cloud_field.num_clouds_temp = 150;
        app.cloud_field.weather_counter = 5;
        let mut rng = app.rngs.global().clone();
        let mut f = crate::cloud::CloudField::new(app.world.seed);
        f.num_clouds_temp = 150;
        f.weather_counter = 5;
        f.update_cloud_layer(&mut rng, 0.0, 1, false, false, false);
        f.update_num_clouds(&mut rng, 0.0, 0.0);
        update_world_tick(&mut app, STEP);
        assert_eq!(app.cloud_field.num_clouds_temp, f.num_clouds_temp);
        assert_eq!(app.cloud_field.weather_counter, f.weather_counter);
        assert_eq!(app.cloud_field.cloud_bg_active, f.cloud_bg_active);
        assert_eq!(
            app.rngs.global().peek(),
            rng.peek(),
            "the cloud walks consumed exactly the replayed draws"
        );
        // The clear-sky clamp fired (`Main.cs:60620-60622`) unless the
        // overcast roll opened the deck on this stream.
        if app.cloud_field.cloud_bg_active <= 0.0 {
            assert_eq!(app.cloud_field.num_clouds_temp, 100);
        }
    }

    #[test]
    fn w4_g69_surface_gate_runs_update_clouds_and_deep_view_skips_it() {
        // `Main.cs:17526-17530`: `Cloud.UpdateClouds` runs only while
        // `screenPosition.Y < worldSurface * 16 + 16`. One active cloud at
        // the surface drifts by the wind term; the same cloud with the
        // camera deep underground stays put (its jitter draw never runs).
        let mut app = flow_app(None, vec![], vec![]);
        app.wind.speed_current = 0.3;
        app.cloud_field.num_clouds = 1;
        // Hold the weatherCounter jump off so `num_clouds` stays 1 — no
        // balance spawn can bubble a new cloud into slot 0.
        app.cloud_field.weather_counter = 100;
        app.cloud_field.slots[0] = crate::cloud::Cloud {
            active: true,
            scale: 0.9,
            alpha: 1.0,
            position: Vec2::new(100.0, 0.0),
            ..Default::default()
        };
        let rand_before = app.cloud_field.rand.peek();
        // Deep view: camera far below the surface line — no pool tick.
        app.camera.y = app.world.world_surface as f32 * TILE_PX + 5000.0;
        update_world_tick(&mut app, STEP);
        assert_eq!(app.cloud_field.slots[0].position.x, 100.0);
        assert_eq!(app.cloud_field.rand.peek(), rand_before);
        // Surface view: the drift integrates (`Cloud.cs:391`). The bubble
        // pass may move the slot (inactive neighbours read scale 0), so find
        // the active cloud rather than pinning the index.
        app.camera.y = app.world.world_surface as f32 * TILE_PX - 400.0;
        update_world_tick(&mut app, STEP);
        let c = app
            .cloud_field
            .slots
            .iter()
            .find(|c| c.active)
            .copied()
            .expect("the cloud survives");
        assert!(c.position.x > 100.0, "the wind drifted the cloud: {}", c.position.x);
        assert_ne!(app.cloud_field.rand.peek(), rand_before, "the jitter drew");
    }

    #[test]
    fn w4_g69_start_arm_and_change_rain_read_the_live_cloud_statics() {
        // W4-g69 deviation fix: `update_time`'s ×4.25 arm gates on the LIVE
        // `cloudBGActive >= 1f` (`Main.cs:66753`) — not the cloudBGAlpha
        // stand-in — and `ChangeRain`'s band ladder reads the live
        // `numClouds` (`:66555`). Arm 1 misses and arm 2 hits on a pinned
        // Rain stream: overcast active >= 1 starts the rain with cloud_bg
        // (the ALPHA) at 0; the cooldown twin with the same stream stays dry.
        // The app-owned `UpdateTime` stream (`a20-s10-1`): dayRate 60 ⇒
        // num2 1440, arm 1 `Next(8280)` must miss, arm 2 `Next(6120)` hit
        // (`Main.cs:66749`/`:66753`).
        let fire_arm2 = (1..2_000_000i32)
            .find(|&s| {
                let mut probe = UnifiedRandom::new(s);
                probe.next_max(8280) != 0 && probe.next_max(6120) == 0
            })
            .expect("an arm-2 seed exists");
        let mut app = flow_app(None, vec![], vec![]);
        app.world.fast_forward_to_dawn = true; // day_rate 60
        app.world.world_surface = 200.0; // `isThereAWorldSurface`
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 200;
        app.player = Some(player);
        app.rain = Rain::with_forced(fire_arm2 as u64, None, false);
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire_arm2);
        // Deep in the overcast hold (>1): the layer machine only decays it
        // by dayRate/num3 this tick — no end-roll draw, the >= 1 gate holds.
        app.cloud_field.cloud_bg_active = 10_000.0;
        app.cloud_field.weather_counter = 100; // no count jump this tick
        update_world_tick(&mut app, STEP);
        assert!(
            app.rain.is_raining(),
            "the live cloudBGActive arms the x4.25 start roll"
        );
        // ChangeRain took band 1 (`:66555`) — the overcast gate holds
        // (active ~9940 after the layer decay) and numClouds is still 200.
        assert!(
            app.rain.max_raining() >= 0.20,
            "band 1 strength: {}",
            app.rain.max_raining()
        );
        // The dry twin: same stream, overcast down -> arm 2 never rolls.
        let mut dry = flow_app(None, vec![], vec![]);
        dry.world.fast_forward_to_dawn = true;
        dry.world.world_surface = 200.0;
        let mut player = crate::player::Player::spawn(&dry.world);
        player.max_hp = 200;
        dry.player = Some(player);
        dry.rain = Rain::with_forced(fire_arm2 as u64, None, false);
        *dry.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire_arm2);
        // Deep in the cooldown climb (<0): the machine only adds
        // dayRate*num3 this tick — no start-roll draw, the gate stays down.
        dry.cloud_field.cloud_bg_active = -100_000.0;
        dry.cloud_field.weather_counter = 100;
        update_world_tick(&mut dry, STEP);
        assert!(!dry.rain.is_raining(), "the cooldown gates arm 2 before its roll");
    }

    #[test]
    fn test_DW_1_4_headless_tick_advances_wind_and_sandstorm_without_gpu() {
        // `flow_app` has no gpu/renderer — the old draw-block wind tick never
        // ran here; the accumulator does. The tick also never touches the
        // world clock: TR_DAY's frozen time is frame()'s gate, not the tick's
        // (clock/tick independence).
        let mut app = flow_app(None, vec![], vec![]);
        assert!(app.gpu.is_none());
        let counter_before = app.wind.wind_counter();
        let time_before = app.world.time;
        arm_sandstorm(&mut app, 5_000);
        update_world_tick(&mut app, STEP);
        assert!(
            app.wind.wind_counter() < counter_before,
            "the wind ticked headless"
        );
        assert!(
            app.sandstorm.time_left < 5_000,
            "the sandstorm ticked headless"
        );
        assert_eq!(
            app.world.time, time_before,
            "the tick leaves the clock alone"
        );
    }

    #[test]
    fn test_DW_2_2_tick_feeds_the_player_scan() {
        // `Main.cs:66734-66745` through the tick: the port's one player's
        // `max_hp` is the `statLifeMax >= 120` scan. With a 100-HP player the
        // start rolls are gated off even on a fire-seeded stream; at 120 the
        // same seed starts the rain.
        // `Main.cs:66749`: the ×5.75 start arm on the named `UpdateTime`
        // stream (`a20-s10-1`) — dayRate 60 ⇒ num2 = 1440 ⇒ bound 8280.
        let fire = (1..2_000_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(8280) == 0)
            .expect("a fire seed exists");
        let mut app = flow_app(None, vec![], vec![]);
        app.world.fast_forward_to_dawn = true; // day_rate 60 → num2 = 1440
        app.world.world_surface = 200.0; // `isThereAWorldSurface`
        app.rain = Rain::with_forced(fire as u64, None, false);
        // The start arm draws from the app-owned `UpdateTime` stream, not
        // Rain's private splitmix: seed the named stream so a missing
        // 120-life gate would fire the ×5.75 roll on this first tick.
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 100; // below the `statLifeMax >= 120` gate
        app.player = Some(player);
        update_world_tick(&mut app, STEP);
        assert!(
            !app.rain.is_raining(),
            "a 100-HP player gates the start rolls off"
        );

        app.rain = Rain::with_forced(fire as u64, None, false);
        // The start arm draws from the app-owned `UpdateTime` stream, not
        // Rain's private splitmix: seed the named stream so its FIRST draw is
        // the ×5.75 roll (`Main.cs:66749`).
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 120;
        app.player = Some(player);
        update_world_tick(&mut app, STEP);
        assert!(
            app.rain.is_raining(),
            "statLifeMax >= 120 arms the start rolls"
        );
    }

    #[test]
    fn w4_f39_compose_the_skyblock_low_tiles_fifth_arm() {
        // `Main.cs:66768-66770`: inside the pre-King `/2` half, the
        // `WorldGen.Skyblock.lowTiles` flag divides num3 by 5 again —
        // 450000 → 225000 → 45000 at dayRate 1. f39's tip left the arm
        // documented-false; the g67 R5 census (`World.skyblock_low_tiles`)
        // activates it here (d130 retire compose). The draw is still ONE
        // `Next(num3)` — only the denominator moves. WRITTEN NOT RUN.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.downed_slime_king = false;
        app.world.hard_mode = false;
        app.world.skyblock_low_tiles = true;
        // A seed whose first sample hits Next(45000)==0 but misses
        // Next(225000)!=0: `next_max` is `(sample * max) as i32`, so
        // Next(45000)==0 iff sample < 1/45000 = 5/225000 — i.e. the
        // Next(225000) probe lands in 1..=4 (0 would hit both).
        let mut hit = None;
        for s in 0..1_000_000i32 {
            let mut probe = UnifiedRandom::new(s);
            let first = probe.next_max(225_000);
            if (1..5).contains(&first) {
                hit = Some(s);
                break;
            }
        }
        let seed = hit.expect("a discriminating seed exists");
        let mut rng = UnifiedRandom::new(seed);
        assert!(
            super::slime_rain_roll(&app.world, true, &mut rng),
            "the /5 arm hits Next(45000)"
        );
        // The same seed on a non-low-tiles world misses Next(225000).
        app.world.skyblock_low_tiles = false;
        let mut rng = UnifiedRandom::new(seed);
        assert!(
            !super::slime_rain_roll(&app.world, true, &mut rng),
            "the plain /2 arm misses Next(225000)"
        );
        // After the first King the arm is dead (the else-if hardmode branch):
        // the bound stays 450000, never the lowTiles /5 (90000). A
        // discriminating seed hits Next(90000)==0 but misses Next(450000)
        // (1..=4) — the correct post-King roll returns false, a wrong /5
        // bound would return true.
        let mut king_hit = None;
        for s in 0..1_000_000i32 {
            let mut probe = UnifiedRandom::new(s);
            if (1..5).contains(&probe.next_max(450_000)) {
                king_hit = Some(s);
                break;
            }
        }
        let king_seed = king_hit.expect("a discriminating seed exists");
        app.world.skyblock_low_tiles = true;
        app.world.downed_slime_king = true;
        let mut rng = UnifiedRandom::new(king_seed);
        assert!(
            !super::slime_rain_roll(&app.world, true, &mut rng),
            "the post-King roll ignores lowTiles (bound 450000, not /5 90000)"
        );
    }

    #[test]
    fn the_slime_rain_roll_gates_and_king_counter() {
        // The morning roll's shape (`Main.cs:66762-66785`): the
        // threshold 450000/dayRate — halved before the first King, x1.5
        // hardmode after, x5 without a fight-ready player; the gates
        // refuse the afternoon; `StartSlimeRain` sets the duration band
        // and resets the counter (`Main.cs:66578-66621`); the kill
        // counter (`NPC.cs:80037-80053`) fires the King at 75 after the
        // first (150 before) and flips the negative half.
        let mut app = flow_app(None, vec![], vec![]);
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 200;
        player.stat_defense = 10;
        app.player = Some(player);
        // The roll shape on the named stream (`Main.cs:66782`'s
        // `Next(num3) == 0`; the King downed + classic = num3 450000 at
        // dayRate 1 — the `/2` arm is the NOT-downed one, `Main.cs:66765-66767`):
        // the seed-42 stream pins the first hit and every draw before it
        // (the splitmix seed hunt is gone, S1-A-11 P2).
        app.world.downed_slime_king = true;
        app.world.hard_mode = false;
        // `StartSlimeRain`'s `isThereAWorldSurface` gate (`Main.cs:66580`,
        // `Main.cs:2998`): a real world's surface sits past 50 tiles; the
        // 8x8 `flow_app` fixture has none.
        app.world.world_surface = 200.0;
        let mut rng = UnifiedRandom::new(42);
        let fired_at = (0..500_000usize)
            .find(|_| crate::world_sim::weather::slime_rain_roll(&app.world, true, &mut rng))
            .expect("the stream hits within 500000 draws");
        assert_eq!(fired_at, 115_297, "the first Next(450000) hit on seed 42");
        // The not-ready arm consumes no draw — the C#'s `(flag3 ||
        // expertMode)` gate short-circuits before `Next(num3)`
        // (`Main.cs:66782`), so the classic not-ready never rolls.
        let mut fresh = UnifiedRandom::new(42);
        let pristine = fresh.clone();
        assert!(!crate::world_sim::weather::slime_rain_roll(
            &app.world, false, &mut fresh
        ));
        assert_eq!(fresh, pristine, "the not-ready gate draws nothing");
        // The start fields: one `Next(32400, 54000)` duration draw
        // (`Main.cs:66603`) and the kill counter reset.
        assert!(crate::world_sim::weather::start_slime_rain(
            &mut app.world,
            false,
            &mut fresh
        ));
        assert!(app.world.slime_rain);
        assert_eq!(
            app.world.slime_rain_time, 46831.0,
            "the Next(32400, 54000) duration on seed 42"
        );
        assert_eq!(app.world.slime_rain_kills, 0);
        // The announcement armed (`Main.cs:66612`): the 420-tick countdown.
        assert_eq!(app.world.slime_warning_time, 420);
        // The gates: the afternoon tick refuses on `time < 27000`.
        // `a20-s12-1`: spend the duration/cooldown and the warning first —
        // otherwise the live `slime_rain_time == 46831` (from the start
        // above) drains in the same tick and the `slimeRainTime == 0` arm
        // of the roll gate short-circuits before `time < 27000` can decide
        // (the C# gate is one conjunct at `Main.cs:66762`). With both clocks
        // spent the refusal below can only come from the time arm.
        app.world.slime_rain = false;
        app.world.slime_rain_time = 0.0;
        app.world.slime_warning_time = 0;
        app.world.time = 30000.0;
        super::update_world_tick(&mut app, 1.0 / 60.0);
        assert!(!app.world.slime_rain, "the afternoon refuses");
        assert_eq!(
            app.world.slime_rain_time, 0.0,
            "the spent clock is untouched — the time<27000 gate is the refuser"
        );
        // The kill counter: the King spawns at 75 (the first downed) and
        // the counter flips to -37. The flow_app world is 8x8 — the King
        // spawn needs real ground (the surface_of scan).
        let mut big = tr_core::World::new("t".into(), 64, 200);
        for x in 0..64 {
            for y in 120..200 {
                let i = big.index(x, y);
                big.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                big.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        big.compute_column_surface();
        let mut px = crate::player::Player::spawn(&big);
        px.x = 30.0 * 16.0;
        px.y = 118.0 * 16.0;
        px.max_hp = 200;
        px.stat_defense = 10;
        app.player = Some(px);
        app.world = big;
        app.world.downed_slime_king = true;
        app.world.time = 1000.0;
        app.world.slime_rain = true;
        app.world.slime_rain_kills = 74;
        let mut slime = crate::npc::Npc::spawn_slime_sky(
            30.0 * 16.0,
            90.0 * 16.0,
            crate::npc::SlimeVariant::Blue,
        );
        slime.hp = 0;
        app.npcs.push(slime);
        crate::world_sim::npcs::update_npcs(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.world.slime_rain_kills, -37,
            "the negative-half hysteresis"
        );
        assert!(
            app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::KingSlime),
            "the King spawned"
        );
    }
    #[test]
    fn the_deerclops_roll_gates_the_death_flag() {
        // `Main.cs:66959-66976`: the gates (the surface band, the zone
        // snow, the 200-life/9-defense readiness, the dead) + the
        // repeat roll (`!downed || Next(4)`); `NPC.cs:80311-80313`'s case 668
        // death raises downed_deerclops.
        let mut app = flow_app(None, vec![], vec![]);
        let mut big = tr_core::World::new("t".into(), 64, 200);
        for x in 0..64 {
            for y in 120..200 {
                let i = big.index(x, y);
                big.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                big.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        big.compute_column_surface();
        big.world_surface = 120.0;
        let mut player = crate::player::Player::spawn(&big);
        player.x = 30.0 * 16.0;
        player.y = 118.0 * 16.0;
        player.max_hp = 200;
        player.stat_life_max2 = 200;
        app.player = Some(player);
        app.world = big;
        // The base life refuses (the player gates run after the roll arm).
        app.player.as_mut().unwrap().max_hp = 100;
        app.player.as_mut().unwrap().stat_life_max2 = 100;
        app.player.as_mut().unwrap().stat_defense = 0;
        let mut rng = UnifiedRandom::new(42);
        assert!(!crate::world_sim::weather::deerclops_roll(
            &app.world,
            app.player.as_ref(),
            true,
            0,
            true,
            false,
            &mut rng,
        ));
        // The guaranteed first: `!downedDeerclops` passes `Main.cs:66964`'s
        // leftmost `||` operand with NO draw — twin equality pins it (the
        // pre-P2 arm had this polarity flipped; resolved toward the C#).
        app.player.as_mut().unwrap().max_hp = 200;
        app.player.as_mut().unwrap().stat_life_max2 = 200;
        app.scene_metrics.zone_snow = true;
        let mut fresh = UnifiedRandom::new(42);
        let pristine = fresh.clone();
        assert!(crate::world_sim::weather::deerclops_roll(
            &app.world,
            app.player.as_ref(),
            app.scene_metrics.zone_snow,
            0,
            true,
            false,
            &mut fresh,
        ));
        assert_eq!(fresh, pristine, "the first encounter draws nothing");
        // The repeat: one `Next(4)` draw, 1-in-4 — the seed-42 stream hits
        // on its second draw (the first misses).
        app.world.downed_deerclops = true;
        assert!(!crate::world_sim::weather::deerclops_roll(
            &app.world,
            app.player.as_ref(),
            app.scene_metrics.zone_snow,
            0,
            true,
            false,
            &mut fresh,
        ));
        assert!(crate::world_sim::weather::deerclops_roll(
            &app.world,
            app.player.as_ref(),
            app.scene_metrics.zone_snow,
            0,
            true,
            false,
            &mut fresh,
        ));
        // The spawn + the death flag.
        let at = app.player.as_ref().map(|p| p.center());
        crate::world_sim::weather::spawn_deerclops(&mut app, at);
        assert!(
            app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::Deerclops)
        );
        let mut d = app
            .npcs
            .iter_mut()
            .find(|n| n.kind == crate::npc::NpcKind::Deerclops)
            .unwrap();
        d.hp = 0;
        crate::world_sim::npcs::update_npcs(&mut app, 1.0 / 60.0);
        assert!(app.world.downed_deerclops, "the death flag");
    }

    /// c2920 — `Main.cs:66971` calls `NPC.SpawnOnPlayer(n, 668)` →
    /// `SpawnBoss` (`NPC.cs:81640-81693`): 668 rides the generic 500×50
    /// `Main.rand` candidate scan (`NPC.cs:81542-81611`) and places the boss
    /// at `(num10*16 + 8, num11*16)` (`:81608-81610`, `NewNPC` `Bottom = (X, Y)`
    /// `:81749`) only when a valid tile was found (`flag`), never on the
    /// player's own position. NewNPC sets `target` to the summoning player
    /// (`:81760`) and `spawnNeedsSyncing` only on the host (`Main.netMode == 2`,
    /// `:81762-81765`), SpawnBoss multiplies `timeLeft` by 20 (`:81665`) and
    /// broadcasts `Announcement.HasAwoken` (`:81682`; 668 is not in the silent
    /// switch list).
    #[test]
    fn c2920_deerclops_spawn_uses_spawn_boss_semantics() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let grounded = || {
            let mut w = tr_core::World::new("t".into(), 64, 200);
            for x in 0..64 {
                for y in 120..200 {
                    let i = w.index(x, y);
                    w.tiles[i] = tr_core::Tile {
                        kind: 1,
                        ..Default::default()
                    };
                    w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
                }
            }
            w.compute_column_surface();
            w.world_surface = 120.0;
            w
        };
        // No ground in the 8x8 `flow_app` fixture: every candidate refuses
        // (`flag` stays false) and `SpawnOnPlayer` spawns nothing
        // (`NPC.cs:81606-81611`).
        let mut empty = flow_app(None, vec![], vec![]);
        let mut ep = crate::player::Player::spawn(&empty.world);
        ep.x = 30.0 * 16.0;
        ep.y = 20.0 * 16.0;
        empty.player = Some(ep);
        let e_at = empty.player.as_ref().map(|p| p.center());
        crate::world_sim::weather::spawn_deerclops(&mut empty, e_at);
        assert!(
            empty
                .npcs
                .iter()
                .all(|n| n.kind != crate::npc::NpcKind::Deerclops),
            "no qualifying tile: SpawnOnPlayer spawns nothing"
        );
        let mut app = flow_app(None, vec![], vec![]);
        app.world = grounded();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 30.0 * 16.0;
        player.y = 100.0 * 16.0;
        app.player = Some(player);
        let at = app.player.as_ref().map(|p| p.center());
        crate::world_sim::weather::spawn_deerclops(&mut app, at);
        let d = app
            .npcs
            .iter()
            .find(|n| n.kind == crate::npc::NpcKind::Deerclops)
            .expect("the Deerclops spawned");
        assert_eq!(d.target, 0, "SpawnBoss targets the summoning player");
        // `NPC.cs:81762-81765`: `spawnNeedsSyncing` only when
        // `Main.netMode == 2`; `flow_app` is single-player (`NetRole::Off`).
        assert!(!d.net_update, "single-player spawn is not marked for syncing");
        let mut host = host_role_app();
        host.world = grounded();
        let mut hp = crate::player::Player::spawn(&host.world);
        hp.x = 30.0 * 16.0;
        hp.y = 100.0 * 16.0;
        host.player = Some(hp);
        let h_at = host.player.as_ref().map(|p| p.center());
        crate::world_sim::weather::spawn_deerclops(&mut host, h_at);
        let hd = host
            .npcs
            .iter()
            .find(|n| n.kind == crate::npc::NpcKind::Deerclops)
            .expect("the host Deerclops spawned");
        assert!(
            hd.net_update,
            "the host spawn is marked for syncing (`NPC.cs:81762-81765`)"
        );
        assert_eq!(
            d.despawn_timer,
            crate::npc::Npc::NEW_NPC_TIME_LEFT * 20,
            "SpawnBoss timeLeft *= 20 (`NPC.cs:81665`)"
        );
        let text = crate::lang::text_args(
            "Announcement.HasAwoken",
            &[crate::lang::npc_name(668)],
        );
        assert!(
            app.chat
                .messages
                .iter()
                .any(|m| m.text == text && m.color == crate::chat::COLOR_BOSS_OR_EVENT),
            "the Announcement.HasAwoken broadcast (`NPC.cs:81682`)"
        );
        let (w, h) = crate::npc::NpcKind::Deerclops.size();
        // Scanned placement (`NPC.cs:81608-81610`, `:81749`): the bottom
        // centre is `(num10*16 + 8, num11*16)` on a scanned solid tile, not
        // the player's centre.
        let bx = d.x + w * 0.5 - 8.0;
        let by = d.y + h;
        let sx = (bx / 16.0).round() as i32;
        let sy = (by / 16.0).round() as i32;
        assert!(
            (bx - sx as f32 * 16.0).abs() < 0.05 && (by - sy as f32 * 16.0).abs() < 0.05,
            "bottom-centre on the tile grid: ({bx}, {by})"
        );
        assert!(
            app.world
                .tile(sx, sy)
                .is_some_and(|t| t.active() && t.kind == 1),
            "settled on the scanned solid tile ({sx}, {sy})"
        );
        assert!(
            !app.world
                .tile(sx, sy - 1)
                .is_some_and(|t| t.active() && t.kind == 1),
            "the cell above the scanned ground is open"
        );
    }
    #[test]
    fn e3_2_the_crossing_predicate_reads_pre_and_post_add_time() {
        // `Main.cs:66961-66962`: `num4 < 16200 && Main.time >= 16200`, where
        // `num4` is sampled before the add (`:66798`) and `Main.time` after
        // it (`:66799`). A same-value comparison (the pre-fix port) could
        // never fire; the two halves must straddle the boundary.
        assert!(crossed_boundary(16199.0, 16200.0, 16200.0));
        assert!(!crossed_boundary(16200.0, 16200.0, 16200.0), "pre is strict <");
        assert!(!crossed_boundary(16199.0, 16199.0, 16200.0), "post must reach it");
        assert!(!crossed_boundary(16201.0, 16202.0, 16200.0), "missed crossing");
        // `a20-s13-1`: the dusk gate is STRICT — `if (time > 54000.0)
        // UpdateTime_StartNight(ref stopEvents);` (`Main.cs:66990`), unlike
        // the 16200 arm's half-open `>=` crossing above. `crossed_boundary`
        // is the 16200-only predicate, so drive the real clock boundary
        // (`clock.rs:220-222`'s `if t > 54000.0`) at both sides of 54000:
        // exactly 54000.0 stays day; only the next increment starts night.
        let mut w = tr_core::World::new("t".into(), 8, 8);
        w.day_time = true;
        w.time = 54000.0;
        let mut rng = UnifiedRandom::new(0);
        let _ = crate::world_sim::clock::advance_time(
            &mut w,
            0.0,
            &mut rng,
            false,
            true,
            (6, 1),
        );
        assert!(w.day_time, "exactly 54000 is still day");
        assert_eq!(w.time, 54000.0);
        let _ = crate::world_sim::clock::advance_time(
            &mut w,
            0.05,
            &mut rng,
            false,
            true,
            (6, 1),
        );
        assert!(!w.day_time, "past 54000 starts the night");
        assert_eq!(w.time, 0.0);
    }

    #[test]
    fn e3_2_the_weather_tick_sees_pre_add_time_and_spawns_on_the_crossing() {
        // Drive the real tick with the clock one step before midnight
        // (`Main.time` is pre-add because E3-1 puts the weather tick before
        // `time_phase`). The predicted post-add `Main.time` crosses 16200,
        // so the raining Deerclops arm must run.
        let mut app = deerclops_crossing_app(false);
        assert!(app.rain.is_raining());
        update_world_tick(&mut app, STEP);
        assert_eq!(
            app.world.time, 16199.0,
            "the tick itself must not advance the clock"
        );
        assert!(
            app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::Deerclops),
            "the pre->post 16200 crossing must run the Deerclops arm"
        );
    }

    #[test]
    fn e3_2_the_deerclops_arm_is_night_gated() {
        // `Main.cs:66903`: the whole arm lives in `if (!Main.dayTime)`. The
        // same 16200 crossing at day time (~8 am) must not spawn it.
        let mut app = deerclops_crossing_app(true);
        update_world_tick(&mut app, STEP);
        assert!(
            !app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::Deerclops),
            "day-time 16200 must not run the Deerclops arm"
        );
    }

    #[test]
    fn the_world_tick_writes_any_player_120_life_into_wind() {
        // `Main.cs:60494-60511`: inside the wind walk's
        // `!FreezeWind && !LanternNight.LanternsUp && windCounter <= 0` block
        // the C# scans the players for `active && statLifeMax >= 120`; the
        // flag feeds the 0.35 cap (`Main.cs:60529-60532`/`:60557-60560`, `Wind::update_rain`,
        // S1-L-2). The port folds the 255-player scan to its single player.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.world_surface = 200.0;
        app.wind.any_player_120_life = true;
        let mut low = crate::player::Player::spawn(&app.world);
        low.max_hp = 100;
        app.player = Some(low);
        update_world_tick(&mut app, STEP);
        assert!(
            !app.wind.any_player_120_life,
            "a <120-HP player clears the strong-wind flag"
        );
        let mut high = crate::player::Player::spawn(&app.world);
        high.max_hp = 120;
        app.player = Some(high);
        update_world_tick(&mut app, STEP);
        assert!(
            app.wind.any_player_120_life,
            "statLifeMax >= 120 arms the strong-wind flag"
        );
    }

    #[test]
    fn the_world_tick_writes_lanterns_up_into_wind() {
        // `Main.cs:60496-60499`: the wind walk's `LanternNight.LanternsUp`
        // early-out — the tick snapshots the event state into
        // `Wind.lanterns_up` before the walk (W4-d130). Both lantern sources
        // (`GenuineLanterns`/`ManualLanterns`, `LanternNight.cs:20-26`) arm it.
        let mut app = flow_app(None, vec![], vec![]);
        app.wind.frozen = false;
        app.wind.counter = 1; // one tick from the walk
        app.wind.lanterns_up = false;
        app.world_events.manual_lanterns = true;
        let counter_before = app.wind.counter;
        let target_before = app.wind.speed_target;
        update_world_tick(&mut app, STEP);
        assert!(app.wind.lanterns_up, "the manual lanterns arm the flag");
        assert_eq!(
            app.wind.counter, counter_before,
            "the walk skipped under the lanterns"
        );
        assert_eq!(app.wind.speed_target, target_before);
        // Clearing the event clears the flag and the walk fires next tick.
        app.world_events.manual_lanterns = false;
        update_world_tick(&mut app, STEP);
        assert!(!app.wind.lanterns_up);
        assert_ne!(
            app.wind.counter, counter_before,
            "the open walk decrements/resets the counter"
        );
    }

    /// W4-c39 (graft, research/114 §13 hunk 2) — the FULL
    /// `LanternsCanPersist` gate (`LanternNight.cs:49-56`):
    /// `!dayTime && LanternsCanStart()`, not the bare `!dayTime`. The
    /// genuine lanterns clear at dawn AND when a `LanternsCanStart`
    /// conjunct goes false mid-night (blood moon here); the manual
    /// lanterns persist regardless (only `GenuineLanterns` reads the gate,
    /// `LanternNight.cs:127-131`).
    #[test]
    fn w4_c39_the_lantern_persistence_gate_is_the_full_lanterns_can_persist() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.day_time = false; // night
        app.world_events.genuine_lanterns = true;
        update_world_tick(&mut app, STEP);
        assert!(
            app.world_events.genuine_lanterns,
            "a calm night persists the genuine lanterns"
        );
        // The blood-moon conjunct (`LanternNight.cs:60`): the SAME night
        // clears the genuine lanterns — the bare `!dayTime` gate kept them.
        app.world.blood_moon = true;
        update_world_tick(&mut app, STEP);
        assert!(
            !app.world_events.genuine_lanterns,
            "LanternsCanStart false mid-night clears the genuine lanterns"
        );
        // The manual lanterns ride through both arms untouched.
        app.world_events.manual_lanterns = true;
        update_world_tick(&mut app, STEP);
        assert!(app.world_events.manual_lanterns, "manual persists under the blood moon");
        // Dawn clears the genuine lanterns even on a calm sky (`!dayTime`).
        let mut dawn = flow_app(None, vec![], vec![]);
        dawn.world.day_time = true;
        dawn.world_events.genuine_lanterns = true;
        update_world_tick(&mut dawn, STEP);
        assert!(!dawn.world_events.genuine_lanterns, "dawn clears the genuine lanterns");
    }

    #[test]
    fn the_meteor_roll_and_boss_death_flag() {
        // The night roll (`Main.cs:67071-67073`) gates on the boss-2 downing;
        // the orb-boss death arms the flag (the guaranteed first, the
        // `NPC.cs:80410-80413` arm).
        let mut app = flow_app(None, vec![], vec![]);
        app.world.downed_eow = false;
        // `Main.cs:67071`: the `Next(50)` draw happens before the boss-flag
        // read — a gated-off call still consumes exactly one draw.
        let mut rng = UnifiedRandom::new(42);
        assert!(!tr_core::worldgen::meteor::night_roll(
            &mut rng,
            app.world.downed_eow
        ));
        let mut hits = 0;
        for _ in 0..2000 {
            if tr_core::worldgen::meteor::night_roll(&mut rng, true) {
                hits += 1;
            }
        }
        assert_eq!(hits, 47, "the 1/50 rate over the seed-42 prefix");
        // The orb-boss death arm (`NPC.cs:80410-80413`): the guaranteed
        // first with no draw, then `Next(2)` — seed 42's first two draws
        // miss (1) then hit (0).
        let mut rng2 = UnifiedRandom::new(42);
        assert!(tr_core::worldgen::meteor::boss_death_roll(&mut rng2, false));
        assert!(!tr_core::worldgen::meteor::boss_death_roll(&mut rng2, true));
        assert!(tr_core::worldgen::meteor::boss_death_roll(&mut rng2, true));
    }

    /// DW-2.1: one weather tick consumes EXACTLY the weather rolls' draws
    /// from the `UpdateTime` stream — the slime-rain roll (`Main.cs:66782`,
    /// one `Next(num3)`) and the travel visit roll (`Main.cs:66855-66864`,
    /// one `Next(num6 * 4)`), in that order. Twin-stream equality proves the
    /// count and the order (no more, no fewer draws); the C# int pipelines
    /// are mirrored by hand so a shape drift breaks the equality. The
    /// crossings (deerclops, meteor night) do not fire on this tick and
    /// draw nothing.
    /// Draw ledger (decompiled 1.4.6.2): `Main.cs:66782` slime roll
    /// `Next(num3)` = 1 draw; `GameContent/Events/Sandstorm.cs:71` `Next(18000)` = 1 draw
    /// (called at `Main.cs:66803`); `Main.cs:66864` travel `Next(num6 * 4)`
    /// = 1; `Main.cs:66896` homeless `Next(maxValue)` with
    /// `maxValue = (int)(27000 / max(dayRate,1))` = 1 — 4 draws, or 5 when
    /// the slime roll hits and `StartSlimeRain` adds `Next(32400, 54000)`
    /// (`Main.cs:66603`).
    #[test]
    fn test_dw_2_1_weather_tick_pins_the_update_time_stream_prefix() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.day_time = true;
        app.world.time = 10000.0;
        // The whole block (slime clock + roll + rain) is wrapped in
        // `Main.cs:66682`'s `isThereAWorldSurface` (`worldSurface > 50.0`,
        // `Main.cs:2998`) — flow_app's 8x8 default is surface-less, so the
        // roll would never run; arm the gate the C# requires.
        app.world.world_surface = 200.0;
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 200; // AnyPlayerReadyToFightKingSlime: lifeMax > 140
        player.stat_defense = 10; // && statDefense > 8 — the roll draws
        app.player = Some(player);

        // The C# draw shapes, mirrored by hand: `num3`
        // (`Main.cs:66764-66781`) = (int)(450000.00000000006/dayRate), /2
        // (no King downed), the hardmode ELSE-if not taken, the ready
        // player so no x5; `num6` (`Main.cs:66857-66864`) =
        // (int)(27000/dayRate), `Next(num6 * 4)`.
        let day_rate = app.world.day_rate().max(1);
        let mut num3 = (450000.00000000006f64 / day_rate as f64) as i32;
        num3 /= 2;
        let num6 = (27000.0f64 / day_rate as f64) as i32;
        let mut twin = UnifiedRandom::new(app.world.seed as i32);
        // The rain section's start arms (`Main.cs:66726-66761`) precede the
        // slime roll inside the same `:66726` else-if arm; the fixture is
        // above `worldSurface > 50` and its 200-HP player passes
        // `statLifeMax >= 120`, so the ×5.75 roll draws.
        let cloud_bg = app.cloud_field.cloud_bg_active;
        twin_rain_start_arms(day_rate, cloud_bg, &mut twin);
        let slime_fired = twin.next_max(num3) == 0;
        // A hit runs `StartSlimeRain`'s `Next(32400, 54000)` (`:66603`).
        if slime_fired {
            let _duration = twin.next_range(32400, 54000);
        }
        update_world_tick(&mut app, STEP);
        // scene_1509: `Sandstorm.UpdateTime` (`Main.cs:66803`) follows the
        // slime roll on the shared stream, ahead of the travel roll.
        twin_sandstorm(&app, &mut twin);
        let _travel_fired = twin.next_max(num6 * 4) == 0;
        // The homeless-arrival roll closes the tick's `Main.rand` draws
        // (`Main.cs:66882-66901`, roll at `:66896`: `Next((int)(27000.0 / dayRate))`).
        let _homeless = twin.next_max(num6);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            twin,
            "the tick consumed exactly Next(num3) + Next(18000) + Next(num6*4) from UpdateTime"
        );
        assert_eq!(
            app.world.slime_rain, slime_fired,
            "the roll decided the slime rain"
        );
    }

    /// DW-2.1 (boundary): an afternoon tick consumes NOTHING from the
    /// slime/travel rolls — the slime roll's `time < 27000` gate and the
    /// travel roll's day gate both refuse, no crossing fires, and the slime
    /// clock sits at zero. The ONLY `UpdateTime` draw is scene_1509's
    /// `Sandstorm.UpdateTime` baseline (`Main.cs:66803`: `Next(18000)`).
    /// Draw ledger (decompiled 1.4.6.2): exactly 1 draw — `GameContent/Events/Sandstorm.cs:71`
    /// `Next(18000)`, reached at `Main.cs:66803`. The slime roll refuses on
    /// `time < 27000` (`Main.cs:66762`), the travel/homeless rolls on
    /// `time < 27000` (`:66855`/`:66888`), and the rain start arms need
    /// `worldSurface > 50` (`:66682`; the 8x8 fixture surface is 2).
    #[test]
    fn test_dw_2_1_afternoon_tick_consumes_no_update_time_draws() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.day_time = true;
        app.world.time = 30000.0;
        update_world_tick(&mut app, STEP);
        let mut twin = UnifiedRandom::new(app.world.seed as i32);
        twin_sandstorm(&app, &mut twin);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            twin,
            "the afternoon tick drew only the sandstorm severity gate"
        );
    }

    /// DW-2.2: the meteor resolution rides `UpdateTime` — with the flag up,
    /// the tick's `HandleMeteorFall` arm draws `drop_meteor` + `meteor`
    /// from the named stream (a clone replayed through the same calls pins
    /// the exact draw sequence — a20-s13-3; every other stage stream stays
    /// pristine), the flag clears and the ore lands.
    /// Draw ledger (decompiled 1.4.6.2): `GameContent/Events/Sandstorm.cs:71` `Next(18000)`
    /// (call at `Main.cs:66803`) + `HandleMeteorFall` (`Main.cs:66982`): the
    /// `WorldGen.dropMeteor` site pick's draw loop and the conditional
    /// `Next(3)` (`:67338`, only on a failed pick). The pick's draw count is
    /// seed/data dependent, so the replay clone pins the exact sequence.
    #[test]
    fn test_dw_2_2_meteor_resolve_rides_the_update_time_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut big = tr_core::World::new("t".into(), 400, 400);
        for x in 0..400 {
            for y in 120..400 {
                let i = big.index(x, y);
                big.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                big.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        big.compute_column_surface();
        big.time = 17000.0; // > 16200: the resolve window
        big.day_time = false; // `HandleMeteorFall` is night-only (`:66903`)
        big.spawn_meteor = true;
        app.world = big;
        // `HandleMeteorFall`'s pick needs an active player box (`WorldGen.cs:6196-6203`,
        // `drop_meteor` refuses an empty list); put it far outside any impact
        // box so it never vetoes the landing.
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = -100_000.0;
        player.y = -100_000.0;
        app.player = Some(player);
        // a20-s13-3 — pin the draw SHAPE, not just "the stream moved": on this
        // night tick the only `UpdateTime` draws are the sandstorm baseline
        // and one `resolve` (`drop_meteor`'s pick + the conditional
        // `Next(3)`), so a clone replayed through the same calls must leave
        // the twin in exactly the tick's stream state — a missing or extra
        // draw fails.
        let mut replay_world = app.world.clone();
        let mut twin = UnifiedRandom::new(app.world.seed as i32);
        twin_sandstorm(&app, &mut twin);
        let meteor_time = super::post_tick_time(&app, STEP);
        let players: Vec<[f32; 4]> = app
            .player
            .as_ref()
            .map(|p| {
                let (cx, cy) = p.center();
                vec![[cx - 1022.0, cy - 639.0, 2044.0, 1278.0]]
            })
            .unwrap_or_default();
        // `WorldGen.cs:6305`: `meteor(int i, int j, bool ignorePlayers = false)`
        // — `dropMeteor`'s call (`:6282`) keeps the default false.
        let ignore_players = false;
        assert!(tr_core::worldgen::meteor::resolve(
            &mut replay_world,
            meteor_time,
            &mut twin,
            &[],
            &players,
            ignore_players,
        ));
        update_world_tick(&mut app, STEP);
        assert!(!app.world.spawn_meteor, "the flag cleared");
        let ore = app
            .world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == tr_core::worldgen::meteor::METEORITE)
            .count();
        assert!(ore > 100, "the ore landed ({ore})");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            twin,
            "the tick consumed exactly the resolve draw sequence (a20-s13-3)"
        );
        // Every OTHER stage stream is untouched (the binding choice).
        for key in crate::app::RngKey::ALL {
            if key == crate::app::RngKey::UpdateTime {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(app.world.seed as i32),
                "{} stayed pristine",
                key.name()
            );
        }
    }

    /// E3-4 (`audit_E3.md`): `WorldGen.HandleMeteorFall` runs only inside
    /// `UpdateTime`'s `if (!Main.dayTime)` branch (`Main.cs:66903-66983`,
    /// call at `:66982`). A `spawn_meteor` raised in daylight (orb-boss death,
    /// `NPC.cs:80410-80413`) must survive until the next night — the port used
    /// to resolve it on the same daylight tick.
    #[test]
    fn e3_4_daytime_holds_the_meteor_until_night() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::World::new("t".into(), 400, 400);
        w.world_surface = 120.0;
        w.time = 17000.0; // past the 16200 window, but still DAY
        w.day_time = true;
        w.spawn_meteor = true;
        app.world = w;
        update_world_tick(&mut app, STEP);
        assert!(
            app.world.spawn_meteor,
            "daylight keeps the flag: HandleMeteorFall is night-only"
        );
        assert_eq!(
            app.world
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == tr_core::worldgen::meteor::METEORITE)
                .count(),
            0,
            "no ore landed in daylight"
        );
        // The night flip resolves it (the companion tick).
        app.world.day_time = false;
        update_world_tick(&mut app, STEP);
        assert!(!app.world.spawn_meteor, "the night tick resolves the flag");
    }

    /// W4-g85 final: the dusk bookend's full meteor gate (`Main.cs:67071-67078`,
    /// `meteor_night_bookend`): the smash flag alone
    /// never meteors — the roll reads `downedBoss2` (armed by the
    /// orb-boss DEATH, `NPC.cs:80410-80414`), the `Next(50)` draws even when
    /// the flag is down, and a no-surface world (`worldSurface <= 50`,
    /// `Main.cs:2998`) cancels the raise. The crossing arm itself is the
    /// recorded dead arm (ANALYSIS S1-A-10's follow-up row — the clock
    /// advances in `time_phase` before this tick); the helper keeps the
    /// gate faithful and directly witnessable.
    /// Draw ledger (decompiled 1.4.6.2): the bookend itself draws exactly 1
    /// — `Main.cs:67071` `rand.Next(50)`, the leftmost operand, so it
    /// consumes even when `downedBoss2`/`netMode` refuse the raise; the
    /// `!isThereAWorldSurface` cancel (`:67075-67078`) draws nothing.
    #[test]
    fn w4_g85_the_meteor_bookend_gates_on_boss_death_and_surface() {
        // Find the seed whose FIRST UpdateTime draw hits Next(50) == 0.
        let hit_seed = (0i32..5000)
            .find(|&s| UnifiedRandom::new(s).next_max(50) == 0)
            .expect("a first-draw hit seed exists");
        // (a) The smash flag UP but no boss death: the draw runs, no raise.
        let mut app = flow_app(None, vec![], vec![]);
        app.rngs = crate::app::rng::NamedRngs::new(hit_seed);
        // A real surface (`> 50`, `Main.cs:2998`) so the no-surface cancel
        // below is the ONLY gate refusing the raise.
        app.world.world_surface = 200.0;
        app.world.shadow_orb_smashed = true;
        app.world.downed_eow = false;
        let before = app.rngs.stream(crate::app::RngKey::UpdateTime).clone();
        meteor_night_bookend(&mut app);
        assert!(
            !app.world.spawn_meteor,
            "the smash flag alone never raises spawnMeteor — downedBoss2 gates"
        );
        assert_ne!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            before,
            "the Next(50) drew even with the boss flag down (leftmost operand)"
        );
        // (b) The boss death armed: the same seed's hit raises the flag.
        let mut app2 = flow_app(None, vec![], vec![]);
        app2.rngs = crate::app::rng::NamedRngs::new(hit_seed);
        app2.world.world_surface = 200.0;
        app2.world.downed_eow = true;
        meteor_night_bookend(&mut app2);
        assert!(app2.world.spawn_meteor, "the 1/50 hit + downedBoss2 raises");
        // (c) The no-surface cancel (`:67075-67078`): worldSurface <= 50
        // clears even a hit raise.
        let mut app3 = flow_app(None, vec![], vec![]);
        app3.rngs = crate::app::rng::NamedRngs::new(hit_seed);
        app3.world.downed_eow = true;
        app3.world.world_surface = 50.0;
        meteor_night_bookend(&mut app3);
        assert!(
            !app3.world.spawn_meteor,
            "!isThereAWorldSurface cancels the bookend raise"
        );
        // (d) The live resolution half: a boss-death flag mid-morning
        // resolves on the tick (`HandleMeteorFall`, time > 16200) — the
        // DW-2.2 test pins the stream; here just the flag lifecycle.
        let mut app4 = flow_app(None, vec![], vec![]);
        app4.world.day_time = false;
        app4.world.time = 17000.0;
        app4.world.spawn_meteor = true;
        update_world_tick(&mut app4, STEP);
        assert!(!app4.world.spawn_meteor, "the morning tick resolved the flag");
    }

    /// DW-2.3: two same-seed runs of `update_world_tick` produce identical
    /// worlds and identical stream states — the weather group's determinism
    /// pair.
    /// Draw ledger (decompiled 1.4.6.2): 4 draws in the prefix test's fixture
    /// order — `Main.cs:66782` slime `Next(num3)` (or 5 with
    /// `Next(32400, 54000)` on a hit, `Main.cs:66603`), `GameContent/Events/Sandstorm.cs:71`
    /// `Next(18000)` (call `Main.cs:66803`), `Main.cs:66864` travel
    /// `Next(num6 * 4)`, `Main.cs:66896` homeless `Next(num6)`.
    #[test]
    fn test_dw_2_3_weather_tick_determinism_pair() {
        let mut a = flow_app(None, vec![], vec![]);
        let mut b = flow_app(None, vec![], vec![]);
        for app in [&mut a, &mut b] {
            app.world.day_time = true;
            app.world.time = 10000.0;
            // a20-s13-4 — above `Main.cs:2998`'s `worldSurface > 50.0`
            // gate so the slime/travel rolls really execute (the old 8x8
            // fixture left the whole block gated off and the pair compared
            // an empty tick).
            app.world.world_surface = 200.0;
            let mut player = crate::player::Player::spawn(&app.world);
            player.max_hp = 200;
            player.stat_defense = 10;
            app.player = Some(player);
        }
        update_world_tick(&mut a, STEP);
        update_world_tick(&mut b, STEP);
        assert_eq!(a.world.tiles, b.world.tiles, "tile grids diverged");
        assert_eq!(
            (a.world.world_surface, a.world.rock_layer),
            (b.world.world_surface, b.world.rock_layer)
        );
        assert_eq!(
            (
                a.world.slime_rain,
                a.world.slime_rain_time,
                a.world.slime_rain_kills
            ),
            (
                b.world.slime_rain,
                b.world.slime_rain_time,
                b.world.slime_rain_kills
            ),
            "the slime-rain state matches"
        );
        assert_eq!(
            *a.rngs.stream(crate::app::RngKey::UpdateTime),
            *b.rngs.stream(crate::app::RngKey::UpdateTime),
            "the UpdateTime streams match"
        );
        // And every other stage stream matches across the pair.
        for key in crate::app::RngKey::ALL {
            assert_eq!(
                *a.rngs.stream(key),
                *b.rngs.stream(key),
                "{} matches across the pair",
                key.name()
            );
        }
        // a20-s13-4 — not behaviour-blind: pin the exact `UpdateTime` state
        // (the DW-2.1 twin shape) so deleting the slime/travel/homeless roll
        // fails even though the two halves would still agree.
        let mut twin = UnifiedRandom::new(a.world.seed as i32);
        let day_rate = a.world.day_rate().max(1);
        // The rain start arms (`Main.cs:66726-66761`) draw ahead of the slime
        // roll; the 200-HP fixture player keeps the `>= 120` gate open.
        let cloud_bg = a.cloud_field.cloud_bg_active;
        twin_rain_start_arms(day_rate, cloud_bg, &mut twin);
        let mut num3 = (450000.00000000006f64 / day_rate as f64) as i32;
        num3 /= 2;
        let slime_fired = twin.next_max(num3) == 0;
        if slime_fired {
            let _duration = twin.next_range(32400, 54000);
        }
        twin_sandstorm(&a, &mut twin);
        let num6 = (27000.0f64 / day_rate as f64) as i32;
        let _travel_fired = twin.next_max(num6 * 4) == 0;
        let _homeless = twin.next_max(num6);
        assert_eq!(
            *a.rngs.stream(crate::app::RngKey::UpdateTime),
            twin,
            "the tick consumed Next(num3) + Next(18000) + Next(num6*4) + Next(num6) (a20-s13-4)"
        );
        assert_eq!(
            a.world.slime_rain, slime_fired,
            "the roll decided the slime rain"
        );
    }

    /// The batch-review blocker's edge case, now executed:
    /// `Main.StopSlimeRain`'s SP/host arm (`Main.cs:66623-66656`) sets the clock
    /// to `-Next(3024, 6048) * 100` (`:66641`) — ONE integer draw, negated
    /// and scaled. Twin equality pins the draw shape (the stream consumed
    /// exactly one `Next(3024, 6048)`), the exact seed-42 value pins the
    /// ×100 arithmetic, and the already-down no-op arm (`:66625-66628`)
    /// consumes nothing.
    #[test]
    fn the_stop_slime_rain_cooldown_is_one_next3024_6048_draw() {
        let mut world = tr_core::World::new("t".into(), 8, 8);
        world.slime_rain = true;
        world.slime_rain_time = 100.0; // a positive (raining) clock
        let mut rng = UnifiedRandom::new(42);
        crate::world_sim::weather::stop_slime_rain(&mut world, &mut rng);
        // The twin: exactly one `Next(3024, 6048)` draw, ×100 negative.
        let mut twin = UnifiedRandom::new(42);
        let want = -(twin.next_range(3024, 6048) as f64) * 100.0;
        assert_eq!(
            rng, twin,
            "the cooldown consumed exactly one Next(3024, 6048) draw"
        );
        assert!(!world.slime_rain, "the rain is down");
        assert_eq!(
            world.slime_rain_time, want,
            "the -Next(3024,6048)*100 clock"
        );
        assert_eq!(want, -504_400.0, "the seed-42 draw is 5044");
        // The already-down no-op arm (`Main.cs:66625-66628`) draws nothing
        // and leaves the cooldown alone.
        let pristine = rng.clone();
        crate::world_sim::weather::stop_slime_rain(&mut world, &mut rng);
        assert_eq!(rng, pristine, "the !slime_rain guard draws nothing");
        assert_eq!(world.slime_rain_time, want, "the cooldown untouched");
        // The announcement arms here because every C# SP/host `StopSlimeRain()`
        // caller uses the default `announce: true` (:49564, :66689,
        // NPC.cs:80365) — the 420 arm itself sits under `if (announce)`
        // (`:66645-66648`). The client branch (`netMode == 1`,
        // `:66629-66635`) returns BEFORE the draw/warning; the callers
        // (`npcs.rs` King Slime death, `debug_panel.rs`) take that branch.
        assert_eq!(world.slime_warning_time, super::SLIME_WARNING_DELAY);
    }

    #[test]
    fn the_client_king_death_stop_slime_rain_has_no_draw_or_warning() {
        // `Main.cs:66629-66635`: a `netMode == 1` client clears the rain
        // with `slimeRainTime = 0.0` and no `Next(3024, 6048)` draw and no
        // `slimeWarningTime = 420`; the King-death caller
        // (`NPC.cs:80362-80367`) takes that branch on a client.
        let mut app = client_role_app();
        let mut big = tr_core::World::new("t".into(), 64, 200);
        for x in 0..64 {
            for y in 120..200 {
                let i = big.index(x, y);
                big.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                big.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        big.compute_column_surface();
        big.slime_rain = true;
        big.slime_rain_time = 30000.0;
        big.slime_warning_time = 0;
        app.world = big;
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 200;
        app.player = Some(player);
        let mut king = crate::npc::Npc::new(
            crate::npc::NpcKind::KingSlime,
            30.0 * 16.0,
            118.0 * 16.0,
            1,
            0.0,
        );
        king.hp = 0;
        app.npcs.push(king);
        crate::world_sim::npcs::update_npcs(&mut app, 1.0 / 60.0);
        // `NPC.cs:79786`: `NPCLoot()` returns immediately on `netMode == 1`,
        // so a client never reaches `DoDeathEvents` case 50 (`:80362-80367`)
        // and does not call `StopSlimeRain` locally; the host's authoritative
        // `7 WorldInfo` (sent by the host's `StopSlimeRain`) clears the rain.
        assert!(app.world.slime_rain, "a client skips the host death events");
        assert_eq!(
            app.world.slime_rain_time, 30000.0,
            "client keeps the synced clock until 7 WorldInfo"
        );
        assert_eq!(
            app.world.slime_warning_time, 0,
            "client arms no 420-tick warning"
        );
    }

    /// S1-E-37: `StartSlimeRain`'s own gates (`Main.cs:66578-66621`) — the
    /// surface, the rain, the already-raining arm and the `slimeRainTime <= 0`
    /// re-arm. The panel used to hardcode 43200 with none of these.
    #[test]
    fn s1_e_37_start_slime_rain_gates_and_rearm() {
        let mut world = tr_core::World::new("t".into(), 64, 64);
        let mut rng = UnifiedRandom::new(7);
        // `!Main.isThereAWorldSurface` (`:66580`).
        world.world_surface = 0.0;
        assert!(!super::start_slime_rain(&mut world, false, &mut rng));
        assert!(!world.slime_rain);
        // `Main.raining` (`:66597-66600`).
        world.world_surface = 200.0;
        assert!(!super::start_slime_rain(&mut world, true, &mut rng));
        assert!(!world.slime_rain);
        // The real start: one `Next(32400, 54000)` draw.
        let mut twin = UnifiedRandom::new(7);
        let want = twin.next_range(32400, 54000) as f64;
        assert!(super::start_slime_rain(&mut world, false, &mut rng));
        assert_eq!(world.slime_rain_time, want);
        assert!(want >= 32400.0 && want < 54000.0, "the band: {want}");
        // Already raining (`:66580`) — no draw, no change.
        let pristine = rng.clone();
        assert!(!super::start_slime_rain(&mut world, false, &mut rng));
        assert_eq!(rng, pristine, "the slimeRain guard draws nothing");
        // A live duration survives the call (`:66601-66604` re-arms only a
        // spent clock) — the `announce: false` save/network path relies on it.
        world.slime_rain = false;
        world.slime_rain_time = 40000.0;
        assert!(super::start_slime_rain(&mut world, false, &mut rng));
        assert_eq!(
            world.slime_rain_time, 40000.0,
            "a positive clock is not re-rolled"
        );
        // a20-s11-2 — the `announce: false` save/network path arms no
        // warning (`Main.cs:66610-66618`: the 420-tick arm sits inside
        // `if (announce)`), while the kill-counter reset stays unconditional
        // (`:66606`). The load path's `Main.StartSlimeRain(announce: false)`
        // (`WorldFile.cs:783-786`) relies on this.
        world.slime_rain = false;
        world.slime_rain_time = 0.0;
        world.slime_warning_time = 0;
        world.slime_rain_kills = 55;
        assert!(super::start_slime_rain_announce(
            &mut world,
            false,
            false,
            &mut rng
        ));
        assert_eq!(
            world.slime_warning_time, 0,
            "announce: false arms no 420-tick warning"
        );
        assert_eq!(world.slime_rain_kills, 0, "the kill reset is unconditional");
    }

    /// W4-f39 (folded, final phase) — `StartSlimeRain`'s `:66580` gate
    /// fixes: the REMIX seed refuses outright (the port HAS the flag,
    /// `World.seeds`), and `isThereAWorldSurface` is EXCLUSIVE
    /// `worldSurface > 50.0` (`Main.cs:2998`) — a 1..50-tile surface
    /// refuses too (the earlier `<= 0.0` check let it through).
    #[test]
    fn the_f39_start_slime_rain_remix_and_surface_gate() {
        let mut world = tr_core::World::new("t".into(), 64, 64);
        let mut rng = UnifiedRandom::new(7);
        // The exclusive surface boundary: 50.0 refuses, 50.1 passes.
        world.world_surface = 50.0;
        let pristine = rng.clone();
        assert!(!super::start_slime_rain(&mut world, false, &mut rng));
        assert_eq!(rng, pristine, "the gate draws nothing");
        world.world_surface = 50.1;
        assert!(super::start_slime_rain(&mut world, false, &mut rng));
        // The remix refusal — draw-free, even with a valid surface.
        let mut remix = tr_core::World::new("r".into(), 64, 64);
        remix.world_surface = 200.0;
        remix.seeds |= tr_core::seeds::SeedFlags::REMIX;
        let mut rng2 = UnifiedRandom::new(7);
        let pristine2 = rng2.clone();
        assert!(!super::start_slime_rain(&mut remix, false, &mut rng2));
        assert!(!remix.slime_rain);
        assert_eq!(rng2, pristine2, "the remix gate draws nothing");
    }

    /// W4-f39 (folded, final phase) — the `Main.cs:66682` surface gate wraps the
    /// slime CLOCK: in a surface-less world (`worldSurface <= 50`, no
    /// remix) the positive duration does NOT decay and the negative
    /// cooldown does NOT climb — the pre-fold port decayed unconditionally.
    #[test]
    fn the_f39_surface_gate_wraps_the_slime_clock() {
        let mut app = flow_app(None, vec![], vec![]);
        // flow_app's 8x8 world has worldSurface 2.0 (`height * 0.25`) — below the >50 gate.
        app.world.slime_rain = true;
        app.world.slime_rain_time = 100.0;
        update_world_tick(&mut app, STEP);
        assert_eq!(
            app.world.slime_rain_time, 100.0,
            "the clock freezes without a surface (`:66682`)"
        );
        assert!(app.world.slime_rain, "no expiry stop either");
        app.world.slime_rain_time = -100.0;
        update_world_tick(&mut app, STEP);
        assert_eq!(app.world.slime_rain_time, -100.0, "the cooldown frozen too");
        // With a surface the clock decays again (dayRate 1).
        app.world.world_surface = 200.0;
        app.world.slime_rain_time = 100.0;
        update_world_tick(&mut app, STEP);
        assert_eq!(app.world.slime_rain_time, 99.0, "the gated clock decays");
    }

    /// W4-f39 (folded, final phase) — the ladder samples its arm ONCE
    /// (`Main.cs:66700`/`:66726`): a rain that EXPIRES inside
    /// `Rain::update_time` this tick leaves the tick in the raining arm —
    /// the slime morning roll stays closed until the NEXT tick, even with
    /// a fire-seeded `UpdateTime` stream and every other gate open.
    #[test]
    fn the_f39_expiring_rain_does_not_open_the_slime_roll_this_tick() {
        // A seed whose FIRST UpdateTime draw hits Next(450000): the raining
        // first tick never reads it (the roll is ladder-gated), so the reset
        // before the NEXT tick hands the roll the same hit as its first draw.
        let fire = (1..2_000_000i32)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(450_000) == 0
            })
            .expect("a 450000 first-draw seed exists");
        let mut app = flow_app(None, vec![], vec![]);
        app.world.world_surface = 200.0;
        app.world.day_time = true;
        app.world.time = 1000.0;
        app.world.downed_slime_king = true; // num3 = 450000 at dayRate 1
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 200;
        player.stat_defense = 10; // fight-ready
        app.player = Some(player);
        // A resident Travelling Merchant silences the visit roll (step 7) —
        // the tick's other UpdateTime consumer is the homeless-arrival roll
        // (`Main.cs:66890-66896`).
        app.npcs.push(crate::npc::Npc::new(
            crate::npc::NpcKind::TravellingMerchant,
            4.0 * 16.0,
            2.0 * 16.0,
            1,
            0.0,
        ));
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
        // The rain expires THIS tick: rainTime 1 → 0 → StopRain.
        app.rain = Rain::with_forced(9, None, false);
        app.rain.restore_saved(true, 1, 0.8);
        update_world_tick(&mut app, STEP);
        assert!(!app.rain.is_raining(), "the rain expired");
        assert!(
            !app.world.slime_rain,
            "the roll stayed closed — the tick entered RAINING (`:66700`)"
        );
        // The stream advanced ONLY by scene_1509's `Sandstorm.UpdateTime`
        // baseline (`:66803`) and the homeless roll (the expiry's StopRain
        // draws nothing on UpdateTime; the strength roll never ran; the ladder
        // kept the slime roll closed).
        let mut after_first = UnifiedRandom::new(fire);
        twin_sandstorm(&app, &mut after_first);
        let _homeless = after_first.next_max(27_000);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            after_first,
            "the raining-arm tick consumed only the sandstorm + homeless draws — no slime draw"
        );
        // NEXT tick: not raining at entry, the same fire prefix fires the roll
        // (the sandstorm draw precedes it in stream order only AFTER the roll).
        // A calm rig silences the rain START arms deterministically (the
        // `with_forced` test hook — the witness pins the UpdateTime gate,
        // not the rain scheduler's own rolls).
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
        app.rain = Rain::with_forced(9, None, true);
        update_world_tick(&mut app, STEP);
        assert!(app.world.slime_rain, "the next tick's roll fires");
        assert!(app.world.slime_rain_time > 0.0, "the duration armed");
    }

    /// W4-f39 (folded, final phase) — the rain→slime-rain EVENT gate: a
    /// live `Main.raining` closes the morning roll (`:66762`'s first term,
    /// LIVE — and the `:66700` arm never runs while raining); a live
    /// `slimeRain` closes the rain START arms in turn (`:66726`'s first
    /// term). The two events are mutually exclusive through the ladder.
    /// a14-188: the start-arm roll (`rand.Next((int)(num2 * 5.75))`,
    /// `Main.cs:66749`) draws from the named `UpdateTime` stream
    /// (`SwapRandom("UpdateTime")`, `Main.cs:18075-18077`), NOT from Rain's
    /// private splitmix — the fire seed is installed on
    /// `RngKey::UpdateTime`, where `Next(496800)` is evaluated.
    #[test]
    fn the_f39_rain_and_slime_rain_are_mutually_exclusive() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.world_surface = 200.0;
        app.world.day_time = true;
        app.world.time = 1000.0;
        app.world.downed_slime_king = true;
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 200;
        player.stat_defense = 10;
        app.player = Some(player);
        // A live rain with a long clock: no slime start, however many ticks.
        app.rain = Rain::with_forced(9, None, false);
        app.rain.restore_saved(true, 86_400, 0.8);
        for _ in 0..5 {
            update_world_tick(&mut app, STEP);
        }
        assert!(!app.world.slime_rain, "the live rain blocks the slime roll");
        // The reverse: a live slime rain closes the rain start arms
        // (`:66726`'s `!Main.slimeRain` term). The fire seed's FIRST draw on
        // the named `UpdateTime` stream is a ×5.75 hit (`Next((int)(86400 *
        // 5.75)) == 0` at dayRate 1), so on a dry, slime-free tick it starts
        // the rain.
        let fire = 224_892i32;
        assert_eq!(
            UnifiedRandom::new(fire).next_max(496_800),
            0,
            "the fire seed hits the start-arm bound on its first UpdateTime draw"
        );
        // Positive control: the same seed starts the rain when the gate is
        // open — proves the witness below is not vacuous (a14-188).
        {
            let mut open = flow_app(None, vec![], vec![]);
            open.world.world_surface = 200.0;
            open.world.day_time = true;
            open.world.time = 1000.0;
            let mut player = crate::player::Player::spawn(&open.world);
            player.max_hp = 200;
            open.player = Some(player);
            *open.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
            open.rain = Rain::with_forced(9, None, false);
            update_world_tick(&mut open, STEP);
            assert!(open.rain.is_raining(), "the fire seed fires the start arm");
        }
        // The gate: with `Main.slimeRain` up the same seed starts nothing.
        // Rain stays on its own drop-stream splitmix — `Rain::with_forced(9,
        // None, false)` as before; the `UpdateTime` stream holds the fire.
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
        app.rain = Rain::with_forced(9, None, false);
        app.world.slime_rain = true;
        app.world.slime_rain_time = 40_000.0;
        update_world_tick(&mut app, STEP);
        assert!(
            !app.rain.is_raining(),
            "the live slime rain blocks the start arms"
        );
        assert_ne!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            UnifiedRandom::new(fire),
            "the tick still consumed its non-start-arm UpdateTime draws"
        );
    }

    /// S1-E-37: `Main.UpdateSlimeRainWarning` (`Main.cs:67345-67363`) — the
    /// 420-tick countdown, then `Lang.gen[74]` while the clock is positive and
    /// `Lang.gen[75]` once it has gone negative.
    #[test]
    fn s1_e_37_the_slime_warning_counts_down_and_picks_the_text() {
        let mut world = tr_core::World::new("t".into(), 64, 64);
        assert_eq!(super::update_slime_rain_warning(&mut world), None, "idle");
        world.slime_warning_time = 2;
        world.slime_rain_time = 30000.0;
        assert_eq!(super::update_slime_rain_warning(&mut world), None);
        assert_eq!(world.slime_warning_time, 1);
        assert_eq!(
            super::update_slime_rain_warning(&mut world),
            Some("LegacyWorldGen.74"),
            "a positive clock = 'Slime is falling from the sky!'"
        );
        assert_eq!(world.slime_warning_time, 0);
        // The stopped arm picks the other row.
        world.slime_warning_time = 1;
        world.slime_rain_time = -504_400.0;
        assert_eq!(
            super::update_slime_rain_warning(&mut world),
            Some("LegacyWorldGen.75"),
            "a negative clock = 'Slime has stopped falling from the sky.'"
        );
    }

    /// The King-death caller (`NPC.cs:80362-80367`'s case 50 through the
    /// port's kill path, npcs.rs) consumes its duration draw from the
    /// `UpdateNPCs` stream — `checkDead` runs inside `NPC.UpdateNPC` under
    /// the `UpdateNPCs` swap (`Main.cs:17767-17769`) — and the rain goes
    /// down with the same negated-×100 cooldown. W4-f32 DOC-SWEEP re-pin:
    /// the stop now rides INSIDE `DoDeathEvents` (`NPC.cs:80362-80367`),
    /// i.e. AFTER the King's `NPCLoot_DropItems` draws and BEFORE the
    /// money/heals/boss-potion draws — the twin replays the loot half
    /// through the same seam, then reads the stop's `Next(3024, 6048)`.
    #[test]
    fn the_king_death_stops_the_slime_rain_on_the_update_npcs_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut big = tr_core::World::new("t".into(), 64, 200);
        for x in 0..64 {
            for y in 120..200 {
                let i = big.index(x, y);
                big.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                big.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        big.compute_column_surface();
        big.slime_rain = true;
        big.slime_rain_time = 30000.0;
        app.world = big;
        let mut player = crate::player::Player::spawn(&app.world);
        player.max_hp = 200;
        app.player = Some(player);
        let mut king = crate::npc::Npc::new(
            crate::npc::NpcKind::KingSlime,
            30.0 * 16.0,
            118.0 * 16.0,
            1,
            0.0,
        );
        king.hp = 0; // dead on arrival — the kill path runs this tick
        app.npcs.push(king.clone());

        // The twin app replays the EXACT death-batch pre-`DoDeathEvents`
        // `UpdateNPCs` draws (the dust burst, HitEffect, death cue and
        // `NPCLoot`) through the shared test seam, then reads the stop's
        // `Next(3024, 6048)` from the same stream. The world is cloned so the
        // loot engine reads the identical seed/flags/tiles.
        let mut twin_app = flow_app(None, vec![], vec![]);
        twin_app.world = app.world.clone();
        let mut twin_player = crate::player::Player::spawn(&twin_app.world);
        twin_player.max_hp = 200;
        twin_app.player = Some(twin_player);
        crate::world_sim::npcs::death_draws_before_event(&mut twin_app, &king);
        let want_cooldown = -(twin_app
            .rngs
            .stream(crate::app::RngKey::UpdateNpcs)
            .next_range(3024, 6048) as f64)
            * 100.0;

        crate::world_sim::npcs::update_npcs(&mut app, 1.0 / 60.0);

        assert!(app.world.downed_slime_king, "the boss flag raised");
        assert!(!app.world.slime_rain, "the King's death stopped the rain");
        assert_eq!(
            app.world.slime_rain_time, want_cooldown,
            "the negated-×100 cooldown from the UpdateNPCs draw after the loot"
        );
        // The stream sits past the twin by the post-stop draws (the money,
        // the heals, the boss potions/hearts — the C# tail after case 50).
        assert_ne!(
            *app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            *twin_app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            "the death tick drew past the stop (money/heals/potions follow)"
        );
        // The weather stream is untouched by the kill path (the two callers'
        // streams differ exactly as the C#'s swaps make them).
        // A05-0010 — the `npcs` phase no longer draws the daytime homeless
        // roll (`Main.cs:66896`) from `UpdateTime` (it belongs to
        // `weather::update_world_time` / the `time_phase` town check), so the
        // stream stays exactly at the seed.
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            UnifiedRandom::new(app.world.seed as i32),
            "update_npcs draws nothing from the UpdateTime stream (A05-0010)"
        );
    }

    // --- AUDIT3 F300: role gates, lantern clamp order, meteor client arm,
    // and the F098-c1027 Old Man exclusion follow-up. ---

    /// An `App` in the Host role (`Main.netMode == 2`) on an ephemeral
    /// loopback listener.
    fn host_role_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        app.net = crate::app::NetRole::Host(server);
        app
    }

    /// An `App` in the Client role (`Main.netMode == 1`), connected to a
    /// throwaway loopback host.
    fn client_role_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        let addr = server.addr().to_string();
        app.net = crate::app::NetRole::Client(
            crate::net::Client::connect(&addr).expect("loopback connect"),
        );
        app
    }

    /// A09-0213 — `Main.cs:60373` `if (netMode != 2 && currentDayRateIteration == 0)`:
    /// the `netMode == 2` guard is the C# dedicated server process only; the
    /// port's `NetRole::Host` folds Host & Play's netMode-1 client
    /// (`Main.cs:53415` → `Netplay.cs:707`), so the host's local player runs
    /// the thunder arm, and only `dayRate == 0` skips it. (Replaces the old
    /// `c2913_thunder_chain_gates_off_on_host`, which pinned the wrong gate.)
    #[test]
    fn a09_0213_host_play_runs_the_thunder_chain() {
        assert!(thunder_chain_runs(1), "SP runs the chain");
        assert!(thunder_chain_runs(60));
        assert!(!thunder_chain_runs(0), "dayRate == 0 never enters the loop");
        // The live `thunderDelay` countdown on a Host & Play app (local player
        // present) is witnessed in `rain.rs::a09_0213_host_play_runs_the_thunder_arm`.
        let mut host = host_role_app();
        super::update_world_weather(&mut host, STEP);
    }

    #[test]
    fn c2914_weather_early_return_role_menu_truth_table() {
        // `Main.cs:60490-60493`: `if (netMode == 1 || (netMode != 2 && gameMenu))
        // return;`; `:17499` + `:13445-13448`: `updateCloudLayer` is gated on
        // `!(netMode == 1 || (netMode == 0 && gameMenu))` — the same test.
        assert!(weather_after_early_return(false, false, false), "SP in-world runs");
        assert!(!weather_after_early_return(false, false, true), "SP menu skips");
        assert!(!weather_after_early_return(true, false, false), "client skips");
        assert!(!weather_after_early_return(true, false, true), "client in menu skips");
        assert!(weather_after_early_return(false, true, false), "host runs");
        assert!(
            weather_after_early_return(false, true, true),
            "host ignores gameMenu (netMode == 2)"
        );
    }

    #[test]
    fn c2914_client_drifts_only_and_skips_the_cloud_layer_and_tail() {
        // Client (`netMode == 1`): the `:60470-60489` drift runs; the `:60490`
        // early return skips the wind target walk, the cloud-count tail and
        // `updateCloudLayer` (`:17499`/`:13445`).
        let mut client = client_role_app();
        client.camera.y = 50_000.0; // keep the Star/Cloud block out of this witness
        client.wind.speed_target = 0.5;
        client.wind.speed_current = 0.0;
        client.wind.counter = 5;
        client.cloud_field.cloud_bg_active = 500.0;
        let global_before = client.rngs.global().peek();
        super::update_world_weather(&mut client, STEP);
        assert!(
            client.wind.speed_current > 0.0,
            "the windSpeedCurrent drift still runs on a client"
        );
        assert_eq!(client.wind.wind_counter(), 5, "the target walk is skipped");
        assert_eq!(client.wind.speed_target.to_bits(), 0.5f32.to_bits());
        assert_eq!(
            client.cloud_field.cloud_bg_active, 500.0,
            "updateCloudLayer is skipped on a client"
        );
        assert_eq!(
            client.rngs.global().peek(),
            global_before,
            "no updateCloudLayer / cloud-count tail draws on a client"
        );

        let mut host = host_role_app();
        host.camera.y = 50_000.0;
        host.wind.speed_target = 0.5;
        host.wind.speed_current = 0.0;
        host.wind.counter = 5;
        host.cloud_field.cloud_bg_active = 500.0;
        super::update_world_weather(&mut host, STEP);
        assert_eq!(host.wind.wind_counter(), 4, "the target walk runs on a host");
        assert!(
            host.cloud_field.cloud_bg_active < 500.0,
            "updateCloudLayer runs on a host"
        );
    }

    #[test]
    fn c2914_lantern_clamp_sits_in_update_time_not_in_the_weather_half() {
        // `Main.cs:66661-66668` is the head of `Main.UpdateTime`, after the
        // `:17503-17550` weather/Star/Cloud block — the old pre-block clamp
        // ran before Star/Cloud.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        app.camera.y = 50_000.0;
        app.world_events.manual_lanterns = true;
        app.cloud_field.cloud_bg_active = 5.0;
        app.cloud_field.num_clouds = 60;
        super::update_world_weather(&mut app, STEP);
        assert!(
            app.cloud_field.cloud_bg_active > 0.0,
            "the weather half no longer clamps the overcast"
        );
        assert_eq!(app.cloud_field.num_clouds, 60);
        super::update_world_time(&mut app, STEP);
        assert_eq!(app.cloud_field.cloud_bg_active, 0.0);
        assert_eq!(app.cloud_field.num_clouds, 30);
    }

    #[test]
    fn c2915_star_fall_gate_host_skip_and_unscaled_view_top() {
        // `Star.cs:162`: `if (!WorldGen.SecretSeed.anySecretSeedIsActive ||
        // Main.starGame)`.
        assert!(star_fall_allowed(false, false), "no secret seed: Fall runs");
        assert!(!star_fall_allowed(true, false), "a micro seed blocks Fall");
        assert!(
            star_fall_allowed(true, true),
            "Main.starGame (Everything) re-opens Fall"
        );

        // `Main.cs:17524-17550`: the whole Star/Cloud/shimmer branch is
        // `if (netMode != 2)` — a host skips it.
        let mut host = host_role_app();
        host.world.world_surface = 200.0;
        host.camera.y = 200.0 * TILE_PX - 400.0;
        host.cloud_field.num_clouds = 1;
        host.cloud_field.weather_counter = 100;
        host.cloud_field.slots[0] = crate::cloud::Cloud {
            active: true,
            scale: 0.9,
            alpha: 1.0,
            position: Vec2::new(100.0, 0.0),
            ..Default::default()
        };
        let host_rand = host.cloud_field.rand.peek();
        super::update_world_weather(&mut host, STEP);
        assert_eq!(
            host.cloud_field.slots[0].position.x, 100.0,
            "a host skips Cloud.UpdateClouds"
        );
        assert_eq!(host.cloud_field.rand.peek(), host_rand, "no Cloud draws on a host");

        // `screenPosition.Y` is the UNSCALED view top (`camera.y - sh * 0.5`):
        // at zoom 2 the old `/zoom` value sat above the surface line while the
        // unscaled value sits below it (the Cloud pool ticks).
        let mut zoomed = flow_app(None, vec![], vec![]);
        zoomed.zoom = 2.0;
        zoomed.world.world_surface = 200.0;
        let threshold = 200.0 * TILE_PX + 16.0;
        zoomed.camera.y = threshold + 720.0 * 0.5 - 60.0;
        zoomed.cloud_field.num_clouds = 1;
        zoomed.cloud_field.weather_counter = 100;
        zoomed.cloud_field.slots[0] = crate::cloud::Cloud {
            active: true,
            scale: 0.9,
            alpha: 1.0,
            position: Vec2::new(100.0, 0.0),
            ..Default::default()
        };
        super::update_world_weather(&mut zoomed, STEP);
        assert_ne!(
            zoomed.cloud_field.rand.peek(),
            host_rand,
            "the unscaled view_top is below the surface line; Cloud.UpdateClouds ran"
        );
    }

    #[test]
    fn c2916_client_skips_cultist_and_party_prune_but_keeps_party_sky() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `CultistRitual.cs:23-26`: `if (Main.netMode == 1) return;`.
        let mut client = client_role_app();
        client.world_events.cultist_delay = 10;
        client.world_events.cultist_recheck = 5;
        super::update_world_time(&mut client, STEP);
        assert_eq!(
            (client.world_events.cultist_delay, client.world_events.cultist_recheck),
            (10, 5),
            "a client leaves CultistRitual.delay/recheck untouched"
        );
        let mut sp = flow_app(None, vec![], vec![]);
        sp.world_events.cultist_delay = 10;
        sp.world_events.cultist_recheck = 5;
        super::update_world_time(&mut sp, STEP);
        assert_eq!(
            (sp.world_events.cultist_delay, sp.world_events.cultist_recheck),
            (9, 4),
            "SP decays both by dayRate"
        );

        // `BirthdayParty.cs:198-216`: the prune + farewell are `netMode != 1`;
        // `:185-197`: the sky edge is `netMode != 2`.
        let roster = |app: &mut App| {
            app.world_events.genuine_party = true;
            app.world_events.celebrating_npcs = vec![0];
            // Slime is not partyable (`can_npc_party` false).
            app.npcs.push(crate::npc::Npc::new(
                crate::npc::NpcKind::Slime,
                0.0,
                0.0,
                1,
                0.0,
            ));
        };
        let mut client = client_role_app();
        roster(&mut client);
        super::update_world_time(&mut client, STEP);
        assert_eq!(
            client.world_events.celebrating_npcs,
            vec![0],
            "a client skips the CelebratingNPCs prune"
        );
        assert!(client.world_events.genuine_party, "the client keeps the genuine party");
        assert!(
            client.chat.messages.iter().all(|m| m.text != crate::lang::misc(99)),
            "no farewell broadcast on a client"
        );

        let mut host = host_role_app();
        roster(&mut host);
        super::update_world_time(&mut host, STEP);
        assert!(
            host.world_events.celebrating_npcs.is_empty(),
            "the host prunes the un-partyable celebrant"
        );
        assert!(!host.world_events.genuine_party, "the emptied roster drops the party");
        assert!(
            host.chat.messages.iter().any(|m| m.text == crate::lang::misc(99)),
            "the host broadcasts the Lang.misc[99] farewell (and repushes WorldInfo)"
        );
    }

    #[test]
    fn c2917_client_skips_slime_warning_and_travel_block() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let setup = |app: &mut App| {
            let mut m = crate::npc::Npc::new(
                crate::npc::NpcKind::TravellingMerchant,
                64.0,
                64.0,
                1,
                0.0,
            );
            m.given_name = "Wilbur".into();
            app.npcs.push(m);
            app.world.day_time = false;
            app.world.time = 5000.0;
            app.world.slime_warning_time = 2;
        };
        // `Main.cs:66842-66845` and `:66846-66881`: both blocks are
        // `if (netMode != 1)`.
        let mut client = client_role_app();
        setup(&mut client);
        super::update_world_time(&mut client, STEP);
        assert!(
            client
                .npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::TravellingMerchant),
            "a client does not run UnspawnTravelNPC"
        );
        assert_eq!(
            client.world.slime_warning_time, 2,
            "a client does not run UpdateSlimeRainWarning"
        );

        let mut sp = flow_app(None, vec![], vec![]);
        setup(&mut sp);
        super::update_world_time(&mut sp, STEP);
        assert!(
            sp.npcs
                .iter()
                .all(|n| n.kind != crate::npc::NpcKind::TravellingMerchant),
            "SP departs the merchant at night"
        );
        assert_eq!(sp.world.slime_warning_time, 1);
    }

    #[test]
    fn f098_travel_merchant_excludes_the_old_man() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `Main.cs:66869`: `townNPC && type != 37 && type != 453`.
        let old = crate::npc::Npc::new(crate::npc::NpcKind::OldMan, 64.0, 64.0, 1, 0.0);
        let guide = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 64.0, 64.0, 1, 0.0);
        let skel = crate::npc::Npc::new(
            crate::npc::NpcKind::SkeletonMerchant,
            64.0,
            64.0,
            1,
            0.0,
        );
        assert_eq!(super::travel_residents(&[old.clone(), guide.clone()]), 1);
        assert_eq!(super::travel_residents(&[old.clone(), skel]), 0);

        // `WorldGen.cs:5181`/`:5193`: `townNPC && type != 37` on both passes —
        // an Old Man home is not a travel anchor.
        let mut app = flow_app(None, vec![], vec![]);
        let mut old = crate::npc::Npc::new(crate::npc::NpcKind::OldMan, 64.0, 64.0, 1, 0.0);
        old.home = Some((4, 4));
        app.npcs.push(old);
        let mut rng = UnifiedRandom::new(12345);
        let difficulty = app.world_difficulty();
        super::spawn_travel_npc(
            &mut app.world,
            &mut app.npcs,
            &app.town_rooms,
            &mut rng,
            app.player.as_ref(),
            &mut app.chat,
            difficulty,
        );
        assert!(
            app.npcs
                .iter()
                .all(|n| n.kind != crate::npc::NpcKind::TravellingMerchant),
            "the Old Man is excluded from the homes pick"
        );
    }

    #[test]
    fn c2918_client_meteor_clears_flag_without_pick_or_stamp() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut client = client_role_app();
        let mut big = tr_core::World::new("t".into(), 400, 400);
        for x in 0..400 {
            for y in 120..400 {
                let i = big.index(x, y);
                big.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                big.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        big.compute_column_surface();
        big.time = 17000.0;
        big.day_time = false;
        big.spawn_meteor = true;
        client.world = big;
        let mut player = crate::player::Player::spawn(&client.world);
        player.x = -100_000.0;
        player.y = -100_000.0;
        client.player = Some(player);
        // `Main.cs:67331-67342` on a client: the flag clears, `dropMeteor`
        // returns false at `WorldGen.cs:6188-6191` before any RNG, and the
        // failed-pick `Next(3) == 0` (`:67338`) still draws; a hit runs
        // `StartMeteorShower`'s `Next(650, 751)`. The client also skips
        // `Sandstorm.UpdateTime`'s state machine/RNG (`Sandstorm.cs:34`
        // `if (Main.netMode != 1)`, wired through `update_time_for_net`), so
        // the stream holds only the meteor draws.
        let mut twin = UnifiedRandom::new(client.world.seed as i32);
        if twin.next_max(3) == 0 {
            let _ = twin.next_range(650, 751);
        }
        super::update_world_time(&mut client, STEP);
        assert!(!client.world.spawn_meteor, "the flag cleared");
        let ore = client
            .world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == tr_core::worldgen::meteor::METEORITE)
            .count();
        assert_eq!(ore, 0, "a client never stamps a meteorite locally");
        assert_eq!(
            *client.rngs.stream(crate::app::RngKey::UpdateTime),
            twin,
            "the client consumed only the failed-pick Next(3) and the shower arm (no sandstorm draw on netMode 1)"
        );
    }

    // --- AUDIT3 F248: atmo override, host SendData(7) repushes + lantern
    // sky non-host gate, nactive floor scan, UpdateTime start-arm seed. ---

    /// c2912 — `Main.cs:64914-64917`: after the clamp,
    /// `if (gameMenu || netMode == 2) atmo = 1f;` overrides the formula.
    #[test]
    fn c2912_weather_atmo_override_in_menu_and_on_host() {
        let mut sp = flow_app(None, vec![], vec![]);
        sp.camera.y = 0.0;
        sp.world.world_surface = 300.0;
        assert_eq!(
            // A07-0223: the duplicate `sky::atmosphere_factor` helper was
            // deleted; the shared formula is the C# one.
            tr_core::sky::atmosphere_transparency(
                sp.camera.y,
                sp.world.world_surface,
                sp.world.width
            ),
            0.0,
            "the bare formula bottoms out at 0"
        );
        assert_eq!(super::weather_atmo(&sp), 0.0, "in-world SP keeps the formula");
        // gameMenu overrides to 1.
        sp.menu = Some(crate::menu::Menu::new(sp.settings.clone(), "p".into()));
        assert_eq!(super::weather_atmo(&sp), 1.0, "gameMenu forces atmo = 1");
        // Host (`netMode == 2`) overrides to 1 with no menu.
        let mut host = host_role_app();
        host.camera.y = 0.0;
        host.world.world_surface = 300.0;
        assert_eq!(super::weather_atmo(&host), 1.0, "host forces atmo = 1");
    }

    /// c2919 — `LanternNight.cs:133-150`: the sky edge runs on
    /// `netMode != 2`; a host sends `NetMessage.SendData(7)` instead
    /// (`:146-149`), and `StartSlimeRain`/`StopSlimeRain` send it on the
    /// non-SP announce arm (`Main.cs:66615-66619`/`:66651-66655`).
    #[test]
    fn c2919_host_slime_start_stop_and_lantern_edge_repush_paths() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(super::lantern_sky_edge(true, Some(true)), None, "host skips the sky");
        assert_eq!(super::lantern_sky_edge(true, Some(false)), None);
        assert_eq!(super::lantern_sky_edge(true, None), None);
        assert_eq!(super::lantern_sky_edge(false, Some(true)), Some(true), "SP activates");
        assert_eq!(super::lantern_sky_edge(false, Some(false)), Some(false), "SP deactivates");
        assert_eq!(super::lantern_sky_edge(false, None), None);

        let mut host = host_role_app();
        host.world.world_surface = 200.0;
        host.world.day_time = true;
        host.world.time = 1000.0;
        host.world.downed_slime_king = true;
        let mut player = crate::player::Player::spawn(&host.world);
        player.max_hp = 200;
        player.stat_defense = 10;
        host.player = Some(player);
        // The rain start arms run BEFORE the slime roll on the same `UpdateTime`
        // stream (`Main.cs:66747-66761`, then the roll at `:66782`), and a hit
        // calls `StartRain` (`raining = true`), which closes the roll under
        // `!raining` (`:66762`). Seed 66554 MISSES the ×5.75 arm
        // (`Next(496800) != 0`; `cloudBGActive` is 0 so the ×4.25 arm
        // short-circuits and `ladyBugRainBoost` is 0) and the NEXT draw HITS
        // the morning roll (`Next(450000) == 0`, dayRate 1) — the vanilla
        // scheduler, no calm test hook.
        let fire = 66_554i32;
        let mut start_twin = UnifiedRandom::new(fire);
        assert_ne!(
            start_twin.next_max(496_800),
            0,
            "the seed misses the x5.75 rain start arm"
        );
        assert_eq!(
            start_twin.next_max(450_000),
            0,
            "the next UpdateTime draw hits the morning slime roll"
        );
        *host.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
        host.rain = Rain::with_forced(9, None, false);
        update_world_tick(&mut host, STEP);
        assert!(host.world.slime_rain, "the host started the slime rain");
        assert_eq!(
            host.world.slime_warning_time,
            super::SLIME_WARNING_DELAY - 1,
            "the announce arm armed the 420-tick warning; the same tick's \
             UpdateSlimeRainWarning decrements it to 419 (`Main.cs:66842-66845`)"
        );
        // Expire the clock next tick → `StopSlimeRain`'s host re-push path.
        host.world.slime_rain_time = 0.5;
        update_world_tick(&mut host, STEP);
        assert!(!host.world.slime_rain, "the host stopped the slime rain");
        assert_eq!(
            host.world.slime_warning_time,
            super::SLIME_WARNING_DELAY - 1,
            "StopSlimeRain re-armed the warning on the host (420 → 419 in the same tick)"
        );
        // Lantern edge on the host: the edge is consumed without a local sky
        // flip, and the host counts a header re-push.
        host.world_events.manual_lanterns = true;
        update_world_tick(&mut host, STEP);
        // `_wasLanternNight = LanternsUp` (`LanternNight.cs:151`): a follow-up
        // `UpdateTime` with the same lantern state is edge-free.
        assert_eq!(
            crate::world_events::update_time_lanterns(&mut host.world_events, true),
            None,
            "the host tick consumed the lantern edge (`_wasLanternNight` latched)"
        );
    }

    /// c2922 — `WorldGen.cs:5269`: `!Main.tile[x, y].nactive() ||
    /// !Main.tileSolid[type]` continues the surface scan; `nactive()` is
    /// `active() && !inActive` (`Tile.cs:240-246`), so an actuated tile is
    /// not a standable floor.
    #[test]
    fn c2922_travel_floor_scan_uses_nactive() {
        let mut w = tr_core::World::new("t".into(), 16, 16);
        let i = w.index(4, 4);
        w.tiles[i] = tr_core::Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(super::travel_floor_solid(&w, 4, 4), "an active solid tile is floor");
        w.tiles[i].flags |= tr_core::tile::FLAG_INACTIVE;
        assert!(
            !super::travel_floor_solid(&w, 4, 4),
            "an actuated (`inActive`) tile is not floor (`nactive() == false`)"
        );
        assert!(!super::travel_floor_solid(&w, 500, 500), "out of bounds is not floor");
    }

    /// A05-0084 / `Main.cs:66798-66799`: `time += dayRate` adds ONE integer
    /// `dayRate` per tick. With the Journey `ModifyTimeRate` slider
    /// (`time_rate = 5`, base 1) the prediction must add 5, not 5 × 5; a dial
    /// fast-forward wins with base 60 regardless of the slider.
    #[test]
    fn a05_0084_post_tick_time_uses_base_day_rate() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.time = 1000.0;
        app.world.world_surface = 200.0;
        app.creative_powers.set(
            crate::creative::PowerId::TimeRate,
            crate::creative::PowerState::Slider(5.0),
        );
        assert_eq!(
            super::post_tick_time(&app, STEP),
            1005.0,
            "post-add time = time + time_rate(5) * base(1), never squared"
        );
        app.world.fast_forward_to_dawn = true;
        assert_eq!(
            super::post_tick_time(&app, STEP),
            1060.0,
            "fast-forward wins with base 60 regardless of the slider"
        );
    }

    /// A05-0085 / `Main.cs:60490-60493`: the in-game chest rename keyboard
    /// is `Main.InGameUI`, not `Main.gameMenu`; a real front-end keyboard is.
    #[test]
    fn a05_0085_in_world_keyboard_is_not_game_menu() {
        let request = crate::ui::keyboard::Request {
            label: crate::ui::keyboard::enter_character_name(),
            initial: String::new(),
            allow_empty: false,
            max_length: 20,
            context: crate::ui::keyboard::Context::Text,
        };
        let state = crate::ui::keyboard::KeyboardState::new(&request);
        let mut app = flow_app(
            Some(crate::app::flow::FrontScreen::Keyboard(Box::new(
                crate::app::flow::KeyboardSession {
                    request,
                    state,
                    back: None,
                    tail: crate::app::flow::KeyboardTail::ChestRename,
                    rename_index: None,
                    text_tint: [1.0; 4],
                },
            ))),
            vec![],
            vec![],
        );
        assert!(!super::weather_game_menu(&app), "chest rename is in-world");
        app.camera.y = 0.0;
        app.world.world_surface = 300.0;
        assert_eq!(
            super::weather_atmo(&app),
            0.0,
            "atmo keeps the formula under the in-world keyboard"
        );
        let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() else {
            panic!("the keyboard is live");
        };
        s.tail = crate::app::flow::KeyboardTail::Rename;
        assert!(super::weather_game_menu(&app), "a menu keyboard is gameMenu");
        assert_eq!(
            super::weather_atmo(&app),
            1.0,
            "gameMenu forces atmo = 1"
        );
    }

    /// A05-0086 / `Main.cs:66803-66806`: `Sandstorm.UpdateTime` consumes its
    /// `Next(18000)` BEFORE `mysticLogsEvent.UpdateTime` rolls `Next(60)`;
    /// the port used to run the mystic block ahead of the sandstorm.
    #[test]
    fn a05_0086_mystic_log_runs_after_sandstorm_on_update_time_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.world_surface = 200.0;
        app.world.day_time = false;
        app.world.time = 10000.0;
        app.world.moon_phase = 0;
        app.rain = Rain::with_forced(1, Some(0.0), false);
        app.world_events.mystic_can_spawn_fairies = true;
        app.world_events.mystic_delay_until_next_attempt = 0;
        app.world_events.mystic_stump_coords = vec![(10, 10)];
        // Calm wind: `Sandstorm.UpdateTime` skips its `Next(num)` start roll
        // (`has_sufficient_wind(0.0) == false`), so the first stream draw is
        // the `Next(18000)` baseline.
        app.wind.speed_current = 0.0;
        app.wind.speed_target = 0.0;
        // Seed: the sandstorm's `Next(18000)` misses, the following mystic
        // `Next(60)` (`moon_phase` 0/4 -> one_over 60) hits.
        let seed = (1..200_000)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(18000) != 0 && r.next_max(60) == 0
            })
            .expect("a seed whose sandstorm miss is followed by a mystic hit");
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(seed);
        let post = super::post_tick_time(&app, STEP);
        let gates = crate::world_events::MysticFairiesGates {
            max_raining: 0.0,
            blood_moon: false,
            moon_lord_countdown: 0,
            snow_moon: false,
            pumpkin_moon: false,
            invasion_type: 0,
        };
        let mut ev = crate::world_events::WorldEvents::default();
        ev.mystic_can_spawn_fairies = true;
        ev.mystic_delay_until_next_attempt = 0;
        ev.mystic_stump_coords = vec![(10, 10)];
        let mut twin = UnifiedRandom::new(seed);
        twin_sandstorm(&app, &mut twin);
        let twin_spawned = crate::world_events::update_time_mystic_log(
            &app.world, post, &mut ev, &gates, &[], 1, &mut twin,
        );
        assert!(!twin_spawned.is_empty(), "the mystic hit spawns fairies");
        super::update_world_time(&mut app, STEP);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            twin,
            "mysticLogsEvent.UpdateTime must draw AFTER Sandstorm.UpdateTime"
        );
        assert!(
            app.npcs.iter().any(|n| matches!(
                n.kind,
                crate::npc::NpcKind::FairyCritterPink
                    | crate::npc::NpcKind::FairyCritterGreen
                    | crate::npc::NpcKind::FairyCritterBlue
            )),
            "the fairies spawned"
        );
    }

    /// A05-0087: the `Main.UpdateTime` player scans cover `remote_players`
    /// too — `AnyPlayerReadyToFightKingSlime`, mystic `PlayerLOS`, and the
    /// meteor spawn-protection boxes.
    #[test]
    fn a05_0087_remote_players_count_in_update_time_gates() {
        // (1) AnyPlayerReadyToFightKingSlime (`Main.cs:67007-67017`): a ready
        // remote peer opens the classic slime-rain roll with no local player.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.world_surface = 200.0;
        app.world.day_time = true;
        app.world.time = 1000.0;
        app.rain = Rain::with_forced(1, Some(0.0), false);
        let mut peer = crate::net::PlayerNet::default();
        peer.id = 7;
        peer.max_hp = 200;
        peer.stat_defense = 10;
        app.remote_players.insert(7, peer);
        // Classic, King Slime not downed: `num3 = (450000 / 1) / 2 = 225000`
        // (`Main.cs:66764-66767`), ready = the remote peer opens the roll.
        let seed = (1..2_000_000)
            .find(|&s| UnifiedRandom::new(s).next_max(225_000) == 0)
            .expect("a seed hitting the 1/225000 classic slime roll");
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(seed);
        super::update_world_time(&mut app, STEP);
        assert!(
            app.world.slime_rain,
            "a ready remote peer allows the classic slime roll"
        );

        // (2) WorldGen.PlayerLOS (`WorldGen.cs:70200-70205`): a remote peer
        // inside the stump rectangle blocks the fairy spawn; without it the
        // same seed spawns the fairies.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.world_surface = 200.0;
        app.world.day_time = false;
        app.world.time = 10000.0;
        app.world.moon_phase = 0;
        app.rain = Rain::with_forced(1, Some(0.0), false);
        app.world_events.mystic_can_spawn_fairies = true;
        app.world_events.mystic_delay_until_next_attempt = 0;
        app.world_events.mystic_stump_coords = vec![(10, 10)];
        app.wind.speed_current = 0.0;
        app.wind.speed_target = 0.0;
        let mut peer = crate::net::PlayerNet::default();
        peer.id = 7;
        peer.x = 10.0 * 16.0;
        peer.y = 10.0 * 16.0;
        app.remote_players.insert(7, peer);
        let seed = (1..200_000)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(18000) != 0 && r.next_max(60) == 0
            })
            .expect("a seed whose sandstorm miss is followed by a mystic hit");
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(seed);
        super::update_world_time(&mut app, STEP);
        assert!(
            !app.npcs.iter().any(|n| matches!(
                n.kind,
                crate::npc::NpcKind::FairyCritterPink
                    | crate::npc::NpcKind::FairyCritterGreen
                    | crate::npc::NpcKind::FairyCritterBlue
            )),
            "the remote peer's PlayerLOS rectangle blocks the fairies"
        );
        assert!(app.world_events.mystic_can_spawn_fairies);
        app.remote_players.remove(&7);
        app.world_events.mystic_delay_until_next_attempt = 0;
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(seed);
        super::update_world_time(&mut app, STEP);
        assert!(
            app.npcs.iter().any(|n| matches!(
                n.kind,
                crate::npc::NpcKind::FairyCritterPink
                    | crate::npc::NpcKind::FairyCritterGreen
                    | crate::npc::NpcKind::FairyCritterBlue
            )),
            "without the peer the same seed spawns the fairies"
        );

        // (3) WorldGen.meteor safe boxes (`WorldGen.cs:6322-6332`): a remote
        // peer whose 2044x1278 box covers every candidate column (150..250)
        // vetoes the landing; the local far player alone lets the ore land.
        let make_world = || {
            let mut big = tr_core::World::new("t".into(), 400, 400);
            for x in 0..400 {
                for y in 120..400 {
                    let i = big.index(x, y);
                    big.tiles[i] = tr_core::Tile {
                        kind: 1,
                        ..Default::default()
                    };
                    big.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
                }
            }
            big.compute_column_surface();
            big.time = 17000.0;
            big.day_time = false;
            big.spawn_meteor = true;
            big
        };
        let mut baseline = flow_app(None, vec![], vec![]);
        baseline.world = make_world();
        let mut p = crate::player::Player::spawn(&baseline.world);
        p.x = -100_000.0;
        p.y = -100_000.0;
        baseline.player = Some(p);
        baseline.rain = Rain::with_forced(1, Some(0.0), false);
        super::update_world_time(&mut baseline, STEP);
        let count_ore = |app: &App| {
            app.world
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == tr_core::worldgen::meteor::METEORITE)
                .count()
        };
        assert!(count_ore(&baseline) > 0, "baseline meteor lands");

        let mut blocked = flow_app(None, vec![], vec![]);
        blocked.world = make_world();
        let mut p = crate::player::Player::spawn(&blocked.world);
        p.x = -100_000.0;
        p.y = -100_000.0;
        blocked.player = Some(p);
        blocked.rain = Rain::with_forced(1, Some(0.0), false);
        let mut peer = crate::net::PlayerNet::default();
        peer.id = 7;
        peer.x = 190.0 * 16.0;
        peer.y = 100.0 * 16.0;
        blocked.remote_players.insert(7, peer);
        super::update_world_time(&mut blocked, STEP);
        assert_eq!(
            count_ore(&blocked),
            0,
            "the remote peer's safe box vetoes the meteor landing"
        );
        assert!(!blocked.world.spawn_meteor, "the flag cleared");
    }

    /// A5-C0615 / `Main.cs:66803-66806`: `Sandstorm.UpdateTime();
    /// DD2Event.UpdateTime(); CreditsRollEvent.UpdateTime();
    /// WorldGen.mysticLogsEvent.UpdateTime();` — DD2's `UpdateTime` draws
    /// (tier-3 wave-7 hold expiry -> `SummonBetsy` -> `SpawnOnPlayer` scan on
    /// the `UpdateTime` stream) must precede the mystic fairy rolls.
    #[test]
    fn a5_c0615_dd2_update_time_precedes_mystic_log() {
        fn dd2_mystic_app() -> App {
            let mut app = flow_app(None, vec![], vec![]);
            let mut w = tr_core::World::new("t".into(), 64, 200);
            for x in 0..64 {
                for y in 120..200 {
                    let i = w.index(x, y);
                    w.tiles[i] = tr_core::Tile {
                        kind: 1,
                        ..Default::default()
                    };
                    w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
                }
            }
            w.compute_column_surface();
            w.world_surface = 120.0;
            w.day_time = false;
            w.time = 10000.0;
            w.moon_phase = 0;
            w.dd2_event_ongoing = true;
            w.dd2_difficulty = 3;
            w.dd2_wave = 7;
            w.dd2_spawn_hold = 1;
            w.dd2_lost = false;
            w.dd2_betsy_spawned = false;
            app.world = w;
            let mut player = crate::player::Player::spawn(&app.world);
            player.x = 30.0 * 16.0;
            player.y = 100.0 * 16.0;
            // Below 120 so the rain start arms draw nothing (this test isolates
            // the DD2 vs mystic draw order).
            player.max_hp = 100;
            app.player = Some(player);
            app.rain = Rain::with_forced(1, Some(0.0), false);
            app.wind.speed_current = 0.0;
            app.wind.speed_target = 0.0;
            // Freeze the sandstorm so its draws are not part of this witness.
            app.scene_state.forced_severity = Some(0.0);
            app.npcs.push(crate::npc::Npc::new(
                crate::npc::NpcKind::DD2EterniaCrystal,
                32.0 * 16.0,
                110.0 * 16.0,
                1,
                0.0,
            ));
            app.world_events.mystic_can_spawn_fairies = true;
            app.world_events.mystic_delay_until_next_attempt = 0;
            app.world_events.mystic_stump_coords = vec![(10, 10)];
            app.world_events.cultist_delay = 1000;
            app.world_events.cultist_recheck = 1000;
            *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(12345);
            app
        }
        let mut app = dd2_mystic_app();
        let mut twin = dd2_mystic_app();
        // Twin: run DD2's UpdateTime FIRST (manually), then let
        // `update_world_time` run the mystic rolls — the spent spawn-hold makes
        // the tick's own DD2 call a draw-free no-op.
        crate::world_sim::npcs::update_dd2_event_time(&mut twin);
        super::update_world_time(&mut twin, STEP);
        super::update_world_time(&mut app, STEP);
        assert_eq!(app.world.dd2_spawn_hold, 0);
        assert_eq!(twin.world.dd2_spawn_hold, 0);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            *twin.rngs.stream(crate::app::RngKey::UpdateTime),
            "DD2Event.UpdateTime draws BEFORE mysticLogsEvent.UpdateTime (`Main.cs:66804-66806`)"
        );
    }

    /// A5-C0616 / `WorldGen.cs:5114-5128`: `UnspawnHomelessNPC` returns at its
    /// head when no active `homelessDespawn` row exists; the nightly hot path
    /// must not snapshot `npc_uids` / remap pins / latches unless a candidate
    /// exists and was actually removed. The travel departure is gated the same
    /// way while a nearby player blocks it (`WorldGen.cs:4926-4933`).
    #[test]
    fn a5_c0616_night_unspawn_remap_is_gated_on_roster_removal() {
        let src = include_str!("weather.rs");
        let start = src
            .find("pub(crate) fn update_world_time(")
            .expect("update_world_time definition");
        let body = &src[start..];
        let end = body
            .find("\n/// `Main.cs:66762-66786`")
            .expect("end of update_world_time");
        let body = &body[..end];
        let guard = body
            .find("any(|n| n.hp > 0 && n.homeless_despawn)")
            .expect("homeless candidate guard");
        let travel_guard = body
            .find("let will_depart = !any_player_overlaps_safe_box(")
            .expect("travel departure guard");
        let travel_branch = body.find("if will_depart {").expect("will_depart branch");
        let snap = "let npc_uids: Vec<u32> = app.npcs.iter().map(|n| n.uid).collect();";
        let first_snap = body.find(snap).expect("travel uid snapshot");
        let second_snap = body[first_snap + 1..]
            .find(snap)
            .map(|i| first_snap + 1 + i)
            .expect("homeless uid snapshot");
        let unspawn_travel = body
            .find("unspawn_travel_npc_with_players(")
            .expect("travel unspawn call");
        assert!(
            travel_guard < travel_branch && travel_branch < first_snap,
            "travel uid snapshot + unspawn only inside `if will_depart`"
        );
        assert!(first_snap < unspawn_travel);
        assert!(
            guard < second_snap,
            "homeless uid snapshot only after the homeless_despawn candidate guard"
        );
        let remove_check = body
            .find("if app.npcs.len() != len_before {")
            .expect("roster-change check");
        assert!(second_snap < remove_check, "roster size captured before unspawn");
        let remap_after = body[remove_check..]
            .find("remap_sticker_pins")
            .expect("remap inside the roster-change branch");
        assert!(remap_after < body[remove_check..].find("pending_homeless_latch_remap").unwrap());
    }

    /// A5-C0617 / `NPC.cs:81553` -> `GetSpawnArea` (`NPC.cs:932-968`): the
    /// Deerclops `SpawnOnPlayer` scan reads the LIVE summoner's held item /
    /// scope / dual-dungeon seed / height bands. A floor below the base spawn
    /// rect (bottom 352) but inside the Sniper/scope-widened rect is reachable
    /// only when those live inputs are fed into `area_inputs`.
    #[test]
    fn a5_c0617_deerclops_spawn_area_uses_live_player_inputs() {
        let build = |held: u16, scope: bool| {
            let mut app = flow_app(None, vec![], vec![]);
            let mut w = tr_core::World::new("t".into(), 400, 700);
            for x in 40..360 {
                for y in 360..380 {
                    let i = w.index(x, y);
                    w.tiles[i] = tr_core::Tile {
                        kind: 1,
                        ..Default::default()
                    };
                    w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
                }
            }
            w.compute_column_surface();
            w.world_surface = 200.0;
            app.world = w;
            let mut p = crate::player::Player::spawn(&app.world);
            p.x = 200.0 * tr_core::TILE_PX;
            p.y = 300.0 * tr_core::TILE_PX;
            p.held_item_kind = held;
            p.scope = scope;
            app.player = Some(p);
            *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(12345);
            app
        };
        // Base spawn rect: y 248..352 — the floor at y=360 is unreachable.
        let mut base = build(0, false);
        let at = base.player.as_ref().map(|p| p.center());
        super::spawn_deerclops(&mut base, at);
        assert!(
            base.npcs
                .iter()
                .all(|n| n.kind != crate::npc::NpcKind::Deerclops),
            "the default 84x52 spawn rect ends at y=352, above the y=360 floor"
        );
        // Sniper Rifle (1254): num3 = 1.5 -> spawn rect y 223..377 reaches it.
        let mut sniper = build(1254, false);
        let at = sniper.player.as_ref().map(|p| p.center());
        super::spawn_deerclops(&mut sniper, at);
        assert!(
            sniper
                .npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::Deerclops),
            "held item 1254 widens the spawn rect to bottom 377 (`NPC.cs:938-962`)"
        );
        // Scope alone: num3 = 2.0 -> spawn rect y 230..370 reaches it.
        let mut scoped = build(0, true);
        let at = scoped.player.as_ref().map(|p| p.center());
        super::spawn_deerclops(&mut scoped, at);
        assert!(
            scoped
                .npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::Deerclops),
            "player.scope alone widens the spawn rect to bottom 370 (`NPC.cs:953-960`)"
        );
    }

    /// A5-C0618 / `NPC.cs:81742-81807`: both the Deerclops `SpawnBoss` and the
    /// Travelling Merchant `WorldGen.SpawnTravelNPC` -> `NPC.NewNPC` go through
    /// `GetAvailableNPCSlot`: append below 200 live rows, overwrite the first
    /// `CanBeReplacedByOtherNPCs` row at the cap, and spawn nothing (no
    /// announcement either) when every slot is occupied.
    #[test]
    fn a5_c0618_spawns_respect_npc_slot_cap_and_replacement() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let fill = |npcs: &mut Vec<crate::npc::Npc>| {
            while npcs.iter().filter(|n| n.hp > 0).count()
                < crate::npc_ai_style59::MAX_NPCS as usize
            {
                npcs.push(crate::npc::Npc::new(
                    crate::npc::NpcKind::Slime,
                    32.0,
                    32.0,
                    1,
                    0.0,
                ));
            }
            for n in npcs.iter_mut() {
                n.can_be_replaced_by_other_npcs = false;
            }
        };
        // Deerclops: 200 live non-replaceable rows -> NewNPC returns maxNPCs,
        // SpawnBoss returns before the timeLeft / HasAwoken tail.
        let mut full = flow_app(None, vec![], vec![]);
        let mut w = tr_core::World::new("t".into(), 64, 200);
        for x in 0..64 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w.world_surface = 120.0;
        full.world = w;
        let mut p = crate::player::Player::spawn(&full.world);
        p.x = 30.0 * 16.0;
        p.y = 100.0 * 16.0;
        full.player = Some(p);
        fill(&mut full.npcs);
        let before = full.npcs.len();
        assert_eq!(before, 200);
        let at = full.player.as_ref().map(|p| p.center());
        super::spawn_deerclops(&mut full, at);
        assert_eq!(full.npcs.len(), before, "no 201st NPC at the cap");
        assert!(
            full.npcs
                .iter()
                .all(|n| n.kind != crate::npc::NpcKind::Deerclops),
            "no Deerclops without an available slot"
        );
        let text = crate::lang::text_args(
            "Announcement.HasAwoken",
            &[crate::lang::npc_name(668)],
        );
        assert!(
            full.chat.messages.iter().all(|m| m.text != text),
            "no HasAwoken announcement when NewNPC found no slot (`NPC.cs:81657-81660`)"
        );
        // One replaceable row: overwritten in place (`NPC.cs:81799-81805`).
        full.npcs[0].can_be_replaced_by_other_npcs = true;
        super::spawn_deerclops(&mut full, at);
        assert_eq!(full.npcs.len(), before, "replaceable slot reused, not appended");
        assert!(full
            .npcs
            .iter()
            .any(|n| n.kind == crate::npc::NpcKind::Deerclops));
        assert!(full.chat.messages.iter().any(|m| m.text == text));

        // Travelling Merchant: same cap / replaceable rule and no arrival line
        // when no slot exists.
        let mut tapp = flow_app(None, vec![], vec![]);
        tapp.world.day_time = true;
        tapp.world.eclipse = false;
        let mut guide = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 64.0, 64.0, 1, 0.0);
        guide.home = Some((4, 4));
        tapp.npcs.push(guide);
        fill(&mut tapp.npcs);
        let before = tapp.npcs.len();
        let chat_before = tapp.chat.messages.len();
        let mut rng = UnifiedRandom::new(12345);
        let difficulty = tapp.world_difficulty();
        super::spawn_travel_npc(
            &mut tapp.world,
            &mut tapp.npcs,
            &tapp.town_rooms,
            &mut rng,
            tapp.player.as_ref(),
            &mut tapp.chat,
            difficulty,
        );
        assert_eq!(tapp.npcs.len(), before, "no 201st NPC for the merchant");
        assert!(
            tapp.npcs
                .iter()
                .all(|n| n.kind != crate::npc::NpcKind::TravellingMerchant),
            "no merchant without an available slot"
        );
        assert_eq!(
            tapp.chat.messages.len(),
            chat_before,
            "no Announcement.HasArrived without a placed merchant"
        );
        tapp.npcs[0].can_be_replaced_by_other_npcs = true;
        let difficulty = tapp.world_difficulty();
        super::spawn_travel_npc(
            &mut tapp.world,
            &mut tapp.npcs,
            &tapp.town_rooms,
            &mut rng,
            tapp.player.as_ref(),
            &mut tapp.chat,
            difficulty,
        );
        assert_eq!(tapp.npcs.len(), before, "replaceable slot reused, not appended");
        assert!(tapp
            .npcs
            .iter()
            .any(|n| n.kind == crate::npc::NpcKind::TravellingMerchant));
        assert_eq!(
            tapp.chat.messages.len(),
            chat_before + 1,
            "the merchant arrives with Announcement.HasArrived"
        );
    }

    /// A5-C0619 / `Main.cs:66682-66797`: the slime/rain block reads the
    /// `Main.dayRate` field from the PREVIOUS `UpdateTimeRate` call; the fresh
    /// rate (e.g. a Sundial/Moondial click in `Player.Update` arming the dial
    /// fast-forward) lands only at `:66797`, after the block.
    #[test]
    fn a5_c0619_slime_rain_block_uses_previous_tick_day_rate() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.world_surface = 200.0;
        app.world.day_time = false;
        app.world.time = 5000.0;
        app.world.slime_rain_time = 1000.0;
        app.world_events.cultist_delay = 1000;
        app.world_events.cultist_recheck = 1000;
        app.rain = Rain::with_forced(1, Some(0.0), false);
        // The pre-players weather half stamps the previous tick's rate (1).
        super::update_world_weather(&mut app, STEP);
        assert_eq!(app.world.main_day_rate, Some(1));
        // Player phase: a dial fast-forward is armed for this tick's
        // UpdateTimeRate — but not for the block before `:66797`.
        app.world.fast_forward_to_dawn = true;
        super::update_world_time(&mut app, STEP);
        assert_eq!(
            app.world.slime_rain_time, 999.0,
            "the slime clock drains by the previous tick's dayRate 1, not the fresh 60"
        );
        assert_eq!(
            app.world.main_day_rate,
            Some(60),
            "UpdateTimeRate stamps the fresh 60 at `:66797`"
        );
        assert_eq!(
            app.world_events.cultist_delay, 940,
            "the event walks after UpdateTimeRate read the fresh 60 (`Main.cs:66800`)"
        );
    }

    /// A5-C1057 / `Main.cs:66782` vs `:66800`: the morning slime-rain roll and
    /// `StartSlimeRain` draw on the `UpdateTime` stream BEFORE
    /// `CultistRitual.UpdateTime`. On a For-the-Worthy world a cultist tablet
    /// spawn draws `NPC.NewNPC`'s `Next(3)` from the same stream, so the old
    /// post-walk roll order shifted the stream.
    #[test]
    fn a5_c1057_slime_roll_precedes_cultist_update_time() {
        use tr_core::tile::FLAG_ACTIVE;
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::World::new("t".into(), 200, 200);
        w.dungeon_x = 20;
        w.dungeon_y = 18;
        w.hard_mode = true;
        w.downed_golem = true;
        w.downed_skeletron = true;
        w.seeds |= tr_core::seeds::SeedFlags::FOR_THE_WORTHY;
        w.world_surface = 100.0;
        w.day_time = true;
        w.time = 1000.0;
        for x in 0..200 {
            let t = w.tile_mut(x, 10).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
        }
        app.world = w;
        let mut p = crate::player::Player::spawn(&app.world);
        // Far outside the 1920x1200 PlayerLOS boxes around the dungeon and
        // fight-ready for the slime roll.
        p.x = 180.0 * 16.0;
        p.y = 150.0 * 16.0;
        p.max_hp = 200;
        p.stat_defense = 10;
        app.player = Some(p);
        app.rain = Rain::with_forced(1, Some(0.0), false);
        app.world_events.cultist_delay = 0;
        app.world_events.cultist_recheck = 0;
        // Classic, King Slime not downed: num3 = 450000/1/2 = 225000; the FTW
        // difficulty 1+1 = 2 (expert) and the ready player open the roll.
        // Avoid later hits so the expected stream is the plain draw sequence.
        let seed = (1..2_000_000)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                if r.next_max(225_000) != 0 {
                    return false;
                }
                let _ = r.next_range(32400, 54000);
                let _ = r.next_max(3);
                r.next_range(0, 18000) != 0 && r.next_max(108_000) != 0 && r.next_max(27000) != 0
            })
            .expect("a seed hitting the 1/225000 classic slime roll");
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(seed);
        super::update_world_time(&mut app, STEP);
        assert!(app.world.slime_rain, "the slime roll fired");
        assert!(
            app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::CultistTablet),
            "the FTW cultist tablet spawned (its Next(3) draw ran)"
        );
        let mut expect = UnifiedRandom::new(seed);
        assert_eq!(expect.next_max(225_000), 0);
        let _ = expect.next_range(32400, 54000);
        let _ = expect.next_max(3);
        let _ = expect.next_range(0, 18000);
        let _ = expect.next_max(108_000);
        let _ = expect.next_max(27000);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            expect,
            "slime roll + StartSlimeRain draw BEFORE CultistRitual's Next(3)"
        );
    }

    /// A5-C1063 / `Main.cs:66762-66802`: the same root cause as C1057, pinned
    /// structurally against the `update_world_time` statement order: the slime
    /// roll precedes the CultistRitual / BirthdayParty / LanternNight walks.
    #[test]
    fn a5_c1063_slime_roll_precedes_event_walks() {
        let src = include_str!("weather.rs");
        let prod = &src[..src
            .find("\nmod tests {")
            .expect("test module marker")];
        let start = prod
            .find("pub(crate) fn update_world_time(")
            .expect("update_world_time definition");
        let body = &prod[start..];
        let end = body
            .find("\n/// `Main.cs:66762-66786`")
            .expect("end of update_world_time");
        let body = &body[..end];
        let slime = body.find("slime_rain_roll_at(").expect("slime roll");
        let cultist = body.find("update_time_cultist(").expect("cultist walk");
        let party = body.find("update_time_party(").expect("party walk");
        let lantern = body.find("update_time_lanterns(").expect("lantern walk");
        assert!(
            slime < cultist && slime < party && slime < lantern,
            "the morning slime roll draws before CultistRitual/BirthdayParty/LanternNight (`Main.cs:66782` vs `:66800-66802`)"
        );
    }

    /// A5-C1060 / `Main.cs:66908-66982`: the pending `spawnEye`/`spawnHardBoss`
    /// block runs BEFORE Deerclops and `HandleMeteorFall()` on the night
    /// branch. The pending EoC spawns first, so `!NPC.AnyDanger()` then
    /// suppresses the guaranteed-first Deerclops on the same crossing tick.
    #[test]
    fn a5_c1060_pending_night_bosses_precede_deerclops_and_meteor() {
        let mut app = deerclops_crossing_app(false);
        app.world.spawn_eye = true;
        super::update_world_time(&mut app, STEP);
        assert!(!app.world.spawn_eye, "the pending EoC block ran in UpdateTime");
        assert!(
            app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::EyeOfCthulhu),
            "the pending EoC spawned on the night tick"
        );
        assert!(
            app.npcs
                .iter()
                .all(|n| n.kind != crate::npc::NpcKind::Deerclops),
            "the EoC danger suppresses Deerclops (pending block ran before the Deerclops roll)"
        );
    }

    /// A5-C1061 / `WorldGen.cs:6326`: `WorldGen.meteor` reads the STATIC
    /// `NPC.safeRangeX/Y` pair (`spawner::last_safe_range`) for every active
    /// player, not a live hotbar recompute or the base 62x39 peer range.
    #[test]
    fn a5_c1061_meteor_protection_uses_static_safe_range() {
        let src = include_str!("weather.rs");
        let prod = &src[..src
            .find("\nmod tests {")
            .expect("test module marker")];
        let start = prod
            .find("fn meteor_player_boxes(")
            .expect("meteor_player_boxes helper");
        let body = &prod[start..];
        let end = body.find("\n}").expect("end of meteor_player_boxes");
        let body = &body[..end];
        assert!(
            body.contains("crate::spawner::last_safe_range()"),
            "the meteor protection boxes read the static NPC.safeRangeX/Y pair"
        );
        assert!(
            !body.contains("merchant_safe_range("),
            "no live hotbar recompute / hardcoded base pair in the meteor veto"
        );
        assert!(
            !body.contains("crate::player::WIDTH") && !body.contains("crate::player::HEIGHT"),
            "peers use their live hitbox, not the 20x42 constants"
        );
    }

    /// A5-C1062 / `WorldGen.cs:4928`/`:5281`: the merchant safe-box overlap
    /// loops check only `Main.player[j].active`. `remote_players` membership
    /// is the active slot set, so a dead connected peer still blocks the box
    /// (the old `peer.hp <= 0` filter let it through).
    #[test]
    fn a5_c1062_dead_peer_still_blocks_trader_safe_box() {
        let mut peers = std::collections::HashMap::new();
        let mut peer = crate::net::PlayerNet::default();
        peer.id = 7;
        peer.x = 100.0;
        peer.y = 100.0;
        peer.hp = 0;
        peer.dead = true;
        peers.insert(7, peer);
        let safe_box = super::merchant_safe_box(10, 10, 62, 39);
        assert!(
            super::any_player_overlaps_safe_box(None, &peers, safe_box),
            "a dead but connected peer inside the merchant box still blocks departure/spawn"
        );
    }

    /// A5-C1064 / `WorldGen.cs:70206`, `:6326`, `NPC.cs:81536`: remote peers
    /// in PlayerLOS / meteor protection / Deerclops screen checks use their
    /// live `PlayerNet::hitbox()` (mount `PlayerSize` override / height boost),
    /// not the base 20x42 constants.
    #[test]
    fn a5_c1064_remote_player_checks_use_live_hitbox() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut peer = crate::net::PlayerNet::default();
        peer.id = 7;
        peer.x = 100.0;
        peer.y = 200.0;
        peer.mount_type = 55; // Rat: PlayerSize override 14x14 (`Mount.cs:2371`)
        peer.control_flags_b.set(7, true);
        app.remote_players.insert(7, peer);
        let roster =
            super::player_los_roster(app.player.as_ref(), &app.remote_players, app.local_id);
        assert_eq!(
            roster,
            vec![(true, 100.0, 200.0, 14.0, 14.0)],
            "PlayerLOS uses the peer's mounted hitbox width/height"
        );
        let boxes = super::meteor_player_boxes(&app);
        assert_eq!(boxes.len(), 1);
        let b = boxes[0];
        let safe_x = ((b[2] as i32 - super::NPC_S_WIDTH) / 2) as f32;
        let safe_y = ((b[3] as i32 - super::NPC_S_HEIGHT) / 2) as f32;
        let want_left = (100.0 + 7.0 - super::NPC_S_WIDTH as f32 * 0.5 - safe_x) as i32 as f32;
        let want_top = (200.0 + 7.0 - super::NPC_S_HEIGHT as f32 * 0.5 - safe_y) as i32 as f32;
        assert_eq!(
            (b[0], b[1]),
            (want_left, want_top),
            "meteor protection box centres on the peer's mounted hitbox"
        );
        let src = include_str!("weather.rs");
        let prod = &src[..src
            .find("\nmod tests {")
            .expect("test module marker")];
        let start = prod
            .find("pub(crate) fn spawn_deerclops(")
            .expect("spawn_deerclops definition");
        let body = &prod[start..];
        let end = body.find("\n}").expect("end of spawn_deerclops");
        let body = &body[..end];
        assert!(body.contains("peer.hitbox()"));
        assert!(
            !body.contains("crate::player::WIDTH") && !body.contains("crate::player::HEIGHT"),
            "Deerclops screen centres use the peer hitbox, not 20x42"
        );
    }

    /// A5-C1065 / `BirthdayParty.cs:183-218`, `MysticLogFairiesEvent.cs:44-55`:
    /// `update_world_time` skips the party roster Vec on the common
    /// empty-roster tick and the mystic-log player snapshot when the event
    /// gate is shut / only decays the 60-tick delay. The nightly homeless
    /// remap is already gated by A5-C0616.
    #[test]
    fn a5_c1065_update_time_gates_event_rosters() {
        let src = include_str!("weather.rs");
        let prod = &src[..src
            .find("\nmod tests {")
            .expect("test module marker")];
        let start = prod
            .find("pub(crate) fn update_world_time(")
            .expect("update_world_time definition");
        let body = &prod[start..];
        let end = body
            .find("\n/// `Main.cs:66762-66786`")
            .expect("end of update_world_time");
        let body = &body[..end];
        let party = body.find("let partyable: Vec<usize>").expect("party roster");
        let party_gate = body[party..]
            .find("if celebrating_before == 0")
            .expect("empty-roster gate");
        let party_collect = body[party..].find(".collect()").expect("party collect");
        assert!(
            party_gate < party_collect,
            "the partyable roster scan is skipped when CelebratingNPCs is empty"
        );
        let gate = body
            .find("mystic_can_spawn_fairies && mystic_good_time")
            .expect("mystic gate");
        let roster_call = body[gate..]
            .find("player_los_roster(")
            .map(|i| gate + i)
            .expect("mystic roster inside the gate");
        let delay_gate = body[..roster_call]
            .rfind("mystic_delay_until_next_attempt <= day_rate")
            .expect("delay gate");
        let mystic_call = body[roster_call..]
            .find("update_time_mystic_log(")
            .map(|i| roster_call + i)
            .expect("mystic call");
        assert!(
            gate < delay_gate && delay_gate < roster_call && roster_call < mystic_call,
            "the mystic player roster is built only when the delay can hit zero inside the event gate"
        );
        assert!(
            body.contains("any(|n| n.hp > 0 && n.homeless_despawn)"),
            "the homeless remap stays gated (A5-C0616)"
        );
    }
}
