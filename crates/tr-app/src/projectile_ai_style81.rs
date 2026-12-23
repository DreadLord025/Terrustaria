//! W4-d9 aiStyle 81 — the InfluxWaver 451's melee wave (`AI()`'s inline arm
//! `Projectile.cs:31482-31704`). Census: aiStyles 82/83/84/85/88 were armed
//! on main; 81 was a gap (the row + id landed with the W4-d9 census commit).
//!
//! The four-leg state machine (`ai[0]`):
//! * `-1` the launch fade (`:31487-31524`): tileCollide on, the localAI[0]
//!   counter, the speed-scaled alpha ramp to 75 then the hand-off to 0.
//! * `0` the pulse (`:31525-31575`): the alpha oscillation 0↔75 via the
//!   localAI[1] direction latch.
//! * `1..1+penetrate` the homing teleport (`:31576-31642`): tileCollide off,
//!   the alpha ramp + the 0.98/speed velocity decay, the nearest-chaseable
//!   scan, the random-angle teleport at alpha 255 and the target-velocity
//!   ride.
//! * `1+penetrate..1+2·penetrate` the strike decay (`:31643-31701`): the
//!   0.9 scale, the ai[1] counter, the alpha/velocity fade and the kill.
//!
//! The supporting seams (the C# sites outside `AI()`):
//! * the on-hit `ai[0]` ladder — `Damage_PVE_Inner`'s type-451 arm
//!   (`:14043-14057`): the first hit adds penetrate, later hits subtract
//!   penetrate+1, `ai[1]` resets, the walk stops.
//! * the no-damage window — `Damage_CanDealDamage`'s 451 clause (`:12394`).
//! * the tile bounce — `HandleMovement`'s type-451 arm (`:18127-18133`):
//!   a contact arms `ai[0]=1` and halves the velocity.
//!
//! Movement: the AI body carries no `position += velocity` of its own (the
//! C# `HandleMovement` integrates it, `:17025`); the dispatch runs the
//! generic `kill_step` after the arm, with the type-451 bounce override on
//! a tile contact. The homing/strike legs set `tileCollide = false`, so the
//! free-move branch applies; the launch/pulse legs keep it true.
//!
//! RNG contract (the `UpdateProjectiles` stream): the dust bodies are
//! skipped (no dust layer), but each body's internal `NewDust` six-draw
//! default block IS consumed in the C#'s order — the launch/pulse
//! `SelectRandom(226,229)` + `NewDust` + `Next(6)` noGravity gate
//! (`:31491-31507`/`:31529-31545`), the homing `Next(3)` gate + `NewDust`
//! (`:31627-31641`) and the strike `SelectRandom` + `NewDust`
//! (`:31690-31700`). The ONE state-bearing draw is the teleport angle's
//! `NextDouble` (`:31614`).
//!
//! Code-only round (W4-d9): the witness tests below are WRITTEN NOT RUN.

use std::f32::consts::PI;

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::particles::{DustPool, SpawnCtx};
use tr_core::World;

use crate::npc::Npc;
use crate::projectile::{chaseable, npc_center, Projectile, INFLUX_WAVER};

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

/// `Vector2.ToRotation` (`Utils.cs:1721-1724`): the double `Math.Atan2` cast
/// to f32 (the `projectile_ai_sword_styles::to_rotation` seam; glam's f32
/// `to_angle` is <=1 ulp off).
fn to_rotation(v: Vec2) -> f32 {
    (v.y as f64).atan2(v.x as f64) as f32
}

