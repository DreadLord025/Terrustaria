//! `Terraria.Star` (`Star.cs`) — the live 200..400-slot star field
//! (W4-g70 DOC-SWEEP lane 8). The static BG-11/16 field is retired: the
//! pool spawns through `Star.SpawnStars` (`:86-158`), ticks through
//! `Star.Update` (`:171-237`)/`UpdateStars` (`:239-320`); the night's starfall boost
//! is rolled at dusk by `World::roll_starfall_night_setup` (`NightSetup`,
//! `:41-60`). It converts a sky star into a shooting-star trail when the
//! starfall spawner calls `StarFall` (`:62-84`). The draw side
//! (`Main.DrawStarsInBackground`/`DrawStar`,
//! `Main.cs:63030-63173`) lives in `render::sky`.
//!
//! RNG contract: the C# spawns seed a fresh OS-random `FastRandom` per
//! `SpawnStars` call (`FastRandom.CreateWithRandomSeed`, `Star.cs:88`);
//! the port pins each call's stream to the world seed mixed with a
//! monotonic spawn counter so screenshots stay deterministic (the
//! recorded deviation, ANALYSIS). `Fall`'s two rolls ride `Main.rand` —
//! the caller threads the stage stream (`UpdateProjectiles` for the
//! spawner's call, `Main.cs:17775`).

use tr_core::tile_light::FastRandom;
use tr_core::loot::DropRng;

/// One `Star` (`Star.cs:7-39`). Positions live in the original's
/// 1920x1200 design space (`Main.MaxWorldViewSize`, `Main.cs:66714`).
#[derive(Clone, Copy, Debug)]
pub struct Star {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
    /// `Star.type` — the `Star_0..3` sheet index.
    pub tex: usize,
    pub twinkle: f32,
    pub twinkle_speed: f32,
    pub rotation_speed: f32,
    /// `Star.falling` — the shooting-star trail mode.
    pub falling: bool,
    /// `Star.hidden` — retired below y 1500 (`Star.cs:177-180`).
    pub hidden: bool,
    pub fall_speed_x: f32,
    pub fall_speed_y: f32,
    pub fall_time: i32,
    /// `Star.fadeIn` — 1 on a mid-session respawn, decaying at
    /// `6.1728395E-05 * dayRate * 10` per tick (`Star.cs:207-214`).
    pub fade_in: f32,
}

impl Default for Star {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 0.0,
            rotation: 0.0,
            tex: 0,
            twinkle: 0.0,
            twinkle_speed: 0.0,
            rotation_speed: 0.0,
            falling: false,
            hidden: false,
            fall_speed_x: 0.0,
            fall_speed_y: 0.0,
            fall_time: 0,
            fade_in: 0.0,
        }
    }
}

/// The star field: `Main.star[200]` + `Main.numStars` (`Main.cs:1251`)
/// plus `Star.dayCheck` (`Star.cs:33`). The `Star.starfallBoost` static
/// lives on `World` (`roll_starfall_night_setup`); `Star.starFallCount`
/// is write-only in the source and dropped.
pub struct StarField {
    pub stars: Vec<Star>,
    /// `Star.dayCheck` (`Star.cs:33`): the decompile never sets it true
    /// (the only write is the `false` reset at `:247`), so the
    /// noon respawn scan runs on EVERY day tick past 27000 — kept verbatim.
    pub day_check: bool,
    /// The spawn-stream counter: each `SpawnStars` call mixes it into the
    /// world seed (the OS-seed stand-in, module doc).
    spawn_counter: u64,
    /// The world seed the spawn streams pin to.
    seed: u64,
    /// `Main.starsHit` (`Main.cs:2735`): the star-game hit counter bumped by
    /// the DrawStar hit branch (`Main.cs:64876`), read by `starGameMath`
    /// (`:64548-64560`).
    pub stars_hit: i32,
}

impl StarField {
    /// `Main.Initialize`'s `Star.SpawnStars()` (`Main.cs:6675`): the full
    /// field at boot. `seed` pins the per-call FastRandom streams.
    pub fn new(seed: u64) -> Self {
        let mut f = Self {
            stars: Vec::new(),
            day_check: false,
            spawn_counter: 0,
            seed,
            stars_hit: 0,
        };
        f.spawn_stars(None);
        f
    }

