//! W4-f43 — the town-spawn census tail: the pet-license, town-pet, town-slime,
//! Santa and Princess arms of `Main.UpdateTime_SpawnTownNPCs`
//! (`Main.cs:67383-67957`) plus their unlock sources. The pure census fns
//! stay id-keyed with the RNG draws injected; the W4-f43b SPLICE section at
//! the bottom wires them to the live machine: [`tail_flags_from_world`] reads
//! the World flags, [`spawn_town_tail_unique_data`] is
//! `GiveTownUniqueDataToNPCsThatNeedIt`'s arrival arm on the g10 town-pet
//! kinds, and [`exchange_resident_pet`] is the live-Npc
//! `RerollVariationForNPCType` adapter the a6 license else-arm dispatches
//! (research/138 §12.2's contract, g10-kinds → f43-splice → a6 dispatch).
//! The arrival gates ride [`crate::town_arrival`]'s machine; Santa 142 is a
//! ported kind (`NpcKind::SantaClaus`, `cs_id` 142 — `npc/data.rs`) whose gate
//! sits on that ladder (`NPC.downedFrost && xMas`, `Main.cs:67883-67886`), so
//! only the [`TAIL_KINDS`] splice row is omitted (the pure fns keep him).
//!
//! Census correction: the directive's "town pet slimes (701-707)" does not
//! match this decompile — `NPCID.Count = 697` (`ID/NPCID.cs:12465`) and the
//! town slimes are 670/678-684 (`NPCID.cs:12411-12439`,
//! `Sets.IsTownSlime` = {670, 678, 679, 680, 681, 682, 683, 684}
//! `NPCID.cs:4448`). No NPC ids 701-707 exist.
//!
//! RNG slots (the whole census):
//! * The canSpawn table and the priority ladder draw NOTHING for these arms —
//!   the only `Main.rand` draw inside `UpdateTime_SpawnTownNPCs` is the Party
//!   Girl's `Next(40) == 0` (`Main.cs:67627`), already pinned in
//!   `town_arrival.rs` on `RngKey::UpdateTime`.
//! * The pet-license exchange rolls `Main.rand.Next(variants.Length)` —
//!   `Profiles.VariantNPCProfile.RollVariation` (`GameContent/Profiles.cs:214-217`),
//!   up to 100 draws while the index is unchanged (`NPC.cs:81920-81923`).
//! * The pet/slime/princess NAME roll rides `WorldGen.genRand`, NOT `Main.rand`
//!   (`NPC.cs:7315-7358` → `LanguageManager.cs:431`
//!   `value[random.Next(value.Count)]`; the variant profile's
//!   `GetNameForVariant` `Profiles.cs:219-222`).
//!   Census correction (f43b re-read): `WorldGen.genRand` is an ALIAS for
//!   `Main.rand` (`WorldGen.cs:4349` `public static UnifiedRandom genRand =>
//!   Main.rand;`), not a separate generator — at the arrival site the active
//!   swap is `UpdateTime` (`Main.cs:66994` inside the `UpdateTime` wrapper),
//!   at the exchange site `UpdatePlayers` (research/138 §10.2's precedent).
//!   The wiring passes the caller's active stage stream to both slots; the
//!   pure fns keep them as separate injected closures.
// W4-f43b: the SPLICE section is wired; the pure census fns the wiring does
// not consume yet (Santa's arm — the ladder seats the kind and the id-keyed
// splice row stays out; the ladder-tail/canSpawn tables — the machine spells
// the arms per-kind; the head-id map — the renderer's variant-texture lane)
// stay verbatim + witness-pinned.
// Dead-code hygiene: the pure census helpers below carry per-item
// `#[allow(dead_code)]` + splice TODO instead of a module-wide allow, so the
// compiler still checks the wired adapters.

/// `Player.ItemCheck_UsePetLicenses` (`Player.cs:45824-45838`): the three
/// license items, their town-pet type, the chat key and the net-message data
/// (`-12`/`-13`/`-14`). Order is the C# if-chain order.
// TODO(splice): the a6 license else-arm still dispatches directly; wire this
// table into the live item-use dispatch and drop the allow.
#[allow(dead_code)]
pub(crate) const PET_LICENSE_ARMS: [(u16, i32, &str, i32); 3] = [
    (4829, 637, "Misc.LicenseCatUsed", -12),
    (4830, 638, "Misc.LicenseDogUsed", -13),
    (4910, 656, "Misc.LicenseBunnyUsed", -14),
];

/// `Player.LicenseOrExchangePet`'s gate (`Player.cs:45912`):
/// `ItemTimeIsZero && (!petBoughtFlag || NPC.AnyNPCs(npcType))` — a bought
/// license is only re-usable (as an exchange) while the pet is resident.
/// The caller applies `ApplyItemTime` on success (`:45914`).
// TODO(splice): wire into the a6 license gate and drop the allow.
#[allow(dead_code)]
pub(crate) fn license_gate(item_time_is_zero: bool, pet_bought: bool, any_npcs: bool) -> bool {
    item_time_is_zero && (!pet_bought || any_npcs)
}

/// The outcome of `NPC.UnlockOrExchangePet` (`NPC.cs:81873-81897`). The chat
/// broadcast + `NetMessage.TrySendData(7)` ride the caller's seams; the
/// client arm only requests (`SendData(61, …, netMessageData)` `:81880`).
// TODO(splice): the live dispatch does not consume the pure fn/enum yet;
// drop the allow once the a6 license chain calls `unlock_or_exchange_pet`.
#[allow(dead_code)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PetUseOutcome {
    /// `Main.netMode == 1` and the gate holds (`:81876-81882`): the client
    /// sends the unlock request instead of mutating the flag.
    ClientRequest(i32),
    /// First use (`:81883-81888`): the flag flips true, the license chat key
    /// broadcasts, world flags sync (7).
    Unlocked(&'static str),
    /// Bought + resident + the reroll changed the variation (`:81889-81892`,
    /// `Misc.PetExchangeSuccess`).
    ExchangeSuccess,
    /// Bought + resident + the reroll failed (`:81893-81896`,
    /// `Misc.PetExchangeFail`).
    ExchangeFail,
    /// The client gate failed — nothing happens.
    Nothing,
}

/// `NPC.UnlockOrExchangePet` (`NPC.cs:81873-81897`), single-player + client
/// branches verbatim. `pet_bought` is the C# `ref bool`; `reroll` runs only
/// on the bought-and-resident exchange arm (`RerollVariationForNPCType`,
/// `:81889`). The server broadcast arm (`netMode == 2`) folds into the
/// single-player flag write — the port is single-player.
// TODO(splice): not yet consumed by the live dispatch; drop the allow once
// the a6 license chain routes through it.
#[allow(dead_code)]
pub(crate) fn unlock_or_exchange_pet(
    net_mode: i32,
    pet_bought: &mut bool,
    any_npcs: bool,
    text_key: &'static str,
    net_message_data: i32,
    reroll: impl FnOnce() -> bool,
) -> PetUseOutcome {
    if net_mode == 1 {
        // `:81876-81882`.
        if !*pet_bought || any_npcs {
            return PetUseOutcome::ClientRequest(net_message_data);
        }
        return PetUseOutcome::Nothing;
    }
    if !*pet_bought {
        // `:81883-81888`.
        *pet_bought = true;
        return PetUseOutcome::Unlocked(text_key);
    }
    // `:81889-81896`.
    if reroll() {
        PetUseOutcome::ExchangeSuccess
    } else {
        PetUseOutcome::ExchangeFail
    }
}

