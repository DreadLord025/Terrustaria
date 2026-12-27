//! The gfx-quality gates (S1-B-6) — `Main.gfxQuality`'s adaptive loop
//! (`Main.cs:17237-17278`, wall-clock `fpsTimer` window + the `maxQ` arm
//! `:17258-17262`), the `qaStyle` override arms (`:17329-17340`) and
//! the per-update budgets they feed: `Main.maxDustToDraw` (`:17341-17349`),
//! `Gore.goreTime` (`:17350`), `Liquid.cycles`/`curMaxLiquid` (`:17353-17359`
//! — the port's `LiquidSystem::cycles`/`cur_max_liquid`, S1-A-8's runtime
//! pair), `LegacyLighting.RenderPhases` (`:17360-17379` — the field rides
//! for S1-E-19's legacy engine) and `Main.mapTimeMax` (`:17270-17277`). The
//! snow-dust budget gate (`:13326`) is `Main.snowing()`'s own break
//! (`crate::snow::snowing`/`main_dust.rs`, W4-d130/W4-g11 — the retired
//! `snow_cap` stand-in is gone).

use std::time::{Duration, Instant};

use crate::app::App;

/// `Main.gfxQuality` + its adaptive-loop state (`Main.cs:1034`/`:1036`).
#[derive(Debug)]
pub(crate) struct GfxQuality {
    /// `Main.gfxQuality` — starts at the C#'s 1.0 (`Main.cs:1036`) and adapts
    /// to the frame rate.
    pub quality: f32,
    /// `Main.gfxRate` — the climb step, self-reinforcing on good fps.
    pub rate: f32,
    /// `Main.fpsCount` (`:738`) — the DRAWN frames since the current window's
    /// start: incremented in `DoDraw` (`:63452`, [`Self::note_drawn_frame`]),
    /// read and reset by the per-second `DoUpdate` block (`:17240-17265`).
    fps_count: u32,
    /// `Main.fpsTimer` (`:740`, started at `:10958`): the wall-clock window
    /// start. `None` until the first counted frame — the C# gate reads
    /// `fpsTimer.ElapsedMilliseconds`, never the frame dt.
    window_start: Option<Instant>,
    /// `Main.maxQ` (`:1034`) — armed at the declaration and re-armed on the
    /// hidden-UI/focus-loss sites (`:47412`, `:63455`, `:64158`); the next
    /// per-second block snaps `gfxQuality` to 1 and disarms it
    /// (`:17258-17262`).
    pub(crate) max_q: bool,
    /// `Main.IsActive` — the other half of the `maxQ && IsActive` gate
    /// (`:17258`), mirrored from the window focus (`App::window_focused`,
    /// `loop.rs`'s winit `Focused` event) by [`Self::apply`].
    active: bool,
    /// `Main.maxDustToDraw` (`:17341-17349`).
    pub max_dust_to_draw: i32,
    /// `Gore.goreTime` (`:17350`) — the gore system is S1-E-1's; the value
    /// rides here until then.
    pub gore_time: i32,
    /// `LegacyLighting.RenderPhases` (`:17360-17379`) — the legacy engine's
    /// consumer is S1-E-19's.
    pub render_phases: i32,
    /// `Main.mapTimeMax` (`:17270-17277`).
    pub map_time_max: i32,
    /// `Main.updateRate` (`Main.cs:1062`) — the latched `uCount` of the last
    /// one-second window (`:17263`), the `ups` figure of `DrawFPS`.
    pub update_rate: u32,
    /// `Main.uCount` (`Main.cs:1060`) — the updates counted in the current
    /// window (`:17307`), reset at the roll (`:17269`).
    u_count: u32,
}

impl Default for GfxQuality {
    fn default() -> Self {
        Self {
            // `Main.gfxQuality = 1f` (`Main.cs:1036`) — the adaptive loop only
            // lowers it from there; the `maxQ` first-second snap (`:17258-17262`)
            // is the field's own, not this seed.
            quality: 1.0,
            rate: 0.01,
            fps_count: 0,
            // `fpsTimer.Start()` (`Main.cs:10958`): `None` is the stopped
            // stopwatch, the first counted frame starts the window.
            window_start: None,
            // `Main.maxQ = true` (`Main.cs:1034`).
            max_q: true,
            active: true,
            // `Main.maxDustToDraw = 6000` (`Main.cs:1108`);
            // `apply` recomputes it from the live quality every frame.
            max_dust_to_draw: 6000,
            // The static declaration seeds (`Gore.cs:16` `goreTime = 600`,
            // `Graphics/Light/LegacyLighting.cs:112` `RenderPhases = 4`,
            // `Main.cs:884` `mapTimeMax = 30`); `apply`/`count_frame` overwrite
            // them with the live quality budgets once the first update/second
            // runs.
            gore_time: 600,
            render_phases: 4,
            map_time_max: 30,
            update_rate: 0,
            u_count: 0,
        }
    }
}

