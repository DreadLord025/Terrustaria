//! Plantera's hook-centroid leash anchor — `NPC.cs:32015-32034`.
//! S1-D-3-plantera-minions, RESCOPED per the Lead coordination note: the
//! three minion machines are ALREADY ported by sibling branches —
//!
//! - kind 263 PlanterasHook (aiStyle 52): `npc_ai_style52.rs`, commit
//!   61e1bd5c (`task/S1-D-3-aistyle52`) — `planteras_hook_step` over
//!   `&mut [Npc]` + a `type_of` closure (the Destroyer precedent).
//! - kind 264 PlanterasTentacle (aiStyle 53): `npc_ai_style53.rs`, commit
//!   89a9b808 (`task/S1-D-3-aistyle53`).
//! - kind 265 Spore (+261 FungiSpore, aiStyle 50): `npc_ai_style50.rs`,
//!   commit 613aac92 (`task/S1-D-3-aistyle50`).
//! - the boss core (kind 262, aiStyle 51): `npc_ai_plantera.rs`, commit
//!   ba8159fc (`task/S1-D-3-plantera-audit`) — its `step` takes
//!   `hook_anchor: (f32, f32)` and the sim currently passes Plantera's
//!   own centre (no hook kind exists yet).
//!
//! NONE of the four computes the centroid itself: the boss module only
//! RECEIVES the anchor. This module owns the missing computation — the
//! C# block that walks the NPC slots, takes the first three active
//! aiStyle-52 hooks, sums their centres in slot order and divides by the
//! count. It is the seam the boss module consumes at the merge union.
//!
//! Source (`NPC.cs:32015-32034`, inside the aiStyle-51 boss arm — the
//! arm starts at `NPC.cs:31989`):
//! ```csharp
//! int[] array2 = new int[3];            // :32015 — written, NEVER read
//! float num789 = 0f;                    // :32016 — the X sum
//! float num790 = 0f;                    // :32017 — the Y sum
//! int num791 = 0;                       // :32018 — the count
//! for (int num792 = 0; num792 < Main.maxNPCs; num792++)   // :32019
//!     if (Main.npc[num792].active && Main.npc[num792].aiStyle == 52)   // :32021
//!     {
//!         num789 += Main.npc[num792].Center.X;   // :32023
//!         num790 += Main.npc[num792].Center.Y;   // :32024
//!         array2[num791] = num792;      // :32025 — dead store
//!         num791++;                     // :32026
//!         if (num791 > 2) break;        // :32027-32030 — first three
//!     }
//! num789 /= (float)num791;              // :32033
//! num790 /= (float)num791;              // :32034
//! ```
//!
//! Faithful details:
//! - `aiStyle == 52` has exactly ONE member in the C# (`SetDefaults` case
//!   263, `NPC.cs:12436-12442`; `aiStyle = 52;` at `:12442`; id
//!   `ID/NPCID.cs:11597`), so the port filters on
//!   the vanilla type via the caller's `type_of` closure — the SAME
//!   convention `npc_ai_style52.rs` uses for its `:32407` same-type scan.
//! - `Center` is `Entity.Center` (`Entity.cs:50-55`, position + width/2f
//!   FLOAT division) — the port's `Npc::center()` (`npc.rs:2119-2122`).
//!   NOT the tentacle anchor's integer-width centre (`:32583-32585`).
//! - the sums are f32 accumulated in SLOT ORDER (`:32023-32024`), then
//!   divided by the count as f32 (`:32033-32034`) — the order is kept.
//! - `array2` is written at `:32025` and NEVER read anywhere in the arm
//!   (verified: the only two `array2` mentions in `:31989-32353` are the
//!   declaration and the store) — a dead store, not ported.
//! - NO RNG in this block.
//!
//! Documented deviations (ANALYSIS "The Plantera hook-centroid anchor"):
//! - `NPC.active` maps to the pool's `hp > 0` convention (the same
//!   reading `npc_ai_style52.rs` uses for the boss slot, `:32358-32363`);
//!   absent slots do not exist in the port's dense pool.
//! - zero hooks: the C# divides by a zero count → `(NaN, NaN)` (`:32033-32034`),
//!   and the boss leash then reads NaN (every comparison false, so the velocity
//!   is left untouched — the freeze). The port returns `None` from the
//!   centroid walk; the live caller (`update_plantera`) maps it to NaN,
//!   EXCEPT on the first tick (`localAI[0] == 0`), where the C# has just
//!   spawned the three hooks at `(int)Center.X, (int)Center.Y` before the
//!   loop (`NPC.cs:32008-32014`; `NewNPC` sets `Bottom`, `:81749`, and the
//!   40x40 box `:12440-12441` makes each hook's `Center` 20 px above the
//!   boss centre, `Entity.cs:128-131`) — the port's pre-pass runs before
//!   that spawn, so the live caller anchors that tick at `(cx, cy - 20.0)`
//!   (the int truncation of the spawn X/Y is not applied — sub-pixel only).
//!
//! MERGE UNION (four modules, no file overlap): the sim's kind-262 dispatch
//! passes `hook_centroid(..)` into `npc_ai_plantera::step`'s `hook_anchor`
//! parameter via `Npc::plantera_hook_anchor`; `update_plantera` supplies the
//! first-tick `(cx, cy - 20.0)` / NaN fallback. No edit to
//! any of the four sibling modules was needed — this module is new.
//!
//! WIRED at the merge union (S1-D-3-plantera-minions): the sim's pre-pass
//! (`world_sim/npcs.rs`, before the tick closure) computes
//! `hook_centroid(&app.npcs, type_of)` per live Plantera and writes
//! `Npc::plantera_hook_anchor`; `update_plantera` consumes it with the
//! first-tick `(cx, cy - 20.0)` / NaN fallback. S1-D-3-wire-plantera-minions landed the hook
//! kind (263) and fixed the pre-pass's `type_of` to read `cs_id` (the
//! VANILLA type — `to_u16` is the protocol id 154 (gate-reassigned), which never matched
//! 263): the centroid is live whenever a hook lives.

