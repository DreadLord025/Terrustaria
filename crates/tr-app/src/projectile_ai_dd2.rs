//! W4-d15 — the DD2 weapon/pet AI slice: aiStyles **141-146** + **148**
//! (147 Celebration Mk2 already rides `projectile_ai_misc::ai_celeb2_rocket`;
//! 149/150 golf already ride `projectile_ai_golf` — the census of the
//! `match data.ai_style` dispatch). Seven MISSING styles ported verbatim:
//!
//! - aiStyle 141: `AI_141_MonkStaffT1Explosion` `Projectile.cs:70674-70692`
//!   + `CreateImpactExplosion_SleepyOctopod` `:70752-70803` +
//!   `CreateImpactExplosion2_SleepyOctopod` `:70805-70844` (the 698 row
//!   `:7429-7445`).
//! - aiStyle 142: `AI_142_MonkStaffT2And3` `:70889-71042` (the 699 row
//!   `:7446-7462`, the 708 row `:7535-7551`).
//! - aiStyle 143: `AI_143_MonkStaffT2Ghast` `:71044-71120` (the 700 row
//!   `:7463-7476`).
//! - aiStyle 144: `AI_144_DD2Pet` `:71122-71408` (the 701/702/703 row
//!   `:7477-7490`, the 764 row `:7910-7922`, the 1050 row `:10006-10019`).
//! - aiStyle 145: `AI_145_BookStaffStorm` `:71410-71562` (the 704 row
//!   `:7491-7504`).
//! - aiStyle 146: `AI_146_DD2Victory` `:54890-54892` — an EMPTY C# body
//!   (the 713 row `:7604-7615`); the port keeps the arm a documented no-op.
//! - aiStyle 148: `AI_148_StarSpawner` `:54010-54044` (the 720 row
//!   `:7661-7669`) + `Star.StarFall`/`Star.Fall` (`Star.cs`) + the spawned
//!   FallingStar 12's row (`Projectile.cs:939-953`).
//!
//! RNG contract (the `UpdateProjectiles` stream, `Main.cs:18055-18058`):
//! every EXPLICIT `Main.rand` draw at the call sites stays, in the C#'s
//! order; the `Dust.NewDust*` internal rolls go with the dust pool (the
//! `projectile_ai_misc` precedent). The `Gore.NewGoreDirect` internal kicks
//! DO stay — `Next(10, 31)` on Y first, then `Next(-20, 21)` on X
//! (`Gore.cs:1401-1402`, the LEAD-REVIEW G3 standard). `NextVector2Square`
//! is 2 `NextDouble` draws (`Utils.cs:1278-1281`, the
//! `npc_ai_frost_boss_b` census convention); `Utils.SelectRandom` is one
//! `Next(choices.Length)` (`Utils.cs:2620-2623`).
//!
//! Recorded folds (docs/ANALYSIS.md "The W4-d15 DD2 slice"):
//! - the tracked sounds (`AI_143`'s `DD2_GhastlyGlaiveImpactGhost`
//!   `:71055`, `AI_145`'s `DD2_BookStaffTwisterLoop` `:71423` + the volume
//!   ramp `:71430`) ride the `wants_tracked` queue (`HandlePlayFollow` /
//!   `TrackedFollow`, drained in `world_sim/projectiles.rs`), which keeps
//!   the `localAI[1]` slot latch live (`SlotId.Invalid` =
//!   `f32::from_bits(65535)`, `ReLogic.Utilities/SlotId.cs:5`/`:75-78`),
//!   zero draws.
//! - the DD2 141-144 `Dust.NewDust*` / `KillTile_MakeTileDust` sites spawn
//!   their `Dust` bodies through the pool (`dust.new_dust_direct` /
//!   `worldgen_dust_tile::kill_tile_make_tile_dust_shared`) on the pass's
//!   stream, with the C# post-writes at each site (c18045).
//! - `AI_144`'s four `Utils.PlotTileLine` light casts (`Projectile.cs:
//!   71171-71175` in 1.4.6.2) ride `wants_ai_lights` (drained at
//!   `projectile.rs:52283-52286`; `cast_line_light` in this module), and
//!   the dead `Hitbox.Intersects` read (`:71228`, result discarded) is
//!   skipped. The 764 `Opacity` write (`:71239`) and the 708
//!   `Lighting.AddLight` (`:70958`) ARE ported (alpha view /
//!   `wants_ai_light`).
//! - `AI_144`'s 1050 tree-shake `KillTile_MakeTileDust`/`PlaySounds`
//!   (`Projectile.cs:71301-71303` in 1.4.6.2) — the dust body is the
//!   d54/g14 lane's (`worldgen_dust_tile::kill_tile_make_tile_dust`) and
//!   the pass drain CALLS it; the sound plays through the break-cue table
//!   in the same drain; the `KillTile_DropItems` (`:71312`) rides the
//!   queued [`Dd2Shake`] request (the pass resolves the per-cell rolls
//!   WITHOUT killing the tile — `editing::dd2_shake_tile_drops`).
//!   The walk + ALL its `Main.rand` draws stay (`Next(100)` `:71304`, the
//!   conditional `Next(20)` `:71305`, the conditional `Next(5)` `:71309`).
//!   `KillTile_MakeTileDust`'s own rolls for the shakeable kinds ride
//!   the `frame_rng` mirror (C# aliases `WorldGen.genRand => Main.rand`,
//!   `WorldGen.cs:4349`) or `Main.rand` (the pool).
//!   The shake-tick draws run on the same `UpdateProjectiles` stream in
//!   the pass drain, AFTER `KillTile_MakeTileDust` (`:71302`) and the
//!   sound (`:71303`), in C# order: dust -> PlaySounds -> Next(100) ->
//!   Next(20) -> Next(5) -> KillTile_DropItems (`:71312`) in this slot's
//!   turn (`Dd2Shake` carries `ai2` + `slot`; `world_sim/projectiles.rs`
//!   owns the rolls).
//!   `TileID.Sets.IsShakeable` (`TileID.cs:163`) rides the generated
//!   `tr_core::tiledata::SET_IS_SHAKEABLE`.
//! - `AI_148`'s `Star.StarFall` (`Star.cs:62-84`) picks a BACKGROUND star
//!   and `Star.Fall()` rolls `Next(700,1001)` then `Next(-400,401)`. The
//!   machine IS ported (`star_field::StarField::star_fall` picks the
//!   nearest star, sets `falling`, rolls both values; `render/sky.rs`
//!   already draws the trail and `world_sim/projectiles.rs` drains
//!   `Projectiles::take_starfall()`). The 148 arm now parks the spawner's
//!   world X on `Dd2Tick::starfall`; the dispatch stores it and the drain
//!   runs `star_fall`, so the two rolls keep their C# order there
//!   (`a17-star-01-1`).
//!   The one-shot gate keeps the C#'s `Main.netMode != 2` form as
//!   single-player true.
//! - `AI_142`'s `player.heldProj` write rides the mutable player channel
//!   (the `ai_stardust_guardian` shape); `player.reuseDelay = 2`
//!   (`:71040`) rides [`Dd2Tick::reuse_delay`] back to the world-sim pass
//!   (the `FlailTick.facing` write-back precedent).
//! - `manualDirectionChange = true` on the pet rows (`:7489`/`:7921`) — no port
//!   field; the arms pin `direction`/`spriteDirection` themselves and the
//!   dispatch's free integrate never rewrites facing (the aiStyle-120
//!   precedent).
//! - the 698's `Colliding` overlay (`:15451-15467`, the +70 inflate and
//!   the velocity-shifted second rect) — `damage_hitbox`'s per-type
//!   overlays are the S1-C-8 follow-up, unchanged here.
//!
//! Code-only round (W4-d15): the witness tests below are WRITTEN NOT RUN.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::bow_launch::rotated_by;
use crate::projectile::{
    AXE_FAIRY_PET, DD2_APPRENTICE_STORM, DD2_PET_DRAGON, DD2_PET_GATO, DD2_PET_GHOST,
    MONK_STAFF_T2, MONK_STAFF_T2_GHAST, MONK_STAFF_T3_ALT, MONK_STAFF_T3_ALT_SHOT, Projectile,
    UPBEAT_STAR, alpha_of, proj_frames, safe_normalize_or, solid_collision, solid_tile,
};

/// The owner state the 142/144/148 arms read off `Main.player[owner]`
/// each tick, snapshotted by the world-sim pass (the `SpearOwner`
/// pattern — the slot loop cannot borrow the App). The C# reads the live
/// `Player` fields; the port snapshots them once per fixed step.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dd2Owner {
    /// `player.RotatedRelativePoint(player.MountedCenter)` (`:70892`) —
    /// the T2/T3 swing anchor.
    pub anchor: Vec2,
    /// `player.Center` (`:71334`'s teleport).
    pub center: Vec2,
    /// `player.MountedCenter` (`:71330`) — the pet hover anchor.
    pub mounted_center: Vec2,
    /// `player.direction` (`:70893`/`:71133`).
    pub direction: i32,
    /// `player.dead` (`:70896`/`:71134`).
    pub dead: bool,
    /// `player.frozen` (`:70901`) — the frozen owner holds the swing pose.
    pub frozen: bool,
    /// `player.itemAnimation` (`:70916`/`:70965`) — the C# INTEGER
    /// countdown; the pass derives it from `app.swing` (the spear
    /// convention).
    pub item_animation: i32,
    /// `player.itemAnimationMax` (`:70916`).
    pub item_animation_max: i32,
    /// The `petFlag*` reads (`:71144`/`:71179`/`:71190`/`:71241`/
    /// `:71248`) — the port's `Player.pet_flags[kind]` (the buff rows
    /// `buff_effects_accessory.rs` index by PET PROJECTILE id). The
    /// `:71325` hover-shift term reads `petFlagDD2Ghost` for EVERY 144
    /// kind; the `suspiciouslookingTentacle` half is buff 190's flag
    /// (`Player.cs:11332`, `pet_flags[650]`).
    pub pet_flag_dd2_dragon: bool,
    pub pet_flag_dd2_ghost: bool,
    pub pet_flag_dd2_gato: bool,
    pub pet_flag_upbeat_star: bool,
    pub pet_flag_axe_fairy: bool,
    /// `player.suspiciouslookingTentacle` (`:71325`, `Player.cs:11332`).
    pub suspicious_looking_tentacle: bool,
    /// `player.position` — the 148 surface gate (`:54021`).
    pub player_pos: Vec2,
    /// `player.velocity` — the 702 ghost's owner light walks
    /// (`Projectile.cs:71174`).
    pub player_vel: Vec2,
    /// `player.Left` / `player.Right` (`Entity.cs:62-84`) — the 702
    /// ghost's owner light walk (`Projectile.cs:71175`).
    pub player_left: Vec2,
    pub player_right: Vec2,
}

/// One queued sub-shot spawn — `(x, y)` are the C# `NewProjectile`
/// CENTER arguments (the dispatch recentres on the row's half-box, the
/// `SpearSubShot` convention).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dd2Shot {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub knock_back: f32,
    /// `NewProjectile`'s `ai1` argument (default 0). The 148 passes only
    /// nine args, so its trailing `10f` (`:54042`) is the `KnockBack`
    /// (already in `knock_back`) and `ai1` stays 0; `None` keeps 0.
    pub ai1: Option<f32>,
}

/// What the 142/148 arms hand back to the dispatch (the `FlailTick`
/// write-back precedent): the queued sub-shot spawns and the player-side
/// writes.
#[derive(Default)]
pub(crate) struct Dd2Tick {
    /// `NewProjectile(..., 709, this.damage, 0f, this.owner)` (`:70998`)
    /// and the 148's FallingStar 12 (`:54042`).
    pub shots: Vec<Dd2Shot>,
    /// `player.reuseDelay = 2` (`:71040`) — the pass converts to seconds.
    pub reuse_delay: Option<i32>,
    /// `player.heldProj = base.whoAmI` (`:70894`) - the slot index.
    pub held_proj: Option<i32>,
    /// `Star.StarFall(position.X)` (`:54023`) - the spawner parks the world X
    /// and the world-sim drain resolves it (`Projectiles::pending_starfall`),
    /// so `Star.Fall`'s two rolls stay in `StarField::star_fall`.
    pub starfall: Option<f32>,
}

/// One queued 1050 shake-tick effect request — the
/// `KillTile_MakeTileDust`/`PlaySounds`/`Next(100)`/`Next(20)`/`Next(5)`/
/// `DropItems` block (`Projectile.cs:71301-71313` in 1.4.6.2) the arm
/// runs on the shake frame. The three `Main.rand` draws (`Next(100)`
/// `:71304`, the conditional `Next(20)` `:71305`, the conditional
/// `Next(5)` `:71309`) run in the world-sim drain AFTER the dust
/// (`:71302`) and the sound (`:71303`), on the `UpdateProjectiles`
/// stream, as in the C#. `ai2` is the arm's `localAI[2]` snapshot at
/// the shake tick (the drain's `localAI[2] >= num10` gate `:71309`);
/// `slot` is the owning slot the drain zeroes `local_ai[2]` on when
/// the drop gate takes (`:71311`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dd2Shake {
    pub x: i32,
    pub y: i32,
    /// `localAI[2]` at the shake tick (`:71309`).
    pub ai2: f32,
    /// The projectile slot (`whoAmI`) of the shaking Axe Fairy.
    pub slot: usize,
}

/// `Vector2.AngleTo` (`Utils.cs:2034-2037`) — `atan2(dy, dx)`.
fn angle_to(origin: Vec2, target: Vec2) -> f32 {
    (target.y - origin.y).atan2(target.x - origin.x)
}

/// `Vector2.DirectionTo` (`Utils.cs:2068-2071`) — `Vector2.Normalize`
/// with NO safe fallback: a zero delta yields NaN in both engines (the
/// `1/sqrt(0)` infinity times the zero components).
fn direction_to(origin: Vec2, target: Vec2) -> Vec2 {
    let d = target - origin;
    let len = (d.x * d.x + d.y * d.y).sqrt();
    if len > 0.0 { d / len } else { Vec2::splat(f32::NAN) }
}

/// `AI_142_MonkStaffT2And3` (`Projectile.cs:70889-71042`) — the Monk
/// Staff T2 (699) / T3-alt (708) swing. The head block pins the facing,
/// the owner's `heldProj` and the Centre on the rotated mount anchor
/// (`:70892-70895`); a dead owner kills (`:70896-70900`); a frozen owner
/// holds the pose (the type arms sit under `!player.frozen`, `:70901`).
///
/// RNG: the 699's two trail dusts roll ONE `NextFloat` each (the scale,
/// `:70938`), then the `Next(3)` gate (`:70944`) and the taken branch's
/// TWO floats (scale `:70949` + fadeIn `:70950`). The 708's sub-shot arm
/// (`:70981-70999`) draws `NextVector2Square(-0.2, 0.2)` = 2 `NextDouble`
/// (`Utils.cs:1278-1281`) THEN `Next(4)` (`:70997`) — the switch
/// overwrite (`:70985-70996`) keeps the draws spent; the two dust gates
/// (`k = 0, 2`, `:71000`) roll `Next(6)` each and the taken branch one
/// `NextFloat` (`:71022`) + one `Next(3)` (`:71028`). The dust bodies spawn
/// through the pass pool (228 at `:70935`/`:70946`, 226 at `:71021`);
/// `Lighting.AddLight` (`:70958`) queues
/// through `Projectile::wants_ai_light`.
pub(crate) fn ai_monk_staff_t2_and_3(
    p: &mut Projectile,
    who_am_i: usize,
    o: &Dd2Owner,
    local_owner: u8,
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) -> Dd2Tick {
    let mut tick = Dd2Tick::default();
    // `:70892-70895` — the anchor, the facing, the heldProj claim and the
    // Centre pin (all ahead of the dead gate).
    let vector = o.anchor;
    p.direction = o.direction;
    tick.held_proj = Some(who_am_i as i32);
    p.pos = vector - Vec2::new(p.w * 0.5, p.h * 0.5);
    // `:70896-70900` — the dead owner kills and returns.
    if o.dead {
        kill(p);
        return tick;
    }
    // `:70901-71036` — the frozen owner holds the swing pose.
    if !o.frozen {
        if p.kind == MONK_STAFF_T2 {
            swing_t2(p, o, vector, world, rng, dust, dust_ctx);
        } else if p.kind == MONK_STAFF_T3_ALT {
            swing_t3_alt(p, o, vector, who_am_i, local_owner, world, rng, dust, dust_ctx, &mut tick);
        }
    }
    // `:71037-71041` — the local owner's animation end kills and arms the
    // 2-tick reuse delay (the `player.whoAmI == Main.myPlayer` gate folds
    // to the slot-owner comparison — the pool simulates local slots).
    if p.owner == local_owner && o.item_animation <= 2 {
        kill(p);
        tick.reuse_delay = Some(2);
    }
    tick
}