// W4-g11: `snow_cap` retired — the `Main.cs:13326` budget gate is
// `Main.snowing()`'s own per-iteration break over the live type-76 pool
// population (`main_dust.rs`), not a Rain-vector cap.

impl GfxQuality {
    /// `Main.DoDraw`'s `fpsCount++` (`Main.cs:63452`): the drawn frames since
    /// the current window's start. It runs on every drawn frame — `DoDraw` is
    /// independent of the update-side capture gate (`:17161-17165`) and focus
    /// return (`:17402-17413`), so the count keeps accumulating while
    /// capturing/unfocused. `frames` is 60 under `TR_SHOT` (the dt-pinned
    /// harness clock counts one drawn frame as one 1/60 s step).
    pub fn note_drawn_frame(&mut self, frames: u32) {
        self.fps_count += frames;
    }

    /// The per-update half of the adaptive loop (`Main.cs:17237-17278`): once
    /// the `fpsTimer` window reads a real second, run the fps arms over the
    /// [`Self::note_drawn_frame`] count.
    ///
    /// The window is wall-clock (`fpsTimer.ElapsedMilliseconds`), not the
    /// frame dt — the C# `Restart()` (`:17266`) drops the overshoot instead of
    /// carrying it. `dt` stays in the signature for `frame_head` but no longer
    /// sums into the window.
    pub fn count_frame(&mut self, _dt: f32) {
        let now = Instant::now();
        let start = *self.window_start.get_or_insert(now);
        if now.duration_since(start) < Duration::from_secs(1) {
            // `:17307`: `uCount++` runs on every Update, window roll or not.
            self.u_count += 1;
            return;
        }
        // `fpsTimer.Restart()` (`:17266`): the next window starts at `now`,
        // so a 3.5 s window does not donate its overshoot to the next one.
        self.window_start = Some(now);
        // `:17263`/`:17269`: latch `updateRate = uCount`, then `uCount = 0`;
        // the `uCount++` of this update follows below (c1745).
        self.update_rate = self.u_count;
        self.u_count = 1;
        let fps = self.fps_count as f32;
        self.fps_count = 0;
        // `:17240-17249`: the climb arm and the drop arm.
        if fps >= 30.0 + 30.0 * self.quality {
            self.quality += self.rate;
            self.rate += 0.005;
        } else if fps < 29.0 + 30.0 * self.quality {
            self.rate = 0.01;
            self.quality -= 0.1;
        }
        // `:17250-17257` — the [0, 1] clamp.
        self.quality = self.quality.clamp(0.0, 1.0);
        // `:17258-17262` — the `maxQ` arm a17-bga-01-4: the first active
        // second after an arm snaps `gfxQuality` back to 1 and disarms.
        if self.max_q && self.active {
            self.quality = 1.0;
            self.max_q = false;
        }
        // `:17270-17277` — the map refresh budget.
        self.map_time_max = if self.quality < 0.8 {
            ((1.0 - self.quality) * 60.0) as i32
        } else {
            0
        };
        // `Main.gfxQuality` is the static `Main.DrawBackground`'s q/q1/q2
        // thresholds read (`Main.cs:54277-54278`): mirror the live value.
        crate::render::bg::set_live_gfx_quality(self.quality);
    }

    /// `Main.IsActive` (`Main.cs:17258`) + the draw-path re-arm
    /// `if (!IsActive) maxQ = true` (`Main.cs:63452-63456`): mirror the
    /// window focus and arm `maxQ` on every unfocused/hidden-UI frame. The
    /// C# runs this from `DoDraw` on every drawn frame — menus and focus
    /// pauses included — and the port's [`Self::apply`] (which calls this)
    /// already runs on every accepted non-capture frame: `app/frame.rs`
    /// (`gfx.apply(self)` in the `!in_world_branch && !capture` block) for
    /// menu/front/focus-paused frames and `app/frame/world.rs`
    /// (`gfx_quality_apply`) in-world, so the focus/menu gates are covered
    /// without a separate `frame_head` call.
    pub fn set_active(&mut self, window_focused: bool, hide_ui: bool) {
        self.active = window_focused;
        if !window_focused || hide_ui {
            self.max_q = true;
        }
    }