/// `NPC.RerollVariation`'s roll loop (`NPC.cs:81912-81941`): up to 100 draws
/// of `profile.RollVariation()` while the index is unchanged
/// (`while (num2++ < 100 && townNpcVariationIndex == num)` `:81920`). Returns
/// the new index, or `None` when every draw repeated the old one (the
/// `PetExchangeFail` arm). On success the caller also writes
/// `GivenName = profile.GetNameForVariant` (a `WorldGen.genRand` draw —
/// [`name_category_for`]) and `life = lifeMax` (`:81928-81929`); the
/// PetExchange particle + `TrySendData(56)` are the caller's seams.
///
/// `roll` is `Main.rand.Next(variant_count)`
/// (`Profiles.cs:214-217` — the ONLY `Main.rand` slot in the license chain).
pub(crate) fn reroll_variation(
    current: i32,
    variant_count: i32,
    roll: &mut dyn FnMut(i32) -> i32,
) -> Option<i32> {
    let mut index = current;
    // `num2++ < 100` — at most 100 body rolls; the unchanged check gates each.
    for _ in 0..100 {
        if index != current {
            break;
        }
        index = roll(variant_count);
    }
    // `:81924-81927` — unchanged after the loop = failure.
    if index == current {
        None
    } else {
        Some(index)
    }
}

/// `NPC.RerollVariationForNPCType` (`NPC.cs:81899-81910`): the FIRST active
/// NPC of the type rerolls; no resident = `false`. The caller scans its own
/// roster in slot order (the C# walks `Main.npc[0..maxNPCs]`).
pub(crate) fn reroll_variation_for_npc_type(
    residents: &mut [PetVariationSlot],
    npc_type: i32,
    roll: &mut dyn FnMut(i32) -> i32,
) -> bool {
    for slot in residents.iter_mut() {
        if slot.active && slot.npc_type == npc_type {
            // `:81906` — one resident only, then return.
            if !has_town_profile(npc_type) {
                // `:81914-81917` — no profile = failure.
                return false;
            }
            // The VariantNPCProfile rolls `Main.rand.Next(6)`
            // (`Profiles.cs:216`); every other profile is a
            // Legacy/Stacked/Transformable one whose RollVariation returns
            // the constant 0 (`Profiles.cs:21`/`:85`) — so a legacy-type
            // exchange succeeds only from a non-zero index.
            let mut legacy_roll = |_: i32| 0;
            let roller: &mut dyn FnMut(i32) -> i32 = match variant_count_for(npc_type) {
                Some(_) => roll,
                None => &mut legacy_roll,
            };
            let variant_count = variant_count_for(npc_type).unwrap_or(1);
            let Some(new_index) = reroll_variation(slot.variation_index, variant_count, roller)
            else {
                return false;
            };
            slot.variation_index = new_index;
            // `:81929` — the exchange heals to full.
            slot.life = slot.life_max;
            return true;
        }
    }
    false
}

/// The minimal `NPC` slice `RerollVariationForNPCType` touches — the wiring
/// lane maps it onto `Npc` (`variation_index`, `hp`/`max_hp`, `given_name`).
pub(crate) struct PetVariationSlot {
    pub(crate) active: bool,
    pub(crate) npc_type: i32,
    pub(crate) variation_index: i32,
    pub(crate) life: i32,
    pub(crate) life_max: i32,
}

/// `TownNPCProfiles`' variant rosters (`GameContent/TownNPCProfiles.cs:138-148`):
/// the texture-name order IS the variation-index order.
pub(crate) const CAT_VARIANTS: [&str; 6] = [
    "Siamese",
    "Black",
    "OrangeTabby",
    "RussianBlue",
    "Silver",
    "White",
];
pub(crate) const DOG_VARIANTS: [&str; 6] = [
    "Labrador",
    "PitBull",
    "Beagle",
    "Corgi",
    "Dalmation",
    "Husky",
];
pub(crate) const BUNNY_VARIANTS: [&str; 6] = [
    "White",
    "Angora",
    "Dutch",
    "Flemish",
    "Lop",
    "Silver",
];

/// The head-texture ids per variation (`TownNPCProfiles.cs:11-15`):
/// Cat 27-32, Dog 33-38, Bunny 39-44 (`GetHeadTextureIndex`,
/// `Profiles.cs:238-241`).
// TODO(splice): the renderer's variant-texture lane does not consume this
// head-id map yet; drop the allow when it does.
#[allow(dead_code)]
pub(crate) fn pet_head_index(npc_type: i32, variation: i32) -> Option<i32> {
    let base = match npc_type {
        637 => 27,
        638 => 33,
        656 => 39,
        _ => return None,
    };
    if (0..6).contains(&variation) {
        Some(base + variation)
    } else {
        None
    }
}

/// The variant count for `RollVariation` — only the three license pets have
/// a `VariantNPCProfile`; everything else (the town slimes'
/// `LegacyNPCProfile`, `Profiles.cs:83-86`) rolls the constant 0.
pub(crate) fn variant_count_for(npc_type: i32) -> Option<i32> {
    match npc_type {
        637 | 638 | 656 => Some(6),
        _ => None,
    }
}

/// `TownNPCProfiles._townNPCProfiles`' key set
/// (`GameContent/TownNPCProfiles.cs:19-181`) — `GetProfile`'s success gate
/// for `RerollVariation` (`NPC.cs:81914-81917`). 40 entries: the 26 town
/// humans + OldMan/SkeletonMerchant/TravelingMerchant + the 3 license pets
/// + the 8 town slimes.
pub(crate) fn has_town_profile(npc_type: i32) -> bool {
    matches!(
        npc_type,
        22 | 20
            | 19
            | 107
            | 160
            | 208
            | 228
            | 550
            | 369
            | 54
            | 209
            | 38
            | 207
            | 588
            | 124
            | 17
            | 18
            | 227
            | 229
            | 142
            | 178
            | 353
            | 441
            | 108
            | 663
            | 633
            | 37
            | 453
            | 368
            | 637
            | 638
            | 656
            | 670
            | 678
            | 679
            | 680
            | 681
            | 682
            | 683
            | 684
    )
}

/// The name category `getNewNPCNameInner` / `GetNameForVariant` draw from
/// (`NPC.cs:7315-7358`, `Profiles.cs:219-222`): the license pets key on the
/// CURRENT variation, the town slimes on their fixed colour, the Princess on
/// the plain category. The draw itself is
/// `WorldGen.genRand.Next(category_count)` (`LanguageManager.cs:431`) — the
/// SAME active `Main.rand` as the variation roll (`WorldGen.cs:4349`), not a
/// separate stream. Unknown types name `""`
/// (`NPC.cs:7357`).
pub(crate) fn name_category_for(npc_type: i32, variation: i32) -> Option<String> {
    let variants: &[&str] = match npc_type {
        637 => &CAT_VARIANTS,
        638 => &DOG_VARIANTS,
        656 => &BUNNY_VARIANTS,
        663 => return Some("PrincessNames".into()),
        670 => return Some("SlimeNames_Blue".into()),
        678 => return Some("SlimeNames_Green".into()),
        679 => return Some("SlimeNames_Old".into()),
        680 => return Some("SlimeNames_Purple".into()),
        681 => return Some("SlimeNames_Rainbow".into()),
        682 => return Some("SlimeNames_Red".into()),
        683 => return Some("SlimeNames_Yellow".into()),
        684 => return Some("SlimeNames_Copper".into()),
        _ => return None,
    };
    let v = variants.get(variation as usize)?;
    let base = match npc_type {
        637 => "CatNames",
        638 => "DogNames",
        _ => "BunnyNames",
    };
    Some(format!("{base}_{v}"))
}