    /// An inert placeholder for the per-step move into the projectile pool
    /// (the aiStyle-148 inline `Star.StarFall` seam, c18068): carries no
    /// stars and draws nothing.
    pub fn empty() -> Self {
        Self {
            stars: Vec::new(),
            day_check: false,
            spawn_counter: 0,
            seed: 0,
            stars_hit: 0,
        }
    }

    /// The per-call spawn stream: `FastRandom.CreateWithRandomSeed()`
    /// (`Star.cs:88`) is OS-random; the port mixes the world seed with the
    /// call counter (the make_stars deviation, kept).
    fn spawn_rng(&mut self) -> FastRandom {
        self.spawn_counter = self.spawn_counter.wrapping_add(1);
        FastRandom::new(self.seed ^ self.spawn_counter.wrapping_mul(0xA076_1D64_78BD_642F))
    }

    /// `Star.SpawnStars(int s = -1)` (`Star.cs:86-158`). `None` uses the
    /// 200..400 count (`:89`) to respawn the whole field; `Some(i)`
    /// respawns one slot with the 10-candidate farthest-from-neighbours X
    /// pick (`:100-125`) and `fadeIn = 1`. The count draw is unconditional
    /// (it precedes the optional-slot branch), so `Some(i)` still consumes
    /// it and the candidate X draws start at stream index 1.
    pub fn spawn_stars(&mut self, s: Option<usize>) {
        let mut rng = self.spawn_rng();
        // `:89`: drawn before the `s >= 0` branch — draw #1 on both paths
        // (unused for a single-slot respawn, but it shifts the recipe).
        let count = rng.next_range(200, 400) as usize;
        let (lo, hi) = match s {
            None => {
                self.stars = vec![Star::default(); count];
                (0, count)
            }
            Some(i) => (i, i + 1),
        };
        for i in lo..hi {
            // `:99`: the C# installs the fresh Star into the slot FIRST, so
            // the neighbour scan below sees a default (0,0) star at slot i
            // (excluded by `k != s`) — the port mirrors the install order.
            let mut star = Star::default();
            self.stars[i] = star;
            if s.is_some() {
                star.fade_in = 1.0;
                // `:103-125`: ten candidate X draws; keep the one whose
                // nearest live neighbour is farthest (the `num5 = -2000`
                // start makes the first candidate always win slot 0).
                let mut best_gap = -2000i32;
                for _ in 0..10 {
                    let cand = rng.next_range(0, 1921);
                    let mut nearest = 2000i32;
                    for (k, other) in self.stars.iter().enumerate() {
                        if k != i && !other.hidden && !other.falling {
                            let d = (cand as f32 - other.x).abs() as i32;
                            if d < nearest {
                                nearest = d;
                            }
                        }
                    }
                    if i == 0 || nearest > best_gap {
                        best_gap = nearest;
                        star.x = cand as f32;
                    }
                }
            } else {
                star.x = rng.next_range(0, 1921) as f32;
            }
            // `:131-152`: the shared attribute recipe, in its RNG order.
            star.y = rng.next_range(0, 1201) as f32;
            star.rotation = rng.next_range(0, 628) as f32 * 0.01;
            star.scale = rng.next_range(70, 130) as f32 * 0.006;
            star.tex = rng.next_range(0, 4) as usize;
            star.twinkle = rng.next_range(60, 101) as f32 * 0.01;
            star.twinkle_speed = rng.next_range(30, 110) as f32 * 0.0001;
            if rng.next_range(0, 2) == 0 {
                star.twinkle_speed = -star.twinkle_speed;
            }
            star.rotation_speed = rng.next_range(5, 50) as f32 * 0.0001;
            if rng.next_range(0, 2) == 0 {
                star.rotation_speed = -star.rotation_speed;
            }
            if rng.next_range(0, 40) == 0 {
                star.scale *= 2.0;
                star.twinkle_speed /= 2.0;
                star.rotation_speed /= 2.0;
            }
            self.stars[i] = star;
        }
    }

