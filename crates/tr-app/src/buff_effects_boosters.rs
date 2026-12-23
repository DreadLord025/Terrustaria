//! S1-E-7 wave G — the SIXTH missing block of `Player.UpdateBuffs`
//! (`Player.cs:9930-12143`): the BOOSTER block `Player.cs:10403-10560`
//! (Mana Heat 396, the Beetle/Solar/Nebula tier boosters 95-100/170-181,
//! the Ice Barrier 62 completion) plus the two wave-A stragglers
//! `:10010-10022` (Sugar Rush 192, Brain of Confusion buff 321).
//!
//! Durable design (ANALYSIS "The booster buff-effect block (S1-E-7
//! wave G)"): waves A/B edit the `player.rs` effect match, C/D own
//! `buff_effects_accessory.rs`/`buff_effects_misc.rs`. This module is a PURE
//! effect table — `apply_booster_effect_arm` matches one `buffType[j]` id and
//! folds its stat/flag writes into a `BoosterEffects` accumulator, exactly
//! like the C# arm writes into the `Player` fields. The booster dispatch in
//! `buff_frame_wiring.rs:344-369` folds `BoosterEffects` at the slot, so the
//! f32 add order matches the C# chain. The ice-barrier frame pair
//! (`iceBarrierFrameCounter`/`iceBarrierFrame`) is the only genuinely
//! per-player persistent counter (seeded from / written back to `Player` by
//! the wiring); the orb counters (`beetleOrbs`, `solarShields`, the nebula
//! levels) ride the canonical `buff_effects_orbs` module (`p.orb_scan`). The
//! slot mutations (the ice-barrier delete) run on `BuffSlots` directly.
//!
//! Keep-one notes:
//! - The orb tiers 95-100/170-181 are owned by
//!   `buff_effects_orbs::apply_orb_arm`: `buff_frame_wiring.rs:331-343` sends
//!   every orb id there (`is_orb_id`, `:448-450`), and only `192|321|396|62`
//!   reach [`apply_booster_effect_arm`] (`buff_frame_wiring.rs:344-369`).
//!   The orb arms below are `#[cfg(test)]`-gated parity mirrors of the C#
//!   `:10417-10536` chain (`Player.cs:10417` `else if (buffType[j] >= 95 &&
//!   buffType[j] <= 97)` and its siblings) and never reach production builds.
//! - Ice Barrier 62: the whole arm lives here (the C# gate is
//!   `statLifeMax2`, the flag + the 3-tick × 12-frame counter + the
//!   above-half-life `DelBuff(j); j--`) and is folded at its slot by
//!   `buff_frame_wiring.rs:344-369`; the `Lighting.AddLight` half (`:10541`)
//!   rides `player_lights.rs:819-824`.
//! - Mana Sickness 94 (`:10393-10402`) is already ported
//!   (`potions::apply_mana_sickness_arm`) — NOT re-claimed.
//!
//! RNG census: ZERO draws — `Main.rand`/`Next(`/`Random` appear nowhere in
//! `:10403-10560`, `:10010-10022` or the nebula helper `:12145-12155`. No
//! stream is touched by this wave.

use crate::buffs::BuffSlots;
#[cfg(test)]
use crate::buffs::MAX_BUFFS;

/// The per-tick context the arms read besides `buffType`/`buffTime`.
/// `whoAmI == Main.myPlayer` collapses to true in the single-player port,
/// matching every other ported `UpdateBuffs` arm.
#[derive(Clone, Copy, Debug, Default)]
pub struct BoosterEffectContext {
    /// `statLife` — the Ice Barrier gate (`:10539`).
    pub stat_life: i32,
    /// `statLifeMax2` — the post-equipment life cap the gate reads
    /// (`:10539`, NOT the base `statLifeMax`).
    pub stat_life_max2: i32,
    /// `beetleDefense` — the Beetle Shell/Scale Mail set flag (`:10441`).
    pub beetle_defense: bool,
    /// `beetleOffense` — the Beetle Scale Mail offense set flag (`:10508`).
    pub beetle_offense: bool,
    /// `setSolar` — the Solar Flare set flag (`:10476`).
    pub set_solar: bool,
    /// `latestManaPotionDamageBonus` (`:10405`) — the Mana Heat power.
    pub latest_mana_potion_damage_bonus: f32,
    /// `latestManaPotionDuration` (`:10406`) — the Mana Heat duration in
    /// ticks; the arm's `== 0 → 1` write-back rides the accumulator.
    pub latest_mana_potion_duration: f32,
}

