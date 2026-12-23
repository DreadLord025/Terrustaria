//! S1-P-i14 — the bullet launch arms of `Player.ItemCheck_Shoot`
//! (`Player.cs:47550-50078`), the `useAmmo == AmmoID.Bullet` (97) half. The ammo
//! pick, the stat fuse and the not-consume rolls live in [`crate::ammo`] and the
//! shooter wire (`world_sim/editing.rs`); THIS module owns the per-gun launch
//! geometry and spawn arms that run AFTER `PickAmmo` resolved `projToShoot` and
//! the wire fused the damage/speed/knockback.
//!
//! Scope: the gun LAUNCH only. The bullet flight (aiStyle 1/2/78) is the
//! projectile-AI task's; the ammo consumption (`HasAmmo`/consumable-drain/
//! Nanite-single-scale) is i15's; the special-bullet rows/AI are i18's; the
//! rocket/dart launchers are i16's. The two bullet `gunProj` items — the Vortex
//! Beater 3475 (→ 615) here, the Celebration Mk2 3930 (→ 714, `useAmmo` Rocket)
//! stays with the rocket task — fire their FIXED projectile (`Player.cs:49588-
//! 49597`); the wire passes `g.projectile`.
//!
//! ## The shared geometry INHERITED from i13 (`Player.cs:47692-47805`)
//!
//! `ItemCheck_Shoot` runs the SAME launch frame for EVERY shooter before the
//! per-item arms: the `RotatedRelativePoint(MountedCenter)` spawn anchor
//! (`:47693`), the `Dot(UnitX.RotatedBy(fullRotation), normalize(MouseWorld -
//! pointPosition))` facing flip → `ChangeDir(±1)` (`:47700-47722`), and the aim
//! `num4/num5 = MouseWorld - pointPosition` normalized to `speed` with the
//! zero/NaN fallback (`:47775-47805`). S1-P-i13 fixed these shared defects for
//! the bow half; this module REUSES them verbatim through
//! [`crate::bow_launch::launch_frame`] — it does not re-fix them.
//!
//! ## RNG order
//!
//! No crit rolls at THROW time (M1 re-sync, S1-P-i11): the C# rolls the
//! projectile crit PER HIT in `Damage_PVE_Inner` (`Projectile.cs:12840-12875`)
//! on the `UpdateProjectiles` stream — the generic `ItemCheck_Shoot` tail
//! (`Player.cs:50047`) carries no crit roll. Within each arm the `Main.rand`
//! draws are consumed in the C#'s exact order. Every draw rides the
//! `UpdatePlayers` stream (`Player.ItemCheck` under the `Main.cs:18034` swap).
//! The Revolver 2269's per-tick `Next(3)` charge/decay draw
//! (`Player.cs:43082-43108`) is a SEPARATE fixed-step draw in
//! `world_sim/player.rs` — it precedes the throw on the same stream and its
//! bonus is STAMPED onto the bullet at spawn (`ApplyStatsFromSource`,
//! `Projectile.cs:11063-11067`: `bonusCritChance += revolverCritChanceBonus`),
//! read by the per-hit roll (`:12847-12858`).
//!
//! ## useSound per gun
//!
//! The per-gun `UseSound` plays at the USE START (`Player.ItemCheck_StartActualUse`,
//! `Player.cs:52405-52422`), NOT per shot — the wire's `start_swing_extras` →
//! `crate::item::initial_use_sound` already plays the registry's per-gun
//! `use_sound` row (verified: 95→Item184, 96→Item183, 98/533/800/1265/1870→Item11,
//! 164/219/1255/1929/2269/2270→Item41, 434→Item31, 534/964/3788/4703→Item36,
//! 679→Item38, 1254/1553→Item40, 2797→Item95, 5117→Item61, 3475/3930→null). The
//! launch arms therefore play NO sound (the pre-i14 generic `Item_1` cue was
//! wrong for guns and is removed from the bullet path).
//!
//! ## Documented folds
//!
//! * `gravDir = 1` (no gravity flip) — same fold the bow module carries.
//! * `sItem.scale` is the prefixed instance scale (`Item.Prefix`,
//!   `Item.cs:577`); the Xenopopper muzzle reads it (`:48114`).
//! * `Vector2.ToRotation()` = `(float)Math.Atan2((double)Y, (double)X)`
//!   (`Utils.cs:1721-1724`); the Xenopopper bubble carries it as `ai[0]`
//!   (`:48119`).

use glam::Vec2;
use tr_core::UnifiedRandom;

use crate::app::App;
use crate::bow_launch::{launch_frame, rotated_by, safe_normalize, Frame};
use crate::projectile::{can_hit, proj_frames};

/// `AmmoID.Bullet` (`ID/AmmoID.cs:122`) — the category the gun launch keys on.
pub(crate) const AMMO_BULLET: i32 = 97;

/// Whether the shooter's ammo category takes the gun launch path.
/// `AmmoID.Sets.IsBullet` (`AmmoID.cs:107`) = {Bullet 97, CandyCorn 1783}.
pub(crate) fn is_bullet_shooter(use_ammo: i32) -> bool {
    use_ammo == AMMO_BULLET || crate::ammo::is_bullet_ammo(use_ammo)
}

/// One spawned bullet — the `Projectile.NewProjectile` arguments the launch arm
/// passes. `damage`/`knock_back` default to the shot's fused values; the Onyx
/// Blaster's black bolt overrides damage (×2, `Player.cs:49435`).
struct Shot {
    kind: u16,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ai0: f32,
    ai1: f32,
    /// `localAI[0]`/`localAI[1]` — the Xenopopper bubble's deferred payload
    /// (`Player.cs:48131-48132`: the resolved bullet id + the fused speed).
    local_ai0: Option<f32>,
    local_ai1: Option<f32>,
    /// A per-shot damage override (the Onyx black bolt's ×2).
    damage: Option<i32>,
}

impl Shot {
    fn new(kind: u16, frame: &Frame, vx: f32, vy: f32) -> Self {
        Shot {
            kind,
            x: frame.spawn.x,
            y: frame.spawn.y,
            vx,
            vy,
            ai0: 0.0,
            ai1: 0.0,
            local_ai0: None,
            local_ai1: None,
            damage: None,
        }
    }
}

/// `Player.cs:47847-47873` — the `useStyle == 5` `itemRotation` block of
/// `ItemCheck_Shoot`: `itemRotation = atan2(num5 * direction, num4 * direction)
/// - fullRotation` (`:47869`). `frame.vel` carries the final normalized
/// `num4/num5` (post-jitter, pre-spread); the 3029/4381/3779 branches are
/// bow/staff kinds, not guns. Mirrors `bow_launch::fire` (F320 c0490
/// followup — the gun half had not written it).
fn item_rotation_for_shot(frame: &Frame, full_rotation: f32) -> f32 {
    // `Player.cs:47869` evaluates `Math.Atan2` in double and casts once to
    // f32 (`(float)Math.Atan2(num5 * (float)direction, num4 * (float)direction) - fullRotation`).
    let dir: f32 = if frame.direction < 0 { -1.0 } else { 1.0 };
    ((frame.vel.y * dir) as f64).atan2((frame.vel.x * dir) as f64) as f32 - full_rotation
}