/// `Utils.SelectRandom<int>(Main.rand, 226, 229)` (`Utils.cs:2620-2623`):
/// `choices[Next(choices.Length)]` — one `Next(2)` draw. The dust colour is
/// a skipped visual; the draw is consumed in order.
#[allow(dead_code)] // superseded by the style81 emitter on the live path (c18994)
fn influx_dust_colour(rng: &mut dyn DropRng) {
    let _ = rng.next_range(0, 2);
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`):
/// the two box `Next(w-4)`/`Next(h-4)` (dimensions clamped to 5,
/// `:162-169`), the velocity `Next(-20, 21)` pair, the frame `Next(3)`,
/// then the scale `Next(-20, 21)`. The dust body is a skipped visual: the
/// off-screen cull (`:102-108`, the 10×10 box against the screen padded by
/// `400*(1-dCount)`) and the slot-scan pressure bands (`:121-155`) depend
/// on the unmodelled `Main.dust` occupancy / screen and stay with the dust
/// layer — an accepted deviation (the staged `projectile_dust::
/// style81_influx_spark_451` rides `DustPool::new_dust`, which models
/// both). `NewDust` is called with a `4 * 2` box (`:31500`).
#[allow(dead_code)]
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

/// The nearest chaseable NPC within `range` of the projectile's centre
/// (`:31587-31601` / `:31671-31685`): `(index, centre)`, index −1 if none.
fn nearest_chaseable(p: &Projectile, npcs: &[Npc], range: f32) -> (i32, Vec2) {
    let c = center(p);
    let mut best = -1i32;
    let mut best_center = c;
    let mut best_dist = range;
    for (i, n) in npcs.iter().enumerate() {
        if !chaseable(n) {
            continue;
        }
        let nc = npc_center(n);
        let d = vec_length(nc - c);
        if d < best_dist {
            best_dist = d;
            best_center = nc;
            best = i as i32;
        }
    }
    (best, best_center)
}

/// `AI()`'s aiStyle-81 arm (`Projectile.cs:31482-31704`). `npcs` is the live
/// NPC list (the homing scan), `rng` the `UpdateProjectiles` stream.
pub(crate) fn ai_influx_waver(
    p: &mut Projectile,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `:31484-31486` — the penetrate snapshot + the speed scale.
    let num618 = p.penetrate;
    let num619 = (vec_length(p.vel) / 11.0).max(1.0);
    if p.ai[0] == -1.0 {
        // `:31487-31524` — the launch fade.
        p.tile_collide = true;
        p.local_ai[0] += 1.0;
        if p.local_ai[0] > 7.0 {
            // `:31493-31506` — the rotated-corner spark on the live pool.
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style81_influx_spark_451(p, world, &mut d, 1.0, true);
        }
        let num624 = 0.01 * num619;
        let num625 = (5.0 * num619) as i32;
        let num626 = 75;
        let num627 = ((7.0 / num619) as i32).min(7);
        if p.local_ai[0] > num627 as f32 && p.local_ai[1] == 0.0 {
            p.scale -= num624;
            p.alpha += num625;
            if p.alpha > num626 {
                p.alpha = num626;
                p.ai[0] = 0.0;
                p.net_update = true;
            }
        }
        p.rot = to_rotation(p.vel) + PI / 4.0;
    } else if p.ai[0] == 0.0 {
        // `:31525-31575` — the pulse.
        p.tile_collide = true;
        p.local_ai[0] += 1.0;
        if p.local_ai[0] > 7.0 {
            // `:31529-31544` — the rotated-corner spark on the live pool.
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style81_influx_spark_451(p, world, &mut d, 1.0, true);
        }
        let num632 = 0.01;
        let num633 = 5;
        let num634 = num633 * 15;
        let num635 = 0;
        let num636 = ((7.0 * num619) as i32).min(7);
        if p.local_ai[0] > num636 as f32 {
            if p.local_ai[1] == 0.0 {
                p.scale -= num632;
                p.alpha += num633;
                if p.alpha > num634 {
                    p.alpha = num634;
                    p.local_ai[1] = 1.0;
                }
            } else if p.local_ai[1] == 1.0 {
                p.scale += num632;
                p.alpha -= num633;
                if p.alpha <= num635 {
                    p.alpha = num635;
                    p.local_ai[1] = 0.0;
                }
            }
        }
        p.rot = to_rotation(p.vel) + PI / 4.0;
    } else if p.ai[0] >= 1.0 && p.ai[0] < (1 + num618) as f32 {
        // `:31576-31642` — the homing teleport leg.
        p.tile_collide = false;
        let num637 = (15.0 * num619) as i32;
        let num638 = 0.98 / num619;
        p.alpha += num637;
        p.vel *= num638;
        p.local_ai[0] = 0.0;
        // `:31587-31601` — the nearest chaseable NPC within 250 px.
        let (num639, vector66) = nearest_chaseable(p, npcs, 250.0);
        if p.alpha >= 255 {
            p.alpha = 255;
            if p.ai[0] == 1.0 {
                kill(p);
                return;
            }
            if num639 >= 0 {
                p.net_update = true;
                p.ai[0] += num618 as f32;
                // `Projectile.cs:31614` — the teleport: a random
                // angle ×100 around the target, re-centred. The ONE
                // state-bearing draw. C#:
                // `((float)Main.rand.NextDouble() * ((float)Math.PI * 2f)).ToRotationVector2() * 100f`
                // — the roll rounds to f32 and the 2π multiply stays f32
                // before Math.Cos/Sin widen the angle to double.
                let angle = rng.next_double() as f32 * (PI * 2.0);
                let offset =
                    Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32) * 100.0;
                p.pos = vector66 + offset - Vec2::new(p.w, p.h) / 2.0;
                p.vel = crate::bow_launch::safe_normalize(vector66 - center(p), Vec2::ZERO) * 15.0;
                p.rot = to_rotation(p.vel) + PI / 4.0;
            } else {
                kill(p);
            }
        }
        // `:31623-31626` — ride the target's velocity.
        if p.active && num639 >= 0 {
            let n = &npcs[num639 as usize];
            p.pos += Vec2::new(n.vx, n.vy);
        }
        // `:31627-31641` — the 1/3 dust gate + the rotated-corner spark
        // (scale 0.6, unconditional noGravity) on the live pool.
        if rng.next_range(0, 3) == 0 {
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style81_influx_spark_451(p, world, &mut d, 0.6, false);
        }
    } else if p.ai[0] >= (1 + num618) as f32 && p.ai[0] < (1 + num618 * 2) as f32 {
        // `:31643-31701` — the strike decay leg.
        p.scale = 0.9;
        p.tile_collide = false;
        p.rot = to_rotation(p.vel) + PI / 4.0;
        p.ai[1] += 1.0;
        if p.ai[1] >= 15.0 {
            p.alpha += 51;
            p.vel *= 0.8;
            if p.alpha >= 255 {
                kill(p);
            }
        } else {
            p.alpha -= 125;
            if p.alpha < 0 {
                p.alpha = 0;
            }
            p.vel *= 0.98;
        }
        p.local_ai[0] += 1.0;
        // `:31668-31689` — the nearest chaseable + the velocity ride.
        let (num647, _) = nearest_chaseable(p, npcs, 250.0);
        if num647 >= 0 {
            let n = &npcs[num647 as usize];
            p.pos += Vec2::new(n.vx, n.vy);
        }
        // `:31690-31700` — the rotated-corner spark (scale 0.6) on the live
        // pool.
        {
            let mut d = crate::projectile_dust::ProjDust {
                pool: &mut *dust,
                ctx: dust_ctx,
                rng: &mut *rng,
            };
            crate::projectile_dust::style81_influx_spark_451(p, world, &mut d, 0.6, false);
        }
    }
    // `:31702-31703` — the light (skipped: the ProjLight seam owns lights).
}

