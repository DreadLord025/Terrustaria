//! The armor set bonuses — `ArmorSetBonuses.Benefits` (`DataStructures/ArmorSetBonuses.cs:10-386`) +
//! `ArmorSetBonuses.Initialize` (`:392-484`)
//! and the defense consumer (`Player.Hurt`'s `statDefense * 0.5` reduction).
//! The scalar stat rows live in [`SET_STATS`]; the flag-only benefits
//! (Shadow/Crimson/Meteor/Frost's frostBurn/Molten's fireWalk + gated
//! buffImmune[24]/AshWood/Gladiator/Fossil/the ammo sets) ride the app-side
//! `armor_sets.rs` seam (S1-C-12 wave D).

/// `ArmorSetBonuses.Benefits.MetalTier1` (+2): the copper (89/80/76), the
/// ancient-copper (687/688/689), the iron (90/81/77) and the
/// ancient-iron-helmet (954/81/77) sets.
pub const METAL_TIER1: [(i32, i32, i32); 4] = [
    (89, 80, 76),
    (687, 688, 689),
    (90, 81, 77),
    (954, 81, 77),
];
/// `MetalTier2` (+3): the silver (91/82/78), the gold (92/83/79), the
/// ancient-silver (955/83/79) and the ancient-gold (690/691/692,
/// 693/694/695) sets.
pub const METAL_TIER2: [(i32, i32, i32); 5] = [
    (91, 82, 78),
    (92, 83, 79),
    (955, 83, 79),
    (690, 691, 692),
    (693, 694, 695),
];
/// `Benefits.Platinum` (+4): the platinum (696/697/698) set.
pub const PLATINUM: [(i32, i32, i32); 1] = [(696, 697, 698)];
/// `Benefits.Wood` (+1): the wood (727-729 and the variants) sets.
pub const WOOD: [(i32, i32, i32); 7] = [
    (727, 728, 729),
    (733, 734, 735),
    (730, 731, 732),
    (736, 737, 738),
    (924, 925, 926),
    (2509, 2510, 2511),
    (2512, 2513, 2514),
];

/// The set-bonus defense for an equipped `(head, body, legs)` triple — the
/// `statDefense +=` the benefit fns carry (`ArmorSetBonuses.cs:357-380`).
pub fn set_bonus_defense(head: i32, body: i32, legs: i32) -> i32 {
    if head <= 0 || body <= 0 || legs <= 0 {
        return 0;
    }
    let has = |set: &[(i32, i32, i32)]| {
        set.iter()
            .any(|(h, b, l)| *h == head && *b == body && *l == legs)
    };
    if has(&METAL_TIER1) {
        2
    } else if has(&METAL_TIER2) {
        3
    } else if has(&PLATINUM) {
        4
    } else if has(&WOOD) {
        1
    } else {
        0
    }
}

