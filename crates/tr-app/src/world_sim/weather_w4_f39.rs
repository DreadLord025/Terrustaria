// W4-f39 census — the `Main.UpdateTime` slime-rain slots (`Main.cs:66682-
// 66787`): the outer surface gate, the clock-before-rain order, the
// branch-entry ladder sampling, the lantern arms, the morning-roll gates
// and `StartSlimeRain`'s own gate edges. Written-not-run (code-only lane).
// Every RNG pin mirrors the draw on a cloned `UnifiedRandom` and compares
// the full stream state (the S1-A-11 witness convention).

use super::*;
use crate::app::flow::front_flow_tests::flow_app;
use crate::rain::Rain;

const STEP: f32 = 1.0 / 60.0;

/// A flow app with a real surface (`Main.cs:2998`'s `worldSurface > 50.0`)
/// and a fight-ready player — the morning roll's gates open.
fn ready_app() -> App {
    let mut app = flow_app(None, vec![], vec![]);
    app.world.world_surface = 200.0;
    app.world.day_time = true;
    app.world.time = 10000.0;
    let mut p = crate::player::Player::spawn(&app.world);
    p.max_hp = 200; // `statLifeMax > 140` (`Main.cs:67011`)
    p.stat_defense = 10; // `statDefense > 8`
    app.player = Some(p);
    app
}

#[test]
fn w4_f39_the_surface_gate_edges_are_exclusive_50() {
    // `Main.cs:66682`: `(isThereAWorldSurface || remixWorld)` —
    // `isThereAWorldSurface` is `worldSurface > 50.0` (`Main.cs:2998`),
    // EXCLUSIVE. 50.0 refuses the whole block (the clock included);
    // 50.5 opens it. The clock decay is the observable: no gate, no decay.
    for (surface, decays) in [(50.0f64, false), (50.5, true), (2.0, false)] {
        let mut app = ready_app();
        app.world.world_surface = surface;
        app.world.slime_rain = true;
        app.world.slime_rain_time = 1000.0;
        update_world_tick(&mut app, STEP);
        let want = if decays { 999.0 } else { 1000.0 };
        assert_eq!(app.world.slime_rain_time, want, "surface {surface}");
    }
    // The remix half opens the gate even without a surface (`|| remixWorld`).
    let mut app = ready_app();
    app.world.world_surface = 2.0;
    app.wind.remix_world = true;
    app.world.slime_rain = true;
    app.world.slime_rain_time = 1000.0;
    update_world_tick(&mut app, STEP);
    assert_eq!(app.world.slime_rain_time, 999.0, "remix opens the gate");
}

#[test]
fn w4_f39_the_clock_decays_before_the_rain_section_and_stops_on_update_time() {
    // `Main.cs:66684-66691`: the positive clock decays `dayRate` and the
    // `<= 0` expiry calls `StopSlimeRain` — ONE `Next(3024, 6048)` draw on
    // the `UpdateTime` stream, ahead of the travel roll (`:66864`). The
    // rain section is not running (`raining` false, the start arms miss on
    // this seed), so the stream is exactly [cooldown, travel].
    let mut app = ready_app();
    app.world.slime_rain = true;
    app.world.slime_rain_time = 1.0; // one dayRate-1 tick expires it
    app.world.slime_rain_kills = 9; // a nonzero seed so the survival check is meaningful
    let mut twin = UnifiedRandom::new(app.world.seed as i32);
    let want_cooldown = -(twin.next_range(3024, 6048) as f64) * 100.0;
    let cloud_bg = app.cloud_field.cloud_bg_active;
    update_world_tick(&mut app, STEP);
    // The rain section's start arms (`Main.cs:66726-66761`) follow the slime
    // clock on the same stream: the stopped clock cleared `Main.slimeRain`,
    // so the ×5.75 roll draws (the ready player keeps the `>= 120` gate open).
    twin_rain_start_arms(weather_day_rate(&app), cloud_bg, &mut twin);
    // scene_1509: `Sandstorm.UpdateTime` (`Main.cs:66803`) follows the slime
    // block on the shared stream, ahead of the travel roll. The stopped
    // clock is negative, so the morning roll's `slimeRainTime == 0` gate
    // keeps it closed and it draws nothing.
    twin_sandstorm(&app, &mut twin);
    let _travel = twin.next_max((27000.0 / 1.0) as i32 * 4);
    // The homeless-arrival roll follows the visit roll on the SAME
    // `Main.rand` stream (`Main.cs:66882-66901`: `Next(maxValue)` with
    // `maxValue = (int)(27000.0 / dayRate)`).
    let _homeless = twin.next_max((27000.0 / 1.0) as i32);
    assert!(!app.world.slime_rain, "the expiry stopped the rain");
    assert_eq!(app.world.slime_rain_time, want_cooldown);
    assert_eq!(
        *app.rngs.stream(crate::app::RngKey::UpdateTime),
        twin,
        "the stop drew Next(3024,6048) BEFORE the sandstorm + travel rolls"
    );
    // The kill counter survives the stop (`Main.cs:66623-66656` clears
    // only the flag/clock/warning — the counter resets in StartSlimeRain).
    assert_eq!(app.world.slime_rain_kills, 9, "the stop keeps the counter");
}