    /// `Star.StarFall(float positionX)` (`Star.cs:62-84`): the nearest
    /// live non-falling star to the spawner's world X (mapped into the
    /// 1920 design space through `rightWorld`, `WorldGen.cs:6554`) starts
    /// falling. `rng` is the caller's stage stream (`Fall`'s two rolls,
    /// `Star.cs:166-167`; any `DropRng` — the aiStyle-148 dispatch passes
    /// the erased `UpdateProjectiles` stream inline, c18068).
    /// `any_secret_seed` gates the Fall (`Star.cs:162`):
    /// `!anySecretSeedIsActive || starGame`; `star_game` is `Main.starGame`
    /// (the Everything seed's `SeedFlags::ZENITH`).
    pub fn star_fall(
        &mut self,
        position_x: f32,
        right_world: f32,
        rng: &mut dyn DropRng,
        any_secret_seed: bool,
        star_game: bool,
    ) {
        let target = position_x / right_world * 1920.0;
        let mut best: Option<usize> = None;
        let mut best_d = -1.0f32;
        for (i, s) in self.stars.iter().enumerate() {
            if !s.hidden && !s.falling {
                let d = (s.x - target).abs();
                if best_d == -1.0 || d < best_d {
                    best = Some(i);
                    best_d = d;
                }
            }
        }
        if let Some(i) = best {
            // `Star.Fall` (`:160-169`): the secret-seed gate (A10-0033:
            // `!anySecretSeedIsActive || Main.starGame`), then the two
            // rolls — Y first (7..10), then X (−4..4).
            if !any_secret_seed || star_game {
                let s = &mut self.stars[i];
                s.fall_time = 0;
                s.falling = true;
                s.fall_speed_y = rng.next_range(700, 1001) as f32 * 0.01;
                s.fall_speed_x = rng.next_range(-400, 401) as f32 * 0.01;
            }
        }
    }

    /// `Star.Update` (`Star.cs:171-237`) for one star, at the given day
    /// rate. `star_game` is `Main.starGame` (the Everything seed's
    /// `SeedFlags::ZENITH`). The falling branch integrates the trail and
    /// retires below y 1500 (or |position| > 99999 while `star_game`); the
    /// idle branch decays `fadeIn` and oscillates the twinkle
    /// (0.6..1, speed sign-flip at the rails) and the rotation (6.28 wrap).
    /// `fadeIn` is cleared in DrawStar's falling arm (`Main.cs:64858`,
    /// mirrored in `render::sky`), not in the sim tick: the falling branch
    /// here returns before the fadeIn decay (`Star.cs:207`), matching C#.
    fn update_star(s: &mut Star, day_rate: i32, star_game: bool) {
        if s.falling && !s.hidden {
            s.fall_time += day_rate;
            // `Star.cs:176`: `position += fallSpeed * (dayRate + 99) / 100f`
            // — multiply the full vector, then divide (left-to-right).
            let n = (day_rate + 99) as f32;
            s.x += s.fall_speed_x * n / 100.0;
            s.y += s.fall_speed_y * n / 100.0;
            if s.y > 1500.0 {
                s.hidden = true;
            }
            // `Star.cs:181-184`: `if (Main.starGame && position.Length() > 99999f)`
            // `hidden = true;` — the starGame-only retire arm.
            if star_game && (s.x * s.x + s.y * s.y).sqrt() > 99999.0 {
                s.hidden = true;
            }
            s.twinkle += s.twinkle_speed * 3.0;
            if s.twinkle > 1.0 {
                s.twinkle = 1.0;
                s.twinkle_speed *= -1.0;
            } else if (s.twinkle as f64) < 0.6 {
                s.twinkle = 0.6;
                s.twinkle_speed *= -1.0;
            }
            s.rotation += 0.5;
            if (s.rotation as f64) > 6.28 {
                s.rotation -= 6.28;
            }
            if s.rotation < 0.0 {
                s.rotation += 6.28;
            }
            return;
        }
        if s.fade_in > 0.0 {
            s.fade_in -= 6.1728395E-05 * day_rate as f32 * 10.0;
            if s.fade_in < 0.0 {
                s.fade_in = 0.0;
            }
        }
        s.twinkle += s.twinkle_speed;
        if s.twinkle > 1.0 {
            s.twinkle = 1.0;
            s.twinkle_speed *= -1.0;
        } else if (s.twinkle as f64) < 0.6 {
            s.twinkle = 0.6;
            s.twinkle_speed *= -1.0;
        }
        s.rotation += s.rotation_speed;
        if (s.rotation as f64) > 6.28 {
            s.rotation -= 6.28;
        }
        if s.rotation < 0.0 {
            s.rotation += 6.28;
        }
    }

