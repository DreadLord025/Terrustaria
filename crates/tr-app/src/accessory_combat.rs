//! S1-C-12 wave B — the combat/damage accessory family of
//! `Player.ApplyEquipFunctional` (`Player.cs:14461-16079`): the class
//! emblems, the Avenger/Destroyer emblems, the Putrid Scent, the Flesh
//! Knuckles, the melee gloves (Power/Mechanical/Berserker/Fire) and the
//! Celestial Stone bundle. Each per-accessory arm is its own fn carrying
//! the C# citation; [`apply_combat_accessory`] is the seam the
//! `UpdateEquip` grant loop (wave A, `player.rs`) calls per slot —
//! WIRED in wave E (S1-C-12e): `apply_equip_functional` delegates the
//! family kinds here FIRST and the inline combat arms were deleted, so
//! each family kind has exactly one grant path. The dispatch follows
//! the C# source order and leaves every non-family kind to the existing
//! match. The bundle's flag arms are ported in
//! [`set_sky_stone_flag`] (`Player.cs:15513-15524`) and its `UpdateEquips`
//! stat fold in [`apply_sky_stone_effects`] (`Player.cs:13075-13089`). A6
//! adds the two remaining `UpdateEquips` post-loop folds of the ammo family:
//! [`apply_ammo_cycler_damage`] (`:13041-13044`, +8% ranged) and
//! [`apply_sharp_barb_crit`] (`:13050-13054`, +8 ranged crit), called at
//! the ammo-mastery seam tail (`world_sim/player.rs::grant_ammo_mastery`)
//! where the flags grant.
//!
//! `meleeScaleGlove` IS ported: the four glove arms below set
//! `Player.melee_scale_glove` (`player.rs`), cleared per tick in
//! `ResetEffects` (`Player.cs:18812`) and consumed by the
//! `GetAdjustedItemScale`/`ApplyMeleeScale` x1.1 melee arm
//! (`Player.cs:42970-42986`) in `melee_swing::adjusted_item_scale`. `aggro`
//! IS ported (`Player.aggro`, `Player.cs:1430`; zeroed in `ResetEffects`,
//! `:18478`): the Putrid Scent/Flesh Knuckles/Berserker's Glove arms here
//! grant their signed ±400 rows (`:14509`/`:14731`/`:14742`; the
//! Hero Shield's +400 rides the defense pass in `accessory_defense.rs`); the
//! field's single-player consumers are the NPC target scan and the
//! `NPCUtils` pick. `autoReuseGlove` IS ported (S1-P-i12): the gloves grant
//! it and `TryAllowingItemReuse` (`Player.cs:53568-53584`) reads it in the
//! use path. No RNG rides these arms.
//!
//! `rangedDamage` is touched by BOTH the sky-stone bundle (+0.1f,
//! `Player.cs:13082`) and the ammo cycler (+0.08f, `:13043`). C# adds the
//! cycler first (`:13041-13044`) and the sky-stone bundle later
//! (`:13075-13089`); `update_equips` (`player.rs`) now runs the cycler and
//! Sharp Barb folds before the sky-stone fold, so the f32 add order is
//! C#-exact (a05-012 fixed).

use crate::player::Player;

/// The Sorcerer Emblem (`Player.cs:15529-15532`): `magicDamage += 0.15f`.
fn sorcerer_emblem(p: &mut Player) {
    p.magic_damage += 0.15;
}

/// The Warrior Emblem (`Player.cs:15533-15536`): `meleeDamage += 0.15f`.
fn warrior_emblem(p: &mut Player) {
    p.melee_damage += 0.15;
}

/// The Ranger Emblem (`Player.cs:15537-15540`): `rangedDamage += 0.15f`.
fn ranger_emblem(p: &mut Player) {
    p.ranged_damage += 0.15;
}

/// The Summoner Emblem (`Player.cs:15541-15544`): `minionDamage += 0.15f`.
fn summoner_emblem(p: &mut Player) {
    p.minion_damage += 0.15;
}

