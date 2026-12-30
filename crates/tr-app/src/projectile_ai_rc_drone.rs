//! W4-d80 — the RC-car (1105, aiStyle 205) and Jim's-drone (1020, aiStyle 195)
//! engine loops: the full AI machines (verbatim from the W4-d21 / W4-d20
//! census ports) plus the tracked-sound ensure/follow the deferred census
//! (research/64) left unwired. The `SoundID.RCCar` / `SoundID.JimsDrone`
//! loops are continuous volume/pitch trackers: the `localAI[0]` steer-age
//! and `localAI[1]` engine-speed lerp feed the envelope, the ensure plays
//! the loop into `localAI[2]` and the per-tick follow re-points it.
//!
//! The sound rides the `ProjTrackedCue::EngineLoop` queue (the
//! `wants_sound` convention): the arm computes the envelope and queues the
//! ensure+follow every tick; the sim drain owns the pool dance. The
//! `ProjectileAudioTracker` condition folds to the shared atomic (the
//! census fold 4, the bomb-fuse precedent) — the slot's death flips it false.
//! The drone's `Kill()` also stops the loop explicitly (`:70863`); the
//! RC car's does not (`:70855-70864` — only the 1020 arm stops).
//!
//! ZERO gameplay draws on the sound path — the variation/pitch picks ride the
//! two audio-only statics. The AI machines' dust bodies spawn on the live
//! `DustPool` through the `projectile_dust::ProjDust` seam, so every
//! `Dust.NewDust*` call runs its pool-pressure band rolls (`Dust.cs:121-155`)
//! and its six `Main.rand` internals on the same `UpdateProjectiles` stream
//! as the explicit gates (B479-2: the jump toggle, the wall exhaust, the
//! landing puffs and the drone's ground probe).
//!
//! CODE-ONLY MODE (W4-d80): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked).

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::World;

use crate::projectile::{
    remap, rotate, rotation_vector, wrap_angle, ProjTrackedCue, Projectile, JIMS_DRONE,
    REMOTE_CONTROL_CAR,
};

/// The engine-loop volume/pitch envelope (`Projectile.cs:38902-38917` /
/// `:38936-38951` / `:41667-41682` — the three sites share the formula):
/// `num = Remap(lai0, 0, 5, 0, 1) * Remap(lai0, 5, 15, 1, 0)` (the steer-age
/// ramp), `vol = Clamp(Max(Remap(lai1, 0, 100, 0, 25), num * 12), 0, 100)`
/// (the engine-speed floor), `pitch = Clamp(Remap(lai1, 0, 100, -1, 1) +
/// num, -1, 1)`. Draw-free.
fn engine_envelope(lai0: f32, lai1: f32) -> (f32, f32) {
    let num = remap(lai0, 0.0, 5.0, 0.0, 1.0) * remap(lai0, 5.0, 15.0, 1.0, 0.0);
    let vol = remap(lai1, 0.0, 100.0, 0.0, 25.0).max(num * 12.0).clamp(0.0, 100.0);
    let pitch = (remap(lai1, 0.0, 100.0, -1.0, 1.0) + num).clamp(-1.0, 1.0);
    (vol, pitch)
}
/// `AI_205_RemoteControlCar` (`Projectile.cs:38715-39115`) — the RC car
/// (1105): the owner's input bits pack into `ai[0]`, the car drives on the
/// ground (the slope-tilt + the left/right accel + the jump) or flies on a
/// wall (the up/down thrust + the left/right turn) while the "fly" bit is
/// set. The `localAI[0]` fly-time counter, the `localAI[1]` engine-speed
/// lerp and the `localAI[2]` tracked-sound slot are the state; the sound
/// bodies ride the `EngineLoop` cue (W4-d80): the envelope + the
/// ensure/follow into `localAI[2]`.
///
/// The input-pack gate reads `owner == Main.myPlayer` (`:38731`), folded to
/// `p.owner == local_owner` (C0413); `gravDir == -1` is unreachable
/// (upright-only). The input bits read the live player's control flags (the
/// `LocalInputCache` stand-in).
///
/// Dust: the jump toggle's 2 type-226 `NewDustDirect` bodies, the wall
/// exhaust's type-31 pair and the landing burst's type-31 pair stay skipped
/// as BODIES, but their six `NewDust` internals are consumed on the caller's
/// stream (B479-2).
///
/// Wired: the aiStyle-205 arm at `projectile.rs:44957` dispatches to this
/// copy (the W4-d80 rewrite that owns the `EngineLoop{RCCar}` cue and the
/// full `NewDust` internals).
pub(crate) fn ai_remote_control_car(
    p: &mut Projectile,
    world: &World,
    player: Option<&crate::player::Player>,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    ai_remote_control_car_owned(p, world, player, rng, dust, dust_ctx, 0);
}

