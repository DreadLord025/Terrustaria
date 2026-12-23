//! W4-f20 F7 — the Harpy-charm chain: the ai[2]-bits PRODUCER and the
//! AI_001 tail it feeds (census research/26f F7). The 26f first pass
//! recorded the tail as inert-unported ("the ai[2] bits stay 0"); this
//! round censused the WRITER and found it unclaimed-small: the producer
//! is NOT item-use — it is the per-tick `Player.Update_HarpyCharm`
//! accessory scan (`Player.cs:24743` → `:28651-28715`), so the whole
//! chain ports together (the F3 "row+arm together" pattern applied to
//! producer+tail).
//!
//! The chain, in the C#'s own order:
//! 1. the equip grants (`ApplyEquipFunctional` `Player.cs:14585`
//!    6166 Harpy Charm / `:14682` 6180 Seraph Necklace /
//!    `:14687` 6181 Phoenix Quiver) arm `accHarpyCharm` (+ the
//!    seraph/phoenix halves); `ResetEffects` clears them per tick
//!    (`:18572-18573`) — the port's `player.rs` arms.
//! 2. [`update_harpy_charm`] (`Player.cs:28651-28662`): the cooldown
//!    decrements while positive, else [`harpy_charm_effect`] runs.
//! 3. [`harpy_charm_effect`] (`:28664-28715`): the 1000-slot scan picks
//!    the owner's NEAREST uncharmed aiStyle-1 arrow 400..1200 px out
//!    with a 1600-px line-of-sight target, then [`apply_harpy_charm`].
//! 4. [`apply_harpy_charm`] (`Projectile.cs:58762-58799`): the π turn
//!    toward the target, the ai[2] bit writes (HarpyCharmed +
//!    PhoenixQuivered/SeraphNecklaced per the itemID), the 300-tick
//!    timeLeft cap. The `NetMessage.SendData(27)` (`:58784`) is immediate,
//!    outside the `netSpam` budget: it arms `net_sync_now` (drained by
//!    `netglue::proj_sync_cadence` through `ProjSync::sync_now`); the
//!    `ParticleOrchestrator` request (`:58794-58798`) spawns no port
//!    particle layer, but its cue and its `Main.rand` draws are kept —
//!    see [`apply_harpy_charm`].
//! 5. [`charm_tail`] (`Projectile.cs:58735-58759`): the AI_001 tail —
//!    while charmed-and-unconsumed, the per-sub-step π turn toward the
//!    1600-px LOS target, the <1 normalize and the <12 ×1.05 accel; a
//!    lost target sets the Consumed bit (the charm is spent).
//! 6. [`damage_npc_on_hit`] (`Projectile.cs:13641-13648`): on every
//!    player-owned aiStyle-1 arrow hit, after `StrikeNPC` (`:13630`) and
//!    `TagEffectStack.OnHit` (`:13639`), set HarpyCharmConsumed AND
//!    HarpyCharmed on ai[2] + `netUpdate` (the arrow is spent on impact).
//!
//! The ai[2] bits are the `AI_001_Features` FloatIntUnion
//! (`Projectile.cs:242-293`): bit 0 HarpyCharmed, bit 1
//! HarpyCharmConsumed, bit 2 PhoenixQuivered, bit 3 SeraphNecklaced —
//! the low four mantissa bits of the f32, so the small-integer bit
//! patterns survive the float round-trip exactly (1.4e-45 .. 1.1e-44,
//! far from any arithmetic the ai[2] slot sees elsewhere).
//!
//! RNG: the scan and the tail draw NOTHING (`FindTargetWithLineOf-
//! Sight` is a deterministic scan, `rotateTowards` pure trig). The
//! charm application is NOT draw-free, though:
//! `ParticleOrchestrator.Spawn_HarpyCharm` plays
//! `SoundEngine.PlaySound(SoundID.Item39/Item20, positionInWorld, 0f, 1f)`
//! BEFORE the particle loops (`ParticleOrchestrator.cs:512`, loops
//! `:514-561`). The style facade (`SoundEngine.cs:93-100`) routes to
//! `LegacySoundPlayer.PlaySound(type = 2, num = 39/20)`, whose default arm
//! draws `Main.rand.Next(-6, 7) * 0.01` for the pitch
//! (`LegacySoundPlayer.cs:631-633`) AFTER the attenuation gate
//! (`:369-436`) — one `Next(-6, 7)` per audible play. The particle loops
//! then burn 36 (6166) / 71 (6180, 6181) `Main.rand` values
//! (`ParticleOrchestrator.cs:529-532`, `:551-554`, `:561`). The
//! C#-faithful [`update_harpy_charm_mut`] therefore consumes 37 (6166) /
//! 72 (6180, 6181) draws on the `UpdatePlayers` stream in C# order:
//! sound `:512` (the case-2 roll + the audio-only `GetRandomPitch`
//! `NextFloat`) then the particles. Production callers
//! (`world_sim/player.rs`, the `Main.myPlayer` block `Player.cs:24743`)
//! go through [`update_harpy_charm_mut`] with `&mut app.audio`. The
//! legacy [`update_harpy_charm`] (`&Audio`) entry is kept only as a
//! compatibility/test sink: it plays through `play_at` with the bank
//! names "Item_39"/"Item_20" and burns the `Next(-6, 7)` roll on `rng`
//! unconditionally (no attenuation gate). The PhoenixQuivered
//! dust gate
//! (`Projectile.cs:54944-54951`, the `Next(3)` + the
//! `NextVector2Circular(3,3)` pair + the `NextFloat` scale) is a
//! separate draw site the bits feed; it stays SKIPPED with the dust
//! layer (the ai001_a/b/c/d/e convention — the 26f riders census row),
//! so the bit-2 write is state-only here.
//!
//! Wiring: [`charm_tail`] rides the END of every aiStyle-1 flight body
//! (after the `flag8` clamp `:58718-58734`, before the movement — the
//! C#'s `:58735` slot): the generic `ai_style1_flight`, the slice-A/D/E
//! `finish` tails, `special_arrows::step`, the moonlord `finish_flight`
//! and the darts step. The early-return paths (the 709 age kill, the
//! 640 settle kill, the 442 arrival) skip it exactly as the C# `return`
//! exits AI_001 before `:58735`. The producer rides `update_player`
//! beside `update_snapping_stone` and before `ammo_cycling.tick` /
//! `update_snake_band` at both site folds (the C# `:24742` < `:24743` <
//! `:24744` < `:24745` order; the `grant_ammo_mastery` precedent).