/// `Damage_PVE_Inner`'s type-451 on-hit arm (`Projectile.cs:14043-14057`):
/// the first hit (`ai[0] == 0`) adds penetrate, every later hit subtracts
/// penetrate+1; `ai[1]` resets and the walk stops (`keepIterating = false`).
/// Returns true when the walk must stop.
pub(crate) fn influx_waver_on_hit(p: &mut Projectile) -> bool {
    if p.ai[0] == 0.0 {
        p.ai[0] += p.penetrate as f32;
    } else {
        p.ai[0] -= (p.penetrate + 1) as f32;
    }
    p.ai[1] = 0.0;
    p.net_update = true;
    true
}

/// `Damage_CanDealDamage`'s type-451 clause (`Projectile.cs:12394`): the
/// 451 deals no damage while `((int)(ai[0]-1)/penetrate == 0 || ai[1] < 5)
/// && ai[0] != 0`. Returns true when the hit is refused.
pub(crate) fn influx_waver_refuses_damage(p: &Projectile) -> bool {
    if p.kind != INFLUX_WAVER || p.penetrate == 0 {
        return false;
    }
    // The C# integer division `(int)(ai[0]-1f)/penetrate` truncates toward
    // zero; the C# divides by the live penetrate (a 0 would throw; the row
    // carries 3 and the guard keeps the arm-total shape for a 0 divisor).
    let q = ((p.ai[0] - 1.0) as i32) / p.penetrate;
    (q == 0 || p.ai[1] < 5.0) && p.ai[0] != 0.0
}

/// `HandleMovement`'s type-451 blocked-move arm (`Projectile.cs:18127-
/// 18133`): a tile contact arms the homing leg (`ai[0] = 1`, `ai[1] = 0`)
/// and halves the velocity. Called from the dispatch's kill_step override.
pub(crate) fn influx_waver_tile_bounce(p: &mut Projectile, last_velocity: Vec2) {
    p.ai[0] = 1.0;
    p.ai[1] = 0.0;
    p.net_update = true;
    p.vel = last_velocity / 2.0;
}

/// The 451's `HandleMovement` half (`Projectile.cs:17483-19885`), faithful
/// to the source: `lastVelocity = velocity` (`:17601`) + the default
/// `GetCollisionParams` box (`vector = position`, anchor 0.5/0.5); `flag6 =
/// true` (`:17492-17600`: not a pet, not in the `:17554` list, not
/// `decidesManualFallThrough`); the wet arm (`:17626-17713`: `TileCollision`
/// + the `wetVelocity` factor with the changed-axis restore + the
/// `!correctSlopeCollision` slope post-pass); the dry arm (`:17716-17910`:
/// `num2 = Clamp(Min(w,h), 3, 16)` = 16 px; `|velocity| > num2` runs the
/// hoik sub-step loop, else the single `TileCollision` + `SlopeCollision`
/// pass); the `flag` accumulator (`:17485` + `:17912-17915`: any slope pass
/// that shifts the box/velocity, or `lastVelocity != velocity`); the type-451
/// bounce arm (`:18127-18133`: `ai[0] = 1`, `ai[1] = 0`, `netUpdate = true`,
/// `velocity = lastVelocity / 2`); then `UpdatePosition`'s wet/dry integrate
/// (`:20454-20467`). `tileCollide = false` (the homing/strike legs) skips
/// the whole collision/flag block — only the integrate runs.
///
/// The flag block's tile-cut prologue (`:17926-18001`, the `Next(3)`
/// first-operand draw + the 484/cracked-brick walks) and the
/// `SwitchTiles(..., 4)` calls (`:17803-17806` per step, `:19879-19884`
/// tail) are threaded from the dispatch (`rng` + `local_owner`): the cut
/// walk shares `projectile_ai_falling::cut_tiles_in_flight_box` (the 451 is
/// not on the `CanCutTiles` refusal list, `:15336-15347`); the SwitchTiles
/// requests park on `wants_boulder_switches` (`flag4`/`flag5` false for
/// 451: `ForcePlateDetection[451]` is null, `ProjectileID.cs:297`).
/// `Vector2.Length`/`Distance`: the f32 squared sum, double sqrt, f32 cast.
fn vec_length(v: Vec2) -> f32 {
    ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32
}