/// The booster counters the block reads/writes — the C# `Player` fields
/// `beetleOrbs`/`solarShields`/`nebulaLevel*`/`iceBarrierFrameCounter`/
/// `iceBarrierFrame`. In production only the ice-barrier frame pair is live
/// here (seeded from / written back to `Player` by `buff_frame_wiring.rs`);
/// the orb/nebula counters are `#[cfg(test)]` parity mirrors of the canonical
/// `buff_effects_orbs` module (`p.orb_scan`) and are not touched in
/// production.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoosterState {
    /// `beetleOrbs` (`:10440`/`:10505`) — shared by BOTH beetle families.
    pub beetle_orbs: i32,
    /// `solarShields` (`:10475`).
    pub solar_shields: i32,
    /// `nebulaLevelLife` (`:10525`).
    pub nebula_level_life: i32,
    /// `nebulaLevelMana` (`:10521`).
    pub nebula_level_mana: i32,
    /// `nebulaLevelDamage` (`:10530`).
    pub nebula_level_damage: i32,
    /// `iceBarrierFrameCounter` (`:10544-10547`) — the 3-tick divider.
    pub ice_barrier_frame_counter: i32,
    /// `iceBarrierFrame` (`:10548-10553`) — the 12-frame cycle.
    pub ice_barrier_frame: i32,
}

impl BoosterState {
    /// `ResetEffects` half of the contract (`Player.cs:18602-18606`,
    /// `:18856`): the beetle/solar orbs and the three nebula levels start from
    /// zero every frame. The ice-barrier frame pair is NOT reset (the C# only
    /// clears the `iceBarrier` flag at `:18547`). Production builds a fresh
    /// state per tick; this is the test-only contract mirror for the
    /// `#[cfg(test)]` orb parity arms.
    #[cfg(test)]
    pub fn reset_effects(&mut self) {
        self.beetle_orbs = 0;
        self.solar_shields = 0;
        self.nebula_level_life = 0;
        self.nebula_level_mana = 0;
        self.nebula_level_damage = 0;
    }
}

/// One tick's accumulated writes of the booster block. Flags OR, stats ADD
/// per slot exactly like the C# chain; the `Option` setters are assignments
/// (`latestManaPotionDuration = 1f`). Slot mutations (time pins, deletes,
/// the nebula tier step-down) are NOT here — they run on `BuffSlots`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoosterEffects {
    // Flags.
    pub beetle_buff: bool,   // 95-97/98-100, `:10449`/`:10516`
    pub ice_barrier: bool,   // 62, `:10542`
    // Stat adds (per-slot, summed like the C# chain).
    pub mana_heat: f32,      // 396, `:10415` `manaHeat += num6`
    pub melee_damage: f32,   // 98-100 `:10506`, 179-181 `:10532` (321 adds no meleeDamage)
    pub melee_speed: f32,    // 98-100, `:10507`
    pub ranged_damage: f32,  // 179-181, `:10533`
    pub magic_damage: f32,   // 179-181, `:10534`
    pub minion_damage: f32,  // 179-181 `:10535`, 321 `:10021`
    pub life_regen: i32,     // 173-175, `:10526` `lifeRegen += 6 * level`
    pub endurance: f32,      // 62, `:10543` +0.25 at/below half life
    pub melee_crit: i32,     // 321, `:10018` +10
    pub ranged_crit: i32,    // 321, `:10019` +10
    pub magic_crit: i32,     // 321, `:10020` +10
    pub move_speed: f32,     // 192, `:10013` +0.2
    pub pick_speed: f32,     // 192, `:10012` signed C# `pickSpeed` delta
    // (negative = faster): `fold_booster` subtracts it from `pick_speed_bonus`,
    // like the 104 Mining arm's `pickSpeed -= 0.25`.
    /// `latestManaPotionDuration = 1f` (`:10408`) — the zero-duration
    /// write-back; `None` leaves the field alone.
    pub latest_mana_potion_duration_set: Option<f32>,
}

/// The nebula tier window (`UpdateBuffs_NebulaBuffs`, `:12153`): a tier
/// that hits `buffTime == 2` steps down and re-arms at 480 ticks.
/// `#[cfg(test)]`: production reads `buff_effects_orbs::NEBULA_TIER_TIME`.
#[cfg(test)]
pub const NEBULA_TIER_TIME: i32 = 480; // `:12153`
/// The beetle/solar orb pin (`:10419`/`:10454`): `buffTime[j] = 5` — the
/// armor set re-grants the buff every tick while worn.
/// `#[cfg(test)]`: production reads `buff_effects_orbs::ORB_BUFF_TIME`.
#[cfg(test)]
pub const ORB_BUFF_TIME: i32 = 5;

/// `Player.UpdateBuffs_NebulaBuffs` (`Player.cs:12145-12155`), verbatim,
/// `#[cfg(test)]` parity mirror:
/// `nebulaLevel = 1 + buffType[b] - baseBuffId`; at `buffTime[b] == 2` with
/// `level > 1` the tier steps down (`level--`, `buffType[b]--`,
/// `buffTime[b] = 480`). Returns the level the caller's stat adds read.
#[cfg(test)]
fn nebula_buffs(slots: &mut BuffSlots, level: &mut i32, base_buff_id: i32, b: usize) -> i32 {
    *level = 1 + slots.buff_type[b] - base_buff_id; // `:12147`
    if slots.buff_time[b] == 2 && *level > 1 {
        // `:12149-12153`
        *level -= 1;
        slots.buff_type[b] -= 1;
        slots.buff_time[b] = NEBULA_TIER_TIME;
    }
    *level
}

