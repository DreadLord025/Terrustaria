//! Global wind (`Main.windSpeedCurrent`, `Main.windSpeedTarget`, `Main.windCounter`)
//! and the per-tile sway phase (`TileDrawing.GetWindCycle`).
//!
//! Source:
//! * `Main.UpdateWeather` — `decompiled/Terraria/Main.cs:60371-60676`.
//! * `Main.ResetWindCounter` — `Main.cs:60332-60339`.
//! * `Main.PostContentLoadInitialize` — `Main.cs:11167-11183`.
//! * `TileDrawing.Update` — `GameContent/Drawing/TileDrawing.cs:371-390`.
//! * `TileDrawing.GetWindCycle` — `TileDrawing.cs:7827-7852`.
//!
//! Deliberate simplifications:
//! * The original draws randomness from `Main.rand` (`UnifiedRandom`) for the
//!   target walk and from an independent `FastRandom.CreateWithRandomSeed()`
//!   in `ResetWindCounter`. The shared xorshift64 core
//!   (`crate::rng::Xorshift64`) replaces `Main.rand`, and a second, separately
//!   seeded `Xorshift64` stands in for the per-reset `FastRandom`: the walk
//!   stream advances only at the C# `Main.rand` sites, and a seed still fully
//!   determines the history.
//! * This module is the single-player/server branch. The creative-power freeze
//!   is [`Wind::frozen`], an early-out AFTER the drift — only the target walk
//!   skips (`Main.cs:60494`); the Lantern Night early-out has its own
//!   [`Wind::lanterns_up`] gate (`Main.cs:60496-60499`). The C# client sync /
//!   menu pause returns AFTER the drift (`Main.cs:60490-60493`) and is *not*
//!   folded here: no client path exists in the port, so wiring one needs its
//!   own early return between the drift and the target walk.
//! * [`Wind::update_rain`] takes the real 0..1 `Main.maxRaining` intensity
//!   (`Main.cs:60472`); the world tick feeds it per dayRate iteration.
//! * `world_surface` defaults to +infinity, which is treated as "not
//!   configured yet": the altitude gate in `GetWindCycle` is skipped until the
//!   caller supplies `Main.worldSurface`.
//! * The sway counters are `f64` like the C# `TileDrawing` fields and are
//!   accumulated without any wrap, matching `TileDrawing.Update`
//!   (`TileDrawing.cs:377-380`).
//!
//! There is no `windSpeedSet` in the 1.4.5.8 decompile; the second persistent
//! counter used by the walk is `Main.extremeWindCounter` (`Main.cs:1368`,
//! `60533-60572`), ported here as `extreme_counter`.

/// `6.2831854820251465` — the float-widened 2π literal used by `GetWindCycle`
/// (`TileDrawing.cs:7834`), not `f64::TAU`.
const WIND_TAU: f64 = 6.283_185_482_025_146_5;

/// `TileDrawing._grassWindCounter` / `_treeWindCounter` live in `double`; these
/// are their sway periods (`TileDrawing.cs:377-378`).
const GRASS_PERIOD: f64 = 180.0;
const TREE_PERIOD: f64 = 240.0;

/// `Main.WindSpeedCurrent` / `Main.WindSpeedTarget` / `Main.windCounter` /
/// `Main.extremeWindCounter` plus the state `GetWindCycle` needs from the world.
use crate::rng::Xorshift64;
use crate::world::World;

#[derive(Clone, Debug)]
pub struct Wind {
    /// `Main.windSpeedCurrent` (also `Main.WindForVisuals`, `Main.cs:3033`).
    pub speed_current: f32,
    /// `Main.windSpeedTarget`.
    pub speed_target: f32,
    /// `Main.windCounter`: ticks until the next target random walk. Public
    /// so the world-tick tests (tr-app) can arm it — a fresh walk only fires
    /// after the seeded 900..2701 window otherwise.
    pub counter: i32,
    /// `Main.extremeWindCounter`: ticks until the next target re-roll.
    extreme_counter: i32,
    /// The shared xorshift64 core (splitmix64 seeding, so seed 0 is valid).
    /// `UnifiedRandom.Next(min, max)` was `min` inclusive, `max` exclusive and
    /// the modulo took the HIGH 32 bits — xorshift64's low bits are weak when
    /// the stream is sampled every few calls (the wind walk), which skewed the
    /// extreme-wind tier rolls toward the calm branch (see
    /// [`Xorshift64::next_u32`]'s doc).
    rng: Xorshift64,
    /// Stand-in for the fresh `FastRandom.CreateWithRandomSeed()` that
    /// `Main.ResetWindCounter` (`Main.cs:60334`) mints per call: its draws never
    /// advance the [`Self::rng`] walk stream.
    reset_rng: Xorshift64,
    /// `Main.worldSurface`, in tile rows. `+inf` disables the altitude gate.
    pub world_surface: f64,
    /// `Main.remixWorld`: flips the altitude gate.
    pub remix_world: bool,
    /// `Main.SettingsEnabled_TilesSwayInWind` (`TileDrawing.cs:7829`).
    pub sway_enabled: bool,
    /// Player with `statLifeMax >= 120` exists (`flag`, `Main.cs:60503-60511`).
    /// While false the walk caps `|speed_target|` at 0.35.
    pub any_player_120_life: bool,
    /// Creative wind freeze: skip the target walk, but keep the drift above it
    /// (`Main.cs:60494`). This is *not* the C# client/menu early-out
    /// (`Main.cs:60490-60493`), which also returns after the drift — the port
    /// has no client path, so wiring one needs its own return between the drift
    /// and the target walk.
    pub frozen: bool,
    /// `LanternNight.LanternsUp` (`Main.cs:60496-60499`): the lantern-night
    /// early-out — its own return AFTER the creative-freeze gate, so the
    /// drift still eases but the target walk (and the ±0.8 clamp behind it)
    /// skips. Written per world tick from `WorldEvents` (W4-d130).
    pub lanterns_up: bool,
    /// `Main._shouldUseWindyDayMusic` (`Main.cs:2361`, `Main.IsItAHappyWindyDay`):
    /// the sticky windy-day flag. The ambience gates for the Airship, Slime
    /// Balloons and the Lost Kite read it (`AmbienceServer.cs:62-66`).
    pub happy_windy_day: bool,
    /// `Main._shouldUseStormMusic` (`Main.cs:2363`, `Main.IsItStorming`): the
    /// sticky storm flag; the Lost Kite's speed and frame rate read it
    /// (`AmbientSky.cs:259-271`).
    pub storming: bool,
    /// `TileDrawing._windGrid` (`TileDrawing.cs:114`, S1-G-8): the player-
    /// moved gust grid the push family reads. The `Update` chain rides the
    /// frame's sway-counter pass (`TileDrawing.cs:382-383`).
    pub wind_grid: WindGrid,
}

impl Wind {
    /// Deterministic start: `PostContentLoadInitialize` picks
    /// `windSpeedCurrent` in `[-0.8, 0.8]` and copies it to the target
    /// (`Main.cs:11177-11178`); world setup then runs
    /// `ResetWindCounter(resetExtreme: true)` (`WorldGen.cs:6897`,
    /// `Main.cs:60332-60340`).
    pub fn new(seed: u32) -> Self {
        let mut rng = Xorshift64::from_seed(seed);
        let speed_current = rng.range(-800, 801) as f32 * 0.001;
        // `ResetWindCounter`'s fresh `FastRandom` draws from its own stream.
        let mut reset_rng = Xorshift64::from_seed(seed ^ 0x9E37_79B9);
        let counter = reset_rng.range(900, 2701);
        let extreme_counter = reset_rng.range(10, 31);
        Self {
            speed_current,
            speed_target: speed_current,
            counter,
            extreme_counter,
            rng,
            reset_rng,
            world_surface: f64::INFINITY,
            remix_world: false,
            sway_enabled: true,
            any_player_120_life: true,
            frozen: false,
            lanterns_up: false,
            happy_windy_day: false,
            storming: false,
            wind_grid: WindGrid::new(),
        }
    }

    /// `Main.UpdateWindyDayState` (`Main.cs:13257-13295`): the sticky
    /// windy-day / storm music flags. `cloud_alpha` is `Main.cloudAlpha`,
    /// `time` is `Main.time`, `day_time` is `Main.dayTime`. Inside the
    /// hysteresis bands both flags *hold* their previous value. The remixWorld
    /// override (`:13286-13289`) is wired: a remix world clears the STORM flag
    /// instead of the windy-day flag when the sky is not fully clear (W4-g68
    /// final-phase missing-arm port; `remix_world` rides the seed flag,
    /// `app/mod.rs:3407`).
    pub fn update_windy_day_state(&mut self, cloud_alpha: f32, time: f64, day_time: bool) {
        // `Main._minWind = 0.34f; _maxWind = 0.4f; _minRain = 0.4f;
        // _maxRain = 0.5f;` (`Main.cs:2375-2381`).
        const MIN_WIND: f32 = 0.34;
        const MAX_WIND: f32 = 0.4;
        const MIN_RAIN: f32 = 0.4;
        const MAX_RAIN: f32 = 0.5;
        if cloud_alpha == 0.0 {
            self.storming = false;
            if time < 10800.0 || time > 43200.0 || !day_time {
                self.happy_windy_day = false;
                return;
            }
            if self.speed_target.abs() < MIN_WIND {
                self.happy_windy_day = false;
            }
            if self.speed_target.abs() >= MAX_WIND {
                self.happy_windy_day = true;
            }
        } else {
            if cloud_alpha < MIN_RAIN || self.speed_target.abs() < MIN_WIND {
                self.storming = false;
            } else if cloud_alpha >= MAX_RAIN && self.speed_target.abs() >= MAX_WIND {
                self.storming = true;
            }
            // The remix branch (`:13286-13289`): a remix world clears the
            // STORM flag and leaves the windy-day flag alone; non-remix
            // worlds clear the windy-day flag whenever the sky is not fully
            // clear (`:13290-13293`).
            if self.remix_world {
                self.storming = false;
            } else {
                self.happy_windy_day = false;
            }
        }
    }

