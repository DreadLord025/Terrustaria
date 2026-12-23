//! W4-d13 — `AI()`'s `else if (this.aiStyle == 126)` arm
//! (`Projectile.cs:36428-36602`): the vertical steam/shock column — the
//! Geyser Trap (654, `ProjectileID.GeyserTrap`, `ID/ProjectileID.cs:1760`; the
//! wiring device shot, `tr-core/wiring.rs` `geyser_trap`) and the DD2 Ogre
//! Stomp (670, `ProjectileID.DD2OgreStomp`, `:1792`). The `SetDefaults` rows
//! are `:7066-7079` (654: friendly + hostile + trap) and `:7216-7227` (670:
//! hostile only). Both: 30x30, alpha 255, tileCollide false, ignoreWater,
//! timeLeft 120, penetrate -1.
//!
//! **RNG census (by construction).** Every `Main.rand` draw in the arm stays
//! on the stream in the C#'s order. The dust bodies themselves are skipped
//! (no dust layer), but each `Dust.NewDust`'s six default-block draws ARE
//! consumed (`Dust.cs:177-182`, `:197`; the `projectile_ai_style81`
//! precedent): the box `Next(w-4)`/`Next(h-4)`, the velocity `Next(-20, 21)`
//! pair, the frame `Next(3)`, the scale `Next(-20, 21)`. The types 6 and 158
//! take ONE further `Next(-10, 6)` (`Dust.cs:221-226`). The slot-scan
//! pressure bands (`Dust.cs:121-155`) and the `ChildSafety` re-type
//! (`:201-220`) stay with the dust layer (`ChildSafety.Disabled == true`,
//! `GameContent/ChildSafety.cs:15`). Per tick:
//! * state 0 (`ai[0] == 0`, `:36446-36453`): 3 dust, each the six-draw block
//!   (type 31, no redraw) then TWO `Next(5)` (scale `:36449`, fadeIn `:36450`).
//! * the first-solid burst (`localAI[0] == 0`, `:36506-36523`): 60 dust,
//!   each `SelectRandom(6,259,158)` = ONE `Next(3)` (`Utils.cs:2620-2623`),
//!   the six-draw block, the type-6/158 redraw, ONE `NextFloat` (scale
//!   `:36515`), and — only when `num938 == -1` — ONE `Next(4)` (`:36518`).
//! * the `num938 == 1` plume (`:36527-36542`): 9 dust, same per-dust shape.
//! * the column dust (`:36552-36583`): 6 iterations, each a `Next(3) < 2`
//!   gate; on a pass the six-draw block (type 6, always the redraw) then a
//!   `Next(6) < 3` branch pick (the else arm's velocity math draws nothing).
//! * the top dust (`:36584-36600`): 6 iterations, each a `NextFloat < 0.5`
//!   gate; on a pass `SelectRandom` = ONE `Next(3)`, the six-draw block, the
//!   type-6/158 redraw, ONE `NextFloat` (scale), and — only when
//!   `num938 == -1` — ONE `Next(4)`.
//! The stomp's child spawns (`:36483-36498`) draw NOTHING.
//!
//! Deviations (the standing pool precedents, ANALYSIS): the dust bodies and
//! the `SoundID.Item34` cue (`:36523`) — the cue rides `wants_sound` (the
//! pool drains it); the `Collision.SolidCollision`/`WetCollision` probes
//! ride the port's `Player::solid_collision` / `player::wet_collision`
//! (the same `-1/+2` sample expansion). The row shape carries neither
//! friendly nor hostile (the data-row deviation census); the stomp's
//! `owner == Main.myPlayer` child gate folds to the simulated-slot set.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;
use tr_core::particles::{DustPool, SpawnCtx};

use crate::projectile::{OGRE_STOMP, Projectile, csign};

/// `Kill()` (`Projectile.cs:71767-71785`) — the sibling-module deactivation
/// (the `projectile_ai_spear` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`):
/// the two box `Next(w-4)`/`Next(h-4)` (dimensions clamped to 5,
/// `:162-169`), the velocity `Next(-20, 21)` pair, the frame `Next(3)`,
/// then the scale `Next(-20, 21)`. The dust body is a skipped visual; the
/// slot-scan pressure bands (`:121-155`) and the ChildSafety re-type
/// (`:201-220`) depend on unmodelled `Main.dust` occupancy / the child-safe
/// flag and stay with the dust layer (`ChildSafety.Disabled == true`).
#[allow(dead_code)] // superseded by the style126 emitters on the live path (c19019)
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