/// The Avenger Emblem (`Player.cs:15545-15551`): +12% to all four damage
/// classes, in the C# order magic → melee → ranged → minion.
fn avenger_emblem(p: &mut Player) {
    p.magic_damage += 0.12;
    p.melee_damage += 0.12;
    p.ranged_damage += 0.12;
    p.minion_damage += 0.12;
}

/// The Destroyer Emblem (`Player.cs:15005-15014`): +8 melee/ranged/magic
/// crit and +10% to all four damage classes. (The port's existing match
/// arm cited "Celestial Stone" for 1301 — 1301 is `ItemID.DestroyerEmblem`;
/// the Celestial Stone is 1865 and rides the sky-stone bundle below.)
fn destroyer_emblem(p: &mut Player) {
    p.melee_crit += 8;
    p.ranged_crit += 8;
    p.magic_crit += 8;
    p.melee_damage += 0.1;
    p.ranged_damage += 0.1;
    p.magic_damage += 0.1;
    p.minion_damage += 0.1;
}

/// The Putrid Scent (`Player.cs:14729-14739`): `aggro -= 400`, +5
/// melee/magic/ranged crit and +5% to all four damage classes.
fn putrid_scent(p: &mut Player) {
    p.aggro -= 400;
    p.melee_crit += 5;
    p.magic_crit += 5;
    p.ranged_crit += 5;
    p.melee_damage += 0.05;
    p.magic_damage += 0.05;
    p.ranged_damage += 0.05;
    p.minion_damage += 0.05;
}

/// The Flesh Knuckles (`Player.cs:14740-14743`): `aggro += 400` only.
fn flesh_knuckles(p: &mut Player) {
    p.aggro += 400;
}

/// The Power Glove (`Player.cs:15400-15406`): `kbGlove = true`,
/// `autoReuseGlove = true` (the reuse gate `TryAllowingItemReuse`,
/// `:53568-53584`), `meleeScaleGlove = true` (the `GetAdjustedItemScale`/
/// `ApplyMeleeScale` x1.1 melee arm, `:42970-42986`, consumed by
/// `melee_swing::adjusted_item_scale`), `meleeSpeed += 0.12f`.
fn power_glove(p: &mut Player) {
    p.kb_glove = true;
    p.auto_reuse_glove = true;
    // `Player.cs:15404`: `meleeScaleGlove = true` (the `GetAdjustedItemScale`
    // x1.1 melee arm, `player::adjusted_item_scale`).
    p.melee_scale_glove = true;
    p.melee_speed_bonus += 0.12;
}

/// The Mechanical Glove (`Player.cs:15470-15477`): the Power Glove's rows
/// plus `meleeDamage += 0.12f` (`meleeScaleGlove = true` at `:15474`, ported
/// and consumed by `melee_swing::adjusted_item_scale` like the other gloves).
fn mechanical_glove(p: &mut Player) {
    p.kb_glove = true;
    p.auto_reuse_glove = true;
    // `Player.cs:15474`: `meleeScaleGlove = true`.
    p.melee_scale_glove = true;
    p.melee_speed_bonus += 0.12;
    p.melee_damage += 0.12;
}

/// The Berserker's Glove (`Player.cs:14504-14510`): the POWER Glove's rows
/// (`kbGlove`/`autoReuseGlove`/`meleeScaleGlove`/`meleeSpeed`) plus
/// `aggro += 400`. NOTE: unlike the Mechanical
/// Glove/Fire Gauntlet there is NO `meleeDamage` row here — wave B's
/// original arm copied the Mechanical +0.12 in error; wave E's re-read
/// of the switch arm removed it (S1-C-12e dedupe).
fn berserker_glove(p: &mut Player) {
    p.kb_glove = true;
    p.auto_reuse_glove = true;
    // `Player.cs:14507`: `meleeScaleGlove = true`.
    p.melee_scale_glove = true;
    p.melee_speed_bonus += 0.12;
    p.aggro += 400;
}