    /// `NPC.TooWindyForButterflies` (`NPC.cs:6916`): a pure threshold on the
    /// wind *target*.
    pub fn too_windy_for_butterflies(&self) -> bool {
        self.speed_target.abs() >= 0.4
    }

    /// `Main.WindyEnoughForKiteDrops` (`Main.cs:3119`):
    /// `|windSpeedTarget| >= _maxWind` (`_maxWind = 0.4f`, `Main.cs:2377`).
    /// The kite-drop loot condition (`loot.rs`'s
    /// `Cond::WindyEnoughForKiteDrops`, the Wyvern/Harpy/Sand-Elemental
    /// kite rows) reads it. Same 0.4 threshold as the butterfly gate, but a
    /// distinct C# property — kept separate so a future `_maxWind` change
    /// moves only this one.
    pub fn windy_enough_for_kite_drops(&self) -> bool {
        self.speed_target.abs() >= 0.4
    }

    /// One 60 Hz `UpdateWeather` tick with the real `Main.maxRaining` value.
    /// The world tick (`world_sim::weather::update_world_tick`) calls this
    /// `Main.dayRate` times per step — `Main.cs:17503-17505`.
    ///
    /// `Main.cs:60470-60489`:
    /// ```text
    /// step    = 0.0003 + |target*(1 + 5/9*rain) - current| * 0.0015
    /// current = move_towards(current, target*(1 + 5/9*rain), step)
    /// ```
    /// followed by the `windCounter` target walk (`Main.cs:60490-60591`).
    pub fn update_rain(&mut self, max_raining: f32) {
        // `float num6 = 0.8f; float num7 = 0.0003f;`
        const MAX_TARGET: f32 = 0.8;
        let mut step = 0.0003_f32;
        // `float num8 = Main.windSpeedTarget * (1f + 5f / 9f * Main.maxRaining);`
        let effective_target = self.speed_target * (1.0 + 5.0 / 9.0 * max_raining);
        // `num7 += Math.Abs(num8 - Main.windSpeedCurrent) * 0.0015f;`
        step += (effective_target - self.speed_current).abs() * 0.0015;

        if self.speed_current < effective_target {
            self.speed_current += step;
            if self.speed_current > effective_target {
                self.speed_current = effective_target;
            }
        } else if self.speed_current > effective_target {
            self.speed_current -= step;
            if self.speed_current < effective_target {
                self.speed_current = effective_target;
            }
        }

        // `if (!CreativePowerManager.Instance.GetPower<...>().Enabled) { ... }`
        // (`Main.cs:60494`): the creative freeze skips the target walk
        // but not the drift above. The C# client/menu early-out
        // (`Main.cs:60490-60493`) returns AFTER the drift and is NOT folded
        // here — no client path exists in the port (see `Wind::frozen`).
        if self.frozen {
            return;
        }
        // `if (LanternNight.LanternsUp) return;` (`Main.cs:60496-60499`): the
        // lantern night's OWN early-out inside the creative gate — the drift
        // above ran, the target walk below (and its ±0.8 clamp) skips.
        if self.lanterns_up {
            return;
        }

        // `Main.windCounter--; if (Main.windCounter <= 0) { ... }`
        self.counter -= 1;
        if self.counter <= 0 {
            // `bool flag` — some active player has `statLifeMax >= 120`.
            let strong_wind = self.any_player_120_life;
            // `float num9 = (windSpeedTarget < 0) ? -1 : 1` (sign before the walk).
            let direction = if self.speed_target < 0.0 { -1.0 } else { 1.0 };

            // `Main.rand.Next(4)`, else `Next(2)`, else the ±100 branch.
            self.speed_target += if self.rng.range(0, 4) == 0 {
                self.rng.range(-25, 26) as f32 * 0.001
            } else if self.rng.range(0, 2) == 0 {
                self.rng.range(-50, 51) as f32 * 0.001
            } else {
                self.rng.range(-100, 101) as f32 * 0.001
            };
            if !strong_wind && self.speed_target.abs() > 0.35 {
                self.speed_target = 0.35 * self.speed_target.signum();
            }

            // `Main.extremeWindCounter--; if (<= 0) { ResetWindCounter(true); ... }`
            self.extreme_counter -= 1;
            if self.extreme_counter <= 0 {
                self.reset_wind_counter(true);
                if self.rng.range(0, 30) < 13 {
                    if self.rng.range(0, 2) == 0 {
                        self.speed_target = 0.0;
                        // Direct override after ResetWindCounter.
                        self.counter = self.rng.range(7200, 28801);
                    } else {
                        self.speed_target = self.rng.range(-200, 201) as f32 * 0.001;
                    }
                } else if self.rng.range(0, 20) < 13 {
                    self.speed_target = self.rng.range(-400, 401) as f32 * 0.001;
                } else {
                    self.speed_target = self.rng.range(-850, 851) as f32 * 0.001;
                }
                if !strong_wind && self.speed_target.abs() > 0.35 {
                    self.speed_target = 0.35 * self.speed_target.signum();
                }
                // `if ((double)Math.Abs(windSpeedTarget) > 0.3)` (`:60561-60570`):
                // the C# widens the f32 target to double before comparing, so the
                // literals are the doubles 0.3 / 0.5 / 0.7. An f32-to-f32 compare
                // would use their f32 neighbours instead — `0.3f32` widens to
                // 0.30000001192092896 (> 0.3), and `0.7f32` is 0.699999988079071,
                // so the extreme arms (and their RNG draws) would be skipped at
                // exactly 0.3f32 / 0.7f32.
                let abs_target = f64::from(self.speed_target.abs());
                if abs_target > 0.3 {
                    self.extreme_counter += self.rng.range(5, 11);
                }
                if abs_target > 0.5 {
                    self.extreme_counter += self.rng.range(10, 21);
                }
                if abs_target > 0.7 {
                    self.extreme_counter += self.rng.range(15, 31);
                }
            } else {
                self.reset_wind_counter(false);
            }

            // `if (rand.Next(3) != 0 && direction flipped) target *= -1f;`
            if self.rng.range(0, 3) != 0
                && ((direction < 0.0 && self.speed_target > 0.0)
                    || (direction > 0.0 && self.speed_target < 0.0))
            {
                self.speed_target *= -1.0;
            }
        }

        // `if (target > 0.8) target = 0.8; if (target < -0.8) target = -0.8;`
        if self.speed_target > MAX_TARGET {
            self.speed_target = MAX_TARGET;
        }
        if self.speed_target < -MAX_TARGET {
            self.speed_target = -MAX_TARGET;
        }
    }

    /// `Main.ResetWindCounter`: `windCounter = rand(900, 2701)` and optionally
    /// `extremeWindCounter = rand(10, 31)` (`Main.cs:60332-60340`). The C#
    /// draws from a fresh `FastRandom.CreateWithRandomSeed()` (no `Main.rand`
    /// draw), so the port draws from its own [`Self::reset_rng`] stream and
    /// leaves the walk stream [`Self::rng`] untouched.
    fn reset_wind_counter(&mut self, reset_extreme: bool) {
        self.counter = self.reset_rng.range(900, 2701);
        if reset_extreme {
            self.extreme_counter = self.reset_rng.range(10, 31);
        }
    }

    /// `TileDrawing.GetWindCycle` (`TileDrawing.cs:7827-7853`).
    ///
    /// `counter` is `_grassWindCounter` for tiles and `_treeWindCounter` for
    /// canopies (advance with [`advance_counter`] / [`advance_tree_counter`]).
    /// Returns 0 outside the surface band or when sway is disabled.
    ///
    /// The raw result is `(0.5*cos(...) + wind) * lerp`, so at
    /// `|wind| = 0.8` it can reach ±1.3. That is the C# range; only
    /// `speed_target` is clamped to ±0.8.
    pub fn cycle(&self, x: i32, y: i32, counter: f64) -> f32 {
        // `if (!Main.SettingsEnabled_TilesSwayInWind) return 0f;`
        if !self.sway_enabled {
            return 0.0;
        }

        // The original computes the cosine first, then applies the altitude gate.
        let offset = x as f32 * 0.5 + (y / 100) as f32 * 0.5;
        let mut num = (counter * WIND_TAU + offset as f64).cos() as f32 * 0.5;

        if self.remix_world {
            // `if (!(y > Main.worldSurface)) return 0f;`
            if self.world_surface.is_finite() && !((y as f64) > self.world_surface) {
                return 0.0;
            }
        } else {
            // `if (!(y < Main.worldSurface)) return 0f;`
            if self.world_surface.is_finite() && !((y as f64) < self.world_surface) {
                return 0.0;
            }
        }

        // `num += Main.WindForVisuals;`
        num += self.speed_current;

        // `return num * Utils.GetLerpValue(0.08f, 0.18f, |wind|, clamped: true);`
        num * get_lerp_value(0.08, 0.18, self.speed_current.abs(), true)
    }

    /// `Main.windCounter` (ticks until the next random walk).
    pub fn wind_counter(&self) -> i32 {
        self.counter
    }

    /// `Main.extremeWindCounter` (ticks until the next full re-roll).
    pub fn extreme_wind_counter(&self) -> i32 {
        self.extreme_counter
    }

    /// `WorldGen.DoesWindBlowAtThisHeight` (`WorldGen.cs:88444-88452`).
    pub fn blows_at_height(&self, y: i32) -> bool {
        let mut blows = (y as f64) < self.world_surface;
        if self.remix_world {
            blows = !blows;
        }
        blows
    }

