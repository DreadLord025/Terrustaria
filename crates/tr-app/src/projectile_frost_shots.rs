//! The Frost Moon bosses' hostile-shot flight (S1-F-13c wiring) — the
//! per-type `AI_001` / aiStyle-14 / aiStyle-58 arms for the seven kinds the
//! Everscream / IceQueen / SantaNK1 machines queue
//! (`npc_ai_frost_boss*.rs` → `wants_hostile_shot(_ai)` → the pool's
//! data-carrying spawn, `projectile/data.rs`'s new rows).
//!
//! Without these arms the drained shots would ride the GENERIC aiStyle-1
//! flight (the 15-tick / 0.1 gravity) or the `_ => {}` no-op (aiStyle 58),
//! which is wrong for every one of them. The C# per-type branches:
//!
//! * **345 PineNeedle** (`Projectile.cs:58080-58092`) — aiStyle 1, `flag3`
//!   TRUE (not on the `:56948-56950` skip list; `flag3 = false` at `:56995`):
//!   the counter runs, the gravity arm pins `ai[0]` at 50 and adds 0.5/tick
//!   (NOT the generic 15/0.1). The `localAI[0]` first-tick latch
//!   (`:58082-58086`, `SoundID.Item1` skipped) rides.
//! * **348 FrostWave** (`:57209-57236`) — aiStyle 1, `flag3` FALSE
//!   (`:56948`, `:56995`): the counter rests, no gravity; the alpha/scale
//!   pulse cycles `ai[0]` 0→1→2. The `localAI[1]` latch (`:57211-57215`,
//!   `SoundID.Item8` skipped) rides.
//! * **349 FrostShard** (`:57184-57208`) — aiStyle 1, `flag3` FALSE
//!   (`:56949`, `:56995`): `frame = (int)ai[0]` (the drop's `ai0 = Next(5)`),
//!   `velocity.Y += 0.2f` EVERY tick, the alpha/scale pulse on `localAI[0]`.
//! * **350 Missile** (`:56079-56112`) — aiStyle 1, `flag3` FALSE
//!   (`:56950`, `:56995`): `alpha -= 100` clamp 0, the `ai[1]` latch
//!   (`:56107-56111`, queues `SoundID.Item42` (2, 42); `SoundID.cs:498`).
//!   The two dust rolls (`:56087-56106`, the `Next(3)`/`Next(10)`/`Next(4)`/
//!   `Next(5)` draws) are RE-ARMED on the live pool through
//!   `santa_missile_dust` (W4-g63; see `missile` below).
//! * **346 Ornament** (`:25101-25134`) — aiStyle 14: the generic spear arm
//!   (`:25387-25404`) + `frame = (int)ai[1]`; the light (`:25110-25116`)
//!   is skipped (no light layer), and the `timeLeft == 1` death burst
//!   (`:25117-25133`, five 347 Shrapnel spawns + rand) is implemented in
//!   `ornament` below.
//! * **352 Spike** (`:25082-25100`) — aiStyle 14: the generic spear arm +
//!   the alpha/scale pulse (`localAI[1]` ±1, `alpha += 25*dir`,
//!   `scale += dir*0.01`), rand-free.
//! * **351 Present** (`:29272-29303`) — aiStyle 58: the whole arm,
//!   rand-free (the alpha fade, the `ai[0]` 0→1 flip at `velocity.Y >= 0`,
//!   the 0.1 gravity / 3f cap / 0.99 X friction, the atan2+1.57 rotation).
//!
//! Movement is NOT in `AI_001`/`AI_014` — it rides `HandleMovement` /
//! `UpdatePosition`; the port's established stand-in is
//! `ai_style1_flight`'s tail (the ±16 clamp, the default rotation, the
//! kill-on-tile integration) for aiStyle 1, and the `ai_spear` arm's
//! solid-tile probe + aiStyle-14 ricochet (the generic `×-0.5` bounce,
//! `Projectile.cs:19756-19763`) + integrate for aiStyle 14. Both are
//! replicated here verbatim (cited) so the per-type gravity arms substitute
//! cleanly.
//!
//! DISPATCH: every one of the seven kinds is gated to this module at
//! `projectile.rs` (`if crate::projectile_frost_shots::handles(...)`,
//! ahead of the `match data.ai_style`), so these are
//! the live arms — `projectile_ai_frostmoon::step`/`ornament`/`spike_pulse`/
//! `present` never run (dead code; the two copies have already diverged).
//!
//! CODE-ONLY MODE (S1-F-13c wiring): the witness tests at the bottom are
//! WRITTEN NOT RUN (no compiler invoked); every expected value is
//! hand-derived from the cited C# lines.

use tr_core::World;

use crate::projectile::{
    Projectile, FROST_SHARD, FROST_WAVE, MISSILE, ORNAMENT_HOSTILE, ORNAMENT_SHRAPNEL,
    PINE_NEEDLE_HOSTILE, PRESENT, SPIKE,
};

/// The seven Frost-boss shot kinds this module claims. The dispatch gate
/// in `ProjectilePool::update` routes ONLY these; every other kind keeps
/// its existing arm byte-identical.
pub(crate) const FROST_SHOT_KINDS: [u16; 7] = [
    PINE_NEEDLE_HOSTILE,
    ORNAMENT_HOSTILE,
    FROST_WAVE,
    FROST_SHARD,
    MISSILE,
    PRESENT,
    SPIKE,
];

pub(crate) fn handles(kind: u16) -> bool {
    FROST_SHOT_KINDS.contains(&kind)
}

