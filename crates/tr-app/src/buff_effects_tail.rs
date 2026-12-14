//! S1-E-7 wave H вЂ” the `Player.UpdateBuffs` post-debuff tail
//! (`Player.cs:10318-10808`, 40 buff ids between wave B's Electrified 144
//! `:10313-10317` and wave C's Trusty Cattiva 389 `:10809`).
//!
//! Disjoint-wave design (A owns `:9875-10048`, B `:10049-10317`, C
//! `:10800-11400`, D `:11400-12069` + the pet head): this module is a PURE
//! effect table вЂ” `apply_tail_effect_arm` matches one `buffType[j]` id and
//! folds its MISSING writes into a `TailEffects` accumulator, exactly like
//! the C# arm writes into the `Player` fields. NOTE (audit v2): the "wiring
//! rides the waves' merge step" step was never taken - a repo-wide grep finds
//! no production caller of `apply_tail_effect_arm`; the live 396/62 owners are
//! `buff_effects_boosters.rs::apply_booster_effect_arm` (routed from
//! `buff_frame_wiring.rs:280`), so this table is census-only / dead code in
//! production. It is gated `#[cfg(test)]` at `main.rs:64` (2026-12-13): the
//! 40-id census tests still run, the table stays out of the production build,
//! and `anchors.txt:1235/1770` keep resolving (the file stays on disk).
//! Nothing here touches `BuffSlots` (`buffs.rs`).
//!
//! Already-ported ids in the range are WITNESS-ONLY here (the dispatch
//! returns `false` so no effect is applied twice):
//! - 94 Mana Sickness (`:10318-10327`) вЂ” `player.rs`'s scan arm в†’
//!   `potions::apply_mana_sickness_arm` (the `DebugOptions.ManaPotionDelay`
//!   mirror `:10320-10323` stays constants-off).
//! - The 18 lunar-orb ids 95-100 / 170-181 (`:10342-10461`) вЂ” KEEP-ONE:
//!   they route EXCLUSIVELY to `buff_effects_orbs.rs::apply_orb_arm`
//!   (`docs/research/W4-g27-orb-keep-one.md`); census-only here, the
//!   duplicated d74 orb arms are deleted.
//! - The 19 summon keep-alives 49вЂ¦386 (`:10486-10808`) вЂ”
//!   `player.rs::SUMMON_BUFF_ARMS` + `run_baby_bird_arm`; the
//!   `TAIL_CENSUS` table below pins the census per id.
//! - 62 Ice Barrier's `endurance += 0.25` half (`:10468`) вЂ” is owned by
//!   `buff_effects_boosters.rs::ice_barrier_arm` (`:329` `e.endurance += 0.25;`,
//!   the restored C# `:10543`); `player.rs` folds its inline endurance-only
//!   half out (`player.rs:14314-14325`), so that scan arm does NOT own it.
//!   This table adds only the flag, the frame counter pair, the light request
//!   and the above-half-life `DelBuff(j); j--` halves.
//!
//! RNG census: the whole block draws NO `Main.rand` вЂ” the Ice Barrier frames
//! are deterministic. (The beetle-orb
//! VISUAL drift `UpdateArmorSets_Always_Beetle` `:16466-16467` draws two
//! `Next(-100, 101)` per orb per tick but sits OUTSIDE this range вЂ” the
//! unported draw family, recorded in ANALYSIS.)
//!
//! Per-tick lifecycle the wiring must honour (`ResetEffects`): `iceBarrier`
//! `:18446`, `manaHeat = 1f` `:18593` вЂ” both clear before `UpdateBuffs`
//! (`Player.cs:25491` в†’ `:25566`). The orb-tier/level assignments
//! (`beetleOrbs`/`beetleBuff`/`solarShields` `:18501-18505`, the nebula trio
//! `:18755`) belong to the keep-one orb module, `buff_effects_orbs.rs`.

