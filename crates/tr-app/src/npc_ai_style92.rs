//! The aiStyle-92 machine — the Target Dummy (`NPC.AI()`'s
//! `else if (this.aiStyle == 92)` arm, `NPC.cs:39233-39281`). W4-d32,
//! research/25 row 92 (MISSING → ported), CODE-ONLY MODE (no compiler
//! invoked; the witness tests below are written, not run).
//!
//! ## Census
//!
//! The census of `this.aiStyle = 92;` across the decompiled tree
//! returns exactly ONE assignment: `NPC.cs:14634`, the
//! `else if (this.type == 488)` row (`:14630-14644`) — the
//! TargetDummy (`ID/NPCID.cs:12043`). No dynamic `aiStyle`
//! reassignment to 92 exists. The kind IS wired: `NpcKind::TargetDummy`
//! (id 488, `npc/data.rs`, `ai_style()` 92, dispatched at `npc.rs:9079`).
//!
//! ## The machine
//!
//! The hit-sound shuffle (`:39235-39249`): `Next(20) == 0` → a
//! SECOND draw `Next(15,18)` picks `SoundID.NPCHit15/16/17`
//! ((3,15)/(3,16)/(3,17), `ID/SoundID.cs:190-194`) — the dummy's
//! three wooden thunk variants.
//!
//! The defense zero (`:39251`): `defDefense = defense = 0` (the
//! chained write, verbatim).
//!
//! The client bail (`:39252-39255`): netMode == 1 returns — the
//! solo session folds past it.
//!
//! The tile gate (`:39256-39262`): `flag98` starts false (the
//! decompiled `bool flag98 = false` — the placeholder for the
//! stripped net branch); the tile at `(ai[0], ai[1])` must be
//! active AND type 378 (`TileID.TargetDummy`, `ID/TileID.cs:1193`),
//! else the dummy dies.
//!
//! The target gate (`:39263-39270`): target 255 / dead / >4800 px
//! (`Vector2.Distance`) → `TargetClosest(faceTarget: false)` and
//! the RE-CHECK; still invalid → die.
//!
//! The death (`:39272-39281`): `life = 0`, `HitEffect()`,
//! `active = false`, and the `TETrainingDummy.TryGetAt` →
//! `Deactivate()` (the tile-entity seam —
//! [`Style92Outcome::deactivate_dummy`] carries the site).
//!
//! `HitEffect()` is NOT a dust burst for type 488: the type-488 arm
//! (`NPC.cs:83724-83736`) writes `localAI[0] = clamp((int)dmg, 20,
//! 120)` and `localAI[1] = hitDirection` — the wooden-thunk flash
//! timer. This call passes the defaults (`hitDirection = 0`,
//! `dmg = 10`) so it lands at `(20, 0)`; the write is ported
//! verbatim below.
//!
//! The `active = false` is the sim's `moon_despawn_kill` bypass
//! (the `active = false` kills that never reach `checkDead`), not a
//! normal death: the dummy plays NO death sound, drops NO loot,
//! grants NO bestiary/kill credit and arms NO `noSpawnCycle` latch —
//! the sim's death batch gates every one of those on
//! `moon_despawn_kill` (world_sim/npcs.rs:11844 the latch, :12088 the
//! loot/bestiary/sound tail). The `hp = 0` still makes the `hp > 0`
//! retain remove the slot.
//!
//! ## RNG census (by construction)
//!
//! 1. The shuffle gate `Next(20)` (`:39235`) — EVERY tick.
//! 2. On a 0 roll, the variant `Next(15,18)` (`:39237`) — the
//!    second draw only fires on the gate's success.
//! `TargetClosest(faceTarget: false)` is deterministic.
//!
//! ## Seams (the wiring obligations)
//!
//! * The dummy never moves (no velocity writes) — the caller's
//!   gravity keeps it planted on its tile.
//! * The `HitSound` write rides [`Style92Outcome::hit_sound`]
//!   ((SoundType, Style) — the audio pass owns the playback).
//! * The death is [`Style92Outcome::died`] + the NPC's `hp = 0` +
//!   `moon_despawn_kill` (the `active = false` bypass; the sim's
//!   retain removes it); the tile-entity deactivation is a REQUEST
//!   ([`Style92Outcome::deactivate_dummy`]) that `npc.rs::axis_style92`
//!   queues on `Npc::pending_dummy_deactivate` — the sim's per-slot tail
//!   (`world_sim/npcs.rs`) clears the tie with the mutable world via
//!   `tr_core::tile_entities::set_dummy_npc(.., -1)` (`TETrainingDummy.cs:
//!   139-156`).
//! * The tile read is the port's `World::tile` (type 378 = the
//!   TargetDummy tile).
//!
//! See docs/ANALYSIS.md "The Target Dummy (W4-d32 aiStyle-92, code-only)".

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate};
use tr_core::{UnifiedRandom, World};

