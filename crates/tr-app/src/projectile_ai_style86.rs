//! W4-d9 aiStyle 86 — the CultistBossIceMist 464 (`AI()`'s inline arm
//! `Projectile.cs:32337-32412`). Census: aiStyles 82/83/84/85/88 were armed
//! on main; 86 was a gap (the row + id landed with the W4-d9 census commit).
//!
//! Two forms, split on `ai[1]`:
//! * `ai[1] == 1` the rotating spawner (`:32345-32376`): the alpha ramp
//!   (−10/tick to 130, +10/tick after), the 150-tick kill, the 30-tick child
//!   464 spawn (the mist form, `ai0=0, ai1=0`) at the rotation's unit vector,
//!   and the `PI/30` rotation step. The C# `return`s before any movement —
//!   The spawner FLIES: the C# `return` leaves only `AI()`, and `Update`
//!   still runs `HandleMovement` (the port's `kill_step`); it spawns with
//!   speed 4 (NPC.cs:64913-64914).
//! * else the six-spoke expanding mist (`:32377-32411`): the position
//!   unwinds (`position -= velocity`), the alpha ramp (−40/tick to 40,
//!   +3/tick after), the 45-tick kill, and the six spokes' dust at the
//!   `(0,-720).RotatedBy(velocity.ToRotation()) * (ai[0]%45/45)` offset.
//!
//! The first-tick sound latch (`:32339-32343`, Item120) rides `wants_sound`
//! (the pool drains it on the `UpdateProjectiles` stream).
//!
//! The six-spoke hitbox is `Colliding`'s 464 arm (`:16115-16130`): six 30×30
//! boxes around the centre at the expanding spoke offsets, OR'd with the
//! base-rect test (`:15902-15906`). The spawner form falls through to the base
//! rect only.
//!
//! Movement: the mist form's `position -= velocity` inside the AI cancels
//! the dispatch's `kill_step` `position += velocity` (the C# `UpdatePosition`
//! `:20466` adds it back — net zero, the mist hangs at its spawn point while
//! the spokes expand). The spawner form returns from `AI()` before its own
//! `position -= velocity`, but still takes the dispatch's `kill_step`
//! `position += velocity` (the C# `Update` keeps running after the `:32375`
//! `return`, `:16785` -> `:17025`/`:19878` -> `:20466`), so it flies.
//!
//! RNG contract (the `UpdateProjectiles` stream): the mist's per-spoke dust
//! draws `RandomVector2(-8,8)` (two NextDouble) + the `NewDust` body (six
//! range draws) ×2 dusts ×6 spokes = 24 NextDouble + 72 range draws per tick
//! (`:32408`, `Utils.cs:2591-2594`, `Dust.cs:177-182`, `:197`). Dust-only,
//! consumed in order. The spawner form draws nothing.
//!
//! W4-d9: the witness tests below run with the module (it is wired through
//! `projectile.rs`'s aiStyle-86 dispatch).

#![allow(dead_code)] // W4-d9 module; wired via projectile.rs's aiStyle-86 dispatch

use std::f32::consts::PI;

use glam::Vec2;
use tr_core::loot::DropRng;

use crate::projectile::{Projectile, CULTIST_BOSS_ICE_MIST};