/// The unlock/season flags the tail arms read. The `bought*` trio is
/// `NPC.boughtCat/Dog/Bunny` (`NPC.cs:6315-6319`); the slime flags are
/// `NPC.unlockedSlime*Spawn`. W4-f43b: the World fields carry all eleven
/// (a6's bought trio + f43's six slime-flag widening); the `.wld` reader
/// owns them (`flags.rs` v217/v250/v261 — the old `r.skip(3)` load gap is
/// closed) and [`tail_flags_from_world`] assembles this struct for the
/// arrival machine.
#[derive(Debug, Default, Clone, Copy)]
// TODO(splice): several fields are read only by the pure census fns
// (`tail_can_spawn`/`santa_ladder_arm`/`pet_slime_princess_ladder_tail`) until
// they are spliced into the live ladder; drop the allow then.
#[allow(dead_code)]
pub(crate) struct TailFlags {
    pub(crate) bought_cat: bool,
    pub(crate) bought_dog: bool,
    pub(crate) bought_bunny: bool,
    pub(crate) unlocked_slime_blue: bool,
    pub(crate) unlocked_slime_green: bool,
    pub(crate) unlocked_slime_old: bool,
    pub(crate) unlocked_slime_purple: bool,
    pub(crate) unlocked_slime_rainbow: bool,
    pub(crate) unlocked_slime_red: bool,
    pub(crate) unlocked_slime_yellow: bool,
    pub(crate) unlocked_slime_copper: bool,
    /// `BirthdayParty.GenuineParty` (`Main.cs:67636`) — flag8's first term.
    pub(crate) genuine_party: bool,
    /// `NPC.downedFrost` (`Main.cs:67693`).
    pub(crate) downed_frost: bool,
    /// `Main.xMas` — `tr_core::season::check_xmas` (`Main.cs:13387-13408`)
    /// over the caller's injected local date.
    pub(crate) x_mas: bool,
    /// `NPC.unlockedPrincessSpawn` (`Main.cs:67790-67793`).
    pub(crate) unlocked_princess: bool,
    /// `Main.tenthAnniversaryWorld` (`Main.cs:67786`).
    pub(crate) tenth_anniversary: bool,
    /// `Main.getGoodWorld` (`Main.cs:67786`).
    pub(crate) get_good_world: bool,
}

/// The Princess's flag9 roster (`Main.cs:67785`): EVERY one of the 24
/// non-pet, non-Santa, non-OldMan town types resident — `num2..num27` minus
/// `num7` (OldMan 37) and `num13` (Santa 142). The type order below is the
/// C# `num` order, not the id order.
pub(crate) const PRINCESS_ROSTER: [i32; 24] = [
    17, 18, 20, 19, 22, 38, 54, 108, 107, 124, 160, 178, 207, 208, 209, 227, 228, 229, 353, 369,
    441, 550, 588, 633,
];

/// `flag9` (`Main.cs:67785-67793`): all 24 residents, OR the tenth-anniversary
/// world (unless getGoodWorld), OR the debug unlock. Zero RNG.
pub(crate) fn princess_flag9(
    flags: &TailFlags,
    count: &dyn Fn(i32) -> i32,
) -> bool {
    // `:67785` — the 24-term conjunction.
    let mut flag9 = PRINCESS_ROSTER.iter().all(|t| count(*t) > 0);
    // `:67786-67789`.
    if flags.tenth_anniversary && !flags.get_good_world {
        flag9 = true;
    }
    // `:67790-67793`.
    if flags.unlocked_princess {
        flag9 = true;
    }
    flag9
}

/// The unclaimed `townNPCCanSpawn` arms, in the C# write order: Santa
/// (`Main.cs:67693-67696`), the three license pets (`:67741-67752`), the
/// eight town slimes (`:67753-67784`) and the Princess (`:67794-67797`).
/// Every arm is `condition && numN < 1`; `count` is the per-type live
/// resident count (`num28..num39`, `:67560-67607`). Zero RNG.
// TODO(splice): the live machine spells the arms per-kind; drop the allow
// when this table is spliced.
#[allow(dead_code)]
pub(crate) fn tail_can_spawn(
    flags: &TailFlags,
    count: &dyn Fn(i32) -> i32,
) -> [(i32, bool); 13] {
    // `:67636-67640` — flag8 = GenuineParty || unlockedSlimeGreenSpawn.
    let flag8 = flags.genuine_party || flags.unlocked_slime_green;
    let flag9 = princess_flag9(flags, count);
    [
        // `:67693-67696` — downedFrost && num13 < 1 && Main.xMas.
        (142, flags.downed_frost && count(142) < 1 && flags.x_mas),
        // `:67741-67744`.
        (637, flags.bought_cat && count(637) < 1),
        // `:67745-67748`.
        (638, flags.bought_dog && count(638) < 1),
        // `:67749-67752`.
        (656, flags.bought_bunny && count(656) < 1),
        // `:67753-67756`.
        (670, flags.unlocked_slime_blue && count(670) < 1),
        // `:67757-67760` — flag8.
        (678, flag8 && count(678) < 1),
        // `:67761-67764`.
        (679, flags.unlocked_slime_old && count(679) < 1),
        // `:67765-67768`.
        (680, flags.unlocked_slime_purple && count(680) < 1),
        // `:67769-67772`.
        (681, flags.unlocked_slime_rainbow && count(681) < 1),
        // `:67773-67776`.
        (682, flags.unlocked_slime_red && count(682) < 1),
        // `:67777-67780`.
        (683, flags.unlocked_slime_yellow && count(683) < 1),
        // `:67781-67784`.
        (684, flags.unlocked_slime_copper && count(684) < 1),
        // `:67794-67797` — flag9 && num39 < 1.
        (663, flag9 && count(663) < 1),
    ]
}

/// The Santa ladder arm (`Main.cs:67883-67886`): splices AFTER the Party Girl
/// arm (`:67879-67882`) and BEFORE the Bartender arm (`:67887-67890`) of the
/// existing ladder. `current` is `num42` — a non-zero pick passes through.
// TODO(splice): Santa's arm rides `town_arrival`'s ladder; drop the allow when
// this pure row is wired.
#[allow(dead_code)]
pub(crate) fn santa_ladder_arm(
    current: i32,
    flags: &TailFlags,
    count: &dyn Fn(i32) -> i32,
) -> i32 {
    if current == 0 && flags.downed_frost && count(142) < 1 && flags.x_mas {
        return 142;
    }
    current
}

/// The pet/slime/Princess ladder tail (`Main.cs:67907-67954`): splices AFTER
/// the Zoologist arm (`:67903-67906`) — the last arm before
/// `WorldGen.prioritizedTownNPCType = num42` (`:67955`). The order is the C#
/// one and is NOT the canSpawn order: Princess, Copper, Blue, Green, Old,
/// Purple, RED, YELLOW, RAINBOW, Bunny, Cat, Dog. Zero RNG.
// TODO(splice): the live ladder spells the arms per-kind; drop the allow when
// this pure rows table is spliced.
#[allow(dead_code)]
pub(crate) fn pet_slime_princess_ladder_tail(
    current: i32,
    flags: &TailFlags,
    count: &dyn Fn(i32) -> i32,
) -> i32 {
    let mut num42 = current;
    let flag8 = flags.genuine_party || flags.unlocked_slime_green;
    let flag9 = princess_flag9(flags, count);
    // `:67907-67910` — the Princess leads the tail.
    if num42 == 0 && flag9 && count(663) < 1 {
        num42 = 663;
    }
    // `:67911-67914`.
    if num42 == 0 && flags.unlocked_slime_copper && count(684) < 1 {
        num42 = 684;
    }
    // `:67915-67918`.
    if num42 == 0 && flags.unlocked_slime_blue && count(670) < 1 {
        num42 = 670;
    }
    // `:67919-67922` — flag8.
    if num42 == 0 && flag8 && count(678) < 1 {
        num42 = 678;
    }
    // `:67923-67926`.
    if num42 == 0 && flags.unlocked_slime_old && count(679) < 1 {
        num42 = 679;
    }
    // `:67927-67930`.
    if num42 == 0 && flags.unlocked_slime_purple && count(680) < 1 {
        num42 = 680;
    }
    // `:67931-67934` — Red BEFORE Yellow and Rainbow (the canSpawn table
    // writes Rainbow first; the ladder does not).
    if num42 == 0 && flags.unlocked_slime_red && count(682) < 1 {
        num42 = 682;
    }
    // `:67935-67938`.
    if num42 == 0 && flags.unlocked_slime_yellow && count(683) < 1 {
        num42 = 683;
    }
    // `:67939-67942`.
    if num42 == 0 && flags.unlocked_slime_rainbow && count(681) < 1 {
        num42 = 681;
    }
    // `:67943-67946`.
    if num42 == 0 && flags.bought_bunny && count(656) < 1 {
        num42 = 656;
    }
    // `:67947-67950`.
    if num42 == 0 && flags.bought_cat && count(637) < 1 {
        num42 = 637;
    }
    // `:67951-67954`.
    if num42 == 0 && flags.bought_dog && count(638) < 1 {
        num42 = 638;
    }
    num42
}