/// `Main.CalculateDamagePlayersTake` (`Main.cs:68008-68024`): the C# order is
/// `master` (`damage - defense`, `Main.cs:68011-68014`) → `expert`
/// (`damage - defense * 0.75`, `Main.cs:68015-68018`) → classic
/// (`damage - defense * 0.5`, `Main.cs:68010`). The caller passes the port's
/// `Player.buffs.master_mode` / `Player.buffs.expert_mode` (the difficulty
/// flags; the production writers are `npc.rs` / `world_sim/player.rs`). The
/// return stays the C# `double` `num2` (`Player.cs:38599`): NO int floor here,
/// only the `num < 1 -> 1` clamp the C# function already applies
/// (`Main.cs:68019-68022`). `Hurt` truncates the fraction at the endurance
/// step (`:38657`) and floors again at `:38733-38736`.
pub fn reduce_damage(damage: i32, defense: i32, master: bool, expert: bool) -> f64 {
    let num = if master {
        damage as f64 - defense as f64
    } else if expert {
        damage as f64 - defense as f64 * 0.75
    } else {
        damage as f64 - defense as f64 * 0.5
    };
    if num < 1.0 { 1.0 } else { num }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_metal_sets_map_to_their_tiers() {
        assert_eq!(set_bonus_defense(89, 80, 76), 2); // copper
        assert_eq!(set_bonus_defense(90, 81, 77), 2); // iron
        assert_eq!(set_bonus_defense(91, 82, 78), 3); // silver
        assert_eq!(set_bonus_defense(92, 83, 79), 3); // gold
        assert_eq!(set_bonus_defense(696, 697, 698), 4); // platinum
        assert_eq!(set_bonus_defense(727, 728, 729), 1); // wood
        // The mixed pieces: no bonus.
        assert_eq!(set_bonus_defense(89, 82, 76), 0);
        assert_eq!(set_bonus_defense(0, 0, 0), 0);
    }

    #[test]
    fn the_defense_reduction_keeps_the_csharp_double() {
        // `Main.cs:68010`: `Damage - Defense * 0.5` as a double; the function's
        // own `num < 1 -> 1` clamp (`:68019-68022`) — no int floor.
        assert_eq!(reduce_damage(20, 10, false, false), 15.0);
        assert_eq!(reduce_damage(12, 21, false, false), 1.5, "the fractional num2 survives");
        assert_eq!(reduce_damage(5, 5, false, false), 2.5);
        assert_eq!(reduce_damage(20, 44, false, false), 1.0, "the Calculate clamp");
        assert_eq!(reduce_damage(1, 40, false, false), 1.0);
    }

    /// F2-7 — `Main.cs:68015-68018`: `Main.expertMode` uses
    /// `Damage - Defense * 0.75`.
    #[test]
    fn f2_7_expert_uses_the_three_quarter_defense_arm() {
        assert_eq!(reduce_damage(20, 10, false, true), 12.5, "20 - 10*0.75");
        assert_eq!(reduce_damage(12, 12, false, true), 3.0, "12 - 12*0.75");
        assert_eq!(reduce_damage(12, 21, false, true), 1.0, "expert floor clamps");
        // The classic arm is unchanged by the difficulty flag.
        assert_eq!(reduce_damage(20, 10, false, false), 15.0);
    }

    /// `Main.cs:68011-68014`: the master arm is `Damage - Defense` and is
    /// checked BEFORE the expert arm (`if (masterMode) ... else if (expertMode)`).
    #[test]
    fn master_uses_the_full_defense_arm_before_expert() {
        assert_eq!(reduce_damage(20, 10, true, false), 10.0, "20 - 10");
        assert_eq!(reduce_damage(12, 21, true, false), 1.0, "master floor clamps");
        // Master wins when both flags are set (C# checks masterMode first).
        assert_eq!(reduce_damage(20, 10, true, true), 10.0);
    }

    // -----------------------------------------------------------------------
    // S1-C-12 wave D — the cartesian-product registrations
    // (`ArmorSetBonus.Builder.Set(int[], int[], int[])`,
    // `ArmorSetBonus.cs:98-126`): the ancient pieces mix freely with the
    // regular ones. The pre-wave-D tables carried only the same-vintage
    // triples; these pin the full expansions.
    // -----------------------------------------------------------------------

    /// `ArmorSetBonuses.cs:438` — the Jungle set's 2×2×2 product: every mix
    /// of the regular (228/229/230) and ancient (960/961/962) pieces grants
    /// `manaCost -= 0.16f` (`Benefits.Jungle`, `:278-281`).
    #[test]
    fn s1_c_12d_the_jungle_set_mixes_regular_and_ancient_pieces() {
        for head in [228, 960] {
            for body in [229, 961] {
                for legs in [230, 962] {
                    let (name, stats) =
                        set_stats(head, body, legs).expect("the mixed jungle triple");
                    assert_eq!(name, "Jungle");
                    assert_eq!(stats.mana_cost, -0.16);
                }
            }
        }
        // A foreign piece breaks the set.
        assert!(set_stats(228, 229, 233).is_none());
    }

    /// `ArmorSetBonuses.cs:441` — the Mining set's 3×2×2 product: the three
    /// helmets (88 Mining, 5588 UpgradedMining/Prospector, 4008 Ultrabright
    /// — `ItemID.cs`) against the two bodies (410/5589) and legs (411/5590)
    /// — `pickSpeed -= 0.1f` (`Benefits.Mining`, `:299-302`).
    #[test]
    fn s1_c_12d_the_mining_set_expands_all_twelve_triples() {
        for head in [88, 5588, 4008] {
            for body in [410, 5589] {
                for legs in [411, 5590] {
                    let (name, stats) =
                        set_stats(head, body, legs).expect("the mixed mining triple");
                    assert_eq!(name, "Mining");
                    assert_eq!(stats.pick_speed, 0.1);
                }
            }
        }
        assert!(set_stats(88, 410, 233).is_none());
    }

    /// `ArmorSetBonuses.cs:440` — the Snow set's 2×2×2 product: every mix of
    /// the regular (803/804/805) and ancient (978/979/980) pieces grants the
    /// Chilled 46 + Frozen 47 immunity (`Benefits.Snow`, `:293-297`).
    #[test]
    fn s1_c_12d_the_snow_set_mixes_regular_and_ancient_pieces() {
        for head in [803, 978] {
            for body in [804, 979] {
                for legs in [805, 980] {
                    assert_eq!(
                        set_buff_immunity(head, body, legs),
                        &[46, 47],
                        "the mixed snow triple ({head}, {body}, {legs})"
                    );
                }
            }
        }
        assert!(set_buff_immunity(803, 804, 233).is_empty());
        // The Molten `buffImmune[24]` row is gated on
        // `!vampireBurningInSunlight` (`:287-290`) and rides the app-side
        // seam — this ungated table must NOT carry it (no double-apply).
        assert!(set_buff_immunity(231, 232, 233).is_empty());
        assert!(set_buff_immunity(231, 232, 980).is_empty());
    }

    #[test]
    fn the_whip_armor_rows_carry_their_range_and_speed() {
        // The Tiki head (1159) adds +0.1 reach (`Player.cs:13941`); the
        // Stardust body/legs (3382/3383) add +0.15 (`:13966`).
        assert_eq!(armor_stats(1159).unwrap().whip_range, 0.1);
        assert_eq!(armor_stats(3382).unwrap().whip_range, 0.15);
        assert_eq!(armor_stats(3383).unwrap().whip_range, 0.15);
        // The Tiki set adds +0.2 reach (`ArmorSetBonuses.cs:15`).
        let (name, tiki) = set_stats(1159, 1160, 1161).unwrap();
        assert_eq!(name, "Tiki");
        assert_eq!(tiki.whip_range, 0.2);
        assert_eq!(tiki.max_minions, 1);
        // The Obsidian Outlaw set: +0.3 reach, ×1/1.15 use-time, +0.15 minion
        // damage (`ArmorSetBonuses.cs:120-127`).
        let (name, outlaw) = set_stats(3266, 3267, 3268).unwrap();
        assert_eq!(name, "ObsidianOutlaw");
        assert_eq!(outlaw.whip_range, 0.3);
        assert!((outlaw.whip_use_time_mult - 1.0 / 1.15).abs() < 1e-6);
        assert_eq!(outlaw.minion_damage, 0.15);
        // A non-whip set leaves the defaults (1.0 use-time, 0 reach).
        let (_, necro) = set_stats(151, 152, 153).unwrap();
        assert_eq!(necro.whip_range, 0.0);
        assert_eq!(necro.whip_use_time_mult, 1.0);
    }

    /// F4-8/F4-9/F4-12/F4-16 — the regenerated per-piece rows and the
    /// Chlorophyte melee set carry the C# scalars.
    #[test]
    fn f4_armor_stats_carry_crit_damage_and_multipliers() {
        // F4-8 — Solar Flare Helmet (2763) +26 melee crit (`Player.cs:13972`).
        assert_eq!(armor_stats(2763).unwrap().melee_crit, 26);
        // F4-8 — a sample of the restored crit rows.
        assert_eq!(armor_stats(231).unwrap().melee_crit, 7);
        assert_eq!(armor_stats(373).unwrap().ranged_crit, 10);
        assert_eq!(armor_stats(371).unwrap().magic_crit, 9);
        assert_eq!(armor_stats(685).unwrap().melee_crit, 11);
        assert_eq!(armor_stats(1001).unwrap().melee_crit, 6);
        // F4-9 — the missing damage/speed rows.
        assert_eq!(armor_stats(124).unwrap().magic_damage, 0.09);
        assert_eq!(armor_stats(152).unwrap().ranged_damage, 0.05);
        assert_eq!(armor_stats(793).unwrap().minion_damage, 0.03);
        assert_eq!(armor_stats(961).unwrap().magic_damage, 0.06);
        assert_eq!(armor_stats(1160).unwrap().minion_damage, 0.1);
        assert_eq!(armor_stats(2371).unwrap().minion_damage, 0.05);
        assert_eq!(armor_stats(5001).unwrap().move_speed, 0.25);
        // F4-12 — the Shroomite ammo multipliers + ranged crit.
        let head = armor_stats(1546).unwrap();
        assert_eq!(head.ranged_crit, 5);
        assert!((head.arrow_damage - 1.12).abs() < 1e-6);
        assert!((head.bullet_damage - 1.0).abs() < 1e-6);
        assert!((armor_stats(1547).unwrap().bullet_damage - 1.12).abs() < 1e-6);
        assert!((armor_stats(1548).unwrap().rocket_damage - 1.12).abs() < 1e-6);
        // F4-16 — Chlorophyte melee: +5% endurance.
        let (name, ch) = set_stats(1001, 1004, 1005).expect("the ChlorophyteMelee triple");
        assert_eq!(name, "ChlorophyteMelee");
        assert!((ch.endurance - 0.05).abs() < 1e-6);
        // Sanity: no duplicate ids in the table.
        let mut ids: Vec<u16> = ARMOR_STATS.iter().map(|(id, _)| *id).collect();
        let len = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), len, "ARMOR_STATS has no duplicate ids");
    }
}

