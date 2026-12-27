//! W4-e7 DOC-SWEEP lane 23 (strike half) — the Snapping Stone accessory
//! trio's strike machine: `Projectile.TryMakingSnappingStoneStrike`
//! (`Projectile.cs:14275-14393`) plus the `ParticleOrchestrator` visual
//! census (the `prefix.rs` cite-skip convention: the port has no particle
//! renderer, but every `Main.rand` draw the spawn bodies consume is
//! replayed here in the C#'s order so the shared-stream interleave stays
//! exact).
//!
//! The trio: Snapping Stone 6167 (`accSnappingStone`, the ranged strike,
//! `snappingType` 0), Pyroclast 6178 (`accPyroclast`, melee, type 1),
//! Armlet of Ruin 6179 (`accArmletOfRuin`, summon, type 2). The flags /
//! cooldown / ready lights landed in `player.rs` + `player_lights_b.rs`
//! (`5ae32127`); this module arms the 360-tick cooldown (`:14311-14312`) the
//! countdown (`Player.Update_SnappingStone`, `Player.cs:28600-28625`)
//! ticks down, spawns the 1121/1131/1132 effect projectiles and adds the
//! `dmg += num13` bonus (`:14364-14380`).
//!
//! Call sites:
//! * melee — `Player.ProcessHitAgainstNPC` (`Player.cs:44781-44784`),
//!   accPyroclast → type 1. WIRED in `world_sim/editing.rs`'s
//!   `resolve_melee_strike`, between the crit roll (`:44740`) and
//!   `Main.DamageVar` (`:44785`) — the strike's bonus rides the pre-variance
//!   `dmg`, exactly the C#'s order.
//! * projectile — `Damage_PVE_Inner` (`Projectile.cs:13366-13377`):
//!   `(melee || ranged) & ownedBySomeone` + accPyroclast → type 1,
//!   `ranged & ownedBySomeone` + accSnappingStone → type 0,
//!   `changes.AddProjectileTagDamage & ownedBySomeone` + accArmletOfRuin →
//!   type 2. The three gates (with the `ownedBySomeone` gate, `:12548`) live
//!   in `pve_strike_types` below; `projectile.rs::damage_pve` calls it
//!   (after the yoyo doublings `:13352-13365`, before the `:13378` switch). The type-2 gate reads the
//!   tag stack's `ModifyHit` result — the SAME `changes` computation the
//!   damage math ran at `:12877-12888` (the C# computes `changes` once at
//!   `:12877-12878`; the port's `tag_damage_for` must thread out the
//!   `AddProjectileTagDamage` flag so no second `ModifyHit` walk / no
//!   doubled whip-tag crit draw is needed when the call is wired).
//! * recharge — `Update_SnappingStone`'s zero-crossing
//!   (`Player.cs:28607-28624`), called at `Player.cs:24742`. WIRED in
//!   `world_sim/player.rs`: the first worn member wins (Item30 / Item20 /
//!   Item28 at `MountedCenter`) and its recharge burst's draws replay.
//!
//! Deliberate folds (recorded, research/102 §1):
//! * `owner != Main.myPlayer` (`:14280`) folds to the port's local-owner
//!   gate — the callers only run for locally-simulated hits.
//! * `FindTargetWithLineOfSight`'s `ignoreTargets.Contains(i)`
//!   (`:46455`) is an NPC-index skip list; the shared port helper's
//!   `immune` parameter is the per-slot local-immunity row instead, so
//!   this module carries its own scan wrapper (the `:46448-46476` body
//!   with the index-list skip AND the `targeter is Projectile` guard's
//!   `localNPCImmunity[i] != 0` skip `:46461-46464`, reusing
//!   `chaseable`/`npc_center`/`can_hit`). The melee site's targeter is
//!   the Player (`Player.cs:44783`) — `projectile == null`, so the row is
//!   empty there; the PVE sites' targeter is the firing Projectile
//!   (`Projectile.cs:13368/13372/13376`), so the slot's immunity row
//!   rides [`try_making_snapping_stone_strike_with_immunity`].
//! * The particle VISUALS are the documented skip; the RNG draws are kept
//!   (the census below). The melee, PVE and recharge callers hand the strike
//!   the live `(&mut DustPool, &SpawnCtx)` and the particle bodies run
//!   through the `orch_dust` spawners (`Dust.NewDust` cull + pressure bands
//!   + slot occupancy, `Dust.cs:102-158`); the PVE walk threads the borrow
//!   through `projectile.rs::damage_pve_dust`. The six-draw replay
//!   (`new_dust_draws`, the `prefix.rs` pool assumption) remains only for
//!   dust-free seams/tests. `ChildSafety.Disabled = true`
//!   (`ChildSafety.cs:15`) kills the dangerous-dust branch.
//! * The `Spawn_*` bodies' own sounds (Item72 `:605`, PyroclasticStone
//!   `:659`, ArmletOfRuin `:746`) and the owner-side cue draw their case-2
//!   `Main.rand.Next(-6, 7)` pitch roll inline at the C# position; the
//!   queued `StrikeSound` carries the roll (`pitch_roll`) and the drain
//!   plays it pre-pitched (no second gameplay draw). The 206/207 styles
//!   have no bank cue yet (the façade returns `None` after the same draws —
//!   a bank gap, not a behaviour gap).

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::particles::{DustPool, SpawnCtx};
use tr_core::unified_random::UnifiedRandom;
use tr_core::World;

use crate::npc::Npc;
use crate::orch_dust::InvokedPlayer;
use crate::player::Player;
use crate::projectile::{
    can_hit, chaseable, npc_center, ProjectilePool, SNAPPING_STONE_EFFECT,
    SNAPPING_STONE_MELEE_EFFECT, SNAPPING_STONE_SUMMON_EFFECT,
};
use crate::sound::Listener;

/// The draw surface the strike machine needs on top of [`DropRng`]:
/// `Next(max)` and `NextFloatDirection`. The PVE walk threads
/// `&mut dyn DropRng` (the pool's tests pass `FastRandom`), so the machine
/// is generic over this trait. The blanket impl expresses both through
/// `next_range`/`next_float` — for `UnifiedRandom` these are the SAME
/// single `Sample()` step as `next_max`/`next_float_direction`
/// (`next_range(0, max)` = `(sample * max) as i32`, `next_float() * 2 - 1`
/// = `(sample as f32) * 2 - 1`), so the stream advance is exact; the
/// production path always passes the named `UnifiedRandom` stream.
pub(crate) trait StrikeRng: DropRng {
    fn strike_next_max(&mut self, max: i32) -> i32 {
        self.next_range(0, max)
    }
    fn strike_next_float_direction(&mut self) -> f32 {
        self.next_float() * 2.0 - 1.0
    }
}

impl<T: DropRng + ?Sized> StrikeRng for T {}

/// One queued strike sound: the `SOUND_STYLES` name, the world position,
/// the C# call's `pitchOffset` and `volumeScale` (`SoundEngine.cs:88-99`),
/// and the case-2 pitch roll when it was drawn inline at the C# sound site.
/// The pool cannot borrow the audio mid-walk, so the cue plays at the drain
/// (`drain_striking_sounds`) on the hitting lane's stream — the S1-E-21c
/// queue→drain convention; because the `Main.rand.Next(-6, 7)` roll is
/// already in `pitch_roll`, the drain consumes nothing on the gameplay
/// stream, keeping the C#'s sound-before-dust interleave exact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StrikeSound {
    pub style: &'static str,
    pub x: f32,
    pub y: f32,
    pub pitch_offset: f32,
    pub volume_scale: f32,
    /// The case-2 `Main.rand.Next(-6, 7)` pitch roll (`LegacySoundPlayer.cs:632`)
    /// when it was drawn INLINE at the C# sound site (the particle bodies'
    /// `Item72`/`PyroclasticStone`/`ArmletOfRuin` before their dust loops and
    /// the owner-side cue at `Projectile.cs:14383-14392`) — the drain replays
    /// it through `Audio::play_proj_sound_prepitched` without a second
    /// gameplay draw. `None` when the caller plays the sound inline on the
    /// live stream (the recharge cue, `snapping_stone_recharge_play`).
    pub pitch_roll: Option<i32>,
}