/// `Dust.NewDust`'s type-set velocity redraw (`Dust.cs:221-226`): the
/// geyser's dust types 6 and 158 each take ONE `Next(-10, 6)` after the
/// default block. Type 259 (and the state-0 type 31) take none.
#[allow(dead_code)]
fn new_dust_type_redraw(rng: &mut dyn DropRng, dust_type: i32) {
    if dust_type == 6 || dust_type == 158 {
        let _ = rng.next_range(-10, 6); // `:223`
    }
}

/// `Utils.SelectRandom<int>(Main.rand, 6, 259, 158)` (`Utils.cs:2620-2623`):
/// `choices[Next(3)]` — one `Next(3)` draw. Returns the chosen dust type; the
/// body is a skipped visual, the draw is consumed in order.
#[allow(dead_code)]
fn geyser_dust_type(rng: &mut dyn DropRng) -> i32 {
    match rng.next_range(0, 3) {
        0 => 6,
        1 => 259,
        _ => 158,
    }
}

/// One stomp child spawn (`Projectile.cs:36487-36496`): the spawn pixel
/// anchor (the C# `base.Bottom + offset`, `NewProjectile` centres the box)
/// and the child's `localAI[1]` payload. The child is the SAME kind, damage,
/// knockback and owner, velocity `-Vector2.UnitY`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StompChild {
    pub x: f32,
    pub y: f32,
    pub local_ai1: f32,
}