/// The per-tick context the arms read besides `buffType`/`buffTime`.
/// `whoAmI == Main.myPlayer` collapses to true in the single-player port,
/// matching every other ported `UpdateBuffs` arm.
#[derive(Clone, Copy, Debug, Default)]
pub struct TailEffectContext {
    /// `statLife` / `statLifeMax2` вЂ” the Ice Barrier half-life gate
    /// (`Player.cs:10464`, a `double` compare in the C#).
    pub hp: i32,
    pub max_hp2: i32,
    /// `beetleOrbs` вЂ” the tier ladders compare against the count the
    /// earlier slots this tick left (`:10346`, `:10411`).
    pub beetle_orbs: i32,
    /// `beetleDefense` / `beetleOffense` вЂ” the Beetle set-bonus gates
    /// (`:10366`, `:10433`; `ApplySetBonus_Beetle*` `:16499-16532`).
    pub beetle_defense: bool,
    pub beetle_offense: bool,
    /// `solarShields` / `setSolar` вЂ” the Solar Flare ladder + gate
    /// (`:10381`, `:10401`).
    pub solar_shields: i32,
    pub set_solar: bool,
    /// `iceBarrierFrameCounter` / `iceBarrierFrame` вЂ” the 3-tick / 12-frame
    /// animation pair (`:10469-10477`); NOT reset per tick (the barrier
    /// keeps its phase across ticks).
    pub ice_barrier_frame_counter: i32,
    pub ice_barrier_frame: i32,
    /// `latestManaPotionDamageBonus` / `latestManaPotionDuration` вЂ” the
    /// Mana Heat decay inputs (`:10330-10335`; the producer is
    /// `Player.TryApplyManaHeat` `:52006-52014`, ported as
    /// `player.rs::try_apply_mana_heat`).
    pub latest_mana_potion_damage_bonus: f32,
    pub latest_mana_potion_duration: f32,
}

/// One tick's accumulated writes of this module's tail ids (396/62). The
/// orb-family fields below are the d74 request vocabulary kept for the
/// canonical 1:1 mapping (`docs/research/W4-g27-orb-keep-one.md`); those
/// arms live in `buff_effects_orbs.rs`, so this module no longer writes
/// them, and the flags so set are OR / the stats ADD per slot as the C#
/// chain does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TailEffects {
    /// `DelBuff(j)` (`:10350`/`:10369`/`:10385`/`:10404`/`:10415`/`:10436`/
    /// `:10482`).
    pub delete_buff: bool,
    /// The `j--` rescan after the delete вЂ” every delete in this block
    /// rescans (the compaction shifts the next buff into slot `j`).
    pub rescan_slot: bool,
    /// The lower-tier purge loop (`:10355-10362`, `:10390-10397`,
    /// `:10420-10427`): `DelBuff(m); m--` for every slot whose type lies in
    /// the inclusive id range вЂ” recorded, the wiring walks the slots.
    pub clear_buff_range: Option<(i32, i32)>,
    /// `buffTime[j] = вЂ¦` вЂ” the 5-pin (`:10344`, `:10379`) and the nebula
    /// step's 480 (`:12077`).
    pub buff_time_set: Option<i32>,
    /// The nebula step's `buffType[b]--` (`:12076`).
    pub buff_type_decrement: bool,
    /// `manaHeat += вЂ¦` (`:10340`) вЂ” per-slot add onto the tick's 1f base.
    pub mana_heat_add: f32,
    /// The `latestManaPotionDuration == 0 в†’ 1` guard ASSIGNS the field
    /// (`:10331-10334`) вЂ” a real side effect the wiring must copy back.
    pub latest_mana_potion_duration_fix: bool,
    /// `beetleOrbs = num` (`:10365`, `:10430`; zeroed on the gate failure
    /// `:10368`/`:10435`) вЂ” assignment, last live slot wins.
    pub beetle_orbs_set: Option<i32>,
    /// `beetleBuff = true` (`:10374`, `:10441`).
    pub beetle_buff: bool,
    /// `solarShields = num` (`:10400`; zeroed `:10403`).
    pub solar_shields_set: Option<i32>,
    /// `nebulaLevelMana/Life/Damage` (`:12072`, post-step `:12075`) вЂ”
    /// assignments per slot (the C# `ref` reassigns; last slot wins).
    pub nebula_level_mana: Option<i32>,
    pub nebula_level_life: Option<i32>,
    pub nebula_level_damage: Option<i32>,
    /// `iceBarrier = true` (`:10467`).
    pub ice_barrier: bool,
    /// The post-increment frame pair (`:10469-10477`) вЂ” assignments.
    pub ice_barrier_frame_counter: Option<i32>,
    pub ice_barrier_frame: Option<i32>,
    /// `Lighting.AddLight((int)(Center.X/16), (int)(Center.Y/16), вЂ¦)`
    /// (`:10466`) вЂ” RGB only; the tile coords ride the wiring (the light
    /// itself is already ported in `player_lights.rs`, witness there).
    pub ice_barrier_light: Option<[f32; 3]>,
    // Stat adds (per-slot, summed like the C# chain).
    /// `meleeDamage += 0.1 * orbs` (`:10431`) + the nebula damage tier.
    pub melee_damage: f32,
    /// `meleeSpeed += 0.1 * orbs` (`:10432`).
    pub melee_speed: f32,
    /// `rangedDamage`/`magicDamage`/`minionDamage += 0.15 * level`
    /// (`:10458-10460`).
    pub ranged_damage: f32,
    pub magic_damage: f32,
    pub minion_damage: f32,
    /// `lifeRegen += 6 * nebulaLevelLife` (`:10451`).
    pub life_regen: i32,
}