// ---------------------------------------------------------------------------
// The stat halves of the set benefits
// ---------------------------------------------------------------------------

/// The `Player`-scalar effects of a completed set — only the rows of
/// `ArmorSetBonuses.Benefits` (`DataStructures/ArmorSetBonuses.cs:10-386`)
/// whose targets the port models. Flag rows (`shadowArmor`, `fireWalk`,
/// `buffImmune`, `ammoCost80`, `spaceGun`, `onHitDodge`, the Beetle/Solar/
/// Vortex machinery) belong to their own systems and are not represented
/// here — the wave-D flag benefits ride the app-side `armor_sets.rs` seam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetStats {
    pub melee_damage: f32,
    pub ranged_damage: f32,
    pub magic_damage: f32,
    pub minion_damage: f32,
    pub melee_crit: i32,
    pub ranged_crit: i32,
    pub magic_crit: i32,
    pub move_speed: f32,
    pub melee_speed: f32,
    /// `Player.pickSpeed -= 0.1f` in the C# — the port stores the bonus with the
    /// opposite sign (`pick_speed_bonus`, the fed tiers' convention).
    pub pick_speed: f32,
    pub mana_max: i32,
    pub max_minions: i32,
    pub dash_type: i32,
    /// `Player.manaCost -= x` (the casters' set bonuses).
    pub mana_cost: f32,
    /// `Player.whipRangeMultiplier += x` (the Tiki head `Player.cs:13941`,
    /// the Stardust body/legs `:13966`, the Tiki set
    /// `ArmorSetBonuses.cs:15`, the Obsidian Outlaw set `:123`) — S1-P-i27
    /// wired the consumer (the whip sweep, `Projectile.cs:49161`);
    /// gate-merged with i24's identical field.
    pub whip_range: f32,
    /// `Player.endurance += x` (the Turtle/Chlorophyte/Solar rows).
    pub endurance: f32,
    /// `Player.thorns` / `turtleThorns` / `cactusThorns` (the Turtle and
    /// Cactus sets).
    pub thorns: f32,
    pub turtle_thorns: bool,
    pub cactus_thorns: bool,
    /// `Player.whipUseTimeMultiplier *= x` — a MULTIPLIER (1.0 = no change),
    /// the Obsidian Outlaw set's `1/1.15` (`ArmorSetBonuses.cs:124-126`).
    pub whip_use_time_mult: f32,
    /// `Player.arrowDamage *= x` (Shroomite Headgear 1546, `Player.cs:13786`).
    /// A MULTIPLIER (1.0 = no change).
    pub arrow_damage: f32,
    /// `Player.bulletDamage *= x` (Shroomite Mask 1547, `Player.cs:13791`).
    pub bullet_damage: f32,
    /// `Player.rocketDamage *= x` (Shroomite Helmet 1548, `Player.cs:13796`).
    pub rocket_damage: f32,
}

const fn stats() -> SetStats {
    SetStats {
        melee_damage: 0.0,
        ranged_damage: 0.0,
        magic_damage: 0.0,
        minion_damage: 0.0,
        melee_crit: 0,
        ranged_crit: 0,
        magic_crit: 0,
        move_speed: 0.0,
        melee_speed: 0.0,
        pick_speed: 0.0,
        mana_max: 0,
        max_minions: 0,
        dash_type: 0,
        mana_cost: 0.0,
        whip_range: 0.0,
        endurance: 0.0,
        thorns: 0.0,
        turtle_thorns: false,
        cactus_thorns: false,
        whip_use_time_mult: 1.0,
        arrow_damage: 1.0,
        bullet_damage: 1.0,
        rocket_damage: 1.0,
    }
}

/// Neutral base = `stats()` (the multiplier fields are 1.0, not 0.0).
impl Default for SetStats {
    fn default() -> Self {
        stats()
    }
}