/// The gun launch entry — `Player.ItemCheck_Shoot`'s bullet half. The wire calls
/// it for `useAmmo == 97` shooters AFTER the stat fuse; no crit roll at throw
/// time (S1-P-i11 per-hit, `Projectile.cs:12840-12875`). It builds the shared
/// launch frame (inherited from i13, flipping the facing), dispatches the
/// per-gun arm in the C#'s code order and spawns the bullets.
///
/// `remaining_anim_ticks` is the integer `itemAnimation` the Clockwork's spread
/// window reads (`Player.cs:48995-49008`). `scale` is the prefixed `sItem.scale`
/// the Xenopopper muzzle reads (`:48114`). `armor_pen` + `bonus_crit` are the
/// `ApplyStatsFromSource` spawn stamps (`Projectile.cs:11062-11067`) — the
/// prefix's armorPenetration and the Revolver's charge bonus.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fire(
    app: &mut App,
    kind: u16,
    proj: u16,
    speed: f32,
    damage: i32,
    knock_back: f32,
    armor_pen: i32,
    bonus_crit: i32,
    world_pos: Vec2,
    remaining_anim_ticks: i32,
    scale: f32,
) {
    // The pre-geometry `projToShoot` conversions (`Player.cs:47602-47613`): the
    // Sniper 1254 / Venus Magnum 1255 / Uzi 1265 turn the plain bullet 14 into
    // the HighVelocityBullet 242. These run BEFORE the launch geometry (and
    // AFTER `PickAmmo`'s roll chain, which the wire already ran with the
    // pre-conversion proj), so applying them here is the C#'s order.
    let proj = if matches!(kind, 1254 | 1255 | 1265) && proj == 14 {
        242
    } else {
        proj
    };
    // The post-pick `projToShoot` override (`Player.cs:47672-47675`): the
    // Pew-matic Horn 5117 fires its own shot 968 regardless of the ammo.
    let proj = if kind == 5117 { 968 } else { proj };

    // The shared launch frame (i13's geometry, reused verbatim): the rotated
    // anchor, the facing flip and the aim normalized to `speed`. The Chain Gun
    // 1929 / Gatligator 2270 carry the C#'s pre-normalization aim jitter
    // (`:47799-47803`: `num4/num5 += Next(-50, 51) * 0.03f / num6`, applied
    // after the `num6` fallback and before `num4 *= num6`) — two draws in the
    // frame's stream slot, ahead of the per-gun spread arms' draws.
    let mut chain_gat_jitter = |n4: f32, n5: f32, n6: f32, rng: &mut UnifiedRandom| {
        (
            n4 + rng.next_range(-50, 51) as f32 * 0.03 / n6,
            n5 + rng.next_range(-50, 51) as f32 * 0.03 / n6,
        )
    };
    let jitter: Option<&mut dyn FnMut(f32, f32, f32, &mut UnifiedRandom) -> (f32, f32)> =
        if matches!(kind, 1929 | 2270) {
            Some(&mut chain_gat_jitter)
        } else {
            None
        };
    let Some((mut frame, _misc_counter)) = launch_frame(app, world_pos, speed, jitter) else {
        return;
    };
    // `:47727-47730` — the Pew-matic Horn 5117 spawns from the entity's upper
    // third (`pointPosition.Y = position.Y + (float)(height / 3)`), AFTER the
    // facing flip and BEFORE the aim delta (`:47775-47776`) — so the aim also
    // re-derives from the shifted anchor. The V5 gate found the arm missing;
    // draw-free geometry, the aim keeps |speed|. (The 3094/3378/3543 thrown
    // siblings at `:47723-47726` are i28/i16's lanes.)
    if kind == 5117 {
        let p = app.player.as_ref().expect("launch_frame returned Some");
        // `base.height` is the LIVE box (`SetMount` grows it: 42 → 52 on the
        // cart, `Mount.cs:6337-6350`), and the C# `base.height / 3` divides
        // the int box — 52 gives 17, not the 42-px constant's 14.
        frame.spawn.y = p.y + (p.height as i32 / 3) as f32;
        let mut num4 = world_pos.x - frame.spawn.x;
        let mut num5 = world_pos.y - frame.spawn.y;
        let mut num6 = (num4 * num4 + num5 * num5).sqrt();
        if (num4.is_nan() && num5.is_nan()) || (num4 == 0.0 && num5 == 0.0) {
            num4 = frame.direction as f32;
            num5 = 0.0;
            num6 = speed;
        } else {
            num6 = speed / num6;
        }
        num4 *= num6;
        num5 *= num6;
        frame.vel = Vec2::new(num4, num5);
    }

    // `Player.cs:47847-47873` — the `useStyle == 5` `itemRotation` block runs
    // before the per-gun launch arms. Write the C# result onto `Player` and
    // the frame inputs the held-item draw reads, exactly like the bow launch
    // (`bow_launch::fire`, F320 c0490 followup). The rotation uses `frame.vel`
    // — the C# `num4/num5` after the 1929/2270 jitter (`:47799-47803`) and
    // `num4 *= num6; num5 *= num6` (`:47804-47805`), before the per-arm
    // spreads. `world_sim/editing.rs:9281-9294` (F543 c2677) now reads this
    // post-jitter `p.item_rotation` back into `swing_aim` via
    // `swing_aim_for_item_rotation`; the old non-jittered recompute was removed.
    if crate::item::use_style(kind) == 5 {
        let full_rotation = app.player.as_ref().map_or(0.0, |p| p.full_rotation);
        let rotation = item_rotation_for_shot(&frame, full_rotation);
        if let Some(p) = app.player.as_mut() {
            p.item_rotation = rotation;
            p.frame_inputs.item_rotation = rotation;
            p.frame_inputs.aim_relative = rotation * frame.direction as f32;
        }
    }

    // The per-gun dispatch, in the C#'s code order. Each arm `return`s in the
    // source; the port folds them into one match. The generic single-shot tail
    // (`:50047`) is the fallback for the guns without a special arm.
    let shots: Vec<Shot> = {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let world = &app.world;
        match kind {
            // `:48002-48008` — the Minishark 98 / Megashark 533.
            98 | 533 => vec![spread_shot(&frame, proj, rng, -40, 41, 0.01)],
            // `:48009-48022` — the Snowball Cannon 1319 (useAmmo Snowball 949)
            // and the Nail Gun 3107 (useAmmo NailFriendly 3108): ±40×0.02. Both
            // are non-bullet ammo, so `editing.rs` routes them here by kind.
            1319 | 3107 => vec![spread_shot(&frame, proj, rng, -40, 41, 0.02)],
            // `:48136-48147` — the Gatligator 2270.
            2270 => vec![gatligator(&frame, proj, rng)],
            // `:48148-48156` — the Pew-matic Horn 5117.
            5117 => vec![pew_matic_horn(&frame, proj, rng)],
            // `:48334-48340` — the Chain Gun 1929.
            1929 => vec![spread_shot(&frame, proj, rng, -40, 41, 0.03)],
            // `:48341-48347` — the S.D.M.G. 1553.
            1553 => vec![spread_shot(&frame, proj, rng, -40, 41, 0.005)],
            // `:48357-48365` — the Uzi 1265.
            1265 => vec![spread_shot(&frame, proj, rng, -30, 31, 0.03)],
            // `:48495-48507` — the Shotgun 534.
            534 => shotgun(&frame, proj, rng),
            // `:48508-48525` — the Quad-Barrel Shotgun 4703.
            4703 => quad_barrel(&frame, proj, rng),
            // `:48702-48714` — the Boomstick 964.
            964 => boomstick(&frame, proj, rng),
            // `:48923-48934` — the Tactical Shotgun 679.
            679 => tactical_shotgun(&frame, proj, rng),
            // `:48991-49011` — the Clockwork Assault Rifle 434.
            434 => vec![clockwork(&frame, proj, rng, remaining_anim_ticks)],
            // `:48112-48135` — the Xenopopper 2797.
            2797 => xenopopper(world, &frame, proj, speed, scale, rng),
            // `:49426-49437` — the Onyx Blaster 3788.
            3788 => onyx_blaster(&frame, proj, speed, damage, rng),
            // `:49588-49591` — the Vortex Beater 3475 (gunProj, fixed 615).
            3475 => {
                let mut s = Shot::new(615, &frame, frame.vel.x, frame.vel.y);
                s.ai0 = (5 * rng.next_range(0, 20)) as f32;
                vec![s]
            }
            // The generic single-shot tail (`:50047`): the plain guns — the
            // Flintlock 95, Musket 96, Handgun 164, Phoenix Blaster 219, The
            // Undertaker 800, Red Ryder 1870, Revolver 2269 — and the Sniper
            // 1254 / Venus Magnum 1255 (their `projToShoot == 14 → 242`
            // conversion, `:47602-47609`, is applied above). `ai11/ai12/ai13` are
            // 0 for the bullet kinds (the `:49986-50046` arms key on non-bullet
            // proj ids).
            _ => vec![Shot::new(proj, &frame, frame.vel.x, frame.vel.y)],
        }
    };

    // Spawn the bullets. The owner is the local player (`NewProjectile`'s
    // `Owner: i`). No crit stamp (S1-P-i11): the crit rolls per-hit in
    // `damage_pve`; the Revolver's charge bonus + the prefix's armor
    // penetration are the `ApplyStatsFromSource` stamps
    // (`Projectile.cs:11062-11067`).
    let owner = app.local_id as u8;
    for shot in shots {
        let dmg = shot.damage.unwrap_or(damage);
        // `Projectile.NewProjectile` (`Projectile.cs:10943-10944`): the
        // `X`/`Y` arguments are the spawn CENTRE (`position = X - w/2,
        // Y - h/2`); the pool's seam takes the top-left, so convert here
        // exactly like the C#. Every `Shot` above carries the C# centre.
        let data = crate::projectile::proj_data(shot.kind);
        let (half_w, half_h) = data.map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
        // `Projectile.NewProjectile`'s aiStyle-1 spawn clamp
        // (`Projectile.cs:10962-10969`): an arrow/bullet whose shot speed sits
        // at/beyond ±16 decays BOTH axes ×0.97 until it is under the gate (the
        // 16-px Sniper shot spawns at 15.52). The shared spawn seam does not
        // carry the ladder, so apply it per spawned shot here (the ballista
        // precedent, `projectile.rs:38741-38746`). Only aiStyle 1 clamps, so
        // the Xenopopper bubble 444 (78), the gunProj 615 (75) and the Pew-matic
        // shot 968 (2) pass through unchanged, exactly like the C# gate.
        let (mut vx, mut vy) = (shot.vx, shot.vy);
        if data.is_some_and(|d| d.ai_style == 1) {
            while vx >= 16.0 || vx <= -16.0 || vy >= 16.0 || vy < -16.0 {
                vx *= 0.97;
                vy *= 0.97;
            }
        }
        let slot = app.projectiles.spawn_with_data_owned(
            shot.kind,
            owner,
            shot.x - half_w,
            shot.y - half_h,
            vx,
            vy,
            dmg,
            knock_back,
            shot.ai0,
            shot.ai1,
        );
        if let Some(slot) = slot {
            app.projectiles.set_armor_penetration(slot, armor_pen);
            app.projectiles.set_bonus_crit_chance(slot, bonus_crit);
            if let Some(v) = shot.local_ai0 {
                app.projectiles.set_local_ai0(slot, v);
            }
            if let Some(v) = shot.local_ai1 {
                app.projectiles.set_local_ai1(slot, v);
            }
        }
    }
    // NO launch sound: the per-gun UseSound plays at the use start
    // (`Player.cs:52405-52422`, the wire's `start_swing_extras`).
}

