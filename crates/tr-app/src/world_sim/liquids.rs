//! Liquid and waterfall simulation (plan stage A4): the cellular
//! `Liquid.UpdateLiquid` flow at the original 30 Hz rate and the fixed 60 Hz
//! `WaterfallManager.UpdateFrame` / `FindWaterfalls` scan.

use glam::Vec2;

use crate::app::App;

/// The App-side [`tr_core::liquid::LiquidSink`] (audit c25290): resolves each
/// liquid-pass `KillTile` record INLINE at the cell that produced it, ON the
/// `UpdateLiquid` stream (`WorldGen.cs:72297` wraps `Liquid.UpdateLiquid` in
/// `Main.SwapRandom("UpdateLiquid")`), so the drop rolls interleave with the
/// pass's own `Next(30)` draw (`Liquid.cs:899`). The walker runs against a
/// detached world + stream + `LiquidSystem`; [`Self::kill`] swaps them back
/// into `app` for the resolve (nested `Liquid.AddWater` wakes hit the live
/// active list) and out again.
struct LiquidInlineSink<'a> {
    app: &'a mut App,
}

impl tr_core::liquid::LiquidSink for LiquidInlineSink<'_> {
    fn kill(
        &mut self,
        liquids: &mut tr_core::liquid::LiquidSystem,
        world: &mut tr_core::World,
        rng: &mut tr_core::UnifiedRandom,
        kill: tr_core::edit::TileKill,
    ) {
        std::mem::swap(liquids, &mut self.app.liquids);
        std::mem::swap(world, &mut self.app.world);
        let key = crate::app::RngKey::UpdateLiquid;
        std::mem::swap(rng, self.app.rngs.stream(key));
        crate::world_sim::editing::resolve_liquid_edit_kills(self.app, vec![kill]);
        std::mem::swap(rng, self.app.rngs.stream(key));
        std::mem::swap(world, &mut self.app.world);
        std::mem::swap(liquids, &mut self.app.liquids);
    }

    /// `WorldGen.ReplaceTile`'s dust burst (`WorldGen.cs:63179-63183`) on
    /// the pre-swap anchor cell: the `UpdateLiquid` stream is `Main.rand`
    /// (the `SwapRandom("UpdateLiquid")` swap, `WorldGen.cs:72297`), and
    /// `WorldGen.genRand` IS that `Main.rand` (`WorldGen.cs:4349`), so the
    /// ladder and spawn draws both ride the swapped stream (A05-0001).
    fn tile_dust(
        &mut self,
        world: &mut tr_core::World,
        rng: &mut tr_core::UnifiedRandom,
        x: i32,
        y: i32,
        old: tr_core::tile::Tile,
    ) {
        std::mem::swap(world, &mut self.app.world);
        let key = crate::app::RngKey::UpdateLiquid;
        std::mem::swap(rng, self.app.rngs.stream(key));
        let ctx = self.app.spawn_ctx();
        crate::world_dust_tile::tile_break_burst(
            rng,
            self.app.disco,
            &mut self.app.dust,
            &ctx,
            &self.app.world,
            x,
            y,
            &old,
            false,
        );
        std::mem::swap(rng, self.app.rngs.stream(key));
        std::mem::swap(world, &mut self.app.world);
    }

    /// `Liquid.cs:1366-1369` + `WorldGen.PlayLiquidChangeSound`
    /// (`WorldGen.cs:4535-4558`): the live merge cue plays INLINE at the
    /// merge cell on the detached `UpdateLiquid` stream (A05-0154), so the
    /// shimmer case-19 `Main.rand.Next(-20, 1)` pitch draw interleaves with
    /// the pass's own draws (`Next(30)`, kill drops) exactly like the C#.
    /// No state swap is needed: the audio path consumes only `rng`.
    fn liquid_change(
        &mut self,
        _liquids: &mut tr_core::liquid::LiquidSystem,
        rng: &mut tr_core::UnifiedRandom,
        kind: tr_core::liquid::TileChangeType,
        x: i32,
        y: i32,
    ) {
        self.app.audio.play_liquid_change(kind, x, y, rng);
    }
}

