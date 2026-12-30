//! S1-D-5 slice C — `AI_001`'s per-type arms for the MID-range rowed kinds
//! (`Projectile.cs:54933-58761`, the aiStyle-1 inline region). Slice A
//! (`projectile_ai001_a`, landed) owns the 14 low-id kinds
//! (14/81/83/98/100/180/184/248/259/270/325/389/436/438); slice B
//! (`projectile_ai001_b`, landed) owns 449/462/581/601/622/680/686/962/980.
//! This module takes every OTHER rowed aiStyle-1 kind of
//! `projectile/data.rs`'s census that has a real per-type `AI_001` branch —
//! the kind set is [`SLICE_C_KINDS`] and the dispatch seam in
//! `ProjectilePool::update`'s aiStyle-1 arm chains this gate AFTER A's and
//! B's; every other kind keeps its existing arm BYTE-IDENTICAL.
//!
//! Kind set (9): 110 BulletSnowman, 275 SeedPlantera, 276 PoisonSeedPlantera,
//! 634 NebulaBlaze1, 635 NebulaBlaze2, 645 PoisonDart, 662 Dd2Spear,
//! 675 DarkMageFlame, 685 Dd2SpearT3. B deferred 634/635 ("RNG-heavy") and
//! 645 ("placed-cloud state machine") — both land here: the blaze's only
//! state-feeding rand (`localAI[0] = -Next(48)`, `:55433`) feeds dust alone
//! (`:55529`), so the dust-skip convention covers it (see the RNG note).
//!
//! Census escape clause (already faithful on main, NOT claimed here):
//! - 1/2 WoodenArrow/FlameArrow: the generic `ai_arrow` flight IS their C#
//!   arm (`:58533-58544` gravity + `:58715` rotation; the port's omitted
//!   ai[0] pin is the documented generic-path convention).
//! - 20/88/355/660: `ai_style1_rider` (M4-PROJ-6, already per-type).
//! - 837: `ai_book_of_skulls` (already per-type).
//! - 178 CannonBomb: `AI_001` has ZERO `type == 178` references (verified
//!   by reading `:54933-58761`); with `timeLeft = 2` (`SetDefaults`
//!   `:2675-2683`) the generic 15-tick gravity is unreachable — the generic
//!   flight is byte-faithful for its whole 2-tick life.
//! Data deviations deferred (as slice A deferred 185): 185 TrapSpikyBall is
//! aiStyle **14** in C# (`:2751-2761`); 687 BetsyBreath is aiStyle **136**
//! (`:7359-7368`) — both rowed aiStyle 1 in `projectile/data.rs`, a separate
//! data-fix task.
//!
//! Structure mirrors `AI_001`'s own order per kind: the hook group above
//! the counter (`:54952-56907`), the `flag3` counter switch
//! (`:56908-57004`), the hook group below it (`:57005-57715`), the
//! pre-rotation/gravity else-if chain (`:57716-58545`), the rotation tail
//! (`:58547-58717`), the clamp (`:58718-58734`) and the movement stand-in.
//!
//! RNG: the module takes the `UpdateProjectiles` stream (`Main.cs:18055-18057`)
//! and consumes every `Main.rand` step of these kinds' C# blocks IN ORDER
//! (the dust draws run on the live `DustPool`; the sound bodies stay
//! unspawned, the slice-B convention). The
//! draws are dust-only, but they sit on the shared stream, so they must be
//! stepped (W3 audit `projectile_ai001_c_145`/`_239`):
//! - 634/635: the dust-type `Utils.SelectRandom` picks (`:55418`/`:55428`),
//!   `localAI[0] = -Main.rand.Next(48)` (`:55433` — its readers are the dust
//!   orbit phase at `:55529` and the `localAI[0]++`/48-wrap machine,
//!   `:55519-55523`), the alpha-0 orbit block's two `Dust.NewDust` calls
//!   (`:55524-55536`), and the dust gates
//!   `:55537`/`:55548`/`:55562`/`:55577`/`:55586` with their bodies.
//! - 645: the per-tick dust 229 spawn (`:57932`, `Dust.NewDust`'s internal
//!   jitter draws) — the `flag6` solid-tile read (`:57931`) feeds only
//!   `dust.noLight`, so the body is skipped with the dust.
//! - 110/275/276/662/675/685: no `Main.rand` at all in their blocks.
//!
//! CODE-ONLY MODE (S1-D-5 slice C): the witness tests at the bottom are
//! WRITTEN NOT RUN (no compiler invoked on this branch); they were verified
//! by re-reading the cited C# blocks and hand arithmetic.
//!
//! Deliberate skips (recorded in ANALYSIS "aiStyle-1 per-type arms, slice C"):
//! - Light (`Lighting.AddLight` `:55517`) — no such layer. DUST now rides
//!   the live `DustPool` (`DustPool::new_dust` ≡ `Dust.cs:76-263`): the
//!   off-screen cull, the pressure bands and the per-type tweaks (the
//!   type-242 / 59..65 `Next(-10, 6)`) are spent in C# order.
//!   `netUpdate` IS modelled at the C# sites: 634/635 lock (`:55462`) and
//!   retry reset (`:55473`), 645 scan-place (`:57987`), plus the 645
//!   blocked-move latch (`:18138`, `move_only`). SOUND now rides the
//!   `wants_sound` seam (S1-E-21h d76): the
//!   634/635 blaze Item34 (`:55434`), the 110 Item11 (`:56196`) and the
//!   275/276 Item17 (`:56288`/`:56293`). The 675 Dark Mage's
//!   `DD2_DarkMageAttack` (`:57429`) is a PlayTrackedSound — the D3
//!   trackable family, DEFERRED (its latch rides cue-less).
//! - 275/276's expert homing (`:58176-58195`) rides `npc_expert_mode(world)`
//!   in `Gravity::Seed`; the target is `owner` (the local player centre —
//!   the single-player `Player.FindClosest` fold).
//! - 634/635's `owner == Main.myPlayer` scan gate (`:55436`): `step` takes
//!   the pool's `local_owner` and gates the acquisition branch on
//!   `p.owner == local_owner`; a non-owner slot skips the scan and
//!   only runs the retry-window bump (`:55493-55500`).
//! - The clamp is the C#'s `flag8` tail EXACTLY (`:58718-58734`, slice A's
//!   convention): only the +16 bound — the −16 bound is `flag4`'s
//!   (kind 1006 only) and no slice-C kind sets it. The legacy generic
//!   flight's ±16 `clamp` (projectile.rs:5250) is NOT copied here; the
//!   per-type arms take the exact C# bound like slice A.
//! - Movement is the port's documented kill-on-tile stand-in
//!   (`HandleMovement`'s default arm `:19869-19873`), replicated verbatim
//!   from `ai_style1_flight`'s tail as slices A/B do — EXCEPT 645, whose
//!   blocked-move arm (`:18134-18139`) latches its placed cloud instead of
//!   dying (the `move_only` stand-in mirrors that one arm).

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, SpawnCtx};

use crate::npc::Npc;
use crate::projectile::{
    can_hit_line, chaseable, proj_frames, Projectile, BULLET_SNOWMAN, DARK_MAGE_FLAME, DD2_SPEAR,
    DD2_SPEAR_T3, NEBULA_BLAZE_1, NEBULA_BLAZE_2, POISON_DART, POISON_SEED_PLANTERA,
    SEED_PLANTERA,
};

/// The slice-C kind set — the mid-range rowed kinds this module owns,
/// disjoint from `projectile_ai001_a::SLICE_A_KINDS` and
/// `projectile_ai001_b::SLICE_B_KINDS` (the seam chains C after A and B).
pub(crate) const SLICE_C_KINDS: [u16; 9] = [
    BULLET_SNOWMAN,        // 110
    SEED_PLANTERA,         // 275
    POISON_SEED_PLANTERA,  // 276
    NEBULA_BLAZE_1,        // 634
    NEBULA_BLAZE_2,        // 635
    POISON_DART,           // 645
    DD2_SPEAR,             // 662
    DARK_MAGE_FLAME,       // 675
    DD2_SPEAR_T3,          // 685
];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    SLICE_C_KINDS.contains(&kind)
}

/// The per-kind gravity arm of the `:57716-58545` else-if chain.
enum Gravity {
    /// No arm fires: 110 rests its counter (`flag3 = false`, `:56925`);
    /// 675 is EXCLUDED from the chain's generic tail by the `:58485`
    /// `type != 675` guard even though its counter runs.
    None,
    /// `:58161-58175` — the seeds: alpha fade 30, then from `ai[0] >= 35`
    /// the pin at 35 and `velocity.Y += 0.025f`; under `Main.expertMode`
    /// the `:58176-58195` homing toward the closest player.
    Seed,
    /// `:58436-58443` (the 507/508/662/680/685 arm) — from `ai[0] > 60`:
    /// `velocity.X *= 0.98f; velocity.Y += 0.3f`. No counter pin.
    Spear,
}

/// The per-kind rotation tail of the `:58547-58717` chain.
enum Rot {
    /// `:58713-58716` — `rotation = Atan2(vy, vx) + 1.57f` (the literal
    /// 1.57, not π/2 — the C# spells the constant).
    Default,
    /// `:58619-58622` — `rotation = ToRotation() - π - π/4` (the DD2
    /// spears; the C# subtracts left-to-right).
    Spear,
    /// `:58593-58596` — `rotation += velocity.X * 0.03f` (the Dark Mage
    /// flame ACCUMULATES its spin).
    DarkMage,
}

