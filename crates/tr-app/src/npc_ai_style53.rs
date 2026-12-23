//! S1-D-3 (aiStyle-53) — Plantera's Tentacle, `NPC.AI`'s
//! `else if (this.aiStyle == 53)` block (`NPC.cs:32522-32652`), ported 1:1
//! as a PURE velocity machine (code-only mode: no compiler/tests were run
//! on this branch; the witness tests below are written, not executed).
//!
//! Family identity, verified from the C# (NOT the projectile sentries —
//! `Projectile.cs`'s aiStyle 53 `AI_053_FrostHydra` is a different family,
//! landed with S1-D-4b-2): NPC aiStyle 53 has exactly ONE member,
//! `NPCID.PlanterasTentacle` (264) (`ID/NPCID.cs:11599`), the only
//! `this.aiStyle = 53;` row in `SetDefaults` (`NPC.cs:12450-12462`: 24×24,
//! damage 60, defense 20, lifeMax 1000, `noGravity` + `noTileCollide`,
//! HitSound NPCHit1 / DeathSound NPCDeath1, stock knockBackResist).
//! There is no `AI_053_*` method in `NPC.cs` — the arm is inline in `AI()`.
//! The tentacles spawn from Plantera's own aiStyle-51 arm
//! (`NPC.NewNPC(..., 264, base.whoAmI)`, `NPC.cs:32270`/`:32280`/`:32299`);
//! the expert hook-linked batch writes `ai[3] = hookSlot + 1`
//! (`:32281`), which this arm reads at `:32541-32545`.
//!
//! The port has no `NpcKind::PlanterasTentacle` yet (Plantera herself runs
//! the aiStyle-51 v1 stand-in, `npc.rs::update_plantera`), so this module
//! lands UNWIRED (the `npc_ai_style16.rs` fish precedent, 8754ef9f): pure
//! fns + the [`Ai53Ctx`]/[`Ai53Effects`] seam, keyed on the vanilla type so
//! the branch is reachable and testable before the kind lands. The wiring
//! step adds the kind + the `SetDefaults` row + the style-axis claim.
//!
//! Wiring LANDED (S1-D-3-wire-plantera-minions, census §5 W-8):
//! `NpcKind::PlanterasTentacle` (264) + the sim's pool pass
//! `world_sim/npcs.rs::update_plantera_minions` resolve the boss/anchor
//! views and drive `ai_053_step` on the UpdateNPCs stream (the getGoodWorld
//! flag now rides the world's `FOR_THE_WORTHY` seed, so the reflect re-roll
//! is live; the orphan strike lands as `hp = 0`, the anchor-lost
//! deactivation as `encourage_despawn(0)`).
//!
//! Seam: the module only writes the fields the C# arm writes — velocity,
//! `ai[0]`/`ai[1]`, `localAI[0]`, `spriteDirection` (`Npc::sprite_dir`),
//! `rotation`, `netUpdate` — plus the two deactivations (the orphan
//! strike's `hp = 0` and the anchor-lost `encourage_despawn(0)`; see the
//! folds below).
//! It does NOT integrate position: the C# arm ends before
//! `UpdateCollision`; with `noGravity` + `noTileCollide` the generic pass
//! integrates straight through everything. `TargetClosest()` (`:32557`)
//! rides `npc_target::target_closest` UNMODIFIED: the `:78712-78716`
//! `directionY` centre compare also runs for style 53; only the
//! `:78717-78724` fighter override (bottom edges) is style-3-only.
//!
//! Documented folds (all cited):
//! * `Main.netMode != 1` → true (the port is single-player) — the rearm
//!   timer block (`:32546-32556`) always runs; the ftw reflect draw's
//!   `netMode` is absent (the draw is unconditional under `getGoodWorld`).
//! * `StrikeNPCNoInteraction(9999, 0f, 0)` (`:32537`, the orphan strike)
//!   → an [`Ai53Effects::orphan_strike`] request. The C# path is
//!   `StrikeNPC(9999, 0, 0, crit: false, fromNet: false, owner: 255)`
//!   (`NPC.cs:81184-81187`): `flag = Damage >= 9999 && owner == 255`
//!   (`:81237`) → the instant-kill branch; knockBack 0 skips the whole
//!   knockback block (`:81387`). The 262/263/264 `HitEffect`
//!   (`:87165-87199`) is the dust/gore burst — a documented skip like
//!   every other NPC arm this round (its `Main.rand.Next(3)` /
//!   `Next(-2, 3)` rolls die with the NPC on that same tick; the port's
//!   death pass has no dust feed, so the strike lands as `hp = 0` +
//!   removal, and the stream divergence starts only at a tick where the
//!   original NPC is already gone). The wiring step routes the request
//!   through the strike path; the pure arm marks the instant kill with
//!   `npc.hp = 0` — a REAL death (the 9999 strike), unlike the
//!   anchor-lost deactivation below.
//! * `Main.expertMode` / `Main.getGoodWorld`: both rows are LIVE — the live
//!   sim (`world_sim/npcs.rs::update_plantera_minions`) passes
//!   `Ai53Ctx::expert_mode = App::expert_mode()` and
//!   `get_good_world = seeds.contains(FOR_THE_WORTHY)` (`:32568-32582`), so an
//!   expert tentacle takes the own-hp `(1 - life/lifeMax) * 300` radius and
//!   `+0.3` accel and an FTW world draws the `Next(10)` reflect re-roll +
//!   `+4` accel. [`good_world_flag`] still ORs the flag with the world seed
//!   (idempotent). a04-s111-4, closed.
//! * `reflectsProjectiles` (`:32524-32534`): the arm writes
//!   [`Npc::reflects_projectiles`] directly on every getGoodWorld tick
//!   (`Next(10) == 0`); the draw is kept in-stream regardless (the gate
//!   is `getGoodWorld` alone) and [`Ai53Effects::reflects_projectiles`]
//!   mirrors the write for the pure-seam tests. A non-ftw tick leaves the
//!   field untouched, matching the C# `if (Main.getGoodWorld)` outer gate.
//! * `this.active = false` (`:32578-32582`, the anchor-lost deactivation) →
//!   `Npc::encourage_despawn(0)` — `despawn_timer = 0`, the silent
//!   `despawn_expired` retain cull (`world_sim/npcs.rs:11217-11242`: no
//!   DeathSound, gore, loot or banner), the `npc.rs:13177-13180`
//!   aiStyle-55 precedent. `hp = 0` was wrong here: it routes through the
//!   death pass instead.
//!
//! ## RNG by construction
//!
//! The arm's ONLY `Main.rand` draws, in C# order:
//! 1. the ftw reflect re-roll `Next(10)` (`:32526`) — EVERY tick while
//!    `Main.getGoodWorld`, drawn BEFORE the `NPC.plantBoss < 0` early
//!    return (`:32535-32540`): an orphan tentacle on a getGood world
//!    still consumes one draw on its death tick. The draw happens on both
//!    branches of `== 0` (the roll then writes `npc.reflects_projectiles`).
//! 2. the rearm triple (`:32551-32553`), only when `localAI[0]` counts
//!    down to `<= 0`: `Next(120, 480)` (the timer), then
//!    `Next(-100, 101)` (ai[0]), then `Next(-100, 101)` (ai[1]) — in
//!    that order, and drawn BEFORE the anchor-active check
//!    (`:32578-32582`): a tentacle whose anchor died still re-arms (and
//!    draws) on the tick it deactivates.
//! Nothing else draws: the steering, the caps and the rotation tail are
//! pure maths. `UnifiedRandom` (`tr_core::unified_random`) is the exact
//! `Main.rand` stream; the witnesses mirror the cited `Next` calls on a
//! cloned stream and compare state (`PartialEq`), so a drifted order or
//! a skipped draw fails by construction.