    /// `Main.maxQ = true` — arm the next per-second snap back to
    /// `gfxQuality = 1`: `Main.cs:64268` (`BlackFadeCameraTeleport`),
    /// `Player.cs:37818` (`Player.Teleport`'s `num > 0.1f || Style != 0` arm)
    /// and `Player.cs:37924` (`Player.Spawn`).
    pub fn arm_max_q(&mut self) {
        self.max_q = true;
    }

    /// `Main.maxQ` read (`camera`'s black-fade witness).
    pub fn max_q_armed(&self) -> bool {
        self.max_q
    }

    /// The per-update gates (`Main.cs:17329-17388` — the `Update` block after
    /// `DoUpdate_AnimateBackgrounds`). The liquid budget writes and the
    /// quickSettle override sit behind `!WorldGen.isGeneratingOrLoadingWorld`
    /// (`:17351`/`:17380`); the port's stand-in is the generation job
    /// (`App.world_gen_job`) / the `FrontScreen::WorldLoad` screen. It also
    /// carries the `maxQ` re-arms (`:47412`/`:63455`/`:64158`) via
    /// [`Self::set_active`]; the other writers arm through [`Self::arm_max_q`]
    /// (`camera::black_fade_camera_teleport`, `Player.Teleport`,
    /// `Player.Spawn`).
    pub fn apply(&mut self, app: &mut App) {
        // `:17329-17340` — the qaStyle overrides.
        match app.settings.quality {
            1 => self.quality = 1.0,
            2 => self.quality = 0.5,
            3 => self.quality = 0.0,
            _ => {}
        }
        // `Main.IsActive` (`:17258`) — the snap gate, mirrored from the window
        // focus; the unfocused and hidden-UI frames re-arm `maxQ`
        // (`:63455`'s `if (!IsActive)`, `:47412`/`:64158`'s `if (hideUI)`).
        self.set_active(app.window_focused, app.hide_ui);
        // `:17341-17349` — `Main.maxDustToDraw`.
        let mut max_dust = (6000.0 * (self.quality * 0.7 + 0.3)) as i32;
        if (self.quality as f64) < 0.9 {
            max_dust = (max_dust as f32 * self.quality) as i32;
        }
        if max_dust < 1000 {
            max_dust = 1000;
        }
        self.max_dust_to_draw = max_dust;
        // `:17350` — `Gore.goreTime`.
        self.gore_time = (600.0 * self.quality) as i32;
        // J8-1: the pool's static (`Gore.goreTime`) — the value `NewGore`'s
        // sticky/timeLeft chain and its 411-430 `goreTime == 0` arm read
        // (`Gore.cs:1341-1359`, `:1415-1420`, `:1439`). C# writes the field
        // every update (`Main.cs:17350`); the port's pool must follow.
        app.gore.gore_time = self.gore_time;
        // `:17353-17359` — the liquid budgets (the runtime pair S1-A-8 walks),
        // gated by `:17351`'s `if (!WorldGen.isGeneratingOrLoadingWorld)`: the
        // generation job (`App.world_gen_job`) and the `FrontScreen::WorldLoad`
        // screen are the port's stand-ins, so skip the liquid writes while
        // they are up.
        let generating_or_loading = app.world_gen_job.is_some()
            || matches!(
                app.front.as_ref(),
                Some(crate::app::flow::FrontScreen::WorldLoad(_))
            );
        let max_liquid = app.liquids.max_active();
        // The launch flag is process-wide in the C# (`Main.cs:1766`); the
        // settings copy is the master (re-read here so a mid-session sim
        // rebuild — `LiquidSystem::new` resets the field — cannot drop it).
        let reduced = app.settings.reduced_max_liquids;
        app.liquids.set_reduced_max_liquids(reduced);
        if !generating_or_loading {
            app.liquids.set_cycles((17.0 - 10.0 * self.quality) as usize);
            app.liquids
                .set_cur_max_liquid((max_liquid as f64 * 0.25 + max_liquid as f64 * 0.75 * self.quality as f64) as usize);
            // `:17355-17358` — `Setting_UseReducedMaxLiquids` overrides the
            // quality window with `2500 + 2500 * gfxQuality` (W4-g47 census).
            if reduced {
                app.liquids
                    .set_cur_max_liquid((2500.0 + 2500.0 * self.quality) as usize);
            }
            // `:17380-17388` — quickSettle overrides the quality budgets: the
            // full window and a single cycle, so the settle drain walks the
            // whole active list every update (W4-g47). The reduced-liquids
            // setting caps the override at a flat 5000 (`:17383-17386`).
            if app.liquids.quick_settle() {
                app.liquids.set_cur_max_liquid(if reduced { 5000 } else { max_liquid });
                app.liquids.set_cycles(1);
            }
        }
        // `:17360-17379` — the legacy light scanner's render phases.
        self.render_phases = if (self.quality as f64) < 0.2 {
            8
        } else if (self.quality as f64) < 0.4 {
            7
        } else if (self.quality as f64) < 0.6 {
            6
        } else if (self.quality as f64) < 0.8 {
            5
        } else {
            4
        };
        // `Main.gfxQuality` static mirror for the bg pass's q/q1/q2
        // (`Main.cs:54277-54278`): the `qaStyle` arm above may have just pinned it.
        crate::render::bg::set_live_gfx_quality(self.quality);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// c2786 — the `GfxQuality::default` seeds are the C# static field
    /// initialisers, not the first `apply` products: `Gore.goreTime = 600`
    /// (`Gore.cs:16`), `LegacyLighting.RenderPhases = 4`
    /// (`Graphics/Light/LegacyLighting.cs:112`), `Main.mapTimeMax = 30`
    /// (`Main.cs:884`). Before the first update the map phase and the gore pool
    /// read these values.
    #[test]
    fn c2786_default_seeds_match_the_csharp_statics() {
        let gfx = GfxQuality::default();
        assert_eq!(gfx.gore_time, 600, "Gore.cs:16 `goreTime = 600`");
        assert_eq!(
            gfx.render_phases, 4,
            "LegacyLighting.cs:112 `RenderPhases = 4`"
        );
        assert_eq!(gfx.map_time_max, 30, "Main.cs:884 `mapTimeMax = 30`");
    }

    /// S1-B-6 — the per-update budgets at the qaStyle pins
    /// (`Main.cs:17329-17388`): the dust floor 1000, the liquid pair
    /// (`17 - 10q` / `maxLiquid * 0.25 + maxLiquid * 0.75q`), the render
    /// phases' thresholds and `Gore.goreTime`'s 600 scale.
    #[test]
    fn s1_b_6_the_quality_budgets_follow_the_csharp_formulas() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut gfx = GfxQuality::default();
        // The `qaStyle` overrides (`:17329-17340`).
        app.settings.quality = 1;
        gfx.apply(&mut app);
        assert_eq!(gfx.quality, 1.0);
        assert_eq!(gfx.max_dust_to_draw, 6000, "the full-quality dust cap");
        assert_eq!(app.liquids.cycles(), 7, "`17 - 10 * 1` (`:17353`)");
        assert_eq!(
            app.liquids.cur_max_liquid(),
            app.liquids.max_active(),
            "the full-quality liquid window"
        );
        assert_eq!(gfx.render_phases, 4, "the >= 0.8 phases (`:17360-17379`)");
        assert_eq!(gfx.gore_time, 600);
        assert_eq!(app.gore.gore_time, 600, "J8-1: the pool static follows");
        // `Main.mapTimeMax = 30` (`Main.cs:884`) is the static seed; `apply`
        // does not touch it and the per-second `fpsTimer` block (`:17270-17277`)
        // has not fired yet.
        assert_eq!(gfx.map_time_max, 30, "the Main.cs:884 static seed holds");

        app.settings.quality = 2;
        gfx.apply(&mut app);
        assert_eq!(gfx.quality, 0.5);
        // `6000 * (0.5 * 0.7 + 0.3)` truncates to 3899 in the C#'s f32 math,
        // then `* 0.5` (q < 0.9) truncates again to 1949.
        assert_eq!(gfx.max_dust_to_draw, 1949);
        assert_eq!(app.liquids.cycles(), 12, "`17 - 10 * 0.5`");
        assert_eq!(
            app.liquids.cur_max_liquid(),
            (app.liquids.max_active() as f64 * 0.25
                + app.liquids.max_active() as f64 * 0.75 * 0.5) as usize,
            "the half-quality liquid window"
        );
        assert_eq!(gfx.render_phases, 6, "the 0.4..0.6 phases");
        assert_eq!(gfx.gore_time, 300);
        assert_eq!(app.gore.gore_time, 300);
        // `mapTimeMax` is the per-second block's own product (`:17270-17277`)
        // — the qaStyle arms do not touch it; the adaptive test below pins
        // the formula through `count_frame`.

        app.settings.quality = 3;
        gfx.apply(&mut app);
        assert_eq!(gfx.quality, 0.0);
        // `6000 * 0.3 = 1800`, then `* 0` — floored at 1000 (`:17346-17349`).
        assert_eq!(gfx.max_dust_to_draw, 1000, "the dust floor");
        assert_eq!(app.liquids.cycles(), 17, "`17 - 0`");
        assert_eq!(
            app.liquids.cur_max_liquid(),
            app.liquids.max_active() / 4,
            "the quarter liquid window"
        );
        assert_eq!(gfx.render_phases, 8, "the < 0.2 phases");
        assert_eq!(gfx.gore_time, 0);
        assert_eq!(app.gore.gore_time, 0, "J8-1: q=0 → goreTime 0");
    }