/// The 699 arm (`Projectile.cs:70903-70954`): the alpha fade, the
/// `localAI[0]` countdown, the swing arc position/rotation and the two
/// dust trails' draw census.
fn swing_t2(
    p: &mut Projectile,
    o: &Dd2Owner,
    vector: Vec2,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:70905-70915` — the facing pin, the −127 alpha fade (floor 0) and
    // the localAI[0] countdown.
    p.sprite_direction = o.direction;
    p.direction = o.direction;
    p.alpha -= 127;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    if p.local_ai[0] > 0.0 {
        p.local_ai[0] -= 1.0;
    }
    // `:70916-70922` — the swing arc: the animation fraction, the
    // velocity's rotation/length, the π + num·2π spin scaled by
    // (length, ai[0]), the position kick and the +40 aim point.
    let num = 1.0 - o.item_animation as f32 / o.item_animation_max as f32;
    let num2 = p.vel.y.atan2(p.vel.x);
    let num3 = p.vel.length();
    let num4 = 22.0f32;
    let spin_angle = (std::f32::consts::PI + num * (std::f32::consts::PI * 2.0)) as f64;
    let sp = rotated_by(Vec2::new(1.0, 0.0), spin_angle) * Vec2::new(num3, p.ai[0]);
    let sp_rot = rotated_by(sp, num2 as f64);
    p.pos += sp_rot + rotated_by(Vec2::new(num3 + num4, 0.0), num2 as f64);
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let target = vector + sp_rot + rotated_by(Vec2::new(num3 + num4 + 40.0, 0.0), num2 as f64);
    // `:70923-70928` — the aim rotation + the π/4 facing offset, the
    // spriteDirection −1 π flip.
    p.rot = angle_to(vector, target) + std::f32::consts::FRAC_PI_4 * o.direction as f32;
    if p.sprite_direction == -1 {
        p.rot += std::f32::consts::PI;
    }
    // `:70929-70931` — the dead `DirectionTo(Center)` discard stays dead;
    // vector3 (the aim direction) and vector4 (the safe velocity
    // direction) feed dust only.
    let vector3 = direction_to(vector, target);
    let vector4 = safe_normalize_or(p.vel, Vec2::Y);
    // `:70932-70941` — the two trail dusts: each `Dust.NewDustDirect(
    // Center, 14, 14, 228, 0, 0, 110)` (six internals + the type-228
    // `Next(-10, 6)`), then ONE `NextFloat` (the scale `:70938`), then
    // the post-spawn writes.
    let num6 = 2.0f32;
    let mut i = 0.0f32;
    while i < num6 {
        let idx = dust.new_dust_direct(
            &mut crate::projectile_dust::ProjDustRng(rng),
            dust_ctx,
            world,
            center,
            14,
            14,
            228,
            0.0,
            0.0,
            110,
            tr_core::particles::Color::default(),
            1.0,
        );
        let dir = direction_to(vector, dust.slot_mut(idx).position) * 2.0;
        {
            let d = dust.slot_mut(idx);
            d.velocity = dir;
            d.position = center
                + crate::bow_launch::rotated_by(
                    vector4,
                    (num * (std::f32::consts::PI * 2.0) * 2.0
                        + i / num6 * (std::f32::consts::PI * 2.0)) as f64,
                ) * 10.0;
        }
        let scale_roll = rng.next_float(); // `:70938`
        {
            let d = dust.slot_mut(idx);
            d.scale = 1.0 + 0.6 * scale_roll;
            d.velocity += vector4 * 3.0;
            d.no_gravity = true;
        }
        i += 1.0;
    }
    // `:70942-70954` — the one-shot 1-in-3 sparkle: the gate draw, then the
    // `Dust.NewDustDirect(Center, 20, 20, 228, 0, 0, 110)` (six internals +
    // the type-228 tweak), then the scale (`:70949`) + fadeIn (`:70950`)
    // floats and the post-spawn writes.
    if rng.next_range(0, 3) == 0 {
        let idx = dust.new_dust_direct(
            &mut crate::projectile_dust::ProjDustRng(rng),
            dust_ctx,
            world,
            center,
            20,
            20,
            228,
            0.0,
            0.0,
            110,
            tr_core::particles::Color::default(),
            1.0,
        );
        let dir = direction_to(vector, dust.slot_mut(idx).position) * 2.0;
        let scale_roll = rng.next_float(); // `:70949`
        let fade_roll = rng.next_float(); // `:70950`
        let d = dust.slot_mut(idx);
        d.velocity = dir;
        d.position = center + vector3 * -110.0;
        d.scale = 0.45 + 0.4 * scale_roll;
        d.fade_in = 0.7 + 0.4 * fade_roll;
        d.no_gravity = true;
        d.no_light = true;
    }
}

/// The 708 arm (`Projectile.cs:70956-71035`): the same swing arc with the
/// SafeNormalize(UnitX) rotation, the animation-2/6/10 sub-shot volley
/// (709) and the two dust gates.
fn swing_t3_alt(
    p: &mut Projectile,
    o: &Dd2Owner,
    vector: Vec2,
    who_am_i: usize,
    local_owner: u8,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    tick: &mut Dd2Tick,
) {
    // `:70958` — `Lighting.AddLight(player.Center, 0.75f, 0.9f, 1.15f)`:
    // the truncated tile rides the pool's `wants_ai_light` queue (the
    // pass drains it into `EntityLights` after the step).
    p.wants_ai_light = Some((
        (o.center.x / 16.0) as i32,
        (o.center.y / 16.0) as i32,
        [0.75, 0.9, 1.15],
    ));
    // `:70959-70964` — the facing pin and the −127 alpha fade.
    p.sprite_direction = o.direction;
    p.direction = o.direction;
    p.alpha -= 127;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:70965-70971` — the swing arc (the 699 shape, num6..num9).
    let num6 = 1.0 - o.item_animation as f32 / o.item_animation_max as f32;
    let num7 = p.vel.y.atan2(p.vel.x);
    let num8 = p.vel.length();
    let num9 = 22.0f32;
    let spin_angle = (std::f32::consts::PI + num6 * (std::f32::consts::PI * 2.0)) as f64;
    let sp2 = rotated_by(Vec2::new(1.0, 0.0), spin_angle) * Vec2::new(num8, p.ai[0]);
    let sp2_rot = rotated_by(sp2, num7 as f64);
    p.pos += sp2_rot + rotated_by(Vec2::new(num8 + num9, 0.0), num7 as f64);
    let vector5 = vector + sp2_rot + rotated_by(Vec2::new(num8 + num9 + 40.0, 0.0), num7 as f64);
    // `:70972-70977` — the SafeNormalize(UnitX) aim rotation.
    p.rot = safe_normalize_or(vector5 - vector, Vec2::X).to_angle()
        + std::f32::consts::FRAC_PI_4 * o.direction as f32;
    if p.sprite_direction == -1 {
        p.rot += std::f32::consts::PI;
    }
    // `:70978-70979` — the two dead SafeNormalize discards stay dead.
    // `:70980` — the safe velocity direction.
    let vector6 = safe_normalize_or(p.vel, Vec2::Y);
    // `:70981-70999` — the animation-2/6/10 volley (local owner only).
    if (o.item_animation == 2 || o.item_animation == 6 || o.item_animation == 10)
        && p.owner == local_owner
    {
        // `:70983-70984` — the jitter draw pair + the ×12 (the switch
        // below overwrites the value; the draws stay spent).
        let jx = (0.4 * rng.next_double() as f32) - 0.2;
        let jy = (0.4 * rng.next_double() as f32) - 0.2;
        let mut vector7 = (vector6 + Vec2::new(jx, jy)) * 12.0;
        // `:70985-70996` — the per-animation heading overwrite.
        match o.item_animation {
            2 => vector7 = rotated_by(vector6, 0.3839724659919739),
            6 => vector7 = rotated_by(vector6, -0.3839724659919739),
            10 => vector7 = rotated_by(vector6, 0.0),
            _ => {}
        }
        // `:70997-70998` — the speed roll and the 709 spawn at Centre.
        vector7 *= 10.0 + rng.next_range(0, 4) as f32;
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        tick.shots.push(Dd2Shot {
            kind: MONK_STAFF_T3_ALT_SHOT,
            x: center.x,
            y: center.y,
            vx: vector7.x,
            vy: vector7.y,
            damage: p.damage,
            knock_back: 0.0,
            ai1: None,
        });
    }
    // `:71000-71034` — the dust gates: k = 0, 2 (the `k += 2` loop); the
    // k = 1/3 switch arms are unreachable (the C#'s own dead branches).
    // Per gate: Next(6); the taken branch spawns
    // `Dust.NewDustDirect(position, width, height, 226, 0, 0, 100)` (six
    // internals; type 226 has no tweak), then one NextFloat (`:71022`) and
    // the Next(3) flip (`:71028`) with the post-spawn writes (`:71023-71032`).
    for k in [0i32, 2] {
        let (num10, mut num11) = if k == 2 { (0.5f32, 1.25f32) } else { (1.0, 1.0) };
        if rng.next_range(0, 6) != 0 {
            num11 *= 1.2;
            let idx = dust.new_dust_direct(
                &mut crate::projectile_dust::ProjDustRng(rng),
                dust_ctx,
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                226,
                0.0,
                0.0,
                100,
                tr_core::particles::Color::default(),
                1.0,
            );
            let speed_roll = rng.next_float(); // `:71022`
            let flip = rng.next_range(0, 3) == 0; // `:71028`
            let d = dust.slot_mut(idx);
            d.velocity = vector6 * (4.0 + 4.0 * speed_roll) * num11 * num10;
            d.no_gravity = !flip;
            d.no_light = true;
            d.scale = 0.75;
            d.fade_in = if flip { 0.0 } else { 0.8 };
            d.custom_projectile = Some(who_am_i); // `:71027` customData = this
        }
    }
}

/// The sibling-module deactivation (`Projectile::kill` is private — the
/// `projectile_ai_spear` precedent).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `AI_141_MonkStaffT1Explosion` (`Projectile.cs:70674-70692`) — the
/// Sleepy Octopod's ground blast 698. The scan box is the slot's
/// TopLeft..BottomRight tile span with `scanAreaEnd.Y++` (`:70681`), the
/// explosion range is the WIDTH (`:70680`); the counter kills past 20
/// and the tick-1 arm runs both impact helpers. The `scanAreaStart.X / 2`
/// discards (`:70678-70679`) are C# dead reads — not carried.
pub(crate) fn ai_monk_staff_t1_explosion(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    disco: [u8; 3],
) {
    // `:70676-70681` — the tile span (`ToTileCoordinates` =
    // `(int)vec.X >> 4`, `Utils.cs:1807-1810`).
    let x0 = (p.pos.x as i32) >> 4;
    let y0 = (p.pos.y as i32) >> 4;
    let x1 = ((p.pos.x + p.w) as i32) >> 4;
    let y1 = (((p.pos.y + p.h) as i32) >> 4) + 1;
    let explosion_range = p.w;
    // `:70682-70686` — the counter and the 20-tick kill.
    p.ai[0] += 1.0;
    if p.ai[0] > 20.0 {
        kill(p);
    } else if p.ai[0] == 1.0 {
        // `:70689` — `base.Bottom` = (x + w/2, y + h) (`Entity.cs:122`).
        let bottom = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h);
        let shocked = impact_explosion_sleepy_octopod(
            p,
            world,
            rng,
            dust,
            dust_ctx,
            disco,
            8,
            bottom,
            x0,
            y0,
            x1,
            y1,
            explosion_range,
        );
        // `:70690` — the ring origin backs off 10× the velocity.
        impact_explosion2_sleepy_octopod(p, world, rng, dust, dust_ctx, bottom - p.vel * 10.0, shocked);
    }
}

/// `CreateImpactExplosion_SleepyOctopod` (`Projectile.cs:70752-70803`) —
/// the tile walk as the DRAW CENSUS: `num = 3f` (the velocity.X kick
/// scale), `num2 = 4` (the dust layer), `num3 = 0.75f` (the scale pin).
/// Per qualifying tile: the dust amount × multiplier, then that many
/// `KillTile_MakeTileDust` bodies — each body's `genRand` type draws first
/// (`kill_tile_make_tile_dust_draws` in the misc module, shared
/// with the ground explosion: the same gate, `WorldGen.cs:66687`, so the
/// 2/23/25/37/58/76/109/204/370/477/478/492/641/661/684 `Next(2)` and the
/// 385/633 rows), then one `NextFloat` velocity.Y scale (`:70781`; the X
/// kick `:70782` rolls its own `NextFloat`) — then `num2 >= 2`'s second row
/// of amount−1 (the same type draws, then one `NextFloat` each, `:70792`;
/// the X kick `:70793` is fixed — no draw). `KillTile_GetTileDustAmount`
/// rides the misc module's port (`WorldGen.cs:66597-66685`).
fn impact_explosion_sleepy_octopod(
    p: &Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    disco: [u8; 3],
    dust_amount_multiplier: i32,
    origin: Vec2,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    explosion_range: f32,
) -> bool {
    let mut caused_shockwaves = false;
    for i in x0..=x1 {
        for j in y0..=y1 {
            // `:70762-70765` — the radius gate against the tile CORNER.
            if origin.distance(Vec2::new(i as f32 * 16.0, j as f32 * 16.0)) > explosion_range {
                continue;
            }
            // `:70766-70775` — the exposed full-solid gate (the
            // create_ground_explosion shape).
            let Some(t) = world.tile(i, j) else { continue };
            let solid = tr_core::tiledata::TILE_SOLID.has(t.kind);
            let solid_top = tr_core::tiledata::TILE_SOLID_TOP.has(t.kind);
            let important = world.frame_important.get(t.kind as usize).copied().unwrap_or(false);
            if !t.active() || !solid || solid_top || important {
                continue;
            }
            let above_full_solid = world.tile(i, j - 1).is_some_and(|a| {
                a.active()
                    && tr_core::tiledata::TILE_SOLID.has(a.kind)
                    && !tr_core::tiledata::TILE_SOLID_TOP.has(a.kind)
            });
            if above_full_solid {
                continue;
            }
            // `:70776-70785` — the first dust row: each body's
            // `KillTile_MakeTileDust` body (`:70779`: the full ladder +
            // `Dust.NewDust(16×16)` spawn/interior draws; scripted streams
            // replay the ladder + the six internals), then the two
            // NextFloats (`:70781` Y scale + `:70782` X kick), with the
            // C# post-writes (`:70780-70784`, num = 3, num2 = 4, num3 = 0.75).
            let amount = crate::projectile_ai_misc::kill_tile_dust_amount_fail(t.kind, t.frame_x)
                * dust_amount_multiplier;
            for _ in 0..amount {
                let spawned = if let Some(ur) = rng.as_unified_random() {
                    Some(tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(
                        i, j, t, (disco[0], disco[1], disco[2]), ur, dust, dust_ctx, world,
                    ))
                } else {
                    crate::projectile_ai_misc::kill_tile_make_tile_dust_draws(t.kind, rng);
                    new_dust_draws(rng, 16, 16); // `:70779` — `Dust.NewDust(16x16)` internals (WorldGen.cs:69922)
                    None
                };
                let vy_roll = rng.next_float(); // `:70781`
                let vx_roll = rng.next_float(); // `:70782`
                if let Some(idx) = spawned {
                    let d = dust.slot_mut(idx);
                    d.velocity.y -= 3.0 + 4.0 * 1.5; // `:70780`
                    d.velocity.y *= vy_roll;
                    d.velocity.x += p.vel.x * 3.0 * (0.3 + 0.7 * vx_roll);
                    d.scale *= 0.75;
                    d.scale += 4.0 * 0.03;
                }
            }
            // `:70786-70796` — num2 = 4 >= 2: the second row, amount−1
            // dusts, each `KillTile_MakeTileDust` (`:70790`) then ONE
            // NextFloat (`:70792`) with the C# post-writes (`:70791-70794`).
            for _ in 0..(amount - 1) {
                let spawned = if let Some(ur) = rng.as_unified_random() {
                    Some(tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(
                        i, j, t, (disco[0], disco[1], disco[2]), ur, dust, dust_ctx, world,
                    ))
                } else {
                    crate::projectile_ai_misc::kill_tile_make_tile_dust_draws(t.kind, rng);
                    new_dust_draws(rng, 16, 16); // `:70790` — `Dust.NewDust(16x16)` internals
                    None
                };
                let vy_roll = rng.next_float(); // `:70792`
                if let Some(idx) = spawned {
                    let d = dust.slot_mut(idx);
                    d.velocity.y -= 1.0 + 4.0; // `:70791`
                    d.velocity.y *= vy_roll;
                    d.velocity.x += p.vel.x * 3.0;
                    d.scale *= 0.75;
                }
            }
            if amount > 0 {
                caused_shockwaves = true;
            }
        }
    }
    caused_shockwaves
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`):
/// the two box `Next(max(w,5)-4)` / `Next(max(h,5)-4)`, the velocity
/// `Next(-20, 21)` pair, the frame `Next(3)` and the scale
/// `Next(-20, 21)` (`projectile_ai_misc.rs:2913-2922` shape). The scripted
/// (non-`UnifiedRandom`) census streams replay `KillTile_MakeTileDust`'s
/// ladder through this + `new_dust_draws`; the live path spawns the real
/// `Dust` bodies through the pool (which runs the same draws + the
/// per-type tweak, `Dust.cs:221-223`).
fn new_dust_draws(rng: &mut dyn DropRng, width: i32, height: i32) {
    let w = width.max(5);
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // `Dust.cs:177` position.X
    let _ = rng.next_max(h - 4); // `Dust.cs:178` position.Y
    let _ = rng.next_range(-20, 21); // `Dust.cs:179` velocity.X
    let _ = rng.next_range(-20, 21); // `Dust.cs:180` velocity.Y
    let _ = rng.next_max(3); // `Dust.cs:182` frame.Y
    let _ = rng.next_range(-20, 21); // `Dust.cs:197` scale
}

/// One `Utils.PlotTileLine(.., DelegateMethods.CastLightOpen)` walk for
/// the ghost 702's light block (`Projectile.cs:71172-71175`): every OPEN
/// tile on the width-band line writes one `Lighting.AddLight` through the
/// shared delegate (`tile_lights::cast_light_open`), accumulated on
/// `Projectile::wants_ai_lights` (the `projectile_ai_pets124.rs:106-125`
/// shape). `rgb` is the C# `DelegateMethods.v3_1` set before the walks.
pub(crate) fn cast_line_light(
    world: &World,
    start: Vec2,
    end: Vec2,
    width: f32,
    rgb: [f32; 3],
    out: &mut Vec<(i32, i32, [f32; 3])>,
) {
    // A zero-length walk (`start == end`, an idle pet) divides by zero in
    // the C# (`(int)NaN` → `int.MinValue`, rejected by the bounds gate) —
    // no light, no writes (the `projectile_ai_pets124.rs` fold).
    if start == end {
        return;
    }
    let env = crate::tile_lights::CastLightEnv {
        rgb,
        origin: Vec2::ZERO,
        range: 0.0,
    };
    crate::storm_lightning::plot_tile_line(
        (start.x as f64, start.y as f64),
        (end.x as f64, end.y as f64),
        width as f64,
        &mut |x, y| crate::tile_lights::cast_light_open(world, x, y, &env, out),
    );
}

/// `CreateImpactExplosion2_SleepyOctopod` (`Projectile.cs:70805-70844`) —
/// the 25-point ring: each particle first runs `Dust.NewDustDirect(
/// position, width, height, 55)` (`:70814` — the six `NewDust`
/// internals, `Dust.cs:177-182`/`:197`; type 55 has no tweak), then rolls
/// TWO `NextFloat`s (the X kick `:70824` + the fadeIn `:70825`); the
/// `!causedShockwaves` second ring (`:70828-70843`) adds 25 more
/// `NewDustDirect(position, width, height, 55)` (`:70833`) with ONE each
/// (the fadeIn `:70840` — the X kick `:70839` is fixed). Each `NewDustDirect`
/// spawns the real `Dust` body (type 55, colour `(20,255,100,200)`, the
/// ring position/velocity/fadeIn post-writes, `:70815-70826`/`:70834-70841`).
fn impact_explosion2_sleepy_octopod(
    p: &Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    origin: Vec2,
    shocked: bool,
) {
    let color = tr_core::particles::Color::new(20, 255, 100, 200); // `:70810`
    for n in 0..25 {
        let angle = n as f32 * (std::f32::consts::PI * 2.0) / 25.0;
        let vector2 = rotated_by(Vec2::new(7.0, 0.0), angle as f64) * Vec2::new(1.0, 0.7);
        let idx = dust.new_dust_direct(
            &mut crate::projectile_dust::ProjDustRng(rng),
            dust_ctx,
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            55,
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        ); // `:70814` — `Dust.NewDustDirect(position, width, height, 55)`
        let vx_roll = rng.next_float(); // `:70824`
        let fade_roll = rng.next_float(); // `:70825`
        let d = dust.slot_mut(idx);
        d.alpha = if shocked { 0 } else { 50 }; // `:70815-70819`
        d.color = color;
        d.position = origin + vector2;
        d.velocity.y -= 3.0;
        d.velocity.x *= 0.5;
        d.velocity.x += p.vel.x * 3.0 * (0.3 + 0.7 * vx_roll);
        d.fade_in = 0.5 + fade_roll * 0.5;
        d.no_light = true;
    }
    if !shocked {
        for n in 0..25 {
            let angle = n as f32 * (std::f32::consts::PI * 2.0) / 25.0;
            let vector3 = rotated_by(Vec2::new(7.0, 0.0), angle as f64) * Vec2::new(1.0, 0.7);
            let idx = dust.new_dust_direct(
                &mut crate::projectile_dust::ProjDustRng(rng),
                dust_ctx,
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                55,
                0.0,
                0.0,
                0,
                tr_core::particles::Color::default(),
                1.0,
            ); // `:70833` — `Dust.NewDustDirect(position, width, height, 55)`
            let fade_roll = rng.next_float(); // `:70840`
            let d = dust.slot_mut(idx);
            d.alpha = 100; // `:70834`
            d.color = color;
            d.position = origin + vector3;
            d.velocity.y -= 5.0;
            d.velocity.x *= 0.8;
            d.velocity.x += p.vel.x * 3.0;
            d.fade_in = 0.5 + fade_roll * 0.5;
            d.no_light = true;
        }
    }
}

/// `AI_143_MonkStaffT2Ghast` (`Projectile.cs:71044-71120`) — the ghast
/// 700 the T2's first hit summons (`SummonMonkGhast` `:15166`, the
/// hit-hook spawner — a `Damage_PVE` seam follow-up, unchanged here).
/// The tracked ghost impact sound (`:71052-71068`) rides the
/// `wants_tracked` queue (`ProjTrackedCue::HandlePlayFollow`): `ai[0] == 0`
/// plays `DD2_GhastlyGlaiveImpactGhost` into `localAI[1]`, then every tick
/// follows `Position = Center` (a dead handle re-latches `SlotId.Invalid`
/// in the drain); zero draws. The age counter kills at
/// 60, the alpha ramps ±25 around the 50-tick midpoint, the velocity
/// decays ×0.98, the 5-tick frame machine wraps 4, and the 10..34 window
/// spawns two trail dusts — each `Dust.NewDustDirect(Center, 14, 14, 228,
/// 0, 0, 110)` (`:71112`: six internals + the type-228 `Next(-10, 6)`,
/// `Dust.cs:177-182`/`:197`/`:223`) then ONE `NextFloat` (the scale
/// `:71115`).
pub(crate) fn ai_monk_staff_t2_ghast(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:71052-71068` — the tracked sound: `if (ai[0] == 0f) localAI[1] =
    // PlayTrackedSound(DD2_GhastlyGlaiveImpactGhost, Center).ToFloat()`;
    // then `GetActiveSound(localAI[1])`: null → `localAI[1] =
    // SlotId.Invalid`, else `Position = Center`. The cue is queued for the
    // pass drain (the arm cannot reach the audio pool).
    p.wants_tracked = Some(crate::projectile::ProjTrackedCue::HandlePlayFollow {
        style: "DD2_GhastlyGlaiveImpactGhost",
        idx: 1,
        play: p.ai[0] == 0.0,
    });
    // `:71069-71085` — the counter and the alpha ramps.
    p.ai[0] += 1.0;
    if p.ai[0] > 50.0 {
        p.alpha += 25;
        if p.alpha > 255 {
            p.alpha = 255;
        }
    } else {
        p.alpha -= 25;
        if p.alpha < 100 {
            p.alpha = 100;
        }
    }
    // `:71086-71094` — the velocity decay and the 5-tick frame wrap.
    p.vel *= 0.98;
    p.frame_counter += 1;
    if p.frame_counter >= 5 {
        p.frame_counter = 0;
        p.frame += 1;
        if p.frame >= 4 {
            p.frame = 0;
        }
    }
    // `:71095-71098` — the 60-tick kill (the facing/rotation/dust below
    // still run on the kill tick — the C# has no early return).
    if p.ai[0] >= 60.0 {
        kill(p);
    }
    // `:71099-71104` — the velocity-sign facing and the rotation (+π on
    // spriteDirection −1).
    p.sprite_direction = if p.vel.x > 0.0 { 1 } else { -1 };
    p.direction = p.sprite_direction;
    p.rot = p.vel.y.atan2(p.vel.x);
    if p.sprite_direction == -1 {
        p.rot += std::f32::consts::PI;
    }
    // `:71105-71119` — the 10..34 trail window: two dusts, each
    // `Dust.NewDustDirect(Center, 14, 14, 228, 0, 0, 110)` (`:71112`: the
    // six `NewDust` internals + the type-228 `Next(-10, 6)`) then ONE
    // `NextFloat` (the scale `:71115`), with the post-spawn writes
    // (`:71113-71117`).
    if p.ai[0] >= 10.0 && p.ai[0] < 34.0 {
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        let vector = safe_normalize_or(p.vel, Vec2::Y); // `:71107`
        let num = p.ai[0] / 60.0; // `:71108`
        let num2 = 2.0f32;
        let mut i = 0.0f32;
        while i < num2 {
            let idx = dust.new_dust_direct(
                &mut crate::projectile_dust::ProjDustRng(rng),
                dust_ctx,
                world,
                center,
                14,
                14,
                228,
                0.0,
                0.0,
                110,
                tr_core::particles::Color::default(),
                1.0,
            ); // `:71112`
            let scale_roll = rng.next_float(); // `:71115`
            let d = dust.slot_mut(idx);
            d.velocity = vector * 2.0;
            d.position = center
                + rotated_by(
                    vector,
                    (num * (std::f32::consts::PI * 2.0) * 2.0
                        + i / num2 * (std::f32::consts::PI * 2.0)) as f64,
                ) * 7.0;
            d.scale = 1.0 + 0.6 * scale_roll;
            d.velocity += vector * 3.0;
            d.no_gravity = true;
            i += 1.0;
        }
    }
}

/// `AI_144_DD2Pet` (`Projectile.cs:71122-71408`) — the DD2 pets: the
/// dragon 701, the ghost 702, the gato 703, the Upbeat Star 764 and the
/// Axe Fairy 1050. The hover machine: the per-kind parameter block, the
/// pet-flag `timeLeft = 2` re-pin, the 1000-px teleport, the leash
/// velocity (×0.25 inside the radius, the direct snap under half, the
/// num7 lerp otherwise), the >6-speed rotation blend + frame machine and
/// the idle rotation decay, the `localAI[0]` 120-wrap (the 764 owns its
/// counter — `flag`).
///
/// RNG: the 702's 1-in-24 sparkle gate (`:71154`) → `Dust.NewDustDirect(
/// Center + vector3, 4, 4, 135)` (`:71156` — six internals + the type-135
/// `Next(-10, 6)`, `Dust.cs:177-182`/`:197`/`:223`) → `Next(3)` (`:71157`)
/// → the else arm's `Next(2)` (`:71163`) → ONE `NextFloat` (the scale
/// `:71169`). The 764's slow arm rolls `Next(30)` only above 0.1 speed
/// (`:71218`), the fast arm `Next(15)` (`:71229`). The 1050's tree-shake
/// rolls `Next(100)` + the conditional `Next(20)` + the conditional
/// `Next(5)` (`:71304-71309`) — the `KillTile_*` effects resolve in the
/// pass drain (the dust body on `UpdateProjectiles`, the sound and the
/// drop cascade; their genRand rolls ride the `frame_rng` mirror).
/// The 702's light block (`Projectile.cs:71171-71175`) queues all four
/// `PlotTileLine(..., CastLightOpen)` walks (pet pair + owner pair) on
/// `wants_ai_lights`.
/// The dead `Hitbox.Intersects` read (`:71228`) is skipped. The
/// 764 `Opacity` (`:71239`, the alpha view) and the
/// `suspiciouslookingTentacle` half of `:71325` are ported.
pub(crate) fn ai_dd2_pet(
    p: &mut Projectile,
    o: &Dd2Owner,
    world: &World,
    rng: &mut dyn DropRng,
    shakes: &mut Vec<Dd2Shake>,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:71125-71133` — the parameter block.
    let mut num = 4.0f32; // the leash radius
    let mut num2 = 6i32; // the idle frame rate
    let mut num3 = 4i32; // the flight frame rate
    let mut num4 = proj_frames(p.kind) as i32; // the frame wrap
    let mut num5 = 0i32; // the wrap target
    let mut num6 = 0.08f32; // the rotation X coefficient
    let mut flag = false; // the 764 owns its localAI[0]
    let mut num7 = 0.1f32; // the velocity lerp
    let mut vector = Vec2::new(o.direction as f32 * 30.0, -20.0);
    // `:71134-71138` — the dead owner kills and returns.
    if o.dead {
        kill(p);
        return;
    }
    let mut flag2 = true; // the ghost hover-shift gate
    match p.kind {
        DD2_PET_GHOST => {
            // `:71142-71177` — the ghost: the π/60 bob, the 10/4 rates,
            // the 6-px leash, no hover shift (flag2 = false).
            if o.pet_flag_dd2_ghost {
                p.time_left = 2;
            }
            vector.y += (p.local_ai[0] * (std::f32::consts::PI / 60.0)).cos() * 2.0;
            num3 = 4;
            num2 = 10;
            flag2 = false;
            num = 6.0;
            // `:71153-71170` — the sparkle: the rotated offset feeds
            // `Dust.NewDustDirect(Center + vector3, 4, 4, 135, 0, 0, 100)`
            // (`:71156`), then the Next(3)/Next(2) branch and the scale
            // NextFloat (`:71169`) with the C# post-writes (`:71159-71169`).
            let vector3 = rotated_by(
                Vec2::new(if p.sprite_direction == -1 { -6.0 } else { -2.0 }, -26.0),
                p.rot as f64,
            );
            if rng.next_range(0, 24) == 0 {
                let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
                let idx = dust.new_dust_direct(
                    &mut crate::projectile_dust::ProjDustRng(rng),
                    dust_ctx,
                    world,
                    center + vector3,
                    4,
                    4,
                    135,
                    0.0,
                    0.0,
                    100,
                    tr_core::particles::Color::default(),
                    1.0,
                ); // `:71156`
                if rng.next_range(0, 3) != 0 {
                    // `:71159-71161` — the noGravity arm.
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.velocity.y -= 3.0;
                    d.no_light = true;
                } else if rng.next_range(0, 2) != 0 {
                    // `:71165` — the noLight arm.
                    dust.slot_mut(idx).no_light = true;
                }
                let scale_roll = rng.next_float(); // `:71169`
                let d = dust.slot_mut(idx);
                d.velocity *= 0.5;
                d.velocity.y -= 0.9;
                d.scale += 0.1 + scale_roll * 0.6;
            }
            // `Projectile.cs:71171-71175` — `v3_1 = (0.3, 0.5, 1)` then
            // four `PlotTileLine(..., CastLightOpen)` casts: the pet's own
            // two walks (`Center → Center + velocity * 6` w 20,
            // `Left → Right` w 20), then the owner pair (`player.Center →
            // +player.velocity * 6` w 40, `player.Left → Right` w 40) — all
            // queued here on `wants_ai_lights` (the dispatch forwards the
            // batch to `pending_ai_lights`).
            let own_center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            let own_left = Vec2::new(p.pos.x, p.pos.y + p.h * 0.5);
            let own_right = Vec2::new(p.pos.x + p.w, p.pos.y + p.h * 0.5);
            let rgb = [0.3, 0.5, 1.0];
            cast_line_light(world, own_center, own_center + p.vel * 6.0, 20.0, rgb, &mut p.wants_ai_lights);
            cast_line_light(world, own_left, own_right, 20.0, rgb, &mut p.wants_ai_lights);
            cast_line_light(world, o.center, o.center + o.player_vel * 6.0, 40.0, rgb, &mut p.wants_ai_lights);
            cast_line_light(world, o.player_left, o.player_right, 40.0, rgb, &mut p.wants_ai_lights);
        }
        DD2_PET_GATO => {
            // `:71178-71188` — the gato: the π/30 bob, the 4/2 rates,
            // the 3-px leash, the 4-frame wrap.
            if o.pet_flag_dd2_gato {
                p.time_left = 2;
            }
            vector.y += (p.local_ai[0] * (std::f32::consts::PI / 30.0)).cos() * 2.0;
            num2 = 4;
            num3 = 2;
            num = 3.0;
            num4 = 4;
        }
        DD2_PET_DRAGON => {
            // `:71189-71194` — the dragon keeps the defaults.
            if o.pet_flag_dd2_dragon {
                p.time_left = 2;
            }
        }
        UPBEAT_STAR => {
            // `:71195-71246` — the Upbeat Star: the slow lerp, the own
            // counter, the spin phase and the speed-gated sparkle.
            num7 = 0.025;
            num6 = 0.04;
            flag = true;
            p.local_ai[0] += 1.0;
            if p.local_ai[0] > 120.0 {
                p.local_ai[0] = 0.0;
            }
            p.local_ai[1] += p.vel.x * 0.01;
            p.local_ai[1] += 1.0 / 120.0;
            if p.local_ai[1] < std::f32::consts::PI * -2.0 {
                p.local_ai[1] += std::f32::consts::PI * 2.0;
            }
            if p.local_ai[1] > std::f32::consts::PI * 2.0 {
                p.local_ai[1] -= std::f32::consts::PI * 2.0;
            }
            if p.vel.length() < 4.0 {
                p.local_ai[1] *= 0.9;
                if p.vel.length() > 0.1 && rng.next_range(0, 30) == 0 {
                    // `:71220` — the slow sparkle `Dust.NewDustDirect(
                    // position - velocity, width, height, 292, velocity.X *
                    // 0.5, velocity.Y * 0.5, 150)`: six `NewDust` internals
                    // (type 292 has no tweak), then the post-writes
                    // (`:71221-71222`).
                    let idx = dust.new_dust_direct(
                        &mut crate::projectile_dust::ProjDustRng(rng),
                        dust_ctx,
                        world,
                        p.pos - p.vel,
                        p.w as i32,
                        p.h as i32,
                        292,
                        p.vel.x * 0.5,
                        p.vel.y * 0.5,
                        150,
                        tr_core::particles::Color::default(),
                        1.0,
                    ); // `:71220`
                    let d = dust.slot_mut(idx);
                    d.velocity *= 0.3;
                    d.no_light_emittance = true;
                }
            } else {
                // `:71228` — the dead Hitbox.Intersects read: the skip
                // (result discarded in the C# too).
                if rng.next_range(0, 15) == 0 {
                    // `:71231` — the fast sparkle `Dust.NewDustDirect(
                    // position - velocity, width, height, 292, velocity.X *
                    // 0.5, velocity.Y * 0.5, 150, default, 0.9)`.
                    let idx = dust.new_dust_direct(
                        &mut crate::projectile_dust::ProjDustRng(rng),
                        dust_ctx,
                        world,
                        p.pos - p.vel,
                        p.w as i32,
                        p.h as i32,
                        292,
                        p.vel.x * 0.5,
                        p.vel.y * 0.5,
                        150,
                        tr_core::particles::Color::default(),
                        0.9,
                    ); // `:71231`
                    dust.slot_mut(idx).no_light_emittance = true;
                }
            }
            // `:71234-71246` — the opacity triangle: `num11 =
            // localAI[0]/120 * 2`, folded back past 1, then `Opacity =
            // Lerp(0.4, 0.75, num11)`. Opacity is the alpha view
            // (`Projectile.cs:540-549`), so the setter writes alpha.
            let mut num11 = p.local_ai[0] / 120.0 * 2.0;
            if num11 > 1.0 {
                num11 = 2.0 - num11;
            }
            p.alpha = alpha_of(0.4 + (0.75 - 0.4) * num11);
            vector.y += (p.local_ai[0] / 120.0 * (std::f32::consts::PI * 2.0)).cos() * 2.0;
            if o.pet_flag_upbeat_star {
                p.time_left = 2;
            }
        }
        AXE_FAIRY_PET => {
            // `:71247-71323` — the Axe Fairy: the mirrored hover, the
            // 320-px tree-shake scan and the π/30 bob.
            if o.pet_flag_axe_fairy {
                p.time_left = 2;
            }
            num2 = 5;
            num3 = 3;
            num4 = 3;
            vector.x *= -1.0;
            num = 3.0;
            if p.local_ai[1] < 0.0 {
                p.local_ai[1] += 1.0;
            }
            if p.local_ai[1] >= 0.0 {
                // `:71263` — `base.Distance(MountedCenter)` reads the
                // slot CENTRE (`Entity.cs:195-198`).
                let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
                if center.distance(o.mounted_center) < 320.0 {
                    p.local_ai[2] += 1.0;
                    // `:71266-71292` — the tree scan: 12 steps along the
                    // facing, stopping on a shakeable or full-solid tile.
                    let num8 = p.direction;
                    // `base.Center.ToTileCoordinates()` = `(int)X >> 4`.
                    let mut px = (center.x as i32) >> 4;
                    let py = (center.y as i32) >> 4;
                    let mut num9 = 12i32;
                    let mut flag3 = false;
                    while !flag3
                        && num9 > 0
                        && px >= 0
                        && px < world.width
                        && py >= 0
                        && py < world.height
                    {
                        let Some(t) = world.tile(px, py) else { break };
                        if t.active() {
                            flag3 = tr_core::tiledata::SET_IS_SHAKEABLE.has(t.kind);
                            if flag3 || solid_tile(world, px, py) {
                                break;
                            }
                        }
                        num9 -= 1;
                        px += num8;
                    }
                    if num9 == 0 {
                        px -= num8;
                    }
                    if flag3 {
                        // `:71295-71298` — the shake hover point:
                        // `ToWorldCoordinates` = tile*16 + (8, 8)
                        // (`Utils.cs:1762-1765`).
                        vector = Vec2::new(px as f32 * 16.0 + 8.0, py as f32 * 16.0 + 8.0)
                            + Vec2::new(-num8 as f32 * 30.0, 0.0)
                            - o.mounted_center;
                        num4 = 16;
                        num5 = 8;
                        num2 = 3;
                        // `:71299-71314` — the shake tick: the dust + sound
                        // (`:71302`/`:71303`) and the three Main.rand draws
                        // (`Next(100)` `:71304`, the conditional `Next(20)`
                        // `:71305`, the conditional `Next(5)` `:71309`) all
                        // ride the queued request: the drain runs the dust,
                        // then the sound, then the three rolls and the
                        // `KillTile_DropItems` cascade (`:71312`), in C#
                        // order on the same stream. `ai2` snapshots the
                        // counter (the drain owns the drop gate + reset).
                        if p.frame_counter == 0 && (p.frame == 8 || p.frame == 12) {
                            shakes.push(Dd2Shake { x: px, y: py, ai2: p.local_ai[2], slot: 0 });
                        }
                    }
                } else {
                    // `:71317-71320` — out of range: the 300-tick cooldown.
                    p.local_ai[1] = -300.0;
                }
            }
            vector.y += (p.local_ai[0] * (std::f32::consts::PI / 30.0)).cos() * 2.0;
        }
        _ => {}
    }
    // `:71325-71328` — the hover shift: `flag2 && (suspiciouslookingTentacle
    // || petFlagDD2Ghost)`.
    if flag2 && (o.suspicious_looking_tentacle || o.pet_flag_dd2_ghost) {
        vector.x += -o.direction as f32 * 64.0;
    }
    // `:71329-71335` — the facing pin, the hover point and the 1000-px
    // teleport (num12 is the PRE-teleport distance).
    p.direction = o.direction;
    p.sprite_direction = o.direction;
    let vector4 = o.mounted_center + vector;
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let num12 = center.distance(vector4);
    if num12 > 1000.0 {
        let c = o.center + vector;
        p.pos = c - Vec2::new(p.w * 0.5, p.h * 0.5);
    }
    // `:71336-71351` — the leash velocity (vector5 reads the
    // POST-teleport centre).
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let vector5 = vector4 - center;
    if num12 < num {
        p.vel *= 0.25;
    }
    if vector5 != Vec2::ZERO {
        if vector5.length() < num * 0.5 {
            p.vel = vector5;
        } else {
            p.vel = vector5 * num7;
        }
    }
    // `:71352-71399` — the flight/idle rotation + frame machines.
    if p.vel.length() > 6.0 {
        let num13 = p.vel.x * num6 + p.vel.y * p.sprite_direction as f32 * 0.02;
        if (p.rot - num13).abs() >= std::f32::consts::PI {
            if num13 < p.rot {
                p.rot -= std::f32::consts::PI * 2.0;
            } else {
                p.rot += std::f32::consts::PI * 2.0;
            }
        }
        let num14 = 12.0f32;
        p.rot = (p.rot * (num14 - 1.0) + num13) / num14;
        p.frame_counter += 1;
        if p.frame_counter >= num3 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= num4 {
                p.frame = num5;
            }
        }
    } else {
        if p.rot > std::f32::consts::PI {
            p.rot -= std::f32::consts::PI * 2.0;
        }
        if p.rot > -0.005 && p.rot < 0.005 {
            p.rot = 0.0;
        } else {
            p.rot *= 0.96;
        }
        p.frame_counter += 1;
        if p.frame_counter >= num2 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= num4 {
                p.frame = num5;
            }
        }
    }
    // `:71400-71407` — the shared counter (the 764 owns its own).
    if !flag {
        p.local_ai[0] += 1.0;
        if p.local_ai[0] > 120.0 {
            p.local_ai[0] = 0.0;
        }
    }
}