pub(crate) fn influx_waver_move(
    p: &mut Projectile,
    world: &mut tr_core::World,
    local_owner: u8,
    rng: &mut dyn DropRng,
) {
    // `:17023` — `oldPosition = position` before `HandleMovement`.
    let old_pos = p.pos;
    // `:17802` — `flag2`: the hoik sub-step loop ran (gates the tail scan).
    let mut hoik_ran = false;
    if !p.tile_collide {
        // `UpdatePosition` (`:20454-20467`): the free move integrates the
        // (un-collided) velocity — wet integrates the `:16775` pre-AI capture.
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        return;
    }
    let last = p.vel;
    let w = p.w;
    let h = p.h;
    let mut vector = p.pos;
    let mut velocity = p.vel;
    let mut wet_vel = p.vel;
    let mut blocked = false;
    if p.wet {
        // `:17626-17713` — the wet arm: one `TileCollision` pass, the
        // `wetVelocity` factor (shimmer ×0.375 / honey ×0.25 / else ×0.5)
        // with the changed-axis restore, then the slope post-pass.
        let before = velocity;
        let tc = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            w,
            h,
            true,
            true,
        );
        velocity = Vec2::new(tc.vel[0], tc.vel[1]);
        let f = if p.shimmer_wet {
            0.375
        } else if p.honey_wet {
            0.25
        } else {
            0.5
        };
        wet_vel = velocity * f;
        if velocity.x != before.x {
            wet_vel.x = velocity.x;
        }
        if velocity.y != before.y {
            wet_vel.y = velocity.y;
        }
        // `:17670-17712` — `!correctSlopeCollision` (451 is not a pet and
        // not 1098/1105/1123), both axes (`aiStyle != 137`).
        let sc = crate::collision::slope_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            w,
            h,
            true,
        );
        if vector.x != sc.pos[0] {
            blocked = true;
        }
        if vector.y != sc.pos[1] {
            blocked = true;
        }
        if velocity.x != sc.vel[0] {
            blocked = true;
        }
        if velocity.y != sc.vel[1] {
            blocked = true;
        }
        let delta = p.pos - vector;
        vector = Vec2::new(sc.pos[0], sc.pos[1]);
        p.pos = vector + delta;
        velocity = Vec2::new(sc.vel[0], sc.vel[1]);
    } else {
        // `:17716-17910` — the dry arm.
        let num2 = (w.min(h) as i32).clamp(3, 16) as f32;
        if vec_length(velocity) > num2 {
            // `:17725-17862` — the hoik sub-step loop.
            let probe = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                true,
                true,
            );
            let mut num3 = vec_length(velocity);
            let mut dir = crate::bow_launch::safe_normalize(velocity, Vec2::ZERO);
            if probe.vel[1] == 0.0 {
                dir.y = 0.0;
            }
            let mut zero = Vec2::ZERO;
            let mut steps = 0;
            while num3 > 0.0 {
                steps += 1;
                if steps > 300 {
                    break;
                }
                // `:17748` — `vector9` snapshots the box top-left before the
                // chunk (`:17803` SwitchTiles compare).
                let vector9 = vector;
                let num6 = num3.min(num2);
                num3 -= num6;
                let chunk = dir * num6;
                let tc = crate::collision::tile_collision(
                    world,
                    [vector.x, vector.y],
                    [chunk.x, chunk.y],
                    w,
                    h,
                    true,
                    true,
                );
                vector += Vec2::new(tc.vel[0], tc.vel[1]);
                velocity = Vec2::new(tc.vel[0], tc.vel[1]);
                // `:17761-17801` — the per-step slope pass.
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [velocity.x, velocity.y],
                    w,
                    h,
                    true,
                );
                if vector.x != sc.pos[0] {
                    blocked = true;
                }
                if vector.y != sc.pos[1] {
                    blocked = true;
                }
                if velocity.x != sc.vel[0] {
                    blocked = true;
                }
                if velocity.y != sc.vel[1] {
                    blocked = true;
                }
                let delta = p.pos - vector;
                vector = Vec2::new(sc.pos[0], sc.pos[1]);
                p.pos = vector + delta;
                velocity = Vec2::new(sc.vel[0], sc.vel[1]);
                // `:17802-17806` — `flag2 = true`; the per-step `SwitchTiles`
                // (objType 4) when the box moved and the owner is local
                // (`flag4` false: 451 is not in `ForcePlateDetection`).
                // Parked for the world-sim drain (the kite/empress precedent).
                hoik_ran = true;
                if p.owner == local_owner && vector != vector9 {
                    p.wants_boulder_switches.push((
                        vector.x,
                        vector.y,
                        vector9.x,
                        vector9.y,
                        w as i32,
                        h as i32,
                        4,
                    ));
                }
                zero += velocity;
            }
            velocity = zero;
            // `:17811-17818` — the near-equal snap back to last.
            if (velocity.x - last.x).abs() < 0.0001 {
                velocity.x = last.x;
            }
            if (velocity.y - last.y).abs() < 0.0001 {
                velocity.y = last.y;
            }
            // `:17819-17861` — the post-loop slope pass.
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                true,
            );
            if vector.x != sc.pos[0] {
                blocked = true;
            }
            if vector.y != sc.pos[1] {
                blocked = true;
            }
            if velocity.x != sc.vel[0] {
                blocked = true;
            }
            if velocity.y != sc.vel[1] {
                blocked = true;
            }
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            velocity = Vec2::new(sc.vel[0], sc.vel[1]);
        } else {
            // `:17865-17909` — the single collision + slope pass.
            let tc = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                true,
                true,
            );
            velocity = Vec2::new(tc.vel[0], tc.vel[1]);
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                true,
            );
            if vector.x != sc.pos[0] {
                blocked = true;
            }
            if vector.y != sc.pos[1] {
                blocked = true;
            }
            if velocity.x != sc.vel[0] {
                blocked = true;
            }
            if velocity.y != sc.vel[1] {
                blocked = true;
            }
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            velocity = Vec2::new(sc.vel[0], sc.vel[1]);
        }
    }
    // `:17912-17915` — `lastVelocity != velocity` flags the move.
    if last != velocity {
        blocked = true;
    }
    p.vel = velocity;
    if blocked {
        // `:17926-18001` — the flag block's tile-cut prologue runs BEFORE
        // the type-451 arm: the 484 walk, then the unconditional
        // `Main.rand.Next(3)` draw (the first `&&` operand) and the
        // CrackedBricks walk on a 0 roll. `p.pos`/`p.vel` are the
        // post-collision values the C# box reads; the owner/friendly/damage
        // gate lives in `cut_tiles_in_flight_box`.
        crate::projectile_ai_falling::cut_tiles_in_flight_box(p, world, local_owner, rng, false);
        let cut_roll = rng.next_range(0, 3);
        if cut_roll == 0 {
            crate::projectile_ai_falling::cut_tiles_in_flight_box(p, world, local_owner, rng, true);
        }
        // `:18127-18133` — the type-451 arm: arm the homing leg and halve
        // the LAST velocity.
        influx_waver_tile_bounce(p, last);
    }
    // `UpdatePosition` (`:20454-20467`): wet integrates the scaled
    // `wetVelocity`, dry the (post-bounce) velocity.
    if p.wet {
        p.pos += wet_vel;
    } else {
        p.pos += p.vel;
    }
    // `:19879-19884` — the tail `SwitchTiles` (objType 4): `!flag2`,
    // `!flag4` (451 not in `ForcePlateDetection`), local owner,
    // `tileCollide | flag5` (flag5 false) and a moved box. The default 451
    // collision params (`resizeAnchor` 0.5/0.5, `colW`=w, `colH`=h) make
    // `vector25 = Size/2 - (w,h)*0.5` zero, so the scan box is `position`.
    if !hoik_ran && p.owner == local_owner && p.pos != old_pos {
        p.wants_boulder_switches.push((
            p.pos.x,
            p.pos.y,
            old_pos.x,
            old_pos.y,
            w as i32,
            h as i32,
            4,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::World;
    use tr_core::TILE_PX;

    struct Recorder {
        draws: Vec<(i32, i32)>,
        floats: usize,
        next: i32,
    }
    impl Recorder {
        fn new(next: i32) -> Self {
            Self { draws: Vec::new(), floats: 0, next }
        }
    }
    impl DropRng for Recorder {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.next
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.5
        }
    }

    fn on_ctx() -> SpawnCtx {
        SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(8192.0, 4096.0),
            max_dust_to_draw: 6000,
            ..SpawnCtx::default()
        }
    }

    fn proj(vx: f32, vy: f32) -> Projectile {
        let d = proj_data(INFLUX_WAVER).expect("the 451 row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = INFLUX_WAVER;
        p.owner = 0;
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::new(vx, vy);
        p.w = d.w;
        p.h = d.h;
        p.damage = 40;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.max_penetrate = d.penetrate;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.tile_collide = d.tile_collide;
        p.melee = d.melee;
        p
    }

    /// The row matches `SetDefaults` verbatim (`Projectile.cs:5266-5276`).
    #[test]
    fn w4_d9_the_influx_row_matches_set_defaults() {
        let d = proj_data(INFLUX_WAVER).unwrap();
        assert_eq!((d.w, d.h), (16.0, 16.0));
        assert_eq!(d.ai_style, 81);
        assert!(d.melee);
        assert_eq!(d.penetrate, 3);
        assert_eq!(d.alpha, 255);
        assert!((d.light - 0.2).abs() < 1e-6);
        assert!(d.tile_collide);
        assert_eq!(d.time_left, 3600);
    }

    /// The launch fade hands off to ai[0]=0 at alpha 75.
    #[test]
    fn w4_d9_the_influx_launch_fade_hands_off() {
        let mut p = proj(11.0, 0.0);
        p.ai[0] = -1.0;
        p.alpha = 255;
        let mut rng = Recorder::new(1);
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = DustPool::new();
        // num619 = max(1, 11/11) = 1; num627 = min(7, 7/1) = 7. The fade
        // starts at localAI[0] > 7; alpha 255 + 5 > 75 clamps to 75 and
        // hands off on the first fade tick (the 8th).
        for _ in 0..8 {
            ai_influx_waver(&mut p, &[], &mut rng, &w, &mut pool, &ctx);
        }
        assert_eq!(p.ai[0], 0.0, "the launch hands off at alpha 75");
        assert_eq!(p.alpha, 75);
        assert!(p.net_update);
    }

    /// The pulse oscillates alpha 0↔75 via localAI[1].
    #[test]
    fn w4_d9_the_influx_pulse_oscillates() {
        let mut p = proj(11.0, 0.0);
        p.ai[0] = 0.0;
        p.alpha = 0;
        p.local_ai[0] = 8.0; // past the num636 = min(7, 7*1) = 7 threshold
        let mut rng = Recorder::new(1);
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = DustPool::new();
        // 15 ticks of +5 reach alpha 75; the flip fires at alpha > 75, so
        // the 16th tick clamps back to 75 and sets localAI[1] = 1.
        for _ in 0..16 {
            ai_influx_waver(&mut p, &[], &mut rng, &w, &mut pool, &ctx);
        }
        assert_eq!(p.alpha, 75);
        assert_eq!(p.local_ai[1], 1.0);
        for _ in 0..15 {
            ai_influx_waver(&mut p, &[], &mut rng, &w, &mut pool, &ctx);
        }
        assert_eq!(p.alpha, 0);
        assert_eq!(p.local_ai[1], 0.0);
    }

    /// The on-hit ladder: first hit adds penetrate, later hits subtract
    /// penetrate+1; ai[1] resets and the walk stops.
    #[test]
    fn w4_d9_the_influx_on_hit_ladder() {
        let mut p = proj(11.0, 0.0);
        p.penetrate = 3;
        p.ai[0] = 0.0;
        p.ai[1] = 9.0;
        assert!(influx_waver_on_hit(&mut p));
        assert_eq!(p.ai[0], 3.0, "the first hit adds penetrate");
        assert_eq!(p.ai[1], 0.0);
        assert!(influx_waver_on_hit(&mut p));
        assert_eq!(p.ai[0], -1.0, "the second hit subtracts penetrate+1");
    }

    /// The no-damage window: ai[0]=0 always deals; the q==0 band and the
    /// ai[1]<5 window refuse.
    #[test]
    fn w4_d9_the_influx_damage_window() {
        let mut p = proj(11.0, 0.0);
        p.penetrate = 3;
        p.ai[0] = 0.0;
        assert!(!influx_waver_refuses_damage(&p), "ai[0]=0 always deals");
        p.ai[0] = 1.0; // (1-1)/3 = 0 → refuse
        p.ai[1] = 9.0;
        assert!(influx_waver_refuses_damage(&p));
        p.ai[0] = 4.0; // (4-1)/3 = 1, ai[1]=9 ≥ 5 → deal
        assert!(!influx_waver_refuses_damage(&p));
        p.ai[1] = 4.0; // ai[1] < 5 → refuse
        assert!(influx_waver_refuses_damage(&p));
    }

    /// The tile bounce arms ai[0]=1 and halves the velocity.
    #[test]
    fn w4_d9_the_influx_tile_bounce() {
        let mut p = proj(11.0, 0.0);
        influx_waver_tile_bounce(&mut p, Vec2::new(10.0, 4.0));
        assert_eq!(p.ai[0], 1.0);
        assert_eq!(p.ai[1], 0.0);
        assert_eq!(p.vel, Vec2::new(5.0, 2.0));
        assert!(p.net_update);
    }

    /// The homing teleport: at alpha 255 with a target, ai[0] jumps by
    /// penetrate and the position teleports around the target.
    #[test]
    fn w4_d9_the_influx_homing_teleport() {
        let mut p = proj(11.0, 0.0);
        p.penetrate = 3;
        p.ai[0] = 2.0; // the homing band (1..4), not the first-hit kill
        p.alpha = 250;
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 300.0, 160.0, 1, 0.0);
        n.hp = n.max_hp;
        let npcs = vec![n];
        let mut rng = Recorder::new(1);
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = DustPool::new();
        ai_influx_waver(&mut p, &npcs, &mut rng, &w, &mut pool, &ctx);
        assert_eq!(p.ai[0], 5.0, "the teleport jumps ai[0] by penetrate");
        assert!(p.net_update);
        assert_eq!(rng.floats, 1, "the teleport's one NextDouble");
        // The position is 100 px from the target's centre.
        let nc = npc_center(&npcs[0]);
        let d = (center(&p) - nc).length();
        assert!((d - 100.0).abs() < 1.0, "the teleport lands 100 px out: {d}");
    }

    /// c1980 — `Projectile.cs:31614`: the teleport angle is
    /// `((float)Main.rand.NextDouble() * ((float)Math.PI * 2f))` — the roll
    /// rounds to f32 and the 2π multiply stays f32 before Math.Cos/Sin
    /// widen the angle. The old f64 angle lands ~4.7e-5 px off this roll.
    #[test]
    fn c1980_the_influx_teleport_angle_rounds_in_f32() {
        struct RollRng(f64);
        impl DropRng for RollRng {
            fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
                1
            }
            fn next_float(&mut self) -> f32 {
                0.5
            }
            fn next_double(&mut self) -> f64 {
                self.0
            }
        }
        let roll = 0.65097037037037_f64;
        let f_angle = roll as f32 * (PI * 2.0);
        let expected = Vec2::new(
            (f_angle as f64).cos() as f32,
            (f_angle as f64).sin() as f32,
        ) * 100.0;
        let old_angle = roll * (PI as f64 * 2.0);
        let old = Vec2::new(old_angle.cos() as f32, old_angle.sin() as f32) * 100.0;
        let mut p = proj(11.0, 0.0);
        p.penetrate = 3;
        p.ai[0] = 2.0;
        p.alpha = 250;
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 300.0, 160.0, 1, 0.0);
        n.hp = n.max_hp;
        let npcs = vec![n];
        let mut rng = RollRng(roll);
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = DustPool::new();
        ai_influx_waver(&mut p, &npcs, &mut rng, &w, &mut pool, &ctx);
        let nc = npc_center(&npcs[0]);
        let expected_pos = nc + expected - Vec2::new(p.w, p.h) / 2.0;
        let old_pos = nc + old - Vec2::new(p.w, p.h) / 2.0;
        assert_eq!(p.pos, expected_pos, "the f32-angle teleport offset");
        assert_ne!(p.pos, old_pos, "not the f64-angle teleport offset");
    }

    /// c1981 — `Collision.TileCollision` clips to the tile face and the
    /// `:18127-18133` arm halves the LAST velocity; `UpdatePosition` adds
    /// the halved value (`Projectile.cs:17865`, `:20454-20467`).
    #[test]
    fn c1981_the_influx_single_pass_clips_and_bounces_on_last() {
        let mut w = World::new("t".into(), 512, 256);
        for y in 18..24 {
            let i = w.index(22, y);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut p = proj(11.0, 0.0);
        p.pos = Vec2::new(330.0, 320.0); // right edge 346, wall at 352
        p.tile_collide = true;
        let mut rng = Recorder::new(1);
        influx_waver_move(&mut p, &mut w, 0, &mut rng);
        // TileCollision: 352 − (330 + 16) = 6.0 (clip); last = 11.
        // flag: last != velocity → 451 arm: vel = 11 / 2 = 5.5.
        // UpdatePosition: 330 + 5.5 = 335.5.
        assert_eq!(p.vel, Vec2::new(5.5, 0.0), "the 451 arm halves the last X");
        assert_eq!(p.pos, Vec2::new(335.5, 320.0), "UpdatePosition adds the halved X");
        assert_eq!(p.ai[0], 1.0, "the homing leg arms");
        assert_eq!(p.ai[1], 0.0);
        assert!(p.net_update);
        // `:17964` — the flagged move's unconditional Next(3) prologue draw.
        assert_eq!(rng.draws, vec![(0, 3)], "the flagged move draws Next(3)");
    }

    /// c18647 — `:17926-18001`: the flagged move's cut prologue runs BEFORE
    /// the 451 arm: the 484 walk on every blocked tick, then the `Next(3)`
    /// roll and the CrackedBricks (481-483) walk on a 0. The gate is
    /// `owner == local_owner && friendly|hostile && damage > 0`.
    #[test]
    fn c18647_the_blocked_influx_move_cuts_484_and_cracked_on_zero() {
        let mut w = World::new("t".into(), 512, 256);
        for y in 18..24 {
            let i = w.index(22, y);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let put = |w: &mut World, x: i32, y: i32, kind: u16| {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        };
        put(&mut w, 21, 19, 484);
        put(&mut w, 21, 20, 481);
        let mut p = proj(11.0, 0.0);
        p.friendly = true;
        p.pos = Vec2::new(330.0, 320.0);
        p.tile_collide = true;
        let mut rng = Recorder::new(0);
        influx_waver_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(rng.draws, vec![(0, 3)], "one Next(3) draw");
        assert!(!w.tile(21, 19).unwrap().active(), "484 cut on the flagged move");
        assert!(!w.tile(21, 20).unwrap().active(), "cracked brick cut on roll 0");
        // Roll 1 keeps the cracked brick but still cuts the 484.
        let mut w2 = World::new("t".into(), 512, 256);
        for y in 18..24 {
            let i = w2.index(22, y);
            w2.tiles[i] = Tile { kind: 1, ..Default::default() };
            w2.tiles[i].flags |= FLAG_ACTIVE;
        }
        put(&mut w2, 21, 19, 484);
        put(&mut w2, 21, 20, 481);
        let mut p2 = proj(11.0, 0.0);
        p2.friendly = true;
        p2.pos = Vec2::new(330.0, 320.0);
        p2.tile_collide = true;
        let mut rng2 = Recorder::new(1);
        influx_waver_move(&mut p2, &mut w2, 0, &mut rng2);
        assert_eq!(rng2.draws, vec![(0, 3)]);
        assert!(!w2.tile(21, 19).unwrap().active(), "484 cut");
        assert!(w2.tile(21, 20).unwrap().active(), "roll 1 keeps the cracked brick");
    }

    /// c1981 — a slope shift alone marks `flag` (`:17886-17900`,
    /// `:17912-17915`) even when the velocity is unchanged, so the 451 arm
    /// still fires; the box follows the ramp (`Collision.SlopeCollision`).
    #[test]
    fn c1981_the_influx_slope_shift_flags_and_arms_the_homing_leg() {
        let mut w = World::new("t".into(), 512, 256);
        let i = w.index(20, 28);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].set_slope(1);
        let mut p = proj(0.0, 0.0);
        p.pos = Vec2::new(320.0, 433.0); // 16×16 box, feet 449, ramp 448
        p.tile_collide = true;
        let mut rng = Recorder::new(1);
        influx_waver_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(p.pos, Vec2::new(320.0, 432.0), "pulled up onto the ramp");
        assert_eq!(p.ai[0], 1.0, "the slope shift flags the move");
        assert_eq!(p.vel, Vec2::ZERO, "0 / 2 stays zero");
        assert_eq!(rng.draws, vec![(0, 3)], "the slope flag draws Next(3)");
    }

    /// c1981 — the wet arm (`Projectile.cs:17626-17713` + `:20454-20467`):
    /// `wetVelocity` is the post-collision velocity scaled by the liquid
    /// factor, `velocity` keeps the full value, and `UpdatePosition` adds
    /// `wetVelocity` (shimmer ×0.375 / honey ×0.25 / water ×0.5).
    #[test]
    fn c1981_the_influx_wet_arm_scales_the_integrate() {
        let mut w = World::new("t".into(), 512, 256);
        let mut p = proj(10.0, 2.0);
        p.pos = Vec2::new(320.0, 320.0);
        p.tile_collide = true;
        p.wet = true; // water ×0.5
        let mut rng = Recorder::new(1);
        influx_waver_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(p.vel, Vec2::new(10.0, 2.0), "velocity keeps the full value");
        assert_eq!(p.pos, Vec2::new(325.0, 321.0), "UpdatePosition adds ×0.5");
        assert_eq!(p.ai[0], 0.0, "a free wet move does not bounce");
        let mut s = proj(10.0, 2.0);
        s.pos = Vec2::new(320.0, 320.0);
        s.tile_collide = true;
        s.wet = true;
        s.shimmer_wet = true; // ×0.375
        influx_waver_move(&mut s, &mut w, 0, &mut rng);
        assert_eq!(s.pos, Vec2::new(323.75, 320.75), "shimmer ×0.375");
        let mut h = proj(10.0, 2.0);
        h.pos = Vec2::new(320.0, 320.0);
        h.tile_collide = true;
        h.wet = true;
        h.honey_wet = true; // ×0.25
        influx_waver_move(&mut h, &mut w, 0, &mut rng);
        assert_eq!(h.pos, Vec2::new(322.5, 320.5), "honey ×0.25");
    }

    /// c1981 — the dry sub-step loop (`:17725-17810`): a 20 px free move
    /// runs two 16 px chunks, snaps back to `lastVelocity` (no flag → no
    /// bounce), and `UpdatePosition` integrates the full 20 px.
    #[test]
    fn c1981_the_influx_fast_move_takes_the_substep_loop() {
        let mut w = World::new("t".into(), 512, 256);
        let mut p = proj(20.0, 0.0);
        p.pos = Vec2::new(320.0, 100.0);
        p.tile_collide = true;
        let mut rng = Recorder::new(1);
        influx_waver_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(p.pos, Vec2::new(340.0, 100.0), "the full 20 px integrates");
        assert_eq!(p.vel, Vec2::new(20.0, 0.0), "the snap restores last");
        assert_eq!(p.ai[0], 0.0, "no flag, no bounce");
        assert!(!p.net_update);
        assert!(rng.draws.is_empty(), "no flag, no Next(3)");
    }

    /// c1981 — the free-move leg (`tileCollide = false`) skips the whole
    /// collision block and integrates raw.
    #[test]
    fn c1981_the_influx_free_move_integrates_raw() {
        let mut w = World::new("t".into(), 512, 256);
        for y in 18..24 {
            let i = w.index(22, y);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut p = proj(11.0, -3.0);
        p.pos = Vec2::new(330.0, 320.0);
        p.tile_collide = false;
        let mut rng = Recorder::new(1);
        influx_waver_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(p.pos, Vec2::new(341.0, 317.0));
        assert_eq!(p.vel, Vec2::new(11.0, -3.0));
        assert_eq!(p.ai[0], 0.0);
    }
}