impl Projectile {
    /// `AI()`'s aiStyle-126 arm (`Projectile.cs:36428-36602`). Returns the
    /// stomp's child spawns (the 654 geyser returns none — its `type == 670`
    /// gates are false). The movement is the dispatch's free integrate
    /// (`tileCollide = false`, `UpdatePosition` `:20454` — 126 is not in the
    /// `:20456` skip list); the arm pins velocity to ±0.001.
    pub(crate) fn ai_geyser_stomp(
        &mut self,
        world: &World,
        rng: &mut dyn DropRng,
        local_owner: u8,
        dust: &mut DustPool,
        dust_ctx: &SpawnCtx,
    ) -> Vec<StompChild> {
        let mut children = Vec::new();
        // `:36430-36431` — the column direction and the dust customData tag.
        let num938 = csign(self.vel.y) as i32;
        let num939 = if num938 != -1 { 1 } else { 0 };
        // `:36432-36454` — state 0: the free-fall until the column anchors.
        if self.ai[0] == 0.0 {
            let off_solid = if num938 == -1 { self.h - 48.0 } else { 0.0 };
            let off_wet = if num938 == -1 { self.h - 20.0 } else { 0.0 };
            let solid = crate::player::Player::solid_collision(
                world,
                self.pos.x,
                self.pos.y + off_solid,
                self.w,
                48.0,
            );
            let wet = crate::player::wet_collision(
                world,
                self.pos.x,
                self.pos.y + off_wet,
                self.w,
                20.0,
            );
            if !solid && !wet {
                self.vel = Vec2::new(0.0, csign(self.vel.y) * 0.001);
                self.ai[0] = 1.0;
                self.ai[1] = 0.0;
                self.time_left = 60;
            }
            self.ai[1] += 1.0;
            if self.ai[1] >= 60.0 {
                kill(self);
            }
            // `:36446-36453` — 3 dust 31 on the live pool (emitter owns the
            // NewDust internals + the two Next(5) per dust).
            {
                let mut d = crate::projectile_dust::ProjDust {
                    pool: &mut *dust,
                    ctx: dust_ctx,
                    rng: &mut *rng,
                };
                crate::projectile_dust::style126_column_rise(self, world, &mut d);
            }
        }
        // `:36455-36458` — only state 1 continues.
        if self.ai[0] != 1.0 {
            return children;
        }
        // `:36459` — the velocity pin.
        self.vel = Vec2::new(0.0, csign(self.vel.y) * 0.001);
        // `:36460-36481` — the column-height scan.
        if num938 != 0 {
            let mut num942 = 16i32;
            let mut num943 = 320i32;
            if self.kind == OGRE_STOMP {
                num943 -= (self.local_ai[1].abs() as i32) * 64;
            }
            while num942 < num943 {
                let off = if num938 == -1 {
                    self.h - num942 as f32 - 16.0
                } else {
                    0.0
                };
                if crate::player::Player::solid_collision(
                    world,
                    self.pos.x,
                    self.pos.y + off,
                    self.w,
                    (num942 + 16) as f32,
                ) {
                    break;
                }
                num942 += 16;
            }
            if num938 == -1 {
                self.pos.y += self.h;
                self.h = num942 as f32;
                self.pos.y -= num942 as f32;
            } else {
                self.h = num942 as f32;
            }
        }
        // `:36482` — the age tick.
        self.ai[1] += 1.0;
        // `:36483-36498` — the stomp's tick-12 child split (local-owner only).
        if self.kind == OGRE_STOMP
            && self.owner == local_owner
            && self.ai[1] == 12.0
            && self.local_ai[1] < 3.0
            && self.local_ai[1] > -3.0
        {
            let bottom = Vec2::new(self.pos.x + self.w * 0.5, self.pos.y + self.h);
            if self.local_ai[1] == 0.0 {
                // `:36487-36490` — the two ±50 children.
                children.push(StompChild {
                    x: bottom.x - 50.0,
                    y: bottom.y - 10.0,
                    local_ai1: self.local_ai[1] - 1.0,
                });
                children.push(StompChild {
                    x: bottom.x + 50.0,
                    y: bottom.y - 10.0,
                    local_ai1: self.local_ai[1] + 1.0,
                });
            } else {
                // `:36494-36497` — the single sign-side child.
                let num945 = csign(self.local_ai[1]);
                children.push(StompChild {
                    x: bottom.x + 50.0 * num945,
                    y: bottom.y - 10.0,
                    local_ai1: self.local_ai[1] + num945,
                });
            }
        }
        // `:36499-36502` — the 60-tick life.
        if self.ai[1] >= 60.0 {
            kill(self);
        }
        // `:36503-36523` — the first-solid burst (once) + the Item34 cue.
        if self.local_ai[0] == 0.0 {
            self.local_ai[0] = 1.0;
            {
                let mut d = crate::projectile_dust::ProjDust {
                    pool: &mut *dust,
                    ctx: dust_ctx,
                    rng: &mut *rng,
                };
                crate::projectile_dust::style126_column_burst(self, world, &mut d, num938);
            }
            // `SoundID.Item34` (`:36523`) at base.position — the pool's cue.
            let (x, y) = (self.pos.x, self.pos.y);
            self.wants_sound = Some((2, 34, x, y, 0.0, 1.0));
        }
        // `:36525-36542` — the downward plume (num938 == 1), 9 dust.
        if num938 == 1 {
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style126_column_plume(self, world, &mut d, num938);
        }
        // `:36545-36551` — the column dust span.
        let mut num951 = ((self.ai[1] / 60.0 * self.h) as i32) * 3;
        if num951 > self.h as i32 {
            num951 = self.h as i32;
        }
        let vector156 = self.pos
            + if num938 == -1 {
                Vec2::new(0.0, self.h - num951 as f32)
            } else {
                Vec2::ZERO
            };
        let vector157 = self.pos
            + if num938 == -1 {
                Vec2::new(0.0, self.h)
            } else {
                Vec2::ZERO
            };
        // `:36552-36583` — the column dust, 6 iterations (live emitter).
        {
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style126_column_body(
                self,
                world,
                &mut d,
                num938,
                vector156,
                vector157.y,
                num951,
            );
        }
        // `:36584-36600` — the top dust, 6 iterations (live emitter).
        {
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style126_column_tail(
                self,
                world,
                &mut d,
                num938,
                vector156,
                num951,
            );
        }
        let _ = num939; // the dust customData tag (now stored by the emitters)
        children
    }
}