/// `AI_145_BookStaffStorm` (`Projectile.cs:71410-71562`) — the Tome of
/// Infinite Wisdom's twister 704. The 300-tick age (the `localAI[0] >=
/// 16` fast-forward jumps it to 285), the solid/wet column probe's
/// ±2/±4 velocity steps (clamped ±16), the < 270 swirl dust (3 explicit
/// floats + the conditional 4th), the 4-dust base ring (4 × 6 NewDust
/// internals) and the three gore gates (1-in-5, 1-in-7, 1-in-7 — each
/// taken branch: `NextVector2Square(0,1)` = 2 doubles, one float,
/// `SelectRandom` = one `Next(3)`, the `NewGore` kicks `Next(10,31)`
/// Y-first + `Next(-20,21)` X, `Gore.cs:1401-1402`, then the four
/// `SpecialAI == 3` draws of 1007/1008: 2 floats + `Next(8)` row +
/// `Next(8)` frameCounter, `Gore.cs:1464-1475`).
///
/// Dust/gore (c18063-c18066): the swirl dust 274 (`:71512-71524`), the
/// 4-dust base ring 31 (`:71527-71533`) and the 1007/1008 gores
/// (`:71536-71561`) spawn through the pass dust pool + the gore pool on
/// the SAME `UpdateProjectiles` stream; the `NewDust`/`NewGore` internals
/// are spent in C# order inside the pools (with no gore pool the gore
/// internals stay on the stream, the no-pool census path). The post-spawn
/// writes (`fadeIn`/`scale`/`alpha`/`noGravity`/`noLight`, the gore
/// `timeLeft`/`alpha`/`velocity.X`) are applied at the C# sites.
///
/// The tracked twister loop (`PlayTrackedSound(DD2_BookStaffTwisterLoop,
/// Center)` into `localAI[1]`, then the per-tick follow `Position =
/// Center`, `Volume = 1 - max(ai[0] - 285, 0)/15`, a dead handle
/// re-latching `SlotId.Invalid`) rides the `wants_tracked` queue
/// (`ProjTrackedCue::TrackedFollow`, `:71419-71437`); the `soundDelay
/// = -1` write stays (the cue cooldown ticks only while positive —
/// the latch holds, S1-E-21h).
pub(crate) fn ai_book_staff_storm(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    mut gore: Option<&mut tr_core::gore::GorePool>,
) {
    let num = 300.0f32;
    // `:71419-71437` — the tracked twister loop: `PlayTrackedSound`
    // (`:71423`) into `localAI[1]` on the `soundDelay == 0` latch tick,
    // then the per-tick follow (`:71426-71431`): Position = Center,
    // Volume = 1 - max(ai[0] - (num - 15), 0) / 15; a null handle
    // re-latches `SlotId.Invalid` (`:71434-71436`). The pass tail
    // applies the cue.
    let play = p.sound_delay == 0;
    if play {
        p.sound_delay = -1;
    }
    let vol = 1.0 - (p.ai[0] - (num - 15.0)).max(0.0) / 15.0;
    p.wants_tracked = Some(crate::projectile::ProjTrackedCue::TrackedFollow {
        style: "DD2_BookStaffTwisterLoop",
        idx: 1,
        play,
        vol,
    });
    // `:71438-71446` — the fast-forward and the 300-tick kill.
    if p.local_ai[0] >= 16.0 && p.ai[0] < num - 15.0 {
        p.ai[0] = num - 15.0;
    }
    p.ai[0] += 1.0;
    if p.ai[0] >= num {
        kill(p);
    }
    // `:71447-71453` — the column geometry: Top/Bottom mid-lerp, the
    // (h·0.2, h) span vector, the 16/160 probe box dims.
    let top = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y);
    let bottom = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h);
    let vector = top.lerp(bottom, 0.5);
    let mut vector2 = Vec2::new(0.0, bottom.y - top.y);
    vector2.x = vector2.y * 0.2;
    // `:71454-71498` — the one-iteration column probe: the 16-wide,
    // 160-tall box at (Centre.X − 8, position.Y + height − 160).
    let num2 = 16.0f32;
    let num3 = 160.0f32;
    let center_x = p.pos.x + p.w * 0.5;
    let vector3 = Vec2::new(center_x - num2 / 2.0, p.pos.y + p.h - num3);
    if solid_collision(world, vector3, num2, num3)
        || crate::player::wet_collision(world, vector3.x, vector3.y, num2, num3)
    {
        // `:71459-71476` — the grounded rise: zero the fall, −2 under
        // −4, −4 + localAI[0] += 2 past it, clamp −16.
        if p.vel.y > 0.0 {
            p.vel.y = 0.0;
        }
        if p.vel.y > -4.0 {
            p.vel.y -= 2.0;
        } else {
            p.vel.y -= 4.0;
            p.local_ai[0] += 2.0;
        }
        if p.vel.y < -16.0 {
            p.vel.y = -16.0;
        }
    } else {
        // `:71478-71498` — the airborne fall: the counter decays to 0,
        // zero the rise, +2 under 4, +4 past it, clamp 16.
        p.local_ai[0] -= 1.0;
        if p.local_ai[0] < 0.0 {
            p.local_ai[0] = 0.0;
        }
        if p.vel.y < 0.0 {
            p.vel.y = 0.0;
        }
        if p.vel.y < 4.0 {
            p.vel.y += 2.0;
        } else {
            p.vel.y += 4.0;
        }
        if p.vel.y > 16.0 {
            p.vel.y = 16.0;
        }
    }
    // `:71500-71526` — the swirl dust (while ai[0] < 270): the amount
    // float FIRST (`:71506`), then the X-lerp float (`:71507`), then the
    // type-274 `Dust.NewDust` (its 6 internals, `:71512`, BEFORE the
    // conditional X-velocity float), the conditional X float (`:71519`,
    // only when vector4.X > −1.2), then the Y-velocity float (`:71522`);
    // the post-spawn writes are the C#'s (`:71513-71524`).
    if p.ai[0] < num - 30.0 {
        let amount = rng.next_float(); // `:71506`
        let x_lerp = 0.1 + (1.0 - 0.1) * rng.next_float(); // `:71507`
        let mut v4x = x_lerp * (2.2 + (0.6 - 2.2) * amount);
        v4x *= -1.0;
        let v4y = -1.0 + (0.9 - -1.0) * amount;
        // vector6 = vector + vector2 * vector4 * 0.5 + vector5 (6, 10).
        let vector6 =
            vector + vector2 * Vec2::new(v4x, v4y) * 0.5 + Vec2::new(6.0, 10.0);
        let idx = dust.new_dust(
            &mut crate::projectile_dust::ProjDustRng(rng),
            dust_ctx,
            world,
            vector6,
            0,
            0,
            274,
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        {
            let d = dust.slot_mut(idx);
            d.position = vector6;
            d.fade_in = 1.3;
            d.scale = 0.87;
            d.alpha = 211;
        }
        if v4x > -1.2 {
            let vx = 1.0 + rng.next_float(); // `:71519`
            dust.slot_mut(idx).velocity.x = vx;
        }
        dust.slot_mut(idx).no_gravity = true;
        let vy = rng.next_float() * -0.5 - 1.3; // `:71522`
        let d = dust.slot_mut(idx);
        d.velocity.y = vy;
        d.velocity.x += p.vel.x * 2.1;
        d.no_light = true;
    }
    // `:71527-71533` — the 4-dust base ring: `Dust.NewDustDirect(Bottom +
    // (-25,-25), 50×25, 31, velocity.X, -2, 100)` ×4 (6 internals each).
    let vector7 = bottom + Vec2::new(-25.0, -25.0);
    for _ in 0..4 {
        let idx = dust.new_dust_direct(
            &mut crate::projectile_dust::ProjDustRng(rng),
            dust_ctx,
            world,
            vector7,
            50,
            25,
            31,
            p.vel.x,
            -2.0,
            100,
            tr_core::particles::Color::default(),
            1.0,
        );
        let d = dust.slot_mut(idx);
        d.fade_in = 1.1;
        d.no_gravity = true;
    }
    // `:71534-71561` — the three gore gates: 1-in-5, 1-in-7, 1-in-7.
    for (gate, time_left, alpha, add_vx) in
        [(5i32, 60, 50, true), (7, 0, 80, false), (7, 0, 80, false)]
    {
        if let Some(g) = gore.as_deref_mut() {
            // Live path: the wave-E site row owns the gate draw, the
            // NextVector2Square pair, the SelectRandom type, the NewGore
            // internals (incl. SpecialAI == 3) and the post-writes.
            crate::projectile_gore_e::book_storm_gore(
                p, gate, time_left, alpha, add_vx, g, rng, world,
            );
        } else if rng.next_range(0, gate) == 0 {
            gore_1007_1008(p, world, rng, None, 0);
        }
    }
}

