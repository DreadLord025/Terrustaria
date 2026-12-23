//! Test-only census (`#[cfg(test)] mod buff_effects_potions_sets;` in
//! `main.rs`): the potion/armor-set tier arms are the duplicate
//! `buff_effects_orbs.rs` / `buff_effects_boosters.rs` implementations
//! already routed live from `buff_frame_wiring.rs:39-47`
//! (`Player.cs:10393-10536`). The module compiles only for its tests so
//! `anchors.txt:1105/1766` keep resolving.
//!
//! S1-E-7 wave C second block (W4-c17) — the MANA-POTION / ARMOR-SET tier arms
//! of `Player.UpdateBuffs` (`Player.cs:10393-10536`): 94 Mana Sickness,
//! 396 Mana Heat, 95-97 Beetle Endurance, 170-172 Solar Shield, 98-100 Beetle
//! Might, 176-178 Nebula Mana, 173-175 Nebula Life, 179-181 Nebula Damage
//! (20 ids; the Nebula downgrade helper `UpdateBuffs_NebulaBuffs`
//! `Player.cs:12145-12155` rides along).
//!
//! Disjoint-wave design (c16 owns `:9989-10123`, c18 `:10561-11047`; the
//! claim + census live in `docs/research/28c-wave-c-claim.md`): the simple
//! arms (94, 396) fold into a `PotionSetEffects` accumulator via
//! `apply_potion_set_effect_arm`, the wave-B `buff_effects.rs` seam pattern.
//! The set-tier arms read AND write the whole buff bar (their lower-tier
//! `DelBuff` walks scan every slot, the Nebula downgrade rewrites
//! `buffType[b]`/`buffTime[b]`), so they ride the slot-ordered
//! `update_potion_set_buff_arms` driver over `&mut BuffSlots` + the
//! accumulator, mirroring the C# `for j` loop with the `DelBuff(j); j--`
//! rescan (`Player.cs:9940`) via the next-index contract of
//! `buff_effects_orbs.rs` (a keep is `j + 1`, one delete `j`, the
//! double-delete quirk `j - 1`).
//! Wiring into the live tick is the merge step, NOT this wave: the caller
//! copies `latest_mana_potion_*` into the context, runs the driver after the
//! timer tick (`buffs.rs::update_buffs_tick` — the driver does NOT decrement
//! again), then folds the accumulator onto the live fields (`mana_heat +=`,
//! the stat adds `+=`, the level/orb/shield fields `=` — `ResetEffects`
//! zeroes them every frame, `Player.cs:18602-18606`/`:18856`).
//!
//! Buff 94's live half already runs through `potions::apply_mana_sickness_arm`
//! (`player.rs:17177`, the `:10393-10402` arm); this table MIRRORS it for the merged scan and must not
//! be wired twice. The `DebugOptions.ManaPotionDelay` mirror (`:10395-10398`)
//! is constants-off (false retail static), same as the potions module.
//!
//! RNG census of `:10393-10536` + `:12145-12155`: ZERO draws. No `Main.rand`
//! / `rand.Next` in any arm; the Nebula downgrade is deterministic timer
//! arithmetic (`buffTime == 2 && level > 1` → level−1, buff id−1, time 480).

use crate::buffs::{BuffSlots, MAX_BUFFS};
use crate::potions::MANA_SICK_TIME;

/// The per-tick context the simple arms read besides `buffType`/`buffTime`:
/// the `TryApplyManaHeat` pair (`Player.cs:52666-52674`, written by the
/// mana-star pickup lane `:35406`/`:35424`, live in
/// `player.rs::try_apply_mana_heat`).
#[derive(Clone, Copy, Debug, Default)]
pub struct PotionEffectContext {
    /// `latestManaPotionDamageBonus` (`Player.cs:968`).
    pub latest_mana_potion_damage_bonus: f32,
    /// `latestManaPotionDuration` (`Player.cs:970`) — the 396 arm floors a
    /// zero to 1 IN THE PLAYER FIELD (`:10406-10409`); the accumulator
    /// records the write as `mana_potion_duration_floored`.
    pub latest_mana_potion_duration: f32,
}

/// The armor-set flags the tier arms gate on: `Player.Update` clears them
/// after `UpdateBuffs` (`Player.cs:25799-25801`), then `UpdateEquips` ->
/// `UpdateArmorSets` (`:25814`/`:25866`) rebuild them for the next tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct SetBonusFlags {
    /// `beetleDefense` — the Beetle Shell set (`Player.cs:16603`).
    pub beetle_defense: bool,
    /// `beetleOffense` — the Beetle Scale Mail set (`Player.cs:16634`).
    pub beetle_offense: bool,
    /// `setSolar` — the Solar Flare set (`Player.cs:16470`).
    pub set_solar: bool,
}