    /// J8-1 — `Main.cs:17350` `Gore.goreTime = (int)(600f * gfxQuality)`
    /// feeds `NewGore` (`Gore.cs:1341-1359`, `:1415-1420`, `:1439`). The
    /// behavioural witness: after `apply`, the pool's static is the new
    /// value, the `goreTime == 0` spawn arm makes the gore NON-sticky, and a
    /// half-quality tick writes `timeLeft = 300` into the sticky chain.
    #[test]
    fn j8_1_the_pool_static_drives_the_spawn_chain() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut gfx = GfxQuality::default();
        app.settings.quality = 3; // q = 0 → goreTime 0
        gfx.apply(&mut app);
        assert_eq!(app.gore.gore_time, 0, ":17350 at q=0");
        let mut rng = tr_core::UnifiedRandom::new(11);
        let n = app.gore.new_gore(
            &mut rng,
            &app.world,
            glam::Vec2::new(16.0, 16.0),
            glam::Vec2::ZERO,
            1,
            1.0,
        );
        assert_ne!(n, tr_core::gore::GORE_SENTINEL);
        assert!(
            !app.gore.slot(n).sticky,
            "the `goreTime == 0` arm (`Gore.cs:1341-1344`) runs"
        );
        app.gore.slot_mut(n).active = false;
        app.settings.quality = 2; // q = 0.5 → goreTime 300
        gfx.apply(&mut app);
        assert_eq!(app.gore.gore_time, 300, ":17350 at q=0.5");
        let mut rng2 = tr_core::UnifiedRandom::new(12);
        let n2 = app.gore.new_gore(
            &mut rng2,
            &app.world,
            glam::Vec2::new(16.0, 16.0),
            glam::Vec2::ZERO,
            1,
            1.0,
        );
        assert!(app.gore.slot(n2).sticky, "the sticky chain (`:1350-1354`)");
        assert_eq!(app.gore.slot(n2).time_left, 300, "`timeLeft = goreTime`");
    }

    /// Ages the wall-clock `fpsTimer` window past one second, then counts the
    /// frame — the unit-test stand-in for the real 1 s `Stopwatch` wait
    /// (`Main.cs:17238`/`:17266`). `count_frame` restarts the window when it
    /// fires, so every `tick` is a distinct second. `frames` is the drawn-frame
    /// count `DoDraw` would have accumulated (`note_drawn_frame`, `:63452`).
    fn tick(gfx: &mut GfxQuality, frames: u32) {
        gfx.note_drawn_frame(frames);
        gfx.window_start = Some(Instant::now() - Duration::from_millis(1001));
        gfx.count_frame(0.0);
    }

    /// c1745 — `Main.updateRate = uCount` (`Main.cs:17263`): the latched
    /// per-second update count, reset to 1 on the rolling update.
    #[test]
    fn c1745_update_rate_latches_the_second_window_update_count() {
        let mut gfx = GfxQuality::default();
        gfx.count_frame(0.0);
        gfx.count_frame(0.0);
        tick(&mut gfx, 60);
        assert_eq!(gfx.update_rate, 2, "two updates counted before the roll");
        tick(&mut gfx, 60);
        assert_eq!(gfx.update_rate, 1, "the roll update starts the new window");
    }

    /// S1-B-6 — the adaptive loop (`Main.cs:17240-17277`): 60 fps climbs
    /// `gfxQuality` by the self-reinforcing rate (clamped at 1), a low fps
    /// drops it by 0.1 and resets the rate.
    #[test]
    fn s1_b_6_the_adaptive_loop_climbs_and_drops() {
        let mut gfx = GfxQuality::default();
        // Sixty 60 fps seconds: the climb arm fires per second (the first one
        // also runs the armed `maxQ` snap, `:17258-17262`).
        for _ in 0..60 {
            tick(&mut gfx, 60);
        }
        assert!(
            (gfx.quality - 1.0).abs() < 1e-6,
            "60 fps saturates the quality ({})",
            gfx.quality
        );
        assert!(!gfx.max_q, "the first active second disarmed `maxQ`");
        // A 10 fps second drops 0.1 and resets the rate (`:17245-17249`).
        gfx.quality = 1.0;
        gfx.rate = 0.1;
        tick(&mut gfx, 10);
        assert!((gfx.quality - 0.9).abs() < 1e-6, "{}", gfx.quality);
        assert_eq!(gfx.rate, 0.01, "the drop resets the rate");
        // The map budget rides the same per-second block (`:17270-17277`):
        // 0 at the saturation, `(1 - q) * 60` after the drop.
        assert_eq!(gfx.map_time_max, 0, "the map refresh lives above 0.8");
        tick(&mut gfx, 10);
        assert!((gfx.quality - 0.8).abs() < 1e-6, "{}", gfx.quality);
        assert_eq!(gfx.map_time_max, (int_ceil((1.0 - gfx.quality) * 60.0)), "the (1 - q) * 60 budget");
    }

    /// a17-bga-01-3 — the window is the C#'s wall-clock `fpsTimer`, not the
    /// frame dt: `ElapsedMilliseconds >= 1000` gates the block (`:17238`) and
    /// `fpsTimer.Restart()` (`:17266`) drops the overshoot instead of carrying
    /// it into the next window.
    #[test]
    fn a17_bga_01_3_the_fps_window_is_wall_clock_and_drops_the_overshoot() {
        let mut gfx = GfxQuality::default();
        // A window that has been open 3.5 s fires once and restarts at `now`:
        // the 2.5 s overshoot is discarded, not banked.
        gfx.window_start = Some(Instant::now() - Duration::from_millis(3500));
        gfx.note_drawn_frame(60);
        gfx.count_frame(0.0);
        let restarted = gfx.window_start.expect("the window restarted");
        assert!(
            restarted.elapsed() < Duration::from_millis(100),
            "Restart() drops the 2.5 s overshoot"
        );
        assert_eq!(gfx.fps_count, 0, "the block consumed the count (`:17265`)");
        // dt no longer opens the window: 0.9 s of accumulated dt under a fresh
        // window counts frames but runs no arm (the old `fps_timer` bug).
        let quality = gfx.quality;
        gfx.note_drawn_frame(60);
        gfx.count_frame(0.9);
        assert_eq!(gfx.fps_count, 60, "the count accumulates");
        assert!((gfx.quality - quality).abs() < 1e-6, "a 0.9 dt second does not fire");
    }

    /// a17-bga-01-4 — the `maxQ` arm (`Main.cs:17258-17262`): armed by default
    /// (`:1034`), it snaps `gfxQuality` to 1 on the first ACTIVE second and
    /// disarms; the hidden-UI (`:47412`/`:64158`) and focus-loss (`:63455`)
    /// frames re-arm it, and the snap waits while `!IsActive`.
    #[test]
    fn a17_bga_01_4_max_q_snaps_once_and_rearms() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut gfx = GfxQuality::default();
        // Armed + active: a low-fps second still lands on 1.0.
        gfx.quality = 0.3;
        gfx.active = true;
        tick(&mut gfx, 10);
        assert_eq!(gfx.quality, 1.0, ":17260 the first-second snap");
        assert!(!gfx.max_q, "the arm is one-shot");
        // Disarmed: the next second adapts normally.
        tick(&mut gfx, 10);
        assert!((gfx.quality - 0.9).abs() < 1e-6, "{}", gfx.quality);
        // Focus loss re-arms (`:63455`) and flips the `IsActive` mirror.
        app.window_focused = false;
        gfx.apply(&mut app);
        assert!(gfx.max_q, "`if (!IsActive) maxQ = true`");
        assert!(!gfx.active);
        // `maxQ && IsActive` (`:17258`): the snap waits while unfocused.
        tick(&mut gfx, 10);
        assert!(gfx.max_q, "still armed while unfocused");
        assert!((gfx.quality - 0.8).abs() < 1e-6, "the drop arm still runs");
        // Hidden UI re-arms too (`:47412`/`:64158`).
        gfx.max_q = false;
        app.window_focused = true;
        app.hide_ui = true;
        gfx.apply(&mut app);
        assert!(gfx.max_q, "`if (hideUI) maxQ = true`");
        assert!(gfx.active);
        // Focus regained: the next second snaps and disarms.
        app.hide_ui = false;
        tick(&mut gfx, 10);
        assert_eq!(gfx.quality, 1.0, "the regain snaps on the next second");
        assert!(!gfx.max_q);
    }

    /// c2787 — `Main.cs:63452-63456`: `if (!IsActive) maxQ = true` runs on
    /// every drawn frame (menus and focus pauses included) and
    /// `Main.cs:17258-17262` snaps `gfxQuality` to 1 on the next active
    /// second. [`GfxQuality::set_active`] is that per-frame seam without the
    /// budget side effects; the live wiring already calls it outside the
    /// in-world branch through `apply` in `app/frame.rs`'s non-capture
    /// `!in_world_branch` block (and inside `app/frame/world.rs`'s
    /// `gfx_quality_apply` in-world).
    #[test]
    fn set_active_rearms_max_q_every_frame_without_the_budget_pass() {
        let mut gfx = GfxQuality::default();
        // The first active second consumes the initial arm (`:1034`).
        tick(&mut gfx, 60);
        assert_eq!(gfx.quality, 1.0);
        assert!(!gfx.max_q);
        // Focus loss re-arms and mirrors `IsActive = false`.
        gfx.set_active(false, false);
        assert!(gfx.max_q);
        assert!(!gfx.active);
        // While unfocused the snap waits (`maxQ && IsActive`, `:17258`) and
        // the adaptive drop still runs.
        gfx.quality = 0.5;
        tick(&mut gfx, 10);
        assert!(gfx.max_q);
        assert!((gfx.quality - 0.4).abs() < 1e-6, "{}", gfx.quality);
        // Regained focus: the next second snaps back to 1 and disarms.
        gfx.set_active(true, false);
        assert!(gfx.max_q);
        tick(&mut gfx, 10);
        assert_eq!(gfx.quality, 1.0);
        assert!(!gfx.max_q);
        // Hidden UI (`:47412`/`:64158`) re-arms while still active.
        gfx.set_active(true, true);
        assert!(gfx.max_q);
        assert!(gfx.active);
    }