#[test]
fn w4_f39_the_negative_cooldown_climbs_and_snaps_to_zero() {
    // `Main.cs:66692-66698`: the negative clock climbs `dayRate` per tick;
    // an overshoot past zero snaps to EXACTLY 0.0 (`:66697`) — the next
    // tick's `slimeRainTime == 0` BusyWithAnyInvasion gate then opens.
    let mut app = ready_app();
    app.world.slime_rain_time = -2.0;
    update_world_tick(&mut app, STEP); // -2 + 1 = -1, still negative
    assert_eq!(app.world.slime_rain_time, -1.0);
    update_world_tick(&mut app, STEP); // -1 + 1 = 0, the boundary
    assert_eq!(app.world.slime_rain_time, 0.0);
    // The overshoot arm: -0.5 + 1 = +0.5 → snapped to 0, NOT left positive
    // (a positive clock would decay as a running event next tick).
    app.world.slime_rain_time = -0.5;
    update_world_tick(&mut app, STEP);
    assert_eq!(app.world.slime_rain_time, 0.0, "the overshoot snaps");
    // The climb draws nothing — the clock walk is RNG-free.
    let mut app = ready_app();
    app.world.slime_rain_time = -100.0;
    let mut twin = UnifiedRandom::new(app.world.seed as i32);
    let cloud_bg = app.cloud_field.cloud_bg_active;
    update_world_tick(&mut app, STEP);
    assert_eq!(app.world.slime_rain_time, -99.0);
    // The rain start arms (`Main.cs:66726-66761`) draw on the same stream
    // ahead of the sandstorm: `Main.slimeRain` is down, the player is ready.
    twin_rain_start_arms(weather_day_rate(&app), cloud_bg, &mut twin);
    // scene_1509: the `Sandstorm.UpdateTime` baseline (`:66803`) leads the
    // travel roll; the negative clock keeps the morning roll closed.
    twin_sandstorm(&app, &mut twin);
    let _travel = twin.next_max(27000 * 4); // the travel roll
    // The homeless-arrival roll (`Main.cs:66890-66896`, `Next(27000)`) rides
    // the same stream right after it.
    let _homeless = twin.next_max(27000);
    assert_eq!(
        *app.rngs.stream(crate::app::RngKey::UpdateTime),
        twin,
        "the cooldown climb consumed no draw"
    );
}

