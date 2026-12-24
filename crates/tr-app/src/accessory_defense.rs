//! S1-C-12 wave C — the DEFENSE/IMMUNITY accessory family's
//! `ApplyEquipFunctional` rows (`Player.cs:14461-16079`), kept in a module
//! disjoint from wave A (movement, `player.rs`) and wave B (combat,
//! `accessory_combat.rs`).
//!
//! What lands here (the rows the port did not carry yet):
//! * the Obsidian Shield 397 (`Player.cs:15310-15314`): `noKnockback` +
//!   `fireWalk`;
//! * the Paladin's/Frozen/Hero shields 938/3997/3998 (`:15449-15454`):
//!   `noKnockback` always, `hasPaladinShield` only above 25% life, plus
//!   the Frozen Shield's half-life Ice Barrier (buff 62, `:14981-14984`,
//!   shared with the Frozen Turtle Shell 1253);
//! * the Silver Shield 6183 (`:14698-14702`) and the Restoration Shield
//!   6188 (`:14722-14724`): the knockback/fire-walk halves;
//! * the Ankh Shield 1613's `noKnockback` + `fireWalk` (`:15654-15655` —
//!   its eleven `buffImmune` rows already ride `BUFF_IMMUNITY_ROWS`,
//!   `player.rs:401-420`);
//! * the `fireWalk` granters: the Obsidian Skull 193 (`:15231-15234`), the
//!   Obsidian Horseshoe 396 (`:15304-15309`), the Obsidian Water Walking
//!   Boots 907 (`:15259-15263`), the Lava Waders 908 / Terraspark Boots
//!   5000 (`:15268-15274`), the Molten Charm 4038 (`:14541-14543`), the
//!   Molten Skull Rose 4003 (`:14544-14547`), the Obsidian Skull Rose 4004
//!   (`:14562-14565`) and the Lava Skull 3999 (`:14566-14568`).
//!
//! Already ported elsewhere (pinned by the tests below, NOT re-granted
//! here): the Cobalt Shield 156's `noKnockback` (`player.rs:4129`,
//! `Player.cs:15125-15128`), every `buffImmune[...]` accessory row — the
//! Hand Warmer 1921, Pocket Mirror 3781, Blindfold 888, Nazar 891,
//! Megaphone 890, Armor Polish 886, Vitamins 892, Bezoar 887, Adhesive
//! Bandage 885, Fast Clock 889, Trifold Map 893, the 901-904 combos, the
//! Ankh Charm/Shield 1612/1613 and the Reflective Shades 5354
//! (`BUFF_IMMUNITY_ROWS`, `Player.cs:15564-15666`) — and every worn
//! item's `Item.defense` (`GrantArmorBenefits`, `Player.cs:13207`, the
//! generic sum at `player.rs:3595-3601`).
//!
//! The `lavaRose` half of the Lava Waders / Terraspark rows 908/5000
//! (`:15273`; the flag also arrives from `:14546`/`:14564`/`:15443` — the
//! Molten Skull Rose 4003, the Obsidian Skull Rose 4004 and the bare Lava
//! Rose 1323 are granted here too) rides the
//! `lavaImmune |= ashWoodBonus && lavaRose` fold (`:27869`) and the
//! hit/burn cut (`:27897-27901`). Deliberately out (docs/ANALYSIS.md
//! "S1-C-12 wave C"): the Paladin's Shield multiplayer team-dust arm
//! (`:15455-15466`, single player) and the Shimmer Cloak 5355's
//! `shimmerImmune` (`:15629-15632`, no shimmer float machine). The
//! `waterWalk`/`waterWalk2` halves of 907/908/5000 already ride the main
//! `apply_equip_functional` match (`player.rs`, consumed by the StepDown
//! call sites), so this module adds only their `fireWalk` half; the
//! Frozen Shield's half-life Ice Barrier (buff 62, `:14981-14984`) is
//! granted here since S1-C-12 wave C. The "palladium/mythril/orichalcum/
//! titanium/chlorophyte shields" and a "Plantera bulb" accessory do not
//! exist in `ItemID.cs` — the real family is the one above.
//!
//! Order: the C# runs these rows interleaved per slot inside
//! `UpdateEquips`' 3..10 loop (`Player.cs:13029-13035`); every row here
//! is a boolean OR grant with no RNG draw, so a second pass after the
//! main accessory match is behaviour-identical. The pass re-applies the
//! `IsItemSlotUnlockedAndUsable` gate (`Player.cs:13031`), so a payload in a
//! locked slot 8/9 grants nothing.

