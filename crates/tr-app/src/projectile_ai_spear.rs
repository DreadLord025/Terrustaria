//! S1-P-i06 — the spear family (`useStyle 5` thrust, aiStyle 19).
//!
//! The held-spear projectile rides `AI_019_Spears` (`Projectile.cs:46679-46896`,
//! 1.4.6.2) with its two helpers: the extension/retract offset curve
//! `AI_019_Spears_GetSpearOffsetRelativeToPlayer` (`:46898-47009`) and the
//! reach-ahead damage box `AI_019_Spears_GetExtensionHitbox` (`:47011-47050`).
//! The dispatch arm is `AI()`'s `else if (this.aiStyle == 19)`
//! (`Projectile.cs:25738-25741`). The legacy `AI_019_Spears_Old`
//! (`:47052+`) has NO caller in the 1.4.6.2 decompile — it is dead and is NOT
//! ported (the live arm is the offset-curve form, not the ai[0] accumulator).
//!
//! The 21 spear kinds all ride `DefaultToSpear` (`Projectile.cs:10776-10786`:
//! aiStyle 19, friendly, `penetrate = -1`, `tileCollide = false`, drawLayer 7,
//! `usesOwnerLight`, `ownerHitCheck`, melee). Their `SetDefaults` rows land in
//! `projectile/data.rs` (cited per field). The kinds:
//!   46 DarkLance, 47 Trident, 49 Spear, 64 MythrilHalberd, 66 AdamantiteGlaive,
//!   97 CobaltNaginata, 105 Gungnir, 130 MushroomSpear, 153 RottedFork,
//!   212 PalladiumPike, 215 OrichalcumHalberd, 218 TitaniumTrident,
//!   222 ChlorophytePartisan, 342 NorthPole, 367 ObsidianSwordfish,
//!   368 Swordfish, 730 ThunderSpear, 877/878/879 the Jousting Lances,
//!   1103 SlimeSpear.
//!
//! The Player side (`Player.ItemCheck_Shoot`, `Player.cs:47550-49441`) spawns
//! the spear through the GENERIC shot tail (`:49440`, `ai0/ai1/ai2 = 0`): the
//! aim normalized to `shootSpeed` (`:48062`), the melee
//! `speed /= meleeSpeed` (`:47555-47557`, the lances 877-879 excepted via
//! `ProjectileID.Sets.NoMeleeSpeedVelocityScaling`), the spawn at
//! `RotatedRelativePoint(mountedCenter)` (`:47693`). There is NO
//! spear-specific `ai[0]/ai[1]` thrust payload — the extension is driven by
//! the OWNER's `itemAnimation` countdown, not by the projectile's `ai`. The
//! `useStyle == 5` block (`:47847-47873`) only sets `itemRotation` (the port's
//! `item_rotation_for_aim`, already wired). The spawn seam is the generic
//! shoot path in `world_sim/editing.rs` (no spear carve-out needed).
//!
//! Movement: aiStyle 19 is NOT in `UpdatePosition`'s skip list
//! (`Projectile.cs:20454-20458`), so the generic `HandleMovement` → `position +=
//! velocity` (`:20460-20467`) runs AFTER the AI (`:17025`) — the port's dispatch
//! runs `kill_step` after the arm (the `tileCollide = false` free-move branch,
//! `:20466`). The AI itself re-centres the box on the owner and adds
//! `velocity * offset` (`:46686`/`:46703`); the post-AI step adds one more
//! `velocity`. Both are kept, in order.
//!
//! RNG contract (the `UpdateProjectiles` stream, `Main.cs:17775-17777`):
//! behaviour-feeding draws stay in the C#'s order; every explicit gate roll
//! AND every `Dust.NewDust` internals of the trailing dust blocks
//! (`c1967`, `spear_trailing_dust`, `Projectile.cs:46772-46885`) ride the
//! stream in C# order through the pass's live `DustPool`
//! (`DustPool::new_dust` ports the `Dust.NewDust` guards, the off-screen cull
//! `Dust.cs:102-108` and the pressure bands `:121-155` before the six
//! default-block draws). Each taken dust spends the six default-block draws
//! (`Dust.cs:177-182`, `:197`) plus the type-135 `Next(-10, 6)` tweak
//! (`:221-226`).
//! Per kind:
//! - 47 Trident: `wet && Next(2) == 0` gates a dust (`:46706-46711`). The
//!   `Next(2)` gate is taken when the owner is wet and, when it passes, the
//!   `Dust.NewDust(player.position, player.width, player.height, 15, …)` runs
//!   on the pool (six internals; type 15 has no tweak).
//! - 130 MushroomSpear: the spore spawn (`:46713-46719`) is RNG-free (a
//!   `localAI[0]` cadence). KEPT (it spawns a projectile).
//! - 730 ThunderSpear: the 732 shot (`:46720-46727`) is RNG-free. KEPT. The
//!   trailing dust rolls `Next(5)` twice, each pass spending dust-226's
//!   internals (`:46823-46835`).
//! - 342 NorthPole: the 343 snowflake (`:46728-46737`) is RNG-free (a
//!   `Collision.CanHit` gate). KEPT. The trailing dust: `timeLeft % 2 == 0`
//!   spends dust-135's internals + its `Next(-10, 6)` tweak (`:46858-46868`);
//!   the `AddLight` rides the `proj_lights_a` feed (`:46860`).
//! - 222 ChlorophytePartisan: the 228 spore (`:46738-46744`) is RNG-free. KEPT.
//! - 367 ObsidianSwordfish: the bone burst (`:46745-46760`) rolls `Next(1,4)`
//!   for the count, then per bone `NextFloat`×3 (the velocity jitter) +
//!   `Next(3)` (the 1107-1109 kind) + `Next(30,150)` (the timeLeft). KEPT, in
//!   that exact order.
//! - 46 DarkLance: `Next(5)` gate → dust 14, then two unconditional dust 27
//!   (`:46811-46822`). 105 Gungnir: `Next(3)` → dust 57, `Next(4)` → dust 43
//!   (`:46836-46850`). 153 RottedFork: unconditional dust 115
//!   (`:46851-46857`). 1103 SlimeSpear: `Next(3)` gate → dust 4 internals +
//!   `NextFloat` scale + `Next(4)` (`:46869-46885`).
//! - 878/879 Jousting Lances: `player.velocity.Length() > 6 && Dot(…, …) >
//!   0.8` tightens `num10` 8 → 5 → 2; `Next(num10 + 3)` → dust 14|43 and
//!   `Next(num10)` → two dust 27|57 (`:46772-46809`). 877 is NOT in this arm.
//! The 877-879 lances' `alpha -= 40` fade-in (`:46694-46702`) and the
//! channel-hold (`:46762-46765`) are RNG-free state, kept.
//!
//! The sub-shots (131/228/732/343/1107-1109) ride their OWN aiStyles
//! (30/44/44/57/14). Their rows + the small 30/44/57 arms and the 344
//! `AI_001` hook land here so the spear's spawns are not inert; the 1107-1109
//! bones ride the already-ported generic aiStyle-14 flight (`ai_spear`).
//!
//! Deliberate skips (ANALYSIS "The spear family (S1-P-i06)"): the sub-shot
//! arms' draw-only dust mirrors, `Lighting.AddLight` (`proj_lights_a` owns the
//! 342 feed), sound, `netUpdate`,
//! `player.heldProj` /
//! `MatchItemTimeToItemAnimation` (no port consumer — the flail precedent),
//! `ownerHitCheck`'s `CanHitWithMeleeWeapon` gate is ported (it gates the hit),
//! `drawLayer`/`usesOwnerLight` (no draw consumer). The 344 snowflake's
//! sibling-separation scan (`:58048-58078`) reads the whole pool — it rides a
//! precomputed push passed into the hook (the `minion_separation` pattern).
//!
//! CODE-ONLY MODE (S1-P-i06): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked on this branch); verified by re-reading the cited
//! C# blocks and hand arithmetic.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, SpawnCtx};

use crate::projectile::{
    MUSHROOM_SPEAR, NORTH_POLE, OBSIDIAN_SWORDFISH, Projectile, THUNDER_SPEAR, TRIDENT,
    can_hit, can_hit_line, get_lerp_value,
};

/// One sub-shot the spear AI queues (`Projectile.NewProjectile` inside
/// `AI_019_Spears`): the pool resolves it after the arm (the slot cannot spawn
/// mid-iteration — the `wants_mark_spawn` / `MinionShot` intent pattern).
/// `x`/`y` are the C# spawn CENTRE (`NewProjectile` subtracts w/2, h/2,
/// `Projectile.cs:10943-10944`); `time_left` is the post-spawn override
/// (`None` = keep the row's `SetDefaults` life).
pub(crate) struct SpearSubShot {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub knock_back: f32,
    pub time_left: Option<i32>,
    /// The C# `NewProjectile`'s `ai1` argument (the 344 snowflake's frame
    /// payload, `Projectile.cs:29268`); 0 for every other sub-shot.
    pub ai1: f32,
}

/// `Kill()` (`Projectile.cs:71767-71785`) — the sibling-module deactivation
/// (the `projectile_ai_frostmoon` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// The owner state `AI_019_Spears` reads off `Main.player[owner]` each tick
/// (`Projectile.cs:46681-46690`), snapshotted by the dispatch (the slot loop
/// cannot borrow the player — the `FlailInputs` pattern). The C# reads the
/// live `Player` fields; the port snapshots them once per fixed step.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SpearOwner {
    /// `player.RotatedRelativePoint(player.MountedCenter)` (`:46682`) — the
    /// spear's anchor. `mounted_center()` is LIVE (W4-d8 retire (1): the
    /// HeightOffset family, `center()` unmounted) and
    /// `rotated_relative_point` applies `fullRotation`.
    pub anchor: Vec2,
    /// `player.direction` (`:46683`).
    pub direction: i32,
    /// `player.itemAnimation` (`:46689`) — the C# INTEGER countdown. The port
    /// derives it from `app.swing` (see the dispatch's snapshot).
    pub item_animation: i32,
    /// `player.itemAnimationMax` (`:46688`).
    pub item_animation_max: i32,
    /// `player.channel` (`:46762`) — the lances' hold.
    pub channel: bool,
    /// `player.meleeSpeed` (`:47043`) — the extension box's reach scale. The
    /// port's `Player::melee_speed()` (1 + bonus) is used as the C# meleeSpeed
    /// in the `1/x` form, the flail convention (×1 at the default bonus).
    pub melee_speed: f32,
    /// `player.wet` (`:46707`) — the Trident's bubble gate.
    pub wet: bool,
    /// `player.velocity` (`:46776-46777`) — the lances' speed-dust gate.
    pub player_vel: Vec2,
    /// `player.position`/`width`/`height` (`:46709`, the Trident dust origin;
    /// also the `ownerHitCheck` box). The dust rides this box.
    pub player_pos: Vec2,
    pub player_w: f32,
    pub player_h: f32,
    /// `Main.myPlayer` (`App::local_id as u8`) — the C# `owner == Main.myPlayer`
    /// gate on the five spear sub-shots (`Projectile.cs:46714`, `:46721`,
    /// `:46729`, `:46739`, `:46746`) and the 343 flake (`:29252`).
    pub local_owner: u8,
}