/// Queue one strike cue at its C# `SoundEngine.PlaySound(SoundID.ItemN, ...)`
/// site (`Projectile.cs:14383-14392`, `ParticleOrchestrator.cs:605`/`:659`/
/// `:746`). A10-0031 / `LegacySoundPlayer.cs:369-399`, `:415-436`, `:632`:
/// the `PlaySound` gate (`soundVolume == 0`, worldgen/loading, `netMode ==
/// 2`, the 2500-px attenuation) runs BEFORE the case-2
/// `Main.rand.Next(-6, 7)` pitch roll. A refused play draws nothing and
/// queues no cue; `listener: None` (dust-free tests/seams) passes the gate
/// (`sound::sound_pitch_gate`, the `npc_ai_style75` convention).
#[allow(clippy::too_many_arguments)]
fn push_strike_sound<R: StrikeRng + ?Sized>(
    sounds: &mut Vec<StrikeSound>,
    style: &'static str,
    x: f32,
    y: f32,
    pitch_offset: f32,
    volume_scale: f32,
    listener: Option<Listener>,
    rng: &mut R,
) {
    // All six strike cues are `LegacySoundStyle(2, style)` (`SoundID.cs:454`-
    // `:830`), so the legacy type is 2 (`sound_pitch_gate` truncates x/y like
    // `SoundEngine.cs:90`).
    if !crate::sound::sound_pitch_gate(2, x, y, listener) {
        return;
    }
    sounds.push(StrikeSound {
        style,
        x,
        y,
        pitch_offset,
        volume_scale,
        pitch_roll: Some(rng.next_range(-6, 7)),
    });
}

/// `Projectile.TryMakingSnappingStoneStrike` (`Projectile.cs:14275-14393`).
/// `targeter` is the hitting entity's box (the player for the melee site,
/// the projectile slot for the PVE site — the C# `Entity targeter`),
/// `victim` the struck NPC's index, `dmg` the pre-`DamageVar` damage the
/// bonus adds to (`ref int dmg`), `snapping_type` 0/1/2.
///
/// This is the player-targeter entry (`Player.cs:44783`): C#
/// `targeter is Projectile` (`:46452`) is false there, so
/// `projectile == null` and the scan skips no NPC for local immunity. The
/// PVE sites pass a Projectile as the targeter
/// (`Projectile.cs:13368/13372/13376`) and go through
/// [`try_making_snapping_stone_strike_with_immunity`] with the slot's
/// `localNPCImmunity` row.
///
/// The `owner != Main.myPlayer` half of the `:14280` gate folds into the
/// callers (local-only hits); the cooldown half is here. The sounds the
/// C# plays inline (the particle bodies' Item72/PyroclasticStone/
/// ArmletOfRuin + the owner-side Item30/Item20/Item43) are QUEUED on the
/// pool (`drain_striking_sounds`) with their case-2 pitch rolls already
/// drawn inline at the C# positions; the particle bodies also roll their
/// dust on the live pool when `dust` is `Some`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_making_snapping_stone_strike<R: StrikeRng + ?Sized>(
    pool: &mut ProjectilePool,
    world: &World,
    npcs: &mut [Npc],
    player: &mut Player,
    owner: u8,
    targeter: (f32, f32, f32, f32),
    victim: usize,
    dmg: &mut i32,
    snapping_type: u8,
    dust: Option<(&mut DustPool, &SpawnCtx)>,
    listener: Option<Listener>,
    rng: &mut R,
) {
    try_making_snapping_stone_strike_with_immunity(
        pool,
        world,
        npcs,
        player,
        owner,
        targeter,
        &[],
        victim,
        dmg,
        snapping_type,
        dust,
        listener,
        rng,
    );
}