/// The Fire Gauntlet (`Player.cs:15407-15415`): the Mechanical Glove's rows
/// plus `magmaStone = true` (S1-P-i10 — the melee OnFire3 consumer is
/// `melee_on_hit.rs::status_to_npc`, `:6542-6556`; the projectile consumers
/// stay unported). `autoReuseGlove` and `meleeScaleGlove` (`:15411`) are
/// both ported: the flag feeds `melee_swing::adjusted_item_scale`.
fn fire_gauntlet(p: &mut Player) {
    p.kb_glove = true;
    p.auto_reuse_glove = true;
    // `Player.cs:15411`: `meleeScaleGlove = true`.
    p.melee_scale_glove = true;
    p.melee_speed_bonus += 0.12;
    p.melee_damage += 0.12;
    p.magma_stone = true;
}

/// The `ApplyEquipFunctional` seam for the combat/damage family: returns
/// `true` when `kind` is one of the family's items and the arm was
/// applied, `false` for everything else (the caller's existing match
/// keeps those). The dispatch order follows the C# source order
/// (`:14504` → `:14729` → `:14740` → `:15005` → `:15400` → `:15407` →
/// `:15470` → `:15529`-`:15551`); each arm touches its own item only,
/// so the order is observationally irrelevant within one slot.
pub(crate) fn apply_combat_accessory(kind: u16, p: &mut Player) -> bool {
    match kind {
        // `Player.cs:14504-14510` (case 3992).
        3992 => berserker_glove(p),
        // `Player.cs:14729-14743`.
        3015 => putrid_scent(p),
        3016 => flesh_knuckles(p),
        // `Player.cs:15005-15014`.
        1301 => destroyer_emblem(p),
        // `Player.cs:15400-15415` (897/1343).
        897 => power_glove(p),
        1343 => fire_gauntlet(p),
        // `Player.cs:15470-15477`.
        936 => mechanical_glove(p),
        // `Player.cs:15529-15551`.
        489 => sorcerer_emblem(p),
        490 => warrior_emblem(p),
        491 => ranger_emblem(p),
        2998 => summoner_emblem(p),
        935 => avenger_emblem(p),
        _ => return false,
    }
    true
}

/// The sky-stone flag arms (`Player.cs:15513-15524`): the Celestial
/// Stone (1865) and Celestial Shell (3110) always set `skyStoneEffects`;
/// the Sun Stone (899) only by day, the Moon Stone (900) only at night
/// or during an eclipse. The caller passes only the gated functional
/// slots 3..9 (`Player.cs:13029-13035`), so armor slots 0..2 and locked
/// accessory slots cannot arm the bundle.
pub(crate) fn set_sky_stone_flag(equipped: &[u16], day_time: bool, eclipse: bool) -> bool {
    equipped.contains(&1865)
        || equipped.contains(&3110)
        || (equipped.contains(&899) && day_time)
        || (equipped.contains(&900) && (!day_time || eclipse))
}

impl Player {
    /// A5-C0159 — the C# `UpdateEquips` runs
    /// `ApplyEquipFunctional(m, GetEffectiveArmor(m))` over the gated slots
    /// 3..9 (`Player.cs:13025-13035`), so `skyStoneEffects` arms from a
    /// favorited (shared) loadout stone sitting in an air live slot — the
    /// same `GetEffectiveArmor` source `apply_equip_functional` and
    /// `apply_defense_accessories` already read. CROSS_FILE:
    /// `player.rs::update_equips` still fills `sky_stones` from raw
    /// `self.equipped[slot]`; it must call this method instead.
    pub(crate) fn sky_stone_flag(&self, day_time: bool, eclipse: bool) -> bool {
        let mut kinds = [0u16; 7];
        for slot in 3..10 {
            if self.is_item_slot_unlocked_and_usable(slot) {
                kinds[slot - 3] = self.get_effective_armor(slot).0.kind;
            }
        }
        set_sky_stone_flag(&kinds, day_time, eclipse)
    }
}

