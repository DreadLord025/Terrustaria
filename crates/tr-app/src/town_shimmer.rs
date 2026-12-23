//! The town NPC's shimmer emergence — the RNG-free decision core (W4-f30,
//! progression 43 NEW_DIGS). RETIRED witness mirror: the live state-25
//! driver is `npc_ai_town::town_shimmer_state25`, called through
//! `npc_ai_town::town_shimmer_step` from `world_sim/npcs.rs:14387`, and
//! `npc_ai_town.rs` carries the equivalent witnesses (`w4_f47_state25_*`,
//! `f257_c1146_*`, `f257_c1147_*`). This module is no longer declared in
//! `main.rs` (it is not compiled into the binary); it stays only as the
//! f30_* witness record.
//!
//! `NPC.AI_007_TownEntities`' state 25 (`NPC.cs:53800-53890`): the shimmer-
//! dunk transform. The live copy carries the full machine (the transparency
//! ramp, the hue light / 309 dust / particle visuals with their in-arm RNG
//! draws, the four-scan `TeleportToLandingSpot`). THIS module keeps a
//! standalone pure fn for the RNG-free decisions (the ai[2] hold, the climb,
//! the transparency decay, the completion variant flip + the 43 notify) so
//! that semantics stays unit-tested without a world.
//!
//! The split (docs/ANALYSIS.md "The town shimmer transform (W4-f30)"):
//! f47 owns the live visual/teleport machine and its inline state-25 arm;
//! f30 owns this detached decision core. If it is ever wired, the caller runs
//! `town_shimmer_step` for the state writes + the 43 notify and f47's
//! `shimmer_fx` seam for the visuals. The shimmer TRIGGER (the buff-353
//! transparency ramp crossing 0.9 → `GetShimmered`'s town-set arm sets
//! state 25, `NPC.cs:92838-92851`, `shimmerTransparency = 0.89f` at
//! `:92845`) is f47's `drain_shimmer_transforms`.
//!
//! Deferred halves (cited): the `TargetClosest`/`GetTargetData` read
//! (`:53862-53863` — the `Math.Sign` result at `:53870` is DISCARDED, no
//! direction write), the `NetMessage.SendData(56)` variation relay (`:53878`),
//! the `Teleport(position, 12)` effect (`:53879` — the position is UNCHANGED,
//! the C# teleports to where it already stands; the teleportTime latch is the
//! visual seam), and the `ShimmerTownNPC` particle broadcast (`:53880-53883`).
//!
//! Dead by design: the module is kept only for its witnesses, so the unused
//! item lints are silenced here rather than at the wiring.
#![allow(dead_code)]

use crate::npc::Npc;

/// One state-25 tick's outcome: whether the completion fired this tick and
/// whether the flipped variation is the shimmer variant (1) — the caller
/// fires progression 43 (`NPC.cs:53884-53887`) on `completed && variation 1`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TownShimmerOutcome {
    /// The completion arm ran (`ai[1] >= 75 && shimmerTransparency <= 0`,
    /// `NPC.cs:53864`): the ai/localAI zeroed, the (0,-4) kick, the variant
    /// flipped.
    pub completed: bool,
    /// `townNpcVariationIndex` after the flip (`:53877`) — 1 the shimmer
    /// variant, 0 the default. The 43 notify gates on `== 1`.
    pub variation_index: i32,
}

