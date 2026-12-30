//! The generic `Projectile.Update` wet machine — `Projectile.cs:16796-17017`
//! (W4-d53 batch 3, the batch-1 census's one real host-gap: the 8 entry/exit
//! splash sites `:16859-17005`). Ported VERBATIM: the `wetCount` cooldown,
//! the lava/honey/shimmer flag latching, the `IsDestroyedByWater` kill, the
//! FireArrow 2→1 transform, the type-34 lava dry-out, the type-80 sandgun
//! arm, the entry/exit edge machine with the 155 carve-out, the dry-clear
//! tail and the `wetCount--`. The g15 WorldItem precedent
//! (`ItemDrop::wet_edges` / `SplashKind`) is the shape mirror; the projectile
//! constants differ (10 dust per arm, the ENTRY arm sets NO cooldown —
//! `:16851-16925` — only the EXIT arm sets `wetCount = 10`, `:16936`).
//!
//! The splash DUST rides the queue→drain contract: the edge parks
//! `wants_wet_splash = Some((entry, kind))` on the slot (the `wants_sound`
//! pattern), the dispatch forwards it into `pending_dust_bursts` and
//! `projectile_dust::drain` replays the burst on the `UpdateProjectiles`
//! stream. The case-19 SOUND rides the SAME `DustBurst::WetSplash` entry
//! (c26824/c26825): the drain draws the edge's dust FIRST and plays the
//! pitch at its C# position — shimmer entry style 4 (`:16881`) / exit style
//! 5 (`:16963`) inside each of the ten iterations, every other arm the int
//! overload's DEFAULT style 1 (`SoundEngine.cs:102`) once after the ten
//! dusts (the `pending_splashes` queue keeps only the bobber DoASplash
//! plays). The shimmer loops play TEN times in C# (`:16859-16882` entry /
//! `:16941-16964` exit: the `PlaySound(19, ..., 4|5)` sits INSIDE the
//! 10-dust loop).
//!
//! Probes: `Collision.LavaCollision` (`Collision.cs:1657-1689`, the FULL
//! box) → `crate::player::lava_collision`; `Collision.WetCollision`
//! (`Collision.cs:1575-1655`, the inset probe + the `Collision.honey`/
//! `shimmer` out-params + the sloped-tile arm, FIRST overlapping cell wins)
//! → `crate::npc_ai_slime::wet_collision`. Both are the existing verbatim
//! ports (the house keep-one rule). The C# `Utils.Clamp(v, 0, maxTilesY-40)`
//! with a NEGATIVE max folds the y-scan empty on worlds ≤40 tiles tall
//! (min>max: every value clamps past the loop bound) — the port guards the
//! slime probe (whose `.clamp(0, h-40)` would panic) with the same dry fold.
//!
//! Folds / cited skips (each at its site):
//! * The `try/catch` (`:16804-16825`) — the port's probes are infallible
//!   (the tile grid is bounds-checked); the catch's `active = false` arm is
//!   unreachable, dropped.
//! * `Shimmer()` (`:17019-17022`) — SUPERSEDED (W4-d53 FINAL): g2's STAGED
//!   helper (`63a6db269`, `Projectile::shimmer`) is now ACTIVATED — the
//!   dispatch runs the `:17021` caller-gate right after this machine (the
//!   authoritative `shimmer_wet` writer), the g2d-active probe found no
//!   pushed activation branch so the wiring lands here. The item-side
//!   shimmer transforms stay e19/f47's lane.
//! * `HandleMovement(wetVelocity)`'s wet velocity scaling (`:17626-17669`:
//!   ×0.5 water / ×0.25 honey / ×0.375 shimmer) — the movement lane, outside
//!   the window; the port's arms integrate movement inside the AI dispatch
//!   (the `kill_step`-in-arm convention). F044 c1724 landed the C# order:
//!   `AI()` (`:16785`) → the wet machine (`:16796-17018`) → `Shimmer()`
//!   (`:17019-17022`) → `oldPosition` (`:17023`) → `HandleMovement`
//!   (`:17025`), the wet block running right after the AI dispatch in
//!   `projectile.rs`. The `wetVelocity` it passes on is the `:16775` pre-AI
//!   capture (`Projectile::wet_capture`, stamped by the pool sub-step loop);
//!   the wet machine's splash box still reads the pre-AI position (a
//!   queue→drain deviation family, ANALYSIS). W4-d53 FINAL census: the
//!   item-side wetVelocity blend landed (e19 `a849b310d`/`939e45dc8`, f47
//!   `8d11597b4` — WorldItem's ApplyMovement); the PROJECTILE side is
//!   PORTED for the flail (`flail_wet_factor`, S1-P-i07) and the d3 boulder
//!   family (`boulder_movement`'s wet arm, `2d01693ca`).
//!   W4-d53 RETIRE refine (ANALYSIS "The wetVelocity R-seed refine"): the
//!   factor block is gated INSIDE `if (tileCollide)` (`:17490`) → the `:17604`
//!   gate → `else if (base.wet)` (`:17626`), so the FREE move (`tileCollide =
//!   false`) NEVER drags — `UpdatePosition` (`:20460-20467`) integrates the
//!   un-scaled `:16775` pre-AI capture while wet. The port's [`wet_velocity`]
//!   free-move arm (`!tileCollide`) returns that stamped capture; the REAL
//!   gap is the tile-collision
//!   path's blocked/bounce integrate, which the port's `kill_step` blocked
//!   branch approximates as kill-on-contact. [`wet_factor`] below is the ONE
//!   shared factor pick that path adopts (keep-one with the d3 boulder inline).
//!   W4-d53 S1-P-i57 (R-244-1) ACTIVATED: [`wet_velocity`] is the integrate-swap
//!   helper — the `:17626-17669` factor + blocked-axis restore on the
//!   full-velocity `TileCollision` result, with the `:20456` skip list
//!   (UpdatePosition only — `HandleMovement`'s wet arm still runs) + the `:17490`
//!   free-move gate + the `:17604` latch / aiStyle-10 exemptions. [`wet_velocity`] is PURE (returns the
//!   displacement, no slot writes, no draws - RNG-neutral physics, not stream)
//!   and kept as the `#[cfg(test)]` wrapper; every production call site uses the
//!   a06-x109-5 write-back twin [`wet_velocity_mut`], which takes
//!   `&mut Projectile` and also stores the
//!   post-`TileCollision` (`:17631`/`:17645`/`:17659`) + slope-pass velocity
//!   (`:17709-17710`; aiStyle 137 Y-only `:17686`) back into `p.vel`. The 5 swap points
//!   (kill_step 54 callers / ai_style1_flight / special_arrows bounce / the
//!   thrown twin 3 callers / the 12 dispatch mirrors + the hook + charged-blaster
//!   mirrors) + the satellite blocked-test arms swap their integrate for it;
//!   the free moves + AI-internal steps (the wisp snap, the hoik loops, the
//!   vile-spit `:23732`, the spear offset) keep the full velocity (not swap
//!   sites). The flail keeps its landed `flail_wet_factor` probe (KEEP-ONE,
//!   S1-P-i07). 8 witnesses WRITTEN NOT RUN (the A/B same-seed shape).
//! * The two pre-AI wet substitutes stay as documented read-lag feeds: the
//!   bobber's head `probe_wet` (the i35 one-tick-lag deviation) and the
//!   aiStyle-16 dispatch's centre-cell `wet` write (the i16 stand-in). This
//!   machine is the authoritative writer right after the AI dispatch (the
//!   `wet_block` splice in `projectile.rs`); the substitutes feed only their arms'
//!   pre-AI reads, the lagged state the C# AI reads (the previous tick's
//!   wet block).

use crate::projectile::Projectile;
use tr_core::world::World;

/// The liquid drag factor the generic `HandleMovement` wet arm applies to the
/// velocity before `UpdatePosition` integrates it (`Projectile.cs:17626-17669`):
/// shimmer ×0.375 (`:17632`), honey ×0.25 (`:17646`), else (water/lava) ×0.5
/// (`:17660`). `None` when dry — the C# `else if (base.wet)` gate (`:17626`)
/// never runs the factor on a dry slot. The factor pick reads the slot's wet
/// flags (the batch-4 machine's authoritative writes), NOT a fresh world probe
/// — the C# reads `base.shimmerWet`/`base.honeyWet`/`base.wet` the same way.
///
/// W4-d53 S1-P-i57: this is the ONE shared factor pick for the generic
/// integrate (the d3 `boulder_movement` wet arm `2d01693ca` inlines the same
/// three constants; keep-one at the movement-lane merge — the boulder arm
/// adopts this pick when d3 lands). The flail's `flail_wet_factor`
/// (projectile.rs) is the mid-tile-probe variant — KEEP-ONE: the flail's
/// ported arm (S1-P-i07, `:6114`) stays as landed; its probe idiom is the
/// recorded pre-AI read-lag stand-in, not a second factor table.
pub(crate) fn wet_factor(p: &Projectile) -> Option<f32> {
    if !p.wet {
        return None;
    }
    Some(if p.shimmer_wet {
        0.375
    } else if p.honey_wet {
        0.25
    } else {
        0.5
    })
}

/// The C# `:16806-16807` `Collision.WetCollision` probe on the box as it
/// stands AFTER `AI()` and BEFORE `HandleMovement` (`:17025`): the fresh
/// `wet` flag the C# wet machine writes at `:16925`/`:16929` before
/// `HandleMovement` (`:17626`) and `UpdatePosition` (`:20460`) read it.
/// The port's `wet_block` runs at the tick tail after the fused arms have
/// already moved the box, so `p.wet` there is the NEXT tick's probe; the
/// fused aiStyle-26 arms (A04-0082) consult this fresh probe for their
/// movement/integrate decision and keep the previous tick's probe in
/// `p.wet_latch` for their AI reads (A04-0145). Mirrors `wet_block`'s
/// gates: `ignoreWater` (`:16800`), the ≤40-row dry fold
/// (`Collision.cs:1597-1598`), the 242/302/638 preamble (`:16796-16799`),
/// the 34 lava dry-out (`:16838-16841`) and the 80 never-wet rule
/// (`:16842-16845`). `Some(f)` = wet + the `:17628-17669` factor with the
/// `:17008-17013` sticky honey/shimmer flags folded in; `None` = dry.
pub(crate) fn fresh_wet_factor(p: &Projectile, world: &World) -> Option<f32> {
    if p.ignore_water || world.height <= 40 || matches!(p.kind, 80 | 242 | 302 | 638) {
        return None;
    }
    if p.kind == 34 && crate::player::lava_collision(world, p.pos.x, p.pos.y, p.w, p.h) {
        return None;
    }
    let (wet_now, honey, shimmer) =
        crate::npc_ai_slime::wet_collision(world, p.pos.x, p.pos.y, p.w as i32, p.h as i32);
    if !wet_now {
        return None;
    }
    Some(if p.shimmer_wet || shimmer {
        0.375
    } else if p.honey_wet || honey {
        0.25
    } else {
        0.5
    })
}

