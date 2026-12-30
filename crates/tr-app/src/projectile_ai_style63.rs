//! W4-d7 (aiStyle-63) — the Queen Spider's BabySpider (379),
//! `Projectile.AI`'s `else if (this.aiStyle == 63)` block
//! (`Projectile.cs:29731-29831`), its `HandleMovement` bounce arm
//! (`:18470-18480`), its `StatusNPC` Venom roll (`:11428-11431`), its
//! `Kill()` dust census (`:77108-77119`) and the 378 SpiderEgg's hatch
//! producer (`:78981-78996`), ported 1:1 as PURE machines (code-only mode:
//! no compiler/tests were run on this branch; the witness tests below are
//! written, not executed).
//!
//! ## Census (research/167 row 63)
//!
//! ONE vanilla member: BabySpider 379 (`ProjectileID.cs:1312`,
//! `SetDefaults` `Projectile.cs:4669-4678`: 14×10, friendly,
//! `timeLeft = 300`, `penetrate = 1`, `decidesManualFallThrough = true`).
//! The port has NO `proj_data` row for 379 (the DW-1.1 pin
//! projectile.rs:36585 asserts it rowless; `SENTRY_SHOT` lists it,
//! data.rs:4505, so the whip-tag gate already treats it as a summon shot).
//! This module landed UNWIRED (the d5 / `npc_ai_style25` precedent) and is
//! now WIRED (the W4-d7 rows+wiring round): the 379 `proj_data` row + the
//! dispatch's aiStyle-63 arm route here; [`spider_movement_rng`] is the
//! `HandleMovement` half and [`spider_kill_draws`] the retired death-hook
//! shim (the census runs in the g65 death-dust lane).
//! 379 is NOT `Main.projPet` (no `projPet[379]` write,
//! `Main.cs:8728-8852`) — `correctSlopeCollision` is false and the
//! fall-through is the arm's own `shouldFallThrough` (`:17597-17600`).
//! `CanCutTiles` excludes 379 (`:15336-15342`).
//!
//! ## The AI machine (verbatim, `:29731-29831`)
//!
//! * `:29733-29737` — no active owner: `active = false`, return (the
//!   direct deactivate, NOT `Kill()` — the pirates' `:49147` shape).
//! * `:29738-29754` — the anchor scan: `center3` starts at
//!   `base.position` (the TOP-LEFT quirk — unused when no target is
//!   found), the closest `CanBeChasedBy` NPC inside 2000 px with a clear
//!   `Collision.CanHit` line wins (the strict `<` running minimum).
//! * `:29755-29759` — no target: `vx *= 0.95`, `shouldFallThrough = false`.
//! * `:29760-29791` — target: `shouldFallThrough = target.Y > Bottom.Y`;
//!   the grounded pair (5 / 0.08) vs the airborne pair (8 / 0.12, any
//!   `vy != 0`); the grounded −6 hop when the target sits more than 50 px
//!   above the centre; the signed X accel + the ±speed clamp.
//! * `:29792-29793` — `Collision.StepUp` with a FRESH LOCAL
//!   `num504 = 0f` stepSpeed (NOT `this.stepSpeed`) and the slot's
//!   `gfxOffY`; gravDir 1, holdsMatching false (the defaults).
//! * `:29794-29820` — the frame machine: airborne (`vy != 0`) frame 3;
//!   grounded the counter ticks only while `|vx| > 0.2`, wraps at 9, and
//!   the bands are ≥6 → 2, ≥3 → 1, else 0.
//! * `:29821-29830` — `direction = Sign(vx)` when `vx != 0`,
//!   `spriteDirection = -direction`, gravity `vy += 0.2` capped 16.
//!
//! Movement: `HandleMovement`'s wet arm (`:17626-17713`, full-velocity
//! `TileCollision`, liquid drag ×0.5/×0.25/×0.375 with blocked-axis restore
//! and the slope pass) when `wet`; dry pass runs `TileCollision` with
//! `flag6 = shouldFallThrough` (`decidesManualFallThrough`, `:17597-17600`)
//! and the `!correctSlopeCollision` slope pass (`:17670-17712`/`:17863-17909`);
//! above the `min(colWidth, colHeight)` step cap (`:17716-17724`) it
//! chunks the move (`:17725-17845`); a flagged move draws
//! `Main.rand.Next(3)` (`:17964`) and reaches the type-379 arm
//! [`spider_bounce`] (`:18470-18480`, the `:18414` gate admits it);
//! `UpdatePosition`'s shared integrate (`:20460-20466`: `wetVelocity` when
//! wet, `velocity` dry; 63 is not in the `:20456` skip list) is the wiring
//! caller's.
//!
//! ## RNG contract
//!
//! The AI arm draws ZERO `Main.rand`. The kept draws, all on the
//! `UpdateProjectiles` stream (`Main.cs:17775-17777`):
//! - `HandleMovement`'s flagged-move tile-cut gate (`:17964`): ONE
//!   `Next(3)` on every flagged move — the draw is the first short-circuit
//!   operand, so it runs even though `CanCutTiles()` excludes 379
//!   (`:15336-15342`) and the crack-break body behind it is dead. Order: after
//!   the collision/slope pass, before the type-379 bounce.
//! - `StatusNPC` (`:11430`): ONE `Next(2,5)` — Venom 70, `60 *` the roll.
//! - `Kill()` (`:77108-77119`, 379/377): 5 iterations of
//!   `Dust.NewDust(position, width, height, 171, 0, 0, 100)` followed by the
//!   unconditional `Main.rand.Next(1, 10)` scale roll. The 379/377 arm lives
//!   in the g65 death-dust lane (`projectile_death_dust.rs:3420-3431`),
//!   which routes every iteration through `DustPool::new_dust`: the
//!   `Dust.cs:102-108` off-screen cull returns 6000 before any draw (0
//!   internals), the `:121-155` pressure bands decide the 6 default-block
//!   internals, and the explicit `Next(1,10)` always runs — 35 draws
//!   on-screen/low-pressure, 5 off-screen. `spider_kill_draws` is a retired
//!   draw-free shim (its old 35-draw inline census ignored the cull/bands,
//!   c1975, and double-fed beside the lane; the remaining call at
//!   `projectile.rs:49247-49249` is cross-file). The 377 SpiderHiver shares
//!   the arm; its 66×50 box only changes the discarded position values,
//!   because `Next(n)` is one `Sample()` step for any `n`.
//! - The egg hatch (`:78983-78994`): `Next(2,4)` count, `Next(5)` bonus
//!   gate, then per spawn the X jitter `Next(-20,21)` BEFORE the Y jitter
//!   (the C# named-argument list evaluates SpeedX then SpeedY).