/// The Mana Heat arm (`Player.cs:10403-10416`): `manaHeat += bonus *
/// (buffTime / duration)`, the `duration == 0 → 1` write-back included.
/// The `if (0f == 0f)` at `:10411` is decompilation noise around an
/// always-true guard — the multiply always runs.
fn mana_heat_arm(e: &mut BoosterEffects, ctx: &BoosterEffectContext, buff_time: i32) {
    let mut bonus = ctx.latest_mana_potion_damage_bonus; // `:10405` num6
    let mut duration = ctx.latest_mana_potion_duration; // `:10406`
    if duration == 0.0 {
        duration = 1.0; // `:10406-10409`
        e.latest_mana_potion_duration_set = Some(1.0);
    }
    let ratio = buff_time as f32 / duration; // `:10410` num7
    bonus *= ratio; // `:10413`
    e.mana_heat += bonus; // `:10415`
}

/// The Sugar Rush arm (`Player.cs:10010-10014`): `pickSpeed -= 0.2f`,
/// `moveSpeed += 0.2f`. Wave-A range, missed by A — claimed here.
fn sugar_rush_arm(e: &mut BoosterEffects) {
    e.pick_speed -= 0.2; // `:10012`
    e.move_speed += 0.2; // `:10013`
}

/// The Brain of Confusion buff arm (`Player.cs:10015-10022`): `num = 10`,
/// +10 melee/ranged/magic crit, `minionDamage += num / 100f`. The dodge
/// GRANT side (`:38398-38405`) is already ported (`player.rs:4233`).
fn brain_of_confusion_arm(e: &mut BoosterEffects) {
    let num = 10; // `:10017`
    e.melee_crit += num; // `:10018`
    e.ranged_crit += num; // `:10019`
    e.magic_crit += num; // `:10020`
    e.minion_damage += num as f32 / 100.0; // `:10021`
}

/// The result of one arm: either the id is outside this wave (the caller's
/// `else if` chain continues) or the caller's NEXT slot index — the C# `j`
/// after the arm plus the `for` loop's `j++`. A plain keep is `j + 1`; a
/// `DelBuff(j); j--` rescan is `j`; the beetle/solar double-delete quirk
/// (below) can be `j - 1`. The caller clamps to `>= 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoosterArmResult {
    NotHandled,
    NextSlot(i32),
}

/// `#[cfg(test)]` parity mirror of the shared orb-tier sweep
/// (`Player.cs:10421-10439` / `:10456-10474` / `:10486-10504`): production
/// routes 95-100/170-181 to `buff_effects_orbs::apply_orb_arm`. When the
/// stored orb count differs from this slot's tier `num`, a DOWNGRADE
/// (`orbs > num`) deletes just this slot (`DelBuff(j); j--`), an UPGRADE
/// deletes every slot whose tier is `base..=base + num - 1` (the lower
/// tiers, INCLUDING this slot) with the `m--` rescan. Returns the adjusted
/// `j` (the downgrade's `j--`; the upgrade leaves `j` alone).
#[cfg(test)]
fn orb_tier_sweep(slots: &mut BuffSlots, j: usize, orbs: i32, num: i32, base: i32) -> i32 {
    let mut jj = j as i32;
    if orbs > 0 && orbs != num {
        if orbs > num {
            slots.del_buff(jj as usize); // `:10425`
            jj -= 1; // `:10426`
        } else {
            // `:10430-10437` — the `for m … DelBuff(m); m--` rescan.
            let mut m = 0usize;
            while m < MAX_BUFFS {
                let bt = slots.buff_type[m];
                if bt >= base && bt <= base + num - 1 {
                    slots.del_buff(m);
                    // m-- then the loop's m++ → stay on the shifted-in slot.
                } else {
                    m += 1;
                }
            }
        }
    }
    jj
}

/// The `!setFlag` tail shared by the three orb families
/// (`Player.cs:10441-10446` / `:10476-10481` / `:10508-10513`): `#[cfg(test)]`
/// parity mirror. Zero the orbs and `DelBuff(j); j--` — using the
/// ALREADY-adjusted `j` from the sweep. C# quirk preserved: after a downgrade
/// delete `j` was decremented, so this second delete hits the slot BEFORE the
/// original. When that `j` is negative the C# `DelBuff(-1)` throws
/// `IndexOutOfRangeException`; the port guards the delete (a documented
/// deviation for that crash path — unreachable in practice, the buff is only
/// granted while the set is worn).
#[cfg(test)]
fn orb_unset_tail(slots: &mut BuffSlots, orbs: &mut i32, jj: i32) -> i32 {
    *orbs = 0;
    if jj >= 0 {
        slots.del_buff(jj as usize);
    }
    // The arm's `j--` cancels the loop's `j++` → the next index is `jj`.
    jj
}