    /// `WorldGen.InAPlaceWithWind` (`WorldGen.cs:88454-88479`): the region is
    /// at a wind-blown height and none of its cells holds liquid or a
    /// wind-blocking wall. The C# wraps each cell read in `InWorld(x+i, y+j)`
    /// (`:88464`, fluff 0 — `WorldGen.cs:9640-9647`): an OUT-OF-BOUNDS cell is
    /// SKIPPED, not a refusal — only a null tile inside the world refuses
    /// (`:88467-88470`). The port's `World::tile` returns `None` exactly for
    /// out-of-bounds cells (the dense grid has no interior nulls), so the
    /// `None` arm continues the scan (W4-g68 final-phase missing-arm port:
    /// the old `return false` refused every probe that touched the world
    /// edge — the sunflower's 2x5 window at the map border, the player's
    /// `wind_here` at the edge).
    /// wind-blocking wall. W4-d16 residual 7: the C# `InWorld` guard
    /// (`:88464`) SKIPS out-of-world cells — only an in-world null tile
    /// refuses (`:88467-88474`, never occurs with the `Main.tile`
    /// allocation); the port's `World::tile` answers `None` out of bounds,
    /// so `None` continues (the old refuse-on-`None` folded every
    /// edge-of-map region calm; the kite pool's own copy carries the same
    /// fix, `projectile_ai_kites.rs`).
    pub fn in_a_place_with_wind(&self, world: &World, x: i32, y: i32, w: i32, h: i32) -> bool {
        if !self.blows_at_height(y) {
            return false;
        }
        for i in 0..w {
            for j in 0..h {
                // `:88464` — out-of-world cells are SKIPPED, not a refusal.
                let Some(tile) = world.tile(x + i, y + j) else {
                    // `InWorld` false (`:88464`): the cell is outside the
                    // world — the C# skips it, the scan continues.
                    continue;
                };
                if tile.liquid > 0
                    || (tile.wall > 0 && !wall_allows_wind(tile.wall))
                {
                    return false;
                }
            }
        }
        true
    }
}

/// `TileDrawing.Update`, grass/plant counter (`TileDrawing.cs:378`):
/// `counter += 1/180 + 1/180 * num * 4`, where
/// `num = Utils.GetLerpValue(0.08, 1.2, |Main.WindForVisuals|, clamped)`.
/// The counter is an unwrapped `f64` like `TileDrawing._grassWindCounter`.
pub fn advance_counter(counter: &mut f64, wind_speed: f32) {
    let num = f64::from(visual_wind_amount(wind_speed));
    *counter += 1.0 / GRASS_PERIOD + 1.0 / GRASS_PERIOD * num * 4.0;
}

/// `TileDrawing.Update`, tree-canopy counter (`TileDrawing.cs:377`):
/// `counter += 1/240 + 1/240 * num * 2`, same `num` as [`advance_counter`].
/// The counter is an unwrapped `f64` like `TileDrawing._treeWindCounter`.
pub fn advance_tree_counter(counter: &mut f64, wind_speed: f32) {
    let num = f64::from(visual_wind_amount(wind_speed));
    *counter += 1.0 / TREE_PERIOD + 1.0 / TREE_PERIOD * num * 2.0;
}

/// `Utils.GetLerpValue(0.08f, 1.2f, |Main.WindForVisuals|, clamped: true)`.
///
/// This is the `num` in `TileDrawing.Update` (`TileDrawing.cs:375-376`), not the
/// raw wind speed: it is 0 below 0.08, rises linearly and saturates at 1 above
/// 1.2. Full storms (`speed_current ≈ 1.24`) therefore use the same counter
/// rate as `|wind| = 1.2`.
#[inline]
pub fn visual_wind_amount(wind_speed: f32) -> f32 {
    get_lerp_value(0.08, 1.2, wind_speed.abs(), true)
}

/// `Utils.GetLerpValue` (`Utils.cs:315-343`), both branches of the clamped form.
#[inline]
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

/// One `WindGrid.WindCoord` (`WindGrid.cs:8-15`): the tick the cell was last
/// disturbed and the movement direction that disturbed it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindCoord {
    time: i32,
    direction_x: i32,
    direction_y: i32,
}

/// One `GetWindTime` result (`WindGrid.cs:41-54`): the ticks left in the
/// push window and the recorded direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindTime {
    pub time_left: i32,
    pub direction_x: i32,
    pub direction_y: i32,
}

/// `Terraria.GameContent.Drawing.WindGrid` (`WindGrid.cs:6-102`, S1-G-8):
/// the player-moved gust grid. Players walking through tiles stamp
/// `(tick, direction)` cells; the draw passes sample them through
/// `GetWindTime` and convert the decay into the sway push. The lookup wraps
/// the grid modulo its size (`:43`), so a cell read always lands — the grid
/// only has to cover the screen for the stamps to be coherent
/// (`TileDrawing.cs:7926-7930`'s `SetSize(lastTileX - firstTileX, ...)`).
#[derive(Clone, Debug)]
pub struct WindGrid {
    grid: Vec<WindCoord>,
    /// The allocated backing dims (`_grid.GetLength(0/1)`, `WindGrid.cs:58`).
    alloc_width: usize,
    alloc_height: usize,
    width: usize,
    height: usize,
    game_time: i32,
}

impl Default for WindGrid {
    fn default() -> Self {
        Self::new()
    }
}

impl WindGrid {
    /// `WindGrid.cs:17-23`: the 1×1 starting grid.
    pub fn new() -> Self {
        Self {
            grid: vec![WindCoord::default(); 1],
            alloc_width: 1,
            alloc_height: 1,
            width: 1,
            height: 1,
            game_time: 0,
        }
    }

    /// `WindGrid.SetSize` (`WindGrid.cs:25-30`): the dimensions only grow;
    /// `ResizeGrid` (`:56-62`) reallocates — zeroing every stamped cell —
    /// when either dimension outgrew the backing array.
    pub fn set_size(&mut self, target_width: i32, target_height: i32) {
        self.width = self.width.max(target_width.max(1) as usize);
        self.height = self.height.max(target_height.max(1) as usize);
        if self.width > self.alloc_width || self.height > self.alloc_height {
            self.alloc_width = self.width;
            self.alloc_height = self.height;
            self.grid = vec![WindCoord::default(); self.width * self.height];
        }
    }

    /// `WindGrid.Update` (`WindGrid.cs:32-39`): the clock ticks every
    /// `TileDrawing.Update`; `ScanPlayers` rides the caller (it needs the
    /// world, the player and the camera — see [`Wind::scan_player`]).
    pub fn update(&mut self) {
        self.game_time += 1;
    }

    /// `WindGrid.GetWindTime` (`WindGrid.cs:41-54`): the modulo lookup, and
    /// the window is expired when `coord.Time + threshold < gameTime` —
    /// otherwise the ticks since the stamp are the time left.
    pub fn get_wind_time(&self, tile_x: i32, tile_y: i32, time_threshold: i32) -> WindTime {
        let coord = self.grid
            [(tile_x.rem_euclid(self.width as i32) * self.height as i32
                + tile_y.rem_euclid(self.height as i32)) as usize];
        let time_left = if coord.time + time_threshold < self.game_time {
            0
        } else {
            self.game_time - coord.time
        };
        WindTime {
            time_left,
            direction_x: coord.direction_x,
            direction_y: coord.direction_y,
        }
    }

    /// The grid clock (`_gameTime`, `WindGrid.cs:36`): every `Update` ticks
    /// it, so a stamp's push window decays even while the player stands
    /// still. The G6 world-range key mixes it in when vine strips are on
    /// screen (S1-G-1) — the push decay changes pixels without any other
    /// key input moving.
    pub fn key(&self) -> u32 {
        self.game_time as u32
    }

    /// `WindGrid.SetWindTime` (`WindGrid.cs:64-71`).
    pub fn set_wind_time(&mut self, tile_x: i32, tile_y: i32, direction_x: i32, direction_y: i32) {
        let idx = (tile_x.rem_euclid(self.width as i32) * self.height as i32
            + tile_y.rem_euclid(self.height as i32)) as usize;
        self.grid[idx] = WindCoord {
            time: self.game_time,
            direction_x,
            direction_y,
        };
    }
}

/// `Utils.Clamp` (`Utils.cs:223-234`): the C#'s clamp tests the max
/// first, so a reversed range folds onto the max.
pub(crate) fn cs_clamp(value: i32, min: i32, max: i32) -> i32 {
    if value > max {
        return max;
    }
    if value < min {
        return min;
    }
    value
}

/// `Math.Sign(float)` (`WindGrid.cs:95-96`): 0 for a zero component — both
/// `+0.0` and `-0.0` — where `f32::signum` sign-bit-tests and yields ±1.
#[inline]
fn cs_sign(value: f32) -> i32 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        // Also the `NaN` arm: `Math.Sign(float)` throws, but the caller's
        // `HasNaNs` gate has already rejected those velocities.
        0
    }
}

/// `Collision.GetTilesIn` (`Collision.cs:4381-4401`): every tile the pixel
/// rect overlaps, clamped to `maxTilesX - 1` / `maxTilesY - 40` — the
/// `Main.tile[i, j] != null` filter is the port's in-bounds check.
pub fn get_tiles_in(
    world: &World,
    top_left: (f32, f32),
    bottom_right: (f32, f32),
) -> Vec<(i32, i32)> {
    // `Vector2.ToTileCoordinates()` — the int cast truncates toward zero.
    let px = top_left.0 as i32 / 16;
    let py = top_left.1 as i32 / 16;
    let px2 = bottom_right.0 as i32 / 16;
    let py2 = bottom_right.1 as i32 / 16;
    let max_x = world.width - 1;
    let max_y = world.height - 40;
    // `Utils.Clamp` (`Utils.cs:223-234`): the max is tested first, so a
    // reversed range (a world shorter than the 40-row underworld margin)
    // folds onto the max instead of panicking.
    let x0 = cs_clamp(px, 0, max_x);
    let y0 = cs_clamp(py, 0, max_y);
    let x1 = cs_clamp(px2, 0, max_x);
    let y1 = cs_clamp(py2, 0, max_y);
    let mut tiles = Vec::new();
    for i in x0..=x1 {
        for j in y0..=y1 {
            if world.tile(i, j).is_some() {
                tiles.push((i, j));
            }
        }
    }
    tiles
}