/// [`try_making_snapping_stone_strike`] with the targeter projectile's
/// `localNPCImmunity` row (`Projectile.cs:46452/46461-46464`):
/// `targeter_immunity` is the slot's row
/// ([`ProjectilePool::local_immunity_slice`]); an empty slice is the C#
/// `projectile == null`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_making_snapping_stone_strike_with_immunity<R: StrikeRng + ?Sized>(
    pool: &mut ProjectilePool,
    world: &World,
    npcs: &mut [Npc],
    player: &mut Player,
    owner: u8,
    targeter: (f32, f32, f32, f32),
    targeter_immunity: &[i32],
    victim: usize,
    dmg: &mut i32,
    snapping_type: u8,
    dust: Option<(&mut DustPool, &SpawnCtx)>,
    listener: Option<Listener>,
    rng: &mut R,
) {
    // `:14280` — the cooldown gate (the myPlayer half folded, module doc).
    if player.acc_snapping_stone_cooldown > 0 {
        return;
    }
    let mut dust = dust;
    let ranged = snapping_type == 0;
    let melee = snapping_type == 1;
    let summon = snapping_type == 2;
    // `:14284-14307` — the per-class damage / bonus base / range.
    let mut proj_damage = 30;
    let mut max_range = 120.0f32;
    let max_strikes = 2;
    let mut bonus_base = 40;
    let bonus_per_miss = 10;
    if ranged {
        proj_damage = (proj_damage as f32 * player.ranged_damage) as i32;
    } else if melee {
        // `:14295-14297` — 45 × Math.Max(meleeDamage, rangedDamage).
        proj_damage = (45.0 * player.melee_damage.max(player.ranged_damage)) as i32;
        bonus_base = 70;
        max_range = 300.0;
    } else if summon {
        proj_damage = (150.0 * player.minion_damage) as i32;
        bonus_base = 150;
        max_range = 400.0;
    }
    // `:14308-14312` — the skip list starts with the victim; the cooldown
    // arms BEFORE the scan (a scan that finds nothing still cools down).
    let mut skip: Vec<usize> = vec![victim];
    player.acc_snapping_stone_cooldown = 360;
    let knock_back = 5.0;
    let mut proj_kind = SNAPPING_STONE_EFFECT;
    if melee {
        proj_kind = SNAPPING_STONE_MELEE_EFFECT;
    } else if summon {
        proj_kind = SNAPPING_STONE_SUMMON_EFFECT;
    }
    // `:14327-14358` — the 2-strike scan loop. `num7` counts the landed
    // extra strikes; the particle `MovementVector.Y` is `num7 + 1`.
    let mut struck = 0usize;
    for _ in 0..max_strikes {
        // `:14329` — FindTargetWithLineOfSight(targeter, maxRange, skip).
        let found = find_target_skipping(world, npcs, targeter, max_range, &skip, targeter_immunity);
        let Some(idx) = found else { break };
        let (ncx, ncy) = npcs[idx].center();
        let (nw, nh) = npcs[idx].size();
        let (nx, ny) = (npcs[idx].x, npcs[idx].y);
        // `:14335-14336` — NewProjectile at the NPC centre, velocity
        // (0, 0.1), timeLeft pinned to 2. The port's spawn takes the
        // top-left (`NewProjectile` centres the box, `:10943-10944`), so
        // the 10×10 row is re-centred (the `spawn_inferno_blast` shape).
        if let Some(slot) = pool.spawn_with_data_owned(
            proj_kind,
            owner,
            ncx - 5.0,
            ncy - 5.0,
            0.0,
            0.1,
            proj_damage,
            knock_back,
            0.0,
            0.0,
        ) {
            let p = &mut pool.slots_mut()[slot];
            p.time_left = 2;
            if melee {
                // `:14339-14341` — the class flip rides the crit comparison.
                let flag4 = player.melee_crit > player.ranged_crit;
                p.melee = flag4;
                p.ranged = !flag4;
            }
        }
        if melee {
            // `:14342` — the extra target takes Hellfire 323 for 180.
            npcs[idx].buffs.add_buff(323, 180);
        }
        // `:14344-14357` — the per-target particle spawn. The C# draws the
        // `num12` scale (`:14349`, one NextFloat) FIRST, then the settings'
        // `NextFromRectangle` position (`:14350`, two int draws) — the port
        // keeps that order.
        let radius = (nw * nw + nh * nh).sqrt() / 2.0;
        let radius = radius.min(100.0);
        let scale = 0.3 + 1.4 * rng.next_float(); // :14349
        // :14350 — NextFromRectangle(nPC.Hitbox): Next(Left, Right) then
        // Next(Top, Bottom) (`Utils.cs:1273-1276`), the int-truncated box
        // (`Entity.cs:171-176`).
        let hx = nx as i32;
        let hy = ny as i32;
        let px = rng.next_range(hx, hx + nw as i32) as f32;
        let py = rng.next_range(hy, hy + nh as i32) as f32;
        // Lerp(point, centre, 0.6) — the value is visual-only; the draws
        // above are the stream cost.
        let _position = Vec2::new(px + (ncx - px) * 0.6, py + (ncy - py) * 0.6);
        let mut sounds = Vec::new();
        spawn_particle_live(snapping_type, radius * scale, (struck + 1) as f32, rng, &mut sounds, _position, &mut dust, world, listener);
        pool.queue_striking_sounds(sounds);
        // `:14356-14357` — the struck NPC joins the skip list.
        skip.push(idx);
        struck += 1;
    }
    // `:14359-14363` — the victim's own burst: MovementVector = (hitbox
    // diagonal / 2, 0), NO clamp (the 100 cap is the loop's alone) and no
    // settings draws (the position is the centre, not a rectangle roll).
    let (vcx, vcy) = npcs[victim].center();
    let (vw, vh) = npcs[victim].size();
    let victim_radius = (vw * vw + vh * vh).sqrt() / 2.0;
    let mut sounds = Vec::new();
    spawn_particle_live(snapping_type, victim_radius, 0.0, rng, &mut sounds, Vec2::new(vcx, vcy), &mut dust, world, listener);
    // `:14364-14380` — the damage bonus: base + 10 per MISSED strike slot.
    let mut bonus = bonus_base + bonus_per_miss * (max_strikes - struck) as i32;
    if ranged {
        bonus = (bonus as f32 * player.ranged_damage) as i32;
    } else if melee {
        bonus = (bonus as f32 * player.melee_damage.max(player.ranged_damage)) as i32;
        // `:14374` — the victim takes Hellfire too (the melee arm only).
        npcs[victim].buffs.add_buff(323, 180);
    } else if summon {
        bonus = (bonus as f32 * player.minion_damage) as i32;
    }
    *dmg += bonus;
    // `:14381-14392` — the owner-side cue at MountedCenter.
    let (mcx, mcy) = player.mounted_center();
    let style = if ranged {
        // :14383 — Item30, pitchOffset 0.3, volumeScale 0.08.
        Some(("Item30", 0.3, 0.08))
    } else if melee {
        // :14387 — Item20, pitchOffset 0.08, volumeScale 1.0.
        Some(("Item20", 0.08, 1.0))
    } else if summon {
        // :14391 — Item43, pitchOffset 0.3, volumeScale 0.08.
        Some(("Item43", 0.3, 0.08))
    } else {
        None
    };
    if let Some((name, pitch, volume)) = style {
        push_strike_sound(&mut sounds, name, mcx, mcy, pitch, volume, listener, rng);
    }
    pool.queue_striking_sounds(sounds);
}

/// `Projectile.FindTargetWithLineOfSight` (`Projectile.cs:46448-46476`)
/// with the `ignoreTargets` index list — the shared port helper's
/// `immune` slice is the local-immunity row, not this list (module doc).
/// The body is the C#'s: nearest chaseable NPC inside `max_range` with a
/// clear `Collision.CanHit` line, distance-strict (`num2 < num`).
/// `targeter_immunity` is the targeter projectile's `localNPCImmunity`
/// row (`:46452` `projectile != null`): an NPC with a non-zero entry is
/// flagged false (`:46461-46464`). The player-targeter site passes an
/// empty slice.
fn find_target_skipping(
    world: &World,
    npcs: &[Npc],
    targeter: (f32, f32, f32, f32),
    max_range: f32,
    skip: &[usize],
    targeter_immunity: &[i32],
) -> Option<usize> {
    let (x, y, w, h) = targeter;
    let center = Vec2::new(x + w * 0.5, y + h * 0.5);
    let mut best = max_range;
    let mut result = None;
    for (i, n) in npcs.iter().enumerate() {
        if skip.contains(&i) {
            continue; // :46455
        }
        if !chaseable(n) {
            continue; // :46460
        }
        if targeter_immunity.get(i).is_some_and(|v| *v != 0) {
            continue; // :46461-46464
        }
        let distance = center.distance(npc_center(n)); // :46467
        if distance < best && can_hit(world, x, y, w, h, n.x, n.y, n.size().0, n.size().1) {
            best = distance;
            result = Some(i);
        }
    }
    result
}

// ---------------------------------------------------------------------------
// The ParticleOrchestrator visual census (cite-skip WITH draws kept).
//
// Per-arm draw counts (the WRITTEN census, research/102 §1 updated):
// * Spawn_SnappingStone (`ParticleOrchestrator.cs:593-647`): 2 FadingParticles
//   (draw-free) + 20 dust. Each dust: Next(3) (`:627`, the flag pick) THEN
//   NewDustDirect's 6 (`Dust.cs:177-182`, `:197`) + [if flag: Next(6)
//   (`:639`)]. Total = 20×6 + 20 + (#flag-true) = 140 + (#flag-true).
//   The sound Item72 (`:605`) plays BEFORE the loop.
// * Spawn_SnappingStoneMelee (`:649-732`): 1 NextFloatDirection (`:662`),
//   1 red PrettySparkle (draw-free), 1 yellow PrettySparkle (draw-free),
//   then 2 iterations × 2 dust, each NewDustPerfect's 6 + the type-6
//   extra Next(-10, 6) (`Dust.cs:221-223`) + NextFloatDirection + NextFloat
//   (the velocity, `:724`/`:727`) = 9. Total 1 + 4×9 = 37. Sound
//   PyroclasticStone (`:659`) before the sparkles.
// * Spawn_SnappingStoneSummon (`:734-814`): 2 NextFloat (the Extra[34]
//   particle's RotationVelocity + Rotation, `:784-785`), then 15 dust-172
//   + 8 dust-211, each NewDustPerfect's 6 + NextVector2Circular(10,10)'s 2
//   + Next(6) (`:795`/`:808`) = 9. Total 2 + 23×9 = 209. Sound ArmletOfRuin
//   (`:746`) before the particles. (The 2+1 FadingParticles are draw-free.)
// * Spawn_SnappingStoneRecharge (`:454-470`): 10 dust-226 × NewDust's 6
//   (w/h = the player box) = 60. No sound in the body (the Item30 cue is
//   Update_SnappingStone's own, `Player.cs:28611`).
// * Spawn_PyroclasticStoneRecharge (`:437-452`): 15 dust-6 × (6 + the
//   type-6 extra 1 + NextVector2Circular(2,4)'s 2) = 15×9 = 135.
// * Spawn_ArmletOfRuinRecharge (`:418-435`): 10 dust-15 × 6 = 60.
// ---------------------------------------------------------------------------