/// The Beetle Endurance arm (`Player.cs:10417-10451`, ids 95-97):
/// `#[cfg(test)]` parity mirror. Pin `buffTime = 5`, the tier sweep on the
/// shared `beetleOrbs`, then the `beetleDefense` gate (`beetleBuff = true`
/// when set).
#[cfg(test)]
fn beetle_endurance_arm(
    e: &mut BoosterEffects,
    s: &mut BoosterState,
    slots: &mut BuffSlots,
    ctx: &BoosterEffectContext,
    j: usize,
) -> i32 {
    slots.buff_time[j] = ORB_BUFF_TIME; // `:10419`
    let num = 1 + slots.buff_type[j] - 95; // `:10420` num8
    let jj = orb_tier_sweep(slots, j, s.beetle_orbs, num, 95);
    s.beetle_orbs = num; // `:10440`
    if !ctx.beetle_defense {
        orb_unset_tail(slots, &mut s.beetle_orbs, jj) // `:10441-10446`
    } else {
        e.beetle_buff = true; // `:10449`
        jj + 1
    }
}

/// The Solar Shield arm (`Player.cs:10452-10482`, ids 170-172):
/// `#[cfg(test)]` parity mirror — the same shape on `solarShields`/`setSolar`;
/// NO `beetleBuff` flag, no stat adds.
#[cfg(test)]
fn solar_shield_arm(
    s: &mut BoosterState,
    slots: &mut BuffSlots,
    ctx: &BoosterEffectContext,
    j: usize,
) -> i32 {
    slots.buff_time[j] = ORB_BUFF_TIME; // `:10454`
    let num = 1 + slots.buff_type[j] - 170; // `:10455` num9
    let jj = orb_tier_sweep(slots, j, s.solar_shields, num, 170);
    s.solar_shields = num; // `:10475`
    if !ctx.set_solar {
        orb_unset_tail(slots, &mut s.solar_shields, jj) // `:10476-10481`
    } else {
        jj + 1
    }
}

/// The Beetle Might arm (`Player.cs:10483-10518`, ids 98-100):
/// `#[cfg(test)]` parity mirror. NO time pin; the tier sweep on the shared
/// `beetleOrbs`, then `meleeDamage`/`meleeSpeed += 0.1 * orbs` (read AFTER
/// the assignment, BEFORE the offense gate — the stats land even on the
/// delete tick), then the `beetleOffense` gate.
#[cfg(test)]
fn beetle_might_arm(
    e: &mut BoosterEffects,
    s: &mut BoosterState,
    slots: &mut BuffSlots,
    ctx: &BoosterEffectContext,
    j: usize,
) -> i32 {
    let num = 1 + slots.buff_type[j] - 98; // `:10485` num10
    let jj = orb_tier_sweep(slots, j, s.beetle_orbs, num, 98);
    s.beetle_orbs = num; // `:10505`
    e.melee_damage += 0.1 * s.beetle_orbs as f32; // `:10506`
    e.melee_speed += 0.1 * s.beetle_orbs as f32; // `:10507`
    if !ctx.beetle_offense {
        orb_unset_tail(slots, &mut s.beetle_orbs, jj) // `:10508-10513`
    } else {
        e.beetle_buff = true; // `:10516`
        jj + 1
    }
}

/// The Ice Barrier arm (`Player.cs:10537-10560`, id 62): at/below half life
/// (`statLife <= statLifeMax2 * 0.5`, the f64 compare) set the flag, +0.25
/// endurance and advance the 3-tick × 12-frame counter; above half life
/// `DelBuff(j); j--`. The `Lighting.AddLight` half (`:10541`) rides
/// `player_lights.rs:819-824` (the frame feed) — not re-emitted here.
fn ice_barrier_arm(
    e: &mut BoosterEffects,
    s: &mut BoosterState,
    slots: &mut BuffSlots,
    ctx: &BoosterEffectContext,
    j: usize,
) -> i32 {
    if (ctx.stat_life as f64) <= (ctx.stat_life_max2 as f64) * 0.5 {
        // `:10539`
        e.ice_barrier = true; // `:10542`
        e.endurance += 0.25; // `:10543`
        s.ice_barrier_frame_counter += 1; // `:10544`
        if s.ice_barrier_frame_counter > 2 {
            // `:10545-10553`
            s.ice_barrier_frame_counter = 0;
            s.ice_barrier_frame += 1;
            if s.ice_barrier_frame >= 12 {
                s.ice_barrier_frame = 0;
            }
        }
        j as i32 + 1
    } else {
        slots.del_buff(j); // `:10557`
        j as i32 // `:10558` j-- (+ the loop's j++ → stay).
    }
}