#![allow(dead_code)] // the orphan-strike seam stays parked; the arm is WIRED (S1-D-3-wire-plantera-minions)

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate};
use tr_core::unified_random::UnifiedRandom;
use tr_core::World;

/// `NPCID.PlanterasTentacle` (`ID/NPCID.cs:11599`) — the family's one
/// member (`SetDefaults`, `NPC.cs:12450-12462`).
pub const PLANTERAS_TENTACLE: i32 = 264;

/// One `Main.npc[slot]` as the arm reads it. The C# reads two slots:
/// `NPC.plantBoss` (the hp bands) and `num790` (the anchor — the boss, or
/// the `ai[3] - 1` hook). The port's NPC list is a `Vec`, so the caller
/// resolves both slots and hands the arm their live state.
#[derive(Clone, Copy, Debug)]
pub struct Ai53NpcView {
    /// `Main.npc[slot].active` (`:32578`). The port's liveness is
    /// `hp > 0` (`npc.rs::can_be_chased_by`'s convention).
    pub active: bool,
    /// `position` (`:32583-32584`).
    pub x: f32,
    pub y: f32,
    /// `width`/`height` — the anchor centre is `position + (width / 2)`
    /// with the C#'s INTEGER division (`:32583-32584`, `(float)(... / 2)`
    /// casts an int quotient; odd widths lose the half pixel).
    pub width: i32,
    pub height: i32,
    /// `life`/`lifeMax` — read on `NPC.plantBoss` ONLY (`:32560-32573`),
    /// never on the hook anchor.
    pub life: i32,
    pub life_max: i32,
}

/// The per-tick context the arm reads besides the NPC and the world.
pub struct Ai53Ctx<'a> {
    /// The `Main.player` slots as `TargetClosest` sees them (the
    /// `npc_target.rs` seam).
    pub players: &'a [TargetCandidate],
    /// `NPC.plantBoss` (`NPC.cs:6141`) — the live Plantera's slot, or −1.
    /// C# sets it in `OnSpawn` (`:8456-8459`) / Plantera's arm (`:32007`)
    /// and clears it ONLY in `ResetNPCSlotData` when the slot is reused
    /// (`:8429-8432`, called from `NewNPCInstanceInSlot` `:81725`) — NOT in
    /// `checkDead`, so a dead Plantera keeps `plantBoss >= 0` with
    /// `Main.npc[plantBoss].active == false` until slot reuse (audit 3
    /// c1119; audit 4 c25492). The live caller
    /// `world_sim/npcs.rs::update_plantera_minions` now persists the boss's
    /// uid (`App::plant_boss_uid`) and passes the slot — live or the
    /// retained dead slot's inactive view — clearing only when the slot is
    /// released.
    pub plant_boss: i32,
    /// `Main.npc[NPC.plantBoss]` — the hp-band reads (`:32560-32573`).
    /// `None` when `plant_boss < 0` (the arm returns before reading it);
    /// a `None` with `plant_boss >= 0` is treated as the C# inactive
    /// stock slot (life 0 / lifeMax 0), never a panic.
    pub boss: Option<Ai53NpcView>,
    /// `Main.npc[num790]` (`:32541-32545`, `:32578-32584`) — the anchor:
    /// the boss, or `ai[3] - 1` when `ai[3] > 0` (the expert hook link,
    /// written by Plantera's spawn batch `:32281`). `None` models a slot
    /// the port does not hold; the C# array always has 200 slots, so an
    /// out-of-range `ai[3]` reads an INACTIVE stock NPC — the caller
    /// passes `Some(inactive view)` for that, not `None`, when the slot
    /// exists but is empty. `None` is treated as inactive (the same
    /// `!active` death).
    pub anchor: Option<Ai53NpcView>,
    /// `Main.expertMode` (`:32568-32573`).
    pub expert_mode: bool,
    /// `Main.getGoodWorld` (`:32524-32534`, `:32574-32577`) — ORed with the
    /// world's `FOR_THE_WORTHY` seed by [`good_world_flag`], so a caller that
    /// leaves it false on an FTW world still matches the C#.
    pub get_good_world: bool,
    /// `Main.EverLastingTicker` for the `targetSetFrame` stamp
    /// (`NPC.cs:78736`) — 0 until the ticker is plumbed (the S1-D-3p
    /// precedent).
    pub ticker: u64,
}