/// One tick's accumulated writes of the block. Stat fields are ADDED per
/// slot exactly like the C# chain; the level/orb/shield fields are sequential
/// read-write state (the C# `Player` fields, zeroed by `ResetEffects` every
/// frame — `beetleOrbs`/`beetleBuff` `:18602-18603`, `solarShields` `:18606`,
/// the nebula levels `:18856`), so the accumulator starts at 0 each tick and
/// the wiring copies the finals onto the live fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PotionSetEffects {
    // 94 Mana Sickness (`Player.cs:10393-10402`) — overwrite, LAST live slot
    // wins (the `potions::apply_mana_sickness_arm` mirror).
    pub mana_sick: bool,
    pub mana_sick_reduction: f32,
    // 396 Mana Heat (`:10403-10416`) — `manaHeat += num6` per slot ON TOP of
    // the reset 1.0 (`:18694`); the wiring ADDS this to the live field.
    pub mana_heat: f32,
    /// The `latestManaPotionDuration == 0f → 1f` write (`:10406-10409`).
    pub mana_potion_duration_floored: bool,
    // The set-tier state (`:10417-10536`).
    pub beetle_orbs: i32,   // `beetleOrbs` (`:10440`/`:10505`)
    pub beetle_buff: bool,  // `beetleBuff` (`:10449`/`:10516`)
    pub solar_shields: i32, // `solarShields` (`:10475`)
    pub nebula_level_mana: i32,   // `nebulaLevelMana` (`:10521`)
    pub nebula_level_life: i32,   // `nebulaLevelLife` (`:10525`)
    pub nebula_level_damage: i32, // `nebulaLevelDamage` (`:10530`)
    // Stat adds (per-slot, summed like the C# chain).
    pub melee_damage: f32,  // 98-100 `:10506`, 179-181 `:10532`
    pub melee_speed: f32,   // 98-100 `:10507` (live `melee_speed_bonus`)
    pub ranged_damage: f32, // 179-181 `:10533`
    pub magic_damage: f32,  // 179-181 `:10534`
    pub minion_damage: f32, // 179-181 `:10535`
    pub life_regen: i32,    // 173-175 `:10526` `lifeRegen += 6 * level`
}

/// The simple arms of the block (`Player.cs:10393-10416`): 94 and 396.
/// Returns `true` when the id is handled, `false` otherwise — the wave-B
/// dispatch shape. The set-tier range heads ride the slot-ordered driver
/// below (they touch `BuffSlots`).
pub fn apply_potion_set_effect_arm(
    e: &mut PotionSetEffects,
    buff_type: i32,
    buff_time: i32,
    ctx: &PotionEffectContext,
) -> bool {
    match buff_type {
        94 => {
            // `:10393-10402` — the DebugOptions.ManaPotionDelay mirror is
            // constants-off; the reduction overwrites (last slot wins).
            e.mana_sick = true; // `:10400`
            e.mana_sick_reduction =
                0.25f32 * (buff_time as f32 / MANA_SICK_TIME as f32); // `:10399-10401`
        }
        396 => {
            // `:10403-10416` — Mana Heat: bonus × remaining-time fraction,
            // added per slot. The zero-duration floor writes the PLAYER
            // field; the accumulator records it for the wiring.
            let mut num6 = ctx.latest_mana_potion_damage_bonus; // `:10405`
            let duration = if ctx.latest_mana_potion_duration == 0.0 {
                e.mana_potion_duration_floored = true; // `:10406-10409`
                1.0
            } else {
                ctx.latest_mana_potion_duration
            };
            let num7 = buff_time as f32 / duration; // `:10410`
            num6 *= num7; // `:10411-10414` — the `0f == 0f` branch, always taken
            e.mana_heat += num6; // `:10415`
        }
        _ => return false,
    }
    true
}