/// `as i32` truncation the C# casts the budget with.
fn int_ceil(v: f32) -> i32 {
    v as i32
    }

    /// S1-B-6 — the snow budget formula (`Main.cs:13326`): the witness of
    /// the arithmetic the snowfall's spawn gate now applies verbatim
    /// (`crate::snow::snowing`, W4-d130 — the retired rain-rig cap), now pinned
    /// through `Main.snowing()`'s break
    /// (`main_dust.rs::w4_g11_snowing_breaks_on_the_frozen_snow_dust_budget`): the
    /// arithmetic witness stays as the formula's unit pin.
    #[test]
    fn s1_b_6_the_snow_cap_scales_with_quality() {
        let cap = |num2: f32, q: f32| (num2 * (q / 2.0 + 0.5) + num2 * 0.1) as usize;
        let full = cap(600.0, 1.0);
        let half = cap(600.0, 0.5);
        let zero = cap(600.0, 0.0);
        assert_eq!(full, 600 + 60, "`600 * 1.0 + 60` at q=1");
        assert_eq!(half, 510, "`600 * 0.75 + 60` at q=0.5");
        assert_eq!(zero, 360, "`600 * 0.5 + 60` at q=0");
        assert!(half < full && zero < half, "low quality flakes fewer");
    }

    /// W4-g47 — `Main.cs:17380-17388`: quickSettle overrides the quality
    /// liquid budgets — the full window and a single cycle — so the
    /// settle drain walks the whole list every update. Written, NOT run
    /// (code-only mode).
    #[test]
    fn quick_settle_overrides_the_quality_liquid_budgets() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut gfx = GfxQuality::default();
        app.settings.quality = 3; // q=0 — the quarter window, 17 cycles
        app.liquids.set_quick_settle(true);
        gfx.apply(&mut app);
        assert_eq!(
            app.liquids.cur_max_liquid(),
            app.liquids.max_active(),
            ":17382 restores the full window"
        );
        assert_eq!(app.liquids.cycles(), 1, ":17387 forces the single cycle");
        // The flag down: the quality budgets hold again.
        app.liquids.set_quick_settle(false);
        gfx.apply(&mut app);
        assert_eq!(app.liquids.cycles(), 17);
        assert_eq!(
            app.liquids.cur_max_liquid(),
            app.liquids.max_active() / 4
        );
    }

    /// W4-g47 — `Main.cs:17355-17358`/`:17383-17386`: the
    /// `Setting_UseReducedMaxLiquids` caps — `2500 + 2500 * gfxQuality` on
    /// the quality budget, a flat 5000 on the quickSettle override. The
    /// settings copy is the master (the apply re-seeds the sim field).
    /// Written, NOT run (code-only mode).
    #[test]
    fn reduced_max_liquids_caps_the_quality_and_quick_settle_budgets() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut gfx = GfxQuality::default();
        app.settings.reduced_max_liquids = true;
        // q=1: the quality arm caps at 2500 + 2500 * 1 = 5000 (`:17357`).
        app.settings.quality = 1;
        gfx.apply(&mut app);
        assert_eq!(app.liquids.cur_max_liquid(), 5000, ":17357 the q=1 cap");
        // q=0: 2500 + 0 = 2500 — NOT the stock quarter window (6250).
        app.settings.quality = 3;
        gfx.apply(&mut app);
        assert_eq!(app.liquids.cur_max_liquid(), 2500, ":17357 the q=0 cap");
        // quickSettle: the flat 5000 override (`:17385`), single cycle.
        app.liquids.set_quick_settle(true);
        gfx.apply(&mut app);
        assert_eq!(app.liquids.cur_max_liquid(), 5000, ":17385 the flat cap");
        assert_eq!(app.liquids.cycles(), 1);
        // The apply re-seeded the sim field from the settings master.
        assert!(app.liquids.reduced_max_liquids(), "the flag rides the sim");
        // Flag off with quickSettle cleared: the stock q=0 formulas hold
        // (the re-seed clears the sim field).
        app.liquids.set_quick_settle(false);
        app.settings.reduced_max_liquids = false;
        gfx.apply(&mut app);
        assert_eq!(app.liquids.cycles(), 17, "`17 - 10 * 0` (`:17353`)");
        assert_eq!(
            app.liquids.cur_max_liquid(),
            app.liquids.max_active() / 4,
            "the stock quarter window, not the quickSettle override"
        );
        assert!(!app.liquids.reduced_max_liquids());
    }

    /// c25092 — `fpsCount++` is `DoDraw`'s (`Main.cs:63452`), not the update's:
    /// the per-second block reads the drawn-frame count, so an update alone
    /// never feeds the window and `note_drawn_frame` accumulates between rolls.
    #[test]
    fn c25092_fps_samples_count_drawn_frames_not_updates() {
        let mut gfx = GfxQuality::default();
        gfx.window_start = Some(Instant::now() - Duration::from_millis(1001));
        gfx.count_frame(0.0);
        assert_eq!(gfx.fps_count, 0, "the update-side block adds no frames");
        gfx.note_drawn_frame(1);
        gfx.note_drawn_frame(1);
        assert_eq!(gfx.fps_count, 2, "DoDraw's fpsCount++ accumulates");
    }

    /// c25099 — `Main.cs:17351`/`:17380`: `WorldGen.isGeneratingOrLoadingWorld`
    /// gates the liquid budget pair and the quickSettle override. The port's
    /// stand-ins are the generation job / `FrontScreen::WorldLoad` screen.
    #[test]
    fn c25099_generating_or_loading_skips_the_liquid_budget_writes() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut gfx = GfxQuality::default();
        app.settings.quality = 3; // q=0 → the stock writes would be 17 cycles / quarter window
        app.liquids.set_quick_settle(true);
        let cycles = app.liquids.cycles();
        let cur_max = app.liquids.cur_max_liquid();
        app.front = Some(crate::app::flow::FrontScreen::WorldLoad(Box::new(
            crate::ui::world_load::WorldLoadState::new(),
        )));
        gfx.apply(&mut app);
        assert_eq!(app.liquids.cycles(), cycles, "cycles untouched while loading");
        assert_eq!(
            app.liquids.cur_max_liquid(),
            cur_max,
            "curMaxLiquid untouched while loading"
        );
        // Leaving the loading screen restores the writes (quickSettle override).
        app.front = None;
        gfx.apply(&mut app);
        assert_eq!(app.liquids.cycles(), 1, "quickSettle arms after loading");
        assert_eq!(app.liquids.cur_max_liquid(), app.liquids.max_active());
    }
}