/// `(name, (head, body, legs), stats)` — the registration triples of
/// `ArmorSetBonuses.Initialize` (`:392-484`) for the sets whose benefit is a
/// scalar stat. A `0` triple field is a don't-care wildcard, exactly like the
/// C# `TryCounting` (`ArmorSetBonus.cs:189-199`); the Wizard Hat/Magic Hat
/// pairs use it for the unneeded legs slot, so any greaves complete the set.
pub const SET_STATS: &[(&str, (i32, i32, i32), SetStats)] = &[
    // `:415` Benefits.Necro — `rangedCrit += 10`.
    (
        "Necro",
        (151, 152, 153),
        SetStats { ranged_crit: 10, ..stats() },
    ),
    (
        "Necro",
        (959, 152, 153),
        SetStats { ranged_crit: 10, ..stats() },
    ),
    // `:411` Benefits.Pumpkin — every damage class `+= 0.1f`.
    (
        "Pumpkin",
        (1731, 1732, 1733),
        SetStats {
            melee_damage: 0.1,
            ranged_damage: 0.1,
            magic_damage: 0.1,
            minion_damage: 0.1,
            ..stats()
        },
    ),
    // `:413` Benefits.Ninja — `moveSpeed += 0.2f`.
    (
        "Ninja",
        (256, 257, 258),
        SetStats { move_speed: 0.2, ..stats() },
    ),
    // `:418-424` Benefits.Wizard (head-only rows).
    (
        "Wizard",
        (238, 1282, 0),
        SetStats { magic_crit: 10, ..stats() },
    ),
    (
        "Wizard",
        (238, 1283, 0),
        SetStats { magic_crit: 10, ..stats() },
    ),
    (
        "Wizard",
        (238, 1284, 0),
        SetStats { magic_crit: 10, ..stats() },
    ),
    (
        "Wizard",
        (238, 1285, 0),
        SetStats { magic_crit: 10, ..stats() },
    ),
    (
        "Wizard",
        (238, 1286, 0),
        SetStats { magic_crit: 10, ..stats() },
    ),
    (
        "Wizard",
        (238, 1287, 0),
        SetStats { magic_crit: 10, ..stats() },
    ),
    (
        "Wizard",
        (238, 2279, 0),
        SetStats { magic_crit: 10, ..stats() },
    ),
    (
        "Wizard",
        (238, 4256, 0),
        SetStats { magic_crit: 10, ..stats() },
    ),
    // `:425-431` Benefits.MagicHat — `statManaMax2 += 60`.
    (
        "MagicHat",
        (2275, 1282, 0),
        SetStats { mana_max: 60, ..stats() },
    ),
    (
        "MagicHat",
        (2275, 1283, 0),
        SetStats { mana_max: 60, ..stats() },
    ),
    (
        "MagicHat",
        (2275, 1284, 0),
        SetStats { mana_max: 60, ..stats() },
    ),
    (
        "MagicHat",
        (2275, 1285, 0),
        SetStats { mana_max: 60, ..stats() },
    ),
    (
        "MagicHat",
        (2275, 1286, 0),
        SetStats { mana_max: 60, ..stats() },
    ),
    (
        "MagicHat",
        (2275, 1287, 0),
        SetStats { mana_max: 60, ..stats() },
    ),
    (
        "MagicHat",
        (2275, 2279, 0),
        SetStats { mana_max: 60, ..stats() },
    ),
    (
        "MagicHat",
        (2275, 4256, 0),
        SetStats { mana_max: 60, ..stats() },
    ),
    // `:434` Benefits.SpectreHealing — `magicDamage -= 0.4f` (`:255-259`;
    // the `ghostHeal` flag half rides the app-side `armor_sets.rs` seam —
    // its consumer is the PVE damage walk's heal-orb spawn, W4-d6 residual).
    (
        "SpectreHealing",
        (1503, 1504, 1505),
        SetStats { magic_damage: -0.4, ..stats() },
    ),
    // `:435` Benefits.SpectreDamage is flag-only (`ghostHurt`, `:261-264`)
    // — no SET_STATS row, like Crimson/Meteor; the app seam's SETS carries it.
    // `:439` Benefits.Molten — `meleeDamage += 0.1f` (`:283-291`; the
    // `fireWalk` and the GATED `buffImmune[24]` halves ride the app-side
    // `armor_sets.rs` seam — the gate needs the player flag).
    (
        "Molten",
        (231, 232, 233),
        SetStats { melee_damage: 0.1, ..stats() },
    ),
    // `:437` Benefits.Frost — `meleeDamage += 0.1f; rangedDamage += 0.1f`
    // (`:271-276`; the `frostBurn` flag half rides the app-side seam — its
    // on-hit consumers are unported, ANALYSIS "S1-C-12 wave D").
    (
        "Frost",
        (684, 685, 686),
        SetStats { melee_damage: 0.1, ranged_damage: 0.1, ..stats() },
    ),
    // `:441` Benefits.Mining — `pickSpeed -= 0.1f` (the port's bonus is the
    // negation). The registration is `Set(new int[3]{88,5588,4008},
    // new int[2]{410,5589}, new int[2]{411,5590})` — the array overload's
    // cartesian product (`ArmorSetBonus.cs:98-126`): 12 triples.
    (
        "Mining",
        (88, 410, 411),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (88, 410, 5590),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (88, 5589, 411),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (88, 5589, 5590),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (5588, 410, 411),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (5588, 410, 5590),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (5588, 5589, 411),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (5588, 5589, 5590),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (4008, 410, 411),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (4008, 410, 5590),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (4008, 5589, 411),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    (
        "Mining",
        (4008, 5589, 5590),
        SetStats { pick_speed: 0.1, ..stats() },
    ),
    // `:449` Benefits.CobaltMelee — `meleeSpeed += 0.15f`.
    (
        "CobaltMelee",
        (372, 374, 375),
        SetStats { melee_speed: 0.15, ..stats() },
    ),
    // `:452` Benefits.MythrilMelee — `meleeCrit += 10`.
    (
        "MythrilMelee",
        (377, 379, 380),
        SetStats { melee_crit: 10, ..stats() },
    ),
    // `:455` Benefits.AdamantiteMelee — `meleeSpeed += 0.2f; moveSpeed += 0.2f`.
    (
        "AdamantiteMelee",
        (401, 403, 404),
        SetStats { melee_speed: 0.2, move_speed: 0.2, ..stats() },
    ),
    // `:465` Benefits.CrystalAssassin — every class `+= 0.1f`, every crit
    // `+= 10`, `dashType = 5`.
    (
        "CrystalAssassin",
        (4982, 4983, 4984),
        SetStats {
            melee_damage: 0.1,
            ranged_damage: 0.1,
            magic_damage: 0.1,
            minion_damage: 0.1,
            melee_crit: 10,
            ranged_crit: 10,
            magic_crit: 10,
            dash_type: 5,
            ..stats()
        },
    ),
    // `:466` Benefits.Tiki — `maxMinions++` + `whipRangeMultiplier +=
    // 0.2f` (`:15`; S1-P-i27 wired the whip sweep's consumer).
    (
        "Tiki",
        (1159, 1160, 1161),
        SetStats { max_minions: 1, whip_range: 0.2, ..stats() },
    ),
    // S1-P-i25 — `:463` Benefits.HallowedSummoner (`:227-231`):
    // `maxMinions += 2` (the `onHitDodge` half has no port consumer). The
    // registration is `Set(new int[2]{4873,4899}, new int[2]{551,4900},
    // new int[2]{552,4901})` — the array overload's cartesian product
    // (`ArmorSetBonus.cs:98-126`): the ancient hallowed pieces (4899/4900/
    // 4901) mix freely with the regular ones, 8 triples.
    (
        "HallowedSummoner",
        (4873, 551, 552),
        SetStats { max_minions: 2, ..stats() },
    ),
    (
        "HallowedSummoner",
        (4873, 551, 4901),
        SetStats { max_minions: 2, ..stats() },
    ),
    (
        "HallowedSummoner",
        (4873, 4900, 552),
        SetStats { max_minions: 2, ..stats() },
    ),
    (
        "HallowedSummoner",
        (4873, 4900, 4901),
        SetStats { max_minions: 2, ..stats() },
    ),
    (
        "HallowedSummoner",
        (4899, 551, 552),
        SetStats { max_minions: 2, ..stats() },
    ),
    (
        "HallowedSummoner",
        (4899, 551, 4901),
        SetStats { max_minions: 2, ..stats() },
    ),
    (
        "HallowedSummoner",
        (4899, 4900, 552),
        SetStats { max_minions: 2, ..stats() },
    ),
    (
        "HallowedSummoner",
        (4899, 4900, 4901),
        SetStats { max_minions: 2, ..stats() },
    ),
    // S1-P-i25 — `:443` Benefits.ChlorophyteSummon (`:136-141`):
    // `maxMinions += 2` (the `AddBuff(60,5)` leaf-crystal half and the
    // `setChlorophyte` flag ride the app-side set seam, `apply_armor_set_bonuses`).
    // The concrete triple (5524 chlorophyte headgear, 1004 shirt, 1005 greaves).
    (
        "ChlorophyteSummon",
        (5524, 1004, 1005),
        SetStats { max_minions: 2, ..stats() },
    ),
    // F4-16 — `:442`/`ArmorSetBonuses.cs:129-134` Benefits.ChlorophyteMelee:
    // `AddBuff(60, 5); setChlorophyte = true; endurance += 0.05f`. The buff +
    // flag ride the app seam; the 5% damage reduction is this scalar row.
    (
        "ChlorophyteMelee",
        (1001, 1004, 1005),
        SetStats { endurance: 0.05, ..stats() },
    ),
    // `:467` Benefits.Spooky — `minionDamage += 0.25f`.
    (
        "Spooky",
        (1832, 1833, 1834),
        SetStats { minion_damage: 0.25, ..stats() },
    ),
    // `:469` Benefits.Spider — `minionDamage += 0.12f`.
    (
        "Spider",
        (2370, 2371, 2372),
        SetStats { minion_damage: 0.12, ..stats() },
    ),
    // `:483` Benefits.ObsidianOutlaw (`ArmorSetBonuses.cs:120-127`):
    // `minionDamage += 0.15f`, `whipRangeMultiplier += 0.3f`,
    // `whipUseTimeMultiplier *= 1/1.15`.
    (
        "ObsidianOutlaw",
        (3266, 3267, 3268),
        SetStats {
            minion_damage: 0.15,
            whip_range: 0.3,
            whip_use_time_mult: 1.0 / 1.15,
            ..stats()
        },
    ),
    // `:159` Benefits.Turtle — `endurance += 0.15f; thorns = 1f;
    // turtleThorns = true`.
    (
        "Turtle",
        (1316, 1317, 1318),
        SetStats {
            endurance: 0.15,
            thorns: 1.0,
            turtle_thorns: true,
            ..stats()
        },
    ),
    // `:446` Benefits.Cactus — `cactusThorns = true`.
    (
        "Cactus",
        (894, 895, 896),
        SetStats { cactus_thorns: true, ..stats() },
    ),
    // `:438` Benefits.Jungle — `manaCost -= 0.16f` (`:278-281`). The
    // registration is `Set(new int[2]{228,960}, new int[2]{229,961},
    // new int[2]{230,962})` — `Builder.Set`'s array overload expands the
    // cartesian product (`ArmorSetBonus.cs:98-126`), so the ancient-jungle
    // pieces (960/961/962) mix freely with the regular ones: 8 triples.
    (
        "Jungle",
        (228, 229, 230),
        SetStats { mana_cost: -0.16, ..stats() },
    ),
    (
        "Jungle",
        (228, 229, 962),
        SetStats { mana_cost: -0.16, ..stats() },
    ),
    (
        "Jungle",
        (228, 961, 230),
        SetStats { mana_cost: -0.16, ..stats() },
    ),
    (
        "Jungle",
        (228, 961, 962),
        SetStats { mana_cost: -0.16, ..stats() },
    ),
    (
        "Jungle",
        (960, 229, 230),
        SetStats { mana_cost: -0.16, ..stats() },
    ),
    (
        "Jungle",
        (960, 229, 962),
        SetStats { mana_cost: -0.16, ..stats() },
    ),
    (
        "Jungle",
        (960, 961, 230),
        SetStats { mana_cost: -0.16, ..stats() },
    ),
    (
        "Jungle",
        (960, 961, 962),
        SetStats { mana_cost: -0.16, ..stats() },
    ),
    // `:448` Benefits.CobaltCaster — `manaCost -= 0.14f`.
    (
        "CobaltCaster",
        (371, 374, 375),
        SetStats { mana_cost: -0.14, ..stats() },
    ),
    // `:451` Benefits.MythrilCaster — `manaCost -= 0.17f`.
    (
        "MythrilCaster",
        (376, 379, 380),
        SetStats { mana_cost: -0.17, ..stats() },
    ),
    // `:454` Benefits.AdamantiteCaster — `manaCost -= 0.19f`.
    (
        "AdamantiteCaster",
        (400, 403, 404),
        SetStats { mana_cost: -0.19, ..stats() },
    ),
    // `:468` Benefits.Bee — `minionDamage += 0.1f`.
    (
        "Bee",
        (2361, 2362, 2363),
        SetStats { minion_damage: 0.1, ..stats() },
    ),
];

/// `ArmorSetBonuses.Benefits`' UNGATED immunity rows: the Snow set's
/// `buffImmune[46]` and `buffImmune[47]` (`ArmorSetBonuses.cs:293-297`).
/// Returns the debuff ids the completed set makes the player immune to.
///
/// The Snow registration (`:440`) is `Set(new int[2]{803,978},
/// new int[2]{804,979}, new int[2]{805,980})` — the array overload's cartesian
/// product (`ArmorSetBonus.cs:98-126`): the ancient pieces (978/979/980) mix
/// freely with the regular ones, 8 triples.
///
/// The Molten `buffImmune[24]` row (`:287-290`) is GATED on
/// `!vampireBurningInSunlight` and therefore does NOT live here — the gate
/// needs the player flag, so the row rides the app-side `armor_sets.rs`
/// seam (`SetFlag::MoltenFireImmune`, S1-C-12 wave D). The flag's granter
/// (`VampireSeedSunlightExposure`, `Player.cs:28904-28951`) is unported and
/// never set, so the gate always passes today (ANALYSIS "S1-C-12 wave D").
pub fn set_buff_immunity(head: i32, body: i32, legs: i32) -> &'static [i32] {
    const SNOW: [(i32, i32, i32); 8] = [
        (803, 804, 805),
        (803, 804, 980),
        (803, 979, 805),
        (803, 979, 980),
        (978, 804, 805),
        (978, 804, 980),
        (978, 979, 805),
        (978, 979, 980),
    ];
    if SNOW.contains(&(head, body, legs)) {
        &[46, 47]
    } else {
        &[]
    }
}

