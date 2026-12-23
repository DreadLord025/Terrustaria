//! S1-E-7 wave H вЂ” the `Player.UpdateBuffs` post-debuff tail
//! (`Player.cs:10393-10883`, 40 buff ids between wave B's Electrified 144
//! `:10388-10392` and wave C's Trusty Cattiva 389 `:10884`).
//!
//! Disjoint-wave design (A owns `:9950-10123`, B `:10124-10392`, C
//! `:10884-11480`, D `:11481-12143` + the pet head): this module once held a
//! PURE effect table that matched one `buffType[j]` id and folded its MISSING
//! writes into a `TailEffects` accumulator, exactly like
//! the C# arm writes into the `Player` fields. NOTE (audit 4): the "wiring
//! rides the waves' merge step" step was never taken - a repo-wide grep finds
//! no production caller of `apply_tail_effect_arm`; the live 396/62 owners are
//! `buff_effects_boosters.rs::apply_booster_effect_arm` (routed from
//! `buff_frame_wiring.rs`'s `matches!(buff, 192 | 321 | 396 | 62)` arm), so the
//! dead duplicate 396/62 arms and the unused `TailEffects` accumulator were
//! removed (audit 4). This module is gated `#[cfg(test)]` in `main.rs`
//! and keeps only the 40-row `TAIL_CENSUS` ownership witness; the file stays
//! on disk so the `anchors.txt` rows (`pub const TAIL_CENSUS`) keep resolving.
//! Nothing here touches `BuffSlots` (`buffs.rs`).
//!
//! Already-ported ids in the range are WITNESS-ONLY here (the removed dispatch
//! returned `false` so no effect is applied twice):
//! - 94 Mana Sickness (`:10393-10402`) вЂ” `player.rs`'s scan arm в†’
//!   `potions::apply_mana_sickness_arm` (the `DebugOptions.ManaPotionDelay`
//!   mirror `:10395-10398` stays constants-off).
//! - The 18 lunar-orb ids 95-100 / 170-181 (`:10417-10536`) вЂ” KEEP-ONE:
//!   they route EXCLUSIVELY to `buff_effects_orbs.rs::apply_orb_arm`
//!   (`docs/research/W4-g27-orb-keep-one.md`); census-only here, the
//!   duplicated d74 orb arms are deleted.
//! - The 19 summon keep-alives 49вЂ¦386 (`:10561-10883`) вЂ”
//!   `player.rs::SUMMON_BUFF_ARMS` + `run_baby_bird_arm`; the
//!   `TAIL_CENSUS` table below pins the census per id.
//! - 62 Ice Barrier (`:10537-10560`) is wholly owned by
//!   `buff_effects_boosters.rs::ice_barrier_arm`: flag, `endurance += 0.25`
//!   (`:337`), the 3-tick / 12-frame pair, the light request
//!   (`player_lights.rs`) and the above-half-life `DelBuff(j); j--`.
//!
//! RNG census: the whole block draws NO `Main.rand` вЂ” the Ice Barrier frames
//! are deterministic. (The beetle-orb
//! VISUAL drift `UpdateArmorSets_Always_Beetle` `:16567-16568` draws two
//! `Next(-100, 101)` per orb per tick but sits OUTSIDE this range вЂ” the
//! unported draw family, recorded in ANALYSIS.)
//!
//! Per-tick lifecycle the wiring must honour (`ResetEffects`): `iceBarrier`
//! `:18547`, `manaHeat = 1f` `:18694` вЂ” both clear before `UpdateBuffs`
//! (`Player.cs:25672` в†’ `:25747`). The orb-tier/level assignments
//! (`beetleOrbs`/`beetleBuff`/`solarShields` `:18602-18606`, the nebula trio
//! `:18856`) belong to the keep-one orb module, `buff_effects_orbs.rs`.

/// Where a tail id's LIVE effect path lives (the census the tests read).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailOwner {
    /// 396 Mana Heat: live owner `buff_effects_boosters.rs::apply_booster_effect_arm`.
    Tail,
    /// `player.rs`'s inline buff scan (94 в†’ `potions::apply_mana_sickness_arm`).
    PlayerScan,
    /// `player.rs::SUMMON_BUFF_ARMS` (+ `run_baby_bird_arm` for 216).
    SummonArms,
    /// 62 Ice Barrier: live owner `buff_effects_boosters.rs::ice_barrier_arm`
    /// (flag, endurance, frame pair, light and DelBuff all there).
    SplitIceBarrier,
    /// The 18 lunar-orb ids (95-100 / 170-181) вЂ” `buff_effects_orbs.rs`'s
    /// `apply_orb_arm` is the sole owner (keep-one,
    /// `docs/research/W4-g27-orb-keep-one.md`); this module declines them.
    OrbModule,
}

