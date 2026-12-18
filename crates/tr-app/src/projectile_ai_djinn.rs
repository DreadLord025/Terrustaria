//! W4-f42 (sandstorm second half) — the Desert Djinn's curse projectile.
//!
//! `ProjectileID.DesertDjinnCurse` (596): the Djinn's `% 30` volley
//! (`NPC.cs:21117-21162`) spawns it at a searched tile centre with
//! `ai0 = this.target`; the flight is `AI()`'s aiStyle-107 arm
//! (`Projectile.cs:33553-33678`, the 596 branch `:33582-33651` + the shared
//! homing tail `:33653-33677`), and the death burst is `Kill()`'s 596 arm
//! (`Projectile.cs:72470-72501`).
//!
//! Port notes (the projectile-arm dust convention, `projectile_ai026_a`
//! module doc): the dust VISUALS and their pool-gated `NewDust` internals
//! were skipped in the first landing — the projectile update held no
//! `DustPool` — but the live aiStyle-107 body now owns a `DustPool` (the
//! 596 orbit ring + flash internals); every EXPLICIT arm-level `Main.rand`
//! draw stays on the caller's `UpdateProjectiles` stream in the C#'s order:
//! * the three `Next(3)` orbit gates (`:33619`) — a non-zero roll RETURNS
//!   from the whole AI (the homing tail included), so the gates are
//!   behaviour, not just census;
//! * the `timeLeft < 4` burst's ten `SelectRandom(27, 6)` picks
//!   (`:33644`, one `Next(2)` each — `Utils.cs:2459-2462`);
//! * the Kill arm's `RotatedByRandom(π)` pairs (two `NextDouble` each,
//!   `Utils.cs:1697-1700`) + the first two loops' radius `NextDouble`
//!   (`:72486`/`:72491`; the third loop `:72498` has NO radius draw) —
//!   each loop iteration's `Dust.NewDust(…, 60, 60, …)` internals come
//!   FIRST (`Dust.cs:177-197`, six draws, the projection-arm
//!   `new_dust_60_box`).
//!
//! c1928 KNOWN DEVIATION (cross-file BLOCKED): `curse_kill_draws` spends
//! the six internals unconditionally. In C# `Dust.NewDust` (`Dust.cs:76-256`)
//! can return 6000 BEFORE any internal draw: the menu/paused/generating
//! guards (`:78-93`), the off-screen cull (`:102-108`) and the pool-pressure
//! bands (`:121-155`). The Kill site `projectile.rs::djinn_curse_kill`
//! (`:37870-37893`) only threads `rng`; fixing it needs `world` +
//! `DustPool` + `SpawnCtx` passed from `update_dust` (`projectile.rs:41426`)
//! into `curse_kill_draws`, which then must call `DustPool::new_dust`
//! (types 31/27 are not ChildSafety-dangerous and have no per-type tweak,
//! so the pool adds exactly guards -> cull -> pressure bands -> 6 internals).
//!
//! `num805 = ai[1] / 180f * 2π` (`:33616`) is computed and never read in
//! the 596 branch — dead, dropped with this citation.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::player::Player;
use crate::projectile::{DESERT_DJINN_CURSE, Projectile};

/// `AI()`'s aiStyle-107 arm for the 596 curse (`Projectile.cs:33582-33677`),
/// one sub-step. `player` is the session player (the C# reads
/// `Main.player[(int)ai[0]]`; the port's single player is slot 0 — any
/// other index reads an inactive slot, the orphan branch, the
/// `ai_sharknado_bolt` single-player fold).
///
/// B2 confirm (review P2): TEST-ONLY adapter. The live path is the
/// dispatch-110 arm → [`Projectile::ai_djinn_curse`] →
/// `projectile_ai_101_110::ai_nebula_sphere`; this shim exists so the
/// module's witnesses keep exercising the real draw order. It is
/// `#[cfg(test)]` so no production build carries the scratch pool, and
/// the pool is sized for the arm's ≤13 live bodies instead of
/// `Main.dust`'s 6001.
#[cfg(test)]
pub fn curse_ai(p: &mut Projectile, world: &World, player: Option<&Player>, rng: &mut dyn DropRng) {
    if p.kind != DESERT_DJINN_CURSE {
        return;
    }
    // ONE aiStyle-107 machine: the live body is `Projectile::ai_djinn_curse`
    // (the dispatch arm). This entry point delegates with a scratch dust
    // pool, so the RNG order (gates + NewDust internals) is the live one,
    // not a second copy.
    let mut dust = tr_core::particles::DustPool::with_slots(64);
    let ctx = tr_core::particles::SpawnCtx {
        game_menu: false,
        game_paused: false,
        generating: false,
        screen_position: Vec2::ZERO,
        screen_size: Vec2::new(world.width as f32 * 16.0, world.height as f32 * 16.0),
        max_dust_to_draw: 6000,
    };
    p.ai_djinn_curse(world, player, rng, &mut dust, &ctx);
}