use crate::npc::Npc;

/// `NPCID.PlanterasHook` (`ID/NPCID.cs:11597`) — the ONLY aiStyle-52
/// member (`NPC.cs:12436-12442`, `aiStyle = 52;` at `:12442`), the type
/// the centroid filters on.
pub const PLANTERAS_HOOK: i32 = 263;

/// The hook-centroid anchor — `NPC.cs:32015-32034`. Walk the pool in
/// SLOT ORDER, take the first three live aiStyle-52 hooks (the caller's
/// `type_of` resolves the vanilla type; `hp > 0` is the port's `active`),
/// sum their `Npc::center()`s as f32 in order and divide by the count.
/// `None` when no hook lives (the C#'s zero-count NaN; the live caller
/// maps it to NaN — see the module doc).
pub fn hook_centroid(npcs: &[Npc], type_of: impl Fn(&Npc) -> i32) -> Option<(f32, f32)> {
    let mut sum_x = 0.0f32; // num789 (`:32016`)
    let mut sum_y = 0.0f32; // num790 (`:32017`)
    let mut count = 0i32; // num791 (`:32018`)
    for n in npcs {
        // `:32021` — active && aiStyle == 52 (the one-member family).
        if n.hp > 0 && type_of(n) == PLANTERAS_HOOK {
            let (cx, cy) = n.center(); // `Entity.Center` (`Entity.cs:50-55`)
            sum_x += cx; // `:32023`
            sum_y += cy; // `:32024`
            count += 1; // `:32026` (`array2`'s `:32025` store is dead)
            if count > 2 {
                break; // `:32027-32030` — the first three only
            }
        }
    }
    if count == 0 {
        return None; // the C# NaN (`:32033-32034` ÷ 0) — documented
    }
    Some((sum_x / count as f32, sum_y / count as f32)) // `:32033-32034`
}