/// `Kill()` (`Projectile.cs:71767-71785`) — the sibling-module deactivation
/// (the `projectile_ai_spear` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `Entity.Center` for the pool's slots (`pos + size/2`).
fn center(p: &Projectile) -> Vec2 {
    Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5)
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`) — the
/// `npc_transform_visuals.rs::new_dust_draws` shape. `Width`/`Height` clamp to
/// ≥ 5 (`Dust.cs:160-169`); `ChildSafety.Disabled` is true
/// (`ChildSafety.cs:33`), so the dangerous-dust re-roll draws nothing. The
/// pool-pressure band rolls (`Dust.cs:121-155`) are not modelled (the
/// documented pool assumption).
fn new_dust_draws(rng: &mut dyn DropRng, width: i32, height: i32) {
    let w = width.max(5);
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // `:177` position.X
    let _ = rng.next_max(h - 4); // `:178` position.Y
    let _ = rng.next_range(-20, 21); // `:179` velocity.X
    let _ = rng.next_range(-20, 21); // `:180` velocity.Y
    let _ = rng.next_max(3); // `:182` frame.Y
    let _ = rng.next_range(-20, 21); // `:197` scale
}

/// `AI()`'s aiStyle-86 arm (`Projectile.cs:32337-32412`). The child 464
/// spawn rides `p.wants_dart_spawns` (the pool resolves it after the
/// sub-steps). Returns true when the arm ran the spawner form; the bool is
/// informational only — the dispatch always runs the movement step (the C#
/// `return` at `:32375` leaves only `AI()`, `Update` still runs
/// `HandleMovement`). `hostile_local` is the pool's `!is_client()` authority
/// flag: the child spawn mirrors the C# `Main.netMode != 1` gate.
pub(crate) fn ai_ice_mist(p: &mut Projectile, rng: &mut dyn DropRng, hostile_local: bool) -> bool {
    // `:32339-32343` — the first-tick sound latch (Item120, style 2).
    if p.local_ai[1] == 0.0 {
        p.local_ai[1] = 1.0;
        p.wants_sound = Some((2, 120, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    p.ai[0] += 1.0;
    if p.ai[1] == 1.0 {
        // `:32345-32376` — the rotating spawner.
        if p.ai[0] >= 130.0 {
            p.alpha += 10;
        } else {
            p.alpha -= 10;
        }
        p.alpha = p.alpha.clamp(0, 255);
        if p.ai[0] >= 150.0 {
            kill(p);
            return true;
        }
        // `:32368-32372` — the 30-tick child 464 (ai0=0, ai1=0: the mist
        // form). The C# spawns at the centre with the rotation's unit
        // vector; NewProjectile re-centres the box (`:10943-10944`), so the
        // spawn site subtracts the 60×60 child's half-box. The C# gate is
        // `ai[0] % 30 == 0 && Main.netMode != 1`, realised here by the pool's
        // `!is_client()` authority flag (`hostile_local`).
        if p.ai[0] % 30.0 == 0.0 && hostile_local {
            // `rotation.ToRotationVector2()` (`:32370`): double
            // `Math.Cos`/`Math.Sin` cast to f32 (`Utils.cs:1721-1724` seam).
            let dir = Vec2::new((p.rot as f64).cos() as f32, (p.rot as f64).sin() as f32);
            let c = center(p);
            p.wants_dart_spawns.push((
                CULTIST_BOSS_ICE_MIST,
                c.x - 30.0,
                c.y - 30.0,
                dir.x,
                dir.y,
                p.damage,
                p.knock_back,
                0.0,
                0.0,
                0,
                0.0,
            ));
        }
        p.rot += PI / 30.0;
        // `:32374` — the light (skipped: the ProjLight seam owns lights).
        return true;
    }
    // `:32377-32411` — the six-spoke expanding mist.
    p.pos -= p.vel;
    if p.ai[0] >= 40.0 {
        p.alpha += 3;
    } else {
        p.alpha -= 40;
    }
    p.alpha = p.alpha.clamp(0, 255);
    if p.ai[0] >= 45.0 {
        kill(p);
        return false;
    }
    // `:32399-32411` — the six-spoke dust now spawns through the ProjDust
    // seam in the dispatch (`projectile_dust::style86_ice_mist_ring_464`:
    // 6 spokes x 2 type-197 noGravity dusts at spoke + RandomVector2(-8,8)/2,
    // alpha 100, Color.Transparent), so the `Dust.NewDust` early-out gates
    // apply to the stream exactly as in C#.
    let _ = rng;
    false
}

/// `Colliding`'s type-464 arm (`Projectile.cs:16115-16130`): the mist form
/// (`ai[1] != 1`) hits via six 30×30 boxes around the centre at the
/// expanding spoke offsets. Returns true when any spoke overlaps the
/// target rect. The spawner form falls through to the base-rect test.
pub(crate) fn ice_mist_colliding(p: &Projectile, target: tr_core::whip::Rect) -> bool {
    if p.kind != CULTIST_BOSS_ICE_MIST || p.ai[1] == 1.0 {
        return false;
    }
    // `:32399-32404` — `velocity.ToRotation()` is double `Math.Atan2` cast
    // to f32 (`Utils.cs:1721-1724`); `RotatedBy` is double cos/sin cast to
    // f32 (`Utils.cs:1744-1747`, `bow_launch::rotated_by`).
    let spinningpoint = crate::bow_launch::rotated_by(
        Vec2::new(0.0, -720.0),
        (p.vel.y as f64).atan2(p.vel.x as f64) as f32 as f64,
    ) * (p.ai[0] % 45.0 / 45.0);
    let c = center(p);
    for num43 in 0..6 {
        let num44 = num43 as f32 * (PI * 2.0) / 6.0;
        let sc = c + crate::bow_launch::rotated_by(spinningpoint, num44 as f64);
        // Utils.CenteredRectangle(sc, (30,30)) (`Utils.cs:961-964`).
        let attacker = tr_core::whip::Rect::new(
            (sc.x - 15.0) as i32,
            (sc.y - 15.0) as i32,
            30,
            30,
        );
        if attacker.intersects(target) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{proj_data, ProjectilePool, FlailInputs, YoyoInputs};
    use tr_core::{World, TILE_PX};

    struct Recorder {
        floats: usize,
    }
    impl DropRng for Recorder {
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            1
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.5
        }
    }

    fn world() -> World {
        World::new("t".into(), 512, 256)
    }

    fn proj(vx: f32, vy: f32) -> Projectile {
        let d = proj_data(CULTIST_BOSS_ICE_MIST).expect("the 464 row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = CULTIST_BOSS_ICE_MIST;
        p.owner = 255;
        p.friendly = false;
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::new(vx, vy);
        p.w = d.w;
        p.h = d.h;
        p.damage = 40;
        p.knock_back = 3.0;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.alpha = d.alpha;
        p.tile_collide = d.tile_collide;
        p.ignore_water = d.ignore_water;
        p
    }

    /// The row matches `SetDefaults` verbatim (`Projectile.cs:5388-5398`).
    #[test]
    fn w4_d9_the_ice_mist_row_matches_set_defaults() {
        let d = proj_data(CULTIST_BOSS_ICE_MIST).unwrap();
        assert_eq!((d.w, d.h), (60.0, 60.0));
        assert_eq!(d.ai_style, 86);
        assert!(!d.tile_collide);
        assert_eq!(d.penetrate, -1);
        assert_eq!(d.alpha, 255);
        assert!(d.ignore_water);
        assert_eq!(d.time_left, 3600);
    }

    /// The spawner: the 30-tick child spawn + the 150-tick kill + the sound
    /// latch + the rotation step.
    #[test]
    fn w4_d9_the_ice_mist_spawner() {
        let mut p = proj(0.0, 0.0);
        p.ai[1] = 1.0;
        p.rot = 0.0;
        let mut rng = Recorder { floats: 0 };
        let spawner = ai_ice_mist(&mut p, &mut rng, true);
        assert!(spawner, "the spawner form returns true");
        assert_eq!(p.wants_sound, Some((2, 120, p.pos.x, p.pos.y, 0.0, 1.0)));
        assert!((p.rot - PI / 30.0).abs() < 1e-6, "the rotation step");
        // 30 ticks: one child at ai[0]=30.
        for _ in 0..29 {
            ai_ice_mist(&mut p, &mut rng, true);
        }
        assert_eq!(p.wants_dart_spawns.len(), 1, "the 30-tick child");
        let child = p.wants_dart_spawns[0];
        assert_eq!(child.0, CULTIST_BOSS_ICE_MIST);
        assert_eq!(child.7, 0.0, "the child's ai0");
        assert_eq!(child.8, 0.0, "the child's ai1 (the mist form)");
        assert_eq!(rng.floats, 0, "the spawner draws nothing");
        // To 150: the kill.
        for _ in 0..120 {
            ai_ice_mist(&mut p, &mut rng, true);
        }
        assert!(!p.active, "the spawner dies at 150");
    }

    /// c18660 — the 30-tick child spawn carries the C# `Main.netMode != 1`
    /// guard (`Projectile.cs:32368`): a multiplayer client (`hostile_local ==
    /// false`) ticks the spawner but never pushes the child.
    #[test]
    fn c18660_the_ice_mist_child_spawn_requires_authority() {
        let mut p = proj(0.0, 0.0);
        p.ai[1] = 1.0;
        p.rot = 0.0;
        let mut rng = Recorder { floats: 0 };
        for _ in 0..31 {
            ai_ice_mist(&mut p, &mut rng, false);
        }
        assert!(p.wants_dart_spawns.is_empty(), "a client never spawns the child");
        assert!(p.active, "the client copy still ticks its own alpha/rotation");
    }

    /// The mist form: the position unwinds, the alpha ramps, the 45-tick
    /// kill; the AI arm itself draws nothing (the dust rides ProjDust in the
    /// dispatch — `c18663_the_ice_mist_dust_spawns_and_gates_off_screen`).
    #[test]
    fn w4_d9_the_ice_mist_form() {
        let mut p = proj(2.0, 0.0);
        p.ai[1] = 0.0;
        let before = p.pos;
        let mut rng = Recorder { floats: 0 };
        let spawner = ai_ice_mist(&mut p, &mut rng, true);
        assert!(!spawner, "the mist form returns false");
        assert_eq!(p.pos, before - Vec2::new(2.0, 0.0), "the position unwinds");
        assert_eq!(rng.floats, 0, "the AI arm draws nothing; dust rides ProjDust");
        for _ in 0..44 {
            ai_ice_mist(&mut p, &mut rng, true);
        }
        assert!(!p.active, "the mist dies at 45");
    }

    /// c18663/c18664 — the mist's dust rides the ProjDust seam: 6×2 type-197
    /// noGravity dusts per tick on-screen, and the `Dust.NewDust` early-out
    /// (off-screen cull) skips the six body draws while the two
    /// `RandomVector2` NextDouble argument draws still run.
    #[test]
    fn c18663_the_ice_mist_dust_spawns_and_gates_off_screen() {
        use crate::projectile_dust::ProjDust;
        use tr_core::particles::{DustPool, SpawnCtx};
        let w = world();
        let mut p = proj(2.0, 0.0);
        p.ai[1] = 0.0;
        p.ai[0] = 1.0;
        let on = SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(8192.0, 4096.0),
            max_dust_to_draw: 6000,
            ..SpawnCtx::default()
        };
        let mut pool = DustPool::new();
        let mut rng = Recorder { floats: 0 };
        {
            let mut d = ProjDust { pool: &mut pool, ctx: &on, rng: &mut rng };
            crate::projectile_dust::style86_ice_mist_ring_464(&p, &w, &mut d);
        }
        for i in 0..12 {
            let dust = pool.slot(i);
            assert!(dust.active, "12 dust slots");
            assert_eq!(dust.dust_type, 197);
            assert!(dust.no_gravity);
            assert_eq!(dust.alpha, 100);
        }
        assert!(!pool.slot(12).active, "exactly 12 dusts");
        assert_eq!(rng.floats, 24, "2 NextDouble per dust (the RandomVector2 arg)");

        // Off-screen: NewDust returns 6000 before its six body draws; the
        // argument's two NextDouble per dust still draw.
        let off = SpawnCtx {
            screen_position: Vec2::new(-100000.0, -100000.0),
            ..on
        };
        let mut pool2 = DustPool::new();
        let mut rng2 = Recorder { floats: 0 };
        {
            let mut d = ProjDust { pool: &mut pool2, ctx: &off, rng: &mut rng2 };
            crate::projectile_dust::style86_ice_mist_ring_464(&p, &w, &mut d);
        }
        assert!((0..12).all(|i| !pool2.slot(i).active), "no dust off-screen");
        assert_eq!(rng2.floats, 24, "only the RandomVector2 argument draws");
    }

    /// The mist form's net movement is zero (the AI unwinds, kill_step adds
    /// back — the C# UpdatePosition net).
    #[test]
    fn w4_d9_the_ice_mist_hangs_stationary() {
        let mut p = proj(2.0, 0.0);
        p.ai[1] = 0.0;
        let before = p.pos;
        let mut rng = Recorder { floats: 0 };
        ai_ice_mist(&mut p, &mut rng, true);
        // The dispatch's kill_step (tileCollide false) adds the velocity.
        p.pos += p.vel;
        assert_eq!(p.pos, before, "the mist hangs at its spawn point");
    }

    /// The six-spoke hitbox: a target on a spoke offset hits, the spawner
    /// form falls through.
    #[test]
    fn w4_d9_the_ice_mist_six_spoke_hitbox() {
        let mut p = proj(0.0, 1.0); // velocity down → ToRotation = PI/2
        p.ai[1] = 0.0;
        p.ai[0] = 22.0; // ai[0]%45/45 ≈ 0.489, the spokes ~352 px out
        // A target far from the centre but on a spoke hits.
        let c = center(&p);
        let spinningpoint = crate::bow_launch::rotated_by(
            Vec2::new(0.0, -720.0),
            (p.vel.y as f64).atan2(p.vel.x as f64) as f32 as f64,
        ) * (p.ai[0] % 45.0 / 45.0);
        let spoke0 = c + spinningpoint;
        let target = tr_core::whip::Rect::new(spoke0.x as i32 - 5, spoke0.y as i32 - 5, 10, 10);
        assert!(ice_mist_colliding(&p, target), "a spoke offset hits");
        // The spawner form falls through (no spoke test).
        p.ai[1] = 1.0;
        assert!(!ice_mist_colliding(&p, target));
    }

    /// The pool resolves the spawner's child (the wants_dart_spawns drain).
    #[test]
    fn w4_d9_the_pool_resolves_the_ice_mist_child() {
        let mut pool = ProjectilePool::new();
        let mut w = world();
        let slot = pool
            .spawn_hostile_ai(CULTIST_BOSS_ICE_MIST, Vec2::new(200.0, 200.0), Vec2::ZERO, 40, 3.0, 0.0, 1.0)
            .unwrap();
        let mut rng = Recorder { floats: 0 };
        for _ in 0..30 {
            pool.update(
                &mut w,
                &mut [],
                None,
                None,
                None,
                YoyoInputs::default(),
                FlailInputs::default(),
                &mut rng,
                0,
                true,
            );
        }
        let children: Vec<_> = pool
            .slots()
            .iter()
            .enumerate()
            .filter(|(i, p)| p.active && p.kind == CULTIST_BOSS_ICE_MIST && *i != slot)
            .collect();
        assert_eq!(children.len(), 1, "the spawner's child reached the pool");
    }

    /// P1-1 / P1-2 wiring witnesses. `damage_player` is private, so the
    /// source scan (the `projectile_rope_coil` f7-1 precedent) pins where
    /// the six-spoke hitbox is called and that the spawner keeps movement.
    #[test]
    fn p1_the_spoke_hitbox_and_spawner_movement_are_wired() {
        let src = include_str!("projectile.rs");
        let dp = src
            .find("fn damage_player_in(")
            .expect("the player-contact entry");
        let end = src[dp..]
            .find("\n    fn ")
            .map(|o| dp + o)
            .unwrap_or(src.len());
        assert!(
            src[dp..end].contains("ice_mist_colliding"),
            "the 464 spoke hitbox belongs in damage_player (the 464 is hostile)"
        );
        let at = src
            .find("projectile_ai_style86::ai_ice_mist(")
            .expect("the aiStyle-86 dispatch");
        let tail = &src[at..(at + 900).min(src.len())];
        assert!(
            tail.contains("kill_step"),
            "the spawner form must still run the movement step"
        );
        assert!(
            !tail.contains("if !spawner"),
            "the old `if !spawner` movement gate must be gone"
        );
    }
}
