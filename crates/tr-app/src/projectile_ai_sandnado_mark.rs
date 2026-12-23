//! W4-d13 — `AI()`'s `else if (this.aiStyle == 128)` arm
//! (`Projectile.cs:36691-36802`): the hostile Sandnado's spawn mark (658,
//! `ProjectileID.SandnadoHostileMark`, `ProjectileID.cs:1870`). The
//! `SetDefaults` row is `:7113-7124` (14x14, penetrate 1 — the stock,
//! timeLeft 900, tileCollide false, ignoreWater, alpha 255, hostile). The
//! mark spins up, fades in, spawns the hostile sandnado (657) at tick 60,
//! fades out and dies at tick 120.
//!
//! **RNG census (by construction).** Every `Main.rand` draw this arm makes
//! stays on the stream in the C#'s order, including the two `Dust.NewDust`
//! internal groups: the arm takes the live pool (the aiStyle-127
//! `ai_sandnado_dust` seam) and the emitters
//! `projectile_dust::style128_sandnado_plume_658` /
//! `style128_sandnado_orbits_658` own the bodies. Per tick:
//! * the spawn plume (`localAI[1] < 30`, `:36699-36722`): ONE dust 269 —
//!   `NextFloat` (`:36705`, the lerp amount), `NextFloat` (`:36706`, the X
//!   lerp), then the 269 `NewDust` internals (`:36711`: 7 range draws — the
//!   six default-block rolls plus the per-type `Next(-10, 6)` tweak); then
//!   — only when `vector158.X > -1.2` — `NextFloat` (`:36718`, velocity X),
//!   then `NextFloat` (`:36720`, velocity Y).
//! * the two orbit-dust loops (`:36757-36782`): 2 iterations each, a
//!   `Next(10) == 0` gate per iteration; on a taken gate the 267
//!   `NewDust` internals (`:36762` / `:36775`: 6 range draws — 267 has no
//!   per-type tweak).
//! The tick-60 sandnado spawn (`:36789-36797`) draws NOTHING.
//!
//! Deviations (the standing pool precedents, ANALYSIS): the
//! `SoundID.Item60` cue (`:36697`) rides `wants_sound`; the
//! `Lighting.AddLight` (`:36753`) has no per-frame port layer; the
//! `Main.expertMode` read rides the owner's `buffs.expert_mode` (the
//! `damage_pve` precedent). The `Kill()` dust burst
//! (`Projectile.cs:73678-73698`) is owned by the live death-dust lane
//! (`projectile_death_dust.rs` `death_bursts` `658` arm → `crystal_spark_burst`,
//! KEEP-ONE — its `new_dust` runs before the `Next(3)` gate in C# order).

use glam::Vec2;
use tr_core::loot::DropRng;

use crate::projectile::{Projectile, opacity_of};

/// `Kill()` (`Projectile.cs:70644-70648`) — the sibling-module deactivation
/// (the `projectile_ai_spear` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// The tick-60 spawn intent (`Projectile.cs:36789-36797`): the hostile
/// sandnado (657) at the mark's Centre, zero velocity, damage 30 (expert
/// 22), knockback 3, the mark's owner.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MarkSpawn {
    pub x: f32,
    pub y: f32,
    pub damage: i32,
}