/// The per-tick environment.
pub struct Style92Env<'a> {
    pub world: &'a World,
    pub players: &'a [TargetCandidate],
    pub ticker: u64,
    pub rng: &'a mut UnifiedRandom,
    /// `Main.netMode` (0 SP, 1 client, 2 host) — feeds the
    /// `:39252-39255` client bail (`if (Main.netMode == 1) return;`).
    pub net_mode: i32,
}

/// The arm's per-tick side effects beyond the NPC state.
#[derive(Default, Debug, PartialEq)]
pub struct Style92Outcome {
    /// The shuffle's `HitSound` write (`:39240-39246`) —
    /// (SoundType, Style), only on a successful gate.
    pub hit_sound: Option<(i32, i32)>,
    /// The tile/target-gate death (`:39273-39275`): life 0 +
    /// `HitEffect` (the type-488 `localAI` write, `:83724-83736`) +
    /// active false — the sim's `hp > 0` retain removes the slot and
    /// [`Npc::moon_despawn_kill`] suppresses the checkDead suite.
    pub died: bool,
    /// The `TETrainingDummy.Deactivate()` request (`:39276-39279`)
    /// — the tile site (ai[0], ai[1]).
    pub deactivate_dummy: Option<(i32, i32)>,
}

/// `(float)Math.Sqrt(x*x + y*y)` — XNA `Vector2.Distance` (the
/// style74 `sqrt_f32` shape).
fn sqrt_f32(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// The target slot's candidate — the style74 `target_of` fallback.
fn target_of<'a>(npc: &Npc, players: &'a [TargetCandidate]) -> &'a TargetCandidate {
    let i = if npc.target >= 0 && (npc.target as usize) < players.len() {
        npc.target as usize
    } else {
        0
    };
    &players[i]
}

fn candidate_center(p: &TargetCandidate) -> (f32, f32) {
    // `Entity.Center` (`Entity.cs:50-55`): `position + (float)width / 2f`
    // — float division, not a truncating integer half (c1136).
    (p.x + p.width as f32 / 2.0, p.y + p.height as f32 / 2.0)
}