/// `Dust.NewDust`'s 6 draws (`Dust.cs:177-182`, `:197`) under the pool
/// assumption (the `prefix.rs::reforge_new_dust_draws` shape), with the
/// caller's box clamped to the 5 floor (`:160-169`).
fn new_dust_draws<R: StrikeRng + ?Sized>(rng: &mut R, w: i32, h: i32) {
    let w = w.max(5);
    let h = h.max(5);
    rng.strike_next_max(w - 4); // :177
    rng.strike_next_max(h - 4); // :178
    rng.next_range(-20, 21); // :179
    rng.next_range(-20, 21); // :180
    rng.strike_next_max(3); // :182
    rng.next_range(-20, 21); // :197
}

/// The type-6 fire dust's extra velocity.Y draw (`Dust.cs:221-223`).
fn dust_type_tail<R: StrikeRng + ?Sized>(rng: &mut R, dust_type: i32) {
    if dust_type == 6 {
        rng.next_range(-10, 6); // :223
    }
}

/// `Utils.NextVector2Circular` (`Utils.cs:1293-1296`): the unit angle +
/// the radius scale — 2 draws (the `prefix.rs` circular shape).
fn circular_draws<R: StrikeRng + ?Sized>(rng: &mut R) {
    rng.next_float();
    rng.next_float();
}

/// One strike/recharge particle spawn's draws + its body sound, in the
/// C#'s order. `movement_x`/`movement_y` are the settings' MovementVector
/// (the visual scale/delay inputs — only the summon arm's `num` clamp
/// reads them, and it clamps to the same 0.12 either way; the values are
/// kept for the citation walk). The visuals themselves are the skip.
fn spawn_particle_draws<R: StrikeRng + ?Sized>(
    snapping_type: u8,
    movement_x: f32,
    movement_y: f32,
    rng: &mut R,
    sounds: &mut Vec<StrikeSound>,
    position: Vec2,
    listener: Option<Listener>,
) {
    match snapping_type {
        0 => {
            // Spawn_SnappingStone (:593-647). Item72 at the position (:605) —
            // its case-2 pitch roll draws BEFORE the 20-dust loop.
            push_strike_sound(sounds, "Item72", position.x, position.y, 0.0, 1.0, listener, rng);
            let _num = (movement_x / 256.0).min(0.12); // :602/:606-609
            let _delay = movement_y as i32; // :603
            for _ in 0..20 {
                // :627-628 — NewDustDirect(position, 0, 0, flag ? 226 : 15).
                let flag = rng.strike_next_max(3) != 0;
                let dust_type = if flag { 226 } else { 15 };
                new_dust_draws(rng, 0, 0);
                dust_type_tail(rng, dust_type);
                if flag {
                    rng.strike_next_max(6); // :639
                }
            }
        }
        1 => {
            // Spawn_SnappingStoneMelee (:649-732). PyroclasticStone (:659).
            push_strike_sound(sounds, "PyroclasticStone", position.x, position.y, 0.0, 0.5, listener, rng);
            rng.strike_next_float_direction(); // :662 — num4
            for _ in 0..2 {
                // :722-730 — 2 dust per sparkle, type 6, NewDustPerfect.
                // The velocity ARGUMENT draws first (C# evaluates the
                // arguments before NewDustPerfect → NewDust's body):
                // NextFloatDirection + NextFloat, THEN the 6 + type-6 tail.
                for _ in 0..2 {
                    rng.strike_next_float_direction(); // :724/:727 — RotatedBy angle
                    rng.next_float(); // :724/:727 — the velocity scale
                    new_dust_draws(rng, 0, 0);
                    dust_type_tail(rng, 6);
                }
            }
        }
        2 => {
            // Spawn_SnappingStoneSummon (:734-814). ArmletOfRuin (:746).
            push_strike_sound(sounds, "ArmletOfRuin", position.x, position.y, 0.0, 0.5, listener, rng);
            rng.strike_next_float_direction(); // :784 — RotationVelocity
            rng.next_float(); // :785 — Rotation
            for dust_type in [172, 211] {
                let count = if dust_type == 172 { 15 } else { 8 };
                for _ in 0..count {
                    // :792/:805 — NewDustPerfect(position, type,
                    // NextVector2Circular(10,10)): the circular ARGUMENT
                    // draws (2) BEFORE NewDust's body (6); 172/211 have no
                    // type tail. Then the Next(6) gravity roll.
                    circular_draws(rng);
                    new_dust_draws(rng, 0, 0);
                    dust_type_tail(rng, dust_type);
                    rng.strike_next_max(6); // :795/:808
                }
            }
        }
        _ => {}
    }
}

/// The strike particle body with the live dust pool: when the caller holds
/// `(&mut DustPool, &SpawnCtx)` and the stream is the concrete
/// `UnifiedRandom`, the body runs through `orch_dust` — the verbatim
/// `ParticleOrchestrator` spawners that roll each `Dust.NewDust` on the real
/// pool (`Dust.cs:102-158` cull early-out + pressure bands + slot occupancy,
/// then the six default draws and the type tail). Without the pool borrow
/// (dust-free test/seam callers) it falls back to the draw replay
/// [`spawn_particle_draws`] (the pool assumption, six draws per dust).
#[allow(clippy::too_many_arguments)]
fn spawn_particle_live<R: StrikeRng + ?Sized>(
    snapping_type: u8,
    movement_x: f32,
    movement_y: f32,
    rng: &mut R,
    sounds: &mut Vec<StrikeSound>,
    position: Vec2,
    dust: &mut Option<(&mut DustPool, &SpawnCtx)>,
    world: &World,
    listener: Option<Listener>,
) {
    if let (Some((dust_pool, ctx)), Some(ur)) = (dust.as_mut(), rng.as_unified_random()) {
        match snapping_type {
            0 => {
                // Spawn_SnappingStone (:593-647): Item72 at :605, then 20 dust.
                push_strike_sound(sounds, "Item72", position.x, position.y, 0.0, 1.0, listener, ur);
                crate::orch_dust::snapping_stone(ur, &mut **dust_pool, &**ctx, world, position, movement_x);
            }
            1 => {
                // Spawn_SnappingStoneMelee (:649-732): PyroclasticStone at :659.
                push_strike_sound(sounds, "PyroclasticStone", position.x, position.y, 0.0, 0.5, listener, ur);
                crate::orch_dust::snapping_stone_melee(ur, &mut **dust_pool, &**ctx, world, position);
            }
            2 => {
                // Spawn_SnappingStoneSummon (:734-814): ArmletOfRuin at :746.
                push_strike_sound(sounds, "ArmletOfRuin", position.x, position.y, 0.0, 0.5, listener, ur);
                crate::orch_dust::snapping_stone_summon(ur, &mut **dust_pool, &**ctx, world, position);
            }
            _ => {}
        }
        return;
    }
    spawn_particle_draws(snapping_type, movement_x, movement_y, rng, sounds, position, listener);
}