/// `Kill()`'s 596 arm (`Projectile.cs:72470-72501`): the 60×60 recentre +
/// damage 30/22 (the caller applies the boxed player hit and the Item14
/// cue), then the three dust loops' draw census — each iteration opens with
/// its `Dust.NewDust(position, 60, 60, …)` (`:73795`/`:73800`/`:73808`),
/// whose internals spend six `Main.rand` draws (`Dust.cs:177-197`), and
/// only then the `RotatedByRandom(π)` pairs. Census: 4×9 + 20×9 + 10×8 =
/// 296 draws (the six NewDust internals + two `RotatedByRandom` rolls per
/// iteration + the first two loops' radius roll; the third loop's placement
/// `UnitX.RotatedByRandom(π).RotatedBy(velocity.ToRotation()) * width/2`
/// carries no radius draw). The dust bodies are the module-doc skip.
///
/// c1928 DEVIATION: no `SpawnCtx`/pool is threaded here, so the guards,
/// off-screen cull and pressure bands of `Dust.NewDust` (`Dust.cs:78-108`,
/// `:121-155`) are skipped and the six internals always draw (the C# call
/// sites are `:73795`/`:73800`/`:73808`).
pub fn curse_kill_draws(rng: &mut dyn DropRng) {
    // `:72483-72487` — the four alpha-100 scale-1.5 dust-31s.
    for _ in 0..4 {
        new_dust_60_box(rng);
        let _ = rng.next_double(); // RotatedByRandom's first roll
        let _ = rng.next_double(); // …second roll
        let _ = rng.next_double(); // `NextDouble() * width / 2` radius
    }
    // `:72488-72494` — the twenty noGravity scale-2.5 dust-27s (×2 vel).
    for _ in 0..20 {
        new_dust_60_box(rng);
        let _ = rng.next_double();
        let _ = rng.next_double();
        let _ = rng.next_double();
    }
    // `:72495-72501` — the ten noGravity scale-1.5 dust-31s (×2 vel), the
    // velocity-rotated ring — two rolls each, NO radius draw.
    for _ in 0..10 {
        new_dust_60_box(rng);
        let _ = rng.next_double();
        let _ = rng.next_double();
    }
}

/// The six `Main.rand` internals a `Dust.NewDust(position, 60, 60, type, …)`
/// spends (`Dust.cs:177`/`178`/`179`/`180`/`182`/`197`, the
/// `DustPool::new_dust` port order): position X/Y `Next(60 - 4)`, velocity
/// X/Y `Next(-20, 21)`, frame.Y `Next(3)`, scale `Next(-20, 21)`. Types
/// 31/27 are not `ChildSafety.DangerousDust` (`Disabled` anyway), so no
/// extra redraw. c1928: these are the bare internals only — the
/// `Dust.NewDust` guards (`:78-101`), the off-screen cull (`:102-108`) and
/// the pool-pressure bands (`:121-155`) are NOT applied here (no ctx/pool;
/// cross-file blocked, see the module doc).
fn new_dust_60_box(rng: &mut dyn DropRng) {
    let _ = rng.next_max(56); // position.X — `Next(width - 4)`, width 60
    let _ = rng.next_max(56); // position.Y — `Next(height - 4)`, height 60
    let _ = rng.next_range(-20, 21); // velocity.X
    let _ = rng.next_range(-20, 21); // velocity.Y
    let _ = rng.next_max(3); // frame.Y
    let _ = rng.next_range(-20, 21); // scale
}