/// One arm of the `UpdateBuffs` post-debuff tail (`Player.cs:10318-10808`).
/// Returns `true` when the id is handled HERE (the caller's `else if` chain
/// stops), `false` for ids outside this wave's missing set вЂ” including the
/// witness-only ids (94, the 19 summon keep-alives) whose live effect path
/// already exists. Intended as the dispatch hook the scan would wire per
/// active slot, in slot order. NOTE (audit v2): no production dispatcher
/// calls this today - the live 396/62 arms are
/// `buff_effects_boosters.rs::apply_booster_effect_arm`; only the
/// `#[cfg(test)]` census below exercises this function.
pub fn apply_tail_effect_arm(
    e: &mut TailEffects,
    buff_type: i32,
    buff_time: i32,
    ctx: &TailEffectContext,
) -> bool {
    match buff_type {
        // `Player.cs:10328-10341` вЂ” Mana Heat (396): the latest-potion
        // bonus decays linearly with the buff's remaining time.
        396 => {
            let mut bonus = ctx.latest_mana_potion_damage_bonus; // `:10330`
            let duration = if ctx.latest_mana_potion_duration == 0.0 {
                e.latest_mana_potion_duration_fix = true; // `:10331-10334`
                1.0
            } else {
                ctx.latest_mana_potion_duration
            };
            let ratio = buff_time as f32 / duration; // `:10335`
            bonus *= ratio; // `:10336-10339` (the `0f == 0f` arm is always taken)
            e.mana_heat_add += bonus; // `:10340`
        }
        // `:10462-10485` вЂ” Ice Barrier (62): at or below half life the
        // flag + light + frame pair (the endurance +0.25 half already
        // rides `buff_effects_boosters.rs::ice_barrier_arm` вЂ” NOT duplicated
        // here); above half life the buff dies and the slot rescans.
        62 => {
            if (ctx.hp as f64) <= (ctx.max_hp2 as f64) * 0.5 {
                // `:10464` вЂ” the C# casts both to double.
                e.ice_barrier_light = Some([0.1, 0.2, 0.45]); // `:10466`
                e.ice_barrier = true; // `:10467`
                let mut counter = ctx.ice_barrier_frame_counter + 1; // `:10469`
                let mut frame = ctx.ice_barrier_frame;
                if counter > 2 {
                    // `:10470-10478`
                    counter = 0;
                    frame += 1;
                    if frame >= 12 {
                        frame = 0;
                    }
                }
                e.ice_barrier_frame_counter = Some(counter);
                e.ice_barrier_frame = Some(frame);
            } else {
                e.delete_buff = true; // `:10482-10483`
                e.rescan_slot = true;
            }
        }
        // 94 + the 18 lunar-orb ids + the 19 summon keep-alives: witness-only,
        // handled elsewhere (orb module / player scan / summon arms).
        _ => return false,
    }
    true
}