/// The full 40-id census of `Player.cs:10393-10883`, in the C# `else if`
/// chain's verbatim order. One row per id вЂ” the per-id witness map:
/// 396/62 are owned by `buff_effects_boosters.rs`, the `OrbModule` rows by
/// `buff_effects_orbs.rs::apply_orb_arm` (keep-one), 94 by `player.rs` /
/// `potions.rs`, and the summon rows by `player.rs::SUMMON_BUFF_ARMS`.
pub const TAIL_CENSUS: [(i32, TailOwner); 40] = [
    (94, TailOwner::PlayerScan),   // `:10393` Mana Sickness
    (396, TailOwner::Tail),        // `:10403` Mana Heat
    (95, TailOwner::OrbModule),    // `:10417` Beetle Defense I
    (96, TailOwner::OrbModule),    //          Beetle Defense II
    (97, TailOwner::OrbModule),    //          Beetle Defense III
    (170, TailOwner::OrbModule),   // `:10452` Solar Shield I
    (171, TailOwner::OrbModule),   //          Solar Shield II
    (172, TailOwner::OrbModule),   //          Solar Shield III
    (98, TailOwner::OrbModule),    // `:10483` Beetle Might I
    (99, TailOwner::OrbModule),    //          Beetle Might II
    (100, TailOwner::OrbModule),   //          Beetle Might III
    (176, TailOwner::OrbModule),   // `:10519` Nebula Mana I
    (177, TailOwner::OrbModule),   //          Nebula Mana II
    (178, TailOwner::OrbModule),   //          Nebula Mana III
    (173, TailOwner::OrbModule),   // `:10523` Nebula Life I
    (174, TailOwner::OrbModule),   //          Nebula Life II
    (175, TailOwner::OrbModule),   //          Nebula Life III
    (179, TailOwner::OrbModule),   // `:10528` Nebula Damage I
    (180, TailOwner::OrbModule),   //          Nebula Damage II
    (181, TailOwner::OrbModule),   //          Nebula Damage III
    (62, TailOwner::SplitIceBarrier), // `:10537` Ice Barrier
    (49, TailOwner::SummonArms),   // `:10561` Pygmy
    (83, TailOwner::SummonArms),   // `:10580` Raven
    (64, TailOwner::SummonArms),   // `:10596` Baby Slime
    (125, TailOwner::SummonArms),  // `:10612` Hornet
    (126, TailOwner::SummonArms),  // `:10628` Imp
    (133, TailOwner::SummonArms),  // `:10644` Spider
    (134, TailOwner::SummonArms),  // `:10660` Twins
    (135, TailOwner::SummonArms),  // `:10676` Pirate
    (214, TailOwner::SummonArms),  // `:10692` Vampire Frog
    (139, TailOwner::SummonArms),  // `:10708` Sharknado
    (140, TailOwner::SummonArms),  // `:10724` UFO
    (182, TailOwner::SummonArms),  // `:10740` Stardust Cell
    (213, TailOwner::SummonArms),  // `:10756` Bats of Light (Rainbow Crystal)
    (216, TailOwner::SummonArms),  // `:10772` Baby Bird (+respawn arm)
    (355, TailOwner::SummonArms),  // `:10804` Mushroom Boi
    (385, TailOwner::SummonArms),  // `:10820` Cattiva
    (393, TailOwner::SummonArms),  // `:10836` Clay Pot
    (394, TailOwner::SummonArms),  // `:10852` Forbidden
    (386, TailOwner::SummonArms),  // `:10868` Foxsparks
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The census witness: all 40 ids, one row per C# arm head вЂ” no duplicate
    /// ids and the exact ownership split of the live paths (396/62 in
    /// `buff_effects_boosters.rs`, the 18 orb ids in `buff_effects_orbs.rs`,
    /// 94 in `player.rs`/`potions.rs`, the 19 keep-alives in
    /// `player.rs::SUMMON_BUFF_ARMS`).
    #[test]
    fn s1_e_7h_census_40_ids_ownership() {
        assert_eq!(TAIL_CENSUS.len(), 40);
        let mut ids: Vec<i32> = TAIL_CENSUS.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 40, "duplicate census id");
        let count = |owner: TailOwner| TAIL_CENSUS.iter().filter(|(_, o)| *o == owner).count();
        assert_eq!(count(TailOwner::PlayerScan), 1);
        assert_eq!(count(TailOwner::Tail), 1);
        assert_eq!(count(TailOwner::OrbModule), 18);
        assert_eq!(count(TailOwner::SplitIceBarrier), 1);
        assert_eq!(count(TailOwner::SummonArms), 19);
        let owner_of = |id: i32| TAIL_CENSUS.iter().find(|(b, _)| *b == id).unwrap().1;
        assert_eq!(owner_of(396), TailOwner::Tail); // `:10403` Mana Heat
        assert_eq!(owner_of(62), TailOwner::SplitIceBarrier); // `:10537` Ice Barrier
        assert_eq!(owner_of(94), TailOwner::PlayerScan); // `:10393` Mana Sickness
        // Ids outside the block (B's 144, C's 389) are not in the census.
        for id in [144, 389, 1, 0, 999] {
            assert!(TAIL_CENSUS.iter().all(|(b, _)| *b != id));
        }
    }

    /// The 19 summon keep-alive rows (`:10561-10883`) stay on their live path
    /// `player.rs::SUMMON_BUFF_ARMS` (+216's respawn arm).
    #[test]
    fn s1_e_7h_summon_keep_alives_are_witness_only() {
        let summon_ids = [
            49, 83, 64, 125, 126, 133, 134, 135, 214, 139, 140, 182, 213, 216, 355, 385, 393,
            394, 386,
        ];
        assert_eq!(summon_ids.len(), 19);
        for id in summon_ids {
            assert_eq!(
                TAIL_CENSUS.iter().find(|(b, _)| *b == id).unwrap().1,
                TailOwner::SummonArms
            );
        }
        assert_eq!(
            TAIL_CENSUS.iter().filter(|(_, o)| *o == TailOwner::SummonArms).count(),
            19
        );
    }
}