/// One fixed step of the aiStyle-92 arm (`NPC.cs:39233-39281`), in
/// C# order. `npc` is the Target Dummy (type 488). The caller keeps
/// it planted (no movement writes) and drains the outcome.
pub fn style92_step(npc: &mut Npc, env: &mut Style92Env<'_>) -> Style92Outcome {
    let mut out = Style92Outcome::default();
    // `:39235-39249` — the hit-sound shuffle.
    if env.rng.next_max(20) == 0 {
        out.hit_sound = Some(match env.rng.next_range(15, 18) {
            15 => (3, 15),
            16 => (3, 16),
            _ => (3, 17),
        });
    }
    // `:39251` — the chained defense zero (the port's override seam
    // — the dummy's defense is 0 by row anyway).
    npc.defense_override = Some(0);
    // `:39252-39255` — `if (Main.netMode == 1) { return; }`: a client
    // stops here, after the shuffle + defense zero and before the tile
    // gate, the target gate and the death.
    if env.net_mode == 1 {
        return out;
    }
    // `:39256-39262` — the tile gate.
    let mut flag98 = false;
    let num1276 = npc.ai[0] as i32;
    let num1277 = npc.ai[1] as i32;
    let tile_ok = env
        .world
        .tile(num1276, num1277)
        .is_some_and(|t| t.active() && t.kind == 378);
    if !tile_ok {
        flag98 = true;
    }
    // `:39263-39270` — the target gate + the re-check.
    if !flag98 {
        let (cx, cy) = npc.center();
        let invalid = |npc: &Npc| -> bool {
            if npc.target == 255 {
                return true;
            }
            // `NPC.cs:39263`/`:39266` — `target == 255 ||
            // Main.player[target].dead || Vector2.Distance(Center,
            // Main.player[target].Center) > 4800f`. `Main.player` is the
            // fixed 256-slot array of fresh `Player` objects (`Main.cs:1834`,
            // `:6986-6990`): a slot outside the live session `players` slice
            // is still a non-dead Player at the origin (`Player.cs` fresh
            // width 20 / height 42 → Center (10, 21)), so the gate reads it
            // as in reach, not as out of range (c1137).
            let (pcx, pcy, dead) = if npc.target >= 0
                && (npc.target as usize) < env.players.len()
            {
                let p = target_of(npc, env.players);
                let (pcx, pcy) = candidate_center(p);
                (pcx, pcy, p.dead)
            } else {
                // A fresh `new Player()` slot: `dead == false`, position (0, 0).
                (10.0, 21.0, false)
            };
            dead || sqrt_f32(cx - pcx, cy - pcy) > 4800.0
        };
        if invalid(npc) {
            // `TargetClosest(faceTarget: false)` (`:39265`).
            target_closest(npc, env.world, env.players, false, 92, env.ticker);
            if invalid(npc) {
                flag98 = true;
            }
        }
    }
    // `:39272-39281` — the death.
    if flag98 {
        npc.hp = 0;
        // `HitEffect()` (`:39274`) — for type 488 this is the
        // `localAI[0]/[1]` flash-timer write (`:83724-83736`), called
        // here with the default arguments (`hitDirection = 0`,
        // `dmg = 10.0`): `localAI[0] = clamp(10, 20, 120) = 20`,
        // `localAI[1] = 0`. No dust is drawn for this type.
        let dmg = 10.0_f32; // `HitEffect()`'s default argument
        let mut num_local = dmg as i32 as f32; // `localAI[0] = (int)dmg`
        if num_local < 20.0 {
            num_local = 20.0;
        }
        if num_local > 120.0 {
            num_local = 120.0;
        }
        npc.local_ai[0] = num_local;
        npc.local_ai[1] = 0.0; // `hitDirection` (the default argument)
        // `:39275` — `active = false`. The port's equivalent is the
        // `moon_despawn_kill` bypass: `hp = 0` never reaches the
        // checkDead suite (no death cue, loot, kill credit or
        // noSpawnCycle), and the `hp > 0` retain removes the slot.
        npc.moon_despawn_kill = true;
        out.died = true;
        out.deactivate_dummy = Some((num1276, num1277));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// A 488 NPC from the kind table — the single SetDefaults owner.
    fn dummy(x: f32, y: f32) -> Npc {
        Npc::new(NpcKind::TargetDummy, x, y, 1, 0.0)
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

    fn air() -> World {
        World::new("t".into(), 400, 300)
    }

    /// Plant the TargetDummy tile (378) at the site.
    fn with_dummy_tile(site: (i32, i32)) -> World {
        let mut w = air();
        if let Some(t) = w.tile_mut(site.0, site.1) {
            t.kind = 378;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        w
    }

    /// `NPC.cs:14630-14644` — the SetDefaults row lives on the kind table
    /// (the single owner; `SoundID.NPCHit15` `ID/SoundID.cs:190`,
    /// `NPCDeath2` `ID/SoundID.cs:280`; this module keeps no second copy).
    #[test]
    fn w4_d32_s92_the_defaults_row() {
        let kind = NpcKind::TargetDummy;
        assert_eq!(kind.size(), (18.0, 40.0));
        assert_eq!(kind.ai_style(), 92);
        assert_eq!(kind.max_hp(), 1000);
        assert_eq!(kind.hit_sound(), Some("NPC_Hit_15"), "SoundID.NPCHit15");
        assert_eq!(kind.death_sound(), Some("NPC_Killed_2"), "SoundID.NPCDeath2");
        assert!(Npc::new(kind, 0.0, 0.0, 1, 0.0).immortal);
    }

    /// `:39235-39249` — the shuffle: every tick draws Next(20); a 0
    /// roll draws the Next(15,18) variant; the oracle pins both.
    #[test]
    fn w4_d32_s92_the_shuffle_draws_the_gate_then_the_variant() {
        let w = with_dummy_tile((10, 10));
        let players = [cand(200.0, 100.0)];
        let mut rng = UnifiedRandom::new(92);
        let mut oracle = UnifiedRandom::new(92);
        let mut n = dummy(160.0, 120.0);
        n.ai[0] = 10.0;
        n.ai[1] = 10.0;
        n.target = 0;
        let mut e = Style92Env { world: &w, players: &players, ticker: 0, rng: &mut rng, net_mode: 0 };
        for _ in 0..60 {
            let out = style92_step(&mut n, &mut e);
            let gate = oracle.next_max(20);
            if gate == 0 {
                let v = oracle.next_range(15, 18);
                assert_eq!(out.hit_sound, Some((3, v)));
            } else {
                assert_eq!(out.hit_sound, None);
            }
            assert!(!out.died, "the planted dummy lives");
        }
        assert_eq!(rng.peek(), oracle.peek(), "the shuffle order");
    }

    /// `:39259-39262` + `:39272-39281` — a missing/wrong tile kills
    /// the dummy: hp 0 + the deactivate request at the site.
    #[test]
    fn w4_d32_s92_the_missing_tile_kills_and_deactivates() {
        let w = air(); // no tile at the site
        let players = [cand(200.0, 100.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut n = dummy(160.0, 120.0);
        n.ai[0] = 10.0;
        n.ai[1] = 10.0;
        n.target = 0;
        let mut e = Style92Env { world: &w, players: &players, ticker: 0, rng: &mut rng, net_mode: 0 };
        let out = style92_step(&mut n, &mut e);
        assert!(out.died);
        assert_eq!(n.hp, 0);
        // `:39275` — `active = false` is the `moon_despawn_kill` bypass.
        assert!(n.moon_despawn_kill, "the dummy dies without checkDead");
        // `HitEffect()` (`:83724-83736`) with the default arguments.
        assert_eq!((n.local_ai[0], n.local_ai[1]), (20.0, 0.0));
        assert_eq!(out.deactivate_dummy, Some((10, 10)));
    }

    /// `Entity.cs:50-55` — `Center` is `position + (float)width / 2f`
    /// (float division): odd extents keep the 0.5 px (c1136).
    #[test]
    fn w4_d32_s92_candidate_center_uses_float_half_extents() {
        let mut p = cand(10.0, 20.0);
        p.width = 21;
        p.height = 43;
        assert_eq!(candidate_center(&p), (20.5, 41.5));
    }

    /// `:39263-39270` — a target index past the session `players` slice
    /// still names a C# `Main.player[target]` slot: the fixed 256-slot
    /// array holds fresh non-dead Players at the origin (Center (10, 21)),
    /// within 4800 px of the dummy → the gate is FALSE: no retarget, the
    /// dummy lives (c1137).
    #[test]
    fn w4_d32_s92_out_of_slice_target_is_a_fresh_player_slot() {
        let w = with_dummy_tile((10, 10));
        let players = [cand(200.0, 100.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut n = dummy(160.0, 120.0);
        n.ai[0] = 10.0;
        n.ai[1] = 10.0;
        n.target = 7; // past the one-slot slice, not the 255 sentinel
        let mut e = Style92Env { world: &w, players: &players, ticker: 0, rng: &mut rng, net_mode: 0 };
        let out = style92_step(&mut n, &mut e);
        assert!(!out.died, "`:39263` — the absent slot is in reach: the dummy lives");
        assert_eq!(n.target, 7, "no TargetClosest: the gate never fired");
        assert_eq!(out.deactivate_dummy, None);

        // Even when the only live player is beyond the 4800 px reach, the
        // out-of-slice slot 7 is itself the gate's subject → still alive.
        let far = [cand(9000.0, 100.0)];
        let mut n2 = dummy(160.0, 120.0);
        n2.ai[0] = 10.0;
        n2.ai[1] = 10.0;
        n2.target = 7;
        let mut e2 = Style92Env { world: &w, players: &far, ticker: 0, rng: &mut rng, net_mode: 0 };
        let out2 = style92_step(&mut n2, &mut e2);
        assert!(!out2.died, "`:39263` — the fresh slot 7 is in reach, no retarget/death");
        assert_eq!(n2.target, 7);
        assert_eq!(out2.deactivate_dummy, None);
    }

    /// `:39252-39255` — `if (Main.netMode == 1) { return; }`: a client runs
    /// only the shuffle + defense zero and skips the tile/target gates and
    /// the death/deactivate.
    #[test]
    fn w4_d32_s92_client_net_mode_bails_before_the_gates() {
        let w = air(); // no tile at the site: a single-player dummy would die
        let players = [cand(200.0, 100.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut oracle = UnifiedRandom::new(7);
        let mut n = dummy(160.0, 120.0);
        n.ai[0] = 10.0;
        n.ai[1] = 10.0;
        n.target = 0;
        let mut e = Style92Env { world: &w, players: &players, ticker: 0, rng: &mut rng, net_mode: 1 };
        let out = style92_step(&mut n, &mut e);
        assert!(!out.died, "the client never runs the tile/target gate");
        assert_eq!(out.deactivate_dummy, None);
        assert_eq!(n.hp, NpcKind::TargetDummy.max_hp(), "hp untouched on the client");
        assert!(!n.moon_despawn_kill);
        assert_eq!(n.defense_override, Some(0), "`:39251` still ran");
        // The shuffle (`:39235-39249`) precedes the bail and still draws.
        let gate = oracle.next_max(20);
        if gate == 0 {
            let v = oracle.next_range(15, 18);
            assert_eq!(out.hit_sound, Some((3, v)));
        } else {
            assert_eq!(out.hit_sound, None);
        }
        assert_eq!(rng.peek(), oracle.peek(), "the shuffle still ran before the bail");
    }

    /// `:39263-39270` — the dead-player re-check: the retarget
    /// (faceTarget false) cannot save it → die.
    #[test]
    fn w4_d32_s92_the_dead_player_recheck_kills() {
        let w = with_dummy_tile((10, 10));
        let mut dead = cand(200.0, 100.0);
        dead.dead = true;
        let players = [dead];
        let mut rng = UnifiedRandom::new(7);
        let mut n = dummy(160.0, 120.0);
        n.ai[0] = 10.0;
        n.ai[1] = 10.0;
        n.target = 0;
        let mut e = Style92Env { world: &w, players: &players, ticker: 0, rng: &mut rng, net_mode: 0 };
        let out = style92_step(&mut n, &mut e);
        assert!(out.died, "the only player is dead");
        assert!(n.moon_despawn_kill, "the target-gate death also bypasses checkDead");
        assert_eq!(out.deactivate_dummy, Some((10, 10)));
    }

    /// `:39251` — the chained defense zero rides the override every
    /// tick; the planted dummy never moves.
    #[test]
    fn w4_d32_s92_the_defense_zero_and_the_planted_body() {
        let w = with_dummy_tile((10, 10));
        let players = [cand(200.0, 100.0)];
        let mut rng = UnifiedRandom::new(7);
        let mut n = dummy(160.0, 120.0);
        n.ai[0] = 10.0;
        n.ai[1] = 10.0;
        n.target = 0;
        let mut e = Style92Env { world: &w, players: &players, ticker: 0, rng: &mut rng, net_mode: 0 };
        let _ = style92_step(&mut n, &mut e);
        assert_eq!(n.defense_override, Some(0));
        assert_eq!((n.x, n.y, n.vx, n.vy), (160.0, 120.0, 0.0, 0.0));
    }
}