/// The side effects the pure arm cannot apply itself.
#[derive(Default, Debug, PartialEq)]
pub struct Ai53Effects {
    /// The orphan strike `StrikeNPCNoInteraction(9999, 0f, 0)`
    /// (`:32537`): `(damage, knockBack, hitDirection)`, verbatim. The
    /// arm also sets `npc.hp = 0` (the 9999 instant kill — a REAL death,
    /// unlike the anchor-lost deactivation) so the pure step is
    /// self-contained; the wiring may route the strike through the real
    /// damage path instead (the
    /// 262/263/264 `HitEffect` dust/gore is the documented skip).
    pub orphan_strike: Option<(i32, f32, i32)>,
    /// The ftw per-tick `reflectsProjectiles` re-roll (`:32524-32534`):
    /// `Some(true)` on `Next(10) == 0`, `Some(false)` otherwise, `None`
    /// on a non-ftw tick (the C# leaves the flag untouched). Mirrors the
    /// arm's direct write to [`Npc::reflects_projectiles`]; the live
    /// projectile/NPC collision path reads the `Npc` field itself.
    pub reflects_projectiles: Option<bool>,
}

/// The anchor centre — `Main.npc[num790].position + (width / 2, height / 2)`
/// (`NPC.cs:32583-32585`). The halves are INTEGER divisions cast to
/// float, exactly like the C# (`(float)(Main.npc[num790].width / 2)` —
/// `width` is `int`, so `width / 2` truncates BEFORE the cast).
fn anchor_center(anchor: &Ai53NpcView) -> (f32, f32) {
    (
        anchor.x + (anchor.width / 2) as f32,
        anchor.y + (anchor.height / 2) as f32,
    )
}

/// `Main.getGoodWorld` as the arm reads it: the caller's flag OR the world's
/// `FOR_THE_WORTHY` seed. The live sim (`world_sim/npcs.rs:4062`) still
/// hard-codes `get_good_world: false`, so the seed read is what makes the FTW
/// rows reachable there (a04-s111-4); a caller passing the real
/// `Main.getGoodWorld` stays idempotent.
fn good_world_flag(world: &World, ctx: &Ai53Ctx<'_>) -> bool {
    ctx.get_good_world || world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
}

/// The family entry — `NPC.AI`'s `else if (this.aiStyle == 53)`
/// (`NPC.cs:32522-32652`). `npc` must carry the tentacle's 24×24 box
/// (the `SetDefaults` row `:12452-12453`); until the kind lands, the
/// caller sets `size_override = Some((24.0, 24.0))` (the King Slime
/// precedent, `npc.rs:1051`).
pub fn ai_053_step(
    npc: &mut Npc,
    world: &World,
    ctx: &Ai53Ctx,
    rng: &mut UnifiedRandom,
) -> Ai53Effects {
    ai_053_arm(PLANTERAS_TENTACLE, npc, world, ctx, rng)
}