std::thread_local! {
    /// AUDIT-5 C1022: reusable placeholder `World`/`LiquidSystem` swapped
    /// into `App` while the liquid pass borrows the real ones. Constructed
    /// once per thread instead of on every 60 Hz tick.
    static LIQUID_PLACEHOLDERS: std::cell::RefCell<
        Option<(tr_core::World, tr_core::liquid::LiquidSystem)>,
    > = std::cell::RefCell::new(None);
}

/// Fixed 60 Hz liquid stepping; the `WorldGen.UpdateWorld` driver
/// (`WorldGen.cs:72294-72302`) runs `Liquid.UpdateLiquid` every second tick
/// via `Liquid.skipCount` — the counter rides `LiquidSystem` itself (the C#
/// static, `Liquid.cs:19`), so `ReInit` resets the window on a world swap.
pub(crate) fn update_liquids(app: &mut App, dt: f32) {
    // `Liquid.cs:996-1013` — host arm: feed `Main.netMode` and the active
    // player roster (`Main.player[0..15].active`: the local player plus the
    // remote mirrors) into the liquid pass.
    let net_mode = crate::bug_net::app_net_mode(app);
    let active_players = if net_mode == 2 {
        (usize::from(app.player.is_some()) + app.remote_players.len()).min(15) as u8
    } else {
        0
    };
    app.liquids.set_net_context(net_mode, active_players);
    // The stepper is swapped out so the tick closure can borrow `app` whole:
    // [`LiquidInlineSink`] resolves each edit kill through `&mut App` at the
    // producing cell (c25290). The live stepper (with its accumulator) goes
    // back right after the tick.
    let mut liquid_step = std::mem::replace(
        &mut app.liquid_step,
        super::step::FixedStepper::new(1.0 / 60.0, 8),
    );
    liquid_step.tick(dt, |_| {
        // `WorldGen.cs:72294-72301` - `skipCount++; if (skipCount > 1)
        // { using (Main.SwapRandom("UpdateLiquid")) UpdateLiquid();
        // skipCount = 0; }`, verbatim on the engine driver. The world, the
        // `UpdateLiquid` stream (the C# `Main.SwapRandom("UpdateLiquid")`
        // swap, `WorldGen.cs:72297`) and the liquid system are detached for
        // the pass so the inline sink can swap them back into `app` per kill.
        let (mut placeholder_world, mut placeholder_liquids) =
            LIQUID_PLACEHOLDERS.with(|slot| slot.borrow_mut().take()).unwrap_or_else(|| {
                let w = tr_core::World::new(String::new(), 1, 1);
                let l = tr_core::liquid::LiquidSystem::new(&w);
                (w, l)
            });
        let mut world = std::mem::replace(&mut app.world, placeholder_world);
        let key = crate::app::RngKey::UpdateLiquid;
        let mut stream =
            std::mem::replace(app.rngs.stream(key), tr_core::UnifiedRandom::new(0));
        let mut liquids = std::mem::replace(&mut app.liquids, placeholder_liquids);
        let ran = {
            let mut sink = LiquidInlineSink { app: &mut *app };
            let mut sink_opt: Option<&mut dyn tr_core::liquid::LiquidSink> = Some(&mut sink);
            liquids.update_world_tick_sink(&mut world, &mut stream, &mut sink_opt)
        };
        if ran {
            // `Liquid.cs:1366-1369`: the live merge plays its
            // `PlayLiquidChangeSound` inline — [`LiquidInlineSink::liquid_change`]
            // plays it at the merge cell on the pass stream (A05-0154). The
            // drain stays as a fallback for any event queued without a sink.
            // The C#'s `!Main.gameMenu` half of the gate is the caller's own:
            // the settlement pass never runs in the menu.
            for (kind, x, y) in liquids.drain_merge_events() {
                app.audio.play_liquid_change(kind, x, y, &mut stream);
            }
        }
        placeholder_liquids = std::mem::replace(&mut app.liquids, liquids);
        placeholder_world = std::mem::replace(&mut app.world, world);
        // Publish the fresh `Tile.checkingLiquid` bits (`LiquidSystem::checking`)
        // for `WorldGen.PlaceTile`'s flower gate (`WorldGen.cs:60051`).
        // A05 / C0134: the checking bitmap only ever holds the active+buffer
        // cells (`set_checking(true)` at `add_water`, cleared by `del_water` /
        // the buffer promotion / `water_check` / `clear_pending_liquid`), so an
        // empty system's whole-world bitmap scan is guaranteed empty. Skip the
        // full-bitmap pass and clear the published vec in place; only scan
        // when there is a live checking cell to publish.
        if app.liquids.active_len() == 0 && app.liquids.buffered_len() == 0 {
            app.world.checking_liquid.clear();
        } else {
            app.world.checking_liquid = app.liquids.checking_snapshot();
        }
        *app.rngs.stream(key) = stream;
        // The retirement-tail herb/lily-pad/liquid-death kills
        // (`Liquid.cs:1591-1609`; `CheckAlch`/`CheckLilyPad`) and the
        // `AddWater`/`LiquidCheck`/`CreateLiquidMergeTile` kills
        // (`Liquid.cs:1204-1210`, `:1287-1289`, `:1372-1376`) resolve their
        // drops INLINE at the producing cell through [`LiquidInlineSink`],
        // on the `UpdateLiquid` swap. Any record queued by nested `add_water`
        // wakes during an inline resolve sits on the queue; resolve it here
        // on the same stream after the pass (fallback).
        let leftover = app.liquids.drain_edit_kills();
        if !leftover.is_empty() {
            crate::world_sim::editing::resolve_liquid_edit_kills(app, leftover);
        }
        LIQUID_PLACEHOLDERS.with(|slot| {
            *slot.borrow_mut() = Some((placeholder_world, placeholder_liquids));
        });
    });
    app.liquid_step = liquid_step;
    app.liquid_step.cap_backlog();
}