/// C0413 — the owner-aware form: `local_owner` is `Main.myPlayer`, compared
/// against `p.owner` for the owner-only input-pack block (`:38731`). The
/// 6-arg [`ai_remote_control_car`] above is the compatibility wrapper
/// (`local_owner = 0`); the pool's aiStyle-205 dispatch in `projectile.rs`
/// should call this form with `local_owner`.
pub(crate) fn ai_remote_control_car_owned(
    p: &mut Projectile,
    world: &World,
    player: Option<&crate::player::Player>,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    local_owner: u8,
) {
    // c18503 — the dust seam (the `projectile_dust::ProjDust` bundle): the
    // C# `Dust.NewDustDirect`/`NewDustPerfect` bodies below spawn on the
    // pool instead of only consuming their internal draws.
    let mut d = crate::projectile_dust::ProjDust { pool: dust, ctx: dust_ctx, rng };
    // `:38725-38730` — the dead-owner kill flag.
    let mut kill = player.is_some_and(|pl| pl.dead);
    // `:38731-38773` — the owner-gated input pack (`owner == Main.myPlayer`).
    if p.owner == local_owner {
        // `:38733-38737` — the space-height kill.
        if p.pos.y - p.h <= 640.0 {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return;
        }
        // `:38738-38741` — the held-item gate (5738 = the RC Car item). The
        // C# reads `Main.player[owner]` unconditionally; an absent player is
        // the inactive slot (held type 0 → the gate fails → kill).
        let held = player.map_or(0, |pl| pl.held_item_kind);
        if held != 5738 {
            kill = true;
        }
        // `:38742-38771` — the input bit pack. gravDir is 1 (flag4 false).
        // An absent player's control flags are all false (the inactive slot).
        let bits = p.ai[0] as u8;
        let flag2 = bits & (1 << 4) != 0; // the jump latch
        let mut flag3 = bits & (1 << 5) != 0; // the fly mode
        let mut out: u8 = 0;
        // A05-0075 / `Projectile.cs:38747` — the C# reads
        // `player.LocalInputCache` (snapshot before the operating-entity
        // zeroing); `sync_input` returns that cache while operating.
        let (cl, cr, cu, cd, cj) = match player {
            Some(pl) => {
                let c = pl.sync_input();
                (
                    c.control_left,
                    c.control_right,
                    c.control_up,
                    c.control_down,
                    c.control_jump,
                )
            }
            None => (false, false, false, false, false),
        };
        if cl {
            out |= 1 << 0;
        }
        if cr {
            out |= 1 << 1;
        }
        if cu {
            out |= 1 << 2;
        }
        if cd {
            out |= 1 << 3;
        }
        if cj {
            out |= 1 << 4;
        }
        // `:38753-38763` — the jump press toggles fly: the legacy
        // `SoundEngine.PlaySound(22)` (int overload, default Style 1, case 22
        // single-voice "Unlock", draw-free) then `flag3 = !flag3` and 2
        // type-226 `Dust.NewDustDirect(position, width, height, 226)` bodies
        // with `noLightEmittance = true`, `scale = 0.6f`, `noGravity = true`
        // on each (c18503).
        if !flag2 && cj && p.vel.y != 0.0 {
            // `:38755` — the unpositioned int-overload cue (x/y sentinel -1).
            p.wants_sound = Some((22, 1, -1.0, -1.0, 0.0, 1.0));
            flag3 = !flag3;
            for _ in 0..2 {
                let idx = dust_direct(&mut d, world, p.pos, p.w as i32, p.h as i32, 226);
                if let Some(slot) = d.pool.slots_mut().get_mut(idx) {
                    slot.no_light_emittance = true;
                    slot.scale = 0.6;
                    slot.no_gravity = true;
                }
            }
        }
        if flag3 {
            out |= 1 << 5;
        }
        let num = out as f32;
        if p.ai[0] != num {
            p.ai[0] = num;
            p.net_update = true;
        }
        // `:38772` — DroneCameraTracker.Track is the camera skip.
    }
    // `:38774-38778` — the dead-owner / wrong-item kill.
    if kill {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return;
    }
    // `:38779-38787` — unpack the input bits.
    let bits = p.ai[0] as u8;
    p.rot = p.ai[1];
    let flag5 = bits & (1 << 0) != 0; // left
    let flag6 = bits & (1 << 1) != 0; // right
    let flag7 = bits & (1 << 2) != 0; // up
    let flag8 = bits & (1 << 3) != 0; // down
    let flag9 = bits & (1 << 4) != 0; // jump
    let flag10 = bits & (1 << 5) != 0; // fly
    let flag11 = flag5 | flag6 | flag7 | flag8; // any direction
    // `:38788-38792` — the fly-time counter.
    p.local_ai[0] += 1.0;
    if !flag7 && !flag8 {
        p.local_ai[0] = 0.0;
    }
    // `:38793-38795` — the wall probes (oldPosition + centre). aiStyle 205
    // owns its own post-AI `oldPosition = position` latch at the tail below
    // (the pool skips its pre-AI latch for 205), mirroring the C# order:
    // `AI()` (`:16785`) then `oldPosition = position` (`:17023`), so this
    // probe reads the previous tick's pre-move box.
    let old_center = p.old_position + Vec2::new(p.w * 0.5, p.h * 0.5);
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let wall_at = |v: Vec2| -> bool {
        // `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`): `(int)vec.X >> 4`.
        let tx = (v.x as i32) >> 4;
        let ty = (v.y as i32) >> 4;
        world.tile(tx, ty).is_some_and(|t| t.wall > 0)
    };
    let flag12 = wall_at(old_center) & flag10;
    let flag13 = wall_at(center) & flag10;
    let flag14 = !flag13;
    // `:38797-38922` — the wall-flight branch.
    if flag13 {
        let num2 = if flag7 | flag8 { 0.037699115 } else { 0.07539823 };
        let num3 = (flag7 as i32 - flag8 as i32) as f32 * 0.275;
        p.rot += (flag6 as i32 - flag5 as i32) as f32 * num2;
        // `Projectile.cs:38806` — `rotation.ToRotationVector2()`
        // (`Utils.cs:1733-1736`): double cos/sin narrowed to f32.
        let (s, c) = ((p.rot as f64).sin() as f32, (p.rot as f64).cos() as f32);
        p.vel += Vec2::new(c, s) * num3;
        p.vel *= 0.96;
        if p.frame < 4 {
            p.vel *= 0.5;
            p.frame = 4;
            if p.direction == -1 {
                p.rot += std::f32::consts::PI;
            }
            p.direction = 1;
            p.sprite_direction = 1;
        }
        // `:38818-38863` — the speed-scaled frame machine.
        let num5 = p.vel.length();
        let mut num4 = frame_delay(num5, 999999); // `:38818` wall sentinel
        if flag11 {
            num4 = 1;
        }
        p.frame_counter += 1;
        if p.frame_counter >= num4 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= 7 {
                p.frame = 4;
            }
        }
        p.sprite_direction = 1;
        p.direction = 1;
        // `:38865-38895` — the exhaust dust gates.
        let num6 = if num3 != 0.0 {
            3
        } else if num5 > 0.2 {
            6
        } else if flag11 {
            2
        } else {
            0
        };
        if num6 != 0 {
            // `:38878-38895` — the two exhaust puffs: `vector = velocity`
            // (or the -4 rotation vector when slower than 0.2), then two
            // `Next(num6)` gates each followed by `Dust.NewDustPerfect(
            // Center + new Vector2(-15, ∓10).RotatedBy(rotation) * scale,
            // 31, vector * 0.2 + NextVector2Circular(0.3, 0.3), 127)`.
            // The `NextVector2Circular` argument draws BEFORE the NewDust
            // internals (c18503).
            let exhaust = if num5 < 0.2 {
                rotation_vector(p.rot) * -4.0
            } else {
                p.vel
            };
            let (cx, cy) = p.center();
            for i in 0..2 {
                if d.rng.next_range(0, num6) == 0 {
                    let kick = next_vector2_circular(d.rng, 0.3, 0.3);
                    let off = Vec2::new(-15.0, if i == 0 { -10.0 } else { 10.0 });
                    let pos = Vec2::new(cx, cy) + rotate(off, p.rot) * p.scale;
                    let _ = dust_perfect(&mut d, world, pos, 31, exhaust * 0.2 + kick, 127);
                }
            }
        }
        // `:38896-38917` — the engine-speed lerp + the tracked sound
        // (W4-d80: the EngineLoop cue below).
        let num9 = if flag11 { 100.0 } else { 0.0 };
        p.local_ai[1] = math_helper_lerp(p.local_ai[1], num9, 0.2);
        // W4-d80 `:38902-38917` / `:38936-38951`: the engine-loop
        // envelope + the tracked ensure/follow (`SoundID.RCCar`).
        let (vol, pitch) = engine_envelope(p.local_ai[0], p.local_ai[1]);
        p.wants_tracked = Some(ProjTrackedCue::EngineLoop { style: "RCCar", vol, pitch });
        // `:38918-38921` — the zero-Y nudge.
        if p.vel.y == 0.0 {
            p.vel.y = 0.0001;
        }
    }
    // `:38923-39106` — the ground branch.
    if flag14 {
        let flag17 = p.vel.y == 0.0; // on the ground
        // `:38925-38951` — the engine-speed lerp + the tracked sound (W4-d80).
        let num12 = if flag11 {
            if flag17 {
                100.0
            } else {
                10.0
            }
        } else {
            0.0
        };
        p.local_ai[1] = math_helper_lerp(p.local_ai[1], num12, 0.2);
        // W4-d80 `:38902-38917` / `:38936-38951`: the engine-loop
        // envelope + the tracked ensure/follow (`SoundID.RCCar`).
        let (vol, pitch) = engine_envelope(p.local_ai[0], p.local_ai[1]);
        p.wants_tracked = Some(ProjTrackedCue::EngineLoop { style: "RCCar", vol, pitch });
        // `:38952-38990` — the ground tilt / air turn.
        let mut num15 = 0.3f32;
        if flag17 {
            // `:38955-38966` — the slope tilt from the two foot probes.
            let mut value3 = 0.0f32;
            let foot_l = p.pos + Vec2::new(0.0, p.h + 0.02);
            let foot_r = p.pos + Vec2::new(p.w, p.h + 0.02);
            // `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`): `(int)vec >> 4`
            // (arithmetic shift = floor for negatives), not `/16` truncation.
            let tl = world.tile((foot_l.x as i32) >> 4, (foot_l.y as i32) >> 4);
            let tr = world.tile((foot_r.x as i32) >> 4, (foot_r.y as i32) >> 4);
            if tl.is_some_and(|t| block_type(t) == 2) {
                value3 = std::f32::consts::FRAC_PI_4;
            }
            if tr.is_some_and(|t| block_type(t) == 3) {
                value3 = -std::f32::consts::FRAC_PI_4;
            }
            p.rot = math_helper_lerp(wrap_angle(p.rot), value3, 0.3);
            p.vel.x *= 0.97;
            // `:38968-38984` — the facing from the input. C# uses two
            // independent `if`s, so Right (flag6) wins when both are held.
            let mut num16 = 0;
            if flag5 {
                num16 = -1;
            }
            if flag6 {
                num16 = 1;
            }
            if num16 != 0 {
                if p.sprite_direction != num16 {
                    p.local_ai[1] = 0.0;
                }
                p.sprite_direction = num16;
                p.direction = num16;
            }
            // `:38987-38988` — the jump vector `(rotation - PI/2).ToRotationVector2()`
            // is double cos/sin narrowed to f32 (`Utils.cs:1733-1736`, c18502).
            if flag9 {
                p.vel += rotation_vector(p.rot - std::f32::consts::FRAC_PI_2) * 6.0;
                num15 = 0.0;
            }
        } else if !flag10 {
            // `:38992-38998` — the air turn.
            let num17 = std::f32::consts::PI / 15.0;
            let num17 = remap(p.local_ai[0], 0.0, 10.0, num17 * 0.1, num17);
            p.rot += (flag7 as i32 - flag8 as i32) as f32 * num17 * p.sprite_direction as f32;
        }
        // `:38999-39003` — the wall-exit boost.
        if flag12 && !flag13 {
            p.vel *= 1.5;
            p.rot = wrap_angle(p.rot);
        }
        // `:39004-39013` — the frame reset on landing.
        let flag18 = (!flag17 && p.frame >= 4) & flag10;
        if (flag17 || !flag10) && p.frame >= 4 {
            if !flag17 && p.vel.x < 0.0 {
                p.direction = -1;
                p.sprite_direction = -1;
                p.rot += std::f32::consts::PI;
            }
            p.frame = 0;
        }
        // `:39014-39059` — the |X|-speed frame machine.
        let num18 = p.vel.x.abs();
        let mut num19 = frame_delay(num18, 99999999); // `:39015` ground sentinel
        if flag11 {
            num19 = 1;
        }
        if !flag18 {
            p.frame_counter += 1;
            if p.frame_counter >= num19 {
                p.frame_counter = 0;
                p.frame += 1;
                if p.frame >= 4 {
                    p.frame = 0;
                }
            }
        }
        // `:39060-39069` — the gravity + the left/right accel.
        p.vel.y += num15;
        let num20 = if flag17 { 0.3 } else { 0.1 };
        if flag5 {
            p.vel.x -= num20;
        }
        if flag6 {
            p.vel.x += num20;
        }
        // `:39070-39072` — WalkDownSlope moves the position + velocity.
        let wd = walk_down_slope(world, p.pos, p.vel, p.w as i32, p.h as i32, num15);
        p.pos = wd.0;
        p.vel = wd.1;
        // `:39073-39105` — the landing dust (the ground + any-direction
        // gate): the 3-tile drop probe, then 2×(NextFloat gate,
        // NextVector2CircularEdge kick, type-31 `NewDustPerfect` internals).
        if flag17 & flag11 {
            let mut num21 = 0.0f32;
            let num23 = 16.0 * 3.0;
            for j in 0..3 {
                let step = Vec2::new(0.0, 16.0);
                let tc = crate::collision::tile_collision(
                    world,
                    [p.pos.x + step.x * j as f32, p.pos.y + step.y * j as f32],
                    [step.x, step.y],
                    p.w,
                    p.h,
                    false,
                    false,
                );
                num21 += tc.vel[1];
                if tc.vel != [step.x, step.y] {
                    break;
                }
            }
            if num21 != num23 {
                // `:39091-39103` — the type-31 landing puffs: each taken
                // branch computes `value4 = NextVector2CircularEdge(2.5, 1)
                // * 0.5` (Y flipped up) then `Dust.NewDustPerfect(vector7,
                // 31, value4, 127)` with `vector7 = position + (0, num22) +
                // (width/2, height) + (-11 * spriteDirection * scale, 0)`
                // (c18503).
                for _ in 0..2 {
                    if d.rng.next_float() < 0.66 {
                        continue;
                    }
                    let mut value4 = next_vector2_circular_edge(d.rng, 2.5, 1.0) * 0.5;
                    if value4.y > 0.0 {
                        value4.y *= -1.0;
                    }
                    let pos = p.pos
                        + Vec2::new(0.0, num21)
                        + Vec2::new(p.w * 0.5, p.h)
                        + Vec2::new((-11 * p.sprite_direction) as f32 * p.scale, 0.0);
                    let _ = dust_perfect(&mut d, world, pos, 31, value4, 127);
                }
            }
        }
    }
    // `:39107-39114` — the rotation latch, the 16-speed clamp, the light
    // (skip), the timeLeft refresh; the section check is queued by the pool
    // dispatch (`pending_section_checks`, A09-0188).
    p.ai[1] = p.rot;
    if p.vel.length() > 16.0 {
        p.vel *= 16.0 / p.vel.length();
    }
    p.time_left = 2;
    // `:17023` — `oldPosition = position`, the `Projectile.Update` latch
    // that runs AFTER `AI()` and BEFORE `HandleMovement(wetVelocity)`. The
    // 205 AI does not move `pos` in the wall branch and only the
    // `WalkDownSlope` arm does in the ground branch, so `pos` here IS the
    // pre-move box the next tick's `:38793` probe must read. The pool skips
    // its pre-AI latch for aiStyle 205; this copy keeps its write for the
    // out-of-pool test harness. Draw-free — no RNG change.
    p.old_position = p.pos;
}