/// [`fresh_wet_factor`] as the bare `:16925` `wet` bool.
pub(crate) fn fresh_wet(p: &Projectile, world: &World) -> bool {
    fresh_wet_factor(p, world).is_some()
}

/// `HandleMovement`'s wet drag (`Projectile.cs:17626-17669`) given the
/// FULL-velocity `TileCollision` result: scale the post-collision velocity by
/// the liquid factor, then restore each CHANGED axis to its full
/// post-collision value (the blocked-axis restore — `:17633-17640` shimmer /
/// `:17647-17654` honey / `:17661-17668` water, the three byte-identical
/// arms). `before` is the C# `vector2/3/4` — the PRE-collision velocity;
/// `post` the resolved `base.velocity`. RNG-neutral: no draws.
fn wet_drag(post: glam::Vec2, before: glam::Vec2, f: f32) -> glam::Vec2 {
    let mut wet = post * f;
    if post.x != before.x {
        wet.x = post.x;
    }
    if post.y != before.y {
        wet.y = post.y;
    }
    wet
}

/// `correctSlopeCollision` (`Projectile.cs:461`) — set from
/// `Main.projPet[Type]` in `SetDefaults` (`:722`), plus the three explicit
/// `= true` overrides: 1098 (`:10304`), 1105 (`:10356`), 1123 (`:10568`).
/// `HandleMovement`'s wet slope post-pass runs only when this is FALSE
/// (`:17670 if (!correctSlopeCollision)`).
pub(crate) fn correct_slope_collision(kind: u16) -> bool {
    crate::projectile::proj_pet(kind) || matches!(kind, 1098 | 1105 | 1123)
}

/// `ProjectileID.Sets.IsAPhaseblade` (`ProjectileID.cs:33`) — the 19
/// phaseblade/phaser kinds (`projectile.rs::is_a_phaseblade`'s set).
fn is_phaseblade(kind: u16) -> bool {
    matches!(kind, 1059..=1072 | 1074 | 1075 | 1076 | 1101 | 1102)
}

/// `Projectile.GetCollisionParams` (`Projectile.cs:19887-20042`) VERBATIM
/// for the wet probe: returns `(colWidth, colHeight, offsetX, offsetY)`
/// with `offset = Center - (colWidth, colHeight) * resizeAnchor`
/// (`:17602-17603`). Mirrors the C# arm order, including the two
/// independent pre-chain overrides (aiStyle 60, 1097) and the default
/// `(0.5, 0.5)` anchor; `projectile.rs::collision_params` is the partial
/// shared table the dry probes still read (cross-file gap outside F090).
fn get_collision_params(p: &Projectile) -> (f32, f32, f32, f32) {
    let style = crate::projectile::proj_data(p.kind).map_or(255, |d| d.ai_style);
    let w = p.w;
    let h = p.h;
    let mut cw = w;
    let mut ch = h;
    let mut ax = 0.5f32;
    let mut ay = 0.5f32;
    // `:19892-19901` — the two independent pre-chain overrides.
    if style == 60 {
        cw = 1.0;
        ch = 1.0;
    }
    if p.kind == 1097 {
        cw = 2.0;
        ch = 2.0;
    }
    if p.kind == 1023 {
        cw = 14.0;
        ch = 14.0;
    } else if p.kind == 969 {
        cw = 18.0;
        ch = 32.0;
    } else if matches!(p.kind, 771 | 822 | 823 | 843 | 846 | 845 | 852) {
        cw = w;
        ch = 34.0;
        ax = 0.75;
        ay = 0.75;
    } else if matches!(p.kind, 824 | 839 | 840 | 850 | 853) {
        cw = w;
        ch = 58.0;
        ax = 0.75;
        ay = 0.75;
    } else if matches!(p.kind, 826 | 830 | 838) {
        cw = w;
        ch = 38.0;
        ax = 0.75;
        ay = 0.75;
    } else if matches!(p.kind, 828 | 829 | 827 | 844) {
        cw = w;
        ch = 22.0;
        ax = 0.75;
        ay = 0.75;
    } else if style == 29
        || style == 49
        || matches!(p.kind, 28 | 1136 | 906 | 903 | 904 | 910 | 1077)
    {
        cw = w - 8.0;
        ch = h - 8.0;
    } else if matches!(p.kind, 250 | 267 | 297 | 323 | 3 | 711) {
        // `:19941-19945` — the 6×6 arm (the c2037 kind-3 case).
        cw = 6.0;
        ch = 6.0;
    } else if p.kind == 383 {
        cw = 14.0;
        ch = 14.0;
    } else if p.kind == 308 {
        cw = 26.0;
        ch = h;
    } else if matches!(p.kind, 663 | 665 | 667 | 677 | 678 | 679 | 691 | 692 | 693) {
        cw = 16.0;
        ch = h;
    } else if matches!(p.kind, 688 | 689 | 690) {
        cw = 16.0;
        ch = h;
        ax = 0.5;
        ay = 1.0;
    } else if matches!(p.kind, 669 | 706) {
        cw = 10.0;
        ch = 10.0;
    } else if matches!(p.kind, 261 | 277) {
        cw = 26.0;
        ch = 26.0;
    } else if matches!(
        p.kind,
        481 | 491 | 106 | 262 | 271 | 270 | 272 | 273 | 274 | 280 | 288 | 301 | 320 | 333 | 335
            | 343 | 344 | 497 | 496 | 6 | 19 | 113 | 52 | 520 | 523 | 585 | 598 | 599 | 636 | 837
            | 861 | 867 | 971 | 975 | 1000 | 1052 | 1088
    ) || is_phaseblade(p.kind)
    {
        cw = 10.0;
        ch = 10.0;
    } else if matches!(p.kind, 514 | 1024) {
        cw = 4.0;
        ch = 4.0;
    } else if matches!(
        p.kind,
        1116 | 1038 | 248 | 247 | 507 | 508 | 662 | 680 | 685 | 757 | 928
    ) {
        cw = w - 12.0;
        ch = h - 12.0;
    } else if style == 18 || p.kind == 254 {
        cw = w - 36.0;
        ch = h - 36.0;
    } else if matches!(p.kind, 182 | 190 | 33 | 229 | 237 | 243 | 866) {
        cw = w - 20.0;
        ch = h - 20.0;
    } else if style == 27 {
        cw = w - 12.0;
        ch = h - 12.0;
    } else if p.kind == 533 && p.ai[0] >= 6.0 {
        cw = w + 6.0;
        ch = h + 6.0;
    } else if p.kind == 755 && p.ai[0] >= 0.0 {
        cw = w + 6.0;
        ch = h + 6.0;
    } else if matches!(p.kind, 582 | 634 | 635 | 902) {
        cw = 8.0;
        ch = 8.0;
    } else if p.kind == 617 {
        cw = ((20.0 * p.scale) as i32) as f32;
        ch = cw;
    } else if p.kind == 304 {
        cw = 4.0;
        ch = 4.0;
    } else if style == 9 {
        cw = 4.0;
        ch = 4.0;
    } else if matches!(p.kind, 931 | 1039) {
        cw = 4.0;
        ch = 4.0;
    }
    // `:17603` — `vector = Center - new Vector2(colWidth, colHeight) * resizeAnchor`.
    let ox = w * 0.5 - cw * ax;
    let oy = h * 0.5 - ch * ay;
    (cw, ch, ox, oy)
}

/// `HandleMovement`'s `flag6` (`Projectile.cs:17492-17600`), passed as
/// both `Collision.TileCollision` fall-through flags at `:17631`/`:17645`/
/// `:17659`. The player-dependent arms (`:17494-17517`: the owned pets'
/// `Main.player[owner]` bottom `- 12` rule and the 500/653/1018 `+4` rule)
/// read `p.owner_bottom`, the local owner's live `Bottom.Y` stamped by the
/// pool sub-step loop beside `wet_capture`; `None` (unstamped helper call /
/// non-local owner) falls back to the `should_fall_through` carrier the pet
/// AIs latch (`pet_fall_through`, `projectile_ai067_b.rs:102`). Every other
/// arm is the verbatim C# order.
pub(crate) fn handle_movement_flag6(p: &Projectile, style: u8) -> bool {
    let mut flag6 = true;
    if crate::projectile::proj_pet(p.kind) {
        // `:17494-17501` — `flag6 = false; if (Main.player[owner].position.Y
        // + height - 12f > position.Y + height) flag6 = true`.
        flag6 = match p.owner_bottom {
            Some(pb) => pb - 12.0 > p.pos.y + p.h,
            None => p.should_fall_through,
        };
    }
    if matches!(p.kind, 500 | 653 | 1018) {
        // `:17502-17517` — `flag6 = false; if (Main.player[owner].Bottom.Y >
        // Bottom.Y + 4f) flag6 = true`.
        flag6 = match p.owner_bottom {
            Some(pb) => pb > p.pos.y + p.h + 4.0,
            None => p.should_fall_through,
        };
    }
    if p.kind == 378 {
        flag6 = false;
    }
    if style == 62 {
        flag6 = true;
    }
    if style == 66 {
        flag6 = true;
    }
    if matches!(p.kind, 317 | 373) {
        flag6 = true;
    }
    if matches!(p.kind, 281 | 253) {
        flag6 = false;
    }
    if style == 53 {
        flag6 = false;
    }
    if style == 197 {
        flag6 = true;
    }
    if matches!(p.kind, 9 | 1037 | 1049 | 12 | 15 | 13) {
        flag6 = false;
    }
    if style == 10
        && crate::projectile::FALLING_BLOCK_NO_PLATFORM_FALL.contains(&p.kind)
    {
        flag6 = false;
    }
    if p.kind == 24 {
        flag6 = false;
    }
    if style == 99 && p.ai[0] == -2.0 {
        flag6 = false;
    }
    match p.kind {
        663 | 665 | 667 | 677 | 678 | 679 | 688 | 689 | 690 | 691 | 692 | 693 | 1105 => {
            flag6 = false;
        }
        759 => flag6 = true,
        1020 => {
            // `:17590-17595` — `WrapAngle(rotation) >= PI/2 || < -PI/2`.
            let num = crate::projectile::wrap_angle(p.rot);
            flag6 = num >= std::f32::consts::FRAC_PI_2 || num < -std::f32::consts::FRAC_PI_2;
        }
        _ => {}
    }
    if p.decides_manual_fall_through
        || crate::projectile::proj_data(p.kind)
            .is_some_and(|d| d.decides_manual_fall_through)
    {
        // `:17597-17600` - `if (decidesManualFallThrough) flag6 = shouldFallThrough`.
        flag6 = p.should_fall_through;
    }
    flag6
}