impl Projectile {
    /// `AI()`'s aiStyle-128 arm (`Projectile.cs:36691-36802`). `expert` is
    /// `Main.expertMode` (the tick-60 damage pick); `local_owner` gates the
    /// spawn (`owner == Main.myPlayer`). Returns the tick-60 spawn intent
    /// (the pool resolves it — the arm cannot see the slot array). The
    /// movement is the dispatch's free integrate (`tileCollide = false`);
    /// the arm pins velocity to zero. The plume and orbit dust ride the
    /// aiStyle-127 seam (`dust`/`dust_ctx`, the emitters own the
    /// `NewDust` internals).
    pub(crate) fn ai_sandnado_mark(
        &mut self,
        world: &tr_core::World,
        rng: &mut dyn DropRng,
        expert: bool,
        local_owner: u8,
        dust: &mut tr_core::particles::DustPool,
        dust_ctx: &tr_core::particles::SpawnCtx,
    ) -> Option<MarkSpawn> {
        use std::f32::consts::TAU;
        let mut spawn = None;
        // `:36694-36697` — the one-shot Item60 cue at the Centre.
        if self.sound_delay == 0 {
            self.sound_delay = -1;
            let (cx, cy) = self.center();
            self.wants_sound = Some((2, 60, cx, cy, 0.0, 1.0));
        }
        // `:36699-36722` — the spawn plume (localAI[1] < 30), ONE dust 269
        // on the live pool: the emitter owns the amount-first / conditional-X
        // / unconditional-Y draw order and the `NewDust` internals.
        if self.local_ai[1] < 30.0 {
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style128_sandnado_plume_658(self, world, &mut d);
        }
        // `:36723-36729` — the first-tick latch: the 0.8 scale base, the
        // facing, the Centre snap to the tile grid.
        if self.local_ai[0] == 0.0 {
            self.local_ai[0] = 0.8;
            self.direction = 1;
            let center = Vec2::new(self.pos.x + self.w * 0.5, self.pos.y + self.h * 0.5);
            // `base.Center.ToTileCoordinates()` (`Projectile.cs:36727`;
            // `Utils.cs:1891-1894`): `(int)X >> 4` — the arithmetic shift
            // floors negatives (NOT `/ 16`, which truncates toward zero and
            // maps `(-16, 0)` to tile 0 instead of -1). Same as the sibling
            // `ai_sandnado` port (`projectile_ai_sandnado.rs:155`).
            let point9_x = (center.x as i32) >> 4;
            let point9_y = (center.y as i32) >> 4;
            let snapped = Vec2::new(point9_x as f32 * 16.0 + 8.0, point9_y as f32 * 16.0 + 8.0);
            self.pos = snapped - Vec2::new(self.w * 0.5, self.h * 0.5);
        }
        // `:36730` — the spin: localAI[1]/40 of a full turn, facing-signed.
        self.rot = self.local_ai[1] / 40.0 * TAU * self.direction as f32;
        // `:36731-36741` — the fade-in (localAI[1] < 33): alpha -8, floor 0.
        if self.local_ai[1] < 33.0 {
            if self.alpha > 0 {
                self.alpha -= 8;
            }
            if self.alpha < 0 {
                self.alpha = 0;
            }
        }
        // `:36742-36752` — the fade-out (localAI[1] > 103): alpha +16, cap 255.
        if self.local_ai[1] > 103.0 {
            if self.alpha < 255 {
                self.alpha += 16;
            }
            if self.alpha > 255 {
                self.alpha = 255;
            }
        }
        // `:36753-36756` — the AddLight at full opacity: no port layer.
        // `:36757-36782` — the two orbit-dust loops (267): the emitter owns
        // the per-loop `Next(10) == 0` gate and the rotation-applied /
        // plain-spin asymmetry.
        {
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style128_sandnado_orbits_658(
                self,
                world,
                &mut d,
                opacity_of(self.alpha) * self.local_ai[0],
            );
        }
        // `:36783-36786` — the scale ramp outside the hold window.
        if self.local_ai[1] < 33.0 || self.local_ai[1] > 87.0 {
            self.scale = opacity_of(self.alpha) / 2.0 * self.local_ai[0];
        }
        // `:36787-36788` — the velocity pin + the age tick.
        self.vel = Vec2::ZERO;
        self.local_ai[1] += 1.0;
        // `:36789-36797` — the tick-60 sandnado spawn (local-owner only).
        if self.local_ai[1] == 60.0 && self.owner == local_owner {
            let num966 = if expert { 22 } else { 30 };
            let (cx, cy) = self.center();
            spawn = Some(MarkSpawn { x: cx, y: cy, damage: num966 });
        }
        // `:36798-36801` — the 120-tick life.
        if self.local_ai[1] >= 120.0 {
            kill(self);
        }
        spawn
    }
}

#[cfg(test)]
mod w4_d13_style128_tests {
    use super::*;
    use crate::projectile::{SANDNADO_MARK, proj_data};