/// The `UpdateEquips` sky-stone bundle (`Player.cs:13075-13089`):
/// `lifeRegen += 2` (the port's `accessory_life_regen` fold runs it in
/// `player.rs` — this fn applies only the stat halves), `statDefense
/// += 4`, `meleeSpeed += 0.1f`, +10% melee/ranged/magic/minion damage,
/// +2 melee/ranged/magic crit, `pickSpeed -= 0.15f` (the port's bonus
/// field is the negation) and `minionKB += 0.5f`.
pub(crate) fn apply_sky_stone_effects(p: &mut Player) {
    p.stat_defense += 4;
    p.melee_speed_bonus += 0.1;
    p.melee_damage += 0.1;
    p.melee_crit += 2;
    p.ranged_damage += 0.1;
    p.ranged_crit += 2;
    p.magic_damage += 0.1;
    p.magic_crit += 2;
    // `pickSpeed -= 0.15f` — the port's bonus field is the negation.
    p.pick_speed_bonus += 0.15;
    p.minion_damage += 0.1;
    p.minion_kb += 0.5;
}

/// The `UpdateEquips` post-loop Ammo Cycler fold (`Player.cs:13041-13044`):
/// `rangedDamage += 0.08f` when `accAmmoCyclerDamage` — the flag the four
/// cycler accessories 6168/6169/6193/6194 grant (`:14621-14636`, the
/// ammo-mastery seam). ADDITIVE, like every other `rangedDamage` add: it
/// rides `weapon_damage_multiplier`'s ranged arms, melee/magic/minion are
/// untouched. A bool, so two cyclers fold once. Called from `update_equips`
/// (`player.rs`) right after the 3..10 accessory loop and BEFORE the
/// sky-stone bundle, in the C#'s statement order: cycler damage
/// (`:13041-13044`) before the Sharp Barb crit (`:13050-13054`) and the
/// sky-stone fold (`:13075-13089`), so the `rangedDamage` f32 sum is
/// `(base + 0.08) + 0.1` when both are active. The `manaFlower` fold
/// (`:13045-13049`) touches `manaCost` only. No RNG.
pub(crate) fn apply_ammo_cycler_damage(p: &mut Player) {
    p.ranged_damage += 0.08;
}