    /// `Star.UpdateStars` (`Star.cs:239-320`), called once per tick from
    /// `Main.cs:17253` (the surface gate is the caller's). The C# opens with
    /// `if (Main.onlyDrawFancyUI) return;` (`Star.cs:241-244`); that flag is
    /// set ONLY by `UIWorldGenDebug.showMap` (`UIWorldGenDebug.cs:1433`/
    /// `:1470`), which is unported, so `Main.onlyDrawFancyUI` stays
    /// permanently false in the port and the early return is a no-op
    /// (c2348, documented deviation). The noon
    /// respawn scan (`:247-256`) runs while `dayCheck` is false — which
    /// the decompile never sets true, so every day tick past 27000
    /// respawns the hidden slots (the verbatim quirk). The secret-seed
    /// menu gravity block (`:261-316`) needs `gameMenu && generatingWorld`
    /// — unreachable in the port's frame loop, documented out.
    pub fn update_stars(
        &mut self,
        day_time: bool,
        time: f64,
        day_rate: i32,
        star_game: bool,
    ) {
        if !day_time {
            self.day_check = false;
        } else if !self.day_check && time >= 27000.0 {
            for i in 0..self.stars.len() {
                if self.stars[i].hidden {
                    self.spawn_stars(Some(i));
                }
            }
        }
        for s in &mut self.stars {
            Self::update_star(s, day_rate, star_game);
        }
    }
}