#[test]
fn w4_f39_a_rain_ending_this_tick_does_not_open_the_slime_roll() {
    // The C# ladder (`Main.cs:66700`/`:66726`) picks its arm ONCE off the
    // branch-entry `Main.raining`: a rain that expires INSIDE
    // `Rain::update_time` (`:66710-66717`) leaves the tick in the raining arm —
    // the start arms and the slime roll (`:66762`, inside the else-if)
    // stay closed until the next tick. A fire-seeded slime roll would
    // otherwise start the event on the very tick the rain died.
    // `day_time = false` keeps the travel roll (`:66855-66864`) gated too, so
    // the UpdateTime stream is EXACTLY the slime-roll draw (or nothing).
    let mut app = ready_app();
    app.world.day_time = false;
    app.world.downed_slime_king = true; // num3 = 450000 at dayRate 1
    app.rain.arm_raining_for_test(1, 0.8); // expires this tick (drain 1 → 0)
    // The next tick enters NOT raining, so the rain start arms
    // (`Main.cs:66726-66761`) draw BEFORE the slime roll; pick a seed whose
    // arms all miss and whose slime roll (`:66782`) then hits. `day_time =
    // false` above kept this tick's travel roll gated.
    let day_rate = weather_day_rate(&app);
    let cloud_bg = app.cloud_field.cloud_bg_active;
    let fire = (1..2_000_000i32)
        .find(|&s| {
            let mut probe = UnifiedRandom::new(s);
            !twin_rain_start_arms(day_rate, cloud_bg, &mut probe)
                && probe.next_max(450_000) == 0
        })
        .expect("a fire seed exists");
    app.rngs.reset(fire);
    update_world_tick(&mut app, STEP);
    assert!(!app.rain.is_raining(), "the rain expired inside the tick");
    assert!(!app.world.slime_rain, "the roll stayed closed this tick");
    // scene_1509: the only `UpdateTime` draws are the `Sandstorm.UpdateTime`
    // baseline (`Main.cs:66803`); the raining-arm ladder never runs the roll.
    let mut pristine = UnifiedRandom::new(fire);
    twin_sandstorm(&app, &mut pristine);
    assert_eq!(
        *app.rngs.stream(crate::app::RngKey::UpdateTime),
        pristine,
        "the raining-arm tick consumed only the sandstorm baseline — no slime draw"
    );
    // The next tick (now entering NOT raining, and the morning sun back)
    // runs the roll — reset the stream to the fire prefix so its FIRST draw
    // is the hit (the roll precedes the sandstorm in stream order); the
    // travel roll (`:66864`) follows the duration draw.
    *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
    app.world.day_time = true;
    update_world_tick(&mut app, STEP);
    assert!(app.world.slime_rain, "the next tick's roll fired");
    let mut twin = UnifiedRandom::new(fire);
    assert!(
        !twin_rain_start_arms(day_rate, cloud_bg, &mut twin),
        "the arms miss (the fire seed pays them first)"
    );
    let _hit = twin.next_max(450_000);
    let _duration = twin.next_range(32400, 54000);
    twin_sandstorm(&app, &mut twin);
    let _travel = twin.next_max(27000 * 4);
    // The homeless-arrival roll (`Main.cs:66890-66896`) closes the tick's
    // `Main.rand` draws after the visit roll.
    let _homeless = twin.next_max(27000);
    assert_eq!(
        *app.rngs.stream(crate::app::RngKey::UpdateTime),
        twin,
        "the roll + the StartSlimeRain duration + the sandstorm + the travel roll drew in order"
    );
}

#[test]
fn w4_f39_the_slime_rain_flag_gates_the_rain_start_arms() {
    // `Main.cs:66726`: `!Main.slimeRain` gates the start arms — while the
    // event is up, no rain can start (and the slime roll is closed too).
    // The arms draw `rand.Next((int)(num2 * 5.75))` from `Main.rand` under
    // `SwapRandom("UpdateTime")` (`Main.cs:66749`) — the `UpdateTime` stream,
    // NOT Rain's private splitmix (`Rain::with_forced` only seeds the drops'
    // stream), so seed `UpdateTime` with a fire seed whose FIRST arm draw is
    // 0. With the slime flag up the tick must consume no arm draw; the same
    // seed starts rain when the flag is down (the control below).
    let mut app = ready_app();
    let day_rate = weather_day_rate(&app);
    let num2 = 86400 / if day_rate == 0 { 1 } else { day_rate };
    let arm_bound = ((num2 as f64) * 5.75) as i32;
    let fire = (1..2_000_000i32)
        .find(|&s| UnifiedRandom::new(s).next_max(arm_bound) == 0)
        .expect("a fire seed exists");
    *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
    app.rain = Rain::with_forced(0, None, false);
    app.world.slime_rain = true;
    app.world.slime_rain_time = 30000.0;
    update_world_tick(&mut app, STEP);
    assert!(!app.rain.is_raining(), "the slime flag gated the start arms");
    // The only `UpdateTime` draws are the `Sandstorm.UpdateTime` baseline
    // (`Main.cs:66803`) and the travel + homeless rolls (`:66864`, `:66896`) —
    // the fire seed's first arm draw was never reached.
    let mut twin = UnifiedRandom::new(fire);
    twin_sandstorm(&app, &mut twin);
    let _travel = twin.next_max(27000 * 4);
    let _homeless = twin.next_max(27000);
    assert_eq!(
        *app.rngs.stream(crate::app::RngKey::UpdateTime),
        twin,
        "the slime flag suppressed the 5.75 start-arm draw"
    );
    // Control: the same fire seed with the slime flag down fires the arm and
    // starts rain (a removed gate would flip the assertions above).
    let mut open = ready_app();
    *open.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
    open.rain = Rain::with_forced(0, None, false);
    update_world_tick(&mut open, STEP);
    assert!(open.rain.is_raining(), "the fire seed's arm hit starts rain");
}