    fn mark(pos: Vec2) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = SANDNADO_MARK;
        p.owner = 0;
        p.w = 14.0;
        p.h = 14.0;
        p.pos = pos;
        p.alpha = 255;
        p.tile_collide = false;
        p
    }

    fn world() -> tr_core::World {
        tr_core::World::new("d13".into(), 64, 64)
    }

    /// A permissive ctx: the whole world on-screen, the full budget — the
    /// pool never culls (the `projectile_dust` test convention).
    fn ctx() -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::splat(64.0 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    struct CensusRng {
        ranges: Vec<(i32, i32)>,
        floats: usize,
    }

    impl DropRng for CensusRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.0
        }
    }

    /// One AI tick on a fresh scratch pool (the pre-wiring 4-arg shape).
    fn tick(p: &mut Projectile, rng: &mut CensusRng, expert: bool) -> Option<MarkSpawn> {
        let w = world();
        let mut dust = tr_core::particles::DustPool::new();
        p.ai_sandnado_mark(&w, rng, expert, 0, &mut dust, &ctx())
    }

    /// The row's `SetDefaults` slice (`Projectile.cs:7113-7124`).
    #[test]
    fn w4_d13_the_mark_row_carries_the_csharp_set_defaults() {
        let d = proj_data(SANDNADO_MARK).unwrap();
        assert_eq!((d.w, d.h), (14.0, 14.0));
        assert_eq!(d.ai_style, 128);
        assert_eq!(d.penetrate, 1, "the stock penetrate");
        assert_eq!(d.time_left, 900);
        assert_eq!(d.alpha, 255);
        assert!(!d.tile_collide);
        assert!(d.ignore_water);
    }

    /// `:36723-36730` — the first-tick latch: the 0.8 scale base, the
    /// facing, the tile-grid Centre snap, the spin off localAI[1].
    #[test]
    fn w4_d13_the_first_tick_snaps_to_the_tile_grid() {
        let mut p = mark(Vec2::new(100.0, 100.0)); // centre (107, 107)
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        let _ = tick(&mut p, &mut rng, false);
        assert_eq!(p.local_ai[0], 0.8, "the scale base");
        assert_eq!(p.direction, 1);
        // centre tile (6, 6) → snap (104, 104); pos = (97, 97).
        assert_eq!(p.pos, Vec2::new(97.0, 97.0), "the tile-grid snap");
        // `(int)X >> 4` floors negatives: centre (-10, -10) → tile (-1, -1)
        // → snap (-8, -8); `/ 16` would truncate to tile 0 and land on +1.
        let mut n = mark(Vec2::new(-17.0, -17.0));
        let _ = tick(&mut n, &mut rng, false);
        assert_eq!(n.pos, Vec2::new(-15.0, -15.0), "the negative floor");
        assert_eq!(p.local_ai[1], 1.0, "the age tick");
        assert_eq!(p.sound_delay, -1, "the Item60 latch");
        assert_eq!(p.wants_sound.map(|r| (r.0, r.1)), Some((2, 60)));
    }

    /// `:36789-36797` — the tick-60 spawn: damage 30 (expert 22) at the
    /// Centre, local-owner only.
    #[test]
    fn w4_d13_the_tick_60_spawn_picks_the_expert_damage() {
        let mut p = mark(Vec2::new(104.0 - 7.0, 104.0 - 7.0));
        p.local_ai[0] = 0.8; // skip the latch
        p.local_ai[1] = 59.0; // ++ → 60
        p.sound_delay = -1;
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        let spawn = tick(&mut p, &mut rng, false).expect("the spawn");
        assert_eq!(spawn.damage, 30, "the normal damage");
        assert_eq!((spawn.x, spawn.y), (104.0, 104.0), "the Centre anchor");
        // Expert: 22.
        let mut q = mark(Vec2::new(97.0, 97.0));
        q.local_ai[0] = 0.8;
        q.local_ai[1] = 59.0;
        q.sound_delay = -1;
        let spawn = tick(&mut q, &mut rng, true).expect("the spawn");
        assert_eq!(spawn.damage, 22, "the expert damage");
        // A foreign owner spawns nothing.
        let mut r = mark(Vec2::new(97.0, 97.0));
        r.owner = 255;
        r.local_ai[0] = 0.8;
        r.local_ai[1] = 59.0;
        r.sound_delay = -1;
        assert!(tick(&mut r, &mut rng, false).is_none());
    }

    /// `:36193-36196` — the 120-tick life kill.
    #[test]
    fn w4_d13_the_mark_dies_at_120() {
        let mut p = mark(Vec2::new(97.0, 97.0));
        p.local_ai[0] = 0.8;
        p.local_ai[1] = 119.0; // ++ → 120
        p.sound_delay = -1;
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        let _ = tick(&mut p, &mut rng, false);
        assert!(!p.active, "the 120 kill");
        assert_eq!(p.time_left, 0);
    }
}