/// `num4/num5 + Main.rand.Next(lo, hi) * factor` on each axis — the per-axis
/// spread the single-shot guns read (`Player.cs:48004`, `:48336`, `:48343`,
/// `:48361`). TWO draws, X first.
fn spread_shot(
    frame: &Frame,
    proj: u16,
    rng: &mut UnifiedRandom,
    lo: i32,
    hi: i32,
    factor: f32,
) -> Shot {
    let vx = frame.vel.x + rng.next_range(lo, hi) as f32 * factor;
    let vy = frame.vel.y + rng.next_range(lo, hi) as f32 * factor;
    Shot::new(proj, frame, vx, vy)
}

/// `Player.cs:48136-48147` — the Gatligator 2270: the ±40×0.05 spread, then a
/// 1/3 `Next(3)` roll scales BOTH axes by `1 + Next(-30, 31) * 0.02` (two more
/// draws, only when the roll hits).
fn gatligator(frame: &Frame, proj: u16, rng: &mut UnifiedRandom) -> Shot {
    let mut vx = frame.vel.x + rng.next_range(-40, 41) as f32 * 0.05;
    let mut vy = frame.vel.y + rng.next_range(-40, 41) as f32 * 0.05;
    if rng.next_max(3) == 0 {
        vx *= 1.0 + rng.next_range(-30, 31) as f32 * 0.02;
        vy *= 1.0 + rng.next_range(-30, 31) as f32 * 0.02;
    }
    Shot::new(proj, frame, vx, vy)
}

/// `Player.cs:48148-48156` — the Pew-matic Horn 5117: the ±15×0.075 spread and
/// `ai[1] = Next(Main.projFrames[sItem.shoot])` — the 24-frame sheet's random
/// start frame (`Main.cs:8992`, `proj_frames(968)`).
fn pew_matic_horn(frame: &Frame, proj: u16, rng: &mut UnifiedRandom) -> Shot {
    let vx = frame.vel.x + rng.next_range(-15, 16) as f32 * 0.075;
    let vy = frame.vel.y + rng.next_range(-15, 16) as f32 * 0.075;
    let mut s = Shot::new(proj, frame, vx, vy);
    s.ai1 = rng.next_max(proj_frames(968) as i32) as f32;
    s
}

/// `Player.cs:48495-48507` — the Shotgun 534: `Next(4, 6)` shots (4 or 5), each
/// with the ±40×0.05 spread. The count roll precedes the per-shot spreads.
fn shotgun(frame: &Frame, proj: u16, rng: &mut UnifiedRandom) -> Vec<Shot> {
    let count = rng.next_range(4, 6);
    (0..count)
        .map(|_| spread_shot(frame, proj, rng, -40, 41, 0.05))
        .collect()
}

/// `Player.cs:48508-48525` — the Quad-Barrel Shotgun 4703: one straight shot,
/// then 7 shots whose velocity is the aim perturbed by a perpendicular jitter —
/// `(v + SafeNormalize(v).RotatedBy(π/2 * NextFloat()) * NextFloatDirection() *
/// 5).SafeNormalize() * |v|`, then the ±40×0.05 spread. Each of the 7 spends
/// NextFloat (the rotation), NextFloatDirection (the jitter sign/magnitude) and
/// the two spread draws.
fn quad_barrel(frame: &Frame, proj: u16, rng: &mut UnifiedRandom) -> Vec<Shot> {
    let mut shots = vec![Shot::new(proj, frame, frame.vel.x, frame.vel.y)];
    // `float num68 = (float)Math.PI / 2f` (`:48510`) — the f32 value; the
    // rotation angle is `num68 * Main.rand.NextFloat()` (f32 × f32, `:48516`).
    let num68 = std::f32::consts::FRAC_PI_2;
    let speed = ((frame.vel.x * frame.vel.x + frame.vel.y * frame.vel.y) as f64).sqrt() as f32;
    for _ in 0..7 {
        let v = frame.vel;
        // `:48516` — `(rot * NextFloatDirection()) * 5f`, left-associative.
        let perturbed = v
            + rotated_by(
                safe_normalize(v, Vec2::ZERO),
                (num68 * rng.next_float()) as f64,
            ) * rng.next_float_direction()
                * 5.0;
        let dir = safe_normalize(perturbed, Vec2::ZERO) * speed;
        let vx = dir.x + rng.next_range(-40, 41) as f32 * 0.05;
        let vy = dir.y + rng.next_range(-40, 41) as f32 * 0.05;
        shots.push(Shot::new(proj, frame, vx, vy));
    }
    shots
}

/// `Player.cs:48702-48714` — the Boomstick 964: `Next(3, 5)` shots (3 or 4),
/// each with the ±35×0.04 spread.
fn boomstick(frame: &Frame, proj: u16, rng: &mut UnifiedRandom) -> Vec<Shot> {
    let count = rng.next_range(3, 5);
    (0..count)
        .map(|_| spread_shot(frame, proj, rng, -35, 36, 0.04))
        .collect()
}

/// `Player.cs:48923-48934` — the Tactical Shotgun 679: SIX shots, each with the
/// ±40×0.05 spread (no count roll).
fn tactical_shotgun(frame: &Frame, proj: u16, rng: &mut UnifiedRandom) -> Vec<Shot> {
    (0..6)
        .map(|_| spread_shot(frame, proj, rng, -40, 41, 0.05))
        .collect()
}

/// `Player.cs:48991-49011` — the Clockwork Assault Rifle 434: the spread depends
/// on the remaining animation. `itemAnimation < 5` → ±40×0.01 then ×1.1;
/// `itemAnimation < 10` → ±20×0.01 then ×1.05; else the plain aim. The burst's
/// three shots (anim 11/7/3, the `useTime 4 < useAnimation 12` volley) thus
/// tighten as the swing progresses.
fn clockwork(frame: &Frame, proj: u16, rng: &mut UnifiedRandom, anim: i32) -> Shot {
    let mut vx = frame.vel.x;
    let mut vy = frame.vel.y;
    if anim < 5 {
        vx += rng.next_range(-40, 41) as f32 * 0.01;
        vy += rng.next_range(-40, 41) as f32 * 0.01;
        vx *= 1.1;
        vy *= 1.1;
    } else if anim < 10 {
        vx += rng.next_range(-20, 21) as f32 * 0.01;
        vy += rng.next_range(-20, 21) as f32 * 0.01;
        vx *= 1.05;
        vy *= 1.05;
    }
    Shot::new(proj, frame, vx, vy)
}