// ---------------------------------------------------------------------------
// Witnesses — WRITTEN NOT RUN (code-only lane). Expectations hand-derived
// from the cited C#; run with `cargo test -p tr-app star_field`.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_count_and_recipe_are_reproducible() {
        // `Star.cs:89`: 200..400 stars; the port's pinned streams make two
        // fields off one seed identical.
        let a = StarField::new(0xDEAD_BEEF);
        let b = StarField::new(0xDEAD_BEEF);
        assert!((200..400).contains(&a.stars.len()));
        assert_eq!(a.stars.len(), b.stars.len());
        for (sa, sb) in a.stars.iter().zip(b.stars.iter()) {
            assert_eq!(sa.x, sb.x);
            assert_eq!(sa.tex, sb.tex);
            assert!((0.42..1.56).contains(&sa.scale)); // 70..129 × 0.006, ×2 rare
            // `Next(60, 101) * 0.01f`: the f32 product of 60 is
            // 0.59999996, a hair under the nominal 0.6 rail.
            assert!((0.599..=1.0).contains(&sa.twinkle), "twinkle {}", sa.twinkle);
        }
    }

    #[test]
    fn twinkle_bounces_at_the_rails() {
        // `Star.cs:215-225`: +speed per tick; >1 clamps to 1 and flips the
        // speed; <0.6 clamps to 0.6 and flips.
        let mut s = Star { twinkle: 0.99, twinkle_speed: 0.05, ..Default::default() };
        StarField::update_star(&mut s, 1, false);
        assert_eq!(s.twinkle, 1.0);
        assert_eq!(s.twinkle_speed, -0.05);
        StarField::update_star(&mut s, 1, false);
        assert!((s.twinkle - 0.95).abs() < 1e-6);
        s.twinkle = 0.61;
        StarField::update_star(&mut s, 1, false);
        assert_eq!(s.twinkle, 0.6);
        assert_eq!(s.twinkle_speed, 0.05);
    }

    #[test]
    fn falling_star_integrates_and_retires_below_1500() {
        // `Star.cs:173-180`: position += fallSpeed * (dayRate + 99) / 100;
        // y > 1500 hides. At dayRate 1 the factor is exactly 1.
        let mut s = Star {
            falling: true,
            y: 1499.0,
            fall_speed_y: 7.0,
            fall_speed_x: -2.0,
            twinkle: 0.8,
            twinkle_speed: 0.01,
            ..Default::default()
        };
        StarField::update_star(&mut s, 1, false);
        assert_eq!(s.y, 1506.0);
        assert!(s.hidden);
        assert_eq!(s.fall_time, 1);
        // The falling twinkle runs at 3× speed (`:185`).
        assert!((s.twinkle - 0.83).abs() < 1e-6);
        // The rotation advances 0.5 per tick (`:196`), not rotationSpeed.
        assert_eq!(s.rotation, 0.5);
    }

    #[test]
    fn falling_star_keeps_fade_in_until_draw_and_star_game_retires_past_99999() {
        // `Star.cs:181-184`: `starGame && position.Length() > 99999` hides;
        // `Star.cs:207`'s falling branch returns before the fadeIn decay and
        // `fadeIn = 0f` lives in DrawStar's falling arm (`Main.cs:64858`), so
        // the sim tick must leave `fade_in` for the draw's brightness gate.
        let mut s = Star {
            falling: true,
            x: 100000.0,
            fade_in: 1.0,
            twinkle: 0.8,
            ..Default::default()
        };
        StarField::update_star(&mut s, 1, false);
        assert!(!s.hidden);
        assert_eq!(s.fade_in, 1.0);
        let mut s2 = Star { falling: true, x: 100000.0, ..Default::default() };
        StarField::update_star(&mut s2, 1, true);
        assert!(s2.hidden);
    }

    #[test]
    fn fade_in_decays_at_the_cadence() {
        // `Star.cs:207-214`: −6.1728395E-05 * dayRate * 10 per tick.
        let mut s = Star { fade_in: 1.0, twinkle: 0.8, ..Default::default() };
        StarField::update_star(&mut s, 1, false);
        assert!((s.fade_in - (1.0 - 6.1728395E-05 * 10.0)).abs() < 1e-9);
    }

    #[test]
    fn star_fall_picks_the_nearest_live_star() {
        // `Star.cs:62-84`: the design-space X = positionX / rightWorld *
        // 1920; the nearest non-hidden non-falling star falls.
        let mut f = StarField::new(7);
        f.stars = vec![
            Star { x: 100.0, ..Default::default() },
            Star { x: 900.0, ..Default::default() },
            Star { x: 950.0, hidden: true, ..Default::default() },
        ];
        // rightWorld 19200 → target = 9600/19200*1920 = 960 → slot 1
        // (the hidden 950 is skipped).
        let mut rng = tr_core::UnifiedRandom::new(3);
        f.star_fall(9600.0, 19200.0, &mut rng, false, false);
        assert!(!f.stars[0].falling);
        assert!(f.stars[1].falling);
        assert!(!f.stars[2].falling);
        // Fall's rolls: Y in 7..=10, X in −4..=4 (`Star.cs:166-167`,
        // Next(700,1001)×0.01 / Next(-400,401)×0.01).
        assert!((7.0..=10.0).contains(&f.stars[1].fall_speed_y));
        assert!((-4.0..=4.0).contains(&f.stars[1].fall_speed_x));
    }

    #[test]
    fn secret_seeds_block_the_fall() {
        // `Star.cs:162`: `!anySecretSeedIsActive || starGame` — a secret seed
        // without starGame skips the Fall body.
        let mut f = StarField::new(7);
        f.stars = vec![Star { x: 100.0, ..Default::default() }];
        let mut rng = tr_core::UnifiedRandom::new(3);
        f.star_fall(1000.0, 19200.0, &mut rng, true, false);
        assert!(!f.stars[0].falling);
    }

    #[test]
    fn a10_0033_star_game_reopens_star_fall_on_secret_seed() {
        // A10-0033 / `Star.cs:162`: `!anySecretSeedIsActive || Main.starGame`.
        // An Everything/Zenith world (secret seed active + starGame) still
        // runs Fall's body and rolls both speeds.
        let mut f = StarField::new(7);
        f.stars = vec![Star { x: 100.0, ..Default::default() }];
        let mut rng = tr_core::UnifiedRandom::new(3);
        f.star_fall(1000.0, 19200.0, &mut rng, true, true);
        assert!(f.stars[0].falling);
        assert_eq!(f.stars[0].fall_time, 0);
        assert!((7.0..=10.0).contains(&f.stars[0].fall_speed_y));
        assert!((-4.0..=4.0).contains(&f.stars[0].fall_speed_x));
    }

    #[test]
    fn noon_respawn_scan_replaces_hidden_slots() {
        // `Star.cs:247-256`: dayCheck never sets true in the decompile, so
        // every day tick past 27000 respawns hidden slots with fadeIn 1.
        let mut f = StarField::new(11);
        let n = f.stars.len();
        f.stars[3].hidden = true;
        f.update_stars(true, 27000.0, 1, false);
        assert!(!f.stars[3].hidden);
        // The respawn sets fadeIn 1, then the SAME call's twinkle walk decays
        // it one tick (`Star.cs:207-214`): 1 - 6.1728395E-05*1*10.
        assert!((f.stars[3].fade_in - (1.0 - 6.1728395E-05 * 10.0)).abs() < 1e-9);
        assert_eq!(f.stars.len(), n);
        // Night resets dayCheck and runs no respawn.
        f.stars[4].hidden = true;
        f.update_stars(false, 10000.0, 1, false);
        assert!(f.stars[4].hidden);
    }
}