use crate::npc::Npc;
use crate::projectile::{can_hit, chaseable, csign, npc_center, Projectile};
use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::World;

/// `ProjectileID.BabySpider` (`ProjectileID.cs:1312`).
pub const BABY_SPIDER: u16 = 379;
/// `ProjectileID.SpiderEgg` (`ProjectileID.cs:1310`) — the hatch producer.
pub const SPIDER_EGG: u16 = 378;

/// The `SetDefaults` row (`Projectile.cs:4669-4678`):
/// (width, height, timeLeft, penetrate); friendly +
/// `decidesManualFallThrough = true` ride the wiring row.
pub const SPIDER_DEFAULTS: (f32, f32, i32, i32) = (14.0, 10.0, 300, 1);

/// The slot's `Kill()` shape (the pool's `kill` convention).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `AI()`'s aiStyle-63 arm (`Projectile.cs:29731-29831`), verbatim.
/// `owner_active` is `Main.player[this.owner].active` (the port's
/// single-player fold: the dispatch simulates only owner-matched slots,
/// so the wiring caller passes the local player's presence).
///
/// The per-tick `gfxOffY` decay (`:16750-16774`) is NOT repeated here: the
/// pool already runs it for every active slot ahead of the AI dispatch
/// (`projectile.rs`, the C# `Update` position — A05 C0414), so the arm only
/// keeps the `Collision.StepUp` write below. Running it here too would decay
/// the StepUp lift twice per sub-step.
pub fn spider_step(p: &mut Projectile, world: &World, npcs: &[Npc], owner_active: bool) {
    // `:29733-29737` — the owner-inactive kill (direct, not Kill()).
    if !owner_active {
        p.active = false;
        return;
    }
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:29738-29740` — the anchor starts at the TOP-LEFT (the quirk).
    let mut center3 = p.pos;
    let mut flag27 = false;
    let mut num484 = 2000.0f32;
    // `:29741-29754` — the closest chaseable NPC with a clear line.
    for n in npcs {
        // `CanBeChasedBy(this)` — the pool's inline-AI gate convention
        // (the aiStyle-70 bubble's `:30314` reads the same helper).
        if !chaseable(n) {
            continue;
        }
        let num486 = center.distance(npc_center(n));
        if num486 >= num484 {
            continue;
        }
        let (nw, nh) = n.size();
        if !can_hit(world, p.pos.x, p.pos.y, p.w, p.h, n.x, n.y, nw, nh) {
            continue;
        }
        num484 = num486;
        center3 = npc_center(n);
        flag27 = true;
    }
    if !flag27 {
        // `:29755-29759` — the no-target drag + fall-through clear.
        p.vel.x *= 0.95;
        p.should_fall_through = false;
    } else {
        // `:29762` — the manual fall-through latch.
        p.should_fall_through = center3.y > p.pos.y + p.h;
        // `:29763-29781` — the grounded/airborne steering pair.
        let mut num487 = 5.0f32;
        let mut num488 = 0.08f32;
        if p.vel.y == 0.0 {
            // `:29767-29775` — the hop when the target sits >50 px above.
            let flag28 = center.y - 50.0 > center3.y;
            if flag28 {
                p.vel.y = -6.0;
            }
        } else {
            num487 = 8.0;
            num488 = 0.12;
        }
        // `:29782-29790` — the signed accel + the ±speed clamp.
        p.vel.x += csign(center3.x - center.x) * num488;
        if p.vel.x < 0.0 - num487 {
            p.vel.x = 0.0 - num487;
        }
        if p.vel.x > num487 {
            p.vel.x = num487;
        }
    }
    // `:29792-29793` — StepUp with a FRESH LOCAL stepSpeed (num504 = 0f),
    // the slot's gfxOffY; gravDir 1 / holdsMatching false (the defaults).
    let mut num489 = 0.0f32;
    let mut pos = [p.pos.x, p.pos.y];
    let mut vel = [p.vel.x, p.vel.y];
    crate::collision::step_up(
        world,
        &mut pos,
        &mut vel,
        p.w,
        p.h,
        &mut num489,
        &mut p.gfx_off_y,
        false,
    );
    p.pos = Vec2::new(pos[0], pos[1]);
    p.vel = Vec2::new(vel[0], vel[1]);
    // `:29794-29820` — the frame machine.
    if p.vel.y != 0.0 {
        p.frame = 3;
    } else {
        if p.vel.x.abs() > 0.2 {
            p.frame_counter += 1;
        }
        if p.frame_counter >= 9 {
            p.frame_counter = 0;
        }
        if p.frame_counter >= 6 {
            p.frame = 2;
        } else if p.frame_counter >= 3 {
            p.frame = 1;
        } else {
            p.frame = 0;
        }
    }
    // `:29821-29825` — the facing pair.
    if p.vel.x != 0.0 {
        p.direction = csign(p.vel.x) as i32;
    }
    p.sprite_direction = -p.direction;
    // `:29826-29830` — the gravity tail.
    p.vel.y += 0.2;
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
}

/// The type-379 bounce arm's velocity write (`Projectile.cs:18470-18480`):
/// X reflects × −0.6 on ANY X-block; Y reflects × −0.6 only when the
/// pre-collision `lastVelocity.Y > 2f`.
fn bounce_velocity(velocity: &mut Vec2, last_velocity: Vec2) {
    if velocity.x != last_velocity.x {
        velocity.x = last_velocity.x * -0.6;
    }
    if velocity.y != last_velocity.y && last_velocity.y > 2.0 {
        velocity.y = last_velocity.y * -0.6;
    }
}

/// `HandleMovement`'s type-379 blocked-move arm (`Projectile.cs:18470-
/// 18480`), verbatim: X reflects × −0.6 on ANY X-block; Y reflects × −0.6
/// only when the pre-collision `lastVelocity.Y > 2f`. `spider_movement_rng`
/// applies the same write to its local velocity before the integrate; this
/// entry stays for the witness tests.
pub fn spider_bounce(p: &mut Projectile, last_vel: Vec2) {
    bounce_velocity(&mut p.vel, last_vel);
}

/// `correctSlopeCollision` (`Projectile.cs:461`) for the movement pass:
/// 379 is not `Main.projPet` (`Main.cs` projPet block) and is not one of
/// the explicit 1098/1105/1123 overrides, so the slope post-pass always
/// runs.
fn correct_slope_collision(kind: u16) -> bool {
    crate::projectile::proj_pet(kind) || matches!(kind, 1098 | 1105 | 1123)
}

/// `Collision.SlopeCollision(vector, velocity, colWidth, colHeight, 0f,
/// fall: true)` plus the `!correctSlopeCollision` general-arm write-back
/// (`Projectile.cs:17670-17712`, `:17863-17909`, `:17795-17800`): flag on
/// any position/velocity change, then `position = vector + (position -
/// vector)` and the slope's velocity. The aiStyle-137 Y-only arm does not
/// apply to 379 (aiStyle 63).
fn slope_apply(
    world: &World,
    cw: f32,
    ch: f32,
    vector: &mut Vec2,
    velocity: &mut Vec2,
    position: &mut Vec2,
    flag: &mut bool,
) {
    let sc = crate::collision::slope_collision(
        world,
        [vector.x, vector.y],
        [velocity.x, velocity.y],
        cw,
        ch,
        true,
    );
    let offset = *position - *vector;
    if vector.x != sc.pos[0] || vector.y != sc.pos[1] {
        *flag = true;
    }
    if velocity.x != sc.vel[0] || velocity.y != sc.vel[1] {
        *flag = true;
    }
    *vector = Vec2::new(sc.pos[0], sc.pos[1]);
    *position = *vector + offset;
    *velocity = Vec2::new(sc.vel[0], sc.vel[1]);
}

/// `HandleMovement`'s movement pass for the BabySpider (379), verbatim: the
/// wet arm (`:17626-17713`), or the dry half — the
/// `TileCollision` pass with `flag6 = shouldFallThrough`
/// (`decidesManualFallThrough` `:17597-17600`), the `min(colWidth,
/// colHeight)` step cap (`:17716-17724`), the chunked sub-step loop with
/// per-chunk `SlopeCollision` for `|velocity| > num2` (`:17725-17845`),
/// the single-pass `SlopeCollision` otherwise (`:17863-17909`), the
/// flagged-move `Main.rand.Next(3)` draw (`:17964`, see the module RNG
/// contract), the type-379 bounce ([`spider_bounce`], `:18470-18480`), and
/// `UpdatePosition`'s integrate (`:20460-20466`: `wetVelocity` while wet,
/// `velocity` dry; 63 is not in the `:20456` skip list). The tile-cut loops
/// are omitted (`CanCutTiles` excludes 379, `:15336-15342`, so the bodies
/// never run; the `Next(3)` draw still does); the `:17803-17806` per-step
/// and `:19879-19884` tail `SwitchTiles(..., 4)` calls are parked on
/// `wants_boulder_switches` for the world-sim drain (`flag4` is false for
/// 379: it is not in `ForcePlateDetection`).
pub fn spider_movement_rng(p: &mut Projectile, world: &World, rng: &mut dyn DropRng) {
    // `:17023` — `oldPosition = position` immediately before
    // `HandleMovement` (`:17025`): the AI (incl. StepUp) has already run, so
    // the entry position is the C# latch the `:19879` tail compares against.
    let old_pos = p.pos;
    if !p.tile_collide {
        // `:17476`'s gate — no tile pass; `UpdatePosition` `:20460-20466`
        // integrates `wetVelocity` (`:16775` pre-AI capture) while wet,
        // `velocity` dry.
        if p.wet {
            let wet_vel = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_vel;
        } else {
            p.pos += p.vel;
        }
        return;
    }
    if p.wet {
        // `:17626-17713` — the in-liquid arm (`else if (wet)`): full-velocity
        // `TileCollision` over the collision-param probe box, the drag
        // (water ×0.5, honey ×0.25, shimmer ×0.375) with the per-axis
        // blocked restore, then the `!correctSlopeCollision` slope pass —
        // all inside [`crate::projectile_wet::wet_velocity_mut`], which also
        // writes the post-collision/slope velocity back to `p.vel`
        // (`:17631-17632`/`:17709-17710`; no hoik loop in this arm). The
        // `:17912-17915` lastVelocity compare flags a changed velocity:
        // `Next(3)` (`:17964`) then the type-379 bounce (`:18470-18480`) on
        // `velocity`; `UpdatePosition` (`:20460-20463`) integrates the
        // PRE-bounce `wetVelocity` (`disp`).
        // A05 C0415: `:17690-17705` flags the move on ANY slope position OR
        // velocity change (`vector.X/Y != vector5.X/Y`, `velocity != vector5.Z/W`),
        // so a position-only slope snap must still draw `Next(3)` and reach
        // the 379 bounce. `wet_velocity_mut_flagged` returns that slope bit.
        let last_velocity = p.vel;
        let (disp, slope_snapped) =
            crate::projectile_wet::wet_velocity_mut_flagged(p, world);
        if slope_snapped || p.vel != last_velocity {
            let _ = rng.next_range(0, 3);
            bounce_velocity(&mut p.vel, last_velocity);
        }
        p.pos += disp;
        // `:19879-19884` — the tail `SwitchTiles(..., 4)`: the wet arm never
        // sets `flag2`, `flag4`/`flag5` are false (379 is not in
        // `ForcePlateDetection`), `tileCollide` holds and the box moved.
        if p.owner == p.local_owner && p.pos != old_pos {
            let (cw2, ch2, ox2, oy2) = p.collision_params();
            p.wants_boulder_switches.push((
                p.pos.x + ox2,
                p.pos.y + oy2,
                old_pos.x + ox2,
                old_pos.y + oy2,
                cw2 as i32,
                ch2 as i32,
                4,
            ));
        }
        return;
    }
    // `GetCollisionParams` (`:19887`): 379 keeps the row box (14×10,
    // anchor (0.5, 0.5)) and `vector = Center - (colW, colH)*anchor` is the
    // slot position.
    let (cw, ch, ox, oy) = p.collision_params();
    let mut position = p.pos;
    let mut vector = Vec2::new(p.pos.x + ox, p.pos.y + oy);
    let last_velocity = p.vel;
    let mut velocity = p.vel;
    // `:17597-17600` — `decidesManualFallThrough`: `flag6 = shouldFallThrough`.
    let fall = p.should_fall_through;
    let mut flag = false;
    // `:17486` / `:17802` — `flag2` (the hoik sub-step loop ran): gates the
    // `:19879` tail `SwitchTiles` (the loop parks its own per-step calls).
    let mut flag2 = false;
    // `:17716-17724` — `num2 = Math.Min(colWidth, colHeight)`, clamped 3..16.
    let mut num2 = (cw as i32).min(ch as i32);
    if num2 < 3 {
        num2 = 3;
    }
    if num2 > 16 {
        num2 = 16;
    }
    let num2 = num2 as f32;
    if velocity.length() > num2 {
        // `:17725-17845` — the sub-step loop.
        let first = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            cw,
            ch,
            fall,
            fall,
        );
        let mut num3 = velocity.length();
        let num4 = num2;
        let mut dir = crate::bow_launch::safe_normalize(velocity, Vec2::ZERO);
        // `:17732-17735` — a zeroed Y from the full-velocity probe kills
        // the chunk direction's Y.
        if first.vel[1] == 0.0 {
            dir.y = 0.0;
        }
        let mut zero = Vec2::ZERO;
        let mut steps = 0;
        while num3 > 0.0 {
            steps += 1;
            if steps > 300 {
                break;
            }
            // `:17748` — `vector9` snapshots the box top-left at the top of
            // the chunk.
            let vector9 = vector;
            let mut num6 = num3;
            if num6 > num4 {
                num6 = num4;
            }
            num3 -= num6;
            let chunk = dir * num6;
            let tc = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [chunk.x, chunk.y],
                cw,
                ch,
                fall,
                fall,
            );
            vector += Vec2::new(tc.vel[0], tc.vel[1]);
            velocity = Vec2::new(tc.vel[0], tc.vel[1]);
            if !correct_slope_collision(p.kind) {
                slope_apply(
                    world,
                    cw,
                    ch,
                    &mut vector,
                    &mut velocity,
                    &mut position,
                    &mut flag,
                );
            }
            // `:17802-17806` — `flag2 = true`; the per-step `SwitchTiles`
            // (objType 4) when the box moved (`flag4` false: 379 is not in
            // `ForcePlateDetection`). Parked for the world-sim drain.
            flag2 = true;
            if p.owner == p.local_owner && vector != vector9 {
                p.wants_boulder_switches.push((
                    vector.x,
                    vector.y,
                    vector9.x,
                    vector9.y,
                    cw as i32,
                    ch as i32,
                    4,
                ));
            }
            zero += velocity;
        }
        velocity = zero;
        // `:17811-17818` — the near-equal snap back to the last velocity.
        if (velocity.x - last_velocity.x).abs() < 0.0001 {
            velocity.x = last_velocity.x;
        }
        if (velocity.y - last_velocity.y).abs() < 0.0001 {
            velocity.y = last_velocity.y;
        }
        if !correct_slope_collision(p.kind) {
            slope_apply(
                world,
                cw,
                ch,
                &mut vector,
                &mut velocity,
                &mut position,
                &mut flag,
            );
        }
    } else {
        // `:17863-17909` — the single `TileCollision` + slope pass.
        let tc = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            cw,
            ch,
            fall,
            fall,
        );
        velocity = Vec2::new(tc.vel[0], tc.vel[1]);
        if !correct_slope_collision(p.kind) {
            slope_apply(
                world,
                cw,
                ch,
                &mut vector,
                &mut velocity,
                &mut position,
                &mut flag,
            );
        }
    }
    // `:17912-17915` — `if (lastVelocity != velocity) flag = true;`.
    if last_velocity != velocity {
        flag = true;
    }
    if flag {
        // `:17964` — `if (Main.rand.Next(3) == 0 && owner == Main.myPlayer
        // && CanCutTiles() && ...)`: the draw is the FIRST operand and runs
        // on every flagged move (short-circuit order); the body is dead for
        // 379 (`CanCutTiles` false, `:15336-15342`).
        let _ = rng.next_range(0, 3);
        // `:18414`/`:18470-18480` — 379 matches no earlier arm of the flag
        // chain, `!correctSlopeCollision` holds, and 379 is not in the
        // exclusion list: the bounce applies to the local velocity.
        bounce_velocity(&mut velocity, last_velocity);
    }
    // `UpdatePosition` (`:20460-20467`, dry) — `position += velocity`.
    position += velocity;
    p.pos = position;
    p.vel = velocity;
    // `:19879-19884` — the tail `SwitchTiles(..., 4)`: `!flag2` (the hoik
    // loop already parked its per-step calls), `flag4` false (379 is not in
    // `ForcePlateDetection`), the local owner, `tileCollide` and a moved
    // box. `vector25 = Size/2 - (colW, colH) * anchor` is `(ox, oy)`.
    if !flag2 && p.owner == p.local_owner && p.pos != old_pos {
        p.wants_boulder_switches.push((
            p.pos.x + ox,
            p.pos.y + oy,
            old_pos.x + ox,
            old_pos.y + oy,
            cw as i32,
            ch as i32,
            4,
        ));
    }
}