/// `AI_001`'s slice-C body for one slot, in the C#'s own block order.
/// `npcs` is the pool's NPC slice (the blaze's acquisition/homing scans,
/// `:55440-55452`/`:55468-55490`, and the dart's placed-cloud scan,
/// `:57970-57982`); `num_updates` is the C# `this.numUpdates` value the
/// sub-step sees — the seam computes `sub_steps - 2 - sub` because the C#
/// decrements BEFORE the body (`Projectile.cs:16709-16712` then `AI()` at
/// `:16785`), so `numUpdates == 0` is the SECOND-TO-LAST sub-step (the
/// dart's scan gate, `:57966`). `local_owner` is `Main.myPlayer` (the
/// blaze's `owner == Main.myPlayer` acquisition gate, `:55436`); `owner` is
/// the local player centre (`Player.FindClosest`'s single-player fold, read
/// by the 275/276 expert homing, `:58179-58180`); `rng` is the
/// `Main.rand` stream; `dust`/`dust_ctx` are the live pool and the frame's
/// spawn ctx the `Dust.NewDust` calls allocate on (`Dust.cs:76-263`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    num_updates: i32,
    local_owner: u8,
    owner: Option<(f32, f32)>,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    match p.kind {
        BULLET_SNOWMAN => {
            // `:56193-56197` — `ai[1] = 1f` + `SoundID.Item11` (S1-E-21h d76).
            latch_ai1(p, 11, rng);
            // `:56562` + `:56575-56582` — the alpha switch: `alpha -= 15`
            // while positive, clamp 0.
            fade_alpha(p, 15);
            // `flag3 = false` (`:56925`): the counter rests, the generic
            // gravity never fires — a straight bullet, like the musket ball.
            finish(p, world, false, Gravity::None, Rot::Default, owner);
        }
        SEED_PLANTERA | POISON_SEED_PLANTERA => {
            // `:55961-55973` — the 2-frame flutter: `frameCounter++`, at
            // `> 1`: reset, `frame++`, wrap `> 1` to 0
            // (`Main.projFrames[275/276] = 2`, `Main.cs:8860-8861`).
            p.frame_counter += 1;
            if p.frame_counter > 1 {
                p.frame_counter = 0;
                p.frame += 1;
                if p.frame > 1 {
                    p.frame = 0;
                }
            }
            // `:56285-56294` — `ai[1] = 1f` + `SoundID.Item17` (S1-E-21h d76).
            latch_ai1(p, 17, rng);
            // 275/276 are NOT on the flag3 skip list — they count into the
            // 35/0.025 gravity arm (`:58161-58175`).
            finish(p, world, true, Gravity::Seed, Rot::Default, owner);
        }
        NEBULA_BLAZE_1 | NEBULA_BLAZE_2 => {
            blaze(p, world, npcs, local_owner, owner, rng, dust, dust_ctx)
        }
        POISON_DART => poison_dart(p, world, npcs, num_updates, owner, rng, dust, dust_ctx),
        DD2_SPEAR | DD2_SPEAR_T3 => {
            // No hook group: the only per-type blocks are the shared
            // 507/508/662/680/685 gravity arm (`:58436-58443`) and the
            // 662/685 rotation tail (`:58619-58622`). Not on the flag3
            // skip list — the counter runs.
            finish(p, world, true, Gravity::Spear, Rot::Spear, owner);
        }
        DARK_MAGE_FLAME => {
            // `:57424-57436` (below the counter in the C#, but the counter
            // and this hook commute — no shared state): the localAI[0]
            // one-shot (`PlayTrackedSound(DD2_DarkMageAttack)`, `:57429` —
            // W4-d80) and `alpha -= 20`, clamp 0.
            if p.local_ai[0] == 0.0 {
                p.local_ai[0] = 1.0;
                p.wants_tracked = Some(crate::projectile::ProjTrackedCue::OneShot("DD2_DarkMageAttack"));
            }
            fade_alpha(p, 20);
            // Not on the flag3 skip list — the counter runs, but the
            // `:58485` chain guard (`type != 675`) excludes the generic
            // gravity: the flame never falls.
            finish(p, world, true, Gravity::None, Rot::DarkMage, owner);
        }
        _ => unreachable!("the dispatch gates on SLICE_C_KINDS"),
    }
}

/// The `ai[1] == 0f → ai[1] = 1f` first-tick latch. S1-E-21h d76: the
/// arm's `SoundID.ItemN` cue queues with the latch at `base.position`
/// (110→Item11 `:56196`, 275/276→Item17 `:56288`/`:56293`); the latch
/// state gates the cue to one play in C#. A04-0080: the id-2 case-2 pitch
/// roll (`Main.rand.Next(-6, 7)`, `LegacySoundPlayer.cs:632`) draws inline
/// here on the `UpdateProjectiles` stream, BEFORE any later draw of the
/// tick, and rides `wants_sound_prepitch` so the drain replays it without a
/// second draw (the slice-A `latch_ai1` shape).
fn latch_ai1(p: &mut Projectile, style: i32, rng: &mut dyn DropRng) {
    if p.ai[1] == 0.0 {
        p.ai[1] = 1.0;
        p.wants_sound_prepitch = Some(rng.next_range(-6, 7));
        p.wants_sound = Some((2, style, p.pos.x, p.pos.y, 0.0, 1.0));
    }
}

/// The C# `alpha -= n` with the `< 0 → 0` clamp (the int alpha cannot
/// underflow the port's i32, so the unconditional subtract is faithful).
fn fade_alpha(p: &mut Projectile, n: i32) {
    p.alpha -= n;
    if p.alpha < 0 {
        p.alpha = 0;
    }
}

/// The port's `Kill()` stand-in for the AI_001 early-kill paths — the same
/// deactivation the movement tail's tile hit uses (projectile.rs:5258-5259).
fn kill(p: &mut Projectile) {
    p.active = false;
    p.time_left = 0;
}

/// The 634/635 Nebula Blaze block (`Projectile.cs:55409-55596`). The
/// per-kind constants (`:55411-55429`): the retry cap `num26 = 5`, the
/// acquisition reach 250/500, the steer speed 6, the frame cadence
/// `4*MaxUpdates` / `3*MaxUpdates` (both 12 with the rows' extraUpdates
/// 2/3 — the formula is kept, not the folded value). The dust-type
/// `SelectRandom` picks (`:55418`/`:55428`), `localAI[0] = -Next(48)`
/// (`:55433`), the alpha-0 orbit block (`:55524-55536`) and the five dust
/// gates with their bodies (`:55537-55595`) run in the C# order on the live
/// pool (`spawn_dust`); the light (`:55517`) is skipped.
#[allow(clippy::too_many_arguments)]
fn blaze(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    local_owner: u8,
    owner: Option<(f32, f32)>,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    let is_2 = p.kind == NEBULA_BLAZE_2;
    let retry_cap = 5.0f32; // num26, `:55411`
    let reach = if is_2 { 500.0 } else { 250.0 }; // num27, `:55412`/`:55424`
    let steer_speed = 6.0f32; // num28, `:55413`
    // num30, `:55417`/`:55426` — `MaxUpdates = extraUpdates + 1`
    // (`Projectile.cs:557-562`).
    let frame_every = (if is_2 { 3 } else { 4 } * (p.extra_updates + 1)) as i32;
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    // `:55418`/`:55428` — the dust-type `Utils.SelectRandom` picks
    // (`choices[random.Next(len)]`, `Utils.cs:2620-2623`): one `Next(5)` for
    // both kinds, plus a second `Next(3)` for the 635. The picked type (num33)
    // decides the `Dust.cs:221-223` extra `Next(-10, 6)` draw in the Next(4)
    // dust arm below (c17584).
    let mut dust_type: i32 = [242, 73, 72, 71, 255][rng.next_max(5) as usize]; // num33 (`:55418`)
    if is_2 {
        dust_type = [242, 59, 88][rng.next_max(3) as usize]; // num33 (`:55428`)
    }
    let num34: i32 = if is_2 { 88 } else { 255 }; // `:55419`/`:55425`
    let num31: f32 = if is_2 { 1.0 } else { 1.2 }; // `:55415`/`:55423`
    if p.ai[1] == 0.0 {
        // `:55430-55435` — the first-tick latch: `ai[1] = 1f`, the dust-orbit
        // phase seed `localAI[0] = -Main.rand.Next(48)` (`:55433`) and the
        // Item34 cue at base.position (S1-E-21h d76, `:55434`). A04-0080:
        // the id-2 case-2 pitch roll (`LegacySoundPlayer.cs:632`) draws
        // inline at the play, BEFORE the dust gates (`:55537-55595`).
        p.ai[1] = 1.0;
        p.local_ai[0] = -(rng.next_max(48) as f32);
        p.wants_sound_prepitch = Some(rng.next_range(-6, 7));
        p.wants_sound = Some((2, 34, p.pos.x, p.pos.y, 0.0, 1.0));
    } else if p.ai[1] == 1.0 && p.owner == local_owner {
        // `:55436-55464` — the acquisition scan, gated on
        // `owner == Main.myPlayer` (the port's `local_owner`, c17585): a
        // non-owner slot skips the scan and only runs the retry-window bump
        // below. C# QUIRK kept (`:55446`): the `num35 == -1` term means the
        // FIRST chaseable NPC inside the reach with a clear line wins — later,
        // nearer NPCs never replace it (unlike the dart's true nearest scan).
        let mut found: Option<usize> = None;
        let mut best = reach;
        for (idx, n) in npcs.iter().enumerate() {
            if !chaseable(n) {
                continue;
            }
            let (nw, nh) = n.size();
            let (nx, ny) = (n.x + nw * 0.5, n.y + nh * 0.5);
            let d = (cx - nx).hypot(cy - ny);
            if d < best
                && found.is_none()
                && can_hit_line(world, cx, cy, 1.0, 1.0, nx, ny, 1.0, 1.0)
            {
                best = d;
                found = Some(idx);
            }
        }
        // `:55453-55457` — inside 20 px of the picked target the blaze
        // detonates: `Kill(); return;` leaves AI() (no rotation/clamp ride),
        // but Update still runs HandleMovement/UpdatePosition (`:17025`/
        // `:19878`; `if (!active) return;` is at `:17037`) — the movement tail
        // rides the death tick (A04-0079).
        if best < 20.0 {
            kill(p);
            move_only(p, world);
            return;
        }
        // `:55458-55463` — the lock: `ai[1] = num26 + 1`, `ai[0] = the
        // target's stable uid` (`App::npcs` compacts, so the slice index is
        // not stable; c17587), `netUpdate = true` (`:55462`, c17586).
        if let Some(idx) = found {
            p.ai[1] = retry_cap + 1.0;
            p.ai[0] = npcs[idx].uid as f32;
            p.net_update = true;
        }
    } else if p.ai[1] > retry_cap {
        // `:55465-55491` — the held-target steer. `ai[0]` carries the
        // target's stable `Npc.uid` (c17587): an absent uid reads as the gone
        // target -> retry reset.
        p.ai[1] += 1.0;
        let target_uid = p.ai[0] as u32;
        let target = npcs
            .iter()
            .find(|n| n.uid == target_uid && chaseable(n))
            .map(|n| {
                let (nw, nh) = n.size();
                (n.x + nw * 0.5, n.y + nh * 0.5)
            });
        match target {
            None => {
                // `:55469-55474` — the target died / stopped being
                // chaseable: back to the retry window + netUpdate (`:55473`).
                p.ai[1] = 1.0;
                p.ai[0] = 0.0;
                p.net_update = true;
            }
            Some((nx, ny)) => {
                let mut toward = Vec2::new(nx - cx, ny - cy);
                let len = toward.length();
                // `:55479-55483` — the detonation radius again; the movement
                // tail still runs on the death tick (A04-0079, `:17025`/`:19878`).
                if len < 20.0 {
                    kill(p);
                    move_only(p, world);
                    return;
                }
                // `:55484-55490` — normalize, scale to 6, blend at the
                // weight 30: `velocity = (velocity * 29 + toward) / 30`.
                if len > 0.0 {
                    toward = toward / len * steer_speed;
                }
                p.vel = (p.vel * 29.0 + toward) / 30.0;
            }
        }
    }
    // `:55493-55500` — the retry window: `1 <= ai[1] < 5` counts up; at 5
    // it wraps to 1 (a fresh scan next tick).
    if p.ai[1] >= 1.0 && p.ai[1] < retry_cap {
        p.ai[1] += 1.0;
        if p.ai[1] == retry_cap {
            p.ai[1] = 1.0;
        }
    }
    // `:55501-55505` — `alpha -= 40`, clamp 0.
    fade_alpha(p, 40);
    // `:55506` — `spriteDirection = base.direction`: the persisted field,
    // refreshed only after HandleMovement (`:17025-17035`, the pool's central
    // post-AI `AutomaticallyChangesDirection` write), so during AI it still
    // holds the previous sub-step's sign (c17588-c17592).
    p.sprite_direction = if p.direction < 0 { -1 } else { 1 };
    // `:55507-55516` — the frame machine at num30, wrapping at 4
    // (`proj_frames` 634/635 = 4, data.rs).
    p.frame_counter += 1;
    if p.frame_counter >= frame_every {
        p.frame += 1;
        p.frame_counter = 0;
        if p.frame >= 4 {
            p.frame = 0;
        }
    }
    // `:55518` — `rotation = velocity.ToRotation()`; the default tail
    // (`:58715`) overwrites it in the SAME C# tick — kept for order
    // fidelity (the 962 one-shot precedent, slice B).
    p.rot = (p.vel.y as f64).atan2(p.vel.x as f64) as f32;
    // `:55519-55523` — the dust-orbit phase counter.
    p.local_ai[0] += 1.0;
    let center = Vec2::new(cx, cy);
    let half_w = p.w * 0.5;
    if p.local_ai[0] == 48.0 {
        p.local_ai[0] = 0.0;
    } else if p.alpha == 0 {
        // `:55524-55536` — the alpha-0 orbit block: two
        // `Dust.NewDust(Center, 0, 0, num34, 0, 0, 160)` bodies on the live
        // pool plus the `:55531-55534` post-writes. The `localAI[0] == 48`
        // wrap tick above takes the other arm instead.
        let rot_vec = Vec2::new(p.rot.cos(), p.rot.sin());
        let vector9 = if is_2 {
            Vec2::new(10.0, 20.0)
        } else {
            Vec2::new(8.0, 10.0)
        };
        for num41 in 0..2 {
            let angle = (p.local_ai[0] * (std::f32::consts::PI / 24.0)
                + num41 as f32 * std::f32::consts::PI) as f64;
            let vector11 = -crate::bow_launch::rotated_by(Vec2::new(0.0, 1.0), angle) * vector9
                - rot_vec * 10.0;
            let idx = spawn_dust(dust, dust_ctx, world, rng, center, 0, 0, num34, 160, 1.0);
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.scale = num31;
                d.no_gravity = true;
                d.position = center + vector11 + p.vel * 2.0;
                d.velocity = (center + p.vel * 2.0 * 8.0 - d.position).normalize_or_zero() * 2.0
                    + p.vel * 2.0;
            }
        }
    }
    // `:55537-55546` — `Main.rand.Next(12) == 0`: the `vector12` spin (TWO
    // `NextDouble` draws, `Utils.cs:1777-1780`) and the dust-31
    // `Dust.NewDust(position, width, height, 31, 0, 0, 100)` + post-writes.
    if rng.next_max(12) == 0 {
        let vector12 = crate::bow_launch::rotated_by(
            rotated_by_random(-Vec2::new(1.0, 0.0), 0.19634954631328583, rng),
            p.rot as f64,
        );
        let idx = spawn_dust(
            dust, dust_ctx, world, rng, p.pos, p.w as i32, p.h as i32, 31, 100, 1.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.velocity *= 0.1;
            d.position = center + vector12 * half_w + p.vel * 2.0;
            d.fade_in = 0.9;
        }
    }
    // `:55548-55560` — `Next(64) == 0`: dust 31 (`:55553`, scale 0.8) and
    // the `Next(2)` fadeIn roll (`:55556`).
    if rng.next_max(64) == 0 {
        let vector13 = crate::bow_launch::rotated_by(
            rotated_by_random(-Vec2::new(1.0, 0.0), 0.39269909262657166, rng),
            p.rot as f64,
        );
        let idx = spawn_dust(
            dust, dust_ctx, world, rng, p.pos, p.w as i32, p.h as i32, 31, 155, 0.8,
        );
        let fade = rng.next_max(2) == 0; // `:55556`
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.velocity *= 0.3;
            d.position = center + vector13 * half_w;
            if fade {
                d.fade_in = 1.4;
            }
        }
    }
    // `:55562-55575` — `Next(4) == 0`: the body loops TWICE (`:55564`,
    // `num47`), each iteration a `vector14` spin + `Dust.NewDust(position,
    // width, height, num33, 0, 0, 0, default, 1.2)` + the `Next(2)` fadeIn
    // roll. The dust type is the tick's `SelectRandom` pick, so the
    // type-242 / 59..65 tweak inside `DustPool::new_dust` (`Dust.cs:221-226`)
    // spends the 7th `Next(-10, 6)` draw per body.
    if rng.next_max(4) == 0 {
        for _ in 0..2 {
            let vector14 = crate::bow_launch::rotated_by(
                rotated_by_random(-Vec2::new(1.0, 0.0), 0.7853981852531433, rng),
                p.rot as f64,
            );
            let idx = spawn_dust(
                dust, dust_ctx, world, rng, p.pos, p.w as i32, p.h as i32, dust_type, 0, 1.2,
            );
            let fade = rng.next_max(2) == 0; // `:55571`
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.velocity *= 0.3;
                d.no_gravity = true;
                d.position = center + vector14 * half_w;
                if fade {
                    d.fade_in = 1.4;
                }
            }
        }
    }
    // `:55577-55585` — the `Next(12)` draw runs for BOTH kinds; the body is
    // 634-only (`&& type == 634` tests after the draw): dust `num34` (255).
    if rng.next_max(12) == 0 && !is_2 {
        let vector15 = crate::bow_launch::rotated_by(
            rotated_by_random(-Vec2::new(1.0, 0.0), 0.19634954631328583, rng),
            p.rot as f64,
        );
        let idx = spawn_dust(
            dust, dust_ctx, world, rng, p.pos, p.w as i32, p.h as i32, num34, 100, 1.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.velocity *= 0.3;
            d.position = center + vector15 * half_w;
            d.fade_in = 0.9;
            d.no_gravity = true;
        }
    }
    // `:55586-55595` — the 635 mirror (`Next(3)`, `&& type == 635`): dust
    // `num34` (88), fadeIn 1.2, scale 1.5.
    if rng.next_max(3) == 0 && is_2 {
        let vector16 = crate::bow_launch::rotated_by(
            rotated_by_random(-Vec2::new(1.0, 0.0), 0.19634954631328583, rng),
            p.rot as f64,
        );
        let idx = spawn_dust(
            dust, dust_ctx, world, rng, p.pos, p.w as i32, p.h as i32, num34, 100, 1.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.velocity *= 0.3;
            d.position = center + vector16 * half_w;
            d.fade_in = 1.2;
            d.scale = 1.5;
            d.no_gravity = true;
        }
    }
    // `flag3 = false` (`:56979-56980`) and the `:58485` chain guard
    // (`type != 634 && type != 635`) — no counter, no gravity.
    finish(p, world, false, Gravity::None, Rot::Default, owner);
}