/// The whole aiStyle-53 arm, keyed on the vanilla `NPC.type` (the family
/// has one member; the parameter keeps the shape of the other unwired
/// family modules so a future clone — none exists in 1.4.5.8 — slots in).
///
/// # Panics
/// Debug builds panic if `ty != PLANTERAS_TENTACLE` (the `debug_assert_eq!`
/// below); release builds ignore `ty`.
pub fn ai_053_arm(
    ty: i32,
    npc: &mut Npc,
    world: &World,
    ctx: &Ai53Ctx,
    rng: &mut UnifiedRandom,
) -> Ai53Effects {
    debug_assert_eq!(ty, PLANTERAS_TENTACLE, "aiStyle 53 has one member (264)");
    let _ = ty; // the debug_assert compiles out in release
    let mut fx = Ai53Effects::default();
    // `Main.getGoodWorld` — the caller's flag ORed with the FTW seed (the
    // live sim passes `false`; see [`good_world_flag`]).
    let get_good_world = good_world_flag(world, ctx);

    // `:32524-32534` — the ftw reflect re-roll. The `Next(10)` draw runs
    // on EVERY ftw tick, BEFORE the orphan check below; both branches
    // write the live `NPC.reflectsProjectiles` field (true on 0, false
    // otherwise — a per-tick re-roll, not a latch). `fx.reflects_projectiles`
    // mirrors the write for the pure-seam witnesses; the projectile/NPC
    // collision consumer reads `Npc::reflects_projectiles` directly.
    if get_good_world {
        let reflects = rng.next_max(10) == 0;
        npc.reflects_projectiles = reflects;
        fx.reflects_projectiles = Some(reflects);
    }

    // `:32535-32540` — no Plantera: the instant-kill strike + netUpdate,
    // then RETURN (the rearm timer and TargetClosest never run).
    if ctx.plant_boss < 0 {
        fx.orphan_strike = Some((9999, 0.0, 0));
        // The strike's `flag` (`NPC.cs:81237`, 9999 + owner 255) kills
        // outright: `hp = 0` IS the death here (the death pass owns the
        // removal) — unlike the anchor-lost deactivation below.
        npc.hp = 0;
        npc.net_update = true;
        return fx;
    }

    // `:32541-32545` — the anchor slot `num840`: the boss, or the expert
    // hook (`ai[3]` carries hookSlot + 1, `:32281`; the cast truncates).
    // The arm cannot index `Main.npc`, so the pool pass resolves the slot
    // (`world_sim/npcs.rs::update_plantera_minions`, `ai[3] > 0 ?
    // ai[3] as usize - 1 : plant_boss`) and hands it in as `ctx.anchor`;
    // the C# reads that same slot live at `:32578`/`:32583`.

    // `:32546-32556` — the rearm timer (`Main.netMode != 1` folds to
    // true). The decrement runs EVERY tick; at `<= 0` the triple draw
    // fires IN ORDER (timer, ai[0], ai[1]) — BEFORE the anchor-active
    // check below, so a tentacle whose anchor just died still draws.
    npc.local_ai[0] -= 1.0;
    if npc.local_ai[0] <= 0.0 {
        npc.local_ai[0] = rng.next_range(120, 480) as f32;
        npc.ai[0] = rng.next_range(-100, 101) as f32;
        npc.ai[1] = rng.next_range(-100, 101) as f32;
        npc.net_update = true;
    }

    // `:32557` — `this.TargetClosest()` (faceTarget defaults true). The
    // arm never reads `this.target` afterwards — the call only writes
    // the tracking fields (direction/directionY/targetRect/netUpdate).
    target_closest(npc, world, ctx.players, true, 53, ctx.ticker);

    // `:32558-32577` — the accel `num841` and the orbit radius `num842`.
    // The hp bands read `NPC.plantBoss` (NOT the hook anchor), as DOUBLE
    // comparisons (`(double)life < (double)lifeMax * 0.25`).
    let mut num791 = 0.2f32;
    let mut num792 = 200.0f32;
    // `:32560-32567` — `Main.npc[NPC.plantBoss]`'s life pair. A missing
    // view models the C# inactive stock slot (life 0 / lifeMax 0), where
    // both strict compares are false; the C# array read cannot panic, so
    // neither does this path.
    let (boss_life, boss_life_max) = match ctx.boss {
        Some(boss) => (boss.life, boss.life_max),
        None => (0, 0),
    };
    if (boss_life as f64) < (boss_life_max as f64) * 0.25 {
        num792 += 100.0;
    }
    if (boss_life as f64) < (boss_life_max as f64) * 0.1 {
        num792 += 100.0;
    }
    if ctx.expert_mode {
        // `:32568-32573` — the expert radius rides the TENTACLE's own hp, in
        // f32 (`(1f - (float)this.life / (float)this.lifeMax) * 300f`).
        num792 += (1.0 - npc.hp as f32 / npc.max_hp as f32) * 300.0;
        num791 += 0.3;
    }
    if get_good_world {
        num791 += 4.0;
    }

    // `:32578-32582` — the anchor lost: `active = false`, RETURN. (The
    // `NPC.plantBoss < 0` half of the gate is already covered above;
    // `plantBoss` cannot change between the two reads in one tick.)
    // The port's canonical silent deactivation is `encourage_despawn(0)`
    // (the aiStyle-55 precedent, `npc.rs:13177-13180`): `timeLeft = 0`
    // marks it `despawn_expired`, and the caller
    // `update_plantera_minions` drops the marked tentacle at the end of
    // its pool pass (C# `active = false` is immediate), silent — NO
    // DeathSound, gore, loot or banner. `hp = 0` would fire the death
    // pass instead.
    let anchor_alive = ctx.anchor.is_some_and(|a| a.active);
    if !anchor_alive {
        npc.encourage_despawn(0);
        return fx;
    }
    let anchor = ctx.anchor.unwrap();

    // `:32583-32593` — the orbit target: the anchor centre + the
    // (ai[0], ai[1]) offset, normalized to the radius. The C# builds
    // `num848 = num846 - vector96.X` (num846 = num844 + ai[0]) — the
    // add-then-subtract is KEPT (f32 rounding: for a large centre and a
    // small offset the round-trip can lose low bits; simplifying to
    // `ai[0]` would drift).
    let (num793, num794) = anchor_center(&anchor);
    let num795 = num793 + npc.ai[0];
    let num796 = num794 + npc.ai[1];
    let mut num797 = num795 - num793;
    let mut num798 = num796 - num794;
    // `:32590-32593` — `num850 = (float)Math.Sqrt(num848*num848 + num849*num849); num850 = num842 / num850`:
    // the sum is f32, `Math.Sqrt` is DOUBLE, the result casts back to
    // f32 BEFORE the divide. NO zero guard: at ai == (0, 0) the C#
    // produces Infinity/NaN and the steering compares all fail (NaN
    // comparisons are false) — the velocity is left untouched. Rust's
    // IEEE f32/f64 reproduces that exactly; do NOT add a guard.
    let num799 = num792 / ((num797 * num797 + num798 * num798) as f64).sqrt() as f32;
    num797 *= num799;
    num798 *= num799;

    // `:32594-32625` — the four steering blocks. The compares ride
    // `base.position` (NOT Center); the sign-reversal damp `*= 0.9`
    // fires only when the velocity still points AGAINST the pull after
    // the accel add. The X pair is if/else-if; the Y pair is a SEPARATE
    // if/else-if (both axes steer on the same tick).
    if npc.x < num793 + num797 {
        npc.vx += num791;
        if npc.vx < 0.0 && num797 > 0.0 {
            npc.vx *= 0.9;
        }
    } else if npc.x > num793 + num797 {
        npc.vx -= num791;
        if npc.vx > 0.0 && num797 < 0.0 {
            npc.vx *= 0.9;
        }
    }
    if npc.y < num794 + num798 {
        npc.vy += num791;
        if npc.vy < 0.0 && num798 > 0.0 {
            npc.vy *= 0.9;
        }
    } else if npc.y > num794 + num798 {
        npc.vy -= num791;
        if npc.vy > 0.0 && num798 < 0.0 {
            npc.vy *= 0.9;
        }
    }

    // `:32626-32641` — the four hard caps, in the C#'s order (X > 8,
    // X < −8, Y > 8, Y < −8). NaN fails every compare and passes through.
    if npc.vx > 8.0 {
        npc.vx = 8.0;
    }
    if npc.vx < -8.0 {
        npc.vx = -8.0;
    }
    if npc.vy > 8.0 {
        npc.vy = 8.0;
    }
    if npc.vy < -8.0 {
        npc.vy = -8.0;
    }

    // `:32642-32651` — the aim rotation: TWO separate ifs (not
    // if/else-if); at num797 == 0 neither fires and spriteDirection /
    // rotation keep their old values. The left-facing fold adds the
    // LITERAL `3.14f`, not PI (the npc.rs rotation precedent).
    if num797 > 0.0 {
        npc.sprite_dir = 1;
        // `(float)Math.Atan2(num798, num797)` - the double seam: widen,
        // atan2 in f64, cast back (the house Math.* pattern).
        npc.rotation = (num798 as f64).atan2(num797 as f64) as f32;
    }
    if num797 < 0.0 {
        npc.sprite_dir = -1;
        npc.rotation = (num798 as f64).atan2(num797 as f64) as f32 + 3.14;
    }
    fx
}