/// `StatusNPC`'s type-379 arm (`Projectile.cs:11428-11431`): Venom (70)
/// for `60 * Next(2,5)` ticks — ONE kept draw, unconditional.
pub fn spider_status_npc(npc: &mut Npc, rng: &mut dyn DropRng) {
    let t = 60 * rng.next_range(2, 5);
    npc.buffs.add_buff(70, t);
}

/// `Kill()`'s 379/377 dust census (`Projectile.cs:77108-77119`) belongs to the
/// g65 death-dust lane (`projectile_death_dust.rs:3420-3431`): the dying slot
/// is snapshotted at the death hook (`projectile.rs:48733-48739`) and drained
/// at the pass tail — each of the five iterations runs `Dust.NewDust(position,
/// width, height, 171, 0f, 0f, 100)` through `DustPool::new_dust` (the
/// `Dust.cs:102-108` off-screen cull and `:121-155` pressure bands spend 0 or
/// 6 internals), then the unconditional `Main.rand.Next(1, 10)` (`:77113`).
/// That is 35 draws on-screen/low-pressure and 5 off-screen (c1975).
///
/// The old inline census (always 5 × 7 = 35 draws, no cull/bands) is RETIRED
/// to this draw-free shim: it ignored the `NewDust` cull/bands and double-fed
/// the `UpdateProjectiles` stream beside the death-dust arm. The remaining
/// call at `projectile.rs:49247-49249` is cross-file (outside F477) and must
/// be deleted; the shim keeps the stream single-fed until then.
pub fn spider_kill_draws(_rng: &mut dyn DropRng) {}