/// The slot-ordered driver over the block's ids — the C# `for j` chain
/// (`Player.cs:9940`) restricted to `:10393-10536`. The caller runs the timer
/// tick FIRST (`buffs.rs::update_buffs_tick`, the `:9946-9949` decrement);
/// this driver does NOT decrement. C#'s skip (`:9942-9945`) runs BEFORE that
/// decrement, so a slot that reached 0 this tick (`1 -> 0`) still runs its
/// arm, while a slot dead at loop entry is marked `-1` by
/// `update_buffs_tick`: the post-tick gate is therefore `buff_time < 0`.
///
/// Every arm returns the caller's NEXT slot index — the C# local `j` after
/// the arm plus the `for` loop's `j++` — the same next-index contract as
/// `buff_effects_orbs.rs`: a plain keep is `j + 1`, a single
/// `DelBuff(j); j--` (the downgrade branch `:10425-10426` or the
/// set-flag-off tail `:10444-10445`) resumes at `j`, and the DOUBLE delete
/// (both branches firing on one slot, `:10425-10426`/`:10444-10445`) resumes at `j - 1`
/// because C# decremented twice (`jj -= 1` in each; the two families share
/// `beetleOrbs`, so a kept Might slot can seed the Endurance downgrade with
/// the defense flag off). The caller clamps to `>= 0`: a slot at index 0
/// taking both deletes would drive C# `j` to `-1` and `DelBuff(-1)` throws
/// `IndexOutOfRangeException`; the port guards that delete — the same
/// documented deviation as `buff_effects_orbs.rs::orb_unset_tail`. That crash
/// path is unreachable in retail play: at `j == 0` the per-frame reset leaves
/// the counters at 0, so no downgrade fires before the tail.
///
/// The lower-tier walk (`:10430-10437` / `:10465-10472` / `:10495-10502`)
/// includes the CURRENT slot `j` in its range; it does no outer `j--`, so the
/// arm returns `j + 1` and the outer loop SKIPS the buff compacted into slot
/// `j` for this tick — the C# quirk, reproduced.
pub fn update_potion_set_buff_arms(
    slots: &mut BuffSlots,
    e: &mut PotionSetEffects,
    ctx: &PotionEffectContext,
    sets: &SetBonusFlags,
) {
    let mut j = 0usize;
    while j < MAX_BUFFS {
        let buff = slots.buff_type[j];
        // Post-tick (`update_buffs_tick` already decremented and marked
        // dead-at-entry slots `-1`), `< 0` mirrors the C# pre-decrement
        // `:9942-9945` skip so the 1 -> 0 expiry tick still runs its arm.
        if buff <= 0 || slots.buff_time[j] < 0 {
            j += 1; // `:9942-9945` — pre-decrement `buffType[j] <= 0 || buffTime[j] <= 0`
            continue;
        }
        let next = match buff {
            94 | 396 => {
                apply_potion_set_effect_arm(e, buff, slots.buff_time[j], ctx);
                j as i32 + 1
            }
            95..=97 => beetle_endurance_arm(slots, e, sets, j), // `:10417`
            170..=172 => solar_shield_arm(slots, e, sets, j),   // `:10452`
            98..=100 => beetle_might_arm(slots, e, sets, j),    // `:10483`
            176..=178 => {
                // `:10519-10522` — Nebula Mana: the level only.
                nebula_buffs(slots, &mut e.nebula_level_mana, 176, j);
                j as i32 + 1
            }
            173..=175 => {
                // `:10523-10527` — Nebula Life: level + regen ×6 per level.
                nebula_buffs(slots, &mut e.nebula_level_life, 173, j);
                e.life_regen += 6 * e.nebula_level_life; // `:10526`
                j as i32 + 1
            }
            179..=181 => {
                // `:10528-10536` — Nebula Damage: level + 0.15×level to all
                // four classes (one num12, added to each).
                nebula_buffs(slots, &mut e.nebula_level_damage, 179, j);
                let num12 = 0.15f32 * e.nebula_level_damage as f32; // `:10531`
                e.melee_damage += num12; // `:10532`
                e.ranged_damage += num12; // `:10533`
                e.magic_damage += num12; // `:10534`
                e.minion_damage += num12; // `:10535`
                j as i32 + 1
            }
            // Not this block's id — the chain leaves the slot alone.
            _ => j as i32 + 1,
        };
        // The arm's `j--` cancels the loop's `j++`; the double delete leaves
        // `j - 1`. Clamp the guarded crash path (C# `DelBuff(-1)`).
        j = next.max(0) as usize;
    }
}