/// `AI_019_Spears_GetSpearOffsetRelativeToPlayer`
/// (`Projectile.cs:46898-47009`): the extension/retract distance along the
/// aim. `num = itemAnimationMax`, `num2 = itemAnimation`,
/// `num3 = itemAnimationMax / 3` (integer), `num4 = Min(num2, num3)`,
/// `num5 = num2 - num4`. The per-kind `(num6 base, num7 extend, num8 retract)`
/// triple feeds `num6 + num7 * ((num - num3) - num5) - num8 * (num3 - num4)`
/// (`:47006-47008`). The helper also re-centres the box and sets
/// `direction`/`spriteDirection` (`:46909-46920`) — the caller does that once
/// (the AI already centred at `:46686`); this fn returns the scalar only.
/// `pub(crate)` since W4-d57: the display-doll preview's aiStyle-19 arm
/// (`Projectile.cs:23056`) calls the same helper with itemAnimationMax 100.
pub(crate) fn spear_offset(kind: u16, item_animation: i32, item_animation_max: i32) -> f32 {
    let num = item_animation_max;
    let num2 = item_animation;
    let num3 = item_animation_max / 3;
    let num4 = num2.min(num3) as f32;
    let num5 = (num2 as f32) - num4;
    // `(num6, num7, num8)` — the `:46921-47005` switch. Unlisted kinds keep
    // the 0/0/0 defaults (the C# switch has no default arm).
    let (num6, num7, num8) = match kind {
        46 => (3.0, 1.4, 1.6),
        105 => (3.0, 2.1, 2.4),
        367 => (3.0, 1.5, 1.6),
        368 => (3.0, 1.4, 1.5),
        222 => (3.0, 2.1, 2.4),
        342 => (3.0, 2.1, 2.4),
        47 => (4.0, 0.9, 1.2),
        153 => (4.0, 1.3, 1.5),
        49 => (4.0, 0.85, 1.1),
        730 => (8.0, 1.2, 1.5),
        877 | 878 | 879 => (28.0, 0.4, 0.4),
        64 | 215 => (3.0, 1.7, 1.9),
        66 | 97 | 212 | 218 => (3.0, 1.9, 2.1),
        130 => (3.0, 1.0, 1.3),
        1103 => (4.0, 0.85, 1.1),
        _ => (0.0, 0.0, 0.0),
    };
    num6 + num7 * (((num - num3) as f32) - num5) - num8 * ((num3 as f32) - num4)
}

/// `AI_019_Spears_GetExtensionHitbox` (`Projectile.cs:47011-47050`): the
/// reach-ahead damage box during the extension phase. `None` when
/// `itemAnimation < itemAnimationMax / 3` (the retract phase, `:47014-47017`)
/// or for an unlisted kind (`:47028-47029` default → false). Otherwise the
/// box is centred at `Center + aimUnit * reach` with side `width`, where
/// `reach = 10 + reachScale * (1/meleeSpeed) * t`, `width = 10 + widthScale*t`
/// and `t = Remap(itemAnimation, itemAnimationMax, itemAnimationMax/3, 0, 1)`
/// (`:47021`, `:47043-47048`). Only 46/105/153 override the defaults (10/30/10/10).
pub(crate) fn spear_extension_hitbox(
    p: &Projectile,
    owner: &SpearOwner,
) -> Option<tr_core::whip::Rect> {
    if owner.item_animation < owner.item_animation_max / 3 {
        return None;
    }
    let t = get_lerp_value(
        owner.item_animation_max as f32,
        (owner.item_animation_max / 3) as f32,
        owner.item_animation as f32,
    );
    // `(num3 reachScale, num5 widthScale)` — the `:47026-47042` switch; the
    // base reach num2 = 10 and base width num4 = 10 are shared.
    let (reach_scale, width_scale) = match p.kind {
        105 => (50.0, 20.0),
        46 => (50.0, 15.0),
        153 => (40.0, 10.0),
        _ => return None,
    };
    let reach = 10.0 + reach_scale * (1.0 / owner.melee_speed) * t;
    let width = 10.0 + width_scale * t;
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let aim = p.vel.to_angle();
    let box_center = center + Vec2::from_angle(aim) * reach;
    // `Utils.CenteredRectangle(center, size)` (`Utils.cs:947-950`): the
    // `(int)(center - size/2)` truncation, `(int)size` side.
    Some(tr_core::whip::Rect::new(
        (box_center.x - width * 0.5) as i32,
        (box_center.y - width * 0.5) as i32,
        width as i32,
        width as i32,
    ))
}

/// `Colliding`'s aiStyle-19 arm (`Projectile.cs:15830-15858`): the extension
/// box stepped from the projectile's centre toward the box centre. The C#
/// walks `num30 = step; num30 < dist; num30 += step` (step = max(box side,
/// 12)), testing a box-sized rect at each `Lerp(center, boxCenter, num30/dist)`
/// point, then the extension box itself. Returns true on the first overlap.
/// On a miss (or a `None` extension box — retract phase / unlisted kind) the
/// C# does NOT return: it falls through to the base-rect test (`:15902-15903`), so
/// this returns false and the caller ORs the base-rect overlap.
pub(crate) fn spear_colliding(
    p: &Projectile,
    owner: &SpearOwner,
    target: tr_core::whip::Rect,
) -> bool {
    let Some(ext) = spear_extension_hitbox(p, owner) else {
        return false;
    };
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `Rectangle.Center` (`:15835`) is the INTEGER `X + Width/2`, not a float
    // half — keep the integer division before widening.
    let box_center = Vec2::new(
        ext.x as f32 + (ext.w / 2) as f32,
        ext.y as f32 + (ext.h / 2) as f32,
    );
    let dist = box_center.distance(center);
    let mut step = ext.w.max(ext.h) as f32;
    if step < 12.0 {
        step = 12.0;
    }
    let size = Vec2::new(ext.w as f32, ext.h as f32);
    let mut num30 = step;
    while num30 < dist {
        let t = num30 / dist;
        let point = center + (box_center - center) * t;
        let attacker = tr_core::whip::Rect::new(
            (point.x - size.x * 0.5) as i32,
            (point.y - size.y * 0.5) as i32,
            size.x as i32,
            size.y as i32,
        );
        if attacker.intersects(target) {
            return true;
        }
        num30 += step;
    }
    ext.intersects(target)
}

