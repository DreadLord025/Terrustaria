// W4-f39 census — the menu-return `ClearVisualPostProcessEffects`
// (`Main.cs:53643-53645`, queued from `SaveAndQuitCallBack` at
// `WorldGen.cs:6627` and `JustQuit` at `:6598`, drained by
// `ConsumeAllMainThreadActions` in `Main.Update` before the next `Draw`).
// `slimeRain = false; slimeRainTime = 0.0; slimeWarningTime = 0;` runs
// before `DrawMenu`'s `menuMode <= 1 && slimeRain` arm (`Main.cs:49562`),
// so `StopSlimeRain` never fires on the menu return: no negative cooldown,
// no 420-tick warning, no `Main.rand` (`Next(3024,6048)`) draw.
// Written-not-run (code-only lane).

use crate::app::flow::front_flow_tests::flow_app;

/// A flow app with a scratch save path (the save funnel writes the world).
fn quit_app(name: &str) -> crate::app::App {
    let mut app = flow_app(None, vec![], vec![]);
    let dir = crate::test_world_helpers::test_scratch(&format!("saveglue-f39-{name}"));
    app.world_path = dir.join("world.trwld");
    app
}

#[test]
fn w4_f39_save_and_quit_stops_a_running_slime_rain() {
    // `WorldGen.cs:6627` queues `Main.ClearVisualPostProcessEffects`;
    // `Main.Update` drains it (`Main.cs:17065`) before `DrawMenu` runs, and
    // `Main.cs:53643-53645` zeroes the triple unconditionally, so the
    // `menuMode <= 1 && slimeRain` gate (`Main.cs:49562`) sees `false` and
    // `StopSlimeRain` (`Main.cs:66623-66656`) never draws
    // `-Next(3024,6048)*100` from `Main.rand` (`rngs.global()`).
    let mut app = quit_app("stop");
    app.world.slime_rain = true;
    app.world.slime_rain_time = 30000.0;
    app.world.slime_rain_kills = 42;
    app.world.slime_warning_time = 42;
    let pristine = app.rngs.global().clone();
    app.save_and_quit();
    assert!(!app.world.slime_rain, "the quit clear stopped the rain");
    assert_eq!(
        app.world.slime_rain_time, 0.0,
        "ClearVisualPostProcessEffects zeroes the clock"
    );
    assert_eq!(app.world.slime_rain_kills, 42, "the kill counter survives");
    assert_eq!(app.world.slime_warning_time, 0, "no 420-tick warning armed");
    assert_eq!(
        *app.rngs.global(),
        pristine,
        "no Main.rand draw on the quit clear"
    );
    assert!(app.menu.is_some(), "the menu opened");
}

#[test]
fn w4_f39_save_and_quit_with_no_rain_zeroes_the_cooldown() {
    // `Main.cs:53644`: `slimeRainTime = 0.0` is unconditional — a negative
    // cooldown is wiped too, and no RNG is touched.
    let mut app = quit_app("norain");
    app.world.slime_rain = false;
    app.world.slime_rain_time = -100.0;
    let pristine = app.rngs.global().clone();
    app.save_and_quit();
    assert_eq!(
        app.world.slime_rain_time, 0.0,
        "the quit clear zeroes the cooldown"
    );
    assert_eq!(app.world.slime_warning_time, 0, "no warning armed");
    assert_eq!(
        *app.rngs.global(),
        pristine,
        "the no-rain menu return drew nothing"
    );
}
