//! Player simulation (plan stage A4): the deterministic input assembly and the
//! fixed 60 Hz `Player::update` stepping with the render interpolation the
//! camera follows.

use glam::Vec2;
use winit::keyboard::KeyCode;

use crate::app::App;
use crate::inv::{ARMOR, MISC};
use crate::item::ItemSlot;
use crate::player::{Player, PlayerInput};

/// `Player.GetEffectiveArmor` (`Player.cs:5687-5707`) over the tick's live armor
/// row: a non-air live slot is returned verbatim, an air one asks the
/// shared-loadout fallback (`armor_sets.rs:835-841` pattern).
fn effective_armor_slot(p: &Player, armor: &[ItemSlot; ARMOR], slot: usize) -> ItemSlot {
    if armor[slot].count != 0 {
        armor[slot]
    } else {
        p.get_effective_armor(slot).0
    }
}

/// The ammo-mastery grant seam (M3-ITEM-6, Phase 3) — the port's home for the
/// C#'s `Player.ResetEffects` clear + `UpdateBuffs`/`UpdateEquips` re-derive of
/// the ten ammo flags and the cycling mode.
///
/// The clear (`ResetEffects`, `Player.cs:18491-18494`, `:18497-18498`,
/// `:18551-18552`, `:18576`, `:18580`, `:18624`, `:18706-18708`, `:18765`)
/// and the two grant families run in the C#'s own order:
/// `UpdateBuffs` (`:25747`) before `UpdateEquips` (`:25814`). The seam lives in
/// `world_sim` rather than inside `Player::update` because it reads the App's
/// equipment arrays (`App.equip`), which the fixed-step tick does not see — the
/// vanilla hosts it inside `Player.Update` over `this.armor`/`this.miscEquips`.
///
/// Scan scopes, transcribed from `UpdateEquips` (`Player.cs:12983-13035`):
/// - the buff flags (16/93/112) from the buff slots, like the C#'s buff loop
///   (`:10091-10095`, `:10153-10156`, `:10268-10271`);
/// - the ammo-cost armor-set flags from `GetEffectiveArmor(0..10)` — the port's
///   `equip.armor[0..10]` (3 armor + 7 accessories, `ui/inventory.rs:395-421`);
/// - the quiver / Sharp Barb / cycler accessories from `ApplyEquipFunctional`'s
///   accessory slots 3..10 (`:13029-13035`). `miscEquips` (pet/light/cart/
///   mount/hook) is NOT a functional-accessory host in the C# and is not
///   scanned; the 7th accessory lives in `armor[9]` (`IsItemSlotUnlockedAndUsable`).
pub(crate) fn grant_ammo_mastery_with_buffs(
    p: &mut Player,
    armor: &[ItemSlot; ARMOR],
    _misc: &[ItemSlot; MISC],
    buff_types: &[i32],
) {
    // The clear: every flag false, every count zero, the mode None — the grants
    // below re-set them from this tick's equipment (the house `ResetEffects`
    // pattern, the `pinned_*` grant's shape in `player.rs:1717-1785`).
    p.magic_quiver = false;
    p.has_molten_quiver = false;
    p.acc_sharp_barb = false;
    // A6 — `ResetEffects`' `accAmmoCyclerDamage = false` (`Player.cs:18624`).
    p.acc_ammo_cycler_damage = false;
    p.ammo_box = false;
    p.ammo_potion = false;
    p.huntress_ammo_cost90 = false;
    p.chloro_ammo_cost80 = false;
    p.ammo_cost80 = false;
    p.ammo_cost75 = false;
    p.archery = false;
    p.ammo_cycling.mode = crate::ammo::AmmoCyclingMode::None;
    // `UpdateBuffs` first (`Player.cs:25747`, before `UpdateEquips` `:25814`):
    // the three buff flags the C# grants inside the buff loop's `else if` chain.
    // `buff_types` is the snapshot taken at the START of `UpdateBuffs` (the
    // guard `if (buffType[j] <= 0 || buffTime[j] <= 0) continue;` runs BEFORE
    // `buffTime[j]--`, `Player.cs:9942`/`:9948`), so a buff on its expiry tick
    // still arms its flag — the post-purge `active_types()` would drop it.
    for &bt in buff_types {
        match bt {
            // `:10091-10095` — the Archery Potion: the speed flag and its
            // `arrowDamage *= 1.1f` half (S1-C-4: the multiplier's bow arm
            // reads it now).
            16 => {
                p.archery = true;
                p.arrow_damage *= 1.1;
            }
            // `:10153-10156` — the Ammo Box buff.
            93 => p.ammo_box = true,
            // `:10268-10271` — the Ammo Reservation buff.
            112 => p.ammo_potion = true,
            _ => {}
        }
    }
    // `UpdateEquips` → `GrantArmorBenefits` over the ten functional armor slots
    // (`GetEffectiveArmor(0..10)`, `Player.cs:13002-13013`): the armor-set
    // ammo-cost flags. The call-site gates are the C# check at `:13005`:
    // `!effectiveArmor.IsAir && IsItemSlotUnlockedAndUsable(k) &&
    // (!effectiveArmor.expertOnly || Main.expertMode) &&
    // UpdateEquips_CanItemGrantBenefits(k, effectiveArmor)`. The stat halves
    // (rangedDamage/crit adds) are M3-EQUIP-3's and stay out of this layer.
    for slot_index in 0..10 {
        let effective = effective_armor_slot(p, armor, slot_index);
        if !p.is_item_slot_unlocked_and_usable(slot_index) {
            continue; // `:13005`
        }
        let Some(def) = crate::registry::get(effective.kind) else {
            continue;
        };
        if def.expert_only && !p.buffs.expert_mode {
            continue; // `:13005`
        }
        // `UpdateEquips_CanItemGrantBenefits` (`Player.cs:12952-12973`)
        let grants = match slot_index {
            0 => def.head_slot > -1,
            1 => def.body_slot > -1,
            2 => def.leg_slot > -1,
            _ => def.accessory,
        };
        if !grants {
            continue;
        }
        match effective.kind {
            // `:13262-13266`, `:13715-13722` — the Huntress's Jerkin / the Crystal Ninja set.
            3804 | 4983 => p.huntress_ammo_cost90 = true,
            // `:13733-13737` — the Chlorophyte Helmet.
            1002 => p.chloro_ammo_cost80 = true,
            // `:13783-13797` — the Shroomite helmets' STAT halves (+5 ranged
            // crit and the ammo-family `*Damage *= 1.12f`) are applied ONCE
            // by the per-piece `ARMOR_STATS` fold in `update_equips`
            // (`player.rs`); review P1 removed the duplicate stat grant that
            // lived here so the full tick does not double them (+10/×1.2544).
            // `:13798-13803`, `:13305-13309` — the Shroomite Breastplate / the Huntress set.
            1549 | 3878 => p.ammo_cost80 = true,
            // `:13993-13998` — the Vortex Breastplate.
            2758 => p.ammo_cost75 = true,
            _ => {}
        }
    }
    // `ApplyEquipFunctional`'s accessory switch arms over the armor
    // accessory slots 3..10 (`Player.cs:13029-13035`).
    let apply_accessory = |p: &mut Player, kind: u16| match kind {
        // `:14557-14561`, `:14686-14692`, `:14574-14578`, `:15432-15436` — the
        // Magic Quiver family. 4002 Molten / 6181 Phoenix also convert the wooden
        // arrow (`hasMoltenQuiver`, `:14560`, `:14689`); 4006 Stalker's also
        // carries the `aggro -= 400` row (`:14574-14578`); 1321 the plain
        // quiver only grants the speed/roll flag.
        4002 | 6181 => {
            p.magic_quiver = true;
            p.has_molten_quiver = true;
            p.arrow_damage_additive_stack += 0.1;
        }
        4006 => {
            // `:14574-14578` — `aggro -= 400; magicQuiver = true;
            // arrowDamageAdditiveStack += 0.1f;` in the source order.
            p.aggro -= 400;
            p.magic_quiver = true;
            p.arrow_damage_additive_stack += 0.1;
        }
        1321 => {
            p.magic_quiver = true;
            p.arrow_damage_additive_stack += 0.1;
        }
        // `:14593-14595` — the Sharp Barb.
        6160 => p.acc_sharp_barb = true,
        // `:14621-14636` — the cycler accessories grant the mode (a later
        // matching slot wins, like the C#'s `switch` in slot order) AND
        // `accAmmoCyclerDamage` (A6 — every one of the four arms sets it,
        // including 6194's "no cycling"; the +8% ranged fold rides the
        // seam tail below).
        6168 => {
            p.ammo_cycling.mode = crate::ammo::AmmoCyclingMode::AmmoSlots;
            p.acc_ammo_cycler_damage = true;
        }
        6169 => {
            p.ammo_cycling.mode = crate::ammo::AmmoCyclingMode::FullInventory;
            p.acc_ammo_cycler_damage = true;
        }
        6193 => {
            p.ammo_cycling.mode = crate::ammo::AmmoCyclingMode::Random;
            p.acc_ammo_cycler_damage = true;
        }
        // `:14633-14636` — the "no cycling" accessory resets the mode
        // but STILL grants the damage flag (`:14635`).
        6194 => {
            p.ammo_cycling.mode = crate::ammo::AmmoCyclingMode::None;
            p.acc_ammo_cycler_damage = true;
        }
        _ => {}
    };
    // `UpdateEquips` → `ApplyEquipFunctional` over the accessory slots 3..10
    // (`Player.cs:13029-13035`): the quivers, the Sharp Barb and the four
    // cycler accessories. The
    // call site gates `IsItemSlotUnlockedAndUsable(m)` (`:13031`), and
    // `ApplyEquipFunctional` early-returns on `expertOnly` (`:14463-14466`);
    // it does NOT apply `UpdateEquips_CanItemGrantBenefits` (the switch runs
    // for any held item in the row).
    for slot_index in 3..10 {
        if !p.is_item_slot_unlocked_and_usable(slot_index) {
            continue; // `:13031`
        }
        let effective = effective_armor_slot(p, armor, slot_index);
        let Some(def) = crate::registry::get(effective.kind) else {
            continue;
        };
        if def.expert_only && !p.buffs.expert_mode {
            continue; // `:14463-14466`
        }
        apply_accessory(p, effective.kind);
    }
    // S1-C-12 wave D — the completed ammo sets' cost flags
    // (`ArmorSetBonuses.Benefits.Fossil`/`CobaltRanged`/`MythrilRanged` →
    // `ammoCost80`, `AdamantiteRanged` → `ammoCost75`,
    // `ArmorSetBonuses.cs:337-340`/`:174-177`/`:189-192`/`:205-208`). The
    // C# grants them inside `UpdateArmorSets` (`Player.cs:25866`), but the
    // port's clear above runs AFTER that update in the tick — so the grant
    // lives here, after the clear, before the shoot path reads the flags.
    crate::armor_sets::grant_set_ammo_flags(p, armor);
    // A6: the two `UpdateEquips` post-loop stat folds for the flags granted
    // above (`Player.cs:13041-13044` cycler +8% ranged, `:13050-13054`
    // Sharp Barb +8 ranged crit) now run inside `player.rs::update_equips`
    // (before the sky-stone bundle, matching the C# statement order); the
    // flags are re-derived there before `update_equips` from the same slots.
    // The barb's +1-arrow-damage half stays the `ammo.rs` resolver's
    // (`:54212-54216`), untouched here.
}

/// Back-compat wrapper for the callers that cannot see the pre-tick buff
/// snapshot (the editing/doors aliases and the armor-set witness): re-derive
/// the types from the current slots. The world-sim tick uses
/// [`grant_ammo_mastery_with_buffs`] with the `UpdateBuffs`-start snapshot.
pub(crate) fn grant_ammo_mastery(
    p: &mut Player,
    armor: &[ItemSlot; ARMOR],
    misc: &[ItemSlot; MISC],
) {
    let buff_types = p.buffs.active_types();
    grant_ammo_mastery_with_buffs(p, armor, misc, &buff_types);
}

/// The mechanical-accessory half of `Player.UpdateEquips` (S1-P-i34) — the
/// wire-visibility goggles and the auto-actuator. The flags clear in
/// `ResetEffects` (`Player.cs:18625`, `:18634-18635`, `:18793-18794`, run inside `Player::update`)
/// and re-derive here from this tick's equipment, in the C#'s scan order.
///
/// `RefreshMechanicalAccsFromItemType` (`Player.cs:12882-12924`) is called
/// from three places: the 58-slot inventory scan (`UpdateEquips`,
/// `:12983-12997`), `GrantArmorBenefits` over the ten functional armor slots
/// (`:13002-13013`), and `ApplyEquipFunctional` over the
/// accessory slots (`:13029-13035`). The port folds the inventory + armor
/// scopes into one pass (the flags are idempotent ORs, so order is immaterial);
/// the held-item arm (`ApplyEquipFunctional`'s `currentItem.type == 3624`,
/// `:15396-15399`) runs on the selected slot.
///
/// Scope: the Mechanical Lens (3619) / Wire Kite (3611) `InfoAccMechShowWires`
/// (`:12884-12887`); the Ruler (486) / Wire Kite `rulerLine` (`:12888-12891`),
/// the Laser Ruler (2799) / Wire Kite `rulerGrid` (`:12892-12895`); the Paint
/// Sprayer (2216) / Architect Gizmo Pack (3061) / Hand of Creation (5126)
/// `autoPaint` (`:12896-12899`); the Actuation Accessory (3624) `autoActuator`
/// (`:12900-12903`); the Encumbering Stone (4346) `preventAllItemPickups`
/// (`:12904-12907`); the Guide to Critter Companions (4767) / upgrade (5323)
/// `dontHurtCritters` (`:12908-12911`); the DontHurtNatureBook (5309) /
/// upgrade (5323) `dontHurtNature` (`:12912-12915`); Lucy the Axe (5095)
/// `hasLucyTheAxe` (`:12916-12919`); and the Old-Style Parkour Book (6190)
/// `oldStyleParkour` (`:12920-12923`). The placement consumer
/// (`PlaceThing_Tiles_PlaceIt_AutoPaintAndActuate`, `:40991-41067`) is
/// PORTED — both halves (`world_sim/editing/auto_actuator.rs` +
/// `auto_paint.rs`, wired at the `place_tile` tail); the block-swap
/// consumer (`:40297-40306`) is ported in `block_swap.rs`.
pub(crate) fn grant_mechanical_accs(
    p: &mut Player,
    inventory: &[ItemSlot],
    coins: &[ItemSlot],
    ammo: &[ItemSlot],
    armor: &[ItemSlot; ARMOR],
    held_kind: u16,
) {
    // The inventory scan (`UpdateEquips`, `Player.cs:12983-12997`): the port's
    // 50-slot grid plus the coin/ammo rows the C# keeps in the same 58-slot
    // array (c26645 — the C# loop walks all 58 slots).
    for slot in inventory.iter().chain(coins).chain(ammo) {
        refresh_mechanical_acc_from_item_type(p, slot.kind);
    }
    // c2852 — `Player.cs:12993-12996` + `:13014-13025`: while the Void Bag
    // (4131) sits in the 58-slot inventory (`flag`), the `UpdateEquips` bank4
    // walk refreshes every item that `ItemID.Sets.WorksInVoidBag` allows
    // (all but 4346/5095, `ItemID.cs:80`). `void_vault_enabled` is the tick's
    // 4131 flag (`Player.cs:24730`, the port's 58-slot stand-in).
    if p.void_vault_enabled {
        for i in 0..p.banks[3].len() {
            let slot = p.banks[3][i];
            if slot.kind == 4346 || slot.kind == 5095 {
                continue;
            }
            refresh_mechanical_acc_from_item_type(p, slot.kind);
            // A01-0014 — `Player.cs:13021`: the same bank4 walk also runs
            // `RefreshInfoAccsFromItemType(type2)` for the allowed kinds.
            p.refresh_info_accs_from_item_type(slot.kind);
        }
    }
    // `GrantArmorBenefits` over the ten functional armor slots
    // (`GetEffectiveArmor(0..10)`, `Player.cs:13002-13013`): 3 armor + 7
    // accessories. The vanity half (slots 10..20) grants nothing here.
    // The call site gates each row: `IsItemSlotUnlockedAndUsable(k)`,
    // `(!effectiveArmor.expertOnly || Main.expertMode)` and
    // `UpdateEquips_CanItemGrantBenefits(k, effectiveArmor)` (`Player.cs:
    // 13005`), the same trio the sibling `grant_summon_caps` applies.
    for slot_index in 0..10 {
        let effective = effective_armor_slot(p, armor, slot_index);
        if !p.is_item_slot_unlocked_and_usable(slot_index) {
            continue; // `:13005`
        }
        let Some(def) = crate::registry::get(effective.kind) else {
            continue;
        };
        if def.expert_only && !p.buffs.expert_mode {
            continue; // `:13005`
        }
        // `UpdateEquips_CanItemGrantBenefits` (`Player.cs:12952-12973`)
        let grants = match slot_index {
            0 => def.head_slot > -1,
            1 => def.body_slot > -1,
            2 => def.leg_slot > -1,
            _ => def.accessory,
        };
        if !grants {
            continue;
        }
        refresh_mechanical_acc_from_item_type(p, effective.kind);
    }
    // The held-item arm (`ApplyEquipFunctional`, `Player.cs:15396-15399`):
    // the Actuation Accessory in hand also grants `autoActuator`.
    refresh_mechanical_acc_from_item_type(p, held_kind);
}

/// A05-C0141 — the IN-TICK `UpdateEquips` call site of
/// [`grant_mechanical_accs`] (`Player.cs:12987` `RefreshMechanicalAccsFromItemType`
/// in the 58-slot scan, `:13011` `GrantArmorBenefits` over the ten functional
/// armor slots). The grant must run inside `Player::update_with_grapple_pooled`
/// at the `update_equips` slot: AFTER `ResetEffects` cleared the flags
/// (`:18879-18883`) and BEFORE `UpdateBuffs`/movement/JumpMovement/dashes read
/// `oldStyleParkour`/`dontHurtCritters` (`:26873`). Before this seam the grant
/// ran post-tick only (`world_sim::player::update_player_body`), so every
/// in-tick consumer saw `false`. `armor` is the tick's live `armor_items`
/// snapshot (the same `GetEffectiveArmor` source `update_equips` reads).
///
/// Wired from `crates/tr-app/src/player.rs::update_with_grapple_pooled`
/// (ch-15's file — cross-file, see FIXES7/progress/fix-ch-36.md).
#[allow(dead_code)] // wired in-tick by the player.rs cross-file patch (A05-C0141)
pub(crate) fn grant_mechanical_accs_in_tick(
    p: &mut Player,
    inventory: &[ItemSlot; crate::item::INV],
    coins: &[ItemSlot],
    ammo: &[ItemSlot],
    held_kind: u16,
) {
    let armor = p.armor_items;
    grant_mechanical_accs(p, inventory, coins, ammo, &armor, held_kind);
}

/// `Player.RefreshMechanicalAccsFromItemType` (`Player.cs:12882-12924`): the
/// builder/wiring toggles, the Encumbering Stone's `preventAllItemPickups`
/// (`:12904-12907`) and the Old-Style Parkour Book's `oldStyleParkour`
/// (`:12920-12923`).
fn refresh_mechanical_acc_from_item_type(p: &mut Player, kind: u16) {
    // `:12884-12887` — the Mechanical Lens / Wire Kite show the wires.
    if kind == 3619 || kind == 3611 {
        p.info_acc_mech_show_wires = true;
    }
    // `:12888-12891` — the Ruler / Wire Kite show the ruler line.
    if kind == 486 || kind == 3611 {
        p.ruler_line = true;
    }
    // `:12892-12895` — the Laser Ruler / Wire Kite show the ruler grid.
    if kind == 2799 || kind == 3611 {
        p.ruler_grid = true;
    }
    // `:12896-12899` — the Paint Sprayer / Architect Gizmo Pack / Hand Of
    // Creation auto-paint. The held-item arms (`:15372-15379`/:15380-15386/
    // :15387-15395) grant the same flag for the same three kinds — the
    // caller's held-kind pass covers them (the 3624 precedent).
    if kind == 2216 || kind == 3061 || kind == 5126 {
        p.auto_paint = true;
    }
    // `:12900-12903` — the Actuation Accessory auto-places actuators.
    if kind == 3624 {
        p.auto_actuator = true;
    }
    // `:12904-12907` — the Encumbering Stone blocks every item pickup
    // (except `ItemID.Sets.IgnoresEncumberingStone`, `items.rs`).
    if kind == 4346 {
        p.prevent_all_item_pickups = true;
    }
    // `:12908-12911` — the Guide to Critter Companions (4767) and its
    // upgrade (5323) arm `dontHurtCritters` (the Inferno aura's critter
    // refusal reads it, `Player.cs:20660`).
    if kind == 4767 || kind == 5323 {
        p.dont_hurt_critters = true;
    }
    // `:12912-12915` — the Guide to Critter Companions' upgrade (5323) also
    // stops nature tiles; the DontHurtNatureBook (5309) does it alone.
    if kind == 5309 || kind == 5323 {
        p.dont_hurt_nature = true;
    }
    // `:12916-12919` — Lucy the Axe (5095) raises the idle-message latch.
    if kind == 5095 {
        p.has_lucy_the_axe = true;
    }
    // `:12920-12923` — the Old-Style Parkour Book switches the parkour rules.
    if kind == 6190 {
        p.old_style_parkour = true;
    }
}

/// The summon-cap half of `Player.UpdateEquips` (M4-PROJ-8 phase 2): the
/// armor rows (`GrantArmorBenefits` over `GetEffectiveArmor(0..10)`,
/// `Player.cs:13189-14038`) and the equipped-accessory rows in
/// `ApplyEquipFunctional` (`Player.cs:14461`, rows `:15416-15431`) over
/// the accessory slots 3..10
/// raise `maxMinions`/`maxTurrets`. ONLY the budget deltas port — the
/// `minionDamage`/`whipRange`/`minionKB` halves have no port consumer yet
/// (M3-EQUIP-3 / the M4 follow-ups) and the DD2 turret-set rows (`:13218-13222`,
/// `:13258-13319`, the `dd2Accessory` flag `:14467-14470`/`:13090-13094`) sit outside the
/// phase's cited scope (M4-EVENT-5). Recorded in the phase discovery.
///
/// The armor scan carries the C# call-site gates: `IsItemSlotUnlockedAndUsable`
/// (`:13005`), `(!expertOnly || Main.expertMode)` (`:13005`) and
/// `UpdateEquips_CanItemGrantBenefits` (`:12952-12973`: head/body/leg class for
/// slots 0-2, `item.accessory` for 3-9). The accessory scan is the
/// `ApplyEquipFunctional` call site (`:13029-13035`): `IsItemSlotUnlockedAndUsable`
/// plus that function's `expertOnly` early return (`:14463-14466`). `miscEquips` is not
/// a functional-accessory host in the C# and is not scanned.
pub(crate) fn grant_summon_caps(p: &mut Player, armor: &[ItemSlot; ARMOR], world: &tr_core::World) {
    // `Main.tenthAnniversaryWorld` — the port reads the world's seed flag
    // (`World.seeds`, the `world_sim/npcs.rs:2895` stand-in pattern); the
    // save-header wiring lands with M5-SEED-1, so a loaded .wld carries it
    // only through world creation's anniversary seed option until then.
    let tenth_anniversary = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    // `GrantArmorBenefits` (`:13189+`): the armor-piece and accessory slots
    // 0..10, each row once per equipped kind. The C# reads
    // `GetEffectiveArmor(k)` (`Player.cs:13004`) with the `:13005` gate trio.
    for slot_index in 0..10 {
        let effective = effective_armor_slot(p, armor, slot_index);
        if !p.is_item_slot_unlocked_and_usable(slot_index) {
            continue; // `:13005`
        }
        let Some(def) = crate::registry::get(effective.kind) else {
            continue;
        };
        if def.expert_only && !p.buffs.expert_mode {
            continue; // `:13005`
        }
        // `UpdateEquips_CanItemGrantBenefits` (`Player.cs:12952-12973`)
        let grants = match slot_index {
            0 => def.head_slot > -1,
            1 => def.body_slot > -1,
            2 => def.leg_slot > -1,
            _ => def.accessory,
        };
        if !grants {
            continue;
        }
        match effective.kind {
            238 if tenth_anniversary => p.max_minions += 1, // :13339-13345
            3777 | 3778 | 4873 | 4899 | 5524 | 5068 | 2361 | 2362 | 3267 | 1832 | 1834 => {
                p.max_minions += 1
            }
            1158..=1161 | 2370..=2371 | 2372 => p.max_minions += 1,
            3381 => {
                // `:13957-13962`: +1 minion and +1 turret together.
                p.max_minions += 1;
                p.max_turrets += 1;
            }
            // F4-11 · c13553-c13557 — the DD2 per-piece `maxTurrets` rows now
            // live in `player.rs::grant_armor_benefits` beside the completed
            // set +1 (one pass, as in C# `GrantArmorBenefits`).
            3382 | 3383 => p.max_minions += 2, // :13963-13968
            1833 => p.max_minions += 2,        // :14027-14031
            _ => {}
        }
        // S1-P-i27 — the whip-range armor halves beside the cap rows:
        // `:13939-13942` the Tiki Mask (1159) `whipRangeMultiplier +=
        // 0.1f`; `:13963-13968` the Stardust Plate/Leggings (3382/3383)
        // `+= 0.15f`. (The rows' `minionDamage` halves ride the
        // `set_stats`/combat folds; the cap halves above.)
        match effective.kind {
            1159 => p.whip_range_multiplier += 0.1,
            3382 | 3383 => p.whip_range_multiplier += 0.15,
            _ => {}
        }
    }
    // `ApplyEquipFunctional`'s equipped-accessory summon rows
    // (`Player.cs:14461`, rows `:15416-15431`): the
    // Pygmy Necklace (1845) and the Papyrus Scarab (1864) — the 1167 row's
    // minionKB/minionDamage halves carry no budget delta. The call site wraps
    // the effective row (`GetEffectiveArmor(m)`, `:13033`) with
    // `IsItemSlotUnlockedAndUsable(m)` (`:13031`) and the function's
    // `expertOnly` early return (`:14463-14466`).
    for slot_index in 3..10 {
        if !p.is_item_slot_unlocked_and_usable(slot_index) {
            continue; // `:13031`
        }
        let effective = effective_armor_slot(p, armor, slot_index);
        let Some(def) = crate::registry::get(effective.kind) else {
            continue;
        };
        if def.expert_only && !p.buffs.expert_mode {
            continue; // `:14463-14466`
        }
        match effective.kind {
            1864 | 1845 => p.max_minions += 1,
            _ => {}
        }
    }
}

/// The tracked mouse-button hold state (`App::mouse_down`/`place_down`/
/// `mouse_back_held`) in the [`crate::input_map::MouseHeld`] shape the bind
/// resolvers take. `a19-input-map-1`.
fn mouse_held(app: &App) -> crate::input_map::MouseHeld {
    crate::input_map::MouseHeld {
        left: app.mouse_down,
        right: app.place_down,
        back: app.mouse_back_held,
        middle: app.mouse_middle_held,
        forward: app.mouse_forward_held,
    }
}

pub(crate) fn player_input(
    app: &App,
    binds: &[String; crate::input_map::BIND_COUNT],
    map_open: bool,
    text_input: bool,
    hold_right: bool,
    hold_jump: bool,
) -> PlayerInput {
    // The `useTurn` direction lock's inputs (`Player.cs:19950`): the swing
    // state and the held item's `useTurn` flag, both read fresh each tick.
    let item_in_use = app.swing > 0.0;
    // A05-0157: the cursor stack is the held item while `selected == 58`
    // (`Player.HeldItem` = `inventory[selectedItem]`, `Player.cs:3840`/`:5125`).
    let held_kind = if app.selection.cursor_selected {
        app.mouse_item.kind
    } else {
        app.inventory[app.selected].kind
    };
    let held_use_turn = crate::registry::get(held_kind).is_some_and(|d| d.use_turn);
    if map_open || text_input {
        // `PlayerInput.cs:1516-1519`: while `WritingText` the C# clears the
        // pressed-key list, so every movement/mana/buff trigger is inert. The
        // map's fullscreen branch (`Player.cs:24950-24986`) zeroes the same
        // movement half; keep the use/turn state either way.
        return PlayerInput {
            left: false,
            right: false,
            jump: false,
            down: false,
            up: false,
            hook: false,
            dash: false,
            armor_set_ability: false,
            item_in_use,
            held_use_turn,
            water_style: app.water_style() as i32,
        };
    }
    // `Player.controlLeft`/`controlRight`/`controlJump`/`controlDown` off
    // `Main.cLeft`/`cRight`/`cJump`/`cDown` (`Main.cs:2161-2187`). The
    // vanilla keyboard profile binds only these four `c*` rows (the arrows are
    // menu keys — `input_profiles.rs`'s `KB_UI`); `is_bound` already covers an
    // arrow the player explicitly rebinds, so there is no hard-coded arrow
    // fallback. `is_bound_hold` also sees the tracked mouse buttons, so a
    // `Mouse1`/`Mouse2` rebind fires here (`PlayerInput.cs:1511-1521`, drain
    // `a19-input-map-1`).
    let mouse = mouse_held(app);
    let any = |action: crate::input_map::Action| {
        crate::input_map::is_bound_hold(binds, action, app.keys.iter(), mouse)
    };
    // The dedicated `Dash` trigger (`TriggersSet.cs:825`: `controlDash =
    // Dash`; `Player.cs:21723-21768`): the live manage-controls profile's
    // `Dash` row — keyboard keys plus the tracked mouse buttons (the same
    // joined-list rule as `is_bound_hold`).
    let dash_keys = app
        .ingame_options
        .controls
        .registry
        .current()
        .keys(crate::input_profiles::InputMode::Keyboard, "Dash");
    let dash_held = app
        .keys
        .iter()
        .any(|code| dash_keys.iter().any(|k| crate::input_map::parse_key(k) == Some(*code)))
        || (mouse.left && dash_keys.iter().any(|k| k == "Mouse1"))
        || (mouse.right && dash_keys.iter().any(|k| k == "Mouse2"))
        || (mouse.middle && dash_keys.iter().any(|k| k == "Mouse3"))
        || (mouse.back && dash_keys.iter().any(|k| k == "Mouse4"))
        || (mouse.forward && dash_keys.iter().any(|k| k == "Mouse5"));
    // The dedicated `ArmorSetAbility` trigger (`TriggersSet.cs:259-268`,
    // `:827`: `controlArmorSetAbility = ArmorSetAbility`; `Player.cs:24985`
    // clears it on the map-fullscreen arm and `:25196-25199` takes the
    // `JustBecameTrue` edge into `KeyDoubleTap`): the live input profile's
    // `ArmorSetAbility` keyboard row, same lookup as the `Dash` row above.
    let armor_set_ability_keys = app
        .ingame_options
        .controls
        .registry
        .current()
        .keys(crate::input_profiles::InputMode::Keyboard, "ArmorSetAbility");
    let armor_set_ability = app
        .keys
        .iter()
        .any(|code| armor_set_ability_keys.iter().any(|k| crate::input_map::parse_key(k) == Some(*code)));
    PlayerInput {
        left: any(crate::input_map::Action::Left),
        right: hold_right || any(crate::input_map::Action::Right),
        // `Player.controlJump` off `Main.cJump` (`Main.cs:2169`, default
        // `Space`) — the Up trigger never feeds it (`TriggersSet.cs:786-790`
        // copies `Up` to `controlUp` and `Jump` to `controlJump`; no
        // `controlJump = controlUp` exists in the decompile). F5-2: the old
        // `any(Action::Up)` made the default `W` jump; `W` only pans/climbs.
        jump: hold_jump || any(crate::input_map::Action::Jump),
        down: any(crate::input_map::Action::Down),
        // `Player.controlUp` on `Main.cUp` (`Main.cs:2161`, default `W`).
        up: any(crate::input_map::Action::Up),
        // `Player.controlHook` on `Main.cHook` (`Main.cs:2179`, default `E`).
        // `G` is not a vanilla grapple key (`grep Keys.G` in Player.cs is
        // empty) and could not be rebound away, so the hard-coded extra is gone.
        hook: any(crate::input_map::Action::Hook),
        dash: dash_held,
        armor_set_ability,
        item_in_use,
        held_use_turn,
        water_style: app.water_style() as i32,
    }
}

/// S1-P-i55 / a13-world-04-7 — `Main.LocalGolfState.Update()`
/// (`Main.cs:17494`, `GolfState.cs:111-133`): once per FRAME, after the pause
/// gate and above the world stepper (the C# call precedes
/// `WorldUpdateStepper.ShouldUpdateWorld` and `UpdatePlayers`). The held
/// item's type/shoot gate the settle-wait (`IsAGolfingItem` + the 3611
/// whistle); the live ball is the pool slot the state's stored snapshot
/// names, re-validated by `GetLastHitBall`'s four guards
/// (`GolfState.cs:102-109`). The parts signature keeps the stepper closures'
/// `&mut Player` borrow disjoint.
pub(crate) fn update_golf_state(
    golf_state: &mut tr_core::golf_state::GolfState,
    inventory: &[crate::item::ItemSlot],
    selected: usize,
    cursor_selected: bool,
    mouse_item: crate::item::ItemSlot,
    projectiles: &crate::projectile::ProjectilePool,
    local_id: i32,
) {
    // A05-0157 / `GolfState.cs:125-133`: `Main.LocalPlayer.HeldItem` is
    // `inventory[selectedItem]`, and `Player.ItemCheck` writes
    // `inventory[58] = Main.mouseItem` (`Player.cs:3840`, `:5125`) — the port's
    // `selection.cursor_selected` / `mouse_item` override.
    let slot = if cursor_selected {
        Some(mouse_item)
    } else {
        inventory.get(selected).copied()
    };
    let held = slot
        .filter(|s| s.count > 0)
        .map(|s| s.kind)
        .unwrap_or(0);
    let held_shoot = crate::registry::projectile(held).unwrap_or(0) as i32;
    let live_ball = golf_state.last_hit_golf_ball().and_then(|stored| {
        projectiles.slots().get(stored.who_am_i).map(|q| {
            let (cx, cy) = q.center();
            tr_core::golf_state::GolfBall {
                who_am_i: stored.who_am_i,
                kind: q.kind as i32,
                owner: q.owner as i32,
                active: q.active,
                position: q.pos,
                center: Vec2::new(cx, cy),
                ai1: q.ai[1],
                local_ai1: q.local_ai[1],
            }
        })
    });
    golf_state.update(held as i32, held_shoot, local_id, live_ball.as_ref());
}

/// W4-d80 — `Player.UpdateSunScorchValues`' play/follow half
/// (`Player.cs:28807-28835`): the vampire sizzle loop's ensure + volume +
/// position-follow against the tracked pool. Runs on BOTH the live and
/// dead paths (the counter ticks in `Player::tick_sun_scorch`; the C#
/// calls `UpdateSunScorchValues` from `UpdateSunScorch` `:25815` AND
/// `UpdateDead` `:17180`). The `VampireSizzleTracker` condition
/// (`VampireSizzleTracker.cs:12-19`: `!gameMenu && vampireSeed &&
/// sunScorchCounter > 0`) folds to a shared atomic the sim refreshes per
/// tick (the pool cannot hand a live player reference to a `Send`
/// closure). ZERO gameplay draws — the variation/pitch picks ride the two
/// audio-only statics (the census' RNG contract, research/64 sites 22/23).
fn update_sizzle_audio(app: &mut App) {
    let Some(p) = app.player.as_mut() else {
        return;
    };
    let vampire_seed = app
        .world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM);
    let lerp = p.sun_scorch_lerp();
    let (cx, cy) = p.center();
    // The condition mirror: `!gameMenu && vampireSeed && counter > 0`.
    // The `gameMenu` term folds with the focus/pause gate that freezes
    // the pool (the census fold); the seed + counter terms ride here.
    let condition_live = vampire_seed && p.sun_scorch_counter > 0;
    let handle = p.sizzle_audio_handle;
    let active = app.audio.get_active_sound(handle).is_some();
    if !active && lerp != 0.0 {
        // The ensure-play (`:28821-28829`): the volume override is the
        // lerp; the condition reads the shared atomic.
        if let Some(style) = crate::tracked_sound::TrackedStyle::by_name("VampireSizzle") {
            let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(condition_live));
            p.sizzle_alive = Some(alive.clone());
            let id = app.audio.play_tracked_looped(
                style,
                cx,
                cy,
                Box::new(move || alive.load(std::sync::atomic::Ordering::Relaxed)),
                crate::tracked_sound::SoundPlayOverrides { volume: Some(lerp) },
            );
            p.sizzle_audio_handle = id;
        }
    }
    // The follow (`:28830-28834`): every tick the live handle's volume +
    // position ride the player. The condition mirror refreshes too.
    if let Some(alive) = &p.sizzle_alive {
        alive.store(condition_live, std::sync::atomic::Ordering::Relaxed);
    }
    if let Some(s) = app.audio.get_active_sound_mut(p.sizzle_audio_handle) {
        s.volume = lerp;
        s.position = (cx, cy);
    }
}

/// `Player.Update`'s `Main.myPlayer` tail (`Player.cs:24736-24747`): the
/// Snowball Launcher interaction lock decrement (`:24738-24741`) and
/// `Update_TimerCrit` (`:28524-28565`). On the tick the charge reaches the
/// 1000 cap while the Timer Crit is worn, plays Item28 (`:28548`, pitch
/// -0.9 / volume 0.04) and spawns the five type-228 dusts (`:28549-28563`).
/// Both the dead and the live branches run it (the C# block sits ABOVE the
/// `dead` early return at `:24927-24933`).
fn myplayer_tail(
    audio: &mut crate::audio::Audio,
    rngs: &mut crate::app::NamedRngs,
    dust: &mut tr_core::particles::DustPool,
    world: &tr_core::world::World,
    p: &mut crate::player::Player,
    ctx: &tr_core::particles::SpawnCtx,
    using_or_reusing: bool,
) {
    // `:24738-24741` — the Snowball Launcher's interaction cooldown.
    if p.snow_ball_launcher_interaction_cooldown > 0 {
        p.snow_ball_launcher_interaction_cooldown -= 1;
    }
    // `UsingOrReusingItem` (`Player.cs:4055-4065`): `itemAnimation > 0 ||
    // reuseDelay > 0 || channel || pendingItemReuse` — the caller passes the
    // composite of the App's timers and the player's channel.
    if !p.update_timer_crit(using_or_reusing) {
        return;
    }
    // `:28548` — `SoundEngine.PlaySound(SoundID.Item28, MountedCenter,
    // -0.9f, 0.04f)`: the SoundStyle overload at `MountedCenter`
    // (`Player.cs:3324-3329`), not `Center`; the GetRandomPitch draw is on
    // the audio-only stream, style 2 / index 28.
    let (cx, cy) = p.mounted_center();
    if let Some(idx) = crate::soundid::SOUND_STYLES
        .iter()
        .position(|s| s.sound_id == 2 && s.style == 28)
    {
        audio.play_use_sound_scaled(
            idx as u16,
            cx,
            cy,
            -0.9,
            0.04,
            rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
    }
    // `:28549-28563` — five `Dust.NewDustPerfect(position, 228, null, 255)`
    // bodies. Each consumes the NewDust draws (0×0 box) and then the
    // `NextFloat()` X pick; the position/velocity overrides follow the C#.
    // `:28561` — `dust.customData = this`; the type-228 Player follower
    // (`Dust.cs:908-912`) adds `player.position - player.oldPosition` each
    // dust tick (`Dust::custom_player`, `minecart.rs`).
    let (pw, ph) = (p.width, p.height);
    let pos = glam::Vec2::new(p.x, p.y);
    let charge_frac = p.acc_timer_crit_charge / 1000.0;
    for _ in 0..5 {
        let idx = dust.new_dust(
            rngs.stream(crate::app::RngKey::UpdatePlayers),
            ctx,
            world,
            pos,
            0,
            0,
            228,
            0.0,
            0.0,
            255,
            tr_core::particles::Color::default(),
            1.0,
        );
        let fx = rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_float();
        if idx != tr_core::particles::DUST_SENTINEL {
            let d = dust.slot_mut(idx);
            d.no_light = true;
            d.no_gravity = true;
            d.scale = 0.9;
            d.fade_in = 1.1;
            d.position.y = p.y + ph * (1.0 - charge_frac);
            d.position.x = p.x - pw * 0.3 + 1.6 * fx * pw;
            d.velocity.y = 0.01;
            d.velocity *= 0.5;
            d.velocity.y *= 3.0;
            d.custom_player = true; // `dust.customData = this` (:28561)
            d.no_light_emittance = true;
        }
    }
}

macro_rules! drain_hurt_tail {
    ($app:ident, $p:ident, $spawn_ctx:ident, $npc_buff_drain:ident) => {{
                    // F2-6 / W4-g17 — the dodge visual bursts (`Player.cs:
                    // 38566-38588`, `player_gore_c`): the sash (`kind 5`) and ninja
                    // (`kind 1`) handlers queued the kind + hit-moment state. The
                    // C# emits them at the top of `Hurt` (before the early return
                    // and before every other hurt effect).
                    while let Some((kind, state)) = $p.take_dodge_gores() {
                        match kind {
                            5 => crate::player_gore_c::mystic_sash_dodge_gores(
                                &state,
                                &mut $app.gore,
                                &mut $app.dust,
                                &$spawn_ctx,
                                $app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                                &$app.world,
                            ),
                            1 => crate::player_gore_c::ninja_dodge_gores(
                                &state,
                                &mut $app.gore,
                                &mut $app.dust,
                                &$spawn_ctx,
                                $app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                                &$app.world,
                            ),
                            _ => {}
                        }
                    }
                    // W4-f50 — the football return + golf-club despawn (`Player.cs:
                    // 38607-38632`): the C# runs both at the HEAD of the local Hurt
                    // block, BEFORE the magic cuffs ManaEffect (`:38654`), the Solar
                    // blast (`:38658`), the hurt text (`:38738`) and the retaliate
                    // block (`:38769`). The queued football request carries the
                    // hit-moment center so the drain does not read the post-move
                    // player.
                    crate::hurt_modifiers::drain_football(
                        $p,
                        &mut $app.projectiles,
                        &mut $app.inventory,
                        &mut $app.equip,
                        &mut $app.mouse_item,
                        $app.local_id as u8,
                    );
                    let held = $app.inventory[$app.selected].kind;
                    crate::hurt_modifiers::drain_golf_club_kill(
                        $p,
                        &mut $app.projectiles,
                        held,
                        $app.local_id as u8,
                    );
                    // `Player.ManaEffect` (`Player.cs:4520-4527`): the cuffs' restore
                    // spawns `CombatText.NewText(playerRect, HealMana, amount)` at the
                    // hurt position (`:4522`); the NetMessage 43 send (`:4523-4526`)
                    // is MP-only. Same `UpdatePlayers` stream as the other player-tick
                    // spawns (S1-A-10); the placement draws run inside `spawn`.
                    while let Some(amount) = $p.take_mana_effect() {
                        let text = amount.to_string();
                        let size = match $app.lookups.combat_text_font.as_ref() {
                            Some(f) => crate::ui::text::font_text_size(f, &text),
                            None => [text.chars().count() as f32 * 8.0, 10.0],
                        };
                        // C# `new Rectangle((int)position.X, (int)position.Y,
                        // width, height)` (`Player.cs:4522`) — the origin and
                        // box truncate to int (c26578/c26579).
                        let location = crate::combat_text::Rect {
                            x: ($p.x as i32) as f32,
                            y: ($p.y as i32) as f32,
                            width: ($p.width as i32) as f32,
                            height: ($p.height as i32) as f32,
                        };
                        let rng = $app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                        crate::combat_text::spawn_amount(
                            &mut $app.combat_texts,
                            location,
                            crate::combat_text::HEAL_MANA,
                            amount,
                            false,
                            false,
                            size,
                            1.0,
                            crate::bug_net::role_net_mode(&$app.net),
                            rng,
                        );
                    }
                    // W4-f50 / F025 c2861 — the Solar Flare hurt blast
                    // (`Player.cs:38658-38674`): the accepted hit consumed a
                    // shield charge and queued the 608 blast; the C#
                    // `ConsumeSolarFlare` → `NewProjectile(608)` → `Kill()` (the
                    // projectile's dust draws) runs BEFORE the hurt combat text
                    // (`:38738`) and the retaliate block (`:38769`).
                    while let Some((center, damage)) = $p.take_solar_blast() {
                        let dolls = $p.doll_flags();
                        let luck = $p.luck();
                        $app.projectiles.solar_flare_blast(
                            center,
                            damage,
                            $app.local_id as u8,
                            &mut $app.npcs,
                            dolls,
                            $app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                            luck,
                            &mut $app.dust,
                            &$spawn_ctx,
                            &mut $app.world,
                            &mut $app.gore,
                        );
                    }
                    // W4-f50 — the player hurt combat text (`Player.cs:38737-38738`):
                    // the C# draws it BEFORE the retaliate block (`:38769`), so the
                    // drain spawns it ahead of the retaliate rolls on the
                    // `UpdatePlayers` stream (the mana text above, `:38654`,
                    // already drew first).
                    while let Some((amount, crit)) = $p.take_hurt_text() {
                        let text = amount.to_string();
                        // `FontAssets.CombatText[dramatic ? 1 : 0].MeasureString`
                        // (`CombatText.cs:71-76`): `Player.Hurt` passes `Crit`
                        // as `dramatic`, so a crit hurt text measures with the
                        // crit font (c4977/c4978).
                        let font = if crit {
                            $app.lookups.combat_crit_font.as_ref()
                        } else {
                            $app.lookups.combat_text_font.as_ref()
                        };
                        let size = match font {
                            Some(f) => crate::ui::text::font_text_size(f, &text),
                            None => [text.chars().count() as f32 * 8.0, 10.0],
                        };
                        // C# `new Rectangle((int)position.X, (int)position.Y,
                        // width, height)` (`Player.cs:38738`) — truncate like
                        // the C# (int) casts (c26578/c26579).
                        let location = crate::combat_text::Rect {
                            x: ($p.x as i32) as f32,
                            y: ($p.y as i32) as f32,
                            width: ($p.width as i32) as f32,
                            height: ($p.height as i32) as f32,
                        };
                        let color = crate::combat_text::damage_text_color(crit, true, false);
                        crate::combat_text::spawn_amount(
                            &mut $app.combat_texts,
                            location,
                            color,
                            amount,
                            crit,
                            false,
                            size,
                            1.0,
                            crate::bug_net::role_net_mode(&$app.net),
                            $app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        );
                    }
                    // p00173 c5669/c5670 — freeze the hit-moment NPC centers
                    // on the queued retaliate request (`Player.cs:38783` reads
                    // `Main.npc[n].Center` inline inside `Hurt`; NPCs do not
                    // move during the `UpdatePlayers` pass, so this pass-tail
                    // snapshot equals the hit-moment centers). Only fills a
                    // request without one yet.
                    $p.snapshot_retaliate_npcs(&$app.npcs);
                    while let Some(req) = $p.take_retaliate() {
                        // S1-C-7 wave B — the retaliate block
                        // (`Player.cs:38769-38896`): the fall/petrify lane's hit
                        // runs inside `Player.Update` under the `UpdatePlayers`
                        // swap (`Main.cs:18034`) on the General counter (a
                        // Retaliate member). The lava/tile/bug-net lanes'
                        // counters are not Retaliate members and never queue.
                        let expert = $p.buffs.expert_mode;
                        crate::hurt_modifiers::drain_retaliate(
                            $p,
                            &mut $app.projectiles,
                            &mut $app.npcs,
                            req,
                            $app.local_id as u8,
                            expert,
                            $app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        );
                        // W4-c28: the brain's Confused AddBuff queued its net
                        // intent (`NPC.cs:91190-91198`) — drain here.
                        $npc_buff_drain = true;
                    }
                    // `Player.PlayHurtSound` (`Player.cs:38904`): the hurt cue plays
                    // BEFORE the hit-dust loop (`:38906-38931`) — the C# call order
                    // `PlayHurtSound(); ...; if (statLife > 0) { ... Dust.NewDust ... }`.
                    // The C# plays the local player's hurt sound non-positionally
                    // (`Player.cs:38951-38954`). Every gameplay draw rides the
                    // `UpdatePlayers` stream (`Player.Hurt` runs under the
                    // `Main.cs:18034` swap).
                    while $p.take_hurt_sound().is_some() {
                        let dont_starve = $app
                            .world
                            .seeds
                            .contains(tr_core::seeds::SeedFlags::DONT_STARVE);
                        let remix = $app.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
                        let voice = $p.hurt_voice(dont_starve, remix);
                        let rng = $app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                        match voice {
                            Some(crate::player::HurtVoice::Stoned) => {
                                // `:38957` — `PlaySound(0, vector)`, case 0 Dig.
                                $app.audio.play_no_space_sound(-1.0, -1.0, rng);
                            }
                            Some(crate::player::HurtVoice::Male(pitch)) => {
                                $app.audio.play_hurt_sound(pitch, rng);
                            }
                            Some(crate::player::HurtVoice::Female(pitch)) => {
                                $app.audio.play_female_hurt_sound(pitch, rng);
                            }
                            Some(crate::player::HurtVoice::Style(name, pitch)) => {
                                $app.audio.play_voice_style(name, -1.0, -1.0, pitch, rng);
                            }
                            Some(crate::player::HurtVoice::Chicken) => {
                                // `:38981-38988` — the `Next(5) == 0` rare pick.
                                let name = if rng.next_range(0, 5) == 0 {
                                    "ChickenHurtRare"
                                } else {
                                    "ChickenHurt"
                                };
                                $app.audio.play_voice_style(name, -1.0, -1.0, 0.0, rng);
                            }
                            Some(crate::player::HurtVoice::Npc(id, style)) => {
                                $app.audio.play_hurt_npc_int(id, style, -1.0, -1.0, rng);
                            }
                            None => {}
                        }
                    }
                    crate::hurt_modifiers::drain_hurt_dust(
                        $p,
                        &mut $app.dust,
                        &$spawn_ctx,
                        &$app.world,
                        $app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    if let Some(cue) = $p.take_death_sound() {
                        // W4-e10 — `Player.PlayDeathSound`'s decision tree
                        // (`Player.cs:39094-39126`), resolved at `KillMe`
                        // time (`:39247`) while `voiceOverride` and the world
                        // seed flags were intact; played at `base.position`
                        // (the TOP-LEFT, not the centre). Case 5 draws
                        // nothing; the style arms ride the wave-A façade
                        // (the NextFloat on the audio-only stream).
                        match cue {
                            crate::player::DeathVoice::Killed => {
                                $app.audio.play_death_sound($p.x, $p.y);
                            }
                            crate::player::DeathVoice::Style(name) => {
                                let rng = $app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                                $app.audio.play_voice_style(name, $p.x, $p.y, 0.0, rng);
                            }
                        }
                    }
    }};
}

/// A05-C0606 — the `CommandForbiddenStorm` inputs at the C# input-block
/// slot (`Player.cs:25196-25198` calls `KeyDoubleTap` before
/// `selectedItemState.Update` `:25397`, `ResetEffects` `:25672`,
/// `UpdateEquips` `:25814`, mana regen and movement `:26873`). The port's
/// `update_with_grapple_pooled` body already ran by the time
/// `update_minion_rest_command` queues the request, so the command reads
/// these pre-tick values instead of the post-move center / post-regen mana.
#[derive(Clone, Copy)]
struct ForbiddenStormPre {
    center: Vec2,
    mana: i32,
    mana_cost: f32,
    mana_flower: bool,
    magic_damage: f32,
    minion_damage: f32,
}

fn forbidden_storm_pre(p: &Player) -> ForbiddenStormPre {
    let (cx, cy) = p.center();
    ForbiddenStormPre {
        center: Vec2::new(cx, cy),
        mana: p.mana,
        mana_cost: p.mana_cost,
        mana_flower: p.mana_flower,
        magic_damage: p.magic_damage,
        minion_damage: p.minion_damage,
    }
}

/// `Player.CommandForbiddenStorm` (`Player.cs:57554-57646`): the Forbidden
/// armor set's double-tap storm command, queued by `key_double_tap_down`
/// (`:57533-57536`, gated on `!setForbiddenCooldownLocked`). Runs on the same
/// tick right after `update_minion_rest_command` (the input-block replay
/// slot) with the pre-tick snapshot; the tail wrapper passes the live state.
fn run_forbidden_storm(app: &mut App, p: &mut Player, pre: &ForbiddenStormPre) {
    let rest = p.minion_rest_target_point;
    let center = pre.center;
    let magic_damage = pre.magic_damage;
    let minion_damage = pre.minion_damage;
    // A05-0076 / `Player.cs:57560` + `:57645`: C# uses `whoAmI` for the scan
    // and `Main.myPlayer` as the spawn owner — the local net slot, not 0.
    let owner = app.local_id as u8;
    // `:57556-57564` — every active 656 Sandnado owned by the local player.
    let list: Vec<usize> = app
        .projectiles
        .slots()
        .iter()
        .enumerate()
        .filter(|(_, q)| q.active && q.kind == 656 && q.owner == owner)
        .map(|(i, _)| i)
        .collect();
    // `:57565-57566` — the friendly sandstorm gate + the zero-rest fallback.
    let mut flag =
        tr_core::stray::can_spawn_sandstorm_friendly(&app.world, (rest.x, rest.y), 30, 30);
    let end_point = if rest == Vec2::ZERO { center } else { rest };
    // `:57567-57593` — `Collision.AimingLaserScan(center, endPoint, 60f, 10)`:
    // ten parallel `Collision.HitLine` probes across the 60-px width.
    let vector_towards_target = end_point - center;
    let dir = crate::bow_launch::safe_normalize(vector_towards_target, Vec2::ZERO);
    let target_len = vector_towards_target.length();
    let max_distance = target_len;
    let mut samples = [0.0f32; 10];
    let half_pi = 1.5707963705062866f64;
    for (i, sample) in samples.iter_mut().enumerate() {
        let num = i as f32 / 9.0;
        let point =
            center + crate::bow_launch::rotated_by(dir, half_pi) * (num - 0.5) * 60.0;
        let sx = (point.x as i32) / 16;
        let sy = (point.y as i32) / 16;
        let end = point + dir * max_distance;
        let ex = (end.x as i32) / 16;
        let ey = (end.y as i32) / 16;
        let (hit, col_x, col_y) = crate::projectile::hit_line(&app.world, sx, sy, ex, ey);
        let dist = ((sx - col_x).abs() as f32).hypot((sy - col_y).abs() as f32) * 16.0;
        *sample = if hit {
            if col_x != ex || col_y != ey {
                dist
            } else {
                max_distance
            }
        } else {
            dist
        };
    }
    let mut flag3 = false;
    for &s in &samples {
        if (s - target_len).abs() < 10.0 {
            flag3 = true;
            break;
        }
    }
    let mut num = 0.0f32;
    for &s in &samples {
        if s > num {
            num = s;
        }
    }
    // `:57594-57619` — the line dust (every 15 px) + the 30-dust ring, only
    // while at most one Sandnado is alive. Each type-269 `NewDust` rolls the
    // six default draws plus its `Next(-10, 6)` extra (`Dust.cs:221-224`).
    if list.len() <= 1 {
        let vector = center + dir * num;
        let vector2 = vector - center;
        if vector2.length() > 0.0 {
            let mut d = 0.0f32;
            while d < vector2.length() {
                let vector3 = center + vector2 * (d / vector2.length());
                let idx = crate::player_dust::nd(
                    app,
                    vector3,
                    0,
                    0,
                    269,
                    0.0,
                    0.0,
                    0,
                    tr_core::particles::Color::default(),
                    1.0,
                );
                let slot = app.dust.slot_mut(idx);
                slot.position = vector3;
                slot.fade_in = 0.5;
                slot.scale = 0.7;
                slot.velocity *= 0.4;
                slot.no_light = true;
                d += 15.0;
            }
        }
        let tau = std::f32::consts::PI * 2.0;
        let step = std::f32::consts::PI / 15.0;
        let mut angle = 0.0f32;
        while angle < tau {
            let idx = crate::player_dust::nd(
                app,
                vector,
                0,
                0,
                269,
                0.0,
                0.0,
                0,
                tr_core::particles::Color::default(),
                1.0,
            );
            let slot = app.dust.slot_mut(idx);
            slot.position = vector;
            slot.fade_in = 1.0;
            slot.scale = 0.3;
            slot.no_light = true;
            angle += step;
        }
    }
    // `:57620-57633` — the gate: one-or-fewer Sandnado AND a clear line, then
    // `CheckMana(20, pay: true)` and the `ApplyManaRegenerationDelay` follow-up.
    flag &= list.len() <= 1;
    flag &= flag3;
    if flag {
        flag = forbidden_storm_check_mana(app, p, pre);
        if flag {
            let max_mana = p.mana_max;
            let mana = p.mana;
            let buff = p.mana_regen_buff;
            crate::regen::apply_mana_regen_delay(&mut p.regen, max_mana, mana, buff);
        }
    }
    if !flag {
        return;
    }
    // `:57634-57642` — reload the existing Sandnado(s).
    for &i in &list {
        if let Some(q) = app.projectiles.slots_mut().get_mut(i) {
            if q.active && q.kind == 656 && q.owner == owner && !(q.ai[0] >= 780.0) {
                q.ai[0] = 780.0 + q.ai[0] % 60.0;
                q.net_update = true;
            }
        }
    }
    // `:57643-57645` — damage `(int)(20f * (1f + magicDamage + minionDamage -
    // 2f))`; `NewProjectile(656)` at `MinionRestTargetPoint` (zero velocity).
    // The pool spawn takes the top-left, so subtract the 10×10 half box
    // (`Projectile.cs:10943-10944`).
    let damage = (20.0f32 * (1.0 + magic_damage + minion_damage - 2.0)) as i32;
    let (hw, hh) = crate::projectile::proj_data(656)
        .map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
    app.projectiles.spawn_with_data_ai_owned(
        656,
        owner,
        rest.x - hw,
        rest.y - hh,
        0.0,
        0.0,
        damage,
        0.0,
        0.0,
        0.0,
    );
}

/// A05-C0606 — `CheckMana(20, pay: true)` (`Player.cs:53237-53278`) for the
/// storm command. With a pre-tick snapshot, the check sees the pre-
/// `UpdateEquips`/pre-regen mana, manaCost and manaFlower and carries the
/// tick body's net mana delta; `check_mana_with_flower_on` reads
/// `app.player` (which is `None` while the tick closure owns `player_owned`),
/// so the real player is parked in `app` for the call and taken back.
fn forbidden_storm_check_mana(app: &mut App, p: &mut Player, pre: &ForbiddenStormPre) -> bool {
    let post_mana = p.mana;
    let post_mana_cost = p.mana_cost;
    let post_mana_flower = p.mana_flower;
    let post_slow = p.slow_magic_use;
    p.mana = pre.mana;
    p.mana_cost = pre.mana_cost;
    p.mana_flower = pre.mana_flower;
    let dummy = Player::spawn(&app.world);
    app.player = Some(std::mem::replace(p, dummy));
    let ok = crate::potions::check_mana_with_flower_on(
        app,
        crate::potions::FORBIDDEN_STORM_MANA,
        true,
        crate::app::RngKey::UpdatePlayers,
    );
    *p = app.player.take().expect("the storm player is restored");
    let checked_mana = p.mana;
    let check_slow = p.slow_magic_use;
    p.mana = (checked_mana + (post_mana - pre.mana)).max(0);
    p.mana_cost = post_mana_cost;
    p.mana_flower = post_mana_flower;
    p.slow_magic_use = post_slow || check_slow;
    ok
}

/// A05-C0606 — the released-App wrapper over [`run_forbidden_storm`]: runs
/// any queued `forbidden_storm_request` with live player state (direct
/// tests). The live tick calls `run_forbidden_storm` right after
/// `update_minion_rest_command` with the pre-tick snapshot instead.
#[allow(dead_code)] // test/direct-call wrapper; the live tick uses run_forbidden_storm
fn drain_forbidden_storm(app: &mut App) {
    let request = app
        .player
        .as_mut()
        .is_some_and(|p| std::mem::take(&mut p.forbidden_storm_request));
    if !request {
        return;
    }
    let Some(mut player) = app.player.take() else {
        return;
    };
    let pre = forbidden_storm_pre(&player);
    run_forbidden_storm(app, &mut player, &pre);
    app.player = Some(player);
}

/// `PlayerFrame`'s walking-effect rolls (`Player.cs:36351-36475`) and the
/// Rudolph flight trail (`:36486-36556`): in C# these run inside `PlayerFrame`
/// (`:28499`), i.e. AFTER the whole `ItemCheckWrapped` (`:28498`). The tick
/// closure queues the snapshots; the drains therefore sit in the players phase
/// AFTER `update_editing` (the ItemCheck port) — `frame/world.rs::players_phase`.
pub(crate) fn drain_player_frame_dust(app: &mut App) {
    let (walk, rudolph, rabbit_tick, rabbit_reset) = match app.player.as_mut() {
        Some(p) => (
            p.take_walk_effect_dust(),
            p.take_rudolph_trail(),
            p.take_rabbit_order_tick(),
            p.take_rabbit_order_reset(),
        ),
        None => return,
    };
    if let Some(burst) = walk {
        crate::player_boot_dust::drain_walk_effects(app, burst);
    }
    if let Some(burst) = rudolph {
        crate::player_wing_dust::drain_rudolph_trail(app, burst);
    }
    // c13291 — `Player.cs:37936` (`rabbitOrderFrame.Reset()` in `Player.Spawn`)
    // then `:36982-36985` (`rabbitOrderFrame.Update()` at the end of
    // `PlayerFrame`): the two idle-state `Main.rand` rolls per tick ride the
    // `UpdatePlayers` stream here, after the walking/Rudolph draws.
    if rabbit_reset || rabbit_tick {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        if let Some(p) = app.player.as_mut() {
            if rabbit_reset {
                p.rabbit_order_reset(rng);
            }
            if rabbit_tick {
                p.rabbit_order_update(rng);
            }
        }
    }
}

/// `PlayerFrame` (`Player.cs:28499`): runs from `players_phase` AFTER the
/// ItemCheck port (`update_editing`), matching C# `ItemCheckWrapped` (`:28498`)
/// -> `PlayerFrame` (`:28499`). The walk-dust / Rudolph / rabbit-order
/// snapshots it queues drain in [`drain_player_frame_dust`] right after.
pub(crate) fn update_player_frames(app: &mut App) {
    // c26626 — `Player.cs:36833-36844`: `PlayerFrame` derives the grapple pose
    // from the hooks' centroid relative to the LIVE post-movement center. The
    // tick-head snapshot (`update_player_body`) is pre-movement; refresh it
    // here, against the moved player, before `update_frames`.
    if let Some(p) = app.player.as_mut() {
        if p.grappling_active {
            let (reg, count) = app.projectiles.hook_reg(app.local_id as u8);
            if count > 0 {
                let mut dx = 0.0f32;
                let mut dy = 0.0f32;
                for &idx in reg[..count].iter() {
                    let pr = &app.projectiles.slots()[idx as usize];
                    dx += pr.pos.x + pr.w * 0.5;
                    dy += pr.pos.y + pr.h * 0.5;
                }
                p.frame_inputs.grapple_dx = dx / count as f32 - (p.x + p.width * 0.5);
                p.frame_inputs.grapple_dy = dy / count as f32 - (p.y + p.height * 0.5);
            }
        }
    }
    if let (Some(p), world) = (app.player.as_mut(), &app.world) {
        p.update_frames(world);
        // A05-0159 / `Player.cs:28516`: `UpdateAdvancedShadows` runs at the
        // Player.Update tail AFTER `ItemCheckWrapped` (`:28498`) and
        // `PlayerFrame` (`:28499`) — the live path reaches here after the
        // ItemCheck port (`update_editing`). Dead players run `UpdateDead`
        // instead of the `Player.Update` tail.
        if !p.dead {
            p.update_advanced_shadows();
        }
    }
}

/// c14012 — re-snap the `frame_inputs` swing fields from the post-`ItemCheck`
/// `app.swing`/`app.swing_max`. [`update_player_body`] snapshots them at the
/// tick head, BEFORE `update_editing` (the ItemCheck port) runs the C#'s
/// `itemAnimation--` (`Player.cs:43218-43224`); `ItemCheck_ApplyUseStyle` /
/// `ItemCheck_EmitUseVisuals` (`:43256`/`:44063`, lights `:45385`/`:45504`)
/// and `PlayerFrame` read the decremented integer in the same tick. Called
/// from `frame/world.rs::players_phase` right after `update_editing`.
pub(crate) fn resync_frame_inputs_swing(app: &mut App) {
    let swing = app.swing;
    let swing_max = app.swing_max;
    let swinging = super::editing::ticks_of(swing) > 0;
    if let Some(p) = app.player.as_mut() {
        p.frame_inputs.swing_active = swinging;
        p.frame_inputs.swing_anim = swing;
        p.frame_inputs.swing_anim_max = swing_max;
        p.frame_inputs.swing_remaining = if swinging {
            swing / swing_max.max(f32::EPSILON)
        } else {
            0.0
        };
    }
}

/// A02-0020 — `Player.ApplyDamageToNPC` (`Player.cs:20584-20592`) after the
/// banner fold: `damage += npc.checkArmorPenetration(GetArmorPenetration(false),
/// 0f)` (`NPC.cs:82127-82151`), then the `StrikeNPC_Inner` damage line
/// `(int)Math.Max(1.0, CalculateDamageNPCsTake(Damage, defense) * (crit ? 2 : 1))`
/// (`NPC.cs:82222`). `strike_pooled` itself only applies the Red Hat /
/// `takenDamageMultiplier` folds, so every `ApplyDamageToNPC` lane folds
/// through here before the strike.
fn apply_damage_to_npc_fold(
    p: &Player,
    npc: &crate::npc::Npc,
    damage: i32,
    crit: bool,
) -> i32 {
    let n_def = npc.defense();
    let pen = tr_core::damage::check_armor_penetration(
        p.get_armor_penetration(false),
        0.0,
        n_def,
        npc.last_buff_flags.ichor,
        npc.last_buff_flags.broken_armor,
        npc.last_buff_flags.betsys_curse,
    );
    tr_core::damage::strike_npc_damage(damage + pen, n_def, crit)
}

/// `CanNPCBeHitByPlayerOrPlayerProjectile(nPC)`'s critter shield
/// (`Player.cs:20658-20674`): `dontHurtCritters` skips a `CountsAsCritter` NPC
/// except one that has turned hostile — `IsCritterThatIsHostileToPlayers`
/// (`NPC.cs:19861-19869`: `CritterThatCanTurnOnPlayers[type]` && `aiStyle == 3`).
/// A05-0080: the Dead Cells ground-pound lane shares this with the sibling
/// collision lanes.
fn critter_shield_blocks(n: &crate::npc::Npc, critter_shield: bool) -> bool {
    if !critter_shield {
        return false;
    }
    let hostile_critter = n.ai_style_override.unwrap_or_else(|| n.kind.ai_style()) == 3
        && crate::npc_ai3_speeds::TURN_CRITTERS.contains(&n.kind.cs_id());
    crate::projectile::COUNTS_AS_CRITTER.contains(&n.kind.cs_id()) && !hostile_critter
}

/// A05-0077 — `Player.OnHit` (`Player.cs:6909-7016`) for a victim NPC: the
/// first half of `Player.ApplyDamageToNPC` (`:20588`) before the armour-pen
/// add. Ported families in C# order: TryTracking, Titanium Storm 908,
/// Hallowed dodge 59 + Palladium regen 58, Stardust Cell 613→614, the
/// Orichalcum petal 221 and the Crystal Leaf 227 (the same set the Inferno
/// aura and melee lanes run). All RNG draws ride `UpdatePlayers`.
fn on_hit_npc(app: &mut App, p: &mut Player, idx: usize) {
    let me = app.local_id as u8;
    crate::ui::bars::request_tracking(app.npcs[idx].uid);
    let (ncx, ncy) = app.npcs[idx].center();
    let victim_chaseable = crate::projectile::chaseable(&app.npcs[idx]);
    let victim_vel = Vec2::new(app.npcs[idx].vx, app.npcs[idx].vy);
    let victim_blocked =
        app.npcs[idx].spawned_from_statue || app.npcs[idx].kind.net_id() == 488;
    let cooldown_blocked = p.titanium_storm_cooldown > 0;
    if p.titanium_storm_on_hit(victim_blocked || cooldown_blocked) {
        let (cx, cy) = p.center();
        let (hw, hh) =
            crate::projectile::proj_data(crate::projectile::TITANIUM_STORM_SHARD)
                .map_or((7.0, 7.0), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            908,
            me,
            cx - hw,
            cy - hh,
            0.0,
            0.0,
            50,
            15.0,
            0.0,
            0.0,
        );
    }
    p.on_hit_dodge_grant();
    if p.stardust_minion {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        for i in 0..app.projectiles.slots().len() {
            let fire = {
                let pr = &app.projectiles.slots()[i];
                pr.active
                    && pr.owner == me
                    && pr.kind == crate::projectile::STARDUST_CELL
                    && !(pr.local_ai[1] > 0.0)
                    && rng.next_range(0, 2) == 0
            };
            if !fire {
                continue;
            }
            let (px, py, owner, shot_damage) = {
                let pr = &app.projectiles.slots()[i];
                (
                    pr.pos.x + pr.w * 0.5,
                    pr.pos.y + pr.h * 0.5,
                    pr.owner,
                    pr.damage / 3,
                )
            };
            let mut vector = Vec2::new(ncx - px, ncy - py);
            if vector.length() > 0.0 {
                vector = vector.normalize();
            }
            vector *= 20.0;
            let (hw, hh) = crate::projectile::proj_data(
                crate::projectile::STARDUST_CELL_MINION_SHOT,
            )
            .map_or((8.0, 8.0), |d| (d.w * 0.5, d.h * 0.5));
            app.projectiles.spawn_with_data_ai_owned(
                crate::projectile::STARDUST_CELL_MINION_SHOT,
                owner,
                px - hw,
                py - hh,
                vector.x,
                vector.y,
                shot_damage,
                0.0,
                0.0,
                idx as f32,
            );
            app.projectiles
                .set_local_ai1(i, 30.0 + rng.next_range(0, 4) as f32 * 10.0);
        }
    }
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    app.projectiles.petal_on_hit(p, ncx, ncy, rng);
    app.projectiles
        .crystal_leaf_on_hit(p, ncx, ncy, victim_chaseable, victim_vel);
}

/// c13409 — `Player.CollideWithNPCs` (`Player.cs:20521-20554`): the FIRST
/// eligible NPC in `app.npcs` struck by the box `(rx, ry, rw, rh)` takes
/// `ApplyDamageToNPC(nPC, damage, knockback, num2, crit: false, null,
/// sourceItemId)` (`:20545`: banner DamageDealt fold + the strike core, no
/// melee `hurt_cd` gate), `nPC.immune[whoAmI] = npc_immune` and
/// `GiveImmuneTimeForCollisionAttack(player_immune)`. `whoAmI == Main.myPlayer`
/// folds to the local player (the port runs one).
fn collide_with_npcs(
    app: &mut App,
    p: &mut Player,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    damage: i32,
    knockback: f32,
    npc_immune: i32,
    player_immune: i32,
) {
    let owner = app.local_id as u8;
    let owner_idx = (app.local_id as usize).min(255);
    let expert = p.buffs.expert_mode;
    let critter_shield = p.dont_hurt_critters;
    let mut dir = p.facing;
    if p.vx < 0.0 {
        dir = -1;
    }
    if p.vx > 0.0 {
        dir = 1;
    }
    let mut hit_idx: Option<usize> = None;
    for idx in 0..app.npcs.len() {
        let ok = {
            let n = &app.npcs[idx];
            if n.hp <= 0 || n.dont_take_damage || n.friendly || n.immune[owner_idx] != 0 {
                false
            } else {
                // `CanNPCBeHitByPlayerOrPlayerProjectile(nPC)` (no projectile):
                // the dontHurtCritters shield (A05-0080 shared helper).
                if critter_shield_blocks(n, critter_shield) {
                    false
                } else {
                    let (nw, nh) = n.size();
                    let (nx, ny) = (n.x as i32, n.y as i32);
                    rx < nx + nw as i32
                        && rx + rw > nx
                        && ry < ny + nh as i32
                        && ry + rh > ny
                        && (n.live_no_tile_collide
                            || crate::world_sim::editing::player_can_hit(
                                &app.world,
                                p.x,
                                p.y,
                                p.width,
                                p.height,
                                p.facing,
                                n,
                            ))
                }
            }
        };
        if ok {
            hit_idx = Some(idx);
            break;
        }
    }
    if let Some(idx) = hit_idx {
        let mut amount = damage;
        let net_id = crate::banners::npc_banner_net_id(&app.npcs[idx]);
        let banner = tr_core::bestiary::npc_to_banner(net_id);
        if banner > 0
            && p.npc_banner_buff
                .get(banner as usize)
                .copied()
                .unwrap_or(false)
        {
            let (dealt, _) = tr_core::bestiary::banner_effect(banner, expert);
            amount = (amount as f32 * dealt) as i32;
        }
        // A05-0077 / `Player.cs:20588`: `OnHit(npc.Center.X, npc.Center.Y,
        // npc)` between the banner scale and the armour-pen add (Titanium
        // Storm, dodge/regen, Stardust Cell, petal, Crystal Leaf).
        on_hit_npc(app, p, idx);
        // A02-0020 / `Player.cs:20588-20592` + `NPC.cs:82222`: armor
        // penetration then the defence fold (`crit: false` from
        // `CollideWithNPCs`, `Player.cs:20545`).
        let amount = apply_damage_to_npc_fold(p, &app.npcs[idx], amount, false);
        let prev_hurt_cd = app.npcs[idx].hurt_cd;
        let landed = crate::npc::Npc::strike_projectile_with_hit_direction(
            &mut app.npcs,
            idx,
            amount,
            knockback,
            false,
            Some(owner),
            expert,
            dir,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
        if landed {
            app.npcs[idx].hurt_cd = prev_hurt_cd;
        }
        // A05-0077 / `Player.cs:20597-20605`: `lastCreatureHit` =
        // `BannerSystem.NPCtoBanner(npc.BannerID())` when `>= 0`.
        // `accDreamCatcher`'s `addDPS(dmg)` has no DPS-meter state in the
        // port, and `OnKillNPC(ref attempt, null)` is a no-op for a null
        // external source (`:20608-20621` acts only on item 5096 / gravestone
        // projectiles).
        if banner >= 0 {
            p.last_creature_hit = banner;
        }
        app.npcs[idx].immune[owner_idx] = npc_immune;
        p.give_immune_time_for_collision_attack(player_immune);
    }
}

// ---- A01-0022: `MinecartDiggerHelper.TryDigging` (`MinecartDiggerHelper.cs:10-56`) ----

/// `MinecartDiggerHelper.GetExpectedDirections` (`MinecartDiggerHelper.cs:123-141`):
/// `(expectedStartLeft, expectedStartRight, expectedEndLeft, expectedEndRight)`
/// from the X delta (−1 / +1) and the Y delta (`num`). A zero X delta leaves
/// every expectation unconstrained.
fn digger_expected_directions(
    start: (i32, i32),
    end: (i32, i32),
) -> (Option<i32>, Option<i32>, Option<i32>, Option<i32>) {
    let num = end.1 - start.1;
    let num2 = end.0 - start.0;
    let (mut start_left, mut start_right, mut end_left, mut end_right) = (None, None, None, None);
    if num2 == -1 {
        start_left = Some(num);
        end_right = Some(-num);
    }
    if num2 == 1 {
        start_right = Some(num);
        end_left = Some(-num);
    }
    (start_left, start_right, end_left, end_right)
}

/// `MinecartDiggerHelper.AlreadyLeadsIntoWantedTrack`
/// (`MinecartDiggerHelper.cs:99-121`) + `DoTheTracksConnectProperly` (`:143-146`):
/// both cells are active tracks (314) and each meets the expected side
/// offsets derived from the pair.
fn digger_already_leads_into_wanted_track(
    world: &tr_core::World,
    from: (i32, i32),
    to: (i32, i32),
) -> bool {
    let is_active_track = |p: (i32, i32)| {
        world
            .tile(p.0, p.1)
            .is_some_and(|t| t.active() && t.kind == 314)
    };
    if !is_active_track(from) || !is_active_track(to) {
        return false;
    }
    let (start_left, start_right, end_left, end_right) = digger_expected_directions(from, to);
    crate::minecart::get_are_expectations_for_sides_met(world, from, start_left, start_right)
        && crate::minecart::get_are_expectations_for_sides_met(world, to, end_left, end_right)
}

/// `MinecartDiggerHelper.CorrectTrackConnections` (`MinecartDiggerHelper.cs:148-161`):
/// re-fit both endpoint tracks (when still active tracks) through
/// `Minecart.TryFittingTileOrientation`.
fn digger_correct_track_connections(
    world: &mut tr_core::World,
    start: (i32, i32),
    end: (i32, i32),
) {
    let (start_left, start_right, end_left, end_right) = digger_expected_directions(start, end);
    let is_active_track = |w: &tr_core::World, p: (i32, i32)| {
        w.tile(p.0, p.1)
            .is_some_and(|t| t.active() && t.kind == 314)
    };
    if is_active_track(world, start) {
        crate::minecart::try_fitting_tile_orientation(world, start, start_left, start_right);
    }
    if is_active_track(world, end) {
        crate::minecart::try_fitting_tile_orientation(world, end, end_left, end_right);
    }
}

/// `MinecartDiggerHelper.CanGetPastTile` (`MinecartDiggerHelper.cs:172-188`):
/// `CheckTileBreakability == 0`, not a surviving 470/475 (and not a stocked
/// chest/dresser through `can_kill_tile`), and for an active cell not a
/// pre-hardmode altar (26) nor a `CanKillTile` refusal.
fn digger_can_get_past_tile(world: &tr_core::World, x: i32, y: i32) -> bool {
    if tr_core::edit::check_tile_breakability(world, x, y) != 0 {
        return false;
    }
    if tr_core::edit::tile_470_475_survives(world, x, y) {
        return false;
    }
    let Some(tile) = world.tile(x, y) else {
        return false;
    };
    if tile.active()
        && ((tile.kind == 26 && !world.hard_mode)
            || !tr_core::edit::can_kill_tile(world, x, y, |_, _| false))
    {
        return false;
    }
    true
}

/// `Player.HasEnoughPickPowerToHurtTile` (`Player.cs:54554-54569`):
/// `GetBestPickaxe` (`:40492-40503`, inventory 0..50, `stack > 0`, `pick > 0`,
/// first wins ties) then `GetPickaxeDamage(...) != 0`.
fn digger_has_pick_power(app: &App, x: i32, y: i32) -> bool {
    let mut best: Option<i32> = None;
    for slot in app.inventory.iter().take(50) {
        if slot.count == 0 {
            continue;
        }
        let Some(def) = crate::registry::get(slot.kind) else {
            continue;
        };
        let pick = i32::from(def.pick);
        if pick > 0 && best.is_none_or(|b| pick > b) {
            best = Some(pick);
        }
    }
    let Some(pick_power) = best else {
        return false;
    };
    let Some(tile) = app.world.tile(x, y) else {
        return false;
    };
    let w = super::editing::pick_world(app);
    tr_core::tool::pickaxe_damage(
        x,
        y,
        pick_power,
        tile.kind,
        i32::from(tile.frame_x),
        i32::from(tile.frame_y),
        &w,
        |tx, ty| app.world.tile(tx, ty).copied(),
    ) != 0
}

/// `MinecartDiggerHelper.FindMinecartTrackItem` (`MinecartDiggerHelper.cs:73-89`):
/// the first slot in 0..58 holding item 2340 with `stack > 0`, skipping the
/// selected slot while the use timers are live (`itemAnimation > 0 ||
/// reuseDelay > 0 || itemTime > 0`).
fn digger_find_track_slot(app: &App, p: &Player) -> Option<usize> {
    let busy = p.item_animation_active || app.reuse_delay > 0.0 || app.item_time > 0.0;
    for (i, slot) in app.inventory.iter().enumerate().take(58) {
        if app.selected == i && busy {
            continue;
        }
        if slot.kind == 2340 && slot.count > 0 {
            return Some(i);
        }
    }
    None
}

/// `MinecartDiggerHelper.TryDigging` (`GameContent/MinecartDiggerHelper.cs:10-56`),
/// drained from `TryUsingDiggerCart` (`Player.cs:20306`, `:20313-20334`).
/// `(point_x, point_y)` is `trackWorldPosition.ToTileCoordinates()`;
/// `digDirectionY` is zeroed unconditionally (`:12`), so the search column is
/// `point2.Y - 4 ..= point2.Y` one tile ahead in `dig_direction_x`. The tick
/// only passes `&World`, so the world/inventory writes run here on the
/// `UpdatePlayers` stream (the port's drain seam).
fn digger_cart_try_digging(
    app: &mut App,
    p: &mut Player,
    point_x: i32,
    point_y: i32,
    dig_direction_x: i32,
) {
    // `:14` — `Framing.GetTileSafely(point).type != 314 || (double)point.Y < Main.worldSurface`.
    if !app
        .world
        .tile(point_x, point_y)
        .is_some_and(|t| t.kind == 314)
        || (point_y as f64) < app.world.world_surface
    {
        return;
    }
    let point2 = (point_x + dig_direction_x, point_y);
    // `:21` — the straight target and (digDirectionY == 0) the ±1 Y probes.
    if digger_already_leads_into_wanted_track(&app.world, (point_x, point_y), point2)
        || digger_already_leads_into_wanted_track(&app.world, (point_x, point_y), (point2.0, point2.1 - 1))
        || digger_already_leads_into_wanted_track(&app.world, (point_x, point_y), (point2.0, point2.1 + 1))
    {
        return;
    }
    // `:25-40` — `num = 5`; `point4.Y = point3.Y - 4`; every row must be
    // passable and within the best pickaxe's power.
    let top_y = point2.1 - 4;
    for y in top_y..=point2.1 {
        if !digger_can_get_past_tile(&app.world, point2.0, y)
            || !digger_has_pick_power(app, point2.0, y)
        {
            return;
        }
    }
    // `:41` — `if (CanConsumeATrackItem(player))`.
    let Some(slot) = digger_find_track_slot(app, p) else {
        return;
    };
    // `:44-47` — `MineTheTileIfNecessary` on each row: an active cell is
    // `WorldGen.KillTile`d (+ the SP-discarded 17 send).
    for y in top_y..=point2.1 {
        if app.world.tile(point2.0, y).is_some_and(|t| t.active()) {
            let _ = tr_core::edit::kill_tile(
                &mut app.world,
                point2.0,
                y,
                false,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
        }
    }
    // `:48` — `ConsumeATrackItem`: `stack--`; zero → `TurnToAir`.
    {
        let item = &mut app.inventory[slot];
        item.count = item.count.saturating_sub(1);
        if item.count == 0 {
            *item = crate::item::EMPTY_SLOT;
        }
    }
    // `:49` — `PlaceATrack`: `WorldGen.PlaceTile(x, y, 314, mute: false,
    // forced: false, Main.myPlayer, 0)` (+ the SP-discarded 17 send). The
    // placed front −1 takes its neighbourhood frame through the
    // `SquareTileFrame` 314 wake (`refit_tracks_around`).
    if tr_core::edit::place_tile(&mut app.world, point2.0, point2.1, 314) {
        crate::minecart::refit_tracks_around(
            &mut app.world,
            point2.0,
            point2.1,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
    }
    // `:50` — `player.velocity.X = MathHelper.Clamp(player.velocity.X, -1f, 1f);`.
    p.vx = p.vx.clamp(-1.0, 1.0);
    // `:51-54` — `if (!DoTheTracksConnectProperly(point, point2)) CorrectTrackConnections(point, point2);`.
    if !digger_already_leads_into_wanted_track(&app.world, (point_x, point_y), point2) {
        digger_correct_track_connections(&mut app.world, (point_x, point_y), point2);
    }
}

/// A05-C0142 — the frame-head snapshots of the live player's early visual
/// emitters: `UpdateHairDyeDust` (`Player.cs:24771`), the manaHeat ambient
/// (`:24808-24840`) and `UpdateTeleportVisuals` (`:24870`). They are read
/// BEFORE the port's pre-tick QuickMount/Shellphone seam (`:25068`) can move
/// the player or arm a teleport; the RNG draws run inside the live tick
/// closure at their C# slots, ahead of `update_with_grapple_pooled`'s
/// `UpdateBuffs`/`UpdateEquips`/movement draws.
fn capture_early_visual_snapshots(
    p: &mut Player,
) -> (
    Option<crate::player_dust2::HairDyeDust>,
    Option<crate::player_dust2::ManaHeatDust>,
    Option<crate::player_dust2::TeleportVisualsDust>,
) {
    // `Player.cs:24447` — `!dead && !ghost && !stoned && !frozen &&
    // hairDye == TeamDyeShaderIndex`: these are the frame-head previous-tick
    // values the C# gate reads at `:24771` (ResetEffects/UpdateBuffs of this
    // tick run later, at `:25672`/`:25747`).
    let hair_dye = if !p.dead
        && !p.ghost
        && !p.stoned
        && !p.frozen
        && p.hair_dye == crate::player::TEAM_DYE_SHADER_INDEX
    {
        Some(crate::player_dust2::HairDyeDust {
            x: p.x,
            y: p.y,
            width: p.width,
            vx: p.vx,
            vy: p.vy,
        })
    } else {
        None
    };
    // `:24808` — the same `manaHeat != 1` gate + Remap snapshot the in-tick
    // `Player::mana_heat_ambient` builds (`player.rs`); drop any stale pending
    // snapshot first, then read-then-take so the field never carries over.
    let _ = p.take_mana_heat_dust();
    p.mana_heat_ambient();
    let mana_heat = p.take_mana_heat_dust();
    // `:16715-16772` (`:24870`) — `teleportTime > 0` entry gate, the style-4
    // pre-decrement (`teleportTime -= 0.02f`) and the 0/1/4/9 snapshot set.
    // The live-field countdown (`-0.005` / style 2/3 pin) stays in-tick.
    let teleport = if p.teleport_time > 0.0 && matches!(p.teleport_style_id, 0 | 1 | 4 | 9) {
        let time = if p.teleport_style_id == 4 {
            p.teleport_time - 0.02
        } else {
            p.teleport_time
        };
        Some(crate::player_dust2::TeleportVisualsDust {
            style: p.teleport_style_id,
            time,
            x: p.x,
            y: p.y,
            width: p.width,
            height: p.height,
            portal_color_index: p.last_portal_color_index,
            pylon_style: p.last_teleport_pylon_style_used,
        })
    } else {
        None
    };
    (hair_dye, mana_heat, teleport)
}

/// A05-C0142 — replay the early live-path visual emitters at their C# slots:
/// `UpdateHairDyeDust` (`Player.cs:24771`, dust `:24449-24460` then gore
/// `:24461-24472`), the manaHeat ambient (`:24808-24840`) and
/// `UpdateTeleportVisuals` (`:24870`), ALL ahead of `ResetEffects` (`:25672`),
/// `UpdateBuffs` (`:25747`), `UpdateEquips` (`:25814`, whose Spore Sac
/// `:14871` already draws `Main.rand.Next(15)` at `:42822`) and movement
/// (`:26873`). The caller invokes this before `update_with_grapple_pooled`;
/// the duplicate snapshots that tick queues are dropped without drawing.
fn drain_early_visual_dusts(
    app: &mut App,
    spawn_ctx: &tr_core::particles::SpawnCtx,
    hair_dye: Option<crate::player_dust2::HairDyeDust>,
    mana_heat: Option<crate::player_dust2::ManaHeatDust>,
    teleport: Option<crate::player_dust2::TeleportVisualsDust>,
) {
    let key = crate::app::RngKey::UpdatePlayers;
    if let Some(b) = hair_dye {
        crate::player_dust2::hair_dye_puff(
            app.rngs.stream(key),
            &mut app.dust,
            spawn_ctx,
            &app.world,
            &b,
        );
        // `:24461-24472` — the gore sibling, immediately after the dust half
        // on the same stream (`hair_dye_gore_arm` owns the Next(225) gate,
        // the type/position draws, `Gore.NewGore` kicks and the post rolls).
        crate::player_gore_b::hair_dye_gore_arm(
            &crate::player_gore_b::HairDyeGoreState {
                x: b.x,
                y: b.y,
                vx: b.vx,
                vy: b.vy,
                width: b.width as i32,
            },
            &mut app.gore,
            app.rngs.stream(key),
            &app.world,
        );
    }
    if let Some(b) = mana_heat {
        crate::player_dust2::mana_heat_ambient(
            app.rngs.stream(key),
            &mut app.dust,
            spawn_ctx,
            &app.world,
            &b,
        );
    }
    if let Some(b) = teleport {
        crate::player_dust2::teleport_visuals(
            app.rngs.stream(key),
            &mut app.dust,
            spawn_ctx,
            &app.world,
            &b,
            crate::bug_net::role_net_mode(&app.net) as i32,
        );
    }
}

/// The single-tick player entry (`Player.Update` body + `PlayerFrame`), kept
/// for the direct test rigs / callers. The world frame splits the pair around
/// ItemCheck ([`update_player_body`] -> `update_editing` ->
/// [`update_player_frames`]).
pub(crate) fn update_player(app: &mut App, dt: f32) {
    update_player_body(app, dt);
    update_player_frames(app);
}

pub(crate) fn update_player_body(app: &mut App, dt: f32) {
    // A09-0027 — `PortalHelper.UpdatePortalPoints()` (`Main.cs:17551`, once
    // per tick before the entity update) then `Player.TryPortalJumping`
    // (`Player.cs:24878`) and `NPC.TryPortalJumping` (`NPC.cs:91655`): the
    // portal-gun passage for the local player and town NPCs.
    crate::portal_helper::portal_tick(app);
    // a04-s112-1 / F330 c0655 — `Main.expertMode` (`Main.cs:2899`) and
    // `Main.masterMode` (`Main.cs:2897`) are live getters of the world's
    // difficulty (the Journey slider can change them mid-session). The
    // session player's buff flags mirror both every tick so the seams that
    // read `player.buffs.expert_mode`/`player.buffs.master_mode` (aiStyle-55's
    // expert steering, the Creeper lunge, the cultist damage remap, the
    // star-cloak/bee-cloak `:38832` master multipliers) see the world truth.
    let expert_now = app.expert_mode();
    let master_now = app.master_mode();
    let difficulty_override_now = app.game_mode_difficulty_override;
    if let Some(pl) = app.player.as_mut() {
        pl.buffs.expert_mode = expert_now;
        pl.buffs.master_mode = master_now;
        // c13270 — `Main.Difficulty` (`Main.cs:2901-2923`) reads the Journey
        // override first; mirror it on the player so the tick's petrify-
        // entry hit (`Player.cs:25402`) samples the live value.
        pl.game_mode_difficulty_override = difficulty_override_now;
    }
    // `Main.dayRate` (`Main.cs:6482-6508`) folded with the Journey powers
    // (`weather_day_rate`): stamped each tick so `Player::update_luck`'s
    // luck decays (`Player.cs:18208`, `:18941`, `:29415`) read the live value.
    let main_day_rate_now = crate::world_sim::weather::weather_day_rate(app);
    if let Some(pl) = app.player.as_mut() {
        pl.main_day_rate = Some(main_day_rate_now);
    }
    // `Player.Update`'s overhead timer runs for every active `Main.player`
    // slot (`Player.cs:24732-24735`); the peer snapshots carry their own
    // `chatOverhead` (`ChatHelper.DisplayMessage`, `ChatHelper.cs:86-87`).
    for rp in app.remote_players.values_mut() {
        if rp.chat_overhead.time_left > 0 {
            rp.chat_overhead.time_left -= 1;
        }
        // `Player.cs:18895-18898` (`ResetEffects`): the brain-of-confusion
        // dodge animation counter decays one per tick.
        if rp.brain_of_confusion_dodge_animation_counter > 0 {
            rp.brain_of_confusion_dodge_animation_counter -= 1;
        }
        // A09-0287 / `Player.cs:17023-17025` (`UpdateDead`): a dead peer's
        // `deadTime` ticks once per update, driving `CanSpectate`'s
        // `SpectatingLingerAfterDeath` (180) window; `158 Spawn` resets it.
        if rp.dead {
            rp.dead_time = rp.dead_time.saturating_add(1);
        }
    }
    // a08-r01-4 — `Player.ZoneDesert`/`ZoneSnow` are `SceneMetrics` copies
    // (`Player.cs:167xx`); the starving drain's doubling arm
    // (`:19443-19450`) reads them. Stamp from the scan every tick (the
    // `zone_graveyard` precedent).
    let (zone_desert, zone_snow, zone_sandstorm) = (
        app.scene_metrics.zone_desert,
        app.scene_metrics.zone_snow,
        app.scene_metrics.zone_sandstorm,
    );
    if let Some(pl) = app.player.as_mut() {
        pl.zone_desert = zone_desert;
        pl.zone_snow = zone_snow;
        pl.zone_sandstorm = zone_sandstorm;
    }
    // Deterministic held input for screenshots (`TR_HOLD=right,jump`).
    let (hold_right, hold_jump) = crate::env::hold_input();
    // `Player.cs:24950-24986`: while the map is fullscreen every movement control
    // is zeroed, so the player stands still and the WASD keys pan the map.
    let map_open = app.map.as_ref().is_some_and(|m| m.open);
    // `PlayerInput.WritingText` (`PlayerInput.cs:1516-1519`): while the chat or
    // a search box owns the keyboard the C# clears the pressed list, so held
    // keys must not feed movement or the quick-use edges (L3-6). The full
    // `Player.cs:24946` gate is `!drawingPlayerChat && !editSign && !editChest
    // && !blockInput`: the port folds the chat/search editors and the
    // sign/chest rename keyboards; `Main.blockInput` has no port field.
    let text_input =
        app.text_input_active() || app.sign_editing() || app.chest_editing();
    // The bind table (`Main.cUp`..`Main.cMount`, `Main.cs:2161-2187`):
    // borrowed in a short scope — no per-tick `[String; 14]` clone. The hold
    // edges that read the binds/keys/mouse state are resolved before the
    // player borrow below; none of those inputs change inside this tick.
    let mouse_hold = mouse_held(app);
    let (
        input,
        raw_input,
        buff_key_held,
        heal_key_held,
        mana_key_held,
        mount_key_held,
        throw_key_held,
        torch_key_held,
    ) = {
        let binds = &app.keybinds;
        (
            player_input(app, binds, map_open, text_input, hold_right, hold_jump),
            player_input(app, binds, false, text_input, hold_right, hold_jump),
            crate::input_map::is_bound_hold(
                binds,
                crate::input_map::Action::QuickBuff,
                app.keys.iter(),
                mouse_hold,
            ),
            crate::input_map::is_bound_hold(
                binds,
                crate::input_map::Action::QuickHeal,
                app.keys.iter(),
                mouse_hold,
            ),
            crate::input_map::is_bound_hold(
                binds,
                crate::input_map::Action::QuickMana,
                app.keys.iter(),
                mouse_hold,
            ),
            crate::input_map::is_bound_hold(
                binds,
                crate::input_map::Action::Mount,
                app.keys.iter(),
                mouse_hold,
            ),
            crate::input_map::is_bound_hold(
                binds,
                crate::input_map::Action::Throw,
                app.keys.iter(),
                mouse_hold,
            ),
            crate::input_map::is_bound_hold(
                binds,
                crate::input_map::Action::Torch,
                app.keys.iter(),
                mouse_hold,
            ),
        )
    };
    // `Player.Update`'s journey-power reads, copied out of the registry
    // before the player borrow: `ResetEffects` clears `creativeGodMode`
    // (`Player.cs:18890`) and the tick immediately re-reads the power
    // (`:25674-25677`); the same `ResetEffects` block rebuilds
    // `tileRangeX/Y` from `FarPlacementRangePower` (`:18916-18928`).
    let power_god_mode = app.creative_powers.god_mode();
    let power_far_placement = app.creative_powers.far_placement_range();
    // `Main.IsJourneyMode` (`Main.cs:2833`: `GameMode == 3`) gates the
    // `FarPlacementRangePower` doubling in `ResetEffects` (`:18918`).
    let journey_mode = app.world.game_mode == 3;
    // c26608 / c26613 — the ghost arm (`Ghost()` `Player.cs:6719-6724`) and the
    // death-screen respawn-skip edge (`Main.cs:46513`) read the RAW
    // `PlayerInput.Triggers.Current` triggers: the fullscreen-map control
    // zeroing (`:24950-24986`) sits in the live block AFTER both early
    // returns, so the map does not gate them; only the WritingText pressed
    // list clear (`PlayerInput.cs:1516-1519`, `text_input`) does.
    // c2855 — `Player.cs:24946-25023`: the quick-use block runs in the live
    // player's control copy — `TriggersSet.CopyInto` (`:24948`, the
    // `TriggersSet.cs:801-804` QuickBuff call), then `QuickHeal`
    // (`:25000-25011`), then `QuickMana` (`:25012-25023`) — in that
    // Buff -> Heal -> Mana order. It sits AFTER the ghost (`:24922-24926`)
    // and dead (`:24927-24933`) early returns in the C#, so a dead/ghost
    // tick neither fires a quick action nor touches the `releaseQuickHeal`/
    // `releaseQuickMana` latches (`quick_heal_prev`/`quick_mana_prev`).
    // The C# zeroes the movement controls while the map is fullscreen
    // (`:24950-24986`) but NOT the quick-use controls, so the keys stay
    // live under the open map. A text field, by contrast, clears the whole
    // pressed list (`PlayerInput.cs:1516-1519`), so these edges are gated.
    let live_player = app.player.as_ref().is_some_and(|p| !p.dead && !p.ghost);
    // A09-0207 — `Player.cs:24922-24933` (ghost/dead early returns) precede
    // the `Main.myPlayer` map-input block (`:24943-25165`, incl. the wheel
    // zoom `:25369-25377`): the dead/ghost branches below return before
    // `flush_map_wheel_zoom`. Drop the queued wheel detents on those ticks
    // like `PlayerInput.ScrollWheelDelta`'s per-update reset, so a scroll on
    // the death screen cannot leak into the first respawn tick.
    if !live_player {
        app.map_wheel_pending = 0.0;
    }
    let (sw, sh) = app.screen_size();
    let mouse_world = app.mouse_world(Vec2::new(sw, sh));
    // `Main.MouseOversClear` (`Main.cs:17310` -> `:47742-47752`) + the sign
    // hover scan (`Player.LookForTileInteractions` -> the long-distance
    // arm's `tileSign` block, `Player.cs:32393-32411`) — W4-f22: the
    // bubble/tooltip latches re-derive every player tick.
    crate::signs::mouse_overs_clear(app);
    crate::signs::sign_hover_scan(app, mouse_world);
    // S1-P-i27 — `Main.ReversedUpDownArmorSetBonuses` (`Main.cs:276`), copied
    // out before the player borrow (the rest-target command reads it).
    let reversed_armor_bonuses = app.settings.reversed_armor_bonuses;
    // c26615 — the QuickGrapple `TR_HOOK` pin is read inside the tick
    // (`player::quick_grapple_tick`).
    // `TR_CART` pins the minecart mount (the granting item, QuickMount and the
    // TrackHook paths are M2-MOUNT-3) — mounted idempotently like the
    // `TR_HOOK` parse above, so a dismount re-mounts on the next tick.
    let cart_pin = crate::env::cart_pin();
    // `TR_DIE`: the death-screen fixture — the local player dies on the first
    // tick past the skip lockout so `TR_SHOT` captures the respawn prompt.
    if crate::env::die_pin() && !app.player.as_ref().is_some_and(|p| p.dead) {
        let world = &app.world;
        if let Some(p) = app.player.as_mut() {
            p.start_death(world, false, false);
            // `Player.KillMe`'s hp clamp — the death screen's draw gate reads
            // `hp <= 0`, not `dead`.
            p.hp = 0;
            p.dead_time = 100;
            // The broadcast line (`Lang.inter[38]`, "You were slain..."),
            // which a real `Player.KillMe` would set through the death pass.
            app.death_text = crate::lang::inter(38);
        }
    }
    // The dust spawn ctx (S1-E-1 phase 2), copied out before the player
    // borrow so the closure stays on disjoint field captures; the front
    // state and the pause flag cannot change inside the player tick.
    let spawn_ctx = app.spawn_ctx();
    // The `59 HitSwitch` sends the tick's switch scans queue
    // (`Collision.cs:3317`/`:3331`/`:3337`/`:3360`): collected here because
    // the C# fires them from inside `Player.Update` but the port's closure
    // holds `app` — they go out once it releases the borrow.
    let mut switch_sends: Vec<(i32, i32)> = Vec::new();
    // `Collision.cs:3355-3358`: a client's own plate trip resends the `13`
    // `PlayerState` before the plate's `59` (`send_player_sync` on the outcome).
    let mut switch_player_sync = false;
    // `Collision.cs:3361-3368`: the broken row-7 plate's `17` tile-kill
    // (kind 0) goes out after its `59` on a client.
    let mut switch_kills: Vec<(i32, i32)> = Vec::new();
    // S1-P-i54 — `TriggersSet.CopyInto` (`TriggersSet.cs:844-847`): the
    // left button up clears `Main.blockMouse` every tick (the port's
    // `mine_down` is the button state the winit arm keeps current).
    if !app.mine_down {
        app.block_mouse = false;
    }
    // ---- S1-P-i54: the quick-heal key (`Main.cHeal`, default H) ----
    // `Player.cs:25000-25011` (inside the live `:24946` input block): the
    // `controlQuickHeal` press edge fires `QuickHeal` once (the
    // `releaseQuickHeal` latch); the port keeps the edge on the App like
    // `mount_prev`. The C# order puts QuickHeal (`:25004`) after QuickBuff
    // (`:24948`), before QuickMana (`:25016`), QuickMount (`:25064-25075`)
    // and QuickGrapple (`:27670-27681`), so the drink runs before the main
    // player borrow below. The player is taken out for the call (the fn
    // reads the banks and writes the App's audio/combat-text/rng halves).
    //
    // The map-fullscreen block (`:24950-24986`) zeroes only the movement
    // controls and does NOT clear `controlQuickHeal`, so the heal still
    // fires while the map is open. A text field clears the whole pressed
    // list (`PlayerInput.cs:1516-1519` / `:24946`), so the edge is gated on
    // text input, not on `map_open`. Dead/ghost ticks skip the whole block
    // (the `:24922`/`:24927` early returns) and freeze both latches.
    if live_player {
        // W4-a5 — the B-key (`Main.cBuff`) buff hotkey: `TriggersSet.CopyInto`
        // (`GameInput/TriggersSet.cs:801-804`) calls `Player.QuickBuff()` on
        // *every* tick the QuickBuff trigger is held (`if (this.QuickBuff)
        // p.QuickBuff();`) — it is not an edge latch. `QuickBuff` itself is
        // idempotent while every usable buff is up (the `CountBuffs`/per-item
        // gates inside `Player.cs:5763-5843`), and re-arms when a buff lapses.
        // The C# zeroes only the MOVEMENT controls under the open map
        // (`:24950-24986`), so this key stays live there too — but the
        // `WritingText` list clear gates it like the mana edge.
        let buff_key = !text_input && buff_key_held;
        if buff_key {
            crate::potions::quick_buff(app);
        }
        // C# `Player.cs:24946`: the whole quick-use latch block sits inside
        // `if (!drawingPlayerChat && !editSign && !editChest && !blockInput)`,
        // so a text-input tick SKIPS the block and leaves `releaseQuickHeal`/
        // `releaseQuickMana` frozen (c26585).
        if !text_input {
        let heal_key = heal_key_held;
        let heal_edge = heal_key && !app.quick_heal_prev;
        app.quick_heal_prev = heal_key;
        if heal_edge {
            // The canonical S1-P-i37 drink (`potions::quick_heal`) — it reads
            // the player through `app.player` (the banks, the gates) and owns
            // the whole `:5496-5542` chain incl. the cursed gate + the pStone
            // delay scaling. Keep-one reconciliation (gate V4): the i54 inline
            // copy is retired.
            crate::potions::quick_heal(app);
        }
        // `Player.cs:25012-25023`: the `controlQuickMana` press edge fires
        // `QuickMana` once (the `releaseQuickMana` latch); the port keeps the
        // edge on the App like `mine_prev_down`. The C# runs it AFTER
        // QuickHeal (`:25000-25011`) and QuickBuff (`:24948`) — the
        // Buff -> Heal -> Mana order.
        let mana_key = mana_key_held;
        let mana_edge = mana_key && !app.quick_mana_prev;
        app.quick_mana_prev = mana_key;
        if mana_edge {
            crate::potions::quick_mana(app);
        }
        }
    }
    // `TriggersSet.cs:837-843` — snapshot `p.mouseInterface` BEFORE the
    // mounts/selection/player borrow; the quick-mount use gate reads it below
    // (and the parry tail reads the same predicate, `mouseInterface` `:1436`).
    let mouse_interface = app.mouse_interface_now();
    // ---- `Player.Update`'s `controlMount` edge (`Player.cs:25064-25075`) ----
    // The C# runs `QuickMount()` BEFORE `selectedItemState.Update()`
    // (`:25397`) and `QuickGrapple()` (`:27670-27681`), so a simultaneous
    // R+E tick mounts first and the hook's CanUseHooks dismount sees the new
    // mount. `Main.cMount` (`Main.cs:2187`, default `R`). The previous edge
    // is an `App` field, not a `static`, so two headless apps in one test
    // process cannot share it. `PlayerInput.WritingText` clears the pressed
    // list (`PlayerInput.cs:1516-1519`), so a text field gates the edge.
    // c26586 — C# `Player.cs:24946`/`:24983`/`:25064-25075`: `releaseMount` is
    // updated only inside the live, non-text control block (dead/ghost early
    // return `:24922-24933`, text gate `:24946` freeze it); under
    // `mapFullscreen` the `controlMount = false` write (`:24983`) makes
    // `releaseMount = true` (`:25074`, the inverse of the `mount_prev` latch),
    // so closing the map with R held fires QuickMount.
    let (mount_edge, mount_prev_next) = if live_player && !text_input {
        let key = !map_open && mount_key_held;
        (key && !app.mount_prev, key)
    } else {
        (false, app.mount_prev)
    };
    app.mount_prev = mount_prev_next;
    // c13347 — `Player.cs:24906`: `UpdateFailedDismount()` runs at the tick
    // head BEFORE the `controlMount` block's `QuickMount()` (`:25064-25068`).
    // The in-tick call inside `update_with_grapple_pooled` runs after this
    // external QuickMount seam, so clear a stale no-space strike count here
    // before the ladder reads it.
    if let Some(p) = app.player.as_mut() {
        p.update_failed_dismount();
    }
    // A05-C0142 — the early visual emitters' frame-head state (`UpdateHairDyeDust`
    // `:24771`, manaHeat `:24808`, `UpdateTeleportVisuals` `:24870`), read
    // BEFORE the pre-tick QuickMount/Shellphone seam (`:25068`) below can move
    // the player or arm a teleport. Drained at their C# slots in the live tick
    // closure (after `myplayer_tail`, ahead of `update_with_grapple_pooled`).
    let (early_hair_dye_snap, early_mana_heat_snap, early_teleport_snap) =
        match app.player.as_mut() {
            Some(p) => capture_early_visual_snapshots(p),
            None => (None, None, None),
        };
    // `Player.Shellphone_Spawn`'s invalid-area force-clear request
    // (`Player.cs:56896-56899`): collected in the tick, run after the player
    // borrow releases `app` (the kills + drop rolls need `&mut App`).
    let mut force_clear: Option<(i32, i32)> = None;
    // W4-g11 — the `Player.Teleport` effect pair (`Player.cs:37791`/`:37836`),
    // declared beside `force_clear` because the QuickMount no-space slot below
    // replays it at the input-block position (`Player.cs:25064-25068`).
    let mut teleport_effect_req: Option<crate::main_dust::PlayerTeleportReq> = None;
    let mut quick_mount_dims: (i32, i32) = (0, 0);
    // The dead/ghost early returns (`Player.cs:24922-24933`) precede the
    // `controlMount` block; the selection machine below runs before the port's
    // main player borrow, so gate the mount on the live-player condition here.
    if mount_edge
        && !map_open
        && app.player.as_ref().is_some_and(|p| !p.dead && !p.ghost)
    {
        if let Some(p) = app.player.as_mut() {
            // `Player.TryingToUseItem` (`Player.cs:24498-24517`): the port's
            // summary — the use button held with a usable held item (the
            // `mouseInterface`/release/can-use halves fold into the editing
            // gate; the QuickMount dismounts-on-item-use refusal reads it).
            // A05-C0603: `HeldItem` is the cursor stack when selected == 58.
            let held = if app.selection.cursor_selected {
                app.mouse_item
            } else {
                app.inventory[app.selected]
            };
            // `TriggersSet.cs:837-843`: `controlUseItem` arms only when
            // `!Main.blockMouse && !p.mouseInterface`. The inventory agent's
            // `mouse_interface_now` is the port's `p.mouseInterface`
            // (grid/chest/shop/crafting/hover surfaces), not the whole open
            // inventory — items stay usable while the grid is open.
            // `Player.cs:24508-24510` — `TryingToUseItem` also refuses when
            // the item animation is zero (with `controlUseItem` held,
            // `mouseLeftRelease` is false) and requires
            // `ItemCheck_CanUse(HeldItem, ignoreCursed: true)` (which folds
            // open with `cursed` ignored).
            let trying_to_use_item = app.mine_down
                && !mouse_interface
                && held.count > 0
                && crate::item::use_style(held.kind) != 0
                && app.swing > 0.0
                && p.can_use_item_past_no_items(&app.world, true);
            if let Some(kind) =
                p.quick_mount(&app.world, &app.inventory, &app.equip.misc_equips, trying_to_use_item)
            {
                // S1-P-i54 — `QuickMount` (`Player.cs:6063-6078`) plays the
                // saddle's `UseSound` at `base.Center` after `SetMount`;
                // there is NO item animation — `ItemCheck_TryStartUse`
                // (`:52681-52700`) only gates, and `SetMount`
                // (`Mount.cs:6269-6379`) never touches itemAnimation/
                // itemTime. The port's old swing/attack_cd arming was an
                // invention and is gone. The case-2 pitch draws ride the
                // `UpdatePlayers` stream (the fire runs inside
                // `Player.Update`, `Main.cs:18034`), as the grapple's.
                if let Some((idx, pitch)) = crate::item::initial_use_sound(kind) {
                    let (cx, cy) = p.center();
                    app.audio.play_use_sound(
                        idx,
                        cx,
                        cy,
                        pitch,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                }
            }
            // c13349 — `Player.cs:33873-33880` `LaunchMinecartHook`, queued by
            // `QuickMinecart`/`QuickMinecartSnap` inside `quick_mount`:
            // `RemoveAllGrapplingHooks()`, spawn projectile 403 at the tile
            // centre `(x*16+8, y*16+8)` (`NewProjectile` centres the box),
            // `releaseHook = false`.
            if let Some((hx, hy)) = p.take_minecart_hook() {
                let owner = app.local_id as u8;
                app.projectiles.remove_all_grappling_hooks(owner);
                let (tx, ty) = (hx as f32 * 16.0 + 8.0, hy as f32 * 16.0 + 8.0);
                if let Some(d) = crate::projectile::proj_data(crate::projectile::TRACK_HOOK) {
                    app.projectiles.spawn_with_data_ai_owned(
                        crate::projectile::TRACK_HOOK,
                        owner,
                        tx - d.w * 0.5,
                        ty - d.h * 0.5,
                        0.0,
                        0.0,
                        0,
                        0.0,
                        0.0,
                        0.0,
                    );
                }
                p.release_hook = false;
            }
            // c13348 — `Player.cs:6046-6051`: the third no-space strike runs
            // `PlayerNoSpaceTeleport()` synchronously inside `QuickMount`
            // (before the tick's movement, `:25068`): scan from the pre-move
            // Bottom, zero velocity and teleport before the tick body.
            // c26674 — the `Shellphone_Spawn` force-clear and the style-11
            // teleport effect pair run right after this borrow ends, at the
            // C# input-block slot and before the tick's movement RNG draws.
            if p.take_no_space_teleport() {
                p.player_no_space_teleport(&app.world);
                force_clear = p.take_force_clear();
                quick_mount_dims = (p.width as i32, p.height as i32);
                if let Some((ox, oy, nx, ny, style, e2, ei, mult)) = p.take_teleport_effect() {
                    teleport_effect_req = Some(crate::main_dust::PlayerTeleportReq {
                        old_x: ox,
                        old_y: oy,
                        new_x: nx,
                        new_y: ny,
                        style,
                        extra_info2: e2,
                        extra_info: ei,
                        mult,
                        key: crate::app::RngKey::UpdatePlayers,
                    });
                }
            }
        }
    }
    // c26674 — `Shellphone_Spawn` (`Player.cs:56896-56901`) runs
    // `Spawn_ForceClearArea` BEFORE `Teleport`, and `Teleport`'s
    // `Main.TeleportEffect` pair (`Main.cs:13502-13523`) draws its style-11
    // dust immediately. Run both here at the `QuickMount` slot (`:25064-25070`)
    // instead of the post-closure tail, so the `UpdatePlayers` stream order is
    // the C# order (ahead of the movement/shield/walk drains).
    if let Some((fx, fy)) = force_clear.take() {
        super::editing::spawn_force_clear_area(app, fx, fy);
    }
    if let Some(req) = teleport_effect_req.as_ref() {
        crate::main_dust::player_teleport_effects(
            app,
            req,
            quick_mount_dims.0,
            quick_mount_dims.1,
        );
    }
    // ---- S1-P-i54: the selection machine (`Player.selectedItemState`) ----
    // `Player.Update`'s `selectedItemState.Update()` (`Player.cs:25397`)
    // applies the buffered switch only when idle, then resets the use
    // timers (`OnSelectionChanged`, `:535-551`). The digit/wheel/click
    // handlers buffer the request (`Select`, `:470-502`); this is the
    // apply half. `CanChangeSelectedItemImmediately` (`:412-422`) =
    // `!UsingOrReusingItem && ItemTimeIsZero`; `UsingOrReusingItem`
    // (`:4055-4065`) = `itemAnimation > 0 || reuseDelay > 0 || channel ||
    // pendingItemReuse` (the last has no port field).
    // a4 p00992 c26601 — the C# `ghost` (`:24922-24926`) / `dead` (`:24927-24933`)
    // early returns precede `selectedItemState.Update()` (`:25397`), the
    // `controlTorch` CopyInto and the afk counter (`:25678`), so the selection
    // machine runs only for the live local player.
    if live_player {
        // c26691/c26692 — `Player.cs:24946` (`TriggersSet.CopyInto` copies
        // `controlThrow`), `:25271-25356` (the hotbar digits poll and buffer a
        // slot via `Select`) and `:25393-25396` (`dropItemCheck`) all run
        // BEFORE `selectedItemState.Update()` (`:25397`) and before the tick's
        // `ItemCheck_ManageRightClickFeatures` / `TryTogglingShield`
        // (`:28494`, `:32049-32051`) zero itemAnimation/itemTime/reuseDelay.
        // Poll the digits and run the drop gate here, reading the pre-tick
        // timers and the pre-switch `selected`, then let `selection.update`
        // below apply the buffered switch.
        // `Player.controlThrow` off `Main.cThrowItem` (`Main.cs:67168`,
        // default `T` — the settings row rebinds it; the task's "Q" is a
        // rebind, not the seed). The fullscreen-map control clear
        // (`Player.cs:24801`) zeroes it while the map pans; the WritingText
        // list clear (`PlayerInput.cs:1516-1519`) gates it too.
        app.control_throw = !text_input && !map_open && throw_key_held;
        app.update_hotbar_digit_keys();
        if app.swing <= 0.0 && app.item_time <= 0.0 && app.reuse_delay <= 0.0 {
            let right_click_drop = app.drop_right_edge;
            crate::world_sim::items::drop_item_check(app, right_click_drop);
        }
        // `CanChangeSelectedItemImmediately` reads the channel state as
        // it stands at `selectedItemState.Update` time — the C# runs
        // Update (`Player.cs:25397`) BEFORE ItemCheckWrapped (`:28498`), so the
        // interrupt below (ItemCheck's arm) cannot unblock the switch on
        // the same tick; the switch lands the NEXT tick.
        let channel = app.player.as_ref().is_some_and(|p| p.channel);
        // `Player.cs:412-422` + `:4055-4065` (F3-6): `UsingOrReusingItem`
        // includes `pendingItemReuse`, so a buffered switch waits for it.
        let can_change = app.swing <= 0.0
            && app.reuse_delay <= 0.0
            && !channel
            && app.item_time <= 0.0
            && !app.pending_item_reuse;
        // `ItemCheck` (`Player.cs:43210-43217`): a buffered change forces
        // `flag5 = false`, and `!flag5` clears `channel` the SAME tick —
        // the switch itself then lands next tick once `channel` is off.
        // The interrupt clears MAIN's channel seam (`Player.channel` /
        // `channel_item` / `channel_target`, `player.rs:1395-1411`, the
        // aiStyle-9 owner-block hold reads them) — NOT the i20 branch's
        // future `channel_shoot` field (Lead decision, ANALYSIS
        // "Hotbar/quick-switch (S1-P-i54)"); clearing the state works
        // both pre- and post-i20.
        if app.selection.has_buffered_change() {
            if let Some(p) = app.player.as_mut() {
                if p.channel {
                    p.channel = false;
                    p.channel_item = 0;
                    p.channel_prefix = 0;
                    p.channel_target = Vec2::ZERO;
                }
            }
        }
        // `PickItemSelectionOverride` (`Player.cs:17511-17533`): the
        // mouse-item arm (`:17513-17517`, slot 58) short-circuits BEFORE the
        // smart-select arm (then the afk auto-kite arm `:17522-17530`), so a
        // non-empty cursor stack suppresses both and owns the live slot
        // (`SelectionState::cursor_selected`).
        // `controlTorch` = the LeftShift auto-select key (`Main.cTorch`).
        // `TriggersSet.CopyInto` (`:24946`) is skipped while a text field
        // owns the keyboard, and the map-fullscreen block zeroes
        // `controlTorch` (`:24981`), so the flag is false under either gate.
        // `TriggersSet.cs:792-795`: `controlTorch` arms only under the pointer
        // gate (`if (!p.mouseInterface) p.controlTorch = SmartSelect;`) — the
        // smart-select/afk auto-fire must not run while the cursor hovers an
        // inventory surface.
        let control_torch = !text_input
            && !map_open
            && !app.mouse_interface_now()
            && torch_key_held;
        // `Player.controlTorch` lands on the player for the afk gate
        // (`Player.cs:25678` — W4-d15 final phase); the C# sets it in
        // `TriggersSet.CopyInto` ahead of `Player.Update`.
        if let Some(p) = app.player.as_mut() {
            p.control_torch = control_torch;
            // a4 p00992 c26602 — `Player.cs:25688-25691`: a carried mouse item
            // zeroes `afkCounterForKiting` at the tick tail; zeroing it before
            // the next tick's `PickItemSelectionOverride` gate is
            // observation-identical for the 3600-tick gate.
            if app.mouse_item.count > 0 {
                p.afk_counter_for_kiting = 0;
            }
        }
        // c26598 — `Player.cs:25397` (`selectedItemState.Update`) runs BEFORE
        // `ResetEffects` clears `selectedKite` (`:18634`) and `UpdateEquips`
        // re-pins it (`:12981`/`:12988`, called at `:25814`), so the afk
        // auto-kite gate reads the PREVIOUS tick's pin. The pin now happens
        // at the `UpdateEquips` slot (`player.rs::update_with_grapple_pooled`);
        // do not re-scan the current inventory here.
        // a4 p00992 c26599/c26600 — `Player.cs:508-524`: `selectedItemState.Update`
        // applies buffered/overridden + the air-hold fallback BEFORE
        // `PickItemSelectionOverride` -> `SmartSelectLookup`, whose
        // `PickToolForStrategy` baseline is that post-update `selectedItem`
        // (`:17575`). Feed the candidate slot (not the pre-update `app.selected`).
        let mouse_item_present = !app.mouse_item.is_air();
        let candidate = app.selection.candidate_selected(app.selected, &app.inventory);
        let override_slot = if can_change && !mouse_item_present {
            let smart = app.player.as_ref().and_then(|p| {
                let (sw, sh) = app.screen_size();
                let mw = app.mouse_world(Vec2::new(sw, sh));
                let mouse = (mw.x, mw.y);
                let ctx = crate::hotbar::SmartSelectCtx {
                    world: &app.world,
                    inv: &app.inventory,
                    coins: &app.equip.coins,
                    ammo: &app.equip.ammo,
                    mouse,
                    player_pos: (p.x, p.y),
                    player_h: p.height,
                    player_w: p.width,
                    tile_range_x: p.tile_range_x() as i32,
                    tile_range_y: p.tile_range_y() as i32,
                    wet: p.wet,
                };
                crate::hotbar::smart_select_lookup(&ctx, control_torch, candidate)
            });
            // `:17518-17521` — SmartSelectLookup wins; the afk arm is the
            // else (`:17522`).
            smart.or_else(|| super::editing::kites::afk_auto_kite_override(app))
        } else {
            None
        };
        if let Some((new_sel, continue_auto_reuse)) = app.selection.update_with_mouse_item(
            app.selected,
            can_change,
            &app.inventory,
            override_slot,
            mouse_item_present,
        ) {
            app.selected = new_sel;
            // `OnSelectionChanged` (`Player.cs:535-551`):
            // `itemTime = itemTimeMax = 0` (`:537`). The switch only
            // applies when idle, so the swing is already 0 — the reset
            // clears any stale action accumulator the same way.
            // `lastItemUseAttemptSuccess = true` (`:538`) has no port
            // field (the net-sync latch, `:43156-43160`).
            app.item_time = 0.0;
            if app.mine_down {
                if continue_auto_reuse {
                    // `:541-544`: `releaseUseItem = true` — the non-
                    // autoReuse gate reads the prev-edge pair, so arm both
                    // halves of the "was released" state for this tick.
                    app.mine_released = true;
                    app.mine_prev_down = false;
                } else if !app.mine_released {
                    // `:545-549`: `Main.blockMouse = true; controlUseItem
                    // = false`. The port folds controlUseItem into
                    // mine_down (no re-press event arrives while held, so
                    // it stays false until the release — the C# re-arms
                    // only when blockMouse clears on release,
                    // `TriggersSet.cs:844-847`).
                    app.block_mouse = true;
                    app.mine_down = false;
                }
            }
        }
        // `Player.Update`'s afk counter (`:25678-25695`) runs in
        // `Player::update_with_grapple_pooled` after the controls land and
        // `ResetEffects`, not here.
        // a4 p00992 c26602/c26603 — the afk counter's ONE tick lives in
        // `Player::update_with_grapple_pooled` (the C# `:25678` slot, after
        // the controls land and after `ResetEffects`); this pre-borrow
        // duplicate ticked the counter twice and read the previous tick's
        // control flags.
    }

    // W4-g11 — `teleport_effect_req` was declared beside `force_clear` above;
    // the QuickMount slot replays the pair before the tick closure, and any
    // request queued later in the tick drains here.
    // The tick closure cannot use whole-`App` methods (`app.player_step`
    // owns it): the door echoes, the progression rows, the NPC buff sends
    // and the Eyebrella screen size defer past the player borrow (the
    // `switch_sends`/`force_clear` convention). The stepper moves the
    // player out of `app` for the call (the body owns it as a local) and
    // puts it back when the tick returns, so the closure borrows `app`
    // directly — no raw aliasing view of the same field.
    let mut door_echoes: Vec<(u8, i32, i32, i32)> = Vec::new();
    let mut progression_events: Vec<u32> = Vec::new();
    let mut npc_buff_drain = false;
    let (scr_w, scr_h) = app.screen_size();
    // c26615/c26616 / A01-0002 — `Main.LocalPlayerHasPendingInventoryActions`
    // for the QuickGrapple `ItemCheck_CheckCanUse_Inner` gate
    // (`Player.cs:52704-52707`, `Main.cs:43731-43738`): an armed
    // `FakeCursorItem` only; a held `Main.mouseItem` is NOT pending
    // (`FakeCursorItem.cs:17-32`, `Item.cs:379-387`). Computed before the
    // player borrow so the whole-`App` helper can be called.
    let pending_inventory_actions =
        crate::app::clicks::local_player_has_pending_inventory_actions(app);
    if let Some(p) = app.player.as_mut() {
        // `Player.ResetEffects` (`Player.cs:18890`/`:18903-18906`/`:18916-18928`)
        // runs at `:25672`, i.e. AFTER `Update`'s ghost (`:24922-24926`) and
        // dead (`:24927-24933`) early returns, so the fragment must not tick on
        // a ghost/dead frame.
        if !p.dead && !p.ghost {
            // `Player.cs:18903-18906`: `ResetEffects` clears the Actuation Rod's
            // lock ONLY while `releaseUseItem` rides. `releaseUseItem` is
            // `!controlUseItem` latched at the tail of the previous ItemCheck
            // (`:43239`); the port's `mine_released` holds that state (refreshed
            // every tick by `update_editing`). A held button keeps the lock across
            // ticks — one actuation per hold, not per tick (the v1 cleared it
            // unconditionally, which let a held rod re-flip every tick).
            if app.mine_released {
                p.actuation_rod_lock = false;
            }
            // `Player.cs:18899-18901` (W4-f11, fold-133): the mass-wire operation
            // cooldown ticks down beside the rod lock in `ResetEffects`.
            if p.wire_operations_cooldown > 0 {
                p.wire_operations_cooldown -= 1;
            }
        }
        // `Player.cs:24618-24627` (W4-c42 final): the quick-grapple cooldown
        // — the fullscreen-map arm RE-ARMS it every tick (`:24620-24623`),
        // otherwise it decrements while positive (`:24624-24627`).
        if map_open {
            p.gamepad_enable_grapple_cooldown();
        } else if p.quick_grapple_cooldown > 0 {
            p.quick_grapple_cooldown -= 1;
        }
        // `Player.ResetEffects`' journey block, re-run every live tick: the
        // godmode flag (`:18890` clears, `:25674-25677` sets) and the
        // far-placement tile-range toggle (`:18916-18928`). Same dead/ghost
        // gate as the block above (`:25672` after the early returns).
        if !p.dead && !p.ghost {
            // `Player.cs:18890` clears and `:25674-25677` re-reads only the
            // journey `GodmodePower`: the C# has no debug god flag, so the
            // port-only `debug_god_mode` stays separate and is ORed at the
            // individual god-mode gates.
            p.creative_god_mode = power_god_mode;
            p.far_placement_range = power_far_placement && journey_mode;
        }
        // The `Player.SceneMetrics` snapshot (`Main.SceneMetrics` is the
        // global the source reads): the frame's `update_scene` scan feeds
        // the per-tick aura copy.
        p.auras = app.scene_metrics.auras();
        // a5-c0599 — `Player.SceneMetrics.NPCBannerBuff` (`Player.cs:44636-44638`):
        // the per-banner strength flags the strike lanes' `GetBannerBuffEffect`
        // reads. The C# reads the live global mid-tick; the port snapshots it
        // beside the auras (the same one-tick scene-scan latency). `clone_from`
        // reuses the already-293-bit allocation instead of cloning every tick.
        p.npc_banner_buff.clone_from(&app.scene_metrics.npc_banner_buff);
        // The zone flags (`Player.ZoneSnow`-family) — the torch-luck table's
        // inputs (`Player.cs:18013-18189`), refreshed beside the auras.
        p.zones = app.scene_metrics.zones();
        // c21692 — `Main.SceneMetrics.EchoMonolith` (`SceneMetrics.cs:541-546`):
        // the second granter of `Main.ShouldShowInvisibleBlocksAndWalls`
        // (`Main.cs:59650-59657`) the sun-scorch scan reads; stamped beside
        // the zone snapshot (same one-tick scan latency).
        p.scene_echo_monolith = app.scene_metrics.echo_monolith;
        // `Player.HasGardenGnomeNearby` (`Player.cs:16828-16832`,
        // `UpdateBiomes`): the SceneMetrics tile-567 marker copies into
        // the player's +0.2 luck input (`RecalculateLuck` `:29393-29396`),
        // and a flip raises `luckNeedsSync` (A09-0206; the 134 packet).
        let gnome_nearby = app.scene_metrics.has_garden_gnome;
        if p.luck_state.has_garden_gnome_nearby != gnome_nearby {
            p.luck_needs_sync = true;
            p.luck_state.has_garden_gnome_nearby = gnome_nearby;
        }
        // `LanternNight.LanternsUp` (`LanternNight.cs:17-27`) — the
        // +0.3 lantern-night luck input (`RecalculateLuck` `:29389-29392`):
        // the S1-F-14 scheduler state reads through the same property the
        // C# formula reads. W4-e26.
        p.luck_state.lantern_night = crate::world_events::lanterns_up(&app.world_events);
        // `UpdateEquips`' first-loop inventory scan input (`Player.cs:
        // 12983-12997`): the grid + coin/ammo kinds (the port's halves of
        // the C# inventory[0..58]) — the clover/feather luck family arms
        // from carried items (W4-e26).
        p.carried_kinds.clear();
        p.carried_kinds.extend(
            app.inventory
                .iter()
                .chain(app.equip.coins.iter())
                .chain(app.equip.ammo.iter())
                .filter(|sl| sl.count > 0)
                .map(|sl| sl.kind),
        );
        // W4-d70 DOC-SWEEP: the sun-scorch exposure gates
        // (`Player.cs:28913-28917`) read `ZoneGraveyard` and the Moon Lord's
        // sky dim (`SceneMetrics.cs:299-310`, the closest core 398) live off
        // `scene_metrics`; the old per-tick `Player` mirrors had no reader
        // and were removed.
        // The held torch's style (`inventory[selectedItem].createTile == 4`,
        // `Player.cs:18018-18021`). A05-C0603: `selectedItem == 58` is the
        // cursor stack (`Main.mouseItem`), so read it cursor-aware.
        let held_for_torch = if app.selection.cursor_selected {
            Some(&app.mouse_item)
        } else {
            app.inventory.get(app.selected)
        };
        p.held_torch_style = held_for_torch
            .filter(|slot| slot.count > 0)
            .and_then(|slot| crate::registry::get(slot.kind))
            .filter(|def| {
                def.tile == Some(4) && (def.place_style as usize) < crate::luck::TORCH_ID_COUNT
            })
            .map(|def| def.place_style as u8);
        // W4-f33 — the Torch God trigger's inventory scan
        // (`Player.cs:18167-18177`): ANY inventory slot holding the favor
        // (5043) blocks the event. The C# walks all 59 `inventory` slots
        // (`Player.cs:1560` — the 50-grid + coins + ammo); the port's
        // mouse item (slot 58) joins the scan (the drop-item convention).
        p.has_torch_gods_favor = app
            .inventory
            .iter()
            .chain(app.equip.coins.iter())
            .chain(app.equip.ammo.iter())
            .chain(std::iter::once(&app.mouse_item))
            .any(|slot| slot.count > 0 && slot.kind == crate::torch_god::TORCH_GODS_FAVOR);
        // `Player.statDefense` is derived inside `Player.Update` now
        // (`Player::update`'s reset block: `GrantArmorBenefits`' piece rows +
        // the set bonus + the buff arms, M3-EQUIP-5). Assigning it here used to
        // overwrite the buff and prefix arms the tick had just added, so an
        // Ironskin potion or a Warding accessory changed nothing.
        // The buff bar's removal requests (`Main.TryRemovingBuff`,
        // `Main.cs:44515`'s draw-pass mutation — the draw pushed the slots,
        // the tick applies them): non-debuffs only, the mount's own buff
        // dismounts through `TryDismount`'s gates, the pet/light hide arms
        // read `miscEquips[0..2].buffType`, and `SoundEngine.PlaySound(12)`
        // (`:44527`) is the MenuTick cue. The C# draw runs alive or dead
        // (`DrawInterface_Resources_Buffs` has no dead gate), so the drain
        // sits BEFORE the dead branch — it used to live inside it, which
        // made every living player's cancel requests pile up unapplied.
        {
            let misc_buffs = [
                app.equip
                    .misc_equips
                    .first()
                    .filter(|s| s.count > 0)
                    .and_then(|s| crate::registry::get(s.kind))
                    .map_or(0, |d| d.buff_type),
                app.equip
                    .misc_equips
                    .get(1)
                    .filter(|s| s.count > 0)
                    .and_then(|s| crate::registry::get(s.kind))
                    .map_or(0, |d| d.buff_type),
            ];
            for slot in std::mem::take(&mut app.buff_removals) {
                let bt = p.buffs.buff_type[slot];
                if p.try_removing_buff(&app.world, slot, bt, misc_buffs) {
                    app.audio.play_menu("Menu_Tick");
                }
            }
        }
        // W4-c46 — `Player.difficulty` mirrors the session character
        // (`Main.ActivePlayerFileData.Player.difficulty`'s stand-in, the
        // `active_player_difficulty` seam — the disjoint field read, the
        // player borrow is live): the hardcore `UpdateDead` arm reads it.
        // The sync runs per tick so a draft change lands without a respawn.
        // a4 L1-2 — only a live draft may overwrite the field: a played
        // `.plr` card has no session draft, and its difficulty was hydrated
        // from the file by `hydrate_from_file` (the hardcore ghost arm).
        if let Some(draft) = app.session_draft.as_ref() {
            p.difficulty = draft.difficulty;
        }
        // `Player.Update`'s ghost arm (`Player.cs:24922-24926`): the hardcore
        // ghost flies INSTEAD of `UpdateDead` — the early return precedes the
        // dead branch. `Ghost()` reads the live controls and the world bounds.
        if p.ghost {
            // a13-world-04-7 — `Main.LocalGolfState.Update()` (`Main.cs:17494`)
            // now runs ONCE PER FRAME in `update_world_frame`, above the world
            // stepper (the C# slot: after the pause gate, before
            // `WorldUpdateStepper.ShouldUpdateWorld`), so the ghost/dead/live
            // branches no longer call it (the per-tick calls are gone).
            // `AllowsRespawnTimerSkip`'s ghost refusal (`Player.cs:39345-39348`)
            // reads live in the death-screen draw — the ghost never shows the
            // skip prompt. Clear the cached flag so a stale `true` from the
            // pre-ghost dead tick cannot draw it (`Main.cs:46513-46514`'s gate).
            app.respawn_skip_available = false;
            // a4 p00992 c26605/c26606/c26607 — `Player.cs:24717-24748` and
            // `:24904-24916` run in the `Main.myPlayer` block AHEAD of the
            // `if (ghost) { Ghost(); return; }` early return (`:24922-24926`),
            // so a hardcore ghost still ticks the tank-pet decay, void vault,
            // chat timer, snapping stone / harpy charm / ammo cycler / snake
            // band / sentry backpack, snowball lock + TimerCrit
            // (`myplayer_tail`) and `UpdateMinionTarget()` each tick (the dead
            // arm below runs the same block before `UpdateDead`).
            let mut player_step =
                std::mem::replace(&mut app.player_step, crate::world_sim::step::FixedStepper::new(0.0, 0));
            player_step.tick(dt, |_| {
                p.tank_pet_decay();
                {
                    let holds_vault = app
                        .inventory
                        .iter()
                        .chain(app.equip.coins.iter())
                        .chain(app.equip.ammo.iter())
                        .any(|sl| sl.count > 0 && sl.kind == 4131);
                    p.void_vault_enabled = holds_vault;
                }
                if p.chat_overhead.time_left > 0 {
                    p.chat_overhead.time_left -= 1;
                }
                let was_cooling = p.acc_snapping_stone_cooldown > 0;
                p.update_snapping_stone();
                if was_cooling && p.acc_snapping_stone_cooldown == 0 {
                    // c26610 — `Player.cs:28607-28623`: the recharge cue FIRST
                    // (its case-2 `Next(-6, 7)` pitch draw on `UpdatePlayers`),
                    // then the burst's dust draws.
                    crate::snapping_stone::snapping_stone_recharge_play(
                        p,
                        &mut app.audio,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        Some((&mut app.dust, &spawn_ctx)),
                        &app.world,
                    );
                    // A09-0208 — `BroadcastOrRequestParticleSpawn(<member>Recharge)`
                    // (`Player.cs:28612/28617/28622`): local burst above, then
                    // the `NetParticlesModule` send/broadcast.
                    crate::snapping_stone::net_recharge_broadcast(&app.net, p, app.local_id);
                }
                crate::projectile_harpy_charm::update_harpy_charm_mut(
                    p,
                    &mut app.projectiles,
                    &app.world,
                    &app.npcs,
                    app.local_id as u8,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.audio,
                );
                p.ammo_cycling.tick();
                p.update_snake_band();
                if p.acc_sentry_backpack_grab_cooldown > 0 {
                    p.acc_sentry_backpack_grab_cooldown -= 1;
                }
                let using_or_reusing = app.swing > 0.0
                    || app.reuse_delay > 0.0
                    || p.channel
                    || app.pending_item_reuse;
                myplayer_tail(
                    &mut app.audio,
                    &mut app.rngs,
                    &mut app.dust,
                    &app.world,
                    p,
                    &spawn_ctx,
                    using_or_reusing,
                );
                // A05-0078 — `Player.cs:24808-24840`: the manaHeat ambient
                // dust block sits BEFORE the ghost early return (`:24922-24926`);
                // run it here before `Ghost()` resets `manaHeat = 1f` (`:18694`).
                p.mana_heat_ambient();
                if let Some(b) = p.take_mana_heat_dust() {
                    crate::player_dust2::mana_heat_ambient(
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        &mut app.dust,
                        &spawn_ctx,
                        &app.world,
                        &b,
                    );
                }
                p.update_minion_target(&app.npcs);
                p.ghost_tick(&app.world, raw_input);
                // `Player.Ghost`'s `ResetEffects()` (`Player.cs:6710`) calls
                // `ResetProjectileCaches()` (`:18911`); the ghost branch
                // returns with the caches zeroed — `UpdateProjectileCaches`
                // runs only in the dead branch (`:24930-24931`), never on a
                // ghost tick (A01-0068 / Player.cs:24922-24926).
                p.reset_projectile_caches();
            });
            // A05-C0600 — `Main.cs:17294-17295`: cap the accumulator on the
            // ghost return too (the live branch already calls `cap_backlog`;
            // without it a dt hitch replays 8 fixed steps per frame for many
            // frames, fast-forwarding ghost/chat/snapping-stone timers).
            player_step.cap_backlog();
            app.player_step = player_step;
            return;
        }
        // `Player.Update` -> `UpdateDead` (`Player.cs:17023`): the dead player
        // runs the respawn-timer tick instead of the normal simulation. The
        // boss check reads the live NPC list; the danger-NPC gate reads the
        // `DangerThatPreventsOtherDangers` set + the invasion group.
        let mut torch_identity_push = false;
        if p.dead {
            // `Player.KillMe` -> `PlayDeathSound()` (`Player.cs:39247`): the
            // cue was resolved in `start_death_mp` while `voiceOverride` and
            // the world seeds were intact; play it on the first dead tick,
            // before `UpdateDead` / `clear_dead_tick_flags` zeroes
            // `voice_override`, at `base.position` (`Player.cs:39100` et al.).
            if let Some(cue) = p.take_death_sound() {
                match cue {
                    crate::player::DeathVoice::Killed => {
                        app.audio.play_death_sound(p.x, p.y);
                    }
                    crate::player::DeathVoice::Style(name) => {
                        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                        app.audio.play_voice_style(name, p.x, p.y, 0.0, rng);
                    }
                }
            }
            // `Player.AllowsRespawnTimerSkip`'s two NPC gates (`Player.cs:39343-39370`):
            // a boss hindering the respawn, and any NPC that blocks it
            // (`NearAnyNPCsThatBlockRespawn` — invasion group == invasion_type
            // or a `DangerThatPreventsOtherDangers` member).
            let boss_near = p.boss_hinders(&app.npcs);
            let danger_near =
                p.near_any_npcs_that_block_respawn(&app.npcs, app.world.invasion_type);
            // `Main.snowMoon || Main.pumpkinMoon || DD2Event.Ongoing`
            // (`Player.cs:39365-39368`).
            let moon_event_live =
                app.world.snow_moon || app.world.pumpkin_moon || app.world.dd2_event_ongoing;
            let mut respawn_now = false;
            let mut player_step =
                std::mem::replace(&mut app.player_step, crate::world_sim::step::FixedStepper::new(0.0, 0));
            player_step.tick(dt, |_| {
                // S1-P-i56 — `Player.Update`'s tank-pet decay
                // (`Player.cs:24717-24726`): the C# block sits AHEAD of the
                // dead-player early return (`:24927-24933`), so the dead
                // player's claim decays too — the Guardian's own dead-owner
                // arm clears the summon flag, the 2-tick despawn follows
                // and the claim drops one grace tick later.
            p.tank_pet_decay();
                // a13-world-04-7 — the golf state now updates once per FRAME
                // in `update_world_frame` (above the stepper), so the dead
                // branch no longer needs its own call.
                // `Player.Update`'s pre-dead-branch per-tick block
                // (`Player.cs:24736-24748`) runs on the dead tick too — the
                // C# has it before the `UpdateDead` early return at
                // `:24922-24933`. Ported members: the void-vault refresh, the
                // chat-overhead timer, the snapping-stone/harpy-charm/ammo-
                // cycler/snake-band/sentry-backpack cooldowns, and (at the
                // block's tail, `:24738-24747`) the snowball-launcher lock +
                // `Update_TimerCrit` through `myplayer_tail`.
                {
                    let holds_vault = app
                        .inventory
                        .iter()
                        .chain(app.equip.coins.iter())
                        .chain(app.equip.ammo.iter())
                        .any(|sl| sl.count > 0 && sl.kind == 4131);
                    p.void_vault_enabled = holds_vault;
                }
                if p.chat_overhead.time_left > 0 {
                    p.chat_overhead.time_left -= 1;
                }
                let was_cooling = p.acc_snapping_stone_cooldown > 0;
                p.update_snapping_stone();
                if was_cooling && p.acc_snapping_stone_cooldown == 0 {
                    // c26610 — `Player.cs:28607-28623`: the recharge cue FIRST
                    // (its case-2 `Next(-6, 7)` pitch draw on `UpdatePlayers`),
                    // then the burst's dust draws.
                    crate::snapping_stone::snapping_stone_recharge_play(
                        p,
                        &mut app.audio,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        Some((&mut app.dust, &spawn_ctx)),
                        &app.world,
                    );
                    // A09-0208 — `BroadcastOrRequestParticleSpawn(<member>Recharge)`
                    // (`Player.cs:28612/28617/28622`): local burst above, then
                    // the `NetParticlesModule` send/broadcast.
                    crate::snapping_stone::net_recharge_broadcast(&app.net, p, app.local_id);
                }
                // `Player.cs:24743` — Update_HarpyCharm right after
                // Update_SnappingStone (`:24742`), before Update_AmmoCycler
                // (`:24744`) and Update_SnakeBand (`:24745`).
                crate::projectile_harpy_charm::update_harpy_charm_mut(
                    p,
                    &mut app.projectiles,
                    &app.world,
                    &app.npcs,
                    app.local_id as u8,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.audio,
                );
                p.ammo_cycling.tick();
                p.update_snake_band();
                if p.acc_sentry_backpack_grab_cooldown > 0 {
                    p.acc_sentry_backpack_grab_cooldown -= 1;
                }
                // `Player.cs:24738-24747` - the snowball lock + `Update_TimerCrit`
                // (the dead player runs this block too: it is above the dead
                // early return, `:24927-24929`). `UsingOrReusingItem`
                // (`Player.cs:4055-4065`): itemAnimation/reuseDelay/channel/
                // pendingItemReuse — swing/reuse_delay/pending_item_reuse are
                // the App timers, channel the player's hold latch.
                let using_or_reusing = app.swing > 0.0
                    || app.reuse_delay > 0.0
                    || p.channel
                    || app.pending_item_reuse;
                myplayer_tail(
                    &mut app.audio,
                    &mut app.rngs,
                    &mut app.dust,
                    &app.world,
                    p,
                    &spawn_ctx,
                    using_or_reusing,
                );
                // `Player.cs:24915-24916` — `UpdateBiomes(); UpdateMinionTarget();`
                // run in the `Main.myPlayer` block BEFORE the `dead` early
                // return, so a dead local player still drops a stale minion
                // rest/attack target.
                // A05-0078 — `Player.cs:24808-24840`: the manaHeat ambient
                // dust block sits BEFORE the dead early return (`:24927-24933`);
                // run it here before `UpdateDead()` resets `manaHeat = 1f` (`:17096`).
                p.mana_heat_ambient();
                if let Some(b) = p.take_mana_heat_dust() {
                    crate::player_dust2::mana_heat_ambient(
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        &mut app.dust,
                        &spawn_ctx,
                        &app.world,
                        &b,
                    );
                }
                // `Player.cs:16875-16878`: `UpdateBiomes`' dead arm re-arms
                // the funkytown cooldown on every dead tick.
                p.funkytown_achievement_check_cooldown = 100;
                p.update_minion_target(&app.npcs);
                // `Player.KillMe`: `_localMinionRespawner.CollectMinionsFor(this)`
                // (`Player.cs:39192-39195`, `MinionRespawner.cs:14-26`) — the
                // first dead tick snapshots every active owned projectile whose
                // `MinionSpawnInfo` is an item-use record (`minion_spawn_info`,
                // `Projectile.cs:11081`; the pool still holds them at this
                // point — the minions despawn later on their AI step).
                if p.dead_time == 0 {
                    let my_player = app.local_id as u8;
                    p.minion_respawn_records = app
                        .projectiles
                        .slots()
                        .iter()
                        .filter_map(|q| {
                            if q.active && q.owner == my_player {
                                q.minion_spawn_info
                            } else {
                                None
                            }
                        })
                        .map(|(item_type, item_prefix)| crate::loadout::MinionRecord {
                            item_type: i32::from(item_type),
                            item_prefix: i32::from(item_prefix),
                        })
                        .collect();
                }
                // A01-0046 — `Player.cs:17169-17179`: the dead tick's live
                // input copy + releaseLeft/releaseRight refresh is gated on
                // `!drawingPlayerChat && !editSign && !editChest && !blockInput`
                // — the port's `text_input` fold.
                let live_dead_input = (!text_input).then_some(raw_input);
                respawn_now = p.update_dead_seeded(
                    raw_input.jump,
                    live_dead_input,
                    boss_near,
                    danger_near,
                    moon_event_live,
                    app.world.seeds,
                ) || respawn_now;
                // `Player.UpdateDead`'s tail (`Player.cs:17079`): the dead
                // tick still ramps the sun-scorch counter down (−2/tick,
                // `UpdateSunScorchValues` `:28583-28587` — the dead branch
                // clears the burn flag first). W4-f30. The tick already ran
                // inside `update_dead_seeded`; do not run it twice.
                p.reset_projectile_caches();
                p.update_projectile_caches(&app.projectiles);
            });
            // A05-C0600 — `Main.cs:17294-17295`: same backlog cap on the dead
            // return as the ghost/live branches (no 8x timer replay after a
            // dt hitch while dead).
            player_step.cap_backlog();
            app.player_step = player_step;
            // `Player.UpdateDead` (`Player.cs:17107-17109`, `:17116`): every dead
            // tick clears the local chat/talk latches — `Main.npcChatText = ""`,
            // `Main.npcChatCornerItem = 0` and `SetTalkNPC(-1)` (the port has no
            // corner-item field; `Main.editSign` closes via `p.sign = -1`). The
            // C# runs this inside `whoAmI == Main.myPlayer`, which is the port's
            // single local player (a08-p17-4).
            app.npc_chat_text.clear();
            app.talk_npc = None;
            // `Player.cs:46514` — the death-screen draw reads
            // `AllowsRespawnTimerSkip()` AFTER the tick's `deadTime++`
            // (`:17125`), so the cached flag must mirror the post-increment
            // counter, not the pre-increment read above.
            app.respawn_skip_available =
                p.allows_respawn_timer_skip(boss_near, danger_near, moon_event_live);
            // W4-f33 — the death abort's deferred relight (`KillMe` →
            // `EndOngoingTorchGodEvent`, `Player.cs:38855-38858`): the
            // `start_death` call queued it; the tile loop lands here
            // (zero RNG). The dead player's `update_dead` never reaches
            // `update_luck`, so this is the abort's only drain; the
            // `EndOngoingTorchGodEvent` identity push (`:17825-17828`) is
            // forwarded below, after the player borrow ends (A01-0029).
            torch_identity_push = crate::torch_god::drain_pending(
                p,
                &mut app.world,
                &mut app.projectiles,
                &mut app.items,
                app.local_id as u8,
            );
            if respawn_now {
                // `Player.Spawn`'s bed re-validation (`Player.cs:37571-37575`):
                // a broken bed or an invalid room reverts the spawn to the
                // world spawn (`SpawnX = -1` — the port clears `bed_spawn` and
                // rewrites the spawn fields); `CheckSpawn`'s failure text
                // rides the chat like the C#'s `Main.NewText`.
                if let Some((bx, by)) = app.world.bed_spawn {
                    if !crate::world_sim::editing::check_bed_spawn(
                        &app.world,
                        bx,
                        by,
                        &mut app.chat,
                    ) {
                        app.world.bed_spawn = None;
                        p.spawn_x = app.world.spawn_x as f32 * tr_core::TILE_PX + 8.0
                            - p.width * 0.5;
                        p.spawn_y = app.world.spawn_y as f32 * tr_core::TILE_PX
                            - p.height;
                    }
                }
                // `Player.Spawn`'s position pick (`Player.cs:37969-37982`):
                // `SpawnX >= 0` (bed) first, else the team-spawns seed arm
                // (`Spawn_SetPositionAtTeamSpawn`, `:37975-37978`), else the
                // world spawn. The port's cached `spawn_x/y` already holds the
                // bed/world position; the team arm is now EXCLUSIVE on the seed
                // flag and, on a seed-on team miss, leaves the revive position
                // at the death spot (`Spawn_SetPositionAtTeamSpawn` returns
                // early, `:38347-38352`) instead of falling back to the cached
                // world spawn.
                if app.world.bed_spawn.is_none()
                    && app
                        .world
                        .micro_seeds
                        .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS)
                {
                    match crate::recall_teleport::spawn_set_position_at_team_spawn(app) {
                        Some((px, py)) => {
                            if let Some(revived) = app.player.as_mut() {
                                revived.spawn_x = px;
                                revived.spawn_y = py;
                            }
                        }
                        None => {
                            // Seed on but the team has no anchor: the C# leaves
                            // `position` untouched, so revive where the player
                            // died.
                            if let Some(revived) = app.player.as_mut() {
                                revived.spawn_x = revived.x;
                                revived.spawn_y = revived.y;
                            }
                        }
                    }
                }
                // `Player.cs:17162-17165`: a non-empty cursor stack opens the
                // inventory BEFORE the revive (`Main.playerInventory = true`).
                if app.mouse_item.count > 0 {
                    app.inventory_open = true;
                }
                // `Player.Spawn`'s local-player arm (`Player.cs:37569`):
                // `Main.instantBGTransitionCounter = 10` — the instant-BG
                // window that also forces the waterfall rescan
                // (`Main.cs:63543-63545`, world_sim/liquids.rs reads it).
                app.bg_instant = 10;
                // ONE `revive()` (the old double call re-ran the whole spawn
                // reset; all position fields are now final before it).
                app.player.as_mut().expect("the dead player").revive();
                // `Player.Spawn` (`Player.cs:38050-38053`):
                // `_localMinionRespawner.RestoreMinionsFor(this)` — the
                // death-snapshotted minions respawn through
                // `MinionSpawnFromInventoryItem.TryRespawn`
                // (`MinionRespawner.cs:34-47`, mouse parked at the screen
                // centre — the port's `app.camera` is that world point).
                let minion_records = std::mem::take(
                    &mut app
                        .player
                        .as_mut()
                        .expect("the dead player")
                        .minion_respawn_records,
                );
                if !minion_records.is_empty() {
                    let my_player = app.local_id as u8;
                    let cursor_world = app.camera;
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    crate::loadout::respawn_minions(
                        &minion_records,
                        app.player.as_mut().expect("the dead player"),
                        &app.inventory,
                        &app.world,
                        &mut app.projectiles,
                        my_player,
                        cursor_world,
                        rng,
                    );
                }
                app.respawn_skip_available = false;
                app.respawn_skip_frames = 0;
                // `Player.Spawn` (`Player.cs:37534-37710`) never touches
                // `Main.npc` or the spawn timer: a revive must not wipe the
                // live NPC list.
            }
            // S1-B-4: the camera moved to the draw path
            // (`DoDraw_UpdateCameraPosition`, `Main.cs:64301-64360`) — the
            // player pass no longer moves it (the C#'s update half reads the
            // previous frame's position), so the old lerp-follow is gone and
            // the draw-time snap owns every frame's camera.
            // W4-d80 — `Player.cs:17079`: the dead path's sizzle play/follow
            // (the counter ticked in `update_dead`'s tail).
            // A01-0029 — `EndOngoingTorchGodEvent`'s `netMode == 1`
            // SendData(4) tail (`Player.cs:17825-17828`) from the death abort.
            if torch_identity_push {
                app.send_player_identity_push();
            }
            update_sizzle_audio(app);
            return;
        }
        // A05-0079 — `Player.cs:24934` + `:16881-16888` (`TrySpawningFaelings`)
        // at the live-path head AFTER the ghost/dead early returns: the
        // `ZoneShimmer` rising edge (`_wasInShimmerZone` mirror, `Main.netMode
        // != 1`) spawns the Shimmerfly 677 burst; the latch is stamped every
        // live tick.
        {
            let zone_shimmer = app.scene_metrics.zone_shimmer;
            if !p.was_in_shimmer_zone
                && zone_shimmer
                && crate::bug_net::role_net_mode(&app.net) != 1
            {
                // `NPC.Spawner.SpawnFaelings` (`NPC.cs:5978-6016`): the local
                // player is the zone sender; `GetSpawnArea` reads the held
                // item / scope + the dual-dungeon seed bands (`NPC.cs:938-967`)
                // and `CheckNotSpawningOnScreen` walks every active player slot.
                let player_pos = (p.x, p.y);
                let player_center = p.center();
                let dual = app
                    .world
                    .micro_seeds
                    .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
                let area = crate::spawner::SpawnAreaInputs {
                    selected_item: p.held_item_kind,
                    scope: p.scope,
                    dual_dungeons_seed: dual,
                    zone_overworld_height: app.scene_metrics.zone_overworld_height,
                    zone_sky_height: app.scene_metrics.zone_sky_height,
                };
                let mut screen_players: Vec<crate::spawner::ScreenPlayer> =
                    Vec::with_capacity(1 + app.remote_players.len());
                screen_players.push(crate::spawner::ScreenPlayer {
                    center: player_center,
                    inside_unbreakable_walls: dual && app.scene_metrics.inside_unbreakable_walls,
                });
                let mut ids: Vec<u32> = app.remote_players.keys().copied().collect();
                ids.sort_unstable();
                for pid in ids {
                    let peer = &app.remote_players[&pid];
                    let c = (
                        peer.x + crate::player::WIDTH * 0.5,
                        peer.y + crate::player::HEIGHT * 0.5,
                    );
                    screen_players.push(crate::spawner::ScreenPlayer {
                        center: c,
                        inside_unbreakable_walls: dual
                            && tr_core::scene::inside_unbreakable_walls(
                                &app.world,
                                (c.0 / tr_core::TILE_PX) as i32,
                                (c.1 / tr_core::TILE_PX) as i32,
                            ),
                    });
                }
                let spawned = crate::spawner::spawn_faelings(
                    &app.world,
                    &mut app.npcs,
                    player_pos,
                    area,
                    player_center,
                    &screen_players,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
                if spawned > 0 {
                    app.world_key = None;
                }
            }
            p.was_in_shimmer_zone = zone_shimmer;
        }
        // `AllowsRespawnTimerSkip` is a death-screen gate: alive again, the
        // flag and the prompt's counter clear (`Main.cs:45374-45376`'s else).
        if app.respawn_skip_available {
            app.respawn_skip_available = false;
            app.respawn_skip_frames = 0;
        }
        // c26615/c26616 — the quick-grapple fire moved INTO the tick at its
        // C# slot in `Player.Update` (`Player.cs:27670-27681`, after
        // `HorizontalMovement` `:26873` and `GrabItems` `:27614`, before
        // `Update_NPCCollision` `:27801` / `GrappleMovement` `:27847`):
        // `player.rs::update_with_grapple_pooled` calls `quick_grapple_tick`
        // with the live pool, audio, mouse world aim and owner through the
        // `QuickGrappleInputs` parameter below.
        // c26691/c26692 — `app.control_throw` is set at the top of the live
        // block above, ahead of the hotbar poll and dropItemCheck
        // (`Player.cs:24946` -> `:25271` -> `:25393`).
        // The hook runs as an aiStyle-7 projectile in the pool
        // (`AI_007_GrapplingHooks`, stepped by `update_projectiles`); this is
        // only the bridge to `GrappleMovement`'s pull — the attached hook's
        // center, as the vanilla's `grappling[]`/`grapCount` reader. The
        // multi-hook registration replaces both in the next phase.
        // `AI_007`'s `grappling[]`/`grapCount` (`Projectile.cs:52705`/`:52862`):
        // the attached slots in slot order, handed to `GrappleMovement`.
        // The tuple's third element is the hook's rotated direction — only the
        // Squirrel Hook's steering reads it (`GetGrapplingForces :22803`).
        let (reg, count) = app.projectiles.hook_reg(app.local_id as u8);
        let grapple_for_tick: Vec<(u16, Vec2, f32)> = reg[..count]
            .iter()
            .map(|&i| {
                let pr = &app.projectiles.slots()[i as usize];
                (pr.kind, pr.grapple_center, pr.rot)
            })
            .collect();
        p.grappling_active = !grapple_for_tick.is_empty();
        // `Player.armor`'s kinds snapshot: the update's grant pass reads the
        // effective kinds (`UpdateEquips` reads `GetEffectiveArmor(k)`,
        // `Player.cs:13004`) plus the rolled prefixes for
        // `GrantPrefixBenefits`. Fill the live items FIRST so an air live slot
        // can fall back to a favourited shared loadout item.
        for i in 0..20 {
            // The live items for the `GetEffectiveArmor` share scan
            // (`Player.cs:5690-5710`).
            p.armor_items[i] = app.equip.armor[i];
        }
        // The snapshot now mirrors the live slots: `GetEffectiveArmor` must
        // read an emptied slot as air instead of the stale `equipped` cache
        // (`player.rs` — the kind cache is derived from this snapshot below).
        p.armor_items_live = true;
        for i in 0..20 {
            // `GetEffectiveArmor(k)` (`Player.cs:5687-5707`) supplies a shared
            // loadout item when the live slot is air; the raw `armor[k]` array
            // would drop those set/prefix benefits.
            let effective = p.get_effective_armor(i).0;
            p.equipped[i] = effective.kind;
            p.equipped_prefix[i] = effective.prefix;
        }
        // `:22843-22847` — the Track Hook hands the player to the equipped
        // cart mount (the misc-equip 2) when it is a cart row; the wooden
        // minecart (13) is the default. The C#'s `expertOnly` gate rides the
        // journey/expert flags the port does not carry.
        p.cart_mount = app
            .equip
            .misc_equips
            .get(2)
            .filter(|s| s.count > 0)
            .and_then(|s| crate::mount::mount_type_of_item(s.kind))
            .filter(|m| *m >= 0 && crate::mount::is_cart(*m))
            .unwrap_or(13);
        // `IsVoidVaultEnabled`'s per-tick refresh (`Player.cs:24728-24731`
        // — `useVoidBag`'s scan :23171-23180; the port scans the grid plus
        // the coin/ammo rows the App holds).
        {
            let holds_lens = app
                .inventory
                .iter()
                .chain(app.equip.coins.iter())
                .chain(app.equip.ammo.iter())
                .any(|sl| sl.count > 0 && sl.kind == 4131);
            p.void_vault_enabled = holds_lens;
        }
        // `Player.cs:24554-24557` — the overhead chat timer ticks once per
        // player update, right after the void-vault refresh:
        // `if (chatOverhead.timeLeft > 0) chatOverhead.timeLeft--`.
        if p.chat_overhead.time_left > 0 {
            p.chat_overhead.time_left -= 1;
        }
        // `Player.dye`/`miscDyes`' kinds snapshot — `UpdateDyes`' input
        // through `GetEffectiveDye` (`Player.cs:5742-5764`): an air live slot
        // takes the first shared loadout dye, else the slot itself.
        for i in 0..10 {
            p.dye_items[i] = app.equip.dye[i];
            p.dye_slots[i] = p.get_effective_dye(i).0.kind;
        }
        for i in 0..5 {
            p.misc_dye_slots[i] = app.equip.misc_dyes[i].kind;
        }
        p.swing_aim = app.swing_aim;
        // c26596/c26597 — slot 58 (`selected == 58`) is the cursor stack
        // (`Main.mouseItem`); the held snapshot exposes it for the tick.
        let cursor_selected = app.selection.cursor_selected;
        p.held_item_kind = if cursor_selected {
            app.mouse_item.kind
        } else {
            app.inventory[app.selected].kind
        };
        p.held_item_prefix = if cursor_selected {
            app.mouse_item.prefix
        } else {
            app.inventory[app.selected].prefix
        };
        // `Player.CanUseStressBall`'s other two inputs (`Player.cs:14435-
        // 14446`): `selectedItem` (the `>= inventory.Length - 1` gate) and
        // `releaseUseItem` (`:43239` = the previous tick's `!controlUseItem`,
        // the port's `mine_released`, refreshed by `update_editing` after the
        // tick — the same last-tick value the C# UpdateEquips reads).
        p.selected_slot = if cursor_selected { 58 } else { app.selected };
        p.release_use_item = app.mine_released;
        // `PlayerFrame()`'s held-item inputs (`Player.cs:36143-36146`): the C#
        // reads `inventory[selectedItem]` straight out of the player, the port
        // hands the summary in before the fixed step.
        {
            let held = if app.selection.cursor_selected {
                app.mouse_item
            } else {
                app.inventory[app.selected]
            };
            let kind = held.kind;
            let use_style = crate::item::use_style(kind);
            let hold_style = crate::item::hold_style(kind);
            // F3-8 / a08-w07-2 — `Player.cs:36648-36663`: the swing/pose gate
            // is `itemAnimation > 0` alone; the `type == 0` arm (`:36650`)
            // plays the `useStyle 0/1` rows for an emptied slot, so the kind
            // must not gate it (`apply_item_use_frame_typed`'s `1 | 0` arm).
            let swinging = app.swing > 0.0;
            // `ItemCanBeVisuallyHeld`'s two reachable gates: the 55/56/61
            // mounts hold nothing (`MountID.Sets.DontHoldItems`,
            // `MountID.cs:46`) and the umbrella hold (4) is off while
            // mounted, roped or airborne (`Player.cs:50209-50224`).
            // W4-g10 FINAL: the petting gates are live — holdStyles 4/5/6
            // hide the item while petting (`:50204`/`:50225-50232`).
            // W4-d21 fold 2: `CanVisuallyHoldItem`'s petting refusals
            // (`Player.cs:50204-50207`/`:50225-50232`) — the holdStyle
            // 4/5/6 arms all refuse while petting.
            let mounted_blocks_hold = p.mount.is_active() && matches!(p.mount.kind(), 55 | 56 | 61);
            let petting_blocks_hold = p.petting.is_petting && matches!(hold_style, 4 | 5 | 6);
            // F3-5 — `PlayerDrawLayers.cs:3077-3089` (`flag2 = holdStyle != 0
            // && !pulley`) and `CanVisuallyHoldItem` (`Player.cs:50196-50237`):
            // a rope ticks no held sprite at all, and holdStyle 8 refuses while
            // `spectating < 0` (the normal single-player state; the port's
            // `ghost` is the closest stand-in, not used here).
            // A05-0158 — `CanVisuallyHoldItem` (`Player.cs:50907-50910`): the
            // holdStyle-4 arm also refuses with reversed gravity.
            let can_visually_hold = !p.pulley
                && !mounted_blocks_hold
                && !petting_blocks_hold
                && hold_style != 8
                && (hold_style != 4
                    || (p.vy == 0.0 && !p.mount.is_active() && p.grav_dir != -1.0));
            // The hooks' centroid relative to the body centre
            // (`Player.cs:36497-36503`): the C# averages ONLY the registered
            // attached hooks (`grappling[0..grapCount]`), not every aiStyle-7
            // slot — an in-flight hook does not lean the body. Only the body
            // row leans on it.
            let mut dx = 0.0f32;
            let mut dy = 0.0f32;
            if p.grappling_active {
                let (reg, count) = app.projectiles.hook_reg(app.local_id as u8);
                if count > 0 {
                    for &idx in reg[..count].iter() {
                        let pr = &app.projectiles.slots()[idx as usize];
                        dx += pr.pos.x + pr.w * 0.5;
                        dy += pr.pos.y + pr.h * 0.5;
                    }
                    dx = dx / count as f32 - (p.x + p.width * 0.5);
                    dy = dy / count as f32 - (p.y + p.height * 0.5);
                }
            }
            // `Player.cs:47850-47855`: the shooting styles' `itemRotation` —
            // `atan2(aimY * direction, aimX * direction) - fullRotation`. The
            // port keeps the aim as an angle, so the mirrored `atan2` is the
            // NORMALIZED aim + PI when the player faces left (F3-1).
            let dir = p.facing as f32;
            let item_rotation =
                crate::player::item_rotation_for_aim(app.swing_aim, p.facing, p.full_rotation);
            p.frame_inputs = crate::player::FrameInputs {
                use_style,
                // S1-P-i05: the direction lock's exemption row
                // (`Player.cs:19837`).
                use_turn: crate::registry::get(kind).is_some_and(|d| d.use_turn),
                // `flag6` (`Player.cs:36146`): the hidden/raise-lamp/hold-orb
                // styles keep the locomotion rows.
                use_style_blocks_frames: !matches!(use_style, 10 | 14 | 15),
                item_type: kind as i32,
                hold_style: hold_style as i32,
                can_visually_hold,
                swing_active: swinging,
                swing_remaining: if swinging {
                    app.swing / app.swing_max.max(f32::EPSILON)
                } else {
                    0.0
                },
                swing_anim: app.swing,
                swing_anim_max: app.swing_max,
                use_animation: crate::registry::get(kind).map_or(0, |d| i32::from(d.use_animation)),
                // `itemTimeMax`'s style-13 stand-in (F3-4): the prefix-aware
                // `useTime` in ticks.
                use_time_ticks: super::editing::held_use_time_ticks(held),
                // `Player.cs:47850-47855`: the shooting styles' `itemRotation` —
                // `atan2(aimY * direction, aimX * direction) - fullRotation`.
                // The port keeps the aim as an angle, so the mirrored
                // `atan2` is the NORMALIZED aim + PI when the player faces
                // left (F3-1).
                item_rotation,
                // `num21 = itemRotation * direction` (`Player.cs:36423`).
                aim_relative: item_rotation * dir,
                // c26627 — `!wet || !item.noWet` (`Player.cs:36455`): ItemDef
                // carries `no_wet` (itemdata.rs), so a wet player holding a
                // noWet=false item (holdStyle 1/2) drops the hold row.
                hold_style_dry: !p.wet
                    || crate::registry::get(kind).is_none_or(|d| !d.no_wet),
                // `!happyFunTorchTime || createTile != 4` (`Player.cs:36455`,
                // W4-f33): during the Torch God event a held torch
                // (`createTile == 4`) drops the torch-hold body row. The
                // event flag now exists (`torch_god.happy_fun_torch_time`);
                // `createTile` rides the registry's `tile` field.
                torch_hold_ok: !p.torch_god.happy_fun_torch_time
                    || crate::registry::get(kind).is_none_or(|d| d.tile != Some(4)),
                grapple_dx: dx,
                grapple_dy: dy,
            };
        }
        if cart_pin && !p.cart_mounted {
            p.mount_cart();
        }
        let mut run_pixels = 0.0f32;
        // `FixedStepper::tick` borrows `app.player_step` for the call while
        // the step body needs the whole `App` (the player_dust drains). Move
        // the accumulator out and the player out of `app`; the body borrows
        // the whole `App` beside the local `p`, and both are restored below.
        let mut player_step = std::mem::replace(
            &mut app.player_step,
            crate::world_sim::step::FixedStepper::new(1.0 / 60.0, 8),
        );
        // c26693 — `HandleBeingInChestRange` (`Player.cs:25470`) runs BEFORE
        // the movement block (`:26873`), so the tail range probe must read
        // the pre-movement center (the C# `Center` at `:25470`).
        let pre_move_center = app.player.as_ref().map(|pl| pl.center());
        let mut player_owned = app.player.take().expect("the player borrow");
        let p = &mut player_owned;
        // A01-0029 — the Torch God event's `netMode == 1` SendData(4) identity
        // re-push raised by `torch_god::drain_pending` inside this tick; sent
        // once `app.player` is restored below (`own_player_info` reads the
        // live `happyFunTorchTime`, `NetMessage.cs:185`).
        let mut live_torch_identity_push = false;
        player_step.tick(dt, |_step| {
            // c26681 — this is a full player tick: arm the ItemCheck Revolver
            // block consumed by `update_editing` after the movement closure.
            p.item_check_tick_armed = true;
            // a13-world-04-7 — `Main.LocalGolfState.Update()` (`Main.cs:17494`)
            // runs once per FRAME in `update_world_frame`, above the world
            // stepper; the in-tick call is gone (it ran once per stepped tick).
            // `player.itemAnimation > 0` for the sleeping state — the same
            // gate the swing render uses (`self.swing > 0.0` with a held
            // item, `frame.rs:483`). The sleeping danger gate is the live
            // `world_sim::npcs::any_danger` (`NPC.AnyDanger(quickBossNPCCheck: true)`).
            // c26628/c26629/c26630 — `Player.cs:36648`/`:3847`/`:19950`: the
            // held-use state is the `itemAnimation` timer alone
            // (`app.swing > 0.0`), with no held-stack count gate — an emptied
            // slot mid-swing keeps `itemAnimation > 0` in C# (the `type == 0`
            // arm at `:36650`).
            let item_in_use = app.swing > 0.0;
            // `Player.miscCounter++` (`Player.UpdateMiscCounter`,
            // `Player.cs:29295-29302`): the sandstorm leg pose's 4-tick turn
            // cadence reads it; the counter wraps at 300.
            p.misc_counter += 1;
            if p.misc_counter >= 300 {
                p.misc_counter = 0;
            }
            // W4-f6 wiring — the mount visual-effect inputs: the
            // `timeForVisualEffects` tick counter (the Pixie tail's even-tick
            // gate, `Mount.cs:5147`), `WindForVisuals` + the wind-exposure
            // gate (the Witch Broom trinket sway, `Mount.cs:3568-3572`).
            p.time_for_visuals = app.time_for_visuals;
            p.wind_for_visuals = app.wind.speed_current;
            let (mcx, mcy) = p.center();
            p.wind_in_place = app.wind.in_a_place_with_wind(
                &app.world, (mcx / 16.0) as i32, (mcy / 16.0) as i32, 1, 1,
            );
            // `Player.cs:28162-28176,28233-28236`: `vector7` captures the
            // pre-movement position, `flag34` is false on a mount or while
            // tongued, and `HandleRunning` fires after movement when grounded.
            let run_x0 = p.x;
            let run_eligible = !p.mount.is_active()
                && !(0..crate::buffs::MAX_BUFFS)
                    .any(|i| p.buffs.buff_time[i] > 0 && p.buffs.buff_type[i] == 38);
            // The player stage's named stream (`Main.SwapRandom`, the C#
            // stage swap `Main.cs:17755-17757`): the tick's hurt rolls (the
            // dodge block, the lava `Hurt`) draw from it (S1-A-10).
            // a08-w01-2 — the ammo buff flags derive from the buffs held at
            // the START of `UpdateBuffs` (the C# guard `buffTime <= 0` runs
            // BEFORE the decrement, `Player.cs:9942`/`:9948`), so snapshot the
            // live types before this tick's purge drops the expiry-tick slot.
            let buff_types_at_tick_start = p.buffs.active_types();
            // `Player.cs:19420` — `UpdateManaRegen`'s `flag` reads the LIVE
            // `itemAnimation`/`reuseDelay`; the port's stand-ins are the
            // App's swing/reuse timers (fed before the tick, the
            // `frame_inputs` convention).
            p.mana_regen_item_in_use = app.swing > 0.0 || app.reuse_delay > 0.0;
            // a19-input-profiles-1 — the persisted `"DashControlMode"`
            // (`Main.cs:4461`/`:4804`) is `Settings.DashControl`
            // (`Player.cs:366`); `DoCommonDashHandle` masks both movement-key
            // press edges with it (`Player.cs:21722`/`:21734`/`:21749`), so the
            // app layer mirrors it into the player per tick.
            p.dash_control = app.settings.dash_control;
            // W4-f37 — `Player.Update`'s post-`UpdateEquips` discount
            // refresh (`Player.cs:25817-25820`): `if (Main.npcShop <= 0)
            // discountAvailable = discountEquipped`. `update_with_grapple`
            // below runs the ResetEffects → UpdateEquips chain that arms
            // `discount_equipped` (the 854/3035 rows); the shop-open tick
            // LATCHES the previous value (the vanilla never re-reads it
            // while `npcShop > 0`), the shop-closed tick mirrors the flag.
            // W4-c46 — `Player.itemAnimation > 0` for the `breathCDMax`
            // property and `CheckDrowning`'s reed probe (`Player.cs:3860`/
            // `:23199`): the swing state with a held item, the sleeping
            // gate's `item_in_use` above.
            p.item_animation_active = item_in_use;
            // M2-MOUNT-4 / a08-w08-2 — the Scutlix/Santank auto-fire scan
            // (`Mount.UpdateEffects` case 9/46, `Mount.cs:4879-4947`) is
            // dispatched inside `update_with_grapple_pooled`, right after
            // `update_mount_effects` (`Player.cs:25837-25840` — after
            // `UpdateEquips`/`UpdateLuck` and before the movement block's
            // `AbilityRecovery`): the C# slot. It is NOT called here — this
            // site used to run it before the buffs/equips/luck draws.
            // W4-c39 exec (research/114 §1d): the duplicate luck write here
            // DROPPED — f40's beside-auras/zones placement is canonical (the
            // single write moved up beside `p.zones`).
            // `Settings.HoverControl` (`Player.cs:25463-25467`) — the movement
            // block's Hold gate; Hold is the vanilla default (`:407`) and
            // clears the press latches every tick.
            p.hover_control_hold = app.settings.hover_control == 0;
            // Pre-tick immunity snapshot: `UpdateImmunity` (`Player.cs:18856-
            // 18894`, called at the tick head, `player.rs:13194`) decrements
            // the General window and every positive per-source counter by one.
            // Anything else moving those fields during the tick is a `Hurt`/
            // dodge write; the counters tell the fall/petrify lane (General,
            // early) from the lava lane (late).
            let pre_immune = p.immune;
            let pre_immune_time = p.immune_time;
            let pre_hp = p.hp;
            let pre_lava_cd =
                p.hurt_cooldowns[crate::id_tables::IMMUNITY_LAVA as usize];
            // c2858 — `Player.cs:24717-24748` + `:24916`: the `Main.myPlayer`
            // head/tail (`tankPet` decay, the Snowball Launcher lock,
            // SnappingStone, HarpyCharm, AmmoCycler, SnakeBand, SentryBackpack,
            // TimerCrit) and `UpdateMinionTarget` run BEFORE `ResetEffects`
            // (`:25672`), `UpdateBuffs` (`:25747`), `UpdateEquips` (`:25814`)
            // and the movement block — in the C# they sit above the ghost/dead
            // early returns (`:24922-24933`) and before the whole tick body.
            // `update_with_grapple_pooled` below is that body, so the whole
            // tail runs here, against the PREVIOUS tick's re-granted flags
            // (the C# read point) and on the `UpdatePlayers` stream.
            // `tankPet` first (`:24717-24726`).
            p.tank_pet_decay();
            // W4-e7 lane 23 — `Player.Update_SnappingStone`
            // (`Player.cs:28600-28625`, called at `:24742`):
            // the shared Snapping Stone strike cooldown counts down one per
            // tick. At the zero-crossing the first worn member's recharge
            // cue fires (`:28607-28625`): the sound at MountedCenter + the
            // particle burst's draws, both on the `UpdatePlayers` stream
            // (`Main.cs:18034`). The strike machine (`snapping_stone.rs`)
            // arms the 360-tick cooldown; the ready lights
            // (`player_lights_b::snapping_stone_lights`) read the live value.
            let was_cooling = p.acc_snapping_stone_cooldown > 0;
            p.update_snapping_stone();
            if was_cooling && p.acc_snapping_stone_cooldown == 0 {
                // c26610 — `Player.cs:28607-28623`: the recharge cue FIRST
                // (its case-2 `Next(-6, 7)` pitch draw on `UpdatePlayers`),
                // then the burst's dust draws.
                crate::snapping_stone::snapping_stone_recharge_play(
                    p,
                    &mut app.audio,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    Some((&mut app.dust, &spawn_ctx)),
                    &app.world,
                );
                // A09-0208 — `BroadcastOrRequestParticleSpawn(<member>Recharge)`
                // (`Player.cs:28612/28617/28622`): local burst above, then the
                // `NetParticlesModule` send/broadcast.
                crate::snapping_stone::net_recharge_broadcast(&app.net, p, app.local_id);
            }
            // W4-f20 F7 — `Player.Update_HarpyCharm` (`Player.cs:28651-28662`,
            // called at `:24743` right after Update_SnappingStone): the charm
            // cooldown decrements, then the nearest-arrow charm scan runs
            // (`HarpyCharmEffect` `:28664-28715` → `ApplyHarpyCharm`
            // `Projectile.cs:58762-58799`). The scan itself draws nothing, but
            // a landed charm's `ParticleOrchestrator.Spawn_HarpyCharm` plays its
            // cue through `play_use_sound` (the audible case-2 `Next(-6, 7)`
            // pitch roll, `LegacySoundPlayer.cs:631-633`) and then burns
            // 36 (6166) / 71 (6180, 6181) `Main.rand` values on the
            // `UpdatePlayers` stream (`Projectile.cs:58794-58798`,
            // `ParticleOrchestrator.cs:512`, `:514-561`).
            crate::projectile_harpy_charm::update_harpy_charm_mut(
                p,
                &mut app.projectiles,
                &app.world,
                &app.npcs,
                app.local_id as u8,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                &mut app.audio,
            );
            // `Player.Update_AmmoCycler` (`Player.cs:28635-28641`, called at
            // `:24744` right after Update_HarpyCharm).
            p.ammo_cycling.tick();
            // `Player.Update_SnakeBand` (`Player.cs:28627-28633`, called at
            // `:24745` right after Update_AmmoCycler): the whip-repeat
            // reset cooldown counts down one per tick; at 0 the swing
            // counter returns to −1 (the next whip throw is swing #0).
            p.update_snake_band();
            // `Player.Update_SentryBackpack` (`Player.cs:28643-28649`, called
            // at `:24746` right after Update_SnakeBand): the
            // sentry-backpack grab cooldown counts down one per tick. The
            // pickup gate (`Projectile.CanGetPickedUpBySentryBackpack`,
            // `Projectile.cs:78796`) reads it; `SetAsSelectedSentryBackpackTarget`
            // (`:78809`) re-arms it to 2 on a grab.
            if p.acc_sentry_backpack_grab_cooldown > 0 {
                p.acc_sentry_backpack_grab_cooldown -= 1;
            }
            // `Player.cs:24738-24747` — the snowball-launcher interaction
            // lock (`:24738-24741`) + `Update_TimerCrit` (`:28524-28565`,
            // called at `:24747`), the last members of the `Main.myPlayer`
            // tail. `UsingOrReusingItem` (`:4055-4065`) is the
            // itemAnimation/reuseDelay/channel/pendingItemReuse composite:
            // swing/reuse_delay/pending_item_reuse are the App timers,
            // channel the player's hold latch.
            let using_or_reusing = app.swing > 0.0
                || app.reuse_delay > 0.0
                || p.channel
                || app.pending_item_reuse;
            myplayer_tail(
                    &mut app.audio,
                    &mut app.rngs,
                    &mut app.dust,
                    &app.world,
                    p,
                    &spawn_ctx,
                    using_or_reusing,
                );
            // A05-C0142 — the early visual emitters' C# slots: `UpdateHairDyeDust`
            // (`Player.cs:24771`) -> manaHeat ambient (`:24808-24840`) ->
            // `UpdateTeleportVisuals` (`:24870`) -> `UpdateMinionTarget`
            // (`:24916`), ALL ahead of `ResetEffects` (`:25672`), `UpdateBuffs`
            // (`:25747`), `UpdateEquips` (`:25814`) and movement (`:26873`).
            // `update_with_grapple_pooled` only queues snapshots of these; its
            // `update_equips` already draws the Spore Sac `Main.rand.Next(15)`
            // (`:14871` -> `:42822`), so the queued-dust draws must run HERE on
            // the `UpdatePlayers` stream, not after the tick returns. The
            // in-tick duplicates are dropped without drawing post-tick.
            drain_early_visual_dusts(
                app,
                &spawn_ctx,
                early_hair_dye_snap,
                early_mana_heat_snap,
                early_teleport_snap,
            );
            // S1-P-i27 — `Player.UpdateMinionTarget` (`Player.cs:57753-57782`,
            // called at `:24916` inside the myPlayer block BEFORE the
            // ghost/dead early returns `:24922-24933`):
            // the per-tick minion-target maintenance. The rest target drops
            // past 1000 px (`:57759-57760`), the attack target drops when
            // unchaseable or its HITBOX drifts past 3000 px (`:57763-57765`).
            // (Replaces the old invalidation-only half, which measured
            // centre-to-position instead of hitbox-to-centre; supersedes
            // i56's invalidate call — same halves, one canonical fn.)
            // `Player.cs:24881` — `doorHelper.Update(this)` (the local player's
            // auto door/tall-gate helper, `DoorOpeningHelper.cs:239-250`); it
            // reads `settings.smart_doors` (`ShouldTryOpeningDoors`).
            crate::world_sim::door_helper::update(app, p);
            p.update_minion_target(&app.npcs);
            // A05-C0142 — `Player.UpdateMinionTarget`'s Stardust Guardian ring
            // (`Player.cs:57772-57780`, call at `:24916`) draws its three
            // type-135 `Dust.NewDust` bodies (7 `UpdatePlayers` draws each:
            // six default + the type-135 `Next(-10, 6)`) right here — AFTER
            // the teleport visuals (`:24870`) and BEFORE the tick's
            // `UpdateBuffs`/`UpdateEquips` draws (`update_with_grapple_pooled`).
            if let Some(burst) = p.take_stardust_guardian_dust() {
                crate::player_dust::drain_stardust_guardian_dust(app, burst);
            }
            // `PlayerSleepingHelper.DoesPlayerHaveReasonToActUpInBed`
            // (`PlayerSleepingHelper.cs:47`): `NPC.AnyDanger(quickBossNPCCheck: true)`
            // — the live `world_sim::npcs::any_danger` predicate (countdown,
            // invasion, moon/DD2 events, active boss / DangerThatPreventsOtherDangers
            // NPCs; `AnyActiveBossNPC` is the same roster check, `Main.cs:18233`).
            let danger_near = crate::world_sim::npcs::any_danger(app);
            // `Main.curMusic` (`Main.cs:11379` chain): the Music Box (item 576)
            // recording arm reads it (`Player.cs:15711`). AUDIT-4 c4052.
            p.cur_music = app.music.cur_music;
            // A05-C0606 — `CommandForbiddenStorm` reads the input-block state
            // (`Player.cs:25196-25198`: Center, statMana/manaCost/manaFlower,
            // magicDamage/minionDamage) BEFORE `ResetEffects`/`UpdateEquips`/
            // regen/movement mutate it inside `update_with_grapple_pooled`.
            // Capture that pre-tick snapshot here; the storm executes right
            // after `update_minion_rest_command` with these values.
            let storm_pre = forbidden_storm_pre(p);
            p.update_with_grapple_pooled(
                &mut crate::player::WorldHandle::Mut(&mut app.world),
                input,
                &grapple_for_tick,
                item_in_use,
                danger_near,
                app.rain.is_raining(),
                Some(&app.wind),
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                // W4-g10 FINAL — `UpdatePettingAnimal`'s roster + talk latch;
                // A01-0004 — also mutable for the in-tick Inferno aura scan.
                &mut app.npcs,
                app.talk_npc,
                // `FocusHelper.AllowRain && !Main.mapFullscreen` (the Eyebrella drip).
                app.window_focused && !app.game_paused && !map_open,
                // F5-4 — the live pool: the `UpdateBuffs` accessory arms and
                // `UpdateProjectileCaches` run inside this tick now.
                Some(&mut app.projectiles),
                // F5-A3/F5-7 — the summon keep-alive inventory (buff 216)
                // and the pet/light-pet misc slots (`UpdatePet`/`UpdatePetLight`).
                Some(&app.inventory),
                Some(&app.equip.misc_equips),
                // c26615/c26616 — the App-side QuickGrapple inputs for the
                // in-tick `Player.cs:27670-27681` call site (tick-order slot).
                Some(crate::player::QuickGrappleInputs {
                    audio: &mut app.audio,
                    mouse_world,
                    owner: app.local_id as u8,
                    pending_inventory_actions,
                    mouse_has_football: app.mouse_item.kind == 4743,
                    // c26645 — the coin/ammo rows (C# inventory[50..58]) of the
                    // UpdateEquips 58-slot Football scan.
                    coins_ammo_has_football: app
                        .equip
                        .coins
                        .iter()
                        .chain(app.equip.ammo.iter())
                        .any(|s| s.kind == 4743),
                    // A05-C0141 — the live coin/ammo rows for the in-tick
                    // `UpdateEquips` mechanical-accessory scan.
                    coins: &app.equip.coins,
                    ammo: &app.equip.ammo,
                }),
                // A01-0004 — the Inferno aura scan's App-side seam: the
                // `UpdateBuffs` buff-116 arm (`Player.cs:10287-10311`) runs
                // the ring INSIDE the tick at its C# slot (right after
                // `update_buff_frame`, before the accessory pass /
                // `UpdateEquips` / regen / movement), on this same
                // `UpdatePlayers` stream. The sink's `Audio` rides
                // `QuickGrappleInputs.audio`.
                Some(crate::player::InfernoAuraInputs {
                    metrics: &app.scene_metrics,
                    texts: &mut app.combat_texts,
                    font: app.lookups.combat_text_font.as_ref(),
                    net_mode: crate::bug_net::role_net_mode(&app.net),
                }),
                // `PlayerFrame` (`Player.cs:28499`) is deferred to
                // `update_player_frames` after the ItemCheck port.
                false,
            );
            // AUDIT-4 c4052 — the Music Box (item 576) recording arm
            // (`Player.cs:15711-16072`): write the recorded box back into the
            // live armor slot (`currentItem.SetDefaults(...)`) and play the
            // Item166 cue at Center (the gameplay `Next(-6, 7)` draw already
            // rode the UpdatePlayers stream in-tick; the audio-side
            // GetRandomPitch NextFloat + case-2 slot bookkeeping run here).
            if let Some((slot, item)) = p.take_music_box_armor() {
                app.equip.armor[slot] = item;
            }
            if let Some((style, x, y, pitch_roll)) = p.take_music_box_cue() {
                app.audio.play_npc_item_cue_prepitched(
                    style,
                    x,
                    y,
                    pitch_roll,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // A01-0049 — `Player.ApplyWilsonBeard` (`Player.cs:16081-16095`):
            // write the grown beard (5104 -> 5105 -> 5106, `SetDefaults`) back
            // into the live armor slot and play the Item60 cue at Center (the
            // in-tick `Next(-6, 7)` pitch roll already rode the UpdatePlayers
            // stream; the audio-side prepitched play runs here).
            if let Some((slot, item)) = p.take_beard_armor() {
                app.equip.armor[slot] = item;
            }
            if let Some((x, y, pitch_roll)) = p.take_beard_cue() {
                app.audio.play_npc_item_cue_prepitched(
                    60,
                    x,
                    y,
                    pitch_roll,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // c26619 — `Player.cs:6396-6399`: QuickGrapple's client `51
            // MiscDataSync` `(whoAmI, 2)` right after the UseSound; the host
            // relays it (`MessageBuffer.cs:2570-2579`) and the other clients
            // play Item1 at this player's position. Client-only (`netMode == 1`).
            if p.take_grapple_use_sound() {
                if let crate::app::NetRole::Client(client) = &app.net {
                    client.send(&crate::net::C2s::MiscDataSync(
                        crate::net::MiscDataSync {
                            player_id: app.local_id as u8,
                            kind: 2,
                        },
                    ));
                }
            }
            // `UpdateEquips`' stressBall edge (`Player.cs:13036-13040`):
            // `controlUseItem = false` when `stressBall` changed this tick;
            // the port's `controlUseItem` is `app.mine_down`.
            if p.take_stress_ball_use_clear() {
                app.mine_down = false;
            }
            // A05-0011 — `Player.cs:21278-21392` (`DashMovement` `:26942`): the
            // Solar (dash 3) / mount (dash 6) NPC hits are drained at their
            // movement-block slot below (after the jump chain, before the dash
            // dust), not here.
            // `Mount.CastSuperCartLaser` (`Mount.cs:4860` → `:5268-5300`):
            // `update_mount_effects` queued the Super Cart's 591 volley; the
            // pool + NPC roster + `UpdatePlayers` stream are here.
            if p.take_super_cart_laser() {
                app.projectiles.cast_super_cart_laser(
                    &app.world,
                    &mut app.npcs,
                    p,
                    app.local_id as u8,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // c13273/c13274 / A05-0011 — `Player.DoDeadCellsGroundPoundEffect`
            // (`Player.cs:29015-29051`, called at `:25503`): drained at the
            // `:25503` slot below (after the stoned edge, before Yoraiz0rEye
            // `:25670`/UpdateBuffs `:25747`), not here.
            // Which hurt lane queued the pending reactions this tick:
            // - General/immune armed during the tick (`Pre` vs the head
            //   decrement) = fall/petrify (`Player.cs:25403`/`:25533`/`:25551`),
            //   drained before Yoraiz0rEye (`:25670`);
            // - the Lava counter armed (`:27902`) without a later General hit
            //   stays for the late slot after the movement drains (a dodge's
            //   `SetImmuneTimeForAllTypes` writes every slot; that is the lava
            //   lane's own dodge, not a General hit);
            // - the stoned fall branch (`player.rs:16984-17009`) clears the
            //   General window right after its Hurt, leaving only the hp drop.
            let exp_immune_time = if pre_immune {
                (pre_immune_time - 1).max(0)
            } else {
                pre_immune_time
            };
            let exp_immune = pre_immune && pre_immune_time > 1;
            let lava_armed = p.hurt_cooldowns[crate::id_tables::IMMUNITY_LAVA as usize]
                != (pre_lava_cd - 1).max(0);
            let general_armed =
                p.immune != exp_immune || p.immune_time != exp_immune_time;
            let dodge_all = p.immune_time >= 80
                && p.hurt_cooldowns.iter().all(|&c| c == p.immune_time);
            let hurt_lane_early = if lava_armed {
                general_armed && !dodge_all
            } else {
                general_armed || p.hp < pre_hp
            };
            // c26656 — the full-bar mana burst (`Player.cs:19662-19672`,
            // `UpdateManaRegen` at `:26179`) now drains at its C# slot in the
            // movement-block preamble below: after the UpdateLifeRegen / equip
            // dust lanes and before the step-sound drain. It used to run here,
            // ahead of every earlier emitter (hair-dye `:24771`, mana heat
            // `:24808`, teleport `:24870`, ...). The single live lane is
            // `pending_mana_full`.
            // `Player.cs:10353` — buff 120 (Stinky) writes `talkNPC = -1`
            // (a DIRECT field write: the shop latch is not touched). The
            // inline 120 arm raises `talk_npc_reset`; clear the App latch.
            if p.talk_npc_reset {
                p.talk_npc_reset = false;
                app.talk_npc = None;
            }
            // W4-f37 — the refresh itself (`Player.cs:25817-25820`): only
            // the shop-CLOSED ticks copy `discountEquipped` into the App's
            // `discount_available` mirror; an open shop keeps its latch.
            if app.shop_npc.is_none() {
                app.discount_available = p.discount_equipped;
            }
            // W4-f33 — the Torch God event's deferred writes (the tile
            // snuff/relight, the 949 spawn, the favor drop): the decision
            // + RNG ran inside `update_luck` (the C# call position), the
            // writes land here in the same fixed step (the `pending_*`
            // convention). Zero draws — the field-wise split keeps the
            // closure's `p` borrow apart from the app fields. A01-0029 — the
            // Torch God `netMode == 1` SendData(4) tails (`Player.cs:18182-18185`
            // trigger, `:17967-17970` event end, `:17825-17828`
            // `EndOngoingTorchGodEvent`): the identity re-push itself runs
            // after `app.player` is restored (the player is a local here, so
            // `own_player_info` could not read the live flags mid-tick).
            if crate::torch_god::drain_pending(
                p,
                &mut app.world,
                &mut app.projectiles,
                &mut app.items,
                app.local_id as u8,
            ) {
                live_torch_identity_push = true;
            }
            if run_eligible && p.vy == 0.0 {
                run_pixels += (p.x - run_x0).abs();
            }
            // F4-15 — apply the Flower/Fairy Boots' queued flower tiles
            // (`DoBootsEffect_PlaceFlowersOnTile`, `Player.cs:14190-14268`).
            // The decision + RNG ran in the player tick; the C# writes the
            // free cell, frameY 0, slope 0, non-halfBrick, paint+coating.
            for f in p.pending_flower_placements.drain(..) {
                if let Some(t) = app.world.tile_mut(f.x, f.y) {
                    t.kind = f.kind;
                    t.frame_x = f.frame_x;
                    t.frame_y = 0;
                    t.set_slope(0);
                    t.flags &= !tr_core::tile::FLAG_HALF_BRICK;
                    t.flags |= tr_core::tile::FLAG_ACTIVE;
                    t.set_paint(f.paint);
                    if f.fullbright {
                        t.flags |= tr_core::tile::FLAG_FULLBRIGHT;
                    } else {
                        t.flags &= !tr_core::tile::FLAG_FULLBRIGHT;
                    }
                }
                // `Tile.CopyPaintAndCoating`'s `invisibleBlock` half
                // (`Tile.cs:867-872`) — the echo coating rides `World.extras`.
                app.world.set_invisible_block(f.x, f.y, f.invisible);
            }
            // F5-4/F5-A3 — `update_projectile_caches` (`:25746`), the f12
            // frame wiring / accessory arms AND the summon keep-alive pass all
            // run INSIDE `update_with_grapple_pooled` at the `:25747`
            // UpdateBuffs position (before UpdateEquips and movement). The
            // C# `numMinions = 0` (`:28489`) keeps its later ItemCheck slot,
            // here.
            p.reset_minion_counts();
            {
                // Drain the frame's emote / Hungry-sound requests onto the
                // live seams (`EmoteBubble.MakeLocalPlayerEmote`,
                // `SoundEngine.PlaySound(SoundID.Hungry)`).
                for emote in p.pending_frame_emotes.drain(..) {
                    // `MakeLocalPlayerEmote` (`EmoteBubble.cs:223-237`): netMode
                    // 0 bubbles locally; otherwise message `120` (`C2s::Emoji`,
                    // the host's `120` arm bubbles and fans out the `91`).
                    if let crate::app::NetRole::Client(client) = &app.net {
                        client.send(&crate::net::C2s::Emoji(crate::net::Emoji {
                            player_id: app.local_id as u8,
                            emote_id: emote as u8,
                        }));
                    } else {
                        app.emotes.new_bubble(emote);
                    }
                }
                for _ in 0..p.pending_hungry_sounds {
                    // `Player.cs:12214` — `SoundEngine.PlaySound(SoundID.Hungry)`:
                    // a `CreateTrackable("hungry")` style (SoundId 42, one
                    // variation) → the case-42 tracked pool (`play_tracked_global`,
                    // `LegacySoundPlayer.cs:1387-1392`, no gameplay draw; the
                    // GetRandomPitch NextFloat rides the tracked play). AUDIT-4 c3891.
                    if let Some(style) = crate::tracked_sound::TrackedStyle::by_name("Hungry") {
                        app.audio.play_tracked_global(style);
                    }
                }
                p.pending_hungry_sounds = 0;
                // A01-0004 — the Inferno aura's NPC damage ring
                // (`Player.cs:10287-10311`) no longer drains after the tick: the
                // scan runs inside `update_with_grapple_pooled` right after the
                // `update_buff_frame` 116 arm (the C# `UpdateBuffs` slot).
            }
            // F5-4 - the regen tick (`update_survival`, `Player.cs:26161`/
            // `:26179`) and the accessory/imbue buff arms (`:25747`) now
            // run INSIDE `update_with_grapple_pooled`, before movement.
            // F5-7 — `UpdatePet`/`UpdatePetLight` also run INSIDE the tick
            // (`:25754-25755`); their `UseSound` was queued with the
            // PRE-movement `base.position` the C# samples. Play it now.
            for (style, x, y) in p.pending_pet_sounds.drain(..) {
                app.audio.play_use_sound(
                    style,
                    x,
                    y,
                    0.0,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // W4-c36 — `Player.cs:25748-25753` (`UpdateBuffs`' tail, the
            // myPlayer arm): with neither OnFire (24) nor Poisoned (20)
            // running, the trap-debuff source clears — a trap death only
            // counts while its debuff lingers. The C# has no `hp` term; the
            // port's death latch runs later, but the clear is unconditional
            // (fidelity over the old timing workaround).
            // c26639 — `Player.cs:25750-25753` tests the C# local flags
            // `onFire`/`poisoned` set by the UpdateBuffs arms (`:11790-11793`,
            // `:11811-11814`) AFTER this tick's timer decrement and before the
            // `:25789` purge. The live buff slots have already dropped the
            // expiry-tick 20/24 (`remove_expired_buffs`), so `active_types()`
            // cleared `trap_debuff_source` one tick early; the port's
            // `p.on_fire`/`p.poisoned` carry the C# flag state.
            let burning_or_poisoned = p.on_fire || p.poisoned;
            if !burning_or_poisoned {
                p.trap_debuff_source = false;
            }
            // F5-7 — the old post-move `update_pet_persistence` duplicate is
            // GONE: `update_with_grapple_pooled` runs the ONE
            // `update_pet_grant`/`update_light_pet_grant` pair at the C#
            // `:25754-25755` slot (and unifies the Carrot-603 gate to the
            // retail-CE fold TRUE).
            // DW-3.3/DW-3.4 — the ammo-mastery half of `Player.Update`
            // (`Player.UpdateBuffs` → `UpdateEquips` → … → `Update_AmmoCycler` →
            // `ItemCheck`, `:25747`/`:25814`/`:24744`/`:28498`), which the port
            // splits into its frame order `update_player` → `update_editing`
            // (`frame.rs:285`/`:481`): the flags clear and re-derive from this
            // tick's equipment and buffs, then the cycler's cooldown decrements
            // — both inside the fixed step, BEFORE the shoot path reads them.
            grant_ammo_mastery_with_buffs(
                p,
                &app.equip.armor,
                &app.equip.misc_equips,
                &buff_types_at_tick_start,
            );
            // A05-C0141: the mechanical-accessory half of `UpdateEquips`
            // (`Player.cs:12987`/`:13011`) is granted inside the tick (after
            // `ResetEffects`, before movement) via
            // `grant_mechanical_accs_in_tick`; no post-tick re-scan here.
            // W4-f50 — `UpdateEquips`' Football scan (`Player.cs:12983-13001`):
            // the Football (4743) in any of the 58 inventory slots (or the
            // mouse slot 58) arms `hasFootball`. The hurt arm (`:38607`) reads
            // it; `ResetEffects` clears it (`:18446`) and this re-derives per
            // tick. The port's inventory is the 50-slot hotbar+inventory (the
            // mouse slot is `app.mouse_item`).
            // c26643/c26645 — `Player.cs:12983-13001`: the scan tests the item
            // TYPE only (a type-4743 slot with stack 0 still arms the flag
            // until TurnToAir), over all 58 slots — the 50-grid plus the
            // coin/ammo rows — and the mouse slot (58).
            p.has_football = app
                .inventory
                .iter()
                .chain(app.equip.coins.iter())
                .chain(app.equip.ammo.iter())
                .any(|s| s.kind == 4743)
                || app.mouse_item.kind == 4743;
            // The `UpdateEquips` summon-cap rows (`Player.cs:13189-14038`,
            // `:15421-15431`) — the armor/held half beside the ammo flags.
            grant_summon_caps(p, &app.equip.armor, &app.world);
            // c26648 — `Player.UpdateSunScorch` (`Player.cs:25815`) now runs
            // INSIDE `update_with_grapple_pooled`, right after `update_equips`
            // and before `UpdateLuck`/`UpdateArmorSets`/regen/movement (the C#
            // slot `:25814` → `:25815` → `:25866`). The >=120 burn (immune
            // wipe, OnFire/Cursed/Slow, dismount, wings/rocket strip) therefore
            // lands before the movement and frame passes, the Molten
            // `buffImmune[24]` fold at `apply_armor_set_bonuses` reads the
            // fresh flag (c26650/c26651 — the old restore hack below is gone),
            // and the 33 progression event is queued on
            // `p.pending_progression_events` (drained at the tail below).
            // No post-tick `sun_scorch` call remains here.
            // `Player.cs:25890-25893` — a `maxTurrets` change drives the
            // `UpdateMaxTurrets` sweep (the lowest-`timeLeft` wipable sentry
            // dies while the budget holds); Phase 5's pool method runs it.
            // S1-P-i26: the `DD2Event.Ongoing` read is the world's live flag,
            // not a constant-false stub (the O'A towers persist through
            // the sweep while the event runs).
            if p.max_turrets_old != p.max_turrets {
                app.projectiles.update_max_turrets(
                    p.max_turrets,
                    app.local_id as u8,
                    app.world.dd2_event_ongoing,
                );
                p.max_turrets_old = p.max_turrets;
            }
            // S1-P-i27 — the rest-target command's input edge
            // (`Player.cs:25198-25235`, the down-cardinal double-tap/hold):
            // the Forbidden set bonus aims the rest spot on the down
            // double-tap, the Stardust/Forbidden bonuses clear it on a 60-tick
            // down hold. `Main.ReversedUpDownArmorSetBonuses` (`Main.cs:276`)
            // flips the cardinal to UP (the up half of the same loop, keyDir 1).
            p.update_minion_rest_command(
                &app.world,
                mouse_world,
                input.down,
                input.up,
                reversed_armor_bonuses,
            );
            // A05-C0606 — the C# `KeyDoubleTap` → `CommandForbiddenStorm`
            // runs at this input-block slot (`Player.cs:25196-25198`), with
            // the pre-tick center/mana snapshot and BEFORE the later post-tick
            // RNG drains (`:25405`+); it used to sit at the very tail after
            // movement/regen and every drain.
            if p.forbidden_storm_request {
                p.forbidden_storm_request = false;
                run_forbidden_storm(app, p, &storm_pre);
            }
            // c26656 — the pressure-track trip (`Player.cs:28447-28450` +
            // `Minecart.HitTrackSwitch`) now drains at its C# slot near the
            // pass tail: before the `FloorVisuals` (`:28481`) drain, after the
            // splash block.
            // A05-0011 — the wheel-spark drain (`Minecart.WheelSparks` →
            // `DelegateMethods.Minecart.Sparks`, `Player.cs:19990`/`:20048`...)
            // now drains at its `HorizontalMovement` C# slot below: after the
            // cart-sound drain and before the fart-cloud / step-sound drains.
            // c26652 — the minecart cues (`take_cart_sounds`, rolling Item55 /
            // landing Item53 / bumper Item56 / Meowcart) and the fart carts'
            // `SpawnFartCloud` (`take_fart_clouds`) now drain at their
            // movement-block slot below: after the regen/full-mana lanes and
            // ahead of the step-sound drain (`HorizontalMovement` `:26873`,
            // `:19983` Item55 < `:20103` step sound).
            // c26652 — the Santank ability cues now drain at the
            // `Mount.UpdateEffects` slot (`Player.cs:25837-25840`, before the
            // Solar burst below).
            // c26653 — `Player.StickyMovement`'s cobweb kill (`:23118`) and the
            // type-153 puffs now drain at their C# slot (`:27848`, after the
            // touch pass / `drain_hurt_tail!` and before `take_drown_sound()`).
            // A05-0011 — `Player.CheckIceBreak` / `CheckCrackedBrickBreak`
            // (`Player.cs:28231-28238`) `WorldGen.KillTile` cells now drain at
            // their C# slot near the pass tail: after the splash sound and
            // before the switch-trip drain (same `UpdatePlayers` stream).
            // The sandstorm dust lane is `player_dust::dj_sandstorm`
            // (`double_jump_visuals` -> `pending_double_jump_dust`, drained
            // above); the old `take_sandstorm_jump` queue never fired and was
            // removed with its producer (a08-p38-3).

            // W4-f50 — the Solar Flare shield-grant dust burst (`Player.cs:
            // 16387-16395`): 16 dust-6 particles at the player's box, each
            // `noGravity`, scale 1.7, fadeIn 0.5, velocity ×5. The set-bonus
            // machine queued the flag; the dust pool lives on the App, so the
            // drain spawns them on the `UpdatePlayers` stream (the
            // `pending_sticky_dust` convention). The `NewDust` alpha is 100,
            // scale 1 (the post-arm overrides it to 1.7).

            // W4-e1 — the Player.cs dust sites' SECOND batch (the ledger
            // docs/research/64-dust-sites-player-2.md, the 3-way reconcile
            // docs/research/141-player-dust-reconcile.md). Each snapshot was
            // taken at the C# read moment inside the tick; the pure emitters
            // replay on the `UpdatePlayers` stream in C# EXECUTION order
            // (not line order), using the SAME disjoint-field borrow pattern
            // as the sticky drain above (`app.dust` / `app.rngs` /
            // `&spawn_ctx` / `&app.world` while `p` is live).
            //
            // A05-C0142 — the early lanes (hair-dye `:24771` -> manaHeat
            // `:24808` -> teleport visuals `:24870` -> Stardust Guardian
            // `:24916`) already drained at their C# slots BEFORE
            // `update_with_grapple_pooled` (see the pre-tick closure block
            // above), so they precede the tick's RNG draws (`UpdateEquips`'
            // Spore Sac `:14871`/`:42822` and the rest). Here only the
            // in-tick snapshots that tick queued are dropped WITHOUT drawing
            // (the `teleport_time` countdown stays in-tick). What remains in
            // this post-tick block is the later execution order: eye `:25670`
            // -> UpdateEquips' glass-slipper `:14481` (`:25814`) ->
            // UpdateArmorSets' Solar burst `:16488` (`:25866`) -> regen
            // sparkle/crimson `:19379/:19402` (`:26161`) -> full-mana `:19667`
            // (`:26179`) -> movement (step sound -> fast-run -> Lawn Mower
            // `:20309` (`:19884`, the HorizontalMovement tail) -> jump
            // sound/burst -> dash -> wall `:21770-22006` -> DoubleJumpVisuals
            // `:22057-22187`, `:26873-26952`) -> CheckDrowning bubble
            // `:23362-23883` (`:27849`) -> splash dust-then-sound (`:27977-28041`) ->
            // FloorVisuals `:23966` (`:28481`). The stoned burst / Vortex
            // rings / wall / double-jump / drown / splash / floor drains are
            // f3's (the e1b-141 keep-one, research/141+378) at their slots
            // below.
            let _ = p.take_hair_dye_dust();
            let _ = p.take_mana_heat_dust();
            let _ = p.take_teleport_visuals_dust();
            // audit-4 c26672/c26673 — `QuickMount`'s no-space tink +
            // `DoFailedDismountDust` (`Player.cs:25068` → `:6042-6043`, inside
            // the input block before `selectedItemState.Update`/the stoned
            // edge and the fall/petrify Hurt): the case-0 Dig draws
            // (`Next(3)` variation + `Next(-10, 11)` pitch) and the failed-
            // dismount dust burst (`FailedNoSpaceCount * 20`) land on
            // `UpdatePlayers` right here — after hair-dye/mana-heat/teleport
            // visuals (`:24771`/`:24808`/`:24870`) and before the fall/petrify
            // hurt lane (`:25533`) and the stoned transition (`:25405`).
            if let Some((sx, sy)) = p.take_no_space_sound() {
                app.audio.play_no_space_sound(
                    sx,
                    sy,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            let failed_dismount = p.take_failed_dismount_dust();
            if !failed_dismount.is_empty() {
                crate::mount_dust::drain_mount_dust(
                    failed_dismount,
                    &app.player_name,
                    p,
                    &mut app.gore,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    app.disco,
                );
            }
            // W4-g11 / A05-0011 — `Player.Teleport` effect pair
            // (`Player.cs:37791`/`:37836`): `QuickMount` (`:25068`) can queue it
            // (the Shellphone fallback / no-space teleport); its RNG-consuming
            // Entry -> style-8 cue -> Exit effects run HERE at the QuickMount
            // C# slot (after the no-space sound/dismount drains, before the
            // stoned transition `:25405` / fall-petrify hurt and
            // ResetEffects/UpdateBuffs/UpdateEquips/regen/movement) instead of
            // at the tick tail. The RNG-free tail (pressure plates, move
            // replay, camera transition, grants) rides the post-step drain.
            if let Some((ox, oy, nx, ny, style, e2, ei, mult)) = p.take_teleport_effect() {
                let req = crate::main_dust::PlayerTeleportReq {
                    old_x: ox,
                    old_y: oy,
                    new_x: nx,
                    new_y: ny,
                    style,
                    extra_info2: e2,
                    extra_info: ei,
                    mult,
                    key: crate::app::RngKey::UpdatePlayers,
                };
                crate::main_dust::player_teleport_effects(
                    app,
                    &req,
                    p.width as i32,
                    p.height as i32,
                );
                teleport_effect_req = Some(req);
            }
            // `drain_hurt_tail!` replays the queued `Player.Hurt` draws in the
            // source's statement order: dodge gores (`:38435-38508`, the dodge
            // early return) -> football/golf (`:38607-38632`) -> magicCuffs
            // ManaEffect (`:38654`) -> Solar Flare 608 (`:38658-38674`) -> hurt
            // combat text (`:38738`) -> retaliate (`:38769`) -> hurt sound
            // (`:38904`) -> hit dust (`:38906-38931`) -> death cue (`:39247`).
            // Defined here so the
            // fall/petrify lane (`:25403`/`:25533`/`:25551`, before
            // Yoraiz0rEye `:25670`) and the late touch/lava lane (`:27807`/
            // `:27902`, after the movement drains) both drain it.
            // The fall/petrify Hurt draws run before Yoraiz0rEye
            // (`Player.cs:25533`/`:25551` vs `:25670`).
            if hurt_lane_early {
                drain_hurt_tail!(app, p, spawn_ctx, npc_buff_drain);
            }
            // W4-e10 — the petrification transition (`Player.cs:25398-25414`):
            // the `stoned != lastStoned` edge runs right after
            // `selectedItemState.Update()` (`:25397`) and before `Yoraiz0rEye`
            // (`:25670`). The petrify Hurt (`:25403`) drained through the early
            // hurt tail above; the case-0 Dig play at the top-left (the
            // `Next(3)` variation + the `Next(-10, 11)` pitch after the gate),
            // then 20 type-1 dust — each `NewDust`'s six internals, then the
            // `Next(2)` noGravity roll. All on `UpdatePlayers`.
            if let Some(b) = p.take_stoned_transition() {
                app.audio.play_no_space_sound(
                    b.x,
                    b.y,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
                // W4-e10 / c13832: one implementation — the live tick calls
                // `player_dust::drain_stoned_dust` (no inline duplicate).
                // c26658: the PRE-movement snapshot from the C# edge slot.
                crate::player_dust::drain_stoned_dust(app, b);
            }
            // A05-0011 — `Player.DoDeadCellsGroundPoundEffect`
            // (`Player.cs:29015-29051`, called at `:25503`): the particle
            // request first (`DeadCellsDownDashExplosion`), then the 30-dmg
            // knockback 10/20 sweep over the active hostile NPCs within
            // 128 px (176 px + crit when `32 * downDashTime > 300`). C# slot:
            // after the stoned edge (`:25405`) and before `Yoraiz0rEye`
            // (`:25670`) and `UpdateBuffs` (`:25747`).
            if let Some(gp) = p.take_ground_pound() {
                let settings = crate::orchestrator_dust::OrchestraSettings {
                    position: gp.position,
                    movement: gp.movement,
                    info: gp.info,
                    invoker: app.local_id as u8,
                };
                let disco = app.disco;
                {
                    let players = [Some(&*p)];
                    crate::orchestrator_dust::spawn_orchestra(
                        crate::orch_dispatch::d54_kind::DEAD_CELLS_DOWN_DASH_EXPLOSION,
                        &settings,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        disco,
                        &mut app.dust,
                        &mut app.gore,
                        &spawn_ctx,
                        &app.world,
                        &players[..],
                        app.settings.flashy_effects_world,
                        app.scene_state.shimmer_alpha,
                        Some(&mut app.audio),
                    );
                }
                // A09-0208 — `RequestParticleSpawn(clientOnly: false,
                // DeadCellsDownDashExplosion, ...)` (`Player.cs:29032-29036`)
                // ships `NetParticlesModule` after the local spawn.
                app.net_send_particle(
                    crate::orch_dispatch::d54_kind::DEAD_CELLS_DOWN_DASH_EXPLOSION,
                    &settings,
                );
                let owner = app.local_id as u8;
                for idx in 0..app.npcs.len() {
                    let (dir, dmg, banner) = {
                        let n = &app.npcs[idx];
                        if n.hp <= 0 || n.friendly || n.dont_take_damage {
                            continue;
                        }
                        // `CanNPCBeHitByPlayerOrPlayerProjectile(nPC)` (no
                        // projectile): the critter shield (`:20665-20670`), with
                        // the hostile-critter exemption — A05-0080.
                        if critter_shield_blocks(n, gp.critter_shield) {
                            continue;
                        }
                        // `Vector2 vector = nPC.Center - Center;
                        // if (!(vector.Length() > num))` (`:29043-29044`).
                        let (nw, nh) = n.size();
                        let v = Vec2::new(
                            n.x + nw * 0.5 - gp.center.x,
                            n.y + nh * 0.5 - gp.center.y,
                        );
                        if v.length() > gp.radius {
                            continue;
                        }
                        // `ApplyDamageToNPC` banner arm (`Player.cs:20584-20587`):
                        // `damage = (int)(damage * effect.DamageDealt.Sample(Main.Difficulty))`.
                        let mut dmg = 30;
                        let net_id = crate::banners::npc_banner_net_id(n);
                        let banner = tr_core::bestiary::npc_to_banner(net_id);
                        if banner > 0
                            && p.npc_banner_buff
                                .get(banner as usize)
                                .copied()
                                .unwrap_or(false)
                        {
                            let (dealt, _) = tr_core::bestiary::banner_effect(banner, expert_now);
                            dmg = (dmg as f32 * dealt) as i32;
                        }
                        // A02-0020 / `Player.cs:20588-20592` + `NPC.cs:82222`:
                        // the armour-pen/defence fold runs after the OnHit
                        // procs (`ApplyDamageToNPC` order) — see below.
                        // `int num2 = (vector.X > 0f) ? 1 : (-1)` (`:29046`).
                        (if v.x > 0.0 { 1 } else { -1 }, dmg, banner)
                    };
                    // A05-C0601 / `Player.cs:20588`: `ApplyDamageToNPC` runs
                    // `OnHit(npc.Center.X, npc.Center.Y, npc)` between the
                    // banner fold and the armour-pen add — the ground-pound
                    // lane used to call the strike core directly.
                    on_hit_npc(app, p, idx);
                    // A02-0020 / `Player.cs:20588-20592` + `NPC.cs:82222`:
                    // armor penetration then the defence/crit fold
                    // (`ApplyDamageToNPC(nPC, 30, knockback, num2, crit, ...)`).
                    let dmg = apply_damage_to_npc_fold(p, &app.npcs[idx], dmg, gp.crit);
                    // `ApplyDamageToNPC(nPC, 30, knockback, num2, crit, null, 5465)`
                    // (`:29047`): the strike core (already folded above).
                    crate::npc::Npc::strike_projectile_with_hit_direction(
                        &mut app.npcs,
                        idx,
                        dmg,
                        gp.knockback,
                        gp.crit,
                        Some(owner),
                        expert_now,
                        dir,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    // A05-C0601 / `Player.cs:20597-20605`: `lastCreatureHit`
                    // mirrors the victim's banner id when `>= 0`.
                    if banner >= 0 {
                        p.last_creature_hit = banner;
                    }
                }
            }
            if let Some(b) = p.take_yoraiz_eye_dust() {
                crate::player_dust2::yoraiz_eye_trail(
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    &b,
                );
            }
            // A01-0004 — the Inferno aura's NPC damage ring
            // (`Player.cs:10287-10339`) no longer drains here: the scan runs
            // INSIDE the player tick at its C# `UpdateBuffs` slot (the buff
            // 116 arm, right after `update_buff_frame` and before the
            // accessory pass / `UpdateEquips` / regen / movement) in
            // `player.rs::update_with_grapple_pooled`.
            // c26660 — `Player.DoEyebrellaRainEffect` runs inside `UpdateEquips`
            // (`Player.cs:13171`, BEFORE `ApplyEquipFunctional`'s glass-slipper
            // dust `:14481`, the Solar burst `:16488` and `UpdateLifeRegen`
            // `:26161`): the queued drip spawns here through `Rain.NewRainForced`
            // (`Rain.cs:138-167`) with the live `windSpeedCurrent * 3, 9`
            // velocity; the scale + frame draws ride the `UpdatePlayers`
            // stream (`Main.rand` inside `Player.Update`), not Rain's private
            // stream.
            if let Some(pos) = p.take_eyebrella_rain() {
                let drip_inputs = crate::rain::RainInputs {
                    camera: app.camera,
                    screen: Vec2::new(scr_w as f32, scr_h as f32),
                    zoom: app.zoom,
                    day_rate: 1,
                    wind_speed_current: app.wind.speed_current,
                    player_velocity: Vec2::ZERO,
                    shimmer_alpha: 0.0,
                    atmo: 1.0,
                    snow_tile_count: 0,
                    skyblock_low_tiles: app.world.skyblock_low_tiles,
                    zone_rain: true,
                    water_style: app.water_style() as u32,
                    any_danger: false,
                    gfx_quality: app.gfx_quality.quality,
                    remix_world: false,
                    game_menu: false,
                    is_host_netmode2: false,
                };
                let vel = Vec2::new(app.wind.speed_current * 3.0, 9.0);
                app.rain.new_rain_forced(
                    &drip_inputs,
                    pos,
                    vel,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // c26655 — the Flame Waker Boots' / Hellfire Treads' walking
            // flames (`Player.DoBootsEffect_PlaceFlamesOnTile`, `Player.cs:
            // 14168-14186`, spawned inside `UpdateEquips` `:25814` — after the
            // hair-dye/mana-heat/teleport/eye emitters and beside the
            // UpdateEquips lanes): the equip pass queued the gated tile
            // positions; the FlameWaders orchestra emitter rolls here on the
            // SAME `UpdatePlayers` stream (movement zero, invoker = the local
            // player).
            for (fx, fy) in p.take_flame_waders() {
                let settings = crate::orchestrator_dust::OrchestraSettings {
                    position: Vec2::new(fx, fy),
                    movement: Vec2::ZERO,
                    info: 0,
                    invoker: app.local_id as u8,
                };
                crate::orchestrator_dust::flame_waders(
                    &settings,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                );
            }
            for b in p.take_glass_slipper_dust() {
                crate::player_dust2::glass_slipper_sparkles(
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    &b,
                );
            }
            // A01-0053 — `ShimmerUnstuckHelper.Update` (`ShimmerUnstuckHelper.cs:
            // 37-43`): the zero-time `ShimmerTownNPC` broadcast at `player.Bottom`
            // (`BroadcastOrRequestParticleSpawn`): `Spawn_ShimmerTownNPC`
            // (`ParticleOrchestrator.cs:2263-2324`) = 20 sparkle draws + 20
            // type-308 dust + the Item29 play, on the `UpdatePlayers` stream.
            // C# slot `Player.cs:25827` (after `UpdateLuck`, before
            // `mount.UpdateEffects` `:25837` → the ability cues below).
            if let Some(pos) = p.pending_shimmer_unstuck.take() {
                crate::orch_dust_town::shimmer_town_npc(
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    pos,
                    Some(&mut app.audio),
                );
                // A09-0208 — `BroadcastOrRequestParticleSpawn(ShimmerTownNPC)`
                // (`ShimmerUnstuckHelper.cs:39`, `Player.cs:29111-29127`): the
                // local burst just ran; send/broadcast the `NetParticlesModule`.
                let settings = crate::orchestrator_dust::OrchestraSettings {
                    position: pos,
                    movement: Vec2::ZERO,
                    info: 0,
                    invoker: app.local_id as u8,
                };
                app.net_send_particle(
                    crate::orch_dispatch::d54_kind::SHIMMER_TOWN_NPC,
                    &settings,
                );
            }
            // c26652 — the Santank ability cues (`Mount.cs:3313` Item89 gift /
            // `:3327` Item11 missile, volumeScale 0.2) play inside
            // `Mount.UpdateEffects` (`Player.cs:25837-25840`) — after the
            // UpdateEquips lanes and before UpdateArmorSets' Solar burst
            // (`:25866`). The int overload (`SoundEngine.cs:102`) — NO
            // GetRandomPitch draw, the ONE case-2 `Next(-6, 7)` pitch roll
            // rides the `UpdatePlayers` stream after the attenuation gate. The
            // facade truncates the positions.
            for (style, x, y) in p.take_ability_sounds() {
                app.audio.play_mount_ability_sound(
                    style,
                    x,
                    y,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // c13360 — `Mount.UpdateEffects`' dust arms (`Player.cs:25839`,
            // BEFORE `UpdateArmorSets`' Solar burst `:25866` → `:16488`):
            // drain the UpdateEffects-phase requests (gem carts 25-31, broom
            // 23, drill 11, lava cart 22, steam/exhaust/confetti 36/32/34,
            // pixie 61) here, ahead of the Solar 16-dust burst, on the same
            // `UpdatePlayers` stream — the late tick-prefix slot below now
            // carries only the SetMount/Dismount/Frame-phase requests.
            let mount_effect_dust = p.take_mount_effect_dust();
            if !mount_effect_dust.is_empty() {
                crate::mount_dust::drain_mount_dust(
                    mount_effect_dust,
                    &app.player_name,
                    p,
                    &mut app.gore,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    app.disco,
                );
            }
            if let Some(b) = p.take_solar_burst_dust() {
                crate::player_dust2::solar_shield_burst(
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    &b,
                );
            }
            // W4-f3 — the Vortex-stealth transition ring (`Player.cs:26054-
            // 26076`): the stealth machine's `flag11` tick queues the centre;
            // the drain replays the two Next(2) gates + the RotatedByRandom
            // spins + the type-229/240 chains. C# draws these rings after
            // UpdateArmorSets (`:25866`) and BEFORE UpdateLifeRegen (`:26161`)
            // / UpdateManaRegen (`:26179`), i.e. ahead of the regen-produced
            // shiny/crimson dust below.
            if let Some(burst) = p.take_vortex_stealth_dust() {
                crate::player_dust::drain_vortex_stealth(app, burst);
            }
            // audit-4 c26666/c26667/c26668 — `TryToPoop` runs at the TOP of
            // `UpdateLifeRegen` (`Player.cs:19341-19344`), BEFORE the
            // shiny-stone sparkle gate (`:19377-19389`) and the crimson-chunk
            // dust (`:19400-19411`). The 5395 Poop Block drop at the player's
            // MountedCenter: `RequestNewItem`'s default velocity draws
            // (`Item.cs:41941-41942`: Next(-30,31)*0.1, Next(-40,-15)*0.1)
            // ride the `UpdatePlayers` stream here, then
            // `GrabDelayForAllPlayers`' 100-tick delay. a08-l01-2 — the C#
            // also spawns the `ParticleOrchestraType.Digestion` burst at
            // `MountedCenter` with `MovementVector = new Vector2(-direction, 0)`
            // (`Player.cs:19034-19038`) immediately BEFORE the
            // `RequestNewItem` (`:19039`), so its `Spawn_Digestion` draws
            // (`Next(4)` + the type-216 puffs + `Next(30)` + the gore arm)
            // land on `RngKey::UpdatePlayers` ahead of the two item-velocity
            // draws (and ahead of the regen dusts below).
            if let Some((stack, mcx, mcy)) = p.take_poop() {
                if let Some(movement) = p.pending_digestion.take() {
                    let ctx = app.spawn_ctx();
                    crate::orch_dust_town::digestion(
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        &mut app.dust,
                        &ctx,
                        &app.world,
                        Vec2::new(mcx, mcy),
                        movement.x,
                        Some(&mut app.audio),
                        Some(&mut app.gore),
                    );
                    // A09-0208 — `RequestParticleSpawn(clientOnly: false,
                    // Digestion, ...)` (`Player.cs:19034-19038`) sends
                    // `NetParticlesModule` (invoker = Main.myPlayer = local slot).
                    let settings = crate::orchestrator_dust::OrchestraSettings {
                        position: Vec2::new(mcx, mcy),
                        movement: Vec2::new(movement.x, 0.0),
                        info: 0,
                        invoker: app.local_id as u8,
                    };
                    app.net_send_particle(crate::orch_dispatch::d54_kind::DIGESTION, &settings);
                }
                let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                let vx = rng.next_range(-30, 31) as f32 * 0.1;
                let vy = rng.next_range(-40, -15) as f32 * 0.1;
                let mut drop = crate::item::ItemDrop::new(
                    5395,
                    stack.max(1) as u32,
                    0, // prefix: 0 — no draw
                    mcx - crate::item::SIZE * 0.5,
                    mcy - crate::item::SIZE * 0.5,
                    vx,
                    vy,
                    0.0,
                );
                drop.apply_grab_delay(crate::item::GRAB_DELAY_ALL);
                app.items.push(drop);
            }
            if let Some(b) = p.take_shiny_sparkle_dust() {
                crate::player_dust2::shiny_stone_sparkle(
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    &b,
                );
            }
            if let Some(b) = p.take_crimson_heal_dust() {
                crate::player_dust2::crimson_heal_bursts(
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    &b,
                );
            }
            // W4-e4's duplicate mount-dust channel (the first-generation
            // `MountState::MountDustRequest` set) was removed in wave 7
            // (c0648 B6): its producer `queue_mount_effect_dust_w4_e4` was
            // dead, so the live path is the W4-f6 `take_mount_dust` drain
            // below. Nothing queues `MountState::take_mount_dust` any more.
            // `Player.HealEffect` (`Player.cs:4511-4518`): every `heal()`
            // caller queues its RAW amount; the C# spawns the green HealLife
            // text at the heal moment. The heart pickup drains its own copy
            // synchronously (`world_sim/items.rs`); this per-tick pass is the
            // lane every other caller needs — without it the aiStyle-42 heal
            // orb (`projectile.rs::ai_heal_orb` → `p.heal`) never printed its
            // text (a08-p14-5).
            // c26661-63: HealEffect fires on EVERY Heal call — drain the whole
            // FIFO queue in call order (never drop an earlier heal).
            while let Some(amount) = p.take_heal_effect() {
                let text = amount.to_string();
                let size = match app.lookups.combat_text_font.as_ref() {
                    Some(f) => crate::ui::text::font_text_size(f, &text),
                    None => [text.chars().count() as f32 * 8.0, 10.0],
                };
                // c26664/c26665 — `Player.cs:4513` builds an INT `Rectangle`
                // from `(int)position.X/Y`: truncate before the Rect.
                let location = crate::combat_text::Rect {
                    x: (p.x as i32) as f32,
                    y: (p.y as i32) as f32,
                    width: p.width,
                    height: p.height,
                };
                crate::combat_text::spawn_amount(
                    &mut app.combat_texts,
                    location,
                    crate::combat_text::HEAL_LIFE,
                    amount,
                    false,
                    false,
                    size,
                    1.0,
                    crate::bug_net::role_net_mode(&app.net),
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // c12963 — `Player.cs:26162-26176`: the Chlorophyte Spore cloud
            // request (`boost` slot between UpdateLifeRegen `:26161` and
            // UpdateManaRegen `:26179`) is snapshotted in `update_survival_regen`.
            // audit-4 c13462 — the roll itself (`Next(60)`, then the two
            // `NextVector2FromRectangle` floats on a hit) runs here, AFTER the
            // shiny (`:19377`) and crimson (`:19400-19411`) draws of
            // UpdateLifeRegen, as in the C#. `Spawn_Chlorophyte` is RNG-free
            // and adds a randomized-frame particle to
            // `ParticleSystem_World_OverPlayers` — the documented
            // particle-renderer skip (research/15), so the position is dropped.
            p.roll_pending_spore_cloud(app.rngs.stream(crate::app::RngKey::UpdatePlayers));
            // c26656 — `UpdateManaRegen` (`Player.cs:26179` → `:19664-19670`):
            // the full-bar mana trigger — the unpositioned case-25 chime (no
            // draws), then 5 type-45 dust over the player's box (alpha 255,
            // `default` colour, the `Next(20, 26) * 0.1` scale argument BEFORE
            // each `NewDust`'s internals, noLight + noGravity, velocity
            // halved), all on `UpdatePlayers` (`Main.cs:18034`). C# order:
            // UpdateLifeRegen (`:26161`) → UpdateManaRegen (`:26179`) →
            // movement (`:26873`). Audit-4 c19578: the five `Next(20, 26)`
            // scale draws now run INLINE inside `update_mana_regen` at the C#
            // point (`Player.cs:19664-19667`, before the rest of
            // `Player.Update`); this drain replays only the `NewDust` spawns
            // with the pre-rolled scales and draws no `Next(20, 26)`.
            if p.take_mana_full() {
                app.audio.play_max_mana_sound();
                let (pos, w, h) = (glam::Vec2::new(p.x, p.y), p.width as i32, p.height as i32);
                for scale in p.pending_mana_full_scales() {
                    let idx = app.dust.new_dust(
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        &spawn_ctx,
                        &app.world,
                        pos,
                        w,
                        h,
                        45,
                        0.0,
                        0.0,
                        255,
                        tr_core::particles::Color::default(),
                        scale,
                    );
                    if idx != tr_core::particles::DUST_SENTINEL {
                        let d = app.dust.slot_mut(idx);
                        d.no_light = true;
                        d.no_gravity = true;
                        d.velocity *= 0.5;
                    }
                }
            }
            // c26652 — the minecart cues (`SoundID.ItemNN` STYLE plays: the
            // rolling Item55 at `Player.cs:19983`/`:20041` inside
            // `HorizontalMovement` `:26873`, the landing Item53 / bumper Item56
            // at `DelegateMethods.cs:249-257`, the Meowmere cart's case-37 at
            // `Mount.cs:666`/`:671`) and the fart carts' `SpawnFartCloud`
            // (`DelegateMethods.cs:259-307`, called from :312/:319/:326 AFTER
            // the cue plays) belong to the movement block: they drain here
            // AFTER the regen/full-mana lanes and AHEAD of the step-sound
            // drain (`HorizontalMovement` order: Item55 :19983 < step sound
            // :20103 < fast-run :20336 < MowTheLawn :20309). The facade
            // (`SoundEngine.cs:93-99`) consumes the GetRandomPitch NextFloat on
            // the audio-only stream, then case 2's pitch draw rides the
            // `UpdatePlayers` stream after the gate (`LegacySoundPlayer.cs:
            // 552-563`/`:612-616`). The 53/55 playing guards stay the standing
            // D4 deviation; the positions are already the C#'s truncated ints.
            for cue in p.take_cart_sounds() {
                let style = cue
                    .cue
                    .strip_prefix("Item_")
                    .and_then(|s| s.parse::<i32>().ok());
                if let Some(style) = style {
                    app.audio.play_npc_item_cue(
                        style,
                        cue.x,
                        cue.y,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                } else if matches!(cue.cue, "MeowcartLanding" | "MeowcartBumper") {
                    let style = if cue.cue == "MeowcartLanding" { 5 } else { 3 };
                    app.audio.play_meowcart_sound(
                        style,
                        cue.x,
                        cue.y,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                } else {
                    app.audio.play_at(cue.cue, cue.x, cue.y, 1.0);
                }
            }
            // A05-0011 — the wheel-spark drain: the tick queued fully-rolled
            // dust-213 particles (`Minecart.WheelSparks` → `DelegateMethods.
            // Minecart.Sparks`, `Player.cs:19990`/`:20048`... inside
            // `HorizontalMovement`, right after the Item55 cart sound `:19983`)
            // and the C# sound sites' cues; each request becomes the pool's
            // type-213 slot (`Main.UpdateWorld_Dust`, `Main.cs:18063`) and the
            // pool's rolls ride the shared `UpdatePlayers` stream (the C#
            // `Main.rand`; the separate `spark_rng` is retired from production).
            // C# slot: after the cart-sound drain and before the fart-cloud /
            // step-sound drains.
            let sparks = p.take_cart_sparks();
            if !sparks.is_empty() {
                for s in sparks {
                    crate::minecart::spawn_spark(
                        &mut app.dust,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        &spawn_ctx,
                        &app.world,
                        s,
                    );
                }
            }
            for cloud in p.take_fart_clouds() {
                crate::minecart::spawn_fart_cloud(
                    &mut app.gore,
                    &mut app.dust,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &spawn_ctx,
                    &app.world,
                    cloud.position,
                    cloud.width,
                    cloud.height,
                    cloud.velocity,
                    cloud.mount_kind,
                    &mut p.fart_kart_cloud_delay,
                    cloud.use_delay,
                );
            }
            // `Player.SpawnFastRunParticles` (`Player.cs:20336`): the
            // fast-run footstep at the player's top-left position — the
            // case-17 `Main.rand.Next(-10, 11)` pitch roll (`:862`) rides
            // the `UpdatePlayers` stream (the `Main.cs:18034` swap covers
            // `Player.Update`), only after the attenuation gate passed.
            // HorizontalMovement (`:26873`) runs BEFORE JumpMovement
            // (`:26929`) — the step sound draws first (the movement-block
            // order, the 141 reconcile).
            if let Some((sound_type, style, sx, sy)) = p.take_step_sound() {
            app.audio.play_step_sound(
                    (sound_type, style),
                    sx,
                    sy,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // W4-d51 — the fast-run trail (`Player.cs:20336-20431`): the dust
            // arm follows the footstep sound on the same stream — the
            // source's sound-then-dust order inside `SpawnFastRunParticles`
            // (which runs in `HorizontalMovement`, BEFORE the jump/dash
            // chains below).
            if let Some(burst) = p.take_fast_run_dust() {
                crate::player_dust::drain_fast_run(app, burst);
            }
            // c13409 — `Player.cs:20221-20305`: the mount-dash
            // `CollideWithNPCs` requests queued at the `HorizontalMovement`
            // tail (the C# runs them after the wind tail and BEFORE
            // `MowTheLawn`). Each request hits the first eligible NPC for
            // `(int)Damage` (crit false, item 4787/4792/4793/3771/4264),
            // `immune[whoAmI] = NPCImmuneTime` and
            // `GiveImmuneTimeForCollisionAttack(PlayerImmuneTime)`.
            for c in p.take_mount_dash_collide() {
                let _ = c.source_item; // ApplyDamageToNPC's sourceItemId (no stat consumer here yet)
                collide_with_npcs(
                    app,
                    p,
                    c.x,
                    c.y,
                    c.w,
                    c.h,
                    c.damage as i32,
                    c.knockback,
                    c.npc_immune,
                    c.player_immune,
                );
            }
            // A01-0022 — `Player.cs:20306` + `MinecartDiggerHelper.TryDigging`
            // (`GameContent/MinecartDiggerHelper.cs:10-56`): the Digger Cart
            // (mount 39) dig requests queued by `TryUsingDiggerCart` at the
            // `HorizontalMovement` tail, drained BEFORE `MowTheLawn`
            // (`:20307-20310`) as in C#.
            for d in p.take_digger_cart_dig() {
                digger_cart_try_digging(app, p, d.tx, d.ty, d.direction);
            }
            // W4-e1 — the Lawn Mower puff (20320). MowTheLawn is the TAIL of
            // HorizontalMovement (`:20307-20311`, inside `:19884`, called
            // at `:26873`) — it runs AFTER the fast-run particles
            // (`:20103/:20133`, the step sound above) and BEFORE JumpMovement
            // (`:26929`)/DashMovement/the wall machines. Its NewDustDirect
            // draw therefore precedes the jump-chain sounds (the 141
            // execution order — the earlier placement after the jump sounds
            // spent the stream out of order).
            if let Some(b) = p.take_mow_lawn_dust() {
                crate::player_dust2::mow_lawn_puff(
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    &b,
                );
                // c13361/c13362 — `Player.cs:20463-20474`: the
                // `CollideWithNPCs(myRect, 8, 2, 12, 6, 4049)` half. The box is
                // `Utils.CenteredRectangle(vector, (8, 20))` with Height -= 4 /
                // Y += 2 (the 8x16 inset), gated on movement toward the swing;
                // the FIRST eligible intersecting NPC takes 8 damage / kb 2
                // (crit false, source item 4049) with `immune[whoAmI] = 12` and
                // `GiveImmuneTimeForCollisionAttack(6)`.
                // A05-C0602 / `Player.cs:20463-20479`: `rectangle =
                // Utils.CenteredRectangle(vector, (8, 20))`; `myRect` copies
                // it by value and insets Height -= 4 / Y += 2 ONLY for
                // `CollideWithNPCs`. `ItemCheck_CutTiles` reads the unchanged
                // 8x20 rectangle (`ry_orig`/`rh_orig`).
                let rx = (b.vector.x - 4.0) as i32;
                let ry_orig = (b.vector.y - 10.0) as i32;
                let (rw, rh_orig) = (8i32, 20i32);
                let ry = ry_orig + 2;
                let rh = rh_orig - 4;
                if b.moving {
                    let owner = app.local_id as u8;
                    let owner_idx = (app.local_id as usize).min(255);
                    let expert = p.buffs.expert_mode;
                    let critter_shield = p.dont_hurt_critters;
                    let mut dir = b.facing;
                    if p.vx < 0.0 {
                        dir = -1;
                    }
                    if p.vx > 0.0 {
                        dir = 1;
                    }
                    let mut hit_idx: Option<usize> = None;
                    for idx in 0..app.npcs.len() {
                        let ok = {
                            let n = &app.npcs[idx];
                            if n.hp <= 0
                                || n.dont_take_damage
                                || n.friendly
                                || n.immune[owner_idx] != 0
                            {
                                false
                            } else {
                                // `CanNPCBeHitByPlayerOrPlayerProjectile(nPC)`
                                // (no projectile): the dontHurtCritters shield
                                // (A05-0080 shared helper).
                                if critter_shield_blocks(n, critter_shield) {
                                    false
                                } else {
                                    let (nw, nh) = n.size();
                                    let (nx, ny) = (n.x as i32, n.y as i32);
                                    rx < nx + nw as i32
                                        && rx + rw > nx
                                        && ry < ny + nh as i32
                                        && ry + rh > ny
                                        && (n.live_no_tile_collide
                                            || crate::world_sim::editing::player_can_hit(
                                                &app.world,
                                                p.x,
                                                p.y,
                                                p.width,
                                                p.height,
                                                p.facing,
                                                n,
                                            ))
                                }
                            }
                        };
                        if ok {
                            hit_idx = Some(idx);
                            break;
                        }
                    }
                    if let Some(idx) = hit_idx {
                        // `ApplyDamageToNPC(nPC, 8, 2, dir, crit: false, null,
                        // 4049)` (`:20584-20592`): banner DamageDealt fold,
                        // then the strike core (no melee hurt_cd gate —
                        // restored after, as on the dash-strike lane).
                        let mut amount = 8i32;
                        let net_id = crate::banners::npc_banner_net_id(&app.npcs[idx]);
                        let banner = tr_core::bestiary::npc_to_banner(net_id);
                        if banner > 0
                            && p.npc_banner_buff
                                .get(banner as usize)
                                .copied()
                                .unwrap_or(false)
                        {
                            let (dealt, _) = tr_core::bestiary::banner_effect(banner, expert);
                            amount = (amount as f32 * dealt) as i32;
                        }
                        // A05-C0601 / `Player.cs:20588`: the OnHit procs run
                        // after the banner fold, before the armour-pen fold.
                        on_hit_npc(app, p, idx);
                        // A02-0020 / `Player.cs:20588-20592` + `NPC.cs:82222`:
                        // armor penetration then the defence fold (`crit: false`
                        // from `CollideWithNPCs`, `Player.cs:20545`).
                        let amount = apply_damage_to_npc_fold(p, &app.npcs[idx], amount, false);
                        let prev_hurt_cd = app.npcs[idx].hurt_cd;
                        let landed = crate::npc::Npc::strike_projectile_with_hit_direction(
                            &mut app.npcs,
                            idx,
                            amount,
                            2.0,
                            false,
                            Some(owner),
                            expert,
                            dir,
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        );
                        if landed {
                            app.npcs[idx].hurt_cd = prev_hurt_cd;
                        }
                        app.npcs[idx].immune[owner_idx] = 12;
                        p.give_immune_time_for_collision_attack(6);
                        // A05-C0601 / `Player.cs:20597-20605`: `lastCreatureHit`.
                        if banner >= 0 {
                            p.last_creature_hit = banner;
                        }
                    }
                }
                // c13361/c13362 — `:20475-20485`: `rectangle.X -= direction *
                // 10`, then `ItemCheck_GetTileCutIgnoreList` +
                // `ItemCheck_CutTiles(HeldItem, rect, ignore, cutExtraTiles:
                // true)` (tileCut + the bonus 233, `WorldGen.CanCutTile`,
                // `WorldGen.KillTile` via break_tile; 4049 is not
                // 1786/213/5295, and the ignore list is the player's
                // `dontHurtNature` → `IgnoreDontHurtNature` or None,
                // A09-0169), then `MowGrassTile(vector)`
                // and, when that cell is not `WorldGen.SolidTile`, the
                // `MowGrassTile(vector + (0, 16))` probe (`:20488-20519`).
                let dont_hurt_nature = p.dont_hurt_nature;
                let cut_x = rx - b.facing * 10;
                let min_x = (cut_x / 16).clamp(0, app.world.width);
                let max_x = ((cut_x + rw) / 16 + 1).clamp(0, app.world.width);
                // A05-C0602: the cut uses the original 8x20 band, not the
                // NPC collision inset (Y+2, H-4).
                let min_y = (ry_orig / 16).clamp(0, app.world.height);
                let max_y = ((ry_orig + rh_orig) / 16 + 1).clamp(0, app.world.height);
                let mut cells = Vec::new();
                for i in min_x..max_x {
                    for j in min_y..max_y {
                        let Some(t) = app.world.tile(i, j) else { continue };
                        if !t.active() {
                            continue;
                        }
                        if !(tr_core::tileobject::tile_cut(t.kind) || t.kind == 233) {
                            continue;
                        }
                        if dont_hurt_nature
                            && tr_core::tiledata::SET_IGNORE_DONT_HURT_NATURE.has(t.kind)
                        {
                            continue;
                        }
                        if !tr_core::tileobject::can_cut_tile(&app.world, i, j) {
                            continue;
                        }
                        cells.push((i, j));
                    }
                }
                for (i, j) in cells {
                    crate::world_sim::editing::break_tile(app, i, j);
                }
                // `MowGrassTile` (`Player.cs:20488-20519`): the special
                // `MowingTheGrass` context makes `CanKillTile` true for the
                // two grass kinds (2 / 109; every other kind leaves num = 0);
                // the fail-dust burst (`KillTile_GetTileDustAmount(fail: true)`
                // x `KillTile_MakeTileDust`) spawns BEFORE the 2 -> 477 /
                // 109 -> 492 conversion (the netMode-1 tile send skipped, SP).
                let mow_grass = |app: &mut App, tx: i32, ty: i32| {
                    let Some(t) = app.world.tile(tx, ty).copied() else {
                        return;
                    };
                    let new_kind: u16 = match t.kind {
                        2 => 477,
                        109 => 492,
                        _ => return,
                    };
                    let amount = crate::collision::tile_dust_amount(t.kind, true, t.frame_x);
                    let disco = app.disco;
                    for _ in 0..amount {
                        // A05-0001: `WorldGen.genRand => Main.rand`, so the
                        // ladder and spawn draws share the `UpdatePlayers`
                        // stream (no `frame_rng` clone).
                        let _ = tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(
                            tx,
                            ty,
                            &t,
                            (disco[0], disco[1], disco[2]),
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                            &mut app.dust,
                            &spawn_ctx,
                            &app.world,
                        );
                    }
                    if let Some(cell) = app.world.tile_mut(tx, ty) {
                        cell.kind = new_kind;
                    }
                };
                let vx_tile = (b.vector.x as i32) / 16;
                let vy_tile = (b.vector.y as i32) / 16;
                mow_grass(app, vx_tile, vy_tile);
                if !tr_core::edit::solid_tile(&app.world, vx_tile, vy_tile) {
                    mow_grass(app, vx_tile, vy_tile + 1); // vector + (0, 16 * gravDir)
                }
            }
            // S1-E-21f — the extra-jump chain's plays (JumpMovement `:26929`,
            // AFTER MowTheLawn): case 16's one `Next(-10, 11) * 0.01` pitch
            // (`LegacySoundPlayer.cs:851`) rides the `UpdatePlayers` stream
            // after the gate; the Fart's Item-16 style play rides wave A's
            // façade (the `GetRandomPitch` NextFloat on the audio-only stream
            // — variance 0, still drawn).
            if let Some((sx, sy)) = p.take_double_jump_sound() {
                app.audio.play_double_jump_sound(
                    sx,
                    sy,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            if let Some((idx, sx, sy)) = p.take_fart_sound() {
                app.audio.play_use_sound(
                    idx,
                    sx,
                    sy,
                    0.0,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // W4-d51 — the extra-jump chain's dust burst (`Player.cs:
            // 20818-21012`): the tick snapshotted the box/velocity AFTER the
            // ascent write; the drain replays the arm's `Dust.NewDust` chain
            // here, right after the sound drain, so the sound-then-dust draw
            // order matches the source (the `Main.cs:18034` `UpdatePlayers`
            // swap covers both). Sandstorm / Blizzard queue no dust.
            let jump_burst = p.take_jump_dust();
            if let Some(burst) = jump_burst {
                // W4-g17 keep-one: the three gore arms are fully replayed by
                // the gore lane below (`fart/santank/cloud_jump_gores`: the
                // dust loops, the gore-type draws and the gore bodies), so
                // draining their dust pass here would spend the draws twice.
                if !matches!(
                    burst.kind,
                    crate::player::ExtraJump::Fart
                        | crate::player::ExtraJump::Santank
                        | crate::player::ExtraJump::Cloud
                ) {
                    crate::player_dust::drain_jump_dust(app, burst);
                }
            }
            // W4-g17 wiring — the extra-jump visual tails (`Player.cs:
            // 20849-21021`, `player_gore_a`): the committed jump queued in
            // `JumpMovement` runs its burst here on the `UpdatePlayers`
            // (keep-one: the `take_jump_gores` kind is read from the
            // W4-d51 `JumpDust` snapshot `kind` — the same `ExtraJump` at
            // the same C# read point, so the queue is not duplicated.)
            // stream with the POST-jump velocity (the arm's writes already
            // ran). `gravDir` is the port's normal 1f (no flipped-gravity
            // state — the `player_gore_a` grav_height pick reads it).
            if let Some(j) = jump_burst.map(|b| b.kind) {
                let state = crate::player_gore_a::JumpGoreState {
                    x: p.x,
                    y: p.y,
                    vx: p.vx,
                    vy: p.vy,
                    width: p.width as i32,
                    height: p.height as i32,
                    grav_dir: 1.0,
                };
                let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                match j {
                    crate::player::ExtraJump::Fart => crate::player_gore_a::fart_jump_gores(
                        &state, &mut app.gore, &mut app.dust, &spawn_ctx, rng, &app.world,
                    ),
                    crate::player::ExtraJump::Santank => {
                        crate::player_gore_a::santank_jump_gores(
                            &state, &mut app.gore, &mut app.dust, &spawn_ctx, rng, &app.world,
                        )
                    }
                    crate::player::ExtraJump::Cloud => crate::player_gore_a::cloud_jump_gores(
                        &state, &mut app.gore, &mut app.dust, &spawn_ctx, rng, &app.world,
                    ),
                    // The other six arms' tails are dust-only or unported
                    // visuals (the module's census covers the three gore
                    // arms); no draws — the C# arms spawn no gores.
                    _ => {}
                }
            }
            // A05-0011 — `Player.cs:21278-21392` (`DashMovement` `:26942`):
            // drain the Solar (dash 3) and mount (dash 6) NPC hits queued on
            // the tick: `StrikeNPC` via the pool (ApplyDamageToNPC's 608 / 5665
            // hitSource), the Solar 608 flare blast at the player's centre,
            // `nPC.immune[whoAmI]` and `GiveImmuneTimeForCollisionAttack`.
            // C# slot: after `JumpMovement` (`:26929`) and before the dash
            // launch dust (`:21419-21434`), which is the `dash_burst` drain
            // below.
            let dash_strikes = p.take_dash_strikes();
            if !dash_strikes.is_empty() {
                let expert = p.buffs.expert_mode;
                let owner = app.local_id as u8;
                for s in dash_strikes {
                    if s.npc >= app.npcs.len() {
                        continue;
                    }
                    let prev_hurt_cd = app.npcs[s.npc].hurt_cd;
                    // ApplyDamageToNPC has no melee `hurt_cd` gate — restore
                    // the port's melee lockout after the strike.
                    let landed = crate::npc::Npc::strike_projectile_with_hit_direction(
                        &mut app.npcs,
                        s.npc,
                        s.amount,
                        s.knockback,
                        s.crit,
                        Some(owner),
                        expert,
                        s.direction,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    if landed {
                        app.npcs[s.npc].hurt_cd = prev_hurt_cd;
                    }
                    if let Some((center, damage)) = s.solar_blast {
                        let dolls = p.doll_flags();
                        let luck = p.luck();
                        app.projectiles.solar_flare_blast(
                            center,
                            damage,
                            owner,
                            &mut app.npcs,
                            dolls,
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                            luck,
                            &mut app.dust,
                            &spawn_ctx,
                            &mut app.world,
                            &mut app.gore,
                        );
                    }
                    if s.immune > 0 {
                        if let Some(n) = app.npcs.get_mut(s.npc) {
                            n.immune[owner as usize] = s.immune;
                        }
                    }
                    p.give_immune_time_for_collision_attack(s.collision_immune);
                }
            }
            // W4-g17 wiring — the dash==1 launch tail (`Player.cs:
            // 21419-21434`, `player_gore_b::dash_launch_gores`): the
            // POST-launch snapshot, the same stream.
            let dash_burst = p.take_dash_dust();
            if dash_burst.map_or(false, |b| b.dash == 1 && !b.active) {
                let state = crate::player_gore_b::DashGoreState {
                    x: p.x,
                    y: p.y,
                    width: p.width as i32,
                    height: p.height as i32,
                };
                crate::player_gore_b::dash_launch_gores(
                    &state,
                    &mut app.gore,
                    &mut app.dust,
                    &spawn_ctx,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &app.world,
                );
            }
            // F2-6 (W4-g17 wiring) — the dodge bursts (`Player.cs:
            // 38060-38160`, `player_gore_c`) are live: the sash/ninja
            // handlers queue `pending_dodge_gores`, drained with the other
            // hurt-tail spawns above (before `drain_hurt_dust`), so no
            // replay is needed at this later dash slot.

            // W4-d51 — the `DashMovement` dust burst (`Player.cs:21194-22056`):
            // the trail (active dash) or the start burst, snapshotted at the
            // C# read moment; no sound rides the dash, so the drain follows
            // the jump chain's on the same `UpdatePlayers` stream.
            if let Some(burst) = dash_burst {
                crate::player_dust::drain_dash_dust(app, burst);
            }
            // W4-f3 — the wall-climb/wallslide puff (`Player.cs:21770-22006`,
            // five sites): the wall machines run at `:26943-26950`, right
            // after `DashMovement` (`:26942`) and before `DoubleJumpVisuals`
            // (`:26952`); the drain follows the dash dust on the same
            // `UpdatePlayers` stream. The suppression probe (the Rat climbing
            // into a ceiling) ran on the tick side.
            if let Some(burst) = p.take_wall_dust() {
                crate::player_dust::drain_wall_dust(app, burst);
            }
            // W4-f3 — the `DoubleJumpVisuals` trail (`Player.cs:22057-22187`):
            // the performing-jump arms' per-tick dust, snapshotted at the C#
            // read moment; the drain follows the dash dust on the same
            // `UpdatePlayers` stream (the C# runs `DoubleJumpVisuals` at
            // `:26952`, right after `DashMovement` `:26942`). A01-0001: the
            // independent `isPerformingJump_*` flags can queue several arms
            // in one tick — drain them in the queued C# order.
            for burst in p.take_double_jump_dust() {
                crate::player_dust::drain_double_jump_dust(app, burst);
            }
            // W4-g66 — `WingAirVisuals` (`Player.cs:27002`, `:31038-31436`):
            // the flag19 flying tick's per-wing rolls, snapshotted BEFORE
            // `WingMovement` shaped the velocity. C# order: WingAirVisuals
            // (`:27002`) → WingMovement/glide (`:22188-23078`, call `:27003`) → WingFrame
            // (`:27005`).
            if let Some(burst) = p.take_wing_air_dust() {
                crate::player_wing_dust::drain_wing_air(app, burst);
            }
            // W4-f3 — the wing-glide dust (`Player.cs:22188-23078`): the glide
            // arm runs inside `WingMovement` (`:22188-23078`, called at `:27003`), after
            // WingAirVisuals and before WingFrame, and before `CheckDrowning`
            // (`:27849`) and the splash (`:27977`). The wings-4 wingFrame
            // machine + Item13 cadence stay g66's cited seams (the wing lane's).
            if let Some(burst) = p.take_wing_glide_dust() {
                // c13841 — `Player.cs:27335-27361`: the glide's own wings-4
                // Item13 cue (`:27340`, case-2 pitch draw on `UpdatePlayers`)
                // plays BEFORE its `Next(2)` position pick and `Dust.NewDust`
                // (`:27352`/`:27361`). The tick queued that cue on
                // `pending_rocket_sound`; drain it here for this arm only so
                // the flag19 / rocket-boot (`:27075`) order is untouched.
                if burst.wings == 4 {
                    if let Some((idx, sx, sy)) = p.take_rocket_sound_for_stage(0) {
                        app.audio.play_use_sound(
                            idx,
                            sx,
                            sy,
                            0.0,
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        );
                    }
                }
                crate::player_dust::drain_wing_glide(app, burst);
            }
            // W4-e10 — the `WingFrame` rocket cue (`Player.cs:27340`/
            // `:29721`/`:30460`): wave A's façade, generated inside
            // `WingMovement` (`:27003`) before `WingFrame`'s draws (`:27005`).
            // W4-g66 — `WingFrame`'s dust arms (`Player.cs:27005`,
            // `:29711-31024`): the jetpack-4/Bat-30/Rainbow-45/Spooky-39
            // rolls + the Nebula-29 rest roll; the frame machines ran in
            // the tick (`wing_frame_visuals`).
            if let Some(burst) = p.take_wing_frame_dust() {
                crate::player_wing_dust::drain_wing_frame(app, burst);
            }
            // S1-E-21f — the wing flap's Item-32 play (`Player.cs:27036`):
            // after `WingFrame` (`:27005`) and before the rocket trigger
            // (`:27075-27081`).
            if let Some((idx, sx, sy)) = p.take_flap_sound() {
                app.audio.play_use_sound(
                    idx,
                    sx,
                    sy,
                    0.0,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // W4-e10 — the rocket-boot trigger cue (`Player.cs:27075`/
            // `:27080`): wave A's façade, gated by `rocketSoundDelay`; it
            // follows WingFrame/flap and precedes `RocketBootVisuals` (`:27104`).
            // audit-4 c13385/6 — every queued cue of the tick plays, in push
            // order: the `WingFrame` cadence (`:29721`/`:30460`, stage 1)
            // then the boot trigger (`:27075`/`:27080`, stage 2); the glide
            // cue (stage 0) drained above. A single slot used to drop one.
            while let Some((idx, sx, sy)) = p.take_rocket_sound() {
                app.audio.play_use_sound(
                    idx,
                    sx,
                    sy,
                    0.0,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // W4-g66 — `RocketBootVisuals` (`Player.cs:27104`, `:29573-29710`):
            // the thrust tick's flame pair, snapshotted before the thrust
            // velocity writes.
            if let Some(burst) = p.take_rocket_flame_dust() {
                crate::player_boot_dust::drain_rocket_flames(app, burst);
            }
            // A05-0012 — `Player.cs:27726-27798`: the minecart-on-NPC
            // collision damage block (`mount.Active && mount.Cart &&
            // velocity.Length() > 4f`), sitting right BEFORE
            // `Update_NPCCollision` (`:27801`) in C#. The hit rectangle grows
            // along the velocity, every eligible NPC intersected takes a
            // speed-scaled `GetMinecartDamage` hit (`:29485-29536`) with the
            // max-of-classes crit roll `Next(1, 101) <= max(meleeCrit,
            // rangedCrit, magicCrit)`, `TryConsumingTimerCrit` (`:27777`),
            // the `knockBackResist` scaling (`0 < resist < 1`), source item
            // 2343, `immune[whoAmI] = 30` and — when the strike kills —
            // `HandleSpecialEvent(9)` (VEHICULAR_MANSLAUGHTER).
            if p.mount.is_active()
                && crate::mount::is_cart(p.mount.kind())
                && Vec2::new(p.vx, p.vy).length() > 4.0
            {
                let mut rect_x = p.x as i32;
                let mut rect_y = p.y as i32;
                let mut rect_w = p.width as i32;
                let mut rect_h = p.height as i32;
                if p.vx < -1.0 {
                    rect_x -= 15;
                }
                if p.vx > 1.0 {
                    rect_w += 15;
                }
                if p.vx < -10.0 {
                    rect_x -= 10;
                }
                if p.vx > 10.0 {
                    rect_w += 10;
                }
                if p.vy < -1.0 {
                    rect_y -= 10;
                }
                if p.vy > 1.0 {
                    rect_h += 10;
                }
                let vel_len = Vec2::new(p.vx, p.vy).length();
                let owner = app.local_id as u8;
                let owner_idx = (app.local_id as usize).min(255);
                let critter_shield = p.dont_hurt_critters;
                let crit_chance = p.melee_crit.max(p.ranged_crit).max(p.magic_crit) as f32;
                let hard_mode = app.world.hard_mode;
                let player_dir = if p.vx < 0.0 { -1 } else { 1 };
                for idx in 0..app.npcs.len() {
                    let ok = {
                        let n = &app.npcs[idx];
                        if n.hp <= 0
                            || n.dont_take_damage
                            || n.friendly
                            || n.immune[owner_idx] != 0
                        {
                            false
                        } else {
                            // `CanNPCBeHitByPlayerOrPlayerProjectile(nPC)`
                            // (no projectile): the dontHurtCritters shield
                            // (A05-0080 shared helper).
                            if critter_shield_blocks(n, critter_shield) {
                                false
                            } else {
                                let (nw, nh) = n.size();
                                let (nx, ny) = (n.x as i32, n.y as i32);
                                rect_x < nx + nw as i32
                                    && rect_x + rect_w > nx
                                    && rect_y < ny + nh as i32
                                    && rect_y + rect_h > ny
                            }
                        }
                    };
                    if !ok {
                        continue;
                    }
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    let mut crit = (rng.next_range(1, 101) as f32) <= crit_chance;
                    // `TryConsumingTimerCrit(Rectangle.Intersect(value3,
                    // Main.npc[num79].Hitbox), ref crit)` (`:27777`): the
                    // Night's Edge burst + 20 type-228 dusts are the standing
                    // dust-visual skip; the crit force is the gameplay half.
                    if p.try_consuming_timer_crit() {
                        crit = true;
                    }
                    // `GetMinecartDamage(currentSpeed, ...)` (`:29485-29536`):
                    // `currentSpeed = velocity.Length() / maxRunSpeed`.
                    let current_speed = vel_len / p.max_run_speed_value();
                    let luck = p.luck();
                    // `Mount.Type == 13` (MinecartWood) is the only switch arm
                    // with its own base (`15 + 30 * currentSpeed`); every
                    // other cart (and the default) uses `25 + 55 * speed`.
                    let mut damage = if p.mount.kind() == 13 {
                        tr_core::damage::damage_var(rng, 15.0 + 30.0 * current_speed, luck)
                    } else {
                        tr_core::damage::damage_var(rng, 25.0 + 55.0 * current_speed, luck)
                    };
                    if p.unlocked_super_cart && p.enabled_super_cart {
                        damage = tr_core::damage::damage_var(rng, 50.0 + 100.0 * current_speed, luck);
                    }
                    let mut knockback = 10.0 + 40.0 * current_speed;
                    if hard_mode {
                        damage = (damage as f64 * 1.5) as i32;
                    }
                    if expert_now {
                        damage = (damage as f64 * 1.5) as i32;
                    }
                    // `if (nPC.knockBackResist < 1f && nPC.knockBackResist >
                    // 0f) knockback /= nPC.knockBackResist;`
                    let resist = app.npcs[idx].knock_back_resist();
                    if resist < 1.0 && resist > 0.0 {
                        knockback /= resist;
                    }
                    // `ApplyDamageToNPC(nPC, damage2, knockback, num81, crit,
                    // null, 2343)` (`:20577-20606`): banner DamageDealt fold,
                    // then the strike core (no melee `hurt_cd` gate — restore
                    // the port's lockout after the strike, as on the
                    // collision/dash lanes).
                    let mut amount = damage;
                    let net_id = crate::banners::npc_banner_net_id(&app.npcs[idx]);
                    let banner = tr_core::bestiary::npc_to_banner(net_id);
                    if banner > 0
                        && p.npc_banner_buff
                            .get(banner as usize)
                            .copied()
                            .unwrap_or(false)
                    {
                        let (dealt, _) = tr_core::bestiary::banner_effect(banner, expert_now);
                        amount = (amount as f32 * dealt) as i32;
                    }
                    // A05-C0601 / `Player.cs:20588`: the OnHit procs run after
                    // the banner fold, before the armour-pen fold.
                    on_hit_npc(app, p, idx);
                    // A02-0020 / `Player.cs:20588-20592` + `NPC.cs:82222`:
                    // armor penetration then the defence/crit fold (the
                    // minecart strike passes `crit` from the `:27773-27777`
                    // roll, so the doubled damage lands here too).
                    let amount = apply_damage_to_npc_fold(p, &app.npcs[idx], amount, crit);
                    let prev_hurt_cd = app.npcs[idx].hurt_cd;
                    let landed = crate::npc::Npc::strike_projectile_with_hit_direction(
                        &mut app.npcs,
                        idx,
                        amount,
                        knockback,
                        crit,
                        Some(owner),
                        expert_now,
                        player_dir,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    if landed {
                        app.npcs[idx].hurt_cd = prev_hurt_cd;
                    }
                    app.npcs[idx].immune[owner_idx] = 30;
                    // A05-C0601 / `Player.cs:20597-20605`: `lastCreatureHit`.
                    if banner >= 0 {
                        p.last_creature_hit = banner;
                    }
                    if app.npcs[idx].hp <= 0 {
                        let _ = app.achievements.handle_special_event(9);
                    }
                }
            }
            // A02-0019 / `Player.Update_NPCCollision` (`Player.cs:27801` ->
            // `:31613-31729`): the NPC contact loop belongs to the PLAYER phase
            // (`UpdateWorld_Players` under `SwapRandom("UpdatePlayers")`,
            // `Main.cs:18034-18037`) and runs BEFORE `UpdateWorld_NPCs`
            // (`:18047-18050`). Here every NPC still holds its previous-tick
            // end position/hitbox/velocity (no AI or integration has run this
            // tick), every contact roll (`Main.DamageVar`, `Hurt`,
            // `StatusFromNPC`, thorns) draws from the `UpdatePlayers` stream,
            // and the whole NPC pass sees the post-hit player state. `Hurt`
            // runs inline per slot in C# (`:31717`), so its queued tail
            // (football/golf/Solar blast/combat text/retaliate/hurt sound/hit
            // dust/death cue) replays right after each slot, before the next
            // slot's `DamageVar`.
            {
                let contact_expert = p.buffs.expert_mode;
                let contact_good_world = app
                    .world
                    .seeds
                    .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
                for idx in 0..app.npcs.len() {
                    app.npcs[idx].slot = idx;
                    {
                        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                        app.npcs[idx].contact_with_flags(
                            p,
                            rng,
                            contact_expert,
                            contact_good_world,
                        );
                    }
                    // A02-0026 — `NPC.ApplyInteraction` (`NPC.cs:82250-82257`,
                    // `:80920-81005`): the thorns/cactus reflect's owner
                    // interaction fans out to the carrier and the boss-family
                    // siblings, exactly like the pooled `strike_projectile`.
                    crate::npc::Npc::drain_pending_interaction(&mut app.npcs, idx);
                    drain_hurt_tail!(app, p, spawn_ctx, npc_buff_drain);
                }
            }
            // `Player.Update`'s `Update_NPCCollision` tail (`Player.cs:27801-27809`):
            // the tile-contact damage check (`GetHurtTile` + `ApplyTouchDamage`) -
            // the spike hazard the dungeon pass paints, the hellstone's burn, the
            // sands' suffocation and the thorns that break under a touch. A
            // shimmering player (buff 353) skips the whole pass
            // (`if (!this.shimmering)`). C# runs it after the movement drains and
            // before the wet/splash block (`:27977+`); the touch roll rides the
            // `UpdatePlayers` stream (`Main.cs:18034`).
            if !p.shimmering {
                let touch_w = p.width as i32;
                // `Player.GetHurtTile` (`Player.cs:29193`): the cart's body sits
                // 16 px higher — the LIVE mount predicate (`!mount.Active ||
                // !mount.Cart ? height : height - 16`), not the legacy
                // `cart_mounted` latch (audit-4 c26670).
                let touch_h = if p.mount.is_active() && crate::mount::is_cart(p.mount.kind())
                {
                    p.body_height() as i32 - 16
                } else {
                    p.body_height() as i32
                };
                if let Some(ta_start) = crate::touch_damage::begin_touch_damage(
                    &app.world,
                    p,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    touch_w,
                    touch_h,
                ) {
                    // audit-4 c26669 — `Player.cs:29223`: `Hurt` runs inline
                    // inside `ApplyTouchDamage`, so its queued draws (mana
                    // text, solar blast, hurt text, retaliate, hurt sound
                    // `Next(3)`, hit dust...) replay HERE, BEFORE the
                    // `TouchDamageBleeding` `Main.rand.Next(600, 1200)` roll
                    // (`:29236`).
                    drain_hurt_tail!(app, p, spawn_ctx, npc_buff_drain);
                    let touch = crate::touch_damage::finish_touch_damage(
                        &mut app.world,
                        p,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        ta_start,
                    );
                    // `WorldGen.KillTile`'s item drop (`Player.cs:29256`) - the
                    // thorns drop nothing in the vanilla, but the drop path is the
                    // source's own (`registry::tile_drop`); the roll rides the same
                    // `UpdatePlayers` stream as the touch pass above.
                    if let Some((x, y, Some(item))) = touch.destroyed {
                        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                        crate::world_sim::items::spawn_item_drop_fields(
                            &mut app.items,
                            rng,
                            item,
                            1,
                            x,
                            y,
                        );
                    }
                }
            }
            // A05-0081 — `Player.TryToShimmerUnstuck()` (`Player.cs:27810`,
            // right after the `ApplyTouchDamage` block): the `timeShimmering`
            // accumulation and the `ShimmerUnstuck` rescue. Its `ShimmerTownNPC`
            // particle and `Teleport` effect pair drain here (the one-shot
            // particle queue is cleared at the pooled tick head, so it must not
            // wait for the next tick).
            p.try_to_shimmer_unstuck(&app.world);
            if let Some(pos) = p.pending_shimmer_unstuck.take() {
                crate::orch_dust_town::shimmer_town_npc(
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    pos,
                    Some(&mut app.audio),
                );
                // A09-0208 — `BroadcastOrRequestParticleSpawn(ShimmerTownNPC)`
                // (`ShimmerUnstuckHelper.cs:39`, `Player.cs:29111-29127`): the
                // local burst just ran; send/broadcast the `NetParticlesModule`.
                let settings = crate::orchestrator_dust::OrchestraSettings {
                    position: pos,
                    movement: Vec2::ZERO,
                    info: 0,
                    invoker: app.local_id as u8,
                };
                app.net_send_particle(
                    crate::orch_dispatch::d54_kind::SHIMMER_TOWN_NPC,
                    &settings,
                );
            }
            if let Some((ox, oy, nx, ny, style, e2, ei, mult)) = p.take_teleport_effect() {
                let req = crate::main_dust::PlayerTeleportReq {
                    old_x: ox,
                    old_y: oy,
                    new_x: nx,
                    new_y: ny,
                    style,
                    extra_info2: e2,
                    extra_info: ei,
                    mult,
                    key: crate::app::RngKey::UpdatePlayers,
                };
                crate::main_dust::player_teleport_effects(
                    app,
                    &req,
                    p.width as i32,
                    p.height as i32,
                );
                teleport_effect_req = Some(req);
            }
            // The touch/lava hurt lane (`Player.cs:27807` / `:27902`) follows
            // the movement drains; the fall/petrify lane already drained at the
            // early slot before Yoraiz0rEye (`:25670`), and the touch pass
            // above queued its own reactions after it.
            drain_hurt_tail!(app, p, spawn_ctx, npc_buff_drain);
            // c26653 — `Player.StickyMovement()` (`Player.cs:27848`) runs AFTER
            // `ApplyTouchDamage` (`:27807`, the touch pass + `drain_hurt_tail!`
            // above) and BEFORE `CheckDrowning` (`:27849`): the cobweb kill
            // (`:23118` `WorldGen.KillTile`, W4-g83 framing dispatch on the
            // `UpdatePlayers` stream) and the type-153 web puffs
            // (`:23205-23238` `Dust.NewDust` + the `Next(0,6)`/`velocity *= 0.1`/
            // `noGravity` post-arms, `drain_sticky_dust`).
            // c13436 - production passes `WorldHandle::Mut(&mut app.world)`
            // above, so `StickyMovement` already ran `WorldGen.KillTile` inline
            // at `Player.cs:23118` (right after the break roll, before the
            // velocity damp / dusts / `CheckDrowning`); this drain is only the
            // fallback for a shared/scripted handle.
            if let Some((wx, wy)) = p.take_sticky_kill() {
                tr_core::edit::kill_tile(
                    &mut app.world,
                    wx,
                    wy,
                    false,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            for puff in p.take_sticky_dust() {
                crate::player_dust::drain_sticky_dust(app, puff);
            }
            // S1-E-21f — the drowning gasp (`Player.cs:23428`, via
            // `CheckDrowning` `:27849`): case 23 is Volume/Pan only — no draws,
            // no stream.
            if p.take_drown_sound() {
                app.audio.play_drown_sound();
            }
            // W4-f3 — the liquid entry/exit splash DUST (`Player.cs:27977-28041`):
            // the C# runs the dust loop BEFORE `PlaySound(19)`, so the drain
            // precedes the splash sound on the `UpdatePlayers` stream.
            if let Some(burst) = p.take_splash_dust() {
                crate::player_dust::drain_splash_dust(app, burst);
            }
            // S1-E-21f — the liquid entry/exit splash sound: case 19's playing
            // guard refuses BEFORE the one pitch draw
            // (`LegacySoundPlayer.cs:872-888`); the style picks the slot and
            // the shimmer ×0.75 cut. Same stream, immediately after the dust.
            if let Some((style, sx, sy)) = p.take_splash_sound() {
                app.audio.play_splash_sound(
                    style,
                    sx,
                    sy,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // A05-0011 — `Player.CheckIceBreak` / `CheckCrackedBrickBreak`
            // (`Player.cs:28231-28238`) `WorldGen.KillTile` cells — same
            // `UpdatePlayers` stream / `pending_sticky_kill` convention. C#
            // slot: after the splash block (`:27977-28041`) and before
            // `HandleRunning` (`:28447`), i.e. ahead of the switch-trip drain.
            for (kx, ky) in p.take_pending_tile_kills() {
                tr_core::edit::kill_tile(
                    &mut app.world,
                    kx,
                    ky,
                    false,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // c26656 — `Player.cs:28447-28450` + `Minecart.HitTrackSwitch`
            // (`Minecart.cs:1298-1305`): the pressure-track trip fires
            // `Wiring.HitSwitch` at the magnet tile and announces it as `59`
            // (`Minecart.cs:1304`). C# slot: after the collision pass and the
            // splash block (`:27977-28041`), just before `FloorVisuals`
            // (`:28481`), so it drains here instead of ahead of the early
            // emitter lanes.
            if let Some((i, j)) = p.take_switch_trip() {
                // The §8.1 stamp (parts form): the track trip can shift a
                // wired trapdoor/gate on the magnet's line.
                app.wiring.set_entity_boxes(
                    crate::world_sim::wiring::collect_entity_boxes(
                        Some(&*p),
                        &app.npcs,
                        &app.remote_players,
                    ),
                );
                crate::world_sim::wiring::stamp_wiring_projectiles(
                    &mut app.wiring,
                    &app.projectiles,
                );
                app.wiring.hit_switch(&mut app.world, i, j);
                switch_sends.push((i, j));
                // S1-E-21i — the track switch's Mech-28 click rides the
                // `UpdatePlayers` stream (`Minecart.HitTrackSwitch` runs in
                // the player tick, `Main.cs:18034`).
                for (px, py) in app.wiring.take_switch_clicks() {
                    app.audio.play_switch_click(
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                }
                // W4-c42 — the track trip's wired door cues (same stream).
                for (open, px, py) in app.wiring.take_door_cues() {
                    app.audio.play_door_sound(
                        open,
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                }
                // The §8.2 echoes: SP discards (the netMode-0 return).
                for (n, x, y, d) in app.wiring.take_door_echoes() {
                    door_echoes.push((n as u8, x, y, d));
                }
            }
            // W4-g66 — `FloorVisuals` → `MakeFloorDust` (`Player.cs:28481`,
            // `:23884-24220`): the landing burst / running puffs after the
            // splash block, before `PlayerFrame`'s draws (`:28499`). The
            // landing Item177 cue drains separately above; F8-2 keeps f3's
            // drain (integer half) as the single floor consumer.
            //
            // audit-4 c6924 — the C# draw order inside `Player.Update`:
            //   QuickMount / Dismount / SetMount (`Player.cs:6034-6073`) and
            //     `Mount.UpdateEffects` (`:25839`) -> the tick-prefix mount dust
            //     (FailedDismount / Spawn / the UpdateEffects effects) in queue
            //     order;
            //   `FloorVisuals(falling)` (`:28481`) -> the normal floor burst;
            //   `PlayerFrame()` (`:28499`) -> `Mount.UpdateFrame` per-type extras
            //     (`Mount.cs:3667-4549`): the basilisk case 14 runs its pair
            //     (`:4129-4139`), the sandwich `FloorVisuals(true)` (`:4143`) and
            //     the charge trail (`:4147-4169`).
            // `pending_mount_dust` is the queue in that tick order; the
            // frame-extras requests are partitioned out so the prefix drains
            // before the normal floor burst and the extras after it.
            let mut mount_dust = p.take_mount_dust();
            let split_basilisk = p.take_basilisk_floor_split();
            let mut floor_bursts = p.take_floor_dust();
            // The sandwich burst is the LAST queue entry (the marker is set
            // only when that `FloorVisuals` call actually queued one).
            let mut sandwich_floor = if split_basilisk { floor_bursts.pop() } else { None };
            let mut frame_extras: Vec<crate::mount_dust::MountDustRequest> = Vec::new();
            let mut tick_prefix: Vec<crate::mount_dust::MountDustRequest> = Vec::new();
            for req in mount_dust.drain(..) {
                if matches!(
                    req,
                    crate::mount_dust::MountDustRequest::UnicornGoatRing { .. }
                        | crate::mount_dust::MountDustRequest::UnicornBody { .. }
                        | crate::mount_dust::MountDustRequest::DashRing20 { .. }
                        | crate::mount_dust::MountDustRequest::PirateRunPuff { .. }
                        | crate::mount_dust::MountDustRequest::SpookyBody { .. }
                        | crate::mount_dust::MountDustRequest::WofGoatFlames { .. }
                        | crate::mount_dust::MountDustRequest::Basilisk { .. }
                        | crate::mount_dust::MountDustRequest::GolfCartWheelDust { .. }
                ) {
                    frame_extras.push(req);
                } else {
                    tick_prefix.push(req);
                }
            }
            if !tick_prefix.is_empty() {
                crate::mount_dust::drain_mount_dust(
                    tick_prefix,
                    &app.player_name,
                    p,
                    &mut app.gore,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    &mut app.dust,
                    &spawn_ctx,
                    &app.world,
                    app.disco,
                );
            }
            // W4-e10 — the Stinky landing cue (`Player.cs:24004-24007`,
            // `MakeFloorDust` via `FloorVisuals` `:28481`, Poop Block 666 /
            // Poulder 712): the `SoundID.Item177` style façade at
            // `((int)Center.X, (int)Bottom.Y)` plays BEFORE the 20-dust
            // `MakeFloorDust` loop (`:24009-24219`); the case-2 default pitch
            // draw (`Next(-6, 7) * 0.01`) rides `UpdatePlayers` after the gate.
            if let Some((sx, sy)) = p.take_stinky_land_sound() {
                app.audio.play_proj_sound(
                    (2, 177),
                    sx,
                    sy,
                    0.0,
                    1.0,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // The normal `:28481` FloorVisuals burst (the sandwich burst was
            // popped above and drains inside the basilisk sequence below).
            for burst in floor_bursts {
                crate::player_dust::drain_floor_dust(app, burst);
            }
            // The PlayerFrame frame-extras: a basilisk request runs the run
            // pair (`Mount.cs:4129-4139`), the sandwich FloorVisuals burst
            // (`:4143`) and the charge trail (`:4147-4169`); the other extras
            // drain as before.
            for req in frame_extras {
                if matches!(req, crate::mount_dust::MountDustRequest::Basilisk { .. }) {
                    crate::mount_dust::drain_basilisk_run(
                        &req,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        &mut app.dust,
                        &spawn_ctx,
                        &app.world,
                    );
                    if let Some(burst) = sandwich_floor.take() {
                        crate::player_dust::drain_floor_dust(app, burst);
                    }
                    crate::mount_dust::drain_basilisk_trail(
                        &req,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        &mut app.dust,
                        &spawn_ctx,
                        &app.world,
                    );
                } else {
                    crate::mount_dust::drain_mount_dust(
                        vec![req],
                        &app.player_name,
                        p,
                        &mut app.gore,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        &mut app.dust,
                        &spawn_ctx,
                        &app.world,
                        app.disco,
                    );
                }
            }
            // c2858 — `Player.cs:28483-28487`: the switch-tile bridge — the
            // player's box reaching a pressure plate trips the wiring. The
            // C# order is touch damage (`:27801-27809`, the post-movement
            // drain above) → wet/splash (`:27943+`) → `FloorVisuals`
            // (`:28481`, the floor-dust drain above) → `Collision.SwitchTiles`
            // (`:28485`) → `PressurePlateHelper.UpdatePlayerPosition`
            // (`:28487`). The whole `Collision.SwitchTiles` call is inside
            // `whoAmI == Main.myPlayer && !this.shimmering`;
            // `PressurePlateHelper.UpdatePlayerPosition` still runs.
            // The §8.1 stamp (parts form — inside the player borrow): the
            // trip can shift a wired trapdoor/gate.
            app.wiring.set_entity_boxes(
                crate::world_sim::wiring::collect_entity_boxes(
                    Some(&*p),
                    &app.npcs,
                    &app.remote_players,
                ),
            );
            crate::world_sim::wiring::stamp_wiring_projectiles(
                &mut app.wiring,
                &app.projectiles,
            );
            if !p.shimmering {
                let switch = crate::collision::switch_tiles(
                    &mut app.wiring,
                    &mut app.world,
                    p.x,
                    p.y,
                    p.old_x,
                    p.old_y,
                    p.width as i32,
                    p.height as i32,
                    5, // the player's objType (`Collision.SwitchTiles`)
                    // W4-g83: the plate kill's framing dispatch rides the
                    // UpdatePlayers stream (the active genRand of the tick).
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
                if let Some((item, x, y)) = switch.dropped {
                    // `WorldGen.KillTile`'s drop for the broken plate.
                    crate::world_sim::items::spawn_item_drop_fields(
                        &mut app.items,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        item,
                        1,
                        x,
                        y,
                    );
                    // `Collision.cs:3364-3367`: `NetMessage.SendData(17, -1,
                    // -1, null, 0, i, j)` on the client, after the `59`.
                    switch_kills.push((x, y));
                }
                // The `59 HitSwitch` send sites (`Collision.cs:3317`/`:3331`/
                // `:3337`/`:3360`).
                switch_sends.extend(switch.switches.iter().copied());
                // `Collision.cs:3355-3358`: the player's plate trip resends the
                // `13` before the `59`s (`Main.netMode == 1` gate at the sender).
                if switch.send_player_sync {
                    switch_player_sync = true;
                }
                // S1-E-21i — the tripped switches' Mech-28 clicks
                // (`Wiring.cs:267` et al.): the pitch draws ride the
                // `UpdatePlayers` stream — `Collision.SwitchTiles` runs inside
                // `Player.Update` under the `Main.cs:18034` swap.
                for (px, py) in app.wiring.take_switch_clicks() {
                    app.audio.play_switch_click(
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                }
                // W4-c42 — the player-tripped wired door cues (same stream).
                for (open, px, py) in app.wiring.take_door_cues() {
                    app.audio.play_door_sound(
                        open,
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                }
                // The §8.2 echoes: SP discards (the netMode-0 return).
                for (n, x, y, d) in app.wiring.take_door_echoes() {
                    door_echoes.push((n as u8, x, y, d));
                }
            }
            // `PressurePlateHelper.UpdatePlayerPosition(this)`
            // (`Player.cs:28487`): the weighted pressure plates (428) the
            // player stands on. The §8.1 stamp (parts form): the poke can
            // shift a wired trapdoor/gate on the plate's line.
            // `PressurePlateHelper.PlayerLastPosition` (`PressurePlateHelper.cs:16`)
            // is the previous tick's POST-movement box, stored at the END of
            // `UpdatePlayerPosition` (`:91`); after this tick's head write
            // (`prev_x = x`) `p.prev_x/y` hold exactly that value, so capture
            // the old box here (the old read sat before the tick and was one
            // tick stale).
            let plate_last = (p.prev_x, p.prev_y);
            app.wiring.set_entity_boxes(
                crate::world_sim::wiring::collect_entity_boxes(
                    Some(&*p),
                    &app.npcs,
                    &app.remote_players,
                ),
            );
            crate::world_sim::wiring::stamp_wiring_projectiles(
                &mut app.wiring,
                &app.projectiles,
            );
            crate::world_sim::wiring::update_pressure_plates(
                &mut app.wiring,
                &mut app.world,
                p.x,
                p.y,
                plate_last.0,
                plate_last.1,
                p.width,
                p.height,
                app.local_id.min(254) as u8,
            );
            // audit-4 c26671 — the weighted plates' clicks: `PressurePlateHelper.
            // UpdatePlayerPosition` runs inside `Player.Update` (`Player.cs:28487`,
            // under the `Main.cs:18034` `UpdatePlayers` swap) and `PokeLocation`
            // calls `Wiring.HitSwitch` synchronously (`PressurePlateHelper.cs:156-
            // 162`), so the press/release trips' pitch draws ride `UpdatePlayers`.
            // `UpdatePressurePlates` (`Main.cs:18043-18045`) only wraps the
            // load-time `PressurePlateHelper.Update` wakeup
            // (`wiring.rs::update_pressure_plate_wakeup`).
            for (px, py) in app.wiring.take_switch_clicks() {
                app.audio.play_switch_click(
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // W4-c42 / c26671 — the weighted plates' wired door cues (same
            // `UpdatePlayers` stream: `HitSwitch` → `HitWire` →
            // `WorldGen.OpenDoor`/`CloseDoor` run synchronously in the poke).
            for (open, px, py) in app.wiring.take_door_cues() {
                app.audio.play_door_sound(
                    open,
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // The §8.2 echoes: SP discards (the netMode-0 return).
            for (n, x, y, d) in app.wiring.take_door_echoes() {
                door_echoes.push((n as u8, x, y, d));
            }
            // S1-P-i41 — the Chillemt mounts' equip cue (`Mount.cs:6359`):
            // the case-42 trackable façade, the NextFloat on the audio-only
            // stream (the `play_chillet_sound` contract).
            if let Some((sx, sy)) = p.take_chillet_sound() {
                app.audio.play_chillet_sound(sx, sy);
            }
            // W4-g10 FINAL — the Chillemt petting joy cue (`Player.cs:33657-33669`):
            // the same case-42 façade, the `pal_chillet_joy` asset.
            if let Some((sx, sy)) = p.take_petting_joy_sound() {
                app.audio.play_petting_joy_sound(sx, sy);
            }
            // W4-g10 FINAL — the PET_THE_PET achievement request
            // (`AchievementsHelper.cs:358-360`, HandleSpecialEvent(21)):
            // the row-targeted `complete_condition` (a6's shape, NOT the
            // broadcast notify_custom — research/138 keep-one). The
            // queue's production drain (the g10 host landed the request;
            // batch-L wires it beside the joy drain).
            if p.take_pet_achievement() {
                let _ = app.achievements.complete_condition("PET_THE_PET", "Do");
            }
            // S1-P-i41 / c26672 — the QuickMount no-space tink (`Player.cs:6042`)
            // now drains at the `QuickMount` slot above (beside the
            // teleport-visuals drain, ahead of the stoned transition and the
            // hurt lanes), not here.
            // W4-c14 - the petrify-transition Dig-0 (`Player.cs:25405`):
            // the same case-0 contract, both transition edges.
            // S1-P-i41 — the third-fail no-space teleport (`Player.cs:6048-6055`):
            // the forced dismount + `PlayerNoSpaceTeleport` run at the external
            // `quick_mount` slot (`update_player` head, c13348); this tail drain
            // stays as the safety net for any request queued inside the tick.
            if p.take_no_space_teleport() {
                p.player_no_space_teleport(&app.world);
                // `Shellphone_Spawn`'s fallback may queue the force-clear.
                force_clear = p.take_force_clear();
            }
            // W4-f6 wiring — the mount dust drain (`Mount.DoSpawnDust`
            // `Mount.cs:6374`/`6448`): drained at the FloorVisuals
            // slot above (audit-4 c6924) in C# order — the tick prefix
            // (Spawn/UpdateEffects) before the normal floor
            // burst, the PlayerFrame extras after it. The `FailedDismount`
            // half (`Player.cs:6043`, `DoFailedDismountDust`) drains at the
            // QuickMount slot above (c26673).
            // A05-0011 — the `Player.Teleport` effect pair (`Player.cs:37791`/
            // `:37836`) now drains at the QuickMount C# slot above (`:25068`,
            // after the no-space sound/dismount drains and before the stoned
            // edge), not here.
            // C26675 — `Main.UpdateWorld_Players`' tail (`Main.cs:18149-18154`)
            // runs after `Player.Update`/`ItemCheck`; the refill moved to
            // `frame/world.rs::players_phase` after `update_editing`.
            // W4-f48 parry wave — `ItemCheck_ManageRightClickFeatures` →
            // `_ShieldRaise` (`Player.cs:28494-28497` calls it BEFORE
            // `ItemCheckWrapped` `:28498`; body `:32000-32034`). The `:28494`
            // wrapper: `netMode != 2` collapses SP, the drill mount (type 8)
            // skips the whole feature. Running it before the Revolver roll
            // below keeps the `:32022` ready-dust draws ahead of the `:43098`/
            // `:43105` `Next(3)` exactly like the source.
            if p.mount.kind() != 8 {
                // A05-C0603 / `Player.cs:32009`: `inventory[selectedItem]` —
                // with `selectedItem == 58` that is the cursor stack
                // (`Main.mouseItem`, `:5125`), not the underlying hotbar slot.
                let held = if app.selection.cursor_selected {
                    app.mouse_item
                } else {
                    app.inventory[app.selected]
                };
                // `PlayerInput.Triggers.JustPressed.MouseRight` (`:32002`): the
                // right-button press edge — `place_prev_down` still holds LAST
                // tick's button (the editing pass refreshes it after the players
                // phase). `app.drop_right_edge` is the same edge with the
                // `mouseInterface` refusal already folded (the players-phase
                // capture).
                let mouse_right = app.drop_right_edge;
                // c26676-c26680 — `theGeneralCheck` (`Player.cs:31822`) in full:
                // selectedItem != 58, controlUseTile, releaseUseItem,
                // !controlUseItem, !mouseInterface, !CaptureManager.Active,
                // (!mouseRightRelease || !HoveringAnInteractable) and
                // !LocalPlayerHasPendingInventoryActions. `controlUseItem`/
                // `controlUseTile` are the polled inputs with the
                // `!blockMouse && !mouseInterface` gate (`TriggersSet.cs:837-867`)
                // plus the fullscreen-map zeroing (`Player.cs:24977-24978`) and
                // the CCed clear (`:25416-25425`); `tileInteractionHappened` is
                // the Player latch set by the tile-interaction pass (`:33607`)
                // and cleared while `releaseUseTile` holds (`:32241`).
                let use_ui_suppressed = app.mouse_interface_now()
                    || app.map.as_ref().is_some_and(|m| m.open)
                    || app.minimap_hover.is_some();
                let control_use_item = app.mine_down
                    && !use_ui_suppressed
                    && !app.block_mouse
                    && !p.cced();
                let control_use_tile = app.place_down
                    && !use_ui_suppressed
                    && !app.block_mouse
                    && !p.cced();
                // A05-C0605 / `Player.cs:31822` + `Main.cs:53299-53305`:
                // `!Main.mouseRightRelease` is the previous-frame hold state,
                // the port's `place_prev_down` (refreshed after the players
                // phase), NOT the press edge. On the press frame the hover
                // veto applies; on held frames it does not.
                let hovering_interactable = crate::void_lens::hovering_lens(app);
                let general_check = !app.selection.cursor_selected // A05-C0604: `selectedItem != 58`
                    && control_use_tile
                    && app.mine_released
                    && !control_use_item
                    && !app.mouse_interface_now()
                    && !p.cced()
                    && (app.place_released || !p.tile_interaction_happened)
                    && !app.capture.interface.active
                    && (app.place_prev_down || !hovering_interactable)
                    && !crate::app::clicks::local_player_has_pending_inventory_actions(app);
                // `shouldGuard` (`:32010-32013`): the general check AND the held
                // Brand of the Inferno (3823) / Bouncing Shield (4760), a
                // raisable shield, no mount, and (idle OR the right press).
                let should_guard = (general_check & matches!(held.kind, 3823 | 4760))
                    && p.has_raisable_shield
                    && !p.mount.is_active()
                    && (app.swing <= 0.0 || mouse_right);
                // The countdowns run EVERY tick (`:32014-32034`), guard or no.
                p.shield_raise_countdowns();
                let was_raised = p.shield_raised;
                let cd_req = p.try_toggling_shield(should_guard);
                if p.shield_raised && !was_raised {
                    // `:32049-32051`: itemAnimation/itemTime/reuseDelay zero
                    // (the App-owned timers; `swing_max` stays — the C# never
                    // clears itemAnimationMax here).
                    app.swing = 0.0;
                    app.item_time = 0.0;
                    app.reuse_delay = 0.0;
                }
                if cd_req > 0 {
                    // `ApplyAttackCooldown(20)` (`:44885-44891`): max, not set.
                    app.attack_cd = app.attack_cd.max(cd_req as f32 / 60.0);
                }
                // The zero-cooldown tick's handoffs: the MaxMana cue at
                // `base.Center` (`:32019`, legacy 25 — Volume/Pan only, no
                // draws) and the 10x dust-45 burst (`:32020-32026`). Per dust
                // the C# evaluates the `Next(10,16) * 0.1` scale ARGUMENT first,
                // then `Dust.NewDust`'s internal rolls — both on the
                // `UpdatePlayers` stream (the call runs inside `Player.Update`,
                // `Main.cs:18034`).
                if p.take_parry_ready_sound() {
                    let (cx, cy) = p.center();
                    // AUDIT-4 c3891: `SoundEngine.PlaySound(25, Center)` is the
                    // int overload (`SoundEngine.cs:102-108`, no GetRandomPitch)
                    // → case 25's single-voice MaxMana slot, positioned
                    // (`LegacySoundPlayer.cs:963-968`, no Stop, no draws).
                    app.audio.play_single_voice("MaxMana", cx, cy);
                }
                if let Some((ax, ay)) = p.take_parry_ready_dust() {
                    for _ in 0..10 {
                        let scale = app
                            .rngs
                            .stream(crate::app::RngKey::UpdatePlayers)
                            .next_range(10, 16) as f32
                            * 0.1;
                        let idx = app.dust.new_dust(
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                            &spawn_ctx,
                            &app.world,
                            Vec2::new(ax, ay),
                            10,
                            16,
                            45,
                            0.0,
                            0.0,
                            255,
                            tr_core::particles::Color::new(255, 100, 0, 127),
                            scale,
                        );
                        if idx == tr_core::particles::DUST_SENTINEL {
                            continue;
                        }
                        let slot = app.dust.slot_mut(idx);
                        slot.no_light = true;
                        slot.no_gravity = true;
                        slot.velocity *= 0.5;
                    }
                }
            }
            // S1-P-i14 / c26681 — the Revolver 2269 charge/decay moved into
            // `world_sim/editing.rs::update_editing` at the C# `ItemCheck`
            // position after `ItemCheck_AutoReuseLogic`/`ApplyReuseDelay`
            // (`Player.cs:43059-43108`), where `controlUseItem` is the
            // UI/blockMouse-gated input rather than raw `mine_down`.
            // W4-g66 — `PlayerFrame`'s walking-effect rolls (`Player.cs:36351-36475`)
            // and Rudolph flight trail (`:36486-36556`): C# runs the whole
            // `ItemCheckWrapped` (`:28498`) BEFORE `PlayerFrame` (`:28499`), so
            // these drains moved out of the tick closure into
            // [`drain_player_frame_dust`], called after `update_editing` (the
            // ItemCheck port) in `frame/world.rs::players_phase`.
        });
        // a13-main-01-4 — the C# advances every subsystem in ONE world tick
        // (`Main.cs:17553-17555`) and drops surplus time, never replaying a
        // backlog; `cap_backlog` matches the sibling phases (npcs/dust/liquids/
        // items use it), where `drop_backlog` reset the player accumulator to
        // zero and let the phases drift apart after a stall.
        player_step.cap_backlog();
        app.player_step = player_step;
        app.player = Some(player_owned);
        // A01-0029 — the Torch God event's `netMode == 1` SendData(4) tails
        // (`Player.cs:18182-18185` trigger, `:17967-17970` event end,
        // `:17825-17828` `EndOngoingTorchGodEvent`): re-push the `4 PlayerInfo`
        // now that the live player is back in `app` (it carries the fresh
        // `happyFunTorchTime`, `NetMessage.cs:185`).
        if live_torch_identity_push {
            app.send_player_identity_push();
        }
        // A05-C0142 — `Player.UpdateMinionTarget`'s Stardust Guardian rest-spot
        // dust ring (`Player.cs:57767-57781`, call at `:24916`) drains INSIDE
        // the live tick closure right after `p.update_minion_target` (ahead of
        // `update_with_grapple_pooled`'s RNG draws); no post-tick drain here.
        // A05-C0606 — `CommandForbiddenStorm` now runs inside the live tick
        // right after `update_minion_rest_command` with the pre-tick snapshot
        // (`run_forbidden_storm`); no tail drain here.
        let p = app.player.as_mut().expect("the player was just restored");
        // F5-R — `Player.cs:25884`'s single `CheckResearchAchievement()` per
        // tick is the `crate::research::check_research_achievement` call in
        // the armor-set tail below (App.last_research_version latch). The
        // duplicate `AchievementsManager::check_research` call was removed.
        // W4-c36 — `Player.UpdateBiomes`' reach/biome tail (`Player.cs:
        // 16792-16831`) + `BordersMovement`'s reads (`:24221-24444`):
        // the per-tick wall/zone/depth checks fire the named reach rows.
        // The pairs resolve after the player borrow releases the manager.
        let reach_rows = crate::app::achievement_hooks::reach_check(
            p,
            &app.world,
            app.scene_metrics.zone_graveyard,
        );
        for (row, cond) in reach_rows {
            let _ = app.achievements.complete_condition(row, cond);
        }
        // W4-c36 — the fall-damage LUCKY_BREAK drain (`Player.cs:25354-25357`/
        // `:25371-25374`): the bare player tick queued the event-8 test.
        if std::mem::take(&mut p.pending_lucky_break) {
            let _ = app.achievements.complete_condition("LUCKY_BREAK", "Hit");
        }
        // W4-c36 DOC-SWEEP — `Mount.SetMount`'s coffin-cart arm
        // (`Mount.cs:6375-6378`): the Coffin Minecart (MountID 38) mount
        // queued progression 32 (ROLLIN_IN_YOUR_GRAVE).
        if std::mem::take(&mut p.pending_grave_cart) {
            progression_events.push(32);
        }
        // W4-c36 — `Mount.UpdateEffects` case 10 (`Mount.cs:5019-5022`): the
        // Unicorn mount swinging the Rainbow Gun 1260 fires
        // HandleSpecialEvent(5) → RAINBOWS_AND_UNICORNS ("Use").
        // A05-C0603: the held kind reads the cursor stack when selected == 58
        // (`inventory[selectedItem]`), matching `HeldItem`.
        let held_kind = if app.selection.cursor_selected {
            app.mouse_item.kind
        } else {
            app.inventory[app.selected].kind
        };
        let unicorn_rainbow = p.mount.is_active() && p.mount.kind() == 10;
        if unicorn_rainbow && app.swing > 0.0 && held_kind == 1260 {
            let _ = app.achievements.complete_condition("RAINBOWS_AND_UNICORNS", "Use");
        }
        // W4-c36 — `ArmorSetBonuses.Benefits.Bee` (`ArmorSetBonuses.cs:23-30`):
        // the completed Bee set (2361/2362/2363) fires HandleSpecialEvent(3)
        // → NOT_THE_BEES ("Use") while the Bee Gun 1121 swings
        // (`itemAnimation > 0 && inventory[selectedItem].type == 1121`).
        // The C# runs it inside `UpdateArmorSets` (`Player.cs:25866`); the
        // port reads the same tick's post-update state here.
        // `ArmorSetBonus.QueryContext` reads `GetEffectiveArmor(0..2)`
        // (`Player.cs:16407`, `ArmorSetBonus.cs:18-24`), which supplies a
        // favourited shared loadout item when the live slot is air — use the
        // effective armor, not the raw equipped array.
        let bee_set = p.get_effective_armor(0).0.kind == 2361
            && p.get_effective_armor(1).0.kind == 2362
            && p.get_effective_armor(2).0.kind == 2363;
        if bee_set && app.swing > 0.0 && held_kind == 1121 {
            let _ = app.achievements.complete_condition("NOT_THE_BEES", "Use");
        }
        // F5-1 — this block was accidentally nested in the Bee arm above
        // (the `}` closed it 110 lines later), so the achievement tail,
        // research push, hook removal and camera ease only ran while the
        // completed Bee set + Bee Gun swung. It is the unconditional
        // `UpdateArmorSets` tail (`Player.cs:25867-25885`).
        // TRAINING_DAY (40, `:25876-25879`) is notified once at the
        // borrow-free myPlayer tail below (the duplicate push here made it
        // fire twice per tick).
        if run_pixels > 0.0 {
            // `Player.cs:28443-28446` -> `AchievementsHelper.HandleRunning`
            // (`AchievementsHelper.cs:420-423`): grounded, unmounted running
            // advances MARATHON_MEDALIST's `Move` float accumulator.
            let _ = app.achievements.notify_custom_float("Move", run_pixels);
        }
        // F5-A2 — `Player.UpdateArmorSets`' local-player achievement tail
        // (`Player.cs:25867-25885`, the `i == Main.myPlayer` block) is now
        // evaluated INSIDE `update_with_grapple_pooled`, right after the set
        // bonuses and BEFORE movement (the C# slot); its ON_FLEEK (38) /
        // MINI_ME (41) events queue on `Player.pending_progression_events`.
        // TRAINING_DAY (40) is wired at the borrow-free myPlayer tail below
        // (`Player.cs:25876-25879`, the BOTH-combat-books gate).
        progression_events.extend(p.pending_progression_events.drain(..).map(|e| e as u32));
        // W4-f30 — `Player.UpdateArmorSets`' research tail (`Player.cs:25884`):
        // `AchievementsHelper.CheckResearchAchievement()` per tick. The tracker
        // (App.research) never edits in play yet (the live sacrifice UI is
        // unported), so the LastEditId latch skips unchanged frames; the check
        // is wired and fires 45 (TRASH_COMPACTOR) once half the researchable
        // catalogue is complete. The forced EnterWorld call rides
        // `enter_loaded_world` (`Player.Hooks.EnterWorld`, `:307`).
        {
            let (fired, version) = crate::research::check_research_achievement(
                &app.research,
                app.last_research_version,
                false,
            );
            app.last_research_version = version;
            if fired {
                progression_events.push(45);
            }
        }
        // `RemoveAllGrapplingHooks` (`Player.cs:33882-33894`): the jump-off
        // kills every aiStyle-7 slot this player owns, clears the owner's
        // refused-tile set and drops the registration — the pool helper carries
        // the source's `ClearGrapplingBlacklist` + `grappling[0] = -1;
        // grapCount = 0` head (`:33884-33886`) beside the `for (i < 1000)` kill.
        //
        // The C# calls the removal from the jump-off (`:22842`), the sign
        // interaction (`:33699`), the minecart-hook launch (`:33877`) and the
        // TrackHook→cart transfer (`:22900`) — not from "the player is not
        // grappling", so a freshly fired hook survives its own tick.
        if p.release_grappling_hooks {
            p.release_grappling_hooks = false;
            let owner = app.local_id as u8;
            app.projectiles.remove_all_grappling_hooks(owner);
        }
        if app.follow_player {
            // fix/player-motion-blur: the follow target is the RAW fixed-step
            // position — the C# camera reads `LocalPlayer.Bottom + (0, gfxOffY
            // - 21) + (cameraX, cameraY) + CurrentPan` (`PlayerFocusedScreenPosition`,
            // `Main.cs:64278-64280`) with NO per-update ease (smoothing exists
            // only in the draw-time teleport transition lerp,
            // `update_camera_at_draw`). The old exponential lerp toward
            // `p.center()` dropped gfxOffY/cameraX/cameraY/CurrentPan and lagged
            // the mid-tick camera reads (aiming, `mouse_world`).
            let state = &app.camera_state;
            let bottom = Vec2::new(p.x + p.width * 0.5, p.y + p.height);
            app.camera = bottom
                + Vec2::new(0.0, p.gfx_off_y - 21.0)
                + Vec2::new(state.camera_x, state.camera_y)
                + state.current_pan;
        }
    // Drains for the queue seeds above (the whole-`App` methods the tick
    // closure and the player borrow could not call).
    for (n, x, y, d) in door_echoes {
        app.send_door_toggle(n, x, y, d);
    }
    for ev in progression_events {
        let _ = app.notify_progression_net(ev);
    }
    if npc_buff_drain {
        app.drain_npc_buff_sends();
    }
    // The `59 HitSwitch` sends (`Collision.cs:3317`/`:3331`/`:3337`/`:3360`) —
    // after the tick closure and the player borrow released `app`. The plate
    // trip's `13` (`Collision.cs:3355-3358`) goes out before its `59`s.
    if switch_player_sync {
        app.send_switch_player_state();
    }
    for (x, y) in switch_sends {
        app.send_hit_switch(x, y);
    }
    // `Collision.cs:3361-3368`: the broken row-7 plate's `17` tile-kill
    // (`kind 0`, `value 0`) follows its `59`, client-only (`Main.netMode == 1`).
    if matches!(app.net, crate::app::NetRole::Client(_)) {
        for (x, y) in switch_kills {
            app.request_edit(x, y, 0, 0);
        }
    }
    // W4-g11 union-exec — the `Player.Teleport` effect pair
    // (`Player.cs:37791`/`:37836`): the Entry effect at the OLD box, the
    // move, the Exit at the NEW box, the grants + the camera transition —
    // on the `UpdatePlayers` stream. The reachable player-tick caller (the
    // no-space / Shellphone fallback) rides style 11, which NOW fires
    // through the union dispatcher (50 Perfect dust, no sound — g61's
    // arm); the replay re-applies the (already-inline) move and owns the
    // C#-position grants (gap 6). It drains beside `force_clear` (both
    // post-step; nothing probes the spawn area between the teleport and
    // the clear).
    if let Some(req) = teleport_effect_req {
        // The Entry/style-8/Exit effects already ran inline at the queue point
        // (c26689/c26690); only the RNG-free tail drains here.
        crate::main_dust::player_teleport_after_inline_effects(app, req);
    }
    // W4-g89e — `Player.cs:25876-25879` (the `i == Main.myPlayer` block of
    // UpdateEquips): BOTH combat books used fires progression event 40
    // (`TRAINING_DAY`, `AchievementInitializer.cs:414-416`). The C# re-fires
    // every tick while both flags hold; `notify_progression` is idempotent
    // after the grant. The borrow-free tail is the port's myPlayer-block
    // position (the armor-set ammo grants above ride the same fold).
    if app.world.combat_book_was_used && app.world.combat_book_volume_two_was_used {
        let _ = app.notify_progression_net(40);
    }
    // `Spawn_ForceClearArea` (`Player.cs:38266-38380`): the same-tick
    // deferral is observation-identical — nothing probes the spawn area
    // between the teleport and this drain.
    if let Some((fx, fy)) = force_clear {
        super::editing::spawn_force_clear_area(app, fx, fy);
    }
    // Audit 4 c13024-c13030 — `NPC.RedHatSkeletron` (`NPC.cs:81371-81396`):
    // the night dungeon-bench easter egg queued by `update_sitting`
    // (`PlayerSittingHelper.cs:74-83`). The sitting tick only reads the seat
    // tile; the spawn needs the full `App` (NPC list + chat), so it drains
    // here on the same tick the C# calls it synchronously inside `Player.Update`.
    let red_hat_pending = app
        .player
        .as_mut()
        .is_some_and(|p| p.take_pending_red_hat_skeletron());
    if red_hat_pending {
        super::npcs::red_hat_skeletron(app);
    }

    // c26691 — `Player.cs:25393-25396`: `dropItemCheck` runs at the C# slot
    // at the top of the live block (ahead of the shield raise that zeroes the
    // timers, `:32049-32051`); the tail call here was removed.
    // `Player.cs:25428-25435` — the releaseThrow latch refresh at the tick
    // tail: held key → false, released → true. The check above read LAST
    // tick's value, so the edge fires once.
    // `Player.cs:43750` — `JustDroppedAnItem` clears when the drop
    // animation (`SetItemAnimation(10)`) runs out.
    if let Some(p) = app.player.as_mut() {
        // a08-w12-6 — `Player.cs:25416-25435`: the `CCed` arm clears
        // `controlThrow` first (`:25425`), and `releaseThrow = !controlThrow`
        // then latches TRUE on a CCed tick even while the key is held.
        p.release_throw = !app.control_throw || p.cced();
        if app.swing <= 0.0 {
            p.just_dropped_an_item = false;
        }
    }
    crate::chest::tick_open_at(app, pre_move_center); // `Player.HandleBeingInChestRange` (`Player.cs:25470`/:31015-31124), pre-movement center (c26693)
    // `Player.ChestChangeEvents` (`Player.cs:28994-29013`): the
    // per-tick close edge (`chest == -1`, `lastChest >= 0`) runs
    // `NPC.BigMimicSummonCheck`; the open edge arms the glow clear; the
    // `lastChest` latch lands here (once), after `tick_open`'s range close.
    crate::chest::chest_change_events(app);
    // W4-f22 — the sign range close (`Player.cs:27697-27712`) + the editSign
    // gate (`Main.cs:17613`) live in the single `sign_tick`
    // implementation (the duplicate `tick_sign_range_close` call is gone).
    crate::signs::sign_tick(app);
    if map_open {
        if !text_input {
            // The C# wraps the whole fullscreen-map input block in
            // `!drawingPlayerChat && !editSign && !editChest && !blockInput`
            // (`Player.cs:24946`); `text_input` already folds the chat/search
            // editors and the sign/chest rename keyboards.
            app.update_map_input();
        } else {
            // A09-0389 — `Main.cs:56847-56866,56894-56920`: the fullscreen-map
            // left-button drag and the scale/pos clamp are the `DrawMap` half,
            // outside the `!drawingPlayerChat` input gate, so they keep
            // running while chat/text input is open over the map.
            app.update_map_drag();
        }
    } else {
        // `Player.cs:25087-25126`: the same input block's not-fullscreen arm
        // — the `mapStyle == 1` minimap zoom keys (W4-f46 closeout census).
        app.update_minimap_zoom_keys();
    }
    // c2081 — `Player.cs:25369-25377`: while `Main.mapFullscreen`, the
    // fullscreen map scale takes ONE multiplier per update from the summed
    // `PlayerInput.ScrollWheelDelta`. Consume the queued wheel deltas once
    // here (and clear them when the map is closed).
    app.flush_map_wheel_zoom();
    // A09-0229 — `Player.cs:32085-32090`: the hotbar wheel `Select` runs once
    // per update from the summed `ScrollWheelDelta`; flush the frame queue.
    app.flush_hotbar_wheel();
    // W4-d80 — `Player.cs:25815`: the live path's sizzle play/follow (the
    // counter ticked in `update_with_grapple`'s `UpdateSunScorch` position).
    update_sizzle_audio(app);
    if !map_open {
        // `Player.cs:25087-25143` — the not-fullscreen map-key block. F5-3:
        // the fullscreen arm (`update_map_input`) must run ONCE per frame
        // (`:24950-24986` pan, `:25076-25086` zoom); the second copy here
        // doubled the pan/zoom and re-ran the drag delta.
        app.update_map_style_keys();
    }
    // c26692 — the hotbar poll (`Player.cs:25271-25360`) moved to the top of
    // the live selection block; it now precedes `dropItemCheck` (`:25393`).
}
}

/// S1-P-i54 — `Player.QuickHeal`'s H-key edge (`Player.cs:5496-5542`): the
/// drink itself is the S1-P-i37 canonical `potions::quick_heal` (the
/// keep-one reconciliation, gate V4) — the gate chain (`:5503`), the
/// chooser (`QuickHeal_GetItemToUse`, `:5544-5561`), the
/// `ItemCheck_TryStartUse` gate, the early dismount (`:5507-5510`), the
/// UseSound at `base.position` (`:5511`), the per-kind potion delay with
/// the live pStone scaling (`ApplyPotionDelay`, `:52508-52544`), the heal
/// (`ApplyLifeAndOrMana`, `:52545-52610`), the hunger reset, the buff
/// grant, the stack decrement (`:5530-5537`) and the Bottled Water
/// achievement all live there. NO item animation: `ItemCheck_TryStartUse`
/// (`:52681-52749`) only gates, it never sets itemAnimation/itemTime.
///
/// RNG order (`UpdatePlayers` stream — the call runs inside
/// `Player.Update`, `Main.cs:18034`): the UseSound's case-2 pitch draws
/// FIRST (`:5511` precedes `:5512-5514`), then the Strange Brew (3001)
/// delay roll `Next(2400, 4201)` (`:52514`), then its heal roll
/// `Next(healLife, 121)` (`:52553`), then the i-frame `NextFloat`
/// (`:52556`), then the HealEffect's two position-jitter draws
/// (`CombatText.cs:88-89`, via `:52590`). Every other potion row draws
/// only the sound + the HealEffect jitter.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::inv::EquipSlots;
    use crate::item::EMPTY_SLOT;
    use crate::player::Player;
    use crate::touch_damage::BUFF_BLEEDING;
    use tr_core::tile::FLAG_ACTIVE;
    use tr_core::wiring::WireColor;
    use tr_core::{Tile, UnifiedRandom, World};

    /// W4-e26 — the per-tick luck-input wiring in `update_player`:
    /// the SceneMetrics gnome marker (`Player.cs:16828-16831`), the
    /// LanternNight flag (`LanternNight.cs:17-27` via `RecalculateLuck`
    /// `:29389-29392`), and the carried-kinds snapshot for the clover
    /// family's first-loop scan (`Player.cs:12983-12988`).
    #[test]
    fn w4_e26_the_luck_inputs_refresh_from_the_scene_events_and_inventory() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        // The gnome marker: SceneMetrics.HasGardenGnome copies into the
        // player's +0.2 input on the tick (`:16831`).
        app.scene_metrics.has_garden_gnome = true;
        // A lantern night is up (the manual flag — `LanternsUp` ORs both).
        app.world_events.manual_lanterns = true;
        // A Lucky Clover in the grid + a Raven Feather in the ammo rows.
        app.inventory[7] = crate::item::ItemSlot {
            kind: 5574,
            name: "Lucky Clover",
            count: 1,
            prefix: 0,
        };
        app.equip.ammo[0] = crate::item::ItemSlot {
            kind: 5576,
            name: "Raven Feather",
            count: 1,
            prefix: 0,
        };
        // An EMPTY slot is the C#-normalized `type == 0` state (c26701:
        // `UpdateEquips` reads `inventory[j].type` with NO stack-count check,
        // `Player.cs:12985-12986`; the port's `carried_kinds` adds
        // `.filter(|sl| sl.count > 0)` as its own representation invariant for
        // a slot left with count 0, which C# cannot hold). Either way the
        // Wilted Clover (5575) arm must not fire.
        app.inventory[8] = EMPTY_SLOT;
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert!(p.luck_state.has_garden_gnome_nearby, "gnome copy");
        assert!(p.luck_state.lantern_night, "LanternsUp copy");
        assert!(p.carried_kinds.contains(&5574), "grid clover");
        assert!(p.carried_kinds.contains(&5576), "ammo feather");
        assert!(!p.carried_kinds.contains(&5575), "the empty slot (type 0) adds no kind");
        assert!(p.has_luck_lucky_clover, "the scan armed the clover");
        assert!(p.has_luck_raven_feather, "the scan armed the feather");
        assert!(!p.has_luck_wilted_clover, "the empty slot armed nothing");
        // The factors ride the recalculation: +0.2 gnome +0.3 lanterns
        // +0.03 clover −0.1 feather = 0.43 (f32 order per the C#).
        let mut want = 0.0_f32; // ladybug 0 + torch 0
        want += 0.3; // lantern night (`:29389-29392`)
        want += 0.2; // gnome (`:29393-29396`)
        let mut equip = 0.0_f32;
        equip += 0.03; // clover tail
        equip -= 0.1; // feather tail
        want += equip;
        assert_eq!(p.luck_state.luck.to_bits(), want.to_bits(), "luck {}", p.luck());
        // Morning clears the lanterns (`CheckMorning` `:29-40` — the
        // scheduler ran); the next tick's copy drops the +0.3.
        crate::world_events::check_morning_lanterns(&mut app.world_events);
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert!(!p.luck_state.lantern_night, "the flag copy refreshes");
    }

    /// L3-6 — `PlayerInput.cs:1495-1497` + `PlayerInput.cs:1516-1519`: while the
    /// chat owns the keyboard (`WritingText`) the C# clears the whole pressed
    /// list every update, so a movement key held BEFORE the chat opened must
    /// not move the player. Releasing the field makes the still-held key live
    /// again on the next tick.
    #[test]
    fn l3_6_a_held_key_does_not_move_while_the_chat_is_open() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        // Hold D, then open the chat with Enter (the live key path).
        app.keys.insert(KeyCode::KeyD);
        assert!(app.chat_key(KeyCode::Enter, None), "Enter opens the chat");
        assert!(app.chat.open);
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert!(!p.control_right, "the held D is inert while typing");
        let vx_typing = p.vx;
        // Submit/close (empty text just closes); the still-held D drives again.
        assert!(app.chat_key(KeyCode::Enter, None), "Enter closes the chat");
        assert!(!app.chat.open);
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert!(p.control_right, "the held D is live again after the chat");
        assert!(
            p.vx.abs() > vx_typing.abs(),
            "the player accelerates again after the chat closes"
        );
    }

    /// A01-0047 — `Player.Ghost` (`Player.cs:6712-6725`): the five flight
    /// controls are copied from the live triggers ONLY while no text input
    /// owns the keyboard (`!drawingPlayerChat && !editSign && !editChest &&
    /// !blockInput`); otherwise they are zeroed. The world-sim folds that gate
    /// into `raw_input` (`!text_input`, `player_input` -> all-false under the
    /// chat/sign/chest/search editors), so a hardcore ghost with the chat open
    /// holds still instead of flying.
    #[test]
    fn a01_0047_ghost_input_is_gated_by_text_modal_state() {
        let mut app = flow_app(None, vec![], vec![]);
        // The 640 px `Player.Ghost` world-margin clamps (`Player.cs:6811`)
        // need a world taller than 2x640 px (the 8x8 flow stub would pin the
        // ghost to the bottom margin and zero its vy).
        app.world = World::new("ghost".into(), 200, 200);
        app.player = Some(Player::spawn(&app.world));
        {
            let p = app.player.as_mut().unwrap();
            p.ghost = true;
            p.dead = true;
        }
        // Jump held in the open: the ghost climbs.
        app.keys.insert(KeyCode::Space);
        update_player(&mut app, 1.0 / 60.0);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.control_jump, "raw Jump reaches the ghost controls");
            assert!(p.vy < 0.0, "the ghost climbs while Jump is held: vy={}", p.vy);
        }
        // Chat open (`Main.drawingPlayerChat`): the gate zeroes the controls
        // and the ghost only coasts (vy decays x0.9 instead of accelerating).
        assert!(app.chat_key(KeyCode::Enter, None), "Enter opens the chat");
        assert!(app.chat.open);
        update_player(&mut app, 1.0 / 60.0);
        {
            let p = app.player.as_ref().unwrap();
            assert!(
                !p.control_jump
                    && !p.control_up
                    && !p.control_down
                    && !p.control_left
                    && !p.control_right,
                "modal chat zeroes all five ghost flight controls"
            );
            assert!(
                p.vy > -0.2,
                "the ghost coasts to rest instead of accelerating while chat is open: vy={}",
                p.vy
            );
        }
    }

    /// DW-4.1 (the players group) + DW-4.4: the touch-damage rolls draw the
    /// `UpdatePlayers` stream — one `update_player` tick standing on spikes
    /// spends `DamageVar`'s draw and then the landing-hit's bleeding duration
    /// `Next(600, 1200)` (`Player.cs:29222` + `:29236-29237` — the S1-E-13a
    /// burning/bleeding arm rides the same `Main.rand`, here the
    /// `UpdatePlayers` swap, `Player.cs:27801-27809`, `Main.cs:18034`), the
    /// landed HP and the buff duration match the twin replay, and no other
    /// stage stream moves (the pass's isolation). The twin opens with the
    /// `CheckCrackedBrickBreak` pair (`Player.cs:23490-23561`) `move_vanilla`
    /// draws ahead of the touch pass.
    #[test]
    fn test_dw_4_1_the_touch_roll_draws_the_update_players_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        // The touch_damage.rs rig shape: a deep world with a 3x3 spike block
        // the player's box stands in.
        app.world = World::new("spikes".into(), 40, 200);
        app.world.compute_column_surface();
        for x in 10..13 {
            for y in 30..33 {
                let i = app.world.index(x, y);
                app.world.tiles[i] = Tile {
                    kind: crate::touch_damage::SPIKE,
                    ..Default::default()
                };
                app.world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut p = Player::spawn(&app.world);
        p.x = 11.0 * 16.0;
        p.y = 30.0 * 16.0 - 30.0;
        app.player = Some(p);
        // Every stream starts pristine at the world seed (flow_app's seed 0).
        for key in RngKey::ALL {
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine",
                key.name()
            );
        }
        let hp_0 = app.player.as_ref().unwrap().hp;
        update_player(&mut app, 1.0 / 60.0);

        // audit-4 c26669 — the twin in C# order: `ApplyTouchDamage` runs `Hurt`
        // INLINE (`Player.cs:29223`) and only then rolls the bleeding duration
        // (`Main.rand.Next(600, 1200)`, `:29236`). `Hurt`'s draws on the same
        // stream are: the hurt combat text's jitter pair (`CombatText.cs:88-89`,
        // the player's box), the case-1 hurt-sound slot pick
        // (`LegacySoundPlayer.cs:505`, `Next(0, 3)`) and the hit-dust loop
        // (`num2 / statLifeMax2 * 100` = 60 type-5 particles, each one
        // `NextFloat` plus `Dust.NewDust`'s internal rolls). All off the
        // pristine seed-0 stream.
        // BEFORE the touch pass the tick's `move_vanilla` has already spent
        // `CheckCrackedBrickBreak`'s two `Main.rand.Next(2, 12)` rolls
        // (`Player.cs:23490-23561`, inside `:28231-28238`: every in-world
        // non-shimmering tick), so the spike's rolled 60 is the third sample.
        let mut expect = UnifiedRandom::new(0);
        let _ = expect.next_range(2, 12);
        let _ = expect.next_range(2, 12);
        let expected_dmg = tr_core::damage::damage_var(&mut expect, 60.0, 0.0);
        let p_now = app.player.as_ref().unwrap();
        let _ = expect.next_range(
            -((p_now.width * 0.5) as i32),
            (p_now.width * 0.5) as i32 + 1,
        );
        let _ = expect.next_range(
            -((p_now.height * 0.5) as i32),
            (p_now.height * 0.5) as i32 + 1,
        );
        let _expected_hit_slot = expect.next_range(0, 3);
        let twin_ctx = app.spawn_ctx();
        let mut twin_dust = tr_core::particles::DustPool::new();
        // `Player.cs:38908` — `num24 = num2 / (double)statLifeMax2 * 100.0`
        // where `num2` is the C# `CalculateDamagePlayersTake` result (the
        // damage this hit dealt, here the `damage_var` roll), not the raw 60.
        let dust_count = expected_dmg as f64 / p_now.stat_life_max2.max(1) as f64 * 100.0;
        let mut num23 = 0.0f64;
        while num23 < dust_count {
            let _ = expect.next_float();
            let _ = twin_dust.new_dust(
                &mut expect,
                &twin_ctx,
                &app.world,
                glam::Vec2::new(p_now.x, p_now.y),
                p_now.width as i32,
                p_now.height as i32,
                5,
                0.0,
                -2.0,
                0,
                tr_core::particles::Color::default(),
                1.0,
            );
            num23 += 1.0;
        }
        // The bleeding arm's duration roll — AFTER the inline Hurt draws.
        let expected_bleed = expect.next_range(600, 1200);
        // c26681 — the Revolver `Next(3)` decay now runs in `update_editing`
        // (`ItemCheck`), not in this `update_player`-only drain.
        assert_eq!(
            app.player.as_ref().unwrap().hp,
            hp_0 - expected_dmg,
            "the spike's rolled 60 landed through the same draws"
        );
        let slot = app
            .player
            .as_ref()
            .unwrap()
            .buffs
            .find_buff_index(BUFF_BLEEDING)
            .expect("the spike's bleeding landed");
        assert_eq!(
            app.player.as_ref().unwrap().buffs.buff_time[slot],
            expected_bleed,
            "the bleeding duration is the same stream's second draw"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the DamageVar + bleeding + hurt-slot draws on UpdatePlayers"
        );
        // The isolation: no other stage stream moved.
        for key in RngKey::ALL {
            if key == RngKey::UpdatePlayers {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
    }

    /// A02-0019 — `Player.Update_NPCCollision` (`Player.cs:27801`,
    /// `:31613-31729`) runs inside the PLAYER phase (`UpdateWorld_Players`
    /// under `SwapRandom("UpdatePlayers")`, `Main.cs:18034-18037`) BEFORE
    /// `UpdateWorld_NPCs` (`:18047-18050`): the contact rolls (`Main.DamageVar`,
    /// `Hurt`, `StatusFromNPC`) ride the `UpdatePlayers` stream, the
    /// `Player.Hurt` tail drains inline in that phase, and the NPC pass itself
    /// never applies contact damage.
    #[test]
    fn a02_0019_contact_damage_runs_in_the_player_phase_on_update_players() {
        let build = || {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = World::new("contact".into(), 400, 240);
            let mut p = Player::spawn(&app.world);
            p.x = 1000.0;
            p.y = 1000.0;
            p.immune = false;
            p.immune_time = 0;
            p.hurt_cd = 0.0;
            app.player = Some(p);
            // A hostile NPC overlapping the player: fixed 20 contact damage,
            // gravity off so its AI does not sink away from the player box.
            let mut npc = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 1000.0, 1000.0, 1, 0.0);
            npc.hp = npc.max_hp;
            npc.friendly = false;
            npc.live_no_gravity = true;
            npc.damage_override = Some(20);
            app.npcs.push(npc);
            app.rngs = crate::app::rng::NamedRngs::new(11);
            app
        };
        // Player phase: the contact pass runs here and lands the hit.
        let mut app = build();
        let hp0 = app.player.as_ref().unwrap().hp;
        let players_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let npcs_before = app.rngs.stream(RngKey::UpdateNpcs).clone();
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.player.as_ref().unwrap().hp < hp0,
            "contact damage lands in the player phase"
        );
        assert_ne!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            players_before,
            "the contact rolls draw from UpdatePlayers"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateNpcs),
            npcs_before,
            "UpdateNPCs is untouched by the player-phase contact"
        );
        assert!(
            app.player.as_mut().unwrap().take_hurt_text().is_none(),
            "the Player.Hurt tail drained inline in the player phase"
        );
        // NPC phase alone: the same overlapping NPC causes no contact damage.
        let mut npc_only = build();
        let hp1 = npc_only.player.as_ref().unwrap().hp;
        crate::world_sim::npcs::update_npcs(&mut npc_only, 1.0 / 60.0);
        assert_eq!(
            npc_only.player.as_ref().unwrap().hp,
            hp1,
            "UpdateNPCs no longer applies Player.Update_NPCCollision"
        );
    }

    /// The ammo-mastery test rig: a plain standing player in an empty world,
    /// with one tick of `update_player`'s fixed step available.
    fn ammo_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("ammo".into(), 64, 48);
        app.player = Some(Player::spawn(&app.world));
        app
    }

    /// One tick of the pass (the stepper runs its closure once per 1/60 s).
    fn tick_ammo(app: &mut App) {
        update_player(app, 1.0 / 60.0);
    }
    /// F5-1 — the `UpdateArmorSets` tail (achievement checks, research push,
    /// `CheckResearchAchievement`, camera ease) must run EVERY tick. It used to
    /// sit inside the `NOT_THE_BEES` Bee-set arm, so the tail was skipped
    /// unless the full Bee set + Bee Gun were active. The hook-removal flag is
    /// NOT part of the C# `UpdateArmorSets` tail (`Player.cs:25867-25885`):
    /// `RemoveAllGrapplingHooks` is called from the jump-off (`:22842`), the
    /// sign interaction (`:33699`), the minecart hook launch (`:33877`) and the
    /// TrackHook→cart transfer (`:22900`).
    #[test]
    fn f5_1_the_armor_tail_runs_without_the_bee_set() {
        let mut app = ammo_app();
        let owner = app.local_id as u8;
        let (cx, cy) = app.player.as_ref().unwrap().center();
        app.projectiles.spawn_hook(
            crate::projectile::HOOK,
            Vec2::new(cx, cy),
            Vec2::new(cx, cy + 160.0),
            16.0,
            0,
            0.0,
            owner,
            1,
        );
        assert_eq!(
            app.projectiles.hook_counts(owner),
            (1, 0),
            "a live aiStyle-7 hook owned by the local player"
        );
        app.player.as_mut().unwrap().release_grappling_hooks = true;
        tick_ammo(&mut app);
        assert!(
            !app.player.as_ref().unwrap().release_grappling_hooks,
            "the flag drained on the tick"
        );
        assert_eq!(
            app.projectiles.hook_counts(owner),
            (0, 0),
            "the tick removed the local player's grappling hook"
        );
    }

    /// F5-2 — `TriggersSet.cs:786-790`: `Up` copies to `controlUp`, `Jump`
    /// to `controlJump`; no vanilla line makes Up jump. Default `W` (`cUp`)
    /// must not set `PlayerInput.jump`.
    #[test]
    fn f5_2_up_does_not_jump_and_jump_does() {
        let mut app = ammo_app();
        let binds = crate::input_map::default_binds();
        app.keys.clear();
        app.keys.insert(KeyCode::KeyW);
        let input = player_input(&app, &binds, false, false, false, false);
        assert!(input.up, "W is controlUp");
        assert!(!input.jump, "W must not feed controlJump");
        app.keys.insert(KeyCode::Space);
        let input = player_input(&app, &binds, false, false, false, false);
        assert!(input.jump, "Space is controlJump");
    }

    /// c26567 — `Player.cs:25036-25040`: Left+Right cancel each other.
    #[test]
    fn c26567_left_and_right_cancel_each_other() {
        let mut app = ammo_app();
        app.keys.clear();
        app.keys.insert(KeyCode::KeyA);
        app.keys.insert(KeyCode::KeyD);
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(
            !p.control_left && !p.control_right,
            "A+D is neutral, not left"
        );
    }

    /// F5-3 — `update_map_input` (`Player.cs:24950-24986` pan,
    /// `:25076-25086` zoom) applies ONE pan step per frame. The duplicate
    /// world-sim call doubled it (and re-ran the drag delta).
    #[test]
    fn f5_3_fullscreen_map_pan_is_applied_once_per_tick() {
        let mut app = ammo_app();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        {
            let m = app.map.as_mut().unwrap();
            m.open = true;
            m.scale = 8.0; // step = 16 / 8 = 2 tiles per call
            m.pos = [20.0, 20.0];
        }
        app.keys.clear();
        app.keys.insert(KeyCode::KeyS); // `cDown`
        tick_ammo(&mut app);
        let m = app.map.as_ref().unwrap();
        assert!(
            (m.pos[1] - 22.0).abs() < 1e-4,
            "one 2-tile pan step, not two: {}",
            m.pos[1]
        );
    }

    /// F5-4 — the `UpdateBuffs` accessory/imbue arms run INSIDE the tick
    /// before movement/regen (`Player.cs:25747` < `:25814` < `:26161`). The
    /// Rabid (148) `Next(0, 1200)` is the tick's first draw here; before the
    /// fix the arm lived at the world-sim's post-movement seam and this call
    /// never armed it.
    #[test]
    fn f5_4_rabid_arm_runs_inside_the_tick_before_movement() {
        struct RecordRng {
            calls: Vec<(i32, i32)>,
        }
        impl tr_core::loot::DropRng for RecordRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.calls.push((min, max));
                if (min, max) == (0, 1200) {
                    0 // the Rabid trigger
                } else {
                    5
                }
            }
            fn next_float(&mut self) -> f32 {
                0.0
            }
        }
        let world = World::new("f5-4".into(), 64, 48);
        let mut p = Player::spawn(&world);
        p.buffs.add_buff(148, 600);
        let mut rng = RecordRng { calls: Vec::new() };
        let mut pool = crate::projectile::ProjectilePool::default();
        p.update_with_grapple_pooled(
            &mut crate::player::WorldHandle::Shared(&world),
            PlayerInput::default(),
            &[],
            false,
            false,
            false,
            None,
            &mut rng,
            &mut [],
            None,
            true,
            Some(&mut pool),
            None,
            None,
            None,
            None,
            true,
        );
        assert!(p.rabid, "the accessory arm ran in-tick");
        assert!(
            (p.melee_damage - 1.2).abs() < 1e-6,
            "the Rabid +0.2 all-class damage"
        );
        assert!(
            p.buffs.find_buff_index(35).is_some(),
            "the triggered debuff (Silenced roll 5) landed"
        );
        assert_eq!(
            rng.calls.first().copied(),
            Some((0, 1200)),
            "the Rabid draw precedes every movement/regen draw"
        );
    }

    /// F5-4 — `UpdateLifeRegen`/`UpdateManaRegen` (`Player.cs:26161`/
    /// `:26179`) run INSIDE the tick before movement. Before the split fix
    /// this direct `update_with_grapple` call left the regen line parked.
    #[test]
    fn f5_4_regen_runs_inside_the_tick() {
        let world = World::new("f5-4r".into(), 64, 48);
        let mut p = Player::spawn(&world);
        p.mana = 10;
        p.mana_max = 200;
        p.regen.mana_regen_delay = 0.0;
        let mut pool = crate::projectile::ProjectilePool::default();
        p.update_with_grapple_pooled(
            &mut crate::player::WorldHandle::Shared(&world),
            PlayerInput::default(),
            &[],
            false,
            false,
            false,
            None,
            &mut UnifiedRandom::default(),
            &mut [],
            None,
            true,
            Some(&mut pool),
            None,
            None,
            None,
            None,
            true,
        );
        assert!(
            p.regen.mana_regen > 0 || p.regen.mana_regen_count > 0,
            "the regen machine ran inside update_with_grapple"
        );
    }

    /// W4-f49 R3 step 4 — the LIFTED regen tick runs at the wiring seam:
    /// `update_survival` left `update_with_grapple` (its old position read
    /// the PREVIOUS tick's reset-zeroed nebula tier — the f12 wiring's
    /// scan + `fold_orb` bridge land after the movement wrapper), and the
    /// world-sim pass now calls it AFTER `update_summon_buff_arms` (the
    /// `:25747` scan position where f12's `update_buff_frame` hooks) and
    /// BEFORE the accessory pass — the C# `UpdateLifeRegen` `:26161` /
    /// `UpdateManaRegen` `:26179` order. The witness drives the real pooled
    /// tick with a level-1 Nebula Mana buff (176): the `fold_orb` bridge lands
    /// at `update_buff_frame` and the lifted read sees it the SAME tick (six
    /// tier-1 ticks grant one mana point), where the pre-lift position would
    /// have read the reset's zero.
    #[test]
    fn w4_f49_the_lifted_regen_tick_runs_after_the_wiring_seam() {
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            p.mana = 10;
            p.mana_max = 200;
            p.regen.mana_regen_delay = 0.0; // the regen line LIVE
        }
        // The lift's presence proof: the normal regen line only moves
        // inside `update_survival` — if the pass dropped the call, the
        // delay/count stay parked. One pass tick spends the delay
        // countdown (`:19530-19542`) and derives the regen line.
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(
            p.regen.mana_regen > 0 || p.regen.mana_regen_count > 0,
            "the lifted update_survival ran INSIDE the pass"
        );
        assert_eq!(
            p.regen.nebula_mana_counter, 0,
            "no buff, no bridge: the tier-0 arm zeroes (:19583)"
        );
        // The bridged-tier shape: a real pooled tick (`projectiles = Some`) with
        // a level-1 Nebula Mana buff (176) in the bar — `update_buff_frame`'s
        // orb arm folds `nebula_level_mana = 1` BEFORE the lifted
        // `update_survival_regen` read (`UpdateBuffs` `Player.cs:25747` →
        // `UpdateLifeRegen` `:26161` / `UpdateManaRegen` `:26179`), so the
        // same-tick counter accrues: six tier-1 ticks grant one point.
        let mut q = ammo_app();
        {
            let p = q.player.as_mut().unwrap();
            p.mana = 10;
            p.mana_max = 200;
            p.regen.mana_regen_delay = 1000.0;
            p.buffs.add_buff(176, 600); // Nebula Mana tier 1
        }
        for _ in 0..6 {
            tick_ammo(&mut q);
        }
        let p = q.player.as_ref().unwrap();
        assert_eq!(p.mana, 11, "the lifted read fed the 6-counter grant");
        assert_eq!(p.regen.nebula_mana_counter, 0);
    }
    /// W4-g89e — `Player.cs:25876-25879`: BOTH combat books used fires
    /// progression event 40 (`TRAINING_DAY`, `AchievementInitializer.cs:414-416`).
    /// One book alone does not fire; both together grant on the tick.
    #[test]
    fn w4_g89e_both_combat_books_fire_the_training_day_progression() {
        let mut app = ammo_app();
        app.world.combat_book_was_used = true;
        tick_ammo(&mut app);
        assert_eq!(
            app.achievements.notify_progression(40),
            Some("TRAINING_DAY"),
            "one book alone did not grant — the condition is still open"
        );
        // Reset: a fresh manager, both flags — the tick itself grants.
        let mut app = ammo_app();
        app.world.combat_book_was_used = true;
        app.world.combat_book_volume_two_was_used = true;
        tick_ammo(&mut app);
        assert_eq!(
            app.achievements.notify_progression(40),
            None,
            "the tick already granted TRAINING_DAY (`:25697`)"
        );
    }

    /// S1-P-i53 — the buff-bar cancel drains for a LIVING player: the drain
    /// used to sit inside the `p.dead` branch, so an alive player's removal
    /// requests were never applied (`Main.DrawBuffIcon`'s cancel,
    /// `Main.cs:44491-44494`, has no dead gate). A queued non-debuff slot
    /// dels on the tick; a queued debuff refuses and stays.
    #[test]
    fn s1_p_i53_the_alive_player_drains_the_buff_cancel_requests() {
        let mut app = ammo_app();
        let p = app.player.as_mut().unwrap();
        assert!(!p.dead);
        p.buffs.add_buff(5, 3600); // Ironskin — removable
        p.buffs.add_buff(20, 3600); // Poisoned — a debuff
        let iron = p.buffs.find_buff_index(5).unwrap();
        let poison = p.buffs.find_buff_index(20).unwrap();
        app.buff_removals.push(poison);
        app.buff_removals.push(iron);
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.buffs.find_buff_index(5), None, "the alive cancel landed");
        assert!(
            p.buffs.find_buff_index(20).is_some(),
            "the debuff refusal (`Main.cs:44518`)"
        );
        assert!(app.buff_removals.is_empty(), "the queue drained");
    }

    /// S1-P-i53 — the drain feeds `miscEquips[0..2].buffType` into the
    /// `TryRemovingBuff_CheckBuffHideMisc` arms (`Main.cs:44525-44526`,
    /// `:44535-44548`): cancelling the equipped vanity pet's buff sets
    /// `hideMisc[0]`. The pet item 603 (Carrot) grants buff 40 (the registry
    /// row's `buff_type`; `Item.cs`'s case 603).
    #[test]
    fn s1_p_i53_the_drain_hides_the_equipped_pet_on_cancel() {
        let mut app = ammo_app();
        let pet_buff = crate::registry::get(603).unwrap().buff_type;
        assert!(pet_buff > 0, "the registry carries the pet's buff");
        app.equip.misc_equips[0] = ItemSlot {
            kind: 603,
            name: crate::registry::name(603),
            count: 1,
            prefix: 0,
        };
        let p = app.player.as_mut().unwrap();
        p.buffs.add_buff(pet_buff, 3600);
        let slot = p.buffs.find_buff_index(pet_buff).unwrap();
        app.buff_removals.push(slot);
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(p.hide_misc[0], "the pet visual hid (`:44546`)");
        assert!(!p.hide_misc[1]);
        assert_eq!(p.buffs.find_buff_index(pet_buff), None);
    }

    /// S1-P-i53 — the cancel draws NO RNG: every arm is state-only
    /// (`TryRemovingBuff`, `DelBuff`, `CheckBuffHideMisc` — none draws), so
    /// a tick with a queued Ironskin cancel leaves every stage stream at
    /// the same position as the twin tick with no queue (Ironskin grants
    /// defense only — no draw-bearing behaviour differs between the twins).
    #[test]
    fn s1_p_i53_the_buff_cancel_draws_no_rng() {
        let mut app = ammo_app();
        let mut twin = ammo_app();
        for a in [&mut app, &mut twin] {
            a.player.as_mut().unwrap().buffs.add_buff(5, 3600);
        }
        let slot = app.player.as_ref().unwrap().buffs.find_buff_index(5).unwrap();
        app.buff_removals.push(slot);
        tick_ammo(&mut app);
        update_player(&mut twin, 1.0 / 60.0);
        assert_eq!(app.player.as_ref().unwrap().buffs.find_buff_index(5), None);
        for key in RngKey::ALL {
            assert_eq!(
                *app.rngs.stream(key),
                *twin.rngs.stream(key),
                "{} — the cancel added no draws",
                key.name()
            );
        }
    }

    /// W4-g53 doc-sweep — `Player.cs:25089-25126`: the minimap zoom keys
    /// multiply ×1.025/×0.975 per tick while held (NOT the fullscreen's
    /// 1.05/0.95) and the alpha keys step ±0.015, with NO clamp in the tick;
    /// the 0.2..3 / 0.01..1 clamps with write-back live in `Main.DrawMap`
    /// (`Main.cs:57031-57046`, `WorldMap::clamp_minimap_axis`). The zoom/alpha
    /// rows live in `update_minimap_zoom_keys` (the f46 split); the Tab-style
    /// cycle is the other function.
    #[test]
    fn g53_the_minimap_keys_step_the_scale_and_alpha_with_the_clamps() {
        let mut app = ammo_app();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.map_style = 1;
        // ZoomIn held: 1.05 × 1.025 per tick.
        app.keys.insert(KeyCode::NumpadAdd);
        app.update_minimap_zoom_keys();
        let m = app.map.as_ref().unwrap();
        assert!((m.minimap_scale - 1.05 * 1.025).abs() < 1e-6);
        // ZoomOut held: × 0.975.
        app.keys.clear();
        app.keys.insert(KeyCode::NumpadSubtract);
        app.update_minimap_zoom_keys();
        let m = app.map.as_ref().unwrap();
        assert!((m.minimap_scale - 1.05 * 1.025 * 0.975).abs() < 1e-6);
        // AlphaDown held: −0.015 per tick; the tick leaves it raw (< 0.01).
        app.keys.clear();
        app.keys.insert(KeyCode::PageDown);
        for _ in 0..205 {
            app.update_minimap_zoom_keys();
        }
        let raw_alpha = app.map.as_ref().unwrap().minimap_alpha;
        assert!(
            raw_alpha < 0.01,
            "the tick adds/subtracts only; no clamp (raw {raw_alpha})"
        );
        // AlphaUp: back up, raw above 1 without a drawn frame.
        app.keys.clear();
        app.keys.insert(KeyCode::PageUp);
        for _ in 0..220 {
            app.update_minimap_zoom_keys();
        }
        let raw_alpha = app.map.as_ref().unwrap().minimap_alpha;
        assert!(raw_alpha > 1.0, "the tick does not cap alpha (raw {raw_alpha})");
        // The zoom keys keep multiplying; on the draw path `DrawMap` writes
        // the clamps BACK (`Main.cs:57031-57046`: `< 0.2 -> 0.2`, `> 3 -> 3`;
        // alpha `0.01..1`), so the stored value saturates at 3.0 / 0.01 / 1.0.
        app.keys.clear();
        app.keys.insert(KeyCode::NumpadAdd);
        for _ in 0..200 {
            app.update_minimap_zoom_keys();
        }
        let raw = app.map.as_ref().unwrap().minimap_scale;
        assert!(raw > 3.0, "the tick leaves the stored scale raw (raw {raw})");
        let m = app.map.as_mut().unwrap();
        m.clamp_minimap_axis(); // the `DrawMap` write-back
        assert_eq!(m.minimap_scale, 3.0, "the DrawMap write-back saturates the stored scale");
        assert_eq!(m.minimap_alpha, 1.0, "the DrawMap write-back caps the stored alpha");
        m.minimap_alpha = -1.0;
        m.clamp_minimap_axis();
        assert_eq!(m.minimap_alpha, 0.01, "the DrawMap write-back floors the alpha");
        assert_eq!(crate::ui::minimap::clamp_minimap_scale(raw), 3.0);
    }

    /// W4-g53 doc-sweep — `Player.cs:25127-25143`: the MapStyle trigger
    /// (Tab) cycles `Main.mapStyle` 0→1→2→0 on the `releaseMapStyle` press
    /// latch with sound 12 — held frames never re-cycle.
    #[test]
    fn g53_the_tab_key_cycles_the_map_style_once_per_press() {
        let mut app = ammo_app();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.map_style = 1;
        app.release_map_style = true; // the released-frame arm
        let played = app.audio.played_count();
        app.keys.insert(KeyCode::Tab);
        app.update_map_style_keys();
        assert_eq!(app.map_style, 2, "1 → 2");
        assert!(app.audio.played_count() > played, "PlaySound(12)");
        assert!(!app.release_map_style);
        app.update_map_style_keys();
        assert_eq!(app.map_style, 2, "held frames never re-cycle");
        app.keys.clear();
        app.update_map_style_keys(); // release re-arms
        assert!(app.release_map_style);
        app.keys.insert(KeyCode::Tab);
        app.update_map_style_keys();
        assert_eq!(app.map_style, 0, "2 → 0 (`> 2` wraps)");
        app.keys.clear();
        app.update_map_style_keys();
        app.keys.insert(KeyCode::Tab);
        app.update_map_style_keys();
        assert_eq!(app.map_style, 1, "0 → 1");
    }

    /// S1-E-34 — the F3 debug god mode is a PORT-ONLY flag (there is no
    /// `debugGodMode` in C#): `creative_god_mode` is refreshed solely from the
    /// Journey `GodmodePower` (`Player.cs:18890` clears, `:25674-25677` sets),
    /// so with the power off it stays false. The debug flag is ORed at the
    /// god-mode gates instead (`Hurt` `:38555-38558`, `KillMe`
    /// `:39188-39191`, `Update_NPCCollision`, the pool refill).
    #[test]
    fn s1_e_34_the_debug_god_mode_swallows_the_hit_with_the_power_off() {
        let mut app = ammo_app();
        app.player.as_mut().unwrap().debug_god_mode = true;
        let p = app.player.as_mut().unwrap();
        p.hp = 5;
        p.mana = 0;
        p.breath = 0;
        p.hurt_cd = 0.0;
        tick_ammo(&mut app);
        // The pools refill belongs to `Main.UpdateWorld_Players`' tail
        // (`Main.cs:18149-18154`), after `Player.Update`/`ItemCheck`: the
        // frame tick calls `refill_creative_god_mode` there
        // (`app/frame/world.rs`, the same seam the journey-godmode witness
        // below replays), not inside `update_player`.
        app.player.as_mut().unwrap().refill_creative_god_mode();
        let p = app.player.as_ref().unwrap();
        assert!(
            !p.creative_god_mode,
            "C# creativeGodMode comes only from GodmodePower (off here)"
        );
        assert_eq!(p.hp, p.max_hp, "the debug-god pool refill still runs");
        let p = app.player.as_mut().unwrap();
        p.hurt_cd = 0.0;
        p.immune = false;
        assert!(
            !p.hurt(10, 0.0, &mut tr_core::UnifiedRandom::default(), true),
            "the separate debug-god gate swallows the hit"
        );

        // Off again: the hit path is live while creative_god_mode stays false.
        app.player.as_mut().unwrap().debug_god_mode = false;
        let p = app.player.as_mut().unwrap();
        p.hurt_cd = 0.0;
        p.immune = false;
        assert!(
            p.hurt(10, 0.0, &mut tr_core::UnifiedRandom::default(), true),
            "with the debug flag off the hit lands"
        );
        tick_ammo(&mut app);
        assert!(!app.player.as_ref().unwrap().creative_god_mode);
    }

    #[test]
    fn s1_c_7_the_cuffs_mana_text_drains_into_the_combat_pool() {
        // `Player.ManaEffect` (`Player.cs:4520-4529`) — the cuffs' queued
        // amount spawns one `CombatText.NewText(playerRect, HealMana, amount)`
        // (`:4522`) with the placement draws on the `UpdatePlayers` stream.
        let mut app = ammo_app();
        // The tick copies `app.equip.armor` into `p.equipped` (`Player.cs:13002-13013`).
        app.equip.armor[3].kind = 1595;
        tick_ammo(&mut app); // the fold arms magicCuffs
        assert!(app.player.as_ref().unwrap().magic_cuffs);
        {
            let p = app.player.as_mut().unwrap();
            p.mana = 0;
            p.mana_max = 100;
            p.hurt_cd = 0.0;
            p.immune = false;
            assert!(p.hurt(20, p.x + 100.0, &mut UnifiedRandom::new(0), true));
        }
        let before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        tick_ammo(&mut app);
        assert_eq!(app.player.as_ref().unwrap().mana, 20);
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active && t.color == crate::combat_text::HEAL_MANA)
            .expect("the HealMana text spawned");
        assert_eq!(t.text, "20");
        assert_eq!(t.color, crate::combat_text::HEAL_MANA);
        assert!(!t.crit && !t.dot);
        // The spawn's two placement `Next` rolls (`CombatText.cs:88-89`) drew
        // the player-tick stream — nothing else moved.
        assert_ne!(*app.rngs.stream(RngKey::UpdatePlayers), before);
        for key in RngKey::ALL {
            if key == RngKey::UpdatePlayers {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
        // `Player.Hurt` also spawns its own damage text (`:38738`), so both
        // entries are active; select/count only the HealMana ones.
        assert_eq!(
            app.combat_texts
                .iter()
                .filter(|t| t.active && t.color == crate::combat_text::HEAL_MANA)
                .count(),
            1,
            "one HealMana entry"
        );
        assert!(
            app.combat_texts.iter().filter(|t| t.active).count() >= 2,
            "Hurt's HealMana + damage texts both spawned"
        );
        // A one-shot: the next tick without a new hurt adds no HealMana text.
        let active_before = app.combat_texts.iter().filter(|t| t.active).count();
        tick_ammo(&mut app);
        assert_eq!(
            app.combat_texts
                .iter()
                .filter(|t| t.active && t.color == crate::combat_text::HEAL_MANA)
                .count(),
            1,
            "the queued amount drained exactly once"
        );
        assert!(
            app.combat_texts.iter().filter(|t| t.active).count() <= active_before,
            "no new text spawned on the idle tick"
        );
    }

    /// W4-d79 / audit-4 c19578 — the full-mana refill drain
    /// (`Player.cs:19662-19673`): the flag4-gated trigger rolls the 5×
    /// `Next(20, 26)` scale draws INLINE inside `update_mana_regen` at the C#
    /// point (the player tick, before the movement tail); the drain plays the
    /// unpositioned case-25 chime (draw-free) and runs only the 5×6 `NewDust`
    /// internals on `UpdatePlayers`, then the tick's own revolver-decay
    /// `Next(3)` — the twin replays the whole spend. Every other stage stream
    /// stays pristine.
    #[test]
    fn w4_d79_the_mana_refill_drains_the_chime_and_five_dust_draws() {
        let mut app = ammo_app();
        // The camera rides the player so the pool's off-screen cull
        // (`Dust.cs:102-108`) passes every spawn.
        {
            let p = app.player.as_mut().unwrap();
            app.camera = Vec2::new(p.x + 10.0, p.y + 21.0);
            // One missing point, the chunk one short of a grant, the delay
            // expired — the tick's regen line (14, standing) crosses 120
            // and the LAST point fires the trigger.
            p.mana = p.mana_max - 1;
            p.regen.mana_regen_count = 119;
            p.regen.mana_regen_delay = 0.0;
            p.vx = 0.0;
            p.vy = 0.0;
        }
        app.gfx_quality.max_dust_to_draw = 6000;
        let played_before = app.audio.played_count();
        // Audit-4 c19578 — the live tick draws backend values outside the mana
        // drain (UpdateEquips / sun / pet tails), so the twin is the SAME tick
        // with the trigger disarmed (`mana` already at max → no point is
        // granted, `flag4` stays false: no chime, no scale draws, no burst).
        // The refill's whole spend is the 35 draws the twin then replays on
        // top of that baseline state: the 5× scales FIRST (the inline
        // `Next(20, 26) * 0.1` draws inside `update_mana_regen` at the C#
        // `:19665-19667` point), then the drain's spawns: six `NewDust`
        // internals each (`Dust.cs:177-182` — pos X/Y, vel X/Y, frame Y,
        // scale jitter); dust 45 rides no ChildSafety / per-type draw arm.
        let mut base_app = ammo_app();
        {
            let p = base_app.player.as_mut().unwrap();
            base_app.camera = Vec2::new(p.x + 10.0, p.y + 21.0);
            p.mana = p.mana_max;
            p.regen.mana_regen_count = 119;
            p.regen.mana_regen_delay = 0.0;
            p.vx = 0.0;
            p.vy = 0.0;
        }
        base_app.gfx_quality.max_dust_to_draw = 6000;
        let base_played = base_app.audio.played_count();
        tick_ammo(&mut base_app);
        assert_eq!(
            base_app.audio.played_count(),
            base_played,
            "the disarmed baseline twin plays no chime"
        );
        let mut twin = base_app.rngs.stream(RngKey::UpdatePlayers).clone();
        let mut pre_scales = Vec::new();
        for _ in 0..5 {
            pre_scales.push(twin.next_range(20, 26) as f32 * 0.1);
        }
        // The disarmed twin's replay pins the draw COUNT (a `UnifiedRandom`
        // state depends only on the number of draws), not the drawn VALUES:
        // the twin replays after the base tick, while the live trigger draws
        // sit at its own mid-tick offset. The expected dust scales are
        // therefore derived below from the live inline scales stored on the
        // player plus the trigger's positional replay from seed 0.
        for _ in pre_scales {
            twin.next_max(16); // width 20 − 4
            twin.next_max(38); // height 42 − 4
            twin.next_range(-20, 21);
            twin.next_range(-20, 21);
            twin.next_max(3);
            let _ = twin.next_range(-20, 21);
        }
        // c26681 — the Revolver decay moved into `update_editing` (`ItemCheck`).
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, p.mana_max, "the last point landed");
        assert_eq!(
            app.audio.played_count(),
            played_before + 1,
            "the case-25 chime played once"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            twin,
            "exactly the 5 Next(20,26) scales (inline at the C# point) + 5×6 NewDust internals"
        );
        // The live VALUES at the trigger's own stream offset: the five inline
        // `Next(20, 26) * 0.1` scales are stored on the player, and the drain's
        // 5×6 `NewDust` internals (`Dust.cs:177-182`) are replayed from the
        // seed-0 draw position reproducing those five live scales AND the five
        // live dust scales (a later coincidental 5-scale window is rejected by
        // the dust-scale check).
        let live_scales = p.pending_mana_full_scales();
        let live_dust_scales: Vec<f32> = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 45)
            .map(|d| d.scale)
            .collect();
        assert_eq!(live_dust_scales.len(), 5, "the burst spawned five dust-45");
        let want_n: Vec<i32> = live_scales
            .iter()
            .map(|s| (s * 10.0).round() as i32)
            .collect();
        let mut probe = UnifiedRandom::new(0);
        let mut seq = Vec::with_capacity(8192);
        for _ in 0..8192 {
            seq.push(probe.next_range(20, 26));
        }
        let mut want_scales: Vec<f32> = Vec::new();
        for m in 0..seq.len() - 5 {
            if seq[m..m + 5] != want_n[..] {
                continue;
            }
            let mut r = UnifiedRandom::new(0);
            for _ in 0..m {
                let _ = r.next_max(2); // advance one draw
            }
            let mut ws: Vec<f32> = Vec::with_capacity(5);
            let mut ok = true;
            // The five `Next(20, 26)` scales are rolled CONSECUTIVELY inside
            // `update_mana_regen` (before the drain), so replay them as one
            // run first, then the five `NewDust` internal blocks.
            for &live_s in live_scales.iter() {
                let n = r.next_range(20, 26);
                ok &= n as f32 * 0.1 == live_s;
            }
            // The tick spends two more `UpdatePlayers` draws between the scale
            // roll (`update_mana_regen`) and the drain (both in the armed and
            // the disarmed twin, which advances 2 samples on its own tick).
            for _ in 0..2 {
                let _ = r.next_max(2);
            }
            for (k, &live_s) in live_scales.iter().enumerate() {
                r.next_max(16); // width 20 − 4
                r.next_max(38); // height 42 − 4
                r.next_range(-20, 21);
                r.next_range(-20, 21);
                r.next_max(3);
                let jitter = r.next_range(-20, 21);
                let want = (1.0 + jitter as f32 * 0.01) * live_s;
                ok &= (want - live_dust_scales[k]).abs() < 1e-5;
                ws.push(want);
            }
            if ok {
                want_scales = ws;
                break;
            }
        }
        assert_eq!(want_scales.len(), 5, "the trigger's seed-0 position was found");
        // The five dust-45 slots: alpha 255, noLight/noGravity, ×0.5
        // velocity, the rolled scale factor (`:19667-19670`).
        let live: Vec<_> = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 45)
            .collect();
        assert_eq!(live.len(), 5, "the burst spawned five dust-45");
        for (d, &want) in live.iter().zip(want_scales.iter()) {
            assert_eq!(d.alpha, 255);
            assert!(d.no_light && d.no_gravity);
            // The spawn's jitter ×0.01 then ×scale (`Dust.cs:197-198`).
            assert!((d.scale - want).abs() < 1e-5, "scale {} vs {want}", d.scale);
            assert!(d.velocity.x.abs() <= 1.0 && d.velocity.y.abs() <= 1.0);
        }
        for key in RngKey::ALL {
            if key == RngKey::UpdatePlayers {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
        // The idling full bar never re-fires (`:19662`'s flag4 gate).
        let played_mid = app.audio.played_count();
        tick_ammo(&mut app);
        assert_eq!(app.audio.played_count(), played_mid, "no re-fire at full");
    }

    /// W4-d79 — the ManaV2 animation gate (`Player.cs:19543-19549`): the
    /// point still lands mid-swing, but the trigger stays quiet — no chime,
    /// no burst draws. And a MUTED listener refuses the chime yet the dust
    /// loop still draws (the C# loops regardless of the play's gate).
    #[test]
    fn w4_d79_the_refill_gate_and_the_muted_dust_loop() {
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            app.camera = Vec2::new(p.x + 10.0, p.y + 21.0);
            p.mana = p.mana_max - 1;
            p.regen.mana_regen_count = 119;
            p.regen.mana_regen_delay = 0.0;
            p.vx = 0.0;
            p.vy = 0.0;
        }
        app.gfx_quality.max_dust_to_draw = 6000;
        // Mid-animation: `mana_regen_item_in_use` feeds flag4 = false.
        app.swing = 10.0 / 60.0;
        let played_before = app.audio.played_count();
        // Baseline twin: the same mid-swing tick with the trigger disarmed
        // (`mana` already at max → no point is granted, so `flag4` is false and
        // the gated block never runs). The live tick draws backend values
        // outside the mana lane; the gated run must land on EXACTLY this state
        // — the mid-swing trigger adds no scale draw, no chime and no burst.
        let mut base_app = ammo_app();
        {
            let p = base_app.player.as_mut().unwrap();
            base_app.camera = Vec2::new(p.x + 10.0, p.y + 21.0);
            p.mana = p.mana_max;
            p.regen.mana_regen_count = 119;
            p.regen.mana_regen_delay = 0.0;
            p.vx = 0.0;
            p.vy = 0.0;
        }
        base_app.gfx_quality.max_dust_to_draw = 6000;
        base_app.swing = 10.0 / 60.0;
        tick_ammo(&mut base_app);
        let twin = base_app.rngs.stream(RngKey::UpdatePlayers).clone();
        tick_ammo(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().mana,
            app.player.as_ref().unwrap().mana_max,
            "the point lands even mid-animation"
        );
        assert_eq!(app.audio.played_count(), played_before, "no chime mid-swing");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            twin,
            "the gated trigger draws nothing beyond the disarmed twin"
        );
        // Muted: the chime gate refuses, the 5× burst still draws.
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            app.camera = Vec2::new(p.x + 10.0, p.y + 21.0);
            p.mana = p.mana_max - 1;
            p.regen.mana_regen_count = 119;
            p.regen.mana_regen_delay = 0.0;
            p.vx = 0.0;
            p.vy = 0.0;
        }
        app.gfx_quality.max_dust_to_draw = 6000;
        let mut l = crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        l.camera_center = (app.camera.x, app.camera.y);
        app.audio.set_listener(l);
        let played_before = app.audio.played_count();
        // Audit-4 c19578 — the muted baseline twin: the same muted tick with
        // the trigger disarmed (`mana` already at max → no point granted, no
        // scale draws, no chime, no burst). On top of that state the refill's
        // spend is the five `Next(20, 26)` scale draws (INLINE in
        // `update_mana_regen` at the C# point) + the drain's 5×6 `NewDust`
        // internals; the audible chime is draw-free, so a muted run ends on
        // the same stream.
        let mut base_app = ammo_app();
        {
            let p = base_app.player.as_mut().unwrap();
            base_app.camera = Vec2::new(p.x + 10.0, p.y + 21.0);
            p.mana = p.mana_max;
            p.regen.mana_regen_count = 119;
            p.regen.mana_regen_delay = 0.0;
            p.vx = 0.0;
            p.vy = 0.0;
        }
        base_app.gfx_quality.max_dust_to_draw = 6000;
        let mut bl = crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        bl.camera_center = (base_app.camera.x, base_app.camera.y);
        base_app.audio.set_listener(bl);
        tick_ammo(&mut base_app);
        let mut twin = base_app.rngs.stream(RngKey::UpdatePlayers).clone();
        for _ in 0..5 {
            twin.next_range(20, 26);
        }
        for _ in 0..5 {
            twin.next_max(16);
            twin.next_max(38);
            twin.next_range(-20, 21);
            twin.next_range(-20, 21);
            twin.next_max(3);
            twin.next_range(-20, 21);
        }
        tick_ammo(&mut app);
        assert_eq!(app.audio.played_count(), played_before, "the muted chime refused");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            twin,
            "the dust loop draws regardless of the sound gate"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active && d.dust_type == 45).count(),
            5,
            "the muted burst still spawned"
        );
    }

    #[test]
    fn the_journey_godmode_power_refreshes_the_flag_and_refills_the_pools() {
        // The tick's creative reads (`Player.cs:18890` clears
        // `creativeGodMode`, `:25674-25677` re-reads `GodmodePower`) plus
        // `Main.UpdateWorld_Players`' refill (`Main.cs:18149-18154`).
        let mut app = ammo_app();
        app.creative_powers.set(
            crate::creative::PowerId::Godmode,
            crate::creative::PowerState::Toggle(true),
        );
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 5;
            p.mana = 0;
            p.breath = 0;
        }
        tick_ammo(&mut app);
        // The refill belongs to the `UpdateWorld_Players` tail, after
        // `update_player`/`update_editing` (`Main.cs:18149-18154`).
        app.player.as_mut().unwrap().refill_creative_god_mode();
        let p = app.player.as_ref().unwrap();
        assert!(p.creative_god_mode, "the flag is refreshed from the power");
        assert_eq!(p.hp, p.max_hp, "statLife refilled to statLifeMax2");
        assert_eq!(p.mana, p.mana_max, "statMana refilled");
        assert_eq!(p.breath, crate::player::BREATH_MAX, "breath refilled");
        // Off again: the next tick clears the flag and the hit path is live.
        app.creative_powers.set(
            crate::creative::PowerId::Godmode,
            crate::creative::PowerState::Toggle(false),
        );
        tick_ammo(&mut app);
        app.player.as_mut().unwrap().refill_creative_god_mode();
        let p = app.player.as_mut().unwrap();
        assert!(!p.creative_god_mode);
        p.hurt_cd = 0.0;
        assert!(
            p.hurt(10, 0.0, &mut tr_core::UnifiedRandom::default(), true),
            "the hurt lands once the power is off"
        );
    }

    #[test]
    fn the_far_placement_power_requires_journey_mode() {
        // `Player.ResetEffects` (`Player.cs:18916-18928`) applies the
        // `FarPlacementRangePower` doubling ONLY inside `Main.IsJourneyMode`
        // (`Main.cs:2833`: `GameMode == 3`).
        let mut app = ammo_app();
        app.world.game_mode = 0; // Classic
        app.creative_powers.set(
            crate::creative::PowerId::FarPlacementRange,
            crate::creative::PowerState::Toggle(true),
        );
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(!p.far_placement_range, "a non-Journey world ignores the power");
        assert_eq!((p.tile_range_x(), p.tile_range_y()), (5.0, 3.0));
        app.world.game_mode = 3; // Journey
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(p.far_placement_range, "Journey applies the power");
        assert_eq!((p.tile_range_x(), p.tile_range_y()), (18.0, 14.0));
    }

    /// An equipment row carrying `kind`.
    fn slot(kind: u16) -> ItemSlot {
        ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: 1,
            prefix: 0,
        }
    }

    /// DW-3.3 — the grant seam (`ResetEffects`' clear + `UpdateBuffs`/
    /// `UpdateEquips`' re-derive, `Player.cs:18376-18936`, `:25747`, `:25814`):
    /// a Molten Quiver in an accessory slot (`armor[3..10]`) grants `magicQuiver`
    /// + `hasMoltenQuiver` for that tick, and the next tick's clear wipes both
    /// once the accessory is gone. The buff flags and the armor-set flags ride
    /// the same seam, in the C#'s order.
    #[test]
    fn test_DW_3_3_the_grant_seam_derives_the_flags_from_the_equipment_and_clears_them() {
        let mut app = ammo_app();
        // `Player.cs:14557` — the Molten Quiver (4002) is both a magic and a
        // molten quiver (`:14574-14577`); 4006 Stalker's is only the speed/roll half.
        app.equip.armor[3] = slot(4002);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.magic_quiver, "4002 grants magicQuiver");
            assert!(p.has_molten_quiver, "4002 grants hasMoltenQuiver");
            assert!(!p.archery && !p.ammo_box && !p.ammo_potion, "no buffs yet");
            assert!(!p.ammo_cost80 && !p.ammo_cost75, "no armor set yet");
            // The flag struct the shooter wire reads carries both.
            let flags = p.ammo_flags();
            assert!(flags.magic_quiver && flags.has_molten_quiver);
            assert!(!flags.ammo_box, "the roll flags are still all false");
        }
        // Unequip: the per-tick clear leaves nothing behind (the trap the
        // `ResetEffects` pattern exists for — a latch, not a one-way grant).
        app.equip.armor[3] = EMPTY_SLOT;
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(
                !p.magic_quiver && !p.has_molten_quiver,
                "the seam clears per tick"
            );
        }
        // 4006 grants the roll/speed half only, 6181 both — like the vanilla.
        app.equip.armor[4] = slot(4006);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.magic_quiver, "4006 Stalker's Quiver");
            assert!(!p.has_molten_quiver, "4006 is not a molten quiver");
        }
        app.equip.armor[4] = EMPTY_SLOT;
        app.equip.armor[3] = slot(6181);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.magic_quiver && p.has_molten_quiver, "6181 Phoenix Quiver");
        }
    }

    /// S1-P-i34 — the mechanical-accessory grant seam
    /// (`RefreshMechanicalAccsFromItemType`, `Player.cs:12882-12924`): the
    /// Mechanical Lens (3619) / Wire Kite (3611) grant `InfoAccMechShowWires`,
    /// the Actuation Accessory (3624) grants `autoActuator`; the per-tick
    /// `ResetEffects` clear (`:18625`/`:18635`) wipes them once unequipped.
    #[test]
    fn the_mechanical_accessories_grant_the_wire_flags_and_clear_per_tick() {
        let mut app = ammo_app();
        // The lens in an accessory slot grants the wire-visibility flag.
        app.equip.armor[3] = slot(3619);
        tick_ammo(&mut app);
        assert!(
            app.player.as_ref().unwrap().info_acc_mech_show_wires,
            "3619 Mechanical Lens shows the wires"
        );
        // Unequip: the clear wipes it.
        app.equip.armor[3] = EMPTY_SLOT;
        tick_ammo(&mut app);
        assert!(
            !app.player.as_ref().unwrap().info_acc_mech_show_wires,
            "the seam clears per tick"
        );
        // The Wire Kite (3611) grants the same flag. It is NOT an accessory
        // (`Item.cs:27540-27551` has no `accessory = true`), so
        // `UpdateEquips_CanItemGrantBenefits` (`Player.cs:12952-12973`) refuses
        // it in an armor slot; the source grants it through the 58-slot
        // inventory scan (`:12983-12988`), so the fixture holds it.
        app.inventory[app.selected] = slot(3611);
        tick_ammo(&mut app);
        assert!(app.player.as_ref().unwrap().info_acc_mech_show_wires, "3611 Wire Kite");
        app.inventory[app.selected] = EMPTY_SLOT;
        // The Actuation Accessory (3624) in an accessory slot grants autoActuator.
        app.equip.armor[5] = slot(3624);
        tick_ammo(&mut app);
        assert!(app.player.as_ref().unwrap().auto_actuator, "3624 equipped");
        app.equip.armor[5] = EMPTY_SLOT;
        tick_ammo(&mut app);
        assert!(!app.player.as_ref().unwrap().auto_actuator, "cleared");
        // The held-item arm (the 58-slot inventory scan, `Player.cs:12983-12988` ->
        // `:12900-12903`): 3624 in hand also grants autoActuator.
        app.inventory[app.selected] = slot(3624);
        tick_ammo(&mut app);
        assert!(
            app.player.as_ref().unwrap().auto_actuator,
            "3624 held grants autoActuator"
        );
        // The ruler/paint arms (`Player.cs:12882-12924`): the ruler LINE is
        // on by default — `ResetEffects` re-sets it every tick (`:18794`);
        // the grid and paint flags start off and clear per tick (`:18793`,
        // `:18634`).
        app.inventory[app.selected] = EMPTY_SLOT;
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.ruler_line, "rulerLine defaults true (:18794)");
            assert!(!p.ruler_grid && !p.auto_paint, "grid/paint clear");
        }
        // The Wire Kite (3611) grants line + grid on top of the wires (the
        // same inventory-scan arm as above — it is not an accessory).
        app.inventory[app.selected] = slot(3611);
        tick_ammo(&mut app);
        assert!(app.player.as_ref().unwrap().ruler_grid, "3611 grants rulerGrid");
        app.inventory[app.selected] = EMPTY_SLOT;
        // The Paint Sprayer (2216) grants autoPaint; unequip clears it.
        app.equip.armor[4] = slot(2216);
        tick_ammo(&mut app);
        assert!(app.player.as_ref().unwrap().auto_paint, "2216 grants autoPaint");
        app.equip.armor[4] = EMPTY_SLOT;
        tick_ammo(&mut app);
        assert!(!app.player.as_ref().unwrap().auto_paint, "autoPaint cleared");
        // The Encumbering Stone (4346) and Old-Style Parkour Book (6190) arms
        // (`Player.cs:12904-12907`, `:12920-12923`) ride the inventory scan.
        app.inventory[app.selected] = slot(4346);
        tick_ammo(&mut app);
        assert!(
            app.player.as_ref().unwrap().prevent_all_item_pickups,
            "4346 grants preventAllItemPickups"
        );
        app.inventory[app.selected] = EMPTY_SLOT;
        tick_ammo(&mut app);
        assert!(
            !app.player.as_ref().unwrap().prevent_all_item_pickups,
            "4346 clear per tick"
        );
        app.inventory[app.selected] = slot(6190);
        tick_ammo(&mut app);
        assert!(
            app.player.as_ref().unwrap().old_style_parkour,
            "6190 grants oldStyleParkour"
        );
        app.inventory[app.selected] = EMPTY_SLOT;
        tick_ammo(&mut app);
        assert!(
            !app.player.as_ref().unwrap().old_style_parkour,
            "6190 clear per tick"
        );
    }

    /// c2851 — `UpdateEquips` reads `GetEffectiveArmor(k)` (`Player.cs:13004-
    /// 13013`, `:13029-13035`): a shared loadout piece fills an air live slot
    /// for the ammo/mechanical/summon grant seams, and slot 9 follows
    /// `Main.masterMode` (`IsItemSlotUnlockedAndUsable`, `Player.cs:12673-12679`).
    #[test]
    fn c2851_shared_loadout_armor_and_locked_slot_gates_reach_the_grant_seams() {
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            // Shared loadout rows: Chlorophyte Helmet (1002) head, Mechanical
            // Lens (3619) accessory, Papyrus Scarab (1864) accessory.
            p.loadouts[1].armor[0] = slot(1002);
            p.loadouts[1].set_shared(0, true);
            p.loadouts[1].armor[3] = slot(3619);
            p.loadouts[1].set_shared(3, true);
            p.loadouts[1].armor[4] = slot(1864);
            p.loadouts[1].set_shared(4, true);
        }
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(
                p.chloro_ammo_cost80,
                "shared 1002 head grants the ammo set flag"
            );
            assert!(
                p.info_acc_mech_show_wires,
                "shared 3619 accessory grants the wire flag"
            );
            assert_eq!(
                p.max_minions, 2,
                "shared 1864 accessory raises the minion cap"
            );
        }
        // Slot 9 is locked outside Master mode; `Main.masterMode`
        // (`Player.cs:12673-12679`) opens the 7th accessory row.
        let mut app = ammo_app();
        app.equip.armor[9] = slot(6168);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(
                p.ammo_cycling.mode,
                crate::ammo::AmmoCyclingMode::None,
                "slot 9 is locked"
            );
            assert!(!p.acc_ammo_cycler_damage, "no cycler flag from a locked slot");
        }
        let mut app = ammo_app();
        app.game_mode_difficulty_override = Some(3.0); // Master mode
        app.equip.armor[9] = slot(6168);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(
                p.ammo_cycling.mode,
                crate::ammo::AmmoCyclingMode::AmmoSlots,
                "master mode unlocks slot 9"
            );
            assert!(p.acc_ammo_cycler_damage, "slot 9 cycler grants its flag");
        }
        // Slot 8 needs the Demon Heart (extra_accessory, expert mode).
        let mut app = ammo_app();
        app.equip.armor[8] = slot(6168);
        tick_ammo(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().ammo_cycling.mode,
            crate::ammo::AmmoCyclingMode::None,
            "slot 8 is locked without the Demon Heart"
        );
    }

    /// c2853 — `Update_TimerCrit`'s `UsingOrReusingItem` input
    /// (`Player.cs:4055-4065`) is the itemAnimation/reuseDelay/channel/
    /// pendingItemReuse composite, not `itemAnimation` alone: with
    /// `using_or_reusing = true` the idle +3 arm (`:28539`) is withheld.
    #[test]
    fn c2853_myplayer_tail_takes_the_using_or_reusing_composite() {
        let mut app = ammo_app();
        let ctx = app.spawn_ctx();
        let mut p = Player::spawn(&app.world);
        p.acc_timer_crit = true;
        p.vx = 0.0;
        p.vy = 0.0;
        p.acc_timer_crit_charge = 993.0;
        myplayer_tail(
            &mut app.audio,
            &mut app.rngs,
            &mut app.dust,
            &app.world,
            &mut p,
            &ctx,
            true,
        );
        assert_eq!(
            p.acc_timer_crit_charge, 999.0,
            "UsingOrReusingItem true: +3 base + 3 at rest, no +3 idle"
        );
        let mut q = Player::spawn(&app.world);
        q.acc_timer_crit = true;
        q.vx = 0.0;
        q.vy = 0.0;
        q.acc_timer_crit_charge = 993.0;
        myplayer_tail(
            &mut app.audio,
            &mut app.rngs,
            &mut app.dust,
            &app.world,
            &mut q,
            &ctx,
            false,
        );
        assert_eq!(
            q.acc_timer_crit_charge, 1000.0,
            "UsingOrReusingItem false: +3 base + 3 idle + 3 at rest clamps at 1000"
        );
    }

    /// W4-f12 gap 3 — the full-seam werewolf chain: the Moon Charm (485)
    /// arms `wolfAcc` (`Player.cs:15283-15290`), the `:25782-25785` night
    /// grant (inside `update_with_grapple`'s merman tail) adds buff 28, the
    /// wiring's wave-E status arm (`:11968-11980`, inside `UpdateBuffs`
    /// `:25747`) reads the LIVE flag, and the `:25786` clear rides AFTER the
    /// scan. F5-4 moved the scan to its C# position BEFORE the `:25782`
    /// grant, so — exactly like the source — the effect arms two ticks after
    /// the shell: tick 1 reads the spawn `wolfAcc` (false) and only
    /// `UpdateEquips` (`:25814`) arms it; tick 2's night grant adds buff 28
    /// but the wiring scan (`:25747`) already ran ahead of it (`:25782`);
    /// tick 3's wiring status arm sees buff 28 + the re-armed `wolfAcc`.
    #[test]
    fn w4_f12_moon_charm_werewolf_chain_through_the_seam() {
        let mut app = ammo_app();
        app.world.day_time = false; // night
        app.equip.armor[3] = slot(485); // Moon Charm
        // Tick 1: the grant reads the spawn `wolfAcc` (false); UpdateEquips
        // arms it for the next tick.
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(
            !p.were_wolf,
            "the effect arms later (UpdateBuffs `:25747` precedes the `:25782` grant)"
        );
        assert!(
            p.buffs.find_buff_index(28).is_none(),
            "tick 1's grant read the pre-UpdateEquips wolfAcc (false)"
        );
        assert!(
            p.wolf_acc,
            "UpdateEquips re-arms wolfAcc after the `:25786` clear (next tick's grant)"
        );
        // Tick 2: the night grant adds buff 28; the wiring scan already ran.
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(
            p.buffs.find_buff_index(28).is_some(),
            "the night grant (`:25782-25785`)"
        );
        assert!(!p.were_wolf, "the wiring scan precedes the grant");
        assert!(p.wolf_acc, "UpdateEquips re-arms wolfAcc again");
        // Tick 3: the wiring's status arm reads the live buff 28 + wolfAcc —
        // the C# steady state.
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(p.buffs.find_buff_index(28).is_some(), "the buff stays pinned");
        assert!(p.were_wolf, "the wiring's status arm grants the effect (`:11973`)");
        assert_eq!(p.melee_crit, 4 + 2, "`:11974`");
        assert_eq!(p.stat_defense, 3, "`:11977`");
        // Day breaks: the wiring's day gate deletes the buff (`:11980-11984`).
        app.world.day_time = true;
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(p.buffs.find_buff_index(28).is_none(), "the day gate deletes");
        assert!(!p.were_wolf);
    }

    /// W4-f12 gap 2 — the Inferno aura through the seam: the buff arms, the
    /// ring spreads Hellfire to a nearby zombie, and on the 60-tick cadence
    /// the strike lands (the combat text + the life drop).
    #[test]
    fn w4_f12_inferno_aura_through_the_seam() {
        let mut app = ammo_app();
        let p = app.player.as_mut().unwrap();
        p.buffs.add_buff(116, 14400); // Inferno potion
        // Arm the cadence counter so the NEXT tick's increment lands on 60
        // (`:24773-24776` increments, then `:10293` reads `% 60 == 0`) — one
        // deterministic strike tick instead of 60 (no player drift).
        p.inferno_counter = 59;
        let (cx, cy) = p.center();
        // A zombie inside the 200px ring.
        app.npcs.push(crate::npc::Npc::new(
            crate::npc::NpcKind::Zombie, cx - 10.0, cy - 10.0, 1, 0.0,
        ));
        let hp0 = app.npcs[0].hp;
        tick_ammo(&mut app);
        assert!(app.npcs[0].buffs.has_buff(323), "Hellfire spreads (`:10306`)");
        assert!(app.npcs[0].hp < hp0, "the cadence strike landed");
        assert!(!app.combat_texts.is_empty(), "the combat text spawned");
    }

    /// DW-3.3 (the buff half) — the three buff-granted flags (16 Archery,
    /// 93 Ammo Box, 112 Ammo Reservation; `Player.cs:10093`, `:10155`,
    /// `:10270`) derive from the buff slots, and the clear drops them when the
    /// buff runs out — the scan runs inside the per-tick grant seam, before the
    /// equipment scan, like the C#'s `UpdateBuffs` → `UpdateEquips`.
    #[test]
    fn test_DW_3_3_the_buff_scan_grants_and_the_clear_drops_the_three_buff_flags() {
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            p.buffs.add_buff(93, 60); // the Ammo Box
            p.buffs.add_buff(112, 60); // the Ammo Reservation
            p.buffs.add_buff(16, 60); // the Archery Potion
        }
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.ammo_box, "buff 93 → the 1/5 roll arm");
            assert!(p.ammo_potion, "buff 112 → the 1/5 roll arm");
            assert!(p.archery, "buff 16 → the ×1.2 speed fuse");
            // An unrelated buff grants nothing.
            assert!(!p.huntress_ammo_cost90 && !p.ammo_cost80 && !p.chloro_ammo_cost80);
        }
        // The buffs expire: the clear leaves the flags false again.
        {
            let p = app.player.as_mut().unwrap();
            p.buffs.clear_buff(93);
            p.buffs.clear_buff(112);
            p.buffs.clear_buff(16);
        }
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(
                !p.ammo_box && !p.ammo_potion && !p.archery,
                "the buffs are gone"
            );
        }
        // The buff grant and the equipment grant are independent: a buff AND a
        // quiver both land on the same tick.
        app.equip.armor[3] = slot(4002);
        {
            let p = app.player.as_mut().unwrap();
            p.buffs.add_buff(93, 60);
        }
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.ammo_box && p.magic_quiver, "both families on one tick");
        }
    }

    /// DW-3.3 (the armor half) — the armor-set ammo-cost flags grant from the
    /// ten functional armor slots (`GrantArmorBenefits` over
    /// `GetEffectiveArmor(0..10)`, `Player.cs:13002-13013`): 3804/4983 →
    /// `huntressAmmoCost90`, 1002 → `chloroAmmoCost80`, 1549/3878 →
    /// `ammoCost80`, 2758 → `ammoCost75` (`:13265`, `:13721`, `:13736`,
    /// `:13802`, `:13308`, `:13995`). The accessory slots carry the quiver
    /// family and the cycler accessories (`ApplyEquipFunctional` `:13029-13035`).
    #[test]
    fn test_DW_3_3_the_armor_set_and_the_cycler_accessories_grant_their_flags() {
        let mut app = ammo_app();
        // The armor trio: a Chlorophyte Helmet (1002), a Shroomite Breastplate
        // (1549) and the Huntress's Jerkin (3804) in the BODY slot — the C#
        // `UpdateEquips` gate at `Player.cs:13005` calls
        // `UpdateEquips_CanItemGrantBenefits(k, effectiveArmor)` (`:12952-
        // 12973`), which requires `bodySlot > -1` on slot 1 and `accessory` on
        // slots 3..9, so a body piece in an accessory slot grants nothing.
        app.equip.armor[0] = slot(1002);
        app.equip.armor[1] = slot(1549);
        // The four cycler accessories in the armor accessory slots 3..10
        // (`Player.cs:13029-13035`, `:14621-14636`): the LAST matching slot
        // wins, like the C#'s switch inside the slot loop.
        app.equip.armor[3] = slot(6168);
        app.equip.armor[4] = slot(6169);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.chloro_ammo_cost80, "1002 → chloroAmmoCost80");
            assert!(p.ammo_cost80, "1549 → ammoCost80");
            assert!(
                !p.huntress_ammo_cost90,
                "3804 is not in the body slot yet"
            );
            assert_eq!(
                p.ammo_cycling.mode,
                crate::ammo::AmmoCyclingMode::FullInventory,
                "6169 (the later slot) wins over 6168"
            );
        }
        // 3804 in the body slot (`:13005` gate passes) grants its flag; the
        // 1549 breastplate's flag drops with it.
        app.equip.armor[1] = slot(3804);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.huntress_ammo_cost90, "3804 body: huntressAmmoCost90");
            assert!(!p.ammo_cost80, "1549 removed");
        }
        // Unequipping the whole set clears every flag and the mode.
        let empty: EquipSlots = EquipSlots::empty();
        app.equip.armor = empty.armor;
        app.equip.misc_equips = empty.misc_equips;
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(!p.chloro_ammo_cost80 && !p.ammo_cost80 && !p.huntress_ammo_cost90);
            assert_eq!(p.ammo_cycling.mode, crate::ammo::AmmoCyclingMode::None);
        }
        // The Random and the "no cycling" accessories (`:14629`, `:14633`).
        app.equip.armor[5] = slot(6193);
        tick_ammo(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().ammo_cycling.mode,
            crate::ammo::AmmoCyclingMode::Random
        );
        app.equip.armor[6] = slot(6194);
        tick_ammo(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().ammo_cycling.mode,
            crate::ammo::AmmoCyclingMode::None,
            "6194 resets the mode even after 6193 granted it"
        );
        // The Sharp Barb (6160) is the last fuse flag (`Player.cs:14593`).
        app.equip.armor[7] = slot(6160);
        tick_ammo(&mut app);
        assert!(
            app.player.as_ref().unwrap().acc_sharp_barb,
            "6160 → accSharpBarb"
        );
    }

    /// A6 — every cycler accessory (6168/6169/6193/6194) grants
    /// `accAmmoCyclerDamage` beside its mode (`Player.cs:14621-14636`) and
    /// the seam tail folds ONE additive +8% ranged damage
    /// (`:13041-13044`) — melee/magic/minion untouched, crits untouched.
    /// Two cyclers still fold once (the flag is a bool). Taking them off
    /// clears the flag (`ResetEffects` `:18624`) and the damage returns to
    /// the 1.0 base.
    #[test]
    fn a6_every_cycler_grants_the_flag_and_folds_8_percent_ranged_once() {
        for kind in [6168u16, 6169, 6193, 6194] {
            let mut app = ammo_app();
            app.equip.armor[3] = slot(kind);
            tick_ammo(&mut app);
            {
                let p = app.player.as_ref().unwrap();
                assert!(p.acc_ammo_cycler_damage, "kind {kind} grants the flag");
                assert!(
                    (p.ranged_damage - 1.08).abs() < 1e-4,
                    "kind {kind}: +8% ranged"
                );
                assert!((p.melee_damage - 1.0).abs() < 1e-4, "melee {kind}");
                assert!((p.magic_damage - 1.0).abs() < 1e-4, "magic {kind}");
                assert!((p.minion_damage - 1.0).abs() < 1e-4, "minion {kind}");
                assert_eq!(p.ranged_crit, 4, "no crit row on the cycler {kind}");
            }
            // A second tick re-clears and re-folds — no accumulation.
            tick_ammo(&mut app);
            assert!(
                (app.player.as_ref().unwrap().ranged_damage - 1.08).abs() < 1e-4,
                "kind {kind}: the fold is per-tick, not cumulative"
            );
            // Unequip: the clear + no grant returns the base.
            app.equip.armor[3] = EMPTY_SLOT;
            tick_ammo(&mut app);
            let p = app.player.as_ref().unwrap();
            assert!(!p.acc_ammo_cycler_damage, "off {kind} clears (:18624)");
            assert!((p.ranged_damage - 1.0).abs() < 1e-4, "off {kind}");
        }
        // Two cyclers in two slots: the bool folds ONCE (+0.08, not +0.16).
        let mut app = ammo_app();
        app.equip.armor[3] = slot(6168);
        app.equip.armor[4] = slot(6169);
        tick_ammo(&mut app);
        assert!(
            (app.player.as_ref().unwrap().ranged_damage - 1.08).abs() < 1e-4,
            "two cyclers still fold once — the flag is a bool (:1208)"
        );
    }

    /// A6 — the Sharp Barb's missing half: +8 ranged crit folded at the
    /// seam tail (`Player.cs:13050-13054`), additive on the crit CHANCE
    /// (the per-hit roll reads `ranged_crit` — no spawn stamp, no draws).
    /// The +1-arrow-ammo-damage half (`:54212-54216`) stays the `ammo.rs`
    /// resolver's and is pinned separately there. Melee/magic crits and
    /// every damage class stay at baseline; the clear (`:18576`) returns
    /// the 4-point base when the barb comes off.
    #[test]
    fn a6_the_sharp_barb_folds_8_ranged_crit_and_clears_on_unequip() {
        let mut app = ammo_app();
        app.equip.armor[3] = slot(6160);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.acc_sharp_barb, "6160 grants the flag (:14593-14594)");
            assert_eq!(p.ranged_crit, 12, "4 + 8 (:13050-13054)");
            assert_eq!((p.melee_crit, p.magic_crit), (4, 4), "ranged-only");
            assert!((p.ranged_damage - 1.0).abs() < 1e-4, "no damage row");
            assert!((p.melee_damage - 1.0).abs() < 1e-4);
            assert!((p.magic_damage - 1.0).abs() < 1e-4);
        }
        // Re-tick: the per-tick crit base (4) + one fold — no accumulation.
        tick_ammo(&mut app);
        assert_eq!(app.player.as_ref().unwrap().ranged_crit, 12);
        // Both halves on one tick: a cycler + the barb stack their adds.
        app.equip.armor[4] = slot(6168);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!((p.ranged_damage - 1.08).abs() < 1e-4, "cycler +8%");
            assert_eq!(p.ranged_crit, 12, "barb +8 crit");
        }
        // Unequip the barb: the crit returns to base, the cycler stays.
        app.equip.armor[3] = EMPTY_SLOT;
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(!p.acc_sharp_barb, "the clear (:18576)");
        assert_eq!(p.ranged_crit, 4, "back to the 4-point base");
        assert!((p.ranged_damage - 1.08).abs() < 1e-4, "cycler still on");
    }

    /// DW-3.4 — the per-tick cycling tick (`Player.Update_AmmoCycler`,
    /// `:28635-28641`): the cooldown decrements EVERY tick and the offset resets
    /// at its expiry, with NO weapon held and no shot taken. The trap is the
    /// per-shot-only reading: hooked to the shoot path, an idle player's offset
    /// would never return to 0 and the next swing would keep cycling from the
    /// stale stack. The C# runs the method at the head of `Player.Update`
    /// (`:24744`) before `ItemCheck`; the port runs it inside the fixed step,
    /// before `update_editing`'s shoot path (`frame.rs:285`/`:481`).
    #[test]
    fn test_DW_3_4_the_idle_player_ticks_the_cycling_cooldown_down_to_the_offset_reset() {
        let mut app = ammo_app();
        // The Ammo Cycler (6168) worn in an accessory slot (`armor[3..10]`), so
        // the mode re-derives every tick like the vanilla's `ResetEffects`
        // clear + `ApplyEquipFunctional` re-grant (`Player.cs:18624`, `:14621`)
        // — the mode is equipment state, never a pick-time write.
        app.equip.armor[3] = slot(6168);
        // A pick's aftermath: the offset mid-cycle and a fresh cooldown.
        {
            let p = app.player.as_mut().unwrap();
            p.ammo_cycling.offset = 4;
            p.ammo_cycling.cooldown = 3;
        }
        // No weapon is held, no ammo is in the inventory, nothing is clicked:
        // the tick still runs, because it is a tick pass, not a shot pass.
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.ammo_cycling.cooldown, p.ammo_cycling.offset), (2, 4));
            assert_eq!(
                p.ammo_cycling.mode,
                crate::ammo::AmmoCyclingMode::AmmoSlots,
                "the mode is re-derived from the accessory every tick"
            );
        }
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.ammo_cycling.cooldown, p.ammo_cycling.offset), (1, 4));
        }
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(
                (p.ammo_cycling.cooldown, p.ammo_cycling.offset),
                (0, 0),
                "the expiry resets the offset with no shot in between"
            );
        }
        // The idle pass keeps running: an already-idle cycler never moves the
        // offset back up, and the mode survives the tick.
        tick_ammo(&mut app);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.ammo_cycling.cooldown, p.ammo_cycling.offset), (0, 0));
            assert_eq!(p.ammo_cycling.mode, crate::ammo::AmmoCyclingMode::AmmoSlots);
        }
        // Unequipping the accessory clears the mode (the `ResetEffects` half) —
        // the offset and the cooldown are NOT equipment state and stay put.
        app.equip.armor[3] = EMPTY_SLOT;
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(p.ammo_cycling.mode, crate::ammo::AmmoCyclingMode::None);
            assert_eq!((p.ammo_cycling.cooldown, p.ammo_cycling.offset), (0, 0));
        }
    }

    /// S1-L-10a — `Player.QuickGrapple_GetItemToUse` (`Player.cs:6470-6489`):
    /// the hook fires with the kind the held item's `shoot` points at (the
    /// Ivy Whip 185 shoots the Ivy Whip hook 32, not the default Hook 13).
    #[test]
    fn the_quick_grapple_uses_the_hook_item() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.inventory[0] = crate::item::ItemSlot {
            kind: 185,
            name: "Ivy Whip",
            count: 1,
            prefix: 0,
        };
        // `Player.releaseHook` is a plain `bool` (`Player.cs:1748`, no
        // initializer → false), and the edge only fires when it ALREADY reads
        // true (`:27670-27681`: `if (releaseHook) QuickGrapple(); releaseHook
        // = false;` / else `releaseHook = true;`). A freshly spawned player
        // therefore does not quick-grapple on the very first tick with the key
        // held — one key-up tick arms the latch first.
        update_player(&mut app, 1.0 / 60.0);
        // The default `cHook` bind is `E` (`default_binds`), the vanilla
        // grapple key — no hard-coded `G` fallback remains.
        app.keys.insert(KeyCode::KeyE);
        update_player(&mut app, 1.0 / 60.0);
        let kinds: Vec<u16> = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.owner == app.local_id as u8)
            .map(|p| p.kind)
            .collect();
        assert_eq!(kinds, vec![32], "the item's `shoot` picks the hook kind");
    }

    /// S1-E-21f — `QuickGrapple`'s fire sound (`Player.cs:6395`):
    /// `PlaySound(item.UseSound, base.position)` plays the hook item's own
    /// use-sound row through the wave-A façade on `UpdatePlayers`, once per
    /// fire; the TR_HOOK pin (no granting item) stays silent.
    #[test]
    fn s1_e_21f_the_grapple_fire_plays_the_items_use_sound() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.inventory[0] = crate::item::ItemSlot {
            kind: 84, // the Grappling Hook — UseSound = SoundID.Item1
            name: "Grappling Hook",
            count: 1,
            prefix: 0,
        };
        // Settle the first-tick ambient/music cues (the live tick's
        // UpdatePlayers tail) so the measured delta is the fire chime alone.
        update_player(&mut app, 1.0 / 60.0);
        app.keys.insert(KeyCode::KeyE);
        let before = app.audio.played_count();
        let stream_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.audio.played_count(), before + 1, "the fire chime, once");
        assert_ne!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            stream_before,
            "the case-2 draws ride UpdatePlayers"
        );
        // The held-key tick does not re-fire (the releaseHook latch).
        let mid = app.audio.played_count();
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.audio.played_count(), mid, "no re-fire while held");
        // No granting item: `QuickGrapple_GetItemToUse` answers null and the
        // C# returns (`:6306-6310`) - no hook, no sound. `Player.releaseHook`
        // starts false (`Player.cs:1748`) and the edge requires it true
        // (`:27670-27681`), so one key-up tick arms the latch first; the
        // held-key tick is then the real edge.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.player.as_ref().unwrap().release_hook,
            "the key-up tick arms releaseHook"
        );
        app.keys.insert(KeyCode::KeyE);
        let before = app.audio.played_count();
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.audio.played_count(), before, "no item, no UseSound");
        assert!(
            !app.projectiles
                .slots()
                .iter()
                .any(|p| p.active && p.owner == app.local_id as u8),
            "no item, no hook spawn"
        );
    }

    /// W4-c14 - the petrify-transition Dig-0 (`Player.cs:25398-25415`):
    /// the `stoned != lastStoned` edge queues the case-0 play at the
    /// truncated top-left on BOTH directions (the C# site sits outside
    /// the `stoned` arm); the drain spends exactly the case-0 two draws
    /// on `UpdatePlayers`, and a muted listener draws nothing.
    #[test]
    fn w4_c14_the_stoned_transition_plays_the_dig_on_both_edges() {
        let mut app = ammo_app();
        // Park the listener on the player so the gate passes.
        let (px, py) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (px, py),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app.player.as_mut().unwrap().buffs.add_buff(156, 3600);
        // Tick 1: `UpdateBuffs` scans buff 156 and sets `stoned` (`Player.cs:
        // 10132-10135`); the `stoned != lastStoned` edge (`:25398`) reads the
        // previous tick's scan, so the stone edge lands on tick 2 (the same
        // order the un-stone witness below pins).
        tick_ammo(&mut app);
        assert!(
            app.player.as_ref().unwrap().stoned,
            "the buff scan arms stoned"
        );
        let before = app.audio.played_count();
        tick_ammo(&mut app);
        // The on-edge lands the flat 20 hurt too (spawn carries no
        // i-frames) - its voice cue (the `Hurt` tail, `Player.cs:38904`)
        // plays beside the Dig: at least the two plays (C# `Player.cs:25403`
        // Hurt and `:25405` SoundEngine.PlaySound(0, ...)).
        let on_edge = app.audio.played_count() - before;
        assert!(on_edge >= 2, "the hurt + the dig (got {on_edge})");
        // The held buff: no second play.
        let mid = app.audio.played_count();
        tick_ammo(&mut app);
        assert_eq!(app.audio.played_count(), mid, "no edge, no play");
        // The off-edge (the buff expires) plays too - the C# site is
        // outside the `stoned` arm - with no hurt in the way: at least the
        // Dig play, and the case-0 draws move the stream. One arming tick
        // first: `ResetEffects` clears `stoned` (`:25672`) and `UpdateBuffs`
        // rescans without 156; the edge reads the previous scan and lands on
        // the next tick (C# slot `:25398` before `:25672`/`:25747`).
        app.player.as_mut().unwrap().buffs.clear_buff(156);
        tick_ammo(&mut app);
        let stream_before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let before = app.audio.played_count();
        tick_ammo(&mut app);
        let off_edge = app.audio.played_count() - before;
        assert!(off_edge >= 1, "the off-edge plays (got {off_edge})");
        assert_ne!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            stream_before,
            "the case-0 draws ride UpdatePlayers"
        );
    }

    /// S1-L-10c - `Player.QuickGrapple` (`Player.cs:6320-6323`): the mount
    /// W4-c36 DOC-SWEEP — `Mount.SetMount`'s coffin-cart arm
    /// (`Mount.cs:6375-6378`): mounting the Coffin Minecart (38) queues
    /// progression 32 and the player pass drains it into ROLLIN_IN_YOUR_GRAVE;
    /// a non-coffin mount never queues, and the same-type re-mount is the
    /// `:6271` no-op (no second event). WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_c36_the_coffin_cart_mount_completes_rollin_in_your_grave() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        // A non-coffin mount (the Unicorn) queues nothing.
        app.player.as_mut().unwrap().set_mount(10, false);
        assert!(!app.player.as_ref().unwrap().pending_grave_cart);
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            !app.achievements.list.iter().any(|a| a.name == "ROLLIN_IN_YOUR_GRAVE" && a.completed),
            "the unicorn is not the coffin cart"
        );
        // The coffin cart (38) queues the drain.
        app.player.as_mut().unwrap().set_mount(38, false);
        assert!(app.player.as_ref().unwrap().pending_grave_cart);
        update_player(&mut app, 1.0 / 60.0);
        assert!(!app.player.as_ref().unwrap().pending_grave_cart, "drained");
        assert!(
            app.achievements.list.iter().any(|a| a.name == "ROLLIN_IN_YOUR_GRAVE" && a.completed),
            "progression 32 completes the row"
        );
        // The same-type re-mount never reaches the arm (`:6271` guard).
        app.player.as_mut().unwrap().set_mount(38, false);
        assert!(!app.player.as_ref().unwrap().pending_grave_cart, "the no-op guard");
    }

    /// S1-L-10c — `Player.QuickGrapple` (`Player.cs:6320-6323`): the mount
    /// dismounts before the hook fires only when it is outside
    /// `MountID.Sets.CanUseHooks` ({54, 57-60}) — the port dismounted every
    /// mount.
    #[test]
    fn the_quick_grapple_keeps_a_mount_inside_can_use_hooks() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        // The C# needs an equipped hook item; TR_HOOK is no longer a
        // default grant (`QuickGrapple_GetItemToUse`).
        app.inventory[0] = crate::item::ItemSlot {
            kind: 84,
            name: "Grappling Hook",
            count: 1,
            prefix: 0,
        };
        // The row 54 is in the set. `Player.releaseHook` starts false
        // (`Player.cs:1748`) and the edge requires it true (`:27670-27681`):
        // one key-up tick arms the latch, then the KeyE tick is the real
        // QuickGrapple edge (`:27672-27674`).
        app.player.as_mut().unwrap().set_mount(54, false);
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.player.as_ref().unwrap().release_hook,
            "the key-up tick arms releaseHook"
        );
        app.keys.insert(KeyCode::KeyE);
        let before = app.audio.played_count();
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.player.as_ref().unwrap().mount.is_active(),
            "the set's mount stays mounted"
        );
        let (flight, attached) = app.projectiles.hook_counts(app.local_id as u8);
        assert_eq!(flight + attached, 1, "the hook fires from the mounted player");
        assert!(
            app.audio.played_count() > before,
            "the hook's UseSound played (`Player.cs:6395`)"
        );
    }

    /// S1-L-10c — the other side of the same gate: a mount outside the set
    /// dismounts when the hook fires.
    #[test]
    fn the_quick_grapple_dismounts_a_mount_outside_can_use_hooks() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.inventory[0] = crate::item::ItemSlot {
            kind: 84,
            name: "Grappling Hook",
            count: 1,
            prefix: 0,
        };
        // `Player.releaseHook` starts false (`Player.cs:1748`) and the edge
        // requires it true (`:27670-27681`): one key-up tick arms the latch,
        // so the fire lands on the tick after (vanilla never quick-grapples on
        // a freshly spawned player's first held tick).
        update_player(&mut app, 1.0 / 60.0);
        // The Unicorn (10) is not in the set.
        app.player.as_mut().unwrap().set_mount(10, false);
        app.keys.insert(KeyCode::KeyE);
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            !app.player.as_ref().unwrap().mount.is_active(),
            "the mount dismounted"
        );
    }

    /// F7-2 — `Player.QuickGrapple`'s noItems gate (`Player.cs:6311-6319`):
    /// `flag3` is false for a Cursed-lock player, so the hook never fires; a
    /// dismounts-on-item-use mount (CanDismount) widens `flag3` and keeps the
    /// fire. The port previously skipped the gate entirely.
    #[test]
    fn f7_2_the_quick_grapple_refuses_the_cursed_no_items_player() {
        // A clean player fires (the control).
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.inventory[0] = crate::item::ItemSlot {
            kind: 84,
            name: "Grappling Hook",
            count: 1,
            prefix: 0,
        };
        // `Player.releaseHook` starts false (`Player.cs:1748`) and the edge
        // requires it true (`:27670-27681`): one key-up tick arms the latch.
        update_player(&mut app, 1.0 / 60.0);
        app.keys.insert(KeyCode::KeyE);
        update_player(&mut app, 1.0 / 60.0);
        let (flight, attached) = app.projectiles.hook_counts(app.local_id as u8);
        assert_eq!(flight + attached, 1, "the clean player fires");

        // Cursed + noItems: the `:6316-6319` return fires nothing.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.inventory[0] = crate::item::ItemSlot {
            kind: 84,
            name: "Grappling Hook",
            count: 1,
            prefix: 0,
        };
        {
            let p = app.player.as_mut().unwrap();
            // The C# Cursed lock is buff 23 (`Player.cs:11806-11810`:
            // `noItems = true; cursed = true`). The flags MUST come from the
            // buff: `ResetEffects` (`:18788-18789`) zeroes both at the tick
            // head and the buff scan re-sets them, so a direct field write
            // would be wiped before QuickGrapple runs.
            p.buffs.add_buff(23, 3600);
        }
        // Same release latch (`Player.cs:1748`, `:27670-27681`): the refused
        // fire must be the real edge, not the missing first-tick one.
        update_player(&mut app, 1.0 / 60.0);
        app.keys.insert(KeyCode::KeyE);
        update_player(&mut app, 1.0 / 60.0);
        let (flight, attached) = app.projectiles.hook_counts(app.local_id as u8);
        assert_eq!(flight + attached, 0, "Cursed + noItems refuses the fire");

        // The dismounts-on-item-use mount's flag3 escape (`:6312-6315`):
        // the real Rat mount (55, `Mount.cs:2376` dismountsOnItemUse; its
        // `UpdateEffects` sets `noItems` without Cursed) — no test override.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.inventory[0] = crate::item::ItemSlot {
            kind: 84,
            name: "Grappling Hook",
            count: 1,
            prefix: 0,
        };
        app.player.as_mut().unwrap().set_mount(55, false);
        // Key-up tick arms `releaseHook` and runs the Rat's `noItems` grant.
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.player.as_ref().unwrap().no_items
                && !app.player.as_ref().unwrap().cursed,
            "the Rat's transformation lock sets noItems, not Cursed"
        );
        app.keys.insert(KeyCode::KeyE);
        update_player(&mut app, 1.0 / 60.0);
        let (flight, attached) = app.projectiles.hook_counts(app.local_id as u8);
        assert_eq!(flight + attached, 1, "the dismountable mount widens flag3");
        assert!(
            !app.player.as_ref().unwrap().mount.is_active(),
            "the Rat early-dismounts on the item-use hook fire (`:6390-6393`)"
        );
    }

    /// Review probe (Phase 2 gate fix 2) — the `update_player` wiring
    /// consumption (`Player.cs:28447-28450` + `Minecart.HitTrackSwitch`,
    /// `Minecart.cs:1298-1305`): riding across a pressure track fires
    /// `Wiring::hit_switch` at the magnet tile exactly once per pass. The
    /// seeded red line flips the conveyor belt once — a second trip would flip
    /// it back. The `TR_CART` env-pin half stays screenshot-covered like
    /// `TR_HOOK` (a same-process env test is order-fragile with `OnceLock`).
    #[test]
    fn update_player_trips_the_pressure_track_through_wiring() {
        let mut app = flow_app(None, vec![], vec![]);
        // A 32x32 ride world: a straight rail on row 12 with the pressure
        // tile (frame 21, `_trackType == 1`) at x 14; a red wire on its own
        // tile runs down to a ConveyorBeltRight (422) — the wire hit toggles
        // it to ConveyorBeltLeft (421) (`Wiring.cs:1017-1032`).
        app.world = World::new("cart".into(), 32, 32);
        for x in 4..=24 {
            let i = app.world.index(x, 12);
            app.world.tiles[i] = Tile {
                kind: 314,
                frame_x: if x == 14 { 21 } else { 1 },
                frame_y: -1,
                ..Default::default()
            };
            app.world.tiles[i].flags |= FLAG_ACTIVE;
        }
        app.world.wires.set(14, 12, WireColor::Red, true);
        // The wire line below the rail row (the cart's body never reaches it).
        // Plain wire-only carriers: a 419 logic lamp here would run the E5-4
        // `SquareTileFrame` wake, whose area reframe treats this fresh
        // `World::new`'s empty `frame_important` table as "not important" and
        // rewrites the rail's track-id frame, breaking the ride.
        for y in 13..=14 {
            app.world.wires.set(14, y, WireColor::Red, true);
        }
        let i = app.world.index(14, 15);
        app.world.tiles[i] = Tile {
            kind: 422,
            ..Default::default()
        };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.world.wires.set(14, 15, WireColor::Red, true);
        // Mount and seat the cart five tiles left of the pressure tile, on
        // the frame-1 rail line (`row * 16 + 6`).
        let mut p = Player::spawn(&app.world);
        p.mount_cart();
        p.x = 10.0 * 16.0 + 8.0 - 10.0;
        p.y = 12.0 * 16.0 + 6.0 - 52.0;
        p.prev_x = p.x;
        p.prev_y = p.y;
        p.vx = 6.0;
        app.player = Some(p);
        // Hold right: the ride crosses the pressure tile and keeps going.
        app.keys.insert(KeyCode::KeyD);
        for _ in 0..20 {
            update_player(&mut app, 1.0 / 60.0);
        }
        let belt = app.world.tile(14, 15).unwrap().kind;
        assert_eq!(belt, 421, "the trip fired once through app.wiring");
        assert!(
            app.player
                .as_ref()
                .is_some_and(|p| p.cart_mounted && p.on_track),
            "the ride survived the pass"
        );
    }

    /// DW-3.1 — the `world_sim` drain: the tick's queued spark particles land
    /// in the App's shared `particles::DustPool` (the `Main.dust` analog) and the
    /// queued cues go out through `app.audio.play_at` (a silent no-op without
    /// an output device) — both pendings end up empty.
    /// The rig body: `seed` seeds the shared `UpdatePlayers` stream (the spark
    /// gates + pool draws), the camera rides the player (the pool's C# cull
    /// spans the view, `Dust.cs:102-108`), and the pool is reset after the
    /// settle ticks so the braking burst's landings count alone.
    fn braking_pool_count(seed: u64) -> usize {
        let mut app = flow_app(None, vec![], vec![]);
        // A straight rail on row 12 (frame 1) — the ride fixture.
        app.world = World::new("cart".into(), 64, 32);
        for x in 4..=56 {
            let i = app.world.index(x, 12);
            app.world.tiles[i] = Tile {
                kind: 314,
                frame_x: 1,
                frame_y: -1,
                ..Default::default()
            };
            app.world.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut p = Player::spawn(&app.world);
        p.mount_cart();
        p.x = 12.0 * 16.0 + 8.0 - 10.0;
        p.y = 12.0 * 16.0 + 6.0 - 52.0;
        p.prev_x = p.x;
        p.prev_y = p.y;
        p.vx = 12.0;
        // The camera rides the player: the pool's C# cull spans the view
        // (`Dust.cs:102-108`), so every drain's spawn passes it.
        app.camera = Vec2::new(p.x + 10.0, p.y + 26.0);
        app.player = Some(p);
        // The spark gates, the queued body rolls and the pool draws all ride
        // the shared `UpdatePlayers` stream (the C# `Main.rand`).
        *app.rngs.stream(RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(seed as i32);
        // The settle tick brings the previous tick's `onTrack` up.
        for _ in 0..2 {
            update_player(&mut app, 1.0 / 60.0);
        }
        // The settle ticks drained their own rolling sparks into the pool —
        // start the burst count clean.
        app.dust = tr_core::particles::DustPool::new();
        // Brake: hold left.
        app.keys.insert(KeyCode::KeyA);
        update_player(&mut app, 1.0 / 60.0);
        crate::minecart::live_type(&app.dust, 213)
    }

    #[test]
    fn update_player_drains_cart_sparks_into_the_pool() {
        // A stream seed whose braking tick lands 3 sparks — the seed search
        // now runs the whole tick+drain pipeline, because the pool's spawn
        // rolls ride the same stream (S1-E-1 phase 2) and the settle ticks'
        // landed bursts consume pool draws ahead of the brake.
        let seed = (1u64..=4096)
            .find(|&s| braking_pool_count(s) == 3)
            .expect("a seed braking into 3 sparks");
        assert_eq!(braking_pool_count(seed), 3);
    }

    /// W4-e10 — the cart-cue drain rides the wave-A style façade
    /// (`Player.cs:19983`/`:20041` Item55, `DelegateMethods.cs:251`/`:256`
    /// Item53/56): the audible ride's Item55 plays spend ONE case-2
    /// `Next(-20, -11)` pitch draw each on `UpdatePlayers` (style 55's
    /// negated arm, `LegacySoundPlayer.cs:615-616`); in the C# the Item55
    /// sound (`:19983`) plays BEFORE the spark rolls (`:19988-19999`), which
    /// the port queues from the producer; the silent twin plays nothing and its
    /// gate refuses before any pitch draw, so the two UpdatePlayers
    /// streams diverge by the audible cue's pitch draws.
    ///
    /// The witness compares the audible and muted runs of the SAME seeded
    /// tick (same world/player/seed 77) instead of a cue-only stream twin:
    /// the live tick draws backend values outside the cue drain
    /// (UpdateEquips/sun/pet tails), which the strict twin could not know.
    #[test]
    fn w4_e10_the_cart_cues_ride_the_style_facade_on_update_players() {
        let ride = |audible: bool| {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = World::new("cart".into(), 64, 32);
            for x in 4..=56 {
                let i = app.world.index(x, 12);
                app.world.tiles[i] = Tile {
                    kind: 314,
                    frame_x: 1,
                    frame_y: -1,
                    ..Default::default()
                };
                app.world.tiles[i].flags |= FLAG_ACTIVE;
            }
            let mut p = Player::spawn(&app.world);
            p.mount_cart();
            p.x = 12.0 * 16.0 + 8.0 - 10.0;
            p.y = 12.0 * 16.0 + 6.0 - 52.0;
            p.prev_x = p.x;
            p.prev_y = p.y;
            p.vx = 12.0;
            app.camera = Vec2::new(p.x + 10.0, p.y + 26.0);
            let cam_center = (p.x + 10.0, p.y + 26.0);
            app.player = Some(p);
            app.audio.set_listener(crate::sound::Listener {
                camera_center: cam_center,
                sound_volume: if audible { 1.0 } else { 0.0 },
                ambient_volume: 1.0,
                quiet_ambient_sounds: false,
                game_menu: false,
                generating_or_loading: false,
                server: false,
            });
            // Hold left so the LEFT rolling arm fires: `controlLeft &&
            // velocity.X > -maxRunSpeed` with the gate `velocity.X >= 0f`
            // (`Player.cs:19981-19983`); `vx = 12` braking leftward passes
            // the sign gate (the right arm `:20039-20041` needs
            // `velocity.X <= 0f`, so holding right while moving right never
            // enters it). The settle tick brings `onTrack` up and drains its
            // own cue.
            app.keys.insert(KeyCode::KeyA);
            update_player(&mut app, 1.0 / 60.0);
            // Re-seed AFTER the settle so both runs start from the same
            // stream state. The spark gate rolls and the queued body rolls
            // ride the shared UpdatePlayers stream (the C# Main.rand).
            *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(77);
            let before = app.audio.played_count();
            update_player(&mut app, 1.0 / 60.0);
            let plays = app.audio.played_count() - before;
            if audible {
                assert!(plays >= 1, "the rolling Item55 plays");
            } else {
                assert_eq!(plays, 0, "silent: the gate refuses before the draw");
            }
            (plays, app.rngs.stream(RngKey::UpdatePlayers).clone())
        };
        let (audible_plays, audible_stream) = ride(true);
        let (silent_plays, silent_stream) = ride(false);
        assert!(audible_plays >= 1, "the rolling Item55 plays");
        assert_eq!(silent_plays, 0, "silent: the gate refuses before the draw");
        assert_ne!(
            audible_stream, silent_stream,
            "the audible cue's case-2 pitch draws move UpdatePlayers"
        );
    }

    /// Finds a stream seed where one rolling call at `|vx| = vel_x` queues
    /// exactly `want` sparks — the gate rolls interleave with the per-spark
    /// request rolls (the rain.rs seed-search idiom, run against the same
    /// emitter constants the tick passes).
    #[allow(dead_code)]
    fn seed_with_spark_count(vel_x: f32, want: usize) -> tr_core::UnifiedRandom {
        for s in 1u64.. {
            let seed = tr_core::UnifiedRandom::new(s as i32);
            let mut rng = seed.clone();
            let mut sparks = Vec::new();
            crate::minecart::rolling_wheel_sparks(
                &mut Vec::new(),
                &mut sparks,
                &mut rng,
                glam::Vec2::new(100.0, 200.0),
                20,
                52,
                glam::Vec2::new(vel_x, 0.0),
                13.0,
                0.0,
                crate::minecart::SparkVariant::Sparks,
            );
            if sparks.len() == want {
                return seed;
            }
        }
        unreachable!()
    }

    /// W4-e10 — the full-bar mana drain (`Player.cs:19662-19672`): the
    /// last-point chunk queues the flag; the drain plays the unpositioned
    /// case-25 chime (no draws) and spawns 5 type-45 dust — each with the
    /// scale `Next(20, 26)` draw BEFORE `NewDust`'s six internals, all on
    /// `UpdatePlayers`. In C# both the chime and the five-dust loop sit under
    /// the same `(whoAmI == Main.myPlayer) & flag4` gate (`flag4` = a mana
    /// point was actually added, `Player.cs:19647-19671`); a muted listener
    /// only makes the chime inaudible, so the dust still spawns. The chime is
    /// draw-free, so both listeners end on the same UpdatePlayers stream.
    ///
    /// The witness compares the audible and muted runs of the SAME seeded
    /// tick instead of a burst-only stream twin: the live tick draws backend
    /// values outside the mana drain (UpdateEquips/sun/pet tails), which the
    /// strict twin could not know.
    #[test]
    fn w4_e10_the_full_mana_bar_plays_and_sparks_draw_exact() {
        let run = |audible: bool| {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = crate::test_world_helpers::ground();
            let mut p = Player::spawn(&app.world);
            // Park on the surface so the tick stands still (the regen
            // line's standing-still double).
            p.y = 120.0 * 16.0 - p.height;
            p.vy = 0.0;
            p.fall_start = 117; // the parked row — no fall-damage hit
            p.mana = 19;
            p.mana_max = 20;
            p.regen.mana_regen_count = 119;
            p.regen.mana_regen_delay = 0.0;
            app.camera = Vec2::new(p.x + 10.0, p.y + 20.0);
            app.player = Some(p);
            app.gfx_quality.max_dust_to_draw = 6000;
            app.audio.set_listener(crate::sound::Listener {
                camera_center: (app.camera.x, app.camera.y),
                sound_volume: if audible { 1.0 } else { 0.0 },
                ambient_volume: 1.0,
                quiet_ambient_sounds: false,
                game_menu: false,
                generating_or_loading: false,
                server: false,
            });
            let seed = 0x4655_4C4Ci32;
            *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
            let before = app.audio.played_count();
            update_player(&mut app, 1.0 / 60.0);
            let p = app.player.as_ref().unwrap();
            assert_eq!(p.mana, 20, "the last point landed");
            let plays = app.audio.played_count() - before;
            if audible {
                assert!(plays >= 1, "the audible listener hears the chime");
            } else {
                assert_eq!(plays, 0, "muted: the chime gate refuses");
            }
            let active: Vec<_> = (0..tr_core::particles::DUST_SENTINEL)
                .filter(|&i| app.dust.slot(i).active && app.dust.slot(i).dust_type == 45)
                .collect();
            assert_eq!(active.len(), 5, "the five mana sparkles (both listeners)");
            for &i in &active {
                let d = app.dust.slot(i);
                assert!(d.no_light && d.no_gravity);
                assert_eq!(d.alpha, 255);
            }
            (plays, app.rngs.stream(RngKey::UpdatePlayers).clone())
        };
        let (audible_plays, audible_stream) = run(true);
        let (_silent_plays, silent_stream) = run(false);
        assert!(audible_plays >= 1, "the chime plays for the audible listener");
        assert_eq!(
            audible_stream, silent_stream,
            "the chime is draw-free; the dust chain draws identically for both listeners"
        );
    }

    /// W4-e10 — the petrification transition's un-stone edge
    /// (`Player.cs:25398-25415`): the buff clearing fires the case-0 Dig
    /// at the top-left (the `Next(3)` variation + the `Next(-10, 11)`
    /// pitch after the gate) and 20 type-1 dust — each `NewDust`'s six
    /// internals then the `Next(2)` noGravity roll. The full draw chain
    /// on `UpdatePlayers`: 2 + 20×7 + the Revolver `Next(3)` decay = 143.
    #[test]
    fn w4_e10_the_unstone_edge_plays_dig_and_twenty_dust() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&app.world);
        p.y = 120.0 * 16.0 - p.height;
        p.vy = 0.0;
        p.fall_start = 117; // the parked row — no fall-damage hit
        p.buffs.add_buff(156, 600);
        app.camera = Vec2::new(p.x + 10.0, p.y + 20.0);
        app.player = Some(p);
        app.gfx_quality.max_dust_to_draw = 6000;
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (app.camera.x, app.camera.y),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        // Tick 1: UpdateBuffs scans the Petrified (156) buff and sets
        // `stoned`; the `:25398` edge reads the previous scan, so the stone
        // edge lands on tick 2.
        update_player(&mut app, 1.0 / 60.0);
        // Clear the buff; Tick 2 is the stone edge (hurt + Dig + dust) and
        // ResetEffects then clears `stoned` (`:25672`).
        app.player.as_mut().unwrap().buffs.clear_buff(156);
        update_player(&mut app, 1.0 / 60.0);
        // Tick 3 is the un-stone edge (Dig + 20 dust, no hurt): clean the
        // pool and re-seed so the chain starts clean.
        app.dust = tr_core::particles::DustPool::new();
        let seed = 0x5354_4F4Ei32;
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut twin = UnifiedRandom::new(seed);
        let before = app.audio.played_count();
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the un-stone Dig (no hurt on this edge)"
        );
        let active: Vec<_> = (0..tr_core::particles::DUST_SENTINEL)
            .filter(|&i| app.dust.slot(i).active && app.dust.slot(i).dust_type == 1)
            .collect();
        assert_eq!(active.len(), 20, "the twenty stone puffs");
        // The twin: `CheckCrackedBrickBreak`'s two `Next(2, 12)` rolls
        // (`Player.cs:23497-23501`, inside `move_vanilla` before the drains),
        // then the Dig's variation + pitch, then per dust the six
        // internals + the noGravity gate.
        let _ = twin.next_range(2, 12);
        let _ = twin.next_range(2, 12);
        let _ = twin.next_range(0, 3);
        let _ = twin.next_range(-10, 11);
        let mut no_gravity = 0;
        for _ in 0..20 {
            let _ = twin.next_max(16);
            let _ = twin.next_max(38);
            let _ = twin.next_range(-20, 21);
            let _ = twin.next_range(-20, 21);
            let _ = twin.next_max(3);
            let _ = twin.next_range(-20, 21);
            if twin.next_range(0, 2) == 0 {
                no_gravity += 1;
            }
        }
        // c26681 — `ItemCheck`'s non-Revolver `Main.rand.Next(3)` decay now
        // runs in `update_editing`, not in the `update_player` drain.
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            twin,
            "2 + 20x7 draws, exact order"
        );
        let flagged = active
            .iter()
            .filter(|&&i| app.dust.slot(i).no_gravity)
            .count();
        assert_eq!(flagged, no_gravity, "the Next(2) arms landed");
    }

    /// W4-e10 — the Stinky landing cue (`Player.cs:24004-24007`): a falling
    /// landing on the Poop Block 666 (or Poulder 712; Hive is 225, Honey is
    /// buff 48 — these tiles grant buff 120 Stinky, `:23908-23911`) queues the
    /// `SoundID.Item177` style play BEFORE
    /// the 20-dust `MakeFloorDust` loop (`:24009-24219`); the tick draws the
    /// case-2 default pitch (`Next(-6, 7)`) then 20x the NewDust chain
    /// (6 draws) + `Next(4)` (`:24185`) + `Next(3)` (`:24201`), then the
    /// `ItemCheck` non-Revolver decay `Next(3)` (`:43105`). A standing tick
    /// (falling false) stays silent.
    #[test]
    fn w4_e10_the_stinky_landing_plays_item177_once() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        // Replace the surface row under the spawn column with Poop Block 666.
        let mut p = Player::spawn(&app.world);
        let col = ((p.x + p.width * 0.5) / 16.0) as i32;
        for tx in (col - 2)..=(col + 2) {
            let i = app.world.index(tx, 120);
            app.world.tiles[i].kind = 666;
        }
        // Park one tick above the surface with a falling velocity. The
        // landing tick's `Collision.TileCollision` returns the clipped move
        // vector (`Player.cs:23745-23748` `position += velocity`), so the body
        // snaps to the Poop Block top with the 6-px gap as the velocity residual;
        // the NEXT tick's zero move settles `vy` and the `velocity.Y == 0f`
        // gate fires `FloorVisuals(falling)` (`Player.cs:28479-28481`) with
        // the pre-move falling latch (`:28267-28275`). The tile itself zeroes
        // the fall-damage counter (`Player.cs:25520-25522`), and the
        // fall_start pin keeps the grace honest.
        p.y = 120.0 * 16.0 - p.height - 6.0;
        p.vy = 6.0;
        p.fall_start = 117;
        app.camera = Vec2::new(p.x + 10.0, 120.0 * 16.0 - 20.0);
        app.player = Some(p);
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (app.camera.x, app.camera.y),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app.gfx_quality.max_dust_to_draw = 6000;
        let seed = 0x4849_5645i32;
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        // Tick 1: the landing tick — the body reaches the Poop Block top and
        // keeps the TileCollision gap as its residual velocity; no FloorVisuals
        // yet (`velocity.Y != 0`).
        update_player(&mut app, 1.0 / 60.0);
        {
            let p = app.player.as_ref().unwrap();
            assert!(
                p.vy > 0.0 && p.vy < 6.5,
                "the landing tick carries the TileCollision gap residual: vy={}",
                p.vy
            );
        }
        // Tick 2: the residual is consumed to 0 and FloorVisuals(falling)
        // fires the Item177 chime + 20-dust chain. Re-seed so the settle
        // tick's drain chain starts from a clean stream.
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut twin = UnifiedRandom::new(seed);
        let before = app.audio.played_count();
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.vy, 0.0, "the landing settled");
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the Item177 landing chime"
        );
        // `Player.cs:23497-23501`: `CheckCrackedBrickBreak`'s two `Next(2, 12)`
        // rolls run inside `move_vanilla` before the drains.
        let _ = twin.next_range(2, 12);
        let _ = twin.next_range(2, 12);
        // `Player.cs:24006`: the Item177 case-2 default pitch draws FIRST.
        let _ = twin.next_range(-6, 7);
        // `:24009-24219`: 20x `MakeFloorDust` for type 322, width 20 / height 6:
        // each NewDust's six internals (`Dust.cs:177-182`) + `Next(4)` (`:24185`)
        // + the falling `Next(3)` scale arm (`:24201`).
        for _ in 0..20 {
            let _ = twin.next_max(16); // pos.X (width 20 - 4)
            let _ = twin.next_max(2); // pos.Y (height 6 - 4)
            let _ = twin.next_range(-20, 21); // velocity.X
            let _ = twin.next_range(-20, 21); // velocity.Y
            let _ = twin.next_max(3); // frame.Y
            let _ = twin.next_range(-20, 21); // scale jitter
            let _ = twin.next_max(4); // `:24185`
            let _ = twin.next_max(3); // `:24201`
        }
        // c26681 — the non-Revolver `Next(3)` decay moved to `update_editing`.
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            twin,
            "pitch + 20x(NewDust + Next(4) + Next(3)), exact order"
        );
        // The next tick stands still (falling false) — no re-fire.
        let before = app.audio.played_count();
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.audio.played_count(), before, "the edge fires once");
    }

    #[test]
    fn the_revive_revalidates_the_bed_spawn() {
        // DW-3.3 — `Player.Spawn`'s bed re-validation (`Player.cs:37918-37923`):
        // an intact bed survives the revive, a destroyed one reverts the
        // spawn to the world spawn and clears the port's `bed_spawn`.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("bed".into(), 64, 48);
        {
            let w = &mut app.world;
            for x in 0..64 {
                let i = w.index(x, 20);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            // A minimal valid NPC room around the bed (the wood frame +
            // background walls — the room check needs the 60-tile interior).
            for x in 14..=26 {
                for y in 12..=20 {
                    let i = w.index(x, y);
                    w.tiles[i].wall = 27;
                    let border = x == 14 || x == 26 || y == 12 || y == 20;
                    if border {
                        w.tiles[i] = Tile {
                            kind: 9,
                            frame_x: -1,
                            frame_y: -1,
                            ..Default::default()
                        };
                        w.tiles[i].flags |= FLAG_ACTIVE;
                    }
                }
            }
            // The bed's bottom cell at (20, 19); the spawn cell (20, 20).
            // `frame_x: 36` is the C# pair for it: `num36 = myX - frameX/18
            // + 2 = 20 - 2 + 2 = 20` (`Player.cs:32958-32978`; frame_x 0
            // would give (22, 20)).
            let bed = w.index(20, 19);
            w.tiles[bed] = Tile {
                kind: 79,
                frame_x: 36,
                frame_y: 18,
                ..Default::default()
            };
            w.tiles[bed].flags |= FLAG_ACTIVE;
            w.bed_spawn = Some((20, 20));
        }
        // The load rebuild: `Player::spawn` reads the validated bed spawn
        // (DW-3.2's sim-side arm).
        app.player = Some(Player::spawn(&app.world));
        let bed = app.world.index(20, 19);
        {
            let p = app.player.as_mut().unwrap();
            p.start_death(&app.world, false, false);
        }
        // The stepper caps the steps per call — feed the 600-tick respawn
        // timer in frame-sized bites.
        for _ in 0..700 {
            update_player(&mut app, 1.0 / 60.0);
        }
        {
            let p = app.player.as_ref().unwrap();
            assert!(!p.dead, "the revive fired");
            assert_eq!(p.spawn_x, 20.0 * tr_core::TILE_PX + 8.0 - 10.0);
        }
        assert_eq!(app.world.bed_spawn, Some((20, 20)), "the intact bed stays");
        // The bed breaks — the next death reverts to the world spawn.
        app.world.tiles[bed].flags &= !FLAG_ACTIVE;
        {
            let p = app.player.as_mut().unwrap();
            p.start_death(&app.world, false, false);
        }
        for _ in 0..700 {
            update_player(&mut app, 1.0 / 60.0);
        }
        let w_spawn =
            (app.world.spawn_x as f32 * tr_core::TILE_PX + 8.0 - crate::player::WIDTH as f32 * 0.5);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.spawn_x, w_spawn, "the broken bed reverts the spawn");
        assert_eq!(app.world.bed_spawn, None);
    }

    // ------------------------------------------------------------------
    // S1-P-i54 — hotbar/quick-switch witnesses (written, not run — the
    // code-only swarm has no compiler). Every assert cites the C# line.
    // ------------------------------------------------------------------

    /// A headless App with a live player — the switch witnesses' rig.
    fn switch_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app
    }

    fn stocked(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: "",
            count,
            prefix: 0,
        }
    }

    #[test]
    fn s1_p_i54_a_digit_buffers_and_the_idle_tick_applies_it() {
        // `Player.cs:25270-25355` (the digits latch num7 + `Select`) +
        // `:25397` (`selectedItemState.Update()` applies when idle).
        let mut app = switch_app();
        app.inventory[3] = stocked(9, 5);
        app.world_key(KeyCode::Digit4);
        assert_eq!(app.selected, 0, "the press only buffers");
        assert_eq!(app.selection.buffered, 3);
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 3, "the idle tick applies the buffer");
        assert_eq!(app.selection.buffered, -1);
    }

    #[test]
    fn s1_p_i54_a_mid_swing_switch_defers_until_the_swing_ends() {
        // `Player.cs:412-422` — `CanChangeSelectedItemImmediately` is false
        // while `UsingOrReusingItem` (`:4055-4065`: itemAnimation > 0).
        let mut app = switch_app();
        app.inventory[1] = stocked(9, 5);
        app.swing = 0.5; // a live swing
        app.swing_max = 0.5;
        app.world_key(KeyCode::Digit2);
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 0, "the swing blocks the switch");
        assert_eq!(app.selection.buffered, 1, "the request stays armed");
        // The swing decays to 0 (the editing pass owns the decay; the
        // witness clears it directly) — the next tick applies.
        app.swing = 0.0;
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 1);
    }

    /// W4-f48 parry wave — the ShieldRaise wiring
    /// (`ItemCheck_ManageRightClickFeatures_ShieldRaise`, `Player.cs:
    /// 32000-32034` at the `:28494-28497` seam): the general check + the held
    /// 3823/4760 + `hasRaisableShield` + idle raise the shield and arm the
    /// parry window; the release lowers it, locks 15 and floors
    /// `attack_cd` at 20 ticks. The countdowns run every tick. WRITTEN
    /// NOT RUN (code-only mode).
    #[test]
    fn w4_f48_parry_the_shield_raise_wiring_arms_and_lowers_the_guard() {
        let mut app = flow_app(None, vec![], vec![]);
        let p = Player::spawn(&app.world);
        app.player = Some(p);
        app.inventory[app.selected] = stocked(3823, 1); // Brand of the Inferno
        // The Squire Shield in an accessory slot arms `has_raisable_shield`
        // through the tick's own equip fold (the `shieldSlot > 0` row).
        app.equip.armor[3] = stocked(3810, 1);
        // The general check: right held, use released last tick, no LMB,
        // inventory closed, idle.
        app.place_down = true;
        app.mine_released = true;
        app.mine_down = false;
        app.inventory_open = false;
        app.swing = 0.0;
        update_player(&mut app, 1.0 / 60.0);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.shield_raised, "the general check raises the shield");
            // The countdowns run BEFORE the toggle (`:32014` precedes
            // `:32033`): the raise arms window 1, the ++ lands next tick.
            assert_eq!(p.shield_parry_time_left, 1, "the raise arms window 1");
        }
        // The release: the guard lowers, cooldown 15, attack_cd >= 20/60.
        app.place_down = false;
        update_player(&mut app, 1.0 / 60.0);
        {
            let p = app.player.as_ref().unwrap();
            assert!(!p.shield_raised);
            // The window ticked 1 → 2 first, then the lower cleared it;
            // the cooldown armed 15 AFTER this tick's countdown.
            assert_eq!(p.shield_parry_cooldown, 15);
            assert_eq!(p.shield_parry_time_left, 0);
        }
        assert!(app.attack_cd >= 20.0 / 60.0 - 1e-6, "ApplyAttackCooldown(20)");
        // No raisable shield: no guard even with the general check.
        let mut b = flow_app(None, vec![], vec![]);
        let p = Player::spawn(&b.world);
        b.player = Some(p);
        b.inventory[b.selected] = stocked(3823, 1);
        b.place_down = true;
        b.mine_released = true;
        b.mine_down = false;
        update_player(&mut b, 1.0 / 60.0);
        assert!(!b.player.as_ref().unwrap().shield_raised, "no shield, no guard");
    }

    /// W4-f48 parry wave — the ready-burst drain's draw order
    /// (`Player.cs:32020-32026`): per dust the `Next(10,16) * 0.1` scale
    /// ARGUMENT evaluates before `Dust.NewDust`'s internal rolls, all ten
    /// on the `UpdatePlayers` stream (the ShieldRaise call runs inside
    /// `Player.Update`). The witness pins exactly ten active type-45 dusts
    /// with the post-arms and the stream twin: the tick's stream equals a
    /// prefix + 10x(Next(10,16) then the six NewDust draws) + a suffix.
    #[test]
    fn w4_f48_parry_the_ready_burst_draws_scale_then_spawn_per_dust() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&app.world);
        // Park on the surface so the tick stands still (the burst anchor then
        // equals the pre-tick centre), like the floor-dust fixture.
        p.y = 120.0 * 16.0 - p.height;
        p.vy = 0.0;
        p.fall_start = 117;
        // The queue stands in for the zero-cooldown tick (the countdown
        // witness in player.rs pins the arming); the camera parks on the
        // player so the off-screen cull passes.
        p.facing = 1;
        p.shield_parry_cooldown = 1;
        let (pcx, pcy) = p.center();
        app.camera = Vec2::new(pcx, pcy);
        app.player = Some(p);
        app.gfx_quality.max_dust_to_draw = 6000;
        let seed = 0x5041_5252i32;
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let base = app.rngs.stream(RngKey::UpdatePlayers).clone();
        update_player(&mut app, 1.0 / 60.0);
        let after = app.rngs.stream(RngKey::UpdatePlayers).clone();
        // C# `Player.cs:32022`: anchor = Center + (direction * 6, -14) for
        // direction +1; the ShieldRaise wiring runs after the tick's movement,
        // so the post-tick centre is the pre-burst centre.
        let (acx, acy) = app.player.as_ref().unwrap().center();
        let ax = acx + 6.0;
        let ay = acy - 14.0;
        // 1. The burst: exactly ten active type-45 dusts.
        let actual: Vec<usize> = (0..tr_core::particles::DUST_SENTINEL)
            .filter(|&i| {
                let d = app.dust.slot(i);
                d.active && d.dust_type == 45
            })
            .collect();
        assert_eq!(actual.len(), 10, "the ten-dust parry burst");
        // 2. The stream twin: every `UnifiedRandom` draw advances exactly one
        // InternalSample, so state equality depends only on the draw COUNT —
        // a blind prefix/suffix search would match at prefix 0 once the tick
        // has any pre-burst draw (`CheckCrackedBrickBreak`'s two `Next(2, 12)`
        // rolls, `Player.cs:23497-23501`, sit ahead of the burst). Locate the
        // prefix by making the burst's first dust reproduce the real slot,
        // then assert every dust field against the aligned twin below.
        let burst = |rng: &mut UnifiedRandom| {
            for _ in 0..10 {
                let _ = rng.next_range(10, 16); // the scale ARGUMENT first
                let _ = rng.next_max(6); // NewDust w=10: pos.X
                let _ = rng.next_max(12); // NewDust h=16: pos.Y
                let _ = rng.next_range(-20, 21); // velocity.X
                let _ = rng.next_range(-20, 21); // velocity.Y
                let _ = rng.next_max(3); // frame.Y
                let _ = rng.next_range(-20, 21); // scale jitter
            }
        };
        let d0 = app.dust.slot(actual[0]);
        let mut found: Option<UnifiedRandom> = None;
        for p_draws in 0..=200 {
            let mut probe = base.clone();
            for _ in 0..p_draws {
                let _ = probe.next_max(2);
            }
            let mut check = probe.clone();
            let arg = check.next_range(10, 16) as f32 * 0.1;
            let ex = ax + check.next_max(6) as f32 + 4.0;
            let ey = ay + check.next_max(12) as f32 + 4.0;
            let _ = check.next_range(-20, 21);
            let _ = check.next_range(-20, 21);
            let _ = check.next_max(3);
            let es = (1.0 + check.next_range(-20, 21) as f32 * 0.01) * arg;
            if (d0.position.x - ex).abs() < 1e-4
                && (d0.position.y - ey).abs() < 1e-4
                && (d0.scale - es).abs() < 1e-6
            {
                found = Some(probe);
                break;
            }
        }
        let mut twin = found.expect(
            "the tick's UpdatePlayers stream is prefix + 10x(Next(10,16) + six NewDust draws) + suffix",
        );
        // The burst must be followed only by a small suffix (the post-burst
        // tail draws) to reach the tick's final state.
        let mut post = twin.clone();
        burst(&mut post);
        let mut suffix_ok = post == after;
        for _ in 0..=200 {
            if suffix_ok {
                break;
            }
            let _ = post.next_max(2);
            suffix_ok = post == after;
        }
        assert!(
            suffix_ok,
            "the tick's UpdatePlayers stream is prefix + 10x(Next(10,16) + six NewDust draws) + suffix"
        );
        // 3. Every dust matches the twin's field writes (position, velocity
        // * 0.5, frame.Y, scale) + the burst's post-arms (`:32023-32025`).
        for (k, &i) in actual.iter().enumerate() {
            let arg = twin.next_range(10, 16) as f32 * 0.1;
            let ex = ax + twin.next_max(6) as f32 + 4.0;
            let ey = ay + twin.next_max(12) as f32 + 4.0;
            let evx = twin.next_range(-20, 21) as f32 * 0.1 * 0.5;
            let evy = twin.next_range(-20, 21) as f32 * 0.1 * 0.5;
            let efy = 10 * twin.next_max(3);
            let es = (1.0 + twin.next_range(-20, 21) as f32 * 0.01) * arg;
            let d = app.dust.slot(i);
            assert!(d.no_light, "dust {k}: noLight = true (:32023)");
            assert!(d.no_gravity, "dust {k}: noGravity = true (:32024)");
            assert_eq!(d.alpha, 255, "dust {k}: alpha");
            assert_eq!(
                d.color,
                tr_core::particles::Color::new(255, 100, 0, 127),
                "dust {k}: colour"
            );
            assert!((d.position.x - ex).abs() < 1e-4, "dust {k}: x");
            assert!((d.position.y - ey).abs() < 1e-4, "dust {k}: y");
            assert!(
                (d.velocity.x - evx).abs() < 1e-6,
                "dust {k}: velocity.x * 0.5"
            );
            assert!(
                (d.velocity.y - evy).abs() < 1e-6,
                "dust {k}: velocity.y * 0.5"
            );
            assert_eq!(d.frame_y, efy, "dust {k}: frame.Y");
            assert!(
                (d.scale - es).abs() < 1e-6,
                "dust {k}: scale = Next(10,16) * 0.1 times the jitter"
            );
        }
    }

    #[test]
    fn s1_p_i54_a_buffered_switch_interrupts_the_channel_the_same_tick() {
        // `Player.cs:43210-43217` — `HasBufferedChange` forces flag5 false
        // and `!flag5` clears `channel` the SAME tick; the switch itself
        // lands the next tick (`CanChangeSelectedItemImmediately` reads
        // the now-off channel, `:4055-4065`). The interrupt clears MAIN's
        // channel seam (channel/channel_item/channel_target), not the
        // i20 branch's future channel_shoot field.
        let mut app = switch_app();
        app.inventory[2] = stocked(4, 1); // the Iron Broadsword — non-channel
        {
            let p = app.player.as_mut().unwrap();
            p.channel = true;
            p.channel_item = 113; // the Magic Missile's kind
            p.channel_target = Vec2::new(500.0, 400.0);
        }
        app.world_key(KeyCode::Digit3);
        update_player(&mut app, 1.0 / 60.0);
        {
            let p = app.player.as_ref().unwrap();
            assert!(!p.channel, "the buffered switch dropped the channel");
            assert_eq!(p.channel_item, 0);
            assert_eq!(p.channel_target, Vec2::ZERO);
        }
        assert_eq!(app.selected, 0, "the switch itself waits one tick");
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 2, "the switch lands once idle");
        assert_eq!(app.item_time, 0.0, "OnSelectionChanged :537");
    }

    #[test]
    fn s1_p_i54_the_wheel_cycles_the_hotbar_latch_backward() {
        // `Player.cs:32085` (`ScrollWheelDelta / -120`: wheel-up steps
        // BACK) + `:32089` (the cycle base is the latched Hotbar, not the
        // live/overridden slot). A real LineDelta wheel notch UP is driven
        // through the input seam (`world_wheel_step` → `apply_hotbar_wheel`).
        let mut app = switch_app();
        app.selection.hotbar = 7;
        app.selected = 2; // an overridden live slot
        app.selection.overridden = 7;
        // One wheel notch UP (`LineDelta y = +1` → raw +120 → step +1):
        // 7 - 1 = 6, NOT 2 + 1 = 3.
        let step = app.world_wheel_step(winit::event::MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(step, 1, "wheel-UP is a +1 notch (the C# -120 division)");
        app.apply_hotbar_wheel(step);
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 6);
        assert_eq!(app.selection.hotbar, 6);
        // The wrap: notch up from 0 lands on 9 (`ClampHotbarOffset`,
        // `:32190-32201`).
        app.selection.hotbar = 0;
        let step = app.world_wheel_step(winit::event::MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(step, 1);
        app.apply_hotbar_wheel(step);
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 9);
        // Wheel-DOWN (`y = -1` → step -1) forward: 9 → 0 wrap.
        let step = app.world_wheel_step(winit::event::MouseScrollDelta::LineDelta(0.0, -1.0));
        assert_eq!(step, -1, "wheel-DOWN is a -1 notch");
        app.apply_hotbar_wheel(step);
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 0, "ClampHotbarOffset(9 + 1) wraps to 0");
    }

    #[test]
    fn s1_p_i54_smart_select_overrides_to_the_pickaxe_and_restores() {
        // `Player.cs:17511-17533` (the override arm) + `:17535-17722` (the
        // lookup) + `:504-533` (the restore). LeftShift (`cTorch`) held
        // over a stone tile picks the pickaxe; releasing restores.
        let mut app = switch_app();
        app.world = World::new("ss".into(), 40, 40);
        let i = app.world.index(11, 10);
        app.world.tiles[i] = Tile {
            kind: 1, // stone
            ..Default::default()
        };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let mut p = Player::spawn(&app.world);
        p.x = 160.0;
        p.y = 160.0;
        app.player = Some(p);
        app.inventory[5] = stocked(1, 1); // the Iron Pickaxe
        // The mouse over tile (11, 10): camera at the player centre, the
        // deterministic 1280x720 screen, zoom 1.
        app.camera = Vec2::new(170.0, 181.0);
        app.mouse_pos = Vec2::new(
            640.0 + (11.0 * 16.0 + 8.0 - 170.0),
            360.0 + (10.0 * 16.0 + 8.0 - 181.0),
        );
        app.keys.insert(KeyCode::ShiftLeft);
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 5, "the pickaxe overrides");
        assert_eq!(app.selection.overridden, 0, "the old slot stored");
        // Release LeftShift: the restore lands.
        app.keys.remove(&KeyCode::ShiftLeft);
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 0, "the restore");
        assert_eq!(app.selection.overridden, -1);
    }

    #[test]
    fn s1_p_i54_quick_heal_drinks_the_best_potion_and_arms_the_sickness() {
        // `Player.cs:5496-5542`: the H press heals, decrements, arms buff
        // 21 at 3600 (`Item.potionDelay`, `Item.cs:86`) and spawns the
        // green number; NO swing (ItemCheck_TryStartUse only gates).
        let mut app = switch_app();
        app.inventory[4] = stocked(188, 3); // the Healing Potion, heal 100
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 50;
            p.max_hp = 200;
            // `Player.cs:18489` — ResetEffects sets `statLifeMax2 = statLifeMax`
            // each tick; the rig bypasses ResetEffects, so mirror it or the
            // heal clamps to the field's default.
            p.stat_life_max2 = 200;
        }
        // C# `Player.releaseQuickHeal` starts false (not ready, `Player.cs:1754`):
        // the unheld first tick arms the inverted prev latch.
        update_player(&mut app, 1.0 / 60.0);
        app.keys.insert(KeyCode::KeyH);
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, 150, "the 100 heal landed");
        let sick = p.buffs.find_buff_index(21).expect("the sickness armed");
        // The quick action runs before the tick's `UpdateBuffs` head (the
        // C# `controlQuickHeal` block, `:25000-25011`, precedes the
        // `UpdateBuffs` call at `:25747`), so the first decrement lands
        // the same tick: 3600 - 1.
        assert_eq!(p.buffs.buff_time[sick], 3599);
        assert_eq!(app.inventory[4].count, 2, "the stack decremented");
        assert_eq!(app.swing, 0.0, "no item animation on the quick drink");
        assert!(
            app.combat_texts.iter().any(|t| t.active),
            "the HealEffect number spawned (:52588-52591)"
        );
        // The held key does not re-fire (the releaseQuickHeal latch,
        // `:25000-25011`) — and the sickness gates it anyway (`:5498`).
        let hp = p.hp;
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.player.as_ref().unwrap().hp, hp);
        assert_eq!(app.inventory[4].count, 2);
    }

    #[test]
    fn s1_p_i54_quick_heal_gates_on_full_life_and_sickness() {
        // `Player.cs:5498` — the gate chain.
        let mut app = switch_app();
        app.inventory[0] = stocked(188, 3);
        app.keys.insert(KeyCode::KeyH);
        // Full life: no drink.
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.inventory[0].count, 3, "full life refuses");
        // Sickness live: no drink even hurt.
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 10;
            p.buffs.add_buff(21, 100);
        }
        app.keys.remove(&KeyCode::KeyH);
        update_player(&mut app, 1.0 / 60.0); // re-arm the release latch
        app.keys.insert(KeyCode::KeyH);
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.inventory[0].count, 3, "the sickness refuses");
        assert_eq!(app.player.as_ref().unwrap().hp, 10);
    }

    #[test]
    fn s1_p_i54_quick_heal_mushroom_uses_the_1800_delay() {
        // `ApplyPotionDelay` (`Player.cs:52508-52543`): the Mushroom (5)
        // arms `mushroomDelayTime` = 1800 (`Item.cs:92`), not 3600.
        let mut app = switch_app();
        app.inventory[0] = stocked(5, 2);
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 100;
            p.max_hp = 200;
            // `Player.cs:18489` — the ResetEffects mirror (see the 3600 test).
            p.stat_life_max2 = 200;
        }
        // Unheld first tick arms the releaseQuickHeal latch (C# starts not ready).
        update_player(&mut app, 1.0 / 60.0);
        app.keys.insert(KeyCode::KeyH);
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, 115, "the 15 heal");
        let sick = p.buffs.find_buff_index(21).unwrap();
        // 1800 - 1: the same-tick buff decrement (see the 3600 witness).
        assert_eq!(p.buffs.buff_time[sick], 1799, "the mushroom delay");
    }

    #[test]
    fn s1_p_i54_quick_heal_strange_brew_draws_sound_delay_heal_iframe() {
        // RNG order (`UpdatePlayers`): the single UseSound play's case-2
        // draw FIRST (`Player.cs:5511`), then `Next(2400, 4201)` (`:52514`),
        // then `Next(healLife, 121)` (`:52553`), then `NextFloat` (`:52556`).
        // The witness mirrors the draws on a CLONE of the pristine stream.
        let mut app = switch_app();
        app.inventory[0] = stocked(3001, 2); // the Strange Brew, healLife 70
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 10;
            p.max_hp = 200;
            // `Player.cs:18489` — ResetEffects sets `statLifeMax2 = statLifeMax`
            // each tick; the quick action runs before the tick head's reset, so
            // mirror it (the 3600 witness / C# pre-tick state) or the heal
            // clamps to the field's default 100.
            p.stat_life_max2 = 200;
        }
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        // Mirror `play_use_sound`'s single case-2 roll for the 3001 row's style.
        let style = crate::soundid::SOUND_STYLES
            [crate::item::initial_use_sound(3001).unwrap().0 as usize];
        let mut roll = |lo: i32, hi: i32| expect.next_range(lo, hi);
        let _ = crate::sound::item_use_case2(style.style, app.music_pitch, &mut roll);
        let expected_delay = expect.next_range(2400, 4201);
        let expected_heal = expect.next_range(70, 121);
        let expected_iframe_roll = expect.next_float();
        // The HealEffect's two position-jitter draws (`CombatText.cs:88-89`)
        // follow — the witness does not assert them, but they must stay
        // AFTER the heal rolls (the spawn runs last in `quick_heal`).
        let _ = &mut expect; // the twin stream stays aligned for a future pin
        // Fresh `App` seeds the inverted latch true = C# `releaseQuickHeal`
        // false (not ready, `Player.cs:1754`); arm it without spending a
        // tick's RNG so the mirror below stays aligned.
        app.quick_heal_prev = false;
        app.keys.insert(KeyCode::KeyH);
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        let sick = p.buffs.find_buff_index(21).unwrap();
        // -1: the same-tick buff decrement (see the 3600 witness).
        assert_eq!(p.buffs.buff_time[sick], expected_delay - 1, "the delay roll");
        assert_eq!(p.hp, 10 + expected_heal, "the heal roll");
        let expected_immune = if expected_iframe_roll <= 0.1 {
            240
        } else if expected_iframe_roll <= 0.3 {
            120
        } else if expected_iframe_roll <= 0.6 {
            60
        } else {
            0
        };
        if expected_immune > 0 {
            // -1: the same-tick `update_immunity` decrement (the port's
            // quick action precedes the tick head — see the 3600 witness).
            assert_eq!(p.immune_time, expected_immune - 1, "the i-frame ladder");
        }
    }

    /// c2875 — the LIVE `potions::quick_heal` Strange Brew draw order:
    /// `Player.cs:5511` plays the UseSound ONCE (a single case-2
    /// `Next(-6, 7)` draw), then `Next(2400, 4201)` (`:52514`),
    /// `Next(healLife, 121)` (`:52553`) and `NextFloat` (`:52556`). Exercises
    /// the drink directly so the now-running tick tail cannot mask a shifted
    /// mirror.
    #[test]
    fn s1_p_i54_quick_heal_strange_brew_live_draw_order_matches_one_sound() {
        let mut app = switch_app();
        app.inventory[0] = stocked(3001, 2); // the Strange Brew, healLife 70
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 10;
            p.max_hp = 200;
            p.stat_life_max2 = 200; // `Player.cs:18489` ResetEffects mirror
        }
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let style = crate::soundid::SOUND_STYLES
            [crate::item::initial_use_sound(3001).unwrap().0 as usize];
        let mut roll = |lo: i32, hi: i32| expect.next_range(lo, hi);
        let _ = crate::sound::item_use_case2(style.style, app.music_pitch, &mut roll);
        let expected_delay = expect.next_range(2400, 4201);
        let expected_heal = expect.next_range(70, 121);
        let expected_iframe_roll = expect.next_float();
        assert!(crate::potions::quick_heal(&mut app), "the brew was drunk");
        let p = app.player.as_ref().unwrap();
        let sick = p.buffs.find_buff_index(21).expect("the sickness armed");
        assert_eq!(p.buffs.buff_time[sick], expected_delay, "the delay roll");
        assert_eq!(p.hp, 10 + expected_heal, "the heal roll");
        let expected_immune = if expected_iframe_roll <= 0.1 {
            240
        } else if expected_iframe_roll <= 0.3 {
            120
        } else if expected_iframe_roll <= 0.6 {
            60
        } else {
            0
        };
        assert_eq!(p.immune_time, expected_immune, "the i-frame ladder");
    }

    #[test]
    fn s1_p_i54_quick_mount_plays_the_use_sound_without_a_swing() {
        // `Player.cs:6073-6077` — the UseSound at base.Center after
        // SetMount; `Mount.cs:6269-6379` never animates. The port's old
        // swing/attack_cd arming was an invention (S1-P-i54 removed it).
        let mut app = switch_app();
        app.inventory[0] = stocked(2430, 1); // the Slimy Saddle
        // Settle the first-tick ambient/music cues so the measured delta is
        // the saddle chime alone.
        update_player(&mut app, 1.0 / 60.0);
        app.keys.insert(KeyCode::KeyR);
        let before = app.audio.played_count();
        update_player(&mut app, 1.0 / 60.0);
        assert!(app.player.as_ref().unwrap().mount.is_active());
        assert_eq!(app.audio.played_count(), before + 1, "the saddle chime");
        assert_eq!(app.swing, 0.0, "no swing on the quick mount");
        assert_eq!(app.attack_cd, 0.0, "no attack cooldown either");
    }

    /// M4-PROJ-8 phase 2 — the summon seam's tick-level behaviour: the recount
    /// (`Player.cs:25746`), the dead-path recount (`:24929-24931`) and the
    /// `UpdateEquips` cap rows (`:13189-14038`/`:15416-15431`).
    mod summon_tests {
        use super::*;
        use crate::projectile::ProjectilePool;

        /// Deactivates a slot through the public key path (`key_of` +
        /// `kill_remote`) — the pool's `Kill` stand-in between ticks.
        fn kill_pool_slot(pool: &mut ProjectilePool, slot: usize) {
            let key = pool.key_of(slot);
            let (owner, slot, generation) = crate::net::projectile_key_parts(key);
            pool.kill_remote(slot, owner, generation);
        }

        /// The live pool's owned counts (owner 0 — the port's whoAmI) for the
        /// given kinds.
        fn live_counts(pool: &ProjectilePool, kinds: &[u16]) -> Vec<i32> {
            kinds
                .iter()
                .map(|&k| {
                    pool.slots()
                        .iter()
                        .filter(|p| p.active && p.owner == 0 && p.kind == k)
                        .count() as i32
                })
                .collect()
        }

        /// The live pool's highest `originalDamage` among owner-0 slots of
        /// `kind` (0 when none — the recount zeroed it).
        fn live_max(pool: &ProjectilePool, kind: u16) -> i32 {
            pool.slots()
                .iter()
                .filter(|p| p.active && p.owner == 0 && p.kind == kind)
                .map(|p| p.original_damage)
                .max()
                .unwrap_or(0)
        }

        /// DW-2.1 — the reset→recount order leaves every counter equal to the
        /// live pool after each tick, no drift over 600 ticks (with mid-run
        /// spawns and kills churning the pool). The budgets stay at the 1/1
        /// base with no cap sources. `tick_ammo` drives ONLY `update_player`
        /// (the Player.Update boundary): `numMinions = 0` (`:28489`) is the
        /// last write there, and the pool pass that accumulates it
        /// (`ProjectilePool::summon_tick_block`, `projectile.rs:31662-31671`,
        /// the C# `Projectile.cs:16742-16748`) runs later in the frame, so
        /// `numMinions` is asserted at the boundary only.
        #[test]
        fn test_DW_2_1_the_recount_tracks_the_pool_over_600_ticks() {
            let mut app = ammo_app();
            {
                let pool = &mut app.projectiles;
                pool.spawn_with_data_ai_owned(373, 0, 100.0, 100.0, 0.0, 0.0, 10, 1.0, 0.0, 0.0);
                pool.spawn_with_data_ai_owned(308, 0, 130.0, 100.0, 0.0, 0.0, 10, 1.0, 0.0, 0.0);
                pool.spawn(
                    3,
                    0,
                    glam::Vec2::new(150.0, 100.0),
                    glam::Vec2::ZERO,
                    5,
                    1.0,
                    false,
                );
                // A foreign-owner slot — never counted (the C# `owner != i` skip).
                pool.spawn(
                    3,
                    1,
                    glam::Vec2::new(150.0, 130.0),
                    glam::Vec2::ZERO,
                    5,
                    1.0,
                    false,
                );
                let tiger1 = pool
                    .spawn(
                        831,
                        0,
                        glam::Vec2::new(160.0, 100.0),
                        glam::Vec2::ZERO,
                        40,
                        1.0,
                        false,
                    )
                    .unwrap();
                pool.set_original_damage(tiger1, 40);
                let tiger2 = pool
                    .spawn(
                        831,
                        0,
                        glam::Vec2::new(170.0, 100.0),
                        glam::Vec2::ZERO,
                        90,
                        1.0,
                        false,
                    )
                    .unwrap();
                pool.set_original_damage(tiger2, 90);
                let abigail = pool
                    .spawn(
                        970,
                        0,
                        glam::Vec2::new(180.0, 100.0),
                        glam::Vec2::ZERO,
                        55,
                        1.0,
                        false,
                    )
                    .unwrap();
                pool.set_original_damage(abigail, 55);
            }
            let kinds = [3u16, 266, 308, 373, 831, 970];
            for tick in 0..600 {
                if tick == 200 {
                    app.projectiles.spawn(
                        266,
                        0,
                        glam::Vec2::new(190.0, 100.0),
                        glam::Vec2::ZERO,
                        10,
                        1.0,
                        false,
                    );
                }
                if tick == 400 {
                    // Kill one storm tiger — the maximum drops to the survivor's.
                    let victim = app
                        .projectiles
                        .slots()
                        .iter()
                        .position(|p| p.active && p.owner == 0 && p.kind == 831)
                        .unwrap();
                    kill_pool_slot(&mut app.projectiles, victim);
                }
                tick_ammo(&mut app);
                let p = app.player.as_ref().unwrap();
                let expected = live_counts(&app.projectiles, &kinds);
                let got: Vec<i32> = kinds
                    .iter()
                    .map(|&k| p.owned_projectile_counts[usize::from(k)])
                    .collect();
                assert_eq!(got, expected, "tick {tick}: the counts mirror the pool");
                assert_eq!(
                    p.highest_storm_tiger_gem_original_damage,
                    live_max(&app.projectiles, 831),
                    "tick {tick}"
                );
                assert_eq!(
                    p.highest_abigail_counter_original_damage,
                    live_max(&app.projectiles, 970),
                    "tick {tick}"
                );
                assert_eq!(
                    p.num_minions, 0,
                    "tick {tick}: the Player.Update boundary reset (:28489; \
                     tick_ammo stops before the pool pass, whose \
                     summon_tick_block books the live minions at projectile.rs:31670)"
                );
                assert_eq!((p.max_minions, p.max_turrets), (1, 1), "tick {tick}");
            }
        }

        /// DW-2.1 dirty variant — death mid-tick: the counters reset
        /// (`Player.cs:17111`) while the pool stays intact and the
        /// dead-path recount still runs (`:24929-24931`); the buff arms do not.
        #[test]
        fn test_DW_2_1_dead_player_resets_counters_and_keeps_the_pool() {
            let mut app = ammo_app();
            app.projectiles
                .spawn_with_data_ai_owned(373, 0, 100.0, 100.0, 0.0, 0.0, 10, 1.0, 0.0, 0.0);
            tick_ammo(&mut app);
            {
                let p = app.player.as_mut().unwrap();
                assert_eq!(p.owned_projectile_counts[373], 1);
                p.num_minions = 3;
                p.buffs.add_buff(64, 100);
                p.start_death(&app.world, false, false);
            }
            tick_ammo(&mut app);
            let p = app.player.as_ref().unwrap();
            assert!(p.dead);
            assert_eq!(p.num_minions, 0, "UpdateDead zeroes it (:17111)");
            assert_eq!(
                p.owned_projectile_counts[373], 1,
                "the dead path still recounts (:24929-24931)"
            );
            assert_eq!(app.projectiles.active_count(), 1, "the pool is intact");
            // The C# dead tick wipes every non-persistent buff
            // (`Player.cs:17097-17104`), so buff 64 is gone rather than
            // frozen; the dead path still returns before `UpdateBuffs`.
            assert!(
                p.buffs.find_buff_index(64).is_none(),
                "the death wipe clears non-persistent buffs (:17097-17104)"
            );
            assert!(!p.slime);
        }

        /// A01-0068 — `Player.Update`'s ghost arm (`Player.cs:24922-24926`):
        /// `Ghost()` -> `ResetEffects()` -> `ResetProjectileCaches()`
        /// (`:6710`, `:18911`, `:12293-12301`) and the early return skips
        /// `UpdateProjectileCaches`, which runs only in the dead branch
        /// (`:24930-24931`). The caches stay zeroed on a ghost tick even with
        /// live owned projectiles; the dead-only tick is the recount control.
        #[test]
        fn a01_0068_ghost_tick_keeps_projectile_caches_zeroed() {
            let mut app = ammo_app();
            {
                let pool = &mut app.projectiles;
                pool.spawn(
                    373,
                    0,
                    Vec2::new(100.0, 100.0),
                    Vec2::ZERO,
                    10,
                    1.0,
                    false,
                );
                let tiger = pool
                    .spawn(
                        831,
                        0,
                        Vec2::new(110.0, 100.0),
                        Vec2::ZERO,
                        50,
                        1.0,
                        false,
                    )
                    .unwrap();
                pool.set_original_damage(tiger, 50);
            }
            {
                let p = app.player.as_mut().unwrap();
                // Pre-poison as if the last live tick had filled the caches.
                p.owned_projectile_counts[373] = 1;
                p.owned_projectile_counts[831] = 1;
                p.highest_storm_tiger_gem_original_damage = 50;
                p.highest_abigail_counter_original_damage = 7;
                p.ghost = true;
                p.dead = true;
                // Keep the dead branch's respawn timer running so the
                // dead-only control tick does not revive (`Player.cs:17157`).
                p.respawn_timer = 3600;
            }
            tick_ammo(&mut app);
            {
                let p = app.player.as_ref().unwrap();
                assert!(p.ghost && p.dead, "the hardcore ghost stays in the ghost arm");
                assert_eq!(
                    p.owned_projectile_counts[373], 0,
                    "ghost tick leaves the reset count zero"
                );
                assert_eq!(
                    p.owned_projectile_counts[831], 0,
                    "ghost tick leaves the reset count zero"
                );
                assert_eq!(
                    p.highest_storm_tiger_gem_original_damage, 0,
                    "ghost tick leaves the reset storm-tiger max zero"
                );
                assert_eq!(
                    p.highest_abigail_counter_original_damage, 0,
                    "ghost tick leaves the reset abigail max zero"
                );
            }
            assert_eq!(app.projectiles.active_count(), 2, "the pool is intact");
            // Control: the dead-only branch (ghost cleared) still recounts.
            app.player.as_mut().unwrap().ghost = false;
            tick_ammo(&mut app);
            {
                let p = app.player.as_ref().unwrap();
                assert!(p.dead && !p.ghost, "the dead branch is the control");
                assert_eq!(
                    p.owned_projectile_counts[373], 1,
                    "dead branch still recounts (Player.cs:24930-24931)"
                );
                assert_eq!(
                    p.owned_projectile_counts[831], 1,
                    "dead branch still recounts (Player.cs:24930-24931)"
                );
                assert_eq!(
                    p.highest_storm_tiger_gem_original_damage, 50,
                    "dead branch still recounts (Player.cs:24930-24931)"
                );
                assert_eq!(
                    p.highest_abigail_counter_original_damage, 0,
                    "no live 970 in the pool"
                );
            }
        }

        /// DW-2.3 — the cap buffs move the budgets by the verbatim deltas
        /// (`Player.cs:10248-10258`) and expiry returns to the 1/1 base; 150/348
        /// never tick down (`BuffID.Sets.TimeLeftDoesNotDecrease`).
        #[test]
        fn test_DW_2_3_cap_buffs_move_the_budgets_and_expire_to_base() {
            let mut app = ammo_app();
            app.player.as_mut().unwrap().buffs.add_buff(110, 3);
            tick_ammo(&mut app);
            assert_eq!(app.player.as_ref().unwrap().max_minions, 2);
            // The buff expires: the drop returns the base.
            for _ in 0..3 {
                tick_ammo(&mut app);
            }
            assert_eq!(app.player.as_ref().unwrap().max_minions, 1);
            // 150 (Bewitched) — same delta, and it never decrements.
            app.player.as_mut().unwrap().buffs.add_buff(150, 100);
            for _ in 0..5 {
                tick_ammo(&mut app);
            }
            {
                let p = app.player.as_ref().unwrap();
                assert_eq!(p.max_minions, 2);
                let b = p.buffs.find_buff_index(150).unwrap();
                assert_eq!(p.buffs.buff_time[b], 100, "TimeLeftDoesNotDecrease");
            }
            // 348 (War Table) — the sentry budget, also never-decreasing.
            app.player.as_mut().unwrap().buffs.add_buff(348, 100);
            tick_ammo(&mut app);
            {
                let p = app.player.as_ref().unwrap();
                assert_eq!(p.max_turrets, 2);
                assert_eq!(p.max_minions, 2, "150 still held");
            }
            // Both cleared — the per-tick reset returns the 1/1 base.
            {
                let p = app.player.as_mut().unwrap();
                p.buffs.clear_buff(150);
                p.buffs.clear_buff(348);
            }
            tick_ammo(&mut app);
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.max_minions, p.max_turrets), (1, 1));
        }

        /// DW-2.3 — the armor rows (`Player.cs:13189-14038`) and the
        /// equipped-accessory rows in `ApplyEquipFunctional`
        /// (`Player.cs:14461`, rows `:15416-15431`) move the budgets by the
        /// verbatim deltas; unequipping returns to the base. 3777 +1,
        /// 3381 +1/+1, 3382/3383 +2, the 1158-1161 range +1, the equipped
        /// accessories 1864/1845 +1, 1167 no delta.
        #[test]
        fn test_DW_2_3_the_armor_and_accessory_rows_move_the_budgets() {
            // c0561 B3: `grant_summon_caps` now applies the C# slot gates —
            // slots 0/1/2 need `head_slot`/`body_slot`/`leg_slot` and 3..10
            // need `accessory` (`Player.cs:12952-12973`). Each row must sit
            // in its matching slot; check each delta in isolation.
            for (kind, idx, want_minions, want_turrets, label) in [
                (3777u16, 1usize, 2i32, 1i32, "3777 body: +1"),
                (3381, 0, 2, 2, "3381 head: +1 minion +1 turret"),
                (3382, 1, 3, 1, "3382 body: +2"),
                (3383, 2, 3, 1, "3383 legs: +2"),
                (1159, 0, 2, 1, "1159 head: +1"),
                (1864, 3, 2, 1, "1864 accessory: +1"),
                (1845, 4, 2, 1, "1845 accessory: +1"),
                (1167, 5, 1, 1, "1167 accessory: no delta"),
            ] {
                let mut app = ammo_app();
                app.equip.armor[idx] = slot(kind);
                tick_ammo(&mut app);
                let p = app.player.as_ref().unwrap();
                assert_eq!(
                    (p.max_minions, p.max_turrets),
                    (want_minions, want_turrets),
                    "{label}"
                );
            }
            // Stacking through the matching slots: head + body + legs +
            // the three accessories.
            let mut app = ammo_app();
            app.equip.armor[0] = slot(3381);
            app.equip.armor[1] = slot(3382);
            app.equip.armor[2] = slot(3383);
            app.equip.armor[3] = slot(1864);
            app.equip.armor[4] = slot(1845);
            app.equip.armor[5] = slot(1167);
            tick_ammo(&mut app);
            let p = app.player.as_ref().unwrap();
            assert_eq!(
                (p.max_minions, p.max_turrets),
                (8, 2),
                "the rows stack by their matching slots"
            );
            // Unequip everything — the per-tick reset returns the base.
            let empty = EquipSlots::empty();
            app.equip.armor = empty.armor;
            app.equip.misc_equips = empty.misc_equips;
            tick_ammo(&mut app);
            let p = app.player.as_ref().unwrap();
            assert_eq!((p.max_minions, p.max_turrets), (1, 1));
        }

        /// F4-11 — the DD2 per-piece `maxTurrets` rows: the T2 heads
        /// (3797/3800/3803/3806) +1, the T3 heads (3871/3874/3877/3880) +2
        /// (`GrantArmorBenefits` `:13218`/`:13232`/`:13258`/`:13245` and
        /// `:13271`/`:13285`/`:13300`/`:13315`). A single head does not
        /// complete a set, so the set +1 is NOT in play here.
        #[test]
        fn f4_11_dd2_pieces_raise_max_turrets_per_piece() {
            let mut app = ammo_app();
            for (id, delta) in [
                (3797u16, 1),
                (3800, 1),
                (3803, 1),
                (3806, 1),
                (3871, 2),
                (3874, 2),
                (3877, 2),
                (3880, 2),
            ] {
                let empty = EquipSlots::empty();
                app.equip.armor = empty.armor;
                app.equip.misc_equips = empty.misc_equips;
                app.equip.armor[0] = slot(id);
                tick_ammo(&mut app);
                let p = app.player.as_ref().unwrap();
                assert_eq!(p.max_turrets, 1 + delta, "armor {id}: +{delta} turret");
                assert_eq!(p.max_minions, 1, "armor {id}: minion budget untouched");
            }
        }

        /// [review P1] F4-12 — the FULL fixed step (`update_with_grapple`'s
        /// per-piece `ARMOR_STATS` fold → `grant_ammo_mastery`) grants the
        /// Shroomite helmet stat half EXACTLY ONCE (`Player.cs:13783-13791`):
        /// +5 ranged crit and `arrowDamage *= 1.12`, never +10/×1.2544.
        #[test]
        fn f4_review_shroomite_stats_are_granted_once_on_the_full_tick() {
            let mut app = ammo_app();
            tick_ammo(&mut app);
            let crit0 = app.player.as_ref().unwrap().ranged_crit;
            app.equip.armor[0] = slot(1546);
            tick_ammo(&mut app);
            {
                let p = app.player.as_ref().unwrap();
                assert_eq!(p.ranged_crit, crit0 + 5, "exactly +5 ranged crit");
                assert!((p.arrow_damage - 1.12).abs() < 1e-6, "exactly ×1.12");
                assert!((p.bullet_damage - 1.0).abs() < 1e-6, "bullet untouched");
            }
            // 1547: only the bullet family multiplies.
            app.equip.armor[0] = slot(1547);
            tick_ammo(&mut app);
            let p = app.player.as_ref().unwrap();
            assert_eq!(p.ranged_crit, crit0 + 5, "still +5, no second row");
            assert!((p.bullet_damage - 1.12).abs() < 1e-6, "bullet ×1.12");
            assert!((p.arrow_damage - 1.0).abs() < 1e-6, "arrow back to 1.0");
        }

        /// Review fix — the 238 row's +1 minion sits behind the C#'s
        /// `Main.tenthAnniversaryWorld` gate (`Player.cs:13339-13346`): a
        /// normal world grants nothing, the anniversary seed flag grants
        /// +1, and dropping the flag returns the base on the next tick. The
        /// port reads the gate from `World.seeds` (the
        /// `SeedFlags::TENTH_ANNIVERSARY` stand-in — no save-header wiring
        /// until M5-SEED-1).
        #[test]
        fn test_edge_the_238_row_is_anniversary_gated() {
            let mut app = ammo_app();
            app.equip.armor[0] = slot(238);
            tick_ammo(&mut app);
            assert_eq!(
                app.player.as_ref().unwrap().max_minions,
                1,
                "a normal world grants nothing for 238"
            );
            // The anniversary flag: the +1 lands.
            app.world.seeds = tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY.into();
            tick_ammo(&mut app);
            assert_eq!(app.player.as_ref().unwrap().max_minions, 2);
            // Back to a normal world — the per-tick reset returns the base.
            app.world.seeds = tr_core::seeds::SeedFlags::none();
            tick_ammo(&mut app);
            assert_eq!(app.player.as_ref().unwrap().max_minions, 1);
        }
    }

    // ---- S1-P-i37: the QuickMana key edge (WRITTEN NOT RUN) ----------------

    /// S1-P-i37 — `Player.cs:25012-25023`: the `controlQuickMana` press edge
    /// fires `QuickMana` once (the `releaseQuickMana` latch); holding the
    /// key does not re-drink. The QuickHeal twin (`:25000-25011`) is the
    /// i54 hotbar worker's seam — not duplicated here.
    #[test]
    fn s1_p_i37_the_quick_mana_key_drinks_once_per_press() {
        let mut app = ammo_app();
        app.inventory[7] = crate::item::ItemSlot {
            kind: 110, // the Lesser Mana Potion (healMana 50)
            name: "Lesser Mana Potion",
            count: 5,
            prefix: 0,
        };
        {
            let p = app.player.as_mut().unwrap();
            p.mana = 0;
            p.mana_max = 200;
            // S1-P-i49's per-tick rebase (`Player.cs:18490` statManaMax2 =
            // statManaMax): the PERMANENT cap must carry the fixture's 200
            // too, or ResetEffects rebases to the spawn default 20 and the
            // second drink clamps away (gate V4 witness fix).
            p.mana_max_base = 200;
        }
        // The silent listener: the use-sound draws nothing, the HealMana
        // text's two jitter draws are the only stream spend.
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        // Unheld first tick arms the releaseQuickMana latch (C# starts not ready,
        // `Player.cs:1752`); re-zero the bar so the regen of that tick is gone.
        tick_ammo(&mut app);
        app.player.as_mut().unwrap().mana = 0;
        app.keys.insert(KeyCode::KeyJ); // the default cMana bind
        tick_ammo(&mut app);
        // The press drank: 50 restored, plus at most a few regen points the
        // same tick's UpdateManaRegen may add (the rig's bar started empty).
        let mana_after = app.player.as_ref().unwrap().mana;
        assert!(
            (50..=60).contains(&mana_after),
            "the press drank 50 (+regen), got {mana_after}"
        );
        assert_eq!(app.inventory[7].count, 4);
        assert!(app
            .player
            .as_ref()
            .unwrap()
            .buffs
            .find_buff_index(94)
            .is_some());
        // Held: the latch dropped, no second drink.
        for _ in 0..30 {
            tick_ammo(&mut app);
        }
        assert_eq!(app.inventory[7].count, 4, "one drink per press edge");
        // Release + re-press: the latch re-arms, the second drink lands.
        app.keys.remove(&KeyCode::KeyJ);
        tick_ammo(&mut app);
        let mana_before = app.player.as_ref().unwrap().mana;
        app.keys.insert(KeyCode::KeyJ);
        tick_ammo(&mut app);
        assert_eq!(app.inventory[7].count, 3, "the re-press drank again");
        let mana_now = app.player.as_ref().unwrap().mana;
        assert!(
            mana_now >= mana_before + 50,
            "the second drink restored 50: {mana_before} -> {mana_now}"
        );
    }

    /// W4-f37 — `Player.Update`'s discount refresh (`Player.cs:25817-25820`):
    /// `if (Main.npcShop <= 0) discountAvailable = discountEquipped`. The
    /// shop-CLOSED ticks mirror the equipped flag; an OPEN shop latches the
    /// value it had when it opened — equipping or unequipping the Discount
    /// Card mid-shop never changes the open shop's prices (the vanilla
    /// re-reads only after the shop closes).
    ///
    /// Re-derived against the live tick: it snapshots `app.equip.armor` into
    /// `p.equipped` before `UpdateEquips` (`Player.cs:13002-13013`), so the
    /// rig drives the equipped rows through `app.equip.armor`, not the
    /// overwritten `p.equipped` cache.
    #[test]
    fn the_discount_available_refresh_latches_while_the_shop_is_open() {
        let mut app = ammo_app();
        // No card, no shop: the mirror stays false.
        tick_ammo(&mut app);
        assert!(!app.discount_available);
        // Equip the Discount Card (854) with the shop closed: the refresh
        // copies `discountEquipped` into the App mirror.
        app.equip.armor[3] = slot(854);
        tick_ammo(&mut app);
        assert!(app.player.as_ref().unwrap().discount_equipped);
        assert!(app.discount_available, "the closed-shop tick mirrors");
        // Open a shop, then UNEQUIP: the open shop keeps the latch.
        app.shop_npc = Some(0);
        app.equip.armor[3] = EMPTY_SLOT;
        tick_ammo(&mut app);
        assert!(!app.player.as_ref().unwrap().discount_equipped);
        assert!(app.discount_available, "the open shop latches true");
        // Close the shop: the next tick re-reads the (now false) flag.
        app.shop_npc = None;
        tick_ammo(&mut app);
        assert!(!app.discount_available, "the closed-shop tick mirrors");
        // The reverse latch: open WITHOUT the card, equip mid-shop — the
        // open shop keeps false until it closes.
        app.shop_npc = Some(0);
        app.equip.armor[3] = slot(854);
        tick_ammo(&mut app);
        assert!(app.player.as_ref().unwrap().discount_equipped);
        assert!(!app.discount_available, "the open shop latches false");
        app.shop_npc = None;
        tick_ammo(&mut app);
        assert!(app.discount_available);
    }

    // ---- W4-e10 gap census: the pet-grant arms (WRITTEN NOT RUN) ------------

    /// A slot helper for the pet rigs.
    fn pet_slot(kind: u16) -> crate::item::ItemSlot {
        crate::item::ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: 1,
            prefix: 0,
        }
    }
    /// W4-e10 — `Player.UpdatePet` (`Player.cs:17399-17410`): an equipped
    /// pet with no live buff re-grants it at 3600 ticks and plays the
    /// item's UseSound once (`:17406-17407`); a live buff refuses both;
    /// `hideMisc[0]` refuses the whole arm. The Jumino pet 5276 (buff 345;
    /// the Carrot 603 refuses without the CE flag, `:17404`).
    #[test]
    fn w4_e10_the_pet_grant_rebuffs_and_plays_the_use_sound_once() {
        let mut app = ammo_app();
        app.equip.misc_equips[0] = pet_slot(5276); // the Jumino, buff 345
        let before = app.audio.played_count();
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(p.buffs.find_buff_index(345).is_some(), "`:17406` AddBuff");
        assert_eq!(
            p.buffs.buff_time[p.buffs.find_buff_index(345).unwrap()],
            3600,
            "AddBuff(num, 3600) after UpdateBuffs (`Player.cs:25747` before `:25754`)"
        );
        assert_eq!(app.audio.played_count(), before + 1, "`:17407` once");
        // A live buff: no re-grant, no second cue.
        let mid = app.audio.played_count();
        tick_ammo(&mut app);
        assert_eq!(app.audio.played_count(), mid, "`FindBuffIndex != -1`");
        // The hide refusal (`:17404` !hideMisc[0]): clear the buff, hide,
        // and the arm stays silent.
        app.player.as_mut().unwrap().buffs.clear_buff(345);
        app.player.as_mut().unwrap().hide_misc[0] = true;
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.buffs.find_buff_index(345), None, "the hide refused");
        assert_eq!(app.audio.played_count(), mid, "no cue while hidden");
    }

    /// W4-e10 — `Player.UpdatePetLight`'s fairy pick (`Player.cs:17412-
    /// 17441`) at the FUNCTION level: one `Next(3)` maps {27, 102, 101}
    /// (`:17436` Utils.SelectRandom), the UseSound style comes back for
    /// the caller's façade; a live 102 OR 101 fairy satisfies the alias
    /// ladder (`:17424-17431`) — refused, DRAW-FREE; a plain non-27 buff
    /// (152) grants with NO pick draw (`:17434` is the 27-only arm).
    #[test]
    fn w4_e10_the_fairy_pick_is_one_next3_and_the_alias_is_draw_free() {
        let w = World::new("pet".into(), 8, 8);
        // The pick: replay the stream by hand — the granted buff is the
        // trio member the SAME Next(3) picks, and exactly one draw ran.
        let mut p = Player::spawn(&w);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let pick = witness.next_range(0, 3);
        let idx = p.update_light_pet_grant(&pet_slot(425), &mut rng);
        assert_eq!(idx, crate::registry::get(425).unwrap().use_sound);
        assert_eq!(rng.peek(), witness.peek(), "exactly one pick draw");
        assert!(
            p.buffs.find_buff_index([27, 102, 101][pick as usize]).is_some(),
            "the pick's fairy landed"
        );
        // The alias refusals: 102 or 101 already live → no grant, no draw.
        for live in [102, 101] {
            let mut p = Player::spawn(&w);
            p.buffs.add_buff(live, 3600);
            let mut rng = UnifiedRandom::new(7);
            let peek = rng.peek();
            assert_eq!(p.update_light_pet_grant(&pet_slot(425), &mut rng), None);
            assert_eq!(rng.peek(), peek, "the alias ladder is draw-free");
        }
        // The plain 152 grant: buff + style, ZERO draws (the pitch is the
        // façade's, on the caller's stream — the wave-A contract).
        let mut p = Player::spawn(&w);
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        let idx = p.update_light_pet_grant(&pet_slot(3043), &mut rng);
        assert_eq!(idx, crate::registry::get(3043).unwrap().use_sound);
        assert!(p.buffs.find_buff_index(152).is_some());
        assert_eq!(rng.peek(), peek, "no pick outside the 27 arm");
        // The vanity twin: `update_pet_grant` takes NO RNG stream (the C#
        // UpdatePet calls no `Main.rand`), so only the grant + sound row are
        // asserted here.
        let mut p = Player::spawn(&w);
        assert_eq!(
            p.update_pet_grant(&pet_slot(5276)),
            crate::registry::get(5276).unwrap().use_sound
        );
        assert!(p.buffs.find_buff_index(345).is_some());
    }

    /// W4-e10 — the fairy grant through the TICK (`Player.cs:25755` →
    /// `:17439`): one of the trio lands, ONE cue plays, and the stream
    /// replay is exact — the grant tick spends pick `Next(3)` → the façade's
    /// case-2 pitch `Next(-6,7)` (both at the `UpdateBuffs` slot), then
    /// `CheckCrackedBrickBreak`'s two `Next(2,12)` rolls inside `move_vanilla`
    /// (`Player.cs:23497-23501`), in that order, off the pristine seed-0
    /// stream. The muted twin proves the gate precedes the pitch:
    /// `soundVolume = 0` spends pick → the two brick rolls only.
    #[test]
    fn w4_e10_the_fairy_grant_tick_spends_the_pick_then_the_pitch() {
        let mut app = ammo_app();
        app.equip.misc_equips[1] = pet_slot(425);
        let before = app.audio.played_count();
        tick_ammo(&mut app);
        let granted = [27, 102, 101]
            .iter()
            .find(|&&b| app.player.as_ref().unwrap().buffs.find_buff_index(b).is_some())
            .copied();
        assert!(granted.is_some(), "one of the fairy trio landed");
        assert_eq!(app.audio.played_count(), before + 1, "one grant cue");
        let mut replay = UnifiedRandom::new(0);
        let pick = replay.next_range(0, 3);
        assert_eq!(granted, Some([27, 102, 101][pick as usize]), "the pick");
        let _pitch = replay.next_range(-6, 7); // style 25's default window
        // `Player.cs:23497-23501`: `CheckCrackedBrickBreak`'s two `Next(2, 12)`
        // rolls run inside `move_vanilla` every in-world tick.
        let _ = replay.next_range(2, 12);
        let _ = replay.next_range(2, 12);
        // c26681 — the `Next(3)` decay moved to `update_editing`.
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            replay,
            "pick → pitch → two brick rolls on UpdatePlayers, nothing else"
        );
        // The muted twin: the gate refuses BEFORE the pitch draw.
        let mut muted = ammo_app();
        muted.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        muted.equip.misc_equips[1] = pet_slot(425);
        tick_ammo(&mut muted);
        let mut m = UnifiedRandom::new(0);
        let _ = m.next_range(0, 3); // the pick still runs (pre-façade)
        // `Player.cs:23497-23501`: the two `CheckCrackedBrickBreak` rolls in
        // `move_vanilla` still run on a muted tick.
        let _ = m.next_range(2, 12);
        let _ = m.next_range(2, 12);
        // c26681 — no `Next(3)` decay in `update_player`.
        assert_eq!(
            *muted.rngs.stream(RngKey::UpdatePlayers),
            m,
            "the muted grant is pick + the two brick rolls (the wave-A gate order)"
        );
        // Isolation: every other stage stream stays pristine.
        for key in RngKey::ALL {
            if key == RngKey::UpdatePlayers {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} — the pet arm rides only UpdatePlayers",
                key.name()
            );
        }
        // The alias refusal through the tick: no second cue.
        let mid = app.audio.played_count();
        tick_ammo(&mut app);
        assert_eq!(app.audio.played_count(), mid, "the live fairy refuses");
    }

    /// W4-e10 — the plain light-pet grant through the TICK: the Magic
    /// Lantern (3043, buff 152) re-grants at 3600 and plays ONE UseSound
    /// cue; the grant itself draws nothing (the function-level witness
    /// pins that) — the tick's only extra spend is the façade's pitch.
    #[test]
    fn w4_e10_the_plain_light_pet_grant_rebuffs_and_plays_once() {
        let mut app = ammo_app();
        app.equip.misc_equips[1] = pet_slot(3043); // buff 152
        let before = app.audio.played_count();
        tick_ammo(&mut app);
        assert!(app.player.as_ref().unwrap().buffs.find_buff_index(152).is_some());
        assert_eq!(app.audio.played_count(), before + 1, "`:17439` once");
        let mid = app.audio.played_count();
        tick_ammo(&mut app);
        assert_eq!(app.audio.played_count(), mid, "the live buff refuses");
        // hideMisc[1] refuses the whole arm.
        app.player.as_mut().unwrap().buffs.clear_buff(152);
        app.player.as_mut().unwrap().hide_misc[1] = true;
        tick_ammo(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().buffs.find_buff_index(152),
            None,
            "the hide refused (`:17419`)"
        );
        assert_eq!(app.audio.played_count(), mid, "no cue while hidden");
    }

    // ---- W4-a5: the QuickBuff B-key hold (WRITTEN NOT RUN) ------------------

    /// W4-a5 — `TriggersSet.CopyInto` (`GameInput/TriggersSet.cs:801-804`)
    /// calls `Player.QuickBuff()` on EVERY tick the QuickBuff trigger is
    /// held (`if (QuickBuff) { p.QuickBuff(); }`) — a level-trigger, not a
    /// press-edge latch (only QuickHeal/QuickMana keep press latches:
    /// `quick_heal_prev`/`quick_mana_prev`, `Player.cs:25000-25023`).
    /// `QuickBuff` itself is idempotent while the buff stands
    /// (`QuickBuff_ShouldBotherUsingThisBuff`, `Player.cs:5976-5980`), so
    /// holding B does not consume a second potion; once the buff lapses
    /// while B is still held, the next held tick uses one.
    #[test]
    fn w4_a5_the_quick_buff_key_buffs_once_per_press() {
        let mut app = ammo_app();
        app.inventory[4] = crate::item::ItemSlot {
            kind: 292, // Ironskin Potion, buff 5
            name: "Ironskin Potion",
            count: 5,
            prefix: 0,
        };
        // The silent listener: the tail use-sound draws nothing.
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app.keys.insert(KeyCode::KeyB); // the default cBuff bind
        tick_ammo(&mut app);
        assert!(
            app.player
                .as_ref()
                .unwrap()
                .buffs
                .find_buff_index(5)
                .is_some(),
            "the press granted Ironskin"
        );
        assert_eq!(app.inventory[4].count, 4);
        // Held: QuickBuff runs every tick, but the standing buff refuses
        // (`QuickBuff_ShouldBotherUsingThisBuff`, `Player.cs:5976-5980`),
        // so witness the STACK, not the buff.
        for _ in 0..30 {
            tick_ammo(&mut app);
        }
        assert_eq!(app.inventory[4].count, 4, "one use while the buff stands");
        // Clear the standing buff while B is STILL held: the level-trigger
        // fires QuickBuff again on the next held tick — no release edge.
        app.player.as_mut().unwrap().buffs.clear_buff(5);
        tick_ammo(&mut app);
        assert_eq!(app.inventory[4].count, 3, "the held key buffs once the buff lapses");
        assert!(app
            .player
            .as_ref()
            .unwrap()
            .buffs
            .find_buff_index(5)
            .is_some());
    }
    /// W4-c39 — the lantern-night luck term wires live (`Player.cs:29389-29392`):
    /// `LanternNight.LanternsUp` feeds `luck_state.lantern_night` before the
    /// tick's `recalculate_luck`, adding 0.3 luck; the lanterns-down tick
    /// clears it.
    #[test]
    fn w4_c39_the_lantern_night_adds_luck_live() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("luck".into(), 40, 200);
        app.world.compute_column_surface();
        let mut p = Player::spawn(&app.world);
        // Underground: the torch scan's surface gate keeps torch_luck at 0,
        // so the lantern term is the only luck source.
        p.y = 150.0 * 16.0;
        app.player = Some(p);
        // Lanterns up: the tick feeds the flag and the luck gains 0.3.
        app.world_events.manual_lanterns = true;
        update_player(&mut app, 1.0 / 60.0);
        let pl = app.player.as_ref().unwrap();
        assert!(pl.luck_state.lantern_night, "the flag feeds from LanternsUp");
        assert!(
            (pl.luck_state.luck - 0.3).abs() < 1e-4,
            "the lantern night adds 0.3 luck: {}",
            pl.luck_state.luck
        );
        // Lanterns down: the flag clears and the term drops.
        app.world_events.manual_lanterns = false;
        update_player(&mut app, 1.0 / 60.0);
        let pl = app.player.as_ref().unwrap();
        assert!(!pl.luck_state.lantern_night);
        assert!(pl.luck_state.luck.abs() < 1e-4, "the term drops: {}", pl.luck_state.luck);
    }
    // ---- W4-d20 T4b: UpdatePet/UpdatePetLight persistence — WRITTEN NOT RUN ----
    //
    // The witnesses call `update_pet_persistence` DIRECTLY (not through the
    // full tick): the accessory buff arm (`spawn_pet_if_needed`) pins a LIVE
    // pet buff to 18000 every tick, which would mask the re-grant's 3600 and
    // the absent-buff gate. The direct call isolates the `UpdatePet` logic.

    /// A pet-persistence rig: a standing player, a silent audio bank and a
    /// seed-0 `UpdatePlayers` stream.
    fn pet_rig() -> (Player, crate::audio::Audio, UnifiedRandom) {
        let w = World::new("pet".into(), 64, 48);
        let p = Player::spawn(&w);
        (p, crate::audio::Audio::new(None), UnifiedRandom::new(0))
    }

    /// The Jumino pet item 5276 (`DefaultToVanitypet(994, 345)`,
    /// `Item.cs:35399-35402`): equipped in misc[0] with NO buff present,
    /// `UpdatePet` (`Player.cs:17399-17410`) re-grants `AddBuff(345, 3600)`
    /// and plays the UseSound. The use-path's `buffTime = 0` grant expires
    /// the same tick — this is the mechanism that keeps the pet alive.
    #[test]
    fn w4_d20_t4b_the_equipped_jumino_regrants_its_buff() {
        let mut misc = [EMPTY_SLOT; MISC];
        misc[0] = slot(5276);
        let (mut p, mut audio, mut rng) = pet_rig();
        assert_eq!(p.buffs.find_buff_index(345), None, "no buff yet");
        let _ = p.update_pet_grant(&misc[0]);
        let idx = p.buffs.find_buff_index(345).expect("the pet buff re-granted");
        assert_eq!(p.buffs.buff_time[idx], 3600, "AddBuff(num, 3600)");
    }

    /// The re-grant is gated on the buff being ABSENT: with buff 345
    /// already live, `UpdatePet` does nothing (no duplicate, no reset).
    #[test]
    fn w4_d20_t4b_the_live_pet_buff_is_not_regranted() {
        let mut misc = [EMPTY_SLOT; MISC];
        misc[0] = slot(5276);
        let (mut p, mut audio, mut rng) = pet_rig();
        p.buffs.add_buff(345, 100);
        let _ = p.update_pet_grant(&misc[0]);
        let idx = p.buffs.find_buff_index(345).unwrap();
        assert_eq!(p.buffs.buff_time[idx], 100, "the live buff is untouched");
    }

    /// `hideMisc[0]` blocks the re-grant (`!this.hideMisc[0]`, `:17404`):
    /// a hidden pet stays hidden until un-hidden.
    #[test]
    fn w4_d20_t4b_the_hidden_pet_does_not_regrant() {
        let mut misc = [EMPTY_SLOT; MISC];
        misc[0] = slot(5276);
        let (mut p, mut audio, mut rng) = pet_rig();
        p.hide_misc[0] = true;
        let _ = p.update_pet_grant(&misc[0]);
        assert_eq!(p.buffs.find_buff_index(345), None, "the hidden pet refuses");
    }

    /// The Carrot (603) gate (`type != 603 || runningCollectorsEdition`,
    /// `:17404`): `Main.runningCollectorsEdition` is the `TR_CE` env
    /// stand-in (the `starter_inventory` convention), unset on plain
    /// retail, so the Carrot refuses the re-grant.
    #[test]
    fn w4_d20_t4b_the_carrot_refuses_without_the_ce_flag() {
        let mut misc = [EMPTY_SLOT; MISC];
        misc[0] = slot(603);
        let (mut p, mut audio, mut rng) = pet_rig();
        let carrot_buff = crate::registry::get(603).unwrap().buff_type;
        let _ = p.update_pet_grant(&misc[0]);
        assert!(
            p.buffs.find_buff_index(carrot_buff).is_none(),
            "without the CE flag the Carrot refuses the re-grant (:17404)"
        );
    }

    /// The light-pet fairy trio (`UpdatePetLight`, `:17412-17441`): the
    /// Fairy Bell (425, buff 27) with no 27/102/101 present picks one via
    /// `SelectRandom(Main.rand, 27, 102, 101)` — one `Next(3)` draw — and
    /// grants it 3600. A live 102 alias blocks the re-grant (no draw).
    #[test]
    fn w4_d20_t4b_the_fairy_trio_picks_and_grants() {
        let mut misc = [EMPTY_SLOT; MISC];
        misc[1] = slot(425);
        let (mut p, mut audio, mut rng) = pet_rig();
        let before = rng.clone();
        let _ = p.update_light_pet_grant(&misc[1], &mut rng);
        let granted = [27, 102, 101]
            .iter()
            .find(|&&b| p.buffs.find_buff_index(b).is_some())
            .copied();
        assert!(granted.is_some(), "one of the fairy trio was granted");
        let idx = p.buffs.find_buff_index(granted.unwrap()).unwrap();
        assert_eq!(p.buffs.buff_time[idx], 3600);
        assert_ne!(rng, before, "the fairy pick drew Next(3)");
        // A live 102 alias blocks the re-grant and spends no draw.
        let (mut p2, mut audio2, mut rng2) = pet_rig();
        p2.buffs.add_buff(102, 100);
        let before2 = rng2.clone();
        let _ = p2.update_light_pet_grant(&misc[1], &mut rng2);
        assert!(p2.buffs.find_buff_index(102).is_some(), "the alias stands");
        assert_eq!(p2.buffs.find_buff_index(27), None, "no 27 re-grant");
        assert_eq!(p2.buffs.find_buff_index(101), None, "no 101 re-grant");
        assert_eq!(rng2, before2, "the alias path spends no draw");
    }

    /// A01-0022 — `Player.TryUsingDiggerCart` (`Player.cs:20306, 20313-20334`)
    /// + `MinecartDiggerHelper.TryDigging` (`MinecartDiggerHelper.cs:10-56`):
    /// the drain mines the 5-tall column ahead, consumes a 2340 Minecart Track
    /// and places the track; without a pickaxe or a track item it refuses.
    #[test]
    fn a01_0022_digger_cart_digs_and_places_a_track() {
        let build = || -> (App, Player) {
            let mut app = flow_app(None, vec![], vec![]);
            // 64x64 world: worldSurface = 16.0, so row 30 is below it and far
            // from the 5-tile frame edge guard. (29, 30) is the front-wheel
            // track (straight frame 1); (30, 30) is the dirt cell the dig
            // should mine and replace.
            app.world = World::new("digger".into(), 64, 64);
            let i = app.world.index(29, 30);
            app.world.tiles[i] = Tile {
                kind: 314,
                frame_x: 1,
                frame_y: -1,
                ..Default::default()
            };
            app.world.tiles[i].flags |= FLAG_ACTIVE;
            let j = app.world.index(30, 30);
            app.world.tiles[j] = Tile {
                kind: 0,
                ..Default::default()
            };
            app.world.tiles[j].flags |= FLAG_ACTIVE;
            let p = Player::spawn(&app.world);
            (app, p)
        };
        let track = ItemSlot {
            kind: 2340,
            name: "Minecart Track",
            count: 2,
            prefix: 0,
        };
        let pick = ItemSlot {
            kind: 3509, // Copper Pickaxe, pick 35
            name: "Copper Pickaxe",
            count: 1,
            prefix: 0,
        };

        // Success: Copper Pickaxe in slot 0 + tracks in slot 3; +1 direction
        // digs column 30 rows 26..=30 and places a track at (30, 30).
        let (mut app, mut p) = build();
        app.inventory[0] = pick;
        app.inventory[3] = track;
        p.vx = 5.0;
        digger_cart_try_digging(&mut app, &mut p, 29, 30, 1);
        assert_eq!(
            app.inventory[3].count, 1,
            "one Minecart Track is consumed (`MinecartDiggerHelper.cs:63-71`)"
        );
        let placed = app.world.tile(30, 30).copied().unwrap();
        assert!(
            placed.active() && placed.kind == 314,
            "the dirt at (30, 30) is mined and replaced by a track: kind {} active {}",
            placed.kind,
            placed.active()
        );
        assert!(
            usize::try_from(i32::from(placed.frame_x)).is_ok_and(|f| f < 36),
            "refit_tracks_around gives the placed track a valid front frame: {}",
            placed.frame_x
        );
        for y in 26..=29 {
            assert!(!app.world.tile(30, y).unwrap().active(), "row {y} stays air");
        }
        assert_eq!(p.vx, 1.0, "velocity.X clamps to [-1, 1] (:50)");

        // No pickaxe (only the track item): nothing changes.
        let (mut app, mut p) = build();
        app.inventory[3] = track;
        p.vx = 5.0;
        digger_cart_try_digging(&mut app, &mut p, 29, 30, 1);
        assert_eq!(app.world.tile(30, 30).unwrap().kind, 0, "no pick → dirt stays");
        assert_eq!(app.inventory[3].count, 2, "no pick → no track consumed");
        assert_eq!(p.vx, 5.0, "no pick → velocity untouched");

        // No track item (pickaxe only): nothing is mined.
        let (mut app, mut p) = build();
        app.inventory[0] = pick;
        digger_cart_try_digging(&mut app, &mut p, 29, 30, 1);
        assert_eq!(app.world.tile(30, 30).unwrap().kind, 0, "no track → dirt stays");
        assert_eq!(app.world.tile(29, 30).unwrap().frame_x, 1, "no track → no refit");

        // Not a track at the probe start (`point.type != 314`): refused.
        let (mut app, mut p) = build();
        app.inventory[0] = pick;
        app.inventory[3] = track;
        digger_cart_try_digging(&mut app, &mut p, 29, 29, 1);
        assert_eq!(app.world.tile(30, 30).unwrap().kind, 0, "air point → dirt stays");
        assert_eq!(app.inventory[3].count, 2);
    }

/// W4-d80 — the vampire sun-scorch sizzle (research/64 sites 22-24): the
/// counter ramp, the lerp volume, the ensure/follow dance through the
/// drain, the shared-atomic condition fold and the RNG contract (zero
/// gameplay draws). WRITTEN NOT RUN (code-only mode).
#[cfg(test)]
mod w4_d80_vampire_sizzle_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::slot::SlotId;

    /// The counter ramp (`Player.cs:28813-28819`): burning +1, alive −6,
    /// dead −2 (the dead tick clears the burning flag), clamped 0..300.
    #[test]
    fn w4_d80_the_scorch_counter_ramps_and_clamps() {
        let w = World::new("t".into(), 64, 64);
        let mut p = Player::spawn(&w);
        // Alive, not burning: −6 per tick, floored at 0.
        p.sun_scorch_counter = 10;
        p.tick_sun_scorch();
        assert_eq!(p.sun_scorch_counter, 4);
        p.tick_sun_scorch();
        assert_eq!(p.sun_scorch_counter, 0, "the floor holds");
        // Burning: +1 per tick, capped at 300.
        p.vampire_burning_in_sunlight = true;
        p.sun_scorch_counter = 299;
        p.tick_sun_scorch();
        assert_eq!(p.sun_scorch_counter, 300);
        p.tick_sun_scorch();
        assert_eq!(p.sun_scorch_counter, 300, "the cap holds");
        // Dead: the burning flag clears, −2 per tick.
        p.dead = true;
        p.tick_sun_scorch();
        assert!(!p.vampire_burning_in_sunlight, "the dead tick clears the flag");
        assert_eq!(p.sun_scorch_counter, 298);
    }

    /// The lerp (`Player.cs:28820`): `GetLerpValue(0, 120, counter,
    /// clamped)` — 0 at 0, 0.5 at 60, 1 at 120+.
    #[test]
    fn w4_d80_the_scorch_lerp_matches_get_lerp_value() {
        let w = World::new("t".into(), 64, 64);
        let mut p = Player::spawn(&w);
        for (counter, want) in [(0i32, 0.0f32), (60, 0.5), (120, 1.0), (300, 1.0)] {
            p.sun_scorch_counter = counter;
            assert!(
                (p.sun_scorch_lerp() - want).abs() < 1e-6,
                "counter {counter}: {}",
                p.sun_scorch_lerp()
            );
        }
    }

    /// The headless rig: the sizzle cue seeded silent, the vampire seed
    /// armed, the player's counter mid-ramp.
    fn rig() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.audio.test_seed_tracked_cue("sizzle");
        app.world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::VAMPIRISM);
        let mut p = Player::spawn(&app.world);
        p.sun_scorch_counter = 60; // lerp 0.5
        app.player = Some(p);
        app
    }

    /// The ensure plays once into the handle with the lerp volume; the
    /// follow re-points the live loop; a zero lerp never ensures
    /// (`Player.cs:28821-28834`).
    #[test]
    fn w4_d80_the_sizzle_ensures_follows_and_gates_on_lerp() {
        let mut app = rig();
        update_sizzle_audio(&mut app);
        let id = app.player.as_ref().unwrap().sizzle_audio_handle;
        assert!(id.is_active(), "the ensure stored a live handle");
        app.audio.test_keep_tracked_alive(id);
        assert!(
            (app.audio.get_active_sound(id).unwrap().volume - 0.5).abs() < 1e-6,
            "the lerp volume override"
        );
        // The follow re-points the live loop (no re-play).
        if let Some(p) = app.player.as_mut() {
            p.x += 100.0;
            p.sun_scorch_counter = 120; // lerp 1.0
        }
        update_sizzle_audio(&mut app);
        let id2 = app.player.as_ref().unwrap().sizzle_audio_handle;
        assert_eq!(id2, id, "no re-play while live");
        let (cx, cy) = app.player.as_ref().unwrap().center();
        assert_eq!(app.audio.get_active_sound(id).unwrap().position, (cx, cy));
        assert!((app.audio.get_active_sound(id).unwrap().volume - 1.0).abs() < 1e-6);
        // A zero lerp with no live handle never ensures.
        let mut app2 = rig();
        app2.player.as_mut().unwrap().sun_scorch_counter = 0;
        update_sizzle_audio(&mut app2);
        assert_eq!(
            app2.player.as_ref().unwrap().sizzle_audio_handle,
            SlotId::INVALID,
            "the zero lerp gates the ensure"
        );
    }

    /// The condition mirror: the shared atomic tracks `vampireSeed &&
    /// counter > 0` — the seed off OR the counter zero flips it false.
    #[test]
    fn w4_d80_the_sizzle_condition_mirrors_the_tracker() {
        let mut app = rig();
        update_sizzle_audio(&mut app);
        let alive = app.player.as_ref().unwrap().sizzle_alive.clone().unwrap();
        assert!(alive.load(std::sync::atomic::Ordering::Relaxed), "seed + counter live");
        // The counter drains to zero: the condition flips false.
        app.player.as_mut().unwrap().sun_scorch_counter = 0;
        update_sizzle_audio(&mut app);
        assert!(!alive.load(std::sync::atomic::Ordering::Relaxed), "the zero counter flips it");
        // The seed off flips it false too.
        app.player.as_mut().unwrap().sun_scorch_counter = 60;
        app.world.micro_seeds = tr_core::seeds::MicroSeedFlags::none();
        update_sizzle_audio(&mut app);
        assert!(!alive.load(std::sync::atomic::Ordering::Relaxed), "the seed off flips it");
    }

    /// The RNG contract: the sizzle ensure + follow leave the gameplay
    /// stream pristine; the pitch roll moves (one variation: no pick).
    #[test]
    fn w4_d80_the_sizzle_drain_is_gameplay_draw_free() {
        let mut app = rig();
        let before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let (style_before, pitch_before) = app.audio.test_audio_streams();
        update_sizzle_audio(&mut app);
        update_sizzle_audio(&mut app);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            before,
            "zero Main.rand draws on the sizzle path"
        );
        let (style_after, pitch_after) = app.audio.test_audio_streams();
        assert_eq!(style_after, style_before, "one variation: no variation pick");
        assert_ne!(pitch_after, pitch_before, "the pitch roll moved");
    }

    /// The style row: `VampireSizzle` resolves with volume 1, one
    /// variation, uncapped (`SoundID.cs:1064`'s
    /// `CreateTrackable("sizzle").WithVolume(1f)`).
    #[test]
    fn w4_d80_the_sizzle_style_resolves() {
        let style = crate::tracked_sound::TrackedStyle::by_name("VampireSizzle").expect("VampireSizzle");
        assert_eq!(style.cue, "sizzle");
        assert_eq!(style.variations, 1);
        assert!((style.volume - 1.0).abs() < 1e-6);
        assert_eq!(style.max_tracked_instances, 0);
    }

    // ---- W4-f30: the per-tick armor achievement tail (38 / 41) ------------

    /// A rig for `UpdateArmorSets`' local-player tail (`Player.cs:25867-25885`):
    /// a standing player above the surface, day clock inside the ON_FLEEK
    /// window, no rain. The equipped kinds ride `app.equip.armor` (the tick
    /// snapshots them into `p.equipped`).
    fn armor_tail_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("armor-tail".into(), 64, 200);
        app.world.compute_column_surface();
        app.world.day_time = true;
        app.world.time = 10000.0; // inside [3600, 50400]
        let mut p = Player::spawn(&app.world);
        p.y = 100.0; // above world_surface * 16 (200 * 0.25 * 16 = 800)
        app.player = Some(p);
        app
    }

    fn wear(app: &mut App, slot: usize, kind: u16) {
        app.equip.armor[slot] = crate::item::ItemSlot { kind, name: "", count: 1, prefix: 0 };
    }

    fn row_completed(app: &App, name: &str) -> bool {
        app.achievements.list.iter().find(|a| a.name == name).unwrap().completed
    }

    /// ON_FLEEK (38, `Player.cs:25872-25875`): Sunglasses (head slot 12) in
    /// the day window above the surface fires; rain / night / below-surface
    /// each refuse.
    #[test]
    fn f30_on_fleet_needs_sunglasses_in_the_day_window() {
        let mut app = armor_tail_app();
        wear(&mut app, 0, 237); // Sunglasses, head_slot 12
        tick_ammo(&mut app);
        assert!(row_completed(&app, "ON_FLEEK"), "the day-window sunglasses fire 38");

        // Rain refuses.
        let mut rainy = armor_tail_app();
        wear(&mut rainy, 0, 237);
        rainy.rain.set_raining_for_test(true);
        tick_ammo(&mut rainy);
        assert!(!row_completed(&rainy, "ON_FLEEK"), "rain refuses");

        // Night refuses.
        let mut night = armor_tail_app();
        wear(&mut night, 0, 237);
        night.world.day_time = false;
        tick_ammo(&mut night);
        assert!(!row_completed(&night, "ON_FLEEK"), "night refuses");

        // Below the surface refuses.
        let mut deep = armor_tail_app();
        wear(&mut deep, 0, 237);
        deep.player.as_mut().unwrap().y = 5000.0;
        tick_ammo(&mut deep);
        assert!(!row_completed(&deep, "ON_FLEEK"), "below the surface refuses");
    }

    /// MINI_ME (41, `Player.cs:25880-25883`): the full Moon Lord vanity set
    /// (mask head 187 / body 249 / legs 217) fires; a missing piece refuses.
    /// The vanity slots 10/11/12 carry the set (the effective-armor fold).
    #[test]
    fn f30_mini_me_needs_the_full_moon_lord_set() {
        let mut app = armor_tail_app();
        wear(&mut app, 10, 3373); // Boss Mask Moonlord, head_slot 187
        wear(&mut app, 11, 5515); // Moon Lord Body, body_slot 249
        wear(&mut app, 12, 5001); // Moon Lord Legs, leg_slot 217
        tick_ammo(&mut app);
        assert!(row_completed(&app, "MINI_ME"), "the full set fires 41");

        // A missing leg piece refuses.
        let mut partial = armor_tail_app();
        wear(&mut partial, 10, 3373);
        wear(&mut partial, 11, 5515);
        tick_ammo(&mut partial);
        assert!(!row_completed(&partial, "MINI_ME"), "two of three refuses");
    }

    /// W4-f40 — `Player.RecalculateLuck`'s lantern-night term
    /// (`Player.cs:29389-29392`): while `LanternNight.LanternsUp` the player's
    /// luck carries +0.3. The port snapshots the flag beside the auras/zones
    /// each tick, so `update_luck`'s recalculation reads it. The contrast arm
    /// (lanterns down) keeps the base luck, and the genuine/manual flags both
    /// drive `LanternsUp` (`LanternNight.cs:17-27`).
    #[test]
    fn w4_f40_the_lantern_night_adds_the_luck_bonus_through_the_player_tick() {
        // Lanterns down: the base luck (no torch/coin/ladybug inputs on the
        // empty rig) is 0.
        let mut down = ammo_app();
        tick_ammo(&mut down);
        assert!(
            down.player.as_ref().unwrap().luck().abs() < 1e-6,
            "no lantern bonus while down"
        );
        assert!(!down.player.as_ref().unwrap().luck_state.lantern_night);

        // Manual lanterns up (the `ToggleManualLanterns` path): +0.3.
        let mut manual = ammo_app();
        manual.world_events.manual_lanterns = true;
        tick_ammo(&mut manual);
        let p = manual.player.as_ref().unwrap();
        assert!(p.luck_state.lantern_night, "the tick latched the flag");
        assert!(
            (p.luck() - 0.3).abs() < 1e-6,
            "the +0.3 lantern-night luck: {}",
            p.luck()
        );

        // Genuine lanterns up (the natural/override path): the same +0.3.
        let mut genuine = ammo_app();
        genuine.world_events.genuine_lanterns = true;
        tick_ammo(&mut genuine);
        assert!(
            (genuine.player.as_ref().unwrap().luck() - 0.3).abs() < 1e-6,
            "the genuine lanterns carry the same bonus"
        );
    }

}

    /// F546 c2852 — `Player.cs:12993-12996` + `:13014-13025`: the
    /// `UpdateEquips` bank4 walk. While the Void Bag (4131) sits in the
    /// 58-slot inventory, the mechanical-accessory refresh also reads the
    /// void bag's slots, except the `ItemID.Sets.WorksInVoidBag` refusals
    /// 4346/5095 (`ItemID.cs:80`).
    #[test]
    fn c2852_void_bag_mechanical_accessories_grant_flags() {
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            p.banks[3][0] = slot(3619); // Mechanical Lens
            p.banks[3][1] = slot(4767); // Guide to Critter Companions
            p.banks[3][2] = slot(5095); // Lucy the Axe (WorksInVoidBag false)
            p.banks[3][3] = slot(3624); // Actuation Accessory
        }
        // Without the Void Bag the bank4 slots are inert.
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(!p.info_acc_mech_show_wires, "bank4 needs 4131");
            assert!(!p.dont_hurt_critters, "bank4 needs 4131");
            assert!(!p.auto_actuator, "bank4 needs 4131");
            assert!(!p.has_lucy_the_axe);
        }
        // The Void Bag (4131) in the inventory arms the bank4 walk.
        app.inventory[0] = stocked(4131, 1);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.info_acc_mech_show_wires, "3619 in the void bag shows the wires");
            assert!(p.dont_hurt_critters, "4767 in the void bag arms the critter book");
            assert!(p.auto_actuator, "3624 in the void bag auto-actuates");
            assert!(!p.has_lucy_the_axe, "5095 is not WorksInVoidBag (ItemID.cs:80)");
        }
        // Drop the Void Bag: the flags clear again next tick.
        app.inventory[0] = EMPTY_SLOT;
        tick_ammo(&mut app);
        assert!(!app.player.as_ref().unwrap().info_acc_mech_show_wires);
    }

    /// A01-0014 — `Player.cs:13021`: the Void Bag bank4 walk also runs
    /// `RefreshInfoAccsFromItemType(type2)` for the `WorksInVoidBag` kinds, so
    /// info accessories in the vault arm their flags (and `ResetEffects`
    /// clears them when the bag is dropped).
    #[test]
    fn a01_0014_void_bag_info_accessories_grant_flags() {
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            p.banks[3][0] = slot(395); // GPS: watch 3 + depth meter + compass
            p.banks[3][1] = slot(3121); // Stopwatch + Metal Detector + DPS Meter
            p.banks[3][2] = slot(3118); // Lifeform Analyzer
            p.banks[3][3] = slot(5095); // Lucy the Axe (WorksInVoidBag false)
        }
        // Without the Void Bag (4131) the bank4 slots are inert.
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(
                (p.acc_watch, p.acc_depth_meter, p.acc_compass),
                (0, 0, 0),
                "bank4 info accs need 4131"
            );
            assert!(!p.acc_stopwatch && !p.acc_dream_catcher && !p.acc_critter_guide);
        }
        app.inventory[0] = stocked(4131, 1);
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(
                (p.acc_watch, p.acc_depth_meter, p.acc_compass),
                (3, 1, 1),
                "395 in the void bag arms GPS"
            );
            assert!(
                p.acc_stopwatch && p.acc_ore_finder && p.acc_dream_catcher,
                "3121 in the void bag arms stopwatch/ore/dream"
            );
            assert!(p.acc_critter_guide, "3118 in the void bag arms the critter guide");
        }
        app.inventory[0] = EMPTY_SLOT;
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.acc_watch, 0, "ResetEffects clears the info-acc flags");
        assert!(!p.acc_stopwatch && !p.acc_critter_guide);
    }

    /// F546 c2855 — `Player.cs:25000-25023`: the QuickHeal/QuickMana block
    /// sits after the ghost (`:24922-24926`) and dead (`:24927-24933`) early
    /// returns, so a dead/ghost tick freezes the `releaseQuickHeal`/
    /// `releaseQuickMana` latches. A latch armed by an unheld live tick and
    /// held through death fires on the first live tick after the revive; a
    /// fresh (never-armed, C# default false) latch held through death does
    /// NOT fire on the revive tick (`Player.cs:1752-1754`).
    #[test]
    fn c2855_dead_and_ghost_ticks_freeze_the_quick_use_latches() {
        let mut app = ammo_app();
        app.inventory[4] = stocked(188, 3); // Healing Potion
        app.inventory[5] = stocked(110, 3); // Lesser Mana Potion
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 50;
            p.max_hp = 200;
            p.stat_life_max2 = 200;
            p.mana = 0;
            p.mana_max = 200;
            p.mana_max_base = 200;
        }
        // Arm both latches on an unheld live tick first (C# `releaseQuickHeal`/
        // `releaseQuickMana` start false = not ready, `Player.cs:1752-1754`);
        // the port's inverted prev latch reads `false` = armed.
        tick_ammo(&mut app);
        assert!(
            !app.quick_heal_prev && !app.quick_mana_prev,
            "an unheld live tick arms both release latches"
        );
        {
            let p = app.player.as_mut().unwrap();
            p.dead = true;
            // Keep the respawn timer positive: `UpdateDead` calls
            // `Spawn(ReviveFromDeath)` the same tick the timer reaches 0
            // (`Player.cs:17157-17168`), whose `statLife <= 0` arm refills the
            // pool to `max(pool/2, 100)` (`:37944-37953`). With the timer
            // running, the tick stays dead and `statLife = 0` (`:17117`) is
            // observable after it.
            p.respawn_timer = 3600;
        }
        app.keys.insert(KeyCode::KeyH);
        app.keys.insert(KeyCode::KeyJ);
        tick_ammo(&mut app); // dead tick: no quick use, latches frozen
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(app.inventory[4].count, 3, "no heal while dead");
            assert_eq!(app.inventory[5].count, 3, "no mana drink while dead");
            assert_eq!(p.hp, 0, "the dead tick zeroes the life pool (UpdateDead)");
            assert!(!app.quick_heal_prev, "armed releaseQuickHeal latch frozen");
            assert!(!app.quick_mana_prev, "armed releaseQuickMana latch frozen");
        }
        // Revive with both keys still held: the armed latch fires both once
        // (`if (controlQuickHeal) { if (releaseQuickHeal) QuickHeal();
        // releaseQuickHeal = false; }`).
        {
            let p = app.player.as_mut().unwrap();
            p.dead = false;
            p.hp = 50;
            p.stat_life_max2 = 200;
            p.mana = 0;
            p.mana_max = 200;
            p.mana_max_base = 200;
        }
        tick_ammo(&mut app);
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(app.inventory[4].count, 2, "the held H heals after revive");
            assert_eq!(app.inventory[5].count, 2, "the held J drinks after revive");
            assert!(p.hp >= 150, "the 100-point heal landed: {}", p.hp);
            assert!(p.mana >= 50, "the 50-point mana restore landed: {}", p.mana);
        }
        assert!(
            app.quick_heal_prev && app.quick_mana_prev,
            "a held key disarms both latches again"
        );
        // A fresh (never-armed) player held through a dead tick into revive:
        // the first live tick with the keys held does NOT fire; only an
        // unheld live tick arms the latch.
        let mut fresh = ammo_app();
        fresh.inventory[4] = stocked(188, 3);
        fresh.inventory[5] = stocked(110, 3);
        {
            let p = fresh.player.as_mut().unwrap();
            p.hp = 50;
            p.max_hp = 200;
            p.stat_life_max2 = 200;
            p.mana = 0;
            p.mana_max = 200;
            p.mana_max_base = 200;
            p.dead = true;
            p.respawn_timer = 3600;
        }
        fresh.keys.insert(KeyCode::KeyH);
        fresh.keys.insert(KeyCode::KeyJ);
        tick_ammo(&mut fresh); // dead tick leaves the fresh latch unarmed
        {
            let p = fresh.player.as_mut().unwrap();
            p.dead = false;
            p.hp = 50;
            p.stat_life_max2 = 200;
            p.mana = 0;
            p.mana_max = 200;
            p.mana_max_base = 200;
        }
        tick_ammo(&mut fresh);
        assert_eq!(
            fresh.inventory[4].count, 3,
            "a key held from the fresh player's first live tick does not heal"
        );
        assert_eq!(
            fresh.inventory[5].count, 3,
            "a key held from the fresh player's first live tick does not drink"
        );
        // Ghost ticks freeze the latches the same way (the `:24922-24926`
        // early return precedes the quick-use block).
        let mut g = ammo_app();
        g.inventory[4] = stocked(188, 3);
        tick_ammo(&mut g); // arm the latch on an unheld live tick
        {
            let p = g.player.as_mut().unwrap();
            p.hp = 50;
            p.stat_life_max2 = 200;
            p.ghost = true;
        }
        g.keys.insert(KeyCode::KeyH);
        tick_ammo(&mut g);
        assert_eq!(g.inventory[4].count, 3, "no heal while ghost");
        assert!(!g.quick_heal_prev, "armed latch frozen on a ghost tick");
    }

    /// F546 c2855 — `Player.cs:24948`/`:25000-25023`: the quick-use order is
    /// QuickBuff (`TriggersSet.cs:801-804`) -> QuickHeal -> QuickMana. The
    /// held-key tick must leave the same state (inventory, stats, RNG stream)
    /// as the same three calls run in that order before the tick.
    #[test]
    fn c2855_quick_use_runs_buff_then_heal_then_mana() {
        let setup = || {
            let mut app = ammo_app();
            app.inventory[4] = stocked(292, 2); // Ironskin Potion, buff 5
            app.inventory[5] = stocked(188, 2); // Healing Potion
            app.inventory[6] = stocked(110, 2); // Lesser Mana Potion
            {
                let p = app.player.as_mut().unwrap();
                p.hp = 50;
                p.max_hp = 200;
                p.stat_life_max2 = 200;
                p.mana = 0;
                p.mana_max = 200;
                p.mana_max_base = 200;
            }
            // Unheld live tick arms releaseQuickHeal/releaseQuickMana (C#
            // latches start false = not ready, `Player.cs:1752-1754`).
            tick_ammo(&mut app);
            app
        };
        let mut keyed = setup();
        keyed.keys.insert(KeyCode::KeyB);
        keyed.keys.insert(KeyCode::KeyH);
        keyed.keys.insert(KeyCode::KeyJ);
        tick_ammo(&mut keyed);
        let mut manual = setup();
        assert!(crate::potions::quick_buff(&mut manual), "quick_buff ran");
        assert!(crate::potions::quick_heal(&mut manual), "quick_heal ran");
        assert!(crate::potions::quick_mana(&mut manual), "quick_mana ran");
        tick_ammo(&mut manual);
        assert_eq!(keyed.inventory[4].count, 1, "Ironskin consumed");
        assert_eq!(keyed.inventory[5].count, 1, "Healing Potion consumed");
        assert_eq!(keyed.inventory[6].count, 1, "Mana Potion consumed");
        assert_eq!(
            keyed.inventory[4].count, manual.inventory[4].count,
            "the buff stack matches"
        );
        assert_eq!(keyed.inventory[5].count, manual.inventory[5].count);
        assert_eq!(keyed.inventory[6].count, manual.inventory[6].count);
        let (a, b) = (
            keyed.player.as_ref().unwrap(),
            manual.player.as_ref().unwrap(),
        );
        assert_eq!(a.hp, b.hp, "same heal outcome");
        assert_eq!(a.mana, b.mana, "same mana outcome");
        assert_eq!(
            a.buffs.find_buff_index(5),
            b.buffs.find_buff_index(5),
            "Ironskin applied in both"
        );
        assert_eq!(
            *keyed.rngs.stream(RngKey::UpdatePlayers),
            *manual.rngs.stream(RngKey::UpdatePlayers),
            "the Buff -> Heal -> Mana order draws the same stream"
        );
    }

    /// c2180-c2183 — C# `Player.releaseQuickHeal`/`releaseQuickMana`/
    /// `releaseMount` default false (not ready, `Player.cs:1752-1762`), so a
    /// key already held on the very first tick of a fresh player does NOT
    /// fire; it arms only after one unheld tick (`:25000-25023`/`:25064-25075`).
    #[test]
    fn c2180_quick_latches_held_on_the_first_tick_do_not_fire() {
        let mut app = ammo_app();
        assert!(app.quick_heal_prev && app.quick_mana_prev && app.mount_prev);
        app.inventory[4] = stocked(188, 3); // Healing Potion
        app.inventory[5] = stocked(110, 3); // Lesser Mana Potion
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 50;
            p.max_hp = 200;
            p.stat_life_max2 = 200;
            p.mana = 0;
            p.mana_max = 200;
            p.mana_max_base = 200;
        }
        app.keys.insert(KeyCode::KeyH);
        app.keys.insert(KeyCode::KeyJ);
        tick_ammo(&mut app); // first tick, keys already held: no fire
        assert_eq!(app.inventory[4].count, 3, "no heal on the first held tick");
        assert_eq!(app.inventory[5].count, 3, "no mana on the first held tick");
        // One unheld tick arms the latches; the next press fires both.
        app.keys.clear();
        tick_ammo(&mut app);
        app.keys.insert(KeyCode::KeyH);
        app.keys.insert(KeyCode::KeyJ);
        tick_ammo(&mut app);
        assert_eq!(app.inventory[4].count, 2, "heal after release+press");
        assert_eq!(app.inventory[5].count, 2, "mana after release+press");
    }

    /// F546 c2858 — `Player.cs:24736-24748`: the myPlayer tail
    /// (`Update_SnappingStone`, `Update_HarpyCharm`, `Update_AmmoCycler`,
    /// `Update_SnakeBand`, `Update_SentryBackpack`, `Update_TimerCrit`) runs
    /// BEFORE `ResetEffects` (`:25672`) / `UpdateEquips` (`:25814`), so it
    /// reads the previous tick's re-granted accessory flags. A Timer Crit
    /// flag set by hand (no wearable accessory re-granting it this tick)
    /// still fires its five type-228 dusts and the Item28 cue.
    #[test]
    fn c2858_myplayer_tail_reads_flags_before_reset_effects() {
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            p.acc_timer_crit = true;
            p.acc_timer_crit_charge = 997.0;
            p.vx = 0.0;
            p.vy = 0.0;
        }
        tick_ammo(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.acc_timer_crit_charge, 1000.0, "the charge clamps at 1000");
        let dusts = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 228)
            .count();
        assert_eq!(
            dusts, 5,
            "Update_TimerCrit fires before ResetEffects clears accTimerCrit"
        );
        assert!(
            !p.acc_timer_crit,
            "ResetEffects cleared the flag later in the same tick, after the tail read it"
        );
    }

    /// c26596/c26597 — `Player.cs:17513-17517`: a non-empty `Main.mouseItem`
    /// short-circuits `PickItemSelectionOverride` to slot 58 before
    /// `SmartSelectLookup`; clearing it restores the hotbar slot.
    #[test]
    fn c26596_cursor_item_suppresses_the_smart_select_override() {
        let mut app = switch_app();
        app.world = World::new("cursor".into(), 40, 40);
        let i = app.world.index(11, 10);
        app.world.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let mut p = Player::spawn(&app.world);
        p.x = 160.0;
        p.y = 160.0;
        app.player = Some(p);
        app.inventory[5] = stocked(1, 1); // Iron Pickaxe
        app.inventory_open = true; // keep the cursor stack alive
        app.mouse_item = stocked(3, 1); // Stone Block on the cursor
        app.camera = Vec2::new(170.0, 181.0);
        app.mouse_pos = Vec2::new(
            640.0 + (11.0 * 16.0 + 8.0 - 170.0),
            360.0 + (10.0 * 16.0 + 8.0 - 181.0),
        );
        app.keys.insert(KeyCode::ShiftLeft);
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.selection.cursor_selected,
            "the non-empty mouse item owns the live slot (58)"
        );
        assert_eq!(app.selected, 0, "smart-select must not win over the cursor item");
        assert_eq!(app.player.as_ref().unwrap().selected_slot, 58);
        assert_eq!(app.player.as_ref().unwrap().held_item_kind, 3);
        // Drop the cursor stack and release Shift: the stored slot restores.
        app.mouse_item = crate::item::EMPTY_SLOT;
        app.keys.remove(&KeyCode::ShiftLeft);
        update_player(&mut app, 1.0 / 60.0);
        assert!(!app.selection.cursor_selected);
        assert_eq!(app.selected, 0);
        assert_eq!(app.player.as_ref().unwrap().selected_slot, 0);
    }

    /// c26598 — the afk auto-kite override reads the previous tick's
    /// `UpdateEquips` pin (`Player.cs:25397` < `:25672` < `:25814`); a kite
    /// that appears this tick is pinned at the UpdateEquips slot and only
    /// becomes eligible next tick.
    #[test]
    fn c26598_kite_pin_lands_after_the_selection_override() {
        let mut app = ammo_app();
        app.inventory[3] = stocked(4367, 1); // a kite
        {
            let p = app.player.as_mut().unwrap();
            p.afk_counter_for_kiting = 3600;
            p.selected_kite = -1;
        }
        tick_ammo(&mut app);
        assert_eq!(app.selected, 0, "no override from the current inventory");
        assert_eq!(
            app.player.as_ref().unwrap().selected_kite,
            3,
            "UpdateEquips pins the kite slot later in the tick"
        );
    }

    /// A05-0011 / A05-C0142 — the `UpdatePlayers` RNG-drain lanes sit at their
    /// C# slots inside the live player tick closure (`Player.Update`). The
    /// early emitters (hair-dye `:24771` / mana-heat `:24808` / teleport
    /// visuals `:24870` / Stardust Guardian `:24916`) drain BEFORE the tick
    /// body `update_with_grapple_pooled` (whose `UpdateEquips` `:25814` already
    /// consumes RNG, e.g. the Spore Sac `Main.rand.Next(15)` `:42822`), and
    /// the body's duplicate snapshots are dropped post-tick without drawing.
    /// Then the post-tick lanes: QuickMount's teleport effects (`:25068`), the
    /// stoned edge (`:25405`), the Dead Cells ground pound (`:25503`),
    /// Yoraiz0rEye (`:25670`), the UpdateEquips Eyebrella drain (`:25814`) —
    /// A01-0004 moved UpdateBuffs' Inferno aura (`:25747`) into the player
    /// tick at the buff-116 slot; HorizontalMovement's cart sound -> wheel
    /// sparks -> fart-cloud/step sound (`:19983` < `:19990` < `:20103`);
    /// JumpMovement -> DashMovement's dash strikes -> dash launch dust
    /// (`:26929` < `:21278-21392` < `:21419`); and the splash -> CheckIceBreak/
    /// CheckCrackedBrickBreak -> switch-trip tail (`:27977` < `:28231-28238` <
    /// `:28447`).
    #[test]
    fn a05_0011_the_player_rng_drains_sit_at_their_csharp_slots() {
        let src = include_str!("player.rs");
        let start = src
            .find("player_step.tick(dt, |_step| {")
            .expect("the player tick closure");
        let end = src[start..]
            .find("// a13-main-01-4")
            .map(|i| start + i)
            .expect("the tick closure end");
        let tick = &src[start..end];
        let at = |needle: &str| -> usize {
            tick.find(needle)
                .unwrap_or_else(|| panic!("missing in the player tick: {needle}"))
        };
        // A05-C0142 — the early visual emitter helper keeps the C# statement
        // order (hair-dye dust -> gore, then manaHeat, then teleport visuals).
        let helper_start = src
            .find("fn drain_early_visual_dusts(")
            .expect("the early visual dust helper");
        let helper_end = src[helper_start..]
            .find("pub(crate) fn update_player(")
            .map(|i| helper_start + i)
            .expect("the helper end");
        let helper = &src[helper_start..helper_end];
        let hat = |needle: &str| -> usize {
            helper
                .find(needle)
                .unwrap_or_else(|| panic!("missing in the early dust helper: {needle}"))
        };
        let early_lanes = [
            "crate::player_dust2::hair_dye_puff(",
            "crate::player_gore_b::hair_dye_gore_arm(",
            "crate::player_dust2::mana_heat_ambient(",
            "crate::player_dust2::teleport_visuals(",
        ];
        for pair in early_lanes.windows(2) {
            assert!(
                hat(pair[0]) < hat(pair[1]),
                "A05-C0142 RNG order: {} must drain before {}",
                pair[0],
                pair[1]
            );
        }
        for lane in early_lanes {
            assert_eq!(
                helper.matches(lane).count(),
                1,
                "A05-C0142: {lane} draws once in the early helper"
            );
        }
        // Inside the live tick closure: the early helper runs before
        // UpdateMinionTarget, whose Guardian ring drains next, and both run
        // BEFORE the tick body (`update_with_grapple_pooled`) that draws RNG.
        let tick_call = at("p.update_with_grapple_pooled(");
        let early_call = at("drain_early_visual_dusts(");
        let minion = at("p.update_minion_target(&app.npcs)");
        let guardian = at("crate::player_dust::drain_stardust_guardian_dust(");
        assert!(
            early_call < minion && minion < guardian && guardian < tick_call,
            "A05-C0142: early visual drains must precede update_with_grapple_pooled"
        );
        assert_eq!(
            tick.matches("drain_early_visual_dusts(").count(),
            1,
            "A05-C0142: the early visual drains run once, pre-tick"
        );
        assert_eq!(
            tick.matches("crate::player_dust::drain_stardust_guardian_dust(").count(),
            1,
            "A05-C0142: the Stardust Guardian ring drains once, pre-tick"
        );
        // The in-tick snapshots are dropped without drawing after the tick.
        for discard in [
            "let _ = p.take_hair_dye_dust();",
            "let _ = p.take_mana_heat_dust();",
            "let _ = p.take_teleport_visuals_dust();",
        ] {
            assert!(
                at(discard) > tick_call,
                "A05-C0142: {discard} is a post-tick discard, not a draw"
            );
        }
        for no_draw in [
            "crate::player_dust2::hair_dye_puff(",
            "crate::player_gore_b::hair_dye_gore_arm(",
            "crate::player_dust2::mana_heat_ambient(",
            "crate::player_dust2::teleport_visuals(",
        ] {
            assert_eq!(
                tick.matches(no_draw).count(),
                0,
                "A05-C0142: {no_draw} must not draw post-tick"
            );
        }
        // The rest of the tick-closure RNG drains keep their C# order.
        let ordered = [
            "p.take_no_space_sound()",
            "p.take_failed_dismount_dust()",
            "p.take_teleport_effect()",
            "p.take_stoned_transition()",
            "p.take_ground_pound()",
            "p.take_yoraiz_eye_dust()",
            "p.take_eyebrella_rain()",
            "p.take_cart_sounds()",
            "p.take_cart_sparks()",
            "p.take_fart_clouds()",
            "p.take_step_sound()",
            "p.take_dash_strikes()",
            "p.take_dash_dust()",
            "p.take_splash_sound()",
            "p.take_pending_tile_kills()",
            "p.take_switch_trip()",
        ];
        for pair in ordered.windows(2) {
            assert!(
                at(pair[0]) < at(pair[1]),
                "A05-0011 RNG order: {} must drain before {}",
                pair[0],
                pair[1]
            );
        }
        // The tail teleport drain is gone: the in-tick drains are the QuickMount
        // slot and (A05-0081) the ShimmerUnstuck rescue's `Teleport(..., 12)`
        // at `Player.cs:27810` (`:29106`).
        assert_eq!(
            tick.matches("p.take_teleport_effect()").count(),
            2,
            "in-tick teleport-effect drains: QuickMount + ShimmerUnstuck"
        );
        // A01-0004: the Inferno aura scan left the post-tick drain list — it
        // now runs inside `update_with_grapple_pooled` right after the
        // `update_buff_frame` 116 arm (the C# `UpdateBuffs` slot), before the
        // accessory pass and `UpdateEquips`.
        assert_eq!(
            tick.matches("inferno_aura_scan_with_sink(").count(),
            0,
            "the Inferno scan moved into the player tick at the buff-116 slot"
        );
        let player_src = include_str!("../player.rs");
        let frame_at = player_src
            .find("crate::buff_frame_wiring::update_buff_frame(self, pool, world, &inputs);")
            .expect("the in-tick UpdateBuffs frame pass");
        let scan_at = player_src
            .find("crate::buff_inferno_aura::inferno_aura_scan_with_sink(")
            .expect("the in-tick Inferno scan");
        let accessory_at = player_src
            .find("crate::buff_effects_accessory::update_accessory_buff_arms(")
            .expect("the in-tick accessory pass");
        let equips_at = player_src
            .find("self.update_equips(")
            .expect("UpdateEquips");
        assert!(
            frame_at < scan_at && scan_at < accessory_at && accessory_at < equips_at,
            "A01-0004: the Inferno scan runs at the buff-116 slot inside UpdateBuffs, before UpdateEquips"
        );
    }

    /// A05-C0142 — the live tick's first `UpdatePlayers` draw is the early
    /// hair-dye `Next(45)` (`Player.cs:24449`, call `:24771`), ahead of the
    /// tick body's `UpdateEquips` RNG (Spore Sac `:14871` -> `Main.rand.Next(15)`
    /// `:42822`). Before the fix the Spore Sac / tick RNG consumed the stream
    /// first and the hair-dye gate ran only after the whole tick.
    #[test]
    fn a5_c0142_early_hair_dye_draw_precedes_spore_sac_rng() {
        // The first seed whose fresh-stream hair-dye gate `Next(45) == 0`
        // spawns a type 139..=142 dust.
        let mut seed = 0i32;
        while UnifiedRandom::new(seed).next_max(45) != 0 {
            seed += 1;
        }
        let mut app = ammo_app();
        {
            let p = app.player.as_mut().unwrap();
            p.hair_dye = crate::player::TEAM_DYE_SHADER_INDEX;
            p.dead = false;
            p.ghost = false;
            p.stoned = false;
            p.frozen = false;
        }
        // The Spore Sac (3336) in an accessory slot draws `Next(15)` inside
        // the tick body's `update_equips` — the hair-dye draw must precede it.
        app.equip.armor[3] = slot(3336);
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        update_player(&mut app, 1.0 / 60.0);
        let hair_dusts = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && (139..=142).contains(&d.dust_type))
            .count();
        assert!(
            hair_dusts > 0,
            "seed {seed}: the hair-dye Next(45) must draw before Spore Sac's \
             in-tick Next(15), so the type 139..=142 dust spawns"
        );
    }

    /// A05-C0141 — the in-tick `UpdateEquips` grant seam helper
    /// (`grant_mechanical_accs_in_tick`, `Player.cs:12987`/`:13011`) grants the
    /// Old-Style Parkour Book (6190) / Guide to Critter Companions (4767) /
    /// held Actuation Accessory (3624) flags from the tick's inventory/armor
    /// rows. The in-tick call site in `player.rs::update_with_grapple_pooled`
    /// is the cross-file half (see FIXES7/progress/fix-ch-36.md).
    #[test]
    fn a5_c0141_grant_mechanical_accs_in_tick_helper_grants_parkour_and_critter_book() {
        let world = World::new("mech".into(), 64, 48);
        let mut p = Player::spawn(&world);
        let mut inv = [EMPTY_SLOT; crate::item::INV];
        inv[0] = slot(6190);
        inv[1] = slot(4767);
        let empty: [ItemSlot; 0] = [];
        grant_mechanical_accs_in_tick(&mut p, &inv, &empty, &empty, 0);
        assert!(
            p.old_style_parkour,
            "6190 in the inventory scan arms oldStyleParkour"
        );
        assert!(
            p.dont_hurt_critters,
            "4767 in the inventory scan arms dontHurtCritters"
        );
        assert!(!p.auto_actuator, "no actuator without 3624");
        let inv_empty = [EMPTY_SLOT; crate::item::INV];
        grant_mechanical_accs_in_tick(&mut p, &inv_empty, &empty, &empty, 3624);
        assert!(p.auto_actuator, "held 3624 arms autoActuator");
    }

    /// A05-0012 — `Player.cs:27732-27798`: a minecart moving faster than
    /// 4 px/tick damages an NPC it runs into (`GetMinecartDamage` scaled by
    /// `velocity.Length() / maxRunSpeed`, `immune[whoAmI] = 30`), and the
    /// killing blow fires `HandleSpecialEvent(9)` (VEHICULAR_MANSLAUGHTER);
    /// a cart at rest (speed <= 4) deals nothing.
    #[test]
    fn a05_0012_minecart_collision_damages_npc_and_fires_event_9() {
        let run = |vx: f32, npc_hp: i32| -> (i32, i32, i32, bool) {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = World::new("cart".into(), 64, 32);
            let mut p = Player::spawn(&app.world);
            p.mount_cart();
            p.x = 400.0;
            p.y = 200.0;
            p.prev_x = p.x;
            p.prev_y = p.y;
            p.vx = vx;
            p.vy = 0.0;
            app.camera = Vec2::new(p.x + 10.0, p.y + 26.0);
            app.player = Some(p);
            let mut npc =
                crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 408.0, 200.0, 1, 0.0);
            npc.hp = npc_hp;
            app.npcs.push(npc);
            let owner_idx = (app.local_id as usize).min(255);
            update_player(&mut app, 1.0 / 60.0);
            let n = &app.npcs[0];
            let killed = app
                .achievements
                .list
                .iter()
                .any(|a| a.name == "VEHICULAR_MANSLAUGHTER" && a.completed);
            (n.hp, n.immune[owner_idx], npc_hp, killed)
        };
        // Rolling cart: speed 12 > 4 -> the zombie is struck and takes the
        // 30-tick collision immunity.
        let (hp, immune, hp0, killed) = run(12.0, 200);
        assert!(hp < hp0, "the moving cart dealt damage: {hp} < {hp0}");
        assert_eq!(immune, 30, "immune[whoAmI] = 30");
        assert!(!killed, "a surviving zombie fires no event 9");
        // A cart at rest (speed <= 4) skips the whole block.
        let (hp, immune, hp0, killed) = run(0.0, 200);
        assert_eq!(hp, hp0, "a resting cart deals no collision damage");
        assert_eq!(immune, 0, "no immunity write without a hit");
        assert!(!killed);
        // A killing blow fires HandleSpecialEvent(9).
        let (hp, immune, hp0, killed) = run(12.0, 1);
        assert!(hp <= 0, "the 1-HP zombie died: {hp}");
        assert_eq!(immune, 30, "immune[whoAmI] = 30 even on the kill");
        assert!(hp0 > 0 && killed, "VEHICULAR_MANSLAUGHTER completed");
    }

    /// A02-0020 — `Player.ApplyDamageToNPC` (`Player.cs:20584-20592`) +
    /// `NPC.StrikeNPC_Inner` (`NPC.cs:82222`): the player strike lanes fold
    /// armor penetration (`NPC.checkArmorPenetration`, `NPC.cs:82127-82151`),
    /// the NPC defence and the crit x2 (`CalculateDamageNPCsTake`) before the
    /// strike pool. Raw 8 vs defence 30 is `max(1, 8 - 15) = 1`, not 8; crit
    /// doubles the post-defence hit; the Ichor debuff (+15 penetration, capped
    /// at defence/2 = 5) restores the full 8 against defence 10.
    #[test]
    fn a02_0020_player_strike_lanes_fold_defense_crit_and_armor_penetration() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("p016".into(), 64, 32);
        let mut p = Player::spawn(&app.world);
        p.x = 400.0;
        p.y = 200.0;
        let mut npc =
            crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 408.0, 200.0, 1, 0.0);
        npc.defense_override = Some(30);
        // `strike_npc_damage(Damage + pen, defense, crit)` (`NPC.cs:82222`).
        assert_eq!(
            apply_damage_to_npc_fold(&p, &npc, 8, false),
            1,
            "8 vs defence 30: max(1, 8 - 15) = 1"
        );
        assert_eq!(
            apply_damage_to_npc_fold(&p, &npc, 40, false),
            25,
            "40 vs defence 30: 40 - 15"
        );
        assert_eq!(
            apply_damage_to_npc_fold(&p, &npc, 40, true),
            50,
            "crit doubles the post-defence 25"
        );
        // `checkArmorPenetration`: Ichor adds 15, above defence 10 -> the
        // `defence / 2` cap returns 5 -> 8 + 5 - 5 = 8.
        npc.defense_override = Some(10);
        assert_eq!(apply_damage_to_npc_fold(&p, &npc, 8, false), 3);
        npc.last_buff_flags.ichor = true;
        assert_eq!(
            apply_damage_to_npc_fold(&p, &npc, 8, false),
            8,
            "ichor penetration (defence/2 = 5) restores the 8-damage hit"
        );
        // The live `CollideWithNPCs` lane (`Player.cs:20545`) folds too: the
        // same 8-damage box vs defence 30 takes 1 HP, not 8.
        npc.last_buff_flags.ichor = false;
        npc.defense_override = Some(30);
        npc.hp = 200;
        npc.live_no_tile_collide = true;
        app.npcs.push(npc);
        let owner_idx = (app.local_id as usize).min(255);
        collide_with_npcs(&mut app, &mut p, 400, 190, 40, 60, 8, 2.0, 12, 6);
        assert_eq!(
            app.npcs[0].hp, 199,
            "collide_with_npcs: 8 vs defence 30 -> 1"
        );
        // Ichor through the same live lane: defence 10 + ichor -> 8 HP.
        app.npcs[0].defense_override = Some(10);
        app.npcs[0].last_buff_flags.ichor = true;
        app.npcs[0].hp = 200;
        app.npcs[0].immune[owner_idx] = 0;
        collide_with_npcs(&mut app, &mut p, 400, 190, 40, 60, 8, 2.0, 12, 6);
        assert_eq!(
            app.npcs[0].hp, 192,
            "collide_with_npcs: ichor penetration folds through the lane"
        );
    }

    /// A05-0075 — `Player.cs:24948-24949`/`:24996-24999`: while the local
    /// player owns a Jim's Drone (1020) or RC Car (1105), the live movement
    /// controls are zeroed each tick, while `LocalInputCache` keeps the raw
    /// pre-zero controls the toy AI read (`Projectile.cs:38747`/`:41626`).
    #[test]
    fn a05_0075_operating_entity_zeroes_controls_but_keeps_raw_cache() {
        for kind in [1020usize, 1105] {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = World::new("operate".into(), 64, 48);
            let mut p = Player::spawn(&app.world);
            p.owned_projectile_counts[kind] = 1;
            app.player = Some(p);
            app.keys.insert(KeyCode::KeyD); // Right
            app.keys.insert(KeyCode::Space); // Jump
            update_player(&mut app, 1.0 / 60.0);
            let p = app.player.as_ref().unwrap();
            assert!(p.is_operating_another_entity, "kind {kind}: operating flag");
            assert!(
                !p.control_right && !p.control_jump,
                "kind {kind}: live movement controls zeroed while operating"
            );
            assert!(
                p.local_input_cache.control_right && p.local_input_cache.control_jump,
                "kind {kind}: raw pre-zero snapshot kept for the toy AI"
            );
            let cache = p.sync_input();
            assert!(
                cache.control_right && cache.control_jump,
                "kind {kind}: the toy AI reads the raw cache"
            );
        }
        // Without a live toy the same keys drive the player normally.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("operate0".into(), 64, 48);
        app.player = Some(Player::spawn(&app.world));
        app.keys.insert(KeyCode::KeyD);
        app.keys.insert(KeyCode::Space);
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert!(!p.is_operating_another_entity);
        assert!(
            p.control_right && p.control_jump,
            "no toy -> the live controls stay as held"
        );
    }

    /// A05-0076 — `Player.cs:57560`/`:57645`: `CommandForbiddenStorm` scans
    /// and reloads the 656 Sandnados owned by `whoAmI` and spawns the new one
    /// owned by `Main.myPlayer` — the local net slot, not hard-coded 0.
    #[test]
    fn a05_0076_forbidden_storm_uses_the_local_slot_owner() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("storm".into(), 64, 96);
        app.local_id = 3;
        let mut p = Player::spawn(&app.world);
        p.x = 200.0;
        p.y = 500.0;
        p.mana = 100;
        p.mana_max = 200;
        p.minion_rest_target_point = Vec2::new(600.0, 600.0);
        p.forbidden_storm_request = true;
        app.player = Some(p);
        let mine = app
            .projectiles
            .spawn_with_data_ai_owned(656, 3, 300.0, 300.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .expect("own sandnado");
        let foreign = app
            .projectiles
            .spawn_with_data_ai_owned(656, 0, 340.0, 300.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .expect("other sandnado");
        app.projectiles.slots_mut()[mine].ai[0] = 0.0;
        app.projectiles.slots_mut()[foreign].ai[0] = 0.0;
        drain_forbidden_storm(&mut app);
        assert_eq!(
            app.projectiles.slots()[mine].ai[0], 780.0,
            "the local slot's Sandnado is reloaded"
        );
        assert_eq!(
            app.projectiles.slots()[foreign].ai[0], 0.0,
            "another owner's Sandnado is untouched"
        );
        let owned = app
            .projectiles
            .slots()
            .iter()
            .filter(|q| q.active && q.kind == 656 && q.owner == 3)
            .count();
        assert_eq!(owned, 2, "the newly spawned 656 is owned by local_id (3)");
    }

    /// A05-C0600 — `Main.cs:17294-17295`: the ghost and dead branches also
    /// call `player_step.cap_backlog()`, so a large dt hitch does not leave a
    /// multi-step backlog that replays 8 fixed steps per frame (fast-forwarding
    /// dead/respawn/ghost/chat/snapping-stone timers).
    #[test]
    fn a5_c0600_ghost_and_dead_cap_the_player_step_backlog() {
        for (ghost, dead) in [(true, true), (false, true)] {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = World::new("capbacklog".into(), 200, 200);
            let mut p = Player::spawn(&app.world);
            p.ghost = ghost;
            p.dead = dead;
            app.player = Some(p);
            update_player(&mut app, 1.0);
            let residual = app.player_step.residual();
            assert!(
                residual <= 8.0 / 60.0 + 1e-4,
                "ghost={ghost} dead={dead}: backlog capped after a dt hitch, residual={residual}"
            );
        }
    }

    /// A05-C0599 — `Player.cs:44636-44638`: `HasNPCBannerBuff` reads the live
    /// `SceneMetrics.NPCBannerBuff`; the port snapshots it with `clone_from`
    /// so the 293-bit `Vec<bool>` allocation is reused instead of cloned on
    /// every player tick.
    #[test]
    fn a5_c0599_banner_buff_snapshot_reuses_allocation() {
        let src = include_str!("player.rs");
        assert!(
            src.contains("p.npc_banner_buff.clone_from(&app.scene_metrics.npc_banner_buff);"),
            "the banner snapshot reuses the Vec<bool> allocation"
        );
        assert!(
            !src.contains(concat!("p.npc_banner_buff = app.scene_metrics.", "npc_banner_buff.clone();"))
                && !src.contains(concat!(".npc_banner_buff", ".clone()")),
            "no per-tick npc_banner_buff clone remains in player.rs"
        );
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("bannerbuff".into(), 64, 32);
        app.player = Some(Player::spawn(&app.world));
        app.scene_metrics.npc_banner_buff[69] = true;
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert!(p.npc_banner_buff[69], "the scene banner flag is snapshotted");
        assert_eq!(p.npc_banner_buff.len(), 293, "the full banner table is kept");
    }

    /// A05-C1042 — `Main.cs:2161-2187`: the C# bind table is static, so the
    /// port borrows `app.keybinds` instead of cloning `[String; 14]` every
    /// tick; the bind-driven hold edges are resolved while it is borrowed.
    #[test]
    fn a5_c1042_update_player_body_borrows_keybinds_without_clone() {
        let src = include_str!("player.rs");
        assert!(
            !src.contains(concat!("app.keybinds", ".clone()")),
            "update_player_body must not clone the bind table per tick"
        );
        assert!(
            src.contains("let binds = &app.keybinds;"),
            "the bind table is borrowed by reference"
        );
        for held in [
            "buff_key_held",
            "heal_key_held",
            "mana_key_held",
            "mount_key_held",
            "throw_key_held",
            "torch_key_held",
        ] {
            assert!(src.contains(held), "missing precomputed bind hold: {held}");
        }
    }

    /// A05-C0601 — `Player.cs:20588`: `ApplyDamageToNPC` runs `OnHit` between
    /// the banner fold and the armour-pen fold. The minecart-on-NPC lane (and
    /// the ground-pound / MowTheLawn lanes) used to call the strike core
    /// directly; with the full Titanium set the minecart hit now grants buff
    /// 306 and spawns a 908 shard.
    #[test]
    fn a5_c0601_minecart_lane_runs_on_hit_procs() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("cart_onhit".into(), 64, 32);
        app.equip.armor[0] = slot(1215); // Titanium head
        app.equip.armor[1] = slot(1218); // Titanium body
        app.equip.armor[2] = slot(1219); // Titanium legs
        let mut p = Player::spawn(&app.world);
        p.mount_cart();
        p.x = 400.0;
        p.y = 200.0;
        p.prev_x = p.x;
        p.prev_y = p.y;
        p.vx = 12.0;
        p.vy = 0.0;
        p.titanium_storm_cooldown = 0;
        app.camera = Vec2::new(p.x + 10.0, p.y + 26.0);
        app.player = Some(p);
        let mut npc = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 408.0, 200.0, 1, 0.0);
        npc.hp = 200;
        app.npcs.push(npc);
        update_player(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert!(
            p.buffs.find_buff_index(306).is_some(),
            "Titanium Storm OnHit (buff 306) ran on the minecart lane"
        );
        let me = app.local_id as u8;
        assert!(
            app.projectiles
                .slots()
                .iter()
                .any(|q| q.active && q.kind == 908 && q.owner == me),
            "OnHit spawned the Titanium Storm shard 908"
        );
        // All three lanes (plus the shared CollideWithNPCs) call on_hit_npc.
        let src = include_str!("player.rs");
        let call = concat!("on_hit_npc(app, p, idx)", ";");
        assert_eq!(
            src.matches(call).count(),
            4,
            "OnHit runs in collide_with_npcs, ground pound, MowTheLawn and minecart"
        );
        let want_banner =
            tr_core::bestiary::npc_to_banner(crate::banners::npc_banner_net_id(&app.npcs[0]));
        assert!(want_banner >= 0);
        assert_eq!(
            p.last_creature_hit, want_banner,
            "lastCreatureHit records the victim's banner id"
        );
    }

    /// A05-C0602 — `Player.cs:20463-20479`: `ItemCheck_CutTiles` receives the
    /// unchanged 8x20 `rectangle`, not the `myRect` inset (Y+2, H-4) used for
    /// `CollideWithNPCs`. Source-scan: the cut bounds read `ry_orig`/`rh_orig`.
    #[test]
    fn a5_c0602_mow_lawn_cut_tiles_use_the_original_8x20_rect() {
        let src = include_str!("player.rs");
        let start = src
            .find("if let Some(b) = p.take_mow_lawn_dust() {")
            .expect("the MowTheLawn drain block");
        let end = src[start..]
            .find("// S1-E-21f")
            .map(|i| start + i)
            .expect("the end of the MowTheLawn drain block");
        let block = &src[start..end];
        for needle in [
            "let ry_orig = (b.vector.y - 10.0) as i32;",
            "let (rw, rh_orig) = (8i32, 20i32);",
            "let ry = ry_orig + 2;",
            "let rh = rh_orig - 4;",
            "let min_y = (ry_orig / 16).clamp(0, app.world.height);",
            "let max_y = ((ry_orig + rh_orig) / 16 + 1).clamp(0, app.world.height);",
        ] {
            assert!(block.contains(needle), "MowTheLawn block is missing: {needle}");
        }
        assert!(
            !block.contains("let min_y = (ry / 16)"),
            "CutTiles must not use the NPC-inset Y"
        );
    }

    /// A05-C0603 — `Player.cs:32009`: `inventory[selectedItem]` is the cursor
    /// stack when `selectedItem == 58`; the shield block, `held_torch_style`,
    /// `TryingToUseItem` and the Bee/Unicorn achievements read it cursor-aware.
    #[test]
    fn a5_c0603_held_item_reads_the_cursor_stack() {
        let src = include_str!("player.rs");
        assert!(
            src.contains("let held = if app.selection.cursor_selected {\n                    app.mouse_item\n                } else {\n                    app.inventory[app.selected]\n                };"),
            "A05-C0603: the shield held item is cursor-aware"
        );
        assert!(
            src.contains("let held_for_torch = if app.selection.cursor_selected {"),
            "A05-C0603: held_torch_style reads the cursor stack"
        );
        assert!(
            src.contains("let held_kind = if app.selection.cursor_selected {"),
            "A05-C0603: the Bee/Unicorn held kind reads the cursor stack"
        );
        // Behaviour: a torch on the cursor arms held_torch_style (placeStyle
        // 0 for plain Torch 8 is < TORCH_ID_COUNT) even though the hotbar
        // holds an empty slot.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("torch_cursor".into(), 64, 48);
        let mut p = Player::spawn(&app.world);
        p.x = 400.0;
        p.y = 200.0;
        app.player = Some(p);
        app.inventory[app.selected] = EMPTY_SLOT;
        app.mouse_item = slot(8); // Torch
        app.selection.cursor_selected = true;
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.player.as_ref().unwrap().held_torch_style.is_some(),
            "A05-C0603: the cursor Torch arms held_torch_style"
        );
    }

    /// A05-C0604 — `Player.cs:31822`: the shield general check refuses while a
    /// cursor stack is selected (`selectedItem == 58`); `selected != 58` was
    /// always true because `app.selected` keeps the underlying hotbar slot.
    #[test]
    fn a5_c0604_shield_gate_refuses_cursor_selected() {
        let run = |cursor: bool| -> bool {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = World::new("shield_cursor".into(), 64, 48);
            let mut p = Player::spawn(&app.world);
            p.x = 400.0;
            p.y = 200.0;
            app.player = Some(p);
            app.inventory[0] = slot(4760); // Bouncing Shield in the hotbar
            app.selected = 0;
            app.mouse_item = if cursor { slot(4760) } else { EMPTY_SLOT };
            app.selection.cursor_selected = cursor;
            // A cursor stack only survives while the inventory is open;
            // dropItemCheck otherwise drops it before the selection machine.
            app.inventory_open = cursor;
            app.place_down = true;
            app.place_prev_down = true;
            app.mine_released = true;
            app.place_released = true;
            update_player(&mut app, 1.0 / 60.0);
            app.player.as_ref().unwrap().shield_raised
        };
        assert!(
            run(false),
            "control: the Bouncing Shield in the hotbar raises the shield"
        );
        assert!(
            !run(true),
            "A05-C0604: selectedItem == 58 (cursor stack) refuses the general check"
        );
        let src = include_str!("player.rs");
        assert!(
            src.contains("let general_check = !app.selection.cursor_selected"),
            "A05-C0604: general check uses cursor_selected"
        );
        assert!(
            !src.contains(concat!("app.selected", " != 58")),
            "A05-C0604: the dead selected != 58 check is gone"
        );
    }

    /// A05-C0605 — `Player.cs:31822` + `Main.cs:53299-53305`: the hover veto
    /// is `(!Main.mouseRightRelease || !Main.HoveringAnInteractable)`; the
    /// port reads the previous-frame hold (`place_prev_down`), not the press
    /// edge.
    #[test]
    fn a5_c0605_shield_hover_veto_uses_prev_hold() {
        let src = include_str!("player.rs");
        assert!(
            src.contains("&& (app.place_prev_down || !hovering_interactable)"),
            "A05-C0605: hover veto reads the previous-frame hold"
        );
        assert!(
            !src.contains(concat!("right_press_edge", " || !hovering_interactable")),
            "A05-C0605: the press-edge inversion is gone"
        );
        assert!(
            !src.contains(concat!(
                "let right_press_edge = app.place_down",
                " && !app.place_prev_down;"
            )),
            "A05-C0605: the unused press-edge local is gone"
        );
    }

    /// A05-C0606 — `Player.cs:25196-25198`, `57554-57646`: `CommandForbiddenStorm`
    /// runs at the input-block slot with the pre-tick Center / mana / damage
    /// snapshot, before the later post-tick RNG drains; it is not deferred to
    /// the tick tail after movement/regen.
    #[test]
    fn a5_c0606_forbidden_storm_uses_pre_tick_center_mana_and_damage() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("storm_pre".into(), 96, 96);
        let mut p = Player::spawn(&app.world);
        p.x = 700.0;
        p.y = 900.0; // live center far from the pre-tick snapshot center
        p.mana = 60; // body delta +10 over the pre-tick 50
        p.mana_max = 200;
        p.mana_cost = 1.0;
        p.mana_flower = false;
        p.magic_damage = 0.0;
        p.minion_damage = 0.0;
        p.minion_rest_target_point = Vec2::new(600.0, 600.0);
        let pre = ForbiddenStormPre {
            center: Vec2::new(200.0, 200.0),
            mana: 50,
            mana_cost: 1.0,
            mana_flower: false,
            magic_damage: 1.5,
            minion_damage: 1.0,
        };
        run_forbidden_storm(&mut app, &mut p, &pre);
        let spawned: Vec<_> = app
            .projectiles
            .slots()
            .iter()
            .filter(|q| q.active && q.kind == 656 && q.owner == 0)
            .collect();
        assert_eq!(spawned.len(), 1, "storm spawned using pre-tick mana 50");
        assert_eq!(
            spawned[0].damage, 30,
            "damage uses the pre-tick magic/minion damage snapshot: 20*(1+1.5+1-2)=30"
        );
        assert_eq!(
            p.mana, 40,
            "paid 20 from pre-tick mana 50 (->30) plus the body's +10 delta"
        );
        assert!(
            app.dust.slots().iter().any(|d| d.active
                && d.dust_type == 269
                && (d.position.x - 200.0).abs() < 1.0
                && (d.position.y - 200.0).abs() < 1.0),
            "type-269 dust emitted at the pre-tick center (200,200), not the live center"
        );

        // Empty-arm: live mana 60 would look affordable, but the pre-tick
        // mana 10 is not -> ManaV2 arm zeroes mana, sets slowMagicUse, true.
        let mut app2 = flow_app(None, vec![], vec![]);
        app2.world = World::new("storm_pre2".into(), 96, 96);
        let mut p2 = Player::spawn(&app2.world);
        p2.mana = 60;
        p2.mana_max = 200;
        p2.mana_cost = 1.0;
        p2.mana_flower = false;
        p2.minion_rest_target_point = Vec2::new(600.0, 600.0);
        let pre2 = ForbiddenStormPre {
            mana: 10,
            ..pre
        };
        run_forbidden_storm(&mut app2, &mut p2, &pre2);
        assert_eq!(
            app2.projectiles
                .slots()
                .iter()
                .filter(|q| q.active && q.kind == 656 && q.owner == 0)
                .count(),
            1,
            "the ManaV2 empty arm still returns true and spawns the storm"
        );
        assert_eq!(p2.mana, 50, "0 emptied + (60 - 10) body delta");
        assert!(p2.slow_magic_use, "empty arm sets slowMagicUse");

        // Source-scan the live wiring: pre-tick snapshot is taken before the
        // tick body; the command runs right after update_minion_rest_command;
        // the old tail drain call is gone.
        let src = include_str!("player.rs");
        let tick_start = src
            .find("player_step.tick(dt, |_step| {")
            .expect("live tick closure");
        let tick_end = src[tick_start..]
            .find("// a13-main-01-4")
            .map(|i| tick_start + i)
            .expect("live tick closure end");
        let tick = &src[tick_start..tick_end];
        let snap = tick
            .find("let storm_pre = forbidden_storm_pre(p);")
            .expect("pre-tick storm snapshot");
        let body = tick
            .find("p.update_with_grapple_pooled(")
            .expect("tick body");
        let cmd = tick
            .find("run_forbidden_storm(app, p, &storm_pre);")
            .expect("storm command call");
        let rest_cmd = tick
            .find("p.update_minion_rest_command(")
            .expect("rest command call");
        assert!(snap < body, "snapshot captured before update_with_grapple_pooled");
        assert!(
            body < rest_cmd && rest_cmd < cmd,
            "the storm runs at the input-block replay slot after the tick body"
        );
        let tail_call = concat!("drain_forbidden_storm(app)", ";");
        assert_eq!(
            src.matches(tail_call).count(),
            0,
            "the tick tail no longer drains the storm request"
        );
    }

    /// A05-0077 — `Player.ApplyDamageToNPC` (`Player.cs:20582-20606`): the
    /// mount-dash `CollideWithNPCs` lane runs `OnHit` at the victim centre
    /// (Titanium Storm 908 + buff 306, Hallowed dodge buff 59) before the
    /// strike and records `lastCreatureHit` from the banner id.
    #[test]
    fn a05_0077_collide_with_npcs_runs_on_hit_and_last_creature_hit() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("dash".into(), 64, 32);
        let mut p = Player::spawn(&app.world);
        p.x = 400.0;
        p.y = 200.0;
        p.on_hit_titanium_storm = true;
        p.titanium_storm_cooldown = 0;
        p.on_hit_dodge = true;
        p.shadow_dodge_timer = 0;
        let mut npc =
            crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 408.0, 200.0, 1, 0.0);
        npc.hp = 200;
        npc.live_no_tile_collide = true;
        app.npcs.push(npc);
        let want_banner =
            tr_core::bestiary::npc_to_banner(crate::banners::npc_banner_net_id(&app.npcs[0]));
        collide_with_npcs(&mut app, &mut p, 400, 190, 40, 60, 8, 2.0, 12, 6);
        assert!(
            p.buffs.find_buff_index(306).is_some(),
            "OnHit Titanium Storm grants buff 306"
        );
        assert!(
            p.buffs.find_buff_index(59).is_some(),
            "OnHit Hallowed dodge grants buff 59"
        );
        let me = app.local_id as u8;
        assert!(
            app.projectiles
                .slots()
                .iter()
                .any(|q| q.active && q.kind == 908 && q.owner == me),
            "OnHit spawns the Titanium Storm shard 908"
        );
        assert!(want_banner >= 0);
        assert_eq!(
            p.last_creature_hit, want_banner,
            "lastCreatureHit records the victim's banner id"
        );
    }

    /// A05-0078 — `Player.cs:24808-24840`: the manaHeat ambient dust block
    /// runs BEFORE the ghost (`:24922-24926`) / dead (`:24927-24933`) early
    /// returns. On the tick a dead or ghost player still has `manaHeat != 1`
    /// the type-267 dust must spawn before `Ghost()`/`UpdateDead()` resets
    /// `manaHeat = 1f`.
    #[test]
    fn a05_0078_mana_heat_dust_runs_on_dead_and_ghost_ticks() {
        let dusts_267 = |app: &App| -> usize {
            app.dust
                .slots()
                .iter()
                .filter(|d| d.active && d.dust_type == 267)
                .count()
        };
        for ghost in [false, true] {
            let mut spawned = false;
            for shift in 0..64usize {
                let mut app = flow_app(None, vec![], vec![]);
                app.world = World::new("manaheat".into(), 64, 48);
                let mut p = Player::spawn(&app.world);
                p.mana_heat = 1.5; // Remap clamps to num4 = 1.0
                if ghost {
                    p.ghost = true;
                } else {
                    p.dead = true;
                }
                app.player = Some(p);
                for _ in 0..shift {
                    let _ = app.rngs.stream(RngKey::UpdatePlayers).next();
                }
                update_player(&mut app, 1.0 / 60.0);
                if dusts_267(&app) > 0 {
                    assert_eq!(
                        app.player.as_ref().unwrap().mana_heat,
                        1.0,
                        "ghost={ghost}: manaHeat reset happened after the dust block"
                    );
                    spawned = true;
                    break;
                }
            }
            assert!(spawned, "ghost={ghost}: the type-267 dust spawned on the tick");
        }
    }

    /// A05-0079 — `Player.cs:24934` + `:16881-16888`: the live player's
    /// `ZoneShimmer` rising edge spawns the Shimmerfly 677 burst
    /// (`NPC.Spawner.SpawnFaelings`) and stamps `_wasInShimmerZone` every tick.
    #[test]
    fn a05_0079_shimmer_zone_rising_edge_spawns_shimmerflies() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("shimmer".into(), 400, 700);
        let mut p = Player::spawn(&app.world);
        p.x = 200.0 * 16.0;
        p.y = 300.0 * 16.0;
        app.player = Some(p);
        // Shimmer liquid above the screen and outside the safe rect: the
        // spawn area is [116..284]x[248..352], the safe rect [138..262]x
        // [261..339]; a candidate in rows 248..260 walks up to row 247.
        for x in 250..270 {
            for y in 248..=260 {
                let i = app.world.index(x, y);
                app.world.tiles[i].liquid = 128;
                app.world.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
            }
        }
        // Not in the zone yet: no spawn, latch stays false.
        update_player(&mut app, 1.0 / 60.0);
        assert!(!app.player.as_ref().unwrap().was_in_shimmer_zone);
        assert!(app.npcs.iter().all(|n| n.kind.cs_id() != 677));
        // Entering the shimmer zone: the rising edge spawns the burst.
        app.scene_metrics.zone_shimmer = true;
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.player.as_ref().unwrap().was_in_shimmer_zone,
            "the _wasInShimmerZone latch is stamped"
        );
        assert!(
            app.npcs.iter().any(|n| n.kind.cs_id() == 677),
            "the Shimmerfly burst spawned on the ZoneShimmer rising edge"
        );
        // Staying in the zone: no new edge.
        let count = app.npcs.iter().filter(|n| n.kind.cs_id() == 677).count();
        update_player(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.npcs.iter().filter(|n| n.kind.cs_id() == 677).count(),
            count
        );
    }

    /// A05-0157 — `GolfState.Update` (`GolfState.cs:125-133`) reads
    /// `Main.LocalPlayer.HeldItem`, which is the cursor stack while
    /// `selectedItem == 58` (`inventory[58] = Main.mouseItem`, `Player.cs:5125`).
    /// `update_golf_state` must gate the settle-wait on the cursor-held item.
    #[test]
    fn a05_0157_golf_state_reads_cursor_held_item_when_selected() {
        use tr_core::golf_state::{GolfBall, GolfState, GOLF_BALL_PROJECTILES};
        let ball_kind = GOLF_BALL_PROJECTILES[0] as u16;
        let pos = Vec2::new(100.0, 100.0);
        let ball = |kind: u16| GolfBall {
            who_am_i: 0,
            kind: kind as i32,
            owner: 0,
            active: true,
            position: pos,
            center: Vec2::new(105.0, 105.0),
            ai1: 0.0,
            local_ai1: 1.0,
        };
        let rescan = |gs: &GolfState| {
            let live = ball(ball_kind);
            gs.try_get_camera_tracking_position(Some(&live), 0, 0.0)
                .is_some()
        };
        let mut pool = crate::projectile::ProjectilePool::new();
        {
            let q = &mut pool.slots_mut()[0];
            q.active = true;
            q.kind = ball_kind;
            q.owner = 0;
            q.pos = pos;
            q.ai[1] = 0.0;
            q.local_ai[1] = 1.0;
        }
        let fresh = || {
            let mut gs = GolfState::new();
            gs.record_swing(&ball(ball_kind));
            gs
        };
        let club = crate::item::ItemSlot {
            kind: 4039,
            count: 1,
            ..crate::item::EMPTY_SLOT
        };
        let rock = crate::item::ItemSlot {
            kind: 3,
            count: 1,
            ..crate::item::EMPTY_SLOT
        };
        let inv = [crate::item::EMPTY_SLOT; crate::item::INV];

        // Cursor-selected golf club keeps the settle-wait alive.
        let mut gs = fresh();
        update_golf_state(&mut gs, &inv, 0, true, club, &pool, 0);
        assert!(
            rescan(&gs),
            "cursor-held golf club keeps waitingForBallToSettle"
        );

        // Cursor-selected non-golf item clears it (HeldItem is the cursor stack).
        let mut gs2 = fresh();
        update_golf_state(&mut gs2, &inv, 0, true, rock, &pool, 0);
        assert!(
            !rescan(&gs2),
            "cursor-held non-golf item clears waitingForBallToSettle"
        );

        // Normal hotbar slot still gates when the cursor is not selected.
        let mut inv2 = inv;
        inv2[0] = club;
        let mut gs3 = fresh();
        update_golf_state(&mut gs3, &inv2, 0, false, rock, &pool, 0);
        assert!(
            rescan(&gs3),
            "hotbar golf club keeps waitingForBallToSettle"
        );
    }

    /// A05-0080 — `CanNPCBeHitByPlayerOrPlayerProjectile` (`Player.cs:20658-20674`,
    /// `NPC.IsCritterThatIsHostileToPlayers` `NPC.cs:19861-19869`): the
    /// `dontHurtCritters` shield skips a `CountsAsCritter` NPC, but a critter
    /// that turned hostile (`CritterThatCanTurnOnPlayers[type]` && `aiStyle == 3`)
    /// is exempt — the Dead Cells ground-pound lane now shares this gate.
    #[test]
    fn a05_0080_critter_shield_exempts_hostile_critters() {
        let bunny = crate::npc::Npc::new(crate::npc::NpcKind::Bunny, 0.0, 0.0, 1, 0.0);
        assert!(crate::projectile::COUNTS_AS_CRITTER.contains(&bunny.kind.cs_id()));
        assert!(critter_shield_blocks(&bunny, true), "passive critter is shielded");
        assert!(!critter_shield_blocks(&bunny, false), "no shield without dontHurtCritters");

        let mut squirrel =
            crate::npc::Npc::new(crate::npc::NpcKind::Squirrel, 0.0, 0.0, 1, 0.0);
        assert!(
            critter_shield_blocks(&squirrel, true),
            "a calm turn-on-player critter is still shielded"
        );
        squirrel.ai_style_override = Some(3);
        assert!(
            !critter_shield_blocks(&squirrel, true),
            "hostile critter (aiStyle 3) is exempt from the critter shield"
        );
    }

    /// A09-0206 — `Player.cs:16828-16832` (`UpdateBiomes`): the
    /// `HasGardenGnomeNearby` copy raises `luckNeedsSync` only on a flip,
    /// and `UpdateLuck` (`:29288-29292`) queues the 134 once.
    #[test]
    fn a09_0206_garden_gnome_flip_raises_luck_needs_sync() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        // No gnome: false == false -> no sync.
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            !app.player.as_ref().unwrap().pending_luck_sync,
            "no gnome flip, no 134"
        );
        // Entering the gnome radius: false -> true raises the latch.
        app.scene_metrics.has_garden_gnome = true;
        update_player(&mut app, 1.0 / 60.0);
        {
            let p = app.player.as_ref().unwrap();
            assert!(p.luck_state.has_garden_gnome_nearby, "the gnome copy lands");
            assert!(p.pending_luck_sync, "gnome flip queues the 134");
            assert!(!p.luck_needs_sync, "UpdateLuck cleared the latch");
        }
        // Settled: still true on the next tick -> no second 134.
        app.player.as_mut().unwrap().pending_luck_sync = false;
        update_player(&mut app, 1.0 / 60.0);
        assert!(
            !app.player.as_ref().unwrap().pending_luck_sync,
            "steady gnome: no second 134"
        );
        // Leaving the radius: true -> false raises the latch again.
        app.scene_metrics.has_garden_gnome = false;
        update_player(&mut app, 1.0 / 60.0);
        {
            let p = app.player.as_ref().unwrap();
            assert!(!p.luck_state.has_garden_gnome_nearby);
            assert!(p.pending_luck_sync, "gnome flip back queues the 134");
        }
    }

    /// A09-0207 — `Player.cs:24922-24933` precedes the `Main.myPlayer`
    /// map-input block (`:24943-25165`): the dead/ghost early returns in
    /// `update_player_body` skip the map pan/zoom keys, the minimap/style
    /// keys and the wheel zoom, and the queued wheel detents are dropped
    /// instead of leaking into the first respawn tick.
    #[test]
    fn a09_0207_dead_and_ghost_ticks_skip_the_map_controls() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("mapdead".into(), 320, 200);
        app.player = Some(Player::spawn(&app.world));
        app.map = Some(crate::map::WorldMap::new(&app.world));
        {
            let m = app.map.as_mut().unwrap();
            m.open = true;
            m.scale = 8.0;
            m.pos = [20.0, 20.0];
        }
        app.keys.insert(KeyCode::KeyS); // cDown pan
        app.keys.insert(KeyCode::NumpadAdd); // cMapZoomIn
        for (dead, ghost) in [(true, false), (true, true)] {
            {
                let p = app.player.as_mut().unwrap();
                p.dead = dead;
                p.ghost = ghost;
            }
            app.map_wheel_pending = 240.0;
            update_player(&mut app, 1.0 / 60.0);
            let m = app.map.as_ref().unwrap();
            assert_eq!(m.pos, [20.0, 20.0], "dead={dead} ghost={ghost}: no pan");
            assert_eq!(m.scale, 8.0, "dead={dead} ghost={ghost}: no zoom");
            assert_eq!(
                app.map_wheel_pending, 0.0,
                "dead={dead} ghost={ghost}: wheel detents dropped"
            );
        }
        // Not-fullscreen minimap/style keys freeze while dead/ghost too.
        app.map.as_mut().unwrap().open = false;
        app.map_style = 1;
        app.release_map_style = true;
        app.keys.clear();
        app.keys.insert(KeyCode::NumpadAdd);
        app.keys.insert(KeyCode::Tab);
        let minimap_before = app.map.as_ref().unwrap().minimap_scale;
        update_player(&mut app, 1.0 / 60.0); // still dead + ghost
        assert_eq!(app.map_style, 1, "dead/ghost: Tab does not cycle mapStyle");
        assert_eq!(
            app.map.as_ref().unwrap().minimap_scale,
            minimap_before,
            "dead/ghost: minimap zoom frozen"
        );
        // Alive control: the same keys pan and zoom the open map.
        {
            let p = app.player.as_mut().unwrap();
            p.dead = false;
            p.ghost = false;
        }
        app.keys.clear();
        app.keys.insert(KeyCode::KeyS);
        app.keys.insert(KeyCode::NumpadAdd);
        app.map.as_mut().unwrap().open = true;
        app.map_wheel_pending = 240.0;
        update_player(&mut app, 1.0 / 60.0);
        let m = app.map.as_ref().unwrap();
        assert!(m.pos[1] > 20.0, "alive: cDown pans ({:?})", m.pos);
        assert!(m.scale > 8.0, "alive: zoom key + wheel scale up ({})", m.scale);
    }

    /// A09-0389 — `Main.cs:56847-56866,56894-56920`: the fullscreen-map
    /// left-button drag and the scale/pos clamp live in `DrawMap`, outside
    /// the `Player.cs:24946` `!drawingPlayerChat` input gate: with chat open
    /// over the map the drag keeps panning and the clamp keeps applying.
    #[test]
    fn a09_0389_map_drag_and_clamp_run_while_chat_is_open() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("mapchat".into(), 320, 200);
        app.player = Some(Player::spawn(&app.world));
        app.map = Some(crate::map::WorldMap::new(&app.world));
        {
            let m = app.map.as_mut().unwrap();
            m.open = true;
            m.pos = [50.0, 50.0];
        }
        app.mine_down = true;
        app.map_grab = Some([100.0, 100.0]);
        app.mouse_pos = Vec2::new(140.0, 120.0);
        app.chat.open = true; // `Main.drawingPlayerChat`: pan/zoom keys gated
        let scale0 = app.map.as_ref().unwrap().scale;
        let pos0 = app.map.as_ref().unwrap().pos;
        update_player(&mut app, 1.0 / 60.0);
        let d = crate::map::map_drag_delta([40.0, 20.0], scale0);
        let m = app.map.as_ref().unwrap();
        assert_eq!(
            m.pos,
            [pos0[0] + d[0], pos0[1] + d[1]],
            "chat open: the left-button drag still pans the map"
        );
        assert_eq!(app.map_grab, Some([140.0, 120.0]), "the anchor follows the cursor");
        // Clamp still applies while typing: out-of-range scale/pos snap back.
        app.chat.open = false;
        app.mine_down = false;
        app.map_grab = None;
        {
            let m = app.map.as_mut().unwrap();
            m.scale = 1000.0;
            m.pos = [-5000.0, 5000.0];
        }
        app.chat.open = true;
        update_player(&mut app, 1.0 / 60.0);
        let m = app.map.as_ref().unwrap();
        assert!(m.scale <= 31.18, "chat open: scale clamp applies ({})", m.scale);
        assert!(
            m.pos[0] >= 10.0 && m.pos[1] <= 190.0,
            "chat open: pos clamp applies ({:?})",
            m.pos
        );
    }

}