/// The lower-tier `DelBuff` walk shared by the Beetle/Solar arms
/// (`Player.cs:10430-10437` / `:10465-10472` / `:10495-10502`): delete every
/// slot whose id sits in `base..=top`, with the `DelBuff(m); m--` rescan.
/// NOTE: the walk reads `buffType` only (no `buffTime` gate) and INCLUDES the
/// current slot `j` (its id is `top` by construction) — after the walk the
/// caller's `j` holds a compacted foreign buff, which the C# chain then
/// skips (`j++`, no rescan in this branch). Reproduced verbatim.
fn del_lower_tiers(slots: &mut BuffSlots, base: i32, top: i32) {
    let mut m = 0usize;
    while m < MAX_BUFFS {
        if slots.buff_type[m] >= base && slots.buff_type[m] <= top {
            slots.del_buff(m); // rescan m (`m--` then `m++`)
        } else {
            m += 1;
        }
    }
}

/// Beetle Endurance, buffs 95-97 (`Player.cs:10417-10451`). Returns the
/// caller's NEXT slot index (the C# `j` after the arm plus the `for` loop's
/// `j++`): `j + 1` on a keep, `j` after one `DelBuff(j); j--`, `j - 1` after
/// the double delete.
fn beetle_endurance_arm(
    slots: &mut BuffSlots,
    e: &mut PotionSetEffects,
    sets: &SetBonusFlags,
    j: usize,
) -> i32 {
    slots.buff_time[j] = 5; // `:10419`
    let num8 = 1 + slots.buff_type[j] - 95; // `:10420`
    // The C# arm's local `j` carries the downgrade's `j--`, so the set-flag-off
    // gate deletes at the ALREADY-decremented index (`:10444-10445`), not the
    // original slot — the double-delete quirk (`buff_effects_orbs.rs::orb_unset_tail`).
    let mut jj = j as i32;
    if e.beetle_orbs > 0 && e.beetle_orbs != num8 {
        // `:10421-10439`
        if e.beetle_orbs > num8 {
            slots.del_buff(jj as usize); // `:10425-10426`
            jj -= 1;
        } else {
            del_lower_tiers(slots, 95, 95 + num8 - 1); // `:10430-10437`
        }
    }
    e.beetle_orbs = num8; // `:10440`
    if !sets.beetle_defense {
        e.beetle_orbs = 0; // `:10443`
        if jj >= 0 {
            slots.del_buff(jj as usize); // `:10444-10445`
            jj -= 1;
        }
    } else {
        e.beetle_buff = true; // `:10449`
    }
    // The arm's `j--` cancels the loop's `j++`; the double delete leaves `j - 1`.
    jj + 1
}

/// Solar Shield, buffs 170-172 (`Player.cs:10452-10482`). Same tier shape as
/// Beetle Endurance minus the `beetleBuff` flag; the gate is `setSolar`.
/// Returns the caller's NEXT slot index (see `beetle_endurance_arm`).
fn solar_shield_arm(
    slots: &mut BuffSlots,
    e: &mut PotionSetEffects,
    sets: &SetBonusFlags,
    j: usize,
) -> i32 {
    slots.buff_time[j] = 5; // `:10454`
    let num9 = 1 + slots.buff_type[j] - 170; // `:10455`
    // Same quirk as Endurance: the gate deletes at the downgrade's `j--` index
    // (`:10479-10480`), matching `buff_effects_orbs.rs::orb_unset_tail`.
    let mut jj = j as i32;
    if e.solar_shields > 0 && e.solar_shields != num9 {
        // `:10456-10474`
        if e.solar_shields > num9 {
            slots.del_buff(jj as usize); // `:10460-10461`
            jj -= 1;
        } else {
            del_lower_tiers(slots, 170, 170 + num9 - 1); // `:10465-10472`
        }
    }
    e.solar_shields = num9; // `:10475`
    if !sets.set_solar {
        e.solar_shields = 0; // `:10478`
        if jj >= 0 {
            slots.del_buff(jj as usize); // `:10479-10480`
            jj -= 1;
        }
    }
    jj + 1
}