/// One hatched BabySpider spawn (`Projectile.NewProjectile` `:78994`):
/// the C# spawn arguments minus the stats the wiring caller reads off the
/// egg slot (`Damage: this.damage, KnockBack: this.knockBack, Owner:
/// this.owner`, `Type: 379`); the spawn subtracts the row's half-box
/// (`:10876-10877`, the `RainbowBackSpawn` precedent).
#[derive(Clone, Copy, Debug)]
pub struct SpiderSpawn {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// The 378 SpiderEgg's `Kill()` hatch producer (`Projectile.cs:78981-
/// 78996`), verbatim: the local-owner gate, the `Next(2,4)` count + the
/// `Next(5) == 0` bonus, then per spawn the egg's velocity jittered by
/// `1 + Next(-20,21) * 0.01` per axis — the X draw BEFORE the Y draw (the
/// named-argument evaluation order: SpeedX then SpeedY). The wiring
/// caller invokes it on the egg's death hook.
pub fn egg_hatch(p: &Projectile, local_owner: u8, rng: &mut dyn DropRng) -> Vec<SpiderSpawn> {
    let mut out = Vec::new();
    // `:78981` — the kind + owner gate.
    if p.kind != SPIDER_EGG || p.owner != local_owner {
        return out;
    }
    // `:78983-78987` — the count roll + the bonus.
    let mut num981 = rng.next_range(2, 4);
    if rng.next_range(0, 5) == 0 {
        num981 += 1;
    }
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    // `:78988-78994` — the per-spawn jitter pair, X then Y.
    for _ in 0..num981 {
        let x2 = p.vel.x;
        let y8 = p.vel.y;
        let jx = rng.next_range(-20, 21) as f32 * 0.01;
        let jy = rng.next_range(-20, 21) as f32 * 0.01;
        out.push(SpiderSpawn {
            x: cx,
            y: cy,
            vx: x2 * (1.0 + jx),
            vy: y8 * (1.0 + jy),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::UnifiedRandom;

    /// A scripted `DropRng` recording every `(min,max)` draw — the
    /// draw-order contract mirror (the `projectile_ai_thrown` pattern).
    struct ScriptRng {
        rolls: Vec<i32>,
        draws: Vec<(i32, i32)>,
    }
    impl ScriptRng {
        fn with_rolls(rolls: &[i32]) -> Self {
            Self { rolls: rolls.to_vec(), draws: Vec::new() }
        }
    }
    impl DropRng for ScriptRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.rolls.remove(0)
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    fn world() -> World {
        World::new("t".into(), 64, 800)
    }

    fn spider(pos: Vec2, vel: Vec2) -> Projectile {
        Projectile {
            active: true,
            kind: BABY_SPIDER,
            owner: 0,
            pos,
            vel,
            w: SPIDER_DEFAULTS.0,
            h: SPIDER_DEFAULTS.1,
            time_left: SPIDER_DEFAULTS.2,
            penetrate: SPIDER_DEFAULTS.3,
            max_penetrate: SPIDER_DEFAULTS.3,
            friendly: true,
            ..Default::default()
        }
    }

    fn npc_at(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.max_hp = 40;
        n.hp = 40;
        n
    }

    /// `:29733-29737` — no active owner: the direct deactivate, no draws,
    /// no state advance (the velocity untouched).
    #[test]
    fn w4_d7_s63_the_owner_inactive_kill_is_direct() {
        let w = world();
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(4.0, 1.0));
        spider_step(&mut p, &w, &[], false);
        assert!(!p.active);
        assert_eq!(p.vel, Vec2::new(4.0, 1.0), "the early return skips the machine");
        assert_eq!(p.time_left, SPIDER_DEFAULTS.2, "not Kill() — timeLeft untouched");
    }

    /// `:29755-29759` + `:29826` — no target: the 0.95 X drag, the
    /// fall-through clear, and the +0.2 gravity tail; the AI draws nothing.
    #[test]
    fn w4_d7_s63_no_target_drags_and_clears_fall_through() {
        let w = world();
        let mut rng = UnifiedRandom::new(63);
        let mut control = UnifiedRandom::new(63);
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        p.should_fall_through = true;
        spider_step(&mut p, &w, &[], true);
        assert!((p.vel.x - 3.8).abs() < 1e-6, "4 × 0.95");
        assert!(!p.should_fall_through);
        assert!((p.vel.y - 0.2).abs() < 1e-6, "the gravity tail");
        assert_eq!(p.direction, 1);
        assert_eq!(p.sprite_direction, -1);
        assert_eq!(rng.next_range(0, 1), control.next_range(0, 1), "zero draws");
    }

    /// `:29762-29790` — a target BELOW the bottom latches the fall-through
    /// and steers with the grounded 5/0.08 pair (vy == 0 at the check).
    #[test]
    fn w4_d7_s63_the_grounded_pair_steers_toward_the_target() {
        let w = world();
        // Spider centre (107, 105), bottom 110; the zombie's centre sits
        // right and below (the 18×40 zombie box at (145, 121) → (154, 141)).
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::ZERO);
        let npcs = vec![npc_at(145.0, 121.0)];
        spider_step(&mut p, &w, &npcs, true);
        assert!(p.should_fall_through, "141 > 110");
        assert!((p.vel.x - 0.08).abs() < 1e-6, "the grounded accel");
        // No hop: centre.Y − 50 = 55 is NOT > 141.
        assert!((p.vel.y - 0.2).abs() < 1e-6, "no hop, just gravity");
    }

    /// `:29767-29775` — a grounded spider hops −6 when the target sits
    /// more than 50 px above its centre.
    #[test]
    fn w4_d7_s63_the_grounded_hop_fires_above_50px() {
        let w = world();
        let mut p = spider(Vec2::new(100.0, 200.0), Vec2::ZERO);
        // Centre (107, 205); the target centre (154, 141): 205 − 50 = 155 > 141.
        let npcs = vec![npc_at(145.0, 121.0)];
        spider_step(&mut p, &w, &npcs, true);
        // The hop sets −6 BEFORE the frame check, so the airborne frame 3
        // runs and the gravity tail lands −5.8.
        assert!((p.vel.y - (-5.8)).abs() < 1e-5);
        assert_eq!(p.frame, 3, "vy != 0 at the frame check");
        assert!(!p.should_fall_through, "141 < 210 bottom");
    }

    /// `:29777-29781` + the clamp — any nonzero vy selects the airborne
    /// 8/0.12 pair; an over-speed X clamps to ±8.
    #[test]
    fn w4_d7_s63_the_airborne_pair_and_the_clamp() {
        let w = world();
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(10.0, 1.0));
        let npcs = vec![npc_at(145.0, 121.0)];
        spider_step(&mut p, &w, &npcs, true);
        assert!((p.vel.x - 8.0).abs() < 1e-6, "10 + 0.12 clamps to 8");
        let mut q = spider(Vec2::new(100.0, 100.0), Vec2::new(0.0, -1.0));
        spider_step(&mut q, &w, &npcs, true);
        assert!((q.vel.x - 0.12).abs() < 1e-6, "the airborne accel");
    }

    /// `:18470-18480` — the bounce: X × −0.6 on any X-block; Y × −0.6 only
    /// when lastVy > 2 (a shallow fall keeps its zeroed Y).
    #[test]
    fn w4_d7_s63_the_bounce_ladder() {
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(0.0, 4.0));
        spider_bounce(&mut p, Vec2::new(6.0, 4.0));
        assert!((p.vel.x - (-3.6)).abs() < 1e-6, "X reflects");
        assert_eq!(p.vel.y, 4.0, "Y unchanged — no Y-block");
        let mut q = spider(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        spider_bounce(&mut q, Vec2::new(6.0, 4.0));
        assert!((q.vel.y - (-2.4)).abs() < 1e-6, "4 > 2 reflects");
        let mut r = spider(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        spider_bounce(&mut r, Vec2::new(6.0, 1.5));
        assert_eq!(r.vel.y, 0.0, "1.5 <= 2 keeps the zeroed Y");
    }

    /// W4-d7 wiring — `spider_movement_rng`'s free integrate: a `tileCollide =
    /// false` slot steps straight forward (the `:17476` gate), no bounce.
    #[test]
    fn w4_d7_s63_the_movement_free_integrate() {
        let w = world();
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(3.0, 1.0));
        p.tile_collide = false;
        let mut rng = ScriptRng::with_rolls(&[]);
        spider_movement_rng(&mut p, &w, &mut rng);
        assert_eq!(p.pos, Vec2::new(103.0, 101.0));
        assert_eq!(p.vel, Vec2::new(3.0, 1.0), "no tile pass — velocity holds");
    }

    /// F055/c1974 — `HandleMovement`'s flagged-move draw (`:17964`) +
    /// type-379 bounce (`:18470-18480`): a wall at tile x=11 blocks the
    /// 6 px/tick move at px 176 (`TileCollision` returns 2 = 176−174); the
    /// flag is set at `:17912-17915`, `Next(3)` is drawn FIRST (the
    /// short-circuit head), then the bounce reflects 6 × −0.6 = −3.6 and
    /// `UpdatePosition` adds the post-bounce velocity: 160 − 3.6 = 156.4.
    #[test]
    fn w4_d7_s63_the_blocked_move_draws_next3_then_bounces() {
        let mut w = world();
        for ty in [19, 20] {
            let idx = w.index(11, ty);
            w.tiles[idx].kind = 1;
            w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = spider(Vec2::new(160.0, 304.0), Vec2::new(6.0, 0.0));
        let mut rng = ScriptRng::with_rolls(&[0]);
        spider_movement_rng(&mut p, &w, &mut rng);
        assert_eq!(rng.draws, vec![(0, 3)], "one Next(3) on the flagged move");
        assert!((p.vel.x - (-3.6)).abs() < 1e-6, "6 × −0.6");
        assert_eq!(p.vel.y, 0.0);
        assert!((p.pos.x - 156.4).abs() < 1e-5, "160 + (−3.6)");
        assert_eq!(p.pos.y, 304.0);
        assert_eq!(p.wants_boulder_switches.len(), 1, "the :19879 tail switch");
        let req = p.wants_boulder_switches[0];
        assert!((req.0 - 156.4).abs() < 1e-4 && req.1 == 304.0, "moved box");
        assert_eq!((req.2, req.3, req.4, req.5, req.6), (160.0, 304.0, 14, 10, 4));
    }

    /// `:20460-20463` — a wet free move (`tileCollide = false`) integrates
    /// the `:16775` pre-AI `wetVelocity` capture, not the post-AI velocity.
    #[test]
    fn w4_d7_s63_the_wet_free_move_integrates_the_capture() {
        let w = world();
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(3.0, 1.0));
        p.tile_collide = false;
        p.wet = true;
        p.wet_capture = Some(Vec2::new(1.0, 0.5));
        let mut rng = ScriptRng::with_rolls(&[]);
        spider_movement_rng(&mut p, &w, &mut rng);
        assert_eq!(p.pos, Vec2::new(101.0, 100.5));
        assert_eq!(p.vel, Vec2::new(3.0, 1.0), "velocity untouched");
        assert!(rng.draws.is_empty());
    }

    /// F055/c1974 — the `!correctSlopeCollision` slope pass
    /// (`:17863-17909`): a slope-1 tile at (10, 20) (px x 160, y 320) with
    /// the 14×10 box's feet one px inside (pos.y 311 → feet 321) is pulled
    /// up to the ramp line (feet 320 → pos.y 310), the change sets `flag`,
    /// the flagged move draws `Next(3)`, and the zero velocity does not
    /// bounce.
    #[test]
    fn w4_d7_s63_the_slope_pass_pulls_to_the_ramp_and_draws() {
        let mut w = world();
        let idx = w.index(10, 20);
        w.tiles[idx].kind = 1;
        w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tiles[idx].set_slope(1);
        let mut p = spider(Vec2::new(160.0, 311.0), Vec2::ZERO);
        let mut rng = ScriptRng::with_rolls(&[0]);
        spider_movement_rng(&mut p, &w, &mut rng);
        assert_eq!(rng.draws, vec![(0, 3)], "the slope shift flags the move");
        assert_eq!(p.pos, Vec2::new(160.0, 310.0), "pulled onto the ramp");
        assert_eq!(p.vel, Vec2::ZERO);
    }

    /// F055/c1974 — the `|velocity| > min(colWidth, colHeight)` sub-step
    /// loop (`:17716-17845`): a 12 px/tick free move (over the 10 px cap)
    /// runs two chunks (10 + 2), accumulates to the same 12 px velocity,
    /// snaps to `lastVelocity`, leaves `flag` false, draws nothing, and
    /// integrates 160 → 172.
    #[test]
    fn w4_d7_s63_the_fast_move_takes_the_substep_loop() {
        let w = world();
        let mut p = spider(Vec2::new(160.0, 304.0), Vec2::new(12.0, 0.0));
        let mut rng = ScriptRng::with_rolls(&[]);
        spider_movement_rng(&mut p, &w, &mut rng);
        assert!(rng.draws.is_empty(), "a free move is not flagged");
        assert_eq!(p.pos, Vec2::new(172.0, 304.0), "10 + 2 chunk sum");
        assert_eq!(p.vel, Vec2::new(12.0, 0.0), "the snap restores the exact 12");
    }

    /// `:11430` — the Venom roll: ONE Next(2,5), buff 70 at 60× the roll.
    #[test]
    fn w4_d7_s63_the_venom_roll_draws_once() {
        let mut n = npc_at(0.0, 0.0);
        let mut rng = ScriptRng::with_rolls(&[3]);
        spider_status_npc(&mut n, &mut rng);
        assert_eq!(rng.draws, vec![(2, 5)]);
        assert_eq!(n.buffs.buff_time_of(70), 180, "60 × 3");
    }

    /// c1975 — `:77108-77119` + `Dust.cs:102-108`: the 379/377 census is the
    /// death-dust lane's: on-screen 5×(6 `NewDust` internals + `Next(1,10)`)
    /// = 35 draws and 5 dust-171 bodies; off-screen `Dust.NewDust` culls
    /// before any internals, leaving only the five unconditional `Next(1,10)`
    /// rolls and 0 bodies. `spider_kill_draws` is a retired draw-free shim.
    #[test]
    fn w4_d7_s63_the_kill_census_is_the_death_dust_lane_with_cull() {
        let w = world();
        let on_ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1280.0, 720.0),
            max_dust_to_draw: 6000,
        };
        // On-screen: 35 draws, 5 live dust-171 bodies.
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::ZERO);
        p.vel = Vec2::ZERO;
        let snap = crate::projectile_death_dust::DeathSnapshot::of(&p, p.vel);
        let mut dust = tr_core::particles::DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        crate::projectile_death_dust::drain(
            &[snap], &mut dust, &mut rng, &on_ctx, &w, [255, 0, 0], None,
        );
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 5);
        assert!(active.iter().all(|d| d.dust_type == 171 && d.no_gravity && d.fade_in == 1.5));
        let mut want35 = UnifiedRandom::new(7);
        for _ in 0..35 {
            let _ = want35.next();
        }
        assert_eq!(rng, want35, "on-screen 5 * (6 internals + Next(1,10))");
        // Off-screen: the cull spends no internals; 5 explicit scale draws.
        let mut q = spider(Vec2::new(5000.0, 5000.0), Vec2::ZERO);
        q.vel = Vec2::ZERO;
        let snap_off = crate::projectile_death_dust::DeathSnapshot::of(&q, q.vel);
        let mut dust_off = tr_core::particles::DustPool::new();
        let mut rng_off = UnifiedRandom::new(7);
        crate::projectile_death_dust::drain(
            &[snap_off], &mut dust_off, &mut rng_off, &on_ctx, &w, [255, 0, 0], None,
        );
        assert_eq!(dust_off.slots().iter().filter(|d| d.active).count(), 0);
        let mut want5 = UnifiedRandom::new(7);
        for _ in 0..5 {
            let _ = want5.next();
        }
        assert_eq!(rng_off, want5, "off-screen 5 * Next(1,10)");
        // The retired inline shim draws nothing (a non-degenerate compare).
        let mut a = UnifiedRandom::new(9);
        let mut b = UnifiedRandom::new(9);
        spider_kill_draws(&mut a);
        assert_eq!(
            a.next_double().to_bits(),
            b.next_double().to_bits(),
            "zero draws"
        );
    }

    /// `:78983-78994` — the hatch: Next(2,4) count, Next(5) bonus, then
    /// per spawn the X jitter BEFORE the Y jitter; the spawn rides the
    /// egg's centre with the jittered velocity.
    #[test]
    fn w4_d7_s63_the_egg_hatch_draw_order() {
        let mut egg = spider(Vec2::new(100.0, 100.0), Vec2::new(6.0, -4.0));
        egg.kind = SPIDER_EGG;
        egg.w = 16.0;
        egg.h = 16.0;
        // count 2, bonus hit (0) → 3 spawns; jitters +10/−10, +0/+5, −20/+20.
        let mut rng = ScriptRng::with_rolls(&[2, 0, 10, -10, 0, 5, -20, 20]);
        let spawns = egg_hatch(&egg, 0, &mut rng);
        assert_eq!(
            rng.draws,
            vec![(2, 4), (0, 5), (-20, 21), (-20, 21), (-20, 21), (-20, 21), (-20, 21), (-20, 21)]
        );
        assert_eq!(spawns.len(), 3);
        assert!((spawns[0].x - 108.0).abs() < 1e-6 && (spawns[0].y - 108.0).abs() < 1e-6);
        assert!((spawns[0].vx - 6.0 * 1.10).abs() < 1e-5);
        assert!((spawns[0].vy - (-4.0) * 0.90).abs() < 1e-5);
        assert!((spawns[2].vx - 6.0 * 0.80).abs() < 1e-5);
        assert!((spawns[2].vy - (-4.0) * 1.20).abs() < 1e-5);
    }

    /// `:78981` — a foreign-owned egg (or a non-egg slot) hatches nothing
    /// and draws nothing.
    #[test]
    fn w4_d7_s63_the_hatch_gate_is_kind_and_owner() {
        let mut egg = spider(Vec2::new(100.0, 100.0), Vec2::new(6.0, -4.0));
        egg.kind = SPIDER_EGG;
        egg.owner = 1;
        let mut rng = ScriptRng::with_rolls(&[]);
        assert!(egg_hatch(&egg, 0, &mut rng).is_empty());
        assert!(rng.draws.is_empty());
        egg.owner = 0;
        egg.kind = BABY_SPIDER;
        assert!(egg_hatch(&egg, 0, &mut rng).is_empty());
        assert!(rng.draws.is_empty());
    }

    /// `:17626-17713` + `:20460-20466` — a wet 379 runs the liquid arm: the
    /// full-velocity `TileCollision` (free here) then the drag ×0.5 water /
    /// ×0.25 honey / ×0.375 shimmer, and `UpdatePosition` integrates the
    /// wetVelocity; the velocity itself is unchanged (no flag, no draw).
    #[test]
    fn w4_d7_s63_the_wet_arm_drags_into_the_integrate() {
        let w = world();
        for (honey, shimmer, want) in [
            (false, false, Vec2::new(102.0, 101.0)),
            (true, false, Vec2::new(101.0, 100.5)),
            (false, true, Vec2::new(101.5, 100.75)),
        ] {
            let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(4.0, 2.0));
            p.wet = true;
            p.honey_wet = honey;
            p.shimmer_wet = shimmer;
            let mut rng = ScriptRng::with_rolls(&[]);
            spider_movement_rng(&mut p, &w, &mut rng);
            assert_eq!(p.vel, Vec2::new(4.0, 2.0), "free wet move keeps velocity");
            assert_eq!(p.pos, want, "UpdatePosition adds wetVelocity");
            assert!(rng.draws.is_empty(), "an unflagged wet move draws nothing");
        }
    }

    /// `:17626-17713` + `:18470-18480` — a wet blocked move restores the
    /// blocked axis raw (`wet_drag`), draws `Next(3)` on the changed
    /// velocity, bounces `velocity` ×−0.6, and integrates the PRE-bounce
    /// `wetVelocity` (`:20460-20463`): px 160 + 2 = 162.
    #[test]
    fn w4_d7_s63_the_wet_blocked_move_bounces_and_integrates_pre_bounce_wet_velocity() {
        let mut w = world();
        for ty in [19, 20] {
            let idx = w.index(11, ty);
            w.tiles[idx].kind = 1;
            w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = spider(Vec2::new(160.0, 304.0), Vec2::new(6.0, 0.0));
        p.wet = true;
        let mut rng = ScriptRng::with_rolls(&[0]);
        spider_movement_rng(&mut p, &w, &mut rng);
        assert_eq!(rng.draws, vec![(0, 3)], "one Next(3) on the blocked wet move");
        assert!((p.vel.x - (-3.6)).abs() < 1e-6, "6 × −0.6");
        assert_eq!(p.vel.y, 0.0);
        assert!((p.pos.x - 162.0).abs() < 1e-5, "160 + wetVelocity 2");
        assert_eq!(p.pos.y, 304.0);
    }

    /// A05 C0414 — the pool owns the `:16750-16774` gfxOffY decay ahead of
    /// the AI dispatch; `spider_step` itself must not decay a second time.
    /// On the owner-inactive tick the old inline copy still decayed the lift
    /// (it ran before the owner gate), so a 4-px lift must stay 4 here.
    #[test]
    fn a5_c0414_spider_step_leaves_gfx_off_y_decay_to_the_pool() {
        let w = world();
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(3.0, 0.0));
        p.gfx_off_y = 4.0;
        p.step_speed = 1.0;
        spider_step(&mut p, &w, &[], false);
        assert_eq!(p.gfx_off_y, 4.0, "no in-AI decay (the pool decays once)");
    }

    /// A05 C0415 — a wet slope-only snap (position pulled onto the ramp,
    /// velocity unchanged) sets C# `flag` (`:17690-17705`) and consumes the
    /// `Next(3)` draw + reaches the 379 bounce arm (`:17964`/`:18470`).
    #[test]
    fn a5_c0415_wet_slope_snap_draws_next3_and_bounces() {
        let mut w = world();
        let idx = w.index(10, 20);
        w.tiles[idx].kind = 1;
        w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tiles[idx].set_slope(1);
        let mut p = spider(Vec2::new(160.0, 311.0), Vec2::ZERO);
        p.wet = true;
        let mut rng = ScriptRng::with_rolls(&[0]);
        spider_movement_rng(&mut p, &w, &mut rng);
        assert_eq!(rng.draws, vec![(0, 3)], "the slope snap flags the wet move");
        assert_eq!(p.pos, Vec2::new(160.0, 310.0), "pulled onto the ramp");
        assert_eq!(p.vel, Vec2::ZERO, "zero velocity does not bounce");
    }

    /// C0908 — `Projectile.cs:17803-17806` / `:19879-19884`: the per-step
    /// and tail `Collision.SwitchTiles(..., 4)` gates compare the owner
    /// with `Main.myPlayer` (`p.local_owner`), not the literal 0.
    #[test]
    fn a5_c0908_spider_switch_tiles_gate_uses_local_owner() {
        let w = world();
        // Local owner slot 2: a locally-owned spider queues the tail switch.
        let mut p = spider(Vec2::new(100.0, 100.0), Vec2::new(3.0, 0.0));
        p.owner = 2;
        p.local_owner = 2;
        let mut rng = ScriptRng::with_rolls(&[]);
        spider_movement_rng(&mut p, &w, &mut rng);
        assert_eq!(p.pos, Vec2::new(103.0, 100.0));
        assert_eq!(p.wants_boulder_switches.len(), 1, "local owner 2 queues");
        // Owner 0 is a FOREIGN slot when local_owner is 2: no switch.
        let mut foreign0 = spider(Vec2::new(100.0, 100.0), Vec2::new(3.0, 0.0));
        foreign0.owner = 0;
        foreign0.local_owner = 2;
        let mut rng = ScriptRng::with_rolls(&[]);
        spider_movement_rng(&mut foreign0, &w, &mut rng);
        assert!(
            foreign0.wants_boulder_switches.is_empty(),
            "owner 0 is not local when Main.myPlayer is 2"
        );
        // Wet arm tail switch uses the same local-owner gate.
        let mut wet = spider(Vec2::new(100.0, 100.0), Vec2::new(4.0, 2.0));
        wet.wet = true;
        wet.owner = 3;
        wet.local_owner = 3;
        let mut rng = ScriptRng::with_rolls(&[]);
        spider_movement_rng(&mut wet, &w, &mut rng);
        assert_eq!(wet.wants_boulder_switches.len(), 1, "wet local owner 3 queues");
        let mut wet_foreign = spider(Vec2::new(100.0, 100.0), Vec2::new(4.0, 2.0));
        wet_foreign.wet = true;
        wet_foreign.owner = 0;
        wet_foreign.local_owner = 3;
        let mut rng = ScriptRng::with_rolls(&[]);
        spider_movement_rng(&mut wet_foreign, &w, &mut rng);
        assert!(wet_foreign.wants_boulder_switches.is_empty(), "wet owner 0 is foreign");
    }
}