/// `Player.Update_SnappingStone`'s zero-crossing recharge
/// (`Player.cs:28607-28624`): the first worn member wins. Returns the
/// sound cue (the caller plays it at `MountedCenter` on the
/// `UpdatePlayers` stream) and replays the recharge burst's draws on the
/// same stream. `None` when no member is worn (the C# plays nothing).
/// The `Update_SnappingStone` zero-crossing cue pick (`Player.cs:28607-28623`):
/// the first worn member wins (Item30 / Item20 / Item28 at `MountedCenter`);
/// draws nothing. `None` when no member is worn (the C# plays nothing).
pub(crate) fn snapping_stone_recharge_cue(player: &Player) -> Option<StrikeSound> {
    let (mcx, mcy) = player.mounted_center();
    if player.acc_snapping_stone {
        // :28611-28612 — Item30 (-0.9 pitch, 0.08 volume).
        Some(StrikeSound { style: "Item30", x: mcx, y: mcy, pitch_offset: -0.9, volume_scale: 0.08, pitch_roll: None })
    } else if player.acc_pyroclast {
        // :28616-28617 — Item20 (default).
        Some(StrikeSound { style: "Item20", x: mcx, y: mcy, pitch_offset: 0.0, volume_scale: 1.0, pitch_roll: None })
    } else if player.acc_armlet_of_ruin {
        // :28621-28622 — Item28 (-0.9 pitch, 0.08 volume).
        Some(StrikeSound { style: "Item28", x: mcx, y: mcy, pitch_offset: -0.9, volume_scale: 0.08, pitch_roll: None })
    } else {
        None
    }
}

/// The recharge burst's particle draws (`Spawn_SnappingStoneRecharge` :454-470 /
/// `Spawn_PyroclasticStoneRecharge` :437-452 / `Spawn_ArmletOfRuinRecharge`
/// :418-435), replayed on the `UpdatePlayers` stream AFTER the cue
/// (`Player.cs:28611-28623`: SoundEngine.PlaySound first, particle broadcast
/// second). Draws nothing when no member is worn.
pub(crate) fn snapping_stone_recharge_dust<R: StrikeRng + ?Sized>(
    player: &Player,
    rng: &mut R,
) {
    let (w, h) = (player.width as i32, player.height as i32);
    if player.acc_snapping_stone {
        // The 10-dust SnappingStoneRecharge burst (226, the player box).
        for _ in 0..10 {
            new_dust_draws(rng, w, h); // Spawn_SnappingStoneRecharge :459
            dust_type_tail(rng, 226);
        }
    } else if player.acc_pyroclast {
        // The 15-dust PyroclasticStoneRecharge burst (6, circular velocity).
        for _ in 0..15 {
            // :442 — NewDust(player box, type 6) FIRST (the velocity is a
            // post-spawn assignment at :448, NOT an argument).
            new_dust_draws(rng, w, h); // Spawn_PyroclasticStoneRecharge :442
            dust_type_tail(rng, 6);
            circular_draws(rng); // :448 — NextVector2Circular(2,4)
        }
    } else if player.acc_armlet_of_ruin {
        // The 10-dust ArmletOfRuinRecharge burst (15, the player box).
        for _ in 0..10 {
            new_dust_draws(rng, w, h); // Spawn_ArmletOfRuinRecharge :423
            dust_type_tail(rng, 15);
        }
    }
}

/// `Player.Update_SnappingStone`'s zero-crossing recharge in the C#'s order
/// (`Player.cs:28607-28623`): `SoundEngine.PlaySound` FIRST — its case-2
/// `Main.rand.Next(-6, 7)` pitch draw rides `rng` (`LegacySoundPlayer.cs:632`)
/// — then the ParticleOrchestrator burst's dust draws.
pub(crate) fn snapping_stone_recharge_play(
    player: &Player,
    audio: &mut crate::audio::Audio,
    rng: &mut UnifiedRandom,
    dust: Option<(&mut DustPool, &SpawnCtx)>,
    world: &World,
) {
    let Some(cue) = snapping_stone_recharge_cue(player) else {
        return;
    };
    play_striking_sound(audio, cue, rng);
    snapping_stone_recharge_body(player, rng, dust, world);
}

/// A09-0208 — the `BroadcastOrRequestParticleSpawn(<member>Recharge)` tail
/// (`Player.cs:28612/28617/28622`, `ParticleOrchestrator.cs:79-90`): the
/// default `ParticleOrchestraSettings` (all zero) with the invoker stamped to
/// myPlayer (`:81`), so the server relay / peers run
/// `Spawn_*Recharge` on `Main.player[invoker]` (`ParticleOrchestrator.cs:420/
/// 439/456`). `net` is the bare `NetRole` so callers holding disjoint `App`
/// field borrows (the player tick's `p`/audio/dust/world) can call it.
pub(crate) fn net_recharge_broadcast(
    net: &crate::app::NetRole,
    player: &Player,
    local_id: u32,
) {
    let kind = if player.acc_snapping_stone {
        crate::orch_dispatch::d54_kind::SNAPPING_STONE_RECHARGE
    } else if player.acc_pyroclast {
        crate::orch_dispatch::d54_kind::PYROCLASTIC_STONE_RECHARGE
    } else if player.acc_armlet_of_ruin {
        crate::orch_dispatch::d54_kind::ARMLET_OF_RUIN_RECHARGE
    } else {
        return;
    };
    let settings = crate::orchestrator_dust::OrchestraSettings {
        position: Vec2::ZERO,
        movement: Vec2::ZERO,
        info: 0,
        invoker: local_id as u8,
    };
    crate::app::netmodules::net_send_particle_on(net, kind, &settings);
}

/// The recharge burst body: the live `orch_dust` spawners when the caller
/// holds the dust pool + spawn ctx (real `Dust.NewDust` cull/pressure rolls
/// against the pool, `Dust.cs:102-158`), else the six-draw replay
/// [`snapping_stone_recharge_dust`].
fn snapping_stone_recharge_body<R: StrikeRng + ?Sized>(
    player: &Player,
    rng: &mut R,
    dust: Option<(&mut DustPool, &SpawnCtx)>,
    world: &World,
) {
    if let (Some((dust_pool, ctx)), Some(ur)) = (dust, rng.as_unified_random()) {
        let inv = InvokedPlayer {
            position: Vec2::new(player.x, player.y),
            width: player.width as i32,
            height: player.height as i32,
        };
        if player.acc_snapping_stone {
            crate::orch_dust::snapping_stone_recharge(ur, dust_pool, ctx, world, &inv);
        } else if player.acc_pyroclast {
            crate::orch_dust::pyroclastic_stone_recharge(ur, dust_pool, ctx, world, &inv);
        } else if player.acc_armlet_of_ruin {
            crate::orch_dust::armlet_of_ruin_recharge(ur, dust_pool, ctx, world, &inv);
        }
        return;
    }
    snapping_stone_recharge_dust(player, rng);
}

pub(crate) fn snapping_stone_recharge<R: StrikeRng + ?Sized>(
    player: &Player,
    rng: &mut R,
) -> Option<StrikeSound> {
    let cue = snapping_stone_recharge_cue(player)?;
    snapping_stone_recharge_dust(player, rng);
    Some(cue)
}

/// Play one queued strike/recharge sound through the style façade
/// (`SoundEngine.cs:93-99` → `Audio::play_use_sound_scaled`), honouring the
/// C# call's `volumeScale` (`LegacySoundPlayer.cs:1422`'s post-attenuation
/// multiply). The gameplay draws ride `rng` (the hitting lane's stream);
/// the `GetRandomPitch` NextFloat rides the audio-only stream inside the
/// façade. The 206/207 styles (PyroclasticStone/ArmletOfRuin) have no bank
/// cue yet — the façade draws identically then returns `None` (a bank gap).
pub(crate) fn play_striking_sound(
    audio: &mut crate::audio::Audio,
    sound: StrikeSound,
    rng: &mut UnifiedRandom,
) {
    let Some(idx) = crate::soundid::SOUND_STYLES
        .iter()
        .position(|s| s.name == sound.style)
    else {
        return;
    };
    if let Some(pitch_roll) = sound.pitch_roll {
        // The case-2 `Next(-6, 7)` roll was drawn INLINE at the C# sound
        // site; replay it pre-pitched — no second gameplay draw.
        let style_num = crate::soundid::SOUND_STYLES[idx].style;
        let _ = audio.play_proj_sound_prepitched(
            style_num,
            sound.x,
            sound.y,
            sound.pitch_offset,
            sound.volume_scale,
            pitch_roll,
            rng,
        );
        return;
    }
    let _ = audio.play_use_sound_scaled(
        idx as u16,
        sound.x,
        sound.y,
        sound.pitch_offset,
        sound.volume_scale,
        rng,
    );
}