/// `Player.cs:48112-48135` — the Xenopopper 2797: the muzzle advances
/// `(Normalize(aim) * 40f) * sItem.scale` (`:48114`, left-associative) when
/// the line is clear, then fires `Next(4, 5)` (+1 on a 1/4 `Next(4)` roll)
/// bubbles (type 444). Each bubble's velocity is the aim
/// `RotatedBy(2π/3 * (NextDouble() - 0.5)) * (NextDouble() * 0.2 + 0.05)`;
/// `ai[0] = new Vector2(num4, num5).ToRotation()` =
/// `(float)Math.Atan2((double)num5, (double)num4)` (`:48119`,
/// `Utils.cs:1721-1724`), `localAI[0] = projToShoot` (the resolved bullet),
/// `localAI[1] = speed` (the fused speed the bubble's AI_078 releases it at).
fn xenopopper(
    world: &tr_core::World,
    frame: &Frame,
    proj: u16,
    speed: f32,
    scale: f32,
    rng: &mut UnifiedRandom,
) -> Vec<Shot> {
    let aim = frame.vel;
    // `Vector2.Normalize(...) * 40f * sItem.scale` (`:48114`) — left-associative
    // `(u * 40f) * scale`, NOT `u * (40f * scale)` (c0646).
    let muzzle = safe_normalize(aim, Vec2::ZERO) * 40.0 * scale;
    let mut spawn = frame.spawn;
    if can_hit(
        world,
        spawn.x,
        spawn.y,
        0.0,
        0.0,
        spawn.x + muzzle.x,
        spawn.y + muzzle.y,
        0.0,
        0.0,
    ) {
        spawn += muzzle;
    }
    // `new Vector2(num4, num5).ToRotation()` (`:48119`) is
    // `(float)Math.Atan2((double)Y, (double)X)` (`Utils.cs:1721-1724`) — the
    // double `Math.Atan2` rounded once to f32, not an f32 atan2 (c0647).
    let ai = (aim.y as f64).atan2(aim.x as f64) as f32;
    // `float num23 = (float)Math.PI * 2f / 3f` (`:48120`) — the f32 value, then
    // the double-angle rotation (`RotatedBy(num23 * (float)NextDouble() - num23
    // / 2f)`, `:48129`).
    let num23 = std::f32::consts::PI * 2.0 / 3.0;
    let mut count = rng.next_range(4, 5);
    if rng.next_max(4) == 0 {
        count += 1;
    }
    let mut shots = Vec::new();
    for _ in 0..count {
        let factor = rng.next_double() as f32 * 0.2 + 0.05;
        // `RotatedBy(num23 * (float)Main.rand.NextDouble() - num23 / 2f)`
        // (`:48129`): the angle product + subtraction are f32 (the NextDouble
        // is CAST to float first), promoted to double only inside RotatedBy
        // (the V5 fidelity fix — the f64 product drifted sub-ulp).
        let angle = (num23 * rng.next_double() as f32 - num23 / 2.0) as f64;
        let v = rotated_by(aim, angle) * factor;
        shots.push(Shot {
            kind: 444,
            x: spawn.x,
            y: spawn.y,
            vx: v.x,
            vy: v.y,
            ai0: ai,
            ai1: 0.0,
            local_ai0: Some(proj as f32),
            local_ai1: Some(speed),
            damage: None,
        });
    }
    shots
}