/// `AI_195_JimsDrone` (`Projectile.cs:41601-41753`) — Jim's Drone (1020),
/// the RC drone the player steers with the run/up/down keys. The owner block
/// packs the input bits into `ai[0]` (the grav-flip XOR on left/right), the
/// altitude/held-item kill gates, the tilt machine (`ai[1]` = rotation), the
/// thrust/drag/cap physics, the `timeLeft = 2` keep-alive and the ground-probe
/// dust.
///
/// The port keeps `gravDir = 1` (no gravity-flip system — the `mounted_top`
/// precedent), so `flag2` is false and the input XOR folds to the raw keys.
/// `Main.DroneCameraTracker.Track` (`:41638`) is camera bookkeeping — skipped;
/// `CheckSectionsInCaseOwnerIsWatching` (`:41753`) is queued by the pool
/// dispatch (`pending_section_checks`, A09-0188). The tracked-loop sound (`SoundID.JimsDrone`,
/// `:41669-41682`) rides the `EngineLoop` cue (W4-d80): the volume/pitch
/// envelope from the `localAI[0]`/`[1]` engine-speed state, the ensure into
/// `localAI[2]` and the per-tick follow.
///
/// RNG: the ground-probe dust (`:41738-41751`) runs only when airborne
/// (`!flag6`) and the 3-step probe found a floor within 48 px (`num7 != 48`).
/// TWO iterations, each a `NextFloat` gate; on the taken branch
/// (`!(NextFloat < 0.66)`) a `NextVector2CircularEdge(2.5, 1)` (one float,
/// `Utils.cs:1271-1273`) then a `Next(2)` dust-type pick. The type-31/16
/// `NewDustPerfect` BODY stays skipped, but its six internals are consumed
/// on this stream (B479-2).
///
/// The row keeps stock `tileCollide = true`; `HandleMovement`'s dry half for
/// 1020 uses the rotation-gated `flag6` (`:17590-17595`), the swept
/// `TileCollision` (platforms/slopes included), the `:18073-18083` ×0.25
/// reversal arm and the `:17922-17925` toy-breaker kill — [`drone_move_rng`]
/// ports those (`drone_move` is the two-argument legacy wrapper whose
/// `Next(3)` draw lands on a scratch stream until `projectile.rs:46741`
/// threads the pass rng).
pub(crate) fn ai_jims_drone(
    p: &mut Projectile,
    world: &World,
    player: Option<&crate::player::Player>,
    local_owner: u8,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // c18503 — the dust seam: the ground-probe `NewDustPerfect` bodies spawn
    // on the pool.
    let mut d = crate::projectile_dust::ProjDust { pool: dust, ctx: dust_ctx, rng };
    // `:41608-41613` — the dead-owner kill flag.
    let mut flag = player.map(|pl| pl.dead).unwrap_or(false);
    // `:41614-41639` — the owner-only block: the altitude kill, the held-item
    // gate and the input-bit pack. The port's single player rides slot 0.
    if p.owner == local_owner {
        // `position.Y - height <= 640` → `Kill()` (the drone flew too high,
        // `Projectile.cs:41615-41618`). The C# `Kill()` reaches `Kill_Inner`'s
        // 1020 arm (`Projectile.cs:72013-72015`), which completes
        // `TO_INFINITY_AND_BEYOND`/"Do" when `owner == Main.myPlayer` — this
        // site already sits inside the `p.owner == local_owner` block, so the
        // automatically-gated flag is the exact fold. The world sim drains it
        // into `app.achievements` (`world_sim/projectiles.rs`, the
        // GO_LAVA_FISHING precedent `:1639`). A write, not an RNG draw.
        if p.pos.y - p.h <= 640.0 {
            p.wants_to_infinity_and_beyond = true;
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return;
        }
        // `HeldItem.type != 5451` (the RC transmitter) → the kill flag.
        if player.map(|pl| pl.held_item_kind).unwrap_or(0) != 5451 {
            flag = true;
        }
        // `gravDir == -1` folds false (the port keeps gravDir = 1).
        let flag2 = false;
        // A05-0075 / `Projectile.cs:41626` — `player.LocalInputCache` via
        // `sync_input` (raw snapshot before the operating-entity zeroing).
        let (cl, cr, cu, cd) = player
            .map(|pl| {
                let c = pl.sync_input();
                (c.control_left, c.control_right, c.control_up, c.control_down)
            })
            .unwrap_or((false, false, false, false));
        // BitsByte: bit0 = left ^ flag2, bit1 = right ^ flag2, bit2 = up,
        // bit3 = down.
        let mut bits = 0u8;
        if cl ^ flag2 {
            bits |= 1;
        }
        if cr ^ flag2 {
            bits |= 2;
        }
        if cu {
            bits |= 4;
        }
        if cd {
            bits |= 8;
        }
        let num = bits as f32;
        if p.ai[0] != num {
            p.ai[0] = num;
            p.net_update = true;
        }
        // Main.DroneCameraTracker.Track — skipped (camera bookkeeping).
    }
    // `:41640-41644` — the kill flag (dead owner / wrong held item).
    if flag {
        // `Projectile.cs:72013-72015` - the `Kill_Inner` 1020 arm runs for
        // EVERY 1020 death, not only the altitude one: `Y - height <= 640`
        // on the local owner completes TO_INFINITY_AND_BEYOND/"Do".
        if p.owner == local_owner && p.pos.y - p.h <= 640.0 {
            p.wants_to_infinity_and_beyond = true;
        }
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return;
    }
    // `:41645-41650` — unpack the input bits; rotation = ai[1].
    let bits = p.ai[0] as u8;
    p.rot = p.ai[1];
    let flag3 = bits & 1 != 0; // left
    let flag4 = bits & 2 != 0; // right
    let flag5 = bits & 4 != 0; // up (thrust)
    // `:41651-41655` — the steer-age counter (resets when neither left/right).
    p.local_ai[0] += 1.0;
    if !flag3 && !flag4 {
        p.local_ai[0] = 0.0;
    }
    // `:41656-41666` — the throttle target: 0 grounded, 10 airborne, 100
    // thrusting; localAI[1] lerps toward it at 0.2.
    let flag6 = p.vel.y == 0.0;
    let mut num2 = if flag6 { 0.0f32 } else { 10.0 };
    if flag5 {
        num2 = 100.0;
    }
    p.local_ai[1] += (num2 - p.local_ai[1]) * 0.2;
    // W4-d80 `:41667-41682`: the engine-loop envelope + the tracked
    // ensure/follow (`SoundID.JimsDrone`).
    let (vol, pitch) = engine_envelope(p.local_ai[0], p.local_ai[1]);
    p.wants_tracked = Some(ProjTrackedCue::EngineLoop { style: "JimsDrone", vol, pitch });
    // `:41667-41682` — the sound volume/pitch envelope feeds the EngineLoop
    // cue (W4-d80, draw-free).
    // `:41683-41707` — the tilt/thrust machine.
    let mut num5 = 0.15f32;
    if flag6 {
        // Grounded: damp the tilt ×0.7, drag X ×0.97; thrust adds the
        // rotation-vector kick at 0.5 and lowers gravity to 0.05.
        p.rot = wrap_angle(p.rot) * 0.7;
        p.vel.x *= 0.97;
        if flag5 {
            p.vel += rotation_vector(p.rot - std::f32::consts::FRAC_PI_2) * 0.5;
            num5 = 0.05;
        }
    } else {
        // Airborne: the turn rate ramps 0.1×→1× over the first 10 steer ticks.
        let mut num6 = std::f32::consts::PI / 15.0;
        num6 = remap(p.local_ai[0], 0.0, 10.0, num6 * 0.1, num6);
        p.rot += (flag4 as i32 - flag3 as i32) as f32 * num6;
        if flag5 {
            let vector = rotation_vector(p.rot - std::f32::consts::FRAC_PI_2);
            p.vel.x *= 0.97;
            p.vel += vector * 0.5;
        }
    }
    // `:41708-41717` — gravity, the ai[1] rotation latch, the fall drag and
    // the 16 speed cap.
    p.vel.y += num5;
    p.ai[1] = p.rot;
    if !flag5 && p.vel.y > 12.0 {
        p.vel.y *= 0.95;
    }
    let len = p.vel.length();
    if len > 16.0 {
        p.vel *= 16.0 / len;
    }
    // `:41718-41719` — AddLight skipped; the timeLeft = 2 keep-alive.
    p.time_left = 2;
    // `:41720-41752` — the airborne ground-probe dust. The 3-step (16 px)
    // TileCollision probe accumulates the free-fall distance; a floor within
    // 48 px opens the two-dust window.
    if !flag6 {
        let vector2 = p.pos;
        let mut num7 = 0.0f32;
        let num8 = 3;
        let num9 = 16 * num8;
        for i in 0..num8 {
            let vector3 = Vec2::new(0.0, 16.0);
            let probe_pos = vector2 + vector3 * i as f32;
            let tc = crate::collision::tile_collision(
                world,
                [probe_pos.x, probe_pos.y],
                [vector3.x, vector3.y],
                p.w,
                p.h,
                false,
                false,
            );
            num7 += tc.vel[1];
            if tc.vel != [vector3.x, vector3.y] {
                break;
            }
        }
        if num7 != num9 as f32 {
            // `:41737-41749` — the type-31/16 ground puffs: each taken
            // branch computes `value = NextVector2CircularEdge(2.5, 1) *
            // 0.5` (Y flipped up), picks `Next(2) == 0 ? 31 : 16`, then
            // `Dust.NewDustPerfect(vector6, type, value, 127)` with
            // `vector6 = position + (0, num8) + (width/2, height)` (c18503).
            for _ in 0..2 {
                if !(d.rng.next_float() < 0.66) {
                    let mut value = next_vector2_circular_edge(d.rng, 2.5, 1.0) * 0.5;
                    if value.y > 0.0 {
                        value.y *= -1.0;
                    }
                    let ty = if d.rng.next_range(0, 2) == 0 { 31 } else { 16 };
                    let pos = vector2 + Vec2::new(0.0, num7) + Vec2::new(p.w * 0.5, p.h);
                    let _ = dust_perfect(&mut d, world, pos, ty, value, 127);
                }
            }
        }
    }
    // CheckSectionsInCaseOwnerIsWatching — the pool dispatch queues the check
    // (`pending_section_checks`, A09-0188).
}