/// `Projectile.CanHitWithMeleeWeapon` (`Projectile.cs:12346-12357`) for the
/// spear's `ownerHitCheck` gate (`Damage_PVE_Inner` `:12588`). The reach cap
/// (`ownerHitCheckDistance`, default 1000f `:307`) is measured from the
/// SPEAR's centre (`Projectile.Distance` is `Vector2.Distance(this.Center,
/// value)`, `:12348`), then the owner-box sight lines (`:12352-12354`). The
/// port's `can_hit_with_melee_weapon` (projectile.rs) is the same shape but
/// reads a `Player`; here the owner is the snapshot, so the four probes are
/// rebuilt from it. `gravDir = 1` (the port's upright players).
pub(crate) fn owner_can_hit(
    world: &World,
    owner: &SpearOwner,
    n: &crate::npc::Npc,
    spear_center: Vec2,
    owner_hit_check_distance: f32,
) -> bool {
    let (nw, nh) = n.size();
    let target = Vec2::new(n.x + nw * 0.5, n.y + nh * 0.5);
    let owner_center = Vec2::new(
        owner.player_pos.x + owner.player_w * 0.5,
        owner.player_pos.y + owner.player_h * 0.5,
    );
    if spear_center.distance(target) > owner_hit_check_distance {
        return false;
    }
    if can_hit(
        world,
        owner.player_pos.x,
        owner.player_pos.y,
        owner.player_w,
        owner.player_h,
        n.x,
        n.y,
        nw,
        nh,
    ) {
        return true;
    }
    let ax = owner_center.x + ((owner.direction * owner.player_w as i32) / 2) as f32;
    let ay = owner_center.y + (-owner.player_h) / 3.0;
    can_hit_line(world, ax, ay, 0.0, 0.0, target.x, target.y + (-(nh as i32) / 3) as f32, 0.0, 0.0)
        || can_hit_line(world, ax, ay, 0.0, 0.0, target.x, target.y, 0.0, 0.0)
        || can_hit_line(
            world,
            owner_center.x + ((owner.direction * owner.player_w as i32) / 2) as f32,
            owner_center.y,
            0.0,
            0.0,
            target.x,
            target.y + (nh as i32 / 3) as f32,
            0.0,
            0.0,
        )
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`): the
/// two box `Next(max(w,5)-4)` / `Next(max(h,5)-4)` (dimensions clamped to 5,
/// `:160-169`), the velocity `Next(-20, 21)` pair, the frame `Next(3)`, then
/// the scale `Next(-20, 21)`; plus the `:221-226` per-type tweak `Next(-10, 6)`
/// for the listed types (135 is the only spear-trail type in it). ChildSafety
/// (`:201-220`) never fires — none of the spear-trail dust types is dangerous
/// (`ChildSafety.cs:22-33`). The DRAW-ONLY fallback for callers without the
/// pass's `SpawnCtx`/`DustPool` (the legacy `ai_spears`); the live
/// `ai_spears_dust` spawns through `DustPool::new_dust`, which also ports the
/// menu/paused/loading guards, the off-screen cull (`:102-108`) and the
/// pressure bands (`:121-155`) ahead of these draws.
fn new_dust_draws(rng: &mut dyn DropRng, width: i32, height: i32, dust_type: i32) {
    let w = width.max(5);
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // `:177` position.X
    let _ = rng.next_max(h - 4); // `:178` position.Y
    let _ = rng.next_range(-20, 21); // `:179` velocity.X
    let _ = rng.next_range(-20, 21); // `:180` velocity.Y
    let _ = rng.next_max(3); // `:182` frame.Y
    let _ = rng.next_range(-20, 21); // `:197` scale
    if matches!(
        dust_type,
        228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158 | 293..=298 | 302 | 307 | 310
    ) {
        let _ = rng.next_range(-10, 6); // `:223`
    }
}

/// One `Dust.NewDust` / `Dust.NewDustDirect` site (`Dust.cs:65-73`, `:76-263`):
/// on the live pool (`Some`) `DustPool::new_dust` runs the guards, the
/// off-screen cull (`:102-108`) and the pressure bands (`:121-155`) before
/// the six default-block draws (`:177-197`) and the per-type tweak
/// (`:221-226`); without a seam (`None`) the draw-only mirror keeps the six
/// default draws.
#[allow(clippy::too_many_arguments)]
fn spear_dust(
    seam: &mut Option<(&mut DustPool, &SpawnCtx)>,
    world: &World,
    rng: &mut dyn DropRng,
    position: Vec2,
    width: i32,
    height: i32,
    dust_type: i32,
    speed_x: f32,
    speed_y: f32,
    alpha: i32,
    color: Color,
    scale: f32,
) -> Option<usize> {
    match seam.as_mut() {
        Some((dust, ctx)) => {
            let idx = dust.new_dust(
                &mut crate::projectile_trail_dust::DustDraw(&mut *rng),
                &**ctx,
                world,
                position,
                width,
                height,
                dust_type,
                speed_x,
                speed_y,
                alpha,
                color,
                scale,
            );
            (idx != tr_core::particles::DUST_SENTINEL).then_some(idx)
        }
        None => {
            new_dust_draws(rng, width, height, dust_type);
            None
        }
    }
}

/// Apply a C# post-spawn write (`Main.dust[num]...`) to the slot returned by
/// `spear_dust`. No-op when the pool culled the spawn (sentinel) or there is
/// no live dust seam (draw-only mirror).
fn post_dust(
    seam: &mut Option<(&mut DustPool, &SpawnCtx)>,
    idx: Option<usize>,
    f: impl FnOnce(&mut tr_core::particles::Dust),
) {
    let Some(idx) = idx else { return };
    let Some((dust, _)) = seam.as_mut() else { return };
    f(dust.slot_mut(idx));
}

/// `AI_019_Spears`' trailing dust (`Projectile.cs:46772-46885`): the 878/879
/// jousting-lance speed trail and the 46/730/105/153/342/1103 blocks. Every
/// explicit `Main.rand` gate and every `Dust.NewDust` call runs in C# order
/// on `rng`; with a live seam the dust bodies spawn on the pool through
/// `DustPool::new_dust` (cull + pressure bands included), without it the
/// draw-only mirror keeps the stream (c1967).
fn spear_trailing_dust(
    p: &Projectile,
    owner: &SpearOwner,
    rng: &mut dyn DropRng,
    world: &World,
    mut dust_seam: Option<(&mut DustPool, &SpawnCtx)>,
) {
    let wi = p.w as i32;
    let hi = p.h as i32;
    // `:46772-46809` — types 878/879 only (877 is NOT in the gate).
    if matches!(p.kind, 878 | 879) {
        // `:46774-46778` — num6 = 6f, num7 = 0.8f; num8 is the Dot of the
        // SafeNormalize'd projectile/player velocities (default UnitX *
        // player.direction); num9 = player.velocity.Length() (double sqrt,
        // C# Vector2.Length).
        let unit = Vec2::new(owner.direction as f32, 0.0);
        let num6 = 6.0f32;
        let num7 = 0.8f32;
        let a = crate::bow_launch::safe_normalize(p.vel, unit);
        let b = crate::bow_launch::safe_normalize(owner.player_vel, unit);
        let num8 = a.x * b.x + a.y * b.y;
        let pv = owner.player_vel;
        let num9 = ((pv.x * pv.x + pv.y * pv.y) as f64).sqrt() as f32;
        if num9 > num6 && num8 > num7 {
            // `:46780-46788` — num10 tightens 8 → 5 → 2 with the speed.
            let mut num10 = 8;
            if num9 > num6 + 1.0 {
                num10 = 5;
            }
            if num9 > num6 + 2.0 {
                num10 = 2;
            }
            // `:46789-46796` — default dust 14/27, type 879 swaps 43/57.
            let (num11, num12) = if p.kind == 879 { (43, 57) } else { (14, 27) };
            let num13 = 4;
            let half = Vec2::new(num13 as f32, num13 as f32);
            let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            // `:46797-46800` — `Next(num10 + 3) == 0` → one dust num11 at
            // `Center - (num13, num13)`, box num13*2, 150, scale 1.4.
            if rng.next_range(0, num10 + 3) == 0 {
                let _ = spear_dust(
                    &mut dust_seam,
                    world,
                    rng,
                    center - half,
                    num13 * 2,
                    num13 * 2,
                    num11,
                    0.0,
                    0.0,
                    150,
                    Color::default(),
                    1.4,
                );
            }
            // `:46801-46808` — `Next(num10) == 0` → two dusts num12 (the first
            // with velocity*0.2 + direction*3, 100, scale 1.2 + noGravity and
            // velocity*0.25; the second 0/0, 150, scale 1.4 + velocity*0.25).
            if rng.next_range(0, num10) == 0 {
                let idx1 = spear_dust(
                    &mut dust_seam,
                    world,
                    rng,
                    center - half,
                    num13 * 2,
                    num13 * 2,
                    num12,
                    p.vel.x * 0.2 + (p.direction * 3) as f32,
                    p.vel.y * 0.2,
                    100,
                    Color::default(),
                    1.2,
                );
                post_dust(&mut dust_seam, idx1, |d| {
                    d.no_gravity = true;
                    d.velocity *= 0.25;
                });
                let idx2 = spear_dust(
                    &mut dust_seam,
                    world,
                    rng,
                    center - half,
                    num13 * 2,
                    num13 * 2,
                    num12,
                    0.0,
                    0.0,
                    150,
                    Color::default(),
                    1.4,
                );
                post_dust(&mut dust_seam, idx2, |d| {
                    d.velocity *= 0.25;
                });
            }
        }
    }
    match p.kind {
        // `:46811-46822` — 46 DarkLance: `Next(5) == 0` → dust 14; then two
        // unconditional dust 27 (at position, then at position - velocity*2f).
        46 => {
            if rng.next_range(0, 5) == 0 {
                let _ = spear_dust(&mut dust_seam, world, rng, p.pos, wi, hi, 14, 0.0, 0.0, 150, Color::default(), 1.4);
            }
            let idx1 = spear_dust(
                &mut dust_seam,
                world,
                rng,
                p.pos,
                wi,
                hi,
                27,
                p.vel.x * 0.2 + (p.direction * 3) as f32,
                p.vel.y * 0.2,
                100,
                Color::default(),
                1.2,
            );
            post_dust(&mut dust_seam, idx1, |d| {
                d.no_gravity = true;
                d.velocity /= 2.0;
            });
            let idx2 = spear_dust(
                &mut dust_seam,
                world,
                rng,
                p.pos - p.vel * 2.0,
                wi,
                hi,
                27,
                0.0,
                0.0,
                150,
                Color::default(),
                1.4,
            );
            post_dust(&mut dust_seam, idx2, |d| {
                d.velocity /= 5.0;
            });
        }
        // `:46823-46835` — 730 ThunderSpear: two separate `Next(5)` gates,
        // each spending a `NewDustDirect` dust 226 (scales 0.7 and 0.5).
        730 => {
            if rng.next_range(0, 5) == 0 {
                let idx = spear_dust(&mut dust_seam, world, rng, p.pos, wi, hi, 226, 0.0, 0.0, 150, Color::default(), 0.7);
                post_dust(&mut dust_seam, idx, |d| {
                    d.no_gravity = true;
                    d.velocity *= 1.4;
                });
            }
            if rng.next_range(0, 5) == 0 {
                let idx = spear_dust(&mut dust_seam, world, rng, p.pos, wi, hi, 226, 0.0, 0.0, 150, Color::default(), 0.5);
                post_dust(&mut dust_seam, idx, |d| {
                    d.velocity.y -= 0.5;
                });
            }
        }
        // `:46836-46850` — 105 Gungnir: `Next(3) == 0` → dust 57;
        // `Next(4) == 0` → dust 43.
        105 => {
            if rng.next_range(0, 3) == 0 {
                let idx = spear_dust(
                    &mut dust_seam,
                    world,
                    rng,
                    p.pos,
                    wi,
                    hi,
                    57,
                    p.vel.x * 0.2,
                    p.vel.y * 0.2,
                    200,
                    Color::default(),
                    1.2,
                );
                post_dust(&mut dust_seam, idx, |d| {
                    d.velocity += p.vel * 0.3;
                    d.velocity *= 0.2;
                });
            }
            if rng.next_range(0, 4) == 0 {
                let idx = spear_dust(&mut dust_seam, world, rng, p.pos, wi, hi, 43, 0.0, 0.0, 254, Color::default(), 0.3);
                post_dust(&mut dust_seam, idx, |d| {
                    d.velocity += p.vel * 0.5;
                    d.velocity *= 0.5;
                });
            }
        }
        // `:46851-46857` — 153 RottedFork: unconditional dust 115 at
        // position - velocity*3f, alpha 140, scale 1.
        153 => {
            let idx = spear_dust(
                &mut dust_seam,
                world,
                rng,
                p.pos - p.vel * 3.0,
                wi,
                hi,
                115,
                p.vel.x * 0.4,
                p.vel.y * 0.4,
                140,
                Color::default(),
                1.0,
            );
            post_dust(&mut dust_seam, idx, |d| {
                d.no_gravity = true;
                d.fade_in = 1.25;
                d.velocity *= 0.25;
            });
        }
        // `:46858-46868` — 342 NorthPole: `timeLeft % 2 == 0` → dust 135 at
        // the box widened by 10 px on every side and shifted by -velocity*3f
        // (+ its `Next(-10, 6)` tweak).
        342 => {
            if p.time_left % 2 == 0 {
                let num19 = 10.0f32;
                let idx = spear_dust(
                    &mut dust_seam,
                    world,
                    rng,
                    p.pos - p.vel * 3.0 - Vec2::new(num19, num19),
                    wi + 20,
                    hi + 20,
                    135,
                    p.vel.x * 0.4,
                    p.vel.y * 0.4,
                    50,
                    Color::default(),
                    1.2,
                );
                post_dust(&mut dust_seam, idx, |d| {
                    d.velocity *= 0.5;
                    d.velocity += p.vel * 0.25;
                });
            }
        }
        // `:46869-46885` — 1103 SlimeSpear: `Next(3) == 0` gate → dust 4 at
        // position - velocity*8f, alpha 84, `new Color(78, 136, 255, 127)`
        // (`:46871`), then `scale = 1 + NextFloat() * 0.3f`,
        // then `Next(4)` branch (its scale is a post-write, not a draw).
        1103 => {
            if rng.next_range(0, 3) == 0 {
                let idx = spear_dust(
                    &mut dust_seam,
                    world,
                    rng,
                    p.pos - p.vel * 8.0,
                    wi,
                    hi,
                    4,
                    p.vel.x,
                    p.vel.y,
                    84,
                    Color::new(78, 136, 255, 127),
                    1.0,
                );
                let scale_roll = rng.next_float(); // `:46872` scale
                let branch = rng.next_range(0, 4); // `:46874` velocity branch
                post_dust(&mut dust_seam, idx, |d| {
                    d.scale = 1.0 + scale_roll * 0.3;
                    d.velocity += p.vel * 0.5;
                    if branch != 0 {
                        d.velocity *= 0.7;
                        d.no_gravity = true;
                        d.scale += 0.2;
                    } else {
                        d.velocity *= 0.3;
                        d.scale -= 0.5;
                    }
                });
            }
        }
        _ => {}
    }
}

/// `AI_019_Spears` (`Projectile.cs:46679-46896`) for one slot. Returns the
/// sub-shots the arm queued (the pool drains them after the AI). The
/// `owner` snapshot carries the player state; `world` serves the NorthPole's
/// `Collision.CanHit` gate. The light/sound riders are skipped; the trailing
/// dust gates + `NewDust` internals and the behaviour-feeding RNG stay in
/// order on `rng` (module doc). This draw-only entry (no pass pool/ctx) keeps
/// the six-draw mirror; the live sim calls [`ai_spears_dust`].
pub(crate) fn ai_spears(
    p: &mut Projectile,
    world: &World,
    owner: &SpearOwner,
    rng: &mut dyn DropRng,
) -> Vec<SpearSubShot> {
    ai_spears_inner(p, world, owner, rng, None)
}

/// The live-dust form of the spear arm: the trailing dust and the Trident
/// wet bubble run through `DustPool::new_dust`, which ports the
/// `Dust.NewDust` guards, the off-screen cull (`Dust.cs:102-108`) and the
/// pressure bands (`:121-155`) ahead of the six default-block draws.
pub(crate) fn ai_spears_dust(
    p: &mut Projectile,
    world: &World,
    owner: &SpearOwner,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
) -> Vec<SpearSubShot> {
    ai_spears_inner(p, world, owner, rng, Some((dust, ctx)))
}

fn ai_spears_inner(
    p: &mut Projectile,
    world: &World,
    owner: &SpearOwner,
    rng: &mut dyn DropRng,
    mut dust_seam: Option<(&mut DustPool, &SpawnCtx)>,
) -> Vec<SpearSubShot> {
    let mut shots = Vec::new();
    let center = owner.anchor;
    // `:46683-46686` — direction, the heldProj/MatchItemTime writes (skipped,
    // no consumer), and the re-centre on the owner.
    p.direction = owner.direction;
    p.pos = center - Vec2::new(p.w * 0.5, p.h * 0.5);
    // `:46687` — the retract-phase flag.
    let retract = owner.item_animation < owner.item_animation_max / 3;
    let item_animation_max = owner.item_animation_max;
    let item_animation = owner.item_animation;
    // `:46692` — spriteDirection = -direction.
    p.sprite_direction = -p.direction;
    // `:46694-46702` — the lances' alpha fade-in (877-879), the channel flag.
    let mut lance = false;
    if (877..=879).contains(&p.kind) {
        p.alpha -= 40;
        if p.alpha < 0 {
            p.alpha = 0;
        }
        lance = true;
    }
    // `:46703` — the extension offset along the aim. S1-P-i57: this is an
    // AI-internal step (`AI_019_Spears` runs inside `AI()`, BEFORE the wet
    // machine) — it keeps the full velocity × offset; only `UpdatePosition`'s
    // integrate reads `wetVelocity` (not a swap site, the wisp-snap precedent).
    let offset = spear_offset(p.kind, item_animation, item_animation_max);
    p.pos += p.vel * offset;
    let pc = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:46704-46761` — the per-kind sub-shot switch.
    match p.kind {
        TRIDENT => {
            // `:46706-46711` — the wet bubble dust: `Main.player[owner].wet &&
            // Main.rand.Next(2) == 0` gates `Dust.NewDust(player.position,
            // player.width, player.height, 15, 0f, 0f, 100, default, 0.8f)`.
            // The `Next(2)` gate rides the stream every wet tick; when it
            // passes the dust's six internals run too (type 15 has no tweak).
            if owner.wet && rng.next_range(0, 2) == 0 {
                let idx = spear_dust(
                    &mut dust_seam,
                    world,
                    rng,
                    owner.player_pos,
                    owner.player_w as i32,
                    owner.player_h as i32,
                    15,
                    0.0,
                    0.0,
                    100,
                    Color::default(),
                    0.8,
                );
                // `:46710` — `Main.dust[num5].velocity *= 0.1f`.
                post_dust(&mut dust_seam, idx, |d| {
                    d.velocity *= 0.1;
                });
            }
        }
        MUSHROOM_SPEAR => {
            // `:46713-46719` — the spore cadence: localAI[0] in {0,4,8,12,16,
            // 20,24} and owner == myPlayer → spawn 131 at the centre with the
            // spear's velocity, damage/3, 0 knockback. Then localAI[0]++.
            let cadence = matches!(
                p.local_ai[0] as i32,
                0 | 4 | 8 | 12 | 16 | 20 | 24
            );
            if cadence && p.owner == owner.local_owner {
                shots.push(SpearSubShot {
                    kind: 131,
                    x: pc.x,
                    y: pc.y,
                    vx: p.vel.x,
                    vy: p.vel.y,
                    damage: p.damage / 3,
                    knock_back: 0.0,
                    time_left: None,
                    ai1: 0.0,
                });
            }
            p.local_ai[0] += 1.0;
        }
        THUNDER_SPEAR => {
            // `:46720-46727` — the first-tick 732 shot: velocity * 4, damage
            // * 1.6, knockback * 0.5.
            if p.local_ai[0] == 0.0 && p.owner == owner.local_owner {
                p.local_ai[0] = 1.0;
                let v = p.vel * 4.0;
                shots.push(SpearSubShot {
                    kind: 732,
                    x: pc.x,
                    y: pc.y,
                    vx: v.x,
                    vy: v.y,
                    damage: (p.damage as f64 * 1.6) as i32,
                    knock_back: p.knock_back * 0.5,
                    time_left: None,
                    ai1: 0.0,
                });
            }
        }
        NORTH_POLE => {
            // `:46728-46737` — the retract-phase 343 snowflake, gated on
            // Collision.CanHit(owner box → spear box). velocity * 2.4,
            // knockback * 0.85.
            if retract && p.local_ai[0] == 0.0 && p.owner == owner.local_owner {
                p.local_ai[0] = 1.0;
                if can_hit(
                    world,
                    owner.player_pos.x,
                    owner.player_pos.y,
                    owner.player_w,
                    owner.player_h,
                    p.pos.x,
                    p.pos.y,
                    p.w,
                    p.h,
                ) {
                    let v = p.vel * 2.4;
                    shots.push(SpearSubShot {
                        kind: 343,
                        x: pc.x,
                        y: pc.y,
                        vx: v.x,
                        vy: v.y,
                        damage: p.damage,
                        knock_back: p.knock_back * 0.85,
                        time_left: None,
                        ai1: 0.0,
                    });
                }
            }
        }
        222 => {
            // `:46738-46744` — the retract-phase 228 spore cloud: the spear's
            // velocity, full damage/knockback.
            if retract && p.local_ai[0] == 0.0 && p.owner == owner.local_owner {
                p.local_ai[0] = 1.0;
                shots.push(SpearSubShot {
                    kind: 228,
                    x: pc.x,
                    y: pc.y,
                    vx: p.vel.x,
                    vy: p.vel.y,
                    damage: p.damage,
                    knock_back: p.knock_back,
                    time_left: None,
                    ai1: 0.0,
                });
            }
        }
        OBSIDIAN_SWORDFISH => {
            // `:46745-46760` — the first-tick bone burst. `Next(1,4)` bones;
            // per bone the velocity jitter (three NextFloat), the 1107-1109
            // kind `Next(3)`, damage * 0.5, 0 knockback, and the post-spawn
            // `timeLeft = Next(30,150)`. The draw order is the C#'s.
            if p.local_ai[0] == 0.0 && p.owner == owner.local_owner {
                p.local_ai[0] = 1.0;
                let count = rng.next_range(1, 4);
                for _ in 0..count {
                    let mut v = p.vel;
                    v.x *= 0.7 + rng.next_float() * 0.6;
                    v.y *= 0.7 + rng.next_float() * 0.6;
                    v *= 0.8 + rng.next_float() * 0.4;
                    let kind = 1107 + rng.next_range(0, 3) as u16;
                    let life = rng.next_range(30, 150);
                    shots.push(SpearSubShot {
                        kind,
                        x: pc.x,
                        y: pc.y,
                        vx: v.x * 2.0,
                        vy: v.y * 2.0,
                        damage: (p.damage as f32 * 0.5) as i32,
                        knock_back: 0.0,
                        time_left: Some(life),
                        ai1: 0.0,
                    });
                }
            }
        }
        _ => {}
    }
    // `:46762-46765` — the lances' channel hold: while channelling and in the
    // retract phase, SetDummyItemTime(third) keeps the animation alive. The
    // port's `SetDummyItemTime` write rides back through the owner snapshot's
    // consumer (the dispatch re-arms app.swing); here we flag it via the
    // returned hold so the pool can apply it. (No player borrow in the arm.)
    // `:46766-46770` — the rotation: atan2(vy, vx) + π/2 + π/4, minus π/2 when
    // spriteDirection == -1.
    p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
    if p.sprite_direction == -1 {
        p.rot -= std::f32::consts::FRAC_PI_2;
    }
    // `:46771` — the extension hitbox call (the C# discards the out box here;
    // the damage walk recomputes it). No state rides.
    // `:46772-46885` — the per-kind trailing dust (878/879 speed trail,
    // 46/730/105/153/342/1103 blocks): gate rolls + `NewDust` internals in
    // C# order (bodies on the live pool seam, c1967).
    spear_trailing_dust(p, owner, rng, world, dust_seam);
    // `:46886-46895` — the age counter and the kill.
    p.ai[0] += 1.0;
    let mut expired = p.ai[0] >= item_animation_max as f32;
    if lance {
        expired &= !owner.channel;
    }
    if expired {
        kill(p);
    }
    shots
}