/// `Dust.NewDust(position, width, height, dust_type, 0, 0, alpha, default,
/// scale)` (`Dust.cs:76-263`) on the live pool through the pass's
/// `UpdateProjectiles` stream (the slice-E `projectile_ai001_e` precedent):
/// `DustPool::new_dust` runs the guards, the `Dust.cs:102-108` off-screen
/// cull (the padded screen rect from `dust_ctx`), the pressure bands
/// (`:110-159`), the six default draws and the per-type tweaks
/// (`:219-259`, incl. the type-242 / 59..65 `Next(-10, 6)`).
#[allow(clippy::too_many_arguments)]
fn spawn_dust(
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
    rng: &mut dyn DropRng,
    pos: Vec2,
    w: i32,
    h: i32,
    dust_type: i32,
    alpha: i32,
    scale: f32,
) -> usize {
    dust.new_dust(
        &mut crate::projectile_trail_dust::DustDraw(rng),
        dust_ctx,
        world,
        pos,
        w,
        h,
        dust_type,
        0.0,
        0.0,
        alpha,
        Color::default(),
        scale,
    )
}

/// `Vector2.RotatedByRandom` (`Utils.cs:1777-1780`):
/// `RotatedBy(Main.rand.NextDouble() * r - Main.rand.NextDouble() * r)` —
/// TWO `NextDouble` draws (left operand first) and the float-cos/sin spin.
fn rotated_by_random(v: Vec2, max_radians: f64, rng: &mut dyn DropRng) -> Vec2 {
    let angle = rng.next_double() * max_radians - rng.next_double() * max_radians;
    crate::bow_launch::rotated_by(v, angle)
}

/// The 645 PoisonDart block (`Projectile.cs:57920-57991`) — the
/// thrown-dart / placed-cloud state machine. `ai[1]` carries the launch
/// height threshold while flying and `-1` once the cloud is placed.
#[allow(clippy::too_many_arguments)]
fn poison_dart(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    num_updates: i32,
    owner: Option<(f32, f32)>,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `:57922-57925` — below the launch height the dart regains tile
    // collision.
    if p.ai[1] != -1.0 && p.pos.y > p.ai[1] {
        p.tile_collide = true;
    }
    // `flag3` (`:57001-57004`): 645 is NOT on the skip list — the counter
    // increment runs BEFORE this block in the C# (so it rides even when
    // the NaN kill below fires); the cloud adds its own second increment.
    p.ai[0] += 1.0;
    // `:57926-57930` — `position.HasNaNs()` (XNA: `IsNaN(X) || IsNaN(Y)`
    // only — infinity is NOT a NaN, so an overflowed dart survives, B484-3).
    if p.pos.x.is_nan() || p.pos.y.is_nan() {
        kill(p);
        return;
    }
    // `:57931-57939` — the flag6 solid-tile read feeds only the dust's
    // noLight; the dust 229 body spawns on the live pool EVERY tick — the
    // `Dust.NewDust(position, width, height, 229)` sits before the
    // `ai[1] == -1` branch (`:57932`), so it also rides the cloud/scan/death
    // ticks, with the `:57933-57938` post-writes (`position = Center`,
    // zero velocity, noGravity, `noLight` on a solid tile).
    let flag6 = crate::projectile::solid_tile(
        world,
        (p.pos.x as i32) / 16,
        (p.pos.y as i32) / 16,
    );
    let idx = spawn_dust(
        dust, dust_ctx, world, rng, p.pos, p.w as i32, p.h as i32, 229, 0, 1.0,
    );
    if let Some(d) = dust.slots_mut().get_mut(idx) {
        d.position = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        d.velocity = Vec2::ZERO;
        d.no_gravity = true;
        if flag6 {
            d.no_light = true;
        }
    }
    if p.ai[1] == -1.0 {
        // `:57940-57963` — the placed cloud.
        p.ai[0] += 1.0; // `:57942` — the SECOND increment (flag3 above).
        p.vel = Vec2::ZERO;
        p.tile_collide = false;
        p.penetrate = -1;
        // `:57946-57948` — `position = Center; width = height = 140;
        // Center = position` — the box grows to 140×140 about the old
        // center.
        let cx = p.pos.x + p.w * 0.5;
        let cy = p.pos.y + p.h * 0.5;
        p.w = 140.0;
        p.h = 140.0;
        p.pos = Vec2::new(cx - 70.0, cy - 70.0);
        // `:57949-57953` — `alpha -= 10`, clamp 0.
        fade_alpha(p, 10);
        // `:57954-57958` — `++frameCounter >= MaxUpdates * 3` → reset,
        // `frame++` (NO wrap in the C# here — kept).
        p.frame_counter += 1;
        let cadence = ((p.extra_updates + 1) * 3) as i32;
        if p.frame_counter >= cadence {
            p.frame_counter = 0;
            p.frame += 1;
        }
        // `:57959-57962` — the cloud's life:
        // `ai[0] >= projFrames[645] * MaxUpdates * 3` (7 × 18 = 126 with
        // the row's extraUpdates 5; `Main.cs:8785`, data.rs `645 => 7`).
        if p.ai[0] >= (proj_frames(p.kind) * (p.extra_updates + 1) * 3) as f32 {
            kill(p);
            return;
        }
        // `:57963` — `return`: the rotation tail and clamp are skipped,
        // but `HandleMovement` still runs (vel = 0, tileCollide = false →
        // a no-op integration). The port's movement stand-in rides.
        move_only(p, world);
        return;
    }
    // `:57965` — the flying dart is fully opaque.
    p.alpha = 255;
    // `:57966-57990` — on `numUpdates == 0` (the SECOND-TO-LAST sub-step,
    // module doc) scan for a chaseable NPC within 60 px with a clear
    // line; this scan IS a true nearest (`:57976` updates the running
    // minimum without the blaze's first-wins quirk).
    if num_updates == 0 {
        let cx = p.pos.x + p.w * 0.5;
        let cy = p.pos.y + p.h * 0.5;
        let mut best = 60.0f32;
        let mut found = false;
        for n in npcs {
            if !chaseable(n) {
                continue;
            }
            let (nw, nh) = n.size();
            let (nx, ny) = (n.x + nw * 0.5, n.y + nh * 0.5);
            let d = (cx - nx).hypot(cy - ny);
            if d < best && can_hit_line(world, cx, cy, 0.0, 0.0, nx, ny, 0.0, 0.0) {
                best = d;
                found = true;
            }
        }
        if found {
            // `:57983-57988` — place the cloud: `ai[0] = 0`, `ai[1] = -1`,
            // `netUpdate = true` (`:57987`, c17586); movement still rides.
            p.ai[0] = 0.0;
            p.ai[1] = -1.0;
            p.net_update = true;
            move_only(p, world);
            return;
        }
    }
    // The 645 arm consumed the gravity chain (`:57920`) — the generic
    // `:58533` tail never fires; the default rotation (`:58715`) does.
    finish(p, world, false, Gravity::None, Rot::Default, owner);
}