/// The Kill arm's resize + damage (`Projectile.cs:72472-72480`): the
/// 60×60 recentre keeps the old centre, damage 30 (expert 22). The
/// caller runs the boxed `Damage()` hit afterwards.
pub fn curse_kill_resize(p: &mut Projectile, expert: bool) {
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    p.w = 60.0;
    p.h = 60.0;
    p.pos = center - Vec2::splat(30.0);
    p.damage = if expert { 22 } else { 30 };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::ProjectilePool;
    use tr_core::UnifiedRandom;

    fn air() -> World {
        World::new("curse".into(), 200, 120)
    }

    fn curse(pool: &mut ProjectilePool, x: f32, y: f32, target: f32) -> usize {
        // The Djinn's call site (`NPC.cs:21155`): damage 0, knockback 1,
        // ai0 = the NPC's target; the hostile seam folds the owner to 255.
        pool.spawn_hostile_ai(
            DESERT_DJINN_CURSE,
            Vec2::new(x - 4.0, y - 4.0),
            Vec2::ZERO,
            0,
            1.0,
            target,
            0.0,
        )
        .unwrap()
    }

    /// A seed whose three 596 orbit gates all pass on the LIVE draw
    /// pattern. Since the 107 dedup the gates are interleaved with each
    /// taken dust's six `NewDust` internals (`proj_trail_dust::trail_596`
    /// `:1318-1332` + `Dust.cs:170-190`), so the gate sits at draws
    /// 0/7/14 and three *consecutive* `Next(3)` rolls are the wrong
    /// predicate (that was the pre-dedup shape; it returns seeds whose
    /// second gate is non-zero and the three homing/flash witnesses then
    /// never reach the tail). This replays the arm exactly —
    /// `gate, 6 draws, gate, 6 draws, gate` — on a type-27 dust (no
    /// ChildSafety, no per-type chain; the first slots sit under every
    /// pressure band). Found by search — the witness pins the gate
    /// semantics, not a magic seed.
    fn passing_seed() -> i32 {
        for seed in 1..100_000 {
            let mut r = UnifiedRandom::new(seed);
            let mut passed = true;
            for _ in 0..3 {
                if r.next_range(0, 3) != 0 {
                    passed = false;
                    break;
                }
                // The type-27 `Dust.NewDust` internals in port order:
                // pos.X/pos.Y (`Next(1)`), vel.X/vel.Y (`Next(-20,21)`),
                // frame.Y (`Next(3)`), scale (`Next(-20,21)`) — one
                // `Sample()` each.
                r.next_range(0, 1);
                r.next_range(0, 1);
                r.next_range(-20, 21);
                r.next_range(-20, 21);
                r.next_range(0, 3);
                r.next_range(-20, 21);
            }
            if passed {
                return seed;
            }
        }
        panic!("no passing seed");
    }

    /// A seed whose FIRST `Next(3)` roll is non-zero (the early return).
    fn failing_seed() -> i32 {
        for seed in 1..10000 {
            let mut r = UnifiedRandom::new(seed);
            if r.next_range(0, 3) != 0 {
                return seed;
            }
        }
        panic!("no failing seed");
    }

    #[test]
    fn the_curse_row_is_the_csharp_setdefaults() {
        // `Projectile.cs:6450-6460`.
        let d = crate::projectile::proj_data(DESERT_DJINN_CURSE).unwrap();
        assert_eq!((d.w, d.h), (8.0, 8.0));
        assert_eq!(d.ai_style, 107);
        assert_eq!(d.time_left, 180);
        assert_eq!(d.alpha, 255);
        assert!(d.ignore_water);
        assert!(!d.tile_collide);
        assert_eq!(d.penetrate, 1);
    }

    #[test]
    fn the_alpha_fades_25_per_tick_and_the_frame_cycles_at_5() {
        let w = air();
        let mut pool = ProjectilePool::new();
        let i = curse(&mut pool, 1600.0, 800.0, 0.0);
        let mut rng = UnifiedRandom::new(passing_seed());
        let pl = Player::spawn(&w);
        // Tick 1: alpha 255 → 230, frameCounter 1.
        curse_ai(&mut pool.slots_mut()[i], &w, Some(&pl), &mut rng);
        assert_eq!(pool.slots()[i].alpha, 230);
        assert_eq!(pool.slots()[i].frame_counter, 1);
        // `++frameCounter > 4` wraps when the counter reaches 5 (tick 5
        // wraps to 0, frame 1), then tick 6 re-increments to 1 — the 6-tick
        // state is (counter 1, frame 1).
        for _ in 0..5 {
            let mut r = UnifiedRandom::new(passing_seed());
            curse_ai(&mut pool.slots_mut()[i], &w, Some(&pl), &mut r);
        }
        assert_eq!(pool.slots()[i].frame_counter, 1, "the tick that pushes 5 wraps (++counter > 4), the next re-increments");
        assert_eq!(pool.slots()[i].frame, 1);
        assert_eq!(pool.slots()[i].alpha, 230 - 25 * 5);
    }

    #[test]
    fn a_nonzero_gate_roll_returns_before_the_homing_tail() {
        // `:33619-33622` — the early `return` skips the homing blend.
        let w = air();
        let mut pool = ProjectilePool::new();
        // Far from the player: a passing tick would blend the velocity.
        let i = curse(&mut pool, 1600.0, 800.0, 0.0);
        let mut pl = Player::spawn(&w);
        pl.x = 100.0;
        pl.y = 100.0;
        let mut rng = UnifiedRandom::new(failing_seed());
        curse_ai(&mut pool.slots_mut()[i], &w, Some(&pl), &mut rng);
        assert_eq!(pool.slots()[i].vel, Vec2::ZERO, "the gate returned early");
        // The spin counter still advanced (it precedes the gates).
        assert_eq!(pool.slots()[i].ai[1], 1.0);
    }

    #[test]
    fn the_homing_blends_nine_parts_inertia_one_part_thrust() {
        // `:33656-33664` — outside 40 px the velocity lerps 9/10 + 1/10.
        let w = air();
        let mut pool = ProjectilePool::new();
        let i = curse(&mut pool, 1600.0, 800.0, 0.0);
        let mut pl = Player::spawn(&w);
        pl.x = 100.0;
        pl.y = 800.0 - 21.0; // the player centre sits left of the curse
        let mut rng = UnifiedRandom::new(passing_seed());
        curse_ai(&mut pool.slots_mut()[i], &w, Some(&pl), &mut rng);
        let p = &pool.slots()[i];
        let center = Vec2::new(p.pos.x + 4.0, p.pos.y + 4.0);
        let (pcx, pcy) = pl.center();
        let dir = (Vec2::new(pcx, pcy) - center).normalize();
        assert_eq!(p.vel, dir * 7.5 / 10.0);
    }

    #[test]
    fn the_orphan_caps_the_life_and_latches_ai0() {
        // `:33666-33677` — no live target: timeLeft caps at 30, ai[0] −1.
        let w = air();
        let mut pool = ProjectilePool::new();
        let i = curse(&mut pool, 1600.0, 800.0, 3.0); // target slot 3: inactive
        let mut rng = UnifiedRandom::new(passing_seed());
        let pl = Player::spawn(&w);
        curse_ai(&mut pool.slots_mut()[i], &w, Some(&pl), &mut rng);
        assert_eq!(pool.slots()[i].time_left, 30);
        assert_eq!(pool.slots()[i].ai[0], -1.0);
        assert!(pool.slots()[i].net_update);
    }

    #[test]
    fn the_last_ticks_arm_the_60_box_and_the_expert_damage() {
        // `:33631-33641` — timeLeft < 4: the recentred 60×60 box, damage
        // 30 classic / 22 expert, ten Next(2) picks.
        let w = air();
        let mut pool = ProjectilePool::new();
        let i = curse(&mut pool, 1600.0, 800.0, 0.0);
        pool.slots_mut()[i].time_left = 3;
        let mut pl = Player::spawn(&w);
        let mut rng = UnifiedRandom::new(passing_seed());
        curse_ai(&mut pool.slots_mut()[i], &w, Some(&pl), &mut rng);
        let p = &pool.slots()[i];
        assert_eq!((p.w, p.h), (60.0, 60.0));
        assert_eq!(p.pos, Vec2::new(1600.0 - 30.0, 800.0 - 30.0));
        assert_eq!(p.damage, 30);
        // Expert: 22.
        let j = curse(&mut pool, 1600.0, 800.0, 0.0);
        pool.slots_mut()[j].time_left = 3;
        pl.buffs.expert_mode = true;
        let mut rng = UnifiedRandom::new(passing_seed());
        curse_ai(&mut pool.slots_mut()[j], &w, Some(&pl), &mut rng);
        assert_eq!(pool.slots()[j].damage, 22);
    }

    #[test]
    fn the_kill_census_is_296_double_draws() {
        // `:72483-72501` — 4×9 + 20×9 + 10×8 = 296 draws: each iteration's
        // six `Dust.NewDust` internals (`Dust.cs:177-197`) + its two
        // `RotatedByRandom` rolls (+ the first two loops' radius roll).
        let mut a = UnifiedRandom::new(7);
        let mut b = UnifiedRandom::new(7);
        curse_kill_draws(&mut a);
        for _ in 0..296 {
            let _ = b.next_double();
        }
        // The streams agree iff the census consumed exactly 296 draws.
        assert_eq!(a.next_double(), b.next_double());
    }

    #[test]
    fn the_kill_resize_recentres_the_60_box() {
        let mut pool = ProjectilePool::new();
        let i = curse(&mut pool, 1600.0, 800.0, 0.0);
        curse_kill_resize(&mut pool.slots_mut()[i], false);
        let p = &pool.slots()[i];
        assert_eq!((p.w, p.h), (60.0, 60.0));
        assert_eq!(p.pos, Vec2::new(1570.0, 770.0));
        assert_eq!(p.damage, 30);
    }
}