// ---------------------------------------------------------------------------
// W4-f43b SPLICE — the wiring surface (research/138 §12.2's contract, leg 2).
// The pure fns above stay id-keyed; these adapters bind them to the live
// World / Npc / language manager on the g10 town-pet kinds.
// ---------------------------------------------------------------------------

use crate::npc::{Npc, NpcKind};
use tr_core::UnifiedRandom;

/// The g10 town-pet kinds in the tail's id order — the `NpcKind` twin of the
/// 13 census arms minus Santa 142: this table stays an id-keyed splice lane,
/// while Santa is a real kind (`NpcKind::SantaClaus`, `cs_id` 142) whose
/// arrival gate [`crate::town_arrival`]'s ladder already carries
/// (`NPC.downedFrost && xMas`, `Main.cs:67883-67886`) and whose
/// [`tail_can_spawn`]/[`santa_ladder_arm`] rows stay pure-fn-only. The
/// Princess 663 already rides the 21-kind ladder; her flag9 widens below.
// TODO(splice): the id-keyed splice lane is not wired yet; drop the allow
// once `TAIL_KINDS`/`tail_kind` are consumed in production.
#[allow(dead_code)]
pub(crate) const TAIL_KINDS: [(i32, NpcKind); 11] = [
    (637, NpcKind::TownCat),
    (638, NpcKind::TownDog),
    (656, NpcKind::TownBunny),
    (670, NpcKind::TownSlimeBlue),
    (678, NpcKind::TownSlimeGreen),
    (679, NpcKind::TownSlimeOld),
    (680, NpcKind::TownSlimePurple),
    (681, NpcKind::TownSlimeRainbow),
    (682, NpcKind::TownSlimeRed),
    (683, NpcKind::TownSlimeYellow),
    (684, NpcKind::TownSlimeCopper),
];

/// The `NpcKind` for a tail net id (the [`TAIL_KINDS`] lookup).
// TODO(splice): test-only until the splice lane consumes it; drop the allow.
#[allow(dead_code)]
pub(crate) fn tail_kind(npc_type: i32) -> Option<NpcKind> {
    TAIL_KINDS
        .iter()
        .find(|(id, _)| *id == npc_type)
        .map(|(_, kind)| *kind)
}

/// [`TailFlags`] from the live World + the caller's season/party inputs.
/// `genuine_party` is `BirthdayParty.GenuineParty`
/// (`app.world_events.genuine_party`); `x_mas` is
/// `tr_core::season::check_xmas(month, day, …)` over the injected local date +
/// the two force flags (`Main.cs:13387-13408` — the endlessChristmas micro seed
/// is `forceXMasForever`, `WorldGen.cs:558-561`); the anniversary/getGoodWorld
/// pair reads the classic seed flags
/// (`Main.tenthAnniversaryWorld`/`Main.getGoodWorld`, `Main.cs:67786`).
pub(crate) fn tail_flags_from_world(
    world: &tr_core::world::World,
    genuine_party: bool,
    x_mas: bool,
) -> TailFlags {
    TailFlags {
        bought_cat: world.bought_cat,
        bought_dog: world.bought_dog,
        bought_bunny: world.bought_bunny,
        unlocked_slime_blue: world.unlocked_slime_blue_spawn,
        unlocked_slime_green: world.unlocked_slime_green_spawn,
        unlocked_slime_old: world.unlocked_slime_old_spawn,
        unlocked_slime_purple: world.unlocked_slime_purple_spawn,
        unlocked_slime_rainbow: world.unlocked_slime_rainbow_spawn,
        unlocked_slime_red: world.unlocked_slime_red_spawn,
        unlocked_slime_yellow: world.unlocked_slime_yellow_spawn,
        unlocked_slime_copper: world.unlocked_slime_copper_spawn,
        genuine_party,
        downed_frost: world.downed_frost,
        x_mas,
        unlocked_princess: world.unlocked_princess,
        tenth_anniversary: world
            .seeds
            .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
        get_good_world: world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
    }
}

/// The live resident count by vanilla net id — `Main.cs:67448-67610`'s
/// `num2..num39` walk (`active && townNPC` per type; the port's `hp > 0`
/// stands in for `active`, and `kind.net_id()` for `type`).
pub(crate) fn resident_count_by_id(npcs: &[Npc], npc_type: i32) -> i32 {
    npcs.iter()
        .filter(|n| n.hp > 0 && n.kind.net_id() == npc_type)
        .count() as i32
}

/// `NPC.getNewNPCNameInner` (`NPC.cs:7315-7358`) — the FULL type→category
/// switch, not just the census tail's pets/slimes/Princess slice
/// ([`name_category_for`]): every housed town type names from its own
/// category; unknown types name `""` (`:7357`). The draw itself is
/// `Language.RandomFromCategory(category, WorldGen.genRand)` —
/// `WorldGen.genRand` is an alias for the ACTIVE `Main.rand`
/// (`WorldGen.cs:4349`), so the caller passes its stage stream.
pub(crate) fn town_name_category(npc_type: i32) -> Option<&'static str> {
    Some(match npc_type {
        17 => "MerchantNames",
        18 => "NurseNames",
        19 => "ArmsDealerNames",
        20 => "DryadNames",
        22 => "GuideNames",
        38 => "DemolitionistNames",
        54 => "ClothierNames",
        107 => "GoblinTinkererNames",
        108 => "WizardNames",
        124 => "MechanicNames",
        160 => "TruffleNames",
        178 => "SteampunkerNames",
        207 => "DyeTraderNames",
        208 => "PartyGirlNames",
        209 => "CyborgNames",
        227 => "PainterNames",
        228 => "WitchDoctorNames",
        229 => "PirateNames",
        353 => "StylistNames",
        368 => "TravelingMerchantNames",
        369 => "AnglerNames",
        453 => "SkeletonMerchantNames",
        441 => "TaxCollectorNames",
        550 => "BartenderNames",
        588 => "GolferNames",
        633 => "BestiaryGirlNames",
        663 => "PrincessNames",
        _ => return None,
    })
}

/// One `Language.RandomFromCategory(category, rng)` draw
/// (`LanguageManager.cs:425-432`): `rng.Next(value.Count)` then the indexed
/// entry. An unknown category names `"<category>.RANDOM"` (`:429` — the
/// port's `lang::random_from_category` carries the same fallback); the
/// C# would throw on an EMPTY category's `Next(0)`, the port's manager
/// answers `.RANDOM` without a draw (recorded deviation — no shipped
/// category is empty).
fn draw_category_name(category: &str, rng: &mut UnifiedRandom) -> String {
    let size = crate::lang::category_size(category);
    if size == 0 {
        return format!("{category}.RANDOM");
    }
    let index = rng.next_max(size as i32) as usize;
    crate::lang::random_from_category(category, index)
}