// ---- witness tests (WRITTEN, NOT RUN — code-only mode, no compiler) ----
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// The `type_of` stand-in mapping (the `npc_ai_style52.rs` test
    /// convention): BurningSphere plays the hook (263), Plantera the
    /// boss (262); every other kind reads 0.
    fn type_of(n: &Npc) -> i32 {
        match n.kind {
            NpcKind::BurningSphere => PLANTERAS_HOOK,
            NpcKind::Plantera => 262,
            _ => 0,
        }
    }

    fn hook(x: f32, y: f32) -> Npc {
        Npc::new(NpcKind::BurningSphere, x, y, 1, 0.0)
    }

    fn boss(x: f32, y: f32) -> Npc {
        Npc::new(NpcKind::Plantera, x, y, 1, 0.0)
    }

    /// `NPC.cs:32021` + `:32033-32034` — an empty pool (or no hook) is
    /// the zero-count case: `None` from the walk, which the caller maps
    /// to the C#'s NaN pair (`÷ 0`).
    #[test]
    fn s1_d_3_minions_the_centroid_is_none_without_hooks() {
        assert_eq!(hook_centroid(&[], type_of), None);
        let b = boss(100.0, 200.0);
        assert_eq!(hook_centroid(&[b.clone()], type_of), None);
        let (ax, ay) = hook_centroid(&[b.clone()], type_of).unwrap_or((f32::NAN, f32::NAN));
        assert!(ax.is_nan() && ay.is_nan(), "the C# zero-count NaN pair");
        // A dead hook (hp = 0, the port's `active` reading) never rides.
        let mut dead = hook(10.0, 20.0);
        dead.hp = 0;
        assert_eq!(hook_centroid(&[dead], type_of), None);
    }

    /// `NPC.cs:32023-32024` + `:32033-32034` — one hook: the centroid
    /// IS its centre (the f32 sum of one divided by 1).
    #[test]
    fn s1_d_3_minions_one_hook_anchors_at_its_own_centre() {
        let h = hook(100.0, 200.0);
        assert_eq!(hook_centroid(&[h.clone()], type_of), Some(h.center()));
        assert_eq!(
            hook_centroid(&[h.clone()], type_of).unwrap_or((f32::NAN, f32::NAN)),
            h.center()
        );
    }

    /// `NPC.cs:32019-32034` — three hooks: the slot-order f32 average;
    /// the boss slot in the pool never rides the sum (type 262 ≠ 263).
    #[test]
    fn s1_d_3_minions_three_hooks_average_in_slot_order() {
        let a = hook(0.0, 0.0);
        let b = hook(30.0, 60.0);
        let c = hook(60.0, 120.0);
        let boss_npc = boss(9000.0, 9000.0);
        let pool = [a.clone(), boss_npc, b.clone(), c.clone()];
        let (ax, ay) = a.center();
        let (bx, by) = b.center();
        let (cx, cy) = c.center();
        assert_eq!(
            hook_centroid(&pool, type_of),
            Some(((ax + bx + cx) / 3.0, (ay + by + cy) / 3.0))
        );
    }

    /// `NPC.cs:32027-32030` — the `num791 > 2` break: a FOURTH hook
    /// never rides the sum, even when it sits later in the pool.
    #[test]
    fn s1_d_3_minions_the_centroid_caps_at_the_first_three() {
        let a = hook(0.0, 0.0);
        let b = hook(30.0, 60.0);
        let c = hook(60.0, 120.0);
        let d = hook(9000.0, 9000.0);
        let (ax, ay) = a.center();
        let (bx, by) = b.center();
        let (cx, cy) = c.center();
        assert_eq!(
            hook_centroid(&[a.clone(), b.clone(), c.clone(), d.clone()], type_of),
            Some(((ax + bx + cx) / 3.0, (ay + by + cy) / 3.0))
        );
        // Slot order matters: the first three in the pool win, not the
        // three nearest the boss.
        let e = hook(-9000.0, -9000.0);
        let (ex, ey) = e.center();
        assert_eq!(
            hook_centroid(&[e, b, c, d], type_of),
            Some(((ex + bx + cx) / 3.0, (ey + by + cy) / 3.0))
        );
    }

    /// `NPC.cs:32021` — inactive hooks are skipped but do NOT consume a
    /// cap slot: a dead hook between live ones leaves the later live
    /// hook eligible.
    #[test]
    fn s1_d_3_minions_dead_hooks_skip_without_consuming_the_cap() {
        let a = hook(0.0, 0.0);
        let mut dead = hook(500.0, 500.0);
        dead.hp = 0;
        let b = hook(30.0, 60.0);
        let c = hook(60.0, 120.0);
        let d = hook(9000.0, 9000.0);
        let (ax, ay) = a.center();
        let (bx, by) = b.center();
        let (cx, cy) = c.center();
        // a, b, c are the first three LIVE hooks; d is the fourth.
        assert_eq!(
            hook_centroid(&[a, dead, b, c, d], type_of),
            Some(((ax + bx + cx) / 3.0, (ay + by + cy) / 3.0))
        );
    }
}