/// Beetle Might, buffs 98-100 (`Player.cs:10483-10518`). NO `buffTime = 5`
/// refresh (unlike Endurance); the stat adds land BEFORE the `beetleOffense`
/// gate (`:10506-10507` precede `:10508`) — a dropped buff still adds its
/// damage/speed for this tick, verbatim. Returns the caller's NEXT slot index
/// (see `beetle_endurance_arm`).
fn beetle_might_arm(
    slots: &mut BuffSlots,
    e: &mut PotionSetEffects,
    sets: &SetBonusFlags,
    j: usize,
) -> i32 {
    let num10 = 1 + slots.buff_type[j] - 98; // `:10485`
    // Same quirk as Endurance: the gate deletes at the downgrade's `j--` index
    // (`:10511-10512`), matching `buff_effects_orbs.rs::orb_unset_tail`.
    let mut jj = j as i32;
    if e.beetle_orbs > 0 && e.beetle_orbs != num10 {
        // `:10486-10504`
        if e.beetle_orbs > num10 {
            slots.del_buff(jj as usize); // `:10490-10491`
            jj -= 1;
        } else {
            del_lower_tiers(slots, 98, 98 + num10 - 1); // `:10495-10502`
        }
    }
    e.beetle_orbs = num10; // `:10505`
    e.melee_damage += 0.1f32 * e.beetle_orbs as f32; // `:10506`
    e.melee_speed += 0.1f32 * e.beetle_orbs as f32; // `:10507`
    if !sets.beetle_offense {
        e.beetle_orbs = 0; // `:10510`
        if jj >= 0 {
            slots.del_buff(jj as usize); // `:10511-10512`
            jj -= 1;
        }
    } else {
        e.beetle_buff = true; // `:10516`
    }
    jj + 1
}