/// One tick of the kind's flight. W4-g63 — the dust-free scratch entry
/// (the `ProjectilePool::update` precedent): the witnesses below run on
/// a scratch pool; the live sim threads the real pool + the
/// `UpdateProjectiles` stream through [`frost_shot_step_dust`].
pub(crate) fn frost_shot_step(p: &mut Projectile, world: &World) {
    let mut dust = tr_core::particles::DustPool::new();
    let ctx = tr_core::particles::SpawnCtx {
        game_menu: false,
        game_paused: false,
        generating: false,
        screen_position: glam::Vec2::ZERO,
        screen_size: glam::Vec2::new(
            world.width as f32 * tr_core::TILE_PX,
            world.height as f32 * tr_core::TILE_PX,
        ),
        max_dust_to_draw: 6000,
    };
    let mut rng = tr_core::UnifiedRandom::new(0);
    frost_shot_step_dust(p, world, &mut rng, &mut dust, &ctx, 0);
}

/// W4-g63 — the full step with the caller's stream + the live dust pool:
/// the 350 Missile's `alpha == 0` dust window (`:56087-56106`) is
/// RE-ARMED; every other kind's stream stays untouched.
pub(crate) fn frost_shot_step_dust(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn tr_core::loot::DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    local_owner: u8,
) {
    match p.kind {
        PINE_NEEDLE_HOSTILE => needle(p, world),
        FROST_WAVE => wave(p, world),
        FROST_SHARD => shard(p, world),
        MISSILE => missile(p, world, rng, dust, dust_ctx),
        ORNAMENT_HOSTILE => ornament(p, world, rng, local_owner),
        SPIKE => spike(p, world),
        PRESENT => present(p, world),
        _ => unreachable!("the dispatch gates on FROST_SHOT_KINDS"),
    }
}

/// The `localAI[0] == 0f → 1f` first-tick latch; the latch state gates the
/// one-shot `SoundID.Item1` cue to one play.
fn latch_local0(p: &mut Projectile) {
    if p.local_ai[0] == 0.0 {
        p.local_ai[0] = 1.0;
        // `:25106` — SoundID.Item1 at base.position (S1-E-21h d76).
        p.wants_sound = Some((2, 1, p.pos.x, p.pos.y, 0.0, 1.0));
    }
}

/// The aiStyle-1 shared tail: the `flag3` counter, the per-kind gravity
/// (already applied by the caller), the default rotation
/// (`Projectile.cs:58715`), the +16 clamp (`:58730-58733`, `flag4` false
/// for every kind here) and the movement stand-in
/// (`ai_style1_flight`'s probe, `HandleMovement`'s dry default arm `:17863-17910`).
fn finish_style1(p: &mut Projectile, world: &World, count_flight: bool) {
    if count_flight {
        p.ai[0] += 1.0;
    }
    p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    move_tile_collide(p, world);
}

/// The kill-on-tile integration (`ai_style1_flight`'s tail,
/// `projectile.rs`; `HandleMovement`'s dry default arm `:17863-17910`).
fn move_tile_collide(p: &mut Projectile, world: &World) {
    if p.tile_collide {
        // A04-0079 / `:17602-17603` + `:17865` — the dry TileCollision probes
        // the GetCollisionParams box (slices A/B/C/D/E's probe shape).
        let (cw, ch, ox, oy) = p.collision_params();
        let bx = p.pos.x + ox;
        let by = p.pos.y + oy;
        let nx = bx + p.vel.x;
        let ny = by + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, by, cw, ch);
        let hit_y = crate::player::collides_rect(world, bx, ny, cw, ch);
        if hit_x || hit_y {
            // A05 C0424 — the blocked move takes the full C# `HandleMovement`
            // chain: `TileCollision` (`:17865`) -> wet `wetVelocity` drag with
            // the blocked-axis restore (`:17626-17669`, pre-slope velocity) ->
            // `SlopeCollision` (`:17868-17906`: `position = slope.pos +
            // (position - probe)`, `velocity = slope.vel`) -> the style-1
            // default blocked arm `position += velocity; Kill();`
            // (`:19869-19873`) -> `UpdatePosition` adds `wetVelocity` while
            // wet, else `velocity` (`:20460-20467`).
            let before = p.vel;
            let tc = crate::collision::tile_collision(
                world,
                [bx, by],
                [before.x, before.y],
                cw,
                ch,
                true,
                true,
            );
            let wet_vel = if p.wet {
                let f = crate::projectile_wet::wet_factor(p).unwrap_or(0.5);
                let mut wv = glam::Vec2::new(tc.vel[0], tc.vel[1]) * f;
                if tc.vel[0] != before.x {
                    wv.x = tc.vel[0];
                }
                if tc.vel[1] != before.y {
                    wv.y = tc.vel[1];
                }
                Some(wv)
            } else {
                None
            };
            let sc = crate::collision::slope_collision(
                world,
                [bx, by],
                tc.vel,
                cw,
                ch,
                true,
            );
            p.pos += glam::Vec2::new(sc.pos[0] - bx, sc.pos[1] - by);
            let vel = glam::Vec2::new(sc.vel[0], sc.vel[1]);
            p.vel = vel;
            // `:19869-19873` — the blocked default arm.
            p.pos += vel;
            p.active = false;
            p.time_left = 0;
            // `:20460-20467` — UpdatePosition (runs after Kill, `:17037`).
            p.pos += wet_vel.unwrap_or(vel);
        } else {
            // S1-P-i57 — the `ai_style1_flight` swap (`:17626-17669`'s wet arm +
            // `:20460-20463`'s integrate via `wet_velocity`; dry byte-identical).
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
        }
    } else {
        p.pos += p.vel;
    }
}