impl Wind {
    /// `WindGrid.ScanPlayer` (`WindGrid.cs:88-101`, S1-G-8): the player's
    /// movement direction stamps every tile their hitbox overlaps. The
    /// gates — `!active || dead || velocity == 0 || !cameraRect.Intersects
    /// (hitbox) || velocity.HasNaNs()` — ride the caller's inputs: the
    /// hitbox in world pixels (`TopLeft`/`BottomRight`, the intersection
    /// against the integer `player.Hitbox` `Entity.cs:171-176`), the
    /// velocity and the camera rect (`CenteredRectangle(Camera.Center,
    /// Camera.UnscaledSize)`). `WindGrid.ScanPlayers` (`:73-86`) calls it
    /// for the local slot in single-player and for all 255 slots on a
    /// client; the draw caller scans its local player plus the remote
    /// player snapshots.
    pub fn scan_player(
        &mut self,
        world: &World,
        top_left_px: (f32, f32),
        bottom_right_px: (f32, f32),
        velocity: (f32, f32),
        camera_center: (f32, f32),
        camera_size: (f32, f32),
    ) {
        let (vx, vy) = velocity;
        if vx == 0.0 && vy == 0.0 || vx.is_nan() || vy.is_nan() {
            return;
        }
        // `Utils.CenteredRectangle(center, size).Intersects(player.Hitbox)`:
        // the two rects overlap on both axes.
        // `Utils.CenteredRectangle(center, size)` (`Utils.cs:961-964`) builds
        // an integer `Rectangle`: `(int)(center - size/2)` origin and
        // `(int)size` extent, and `Intersects` is an integer test.
        let cam_left = (camera_center.0 - camera_size.0 * 0.5) as i32;
        let cam_top = (camera_center.1 - camera_size.1 * 0.5) as i32;
        let cam_right = cam_left + camera_size.0 as i32;
        let cam_bottom = cam_top + camera_size.1 as i32;
        // `player.Hitbox` is `new Rectangle((int)position.X, (int)position.Y,
        // width, height)` (`Entity.cs:171-176`): position = TopLeft and
        // width/height = BottomRight - TopLeft (`Entity.cs:98-106`,
        // `:146-151`), so the camera test uses the integer-truncated
        // rectangle — the fractional bounds stay only for `GetTilesIn` below.
        let hit_left = top_left_px.0 as i32;
        let hit_top = top_left_px.1 as i32;
        // `width`/`height` are integers in the C# (`Entity.cs:171-176`);
        // recover them from the caller's integral size with `round` so the
        // f32 bounds subtraction (`(x + 20.0) - x`) cannot land one ulp low.
        let hit_right = hit_left + (bottom_right_px.0 - top_left_px.0).round() as i32;
        let hit_bottom = hit_top + (bottom_right_px.1 - top_left_px.1).round() as i32;
        if hit_right <= cam_left
            || hit_left >= cam_right
            || hit_bottom <= cam_top
            || hit_top >= cam_bottom
        {
            return;
        }
        // `int directionX = Math.Sign(player.velocity.X);` and the same for Y
        // (`WindGrid.cs:95-96`): a zero component maps to 0, so a flat walk
        // (`vy == 0`) stamps only the horizontal direction.
        let direction_x = cs_sign(vx);
        let direction_y = cs_sign(vy);
        for (x, y) in get_tiles_in(world, top_left_px, bottom_right_px) {
            self.wind_grid.set_wind_time(x, y, direction_x, direction_y);
        }
    }

    /// `TileDrawing.GetWindGridPush` (`TileDrawing.cs:8738-8746`): the
    /// triangle push over the `pushAnimationTimeTotal` window — the rise in
    /// the second half, the fall in the first, signed by the recorded
    /// direction.
    pub fn get_wind_grid_push(
        &self,
        i: i32,
        j: i32,
        push_animation_time_total: i32,
        push_force_per_frame: f32,
    ) -> f32 {
        let wind = self
            .wind_grid
            .get_wind_time(i, j, push_animation_time_total);
        if wind.time_left >= push_animation_time_total / 2 {
            (push_animation_time_total - wind.time_left) as f32
                * push_force_per_frame
                * wind.direction_x as f32
        } else {
            wind.time_left as f32 * push_force_per_frame * wind.direction_x as f32
        }
    }

    /// `TileDrawing.GetWindGridPush2Axis` (`TileDrawing.cs:8748-8761`): the
    /// same triangle on both axes.
    pub fn get_wind_grid_push_2axis(
        &self,
        i: i32,
        j: i32,
        push_animation_time_total: i32,
        push_force_per_frame: f32,
    ) -> (f32, f32) {
        let wind = self
            .wind_grid
            .get_wind_time(i, j, push_animation_time_total);
        let (t, dx, dy) = (
            wind.time_left as f32,
            wind.direction_x as f32,
            wind.direction_y as f32,
        );
        if wind.time_left >= push_animation_time_total / 2 {
            let push = (push_animation_time_total - wind.time_left) as f32 * push_force_per_frame;
            (push * dx, push * dy)
        } else {
            (t * push_force_per_frame * dx, t * push_force_per_frame * dy)
        }
    }

    /// `TileDrawing.GetWindGridPushComplex` (`TileDrawing.cs:8763-8779`):
    /// the `loops` saw-tooth push over one window, optionally flipping the
    /// direction every other loop.
    pub fn get_wind_grid_push_complex(
        &self,
        i: i32,
        j: i32,
        push_animation_time_total: i32,
        total_push_force: f32,
        loops: i32,
        flip_direction_per_loop: bool,
    ) -> f32 {
        let wind = self
            .wind_grid
            .get_wind_time(i, j, push_animation_time_total);
        let num = wind.time_left as f32 / push_animation_time_total as f32;
        let num2 = (num * loops as f32) as i32;
        let num3 = num * loops as f32 % 1.0;
        let mut direction_x = wind.direction_x;
        if flip_direction_per_loop && num2 % 2 == 1 {
            direction_x *= -1;
        }
        if num * loops as f32 % 1.0 > 0.5 {
            (1.0 - num3) * total_push_force * direction_x as f32 * (loops - num2) as f32
        } else {
            num3 * total_push_force * direction_x as f32 * (loops - num2) as f32
        }
    }

    /// `TileDrawing.GetAverageWindGridPush` (`TileDrawing.cs:9195-9215`):
    /// the mean non-zero push over the rect.
    pub fn get_average_wind_grid_push(
        &self,
        top_left_x: i32,
        top_left_y: i32,
        size_x: i32,
        size_y: i32,
        total_push_time: i32,
        push_force_per_frame: f32,
    ) -> f32 {
        let mut num = 0.0;
        let mut num2 = 0;
        for i in 0..size_x {
            for j in 0..size_y {
                let push =
                    self.get_wind_grid_push(top_left_x + i, top_left_y + j, total_push_time, push_force_per_frame);
                if push != 0.0 {
                    num += push;
                    num2 += 1;
                }
            }
        }
        if num2 == 0 {
            return 0.0;
        }
        num / num2 as f32
    }