/// `Player.UpdateBuffs_NebulaBuffs` (`Player.cs:12145-12155`): the level is
/// `1 + buffType[b] - baseBuffId`; at `buffTime == 2` with level > 1 the buff
/// downgrades one tier — level−1, `buffType[b]--`, `buffTime[b] = 480`.
/// Deterministic timer arithmetic, no RNG. The downgrade rewrites the slot
/// in place (no DelBuff), so the driver advances normally.
fn nebula_buffs(slots: &mut BuffSlots, nebula_level: &mut i32, base_buff_id: i32, b: usize) {
    *nebula_level = 1 + slots.buff_type[b] - base_buff_id; // `:12147`
    if slots.buff_time[b] == 2 && *nebula_level > 1 {
        // `:12149-12153`
        *nebula_level -= 1;
        slots.buff_type[b] -= 1;
        slots.buff_time[b] = 480;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s1_e_7c17_buff_94_mirrors_the_live_sickness_arm() {
        let mut e = PotionSetEffects::default();
        let ctx = PotionEffectContext::default();
        assert!(apply_potion_set_effect_arm(&mut e, 94, 150, &ctx));
        assert!(e.mana_sick); // `Player.cs:10400`
        // `:10399-10401`: 0.25 * 150/300 = 0.125.
        assert_eq!(e.mana_sick_reduction, 0.125);
        // The live twin agrees (`potions::apply_mana_sickness_arm`).
        let w = crate::test_world_helpers::ground();
        let mut p = crate::player::Player::spawn(&w);
        crate::potions::apply_mana_sickness_arm(&mut p, 150);
        assert_eq!(p.mana_sick_reduction, e.mana_sick_reduction);
    }

    #[test]
    fn s1_e_7c17_buff_94_last_slot_wins() {
        let mut e = PotionSetEffects::default();
        let ctx = PotionEffectContext::default();
        apply_potion_set_effect_arm(&mut e, 94, 300, &ctx);
        apply_potion_set_effect_arm(&mut e, 94, 60, &ctx);
        // Overwrite, NOT add — the C# `=` at `:10401`.
        assert_eq!(e.mana_sick_reduction, 0.25 * 60.0 / 300.0);
    }

    #[test]
    fn s1_e_7c17_buff_396_scales_the_bonus_by_remaining_time() {
        let mut e = PotionSetEffects::default();
        // The star pickup's pair: power 0.2, time 2s → duration 120
        // (`TryApplyManaHeat`, `Player.cs:52668-52669`).
        let ctx = PotionEffectContext {
            latest_mana_potion_damage_bonus: 0.2,
            latest_mana_potion_duration: 120.0,
        };
        assert!(apply_potion_set_effect_arm(&mut e, 396, 60, &ctx));
        // `:10410-10415`: 0.2 * 60/120 = 0.1.
        assert!((e.mana_heat - 0.1).abs() < 1e-6);
        assert!(!e.mana_potion_duration_floored);
    }

    #[test]
    fn s1_e_7c17_buff_396_floors_a_zero_duration_and_records_the_write() {
        let mut e = PotionSetEffects::default();
        let ctx = PotionEffectContext {
            latest_mana_potion_damage_bonus: 0.2,
            latest_mana_potion_duration: 0.0,
        };
        apply_potion_set_effect_arm(&mut e, 396, 60, &ctx);
        // `:10406-10409`: duration 0 → 1, so the fraction is 60/1.
        assert!(e.mana_potion_duration_floored);
        assert!((e.mana_heat - 12.0).abs() < 1e-4);
    }

    #[test]
    fn s1_e_7c17_buff_396_stacks_across_slots() {
        let mut e = PotionSetEffects::default();
        let ctx = PotionEffectContext {
            latest_mana_potion_damage_bonus: 0.2,
            latest_mana_potion_duration: 120.0,
        };
        apply_potion_set_effect_arm(&mut e, 396, 60, &ctx);
        apply_potion_set_effect_arm(&mut e, 396, 120, &ctx);
        // `manaHeat += num6` per slot (`:10415`): 0.1 + 0.2.
        assert!((e.mana_heat - 0.3).abs() < 1e-6);
    }

    #[test]
    fn s1_e_7c17_simple_arm_declines_foreign_ids() {
        let mut e = PotionSetEffects::default();
        let ctx = PotionEffectContext::default();
        // The set-tier ids ride the driver, not this hook; neighbours stay
        // with their owners (93 ammo box = wave B, 62 ice barrier = live).
        for id in [0, 93, 95, 98, 170, 173, 176, 179, 62, 401] {
            assert!(!apply_potion_set_effect_arm(&mut e, id, 600, &ctx), "id {id}");
        }
        assert_eq!(e, PotionSetEffects::default());
    }

    // --- The slot-ordered driver + the set-tier arms -----------------------

    fn run(slots: &mut BuffSlots, sets: SetBonusFlags) -> PotionSetEffects {
        let mut e = PotionSetEffects::default();
        update_potion_set_buff_arms(slots, &mut e, &PotionEffectContext::default(), &sets);
        e
    }

    #[test]
    fn s1_e_7c17_beetle_endurance_pins_5_and_sets_orbs_and_flag() {
        let mut s = BuffSlots::default();
        s.add_buff(96, 3);
        let sets = SetBonusFlags { beetle_defense: true, ..Default::default() };
        let e = run(&mut s, sets);
        // `:10419-10420`: time pinned to 5, level = 1 + 96 − 95 = 2.
        assert_eq!(s.buff_time[0], 5);
        assert_eq!(e.beetle_orbs, 2); // `:10440`
        assert!(e.beetle_buff); // `:10449`
    }

    #[test]
    fn s1_e_7c17_beetle_endurance_without_the_set_drops_the_buff() {
        let mut s = BuffSlots::default();
        s.add_buff(97, 600);
        let e = run(&mut s, SetBonusFlags::default());
        // `:10441-10446`: orbs reset to 0, DelBuff(j), no beetleBuff.
        assert_eq!(e.beetle_orbs, 0);
        assert!(!e.beetle_buff);
        assert_eq!(s.buff_type[0], 0);
        assert_eq!(s.buff_time[0], 0);
    }

    #[test]
    fn s1_e_7c17_beetle_downgrade_deletes_the_lower_slot_and_rescans() {
        let mut s = BuffSlots::default();
        s.add_buff(97, 600); // slot 0: tier 3
        s.add_buff(95, 600); // slot 1: tier 1 — the downgrade target
        s.add_buff(94, 300); // slot 2: the rescan witness (compacts into 1)
        let sets = SetBonusFlags { beetle_defense: true, ..Default::default() };
        let e = run(&mut s, sets);
        // `:10423-10427`: orbs 3 > 1 → DelBuff(1); j-- rescans the compacted
        // 94, whose arm runs in the SAME pass (`:10393-10402`). The arm's
        // tail STILL runs after the delete (`:10440`): orbs = num8 = 1.
        assert_eq!(s.buff_type[0], 97);
        assert_eq!(s.buff_type[1], 94);
        assert_eq!(e.beetle_orbs, 1, "the arm tail sets num8 after the delete");
        assert!(e.mana_sick, "the rescan ran the shifted-in 94's arm");
        assert_eq!(e.mana_sick_reduction, 0.25);
    }

    #[test]
    fn s1_e_7c17_double_delete_resumes_at_j_minus_1() {
        // A Might tier-3 slot is kept (offense on → orbs 3); a live Endurance
        // tier-1 slot with defense off then takes BOTH deletes: the downgrade
        // (`:10425-10426`) and the tail at the decremented index, which eats
        // the kept Might slot (`:10444-10445`). C# resumes at `j − 1`.
        let mut s = BuffSlots::default();
        s.add_buff(100, 600); // slot 0: Might tier 3 — the tail's victim
        s.add_buff(95, 600);  // slot 1: Endurance tier 1 — the arm's slot
        s.add_buff(94, 300);  // slot 2: compacts to 0 and is re-examined
        let sets = SetBonusFlags { beetle_offense: true, ..Default::default() };
        let e = run(&mut s, sets);
        // Both family slots deleted; the 94 lands in slot 0 and its arm runs.
        assert_eq!(s.buff_type[0], 94);
        assert_eq!(s.buff_type[1], 0);
        assert!(e.mana_sick, "the rescan resumes at j − 1, not j");
        assert_eq!(e.mana_sick_reduction, 0.25);
        assert_eq!(e.beetle_orbs, 0, "the Endurance tail zeroes the shared orbs");
        assert!(e.beetle_buff, "the Might slot set the flag before the delete");
    }

    #[test]
    fn s1_e_7c17_beetle_upgrade_walk_deletes_the_lower_tiers_including_j() {
        let mut s = BuffSlots::default();
        s.add_buff(95, 600); // slot 0: tier 1, kept
        s.add_buff(97, 600); // slot 1: tier 3 — the upgrade
        s.add_buff(94, 300); // slot 2: compacts into 0 after the walk
        let sets = SetBonusFlags { beetle_defense: true, ..Default::default() };
        let e = run(&mut s, sets);
        // `:10430-10437`: the walk deletes 95..97 — BOTH family slots. The
        // chain then advances (no rescan in this branch), skipping the
        // compacted 94 at slot 0 for this pass — its arm does NOT run.
        assert_eq!(s.buff_type[0], 94);
        assert!(!e.mana_sick, "the upgrade branch skips the compacted slot");
        assert_eq!(e.beetle_orbs, 3); // `:10440` after the walk
        assert!(e.beetle_buff);
    }

    #[test]
    fn s1_e_7c17_solar_shield_pins_5_and_gates_on_set_solar() {
        let mut s = BuffSlots::default();
        s.add_buff(171, 2);
        let e = run(&mut s, SetBonusFlags { set_solar: true, ..Default::default() });
        assert_eq!(s.buff_time[0], 5); // `:10454`
        assert_eq!(e.solar_shields, 2); // `:10455`/`:10475`
        assert!(!e.beetle_buff, "the Solar arm sets no beetleBuff");
        // Without the set: `:10476-10481` — shields 0, DelBuff.
        let mut s = BuffSlots::default();
        s.add_buff(172, 600);
        let e = run(&mut s, SetBonusFlags::default());
        assert_eq!(e.solar_shields, 0);
        assert_eq!(s.buff_type[0], 0);
    }

    #[test]
    fn s1_e_7c17_solar_downgrade_and_upgrade_mirror_the_beetle_shape() {
        // Downgrade: shields 3 → tier-2 slot deleted, rescan.
        let mut s = BuffSlots::default();
        s.add_buff(172, 600);
        s.add_buff(171, 600);
        let sets = SetBonusFlags { set_solar: true, ..Default::default() };
        let e = run(&mut s, sets);
        assert_eq!(s.buff_type[1], 0);
        // The arm tail runs after the delete (`:10475`): shields = num9 = 2.
        assert_eq!(e.solar_shields, 2);
        // Upgrade: the walk takes 170..172 including j (`:10465-10472`).
        let mut s = BuffSlots::default();
        s.add_buff(170, 600);
        s.add_buff(172, 600);
        let e = run(&mut s, sets);
        assert_eq!(s.buff_type[0], 0);
        assert_eq!(e.solar_shields, 3);
    }

    #[test]
    fn s1_e_7c17_beetle_might_adds_damage_and_speed_before_the_gate() {
        let mut s = BuffSlots::default();
        s.add_buff(99, 600);
        let sets = SetBonusFlags { beetle_offense: true, ..Default::default() };
        let e = run(&mut s, sets);
        // `:10505-10507`: level 2 → +0.2 melee damage AND speed. NO time
        // pin (unlike Endurance) — the timer keeps its value.
        assert_eq!(e.beetle_orbs, 2);
        assert!((e.melee_damage - 0.2).abs() < 1e-6);
        assert!((e.melee_speed - 0.2).abs() < 1e-6);
        assert!(e.beetle_buff); // `:10516`
        assert_eq!(s.buff_time[0], 600, "no buffTime = 5 in the Might arm");
        // Gate off (`:10508-10513`): the adds LANDED (`:10506-10507` precede
        // the gate), then orbs 0 + DelBuff, no beetleBuff.
        let mut s = BuffSlots::default();
        s.add_buff(100, 600);
        let e = run(&mut s, SetBonusFlags::default());
        assert!((e.melee_damage - 0.3).abs() < 1e-6, "the add precedes the drop");
        assert_eq!(e.beetle_orbs, 0);
        assert!(!e.beetle_buff);
        assert_eq!(s.buff_type[0], 0);
    }

    #[test]
    fn s1_e_7c17_nebula_levels_and_the_time_2_downgrade() {
        let mut s = BuffSlots::default();
        s.add_buff(178, 100); // Mana tier 3
        s.add_buff(175, 2);   // Life tier 3 at time 2 — downgrades
        s.add_buff(181, 600); // Damage tier 3
        let e = run(&mut s, SetBonusFlags::default());
        assert_eq!(e.nebula_level_mana, 3); // `:10521` → `:12147`
        // `:12149-12153`: level 3→2, buffType 175→174, time 2→480.
        assert_eq!(e.nebula_level_life, 2);
        assert_eq!(s.buff_type[1], 174);
        assert_eq!(s.buff_time[1], 480);
        assert_eq!(e.life_regen, 12); // `:10526`: 6 × the POST-downgrade level
        // `:10531-10535`: 0.15 × 3 = 0.45 to all four classes.
        assert_eq!(e.nebula_level_damage, 3);
        for d in [e.melee_damage, e.ranged_damage, e.magic_damage, e.minion_damage] {
            assert!((d - 0.45).abs() < 1e-6);
        }
    }

    #[test]
    fn s1_e_7c17_nebula_tier_1_at_time_2_does_not_downgrade() {
        let mut s = BuffSlots::default();
        s.add_buff(173, 2); // Life tier 1 — the level > 1 gate holds it
        let e = run(&mut s, SetBonusFlags::default());
        assert_eq!(e.nebula_level_life, 1);
        assert_eq!(s.buff_type[0], 173);
        assert_eq!(s.buff_time[0], 2);
        assert_eq!(e.life_regen, 6);
    }

    #[test]
    fn s1_e_7c17_nebula_downgrade_chains_across_ticks() {
        // The 480 re-pin ticks down to 2 again → another tier drop.
        let mut s = BuffSlots::default();
        s.add_buff(175, 2);
        let sets = SetBonusFlags::default();
        let e = run(&mut s, sets); // 175 → 174 @ 480
        assert_eq!(s.buff_type[0], 174);
        s.buff_time[0] = 2; // simulate the later tick (timer engine's job)
        let e = run(&mut s, sets);
        assert_eq!(e.nebula_level_life, 1);
        assert_eq!(s.buff_type[0], 173);
        assert_eq!(s.buff_time[0], 480);
        // Tier 1 at time 2: no further downgrade.
        s.buff_time[0] = 2;
        let e = run(&mut s, sets);
        assert_eq!(s.buff_type[0], 173);
        assert_eq!(s.buff_time[0], 2);
        assert_eq!(e.life_regen, 6);
    }

    #[test]
    fn s1_e_7c17_the_driver_leaves_foreign_and_dead_slots_alone() {
        let mut s = BuffSlots::default();
        s.add_buff(5, 600);  // Ironskin — wave A's owner
        s.add_buff(62, 600); // Ice Barrier — the live partial, NOT this block
        s.buff_type[2] = 95; // a dead-at-entry beetle slot: update_buffs_tick
        s.buff_time[2] = -1; // marks it -1, so the `:9942` guard skips
        let before = s.clone();
        let e = run(&mut s, SetBonusFlags::default());
        assert_eq!(s, before, "no writes outside the block's live ids");
        assert_eq!(e, PotionSetEffects::default());
    }

    #[test]
    fn s1_e_7c17_expiry_tick_time_0_still_runs_the_arm() {
        // C# `:9942` skips BEFORE the `:9948` decrement: a 1 -> 0 slot still
        // runs its arm this tick (`:10417-10419` pins the timer back to 5).
        let mut s = BuffSlots::default();
        s.add_buff(96, 1);
        s.buff_time[0] = 0; // the post-tick value of the 1 -> 0 expiry tick
        let sets = SetBonusFlags { beetle_defense: true, ..Default::default() };
        let e = run(&mut s, sets);
        assert_eq!(s.buff_time[0], 5);
        assert_eq!(e.beetle_orbs, 2);
        assert!(e.beetle_buff);
    }
}