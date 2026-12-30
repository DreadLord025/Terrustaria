//! Projectile DEATH dust — the per-kind bursts inside `Projectile.Kill()`
//! (`decompiled/Terraria/Projectile.cs:71767-79001`; `Kill()` 71767-71786,
//! `Kill_Inner()` 71787-79001), W4-g65.
//!
//! # Scope
//!
//! The TRAIL dust (the per-tick AI arms, `AI_001`/`AI_026`/…) is the g63/g64
//! lanes; this module owns only the dust that fires ONCE when a slot dies —
//! the `Kill()` body's per-type `Dust.NewDust*` bursts. The i18 special-bullet
//! deaths (`:75250-76039`) and the i17 special-arrow deaths stay with their
//! main-landed modules; only UNCLAIMED arms are ported here.
//!
//! # Wiring
//!
//! The pool cannot borrow the App's `DustPool` or hold the live
//! `UpdateProjectiles` stream alongside its `rng` parameter, so the death
//! hook SNAPSHOTS the dying slot into a [`DeathSnapshot`]. On the live
//! `UpdateProjectiles` stream (a concrete `UnifiedRandom`, the
//! `inline_death_dust` pool flag set by `world_sim/projectiles.rs`) the hook
//! drains that snapshot INLINE at the `Kill()` seam — the C# runs each dying
//! slot's dust draws inside its own `Update`, interleaved with the later
//! slots' AI draws on `Main.rand` (the gun-splash `drain_one` precedent,
//! `projectile.rs:53155-53161`). A scripted (test) stream keeps the queued
//! lane: the world-sim pass drains the snapshots at its tail ([`drain`]).
//! Every explicit `Main.rand` draw the C# arm takes AND the `new_dust`
//! internals run on the live stream in C# order, per death in slot order.
//!
//! The hook is `ProjectilePool::update_dust`'s `!active` seam (the
//! `!died_out_of_world` guard matches `Kill()`'s call); [`DeathSnapshot::of`]
//! runs there before any death arm mutates the corpse, and
//! `world_sim/projectiles.rs` drains any queued (scripted) snapshots after
//! the gun-splash pass. `setApprenticeT3` is read from the local player at the
//! same seam (the pool only dispatches locally-owned slots, so owner folds).
//!
//! # The DustPool contract (origin/task/W4-d50-dust-type-table)
//!
//! The bodies are emitted through the verbatim `DustPool::new_dust` family
//! (`tr_core::particles`, S1-E-1): the guard chain, the off-screen cull, the
//! pressure bands, the default block, the ChildSafety re-type and the per-type
//! tweak chain all run there. This module only resolves the C# arm's ARGUMENTS
//! and its post-spawn field writes (`noGravity`, `scale *=`, `velocity *=`,
//! `fadeIn`, …); the drain applies the writes to whatever slot `new_dust`
//! returned — the sentinel included (the C# writes `Main.dust[6000]` too).
//!
//! # RNG census
//!
//! Per arm, the explicit draws are listed at the arm below in source order;
//! they ride the drain's `rng` (the live `UpdateProjectiles` stream) ahead of
//! that arm's `new_dust` internals. An arm whose only randomness is the
//! internals (e.g. the 17/31/42 plain bursts) spends its stream entirely inside
//! `new_dust`.
//!
//! CODE-ONLY MODE (W4-g65): no compiler invoked on this branch; the witness
//! tests at the bottom are WRITTEN NOT RUN, every expected value hand-derived
//! from the cited C# lines on a cloned `UnifiedRandom`.
//!
//! # The g16 gore compose (research/346 §2c)
//!
//! g16 (`72e4cae20`, `gore_death_arms` + the special-bullet/arrow/thrown hooks)
//! spawns the REAL gore bodies for the Kill arms, Kill-side ONCE per death on
//! the same `!active` seam this module snapshots. The pools are DISJOINT — g16
//! writes `GorePool`, this module writes `DustPool`, neither reads the other —
//! but the STREAM is SHARED: both consume `Main.rand`
//! (`RngKey::UpdateProjectiles`). So every gore row g16 spawns is a row this
//! module must NOT also census: the `gore_census` calls and the inline
//! `Next(61,64)`/`Next(16,18)`/`Next(276,283)` loops below are draws-only
//! stand-ins that DOUBLE-FEED the stream once g16's bodies are live. The
//! per-kind drop-hunks are pinned in research/346 §2c (execute at the
//! g65×g16 merge, g16's bodies KEEP — they carry the bodies AND the draws).
//! MERGER RECEIPT (integration/batch-G): hunks 18-29 EXECUTED — the
//! 645/617/452/454/448/240/284/286/41/955/681 censuses dropped whole, the
//! shared arms gated per-kind (the DD2 census dropped whole — g16's
//! PHANTOM_PHOENIX arm owns the 664/666/668/706 rows; 459|709 the 709 only,
//! 9|503 the 503 only — the unconditional Next(16,18) kept),
//! the 178/289 confetti drain arms pass gores=0 (their gore rows run inline
//! in `gore_death_arms` after the dust loops, `:76076-76133`); the 12's two
//! loops and the KEEP set stay. §2b hunks 15-17 EXECUTED: the 358/406/1042
//! gun arms + smoke_puff + its witness dropped (d6's gun_splash survives,
//! research/298 §3.3). §2a hunks 1-14 target d77/g3/g1 lanes NOT in this
//! batch — they ride those lanes' own merges (obligation recorded).
//! The bomb family needs no drop: `explode_bomb`'s gore rows ride the pass
//! stream while its `Damage()` walk keeps the frozen zero-rng `FastRandom`
//! (the M4-PROJ-9 deviation) — no double-feed, and none of the bomb kinds
//! (28/29/30/37/397/516/517/519) has a drain arm.

use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::UnifiedRandom;
use tr_core::World;

use crate::projectile::{Projectile, TRAIL_RING_CAP};

/// `Color.Lerp(a, b, t)` (XNA/FNA): `amount = MathHelper.Clamp(t, 0, 1)`, then
/// the per-channel `(int)(a + (b - a) * amount)` — the 384/386
/// CornflowerBlue→White blend. The clamp matters for type 1024 (`:76352`),
/// whose `num620 / 10f` reaches 1.1/1.2; every other caller passes `t <= 1`.
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color::new(l(a.r, b.r), l(a.g, b.g), l(a.b, b.b), l(a.a, b.a))
}

/// `Utils.SafeNormalize(Vector2.Zero)` (`Utils.cs:1928-1935`) for the guarded
/// arms (e.g. the 662/685/680 `oldVelocity.SafeNormalize(Vector2.Zero)`):
/// an exactly-zero (or NaN) vector maps to `(0, 0)`, the C# default.
/// Arms that mirror XNA's unguarded `Vector2.Normalize` use [`xna_normalize`]
/// instead (zero → `(NaN, NaN)`).
fn safe_normalize(v: Vec2) -> Vec2 {
    v.normalize_or_zero()
}

/// XNA `Vector2.Normalize` **without** the zero guard — the 523 kick
/// (`Projectile.cs:74649`) and the 507/508 walk (`:75410`): divides by the
/// length, so an exactly-zero input yields `(NaN, NaN)` (the C# keeps that
/// NaN, and `new_dust`'s rectangle cast then culls the spawn). Distinct from
/// [`safe_normalize_unit_y`] and the guarded SafeNormalize arms.
fn xna_normalize(v: Vec2) -> Vec2 {
    v.normalize()
}

/// `Utils.SafeNormalize(Vector2.UnitY)` (`Utils.cs:1928-1935`): the default
/// `UnitY` when the vector is exactly zero OR has a NaN component, else XNA's
/// `Vector2.Normalize` (which yields NaN for a non-zero input whose length
/// underflows — unreachable through this guard's normal path).
fn safe_normalize_unit_y(v: Vec2) -> Vec2 {
    if v == Vec2::ZERO || v.is_nan() {
        Vec2::Y
    } else {
        v.normalize()
    }
}

/// `base.position.X += base.width / 2` — the inline resize idiom's **integer**
/// half widths (`Projectile.cs:73163-73169`, `:75250-75255`, `:75303-75308`).
/// Distinct from `Entity.Center` (`Entity.cs:50-60`), which adds `width / 2f`;
/// arms that read `base.Center` keep the float form. The two differ by 0.5 px
/// on an odd width, so only the int-division arms use this helper.
fn resize_center(s: &DeathSnapshot) -> Vec2 {
    Vec2::new(s.pos.x + (s.w / 2) as f32, s.pos.y + (s.h / 2) as f32)
}

/// `GetConstellationColor` (1039, `Projectile.cs:21665-21683`) /
/// `GetFairyQueenWeaponsColor` (931/932, `:21685-21693` ->
/// `GetFairyQueenWeaponsColorFull`, `:21695-21969`): the constellation colour
/// has no name switch; the fairy-queen colour dispatches on
/// `Main.player[owner].name` through the ported
/// `mount_dust::fairy_queen_weapons_color_full` (the dev-name switch and its
/// early-return lerps included). Both calls pass the default
/// alphaChannelMultiplier 1, lerpToWhite 0 and luminance 0.5, `Opacity =
/// 1 - alpha/255`.
fn fairy_queen_dust_color(s: &DeathSnapshot) -> Color {
    let opacity = 1.0 - s.alpha as f32 / 255.0;
    let is_constellation = s.kind == 1039;
    let name = if is_constellation {
        ""
    } else {
        s.player_dev_name.unwrap_or("")
    };
    crate::mount_dust::fairy_queen_weapons_color_full(
        name,
        !is_constellation && s.player_active,
        s.player_center,
        Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5),
        s.ai1,
        1.0,
        0.0,
        opacity,
        0.5,
    )
}

/// `Utils.ToRotationVector2(angle)` (`Utils.cs:1733-1736`): `(cos, sin)` in
/// double of the widened float, cast back to f32.
fn rotation_vector(angle: f32) -> Vec2 {
    Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32)
}

/// `Vector2.Lerp(a, b, t)` (XNA): `a + (b - a) * t` per axis — the center-lerp
/// death arms' position write.
fn lerp_vec(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    a + (b - a) * t
}

/// `Utils.RotatedBy(radians)` (`Utils.cs:1744-1753`, centre = 0): the cos/sin
/// run in DOUBLE of the widened float angle, cast back to f32, then the f32
/// component multiply-add — the firework rings' and the 385 ring's per-spoke
/// spin (the C# `.RotatedBy(angle)` binds the `double` overload).
fn rotated_by(v: Vec2, angle: f32) -> Vec2 {
    let c = (angle as f64).cos() as f32;
    let s = (angle as f64).sin() as f32;
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// `Vector2.ToRotation` (`Utils.cs:1721-1724`): `(float)Math.Atan2(Y, X)`.
fn to_rotation(v: Vec2) -> f32 {
    (v.y as f64).atan2(v.x as f64) as f32
}

/// `MathHelper.Lerp(a, b, t)` (scalar): `a + (b - a) * t`, f32 order.
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.Remap(fromValue, fromMin, fromMax, toMin, toMax)` (`Utils.cs:345-
/// 348`, clamped): `Lerp(toMin, toMax, GetLerpValue(fromMin, fromMax,
/// fromValue, clamped))` — the 985 fan's radius ramp.
fn remap_f32(from_value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp_f32(to_min, to_max, crate::projectile::get_lerp_value(from_min, from_max, from_value))
}

/// `MathHelper.SmoothStep(v1, v2, t)` — the zero-tangent Hermite
/// `(2v1-2v2)t³ + (3v2-3v1)t² + v1` with the clamped amount and the
/// near-zero/one guards (the `projectile_ai_empress::smooth_step` form).
fn smooth_step_f32(v1: f32, v2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let t3 = t * t * t;
    let t2 = t * t;
    if t.abs() <= f32::from_bits(1) {
        return v1;
    }
    if t == 1.0 {
        return v2;
    }
    (2.0 * v1 - 2.0 * v2) * t3 + (3.0 * v2 - 3.0 * v1) * t2 + v1
}

/// `Vector2.SmoothStep` — the per-component [`smooth_step_f32`] (the 418
/// firework's spoke blend).
fn smooth_step_vec(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    Vec2::new(smooth_step_f32(a.x, b.x, t), smooth_step_f32(a.y, b.y, t))
}

/// The firework rings' shared velocity kick (`:78163-78177` et al.): read the
/// dust's OWN post-spawn velocity, guard an exactly-zero vector to `(1, 0)`,
/// rescale it to `speed` (the `speed / sqrt(x²+y²)` factor), apply the per-axis
/// `xmul`/`ymul` (left-associated f32, the C#'s `x * factor * 1.25f`), then
/// `velocity *= damp` and add the rescaled vector. The 167/168/169-tail/170/
/// 415-tail/418-tail shape.
fn ring_kick(d: &mut tr_core::particles::Dust, speed: f32, damp: f32, xmul: f32, ymul: f32) {
    let mut x = d.velocity.x;
    let mut y = d.velocity.y;
    if x == 0.0 && y == 0.0 {
        x = 1.0;
    }
    let f = speed / (x * x + y * y).sqrt();
    let sx = x * f * xmul;
    let sy = y * f * ymul;
    d.velocity *= damp;
    d.velocity.x += sx;
    d.velocity.y += sy;
}

/// `Utils.NextVector2Square(min, max)` (`Utils.cs:1278-1281`): TWO
/// `NextDouble` draws, `(max-min)*NextDouble()+min` per axis — the
/// queen-slime/sparkle rings' position jitter.
fn next_vector2_square(rng: &mut UnifiedRandom, min: f32, max: f32) -> Vec2 {
    let x = (max - min) * rng.next_double() as f32 + min;
    let y = (max - min) * rng.next_double() as f32 + min;
    Vec2::new(x, y)
}

/// `Utils.RotatedByRandom(maxRadians)` (`Utils.cs:1777-1780`): TWO
/// `NextDouble` draws, `RotatedBy(NextDouble()*max − NextDouble()*max)` —
/// the 659 spirit-flame ring's position scatter. Returns the rotated vector
/// (the double-angle [`rotated_by`] precision).
fn rotated_by_random(rng: &mut UnifiedRandom, v: Vec2, max_radians: f32) -> Vec2 {
    let a = rng.next_double() * max_radians as f64 - rng.next_double() * max_radians as f64;
    let c = a.cos() as f32;
    let s = a.sin() as f32;
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// `NPC.AI_121_QueenSlime_GetDustColor` (`NPC.cs:45675-45680`): TWO
/// `NextFloat` draws — `Lerp((0,160,255), Lerp((200,200,200),(255,80,255),
/// NextFloat), NextFloat)`. The inner lerp's float draws FIRST (the C#
/// argument evaluation order: the inner `Color.Lerp` is `value2`).
fn queen_slime_dust_color(rng: &mut UnifiedRandom) -> Color {
    let inner_t = rng.next_float();
    let outer_t = rng.next_float();
    let inner = lerp_color(Color::new(200, 200, 200, 255), Color::new(255, 80, 255, 255), inner_t);
    lerp_color(Color::new(0, 160, 255, 255), inner, outer_t)
}

/// `Kill()`'s 664/666/668/706 DD2 explosion dust (`:73074-73143`). The
/// caller computes the resized box first: `position = Center` with the OLD
/// box, then width = height = 16×num129, then `Center = position` — so the
/// new top-left = oldCentre − (16×num129)/2 and the centre stays the old
/// centre (`Entity.cs:50-59`). The T3 variant doubles the counts/radii and
/// swaps the mid dust to 270 (`:73085-73096`); the flag rides the snapshot
/// from the owner. Five dust loops; the trailing gore loop
/// (`:73145-73159`) is g16's — `gore_death_arms` rows all four kinds onto
/// `dd2_explosion_gores` (bodies AND draws).
fn dd2_explosion_dust(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
) {
    let (mut n31a, mut n6, mut nmid, mut n6x, mut n31x) = (4, 20, 20, 10, 20);
    let mut fade = 1.5f32;
    let mut box_size = 6;
    let mut mid_type = 6;
    if s.apprentice_t3 {
        n31a += 4;
        n31x += 10;
        n6 += 20;
        nmid += 30;
        n6x /= 2;
        fade += 0.5;
        box_size += 7;
        mid_type = 270;
    }
    let size = (16 * box_size) as f32;
    let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
    let pos = center - Vec2::splat(size * 0.5);
    let w = 16 * box_size;
    let pi = std::f32::consts::PI;
    let vel_rot = to_rotation(s.vel);
    for _ in 0..n31a {
        let idx = dust.new_dust(rng, ctx, world, pos, w, w, 31, 0.0, 0.0, 100, Color::default(), 1.5);
        let scatter = rotated_by_random(rng, Vec2::Y, pi);
        dust.slot_mut(idx).position = center + scatter * rng.next_double() as f32 * size / 2.0;
    }
    for _ in 0..n6 {
        let idx = dust.new_dust_direct(rng, ctx, world, pos, w, w, 6, 0.0, 0.0, 200, Color::default(), 2.5);
        let d = dust.slot_mut(idx);
        let scatter = rotated_by_random(rng, Vec2::Y, pi);
        d.position = center + scatter * rng.next_double() as f32 * size / 10.0;
        d.velocity *= 16.0;
        if d.velocity.y > -2.0 {
            d.velocity.y *= -0.4;
        }
        d.no_light = true;
        d.no_gravity = true;
    }
    for _ in 0..nmid {
        let idx = dust.new_dust_direct(rng, ctx, world, pos, w, w, mid_type, 0.0, 0.0, 100, Color::default(), 1.5);
        let d = dust.slot_mut(idx);
        let scatter = rotated_by_random(rng, Vec2::Y, pi);
        d.position = center + scatter * rng.next_double() as f32 * size / 2.0;
        d.velocity *= 2.0;
        d.no_gravity = true;
        d.fade_in = fade;
    }
    for _ in 0..n6x {
        let idx = dust.new_dust(rng, ctx, world, pos, w, w, 6, 0.0, 0.0, 0, Color::default(), 2.7);
        let d = dust.slot_mut(idx);
        let scatter = rotated_by_random(rng, Vec2::X, pi);
        d.position = center + rotated_by(scatter, vel_rot) * size / 2.0;
        d.no_gravity = true;
        d.velocity *= 3.0;
    }
    for _ in 0..n31x {
        let idx = dust.new_dust(rng, ctx, world, pos, w, w, 31, 0.0, 0.0, 0, Color::default(), 1.5);
        let d = dust.slot_mut(idx);
        let scatter = rotated_by_random(rng, Vec2::X, pi);
        d.position = center + rotated_by(scatter, vel_rot) * size / 2.0;
        d.no_gravity = true;
        d.velocity *= 3.0;
    }
    // `:73145-73159` — the trailing gore loop (scatter + lift variant).
    // g16 owns the bodies AND the draws for ALL FOUR kinds: `gore_death_arms`
    // rows `FLAME_BURST_SHOT_1|2|3 | PHANTOM_PHOENIX` (706) onto
    // `dd2_explosion_gores`, so no census may run here (a 706-only census
    // double-feeds the shared `:73145-73159` loop).
}

/// The trail-position dust PAIR (`:78789-78836`): for `i in start..end`, two
/// dust of `dust_type` at `pos − oldVel×(30/i)` box 8×8 speed oldVel alpha
/// `alpha`, scale `scale_a` (noGravity when `ng_a`, vel×`mul_a`) + scale
/// `scale_b` (noGravity when `ng_b`, vel×`mul_b`). The 115/116 shape (position
/// = `s.pos`). No explicit draw.
#[allow(clippy::too_many_arguments)]
fn trail_pair(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    start: i32,
    end: i32,
    dust_type: i32,
    alpha: i32,
    scale_a: f32,
    scale_b: f32,
    ng_a: bool,
    ng_b: bool,
    mul_a: f32,
    mul_b: f32,
) {
    for i in start..end {
        let off = s.old_vel * (30.0 / i as f32);
        let pos = s.pos - off;
        let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, dust_type, s.old_vel.x, s.old_vel.y, alpha, Color::default(), scale_a);
        let d = dust.slot_mut(idx);
        if ng_a {
            d.no_gravity = true;
        }
        d.velocity *= mul_a;
        let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, dust_type, s.old_vel.x, s.old_vel.y, alpha, Color::default(), scale_b);
        let d = dust.slot_mut(idx);
        if ng_b {
            d.no_gravity = true;
        }
        d.velocity *= mul_b;
    }
}

/// The trail-position dust PAIR at `oldPos` (`:78856-78888`): the [`trail_pair`]
/// shape but the position base is `s.old_pos` — the 132/156 shape. No explicit
/// draw.
#[allow(clippy::too_many_arguments)]
fn trail_pair_oldpos(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    start: i32,
    end: i32,
    dust_type: i32,
    alpha: i32,
    scale_a: f32,
    scale_b: f32,
    ng_a: bool,
    ng_b: bool,
    mul_a: f32,
    mul_b: f32,
) {
    for i in start..end {
        let off = s.old_vel * (30.0 / i as f32);
        let pos = s.old_pos - off;
        let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, dust_type, s.old_vel.x, s.old_vel.y, alpha, Color::default(), scale_a);
        let d = dust.slot_mut(idx);
        if ng_a {
            d.no_gravity = true;
        }
        d.velocity *= mul_a;
        let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, dust_type, s.old_vel.x, s.old_vel.y, alpha, Color::default(), scale_b);
        let d = dust.slot_mut(idx);
        if ng_b {
            d.no_gravity = true;
        }
        d.velocity *= mul_b;
    }
}

/// `Utils.NextVector2Circular(rng, halfW, halfH)` (`Utils.cs:1293-1296`):
/// `NextVector2Unit() * (halfW, halfH) * NextFloat()` — the unit draw (one
/// `NextFloat`, float angle, double cos/sin) THEN a second `NextFloat` radius.
fn next_vector2_circular(rng: &mut UnifiedRandom, half_w: f32, half_h: f32) -> Vec2 {
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    let unit = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
    let r = rng.next_float();
    Vec2::new(unit.x * half_w * r, unit.y * half_h * r)
}

/// The bottom-edge single-dust arm (`:75978-76019` et al.): gated
/// `velocity.Y > 0`, one dust of `dust_type` at `pos + (0, h−2)` box 2×2,
/// `position.X -= 2`, `alpha = 38`, `velocity *= 0.1`, `velocity += −oldVel ×
/// 0.25`, `scale = 0.95`, optionally `noGravity`. The 239/245/264 shape. No
/// explicit draw.
fn bottom_dust(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    dust_type: i32,
    no_gravity: bool,
) {
    if s.vel.y > 0.0 {
        let pos = Vec2::new(s.pos.x, s.pos.y + s.h as f32 - 2.0);
        let idx = dust.new_dust(rng, ctx, world, pos, 2, 2, dust_type, 0.0, 0.0, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        if no_gravity {
            d.no_gravity = true;
        }
        d.position.x -= 2.0;
        d.alpha = 38;
        d.velocity *= 0.1;
        d.velocity += -s.old_vel * 0.25;
        d.scale = 0.95;
    }
}

/// The center-lerp dust burst (`:74866-74878` et al.): `Next(count_min,
/// count_max)` dust of `dust_type` at Center 0×0 alpha 100 scale `scale`, each
/// `velocity *= vel_mul`, `velocity.Y -= 1`, optionally `position -= One×4`,
/// then `position = Lerp(position, Center, 0.5)`, `noGravity = true`. The
/// 435/436/462/631 shape. The count draw rides BEFORE the spawns.
#[allow(clippy::too_many_arguments)]
fn center_lerp_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count_min: i32,
    count_max: i32,
    dust_type: i32,
    scale: f32,
    vel_mul: f32,
    subtract_one4: bool,
) {
    let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
    let count = rng.next_range(count_min, count_max);
    for _ in 0..count {
        let idx = dust.new_dust(rng, ctx, world, center, 0, 0, dust_type, 0.0, 0.0, 100, Color::default(), scale);
        let d = dust.slot_mut(idx);
        d.velocity *= vel_mul;
        d.velocity.y -= 1.0;
        if subtract_one4 {
            d.position -= Vec2::ONE * 4.0;
        }
        d.position = lerp_vec(d.position, center, 0.5);
        d.no_gravity = true;
    }
}

/// The dying slot's snapshot the death arms read (`base.position`,
/// `base.width/height`, `base.velocity`, `base.scale`, `base.ai`). Taken at the
/// death hook BEFORE any other hook mutates the corpse (the C# `Kill()` reads
/// the live slot throughout its body). `kind` selects the arm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DeathSnapshot {
    pub kind: u16,
    pub pos: Vec2,
    pub w: i32,
    pub h: i32,
    pub vel: Vec2,
    pub scale: f32,
    /// `base.oldVelocity` — the 93/323-family death arms read it. The C#
    /// latches `oldVelocity = velocity` at the START of every sub-step
    /// (`Projectile.cs:16776`). The pool's update loop latches the same value
    /// in its local `old_velocity` (`projectile.rs:45304/45319`) and threads
    /// it into [`DeathSnapshot::of`] at the death hook
    /// (`projectile.rs:52699`) — it is the pre-AI/pre-movement velocity.
    pub old_vel: Vec2,
    /// `base.ai[1]` — the 346/335/589 colour/type picks read it.
    pub ai1: f32,
    /// `base.ai[0]` — the 659 spirit-flame death gate reads it (`ai[0] >= 0`).
    pub ai0: f32,
    /// `base.rotation` — the 598/971 walking-position arms read it.
    pub rot: f32,
    /// `base.direction` — the 384/386 speed argument reads it.
    pub direction: i32,
    /// `base.alpha` — the 206 death gate reads it (`alpha < 255`).
    pub alpha: i32,
    /// `base.oldPosition` — the 132/156/343 trail-position arms read it. The
    /// C# latches `oldPosition = position` after the AI and before
    /// `HandleMovement` every sub-step (`Projectile.cs:17023`); the pool
    /// stamps the same latch on the slot (`projectile.rs:46941`) and the
    /// snapshot reads it here (a08-023).
    pub old_pos: Vec2,
    /// `base.localAI[1]` — the 985 Terraspark death gate reads it
    /// (`localAI[1] != 1f` suppresses the fan).
    pub local_ai1: f32,
    /// `Main.player[owner].setApprenticeT3` — the 664/666/668/706 DD2
    /// explosion's big-burst variant (`:73085-73096`). A04-0065 — populated at
    /// the death hook from the SLOT OWNER (the local `Player` or the remote
    /// peer's synced armor snapshot; no player → false).
    pub apprentice_t3: bool,
    /// `this.MaxUpdates` (`extraUpdates + 1`) — the 634/635 lunar-flare
    /// death's kick vector scales by it (`:73277`).
    pub max_updates: f32,
    /// `base.ai[2]` — the 590 shadow-flame death's gore/dust variant gate
    /// (`ai[2] == 1f` → dust 31 + gore 61, `:73940/73953`).
    pub ai2: f32,
    /// `base.wet` — the 1037/1049 death's `!wet` dust gate (`:75336`). The
    /// pool's centre-cell liquid probe stand-in (the S1-P-i35 field doc).
    pub wet: bool,
    /// `owner == Main.myPlayer` — the 772 DropGeodeGems loot gate
    /// (`Projectile.cs:76606`) and the 1097 ai[1]==1 child-burst gate
    /// (`:75800`). Set by the death hook (`projectile.rs`).
    pub owner_is_local: bool,
    /// `this.owner` (`Projectile.cs` field) — the 601 portal dust colour's
    /// `PortalHelper.GetPortalColor(owner, (int)ai[0])` player index.
    pub owner: u8,
    /// `Main.netMode` (`0` SP, `1` client, `2` server) — the 601 portal
    /// colour's SP/multiplayer branch (`PortalHelper.cs:383-391`), stamped by
    /// the death hook from `ProjectilePool::set_death_net_mode`.
    pub net_mode: u8,
    /// `this.damage` — the 12's `< 100` extra-burst gate (`:77328`). The burst
    /// is dead code in C#: `:77328` sits inside the `else` of
    /// `if (type == 12 || type == 955)` (`:77276-77305`), so it only runs for
    /// 9/503 where `type == 12` is false (and the only live type-12 spawn
    /// passes damage 1000, `:54042`). The field is read by the witnesses
    /// only (the 12 dead-gate pin + the 281 damage-neutrality pin).
    pub damage: i32,
    /// `this.noDropItem` — the 12 Fallen Star drop gate (`:79355`, inside
    /// `Kill_ExplodeTiles`'s `!noDropItem` block, the coil-refund precedent).
    /// A04-0034.
    pub no_drop_item: bool,
    /// `this.oldPos` (`Projectile.cs:391`) — the per-kind trail ring
    /// (`TrailCacheLength[type]` deep: 30 for 16/34, 25 for 1047, 60 for 79,
    /// 20 for 711/686/931/1039, …; `p.trail_len`). The pool fills it via
    /// `shift_trailing_history` for the `trailing_mode >= 0` kinds; an
    /// un trailed kind's ring stays ZERO, so its trail loop spawns nothing
    /// (the C#'s own "no entry" break).
    pub old_pos_ring: [Vec2; TRAIL_RING_CAP],
    /// `this.oldPos.Length` after `SetDefaults`' `Array.Resize`
    /// (`Projectile.cs:733-742`, `ProjectileID.Sets.TrailCacheLength`):
    /// the death arms walk `0..trail_len` and derive `GetLerpValue` and the
    /// 0.3/0.65/0.75/0.85 thresholds from it — not from the storage cap.
    pub trail_len: usize,
    /// `Main.player[owner].name` matched against the
    /// `GetFairyQueenWeaponsColorFull` dev-name switch (`Projectile.cs:21704-
    /// 21958`) — the 931/932 fairy-queen death colour reads it (`None` = the
    /// generic hsl path). Stamped at the death hook from the pool's player
    /// name (`ProjectilePool::set_player_name`).
    pub player_dev_name: Option<&'static str>,
    /// `Main.player[owner].active` — the dev-name switch only fires for an
    /// active player (`:21702`).
    pub player_active: bool,
    /// `Main.player[owner].Center` — the jopojelly arm's offset anchor
    /// (`:21838-21849`).
    pub player_center: Vec2,
}

impl DeathSnapshot {
    /// Snapshot a dying slot. The box truncates to `int` exactly as the C#
    /// `base.width`/`base.height` (the `int` fields) read. `old_vel` is the
    /// sub-step-start latch (`oldVelocity = velocity`, `Projectile.cs:16776`)
    /// the pool threads from its update loop (`projectile.rs:45304/45319`).
    pub(crate) fn of(p: &Projectile, old_vel: Vec2) -> Self {
        Self {
            kind: p.kind,
            pos: p.pos,
            w: p.w as i32,
            h: p.h as i32,
            vel: p.vel,
            scale: p.scale,
            old_vel,
            ai1: p.ai[1],
            ai0: p.ai[0],
            rot: p.rot,
            direction: p.direction,
            alpha: p.alpha,
            old_pos: p.old_position,
            local_ai1: p.local_ai[1],
            apprentice_t3: false,
            max_updates: (p.extra_updates + 1) as f32,
            ai2: p.ai[2],
            wet: p.wet,
            owner_is_local: false,
            owner: p.owner,
            net_mode: 0,
            damage: p.damage,
            no_drop_item: p.no_drop_item,
            old_pos_ring: p.old_pos,
            trail_len: p.trail_len,
            player_dev_name: None,
            player_active: false,
            player_center: Vec2::ZERO,
        }
    }
}

/// A `Kill()` world-item drop rolled on the death-dust stream (A04-0034):
/// the arm has already spent the C# selection draws (`DropGeodeGems` picks /
/// stacks, the 1078 `Next(16)` + `Next(2,7)` gate, the 723 `ai[2]==1` return,
/// the 12 `damage > 500` star); the caller parks it on the pool's pending-drop
/// lane, whose drain draws the `Item.NewItem` scatter pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DeathLoot {
    pub item: u16,
    pub stack: i32,
    pub x: f32,
    pub y: f32,
}

/// Drain the tick's death snapshots onto the dust pool, in slot order, on the
/// live `UpdateProjectiles` stream (`rng`). Each arm takes its explicit C#
/// draws then its `new_dust` internals + post-spawn writes. `ctx` is the App's
/// per-call `SpawnCtx` (the `Dust.cs:77-101` guards/cull); `world` feeds the
/// type-34 wet probe. Returns the Kill-loot events rolled while draining
/// (A04-0034: 772 gems, 1078 meteorite, 723 mana star, 12 fallen star).
pub(crate) fn drain(
    snapshots: &[DeathSnapshot],
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    disco: [u8; 3],
    mut gore: Option<&mut GorePool>,
) -> Vec<DeathLoot> {
    let mut loot = Vec::new();
    for s in snapshots {
        death_bursts(s, dust, rng, ctx, world, disco, gore.as_deref_mut(), &mut loot);
    }
    loot
}

/// `Projectile.SpawnWebs()` (`Projectile.cs:71677-71716`), called by
/// `Kill_Inner`'s For-the-Worthy WebSpit arm (`:71844-71849`, kind 472)
/// BEFORE its 472 dust burst (`:74815`). Scans the 6-tile box around
/// `Center` (clamped to `1..max-1`), rolls `Main.rand.Next(5)` per inactive
/// cell (inactive cells consume the draw even outside the radius, matching
/// the C# short-circuit order), and places tile 51 (cobweb) when the roll is
/// non-zero and `|dx|²+|dy|² < 36`. A04-0162 / `Projectile.cs:71708-71712`:
/// after `PlaceTile` the cell is re-read, and on the host (`netMode == 2`)
/// each active web parks a `(i, j, 1, 51)` place-edit in `edits` for the
/// pass-tail `drain_tile_edits` → `request_edit` (the 1×1
/// `SendTileSquare(-1, i, j)` `20 SectionRange` relay).
pub(crate) fn spawn_webs(
    world: &mut World,
    p: &Projectile,
    rng: &mut dyn tr_core::loot::DropRng,
    net_mode: u8,
    edits: &mut Vec<(i32, i32, u8, u16)>,
) {
    const NUM: i32 = 6;
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let num2 = (center.x / 16.0) as i32;
    let num3 = (center.y / 16.0) as i32;
    let num4 = (num2 - NUM).max(1);
    let num5 = (num2 + NUM).min(world.width - 1);
    let num6 = (num3 - NUM).max(1);
    let num7 = (num3 + NUM).min(world.height - 1);
    for i in num4..num5 {
        for j in num6..num7 {
            if !world.tile(i, j).is_some_and(|t| t.active()) && rng.next_max(5) != 0 {
                let dx = i - num2;
                let dy = j - num3;
                if dx * dx + dy * dy < NUM * NUM {
                    let _ = tr_core::edit::place_tile(world, i, j, 51);
                    // A04-0162 / `Projectile.cs:71709-71712`: place → re-read
                    // active → host-only `SendTileSquare(-1, i, j)` relay.
                    if net_mode == 2 && world.tile(i, j).is_some_and(|t| t.active()) {
                        edits.push((i, j, 1, 51));
                    }
                }
            }
        }
    }
}

/// `:75256-75270` — the 424-426 death PREFIX: 8× dust-31 alpha 100 scale 1.5
/// (gravity ON) + 32 PAIRS dust-6 alpha 100 (scale 2.5 noGravity vel×3, then
/// scale 1.5 vel×2 noGravity) on the `(int)(128*scale)` recentred box.
/// A05 C0417: C# runs this BEFORE the two 61-63 gores and `Damage()`
/// (`:75271-75284`); the pool drains it inline before `gore_death_arms`.
pub(crate) fn death_424_prefix(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
) {
    let size = (128.0 * s.scale) as i32;
    let center = resize_center(s);
    let pos = center - Vec2::splat((size / 2) as f32);
    for _ in 0..8 {
        dust.new_dust(rng, ctx, world, pos, size, size, 31, 0.0, 0.0, 100, Color::default(), 1.5);
    }
    for _ in 0..32 {
        let idx = dust.new_dust(rng, ctx, world, pos, size, size, 6, 0.0, 0.0, 100, Color::default(), 2.5);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 3.0;
        let idx = dust.new_dust(rng, ctx, world, pos, size, size, 6, 0.0, 0.0, 100, Color::default(), 1.5);
        let d = dust.slot_mut(idx);
        d.velocity *= 2.0;
        d.no_gravity = true;
    }
}

/// `:75285-75294` — the 424-426 death TAIL: 5× `SelectRandom(6,259,158)`
/// dust with velocity (2.5×direction, −2.5), alpha 200, vel×2.4 and the
/// per-dust `NextFloat` scale bump (the type pick draws BEFORE the spawn
/// internals). A05 C0417: C# runs this AFTER the gores and `Damage()`
/// (`:75279-75284`); the pool drains it at the end of the 424-426 gore arm.
pub(crate) fn death_424_tail(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
) {
    let size = (128.0 * s.scale) as i32;
    let center = resize_center(s);
    let pos = center - Vec2::splat((size / 2) as f32);
    for _ in 0..5 {
        let dust_type = rng.next_from_slice(&[6, 259, 158]);
        let idx = dust.new_dust(rng, ctx, world, pos, size, size, dust_type, 2.5 * s.direction as f32, -2.5, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.alpha = 200;
        d.velocity *= 2.4;
        d.scale += rng.next_float();
    }
}

/// `Projectile.Kill()`'s per-kind death-dust bursts for one dying slot. Takes
/// every explicit `Main.rand` draw on `rng` in C# order, then emits the bodies
/// through `dust.new_dust` and applies the arm's post-spawn writes. Kind-gated;
/// a dead slot never returns to active, so this fires at most once per death.
fn death_bursts(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    disco: [u8; 3],
    gore: Option<&mut GorePool>,
    loot: &mut Vec<DeathLoot>,
) {
    match s.kind {
        // `:77814-77821` — the 17: 5 plain dust-0 (no explicit draw).
        17 => plain_burst(s, dust, rng, ctx, world, 5, 0, 0.0, 0.0, 0, Color::default(), 1.0, None, false),
        // `:77822-77831` — the 31/42: 5 dust-32, velocity ×0.6.
        31 | 42 => plain_burst(s, dust, rng, ctx, world, 5, 32, 0.0, 0.0, 0, Color::default(), 1.0, Some(0.6), false),
        // `:77861-77870` — the 39: 5 dust-38, velocity ×0.6.
        39 => plain_burst(s, dust, rng, ctx, world, 5, 38, 0.0, 0.0, 0, Color::default(), 1.0, Some(0.6), false),
        // `:77871-77880` — the 71: 5 dust-53, velocity ×0.6.
        71 => plain_burst(s, dust, rng, ctx, world, 5, 53, 0.0, 0.0, 0, Color::default(), 1.0, Some(0.6), false),
        // `:77881-77890` — the 179: 5 dust-149, velocity ×0.6.
        179 => plain_burst(s, dust, rng, ctx, world, 5, 149, 0.0, 0.0, 0, Color::default(), 1.0, Some(0.6), false),
        // `:78098-78106` — the 183 Beenade: 20× dust-31 at the corpse box,
        // alpha 100, scale 1.5 (`Dust.NewDust`, velocity ×1 no-op). The 4
        // gores (`Next(61,64)` + kicks, `:78107-78126`) belong to
        // `gore_death_arms`'s `bee_gores` and the owner-gated `Next(15,25)`
        // bee swarm (`:78127-78136`) to its spawn lane; this arm owns the
        // 20-dust prefix only (a08-071).
        183 => plain_burst(s, dust, rng, ctx, world, 20, 31, 0.0, 0.0, 100, Color::default(), 1.5, None, false),
        // `:77891-77900` — the 40: 5 dust-36, velocity ×0.6.
        40 => plain_burst(s, dust, rng, ctx, world, 5, 36, 0.0, 0.0, 0, Color::default(), 1.0, Some(0.6), false),
        // `:77851-77860` — the 109: 5 dust-51 scale 0.6, velocity ×0.6.
        109 => plain_burst(s, dust, rng, ctx, world, 5, 51, 0.0, 0.0, 0, Color::default(), 0.6, Some(0.6), false),
        // `:77901-77908` — the 21/471/532/1111: 10 dust-26 scale 0.8.
        21 | 471 | 532 | 1111 => plain_burst(s, dust, rng, ctx, world, 10, 26, 0.0, 0.0, 0, Color::default(), 0.8, None, false),
        // `:77925-77931` — the 24: 10 dust-1, speed = vel×0.1, scale 0.75.
        24 => plain_burst(s, dust, rng, ctx, world, 10, 1, s.vel.x * 0.1, s.vel.y * 0.1, 0, Color::default(), 0.75, None, false),
        // `:77942-77948` — the 38: 10 dust-42, speed = vel×0.1.
        38 => plain_burst(s, dust, rng, ctx, world, 10, 42, s.vel.x * 0.1, s.vel.y * 0.1, 0, Color::default(), 1.0, None, false),
        // `:77203-77218` — the 103 CursedArrow: 20 dust-75 alpha 100; per dust
        // a `Next(2)` gate → scale ×2.5 + noGravity + velocity ×5.
        103 => gated_burst(s, dust, rng, ctx, world, 20, 75, 0.0, 0.0, 100, Color::default(), 1.0, 2, 2.5, 5.0),
        // `:77219-77234` — the 278 IchorArrow: 20 dust-169 alpha 100; per dust
        // a `Next(2)` gate → scale ×1.5 + noGravity + velocity ×5.
        278 => gated_burst(s, dust, rng, ctx, world, 20, 169, 0.0, 0.0, 100, Color::default(), 1.0, 2, 1.5, 5.0),
        // `:77259-77272` — the 5 JestersArrow: 60 dust, type = `Next(3)` switch
        // {0→15, 1→57, _→58}, speed = vel×0.5, alpha 150, scale 1.5.
        5 => {
            for _ in 0..60 {
                let dust_type = match rng.next_max(3) {
                    0 => 15,
                    1 => 57,
                    _ => 58,
                };
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, s.vel.x * 0.5, s.vel.y * 0.5, 150, Color::default(), 1.5);
            }
        }
        // `:76356-76368` — the 93: 10 dust-57 alpha 100, noGravity + fadeIn 1 +
        // velocity ×2 (both axes) then `velocity.Y -= NextFloat()*1.5`.
        93 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 57, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.fade_in = 1.0;
                d.velocity *= 2.0;
                d.velocity.y -= rng.next_float() * 1.5;
            }
        }
        // `:75740-75751` — the 318 RottenEgg: 10 dust-30; per dust a `Next(2)`
        // gate → noGravity.
        318 => no_gravity_gate_burst(s, dust, rng, ctx, world, 10, 30),
        // `:75752-75762` — the 378: 10 dust-30; per dust a `Next(2)` gate →
        // noGravity (the same shape as the 318).
        378 => no_gravity_gate_burst(s, dust, rng, ctx, world, 10, 30),
        // `:75715-75728` — the 346: 20 dust, type = 10 (4 when ai[1]==1),
        // noGravity. No explicit draw.
        346 => {
            let dust_type = if s.ai1 == 1.0 { 4 } else { 10 };
            plain_burst(s, dust, rng, ctx, world, 20, dust_type, 0.0, 0.0, 0, Color::default(), 1.0, None, true);
        }
        // `:75729-75739` — the 335: 20 dust, type = 90 - (int)ai[1], noLight +
        // scale 0.8. No explicit draw.
        335 => {
            let dust_type = 90 - s.ai1 as i32;
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_light = true;
                d.scale = 0.8;
            }
        }
        // `:77141-77148` — the 76/77/78: 5 dust-27 alpha 80 scale 1.5,
        // noGravity. No explicit draw.
        76 | 77 | 78 => plain_burst(s, dust, rng, ctx, world, 5, 27, 0.0, 0.0, 80, Color::default(), 1.5, None, true),
        // `:77149-77156` — the 55/719: 5 dust-18 scale 1.5, noGravity. No
        // explicit draw.
        55 | 719 => plain_burst(s, dust, rng, ctx, world, 5, 18, 0.0, 0.0, 0, Color::default(), 1.5, None, true),
        // `:76293-76303` — the 158: 10 dust-9, noGravity + velocity -= vel×0.5.
        158 => velocity_sub_burst(s, dust, rng, ctx, world, 10, 9, 0.5),
        // `:76304-76314` — the 159: 10 dust-11, noGravity + velocity -= vel×0.5.
        159 => velocity_sub_burst(s, dust, rng, ctx, world, 10, 11, 0.5),
        // `:76315-76325` — the 160: 10 dust-19, noGravity + velocity -= vel×0.5.
        160 => velocity_sub_burst(s, dust, rng, ctx, world, 10, 19, 0.5),
        // `:76326-76336` — the 161: 10 dust-11, noGravity + velocity -= vel×0.5.
        161 => velocity_sub_burst(s, dust, rng, ctx, world, 10, 11, 0.5),
        // `:76274-76281` — the 1124: 5 dust-26 (no post write, no draw).
        1124 => plain_burst(s, dust, rng, ctx, world, 5, 26, 0.0, 0.0, 0, Color::default(), 1.0, None, false),
        // `:77179-77186` — the 2/82: 10 dust-6 alpha 100 (no post write).
        2 | 82 => plain_burst(s, dust, rng, ctx, world, 10, 6, 0.0, 0.0, 100, Color::default(), 1.0, None, false),
        // `:77157-77164` — the 51/267: 5 dust-0 scale 0.7 (no post write).
        51 | 267 => plain_burst(s, dust, rng, ctx, world, 5, 0, 0.0, 0.0, 0, Color::default(), 0.7, None, false),
        // `:77235-77242` — the 3/48/54/599/909: 10 dust-1, speed = vel×0.1,
        // scale 0.75 (no post write).
        3 | 48 | 54 | 599 | 909 => plain_burst(s, dust, rng, ctx, world, 10, 1, s.vel.x * 0.1, s.vel.y * 0.1, 0, Color::default(), 0.75, None, false),
        // `:77243-77250` — the 330: 10 dust-0, speed = vel×0.4, scale 0.75.
        330 => plain_burst(s, dust, rng, ctx, world, 10, 0, s.vel.x * 0.4, s.vel.y * 0.4, 0, Color::default(), 0.75, None, false),
        // `:77251-77258` — the 4 UnholyArrow: 10 dust-14 alpha 150 scale 1.1.
        4 => plain_burst(s, dust, rng, ctx, world, 10, 14, 0.0, 0.0, 150, Color::default(), 1.1, None, false),
        // `:77772-77785` — the 15/321: 20 iterations, each a dust-6 scale 2
        // (noGravity, vel×2) THEN a dust-6 scale 1 (vel×2), speed = −vel×0.2,
        // alpha 100. No explicit draw.
        15 | 321 => reverse_vel_pair(s, dust, rng, ctx, world, 20, 6, 2.0, 1.0),
        // `:77786-77799` — the 253: the same pair shape, dust-135.
        253 => reverse_vel_pair(s, dust, rng, ctx, world, 20, 135, 2.0, 1.0),
        // `:77800-77813` — the 95/96: the pair shape, dust-75, scales 2×scale
        // and 1×scale (the projectile's own scale rides the dust scale).
        95 | 96 => reverse_vel_pair(s, dust, rng, ctx, world, 20, 75, 2.0 * s.scale, 1.0 * s.scale),
        // `:77932-77941` — the 27: 30 iterations, each a dust-172 (noGravity,
        // scale 1) THEN a dust-172 scale 0.5, speed = vel×0.1, alpha 100.
        27 => {
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 172, s.vel.x * 0.1, s.vel.y * 0.1, 100, Color::default(), 1.0);
                dust.slot_mut(idx).no_gravity = true;
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 172, s.vel.x * 0.1, s.vel.y * 0.1, 100, Color::default(), 0.5);
            }
        }
        // `:77949-77958` — the 44/45: 30 iterations, each a dust-27 scale 1.7
        // (noGravity) THEN a dust-27 scale 1, speed = vel (full), alpha 100.
        44 | 45 => {
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 27, s.vel.x, s.vel.y, 100, Color::default(), 1.7);
                dust.slot_mut(idx).no_gravity = true;
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 27, s.vel.x, s.vel.y, 100, Color::default(), 1.0);
            }
        }
        // `:74992-75001` — the 495 ShadowflameArrow: 15 dust-27 at Center 10×10,
        // noGravity + velocity −= oldVel×0.3. No explicit draw.
        495 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..15 {
                let idx = dust.new_dust(rng, ctx, world, center, 10, 10, 27, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity -= s.old_vel * 0.3;
            }
        }
        // `:75002-75015` — the 497: 15 dust-27 at Center 10×10, noGravity +
        // vel×2 −= oldVel×0.3 + scale += Next(150)*0.001.
        497 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..15 {
                let idx = dust.new_dust(rng, ctx, world, center, 10, 10, 27, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.0;
                d.velocity -= s.old_vel * 0.3;
                d.scale += rng.next_max(150) as f32 * 0.001;
            }
        }
        // `:76696-76705` — the 729: 10 dust-279 (NewDustDirect), speed = vel×0.1,
        // alpha 150 scale 1.2, noGravity + velocity.X ×= 2. No explicit draw.
        729 => {
            for _ in 0..10 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 279, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 1.2);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity.x *= 2.0;
            }
        }
        // `:77068-77083` — the 731: 15 dust-226 (NewDustDirect), speed =
        // oldVel×0.5, alpha 50 scale 0.5; per dust a Next(3) gate → noGravity +
        // scale×1.5 + vel×0.5.
        731 => {
            for _ in 0..15 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 226, s.old_vel.x * 0.5, s.old_vel.y * 0.5, 50, Color::default(), 0.5);
                if rng.next_max(3) != 0 {
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale *= 1.5;
                    d.velocity *= 0.5;
                }
            }
        }
        // `:77099-77107` — the 337: 10 dust-197, noGravity. No explicit draw.
        337 => plain_burst(s, dust, rng, ctx, world, 10, 197, 0.0, 0.0, 0, Color::default(), 1.0, None, true),
        // `:74009-74022` — the 581: 30 dust, type = SelectRandom{229,229,161},
        // noGravity + scale 1.25+NextFloat + fadeIn 0.25 + vel×2 + noLight.
        581 => select_random_burst(s, dust, rng, ctx, world, 30, &[229, 229, 161], 1.25, 1.0, 0.25, 2.0, true),
        // `:74023-74036` — the 671: 30 dust, type = SelectRandom{27,27,62},
        // the same writes as the 581.
        671 => select_random_burst(s, dust, rng, ctx, world, 30, &[27, 27, 62], 1.25, 1.0, 0.25, 2.0, true),
        // `:74037-74046` — the 811/814: 30 dust-5, scale 1.25+NextFloat + vel×2
        // (no noGravity/fadeIn/noLight).
        811 | 814 => {
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 5, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = 1.25 + rng.next_float();
                d.velocity *= 2.0;
            }
        }
        // `:74047-74057` — the 819: 20 dust-5, scale 1+NextFloat×0.5 + vel×1.5.
        819 => {
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 5, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = 1.0 + rng.next_float() * 0.5;
                d.velocity *= 1.5;
            }
        }
        // `:74058-74071` — the 675: 40 dust, type = SelectRandom{27,242,73,72,
        // 71,255,255,255}, noGravity + scale 1.25+NextFloat + fadeIn 0.25 +
        // vel×3 + noLight.
        675 => select_random_burst(s, dust, rng, ctx, world, 40, &[27, 242, 73, 72, 71, 255, 255, 255], 1.25, 1.0, 0.25, 3.0, true),
        // `:73997-74008` — the 572: 15 dust-40 alpha 100 speed vel×0.1, vel×3 +
        // noGravity + scale 1.25 + position = (Center+position)/2. No draw.
        572 => {
            let mid = (Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5) + s.pos) / 2.0;
            for _ in 0..15 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 40, s.vel.x * 0.1, s.vel.y * 0.1, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.no_gravity = true;
                d.scale = 1.25;
                d.position = mid;
            }
        }
        // `:73678-73698` — the 658: 10 dust-269 speed vel×0.1 scale 0.5; per
        // dust a Next(3) gate → fadeIn 0.75+Next(-10,11)*0.01 + scale
        // 0.25+Next(-10,11)*0.005; else scale 1+Next(-10,11)*0.01 (the C# 658
        // arm writes NO type — `:73683-73691`). Then noGravity + vel×1.25
        // −= oldVel/10.
        658 => crystal_spark_burst(s, dust, rng, ctx, world, 10, 269, 0.75, 0.25, 0.005, 1.0, 0.01, 1.25, false),
        // `:74655-74677` — the 522: the 658 shape, dust-254; its gate-0 branch
        // writes `type = 255` (`:74665`).
        522 => crystal_spark_burst(s, dust, rng, ctx, world, 10, 254, 0.75, 0.25, 0.005, 1.0, 0.01, 1.25, true),
        // `:74716-74726` — the 520: 10 dust-252 speed vel×0.1 scale 0.75,
        // noGravity + velocity −= oldVel/3. No explicit draw.
        520 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 252, s.vel.x * 0.1, s.vel.y * 0.1, 0, Color::default(), 0.75);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity -= s.old_vel / 3.0;
            }
        }
        // `:75395-75405` — the 384/386: 20 dust-212, speed = direction×2, alpha
        // 100 scale 1.4, color = Lerp(CornflowerBlue, White, 0.3), noGravity.
        384 | 386 => {
            let color = lerp_color(Color::new(100, 149, 237, 255), Color::WHITE, 0.3);
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 212, s.direction as f32 * 2.0, 0.0, 100, Color::default(), 1.4);
                let d = dust.slot_mut(idx);
                d.color = color;
                d.no_gravity = true;
            }
        }
        // `:75406-75424` — the 507/508: 20 dust-81 walking from pos+norm(oldVel)
        // ×16 back by ×8 each; position = (dustPos+Center)/2, velocity +=
        // oldVel×0.4 then ×0.5, noGravity. No explicit draw. The direction is
        // unguarded XNA `Normalize` (`xna_normalize`: zero oldVelocity → NaN,
        // culled on the rectangle cast, like C#).
        507 | 508 => {
            let dir = xna_normalize(s.old_vel);
            let mut walk = s.pos + dir * 16.0;
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, walk, s.w, s.h, 81, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.position = (d.position + center) / 2.0;
                d.velocity += s.old_vel * 0.4;
                d.velocity *= 0.5;
                d.no_gravity = true;
                walk -= dir * 8.0;
            }
        }
        // `:75425-75442` — the 598: the 507 walk shape but the direction is
        // (rotation−π/2).ToRotationVector2(), velocity += dir×2.
        598 => {
            let dir = rotation_vector(s.rot - std::f32::consts::FRAC_PI_2);
            let mut walk = s.pos + dir * 16.0;
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, walk, s.w, s.h, 81, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.position = (d.position + center) / 2.0;
                d.velocity += dir * 2.0;
                d.velocity *= 0.5;
                d.no_gravity = true;
                walk -= dir * 8.0;
            }
        }
        // `:75443-75460` — the 971: 6 dust-4 walking from pos+dir×8 back by ×4,
        // color (10,10,10,150), position = (dustPos+Center)/2, velocity += dir
        // then ×0.5, noGravity. dir = (rotation−π/2).ToRotationVector2().
        971 => {
            let dir = rotation_vector(s.rot - std::f32::consts::FRAC_PI_2);
            let mut walk = s.pos + dir * 8.0;
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..6 {
                let idx = dust.new_dust(rng, ctx, world, walk, s.w, s.h, 4, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.color = Color::new(10, 10, 10, 150);
                d.position = (d.position + center) / 2.0;
                d.velocity += dir;
                d.velocity *= 0.5;
                d.no_gravity = true;
                walk -= dir * 4.0;
            }
        }
        // `:75461-75468` — the 1/81/98/980/1073: 10 dust-7 (no post write).
        1 | 81 | 98 | 980 | 1073 => plain_burst(s, dust, rng, ctx, world, 10, 7, 0.0, 0.0, 0, Color::default(), 1.0, None, false),
        // `:75469-75477` — the 336/345: 6 dust-196, noGravity + scale = proj.scale.
        336 | 345 => {
            for _ in 0..6 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 196, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.scale = s.scale;
            }
        }
        // `:75618-75629` — the 344: 8 dust-197 alpha 50, noGravity + vel×0.75
        // (both axes) −= vel×0.025. No explicit draw.
        344 => {
            for _ in 0..8 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 197, 0.0, 0.0, 50, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.75;
                d.velocity -= s.vel * 0.025;
            }
        }
        // `:75643-75653` — the 349: 3 dust-76, noGravity + noLight + scale 0.7.
        349 => {
            for _ in 0..3 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 76, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.no_light = true;
                d.scale = 0.7;
            }
        }
        // `:75785-75792` — the 184/195: 5 dust-7 (no post write).
        184 | 195 => plain_burst(s, dust, rng, ctx, world, 5, 7, 0.0, 0.0, 0, Color::default(), 1.0, None, false),
        // `:75808-75815` — the 275/276: 5 dust-7 (no post write).
        275 | 276 => plain_burst(s, dust, rng, ctx, world, 5, 7, 0.0, 0.0, 0, Color::default(), 1.0, None, false),
        // `:75872-75883` — the 265: 15 dust-163 alpha 100 scale 1.2, noGravity +
        // vel×1.2 −= oldVel×0.3. No explicit draw.
        265 => old_vel_kick_burst(s, dust, rng, ctx, world, 15, 163, 100, 1.2, 1.2, 0.3),
        // `:75884-75895` — the 355: the 265 shape, dust-205.
        355 => old_vel_kick_burst(s, dust, rng, ctx, world, 15, 205, 100, 1.2, 1.2, 0.3),
        // `:75896-75907` — the 304: 3 dust-182 alpha 100 scale 0.8, the same
        // noGravity/vel×1.2 −= oldVel×0.3 writes.
        304 => old_vel_kick_burst(s, dust, rng, ctx, world, 3, 182, 100, 0.8, 1.2, 0.3),
        // `:75908-75918` — the 263: 15 dust-92, speed = vel, alpha =
        // Next(0,101), scale = 1+Next(40)*0.01, noGravity + vel×2. The alpha +
        // scale draws ride BEFORE the spawn (the C# argument order).
        263 => {
            for _ in 0..15 {
                let alpha = rng.next_range(0, 101);
                let scale = 1.0 + rng.next_max(40) as f32 * 0.01;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 92, s.vel.x, s.vel.y, alpha, Color::default(), scale);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.0;
            }
        }
        // `:75919-75939` — the 261: 15 dust-148 (Direct, vel×2 then Y−=0.4) THEN
        // 3 dust-228 (Direct, vel×2 + noLight + scale×0.8 + Y−=0.3). No draw.
        261 => {
            for _ in 0..15 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 148, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.velocity.y -= 0.4;
            }
            for _ in 0..3 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 228, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_light = true;
                d.scale *= 0.8;
                d.velocity.y -= 0.3;
            }
        }
        // `:75940-75947` — the 928: 25 dust-5, speed = vel, color White, scale
        // 1.3 (no post write). No explicit draw.
        928 => plain_burst(s, dust, rng, ctx, world, 25, 5, s.vel.x, s.vel.y, 0, Color::WHITE, 1.3, None, false),
        // `:76033-76052` — the 227: 15 dust-157, noGravity + velocity +=
        // oldVel×NextFloat + scale 1.5.
        227 => {
            for _ in 0..15 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 157, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity += s.old_vel * rng.next_float();
                d.scale = 1.5;
            }
        }
        // `:76053-76066` — the 120 FrostArrow: 10 dust-67 at pos−vel, speed =
        // vel, alpha 100; the first 5 noGravity; all vel×0.2. No explicit draw.
        120 => {
            let pos = s.pos - s.vel;
            for i in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, 67, s.vel.x, s.vel.y, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                if i < 5 {
                    d.no_gravity = true;
                }
                d.velocity *= 0.2;
            }
        }
        // `:76067-76075` — the 181/189/566 bees: 6 dust-150, speed = vel, alpha
        // 50, noGravity + scale 1. No explicit draw.
        181 | 189 | 566 => {
            for _ in 0..6 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 150, s.vel.x, s.vel.y, 50, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.scale = 1.0;
            }
        }
        // `:76022-76032` — the 206/225: 5 dust-40, gated `type != 206 ||
        // alpha < 255` (the 206 only bursts while still fading in). No draw.
        206 | 225 => {
            if s.kind != 206 || s.alpha < 255 {
                plain_burst(s, dust, rng, ctx, world, 5, 40, 0.0, 0.0, 0, Color::default(), 1.0, None, false);
            }
        }
        // `:74791-74814` — the 444 Xenopopper bubble: Next(5,9) dust-171 at
        // Center 0×0 alpha 100 scale 1.4, vel×0.8 + position Lerp→Center 0.5 +
        // noGravity. (The owner-gated bullet release is i14's, not here.)
        444 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let count = rng.next_range(5, 9);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 171, 0.0, 0.0, 100, Color::default(), 1.4);
                let d = dust.slot_mut(idx);
                d.velocity *= 0.8;
                d.position = lerp_vec(d.position, center, 0.5);
                d.no_gravity = true;
            }
        }
        // `:74866-74878` — the 435: Next(5,10) dust-226 at Center 0×0 alpha 100
        // scale 0.5, vel×1.6 + Y−− + position Lerp→Center 0.5 + noGravity.
        435 => center_lerp_burst(s, dust, rng, ctx, world, 5, 10, 226, 0.5, 1.6, false),
        // `:74905-74917` — the 436: the 435 shape, dust-220.
        436 => center_lerp_burst(s, dust, rng, ctx, world, 5, 10, 220, 0.5, 1.6, false),
        // `:74918-74932` — the 462: the 435 shape, dust-229, position −= One×4
        // before the Lerp.
        462 => center_lerp_burst(s, dust, rng, ctx, world, 5, 10, 229, 0.5, 1.6, true),
        // `:74879-74892` — the 732: Next(5,10) dust-226 at Center, vel×1.6 + Y−−
        // then vel = vel×0.5 + baseVel×(i/count)×0.7, position Lerp→Center 0.5,
        // noGravity.
        732 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let count = rng.next_range(5, 10);
            for i in 0..count {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 226, 0.0, 0.0, 100, Color::default(), 0.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.6;
                d.velocity.y -= 1.0;
                d.velocity = d.velocity * 0.5 + s.vel * (i as f32 / count as f32) * 0.7;
                d.position = lerp_vec(d.position, center, 0.5);
                d.no_gravity = true;
            }
        }
        // `:73866-73880` — the 631: Next(5,10) dust-229 at Center 0×0 alpha 100,
        // vel×1.6 + Y−− + position −= One×4 then Lerp→Center 0.5 + noGravity.
        631 => center_lerp_burst(s, dust, rng, ctx, world, 5, 10, 229, 1.0, 1.6, true),
        // `:74851-74865` — the 684: Next(15,25) dust-60 at Center 0×0 alpha 100
        // color (255,255,255,0) scale 1.3, vel×8×(0.3+0.7×NextFloat) + fadeIn
        // 1.3+NextFloat×0.2 + noLight + noGravity + position += vel×4.
        684 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let count = rng.next_range(15, 25);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 60, 0.0, 0.0, 100, Color::new(255, 255, 255, 0), 1.3);
                let d = dust.slot_mut(idx);
                d.velocity *= 8.0 * (0.3 + 0.7 * rng.next_float());
                d.fade_in = 1.3 + rng.next_float() * 0.2;
                d.no_light = true;
                d.no_gravity = true;
                d.position += d.velocity * 4.0;
            }
        }
        // `:73857-73865` — the 625-628: 6 dust-135 alpha 100 scale 2, noGravity
        // + noLight. No explicit draw.
        625..=628 => {
            for _ in 0..6 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 135, 0.0, 0.0, 100, Color::default(), 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.no_light = true;
            }
        }
        // `:74815-74850` — the 472: 20 dust-30, noGravity + vel×0.45 + vel +=
        // baseVel×0.9. No explicit draw.
        472 => {
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 30, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.45;
                d.velocity += s.vel * 0.9;
            }
        }
        // `:74959-74969` — the 440: Next(3,7) dust-135 at Center−vel/2 0×0 alpha
        // 100 scale 2.1, vel×2 + noGravity.
        440 => {
            let pos = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5) - s.vel / 2.0;
            let count = rng.next_range(3, 7);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, pos, 0, 0, 135, 0.0, 0.0, 100, Color::default(), 2.1);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
        }
        // `:74970-74980` — the 606: Next(3,7) dust-182 at Center−vel/2 0×0 alpha
        // 100 scale 1.6, vel×1.5 + noGravity.
        606 => {
            let pos = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5) - s.vel / 2.0;
            let count = rng.next_range(3, 7);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, pos, 0, 0, 182, 0.0, 0.0, 100, Color::default(), 1.6);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.5;
                d.no_gravity = true;
            }
        }
        // `:76862-76881` — the 177: 20 dust-137, alpha Next(0,101) + scale
        // 1+Next(-20,40)*0.01 BEFORE the spawn, vel −= oldVel×0.2, then Next(3)
        // gate → scale×0.8/vel×0.5 else noGravity.
        177 => {
            for _ in 0..20 {
                let alpha = rng.next_range(0, 101);
                let scale = 1.0 + rng.next_range(-20, 40) as f32 * 0.01;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 137, 0.0, 0.0, alpha, Color::default(), scale);
                let d = dust.slot_mut(idx);
                d.velocity -= s.old_vel * 0.2;
                if rng.next_max(3) == 0 {
                    d.scale *= 0.8;
                    d.velocity *= 0.5;
                } else {
                    d.no_gravity = true;
                }
            }
        }
        // `:76882-76907` — the 119/118/128/359: dust-92, count 20 for 119/359
        // else 10; per dust Next(3) gate ≠0 → vel×2/noGravity/scale×1.75 else
        // scale×0.5.
        119 | 118 | 128 | 359 => {
            let count = if s.kind == 119 || s.kind == 359 { 20 } else { 10 };
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 92, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                if rng.next_max(3) != 0 {
                    d.velocity *= 2.0;
                    d.no_gravity = true;
                    d.scale *= 1.75;
                } else {
                    d.scale *= 0.5;
                }
            }
        }
        // `:76908-76924` — the 309: 10 dust-185; per dust Next(2) gate → vel×2/
        // noGravity/scale×1.75.
        309 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 185, 0.0, 0.0, 0, Color::default(), 1.0);
                if rng.next_max(2) == 0 {
                    let d = dust.slot_mut(idx);
                    d.velocity *= 2.0;
                    d.no_gravity = true;
                    d.scale *= 1.75;
                }
            }
        }
        // `:76925-76938` — the 308: 80 dust-185 at pos+(0,16) box h−16, vel×2 +
        // noGravity + scale×1.15. No explicit draw.
        308 => {
            let pos = Vec2::new(s.pos.x, s.pos.y + 16.0);
            for _ in 0..80 {
                let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h - 16, 185, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
                d.scale *= 1.15;
            }
        }
        // `:76831-76840` — the 967: 20 dust-219 speed vel, scale 0.5+Next(-20,40)
        // *0.01 BEFORE spawn, noGravity + velocity = NextVector2Circular(6,6).
        967 => {
            for _ in 0..20 {
                let scale = 0.5 + rng.next_range(-20, 40) as f32 * 0.01;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 219, s.vel.x, s.vel.y, 0, Color::default(), scale);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity = next_vector2_circular(rng, 6.0, 6.0);
            }
        }
        // `:76841-76852` — the 1026: 20 dust-2 speed vel, scale 1.2+Next(-20,40)
        // *0.01 BEFORE spawn, alpha 50 + fadeIn 0.5 + noGravity + velocity =
        // NextVector2Circular(5,5).
        1026 => {
            for _ in 0..20 {
                let scale = 1.2 + rng.next_range(-20, 40) as f32 * 0.01;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 2, s.vel.x, s.vel.y, 0, Color::default(), scale);
                let d = dust.slot_mut(idx);
                d.alpha = 50;
                d.fade_in = 0.5;
                d.no_gravity = true;
                d.velocity = next_vector2_circular(rng, 5.0, 5.0);
            }
        }
        // `:75978-75991` — the 239: gated vel.Y>0, 1 dust-154 at pos+(0,h−2) 2×2,
        // position.X−=2 + alpha 38 + vel×0.1 += −oldVel×0.25 + scale 0.95.
        239 => bottom_dust(s, dust, rng, ctx, world, 154, false),
        // `:75992-76006` — the 245: the 239 shape, dust-114, noGravity.
        245 => bottom_dust(s, dust, rng, ctx, world, 114, true),
        // `:76007-76021` — the 264: the 239 shape, dust-54, noGravity.
        264 => bottom_dust(s, dust, rng, ctx, world, 54, true),
        // `:78036-78071` — the 306: 20 dust-184 (scale×1.1 + noGravity) THEN 30
        // dust-184 (vel×2.5 + scale×0.8 + noGravity). No explicit draw. (The
        // owner-gated 307 spawn is the projectile lane's, not here.)
        306 => {
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 184, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale *= 1.1;
                d.no_gravity = true;
            }
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 184, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.5;
                d.scale *= 0.8;
                d.no_gravity = true;
            }
        }
        // `:78789-78804` — the 115: for i in 4..31, dust-27 pair at pos−oldVel×
        // (30/i) box 8×8 speed oldVel alpha 100, scale 1.4 (noGravity, vel×0.5)
        // + scale 0.9 (vel×0.5). No explicit draw.
        115 => trail_pair(s, dust, rng, ctx, world, 4, 31, 27, 100, 1.4, 0.9, true, false, 0.5, 0.5),
        // `:78805-78823` — the 114: the 115 pair shape, gated per-i
        // Next(128) >= alpha.
        114 => {
            for i in 4..31 {
                if rng.next_max(128) >= s.alpha {
                    let off = s.old_vel * (30.0 / i as f32);
                    let pos = s.pos - off;
                    let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, 27, s.old_vel.x, s.old_vel.y, 100, Color::default(), 1.4);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.velocity *= 0.5;
                    let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, 27, s.old_vel.x, s.old_vel.y, 100, Color::default(), 0.9);
                    dust.slot_mut(idx).velocity *= 0.5;
                }
            }
        }
        // `:78824-78836` — the 116: dust-64 pair at pos−oldVel×(30/i), scale 1.8
        // (noGravity) + scale 1.4 (noGravity). No explicit draw.
        116 => trail_pair(s, dust, rng, ctx, world, 4, 31, 64, 100, 1.8, 1.4, true, true, 1.0, 1.0),
        // `:78837-78855` — the 173: for i in 4..24, dust type Next(3){15,57,58}
        // at pos−oldVel×(30/i) box 8×8 speed oldVel×0.2 alpha 100 scale 1.8,
        // vel×1.5 + noGravity.
        173 => {
            for i in 4..24 {
                let dust_type = match rng.next_max(3) {
                    0 => 15,
                    1 => 57,
                    _ => 58,
                };
                let off = s.old_vel * (30.0 / i as f32);
                let pos = s.pos - off;
                let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, dust_type, s.old_vel.x * 0.2, s.old_vel.y * 0.2, 100, Color::default(), 1.8);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.5;
                d.no_gravity = true;
            }
        }
        // `:78856-78871` — the 132: dust-107 pair at oldPos−oldVel×(30/i), scale
        // 1.8 (noGravity, vel×0.5) + scale 1.4 (vel×0.05). No explicit draw.
        132 => trail_pair_oldpos(s, dust, rng, ctx, world, 4, 31, 107, 100, 1.8, 1.4, true, false, 0.5, 0.05),
        // `:78872-78888` — the 156: dust-73 pair at oldPos−oldVel×(30/i) alpha
        // 255, scale 1.8 (noGravity, vel×0.5) + scale 1.4 (vel×0.05, noGravity).
        156 => trail_pair_oldpos(s, dust, rng, ctx, world, 4, 31, 73, 255, 1.8, 1.4, true, true, 0.5, 0.05),
        // `:78889-78899` — the 157: for i in 4..31, dust-107 at pos box w×h speed
        // oldVel alpha 100 scale 1.8, noGravity + vel×0.5. No explicit draw.
        157 => {
            for _ in 4..31 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 107, s.old_vel.x, s.old_vel.y, 100, Color::default(), 1.8);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.5;
            }
        }
        // `:75630-75642` — the 343: for i in 4..31, dust-197 at oldPos−oldVel×
        // (30/i) box 8×8 speed oldVel alpha 100 scale 1.2, noGravity + vel×0.5.
        343 => {
            for i in 4..31 {
                let off = s.old_vel * (30.0 / i as f32);
                let pos = s.old_pos - off;
                let idx = dust.new_dust(rng, ctx, world, pos, 8, 8, 197, s.old_vel.x, s.old_vel.y, 100, Color::default(), 1.2);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.5;
            }
        }
        // `:75166-75173` — the 408: 15 dust-5 at Center−One×10 box 50×50 speed
        // (0,−2), vel /= 2. No explicit draw. (The 584/585/586 gores are the
        // gore lane's, not here.)
        408 => {
            let pos = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5) - Vec2::ONE * 10.0;
            for _ in 0..15 {
                let idx = dust.new_dust(rng, ctx, world, pos, 50, 50, 5, 0.0, -2.0, 0, Color::default(), 1.0);
                dust.slot_mut(idx).velocity /= 2.0;
            }
        }
        // `:75186-75199` — the 385: 36 dust-172 ring at Center + rotated
        // (norm(vel)×(w/2,h)×0.75), speed = offset×2 alpha 100 scale 1.4,
        // noGravity + noLight + velocity = offset. No explicit draw. (The
        // owner-gated 384/386 cloud spawn is the sharknado lane's, not here.)
        385 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let num437 = 36;
            let base_vec = xna_normalize(s.vel) * Vec2::new(s.w as f32 / 2.0, s.h as f32) * 0.75;
            for i in 0..num437 {
                let angle = (i - (num437 / 2 - 1)) as f32 * (std::f32::consts::PI * 2.0) / num437 as f32;
                let v49 = rotated_by(base_vec, angle) + center;
                let v50 = v49 - center;
                let idx = dust.new_dust(rng, ctx, world, v49 + v50, 0, 0, 172, v50.x * 2.0, v50.y * 2.0, 100, Color::default(), 1.4);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.no_light = true;
                d.velocity = v50;
            }
        }
        // `:78145-78181` — the 167 Red Rocket: 400× dust-130 6×6 alpha 100,
        // the ring kick at speed 4/8/12/16 by the <100/<200/<300 bands,
        // damp 0.5, scale 1.3 + noGravity. No explicit draw.
        167 => {
            for i in 0..400 {
                let speed = if i < 100 { 4.0 } else if i < 200 { 8.0 } else if i < 300 { 12.0 } else { 16.0 };
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, 130, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                ring_kick(d, speed, 0.5, 1.0, 1.0);
                d.scale = 1.3;
                d.no_gravity = true;
            }
        }
        // `:78182-78225` — the 168 Green Rocket: 400× dust-131, speed
        // 2×(i/100) then 10 (>100) then 13 (>250); the >200 band kicks
        // (×1.25, ×0.75); only i>100 gets scale 1.3 + noGravity. No draw.
        168 => {
            for i in 0..400 {
                let mut speed = 2.0 * (i as f32 / 100.0);
                if i > 100 {
                    speed = 10.0;
                }
                if i > 250 {
                    speed = 13.0;
                }
                let (xm, ym) = if i <= 200 { (1.0, 1.0) } else { (1.25, 0.75) };
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, 131, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                ring_kick(d, speed, 0.5, xm, ym);
                if i > 100 {
                    d.scale = 1.3;
                    d.no_gravity = true;
                }
            }
        }
        // `:78226-78293` — the 169 Blue Rocket star: one NextDouble heading +
        // Next(5,9) spokes + Next(12,17) speed + Next(3,7) inner speed, then
        // TWO spoke passes (2 sides × 20 lerp steps each, the second pass at
        // half speed), each step a dust-133 scale 1.3 vel×0.1 noGravity +
        // Lerp(spoke,side,t)×Lerp(speed,inner,t); then 100× dust-132 ring
        // kicks at the outer speed. (The i16 draw census is deduped onto
        // this arm — the pool hook no longer rolls the four draws.)
        169 => {
            let tau = std::f32::consts::PI * 2.0;
            let mut heading = rotation_vector(rng.next_double() as f32 * tau);
            let spokes = rng.next_range(5, 9) as f32;
            let speed = rng.next_range(12, 17) as f32;
            let inner = rng.next_range(3, 7) as f32;
            for pass in 0..2 {
                let half = if pass == 0 { 1.0 } else { 0.5 };
                for _ in 0..spokes as i32 {
                    for side in 0..2 {
                        let sign = if side == 0 { 1.0 } else { -1.0 };
                        let edge = rotated_by(heading, sign * tau / (spokes * 2.0));
                        for step in 0..20 {
                            let t = step as f32 / 20.0;
                            let dir = lerp_vec(heading, edge, t);
                            let mag = lerp_f32(speed, inner, t) * half;
                            let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, 133, 0.0, 0.0, 100, Color::default(), 1.3);
                            let d = dust.slot_mut(idx);
                            d.velocity *= 0.1;
                            d.no_gravity = true;
                            d.velocity += dir * mag;
                        }
                    }
                    heading = rotated_by(heading, tau / spokes);
                }
            }
            for _ in 0..100 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, 132, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                ring_kick(d, speed, 0.5, 1.0, 1.0);
                d.scale = 1.3;
                d.no_gravity = true;
            }
        }
        // `:78294-78363` — the 170 Yellow Rocket: 400× dust, type/speed by
        // the >100/>200/>300 bands (133/16, 134/11, 133/8, 134/5), the kick
        // axis-squash alternates ×0.7 per band, damp 0.5; per dust a Next(3)
        // gate ≠0 → scale 1.3 + noGravity. (The i16 400-gate census is
        // deduped onto this arm.)
        170 => {
            for i in 0..400 {
                let (dust_type, speed, xm, ym) = if i > 300 {
                    (134, 5.0, 0.7, 1.0)
                } else if i > 200 {
                    (133, 8.0, 1.0, 0.7)
                } else if i > 100 {
                    (134, 11.0, 0.7, 1.0)
                } else {
                    (133, 16.0, 1.0, 0.7)
                };
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, dust_type, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                ring_kick(d, speed, 0.5, xm, ym);
                if rng.next_max(3) != 0 {
                    d.scale = 1.3;
                    d.no_gravity = true;
                }
            }
        }
        // `:78364-78413` — the 415 Red Firework: NextDouble heading +
        // Next(5,9) spokes + Next(10,15)×0.66 outer + Next(4,7)/2 inner; the
        // heading rotates EVERY 30th particle (i%30==0, INCLUDING i=0), each
        // a dust-130 vel×0.1 + heading×Lerp(inner,outer,(i%30)/30) scale 1.3
        // noGravity; then 100 ring kicks (i<30 at (inner+outer)/2).
        415 => {
            let tau = std::f32::consts::PI * 2.0;
            let mut heading = rotation_vector(rng.next_double() as f32 * tau);
            let spokes = rng.next_range(5, 9) as f32;
            let outer = rng.next_range(10, 15) as f32 * 0.66;
            let inner = rng.next_range(4, 7) as f32 / 2.0;
            let count = (30.0 * spokes) as i32;
            for i in 0..count {
                if i % 30 == 0 {
                    heading = rotated_by(heading, tau / spokes);
                }
                let mag = lerp_f32(inner, outer, (i % 30) as f32 / 30.0);
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, 130, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 0.1;
                d.velocity += heading * mag;
                d.scale = 1.3;
                d.no_gravity = true;
            }
            for i in 0..100 {
                let speed = if i < 30 { (inner + outer) / 2.0 } else { outer };
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, 130, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                ring_kick(d, speed, 0.5, 1.0, 1.0);
                d.scale = 1.3;
                d.no_gravity = true;
            }
        }
        // `:78414-78448` — the 416 Green Firework spiral: NextDouble heading
        // + Next(3,6)×2 spokes + Next(2) sign; every 20th particle rotates
        // the BASE by sign×(τ/spokes) and flips the scale flag, the rest
        // rotate the WORKING vector by (τ/(20×spokes))×sign×3; each a
        // dust-131 scale 1.4 vel×0.1 + dir×Lerp(1,8,(i%20)/20), flag →
        // scale 0.9, noGravity.
        416 => {
            let tau = std::f32::consts::PI * 2.0;
            let mut work = rotation_vector(rng.next_double() as f32 * tau);
            let mut base = work;
            let spokes = (rng.next_range(3, 6) * 2) as f32;
            let sign = if rng.next_max(2) == 0 { 1.0 } else { -1.0 };
            let mut flag = true;
            let count = (20.0 * spokes) as i32;
            for i in 0..count {
                if i % 20 == 0 {
                    base = rotated_by(base, sign * (tau / spokes));
                    work = base;
                    flag = !flag;
                } else {
                    work = rotated_by(work, tau / (20.0 * spokes) * sign * 3.0);
                }
                let mag = lerp_f32(1.0, 8.0, (i % 20) as f32 / 20.0);
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, 131, 0.0, 0.0, 100, Color::default(), 1.4);
                let d = dust.slot_mut(idx);
                d.velocity *= 0.1;
                d.velocity += work * mag;
                if flag {
                    d.scale = 0.9;
                }
                d.no_gravity = true;
            }
        }
        // `:78449-78504` — the 417 Blue Firework: TWO NextDouble angles +
        // TWO NextDouble radii (4+NextDouble×3 each); 150× dust, type/speed
        // by the >50/>100 bands (132/max, 133/r2, 132/r1); the dust's own
        // velocity Normalize()×speed, >100 squashes X×0.5 + rotates by
        // angle1, >50 squashes Y×0.5 + rotates by angle2; vel×0.2 + kick,
        // scale 1.3 + noGravity (the i<=200 gate always passes).
        417 => {
            let tau = std::f32::consts::PI * 2.0;
            let angle1 = rng.next_double() as f32 * tau;
            let angle2 = rng.next_double() as f32 * tau;
            let r1 = 4.0 + rng.next_double() as f32 * 3.0;
            let r2 = 4.0 + rng.next_double() as f32 * 3.0;
            let rmax = r1.max(r2);
            for i in 0..150 {
                let (dust_type, speed) = if i > 100 {
                    (132, r1)
                } else if i > 50 {
                    (133, r2)
                } else {
                    (132, rmax)
                };
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, dust_type, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                let mut kick = xna_normalize(d.velocity) * speed;
                if i > 100 {
                    kick.x *= 0.5;
                    kick = rotated_by(kick, angle1);
                } else if i > 50 {
                    kick.y *= 0.5;
                    kick = rotated_by(kick, angle2);
                }
                d.velocity *= 0.2;
                d.velocity += kick;
                d.scale = 1.3;
                d.no_gravity = true;
            }
        }
        // `:78505-78570` — the 418 Yellow Firework: NextDouble heading +
        // Next(5,12) spokes + Next(9,14)×0.66 outer + Next(2,4)×0.66 inner;
        // 2 sides × 15 SmoothStep steps per spoke (dust-134 scale 1.3,
        // vel×0.1 noGravity + SmoothStep(spoke,side,t)×SmoothStep(outer,
        // inner,t)); then 120 ring kicks damp 0.2 (i<80: dust-133 at
        // inner−0.5, else dust-131 at outer).
        418 => {
            let tau = std::f32::consts::PI * 2.0;
            let mut heading = rotation_vector(rng.next_double() as f32 * tau);
            let spokes = rng.next_range(5, 12) as f32;
            let outer = rng.next_range(9, 14) as f32 * 0.66;
            let inner = rng.next_range(2, 4) as f32 * 0.66;
            for _ in 0..spokes as i32 {
                for side in 0..2 {
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    let edge = rotated_by(heading, sign * tau / (spokes * 2.0));
                    for step in 0..15 {
                        let t = step as f32 / 15.0;
                        let dir = smooth_step_vec(heading, edge, t);
                        let mag = smooth_step_f32(outer, inner, t);
                        let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, 134, 0.0, 0.0, 100, Color::default(), 1.3);
                        let d = dust.slot_mut(idx);
                        d.velocity *= 0.1;
                        d.no_gravity = true;
                        d.velocity += dir * mag;
                    }
                }
                heading = rotated_by(heading, tau / spokes);
            }
            for i in 0..120 {
                let (dust_type, speed) = if i < 80 { (133, inner - 0.5) } else { (131, outer) };
                let idx = dust.new_dust(rng, ctx, world, s.pos, 6, 6, dust_type, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                ring_kick(d, speed, 0.2, 1.0, 1.0);
                d.scale = 1.3;
                d.no_gravity = true;
            }
        }
        // `:76345-76355` — the 1024 Sparkle ring: 12× dust-306 (Direct),
        // scale 0.8+NextFloat×1.7 BEFORE the spawn, colour Transparent;
        // velocity = SafeNormalize(vel,Zero).RotatedBy(τ×i/12)×8×(0.1+
        // NextFloat×1.2) AFTER, colour Lerp(White,(140,234,180),i/10),
        // noGravity. Two explicit floats per dust (scale then speed).
        1024 => {
            let tau = std::f32::consts::PI * 2.0;
            let dir = safe_normalize(s.vel);
            for i in 0..12 {
                let scale = 0.8 + rng.next_float() * 1.7;
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 306, 0.0, 0.0, 0, Color::TRANSPARENT, scale);
                let d = dust.slot_mut(idx);
                let angle = tau * i as f32 / 12.0;
                d.velocity = rotated_by(dir, angle) * 8.0 * (0.1 + rng.next_float() * 1.2);
                d.color = lerp_color(Color::WHITE, Color::new(140, 234, 180, 255), i as f32 / 10.0);
                d.no_gravity = true;
            }
        }
        // `:72716-72748` — the 873 Prismatic Bolt ring: 20× dust-267
        // NewDustPerfect at Center, fadeIn 1/noGravity/alpha 100, colour
        // Lerp(AI_171_GetColor, White, NextFloat×0.4); the spoke heading
        // starts at vel.ToRotation() and climbs τ/20 per dust; i%4==0 →
        // vel = heading×3.2 scale 2.3, i%2==0 → ×1.8/1.9, else ×1/1.6;
        // vel += baseVel×NextFloat×0.5. Two explicit floats per dust.
        // AI_171_GetColor (`Projectile.cs:46375-46383`): the enrage gate reads
        // ShouldEmpressBeEnraged (`NPC.cs:46486-46512`) — non-remix =
        // Main.dayTime; the remix arm is the sticky empressRageMode latch
        // (set while a live 636 sits above worldSurface*16), which the port's
        // ai_120 adapter maintains on `world.empress_rage_mode` from the same
        // gate. Enraged: Lerp(White, OurFavoriteColor, GetLerpValue(0,60,
        // (int)time)) × Opacity; else hslToRgb((ai[1]+0.5)%1, 1, 0.5) × Opacity.
        873 => {
            let tau = std::f32::consts::PI * 2.0;
            let opacity = 1.0 - s.alpha as f32 / 255.0;
            let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
            let enraged = if remix { world.empress_rage_mode } else { world.day_time };
            let base_color = if enraged {
                let t = crate::projectile::get_lerp_value(0.0, 60.0, world.time as i32 as f32);
                let c = lerp_color(Color::WHITE, Color::new(255, 231, 69, 255), t);
                let m = crate::ui::color::mul([c.r, c.g, c.b, c.a], opacity);
                Color::new(m[0], m[1], m[2], m[3])
            } else {
                let h = (s.ai1 + 0.5) % 1.0;
                let c = crate::ui::color::hsl_to_rgb(h as f64, 1.0, 0.5, 255);
                let m = crate::ui::color::mul(c, opacity);
                Color::new(m[0], m[1], m[2], m[3])
            };
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let mut heading = to_rotation(s.vel);
            for i in 0..20 {
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 267, None, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.fade_in = 1.0;
                d.no_gravity = true;
                d.alpha = 100;
                d.color = lerp_color(base_color, Color::WHITE, rng.next_float() * 0.4);
                if i % 4 == 0 {
                    d.velocity = rotation_vector(heading) * 3.2;
                    d.scale = 2.3;
                } else if i % 2 == 0 {
                    d.velocity = rotation_vector(heading) * 1.8;
                    d.scale = 1.9;
                } else {
                    d.velocity = rotation_vector(heading);
                    d.scale = 1.6;
                }
                heading += tau / 20.0;
                d.velocity += s.vel * rng.next_float() * 0.5;
            }
        }
        // `:73815-73856` — the 659 Spirit Flame ring (gated ai[0] >= 0):
        // resize to 80×80 centred (the dust reads the resized box), 30×
        // dust-27 scale 2+NextFloat×0.5 noGravity; the first 15 are the
        // RING (fadeIn 1.5+NextFloat×0.5, position=Center, vel =
        // UnitY.RotatedBy((i+1)/15×τ)×(5+NextFloat×1.5)); the last 15
        // scatter (position = Center + UnitY.RotatedByRandom(π)×NextFloat×
        // w/3, fadeIn 0.5+NextFloat×0.5, vel×2); then 10× dust-31 scale 1.5
        // (position = Center + UnitX.RotatedByRandom(π).RotatedBy(vel rot)×
        // w/3, fadeIn 0.5+NextFloat×0.5, noGravity, vel×1.5). The resize +
        // Damage stay unported state (the pool's PVE walk already ran).
        659 => {
            if s.ai0 >= 0.0 {
                let tau = std::f32::consts::PI * 2.0;
                let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
                let pos = center - Vec2::splat(40.0);
                let w = 80;
                for i in 0..30 {
                    let scale = 2.0 + rng.next_float() * 0.5;
                    let idx = dust.new_dust(rng, ctx, world, pos, w, w, 27, 0.0, 0.0, 0, Color::default(), scale);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    if i < 15 {
                        let angle = (i + 1) as f32 / 15.0 * tau;
                        d.fade_in = 1.5 + rng.next_float() * 0.5;
                        d.position = center;
                        d.velocity = rotated_by(Vec2::Y, angle) * (5.0 + rng.next_float() * 1.5);
                    } else {
                        let scatter = rotated_by_random(rng, Vec2::Y, std::f32::consts::PI);
                        d.position = center + scatter * rng.next_float() * w as f32 / 3.0;
                        d.fade_in = 0.5 + rng.next_float() * 0.5;
                        d.velocity *= 2.0;
                    }
                }
                for _ in 0..10 {
                    let idx = dust.new_dust(rng, ctx, world, pos, w, w, 31, 0.0, 0.0, 0, Color::default(), 1.5);
                    let d = dust.slot_mut(idx);
                    let scatter = rotated_by_random(rng, Vec2::X, std::f32::consts::PI);
                    d.position = center + rotated_by(scatter, to_rotation(s.vel)) * w as f32 / 3.0;
                    d.fade_in = 0.5 + rng.next_float() * 0.5;
                    d.no_gravity = true;
                    d.velocity *= 1.5;
                }
            }
        }
        // `:72751-72780` — the 1012 First Fractal: 40×, each a UnitY.
        // RotatedBy(i×τ)×(2+NextFloat×0.5) + vel×NextFloat spoke; a Next(3)
        // gate: 0 → dust-284 (Direct) colour Next(3){(226,116,56),(243,175,
        // 93),(254,210,146)}, position pos+NextVector2Circular(18,18)×scale,
        // 2×2, speed spoke, scale NextFloat+1, position −= vel, fadeIn 1;
        // else spoke×0.3 → dust-138 (Direct) scale NextFloat×0.3+0.6,
        // position −= vel.
        1012 => {
            let tau = std::f32::consts::PI * 2.0;
            for i in 0..40 {
                let mut spoke = rotated_by(Vec2::Y, i as f32 * tau) * (2.0 + rng.next_float() * 0.5);
                spoke += s.vel * rng.next_float();
                if rng.next_max(3) == 0 {
                    let color = match rng.next_max(3) {
                        0 => Color::new(226, 116, 56, 255),
                        1 => Color::new(243, 175, 93, 255),
                        _ => Color::new(254, 210, 146, 255),
                    };
                    let pos = s.pos + next_vector2_circular(rng, 18.0, 18.0) * s.scale;
                    let scale = rng.next_float() + 1.0;
                    let idx = dust.new_dust_direct(rng, ctx, world, pos, 2, 2, 284, spoke.x, spoke.y, 0, color, scale);
                    let d = dust.slot_mut(idx);
                    d.position -= s.vel;
                    d.fade_in = 1.0;
                } else {
                    spoke *= 0.3;
                    let pos = s.pos + next_vector2_circular(rng, 18.0, 18.0) * s.scale;
                    let scale = rng.next_float() * 0.3 + 0.6;
                    let idx = dust.new_dust_direct(rng, ctx, world, pos, 2, 2, 138, spoke.x, spoke.y, 0, Color::default(), scale);
                    dust.slot_mut(idx).position -= s.vel;
                }
            }
        }
        // `:72781-72789` — the 920 Queen Slime gel: 6× dust-4, position
        // pos + Size×NextVector2Square(0,1) box 4×4, vel = UnitY.RotatedBy
        // (i×τ + NextFloat×τ×0.5)×(2+NextFloat×0.5), alpha 80 colour
        // (78,136,255,150) scale 1.5, noGravity.
        920 => {
            let tau = std::f32::consts::PI * 2.0;
            let size = Vec2::new(s.w as f32, s.h as f32);
            for i in 0..6 {
                // `:72785-72786` — angle, speed, THEN the square jitter.
                let angle = i as f32 * tau + rng.next_float() * tau * 0.5;
                let speed = 2.0 + rng.next_float() * 0.5;
                let jitter = next_vector2_square(rng, 0.0, 1.0);
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let pos = s.pos + size * jitter;
                let idx = dust.new_dust(rng, ctx, world, pos, 4, 4, 4, vel.x, vel.y, 80, Color::new(78, 136, 255, 150), 1.5);
                dust.slot_mut(idx).no_gravity = true;
            }
        }
        // `:72790-72798` — the 921: 12× dust-243 box 6×6, the 920 shape at
        // speed 3+NextFloat×0.5, alpha 80 default colour scale 1.5.
        921 => {
            let tau = std::f32::consts::PI * 2.0;
            let size = Vec2::new(s.w as f32, s.h as f32);
            for i in 0..12 {
                // `:72794-72795` — angle, speed, THEN the square jitter.
                let angle = i as f32 * tau + rng.next_float() * tau * 0.5;
                let speed = 3.0 + rng.next_float() * 0.5;
                let jitter = next_vector2_square(rng, 0.0, 1.0);
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let pos = s.pos + size * jitter;
                let idx = dust.new_dust(rng, ctx, world, pos, 6, 6, 243, vel.x, vel.y, 80, Color::default(), 1.5);
                dust.slot_mut(idx).no_gravity = true;
            }
        }
        // `:72799-72807` — the 926: 22× dust-31 at pos−(8,8) box (w+16)×
        // (h+16), the 921 spoke shape, alpha 40 QueenSlime_GetDustColor
        // (TWO NextFloat) scale 1.5, noGravity.
        926 => {
            let tau = std::f32::consts::PI * 2.0;
            let pos = s.pos - Vec2::splat(8.0);
            for i in 0..22 {
                let angle = i as f32 * tau + rng.next_float() * tau * 0.5;
                let speed = 3.0 + rng.next_float() * 0.5;
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let color = queen_slime_dust_color(rng);
                let idx = dust.new_dust(rng, ctx, world, pos, s.w + 16, s.h + 16, 31, vel.x, vel.y, 40, color, 1.5);
                dust.slot_mut(idx).no_gravity = true;
            }
        }
        // `:72808-72816` — the 937: 12× dust-31, the 926 shape.
        937 => {
            let tau = std::f32::consts::PI * 2.0;
            let pos = s.pos - Vec2::splat(8.0);
            for i in 0..12 {
                let angle = i as f32 * tau + rng.next_float() * tau * 0.5;
                let speed = 3.0 + rng.next_float() * 0.5;
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let color = queen_slime_dust_color(rng);
                let idx = dust.new_dust(rng, ctx, world, pos, s.w + 16, s.h + 16, 31, vel.x, vel.y, 40, color, 1.5);
                dust.slot_mut(idx).no_gravity = true;
            }
        }
        // `:72817-72827` — the 818 Stellar Tune: TWO f32-step rings
        // (num += 0.34, 3 iterations each), dust-278 NewDustPerfect at
        // pos + Size×NextVector2Square(0,1), vel = UnitY.RotatedBy(num×τ +
        // NextFloat×τ×0.5)×(2+NextFloat×0.5) [ring 1] / (1+NextFloat×0.5)
        // [ring 2], alpha 150, colour Lerp(White, Gold, NextFloat) scale 0.4
        // [ring 1] / Lerp(White, OurFavoriteColor, NextFloat) scale 0.7
        // [ring 2], noGravity.
        818 => {
            let tau = std::f32::consts::PI * 2.0;
            let size = Vec2::new(s.w as f32, s.h as f32);
            let mut num = 0.0f32;
            while num < 1.0 {
                let jitter = next_vector2_square(rng, 0.0, 1.0);
                let angle = num * tau + rng.next_float() * tau * 0.5;
                let speed = 2.0 + rng.next_float() * 0.5;
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let color = lerp_color(Color::WHITE, Color::new(255, 215, 0, 255), rng.next_float());
                let pos = s.pos + size * jitter;
                let idx = dust.new_dust_perfect(rng, ctx, world, pos, 278, Some(vel), 150, color, 0.4);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.34;
            }
            let mut num = 0.0f32;
            while num < 1.0 {
                let jitter = next_vector2_square(rng, 0.0, 1.0);
                let angle = num * tau + rng.next_float() * tau * 0.5;
                let speed = 1.0 + rng.next_float() * 0.5;
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let color = lerp_color(Color::WHITE, Color::new(255, 231, 69, 255), rng.next_float());
                let pos = s.pos + size * jitter;
                let idx = dust.new_dust_perfect(rng, ctx, world, pos, 278, Some(vel), 150, color, 0.7);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.34;
            }
        }
        // `:72828-72860` — the 856 Sparkle Guitar: 6× dust-58 alpha 150
        // scale 0.8; then TWO f32-step rings (num += 0.34) of dust-278
        // NewDustPerfect at Center, vel = UnitY.RotatedBy(num×τ + NextFloat×
        // τ×0.5)×(4+NextFloat×2) [ring 1] / (2+NextFloat×1) [ring 2], alpha
        // 150, colour Lerp(White, HotPink, NextFloat×0.5+0.5) [ring 1] /
        // Lerp(White, Orange, NextFloat×0.5+0.5) [ring 2], noGravity. (The
        // gore + resize + Damage stay the gore lane's / unported state.)
        856 => {
            let tau = std::f32::consts::PI * 2.0;
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..6 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 58, 0.0, 0.0, 150, Color::default(), 0.8);
            }
            let mut num = 0.0f32;
            while num < 1.0 {
                let angle = num * tau + rng.next_float() * tau * 0.5;
                let speed = 4.0 + rng.next_float() * 2.0;
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let color = lerp_color(Color::WHITE, Color::new(255, 105, 180, 255), rng.next_float() * 0.5 + 0.5);
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 278, Some(vel), 150, color, 1.0);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.34;
            }
            let mut num = 0.0f32;
            while num < 1.0 {
                let angle = num * tau + rng.next_float() * tau * 0.5;
                let speed = 2.0 + rng.next_float() * 1.0;
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let color = lerp_color(Color::WHITE, Color::new(255, 165, 0, 255), rng.next_float() * 0.5 + 0.5);
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 278, Some(vel), 150, color, 1.0);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.34;
            }
        }
        // `:76672-76695` — the 728 Star Veil: 7× dust-58 speed vel×0.1
        // alpha 150 scale 0.8; then a f32-step ring (num += 0.125, 8 iters)
        // of dust-278 NewDustPerfect at Center, vel = UnitY.RotatedBy(num×τ
        // + NextFloat×0.5)×(4+NextFloat×4), alpha 150 CornflowerBlue,
        // noGravity; then a ring (num += 0.25, 4 iters) vel×(2+NextFloat×3)
        // Gold. The screen-gated 7-gore loop (`:76687-76694`) is the gore
        // lane's `gore_death_arms` `SUPER_STAR` row (`star_kill_gores`).
        728 => {
            let tau = std::f32::consts::PI * 2.0;
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..7 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 58, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 0.8);
            }
            let mut num = 0.0f32;
            while num < 1.0 {
                let angle = num * tau + rng.next_float() * 0.5;
                let speed = 4.0 + rng.next_float() * 4.0;
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 278, Some(vel), 150, Color::new(100, 149, 237, 255), 1.0);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.125;
            }
            let mut num = 0.0f32;
            while num < 1.0 {
                let angle = num * tau + rng.next_float() * 0.5;
                let speed = 2.0 + rng.next_float() * 3.0;
                let vel = rotated_by(Vec2::Y, angle) * speed;
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 278, Some(vel), 150, Color::new(255, 215, 0, 255), 1.0);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.25;
            }
        }
        // `:72159-72216` — the 985 Terraspark fan (gated localAI[1] != 1):
        // THREE passes (20/10/10) of dust-107 NewDustPerfect. Per dust:
        // NextFloatDirection → num26 = 1−|dir|, angle = rot + dir×(π/2)×0.9,
        // position = Center + angle.ToRotationVector2()×Remap(NextFloat,0,1,
        // rmin,rmax)×scale − rot.ToRotationVector2()×pull×70×scale; a
        // DISCARDED colour NextFloat; vel = baseVel.RotatedBy(dir×π/4)×0.2×
        // NextFloat, alpha 100 scale 1.4×num26; position −= vel×NextFloat×3;
        // scale ×= 1−num. Pass 1 (`:72171-72180`): num=NextFloat, pull=num,
        // rmin/rmax 60/85; pass 2 (`:72188-72197`): num=NextFloat×0.25,
        // pull=0.2+num, 70/85; pass 3 (`:72205-72214`): num=NextFloat×0.25,
        // pull=0.5+num, 60/75 — the SCALE always multiplies by `1 − num`, never
        // `1 − pull` (a08-050).
        985 => {
            if s.local_ai1 != 1.0 {
                let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
                let rot_vec = rotation_vector(s.rot);
                for (count, rmin, rmax, pull_base, raw_mul) in [
                    (20, 60.0f32, 85.0f32, 0.0f32, 1.0f32),
                    (10, 70.0, 85.0, 0.2, 0.25),
                    (10, 60.0, 75.0, 0.5, 0.25),
                ] {
                    for _ in 0..count {
                        let dir = rng.next_float_direction();
                        let num26 = 1.0 - dir.abs();
                        let angle = s.rot + dir * (std::f32::consts::FRAC_PI_2) * 0.9;
                        let radius = remap_f32(rng.next_float(), 0.0, 1.0, rmin, rmax);
                        let num = rng.next_float() * raw_mul;
                        let pull = pull_base + num;
                        let mut pos = center + rotation_vector(angle) * radius * s.scale;
                        pos -= rot_vec * pull * 70.0 * s.scale;
                        let _ = rng.next_float(); // the discarded colour lerp
                        let vel = rotated_by(s.vel, dir * (std::f32::consts::FRAC_PI_4)) * 0.2 * rng.next_float();
                        let idx = dust.new_dust_perfect(rng, ctx, world, pos, 107, Some(vel), 100, Color::default(), 1.4 * num26);
                        let d = dust.slot_mut(idx);
                        d.position -= d.velocity * rng.next_float() * 3.0;
                        d.scale *= 1.0 - num;
                    }
                }
            }
        }
        // `:72882-72911` — the 710 DD2 ballista explosion: resize 40×40
        // centred (position=Center OLD box, then Center=position NEW box —
        // the centre stays), ai[1]=-1 + Damage stay unported state. 2×
        // dust-31 alpha 100 scale 1.5 scatter UnitY.RotatedByRandom(π)×
        // NextDouble×w/2 (NO noGravity); 10× dust-6 alpha 0 scale 2.5 the
        // same scatter noGravity vel×2; 5× dust-31 alpha 0 scale 1.5
        // UnitX.RotatedByRandom(π).RotatedBy(vel rot)×w/2 noGravity vel×2.
        710 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(20.0);
            let pi = std::f32::consts::PI;
            for _ in 0..2 {
                let idx = dust.new_dust(rng, ctx, world, pos, 40, 40, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                let scatter = rotated_by_random(rng, Vec2::Y, pi);
                dust.slot_mut(idx).position = center + scatter * rng.next_double() as f32 * 40.0 / 2.0;
            }
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, pos, 40, 40, 6, 0.0, 0.0, 0, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                let scatter = rotated_by_random(rng, Vec2::Y, pi);
                d.position = center + scatter * rng.next_double() as f32 * 40.0 / 2.0;
                d.no_gravity = true;
                d.velocity *= 2.0;
            }
            let vel_rot = to_rotation(s.vel);
            for _ in 0..5 {
                let idx = dust.new_dust(rng, ctx, world, pos, 40, 40, 31, 0.0, 0.0, 0, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                let scatter = rotated_by_random(rng, Vec2::X, pi);
                d.position = center + rotated_by(scatter, vel_rot) * 40.0 / 2.0;
                d.no_gravity = true;
                d.velocity *= 2.0;
            }
        }
        // `:73029-73050` — the 662/685 DD2 flame trail: dir =
        // oldVelocity.SafeNormalize(Zero), walk from pos+dir×16; 16 steps,
        // each a Next(2) coin — 0 skips the dust (the walk STILL steps back
        // 8); else dust-11 Direct, position = (own pos + Center)/2, vel +=
        // oldVel×0.4 then ×0.5, noGravity; step back dir×8 either way.
        662 | 685 => {
            let dir = safe_normalize(s.old_vel);
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let mut walk = s.pos + dir * 16.0;
            for _ in 0..16 {
                if rng.next_max(2) == 0 {
                    walk -= dir * 8.0;
                    continue;
                }
                let idx = dust.new_dust_direct(rng, ctx, world, walk, s.w, s.h, 11, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.position = (d.position + center) / 2.0;
                d.velocity += s.old_vel * 0.4;
                d.velocity *= 0.5;
                d.no_gravity = true;
                walk -= dir * 8.0;
            }
        }
        // `:73051-73073` — the 680: the 662 trail + one dust-11 Direct at
        // pos, alpha 0 Red scale 1.6 noGravity.
        680 => {
            let dir = safe_normalize(s.old_vel);
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let mut walk = s.pos + dir * 16.0;
            for _ in 0..16 {
                if rng.next_max(2) == 0 {
                    walk -= dir * 8.0;
                    continue;
                }
                let idx = dust.new_dust_direct(rng, ctx, world, walk, s.w, s.h, 11, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.position = (d.position + center) / 2.0;
                d.velocity += s.old_vel * 0.4;
                d.velocity *= 0.5;
                d.no_gravity = true;
                walk -= dir * 8.0;
            }
            let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 11, 0.0, 0.0, 0, Color::new(255, 0, 0, 255), 1.6);
            dust.slot_mut(idx).no_gravity = true;
        }
        // `:73074-73160` — the 664/666/668/706 DD2 apprentice explosion:
        // the T3 flag doubles the burst (see `dd2_explosion_dust`); the
        // resize + Damage stay unported state, the trailing gore loop is
        // g16's (`dd2_explosion_gores`, all four kinds — no census here).
        664 | 666 | 668 | 706 => dd2_explosion_dust(s, dust, rng, ctx, world),
        // `:73219-73257` — the 669 DD2 flameburst: 12× dust-4 Direct at
        // Center−(15,15) box 30×30 alpha 100 (255,255,255,110) scale 1.1
        // vel×1.5; then 80 PAIRS: dust-4 alpha 50 (245,200,30,155) scale
        // 1.2 noGravity vel×=Next(10,71)×0.1, then scale 0.8 (gravity ON)
        // vel×=Next(10,41)×0.1. The 144 resize + buffs + Damage AFTER the
        // dust stay unported state (the dust reads the ORIGINAL centre).
        669 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(15.0);
            for _ in 0..12 {
                let idx = dust.new_dust_direct(rng, ctx, world, pos, 30, 30, 4, 0.0, 0.0, 100, Color::new(255, 255, 255, 110), 1.1);
                dust.slot_mut(idx).velocity *= 1.5;
            }
            for _ in 0..80 {
                let idx = dust.new_dust_direct(rng, ctx, world, pos, 30, 30, 4, 0.0, 0.0, 50, Color::new(245, 200, 30, 155), 1.2);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= rng.next_range(10, 71) as f32 * 0.1;
                let idx = dust.new_dust_direct(rng, ctx, world, pos, 30, 30, 4, 0.0, 0.0, 50, Color::new(245, 200, 30, 155), 0.8);
                dust.slot_mut(idx).velocity *= rng.next_range(10, 41) as f32 * 0.1;
            }
        }
        // `:72137-72158` — the 949 Torch God fireball: 20× `NewDust(position,
        // 4×4, (int)ai[0], 0f, 0f, 100)`; per dust the `Next(3) != 0`
        // noGravity roll, then `velocity *= 0.8f`, and the id-66 rainbow
        // torch's `color = new Color(DiscoR, DiscoG, DiscoB)` + noGravity.
        // The Item10 cue is the `kill_tail_cue` 949 row's (projectile.rs);
        // `disco` is the app's per-tick `Main.DiscoR/G/B` latch.
        949 => {
            let dust_type = s.ai0 as i32; // `:72140` — (int)ai[0]
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, 4, 4, dust_type, 0.0, 0.0, 100, Color::default(), 1.0);
                let no_gravity = rng.next_max(3) != 0; // `:72146`
                let d = dust.slot_mut(idx);
                if no_gravity {
                    d.no_gravity = true;
                }
                d.velocity *= 0.8; // `:72151`
                if dust_type == 66 {
                    d.color = Color::new(disco[0], disco[1], disco[2], 255); // `:72154`
                    d.no_gravity = true; // `:72155`
                }
            }
        }
        // `:73431-73440` — the 614: 10× dust-229 at pos box w×h defaults,
        // noGravity vel×3.
        614 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 229, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
        }
        // `:73267-73329` — the 634/635 lunar flare: resize 50×50 centred,
        // kick = (rot−π/2).ToRotationVector2()×|vel|×MaxUpdates (635: ×0.5).
        // 40 PAIRS: a SelectRandom type (634: 242/73/72/71/255, 635:
        // 242/59/88 — the head ALSO rolls one, consumed before the resize)
        // dust alpha 200 scale 1.7/3.7 Y-scatter noGravity vel×3 + kick×
        // NextFloat; then type 255/88 dust alpha 100 scale 0.8/1.5
        // Y-scatter vel×2 noGravity fadeIn 1 Crimson×0.5 + kick×NextFloat.
        // Then 20× type 255/88 alpha 0 scale 2/2.2 X-scatter÷3 noGravity
        // vel×0.5 + kick×(0.6+0.6×NextFloat).
        634 | 635 => {
            let is635 = s.kind == 635;
            // A05 C0417 — this arm is ONLY the trailing 40-loop + 20-loop
            // (`:73295-73328`); the lead SelectRandom (`:73269`/`:73282`),
            // resize and Damage() (`:73294`) live in
            // `nebula_spirit_onyx_kill`. The pool must late-flush this
            // snapshot AFTER that Damage() (projectile.rs, C# order:
            // lead -> resize -> Damage -> 40-loop -> 20-loop); the inline
            // death-hook drain currently runs it before the lead pick.
            let mid_type = if is635 { 88 } else { 255 };
            let (big_scale, mid_scale, tail_scale) = if is635 { (3.7, 1.5, 2.2) } else { (1.7, 0.8, 2.0) };
            let mut kick = rotation_vector(s.rot - std::f32::consts::FRAC_PI_2) * s.vel.length() * s.max_updates;
            if is635 {
                kick *= 0.5;
            }
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(25.0);
            let vel_rot = to_rotation(s.vel);
            for _ in 0..40 {
                // `:73297-73301` — the 5-set roll, then the 635's 3-set
                // re-roll (two draws per pair for the 635).
                let mut dust_type = rng.next_from_slice(&[242, 73, 72, 71, 255]);
                if is635 {
                    dust_type = rng.next_from_slice(&[242, 59, 88]);
                }
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 50, center, dust_type, 200, big_scale, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                d.velocity += kick * rng.next_float();
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 50, center, mid_type, 100, mid_scale, 2.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
                d.fade_in = 1.0;
                d.color = crimson_half();
                d.velocity += kick * rng.next_float();
            }
            for _ in 0..20 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 50, center, vel_rot, mid_type, 0, tail_scale, 3.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.5;
                d.velocity += kick * (0.6 + 0.6 * rng.next_float());
            }
        }
        // `:73373-73407` — the 645: flag8 = SolidTile(pos/16); 4× dust-31
        // alpha 100 scale 1.5; 4 PAIRS dust-229 (alpha 0 scale 2.5 noGravity
        // vel×3, then alpha 100 scale 1.5 vel×2 noGravity), flag8 → noLight
        // on both; then ONE gore (draws-only census, no scatter/lift).
        645 => {
            let flag8 = crate::projectile::solid_tile(world, s.pos.x as i32 / 16, s.pos.y as i32 / 16);
            for _ in 0..4 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            }
            for _ in 0..4 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 229, 0.0, 0.0, 0, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                if flag8 {
                    d.no_light = true;
                }
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 229, 0.0, 0.0, 100, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
                if flag8 {
                    d.no_light = true;
                }
            }
            // MERGER DROP (346 s2c hunk 19): the 645 gore is g16's kill645_gore
            // (gore_death_arms) - live body carries the draws.
        }
        // `:73517-73576` — the 661 nebula blaze explosion: resize 160×160
        // centred; the spawn box is Center−(20,20) 40×40 (NOT the resized
        // box), the scatter radius num185/2 = 20. 4× dust-240 alpha 100
        // scale 1.5 Y-scatter (gravity ON); 20 PAIRS dust-62 (alpha 200
        // scale 3.7 noGravity noLight vel×3 + DirectionTo(dust pos)×(2+
        // NextFloat×4); then alpha 100 scale 1.5 vel×2 noGravity fadeIn 1
        // Crimson×0.5 noLight + DirectionTo×8); 20× dust-62 alpha 0 scale
        // 2.7 X-scatter noGravity noLight vel×3 + DirectionTo×2; 70×
        // dust-240 alpha 0 scale 1.5 X-scatter noGravity vel×3 +
        // DirectionTo×3. DirectionTo = Normalize(dest − Center) (`Entity.cs:205-
        // 208`), XNA's UNGUARDED divide (NaN when a scattered dust sits exactly
        // on Center: the radius NextDouble() rolled 0.0).
        661 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(20.0);
            let vel_rot = to_rotation(s.vel);
            for _ in 0..4 {
                scatter_y_dust(dust, rng, ctx, world, pos, 40, center, 240, 100, 1.5, 2.0);
            }
            for _ in 0..20 {
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 40, center, 62, 200, 3.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.no_light = true;
                d.velocity *= 3.0;
                let dir = xna_normalize(d.position - center);
                d.velocity += dir * (2.0 + rng.next_float() * 4.0);
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 40, center, 62, 100, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
                d.fade_in = 1.0;
                d.color = crimson_half();
                d.no_light = true;
                let dir = xna_normalize(d.position - center);
                d.velocity += dir * 8.0;
            }
            for _ in 0..20 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 40, center, vel_rot, 62, 0, 2.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.no_light = true;
                d.velocity *= 3.0;
                let dir = xna_normalize(d.position - center);
                d.velocity += dir * 2.0;
            }
            for _ in 0..70 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 40, center, vel_rot, 240, 0, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let dir = xna_normalize(d.position - center);
                d.velocity += dir * 3.0;
            }
        }
        // `:73577-73677` — the 617 nebula arcanum explosion: resize 176×176
        // centred; 4× dust-240 alpha 100 scale 1.5 Y-scatter÷2 (gravity ON);
        // 30 PAIRS dust-62 alpha 200 scale 3.7 noGravity vel×3 + dust-90
        // alpha 100 scale 1.5 vel×2 noGravity fadeIn 1 Crimson×0.5; 10×
        // dust-62 alpha 0 scale 2.7 X-scatter÷2 noGravity vel×3; 10×
        // dust-240 alpha 0 scale 1.5 X-scatter÷2 noGravity vel×3; 2 gores
        // (`:73622-73630`, `kill608_617_gores` in `gore_death_arms` — bodies
        // and draws). The owner-gated 618 chain-kill + the 620 spawn burst
        // (`:73633-73677`) live in `nebula_arcanum_kill`.
        617 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(88.0);
            let vel_rot = to_rotation(s.vel);
            for _ in 0..4 {
                scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 240, 100, 1.5, 2.0);
            }
            for _ in 0..30 {
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 62, 200, 3.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 90, 100, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
                d.fade_in = 1.0;
                d.color = crimson_half();
            }
            for _ in 0..10 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 176, center, vel_rot, 62, 0, 2.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
            for _ in 0..10 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 176, center, vel_rot, 240, 0, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
        }
        // `:73699-73724` — the 620/618 nebula spark: 10× dust-(int)ai[0]
        // speed vel×0.1 scale 0.5, the crystal-spark Next(3) gate (0 →
        // fadeIn 0.75+Next(-10,11)×0.01, scale 0.25+×0.005, type++; else
        // scale 1+×0.01), noGravity vel×1.25 −= oldVel/10. The 618's
        // ai[0]=86 write happens BEFORE the dust (`:73701-73704`) — the
        // snapshot's ai0 is pre-write, so the arm uses 86 for the 618.
        620 | 618 => {
            let dust_type = if s.kind == 618 { 86 } else { s.ai0 as i32 };
            crystal_spark_burst(s, dust, rng, ctx, world, 10, dust_type, 0.75, 0.25, 0.005, 1.0, 0.01, 1.25, true);
        }
        // `:73725-73762` — the 619: 20× the 620 shape at fadeIn 1.1 / scale
        // 0.35+×0.01 / big 1.2 / vel×2.5. The owner-gated 620 spawn burst
        // (`:73747-73761`) stays unported state (the spawn lane's draws).
        619 => {
            crystal_spark_burst(s, dust, rng, ctx, world, 20, s.ai0 as i32, 1.1, 0.35, 0.01, 1.2, 0.01, 2.5, true);
        }
        // `:73763-73779` — the 601 portal: colour GetPortalColor(owner,
        // (int)ai[0]) with A=255 (SP: portal!=0 → hsl(0.52,1,0.6) else
        // hsl(0.12,1,0.5); MP netMode!=0: hue from owner and portal); 6×
        // dust-263 NewDust at Center 0×0 defaults,
        // per dust the kick UnitY.RotatedByRandom(τ)×(3×NextFloat) BEFORE
        // the spawn, then position=Center, vel=kick+vel/5, colour, scale 2
        // noLight noGravity.
        601 => {
            let mut color = portal_color(s.owner as i32, s.ai0 as i32, s.net_mode);
            color.a = 255;
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let tau = std::f32::consts::PI * 2.0;
            for _ in 0..6 {
                let kick = rotated_by_random(rng, Vec2::Y, tau) * (3.0 * rng.next_float());
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 263, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.position = center;
                d.velocity = kick + s.vel / 5.0;
                d.color = color;
                d.scale = 2.0;
                d.no_light = true;
                d.no_gravity = true;
            }
        }
        // `:73780-73814` — the 596: resize 60×60 centred (the expert damage
        // 22 vs 30 + Damage stay unported state); 4× dust-31 alpha 100
        // scale 1.5 Y-scatter÷2 (gravity ON); 20× dust-27 alpha 0 scale 2.5
        // Y-scatter÷2 noGravity vel×2; 10× dust-31 alpha 0 scale 1.5
        // X-scatter÷2 noGravity vel×2. Unreachable on the live path: the
        // death hook excludes 596 from the snapshot because `djinn_curse_kill`
        // emits these three loops inline (`curse_kill_draws`, the C# order).
        596 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(30.0);
            let vel_rot = to_rotation(s.vel);
            for _ in 0..4 {
                scatter_y_dust(dust, rng, ctx, world, pos, 60, center, 31, 100, 1.5, 2.0);
            }
            for _ in 0..20 {
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 60, center, 27, 0, 2.5, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.0;
            }
            for _ in 0..10 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 60, center, vel_rot, 31, 0, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.0;
            }
        }
        // `:73881-73917` — the 539: resize 80×80 centred; 4× dust-31 alpha
        // 100 scale 1.5 Y-scatter÷2 (gravity ON); 20× dust-176 alpha 200
        // scale 3.7 Y-scatter÷2 noGravity vel×3; 20× dust-180 alpha 0 scale
        // 2.7 X-scatter÷2 noGravity vel×3; 10× dust-31 alpha 0 scale 1.5
        // X-scatter÷2 noGravity vel×3.
        539 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(40.0);
            let vel_rot = to_rotation(s.vel);
            for _ in 0..4 {
                scatter_y_dust(dust, rng, ctx, world, pos, 80, center, 31, 100, 1.5, 2.0);
            }
            for _ in 0..20 {
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 80, center, 176, 200, 3.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
            for _ in 0..20 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 80, center, vel_rot, 180, 0, 2.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
            for _ in 0..10 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 80, center, vel_rot, 31, 0, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
        }
        // `:73918-73935` — the 585: 20 PAIRS dust-26 at pos alpha 100
        // defaults noGravity vel×1.2 scale 1.3 −= oldVel×0.3, then dust-27
        // at pos+(4,4) box (w−8)×(h−8) alpha 100 scale 2 noGravity vel×3.
        585 => {
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 26, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 1.2;
                d.scale = 1.3;
                d.velocity -= s.old_vel * 0.3;
                let idx = dust.new_dust(rng, ctx, world, s.pos + Vec2::splat(4.0), s.w - 8, s.h - 8, 27, 0.0, 0.0, 100, Color::default(), 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
        }
        // `:73936-73966` — the 590 shadowflame: 10× dust-165 (ai[2]==1 →
        // 31) alpha 50 scale 1.5 vel×2 noGravity; then ONE NextFloat scale
        // 0.6+×0.4 shared by THREE gores 375/376/377 (ai[2]==1 → 61/62/63)
        // at pos Zero vel — `kill590_gores` in `gore_death_arms` (bodies
        // and draws, `:73951-73965`).
        590 => {
            let alt = s.ai2 == 1.0;
            let dust_type = if alt { 31 } else { 165 };
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 50, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
        }
        // `:73967-73996` — the 587: colour hslToRgb(ai[1],1,0.5) A=200 (the
        // NPC slime-tint scan is unported state, no draws); 10 PAIRS dust-76
        // at pos alpha 0 colour defaults noGravity vel×1.2 scale 0.9 −=
        // oldVel×0.3, then dust-76 at pos+(4,4) box (w−8)×(h−8) alpha 0
        // colour scale 1.1 noGravity vel×2.
        587 => {
            let c = crate::ui::color::hsl_to_rgb(s.ai1 as f64, 1.0, 0.5, 200);
            let color = Color::new(c[0], c[1], c[2], c[3]);
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 76, 0.0, 0.0, 0, color, 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 1.2;
                d.scale = 0.9;
                d.velocity -= s.old_vel * 0.3;
                let idx = dust.new_dust(rng, ctx, world, s.pos + Vec2::splat(4.0), s.w - 8, s.h - 8, 76, 0.0, 0.0, 0, color, 1.1);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.0;
            }
        }
        // `:74072-74117` — the 676: 120× SelectRandom(4,256) dust alpha 100
        // defaults, scale 0.8+NextFloat×0.6 fadeIn 0.5 vel×4.5 noLight;
        // vel.Y>0 → vel×=−0.5; type 4 → colour (80,170,40,120). The 50
        // gore-Direct rows (`:74093-74108`) are `coin_pile_gores` in
        // `gore_death_arms` (bodies and draws).
        676 => {
            for _ in 0..120 {
                let dust_type = rng.next_from_slice(&[4, 256]);
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = 0.8 + rng.next_float() * 0.6;
                d.fade_in = 0.5;
                d.velocity *= 4.5;
                d.no_light = true;
                if d.velocity.y > 0.0 {
                    d.velocity *= -0.5;
                }
                if d.dust_type == 4 {
                    d.color = Color::new(80, 170, 40, 120);
                }
            }
        }
        // `:74201-74225` — the 405 chlorophyte ring: 20× at r=10.
        405 => chlorophyte_ring(s, dust, rng, ctx, world, 20, 10.0),
        // `:74226-74273` — the 501: the box inflates +20 each side (pos−20,
        // w/h+40) BEFORE the dust; 20× dust-188 alpha 100 scale 1.5 vel×0.5
        // (gravity ON); then 5 gores at pos+(Next(w),Next(h)) type
        // Next(435,438) — `cursed_flame_gores` in `gore_death_arms` (bodies
        // and draws, `:74241-74267`); the second +40 inflate + Damage
        // stay unported state.
        501 => {
            let pos = s.pos - Vec2::splat(20.0);
            let w = s.w + 40;
            let h = s.h + 40;
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, pos, w, h, 188, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 0.5;
            }
        }
        // `:74274-74298` — the 410: the 405 ring at count 10, r =
        // (int)(10×ai[1]).
        410 => {
            let r = (10.0 * s.ai1) as i32 as f32;
            chlorophyte_ring(s, dust, rng, ctx, world, 10, r);
        }
        // `:74342-74371` — the 452: Resize(144,144) centred; 4× dust-31
        // alpha 100 scale 1.5 (NO scatter, gravity ON); 40 PAIRS dust-229
        // (alpha 0 scale 2.5 noGravity vel×3, then alpha 100 scale 1.5
        // vel×2 noGravity); ONE gore census; the Resize(30,30) + Damage
        // AFTER stay unported state.
        452 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(72.0);
            for _ in 0..4 {
                dust.new_dust(rng, ctx, world, pos, 144, 144, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            }
            for _ in 0..40 {
                let idx = dust.new_dust(rng, ctx, world, pos, 144, 144, 229, 0.0, 0.0, 0, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = dust.new_dust(rng, ctx, world, pos, 144, 144, 229, 0.0, 0.0, 100, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
            // MERGER DROP (346 s2c hunk 21): the 452 gore is g16's kill_row_gores
            // - live body carries the draws; d78's EVP half stays (s2a).
        }
        // `:74372-74406` — the 454: resize 208×208 centred; 7× dust-31
        // alpha 100 scale 1.5 (gravity ON) + 60 PAIRS dust-229 (alpha 0
        // scale 2.5 / alpha 100 scale 1.5, both vel×1 noGravity), each
        // position = Center + (w/2,0).RotatedBy(τ×NextDouble)×NextDouble
        // (the double-angle spin, radius draw AFTER); 3 gores census.
        454 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(104.0);
            for _ in 0..7 {
                let idx = dust.new_dust(rng, ctx, world, pos, 208, 208, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).position = double_angle_ring_pos(rng, center, 104.0);
            }
            for _ in 0..60 {
                let idx = dust.new_dust(rng, ctx, world, pos, 208, 208, 229, 0.0, 0.0, 0, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.position = double_angle_ring_pos(rng, center, 104.0);
                d.no_gravity = true;
                d.velocity *= 1.0;
                let idx = dust.new_dust(rng, ctx, world, pos, 208, 208, 229, 0.0, 0.0, 100, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.position = double_angle_ring_pos(rng, center, 104.0);
                d.velocity *= 1.0;
                d.no_gravity = true;
            }
            // MERGER DROP (346 s2c hunk 21): the 454 gores are g16's kill_row_gores
            // - live body carries the draws; d78's EVP half stays (s2a).
        }
        // `:74407-74458` — the 467: resize 176×176 centred; 4× dust-31
        // alpha 100 scale 1.5 Y-scatter÷2 (gravity ON); 30 PAIRS dust-6
        // (alpha 200 scale 3.7 noGravity vel×3, then alpha 100 scale 1.5
        // vel×2 noGravity fadeIn 2.5); 10× dust-6 alpha 0 scale 2.7
        // X-scatter÷2 noGravity vel×3; 10× dust-31 alpha 0 scale 1.5
        // X-scatter÷2 noGravity vel×3; 2 gores (`:74449-74457`, the
        // `kill467_468_gores` row in `gore_death_arms`).
        467 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(88.0);
            let vel_rot = to_rotation(s.vel);
            for _ in 0..4 {
                scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 31, 100, 1.5, 2.0);
            }
            for _ in 0..30 {
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 6, 200, 3.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 6, 100, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
                d.fade_in = 2.5;
            }
            for _ in 0..10 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 176, center, vel_rot, 6, 0, 2.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
            for _ in 0..10 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 176, center, vel_rot, 31, 0, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
        }
        // `:74459-74510` — the 468: the 467 shape at 20 pairs of dust-27
        // (fadeIn 2.5 mid) + 10 dust-27 X + 10 dust-31 X; the 2 gores
        // (`:74501-74509`) are `kill467_468_gores` in `gore_death_arms`.
        468 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(88.0);
            let vel_rot = to_rotation(s.vel);
            for _ in 0..4 {
                scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 31, 100, 1.5, 2.0);
            }
            for _ in 0..20 {
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 27, 200, 3.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = scatter_y_dust(dust, rng, ctx, world, pos, 176, center, 27, 100, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
                d.fade_in = 2.5;
            }
            for _ in 0..10 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 176, center, vel_rot, 27, 0, 2.7, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
            for _ in 0..10 {
                let idx = scatter_x_dust(dust, rng, ctx, world, pos, 176, center, vel_rot, 31, 0, 1.5, 2.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
        }
        // `:74511-74520` — the 485: 15× dust-6 defaults noGravity, vel −=
        // oldVel×Next(20,60)×0.01 (one range draw per dust AFTER the spawn).
        485 => {
            for _ in 0..15 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity -= s.old_vel * (rng.next_range(20, 60) as f32 * 0.01);
            }
        }
        // `:74521-74531` — the 484: 5× dust-78 defaults noGravity, vel −=
        // oldVel/5, scale 0.85.
        484 => {
            for _ in 0..5 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 78, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity -= s.old_vel / 5.0;
                d.scale = 0.85;
            }
        }
        // `:74532-74639` — the 483: the owner-gated 484 homing-spawn burst
        // (`:74535-74599`, the NPC scan + shuffle draws + 484 spawns) is
        // `seedler_nut_kill` in the pool death hook (before this dust drain);
        // the ONE gore (`:74624-74628`) is `kill483_gore` in
        // `gore_death_arms`. The dust: 20× dust-78 defaults noGravity vel×4;
        // 7× dust-31 alpha 100 scale 1.5 vel×0.9 scale 0.9 (gravity ON);
        // 3 PAIRS dust-6 alpha 100 (scale 2.5 noGravity vel×3, then scale
        // 1.5 vel×2 GRAVITY ON). The owner-gated +100 inflate + Damage
        // (`:74629-74638`) is `seedler_nut_death_damage` in the pool death
        // hook, after the gore.
        483 => {
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 78, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 4.0;
            }
            for _ in 0..7 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 0.9;
                d.scale = 0.9;
            }
            for _ in 0..3 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 2.0;
            }
        }
        // `:74640-74654` — the 523: 25× dust-256 defaults noGravity,
        // position = (own pos + base.position)/2, vel = Normalize(Next
        // (-100,101) pair)×Next(1,30)×0.1, alpha = the corpse's alpha.
        // The C# `velocity.Normalize()` (`:74649`) is XNA's unguarded divide
        // by length (NaN for the 1/40401 zero kick); `Vec2::normalize` keeps
        // that (`safe_normalize` would map it to zero).
        523 => {
            for _ in 0..25 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 256, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.position = (d.position + s.pos) / 2.0;
                let kick = Vec2::new(rng.next_range(-100, 101) as f32, rng.next_range(-100, 101) as f32);
                d.velocity = xna_normalize(kick) * (rng.next_range(1, 30) as f32 * 0.1);
                d.alpha = s.alpha;
            }
        }
        // `:74678-74715` — the 521: 20× the crystal-spark shape at 254,
        // fadeIn 1.1 / scale 0.35+×0.01 / big 1.2 / vel×2.5. The owner-gated
        // 522 spawn burst (`:74700-74714`) stays the spawn lane's draws.
        521 => {
            crystal_spark_burst(s, dust, rng, ctx, world, 20, 254, 1.1, 0.35, 0.01, 1.2, 0.01, 2.5, true);
        }
        // `:74727-74781` — the 459/709: scale >= 1 → resize 144×144 centred
        // + 7/30 dust (else 3/10 on the ORIGINAL box). 3-or-7× dust-31 alpha
        // 100 scale 1.5 (gravity ON) + 10-or-30× dust-226 alpha 0 scale 1.5
        // noGravity vel×1, each position = Center +
        // (w/2,0).RotatedBy(τ×NextDouble)×NextDouble (the integer w/2).
        // The 0-or-2 gores (`:74755-74762`) are `gore_death_arms`'s
        // CHARGED_BLASTER_ORB | 709 row (`kill_row_gores(2)`), and the 709's
        // owner-gated 1110 block (`:74763-74781`) is `sky_dragons_fury_kill`'s
        // (`projectile.rs:39840` carries the `timeLeft = 30 * Next(2, 6)`
        // draw) — this arm owns the dust loops only (a08-046).
        459 | 709 => {
            let big = s.scale >= 1.0;
            let (n31, n226) = if big { (7, 30) } else { (3, 10) };
            let (pos, w, h, center) = if big {
                let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
                (center - Vec2::splat(72.0), 144, 144, center)
            } else {
                (s.pos, s.w, s.h, Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5))
            };
            let radius = (w / 2) as f32;
            for _ in 0..n31 {
                let idx = dust.new_dust(rng, ctx, world, pos, w, h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).position = double_angle_ring_pos(rng, center, radius);
            }
            for _ in 0..n226 {
                let idx = dust.new_dust(rng, ctx, world, pos, w, h, 226, 0.0, 0.0, 0, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.position = double_angle_ring_pos(rng, center, radius);
                d.no_gravity = true;
                d.velocity *= 1.0;
            }
        }
        // `:74827-74850` — the 639 moonlord arrow: Next(5,10)× dust-220
        // at Center 0×0 alpha 100 scale 0.5, vel×1.6 then Y−−, position =
        // Lerp(own, Center, 0.5), noGravity. (The moonlord module's census
        // skip of this draw is RECLAIMED here — the hook never consumed
        // it.) The 639's owner-gated 640 ghost spawn stays
        // `moonlord_arrow_kill`'s (no draws).
        639 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let count = rng.next_range(5, 10);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 220, 0.0, 0.0, 100, Color::default(), 0.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.6;
                d.velocity.y -= 1.0;
                d.position = lerp_vec(d.position, center, 0.5);
                d.no_gravity = true;
            }
        }
        // `:74827-74850` — the 640 moonlord ghost: the same dust arm as
        // the 639 (the C# `type == 639 || type == 640`).
        640 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let count = rng.next_range(5, 10);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 220, 0.0, 0.0, 100, Color::default(), 0.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.6;
                d.velocity.y -= 1.0;
                d.position = lerp_vec(d.position, center, 0.5);
                d.no_gravity = true;
            }
        }
        // `:74893-74904` — the 682: 22× dust-272 at Center 0×0 alpha 0
        // scale 0.5, vel×1.6 Y−−, position = Lerp(own, Center, 0.5) —
        // GRAVITY ON (no noGravity write, unlike the 639).
        682 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..22 {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 272, 0.0, 0.0, 0, Color::default(), 0.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.6;
                d.velocity.y -= 1.0;
                d.position = lerp_vec(d.position, center, 0.5);
            }
        }
        // `:74981-74991` — the 449: Next(3,7)× dust-228 at Center−vel/2
        // 0×0 alpha 100 scale 2.1, vel×2 noGravity.
        449 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - s.vel / 2.0;
            let count = rng.next_range(3, 7);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, pos, 0, 0, 228, 0.0, 0.0, 100, Color::default(), 2.1);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
        }
        // `:75016-75047` — the 448: resize 112×112 centred; 4× dust-31
        // alpha 100 scale 1.5 (NO scatter, gravity ON); 40 PAIRS dust-228
        // (alpha 0 scale 2.5 noGravity vel×3, then alpha 100 scale 1.5
        // vel×2 noGravity); ONE gore census.
        448 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(56.0);
            for _ in 0..4 {
                dust.new_dust(rng, ctx, world, pos, 112, 112, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            }
            for _ in 0..40 {
                let idx = dust.new_dust(rng, ctx, world, pos, 112, 112, 228, 0.0, 0.0, 0, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = dust.new_dust(rng, ctx, world, pos, 112, 112, 228, 0.0, 0.0, 100, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
            // MERGER DROP (346 s2c hunk 23): the 448 gore is g16's
            // kill448_616_424_gores - live body carries the draws; d78's
            // state/EVP half stays (s2a).
        }
        // `:75062-75093` — the 616: resize 80×80 centred; 4× dust-31 alpha
        // 100 scale 1.5 (gravity ON); 40 PAIRS dust-229 BOTH alpha 200
        // (scale 2.5 noGravity vel×2, then scale 1.5 vel×1.2 noGravity);
        // ONE gore census.
        616 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(40.0);
            for _ in 0..4 {
                dust.new_dust(rng, ctx, world, pos, 80, 80, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            }
            for _ in 0..40 {
                let idx = dust.new_dust(rng, ctx, world, pos, 80, 80, 229, 0.0, 0.0, 200, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.0;
                let idx = dust.new_dust(rng, ctx, world, pos, 80, 80, 229, 0.0, 0.0, 200, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.2;
                d.no_gravity = true;
            }
            // The ONE 61-63 gore (`:75084-75091`) is `gore_death_arms`'s 616
            // arm (`kill448_616_424_gores` count 1) — live body carries it.
        }
        // `:75148-75157` — the 836: 3× dust-31 alpha 50 White scale 0.8,
        // vel×0.5 noGravity.
        836 => {
            for _ in 0..3 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 50, Color::WHITE, 0.8);
                let d = dust.slot_mut(idx);
                d.velocity *= 0.5;
                d.no_gravity = true;
            }
        }
        // `:75158-75165` — the 1092: 6× dust-269 Direct at base.Left
        // (pos.X, pos.Y+h/2) box w×4 alpha 0 White scale 1.2 noLight.
        1092 => {
            let left = Vec2::new(s.pos.x, s.pos.y + s.h as f32 / 2.0);
            for _ in 0..6 {
                let idx = dust.new_dust_direct(rng, ctx, world, left, s.w, 4, 269, 0.0, 0.0, 0, Color::WHITE, 1.2);
                dust.slot_mut(idx).no_light = true;
            }
        }
        // `:75247-75295` — the 424-426: the box recentres on the old centre
        // at (int)(128×scale); 8× dust-31 alpha 100 scale 1.5 (gravity ON);
        // 32 PAIRS dust-6 alpha 100 (scale 2.5 noGravity vel×3, then scale
        // 1.5 vel×2 noGravity); 2 gores; owner-gated localAI[1]=-1 +
        // maxPenetrate=0 + Damage() (gore_death_arms); THEN 5×
        // SelectRandom(6,259,158) dust speed (2.5×direction, −2.5) alpha
        // 200 vel×2.4 scale += NextFloat.
        // A05 C0417 — split into the prefix (inline before `gore_death_arms`)
        // and the tail (after its `Damage()`): the full drain runs both in
        // order so the pass-tail/queued lane is unchanged.
        424..=426 => {
            death_424_prefix(s, dust, rng, ctx, world);
            // The TWO 61-63 gores + `Damage()` (`:75271-75284`) sit between
            // the two halves in `gore_death_arms`'s 424-426 arm.
            death_424_tail(s, dust, rng, ctx, world);
        }
        // `:75296-75360` — the 1037/1049 cursed-flame death: the double
        // resize (192×scale then 64/112), 6 dust-31 + 3 circular-scatter
        // gores + the !wet-gated 24 pairs + 4 SelectRandom fan (see
        // `cursed_flame_death`).
        1037 | 1049 => cursed_flame_death(s, dust, rng, ctx, world, gore),
        // `:75361-75394` — the 399: 5× dust-12 Red at Center−(10,10) box
        // 20×20 defaults; 10× dust-31 alpha 100 scale 1.5 vel×1.4; 20
        // PAIRS dust-6 alpha 100 (scale 2.5 noGravity vel×5, then scale
        // 1.5 vel×3 GRAVITY ON). The owner-gated 6-shard spawn burst
        // (`:75385-75393`) stays the spawn lane's draws.
        399 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let pos = center - Vec2::splat(10.0);
            for _ in 0..5 {
                dust.new_dust(rng, ctx, world, pos, 20, 20, 12, 0.0, 0.0, 0, Color::new(255, 0, 0, 255), 1.0);
            }
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, pos, 20, 20, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 1.4;
            }
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, pos, 20, 20, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 5.0;
                let idx = dust.new_dust(rng, ctx, world, pos, 20, 20, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 3.0;
            }
        }
        // `:75478-75617` — the 358/406/1042 gun smoke puffs are d6's
        // (`projectile_gun_splash.rs`, research/298 §3.3 keep-one: d6 has
        // the TRUE old_velocity latch + the style-60 scale-death ×5 base +
        // the corpse vel write; g65's copies DROPPED per research/346 §2b
        // hunks 15-17). The guns fall through to the default — no draws.
        // `:75654-75680` — the 323: 20× dust-7 defaults; Next(2) gate 0 →
        // noGravity scale 1.3 vel×1.5 −= oldVel×0.5 vel×1.5; else vel×0.75
        // −= oldVel×0.25 scale 0.8 (gravity ON).
        323 => {
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 7, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                if rng.next_max(2) == 0 {
                    d.no_gravity = true;
                    d.scale = 1.3;
                    d.velocity *= 1.5;
                    d.velocity -= s.old_vel * 0.5;
                    d.velocity *= 1.5;
                } else {
                    d.velocity *= 0.75;
                    d.velocity -= s.old_vel * 0.25;
                    d.scale = 0.8;
                }
            }
        }
        // `:75681-75709` — the 589: colour Red / ai1==1 Green / ==2 Purple
        // / ==3 Gold / ==4 White, A=100; 30× dust-11 colour defaults vel×=
        // 1+NextFloat; the first 10 noGravity vel×0.5.
        // (`:75687` `newColor7 = Color.Green` is XNA `(0, 128, 0, 255)`,
        // not the byte-saturated `(0, 255, 0)`; a08-028.)
        589 => {
            // The C# compares ai[1] == 1f etc. EXACTLY (float equality).
            let mut color = if s.ai1 == 1.0 {
                Color::new(0, 128, 0, 255)
            } else if s.ai1 == 2.0 {
                Color::new(128, 0, 128, 255)
            } else if s.ai1 == 3.0 {
                Color::new(255, 215, 0, 255)
            } else if s.ai1 == 4.0 {
                Color::WHITE
            } else {
                Color::new(255, 0, 0, 255)
            };
            color.a = 100;
            for i in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 11, 0.0, 0.0, 0, color, 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.0 + rng.next_float();
                if i < 10 {
                    d.no_gravity = true;
                    d.velocity *= 0.5;
                }
            }
        }
        // `:75763-75784` — the 311/316: 5× dust-189/195 defaults scale
        // 0.85 noGravity vel += baseVel×0.5.
        311 | 316 => {
            let dust_type = if s.kind == 311 { 189 } else { 195 };
            for _ in 0..5 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = 0.85;
                d.no_gravity = true;
                d.velocity += s.vel * 0.5;
            }
        }
        // `:75793-75807` — the 1097: 6× dust-6 defaults. The owner-gated
        // ai[1]==1 eight-child spawn burst (`:75800-75806`) rides
        // `child_spawn_kill`'s 1097 arm (projectile.rs).
        1097 => {
            for _ in 0..6 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 0, Color::default(), 1.0);
            }
        }
        // `:75830-75871` — the 270/837: the 585 pair shape — 20 pairs
        // dust-26 alpha 100 noGravity vel×1.2 scale 1.3 −= oldVel×0.3,
        // then dust-5 (270, scale 1.5) / dust-6 (837, scale 2) at
        // pos+(4,4) box (w−8)×(h−8) alpha 100 noGravity vel×3. The 837's
        // penetrate!=maxPenetrate sound gate draws nothing.
        270 | 837 => {
            let (second_type, second_scale) = if s.kind == 270 { (5, 1.5) } else { (6, 2.0) };
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 26, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 1.2;
                d.scale = 1.3;
                d.velocity -= s.old_vel * 0.3;
                let idx = dust.new_dust(rng, ctx, world, s.pos + Vec2::splat(4.0), s.w - 8, s.h - 8, second_type, 0.0, 0.0, 100, Color::default(), second_scale);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
            }
        }
        // `:75948-75977` — the 229: the owner-gated 32-shard spawn burst
        // (`:74453-74466`) stays the spawn lane's draws; 25× dust-157
        // defaults noGravity vel×1.5 scale 1.5.
        229 => {
            for _ in 0..25 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 157, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 1.5;
                d.scale = 1.5;
            }
        }
        // `:76076-76104` — the 178: 85 confetti dust + 40 gore rows.
        // The 40 gores are `gore_death_arms`'s CANNON_BOMB arm
        // (`confetti_gores` ×40); the 289 twin (`:76105-76133`, ×15) is
        // `gore_death_arms`'s 289 arm (`kill289_confetti`).
        178 => confetti_burst(s, dust, rng, ctx, world, 85, 0),
        // `:76105-76133` — the 289: 30 confetti dust; the 15 gores
        // (`:76120-76132`) are `gore_death_arms`'s 289 arm.
        289 => confetti_burst(s, dust, rng, ctx, world, 30, 0),
        // `:76134-76198` — the 475/505/506: the trail walk at dust 3 /
        // 239 / 30.
        475 => trail_walk_burst(s, dust, rng, ctx, world, 3),
        505 => trail_walk_burst(s, dust, rng, ctx, world, 239),
        506 => trail_walk_burst(s, dust, rng, ctx, world, 30),
        // `:76199-76254` — the 171: the trail walk at dust 129.
        171 => trail_walk_burst(s, dust, rng, ctx, world, 129),
        // `:76255-76273` — the 117: 10× dust-26 defaults. The owner-gated
        // 2-shard spawn burst (`:76262-76272`) stays the spawn lane's.
        117 => {
            for _ in 0..10 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 26, 0.0, 0.0, 0, Color::default(), 1.0);
            }
        }
        // `:76282-76292` — the 166: 10× dust-76 defaults noGravity,
        // vel −= oldVel×0.25.
        166 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 76, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity -= s.old_vel * 0.25;
            }
        }
        // `:76369-76504` — the 99-family default arm (99/1013/727/1014/
        // 1021/1048): the dust type is the kind switch (1013→243, 727→40,
        // 1014→12, 1021→323, 1048→322, else 1); 30× that dust, a Next(2)
        // gate → scale×1.4. The per-dust `base.velocity *= 1.9` is a dead-
        // corpse mutation (the dust spawns at speed 0, so it feeds nothing
        // observable — recorded). The 1014/1057 item drops + the 1048
        // dirt delegate draw nothing here (the delegate is unported state).
        99 | 1013 | 727 | 1014 | 1021 | 1048 => {
            let dust_type = match s.kind {
                1013 => 243,
                727 => 40,
                1014 => 12,
                1021 => 323,
                1048 => 322,
                _ => 1,
            };
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 0, Color::default(), 1.0);
                if rng.next_max(2) == 0 {
                    dust.slot_mut(idx).scale *= 1.4;
                }
            }
        }
        // `:76452-76458` — the 1054: 20× dust-30 speed (0,−1) defaults.
        1054 => {
            for _ in 0..20 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 30, 0.0, -1.0, 0, Color::default(), 1.0);
            }
        }
        // `:76459-76470` — the 1055: 50× dust-192 at pos+(4,4) box (w−8)×
        // (h−8) speed vel×0.5 alpha 100 (100,100,100,100), scale×1.5
        // vel×2 noGravity.
        1055 => {
            for _ in 0..50 {
                let idx = dust.new_dust(rng, ctx, world, s.pos + Vec2::splat(4.0), s.w - 8, s.h - 8, 192, s.vel.x * 0.5, s.vel.y * 0.5, 100, Color::new(100, 100, 100, 100), 1.0);
                let d = dust.slot_mut(idx);
                d.scale *= 1.5;
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
        }
        // `:76505-76518` — the 1005: 10× dust-1 defaults, a Next(2) gate →
        // scale×1.1; the per-dust base.velocity×1.6 is a dead-corpse
        // mutation (recorded, the 99-family note).
        1005 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 1, 0.0, 0.0, 0, Color::default(), 1.0);
                if rng.next_max(2) == 0 {
                    dust.slot_mut(idx).scale *= 1.1;
                }
            }
        }
        // `:76579-76610` — the 772 geode: 6× dust-1 defaults (the dead
        // base.velocity×1.9 mutation); then 20 + 7 dust-NextFromList(86,
        // 87,88,89,90) Direct alpha 0 scale 0.7 noGravity vel×2.9 Y×0.8
        // fadeIn 1.1 (the last 7 also noLight). The owner-gated
        // DropGeodeGems loot (`:76606-76609`, helper `:80311-80322`): FOUR
        // draws (pick Next(7), stack Next(3,7), pick Next(6) from the list
        // minus the first pick, stack Next(3,7)) ONLY when
        // `owner == Main.myPlayer`; the two gem drops are returned as loot
        // (`s.owner_is_local`, A04-0034).
        772 => {
            for _ in 0..6 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 1, 0.0, 0.0, 0, Color::default(), 1.0);
            }
            for i in 0..27 {
                let dust_type = rng.next_from_slice(&[86, 87, 88, 89, 90]);
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 0, Color::default(), 0.7);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.9;
                d.velocity.y *= 0.8;
                d.fade_in = 1.1;
                if i >= 20 {
                    d.no_light = true;
                }
            }
            if s.owner_is_local {
                // A04-0034 / `Projectile.cs:76606-76609` + `DropGeodeGems`
                // `:80311-80322`: `list[Next(7)]`, `list.Remove`, `Next(3,7)`,
                // `list[Next(6)]`, `Next(3,7)` — the C# draw order.
                const GEMS: [u16; 7] = [181, 182, 180, 178, 179, 177, 999];
                let cx = s.pos.x + s.w as f32 * 0.5;
                let cy = s.pos.y + s.h as f32 * 0.5;
                let item = GEMS[rng.next_max(7) as usize];
                let stack = rng.next_range(3, 7);
                let rest: Vec<u16> = GEMS.iter().copied().filter(|&g| g != item).collect();
                let item2 = rest[rng.next_max(6) as usize];
                let stack2 = rng.next_range(3, 7);
                loot.push(DeathLoot { item, stack, x: cx, y: cy });
                loot.push(DeathLoot { item: item2, stack: stack2, x: cx, y: cy });
            }
        }
        // `:76611-76624` — the 763: 4× dust-40 defaults, a Next(2) gate →
        // scale×0.8, noGravity; the dead base.velocity×1.9 mutation.
        763 => {
            for _ in 0..4 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 40, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                if rng.next_max(2) == 0 {
                    d.scale *= 0.8;
                }
                d.no_gravity = true;
            }
        }
        // `:76706-76727` — the 723: 10× dust-88 Direct speed vel×0.1 alpha
        // 150 scale 1.2 noGravity X×2; the 3 gore-Direct rows
        // (`:76717-76722`, `Next(3)` SelectRandom(16,17,17) + kicks) are
        // `gore_death_arms`'s 723 arm (`projectile_gore_i::shadow_kill_gores`),
        // so this arm must not census them; the owner-gated `ai[2] == 1f`
        // Mana Cloak return (`:76723-76726`, item 4143) draws nothing and is
        // returned as loot (A04-0034).
        723 => {
            for _ in 0..10 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 88, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 1.2);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity.x *= 2.0;
            }
            // A04-0034 / `Projectile.cs:76723-76726` — `owner == Main.myPlayer
            // && ai[2] == 1f` → `RequestNewItem(..., Center, 4143)`.
            if s.owner_is_local && s.ai2 == 1.0 {
                loot.push(DeathLoot {
                    item: 4143,
                    stack: 1,
                    x: s.pos.x + s.w as f32 * 0.5,
                    y: s.pos.y + s.h as f32 * 0.5,
                });
            }
        }
        // `:76728-76762` — the 724/725/726/907/1133: 10× dust-58 (1133 →
        // 57) speed vel×0.1 alpha 150 scale 1.2 (907 → vel×0.75); the 3 gore
        // rows (`:76752-76760`, `Next(16,18)` type + kicks, 907 → vel×0.5)
        // are `gore_death_arms`'s 724/725/726/907/1133 arm
        // (`projectile_gore_i::falling_star_kill_gores`), not censused here.
        724 | 725 | 726 | 907 | 1133 => {
            let dust_type = if s.kind == 1133 { 57 } else { 58 };
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 1.2);
                if s.kind == 907 {
                    dust.slot_mut(idx).velocity *= 0.75;
                }
            }
        }
        // 1053 (LAVA_BOULDER): no arm — the dust body + 4-gore burst are
        // owned by the live-slot `boulder_kill` -> `lava_death_dust` /
        // `lava_death_gore` (`projectile.rs:37929-37958`,
        // `projectile_ai_boulder.rs:2468-2525`, `Projectile.cs:76405-76451`),
        // the d3 keep-one (`projectile_ai_boulder.rs` module doc :75-83).
        // The old arm here duplicated both and its 4-gore census double-fed
        // the live gore draws (c2018).
        // `:71901-71910` — the 1098/1123: 50× dust-306 Direct alpha 0
        // (100,210,255,127) defaults, vel×2 X×0.5.
        1098 | 1123 => {
            for _ in 0..50 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 306, 0.0, 0.0, 0, Color::new(100, 210, 255, 127), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.velocity.x *= 0.5;
            }
        }
        // `:72009-72061` — the 1020/1105: 15× dust-31 Direct alpha 100
        // Transparent scale 0.8 fadeIn 0 vel×0.5; 5 PAIRS dust-228 Direct
        // alpha 100 Transparent (scale 2.5 noGravity vel×2.5, then scale
        // 1.1 vel×2 noGravity); 3× dust-226 Direct alpha 100 Transparent
        // scale 1.1 vel×2 noGravity. The 2×2 corner gate (Next(5)==0 → one
        // gore-Direct, Next(61,64) type + kicks) is `gore_death_arms`'s
        // `1020 | 1105` arm (c18889) — no census here. The 1020
        // achievement/sound-stop draw nothing.
        1020 | 1105 => {
            for _ in 0..15 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::TRANSPARENT, 0.8);
                let d = dust.slot_mut(idx);
                d.fade_in = 0.0;
                d.velocity *= 0.5;
            }
            for _ in 0..5 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 228, 0.0, 0.0, 100, Color::TRANSPARENT, 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.5;
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 228, 0.0, 0.0, 100, Color::TRANSPARENT, 1.1);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
            for _ in 0..3 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 226, 0.0, 0.0, 100, Color::TRANSPARENT, 1.1);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
        }
        // `:72063-72085` — the 1085 broken mirror: oldVelocity×0.2 THEN
        // position −= oldVelocity (the dust reads the shifted box); 10×
        // dust-330 defaults vel −= oldVelocity; the 4 fixed gores 1394-1397
        // at Center vel −oldVelocity are `gore_death_arms`'s `1085` arm
        // (c18889) — no census here; the bad-luck buff (25200) is the pool's
        // death-hook write (`projectile.rs`, `kind == PRETTY_MIRROR`), not
        // this dust arm — the dust lane has no player access.
        1085 => {
            let old_vel = s.old_vel * 0.2;
            let pos = s.pos - old_vel;
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, 330, 0.0, 0.0, 0, Color::default(), 1.0);
                dust.slot_mut(idx).velocity -= old_vel;
            }
        }
        // `:72086-72114` — the 1080: 30× dust-329 at Center box 1×1
        // defaults, vel×0.8 Y×0.2 Y −= NextFloat×3; a Next(2) gate 0 →
        // noGravity scale NextFloat×0.6+0.6, else scale NextFloat×0.5+0.5.
        // The buff + active=false/return are unported state.
        1080 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, center, 1, 1, 329, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 0.8;
                d.velocity.y *= 0.2;
                d.velocity.y -= rng.next_float() * 3.0;
                if rng.next_max(2) == 0 {
                    d.no_gravity = true;
                    d.scale = rng.next_float() * 0.6 + 0.6;
                } else {
                    d.scale = rng.next_float() * 0.5 + 0.5;
                }
            }
        }
        // `:72218-72226` — the 1038: 4× dust-166 Perfect at Center +
        // NextVector2Circular(10,10)×scale, vel Zero, scale 1.5+NextFloat×
        // 0.25 noGravity.
        1038 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..4 {
                let pos = center + next_vector2_circular(rng, 10.0, 10.0) * s.scale;
                let idx = dust.new_dust_perfect(rng, ctx, world, pos, 166, Some(Vec2::ZERO), 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = 1.5 + rng.next_float() * 0.25;
                d.no_gravity = true;
            }
        }
        // `:72245-72253` — the 1036: 3× dust-5 Perfect at Center +
        // NextVector2Circular(4,4)×scale, vel Zero, scale 1.5 noGravity.
        1036 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..3 {
                let pos = center + next_vector2_circular(rng, 4.0, 4.0) * s.scale;
                let idx = dust.new_dust_perfect(rng, ctx, world, pos, 5, Some(Vec2::ZERO), 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = 1.5;
                d.no_gravity = true;
            }
        }
        // `:72254-72265` — the 756: a f32-step ring (num += 0.025, 40
        // iters) of dust-5 Perfect at Center + Circular(16,16)×scale +
        // vel.SafeNormalize(UnitY)×num×200×scale, vel = Circular(3,3),
        // Y −= 0.3, += baseVel×0.2, scale 1 alpha 100.
        756 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let dir = safe_normalize_unit_y(s.vel);
            let mut num = 0.0f32;
            while num < 1.0 {
                let pos = center + next_vector2_circular(rng, 16.0, 16.0) * s.scale + dir * num * 200.0 * s.scale;
                let vel = next_vector2_circular(rng, 3.0, 3.0);
                let idx = dust.new_dust_perfect(rng, ctx, world, pos, 5, Some(vel), 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity.y += -0.3;
                d.velocity += s.vel * 0.2;
                d.scale = 1.0;
                d.alpha = 100;
                num += 0.025;
            }
        }
        // `:72266-72277` — the 961: the 756 shape at dust-16, num += 0.25
        // (4 iters).
        961 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let dir = safe_normalize_unit_y(s.vel);
            let mut num = 0.0f32;
            while num < 1.0 {
                let pos = center + next_vector2_circular(rng, 16.0, 16.0) * s.scale + dir * num * 200.0 * s.scale;
                let vel = next_vector2_circular(rng, 3.0, 3.0);
                let idx = dust.new_dust_perfect(rng, ctx, world, pos, 16, Some(vel), 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity.y += -0.3;
                d.velocity += s.vel * 0.2;
                d.scale = 1.0;
                d.alpha = 100;
                num += 0.25;
            }
        }
        // `:75425-75485` — the gem bolts (121-126/597): the dust type is
        // kind−121+86 (597 → 262); dir = vel.SafeNormalize(Zero), zeroed
        // when |vel| < 1. 15× that dust speed dir alpha 50 scale 1.2
        // noGravity scale×1.25 vel×2.2 += dir×1.5 vel×= NextFloat. The
        // AoeExplosion feature (ai[0] bit 3) adds 30× more (noGravity =
        // Next(5)!=0, scale×=1+NextFloat, vel×4.2, the gravity ones
        // scale×0.6 fadeIn 0 noLight, vel×=NextFloat). The AoE DAMAGE half
        // (the 160/22 resizes + Damage) is `gem_bolt_aoe`'s — the dust
        // here reads the ORIGINAL box (the C# dust precedes the resize).
        121..=126 | 597 => {
            let dust_type = if s.kind == 597 { 262 } else { s.kind as i32 - 121 + 86 };
            let mut dir = safe_normalize(s.vel);
            if s.vel.length() < 1.0 {
                dir = Vec2::ZERO;
            }
            for _ in 0..15 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, dir.x, dir.y, 50, Color::default(), 1.2);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.scale *= 1.25;
                d.velocity *= 2.2;
                d.velocity += dir * 1.5;
                d.velocity *= rng.next_float();
            }
            if crate::projectile::GemStaffFeatures::from_ai(s.ai0).aoe_explosion() {
                for _ in 0..30 {
                    let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, dir.x, dir.y, 50, Color::default(), 1.2);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = rng.next_max(5) != 0;
                    d.scale *= 1.0 + rng.next_float();
                    d.velocity *= 4.2;
                    if !d.no_gravity {
                        d.scale *= 0.6;
                        d.fade_in = 0.0;
                        d.no_light = true;
                    }
                    d.velocity *= rng.next_float();
                }
            }
        }
        // `:77084-77098` — the 1115: num690 = Remap(ai[0],0,60,0,1), count
        // = 10+(int)(20×num690); count× dust-197 defaults vel×=1+num690×2
        // += baseVel×NextFloat×num690 noGravity.
        1115 => {
            let t = remap_f32(s.ai0, 0.0, 60.0, 0.0, 1.0);
            let count = 10 + (20.0 * t) as i32;
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 197, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.0 + t * 2.0;
                d.velocity += s.vel * rng.next_float() * t;
                d.no_gravity = true;
            }
        }
        // `:77108-77119` — the 379/377: 5× dust-171 alpha 100 defaults,
        // scale = Next(1,10)×0.1 noGravity fadeIn 1.5 vel×0.75.
        379 | 377 => {
            for _ in 0..5 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 171, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = rng.next_range(1, 10) as f32 * 0.1;
                d.no_gravity = true;
                d.fade_in = 1.5;
                d.velocity *= 0.75;
            }
        }
        // `:77341-77404` — the 281 bomb/dynamite: gated ai[0] != −3; TWO
        // leading gores 76/77 (each a Next(−20,21) X/Y velocity pair + the
        // kicks, fixed types); 20× dust-31 alpha 100 scale 1.5 vel×1.4;
        // 10 PAIRS dust-6 alpha 100 (scale 2.5 noGravity vel×5, then scale
        // 1.5 vel×3 GRAVITY); 4 corner gores Next(61,64) + kicks. The two
        // head gores 76/77 (`:77346-77351`) run BEFORE this dust (emitted
        // inline in the death hook ahead of the inline drain, c18903); the
        // corner gores (`:77369-77388`) are `gore_death_arms`'s 281 arm
        // (`corner_gores` 1.0), not censused here. The damage>0 128-resize +
        // Damage draw nothing and ride `ProjectilePool::bunny_kill_tail`'s
        // (`:77389-77402`).
        281 => {
            if s.ai0 != -3.0 {
                for _ in 0..20 {
                    let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                    dust.slot_mut(idx).velocity *= 1.4;
                }
                for _ in 0..10 {
                    let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.velocity *= 5.0;
                    let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                    dust.slot_mut(idx).velocity *= 3.0;
                }
            }
        }
        // `:77405-77462` — the 162: resize 64×64 centred BEFORE the dust;
        // 20× dust-31 alpha 100 scale 1.5 vel×2.5; 50× dust-6 alpha 100
        // scale 2.5 noGravity vel×= Next(50,151)×0.1; 10× dust-6 alpha 100
        // scale 1.5 vel×3 Y−− (GRAVITY); 4 corner gores (gore_death_arms's
        // 162 arm, mag 1.5). The 144-resize + Damage AFTER ride the 162 arm.
        162 => {
            let center = resize_center(s);
            let pos = center - Vec2::splat(32.0);
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, pos, 64, 64, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 2.5;
            }
            for _ in 0..50 {
                let idx = dust.new_dust(rng, ctx, world, pos, 64, 64, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= rng.next_range(50, 151) as f32 * 0.1;
            }
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, pos, 64, 64, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.velocity.y -= 1.0;
            }
        }
        // `:77463-77500` — the 240: the 281 dust shape on the ORIGINAL box
        // (20× dust-31 vel×1.4 + 10 pairs dust-6 + 4 corner gores); the
        // 96-resize + Damage AFTER stay unported.
        240 => {
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 1.4;
            }
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 5.0;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 3.0;
            }
            // MERGER DROP (346 §2c hunk 24): the 240 corner gores are g16's
            // kill240_corner_gores - live body carries the draws.
        }
        // `:77514-77526` — the 282: 10× dust-171 alpha 100 scale Next(1,10)
        // ×0.1 noGravity fadeIn 1.5 vel×0.75 (the 379 shape at count 10).
        282 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 171, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = rng.next_range(1, 10) as f32 * 0.1;
                d.no_gravity = true;
                d.fade_in = 1.5;
                d.velocity *= 0.75;
            }
        }
        // `:77695-77712` — the 660: Next(4,10)× dust-180 at Center 0×0
        // alpha 100 defaults, vel×1.6 Y−− += −baseVel×(NextFloat×2−1)×0.5,
        // scale 2 fadeIn 0.5 noGravity. HitTiles draws nothing here.
        660 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let count = rng.next_range(4, 10);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 180, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.6;
                d.velocity.y -= 1.0;
                d.velocity += -s.vel * (rng.next_float() * 2.0 - 1.0) * 0.5;
                d.scale = 2.0;
                d.fade_in = 0.5;
                d.no_gravity = true;
            }
        }
        // `:77755-77771` — the 638 moonlord bullet: Next(2,5)× dust-229 at
        // Center 0×0 alpha 100 defaults, vel×1.6 Y−−, position −= (4,4)
        // then Lerp(own, Center, 0.5), noGravity. (The moonlord module's
        // census skip of this draw is RECLAIMED here.)
        638 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let count = rng.next_range(2, 5);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 229, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.6;
                d.velocity.y -= 1.0;
                d.position -= Vec2::splat(4.0);
                d.position = lerp_vec(d.position, center, 0.5);
                d.no_gravity = true;
            }
        }
        // `:77832-77850` — the 411-414: dust type 9 (412/414 → 11, 413 →
        // 19); 5× that dust speed (0, vel.Y/2) defaults noGravity vel −=
        // baseVel×0.5.
        411..=414 => {
            let dust_type = match s.kind {
                412 | 414 => 11,
                413 => 19,
                _ => 9,
            };
            for _ in 0..5 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, s.vel.y / 2.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity -= s.vel * 0.5;
            }
        }
        // `:77909-77924` — the 583/584: 10× dust-4 alpha 100 scale 0.8,
        // colour (20,250,20,240) (583) / (250,20,120,240) (584).
        583 | 584 => {
            let color = if s.kind == 583 { Color::new(20, 250, 20, 240) } else { Color::new(250, 20, 120, 240) };
            for _ in 0..10 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 4, 0.0, 0.0, 100, color, 0.8);
            }
        }
        // `:77998-78035` — the 514: 10× dust-31 alpha 100 scale 1.3 vel×1.4;
        // 6 iterations of dust-6 alpha 100 (scale 2.1 noGravity vel×4.6,
        // then scale 1.3 vel×3.3 GRAVITY, then a Next(2)==0 gate → a third
        // dust-6 scale 1.1 vel×2.7 GRAVITY). The owner-gated `penetrate=-1`
        // + 112-resize + `ai[0]=2` + `Damage()` (`:78023-78034`) are
        // `projectile_ai_91_100::nail_kill`'s (called at the death hook,
        // c18890 — not unported).
        514 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.3);
                dust.slot_mut(idx).velocity *= 1.4;
            }
            for _ in 0..6 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.1);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 4.6;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.3);
                dust.slot_mut(idx).velocity *= 3.3;
                if rng.next_max(2) == 0 {
                    let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.1);
                    dust.slot_mut(idx).velocity *= 2.7;
                }
            }
        }
        // `:78741-78788` — the 69/70/621: 5× dust-13 defaults + 30× dust-
        // 33/52/266 speed (0,−2) scale 1.1, alpha 100 X×1.5 then vel×3.
        69 | 70 | 621 => {
            let dust_type = match s.kind {
                70 => 52,
                621 => 266,
                _ => 33,
            };
            for _ in 0..5 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 13, 0.0, 0.0, 0, Color::default(), 1.0);
            }
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, -2.0, 0, Color::default(), 1.1);
                let d = dust.slot_mut(idx);
                d.alpha = 100;
                d.velocity.x *= 1.5;
                d.velocity *= 3.0;
            }
        }
        // `:77726-77754` — the 712: Next(6,12)× dust-15 at Center 0×0 alpha
        // 100 defaults, vel×1.6 Y−− += −baseVel×(NextFloat×2−1)×0.5, scale
        // 1 fadeIn 1.5 noGravity colour (255,255,255,0)×0.3, vel×0.7,
        // position += vel×5. The 3 gore-Direct 1008 rows (`:77748-77753`)
        // are `gore_death_arms`'s `kill712_gores` (projectile.rs:37868-37874)
        // — live body carries the `NextFloatDirection` + kicks; no census
        // here (a08-032).
        712 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let count = rng.next_range(6, 12);
            for _ in 0..count {
                let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 15, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.6;
                d.velocity.y -= 1.0;
                d.velocity += -s.vel * (rng.next_float() * 2.0 - 1.0) * 0.5;
                d.scale = 1.0;
                d.fade_in = 1.5;
                d.no_gravity = true;
                let m = crate::ui::color::mul([255, 255, 255, 0], 0.3);
                d.color = Color::new(m[0], m[1], m[2], m[3]);
                d.velocity *= 0.7;
                d.position += d.velocity * 5.0;
            }
        }
        // `:72278-72288` — the 962: 20× dust-16 Perfect at Center +
        // Circular(16,16)×scale, vel = Circular(2,2) += baseVel×0.1, scale
        // 1 alpha 100.
        962 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            for _ in 0..20 {
                let pos = center + next_vector2_circular(rng, 16.0, 16.0) * s.scale;
                let vel = next_vector2_circular(rng, 2.0, 2.0);
                let idx = dust.new_dust_perfect(rng, ctx, world, pos, 16, Some(vel), 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity += s.vel * 0.1;
                d.scale = 1.0;
                d.alpha = 100;
            }
        }
        // `:78900-78931` — the 370/371: 5× dust-13 defaults + 30 gore rows
        // (draws-only): each a Next(−10,11) X/Y direction pair, the
        // Next(4,9) speed, then the 370's Next(40,141) scale / the 371's
        // Next(435,438) type argument before its Next(20,100) scale, then
        // the NewGore kicks. The 370's type 331 is fixed (no draw). The 30
        // gores are `gore_death_arms`'s `370 | 371` arm (`duck_gores`) - no
        // census here (c18889).
        370 | 371 => {
            for _ in 0..5 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 13, 0.0, 0.0, 0, Color::default(), 1.0);
            }
        }
        // `:78571-78594` — the 1023 Dead Cells barrel: the ENTIRE body
        // (192×192 resize → `DeadCellsBarrelExplosion` particle → 8 gores →
        // 40× dust-31 Direct → Damage) is emitted inline by
        // `gore_death_arms`'s 1023 arm (`projectile.rs:60726-60753`), which
        // already resizes, runs `queue_orchestra(DEAD_CELLS_BARREL_EXPLOSION)`
        // and `barrel_gores`. This lane must emit NOTHING for 1023 (C0082:
        // the old arm re-ran the 126-draw particle body a second time and
        // drew the 40 dust BEFORE the 8 gores and Damage). The 40-dust loop
        // is [`dead_cells_barrel_dust_inline`], to run between `barrel_gores`
        // and the owner-gated Damage.
        1023 => {}
        // `:78596-78655` — the 312: resize 22×22 centred BEFORE the dust;
        // 30× dust-31 alpha 100 scale 1.5 vel×1.4; 20 PAIRS dust-6 alpha
        // 100 (scale 3.5 noGravity vel×7, then scale 1.5 vel×3 GRAVITY).
        // The 2×4 corner gores (`:78621-78648`) are `gore_death_arms`'s
        // `kill312_gores` (projectile.rs:37914-37921, 22 resize first;
        // scale-then-signs order) — no census here. The 128-resize +
        // Damage AFTER stay unported (a08-032).
        312 => {
            let center = resize_center(s);
            let pos = center - Vec2::splat(11.0);
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, pos, 22, 22, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 1.4;
            }
            for _ in 0..20 {
                let idx = dust.new_dust(rng, ctx, world, pos, 22, 22, 6, 0.0, 0.0, 100, Color::default(), 3.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 7.0;
                let idx = dust.new_dust(rng, ctx, world, pos, 22, 22, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 3.0;
            }
        }
        // `:78932-78949` — the 936: 20 PAIRS dust-4 alpha 150, each a
        // hslToRgb(0.7+0.2×NextFloat, 1, 0.7/0.5) colour A/=2; the first
        // vel×1.5 (gravity), the second scale 1.8 vel×3 noGravity.
        936 => {
            for _ in 0..20 {
                let h = 0.7 + 0.2 * rng.next_float();
                let c = crate::ui::color::hsl_to_rgb(h as f64, 1.0, 0.7, 255);
                let color = Color::new(c[0], c[1], c[2], c[3] / 2);
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 4, 0.0, 0.0, 150, color, 1.0);
                dust.slot_mut(idx).velocity *= 1.5;
                let h = 0.7 + 0.2 * rng.next_float();
                let c = crate::ui::color::hsl_to_rgb(h as f64, 1.0, 0.5, 255);
                let color = Color::new(c[0], c[1], c[2], c[3] / 2);
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 4, 0.0, 0.0, 150, color, 1.8);
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.no_gravity = true;
            }
        }
        // `:76519-76578` — the 1078 meteor: a Next(16)==0 loot gate (→ a
        // Next(2,7) stack draw) under `Main.netMode != 1`, returning item 116
        // (A04-0034); a Next(1,4) sound-count (no draws);
        // 6× dust-31 alpha 100 scale 1.5; the !wet-gated 24 pairs dust-6 +
        // 4 SelectRandom fan. The 192×scale + 64 resize, the owner-gated
        // Damage and the 3 circular-scatter gores (`:76536-76540`,
        // `:76569-76577`) are `gore_death_arms`'s 1078 arm
        // (`kill1078_gores`) — no census here (c18896-c18900).
        1078 => {
            if s.net_mode != 1 && rng.next_max(16) == 0 {
                let stack = rng.next_range(2, 7);
                loot.push(DeathLoot {
                    item: 116,
                    stack,
                    x: s.pos.x + s.w as f32 * 0.5,
                    y: s.pos.y + s.h as f32 * 0.5,
                });
            }
            let _ = rng.next_range(1, 4); // the tracked-sound count
            // `:76530-76536`: the inline 192×scale resize runs through integer
            // halves, then `Resize(64, 64)` re-centres on `Entity.Center`
            // (float), leaving the `192*scale / 2` fractional remainder.
            let w192 = (192.0 * s.scale) as i32;
            let mid_frac = w192 as f32 * 0.5 - (w192 / 2) as f32;
            let pos = resize_center(s) + Vec2::splat(mid_frac) - Vec2::splat(32.0);
            for _ in 0..6 {
                dust.new_dust(rng, ctx, world, pos, 64, 64, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            }
            if !s.wet {
                for _ in 0..24 {
                    let idx = dust.new_dust(rng, ctx, world, pos, 64, 64, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.velocity *= 3.0;
                    let idx = dust.new_dust(rng, ctx, world, pos, 64, 64, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                    let d = dust.slot_mut(idx);
                    d.velocity *= 2.0;
                    d.no_gravity = true;
                }
                for _ in 0..4 {
                    let dust_type = rng.next_from_slice(&[6, 259, 158]);
                    let idx = dust.new_dust(rng, ctx, world, pos, 64, 64, dust_type, 2.5 * s.direction as f32, -2.5, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.alpha = 200;
                    d.velocity *= 2.4;
                    d.scale += rng.next_float();
                }
            }
        }
        // `:77120-77140` — the 80: gated ai[0] >= 0, 10× dust-67 defaults.
        // The KillTile(127) is unported state (no draws).
        80 => {
            if s.ai0 >= 0.0 {
                for _ in 0..10 {
                    dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 67, 0.0, 0.0, 0, Color::default(), 1.0);
                }
            }
        }
        // `:77187-77202` — the 474/172: 20× dust-26 scale 0.9 (474) /
        // dust-135 alpha 100 (172) defaults.
        474 => {
            for _ in 0..20 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 26, 0.0, 0.0, 0, Color::default(), 0.9);
            }
        }
        172 => {
            for _ in 0..20 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 135, 0.0, 0.0, 100, Color::default(), 1.0);
            }
        }
        // `:77273-77340` — the 9/503 else-branch: 10× (503 → 40, vel/=2)
        // dust-58 speed vel×0.1 alpha 150 scale 1.2; the 3× (503 → 2) gores
        // (`:77319-77326`) are `gore_death_arms`'s STARFURY / 503 rows
        // (`kill9_503_gores`, which draws Next(16,18) then overrides 503 to
        // 16) — the live gore body carries the draws, no census here.
        9 | 503 => {
            let count = if s.kind == 503 { 40 } else { 10 };
            let vel = if s.kind == 503 { s.vel / 2.0 } else { s.vel };
            for _ in 0..count {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 58, vel.x * 0.1, vel.y * 0.1, 150, Color::default(), 1.2);
            }
        }
        // `:77276-77304` — the 12 sparkle ring: 7× dust-58 speed vel×0.1
        // alpha 150 scale 0.8; a num+=0.125 ring (8) of dust-278 Perfect
        // CornflowerBlue (tenth-anniversary → HotPink A/=2) + a num+=0.25
        // ring (4) Gold; the screen-gated 7-gore loop (`:77296-77303`). The
        // `damage < 100` extra burst (10 dust-57 + 3 gores, `:77328-77337`)
        // is dead code in C#: it sits inside the `else` of
        // `if (type == 12 || type == 955)` (`:77276-77305`), which only runs
        // for 9/503, so `type == 12` there is always false — not ported
        // (the only live type-12 spawn also passes damage 1000, `:54042`).
        // `docs/ANALYSIS.md:93376-93381` (the Batch-26 12 row + its witness
        // list) still claims this gate is wired (stale doc, cross-file fix
        // owed).
        12 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let anniversary = world.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
            let mut ring_color = Color::new(100, 149, 237, 255);
            if anniversary {
                ring_color = Color::new(255, 105, 180, 255);
                ring_color.a /= 2;
            }
            for _ in 0..7 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 58, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 0.8);
            }
            let tau = std::f32::consts::PI * 2.0;
            let mut num = 0.0f32;
            while num < 1.0 {
                let angle = num * tau + rng.next_float() * 0.5;
                let vel = rotated_by(Vec2::Y, angle) * (4.0 + rng.next_float() * 4.0);
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 278, Some(vel), 150, ring_color, 1.0);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.125;
            }
            let mut num = 0.0f32;
            while num < 1.0 {
                let angle = num * tau + rng.next_float() * 0.5;
                let vel = rotated_by(Vec2::Y, angle) * (2.0 + rng.next_float() * 3.0);
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 278, Some(vel), 150, Color::new(255, 215, 0, 255), 1.0);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.25;
            }
            // `:77296-77303` — the screen-gated 7 star gores are
            // `gore_death_arms`'s NATURAL_FALLING_STAR arm (`kill12_star_gores`,
            // gated on `trail_on_screen`: the same int-truncated padded-screen
            // `CenteredRectangle(screenPosition + size/2, size + 400)` test) —
            // the live gore body carries the 4-draw ×7 block, no census here.
            // (The C# `damage < 100` block (`:77328-77337`) is dead: it sits
            // inside the `else` of `if (type == 12 || type == 955)`
            // (`:77276-77305`; 9/503 only), so `type == 12` never holds
            // there — and the only live type-12 spawn passes damage 1000,
            // `:54042`.)
            // A04-0034 / `Projectile.cs:79355-79358` — the Falling Star item 75
            // drop (`Kill_ExplodeTiles`: owner == myPlayer, !noDropItem,
            // damage > 500, !remixWorld).
            if s.owner_is_local
                && !s.no_drop_item
                && s.damage > 500
                && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
            {
                loot.push(DeathLoot { item: 75, stack: 1, x: center.x, y: center.y });
            }
        }
        // `:77527-77594` — the 283 VenomBullet: THREE 10-dust-171 loops
        // alpha 100 scale Next(1,10)×0.1 noGravity fadeIn 1.5; loop 1
        // vel×0.75, loop 2 vel×0.75 += oldVel×0.5×NextFloat, loop 3 vel×1.5
        // += oldVel×1.5×NextFloat. The debuff-spread Damage is
        // `venom_burst_spread`'s (the i18 hook); the dust here is the
        // reclaimed visual layer (the module's dust-skip).
        283 => {
            for loop_idx in 0..3 {
                for _ in 0..10 {
                    let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 171, 0.0, 0.0, 100, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.scale = rng.next_range(1, 10) as f32 * 0.1;
                    d.no_gravity = true;
                    d.fade_in = 1.5;
                    if loop_idx == 2 {
                        d.velocity *= 1.5;
                        d.velocity += s.old_vel * 1.5 * rng.next_float();
                    } else {
                        d.velocity *= 0.75;
                        if loop_idx == 1 {
                            d.velocity += s.old_vel * 0.5 * rng.next_float();
                        }
                    }
                }
            }
        }
        // `:77596-77624` — the 284 PartyBullet: 10× confetti dust
        // Next(139,143) speed −vel×0.3 scale 1.2 + the X/Y nudge ladder +
        // scale×=1+Next(−30,31)×0.01. The 5-gore confetti row
        // (`:77611-77623`) is `gore_death_arms`'s `kill284_confetti`
        // (projectile.rs:37850-37856: type Next(276,283) + the ladder) —
        // live body carries the draws; no census here (a08-032).
        284 => {
            for _ in 0..10 {
                let dust_type = rng.next_range(139, 143);
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, -s.vel.x * 0.3, -s.vel.y * 0.3, 0, Color::default(), 1.2);
                let d = dust.slot_mut(idx);
                d.velocity.x += rng.next_range(-50, 51) as f32 * 0.01;
                d.velocity.y += rng.next_range(-50, 51) as f32 * 0.01;
                d.velocity.x *= 1.0 + rng.next_range(-50, 51) as f32 * 0.01;
                d.velocity.y *= 1.0 + rng.next_range(-50, 51) as f32 * 0.01;
                d.velocity.x += rng.next_range(-50, 51) as f32 * 0.05;
                d.velocity.y += rng.next_range(-50, 51) as f32 * 0.05;
                d.scale *= 1.0 + rng.next_range(-30, 31) as f32 * 0.01;
            }
        }
        // `:77625-77661` — the 286 ExplodingBullet: 7× dust-31 alpha 100
        // scale 1.5; 3 PAIRS dust-6 alpha 100 (scale 2.5 noGravity vel×3,
        // then scale 1.5 vel×2 GRAVITY). The ONE gore at pos−(10,10)
        // (`:77642-77646`: Next(61,64) + kicks + the Next(−10,11)×0.05
        // nudges) is `gore_death_arms`'s `kill286_gore`
        // (projectile.rs:37859-37865) — no census here. The AoE Damage is
        // `exploding_bullet_burst`'s (a08-032).
        286 => {
            for _ in 0..7 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            }
            for _ in 0..3 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 2.0;
            }
        }
        // `:77959-77997` — the 41 Hellfire: 10× dust-31 alpha 100 scale
        // 1.5; 5 PAIRS dust-6 alpha 100 (scale 2.5 noGravity vel×3, then
        // scale 1.5 vel×2 GRAVITY). The TWO gores (`:77976-77985`:
        // Next(61,64) + kicks + the Next(−10,11)×0.1 nudges) are
        // `gore_death_arms`'s `kill41_gores` (projectile.rs:37877-37883) —
        // no census here. The resize + Damage is `hellfire_kill_resize`'s;
        // the dust reclaimed (a08-032).
        41 => {
            for _ in 0..10 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            }
            for _ in 0..5 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 2.0;
            }
        }
        // `:77276-77304` — the 955: the 12 sparkle ring WITHOUT the
        // damage<100 extra burst (7 dust-58 + 8 CornflowerBlue/HotPink +
        // 4 Gold dust-278 + the screen-gated 7 gores).
        955 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let anniversary = world.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
            let mut ring_color = Color::new(100, 149, 237, 255);
            if anniversary {
                ring_color = Color::new(255, 105, 180, 255);
                ring_color.a /= 2;
            }
            for _ in 0..7 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 58, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 0.8);
            }
            let tau = std::f32::consts::PI * 2.0;
            let mut num = 0.0f32;
            while num < 1.0 {
                let angle = num * tau + rng.next_float() * 0.5;
                let vel = rotated_by(Vec2::Y, angle) * (4.0 + rng.next_float() * 4.0);
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 278, Some(vel), 150, ring_color, 1.0);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.125;
            }
            let mut num = 0.0f32;
            while num < 1.0 {
                let angle = num * tau + rng.next_float() * 0.5;
                let vel = rotated_by(Vec2::Y, angle) * (2.0 + rng.next_float() * 3.0);
                let idx = dust.new_dust_perfect(rng, ctx, world, center, 278, Some(vel), 150, Color::new(255, 215, 0, 255), 1.0);
                dust.slot_mut(idx).no_gravity = true;
                num += 0.25;
            }
            // MERGER DROP (346 §2c hunk 29): the 955 star gores are g16's
            // kill12_star_gores (screen-gated) - live body carries the
            // NextFloat+Next(8)+kicks ×7.
        }
        // `:72227-72244` — the 1116: num37 = Remap(alpha,0,255,1,0); 4×
        // dust-306 Perfect at Center+Circular(10,10)×scale vel Zero, scale
        // 1.5+NextFloat×0.25 noGravity colour (50,170,255) vel=baseVel×0.4
        // scale×=num37; then a CloneDust (colour White, scale×0.3).
        1116 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let fade = remap_f32(s.alpha as f32, 0.0, 255.0, 1.0, 0.0);
            for _ in 0..4 {
                let pos = center + next_vector2_circular(rng, 10.0, 10.0) * s.scale;
                let idx = dust.new_dust_perfect(rng, ctx, world, pos, 306, Some(Vec2::ZERO), 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.scale = 1.5 + rng.next_float() * 0.25;
                d.no_gravity = true;
                d.color = Color::new(50, 170, 255, 255);
                d.velocity = s.vel * 0.4;
                d.scale *= fade;
                let clone = dust.clone_dust(rng, ctx, world, idx);
                let c = dust.slot_mut(clone);
                c.color = Color::WHITE;
                c.scale *= 0.3;
            }
        }
        // `:78657-78680` — the 246 molotov: 10× dust-31 alpha 100 scale
        // 1.5 vel×0.9; 5 PAIRS dust-6 alpha 100 (scale 2.5 noGravity vel×3,
        // then scale 1.5 vel×2 GRAVITY). The ONE gore (`:78676-78680`:
        // Next(61,64) + kicks + the Next(−1,2) X/Y nudges) is
        // `child_spawn_kill`'s `projectile_gore_l::kill246_gore`
        // (projectile.rs:36281-36291) — no census here. The 150-resize +
        // Damage + the owner-gated 249 spawn burst (`:78681-78706`) stay
        // unported / the spawn lane's (a08-033).
        246 => {
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 0.9;
            }
            for _ in 0..5 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 3.0;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 2.0;
            }
        }
        // `:78708-78740` — the 249 greek fire: 7× dust-31 alpha 100 scale
        // 1.5 vel×0.8; 2 PAIRS dust-6 alpha 100 (scale 2.5 noGravity
        // vel×2.5, then scale 1.5 vel×1.5 GRAVITY). The ONE gore
        // (`:78727-78731`: Next(61,64) + kicks + the Next(−1,2) nudges) is
        // `child_spawn_kill`'s `projectile_gore_l::kill249_gore`
        // (projectile.rs:36359-36368) — no census here. The 100-resize +
        // Damage unported (a08-033).
        249 => {
            for _ in 0..7 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 0.8;
            }
            for _ in 0..2 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.5;
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 1.5;
            }
        }
        // `:72333-72379` — the 931/1039 fairy-queen/constellation trail:
        // colour GetFairyQueenWeaponsColor (931, the dev-name switch through
        // `fairy_queen_dust_color`) / GetConstellationColor (1039); one head
        // NextFloat; walk the ring (break on ZERO), count Next(1,3) with the
        // 0.3/0.75 decrements, ramp Lerp(0.3,1,lerp); per dust a dust-267
        // colour vel×=NextFloat×0.8 noGravity scale 0.9+NextFloat×1.2
        // fadeIn NextFloat×1.2×ramp scale×=ramp + a CloneDust (scale/2,
        // fadeIn×0.85, White).
        931 | 1039 => {
            let color = fairy_queen_dust_color(s);
            let mut target = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let _ = rng.next_float(); // the head draw (`:72338`)
            let trail_len = s.trail_len.min(TRAIL_RING_CAP);
            let trail_len_f = trail_len as f32;
            for i in 0..trail_len {
                let ring = s.old_pos_ring[i];
                if ring == Vec2::ZERO {
                    break;
                }
                let mut count = rng.next_range(1, 3);
                let lerp = crate::projectile::get_lerp_value(trail_len_f, 0.0, i as f32);
                let ramp = lerp_f32(0.3, 1.0, lerp);
                if i as f32 >= trail_len_f * 0.3 {
                    count -= 1;
                }
                if i as f32 >= trail_len_f * 0.75 {
                    count -= 2;
                }
                let _ = safe_normalize(target - ring); // the discarded DirectionTo
                target = ring;
                for _ in 0..count.max(0) {
                    let idx = dust.new_dust(rng, ctx, world, ring, s.w, s.h, 267, 0.0, 0.0, 0, color, 1.0);
                    let d = dust.slot_mut(idx);
                    d.velocity *= rng.next_float() * 0.8;
                    d.no_gravity = true;
                    d.scale = 0.9 + rng.next_float() * 1.2;
                    d.fade_in = rng.next_float() * 1.2 * ramp;
                    d.scale *= ramp;
                    let clone = dust.clone_dust(rng, ctx, world, idx);
                    let cl = dust.slot_mut(clone);
                    cl.scale /= 2.0;
                    cl.fade_in *= 0.85;
                    cl.color = Color::WHITE;
                }
            }
        }
        // `:72380-72450` / `:72451-72528` — the 1047/79 rainbow trail-ring
        // (see `rainbow_trail_ring`). The 79's 128-resize + Damage +
        // restore precedes the dust (the box returns to original).
        1047 | 79 => rainbow_trail_ring(s, dust, rng, ctx, world),
        // `:72529-72622` — the 16: the 128-resize+Damage+restore; walk the
        // ring (oldPos.Length = 30, `TrailCacheLength[16]`), per entry colour
        // hsl(4/9+NextFloat×2/9,1,0.65), count Next(1,4), ramp
        // GetLerpValue(oldPos.Length,0,i), 0.3/0.75 decrements (×oldPos.Length);
        // per iteration a Next(3)==0 gate → dust-267 (scale NextFloat×0.8,
        // fadeIn NextFloat×1.2×ramp, vel+=dir×6, CloneDust fadeIn/2) ELSE
        // dust-15 Direct speed −vel×0.2 alpha 100 (a DISCARDED Next(2),
        // noGravity vel×2 += dir×9 scale×=ramp fadeIn (0.6+NextFloat×0.4)×
        // ramp noLight). Then 20 PAIRS dust-15 Direct (the first
        // vel=Circular(1,1)×1.5 scale 1.2+NextFloat×0.5 noLight += vel×0.01
        // position+=vel×Next(1,16); the second alpha 100 vel×1.2 noLight
        // += vel×0.01 scale×=0.8+NextFloat×0.2 position+=vel×Next(1,16)).
        16 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let trail_len = s.trail_len.min(TRAIL_RING_CAP);
            let trail_len_f = trail_len as f32;
            let mut target = center;
            for i in 0..trail_len {
                let ring = s.old_pos_ring[i];
                if ring == Vec2::ZERO {
                    break;
                }
                let h = 4.0 / 9.0 + rng.next_float() * (2.0 / 9.0);
                let c = crate::ui::color::hsl_to_rgb(h as f64, 1.0, 0.65, 255);
                let color = Color::new(c[0], c[1], c[2], c[3]);
                let mut count = rng.next_range(1, 4);
                let lerp = crate::projectile::get_lerp_value(trail_len_f, 0.0, i as f32);
                let ramp = lerp_f32(0.3, 1.0, lerp);
                if i as f32 >= trail_len_f * 0.3 {
                    count -= 1;
                }
                if i as f32 >= trail_len_f * 0.75 {
                    count -= 2;
                }
                let dir = safe_normalize(target - ring);
                target = ring;
                for _ in 0..count.max(0) {
                    if rng.next_max(3) == 0 {
                        let idx = dust.new_dust(rng, ctx, world, ring, s.w, s.h, 267, 0.0, 0.0, 0, color, 1.0);
                        let d = dust.slot_mut(idx);
                        d.velocity *= rng.next_float() * 0.8;
                        d.no_gravity = true;
                        d.scale = rng.next_float() * 0.8;
                        d.fade_in = rng.next_float() * 1.2 * ramp;
                        d.velocity += dir * 6.0;
                        d.scale *= ramp;
                        let clone = dust.clone_dust(rng, ctx, world, idx);
                        let cl = dust.slot_mut(clone);
                        cl.scale /= 2.0;
                        cl.fade_in /= 2.0;
                        cl.color = Color::WHITE;
                    } else {
                        let idx = dust.new_dust_direct(rng, ctx, world, ring, s.w, s.h, 15, -s.vel.x * 0.2, -s.vel.y * 0.2, 100, Color::default(), 1.0);
                        let d = dust.slot_mut(idx);
                        let _ = rng.next_max(2); // the discarded draw (`:72587`)
                        d.no_gravity = true;
                        d.velocity *= 2.0;
                        d.velocity += dir * 9.0;
                        d.scale *= ramp;
                        d.fade_in = (0.6 + rng.next_float() * 0.4) * ramp;
                        d.no_light = true;
                        d.no_light_emittance = true; // `:72596` noLightEmittance = (noLight = true)
                    }
                }
            }
            for _ in 0..20 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 15, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity = next_vector2_circular(rng, 1.0, 1.0) * 1.5;
                d.scale = 1.2 + rng.next_float() * 0.5;
                d.no_light = true;
                d.no_light_emittance = true; // `:72606`
                d.velocity += s.vel * 0.01;
                d.position += d.velocity * rng.next_range(1, 16) as f32;
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 15, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.2;
                d.no_light = true;
                d.no_light_emittance = true; // `:72614`
                d.velocity += s.vel * 0.01;
                d.scale *= 0.8 + rng.next_float() * 0.2;
                d.position += d.velocity * rng.next_range(1, 16) as f32;
            }
        }
        // `:72623-72715` — the 34: the 96-resize+Damage+restore; walk the
        // ring (oldPos.Length = 30, `TrailCacheLength[34]`), per entry colour
        // hsl(NextFloat×1/9,1,0.5), count Next(1,5), ramp
        // GetLerpValue(oldPos.Length,0,i), 0.3/0.75 decrements (×oldPos.Length);
        // per iteration a Next(3)==0 gate → dust-267 (scale NextFloat×1,
        // fadeIn NextFloat×2, vel+=dir×8, CloneDust fadeIn/2) ELSE dust-6
        // Direct speed −vel×0.2 alpha 100 (a Next(2)==0 → noGravity scale×2.5,
        // vel×2 += dir×6 scale×=ramp noLight). Then 20 PAIRS dust-6 Direct
        // speed −vel×0.2 alpha 100 (the first noGravity vel=Circular(1,1)×6
        // scale 1.6 fadeIn 1.3+NextFloat noLight += vel×0.1; the second
        // vel×2 noLight += vel×0.1).
        34 => {
            let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let trail_len = s.trail_len.min(TRAIL_RING_CAP);
            let trail_len_f = trail_len as f32;
            let mut target = center;
            for i in 0..trail_len {
                let ring = s.old_pos_ring[i];
                if ring == Vec2::ZERO {
                    break;
                }
                let h = rng.next_float() * (1.0 / 9.0);
                let c = crate::ui::color::hsl_to_rgb(h as f64, 1.0, 0.5, 255);
                let color = Color::new(c[0], c[1], c[2], c[3]);
                let mut count = rng.next_range(1, 5);
                let lerp = crate::projectile::get_lerp_value(trail_len_f, 0.0, i as f32);
                let ramp = lerp_f32(0.3, 1.0, lerp);
                if i as f32 >= trail_len_f * 0.3 {
                    count -= 1;
                }
                if i as f32 >= trail_len_f * 0.75 {
                    count -= 2;
                }
                let dir = safe_normalize(target - ring);
                target = ring;
                for _ in 0..count.max(0) {
                    if rng.next_max(3) == 0 {
                        let idx = dust.new_dust(rng, ctx, world, ring, s.w, s.h, 267, 0.0, 0.0, 0, color, 1.0);
                        let d = dust.slot_mut(idx);
                        d.velocity *= rng.next_float() * 0.8;
                        d.no_gravity = true;
                        d.scale = rng.next_float();
                        d.fade_in = rng.next_float() * 2.0;
                        d.velocity += dir * 8.0;
                        d.scale *= ramp;
                        let clone = dust.clone_dust(rng, ctx, world, idx);
                        let cl = dust.slot_mut(clone);
                        cl.scale /= 2.0;
                        cl.fade_in /= 2.0;
                        cl.color = Color::WHITE;
                    } else {
                        let idx = dust.new_dust_direct(rng, ctx, world, ring, s.w, s.h, 6, -s.vel.x * 0.2, -s.vel.y * 0.2, 100, Color::default(), 1.0);
                        let d = dust.slot_mut(idx);
                        if rng.next_max(2) == 0 {
                            d.no_gravity = true;
                            d.scale *= 2.5;
                        }
                        d.velocity *= 2.0;
                        d.velocity += dir * 6.0;
                        d.scale *= ramp;
                        d.no_light = true;
                        d.no_light_emittance = true; // `:72694` noLightEmittance = (noLight = true)
                    }
                }
            }
            for _ in 0..20 {
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 6, -s.vel.x * 0.2, -s.vel.y * 0.2, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity = next_vector2_circular(rng, 1.0, 1.0) * 6.0;
                d.scale = 1.6;
                d.fade_in = 1.3 + rng.next_float();
                d.no_light = true;
                d.no_light_emittance = true; // `:72705`
                d.velocity += s.vel * 0.1;
                let idx = dust.new_dust_direct(rng, ctx, world, s.pos, s.w, s.h, 6, -s.vel.x * 0.2, -s.vel.y * 0.2, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_light = true;
                d.no_light_emittance = true; // `:72711`
                d.velocity += s.vel * 0.1;
            }
        }
        // `:72912-73017` — the 711 DD2 dark-mage flame trail (oldPos.Length =
        // 20, `TrailCacheLength[711]`; `TrailingMode[711] = 2`): loop 1 over
        // i < oldPos.Length/2 step 2 (0,2,4,6,8), 2 dust each of
        // SelectRandom(6,55,158) speed (direction,−2.5) alpha 200 vel×2.4
        // scale+=NextFloat−0.5, type 55 → Lerp((128,0,180,128),Gold,NextFloat),
        // noLight. Loop 2 over i = 10..oldPos.Length step 2 (10,12,14,16,18):
        // 2 iterations per index, each a Next(3)!=0 gate → dust-55 alpha 120
        // vel×2.4 scale+=NextFloat×0.7−0.5 Lerp(Purple,Black,NextFloat)
        // noLight. Loop 3 over i = 5..oldPos.Length: a Next(3)!=0 gate → 1
        // dust-55 alpha 80 vel×0.3 += vel×0.5 scale+=NextFloat×0.7−0.5
        // Lerp(Purple,Black,NextFloat) noLight. Then 20× Next(3)!=0 →
        // dust-228 noGravity scale 1.25+NextFloat fadeIn 1.5 vel×6 noLight;
        // 20× Next(3)!=0 → dust-55 the same + colour (0,0,220,128). The
        // owner-gated 140-resize + Damage unported. NOTE: no break-on-ZERO —
        // a ZERO entry spawns at (0,0) (the ring shift needs
        // `trailing_mode(711) == 2`).
        711 => {
            let trail_len = s.trail_len.min(TRAIL_RING_CAP);
            for i in (0..trail_len / 2).step_by(2) {
                let ring = s.old_pos_ring[i];
                let pos = Vec2::new(ring.x as i32 as f32, ring.y as i32 as f32);
                for _ in 0..2 {
                    let dust_type = rng.next_from_slice(&[6, 55, 158]);
                    let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, dust_type, s.direction as f32, -2.5, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.alpha = 200;
                    d.velocity *= 2.4;
                    d.scale += rng.next_float();
                    d.scale -= 0.5;
                    if d.dust_type == 55 {
                        d.color = lerp_color(Color::new(128, 0, 180, 128), Color::new(255, 215, 0, 255), rng.next_float());
                    }
                    d.no_light = true;
                }
            }
            for i in (10..trail_len).step_by(2) {
                let ring = s.old_pos_ring[i];
                let pos = Vec2::new(ring.x as i32 as f32, ring.y as i32 as f32);
                for _ in 0..2 {
                    if rng.next_max(3) != 0 {
                        let dust_type = rng.next_from_slice(&[55]);
                        let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, dust_type, s.direction as f32, -2.5, 0, Color::default(), 1.0);
                        let d = dust.slot_mut(idx);
                        d.alpha = 120;
                        d.velocity *= 2.4;
                        d.scale += rng.next_float() * 0.7;
                        d.scale -= 0.5;
                        if d.dust_type == 55 {
                            d.color = lerp_color(Color::new(128, 0, 128, 255), Color::new(0, 0, 0, 255), rng.next_float());
                        }
                        d.no_light = true;
                    }
                }
            }
            for i in 5..trail_len {
                let ring = s.old_pos_ring[i];
                let pos = Vec2::new(ring.x as i32 as f32, ring.y as i32 as f32);
                if rng.next_max(3) != 0 {
                    let dust_type = rng.next_from_slice(&[55]);
                    let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, dust_type, s.direction as f32, -2.5, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.alpha = 80;
                    d.velocity *= 0.3;
                    d.velocity += s.vel * 0.5;
                    d.scale += rng.next_float() * 0.7;
                    d.scale -= 0.5;
                    if d.dust_type == 55 {
                        d.color = lerp_color(Color::new(128, 0, 128, 255), Color::new(0, 0, 0, 255), rng.next_float());
                    }
                    d.no_light = true;
                }
            }
            for _ in 0..20 {
                if rng.next_max(3) != 0 {
                    let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 228, 0.0, 0.0, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale = 1.25 + rng.next_float();
                    d.fade_in = 1.5;
                    d.velocity *= 6.0;
                    d.no_light = true;
                }
            }
            for _ in 0..20 {
                if rng.next_max(3) != 0 {
                    let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 55, 0.0, 0.0, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale = 1.25 + rng.next_float();
                    d.fade_in = 1.5;
                    d.velocity *= 6.0;
                    d.no_light = true;
                    d.color = Color::new(0, 0, 220, 128);
                }
            }
        }
        // `:73408-73430` — the 636: loop over oldPos[0,3] (i<6 step 3), 5
        // dust each of SelectRandom(6,259,158) speed (2.5×direction,−2.5)
        // alpha 200 vel×2.4 scale+=NextFloat. The owner-gated 953 spawn
        // (`:73426-73429`, a NextFloat scale) stays the spawn lane's.
        636 => {
            for i in (0..6).step_by(3) {
                let ring = s.old_pos_ring[i];
                let pos = Vec2::new(ring.x as i32 as f32, ring.y as i32 as f32);
                for _ in 0..5 {
                    let dust_type = rng.next_from_slice(&[6, 259, 158]);
                    let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, dust_type, 2.5 * s.direction as f32, -2.5, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.alpha = 200;
                    d.velocity *= 2.4;
                    d.scale += rng.next_float();
                }
            }
        }
        // `:74118-74200` — the 686 Betsy fireball (oldPos.Length = 20,
        // `TrailCacheLength[686]`): loop 1 over i < oldPos.Length/2 step 2
        // (0,2,4,6,8), 3 dust each of SelectRandom(6,55,158) speed
        // (direction,−2.5) alpha 200 vel×2.4 scale+=NextFloat−0.5, type 55 →
        // Lerp(Red,Gold,NextFloat) noLight. Loop 2 over i =
        // 10..oldPos.Length step 2 (10,12,14,16,18): 2 dust-55 each (NO
        // Next(3) gate) alpha 120 vel×2.4 scale+=NextFloat×0.7−0.5
        // Lerp(Purple,Black,NextFloat) noLight. Loop 3 over i =
        // 5..oldPos.Length: 1 dust-55 alpha 80 vel×0.3 += vel×0.5
        // scale+=NextFloat×0.7−0.5 Lerp(Purple,Black,NextFloat) noLight (NO
        // Next(3) gate, unlike the 711). Then 30× dust-228 noGravity scale
        // 1.25+NextFloat fadeIn 1.5 vel×6 noLight (no gate).
        686 => {
            let trail_len = s.trail_len.min(TRAIL_RING_CAP);
            for i in (0..trail_len / 2).step_by(2) {
                let ring = s.old_pos_ring[i];
                let pos = Vec2::new(ring.x as i32 as f32, ring.y as i32 as f32);
                for _ in 0..3 {
                    let dust_type = rng.next_from_slice(&[6, 55, 158]);
                    let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, dust_type, s.direction as f32, -2.5, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.alpha = 200;
                    d.velocity *= 2.4;
                    d.scale += rng.next_float();
                    d.scale -= 0.5;
                    if d.dust_type == 55 {
                        d.color = lerp_color(Color::new(255, 0, 0, 255), Color::new(255, 215, 0, 255), rng.next_float());
                    }
                    d.no_light = true;
                }
            }
            for i in (10..trail_len).step_by(2) {
                let ring = s.old_pos_ring[i];
                let pos = Vec2::new(ring.x as i32 as f32, ring.y as i32 as f32);
                for _ in 0..2 {
                    let dust_type = rng.next_from_slice(&[55]);
                    let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, dust_type, s.direction as f32, -2.5, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.alpha = 120;
                    d.velocity *= 2.4;
                    d.scale += rng.next_float() * 0.7;
                    d.scale -= 0.5;
                    if d.dust_type == 55 {
                        d.color = lerp_color(Color::new(128, 0, 128, 255), Color::new(0, 0, 0, 255), rng.next_float());
                    }
                    d.no_light = true;
                }
            }
            for i in 5..trail_len {
                let ring = s.old_pos_ring[i];
                let pos = Vec2::new(ring.x as i32 as f32, ring.y as i32 as f32);
                let dust_type = rng.next_from_slice(&[55]);
                let idx = dust.new_dust(rng, ctx, world, pos, s.w, s.h, dust_type, s.direction as f32, -2.5, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.alpha = 80;
                d.velocity *= 0.3;
                d.velocity += s.vel * 0.5;
                d.scale += rng.next_float() * 0.7;
                d.scale -= 0.5;
                if d.dust_type == 55 {
                    d.color = lerp_color(Color::new(128, 0, 128, 255), Color::new(0, 0, 0, 255), rng.next_float());
                }
                d.no_light = true;
            }
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 228, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.scale = 1.25 + rng.next_float();
                d.fade_in = 1.5;
                d.velocity *= 6.0;
                d.no_light = true;
            }
        }
        // `:75094-75106` — the 502: walk `0..oldPos.Length` (25 —
        // `TrailCacheLength[502] = 25`, `ProjectileID.cs:387`, resolved to
        // `s.trail_len`), skip ZERO (no break), per non-ZERO entry a dust-66
        // at ring+Size/2 box 0×0 alpha 150 Transparent scale 0.7, colour
        // hsl(NextFloat,1,0.5) noGravity.
        502 => {
            let size_half = Vec2::new(s.w as f32 * 0.5, s.h as f32 * 0.5);
            let trail_len = s.trail_len.min(TRAIL_RING_CAP);
            for i in 0..trail_len {
                let ring = s.old_pos_ring[i];
                if ring != Vec2::ZERO {
                    let idx = dust.new_dust(rng, ctx, world, ring + size_half, 0, 0, 66, 0.0, 0.0, 150, Color::TRANSPARENT, 0.7);
                    let d = dust.slot_mut(idx);
                    let c = crate::ui::color::hsl_to_rgb(rng.next_float() as f64, 1.0, 0.5, 255);
                    d.color = Color::new(c[0], c[1], c[2], c[3]);
                    d.no_gravity = true;
                }
            }
        }
        // `:72289-72332` — the 932 fairy-queen weapon: colour
        // GetFairyQueenWeaponsColor (the dev-name switch through
        // `fairy_queen_dust_color`); one head NextFloat; a 10-step trail
        // at pos − vel×step (NOT the oldPos ring), count Next(1,3) with the
        // 0.3/0.75 decrements, ramp Lerp(0.3,1,GetLerpValue(10,0,step));
        // per dust a dust-267 colour vel×=NextFloat×0.8 noGravity scale
        // 0.9+NextFloat×1.2 fadeIn NextFloat×1.2×ramp scale×=ramp + a
        // CloneDust (scale/2, fadeIn×0.85, White). The i16 census
        // (`fairy_queen_death_draws`) is DEDUPED onto this arm — the hook
        // no longer rolls those draws (the keep-one rule).
        932 => {
            let color = fairy_queen_dust_color(s);
            let mut target = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
            let _ = rng.next_float(); // the head draw (`:72294`)
            for step in 0..10 {
                let walk = s.pos - s.vel * step as f32;
                let mut count = rng.next_range(1, 3);
                let lerp = crate::projectile::get_lerp_value(10.0, 0.0, step as f32);
                let ramp = lerp_f32(0.3, 1.0, lerp);
                if step as f32 >= 10.0 * 0.3 {
                    count -= 1;
                }
                if step as f32 >= 10.0 * 0.75 {
                    count -= 2;
                }
                let _ = safe_normalize(target - walk); // the discarded DirectionTo
                target = walk;
                for _ in 0..count.max(0) {
                    let idx = dust.new_dust(rng, ctx, world, walk, s.w, s.h, 267, 0.0, 0.0, 0, color, 1.0);
                    let d = dust.slot_mut(idx);
                    d.velocity *= rng.next_float() * 0.8;
                    d.no_gravity = true;
                    d.scale = 0.9 + rng.next_float() * 1.2;
                    d.fade_in = rng.next_float() * 1.2 * ramp;
                    d.scale *= ramp;
                    let clone = dust.clone_dust(rng, ctx, world, idx);
                    let cl = dust.slot_mut(clone);
                    cl.scale /= 2.0;
                    cl.fade_in *= 0.85;
                    cl.color = Color::WHITE;
                }
            }
        }
        // `:73161-73218` — the 681 DD2 goblin bomb: resize 22×22 centred
        // BEFORE the dust; 10 iterations of dust-31 alpha 100 scale 1.5
        // vel×1.4 (gravity) + dust-6 alpha 100 scale 1.5 vel×1.4 noGravity
        // fadeIn 2; then 10 PAIRS dust-6 alpha 100 (scale 2.5 noGravity
        // vel×5, then scale 1.5 vel×3 GRAVITY); 4 corner gores Next(61,64)
        // + kicks. The 80-resize + Damage AFTER stay unported.
        681 => {
            let center = resize_center(s);
            let pos = center - Vec2::splat(11.0);
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, pos, 22, 22, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 1.4;
                let idx = dust.new_dust(rng, ctx, world, pos, 22, 22, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.4;
                d.no_gravity = true;
                d.fade_in = 2.0;
            }
            for _ in 0..10 {
                let idx = dust.new_dust(rng, ctx, world, pos, 22, 22, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 5.0;
                let idx = dust.new_dust(rng, ctx, world, pos, 22, 22, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                dust.slot_mut(idx).velocity *= 3.0;
            }
            // MERGER DROP (346 §2c hunk 29): the 681 corner gores are g16's
            // goblin_bomb_gores - live body carries the 4× type+kicks.
        }
        // `:76939-76997` — the 1120: the gem-bolt shape at dust-170 (the
        // num669=87 then =170 overwrite); dir = vel.SafeNormalize(Zero)
        // zeroed when |vel|<1; 15× dust-170 speed dir alpha 50 scale 1.2
        // noGravity scale×1.15 vel×1.8 += dir×1.5 vel×=NextFloat; 30× more
        // (noGravity=Next(12)!=0, scale×=1+0.6×NextFloat, vel×4.2, the
        // gravity ones scale×0.4 fadeIn 0 noLight, vel×=NextFloat). The
        // 112/22 resizes + Damage AFTER the dust live in `projectile.rs`'s
        // `gem_bolt_aoe` 1120 arm (A04-0012); the dust reads the ORIGINAL box.
        1120 => {
            let mut dir = safe_normalize(s.vel);
            if s.vel.length() < 1.0 {
                dir = Vec2::ZERO;
            }
            for _ in 0..15 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 170, dir.x, dir.y, 50, Color::default(), 1.2);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.scale *= 1.15;
                d.velocity *= 1.8;
                d.velocity += dir * 1.5;
                d.velocity *= rng.next_float();
            }
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 170, dir.x, dir.y, 50, Color::default(), 1.2);
                let d = dust.slot_mut(idx);
                d.no_gravity = rng.next_max(12) != 0;
                d.scale *= 1.0 + 0.6 * rng.next_float();
                d.velocity *= 4.2;
                if !d.no_gravity {
                    d.scale *= 0.4;
                    d.fade_in = 0.0;
                    d.no_light = true;
                }
                d.velocity *= rng.next_float();
            }
        }
        // `:76625-76637` — the 655 BeeHive: 30× dust-147 defaults, a Next(2)
        // gate → scale×1.4 (the dead `velocity *= 1.9` mutation). The
        // wet/netMode item drop + NPC spawns (`:76638-76670`) stay their
        // owner lane's.
        655 => {
            for _ in 0..30 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 147, 0.0, 0.0, 0, Color::default(), 1.0);
                if rng.next_max(2) == 0 {
                    dust.slot_mut(idx).scale *= 1.4;
                }
            }
        }
        // `:76763-76773` — the 91/92: 10× dust-58 speed vel×0.1 alpha 150
        // scale 1.2; the 3 gore rows (`:76770-76773`, `Next(16,18)` + the
        // NewGore kicks) are `gore_death_arms`'s 91/92 arm
        // (`projectile_gore_i::falling_star_kill_gores`), not censused here.
        // The owner-gated shard spawn (`:76774-76801`) stays the spawn lane's.
        91 | 92 => {
            for _ in 0..10 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 58, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 1.2);
            }
        }
        // `:76803-76814` — the 89: 5× dust-68 defaults noGravity vel×1.5
        // scale×0.9. The owner-gated shard spawn (`:76815-`) stays the
        // spawn lane's.
        89 => {
            for _ in 0..5 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 68, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 1.5;
                d.scale *= 0.9;
            }
        }
        // `:75124-75130` — the 868/869/996: 15× dust-13 at the corpse box,
        // speed (0, −2) alpha 0 scale 1.5. The WorldGen randomizer draws +
        // the `SendData(7)` (`:75131-75147`) stay the WorldGen lane's.
        868 | 869 | 996 => {
            for _ in 0..15 {
                dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 13, 0.0, -2.0, 0, Color::default(), 1.5);
            }
        }
        // `:72115-72136` — the 1084 Torch God helper: `TorchID.Dust[(int)ai[0]]`
        // × 40 at the 4×4 corpse box, alpha 100; per dust the `Next(3) != 0`
        // noGravity roll then `velocity *= 2.5`; dust 66 forces the disco
        // colour + noGravity. The Item10 cue is `kill_tail_cue`'s.
        1084 => {
            let dust_type = crate::projectile_ai_201_210::TORCH_DUST
                [(s.ai0 as usize).min(crate::projectile_ai_201_210::TORCH_DUST.len() - 1)];
            for _ in 0..40 {
                let idx = dust.new_dust(rng, ctx, world, s.pos, 4, 4, dust_type, 0.0, 0.0, 100, Color::default(), 1.0);
                if rng.next_max(3) != 0 {
                    dust.slot_mut(idx).no_gravity = true;
                }
                let d = dust.slot_mut(idx);
                d.velocity *= 2.5;
                if dust_type == 66 {
                    d.color = Color::new(disco[0], disco[1], disco[2], 255);
                    d.no_gravity = true;
                }
            }
        }
        _ => {}
    }
}

/// `count` `Dust.NewDust(pos, w, h, type, sx, sy, alpha, color, scale)` bodies,
/// each with an optional `velocity *= vel_mul` and `noGravity = true` post-spawn
/// write. No explicit draws — the randomness is the `new_dust` internals.
#[allow(clippy::too_many_arguments)]
fn plain_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    dust_type: i32,
    speed_x: f32,
    speed_y: f32,
    alpha: i32,
    color: Color,
    scale: f32,
    vel_mul: Option<f32>,
    no_gravity: bool,
) {
    for _ in 0..count {
        let idx = dust.new_dust(
            rng, ctx, world, s.pos, s.w, s.h, dust_type, speed_x, speed_y, alpha, color, scale,
        );
        let d = dust.slot_mut(idx);
        if let Some(k) = vel_mul {
            d.velocity *= k;
        }
        if no_gravity {
            d.no_gravity = true;
        }
    }
}

/// `count` dust of `dust_type` (speed/alpha/color/scale as given); per dust a
/// `Next(gate)` draw, and when it lands 0 the C# writes `scale *= scale_mul`,
/// `noGravity = true`, `velocity *= vel_mul` — the 103/278 shape
/// (`:75622-75627`/`:75636-75641`). The gate draw rides `rng` AFTER the
/// `new_dust` internals (the C# rolls it after the spawn).
#[allow(clippy::too_many_arguments)]
fn gated_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    dust_type: i32,
    speed_x: f32,
    speed_y: f32,
    alpha: i32,
    color: Color,
    scale: f32,
    gate: i32,
    scale_mul: f32,
    vel_mul: f32,
) {
    for _ in 0..count {
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, speed_x, speed_y, alpha, color, scale);
        if rng.next_max(gate) == 0 {
            let d = dust.slot_mut(idx);
            d.scale *= scale_mul;
            d.no_gravity = true;
            d.velocity *= vel_mul;
        }
    }
}

/// `count` dust of `dust_type` (default speed/alpha/color/scale); per dust a
/// `Next(2)` draw, and when it lands 0 `noGravity = true` — the 318/378 shape
/// (`:74266-74269`/`:74277-74280`). The gate draw rides `rng` after the spawn.
fn no_gravity_gate_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    dust_type: i32,
) {
    for _ in 0..count {
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 0, Color::default(), 1.0);
        if rng.next_max(2) == 0 {
            dust.slot_mut(idx).no_gravity = true;
        }
    }
}

/// `count` dust of `dust_type` (default speed/alpha/color/scale), each with
/// `noGravity = true` and `velocity -= base.velocity * sub` after the spawn —
/// the 158/159/160/161 shape (`:74775-74777` et al.). No explicit draw.
fn velocity_sub_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    dust_type: i32,
    sub: f32,
) {
    for _ in 0..count {
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity -= s.vel * sub;
    }
}

/// `count` iterations of the reverse-velocity dust PAIR (`:76137-76144`):
/// each iteration spawns a dust of `dust_type` at scale `scale_a` (noGravity,
/// velocity ×2) THEN one at scale `scale_b` (velocity ×2), both with speed
/// `−base.velocity × 0.2`, alpha 100. The 15/321/253/95/96 shape. No explicit
/// draw.
fn reverse_vel_pair(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    dust_type: i32,
    scale_a: f32,
    scale_b: f32,
) {
    let sx = (0.0 - s.vel.x) * 0.2;
    let sy = (0.0 - s.vel.y) * 0.2;
    for _ in 0..count {
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, sx, sy, 100, Color::default(), scale_a);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 2.0;
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, sx, sy, 100, Color::default(), scale_b);
        dust.slot_mut(idx).velocity *= 2.0;
    }
}

/// `count` dust of `dust_type` (alpha/scale as given, default speed/color),
/// each with `noGravity = true`, `velocity *= vel_mul`, `velocity -= oldVel *
/// old_sub` — the 265/355/304 shape (`:74388-74391` et al.). No explicit draw.
#[allow(clippy::too_many_arguments)]
fn old_vel_kick_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    dust_type: i32,
    alpha: i32,
    scale: f32,
    vel_mul: f32,
    old_sub: f32,
) {
    for _ in 0..count {
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, alpha, Color::default(), scale);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= vel_mul;
        d.velocity -= s.old_vel * old_sub;
    }
}

/// `count` dust whose type is `Utils.SelectRandom(rng, choices)` (one
/// `Next(choices.len())` pick BEFORE the spawn), then `noGravity` (when
/// `no_gravity`), `scale = scale_base + NextFloat()*scale_float_mul`,
/// `fadeIn = fade_in`, `velocity *= vel_mul`, `noLight` (when `no_gravity`) —
/// the 581/671/675 shape (`:72683-72689` et al.).
#[allow(clippy::too_many_arguments)]
fn select_random_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    choices: &[i32],
    scale_base: f32,
    scale_float_mul: f32,
    fade_in: f32,
    vel_mul: f32,
    no_gravity: bool,
) {
    for _ in 0..count {
        let dust_type = choices[rng.next_max(choices.len() as i32) as usize];
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, 0.0, 0.0, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        if no_gravity {
            d.no_gravity = true;
        }
        d.scale = scale_base + rng.next_float() * scale_float_mul;
        d.fade_in = fade_in;
        d.velocity *= vel_mul;
        if no_gravity {
            d.no_light = true;
        }
    }
}

/// `count` dust of `dust_type` (speed = vel×0.1, scale 0.5); per dust a
/// `Next(3)` gate: when 0, `fadeIn = fade_base + Next(-10,11)*0.01`,
/// `scale = small_base + Next(-10,11)*small_step`, and — only when
/// `bump_type` — the `+1` type write; else
/// `scale = big_base + Next(-10,11)*big_step`. Then `noGravity`,
/// `velocity *= vel_mul`, `velocity -= oldVel/10` — the 658/522 crystal-spark
/// shape (`:73678-73697` / `:74655-74676`). The gate + the branch's range draws ride `rng`
/// after the spawn.
///
/// `bump_type` mirrors the C# per-arm type write: 522 (`type = 255`,
/// `:74665`), 521 (`type = 255`, `:74688`), 619 (`type = (int)ai[0] + 1`,
/// `:73735`) and 620/618 (`type = (int)ai[0] + 1`, `:73713`) set it; 658
/// (`:73683-73691`) writes only `fadeIn`/`scale` — no type write.
#[allow(clippy::too_many_arguments)]
fn crystal_spark_burst<R: tr_core::particles::DustRng>(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut R,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    dust_type: i32,
    fade_base: f32,
    small_base: f32,
    small_step: f32,
    big_base: f32,
    big_step: f32,
    vel_mul: f32,
    bump_type: bool,
) {
    for _ in 0..count {
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, s.vel.x * 0.1, s.vel.y * 0.1, 0, Color::default(), 0.5);
        if rng.next_max(3) == 0 {
            let d = dust.slot_mut(idx);
            d.fade_in = fade_base + rng.next_range(-10, 11) as f32 * 0.01;
            d.scale = small_base + rng.next_range(-10, 11) as f32 * small_step;
            if bump_type {
                d.dust_type += 1;
            }
        } else {
            let d = dust.slot_mut(idx);
            d.scale = big_base + rng.next_range(-10, 11) as f32 * big_step;
        }
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= vel_mul;
        d.velocity -= s.old_vel / 10.0;
    }
}

/// `:74678-74699` — the 521 CrystalPulse's 20-dust-254 loop, emitted inline
/// by `gore_death_arms` ahead of the owner-gated shard split (`kill_hooks_a`)
/// so the census draws run in the C# body order; the deferred death-dust
/// lane skips 521 so the dust is not drawn twice.
pub(crate) fn crystal_pulse_dust_inline<R: tr_core::particles::DustRng>(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut R,
    ctx: &SpawnCtx,
    world: &World,
) {
    crystal_spark_burst(s, dust, rng, ctx, world, 20, 254, 1.1, 0.35, 0.01, 1.2, 0.01, 2.5, true);
}

/// `:78589-78593` — the 1023 DeadCellsBarrel's 40× dust-31 Direct loop,
/// emitted inline by `gore_death_arms`'s 1023 arm AFTER the 192×192 resize +
/// `DeadCellsBarrelExplosion` particle (`:78580-78583`) + `barrel_gores`
/// (`:78584-78588`) and BEFORE the owner-gated `Damage()` (`:78594`), so the
/// shared stream reads particle → 8 gores → 40 dust → Damage (C0082). `s`
/// must be snapshotted from the slot AFTER the 192×192 resize (`s.pos` is
/// the resized `position`, `s.w`/`s.h` the resized box). The deferred
/// death-dust lane emits nothing for 1023 so the dust is not drawn twice.
#[allow(dead_code)] // wired into projectile.rs's 1023 gore arm (CROSS_FILE follow-up)
pub(crate) fn dead_cells_barrel_dust_inline<R: tr_core::particles::DustRng>(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut R,
    ctx: &SpawnCtx,
    world: &World,
) {
    let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
    for _ in 0..40 {
        let idx = dust.new_dust_direct(
            rng, ctx, world, s.pos, s.w, s.h, 31, 0.0, 0.0, 0, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        let dir = safe_normalize(d.position - center);
        d.velocity = dir * rng.next_float() * 8.0;
    }
}

/// XNA `Color.Crimson` = (220, 20, 60, 255).
const CRIMSON: Color = Color { r: 220, g: 20, b: 60, a: 255 };

/// `Color.Crimson * 0.5f` — the XNA byte multiply truncates (`ui::color::mul`):
/// (110, 10, 30, 127). The 634/635/661/617 mid-loop dust colour.
fn crimson_half() -> Color {
    let m = crate::ui::color::mul([CRIMSON.r, CRIMSON.g, CRIMSON.b, CRIMSON.a], 0.5);
    Color::new(m[0], m[1], m[2], m[3])
}

/// The resize-centred explosion's Y-scatter dust (`:72241` et al.): spawn at
/// `pos` box `size`, then position = Center + UnitY.RotatedByRandom(π) ×
/// NextDouble × size/div. Returns the slot index for the caller's writes.
fn scatter_y_dust(
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    size: i32,
    center: Vec2,
    dust_type: i32,
    alpha: i32,
    scale: f32,
    div: f32,
) -> usize {
    let idx = dust.new_dust(rng, ctx, world, pos, size, size, dust_type, 0.0, 0.0, alpha, Color::default(), scale);
    let scatter = rotated_by_random(rng, Vec2::Y, std::f32::consts::PI);
    dust.slot_mut(idx).position = center + scatter * rng.next_double() as f32 * size as f32 / div;
    idx
}

/// The X-scatter variant (`:72263` et al.): UnitX.RotatedByRandom(π)
/// .RotatedBy(velRot) × size/div, no NextDouble radius.
fn scatter_x_dust(
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    size: i32,
    center: Vec2,
    vel_rot: f32,
    dust_type: i32,
    alpha: i32,
    scale: f32,
    div: f32,
) -> usize {
    let idx = dust.new_dust(rng, ctx, world, pos, size, size, dust_type, 0.0, 0.0, alpha, Color::default(), scale);
    let scatter = rotated_by_random(rng, Vec2::X, std::f32::consts::PI);
    dust.slot_mut(idx).position = center + rotated_by(scatter, vel_rot) * size as f32 / div;
    idx
}

/// `Kill()`'s trailing gore loop, draws-only census (`:73147-73158` /
/// `:73401-73405` / `:75273-75278`): per gore the position Next(100) X/Y
/// pair, the Next(61,64) TYPE argument (before the call), the NewGore kicks
/// Next(10,31) Y then Next(-20,21) X (`Gore.cs:1401-1402`); `scatter` adds
/// the RotatedByRandom(π)+NextDouble position scatter and `lift` the
/// Next(2) −30 gate; then the two Next(-10,11) velocity nudges. The bodies
/// stay the gore lane's (the beenade precedent).
fn gore_census(rng: &mut UnifiedRandom, count: i32, scatter: bool, lift: bool) {
    for _ in 0..count {
        let _ = rng.next_max(100);
        let _ = rng.next_max(100);
        let _ = rng.next_range(61, 64);
        let _ = rng.next_range(10, 31);
        let _ = rng.next_range(-20, 21);
        if scatter {
            let _ = rotated_by_random(rng, Vec2::Y, std::f32::consts::PI);
            let _ = rng.next_double();
        }
        if lift && rng.next_max(2) == 0 {
            // The −30 lift is a body write; the gate draw stays.
        }
        let _ = rng.next_range(-10, 11);
        let _ = rng.next_range(-10, 11);
    }
}

/// `PortalHelper.GetPortalColor(player, portal)` (`PortalHelper.cs:380-
/// 394`): single-player (`Main.netMode == 0`): portal != 0 →
/// hslToRgb(0.52, 1, 0.6), else hslToRgb(0.12, 1, 0.5); multiplayer:
/// hslToRgb((0.5 + player×0.16 + portal×0.08) % 1, 1, 0.5). A = 66 in both
/// (the 601 caller overrides A to 255). No draws.
fn portal_color(player: i32, portal: i32, net_mode: u8) -> Color {
    let c = if net_mode == 0 {
        if portal != 0 {
            crate::ui::color::hsl_to_rgb(0.52, 1.0, 0.6, 66)
        } else {
            crate::ui::color::hsl_to_rgb(0.12, 1.0, 0.5, 66)
        }
    } else {
        let num = 0.08f32;
        let hue = (0.5f32 + player as f32 * (num * 2.0) + portal as f32 * num) % 1.0;
        crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 66)
    };
    Color::new(c[0], c[1], c[2], c[3])
}

/// The 454/459/709 double-angle ring position (`:74382` / `:74387` /
/// `:74745` / `:74750`):
/// Center + (radius,0).RotatedBy(τ×NextDouble)×NextDouble — the FULL
/// double angle into cos/sin (`Utils.cs:1675`), cast back, f32 multiply;
/// the radius draw rides AFTER the angle. `radius` is the C# `base.width
/// / 2` INTEGER division.
fn double_angle_ring_pos(rng: &mut UnifiedRandom, center: Vec2, radius: f32) -> Vec2 {
    let tau = std::f32::consts::PI * 2.0;
    let angle = tau as f64 * rng.next_double();
    let c = angle.cos() as f32;
    let s = angle.sin() as f32;
    let spun = Vec2::new(radius * c, radius * s);
    center + spun * rng.next_double() as f32
}

/// `Kill()`'s 405/410 chlorophyte ring (`:74201-74225` / `:74274-74298`):
/// `count` dust-212 at Center−(r,r) box 2r×2r defaults; dir = unguarded
/// `Vector2.Normalize(own pos − Center)` (`:74210` / `:74283`, NaN for the
/// exactly-zero vector as XNA), position = Center + dir×r×scale, vel =
/// dir×|own vel| (the `< 30` branch always taken — the counts are 20/10),
/// colour Lerp(hslToRgb((float)(0.4+NextDouble×0.2), 0.9, 0.5), White,
/// 0.3), noGravity scale 0.7.
fn chlorophyte_ring(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    r: f32,
) {
    let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
    let pos = center - Vec2::splat(r);
    let box_size = (r * 2.0) as i32;
    for _ in 0..count {
        let idx = dust.new_dust(rng, ctx, world, pos, box_size, box_size, 212, 0.0, 0.0, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        let dir = (d.position - center).normalize();
        d.position = center + dir * r * s.scale;
        d.velocity = dir * d.velocity.length();
        let h = 0.4000000059604645 + rng.next_double() * 0.20000000298023224;
        let c = crate::ui::color::hsl_to_rgb(h, 0.9, 0.5, 255);
        d.color = lerp_color(Color::new(c[0], c[1], c[2], c[3]), Color::WHITE, 0.3);
        d.no_gravity = true;
        d.scale = 0.7;
    }
}

/// `Kill()`'s 1037/1049 death (`:75296-75360`): the box first inflates to
/// (int)(192×scale) centred, then Resize(64/112) recentres AGAIN — the
/// final box is 64 (1037) / 112 (1049) at the old centre. 6× dust-31
/// alpha 100 scale 1.5 (gravity ON); 3 gores with the NextVector2Circular
/// (25,25) scatter (TWO NextFloat — unit then radius — AFTER the kicks);
/// then `!wet` gates 24 pairs dust-6 alpha 100 + 4 SelectRandom(6,259,158)
/// alpha 200 vel×2.4 scale+=NextFloat. The owner-gated localAI[1]=−1 +
/// Damage are unported state (no draws).
fn cursed_flame_death(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    mut gore: Option<&mut GorePool>,
) {
    let size = if s.kind == 1049 { 112 } else { 64 };
    // `:75303-75316`: `position += width / 2` (INTEGER), then the inline
    // 192×scale resize (also integer halves), then `Resize(size)` re-centres on
    // `Entity.Center` (float), leaving the `192*scale / 2` halfway remainder.
    let w192 = (192.0 * s.scale) as i32;
    let mid_frac = w192 as f32 * 0.5 - (w192 / 2) as f32;
    let pos = resize_center(s) + Vec2::splat(mid_frac) - Vec2::splat((size / 2) as f32);
    for _ in 0..6 {
        dust.new_dust(rng, ctx, world, pos, size, size, 31, 0.0, 0.0, 100, Color::default(), 1.5);
    }
    // c16016 — `:75327-75335`: three gores, each `Gore.NewGore(pos + (w*Next(100)/100,
    // h*Next(100)/100) - (10,10), default, Next(61,64))`, then the position is
    // overwritten to `Center + NextVector2Circular(25,25) - (20,20)`, the
    // velocity ×0.3, then a ±0.05 kick; the gore pool (when threaded) spawns the
    // REAL bodies on the same draws (the draw-only row stays for pool-less callers).
    let center = pos + Vec2::splat((size / 2) as f32);
    for _ in 0..3 {
        let gx = rng.next_max(100);
        let gy = rng.next_max(100);
        let ty = rng.next_range(61, 64);
        match gore.as_deref_mut() {
            Some(gp) => {
                let seed_pos = Vec2::new(
                    pos.x + (size as f32 * gx as f32) / 100.0,
                    pos.y + (size as f32 * gy as f32) / 100.0,
                ) - Vec2::splat(10.0);
                let idx = gp.new_gore(&mut *rng, world, seed_pos, Vec2::ZERO, ty, 1.0);
                let scatter = next_vector2_circular(rng, 25.0, 25.0);
                let kx = rng.next_range(-10, 11) as f32 * 0.05;
                let ky = rng.next_range(-10, 11) as f32 * 0.05;
                let g = gp.slot_mut(idx);
                g.position = center + scatter + Vec2::new(-20.0, -20.0);
                g.velocity *= 0.3;
                g.velocity.x += kx;
                g.velocity.y += ky;
            }
            None => {
                let _ = rng.next_range(10, 31);
                let _ = rng.next_range(-20, 21);
                let _ = next_vector2_circular(rng, 25.0, 25.0); // the gore scatter
                let _ = rng.next_range(-10, 11);
                let _ = rng.next_range(-10, 11);
            }
        }
    }
    if !s.wet {
        for _ in 0..24 {
            let idx = dust.new_dust(rng, ctx, world, pos, size, size, 6, 0.0, 0.0, 100, Color::default(), 2.5);
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 3.0;
            let idx = dust.new_dust(rng, ctx, world, pos, size, size, 6, 0.0, 0.0, 100, Color::default(), 1.5);
            let d = dust.slot_mut(idx);
            d.velocity *= 2.0;
            d.no_gravity = true;
        }
        for _ in 0..4 {
            let dust_type = rng.next_from_slice(&[6, 259, 158]);
            let idx = dust.new_dust(rng, ctx, world, pos, size, size, dust_type, 2.5 * s.direction as f32, -2.5, 0, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.alpha = 200;
            d.velocity *= 2.4;
            d.scale += rng.next_float();
        }
    }
}

/// `Kill()`'s 178/289 confetti (`:76076-76133`): `count` dust of type
/// Next(139,143) (the type argument draws BEFORE the spawn) speed =
/// baseVel alpha 0 scale 1.2; per dust X/Y += Next(−50,51)×0.01, X/Y ×=
/// 1+Next(−50,51)×0.01, X/Y += Next(−50,51)×0.05, scale ×= 1+Next(−30,31)
/// ×0.01. Then `gores` gore rows (draws-only): the Next(276,283) type
/// argument, the NewGore kicks, then the same X/Y nudge ladder with the
/// scale ×= 1+Next(−20,21)×0.01 BEFORE the final ×0.05 nudges.
fn confetti_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    count: i32,
    gores: i32,
) {
    for _ in 0..count {
        let dust_type = rng.next_range(139, 143);
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, dust_type, s.vel.x, s.vel.y, 0, Color::default(), 1.2);
        let d = dust.slot_mut(idx);
        d.velocity.x += rng.next_range(-50, 51) as f32 * 0.01;
        d.velocity.y += rng.next_range(-50, 51) as f32 * 0.01;
        d.velocity.x *= 1.0 + rng.next_range(-50, 51) as f32 * 0.01;
        d.velocity.y *= 1.0 + rng.next_range(-50, 51) as f32 * 0.01;
        d.velocity.x += rng.next_range(-50, 51) as f32 * 0.05;
        d.velocity.y += rng.next_range(-50, 51) as f32 * 0.05;
        d.scale *= 1.0 + rng.next_range(-30, 31) as f32 * 0.01;
    }
    for _ in 0..gores {
        let _ = rng.next_range(276, 283);
        let _ = rng.next_range(10, 31);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_range(-50, 51);
        let _ = rng.next_range(-50, 51);
        let _ = rng.next_range(-50, 51);
        let _ = rng.next_range(-50, 51);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_range(-50, 51);
        let _ = rng.next_range(-50, 51);
    }
}

/// `Kill()`'s 475/505/506/171 trail-walk (`:76134-76244`): gated ai[1] <
/// 10; the walk starts at the centre with dir = −baseVel, the gravity
/// ramp 0.4×min(1, ai[0]/30) accumulates per step; each step rescales dir
/// to 5.6 (the |x|+|y|<1 damp), and when step > ai[1] spawns FOUR dust of
/// `dust_type` at the walk point noGravity vel×0.3; the walk advances by
/// dir, dir resets to −baseVel + the accumulated ramp. No explicit draws
/// beyond the spawns. (The discarded `Math.Atan2` draws nothing.)
fn trail_walk_burst(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
    dust_type: i32,
) {
    if s.ai1 >= 10.0 {
        return;
    }
    let mut walk = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
    let mut dx = -s.vel.x;
    let mut dy = -s.vel.y;
    let count = (30.0 * if s.ai0 <= 17.0 { s.ai0 / 17.0 } else { 1.0 }) as i32;
    let ramp = 0.4 * if s.ai0 <= 30.0 { s.ai0 / 30.0 } else { 1.0 };
    let mut gravity = ramp;
    dy += gravity;
    for i in 0..count {
        let len = (dx * dx + dy * dy).sqrt();
        let mut speed = 5.6f32;
        if dx.abs() + dy.abs() < 1.0 {
            speed *= dx.abs() + dy.abs() / 1.0;
        }
        let f = speed / len;
        dx *= f;
        dy *= f;
        if i as f32 > s.ai1 {
            for _ in 0..4 {
                let idx = dust.new_dust(rng, ctx, world, walk, s.w, s.h, dust_type, 0.0, 0.0, 0, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.3;
            }
        }
        walk.x += dx;
        walk.y += dy;
        dx = -s.vel.x;
        dy = -s.vel.y;
        gravity += ramp;
        dy += gravity;
    }
}

/// `Kill()`'s 1047/79 rainbow trail-ring (`:72380-72450` / `:72451-72528`):
/// one head NextFloat hue base; walk the oldPos ring (break on ZERO,
/// `oldPos.Length` = 25 for 1047 / 60 for 79 — `TrailCacheLength`), per
/// entry colour hslToRgb((base+GetLerpValue(oldPos.Length,0,i))%1, 1, 0.65),
/// count Next(1,4) with the 0.3/0.65/0.85 decrements (×oldPos.Length) (−1/−2/−3),
/// scale-ramp Lerp(0.3,1,lerp); per dust (count iterations, negative → none)
/// a dust-267 at the ring point colour, vel×=NextFloat×0.8 noGravity scale
/// 0.9+NextFloat×1.2 fadeIn NextFloat×1.2×ramp vel+=dir×6 scale×=ramp
/// position=Lerp(ring+Size/2, own, lerp), then a CloneDust (scale/2,
/// fadeIn×0.85, White). Then the two RainbowRodHit particles inline
/// (`:72513-72520`: num = 0, 0.25, at Center, movement = UnitX.RotatedBy(
/// num×2π)×16 — each runs the full orchestrator body, 272 Main.rand draws
/// + 12 dust-267 + white clones). Then 14× dust-66 alpha 100 hsl(NextFloat,
/// 1,0.5) scale 1.7 noGravity vel×3. The 79's 128-resize+Damage+restore
/// precedes the dust (the box returns to original).
fn rainbow_trail_ring(
    s: &DeathSnapshot,
    dust: &mut DustPool,
    rng: &mut UnifiedRandom,
    ctx: &SpawnCtx,
    world: &World,
) {
    let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
    let size_half = Vec2::new(s.w as f32 * 0.5, s.h as f32 * 0.5);
    let trail_len = s.trail_len.min(TRAIL_RING_CAP);
    let trail_len_f = trail_len as f32;
    let mut target = center;
    let base_hue = rng.next_float();
    for i in 0..trail_len {
        let ring = s.old_pos_ring[i];
        if ring == Vec2::ZERO {
            break;
        }
        let lerp = crate::projectile::get_lerp_value(trail_len_f, 0.0, i as f32);
        let h = (base_hue + lerp) % 1.0;
        let c = crate::ui::color::hsl_to_rgb(h as f64, 1.0, 0.65, 255);
        let color = Color::new(c[0], c[1], c[2], c[3]);
        let mut count = rng.next_range(1, 4);
        let ramp = lerp_f32(0.3, 1.0, lerp);
        if i as f32 >= trail_len_f * 0.3 {
            count -= 1;
        }
        if i as f32 >= trail_len_f * 0.65 {
            count -= 2;
        }
        if i as f32 >= trail_len_f * 0.85 {
            count -= 3;
        }
        let dir = safe_normalize(target - ring);
        target = ring;
        for _ in 0..count.max(0) {
            let idx = dust.new_dust(rng, ctx, world, ring, s.w, s.h, 267, 0.0, 0.0, 0, color, 1.0);
            let d = dust.slot_mut(idx);
            d.velocity *= rng.next_float() * 0.8;
            d.no_gravity = true;
            d.scale = 0.9 + rng.next_float() * 1.2;
            d.fade_in = rng.next_float() * 1.2 * ramp;
            d.velocity += dir * 6.0;
            d.scale *= ramp;
            d.position = lerp_vec(ring + size_half, d.position, lerp);
            let clone = dust.clone_dust(rng, ctx, world, idx);
            let cl = dust.slot_mut(clone);
            cl.scale /= 2.0;
            cl.fade_in *= 0.85;
            cl.color = Color::WHITE;
        }
    }
    // `:72513-72520` — the two RainbowRodHit spawns run INLINE between the
    // ring and the 14 dust-66 (RequestParticleSpawn executes Spawn_
    // RainbowRodHit synchronously in C#: 272 Main.rand draws + 12 dust-267
    // per call). The emitter ignores the settings' invoker.
    for step in 0..2 {
        let num = step as f32 * 0.25;
        let mov = crate::bow_launch::rotated_by(
            Vec2::new(1.0, 0.0),
            (num * (std::f32::consts::PI * 2.0)) as f64,
        ) * 16.0;
        let settings = crate::orchestrator_dust::OrchestraSettings {
            position: center,
            movement: mov,
            info: 0,
            invoker: s.owner,
        };
        crate::orchestrator_dust::rainbow_rod_hit(&settings, rng, dust, ctx, world);
    }
    for _ in 0..14 {
        let c = crate::ui::color::hsl_to_rgb(rng.next_float() as f64, 1.0, 0.5, 255);
        let color = Color::new(c[0], c[1], c[2], c[3]);
        let idx = dust.new_dust(rng, ctx, world, s.pos, s.w, s.h, 66, 0.0, 0.0, 100, color, 1.7);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 3.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test wrapper over [`drain`]: the witnesses do not model the disco
    /// cycle, so `Main.DiscoR/G/B` is pinned to `Main.Initialize`'s
    /// [255, 0, 0] (only the 949 id-66 colour write reads it).
    #[allow(clippy::too_many_arguments)]
    fn drain(
        snapshots: &[DeathSnapshot],
        dust: &mut DustPool,
        rng: &mut UnifiedRandom,
        ctx: &SpawnCtx,
        world: &World,
    ) {
        super::drain(snapshots, dust, rng, ctx, world, [255, 0, 0], None);
    }

    fn snap(kind: u16) -> DeathSnapshot {
        DeathSnapshot {
            kind,
            pos: Vec2::new(100.0, 100.0),
            w: 10,
            h: 10,
            vel: Vec2::new(4.0, -2.0),
            scale: 1.0,
            old_vel: Vec2::new(4.0, -2.0),
            ai1: 0.0,
            ai0: 0.0,
            rot: 0.0,
            direction: 1,
            alpha: 0,
            old_pos: Vec2::new(100.0, 100.0),
            local_ai1: 0.0,
            apprentice_t3: false,
            max_updates: 1.0,
            ai2: 0.0,
            wet: false,
            owner_is_local: false,
            owner: 0,
            net_mode: 0,
            damage: 0,
            no_drop_item: false,
            old_pos_ring: [Vec2::ZERO; TRAIL_RING_CAP],
            trail_len: crate::projectile::trail_cache_length(kind),
            player_dev_name: None,
            player_active: false,
            player_center: Vec2::ZERO,
        }
    }

    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1280.0, 720.0),
            max_dust_to_draw: 6000,
        }
    }

    fn world() -> World {
        World::new("test".into(), 64, 64)
    }

    /// `Dust.NewDust`'s default-block scale (`Dust.cs:155-160`):
    /// `scale = (1 + Next(-20, 21) * 0.01) * Scale`, so the argument only
    /// lands on a 41-step grid around itself. Test the quantum, not an
    /// exact float.
    fn scale_from(actual: f32, scale: f32) -> bool {
        let k = (actual / scale - 1.0) * 100.0;
        let q = k.round();
        (k - q).abs() < 0.02 && (-20.0..=20.0).contains(&q)
    }

    /// a08-023: the snapshot's `old_pos` reads the slot's per-sub-step
    /// `old_position` latch (`Projectile.cs:17023`, `projectile.rs:46941`),
    /// not the live post-move `pos`. The `old_vel` is the sub-step-start
    /// `oldVelocity` latch (`Projectile.cs:16776`) passed in by the pool,
    /// not the slot's current velocity.
    #[test]
    fn w4_g65_the_death_snapshot_reads_the_old_position_latch() {
        let mut p = Projectile::default();
        p.pos = Vec2::new(120.0, 80.0);
        p.old_position = Vec2::new(116.0, 82.0);
        p.vel = Vec2::new(3.0, -1.0);
        let old_vel = Vec2::new(-2.0, 4.0);
        let s = DeathSnapshot::of(&p, old_vel);
        assert_eq!(s.pos, Vec2::new(120.0, 80.0));
        assert_eq!(s.old_pos, Vec2::new(116.0, 82.0));
        assert_eq!(s.vel, Vec2::new(3.0, -1.0));
        assert_eq!(s.old_vel, old_vel, "the pre-AI oldVelocity latch, not p.vel");
    }

    /// The plain bursts spawn the C# count of the right dust type at the
    /// corpse position, and the 31/42/39/71/179/40/109 arms carry the
    /// velocity ×0.6 write. With a fresh pool every spawn takes a real slot
    /// (the pressure bands reset `d_count` in the low band, no refusal).
    #[test]
    fn w4_g65_the_plain_bursts_spawn_the_csharp_bodies() {
        let w = world();
        for (kind, count, dust_type, vel_mul) in [
            (17u16, 5, 0, None),
            (42, 5, 32, Some(0.6)),
            (39, 5, 38, Some(0.6)),
            (71, 5, 53, Some(0.6)),
            (179, 5, 149, Some(0.6)),
            (40, 5, 36, Some(0.6)),
            (109, 5, 51, Some(0.6)),
        ] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} burst count");
            for d in &active {
                assert_eq!(d.dust_type, dust_type, "kind {kind} dust type");
            }
            // The velocity write: the default block's velocity is the
            // `Next(-20,21)*0.1` jitter; ×0.6 scales it. Compare against a
            // witness pool that ran the same spawn WITHOUT the write.
            if let Some(k) = vel_mul {
                let mut witness = DustPool::new();
                let mut wrng = UnifiedRandom::new(7);
                plain_burst(&snap(kind), &mut witness, &mut wrng, &ctx(), &w, count as i32, dust_type, 0.0, 0.0, 0, Color::default(), if kind == 109 { 0.6 } else { 1.0 }, None, false);
                for (a, b) in active.iter().zip(witness.slots().iter().filter(|d| d.active)) {
                    assert_eq!(a.velocity, b.velocity * k, "kind {kind} velocity write");
                }
            }
        }
    }

    /// The 24/38 bursts carry the velocity×0.1 SPEED argument (not a post
    /// write) and the 24's 0.75 scale; the 38 is scale 1.0 and the 21-family
    /// is 10 dust-26 scale 0.8.
    #[test]
    fn w4_g65_the_24_38_21_bursts_carry_their_arguments() {
        let w = world();
        let vel = Vec2::new(4.0, -2.0);
        for (kind, dust_type, scale, has_speed) in [
            (24u16, 1, 0.75f32, true),
            (38, 42, 1.0, true),
            (21, 26, 0.8, false),
        ] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 10, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type), "kind {kind} type");
            // The scale argument rides the default block's
            // `1 + Next(-20,21)*0.01` then `*= scale`.
            assert!(
                active.iter().all(|d| scale_from(d.scale, scale)),
                "kind {kind} scale quantum {scale}"
            );
            // The witness: the same spawn WITHOUT the speed argument; the
            // 24/38 velocity must be the jitter plus vel×0.1.
            let mut witness = DustPool::new();
            let mut wrng = UnifiedRandom::new(7);
            plain_burst(&snap(kind), &mut witness, &mut wrng, &ctx(), &w, 10, dust_type, 0.0, 0.0, 0, Color::default(), scale, None, false);
            for (a, b) in active.iter().zip(witness.slots().iter().filter(|d| d.active)) {
                let want = if has_speed { b.velocity + vel * 0.1 } else { b.velocity };
                assert_eq!(a.velocity, want, "kind {kind} speed = vel×0.1 argument");
            }
            assert_eq!(rng, wrng, "kind {kind} stream-neutral");
        }
    }

    /// An unclaimed kind spawns nothing and draws nothing.
    #[test]
    fn w4_g65_an_unclaimed_kind_is_inert() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        drain(&[snap(9999)], &mut dust, &mut rng, &ctx(), &w);
        assert!(dust.slots().iter().all(|d| !d.active));
        assert_eq!(rng, before);
    }

    /// The drain is deterministic: two identical snapshot lists on identical
    /// streams produce byte-equal pools (the determinism invariant).
    #[test]
    fn w4_g65_the_drain_is_deterministic() {
        let w = world();
        let snaps = [snap(17), snap(42), snap(24)];
        let mut a = DustPool::new();
        let mut b = DustPool::new();
        drain(&snaps, &mut a, &mut UnifiedRandom::new(42), &ctx(), &w);
        drain(&snaps, &mut b, &mut UnifiedRandom::new(42), &ctx(), &w);
        assert_eq!(a.slots(), b.slots());
    }

    /// The 103/278 gated bursts: 20 dust each, and the stream advances by the
    /// `new_dust` internals PLUS one `Next(2)` gate per dust. A witness that
    /// runs the same spawns WITHOUT the gate draws lands behind the real
    /// stream by exactly 20 `Next(2)` steps (the gate is taken after each
    /// spawn, even when the dust is culled — the C# rolls it unconditionally).
    #[test]
    fn w4_g65_the_gated_bursts_take_one_gate_draw_per_dust() {
        let w = world();
        for (kind, dust_type) in [(103u16, 75), (278, 169)] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 20, "kind {kind} burst count");
            assert!(active.iter().all(|d| d.dust_type == dust_type));
            // The witness: the same 20 spawns, no gate draws.
            let mut witness = DustPool::new();
            let mut wrng = UnifiedRandom::new(7);
            plain_burst(&snap(kind), &mut witness, &mut wrng, &ctx(), &w, 20, dust_type, 0.0, 0.0, 100, Color::default(), 1.0, None, false);
            // Advance the witness by the 20 gate draws the real arm took.
            for _ in 0..20 {
                let _ = wrng.next_max(2);
            }
            assert_eq!(rng, wrng, "kind {kind} stream = internals + 20 gates");
        }
    }

    /// The 5 JestersArrow: 60 dust, each a `Next(3)` type pick {15,57,58}
    /// BEFORE the spawn internals. The stream advances by 60 `Next(3)` + the
    /// internals; every spawned type is in the pick set.
    #[test]
    fn w4_g65_the_jesters_burst_picks_the_type_per_dust() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(5)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 60);
        assert!(active.iter().all(|d| matches!(d.dust_type, 15 | 57 | 58)));
    }

    /// The 93: 10 dust-57, noGravity + fadeIn 1, velocity ×2 then a
    /// `NextFloat()*1.5` Y kick. The stream advances by the internals + 10
    /// `NextFloat`s.
    #[test]
    fn w4_g65_the_93_burst_kicks_y_after_the_double() {
        let w = world();
        let s = snap(93);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[s], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 57 && d.no_gravity && d.fade_in == 1.0));
        // Witness: the same spawns on a twin stream, applying the C# writes
        // in order (velocity ×2, then Y −= NextFloat()×1.5).
        let mut witness = DustPool::new();
        let mut wrng = UnifiedRandom::new(7);
        for (i, a) in active.iter().enumerate() {
            let idx = witness.new_dust(&mut wrng, &ctx(), &w, s.pos, s.w, s.h, 57, 0.0, 0.0, 100, Color::default(), 1.0);
            let b = witness.slot(idx).velocity;
            let kick = wrng.next_float() * 1.5;
            let want = Vec2::new(b.x * 2.0, b.y * 2.0 - kick);
            assert_eq!(a.velocity, want, "93 dust {i} velocity ×2 + NextFloat×1.5 Y kick");
        }
        assert_eq!(rng, wrng, "93 stream = internals + 10 NextFloat");
    }

    /// The 346/335 ai[1]-driven type picks and the 76/55 noGravity bursts.
    #[test]
    fn w4_g65_the_ai1_picks_and_no_gravity_bursts() {
        let w = world();
        // 346 with ai1 == 1 → 20 dust-4; else 20 dust-10; all noGravity.
        for (ai1, dust_type) in [(1.0f32, 4), (0.0, 10)] {
            let mut s = snap(346);
            s.ai1 = ai1;
            let mut dust = DustPool::new();
            drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 20, "346 ai1={ai1} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity), "346 ai1={ai1}");
        }
        // 335 with ai1 == 2 → 20 dust-88, noLight + scale 0.8.
        let mut s = snap(335);
        s.ai1 = 2.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20, "335 count");
        assert!(active.iter().all(|d| d.dust_type == 88 && d.no_light && d.scale == 0.8), "335");
        // 76 → 5 dust-27 noGravity; 55 → 5 dust-18 noGravity.
        for (kind, dust_type) in [(76u16, 27), (55, 18)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 5);
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity));
        }
    }

    /// The 158/159/160/161 velocity-subtract bursts: 10 dust each, noGravity,
    /// velocity -= base.velocity×0.5. Compare against a witness pool that ran
    /// the same spawns WITHOUT the subtract (the default-block velocity is the
    /// `Next(-20,21)*0.1` jitter; the subtract shifts it by −vel×0.5).
    #[test]
    fn w4_g65_the_velocity_subtract_bursts() {
        let w = world();
        for (kind, dust_type) in [(158u16, 9), (159, 11), (160, 19), (161, 11)] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 10, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity));
            let mut witness = DustPool::new();
            let mut wrng = UnifiedRandom::new(7);
            plain_burst(&snap(kind), &mut witness, &mut wrng, &ctx(), &w, 10, dust_type, 0.0, 0.0, 0, Color::default(), 1.0, None, false);
            let vel = Vec2::new(4.0, -2.0);
            for (a, b) in active.iter().zip(witness.slots().iter().filter(|d| d.active)) {
                assert_eq!(a.velocity, b.velocity - vel * 0.5, "kind {kind} velocity subtract");
            }
            // No explicit draw: the stream matches the witness (internals only).
            assert_eq!(rng, wrng, "kind {kind} stream-neutral");
        }
    }

    /// The 2/82, 51/267, 3-family, 330, 4, 1124 plain bursts carry their
    /// counts/types/speeds/scales and draw nothing explicit.
    #[test]
    fn w4_g65_the_batch3_plain_bursts() {
        let w = world();
        for (kind, count, dust_type, speed, alpha, scale) in [
            (2u16, 10, 6, 0.0f32, 100, 1.0f32),
            (82, 10, 6, 0.0, 100, 1.0),
            (51, 5, 0, 0.0, 0, 0.7),
            (267, 5, 0, 0.0, 0, 0.7),
            (3, 10, 1, 0.1, 0, 0.75),
            (48, 10, 1, 0.1, 0, 0.75),
            (330, 10, 0, 0.4, 0, 0.75),
            (4, 10, 14, 0.0, 150, 1.1),
            (1124, 5, 26, 0.0, 0, 1.0),
        ] {
            let s = snap(kind);
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            let before = rng.clone();
            drain(&[s], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count as usize, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type), "kind {kind} type");
            // The plain bursts take no explicit draw beyond the internals; the
            // body carries the C# speed/alpha/scale arguments: compare
            // against a witness that spells them out.
            let mut witness = DustPool::new();
            let mut wrng = UnifiedRandom::new(7);
            plain_burst(
                &s, &mut witness, &mut wrng, &ctx(), &w, count, dust_type,
                s.vel.x * speed, s.vel.y * speed, alpha, Color::default(), scale,
                None, false,
            );
            assert_eq!(dust.slots(), witness.slots(), "kind {kind} speed/alpha/scale arguments");
            assert_eq!(rng, wrng, "kind {kind} stream-neutral (no explicit draws)");
            assert_ne!(rng, before, "kind {kind} internals ran");
        }
    }

    /// The 15/321/253/95/96 reverse-velocity pairs spawn 2×count dust (the
    /// pair per iteration), all noGravity-or-not per the C# (the first of each
    /// pair is noGravity, the second is not), and draw nothing explicit.
    #[test]
    fn w4_g65_the_reverse_velocity_pairs() {
        let w = world();
        for (kind, dust_type) in [(15u16, 6), (321, 6), (253, 135), (95, 75), (96, 75)] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 40, "kind {kind} pair count (20×2)");
            assert!(active.iter().all(|d| d.dust_type == dust_type));
            // The first of each pair is noGravity; the second is not.
            for (i, d) in active.iter().enumerate() {
                assert_eq!(d.no_gravity, i % 2 == 0, "kind {kind} pair {i} noGravity");
            }
        }
    }

    /// The 497 takes one Next(150) scale draw per dust (15 total) after the
    /// internals; the 495 (no explicit draw) is stream-neutral vs a witness.
    #[test]
    fn w4_g65_the_495_497_center_bursts() {
        let w = world();
        let center = Vec2::new(105.0, 105.0);
        // 495: 15 dust-27 at the centre, noGravity, no explicit draw.
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(495)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 15);
        assert!(active.iter().all(|d| d.dust_type == 27 && d.no_gravity));
        let mut witness = DustPool::new();
        let mut wrng = UnifiedRandom::new(7);
        for _ in 0..15 {
            witness.new_dust(&mut wrng, &ctx(), &w, center, 10, 10, 27, 0.0, 0.0, 0, Color::default(), 1.0);
        }
        assert_eq!(rng, wrng, "495 stream-neutral (internals only)");
        // 497: 15 dust-27, each a Next(150) scale draw → the stream advances
        // beyond the no-draw witness by exactly 15 Next(150) steps.
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(497)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 15);
        assert!(active.iter().all(|d| d.dust_type == 27 && d.no_gravity));
        let mut witness = DustPool::new();
        let mut wrng = UnifiedRandom::new(7);
        for _ in 0..15 {
            witness.new_dust(&mut wrng, &ctx(), &w, center, 10, 10, 27, 0.0, 0.0, 0, Color::default(), 1.0);
        }
        for _ in 0..15 {
            let _ = wrng.next_max(150);
        }
        assert_eq!(rng, wrng, "497 stream = internals + 15 Next(150)");
    }

    /// The 731 Next(3) gate (≠0 → noGravity/scale×1.5/vel×0.5) and the 729
    /// velocity.X×2 write; the 337 plain noGravity burst.
    #[test]
    fn w4_g65_the_729_731_337_bursts() {
        let w = world();
        let s729 = snap(729);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[s729], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 279 && d.no_gravity));
        // Witness: the same 10 NewDustDirect rolls WITHOUT the velocity.X×2
        // write (the type-279 per-type velocity/scale tweak stays in both).
        let mut witness = DustPool::new();
        let mut wrng = UnifiedRandom::new(7);
        for (i, a) in active.iter().enumerate() {
            let idx = witness.new_dust_direct(&mut wrng, &ctx(), &w, s729.pos, s729.w, s729.h, 279, s729.vel.x * 0.1, s729.vel.y * 0.1, 150, Color::default(), 1.2);
            let b = witness.slot(idx).velocity;
            assert_eq!(a.velocity, Vec2::new(b.x * 2.0, b.y), "729 dust {i} velocity.X ×2");
        }
        assert_eq!(rng, wrng, "729 stream-neutral");
        let s731 = snap(731);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[s731], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 15);
        assert!(active.iter().all(|d| d.dust_type == 226));
        // Witness: the same 15 NewDustDirect rolls + the per-dust Next(3)
        // gate (≠0 → noGravity, scale ×1.5, velocity ×0.5).
        let mut witness = DustPool::new();
        let mut wrng = UnifiedRandom::new(7);
        for (i, a) in active.iter().enumerate() {
            let idx = witness.new_dust_direct(&mut wrng, &ctx(), &w, s731.pos, s731.w, s731.h, 226, s731.old_vel.x * 0.5, s731.old_vel.y * 0.5, 50, Color::default(), 0.5);
            let mut b = *witness.slot(idx);
            if wrng.next_max(3) != 0 {
                b.no_gravity = true;
                b.scale *= 1.5;
                b.velocity *= 0.5;
            }
            assert_eq!(a.no_gravity, b.no_gravity, "731 dust {i} gate noGravity");
            assert_eq!(a.scale, b.scale, "731 dust {i} scale ×1.5");
            assert_eq!(a.velocity, b.velocity, "731 dust {i} velocity ×0.5");
        }
        assert_eq!(rng, wrng, "731 stream = internals + 15 Next(3) gates");
        let mut dust = DustPool::new();
        drain(&[snap(337)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 197 && d.no_gravity));
    }

    /// The 581/671/675 SelectRandom bursts pick a type from the choice list
    /// per dust (one Next(len) BEFORE the spawn) and write noGravity/scale/
    /// fadeIn/vel/noLight. Every spawned type is in the choice set.
    #[test]
    fn w4_g65_the_select_random_bursts() {
        let w = world();
        for (kind, count, choices) in [
            (581u16, 30, &[229, 229, 161][..]),
            (671, 30, &[27, 27, 62][..]),
            (675, 40, &[27, 242, 73, 72, 71, 255, 255, 255][..]),
        ] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} count");
            assert!(active.iter().all(|d| choices.contains(&d.dust_type)), "kind {kind} type in choices");
            assert!(active.iter().all(|d| d.no_gravity && d.no_light && d.fade_in == 0.25));
        }
    }

    /// The 658/522 crystal-spark bursts: 10 dust each, the Next(3) gate picks
    /// the small (with the C# arm's type write, where it has one) or big scale
    /// branch; every dust ends noGravity. The 520 is the plain noGravity
    /// −= oldVel/3 burst.
    #[test]
    fn w4_g65_the_crystal_spark_bursts() {
        let w = world();
        for (kind, base_type, writes_type) in [(658u16, 269, false), (522, 254, true)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 10, "kind {kind} count");
            // 522's gate-0 branch writes type 255; 658's C# arm writes no type
            // (Projectile.cs:73683-73691), so it keeps 269 on both branches.
            assert!(active.iter().all(|d| {
                d.dust_type == base_type || (writes_type && d.dust_type == base_type + 1)
            }), "kind {kind} type");
            assert!(active.iter().all(|d| d.no_gravity));
        }
        let mut dust = DustPool::new();
        drain(&[snap(520)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 252 && d.no_gravity));
    }

    /// The 811/814/819 scale-roll bursts and the 572 midpoint-position burst.
    #[test]
    fn w4_g65_the_811_819_572_bursts() {
        let w = world();
        for (kind, count) in [(811u16, 30), (814, 30), (819, 20)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == 5));
        }
        let mut dust = DustPool::new();
        drain(&[snap(572)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 15);
        // position = (Center + position)/2 = (105+100)/2, (105+100)/2.
        let mid = Vec2::new(102.5, 102.5);
        assert!(active.iter().all(|d| d.dust_type == 40 && d.no_gravity && d.scale == 1.25 && d.position == mid));
    }

    /// The 507/508/598/971 walking-position bursts spawn the C# count, all
    /// noGravity, with the midpoint position write. The 384/386 carry the
    /// CornflowerBlue→White lerp colour.
    #[test]
    fn w4_g65_the_walking_position_bursts() {
        let w = world();
        for (kind, count, dust_type) in [(507u16, 20, 81), (508, 20, 81), (598, 20, 81), (971, 6, 4)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity), "kind {kind} type/noGravity");
        }
        // 384: 20 dust-212, the lerp colour, noGravity.
        let mut dust = DustPool::new();
        drain(&[snap(384)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        let expect = lerp_color(Color::new(100, 149, 237, 255), Color::WHITE, 0.3);
        assert!(active.iter().all(|d| d.dust_type == 212 && d.no_gravity && d.color == expect));
    }

    /// The 336/345 scale=proj.scale burst, the 344 vel×0.75−=vel×0.025 burst,
    /// the 349 noLight/scale 0.7 burst, and the 1/184/275 plain dust-7 bursts.
    #[test]
    fn w4_g65_the_336_344_349_and_plain7_bursts() {
        let w = world();
        let mut s = snap(336);
        s.scale = 1.5;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 6);
        assert!(active.iter().all(|d| d.dust_type == 196 && d.no_gravity && d.scale == 1.5));
        let mut dust = DustPool::new();
        drain(&[snap(344)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 8);
        let mut dust = DustPool::new();
        drain(&[snap(349)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 3);
        assert!(active.iter().all(|d| d.dust_type == 76 && d.no_gravity && d.no_light && d.scale == 0.7));
        for (kind, count) in [(1u16, 10), (81, 10), (184, 5), (195, 5), (275, 5), (276, 5)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == 7));
        }
    }

    /// The 265/355/304 old-velocity-kick bursts and the 263 alpha/scale-draw
    /// burst (the draws ride BEFORE the spawn). The 206 gate suppresses the
    /// burst at alpha 255.
    #[test]
    fn w4_g65_the_old_vel_kick_and_263_bursts() {
        let w = world();
        for (kind, count, dust_type) in [(265u16, 15, 163), (355, 15, 205), (304, 3, 182)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity));
        }
        // 263: 15 dust-92, each an alpha Next(0,101) + scale Next(40) draw.
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(263)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 15);
        assert!(active.iter().all(|d| d.dust_type == 92 && d.no_gravity));
        // 206 at alpha 255 → no burst; at alpha 0 → 5 dust-40.
        let mut s = snap(206);
        s.alpha = 255;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert!(dust.slots().iter().all(|d| !d.active));
        let mut s = snap(206);
        s.alpha = 0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 5);
    }

    /// The 261 two-loop burst (15 dust-148 + 3 dust-228), the 928 white dust-5,
    /// the 227 NextFloat kick, the 120 first-5-noGravity, the 181-family.
    #[test]
    fn w4_g65_the_261_928_227_120_181_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(261)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 18);
        assert_eq!(active.iter().filter(|d| d.dust_type == 148).count(), 15);
        assert_eq!(active.iter().filter(|d| d.dust_type == 228).count(), 3);
        let mut dust = DustPool::new();
        drain(&[snap(928)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 25);
        assert!(active.iter().all(|d| d.dust_type == 5 && d.color == Color::WHITE));
        let mut dust = DustPool::new();
        drain(&[snap(227)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 15);
        assert!(active.iter().all(|d| d.dust_type == 157 && d.no_gravity && d.scale == 1.5));
        let mut dust = DustPool::new();
        drain(&[snap(120)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert_eq!(active.iter().filter(|d| d.no_gravity).count(), 5);
        for kind in [181u16, 189, 566] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 6);
            assert!(active.iter().all(|d| d.dust_type == 150 && d.no_gravity && d.scale == 1.0));
        }
    }

    /// The center-lerp bursts (435/436/462/631/444/732) take a Next count draw
    /// then spawn that many dust, all noGravity, position lerped toward the
    /// centre. The 684 takes Next(15,25) + per-dust NextFloat×2.
    #[test]
    fn w4_g65_the_center_lerp_bursts() {
        let w = world();
        for (kind, dust_type) in [(435u16, 226), (436, 220), (462, 229), (631, 229), (444, 171), (732, 226)] {
            // The count is Next(5,9) for 444, Next(5,10) for the rest.
            let mut probe = UnifiedRandom::new(7);
            let count = if kind == 444 {
                probe.next_range(5, 9)
            } else {
                probe.next_range(5, 10)
            };
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count as usize, "kind {kind} exact count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity), "kind {kind} type/noGravity");
        }
        // 684: Next(15,25) dust-60, noLight + noGravity.
        {
            let mut probe = UnifiedRandom::new(7);
            let count = probe.next_range(15, 25);
            let mut dust = DustPool::new();
            drain(&[snap(684)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count as usize, "684 exact count");
            assert!(active.iter().all(|d| d.dust_type == 60 && d.no_light && d.no_gravity));
        }
    }

    /// The 625-628 noGravity/noLight burst, the 472 vel-kick burst, and the
    /// 440/606 Center−vel/2 count bursts.
    #[test]
    fn w4_g65_the_625_472_440_606_bursts() {
        let w = world();
        for kind in [625u16, 626, 627, 628] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 6);
            assert!(active.iter().all(|d| d.dust_type == 135 && d.no_gravity && d.no_light));
        }
        let mut dust = DustPool::new();
        drain(&[snap(472)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 30 && d.no_gravity));
        for (kind, dust_type) in [(440u16, 135), (606, 182)] {
            let mut probe = UnifiedRandom::new(7);
            let count = probe.next_range(3, 7);
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count as usize, "kind {kind} exact count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity));
        }
    }

    /// The 177/119-family/309 gated bursts and the 967/1026 circular-velocity
    /// bursts (the scale draw rides BEFORE the spawn, the circular draw AFTER).
    #[test]
    fn w4_g65_the_177_119_309_967_1026_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(177)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 20);
        for (kind, count) in [(119u16, 20), (359, 20), (118, 10), (128, 10)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == 92));
        }
        let mut dust = DustPool::new();
        drain(&[snap(309)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 10);
        for (kind, dust_type) in [(967u16, 219), (1026, 2)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 20, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity));
        }
    }

    /// The 239/245/264 bottom-edge single dust (gated vel.Y>0) and the 308/306
    /// multi-loop bursts.
    #[test]
    fn w4_g65_the_bottom_edge_and_308_306_bursts() {
        let w = world();
        // vel.Y = -2 in the fixture → the bottom dust is suppressed.
        for kind in [239u16, 245, 264] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            assert!(dust.slots().iter().all(|d| !d.active), "kind {kind} suppressed at vel.Y<0");
        }
        // vel.Y > 0 → one dust.
        let mut s = snap(245);
        s.vel = Vec2::new(4.0, 2.0);
        s.old_vel = s.vel;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 1);
        assert!(active.iter().all(|d| d.dust_type == 114 && d.no_gravity && d.alpha == 38 && d.scale == 0.95));
        let mut dust = DustPool::new();
        drain(&[snap(308)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 80);
        let mut dust = DustPool::new();
        drain(&[snap(306)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 50);
        assert!(active.iter().all(|d| d.dust_type == 184 && d.no_gravity));
    }

    /// The trail-position pair bursts (115/116/132/156) spawn 2×(end−start)
    /// dust; the 114 gate (Next(128) >= alpha) and the 173 type pick draw per
    /// iteration. The 157/343 are single-dust-per-iteration trails.
    #[test]
    fn w4_g65_the_trail_position_bursts() {
        let w = world();
        for (kind, dust_type, count) in [(115u16, 27, 54), (116, 64, 54), (132, 107, 54), (156, 73, 54)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} pair count (27×2)");
            assert!(active.iter().all(|d| d.dust_type == dust_type), "kind {kind} type");
        }
        // 114 at alpha 0: every Next(128) >= 0 passes → 54 dust.
        let mut dust = DustPool::new();
        drain(&[snap(114)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 54);
        // 173: 20 iterations (4..24), one dust each, type in {15,57,58}.
        let mut dust = DustPool::new();
        drain(&[snap(173)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| matches!(d.dust_type, 15 | 57 | 58) && d.no_gravity));
        // 157/343: 27 iterations (4..31), one dust each.
        for (kind, dust_type) in [(157u16, 107), (343, 197)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 27, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity));
        }
    }

    /// The 408 Center−One×10 burst and the 385 36-spoke ring.
    #[test]
    fn w4_g65_the_408_385_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(408)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 15);
        assert!(active.iter().all(|d| d.dust_type == 5));
        let mut dust = DustPool::new();
        drain(&[snap(385)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 36);
        assert!(active.iter().all(|d| d.dust_type == 172 && d.no_gravity && d.no_light));
    }

    /// The 167/168/170 400-dust rings: exact counts, the type bands and the
    /// post-spawn scale/noGravity writes. The 170's Next(3) gate rides AFTER
    /// each spawn — the stream advances by the internals + 400 gates.
    #[test]
    fn w4_g65_the_167_168_170_rings() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(167)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 400);
        assert!(active.iter().all(|d| d.dust_type == 130 && d.no_gravity && d.scale == 1.3));
        let mut dust = DustPool::new();
        drain(&[snap(168)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 400);
        assert!(active.iter().all(|d| d.dust_type == 131));
        // i <= 100 keeps the default block's scale and gravity.
        assert_eq!(active.iter().filter(|d| d.no_gravity).count(), 299);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(170)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 400);
        assert!(active.iter().all(|d| matches!(d.dust_type, 133 | 134)));
        // The band boundaries: dust 0..=100 type 133, 101..=200 type 134,
        // 201..=300 type 133, 301..=399 type 134.
        assert_eq!(active[0].dust_type, 133);
        assert_eq!(active[101].dust_type, 134);
        assert_eq!(active[201].dust_type, 133);
        assert_eq!(active[301].dust_type, 134);
    }

    /// The 169 star: 2 spoke passes × spokes × 2 sides × 20 steps of
    /// dust-133 + 100 dust-132 tail; the four head draws ride BEFORE the
    /// spawns. Count = 80×spokes + 100 with spokes = Next(5,9).
    #[test]
    fn w4_g65_the_169_star_ring() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        // Replay the four head draws to learn the spoke count.
        let mut probe = UnifiedRandom::new(7);
        let _ = probe.next_double();
        let spokes = probe.next_range(5, 9);
        drain(&[snap(169)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), (80 * spokes + 100) as usize);
        let spokes_dust = active.iter().filter(|d| d.dust_type == 133).count();
        assert_eq!(spokes_dust, (80 * spokes) as usize);
        assert!(active.iter().filter(|d| d.dust_type == 133).all(|d| d.no_gravity));
        let tail: Vec<_> = active.iter().filter(|d| d.dust_type == 132).collect();
        assert_eq!(tail.len(), 100);
        assert!(tail.iter().all(|d| d.no_gravity && d.scale == 1.3));
    }

    /// The 415/416/418 fireworks: 415 = 30×spokes + 100 dust-130; 416 =
    /// 20×spokes dust-131 (spokes = 2×Next(3,6)); 418 = 30×spokes dust-134
    /// + 80 dust-133 + 40 dust-131. All noGravity.
    #[test]
    fn w4_g65_the_415_416_418_fireworks() {
        let w = world();
        for kind in [415u16, 416, 418] {
            let mut probe = UnifiedRandom::new(7);
            let _ = probe.next_double();
            let spokes = match kind {
                415 => probe.next_range(5, 9),
                416 => probe.next_range(3, 6) * 2,
                _ => probe.next_range(5, 12),
            };
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            match kind {
                415 => {
                    assert_eq!(active.len(), (30 * spokes + 100) as usize);
                    assert!(active.iter().all(|d| d.dust_type == 130 && d.no_gravity));
                }
                416 => {
                    assert_eq!(active.len(), (20 * spokes) as usize);
                    assert!(active.iter().all(|d| d.dust_type == 131 && d.no_gravity));
                }
                _ => {
                    assert_eq!(active.len(), (30 * spokes + 120) as usize);
                    assert_eq!(active.iter().filter(|d| d.dust_type == 134).count(), (30 * spokes) as usize);
                    assert_eq!(active.iter().filter(|d| d.dust_type == 133).count(), 80);
                    assert_eq!(active.iter().filter(|d| d.dust_type == 131).count(), 40);
                    assert!(active.iter().all(|d| d.no_gravity));
                }
            }
        }
    }

    /// The 417: exactly 150 dust, the >50/>100 type bands (132/133/132),
    /// four NextDouble head draws, all scale 1.3 + noGravity.
    #[test]
    fn w4_g65_the_417_firework() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(417)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 150);
        assert_eq!(active[0].dust_type, 132);
        assert_eq!(active[51].dust_type, 133);
        assert_eq!(active[101].dust_type, 132);
        assert!(active.iter().all(|d| d.no_gravity && d.scale == 1.3));
        // Determinism: a second identical run is byte-equal (the four
        // NextDouble head draws + the 150 spawns replay identically).
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(7);
        drain(&[snap(417)], &mut dust2, &mut rng2, &ctx(), &w);
        assert_eq!(dust.slots(), dust2.slots());
        assert_eq!(rng, rng2);
    }

    /// The 1024 sparkle ring: 12 dust-306, all noGravity, two explicit
    /// floats per dust (scale BEFORE the spawn, speed AFTER).
    #[test]
    fn w4_g65_the_1024_sparkle_ring() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(1024)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 12);
        assert!(active.iter().all(|d| d.dust_type == 306 && d.no_gravity));
        // The colour lerp at i=0 is White exactly (t=0).
        assert_eq!(active[0].color, Color::WHITE);
    }

    /// The 873 prismatic ring: 20 dust-267 at the corpse centre, fadeIn 1,
    /// alpha 100, noGravity; the i%4 spokes are the 3.2-speed 2.3-scale
    /// ones; night (non-remix) → the hsl colour arm, no enrage.
    #[test]
    fn w4_g65_the_873_prismatic_ring() {
        let w = world();
        let mut s = snap(873);
        s.ai1 = 0.25;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 267 && d.no_gravity && d.alpha == 100 && d.fade_in == 1.0));
        assert_eq!(active.iter().filter(|d| d.scale == 2.3).count(), 5);
        assert_eq!(active.iter().filter(|d| d.scale == 1.9).count(), 5);
        assert_eq!(active.iter().filter(|d| d.scale == 1.6).count(), 10);
        // The centre: every dust sits exactly at the corpse centre
        // (NewDustPerfect overwrites the position).
        let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
        assert!(active.iter().all(|d| d.position == center));
    }

    /// c18863-c18865 — the 873 Prismatic Bolt enrage gate in a remix world
    /// reads the sticky `world.empress_rage_mode` latch
    /// (`NPC.ShouldEmpressBeEnraged`, `NPC.cs:46486-46512`): day_time alone
    /// does not enrage a remix world; the latch picks the OurFavoriteColor
    /// lerp (`Projectile.cs:46375-46383`).
    #[test]
    fn w4_g65_the_873_remix_enrage_reads_the_empress_latch() {
        let mut remix = world();
        remix.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        let mut s = snap(873);
        s.ai1 = 0.25;
        let mut calm = DustPool::new();
        drain(&[s], &mut calm, &mut UnifiedRandom::new(7), &ctx(), &remix);
        remix.empress_rage_mode = true;
        let mut enraged = DustPool::new();
        drain(&[s], &mut enraged, &mut UnifiedRandom::new(11), &ctx(), &remix);
        let c0 = calm.slots().iter().find(|d| d.active && d.alpha == 100).unwrap().color;
        let c1 = enraged.slots().iter().find(|d| d.active && d.alpha == 100).unwrap().color;
        assert_ne!(c0, c1, "remix day_time alone is calm; the latch is enraged");
    }

    /// The 659 spirit-flame ring: gated ai[0] >= 0; 30 dust-27 (15 ring at
    /// the centre + 15 scatter) + 10 dust-31, all noGravity. ai[0] < 0 →
    /// nothing.
    #[test]
    fn w4_g65_the_659_spirit_flame_ring() {
        let w = world();
        let mut s = snap(659);
        s.ai0 = 3.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40);
        assert_eq!(active.iter().filter(|d| d.dust_type == 27).count(), 30);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 10);
        assert!(active.iter().all(|d| d.no_gravity));
        // The first 15 sit exactly at the corpse centre (the ring).
        let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
        assert!(active[..15].iter().all(|d| d.position == center));
        // The gate: ai[0] < 0 spawns nothing.
        let mut s2 = snap(659);
        s2.ai0 = -1.0;
        let mut dust2 = DustPool::new();
        drain(&[s2], &mut dust2, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert!(dust2.slots().iter().all(|d| !d.active));
    }

    /// The 1012 First Fractal: 40 dust, each 284 or 138 by the Next(3) gate.
    #[test]
    fn w4_g65_the_1012_first_fractal() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(1012)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40);
        assert!(active.iter().all(|d| matches!(d.dust_type, 284 | 138)));
    }

    /// The 920/921/926/937 queen-slime rings: 6/12/22/12 dust, all
    /// noGravity, the right types.
    #[test]
    fn w4_g65_the_queen_slime_rings() {
        let w = world();
        for (kind, count, dust_type) in [(920u16, 6, 4), (921, 12, 243), (926, 22, 31), (937, 12, 31)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} count");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity), "kind {kind}");
        }
    }

    /// The 818/856/728 sparkle rings: 818 = 3+3 dust-278; 856 = 6 dust-58 +
    /// 3+3 dust-278; 728 = 7 dust-58 + 8+4 dust-278. The f32-step loops run
    /// 3 (0.34), 8 (0.125), 4 (0.25) iterations.
    #[test]
    fn w4_g65_the_sparkle_rings() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(818)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 6);
        assert!(active.iter().all(|d| d.dust_type == 278 && d.no_gravity));
        let mut dust = DustPool::new();
        drain(&[snap(856)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 12);
        assert_eq!(active.iter().filter(|d| d.dust_type == 58).count(), 6);
        assert_eq!(active.iter().filter(|d| d.dust_type == 278).count(), 6);
        let mut dust = DustPool::new();
        drain(&[snap(728)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 19);
        assert_eq!(active.iter().filter(|d| d.dust_type == 58).count(), 7);
        assert_eq!(active.iter().filter(|d| d.dust_type == 278).count(), 12);
    }

    /// The 985 Terraspark fan: gated localAI[1] != 1; 20+10+10 = 40 dust-107.
    /// localAI[1] == 1 → nothing.
    #[test]
    fn w4_g65_the_985_terraspark_fan() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(985)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40);
        assert!(active.iter().all(|d| d.dust_type == 107));
        let mut s = snap(985);
        s.local_ai1 = 1.0;
        let mut dust2 = DustPool::new();
        drain(&[s], &mut dust2, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert!(dust2.slots().iter().all(|d| !d.active));
    }

    /// The 985 fan's pull terms (`Projectile.cs:72171-72180`,
    /// `:72188-72197`, `:72205-72214`): each pass draws `num = NextFloat ×
    /// mul`, shifts the position by `base + num` and scales by `1 - num`
    /// (pass 2 base 0.2/mul 0.25, pass 3 base 0.5/mul 0.25) — the drain must
    /// match this dust-only replay (a08-050).
    #[test]
    fn w4_g65_the_985_pull_scale_uses_the_raw_num() {
        let w = world();
        let c = ctx();
        let s = snap(985);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[s], &mut dust, &mut rng, &c, &w);
        let mut ref_dust = DustPool::new();
        let mut ref_rng = UnifiedRandom::new(7);
        let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
        let rot_vec = rotation_vector(s.rot);
        for (count, rmin, rmax, pull_base, raw_mul) in [
            (20, 60.0f32, 85.0f32, 0.0f32, 1.0f32),
            (10, 70.0, 85.0, 0.2, 0.25),
            (10, 60.0, 75.0, 0.5, 0.25),
        ] {
            for _ in 0..count {
                let dir = ref_rng.next_float_direction();
                let num26 = 1.0 - dir.abs();
                let angle = s.rot + dir * (std::f32::consts::FRAC_PI_2) * 0.9;
                let radius = remap_f32(ref_rng.next_float(), 0.0, 1.0, rmin, rmax);
                let num = ref_rng.next_float() * raw_mul;
                let mut pos = center + rotation_vector(angle) * radius * s.scale;
                pos -= rot_vec * (pull_base + num) * 70.0 * s.scale;
                let _ = ref_rng.next_float();
                let vel = rotated_by(s.vel, dir * (std::f32::consts::FRAC_PI_4)) * 0.2 * ref_rng.next_float();
                let idx = ref_dust.new_dust_perfect(&mut ref_rng, &c, &w, pos, 107, Some(vel), 100, Color::default(), 1.4 * num26);
                let d = ref_dust.slot_mut(idx);
                d.position -= d.velocity * ref_rng.next_float() * 3.0;
                d.scale *= 1.0 - num;
            }
        }
        assert_eq!(rng, ref_rng);
        assert_eq!(dust.slots(), ref_dust.slots());
    }

    /// The 710 ballista burst: 2 dust-31 alpha 100 (gravity ON) + 10
    /// dust-6 + 5 dust-31 alpha 0 (all noGravity), every dust inside the
    /// resized 40×40 box centred on the corpse centre.
    #[test]
    fn w4_g65_the_710_ballista_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(710)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 17);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 7);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 10);
        // The first two keep gravity; the other 15 are noGravity.
        assert!(active[..2].iter().all(|d| !d.no_gravity && d.alpha == 100));
        assert!(active[2..].iter().all(|d| d.no_gravity));
    }

    /// The 662/685/680 flame trails: ≤16 dust-11 (the Next(2) gates skip
    /// some), all noGravity; the 680 adds one Red scale-1.6 dust-11.
    /// Determinism: identical replays are byte-equal.
    #[test]
    fn w4_g65_the_662_685_680_flame_trails() {
        let w = world();
        for kind in [662u16, 685, 680] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            let cap = if kind == 680 { 17 } else { 16 };
            assert!(active.len() <= cap, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == 11 && d.no_gravity), "kind {kind}");
            if kind == 680 {
                let red = active.iter().filter(|d| d.color == Color::new(255, 0, 0, 255)).count();
                assert_eq!(red, 1);
            }
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust2, &mut rng2, &ctx(), &w);
            assert_eq!(dust.slots(), dust2.slots());
            assert_eq!(rng, rng2);
        }
    }

    /// The 664-family DD2 explosion: base 74 dust (24× 31, 50× 6), T3 133
    /// dust (38× 31, 45× 6, 50× 270). The trailing gore census draws ride
    /// the same stream — determinism pins the whole arm.
    #[test]
    fn w4_g65_the_664_family_dd2_explosion() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(664)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 74);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 24);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 50);
        let mut s = snap(666);
        s.apprentice_t3 = true;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[s], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 133);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 38);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 45);
        assert_eq!(active.iter().filter(|d| d.dust_type == 270).count(), 50);
        // Determinism (the gore census draws included).
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(7);
        drain(&[s], &mut dust2, &mut rng2, &ctx(), &w);
        assert_eq!(dust.slots(), dust2.slots());
        assert_eq!(rng, rng2);
    }

    /// The 669 flameburst: 172 dust-4 — the first 12 alpha 100 scale 1.1
    /// with gravity, then 80 noGravity scale-1.2 / 80 gravity scale-0.8
    /// alternating pairs.
    #[test]
    fn w4_g65_the_669_flameburst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(669)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 172);
        assert!(active.iter().all(|d| d.dust_type == 4));
        assert!(active[..12]
            .iter()
            .all(|d| d.alpha == 100 && scale_from(d.scale, 1.1) && !d.no_gravity));
        assert_eq!(active[12..].iter().filter(|d| d.no_gravity).count(), 80);
        assert!(active[12..].iter().filter(|d| d.no_gravity).all(|d| scale_from(d.scale, 1.2)));
        assert!(active[12..].iter().filter(|d| !d.no_gravity).all(|d| scale_from(d.scale, 0.8)));
    }

    /// The 614: 10 dust-229, all noGravity.
    #[test]
    fn w4_g65_the_614_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(614)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 229 && d.no_gravity));
    }

    /// The 634/635 lunar flare: 40 pairs + 20 tail = 100 dust. The 634's
    /// big dust picks the 5-set, the 635's the 3-set (242/59/88); the mid
    /// dust is 255 (634) / 88 (635) with Crimson×0.5 = (110,10,30,127).
    #[test]
    fn w4_g65_the_634_635_lunar_flare() {
        let w = world();
        for kind in [634u16, 635] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 100, "kind {kind}");
            // Every big dust picks its kind's set (the mid type can also
            // appear there, so pin membership, not counts).
            let big_set: &[i32] = if kind == 635 { &[242, 59, 88] } else { &[242, 73, 72, 71, 255] };
            assert!(active.iter().all(|d| big_set.contains(&d.dust_type)), "kind {kind}");
            let mid: Vec<_> = active.iter().filter(|d| d.color == Color::new(110, 10, 30, 127)).collect();
            assert_eq!(mid.len(), 40, "kind {kind}");
            assert!(mid.iter().all(|d| d.fade_in == 1.0 && d.no_gravity));
        }
    }

    /// The 645: 4 dust-31 + 8 dust-229 = 12 dust (the gore census draws
    /// no dust); the 229s are all noGravity.
    #[test]
    fn w4_g65_the_645_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(645)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 12);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 4);
        assert_eq!(active.iter().filter(|d| d.dust_type == 229).count(), 8);
        assert!(active.iter().filter(|d| d.dust_type == 229).all(|d| d.no_gravity));
    }

    /// The 661 nebula blaze: 4 + 40 + 20 + 70 = 134 dust; 74 dust-240,
    /// 60 dust-62; the 4 head dusts keep gravity, the rest noGravity.
    #[test]
    fn w4_g65_the_661_nebula_blaze() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(661)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 134);
        assert_eq!(active.iter().filter(|d| d.dust_type == 240).count(), 74);
        assert_eq!(active.iter().filter(|d| d.dust_type == 62).count(), 60);
        assert!(active[..4].iter().all(|d| !d.no_gravity));
        assert!(active[4..].iter().all(|d| d.no_gravity));
        assert_eq!(active.iter().filter(|d| d.color == Color::new(110, 10, 30, 127)).count(), 20);
    }

    /// The 617 nebula arcanum: 4 + 60 + 10 + 10 = 84 dust; 14 dust-240,
    /// 40 dust-62, 30 dust-90 (Crimson×0.5, fadeIn 1).
    #[test]
    fn w4_g65_the_617_nebula_arcanum() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(617)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 84);
        assert_eq!(active.iter().filter(|d| d.dust_type == 240).count(), 14);
        assert_eq!(active.iter().filter(|d| d.dust_type == 62).count(), 40);
        let mid: Vec<_> = active.iter().filter(|d| d.dust_type == 90).collect();
        assert_eq!(mid.len(), 30);
        assert!(mid.iter().all(|d| d.fade_in == 1.0 && d.color == Color::new(110, 10, 30, 127)));
    }

    /// The 620/618/619 nebula sparks: the crystal-spark shape at the
    /// ai[0] type (618 folds 86 — the pre-dust ai write). Counts 10/10/20.
    #[test]
    fn w4_g65_the_nebula_sparks() {
        let w = world();
        let mut s = snap(620);
        s.ai0 = 86.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| matches!(d.dust_type, 86 | 87) && d.no_gravity));
        // The 618's ai0 snapshot is pre-write; the arm folds 86.
        let mut s = snap(618);
        s.ai0 = 0.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| matches!(d.dust_type, 86 | 87)));
        let mut s = snap(619);
        s.ai0 = 90.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| matches!(d.dust_type, 90 | 91) && d.no_gravity));
    }

    /// The 601 portal: 6 dust-263 at the centre, scale 2 noLight noGravity,
    /// A=255; ai0=0 → the orange hsl(0.12,1,0.5) arm, ai0=1 → the blue
    /// hsl(0.52,1,0.6) arm (the colours differ).
    #[test]
    fn w4_g65_the_601_portal() {
        let w = world();
        let mut s = snap(601);
        s.ai0 = 0.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 6);
        assert!(active.iter().all(|d| d.dust_type == 263 && d.scale == 2.0 && d.no_light && d.no_gravity && d.color.a == 255));
        let center = Vec2::new(s.pos.x + s.w as f32 * 0.5, s.pos.y + s.h as f32 * 0.5);
        assert!(active.iter().all(|d| d.position == center));
        let orange = active[0].color;
        let mut s = snap(601);
        s.ai0 = 1.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_ne!(active[0].color, orange);
    }

    /// The 596: 4 + 20 + 10 = 34 dust; 14 dust-31, 20 dust-27; the 4 head
    /// dusts keep gravity.
    #[test]
    fn w4_g65_the_596_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(596)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 34);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 14);
        assert_eq!(active.iter().filter(|d| d.dust_type == 27).count(), 20);
        assert!(active[..4].iter().all(|d| !d.no_gravity));
        assert!(active[4..].iter().all(|d| d.no_gravity));
    }

    /// The 539: 4 + 20 + 20 + 10 = 54 dust; 14 dust-31, 20 dust-176, 20
    /// dust-180; the 4 head dusts keep gravity.
    #[test]
    fn w4_g65_the_539_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(539)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 54);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 14);
        assert_eq!(active.iter().filter(|d| d.dust_type == 176).count(), 20);
        assert_eq!(active.iter().filter(|d| d.dust_type == 180).count(), 20);
        assert!(active[..4].iter().all(|d| !d.no_gravity));
        assert!(active[4..].iter().all(|d| d.no_gravity));
    }

    /// The 585/587 pair bursts: the 585 is 40 dust (20 pairs), all
    /// noGravity, alternating 26 (scale 1.3) / 27 (scale-2 arg); the 587 is
    /// 20 dust (10 pairs) of 76 with the hsl colour A=200 (scale 0.9 /
    /// 1.1-arg).
    #[test]
    fn w4_g65_the_585_587_pairs() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(585)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40);
        assert_eq!(active.iter().filter(|d| d.dust_type == 26).count(), 20);
        assert_eq!(active.iter().filter(|d| d.dust_type == 27).count(), 20);
        assert!(active.iter().all(|d| d.no_gravity));
        assert!(active.iter().filter(|d| d.dust_type == 26).all(|d| d.scale == 1.3));
        let mut s = snap(587);
        s.ai1 = 0.3;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        // `Projectile.cs:73982-73995` — TEN pairs (20 dust), not 20 pairs.
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 76 && d.no_gravity && d.color.a == 200));
        assert_eq!(active.iter().filter(|d| d.scale == 0.9).count(), 10);
        assert_eq!(active.iter().filter(|d| scale_from(d.scale, 1.1)).count(), 10);
    }

    /// The 590 shadowflame: 10 dust, type 165 default / 31 when ai[2]==1;
    /// all noGravity scale 1.5. The three gore census draws ride after.
    #[test]
    fn w4_g65_the_590_shadowflame() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(590)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 165 && d.no_gravity && scale_from(d.scale, 1.5)));
        let mut s = snap(590);
        s.ai2 = 1.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert!(active.iter().all(|d| d.dust_type == 31));
    }

    /// The 676: 120 dust of types 4/256, fadeIn 0.5 noLight; the type-4
    /// ones carry (80,170,40,120); every dust with post-kick Y>0 was
    /// flipped (final Y ≤ 0).
    #[test]
    fn w4_g65_the_676_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(676)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 120);
        assert!(active.iter().all(|d| matches!(d.dust_type, 4 | 256) && d.fade_in == 0.5 && d.no_light));
        assert!(active.iter().filter(|d| d.dust_type == 4).all(|d| d.color == Color::new(80, 170, 40, 120)));
        assert!(active.iter().all(|d| d.velocity.y <= 0.0));
    }

    /// The 405/410 chlorophyte rings: 20/10 dust-212, noGravity scale 0.7,
    /// every dust r×scale from the centre (the 410's r =
    /// (int)(10×ai[1])); an exact-centre spawn normalizes to NaN (the C#
    /// `Vector2.Normalize` at `:74210`/`:74283` is unguarded).
    #[test]
    fn w4_g65_the_405_410_chlorophyte_rings() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(405)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 212 && d.no_gravity && d.scale == 0.7));
        let center = Vec2::new(105.0, 105.0);
        // The radius is r×scale. C# normalizes UNGUARDED (`:74210`): an
        // exact-centre spawn yields NaN and is culled, it never stays at the
        // centre. The port's glam `normalize` yields the same NaN.
        assert!(active.iter().all(|d| {
            let len = (d.position - center).length();
            (len - 10.0).abs() < 0.01 || len.is_nan()
        }));
        let mut s = snap(410);
        s.ai1 = 1.5;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| {
            let len = (d.position - center).length();
            (len - 15.0).abs() < 0.01 || len.is_nan()
        }));
    }

    /// The 501: 20 dust-188, gravity ON, scale 1.5 (the gore census draws
    /// no dust).
    #[test]
    fn w4_g65_the_501_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(501)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 188 && !d.no_gravity && scale_from(d.scale, 1.5)));
    }

    /// The 452/454: 84/127 dust; the 452 = 4 dust-31 (gravity) + 80
    /// dust-229; the 454 = 7 dust-31 (gravity) + 120 dust-229, every
    /// dust-229 noGravity.
    #[test]
    fn w4_g65_the_452_454_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(452)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 84);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 4);
        assert!(active[..4].iter().all(|d| !d.no_gravity));
        assert!(active[4..].iter().all(|d| d.dust_type == 229 && d.no_gravity));
        let mut dust = DustPool::new();
        drain(&[snap(454)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 127);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 7);
        assert!(active[..7].iter().all(|d| !d.no_gravity));
        assert!(active[7..].iter().all(|d| d.dust_type == 229 && d.no_gravity));
    }

    /// The 467/468: 84/64 dust; the 467 = 14 dust-31 + 70 dust-6, the 468
    /// = 14 dust-31 + 50 dust-27; the fadeIn-2.5 mids number 30/20.
    #[test]
    fn w4_g65_the_467_468_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(467)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 84);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 14);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 70);
        assert_eq!(active.iter().filter(|d| d.fade_in == 2.5).count(), 30);
        let mut dust = DustPool::new();
        drain(&[snap(468)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 64);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 14);
        assert_eq!(active.iter().filter(|d| d.dust_type == 27).count(), 50);
        assert_eq!(active.iter().filter(|d| d.fade_in == 2.5).count(), 20);
    }

    /// The 485/484: 15 dust-6 / 5 dust-78, all noGravity; the 484 scale
    /// 0.85.
    #[test]
    fn w4_g65_the_485_484_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(485)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 15);
        assert!(active.iter().all(|d| d.dust_type == 6 && d.no_gravity));
        let mut dust = DustPool::new();
        drain(&[snap(484)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 5);
        assert!(active.iter().all(|d| d.dust_type == 78 && d.no_gravity && d.scale == 0.85));
    }

    /// The 483: 20 dust-78 + 7 dust-31 + 6 dust-6 = 33 dust; the 31s
    /// scale 0.9 with gravity, the 6-pair seconds keep gravity too.
    #[test]
    fn w4_g65_the_483_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(483)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 33);
        assert_eq!(active.iter().filter(|d| d.dust_type == 78).count(), 20);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 7);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 6);
        assert!(active.iter().filter(|d| d.dust_type == 31).all(|d| d.scale == 0.9 && !d.no_gravity));
        assert!(active.iter().filter(|d| d.dust_type == 78).all(|d| d.no_gravity));
    }

    /// The 523: 25 dust-256, noGravity, alpha = the corpse's alpha, the
    /// speed ≤ 2.9 (Next(1,30)×0.1).
    #[test]
    fn w4_g65_the_523_burst() {
        let w = world();
        let mut s = snap(523);
        s.alpha = 120;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 25);
        assert!(active.iter().all(|d| d.dust_type == 256 && d.no_gravity && d.alpha == 120));
        assert!(active.iter().all(|d| d.velocity.length() <= 2.91));
    }

    /// The 521: 20 dust of types 254/255, all noGravity.
    #[test]
    fn w4_g65_the_521_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(521)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| matches!(d.dust_type, 254 | 255) && d.no_gravity));
    }

    /// The 459/709: scale < 1 → 13 dust (3× 31 + 10× 226) on the original
    /// box; scale >= 1 → 37 dust (7× 31 + 30× 226) on the 144 resize.
    #[test]
    fn w4_g65_the_459_709_bursts() {
        let w = world();
        for kind in [459u16, 709] {
            let mut s = snap(kind);
            s.scale = 0.5;
            let mut dust = DustPool::new();
            drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 13, "kind {kind} small");
            assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 3);
            assert_eq!(active.iter().filter(|d| d.dust_type == 226).count(), 10);
            let mut s = snap(kind);
            s.scale = 1.0;
            let mut dust = DustPool::new();
            drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 37, "kind {kind} big");
            assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 7);
            assert_eq!(active.iter().filter(|d| d.dust_type == 226).count(), 30);
            assert!(active.iter().filter(|d| d.dust_type == 226).all(|d| d.no_gravity));
        }
    }

    /// The 459/709 arms run the same dust ring and nothing else: the 0-or-2
    /// gores (`Projectile.cs:74755-74762`) are `gore_death_arms`'s
    /// `kill_row_gores` and the 709's `30 * Next(2, 6)` (`:74777`) is
    /// `sky_dragons_fury_kill`'s (`projectile.rs:47150`), so both kinds must
    /// leave the same stream and dust (a08-046).
    #[test]
    fn w4_g65_the_459_709_gores_and_timeleft_belong_to_the_gore_lane() {
        let w = world();
        for scale in [0.5f32, 1.0] {
            let mut s459 = snap(459);
            s459.scale = scale;
            let mut s709 = snap(709);
            s709.scale = scale;
            let mut d459 = DustPool::new();
            let mut r459 = UnifiedRandom::new(7);
            drain(&[s459], &mut d459, &mut r459, &ctx(), &w);
            let mut d709 = DustPool::new();
            let mut r709 = UnifiedRandom::new(7);
            drain(&[s709], &mut d709, &mut r709, &ctx(), &w);
            assert_eq!(r459, r709, "scale {scale}: no gore/Next(2,6) draws in the 709 arm");
            assert_eq!(d459.slots(), d709.slots(), "scale {scale}");
        }
    }

    /// The 639/640 moonlord arrow: Next(5,10) dust-220, noGravity scale
    /// 0.5, each position the midpoint of its spawn and the centre.
    #[test]
    fn w4_g65_the_639_640_moonlord_dust() {
        let w = world();
        for kind in [639u16, 640] {
            let mut probe = UnifiedRandom::new(7);
            let count = probe.next_range(5, 10);
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count as usize, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == 220 && d.no_gravity && scale_from(d.scale, 0.5)));
        }
    }

    /// The 682: 22 dust-272, GRAVITY ON (no noGravity write), scale 0.5.
    #[test]
    fn w4_g65_the_682_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(682)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 22);
        assert!(active.iter().all(|d| d.dust_type == 272 && !d.no_gravity && scale_from(d.scale, 0.5)));
    }

    /// The 449: Next(3,7) dust-228, noGravity scale 2.1.
    #[test]
    fn w4_g65_the_449_burst() {
        let w = world();
        let mut probe = UnifiedRandom::new(7);
        let count = probe.next_range(3, 7);
        let mut dust = DustPool::new();
        drain(&[snap(449)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), count as usize);
        // type 228 takes the `:214-252` `scale *= 0.7` tweak, so the grid is
        // around 2.1 * 0.7 = 1.47.
        assert!(active.iter().all(|d| d.dust_type == 228 && d.no_gravity && scale_from(d.scale, 2.1 * 0.7)));
    }

    /// The 448/616: 84 dust each (4× 31 gravity + 80× 228/229 noGravity);
    /// the 616's pairs are BOTH alpha 200.
    #[test]
    fn w4_g65_the_448_616_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(448)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 84);
        assert_eq!(active.iter().filter(|d| d.dust_type == 228).count(), 80);
        assert!(active[..4].iter().all(|d| d.dust_type == 31 && !d.no_gravity));
        assert!(active[4..].iter().all(|d| d.no_gravity));
        let mut dust = DustPool::new();
        drain(&[snap(616)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 84);
        assert_eq!(active.iter().filter(|d| d.dust_type == 229).count(), 80);
        assert!(active[4..].iter().all(|d| d.no_gravity && d.alpha == 200));
    }

    /// The 836/1092: 3 dust-31 White noGravity / 6 dust-269 White noLight.
    #[test]
    fn w4_g65_the_836_1092_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(836)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 3);
        assert!(active.iter().all(|d| d.dust_type == 31 && d.no_gravity && d.color == Color::WHITE && scale_from(d.scale, 0.8)));
        let mut dust = DustPool::new();
        drain(&[snap(1092)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 6);
        // dust-269 also takes the `scale *= 0.7` tweak: grid around 0.84.
        assert!(active.iter().all(|d| d.dust_type == 269 && d.no_light && d.color == Color::WHITE && scale_from(d.scale, 1.2 * 0.7)));
    }

    /// The 424-426: 8 + 64 + 5 = 77 dust; 8 dust-31 gravity, 64 dust-6
    /// noGravity, 5 SelectRandom(6,259,158) alpha 200 (gravity ON).
    #[test]
    fn w4_g65_the_424_426_bursts() {
        let w = world();
        for kind in [424u16, 425, 426] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 77, "kind {kind}");
            assert!(active[..8].iter().all(|d| d.dust_type == 31 && !d.no_gravity));
            assert!(active[8..72].iter().all(|d| d.dust_type == 6 && d.no_gravity));
            assert!(active[72..].iter().all(|d| matches!(d.dust_type, 6 | 259 | 158) && d.alpha == 200 && !d.no_gravity));
        }
    }

    /// A05 C0417 — the 424-426 burst is split into the pre-gore prefix
    /// (`:75256-75270`: 8 dust-31 + 32 dust-6 pairs = 72) and the post-Damage
    /// trailing fan (`:75285-75294`: 5 SelectRandom(6,259,158) alpha 200).
    /// The pool drains `death_424_prefix` before the 2 gores + Damage() and
    /// `death_424_tail` after; running both in order equals the full drain.
    #[test]
    fn a5_c0417_424_split_prefix_and_tail() {
        let w = world();
        let s = snap(424);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        death_424_prefix(&s, &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 72, "prefix: 8 dust-31 + 32 pairs of dust-6");
        assert!(active[..8].iter().all(|d| d.dust_type == 31 && !d.no_gravity));
        assert!(active[8..].iter().all(|d| d.dust_type == 6 && d.no_gravity));
        assert!(active.iter().all(|d| d.alpha != 200), "fan is not in the prefix");

        death_424_tail(&s, &mut dust, &mut rng, &ctx(), &w);
        let all: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(all.len(), 77);
        assert!(all[72..].iter().all(|d| matches!(d.dust_type, 6 | 259 | 158)
            && d.alpha == 200
            && !d.no_gravity));

        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(7);
        drain(&[s], &mut dust2, &mut rng2, &ctx(), &w);
        assert_eq!(dust.slots(), dust2.slots(), "prefix + tail == full drain");
        assert_eq!(rng, rng2, "prefix + tail draws == full drain draws");
    }

    /// The 1037/1049: dry → 6 + 48 + 4 = 58 dust; wet → only the 6 dust-31
    /// (the gore census draws ride either way — determinism pins them).
    #[test]
    fn w4_g65_the_1037_1049_cursed_flame() {
        let w = world();
        for kind in [1037u16, 1049] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 58, "kind {kind} dry");
            assert!(active[..6].iter().all(|d| d.dust_type == 31 && !d.no_gravity));
            assert!(active[6..54].iter().all(|d| d.dust_type == 6 && d.no_gravity));
            let mut s = snap(kind);
            s.wet = true;
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[s], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 6, "kind {kind} wet");
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[s], &mut dust2, &mut rng2, &ctx(), &w);
            assert_eq!(dust.slots(), dust2.slots());
            assert_eq!(rng, rng2);
        }
    }

    /// The 399: 5 dust-12 Red + 10 dust-31 + 40 dust-6 = 55 dust; the
    /// pair-seconds keep gravity.
    #[test]
    fn w4_g65_the_399_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(399)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 55);
        assert!(active[..5].iter().all(|d| d.dust_type == 12 && d.color == Color::new(255, 0, 0, 255)));
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 10);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 40);
        assert_eq!(active[15..].iter().filter(|d| d.no_gravity).count(), 20);
    }

    /// The 323: 20 dust-7; the noGravity ones scale 1.3, the gravity ones
    /// 0.8.
    #[test]
    fn w4_g65_the_323_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(323)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 7));
        assert!(active.iter().all(|d| (d.no_gravity && d.scale == 1.3) || (!d.no_gravity && d.scale == 0.8)));
    }

    /// The 589: 30 dust-11, A=100, the ai1 colour ladder; the first 10
    /// noGravity.
    #[test]
    fn w4_g65_the_589_burst() {
        let w = world();
        let mut s = snap(589);
        s.ai1 = 3.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 30);
        assert!(active.iter().all(|d| d.dust_type == 11 && d.color == Color::new(255, 215, 0, 100)));
        assert!(active[..10].iter().all(|d| d.no_gravity));
        assert!(active[10..].iter().all(|d| !d.no_gravity));
        // `:75685-75688` — ai1 == 1 is XNA `Color.Green` = (0, 128, 0, 255),
        // A=100 (not the byte-saturated (0, 255, 0)).
        let mut s = snap(589);
        s.ai1 = 1.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert!(active.iter().all(|d| d.color == Color::new(0, 128, 0, 100)));
        // The exact-equality gate: ai1 = 1.5 keeps Red.
        let mut s = snap(589);
        s.ai1 = 1.5;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert!(active.iter().all(|d| d.color == Color::new(255, 0, 0, 100)));
    }

    /// The 311/316: 5 dust-189/195, scale 0.85 noGravity.
    #[test]
    fn w4_g65_the_311_316_bursts() {
        let w = world();
        for (kind, dust_type) in [(311u16, 189), (316, 195)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 5);
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.scale == 0.85 && d.no_gravity));
        }
    }

    /// The 1097/229: 6 dust-6 / 25 dust-157 (noGravity scale 1.5); the
    /// owner-gated spawn bursts draw nothing here.
    #[test]
    fn w4_g65_the_1097_229_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(1097)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 6);
        assert!(active.iter().all(|d| d.dust_type == 6));
        let mut dust = DustPool::new();
        drain(&[snap(229)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 25);
        assert!(active.iter().all(|d| d.dust_type == 157 && d.no_gravity && d.scale == 1.5));
    }

    /// The 270/837: 40 dust (20 pairs); the seconds are dust-5 scale 1.5
    /// (270) / dust-6 scale 2 (837).
    #[test]
    fn w4_g65_the_270_837_pairs() {
        let w = world();
        for (kind, second_type, second_scale) in [(270u16, 5, 1.5f32), (837, 6, 2.0)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 40, "kind {kind}");
            assert_eq!(active.iter().filter(|d| d.dust_type == 26).count(), 20);
            // The 837's dust-6 takes the `scale *= 0.7` tweak; dust-5 does not.
            let effective = if kind == 837 { second_scale * 0.7 } else { second_scale };
            assert!(active.iter().filter(|d| d.dust_type == second_type).all(|d| scale_from(d.scale, effective) && d.no_gravity));
        }
    }

    /// The 178/289 confetti: 85/30 dust of types 139-142; the gore census
    /// draws ride the same stream (determinism).
    #[test]
    fn w4_g65_the_178_289_confetti() {
        let w = world();
        for (kind, count) in [(178u16, 85), (289, 30)] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind}");
            assert!(active.iter().all(|d| (139..=142).contains(&d.dust_type)), "kind {kind}");
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust2, &mut rng2, &ctx(), &w);
            assert_eq!(dust.slots(), dust2.slots());
            assert_eq!(rng, rng2);
        }
    }

    /// The trail walks: ai0=30/ai1=0 → 30 steps, steps 1..29 spawn 4
    /// each = 116 dust; ai1 >= 10 → nothing. Types 3/239/30/129.
    #[test]
    fn w4_g65_the_trail_walks() {
        let w = world();
        for (kind, dust_type) in [(475u16, 3), (505, 239), (506, 30), (171, 129)] {
            let mut s = snap(kind);
            s.ai0 = 30.0;
            s.ai1 = 0.0;
            let mut dust = DustPool::new();
            drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 116, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity), "kind {kind}");
            let mut s = snap(kind);
            s.ai1 = 10.0;
            let mut dust = DustPool::new();
            drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            assert!(dust.slots().iter().all(|d| !d.active), "kind {kind} gated");
        }
    }

    /// The 117/166: 10 dust-26 defaults / 10 dust-76 noGravity.
    #[test]
    fn w4_g65_the_117_166_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(117)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 26));
        let mut dust = DustPool::new();
        drain(&[snap(166)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 76 && d.no_gravity));
    }

    /// The 99-family default arm: 30 dust of the kind-switch type; the
    /// Next(2) gate scales some ×1.4.
    #[test]
    fn w4_g65_the_99_family_default() {
        let w = world();
        for (kind, dust_type) in [(99u16, 1), (1013, 243), (727, 40), (1014, 12), (1021, 323), (1048, 322)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 30, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == dust_type), "kind {kind}");
            // The spawn's default scale is (1+Next(-20,21)*0.01); the gate
            // multiplies some by 1.4 — so the range is [0.8, 1.68].
            assert!(active.iter().all(|d| d.scale >= 0.79 && d.scale <= 1.69), "kind {kind}");
        }
    }

    /// The 1054/1055: 20 dust-30 / 50 dust-192 (noGravity, the grey
    /// colour, scale 1.5).
    #[test]
    fn w4_g65_the_1054_1055_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(1054)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 30));
        let mut dust = DustPool::new();
        drain(&[snap(1055)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 50);
        assert!(active.iter().all(|d| d.dust_type == 192 && d.no_gravity && d.color == Color::new(100, 100, 100, 100)));
    }

    /// The 1005/763: 10 dust-1 / 4 dust-40 (noGravity); the scale gates
    /// ride the randomized base (range checks).
    #[test]
    fn w4_g65_the_1005_763_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(1005)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 1));
        let mut dust = DustPool::new();
        drain(&[snap(763)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 4);
        assert!(active.iter().all(|d| d.dust_type == 40 && d.no_gravity));
    }

    /// The 772 geode: 6 dust-1 + 27 dust-86..90 (noGravity fadeIn 1.1, the
    /// last 7 noLight); the 4 loot census draws ride the stream
    /// (determinism).
    #[test]
    fn w4_g65_the_772_geode() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(772)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 33);
        assert_eq!(active.iter().filter(|d| d.dust_type == 1).count(), 6);
        let gems: Vec<_> = active.iter().filter(|d| (86..=90).contains(&d.dust_type)).collect();
        assert_eq!(gems.len(), 27);
        assert!(gems.iter().all(|d| d.no_gravity && d.fade_in == 1.1));
        assert_eq!(gems.iter().filter(|d| d.no_light).count(), 7);
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(7);
        drain(&[snap(772)], &mut dust2, &mut rng2, &ctx(), &w);
        assert_eq!(dust.slots(), dust2.slots());
        assert_eq!(rng, rng2);
    }

    /// The 723/724-family: 10 dust each (88 / 58 / 57); the 3-gore rows
    /// (`Projectile.cs:76717-76722` / `:76752-76760`) are spawned by
    /// `gore_death_arms`'s 723 / 724|725|726|907|1133 arms
    /// (`projectile_gore_i::shadow_kill_gores` / `falling_star_kill_gores`),
    /// which own their shared-stream draws; this dust-lane witness replays
    /// only the arm's dust internals (no gore census here, c2018/a08-072).
    #[test]
    fn w4_g65_the_723_family() {
        let w = world();
        let c = ctx();
        for (kind, dust_type) in [(723u16, 88), (724, 58), (725, 58), (726, 58), (907, 58), (1133, 57)] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &c, &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 10, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == dust_type), "kind {kind}");
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust2, &mut rng2, &c, &w);
            assert_eq!(dust.slots(), dust2.slots());
            assert_eq!(rng, rng2);
            // Dust-lane replay: the 3-gore rows are spawned (and their draws
            // spent) by `gore_death_arms`'s `projectile_gore_i` arms, so this
            // drain must spend only its own dust internals.
            let mut ref_dust = DustPool::new();
            let mut ref_rng = UnifiedRandom::new(7);
            let s = snap(kind);
            for _ in 0..10 {
                if kind == 723 {
                    let idx = ref_dust.new_dust_direct(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 88, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 1.2);
                    let d = ref_dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.velocity.x *= 2.0;
                } else {
                    let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, dust_type, s.vel.x * 0.1, s.vel.y * 0.1, 150, Color::default(), 1.2);
                    if kind == 907 {
                        ref_dust.slot_mut(idx).velocity *= 0.75;
                    }
                }
            }
            assert_eq!(rng, ref_rng, "kind {kind}: dust lane spends only its own internals");
            assert_eq!(dust.slots(), ref_dust.slots(), "kind {kind}");
        }
    }

    /// The 1053 lava boulder: the dust + 4-gore body lives in `boulder_kill`
    /// (`lava_death_dust` / `lava_death_gore`, `projectile_ai_boulder.rs:2588`
    /// / `:2562`; `Projectile.cs:76405-76451`); the death-dust arm was a
    /// duplicate and is dropped (c2018; the d3 keep-one,
    /// `projectile_ai_boulder.rs` module doc :75-83), so the snapshot drain
    /// spends nothing for 1053.
    #[test]
    fn w4_g65_the_1053_lava_boulder() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        drain(&[snap(1053)], &mut dust, &mut rng, &ctx(), &w);
        assert!(dust.slots().iter().all(|d| !d.active), "1053 is the boulder lane's");
        assert_eq!(rng, before, "no draw at the drain");
    }

    /// The 1098/1123: 50 dust-306, the (100,210,255,127) colour.
    #[test]
    fn w4_g65_the_1098_1123_bursts() {
        let w = world();
        for kind in [1098u16, 1123] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 50, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == 306 && d.color == Color::new(100, 210, 255, 127)));
        }
    }

    /// The 1020/1105: 15 + 10 + 3 = 28 dust (31/228/226), all Transparent;
    /// the 228/226 noGravity, the 31 gravity. The corner gore census
    /// rides the stream (determinism).
    #[test]
    fn w4_g65_the_1020_1105_bursts() {
        let w = world();
        for kind in [1020u16, 1105] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 28, "kind {kind}");
            assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 15);
            assert_eq!(active.iter().filter(|d| d.dust_type == 228).count(), 10);
            assert_eq!(active.iter().filter(|d| d.dust_type == 226).count(), 3);
            assert!(active.iter().all(|d| d.color == Color::TRANSPARENT));
            assert!(active[..15].iter().all(|d| !d.no_gravity));
            assert!(active[15..].iter().all(|d| d.no_gravity));
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust2, &mut rng2, &ctx(), &w);
            assert_eq!(dust.slots(), dust2.slots());
            assert_eq!(rng, rng2);
        }
    }

    /// The 1085/1080: 10 dust-330 / 30 dust-329; the 1080's scale gate
    /// gives [0.5,1.2] ranges.
    #[test]
    fn w4_g65_the_1085_1080_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(1085)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 330));
        let mut dust = DustPool::new();
        drain(&[snap(1080)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 30);
        assert!(active.iter().all(|d| d.dust_type == 329 && d.scale >= 0.49 && d.scale <= 1.21));
    }

    /// The 1038/1036/756/961 Perfect rings: 4/3/40+1/4 dust, all noGravity
    /// (the 756/961 alpha 100 scale 1). The 756's `num += 0.025f` f32
    /// accumulation lands 40 steps at ~0.9999996 < 1, so the loop takes the
    /// 41st iteration (`Projectile.cs:72254-72265`).
    #[test]
    fn w4_g65_the_perfect_rings() {
        let w = world();
        for (kind, count, dust_type) in [(1038u16, 4, 166), (1036, 3, 5), (756, 41, 5), (961, 4, 16)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == dust_type), "kind {kind}");
            if kind == 1038 || kind == 1036 {
                assert!(active.iter().all(|d| d.no_gravity), "kind {kind}");
            } else {
                assert!(active.iter().all(|d| d.alpha == 100 && d.scale == 1.0), "kind {kind}");
            }
        }
    }

    /// The gem bolts: 15 dust of kind−121+86 (597 → 262); the AoE feature
    /// (ai0 bit 3 = 8.0) adds 30 more = 45. All noGravity in the base 15.
    #[test]
    fn w4_g65_the_gem_bolts() {
        let w = world();
        for kind in [121u16, 122, 123, 124, 125, 126, 597] {
            let dust_type = if kind == 597 { 262 } else { kind as i32 - 121 + 86 };
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 15, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity), "kind {kind}");
            let mut s = snap(kind);
            // `AoeExplosion` is bit 3 of the `FloatIntUnion` word
            // (`Projectile.cs:37-77`, `FloatIntUnion.cs:14-16`; the gate is
            // `:77025`) — NOT the float value 8.0.
            s.ai0 = f32::from_bits(crate::projectile::GemStaffFeatures::AOE_EXPLOSION);
            let mut dust = DustPool::new();
            drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 45, "kind {kind} aoe");
        }
    }

    /// The 1115: count = 10+(int)(20×Remap(ai0,0,60,0,1)); ai0=0 → 10,
    /// ai0=60 → 30; all dust-197 noGravity.
    #[test]
    fn w4_g65_the_1115_burst() {
        let w = world();
        for (ai0, count) in [(0.0f32, 10), (60.0, 30), (30.0, 20)] {
            let mut s = snap(1115);
            s.ai0 = ai0;
            let mut dust = DustPool::new();
            drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "ai0 {ai0}");
            assert!(active.iter().all(|d| d.dust_type == 197 && d.no_gravity));
        }
    }

    /// The 379/377: 5 dust-171, noGravity fadeIn 1.5, scale in [0.1,0.9].
    #[test]
    fn w4_g65_the_379_377_bursts() {
        let w = world();
        for kind in [379u16, 377] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 5, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == 171 && d.no_gravity && d.fade_in == 1.5));
            assert!(active.iter().all(|d| d.scale >= 0.09 && d.scale <= 0.91));
        }
    }

    /// The 281/240 bomb dust: 20 dust-31 + 20 dust-6 = 40; the 281's
    /// ai0==−3 gate spawns nothing. The 162: 20 + 50 + 10 = 80. The 281's
    /// `damage > 0` tail (`:77389-77402`) draws NOTHING — the stream and the
    /// emitted bodies are identical at damage 0 and damage 5 (the 128-resize
    /// + `Damage()` are slot state, `projectile_ai_style49::bunny_kill`'s).
    #[test]
    fn w4_g65_the_bomb_bursts() {
        let w = world();
        for kind in [281u16, 240] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 40, "kind {kind}");
            assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 20);
            assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 20);
        }
        // The `damage > 0` gate is draw-neutral (`:77389`): same 20 explicit
        // gore draws + the same dust bodies, same RNG end state.
        let mut with_damage = snap(281);
        with_damage.damage = 5;
        let mut a = DustPool::new();
        let mut ra = UnifiedRandom::new(7);
        drain(&[snap(281)], &mut a, &mut ra, &ctx(), &w);
        let mut b = DustPool::new();
        let mut rb = UnifiedRandom::new(7);
        drain(&[with_damage], &mut b, &mut rb, &ctx(), &w);
        assert_eq!(ra, rb, ":77389 — the resize draws nothing");
        assert_eq!(
            a.slots().iter().filter(|d| d.active).count(),
            b.slots().iter().filter(|d| d.active).count()
        );
        let mut s = snap(281);
        s.ai0 = -3.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert!(dust.slots().iter().all(|d| !d.active));
        let mut dust = DustPool::new();
        drain(&[snap(162)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 80);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 20);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 60);
    }

    /// The 282: 10 dust-171 noGravity fadeIn 1.5.
    #[test]
    fn w4_g65_the_282_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(282)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 171 && d.no_gravity && d.fade_in == 1.5));
    }

    /// The 660/638: Next(4,10) dust-180 / Next(2,5) dust-229, noGravity.
    #[test]
    fn w4_g65_the_660_638_bursts() {
        let w = world();
        let mut probe = UnifiedRandom::new(7);
        let count = probe.next_range(4, 10);
        let mut dust = DustPool::new();
        drain(&[snap(660)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), count as usize);
        assert!(active.iter().all(|d| d.dust_type == 180 && d.no_gravity && d.scale == 2.0));
        let mut probe = UnifiedRandom::new(7);
        let count = probe.next_range(2, 5);
        let mut dust = DustPool::new();
        drain(&[snap(638)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), count as usize);
        assert!(active.iter().all(|d| d.dust_type == 229 && d.no_gravity));
    }

    /// The 411-414: 5 dust of type 9/11/19, noGravity.
    #[test]
    fn w4_g65_the_411_414_bursts() {
        let w = world();
        for (kind, dust_type) in [(411u16, 9), (412, 11), (413, 19), (414, 11)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 5, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == dust_type && d.no_gravity), "kind {kind}");
        }
    }

    /// The 583/584: 10 dust-4 with the green/pink colour.
    #[test]
    fn w4_g65_the_583_584_bursts() {
        let w = world();
        for (kind, color) in [(583u16, Color::new(20, 250, 20, 240)), (584, Color::new(250, 20, 120, 240))] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 10, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == 4 && d.color == color), "kind {kind}");
        }
    }

    /// The 514: 10 dust-31 + 12-to-18 dust-6 (the Next(2) third-dust gate).
    #[test]
    fn w4_g65_the_514_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(514)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 10);
        let sixes = active.iter().filter(|d| d.dust_type == 6).count();
        assert!((12..=18).contains(&sixes));
    }

    /// The 69/70/621: 5 dust-13 + 30 dust-33/52/266 = 35.
    #[test]
    fn w4_g65_the_69_70_621_bursts() {
        let w = world();
        for (kind, dust_type) in [(69u16, 33), (70, 52), (621, 266)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 35, "kind {kind}");
            assert_eq!(active.iter().filter(|d| d.dust_type == 13).count(), 5);
            assert_eq!(active.iter().filter(|d| d.dust_type == dust_type).count(), 30);
        }
    }

    /// The 712/962: Next(6,12) dust-15 / 20 dust-16; determinism over the
    /// dust-only 712 arm (the 3 gores are `gore_death_arms`'s `kill712_gores`).
    #[test]
    fn w4_g65_the_712_962_bursts() {
        let w = world();
        let mut probe = UnifiedRandom::new(7);
        let count = probe.next_range(6, 12);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(712)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), count as usize);
        assert!(active.iter().all(|d| d.dust_type == 15 && d.no_gravity));
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(7);
        drain(&[snap(712)], &mut dust2, &mut rng2, &ctx(), &w);
        assert_eq!(dust.slots(), dust2.slots());
        assert_eq!(rng, rng2);
        let mut dust = DustPool::new();
        drain(&[snap(962)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 16 && d.alpha == 100 && d.scale == 1.0));
    }

    /// The 370/371: 5 dust-13 (the 30 gore rows draw no dust); the gore
    /// census determinism.
    #[test]
    fn w4_g65_the_370_371_bursts() {
        let w = world();
        for kind in [370u16, 371] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 5, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == 13));
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[snap(kind)], &mut dust2, &mut rng2, &ctx(), &w);
            assert_eq!(rng, rng2);
        }
    }

    /// The 1023/312: 1023 emits NOTHING on the deferred death-dust lane
    /// (C0082: its particle + 8 gores + 40 dust-31 + Damage are all inline in
    /// `gore_death_arms`'s 1023 arm; see
    /// `a5_c0082_dead_cells_barrel_dust_inline_and_dead_lane_silent`); the
    /// 312 is 30 dust-31 + 40 dust-6 = 70; determinism over the arms (the
    /// gores are `gore_death_arms`'s `barrel_gores` / `kill312_gores`).
    #[test]
    fn w4_g65_the_1023_312_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(1023)], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 0, "1023 death-dust lane is silent (C0082)");
        assert_eq!(rng, UnifiedRandom::new(7), "1023 death-dust lane spends no RNG");
        let mut dust = DustPool::new();
        drain(&[snap(312)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 70);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 30);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 40);
    }

    /// C0082 — the 1023 DeadCellsBarrel's 40-dust-31 loop is owned inline by
    /// `gore_death_arms`'s 1023 arm (after `barrel_gores`, before `Damage`):
    /// `death_bursts` emits no dust and spends no RNG for 1023 (the old arm
    /// re-ran the 126-draw DeadCellsBarrelExplosion body and drew the dust
    /// before the 8 gores), and [`dead_cells_barrel_dust_inline`] replays the
    /// C# `:78589-78593` loop (40× Direct dust-31 at the resized box,
    /// velocity = SafeNormalize(position - Center) × NextFloat × 8) on the
    /// shared stream.
    #[test]
    fn a5_c0082_dead_cells_barrel_dust_inline_and_dead_lane_silent() {
        let w = world();
        let c = ctx();
        // The deferred death-dust lane emits nothing and draws nothing.
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(1023)], &mut dust, &mut rng, &c, &w);
        assert!(
            dust.slots().iter().all(|d| !d.active),
            "1023 death-dust lane must stay silent (C0082)"
        );
        assert_eq!(
            rng,
            UnifiedRandom::new(7),
            "1023 death-dust lane must spend no RNG (no duplicate particle body)"
        );
        // Inline helper: snapshot from the 192×192 resized slot (`position` /
        // `width` / `height` read after `:78574-78579`).
        let mut s = snap(1023);
        s.pos = Vec2::new(82.0, 97.0);
        s.w = 192;
        s.h = 192;
        let center = Vec2::new(s.pos.x + 96.0, s.pos.y + 96.0);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        dead_cells_barrel_dust_inline(&s, &mut dust, &mut rng, &c, &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40, "40× dust-31 at the resized box");
        assert!(active.iter().all(|d| d.dust_type == 31));
        // Independent replay of the C# `:78589-78593` body on the same stream.
        let mut ref_dust = DustPool::new();
        let mut ref_rng = UnifiedRandom::new(7);
        for _ in 0..40 {
            let idx = ref_dust.new_dust_direct(
                &mut ref_rng, &c, &w, s.pos, 192, 192, 31, 0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = ref_dust.slot_mut(idx);
            let dir = safe_normalize(d.position - center);
            d.velocity = dir * ref_rng.next_float() * 8.0;
        }
        assert_eq!(
            rng, ref_rng,
            "1023 inline dust spends Direct internals + one NextFloat per dust"
        );
        assert_eq!(dust.slots(), ref_dust.slots());
    }

    /// The 936: 40 dust-4 (20 pairs), the second of each pair noGravity.
    #[test]
    fn w4_g65_the_936_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(936)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40);
        assert!(active.iter().all(|d| d.dust_type == 4));
        assert_eq!(active.iter().filter(|d| d.no_gravity).count(), 20);
    }

    /// The 1078: dry → 6 + 48 + 4 = 58 dust; wet → 6. The loot/sound gates
    /// stay; the 3-gore rows (`Projectile.cs:76569-76577`) are spawned by
    /// `gore_death_arms`'s 1078 arm (`projectile_gore_i::kill1078_gores`,
    /// after the 64×64 recentre), which owns their shared-stream draws; this
    /// dust-lane witness replays only the arm's dust internals (c2018/a08-072).
    #[test]
    fn w4_g65_the_1078_meteor() {
        let w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(1078)], &mut dust, &mut rng, &c, &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 58);
        let mut s = snap(1078);
        s.wet = true;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &c, &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 6);
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(7);
        drain(&[snap(1078)], &mut dust2, &mut rng2, &c, &w);
        assert_eq!(rng, rng2);
        // Dust-lane replay (dry path): the 3-gore draws belong to gore_death_arms's 1078 arm.
        let s = snap(1078);
        let mut ref_dust = DustPool::new();
        let mut ref_rng = UnifiedRandom::new(7);
        if ref_rng.next_max(16) == 0 {
            let _ = ref_rng.next_range(2, 7);
        }
        let _ = ref_rng.next_range(1, 4);
        let w192 = (192.0 * s.scale) as i32;
        let mid_frac = w192 as f32 * 0.5 - (w192 / 2) as f32;
        let pos = resize_center(&s) + Vec2::splat(mid_frac) - Vec2::splat(32.0);
        for _ in 0..6 {
            ref_dust.new_dust(&mut ref_rng, &c, &w, pos, 64, 64, 31, 0.0, 0.0, 100, Color::default(), 1.5);
        }
        for _ in 0..24 {
            let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, pos, 64, 64, 6, 0.0, 0.0, 100, Color::default(), 2.5);
            let d = ref_dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 3.0;
            let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, pos, 64, 64, 6, 0.0, 0.0, 100, Color::default(), 1.5);
            let d = ref_dust.slot_mut(idx);
            d.velocity *= 2.0;
            d.no_gravity = true;
        }
        for _ in 0..4 {
            let dust_type = ref_rng.next_from_slice(&[6, 259, 158]);
            let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, pos, 64, 64, dust_type, 2.5 * s.direction as f32, -2.5, 0, Color::default(), 1.0);
            let d = ref_dust.slot_mut(idx);
            d.alpha = 200;
            d.velocity *= 2.4;
            d.scale += ref_rng.next_float();
        }
        assert_eq!(rng, ref_rng, "1078: dust lane spends only its own internals");
        assert_eq!(dust2.slots(), ref_dust.slots());
    }

    /// The 80/474/172: 10 dust-67 (ai0>=0) / 20 dust-26 / 20 dust-135.
    #[test]
    fn w4_g65_the_80_474_172_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(80)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.dust_type == 67));
        let mut s = snap(80);
        s.ai0 = -1.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert!(dust.slots().iter().all(|d| !d.active));
        let mut dust = DustPool::new();
        drain(&[snap(474)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 20);
        let mut dust = DustPool::new();
        drain(&[snap(172)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 135));
    }

    /// The 9/503: 10/40 dust-58; the 12: 7 + 8 + 4 = 19 dust. The gore
    /// censuses ride the stream. The `:77328-77337` `type == 12 && damage < 100`
    /// block is structurally dead: it sits in the else arm of
    /// `if (type == 12 || type == 955)` (`Projectile.cs:77276`/`:77305`/`:77339`),
    /// where type can only be 9 or 503, so type 12 never reaches it.
    #[test]
    fn w4_g65_the_9_503_12_bursts() {
        let w = world();
        for (kind, count) in [(9u16, 10), (503, 40)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == 58));
        }
        let mut s = snap(12);
        s.damage = 200;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 19);
        assert_eq!(active.iter().filter(|d| d.dust_type == 278).count(), 12);
        // Even a < 100 damage snapshot takes no extra burst: `:77328-77337` is
        // dead C# (the else arm of `if (type == 12 || type == 955)` at
        // `:77276`/`:77305` only sees type 9 or 503).
        let mut s = snap(12);
        s.damage = 50;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 19);
        assert_eq!(active.iter().filter(|d| d.dust_type == 57).count(), 0);
    }

    /// The 503 star's two gores (`:77319-77326`) are `gore_death_arms`'s
    /// `kill9_503_gores(…, 2, true, …)` (which draws `Next(16,18)`
    /// unconditionally then overrides to 16); the dust lane no longer
    /// censuses them: the drain spends ONLY the 40 dust-58 internals.
    #[test]
    fn w4_g65_the_503_gore_census_draws_the_type_it_overrides() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[snap(503)], &mut dust, &mut rng, &ctx(), &w);
        // The 40 spawns at the halved velocity, no gore census draws.
        let mut witness = DustPool::new();
        let mut wrng = UnifiedRandom::new(7);
        let vel = Vec2::new(4.0, -2.0) / 2.0;
        for _ in 0..40 {
            witness.new_dust(&mut wrng, &ctx(), &w, Vec2::new(100.0, 100.0), 10, 10, 58, vel.x * 0.1, vel.y * 0.1, 150, Color::default(), 1.2);
        }
        assert_eq!(rng, wrng, "the 503 drain spends only the 40 dust internals");
        assert_eq!(dust.slots(), witness.slots());
    }

    /// The 283 venom: 30 dust-171 (three 10-loops), all noGravity fadeIn
    /// 1.5. The 284 party: 10 confetti dust-139..142. The 286 exploding:
    /// 7 dust-31 + 6 dust-6 = 13.
    #[test]
    fn w4_g65_the_special_bullet_dust() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(283)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 30);
        assert!(active.iter().all(|d| d.dust_type == 171 && d.no_gravity && d.fade_in == 1.5));
        let mut dust = DustPool::new();
        drain(&[snap(284)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| (139..=142).contains(&d.dust_type)));
        let mut dust = DustPool::new();
        drain(&[snap(286)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 13);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 7);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 6);
    }

    /// The 41 hellfire: 10 dust-31 + 10 dust-6 = 20. The 955: 19 dust
    /// (7 + 12 dust-278, no extra burst).
    #[test]
    fn w4_g65_the_41_955_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(41)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 10);
        let mut dust = DustPool::new();
        drain(&[snap(955)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 19);
        assert_eq!(active.iter().filter(|d| d.dust_type == 278).count(), 12);
    }

    /// The 284/286/41 bullet arms no longer census their gores
    /// (`Projectile.cs:77611-77623`, `:77642-77646`, `:77976-77985` — the
    /// bodies are `gore_death_arms`'s `kill284_confetti`, `kill286_gore`,
    /// `kill41_gores`): the stream must match a dust-only replay (a08-032).
    #[test]
    fn w4_g65_the_284_286_41_drain_spends_only_the_dust_internals() {
        let w = world();
        let c = ctx();
        for kind in [284u16, 286, 41] {
            let s = snap(kind);
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[s], &mut dust, &mut rng, &c, &w);
            let mut ref_dust = DustPool::new();
            let mut ref_rng = UnifiedRandom::new(7);
            match kind {
                284 => {
                    for _ in 0..10 {
                        let dust_type = ref_rng.next_range(139, 143);
                        let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, dust_type, -s.vel.x * 0.3, -s.vel.y * 0.3, 0, Color::default(), 1.2);
                        let d = ref_dust.slot_mut(idx);
                        d.velocity.x += ref_rng.next_range(-50, 51) as f32 * 0.01;
                        d.velocity.y += ref_rng.next_range(-50, 51) as f32 * 0.01;
                        d.velocity.x *= 1.0 + ref_rng.next_range(-50, 51) as f32 * 0.01;
                        d.velocity.y *= 1.0 + ref_rng.next_range(-50, 51) as f32 * 0.01;
                        d.velocity.x += ref_rng.next_range(-50, 51) as f32 * 0.05;
                        d.velocity.y += ref_rng.next_range(-50, 51) as f32 * 0.05;
                        d.scale *= 1.0 + ref_rng.next_range(-30, 31) as f32 * 0.01;
                    }
                }
                _ => {
                    let (n31, pairs) = if kind == 286 { (7usize, 3usize) } else { (10, 5) };
                    for _ in 0..n31 {
                        ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                    }
                    for _ in 0..pairs {
                        let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                        let d = ref_dust.slot_mut(idx);
                        d.no_gravity = true;
                        d.velocity *= 3.0;
                        let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                        ref_dust.slot_mut(idx).velocity *= 2.0;
                    }
                }
            }
            assert_eq!(rng, ref_rng, "kind {kind}: the arm spends only the dust internals");
            assert_eq!(dust.slots(), ref_dust.slots(), "kind {kind}");
        }
    }

    /// The 1116: 4 dust-306 + 4 clones = 8; the clones White scale×0.3.
    #[test]
    fn w4_g65_the_1116_burst() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(1116)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 8);
        assert!(active.iter().all(|d| d.dust_type == 306));
        assert_eq!(active.iter().filter(|d| d.color == Color::WHITE).count(), 4);
    }

    /// The 246/249: 10 + 10 = 20 / 7 + 4 = 11 dust. The gores live in
    /// `child_spawn_kill` (`projectile_gore_l::kill246_gore` / `kill249_gore`,
    /// `Projectile.cs:78676-78680` / `:78727-78731`), so the drain spends ONLY
    /// the dust internals — the stream must match a dust-only replay (a08-033).
    #[test]
    fn w4_g65_the_246_249_bursts() {
        let w = world();
        let c = ctx();
        for (kind, count, thirtyones) in [(246u16, 20, 10), (249, 11, 7)] {
            let s = snap(kind);
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[s], &mut dust, &mut rng, &c, &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind}");
            assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), thirtyones);
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[s], &mut dust2, &mut rng2, &c, &w);
            assert_eq!(rng, rng2);
            // Dust-only replay: the 5 gore draws (`Next(61,64)`, the two
            // NewGore kicks, the two `Next(-1,2)` nudges) are not taken here.
            let mut ref_dust = DustPool::new();
            let mut ref_rng = UnifiedRandom::new(7);
            if kind == 246 {
                for _ in 0..10 {
                    let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                    ref_dust.slot_mut(idx).velocity *= 0.9;
                }
                for _ in 0..5 {
                    let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                    let d = ref_dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.velocity *= 3.0;
                    let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                    ref_dust.slot_mut(idx).velocity *= 2.0;
                }
            } else {
                for _ in 0..7 {
                    let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 31, 0.0, 0.0, 100, Color::default(), 1.5);
                    ref_dust.slot_mut(idx).velocity *= 0.8;
                }
                for _ in 0..2 {
                    let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 2.5);
                    let d = ref_dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.velocity *= 2.5;
                    let idx = ref_dust.new_dust(&mut ref_rng, &c, &w, s.pos, s.w, s.h, 6, 0.0, 0.0, 100, Color::default(), 1.5);
                    ref_dust.slot_mut(idx).velocity *= 1.5;
                }
            }
            assert_eq!(rng, ref_rng, "kind {kind}: the arm spends only the dust internals");
            assert_eq!(dust.slots(), ref_dust.slots(), "kind {kind}");
        }
    }

    /// A snapshot with a filled oldPos trail — `trail_len` entries (the
    /// per-kind `TrailCacheLength` the arm walks; the default snap's ZERO
    /// ring spawns nothing on break-on-ZERO arms).
    fn trail_snap(kind: u16) -> DeathSnapshot {
        let mut s = snap(kind);
        for i in 0..s.trail_len {
            s.old_pos_ring[i] = Vec2::new(100.0 - i as f32 * 4.0, 100.0);
        }
        s
    }

    /// The trail-ring arms: a ZERO ring breaks before any ring dust, but
    /// the UNCONDITIONAL tail after the ring loop still runs — 14 dust-66
    /// for the 1047/79 rainbow arms (`Projectile.cs:72443-72449` / `:72521-72527`),
    /// 40 dust-15 for the 16 (`:72600-72621`) and 40 dust-6 for the 34
    /// (`:72698-72714`). Only 931/1039 are ring-only.
    #[test]
    fn w4_g65_the_trail_rings() {
        let w = world();
        for kind in [931u16, 1039] {
            // The empty ring: nothing at all.
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            assert!(dust.slots().iter().all(|d| !d.active), "kind {kind} empty");
        }
        // 1047/79: the two inline RainbowRodHit bodies (12 dust-267 + clones
        // each = 48) precede the 14 dust-66 tail (`:72513-72527`).
        for kind in [1047u16, 79] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 62, "kind {kind} empty: RRH x2 (48) + 14 dust-66");
            assert!(active[..48].iter().all(|d| d.dust_type == 267), "kind {kind} RRH bodies first");
            assert!(active[48..].iter().all(|d| d.dust_type == 66), "kind {kind} dust-66 tail");
        }
        for (kind, dust_type, count) in [(16u16, 15, 40), (34, 6, 40)] {
            let mut dust = DustPool::new();
            drain(&[snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind} empty: the tail only");
            assert!(active.iter().all(|d| d.dust_type == dust_type), "kind {kind}");
        }
        for kind in [931u16, 1039, 1047, 79, 16, 34] {
            // The filled ring: dust spawns and determinism holds.
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[trail_snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert!(!active.is_empty(), "kind {kind} filled");
            if kind == 1047 || kind == 79 {
                assert!(
                    active[active.len() - 14..].iter().all(|d| d.dust_type == 66),
                    "kind {kind}: RRH bodies precede the 14 dust-66 tail"
                );
            }
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[trail_snap(kind)], &mut dust2, &mut rng2, &ctx(), &w);
            assert_eq!(dust.slots(), dust2.slots());
            assert_eq!(rng, rng2);
        }
        for kind in [931u16, 1039, 1047, 79] {
            // The rainbow rings spawn dust-267 per entry with the 0.3/0.75
            // (931/1039) and 0.3/0.65/0.85 (1047/79) count decrements: 931/1039
            // 1..2 below 30% of entries, 0..1 for 30-75%, 0 beyond; 1047/79
            // 1..3 below 30%, 0..2 for 30-65%, 0 beyond (`:72346-72358`,
            // `:72393-72411`, `:72471-72489`).
            let mut dust = DustPool::new();
            drain(&[trail_snap(kind)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert!(active.iter().any(|d| d.dust_type == 267), "kind {kind} has 267");
        }
    }

    /// The 1047/79 rainbow ring's 14-dust-66 tail; the 16's 40-dust-15
    /// tail; the 34's 40-dust-6 tail (the ring entries add more).
    #[test]
    fn w4_g65_the_trail_tails() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[trail_snap(1047)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.iter().filter(|d| d.dust_type == 66).count(), 14);
        let mut dust = DustPool::new();
        drain(&[trail_snap(16)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert!(active.iter().filter(|d| d.dust_type == 15).count() >= 40);
        assert!(
            active.iter().filter(|d| d.dust_type == 15).all(|d| d.no_light && d.no_light_emittance),
            ":72596/:72606/:72614 — arm 16 sets both noLight and noLightEmittance"
        );
        let mut dust = DustPool::new();
        drain(&[trail_snap(34)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert!(active.iter().filter(|d| d.dust_type == 6).count() >= 40);
        assert!(
            active.iter().filter(|d| d.dust_type == 6).all(|d| d.no_light && d.no_light_emittance),
            ":72694/:72705/:72711 — arm 34 sets both noLight and noLightEmittance"
        );
    }

    /// The 932 fairy-queen weapon: the 10-step pos−vel×step trail (NOT the
    /// oldPos ring), so it spawns even with a ZERO ring. The census is
    /// deduped onto the drain — determinism pins the whole arm.
    #[test]
    fn w4_g65_the_932_fairy_queen() {
        let w = world();
        let mut s = snap(932);
        s.ai1 = 0.25;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[s], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert!(!active.is_empty());
        assert!(active.iter().all(|d| d.dust_type == 267));
        // The clones are White; the originals carry the hsl colour.
        assert!(active.iter().any(|d| d.color == Color::WHITE));
        let mut dust2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(7);
        drain(&[s], &mut dust2, &mut rng2, &ctx(), &w);
        assert_eq!(dust.slots(), dust2.slots());
        assert_eq!(rng, rng2);
    }

    /// c18908/c18909 — the 931/932 death-dust colour takes the
    /// `GetFairyQueenWeaponsColorFull` dev-name switch (the ported
    /// `mount_dust::fairy_queen_weapons_color_full`): a dev-name player
    /// (`Redigit` pins the hue to 0.7) differs from the generic
    /// hsl((ai1+0.5)%1) colour, and the 1039 constellation colour ignores
    /// the name (`GetConstellationColor` has no switch).
    #[test]
    fn w4_g65_the_931_932_fairy_queen_dev_name_colour() {
        let mut base = snap(931);
        base.ai1 = 0.0; // generic: hue 0.5
        let generic = super::fairy_queen_dust_color(&base);
        assert_eq!(generic, Color::new(0, 255, 255, 255), "hsl(0.5,1,0.5)");
        let mut dev = base;
        dev.player_dev_name = Some("Redigit");
        dev.player_active = true;
        let named = super::fairy_queen_dust_color(&dev);
        assert_ne!(named, generic, "Redigit pins hue 0.7");
        let hsl = crate::ui::color::hsl_to_rgb(0.7, 1.0, 0.5, 255);
        assert_eq!(named, Color::new(hsl[0], hsl[1], hsl[2], hsl[3]));
        let mut constellation = dev;
        constellation.kind = 1039;
        assert_eq!(
            super::fairy_queen_dust_color(&constellation),
            generic,
            "1039 has no name switch"
        );
    }

    /// The 711/686 trails (oldPos.Length 20): loop 1 (5 entries × 2/3
    /// dust) + loop 2 (5 entries × 2) + loop 3 (15 entries, gated for 711 /
    /// ungated for 686) + the 20/20 or 30 tail. The 636: 2 entries × 5 =
    /// 10 dust. The 502: one dust-66 per non-ZERO ring entry.
    #[test]
    fn w4_g65_the_oldpos_trails() {
        let w = world();
        // The 636: exactly 10 dust (2 ring entries × 5), alpha 200.
        let mut dust = DustPool::new();
        drain(&[trail_snap(636)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10);
        assert!(active.iter().all(|d| d.alpha == 200));
        // The 502: oldPos.Length = 25 (`TrailCacheLength[502] = 25`,
        // `ProjectileID.cs:387`); `Projectile.cs:75097` walks
        // `0..oldPos.Length` — 25 dust-66, noGravity (c2016/a08-006).
        let mut dust = DustPool::new();
        drain(&[trail_snap(502)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 25, "the full 25-entry oldPos ring");
        assert!(active.iter().all(|d| d.dust_type == 66 && d.no_gravity));
        // The 502's ZERO ring spawns nothing.
        let mut dust = DustPool::new();
        drain(&[snap(502)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        assert!(dust.slots().iter().all(|d| !d.active));
        // The 711/686: the tail dust-228 counts (20-gated / 30-ungated)
        // plus determinism over the whole arm.
        for kind in [711u16, 686] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            drain(&[trail_snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            let tail228 = active.iter().filter(|d| d.dust_type == 228).count();
            if kind == 686 {
                assert_eq!(tail228, 30);
            } else {
                assert!(tail228 <= 20);
            }
            let mut dust2 = DustPool::new();
            let mut rng2 = UnifiedRandom::new(7);
            drain(&[trail_snap(kind)], &mut dust2, &mut rng2, &ctx(), &w);
            assert_eq!(dust.slots(), dust2.slots());
            assert_eq!(rng, rng2);
        }
    }

    /// The 681 goblin bomb: 10 dust-31 + 30 dust-6 = 40 (10 fadeIn-2 + 20
    /// pair). The 1120: 45 dust-170 (15 + 30).
    #[test]
    fn w4_g65_the_681_1120_bursts() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[snap(681)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40);
        assert_eq!(active.iter().filter(|d| d.dust_type == 31).count(), 10);
        assert_eq!(active.iter().filter(|d| d.dust_type == 6).count(), 30);
        assert_eq!(active.iter().filter(|d| d.fade_in == 2.0).count(), 10);
        let mut dust = DustPool::new();
        drain(&[snap(1120)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 45);
        assert!(active.iter().all(|d| d.dust_type == 170));
        assert!(active[..15].iter().all(|d| d.no_gravity));
    }

    /// c18957-c18961 — the last four Kill dust arms that the old SEAL witness
    /// listed as stream-inert: 868/869/996 are 15× dust-13 speed (0, −2)
    /// alpha 0 scale 1.5 (`:75124-75130`; their WorldGen randomizer draws +
    /// `SendData(7)` `:75131-75147` stay the WorldGen lane's); 1084 is the
    /// Torch God helper's 40× `TorchID.Dust[(int)ai[0]]` at the 4×4 corpse
    /// box, alpha 100 (`:72115-72136`), per dust the `Next(3) != 0` noGravity
    /// roll then `velocity *= 2.5`, dust 66 forcing the disco colour +
    /// noGravity (the test wrapper pins disco to [255, 0, 0]). The Item10 cue
    /// stays `kill_tail_cue`'s; the live draws run here (the old draw-only
    /// `torch_god_helper_kill_draws` hook is no longer called).
    #[test]
    fn w4_g65_seal_the_deferred_kinds_are_inert() {
        let w = world();
        for kind in [868u16, 869, 996] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            let before = rng.clone();
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), 15, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == 13 && d.alpha == 0), "kind {kind}");
            assert_ne!(rng, before, "kind {kind} draws on the stream");
        }
        // 1084 with ai[0] = 14 (the rainbow torch style, TorchID.Dust[14] = 66;
        // ai[0] is the TorchID style index from Player.cs:40626, not a dust id):
        // 40 dust-66, all noGravity + the pinned disco colour.
        let mut s = snap(1084);
        s.ai0 = 14.0;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        drain(&[s], &mut dust, &mut rng, &ctx(), &w);
        assert_ne!(rng, before, "1084: a Next(3) per dust");
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40, "1084: the 40-iteration loop");
        assert!(active.iter().all(|d| d.dust_type == 66 && d.no_gravity));
        assert!(active.iter().all(|d| d.color == Color::new(255, 0, 0, 255)));
        // A non-66 torch draws the same 40-dust census, type = TorchID.Dust[ai0].
        let mut s = snap(1084);
        s.ai0 = 3.0;
        let mut dust = DustPool::new();
        drain(&[s], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 40);
        assert!(active.iter().all(|d| d.dust_type == 61), "TorchID.Dust[3] = 61");
    }

    /// The 89/91/92/655 dust prefixes (`:76803-76814`, `:76763-76773`,
    /// `:76625-76637`): 5× dust-68 noGravity/vel×1.5/scale×0.9; 10× dust-58
    /// + 3 gore draw rows; 30× dust-147 with the Next(2) scale×1.4 gate.
    #[test]
    fn w4_g65_the_89_91_92_655_kill_dust() {
        let w = world();
        for (kind, dust_type, count) in [(89u16, 68, 5), (91, 58, 10), (92, 58, 10), (655, 147, 30)] {
            let mut dust = DustPool::new();
            let mut rng = UnifiedRandom::new(7);
            let before = rng.clone();
            drain(&[snap(kind)], &mut dust, &mut rng, &ctx(), &w);
            let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "kind {kind}");
            assert!(active.iter().all(|d| d.dust_type == dust_type), "kind {kind}");
            assert_ne!(rng, before, "kind {kind} draws on the stream");
            if kind == 89 {
                assert!(active.iter().all(|d| d.no_gravity), "the 89 noGravity");
            }
        }
    }

    /// The 183 Beenade (`:78098-78106`): 20× dust-31 at the corpse box,
    /// alpha 100, scale 1.5 (the default-block 41-step quantum), velocity
    /// ×1 no-op (the `Dust.NewDust` default block draws on the stream).
    #[test]
    fn w4_g65_the_183_beenade_burst() {
        let w = world();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        drain(&[snap(183)], &mut dust, &mut rng, &ctx(), &w);
        assert_ne!(rng, before, ":78103 — the 20 NewDust default blocks draw");
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20, ":78101 — the 20-iteration loop");
        assert!(active.iter().all(|d| d.dust_type == 31));
        assert!(active.iter().all(|d| d.alpha == 100));
        assert!(active.iter().all(|d| scale_from(d.scale, 1.5)));
    }

    /// The 523 kick's XNA `Normalize` (`:74649`) is unguarded: a zero kick
    /// divides by the zero length → NaN (NOT zero, which `safe_normalize`
    /// would produce); a non-zero kick is unit length.
    #[test]
    fn w4_g65_the_523_unguarded_normalize() {
        let z = xna_normalize(Vec2::ZERO);
        assert!(z.x.is_nan() && z.y.is_nan(), "XNA Normalize(0) is NaN");
        assert_eq!(safe_normalize(Vec2::ZERO), Vec2::ZERO, "safe_normalize zeroes");
        let u = xna_normalize(Vec2::new(3.0, 4.0));
        assert!((u.length() - 1.0).abs() < 1e-6, "unit length");
        assert!(u.x > 0.0 && u.y > 0.0, "same direction");
    }

    /// The full-ring trail arms (a08-024/025/026/027): 931/1039 walk 20
    /// entries (`TrailCacheLength`), 16/34 walk 30,
    /// 1047 25 and 79 60 (`TrailCacheLength`), so a ring whose
    /// entries past index 10 are zero breaks at 10 while the full ring
    /// keeps walking — the extra entries each draw colour + count on the
    /// stream, so the RNG states differ and the dust count is not smaller.
    #[test]
    fn w4_g65_the_long_trail_rings() {
        let w = world();
        for kind in [931u16, 1039, 16, 34, 1047, 79] {
            let full = trail_snap(kind);
            let mut prefix = trail_snap(kind);
            for i in 10..prefix.trail_len {
                prefix.old_pos_ring[i] = Vec2::ZERO;
            }
            let mut dust_full = DustPool::new();
            let mut rng_full = UnifiedRandom::new(7);
            drain(&[full], &mut dust_full, &mut rng_full, &ctx(), &w);
            let mut dust_pre = DustPool::new();
            let mut rng_pre = UnifiedRandom::new(7);
            drain(&[prefix], &mut dust_pre, &mut rng_pre, &ctx(), &w);
            let full_n = dust_full.slots().iter().filter(|d| d.active).count();
            let pre_n = dust_pre.slots().iter().filter(|d| d.active).count();
            assert_ne!(rng_full, rng_pre, "kind {kind}: ring past index 10 walked");
            assert!(full_n >= pre_n, "kind {kind}: extra ring entries only add");
        }
    }

    /// The 711/686 20-entry ring loops (a08-025/026): 686's loop 1 (5
    /// entries × 3), loop 2 (5 × 2, alpha 120) and loop 3 (15, alpha 80)
    /// are all ungated → 15 + 10 + 15 = 40 ring dust plus the 30 dust-228
    /// tail = 70. 711's loop 1 (5 × 2) is ungated → 10 alpha-200 dust;
    /// its loop 2 (5 × 2, Next(3) gate) gives ≤ 10 alpha-120 dust-55 and
    /// its loop 3 (15, Next(3) gate) ≤ 15 alpha-80 dust-55.
    #[test]
    fn w4_g65_the_711_686_full_ring() {
        let w = world();
        let mut dust = DustPool::new();
        drain(&[trail_snap(686)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 70, "686: 15 + 10 + 15 ring + 30 tail");
        assert_eq!(active.iter().filter(|d| d.alpha == 200).count(), 15);
        let a120: Vec<_> = active.iter().filter(|d| d.alpha == 120).collect();
        assert_eq!(a120.len(), 10);
        assert!(a120.iter().all(|d| d.dust_type == 55));
        let a80: Vec<_> = active.iter().filter(|d| d.alpha == 80).collect();
        assert_eq!(a80.len(), 15);
        assert!(a80.iter().all(|d| d.dust_type == 55));
        assert_eq!(active.iter().filter(|d| d.dust_type == 228).count(), 30);

        let mut dust = DustPool::new();
        drain(&[trail_snap(711)], &mut dust, &mut UnifiedRandom::new(7), &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.iter().filter(|d| d.alpha == 200).count(), 10, "711 loop 1");
        let a120: Vec<_> = active.iter().filter(|d| d.alpha == 120).collect();
        assert!(a120.len() <= 10);
        assert!(a120.iter().all(|d| d.dust_type == 55));
        let a80: Vec<_> = active.iter().filter(|d| d.alpha == 80).collect();
        assert!(a80.len() <= 15);
        assert!(a80.iter().all(|d| d.dust_type == 55));
        assert!(active.iter().filter(|d| d.dust_type == 228).count() <= 20);
    }

    /// The 949 Torch God fireball kill census (`:72137-72158`): 20 dusts of
    /// type `(int)ai[0]` at `position` (4×4 box, alpha 100), each with the
    /// `Next(3)` noGravity roll and `velocity *= 0.8`; the id-66 rainbow
    /// torch forces noGravity and the disco colour on every slot. The test
    /// wrapper pins `Main.DiscoR/G/B` to `Main.Initialize`'s [255, 0, 0].
    #[test]
    fn w4_g65_the_949_kill_census() {
        let w = world();
        let mut s = snap(949);
        s.ai0 = 66.0;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        drain(&[s], &mut dust, &mut rng, &ctx(), &w);
        assert_ne!(rng, before, ":72146 — a Next(3) per dust");
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20, ":72142 — the 20-iteration loop");
        assert!(active.iter().all(|d| d.dust_type == 66), ":72140 — (int)ai[0]");
        assert!(active.iter().all(|d| d.no_gravity), ":72152-72155 — the id-66 force");
        assert!(
            active
                .iter()
                .all(|d| d.color == Color::new(255, 0, 0, 255)),
            ":72154 — the id-66 disco colour"
        );
        // A non-66 torch draws the same census, type = its ai[0].
        s.ai0 = 3.0;
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(7);
        drain(&[s], &mut dust, &mut rng, &ctx(), &w);
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 20);
        assert!(active.iter().all(|d| d.dust_type == 3));
    }

    /// A04-0034 — the Kill-loot events rolled by the death-dust drain:
    /// 772 DropGeodeGems (2 distinct gems from the 7-list, stacks 3..6),
    /// 1078 meteorite 116 (`Next(16)==0` gate, skipped on the netMode==1
    /// client), 723 mana star 4143 (owner && ai[2]==1), 12 Falling Star 75
    /// (owner && !noDropItem && damage > 500 && !remixWorld).
    /// `Projectile.cs:76606-76609`, `:80311-80322`, `:76521-76524`,
    /// `:76723-76726`, `:79355-79358`.
    #[test]
    fn a04_0034_kill_loot_events_are_rolled_and_returned() {
        const GEMS: [u16; 7] = [181, 182, 180, 178, 179, 177, 999];
        let w = world();
        let c = ctx();

        // --- 772 Geode, local owner: two gems, exact replay of the 4 draws ---
        let mut local = snap(772);
        local.owner_is_local = true;
        let mut dust_l = DustPool::new();
        let mut rng_l = UnifiedRandom::new(7);
        let loot_772 = super::drain(&[local], &mut dust_l, &mut rng_l, &c, &w, [255, 0, 0], None);
        let mut dust_f = DustPool::new();
        let mut rng_f = UnifiedRandom::new(7);
        let loot_foreign = super::drain(&[snap(772)], &mut dust_f, &mut rng_f, &c, &w, [255, 0, 0], None);
        assert!(loot_foreign.is_empty(), "772 foreign owner: no DropGeodeGems");
        assert_eq!(dust_l.slots(), dust_f.slots(), "the dust body is unchanged");
        let mut pick = rng_f.clone();
        let i1 = pick.next_max(7) as usize;
        let s1 = pick.next_range(3, 7);
        let rest: Vec<u16> = GEMS.iter().copied().filter(|&g| g != GEMS[i1]).collect();
        let i2 = pick.next_max(6) as usize;
        let s2 = pick.next_range(3, 7);
        assert_eq!(
            loot_772,
            vec![
                DeathLoot { item: GEMS[i1], stack: s1, x: 105.0, y: 105.0 },
                DeathLoot { item: rest[i2], stack: s2, x: 105.0, y: 105.0 },
            ],
            "772: pick/stack/pick/stack order (list.Remove semantics), Center"
        );
        assert_ne!(loot_772[0].item, loot_772[1].item, "the first gem is removed");
        assert_eq!(rng_l.peek(), pick.peek(), "772 local spends exactly 4 loot draws");
        assert!((3..=6).contains(&s1) && (3..=6).contains(&s2), "Next(3,7) stacks");

        // --- 1078 meteorite: a seed whose first Next(16) is 0 ---
        let seed = (0..200)
            .find(|&sd| UnifiedRandom::new(sd).next_max(16) == 0)
            .expect("a Next(16)==0 seed");
        let mut probe = UnifiedRandom::new(seed);
        assert_eq!(probe.next_max(16), 0);
        let want_stack = probe.next_range(2, 7);
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(seed);
        let loot = super::drain(&[snap(1078)], &mut dust, &mut rng, &c, &w, [255, 0, 0], None);
        assert_eq!(
            loot,
            vec![DeathLoot { item: 116, stack: want_stack, x: 105.0, y: 105.0 }],
            "1078: the Next(16)==0 gate yields item 116 with Next(2,7)"
        );
        let no_gate = (0..200)
            .find(|&sd| UnifiedRandom::new(sd).next_max(16) != 0)
            .expect("a Next(16)!=0 seed");
        let mut rng_ng = UnifiedRandom::new(no_gate);
        let loot_ng = super::drain(&[snap(1078)], &mut DustPool::new(), &mut rng_ng, &c, &w, [255, 0, 0], None);
        assert!(loot_ng.is_empty(), "1078: a non-zero gate drops nothing");
        let mut client = snap(1078);
        client.net_mode = 1;
        let mut rng_c = UnifiedRandom::new(seed);
        let loot_c = super::drain(&[client], &mut DustPool::new(), &mut rng_c, &c, &w, [255, 0, 0], None);
        assert!(loot_c.is_empty(), "1078: netMode==1 (client) short-circuits the gate");
        assert_ne!(rng_c, rng, "netMode==1 skips the Next(16) draw (C# && short-circuit)");

        // --- 723 mana star: owner && ai[2] == 1 -> item 4143 ---
        let mut star = snap(723);
        star.owner_is_local = true;
        star.ai2 = 1.0;
        let mut rng_star = UnifiedRandom::new(11);
        let loot_star = super::drain(&[star], &mut DustPool::new(), &mut rng_star, &c, &w, [255, 0, 0], None);
        assert_eq!(
            loot_star,
            vec![DeathLoot { item: 4143, stack: 1, x: 105.0, y: 105.0 }],
            "723: the Mana Cloak star returns as 4143"
        );
        let mut rng_plain = UnifiedRandom::new(11);
        let _ = super::drain(&[snap(723)], &mut DustPool::new(), &mut rng_plain, &c, &w, [255, 0, 0], None);
        assert_eq!(rng_star, rng_plain, "723: the 4143 request draws nothing itself");
        let mut foreign = star;
        foreign.owner_is_local = false;
        assert!(super::drain(&[foreign], &mut DustPool::new(), &mut UnifiedRandom::new(11), &c, &w, [255, 0, 0], None).is_empty(), "723 foreign owner");
        let mut plain = star;
        plain.ai2 = 0.0;
        assert!(super::drain(&[plain], &mut DustPool::new(), &mut UnifiedRandom::new(11), &c, &w, [255, 0, 0], None).is_empty(), "723 ai[2] != 1");

        // --- 12 Falling Star: owner && !noDropItem && damage > 500 && !remix ---
        let mut arc = snap(12);
        arc.owner_is_local = true;
        arc.damage = 1000;
        let loot_arc = super::drain(&[arc], &mut DustPool::new(), &mut UnifiedRandom::new(13), &c, &w, [255, 0, 0], None);
        assert_eq!(
            loot_arc,
            vec![DeathLoot { item: 75, stack: 1, x: 105.0, y: 105.0 }],
            "12: damage 1000 drops the Fallen Star 75"
        );
        let mut low = arc;
        low.damage = 500;
        assert!(super::drain(&[low], &mut DustPool::new(), &mut UnifiedRandom::new(13), &c, &w, [255, 0, 0], None).is_empty(), "12: damage 500 not > 500");
        let mut nodrop = arc;
        nodrop.no_drop_item = true;
        assert!(super::drain(&[nodrop], &mut DustPool::new(), &mut UnifiedRandom::new(13), &c, &w, [255, 0, 0], None).is_empty(), "12: noDropItem suppresses the drop");
        let mut f12 = arc;
        f12.owner_is_local = false;
        assert!(super::drain(&[f12], &mut DustPool::new(), &mut UnifiedRandom::new(13), &c, &w, [255, 0, 0], None).is_empty(), "12: foreign owner");
        let mut wr = world();
        wr.seeds |= tr_core::seeds::SeedFlags::REMIX;
        assert!(super::drain(&[arc], &mut DustPool::new(), &mut UnifiedRandom::new(13), &c, &wr, [255, 0, 0], None).is_empty(), "12: remixWorld suppresses the drop");
    }

    /// A04-0162 / `Projectile.cs:71708-71712`: `SpawnWebs` places cobweb (51)
    /// and, after re-reading the cell, relays `SendTileSquare(-1, i, j)` — in
    /// the port a `(i, j, 1, 51)` place-edit on the pool's `pending_tile_edits`
    /// queue — only on the host (`netMode == 2`). Every placed cell queues
    /// exactly one relay; SP queues none and the RNG/placement match SP.
    #[test]
    fn a04_0162_spawn_webs_host_relays_placed_tiles() {
        let mut p = Projectile::default();
        p.pos = Vec2::new(32.0 * 16.0 - 5.0, 32.0 * 16.0 - 5.0);
        p.w = 10.0;
        p.h = 10.0;

        let mut w_host = world();
        let mut rng_host = UnifiedRandom::new(7);
        let mut edits = Vec::new();
        spawn_webs(&mut w_host, &p, &mut rng_host, 2, &mut edits);
        assert!(!edits.is_empty(), "the host queues the placed webs");
        for &(x, y, kind, tile) in &edits {
            assert_eq!((kind, tile), (1, 51), "place-edit relay for tile 51");
            assert!(
                w_host.tile(x, y).is_some_and(|t| t.active() && t.kind == 51),
                "each relayed cell is an active cobweb ({x},{y})"
            );
            let (dx, dy) = (x - 32, y - 32);
            assert!(dx * dx + dy * dy < 36, "inside the 6-tile radius");
        }
        let mut sorted = edits.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), edits.len(), "one relay per placed cell");

        // SP (netMode 0) places the same webs on the same stream and queues nothing.
        let mut w_sp = world();
        let mut rng_sp = UnifiedRandom::new(7);
        let mut sp_edits = Vec::new();
        spawn_webs(&mut w_sp, &p, &mut rng_sp, 0, &mut sp_edits);
        assert!(sp_edits.is_empty(), "SP queues no tile-square relay");
        assert_eq!(rng_sp, rng_host, "the relay adds no RNG draw");
        let placed = |w: &World| -> Vec<usize> {
            w.tiles
                .iter()
                .enumerate()
                .filter(|(_, t)| t.active() && t.kind == 51)
                .map(|(k, _)| k)
                .collect()
        };
        let placed_sp = placed(&w_sp);
        assert_eq!(placed(&w_host), placed_sp, "host places the same webs as SP");
        assert_eq!(edits.len(), placed_sp.len(), "one relay per active web");
    }
}