/// The shared core of [`wet_velocity`] / [`wet_velocity_mut`]: returns
/// `(disp, new_vel)` where `disp` is the `UpdatePosition` displacement and
/// `new_vel` is `Some` on the wet tile-collide arm — the C# writes
/// `velocity = Collision.TileCollision(...)` on the slot
/// (`:17631`/`:17645`/`:17659`) and the slope pass assigns `velocity.X =
/// vector5.Z; velocity.Y = vector5.W` (`:17709-17710`; aiStyle 137 Y-only
/// `:17686`). `None` = the slot's `vel` is untouched (dry / free-move /
/// latch gates).
fn wet_step(
    p: &Projectile,
    world: &World,
) -> (glam::Vec2, Option<glam::Vec2>, bool) {
    wet_step_factor(p, world, None)
}

fn wet_step_factor(
    p: &Projectile,
    world: &World,
    forced: Option<f32>,
) -> (glam::Vec2, Option<glam::Vec2>, bool) {
    // `:16775` — `Vector2 wetVelocity = velocity;` captured BEFORE `AI()`
    // (`:16785`). Every `HandleMovement` gate that never rewrites
    // `wetVelocity` (the `:17490` free-move gate, the `:17604` latch gate,
    // the `:17606` aiStyle-10 arm) integrates THIS pre-AI capture at
    // `:20460-20463`; the pool sub-step loop stamps it on `p.wet_capture`
    // (a direct helper call that did not run the loop falls back to `p.vel`).
    let capture = p.wet_capture.unwrap_or(p.vel);
    // `:20456-20459` — `UpdatePosition`'s skip list returns before the
    // `position += wetVelocity` integrate; it does NOT skip
    // `HandleMovement`'s wet arm (`:17626-17713`), which still runs the
    // `TileCollision` + drag + slope pass and writes `velocity` back.
    let skips = update_position_skips(p);
    let Some(f) = forced.or_else(|| wet_factor(p)) else {
        return (p.vel, None, false);
    };
    if !p.tile_collide {
        // `:17490` — `if (tileCollide)`: the whole tile pass is closed, so
        // `HandleMovement` never rewrites `wetVelocity` (the `:17626` drag
        // never runs); `UpdatePosition` integrates the `:16775` capture
        // while wet (`:20460-20463`) — the `:20456` skip list returns first.
        if skips {
            return (glam::Vec2::ZERO, None, false);
        }
        return (capture, None, false);
    }
    // `:17604-17606` — the latch gate + the aiStyle-10 arm precede the
    // `else if (base.wet)` factor block; neither writes `wetVelocity`
    // (the `:16775` capture integrates unless `UpdatePosition` skips).
    let style = crate::projectile::proj_data(p.kind).map_or(255, |d| d.ai_style);
    if style == 10
        || (matches!(p.kind, 440 | 449 | 606) && p.ai[1] == 1.0)
        || (p.kind == 466 && p.local_ai[1] == 1.0)
        || (matches!(p.kind, 580 | 640) && p.local_ai[1] > 0.0)
    {
        return if skips {
            (glam::Vec2::ZERO, None, false)
        } else {
            (capture, None, false)
        };
    }
    let before = p.vel;
    // `:17602-17603` — `GetCollisionParams` then `vector = Center - new
    // Vector2(colWidth, colHeight) * resizeAnchor`: the probe box is NOT
    // the slot box for the shrunk/anchor rows (aiStyle 60, 969, the DD2
    // sentries, the phaseblades, …). [`get_collision_params`] carries the
    // full C# table (a06-x109-3; a06-410).
    let (cw, ch, ox, oy) = get_collision_params(p);
    let probe_box = [p.pos.x + ox, p.pos.y + oy];
    // `:17492-17600` — `flag6` for BOTH the fallThrough and fall2 slots
    // and `ignoreDoors = Main.projPet[type]` (`:17493`). The pet kinds
    // collide through closed doors (the 10/388 `SET_CLOSED_DOORS` skip).
    let fall = handle_movement_flag6(p, style);
    let tc = if crate::projectile::proj_pet(p.kind) {
        crate::collision::tile_collision_ignore_doors(
            world,
            probe_box,
            [p.vel.x, p.vel.y],
            cw,
            ch,
            fall,
            fall,
        )
    } else {
        crate::collision::tile_collision(
            world,
            probe_box,
            [p.vel.x, p.vel.y],
            cw,
            ch,
            fall,
            fall,
        )
    };
    let post = glam::Vec2::new(tc.vel[0], tc.vel[1]);
    // `:17631`/`:17645`/`:17659` — the C# `velocity = Collision.TileCollision(...)`
    // slot write-back. Starts at the post-collision velocity; the slope pass
    // below overwrites it when it runs (`:17686` / `:17709-17710`).
    let mut new_vel = post;
    // `:17670-17712` — the wet SLOPE post-pass, gated on `!correctSlopeCollision`
    // (`:722` = `Main.projPet[type]`; the 1098/1105/1123 overrides flip it true).
    // C# collides the BOX (`vector`) with the post-`TileCollision` velocity, then
    // writes `position = vector + vector6` (`vector6 = position - box`) and
    // `velocity.X = vector5.Z; velocity.Y = vector5.W`. The port folds the
    // position delta into the pure displacement and carries the velocity into
    // `new_vel` for the [`wet_velocity_mut`] write-back.
    let mut slope_disp = glam::Vec2::ZERO;
    let mut slope_snapped = false;
    if !correct_slope_collision(p.kind) {
        let sc = crate::collision::slope_collision(
            world,
            probe_box,
            [post.x, post.y],
            cw,
            ch,
            true,
        );
        if style == 137 {
            // `:17674-17687` — the aiStyle-137 variant takes ONLY the Y axis
            // (`position.Y = vector.Y + vector6.Y`, `velocity.Y = vector5.W`).
            slope_snapped = sc.pos[1] != probe_box[1];
            slope_disp.y += sc.pos[1] - probe_box[1];
            new_vel.y = sc.vel[1];
        } else {
            // `:17706-17710` — both axes.
            slope_snapped = sc.pos[0] != probe_box[0] || sc.pos[1] != probe_box[1];
            slope_disp.x += sc.pos[0] - probe_box[0];
            slope_disp.y += sc.pos[1] - probe_box[1];
            new_vel.x = sc.vel[0];
            new_vel.y = sc.vel[1];
        }
    }
    if skips {
        // `:20456-20459` — the skip list returns from `UpdatePosition`
        // BEFORE `position += wetVelocity` (and its correctSlopeCollision
        // post-pass): only `HandleMovement`'s slope pass moved `position`.
        return (slope_disp, Some(new_vel), slope_snapped);
    }
    let mut disp = wet_drag(post, before, f);
    disp += slope_disp;
    (disp, Some(new_vel), slope_snapped)
}

/// `UpdatePosition`'s `tileCollide = false` integrate (`:20460-20467`): while
/// wet the `:16775` pre-AI `wetVelocity` capture (`p.wet_capture`, stamped by
/// the pool sub-step loop), else the post-AI `p.vel` (`:20464-20466`). The
/// free-move arms (`:17490` closes the whole tile pass, so `HandleMovement`
/// never rewrites `wetVelocity`) call this instead of `pos += vel`, so a wet
/// free mover integrates the capture rather than the AI-modified velocity.
#[inline]
pub(crate) fn free_move_velocity(p: &Projectile) -> glam::Vec2 {
    // `:20456-20459` — `UpdatePosition`'s skip list returns BEFORE the
    // `if (wet) position += wetVelocity; else position += velocity;` integrate
    // (`:20460-20467`), wet or dry.
    if update_position_skips(p) {
        return glam::Vec2::ZERO;
    }
    if p.wet {
        p.wet_capture.unwrap_or(p.vel)
    } else {
        p.vel
    }
}

/// THE `wet_velocity` helper (S1-P-i57, R-244-1): the integrate-swap vector
/// for the generic movement funnels — the C# `wetVelocity` local that
/// `UpdatePosition` (`:20460-20467`) integrates while wet. PURE (no slot
/// writes, no draws): it returns only the displacement (the legacy
/// `&Projectile` wrapper over [`wet_step`]). See [`wet_velocity_mut`] for
/// the C#-faithful form that also writes the velocity back into the slot.
/// * dry (`wet_factor` `None`) → `p.vel` untouched — byte-identical to the
///   pre-port integrate, no probe (`:20464-20466` `position += velocity`).
/// * skip-listed (`:20456`, see [`update_position_skips`]) while wet →
///   `HandleMovement`'s wet arm STILL runs (full-velocity `TileCollision`,
///   the `:17626-17669` drag, the `:17670-17712` slope pass + the velocity
///   write-back via [`wet_velocity_mut`]); `UpdatePosition` returns before
///   the `position += wetVelocity` integrate, so the returned displacement
///   is only the slope pass's position delta (`:20458`).
/// * `tileCollide = false` → the `:16775` pre-AI capture (`p.wet_capture`,
///   stamped by the pool sub-step loop): the `:17490` gate closes the whole
///   tile pass, so the `:17626` drag never runs; the free move integrates
///   the un-scaled capture (never the post-AI `p.vel`).
/// * latch-gated (`:17604` 440/449/606 `ai[1] == 1` / 466 `localAI[1] == 1`
///   / 580/640 `localAI[1] > 0`) or aiStyle 10 (`:17606`): `HandleMovement`
///   overwrites no `wetVelocity` — the `:16775` capture integrates (the
///   aiStyle-10 arm's own `TileCollision` chain is the recorded dry-arm fold).
/// * `tileCollide = true` wet → the `:17626-17669` wet arm's VALUE (the d3
///   `boulder_movement` reference): FULL-velocity `TileCollision` then
///   [`wet_drag`] scale + blocked-axis restore, then the `:17670-17712`
///   slope post-pass ([`correct_slope_collision`] gate; the slope's
///   position delta folds into the returned displacement).
///
/// Folds (recorded, ANALYSIS): the `:17490-17600` `flag6` fall-through
/// and `ignoreDoors` flags are PORTED ([`handle_movement_flag6`] +
/// `proj_pet`, `:17492-17600`); the `:17494-17517` player-dependent
/// projPet/500/653/1018 arms read the slot's `owner_bottom` (`Main.player
/// [owner]` Bottom.Y stamped by the pool sub-step loop; `None` falls back
/// to the `should_fall_through` carrier the pet AIs latch via
/// `pet_fall_through`, `projectile_ai067_b.rs:98`). The `:17604` 440/449/606-ai[1]==1 /
/// 466/580/640-localAI[1] latch gate stays with the dry arms' existing
/// fold; `GetCollisionParams` is PORTED VERBATIM in
/// [`get_collision_params`] (`:19887-20042`) — the probe collides
/// `Center - (cw, ch) * resizeAnchor` (`:17602-17603`), not the slot box.
/// The `:17670-17712` wet slope post-pass is
/// PORTED ([`correct_slope_collision`] + [`crate::collision::slope_collision`],
/// its position delta folded into the returned displacement). The aiStyle-10
/// falling-block arm (`:17606`) runs its OWN `TileCollision` chain and never
/// writes `wetVelocity` — exempt (the un-scaled capture integrates). The
/// `:17604` latch gate (the 440/449/606 `ai[1] == 1` / 466 `localAI[1] == 1`
/// / 580/640 `localAI[1] > 0` states) wraps the whole factor block — those
/// latched states skip the drag too.
#[cfg(test)]
pub(crate) fn wet_velocity(p: &Projectile, world: &World) -> glam::Vec2 {
    wet_step(p, world).0
}