/// `NPC.GiveTownUniqueDataToNPCsThatNeedIt` (`NPC.cs:81818-81835`) — the
/// arrival arm `NewNPC` runs for every `isLikeATownNPC` (`:81748`):
/// 1. `GivenName = getNewNPCName(Type)` (`:81823`) — the plain-category
///    genRand draw (the pets draw their VARIANT-0 category here,
///    `NPC.cs:7316-7318`).
/// 2. With a `TownNPCProfiles` entry (`:81824-81828`):
///    `townNpcVariationIndex = profile.RollVariation()` — the
///    `Main.rand.Next(6)` VariantNPCProfile draw for the three license
///    pets, the constant 0 for every Legacy/Stacked/Transformable profile
///    (ZERO draws) — then `GivenName = profile.GetNameForVariant(npc)`,
///    a SECOND genRand draw on the rolled variant's category.
/// 3. `ShimmeredTownNPCs[Type]` forces variation 1 (`:81829-81832`).
/// 4. `nPC.needsUniqueInfoUpdate = true` (`:81833`) — the client's `56`
///    request gate (`TrySyncingUniqueTownNPCData`, `NPC.cs:91798-91805`,
///    A02-0022); the send itself lives in `netglue`'s `23` recreate arm.
///
/// `rng` is the ACTIVE stage stream at the spawn site — the C#
/// `UpdateTime_SpawnTownNPCs` → `SpawnTownNPC` → `NewNPC` chain runs under
/// the `UpdateTime` swap (`Main.cs:18075`/`:66658`), and `WorldGen.genRand`
/// aliases that same `Main.rand` (`WorldGen.cs:4349`), so BOTH the
/// variation roll and the name draws ride ONE stream here (the f43 census
/// note's "different stream" reading corrected — same generator, same
/// swap).
pub(crate) fn spawn_town_tail_unique_data(
    npc: &mut Npc,
    shimmered: bool,
    rng: &mut UnifiedRandom,
) {
    if !npc.kind.is_town_npc_like() {
        return; // `:81821` — the isLikeATownNPC gate.
    }
    let npc_type = npc.kind.net_id();
    // `:81823` — the plain-category name (pets: variant 0's category).
    if let Some(category) =
        name_category_for(npc_type, 0).or_else(|| town_name_category(npc_type).map(str::to_string))
    {
        npc.given_name = draw_category_name(&category, rng);
    } else {
        npc.given_name = String::new(); // `NPC.cs:7357` — unknown types "".
    }
    if has_town_profile(npc_type) {
        // `:81826` — RollVariation: Next(6) for the VariantNPCProfile trio,
        // the constant 0 (no draw) for every other profile.
        npc.variation_index = match variant_count_for(npc_type) {
            Some(count) => rng.next_max(count),
            None => 0,
        };
        // `:81827` — GetNameForVariant: the pets key on the ROLLED variant
        // (`Profiles.cs:219-222`), every other profile re-draws the plain
        // category (`Profiles.cs:88-91`/`:144-147` → `getNewNPCName` —
        // the slimes' colour categories included).
        let category = match variant_count_for(npc_type) {
            Some(_) => name_category_for(npc_type, npc.variation_index),
            None => name_category_for(npc_type, 0)
                .or_else(|| town_name_category(npc_type).map(str::to_string)),
        };
        if let Some(category) = category {
            npc.given_name = draw_category_name(&category, rng);
        }
    }
    if shimmered {
        // `:81829-81832`.
        npc.variation_index = 1;
    }
    // `:81833` — `nPC.needsUniqueInfoUpdate = true` (A02-0022).
    npc.needs_unique_info_update = true;
}