/// The melee site's gate (`Player.cs:44781-44784`): accPyroclast → type 1.
/// Kept as a named helper so the editing.rs call reads like the C#.
pub(crate) fn melee_strike_type(player: &Player) -> Option<u8> {
    if player.acc_pyroclast {
        Some(1)
    } else {
        None
    }
}

/// The PVE site's three gates (`Projectile.cs:13366-13377`), in order.
/// `owned` is `Damage_PVE_Inner`'s `ownedBySomeone` (`:12548`),
/// `melee`/`ranged` are the slot's class flags, `tag_damage` the
/// `changes.AddProjectileTagDamage` the tag stack computed. Every arm is
/// `& ownedBySomeone`-gated in the C#, so an unowned / trap shot fires
/// none. Returns the types to fire (0..3 of them — the C# runs three
/// independent ifs).
///
/// Wired in `projectile.rs::damage_pve` after the yoyo doublings and before
/// the hit-time damage switch.
pub(crate) fn pve_strike_types(
    player: &Player,
    owned: bool,
    melee: bool,
    ranged: bool,
    tag_damage: bool,
) -> Vec<u8> {
    if !owned {
        return Vec::new();
    }
    let mut out = Vec::new();
    if (melee || ranged) && player.acc_pyroclast {
        out.push(1); // :13366-13369
    }
    if ranged && player.acc_snapping_stone {
        out.push(0); // :13370-13373
    }
    if tag_damage && player.acc_armlet_of_ruin {
        out.push(2); // :13374-13377
    }
    out
}