/// The a06-x109-5 write-back twin of [`wet_velocity`]: the same
/// `wetVelocity` displacement, and it writes the slot's `p.vel` to the
/// POST-collision velocity the C# `HandleMovement` stores —
/// `velocity = Collision.TileCollision(...)` (`:17631`/`:17645`/`:17659`)
/// and the slope pass's `velocity.X = vector5.Z; velocity.Y = vector5.W`
/// (`:17709-17710`; aiStyle 137 Y-only `:17686`). Dry / free-move /
/// skip-list / latch-exempt slots leave `p.vel` untouched (`wet_step`'s
/// `None`), exactly as the C# skips those passes.
///
/// F470 closed: every production wet-integrate call site now calls this
/// write-back form (`projectile.rs`, `projectile_ai001_a..e.rs`,
/// `projectile_ai026_a..b.rs`, `projectile_ai_darts.rs`,
/// `projectile_ai_light_items.rs`, `projectile_ai_moonlord.rs`,
/// `projectile_ai_thrown.rs`, `projectile_frost_shots.rs`,
/// `projectile_special_bullets.rs`, `special_arrows.rs`, `grapple.rs`); the
/// pure [`wet_velocity`] wrapper is kept `cfg(test)` only.
pub(crate) fn wet_velocity_mut(p: &mut Projectile, world: &World) -> glam::Vec2 {
    let (disp, new_vel, _) = wet_step(p, world);
    if let Some(v) = new_vel {
        p.vel = v;
    }
    disp
}

/// [`wet_velocity_mut`] plus the C# `flag` part from the wet slope pass
/// (`:17690-17705`/`:17886-17901`): `true` when `SlopeCollision` snapped the
/// probe box position. Callers OR it into their blocked flag.
pub(crate) fn wet_velocity_mut_flagged(
    p: &mut Projectile,
    world: &World,
) -> (glam::Vec2, bool) {
    let (disp, new_vel, slope_snapped) = wet_step(p, world);
    if let Some(v) = new_vel {
        p.vel = v;
    }
    (disp, slope_snapped)
}

/// The fused aiStyle-9 `HandleMovement` wet factor (16/34/79): the dispatch
/// runs the generic wet machine AFTER the AI/HandleMovement arm, so `p.wet`
/// is one tick stale. Only kind 34 (Flamelash: `!ignoreWater`, not on the
/// `:16796-16799` clear list) can enter liquid on a tick where `p.wet` is
/// still false; 16 and 79 set `ignoreWater`. Mirrors `:16806-16807` /
/// `:16838-16841`: kind 34 dries out in lava, otherwise the fresh
/// `WetCollision` probe picks the `:17628-17669` drag (honey 0.25 / shimmer
/// 0.375 / else 0.5). `None` = dry (`p.vel` integrates).
pub(crate) fn ai9_handle_wet(p: &Projectile, world: &World) -> Option<f32> {
    if p.kind == 34
        && world.height > 40
        && crate::player::lava_collision(world, p.pos.x, p.pos.y, p.w, p.h)
    {
        return None;
    }
    if p.wet {
        return wet_factor(p);
    }
    if p.kind != 34 || p.ignore_water || world.height <= 40 {
        return None;
    }
    let (wet_now, honey, shimmer) =
        crate::npc_ai_slime::wet_collision(world, p.pos.x, p.pos.y, p.w as i32, p.h as i32);
    if !wet_now {
        return None;
    }
    Some(if shimmer {
        0.375
    } else if honey {
        0.25
    } else {
        0.5
    })
}

/// [`wet_velocity_mut`] with an explicit drag factor (the fresh-probe
/// [`ai9_handle_wet`] entry tick, where `p.wet` has not latched yet).
pub(crate) fn wet_velocity_fresh_mut(p: &mut Projectile, world: &World, f: f32) -> glam::Vec2 {
    let (disp, new_vel, _) = wet_step_factor(p, world, Some(f));
    if let Some(v) = new_vel {
        p.vel = v;
    }
    disp
}

/// `UpdatePosition`'s skip list (`Projectile.cs:20456`) VERBATIM: aiStyles
/// 4/38/84/148, the aiStyle-7 `ai[0] == 2` attached-hook latch, the
/// 440/449/606 `ai[1] == 1` latch, aiStyle-93 `ai[0] < 0`, the
/// 540/756/818/856/961/1041/1125/933/1100 kinds and `IsAGolfBall`
/// (`ProjectileID.cs:285`: 721 + 739-752). In the C# a skipped slot returns
/// from `UpdatePosition` BEFORE `position += wetVelocity` (`:20456-20459`) —
/// `HandleMovement`'s wet arm (`:17626-17713`) still runs first: the
/// full-velocity `TileCollision`, the drag, the slope pass and the
/// `velocity` write-back all apply, and only the slope pass moves the
/// position (the `wet_step` skip branch returns `slope_disp` with
/// `Some(new_vel)`). The golf engine (`projectile_ai_golf.rs:243`'s
/// `p.pos = body.position`) and the aiStyle-4 vine fold (`projectile.rs`)
/// keep their own position writers; the port's stand-ins integrate these
/// kinds dry today (a pre-existing fold) — untouched here. The
/// dead `AI_015_HandleMovementCollision_Old` (`:44171`/`:44201`, no caller —
/// grep finds only the definition) is cited dead, not owed.
pub(crate) fn update_position_skips(p: &Projectile) -> bool {
    let style = crate::projectile::proj_data(p.kind).map_or(255, |d| d.ai_style);
    matches!(style, 4 | 38 | 84 | 148)
        || (style == 7 && p.ai[0] == 2.0)
        || (matches!(p.kind, 440 | 449 | 606) && p.ai[1] == 1.0)
        || (style == 93 && p.ai[0] < 0.0)
        || matches!(
            p.kind,
            540 | 756 | 818 | 856 | 961 | 1041 | 1125 | 933 | 1100
        )
        || matches!(p.kind, 721 | 739..=752)
}

/// The liquid kind a splash edge resolved to (`Projectile.cs:16855-16925`
/// entry / `:16937-17006` exit): the entry reads the FRESH lava probe, the
/// exit the OLD `lavaWet` flag; then shimmer, then honey, else water. The
/// g15 `item::SplashKind` mirror (keep-one at merge: the two enums are
/// shape-identical, the hosts differ).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SplashKind {
    Water,
    Lava,
    Honey,
    Shimmer,
}

/// `ProjectileID.Sets.IsDestroyedByWater` (`ProjectileID.cs:287`:
/// `CreateBoolSet(85, 15, 188, 34, 1097, 1106)`).
fn is_destroyed_by_water(kind: u16) -> bool {
    matches!(kind, 85 | 15 | 188 | 34 | 1097 | 1106)
}

/// One tick of the generic wet machine (`Projectile.cs:16796-17017`), run
/// by the dispatch AFTER the AI sub-steps (the C# position: post-`AI()`,
/// pre-`HandleMovement`). Returns `true` when a `Kill()` fired inside the
/// block (the `IsDestroyedByWater` arm `:16830` or the type-80 lava kill
/// `:16848`) — the caller applies the pool's kill convention (the
/// `kill_time_left` latch + the end-of-tick death hook). The C# `Kill()`
/// does NOT return from `Update`: the rest of the block still runs on the
/// dead slot, so the machine keeps updating the flags after a kill.
pub(crate) fn wet_block(p: &mut Projectile, world: &World) -> bool {
    // `:16796-16799` — the wet-clear preamble (the Empress bullet 242, the
    // FairyQueenRangedItemShot 302, the MoonlordArrow 638 never hold wet).
    if matches!(p.kind, 242 | 302 | 638) {
        p.wet = false;
    }
    // `:16800` — the ignoreWater gate skips the WHOLE block.
    if p.ignore_water {
        return false;
    }
    // `:16806-16807` — LavaCollision (full box) THEN WetCollision (inset
    // probe, sets the honey/shimmer out-params). The ≤40-tile dry fold
    // (module doc) reproduces Utils.Clamp's min>max empty scan.
    let dry_world = world.height <= 40;
    let lava = !dry_world
        && crate::player::lava_collision(world, p.pos.x, p.pos.y, p.w, p.h);
    let (mut wet_now, honey, shimmer) = if dry_world {
        (false, false, false)
    } else {
        crate::npc_ai_slime::wet_collision(world, p.pos.x, p.pos.y, p.w as i32, p.h as i32)
    };
    // `:16808-16819` — the flags LATCH (sticky until the dry-clear tail).
    if lava {
        p.lava_wet = true;
    }
    if honey {
        p.honey_wet = true;
    }
    if shimmer {
        p.shimmer_wet = true;
    }
    let mut killed = false;
    // `:16826-16837` — the OLD wet flag + !lavaWet: the water-destroyed
    // kinds die; the FireArrow 2 transforms into the WoodenArrow 1
    // (`TransformType` `:707-710` writes ONLY the type — no SetDefaults
    // re-read) and zeroes its light.
    if p.wet && !p.lava_wet {
        if is_destroyed_by_water(p.kind) {
            killed = true;
        }
        if p.kind == 2 {
            p.kind = 1;
            p.light = 0.0;
        }
    }
    // `:16838-16841` — the Vilethorn base 34 in lava dries out completely
    // (`flag2 = (wet = (lavaWet = false))`).
    if p.kind == 34 && p.lava_wet {
        wet_now = false;
        p.wet = false;
        p.lava_wet = false;
    }
    // `:16842-16850` — the Sandgun ball 80 never holds wet; a fresh lava
    // probe with `ai[0] >= 0` kills it.
    if p.kind == 80 {
        wet_now = false;
        p.wet = false;
        if lava && p.ai[0] >= 0.0 {
            killed = true;
        }
    }
    // `:16851-16926` — the ENTRY edge: wetCount == 0 + !wet + not the
    // Beetle 155. NO cooldown is set here (the C# entry arm has no
    // wetCount write — the exit-only asymmetry, verbatim).
    if wet_now {
        if p.kind != 155 && p.wet_count == 0 && !p.wet {
            let kind = if !lava {
                if p.shimmer_wet {
                    SplashKind::Shimmer
                } else if p.honey_wet {
                    SplashKind::Honey
                } else {
                    SplashKind::Water
                }
            } else {
                SplashKind::Lava
            };
            p.wants_wet_splash = Some((true, kind));
        }
        p.wet = true;
    } else if p.wet {
        // `:16927-17006` — the EXIT edge: the Beetle 155 halves its fall
        // instead of splashing (`:16930-16933`); every other kind arms the
        // 10-tick cooldown (`:16936`) and resolves the kind from the OLD
        // flags (the dry-clear below has not run yet).
        p.wet = false;
        if p.kind == 155 {
            p.vel.y *= 0.5;
        } else if p.wet_count == 0 {
            p.wet_count = 10;
            let kind = if !p.lava_wet {
                if p.shimmer_wet {
                    SplashKind::Shimmer
                } else if p.honey_wet {
                    SplashKind::Honey
                } else {
                    SplashKind::Water
                }
            } else {
                SplashKind::Lava
            };
            p.wants_wet_splash = Some((false, kind));
        }
    }
    // `:17008-17013` — dry clears the three kind flags (NOT wet itself).
    if !p.wet {
        p.lava_wet = false;
        p.honey_wet = false;
        p.shimmer_wet = false;
    }
    // `:17014-17017` — the cooldown tail.
    if p.wet_count > 0 {
        p.wet_count -= 1;
    }
    killed
}

