//! Liquid and waterfall simulation (plan stage A4): the cellular
//! `Liquid.UpdateLiquid` flow at the original 30 Hz rate and the fixed 60 Hz
//! `WaterfallManager.UpdateFrame` / `FindWaterfalls` scan.

use glam::Vec2;

use crate::app::App;

/// Fixed 60 Hz liquid stepping; the `WorldGen.UpdateWorld` driver
/// (`WorldGen.cs:71526-71534`) runs `Liquid.UpdateLiquid` every second tick
/// via `Liquid.skipCount` — the counter rides `LiquidSystem` itself (the C#
/// static, `Liquid.cs:19`), so `ReInit` resets the window on a world swap.
pub(crate) fn update_liquids(app: &mut App, dt: f32) {
    let liquids = &mut app.liquids;
    let world = &mut app.world;
    let audio = &mut app.audio;
    // The retirement-tail kills drain inside the tick (the `liquids` borrow)
    // and resolve after it (the `app` borrow) - the two cannot overlap.
    // W4-g83 contract 2: the liquid tick's ACTIVE genRand stream - the C#
    // `UpdateLiquid` swap (`WorldGen.cs:71528`); the merge-tile KillTile's
    // framing dispatch (the seaweed tip re-rolls) draws it, and the drained
    // kills below resolve on the SAME `RngKey::UpdateLiquid` stream (the
    // stream the C# `KillTile` drops draw under the swap).
    let rng = app.rngs.stream(crate::app::RngKey::UpdateLiquid);
    let mut pending_kills = Vec::new();
    app.liquid_step.tick(dt, |_| {
        // `WorldGen.cs:71526-71533` - `skipCount++; if (skipCount > 1)
        // { using (Main.SwapRandom("UpdateLiquid")) UpdateLiquid();
        // skipCount = 0; }`, verbatim on the engine driver.
        if liquids.update_world_tick(world, rng) {
            // `Liquid.cs:1345-1347`: the live merge plays its
            // `PlayLiquidChangeSound` inline — the port's engine is pure,
            // so it queues the events and the tick plays them here
            // (S1-E-25). The C#'s `!Main.gameMenu` half of the gate is the
            // caller's own: the settlement pass never runs in the menu.
            for (kind, x, y) in liquids.drain_merge_events() {
                audio.play_liquid_change(kind, x, y);
            }
            // `Liquid.cs:1580-1598` / `WorldGen.cs:80435-80448`: the
            // retirement-tail herb/lily-pad/liquid-death kills spawn their
            // drops inline under the UpdateLiquid swap — the port queues
            // the records and resolves them after the tick (W4-g47).
            pending_kills.extend(liquids.drain_edit_kills());
        }
    });
    app.liquid_step.cap_backlog();
    crate::world_sim::editing::resolve_liquid_edit_kills(app, pending_kills);
}

/// Fixed 60 Hz `WaterfallManager.UpdateFrame` only — the animation counters.
/// E6-12: `FindWaterfalls` runs at the C# draw site (`Main.cs:61841`, after
/// `DoDraw_UpdateCameraPosition`), not on this update-phase accumulator.
pub(crate) fn update_waterfalls(app: &mut App, dt: f32) {
    let waterfall = &mut app.waterfall;
    app.waterfall_step
        .tick(dt.min(0.25), |_| waterfall.update_tick());
    app.waterfall_step.cap_backlog();
}

/// `Main.cs:61841`: `waterfallManager.FindWaterfalls(instantBGTransitionCounter
/// == 10)` once per drawn frame, after the draw-time camera update.
pub(crate) fn find_waterfalls_at_draw(app: &mut App, screen: Vec2, forced: bool) {
    // `WaterfallManager.cs:119-122`: the scan rectangle truncates the raw
    // unscaled `Main.screenPosition`/screen size (`(int)` casts, no zoom
    // divide, no floor/ceil); the `-1`/`+2` margins live inside
    // `find_waterfalls`. The view's top-left is camera - screen/2, the same
    // S1-E-19 `Camera.UnscaledPosition` convention the draw pass feeds
    // `ScreenInfo`.
    let view = tr_core::waterfall::WaterfallManager::scan_view(
        [app.camera.x - screen.x * 0.5, app.camera.y - screen.y * 0.5],
        screen.x,
        screen.y,
    );
    // `Main.cs:61841`: `FindWaterfalls(Main.instantBGTransitionCounter == 10)`;
    // the forced flag is sampled by the caller before `DrawBG`'s counter
    // decrement (`update_bg_visibility`).
    app.waterfall.find_waterfalls(&app.world, view, forced);
}