/// `NPC.AI_007_TownEntities`' state-25 decision core (`NPC.cs:53800-53890`),
/// RNG-free: the `dontTakeDamage` latch, the `ai[1]==0` vx zero + wet-flag
/// clear, the entry landing-spot seam (the caller reports whether the hop was
/// far), the `ai[2]` teleport hold, the `ai[1]` climb, the ≥30 transparency
/// decay (1/60 per tick, pinned while wet) + the (0, -4·t) rise, and the
/// ≥75 && t≤0 completion (the ai/localAI zero, the (0,-4) kick, the variant
/// flip). The landing scan itself and the visuals (the hue light / dust /
/// particles) are the caller's seam — this core writes only the NPC state.
///
/// `wet` is the FRESH `Collision.WetCollision` probe (`:53831`) — the caller
/// supplies it (the live port's `npc_ai_slime::wet_collision`); it is NOT the
/// cached `Npc::wet` swimmer flag, which the state-25 arm clears below.
/// `net_mode` gates the client entry return (`:53811-53814`: `ai[1] == 0 &&
/// netMode == 1` stops before the landing seam) and the completion
/// (`:53864`'s `Main.netMode != 1`); the client (1) never completes.
///
/// `landing_hop_far` is the caller's `TeleportToLandingSpot` result: true when
/// the scan found a spot whose move is ≥ 560 px (`:56208-56209`), which arms
/// the 30-tick `ai[2]` send hold (`:56211`). The scan (a world query) and the
/// position move (`:56200-56206`) stay the caller's seam.
///
/// Returns the outcome; the caller fires 43 on `completed && variation_index
/// == 1` and runs the visual seam. The C# RETURNS from the whole
/// AI_007 arm after state 25 (`:53889-53890`) — the caller must not fall through.
pub fn town_shimmer_step(
    npc: &mut Npc,
    wet: bool,
    net_mode: i32,
    landing_hop_far: bool,
) -> TownShimmerOutcome {
    let mut out = TownShimmerOutcome::default();
    // `:53802` — dontTakeDamage = true every state-25 tick.
    npc.dont_take_damage = true;
    // `:53803-53806` — ai[1]==0 zeroes vx.
    if npc.ai[1] == 0.0 {
        npc.vx = 0.0;
    }
    // `:53807-53810` — the four wet flags clear (C# order: shimmerWet, wet,
    // lavaWet, honeyWet). The `wet` argument is the fresh probe above, not
    // these cached flags.
    npc.shimmer_wet = false;
    npc.wet = false;
    npc.lava_wet = false;
    npc.honey_wet = false;
    // `:53811-53814` — the client-only entry return: a client at ai[1]==0
    // stops here, before the landing-spot call, the ai[2] hold and the
    // climb (the wet flags above are the only writes on this arm).
    if npc.ai[1] == 0.0 && net_mode == 1 {
        return out;
    }
    // `:53815-53818` — the landing-spot seam: on the entry tick the caller's
    // `TeleportToLandingSpot` has moved `position` and armed ai[2] = 30 when
    // the hop was ≥ 560 px (`:56200-56220`); apply that here so the hold
    // starts on the entry tick (C# runs it before the ai[2] arm).
    if npc.ai[1] == 0.0 && npc.ai[2] < 1.0 && landing_hop_far {
        npc.ai[2] = 30.0; // `:56211` — the 30f send hold
    }
    // `:53819-53827` — the ai[2] teleport hold: the countdown decrements,
    // at zero ai[1] arms 1, and the arm RETURNS (no climb, no visuals).
    if npc.ai[2] > 0.0 {
        npc.ai[2] -= 1.0;
        if npc.ai[2] <= 0.0 {
            npc.ai[1] = 1.0; // `:53824`
        }
        return out; // `:53826`
    }
    // `:53828` — the climb.
    npc.ai[1] += 1.0;
    // `:53829-53840` — at ≥30 the transparency decays 1/60 per tick UNLESS
    // wet (the fresh probe pins the climb at 30); velocity (0, -4·t).
    if npc.ai[1] >= 30.0 {
        if !wet {
            npc.shimmer_transparency = (npc.shimmer_transparency - 1.0 / 60.0).clamp(0.0, 1.0);
        } else {
            npc.ai[1] = 30.0; // `:53837`
        }
        npc.vx = 0.0;
        npc.vy = -4.0 * npc.shimmer_transparency; // `:53839`
    }
    // `:53841-53861` — the hue light + the 309 dust + the 1/15 particle
    // triple: f47's `shimmer_fx` seam (the draws spend rng) — cited here.
    // `:53862-53863` — TargetClosest + GetTargetData: the Math.Sign result
    // at `:53870` is DISCARDED (no direction write) — cited, no state effect.
    // `:53864-53888` — the completion: ai[1] ≥ 75 && t ≤ 0 (netMode != 1).
    if npc.ai[1] >= 75.0 && npc.shimmer_transparency <= 0.0 && net_mode != 1 {
        // `:53866-53869` — the ai zeroes.
        npc.ai = [0.0; 4];
        // `:53871` — the (0,-4) kick.
        npc.vx = 0.0;
        npc.vy = -4.0;
        // `:53872-53875` — the localAI zeroes.
        npc.local_ai = [0.0; 4];
        // `:53876` — netUpdate.
        npc.net_update = true;
        // `:53877` — the variant flip: 0 → 1, 1 → 0.
        npc.variation_index = if npc.variation_index != 1 { 1 } else { 0 };
        out.completed = true;
        out.variation_index = npc.variation_index;
        // `:53878` — SendData(56): the variation relay (the wiring's net seam).
        // `:53879` — Teleport(position, 12): the position UNCHANGED (the C#
        // teleports to where it already stands); the effect is f47's seam.
        // `:53880-53883` — the ShimmerTownNPC particle: f47's seam.
        // `:53884-53887` — progression 43 when the flip lands on 1: the
        // caller fires it off `out` (the core cannot borrow the achievements).
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// A Dryad mid-emergence: state 25, the transparency at the 0.89 the
    /// `GetShimmered` town-set arm sets (`NPC.cs:92845`).
    fn emerging() -> Npc {
        let mut n = Npc::new(NpcKind::Dryad, 100.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 25.0;
        n.shimmer_transparency = 0.89;
        n
    }

    /// `NPC.cs:53819-53827` — the ai[2] hold: the countdown decrements, at
    /// zero ai[1] arms 1, and the arm returns before the climb.
    #[test]
    fn f30_the_ai2_hold_returns_before_the_climb() {
        let mut n = emerging();
        n.ai[1] = 0.0;
        n.ai[2] = 2.0;
        let out = town_shimmer_step(&mut n, false, 0, false);
        assert_eq!(n.ai[2], 1.0);
        assert_eq!(n.ai[1], 0.0, "the hold returns before the climb");
        assert!(!out.completed);
        assert!(n.dont_take_damage, ":53802");
        // The hold's last tick arms ai[1] = 1.
        let out = town_shimmer_step(&mut n, false, 0, false);
        assert_eq!(n.ai[2], 0.0);
        assert_eq!(n.ai[1], 1.0);
        assert!(!out.completed);
    }

    /// `NPC.cs:53815-53818` + `:56200-56220` — the entry landing-spot seam:
    /// the C# runs `TeleportToLandingSpot` on the entry tick (ai[1]==0 &&
    /// ai[2]<1) and a hop ≥ 560 px arms ai[2] = 30, so the SAME tick already
    /// decrements the hold to 29 and returns; a near hop leaves ai[2] at 0 and
    /// the climb starts.
    #[test]
    fn f30_the_landing_seam_arms_the_entry_hold() {
        // A far hop: the caller's scan reported ≥ 560 px.
        let mut n = emerging();
        n.ai[1] = 0.0;
        n.ai[2] = 0.0;
        let out = town_shimmer_step(&mut n, false, 0, true);
        assert_eq!(n.ai[2], 29.0, "the 30-tick hold armed, then its tick ran");
        assert_eq!(n.ai[1], 0.0, "the hold returns before the climb");
        assert!(!out.completed);
        // The next tick keeps decrementing; the seam does not re-arm because
        // ai[2] is no longer < 1.
        let out = town_shimmer_step(&mut n, false, 0, true);
        assert_eq!(n.ai[2], 28.0);
        assert_eq!(n.ai[1], 0.0);
        assert!(!out.completed);
        // A near hop (or no spot): ai[2] stays 0 and the climb starts.
        let mut n2 = emerging();
        n2.ai[1] = 0.0;
        n2.ai[2] = 0.0;
        let out = town_shimmer_step(&mut n2, false, 0, false);
        assert_eq!(n2.ai[2], 0.0, "no far hop → no hold");
        assert_eq!(n2.ai[1], 1.0, "the climb starts on the entry tick");
        assert!(!out.completed);
    }

    /// `NPC.cs:53828-53840` — the climb + the ≥30 transparency decay (1/60
    /// per tick) + the (0, -4·t) rise; the wet probe pins the climb at 30.
    #[test]
    fn f30_the_climb_decays_the_transparency_and_rises() {
        let mut n = emerging();
        n.ai[1] = 29.0;
        n.ai[2] = 0.0;
        let out = town_shimmer_step(&mut n, false, 0, false);
        assert_eq!(n.ai[1], 30.0);
        assert!((n.shimmer_transparency - (0.89 - 1.0 / 60.0)).abs() < 1e-6);
        assert!((n.vy - (-4.0 * n.shimmer_transparency)).abs() < 1e-6);
        assert_eq!(n.vx, 0.0);
        assert!(!out.completed);
        // The wet probe pins the climb at 30 (no decay).
        let mut n2 = emerging();
        n2.ai[1] = 40.0;
        n2.shimmer_transparency = 0.5;
        let out = town_shimmer_step(&mut n2, true, 0, false);
        assert_eq!(n2.ai[1], 30.0, "the wet probe pins the climb");
        assert_eq!(n2.shimmer_transparency, 0.5, "no decay while wet");
        assert!(!out.completed);
    }

    /// `NPC.cs:53864-53888` — the completion: ai[1] ≥ 75 && t ≤ 0 zeroes the
    /// ai/localAI, kicks (0,-4), flips the variation 0 → 1 and credits 43.
    #[test]
    fn f30_the_completion_flips_the_variant_and_credits_43() {
        let mut n = emerging();
        n.ai[1] = 74.0;
        n.shimmer_transparency = 0.0;
        n.variation_index = 0;
        let out = town_shimmer_step(&mut n, false, 0, false);
        // The climb reaches 75, the completion fires.
        assert!(out.completed);
        assert_eq!(out.variation_index, 1, "0 → 1, the shimmer variant");
        assert_eq!(n.ai, [0.0; 4], "the completion zeroes the ai");
        assert_eq!(n.local_ai, [0.0; 4]);
        assert_eq!(n.vx, 0.0);
        assert_eq!(n.vy, -4.0, "the (0,-4) kick");
        assert!(n.net_update);
        assert_eq!(n.variation_index, 1);
        // The 43 gate: completed && variation 1.
        assert!(out.completed && out.variation_index == 1, "43 fires");
        // A second completion (1 → 0) does NOT credit 43.
        let mut n2 = emerging();
        n2.ai[1] = 74.0;
        n2.shimmer_transparency = 0.0;
        n2.variation_index = 1;
        let out2 = town_shimmer_step(&mut n2, false, 0, false);
        assert!(out2.completed);
        assert_eq!(out2.variation_index, 0, "1 → 0, the default");
        assert!(!(out2.completed && out2.variation_index == 1), "43 refuses");
    }

    /// `NPC.cs:53811-53814` — the client-only entry return: with netMode 1
    /// and ai[1]==0 the arm returns after the wet-flag clears, before the
    /// landing seam (no ai[2] arm), the hold, the climb and the completion.
    #[test]
    fn f30_the_client_entry_returns_before_the_landing_seam() {
        let mut n = emerging();
        n.ai[1] = 0.0;
        n.ai[2] = 0.0;
        n.wet = true;
        n.shimmer_wet = true;
        let out = town_shimmer_step(&mut n, false, 1, true);
        assert!(!out.completed);
        assert_eq!(n.ai[2], 0.0, "the landing seam is skipped on the client");
        assert_eq!(n.ai[1], 0.0, "no climb on the client entry tick");
        assert_eq!(n.shimmer_transparency, 0.89, "no transparency decay");
        assert!(n.dont_take_damage, ":53802 runs before the return");
        assert!(!n.wet && !n.shimmer_wet, ":53807-53810 precede the return");
        // The host (netMode 0) runs the landing seam on the same state.
        let mut host = emerging();
        host.ai[1] = 0.0;
        host.ai[2] = 0.0;
        let out = town_shimmer_step(&mut host, false, 0, true);
        assert!(!out.completed);
        assert_eq!(host.ai[2], 29.0, "the host arms and ticks the hold");
        assert_eq!(host.ai[1], 0.0);
    }

    /// `NPC.cs:53864` — the client (netMode 1) never completes; the
    /// transparency stays put and the climb keeps going.
    #[test]
    fn f30_the_client_never_completes() {
        let mut n = emerging();
        n.ai[1] = 80.0;
        n.shimmer_transparency = 0.0;
        n.variation_index = 0;
        let out = town_shimmer_step(&mut n, false, 1, false);
        assert!(!out.completed, "netMode 1 refuses the completion");
        assert_eq!(n.variation_index, 0, "no flip on the client");
        assert_eq!(n.ai[0], 25.0, "the state holds");
    }

    /// `NPC.cs:53864` — the completion needs BOTH ai[1] ≥ 75 AND t ≤ 0; a
    /// high climb with transparency left does not complete.
    #[test]
    fn f30_the_completion_needs_both_gates() {
        let mut n = emerging();
        n.ai[1] = 80.0;
        n.shimmer_transparency = 0.1; // still fading
        let out = town_shimmer_step(&mut n, false, 0, false);
        assert!(!out.completed, "t > 0 refuses");
        assert_eq!(n.ai[0], 25.0);
        // ai[1] < 75 with t == 0 also refuses.
        let mut n2 = emerging();
        n2.ai[1] = 50.0;
        n2.shimmer_transparency = 0.0;
        let out2 = town_shimmer_step(&mut n2, false, 0, false);
        assert!(!out2.completed, "ai[1] < 75 refuses");
    }
}