// --- W4-d53 batch-4 machine witnesses (WRITTEN NOT RUN — code-only) --------
#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use tr_core::tile::{LiquidKind, Tile};

    /// A 200×200 world (above the ≤40 dry fold) with a 10×4 liquid pond at
    /// tiles (20..30, 100..104); `kind` picks the liquid.
    fn pond(kind: LiquidKind) -> World {
        let mut w = World::new("t".into(), 200, 200);
        for x in 20..30 {
            for y in 100..104 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 0, ..Default::default() };
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(kind);
            }
        }
        w
    }

    /// A 10×10 shot parked inside the pond (centre probe overlaps).
    fn shot(kind: u16) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.w = 10.0;
        p.h = 10.0;
        p.pos = Vec2::new(25.0 * 16.0, 101.0 * 16.0);
        p
    }

    /// A SetDefaults-shaped slot: `proj_data` supplies the stock box and
    /// `ignoreWater` (kind 3 is the 22×22 Shuriken, aiStyle 2, `:843-851`;
    /// 242/302/638/466/449/606/580/640 set `ignoreWater = true`). Kind 111
    /// (18×18 aiStyle-26 pet, `:2023-2032`) has no `ProjData` row yet, so
    /// its stock box is listed here; other kinds keep the `shot` box.
    fn defaulted(kind: u16) -> Projectile {
        let mut p = shot(kind);
        match crate::projectile::proj_data(kind) {
            Some(d) => {
                p.w = d.w;
                p.h = d.h;
                p.ignore_water = d.ignore_water;
            }
            None if kind == 111 => {
                p.w = 18.0;
                p.h = 18.0;
            }
            None => {}
        }
        p
    }

    /// `:16851-16925` — the water ENTRY edge queues the splash and sets
    /// wet, but arms NO cooldown (the entry-only asymmetry). A second wet
    /// tick queues nothing (the `!wet` gate).
    #[test]
    fn w4_d53_entry_edge_sets_wet_without_a_cooldown() {
        let w = pond(LiquidKind::Water);
        let mut p = shot(3);
        assert!(!wet_block(&mut p, &w));
        assert!(p.wet && !p.lava_wet && !p.honey_wet && !p.shimmer_wet);
        assert_eq!(p.wet_count, 0, "the entry arm sets NO cooldown");
        assert_eq!(p.wants_wet_splash.take(), Some((true, SplashKind::Water)));
        assert!(!wet_block(&mut p, &w));
        assert!(p.wants_wet_splash.is_none(), "no re-entry churn");
    }

    /// `:16927-17006` — the EXIT edge arms wetCount = 10 and queues the
    /// exit splash; the cooldown then counts down once per tick and blocks
    /// a re-entry splash until it runs out (`:16851`'s wetCount gate).
    #[test]
    fn w4_d53_exit_edge_arms_the_ten_tick_cooldown() {
        let w = pond(LiquidKind::Water);
        let dry = World::new("d".into(), 200, 200);
        let mut p = shot(3);
        wet_block(&mut p, &w);
        p.wants_wet_splash.take();
        // Leave the liquid: the exit edge fires.
        assert!(!wet_block(&mut p, &dry));
        assert!(!p.wet);
        assert_eq!(p.wants_wet_splash.take(), Some((false, SplashKind::Water)));
        assert_eq!(p.wet_count, 9, "10 set at :16936, the tail decrements");
        // Re-enter while the cooldown runs: wet latches, NO splash.
        for expected in (0..9).rev() {
            wet_block(&mut p, &w);
            assert!(p.wants_wet_splash.is_none(), "the cooldown suppresses");
            assert_eq!(p.wet_count, expected);
        }
        // Cooldown spent: the next EXIT re-arms.
        wet_block(&mut p, &dry);
        assert_eq!(p.wants_wet_splash.take(), Some((false, SplashKind::Water)));
    }

    /// The kind resolution: lava first (the entry reads the FRESH probe,
    /// the exit the OLD flag), then shimmer, then honey, else water
    /// (`:16855-16925` / `:16937-17006`).
    #[test]
    fn w4_d53_the_liquid_kind_transitions_resolve() {
        for (liquid, expected) in [
            (LiquidKind::Lava, SplashKind::Lava),
            (LiquidKind::Shimmer, SplashKind::Shimmer),
            (LiquidKind::Honey, SplashKind::Honey),
            (LiquidKind::Water, SplashKind::Water),
        ] {
            let w = pond(liquid);
            let mut p = shot(3);
            wet_block(&mut p, &w);
            assert_eq!(p.wants_wet_splash.take(), Some((true, expected)), "{liquid:?} entry");
            let dry = World::new("d".into(), 200, 200);
            wet_block(&mut p, &dry);
            assert_eq!(p.wants_wet_splash.take(), Some((false, expected)), "{liquid:?} exit");
        }
    }

    /// `:16826-16837` — the IsDestroyedByWater kill (the 15 Starfury shot)
    /// and the FireArrow 2→1 transform + light-0 (type-only, no row re-read).
    #[test]
    fn w4_d53_water_kill_and_fire_arrow_transform() {
        let w = pond(LiquidKind::Water);
        let mut p = shot(15);
        p.wet = true; // the OLD flag gates the arm
        assert!(wet_block(&mut p, &w), "the 15 dies in water");
        let mut f = shot(2);
        f.wet = true;
        f.light = 0.8;
        assert!(!wet_block(&mut f, &w));
        assert_eq!(f.kind, 1, "TransformType(1)");
        assert_eq!(f.light, 0.0);
        // In LAVA the arm refuses (lavaWet latched): the 2 keeps its type.
        let l = pond(LiquidKind::Lava);
        let mut g = shot(2);
        g.wet = true;
        assert!(!wet_block(&mut g, &l));
        assert_eq!(g.kind, 2);
    }

    /// `:16838-16850` — the 34 lava dry-out and the 80 sandgun arm (never
    /// wet; the fresh lava probe + ai[0] >= 0 kills).
    #[test]
    fn w4_d53_the_34_dryout_and_80_lava_kill() {
        let l = pond(LiquidKind::Lava);
        let mut v = shot(34);
        v.wet = true;
        assert!(!wet_block(&mut v, &l));
        assert!(!v.wet && !v.lava_wet, "the 34 dries out in lava");
        assert!(v.wants_wet_splash.is_none());
        let mut s = shot(80);
        assert!(wet_block(&mut s, &l), "the 80 dies in lava (ai0 = 0)");
        assert!(!s.wet);
        let mut t = shot(80);
        t.ai[0] = -1.0;
        assert!(!wet_block(&mut t, &l), "ai0 < 0 refuses the kill");
    }

    /// `:16930-16933` — the Beetle 155 exit halves velocity.Y, queues no
    /// splash and arms no cooldown; its entry is suppressed too (`:16851`).
    #[test]
    fn w4_d53_the_155_carve_out() {
        let w = pond(LiquidKind::Water);
        let dry = World::new("d".into(), 200, 200);
        let mut p = shot(155);
        p.vel.y = 8.0;
        wet_block(&mut p, &w);
        assert!(p.wants_wet_splash.is_none(), "the 155 entry is suppressed");
        wet_block(&mut p, &dry);
        assert_eq!(p.vel.y, 4.0, "the exit halves the fall");
        assert_eq!(p.wet_count, 0);
        assert!(p.wants_wet_splash.is_none());
    }

    /// `:16796-16799` + `:16800` — the 242/302/638 preamble clears wet;
    /// their `SetDefaults` sets `ignoreWater = true` (Projectile.cs:3285 /
    /// :3975 / :6910), so the `:16800` gate skips the whole machine: wet
    /// stays false, no probe, no splash.
    #[test]
    fn w4_d53_the_preamble_and_ignore_water_gate() {
        let w = pond(LiquidKind::Water);
        for kind in [242u16, 302, 638] {
            let mut p = defaulted(kind);
            assert!(p.ignore_water, "kind {kind}: SetDefaults sets ignoreWater = true");
            p.wet = true;
            wet_block(&mut p, &w);
            // The preamble cleared wet, then the ignoreWater gate returned.
            assert!(!p.wet, "kind {kind}: wet stays false");
            assert!(p.wants_wet_splash.is_none(), "kind {kind}: no splash");
        }
        // The gate also keeps a non-preamble slot's old state (synthetic
        // ignoreWater=true slot: kind 3 does not set ignoreWater).
        let mut p = shot(3);
        p.ignore_water = true;
        p.wet = true;
        wet_block(&mut p, &w);
        assert!(p.wet, "the gate keeps the old state");
        assert!(p.wants_wet_splash.is_none());
    }

    /// The ≤40-tile dry fold (module doc): an 8×8 front-flow world probes
    /// dry without panicking (Utils.Clamp's min>max empty scan).
    #[test]
    fn w4_d53_small_worlds_fold_dry() {
        let mut w = World::new("s".into(), 8, 8);
        let i = w.index(2, 2);
        w.tiles[i].liquid = 255;
        let mut p = shot(3);
        p.pos = Vec2::new(32.0, 32.0);
        assert!(!wet_block(&mut p, &w));
        assert!(!p.wet && !p.lava_wet);
        assert!(p.wants_wet_splash.is_none());
    }

    /// `:17008-17013` (+ the `wetCount--` `:17014-17017`) — the dry-clear
    /// tail runs in the SAME Update call right after the exit arm: the exit
    /// arm resolves the kind from the old flags, then `!wet` clears the
    /// three kind flags.
    #[test]
    fn w4_d53_the_dry_clear_tail() {
        let w = pond(LiquidKind::Honey);
        let dry = World::new("d".into(), 200, 200);
        let mut p = shot(3);
        wet_block(&mut p, &w);
        assert!(p.honey_wet);
        wet_block(&mut p, &dry); // the exit tick: the kind read the flag
        assert_eq!(p.wants_wet_splash.take(), Some((false, SplashKind::Honey)));
        assert!(!p.honey_wet, "the same tick's tail clears (wet now false)");
        assert!(!p.lava_wet && !p.shimmer_wet);
    }

    // --- W4-d53 RETIRE: the shared wet_factor pick (WRITTEN NOT RUN) --------

    /// `:17628-17669` — the factor pick reads the slot's wet flags: shimmer
    /// ×0.375, honey ×0.25, water/lava ×0.5, dry `None`. The pick is the ONE
    /// shared shape the generic tile-collision integrate adopts (the d3
    /// boulder arm inlines the same constants; keep-one at the movement merge).
    #[test]
    fn w4_d53_wet_factor_picks_the_liquid_constant() {
        let mut p = shot(3);
        assert_eq!(wet_factor(&p), None, "dry: the :17612 gate never runs");
        p.wet = true;
        assert_eq!(wet_factor(&p), Some(0.5), "water ×0.5 (:17660)");
        p.lava_wet = true;
        assert_eq!(wet_factor(&p), Some(0.5), "lava folds into the water factor");
        p.honey_wet = true;
        assert_eq!(wet_factor(&p), Some(0.25), "honey ×0.25 (:17646)");
        p.shimmer_wet = true;
        assert_eq!(wet_factor(&p), Some(0.375), "shimmer ×0.375 (:17632) wins");
    }

    /// The factor pick agrees with the d3 boulder arm's inline constants
    /// (`boulder_movement` `2d01693ca`: shimmer 0.375 / honey 0.25 / else 0.5)
    /// — the keep-one contract: one shared pick, no per-arm divergence.
    #[test]
    fn w4_d53_wet_factor_matches_the_boulder_inline() {
        for (shimmer, honey, want) in [
            (true, false, 0.375f32),
            (false, true, 0.25),
            (false, false, 0.5),
            (true, true, 0.375), // shimmer precedes honey (:17628 before :17642)
        ] {
            let mut p = shot(3);
            p.wet = true;
            p.shimmer_wet = shimmer;
            p.honey_wet = honey;
            assert_eq!(wet_factor(&p), Some(want), "shimmer={shimmer} honey={honey}");
        }
    }

    // --- S1-P-i57: the wet_velocity helper + the skip-list gate -------------
    // WRITTEN NOT RUN (code-only). The A/B witness shape: same-seed, same
    // slot state, dry vs wet — the drag has NO draws, so the RNG stream is
    // untouched (RNG-neutral physics, not stream).

    /// `:20439-20446` dry arm — a DRY slot integrates the FULL velocity,
    /// byte-identical to the pre-port `pos += vel` (no probe, no writes).
    /// The A/B baseline: the wet arm below must differ ONLY by the factor.
    #[test]
    fn s1_p_i57_dry_integrates_the_full_velocity() {
        let w = pond(LiquidKind::Water);
        let mut p = shot(3);
        p.tile_collide = true;
        p.vel = Vec2::new(8.0, 4.0);
        // Dry: wet_factor None → p.vel untouched.
        assert_eq!(wet_velocity(&p, &w), Vec2::new(8.0, 4.0));
        assert_eq!(p.vel, Vec2::new(8.0, 4.0), "the helper is pure (no writes)");
    }

    /// `:17628-17669` wet arm — a WET tile-colliding slot in open water (no
    /// tile blocks the box) integrates `velocity × 0.5`. Same-seed A/B: the
    /// only difference from the dry witness is the ×0.5 factor, no draws.
    #[test]
    fn s1_p_i57_wet_water_halves_the_integrate() {
        let w = pond(LiquidKind::Water);
        let mut p = shot(3);
        p.tile_collide = true;
        p.wet = true;
        p.vel = Vec2::new(8.0, 4.0);
        // The pond box is open air around the shot (the liquid tiles are
        // non-solid), so TileCollision leaves the velocity unchanged and
        // the drag scales it ×0.5.
        assert_eq!(wet_velocity(&p, &w), Vec2::new(4.0, 2.0));
    }

    /// The three liquid factors ride the same integrate: honey ×0.25,
    /// shimmer ×0.375 (`:17646`/`:17632`). RNG-neutral (no draws).
    #[test]
    fn s1_p_i57_wet_honey_and_shimmer_scale() {
        let mut p = shot(3);
        p.tile_collide = true;
        p.vel = Vec2::new(8.0, 4.0);
        let honey = pond(LiquidKind::Honey);
        p.wet = true;
        p.honey_wet = true;
        assert_eq!(wet_velocity(&p, &honey), Vec2::new(2.0, 1.0), "honey ×0.25");
        let shimmer = pond(LiquidKind::Shimmer);
        p.honey_wet = false;
        p.shimmer_wet = true;
        assert_eq!(wet_velocity(&p, &shimmer), Vec2::new(3.0, 1.5), "shimmer ×0.375");
    }

    /// `:17490` gate — a FREE move (`tileCollide = false`) never drags: the
    /// `:17626` factor block is inside `if (tileCollide)`, so a non-colliding
    /// wet slot integrates the un-scaled capture (the Lead's RETIRE refine).
    #[test]
    fn s1_p_i57_the_free_move_never_drags() {
        let w = pond(LiquidKind::Water);
        let mut p = shot(3);
        p.tile_collide = false;
        p.wet = true;
        p.vel = Vec2::new(8.0, 4.0);
        assert_eq!(wet_velocity(&p, &w), Vec2::new(8.0, 4.0), "free move: full velocity");
    }

    /// `:20456-20459` skip-list gate — the golf balls (`IsAGolfBall`,
    /// `ProjectileID.cs:428`) and the aiStyle-4/38/84/148 kinds return from
    /// `UpdatePosition` WITHOUT integrating `position += wetVelocity`, so the
    /// displacement is zero (`HandleMovement`'s wet `TileCollision` /
    /// velocity write-back at `:17626-17713` still runs; the slope-pass delta
    /// is the only displacement). The dead `AI_015_HandleMovementCollision_Old`
    /// (`:44171`, no caller) is cited dead, not owed — no witness for it.
    #[test]
    fn s1_p_i57_the_skip_list_exempts_the_drag() {
        let w = pond(LiquidKind::Water);
        // 721 is a golf ball (IsAGolfBall); 540/933/1100 are named kinds.
        for kind in [721u16, 739, 752, 540, 933, 1100] {
            let mut p = shot(kind);
            p.tile_collide = true;
            p.wet = true;
            p.vel = Vec2::new(8.0, 4.0);
            assert!(update_position_skips(&p), "kind {kind} is skip-listed");
            assert_eq!(
                wet_velocity(&p, &w),
                Vec2::ZERO,
                "kind {kind}: UpdatePosition returns before integrating wetVelocity"
            );
        }
        // The Shuriken (kind 3, aiStyle 2, 22×22) is NOT skip-listed — it
        // integrates the drag.
        let mut a = defaulted(3);
        a.tile_collide = true;
        a.wet = true;
        a.vel = Vec2::new(8.0, 4.0);
        assert!(!update_position_skips(&a));
        assert_eq!(wet_velocity(&a, &w), Vec2::new(4.0, 2.0));
    }

    /// `:17604-17606` exemptions — the latch gate (440/449/606 `ai[1] == 1` /
    /// 466 `localAI[1] == 1` / 580/640 `localAI[1] > 0`) and the aiStyle-10
    /// falling-block arm (`:17606-17625`, its own `TileCollision` chain never
    /// writes `wetVelocity`) skip the drag. The 440/449/606 `ai[1] == 1`
    /// state is ALSO the `:20456` `UpdatePosition` skip, so its displacement
    /// is zero (`HandleMovement`'s latch gate closes the whole wet arm too,
    /// so `vel` is untouched); 466/580/640 latches are not skip-listed and
    /// integrate the `:16775` pre-AI capture (the un-scaled velocity). All of
    /// these kinds set `ignoreWater = true` in `SetDefaults`
    /// (`Projectile.cs:5151`/`:5255`/`:6581`/`:5436`/`:6341`/`:6940`), so the
    /// `wet = true` states below are forced (synthetic helper-level shapes;
    /// the machine never latches them wet).
    #[test]
    fn s1_p_i57_the_aistyle10_and_latch_exemptions() {
        let w = pond(LiquidKind::Water);
        // aiStyle 10 (kind 71, 10×10, `:1542-1551`): the falling-block arm
        // runs its own collision chain and never writes wetVelocity.
        let mut falling = defaulted(71);
        assert_eq!(style_of(71), 10, "71 is the aiStyle-10 SiltBall");
        falling.tile_collide = true;
        falling.wet = true;
        falling.vel = Vec2::new(8.0, 4.0);
        assert_eq!(wet_velocity(&falling, &w), Vec2::new(8.0, 4.0), "aiStyle 10 exempts");
        // 440/449/606 `ai[1] == 1` is the `:17604` latch (also `:20456`).
        for kind in [440u16, 449, 606] {
            let mut p = defaulted(kind);
            p.tile_collide = true;
            p.wet = true;
            p.vel = Vec2::new(8.0, 4.0);
            p.ai[1] = 1.0;
            assert!(update_position_skips(&p), "kind {kind}: latch is in the skip list");
            assert_eq!(
                wet_velocity(&p, &w),
                Vec2::ZERO,
                "kind {kind}: the ai[1] latch is also the :20456 skip — no wetVelocity integrate"
            );
            // Unlatched (ai[1] == 0) it drags normally.
            p.ai[1] = 0.0;
            assert_eq!(
                wet_velocity(&p, &w),
                Vec2::new(4.0, 2.0),
                "kind {kind}: unlatched drags"
            );
        }
        // 580/640 `localAI[1] > 0` latch.
        for kind in [580u16, 640] {
            let mut p = defaulted(kind);
            p.tile_collide = true;
            p.wet = true;
            p.vel = Vec2::new(8.0, 4.0);
            p.local_ai[1] = 1.0;
            assert_eq!(
                wet_velocity(&p, &w),
                Vec2::new(8.0, 4.0),
                "kind {kind}: localAI[1] > 0 exempts"
            );
            p.local_ai[1] = 0.0;
            assert_eq!(
                wet_velocity(&p, &w),
                Vec2::new(4.0, 2.0),
                "kind {kind}: localAI[1] == 0 drags"
            );
        }
        // 466 (CULTIST_LIGHTNING_ORB_ARC) with localAI[1] == 1 is latched;
        // `:5436` sets ignoreWater = true, so in vanilla it never gets wet
        // (wet_block leaves wet false) — the wet = true below is synthetic.
        let mut orb = defaulted(466);
        assert!(orb.ignore_water, "466 SetDefaults ignoreWater = true");
        wet_block(&mut orb, &w);
        assert!(!orb.wet, "466 never turns wet");
        let mut p = defaulted(466);
        p.tile_collide = true;
        p.wet = true;
        p.local_ai[1] = 1.0;
        p.vel = Vec2::new(8.0, 4.0);
        assert_eq!(wet_velocity(&p, &w), Vec2::new(8.0, 4.0), "the 466 latch exempts");
        // Unlatched (localAI[1] == 0) it drags normally.
        p.local_ai[1] = 0.0;
        assert_eq!(wet_velocity(&p, &w), Vec2::new(4.0, 2.0), "unlatched: the drag runs");
    }

    /// `:17633-17640`/`:17647-17654`/`:17661-17668` BLOCKED-axis restore — the
    /// core wet-arm mechanic the d3 boulder arm ports verbatim: a CHANGED axis
    /// keeps its FULL post-collision value, an UNCHANGED axis scales by the
    /// factor. A shot parked flush against a solid wall flying +x: the
    /// `TileCollision` resolves `velocity.X` to 0 (the flush distance), the
    /// y axis untouched. Hand-derived: pos=(470,1616) w=10 → right edge 480 =
    /// the wall face (tiles x=30..32 → rx=480); vel=(6,2) → post=(0,2);
    /// wet = post×0.5 = (0,1), then the changed x restores to 0 → (0,1).
    #[test]
    fn s1_p_i57_the_blocked_axis_restores_full() {
        let mut w = World::new("wall".into(), 200, 200);
        for x in 30..32 {
            for y in 99..104 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        // A STOCK-box kind: kind 1 (the Wooden Arrow, 10×10, aiStyle 1) is in
        // NO `GetCollisionParams` arm, so the probe box is the slot box; kind
        // 3 is the C# 6×6 arm (`Projectile.cs:19941-19945`) and probes a
        // shrunk, centred box (its own witness below).
        let mut p = shot(1);
        p.tile_collide = true;
        p.wet = true;
        p.pos = Vec2::new(470.0, 101.0 * 16.0); // right edge 480 = the wall face
        p.vel = Vec2::new(6.0, 2.0);
        let got = wet_velocity(&p, &w);
        assert_eq!(got.x, 0.0, "the blocked x keeps its full post-collision value (0)");
        assert_eq!(got.y, 1.0, "the unblocked y scales ×0.5 (2 → 1)");
        // The dry A/B: the C# dry `HandleMovement` still runs
        // `Collision.TileCollision` (`Projectile.cs:17865`), which blocks x
        // at the wall face → (0,2). The dry helper itself is a passthrough
        // of p.vel (no probe), so the caller's dry collision is mirrored here.
        let (cw, ch, ox, oy) = get_collision_params(&p);
        let dry_tc = crate::collision::tile_collision(
            &w,
            [p.pos.x + ox, p.pos.y + oy],
            [p.vel.x, p.vel.y],
            cw,
            ch,
            true,
            true,
        );
        assert_eq!(
            Vec2::new(dry_tc.vel[0], dry_tc.vel[1]),
            Vec2::new(0.0, 2.0),
            "dry TileCollision: x blocked at the wall face"
        );
        p.wet = false;
        assert_eq!(
            wet_velocity(&p, &w),
            Vec2::new(6.0, 2.0),
            "dry helper: pre-collision passthrough, no probe"
        );
    }

    /// `:19941-19945` + `:17602-17603` — the kind-3 6×6 arm: the Shuriken
    /// (kind 3, 22×22, aiStyle 2, `:843-851`) probes `Center - (6,6) * 0.5`
    /// = `pos + (8,8)`, not the slot box. At pos.x = 464 the probe box is
    /// (472..478, 1624..1630), 2 px left of the wall face (rx = 480): the
    /// 6×6 box resolves `velocity.X = 480 - 478 = 2` (the blocked-axis
    /// restore keeps it), while the unblocked y scales ×0.5 (2 → 1).
    #[test]
    fn s1_p_i57_kind_3_probes_the_6x6_collision_box() {
        let mut w = World::new("wall".into(), 200, 200);
        for x in 30..32 {
            for y in 99..104 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut p = defaulted(3);
        assert_eq!((p.w, p.h, style_of(3)), (22.0, 22.0, 2), "the Shuriken defaults");
        p.tile_collide = true;
        p.wet = true;
        p.pos = Vec2::new(464.0, 101.0 * 16.0);
        p.vel = Vec2::new(6.0, 2.0);
        let got = wet_velocity(&p, &w);
        assert_eq!(got.x, 2.0, "the 6×6 box's blocked x: 480 - (464 + 8 + 6)");
        assert_eq!(got.y, 1.0, "the unblocked y scales ×0.5 (2 → 1)");
    }

    fn style_of(kind: u16) -> u8 {
        crate::projectile::proj_data(kind).map_or(255, |d| d.ai_style)
    }

    /// `:17492-17600` — the `flag6` ladder's non-player arms: default true,
    /// the per-type/style overrides in C# order, the aiStyle-10 falling set,
    /// the 1020 WrapAngle split, the owner-bottom pet rule (the stamped
    /// `owner_bottom`, `None` fallback to `should_fall_through`), the
    /// 500/653/1018 `+4` rule and the `decidesManualFallThrough` override.
    #[test]
    fn s1_p_i57_handle_movement_flag6_matches_the_csharp_ladder() {
        let mut p = shot(3);
        assert!(handle_movement_flag6(&p, style_of(3)), "stock aiStyle 1 → true");
        p.kind = 378;
        assert!(!handle_movement_flag6(&p, style_of(378)), "378 → false");
        p.kind = 3;
        assert!(!handle_movement_flag6(&p, 53), "aiStyle 53 → false");
        assert!(handle_movement_flag6(&p, 62), "aiStyle 62 → true");
        assert!(handle_movement_flag6(&p, 66), "aiStyle 66 → true");
        assert!(handle_movement_flag6(&p, 197), "aiStyle 197 → true");
        for kind in [9u16, 1037, 1049, 12, 15, 13, 281, 253, 24, 663, 1105] {
            p.kind = kind;
            assert!(!handle_movement_flag6(&p, style_of(kind)), "kind {kind} → false");
        }
        for kind in [317u16, 373, 759] {
            p.kind = kind;
            p.should_fall_through = false;
            assert!(handle_movement_flag6(&p, style_of(kind)), "kind {kind} → true override");
        }
        // `:17558-17561` — aiStyle 10 + FallingBlockDoesNotFallThroughPlatforms.
        p.kind = 71;
        assert!(!handle_movement_flag6(&p, 10), "71 style 10 → false");
        p.kind = 3;
        assert!(handle_movement_flag6(&p, 10), "3 style 10 (not in the set) → true");
        // `:17566-17569` — aiStyle 99 && ai[0] == -2.
        p.ai[0] = -2.0;
        assert!(!handle_movement_flag6(&p, 99), "style 99 ai0 -2 → false");
        p.ai[0] = 0.0;
        assert!(handle_movement_flag6(&p, 99), "style 99 ai0 0 → true");
        // `:17590-17595` — type 1020's WrapAngle(rotation) split.
        p.kind = 1020;
        p.rot = 0.0;
        assert!(!handle_movement_flag6(&p, style_of(1020)), "rotation 0 → false");
        p.rot = 3.0;
        assert!(handle_movement_flag6(&p, style_of(1020)), "rotation 3.0 → true");
        p.rot = -3.0;
        assert!(handle_movement_flag6(&p, style_of(1020)), "rotation -3.0 → true");
        // `:17494-17501` — the pet arm reads `Main.player[owner]`'s live
        // Bottom (`owner_bottom`): flag6 = owner_bottom - 12 > Bottom.
        p.kind = 111;
        p.rot = 0.0;
        let bottom = p.pos.y + p.h;
        p.owner_bottom = Some(bottom + 12.0);
        assert!(!handle_movement_flag6(&p, style_of(111)), "pet 111 at the -12 boundary → false");
        p.owner_bottom = Some(bottom + 12.5);
        assert!(handle_movement_flag6(&p, style_of(111)), "pet 111 owner 12.5 below → true");
        // Unstamped (`owner_bottom` None): the `should_fall_through` carrier
        // fallback (the pet AIs' latch).
        p.owner_bottom = None;
        p.should_fall_through = false;
        assert!(!handle_movement_flag6(&p, style_of(111)), "pet 111 carrier false → false");
        p.should_fall_through = true;
        assert!(handle_movement_flag6(&p, style_of(111)), "pet 111 carrier true → true");
        // `:17502-17517` — the 500/653/1018 `+4` rule on the same bottom.
        p.kind = 1018;
        p.owner_bottom = Some(bottom + 4.0);
        assert!(!handle_movement_flag6(&p, style_of(1018)), "1018 at the +4 boundary → false");
        p.owner_bottom = Some(bottom + 4.5);
        assert!(handle_movement_flag6(&p, style_of(1018)), "1018 owner 4.5 below → true");
        p.owner_bottom = None;
        // `:17597-17600` — decidesManualFallThrough (393 One-Eyed Pirate).
        p.kind = 393;
        p.should_fall_through = false;
        assert!(!handle_movement_flag6(&p, style_of(393)), "393 manual false → false");
        p.should_fall_through = true;
        assert!(handle_movement_flag6(&p, style_of(393)), "393 manual true → true");
    }

    /// `:17494-17501` + `:17631` — a pet's `flag6` is the owner rule:
    /// `Main.player[owner]` Bottom - 12 > pet Bottom (the stamped
    /// `owner_bottom`). Over a wooden platform (tile 19, solid-top) a
    /// falling wet pet 111 (18×18, aiStyle 26, `:2023-2032`) whose owner
    /// bottom is at/below the boundary collides (probe y stops at the
    /// platform face: 1616 - 1610 = 6, the changed axis keeps its post
    /// value), while an owner bottom 12.5 px below passes through (post
    /// y 16 → wet y 8).
    #[test]
    fn s1_p_i57_the_pet_flag6_rides_should_fall_through() {
        let mut w = World::new("plat".into(), 200, 200);
        for x in 29..32 {
            let i = w.index(x, 101);
            w.tiles[i] = Tile { kind: 19, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = defaulted(111);
        assert_eq!((p.w, p.h), (18.0, 18.0), "the pet 111 stock box");
        p.tile_collide = true;
        p.wet = true;
        p.pos = Vec2::new(470.0, 1592.0); // probe bottom 1610, platform face 1616
        p.vel = Vec2::new(0.0, 16.0);
        let bottom = p.pos.y + p.h; // 1610
        // Owner bottom 1622 = bottom + 12: `1622 - 12 > 1610` is false →
        // flag6 false (the stale carrier true is ignored).
        p.should_fall_through = true;
        p.owner_bottom = Some(bottom + 12.0);
        assert_eq!(
            wet_velocity(&p, &w),
            Vec2::new(0.0, 6.0),
            "owner at the -12 boundary: flag6 false, the platform stops the pet"
        );
        // Owner bottom 1622.5: `1622.5 - 12 > 1610` is true → flag6 true
        // (the stale carrier false is ignored).
        p.should_fall_through = false;
        p.owner_bottom = Some(bottom + 12.5);
        assert_eq!(
            wet_velocity(&p, &w),
            Vec2::new(0.0, 8.0),
            "owner below the boundary: flag6 true, the platform is passed, y ×0.5"
        );
    }

    /// `:17493` + `:17631` — `ignoreDoors = Main.projPet[type]`: a pet's
    /// wet probe passes through a closed door (tile 10), a non-pet probe is
    /// blocked by it. The non-pet Shuriken (kind 3, 22×22, `:843-851`) uses
    /// its 6×6 probe (`pos + (8,8)`): left 472, right 478 → x 6→2.
    #[test]
    fn s1_p_i57_pet_probes_ignore_closed_doors() {
        let mut w = World::new("door".into(), 200, 200);
        for y in 99..103 {
            let i = w.index(30, y);
            w.tiles[i] = Tile { kind: 10, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = defaulted(3);
        p.tile_collide = true;
        p.wet = true;
        p.pos = Vec2::new(464.0, 101.0 * 16.0);
        p.vel = Vec2::new(6.0, 2.0);
        assert_eq!(
            wet_velocity(&p, &w),
            Vec2::new(2.0, 1.0),
            "non-pet: the 6×6 probe is blocked by the door (x 6→2, y 2→1)"
        );
        let mut pet = defaulted(111); // Main.projPet, 18×18 stock box
        pet.tile_collide = true;
        pet.wet = true;
        pet.pos = Vec2::new(464.0, 101.0 * 16.0);
        pet.vel = Vec2::new(6.0, 2.0);
        pet.owner_bottom = Some(pet.pos.y + pet.h + 12.0); // -12 boundary → flag6 false
        assert_eq!(
            wet_velocity(&pet, &w),
            Vec2::new(3.0, 1.0),
            "pet: the door is skipped, the drag ×0.5 runs"
        );
    }

    /// RNG-neutral A/B (same-seed) — the helper is PURE: it reads the slot +
    /// world and returns a vector, drawing nothing and writing nothing. Two
    /// calls on the same slot/world return the same vector and leave the slot
    /// unchanged (the drag is a physics deviation, not a stream one — the
    /// per-funnel witnesses' determinism argument).
    #[test]
    fn s1_p_i57_rng_neutral_pure_and_idempotent() {
        let w = pond(LiquidKind::Water);
        let mut p = shot(3);
        p.tile_collide = true;
        p.wet = true;
        p.vel = Vec2::new(8.0, 4.0);
        let before_pos = p.pos;
        let before_vel = p.vel;
        let a = wet_velocity(&p, &w);
        let b = wet_velocity(&p, &w);
        assert_eq!(a, b, "the same slot/world yields the same integrate vector");
        assert_eq!(p.pos, before_pos, "the helper writes no position");
        assert_eq!(p.vel, before_vel, "the helper writes no velocity (pure)");
    }

    /// F470 c2035 - `Projectile.cs:17631` (`velocity = Collision.TileCollision(
    /// vector, velocity, colWidth, colHeight, flag6, flag6, 1, ignoreDoors)`):
    /// the C#-faithful twin writes the POST-collision velocity back into the
    /// slot while still returning the `wetVelocity` displacement. A shot
    /// parked flush against a solid wall flying (6, 2): the wall kills X
    /// (post = (0, 2)), the drag halves the UNCHANGED y (disp = (0, 1) —
    /// the changed x keeps its full post value 0, `:17647-17654`). The pure
    /// `wet_velocity` keeps returning the same displacement and leaves `vel`.
    #[test]
    fn f470_c2035_wet_velocity_mut_writes_the_post_tilecollision_velocity() {
        let mut w = World::new("wall".into(), 200, 200);
        for x in 30..32 {
            for y in 99..104 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut p = shot(1);
        p.tile_collide = true;
        p.wet = true;
        p.pos = Vec2::new(470.0, 101.0 * 16.0); // right edge 480 = the wall face
        p.vel = Vec2::new(6.0, 2.0);
        // The pure wrapper is unchanged: displacement only, no slot write.
        assert_eq!(wet_velocity(&p, &w), Vec2::new(0.0, 1.0));
        assert_eq!(p.vel, Vec2::new(6.0, 2.0), "the pure wrapper leaves vel");
        // The C#-faithful twin writes the TileCollision result into p.vel.
        let disp = wet_velocity_mut(&mut p, &w);
        assert_eq!(disp, Vec2::new(0.0, 1.0), "the wetVelocity displacement");
        assert_eq!(
            p.vel,
            Vec2::new(0.0, 2.0),
            ":17631 velocity = TileCollision(...) -> blocked x 0, y untouched 2"
        );
    }

    /// F470 c2035 - the write-back is scoped to the wet tileCollide arm: dry
    /// slots (`wet_factor` None), free moves (`tileCollide = false`, the
    /// `:17476` gate) and latch/aiStyle-10 exempt slots leave `p.vel` alone;
    /// skip-listed kinds (`:20456`) skip only the `UpdatePosition` integrate
    /// (no wetVelocity displacement) while the wet `HandleMovement` arm still
    /// runs TileCollision and writes the post-collision velocity back; in
    /// open water TileCollision leaves the velocity unchanged (post == before),
    /// so the slot keeps (8, 4) while the displacement still halves to (4, 2).
    #[test]
    fn f470_c2035_wet_velocity_mut_honours_the_gates() {
        let w = pond(LiquidKind::Water);
        // Dry: no probe, no write — the full velocity passes through.
        let mut dry = shot(3);
        dry.tile_collide = true;
        dry.vel = Vec2::new(8.0, 4.0);
        assert_eq!(wet_velocity_mut(&mut dry, &w), Vec2::new(8.0, 4.0));
        assert_eq!(dry.vel, Vec2::new(8.0, 4.0), "dry: vel untouched");
        // Free move (tileCollide = false): the :17476 gate closes the pass.
        let mut free = shot(3);
        free.tile_collide = false;
        free.wet = true;
        free.vel = Vec2::new(8.0, 4.0);
        assert_eq!(wet_velocity_mut(&mut free, &w), Vec2::new(8.0, 4.0));
        assert_eq!(free.vel, Vec2::new(8.0, 4.0), "free move: vel untouched");
        // Skip-listed kind (721 golf ball): the `:20456` skip only returns
        // from `UpdatePosition` BEFORE `position += wetVelocity`; the
        // `HandleMovement` wet arm (`:17626-17713`) still runs TileCollision
        // and writes the post-collision velocity back (`:17631`/`:17659`).
        // Open water: no slope tile, so no position delta at all, and the
        // post-collision velocity (8, 4) is written to the slot.
        let mut skip = shot(721);
        skip.tile_collide = true;
        skip.wet = true;
        skip.vel = Vec2::new(8.0, 4.0);
        assert!(update_position_skips(&skip));
        assert_eq!(
            wet_velocity_mut(&mut skip, &w),
            Vec2::ZERO,
            "skip-listed: UpdatePosition integrates no wetVelocity"
        );
        assert_eq!(skip.vel, Vec2::new(8.0, 4.0), "post-collision vel written back");
        // Flush against a solid wall the same skipped kind's wet pass still
        // clips the slot velocity to the TileCollision result (x 6 -> 0, y 2).
        let mut ww = World::new("wall".into(), 200, 200);
        for x in 30..32 {
            for y in 99..104 {
                let i = ww.index(x, y);
                ww.tiles[i] = Tile { kind: 1, ..Default::default() };
                ww.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut skipw = shot(721);
        skipw.tile_collide = true;
        skipw.wet = true;
        skipw.pos = Vec2::new(470.0, 101.0 * 16.0);
        skipw.vel = Vec2::new(6.0, 2.0);
        assert_eq!(
            wet_velocity_mut(&mut skipw, &ww),
            Vec2::ZERO,
            "skip-listed: still no wetVelocity integrate"
        );
        assert_eq!(
            skipw.vel,
            Vec2::new(0.0, 2.0),
            "skip-listed: :17659 TileCollision velocity write-back"
        );
        // Wet open water: TileCollision leaves (8, 4) unchanged; the drag is
        // the wetVelocity displacement only.
        let mut wet = shot(3);
        wet.tile_collide = true;
        wet.wet = true;
        wet.vel = Vec2::new(8.0, 4.0);
        assert_eq!(wet_velocity_mut(&mut wet, &w), Vec2::new(4.0, 2.0));
        assert_eq!(
            wet.vel,
            Vec2::new(8.0, 4.0),
            "post TileCollision == pre velocity in open water"
        );
    }

    /// C0918 — `Projectile.cs:20451-20467`: `UpdatePosition`'s skip list
    /// returns before the wet/dry integrate, so `free_move_velocity` yields
    /// ZERO for a skip-listed slot even in the `tileCollide = false` arm;
    /// non-skipped slots keep the capture (wet) / velocity (dry) behavior.
    #[test]
    fn a5_c0918_free_move_velocity_honours_update_position_skips() {
        // Wet, not skip-listed: the pre-AI capture integrates.
        let mut p = shot(3);
        p.wet = true;
        p.vel = Vec2::new(1.0, 2.0);
        p.wet_capture = Some(Vec2::new(5.0, 6.0));
        assert!(!update_position_skips(&p));
        assert_eq!(free_move_velocity(&p), Vec2::new(5.0, 6.0));
        // Dry, not skip-listed: velocity integrates.
        p.wet = false;
        assert_eq!(free_move_velocity(&p), Vec2::new(1.0, 2.0));
        // Skip-listed (721 golf ball): no integrate, wet or dry, even with a
        // capture.
        let mut skip = shot(721);
        skip.wet = true;
        skip.vel = Vec2::new(8.0, 4.0);
        skip.wet_capture = Some(Vec2::new(8.0, 4.0));
        assert!(update_position_skips(&skip));
        assert_eq!(free_move_velocity(&skip), Vec2::ZERO, "wet skip: ZERO");
        skip.wet = false;
        assert_eq!(free_move_velocity(&skip), Vec2::ZERO, "dry skip: ZERO");
    }
}