/// Where a tail id's LIVE effect path lives (the census the tests read).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailOwner {
    /// This module's accumulator carries the id's missing writes.
    Tail,
    /// `player.rs`'s inline buff scan (94 в†’ `potions::apply_mana_sickness_arm`).
    PlayerScan,
    /// `player.rs::SUMMON_BUFF_ARMS` (+ `run_baby_bird_arm` for 216).
    SummonArms,
    /// Split: the endurance half in `buff_effects_boosters.rs`, the rest here
    /// (Ice Barrier 62).
    SplitIceBarrier,
    /// The 18 lunar-orb ids (95-100 / 170-181) вЂ” `buff_effects_orbs.rs`'s
    /// `apply_orb_arm` is the sole owner (keep-one,
    /// `docs/research/W4-g27-orb-keep-one.md`); this module declines them.
    OrbModule,
}

/// The full 40-id census of `Player.cs:10318-10808`, in the C# `else if`
/// chain's verbatim order. One row per id вЂ” the per-id witness map: the
/// `Tail`/`SplitIceBarrier` rows are handled by `apply_tail_effect_arm`,
/// the `OrbModule` rows by `buff_effects_orbs.rs::apply_orb_arm` (keep-one),
/// and the rest MUST return `false` here (their live path already exists вЂ”
/// a second grant would double-apply).
pub const TAIL_CENSUS: [(i32, TailOwner); 40] = [
    (94, TailOwner::PlayerScan),   // `:10318` Mana Sickness
    (396, TailOwner::Tail),        // `:10328` Mana Heat
    (95, TailOwner::OrbModule),    // `:10342` Beetle Defense I
    (96, TailOwner::OrbModule),    //          Beetle Defense II
    (97, TailOwner::OrbModule),    //          Beetle Defense III
    (170, TailOwner::OrbModule),   // `:10377` Solar Shield I
    (171, TailOwner::OrbModule),   //          Solar Shield II
    (172, TailOwner::OrbModule),   //          Solar Shield III
    (98, TailOwner::OrbModule),    // `:10408` Beetle Might I
    (99, TailOwner::OrbModule),    //          Beetle Might II
    (100, TailOwner::OrbModule),   //          Beetle Might III
    (176, TailOwner::OrbModule),   // `:10444` Nebula Mana I
    (177, TailOwner::OrbModule),   //          Nebula Mana II
    (178, TailOwner::OrbModule),   //          Nebula Mana III
    (173, TailOwner::OrbModule),   // `:10448` Nebula Life I
    (174, TailOwner::OrbModule),   //          Nebula Life II
    (175, TailOwner::OrbModule),   //          Nebula Life III
    (179, TailOwner::OrbModule),   // `:10453` Nebula Damage I
    (180, TailOwner::OrbModule),   //          Nebula Damage II
    (181, TailOwner::OrbModule),   //          Nebula Damage III
    (62, TailOwner::SplitIceBarrier), // `:10462` Ice Barrier
    (49, TailOwner::SummonArms),   // `:10486` Pygmy
    (83, TailOwner::SummonArms),   // `:10505` Raven
    (64, TailOwner::SummonArms),   // `:10521` Baby Slime
    (125, TailOwner::SummonArms),  // `:10537` Hornet
    (126, TailOwner::SummonArms),  // `:10553` Imp
    (133, TailOwner::SummonArms),  // `:10569` Spider
    (134, TailOwner::SummonArms),  // `:10585` Twins
    (135, TailOwner::SummonArms),  // `:10601` Pirate
    (214, TailOwner::SummonArms),  // `:10617` Vampire Frog
    (139, TailOwner::SummonArms),  // `:10633` Sharknado
    (140, TailOwner::SummonArms),  // `:10649` UFO
    (182, TailOwner::SummonArms),  // `:10665` Stardust Cell
    (213, TailOwner::SummonArms),  // `:10681` Bats of Light (Rainbow Crystal)
    (216, TailOwner::SummonArms),  // `:10697` Baby Bird (+respawn arm)
    (355, TailOwner::SummonArms),  // `:10729` Mushroom Boi
    (385, TailOwner::SummonArms),  // `:10745` Cattiva
    (393, TailOwner::SummonArms),  // `:10761` Clay Pot
    (394, TailOwner::SummonArms),  // `:10777` Forbidden
    (386, TailOwner::SummonArms),  // `:10793` Foxsparks
];

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> TailEffectContext {
        TailEffectContext {
            hp: 100,
            max_hp2: 200,
            beetle_defense: true,
            beetle_offense: true,
            set_solar: true,
            latest_mana_potion_damage_bonus: 0.2,
            latest_mana_potion_duration: 120.0,
            ..Default::default()
        }
    }

    /// The census witness: all 40 ids, one row per C# arm head вЂ” the
    /// Tail/Split rows dispatch here, the PlayerScan/SummonArms rows MUST
    /// decline (their live path exists; a true would double-apply).
    #[test]
    fn s1_e_7h_census_40_ids_dispatch_matches_ownership() {
        assert_eq!(TAIL_CENSUS.len(), 40);
        for (id, owner) in TAIL_CENSUS {
            let mut e = TailEffects::default();
            let handled = apply_tail_effect_arm(&mut e, id, 100, &ctx());
            let expected = matches!(owner, TailOwner::Tail | TailOwner::SplitIceBarrier);
            assert_eq!(handled, expected, "buff {id} ({owner:?})");
        }
        // Ids outside the block decline too (B's 144, C's 389).
        for id in [144, 389, 1, 0, 999] {
            assert!(!apply_tail_effect_arm(&mut TailEffects::default(), id, 100, &ctx()));
        }
    }

    /// 396 Mana Heat (`:10328-10341`): bonus Г— time/duration, per-slot add.
    #[test]
    fn s1_e_7h_buff_396_mana_heat_decays_linearly() {
        let mut e = TailEffects::default();
        assert!(apply_tail_effect_arm(&mut e, 396, 60, &ctx()));
        assert!((e.mana_heat_add - 0.2 * 60.0 / 120.0).abs() < 1e-6);
        assert!(!e.latest_mana_potion_duration_fix);
        // Full time в†’ the whole bonus; two slots add like the chain.
        let mut e2 = TailEffects::default();
        apply_tail_effect_arm(&mut e2, 396, 120, &ctx());
        apply_tail_effect_arm(&mut e2, 396, 120, &ctx());
        assert!((e2.mana_heat_add - 0.4).abs() < 1e-6);
    }

    /// 396's zero-duration guard (`:10331-10334`): the field is ASSIGNED 1
    /// (the fix flag) and the ratio divides by 1.
    #[test]
    fn s1_e_7h_buff_396_zero_duration_guard_assigns_one() {
        let c = TailEffectContext {
            latest_mana_potion_duration: 0.0,
            ..ctx()
        };
        let mut e = TailEffects::default();
        apply_tail_effect_arm(&mut e, 396, 60, &c);
        assert!(e.latest_mana_potion_duration_fix);
        assert!((e.mana_heat_add - 0.2 * 60.0).abs() < 1e-4);
        // A zero bonus adds nothing but still runs the guard.
        let c0 = TailEffectContext {
            latest_mana_potion_damage_bonus: 0.0,
            latest_mana_potion_duration: 0.0,
            ..ctx()
        };
        let mut e0 = TailEffects::default();
        apply_tail_effect_arm(&mut e0, 396, 60, &c0);
        assert!(e0.latest_mana_potion_duration_fix);
        assert_eq!(e0.mana_heat_add, 0.0);
    }

    /// 62 Ice Barrier (`:10462-10485`): the half-life `<=` gate, the flag,
    /// the light RGB and the 3-tick / 12-frame counter pair. The endurance
    /// half is NOT here (`buff_effects_boosters.rs::ice_barrier_arm` owns it вЂ”
    /// no double grant).
    #[test]
    fn s1_e_7h_buff_62_ice_barrier_flag_light_and_frames() {
        // Exactly half life gates ON (the C# `<=`).
        let mut e = TailEffects::default();
        assert!(apply_tail_effect_arm(&mut e, 62, 600, &ctx()));
        assert!(e.ice_barrier);
        assert_eq!(e.ice_barrier_light, Some([0.1, 0.2, 0.45]));
        assert_eq!(e.ice_barrier_frame_counter, Some(1));
        assert_eq!(e.ice_barrier_frame, Some(0));
        assert!(!e.delete_buff);
        // One above half gates OFF: DelBuff + rescan, no writes.
        let c = TailEffectContext { hp: 101, ..ctx() };
        let mut eo = TailEffects::default();
        apply_tail_effect_arm(&mut eo, 62, 600, &c);
        assert!(eo.delete_buff && eo.rescan_slot);
        assert!(!eo.ice_barrier && eo.ice_barrier_light.is_none());
        assert!(eo.ice_barrier_frame.is_none());
        // The counter rolls every 3 ticks: 2в†’0 with frame++, 11в†’0 wrap.
        let c2 = TailEffectContext { ice_barrier_frame_counter: 2, ice_barrier_frame: 5, ..ctx() };
        let mut e2 = TailEffects::default();
        apply_tail_effect_arm(&mut e2, 62, 600, &c2);
        assert_eq!(e2.ice_barrier_frame_counter, Some(0));
        assert_eq!(e2.ice_barrier_frame, Some(6));
        let cw = TailEffectContext { ice_barrier_frame_counter: 2, ice_barrier_frame: 11, ..ctx() };
        let mut ew = TailEffects::default();
        apply_tail_effect_arm(&mut ew, 62, 600, &cw);
        assert_eq!(ew.ice_barrier_frame_counter, Some(0));
        assert_eq!(ew.ice_barrier_frame, Some(0), "12 wraps to 0");
        // Counter 1в†’2 keeps the frame (the > 2 gate).
        let c1 = TailEffectContext { ice_barrier_frame_counter: 1, ice_barrier_frame: 7, ..ctx() };
        let mut e1 = TailEffects::default();
        apply_tail_effect_arm(&mut e1, 62, 600, &c1);
        assert_eq!(e1.ice_barrier_frame_counter, Some(2));
        assert_eq!(e1.ice_barrier_frame, Some(7));
    }

    /// 94 witness (`:10318-10327`): the dispatch DECLINES вЂ” the live arm
    /// is `player.rs` в†’ `potions::apply_mana_sickness_arm`; the accumulator
    /// stays untouched (a grant here would double the reduction).
    #[test]
    fn s1_e_7h_buff_94_is_witness_only() {
        let mut e = TailEffects::default();
        assert!(!apply_tail_effect_arm(&mut e, 94, 300, &ctx()));
        assert_eq!(e, TailEffects::default());
    }

    /// The 19 summon keep-alive witnesses (`:10486-10808`): every id
    /// declines here with NO accumulator write вЂ” the live path is
    /// `player.rs::SUMMON_BUFF_ARMS` (+216's respawn arm).
    #[test]
    fn s1_e_7h_summon_keep_alives_are_witness_only() {
        let summon_ids = [
            49, 83, 64, 125, 126, 133, 134, 135, 214, 139, 140, 182, 213, 216, 355, 385, 393,
            394, 386,
        ];
        assert_eq!(summon_ids.len(), 19);
        for id in summon_ids {
            let mut e = TailEffects::default();
            assert!(!apply_tail_effect_arm(&mut e, id, 100, &ctx()), "buff {id}");
            assert_eq!(e, TailEffects::default(), "buff {id} wrote nothing");
            assert_eq!(
                TAIL_CENSUS.iter().find(|(b, _)| *b == id).unwrap().1,
                TailOwner::SummonArms
            );
        }
    }

    /// RNG census witness: no arm takes an RNG parameter вЂ” the whole block
    /// is deterministic (the type signature IS the census; this test pins
    /// that a full 40-id sweep with fixed inputs is reproducible).
    #[test]
    fn s1_e_7h_block_is_rng_free_and_reproducible() {
        let run = || {
            let mut out = Vec::new();
            for (id, _) in TAIL_CENSUS {
                let mut e = TailEffects::default();
                apply_tail_effect_arm(&mut e, id, 2, &ctx());
                out.push(e);
            }
            out
        };
        assert_eq!(run(), run());
    }
}