/// `Collision.SlopeCollision(vector, velocity, colWidth, colHeight, 0f,
/// fall: true)` plus the `!correctSlopeCollision` general-arm write-back
/// (`Projectile.cs:17886-17907` single pass / `:17779-17800` step loop):
/// flag on any position/velocity change, then `position = vector + (position
/// - vector)` and the slope's velocity. (The `aiStyle == 137` Y-only arm
/// does not apply to 1020.)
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

/// `HandleMovement`'s dry half for Jim's Drone (`Projectile.cs:17483-17910`,
/// the `:18073-18083` 1020 arm and `UpdatePosition` `:20466`): the swept
/// `TileCollision` with the `:17590-17595` rotation-gated `flag6`, the
/// `min(colWidth, colHeight)` clamped 3..16 step loop, the `!correctSlope-
/// Collision` slope post-pass, the blocked-move toy-breaker kill
/// (`:17922-17925`; 1020 is in `ProjectileID.Sets.BreaksFromToyBreaker`,
/// `ProjectileID.cs:27`), the `:17964` `Next(3)` roll, the `:18073-18083`
/// ×0.25 reversal arm, then `position += velocity`.
///
/// `flag6`: `float num = MathHelper.WrapAngle(rotation); flag6 = num >=
/// (float)Math.PI / 2f || num < -(float)Math.PI / 2f;` (`:17592-17593`) —
/// with `fallThrough = false` platforms are solid when moving down
/// (`Collision.cs:2391`) and the ramp pass runs (`:17866-17907`).
pub(crate) fn drone_move_rng(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    local_owner: u8,
) {
    // `:17023` — the pre-move box `oldPosition`, compared by the `:19879`
    // tail `SwitchTiles` gate.
    let old_pos = p.pos;
    if !p.tile_collide {
        // `:17476` — no tile pass, the free integrate (`:20466`).
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        return;
    }
    // `:17590-17595` — the 1020 rotation-gated fall-through.
    let num = wrap_angle(p.rot);
    let fall = num >= std::f32::consts::FRAC_PI_2 || num < -std::f32::consts::FRAC_PI_2;
    // `:17602-17603` — GetCollisionParams + `vector = Center - (colW,
    // colH) * resizeAnchor` (for 1020: the row box at position).
    let (cw, ch, ox, oy) = p.collision_params();
    let mut position = p.pos;
    let mut vector = Vec2::new(p.pos.x + ox, p.pos.y + oy);
    let last_velocity = p.vel;
    let mut velocity = p.vel;
    let mut flag = false;
    // `:17486` — `flag2`: the hoik step loop ran (`:17802`), suppressing the
    // `:19879` tail `SwitchTiles`.
    let mut flag2 = false;
    // `:16775`/`:20460-20463` — `wetVelocity`; the wet arm overwrites it.
    let mut wet_velocity = last_velocity;
    // `:722` — correctSlopeCollision = Main.projPet[type]; the 1098/1105/1123
    // overrides flip it true. 1020 is none of them, so the slope pass runs.
    let run_slope = !(crate::projectile::proj_pet(p.kind) || matches!(p.kind, 1098 | 1105 | 1123));
    if p.wet {
        // `:17626-17713` — `else if (wet)` (c18510/c18512/c18513): one full
        // `TileCollision` on the collision-param box with the rotation-gated
        // `flag6`, `wetVelocity = velocity * (0.375 shimmer / 0.25 honey /
        // 0.5 else)` with the per-axis blocked restore, then the
        // `!correctSlopeCollision` slope post-pass. No hoik loop in this arm.
        let before = velocity;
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
        let f = if p.shimmer_wet {
            0.375
        } else if p.honey_wet {
            0.25
        } else {
            0.5
        };
        let mut wv = velocity * f;
        if velocity.x != before.x {
            wv.x = velocity.x;
        }
        if velocity.y != before.y {
            wv.y = velocity.y;
        }
        wet_velocity = wv;
        if run_slope {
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
    // `:17716-17724` — num2 = clamp(min(colWidth, colHeight), 3, 16).
    let mut num2 = (cw as i32).min(ch as i32);
    if num2 < 3 {
        num2 = 3;
    }
    if num2 > 16 {
        num2 = 16;
    }
    let num2 = num2 as f32;
    if velocity.length() > num2 {
        // `:17725-17862` — the hoik step loop.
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
        let mut dir = crate::bow_launch::safe_normalize(velocity, Vec2::ZERO);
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
            // `:17748` — `vector9 = vector`: the pre-step box for the
            // `:17803` `SwitchTiles` compare.
            let vector9 = vector;
            let mut num6 = num3;
            if num6 > num2 {
                num6 = num2;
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
            if run_slope {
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
            // `:17802-17806` — `flag2 = true`; `if (owner == Main.myPlayer
            // && vector != vector9 && !flag4) Collision.SwitchTiles(this,
            // vector, colWidth, colHeight, vector9, 4)`. 1020 is not in
            // `ForcePlateDetection` (`ProjectileID.cs:297`), so `flag4` is
            // false. Parked for the world-sim drain (c18514-c18517).
            flag2 = true;
            if p.owner == local_owner && vector != vector9 {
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
        if run_slope {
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
        // `:17863-17908` — the single TileCollision + slope pass.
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
        if run_slope {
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
    }
    // `:17912-17915` — `if (lastVelocity != velocity) flag = true;`.
    if last_velocity != velocity {
        flag = true;
    }
    if flag {
        // `:17922-17925` — `ProjectileID.Sets.BreaksFromToyBreaker[1020]`
        // (true, `ProjectileID.cs:27`) && `AnyCollisionWithSpecificTiles(
        // vector, lastVelocity, colWidth, colHeight, TileID.Sets.BreaksToys)`
        // (`{740}`, `TileID.cs:145`) `!= lastVelocity` → Kill().
        if crate::collision::any_collision_with_specific_tiles(
            world,
            [vector.x, vector.y],
            [last_velocity.x, last_velocity.y],
            cw,
            ch,
            |kind| kind == 740,
            false,
        ) != [last_velocity.x, last_velocity.y]
        {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        }
        // `:17964` — `Main.rand.Next(3)` is the FIRST operand of the cut gate,
        // so a flagged move always spends it (1020's damage is 0, so only the
        // roll runs).
        let _ = rng.next_range(0, 3);
        // `:18073-18083` — the type-1020 arm: each axis whose resolved value
        // changed reflects at ×0.25 of the PRE-collision velocity when
        // |last| > 1; otherwise the resolved (zeroed) value survives.
        if velocity.x != last_velocity.x && last_velocity.x.abs() > 1.0 {
            velocity.x = -last_velocity.x * 0.25;
        }
        if velocity.y != last_velocity.y && last_velocity.y.abs() > 1.0 {
            velocity.y = -last_velocity.y * 0.25;
        }
    }
    // A04-0079 / `:19878` → `:20460-20467` — `UpdatePosition` runs at the END
    // of `HandleMovement`, BEFORE Update's `if (!active) return;` (`:17037`),
    // so a toy-breaker death tick still integrates: `wet ? position +=
    // wetVelocity : position += velocity` (c18510/c18512/c18513), with the
    // type-1020 arm's reflected `velocity` (`:18073-18083`).
    if p.wet {
        position += wet_velocity;
    } else {
        position += velocity;
    }
    p.pos = position;
    p.vel = velocity;
    // `:19879-19884` — the tail `Collision.SwitchTiles(position + vector25,
    // colWidth, colHeight, oldPosition + vector25, 4)`: `!flag2 && !flag4 &&
    // owner == Main.myPlayer && (tileCollide | flag5) && position !=
    // oldPosition`. `flag4`/`flag5` are false for 1020 and `tileCollide`
    // holds here; `old_pos` is the `:17023` pre-move box (c18516/c18517).
    if !flag2 && p.owner == local_owner && position != old_pos {
        let (cw2, ch2, ox2, oy2) = p.collision_params();
        p.wants_boulder_switches.push((
            position.x + ox2,
            position.y + oy2,
            old_pos.x + ox2,
            old_pos.y + oy2,
            cw2 as i32,
            ch2 as i32,
            4,
        ));
    }
}

/// `Dust.NewDustDirect(pos, w, h, type)` (`Dust.cs:65-73`) on the pass's
/// dust seam (`ProjDust`: the live pool in production, the scratch pool in
/// the non-dust `update` shim; stream = the pass `DropRng`). Returns the
/// spawned slot index (`6000` sentinel on cull/refusal).
fn dust_direct(
    d: &mut crate::projectile_dust::ProjDust<'_>,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
    dust_type: i32,
) -> usize {
    d.pool.new_dust_direct(
        &mut crate::projectile_dust::ProjDustRng(&mut *d.rng),
        d.ctx,
        world,
        pos,
        w,
        h,
        dust_type,
        0.0,
        0.0,
        0,
        tr_core::particles::Color::default(),
        1.0,
    )
}

/// `Dust.NewDustPerfect(pos, type, vel, alpha)` (`Dust.cs:55-64`) on the
/// pass's dust seam: `NewDust(pos, 0, 0, ...)` then the position/velocity
/// overwrite.
fn dust_perfect(
    d: &mut crate::projectile_dust::ProjDust<'_>,
    world: &World,
    pos: Vec2,
    dust_type: i32,
    vel: Vec2,
    alpha: i32,
) -> usize {
    d.pool.new_dust_perfect(
        &mut crate::projectile_dust::ProjDustRng(&mut *d.rng),
        d.ctx,
        world,
        pos,
        dust_type,
        Some(vel),
        alpha,
        tr_core::particles::Color::default(),
        1.0,
    )
}

/// `Utils.NextVector2Circular(hw, hh)` (`Utils.cs:1293-1296`):
/// `NextVector2Unit() * (hw, hh) * NextFloat()` — the unit-angle float
/// (`Utils.cs:1288-1291`, one `NextFloat` → `rotationRange * NextFloat()` →
/// `ToRotationVector2`, double cos/sin narrowed to f32, `Utils.cs:1733-1736`)
/// then the radius float. TWO draws, in order.
fn next_vector2_circular(rng: &mut dyn DropRng, hw: f32, hh: f32) -> Vec2 {
    let angle = std::f32::consts::TAU * rng.next_float();
    let unit = rotation_vector(angle);
    unit * Vec2::new(hw, hh) * rng.next_float()
}

/// `Tile.blockType()` (`Tile.cs:202-214`): 0 = full block, 1 = half brick,
/// 2-5 = the four slopes. The 205's ground-tilt reads it.
fn block_type(t: &tr_core::tile::Tile) -> u8 {
    if t.half_brick() {
        return 1;
    }
    let s = t.slope();
    if s > 0 {
        s + 1
    } else {
        0
    }
}

/// The 205's speed→frame-delay ladder (`Projectile.cs:38818-38851` /
/// `:39015-39047`): `sentinel` below 0.02 (wall `:38818` 999999, ground `:39015` 99999999),
/// then 16/12/10/8/6/3/2/1 at the cited thresholds.
fn frame_delay(speed: f32, sentinel: i32) -> i32 {
    let mut d = sentinel;
    if speed >= 0.02 {
        d = 16;
    }
    if speed >= 0.2 {
        d = 12;
    }
    if speed >= 0.5 {
        d = 10;
    }
    if speed >= 0.8 {
        d = 8;
    }
    if speed >= 1.5 {
        d = 6;
    }
    if speed >= 3.0 {
        d = 3;
    }
    if speed >= 6.0 {
        d = 2;
    }
    if speed >= 9.0 {
        d = 1;
    }
    d
}

/// `MathHelper.Lerp` (XNA): `value1 + (value2 - value1) * amount`. The
/// 205's engine-speed lerp + the ground tilt read it (NOT `Utils.GetLerpValue`,
/// which is the clamped 0..1 ramp the `remap` helper wraps).
fn math_helper_lerp(value1: f32, value2: f32, amount: f32) -> f32 {
    value1 + (value2 - value1) * amount
}

/// `Utils.NextVector2CircularEdge(hw, hh)` (`Utils.cs:1298-1301`):
/// `NextVector2Unit() * (hw, hh)` — ONE float (the unit angle), no radius;
/// `ToRotationVector2` is double cos/sin narrowed to f32 (`Utils.cs:1733-1736`).
fn next_vector2_circular_edge(rng: &mut dyn DropRng, hw: f32, hh: f32) -> Vec2 {
    let angle = std::f32::consts::TAU * rng.next_float();
    rotation_vector(angle) * Vec2::new(hw, hh)
}

/// `Collision.WalkDownSlope` (`Collision.cs:1691-1794`): when the velocity's
/// Y equals the gravity, scan the two rows below the box for the nearest
/// slope tile and add |X| to Y when the box rides it (the down-slope walk).
/// Returns the (position, velocity) pair — the position is unchanged (the
/// C# returns `Position` verbatim); only Y of the velocity may grow.
fn walk_down_slope(
    world: &World,
    position: Vec2,
    velocity: Vec2,
    width: i32,
    height: i32,
    gravity: f32,
) -> (Vec2, Vec2) {
    if velocity.y != gravity {
        return (position, velocity);
    }
    let mut vel = velocity;
    let value = (position.x / 16.0) as i32;
    let value2 = ((position.x + width as f32) / 16.0) as i32;
    let value3 = ((position.y + height as f32 + 4.0) / 16.0) as i32;
    let value = value.clamp(0, world.width - 1);
    let value2 = value2.clamp(0, world.width - 1);
    let value3 = value3.clamp(0, (world.height - 2 - 40).max(0));
    let mut num = (value3 + 3) as f32 * 16.0;
    let mut num2 = -1i32;
    let mut num3 = -1i32;
    let num4 = if velocity.x < 0.0 { 2 } else { 1 };
    for i in value..=value2 {
        for j in value3..=value3 + 1 {
            let Some(t) = world.tile(i, j) else { continue };
            // `Collision.cs:1720` — `!nactive()`: `active() && !inActive()`
            // (`Tile.cs:240-247`); an actuated tile is not slope support.
            if !(t.active() && !t.inactive())
                || (!tr_core::tiledata::TILE_SOLID.has(t.kind)
                    && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind))
            {
                continue;
            }
            let mut num5 = j as f32 * 16.0;
            if t.half_brick() {
                num5 += 8.0;
            }
            // The 16×16 probe rect at (i*16, j*16-17) vs the box.
            let probe = tr_core::whip::Rect::new(i * 16, j * 16 - 17, 16, 16);
            let box_r = tr_core::whip::Rect::new(
                position.x as i32,
                position.y as i32,
                width,
                height,
            );
            if !probe.intersects(box_r) || !(num5 <= num) {
                continue;
            }
            if num == num5 {
                if t.slope() == 0 {
                    continue;
                }
                if num2 != -1 && num3 != -1 {
                    if let Some(prev) = world.tile(num2, num3) {
                        if prev.slope() != 0 {
                            if t.slope() == num4 {
                                num = num5;
                                num2 = i;
                                num3 = j;
                            }
                            continue;
                        }
                    }
                }
                num = num5;
                num2 = i;
                num3 = j;
            } else {
                num = num5;
                num2 = i;
                num3 = j;
            }
        }
    }
    if num2 != -1 && num3 != -1 {
        if let Some(t) = world.tile(num2, num3) {
            let num8 = t.slope();
            if num8 > 0 {
                let vx = num2 as f32 * 16.0;
                let vy = num3 as f32 * 16.0;
                match num8 {
                    2 => {
                        let num9 = vx + 16.0 - (position.x + width as f32);
                        if position.y + height as f32 >= vy + num9 && velocity.x < 0.0 {
                            vel.y += velocity.x.abs();
                        }
                    }
                    1 => {
                        let num9 = position.x - vx;
                        if position.y + height as f32 >= vy + num9 && velocity.x > 0.0 {
                            vel.y += velocity.x.abs();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    (position, vel)
}

// ---------------------------------------------------------------------------
// Witness tests — WRITTEN NOT RUN (code-only mode, W4-d80). The engine-loop
// envelope, the sound cue, the kill gates and the RNG contract.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use tr_core::tile_light::FastRandom;

    fn world() -> World {
        World::new("t".into(), 300, 200)
    }

    fn proj(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(100.0 * 16.0, 80.0 * 16.0);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p
    }

    fn player(w: &World, held: u16) -> crate::player::Player {
        let mut pl = crate::player::Player::spawn(w);
        pl.held_item_kind = held;
        pl
    }

    /// A permissive dust fixture (the real 6001-slot pool + an on-screen
    /// `SpawnCtx`), the `c18503` body witnesses' stand-in for the live pool.
    fn dust_fixture() -> (tr_core::particles::DustPool, tr_core::particles::SpawnCtx) {
        (
            tr_core::particles::DustPool::new(),
            tr_core::particles::SpawnCtx {
                screen_position: Vec2::ZERO,
                screen_size: Vec2::new(8192.0, 4096.0),
                max_dust_to_draw: 6000,
                ..tr_core::particles::SpawnCtx::default()
            },
        )
    }

    /// The rows carry the census slices (`Projectile.cs:10294-10302` /
    /// `:9659-9666`).
    #[test]
    fn w4_d80_the_rc_drone_rows() {
        let d = proj_data(REMOTE_CONTROL_CAR).unwrap();
        assert_eq!(d.ai_style, 205);
        assert_eq!((d.w, d.h), (26.0, 26.0), "`:10296-10297`");
        assert!(d.tile_collide, "`:10300`");
        let d = proj_data(JIMS_DRONE).unwrap();
        assert_eq!(d.ai_style, 195);
        assert_eq!((d.w, d.h), (12.0, 12.0), "`:9661-9662`");
        assert_eq!(d.penetrate, -1, "`:9665`");
    }

    /// The engine envelope (`:38902-38917`): the steer-age ramp × the
    /// engine-speed floor, the pitch remap. Hand-derived fixtures.
    #[test]
    fn w4_d80_the_engine_envelope() {
        // lai0 = 0 (no steer): num = remap(0,0,5,0,1)=0 * remap(0,5,15,1,0)=1
        // → 0. vol = max(remap(lai1,0,100,0,25), 0). pitch = remap(lai1,...).
        let (vol, pitch) = engine_envelope(0.0, 0.0);
        assert_eq!(vol, 0.0);
        assert_eq!(pitch, -1.0, "remap(0,0,100,-1,1) = -1");
        let (vol, pitch) = engine_envelope(0.0, 100.0);
        assert_eq!(vol, 25.0, "remap(100,0,100,0,25) = 25");
        assert_eq!(pitch, 1.0);
        // lai0 = 5 (peak steer): num = remap(5,0,5,0,1)=1 * remap(5,5,15,1,0)=1
        // → 1. vol = max(remap(lai1,...), 12). At lai1=0: max(0,12)=12.
        let (vol, pitch) = engine_envelope(5.0, 0.0);
        assert_eq!(vol, 12.0, "the num*12 floor");
        assert_eq!(pitch, 0.0, "remap(0,...)=-1 + num 1 = 0");
        // lai0 = 15 (steer ended): num = remap(15,0,5,0,1)=1 * remap(15,5,15,1,0)=0
        // → 0. vol = remap(lai1,...).
        let (vol, _) = engine_envelope(15.0, 50.0);
        assert_eq!(vol, 12.5, "remap(50,0,100,0,25) = 12.5");
        // The clamps: vol caps at 100, pitch at ±1.
        let (vol, pitch) = engine_envelope(5.0, 100.0);
        assert_eq!(vol, 25.0, "max(25, 12) = 25");
        assert_eq!(pitch, 1.0, "remap(100,...)=1 + 1 = 2 → clamp 1");
    }

    /// The RC car queues the engine-loop cue every tick (the wall-flight or
    /// ground branch). The dead-owner / wrong-item kill gates fire first.
    #[test]
    fn w4_d80_the_rc_car_queues_the_engine_loop() {
        let w = world();
        let pl = player(&w, 5738); // the RC Car item
        let mut p = proj(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(1600.0, 2000.0); // below the 640 altitude kill
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_remote_control_car(&mut p, &w, Some(&pl), &mut rng, &mut d, &dctx);
        assert!(p.active, "the car lives");
        assert!(
            matches!(p.wants_tracked, Some(ProjTrackedCue::EngineLoop { style: "RCCar", .. })),
            "the engine-loop cue queued"
        );
        assert_eq!(p.time_left, 2, "the keep-alive (`:39113`)");
    }

    /// The 205 AI latches its own `oldPosition` (`Projectile.cs:17023`) at the
    /// tail: the pool's latch is 149/150-only (`projectile.rs:44145`), so the
    /// next tick's `:38793` wall probe (the `flag12` wall-exit boost) reads a
    /// real previous box instead of `Vec2::ZERO` (a07-rc-01-3).
    #[test]
    fn w4_d80_the_rc_car_latches_the_old_position() {
        let w = world();
        let pl = player(&w, 5738);
        let mut p = proj(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(1600.0, 2000.0);
        p.old_position = Vec2::ZERO;
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_remote_control_car(&mut p, &w, Some(&pl), &mut rng, &mut d, &dctx);
        assert_eq!(p.old_position, p.pos, "`:17023` the post-AI, pre-move box");
        assert_ne!(p.old_position, Vec2::ZERO, "no longer the unlatched default");
    }

    /// The RC car altitude kill (`:38733-38737`): position.Y - height <= 640.
    #[test]
    fn w4_d80_the_rc_car_altitude_kill() {
        let w = world();
        let pl = player(&w, 5738);
        let mut p = proj(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(1600.0, 600.0); // 600 - 26 = 574 <= 640
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_remote_control_car(&mut p, &w, Some(&pl), &mut rng, &mut d, &dctx);
        assert!(!p.active, "the altitude kill");
    }

    /// The RC car wrong-held-item kill (`:38738-38741`).
    #[test]
    fn w4_d80_the_rc_car_wrong_item_kills() {
        let w = world();
        let pl = player(&w, 0); // not the RC Car item
        let mut p = proj(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(1600.0, 2000.0);
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_remote_control_car(&mut p, &w, Some(&pl), &mut rng, &mut d, &dctx);
        assert!(!p.active, "the wrong-item kill");
    }

    /// c18496/c18497/c18498 — the jump press toggles fly and queues the
    /// legacy `SoundEngine.PlaySound(22)` (`Projectile.cs:38755`).
    #[test]
    fn c18496_the_rc_car_toggle_queues_sound_22() {
        let w = world();
        let mut pl = player(&w, 5738);
        pl.control_jump = true;
        let mut p = proj(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(1600.0, 2000.0);
        p.vel = Vec2::new(0.0, 1.0); // velocity.Y != 0
        p.ai[0] = 0.0; // jump latch clear, fly off
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_remote_control_car(&mut p, &w, Some(&pl), &mut rng, &mut d, &dctx);
        assert_eq!(
            p.wants_sound,
            Some((22, 1, -1.0, -1.0, 0.0, 1.0)),
            "`:38755` legacy PlaySound(22)"
        );
        assert_eq!((p.ai[0] as u8) & (1 << 5), 1 << 5, "fly mode toggled on");
    }

    /// c18500 — the wall-exit x1.5 boost (`:38999`) fires when the previous
    /// tick's pre-move box was in a wall and the current box has left it.
    #[test]
    fn c18500_the_rc_car_wall_exit_boost_fires() {
        let mut w = world();
        // old box centre (1613, 1293) -> tile (100, 80) walled; current box
        // centre (1773, 1293) -> tile (110, 80) free.
        let i = w.index(100, 80);
        w.tiles[i].wall = 1;
        let mut p = proj(REMOTE_CONTROL_CAR);
        p.old_position = Vec2::new(1600.0, 1280.0);
        p.pos = Vec2::new(1760.0, 1280.0);
        p.vel = Vec2::new(2.0, 4.0);
        p.ai[0] = (1 << 5) as f32; // fly bit
        p.ai[1] = 0.0;
        let pl = player(&w, 5738);
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_remote_control_car(&mut p, &w, Some(&pl), &mut rng, &mut d, &dctx);
        assert!((p.vel.x - 3.0).abs() < 1e-5, "2 * 1.5 = 3 (`:38999`)");
        assert!((p.vel.y - 6.3).abs() < 1e-4, "4 * 1.5 + 0.3 gravity");
    }

    /// The drone queues the engine-loop cue; the altitude / held-item kill
    /// gates fire first (`:41616-41624`).
    #[test]
    fn w4_d80_the_drone_queues_the_engine_loop() {
        let w = world();
        let pl = player(&w, 5451); // the Jim's Drone item
        let mut p = proj(JIMS_DRONE);
        p.pos = Vec2::new(1600.0, 2000.0);
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_jims_drone(&mut p, &w, Some(&pl), 0, &mut rng, &mut d, &dctx);
        assert!(p.active);
        assert!(
            matches!(p.wants_tracked, Some(ProjTrackedCue::EngineLoop { style: "JimsDrone", .. })),
            "the engine-loop cue queued"
        );
        assert_eq!(p.time_left, 2, "the keep-alive (`:41719`)");
    }

    /// The drone altitude kill (`:41616-41620`).
    #[test]
    fn w4_d80_the_drone_altitude_kill() {
        let w = world();
        let pl = player(&w, 5451);
        let mut p = proj(JIMS_DRONE);
        p.pos = Vec2::new(1600.0, 600.0); // 600 - 12 = 588 <= 640
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_jims_drone(&mut p, &w, Some(&pl), 0, &mut rng, &mut d, &dctx);
        assert!(!p.active, "the altitude kill");
    }

    /// The drone wrong-held-item kill (`:41621-41624`).
    #[test]
    fn w4_d80_the_drone_wrong_item_kills() {
        let w = world();
        let pl = player(&w, 0);
        let mut p = proj(JIMS_DRONE);
        p.pos = Vec2::new(1600.0, 2000.0);
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_jims_drone(&mut p, &w, Some(&pl), 0, &mut rng, &mut d, &dctx);
        assert!(!p.active, "the wrong-item kill");
    }

    /// The RNG contract: the engine-loop cue path draws nothing on the
    /// gameplay stream (the envelope is pure math; the tracked play's
    /// variation/pitch picks ride the audio-only statics at the drain).
    /// The AI machines' dust BODIES stay skipped, but their `NewDust`
    /// internals now ride the stream (B479-2) — this witness pins the
    /// envelope alone.
    #[test]
    fn w4_d80_the_engine_envelope_is_draw_free() {
        let mut rng = FastRandom::new(7);
        let peek = rng.seed;
        let _ = engine_envelope(5.0, 50.0);
        let _ = engine_envelope(0.0, 0.0);
        assert_eq!(rng.seed, peek, "the envelope draws nothing");
    }

    // ---- c1963: drone_move swept TileCollision / slope / platform / toy ----

    struct DrawRec {
        draws: Vec<(i32, i32)>,
    }
    impl DropRng for DrawRec {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    #[test]
    fn the_drone_blocks_on_platforms_and_passes_through_when_rotated() {
        // `:17590-17595` — `float num = MathHelper.WrapAngle(rotation);
        // flag6 = num >= (float)Math.PI / 2f || num < -(float)Math.PI / 2f;`
        // passed to TileCollision as fallThrough/fall2. With flag6 false a
        // platform is solid when moving down (`Collision.cs:2391`); with
        // flag6 true the downward move passes through.
        let mut w = world();
        let i = w.index(20, 21); // px (320, 336): a Wood Platform (id 19)
        w.tiles[i].kind = 19;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        // Upright (rot 0 -> flag6 false): the 12x12 box's bottom rests on the
        // platform top (y 336) moving down at 6 px/tick -> blocked, then the
        // `:18079-18082` arm reflects Y at ×0.25 (|last| > 1) and
        // UpdatePosition adds the post-bounce velocity: 324 - 1.5 = 322.5.
        let mut p = proj(JIMS_DRONE);
        p.pos = Vec2::new(320.0, 324.0);
        p.vel = Vec2::new(0.0, 6.0);
        p.rot = 0.0;
        let mut rng = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut p, &w, &mut rng, 0);
        assert_eq!(p.vel, Vec2::new(0.0, -1.5), "blocked Y -> -6 × 0.25 (`:18081`)");
        assert_eq!(p.pos, Vec2::new(320.0, 322.5), "324 + (-1.5) (`:20466`)");
        assert_eq!(rng.draws, vec![(0, 3)], "flagged move spends Next(3) (`:17964`)");
        // Rotated past ±PI/2 (rot = PI -> WrapAngle PI >= PI/2 -> flag6 true):
        // the platform is passed through; no block, no draw.
        let mut q = proj(JIMS_DRONE);
        q.pos = Vec2::new(320.0, 324.0);
        q.vel = Vec2::new(0.0, 6.0);
        q.rot = std::f32::consts::PI;
        let mut rng2 = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut q, &w, &mut rng2, 0);
        assert_eq!(q.vel, Vec2::new(0.0, 6.0), "fall-through keeps velocity");
        assert_eq!(q.pos, Vec2::new(320.0, 330.0), "324 + 6");
        assert!(rng2.draws.is_empty(), "unblocked move draws nothing");
    }

    #[test]
    fn the_drone_follows_a_ramp_through_the_slope_pass() {
        // `:17863-17908` — 1020 is not `correctSlopeCollision` (`:722`), so
        // the SlopeCollision post-pass pulls the box onto the slope-1 ramp;
        // the position change flags the move (Next(3) drawn, velocity zero).
        let mut w = world();
        let i = w.index(10, 20); // px (160, 320)
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tiles[i].set_slope(1);
        let mut p = proj(JIMS_DRONE);
        p.pos = Vec2::new(160.0, 309.0); // feet 321, one px inside the ramp
        p.vel = Vec2::ZERO;
        p.rot = 0.0;
        let mut rng = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut p, &w, &mut rng, 0);
        assert_eq!(
            p.pos,
            Vec2::new(160.0, 308.0),
            "pulled onto the ramp (`:17886-17905`)"
        );
        assert_eq!(p.vel, Vec2::ZERO);
        assert_eq!(rng.draws, vec![(0, 3)], "the slope shift flags the move (`:17964`)");
    }

    #[test]
    fn the_drone_dies_on_a_rainbow_boulder_through_the_toy_breaker_arm() {
        // `:17922-17925` — BreaksFromToyBreaker[1020] is true
        // (`ProjectileID.cs:27`); the swept box vs the BreaksToys tile 740
        // (`TileID.cs:145`) kills. Kill() does not return: the `:17964`
        // Next(3) roll and the `:18073-18083` bounce still run.
        let mut w = world();
        let i = w.index(21, 20); // px (336, 320)
        w.tiles[i].kind = 740;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(JIMS_DRONE);
        p.pos = Vec2::new(320.0, 324.0); // box x 320..332, y 324..336
        p.vel = Vec2::new(6.0, 0.0);
        p.rot = 0.0;
        let mut rng = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut p, &w, &mut rng, 0);
        assert!(!p.active, "the toy-breaker kill (`:17924`)");
        assert_eq!(p.time_left, 0, "Kill() zeroes timeLeft (`:71799`)");
        assert_eq!(rng.draws, vec![(0, 3)], "Kill() does not return — Next(3) drawn");
        assert_eq!(p.vel, Vec2::new(-1.5, 0.0), "the 1020 arm: -6 × 0.25");
        // A04-0079 — UpdatePosition runs at the end of HandleMovement
        // (`:19878` → `:20466`) BEFORE Update's `if (!active) return;`
        // (`:17037`), so the death tick still adds the reflected -1.5.
        assert_eq!(
            p.pos,
            Vec2::new(318.5, 324.0),
            "UpdatePosition still integrates after the toy-breaker Kill (`:20466`)"
        );
    }

    /// c18510/c18512/c18513 — the `else if (wet)` arm (`:17626-17713`) and
    /// the `wetVelocity` integrate (`:20460-20463`): in open water a wet
    /// drone moves by `velocity * 0.5` while `velocity` keeps the
    /// post-collision value; honey ×0.25, shimmer ×0.375; no hoik loop.
    #[test]
    fn the_drone_wet_arm_integrates_the_dragged_wet_velocity() {
        let w = world();
        let mut p = proj(JIMS_DRONE);
        p.pos = Vec2::new(1600.0, 800.0);
        p.vel = Vec2::new(8.0, 0.0);
        p.rot = 0.0;
        p.wet = true;
        let mut rng = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut p, &w, &mut rng, 0);
        assert_eq!(p.vel, Vec2::new(8.0, 0.0), "the post-collision velocity");
        assert_eq!(p.pos, Vec2::new(1604.0, 800.0), "wetVelocity = velocity * 0.5 (`:17660`)");
        assert!(rng.draws.is_empty(), "unblocked wet move draws nothing");
        let mut h = proj(JIMS_DRONE);
        h.pos = Vec2::new(1600.0, 800.0);
        h.vel = Vec2::new(8.0, 0.0);
        h.rot = 0.0;
        h.wet = true;
        h.honey_wet = true;
        let mut rh = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut h, &w, &mut rh, 0);
        assert_eq!(h.pos, Vec2::new(1602.0, 800.0), "honey ×0.25 (`:17646`)");
        let mut s = proj(JIMS_DRONE);
        s.pos = Vec2::new(1600.0, 800.0);
        s.vel = Vec2::new(8.0, 0.0);
        s.rot = 0.0;
        s.wet = true;
        s.shimmer_wet = true;
        let mut rs = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut s, &w, &mut rs, 0);
        assert_eq!(s.pos, Vec2::new(1603.0, 800.0), "shimmer ×0.375 (`:17632`)");
    }

    /// c18514-c18517 — the hoik step loop's per-step `SwitchTiles(..., 4)`
    /// (`:17803-17806`): each moved local-owner step parks a request, and
    /// `flag2` suppresses the `:19879` tail scan. A foreign owner parks none.
    #[test]
    fn the_drone_hoik_step_parks_the_objtype4_switch() {
        let w = world();
        let mut p = proj(JIMS_DRONE);
        p.owner = 0;
        p.pos = Vec2::new(1600.0, 800.0);
        p.vel = Vec2::new(24.0, 0.0);
        p.rot = 0.0;
        let mut rng = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut p, &w, &mut rng, 0);
        assert_eq!(p.pos, Vec2::new(1624.0, 800.0), "the 24 px move integrates once");
        assert_eq!(
            p.wants_boulder_switches.len(),
            2,
            "two hoik steps -> two `:17803` SwitchTiles(4) requests (no tail add)"
        );
        for req in &p.wants_boulder_switches {
            assert_eq!((req.6, req.4, req.5), (4, 12, 12), "objType 4, 12x12 box");
        }
        // Foreign owner (`local_owner` 7): no request parked.
        let mut q = proj(JIMS_DRONE);
        q.owner = 0;
        q.pos = Vec2::new(1600.0, 800.0);
        q.vel = Vec2::new(24.0, 0.0);
        q.rot = 0.0;
        let mut rq = DrawRec { draws: Vec::new() };
        drone_move_rng(&mut q, &w, &mut rq, 7);
        assert!(q.wants_boulder_switches.is_empty(), "foreign owner parks nothing");
    }

    /// c18503 — the RC car's jump toggle spawns two type-226 bodies
    /// (`:38757-38763`), with the C# `noLightEmittance`/scale/noGravity writes.
    #[test]
    fn the_rc_jump_toggle_spawns_two_226_bodies() {
        let w = world();
        let mut pl = player(&w, 5738);
        pl.control_jump = true;
        let mut p = proj(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(1600.0, 2000.0);
        p.vel = Vec2::new(0.0, 0.5);
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        ai_remote_control_car(&mut p, &w, Some(&pl), &mut rng, &mut d, &dctx);
        let bodies: Vec<_> = d
            .slots()
            .iter()
            .filter(|s| s.active && s.dust_type == 226)
            .collect();
        assert_eq!(bodies.len(), 2, "two type-226 jump-toggle bodies (`:38757-38763`)");
        for b in bodies {
            assert!(b.no_light_emittance, "`:38760`");
            assert_eq!(b.scale, 0.6, "`:38761`");
            assert!(b.no_gravity, "`:38762`");
        }
    }

    /// c1964 — `Projectile.cs:38818` / `:39015`: the below-0.02 frame-delay
    /// sentinel is 999999 in the wall-flight arm and 99999999 in the ground
    /// arm (the ladder above 0.02 is shared).
    #[test]
    fn c1964_frame_delay_sentinels_follow_the_csharp_branches() {
        assert_eq!(frame_delay(0.0, 999999), 999999, "wall `:38818`");
        assert_eq!(frame_delay(0.0, 99999999), 99999999, "ground `:39015`");
        assert_eq!(frame_delay(0.019, 99999999), 99999999, "below 0.02");
        assert_eq!(frame_delay(0.02, 99999999), 16);
        assert_eq!(frame_delay(0.2, 999999), 12);
        assert_eq!(frame_delay(9.0, 999999), 1);
    }

    /// c1965 — `Collision.cs:1720`: `WalkDownSlope` skips `!nactive()` tiles.
    /// `nactive()` is `active() && !inActive()` (`Tile.cs:240-247`), so an
    /// actuated slope tile gives no support; a plain active slope does.
    #[test]
    fn c1965_walk_down_slope_ignores_actuated_tiles() {
        let mut w = world();
        let i = w.index(10, 20);
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tiles[i].set_slope(1);
        let pos = Vec2::new(160.0, 308.0);
        let vel = Vec2::new(2.0, 0.3);
        // nactive: the slope-1 tile carries the box down (`vel.y += |vel.x|`).
        let (_, carried) = walk_down_slope(&w, pos, vel, 12, 12, 0.3);
        assert_eq!(carried, Vec2::new(2.0, 2.3), "active slope supports");
        // Actuated (`inActive()` set): `nactive()` is false → skipped.
        w.tiles[i].flags |= tr_core::tile::FLAG_INACTIVE;
        let (_, ignored) = walk_down_slope(&w, pos, vel, 12, 12, 0.3);
        assert_eq!(ignored, Vec2::new(2.0, 0.3), "inactive tile gives no support");
    }

    /// C0413 — `Projectile.cs:38731`: the RC car's owner-only input pack
    /// compares `p.owner` against `Main.myPlayer` (`local_owner`), not the
    /// literal 0. With `local_owner == 1`, an owner-1 car packs the local
    /// input into `ai[0]`; a foreign owner-0 car does not read local input.
    #[test]
    fn a5_c0413_rc_car_owner_gate_uses_local_owner() {
        let w = world();
        let mut pl = player(&w, 5738); // the RC Car item
        pl.control_left = true;
        let mut rng = FastRandom::new(7);
        let (mut d, dctx) = dust_fixture();
        // Local owner 1: the owner-1 car packs controlLeft into bit 0.
        let mut local = proj(REMOTE_CONTROL_CAR);
        local.owner = 1;
        local.pos = Vec2::new(1600.0, 2000.0);
        ai_remote_control_car_owned(&mut local, &w, Some(&pl), &mut rng, &mut d, &dctx, 1);
        assert!(local.active, "the local car lives");
        assert_eq!(
            (local.ai[0] as u8) & 1,
            1,
            "owner == local_owner packs local input (bit 0)"
        );
        // Foreign owner 0 with local_owner 1: the input block is skipped,
        // so the stale 0 in ai[0] is not overwritten with local input.
        let mut foreign = proj(REMOTE_CONTROL_CAR);
        foreign.owner = 0;
        foreign.pos = Vec2::new(1600.0, 2000.0);
        foreign.ai[0] = 0.0;
        ai_remote_control_car_owned(&mut foreign, &w, Some(&pl), &mut rng, &mut d, &dctx, 1);
        assert!(foreign.active, "the foreign car lives (no dead owner)");
        assert_eq!(
            foreign.ai[0] as u8, 0,
            "foreign owner does not read the local player's input"
        );
        // Legacy 6-arg wrapper defaults local_owner = 0 (owner-0 car packs).
        let mut legacy = proj(REMOTE_CONTROL_CAR);
        legacy.owner = 0;
        legacy.pos = Vec2::new(1600.0, 2000.0);
        ai_remote_control_car(&mut legacy, &w, Some(&pl), &mut rng, &mut d, &dctx);
        assert_eq!(
            (legacy.ai[0] as u8) & 1,
            1,
            "the wrapper keeps local_owner = 0 compatibility"
        );
    }
}