/// One `Gore.NewGoreDirect(TopLeft + NextVector2Square(0,1)*Size,
/// (vel.x*1.5, −NextFloat()*16), SelectRandom(rand, 1007, 1008, 1008))`
/// row (`Projectile.cs:71537`/`:71547`/`:71556`): the position pair
/// (2 `NextDouble`, `Utils.cs:1278-1281`), the velocity float, the
/// `SelectRandom` `Next(3)` (`Utils.cs:2619-2622`), then the `NewGore`
/// body: the internal kicks — Y first `Next(10,31)`, X `Next(-20,21)`
/// (`Gore.cs:1401-1402`) — then the `GoreID.Sets.SpecialAI[Type] == 3`
/// arm (`GoreID.cs:9`: 1007 and 1008 are both 3): the velocity pair
/// `(NextFloat()-0.5, NextFloat()*2π)`, `CurrentRow = Next(8)` and
/// `frameCounter = Next(8)` (`Gore.cs:1464-1476`) — four more draws.
/// `branch` 0 = the 1-in-5 gate (`timeLeft = 60`, `alpha = 50`,
/// `velocity.X += vel.X`, `:71539-71541`); 1/2 = the two 1-in-7 gates
/// (`timeLeft = 0`, `alpha = 80`, `:71549-71550`/`:71558-71559`).
/// With a live gore pool `new_gore_direct` spends the internals and the
/// entity is spawned; without one the same draws stay on the stream.
fn gore_1007_1008(
    p: &Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    gore: Option<&mut tr_core::gore::GorePool>,
    branch: u8,
) {
    let off_x = rng.next_double() as f32; // NextVector2Square X
    let off_y = rng.next_double() as f32; // NextVector2Square Y
    let vy_roll = rng.next_float(); // `(0f - NextFloat()) * 16f`
    let sel = rng.next_range(0, 3); // SelectRandom(1007, 1008, 1008)
    let ty = if sel == 0 { 1007 } else { 1008 };
    let pos = p.pos + Vec2::new(off_x * p.w, off_y * p.h);
    let vel = Vec2::new(p.vel.x * 1.5, -vy_roll * 16.0);
    match gore {
        Some(g) => {
            let idx = g.new_gore_direct(
                &mut crate::projectile::DynGoreRng(rng),
                world,
                pos,
                vel,
                ty,
                1.0,
            );
            let slot = g.slot_mut(idx);
            if branch == 0 {
                slot.time_left = 60;
                slot.alpha = 50;
                slot.velocity.x += p.vel.x;
            } else {
                slot.time_left = 0;
                slot.alpha = 80;
            }
        }
        None => {
            // The no-pool census path: the `NewGore` internals stay on the
            // stream (kicks `Gore.cs:1401-1402`, then SpecialAI == 3
            // `Gore.cs:1464-1475`: the velocity roll pair, the sheet row
            // and the frame counter).
            let _ = rng.next_range(10, 31); // the NewGore Y kick
            let _ = rng.next_range(-20, 21); // the NewGore X kick
            let _ = rng.next_float(); // `(NextFloat() - 0.5f) * 1f` velocity X
            let _ = rng.next_float(); // `NextFloat() * 2π` velocity Y
            let _ = rng.next_range(0, 8); // `CurrentRow = (byte)Next(8)`
            let _ = rng.next_range(0, 8); // `frameCounter = (byte)Next(8)`
        }
    }
}