// ---------------------------------------------------------------------------
// Witness tests-as-code — WRITTEN NOT RUN (code-only mode). Verified by
// re-reading the cited C# and hand arithmetic; run them with
// `cargo test -p tr-app snapping_stone` once a compiler is available.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    fn air() -> World {
        World::new("t".into(), 200, 200)
    }

    fn player(w: &World) -> Player {
        let mut p = Player::spawn(w);
        p.x = 1600.0;
        p.y = 800.0;
        p
    }

    fn zombie(cx: f32, cy: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        n.max_hp = 40;
        n.hp = 40;
        let (nw, nh) = n.size();
        n.x = cx - nw * 0.5;
        n.y = cy - nh * 0.5;
        n
    }

    /// The cooldown gate (`:14280`): a cooling owner strikes nothing — no
    /// bonus, no spawns, no draws, no sounds.
    #[test]
    fn w4_e7_the_strike_refuses_while_cooling() {
        let w = air();
        let mut p = player(&w);
        p.acc_snapping_stone_cooldown = 10;
        let mut npcs = vec![zombie(1620.0, 810.0)];
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let before = rng.peek();
        let mut dmg = 10;
        let hitbox = (p.x, p.y, p.width, p.height);
        try_making_snapping_stone_strike(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, 0, &mut dmg, 0, None, None, &mut rng,
        );
        assert_eq!(dmg, 10, "no bonus while cooling");
        assert!(pool.drain_striking_sounds().is_empty());
        assert_eq!(rng.peek(), before, "the gate draws nothing");
        assert_eq!(p.acc_snapping_stone_cooldown, 10, "the cooldown is untouched");
        assert!(pool.slots().iter().all(|s| !s.active), "no spawn");
    }

    /// A ready ranged strike with no extra target in range: the victim
    /// burst still fires, the bonus is the full 40 + 10×2 = 60 (×1 ranged),
    /// the cooldown arms to 360, and no effect projectile spawns.
    #[test]
    fn w4_e7_the_ranged_strike_bonuses_the_missed_slots() {
        let w = air();
        let mut p = player(&w);
        let mut npcs = vec![zombie(1620.0, 810.0)];
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut dmg = 10;
        let hitbox = (p.x, p.y, p.width, p.height);
        try_making_snapping_stone_strike(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, 0, &mut dmg, 0, None, None, &mut rng,
        );
        assert_eq!(p.acc_snapping_stone_cooldown, 360, "the setter (:14311-14312)");
        assert_eq!(dmg, 70, "40 + 10×2 missed slots, ×1 ranged (:14364-14369)");
        assert!(pool.slots().iter().all(|s| !s.active), "no extra target → no spawn");
    }

    /// F614 c2312 — the extra-target scan honours the targeter projectile's
    /// `localNPCImmunity` row: C# `FindTargetWithLineOfSight` nulls
    /// `projectile` when `targeter` is not a Projectile (`:46452`) and
    /// clears `flag` when `projectile.localNPCImmunity[i] != 0`
    /// (`:46461-46464`). The PVE sites pass `this` (the firing Projectile,
    /// `:13368/13372/13376`), so their slot's row rides the immunity
    /// entry; the melee site passes the Player (`Player.cs:44783`) and its
    /// wrapper passes the empty row.
    #[test]
    fn f614_the_strike_scan_skips_immune_extras_for_a_projectile_targeter() {
        let w = air();
        // Victim (index 0, always skipped), a NEAR extra (1) and a FAR
        // extra (2), both inside the ranged 120-px range.
        let layout = || {
            vec![
                zombie(1620.0, 810.0),
                zombie(1660.0, 810.0),
                zombie(1700.0, 810.0),
            ]
        };
        // Immune `[0, 1, 0]`: the near extra is skipped, the far one is
        // struck; the second scan finds nothing → one miss → bonus
        // 40 + 10 = 50.
        let mut p = player(&w);
        let mut npcs = layout();
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut dmg = 10;
        let hitbox = (p.x, p.y, p.width, p.height);
        try_making_snapping_stone_strike_with_immunity(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, &[0, 1, 0], 0, &mut dmg, 0, None, None, &mut rng,
        );
        let spawned: Vec<_> = pool.slots().iter().filter(|s| s.active).collect();
        assert_eq!(spawned.len(), 1, "only the non-immune far extra (:46461-46464)");
        assert_eq!(spawned[0].kind, SNAPPING_STONE_EFFECT);
        let (fx, fy) = npcs[2].center();
        assert_eq!(spawned[0].pos, Vec2::new(fx - 5.0, fy - 5.0), "at the FAR NPC (:14335)");
        assert_eq!(dmg, 60, "10 + (40 + 10×1 missed) (:14364-14369)");
        // Control `[0, 0, 0]`: the near extra wins the first scan, the far
        // one the second → two strikes, bonus 40.
        let mut p = player(&w);
        let mut npcs = layout();
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut dmg = 10;
        try_making_snapping_stone_strike_with_immunity(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, &[0, 0, 0], 0, &mut dmg, 0, None, None, &mut rng,
        );
        let spawned: Vec<_> = pool.slots().iter().filter(|s| s.active).collect();
        assert_eq!(spawned.len(), 2, "both extras struck");
        let (nx, ny) = npcs[1].center();
        assert_eq!(spawned[0].pos, Vec2::new(nx - 5.0, ny - 5.0), "nearest first (:46467-46471)");
        assert_eq!(spawned[1].pos, Vec2::new(fx - 5.0, fy - 5.0), "then the far extra (:14356)");
        assert_eq!(dmg, 50, "10 + 40 (:14364-14369)");
        // All extras immune `[0, 1, 1]`: no extra target → both slots miss
        // → the full bonus 40 + 10×2 = 60.
        let mut p = player(&w);
        let mut npcs = layout();
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut dmg = 10;
        try_making_snapping_stone_strike_with_immunity(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, &[0, 1, 1], 0, &mut dmg, 0, None, None, &mut rng,
        );
        assert!(pool.slots().iter().all(|s| !s.active), "all extras immune → no spawn");
        assert_eq!(dmg, 70, "10 + (40 + 10×2) (:14364-14369)");
    }

    /// The melee strike's class flip + Hellfire: an extra target in range
    /// spawns 1131 with melee/ranged set by the crit comparison, takes
    /// buff 323/180, and the victim takes it too (`:14342`/`:14374`).
    #[test]
    fn w4_e7_the_melee_strike_flips_class_and_burns() {
        let w = air();
        let mut p = player(&w);
        p.melee_crit = 10;
        p.ranged_crit = 4;
        let mut npcs = vec![zombie(1620.0, 810.0), zombie(1660.0, 810.0)];
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut dmg = 10;
        let hitbox = (p.x, p.y, p.width, p.height);
        try_making_snapping_stone_strike(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, 0, &mut dmg, 1, None, None, &mut rng,
        );
        let spawned: Vec<_> = pool.slots().iter().filter(|s| s.active).collect();
        assert_eq!(spawned.len(), 1, "one extra target in the 300 range");
        assert_eq!(spawned[0].kind, SNAPPING_STONE_MELEE_EFFECT);
        assert_eq!(spawned[0].time_left, 2, "the timeLeft pin (:14336)");
        assert!(spawned[0].melee && !spawned[0].ranged, "meleeCrit > rangedCrit (:14339-14341)");
        assert_eq!(spawned[0].damage, 45, "45 × max(melee 1, ranged 1) (:14295-14297)");
        assert!(npcs[1].buffs.has_buff(323), "the extra target burns (:14342)");
        assert!(npcs[0].buffs.has_buff(323), "the victim burns (:14374)");
        // bonus = (70 + 10×1) × max(melee 1, ranged 1) = 80.
        assert_eq!(dmg, 90, "10 + 80 (:14364-14375)");
        // `:14387` — the owner-side Item20 cue carries pitchOffset 0.08 and
        // the default volumeScale 1.0 (the three-argument C# overload), and
        // its case-2 pitch roll was drawn inline.
        let cues = pool.drain_striking_sounds();
        let owner_cue = cues
            .iter()
            .find(|s| s.style == "Item20")
            .expect("owner Item20 cue");
        assert_eq!(owner_cue.pitch_offset, 0.08);
        assert_eq!(owner_cue.volume_scale, 1.0);
        assert!(owner_cue.pitch_roll.is_some(), "pitch roll drawn inline");
    }

    /// `:14295-14297` — the melee strike's projectile damage scales by
    /// `Math.Max(meleeDamage, rangedDamage)`, not by meleeDamage alone:
    /// `float num5 = Math.Max(Main.player[owner].meleeDamage,
    /// Main.player[owner].rangedDamage); num = (int)((float)num * num5);`
    /// with `num = 45`.
    #[test]
    fn w4_e7_the_melee_strike_damage_uses_the_higher_class_damage() {
        let w = air();
        let mut p = player(&w);
        p.melee_damage = 1.0;
        p.ranged_damage = 2.0;
        let mut npcs = vec![zombie(1620.0, 810.0), zombie(1660.0, 810.0)];
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut dmg = 0;
        let hitbox = (p.x, p.y, p.width, p.height);
        try_making_snapping_stone_strike(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, 0, &mut dmg, 1, None, None, &mut rng,
        );
        let spawned: Vec<_> = pool.slots().iter().filter(|s| s.active).collect();
        assert_eq!(spawned.len(), 1, "one extra target in the 300 range");
        assert_eq!(spawned[0].damage, 90, "45 × max(melee 1, ranged 2) (:14295-14297)");
        // bonus = (70 + 10×1) × max(melee 1, ranged 2) = 160.
        assert_eq!(dmg, 160, "0 + 160 (:14364-14373)");
    }

    /// The summon strike's 150 base + 150 bonus base, the 400 range, and
    /// the 1132 row (no class flag — the summon arm sets none).
    #[test]
    fn w4_e7_the_summon_strike_uses_the_minion_numbers() {
        let w = air();
        let mut p = player(&w);
        p.minion_damage = 2.0;
        let mut npcs = vec![zombie(1620.0, 810.0)];
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut dmg = 0;
        let hitbox = (p.x, p.y, p.width, p.height);
        try_making_snapping_stone_strike(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, 0, &mut dmg, 2, None, None, &mut rng,
        );
        // bonus = (150 + 10×2) × minionDamage 2 = 340.
        assert_eq!(dmg, 340, "(:14364-14380)");
        assert!(!npcs[0].buffs.has_buff(323), "the summon arm never burns");
    }

    /// The recharge dispatch (`:28600-28625`): the first worn member wins,
    /// each with its own cue + burst draw count.
    #[test]
    fn w4_e7_the_recharge_picks_the_first_worn_member() {
        let w = air();
        let mut p = player(&w);
        // No member → no cue, no draws.
        let mut rng = UnifiedRandom::new(7);
        let before = rng.peek();
        assert!(snapping_stone_recharge(&p, &mut rng).is_none());
        assert_eq!(rng.peek(), before);
        // Snapping Stone wins over Pyroclast (the if-else-if order).
        p.acc_snapping_stone = true;
        p.acc_pyroclast = true;
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let cue = snapping_stone_recharge(&p, &mut rng).unwrap();
        assert_eq!(cue.style, "Item30");
        assert_eq!(cue.pitch_offset, -0.9);
        for _ in 0..10 {
            // Spawn_SnappingStoneRecharge: 10 × NewDust(player box) = 60.
            new_dust_draws(&mut witness, p.width as i32, p.height as i32);
        }
        assert_eq!(rng.peek(), witness.peek(), "SnappingStoneRecharge = 60 draws");
        // Pyroclast alone: 15 × (6 + type-6 tail 1 + circular 2) = 135.
        p.acc_snapping_stone = false;
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let cue = snapping_stone_recharge(&p, &mut rng).unwrap();
        assert_eq!(cue.style, "Item20");
        for _ in 0..15 {
            new_dust_draws(&mut witness, p.width as i32, p.height as i32);
            witness.next_range(-10, 6);
            witness.next_float();
            witness.next_float();
        }
        assert_eq!(rng.peek(), witness.peek(), "PyroclasticStoneRecharge = 135 draws");
        // Armlet alone: 10 × 6 = 60.
        p.acc_pyroclast = false;
        p.acc_armlet_of_ruin = true;
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let cue = snapping_stone_recharge(&p, &mut rng).unwrap();
        assert_eq!(cue.style, "Item28");
        for _ in 0..10 {
            new_dust_draws(&mut witness, p.width as i32, p.height as i32);
        }
        assert_eq!(rng.peek(), witness.peek(), "ArmletOfRuinRecharge = 60 draws");
    }

    /// The per-arm spawn census (the WRITTEN draw counts, module doc).
    /// Each arm is replayed against a hand-built twin stream — state
    /// equality pins the count AND the order (the prefix.rs convention).
    #[test]
    fn w4_e7_the_particle_arms_consume_the_cited_draws() {
        // Spawn_SnappingStone: 20 × (Next(3) + NewDust 6 + [flag → Next(6)]).
        // With a fixed seed the flag pattern is deterministic; replay it.
        let mut rng = UnifiedRandom::new(11);
        let mut witness = UnifiedRandom::new(11);
        let mut sounds = Vec::new();
        spawn_particle_draws(0, 50.0, 1.0, &mut rng, &mut sounds, Vec2::ZERO, None);
        // The body sound's case-2 pitch roll draws BEFORE the dust loop.
        witness.next_range(-6, 7);
        for _ in 0..20 {
            let flag = witness.next_max(3) != 0;
            new_dust_draws(&mut witness, 0, 0);
            if flag {
                witness.next_max(6);
            }
        }
        assert_eq!(rng.peek(), witness.peek(), "Spawn_SnappingStone census");
        assert_eq!(sounds[0].style, "Item72");
        // Spawn_SnappingStoneMelee: 1 + 4×(2 + 6 + 1) = 37.
        let mut rng = UnifiedRandom::new(11);
        let mut witness = UnifiedRandom::new(11);
        let mut sounds = Vec::new();
        spawn_particle_draws(1, 50.0, 1.0, &mut rng, &mut sounds, Vec2::ZERO, None);
        witness.next_range(-6, 7);
        witness.next_float_direction();
        for _ in 0..4 {
            witness.next_float_direction();
            witness.next_float();
            new_dust_draws(&mut witness, 0, 0);
            witness.next_range(-10, 6);
        }
        assert_eq!(rng.peek(), witness.peek(), "Spawn_SnappingStoneMelee = 37 draws");
        assert_eq!(sounds[0].style, "PyroclasticStone");
        // Spawn_SnappingStoneSummon: 2 + 23×(2 + 6 + 1) = 209.
        let mut rng = UnifiedRandom::new(11);
        let mut witness = UnifiedRandom::new(11);
        let mut sounds = Vec::new();
        spawn_particle_draws(2, 50.0, 1.0, &mut rng, &mut sounds, Vec2::ZERO, None);
        witness.next_range(-6, 7);
        witness.next_float_direction();
        witness.next_float();
        for _ in 0..23 {
            witness.next_float();
            witness.next_float();
            new_dust_draws(&mut witness, 0, 0);
            witness.next_max(6);
        }
        assert_eq!(rng.peek(), witness.peek(), "Spawn_SnappingStoneSummon = 209 draws");
        assert_eq!(sounds[0].style, "ArmletOfRuin");
    }

    /// The PVE gate table (`:13366-13377`): three independent ifs, each
    /// ANDed with `ownedBySomeone` (`:12548`).
    #[test]
    fn w4_e7_the_pve_gates_are_three_independent_ifs() {
        let w = air();
        let mut p = player(&w);
        assert!(
            pve_strike_types(&p, true, true, true, true).is_empty(),
            "no flags → nothing"
        );
        p.acc_pyroclast = true;
        p.acc_snapping_stone = true;
        p.acc_armlet_of_ruin = true;
        // melee+ranged+tag → all three, in the C# order 1, 0, 2.
        assert_eq!(pve_strike_types(&p, true, true, true, true), vec![1, 0, 2]);
        // ranged only → pyroclast (melee||ranged) + snapping (ranged).
        assert_eq!(pve_strike_types(&p, true, false, true, false), vec![1, 0]);
        // melee only, no tag → pyroclast alone.
        assert_eq!(pve_strike_types(&p, true, true, false, false), vec![1]);
        // tag only → armlet alone.
        assert_eq!(pve_strike_types(&p, true, false, false, true), vec![2]);
        // unowned / trap (`ownedBySomeone == false`) → none of the three.
        assert!(
            pve_strike_types(&p, false, true, true, true).is_empty(),
            "ownedBySomeone gate (:12548)"
        );
    }

    /// A10-0031 — `LegacySoundPlayer.PlaySound` gates on `soundVolume`, the
    /// 2500-px attenuation and the worldgen/`netMode == 2` guards
    /// (`LegacySoundPlayer.cs:369-399`, `:411-436`) BEFORE the case-2
    /// `Main.rand.Next(-6, 7)` pitch roll (`:632`). A refused play draws
    /// nothing and queues no cue; an audible one keeps the roll inline before
    /// the dust loop (sound-before-dust) and before the owner cue.
    #[test]
    fn a10_0031_strike_sound_pitch_roll_is_gated_by_legacy_sound_player() {
        let listener = |sound_volume: f32, camera_center: (f32, f32)| Listener {
            camera_center,
            sound_volume,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        let w = air();
        let hitbox = {
            let p = player(&w);
            (p.x, p.y, p.width, p.height)
        };
        let (vcx, vcy) = zombie(1620.0, 810.0).center();
        // Witness: the 20-dust Spawn_SnappingStone loop WITHOUT the sound
        // pitch roll.
        let dust_witness = |witness: &mut UnifiedRandom| {
            for _ in 0..20 {
                let flag = witness.next_max(3) != 0;
                new_dust_draws(witness, 0, 0);
                if flag {
                    witness.next_max(6);
                }
            }
        };
        // (label, listener): silent SFX, beyond 2500 px, exactly 2500 px.
        for (label, l) in [
            ("soundVolume == 0", listener(0.0, (vcx, vcy))),
            ("distance > 2500", listener(1.0, (vcx + 2600.0, vcy))),
            ("distance == 2500", listener(1.0, (vcx + 2500.0, vcy))),
        ] {
            let mut p = player(&w);
            let mut npcs = vec![zombie(1620.0, 810.0)];
            let mut pool = ProjectilePool::new();
            let mut rng = UnifiedRandom::new(7);
            let mut dmg = 10;
            try_making_snapping_stone_strike(
                &mut pool, &w, &mut npcs, &mut p, 0,
                hitbox, 0, &mut dmg, 0, None, Some(l), &mut rng,
            );
            let mut witness = UnifiedRandom::new(7);
            dust_witness(&mut witness);
            assert_eq!(rng.peek(), witness.peek(), "{label}: no pitch roll drawn");
            assert!(pool.drain_striking_sounds().is_empty(), "{label}: no cue queued");
            assert_eq!(dmg, 70, "{label}: the bonus still lands");
        }
        // Muted SFX: every arm (Item72/Item30, PyroclasticStone/Item20,
        // ArmletOfRuin/Item43) queues no cue.
        for snapping_type in 0..=2 {
            let mut p = player(&w);
            let mut npcs = vec![zombie(1620.0, 810.0)];
            let mut pool = ProjectilePool::new();
            let mut rng = UnifiedRandom::new(7);
            let mut dmg = 0;
            try_making_snapping_stone_strike(
                &mut pool, &w, &mut npcs, &mut p, 0,
                hitbox, 0, &mut dmg, snapping_type, None,
                Some(listener(0.0, (vcx, vcy))), &mut rng,
            );
            assert!(
                pool.drain_striking_sounds().is_empty(),
                "muted: arm {snapping_type} queues no cue"
            );
        }
        // Audible (distance < 2500, soundVolume > 0): the roll is drawn
        // BEFORE the dust loop, and the owner cue's roll after it.
        let mut p = player(&w);
        let mut npcs = vec![zombie(1620.0, 810.0)];
        let mut pool = ProjectilePool::new();
        let mut rng = UnifiedRandom::new(7);
        let mut dmg = 10;
        try_making_snapping_stone_strike(
            &mut pool, &w, &mut npcs, &mut p, 0,
            hitbox, 0, &mut dmg, 0, None,
            Some(listener(1.0, (vcx, vcy))), &mut rng,
        );
        let mut witness = UnifiedRandom::new(7);
        witness.next_range(-6, 7); // Item72 pitch roll
        dust_witness(&mut witness);
        witness.next_range(-6, 7); // owner Item30 pitch roll
        assert_eq!(rng.peek(), witness.peek(), "audible: both rolls inline in order");
        let cues = pool.drain_striking_sounds();
        assert_eq!(cues.len(), 2, "Item72 + owner Item30");
        assert_eq!(cues[0].style, "Item72", "victim burst cue first");
        assert_eq!(cues[1].style, "Item30", "owner cue pushed last");
        assert!(cues.iter().all(|s| s.pitch_roll.is_some()), "rolls carried to the drain");
    }
}