/// The shared tail: the `flag3` counter (`:57001-57004`), the per-kind
/// gravity arm, the rotation tail (`:58547-58717`), the clamp
/// (`:58718-58734` — the exact C# +16 bound, module doc), then the
/// movement stand-in.
fn finish(
    p: &mut Projectile,
    world: &World,
    count_flight: bool,
    gravity: Gravity,
    rot: Rot,
    owner: Option<(f32, f32)>,
) {
    // `Projectile.cs:57001-57004` — `if (flag3) ai[0]++`.
    if count_flight {
        p.ai[0] += 1.0;
    }
    match gravity {
        Gravity::None => {}
        // `Projectile.cs:58163-58195` — the fade rides INSIDE the arm,
        // before the counter test (the C#'s order), then the expert homing.
        Gravity::Seed => {
            fade_alpha(p, 30);
            if p.ai[0] >= 35.0 {
                p.ai[0] = 35.0;
                p.vel.y += 0.025;
            }
            // `Projectile.cs:58176-58195` — `if (Main.expertMode)`: home
            // toward `Player.FindClosest(Center, 1, 1)` at speed 18, blend
            // `(velocity * 69 + dir) / 70`, a minimum speed 14, clear
            // `tileCollide` and cap `timeLeft` at 180.
            if crate::npc::npc_expert_mode(world) {
                if let Some((px, py)) = owner {
                    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
                    let toward =
                        (Vec2::new(px, py) - center).normalize_or_zero() * 18.0;
                    p.vel = (p.vel * 69.0 + toward) / 70.0;
                    if p.vel.length() < 14.0 {
                        p.vel = p.vel.normalize_or_zero() * 14.0;
                    }
                    p.tile_collide = false;
                    if p.time_left > 180 {
                        p.time_left = 180;
                    }
                }
            }
        }
        // `Projectile.cs:58438-58442`.
        Gravity::Spear => {
            if p.ai[0] > 60.0 {
                p.vel.x *= 0.98;
                p.vel.y += 0.3;
            }
        }
    }
    // The rotation tail chain, in the C#'s order BEFORE the clamp.
    let angle = (p.vel.y as f64).atan2(p.vel.x as f64) as f32;
    match rot {
        // `Projectile.cs:58715`.
        Rot::Default => p.rot = angle + 1.57,
        // `Projectile.cs:58621` — `ToRotation() - π - π/4`, left-to-right.
        Rot::Spear => p.rot = angle - std::f32::consts::PI - std::f32::consts::FRAC_PI_4,
        // `Projectile.cs:58595`.
        Rot::DarkMage => p.rot += p.vel.x * 0.03,
    }
    // `Projectile.cs:58718-58734` — `flag8` is true for every slice-C
    // kind (only 577 opts out); `flag4` is false, so just the +16 bound
    // (slice A's exact-tail convention).
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    move_only(p, world);
}