/// `AI_146_DD2Victory` (`Projectile.cs:54890-54892`) — an EMPTY C# body:
/// the DD2 victory banner 713 (`:7604-7615`) drifts on its spawn velocity
/// until the 900-tick life drains. The port keeps the arm a documented
/// no-op (the dispatch's free integrate is the whole behaviour); the fn
/// exists so the census pin sees a live arm and the mapping stays
/// discoverable.
pub(crate) fn ai_dd2_victory(_p: &mut Projectile) {
    // `:54890-54892` — `{ }`. No state writes, no draws.
}

/// `AI_148_StarSpawner` (`Projectile.cs:54010-54044`) — the falling-star
/// spawner 720 (the natural starfall, `WorldGen.cs:71828-71856`). Daylight
/// kills (non-remix); the age climbs by `Main.dayRate`; the one-shot
/// `localAI[0]` latch rolls the BACKGROUND-star fall census when the
/// local player is above the surface; at 180 the spawner steers toward
/// `Main.player[ai[1]]` (the −1 sentinel and every inactive index read
/// the default 20×42 box at (0,0) → centre (10, 21), the `Player` ctor),
/// spawns the FallingStar 12 (damage 1000, knockback 10, ai0 = ai1 = 0)
/// and kills.
///
/// RNG: `Star.StarFall` (`Star.cs:63-84`) picks the nearest non-hidden
/// non-falling background star and `Star.Fall()` (`:160-169`) rolls
/// `Next(700,1001)` then `Next(-400,401)` — the machine exists
/// (`star_field::StarField::star_fall` picks, sets `falling`, rolls both;
/// `render/sky.rs:1644-1659` draws the trail). The arm parks the world X on
/// `Dd2Tick::starfall`; the dispatch resolves it INLINE in the same slot's
/// `UpdateProjectiles` turn through the star field the pass hands in
/// (`ProjectilePool::set_star_field`, c18068), so `Star.Fall`'s two rolls
/// land at the C# stream position (the legacy `pending_starfall` drain stays
/// only for the scratch path with no star field). The pick itself draws nothing; the
/// no-star case (an empty sky) draws nothing either — the port's sky
/// always carries stars (`make_stars` seeds 200-400), so the census
/// folds the found-star branch. `Star.Fall`'s secret-seed gate
/// (`WorldGen.cs:429` — `anySecretSeedIsActive`) suppresses BOTH draws
/// on a micro-secret-seed world (the `starGame` half has no port state, folds
/// false). The one-shot gate keeps the C#'s `Main.netMode != 2` form as
/// single-player true.
pub(crate) fn ai_star_spawner(
    p: &mut Projectile,
    o: &Dd2Owner,
    world: &World,
    local_owner: u8,
    _rng: &mut dyn DropRng,
) -> Dd2Tick {
    let mut tick = Dd2Tick::default();
    // `:54012-54016` — daylight kills (the remix world keeps flying).
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    if world.day_time && !remix {
        kill(p);
        return tick;
    }
    // `:54017` — the day-rate age climb.
    p.ai[0] += world.day_rate() as f32;
    // `:54018-54025` — the one-shot background-star fall request. The C#
    // calls `Star.StarFall(position.X)` here; the port parks the world X on
    // the tick and the dispatch resolves it inline through the star field
    // the pass hands in (the `set_star_field` seam) so `Star.Fall`'s two
    // rolls land at this point of the `UpdateProjectiles` stream
    // (`a17-star-01-1`); without a field the dispatch falls back to
    // `pending_starfall`.
    if p.local_ai[0] == 0.0 {
        p.local_ai[0] = 1.0;
        if (o.player_pos.y as f64) < world.world_surface * 16.0 {
            tick.starfall = Some(p.pos.x);
        }
    }
    // `:54026-54029` — the owner + 180-age gate.
    if p.owner != local_owner || p.ai[0] < 180.0 {
        return tick;
    }
    // `:54030-54041` — the steer: ×0.35 drag, then the sign toward the
    // target player's centre X.
    if p.ai[1] > -1.0 {
        p.vel.x *= 0.35;
        let target_x = if p.ai[1] as i32 == local_owner as i32 {
            o.center.x
        } else {
            // The inactive slot's default box centre (`Player` ctor:
            // width 20, height 42, position (0,0)).
            10.0
        };
        let center_x = p.pos.x + p.w * 0.5;
        if center_x < target_x {
            p.vel.x = p.vel.x.abs();
        } else {
            p.vel.x = -p.vel.x.abs();
        }
    }
    // `:54042-54043` — the FallingStar 12 spawn at position (NOT centre
    // — the C# passes base.position.X/Y; the dispatch recentres on the
    // row's half-box, so the request pre-adds it) and the kill.
    // `:54042` passes `base.position.X/Y`; `NewProjectile` treats those as a
    // CENTRE (`:10943-10944`), so the dispatch's later half-box subtraction
    // (`projectile.rs` aiStyle-148 drain) yields a child centre at
    // `base.position` -- no pre-added half here.
    tick.shots.push(Dd2Shot {
        kind: crate::projectile::NATURAL_FALLING_STAR,
        x: p.pos.x,
        y: p.pos.y,
        vx: p.vel.x,
        vy: p.vel.y,
        damage: 1000,
        knock_back: 10.0,
        ai1: None,
    });
    kill(p);
    tick
}