/// Fixed 60 Hz `WaterfallManager.UpdateFrame` only — the animation counters.
/// E6-12: `FindWaterfalls` runs at the C# draw site (`Main.cs:63543-63545`,
/// after `DoDraw_UpdateCameraPosition`), not on this update-phase accumulator.
pub(crate) fn update_waterfalls(app: &mut App, dt: f32) {
    let waterfall = &mut app.waterfall;
    app.waterfall_step
        .tick(dt.min(0.25), |_| waterfall.update_tick());
    app.waterfall_step.cap_backlog();
}

/// `Main.cs:63543-63545`: `if (!gameMenu && !onlyDrawFancyUI)
/// waterfallManager.FindWaterfalls(...)`. `gameMenu` is the menu/front regime
/// (`menu.is_some() || front.is_some()`), except the in-world chest-rename and
/// sign-edit keyboards, which are `IngameFancyUI` (`Main.editChest`/`editSign`)
/// and keep `gameMenu == false`. `Main.onlyDrawFancyUI` is set ONLY by
/// `UIWorldGenDebug.showMap` (`UIWorldGenDebug.cs:1433`/`:1470`); the port's
/// worldgen-debug overlay rides the front `WorldLoad` screen, already behind
/// `front.is_some()`, so the `gameMenu` gate covers it.
fn draw_scan_allowed(app: &App) -> bool {
    app.menu.is_none()
        && (app.front.is_none() || app.chest_editing() || app.sign_editing())
}