#[cfg(test)]
mod w4_d13_style126_tests {
    use super::*;
    use crate::projectile::{GEYSER_TRAP, proj_data};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn on_ctx() -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(8192.0, 4096.0),
            max_dust_to_draw: 6000,
            ..tr_core::particles::SpawnCtx::default()
        }
    }

    fn column(kind: u16, pos: Vec2, vy: f32) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.w = 30.0;
        p.h = 30.0;
        p.pos = pos;
        p.vel = Vec2::new(0.0, vy);
        p.alpha = 255;
        p.tile_collide = false;
        p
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

    /// The two rows' `SetDefaults` slice (`Projectile.cs:7066-7079`,
    /// `:7216-7227`).
    #[test]
    fn w4_d13_the_two_rows_carry_the_csharp_set_defaults() {
        for kind in [GEYSER_TRAP, OGRE_STOMP] {
            let d = proj_data(kind).unwrap_or_else(|| panic!("kind {kind} rowed"));
            assert_eq!((d.w, d.h), (30.0, 30.0), "kind {kind}");
            assert_eq!(d.ai_style, 126, "kind {kind}");
            assert_eq!(d.penetrate, -1, "kind {kind}");
            assert_eq!(d.time_left, 120, "kind {kind}");
            assert_eq!(d.alpha, 255, "kind {kind}");
            assert!(!d.tile_collide, "kind {kind}");
            assert!(d.ignore_water, "kind {kind}");
        }
        assert!(proj_data(GEYSER_TRAP).unwrap().trap, "the geyser is a trap");
        assert!(!proj_data(OGRE_STOMP).unwrap().trap, "the stomp is not");
    }

    /// `:36432-36440` — state 0 in free air anchors the column: ai[0] → 1,
    /// ai[1] reset then ticked to 1, timeLeft 60, the velocity pin.
    #[test]
    fn w4_d13_state0_anchors_in_free_air() {
        let w = world();
        let mut p = column(GEYSER_TRAP, Vec2::new(200.0, 200.0), -8.0);
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        let ctx = on_ctx();
        let mut pool = tr_core::particles::DustPool::new();
        let kids = p.ai_geyser_stomp(&w, &mut rng, 0, &mut pool, &ctx);
        assert!(kids.is_empty(), "the geyser spawns no children");
        assert_eq!(p.ai[0], 1.0, "the anchor latch");
        assert_eq!(p.ai[1], 2.0, "reset to 0 then state-0 ++ then state-1 ++");
        assert_eq!(p.time_left, 60);
        assert_eq!(p.vel, Vec2::new(0.0, -0.001), "the ±0.001 pin");
        // state-0's first dust: the NewDust six-draw block, then two Next(5).
        assert_eq!(rng.ranges[0], (0, 26)); // Next(w-4), w = 30
        assert_eq!(rng.ranges[1], (0, 26)); // Next(h-4), h = 30
        assert_eq!(rng.ranges[2], (-20, 21)); // velocity.X
        assert_eq!(rng.ranges[3], (-20, 21)); // velocity.Y
        assert_eq!(rng.ranges[4], (0, 3)); // frame.Y
        assert_eq!(rng.ranges[5], (-20, 21)); // scale
        assert_eq!(rng.ranges[6], (0, 5)); // dust scale `:36449`
        assert_eq!(rng.ranges[7], (0, 5)); // fadeIn `:36450`
    }

    /// `:36483-36498` - the stomp's tick-12 split: localAI[1] == 0 spawns
    /// the two ±50 children with localAI[1] ∓1.
    #[test]
    fn w4_d13_the_stomp_splits_at_tick_12() {
        let w = world();
        let mut p = column(OGRE_STOMP, Vec2::new(200.0, 200.0), 8.0);
        p.ai[0] = 1.0;
        p.ai[1] = 11.0; // the ++ makes it 12
        p.local_ai[0] = 1.0; // skip the first-solid burst
        p.local_ai[1] = 0.0;
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        let ctx = on_ctx();
        let mut pool = tr_core::particles::DustPool::new();
        let kids = p.ai_geyser_stomp(&w, &mut rng, 0, &mut pool, &ctx);
        assert_eq!(kids.len(), 2, "the two ±50 children");
        let bottom = Vec2::new(215.0, 200.0 + p.h);
        assert_eq!(kids[0].x, bottom.x - 50.0);
        assert_eq!(kids[0].local_ai1, -1.0);
        assert_eq!(kids[1].x, bottom.x + 50.0);
        assert_eq!(kids[1].local_ai1, 1.0);
        assert_eq!(kids[0].y, bottom.y - 10.0);
    }

    /// `:36464-36467` — the stomp's column cap shrinks by |localAI[1]|·64;
    /// a ±2 child caps at 320 − 128 = 192.
    #[test]
    fn w4_d13_the_stomp_child_cap_shrinks() {
        let w = world();
        let mut p = column(OGRE_STOMP, Vec2::new(200.0, 100.0), 8.0);
        p.ai[0] = 1.0;
        p.ai[1] = 1.0;
        p.local_ai[0] = 1.0;
        p.local_ai[1] = 2.0;
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        let ctx = on_ctx();
        let mut pool = tr_core::particles::DustPool::new();
        let _ = p.ai_geyser_stomp(&w, &mut rng, 0, &mut pool, &ctx);
        // num943 = 320 − 2·64 = 192; the scan steps 16..192 → height 192.
        assert_eq!(p.h, 192.0, "the |localAI[1]|·64 cap");
    }
}