use glam::Vec2;
use tr_core::{UnifiedRandom, World};

use crate::audio::Audio;
use crate::npc::Npc;
use crate::player::Player;
use crate::projectile::{
    find_target_with_line_of_sight_pub, npc_center, proj_data, rotate_towards, safe_normalize_or,
    Projectile, ProjectilePool,
};

/// `AI_001_Features.HarpyCharmed` — bit 0 (`Projectile.cs:246-256`).
pub(crate) const HARPY_CHARMED: u32 = 1 << 0;
/// `AI_001_Features.HarpyCharmConsumed` — bit 1 (`:258-268`).
pub(crate) const HARPY_CHARM_CONSUMED: u32 = 1 << 1;
/// `AI_001_Features.PhoenixQuivered` — bit 2 (`:270-280`).
pub(crate) const PHOENIX_QUIVERED: u32 = 1 << 2;
/// `AI_001_Features.SeraphNecklaced` — bit 3 (`:282-292`).
pub(crate) const SERAPH_NECKLACED: u32 = 1 << 3;

/// The `FloatIntUnion` read: the ai[2] float's bit pattern.
pub(crate) fn bits(p: &Projectile) -> u32 {
    p.ai[2].to_bits()
}

/// The sound sink the charm cue writes to. The legacy `&Audio` entry
/// ([`update_harpy_charm`]) keeps `play_at`; the C#-faithful
/// [`update_harpy_charm_mut`] uses `play_use_sound` so the legacy case-2
/// pitch roll (`Main.rand.Next(-6, 7)`, `LegacySoundPlayer.cs:631-633`)
/// rides the `UpdatePlayers` rng after the attenuation gate.
enum CharmAudio<'a> {
    Legacy(&'a Audio),
    Jitter(&'a mut Audio),
}

/// `Player.Update_HarpyCharm` (`Player.cs:28651-28662`): the cooldown
/// decrements while positive; at zero the effect scan runs. Called from
/// `Player.Update`'s `Main.myPlayer == i` block (`:24736-24748`), between
/// `Update_SnappingStone` (`:24742`, unported — the snapping-stone lane)
/// and `Update_AmmoCycler` (`:24744`). `rng` is the `UpdatePlayers`
/// stream `Main.rand` (the landed charm's `Spawn_HarpyCharm` draws,
/// `ParticleOrchestrator.cs:529-561`); `audio` plays its cue (`:512`).
///
/// Legacy `&Audio` entry: no production caller since the live
/// `world_sim/player.rs` sites moved to [`update_harpy_charm_mut`]
/// (`&mut app.audio`). Its `CharmAudio::Legacy` arm plays the bank cue
/// via `play_at` and burns the case-2 `Next(-6, 7)` roll on `rng`; use
/// [`update_harpy_charm_mut`] for the C#-faithful attenuation-gated
/// behaviour.
#[allow(dead_code)]
pub(crate) fn update_harpy_charm(
    p: &mut Player,
    pool: &mut ProjectilePool,
    world: &World,
    npcs: &[Npc],
    local_owner: u8,
    rng: &mut UnifiedRandom,
    audio: &Audio,
) {
    update_harpy_charm_impl(
        p,
        pool,
        world,
        npcs,
        local_owner,
        rng,
        CharmAudio::Legacy(audio),
    );
}

/// C#-faithful entry point of `Player.Update_HarpyCharm` (`Player.cs:
/// 28651-28662`): identical to [`update_harpy_charm`] but threads
/// `&mut Audio`, so the landed `Spawn_HarpyCharm` cue plays through
/// `Audio::play_use_sound` and burns the case-2 `Main.rand.Next(-6, 7)`
/// pitch draw (`LegacySoundPlayer.cs:631-633`) on `rng` BEFORE the
/// particle loops (`ParticleOrchestrator.cs:512` precedes `:514-561`).
/// Called from both `Main.myPlayer` block sites in `world_sim/player.rs`
/// (`Player.cs:24743`, after `Update_SnappingStone` and before
/// `Update_AmmoCycler`/`Update_SnakeBand`) with `&mut app.audio`.
pub(crate) fn update_harpy_charm_mut(
    p: &mut Player,
    pool: &mut ProjectilePool,
    world: &World,
    npcs: &[Npc],
    local_owner: u8,
    rng: &mut UnifiedRandom,
    audio: &mut Audio,
) {
    update_harpy_charm_impl(
        p,
        pool,
        world,
        npcs,
        local_owner,
        rng,
        CharmAudio::Jitter(audio),
    );
}

fn update_harpy_charm_impl(
    p: &mut Player,
    pool: &mut ProjectilePool,
    world: &World,
    npcs: &[Npc],
    local_owner: u8,
    rng: &mut UnifiedRandom,
    audio: CharmAudio<'_>,
) {
    if p.acc_harpy_charm_cooldown > 0 {
        p.acc_harpy_charm_cooldown -= 1;
    } else {
        harpy_charm_effect(p, pool, world, npcs, local_owner, rng, audio);
    }
}

/// `Player.HarpyCharmEffect` (`Player.cs:28448-28490`): the nearest-arrow
/// charm scan. The constants are the C#'s: 400 px minimum, 1200 px
/// maximum, 1600 px target range, 90-tick cooldown (Seraph ×0.8 → 72).
/// The scan walks the pool in slot order (`for i < 1000`); the
/// `!(num7 < num) && !(num7 >= num6) && !(num7 > num2)` gate is the
/// `[400, min(1200, best))` window — the strict `< num6` keeps the FIRST
/// (lowest-slot) arrow on a distance tie, exactly the C#'s.
fn harpy_charm_effect(
    p: &mut Player,
    pool: &mut ProjectilePool,
    world: &World,
    npcs: &[Npc],
    local_owner: u8,
    rng: &mut UnifiedRandom,
    audio: CharmAudio<'_>,
) {
    // `:28450-28453` — the flag/cooldown gate.
    if !p.acc_harpy_charm || p.acc_harpy_charm_cooldown > 0 {
        return;
    }
    let (min_dist, max_dist, target_range) = (400.0f32, 1200.0, 1600.0);
    // `:28457-28461` — the Seraph cooldown cut: `(int)(90f * 0.8f)` = 72.
    let cooldown = if p.acc_seraph_necklace {
        (90.0f32 * 0.8) as i32
    } else {
        90
    };
    let (px, py) = p.center();
    let player_center = Vec2::new(px, py);
    let mut best_slot: i32 = -1;
    let mut best_target: i32 = -1;
    let mut best_dist = f32::MAX;
    for (i, q) in pool.slots().iter().enumerate() {
        // `:28468` — active && arrow && owner && aiStyle 1 && !HarpyCharmed.
        if !q.active || !q.arrow || q.owner != local_owner {
            continue;
        }
        if proj_data(q.kind).map_or(0, |d| d.ai_style) != 1 {
            continue;
        }
        if bits(q) & HARPY_CHARMED != 0 {
            continue;
        }
        let qc = Vec2::new(q.pos.x + q.w * 0.5, q.pos.y + q.h * 0.5);
        // `:28472-28473` — `base.Distance(projectile.Center)`: the C#
        // `Entity.Distance` is the centre-to-centre length.
        let dist = player_center.distance(qc);
        if dist < min_dist || dist >= best_dist || dist > max_dist {
            continue;
        }
        // `:28475` — the arrow's own 1600-px LOS scan (the local-immunity
        // slice rides the pool's flattened array, `:45645`).
        let target = find_target_with_line_of_sight_pub(
            world,
            npcs,
            q.pos,
            q.w,
            q.h,
            target_range,
            pool.local_immunity_slice(i),
        );
        if target >= 0 {
            best_dist = dist;
            best_slot = i as i32;
            best_target = target;
        }
    }
    if best_slot >= 0 {
        // `:28486` — the itemID pick: Phoenix 6181 > Seraph 6180 > 6166.
        let item_id = if p.has_phoenix_quiver {
            6181
        } else if p.acc_seraph_necklace {
            6180
        } else {
            6166
        };
        apply_harpy_charm(
            &mut pool.slots_mut()[best_slot as usize],
            npcs,
            best_target as usize,
            item_id,
            rng,
            audio,
        );
        // `:28488` — the cooldown arms only on a landed charm.
        p.acc_harpy_charm_cooldown = cooldown;
    }
}

/// `Projectile.ApplyHarpyCharm` (`Projectile.cs:58762-58799`): the pi
/// turn toward the target (`Utils.rotateTowards`, `:58767`), the
/// `velocity *= 1f` no-op (`:58768`), the bit writes (`:58769-58779`,
/// item flags `:58765-58766`) and the 300-tick life cap (`:58780-58783`).
/// The `SendData(27)` (`:58784`) is the immediate AI-moment send, outside
/// the `netSpam` budget: it arms `net_sync_now` (drained through
/// `ProjSync::sync_now`); the particle
/// request (`:58785-58798`, `RequestParticleSpawn` `:58794-58798`)
/// spawns no port particle layer (renderer skip, research/15), but keeps
/// `Spawn_HarpyCharm`'s cue (`ParticleOrchestrator.cs:512`) and its
/// `Main.rand` draws (`:529-532`, `:551-554`, `:561`).
fn apply_harpy_charm(
    p: &mut Projectile,
    npcs: &[Npc],
    target: usize,
    item_id: u16,
    rng: &mut UnifiedRandom,
    audio: CharmAudio<'_>,
) {
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:58764-58767` — maxChange π, the turn toward the NPC centre.
    p.vel = rotate_towards(center, p.vel, npc_center(&npcs[target]), std::f32::consts::PI);
    // `:58768` — `velocity *= 1f` (the C# no-op, kept for the cite).
    p.vel *= 1.0;
    // `:58769-58779` — the bit writes: HarpyCharmed always; the
    // PhoenixQuivered bit iff itemID 6181, SeraphNecklaced iff 6180.
    let mut b = bits(p) | HARPY_CHARMED;
    if item_id == 6181 {
        b |= PHOENIX_QUIVERED;
    }
    if item_id == 6180 {
        b |= SERAPH_NECKLACED;
    }
    p.ai[2] = f32::from_bits(b);
    // `:58780-58783` — the life cap.
    if p.time_left > 300 {
        p.time_left = 300;
    }
    // `:58784` — `NetMessage.SendData(27, -1, -1, null, whoAmI)`: the
    // immediate `27` at the AI moment, outside the `netSpam` budget (the C#
    // `ApplyHarpyCharm` sets no netUpdate; the site is unguarded).
    p.net_sync_now = true;
    // `:58785-58798` — the `ParticleOrchestrator` request. The particle
    // body is the documented renderer skip (research/15: no particle
    // renderer; the FadingParticle/PrettySparkle requests are dropped
    // project-wide), but `Spawn_HarpyCharm` plays its cue
    // (`ParticleOrchestrator.cs:512`) and then burns `Main.rand` in the
    // fading/sparkle loops (`:529-532`, `:551-554`, `:561`), so those
    // draws run here on the `UpdatePlayers` stream in C# order: sound
    // `:512` (the legacy case-2 `Next(-6, 7)` on an audible play,
    // `LegacySoundPlayer.cs:631-633`), then the particle loops. Phoenix
    // (6181) → `PhoenixQuiver` (Item20, 1 + 71 draws); Seraph (6180) →
    // `SeraphNecklace` (Item39, 1 + 71 draws); else `HarpyCharm`
    // (Item39, 1 + 36 draws).
    match audio {
        CharmAudio::Jitter(audio) => {
            let _ = play_harpy_charm_sound(audio, center, item_id, rng);
        }
        CharmAudio::Legacy(audio) => {
            // Bank keys are `Item_39`/`Item_20` (`audio.rs` SFX_CUES); the
            // legacy `&Audio` sink (`play_at`) still burns the C# case-2
            // pitch roll (`LegacySoundPlayer.cs:631-633`) on `rng` BEFORE
            // the particle loops (C# order: `:512` then `:514-561`).
            let cue = if item_id == 6181 { "Item_20" } else { "Item_39" };
            audio.play_at(cue, center.x, center.y, 1.0);
            let _ = rng.next_range(-6, 7);
        }
    }
    harpy_charm_particle_draws(rng, item_id);
}

/// `Projectile.cs:54944-54951` — the `AI_001` head every aiStyle-1
/// sub-step runs BEFORE its per-kind arm: while `ai[2]` carries
/// `PhoenixQuivered`, `Main.rand.Next(3)` is drawn every tick, and on 0 a
/// dust-6 sparkle spawns at `Center` with a `NextVector2Circular(3, 3)`
/// velocity (two draws), `noGravity`, `scale = 1.3 + NextFloat() * 0.4`
/// (one draw) and `velocity += base.velocity * 0.1`. Called ONCE per
/// aiStyle-1 tick from the pool dispatch (`projectile.rs`), ahead of the
/// special-arrow/slice/rider/generic flight arms (c19289).
pub(crate) fn phoenix_quivered_head(
    p: &Projectile,
    world: &World,
    rng: &mut dyn tr_core::loot::DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    if bits(p) & PHOENIX_QUIVERED != 0 && rng.next_range(0, 3) == 0 {
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        let vel = crate::projectile_trail_dust::next_vector2_circular(rng, 3.0, 3.0);
        let idx = dust.new_dust_perfect(
            &mut crate::projectile_trail_dust::DustDraw(rng),
            dust_ctx,
            world,
            center,
            6,
            Some(vel),
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.scale = 1.3 + rng.next_float() * 0.4;
        d.velocity += p.vel * 0.1;
    }
}

/// `ParticleOrchestrator.Spawn_HarpyCharm`'s cue
/// (`ParticleOrchestrator.cs:478-485`, `:512`): `SoundID.Item39` at the
/// arrow centre, or `SoundID.Item20` for the Phoenix Quiver (itemID
/// 6181); the Seraph Necklace (6180) keeps Item39. Both are
/// `LegacySoundStyle(2, 39|20)` rows (`soundid.rs` `Item39`/`Item20`;
/// `SoundID.cs`), so `SoundEngine.cs:93-100` routes to
/// `LegacySoundPlayer.PlaySound(type = 2, num = 39/20, ...)`: after the
/// attenuation gate (`:369-436`) the default arm draws
/// `Main.rand.Next(-6, 7) * 0.01` for the pitch
/// (`LegacySoundPlayer.cs:631-633`) — that draw is consumed on `rng`
/// here, BEFORE the particle loops. The audio-only `GetRandomPitch`
/// `NextFloat` (`SoundEngine.cs:99`, variance 0) rides
/// `Audio::sound_style_random` inside `play_use_sound`. Returns the
/// resolved cue name (`"Item_39"` / `"Item_20"`), the test seam.
fn play_harpy_charm_sound(
    audio: &mut Audio,
    center: Vec2,
    item_id: u16,
    rng: &mut UnifiedRandom,
) -> Option<&'static str> {
    let style = if item_id == 6181 { 20 } else { 39 };
    let idx = crate::soundid::SOUND_STYLES
        .iter()
        .position(|s| s.sound_id == 2 && s.style == style)?;
    audio.play_use_sound(idx as u16, center.x, center.y, 0.0, rng)
}

/// `ParticleOrchestrator.Spawn_HarpyCharm`'s `Main.rand` draws
/// (`ParticleOrchestrator.cs:472-591`), kept for stream parity; the
/// FadingParticle/PrettySparkle bodies (`:514-535` / `:536-557` /
/// `:558-590`, added to `Main.ParticleSystem_World_OverPlayers`) are the
/// documented renderer skip (research/15: no particle renderer exists;
/// every orchestrator site drops the RNG-free pool requests).
///
/// Per fading particle (`num2` loop `:514-535`, `num3` loop `:536-557`):
/// `movementVector.RotatedByRandom` = 2 `NextDouble` (`Utils.cs:1777-
/// 1780`) + `NextFloat` (`:529`/`:551`) + `NextFloat` (`:531`/`:553`) +
/// `NextFloatDirection` (`:532`/`:554`) = 5 draws. `num2`=4 / `num3`=3
/// (6166) and 8 / 6 (6180, 6181 — each `*= 2` at `:500-511`), plus the
/// pretty sparkle's `Next(20, 40)` (`:561`): **36 draws (6166) / 71
/// draws (6180, 6181)**. The two loops draw identically, so one
/// `num2 + num3` pass preserves the count and order.
pub(crate) fn harpy_charm_particle_draws(rng: &mut UnifiedRandom, item_id: u16) {
    let doubled = item_id == 6180 || item_id == 6181;
    let (num2, num3): (i32, i32) = if doubled { (8, 6) } else { (4, 3) };
    for _ in 0..(num2 + num3) {
        rng.next_double(); // RotatedByRandom (`Utils.cs:1777-1780`)
        rng.next_double(); // RotatedByRandom
        rng.next_float(); // `:529`/`:551` — the velocity scale
        rng.next_float(); // `:531`/`:553` — the rotation
        rng.next_float_direction(); // `:532`/`:554` — the rotation velocity
    }
    rng.next_range(20, 40); // `:561` — the pretty sparkle's time to live
}

/// `AI_001`'s Harpy-charm tail (`Projectile.cs:57769-57793`): the
/// per-sub-step steer for a charmed, unconsumed arrow. Runs at the END
/// of AI_001 — after the `flag8` clamp (`:57753-57768`), before
/// `HandleMovement` — so every aiStyle-1 flight body calls it as its
/// last AI-side step. The early-return paths (the C# `Kill(); return`
/// arms) skip it exactly as the C# `return` exits before `:57769`.
///
/// `:57769-57772` — `!HarpyCharmed || HarpyCharmConsumed` → return (the
/// no-accessory case: ai[2] stays 0, the tail is a two-bit test).
/// `:57773-57787` — the 1600-px LOS retarget; on a target the π turn,
/// then the <1 `SafeNormalize(UnitY)` and the <12 ×1.05 accel.
/// `:57788-57793` — no target: the Consumed bit sets (the charm is
/// spent — the arrow flies on unsteered) + `netUpdate`.
pub(crate) fn charm_tail(p: &mut Projectile, world: &World, npcs: &[Npc], immune: &[i32]) {
    let b = bits(p);
    if b & HARPY_CHARMED == 0 || b & HARPY_CHARM_CONSUMED != 0 {
        return;
    }
    let target = find_target_with_line_of_sight_pub(world, npcs, p.pos, p.w, p.h, 1600.0, immune);
    if target >= 0 {
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        // `:57778` — the π turn (maxChange = π, `:57774`).
        p.vel = rotate_towards(
            center,
            p.vel,
            npc_center(&npcs[target as usize]),
            std::f32::consts::PI,
        );
        // `:57779-57782` — the <1 normalize (the UnitY default).
        if p.vel.length() < 1.0 {
            p.vel = safe_normalize_or(p.vel, Vec2::Y);
        }
        // `:57783-57786` — the <12 accel.
        if p.vel.length() < 12.0 {
            p.vel *= 1.05;
        }
    } else {
        // `:57790-57792` — the Consumed bit + the sync flag.
        p.ai[2] = f32::from_bits(b | HARPY_CHARM_CONSUMED);
        p.net_update = true;
    }
}

/// `Projectile.cs:13641-13648` - DamageNPC's on-hit charm consumption,
/// immediately after `StrikeNPC` (`:13630`) and `TagEffectStack.OnHit`
/// (`:13639`):
/// ```csharp
/// if ((arrow & ownedBySomeone) && aiStyle == 1) {
///     AI_001_Features f = new AI_001_Features(ai[2]);
///     f.HarpyCharmConsumed = true;
///     f.HarpyCharmed = true;
///     ai[2] = f.Bits;
///     netUpdate = true;
/// }
/// ```
/// `owned_by_someone` is the caller's C# `ownedBySomeone` (`!npcProj &&
/// !trap`, `Projectile.cs:581-591`; the port's damage_pve locals are
/// `owner < 255 && !trap`). Sets BOTH bits on every hit of a player-owned
/// aiStyle-1 arrow (preserving the other ai[2] bits) and flags the sync.
///
/// Wired into `projectile.rs`'s DamageNPC equivalents: `damage_pve`
/// right after `tag_on_hit` (C# `:13639`) and `damage_pve_boxed_world`
/// right after `strike_projectile` (C# `:13630`/`:13641`).
pub(crate) fn damage_npc_on_hit(p: &mut Projectile, owned_by_someone: bool) {
    if p.arrow && owned_by_someone && proj_data(p.kind).map_or(0, |d| d.ai_style) == 1 {
        let b = bits(p) | HARPY_CHARMED | HARPY_CHARM_CONSUMED;
        p.ai[2] = f32::from_bits(b);
        p.net_update = true;
    }
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value below is hand-derived from the cited C# lines;
// the state witnesses ride `drive_harpy_charm`'s fixed zero-seed stream +
// headless `Audio`, and the F470 draw-order witnesses replay the exact
// `Main.rand` calls on a twin `UnifiedRandom`.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::SlimeVariant;
    use crate::projectile::{FlailInputs, YoyoInputs, WOODEN_ARROW};

    /// Test shim for the landed 7-arg [`super::update_harpy_charm_mut`]: a
    /// fixed zero-seed stream and a headless `Audio` keep the call sites
    /// (and every state assertion) unchanged; the draw-order witnesses
    /// below drive the same entry with their own explicit rng. All
    /// witnesses drive owner 0.
    fn drive_harpy_charm(p: &mut Player, pool: &mut ProjectilePool, w: &World, npcs: &[Npc]) {
        let mut rng = UnifiedRandom::new(0);
        let mut audio = Audio::new(None);
        super::update_harpy_charm_mut(p, pool, w, npcs, 0, &mut rng, &mut audio);
    }

    fn world() -> World {
        World::new("t".into(), 256, 128)
    }

    /// A player centred at (1000, 800) with the charm flag armed.
    fn charmer(w: &World) -> Player {
        let mut p = Player::spawn(w);
        // centre = x + width/2; pin the centre directly.
        p.x = 1000.0 - p.width * 0.5;
        p.y = 800.0 - p.height * 0.5;
        p.acc_harpy_charm = true;
        p
    }

    /// A blue slime (life 25 > 5, chaseable) centred at (cx, cy).
    fn slime_at(cx: f32, cy: f32) -> Npc {
        let mut n = Npc::spawn_slime_sky(0.0, 0.0, SlimeVariant::Blue);
        let (w, h) = n.size();
        n.x = cx - w * 0.5;
        n.y = cy - h * 0.5;
        n
    }

    /// A wooden arrow (arrow=true, aiStyle 1) at the given centre, flying
    /// right at `speed`, owner 0, timeLeft 1200.
    fn arrow_at(pool: &mut ProjectilePool, cx: f32, cy: f32, speed: f32) -> usize {
        pool.spawn_with_data_ai_owned(
            WOODEN_ARROW,
            0,
            cx - 5.0,
            cy - 5.0,
            speed,
            0.0,
            10,
            2.0,
            0.0,
            0.0,
        )
        .expect("the 1 row")
    }

    /// The producer charms the nearest eligible arrow: the 400..1200 px
    /// window, the 1600-px LOS target, the ai[2] bit-0 write, the π turn
    /// and the 300-tick life cap (`Player.cs:28448-28490`,
    /// `Projectile.cs:57796-57824`).
    #[test]
    fn w4_f20_f7_the_producer_charms_the_nearest_arrow_in_the_window() {
        let w = world();
        let mut p = charmer(&w);
        let mut pool = ProjectilePool::new();
        // Too close (< 400): never charmed.
        let near = arrow_at(&mut pool, 1200.0, 800.0, 6.0); // 200 px out
        // In the window (600 px), with a target 300 px beyond it.
        let mid = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        // Farther (900 px) — the nearer mid arrow wins.
        let far = arrow_at(&mut pool, 1900.0, 800.0, 6.0);
        let npcs = vec![slime_at(1900.0, 800.0)];
        drive_harpy_charm(&mut p, &mut pool, &w, &npcs);
        assert_eq!(bits(&pool.slots()[near]), 0, "the <400 px arrow stays uncharmed");
        assert_eq!(bits(&pool.slots()[far]), 0, "the farther arrow loses to the nearer");
        let q = &pool.slots()[mid];
        assert_eq!(bits(q) & HARPY_CHARMED, HARPY_CHARMED, ":57804 — bit 0");
        assert_eq!(bits(q) & PHOENIX_QUIVERED, 0, "no phoenix quiver");
        assert_eq!(bits(q) & SERAPH_NECKLACED, 0, "no seraph necklace");
        // The π turn: the arrow flies +X, the target is +X — no turn.
        assert_eq!(q.vel, Vec2::new(6.0, 0.0), ":57801 — the turn keeps the heading");
        assert_eq!(q.time_left, 300, ":57814-57817 — the 1200 life caps at 300");
        assert!(q.net_sync_now, ":58784 — the immediate 27 flag");
        assert_eq!(p.acc_harpy_charm_cooldown, 90, ":28488 — the 90-tick cooldown");
    }

    /// The Seraph necklace cuts the cooldown 90 → 72 and sets bit 3; the
    /// Phoenix quiver sets bit 2 (`Player.cs:28458-28461`/`:28486`,
    /// `Projectile.cs:57805-57812`).
    #[test]
    fn w4_f20_f7_the_seraph_and_phoenix_halves_write_their_bits() {
        let w = world();
        let mut pool = ProjectilePool::new();
        let npcs = vec![slime_at(1900.0, 800.0)];
        // Seraph: cooldown 72, bit 3.
        let mut p = charmer(&w);
        p.acc_seraph_necklace = true;
        let s = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        drive_harpy_charm(&mut p, &mut pool, &w, &npcs);
        assert_eq!(p.acc_harpy_charm_cooldown, 72, "(int)(90 * 0.8) = 72");
        assert_eq!(bits(&pool.slots()[s]) & SERAPH_NECKLACED, SERAPH_NECKLACED);
        // Phoenix: cooldown 90, bit 2 (the phoenix pick wins over seraph).
        let mut p2 = charmer(&w);
        p2.has_phoenix_quiver = true;
        p2.acc_seraph_necklace = true;
        let mut pool2 = ProjectilePool::new();
        let ph = arrow_at(&mut pool2, 1600.0, 800.0, 6.0);
        drive_harpy_charm(&mut p2, &mut pool2, &w, &npcs);
        assert_eq!(p2.acc_harpy_charm_cooldown, 72, "the seraph cut still applies");
        let b = bits(&pool2.slots()[ph]);
        assert_eq!(b & PHOENIX_QUIVERED, PHOENIX_QUIVERED, "the 6181 pick");
        assert_eq!(b & SERAPH_NECKLACED, 0, "the phoenix pick is exclusive");
    }

    /// The cooldown gates the scan: while positive it decrements and no
    /// charm lands; at zero the scan re-arms (`Player.cs:28438-28445`).
    #[test]
    fn w4_f20_f7_the_cooldown_gates_the_recharm() {
        let w = world();
        let mut p = charmer(&w);
        p.acc_harpy_charm_cooldown = 2;
        let mut pool = ProjectilePool::new();
        let a = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        let npcs = vec![slime_at(1900.0, 800.0)];
        drive_harpy_charm(&mut p, &mut pool, &w, &npcs);
        assert_eq!(p.acc_harpy_charm_cooldown, 1, "the decrement");
        assert_eq!(bits(&pool.slots()[a]), 0, "no charm while cooling");
        drive_harpy_charm(&mut p, &mut pool, &w, &npcs);
        assert_eq!(p.acc_harpy_charm_cooldown, 0);
        assert_eq!(bits(&pool.slots()[a]), 0, "the zero tick still decrements to 0 first");
        // The NEXT tick (cooldown already 0) runs the scan.
        drive_harpy_charm(&mut p, &mut pool, &w, &npcs);
        assert_eq!(bits(&pool.slots()[a]) & HARPY_CHARMED, HARPY_CHARMED);
        assert_eq!(p.acc_harpy_charm_cooldown, 90, "the re-arm");
    }

    /// The tail steers a charmed arrow at the target: the π turn, the <12
    /// ×1.05 accel (`Projectile.cs:57773-57787`). A lost target sets the
    /// Consumed bit (`:57788-57793`).
    #[test]
    fn w4_f20_f7_the_tail_steers_and_consumes_on_a_lost_target() {
        let w = world();
        let mut pool = ProjectilePool::new();
        let a = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        // Charm it by hand (bit 0), the target ABOVE the arrow.
        pool.slots_mut()[a].ai[2] = f32::from_bits(HARPY_CHARMED);
        let npcs = vec![slime_at(1600.0, 500.0)];
        let immune = [0i32; 256];
        charm_tail(&mut pool.slots_mut()[a], &w, &npcs, &immune);
        let q = &pool.slots()[a];
        // The π turn points the velocity straight up (−Y): (0, −6).
        assert!((q.vel.x - 0.0).abs() < 1e-4, "the turn faces the target: {:?}", q.vel);
        assert!((q.vel.y - (-6.0 * 1.05)).abs() < 1e-4, "the <12 accel: {:?}", q.vel);
        assert_eq!(bits(q) & HARPY_CHARM_CONSUMED, 0, "the target holds");
        // Now the target is gone (empty NPC slice): the Consumed bit sets.
        charm_tail(&mut pool.slots_mut()[a], &w, &[], &immune);
        let q = &pool.slots()[a];
        assert_eq!(bits(q) & HARPY_CHARM_CONSUMED, HARPY_CHARM_CONSUMED, ":57790");
        assert!(q.net_update, ":57792");
        // A consumed arrow no longer steers (the early return).
        let vel_before = q.vel;
        charm_tail(&mut pool.slots_mut()[a], &w, &npcs, &immune);
        assert_eq!(pool.slots()[a].vel, vel_before, "the consumed tail is inert");
    }

    /// The no-charm case: ai[2] = 0 → the tail is a two-bit no-op (the
    /// behaviour-correct no-accessory path, census 26f F7's inert claim).
    #[test]
    fn w4_f20_f7_the_uncharmed_arrow_tail_is_inert() {
        let w = world();
        let mut pool = ProjectilePool::new();
        let a = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        let npcs = vec![slime_at(1600.0, 500.0)];
        let immune = [0i32; 256];
        let before = pool.slots()[a].vel;
        charm_tail(&mut pool.slots_mut()[a], &w, &npcs, &immune);
        assert_eq!(pool.slots()[a].vel, before, "no charm, no steer");
        assert_eq!(pool.slots()[a].ai[2], 0.0, "the bits stay 0");
    }

    /// The pool seam: a charmed arrow steers through the live dispatch
    /// (the generic `ai_arrow` → `ai_style1_flight` → `charm_tail` chain).
    #[test]
    fn w4_f20_f7_the_seam_steers_a_charmed_arrow_through_the_dispatch() {
        let mut w = world();
        let mut pool = ProjectilePool::new();
        let a = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        pool.slots_mut()[a].ai[2] = f32::from_bits(HARPY_CHARMED);
        let mut npcs = vec![slime_at(1600.0, 500.0)];
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        pool.update(
            &mut w,
            &mut npcs,
            None,
            None,
            None,
            YoyoInputs::default(),
            FlailInputs::default(),
            &mut rng,
            0,
            true,
        );
        let q = &pool.slots()[a];
        // The tail turned the velocity toward the target (−Y) and the
        // flight integrated it: the arrow moved UP, not right.
        assert!(q.vel.y < 0.0, "the charm steer: {:?}", q.vel);
        assert!(q.pos.y < 800.0 - 5.0, "the upward move: {:?}", q.pos);
    }

    /// c19289 — `Projectile.cs:54944-54951`: the PhoenixQuivered `Next(3)` +
    /// dust-6 head belongs to EVERY aiStyle-1 arrow, not only the 15
    /// `special_arrows` kinds. A plain wooden arrow carrying bit 2 runs the
    /// gate in the pool dispatch (`phoenix_quivered_head`) before its
    /// generic flight and spawns the dust-6 sparkle.
    #[test]
    fn c19289_generic_ai_style1_arrow_runs_the_phoenix_quivered_head() {
        /// `Next(3)` returns 0 (the gate's taken arm); floats fixed.
        struct ZeroRng;
        impl tr_core::loot::DropRng for ZeroRng {
            fn next_range(&mut self, min: i32, _max: i32) -> i32 {
                min
            }
            fn next_float(&mut self) -> f32 {
                0.5
            }
        }
        let mut w = world();
        let mut pool = ProjectilePool::new();
        let a = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        pool.slots_mut()[a].ai[2] = f32::from_bits(PHOENIX_QUIVERED);
        let mut npcs = vec![slime_at(1600.0, 400.0)];
        let mut rng = ZeroRng;
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(
                w.width as f32 * tr_core::TILE_PX,
                w.height as f32 * tr_core::TILE_PX,
            ),
            max_dust_to_draw: 6000,
        };
        pool.update_dust(
            &mut w,
            &mut npcs,
            None,
            None,
            None,
            YoyoInputs::default(),
            FlailInputs::default(),
            &mut rng,
            0,
            true,
            &mut dust,
            &ctx,
        );
        let d = dust
            .slots()
            .iter()
            .find(|d| d.active && d.dust_type == 6)
            .expect("the AI_001 head dust-6 sparkle");
        assert!(d.no_gravity, "`dust.noGravity = true` (`:54948`)");
    }

    /// Replay `harpy_charm_particle_draws` on a twin stream (4+3 particles
    /// for 6166, 8+6 for the doubled 6180/6181: 5 draws each + the
    /// `Next(20, 40)` sparkle TTL — `ParticleOrchestrator.cs:529-561`).
    fn replay_particle_draws(rng: &mut UnifiedRandom, doubled: bool) {
        let (num2, num3): (i32, i32) = if doubled { (8, 6) } else { (4, 3) };
        for _ in 0..(num2 + num3) {
            rng.next_double(); // RotatedByRandom (`Utils.cs:1697-1700`)
            rng.next_double();
            rng.next_float(); // `:529`/`:551`
            rng.next_float(); // `:531`/`:553`
            rng.next_float_direction(); // `:532`/`:554`
        }
        rng.next_range(20, 40); // `:561`
    }

    /// F470 c2031 — `ParticleOrchestrator.cs:512` plays the cue BEFORE the
    /// particle loops, and `LegacySoundPlayer.cs:631-633` draws
    /// `Main.rand.Next(-6, 7)` for the case-2 pitch on the audible play.
    /// The C#-faithful entry therefore burns 37 (6166) / 72 (6180, 6181)
    /// makes on the `UpdatePlayers` stream: one `Next(-6, 7)` (sound
    /// `:512`) THEN the 36/71 particle draws (`:514-561`).
    #[test]
    fn f470_c2031_the_charm_cue_burns_the_case2_pitch_draw_before_the_particles() {
        for (phoenix, doubled) in [(false, false), (true, true)] {
            let w = world();
            let mut p = charmer(&w);
            p.has_phoenix_quiver = phoenix;
            let mut pool = ProjectilePool::new();
            let a = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
            let npcs = vec![slime_at(1900.0, 800.0)];
            let mut rng = UnifiedRandom::new(0);
            let mut audio = Audio::new(None);
            super::update_harpy_charm_mut(&mut p, &mut pool, &w, &npcs, 0, &mut rng, &mut audio);
            let mut twin = UnifiedRandom::new(0);
            let _ = twin.next_range(-6, 7); // LegacySoundPlayer.cs:631-633
            replay_particle_draws(&mut twin, doubled);
            assert_eq!(
                rng.peek(),
                twin.peek(),
                "phoenix={phoenix}: sound :512 (Next(-6,7)) then particles :514-561"
            );
            assert_eq!(bits(&pool.slots()[a]) & HARPY_CHARMED, HARPY_CHARMED);
        }
    }

    /// F470 c2031 — the cue mapping: item 6166 / 6180 play `SoundID.Item39`
    /// (style 39 → bank cue "Item_39"); 6181 plays `SoundID.Item20`
    /// (style 20 → "Item_20"). Each audible play consumes exactly ONE
    /// `Next(-6, 7)` pitch draw (`LegacySoundPlayer.cs:631-633`); the
    /// attenuation gate (`:369-436`) passes at (1600, 800) against the
    /// default headless listener (distance 1788 < 2500,
    /// `SOUND_ATTENUATION_DISTANCE`).
    #[test]
    fn f470_c2031_the_charm_sound_maps_item_ids_and_draws_the_pitch() {
        let mut audio = Audio::new(None);
        for (item_id, want) in [
            (6166u16, "Item_39"),
            (6180u16, "Item_39"),
            (6181u16, "Item_20"),
        ] {
            let mut rng = UnifiedRandom::new(31);
            let cue = super::play_harpy_charm_sound(
                &mut audio,
                Vec2::new(1600.0, 800.0),
                item_id,
                &mut rng,
            );
            assert_eq!(cue, Some(want), "item_id={item_id}");
            let mut twin = UnifiedRandom::new(31);
            let _ = twin.next_range(-6, 7);
            assert_eq!(
                rng.peek(),
                twin.peek(),
                "item_id={item_id}: exactly one case-2 pitch draw"
            );
        }
    }

    /// F470 c2032 — `Projectile.cs:13641-13648`: on EVERY hit of a
    /// player-owned aiStyle-1 arrow (`(arrow & ownedBySomeone) && aiStyle
    /// == 1`), after `StrikeNPC`/`TagEffectStack.OnHit`, set BOTH
    /// HarpyCharmed and HarpyCharmConsumed on ai[2] (preserving the other
    /// bits) and `netUpdate = true`. Non-owned, non-arrow and non-aiStyle-1
    /// shots stay untouched.
    #[test]
    fn f470_c2032_the_on_hit_consumes_and_charms_an_owned_arrow() {
        let mut pool = ProjectilePool::new();
        let a = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        pool.slots_mut()[a].ai[2] = f32::from_bits(SERAPH_NECKLACED);
        pool.slots_mut()[a].net_update = false;
        damage_npc_on_hit(&mut pool.slots_mut()[a], true);
        let q = &pool.slots()[a];
        assert_eq!(bits(q) & HARPY_CHARMED, HARPY_CHARMED, "bit 0");
        assert_eq!(
            bits(q) & HARPY_CHARM_CONSUMED,
            HARPY_CHARM_CONSUMED,
            "bit 1"
        );
        assert_eq!(
            bits(q) & SERAPH_NECKLACED,
            SERAPH_NECKLACED,
            "the other ai[2] bits survive"
        );
        assert_eq!(bits(q) & PHOENIX_QUIVERED, 0);
        assert!(q.net_update, ":13647");

        // ownedBySomeone false: untouched.
        let b = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        pool.slots_mut()[b].net_update = false;
        damage_npc_on_hit(&mut pool.slots_mut()[b], false);
        assert_eq!(bits(&pool.slots()[b]), 0);
        assert!(!pool.slots()[b].net_update);

        // Non-arrow (arrow flag false): untouched.
        let c = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        pool.slots_mut()[c].arrow = false;
        pool.slots_mut()[c].net_update = false;
        damage_npc_on_hit(&mut pool.slots_mut()[c], true);
        assert_eq!(bits(&pool.slots()[c]), 0);
        assert!(!pool.slots()[c].net_update);

        // Non-aiStyle-1 (kind 3 SHURIKEN, aiStyle 2) with the arrow flag
        // still set: untouched.
        let d = arrow_at(&mut pool, 1600.0, 800.0, 6.0);
        pool.slots_mut()[d].kind = 3;
        pool.slots_mut()[d].net_update = false;
        assert!(pool.slots()[d].arrow);
        damage_npc_on_hit(&mut pool.slots_mut()[d], true);
        assert_eq!(bits(&pool.slots()[d]), 0);
        assert!(!pool.slots()[d].net_update);
    }
}