use crate::player::Player;

/// The wave-C hook: one `ApplyEquipFunctional` pass over the seven
/// functional accessory slots (`Player.cs:13029-13035`), applying only
/// the defense/immunity rows listed in the module doc. Called from
/// `Player::update` right after the main accessory match.
pub fn apply_defense_accessories(p: &mut Player) {
    for slot in 3..10 {
        if !p.is_item_slot_unlocked_and_usable(slot) {
            continue; // `Player.cs:13031` gate
        }
        let kind = p.get_effective_armor(slot).0.kind;
        match kind {
            // `Player.cs:15310-15314` — the Obsidian Shield: the Cobalt
            // Shield's knockback immunity plus the Obsidian Skull's fire
            // walk. Its +2 defense rides the generic `Item.defense` sum
            // (`Item.cs:5255`, `Player.cs:13207`).
            397 => {
                p.no_knockback = true;
                p.fire_walk = true;
            }
            // `Player.cs:15449-15454` — the Paladin's Shield (938) and the
            // Frozen Shield (3997): `noKnockback` unconditionally;
            // `hasPaladinShield` only while `statLife > statLifeMax2 *
            // 0.25f` (strict >). The multiplayer team-dust arm
            // (`:15455-15466`) is out; the hurt-side team redirect
            // (`:38700`) rides C-7.
            938 | 3997 => {
                p.no_knockback = true;
                if p.hp as f32 > p.stat_life_max2 as f32 * 0.25 {
                    p.has_paladin_shield = true;
                }
                // `Player.cs:14981-14984` — the Frozen Shield's half-life
                // Ice Barrier: `AddBuff(62, 5)` (ticks, `buffs.rs:222`)
                // while `statLife <= statLifeMax2 * 0.5` (non-strict). The
                // Paladin's Shield 938 is not in that row.
                if kind == 3997 && p.hp as f32 <= p.stat_life_max2 as f32 * 0.5 {
                    p.buffs.add_buff(62, 5);
                }
            }
            // `Player.cs:14981-14984` — the Frozen Turtle Shell 1253: the
            // same half-life Ice Barrier gate, with no knockback half.
            1253 => {
                if p.hp as f32 <= p.stat_life_max2 as f32 * 0.5 {
                    p.buffs.add_buff(62, 5);
                }
            }
            // `Player.cs:14538-14540` — the Hero Shield's switch arm:
            // `aggro += 400` (the knockback/paladin half is the
            // `:15449-15454` row above).
            3998 => {
                p.aggro += 400;
                p.no_knockback = true;
                if p.hp as f32 > p.stat_life_max2 as f32 * 0.25 {
                    p.has_paladin_shield = true;
                }
            }
            // `Player.cs:14698-14702` — the Silver Shield: knockback
            // immunity + fire walk + `accSilverBracer` (S1-P-i27 — the
            // whip-tag fold `:13055-13061` now consumes the flag).
            6183 => {
                p.no_knockback = true;
                p.fire_walk = true;
                p.acc_silver_bracer = true;
            }
            // `Player.cs:14722-14724` — the Restoration Shield: knockback
            // immunity. Its `lifeRegen = 2` rides the generic
            // `Item.lifeRegen` loop (`player.rs:4181-4195`).
            6188 => p.no_knockback = true,
            // `Player.cs:15654-15655` — the Ankh Shield's non-immunity
            // half: knockback immunity + fire walk (the eleven
            // `buffImmune` rows are `BUFF_IMMUNITY_ROWS`' 1613 entry).
            1613 => {
                p.no_knockback = true;
                p.fire_walk = true;
            }
            // The bare `fireWalk` granters: the Obsidian Skull
            // (`:15231-15234`), the Obsidian Horseshoe (`:15304-15309`,
            // its `noFallDmg`/luck halves ride wave A), the Obsidian
            // Water Walking Boots (`:15259-15263`, its `waterWalk2`
            // half rides the main match), the Lava Waders / Terraspark
            // Boots (`:15268-15274`, the `waterWalk` and `lavaMax += 420`
            // halves also ride the main match), the Molten Charm
            // (`:14541-14543`), the Molten Skull Rose (`:14544-14547`),
            // the Obsidian Skull Rose (`:14562-14565`) and the Lava
            // Skull (`:14566-14568`).
            193 | 396 | 907 | 908 | 5000 | 3999 | 4003 | 4004 | 4038 => {
                p.fire_walk = true;
                // `Player.cs:14544-14546`/`:14562-14564`/`:15268-15274`:
                // the Molten Skull Rose 4003, the Obsidian Skull Rose 4004,
                // the Lava Waders 908 and the Terraspark Boots 5000 also arm
                // `lavaRose` (`lavaImmune |= ashWoodBonus && lavaRose`,
                // `:27869`).
                if matches!(kind, 908 | 5000 | 4003 | 4004) {
                    p.lava_rose = true;
                }
            }
            // `Player.cs:15441-15444` — the Obsidian Rose 1323 arms only
            // `lavaRose` (the lava-immune pairing at `:27869`).
            1323 => p.lava_rose = true,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::PlayerInput;
    use tr_core::world::World;

    fn rig() -> (World, Player) {
        let w = World::new("t".into(), 64, 800);
        let p = Player::spawn(&w);
        (w, p)
    }

    fn equip(w: &World, p: &mut Player, kind: u16) {
        p.equipped[3] = kind;
        p.update(w, PlayerInput::default());
    }

    /// The no-pool `Player::update` does not run the buff-frame wiring
    /// (`buff_frame_wiring::update_buff_frame` needs `Some(projectile pool)`),
    /// so Lifeforce 113 never raises `stat_life_max2`. Run the tick, then
    /// stamp the effective `stat_life_max2` and re-run the accessory pass.
    fn arm_shield(w: &World, p: &mut Player, effective_life_max2: i32, hp: i32) {
        p.hp = hp;
        p.update(w, PlayerInput::default());
        p.has_paladin_shield = false;
        p.stat_life_max2 = effective_life_max2;
        p.hp = hp;
        apply_defense_accessories(p);
    }

    /// `Player.cs:15125-15128` + `Item.cs:2940` — the Cobalt Shield's
    /// knockback immunity and +1 defense (the pre-existing port, pinned).
    #[test]
    fn the_cobalt_shield_grants_knockback_immunity_and_one_defense() {
        let (w, mut p) = rig();
        equip(&w, &mut p, 156);
        assert!(p.no_knockback);
        assert!(!p.fire_walk, "the Cobalt Shield is not the Obsidian one");
        assert_eq!(p.stat_defense, 1);
    }

    /// `Player.cs:15310-15314` + `Item.cs:5255` — the Obsidian Shield.
    #[test]
    fn the_obsidian_shield_grants_knockback_immunity_and_fire_walk() {
        let (w, mut p) = rig();
        equip(&w, &mut p, 397);
        assert!(p.no_knockback);
        assert!(p.fire_walk);
        assert_eq!(p.stat_defense, 2);
    }

    /// `Player.cs:15449-15454` — the three paladin-family shields: the
    /// flag is life-gated at a strict `> 25%`, the immunity is not.
    #[test]
    fn the_paladin_family_shields_gate_the_flag_at_a_quarter_life() {
        for (kind, defense) in [(938u16, 6i32), (3997, 6), (3998, 10)] {
            let (w, mut p) = rig();
            equip(&w, &mut p, kind);
            assert!(p.no_knockback, "{kind}");
            assert!(p.has_paladin_shield, "{kind} at full life");
            assert_eq!(p.stat_defense, defense, "{kind} Item.defense");
            // Exactly 25% of the 100 max: `>` is strict, the flag stays off.
            p.hp = 25;
            p.update(&w, PlayerInput::default());
            assert!(p.no_knockback, "{kind} immunity is not life-gated");
            assert!(!p.has_paladin_shield, "{kind} at exactly 25%");
            p.hp = 26;
            p.update(&w, PlayerInput::default());
            assert!(p.has_paladin_shield, "{kind} just above 25%");
        }
    }

    /// `Player.cs:14981-14984` — the Frozen Shield 3997 and the Frozen
    /// Turtle Shell 1253 arm the Ice Barrier (buff 62, 5 ticks) while
    /// `statLife <= statLifeMax2 * 0.5` (non-strict); the Paladin's Shield
    /// 938 and the Hero Shield 3998 are not in that row.
    #[test]
    fn the_frozen_pair_arms_the_ice_barrier_below_half_life() {
        for kind in [3997u16, 1253] {
            let (w, mut p) = rig();
            equip(&w, &mut p, kind);
            assert_eq!(p.buffs.find_buff_index(62), None, "{kind} at full life");
            p.hp = p.max_hp / 4;
            p.update(&w, PlayerInput::default());
            assert!(
                p.buffs.find_buff_index(62).is_some(),
                "{kind} arms the barrier below half life"
            );
        }
        for kind in [938u16, 3998] {
            let (w, mut p) = rig();
            equip(&w, &mut p, kind);
            p.hp = p.max_hp / 4;
            p.update(&w, PlayerInput::default());
            assert_eq!(p.buffs.find_buff_index(62), None, "{kind} is not in the row");
        }
    }

    /// `Player.cs:15452` / `:14981` — both gates read the EFFECTIVE
    /// `statLifeMax2` (base `max_hp` + Lifeforce 113), not the base cap.
    #[test]
    fn the_shield_life_gates_use_effective_stat_life_max2() {
        // base 1000 + Lifeforce 1000/5 = 1200: 25% = 300, 50% = 600.
        for kind in [938u16, 3997, 3998] {
            let (w, mut p) = rig();
            p.max_hp = 1000;
            p.buffs.add_buff(113, 600);
            p.equipped[3] = kind;
            arm_shield(&w, &mut p, 1200, 300);
            assert_eq!(p.stat_life_max2, 1200, "Lifeforce: 1000 + 200");
            assert!(!p.has_paladin_shield, "{kind} at exactly 25% of stat_life_max2");
            p.hp = 301;
            apply_defense_accessories(&mut p);
            assert!(p.has_paladin_shield, "{kind} just above 25% of stat_life_max2");
        }
        for kind in [3997u16, 1253] {
            let (w, mut p) = rig();
            p.max_hp = 1000;
            p.buffs.add_buff(113, 600);
            p.equipped[3] = kind;
            arm_shield(&w, &mut p, 1200, 600);
            assert_eq!(p.stat_life_max2, 1200);
            assert!(
                p.buffs.find_buff_index(62).is_some(),
                "{kind} at exactly 50% of stat_life_max2 arms the barrier"
            );
            let (w, mut p) = rig();
            p.max_hp = 1000;
            p.buffs.add_buff(113, 600);
            p.equipped[3] = kind;
            arm_shield(&w, &mut p, 1200, 601);
            assert_eq!(p.buffs.find_buff_index(62), None, "{kind} above 50%");
        }
        // max_hp=500, stat_life_max2=600: hp 140 is below 25% (150) but
        // above the base 125, and hp 280 <= 300 arms the barrier although it
        // is above the base 250.
        let (w, mut p) = rig();
        p.max_hp = 500;
        p.buffs.add_buff(113, 600);
        p.equipped[3] = 938;
        arm_shield(&w, &mut p, 600, 140);
        assert!(!p.has_paladin_shield, "140 <= 150");
        let (w, mut p) = rig();
        p.max_hp = 500;
        p.buffs.add_buff(113, 600);
        p.equipped[3] = 1253;
        arm_shield(&w, &mut p, 600, 280);
        assert!(p.buffs.find_buff_index(62).is_some(), "280 <= 300");
    }

    /// `Player.cs:14698-14702` + `Item.cs:39858-39863` — the Silver Shield.
    #[test]
    fn the_silver_shield_grants_knockback_immunity_and_fire_walk() {
        let (w, mut p) = rig();
        equip(&w, &mut p, 6183);
        assert!(p.no_knockback);
        assert!(p.fire_walk);
        assert_eq!(p.stat_defense, 2);
    }

    /// `Player.cs:14722-14724` + `Item.cs:39884-39890` — the Restoration
    /// Shield: knockback immunity and +1 defense (its `lifeRegen = 2`
    /// rides the private `accessory_life_regen` loop, `player.rs` tests).
    #[test]
    fn the_restoration_shield_grants_knockback_immunity() {
        let (w, mut p) = rig();
        equip(&w, &mut p, 6188);
        assert!(p.no_knockback);
        assert!(!p.fire_walk);
        assert_eq!(p.stat_defense, 1);
    }

    /// `Player.cs:15651-15666` — the Ankh Shield: the eleven immunities
    /// (the pre-existing table) plus the new knockback/fire-walk half.
    #[test]
    fn the_ankh_shield_grants_the_full_immunity_bundle_and_fire_walk() {
        let (w, mut p) = rig();
        equip(&w, &mut p, 1613);
        assert!(p.no_knockback);
        assert!(p.fire_walk);
        for id in [46, 33, 36, 30, 20, 32, 31, 35, 23, 22, 156] {
            assert!(p.buffs.buff_immune[id], "the ankh row {id}");
        }
        assert!(!p.buffs.buff_immune[24], "On Fire is not an ankh immunity");
        // The Ankh Charm (1612, `:15638-15650`) has NO knockback/fire half.
        p.equipped[3] = 1612;
        p.update(&w, PlayerInput::default());
        assert!(!p.no_knockback);
        assert!(!p.fire_walk);
        assert!(p.buffs.buff_immune[156]);
    }

    /// `Player.cs:15564-15603` — the single-immunity accessories, one
    /// debuff each (the pre-existing `BUFF_IMMUNITY_ROWS`, pinned per
    /// accessory): Armor Polish 886 → Broken Armor 36, Bezoar 887 →
    /// Poisoned 20, Blindfold 888 → Darkness 22, Megaphone 890 → Silenced
    /// 35, Nazar 891 → Cursed 23, Vitamins 892 → Weak 33, Pocket Mirror
    /// 3781 → Stoned 156.
    #[test]
    fn the_single_immunity_accessories_block_exactly_their_debuff() {
        for (kind, immune) in [
            (886u16, 36usize),
            (887, 20),
            (888, 22),
            (890, 35),
            (891, 23),
            (892, 33),
            (3781, 156),
        ] {
            let (w, mut p) = rig();
            equip(&w, &mut p, kind);
            assert!(p.buffs.buff_immune[immune], "{kind} → {immune}");
            // Exactly one immunity: the rest of the ankh list stays open.
            let count = p.buffs.buff_immune.iter().filter(|b| **b).count();
            assert_eq!(count, 1, "{kind} grants only buff {immune}");
            // The gate works: the debuff never lands (`Player.cs:5260`).
            p.buffs.add_buff(immune as i32, 600);
            assert_eq!(p.buffs.find_buff_index(immune as i32), None);
        }
    }

    /// `Player.cs:15633-15637` — the Hand Warmer: Chilled 46 + Frozen 47,
    /// and nothing else (On Fire 24 stays open).
    #[test]
    fn the_hand_warmer_blocks_chilled_and_frozen() {
        let (w, mut p) = rig();
        equip(&w, &mut p, 1921);
        assert!(p.buffs.buff_immune[46]);
        assert!(p.buffs.buff_immune[47]);
        assert!(!p.buffs.buff_immune[24]);
        p.buffs.add_buff(46, 600);
        assert_eq!(p.buffs.find_buff_index(46), None);
    }

    /// The `fireWalk` granters (`Player.cs:14541-14568`, `:15231-15234`,
    /// `:15259-15274`, `:15304-15309`): each fires the flag alone.
    #[test]
    fn the_fire_walk_family_each_grant_the_flag() {
        for kind in [193u16, 396, 907, 908, 5000, 3999, 4003, 4004, 4038] {
            let (w, mut p) = rig();
            equip(&w, &mut p, kind);
            assert!(p.fire_walk, "{kind} grants fireWalk");
        }
        // The Lava Waders' 420-tick lava budget still rides the main
        // match (`player.rs:4110-4113`) — the second pass adds no double.
        let (w, mut p) = rig();
        equip(&w, &mut p, 908);
        assert_eq!(p.lava_max, 420);
        // `:15273`/`:14546`/`:14564`/`:15443` — the lava-rose half of the
        // waders/terraspark rows plus the bare Lava Rose 1323.
        for kind in [908u16, 5000, 4003, 4004, 1323] {
            let (w, mut p) = rig();
            equip(&w, &mut p, kind);
            assert!(p.lava_rose, "{kind} grants lavaRose");
        }
        for kind in [193u16, 396, 907, 3999, 4038] {
            let (w, mut p) = rig();
            equip(&w, &mut p, kind);
            assert!(!p.lava_rose, "{kind} is not a lavaRose row");
        }
    }

    /// `Player.cs:27869-27901` — the lava-rose consumer: with the Ash Wood
    /// set the pair reads lava-immune (`lavaImmune |= ashWoodBonus &&
    /// lavaRose`); alone the rose cuts the 80/420 hit's burn to 210.
    #[test]
    fn the_lava_rose_cuts_the_lava_burn_and_completes_the_ash_wood_immunity() {
        let w = World::new("t".into(), 64, 800);
        let mut rng = tr_core::UnifiedRandom::default();
        // The rose alone: the 80-damage hit lands, the burn is 420 - 210.
        let mut p = Player::spawn(&w);
        p.max_hp = 500;
        p.hp = 500;
        p.lava_rose = true;
        p.in_lava = true;
        p.lava_wet = true;
        p.lava_time = 0;
        p.update_survival(&w, &mut rng);
        assert!(p.hp < 500, "the rose alone does not block the hit");
        let on_fire = p.buffs.find_buff_index(24).expect("On Fire lands");
        let burn = p.buffs.buff_time[on_fire];
        assert!(
            (200..=210).contains(&burn),
            "burn cut to 210, not 420 (got {burn})"
        );
        // The pair: the fold makes the player lava-immune — no hit, no burn.
        let mut p = Player::spawn(&w);
        p.max_hp = 500;
        p.hp = 500;
        p.lava_rose = true;
        p.ash_wood_bonus = true;
        p.in_lava = true;
        p.lava_wet = true;
        p.lava_time = 0;
        p.update_survival(&w, &mut rng);
        assert_eq!(p.hp, 500, "the ash-wood + rose pair is lava-immune");
        assert_eq!(p.buffs.find_buff_index(24), None, "no burn either");
    }

    /// `ResetEffects` (`Player.cs:18456-18457`, `:18878`): taking the
    /// accessory off ends every grant on the next tick.
    #[test]
    fn unequipping_clears_the_grants_next_tick() {
        let (w, mut p) = rig();
        equip(&w, &mut p, 397);
        assert!(p.no_knockback && p.fire_walk);
        p.equipped[3] = 0;
        p.update(&w, PlayerInput::default());
        assert!(!p.no_knockback);
        assert!(!p.fire_walk);
        equip(&w, &mut p, 938);
        assert!(p.has_paladin_shield);
        p.equipped[3] = 0;
        p.update(&w, PlayerInput::default());
        assert!(!p.has_paladin_shield);
    }

    /// The consumer seam: `Collision.CanTileHurt`'s hot arm
    /// (`Collision.cs:3233`) through `apply_touch_damage` — the Obsidian
    /// Shield's `fireWalk` stops the hellstone's burn, and the skipped
    /// scan draws NO random numbers (the determinism invariant).
    #[test]
    fn fire_walk_stops_the_hellstone_burn_without_touching_the_rng() {
        use tr_core::tile::FLAG_ACTIVE;
        let mut w = World::new("hot".into(), 60, 200);
        let i = w.index(11, 30);
        w.tiles[i].kind = 58; // TileID.Hellstone — Sets.TouchDamageHot
        w.tiles[i].flags |= FLAG_ACTIVE;
        // Baseline: no accessory, the burning debuff lands.
        let mut p = Player::spawn(&w);
        p.x = 11.0 * 16.0;
        p.y = 30.0 * 16.0 - 30.0;
        let mut rng = tr_core::UnifiedRandom::new(0);
        let height = p.body_height() as i32;
        let out = crate::touch_damage::apply_touch_damage(
            &mut w,
            &mut p,
            &mut rng,
            crate::player::WIDTH as i32,
            height,
        );
        assert!(out.tile.is_some(), "the hellstone is a hurt tile");
        assert!(p.buffs.find_buff_index(67).is_some(), "Burning lands");
        // With the Obsidian Shield: the scan finds nothing, no buff, and
        // the stream is byte-identical to its pristine state.
        let mut p = Player::spawn(&w);
        p.x = 11.0 * 16.0;
        p.y = 30.0 * 16.0 - 30.0;
        equip(&w, &mut p, 397);
        p.x = 11.0 * 16.0;
        p.y = 30.0 * 16.0 - 30.0;
        let mut rng = tr_core::UnifiedRandom::new(0);
        let height = p.body_height() as i32;
        let out = crate::touch_damage::apply_touch_damage(
            &mut w,
            &mut p,
            &mut rng,
            crate::player::WIDTH as i32,
            height,
        );
        assert!(out.tile.is_none(), "fireWalk skips the hot tile");
        assert_eq!(p.buffs.find_buff_index(67), None);
        assert_eq!(rng, tr_core::UnifiedRandom::new(0), "no draws were made");
    }
}