/// Whether the lances' channel-hold (`:46762-46765`) fires this tick: the
/// dispatch reads it to re-arm the owner's swing (`SetDummyItemTime(third)`).
pub(crate) fn lance_channel_hold(p: &Projectile, owner: &SpearOwner) -> bool {
    (877..=879).contains(&p.kind)
        && owner.channel
        && owner.item_animation < owner.item_animation_max / 3
}

// ---------------------------------------------------------------------------
// The sub-shot arms. The spear's spawns ride their own aiStyles; these small
// arms keep them from sitting inert in the dispatch's `_ => {}`.
// ---------------------------------------------------------------------------

/// `AI()`'s aiStyle-30 default arm (`Projectile.cs:27088-27097`) — the
/// MushroomSpear's spore (131): `velocity *= 0.8`, `rotation += 0.2`,
/// `alpha += 4`, kill at `alpha >= 255`. The 907/335 type arms are other
/// kinds (unrowed here). RNG-free.
pub(crate) fn ai_spore(p: &mut Projectile) {
    p.vel *= 0.8;
    p.rot += 0.2;
    p.alpha += 4;
    if p.alpha >= 255 {
        kill(p);
    }
}

/// `AI()`'s aiStyle-44 arm (`Projectile.cs:28229-28286`) for the spear's
/// riders: the ChlorophytePartisan's spore cloud (228, `:28232-28240`), the
/// ThunderSpear's bolt (732, `:28241-28258`) and — W4-g2 (d5 F6) — the
/// Partisan's orb (229, `:28259-28277`). The shared frame machine
/// (`:28278-28285`) advances `frame` every `num321` ticks (6 for 228/229,
/// 3 for 732), wrapping at `Main.projFrames`. The 732's `Next(5)` dust gate
/// (`:28249`) is RE-ARMED on the live pool (`trail_732`, the gate draw every
/// tick, the kill tick included — the C# spawns after `Kill()` on the same
/// tick); its light (`:28257`) is skipped and `rotation = velocity.ToRotation()`
/// (`:28256`) is pinned. The 229's four dust-157 spawns
/// (`Projectile.cs:28271-28276`, two `NextDouble` draws via
/// `NextVector2Square(-4, 4)` each) run through the live pool in C# order
/// (c1968).
pub(crate) fn ai_spear_subshot_44(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    world: &World,
) {
    let num321 = match p.kind {
        228 => {
            // `:28234-28239` — the fade: velocity * 0.96, alpha += 2, kill at
            // alpha > 200.
            p.vel *= 0.96;
            p.alpha += 2;
            if p.alpha > 200 {
                kill(p);
            }
            6
        }
        732 => {
            // `:28243-28257` — alpha += 12, kill at alpha > 255; the dust
            // gate draws between the kill and the rotation pin (the C#
            // order — the kill does not abort the arm); the light skipped.
            p.alpha += 12;
            if p.alpha > 255 {
                kill(p);
            }
            crate::proj_trail_dust::trail_732(
                p.pos,
                p.w as i32,
                p.h as i32,
                rng,
                dust,
                dust_ctx,
                world,
            );
            p.rot = p.vel.to_angle();
            3
        }
        229 => {
            // `:28261-28264` — the first-tick cue: `ai[0] == 0` and a clear
            // `CanHitLine(Center, 1, 1, Center + velocity * 10, 1, 1)` play
            // `SoundID.Item8` (the int overload — style 0). The cue rides
            // `wants_sound` (the S1-E-21h drain); the line test runs even
            // when the cue is declined — it is the C#'s `&&` order.
            if p.ai[0] == 0.0 {
                let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
                let ahead = center + p.vel * 10.0;
                if can_hit_line(
                    world, center.x, center.y, 1.0, 1.0, ahead.x, ahead.y, 1.0, 1.0,
                ) {
                    p.wants_sound = Some((2, 8, p.pos.x, p.pos.y, 0.0, 1.0));
                }
            }
            // `:28265-28270` — the age counter, then past 20 the gravity
            // `+0.3` and the X friction `*0.98`.
            p.ai[0] += 1.0;
            if p.ai[0] > 20.0 {
                p.vel.y += 0.3;
                p.vel.x *= 0.98;
            }
            // `Projectile.cs:28271-28276` — the 4× dust 157 loop:
            // `NewDustPerfect(Center + Main.rand.NextVector2Square(-4f, 4f),
            // 157, velocity * 0.25f, 0, default, 0.4f)` then `noGravity = true`
            // and `scale = 1.4f` on the returned slot. `NextVector2Square` is
            // TWO `NextDouble` draws (X then Y, `Utils.cs:1278-1281`) taken
            // BEFORE the pool's `NewDust` internals (C# argument order).
            let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            for _ in 0..4 {
                let jitter =
                    crate::projectile_trail_dust::next_vector2_square(rng, -4.0, 4.0);
                let idx = dust.new_dust_perfect(
                    &mut crate::projectile_trail_dust::DustDraw(&mut *rng),
                    dust_ctx,
                    world,
                    center + jitter,
                    157,
                    Some(p.vel * 0.25),
                    0,
                    tr_core::particles::Color::default(),
                    0.4,
                );
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.scale = 1.4;
            }
            6
        }
        _ => 6,
    };
    // `:28278-28285` — the frame machine.
    p.frame_counter += 1;
    if p.frame_counter >= num321 {
        p.frame_counter = 0;
        p.frame += 1;
        let frames = crate::projectile::proj_frames(p.kind) as i32;
        if p.frame >= frames {
            p.frame = 0;
        }
    }
}

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70893`) for the 344 tile
/// probe: `Main.tile` is `Tile[,]` (`Main.cs:1714`), so an out-of-range
/// index throws into the surrounding `try/catch` and returns `false`; only an
/// in-array solid tile (or a null in-array cell) is `true`.
/// `projectile::solid_tile` maps `None` (out of bounds) to solid for callers
/// that front it with `WorldGen.InWorld`; this probe has no such guard
/// (c1969), so bound the lookup here.
fn solid_tile_344(world: &World, x: i32, y: i32) -> bool {
    world.in_bounds(x, y) && crate::projectile::solid_tile(world, x, y)
}

/// `AI()`'s aiStyle-57 arm (`Projectile.cs:29233-29271`) — the NorthPoleSpear
/// (343): the 30-tick counter then the +0.25 gravity (cap 16) and
/// the 0.995 X friction, the rotation, the alpha-50 fade-in, and the
/// owner-gated 344 spawn cadence (`localAI[1]` = `Next(7)` first tick, then
/// `localAI[0]` counts to `8 + localAI[1]`, spawning 344 with damage * 0.7,
/// knockback * 0.55, `ai1 = Next(3)`). The two `Next` draws are
/// behaviour-feeding (the cadence + the 344 frame) — KEPT, in order.
pub(crate) fn ai_north_pole_spear(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    local_owner: u8,
) -> Vec<SpearSubShot> {
    let mut shots = Vec::new();
    p.ai[0] += 1.0;
    if p.ai[0] > 30.0 {
        p.ai[0] = 30.0;
        p.vel.y += 0.25;
        if p.vel.y > 16.0 {
            p.vel.y = 16.0;
        }
        p.vel.x *= 0.995;
    }
    p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    p.alpha -= 50;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    if p.owner == local_owner {
        if p.local_ai[1] == 0.0 {
            p.local_ai[1] = rng.next_range(0, 7) as f32;
        }
        p.local_ai[0] += 1.0;
        let mut num425 = 8;
        if p.local_ai[1] > 0.0 {
            num425 += p.local_ai[1] as i32;
        }
        if p.local_ai[0] >= num425 as f32 {
            p.local_ai[0] = 0.0;
            p.local_ai[1] = -1.0;
            let pc = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            // The 344's `ai1 = Next(3)` frame payload (`:29268`) — the C#'s
            // trailing draw, kept in order (after the cadence's Next(7)).
            let frame = rng.next_range(0, 3) as f32;
            shots.push(SpearSubShot {
                kind: 344,
                x: pc.x,
                y: pc.y,
                vx: 0.0,
                vy: 0.0,
                damage: (p.damage as f32 * 0.7) as i32,
                knock_back: p.knock_back * 0.55,
                time_left: None,
                ai1: frame,
            });
        }
    }
    shots
}

/// `AI_001`'s type-344 hook (`Projectile.cs:58026-58079`) — the NorthPole's
/// falling snowflake. The tile-kill probe (`:58028`), the localAI[1] counter
/// (`:58033-58047`: the >5 alpha-50 fade, the >=20 gravity/friction, the >=25 sibling-push
/// reset to 20), `frame = (int)ai[1]`. The sibling separation (`:58048-58078`)
/// scans the pool for same-kind neighbours within 60 px and pushes away —
/// `sibling_push` is that precomputed X push (the `minion_separation`
/// pattern; the pool computes it before the arm). The 344 is NOT on the
/// flag3 rest list (`:56908-57004`), so the flight counter runs; its rotation
/// tail is the `type != 344 && type != 498` exclusion (`:58713-58716`) — NO default
/// rotation. The ±16 clamp (`:58718-58734`) applies.
pub(crate) fn ai_north_pole_snowflake(
    p: &mut Projectile,
    world: &World,
    sibling_push: f32,
) {
    // The flight counter (`:57001-57004`, flag3 true for 344) runs BEFORE
    // the type hook in the C#; the hook reads no ai[0], so the order is
    // kept for fidelity.
    p.ai[0] += 1.0;
    // `Projectile.cs:58028` — the tile-kill probe: a solid tile under either
    // bottom corner of the next step kills. `WorldGen.SolidTile`
    // (`WorldGen.cs:70872-70893`) returns `false` for an out-of-range array
    // index (the `Tile[,]` lookup throws into the catch) and `true` only for
    // an in-array solid (or null) cell; `solid_tile_344` bounds the probe.
    let nx = p.pos.x;
    let ny = p.pos.y + p.vel.y;
    if solid_tile_344(world, (nx / 16.0) as i32, (ny / 16.0) as i32 + 1)
        || solid_tile_344(world, ((nx + p.w) / 16.0) as i32, (ny / 16.0) as i32 + 1)
    {
        kill(p);
        return;
    }
    // `:58033-58041` — the counter and the fade.
    p.local_ai[1] += 1.0;
    if p.local_ai[1] > 5.0 {
        p.alpha -= 50;
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    // `:58042` — frame = (int)ai[1].
    p.frame = p.ai[1] as i32;
    // `:58043-58047` — the gravity/friction from tick 20.
    if p.local_ai[1] >= 20.0 {
        p.vel.y += 0.15;
        p.vel.x *= 0.96;
    }
    // `:58048-58078` — the sibling push at tick 25 (reset to 20). The pool
    // precomputed the X push (`sibling_push`); the C# adds `vector40 * 0.25`
    // where vector40.Y = 0 and vector40.X falls back to 1 when zero. The whole
    // block is gated on `num212 > 0f` (`:58068`): at least one same-kind
    // sibling within 60 px. `snowflake_sibling_push` returns `f32::NAN` when
    // the scan found none, so the `0 -> 1` fallback only fires for a real
    // cancellation (C#), never for an isolated flake.
    if p.local_ai[1] >= 25.0 {
        p.local_ai[1] = 20.0;
        if !sibling_push.is_nan() {
            let mut push_x = sibling_push;
            if push_x == 0.0 {
                push_x = 1.0;
            }
            p.vel.x += push_x * 0.25;
        }
    }
    // The 344 has its OWN gravity-chain arm (`:58026`, the block above), so
    // the generic `ai[0] >= 15` arm (`:58533`, nested in the `:58151` else)
    // does NOT apply — the counter (incremented at the head) adds no extra
    // gravity.
    // `:58713-58716` — the 344/498 rotation exclusion: NO default rotation.
    // `:58718-58734` — the ±16 Y clamp (flag8 true, flag4 false).
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
}

/// The 344 sibling-separation X push (`Projectile.cs:58048-58078`): for each
/// active same-kind projectile within 60 px, accumulate
/// `-Sign(dx) * Remap(dist, 0, 60, 1, 0)`. The pool calls this with the slot
/// array before the snowflake arm (the `minion_separation` borrow pattern).
/// Returns `f32::NAN` when the scan found NO sibling (`num212 == 0`), which is
/// the C# `if (num212 > 0f)` gate (`:58068`); the caller forwards that fact
/// through the single f32 slot.
pub(crate) fn snowflake_sibling_push(all: &[Projectile], me: usize) -> f32 {
    let p = &all[me];
    let mut push = 0.0f32;
    let mut count = 0u32;
    for (m, other) in all.iter().enumerate() {
        if m == me || !other.active || other.kind != p.kind {
            continue;
        }
        let d = other.pos - p.pos;
        let dist = d.length();
        if dist > 60.0 {
            continue;
        }
        // `num212++` (`:58062`).
        count += 1;
        let t = get_lerp_value(0.0, 60.0, dist);
        // Remap(dist, 0, 60, 1, 0) = 1 - t.
        let weight = 1.0 - t;
        // `-Math.Sign(vector30.X)` (`:58064`) — the float overload yields 0 at
        // 0 (`csign`), unlike `f32::signum` (0.0 -> +1.0), so a perfectly
        // aligned sibling contributes nothing; the `0 -> 1` fallback below is
        // what supplies the push after a full cancel (`:58072-58075`).
        push += -crate::projectile::csign(d.x) * weight;
    }
    if count == 0 {
        // `if (num212 > 0f)` fails: no push at all (not a zero push).
        f32::NAN
    } else {
        push
    }
}

// ---------------------------------------------------------------------------
// Witness tests — WRITTEN NOT RUN (code-only mode).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{ProjectilePool, proj_data};

    /// A recording `DropRng` — the draw log pins the C#'s `Main.rand` order
    /// (the `projectile_ai_frostmoon` precedent).
    #[derive(Default)]
    struct RecordRng {
        draws: Vec<String>,
    }
    impl DropRng for RecordRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push(format!("range({min},{max})"));
            min
        }
        fn next_float(&mut self) -> f32 {
            self.draws.push("float".into());
            0.5
        }
        fn next_double(&mut self) -> f64 {
            self.draws.push("double".into());
            0.5
        }
    }

    /// A scripted `DropRng` logging every draw; rolls are consumed in order
    /// (an exhausted script returns `min`, so a `== 0` gate passes).
    struct ScriptedRng {
        rolls: Vec<i32>,
        draws: Vec<String>,
    }
    impl ScriptedRng {
        fn new(rolls: &[i32]) -> Self {
            Self { rolls: rolls.to_vec(), draws: Vec::new() }
        }
    }
    impl DropRng for ScriptedRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push(format!("range({min},{max})"));
            if self.rolls.is_empty() {
                min
            } else {
                self.rolls.remove(0)
            }
        }
        fn next_float(&mut self) -> f32 {
            self.draws.push("float".into());
            0.5
        }
        fn next_double(&mut self) -> f64 {
            self.draws.push("double".into());
            0.5
        }
    }

    /// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`).
    fn dust6(w: i32, h: i32) -> Vec<String> {
        vec![
            format!("range(0,{})", w.max(5) - 4),
            format!("range(0,{})", h.max(5) - 4),
            "range(-20,21)".into(),
            "range(-20,21)".into(),
            "range(0,3)".into(),
            "range(-20,21)".into(),
        ]
    }

    fn owner_at(anchor: Vec2, anim: i32, anim_max: i32) -> SpearOwner {
        SpearOwner {
            anchor,
            direction: 1,
            item_animation: anim,
            item_animation_max: anim_max,
            channel: false,
            melee_speed: 1.0,
            wet: false,
            player_vel: Vec2::ZERO,
            player_pos: anchor - Vec2::new(10.0, 21.0),
            player_w: 20.0,
            player_h: 42.0,
            local_owner: 0,
        }
    }

    fn spear(kind: u16, vel: Vec2) -> Projectile {
        let d = proj_data(kind).unwrap();
        Projectile {
            active: true,
            kind,
            owner: 0,
            vel,
            damage: 30,
            knock_back: 6.0,
            w: d.w,
            h: d.h,
            tile_collide: false,
            ..Default::default()
        }
    }

    /// The 21 rows carry the C# `DefaultToSpear` + per-type `SetDefaults`
    /// (`Projectile.cs:10776-10786` + the cited type arms).
    #[test]
    fn the_spear_rows_are_verbatim() {
        // (kind, w, h, scale, alpha) — the box is the POST-scale C# value:
        // `SetDefaults`' tail `width = (int)((float)width * scale)` /
        // `height = ...` (`Projectile.cs:10727-10728`) is folded into each
        // row of the `projectile/data.rs` spear arm (a07-spear-01-2), so the
        // pair here is `((w * scale) as i32 as f32, (h * scale) as i32 as f32)`.
        let cases: [(u16, f32, f32, f32, i32); 21] = [
            (46, 22.0, 22.0, 1.1, 0),
            (47, 19.0, 19.0, 1.1, 0),
            (49, 21.0, 21.0, 1.2, 0),
            (64, 22.0, 22.0, 1.25, 0),
            (66, 22.0, 22.0, 1.27, 0),
            (97, 19.0, 19.0, 1.1, 0),
            (105, 23.0, 23.0, 1.3, 0),
            (130, 26.0, 26.0, 1.2, 0),
            (153, 19.0, 19.0, 1.1, 0),
            (212, 20.0, 20.0, 1.12, 0),
            (215, 22.0, 22.0, 1.27, 0),
            (218, 23.0, 23.0, 1.28, 0),
            (222, 23.0, 23.0, 1.3, 0),
            (342, 24.0, 2.0, 1.1, 0),
            (367, 19.0, 19.0, 1.1, 0),
            (368, 18.0, 18.0, 1.0, 0),
            (730, 18.0, 18.0, 1.0, 0),
            (877, 25.0, 25.0, 1.0, 255),
            (878, 25.0, 25.0, 1.0, 255),
            (879, 25.0, 25.0, 1.0, 255),
            (1103, 21.0, 21.0, 1.2, 90),
        ];
        for (kind, w, h, scale, alpha) in cases {
            let d = proj_data(kind).unwrap_or_else(|| panic!("kind {kind} rowed"));
            assert_eq!((d.w, d.h), (w, h), "kind {kind} box");
            assert_eq!(d.ai_style, 19, "kind {kind} aiStyle 19");
            assert_eq!(d.penetrate, -1, "kind {kind} penetrate -1");
            assert!(!d.tile_collide, "kind {kind} tileCollide false");
            assert_eq!(d.scale, scale, "kind {kind} scale");
            assert_eq!(d.alpha, alpha, "kind {kind} alpha");
            assert_eq!(d.time_left, 3600, "kind {kind} stock life");
        }
    }

    /// The offset curve (`:47008`) at the extension peak and the retract
    /// floor for the Spear (49): num6=4, num7=0.85, num8=1.1.
    #[test]
    fn the_spear_offset_extends_then_retracts() {
        // itemAnimationMax = 30 → third = 10. At anim = 30 (full extension):
        // num4 = min(30,10) = 10, num5 = 20 → 4 + 0.85*((30-10)-20) - 1.1*(10-10)
        // = 4 + 0 - 0 = 4. At anim = 10 (the peak reach): num4 = 10, num5 = 0
        // → 4 + 0.85*(20-0) - 0 = 4 + 17 = 21. At anim = 0 (full retract):
        // num4 = 0, num5 = 0 → 4 + 0.85*20 - 1.1*10 = 4 + 17 - 11 = 10.
        assert_eq!(spear_offset(49, 30, 30), 4.0);
        assert_eq!(spear_offset(49, 10, 30), 21.0);
        assert_eq!(spear_offset(49, 0, 30), 10.0);
        // The lance (877): num6=28, num7=num8=0.4. At anim=24,max=24,third=8:
        // num4=8,num5=16 → 28 + 0.4*((24-8)-16) - 0.4*(8-8) = 28.
        assert_eq!(spear_offset(877, 24, 24), 28.0);
    }

    /// The extension hitbox (`:47011-47050`) exists only in the extension
    /// phase and only for 46/105/153.
    #[test]
    fn the_extension_hitbox_gates_on_phase_and_kind() {
        let mut p = spear(46, Vec2::new(6.0, 0.0));
        p.pos = Vec2::new(100.0, 100.0);
        // anim = 30, max = 30 → third = 10, anim >= 10 → extension. t =
        // Remap(30, 30, 10, 0, 1) = 0 → reach = 10, width = 10.
        let o = owner_at(Vec2::new(110.0, 110.0), 30, 30);
        let b = spear_extension_hitbox(&p, &o).unwrap();
        assert_eq!((b.w, b.h), (10, 10));
        // anim = 5 < 10 → retract → None.
        let o2 = owner_at(Vec2::new(110.0, 110.0), 5, 30);
        assert!(spear_extension_hitbox(&p, &o2).is_none());
        // The Spear (49) has no extension box (default → false).
        let p49 = spear(49, Vec2::new(6.0, 0.0));
        assert!(spear_extension_hitbox(&p49, &o).is_none());
        // At anim = 10 (t = 1): reach = 10 + 50*1*1 = 60, width = 10 + 15 = 25.
        let o3 = owner_at(Vec2::new(110.0, 110.0), 10, 30);
        let b3 = spear_extension_hitbox(&p, &o3).unwrap();
        assert_eq!((b3.w, b3.h), (25, 25));
    }

    /// The age counter kills at itemAnimationMax (`:46886-46895`); the lance
    /// holds while channelling.
    #[test]
    fn the_spear_dies_at_the_animation_end_unless_channelling() {
        let mut p = spear(49, Vec2::new(3.7, 0.0));
        let o = owner_at(Vec2::new(200.0, 200.0), 1, 30);
        let mut rng = RecordRng::default();
        // ai[0] = 29 → ++ = 30 >= 30 → kill.
        p.ai[0] = 29.0;
        ai_spears(&mut p, &tr_core::World::new("t".into(), 64, 64), &o, &mut rng);
        assert!(!p.active, "the spear expires at itemAnimationMax");
        // The lance (877) at the same age, channelling → holds.
        let mut lance = spear(877, Vec2::new(3.5, 0.0));
        lance.ai[0] = 29.0;
        let mut oc = owner_at(Vec2::new(200.0, 200.0), 1, 24);
        oc.channel = true;
        ai_spears(&mut lance, &tr_core::World::new("t".into(), 64, 64), &oc, &mut rng);
        assert!(lance.active, "the channelling lance holds");
        // Not channelling → dies.
        oc.channel = false;
        lance.ai[0] = 29.0;
        ai_spears(&mut lance, &tr_core::World::new("t".into(), 64, 64), &oc, &mut rng);
        assert!(!lance.active, "the released lance expires");
    }

    /// c1967 — `Projectile.cs:46811-46822`: 46 DarkLance's trailing dust:
    /// `Next(5) == 0` → dust 14 (six `NewDust` internals), then two
    /// unconditional dust 27. The gate draws on every tick either way.
    #[test]
    fn the_dark_lance_trailing_dust_draws_match_csharp() {
        let w = tr_core::World::new("t".into(), 64, 64);
        let o = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        // Gate passes (Next(5) → 0): 1 + 3×6 = 19 draws.
        let mut p = spear(46, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        let mut want = vec!["range(0,5)".to_string()];
        want.extend(dust6(22, 22)); // 22×22 box → Next(18) ×2
        want.extend(dust6(22, 22));
        want.extend(dust6(22, 22));
        assert_eq!(rng.draws, want, "46: Next(5) + 3 dust internals");
        // Gate fails (Next(5) → 1): only the two unconditional dusts.
        let mut p = spear(46, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[1]);
        ai_spears(&mut p, &w, &o, &mut rng);
        let mut want = vec!["range(0,5)".to_string()];
        want.extend(dust6(22, 22));
        want.extend(dust6(22, 22));
        assert_eq!(rng.draws, want, "46: gate fail → 13 draws");
    }

    /// c1967 — the remaining spear trailing blocks (`Projectile.cs:46823-
    /// 46885`): 730 two `Next(5)` gates, 105 `Next(3)`/`Next(4)`, 153
    /// unconditional dust 115, 342 `timeLeft % 2 == 0` dust 135 (+ its
    /// `Next(-10,6)` tweak, `Dust.cs:221-226`), 1103 `Next(3)` gate → dust 4,
    /// `NextFloat`, `Next(4)`.
    #[test]
    fn the_spear_trailing_dust_blocks_draw_in_csharp_order() {
        let w = tr_core::World::new("t".into(), 64, 64);
        let o = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        // 730 ThunderSpear (18×18): two Next(5) gates, both passing.
        let mut p = spear(730, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        let mut want = vec!["range(0,5)".to_string()];
        want.extend(dust6(18, 18));
        want.push("range(0,5)".to_string());
        want.extend(dust6(18, 18));
        assert_eq!(rng.draws, want, "730: two dust-226 gates");
        // 105 Gungnir (23×23): Next(3) dust 57, Next(4) dust 43.
        let mut p = spear(105, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        let mut want = vec!["range(0,3)".to_string()];
        want.extend(dust6(23, 23));
        want.push("range(0,4)".to_string());
        want.extend(dust6(23, 23));
        assert_eq!(rng.draws, want, "105: dust 57 then 43");
        // 153 RottedFork (19×19): unconditional dust 115.
        let mut p = spear(153, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        assert_eq!(rng.draws, dust6(19, 19), "153: unconditional dust 115");
        // 342 NorthPole (24×2): even timeLeft → dust 135 at the 44×22 box
        // (+ Next(-10,6) = 7 draws); odd → nothing.
        let mut p = spear(342, Vec2::new(4.0, 0.0));
        p.time_left = 100;
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        let mut want = dust6(44, 22);
        want.push("range(-10,6)".to_string());
        assert_eq!(rng.draws, want, "342: even tick, dust 135 + tweak");
        let mut p = spear(342, Vec2::new(4.0, 0.0));
        p.time_left = 101;
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        assert!(rng.draws.is_empty(), "342: odd tick draws nothing");
        // 1103 SlimeSpear (21×21): Next(3) gate → dust 4, NextFloat, Next(4).
        let mut p = spear(1103, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        let mut want = vec!["range(0,3)".to_string()];
        want.extend(dust6(21, 21));
        want.push("float".to_string());
        want.push("range(0,4)".to_string());
        assert_eq!(rng.draws, want, "1103: gate + dust 4 + NextFloat + Next(4)");
        let mut p = spear(1103, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[1]);
        ai_spears(&mut p, &w, &o, &mut rng);
        assert_eq!(rng.draws, vec!["range(0,3)".to_string()], "1103 gate fail");
    }

    /// c1967 — `Projectile.cs:46772-46809`: the 878/879 speed trail. Gate:
    /// `player.velocity.Length() > 6 && Dot(SafeNormalize(vel, UnitX*d),
    /// SafeNormalize(playerVel, UnitX*d)) > 0.8`; num10 = 8/5/2 at 6/7/8
    /// px/tick; `Next(num10 + 3)` → dust 14|43, `Next(num10)` → two dust
    /// 27|57. 877 is NOT in the arm.
    #[test]
    fn the_lance_speed_trail_gates_and_draws_match_csharp() {
        let w = tr_core::World::new("t".into(), 64, 64);
        // Fast aligned player (10 px/tick): num9 > 8 → num10 = 2.
        let mut o = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        o.player_vel = Vec2::new(10.0, 0.0);
        let mut p = spear(878, Vec2::new(10.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        let mut want = vec!["range(0,5)".to_string()]; // Next(num10 + 3)
        want.extend(dust6(8, 8)); // dust 14 at the 8×8 box
        want.push("range(0,2)".to_string()); // Next(num10)
        want.extend(dust6(8, 8)); // dust 27
        want.extend(dust6(8, 8)); // dust 27
        assert_eq!(rng.draws, want, "878 fast: num10 = 2, dust 14/27");
        // 879 shares the shape, swapping the dust types 43/57 (same draws).
        let mut p = spear(879, Vec2::new(10.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        assert_eq!(rng.draws, want, "879: same draw shape");
        // 877 is excluded from the arm (zero draws).
        let mut p = spear(877, Vec2::new(10.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &o, &mut rng);
        assert!(rng.draws.is_empty(), "877 is not in the 878/879 arm");
        // Slow player (<= 6): zero draws.
        let mut slow = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        slow.player_vel = Vec2::new(6.0, 0.0);
        let mut p = spear(878, Vec2::new(10.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &slow, &mut rng);
        assert!(rng.draws.is_empty(), "num9 <= 6 fails the gate");
        // Misaligned velocity (dot <= 0.8): zero draws even when fast.
        let mut side = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        side.player_vel = Vec2::new(0.0, 10.0);
        let mut p = spear(878, Vec2::new(10.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &side, &mut rng);
        assert!(rng.draws.is_empty(), "num8 <= 0.8 fails the gate");
        // 7.5 px/tick: > 7, <= 8 → num10 = 5 (gates Next(8) / Next(5)).
        let mut mid = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        mid.player_vel = Vec2::new(7.5, 0.0);
        let mut p = spear(878, Vec2::new(7.5, 0.0));
        let mut rng = ScriptedRng::new(&[1, 1]);
        ai_spears(&mut p, &w, &mid, &mut rng);
        assert_eq!(
            rng.draws,
            vec!["range(0,8)".to_string(), "range(0,5)".to_string()],
            "num10 = 5 → Next(8) then Next(5)"
        );
    }

    /// The ObsidianSwordfish bone burst draws `Next(1,4)` then per bone
    /// float,float,float,`Next(3)`,`Next(30,150)` (`:46745-46760`).
    #[test]
    fn the_swordfish_burst_draws_in_order() {
        let mut p = spear(367, Vec2::new(4.0, 0.0));
        let o = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        let mut rng = RecordRng::default();
        let shots = ai_spears(&mut p, &tr_core::World::new("t".into(), 64, 64), &o, &mut rng);
        // RecordRng.next_range returns min → count = 1 bone.
        assert_eq!(shots.len(), 1);
        assert_eq!(
            rng.draws,
            vec![
                "range(1,4)",
                "float",
                "float",
                "float",
                "range(0,3)",
                "range(30,150)",
            ],
            "the bone burst's draw order"
        );
        assert_eq!(shots[0].kind, 1107, "Next(3) returns 0 → 1107");
        assert_eq!(shots[0].time_left, Some(30));
        assert_eq!(shots[0].damage, 15, "30 * 0.5");
    }

    /// The MushroomSpear spore cadence (`:46713-46719`): localAI[0] in
    /// {0,4,8,...} spawns 131 at damage/3.
    #[test]
    fn the_mushroom_spear_spores_on_the_cadence() {
        let mut p = spear(130, Vec2::new(5.5, 0.0));
        let o = owner_at(Vec2::new(200.0, 200.0), 40, 40);
        let mut rng = RecordRng::default();
        let w = tr_core::World::new("t".into(), 64, 64);
        // localAI[0] = 0 → spawn.
        let shots = ai_spears(&mut p, &w, &o, &mut rng);
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].kind, 131);
        assert_eq!(shots[0].damage, 10, "30 / 3");
        assert_eq!(p.local_ai[0], 1.0);
        // localAI[0] = 1 → no spawn, but the counter still ticks.
        let shots = ai_spears(&mut p, &w, &o, &mut rng);
        assert!(shots.is_empty());
        assert_eq!(p.local_ai[0], 2.0);
        assert!(rng.draws.is_empty(), "the spore cadence is RNG-free");
    }

    /// The sub-shot arms: the spore (131, style 30) fades and kills at 255.
    #[test]
    fn the_spore_fades_and_kills() {
        let mut p = spear(130, Vec2::new(4.0, 0.0));
        p.kind = 131;
        p.alpha = 251;
        ai_spore(&mut p);
        assert_eq!(p.alpha, 255);
        assert!(!p.active, "alpha >= 255 kills");
        assert_eq!(p.vel, Vec2::new(3.2, 0.0), "velocity * 0.8");
    }

    /// The 344 snowflake's sibling push (`:58048-58078`): a neighbour to the
    /// right pushes left (negative X).
    #[test]
    fn the_snowflake_pushes_away_from_siblings() {
        let mut a = spear(342, Vec2::ZERO);
        a.kind = 344;
        a.pos = Vec2::new(100.0, 100.0);
        let mut b = a.clone();
        b.pos = Vec2::new(130.0, 100.0); // 30 px to the right, within 60.
        let all = vec![a, b];
        let push = snowflake_sibling_push(&all, 0);
        // dist = 30 → Remap(30,0,60,1,0) = 0.5; -Sign(+30)*0.5 = -0.5.
        assert!((push - (-0.5)).abs() < 1e-6, "push = {push}");
    }

    /// c1968 — `Projectile.cs:28271-28276` (1.4.6.2, aiStyle 44 type 229):
    /// the four dust-157 spawns per live tick. Each iteration draws
    /// `NextVector2Square(-4f, 4f)` (two `NextDouble`, X then Y) for the
    /// position, then `NewDustPerfect`'s `NewDust(..., 0, 0, ...)` six
    /// default-block draws (clamped 5×5 → `Next(1)`×2), then overwrites
    /// position/velocity and writes `noGravity = true`, `scale = 1.4f`.
    #[test]
    fn the_orb_dusts_four_times_with_next_vector2_square() {
        let w = tr_core::World::new("t".into(), 64, 64);
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(64.0 * 16.0, 64.0 * 16.0),
            max_dust_to_draw: 6000,
        };
        let mut dust = tr_core::particles::DustPool::new();
        let mut p = spear(229, Vec2::new(2.0, 0.0));
        p.pos = Vec2::new(190.0, 190.0);
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        let mut rng = ScriptedRng::new(&[]);
        ai_spear_subshot_44(&mut p, &mut rng, &mut dust, &ctx, &w);
        assert_eq!(p.ai[0], 1.0, "the age counter advanced");
        let mut want = Vec::new();
        for _ in 0..4 {
            want.push("double".to_string());
            want.push("double".to_string());
            want.extend(dust6(0, 0)); // NewDustPerfect forwards 0×0 → clamp 5
        }
        assert_eq!(rng.draws, want, "229: 4 × (2 double + 6 NewDust draws)");
        for i in 0..4 {
            let d = dust.slot(i);
            assert!(d.active, "dust slot {i} live");
            assert_eq!(d.dust_type, 157, "dust slot {i} type");
            assert_eq!(d.position, center, "dust slot {i} at Center (jitter 0)");
            assert_eq!(d.velocity, Vec2::new(0.5, 0.0), "velocity * 0.25");
            assert!(d.no_gravity, "noGravity set after the spawn");
            assert_eq!(d.scale, 1.4, "scale overwritten to 1.4");
        }
    }

    /// c1969 — `Projectile.cs:58028` (1.4.6.2): the 344 tile-kill probe
    /// calls `WorldGen.SolidTile` with no `InWorld` guard.
    /// `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`) returns `false` when
    /// the `Tile[,]` index is out of range (the try/catch) and `true` only
    /// for an in-array solid (or null) cell, so an out-of-world flake
    /// survives the probe; an in-world solid tile under the next step still
    /// kills.
    #[test]
    fn the_snowflake_tile_probe_is_false_out_of_bounds() {
        let mut w = tr_core::World::new("t".into(), 64, 64);
        // Out-of-bounds probes: negative Y (row -1) and X past the array.
        for pos in [Vec2::new(16.0, -32.0), Vec2::new(64.0 * 16.0 + 1.0, 16.0)] {
            let mut p = spear(343, Vec2::new(0.0, -1.0));
            p.pos = pos;
            ai_north_pole_snowflake(&mut p, &w, f32::NAN);
            assert!(p.active, "OOB probe is not solid ({pos:?})");
            assert_eq!(p.local_ai[1], 1.0, "the arm ran past the probe");
        }
        // In-array solid tile under the next step: pos (16,15), vel (0,1) →
        // ny 16 → row 16/16 + 1 = 2; x 16/16 = 1 → tile (1, 2).
        {
            let t = w.tile_mut(1, 2).unwrap();
            t.kind = 1; // Stone (TILE_SOLID)
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = spear(343, Vec2::new(0.0, 1.0));
        p.pos = Vec2::new(16.0, 15.0);
        ai_north_pole_snowflake(&mut p, &w, f32::NAN);
        assert!(!p.active, "an in-world solid tile kills the flake");
        assert_eq!(p.time_left, 0, "kill clears time_left");
    }

    /// The pool dispatch wires aiStyle 19 to the spear arm: one pool step
    /// with an owner snapshot runs `ai_spears` through the dispatcher and
    /// advances the age counter (`Projectile.cs:25738-25740` arm
    /// aiStyle == 19 -> `AI_019_Spears`, `:46886-46895` `ai[0]++` and the
    /// `itemAnimationMax` expiry). Without the snapshot the arm is skipped
    /// (the orphan guard). The coverage pin
    /// `s1_d_4c_every_rowed_style_has_exactly_one_live_arm` reads the source.
    #[test]
    fn the_spear_dispatches_through_the_pool() {
        let mut w = tr_core::World::new("t".into(), 64, 64);
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai(49, 200.0, 200.0, 3.7, 0.0, 8, 6.5, 0.0, 0.0)
            .unwrap();
        assert_eq!(proj_data(49).unwrap().ai_style, 19);
        pool.set_spear_owner(Some(owner_at(Vec2::new(200.0, 200.0), 20, 30)));
        let mut rng = RecordRng::default();
        pool.update(
            &mut w,
            &mut [],
            None,
            None,
            None,
            crate::projectile::YoyoInputs::default(),
            crate::projectile::FlailInputs::default(),
            &mut rng,
            0,
            true,
        );
        // The dispatched arm incremented ai[0] and set direction from the
        // snapshot (`:46683`, `:46886-46895`).
        assert!(pool.slots()[slot].active);
        assert_eq!(
            pool.slots()[slot].ai[0], 1.0,
            "ai_spears ran through the pool dispatch"
        );
        assert_eq!(pool.slots()[slot].direction, 1, "direction = player.direction");
        // Expiry through the dispatcher: ai[0] 29 -> 30 >= itemAnimationMax 30.
        pool.slots_mut()[slot].ai[0] = 29.0;
        pool.update(
            &mut w,
            &mut [],
            None,
            None,
            None,
            crate::projectile::YoyoInputs::default(),
            crate::projectile::FlailInputs::default(),
            &mut rng,
            0,
            true,
        );
        assert!(!pool.slots()[slot].active, "the spear expires at itemAnimationMax");
        // No owner snapshot → the dispatch's None-owner path skips the arm
        // (the orphan guard): ai[0] stays 0 and the slot holds.
        let mut orphan = ProjectilePool::new();
        let oslot = orphan
            .spawn_with_data_ai(49, 200.0, 200.0, 3.7, 0.0, 8, 6.5, 0.0, 0.0)
            .unwrap();
        orphan.update(
            &mut w,
            &mut [],
            None,
            None,
            None,
            crate::projectile::YoyoInputs::default(),
            crate::projectile::FlailInputs::default(),
            &mut rng,
            0,
            true,
        );
        assert!(orphan.slots()[oslot].active, "orphan slot holds");
        assert_eq!(orphan.slots()[oslot].ai[0], 0.0, "no owner snapshot → arm skipped");
    }

    /// c18560/c18566 — `Main.myPlayer` is the local slot, not literal 0: the
    /// spear sub-shots (`Projectile.cs:46714`) and the 343 flake (`:29252`)
    /// gate on `owner == local_owner`.
    #[test]
    fn the_spear_subshots_and_flake_gate_on_local_owner() {
        let w = tr_core::World::new("t".into(), 64, 64);
        let mut o = owner_at(Vec2::new(200.0, 200.0), 40, 40);
        o.local_owner = 2;
        // MushroomSpear 130 owned by the local slot 2 → 131 spawns.
        let mut p = spear(130, Vec2::new(5.5, 0.0));
        p.owner = 2;
        let mut rng = RecordRng::default();
        let shots = ai_spears(&mut p, &w, &o, &mut rng);
        assert_eq!(shots.len(), 1, "owner == local_owner spawns the 131");
        assert_eq!(shots[0].kind, 131);
        // Owned by slot 0 (a remote player here) → gated out.
        let mut p0 = spear(130, Vec2::new(5.5, 0.0));
        p0.owner = 0;
        let shots = ai_spears(&mut p0, &w, &o, &mut rng);
        assert!(shots.is_empty(), "slot 0 is not Main.myPlayer");
        // 343 flake: owner == local_owner draws Next(7) and counts.
        let mut f = spear(343, Vec2::new(1.0, 0.0));
        f.owner = 2;
        let mut frng = ScriptedRng::new(&[1, 0]);
        let shots = ai_north_pole_spear(&mut f, &mut frng, 2);
        assert!(shots.is_empty(), "tick 1 of cadence 9");
        assert_eq!(frng.draws, vec!["range(0,7)".to_string()]);
        // Owner 0 with local_owner 2: no draw and no spawn.
        let mut f0 = spear(343, Vec2::new(1.0, 0.0));
        let mut frng0 = ScriptedRng::new(&[]);
        let shots = ai_north_pole_spear(&mut f0, &mut frng0, 2);
        assert!(shots.is_empty());
        assert!(frng0.draws.is_empty(), "not the local owner → no Next(7)");
    }

    /// c18555-c18559 — `Projectile.cs:46706-46711`: the Trident's wet
    /// bubble gate `Main.rand.Next(2) == 0` guards
    /// `Dust.NewDust(player.position, player.width, player.height, 15, 0f,
    /// 0f, 100, default, 0.8f)`. A wet tick draws the gate; a passing gate
    /// also spends the six default-block draws (type 15 has no tweak); a dry
    /// tick draws nothing.
    #[test]
    fn the_trident_wet_gate_consumes_the_new_dust_draws_on_a_pass() {
        let w = tr_core::World::new("t".into(), 64, 64);
        let mut o = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        o.wet = true;
        let mut p = spear(47, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[0]);
        ai_spears(&mut p, &w, &o, &mut rng);
        let mut want = vec!["range(0,2)".to_string()];
        want.extend(dust6(20, 42));
        assert_eq!(rng.draws, want, "47 wet, gate pass: Next(2) + 6 internals");
        let mut p = spear(47, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[1]);
        ai_spears(&mut p, &w, &o, &mut rng);
        assert_eq!(rng.draws, vec!["range(0,2)".to_string()], "47 wet, gate fail");
        let mut d = o;
        d.wet = false;
        let mut p = spear(47, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears(&mut p, &w, &d, &mut rng);
        assert!(rng.draws.is_empty(), "47 dry: no gate, no dust");
    }

    /// c18554 — the live-dust form routes every trailing dust through
    /// `DustPool::new_dust`: the off-screen cull (`Dust.cs:102-108`) returns
    /// 6000 before any default draw, so no dust internals ride the stream.
    #[test]
    fn the_live_spear_dust_culls_off_screen_without_the_six_draws() {
        let w = tr_core::World::new("t".into(), 64, 64);
        let o = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        // On-screen, low pressure: gate + three dusts (3 × 6 = 18 draws).
        let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
        let mut p = spear(46, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
        assert_eq!(rng.draws.len(), 19, "46 on-screen pool path: 1 + 3×6 draws");
        assert!(dust.slot(0).active, "the live pool received the dust body");
        assert_eq!(dust.slot(0).dust_type, 14, "gate-pass dust 14 first");
        // Off-screen: the cull returns 6000 before the six default draws, so
        // only the Next(5) gate draw runs.
        let mut off = ctx;
        off.screen_position = Vec2::new(5000.0, 5000.0);
        let mut dust2 = tr_core::particles::DustPool::new();
        let mut p = spear(46, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[]);
        ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust2, &off);
        assert_eq!(rng.draws, vec!["range(0,5)".to_string()], "off-screen: gate only");
        assert!(!dust2.slot(0).active, "off-screen dust body culled");
    }

    /// A04-0158 — `Projectile.cs:46871`: the 1103 Slime Spear's trailing dust 4
    /// carries `new Color(78, 136, 255, 127)` (with alpha 84); the other spear
    /// dust sites keep the default `Color`.
    #[test]
    fn a04_0158_slime_spear_dust_carries_the_blue_colour() {
        let w = tr_core::World::new("t".into(), 64, 64);
        let o = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
        let mut p = spear(1103, Vec2::new(4.0, 0.0));
        let mut rng = ScriptedRng::new(&[0]);
        ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
        assert_eq!(
            rng.draws.len(),
            9,
            "1103: Next(3) gate + six default draws + NextFloat + Next(4)"
        );
        let d = dust.slot(0);
        assert!(d.active, "the Slime Spear dust 4 reached the pool");
        assert_eq!(d.dust_type, 4);
        assert_eq!(d.alpha, 84);
        assert_eq!(d.color, Color::new(78, 136, 255, 127));
        // 46 DarkLance keeps the default `Color` (`default(Color)` in C#).
        let (mut dust2, ctx2) = crate::projectile::scratch_dust(&w);
        let mut p2 = spear(46, Vec2::new(4.0, 0.0));
        let mut rng2 = ScriptedRng::new(&[]);
        ai_spears_dust(&mut p2, &w, &o, &mut rng2, &mut dust2, &ctx2);
        assert!(dust2.slot(0).active, "46 dust reached the pool");
        assert_eq!(
            dust2.slot(0).color,
            Color::default(),
            "46 dust keeps default Color"
        );
    }

    /// C0906 — `Projectile.cs:46710, 46803-46807, 46818-46821, 46828-46833,
    /// 46841-46848, 46854-46856, 46865-46866, 46872-46883`: the trailing-dust
    /// post-spawn writes (`noGravity`, velocity damping/boost, fadeIn,
    /// scale/velocity branches) land on the spawned slot.
    #[test]
    fn a5_c0906_spear_trailing_dust_post_writes() {
        let w = tr_core::World::new("t".into(), 64, 64);
        let o = owner_at(Vec2::new(200.0, 200.0), 20, 20);
        let close = |a: Vec2, b: Vec2| (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4;

        // 46 DarkLance: dust 27 #1 noGravity + velocity/2; #2 velocity/5.
        {
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut p = spear(46, Vec2::new(4.0, 0.0));
            let mut rng = ScriptedRng::new(&[]);
            ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
            assert!(dust.slot(1).no_gravity, "46 first dust27 noGravity");
            assert!(close(dust.slot(1).velocity, Vec2::new(0.9, -1.0)), "46 first /2: {:?}", dust.slot(1).velocity);
            assert!(!dust.slot(2).no_gravity, "46 second dust27 keeps gravity");
            assert!(close(dust.slot(2).velocity, Vec2::new(-0.4, -0.4)), "46 second /5: {:?}", dust.slot(2).velocity);
        }
        // 47 Trident wet bubble: velocity *= 0.1.
        {
            let mut ow = o;
            ow.wet = true;
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut p = spear(47, Vec2::new(4.0, 0.0));
            let mut rng = ScriptedRng::new(&[]);
            ai_spears_dust(&mut p, &w, &ow, &mut rng, &mut dust, &ctx);
            assert!(close(dust.slot(0).velocity, Vec2::new(-0.2, -0.2)), "47 *0.1: {:?}", dust.slot(0).velocity);
        }
        // 730 ThunderSpear: first dust 226 noGravity + *1.4; second Y -= 0.5.
        {
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut p = spear(730, Vec2::new(4.0, 0.0));
            let mut rng = ScriptedRng::new(&[]);
            ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
            assert!(dust.slot(0).no_gravity, "730 first dust226 noGravity");
            assert!(close(dust.slot(0).velocity, Vec2::new(-2.8, -2.8)), "730 first *1.4: {:?}", dust.slot(0).velocity);
            assert!(!dust.slot(1).no_gravity, "730 second dust226 keeps gravity");
            assert!(close(dust.slot(1).velocity, Vec2::new(-2.0, -2.5)), "730 second Y-0.5: {:?}", dust.slot(1).velocity);
        }
        // 105 Gungnir: 57 += vel*0.3 then *0.2; 43 += vel*0.5 then *0.5.
        {
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut p = spear(105, Vec2::new(4.0, 0.0));
            let mut rng = ScriptedRng::new(&[]);
            ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
            assert!(close(dust.slot(0).velocity, Vec2::new(0.0, -0.4)), "105 dust57: {:?}", dust.slot(0).velocity);
            assert!(close(dust.slot(1).velocity, Vec2::new(0.0, -1.0)), "105 dust43: {:?}", dust.slot(1).velocity);
        }
        // 153 RottedFork: noGravity, fadeIn 1.25, velocity *0.25.
        {
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut p = spear(153, Vec2::new(4.0, 0.0));
            let mut rng = ScriptedRng::new(&[]);
            ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
            let d = dust.slot(0);
            assert!(d.no_gravity, "153 noGravity");
            assert_eq!(d.fade_in, 1.25, "153 fadeIn 1.25");
            assert!(close(d.velocity, Vec2::new(-0.1, -0.5)), "153 *0.25: {:?}", d.velocity);
        }
        // 342 NorthPole: velocity *0.5 then += vel*0.25.
        {
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut p = spear(342, Vec2::new(4.0, 0.0));
            p.time_left = 100;
            let mut rng = ScriptedRng::new(&[]);
            ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
            assert!(close(dust.slot(0).velocity, Vec2::new(0.94, -0.5)), "342 *0.5 + vel*0.25: {:?}", dust.slot(0).velocity);
        }
        // 1103 SlimeSpear: Next(4) == 0 → *0.3, scale -= 0.5.
        {
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut p = spear(1103, Vec2::new(4.0, 0.0));
            let mut rng = ScriptedRng::new(&[]);
            ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
            let d = dust.slot(0);
            assert!(!d.no_gravity, "1103 else branch keeps gravity");
            assert!(close(d.velocity, Vec2::new(1.2, -0.6)), "1103 else *0.3: {:?}", d.velocity);
            assert!((d.scale - 0.65).abs() < 1e-4, "1103 else scale: {}", d.scale);
        }
        // 1103 SlimeSpear: Next(4) != 0 → *0.7, noGravity, scale += 0.2.
        {
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut p = spear(1103, Vec2::new(4.0, 0.0));
            // Draws: gate, 6 dust internals, then Next(4) = 2.
            let mut rng = ScriptedRng::new(&[0, 0, 0, -20, -20, 0, -20, 2]);
            ai_spears_dust(&mut p, &w, &o, &mut rng, &mut dust, &ctx);
            let d = dust.slot(0);
            assert!(d.no_gravity, "1103 if branch noGravity");
            assert!(close(d.velocity, Vec2::new(2.8, -1.4)), "1103 if *0.7: {:?}", d.velocity);
            assert!((d.scale - 1.35).abs() < 1e-4, "1103 if scale: {}", d.scale);
        }
        // 878/879 speed trail: first dust 27 noGravity + *0.25; second *0.25.
        {
            let (mut dust, ctx) = crate::projectile::scratch_dust(&w);
            let mut fast = o;
            fast.player_vel = Vec2::new(10.0, 0.0);
            let mut p = spear(878, Vec2::new(10.0, 0.0));
            let mut rng = ScriptedRng::new(&[]);
            ai_spears_dust(&mut p, &w, &fast, &mut rng, &mut dust, &ctx);
            assert!(!dust.slot(0).no_gravity, "878 dust14 no post write");
            assert!(dust.slot(1).no_gravity, "878 dust27 #1 noGravity");
            assert!(close(dust.slot(1).velocity, Vec2::new(0.75, -0.5)), "878 #1 *0.25: {:?}", dust.slot(1).velocity);
            assert!(!dust.slot(2).no_gravity, "878 dust27 #2 keeps gravity");
            assert!(close(dust.slot(2).velocity, Vec2::new(-0.5, -0.5)), "878 #2 *0.25: {:?}", dust.slot(2).velocity);
        }
    }
}