/// The movement stand-in alone — a verbatim replication of
/// `ai_style1_flight`'s integration (projectile.rs:5252-5266, the
/// `HandleMovement` default arm `Projectile.cs:19869-19873`). The 645
/// early-return paths use it directly: the C# `return`s skip the rotation
/// tail and clamp but NOT the movement. The one non-verbatim addition is
/// 645's blocked-move latch (`:18134-18139`) — the C# type-645 arm in the
/// blocked chain enters the placed-cloud state instead of the default Kill.
fn move_only(p: &mut Projectile, world: &World) {
    if p.tile_collide {
        // A04-0081 / Projectile.cs:19987-19990, :20017-20021 — the dry
        // TileCollision probes the GetCollisionParams box (634/635: 8x8;
        // 662/685: (w-12)x(h-12)), not the full w x h rect.
        let (cw, ch, ox, oy) = p.collision_params();
        let bx = p.pos.x + ox;
        let by = p.pos.y + oy;
        let nx = bx + p.vel.x;
        let ny = by + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, by, cw, ch);
        let hit_y = crate::player::collides_rect(world, bx, ny, cw, ch);
        if hit_x || hit_y {
            if p.kind == POISON_DART {
                // A5-C0398..C0401 — `HandleMovement`'s blocked-move chain: a
                // 645 tile hit ENTERS the placed-cloud state instead of dying
                // (`:18134-18139`: `ai[0] = 0f; ai[1] = -1f; netUpdate = true;`
                // — no `ai[1]` guard). `HandleMovement` overwrote `velocity`
                // with the collision-resolved vector (`:17865` `TileCollision`
                // + `:17904-17906` `SlopeCollision`), and the trailing
                // `UpdatePosition(wetVelocity)` (`:19878`) STILL integrates:
                // `position += wetVelocity` while wet (`:20462`), else
                // `position += velocity` (`:20466`). The next tick's cloud
                // branch (`:57940-57963`) then zeroes velocity and clears
                // `tileCollide`.
                p.ai[0] = 0.0;
                p.ai[1] = -1.0;
                p.net_update = true;
                let disp = if p.wet {
                    // `:17626-17713` wet arm (full-velocity `TileCollision`,
                    // the drag with blocked-axis restore, the slope post-pass)
                    // + the `:20462` integrate of the rewritten wetVelocity.
                    crate::projectile_wet::wet_velocity_mut(p, world)
                } else {
                    // `:17865` + `:17904-17906` — dry collision clip stored
                    // in `velocity`, then integrated by `:20466`.
                    let tc = crate::collision::tile_collision(
                        world,
                        [bx, by],
                        [p.vel.x, p.vel.y],
                        cw,
                        ch,
                        true,
                        true,
                    );
                    let sc = crate::collision::slope_collision(
                        world,
                        [bx, by],
                        tc.vel,
                        cw,
                        ch,
                        true,
                    );
                    let clipped = Vec2::new(sc.vel[0], sc.vel[1]);
                    p.vel = clipped;
                    clipped
                };
                p.pos += disp;
            } else {
                // A04-0079 / `:19869-19873` + `:19878` → `:20460-20467` — the
                // blocked move takes the chain default `position += velocity;
                // Kill();` with the collision-clipped velocity (`:17865`
                // `TileCollision` + `:17904-17906` `SlopeCollision`) and the
                // trailing `UpdatePosition` adds that clipped velocity again
                // (`if (!active) return;` at `:17037` is only after
                // HandleMovement). Mirror slice A/B.
                let tc = crate::collision::tile_collision(
                    world,
                    [bx, by],
                    [p.vel.x, p.vel.y],
                    cw,
                    ch,
                    true,
                    true,
                );
                let sc = crate::collision::slope_collision(
                    world,
                    [bx, by],
                    tc.vel,
                    cw,
                    ch,
                    true,
                );
                let clipped = Vec2::new(sc.vel[0], sc.vel[1]);
                p.pos += clipped;
                kill(p);
                p.pos += clipped;
            }
        } else {
            // S1-P-i57 — the `ai_style1_flight` swap rides here too (the
            // replica stays byte-identical): `:20460-20467`'s `wet ? wetVelocity :
            // velocity` via `wet_velocity` (the `:17626-17669` drag wet).
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
        }
    } else {
        p.pos += p.vel;
    }
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value below is hand-derived from the cited C# lines;
// the RNG-order argument is by construction (every `Main.rand` step is
// consumed in the C# order on the live dust pool / scratch pool).
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use crate::projectile::{
        proj_data, FlailInputs, ProjectilePool, YoyoInputs, MUSKET_BALL, SAUCER_LASER,
        WOODEN_ARROW,
    };
    use tr_core::{World, TILE_PX};

    /// A tile-free world: the flight witnesses run in open air.
    fn world() -> World {
        World::new("t".into(), 512, 64)
    }

    /// A slot carrying its `SetDefaults` row slice, spawned at (160, 160)
    /// with the given velocity. Field-by-field on `Default` — the struct
    /// has private bookkeeping fields (E0451 outside projectile.rs).
    fn proj(kind: u16, vx: f32, vy: f32) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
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

    fn npc_at(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Slime, x, y, 1, 0.0);
        n.max_hp = 40;
        n.hp = 40;
        n
    }

    fn step_pool(pool: &mut ProjectilePool, w: &mut World) {
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        let mut npcs = Vec::new();
        pool.update(
            w,
            &mut npcs,
            None,
            None,
            None,
            YoyoInputs::default(),
            FlailInputs::default(),
            &mut rng,
            0,
            false,
        );
    }

    /// The direct `step` witness driver. The slice-C draws are dust-only, so
    /// a throwaway `Main.rand` stream per call is enough for every witness
    /// except 634's seeded `localAI[0]`, which those tests bound instead of
    /// pinning (the seed comes off the live stream).
    fn step_once(p: &mut Projectile, w: &World, npcs: &[Npc], num_updates: i32) {
        step_owned(p, w, npcs, num_updates, 0);
    }

    /// The direct `step` driver with an explicit `local_owner` (owner 0 in
    /// every other witness): a scratch pool + the permissive on-screen ctx
    /// (the `ProjectilePool::update` scratch shape) and no player centre.
    fn step_owned(
        p: &mut Projectile,
        w: &World,
        npcs: &[Npc],
        num_updates: i32,
        local_owner: u8,
    ) {
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        let mut dust = DustPool::new();
        let ctx = SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        step(
            p, w, npcs, num_updates, local_owner, None, &mut rng, &mut dust, &ctx,
        );
    }

    /// The gate is disjoint from A's and B's kind lists, the riders, the
    /// Book of Skulls and the escape-clause kinds — `covers` is the
    /// seam's whole contract.
    #[test]
    fn s1_d_5c_the_gate_is_disjoint_from_a_and_b() {
        for k in crate::projectile_ai001_a::SLICE_A_KINDS {
            assert!(!covers(k), "slice A owns {k}");
        }
        for k in crate::projectile_ai001_b::SLICE_B_KINDS {
            assert!(!covers(k), "slice B owns {k}");
        }
        assert!(!covers(WOODEN_ARROW)); // the generic arrow
        assert!(!covers(2)); // the flame arrow
        assert!(!covers(178)); // the cannon bomb — generic is its arm
        assert!(!covers(20)); // the riders stay on ai_style1_rider
        assert!(!covers(88));
        assert!(!covers(355));
        assert!(!covers(660));
        assert!(!covers(837)); // the book of skulls keeps its own arm
        assert!(!covers(185)); // the aiStyle-14 data deviation
        assert!(!covers(687)); // the aiStyle-136 data deviation
        for k in SLICE_C_KINDS {
            assert!(covers(k));
        }
    }

    /// 110 (`:56193-56197` latch, `:56562`+`:56575-56582` fade 15,
    /// `:56925` flag3 = false): 30 ticks at (2, 0) → vel stays (2, 0),
    /// ai[0] = 0, ai[1] = 1, alpha 255 − 15×17 → 0 (17 ticks to clear),
    /// rot = atan2(0, 2) + 1.57 = 1.57 every tick (`:58715`).
    #[test]
    fn s1_d_5c_the_snowman_bullet_flies_straight_and_fades() {
        let w = world();
        let mut p = proj(BULLET_SNOWMAN, 2.0, 0.0);
        for _ in 0..30 {
            step_once(&mut p, &w, &[], -1);
        }
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56925`)");
        assert_eq!(p.ai[1], 1.0, "the latch (`:56195`)");
        assert_eq!(p.alpha, 0, "255 - 15/tick clamps at 0 (`:56577`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        assert!((p.rot - 1.57).abs() < 1e-6);
        assert!((p.pos.x - (160.0 + 60.0)).abs() < 1e-4, "2 px/tick × 30");
    }

    /// 275/276 (`:55961-55973` flutter, `:56285-56294` latch,
    /// `:58161-58175` gravity): 40 ticks → ai[0] pinned at 35, gravity
    /// fired on ticks 35..40 = 6 times → vel.y ≈ 6 × 0.025 = 0.15; the
    /// alpha fades 30/tick to 0; the frame alternates every 2 ticks
    /// (40 ticks → 20 advances → frame 0). The expert homing
    /// (`:58176-58195`) is Classic-only-off here (`npc_expert_mode` false
    /// for `game_mode == 0`).
    #[test]
    fn s1_d_5c_the_plantera_seeds_pin_at_thirtyfive_and_fall_at_0025() {
        let w = world();
        for kind in [SEED_PLANTERA, POISON_SEED_PLANTERA] {
            let mut p = proj(kind, 2.0, 0.0);
            for _ in 0..40 {
                step_once(&mut p, &w, &[], -1);
            }
            assert_eq!(p.ai[1], 1.0, "the latch (`:56287`/`:56292`)");
            assert_eq!(p.ai[0], 35.0, "the pin (`:58173`)");
            assert!(
                (p.vel.y - 6.0 * 0.025).abs() < 1e-5,
                "6 gravity ticks × 0.025, got {}",
                p.vel.y
            );
            assert_eq!(p.alpha, 0, "the fade 30 (`:58165`)");
            assert_eq!(p.frame, 0, "20 advances mod 2 (`:55967`)");
        }
    }

    /// 662/685 (`:58436-58443` + `:58619-58622`): 65 ticks at (10, 0) →
    /// ai[0] = 65 (no pin), the drag/gravity fired on ticks 61..65 = 5
    /// times: vx = 10 × 0.98^5, vy = 5 × 0.3 = 1.5; the rotation is
    /// atan2(vy, vx) − π − π/4.
    #[test]
    fn s1_d_5c_the_dd2_spears_drag_and_drop_after_sixty() {
        let w = world();
        for kind in [DD2_SPEAR, DD2_SPEAR_T3] {
            let mut p = proj(kind, 10.0, 0.0);
            for _ in 0..65 {
                step_once(&mut p, &w, &[], -1);
            }
            assert_eq!(p.ai[0], 65.0, "the counter runs, no pin");
            let want_vx = 10.0 * 0.98f32.powi(5);
            assert!((p.vel.x - want_vx).abs() < 1e-4, "vx {}", p.vel.x);
            assert!((p.vel.y - 1.5).abs() < 1e-5, "vy {}", p.vel.y);
            let want_rot =
                p.vel.y.atan2(p.vel.x) - std::f32::consts::PI - std::f32::consts::FRAC_PI_4;
            assert!((p.rot - want_rot).abs() < 1e-6);
        }
    }

    /// 675 (`:57424-57436` + `:58485` exclusion + `:58593-58596`):
    /// 10 ticks at (2, 0) → localAI[0] = 1 (the one-shot), alpha
    /// 255 − 20×10 = 55, ai[0] = 10 (the counter runs) but vel.y = 0
    /// (the chain guard excludes the gravity), rot = 10 × 2 × 0.03 = 0.6
    /// (the accumulated spin).
    #[test]
    fn s1_d_5c_the_dark_mage_flame_spins_without_falling() {
        let w = world();
        let mut p = proj(DARK_MAGE_FLAME, 2.0, 0.0);
        for _ in 0..10 {
            step_once(&mut p, &w, &[], -1);
        }
        assert_eq!(p.local_ai[0], 1.0, "the one-shot (`:57428`)");
        assert_eq!(p.alpha, 55, "255 - 20 × 10 (`:57431`)");
        assert_eq!(p.ai[0], 10.0, "675 is off the flag3 skip list");
        assert_eq!(p.vel.y, 0.0, "the `:58485` guard excludes the gravity");
        assert!((p.rot - 0.6).abs() < 1e-5, "the accumulated spin");
    }

    /// 634 with no NPCs (`:55430-55500`): tick 1 latches ai[1] = 1 then
    /// the retry window bumps it to 2; the window cycles 2,3,4,1 every
    /// 4 ticks. 12 ticks → ai[1] = 1 (12 mod 4 = 0 → the wrap tick),
    /// localAI[0] = 12 − Next(48) (the `:55433` seed, then +1/tick; the
    /// exact seed comes off the live stream, so the bound is [−35, 12]),
    /// alpha 255 − 40×12 → 0, frame 1 (frameCounter hits 12 = 4 ×
    /// MaxUpdates 3, the row's extraUpdates 2).
    #[test]
    fn s1_d_5c_the_blaze_retry_window_cycles_without_targets() {
        let w = world();
        let mut p = proj(NEBULA_BLAZE_1, 4.0, 0.0);
        for _ in 0..12 {
            step_once(&mut p, &w, &[], -1);
        }
        assert_eq!(p.ai[1], 1.0, "the 4-tick retry cycle (`:55493-55500`)");
        assert_eq!(p.ai[0], 0.0, "no target acquired");
        assert!(
            p.local_ai[0] > -36.0 && p.local_ai[0] <= 12.0,
            "the `:55433` seed (−Next(48)) + 12 increments, got {}",
            p.local_ai[0]
        );
        assert_eq!(p.alpha, 0, "the fade 40 (`:55501`)");
        assert_eq!(p.frame, 1, "12 ticks / (4 × MaxUpdates 3)");
        assert_eq!(p.vel.y, 0.0, "flag3 rests + the `:58485` guard");
    }

    /// 635's acquisition (`:55436-55463`): a chaseable NPC 100 px away
    /// with a clear line, ai[1] preset to 1 (the scan tick) → the lock
    /// ai[1] = 6, ai[0] = the index. The next tick steers:
    /// vel = (vel × 29 + toward × 6) / 30 (`:55490`).
    #[test]
    fn s1_d_5c_the_blaze_locks_and_steers_at_the_weight_thirty() {
        let w = world();
        let mut p = proj(NEBULA_BLAZE_2, 4.0, 0.0);
        p.ai[1] = 1.0;
        // A 32×32 target box centered exactly on (280, 180) — 100 px
        // from the blaze center (180, 180), inside the 500 reach,
        // outside the 20 detonation radius.
        let mut n = npc_at(264.0, 164.0);
        n.size_override = Some((32.0, 32.0));
        let (nw, nh) = n.size();
        let nc = Vec2::new(n.x + nw * 0.5, n.y + nh * 0.5);
        let npcs = [n];
        step_once(&mut p, &w, &npcs, -1);
        assert_eq!(p.ai[1], 6.0, "the lock = num26 + 1 (`:55460`)");
        assert_eq!(p.ai[0], 0.0, "the target index (`:55461`)");
        let v0 = p.vel;
        // The first step's movement rode — the steer reads the NEW center.
        let c1 = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        step_once(&mut p, &w, &npcs, -1);
        assert_eq!(p.ai[1], 7.0, "the held counter (`:55467`)");
        let mut toward = nc - c1;
        toward = toward / toward.length() * 6.0;
        let want = (v0 * 29.0 + toward) / 30.0;
        assert!((p.vel.x - want.x).abs() < 1e-4, "vx {}", p.vel.x);
        assert!((p.vel.y - want.y).abs() < 1e-4, "vy {}", p.vel.y);
    }

    /// 634's detonation (`:55453-55457`): a chaseable NPC inside 20 px
    /// on the scan tick → Kill, no state writes ride.
    #[test]
    fn s1_d_5c_the_blaze_detonates_inside_twenty() {
        let w = world();
        let mut p = proj(NEBULA_BLAZE_1, 4.0, 0.0);
        p.ai[1] = 1.0;
        // A 32×32 box centered on (190, 180) — 10 px from the blaze
        // center (180, 180), inside the 20 detonation radius.
        let mut n = npc_at(174.0, 164.0);
        n.size_override = Some((32.0, 32.0));
        let npcs = [n];
        step_once(&mut p, &w, &npcs, -1);
        assert!(!p.active, "the Kill (`:55455`)");
        assert_eq!(p.time_left, 0);
    }

    /// 645's placed cloud (`:57940-57963`): ai[1] = -1, extraUpdates 5 →
    /// each call adds TWO to ai[0] (flag3 `:57003` + the cloud `:57942`);
    /// 63 calls → ai[0] = 126 = 7 frames × 6 MaxUpdates × 3 → Kill. The
    /// box grows to 140×140 about the old center on the first call; the
    /// frame advances every 18 calls (frame 3 at call 63... 63/18 = 3).
    #[test]
    fn s1_d_5c_the_poison_cloud_double_counts_and_dies_at_126() {
        let w = world();
        let mut p = proj(POISON_DART, 3.0, 0.0);
        p.ai[1] = -1.0;
        step_once(&mut p, &w, &[], -1);
        assert_eq!(p.ai[0], 2.0, "flag3 + the cloud increment");
        assert_eq!(p.w, 140.0);
        assert_eq!(p.h, 140.0);
        assert!((p.pos.x - (160.0 + 5.0 - 70.0)).abs() < 1e-4, "re-centered");
        assert!((p.pos.y - (160.0 + 5.0 - 70.0)).abs() < 1e-4);
        assert_eq!(p.vel, Vec2::ZERO);
        assert!(!p.tile_collide);
        assert_eq!(p.penetrate, -1);
        for _ in 1..63 {
            step_once(&mut p, &w, &[], -1);
        }
        assert!(!p.active, "ai[0] = 126 = projFrames 7 × 18 (`:57959`)");
        assert_eq!(p.frame, 3, "63 / 18 = 3 advances, no wrap (`:57957`)");
    }

    /// 645's flying scan (`:57965-57990`): numUpdates == 0 with a
    /// chaseable NPC inside 60 px places the cloud (ai[0] = 0 — the
    /// flag3 increment is reset — ai[1] = -1) and returns early: the
    /// rotation tail never ran (rot stays 0), alpha = 255, and the
    /// movement still rode (pos advanced by vel). Above the launch
    /// height (pos.y 160 > ai[1] 200 is false) tileCollide stays false.
    #[test]
    fn s1_d_5c_the_flying_dart_places_its_cloud_on_the_scan_substep() {
        let w = world();
        let mut p = proj(POISON_DART, 3.0, 0.0);
        p.ai[1] = 200.0; // the launch-height threshold
        // A 32×32 box centered on (190, 165) — 25 px from the dart
        // center (165, 165), inside the 60 scan reach.
        let mut n = npc_at(174.0, 149.0);
        n.size_override = Some((32.0, 32.0));
        let npcs = [n];
        step_once(&mut p, &w, &npcs, 0);
        assert_eq!(p.ai[0], 0.0, "the scan resets the counter (`:57985`)");
        assert_eq!(p.ai[1], -1.0, "the cloud latch (`:57986`)");
        assert_eq!(p.alpha, 255, "the flying opacity (`:57965`)");
        assert_eq!(p.rot, 0.0, "the early return skipped the tail");
        assert!(!p.tile_collide, "still above the launch height");
        assert!((p.pos.x - 163.0).abs() < 1e-4, "the movement rode");
        // numUpdates != 0: no scan, the default tail runs.
        let mut q = proj(POISON_DART, 3.0, 0.0);
        q.ai[1] = 200.0;
        step_once(&mut q, &w, &npcs, -1);
        assert_eq!(q.ai[1], 200.0, "no scan off the numUpdates == 0 tick");
        assert_eq!(q.ai[0], 1.0, "flag3 counted");
        assert!((q.rot - 1.57).abs() < 1e-6, "the default tail ran");
    }

    /// The A/B/C seam witness, pool-level: a slice-C kind (110) takes the
    /// new arm through the dispatch (resting counter), the plain wooden
    /// arrow keeps the generic flight byte-identical (15 ticks →
    /// vel.y = 0.1, the DW-3.2 pin), slice A's musket ball keeps its
    /// resting counter and slice B's saucer laser keeps its ramp.
    #[test]
    fn s1_d_5c_the_seam_chains_after_a_and_b() {
        let mut pool = ProjectilePool::new();
        pool.spawn_with_data(BULLET_SNOWMAN, 160.0, 160.0, 2.0, 0.0, 200, 0.0);
        let mut w = world();
        for _ in 0..30 {
            step_pool(&mut pool, &mut w);
        }
        // 110 has extraUpdates 1 → 2 sub-steps/tick; the counter rests
        // either way, the fade clears in 17 sub-steps.
        assert_eq!(pool.slots()[0].ai[0], 0.0, "the seam routed 110 to C");
        assert_eq!(pool.slots()[0].vel.y, 0.0);
        assert_eq!(pool.slots()[0].alpha, 0);

        let mut arrow = ProjectilePool::new();
        arrow.spawn_with_data(WOODEN_ARROW, 160.0, 160.0, 2.0, 0.0, 200, 0.0);
        let mut w = world();
        for _ in 0..15 {
            step_pool(&mut arrow, &mut w);
        }
        assert!(
            (arrow.slots()[0].vel.y - 0.1).abs() < 1e-6,
            "the generic flight is byte-identical for the plain arrow"
        );

        let mut musket = ProjectilePool::new();
        musket.spawn_with_data(MUSKET_BALL, 160.0, 160.0, 2.0, 0.0, 200, 0.0);
        let mut w = world();
        for _ in 0..30 {
            step_pool(&mut musket, &mut w);
        }
        assert_eq!(musket.slots()[0].ai[0], 0.0, "slice A still owns 14");

        let mut saucer = ProjectilePool::new();
        saucer.spawn_with_data(SAUCER_LASER, 160.0, 160.0, 2.0, 0.0, 200, 0.0);
        let mut w = world();
        for _ in 0..20 {
            step_pool(&mut saucer, &mut w);
        }
        assert_eq!(
            saucer.slots()[0].local_ai[0], 100.0,
            "slice B still owns 449 (its +3/tick ramp saturates at 100)"
        );
    }

    // ---- S1-E-21h d76: the slice-C cue witnesses (WRITTEN, NOT RUN) --------

    /// 110 (`:56196`) → Item11, 275/276 (`:56288`/`:56293`) → Item17,
    /// 634/635 (`:55434`) → Item34 — each once per life at base.position.
    #[test]
    fn s1_e_21h_d76_the_slice_c_latches_carry_their_cues() {
        let w = world();
        for (kind, style) in [
            (BULLET_SNOWMAN, 11),       // :56196
            (SEED_PLANTERA, 17),        // :56288
            (POISON_SEED_PLANTERA, 17), // :56293
            (NEBULA_BLAZE_1, 34),       // :55434
            (NEBULA_BLAZE_2, 34),       // :55434
        ] {
            let mut p = proj(kind, 2.0, 0.0);
            step_once(&mut p, &w, &[], -1);
            // 634/635: the latch (1) is immediately advanced to 2 by the
            // retry-window tail in the SAME tick (`:55432` then `:55493-55500`);
            // the other slice-C kinds have no such tail.
            let latched = if kind == NEBULA_BLAZE_1 || kind == NEBULA_BLAZE_2 {
                2.0
            } else {
                1.0
            };
            assert_eq!(p.ai[1], latched, "kind {kind}: the latch");
            assert_eq!(
                p.wants_sound,
                Some((2, style, 160.0, 160.0, 0.0, 1.0)),
                "kind {kind}'s cue at base.position"
            );
            p.wants_sound = None;
            step_once(&mut p, &w, &[], -1);
            assert_eq!(p.wants_sound, None, "kind {kind}: one cue per life");
        }
    }

    // ---- Audit 4 fix witnesses: p00647 (WRITTEN, NOT RUN) -------------------

    /// A scripted stream for the blaze dust census: `Next(5)` = `pick5`
    /// (the dust-type pick), `Next(4)`/`Next(1)` = 0, everything else 1.
    struct BlazeScriptRng {
        draws: u32,
        pick5: i32,
    }

    impl tr_core::loot::DropRng for BlazeScriptRng {
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            self.draws += 1;
            1
        }
        fn next_max(&mut self, max: i32) -> i32 {
            self.draws += 1;
            if max == 5 {
                self.pick5
            } else if max == 4 || max == 1 {
                0
            } else {
                1
            }
        }
        fn next_float(&mut self) -> f32 {
            self.draws += 1;
            0.5
        }
        fn next_double(&mut self) -> f64 {
            self.draws += 1;
            0.5
        }
    }

    /// c17584 — the `:55562` `Next(4) == 0` arm picks num33 via
    /// `SelectRandom(5)` and each of its two `Dust.NewDust(type = num33)`
    /// calls spends a 7th `Next(-10, 6)` draw (`Dust.cs:221-223`) when the
    /// type is 242 or 59..=65: pick5 0 → 242 spends 2 more draws than pick5
    /// 1 → 73 across the two loop bodies.
    #[test]
    fn c17584_the_blaze_next4_arm_spends_the_dust_type_extra_draw() {
        let w = world();
        let run = |pick5: i32| -> u32 {
            let mut p = proj(NEBULA_BLAZE_1, 4.0, 0.0);
            p.ai[1] = 2.0; // middle of the retry window, no acquisition branch
            let mut rng = BlazeScriptRng { draws: 0, pick5 };
            let mut dust = DustPool::new();
            let ctx = SpawnCtx {
                screen_size: Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
                max_dust_to_draw: 6000,
                ..Default::default()
            };
            step(&mut p, &w, &[], -1, 0, None, &mut rng, &mut dust, &ctx);
            assert_eq!(p.ai[1], 3.0, "the retry bump");
            rng.draws
        };
        assert_eq!(
            run(0),
            run(1) + 2,
            "the two type-242 NewDust 7th draws are spent (`Dust.cs:223`)"
        );
    }

    /// c17585 — the 634/635 acquisition scan is gated on
    /// `owner == Main.myPlayer` (`:55436`): a foreign-owned slot skips the
    /// scan/lock and only runs the retry-window bump (`:55493-55500`).
    #[test]
    fn c17585_the_blaze_acquisition_gate_uses_local_owner() {
        let w = world();
        let mut n = npc_at(264.0, 164.0);
        n.size_override = Some((32.0, 32.0));
        n.uid = 5;
        let npcs = [n];
        let mut foreign = proj(NEBULA_BLAZE_2, 4.0, 0.0);
        foreign.owner = 1; // owner != local_owner (0)
        foreign.ai[1] = 1.0;
        step_owned(&mut foreign, &w, &npcs, -1, 0);
        assert_eq!(foreign.ai[1], 2.0, "no lock — only the retry bump");
        assert_eq!(foreign.ai[0], 0.0, "no target was locked");
        assert!(!foreign.net_update, "no netUpdate on the skipped scan");
        let mut own = proj(NEBULA_BLAZE_2, 4.0, 0.0);
        own.ai[1] = 1.0;
        step_owned(&mut own, &w, &npcs, -1, 0);
        assert_eq!(own.ai[1], 6.0, "the lock (`:55460`)");
        assert_eq!(own.ai[0], 5.0, "ai[0] = the target's stable uid");
        assert!(own.net_update, "netUpdate = true on the lock (`:55462`)");
    }

    /// c17587 — `ai[0]` carries the target's stable `Npc.uid`, not the
    /// compacted slice index: removing an earlier NPC does not retarget or
    /// reset the held 634/635 steer.
    #[test]
    fn c17587_the_blaze_lock_survives_npc_compaction() {
        let w = world();
        // Index 0 sits outside the 500 reach; index 1 (uid 9, 100 px away
        // with a clear line) is the lock target.
        let mut far = npc_at(3000.0, 3000.0);
        far.size_override = Some((32.0, 32.0));
        far.uid = 7;
        let mut target = npc_at(264.0, 164.0);
        target.size_override = Some((32.0, 32.0));
        target.uid = 9;
        let npcs = vec![far, target];
        let mut p = proj(NEBULA_BLAZE_2, 4.0, 0.0);
        p.ai[1] = 1.0;
        step_owned(&mut p, &w, &npcs, -1, 0);
        assert_eq!(p.ai[1], 6.0, "the lock (`:55460`)");
        assert_eq!(p.ai[0], 9.0, "ai[0] = the target's stable uid");
        // The earlier NPC is removed (the pool compacts): the target moves
        // from index 1 to index 0; the stable-uid lookup still finds it.
        let compacted = vec![npcs[1].clone()];
        p.net_update = false;
        step_owned(&mut p, &w, &compacted, -1, 0);
        assert_eq!(p.ai[1], 7.0, "the held steer continues (`:55467`)");
        assert_eq!(p.ai[0], 9.0, "the uid is kept");
        assert!(!p.net_update, "no reset netUpdate on a live target");
    }

    /// c17586 — C# `netUpdate = true` at the blaze retry reset (`:55473`)
    /// and the 645 cloud placement (`:57987`).
    #[test]
    fn c17586_net_update_is_set_at_the_blaze_reset_and_cloud_placement() {
        let w = world();
        // Blaze reset: a locked slot whose target uid is gone -> ai[1] = 1
        // (then the retry-window bump advances it to 2).
        let mut p = proj(NEBULA_BLAZE_2, 4.0, 0.0);
        p.ai[1] = 6.0;
        p.ai[0] = 42.0; // a uid that is not present
        step_owned(&mut p, &w, &[], -1, 0);
        assert_eq!(p.ai[1], 2.0, "the reset (`:55471`) + the retry bump");
        assert_eq!(p.ai[0], 0.0);
        assert!(p.net_update, "netUpdate = true at the reset (`:55473`)");
        // 645 scan-place: numUpdates == 0 with a chaseable NPC inside 60 px.
        let mut q = proj(POISON_DART, 3.0, 0.0);
        q.ai[1] = 200.0;
        let mut n = npc_at(174.0, 149.0);
        n.size_override = Some((32.0, 32.0));
        let npcs = [n];
        step_owned(&mut q, &w, &npcs, 0, 0);
        assert_eq!(q.ai[1], -1.0, "the cloud latch (`:57986`)");
        assert!(q.net_update, "netUpdate = true at the cloud placement (`:57987`)");
    }

    /// c17588-c17592 — `spriteDirection = direction` (`:55506`) copies the
    /// persisted, post-HandleMovement direction: it lags the same-tick steer
    /// and keeps the old sign at `velocity.X == 0`.
    #[test]
    fn c17588_the_blaze_sprite_direction_follows_the_lagged_direction() {
        let w = world();
        // Steer flips velocity.X (0.1 -> ≈ -0.1) on this tick; the persisted
        // direction is still +1, so spriteDirection stays +1.
        let mut target = npc_at(-120.0, 160.0); // left of the blaze
        target.size_override = Some((32.0, 32.0));
        target.uid = 9;
        let npcs = [target];
        let mut p = proj(NEBULA_BLAZE_2, 0.1, 0.0);
        p.ai[1] = 6.0;
        p.ai[0] = 9.0;
        p.direction = 1;
        step_owned(&mut p, &w, &npcs, -1, 0);
        assert!(p.vel.x < 0.0, "setup: the steer flipped velocity.X");
        assert_eq!(p.sprite_direction, 1, "the lagged direction (`:55506`)");
        // velocity.X == 0 with direction = -1 keeps -1 (the old code forced +1).
        let mut q = proj(NEBULA_BLAZE_1, 0.0, 0.0);
        q.ai[1] = 2.0;
        q.direction = -1;
        step_owned(&mut q, &w, &[], -1, 0);
        assert_eq!(q.sprite_direction, -1, "zero velocity keeps the direction");
    }

    // ---- Audit 4 fix witnesses: p00648 ------------------------------------

    /// p00648 c17597 — 275/276 expert homing (`Projectile.cs:58176-58195`):
    /// in an Expert world (`game_mode == 1` → `Main.expertMode`) the seed
    /// homes toward the local player centre: dir = normalize(player − Center)
    /// × 18, velocity = (velocity × 69 + dir) / 70, minimum speed 14,
    /// `tileCollide` cleared and `timeLeft` capped at 180.
    #[test]
    fn c17597_the_plantera_seeds_home_in_expert_mode() {
        let mut w = world();
        w.game_mode = 1; // Expert
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        let mut dust = DustPool::new();
        let ctx = SpawnCtx {
            screen_size: Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
            ..Default::default()
        };
        let mut p = proj(SEED_PLANTERA, 2.0, 0.0);
        p.time_left = 600;
        // Seed centre (167, 167); the player centre 100 px to the right →
        // dir (18, 0); vel (2, 0) → 156/70 = 2.2286 < 14 → normalised × 14.
        step(
            &mut p,
            &w,
            &[],
            -1,
            0,
            Some((267.0, 167.0)),
            &mut rng,
            &mut dust,
            &ctx,
        );
        assert!((p.vel.x - 14.0).abs() < 1e-4, "vx {}", p.vel.x);
        assert!(p.vel.y.abs() < 1e-6, "vy {}", p.vel.y);
        assert!(!p.tile_collide, "tileCollide cleared (`:58190`)");
        assert_eq!(p.time_left, 180, "timeLeft capped (`:58191-58194`)");
        // Classic (`game_mode == 0`) does not home.
        let classic = world();
        let mut c = proj(SEED_PLANTERA, 2.0, 0.0);
        c.time_left = 600;
        step(
            &mut c,
            &classic,
            &[],
            -1,
            0,
            Some((267.0, 167.0)),
            &mut rng,
            &mut dust,
            &ctx,
        );
        assert_eq!(c.vel.x, 2.0, "classic does not home");
        assert_eq!(c.time_left, 600, "classic keeps timeLeft");
    }

    /// p00648 c17598 — the 645 blocked-move latch is unconditional
    /// (`Projectile.cs:18134-18139`, no `ai[1]` guard): the scan substep
    /// (`numUpdates == 0`) sets `ai[1] = -1` and then the movement runs
    /// with `tileCollide` still true (`:57922-57925`); a blocked move on
    /// that substep latches the cloud instead of killing the slot.
    #[test]
    fn c17598_the_645_blocked_scan_substep_latches_instead_of_dying() {
        let mut w = world();
        // The dart sits at (160, 160) 10×10, moving +20 px: the step reaches
        // x 180..190 and meets the solid tile at col 11 (px 176..192, row 10
        // = py 160..176); the +Y probe stays in col 10 (air).
        let i = w.index(11, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        // A 32×32 NPC at (124, 149) → centre (140, 165), 25 px from the
        // dart centre (165, 165), clear line (cols 8..10, no block).
        let mut n = npc_at(124.0, 149.0);
        n.size_override = Some((32.0, 32.0));
        let npcs = [n];
        let mut p = proj(POISON_DART, 20.0, 0.0);
        p.ai[1] = 100.0; // pos.y 160 > 100 → tileCollide (`:57922-57925`)
        step_owned(&mut p, &w, &npcs, 0, 0);
        assert_eq!(p.ai[0], 0.0, "the scan reset the counter (`:57985`)");
        assert_eq!(p.ai[1], -1.0, "the cloud latch (`:57986`)");
        assert!(p.active, "the blocked 645 arm latches, never kills (`:18134`)");
        assert!(p.net_update, "netUpdate = true (`:18138`)");
        // A5-C0398..C0401 — the blocked chain sets the cloud flags, then
        // `UpdatePosition(wetVelocity)` (`:19878`) still integrates the
        // collision-clipped velocity (`:17865` `TileCollision` → 176 - 170 = 6,
        // `:20466` `position += velocity`).
        assert_eq!(p.vel, Vec2::new(6.0, 0.0), "the blocked X axis was clipped to the tile face");
        assert!((p.pos.x - 166.0).abs() < 1e-4, "UpdatePosition integrated the clipped step: {}", p.pos.x);
        assert_eq!(p.pos.y, 160.0, "the free Y axis did not move");
    }

    /// A5-C0398 / C0399 / C0400 / C0401 — `Projectile.cs:18134-18139`,
    /// `:17865`, `:17904-17906`, `:19878`, `:20460-20467`: a 645 dart that hits
    /// a tile enters the placed-cloud state in the blocked chain, but
    /// `HandleMovement` still leaves the collision-clipped velocity in
    /// `velocity` and `UpdatePosition(wetVelocity)` still integrates it the
    /// same tick (full horizontal travel while only Y is blocked; wet drag on
    /// the free axis while a blocked axis keeps its full clipped value).
    #[test]
    fn a5_c0398_645_blocked_latch_integrates_update_position() {
        // (1) Floor hit only: dart at (160,160), vel (12,20); the solid tile
        // at (10,11) spans px 160..176 x 176..192. hit_x is false (the X probe
        // row 160..170 clears row 11), hit_y true. TileCollision clips Y to
        // 176 - 170 = 6, X stays 12; position += velocity → (172, 166).
        let mut w = world();
        let i = w.index(10, 11);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut floor = proj(POISON_DART, 12.0, 20.0);
        step_once(&mut floor, &w, &[], -1);
        assert_eq!(floor.ai[0], 0.0, "the cloud latch resets ai[0] (`:18136`)");
        assert_eq!(floor.ai[1], -1.0, "the cloud latch (`:18137`)");
        assert!(floor.net_update, "netUpdate = true (`:18138`)");
        assert!(floor.active, "645 latches the cloud instead of dying");
        assert_eq!(
            floor.vel,
            Vec2::new(12.0, 6.0),
            "Y clipped to the floor face, X slides at full speed (`:17865`)"
        );
        assert!(
            (floor.pos.x - 172.0).abs() < 1e-4 && (floor.pos.y - 166.0).abs() < 1e-4,
            "position += clipped velocity (`:19878`, `:20466`): {:?}",
            floor.pos
        );

        // (2) Wall hit only: dart at (160,160), vel (20,4); wall tile at
        // (11,10) spans px 176..192 x 160..176. TileCollision clips X to
        // 176 - 170 = 6, Y stays 4; position += velocity → (166, 164).
        let mut w = world();
        let j = w.index(11, 10);
        w.tiles[j] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[j].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut wall = proj(POISON_DART, 20.0, 4.0);
        step_once(&mut wall, &w, &[], -1);
        assert_eq!(wall.ai[0], 0.0);
        assert_eq!(wall.ai[1], -1.0);
        assert_eq!(wall.vel, Vec2::new(6.0, 4.0), "X clipped, Y slides unchanged");
        assert!(
            (wall.pos.x - 166.0).abs() < 1e-4 && (wall.pos.y - 164.0).abs() < 1e-4,
            "position advanced by the clipped step: {:?}",
            wall.pos
        );

        // (3) Wet wall hit: same geometry as (2) with `p.wet = true` (water
        // factor 0.5). `HandleMovement`'s wet arm keeps `velocity = (6,4)`,
        // restores the blocked X axis in wetVelocity and halves the free Y:
        // wetVelocity = (6, 2) (`:17659-17668`), UpdatePosition adds it
        // (`:20462`) → (166, 162); the slot velocity stays (6,4).
        let mut wet = proj(POISON_DART, 20.0, 4.0);
        wet.wet = true;
        step_once(&mut wet, &w, &[], -1);
        assert_eq!(wet.ai[0], 0.0);
        assert_eq!(wet.ai[1], -1.0);
        assert!(wet.net_update);
        assert_eq!(wet.vel, Vec2::new(6.0, 4.0), "slot velocity = post-collision vector");
        assert!(
            (wet.pos.x - 166.0).abs() < 1e-4 && (wet.pos.y - 162.0).abs() < 1e-4,
            "wet UpdatePosition integrates wetVelocity (blocked X full, free Y × 0.5): {:?}",
            wet.pos
        );
    }

    /// A04-0080 — the slice-C id-2 cues draw the case-2 pitch `Next(-6, 7)`
    /// (`LegacySoundPlayer.cs:632`) INLINE at the play site: 110/275/276 via
    /// `latch_ai1` (`:56196`/`:56288`/`:56293`) and 634/635 at `:55434`
    /// (right after `-Next(48)` and BEFORE the five dust gates
    /// `:55537-55595`), parked in `wants_sound_prepitch`.
    #[test]
    fn a04_0080_slice_c_latches_roll_the_case2_pitch_inline() {
        struct Rec {
            r: tr_core::unified_random::UnifiedRandom,
            calls: Vec<(i32, i32, i32)>,
        }
        impl DropRng for Rec {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                let v = self.r.next_range(min, max);
                self.calls.push((min, max, v));
                v
            }
            fn next_float(&mut self) -> f32 {
                self.r.next_float()
            }
            fn next_double(&mut self) -> f64 {
                self.r.next_double()
            }
        }
        let w = world();
        let ctx = SpawnCtx {
            screen_size: Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
            ..Default::default()
        };
        let mut dust = DustPool::new();
        // 110 / 275 / 276 latch ticks: the only draw is the pitch.
        for kind in [BULLET_SNOWMAN, SEED_PLANTERA, POISON_SEED_PLANTERA] {
            let mut p = proj(kind, 2.0, 0.0);
            let mut rec = Rec { r: tr_core::unified_random::UnifiedRandom::new(7), calls: Vec::new() };
            step(&mut p, &w, &[], -1, 0, None, &mut rec, &mut dust, &ctx);
            assert_eq!(rec.calls.len(), 1, "kind {kind}: only the pitch draws");
            assert_eq!((rec.calls[0].0, rec.calls[0].1), (-6, 7), "kind {kind}: Next(-6, 7)");
            assert_eq!(p.wants_sound_prepitch, Some(rec.calls[0].2), "kind {kind}");
            assert!(p.wants_sound.is_some(), "kind {kind}: the cue still queues");
        }
        // 634: Next(5) pick, Next(48) seed, then the pitch; then the Next(12)
        // dust gate. 635 adds the Next(3) pick before the seed.
        for (kind, pitch_at) in [(NEBULA_BLAZE_1, 2usize), (NEBULA_BLAZE_2, 3usize)] {
            let mut p = proj(kind, 4.0, 0.0);
            // Latch tick (ai[1] == 0): the seed + pitch live in that branch;
            // ai[1] = 2 only walks the retry window and draws no pitch.
            p.ai[1] = 0.0;
            let mut rec = Rec { r: tr_core::unified_random::UnifiedRandom::new(7), calls: Vec::new() };
            step(&mut p, &w, &[], -1, 0, None, &mut rec, &mut dust, &ctx);
            assert_eq!((rec.calls[0].0, rec.calls[0].1), (0, 5), "kind {kind}: SelectRandom pick");
            assert_eq!(
                (rec.calls[pitch_at - 1].0, rec.calls[pitch_at - 1].1),
                (0, 48),
                "kind {kind}: -Next(48) seed"
            );
            assert_eq!(
                (rec.calls[pitch_at].0, rec.calls[pitch_at].1),
                (-6, 7),
                "kind {kind}: A04-0080 pitch right after the seed"
            );
            assert_eq!(p.wants_sound_prepitch, Some(rec.calls[pitch_at].2));
            assert_eq!(
                (rec.calls[pitch_at + 1].0, rec.calls[pitch_at + 1].1),
                (0, 12),
                "kind {kind}: the play precedes the first dust gate (`:55537`)"
            );
        }
    }

    /// A04-0081 — the slice-C movement probe uses the GetCollisionParams box:
    /// 634/635 probe a centred 8x8 box (`Projectile.cs:20017-20021`) and
    /// 662/685 probe (w-12)x(h-12) = 4x4 (`:19987-19990`), not the full rect.
    #[test]
    fn a04_0081_blaze_and_spear_probes_use_the_get_collision_params_box() {
        // 634/635: 40x40 body, 8x8 centred probe (offset 16).
        let mut w = world();
        // Tile (12, 11) spans px 192..208 x 176..192. Blaze at (160, 160)
        // with vel 4: the 40x40 full box would probe x 164..204 (hit), the
        // 8x8 centred box probes x 180..188 x 176..184 (clear).
        let i = w.index(12, 11);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut b = proj(NEBULA_BLAZE_2, 4.0, 0.0);
        b.ai[1] = 2.0; // middle of the retry window: no acquisition branch
        step_once(&mut b, &w, &[], -1);
        assert!(b.active, "the 8x8 probe clears the tile");
        assert!((b.pos.x - 164.0).abs() < 1e-4, "moved by vel 4: {}", b.pos.x);
        // 662/685: 16x16 body, 4x4 probe (offset 6).
        let mut w2 = world();
        // Tile (11, 10) spans px 176..192 x 160..176. Spear at (160, 160)
        // with vel 5: the full box would probe x 165..181 (hit), the 4x4 box
        // probes x 171..175 x 166..170 (clear).
        let j = w2.index(11, 10);
        w2.tiles[j] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w2.tiles[j].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut s = proj(DD2_SPEAR, 5.0, 0.0);
        step_once(&mut s, &w2, &[], -1);
        assert!(s.active, "the 4x4 spear probe clears the tile");
        assert!((s.pos.x - 165.0).abs() < 1e-4, "moved by vel 5: {}", s.pos.x);
        // Sanity: the full boxes would have hit.
        assert!(crate::player::collides_rect(&w, 164.0, 160.0, 40.0, 40.0));
        assert!(!crate::player::collides_rect(&w, 180.0, 176.0, 8.0, 8.0));
        assert!(crate::player::collides_rect(&w2, 165.0, 160.0, 16.0, 16.0));
        assert!(!crate::player::collides_rect(&w2, 171.0, 166.0, 4.0, 4.0));
    }

    /// A04-0079 / `Projectile.cs:17025` + `:19878` + `:19869-19873` — a slice-C
    /// tile-hit kill adds the collision-clipped delta twice (HandleMovement
    /// default arm + trailing UpdatePosition), and the blaze's AI-early
    /// `Kill(); return;` still runs HandleMovement/UpdatePosition on the death
    /// tick (the `if (!active) return;` at `:17037` is after HandleMovement).
    #[test]
    fn a04_0079_slice_c_tile_hit_and_blaze_death_tick_move() {
        // 662 DD2_SPEAR: 16x16 body, 4x4 GetCollisionParams probe (offset 6).
        // Tile (12,11) spans px 192..208 x 176..192; the spear at (180,170)
        // has its 4x4 probe at (186,176)..(190,180); vel 20 → probe lands at
        // 206..210 (hit) and TileCollision clips X to 192-190 = 2:
        // 180 + 2 (`:19871`) + 2 (`:20466`) = 184.
        let mut w = world();
        let i = w.index(12, 11);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut s = proj(DD2_SPEAR, 20.0, 0.0);
        s.pos = Vec2::new(180.0, 170.0);
        step_once(&mut s, &w, &[], -1);
        assert!(!s.active, "the blocked move kills (`:19872`)");
        assert_eq!(s.time_left, 0);
        assert_eq!(
            s.pos,
            Vec2::new(184.0, 170.0),
            "clipped step (`:19871`) + UpdatePosition (`:20466`)"
        );

        // 634 NEBULA_BLAZE_1 detonation (`:55453-55457` `Kill(); return;`):
        // open air → the death tick still integrates velocity once
        // (`UpdatePosition` `:20466`), 160 + 4 = 164.
        let air = world();
        let mut p = proj(NEBULA_BLAZE_1, 4.0, 0.0);
        p.ai[1] = 1.0;
        let mut n = npc_at(174.0, 164.0);
        n.size_override = Some((32.0, 32.0));
        let npcs = [n];
        step_once(&mut p, &air, &npcs, -1);
        assert!(!p.active, "the detonation Kill (`:55455`)");
        assert_eq!(p.time_left, 0);
        assert_eq!(
            p.pos,
            Vec2::new(164.0, 160.0),
            "HandleMovement/UpdatePosition still run after Kill(); return;"
        );

        // Same detonation against the wall: 40x40 blaze with the 8x8 probe
        // (offset 16) at (165,160) → box (181,176)..(189,184); vel 4 → probe
        // lands at 185..193 (hit), TileCollision clips X to 192-189 = 3:
        // 165 + 3 + 3 = 171.
        let mut b = proj(NEBULA_BLAZE_1, 4.0, 0.0);
        b.pos = Vec2::new(165.0, 160.0);
        b.ai[1] = 1.0;
        let mut n2 = npc_at(174.0, 164.0);
        n2.size_override = Some((32.0, 32.0));
        // The NPC sits right of the blaze; the wall at (12,11) is below-right
        // of the line (blaze centre (185,180) → NPC centre (190,180)).
        let npcs2 = [n2];
        step_once(&mut b, &w, &npcs2, -1);
        assert!(!b.active, "the detonation Kill on the blocked tick");
        assert_eq!(
            b.pos,
            Vec2::new(171.0, 160.0),
            "the movement tail kills on the wall with the clipped double add"
        );
    }

    /// C0899 — `:58715` `rotation = (float)Math.Atan2(velocity.Y,
    /// velocity.X) + 1.57f` computes atan2 in f64 then casts to f32.
    #[test]
    fn a5_c0899_rotation_tail_uses_f64_atan2() {
        let w = world();
        let mut p = proj(BULLET_SNOWMAN, 3.0, 4.0);
        step_once(&mut p, &w, &[], -1);
        let want = (4.0f64).atan2(3.0f64) as f32 + 1.57;
        assert_eq!(
            p.rot.to_bits(),
            want.to_bits(),
            "double-precision Atan2 cast to f32 (`:58715`)"
        );
    }
}