/// `Player.cs:49426-49437` — the Onyx Blaster 3788: two pairs of bullets, each
/// pair a +π/4 and a −π/4 rotated jitter — `v + SafeNormalize(v).RotatedBy(±π/4
/// * (NextFloat() * 0.5 + 0.5)) * NextFloatDirection() * 2` — then ONE black bolt
/// (type 661) at `SafeNormalize(v, UnitX * direction) * speed * 1.3` with DOUBLE
/// damage. Each bullet spends NextFloat (the rotation) + NextFloatDirection (the
/// jitter); the bolt spends none.
fn onyx_blaster(
    frame: &Frame,
    proj: u16,
    speed: f32,
    damage: i32,
    rng: &mut UnifiedRandom,
) -> Vec<Shot> {
    let v = frame.vel;
    // `float num172 = (float)Math.PI / 4f` (`:49429`) — the f32 value; the angle
    // is `num172 * (NextFloat() * 0.5f + 0.5f)` (f32, `:49432`).
    let num172 = std::f32::consts::FRAC_PI_4;
    let mut shots = Vec::new();
    for _ in 0..2 {
        let plus = v
            + rotated_by(
                safe_normalize(v, Vec2::ZERO),
                (num172 * (rng.next_float() * 0.5 + 0.5)) as f64,
            ) * (rng.next_float_direction() * 2.0);
        shots.push(Shot::new(proj, frame, plus.x, plus.y));
        let minus = v
            + rotated_by(
                safe_normalize(v, Vec2::ZERO),
                (-num172 * (rng.next_float() * 0.5 + 0.5)) as f64,
            ) * (rng.next_float_direction() * 2.0);
        shots.push(Shot::new(proj, frame, minus.x, minus.y));
    }
    let bolt_dir = safe_normalize(v, Vec2::X * frame.direction as f32) * (speed * 1.3);
    let mut bolt = Shot::new(661, frame, bolt_dir.x, bolt_dir.y);
    bolt.damage = Some(damage * 2);
    shots.push(bolt);
    shots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::TILE_PX;

    /// A launch rig: a 64×800 world with ground at row 300, the player parked
    /// at tile (33, 260) in clear air, the `UpdatePlayers` stream pinned to
    /// `seed`. The cursor world point is passed to [`fire`] directly. Mirrors
    /// the bow module's rig (S1-P-i13) so the shared geometry is exercised
    /// identically.
    fn rig(seed: i32) -> App {
        let mut w = tr_core::World::new("gun".into(), 64, 800);
        for x in 0..64 {
            let i = w.index(x, 300);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut p = Player::spawn(&app.world);
        p.x = 33.0 * TILE_PX;
        p.y = 260.0 * TILE_PX;
        p.facing = 1;
        app.player = Some(p);
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        app
    }

    /// The cursor 80 px right of the player centre — the aim direction +x.
    fn cursor_right(app: &App) -> Vec2 {
        let p = app.player.as_ref().unwrap();
        let (cx, cy) = p.center();
        Vec2::new(cx + 80.0, cy)
    }

    fn live(app: &App) -> Vec<&crate::projectile::Projectile> {
        app.projectiles.slots().iter().filter(|p| p.active).collect()
    }

    /// The stream state after `n` draws from `seed` — the draw-count contract.
    fn draws_after(seed: i32, n: usize) -> UnifiedRandom {
        let mut rng = UnifiedRandom::new(seed);
        for _ in 0..n {
            rng.next();
        }
        rng
    }

    fn stream_of(app: &mut App) -> UnifiedRandom {
        app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone()
    }

    // ---- the shared geometry (inherited from i13) -------------------------

    #[test]
    fn s1_p_i14_the_plain_gun_fires_from_the_rotated_anchor_with_the_facing_flip() {
        // The Musket 96 has no special arm — the generic single tail
        // (`Player.cs:50047`) at the shared `RotatedRelativePoint(MountedCenter)`
        // anchor (`:47693`), the aim normalized to `speed` (`:47775-47805`).
        // For the rig's stationary unmounted player the rotated anchor ==
        // `center()`; the facing flips toward the cursor.
        let mut app = rig(0x5EED);
        // Cursor LEFT: the aim dot is negative → ChangeDir(-1) (`:47714-47721`).
        let (cx, cy) = app.player.as_ref().unwrap().center();
        let cursor = Vec2::new(cx - 80.0, cy);
        app.player.as_mut().unwrap().facing = 1;
        fire(&mut app, 96, 14, 13.0, 38, 5.25, 0, 0, cursor, 31, 1.0);
        let shots = live(&app);
        assert_eq!(shots.len(), 1, "one musket ball");
        assert_eq!(shots[0].kind, 14);
        assert_eq!(app.player.as_ref().unwrap().facing, -1, "the facing flip");
        // The pool stores `NewProjectile`'s top-left (`Projectile.cs:
        // 10943-10944`: centre - half box), so recover the centre before
        // comparing with the rotated anchor.
        let data = crate::projectile::proj_data(14).expect("the musket ball row");
        let spawn_centre = Vec2::new(
            shots[0].pos.x + data.w * 0.5,
            shots[0].pos.y + data.h * 0.5,
        );
        assert!(
            (spawn_centre.x - cx).abs() < 1e-3 && (spawn_centre.y - cy).abs() < 1e-3,
            "the rotated anchor, not centre+10 ({spawn_centre:?} vs ({cx},{cy}))",
        );
        assert!(shots[0].vel.x < 0.0, "the aim flies left");
        assert!(
            (shots[0].vel.length() - 13.0).abs() < 1e-3,
            "the aim normalized to the fused speed"
        );
        // The generic tail spends NO launch draw (the crit is per-hit, i11).
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 0));
    }

    #[test]
    fn s1_p_i14_the_gun_launch_plays_no_sound() {
        // The per-gun UseSound plays at the USE START (`Player.cs:52405-52422`,
        // the wire's `start_swing_extras`), NOT per shot — the launch arms are
        // silent (the pre-i14 generic `Item_1` cue was wrong for guns).
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        let before = app.audio.played_count();
        fire(&mut app, 98, 14, 11.0, 13, 0.0, 0, 0, cursor, 7, 1.0);
        assert_eq!(app.audio.played_count(), before, "no launch cue");
    }

    // ---- the single-shot spreads ------------------------------------------

    #[test]
    fn s1_p_i14_the_minishark_spread_spends_two_draws() {
        // `Player.cs:48002-48008`: ±40×0.01 on each axis, X first.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        let mut probe = UnifiedRandom::new(0x5EED);
        let vx = 11.0 + probe.next_range(-40, 41) as f32 * 0.01;
        let vy = 0.0 + probe.next_range(-40, 41) as f32 * 0.01;
        fire(&mut app, 98, 14, 11.0, 13, 0.0, 0, 0, cursor, 7, 1.0);
        let shots = live(&app);
        assert_eq!(shots.len(), 1);
        assert!((shots[0].vel.x - vx).abs() < 1e-5);
        assert!((shots[0].vel.y - vy).abs() < 1e-5);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 2));
    }

    #[test]
    fn s1_p_i14_the_snowball_cannon_and_nail_gun_arms_spread_two_draws() {
        // `Player.cs:48009-48022`: the Snowball Cannon 1319 and the Nail Gun
        // 3107 add `Next(-40, 41) * 0.02f` on each velocity axis, X first —
        // TWO draws; `editing.rs` routes both (non-bullet ammo) here by kind.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        let mut probe = UnifiedRandom::new(0x5EED);
        let vx = 11.0 + probe.next_range(-40, 41) as f32 * 0.02;
        let vy = probe.next_range(-40, 41) as f32 * 0.02;
        fire(&mut app, 1319, 166, 11.0, 25, 4.0, 0, 0, cursor, 19, 1.0);
        let shots = live(&app);
        assert_eq!(shots.len(), 1, "one snowball");
        assert_eq!(shots[0].kind, 166);
        assert!((shots[0].vel.x - vx).abs() < 1e-5, "x = aim + 0.02×draw");
        assert!((shots[0].vel.y - vy).abs() < 1e-5, "y = 0.02×draw");
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 2), "two draws, X then Y");
    }

    #[test]
    fn s1_p_i14_the_sdmgs_spread_is_tighter_than_the_chain_guns() {
        // SDMG 1553 ±40×0.005 (`:48343`) vs Chain Gun 1929 ±40×0.03 (`:48336`):
        // the SDMG's per-axis spread FACTOR is 6× smaller. The C# draws the
        // SAME `Next(-40,41)` integers for both, so the fidelity witness pins
        // each gun's velocity to its own factor applied to the probe's draws —
        // a single-seed magnitude compare is NOT a valid ordering (the Chain
        // Gun's two pre-normalization aim-jitter draws `:47799-47803` shift its
        // spread draws AND its aim, so the realized |Δ| can land either way;
        // the V5 gate replaced the coder's seed-specific magnitude claim).
        // Draw counts: SDMG 2 (spread only); Chain Gun 4 (2 aim-jitter + 2 spread).
        let check = |kind: u16, factor: f32, jitter: bool, draws: usize| {
            let mut app = rig(0x5EED);
            let (spawn, cursor) = {
                let p = app.player.as_ref().unwrap();
                let (mx, my) = p.mounted_center();
                let spawn = p.rotated_relative_point(Vec2::new(mx, my), 0);
                (spawn, Vec2::new(spawn.x + 80.0, spawn.y))
            };
            let speed = 12.0f32;
            let dx = cursor.x - spawn.x;
            let dy = cursor.y - spawn.y;
            let num6 = speed / ((dx * dx + dy * dy) as f64).sqrt() as f32;
            let mut probe = UnifiedRandom::new(0x5EED);
            let (mut base_x, mut base_y) = (dx * num6, dy * num6);
            // Consume the aim-jitter draws in the probe, re-deriving the
            // Chain Gun's pre-spread aim: `(raw + Next(-50,51)*0.03/num6) * num6`.
            if jitter {
                let jx = probe.next_range(-50, 51) as f32 * 0.03 / num6;
                let jy = probe.next_range(-50, 51) as f32 * 0.03 / num6;
                base_x = (dx + jx) * num6;
                base_y = (dy + jy) * num6;
            }
            let sx = probe.next_range(-40, 41) as f32 * factor;
            let sy = probe.next_range(-40, 41) as f32 * factor;
            fire(&mut app, kind, 14, speed, 30, 2.0, 0, 0, cursor, 4, 1.0);
            let v = live(&app)[0].vel;
            assert_eq!(stream_of(&mut app), draws_after(0x5EED, draws));
            assert!(
                (v.x - (base_x + sx)).abs() < 1e-4,
                "x = aim + {factor}×draw (jitter={jitter}): {} vs {}",
                v.x,
                base_x + sx
            );
            assert!(
                (v.y - (base_y + sy)).abs() < 1e-4,
                "y = aim.y + {factor}×draw (jitter={jitter}): {} vs {}",
                v.y,
                base_y + sy
            );
        };
        check(1553, 0.005, false, 2);
        check(1929, 0.03, true, 4);
    }

    #[test]
    fn s1_p_i14_the_gatligator_speed_roll_is_conditional() {
        // `Player.cs:48136-48147` + `:47799-47803`: the 2 pre-normalization aim
        // jitter draws, then the ±40×0.05 spread (2 draws), then Next(3); only
        // on a hit do the two ×(1+Next(-30,31)*0.02) draws follow. The draw
        // count is 5 (miss) or 7 (hit) — seed-determined.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        let mut probe = UnifiedRandom::new(0x5EED);
        let _jx = probe.next_range(-50, 51);
        let _jy = probe.next_range(-50, 51);
        let _vx = probe.next_range(-40, 41);
        let _vy = probe.next_range(-40, 41);
        let hit = probe.next_max(3) == 0;
        let n = if hit { 7 } else { 5 };
        fire(&mut app, 2270, 14, 8.0, 21, 1.5, 0, 0, cursor, 6, 1.0);
        assert_eq!(live(&app).len(), 1);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, n));
    }

    #[test]
    fn s1_p_i14_the_chain_gun_aim_jitter_perturbs_before_normalization() {
        // `Player.cs:47797-47805`: `num6 = speed / |raw|` is computed BEFORE the
        // jitter, so `num4 += Next(-50,51) * 0.03f / num6; num4 *= num6` gives
        // `velocity = raw * (speed / |raw|) + 0.03f * Next(-50,51)` per axis —
        // the magnitude |speed| is NOT preserved in general (c5605): with seed
        // 0x5EED (speed 12, cursor +80 px, jitter draws -32,-32) the pre-spread
        // aim is (11.04, -0.96), |aim| ~ 11.0817, not 12. The 4 draws are the
        // 2 aim-jitter then 2 spread draws (the SDMG 1553 has no jitter, 2
        // draws, and flies at the pure cursor aim).
        let mut app = rig(0x5EED);
        let (spawn, cursor) = {
            let p = app.player.as_ref().unwrap();
            let (mx, my) = p.mounted_center();
            let spawn = p.rotated_relative_point(Vec2::new(mx, my), 0);
            (spawn, Vec2::new(spawn.x + 80.0, spawn.y))
        };
        let speed = 12.0f32;
        let dx = cursor.x - spawn.x;
        let dy = cursor.y - spawn.y;
        let num6 = speed / ((dx * dx + dy * dy) as f64).sqrt() as f32;
        let mut probe = UnifiedRandom::new(0x5EED);
        let jx = probe.next_range(-50, 51) as f32 * 0.03 / num6;
        let jy = probe.next_range(-50, 51) as f32 * 0.03 / num6;
        let aim_x = (dx + jx) * num6;
        let aim_y = (dy + jy) * num6;
        let sx = probe.next_range(-40, 41) as f32 * 0.03;
        let sy = probe.next_range(-40, 41) as f32 * 0.03;
        // The jitter shifts both axes before the spread (not a unit rotation).
        assert!(
            (aim_x - 11.04).abs() < 1e-4 && (aim_y + 0.96).abs() < 1e-4,
            "0x5EED jittered aim = (11.04, -0.96): ({aim_x}, {aim_y})"
        );
        assert!(
            ((aim_x * aim_x + aim_y * aim_y).sqrt() - speed).abs() > 0.5,
            "the pre-normalization jitter does not preserve |speed| (|aim| ~ 11.08)"
        );
        fire(&mut app, 1929, 14, speed, 30, 2.0, 0, 0, cursor, 4, 1.0);
        let shots = live(&app);
        assert_eq!(shots.len(), 1, "one Chain Gun bullet");
        assert!(
            (shots[0].vel.x - (aim_x + sx)).abs() < 1e-4,
            "Chain Gun x = jittered aim + 0.03×draw: {} vs {}",
            shots[0].vel.x,
            aim_x + sx
        );
        assert!(
            (shots[0].vel.y - (aim_y + sy)).abs() < 1e-4,
            "Chain Gun y = jittered aim + 0.03×draw: {} vs {}",
            shots[0].vel.y,
            aim_y + sy
        );
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 4));
    }

    // ---- the multi-shot fans ----------------------------------------------

    #[test]
    fn s1_p_i14_the_shotgun_fires_four_or_five_spread_shots() {
        // `Player.cs:48495-48507`: count Next(4,6), then 2 draws per shot.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        let mut probe = UnifiedRandom::new(0x5EED);
        let count = probe.next_range(4, 6);
        fire(&mut app, 534, 14, 7.0, 15, 4.0, 0, 0, cursor, 44, 1.0);
        assert_eq!(live(&app).len(), count as usize);
        assert_eq!(
            stream_of(&mut app),
            draws_after(0x5EED, (1 + 2 * count) as usize)
        );
    }

    #[test]
    fn s1_p_i14_the_boomstick_fires_three_or_four() {
        // `Player.cs:48702-48714`: count Next(3,5), ±35×0.04 per shot.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        let mut probe = UnifiedRandom::new(0x5EED);
        let count = probe.next_range(3, 5);
        fire(&mut app, 964, 14, 5.35, 12, 5.0, 0, 0, cursor, 39, 1.0);
        assert_eq!(live(&app).len(), count as usize);
        assert_eq!(
            stream_of(&mut app),
            draws_after(0x5EED, (1 + 2 * count) as usize)
        );
    }

    #[test]
    fn s1_p_i14_the_tactical_shotgun_fires_six_no_count_roll() {
        // `Player.cs:48923-48934`: SIX shots, ±40×0.05, no count draw.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        fire(&mut app, 679, 14, 6.0, 34, 6.0, 0, 0, cursor, 33, 1.0);
        assert_eq!(live(&app).len(), 6);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 12));
    }

    #[test]
    fn s1_p_i14_the_quad_barrel_fires_one_plus_seven() {
        // `Player.cs:48508-48525`: one straight shot, then 7 perturbed shots.
        // Each of the 7 spends NextFloat + NextFloatDirection + 2 spread draws
        // = 4; the straight shot spends none. Total 28.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        fire(&mut app, 4703, 14, 7.0, 14, 6.5, 0, 0, cursor, 54, 1.0);
        assert_eq!(live(&app).len(), 8);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 28));
    }

    // ---- the Clockwork's animation-window spread --------------------------

    #[test]
    fn s1_p_i14_the_clockwork_spread_tightens_with_the_animation() {
        // `Player.cs:48991-49011`: anim<5 → ±40×0.01 then ×1.1 (2 draws);
        // anim<10 → ±20×0.01 then ×1.05 (2 draws); else the plain aim (0 draws).
        // The burst's three shots (anim 11/7/3) thus go plain → ×1.05 → ×1.1.
        let run = |anim: i32| {
            let mut app = rig(0x5EED);
            let (spawn, cursor) = {
                let p = app.player.as_ref().unwrap();
                let (mx, my) = p.mounted_center();
                let spawn = p.rotated_relative_point(Vec2::new(mx, my), 0);
                (spawn, Vec2::new(spawn.x + 80.0, spawn.y))
            };
            let speed = 7.75f32;
            let dx = cursor.x - spawn.x;
            let dy = cursor.y - spawn.y;
            let num6 = speed / ((dx * dx + dy * dy) as f64).sqrt() as f32;
            let mut probe = UnifiedRandom::new(0x5EED);
            let (mut ex, mut ey) = (dx * num6, dy * num6);
            if anim < 5 {
                ex += probe.next_range(-40, 41) as f32 * 0.01;
                ey += probe.next_range(-40, 41) as f32 * 0.01;
                ex *= 1.1;
                ey *= 1.1;
            } else if anim < 10 {
                ex += probe.next_range(-20, 21) as f32 * 0.01;
                ey += probe.next_range(-20, 21) as f32 * 0.01;
                ex *= 1.05;
                ey *= 1.05;
            }
            fire(&mut app, 434, 14, speed, 30, 4.0, 0, 0, cursor, anim, 1.0);
            let s = live(&app)[0];
            (s.vel, stream_of(&mut app), Vec2::new(ex, ey))
        };
        let (v11, s11, e11) = run(11);
        let (v7, s7, e7) = run(7);
        let (v3, s3, e3) = run(3);
        assert_eq!(s11, draws_after(0x5EED, 0), "anim 11: plain aim, no draw");
        assert_eq!(s7, draws_after(0x5EED, 2), "anim 7: the <10 window");
        assert_eq!(s3, draws_after(0x5EED, 2), "anim 3: the <5 window");
        assert!(
            (v11.x - e11.x).abs() < 1e-4 && (v11.y - e11.y).abs() < 1e-4,
            "anim 11 = plain aim: {v11:?} vs {e11:?}"
        );
        // The <10 window scales by 1.05, the <5 by 1.1 (exact probe vectors
        // pin BOTH multipliers and the ±20/±40 × 0.01 impulses).
        assert!(
            (v7.x - e7.x).abs() < 1e-4 && (v7.y - e7.y).abs() < 1e-4,
            "anim 7 = (aim + 0.01×Next(-20,21)) × 1.05: {v7:?} vs {e7:?}"
        );
        assert!(
            (v3.x - e3.x).abs() < 1e-4 && (v3.y - e3.y).abs() < 1e-4,
            "anim 3 = (aim + 0.01×Next(-40,41)) × 1.1: {v3:?} vs {e3:?}"
        );
    }

    // ---- the Xenopopper bubbles -------------------------------------------

    #[test]
    fn s1_p_i14_the_xenopopper_fires_bubbles_with_the_deferred_payload() {
        // `Player.cs:48112-48135`: count Next(4,5) + Next(4)==0 bonus; each
        // bubble is type 444 with ai[0]=aim.ToRotation(), localAI[0]=proj,
        // localAI[1]=speed. Each bubble spends 2 NextDouble (factor + angle).
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        let mut probe = UnifiedRandom::new(0x5EED);
        let mut count = probe.next_range(4, 5);
        if probe.next_max(4) == 0 {
            count += 1;
        }
        fire(&mut app, 2797, 14, 12.0, 45, 3.0, 0, 0, cursor, 20, 1.0);
        let shots = live(&app);
        assert_eq!(shots.len(), count as usize);
        for s in &shots {
            assert_eq!(s.kind, 444, "the bubble, not the bullet");
            assert_eq!(s.local_ai[0], 14.0, "localAI[0] = projToShoot");
            assert_eq!(s.local_ai[1], 12.0, "localAI[1] = the fused speed");
            assert!((s.ai[0] - 0.0).abs() < 1e-4, "ai[0] = the +x aim rotation");
        }
        assert_eq!(
            stream_of(&mut app),
            draws_after(0x5EED, (2 + 2 * count) as usize)
        );
    }

    #[test]
    fn s1_p_i14_the_xenopopper_muzzle_and_ai0_follow_the_1462_float_math() {
        // `Player.cs:48114` — `Vector2.Normalize(new Vector2(num4, num5)) * 40f
        // * sItem.scale` is left-associative `(u * 40f) * scale` (c0646), and
        // `:48119` — `new Vector2(num4, num5).ToRotation()` is
        // `(float)Math.Atan2((double)Y, (double)X)` (`Utils.cs:1721-1724`), not
        // an f32 atan2 (c0647).
        let mut app = rig(0x5EED);
        let (spawn, cursor) = {
            let p = app.player.as_ref().unwrap();
            let (mx, my) = p.mounted_center();
            let spawn = p.rotated_relative_point(Vec2::new(mx, my), 0);
            // A diagonal aim + scale where `(u * 40f) * scale` differs from
            // `u * (40f * scale)` in the low bit of X.
            (spawn, Vec2::new(spawn.x + 20.0, spawn.y + 3.0))
        };
        let speed = 12.0f32;
        let scale = 1.15f32;
        let dx = cursor.x - spawn.x;
        let dy = cursor.y - spawn.y;
        let k = speed / (dx * dx + dy * dy).sqrt();
        let aim = Vec2::new(dx * k, dy * k);
        let muzzle = safe_normalize(aim, Vec2::ZERO) * 40.0 * scale;
        let expected_ai = (aim.y as f64).atan2(aim.x as f64) as f32;
        fire(&mut app, 2797, 14, speed, 45, 3.0, 0, 0, cursor, 20, scale);
        let shots = live(&app);
        let bubble = shots.iter().find(|s| s.kind == 444).expect("a bubble");
        let data = crate::projectile::proj_data(444).expect("the 444 row");
        // `NewProjectile` stores centre - half box (`Projectile.cs:10943-10944`).
        let expected_x = (spawn.x + muzzle.x) - data.w * 0.5;
        let expected_y = (spawn.y + muzzle.y) - data.h * 0.5;
        assert_eq!(
            bubble.pos.x.to_bits(),
            expected_x.to_bits(),
            "muzzle X = (u * 40f) * scale"
        );
        assert_eq!(
            bubble.pos.y.to_bits(),
            expected_y.to_bits(),
            "muzzle Y = (u * 40f) * scale"
        );
        assert_eq!(
            bubble.ai[0].to_bits(),
            expected_ai.to_bits(),
            "ai[0] = (float)Math.Atan2((double)Y, (double)X)"
        );
    }

    // ---- the useStyle-5 itemRotation (`Player.cs:47847-47873`) -------------

    #[test]
    fn s1_p_i14_the_gun_usestyle5_item_rotation_uses_the_post_jitter_aim() {
        // `Player.cs:47847-47873`: `useStyle == 5` writes `itemRotation =
        // atan2(num5 * direction, num4 * direction) - fullRotation` (`:47869`)
        // from the final `num4/num5` — for the Chain Gun 1929 that includes
        // its pre-normalization aim jitter (`:47799-47803`). The gun half had
        // not written it (F320 c0490 followup; F543 c2677 gun-sync mirror).
        let mut app = rig(0x5EED);
        let (spawn, cursor) = {
            let p = app.player.as_ref().unwrap();
            let (mx, my) = p.mounted_center();
            let spawn = p.rotated_relative_point(Vec2::new(mx, my), 0);
            (spawn, Vec2::new(spawn.x + 80.0, spawn.y))
        };
        let speed = 12.0f32;
        let dx = cursor.x - spawn.x;
        let dy = cursor.y - spawn.y;
        let k = speed / (dx * dx + dy * dy).sqrt();
        // The 2 jitter draws (`:47801-47802`):
        // `num += Next(-50, 51) * 0.03f / num6`, then `num *= num6`.
        let mut probe = UnifiedRandom::new(0x5EED);
        let jx = probe.next_range(-50, 51) as f32 * 0.03 / k;
        let jy = probe.next_range(-50, 51) as f32 * 0.03 / k;
        let aim = Vec2::new((dx + jx) * k, (dy + jy) * k);
        let full_rotation = app.player.as_ref().unwrap().full_rotation;
        // Independent C# expected (`Player.cs:47869`):
        // `(float)Math.Atan2(num5 * (float)direction, num4 * (float)direction)
        // - fullRotation` — double atan2 rounded once to f32, not the helper
        // under test (c5607/c5608).
        let dir = 1.0f32;
        let expected =
            ((aim.y * dir) as f64).atan2((aim.x * dir) as f64) as f32 - full_rotation;
        assert_eq!(crate::item::use_style(1929), 5, "the Chain Gun is useStyle 5");
        fire(&mut app, 1929, 14, speed, 30, 2.0, 0, 0, cursor, 4, 1.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.facing, 1);
        assert_eq!(
            p.item_rotation.to_bits(),
            expected.to_bits(),
            "itemRotation = atan2(aim.y * dir, aim.x * dir) - fullRotation"
        );
        assert_ne!(p.item_rotation, 0.0, "the jitter tilts the +x aim");
        assert_eq!(
            p.frame_inputs.item_rotation.to_bits(),
            p.item_rotation.to_bits()
        );
        assert_eq!(
            p.frame_inputs.aim_relative.to_bits(),
            (p.item_rotation * p.facing as f32).to_bits()
        );
    }

    // ---- the Onyx Blaster --------------------------------------------------

    #[test]
    fn s1_p_i14_the_onyx_blaster_fires_four_bullets_and_a_double_damage_bolt() {
        // `Player.cs:49426-49437`: 2 pairs × (plus + minus) = 4 bullets, each
        // spending NextFloat + NextFloatDirection (2 draws), then ONE black
        // bolt 661 at speed×1.3 with damage×2 (no draw). Total 8 draws.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        fire(&mut app, 3788, 14, 7.0, 24, 6.0, 0, 0, cursor, 47, 1.0);
        let shots = live(&app);
        assert_eq!(shots.len(), 5, "4 bullets + 1 bolt");
        let bullets: Vec<_> = shots.iter().filter(|s| s.kind == 14).collect();
        let bolts: Vec<_> = shots.iter().filter(|s| s.kind == 661).collect();
        assert_eq!(bullets.len(), 4);
        assert_eq!(bolts.len(), 1);
        assert_eq!(bolts[0].damage, 48, "the bolt's ×2 damage");
        assert!(
            (bolts[0].vel.length() - 7.0 * 1.3).abs() < 1e-3,
            "the bolt's ×1.3 speed"
        );
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 8));
    }

    // ---- the Vortex Beater (gunProj) ---------------------------------------

    #[test]
    fn s1_p_i14_the_vortex_beater_fires_the_fixed_615_with_the_ai0_roll() {
        // `Player.cs:49588-49591`: the fixed 615 at the aim — `:49590` passes
        // the literal 615, ignoring `projToShoot` — ai[0] = 5 * Next(0, 20),
        // ONE draw. Pass a non-615 proj to prove the hardcoded 615 override
        // (c0648; passing 615 would not test the override).
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        let mut probe = UnifiedRandom::new(0x5EED);
        let ai0 = (5 * probe.next_range(0, 20)) as f32;
        fire(&mut app, 3475, 14, 20.0, 50, 2.0, 0, 0, cursor, 19, 1.0);
        let shots = live(&app);
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].kind, 615, "the fixed gun projectile");
        assert_eq!(shots[0].ai[0], ai0);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 1));
    }

    // ---- the Pew-matic Horn ------------------------------------------------

    #[test]
    fn s1_p_i14_the_pew_matic_horn_rolls_the_frame_and_overrides_to_968() {
        // `Player.cs:48148-48156` + `:47672-47675`: the ±15×0.075 spread (2
        // draws) + ai[1] = Next(projFrames[968] = 24) (1 draw); the post-pick
        // override fires 968 regardless of the resolved ammo proj.
        let mut app = rig(0x5EED);
        let (spawn, cursor) = {
            let p = app.player.as_ref().unwrap();
            let (mx, my) = p.mounted_center();
            let spawn = p.rotated_relative_point(Vec2::new(mx, my), 0);
            (spawn, Vec2::new(spawn.x + 80.0, spawn.y))
        };
        let speed = 14.0f32;
        // The horn overrides `pointPosition.Y = position.Y + height/3` (`:47729`),
        // so the aim re-derives from that shifted anchor.
        let py = app.player.as_ref().unwrap().y;
        let anchor_y = py + (app.player.as_ref().unwrap().height as i32 / 3) as f32;
        let dx = cursor.x - spawn.x;
        let dy = cursor.y - anchor_y;
        let num6 = speed / ((dx * dx + dy * dy) as f64).sqrt() as f32;
        let mut probe = UnifiedRandom::new(0x5EED);
        let sx = probe.next_range(-15, 16) as f32 * 0.075;
        let sy = probe.next_range(-15, 16) as f32 * 0.075;
        let frame = probe.next_max(24);
        // Pass a non-968 proj to prove the override.
        fire(&mut app, 5117, 14, speed, 30, 3.0, 0, 0, cursor, 14, 1.0);
        let shots = live(&app);
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].kind, 968, "the post-pick override");
        assert_eq!(shots[0].ai[1], frame as f32);
        // `:47727-47730` — the horn spawns from the entity's upper third
        // (position.Y + height/3 = +14), NOT the mounted centre (the V5
        // fidelity fix); the aim re-derives from the shifted anchor.
        // `NewProjectile` stores centre - half box (`Projectile.cs:10943-10944`).
        let half_h = crate::projectile::proj_data(968).expect("the horn row").h * 0.5;
        assert!(
            (shots[0].pos.y + half_h - anchor_y).abs() < 1e-3,
            "the upper-third anchor (`:47729`)"
        );
        // Exact C# velocity: the re-derived aim plus `Next(-15,16) * 0.075f`
        // per axis (`:48150-48151`); with seed 0x5EED this is (13.1967, 0.4703),
        // |vel| ~ 13.205 — not the ±2.0 tolerance the old witness allowed.
        let ex = dx * num6 + sx;
        let ey = dy * num6 + sy;
        assert!(
            (shots[0].vel.x - ex).abs() < 1e-4,
            "vel.x = aim.x + 0.075×draw: {} vs {ex}",
            shots[0].vel.x
        );
        assert!(
            (shots[0].vel.y - ey).abs() < 1e-4,
            "vel.y = aim.y + 0.075×draw: {} vs {ey}",
            shots[0].vel.y
        );
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 3));
    }

    // ---- the high-velocity conversion --------------------------------------

    #[test]
    fn s1_p_i14_the_sniper_venus_uzi_convert_the_bullet_to_242() {
        // `Player.cs:47602-47613`: projToShoot == 14 → 242 for 1254/1255/1265.
        for kind in [1254u16, 1255, 1265] {
            let mut app = rig(0x5EED);
            let cursor = cursor_right(&app);
            fire(&mut app, kind, 14, 16.0, 50, 5.0, 0, 0, cursor, 35, 1.0);
            let shots = live(&app);
            assert_eq!(shots.len(), 1, "{kind}: one shot");
            assert_eq!(shots[0].kind, 242, "{kind}: the HighVelocityBullet");
        }
        // A non-converting gun keeps the plain bullet.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        fire(&mut app, 96, 14, 9.0, 31, 5.25, 0, 0, cursor, 31, 1.0);
        assert_eq!(live(&app)[0].kind, 14, "the Musket keeps 14");
    }

    // ---- seed determinism --------------------------------------------------

    #[test]
    fn s1_p_i14_the_gun_launch_is_seed_deterministic() {
        let run = || {
            let mut app = rig(0xB0A);
            let cursor = cursor_right(&app);
            fire(&mut app, 3788, 14, 7.0, 24, 6.0, 0, 0, cursor, 47, 1.0);
            live(&app)
                .iter()
                .map(|s| (s.kind, s.pos, s.vel, s.damage))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run(), "the Onyx roll chain is seed-stable");
    }

    // ---- the Xenopopper bubble's flight + death release (V5 gate) ----------

    /// Drive one pool update with a mouse-world aim (the `YoyoInputs.aim`
    /// snapshot the 444's death release reads).
    fn step_pool(pool: &mut crate::projectile::ProjectilePool, app: &mut App, aim: (f32, f32)) {
        let mut npcs = std::mem::take(&mut app.npcs);
        let inputs = crate::projectile::YoyoInputs {
            aim: Some(aim),
            ..Default::default()
        };
        let rng = app.rngs.stream(crate::app::RngKey::UpdateProjectiles);
        pool.update(
            &mut app.world,
            &mut npcs,
            None,
            None,
            None,
            inputs,
            crate::projectile::FlailInputs::default(),
            rng,
            app.local_id as u8,
            false,
        );
        app.npcs = npcs;
    }

    #[test]
    fn s1_p_i14_the_xenopopper_bubble_steers_fades_and_clamps_its_life() {
        // `Projectile.cs:31234-31263` (AI_078): alpha −30/tick, the ±π-wrapped
        // 5% rotation blend toward ai[0], the ×0.96 drag, rotation = vel-angle
        // − π/2, and the owner-gated 60-tick life clamp. Draw-free.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        fire(&mut app, 2797, 14, 12.0, 45, 3.0, 0, 0, cursor, 20, 1.0);
        let mut pool = std::mem::take(&mut app.projectiles);
        // Pin one bubble: aim straight +x (ai[0]=0), velocity angled +y so the
        // steer rotates it back toward +x; life 3600 → clamped 60.
        let slot = pool
            .slots()
            .iter()
            .position(|p| p.active && p.kind == 444)
            .expect("a bubble");
        {
            let p = &mut pool.slots_mut()[slot];
            p.ai[0] = 0.0;
            p.vel = Vec2::new(1.0, 1.0);
            p.alpha = 255;
            p.time_left = 3600;
        }
        step_pool(&mut pool, &mut app, (cursor.x, cursor.y));
        let p = &pool.slots()[slot];
        // The 444 row has `extraUpdates = 1` (`Projectile.cs:5197`) → TWO
        // sub-steps per update, so the alpha fade and the life clamp each run
        // twice: alpha 255 − 30×2 = 195, life clamped 60 then −1×2 = 58.
        assert_eq!(p.alpha, 195, "alpha −30 × 2 sub-steps (`:31238`, extraUpdates 1)");
        assert_eq!(p.time_left, 58, "clamped 60 then −1 × 2 sub-steps (`:31259-31262`)");
        // The steer rotated the velocity toward +x (the y component shrank
        // relative to x) and the ×0.96 drag shortened it below √2.
        assert!(p.vel.y < p.vel.x, "the steer bends toward ai[0]=+x");
        assert!(p.vel.length() < 2.0f32.sqrt(), "the ×0.96 drag");
        assert!(
            p.rot.to_bits()
                == (((p.vel.y as f64).atan2(p.vel.x as f64) as f32)
                    - std::f32::consts::FRAC_PI_2)
                    .to_bits(),
            "rotation = vel-angle − π/2 (`:31258`)"
        );
        app.projectiles = pool;
    }

    #[test]
    fn s1_p_i14_the_xenopopper_bubble_death_releases_the_payload_toward_the_mouse() {
        // `Projectile.cs:74791-74814` (Kill): the 444's death spawns the
        // deferred bullet (localAI[0]) at localAI[1] speed toward the mouse,
        // carrying the bubble's damage/knockback/owner. The release itself is
        // draw-free; the C# Kill's Item96 cue + Next(5,9) dust-171 burst
        // (`:74793-74802`) ride the pass-tail death-dust lane
        // (`projectile_death_dust.rs` 444 arm), not ProjectilePool::update.
        let mut app = rig(0x5EED);
        let cursor = cursor_right(&app);
        fire(&mut app, 2797, 14, 12.0, 45, 3.0, 0, 0, cursor, 20, 1.0);
        let mut pool = std::mem::take(&mut app.projectiles);
        let slot = pool
            .slots()
            .iter()
            .position(|p| p.active && p.kind == 444)
            .expect("a bubble");
        // Park the bubble left of the cursor so the release flies +x; force
        // its death this tick (timeLeft 1 → 0).
        {
            let p = &mut pool.slots_mut()[slot];
            p.pos = Vec2::new(cursor.x - 100.0, cursor.y);
            p.vel = Vec2::ZERO;
            p.time_left = 1;
            p.local_ai[0] = 14.0;
            p.local_ai[1] = 12.0;
        }
        let before = pool.slots().iter().filter(|p| p.active && p.kind == 14).count();
        step_pool(&mut pool, &mut app, (cursor.x, cursor.y));
        assert!(!pool.slots()[slot].active, "the bubble died");
        let bullets: Vec<_> = pool
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == 14)
            .collect();
        assert_eq!(bullets.len(), before + 1, "one released bullet");
        let b = bullets.last().unwrap();
        // The release aims from the bubble's CENTRE toward the mouse
        // (`:74810-74812`): bubble pos (cursor.x-100, cursor.y) + its 10x10 box
        // gives Center = (cursor.x-95, cursor.y+5), so the release velocity is
        // normalize((95, -5)) * 12 = (11.9834, -0.6307). A fresh type-14 ball
        // (4x4) spawns at Center - (2, 2) = (cursor.x-97, cursor.y+3). Its
        // extraUpdates=1 runs 2 sub-steps this same update, but type 14 is on
        // the flag3=false skip list (`ai[0]` never increments), so the
        // ai[0]>=15 gravity arm never fires: the velocity stays the pristine
        // release value and the position advances by 2 release steps.
        let center = Vec2::new(cursor.x - 100.0 + 5.0, cursor.y + 5.0);
        let release_vel = (cursor - center).normalize_or_zero() * 12.0;
        assert_eq!(b.vel.x.to_bits(), release_vel.x.to_bits(), "release velocity x");
        assert_eq!(b.vel.y.to_bits(), release_vel.y.to_bits(), "release velocity y");
        let (mut ex, mut ey) = (center.x - 2.0, center.y - 2.0);
        ex += release_vel.x;
        ey += release_vel.y;
        ex += release_vel.x;
        ey += release_vel.y;
        assert!((b.pos.x - ex).abs() < 1e-4, "post-2-sub-step x: {} vs {ex}", b.pos.x);
        assert!((b.pos.y - ey).abs() < 1e-4, "post-2-sub-step y: {} vs {ey}", b.pos.y);
        assert_eq!(b.damage, 45, "the bubble's damage carries");
        assert_eq!(b.knock_back, 3.0, "the bubble's knockback carries");
        assert_eq!(b.owner, app.local_id as u8, "the bubble's owner carries");
        app.projectiles = pool;
    }
}