#[test]
fn w4_f39_lanterns_up_stops_the_rain_and_gates_the_arms() {
    // `Main.cs:66704-66707`: `LanternsUp → StopRain()` — no drain, no
    // strength roll, the rain ends at once. `:66726`: `!LanternsUp &&
    // !NextNightIsLanternNight` gate the start arms and the slime roll.
    let mut app = ready_app();
    app.rain.arm_raining_for_test(5000, 0.8);
    // `manual_lanterns` (the lantern item) — `LanternNight.UpdateTime`'s
    // persistence clear only drops `genuine_lanterns` (`LanternNight.cs:129-131`), so the
    // flag stays up across the tick and the gate is observable.
    app.world_events.manual_lanterns = true;
    let rain_state = app.rain.rng_state_for_test();
    update_world_tick(&mut app, STEP);
    assert!(!app.rain.is_raining(), "the lantern night stopped the rain");
    assert_eq!(app.rain.rain_time_for_test(), 0, "StopRain pins rainTime (`:66467`)");
    assert_eq!(app.rain.rng_state_for_test(), rain_state, "the stop arm draws nothing");
    // The next-night flag alone (lanterns NOT up) gates the start arms:
    // the same `UpdateTime` fire seed that starts rain stays dry here.
    let mut app = ready_app();
    let day_rate = weather_day_rate(&app);
    let num2 = 86400 / if day_rate == 0 { 1 } else { day_rate };
    let arm_bound = ((num2 as f64) * 5.75) as i32;
    let fire = (1..2_000_000i32)
        .find(|&s| UnifiedRandom::new(s).next_max(arm_bound) == 0)
        .expect("a fire seed exists");
    *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(fire);
    app.rain = Rain::with_forced(0, None, false);
    app.world_events.next_night_is_lantern_night = true;
    update_world_tick(&mut app, STEP);
    assert!(!app.rain.is_raining(), "the next-night flag gated the arms");
    // No arm draw was reached: only the sandstorm baseline (`Main.cs:66803`)
    // and the travel + homeless rolls (`:66864`, `:66896`) consumed the stream.
    let mut twin = UnifiedRandom::new(fire);
    twin_sandstorm(&app, &mut twin);
    let _travel = twin.next_max(27000 * 4);
    let _homeless = twin.next_max(27000);
    assert_eq!(
        *app.rngs.stream(crate::app::RngKey::UpdateTime),
        twin,
        "no start-arm draw under the next-night gate"
    );
}

#[test]
fn w4_f39_the_morning_roll_gates_are_the_busy_invasion_set() {
    // `Main.cs:66762` + `NPC.cs:7056-7063`: the roll refuses while any of
    // the BusyWithAnyInvasionOfSorts flags is up, in the afternoon, at
    // night, or with a spent/cooldown slime clock. Each gate consumes NO
    // UpdateTime draw beyond the rain start arm (`Main.cs:66749`), the
    // sandstorm gate and the travel roll (the roll's `&&` chain
    // short-circuits before `Next(num3)`).
    for gate in [
        "blood_moon",
        "eclipse",
        "snow_moon",
        "pumpkin_moon",
        "invasion",
        "dd2",
        "afternoon",
        "night",
        "cooldown",
    ] {
        let mut app = ready_app();
        match gate {
            "blood_moon" => app.world.blood_moon = true,
            "eclipse" => app.world.eclipse = true,
            "snow_moon" => app.world.snow_moon = true,
            "pumpkin_moon" => app.world.pumpkin_moon = true,
            "invasion" => app.world.invasion_type = 1,
            "dd2" => app.world.dd2_event_ongoing = true,
            "afternoon" => app.world.time = 30000.0,
            "night" => app.world.day_time = false,
            "cooldown" => app.world.slime_rain_time = -100.0,
            _ => unreachable!(),
        }
        let mut twin = UnifiedRandom::new(app.world.seed as i32);
        let cloud_bg = app.cloud_field.cloud_bg_active;
        update_world_tick(&mut app, STEP);
        assert!(!app.world.slime_rain, "{gate} refused the roll");
        // The rain start arms (`Main.cs:66726-66761`) draw on the shared
        // stream between the (refused) roll and the sandstorm: the fixture is
        // not raining and its 200-HP player keeps `statLifeMax >= 120` open.
        twin_rain_start_arms(weather_day_rate(&app), cloud_bg, &mut twin);
        // scene_1509: `Sandstorm.UpdateTime` (`:66803`) always draws on the
        // shared stream between the (refused) roll and the travel roll.
        twin_sandstorm(&app, &mut twin);
        if gate != "afternoon" && gate != "night" {
            let _travel = twin.next_max(27000 * 4);
            // The homeless-arrival roll shares the day window and stream
            // (`Main.cs:66882-66901`, `Next(27000)`).
            let _homeless = twin.next_max(27000);
        }
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            twin,
            "{gate}: no slime draw beyond the sandstorm + travel rolls"
        );
    }
}