/// The `UpdateEquips` post-loop Sharp Barb fold (`Player.cs:13050-13054`):
/// `rangedCrit += 8` when `accSharpBarb` (6160, `:14592-14595`). ADDITIVE on the
/// crit CHANCE — the canonical per-hit model reads `Player.ranged_crit`
/// inside `projectile_hit_crit` at hit time (`projectile.rs`'s per-hit
/// block, `Projectile.cs:12883-12917`), so this is NOT a spawn stamp and
/// adds no draws. The barb's OTHER half (+1 arrow ammo damage,
/// `:54212-54216`) stays in `ammo.rs`'s resolver. Called after
/// [`apply_ammo_cycler_damage`] at the ammo-mastery seam tail. No RNG.
pub(crate) fn apply_sharp_barb_crit(p: &mut Player) {
    p.ranged_crit += 8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use crate::test_world_helpers;

    /// A spawned player (baseline: damage classes 1.0, crits 4, speed
    /// bonus 0 — `Player::spawn` `player.rs:6236`; baseline fields at
    /// `player.rs:6415-6421`).
    fn fresh() -> Player {
        Player::spawn(&test_world_helpers::ground())
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_class_emblems_raise_only_their_class_by_15_percent() {
        // `Player.cs:15529-15544`.
        let mut p = fresh();
        assert!(apply_combat_accessory(489, &mut p));
        assert!(near(p.magic_damage, 1.15));
        assert!(near(p.melee_damage, 1.0));
        assert!(near(p.ranged_damage, 1.0));
        assert!(near(p.minion_damage, 1.0));

        let mut p = fresh();
        assert!(apply_combat_accessory(490, &mut p));
        assert!(near(p.melee_damage, 1.15));
        assert!(near(p.magic_damage, 1.0));

        let mut p = fresh();
        assert!(apply_combat_accessory(491, &mut p));
        assert!(near(p.ranged_damage, 1.15));
        assert!(near(p.melee_damage, 1.0));

        let mut p = fresh();
        assert!(apply_combat_accessory(2998, &mut p));
        assert!(near(p.minion_damage, 1.15));
        assert!(near(p.ranged_damage, 1.0));
    }

    #[test]
    fn the_avenger_emblem_raises_all_four_classes_by_12_percent() {
        // `Player.cs:15545-15551`.
        let mut p = fresh();
        assert!(apply_combat_accessory(935, &mut p));
        assert!(near(p.melee_damage, 1.12));
        assert!(near(p.ranged_damage, 1.12));
        assert!(near(p.magic_damage, 1.12));
        assert!(near(p.minion_damage, 1.12));
        // No crit or speed rows.
        assert_eq!(p.melee_crit, 4);
        assert!(near(p.melee_speed_bonus, 0.0));
    }

    #[test]
    fn the_destroyer_emblem_adds_8_crit_and_10_percent_damage() {
        // `Player.cs:15005-15014` — the three non-minion crits +8 (the
        // spawn baseline is 4), all four damage classes +10%.
        let mut p = fresh();
        assert!(apply_combat_accessory(1301, &mut p));
        assert_eq!(p.melee_crit, 12);
        assert_eq!(p.ranged_crit, 12);
        assert_eq!(p.magic_crit, 12);
        assert!(near(p.melee_damage, 1.1));
        assert!(near(p.ranged_damage, 1.1));
        assert!(near(p.magic_damage, 1.1));
        assert!(near(p.minion_damage, 1.1));
    }

    #[test]
    fn the_putrid_scent_adds_5_crit_and_5_percent_damage() {
        // `Player.cs:14729-14739` — `aggro -= 400` (`p.aggro`, `:14731`) and
        // the crit/damage rows (the spawn baseline aggro is 0, `:18478`).
        let mut p = fresh();
        assert!(apply_combat_accessory(3015, &mut p));
        assert_eq!(p.aggro, -400, "aggro -= 400 (:14731)");
        assert_eq!(p.melee_crit, 9);
        assert_eq!(p.ranged_crit, 9);
        assert_eq!(p.magic_crit, 9);
        assert!(near(p.melee_damage, 1.05));
        assert!(near(p.ranged_damage, 1.05));
        assert!(near(p.magic_damage, 1.05));
        assert!(near(p.minion_damage, 1.05));
    }

    #[test]
    fn the_flesh_knuckles_grant_only_the_aggro() {
        // `Player.cs:14740-14743` — the arm is claimed (returns true) and
        // only `aggro += 400` lands (`p.aggro`, ported).
        let mut p = fresh();
        assert!(apply_combat_accessory(3016, &mut p));
        assert_eq!(p.aggro, 400, "aggro += 400 (:14742)");
        assert!(near(p.melee_damage, 1.0));
        assert!(near(p.minion_damage, 1.0));
        assert_eq!(p.melee_crit, 4);
        assert!(near(p.melee_speed_bonus, 0.0));
        assert!(!p.kb_glove);
    }

    #[test]
    fn the_glove_family_layers_speed_damage_and_knockback() {
        // Power Glove (`Player.cs:15400-15406`): speed + knockback only.
        let mut p = fresh();
        assert!(apply_combat_accessory(897, &mut p));
        assert!(p.kb_glove);
        assert!(p.melee_scale_glove, "meleeScaleGlove = true (:15404)");
        assert!(near(p.melee_speed_bonus, 0.12));
        assert!(near(p.melee_damage, 1.0));
        assert_eq!(p.aggro, 0);
        // The consumer: `GetAdjustedItemScale`/`ApplyMeleeScale`
        // (`Player.cs:42970-42986`) scales a melee item x1.1, others x1.0.
        assert!(near(
            crate::melee_swing::adjusted_item_scale(1.0, true, p.melee_scale_glove),
            1.1
        ));
        assert!(near(
            crate::melee_swing::adjusted_item_scale(1.0, false, p.melee_scale_glove),
            1.0
        ));

        // Mechanical Glove (`Player.cs:15470-15477`): + melee damage.
        let mut p = fresh();
        assert!(apply_combat_accessory(936, &mut p));
        assert!(p.kb_glove);
        assert!(p.melee_scale_glove, "meleeScaleGlove = true (:15474)");
        assert!(near(p.melee_speed_bonus, 0.12));
        assert!(near(p.melee_damage, 1.12));

        // Berserker's Glove (`Player.cs:14504-14510`): the POWER Glove
        // rows + `aggro += 400` — the C# arm has NO meleeDamage row
        // (wave B's +0.12 copy of the Mechanical row was removed in
        // wave E's re-read).
        let mut p = fresh();
        assert!(apply_combat_accessory(3992, &mut p));
        assert!(p.kb_glove);
        assert!(p.melee_scale_glove, "meleeScaleGlove = true (:14507)");
        assert_eq!(p.aggro, 400, "aggro += 400 (:14509)");
        assert!(near(p.melee_speed_bonus, 0.12));
        assert!(near(p.melee_damage, 1.0), "no meleeDamage row at :14504");

        // Fire Gauntlet (`Player.cs:15407-15415`): the Mechanical rows
        // + the magma stone flag (S1-P-i10 — the melee OnFire3 consumer
        // is `melee_on_hit.rs`).
        let mut p = fresh();
        assert!(apply_combat_accessory(1343, &mut p));
        assert!(p.kb_glove);
        assert!(p.melee_scale_glove, "meleeScaleGlove = true (:15411)");
        assert!(near(p.melee_speed_bonus, 0.12));
        assert!(near(p.melee_damage, 1.12));
        assert!(p.magma_stone, "the gauntlet arms the magma stone (:15413)");
    }

    #[test]
    fn the_sky_stone_and_cycler_ranged_adds_are_not_disjoint() {
        // a05-012: BOTH folds add to `rangedDamage` (0.1f sky-stone,
        // 0.08f cycler) — the old "disjoint stats" comment was wrong. C#
        // order: cycler (`Player.cs:13041-13044`) then sky-stone
        // (`:13075-13089`); `update_equips` now folds the cycler before the
        // sky-stone bundle, so the f32 sum is C#-exact. This pins that order.
        let mut p = fresh();
        apply_ammo_cycler_damage(&mut p);
        apply_sky_stone_effects(&mut p);
        assert_eq!(p.ranged_damage, (1.0f32 + 0.08) + 0.1);
        // The other stats stay on their own arms.
        assert!(near(p.melee_damage, 1.1));
        assert_eq!(p.ranged_crit, 6);
    }

    #[test]
    fn the_family_stacks_across_slots() {
        // Two emblems in two slots: the loop applies each arm once.
        let mut p = fresh();
        assert!(apply_combat_accessory(490, &mut p));
        assert!(apply_combat_accessory(935, &mut p));
        assert!(near(p.melee_damage, 1.27));
        assert!(near(p.ranged_damage, 1.12));
    }

    #[test]
    fn non_family_kinds_fall_through() {
        let mut p = fresh();
        for kind in [0u16, 53, 54, 405, 1865, 3110, 899, 900, 1858, 2220, 3224] {
            assert!(!apply_combat_accessory(kind, &mut p), "kind {kind}");
        }
        assert!(near(p.melee_damage, 1.0));
        assert_eq!(p.melee_crit, 4);
    }

    #[test]
    fn the_sky_stone_flag_follows_the_day_night_gates() {
        // `Player.cs:15513-15524`.
        let stone = [1865u16];
        let shell = [3110u16];
        let sun = [899u16];
        let moon = [900u16];
        assert!(set_sky_stone_flag(&stone, true, false));
        assert!(set_sky_stone_flag(&stone, false, false));
        assert!(set_sky_stone_flag(&shell, false, false));
        assert!(set_sky_stone_flag(&sun, true, false));
        assert!(!set_sky_stone_flag(&sun, false, false));
        // An eclipse keeps the Sun Stone off (the C# gate is dayTime
        // only) and the Moon Stone on.
        assert!(!set_sky_stone_flag(&sun, false, true));
        assert!(!set_sky_stone_flag(&moon, true, false));
        assert!(set_sky_stone_flag(&moon, false, false));
        assert!(set_sky_stone_flag(&moon, true, true));
        assert!(!set_sky_stone_flag(&[0u16], false, false));
    }

    /// A5-C0159 — `Player.cs:13025-13035` (`ApplyEquipFunctional(m,
    /// GetEffectiveArmor(m))`): a favorited shared loadout Celestial
    /// Stone/Shell/Sun/Moon Stone in an air live slot arms `skyStoneEffects`
    /// in the gated functional slots 3..9; an unshared stored item does not,
    /// and a non-stone shared item does not.
    #[test]
    fn a5_c0159_sky_stone_flag_reads_effective_shared_armor() {
        let slot = |kind: u16| crate::item::ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: 1,
            prefix: 0,
        };
        let mut p = fresh();
        assert!(!p.sky_stone_flag(true, false), "no stone equipped");
        // Shared Celestial Stone in slot 5, live `equipped[5]` stays air.
        p.loadouts[1].armor[5] = slot(1865);
        p.loadouts[1].set_shared(5, true);
        assert_eq!(p.equipped[5], 0, "live slot is air");
        assert_eq!(p.get_effective_armor(5).0.kind, 1865);
        assert!(p.sky_stone_flag(true, false));
        assert!(p.sky_stone_flag(false, false));
        // Unshared: the raw live slot wins and is empty.
        p.loadouts[1].set_shared(5, false);
        assert!(!p.sky_stone_flag(true, false));
        // Shared Sun Stone: day only; shared Moon Stone: night/eclipse only.
        p.loadouts[1].armor[6] = slot(899);
        p.loadouts[1].set_shared(6, true);
        assert!(p.sky_stone_flag(true, false));
        assert!(!p.sky_stone_flag(false, true));
        p.loadouts[1].armor[6] = slot(900);
        assert!(!p.sky_stone_flag(true, false));
        assert!(p.sky_stone_flag(false, false));
        assert!(p.sky_stone_flag(true, true));
        // Gated slot 9 (master mode only) stays ignored while locked.
        p.loadouts[1].armor[6] = crate::item::EMPTY_SLOT;
        p.loadouts[1].set_shared(6, false);
        p.loadouts[1].armor[9] = slot(1865);
        p.loadouts[1].set_shared(9, true);
        assert!(!p.sky_stone_flag(true, false));
        p.buffs.master_mode = true;
        assert!(p.sky_stone_flag(true, false));
    }

    #[test]
    fn the_sky_stone_bundle_folds_the_update_equips_stats() {
        // `Player.cs:13075-13089` (the `lifeRegen += 2` half rides the
        // port's `accessory_life_regen` fold in `player.rs`).
        let mut p = fresh();
        apply_sky_stone_effects(&mut p);
        assert_eq!(p.stat_defense, 4);
        assert!(near(p.melee_speed_bonus, 0.1));
        assert!(near(p.melee_damage, 1.1));
        assert!(near(p.ranged_damage, 1.1));
        assert!(near(p.magic_damage, 1.1));
        assert!(near(p.minion_damage, 1.1));
        assert_eq!(p.melee_crit, 6);
        assert_eq!(p.ranged_crit, 6);
        assert_eq!(p.magic_crit, 6);
        assert!(near(p.pick_speed_bonus, 0.15));
        assert!(near(p.minion_kb, 0.5));
    }

    #[test]
    fn the_ammo_cycler_fold_adds_8_percent_ranged_only() {
        // `Player.cs:13041-13044` — ADDITIVE `rangedDamage += 0.08f`;
        // melee/magic/minion and every crit stay at the spawn baseline.
        let mut p = fresh();
        apply_ammo_cycler_damage(&mut p);
        assert!(near(p.ranged_damage, 1.08));
        assert!(near(p.melee_damage, 1.0));
        assert!(near(p.magic_damage, 1.0));
        assert!(near(p.minion_damage, 1.0));
        assert_eq!((p.melee_crit, p.ranged_crit, p.magic_crit), (4, 4, 4));
    }

    #[test]
    fn the_sharp_barb_fold_adds_8_ranged_crit_only() {
        // `Player.cs:13050-13054` — ADDITIVE `rangedCrit += 8` on the crit
        // CHANCE (the per-hit roll reads it); no damage row, no other crit.
        let mut p = fresh();
        apply_sharp_barb_crit(&mut p);
        assert_eq!(p.ranged_crit, 12);
        assert_eq!((p.melee_crit, p.magic_crit), (4, 4));
        assert!(near(p.ranged_damage, 1.0));
        assert!(near(p.melee_damage, 1.0));
        assert!(near(p.magic_damage, 1.0));
        assert!(near(p.minion_damage, 1.0));
    }
}