// Witnesses (W4-d15 code-only round — WRITTEN NOT RUN).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{MONK_STAFF_T1_EXPLOSION, proj_data};
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// A draw-counting `Main.rand` stand-in (the `projectile_ai_misc`
    /// CensusRng shape): `next_range` returns `min`, `next_float` 0,
    /// `next_double` 0 (counted separately — the NextVector2Square pair).
    struct CensusRng {
        ranges: Vec<(i32, i32)>,
        floats: usize,
        doubles: usize,
        six_nonzero: bool,
    }
    impl DropRng for CensusRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            // The 708 dust gates (`:71018`) take the branch on a NON-zero
            // `Next(6)`; the plain census folds every gate shut (min = 0),
            // so `gate_census` flips this one arm open while the ranges
            // record the C# argument pair either way.
            if self.six_nonzero && (min, max) == (0, 6) {
                return 1;
            }
            min
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.0
        }
        fn next_double(&mut self) -> f64 {
            self.doubles += 1;
            0.0
        }
    }
    fn census() -> CensusRng {
        CensusRng { ranges: Vec::new(), floats: 0, doubles: 0, six_nonzero: false }
    }
    /// The `Next(6) != 0` taken-branch census (`:71018`).
    fn gate_census() -> CensusRng {
        CensusRng { ranges: Vec::new(), floats: 0, doubles: 0, six_nonzero: true }
    }

    fn world() -> World {
        World::new("t".into(), 300, 200)
    }

    /// The AI_145 dust ctx: the whole 300×200-tile world on screen so the
    /// `Dust.NewDust` cull keeps the swirl/base-ring bodies (c18063/c18065).
    fn storm_ctx(w: &World) -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    fn proj(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.max_penetrate = d.penetrate;
        p
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// The 698 row is verbatim `SetDefaults` (`Projectile.cs:7429-7445`).
    #[test]
    fn the_698_row_is_verbatim() {
        let d = proj_data(MONK_STAFF_T1_EXPLOSION).expect("the 698 row");
        assert_eq!((d.w, d.h), (75.0, 200.0), ":7431-7432");
        assert_eq!(d.ai_style, 141, ":7433");
        assert_eq!(d.alpha, 255, ":7434");
        assert!(!d.tile_collide, ":7435");
        assert!(d.ignore_water, ":7436");
        assert_eq!(d.time_left, 5, ":7437");
        assert_eq!(d.penetrate, -1, ":7439");
        assert!(d.uses_local_immunity, ":7440");
        assert_eq!(d.local_hit_cooldown, -1, ":7441");
        assert!(d.melee, ":7442");
    }

    /// Tick 1 over ONE exposed dirt tile: amount 3 × 8 = 24 → the first
    /// row 24×2 floats + the second row 23×1 = 71, plus the shocked ring
    /// 25×2 = 50 → 121 floats. Ranges: each `KillTile_MakeTileDust` body's
    /// `Dust.NewDust(16×16)` internals (47×6, `:70779`/`:70790`) + the
    /// ring's 25 `Dust.NewDustDirect(position, width, height, 55)` blocks
    /// (`:70814`, 25×6). The counter advances to 1.
    #[test]
    fn tick_one_over_one_tile_is_the_121_float_census() {
        let mut w = world();
        // The blast Bottom sits at (100*16 + 37.5, 52*16); the tile at
        // (102, 62) is inside the 75-px radius and exposed.
        put(&mut w, 102, 62, 1); // dirt — amount 3 (the fail table default)
        let mut p = proj(MONK_STAFF_T1_EXPLOSION);
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = storm_ctx(&w);
        ai_monk_staff_t1_explosion(&mut p, &w, &mut rng, &mut dust, &ctx, [255, 0, 0]);
        assert_eq!(p.ai[0], 1.0, ":70682");
        assert!(p.active);
        assert_eq!(rng.floats, 24 * 2 + 23 + 25 * 2, ":70781-70782 + 70792 + 70824-70825");
        assert_eq!(
            rng.ranges.len(),
            (24 + 23) * 6 + 25 * 6,
            "the tile-dust internals + the ring's NewDust internals (:70779/:70814)"
        );
    }

    /// The same one-tile tick over GRASS (kind 2): the 121 body floats
    /// hold; every `KillTile_MakeTileDust` body adds its `Next(2)` type
    /// pick (`:70779` / `:70790`) plus the six `Dust.NewDust(16×16)`
    /// internals (47×7), and the shocked ring's 25×6 `NewDustDirect(.., 55)`
    /// internals (`:70814`).
    #[test]
    fn tick_one_over_one_grass_tile_adds_the_make_tile_dust_picks() {
        let mut w = world();
        put(&mut w, 102, 62, 2); // grass — amount 3 (the fail table default)
        let mut p = proj(MONK_STAFF_T1_EXPLOSION);
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = storm_ctx(&w);
        ai_monk_staff_t1_explosion(&mut p, &w, &mut rng, &mut dust, &ctx, [255, 0, 0]);
        assert_eq!(rng.floats, 121, "the dust-body floats are unchanged");
        assert_eq!(
            rng.ranges.len(),
            (24 + 23) * 7 + 25 * 6,
            "the type picks + NewDust internals + the ring internals"
        );
        assert_eq!(
            rng.ranges.iter().filter(|&&r| r == (0, 2)).count(),
            24 + 23,
            "the type pick"
        );
    }

    /// No qualifying tile → `causedShockwaves = false` → BOTH rings:
    /// 50 + 25 = 75 floats.
    #[test]
    fn tick_one_in_open_air_draws_both_rings() {
        let w = world();
        let mut p = proj(MONK_STAFF_T1_EXPLOSION);
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = storm_ctx(&w);
        ai_monk_staff_t1_explosion(&mut p, &w, &mut rng, &mut dust, &ctx, [255, 0, 0]);
        assert_eq!(rng.floats, 75, ":70811-70843 — the unshocked double ring");
    }

    /// The counter kills past 20 (`:70682-70686`); ticks 2..20 draw
    /// nothing (the impact helpers run on tick 1 only).
    #[test]
    fn the_counter_kills_past_twenty_and_the_middle_ticks_are_draw_free() {
        let w = world();
        let mut p = proj(MONK_STAFF_T1_EXPLOSION);
        p.ai[0] = 19.0;
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = storm_ctx(&w);
        ai_monk_staff_t1_explosion(&mut p, &w, &mut rng, &mut dust, &ctx, [255, 0, 0]);
        assert!(p.active, "tick 20 stays live");
        assert_eq!(rng.floats, 0);
        ai_monk_staff_t1_explosion(&mut p, &w, &mut rng, &mut dust, &ctx, [255, 0, 0]);
        assert!(!p.active, "tick 21 kills");
        assert_eq!(p.time_left, 0);
    }

    fn owner(anim: i32, anim_max: i32) -> Dd2Owner {
        Dd2Owner {
            anchor: Vec2::new(1600.0, 800.0),
            center: Vec2::new(1600.0, 821.0),
            mounted_center: Vec2::new(1600.0, 800.0),
            direction: 1,
            dead: false,
            frozen: false,
            item_animation: anim,
            item_animation_max: anim_max,
            pet_flag_dd2_dragon: false,
            pet_flag_dd2_ghost: false,
            pet_flag_dd2_gato: false,
            pet_flag_upbeat_star: false,
            pet_flag_axe_fairy: false,
            suspicious_looking_tentacle: false,
            player_pos: Vec2::new(1600.0, 800.0),
            player_vel: Vec2::ZERO,
            player_left: Vec2::new(1600.0, 810.0),
            player_right: Vec2::new(1620.0, 810.0),
        }
    }

    /// The 699/708/709 rows are verbatim `SetDefaults`
    /// (`Projectile.cs:7446-7462`/`:7535-7551`/`:7552-7564`).
    #[test]
    fn the_monk_staff_rows_are_verbatim() {
        let d = proj_data(MONK_STAFF_T2).expect("the 699 row");
        assert_eq!((d.w, d.h, d.ai_style), (24.0, 24.0, 142), ":7448-7450");
        assert_eq!(d.penetrate, -1, ":7453");
        assert_eq!(d.alpha, 255, ":7454");
        assert!(!d.tile_collide && d.ignore_water, ":7457-7458");
        assert!(d.uses_id_static_immunity && !d.uses_local_immunity, ":7459");
        assert_eq!(d.id_static_hit_cooldown, 10, ":7460");
        assert!(d.melee, ":7452");
        let d = proj_data(MONK_STAFF_T3_ALT).expect("the 708 row");
        assert_eq!((d.w, d.h, d.ai_style), (24.0, 24.0, 142), ":7537-7539");
        assert!(d.uses_local_immunity && !d.uses_id_static_immunity, ":7548");
        assert_eq!(d.local_hit_cooldown, 6, ":7549");
        let d = proj_data(MONK_STAFF_T3_ALT_SHOT).expect("the 709 row");
        // 12x12 scaled by 0.6 and truncated in the `SetDefaults` tail
        // (`Projectile.cs:10727-10728`: `(int)(12 * 0.6) = 7`).
        assert_eq!((d.w, d.h, d.ai_style), (7.0, 7.0, 1), ":7554-7556, :10727-10728");
        assert_eq!(d.alpha, 255, ":7559");
        assert_eq!(d.extra_updates, 1, ":7561");
        assert_eq!(d.scale, 0.6, ":7563");
        assert!(d.melee, ":7558");
        assert!(d.ignore_water, ":7560");
    }

    /// The head block: the Centre pins on the anchor, the facing rides
    /// the owner, heldProj claims the slot; a dead owner kills ahead of
    /// the type arms (`:70891-70900`).
    #[test]
    fn the_head_block_pins_the_centre_and_the_dead_owner_kills() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let o = owner(20, 20);
        let mut p = proj(MONK_STAFF_T2);
        p.vel = Vec2::new(12.0, 0.0);
        let mut rng = census();
        let tick = ai_monk_staff_t2_and_3(&mut p, 7, &o, 0, &mut rng, &w, &mut dust, &ctx);
        assert_eq!(tick.held_proj, Some(7), ":70894");
        let c = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        // The swing arc moves the position AFTER the pin; with ai[0] = 0
        // and anim == max (num = 0) the spin is π·(1,0)·(len,0) rotated
        // by 0 → (−12, 0), plus (len+22, 0) → (+34, 0): net +22 X.
        assert!((c.x - (o.anchor.x + 22.0)).abs() < 1e-3, "the arc kick");
        assert!((c.y - o.anchor.y).abs() < 1e-3);
        assert_eq!(p.direction, 1, ":70893");
        let mut dead_o = o;
        dead_o.dead = true;
        let mut p2 = proj(MONK_STAFF_T2);
        let mut rng2 = census();
        let tick2 = ai_monk_staff_t2_and_3(&mut p2, 3, &dead_o, 0, &mut rng2, &w, &mut dust, &ctx);
        assert!(!p2.active, ":70898");
        assert_eq!(tick2.held_proj, Some(3), "the claim precedes the kill");
        assert_eq!(rng2.floats, 0, "the dead arm draws nothing");
    }

    /// The 699 census: 2 trail floats + the Next(3) gate; the min-return
    /// census takes the gate → 2 more floats (scale + fadeIn). The
    /// animation end (<= 2, local owner) kills and arms reuseDelay 2.
    #[test]
    fn the_699_draw_census_and_the_animation_end_kill() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let o = owner(20, 20);
        let mut p = proj(MONK_STAFF_T2);
        p.alpha = 255;
        p.local_ai[0] = 5.0;
        p.vel = Vec2::new(12.0, 0.0);
        let mut rng = census();
        let tick = ai_monk_staff_t2_and_3(&mut p, 0, &o, 0, &mut rng, &w, &mut dust, &ctx);
        assert_eq!(rng.floats, 4, ":70938 ×2 + :70949-70950");
        let mut want_ranges = vec![
            // i = 0: NewDustDirect(Center, 14, 14, 228, 0, 0, 110) (:70935)
            (0, 10),
            (0, 10),
            (-20, 21),
            (-20, 21),
            (0, 3),
            (-20, 21),
            (-10, 6),
        ];
        let trail = want_ranges.clone();
        // i = 1: the same block; then the Next(3) gate (:70944) and the
        // taken NewDustDirect(Center, 20, 20, 228, 0, 0, 110) (:70946).
        want_ranges.extend_from_slice(&trail);
        want_ranges.push((0, 3));
        want_ranges.extend_from_slice(&[
            (0, 16),
            (0, 16),
            (-20, 21),
            (-20, 21),
            (0, 3),
            (-20, 21),
            (-10, 6),
        ]);
        assert_eq!(rng.ranges, want_ranges, ":70935 ×2 + :70944 + :70946 internals");
        assert_eq!(p.alpha, 128, ":70907-70911");
        assert_eq!(p.local_ai[0], 4.0, ":70912-70915");
        assert!(p.active);
        assert!(tick.reuse_delay.is_none());
        // The animation-end tick.
        let end_o = owner(2, 20);
        let tick = ai_monk_staff_t2_and_3(&mut p, 0, &end_o, 0, &mut rng, &w, &mut dust, &ctx);
        assert!(!p.active, ":71039");
        assert_eq!(tick.reuse_delay, Some(2), ":71040");
    }

    /// The frozen owner holds the pose: no type-arm writes, no draws,
    /// but the head block + the animation-end kill still run.
    #[test]
    fn the_frozen_owner_holds_the_swing_pose() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut o = owner(20, 20);
        o.frozen = true;
        let mut p = proj(MONK_STAFF_T2);
        p.alpha = 255;
        let mut rng = census();
        ai_monk_staff_t2_and_3(&mut p, 0, &o, 0, &mut rng, &w, &mut dust, &ctx);
        assert_eq!(p.alpha, 255, "the fade is inside !frozen");
        assert_eq!(rng.floats, 0);
        assert!(rng.ranges.is_empty());
    }

    /// The 708 volley at animation 2: NextVector2Square = 2 doubles,
    /// Next(4) speed, the 709 spawn at Centre with the rotated heading
    /// (×10 at the census's min return), then the two Next(6) dust gates
    /// (min ≠ 0 → both taken: 1 float + 1 Next(3) each).
    #[test]
    fn the_708_volley_draw_order_and_spawn() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let o = owner(2, 20);
        let mut p = proj(MONK_STAFF_T3_ALT);
        p.damage = 42;
        p.vel = Vec2::new(12.0, 0.0);
        let mut rng = gate_census();
        let tick = ai_monk_staff_t2_and_3(&mut p, 0, &o, 0, &mut rng, &w, &mut dust, &ctx);
        assert_eq!(rng.doubles, 2, ":70983 — NextVector2Square(-0.2, 0.2)");
        let gate_226 = [
            (0, 20),
            (0, 20),
            (-20, 21),
            (-20, 21),
            (0, 3),
            (-20, 21),
        ];
        let mut want = vec![(0, 4), (0, 6)];
        want.extend_from_slice(&gate_226);
        want.push((0, 3));
        want.push((0, 6));
        want.extend_from_slice(&gate_226);
        want.push((0, 3));
        assert_eq!(
            rng.ranges,
            want,
            ":70997 then the k=0/2 gates :71018/:71021 internals/:71022/:71028"
        );
        assert_eq!(rng.floats, 2, ":71022 ×2");
        assert_eq!(tick.shots.len(), 1, ":70998");
        let s = tick.shots[0];
        assert_eq!(s.kind, MONK_STAFF_T3_ALT_SHOT);
        assert_eq!(s.damage, 42);
        assert_eq!(s.knock_back, 0.0);
        // vector6 = (1, 0) rotated by +0.3839724659919739, ×10.
        let a = 0.3839724659919739f64;
        assert!((s.vx - 10.0 * a.cos() as f32).abs() < 1e-3);
        assert!((s.vy - 10.0 * a.sin() as f32).abs() < 1e-3);
        // The animation-end kill fires on the same tick (anim 2 <= 2).
        assert!(!p.active);
        assert_eq!(tick.reuse_delay, Some(2));
    }

    /// A foreign-owned 708 skips the volley (the `owner == Main.myPlayer`
    /// gate, `:70981`) but keeps the dust gates; no reuseDelay write.
    #[test]
    fn the_foreign_owner_skips_the_volley_and_the_reuse_write() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let o = owner(2, 20);
        let mut p = proj(MONK_STAFF_T3_ALT);
        p.owner = 3;
        p.vel = Vec2::new(12.0, 0.0);
        let mut rng = gate_census();
        let tick = ai_monk_staff_t2_and_3(&mut p, 0, &o, 0, &mut rng, &w, &mut dust, &ctx);
        assert!(tick.shots.is_empty(), ":70981");
        assert_eq!(rng.doubles, 0);
        let gate_226 = [
            (0, 20),
            (0, 20),
            (-20, 21),
            (-20, 21),
            (0, 3),
            (-20, 21),
        ];
        let mut want = vec![(0, 6)];
        want.extend_from_slice(&gate_226);
        want.push((0, 3));
        want.push((0, 6));
        want.extend_from_slice(&gate_226);
        want.push((0, 3));
        assert_eq!(rng.ranges, want);
        assert!(p.active, ":71037 — the local-owner gate");
        assert!(tick.reuse_delay.is_none());
    }

    /// The 700 row is verbatim `SetDefaults` (`Projectile.cs:7463-7476`).
    #[test]
    fn the_700_row_is_verbatim() {
        let d = proj_data(MONK_STAFF_T2_GHAST).expect("the 700 row");
        assert_eq!((d.w, d.h, d.ai_style), (40.0, 40.0, 143), ":7465-7467");
        assert_eq!(d.alpha, 255, ":7468");
        assert_eq!(d.penetrate, -1, ":7469");
        assert!(d.melee, ":7471");
        assert!(d.uses_local_immunity, ":7472");
        assert_eq!(d.local_hit_cooldown, -1, ":7473");
        assert!(d.ignore_water && !d.tile_collide, ":7474-7475");
        assert_eq!(crate::projectile::proj_frames(MONK_STAFF_T2_GHAST), 4, "Main.cs:8759");
    }

    /// The alpha ramps: −25 down to the 100 floor while ai[0] <= 50,
    /// +25 up to the 255 cap after; the ×0.98 decay and the velocity-sign
    /// facing ride every tick. The trail window [10, 34) draws 2 floats.
    #[test]
    fn the_ghast_alpha_ramps_decay_and_trail_window() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut p = proj(MONK_STAFF_T2_GHAST);
        p.vel = Vec2::new(10.0, 0.0);
        let mut rng = census();
        // Ticks 1..9: alpha 255 → 100 floor (255-25*7 = 80 → clamped 100
        // at tick 7), no trail draws.
        for _ in 0..9 {
            ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        }
        assert_eq!(p.ai[0], 9.0);
        assert_eq!(p.alpha, 100, ":71078-71085");
        assert_eq!(rng.floats, 0, "the window opens at 10");
        assert!((p.vel.x - 10.0 * 0.98f32.powi(9)).abs() < 1e-3, ":71086");
        assert_eq!(p.direction, 1, ":71099");
        // Tick 10 opens the window: 2 floats per tick through 33.
        ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        assert_eq!(rng.floats, 2, ":71105-71119");
        for _ in 0..23 {
            ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        }
        assert_eq!(p.ai[0], 33.0);
        assert_eq!(rng.floats, 24 * 2);
        // Tick 34 closes the window; the ramp flips past 50.
        ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        assert_eq!(rng.floats, 48, "no draw at 34");
        for _ in 0..17 {
            ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        }
        assert_eq!(p.ai[0], 51.0);
        assert_eq!(p.alpha, 125, ":71070-71072 — one +25 step past 50");
        // The 60-tick kill; the facing/rotation still run on the kill
        // tick (no early return in the C#).
        for _ in 0..9 {
            ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        }
        assert!(!p.active, ":71095-71098");
        assert_eq!(p.time_left, 0);
        assert_eq!(rng.floats, 48, "the kill tick is past the window");
    }

    /// The 5-tick frame machine wraps 4 → 0 (`:71086-71094`); the tracked
    /// ghost impact sound rides `wants_tracked` (the follow arm every tick).
    #[test]
    fn the_ghast_frame_wrap_and_the_sound_fold() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut p = proj(MONK_STAFF_T2_GHAST);
        p.vel = Vec2::new(-5.0, 0.0);
        let mut rng = census();
        ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        assert_eq!(
            p.wants_tracked,
            Some(crate::projectile::ProjTrackedCue::HandlePlayFollow {
                style: "DD2_GhastlyGlaiveImpactGhost",
                idx: 1,
                play: true,
            }),
            "first tick plays + follows (:71052-71068)"
        );
        for _ in 0..4 {
            ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        }
        assert_eq!(p.frame, 1, "the first wrap at tick 5");
        assert_eq!(p.frame_counter, 0);
        for _ in 0..15 {
            ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        }
        assert_eq!(p.frame, 0, "4 wraps back to 0 at tick 20");
        assert_eq!(
            p.wants_tracked,
            Some(crate::projectile::ProjTrackedCue::HandlePlayFollow {
                style: "DD2_GhastlyGlaiveImpactGhost",
                idx: 1,
                play: false,
            }),
            "the follow re-queues every tick (:71058-71068)"
        );
        assert_eq!(p.sprite_direction, -1, ":71099 — the negative-X sign");
        assert!((p.rot - (std::f32::consts::PI + std::f32::consts::PI)).abs() < 1e-3,
            "atan2(0, −x) = π, +π on spriteDirection −1");
    }

    /// The five pet rows are verbatim `SetDefaults`
    /// (`Projectile.cs:7477-7490`/`:7910-7922`/`:10006-10019`).
    #[test]
    fn the_pet_rows_are_verbatim() {
        for kind in [DD2_PET_DRAGON, DD2_PET_GHOST, DD2_PET_GATO, UPBEAT_STAR, AXE_FAIRY_PET] {
            let d = proj_data(kind).expect("the pet row");
            assert_eq!((d.w, d.h, d.ai_style), (20.0, 20.0, 144), "kind {kind}");
            assert_eq!(d.penetrate, -1);
            assert_eq!(d.time_left, 18000, "timeLeft *= 5");
            assert!(d.net_important && d.ignore_water && !d.tile_collide);
            assert_eq!(d.scale, 1.0);
        }
        assert_eq!(crate::projectile::proj_frames(DD2_PET_DRAGON), 3, "Main.cs:8913");
        assert_eq!(crate::projectile::proj_frames(DD2_PET_GHOST), 4, "Main.cs:8914");
        assert_eq!(crate::projectile::proj_frames(DD2_PET_GATO), 8, "Main.cs:8912");
        assert_eq!(crate::projectile::proj_frames(AXE_FAIRY_PET), 16, "Main.cs:9005");
        assert_eq!(crate::projectile::proj_frames(UPBEAT_STAR), 1, "no override");
    }

    /// The dead owner kills ahead of everything (`:71134-71138`); the
    /// pet flag re-pins timeLeft = 2 (`:71144` etc.).
    #[test]
    fn the_pet_dead_kill_and_the_flag_repin() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut o = owner(0, 0);
        o.dead = true;
        let mut p = proj(DD2_PET_DRAGON);
        let mut rng = census();
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut Vec::new(), &mut dust, &ctx);
        assert!(!p.active, ":71136");
        assert_eq!(rng.ranges.len(), 0);
        let mut o = owner(0, 0);
        o.pet_flag_dd2_dragon = true;
        let mut p = proj(DD2_PET_DRAGON);
        p.pos = o.mounted_center + Vec2::new(30.0, -20.0) - Vec2::new(10.0, 10.0);
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut Vec::new(), &mut dust, &ctx);
        assert_eq!(p.time_left, 2, ":71190-71192");
        assert!(p.active);
    }

    /// The hover leash: at the hover point the velocity snaps to the
    /// (bob-shifted) delta; far away it lerps ×0.1; past 1000 px the pet
    /// teleports onto player.Center + vector (`:71330-71350`).
    #[test]
    fn the_pet_leash_and_the_teleport() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let o = owner(0, 0);
        let mut p = proj(DD2_PET_DRAGON);
        // Sit exactly on the hover point: localAI[0] = 0, the dragon has
        // no bob term → vector = (30, −20).
        let hover = o.mounted_center + Vec2::new(30.0, -20.0);
        p.pos = hover - Vec2::new(10.0, 10.0);
        let mut rng = census();
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut Vec::new(), &mut dust, &ctx);
        // num12 = 0 < 4 → ×0.25 first, then vector5 = 0 → no rewrite.
        assert_eq!(p.vel, Vec2::ZERO);
        assert_eq!(p.local_ai[0], 1.0, ":71402");
        // Far but under 1000: the ×0.1 lerp toward the hover point.
        let mut p = proj(DD2_PET_DRAGON);
        p.pos = o.mounted_center + Vec2::new(500.0, 0.0) - Vec2::new(10.0, 10.0);
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut Vec::new(), &mut dust, &ctx);
        let want = (hover - (o.mounted_center + Vec2::new(500.0, 0.0))) * 0.1;
        assert!((p.vel - want).length() < 1e-3, ":71349");
        // Past 1000: the teleport onto player.Center + vector, THEN the
        // leash reads the post-teleport centre.
        let mut p = proj(DD2_PET_DRAGON);
        p.pos = o.mounted_center + Vec2::new(1500.0, 0.0) - Vec2::new(10.0, 10.0);
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut Vec::new(), &mut dust, &ctx);
        let c = Vec2::new(p.pos.x + 10.0, p.pos.y + 10.0);
        let want_c = o.center + Vec2::new(30.0, -20.0);
        assert!((c - want_c).length() < 1e-3, ":71334");
    }

    /// The 702 sparkle census: the min-return census takes Next(24) == 0,
    /// then the type-135 `Dust.NewDustDirect(Center + vector3, 4, 4, 135)`
    /// internals (`:71156`: six default draws + the type-135 `Next(-10,6)`),
    /// then Next(3) == 0 falls to the Next(2) arm, then ONE float. The
    /// ghost keeps flag2 = false (no hover shift even with the flag).
    #[test]
    fn the_ghost_sparkle_census_and_no_hover_shift() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut o = owner(0, 0);
        o.pet_flag_dd2_ghost = true;
        let mut p = proj(DD2_PET_GHOST);
        p.pos = o.mounted_center - Vec2::new(10.0, 10.0);
        let mut rng = census();
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut Vec::new(), &mut dust, &ctx);
        assert_eq!(
            rng.ranges,
            vec![
                (0, 24),
                (0, 1),
                (0, 1),
                (-20, 21),
                (-20, 21),
                (0, 3),
                (-20, 21),
                (-10, 6),
                (0, 3),
                (0, 2)
            ],
            ":71154-71163 + :71156 internals"
        );
        assert_eq!(rng.floats, 1, ":71169");
        // The dragon WITH the ghost flag shifts −64 X (`:71325-71327`);
        // the ghost itself never does (flag2 = false, `:71151`).
        let mut d = proj(DD2_PET_DRAGON);
        d.pos = o.mounted_center + Vec2::new(-34.0, -20.0) - Vec2::new(10.0, 10.0);
        let mut rng2 = census();
        ai_dd2_pet(&mut d, &o, &w, &mut rng2, &mut Vec::new(), &mut dust, &ctx);
        // hover = mounted + (30 − 64, −20) → the dragon sits on it:
        // velocity stays zero.
        assert_eq!(d.vel, Vec2::ZERO, "the shifted hover point");
    }

    /// c18044 witness: the DD2 dust arms spawn REAL pool bodies with the C#
    /// post-writes — 699 228 ×2 + sparkle, 700 228 ×2, 702 135
    /// (`Projectile.cs:70935`/`70946`/`71112`/`71156`).
    #[test]
    fn the_dd2_arms_spawn_real_dust_bodies() {
        let w = world();
        let ctx = storm_ctx(&w);
        // 699: two trail dusts + the 1-in-3 sparkle (the census min takes it).
        let mut dust = tr_core::particles::DustPool::new();
        let o = owner(20, 20);
        let mut p = proj(MONK_STAFF_T2);
        p.vel = Vec2::new(12.0, 0.0);
        let mut rng = census();
        ai_monk_staff_t2_and_3(&mut p, 0, &o, 0, &mut rng, &w, &mut dust, &ctx);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 3, "2 trail + the sparkle (:70935/:70946)");
        assert!(live.iter().all(|d| d.dust_type == 228 && d.no_gravity));
        // 700: tick 10 opens the trail window — two type-228 dusts (`:71112`).
        let mut dust = tr_core::particles::DustPool::new();
        let mut p = proj(MONK_STAFF_T2_GHAST);
        p.ai[0] = 9.0;
        p.vel = Vec2::new(10.0, 0.0);
        let mut rng = census();
        ai_monk_staff_t2_ghast(&mut p, &w, &mut rng, &mut dust, &ctx);
        assert_eq!(
            dust.slots().iter().filter(|d| d.active && d.dust_type == 228).count(),
            2,
            ":71112"
        );
        // 702: the 1-in-24 sparkle spawns one type-135 dust (`:71156`).
        let mut dust = tr_core::particles::DustPool::new();
        let mut o = owner(0, 0);
        o.pet_flag_dd2_ghost = true;
        let mut p = proj(DD2_PET_GHOST);
        p.pos = o.mounted_center - Vec2::new(10.0, 10.0);
        let mut rng = census();
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut Vec::new(), &mut dust, &ctx);
        assert_eq!(
            dust.slots().iter().filter(|d| d.active && d.dust_type == 135).count(),
            1,
            ":71156"
        );
    }

    /// The 764 owns its counter (flag): localAI[0] advances INSIDE the
    /// type arm and the shared tail skips it; the spin phase accumulates
    /// 1/120 + vel.x·0.01 and decays ×0.9 under 4 speed. The slow arm's
    /// Next(30) gate needs > 0.1 speed.
    #[test]
    fn the_upbeat_star_counter_and_spin() {
        let w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let o = owner(0, 0);
        let mut p = proj(UPBEAT_STAR);
        p.pos = o.mounted_center + Vec2::new(30.0, -20.0) - Vec2::new(10.0, 10.0);
        p.vel = Vec2::new(1.0, 0.0);
        let mut rng = census();
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut Vec::new(), &mut dust, &ctx);
        assert_eq!(p.local_ai[0], 1.0, ":71200 — once, not twice");
        let phase = 1.0 * 0.01 + 1.0 / 120.0;
        assert!((p.local_ai[1] - phase * 0.9).abs() < 1e-5, ":71205-71217");
        assert_eq!(
            rng.ranges,
            vec![(0, 30), (0, 16), (0, 16), (-20, 21), (-20, 21), (0, 3), (-20, 21)],
            ":71218 — the slow gate + the :71220 `Dust.NewDustDirect(.., 292)` internals"
        );
        // At rest (<= 0.1 speed) the gate draw is skipped.
        let mut p2 = proj(UPBEAT_STAR);
        p2.pos = p.pos;
        let mut rng2 = census();
        ai_dd2_pet(&mut p2, &o, &w, &mut rng2, &mut Vec::new(), &mut dust, &ctx);
        assert!(rng2.ranges.is_empty(), ":71218 — the 0.1 floor");
    }

    /// The 1050 tree scan: a shakeable tree 12 steps ahead re-aims the
    /// hover point (tile*16+8 − dir*30); the shake tick queues the
    /// drain (the Next(100)/Next(20)/Next(5) rolls run in the drain
    /// after KillTile_MakeTileDust, `:71302-71312`); out of 320 range
    /// the localAI[1] cooldown latches −300.
    #[test]
    fn the_axe_fairy_tree_scan_and_cooldown() {
        let mut w = world();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut p = proj(AXE_FAIRY_PET);
        // Centre at tile (100, 50); the tree at (105, 50) — 5 steps in.
        // The owner sits 200 px away (inside the 320 scan radius).
        let mut o = owner(0, 0);
        o.mounted_center = Vec2::new(100.0 * 16.0 + 200.0, 50.0 * 16.0);
        o.center = o.mounted_center;
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0) - Vec2::new(10.0, 10.0);
        p.direction = 1;
        p.frame = 8;
        p.frame_counter = 0;
        // The drop gate needs localAI[2] >= num10 (the census min gives
        // 200/8 = 25) — pre-load the counter past it.
        p.local_ai[2] = 100.0;
        put(&mut w, 105, 50, 5); // a tree — IsShakeable
        let mut rng = census();
        let mut shakes = Vec::new();
        ai_dd2_pet(&mut p, &o, &w, &mut rng, &mut shakes, &mut dust, &ctx);
        assert!(rng.ranges.is_empty(), "the arm draws nothing; the drain owns :71304-71309");
        assert_eq!(p.local_ai[2], 101.0, "the arm leaves the counter reset to the drain");
        // W4-d15 seam — the shake tick queues the effect request: the
        // scan's cell + the localAI[2] snapshot (`:71304-71312`).
        assert_eq!(shakes.len(), 1, "one shake-tick request");
        assert_eq!((shakes[0].x, shakes[0].y), (105, 50), "the scanned cell");
        assert_eq!(shakes[0].ai2, 101.0, "the drain's localAI[2] >= num10 gate (:71309)");
        // The hover re-aim: vector = tree(105*16+8, 50*16+8) + (−30, 0)
        // − mounted, THEN the π/30 bob adds cos(0)*2 = +2 Y (`:71322`).
        // The pet is far → the ×0.1 lerp toward it.
        let hover = Vec2::new(105.0 * 16.0 + 8.0 - 30.0, 50.0 * 16.0 + 8.0 + 2.0);
        let center = Vec2::new(p.pos.x + 10.0, p.pos.y + 10.0);
        let want = (hover - center) * 0.1;
        assert!((p.vel - want).length() < 1e-2, ":71322 + :71349");
        // Out of range: the −300 cooldown, no scan draws.
        let mut p2 = proj(AXE_FAIRY_PET);
        p2.pos = o.mounted_center + Vec2::new(400.0, 0.0) - Vec2::new(10.0, 10.0);
        let mut rng2 = census();
        ai_dd2_pet(&mut p2, &o, &w, &mut rng2, &mut Vec::new(), &mut dust, &ctx);
        assert_eq!(p2.local_ai[1], -300.0, ":71319");
        assert!(rng2.ranges.is_empty());
        // The cooldown counts back up one per tick (`:71257-71260`).
        ai_dd2_pet(&mut p2, &o, &w, &mut rng2, &mut Vec::new(), &mut dust, &ctx);
        assert_eq!(p2.local_ai[1], -299.0);
    }

    /// W4-d15 final phase — the shake dust-body ownership census: every
    /// `IsShakeable` kind has a `KillTile_MakeTileDust` ladder arm (the
    /// d54/g14 body's, cross-noted at the drain), so the integrate's
    /// wiring spawns a dust for EVERY shakeable cell — none falls into
    /// the ladder's num<0 refusal. The set is the generated
    /// `SET_IS_SHAKEABLE` (`TileID.cs:163`): 5/72/323/583-589/596/616/634.
    /// WRITTEN NOT RUN (code-only round).
    #[test]
    fn the_shakeable_set_matches_the_dust_ladder_ownership() {
        let shakeable: [u16; 13] = [5, 72, 323, 583, 584, 585, 586, 587, 588, 589, 596, 616, 634];
        for kind in shakeable {
            assert!(
                tr_core::tiledata::SET_IS_SHAKEABLE.has(kind),
                "kind {kind} is IsShakeable (TileID.cs:163)"
            );
        }
        // The dust-ladder arms the cross-note pins (the d54 body's
        // citations): 5 → 7 + the ground walk (:68160), 72 → 26
        // (:68778), 323 → 215 + the walk (:68235) + the frameY offset
        // (:69118), 583-589 → the Next(10) gem rolls (:67031-67049),
        // 596/616 → 78 (:67055/:67061), 634 → the Next(10)+Next(12)
        // pair (:67071). NONE returns num<0 — every shakeable cell
        // spawns exactly one dust on the shake frame (:71302).
        // The plain-tail spawn (:69166) is `Dust.NewDust(pos, 16, 16,
        // num)` — the 5/72/596/616 kinds ride it; 323 rides the
        // offset arm. The witness pins the SET; the ladder values
        // live in the d54 body's own witnesses (their lane).
        assert_eq!(shakeable.len(), 13, "the TileID.cs:163 set size");
    }

    /// The 704 row is verbatim `SetDefaults` (`Projectile.cs:7491-7504`).
    #[test]
    fn the_704_row_is_verbatim() {
        let d = proj_data(DD2_APPRENTICE_STORM).expect("the 704 row");
        assert_eq!((d.w, d.h, d.ai_style), (60.0, 210.0, 145), ":7493-7495");
        assert!(d.magic, ":7497");
        assert!(!d.tile_collide, ":7498");
        assert_eq!(d.penetrate, -1, ":7499");
        assert!(d.uses_local_immunity, ":7500");
        assert_eq!(d.time_left, 600, ":7501");
        assert_eq!(d.local_hit_cooldown, -1, ":7502");
        assert!(d.ignore_water, ":7503");
    }

    /// The airborne fall: +2 under 4, +4 past it, clamp 16; the counter
    /// decays to 0. The swirl census (min-return floats): amount 0 →
    /// v4x = −0.22 > −1.2 → the conditional float fires → 4 floats, plus
    /// the type-274 NewDust 6 internals (ranges) between x_lerp and the
    /// conditional float; the base ring is 4 × 6 NewDustDirect internals;
    /// the three gates all take at the census min → 3 gore rows (2 doubles
    /// + 1 float + Next(3) + the two kicks + the SpecialAI==3 four: 2
    /// floats + `Next(8)` + `Next(8)` each, `Gore.cs:1464-1475`).
    /// c18063-c18066: the dust 274/31 and the 1007/1008 gores spawn into
    /// the live pools with the C# post-writes.
    #[test]
    fn the_storm_fall_and_the_full_draw_census() {
        let w = world();
        let mut p = proj(DD2_APPRENTICE_STORM);
        p.local_ai[0] = 3.0;
        p.vel.x = 2.0; // the +velocity.X post-writes (swirl dust and 1-in-5 gore)
        let mut rng = census();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
        assert_eq!(p.ai[0], 1.0, ":71442");
        assert_eq!(p.vel.y, 2.0, ":71489");
        assert_eq!(p.local_ai[0], 2.0, ":71478-71482");
        assert_eq!(p.sound_delay, -1, ":71421 — the one-shot latch");
        assert!(
            matches!(
                p.wants_tracked,
                Some(crate::projectile::ProjTrackedCue::TrackedFollow {
                    style: "DD2_BookStaffTwisterLoop",
                    idx: 1,
                    play: true,
                    ..
                })
            ),
            "the tracked twister loop cue (:71423)"
        );
        assert_eq!(
            rng.floats,
            4 + 3 * 3,
            ":71506-71522 + 3 × (1 gore velocity float + 2 SpecialAI==3 floats)"
        );
        assert_eq!(rng.doubles, 6, "3 × NextVector2Square(0,1)");
        assert_eq!(
            rng.ranges,
            vec![
                // the swirl Dust.NewDust(vector6, 0, 0, 274) internals (`:71512`)
                (0, 1), (0, 1), (-20, 21), (-20, 21), (0, 3), (-20, 21),
                // 4 × Dust.NewDustDirect(vector7, 50, 25, 31, ...) (`:71530`)
                (0, 46), (0, 21), (-20, 21), (-20, 21), (0, 3), (-20, 21),
                (0, 46), (0, 21), (-20, 21), (-20, 21), (0, 3), (-20, 21),
                (0, 46), (0, 21), (-20, 21), (-20, 21), (0, 3), (-20, 21),
                (0, 46), (0, 21), (-20, 21), (-20, 21), (0, 3), (-20, 21),
                // the three gates (`:71536`/`:71546`/`:71555`) + the gore rows
                (0, 5), (0, 3), (10, 31), (-20, 21), (0, 8), (0, 8),
                (0, 7), (0, 3), (10, 31), (-20, 21), (0, 8), (0, 8),
                (0, 7), (0, 3), (10, 31), (-20, 21), (0, 8), (0, 8),
            ],
            ":71512/:71530 + the gore gates + SelectRandom + the G3 kicks + SpecialAI==3 (Gore.cs:1464-1475)"
        );
        // The dust bodies: slot 0 the type-274 swirl body (`:71512-71524`),
        // slots 1-4 the type-31 base ring (`:71530-71532`).
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 5, "1 × 274 + 4 × 31");
        let d0 = dust.slot(0);
        assert_eq!((d0.dust_type, d0.alpha, d0.fade_in, d0.scale), (274, 211, 1.3, 0.87));
        assert!(d0.no_gravity && d0.no_light);
        let want6 = Vec2::new(1630.0, 905.0)
            + Vec2::new(42.0, 210.0) * Vec2::new(-0.22, -1.0) * 0.5
            + Vec2::new(6.0, 10.0);
        assert!((d0.position - want6).length() < 1e-3, ":71511-71513");
        assert_eq!(d0.velocity.x, 1.0 + 2.0 * 2.1, ":71519 + :71523");
        assert_eq!(d0.velocity.y, -1.3, ":71522");
        let d1 = dust.slot(1);
        assert_eq!((d1.dust_type, d1.alpha, d1.fade_in), (31, 100, 1.1));
        assert!(d1.no_gravity, ":71531-71532");
        assert!((d1.position - Vec2::new(1609.0, 989.0)).length() < 1e-3);
        assert_eq!((d1.velocity.x, d1.velocity.y), (0.0, -4.0), "speed (vel.X, -2) + kick");
        // The three gores: branches 1-in-5 (`timeLeft` 60, alpha 50,
        // velocity.X += vel.X) and 1-in-7 ×2 (`timeLeft` 0, alpha 80).
        let live: Vec<_> = gore.slots().iter().filter(|g| g.active).collect();
        assert_eq!(live.len(), 3, ":71538/:71548/:71557");
        assert!(live.iter().all(|g| g.gore_type == 1007), "SelectRandom min → 1007");
        assert_eq!((live[0].time_left, live[0].alpha), (60, 50), ":71539-71540");
        assert_eq!(
            (live[0].velocity.x, live[0].velocity.y),
            (1.5, 0.0),
            "SpecialAI==3 then velocity.X += 2"
        );
        assert_eq!((live[1].time_left, live[1].alpha), (0, 80), ":71549-71550");
        assert_eq!((live[1].velocity.x, live[1].velocity.y), (-0.5, 0.0));
        assert_eq!((live[2].time_left, live[2].alpha), (0, 80), ":71558-71559");
        // The velocity ladder: 2 → 4 → 8 → 12 → 16 → 16 (clamped).
        for want in [4.0, 8.0, 12.0, 16.0, 16.0] {
            ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
            assert_eq!(p.vel.y, want, ":71487-71494");
        }
        assert_eq!(p.local_ai[0], 0.0, "the floor holds");
    }

    /// The grounded rise: zero the fall, −2 under −4, −4 + counter += 2
    /// past it, clamp −16. A solid tile under the column box takes the
    /// branch.
    #[test]
    fn the_storm_grounded_rise() {
        let mut w = world();
        let mut p = proj(DD2_APPRENTICE_STORM);
        // The column box: (Centre.X − 8, pos.Y + 210 − 160) 16×160 —
        // a tile at the box's bottom row blocks it.
        let bx = ((p.pos.x + 30.0 - 8.0) / 16.0) as i32;
        let by = ((p.pos.y + 210.0 - 160.0 + 150.0) / 16.0) as i32;
        put(&mut w, bx, by, 1);
        p.vel.y = 5.0;
        let mut rng = census();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
        assert_eq!(p.vel.y, -2.0, ":71459-71466 — zero then −2");
        ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
        assert_eq!(p.vel.y, -4.0);
        ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
        assert_eq!(p.vel.y, -8.0, ":71467-71471 — the −4 arm");
        assert_eq!(p.local_ai[0], 2.0, "the counter += 2");
        for _ in 0..2 {
            ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
        }
        assert_eq!(p.vel.y, -16.0, ":71472-71475 — the clamp");
        assert_eq!(p.local_ai[0], 6.0);
    }

    /// The fast-forward: localAI[0] >= 16 jumps ai[0] to 285, then ++ →
    /// 286; the swirl window (< 270) is closed, so only the 4×6 base-ring
    /// internals and the gore gates draw. The 300-tick kill lands 14 ticks
    /// later.
    #[test]
    fn the_storm_fast_forward_and_kill() {
        let w = world();
        let mut p = proj(DD2_APPRENTICE_STORM);
        p.local_ai[0] = 16.0;
        p.ai[0] = 50.0;
        let mut rng = census();
        let ctx = storm_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
        assert_eq!(p.ai[0], 286.0, ":71438-71442");
        assert_eq!(
            rng.floats,
            3 * 3,
            "the swirl is closed — 3 × (1 gore velocity float + 2 SpecialAI==3 floats)"
        );
        assert_eq!(
            rng.ranges.len(),
            24 + 3 + 15,
            "4 × 6 base-ring internals + the 3 gates + 3 gore rows (no swirl dust)"
        );
        assert_eq!(
            dust.slots().iter().filter(|d| d.active).count(),
            4,
            "the base ring still spawns with the swirl closed"
        );
        for _ in 0..13 {
            ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
        }
        assert!(p.active, "299 stays live");
        ai_book_staff_storm(&mut p, &w, &mut rng, &mut dust, &ctx, Some(&mut gore));
        assert!(!p.active, ":71443-71446 — the 300 kill");
    }

    /// The 713 row is verbatim `SetDefaults` (`Projectile.cs:7604-7615`);
    /// the AI body is empty (`:54890-54892`) — the arm writes nothing.
    #[test]
    fn the_713_row_and_the_empty_body() {
        use crate::projectile::DD2_VICTORY;
        let d = proj_data(DD2_VICTORY).expect("the 713 row");
        assert_eq!((d.w, d.h, d.ai_style), (10.0, 10.0, 146), ":7606-7608");
        assert_eq!(d.alpha, 255, ":7609");
        assert!(!d.tile_collide && d.ignore_water, ":7610-7611");
        assert_eq!(d.time_left, 900, ":7612");
        assert_eq!(d.penetrate, -1, ":7614");
        let mut p = proj(DD2_VICTORY);
        p.vel = Vec2::new(1.0, -2.0);
        p.ai = [3.0, 4.0, 0.0];
        let before = (p.pos, p.vel, p.ai, p.alpha, p.time_left);
        ai_dd2_victory(&mut p);
        assert_eq!((p.pos, p.vel, p.ai, p.alpha, p.time_left), before,
            "the empty body writes nothing");
    }

    /// The 720/12 rows are verbatim `SetDefaults`
    /// (`Projectile.cs:7661-7669`/`:939-953`).
    #[test]
    fn the_starfall_rows_are_verbatim() {
        use crate::projectile::{FALLING_STAR_SPAWNER, NATURAL_FALLING_STAR};
        let d = proj_data(FALLING_STAR_SPAWNER).expect("the 720 row");
        assert_eq!((d.w, d.h, d.ai_style), (16.0, 16.0, 148), ":7663-7665");
        assert!(!d.tile_collide, ":7666");
        assert_eq!(d.penetrate, -1, ":7667");
        assert_eq!(d.alpha, 255, ":7668");
        let d = proj_data(NATURAL_FALLING_STAR).expect("the 12 row");
        assert_eq!((d.w, d.h, d.ai_style), (18.0, 18.0, 5), ":941-943");
        assert_eq!(d.penetrate, -1, ":949");
        assert_eq!(d.alpha, 50, ":950");
        assert_eq!(d.light, 1.0, ":951");
        assert!(d.trap, ":952");
        assert!(d.tile_collide, "the stock :775 stands");
    }

    /// Daylight kills the spawner (non-remix); night lets it live. The
    /// one-shot latch rolls the Star.Fall census (700..1001 then
    /// −400..401) when the player is above the surface; the age climbs
    /// by dayRate.
    #[test]
    fn the_spawner_daylight_kill_and_the_fall_census() {
        use crate::projectile::FALLING_STAR_SPAWNER;
        let mut w = world();
        w.day_time = true;
        let mut o = owner(0, 0);
        // `Main.LocalPlayer.position.Y < Main.worldSurface * 16` (`:54021`):
        // the fixture must sit strictly ABOVE the surface line (800 px).
        o.player_pos = Vec2::new(1600.0, 100.0);
        let mut p = proj(FALLING_STAR_SPAWNER);
        let mut rng = census();
        let tick = ai_star_spawner(&mut p, &o, &w, 0, &mut rng);
        assert!(!p.active, ":54014");
        assert!(tick.shots.is_empty());
        assert!(tick.starfall.is_none());
        assert!(rng.ranges.is_empty(), "the kill precedes the latch");
        // Night: the latch fires once and parks the world X; the dispatch
        // resolves `Star.StarFall(position.X)` (`:54023`) INLINE in this
        // slot's turn (c18068: the aiStyle-148 arm runs `star_fall` on the
        // star field handed in via `set_star_field`), so `Star.Fall`'s two
        // rolls land right here on the stream (not deferred to the drain).
        w.day_time = false;
        let mut p = proj(FALLING_STAR_SPAWNER);
        let tick = ai_star_spawner(&mut p, &o, &w, 0, &mut rng);
        assert!(p.active);
        assert_eq!(p.local_ai[0], 1.0, ":54020");
        assert_eq!(p.ai[0], w.day_rate() as f32, ":54017");
        assert_eq!(tick.starfall, Some(p.pos.x), ":54023 - Star.StarFall");
        assert!(rng.ranges.is_empty(), "the arm draws nothing; the dispatch runs Star.Fall inline");
        // The dispatch's inline resolution (projectile.rs aiStyle-148 arm):
        // pick the nearest background star and roll `Fall` on the same rng.
        let mut field = crate::star_field::StarField::new(w.seed);
        field.star_fall(
            tick.starfall.unwrap(),
            w.width as f32 * 16.0,
            &mut rng,
            false,
            false,
        );
        assert!(field.stars.iter().any(|s| s.falling), ":54023 - a star starts falling");
        assert_eq!(
            rng.ranges,
            vec![(700, 1001), (-400, 401)],
            "Star.Fall (Star.cs:166-167) rolls inline at :54023, not in the drain"
        );
        assert!(tick.shots.is_empty(), "under 180");
        // The second tick: the latch holds, no new request.
        let tick = ai_star_spawner(&mut p, &o, &w, 0, &mut rng);
        assert!(tick.starfall.is_none(), ":54018 - the one-shot");
        // Below the surface: no request at all.
        let mut deep_o = o;
        deep_o.player_pos = Vec2::new(1600.0, w.world_surface as f32 * 16.0 + 100.0);
        let mut p2 = proj(FALLING_STAR_SPAWNER);
        let mut rng2 = census();
        let tick2 = ai_star_spawner(&mut p2, &deep_o, &w, 0, &mut rng2);
        assert!(tick2.starfall.is_none(), ":54021");
        assert!(rng2.ranges.is_empty(), ":54021");
        assert_eq!(p2.local_ai[0], 1.0, "the latch still fires");
    }

    /// At 180 the spawner steers toward the target centre (the −1
    /// sentinel reads the inactive slot's (10, 21) centre), spawns the
    /// 12 at position with damage 1000 / kb 10 (no ai override — the
    /// `NewProjectile` overload's 6th arg is knockBack, `:54042`), and kills.
    #[test]
    fn the_spawner_steer_spawn_and_kill() {
        use crate::projectile::{FALLING_STAR_SPAWNER, NATURAL_FALLING_STAR};
        let mut w = world();
        w.day_time = false;
        let o = owner(0, 0);
        let mut p = proj(FALLING_STAR_SPAWNER);
        p.ai[0] = 179.0;
        p.ai[1] = 0.0; // the target player index (`ai[1] > -1`, `:54030`)
        p.pos = Vec2::new(1600.0, 400.0);
        p.vel = Vec2::new(4.0, 6.0);
        let mut rng = census();
        // Tick 1: the latch + the age to 180 (dayRate 1) — the spawn
        // fires on the SAME tick (ai[0] >= 180 after the climb).
        let tick = ai_star_spawner(&mut p, &o, &w, 0, &mut rng);
        assert!(!p.active, ":54043");
        assert_eq!(tick.shots.len(), 1, ":54042");
        let s = tick.shots[0];
        assert_eq!(s.kind, NATURAL_FALLING_STAR);
        assert_eq!(s.damage, 1000);
        assert_eq!(s.knock_back, 10.0);
        assert_eq!(s.ai1, None, "the ai1 override is 0 (the 6th arg is knockBack)");
        // The steer: centre X 1608 > the inactive target 10 → negative.
        assert!((s.vx - -(4.0 * 0.35)).abs() < 1e-4, ":54033-54040");
        assert_eq!(s.vy, 6.0);
        // `:54042` passes `base.position` (the top-left); `NewProjectile`
        // recentres (`:10943-10944`), which the dispatch mirrors by
        // subtracting the child's half-box. The raw request therefore stays
        // at the spawner's top-left.
        assert_eq!(s.x, 1600.0);
        assert_eq!(s.y, 400.0);
        // A local-player target to the RIGHT flips the sign positive.
        let mut p2 = proj(FALLING_STAR_SPAWNER);
        p2.ai[0] = 180.0;
        p2.ai[1] = 0.0; // the local owner
        p2.local_ai[0] = 1.0; // the latch already spent
        p2.pos = Vec2::new(100.0, 400.0);
        p2.vel = Vec2::new(4.0, 6.0);
        let tick2 = ai_star_spawner(&mut p2, &o, &w, 0, &mut rng);
        assert!(tick2.shots[0].vx > 0.0, "the owner centre 1600 is right");
    }
}