#[cfg(test)]
mod tests {
    //! Witness tests — WRITTEN, NOT RUN (code-only mode). Each pins one
    //! C# branch against its citation; the RNG witnesses mirror the
    //! cited `Next` calls on a cloned `UnifiedRandom` and compare the
    //! stream state (`PartialEq`) so a drifted draw order fails by
    //! construction.
    use super::*;

    fn air() -> World {
        World::new("t".into(), 200, 120)
    }

    fn cand(x: f32, y: f32) -> TargetCandidate {
        TargetCandidate {
            active: true,
            dead: false,
            ghost: false,
            x,
            y,
            width: 20,
            height: 42,
            aggro: 0,
            item_animation: 0,
            npc_type_no_aggro: false,
            tank_pet: None,
        }
    }

    /// A stand-in tentacle body: Plantera (262) carries no aiStyle-53
    /// row, so the witnesses drive `ai_053_arm(264, ...)` on a spare
    /// kind with the C#'s 24×24 box + 1000 hp (`NPC.cs:12452-12457`)
    /// pinned via `size_override` — the kind itself lands at wiring.
    fn tentacle(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(crate::npc::NpcKind::Plantera, x, y, 1, 0.0);
        n.size_override = Some((24.0, 24.0));
        n.hp = 1000;
        n.max_hp = 1000;
        n
    }

    /// A boss/anchor view at (x, y), 46×46 (any even box — the odd-box
    /// truncation has its own witness), full hp.
    fn view(x: f32, y: f32) -> Ai53NpcView {
        Ai53NpcView {
            active: true,
            x,
            y,
            width: 46,
            height: 46,
            life: 30000,
            life_max: 30000,
        }
    }