/// The live-Npc [`PetVariationSlot`] adapter — the scan/roll split the
/// research/138 §12.2 hunk names: the FIRST active resident of the type is
/// snapshotted (`NPC.cs:81901-81907`'s slot-order walk), the pure
/// [`reroll_variation_for_npc_type`] runs on the one-slot roster, and the
/// result writes back. On success the C# also re-names
/// (`GivenName = profile.GetNameForVariant`, `:81928` — a genRand draw on
/// the NEW variant's category) and heals (`life = lifeMax`, `:81929` — the
/// pure fn already heals the slot). The SP PetExchange burst
/// (`:81930-81938`, `netMode != 1`) is g10's kept half —
/// `npc_pet_exchange.rs::spawn_pet_exchange_burst` (13 gores × 8 draws =
/// 104 on the SAME stage stream, after the re-name; batch-L keep-one
/// composition, research/360 §3: g10 keeps the gore burst f43 leaves to
/// the caller). `gore` is `None` on a headless caller (the 104 draws then
/// do not run — the witness convention); the production caller passes
/// `app.gore` + `app.world`. `TrySendData(56)` (`:81939`) is MP-only,
/// folded out.
///
/// `roll_rng` is the use-context `Main.rand` — `RngKey::UpdatePlayers`
/// (research/138 §10.2's precedent); the name draw rides the SAME stream
/// (`WorldGen.genRand` aliases the active `Main.rand`,
/// `WorldGen.cs:4349`).
pub(crate) fn exchange_resident_pet(
    npcs: &mut [Npc],
    npc_type: i32,
    roll_rng: &mut UnifiedRandom,
    gore: Option<(&mut tr_core::gore::GorePool, &tr_core::World)>,
) -> bool {
    // `:81901-81907` — the first active resident wins; none = false.
    let Some(idx) = npcs
        .iter()
        .position(|n| n.hp > 0 && n.kind.net_id() == npc_type)
    else {
        return false;
    };
    let npc = &mut npcs[idx];
    let mut slot = [PetVariationSlot {
        active: true,
        npc_type,
        variation_index: npc.variation_index,
        life: npc.hp,
        life_max: npc.max_hp,
    }];
    let success = reroll_variation_for_npc_type(&mut slot, npc_type, &mut |n| {
        roll_rng.next_max(n)
    });
    if success {
        npc.variation_index = slot[0].variation_index;
        npc.hp = slot[0].life; // `:81929` — the heal.
        // `:81928` — GetNameForVariant on the NEW variation (the pets) or
        // the plain category (every other profile — the slimes' colour
        // categories included, `Profiles.cs:88-91` → `getNewNPCName`).
        let category = match variant_count_for(npc_type) {
            Some(_) => name_category_for(npc_type, npc.variation_index),
            None => name_category_for(npc_type, 0)
                .or_else(|| town_name_category(npc_type).map(str::to_string)),
        };
        if let Some(category) = category {
            npc.given_name = draw_category_name(&category, roll_rng);
        }
        // `:81930-81938` — the SP PetExchange burst (g10's kept half, the
        // batch-L keep-one): AFTER the re-name/heal, on the same stream.
        if let Some((pool, world)) = gore {
            let (cx, cy) = npc.center();
            crate::npc_pet_exchange::spawn_pet_exchange_burst(
                pool,
                world,
                glam::Vec2::new(cx, cy),
                glam::Vec2::new(npc.vx, npc.vy),
                roll_rng,
            );
        }
    }
    success
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_residents(_: i32) -> i32 {
        0
    }

    /// `Player.cs:45912`: the license gate — item time zero AND (unbought OR
    /// the pet is resident).
    #[test]
    fn the_license_gate_wants_zero_item_time_and_a_resident_for_exchanges() {
        assert!(license_gate(true, false, false), "first use, no pet yet");
        assert!(!license_gate(false, false, false), "item time blocks");
        assert!(!license_gate(true, true, false), "bought, pet gone");
        assert!(license_gate(true, true, true), "bought + resident = exchange");
    }

    /// `NPC.cs:81873-81897`: first use flips the flag and broadcasts the
    /// license key; the exchange arms ride the reroll result; the client
    /// only requests.
    #[test]
    fn the_unlock_or_exchange_branches_follow_the_csharp() {
        let mut bought = false;
        assert_eq!(
            unlock_or_exchange_pet(0, &mut bought, false, "Misc.LicenseCatUsed", -12, || false),
            PetUseOutcome::Unlocked("Misc.LicenseCatUsed")
        );
        assert!(bought, "the ref flag flipped");
        assert_eq!(
            unlock_or_exchange_pet(0, &mut bought, true, "Misc.LicenseCatUsed", -12, || true),
            PetUseOutcome::ExchangeSuccess
        );
        assert_eq!(
            unlock_or_exchange_pet(0, &mut bought, true, "Misc.LicenseCatUsed", -12, || false),
            PetUseOutcome::ExchangeFail
        );
        // The client arm never mutates the flag (`:81876-81882`).
        let mut client_flag = false;
        assert_eq!(
            unlock_or_exchange_pet(1, &mut client_flag, false, "k", -13, || true),
            PetUseOutcome::ClientRequest(-13)
        );
        assert!(!client_flag);
        assert_eq!(
            unlock_or_exchange_pet(1, &mut client_flag, false, "k", -13, || true),
            PetUseOutcome::ClientRequest(-13)
        );
        let mut bought_gone = true;
        assert_eq!(
            unlock_or_exchange_pet(1, &mut bought_gone, false, "k", -13, || true),
            PetUseOutcome::Nothing
        );
    }

    /// `NPC.cs:81920-81927`: the reroll draws at most 100 times and fails
    /// when every draw repeats the old index. The draw is
    /// `Main.rand.Next(6)` (`Profiles.cs:216`) — the injected slot.
    #[test]
    fn the_reroll_loop_caps_at_one_hundred_draws() {
        let mut draws = 0;
        let got = reroll_variation(2, 6, &mut |n| {
            draws += 1;
            assert_eq!(n, 6, "Next(variants.Length)");
            2
        });
        assert_eq!(got, None, "a constant roll never changes the index");
        assert_eq!(draws, 100, "the num2++ < 100 cap");
        // An immediate change draws exactly once.
        let mut draws = 0;
        let got = reroll_variation(2, 6, &mut |_| {
            draws += 1;
            4
        });
        assert_eq!(got, Some(4));
        assert_eq!(draws, 1);
        // A change on the 100th draw still succeeds.
        let mut draws = 0;
        let got = reroll_variation(0, 6, &mut |_| {
            draws += 1;
            if draws == 100 {
                1
            } else {
                0
            }
        });
        assert_eq!(got, Some(1));
        assert_eq!(draws, 100);
    }

    /// `TownNPCProfiles.cs:138-148` + `:11-15`: six variants per license
    /// pet, head ids 27-32 / 33-38 / 39-44 in variant order.
    #[test]
    fn the_variant_rosters_and_head_ids_match_the_profiles() {
        assert_eq!(CAT_VARIANTS[0], "Siamese");
        assert_eq!(DOG_VARIANTS[4], "Dalmation");
        assert_eq!(BUNNY_VARIANTS[5], "Silver");
        assert_eq!(pet_head_index(637, 0), Some(27));
        assert_eq!(pet_head_index(637, 5), Some(32));
        assert_eq!(pet_head_index(638, 0), Some(33));
        assert_eq!(pet_head_index(656, 5), Some(44));
        assert_eq!(pet_head_index(656, 6), None);
        assert_eq!(pet_head_index(670, 0), None, "slimes have no variant heads");
        assert_eq!(variant_count_for(637), Some(6));
        assert_eq!(variant_count_for(670), None, "LegacyNPCProfile rolls 0");
    }

    /// `NPC.cs:7315-7358` + `Profiles.cs:219-222`: the name category keys on
    /// the variation for the pets, on the colour for the slimes.
    #[test]
    fn the_name_categories_key_on_the_variation() {
        assert_eq!(
            name_category_for(637, 2).as_deref(),
            Some("CatNames_OrangeTabby")
        );
        assert_eq!(name_category_for(638, 0).as_deref(), Some("DogNames_Labrador"));
        assert_eq!(name_category_for(656, 1).as_deref(), Some("BunnyNames_Angora"));
        assert_eq!(name_category_for(670, 0).as_deref(), Some("SlimeNames_Blue"));
        assert_eq!(name_category_for(684, 0).as_deref(), Some("SlimeNames_Copper"));
        assert_eq!(name_category_for(663, 0).as_deref(), Some("PrincessNames"));
        assert_eq!(name_category_for(637, 6), None);
        assert_eq!(name_category_for(22, 0), None, "the Guide names elsewhere");
    }

    /// `NPC.cs:81899-81910`: the FIRST resident of the type rerolls and
    /// heals to full; a second resident is untouched; no resident = false.
    #[test]
    fn the_exchange_rerolls_the_first_resident_only() {
        let mut roster = [
            PetVariationSlot { active: true, npc_type: 637, variation_index: 1, life: 10, life_max: 100 },
            PetVariationSlot { active: true, npc_type: 637, variation_index: 1, life: 20, life_max: 100 },
        ];
        assert!(reroll_variation_for_npc_type(&mut roster, 637, &mut |_| 3));
        assert_eq!(roster[0].variation_index, 3);
        assert_eq!(roster[0].life, 100, "life = lifeMax (:81929)");
        assert_eq!(roster[1].variation_index, 1, "the second copy waits");
        assert_eq!(roster[1].life, 20);
        assert!(!reroll_variation_for_npc_type(&mut roster, 638, &mut |_| 3));
        // A town slime has a LegacyNPCProfile (constant-0 roll): from index
        // 0 the exchange always fails, from a non-zero index it resets to 0.
        let mut slimes = [PetVariationSlot {
            active: true, npc_type: 670, variation_index: 0, life: 5, life_max: 50,
        }];
        assert!(!reroll_variation_for_npc_type(&mut slimes, 670, &mut |_| 1));
        slimes[0].variation_index = 1;
        assert!(reroll_variation_for_npc_type(&mut slimes, 670, &mut |_| 99));
        assert_eq!(slimes[0].variation_index, 0, "LegacyNPCProfile rolls 0");
        // A type with no profile at all fails before any roll.
        let mut strangers = [PetVariationSlot {
            active: true, npc_type: 1, variation_index: 1, life: 5, life_max: 50,
        }];
        assert!(!reroll_variation_for_npc_type(&mut strangers, 1, &mut |_| {
            panic!("no profile = no roll")
        }));
    }

    /// `Main.cs:67741-67752`: the bought flags open the pet arms; a resident
    /// closes its own arm. Zero RNG.
    #[test]
    fn the_pet_arms_open_on_the_bought_flags() {
        let flags = TailFlags { bought_cat: true, bought_dog: true, bought_bunny: true, ..Default::default() };
        let table = tail_can_spawn(&flags, &no_residents);
        assert!(table.iter().find(|(t, _)| *t == 637).unwrap().1);
        assert!(table.iter().find(|(t, _)| *t == 638).unwrap().1);
        assert!(table.iter().find(|(t, _)| *t == 656).unwrap().1);
        // One resident cat closes only the cat arm.
        let table = tail_can_spawn(&flags, &|t| if t == 637 { 1 } else { 0 });
        assert!(!table.iter().find(|(t, _)| *t == 637).unwrap().1);
        assert!(table.iter().find(|(t, _)| *t == 638).unwrap().1);
        // Unbought = closed.
        let table = tail_can_spawn(&TailFlags::default(), &no_residents);
        assert!(table.iter().all(|(_, open)| !open));
    }

    /// `Main.cs:67636-67640` + `:67757-67760`: the green slime opens on a
    /// genuine party OR its own unlock; the other slimes need their flag.
    #[test]
    fn the_green_slime_rides_the_party_or_its_unlock() {
        let party = TailFlags { genuine_party: true, ..Default::default() };
        let table = tail_can_spawn(&party, &no_residents);
        assert!(table.iter().find(|(t, _)| *t == 678).unwrap().1);
        assert!(!table.iter().find(|(t, _)| *t == 670).unwrap().1);
        let unlock = TailFlags { unlocked_slime_green: true, ..Default::default() };
        let table = tail_can_spawn(&unlock, &no_residents);
        assert!(table.iter().find(|(t, _)| *t == 678).unwrap().1);
        // All eight slime flags open all eight arms.
        let all = TailFlags {
            unlocked_slime_blue: true, unlocked_slime_green: true, unlocked_slime_old: true,
            unlocked_slime_purple: true, unlocked_slime_rainbow: true, unlocked_slime_red: true,
            unlocked_slime_yellow: true, unlocked_slime_copper: true, ..Default::default()
        };
        let table = tail_can_spawn(&all, &no_residents);
        for t in [670, 678, 679, 680, 681, 682, 683, 684] {
            assert!(table.iter().find(|(id, _)| *id == t).unwrap().1, "slime {t}");
        }
    }

    /// `Main.cs:67693-67696`: Santa needs downedFrost AND xMas AND no
    /// resident — all three terms.
    #[test]
    fn santa_needs_the_frost_legion_and_the_season() {
        let base = TailFlags { downed_frost: true, ..Default::default() };
        let table = tail_can_spawn(&base, &no_residents);
        assert!(!table.iter().find(|(t, _)| *t == 142).unwrap().1, "no xMas");
        let xmas = TailFlags { x_mas: true, ..base };
        let table = tail_can_spawn(&xmas, &no_residents);
        assert!(table.iter().find(|(t, _)| *t == 142).unwrap().1);
        let table = tail_can_spawn(&xmas, &|t| if t == 142 { 1 } else { 0 });
        assert!(!table.iter().find(|(t, _)| *t == 142).unwrap().1, "resident Santa");
        let no_frost = TailFlags { x_mas: true, ..Default::default() };
        let table = tail_can_spawn(&no_frost, &no_residents);
        assert!(!table.iter().find(|(t, _)| *t == 142).unwrap().1);
    }

    /// `Main.cs:67785-67797`: flag9 wants ALL 24 roster types resident; the
    /// anniversary and unlock overrides force it; getGoodWorld cancels the
    /// anniversary override but not the unlock.
    #[test]
    fn the_princess_wants_every_town_type_or_an_override() {
        let flags = TailFlags::default();
        assert!(!princess_flag9(&flags, &no_residents));
        // 23 of 24 is not enough.
        let almost = |t: i32| if t == 633 { 0 } else { 1 };
        assert!(!princess_flag9(&flags, &almost));
        let all = |_: i32| 1;
        assert!(princess_flag9(&flags, &all));
        assert!(princess_flag9(&TailFlags { tenth_anniversary: true, ..flags }, &no_residents));
        assert!(!princess_flag9(
            &TailFlags { tenth_anniversary: true, get_good_world: true, ..flags },
            &no_residents
        ));
        assert!(princess_flag9(&TailFlags { unlocked_princess: true, ..flags }, &no_residents));
        // The Princess arm itself also wants no resident Princess.
        let unlock = TailFlags { unlocked_princess: true, ..flags };
        let table = tail_can_spawn(&unlock, &no_residents);
        assert!(table.iter().find(|(t, _)| *t == 663).unwrap().1);
        let table = tail_can_spawn(&unlock, &|t| if t == 663 { 1 } else { 0 });
        assert!(!table.iter().find(|(t, _)| *t == 663).unwrap().1);
        // The roster is the 24 C# num terms — no OldMan 37, no Santa 142,
        // no pets.
        assert_eq!(PRINCESS_ROSTER.len(), 24);
        assert!(!PRINCESS_ROSTER.contains(&37));
        assert!(!PRINCESS_ROSTER.contains(&142));
        assert!(!PRINCESS_ROSTER.contains(&637));
    }

    /// `Main.cs:67883-67886`: the Santa ladder arm sits between the Party
    /// Girl and the Bartender; a non-zero pick passes through untouched.
    #[test]
    fn the_santa_ladder_arm_passes_a_live_pick_through() {
        let xmas = TailFlags { downed_frost: true, x_mas: true, ..Default::default() };
        assert_eq!(santa_ladder_arm(0, &xmas, &no_residents), 142);
        assert_eq!(santa_ladder_arm(208, &xmas, &no_residents), 208);
        assert_eq!(santa_ladder_arm(0, &TailFlags::default(), &no_residents), 0);
    }

    /// `Main.cs:67907-67954`: the tail order is Princess, Copper, Blue,
    /// Green, Old, Purple, Red, Yellow, Rainbow, Bunny, Cat, Dog — Red
    /// BEFORE Rainbow even though the canSpawn table writes Rainbow first.
    #[test]
    fn the_ladder_tail_order_is_the_csharp_one() {
        let all = TailFlags {
            bought_cat: true, bought_dog: true, bought_bunny: true,
            unlocked_slime_blue: true, unlocked_slime_green: true, unlocked_slime_old: true,
            unlocked_slime_purple: true, unlocked_slime_rainbow: true, unlocked_slime_red: true,
            unlocked_slime_yellow: true, unlocked_slime_copper: true,
            unlocked_princess: true, ..Default::default()
        };
        // Everything eligible: the Princess leads.
        assert_eq!(pet_slime_princess_ladder_tail(0, &all, &no_residents), 663);
        // Princess resident: Copper next.
        let no_princess = TailFlags { unlocked_princess: false, ..all };
        assert_eq!(pet_slime_princess_ladder_tail(0, &no_princess, &no_residents), 684);
        // Copper + Blue resident: Green (flag8 via its unlock).
        let count = |t: i32| if t == 684 || t == 670 { 1 } else { 0 };
        assert_eq!(pet_slime_princess_ladder_tail(0, &no_princess, &count), 678);
        // Only Red + Rainbow unlocked: RED wins (the ladder order quirk).
        let red_rainbow = TailFlags {
            unlocked_slime_red: true, unlocked_slime_rainbow: true, ..Default::default()
        };
        assert_eq!(pet_slime_princess_ladder_tail(0, &red_rainbow, &no_residents), 682);
        // Only the three licenses bought: Bunny, then Cat, then Dog.
        let pets = TailFlags { bought_cat: true, bought_dog: true, bought_bunny: true, ..Default::default() };
        assert_eq!(pet_slime_princess_ladder_tail(0, &pets, &no_residents), 656);
        assert_eq!(pet_slime_princess_ladder_tail(0, &pets, &|t| if t == 656 { 1 } else { 0 }), 637);
        assert_eq!(
            pet_slime_princess_ladder_tail(0, &pets, &|t| if t == 656 || t == 637 { 1 } else { 0 }),
            638
        );
        // A live pick passes through.
        assert_eq!(pet_slime_princess_ladder_tail(22, &all, &no_residents), 22);
    }

    // -- W4-f43b SPLICE witnesses (WRITTEN NOT RUN) -------------------------

    /// `tail_flags_from_world` reads all eleven flags + the seed overrides
    /// (`Main.cs:67636-67640`, `:67786`).
    #[test]
    fn the_tail_flags_read_the_world_fields() {
        let mut world = tr_core::world::World::new("t".into(), 50, 50);
        world.bought_cat = true;
        world.bought_dog = true;
        world.bought_bunny = true;
        world.unlocked_slime_blue_spawn = true;
        world.unlocked_slime_green_spawn = true;
        world.unlocked_slime_old_spawn = true;
        world.unlocked_slime_purple_spawn = true;
        world.unlocked_slime_rainbow_spawn = true;
        world.unlocked_slime_red_spawn = true;
        world.unlocked_slime_yellow_spawn = true;
        world.unlocked_slime_copper_spawn = true;
        world.downed_frost = true;
        world.unlocked_princess = true;
        world.seeds = tr_core::seeds::SeedFlags::from(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let f = tail_flags_from_world(&world, true, true);
        assert!(f.bought_cat && f.bought_dog && f.bought_bunny);
        assert!(f.unlocked_slime_blue && f.unlocked_slime_green && f.unlocked_slime_old);
        assert!(f.unlocked_slime_purple && f.unlocked_slime_rainbow && f.unlocked_slime_red);
        assert!(f.unlocked_slime_yellow && f.unlocked_slime_copper);
        assert!(f.genuine_party && f.downed_frost && f.x_mas && f.unlocked_princess);
        assert!(f.tenth_anniversary && !f.get_good_world);
        // getGoodWorld cancels the anniversary override, not the unlock.
        world.seeds = tr_core::seeds::SeedFlags::from(
            tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY | tr_core::seeds::SeedFlags::FOR_THE_WORTHY,
        );
        let f = tail_flags_from_world(&world, false, false);
        assert!(f.tenth_anniversary && f.get_good_world);
        assert!(!princess_flag9(&TailFlags {
            tenth_anniversary: true, get_good_world: true, ..Default::default()
        }, &no_residents));
    }

    /// The `TAIL_KINDS` map is the g10 roster at the vanilla ids; every
    /// kind is a town pet. Vanilla raises `townNPC` for the pets too
    /// (`NPC.cs:17251` for 637/638, `:17339`/`:17525`/`:17638` for the
    /// rest), so the resident-count exclusion this ladder relies on is the
    /// 24-type Princess roster (`Main.cs:67785`), which carries none of
    /// them (`resident_count_by_id` walks the explicit ids, not a flag).
    #[test]
    fn the_tail_kinds_map_to_the_g10_roster() {
        for (id, kind) in TAIL_KINDS {
            assert_eq!(kind.net_id(), id, "{kind:?}");
            assert!(kind.is_town_pet());
            assert!(!PRINCESS_ROSTER.contains(&id), "not a resident-count type");
            assert_eq!(tail_kind(id), Some(kind));
        }
        assert_eq!(
            tail_kind(142),
            None,
            "the id-keyed splice lane omits 142; Santa rides town_arrival's ladder"
        );
        assert_eq!(tail_kind(663), None, "the Princess rides the base ladder");
        assert_eq!(TAIL_KINDS.len(), 11);
    }

    /// `GiveTownUniqueDataToNPCsThatNeedIt` (`NPC.cs:81818-81835`): the
    /// license pets draw TWICE on the plain stream (the variant-0 name,
    /// then the Next(6) roll + the rolled-variant name — three draws);
    /// the town slimes draw the plain name only (LegacyNPCProfile rolls
    /// the constant 0 and re-names the same category — two draws); the
    /// shimmer override forces variation 1 AFTER the rolls.
    #[test]
    fn the_arrival_unique_data_draws_the_csharp_shape() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // The cat: name(0) + Next(6) + name(variant) — the twin replay.
        let mut cat = Npc::new(NpcKind::TownCat, 0.0, 0.0, 1, 0.0);
        let mut rng = UnifiedRandom::new(42);
        spawn_town_tail_unique_data(&mut cat, false, &mut rng);
        let mut twin = UnifiedRandom::new(42);
        let size0 = crate::lang::category_size("CatNames_Siamese");
        let _first = twin.next_max(size0 as i32);
        let variant = twin.next_max(6);
        let category = name_category_for(637, variant).unwrap();
        let size1 = crate::lang::category_size(&category);
        let second = twin.next_max(size1 as i32);
        assert_eq!(cat.variation_index, variant);
        assert_eq!(
            cat.given_name,
            crate::lang::random_from_category(&category, second as usize)
        );
        assert_eq!(rng, twin, "the draw order is name/roll/name");
        // The slime: LegacyNPCProfile — the plain name, the constant-0
        // roll (NO draw), the plain re-name. Two draws total.
        let mut slime = Npc::new(NpcKind::TownSlimeBlue, 0.0, 0.0, 1, 0.0);
        let mut rng = UnifiedRandom::new(42);
        spawn_town_tail_unique_data(&mut slime, false, &mut rng);
        let mut twin = UnifiedRandom::new(42);
        let size = crate::lang::category_size("SlimeNames_Blue");
        let _plain = twin.next_max(size as i32);
        let renamed = twin.next_max(size as i32);
        assert_eq!(slime.variation_index, 0, "the legacy roll is 0");
        assert_eq!(
            slime.given_name,
            crate::lang::random_from_category("SlimeNames_Blue", renamed as usize)
        );
        assert_eq!(rng, twin, "two draws, no Next(6)");
        // The shimmer override (`:81829-81832`) lands AFTER the rolls.
        let mut shimmered = Npc::new(NpcKind::TownCat, 0.0, 0.0, 1, 0.0);
        let mut rng = UnifiedRandom::new(42);
        spawn_town_tail_unique_data(&mut shimmered, true, &mut rng);
        assert_eq!(shimmered.variation_index, 1);
        // A non-town kind is untouched (`:81821`'s gate).
        let mut zombie = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        let mut rng = UnifiedRandom::new(42);
        let pristine = rng.clone();
        spawn_town_tail_unique_data(&mut zombie, false, &mut rng);
        assert_eq!(rng, pristine, "no draws for a non-town kind");
        assert!(zombie.given_name.is_empty());
    }

    /// `exchange_resident_pet` over live Npcs: the FIRST resident rerolls,
    /// heals and re-names; a second copy waits; no resident = false with
    /// no draw. The roll rides the injected stream (the use-context
    /// `UpdatePlayers` pin is the caller's).
    #[test]
    fn the_live_exchange_rerolls_the_first_resident() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut a = Npc::new(NpcKind::TownCat, 0.0, 0.0, 1, 0.0);
        a.hp = 10;
        a.variation_index = 2;
        let mut b = Npc::new(NpcKind::TownCat, 0.0, 0.0, 1, 0.0);
        b.hp = 20;
        b.variation_index = 2;
        let mut npcs = vec![a, b];
        // A seed whose first Next(6) != 2 — the immediate-change arm.
        let mut seed = 1i32;
        while UnifiedRandom::new(seed).next_max(6) == 2 {
            seed += 1;
        }
        let mut rng = UnifiedRandom::new(seed);
        assert!(exchange_resident_pet(&mut npcs, 637, &mut rng, None));
        let want = UnifiedRandom::new(seed).next_max(6);
        assert_eq!(npcs[0].variation_index, want);
        assert_eq!(npcs[0].hp, npcs[0].max_hp, "the heal");
        assert!(!npcs[0].given_name.is_empty(), "the re-name");
        assert_eq!(npcs[1].variation_index, 2, "the second copy waits");
        assert_eq!(npcs[1].hp, 20);
        // No resident of the type: false, zero draws.
        let mut rng = UnifiedRandom::new(seed);
        let pristine = rng.clone();
        assert!(!exchange_resident_pet(&mut npcs, 638, &mut rng, None));
        assert_eq!(rng, pristine);
        // A dead resident does not answer (`active` gate).
        npcs[0].hp = 0;
        npcs[1].hp = 0;
        let mut rng = UnifiedRandom::new(seed);
        let pristine = rng.clone();
        assert!(!exchange_resident_pet(&mut npcs, 637, &mut rng, None));
        assert_eq!(rng, pristine);
    }

    /// The 100-draw failure path on the LIVE adapter: a LegacyNPCProfile
    /// resident (town slime, constant-0 roll) at index 0 repeats the old
    /// index through the whole `num2++ < 100` cap (`NPC.cs:81920`), so
    /// `exchange_resident_pet` returns false without renaming or healing.
    /// (The Next(6) streaming cap is pinned by the pure witness above.)
    #[test]
    fn the_live_exchange_fails_without_touching_a_legacy_resident() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut slime = Npc::new(NpcKind::TownSlimeBlue, 0.0, 0.0, 1, 0.0);
        slime.variation_index = 0;
        slime.hp = 1;
        slime.given_name = "Blue Slime".to_string();
        let mut npcs = vec![slime];
        let mut rng = UnifiedRandom::new(7);
        let pristine = rng.clone();
        assert!(!exchange_resident_pet(&mut npcs, 670, &mut rng, None));
        assert_eq!(npcs[0].variation_index, 0, "failed reroll leaves the index");
        assert_eq!(npcs[0].hp, 1, "no heal on failure");
        assert_eq!(npcs[0].given_name, "Blue Slime", "no re-name on failure");
        assert_eq!(rng, pristine, "the legacy roll draws nothing from Main.rand");
    }
}