/// One arm of the booster block. `j` is the live slot index; `buff_type` /
/// `buff_time` are read from `slots[j]` by the caller's chain. Returns
/// `NotHandled` for ids outside this wave (the caller's `else if` continues),
/// else the next slot index. Stat/flag writes fold into `e`, the persistent
/// counters into `s`, the slot mutations run on `slots`.
///
/// Note: the production wiring only dispatches `192|321|396|62` here
/// (`buff_frame_wiring.rs:344-369`); the orb ids 95-100/170-181 are routed to
/// `buff_effects_orbs::apply_orb_arm` first (`buff_frame_wiring.rs:331-343`,
/// `is_orb_id` at `:448-450`), so the orb arms below are `#[cfg(test)]`-gated
/// parity mirrors and never reach production builds.
pub fn apply_booster_effect_arm(
    e: &mut BoosterEffects,
    s: &mut BoosterState,
    slots: &mut BuffSlots,
    ctx: &BoosterEffectContext,
    j: usize,
) -> BoosterArmResult {
    let buff_type = slots.buff_type[j];
    let buff_time = slots.buff_time[j];
    let next = match buff_type {
        396 => {
            mana_heat_arm(e, ctx, buff_time); // `:10403-10416`
            j as i32 + 1
        }
        #[cfg(test)]
        95..=97 => beetle_endurance_arm(e, s, slots, ctx, j), // `:10417`
        #[cfg(test)]
        170..=172 => solar_shield_arm(s, slots, ctx, j), // `:10452`
        #[cfg(test)]
        98..=100 => beetle_might_arm(e, s, slots, ctx, j), // `:10483`
        #[cfg(test)]
        176..=178 => {
            // `:10519-10522` — mana tier, no stat add (the mana-regen
            // consumer reads `nebulaLevelMana` elsewhere).
            nebula_buffs(slots, &mut s.nebula_level_mana, 176, j);
            j as i32 + 1
        }
        #[cfg(test)]
        173..=175 => {
            // `:10523-10527`
            let level = nebula_buffs(slots, &mut s.nebula_level_life, 173, j);
            e.life_regen += 6 * level; // `:10526`
            j as i32 + 1
        }
        #[cfg(test)]
        179..=181 => {
            // `:10528-10536`
            let level = nebula_buffs(slots, &mut s.nebula_level_damage, 179, j);
            let num12 = 0.15 * level as f32; // `:10531`
            e.melee_damage += num12; // `:10532`
            e.ranged_damage += num12; // `:10533`
            e.magic_damage += num12; // `:10534`
            e.minion_damage += num12; // `:10535`
            j as i32 + 1
        }
        62 => ice_barrier_arm(e, s, slots, ctx, j), // `:10537`
        192 => {
            sugar_rush_arm(e); // `:10010-10014`
            j as i32 + 1
        }
        321 => {
            brain_of_confusion_arm(e); // `:10015-10022`
            j as i32 + 1
        }
        _ => return BoosterArmResult::NotHandled,
    };
    BoosterArmResult::NextSlot(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mid-scan slot state, set directly (the C# chain reads the arrays
    /// after the timer head's decrement; `add_buff`'s 1.2x quirk is not
    /// this block's concern).
    fn slots(rows: &[(i32, i32)]) -> BuffSlots {
        let mut s = BuffSlots::default();
        for (k, &(bt, time)) in rows.iter().enumerate() {
            s.buff_type[k] = bt;
            s.buff_time[k] = time;
        }
        s
    }

    fn run(
        s: &mut BoosterState,
        sl: &mut BuffSlots,
        ctx: &BoosterEffectContext,
        j: usize,
    ) -> (BoosterEffects, BoosterArmResult) {
        let mut e = BoosterEffects::default();
        let r = apply_booster_effect_arm(&mut e, s, sl, ctx, j);
        (e, r)
    }

    #[test]
    fn s1_e_7g_396_mana_heat_decays_the_bonus_by_the_time_ratio() {
        // `:10405-10415`: bonus 0.2, duration 120, time 60 -> +0.1.
        let ctx = BoosterEffectContext {
            latest_mana_potion_damage_bonus: 0.2,
            latest_mana_potion_duration: 120.0,
            ..Default::default()
        };
        let mut sl = slots(&[(396, 60)]);
        let (e, r) = run(&mut BoosterState::default(), &mut sl, &ctx, 0);
        assert!((e.mana_heat - 0.1).abs() < 1e-6);
        assert_eq!(e.latest_mana_potion_duration_set, None);
        assert_eq!(r, BoosterArmResult::NextSlot(1));
    }

    #[test]
    fn s1_e_7g_396_zero_duration_writes_back_one_and_divides_by_it() {
        // `:10406-10409`: duration == 0 -> 1f (the field write-back), the
        // ratio then reads time / 1.
        let ctx = BoosterEffectContext {
            latest_mana_potion_damage_bonus: 0.25,
            latest_mana_potion_duration: 0.0,
            ..Default::default()
        };
        let mut sl = slots(&[(396, 3)]);
        let (e, _) = run(&mut BoosterState::default(), &mut sl, &ctx, 0);
        assert_eq!(e.latest_mana_potion_duration_set, Some(1.0));
        assert!((e.mana_heat - 0.75).abs() < 1e-6);
    }

    #[test]
    fn s1_e_7g_192_sugar_rush_pick_and_move() {
        // `:10012-10013`: pickSpeed -= 0.2, moveSpeed += 0.2.
        let mut sl = slots(&[(192, 100)]);
        let (e, r) = run(
            &mut BoosterState::default(),
            &mut sl,
            &BoosterEffectContext::default(),
            0,
        );
        assert!((e.pick_speed + 0.2).abs() < 1e-6);
        assert!((e.move_speed - 0.2).abs() < 1e-6);
        assert_eq!(r, BoosterArmResult::NextSlot(1));
    }

    #[test]
    fn s1_e_7g_321_brain_buff_crits_and_minion_damage() {
        // `:10017-10021`: +10/+10/+10 crit, minionDamage += 0.1.
        let mut sl = slots(&[(321, 240)]);
        let (e, _) = run(
            &mut BoosterState::default(),
            &mut sl,
            &BoosterEffectContext::default(),
            0,
        );
        assert_eq!((e.melee_crit, e.ranged_crit, e.magic_crit), (10, 10, 10));
        assert!((e.minion_damage - 0.1).abs() < 1e-6);
    }

    #[test]
    fn s1_e_7g_95_beetle_endurance_pins_five_and_sets_the_flag() {
        // `:10419-10449`: tier 1, no stored orbs, defense worn.
        let ctx = BoosterEffectContext { beetle_defense: true, ..Default::default() };
        let mut sl = slots(&[(95, 2)]);
        let mut st = BoosterState::default();
        let (e, r) = run(&mut st, &mut sl, &ctx, 0);
        assert_eq!(sl.buff_time[0], 5, "the orb pin (:10419)");
        assert_eq!(st.beetle_orbs, 1);
        assert!(e.beetle_buff);
        assert_eq!(r, BoosterArmResult::NextSlot(1));
    }

    #[test]
    fn s1_e_7g_97_upgrade_sweep_deletes_the_lower_tiers_including_self() {
        // `:10430-10437`: stored orbs 1, this slot tier 3 (97) -> every
        // slot in 95..=97 is DelBuff'd (the m-- rescan), orbs = 3.
        let ctx = BoosterEffectContext { beetle_defense: true, ..Default::default() };
        let mut sl = slots(&[(95, 5), (96, 5), (97, 5), (2, 100)]);
        let mut st = BoosterState { beetle_orbs: 1, ..Default::default() };
        let (e, r) = run(&mut st, &mut sl, &ctx, 2);
        assert_eq!(st.beetle_orbs, 3);
        assert!(e.beetle_buff);
        // The three beetle slots are gone; Regen (2) compacted to slot 0.
        assert_eq!(sl.buff_type[0], 2);
        assert_eq!(sl.buff_type[1], 0);
        assert_eq!(r, BoosterArmResult::NextSlot(3), "upgrade leaves j alone");
    }

    #[test]
    fn s1_e_7g_95_downgrade_deletes_self_and_rescans() {
        // `:10423-10427`: stored orbs 3, this slot tier 1 -> DelBuff(j);
        // j-- (the next index stays j), orbs = 1, flag still set.
        let ctx = BoosterEffectContext { beetle_defense: true, ..Default::default() };
        let mut sl = slots(&[(2, 100), (95, 5), (3, 100)]);
        let mut st = BoosterState { beetle_orbs: 3, ..Default::default() };
        let (e, r) = run(&mut st, &mut sl, &ctx, 1);
        assert_eq!(st.beetle_orbs, 1);
        assert!(e.beetle_buff);
        assert_eq!(sl.buff_type[1], 3, "Swiftness compacted into slot 1");
        assert_eq!(r, BoosterArmResult::NextSlot(1), "the j-- rescan");
    }

    #[test]
    fn s1_e_7g_95_defense_off_zeroes_orbs_and_deletes() {
        // `:10441-10446`: no set -> orbs = 0, DelBuff(j); j--, no flag.
        let mut sl = slots(&[(96, 5), (2, 100)]);
        let mut st = BoosterState::default();
        let (e, r) = run(&mut st, &mut sl, &BoosterEffectContext::default(), 0);
        assert_eq!(st.beetle_orbs, 0);
        assert!(!e.beetle_buff);
        assert_eq!(sl.buff_type[0], 2);
        assert_eq!(r, BoosterArmResult::NextSlot(0));
    }

    #[test]
    fn s1_e_7g_95_double_delete_quirk_hits_the_previous_slot() {
        // The C# quirk: downgrade at j=1 (j-- -> 0) THEN !beetleDefense
        // deletes the ALREADY-decremented j (slot 0). Both slots die.
        let mut sl = slots(&[(2, 100), (95, 5), (3, 100)]);
        let mut st = BoosterState { beetle_orbs: 3, ..Default::default() };
        let (_, r) = run(&mut st, &mut sl, &BoosterEffectContext::default(), 1);
        assert_eq!(st.beetle_orbs, 0);
        assert_eq!(sl.buff_type[0], 3, "slots 0 AND 1 deleted, 3 compacts down");
        assert_eq!(sl.buff_type[1], 0);
        assert_eq!(r, BoosterArmResult::NextSlot(0));
    }

    #[test]
    fn s1_e_7g_95_double_delete_at_slot_zero_guards_the_negative_index() {
        // Same quirk at j=0: the second delete's index is -1 — the C#
        // throws; the port guards (documented deviation). No panic.
        let mut sl = slots(&[(95, 5), (2, 100)]);
        let mut st = BoosterState { beetle_orbs: 2, ..Default::default() };
        let (_, r) = run(&mut st, &mut sl, &BoosterEffectContext::default(), 0);
        assert_eq!(st.beetle_orbs, 0);
        assert_eq!(sl.buff_type[0], 2, "only the first delete ran");
        assert_eq!(r, BoosterArmResult::NextSlot(-1), "the caller clamps");
    }

    #[test]
    fn s1_e_7g_98_beetle_might_no_pin_stats_before_the_gate() {
        // `:10483-10518`: NO buffTime pin; tier 2 -> +0.2 melee damage and
        // speed; offense worn -> flag.
        let ctx = BoosterEffectContext { beetle_offense: true, ..Default::default() };
        let mut sl = slots(&[(99, 3)]);
        let mut st = BoosterState::default();
        let (e, r) = run(&mut st, &mut sl, &ctx, 0);
        assert_eq!(sl.buff_time[0], 3, "no time pin in the Might arm");
        assert_eq!(st.beetle_orbs, 2);
        assert!((e.melee_damage - 0.2).abs() < 1e-6);
        assert!((e.melee_speed - 0.2).abs() < 1e-6);
        assert!(e.beetle_buff);
        assert_eq!(r, BoosterArmResult::NextSlot(1));
    }

    #[test]
    fn s1_e_7g_98_might_offense_off_still_adds_the_stats_then_deletes() {
        // `:10506-10507` run BEFORE the `:10508` gate — the stats land on
        // the delete tick too.
        let mut sl = slots(&[(100, 3)]);
        let mut st = BoosterState::default();
        let (e, r) = run(&mut st, &mut sl, &BoosterEffectContext::default(), 0);
        assert!((e.melee_damage - 0.3).abs() < 1e-6, "0.1 * 3 before the gate");
        assert_eq!(st.beetle_orbs, 0);
        assert!(!e.beetle_buff);
        assert_eq!(sl.buff_type[0], 0);
        assert_eq!(r, BoosterArmResult::NextSlot(0));
    }

    #[test]
    fn s1_e_7g_170_solar_shield_pins_and_gates_on_set_solar() {
        // `:10452-10481`: tier 3 pin 5, shields = 3, set worn -> keep; no
        // beetle_buff flag, no stat adds.
        let ctx = BoosterEffectContext { set_solar: true, ..Default::default() };
        let mut sl = slots(&[(172, 2)]);
        let mut st = BoosterState::default();
        let (e, r) = run(&mut st, &mut sl, &ctx, 0);
        assert_eq!(sl.buff_time[0], 5);
        assert_eq!(st.solar_shields, 3);
        assert!(!e.beetle_buff, "the Solar arm sets no beetleBuff");
        assert_eq!(e.melee_damage, 0.0);
        assert_eq!(r, BoosterArmResult::NextSlot(1));
        // Set absent, equal tier (no sweep) -> zero + delete at j.
        let mut sl2 = slots(&[(170, 5)]);
        let mut st2 = BoosterState { solar_shields: 1, ..Default::default() };
        let (_, r2) = run(&mut st2, &mut sl2, &BoosterEffectContext::default(), 0);
        assert_eq!(st2.solar_shields, 0);
        assert_eq!(sl2.buff_type[0], 0);
        assert_eq!(r2, BoosterArmResult::NextSlot(0));
    }

    #[test]
    fn s1_e_7g_173_nebula_life_tier_steps_down_at_time_two() {
        // `:12147-12153` via `:10523-10527`: buff 174 (tier 2) at time 2
        // -> level 1, buffType 173, time 480; lifeRegen += 6 * 1.
        let mut sl = slots(&[(174, 2)]);
        let mut st = BoosterState::default();
        let (e, r) = run(&mut st, &mut sl, &BoosterEffectContext::default(), 0);
        assert_eq!(st.nebula_level_life, 1);
        assert_eq!(sl.buff_type[0], 173, "the tier step-down");
        assert_eq!(sl.buff_time[0], 480);
        assert_eq!(e.life_regen, 6);
        assert_eq!(r, BoosterArmResult::NextSlot(1));
    }

    #[test]
    fn s1_e_7g_175_nebula_life_tier_three_regen_eighteen() {
        // No step-down above time 2: level 3 -> lifeRegen += 18.
        let mut sl = slots(&[(175, 100)]);
        let mut st = BoosterState::default();
        let (e, _) = run(&mut st, &mut sl, &BoosterEffectContext::default(), 0);
        assert_eq!(st.nebula_level_life, 3);
        assert_eq!(sl.buff_time[0], 100, "no re-arm above time 2");
        assert_eq!(e.life_regen, 18);
    }

    #[test]
    fn s1_e_7g_176_nebula_mana_sets_the_level_only() {
        // `:10519-10522`: the mana tier writes nebulaLevelMana, no stats.
        let mut sl = slots(&[(177, 2)]);
        let mut st = BoosterState::default();
        let (e, _) = run(&mut st, &mut sl, &BoosterEffectContext::default(), 0);
        assert_eq!(st.nebula_level_mana, 1, "stepped down from tier 2");
        assert_eq!(sl.buff_type[0], 176);
        assert_eq!(sl.buff_time[0], 480);
        assert_eq!(e.life_regen, 0);
        assert_eq!(e.melee_damage, 0.0);
    }

    #[test]
    fn s1_e_7g_179_nebula_damage_quarter_percent_per_level() {
        // `:10528-10536`: tier 3 -> 0.15 * 3 = 0.45 on all four classes.
        let mut sl = slots(&[(181, 50)]);
        let mut st = BoosterState::default();
        let (e, _) = run(&mut st, &mut sl, &BoosterEffectContext::default(), 0);
        assert_eq!(st.nebula_level_damage, 3);
        for v in [e.melee_damage, e.ranged_damage, e.magic_damage, e.minion_damage] {
            assert!((v - 0.45).abs() < 1e-5, "0.15 * 3, got {v}");
        }
    }

    #[test]
    fn s1_e_7g_62_ice_barrier_at_half_life_flags_and_counts_frames() {
        // `:10539-10553`: exactly half -> active; the counter divides by
        // 3, the frame wraps at 12.
        let ctx = BoosterEffectContext { stat_life: 100, stat_life_max2: 200, ..Default::default() };
        let mut sl = slots(&[(62, 100)]);
        let mut st = BoosterState::default();
        let mut frames = Vec::new();
        for _ in 0..35 {
            let (e, r) = run(&mut st, &mut sl, &ctx, 0);
            assert!(e.ice_barrier);
            assert!((e.endurance - 0.25).abs() < 1e-6);
            assert_eq!(r, BoosterArmResult::NextSlot(1));
            frames.push(st.ice_barrier_frame);
        }
        // The counter increments THEN checks > 2: the frame advances on
        // ticks 3, 6, 9, ... — frame after tick k = k / 3 (integer).
        assert_eq!(frames[0], 0);
        assert_eq!(frames[2], 1, "tick 3 advances the frame");
        assert_eq!(frames[34], 11, "tick 35 -> frame 11");
        let (e, _) = run(&mut st, &mut sl, &ctx, 0);
        assert!(e.ice_barrier);
        assert_eq!(st.ice_barrier_frame, 0, "tick 36: 12 wraps (:10549-10552)");
    }

    #[test]
    fn s1_e_7g_62_above_half_life_deletes_and_rescans() {
        // `:10555-10559`: DelBuff(j); j-- — no flag, no endurance.
        let ctx = BoosterEffectContext { stat_life: 101, stat_life_max2: 200, ..Default::default() };
        let mut sl = slots(&[(62, 100), (2, 100)]);
        let (e, r) = run(&mut BoosterState::default(), &mut sl, &ctx, 0);
        assert!(!e.ice_barrier);
        assert_eq!(e.endurance, 0.0);
        assert_eq!(sl.buff_type[0], 2, "Regen compacted into slot 0");
        assert_eq!(r, BoosterArmResult::NextSlot(0));
    }

    #[test]
    fn s1_e_7g_unclaimed_ids_pass_through() {
        // 94 (Mana Sickness, potions.rs) and 49 (Pygmy, SUMMON_BUFF_ARMS)
        // are NOT this wave's — the chain continues.
        for bt in [94, 49, 2, 144] {
            let mut sl = slots(&[(bt, 100)]);
            let (_, r) = run(
                &mut BoosterState::default(),
                &mut sl,
                &BoosterEffectContext::default(),
                0,
            );
            assert_eq!(r, BoosterArmResult::NotHandled, "buff {bt}");
            assert_eq!(sl.buff_type[0], bt, "the slot is untouched");
        }
    }
}