/// **345 PineNeedle** — `Projectile.cs:58080-58092` (the gravity arm) +
/// the `flag3` counter (`:57001-57004`, 345 is not on the skip list) +
/// the shared tail. The needle flies straight for 50 ticks then falls at
/// 0.5/tick.
fn needle(p: &mut Projectile, world: &World) {
    // `:58082-58086` — the first-tick latch + SoundID.Item1 (S1-E-21h d76,
    // `:58085`; every frost kind is gated to this module at
    // `projectile.rs`, so this is the live arm — the
    // `projectile_ai_frostmoon` copies are dead code).
    if p.local_ai[0] == 0.0 {
        p.local_ai[0] = 1.0;
        p.wants_sound = Some((2, 1, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    // `:57001-57004` — `flag3` true: the counter runs.
    p.ai[0] += 1.0;
    // `:58087-58091` — the gravity arm (mutually exclusive with the
    // generic `ai[0] >= 15f` tail, `:58533`).
    if p.ai[0] >= 50.0 {
        p.ai[0] = 50.0;
        p.vel.y += 0.5;
    }
    // The rotation/clamp/movement tail (no second counter increment).
    p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    move_tile_collide(p, world);
}

/// **348 FrostWave** — `Projectile.cs:57209-57236`. `flag3` false
/// (`:56948`, `:56995`): the counter rests, no gravity. The alpha/scale pulse cycles
/// `ai[0]` 0→1→2.
fn wave(p: &mut Projectile, world: &World) {
    // `:57211-57215` — the `localAI[1]` latch + SoundID.Item8 (S1-E-21h
    // d76, `:57214`; every frost kind is gated to this module at
    // `projectile.rs` — the `projectile_ai_frostmoon` copies are dead).
    if p.local_ai[1] == 0.0 {
        p.local_ai[1] = 1.0;
        p.wants_sound = Some((2, 8, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    // `:57216-57235` — the pulse.
    if p.ai[0] == 0.0 || p.ai[0] == 2.0 {
        p.scale += 0.01;
        p.alpha -= 50;
        if p.alpha <= 0 {
            p.ai[0] = 1.0;
            p.alpha = 0;
        }
    } else if p.ai[0] == 1.0 {
        p.scale -= 0.01;
        p.alpha += 50;
        if p.alpha >= 255 {
            p.ai[0] = 2.0;
            p.alpha = 255;
        }
    }
    finish_style1(p, world, false);
}

/// **349 FrostShard** — `Projectile.cs:57184-57208`. `flag3` false
/// (`:56949`, `:56995`): `frame = (int)ai[0]`, `velocity.Y += 0.2f` every tick, the
/// alpha/scale pulse on `localAI[0]`.
fn shard(p: &mut Projectile, world: &World) {
    // `:57186-57187`.
    p.frame = p.ai[0] as i32;
    p.vel.y += 0.2;
    // `:57188-57207` — the pulse.
    if p.local_ai[0] == 0.0 || p.local_ai[0] == 2.0 {
        p.scale += 0.01;
        p.alpha -= 50;
        if p.alpha <= 0 {
            p.local_ai[0] = 1.0;
            p.alpha = 0;
        }
    } else if p.local_ai[0] == 1.0 {
        p.scale -= 0.01;
        p.alpha += 50;
        if p.alpha >= 255 {
            p.local_ai[0] = 2.0;
            p.alpha = 255;
        }
    }
    finish_style1(p, world, false);
}

/// **350 Missile** — `Projectile.cs:56079-56112`. `flag3` false
/// (`:56950`, `:56995`): `alpha -= 100` clamp 0, the `ai[1]` latch. W4-g63: the
/// `alpha == 0` dust window (`:56087-56106`) RE-ARMED on the live pool.
fn missile(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn tr_core::loot::DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:56081-56085`.
    p.alpha -= 100;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:56086` — the light plot (skipped, no light layer).
    // `:56107-56111` — the `ai[1]` latch + SoundID.Item42 (S1-E-21h d76,
    // `:56110`; a legacy id-2 style, `SoundID.cs:498`). Every frost kind
    // is gated to this module at `projectile.rs`; the
    // `projectile_ai_frostmoon` copies are dead code.
    // `:56087-56106` — W4-g63: the two dust rolls at `alpha == 0`
    // RE-ARMED (the Next(3)/Next(10)/Next(4)/Next(5) draws ride the
    // pass's stream at their C# positions).
    if p.alpha == 0 {
        crate::projectile_trail_dust::santa_missile_dust(
            &crate::projectile_trail_dust::TrailSlot::of(p),
            rng, dust, dust_ctx, world,
        );
    }
    // `:56107-56111` — the `ai[1]` latch + SoundID.Item42 play (legacy id-2
    // style 42, `SoundID.cs:498`).
    if p.ai[1] == 0.0 {
        p.ai[1] = 1.0;
        p.wants_sound = Some((2, 42, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    finish_style1(p, world, false);
}

/// The aiStyle-14 generic arm (`Projectile.cs:25387-25404`) + the full-box
/// `TileCollision` probe + the per-axis ricochet + the integrate —
/// `ai_spear`'s body replicated so the 346/352 per-type hooks substitute
/// cleanly. The `ai[0] > 5f` pin, the 0.97
/// ground-slide friction, the 0.2 gravity, the `velocity.X * 0.1` rotation
/// and the `:25562-25565` `velocity.Y` 16 clamp.
fn spear_core(p: &mut Projectile, world: &World) {
    p.ai[0] += 1.0;
    if p.ai[0] > 5.0 {
        p.ai[0] = 5.0;
        if p.vel.y == 0.0 && p.vel.x != 0.0 {
            p.vel.x *= 0.97;
            // `:25396-25399` — `(double)velocity.X > -0.01 && (double)velocity.X
            // < 0.01`: compare the f32 slot widened to double (0.01f32 < 0.01
            // holds), and the zeroing raises `netUpdate = true` (`:25399`).
            let vx = p.vel.x as f64;
            if vx > -0.01 && vx < 0.01 {
                p.vel.x = 0.0;
                p.net_update = true;
            }
        }
        p.vel.y += 0.2;
    }
    p.rot += p.vel.x * 0.1;
    // `Projectile.cs:25562-25565` — the aiStyle-14 arm's tail clamp:
    // `if (velocity.Y > 16f) velocity.Y = 16f` (in AI, before the movement
    // pass; `projectile.rs`'s `ai_spear_dust_player` has the same clamp).
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `:17863-17910` — the aiStyle-14 `HandleMovement` collision:
    // `Collision.TileCollision(vector, velocity, colWidth, colHeight, flag6,
    // flag6, 1, ignoreDoors)` over the FULL box (`GetCollisionParams` leaves
    // 346/352 at width×height with anchor 0.5 → the probe box is `position`
    // itself; 346 is 18×18 and 352 30×30, not an 8×8 box at pos+(4..12)).
    // `flag6` is true for both kinds (`:17492-17600`), so `tileSolidTop`
    // platforms stay passable. `collision::tile_collision` matches the C#
    // `tile.active() && !tile.inActive()` gate (`:2326`) and `Main.tileSolid`
    // (tile 127 is solid, `Main.cs:8095`).
    let last = p.vel;
    // `:17626-17669` — the wet arm computes `wetVelocity` from the single
    // `TileCollision` (drag + blocked-axis restore) BEFORE the ricochet below
    // rewrites `velocity`; `UpdatePosition` (`:20460-20463`) integrates that
    // saved `wetVelocity`, not the post-ricochet velocity. `wet_velocity_mut`
    // runs that one collision + drag + slope pass and writes the post-collision
    // velocity back into `p.vel`.
    let wet_disp = if p.wet {
        Some(crate::projectile_wet::wet_velocity_mut(p, world))
    } else if p.tile_collide {
        let tc = crate::collision::tile_collision(
            world,
            [p.pos.x, p.pos.y],
            [p.vel.x, p.vel.y],
            p.w,
            p.h,
            true,
            true,
        );
        // A05 C0425 — `:17866-17908` (`!correctSlopeCollision` for 346/352):
        // the dry single pass runs `SlopeCollision` after `TileCollision` and
        // writes `position = slope.pos + (position - probe)` + `velocity =
        // slope.vel` BEFORE the `:19756-19763` ricochet below.
        let sc = crate::collision::slope_collision(
            world,
            [p.pos.x, p.pos.y],
            tc.vel,
            p.w,
            p.h,
            true,
        );
        p.pos += glam::Vec2::new(sc.pos[0] - p.pos.x, sc.pos[1] - p.pos.y);
        p.vel = glam::Vec2::new(sc.vel[0], sc.vel[1]);
        None
    } else {
        None
    };
    // `:19756-19763` — the post-collision aiStyle-14 ricochet (`type !=
    // 480`): only the axis `TileCollision` actually blocked reflects
    // (`velocity.X != lastVelocity.X` → `×-0.5`; the same for Y, gated
    // on `lastVelocity.Y > 1f`). It edits `velocity` only — the wet
    // displacement above is already latched. 346/352 have no tile-kill arm
    // (the `:25150` scan that can `Kill()` is the type-53 arm, gated on
    // `ProjectileID.Sets.BreaksFromToyBreaker`).
    if p.tile_collide {
        let mut v = p.vel;
        if v.x != last.x {
            v.x = last.x * -0.5;
        }
        if v.y != last.y && last.y > 1.0 {
            v.y = last.y * -0.5;
        }
        p.vel = v;
    }
    // S1-P-i57 — `:20460-20466` `UpdatePosition`: wet slots integrate the
    // saved `wetVelocity`, dry slots the post-ricochet `p.vel`.
    p.pos += wet_disp.unwrap_or(p.vel);
}

/// **346 Ornament** — `Projectile.cs:25101-25134` (the per-type hook) +
/// the aiStyle-14 generic arm. `frame = (int)ai[1]`; the light is skipped
/// (no light layer) and the `timeLeft == 1` death burst is implemented below.
fn ornament(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn tr_core::loot::DropRng,
    local_owner: u8,
) {
    // `:25103-25107` — the `localAI[0]` latch + SoundID.Item1.
    latch_local0(p);
    // `:25108` — `frame = (int)ai[1]` (the lob's `ai1 = Next(2)`).
    p.frame = p.ai[1] as i32;
    // `:25117-25133` -- the `timeLeft == 1` death burst: five 347 shrapnel
    // spawns at `base.Center`, each with four `Main.rand` draws in the C#
    // order (angle pair, then the X/Y speed jitter). The live kind spawned
    // from `base.Center`; the drain subtracts the 347 half-box.
    if p.owner == local_owner && p.time_left == 1 {
        let cx = p.pos.x + p.w * 0.5;
        let cy = p.pos.y + p.h * 0.5;
        for _ in 0..5 {
            let r0 = rng.next_range(-20, 21) as f32;
            let r1 = rng.next_range(-20, 0) as f32;
            let scale = 10.0 / (r0 * r0 + r1 * r1).sqrt();
            let vx0 = r0 * scale;
            let vy0 = r1 * scale;
            let jx = 1.0 + rng.next_range(-30, 31) as f32 * 0.01;
            let jy = 1.0 + rng.next_range(-30, 31) as f32 * 0.01;
            p.wants_dart_spawns.push((
                ORNAMENT_SHRAPNEL,
                cx - 3.0,
                cy - 3.0,
                vx0 * jx,
                vy0 * jy,
                40,
                0.0,
                0.0,
                p.ai[1],
                0,
                0.0,
            ));
        }
    }
    // `:25110-25116` — the light (skipped, no light layer).
    spear_core(p, world);
}

/// **352 Spike** — `Projectile.cs:25082-25100` (the per-type hook) + the
/// aiStyle-14 generic arm. The alpha/scale pulse on `localAI[1]`, rand-free.
fn spike(p: &mut Projectile, world: &World) {
    // `:25084-25087` — the `localAI[1]` latch.
    if p.local_ai[1] == 0.0 {
        p.local_ai[1] = 1.0;
    }
    // `:25088-25099` — the pulse.
    p.alpha += (25.0 * p.local_ai[1]) as i32;
    if p.alpha <= 0 {
        p.alpha = 0;
        p.local_ai[1] = 1.0;
    } else if p.alpha >= 255 {
        p.alpha = 255;
        p.local_ai[1] = -1.0;
    }
    p.scale += p.local_ai[1] * 0.01;
    spear_core(p, world);
}

/// **351 Present** — the whole aiStyle-58 arm (`Projectile.cs:29272-29303`),
/// rand-free. The alpha fade, the `ai[0]` 0→1 flip at `velocity.Y >= 0`,
/// the 0.1 gravity / 3f cap / 0.99 X friction, the atan2+1.57 rotation.
/// Movement rides `UpdatePosition` (`:20454-20467`, aiStyle 58 is not on the
/// `:20456` early-return list) — the raw integrate, `tileCollide` false.
fn present(p: &mut Projectile, world: &World) {
    // `:29274-29278` — the alpha fade.
    p.alpha -= 50;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:29279-29291` — the ai[0] == 0 state.
    if p.ai[0] == 0.0 {
        p.frame = 0;
        p.ai[1] += 1.0;
        if p.ai[1] > 30.0 {
            p.vel.y += 0.1;
        }
        if p.vel.y >= 0.0 {
            p.ai[0] = 1.0;
        }
    }
    // `:29292-29301` — the ai[0] == 1 state (a SIBLING if, runs the same
    // tick the flip above lands).
    if p.ai[0] == 1.0 {
        p.frame = 1;
        p.vel.y += 0.1;
        if p.vel.y > 3.0 {
            p.vel.y = 3.0;
        }
        p.vel.x *= 0.99;
    }
    // `:29302` — the rotation.
    p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    // `UpdatePosition` (`:20454-20467`) — the raw integrate (tileCollide false).
    // S1-P-i57 — `:17626-17669`/`:20460-20463`'s wet swap via `wet_velocity`
    // (the `:17490` `tileCollide` gate keeps it un-scaled; dry byte-identical).
    let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
    p.pos += wet_disp;
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value is hand-derived from the cited C# lines.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use glam::Vec2;
    use tr_core::TILE_PX;

    fn world() -> World {
        World::new("t".into(), 512, 64)
    }

    fn proj(kind: u16, vx: f32, vy: f32) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 255;
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::new(vx, vy);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.extra_updates = d.extra_updates;
        p
    }

    /// `:58087-58091` — the needle flies straight for 50 ticks (the
    /// counter pins at 50) then falls at 0.5/tick. Hand arithmetic: after
    /// 55 ticks ai[0] = 50, gravity fired on ticks 50..55 = 6 times →
    /// vel.y ≈ 6 × 0.5 = 3.0.
    #[test]
    fn the_needle_pins_at_fifty_and_falls_at_half() {
        let w = world();
        let mut p = proj(PINE_NEEDLE_HOSTILE, 2.0, 0.0);
        for _ in 0..55 {
            frost_shot_step(&mut p, &w);
        }
        assert_eq!(p.ai[0], 50.0, "the pin (`:58089`)");
        assert_eq!(p.local_ai[0], 1.0, "the first-tick latch (`:58084`)");
        assert!((p.vel.y - 6.0 * 0.5).abs() < 1e-4, "6 gravity ticks × 0.5");
        // The generic 15/0.1 gravity must NOT apply: at tick 20 the needle
        // still flies flat (its arm starts at 50).
        let mut q = proj(PINE_NEEDLE_HOSTILE, 2.0, 0.0);
        for _ in 0..20 {
            frost_shot_step(&mut q, &w);
        }
        assert_eq!(q.vel.y, 0.0, "no gravity before tick 50");
    }

    /// `:57209-57236` — the FrostWave rests the counter (flag3 false), no
    /// gravity; the pulse fades alpha 255→0 over 6 ticks (state 0→1 at tick
    /// 6), then oscillates 1↔2 (state 1→2 at tick 12, 2→1 at 18, 1→2 at 24).
    /// Hand arithmetic: after 24 ticks ai[0] = 2, alpha = 255.
    #[test]
    fn the_wave_rests_the_counter_and_pulses() {
        let w = world();
        let mut p = proj(FROST_WAVE, 3.0, 0.0);
        p.alpha = 255;
        for _ in 0..24 {
            frost_shot_step(&mut p, &w);
        }
        assert_eq!(p.ai[0], 2.0, "the pulse at state 2 on tick 24");
        assert_eq!(p.alpha, 255, "the state-2 entry clamps alpha (`:57233`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — flag3 false (`:56948`)");
        assert_eq!(p.local_ai[1], 1.0, "the latch (`:57213`)");
        assert!((p.pos.x - (160.0 + 72.0)).abs() < 1e-3, "3 px/tick × 24");
    }

    /// `:57184-57208` — the shard falls at 0.2/tick every tick, frame rides
    /// ai[0] (the drop's Next(5) payload).
    #[test]
    fn the_shard_falls_every_tick_and_frames_from_ai0() {
        let w = world();
        let mut p = proj(FROST_SHARD, 1.0, 0.0);
        p.ai[0] = 3.0; // the drop's ai0 = Next(5)
        for _ in 0..10 {
            frost_shot_step(&mut p, &w);
        }
        assert_eq!(p.frame, 3, "frame = (int)ai[0] (`:57186`)");
        assert!((p.vel.y - 10.0 * 0.2).abs() < 1e-4, "0.2/tick × 10");
        assert_eq!(p.ai[0], 3.0, "the counter rests — flag3 false (`:56949`)");
    }

    /// `:56079-56112` — the missile fades alpha 255→0 over 3 ticks, rests
    /// the counter, latches ai[1].
    #[test]
    fn the_missile_fades_and_latches() {
        let w = world();
        let mut p = proj(MISSILE, 4.0, 0.0);
        for _ in 0..5 {
            frost_shot_step(&mut p, &w);
        }
        assert_eq!(p.alpha, 0, "255 − 100×3 clamped (`:56081-56085`)");
        assert_eq!(p.ai[1], 1.0, "the latch (`:56109`)");
        assert_eq!(p.ai[0], 0.0, "flag3 false (`:56950`)");
        assert_eq!(p.vel.y, 0.0, "no gravity");
    }

    /// `:25082-25100` — the spike's alpha/scale pulse: alpha climbs 25/tick
    /// to 255 then localAI[1] flips to −1.
    #[test]
    fn the_spike_pulses_alpha_and_scale() {
        let w = world();
        let mut p = proj(SPIKE, 2.0, 0.0);
        // 11 ticks: alpha 25×11 = 275 → clamps 255 at tick 11, dir flips.
        for _ in 0..11 {
            frost_shot_step(&mut p, &w);
        }
        assert_eq!(p.alpha, 255, "the clamp (`:25096`)");
        assert_eq!(p.local_ai[1], -1.0, "the flip (`:25097`)");
        assert_eq!(p.local_ai[0], 0.0, "the spike uses localAI[1], not [0]");
    }

    /// `:25101-25134` — the ornament frames from ai[1] (the lob's Next(2))
    /// and rides the spear gravity (0.2 after ai[0] > 5).
    #[test]
    fn the_ornament_frames_from_ai1_and_falls_like_a_spear() {
        let w = world();
        let mut p = proj(ORNAMENT_HOSTILE, 2.0, -3.0);
        p.ai[1] = 1.0; // the lob's ai1 = Next(2)
        for _ in 0..10 {
            frost_shot_step(&mut p, &w);
        }
        assert_eq!(p.frame, 1, "frame = (int)ai[1] (`:25108`)");
        assert_eq!(p.local_ai[0], 1.0, "the latch (`:25105`)");
        assert_eq!(p.ai[0], 5.0, "the spear pin (`:25392`)");
        // Gravity fired on ticks 6..10 = 5 times → vel.y = −3 + 5×0.2 = −2.
        assert!((p.vel.y - (-3.0 + 5.0 * 0.2)).abs() < 1e-4);
    }

    /// `:29272-29303` — the present: launched upward (vy < 0), the ai[0]==0
    /// state counts ai[1]; past 30 it adds 0.1 gravity; at vy >= 0 it flips
    /// to ai[0]==1 (the same tick), then falls at 0.1 capped 3 with 0.99 X
    /// friction.
    #[test]
    fn the_present_flips_at_apex_and_falls() {
        let w = world();
        let mut p = proj(PRESENT, 2.0, -4.0);
        // Tick 1: ai[1] = 1 (<= 30, no gravity), vy = −4 < 0 → stays state 0.
        frost_shot_step(&mut p, &w);
        assert_eq!(p.ai[0], 0.0);
        assert_eq!(p.ai[1], 1.0);
        assert_eq!(p.vel.y, -4.0);
        // Run past the apex: vy climbs 0.1/tick after ai[1] > 30. From −4 it
        // reaches 0 around tick 70 (40 gravity ticks), flipping to state 1.
        // 75 ticks lands safely past the flip (no f32-epsilon edge).
        for _ in 0..74 {
            frost_shot_step(&mut p, &w);
        }
        assert_eq!(p.ai[0], 1.0, "the flip at vy >= 0 (`:29287-29290`)");
        assert_eq!(p.frame, 1, "the state-1 frame (`:29294`)");
        // A few more ticks: vy capped at 3, vx friction 0.99.
        let vx_before = p.vel.x;
        for _ in 0..40 {
            frost_shot_step(&mut p, &w);
        }
        assert!(p.vel.y <= 3.0 + 1e-4, "the 3f cap (`:29296-29299`)");
        assert!(p.vel.x < vx_before, "the 0.99 friction (`:29300`)");
        assert_eq!(p.alpha, 0, "the fade (`:29274-29278`)");
    }

    /// The dispatch claims exactly the seven kinds.
    #[test]
    fn the_gate_claims_the_seven_kinds() {
        for k in FROST_SHOT_KINDS {
            assert!(handles(k), "{k}");
        }
        for k in [0u16, 81, 180, 325, 347, 353, 448] {
            assert!(!handles(k), "{k}");
        }
    }

    /// D3-1 -- the 346 ornament's `timeLeft == 1` death burst now spawns the
    /// five 347 shrapnel with the four-draw-per-fragment order
    /// (`Projectile.cs:25117-25133`).
    #[test]
    fn d3_1_the_ornament_death_burst_spawns_five_shrapnel() {
        struct Rec {
            ranges: Vec<(i32, i32)>,
        }
        impl tr_core::loot::DropRng for Rec {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.ranges.push((min, max));
                min
            }
            fn next_float(&mut self) -> f32 {
                0.0
            }
        }
        let w = world();
        let mut p = proj(ORNAMENT_HOSTILE, 1.0, -1.0);
        p.owner = 0;
        p.time_left = 1;
        p.ai[1] = 1.0;
        let mut rng = Rec { ranges: Vec::new() };
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(
                w.width as f32 * TILE_PX,
                w.height as f32 * TILE_PX,
            ),
            max_dust_to_draw: 6000,
        };
        frost_shot_step_dust(&mut p, &w, &mut rng, &mut dust, &ctx, 0);
        assert_eq!(p.wants_dart_spawns.len(), 5, ":25119");
        for s in &p.wants_dart_spawns {
            assert_eq!(s.0, ORNAMENT_SHRAPNEL, ":25131");
            assert_eq!(s.5, 40, "Damage: 40");
            assert_eq!(s.8, 1.0, "ai1 = this.ai[1]");
            assert_eq!(s.9, 0, "no timeLeft delta");
        }
        // 5 x (Next(-20,21), Next(-20,0), Next(-30,31), Next(-30,31)).
        assert_eq!(rng.ranges.len(), 20);
        assert_eq!(rng.ranges[0], (-20, 21));
        assert_eq!(rng.ranges[1], (-20, 0));
        assert_eq!(rng.ranges[2], (-30, 31));
        assert_eq!(rng.ranges[3], (-30, 31));
    }

    /// Sets an active, non-actuated tile (the `projectile_ai_guns.rs` test
    /// `put` shape).
    fn put(w: &mut World, x: i32, y: i32, kind: u16) -> usize {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        i
    }

    /// c2026 / a08-059 — the aiStyle-14 collision uses the FULL w×h box
    /// (`Collision.TileCollision(position, velocity, width, height, ...)`,
    /// `Projectile.cs:17863-17910`): the 346 (18×18) and the 352 (30×30)
    /// hit a wall tile their old 8×8 pos+(4..12) probe missed, and tile 127
    /// is solid (`Main.tileSolid[127] = true`, `Main.cs:8095` — no skip).
    #[test]
    fn c2026_spear_core_probes_the_full_box_and_keeps_tile_127_solid() {
        // 346 (18×18): pos.x + w = 156 + 18 = 174; tile (11,10) starts at
        // x=176. The old 8×8 box (160..168) missed it; the full box moves
        // into it with vx=4 → TileCollision resolves X to 2, so it reflects.
        let mut w = world();
        put(&mut w, 11, 10, 127);
        let mut p = proj(ORNAMENT_HOSTILE, 4.0, 0.0);
        p.pos = Vec2::new(156.0, 160.0);
        frost_shot_step(&mut p, &w);
        assert!((p.vel.x - -2.0).abs() < 1e-6, "346 X reflects: 4 * -0.5");
        assert_eq!(p.vel.y, 0.0, "the unblocked Y holds");

        // 352 (30×30): pos.x + w = 144 + 30 = 174, tile at x=176; the old
        // 8×8 box (148..156) was 20 px short of the wall.
        let mut w = world();
        put(&mut w, 11, 10, 0);
        let mut p = proj(SPIKE, 4.0, 0.0);
        p.pos = Vec2::new(144.0, 150.0);
        frost_shot_step(&mut p, &w);
        assert!((p.vel.x - -2.0).abs() < 1e-6, "352 X reflects: 4 * -0.5");
        assert_eq!(p.vel.y, 0.0);
    }

    /// c2026 / a08-060 — `Projectile.cs:19756-19763`: the ricochet reflects
    /// X only when `velocity.X != lastVelocity.X` (X blocked) and Y only
    /// when Y was blocked with `lastVelocity.Y > 1f`; a Y-only hit keeps X.
    #[test]
    fn c2026_spear_core_ricochets_only_the_blocked_axis() {
        // Y-only hit: falling at (3,6) onto tile (10,10) (y=160); the box
        // (pos.y 138..156) moves 6 down into it. X is not blocked → X stays.
        let mut w = world();
        put(&mut w, 10, 10, 0);
        let mut p = proj(ORNAMENT_HOSTILE, 3.0, 6.0);
        p.pos = Vec2::new(160.0, 138.0);
        frost_shot_step(&mut p, &w);
        assert_eq!(p.vel.x, 3.0, "Y-only contact does not flip X");
        assert!((p.vel.y - -3.0).abs() < 1e-6, "Y reflects: 6 * -0.5");

        // X-only hit: moving (4,2) into the wall at x=176; the incoming Y
        // (2 > 1) is NOT blocked → Y stays 2 (the old code flipped it).
        let mut w = world();
        put(&mut w, 11, 10, 0);
        let mut p = proj(ORNAMENT_HOSTILE, 4.0, 2.0);
        p.pos = Vec2::new(156.0, 160.0);
        frost_shot_step(&mut p, &w);
        assert!((p.vel.x - -2.0).abs() < 1e-6, "X reflects: 4 * -0.5");
        assert_eq!(p.vel.y, 2.0, "X-only contact does not flip Y");

        // Blocked Y with lastVelocity.Y == 1: the `> 1f` gate refuses the
        // reflect, leaving TileCollision's resolved 0.5 (160 - 159.5).
        let mut w = world();
        put(&mut w, 10, 10, 0);
        let mut p = proj(ORNAMENT_HOSTILE, 0.0, 1.0);
        p.pos = Vec2::new(160.0, 141.5);
        frost_shot_step(&mut p, &w);
        assert!((p.vel.y - 0.5).abs() < 1e-6, "lastY <= 1: no reflect");
    }

    /// c2026 / a08-059 — the solid gate is `tile.nactive()` (`:2326`:
    /// `!tile.active() || tile.inActive()`): an actuated-off tile blocks
    /// nothing; the same tile active blocks the full-box sweep.
    #[test]
    fn c2026_spear_core_ignores_actuated_tiles() {
        use tr_core::tile::FLAG_INACTIVE;
        let mut w = world();
        let i = put(&mut w, 11, 10, 0);
        w.tiles[i].flags |= FLAG_INACTIVE;
        let mut p = proj(SPIKE, 4.0, 0.0);
        p.pos = Vec2::new(144.0, 150.0);
        frost_shot_step(&mut p, &w);
        assert_eq!(p.vel.x, 4.0, "an actuated-off tile does not block");
        assert_eq!(p.vel.y, 0.0);

        // The same tile active: full-box X contact → reflect.
        w.tiles[i].flags &= !FLAG_INACTIVE;
        let mut p = proj(SPIKE, 4.0, 0.0);
        p.pos = Vec2::new(144.0, 150.0);
        frost_shot_step(&mut p, &w);
        assert!((p.vel.x - -2.0).abs() < 1e-6, "the active tile blocks");
    }

    /// c19137 / c19138 — the slide zeroing compares the f32 slot widened to
    /// double (`:25396`) and raises `netUpdate = true` (`:25399`).
    /// 0.010309278f32 * 0.97f32 rounds to exactly 0.01f32 (0.009999999776 in
    /// double, which is `< 0.01`), so the V is zeroed and flagged for sync.
    #[test]
    fn c19137_spear_core_zeroes_small_slide_and_sets_net_update() {
        let w = world();
        let mut p = proj(ORNAMENT_HOSTILE, 0.010309278, 0.0);
        p.ai[0] = 5.0;
        p.net_update = false;
        frost_shot_step(&mut p, &w);
        assert_eq!(p.vel.x, 0.0, "0.01f32 < 0.01 double (`:25396`)");
        assert!(p.net_update, "netUpdate = true (`:25399`)");
    }

    /// c19139 — wet aiStyle-14 ricochet: `wetVelocity` comes from the single
    /// pre-ricochet `TileCollision` (`:17626-17669`) and is what
    /// `UpdatePosition` integrates (`:20460-20463`); the ricochet
    /// (`:19756-19763`) edits `velocity` only.
    #[test]
    fn c19139_wet_spear_core_integrates_pre_ricochet_wet_velocity() {
        let mut w = world();
        put(&mut w, 11, 10, 127);
        let mut p = proj(ORNAMENT_HOSTILE, 4.0, 0.0);
        p.pos = Vec2::new(156.0, 160.0);
        p.wet = true;
        p.wet_capture = Some(p.vel);
        frost_shot_step(&mut p, &w);
        assert!((p.vel.x - -2.0).abs() < 1e-6, "ricochet on velocity: 4 * -0.5");
        assert!(
            (p.pos.x - 158.0).abs() < 1e-4,
            "wetVelocity.x = the blocked axis restored to 2 (not -1)"
        );
    }

    /// A04-0079 / `Projectile.cs:19869-19873` + `:19878` → `:20460-20467` — a
    /// frost aiStyle-1 tile-hit kill adds the collision-clipped delta twice
    /// (the HandleMovement default arm + the trailing UpdatePosition).
    #[test]
    fn a04_0079_frost_shot_tile_hit_death_adds_the_clipped_step_twice() {
        let mut w = world();
        // Tile (11, 10) spans px 176..192 x 160..176. The 3x3 PineNeedle at
        // (160,160), vel 20 → the probe lands at 180..183 (hit) and
        // TileCollision clips X to 176-163 = 13: 160 + 13 (`:19871`) + 13
        // (`:20466`) = 186.
        put(&mut w, 11, 10, 1);
        let mut p = proj(PINE_NEEDLE_HOSTILE, 20.0, 0.0);
        frost_shot_step(&mut p, &w);
        assert!(!p.active, "the blocked move kills (`:19872`)");
        assert_eq!(p.time_left, 0);
        assert_eq!(
            p.pos,
            Vec2::new(186.0, 160.0),
            "clipped step (`:19871`) + UpdatePosition (`:20466`)"
        );
    }

    /// A05 C0424 — `:17626-17710` + `:19869-19878` + `:20460-20467`: the
    /// blocked style-1 kill applies the slope position delta (dry) and, while
    /// wet, integrates `velocity` then the dragged `wetVelocity` instead of
    /// the post-slope velocity twice.
    #[test]
    fn a5_c0424_blocked_move_applies_slope_delta_and_wet_drag() {
        // Dry slope-only block: the 3x3 needle at (160,158) overlaps the
        // slope-1 tile at (10,10); SlopeCollision pulls pos.y 158 -> 157 and
        // the position delta flags the blocked kill.
        let mut w = world();
        let i = put(&mut w, 10, 10, 1);
        w.tiles[i].set_slope(1);
        let mut p = proj(PINE_NEEDLE_HOSTILE, 0.0, 0.0);
        p.pos = Vec2::new(160.0, 158.0);
        frost_shot_step(&mut p, &w);
        assert!(!p.active, "the slope snap flags the blocked kill");
        assert_eq!(p.pos, Vec2::new(160.0, 157.0), "slope position delta applied");

        // Dry wall hit (20,4) -> TileCollision clips to (13,4); the blocked
        // arm adds the velocity, UpdatePosition adds it again: (186,168).
        let mut w = world();
        put(&mut w, 11, 10, 1);
        let mut p = proj(PINE_NEEDLE_HOSTILE, 20.0, 4.0);
        p.pos = Vec2::new(160.0, 160.0);
        frost_shot_step(&mut p, &w);
        assert!(!p.active);
        assert_eq!(p.pos, Vec2::new(186.0, 168.0), "dry: clipped velocity twice");

        // Wet wall hit: wetVelocity = (clipped.x = 13, 4 * 0.5 = 2). The
        // blocked arm adds velocity (13,4), UpdatePosition adds wetVelocity
        // (13,2) -> (186,166), not the dry (186,168).
        let mut w = world();
        put(&mut w, 11, 10, 1);
        let mut p = proj(PINE_NEEDLE_HOSTILE, 20.0, 4.0);
        p.pos = Vec2::new(160.0, 160.0);
        p.wet = true;
        frost_shot_step(&mut p, &w);
        assert!(!p.active);
        assert_eq!(p.pos, Vec2::new(186.0, 166.0), "wet adds the dragged wetVelocity");
    }

    /// A05 C0425 — `:17866-17908`: the aiStyle-14 dry tick runs SlopeCollision
    /// after TileCollision (346/352 have `correctSlopeCollision == false`), so
    /// both boxes are pulled onto the slope instead of stopping at its edge.
    #[test]
    fn a5_c0425_spear_dry_hit_applies_slope_collision() {
        // 346 Ornament (18x18) at (160,143): bottom 161 is 1 px into the
        // slope-1 tile at (10,10) (top y=160) -> pos.y = 160 - 18 = 142.
        let mut w = world();
        let i = put(&mut w, 10, 10, 1);
        w.tiles[i].set_slope(1);
        let mut p = proj(ORNAMENT_HOSTILE, 0.0, 0.0);
        p.pos = Vec2::new(160.0, 143.0);
        frost_shot_step(&mut p, &w);
        assert_eq!(p.pos, Vec2::new(160.0, 142.0), "18x18 box pulled onto the slope");
        assert_eq!(p.vel, Vec2::new(0.0, 0.0), "zero velocity holds");

        // 352 Spike (30x30) at (160,131): bottom 161 -> pos.y = 160 - 30 = 130.
        let mut w = world();
        let i = put(&mut w, 10, 10, 1);
        w.tiles[i].set_slope(1);
        let mut p = proj(SPIKE, 0.0, 0.0);
        p.pos = Vec2::new(160.0, 131.0);
        frost_shot_step(&mut p, &w);
        assert_eq!(p.pos, Vec2::new(160.0, 130.0), "30x30 box pulled onto the slope");
    }
}