/// `ArmorSetBonuses.GetCompleteSet` (`:512-531`) over [`SET_STATS`]: the
/// benefit of the worn triple, if the port models one. `head`/`body`/`legs`
/// are the raw item ids (0 = empty slot).
pub fn set_stats(head: i32, body: i32, legs: i32) -> Option<(&'static str, SetStats)> {
    SET_STATS
        .iter()
        .find(|(_, (h, b, l), _)| {
            // `ArmorSetBonus.TryCounting` (`:189-199`) only counts a set part
            // whose registration id is non-zero, so a `0` triple field is a
            // don't-care wildcard (Wizard/Magic Hat legs, `:418-431`).
            (*h == 0 || *h == head) && (*b == 0 || *b == body) && (*l == 0 || *l == legs)
        })
        .map(|(name, _, stats)| (*name, *stats))
}

/// The per-piece stat rows of `GrantArmorBenefits`' `switch (armorPiece.type)`
/// (`Player.cs:13189-14038`) — the damage/crit/speed scalars every ported armor
/// piece adds while worn. The `manaCost` rows are in `Player::update`'s piece
/// match (they predate this table) and the `maxMinions` rows belong to
/// `grant_summon_caps`, so neither appears here.
pub const ARMOR_STATS: &[(u16, SetStats)] = &[
    // F4-8/F4-9 — regenerated verbatim from `Player.GrantArmorBenefits`'
    // `switch (armorPiece.type)` (`Player.cs:13189-14038`): the per-piece
    // damage/crit/speed rows the equip fold consumes. `manaCost`/`statManaMax2`
    // and `maxMinions`/`maxTurrets` stay in their own seams; `pickSpeed -= 0.1`
    // is stored as the positive port bonus (+0.1). The three Shroomite ammo
    // rows carry the `*Damage *= 1.12` multiplier halves.
    (100, SetStats { melee_crit: 5, ranged_crit: 5, magic_crit: 5, ..stats() }),
    (101, SetStats { melee_crit: 5, ranged_crit: 5, magic_crit: 5, ..stats() }),
    (102, SetStats { melee_crit: 5, ranged_crit: 5, magic_crit: 5, ..stats() }),
    (123, SetStats { magic_damage: 0.09, ..stats() }),
    (124, SetStats { magic_damage: 0.09, ..stats() }),
    (125, SetStats { magic_damage: 0.09, ..stats() }),
    (151, SetStats { ranged_damage: 0.05, ..stats() }),
    (152, SetStats { ranged_damage: 0.05, ..stats() }),
    (153, SetStats { ranged_damage: 0.05, ..stats() }),
    (228, SetStats { magic_crit: 6, ..stats() }),
    (229, SetStats { magic_damage: 0.06, ..stats() }),
    (230, SetStats { magic_crit: 6, ..stats() }),
    (231, SetStats { melee_crit: 7, ..stats() }),
    (232, SetStats { melee_damage: 0.07, ..stats() }),
    (233, SetStats { melee_speed: 0.07, ..stats() }),
    (238, SetStats { magic_damage: 0.05, ..stats() }),
    (256, SetStats { melee_crit: 3, ranged_crit: 3, magic_crit: 3, ..stats() }),
    (257, SetStats { melee_crit: 3, ranged_crit: 3, magic_crit: 3, ..stats() }),
    (258, SetStats { melee_crit: 3, ranged_crit: 3, magic_crit: 3, ..stats() }),
    (371, SetStats { magic_damage: 0.1, magic_crit: 9, ..stats() }),
    (372, SetStats { melee_damage: 0.15, move_speed: 0.1, ..stats() }),
    (373, SetStats { ranged_damage: 0.1, ranged_crit: 10, ..stats() }),
    (374, SetStats { melee_crit: 5, ranged_crit: 5, magic_crit: 5, ..stats() }),
    (375, SetStats { melee_damage: 0.03, ranged_damage: 0.03, magic_damage: 0.03, minion_damage: 0.03, move_speed: 0.1, ..stats() }),
    (376, SetStats { magic_damage: 0.15, ..stats() }),
    (377, SetStats { melee_damage: 0.1, melee_crit: 8, ..stats() }),
    (378, SetStats { ranged_damage: 0.12, ranged_crit: 7, ..stats() }),
    (379, SetStats { melee_damage: 0.07, ranged_damage: 0.07, magic_damage: 0.07, minion_damage: 0.07, ..stats() }),
    (380, SetStats { melee_crit: 10, ranged_crit: 10, magic_crit: 10, ..stats() }),
    (400, SetStats { magic_damage: 0.12, magic_crit: 12, ..stats() }),
    (401, SetStats { melee_damage: 0.14, melee_crit: 7, ..stats() }),
    (402, SetStats { ranged_damage: 0.14, ranged_crit: 10, ..stats() }),
    (403, SetStats { melee_damage: 0.08, ranged_damage: 0.08, magic_damage: 0.08, minion_damage: 0.08, ..stats() }),
    (404, SetStats { melee_crit: 7, ranged_crit: 7, magic_crit: 7, move_speed: 0.05, ..stats() }),
    (410, SetStats { pick_speed: 0.1, ..stats() }),
    (411, SetStats { pick_speed: 0.1, ..stats() }),
    (551, SetStats { melee_crit: 7, ranged_crit: 7, magic_crit: 7, ..stats() }),
    (552, SetStats { melee_damage: 0.07, ranged_damage: 0.07, magic_damage: 0.07, minion_damage: 0.07, move_speed: 0.08, ..stats() }),
    (553, SetStats { ranged_damage: 0.15, ranged_crit: 8, ..stats() }),
    (558, SetStats { magic_damage: 0.12, magic_crit: 12, ..stats() }),
    (559, SetStats { melee_damage: 0.1, melee_crit: 10, melee_speed: 0.1, ..stats() }),
    (684, SetStats { melee_damage: 0.16, ranged_damage: 0.16, ..stats() }),
    (685, SetStats { melee_crit: 11, ranged_crit: 11, ..stats() }),
    (686, SetStats { move_speed: 0.08, melee_speed: 0.1, ..stats() }),
    (792, SetStats { melee_damage: 0.03, ranged_damage: 0.03, magic_damage: 0.03, minion_damage: 0.03, ..stats() }),
    (793, SetStats { melee_damage: 0.03, ranged_damage: 0.03, magic_damage: 0.03, minion_damage: 0.03, ..stats() }),
    (794, SetStats { melee_damage: 0.03, ranged_damage: 0.03, magic_damage: 0.03, minion_damage: 0.03, ..stats() }),
    (956, SetStats { melee_crit: 5, ranged_crit: 5, magic_crit: 5, ..stats() }),
    (957, SetStats { melee_crit: 5, ranged_crit: 5, magic_crit: 5, ..stats() }),
    (958, SetStats { melee_crit: 5, ranged_crit: 5, magic_crit: 5, ..stats() }),
    (959, SetStats { ranged_damage: 0.05, ..stats() }),
    (960, SetStats { magic_crit: 6, ..stats() }),
    (961, SetStats { magic_damage: 0.06, ..stats() }),
    (962, SetStats { magic_crit: 6, ..stats() }),
    (1001, SetStats { melee_damage: 0.16, melee_crit: 6, ..stats() }),
    (1002, SetStats { ranged_damage: 0.16, ..stats() }),
    (1003, SetStats { magic_damage: 0.16, ..stats() }),
    (1004, SetStats { melee_damage: 0.05, ranged_damage: 0.05, magic_damage: 0.05, minion_damage: 0.05, melee_crit: 7, ranged_crit: 7, magic_crit: 7, ..stats() }),
    (1005, SetStats { melee_crit: 8, ranged_crit: 8, magic_crit: 8, move_speed: 0.05, ..stats() }),
    (1159, SetStats { minion_damage: 0.1, whip_range: 0.1, ..stats() }),
    (1160, SetStats { minion_damage: 0.1, ..stats() }),
    (1161, SetStats { minion_damage: 0.1, ..stats() }),
    (1205, SetStats { melee_damage: 0.12, melee_speed: 0.12, ..stats() }),
    (1206, SetStats { ranged_damage: 0.09, ranged_crit: 9, ..stats() }),
    (1207, SetStats { magic_damage: 0.09, magic_crit: 9, ..stats() }),
    (1208, SetStats { melee_damage: 0.03, ranged_damage: 0.03, magic_damage: 0.03, minion_damage: 0.03, melee_crit: 2, ranged_crit: 2, magic_crit: 2, ..stats() }),
    (1209, SetStats { melee_damage: 0.02, ranged_damage: 0.02, magic_damage: 0.02, minion_damage: 0.02, melee_crit: 1, ranged_crit: 1, magic_crit: 1, ..stats() }),
    (1210, SetStats { melee_damage: 0.11, move_speed: 0.07, melee_speed: 0.11, ..stats() }),
    (1211, SetStats { ranged_crit: 15, move_speed: 0.08, ..stats() }),
    (1212, SetStats { magic_crit: 18, ..stats() }),
    (1213, SetStats { melee_crit: 6, ranged_crit: 6, magic_crit: 6, ..stats() }),
    (1214, SetStats { melee_damage: 0.08, ranged_damage: 0.08, magic_damage: 0.08, minion_damage: 0.08, move_speed: 0.11, ..stats() }),
    (1215, SetStats { melee_damage: 0.09, melee_crit: 9, melee_speed: 0.09, ..stats() }),
    (1216, SetStats { ranged_damage: 0.16, ranged_crit: 7, ..stats() }),
    (1217, SetStats { magic_damage: 0.16, magic_crit: 7, ..stats() }),
    (1218, SetStats { melee_damage: 0.04, ranged_damage: 0.04, magic_damage: 0.04, minion_damage: 0.04, melee_crit: 3, ranged_crit: 3, magic_crit: 3, ..stats() }),
    (1219, SetStats { melee_damage: 0.03, ranged_damage: 0.03, magic_damage: 0.03, minion_damage: 0.03, melee_crit: 3, ranged_crit: 3, magic_crit: 3, move_speed: 0.06, ..stats() }),
    (1316, SetStats { melee_damage: 0.06, ..stats() }),
    (1317, SetStats { melee_damage: 0.08, melee_crit: 8, ..stats() }),
    (1318, SetStats { melee_crit: 4, ..stats() }),
    (1504, SetStats { magic_damage: 0.07, magic_crit: 7, ..stats() }),
    (1505, SetStats { magic_damage: 0.08, move_speed: 0.08, ..stats() }),
    (1546, SetStats { ranged_crit: 5, arrow_damage: 1.12, ..stats() }),
    (1547, SetStats { ranged_crit: 5, bullet_damage: 1.12, ..stats() }),
    (1548, SetStats { ranged_crit: 5, rocket_damage: 1.12, ..stats() }),
    (1549, SetStats { ranged_damage: 0.13, ranged_crit: 13, ..stats() }),
    (1550, SetStats { ranged_crit: 7, move_speed: 0.12, ..stats() }),
    (1832, SetStats { minion_damage: 0.11, ..stats() }),
    (1833, SetStats { minion_damage: 0.11, ..stats() }),
    (1834, SetStats { minion_damage: 0.11, move_speed: 0.2, ..stats() }),
    (2189, SetStats { magic_damage: 0.1, magic_crit: 10, ..stats() }),
    (2199, SetStats { melee_damage: 0.06, ..stats() }),
    (2200, SetStats { melee_damage: 0.08, melee_crit: 8, move_speed: 0.06, melee_speed: 0.06, ..stats() }),
    (2201, SetStats { melee_damage: 0.05, melee_crit: 5, ..stats() }),
    (2202, SetStats { move_speed: 0.06, melee_speed: 0.06, ..stats() }),
    (2275, SetStats { magic_damage: 0.06, magic_crit: 6, ..stats() }),
    (2277, SetStats { melee_damage: 0.05, ranged_damage: 0.05, magic_damage: 0.05, minion_damage: 0.05, melee_crit: 5, ranged_crit: 5, magic_crit: 5, move_speed: 0.1, melee_speed: 0.1, ..stats() }),
    (2279, SetStats { magic_damage: 0.06, magic_crit: 6, ..stats() }),
    (2361, SetStats { minion_damage: 0.04, ..stats() }),
    (2362, SetStats { minion_damage: 0.04, ..stats() }),
    (2363, SetStats { minion_damage: 0.05, ..stats() }),
    (2370, SetStats { minion_damage: 0.05, ..stats() }),
    (2371, SetStats { minion_damage: 0.05, ..stats() }),
    (2372, SetStats { minion_damage: 0.06, ..stats() }),
    (2757, SetStats { ranged_damage: 0.16, ranged_crit: 7, ..stats() }),
    (2758, SetStats { ranged_damage: 0.12, ranged_crit: 12, ..stats() }),
    (2759, SetStats { ranged_damage: 0.08, ranged_crit: 8, move_speed: 0.1, ..stats() }),
    (2760, SetStats { magic_damage: 0.07, magic_crit: 7, ..stats() }),
    (2761, SetStats { magic_damage: 0.09, magic_crit: 9, ..stats() }),
    (2762, SetStats { magic_damage: 0.1, move_speed: 0.1, ..stats() }),
    (2763, SetStats { melee_crit: 26, ..stats() }),
    (2764, SetStats { melee_damage: 0.29, ..stats() }),
    (2765, SetStats { move_speed: 0.15, melee_speed: 0.15, ..stats() }),
    (3266, SetStats { minion_damage: 0.08, ..stats() }),
    (3268, SetStats { minion_damage: 0.08, ..stats() }),
    (3374, SetStats { ranged_crit: 4, ..stats() }),
    (3375, SetStats { ranged_damage: 0.05, ..stats() }),
    (3376, SetStats { ranged_crit: 4, ..stats() }),
    (3381, SetStats { minion_damage: 0.22, ..stats() }),
    (3382, SetStats { minion_damage: 0.22, whip_range: 0.15, ..stats() }),
    (3383, SetStats { minion_damage: 0.22, whip_range: 0.15, ..stats() }),
    (3776, SetStats { magic_damage: 0.15, minion_damage: 0.15, ..stats() }),
    (3777, SetStats { minion_damage: 0.1, ..stats() }),
    (3778, SetStats { magic_damage: 0.1, ..stats() }),
    (3797, SetStats { magic_damage: 0.1, ..stats() }),
    (3798, SetStats { magic_damage: 0.1, minion_damage: 0.2, ..stats() }),
    (3799, SetStats { minion_damage: 0.1, magic_crit: 20, move_speed: 0.2, ..stats() }),
    (3801, SetStats { melee_damage: 0.15, minion_damage: 0.15, ..stats() }),
    (3802, SetStats { minion_damage: 0.15, melee_crit: 15, move_speed: 0.15, ..stats() }),
    (3803, SetStats { ranged_crit: 10, ..stats() }),
    (3804, SetStats { ranged_damage: 0.2, minion_damage: 0.2, ..stats() }),
    (3805, SetStats { minion_damage: 0.1, move_speed: 0.2, ..stats() }),
    (3806, SetStats { melee_speed: 0.2, ..stats() }),
    (3807, SetStats { melee_damage: 0.2, minion_damage: 0.2, ..stats() }),
    (3808, SetStats { minion_damage: 0.1, melee_crit: 15, move_speed: 0.2, ..stats() }),
    (3871, SetStats { melee_damage: 0.1, minion_damage: 0.1, ..stats() }),
    (3872, SetStats { minion_damage: 0.3, ..stats() }),
    (3873, SetStats { minion_damage: 0.2, melee_crit: 20, move_speed: 0.2, ..stats() }),
    (3874, SetStats { magic_damage: 0.15, minion_damage: 0.15, ..stats() }),
    (3875, SetStats { magic_damage: 0.1, minion_damage: 0.25, ..stats() }),
    (3876, SetStats { minion_damage: 0.2, magic_crit: 25, move_speed: 0.2, ..stats() }),
    (3877, SetStats { minion_damage: 0.1, ranged_crit: 10, ..stats() }),
    (3878, SetStats { ranged_damage: 0.25, minion_damage: 0.25, ..stats() }),
    (3879, SetStats { minion_damage: 0.25, ranged_crit: 10, move_speed: 0.2, ..stats() }),
    (3880, SetStats { melee_damage: 0.2, minion_damage: 0.2, ..stats() }),
    (3881, SetStats { minion_damage: 0.2, melee_crit: 5, melee_speed: 0.2, ..stats() }),
    (3882, SetStats { minion_damage: 0.2, melee_crit: 20, move_speed: 0.3, ..stats() }),
    (4873, SetStats { minion_damage: 0.1, ..stats() }),
    (4896, SetStats { melee_damage: 0.1, melee_crit: 10, melee_speed: 0.1, ..stats() }),
    (4897, SetStats { ranged_damage: 0.15, ranged_crit: 8, ..stats() }),
    (4898, SetStats { magic_damage: 0.12, magic_crit: 12, ..stats() }),
    (4899, SetStats { minion_damage: 0.1, ..stats() }),
    (4900, SetStats { melee_crit: 7, ranged_crit: 7, magic_crit: 7, ..stats() }),
    (4901, SetStats { melee_damage: 0.07, ranged_damage: 0.07, magic_damage: 0.07, minion_damage: 0.07, move_speed: 0.08, ..stats() }),
    (4982, SetStats { melee_crit: 5, ranged_crit: 5, magic_crit: 5, ..stats() }),
    (4983, SetStats { melee_damage: 0.05, ranged_damage: 0.05, magic_damage: 0.05, minion_damage: 0.05, ..stats() }),
    (4984, SetStats { move_speed: 0.2, melee_speed: 0.1, ..stats() }),
    (5001, SetStats { move_speed: 0.25, ..stats() }),
    (5068, SetStats { minion_damage: 0.05, ..stats() }),
    (5524, SetStats { minion_damage: 0.16, ..stats() }),
    (5589, SetStats { pick_speed: 0.1, ..stats() }),
    (5590, SetStats { pick_speed: 0.1, ..stats() }),
];

/// The worn piece's [`ARMOR_STATS`] row, if any.
pub fn armor_stats(item: u16) -> Option<SetStats> {
    ARMOR_STATS
        .iter()
        .find(|(id, _)| *id == item)
        .map(|(_, stats)| *stats)
}