    /// `TileDrawing.GetHighestWindGridPushComplex` (`TileDrawing.cs:9218-9233`):
    /// the push of the cell with the smallest non-zero `timeLeft` — sampled
    /// at the rect's x centre (the C#'s own `for i in 0..1` quirk, `:9225`)
    /// over `sizeY` rows.
    pub fn get_highest_wind_grid_push_complex(
        &self,
        top_left_x: i32,
        top_left_y: i32,
        size_x: i32,
        size_y: i32,
        total_push_time: i32,
        push_force_per_frame: f32,
        loops: i32,
        swap_loop_dir: bool,
    ) -> f32 {
        let mut result = 0.0;
        let mut num = i32::MAX;
        for i in 0..1 {
            for j in 0..size_y {
                let wind = self.wind_grid.get_wind_time(
                    top_left_x + i + size_x / 2,
                    top_left_y + j,
                    total_push_time,
                );
                let push_complex = self.get_wind_grid_push_complex(
                    top_left_x + i,
                    top_left_y + j,
                    total_push_time,
                    push_force_per_frame,
                    loops,
                    swap_loop_dir,
                );
                if wind.time_left < num && wind.time_left != 0 {
                    result = push_complex;
                    num = wind.time_left;
                }
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `0.8 * (1 + 5/9)` — `windSpeedCurrent` follows the rain-scaled target,
    /// which is not clamped to ±0.8 in the C# (`Main.cs:60470-60489`).
    const MAX_RAIN_CURRENT: f32 = 0.8 * (1.0 + 5.0 / 9.0);

    #[test]
    fn new_is_deterministic_and_in_source_ranges() {
        let a = Wind::new(0x1234_5678);
        let b = Wind::new(0x1234_5678);
        assert_eq!(a.speed_current.to_bits(), b.speed_current.to_bits());
        assert_eq!(a.speed_target.to_bits(), b.speed_target.to_bits());
        assert_eq!(a.wind_counter(), b.wind_counter());
        assert_eq!(a.extreme_wind_counter(), b.extreme_wind_counter());
        assert!(a.speed_current.abs() <= 0.8);
        assert!((900..=2700).contains(&a.wind_counter()));
        assert!((10..=30).contains(&a.extreme_wind_counter()));
    }

    #[test]
    fn dry_wind_stays_within_08() {
        let mut wind = Wind::new(0x5EED);
        for _ in 0..200_000 {
            wind.update_rain(0.0);
            assert!(
                wind.speed_current.abs() <= 0.8 + 1e-5,
                "current {}",
                wind.speed_current
            );
            assert!(
                wind.speed_target.abs() <= 0.8 + 1e-5,
                "target {}",
                wind.speed_target
            );
        }
    }

    #[test]
    fn target_and_rain_scaled_current_stay_bounded() {
        let mut wind = Wind::new(0xBADF00D);
        for tick in 0..200_000 {
            let raining = tick % 2400 < 600;
            wind.update_rain(if raining { 1.0 } else { 0.0 });
            assert!(wind.speed_target.abs() <= 0.8 + 1e-5);
            assert!(
                wind.speed_current.abs() <= MAX_RAIN_CURRENT + 1e-4,
                "current {} at tick {tick}",
                wind.speed_current
            );
        }
    }

    #[test]
    fn w4_c39_the_lanterns_up_freezes_the_wind_walk() {
        // `Main.cs:60496-60499`: `if (LanternNight.LanternsUp) return;` —
        // the lantern night skips the windCounter walk like the creative
        // freeze, but on its own flag; the drift towards the target still
        // runs (the early return sits after it).
        let mut walking = Wind::new(11);
        let mut lantern = Wind::new(11);
        for w in [&mut walking, &mut lantern] {
            // Above 1 so the plain walk only decrements; at 1 it would fire
            // the whole target walk AND reset the counter in the same tick
            // (`Main.cs:60500-60532`, the compose witness below pins that).
            w.counter = 5;
            w.speed_current = 0.0;
            w.speed_target = 0.3;
        }
        lantern.lanterns_up = true;
        walking.update_rain(0.0);
        lantern.update_rain(0.0);
        assert_eq!(walking.counter, 4, "the plain walk decrements");
        assert_eq!(lantern.counter, 5, "the lantern night returns first");
        assert!(
            lantern.speed_current > 0.0,
            "the drift still eases towards the target"
        );
    }

    /// W4-c39 final phase (research/114 §10) — the compose-verify against
    /// d130's landed gate (`560a02ea`, research/83): the C# nests the
    /// lantern check INSIDE the creative block (`Main.cs:60494-60499`),
    /// so creative-frozen AND lanterns-up must behave exactly like either
    /// alone: the drift ran, the walk + clamp skipped. The port's two
    /// sequential returns (`frozen` then `lanterns_up`) compose to the
    /// same truth table as d130's split — one flag survives the merge
    /// under one name (f40 research/105 §4), the behaviour is pinned here.
    #[test]
    fn w4_c39_the_creative_and_lantern_freezes_compose_like_the_csharp_nest() {
        let mut both = Wind::new(11);
        let mut creative = Wind::new(11);
        let mut lantern = Wind::new(11);
        for w in [&mut both, &mut creative, &mut lantern] {
            w.counter = 1;
            w.speed_current = 0.0;
            w.speed_target = 0.3;
        }
        both.frozen = true;
        both.lanterns_up = true;
        creative.frozen = true;
        lantern.lanterns_up = true;
        for w in [&mut both, &mut creative, &mut lantern] {
            w.update_rain(0.0);
        }
        // All three: the drift eased identically, the walk never ran.
        assert_eq!(both.counter, 1, "both gates: no decrement");
        assert_eq!(
            both.speed_current.to_bits(),
            creative.speed_current.to_bits(),
            "creative+lantern drifts exactly like creative alone"
        );
        assert_eq!(
            both.speed_current.to_bits(),
            lantern.speed_current.to_bits(),
            "creative+lantern drifts exactly like lantern alone"
        );
        assert!(both.speed_current > 0.0, "the drift ran under both gates");
        assert_eq!(both.speed_target, 0.3, "the target walk skipped");
    }

    #[test]
    fn rain_increases_abs_current() {
        let mut dry = Wind::new(7);

        let mut wet = Wind::new(7);
        let mut wet_negative = Wind::new(7);
        for w in [&mut dry, &mut wet, &mut wet_negative] {
            w.speed_target = 0.4;
            w.speed_current = 0.0;
            // Freeze the target walk so only the rain factor differs.
            w.frozen = true;
        }
        wet_negative.speed_target = -0.4;
        for _ in 0..20_000 {
            dry.update_rain(0.0);
            wet.update_rain(1.0);
            wet_negative.update_rain(1.0);
        }
        let expected = 0.4 * (1.0 + 5.0 / 9.0);
        assert!((dry.speed_current - 0.4).abs() < 1e-5);
        assert!((wet.speed_current - expected).abs() < 1e-5);
        assert!((wet_negative.speed_current + expected).abs() < 1e-5);
        assert!(wet.speed_current.abs() > dry.speed_current.abs());
        assert!(wet_negative.speed_current.abs() > dry.speed_current.abs());
    }

    #[test]
    fn lanterns_up_skips_the_target_walk_but_not_the_drift() {
        // `Main.cs:60496-60499`: `LanternNight.LanternsUp` is its OWN early-out
        // inside the creative gate — the drift above it ran, the windCounter
        // walk below it (and the ±0.8 clamp behind the walk) skips. The port
        // splits it out of `frozen` (W4-d130): a same-seed twin with the flag
        // set must keep the counter, target and stream pinned while current
        // still eases exactly like the twin's.
        let mut open = Wind::new(0x1A2B);
        let mut lanterns = Wind::new(0x1A2B);
        lanterns.lanterns_up = true;
        let mut creative = Wind::new(0x1A2B);
        creative.frozen = true;
        // Pin the counter one tick from firing so the open twin takes the
        // walk on the very next tick.
        for w in [&mut open, &mut lanterns, &mut creative] {
            w.counter = 1;
            w.speed_target = 0.4;
            w.speed_current = 0.0;
        }
        let target_before = lanterns.speed_target;
        let extreme_before = lanterns.extreme_counter;
        for _ in 0..10 {
            open.update_rain(0.0);
            lanterns.update_rain(0.0);
            creative.update_rain(0.0);
            // The lantern twin behaves EXACTLY like the creative-frozen twin:
            // the drift ran (both sit after `:60470-60489`), the walk skipped.
            assert_eq!(
                lanterns.speed_current.to_bits(),
                creative.speed_current.to_bits()
            );
        }
        // The open twin entered the walk on its first tick (counter 1 → 0 →
        // ResetWindCounter re-rolls it into 900..2700); the lantern twin never
        // did: counter, target and extreme counter pinned, stream untouched
        // (the target delta can legitimately roll 0, so the counter reset is
        // the observable).
        assert!(
            (900..=2700).contains(&open.counter),
            "the open twin reset its counter: {}",
            open.counter
        );
        assert_eq!(lanterns.speed_target, target_before);
        assert_eq!(lanterns.counter, 1, "no decrement under the lanterns");
        assert_eq!(lanterns.extreme_counter, extreme_before);
        // And `frozen` (creative/client/menu) still short-circuits the same
        // drift-then-skip shape: with both flags set nothing more happens.
        lanterns.frozen = true;
        let current_before = lanterns.speed_current;
        lanterns.update_rain(0.0);
        assert!(lanterns.speed_current != current_before, "the drift ran");
        assert_eq!(lanterns.counter, 1);
    }

    #[test]
    fn advance_counter_matches_grass_formula() {
        // (wind speed, expected `num` after the 0.08..1.2 clamped lerp).
        let cases = [
            (0.0_f32, 0.0_f32),
            (0.08, 0.0),
            (0.6, (0.6 - 0.08) / 1.12),
            (1.2, 1.0),
            (2.0, 1.0),
        ];
        for (wind_speed, num) in cases {
            let mut counter = 0.0_f64;
            advance_counter(&mut counter, wind_speed);
            let expected = 1.0 / 180.0 + 1.0 / 180.0 * f64::from(num) * 4.0;
            assert!(
                (counter - expected).abs() < 1e-7,
                "speed {wind_speed}: {counter} != {expected}"
            );
        }

        // 180 ticks at full sway add 180 * (5/180) = 5.
        let mut counter = 0.25_f64;
        for _ in 0..180 {
            advance_counter(&mut counter, 1.2);
        }
        assert!((counter - 5.25).abs() < 1e-4);
    }

    #[test]
    fn advance_tree_counter_matches_tree_formula() {
        let mut counter = 0.0_f64;
        for _ in 0..240 {
            advance_tree_counter(&mut counter, 1.2);
        }
        // 240 * (3/240) = 3.
        assert!((counter - 3.0).abs() < 1e-4);
    }

    #[test]
    fn test_DW_4_1_sunflower_sway_counter() {
        // `TileDrawing.Update`'s sunflower counter
        // (`TileDrawing.cs:379`): `counter += 1/420 + 1/420 * num * 5`
        // with `num = GetLerpValue(0.08, 1.2, |wind|, clamped)`.
        let cases = [
            (0.0_f32, 0.0_f32),
            (0.08, 0.0),
            (0.5, (0.5 - 0.08) / 1.12),
            (1.2, 1.0),
            (2.0, 1.0),
        ];
        for (wind_speed, num) in cases {
            let mut counter = 0.0_f64;
            advance_sunflower_counter(&mut counter, wind_speed);
            let expected = 1.0 / 420.0 + 1.0 / 420.0 * f64::from(num) * 5.0;
            assert!(
                (counter - expected).abs() < 1e-7,
                "speed {wind_speed}: {counter} != {expected}"
            );
        }

        // 420 ticks at full sway add 420 * (6/420) = 6; the grass counter adds
        // 5/180 per tick, so the flower's 70-tick period is ≈1.94× the grass
        // 36-tick period at the same wind (`TileDrawing.cs:378-379`).
        let mut counter = 0.0_f64;
        for _ in 0..420 {
            advance_sunflower_counter(&mut counter, 1.2);
        }
        assert!((counter - 6.0).abs() < 1e-4);
    }

    #[test]
    fn cycle_stays_within_source_bounds() {
        let mut wind = Wind::new(11);
        for speed in [-0.8_f32, -0.5, -0.2, 0.0, 0.2, 0.5, 0.8] {
            wind.speed_current = speed;
            for x in [-123, -1, 0, 1, 57] {
                for y in [0, 100, 250] {
                    for k in 0..16 {
                        let counter = k as f64 * 0.125;
                        let v = wind.cycle(x, y, counter);
                        // cos term is ±0.5; the lerp saturates at 1.
                        assert!(
                            v.abs() <= speed.abs() + 0.5 + 1e-5,
                            "speed {speed} x {x} y {y} c {counter}: {v}"
                        );
                        // `0.5*cos + wind` stays inside [-1, 1] up to |wind|=0.5,
                        // which covers calm/normal weather.
                        if speed.abs() <= 0.5 {
                            assert!(v.abs() <= 1.0 + 1e-5, "speed {speed}: {v}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cycle_varies_with_x_y_and_counter() {
        let mut wind = Wind::new(3);
        wind.speed_current = 0.3;
        let base = wind.cycle(0, 0, 0.0);
        assert!((wind.cycle(1, 0, 0.0) - base).abs() > 1e-3);
        // `y / 100` is integer division, so the phase changes every 100 rows.
        assert!((wind.cycle(0, 100, 0.0) - base).abs() > 1e-3);
        assert!((wind.cycle(0, 0, 0.25) - base).abs() > 1e-3);
        assert_eq!(wind.cycle(0, 42, 0.0), wind.cycle(0, 0, 0.0));
    }

    #[test]
    fn cycle_respects_surface_and_sway_setting() {
        let mut wind = Wind::new(5);
        wind.speed_current = 0.5;
        wind.world_surface = 100.0;
        assert_eq!(wind.cycle(0, 100, 0.0), 0.0);
        assert_eq!(wind.cycle(0, 150, 0.0), 0.0);
        assert_ne!(wind.cycle(0, 99, 0.0), 0.0);

        wind.remix_world = true;
        assert_eq!(wind.cycle(0, 99, 0.0), 0.0);
        assert_ne!(wind.cycle(0, 101, 0.0), 0.0);

        wind.sway_enabled = false;
        assert_eq!(wind.cycle(0, 101, 0.0), 0.0);
    }

    /// W4-d16 residual 7 — `InAPlaceWithWind`'s out-of-world arm
    /// (`WorldGen.cs:88464`): the `InWorld` guard SKIPS outside cells, so
    /// an edge-of-map region straddling the border still reads windy when
    /// its in-world cells are clear (the old refuse-on-`None` folded it
    /// calm). The liquid/wall refusals stand for in-world cells only.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_d16_in_a_place_with_wind_skips_out_of_world_cells() {
        let mut wind = Wind::new(7);
        wind.world_surface = 100.0;
        let mut w = World::new("t".into(), 64, 64);
        // A region starting LEFT of the map (x = -1): the outside column
        // is skipped, the in-world column (0, 10) is clear air → windy.
        assert!(wind.in_a_place_with_wind(&w, -1, 10, 2, 1), "the skip arm");
        // Below the surface line the height gate refuses first.
        assert!(!wind.in_a_place_with_wind(&w, -1, 100, 2, 1), "the height gate");
        // An in-world liquid cell still refuses (`WorldGen.cs:88471`).
        let i = w.index(0, 10);
        w.tiles[i].liquid = 1;
        assert!(!wind.in_a_place_with_wind(&w, -1, 10, 2, 1), "the liquid refusal");
        w.tiles[i].liquid = 0;
        // A wind-blocking wall refuses; an AllowsWind wall does not.
        w.tiles[i].wall = 1;
        assert!(!wind.in_a_place_with_wind(&w, -1, 10, 2, 1), "the wall refusal");
        w.tiles[i].wall = 150;
        assert!(wind.in_a_place_with_wind(&w, -1, 10, 2, 1), "AllowsWind 150");
        // A FULLY out-of-world region above the surface: every cell skips
        // → true (the C# loops spend nothing and return true).
        assert!(wind.in_a_place_with_wind(&w, -4, 10, 2, 2), "all cells outside");
    }

    #[test]
    fn same_seed_same_history() {
        let mut a = Wind::new(0xDEAD_BEEF);
        let mut b = Wind::new(0xDEAD_BEEF);
        for tick in 0..50_000 {
            let raining = (tick / 300) % 5 == 0;
            let rain_value = if raining { 1.0 } else { 0.0 };
            a.update_rain(rain_value);
            b.update_rain(rain_value);
            assert_eq!(a.speed_current.to_bits(), b.speed_current.to_bits());
            assert_eq!(a.speed_target.to_bits(), b.speed_target.to_bits());
            assert_eq!(a.wind_counter(), b.wind_counter());
            assert_eq!(a.extreme_wind_counter(), b.extreme_wind_counter());
        }
    }

    // --- UpdateWindyDayState (Main.cs:13257-13295) ---
    // (Rescued 2026-11-05, M1.4-BG-22: these three tests had been pasted
    // INSIDE `advance_vine_counter`'s body — nested fn items compile but the
    // test harness never collects them, so they silently never ran.)

    #[test]
    fn windy_day_holds_inside_the_band_and_flips_at_the_boundaries() {
        let mut w = Wind::new(1);
        // Clear day, inside the time window: target in [0.34, 0.4) holds the
        // previous value (`Main.cs:13267-13274`).
        w.speed_target = 0.36;
        w.update_windy_day_state(0.0, 20000.0, true);
        assert!(!w.happy_windy_day); // started false, held
        w.happy_windy_day = true;
        w.update_windy_day_state(0.0, 20000.0, true);
        assert!(w.happy_windy_day); // still held

        // At >= 0.4 it turns on; below 0.34 it turns off.
        w.speed_target = 0.4;
        w.happy_windy_day = false;
        w.update_windy_day_state(0.0, 20000.0, true);
        assert!(w.happy_windy_day);
        w.speed_target = 0.339999;
        w.update_windy_day_state(0.0, 20000.0, true);
        assert!(!w.happy_windy_day);

        // Outside the time window or at night it is false regardless
        // (`Main.cs:13262-13266`).
        w.speed_target = 0.8;
        w.update_windy_day_state(0.0, 10000.0, true);
        assert!(!w.happy_windy_day);
        w.update_windy_day_state(0.0, 20000.0, false);
        assert!(!w.happy_windy_day);
    }

    #[test]
    fn storm_holds_inside_the_band_and_any_rain_kills_windy_day() {
        let mut w = Wind::new(1);
        // The hold/turn-on bands gate on |windSpeedTarget| too
        // (`Main.cs:13278-13285`); pin it inside the storm band — the seeded
        // `Wind::new(1)` target is not, and this test never ran while it sat
        // inside `advance_vine_counter`, so the assumption went unvalidated.
        w.speed_target = 0.45;
        // Raining: windy-day is false (`Main.cs:13290-13293`) and the storm
        // flag holds inside rain [0.4, 0.5) x wind [0.34, 0.4)
        // (`Main.cs:13278-13285`).
        w.storming = true;
        w.happy_windy_day = true;
        w.update_windy_day_state(0.45, 20000.0, true);
        assert!(w.storming); // held
        assert!(!w.happy_windy_day);
        // Rain >= 0.5 with wind >= 0.4 turns the storm on.
        w.storming = false;
        w.update_windy_day_state(0.5, 20000.0, true);
        assert!(w.storming);
        // Interior band edge: rain 0.5 but wind 0.39 -> held (started false).
        w.storming = false;
        w.speed_target = 0.39;
        w.update_windy_day_state(0.5, 20000.0, true);
        assert!(!w.storming);
        // Rain < 0.4 clears it.
        w.storming = true;
        w.update_windy_day_state(0.39, 20000.0, true);
        assert!(!w.storming);
        // Fully clear sky always clears the storm flag (`:13259-13261`).
        w.storming = true;
        w.update_windy_day_state(0.0, 20000.0, true);
        assert!(!w.storming);
    }

    #[test]
    fn too_windy_for_butterflies_is_a_pure_target_threshold() {
        // `NPC.TooWindyForButterflies` = |windSpeedTarget| >= 0.4 (NPC.cs:6916).
        let mut w = Wind::new(1);
        w.speed_target = 0.399999;
        assert!(!w.too_windy_for_butterflies());
        w.speed_target = -0.4;
        assert!(w.too_windy_for_butterflies());
    }

    /// W4-g68 final-phase — the remix branch of `UpdateWindyDayState`
    /// (`Main.cs:13286-13293`): when the sky is NOT fully clear a remix world
    /// clears the STORM flag and leaves the windy-day flag alone, while a
    /// non-remix world clears the windy-day flag. Written, NOT run (code-only).
    #[test]
    fn w4_g68_the_remix_branch_clears_storm_not_windy_day() {
        // Non-remix: rain >= 0.5 + wind >= 0.4 arms the storm, then the
        // `:13290-13293` else clears the windy-day flag (storm stays).
        let mut classic = Wind::new(1);
        classic.speed_target = 0.45;
        classic.happy_windy_day = true;
        classic.update_windy_day_state(0.5, 20000.0, true);
        assert!(classic.storming, "the storm band armed it");
        assert!(!classic.happy_windy_day, "non-remix clears windy-day");

        // Remix: the same band arms the storm, but `:13286-13289` clears the
        // STORM flag instead and the windy-day flag is left untouched.
        let mut remix = Wind::new(1);
        remix.remix_world = true;
        remix.speed_target = 0.45;
        remix.happy_windy_day = true;
        remix.update_windy_day_state(0.5, 20000.0, true);
        assert!(!remix.storming, "remix clears the storm flag");
        assert!(remix.happy_windy_day, "remix leaves windy-day alone");
    }

    /// W4-g68 final-phase — `Main.WindyEnoughForKiteDrops` (`Main.cs:3119`) is
    /// a pure |windSpeedTarget| >= `_maxWind` (0.4) threshold, the same value
    /// as the butterfly gate but a DISTINCT property (kept separate so a
    /// future `_maxWind` change moves only this one). Written, NOT run.
    #[test]
    fn w4_g68_the_kite_drop_gate_is_a_pure_target_threshold() {
        let mut w = Wind::new(1);
        w.speed_target = 0.399999;
        assert!(!w.windy_enough_for_kite_drops());
        w.speed_target = 0.4;
        assert!(w.windy_enough_for_kite_drops());
        // The sign is irrelevant (Math.Abs), mirroring the butterfly gate.
        w.speed_target = -0.4;
        assert!(w.windy_enough_for_kite_drops());
        // It reads the TARGET, not the current speed.
        w.speed_target = 0.0;
        w.speed_current = 0.9;
        assert!(!w.windy_enough_for_kite_drops());
    }

    /// W4-g68 final-phase — `WorldGen.InAPlaceWithWind` (`WorldGen.cs:88454-
    /// 88479`): an OUT-OF-BOUNDS cell is SKIPPED (`InWorld` false, `:88464`),
    /// not a refusal — only an in-world liquid / wind-blocking wall refuses.
    /// The old `return false` on `None` wrongly refused every probe touching
    /// the map edge (the sunflower's 2x5 window, the player's `wind_here`).
    /// Written, NOT run (code-only).
    #[test]
    fn w4_g68_in_a_place_with_wind_skips_out_of_bounds_cells() {
        let mut w = Wind::new(1);
        w.world_surface = 100.0; // y < 100 is wind-blown height
        let mut world = World::new("t".into(), 20, 30);

        // A 2x5 window whose right column hangs off the map edge (x=19..20,
        // width 20): the out-of-bounds column is skipped, the in-bounds cells
        // are dry + wall-free, so the probe PASSES (the old code refused).
        assert!(
            w.in_a_place_with_wind(&world, 19, 10, 2, 5),
            "the edge column is skipped, not a refusal"
        );
        // Fully out of bounds on x: every cell skipped -> still passes.
        assert!(w.in_a_place_with_wind(&world, 25, 10, 2, 5));

        // An in-world liquid cell still refuses (`WorldGen.cs:88471`).
        world.tile_mut(5, 10).unwrap().liquid = 10;
        assert!(!w.in_a_place_with_wind(&world, 4, 10, 2, 1));
        world.tile_mut(5, 10).unwrap().liquid = 0;

        // An in-world wind-blocking wall still refuses; an AllowsWind wall
        // (150) does not (`WallID.Sets.AllowsWind`, `WorldGen.cs:88471`).
        world.tile_mut(5, 10).unwrap().wall = 1; // blocks
        assert!(!w.in_a_place_with_wind(&world, 5, 10, 1, 1));
        world.tile_mut(5, 10).unwrap().wall = 150; // allows wind
        assert!(w.in_a_place_with_wind(&world, 5, 10, 1, 1));

        // Below the wind-blown height the whole probe refuses up front
        // (`DoesWindBlowAtThisHeight`, `:88444-88452`).
        assert!(!w.in_a_place_with_wind(&world, 5, 150, 1, 1));
    }
}

/// `TileID.Sets.SwaysInWindBasic` (`TileID.cs:273`, read by
/// `TileDrawing.ShouldSwayInWind` at `TileDrawing.cs:7861`; `DrawGrass` reads
/// the grass wind counter at `TileDrawing.cs:8541`): the 1x1 tiles drawn with
/// the grass wind counter
/// (`{ 3, 20, 24, 61, 703, 71, 73, 74, 83, 84, 110, 113, 201, 227, 529, 590,
/// 595, 615, 624, 700, 656, 701, 637 }`). Re-exported from the generator's
/// `tiledata::SET_SWAYS_IN_WIND_BASIC`, so the drawing path and the test oracle
/// read the C#-generated table itself instead of a second hand transcription
/// that could drift.
pub use crate::tiledata::SET_SWAYS_IN_WIND_BASIC as SWAYS_IN_WIND_BASIC;

/// `WallID.Sets.AllowsWind` (`WallID.cs:54`): walls that do not block the wind
/// (`{ 0, 150, 138, 145, 107, 152, 140, 139, 141, 106, 245, 315, 317 }`).
pub fn wall_allows_wind(wall: u16) -> bool {
    matches!(
        wall,
        0 | 150 | 138 | 145 | 107 | 152 | 140 | 139 | 141 | 106 | 245 | 315 | 317
    )
}

/// `TileDrawing.UpdateLeafFrequency` (`TileDrawing.cs:7872-7924`): how often a
/// visible tree part rolls for a leaf, as `1/Next()` ticks, times 7 (line 7923).
pub fn leaf_frequency(wind_speed: f32) -> i32 {
    let num = wind_speed.abs();
    let base: i32 = if num <= 0.1 {
        2000
    } else if num <= 0.2 {
        1000
    } else if num <= 0.3 {
        450
    } else if num <= 0.4 {
        300
    } else if num <= 0.5 {
        200
    } else if num <= 0.6 {
        130
    } else if num <= 0.7 {
        75
    } else if num <= 0.8 {
        50
    } else if num <= 0.9 {
        40
    } else if num <= 1.0 {
        30
    } else if num <= 1.1 {
        20
    } else {
        10
    };
    base * 7
}

/// `TileDrawing.Update`'s sunflower counter (`TileDrawing.cs:379`):
/// `counter += 1/420 + 1/420 * num * 5`. An unwrapped `f64` like the C#
/// `_sunflowerWindCounter`.
pub fn advance_sunflower_counter(counter: &mut f64, wind_speed: f32) {
    let num = f64::from(visual_wind_amount(wind_speed));
    *counter += 1.0 / 420.0 + 1.0 / 420.0 * num * 5.0;
}

/// `TileDrawing.Update`'s vine counter (`TileDrawing.cs:380`):
/// `counter += 1/120 + 1/120 * num * 0.4000000059604645`. An unwrapped `f64`
/// like the C# `_vineWindCounter`.
pub fn advance_vine_counter(counter: &mut f64, wind_speed: f32) {
    let num = f64::from(visual_wind_amount(wind_speed));
    *counter += 1.0 / 120.0 + 1.0 / 120.0 * num * 0.400_000_005_960_464_5;
}

#[cfg(test)]
mod set_tests {
    use super::*;
    use crate::wind::leaf_frequency;

    /// The `IDS` literal below is `TileID.Sets.SwaysInWindBasic`
    /// (`TileID.cs:273`) transcribed once from the C#; `SWAYS_IN_WIND_BASIC` is
    /// the generator's `tiledata::SET_SWAYS_IN_WIND_BASIC`, so this asserts the
    /// generated table against the source list instead of a copy against a copy.
    #[test]
    fn sways_in_wind_basic_matches_the_csharp_list() {
        const IDS: [u16; 23] = [
            3, 20, 24, 61, 703, 71, 73, 74, 83, 84, 110, 113, 201, 227, 529, 590, 595, 615, 624,
            700, 656, 701, 637,
        ];
        for id in IDS {
            assert!(SWAYS_IN_WIND_BASIC.has(id), "id {id} missing");
        }
        for id in [0u16, 1, 2, 4, 5, 10, 50, 100, 200, 300, 500, 600, 750] {
            assert!(!SWAYS_IN_WIND_BASIC.has(id), "id {id} unexpectedly set");
        }
    }

    /// `WallID.Sets.AllowsWind` (`WallID.cs:54`): the table-driven witness over
    /// every id of the C# set — 0 plus the twelve fence walls — and the
    /// `Factory.CreateBoolSet` default for the blockers the refusal tests lean
    /// on (1 = stone wall, 2 / 63). `in_a_place_with_wind` gets one case per
    /// class in the tests above (`wall = 1` refuses, `wall = 150` passes).
    #[test]
    fn wall_allows_wind_matches_the_csharp_set() {
        const ALLOWS: [u16; 13] = [
            0, 150, 138, 145, 107, 152, 140, 139, 141, 106, 245, 315, 317,
        ];
        for id in ALLOWS {
            assert!(wall_allows_wind(id), "wall {id} must allow wind");
        }
        for id in [1u16, 2, 63, 4, 5, 16, 21, 30, 69, 100, 200, 300, 400] {
            assert!(!wall_allows_wind(id), "wall {id} must block wind");
        }
    }

    #[test]
    fn leaf_frequency_table_matches_the_source() {
        assert_eq!(leaf_frequency(0.0), 2000 * 7);
        assert_eq!(leaf_frequency(0.1), 2000 * 7);
        assert_eq!(leaf_frequency(0.15), 1000 * 7);
        assert_eq!(leaf_frequency(0.5), 200 * 7);
        assert_eq!(leaf_frequency(1.05), 20 * 7);
        assert_eq!(leaf_frequency(1.5), 10 * 7);
    }

    /// S1-G-8's gust sequence test (`TileDrawing.cs:8738-8746` +
    /// `WindGrid.cs:41-71`): a right-moving player stamps `(5, 5)` with
    /// direction `(+1, 0)`; the 20-tick 0.35 push is the rise/fall triangle
    /// — the fall half peaks at the window's midpoint and expires at 0.
    #[test]
    fn the_gust_push_triangle_rises_and_falls_over_its_window() {
        let mut wind = Wind::new(1);
        wind.wind_grid.set_size(64, 64);
        for _ in 0..100 {
            wind.wind_grid.update();
        }
        wind.wind_grid.set_wind_time(5, 5, 1, 0);
        // Tick 101: time_left 1 — the rise half (`1 < 20/2`).
        wind.wind_grid.update();
        assert_eq!(wind.wind_grid.get_wind_time(5, 5, 20).time_left, 1);
        assert!((wind.get_wind_grid_push(5, 5, 20, 0.35) - 0.35).abs() < 1e-6);
        // Tick 110: the peak (`10 >= 10` → `(20-10) * 0.35`).
        for _ in 0..9 {
            wind.wind_grid.update();
        }
        assert!((wind.get_wind_grid_push(5, 5, 20, 0.35) - 3.5).abs() < 1e-5);
        // Tick 115: the fall half.
        for _ in 0..5 {
            wind.wind_grid.update();
        }
        assert!((wind.get_wind_grid_push(5, 5, 20, 0.35) - 5.0 * 0.35).abs() < 1e-5);
        // Tick 121: the window expired (`coord.Time + 20 < gameTime`).
        for _ in 0..6 {
            wind.wind_grid.update();
        }
        assert_eq!(wind.get_wind_grid_push(5, 5, 20, 0.35), 0.0);
    }

    /// `WindGrid.ScanPlayer` (`WindGrid.cs:88-101`): a moving player inside
    /// the camera stamps every tile their hitbox overlaps with the
    /// velocity's signs; a still or off-camera player stamps nothing.
    #[test]
    fn scan_player_stamps_the_hitbox_tiles_with_the_velocity_signs() {
        let mut wind = Wind::new(1);
        let mut world = World::new("t".into(), 200, 300);
        wind.wind_grid.set_size(200, 300);
        for _ in 0..50 {
            wind.wind_grid.update();
        }
        // The hitbox spans tiles (10..12, 20..22) — 3×3 tiles at 16 px.
        let top_left = (160.0, 320.0);
        let bottom_right = (207.0, 367.0);
        // The camera rect covers the hitbox (its centre rides the hitbox).
        let camera = (184.0, 343.0);
        wind.scan_player(
            &world,
            top_left,
            bottom_right,
            (3.0, -2.0),
            camera,
            (1600.0, 900.0),
        );
        for x in 10..=12 {
            for y in 20..=22 {
                let t = wind.wind_grid.get_wind_time(x, y, 20);
                assert_eq!((t.direction_x, t.direction_y), (1, -1), "tile {x},{y}");
                assert_eq!(t.time_left, 0, "stamped this tick (the ticks since it)");
            }
        }
        // A still player stamps nothing new (`velocity == 0` gate).
        wind.wind_grid.update();
        wind.scan_player(
            &world,
            top_left,
            bottom_right,
            (0.0, 0.0),
            camera,
            (1600.0, 900.0),
        );
        let t = wind.wind_grid.get_wind_time(10, 20, 20);
        assert_eq!(t.time_left, 1, "the stamp decayed untouched");
        // An off-camera player gates out (`CenteredRectangle ∩ hitbox`).
        wind.scan_player(
            &world,
            top_left,
            bottom_right,
            (3.0, 0.0),
            (10.0, 10.0),
            (160.0, 90.0),
        );
        let t = wind.wind_grid.get_wind_time(10, 20, 20);
        assert_eq!(
            (t.time_left, t.direction_x, t.direction_y),
            (1, 1, -1),
            "the off-camera gate stamped nothing: the cell keeps the previous \
             tick's stamp (1 tick decayed, direction (+1, -1)) — a fresh stamp \
             would read time_left 0 and re-write the direction"
        );
        // Positive control beside the negative one: the same player, same
        // tick, camera back over the hitbox DOES stamp (`time_left == 0`).
        wind.scan_player(
            &world,
            top_left,
            bottom_right,
            (3.0, 0.0),
            camera,
            (1600.0, 900.0),
        );
        let t = wind.wind_grid.get_wind_time(10, 20, 20);
        assert_eq!(
            (t.time_left, t.direction_x, t.direction_y),
            (0, 1, 0),
            "an on-camera player stamps this tick"
        );
    }

    /// c3174 (`WindGrid.cs:91`, `Entity.cs:171-176`): the camera
    /// intersection tests the integer `player.Hitbox` — `Rectangle((int)X,
    /// (int)Y, width, height)` — not the fractional TopLeft/BottomRight
    /// floats. A player whose fractional bottom-right sits past the camera
    /// edge but whose truncated hitbox only touches it must gate out.
    #[test]
    fn scan_player_uses_the_integer_hitbox_for_the_camera_edge() {
        let mut wind = Wind::new(1);
        let world = World::new("t".into(), 200, 300);
        wind.wind_grid.set_size(200, 300);
        // Camera rect `(140, 50, 100, 100)`: cam_left = 140.
        let camera = (190.0, 100.0);
        let camera_size = (100.0, 100.0);
        // TopLeft (120.9, 60.0), width/height 20 → fractional right edge
        // 140.9; the integer Hitbox is Rectangle(120, 60, 20, 20) right 140.
        let top_left = (120.9, 60.0);
        let bottom_right = (140.9, 80.0);
        wind.scan_player(
            &world,
            top_left,
            bottom_right,
            (3.0, 0.0),
            camera,
            camera_size,
        );
        let t = wind.wind_grid.get_wind_time(7, 3, 20);
        assert_eq!(
            (t.time_left, t.direction_x),
            (0, 0),
            "hitbox right edge 140 == cam_left: touching, not intersecting"
        );
        // Positive control: shift the camera one pixel left (cam_left 139)
        // so the integer hitbox overlaps and the tiles stamp.
        wind.scan_player(
            &world,
            top_left,
            bottom_right,
            (3.0, 0.0),
            (189.0, 100.0),
            camera_size,
        );
        let t = wind.wind_grid.get_wind_time(7, 3, 20);
        assert_eq!(
            (t.time_left, t.direction_x),
            (0, 1),
            "the same hitbox overlaps a camera shifted one pixel left"
        );
    }

    /// `WindGrid.GetWindTime`'s modulo lookup (`WindGrid.cs:43`): a read
    /// past the grid wraps onto the stamped cell.
    #[test]
    fn the_grid_lookup_wraps_modulo_its_size() {
        let mut grid = WindGrid::new();
        grid.set_size(8, 8);
        grid.set_wind_time(3, 3, 1, 0);
        let t = grid.get_wind_time(3 + 8, 3 + 8, 20);
        assert_eq!((t.direction_x, t.time_left), (1, 0), "the wrapped cell");
    }

    /// `WindGrid.SetSize`/`ResizeGrid` (`WindGrid.cs:25-62`): the dims only
    /// grow and a reallocation zeroes the stamped cells.
    #[test]
    fn set_size_grows_and_a_reallocation_zeroes_the_stamps() {
        let mut grid = WindGrid::new();
        grid.set_size(16, 16);
        grid.set_wind_time(5, 5, 1, 1);
        assert_eq!(grid.get_wind_time(5, 5, 20).direction_x, 1);
        grid.set_size(16, 16);
        assert_eq!(
            grid.get_wind_time(5, 5, 20).direction_x,
            1,
            "a same-size SetSize keeps the grid"
        );
        grid.set_size(32, 32);
        assert_eq!(
            grid.get_wind_time(5, 5, 20).direction_x,
            0,
            "the realloc zeroed the stamps"
        );
    }

    /// `TileDrawing.GetWindGridPushComplex` (`TileDrawing.cs:8763-8779`):
    /// the `loops` saw-tooth with the per-loop direction flip.
    #[test]
    fn the_complex_push_flips_direction_per_loop() {
        let mut wind = Wind::new(1);
        wind.wind_grid.set_size(8, 8);
        for _ in 0..10 {
            wind.wind_grid.update();
        }
        // Stamp at tick 10, then read at tick 40: time_left 30 of a 60 window →
        // num = 30/60, num2 = (30/60*3 = 1.5 → int 1, odd so the flip fires),
        // num3 = 0.5 (not > 0.5 → the rise arm); the flipped push is
        // 0.5 * 1.26 * (-1) * (3 - 1) = -1.26 (`TileDrawing.cs:8769-8778`).
        wind.wind_grid.set_wind_time(2, 2, 1, 0);
        for _ in 0..30 {
            wind.wind_grid.update();
        }
        let push = wind.get_wind_grid_push_complex(2, 2, 60, 1.26, 3, true);
        assert!(
            (push - (0.5 * 1.26 * -1.0 * 2.0)).abs() < 1e-5,
            "push {push} (the odd num2 must negate)"
        );
    }
}

#[cfg(test)]
mod rng_probe {
    use super::*;
    #[test]
    fn probe_roll_distribution() {
        let mut rng = Xorshift64::from_seed(0xDEAD_BEEF);
        // Warm up like a real session (~50 walks x 3 rolls + resets).
        for _ in 0..200 {
            rng.range(-100, 101);
            rng.range(0, 30);
        }
        let mut counts = [0u32; 30];
        for _ in 0..3000 {
            let r = rng.range(0, 30);
            counts[r as usize] += 1;
        }
        let small = counts[0..13].iter().sum::<u32>();
        // The calm branch is `rand.Next(30) < 13` (`Main.cs:60537`), i.e.
        // 13/30 = 1300 of the 3000 rolls (measured 1346 for this seed). The
        // band is ~7 sigma wide, so it pins the split without being
        // seed-fragile; the per-bucket floor catches a skewed tail.
        assert!(
            (1100..=1500).contains(&small),
            "P(rand.Next(30) < 13) ~ 13/30 of 3000, got {small}"
        );
        assert!(
            counts.iter().all(|&c| c > 40),
            "every tier bucket ~100 of 3000, counts: {counts:?}"
        );
    }
}