#[test]
fn w4_f39_the_ready_gate_edges_are_exclusive_and_the_not_ready_arm_draws_nothing() {
    // `Main.cs:67011`: `statLifeMax > 140 && statDefense > 8` — BOTH
    // exclusive. 140/8 refuses, 141/9 arms. The classic not-ready arm
    // (`(flag3 || expertMode)`, `:66782`) short-circuits before the draw.
    for (hp, def, ready) in [(140i32, 9i32, false), (141, 8, false), (141, 9, true)] {
        let mut app = ready_app();
        app.player.as_mut().unwrap().max_hp = hp;
        app.player.as_mut().unwrap().stat_defense = def;
        app.world.downed_slime_king = true;
        let mut twin = UnifiedRandom::new(app.world.seed as i32);
        let cloud_bg = app.cloud_field.cloud_bg_active;
        // The rain start arms (`Main.cs:66726-66761`) precede the slime roll:
        // all three fixtures keep `statLifeMax >= 120` (140/141), so the
        // ×5.75 roll draws whatever the King-Slime ready flag says.
        twin_rain_start_arms(weather_day_rate(&app), cloud_bg, &mut twin);
        // `Main.cs:66782`'s `Next(num3) == 0` draws only when ready (the
        // `flag3 || expertMode` gate); a hit then `StartSlimeRain`'s
        // `Next(32400, 54000)` (`:66603`).
        if ready && twin.next_max(450_000) == 0 {
            let _duration = twin.next_range(32400, 54000);
        }
        update_world_tick(&mut app, STEP);
        // scene_1509: `Sandstorm.UpdateTime` (`:66803`) follows the roll.
        twin_sandstorm(&app, &mut twin);
        let _travel = twin.next_max(27000 * 4);
        // The homeless-arrival roll (`Main.cs:66890-66896`).
        let _homeless = twin.next_max(27000);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            twin,
            "hp {hp} def {def}: ready={ready}"
        );
    }
}

#[test]
fn w4_f39_start_slime_rain_refuses_remix_and_the_50_surface_edge() {
    // `Main.cs:66580`: `remixWorld || !isThereAWorldSurface || slimeRain`
    // — the remix seed refuses outright (W4-f39: the port HAS the seed
    // flag now), and the surface edge is `> 50.0` (`Main.cs:2998`).
    let mut world = tr_core::World::new("t".into(), 64, 64);
    world.world_surface = 200.0;
    world.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
    let mut rng = UnifiedRandom::new(7);
    let pristine = rng.clone();
    assert!(!super::start_slime_rain(&mut world, false, &mut rng));
    assert_eq!(rng, pristine, "the remix refusal draws nothing");
    world.seeds = tr_core::seeds::SeedFlags::none();
    world.world_surface = 50.0; // the exclusive edge
    assert!(!super::start_slime_rain(&mut world, false, &mut rng));
    assert_eq!(rng, pristine, "the 50.0 edge draws nothing");
    world.world_surface = 50.5;
    assert!(super::start_slime_rain(&mut world, false, &mut rng));
    assert!(world.slime_rain);
}