/// `Main.cs:63543-63545`: `waterfallManager.FindWaterfalls(instantBGTransitionCounter
/// == 10)` once per drawn frame, after the draw-time camera update, gated on
/// `!gameMenu && !onlyDrawFancyUI`.
pub(crate) fn find_waterfalls_at_draw(app: &mut App, screen: Vec2, forced: bool) {
    if !draw_scan_allowed(app) {
        return;
    }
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
    // `Main.cs:63545`: `FindWaterfalls(Main.instantBGTransitionCounter == 10)`;
    // the forced flag is sampled by the caller before `DrawBG`'s counter
    // decrement (`update_bg_visibility`).
    app.waterfall.find_waterfalls(&app.world, view, forced);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::flow::FrontScreen;
    use tr_core::world::World;

    fn waterfall_world() -> World {
        let mut w = World::new("wf".into(), 40, 40);
        let i = w.index(10, 10);
        w.tiles[i].kind = 196;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        w
    }

    /// c2795 — `Main.cs:63543-63545`: the draw-time `FindWaterfalls` runs
    /// only outside `gameMenu`/`onlyDrawFancyUI`. In-world frames scan; menu
    /// and front-end frames (including the world-load debug overlay) skip the
    /// call entirely (`forced` does not bypass the gate).
    #[test]
    fn c2795_find_waterfalls_is_gated_behind_game_menu() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = waterfall_world();
        assert!(draw_scan_allowed(&app), "in-world frame scans");
        find_waterfalls_at_draw(&mut app, Vec2::new(640.0, 480.0), true);
        assert_eq!(app.waterfall.count(), 1, "the 196 fall is found in-world");

        let mut app = flow_app(None, vec![], vec![]);
        app.world = waterfall_world();
        app.front = Some(FrontScreen::CharSelect);
        assert!(!draw_scan_allowed(&app), "front screen is gameMenu");
        find_waterfalls_at_draw(&mut app, Vec2::new(640.0, 480.0), true);
        assert_eq!(
            app.waterfall.count(),
            0,
            "the front end never runs FindWaterfalls (Main.cs:63543)"
        );
    }

    /// C1022 — the 60 Hz liquid tick reuses the thread-local placeholder
    /// `World`/`LiquidSystem` (same backing buffers) instead of allocating new
    /// ones via `World::new`/`LiquidSystem::new` on every tick.
    #[test]
    fn a5_c1022_liquid_tick_reuses_placeholder_world_and_system() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("liq".into(), 20, 20);
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        let marker = app.world.width;
        let snapshot = || {
            LIQUID_PLACEHOLDERS.with(|slot| {
                let slot = slot.borrow();
                let (w, l) = slot.as_ref().expect("placeholder parked after tick");
                (w.tiles.as_ptr() as usize, w.tiles.len(), l as *const _ as usize)
            })
        };
        // First tick on this thread may construct the placeholders; the
        // second tick must reuse the very same buffers.
        update_liquids(&mut app, 1.0 / 60.0);
        let first = snapshot();
        assert_eq!(app.world.width, marker, "real world restored");
        assert_eq!(app.world.tiles.len(), 20 * 20);
        update_liquids(&mut app, 1.0 / 60.0);
        assert_eq!(first, snapshot(), "placeholder buffers reused across ticks");
        assert_eq!(app.world.width, marker);
        assert_eq!(app.world.tiles.len(), 20 * 20);
    }

    /// C0134 — the idling 60 Hz liquid tick must not scan the whole checking
    /// bitmap: with no active/buffer cells the published snapshot is cleared
    /// in place (no stale bits survive), while a live active cell still
    /// publishes its checking bit (`WorldGen.cs:60051` gate).
    #[test]
    fn a5_c0134_idle_liquid_tick_clears_snapshot_and_live_cell_publishes() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("liq".into(), 20, 20);
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        let i = app.world.index(10, 10);
        app.world.checking_liquid = vec![i as u32];
        for _ in 0..3 {
            update_liquids(&mut app, 1.0 / 60.0);
        }
        assert!(
            app.world.checking_liquid.is_empty(),
            "an empty active/buffer set clears the stale snapshot without a bitmap scan"
        );
        // A live liquid cell queues into `active` (bit set): the snapshot is
        // still published on the next tick even before the pass runs.
        app.world.tiles[i].liquid = 255;
        let mut rng = tr_core::UnifiedRandom::new(1);
        app.liquids
            .add_water(&mut app.world, &mut rng, 10, 10);
        assert_eq!(app.liquids.active_len(), 1, "water cell queued");
        update_liquids(&mut app, 1.0 / 60.0);
        assert!(
            app.world.checking_liquid.contains(&(i as u32)),
            "a live active cell's checking bit is published"
        );
    }
}