    fn ctx<'a>(
        players: &'a [TargetCandidate],
        boss: Ai53NpcView,
        anchor: Ai53NpcView,
    ) -> Ai53Ctx<'a> {
        Ai53Ctx {
            players,
            plant_boss: 0,
            boss: Some(boss),
            anchor: Some(anchor),
            expert_mode: false,
            get_good_world: false,
            ticker: 0,
        }
    }

    /// `NPC.cs:32535-32540` — no Plantera: the 9999 strike + netUpdate
    /// + return. The rearm timer never runs (localAI[0] untouched) and
    /// NO rand is drawn on a classic world.
    #[test]
    fn s1_d_3_s53_the_orphan_tentacle_strikes_itself_without_drawing() {
        let w = air();
        let players = [cand(900.0, 900.0)];
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 5.0;
        let mut c = ctx(&players, view(800.0, 800.0), view(800.0, 800.0));
        c.plant_boss = -1;
        c.boss = None;
        let mut rng = UnifiedRandom::new(7);
        let untouched = rng.clone();
        let fx = ai_053_step(&mut n, &w, &c, &mut rng);
        assert_eq!(rng, untouched, "the classic orphan path draws nothing");
        assert_eq!(fx.orphan_strike, Some((9999, 0.0, 0)), ":32537 verbatim");
        assert_eq!(n.hp, 0, "the instant-kill strike (flag, :81237)");
        assert!(n.net_update, ":32538");
        assert_eq!(n.local_ai[0], 5.0, "the return precedes the timer");
        assert_eq!(fx.reflects_projectiles, None, "not a ftw world");
    }

    /// `NPC.cs:32524-32540` — on a getGood world the orphan's death tick
    /// STILL draws the reflect `Next(10)` (the draw precedes the return).
    /// Stream-clone replay: one `next_max(10)` and nothing else.
    #[test]
    fn s1_d_3_s53_the_ftw_orphan_draws_the_reflect_roll_before_dying() {
        let w = air();
        let players = [cand(900.0, 900.0)];
        let mut n = tentacle(1000.0, 1000.0);
        let mut c = ctx(&players, view(800.0, 800.0), view(800.0, 800.0));
        c.plant_boss = -1;
        c.boss = None;
        c.get_good_world = true;
        let mut rng = UnifiedRandom::new(11);
        let mut mirror = rng.clone();
        let want_reflect = mirror.next_max(10) == 0;
        let fx = ai_053_step(&mut n, &w, &c, &mut rng);
        assert_eq!(rng, mirror, "exactly one Next(10), before the return");
        assert_eq!(fx.reflects_projectiles, Some(want_reflect));
        assert_eq!(n.reflects_projectiles, want_reflect, "the live Npc field follows the roll");
        assert_eq!(fx.orphan_strike, Some((9999, 0.0, 0)));
        assert_eq!(n.hp, 0);
    }

    /// `NPC.cs:32546-32556` — the rearm triple, in order: the timer
    /// counts down every tick; at <= 0 the draws are Next(120, 480),
    /// Next(-100, 101), Next(-100, 101). Stream-clone replay pins both
    /// the values and the order.
    #[test]
    fn s1_d_3_s53_the_rearm_draws_the_cited_triple_in_order() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 1.0; // this tick decrements to 0 → rearm
        let boss = view(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(42);
        let mut mirror = rng.clone();
        let timer = mirror.next_range(120, 480);
        let ax = mirror.next_range(-100, 101);
        let ay = mirror.next_range(-100, 101);
        ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert_eq!(rng, mirror, "the triple, in C# order, nothing else");
        assert_eq!(n.local_ai[0], timer as f32, ":32551");
        assert_eq!(n.ai[0], ax as f32, ":32552");
        assert_eq!(n.ai[1], ay as f32, ":32553");
        assert!(n.net_update, ":32554");
    }

    /// `NPC.cs:32548-32549` — a live timer only decrements; NO draw.
    #[test]
    fn s1_d_3_s53_the_live_timer_decrements_without_drawing() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 50.0;
        n.ai[0] = 100.0; // a fixed orbit offset, right of the anchor
        n.ai[1] = 0.0;
        let boss = view(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(3);
        let untouched = rng.clone();
        ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert_eq!(rng, untouched, "the steering path draws nothing");
        assert_eq!(n.local_ai[0], 49.0);
        assert_eq!(n.ai[0], 100.0, "no rearm — the offset stands");
    }

    /// `NPC.cs:32578-32582` — the anchor lost: `active = false` and
    /// return, but the rearm triple ALREADY drew this tick (the check
    /// sits after the timer block). Stream-clone replay: the triple is
    /// consumed even though the tentacle deactivates. The deactivation is
    /// the SILENT `encourage_despawn(0)` (the `despawn_expired` cull),
    /// NOT `hp = 0` — no death pass, no loot.
    #[test]
    fn s1_d_3_s53_the_dead_anchor_deactivates_after_the_rearm_draw() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 1.0;
        let boss = view(1000.0, 1000.0);
        let mut dead_anchor = view(1000.0, 1000.0);
        dead_anchor.active = false;
        let mut rng = UnifiedRandom::new(99);
        let mut mirror = rng.clone();
        let timer = mirror.next_range(120, 480);
        let ax = mirror.next_range(-100, 101);
        let ay = mirror.next_range(-100, 101);
        let fx = ai_053_step(&mut n, &w, &ctx(&players, boss, dead_anchor), &mut rng);
        assert_eq!(rng, mirror, "the triple draws before the death check");
        assert_eq!(n.local_ai[0], timer as f32);
        assert_eq!(n.ai[0], ax as f32);
        assert_eq!(n.ai[1], ay as f32);
        assert_eq!(n.hp, 1000, "active = false is NOT a death — hp stands");
        assert!(
            n.despawn_expired(),
            ":32580 active = false → the silent despawn cull"
        );
        assert_eq!(fx.orphan_strike, None, "no strike — the boss lives");
        assert_eq!(n.vx, 0.0, "the steering never ran");
    }

    /// `NPC.cs:32583-32584` — the anchor centre uses INTEGER half
    /// extents: an odd 47×47 box centres at +23, not +23.5.
    #[test]
    fn s1_d_3_s53_the_anchor_center_truncates_the_integer_halves() {
        let odd = Ai53NpcView {
            width: 47,
            height: 47,
            ..view(100.0, 200.0)
        };
        assert_eq!(anchor_center(&odd), (123.0, 223.0));
        let even = view(100.0, 200.0); // 46×46
        assert_eq!(anchor_center(&even), (123.0, 223.0));
    }

    /// `NPC.cs:32594-32641` — the steering: position left of the orbit
    /// point accelerates +0.2; the sign-reversal damp fires when the
    /// velocity still points against the pull; the caps clamp at ±8.
    /// Anchor at (1000, 1000) (46×46 → centre 1023, 1023), offset
    /// (100, 0) → orbit point (1223, 1023), radius 200 → num848 = 200.
    #[test]
    fn s1_d_3_s53_the_steer_accelerates_damps_and_caps() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(1000.0, 1023.0); // left of 1223, on the Y line
        n.local_ai[0] = 50.0;
        n.ai[0] = 100.0;
        n.ai[1] = 0.0;
        n.vx = -0.3; // still against the pull after +0.2: (-0.3 + 0.2) * 0.9 = -0.09
        let boss = view(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(5);
        let untouched = rng.clone();
        ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert_eq!(rng, untouched);
        assert!(
            (n.vx - -0.09).abs() < 1e-6,
            "the reversal damp (:32597-32600), got {}",
            n.vx
        );
        assert_eq!(n.vy, 0.0, "y == the orbit line — neither Y arm fires");
        assert_eq!(n.sprite_dir, 1, "num848 > 0 (:32642-32646)");
        assert_eq!(n.rotation, 0.0f32.atan2(200.0), ":32645");
        // The cap: a velocity already past 8 clamps.
        n.vx = 9.0;
        n.x = 1000.0;
        ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert_eq!(n.vx, 8.0, ":32626-32629");
    }

    /// `NPC.cs:32602-32609` + `:32647-32651` — the left-facing mirror:
    /// offset (−100, 0) → num848 = −200; right of the orbit point the X
    /// accel is −0.2 with its own damp; spriteDirection −1 and the
    /// rotation folds by the LITERAL 3.14f (not PI).
    #[test]
    fn s1_d_3_s53_the_left_aim_folds_by_the_literal_314() {
        let w = air();
        let players = [cand(600.0, 1000.0)];
        let mut n = tentacle(1100.0, 1023.0); // right of the orbit point 823
        n.local_ai[0] = 50.0;
        n.ai[0] = -100.0;
        n.ai[1] = 0.0;
        n.vx = 0.3; // still against the pull after -0.2: (0.3 - 0.2) * 0.9 = 0.09
        let boss = view(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(6);
        ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert!((n.vx - 0.09).abs() < 1e-6, "got {}", n.vx);
        assert_eq!(n.sprite_dir, -1);
        assert_eq!(
            n.rotation,
            0.0f32.atan2(-200.0) + 3.14,
            "the literal 3.14f (:32650), not PI"
        );
        assert_ne!(n.rotation, 0.0f32.atan2(-200.0) + std::f32::consts::PI);
    }

    /// `NPC.cs:32590-32593` — at ai == (0, 0) the normalize divides by
    /// zero: num850 = +Inf, num848/num849 = 0 * Inf = NaN. Every steering
    /// compare and both rotation ifs fail (NaN), so the velocity and the
    /// rotation keep their old values — NO invented zero guard.
    #[test]
    fn s1_d_3_s53_the_zero_offset_nan_leaves_the_state_untouched() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 50.0;
        n.ai[0] = 0.0;
        n.ai[1] = 0.0;
        n.vx = 1.25;
        n.vy = -2.5;
        n.rotation = 0.75;
        n.sprite_dir = -1;
        let boss = view(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(8);
        let untouched = rng.clone();
        ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert_eq!(rng, untouched);
        assert_eq!(n.vx, 1.25, "NaN fails every compare (:32594-32641)");
        assert_eq!(n.vy, -2.5);
        assert_eq!(n.rotation, 0.75, "neither rotation if fires");
        assert_eq!(n.sprite_dir, -1);
    }

    /// `NPC.cs:32560-32567` — the boss hp bands widen the orbit radius:
    /// 200 base, +100 below 25%, +100 more below 10% (BOTH bands stack).
    /// The bands are DOUBLE compares on lifeMax * 0.25 / * 0.1. With the
    /// offset (100, 0) the normalized num848 equals the radius, so the
    /// orbit point's distance pins the band.
    #[test]
    fn s1_d_3_s53_the_boss_hp_bands_widen_the_orbit_radius() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        // Pin num848 through the steering geometry: place the tentacle
        // exactly ON the candidate orbit point's X, 1 px BELOW its Y
        // line (y = 24 vs the line 23) — vy == -0.2 (the pull is UP) and
        // vx == 0 only when the radius matches the band; a wrong radius
        // puts x off the point and the X accel fires.
        let probe = |life: i32, r: f32| -> (f32, f32) {
            let mut n = tentacle(23.0 + r, 24.0);
            n.local_ai[0] = 50.0;
            n.ai[0] = 100.0;
            n.ai[1] = 0.0;
            let mut boss = view(0.0, 0.0);
            boss.life = life;
            let mut rng = UnifiedRandom::new(1);
            ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
            (n.vx, n.vy)
        };
        // Full hp: r = 200 → on the X point, below the Y line.
        assert_eq!(probe(30000, 200.0), (0.0, -0.2));
        assert_eq!(probe(30000, 300.0).0, -0.2, "x right of the point");
        // 24% hp: below 0.25 only → r = 300.
        assert_eq!(probe(7200, 300.0), (0.0, -0.2));
        assert_eq!(probe(7200, 200.0).0, 0.2, "x left of the point");
        // 9% hp: both bands → r = 400.
        assert_eq!(probe(2700, 400.0), (0.0, -0.2));
        // The band edge is EXCLUSIVE (<): exactly 25% keeps r = 200.
        assert_eq!(probe(7500, 200.0), (0.0, -0.2));
        // Exactly 10% keeps the single +100 (r = 300): 30000.0 * 0.1
        // rounds to exactly 3000.0 in f64, and 3000 < 3000 is false.
        assert_eq!(probe(3000, 300.0), (0.0, -0.2));
    }

    /// `NPC.cs:32568-32577` — expert: the radius adds
    /// `(1 - life/lifeMax) * 300` on the TENTACLE's own hp (f32), the
    /// accel becomes 0.5; ftw adds +4 more (accel 4.5). A half-hp
    /// tentacle at full-hp boss: r = 200 + 150 = 350, accel 0.5.
    #[test]
    fn s1_d_3_s53_the_expert_radius_rides_the_tentacles_own_hp() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(23.0 + 350.0, 24.0); // on the X point, 1 below Y
        n.hp = 500;
        n.max_hp = 1000;
        n.local_ai[0] = 50.0;
        n.ai[0] = 100.0;
        n.ai[1] = 0.0;
        let boss = view(0.0, 0.0); // full-hp boss: no band widening
        let mut c = ctx(&players, boss, boss);
        c.expert_mode = true;
        let mut rng = UnifiedRandom::new(2);
        ai_053_step(&mut n, &w, &c, &mut rng);
        assert_eq!(n.vx, 0.0, "the radius is 350 — on the orbit point");
        assert_eq!(n.vy, -0.5, "the expert accel, pulling up (:32572)");
        // ftw stacks +4 on the accel.
        let mut n2 = tentacle(23.0 + 350.0, 24.0);
        n2.hp = 500;
        n2.max_hp = 1000;
        n2.local_ai[0] = 50.0;
        n2.ai[0] = 100.0;
        c.get_good_world = true;
        let mut mirror = rng.clone();
        let _want = mirror.next_max(10); // the ftw reflect draw
        ai_053_step(&mut n2, &w, &c, &mut rng);
        assert_eq!(rng, mirror, "ftw adds exactly the reflect draw");
        assert_eq!(n2.vy, -4.5, "0.2 + 0.3 + 4, pulling up (:32576)");
    }

    /// `NPC.cs:32541-32545` + `:32560-32567` — the expert hook anchor:
    /// `ai[3] > 0` steers around `Main.npc[ai[3] - 1]`, but the hp bands
    /// still read the BOSS. A low-hp boss (r = 400) with a full-hp hook
    /// at a different position: the orbit point rides the HOOK centre.
    #[test]
    fn s1_d_3_s53_the_hook_anchor_moves_the_orbit_but_not_the_bands() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(523.0 + 400.0, 524.0); // hook centre (523,523)
        n.local_ai[0] = 50.0;
        n.ai[0] = 100.0;
        n.ai[1] = 0.0;
        n.ai[3] = 7.0; // hook slot 6 (:32281's +1 convention)
        let mut boss = view(0.0, 0.0);
        boss.life = 2700; // 9% — both bands, r = 400
        let hook = view(500.0, 500.0); // full hp — irrelevant to the bands
        let mut rng = UnifiedRandom::new(4);
        ai_053_step(&mut n, &w, &ctx(&players, boss, hook), &mut rng);
        assert_eq!(n.vx, 0.0, "on the HOOK's orbit point, radius 400");
        assert_eq!(n.vy, -0.2);
    }

    /// `NPC.cs:32557` — the TargetClosest call writes the tracking
    /// fields (the arm itself never reads target). The player to the
    /// right faces +1; style 53 is not the style-3 fighter arm, so
    /// directionY keeps its value.
    #[test]
    fn s1_d_3_s53_the_target_closest_runs_with_style_53() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 50.0;
        n.ai[0] = 100.0;
        n.facing = -1;
        n.direction_y = 1;
        let boss = view(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(10);
        ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert_eq!(n.target, 0, "the scan picked the session player");
        assert_eq!(n.facing, 1, "the player is to the right");
        assert_eq!(n.direction_y, 1, "no style-3 bottom-edge write");
    }

    /// The ftw reflect re-roll on a LIVE tick: exactly one Next(10),
    /// before any rearm draw; both outcomes write the flag (a per-tick
    /// re-roll, not a latch — `:32524-32534`).
    #[test]
    fn s1_d_3_s53_the_ftw_reflect_rerolls_every_tick_before_the_rearm() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 1.0; // the rearm fires too — 4 draws total
        let boss = view(1000.0, 1000.0);
        let mut c = ctx(&players, boss, boss);
        c.get_good_world = true;
        let mut rng = UnifiedRandom::new(12345);
        let mut mirror = rng.clone();
        let reflect = mirror.next_max(10) == 0;
        let timer = mirror.next_range(120, 480);
        let ax = mirror.next_range(-100, 101);
        let ay = mirror.next_range(-100, 101);
        let fx = ai_053_step(&mut n, &w, &c, &mut rng);
        assert_eq!(rng, mirror, "reflect first, then the rearm triple");
        assert_eq!(fx.reflects_projectiles, Some(reflect));
        assert_eq!(n.reflects_projectiles, reflect, "the live Npc field follows the roll");
        assert_eq!(n.local_ai[0], timer as f32);
        assert_eq!(n.ai[0], ax as f32);
        assert_eq!(n.ai[1], ay as f32);
    }

    /// `NPC.cs:32524-32534` — the getGoodWorld outer gate: a classic tick
    /// leaves `Npc::reflects_projectiles` untouched (no draw), while an
    /// ftw tick overwrites it with the per-tick `Next(10) == 0` result on
    /// both outcomes (the live field the projectile collision reads).
    #[test]
    fn s1_d_3_s53_the_reflect_field_is_written_only_on_ftw_ticks() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let boss = view(1000.0, 1000.0);
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 50.0; // live timer: no rearm draw
        n.reflects_projectiles = true;
        let mut rng = UnifiedRandom::new(1);
        let untouched = rng.clone();
        let fx = ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert_eq!(rng, untouched, "classic draws nothing");
        assert_eq!(fx.reflects_projectiles, None);
        assert!(n.reflects_projectiles, "classic leaves the field untouched");
        let mut c = ctx(&players, boss, boss);
        c.get_good_world = true;
        let mut saw_true = false;
        let mut saw_false = false;
        for seed in 1..=200i32 {
            let mut n = tentacle(1000.0, 1000.0);
            n.local_ai[0] = 50.0;
            n.reflects_projectiles = true; // must be overwritten on a false roll
            let mut rng = UnifiedRandom::new(seed);
            let mut mirror = rng.clone();
            let want = mirror.next_max(10) == 0;
            let fx = ai_053_step(&mut n, &w, &c, &mut rng);
            assert_eq!(rng, mirror, "one Next(10) (seed {seed})");
            assert_eq!(fx.reflects_projectiles, Some(want));
            assert_eq!(n.reflects_projectiles, want, "the live field follows the roll");
            if want {
                saw_true = true;
            } else {
                saw_false = true;
            }
            if saw_true && saw_false {
                break;
            }
        }
        assert!(saw_true && saw_false, "the roll produces both outcomes");
    }

    /// `NPC.cs:32610-32625` — the Y steering is a SEPARATE if/else-if
    /// pair: both axes accelerate on the same tick, each with its own
    /// reversal damp.
    #[test]
    fn s1_d_3_s53_both_axes_steer_on_the_same_tick() {
        let w = air();
        let players = [cand(1600.0, 1600.0)];
        let mut n = tentacle(1000.0, 1000.0);
        n.local_ai[0] = 50.0;
        n.ai[0] = 100.0;
        n.ai[1] = 100.0; // orbit point (1023+~141.4, 1023+~141.4)
        n.vx = -0.3;
        n.vy = -0.3;
        let boss = view(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(13);
        ai_053_step(&mut n, &w, &ctx(&players, boss, boss), &mut rng);
        assert!(
            (n.vx - -0.09).abs() < 1e-6 && (n.vy - -0.09).abs() < 1e-6,
            "both reversal damps fired, got ({}, {})",
            n.vx,
            n.vy
        );
        assert_eq!(n.sprite_dir, 1);
        assert!(
            (n.rotation - std::f32::consts::FRAC_PI_4).abs() < 1e-5,
            "the 45° aim (:32645), got {}",
            n.rotation
        );
    }
}
