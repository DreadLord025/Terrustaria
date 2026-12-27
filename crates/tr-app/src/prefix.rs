//! Item prefixes — `Item.Prefix` (`Item.cs:498-613`), the per-category roll
//! tables (`GameContent/Prefixes/PrefixLegacy.cs`), the stat multipliers
//! (`Item.TryGetPrefixStatMultipliersForItem`, `Item.cs:704-1075`) and the
//! equipment pass (`Player.GrantPrefixBenefits`, `Player.cs:14040-14134`).
//!
//! The port recomputes the prefixed stats from the kind's defaults on demand
//! (`prefixed_stats`) instead of mutating an instance: a natural drop is a
//! fresh `SetDefaults` item in vanilla, so the recompute is exact for the
//! spawn/pickup flows we model (a reforge chain would compound — M3-REFORGE-1
//! stores a stat snapshot there).
//!
//! The RNG seam follows the vanilla draw order: `Prefix(-1)` checks
//! `CanHavePrefixes` first and returns before any roll, so non-prefixable
//! kinds consume no stream draws. The draws are the C# `Main.rand`
//! (`UnifiedRandom`) stream (`S1-A-5`); the worldgen chest seam feeds its pass
//! stream through the blanket `WorldGenRand` adapter below (S1-A-4: vanilla's
//! single `genRand`, `Item.cs:522`).

use std::cell::Cell;

use crate::itemdata::ItemDef;
use crate::player::Player;
use tr_core::UnifiedRandom;
use tr_core::damage::round_bankers;

// --- The roll tables (`GameContent/Prefixes/PrefixLegacy.cs`, field init :9-62)

pub(crate) const PREFIXES_FOR_SWORDS: &[u16] = &[
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 36, 37, 38, 53, 54, 55, 39, 40, 56, 41, 57,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 59, 60, 61, 81,
];
pub(crate) const PREFIXES_FOR_SPEARS: &[u16] = &[
    36, 37, 38, 53, 54, 55, 39, 40, 56, 41, 57, 59, 60, 61,
];
pub(crate) const PREFIXES_FOR_GUNS_BOWS: &[u16] = &[
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 58, 36, 37, 38, 53, 54, 55, 39, 40, 56, 41, 57, 42, 44,
    45, 46, 47, 48, 49, 50, 51, 59, 60, 61, 82,
];
pub(crate) const PREFIXES_FOR_MAGIC: &[u16] = &[
    26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 52, 36, 37, 38, 53, 54, 55, 39, 40, 56, 41, 57, 42, 43,
    44, 45, 46, 47, 48, 49, 50, 51, 59, 60, 61, 83,
];
pub(crate) const PREFIXES_FOR_SUMMONS: &[u16] = &[
    85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 55, 38, 54, 53, 57, 40, 56, 41, 39,
];
pub(crate) const PREFIXES_FOR_BOOMERANGS: &[u16] = &[
    36, 37, 38, 53, 54, 55, 39, 40, 56, 41, 57, 59, 60, 61,
];
/// `PrefixesForBoomeransAndChakrums_TerrarianYoyo` — the Terrarian (3389) adds
/// the yoyo-exclusive 84 to the boomerang list.
pub(crate) const PREFIXES_FOR_TERRARIAN: &[u16] = &[
    36, 37, 38, 53, 54, 55, 39, 40, 56, 41, 57, 59, 60, 61, 84,
];
pub(crate) const PREFIXES_FOR_ACCESSORIES: &[u16] = &[
    62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80,
];

// --- The category membership sets (`PrefixLegacy.ItemSets`, field init
// :65-81; membership decides the roll table in `Item.GetRollablePrefixes`
// order, `Item.cs:1096-1132`) ----------------------------------------------

const SWORDS_HAMMERS_AXES_PICKS: &[u16] = &[
    1, 4, 6, 7, 10, 24, 45, 46, 65, 103, 104, 121, 122, 155, 186, 190, 196, 198, 199, 200, 201,
    202, 203, 204, 213, 217, 273, 367, 368, 426, 482, 483, 484, 486, 653, 654, 656, 657, 659, 660,
    671, 672, 674, 675, 676, 723, 724, 757, 776, 777, 778, 787, 795, 797, 798, 799, 881, 882, 921,
    922, 946, 989, 990, 991, 992, 993, 1123, 1166, 1185, 1188, 1192, 1195, 1199, 1202, 1222, 1223,
    1224, 1226, 1227, 1230, 1233, 1234, 1294, 1304, 1305, 1306, 1320, 1327, 1506, 1507, 1786, 1826,
    1827, 1909, 1917, 1928, 2176, 2273, 2320, 2330, 2341, 2516, 2517, 2608, 2745, 2746, 2772, 2775,
    2776, 2777, 2780, 2781, 2782, 2785, 2786, 2880, 3013, 3018, 3063, 3065, 3106, 3211, 3258, 3349,
    3351, 3352, 3462, 3465, 3466, 3481, 3482, 3483, 3484, 3485, 3487, 3488, 3489, 3490, 3491, 3493,
    3494, 3495, 3496, 3497, 3499, 3500, 3501, 3502, 3503, 3505, 3506, 3507, 3508, 3509, 3511, 3512,
    3513, 3514, 3515, 3517, 3518, 3519, 3520, 3521, 3522, 3523, 3524, 3525, 3764, 3765, 3766, 3767,
    3768, 3769, 3772, 3823, 3827, 4059, 4258, 4259, 4317, 4672, 4678, 4679, 4680, 4707, 4711, 4911,
    4912, 4913, 4914, 4923, 4956, 5074, 5094, 5095, 5096, 5097, 5129, 5283, 5284, 5295, 5382, 5462,
    5473, 5474, 5475, 5476, 5477, 5478, 5479, 5480, 5535, 5536, 5669, 5670, 5671, 5688,
];
const SPEARS_MACES_CHAINSAWS_DRILLS_PUNCH_CANNON: &[u16] = &[
    160, 162, 163, 220, 274, 277, 280, 383, 384, 385, 386, 387, 388, 389, 390, 406, 537, 550, 579,
    756, 801, 802, 1186, 1189, 1190, 1193, 1196, 1197, 1200, 1203, 1204, 1228, 1231, 1232, 1259,
    1262, 1297, 1314, 1325, 1947, 2331, 2332, 2342, 2424, 2611, 2773, 2774, 2778, 2779, 2783, 2784,
    2798, 3012, 3098, 3368, 3463, 3464, 3473, 3835, 3836, 3858, 4061, 4144, 4272, 4463, 4788, 4789,
    4790, 5011, 5012, 5526, 5687,
];
pub(crate) const GUNS_BOWS: &[u16] = &[
    39, 44, 95, 96, 98, 99, 120, 164, 197, 219, 266, 281, 434, 435, 436, 481, 506, 533, 534, 578,
    655, 658, 661, 679, 682, 725, 758, 759, 760, 796, 800, 905, 923, 964, 986, 1156, 1187, 1194,
    1201, 1229, 1254, 1255, 1258, 1265, 1319, 1553, 1782, 1784, 1835, 1870, 1910, 1929, 1946, 2223,
    2269, 2270, 2515, 2624, 2747, 2796, 2797, 2888, 3007, 3008, 3019, 3029, 3052, 3107, 3210, 3350,
    3475, 3480, 3486, 3492, 3498, 3504, 3510, 3516, 3540, 3546, 3788, 3821, 3854, 3859, 3930, 4058,
    4060, 4381, 4703, 4953, 5117, 5282, 5460,
];
pub(crate) const MAGIC: &[u16] = &[
    64, 112, 113, 127, 157, 165, 218, 272, 494, 495, 496, 514, 517, 518, 519, 683, 726, 739, 740,
    741, 742, 743, 744, 788, 1121, 1155, 1178, 1244, 1256, 1260, 1264, 1266, 1295, 1296, 1308,
    1313, 1336, 1444, 1445, 1446, 1801, 1930, 1931, 2188, 2622, 2623, 2750, 2795, 2882, 3006, 3014,
    3051, 3053, 3069, 3105, 3209, 3269, 3377, 3476, 3541, 3542, 3570, 3779, 3787, 3852, 3870, 4062,
    4270, 4347, 4348, 4715, 4952, 5065, 5118, 5147, 5461, 6152, 6153, 6154, 6155, 6171, 6173,
];
pub(crate) const SUMMON: &[u16] = &[
    1157, 1309, 1572, 1802, 2364, 2365, 2366, 2535, 2551, 2584, 2621, 2749, 3249, 3474, 3531, 3569,
    3571, 3818, 3819, 3820, 3824, 3825, 3826, 3829, 3830, 3831, 3832, 3833, 3834, 4269, 4273, 4281,
    4607, 4758, 5005, 5069, 5114, 5119, 5456, 5463, 5663, 5664, 6148, 6149, 6161, 6164,
];
const BOOMERANGS_CHAKRAMS: &[u16] = &[
    55, 119, 191, 284, 561, 670, 1122, 1324, 1513, 1569, 1571, 1825, 1918, 3030, 3054, 3262, 3278,
    3279, 3280, 3281, 3282, 3283, 3284, 3285, 3286, 3287, 3288, 3289, 3290, 3291, 3292, 3315, 3316,
    3317, 3543, 4760, 4764, 4818, 5294, 5298, 5519,
];
const ITEMS_THAT_CAN_HAVE_LEGENDARY_2: &[u16] = &[3389];

/// `PrefixID.Sets.ReducedNaturalChance` (`PrefixID.cs:9`): the weak prefixes
/// only survive a natural roll 1/3 of the time. The verbatim C#-order carrier
/// is `prefix_id::SETS_REDUCED_NATURAL_CHANCE` (W4-c45); this working copy is
/// the same membership sorted for the binary searches, cross-pinned there.
pub(crate) const REDUCED_NATURAL_CHANCE: &[u16] = &[
    7, 8, 9, 10, 11, 22, 23, 24, 29, 30, 31, 39, 40, 41, 47, 48, 49, 56,
];

/// `ItemID.Sets.CanGetPrefixes` (`ItemID.cs:177`): `CreateBoolSet(true, ...)`
/// is a denial list — every id prefixes except these (the guide doll, dyes,
/// pet licenses and the other vanity accessories).
const CAN_GET_PREFIXES_EXCLUDED: &[u16] = &[
    267, 562, 563, 564, 565, 566, 567, 568, 569, 570, 571, 572, 573, 574, 576, 1307, 1596, 1597,
    1598, 1599, 1600, 1601, 1602, 1603, 1604, 1605, 1606, 1607, 1608, 1609, 1610, 1963, 1964, 1965,
    2742, 3044, 3235, 3236, 3237, 3370, 3371, 3796, 3869, 4077, 4078, 4079, 4080, 4081, 4082, 4237,
    4356, 4357, 4358, 4421, 4606, 4979, 4985, 4990, 4991, 4992, 5006, 5014, 5015, 5016, 5017, 5018,
    5019, 5020, 5021, 5022, 5023, 5024, 5025, 5026, 5027, 5028, 5029, 5030, 5031, 5032, 5033, 5034,
    5035, 5036, 5037, 5038, 5039, 5040, 5044, 5112, 5362, 5538, 5578, 5579, 5580, 5581, 5582, 5637,
    5638, 5639, 6144, 6145, 6146,
];

// --- Category resolution ----------------------------------------------------

pub(crate) fn in_set(set: &[u16], kind: u16) -> bool {
    set.binary_search(&kind).is_ok()
}

/// `Item.CanHavePrefixes` (`Item.cs:487-490`): the kind has a rollable
/// prefix table at all. The crafting cursor gate reads it
/// (`Main.CursorHasSpaceToCraftRecipe`, `Main.cs:43461`).
pub(crate) fn can_have_prefixes(kind: u16) -> bool {
    rollable_prefixes(kind).is_some()
}

/// `Item.Prefix(explicit)`'s gates without the `Main.rand` reroll
/// (`Item.cs:505-512`, `:558-562`): `0` for a non-prefixable kind
/// (`CanHavePrefixes` false) or for a prefix whose rounded stat change is
/// invisible on `kind` (`TryGetPrefixStatMultipliersForItem` returns false,
/// `:1058-1073`); otherwise `prefix_want` unchanged (`98` passes through the
/// switch's identity default). The C# retries a rejected prefix through
/// `Next(4)` / `RollAPrefix` on `Main.rand`; callers holding the stream use
/// [`roll_prefix`], RNG-less callers (chat tag parsing) use this gate.
pub(crate) fn explicit_prefix_without_reroll(kind: u16, prefix_want: u16) -> u16 {
    if prefix_want == 0 || !can_have_prefixes(kind) {
        return 0;
    }
    let Some(def) = crate::registry::item(kind) else {
        return 0;
    };
    if Multipliers::stat_switch(prefix_want).rejected(def) {
        return 0;
    }
    prefix_want
}

/// A08-0227 — the RNG-less twin of [`roll_prefix_live`] (`ItemTagHandler.Parse`
/// `[i/pN,pM:…]` on the measure/hover parses, `ItemTagHandler.cs:88-91`): an
/// explicit prefix is checked against the item's LIVE stats (the earlier `p`
/// options already applied) and its multiplier block is applied on success.
pub(crate) fn explicit_prefix_live(
    kind: u16,
    prefix_want: u16,
    live: &mut PrefixedStats,
) -> u16 {
    if prefix_want == 0 || !can_have_prefixes(kind) || crate::registry::item(kind).is_none() {
        return 0;
    }
    let m = Multipliers::stat_switch(prefix_want);
    if m.rejected_live(live.damage, live.use_animation, live.mana, live.knock_back) {
        return 0;
    }
    apply_prefix_stats(live, prefix_want);
    prefix_want
}

thread_local! {
    /// A01-0027 — the scoped TE-decode raw-prefix mode (see
    /// [`defer_te_prefix_reroll`]).
    static TE_PREFIX_DEFER: Cell<bool> = const { Cell::new(false) };
}

/// A01-0027 — restores [`TE_PREFIX_DEFER`] on drop.
pub(crate) struct TePrefixDeferGuard {
    prev: bool,
}

impl Drop for TePrefixDeferGuard {
    fn drop(&mut self) {
        TE_PREFIX_DEFER.with(|c| c.set(self.prev));
    }
}

/// A01-0027 — the TE `ReadExtraData` decode scope for `item.Prefix(byte)`
/// (`Item.cs:498-613`, `TEItemFrame.cs:50-51`). `TeItem::read` carries no RNG,
/// so inside this scope [`validate_te_prefix`] keeps the raw wire byte of a
/// prefixable kind (0 and non-prefixable kinds still collapse to 0,
/// `Item.cs:505-512`) and the caller runs the C# re-roll on its own stream
/// right after the decode through [`reroll_te_entity_prefixes`] /
/// [`reroll_wld_tile_entities`] / [`reroll_world_tile_entities`], which wrap
/// [`apply_loaded_prefix`].
pub(crate) fn defer_te_prefix_reroll() -> TePrefixDeferGuard {
    let prev = TE_PREFIX_DEFER.with(|c| c.replace(true));
    TePrefixDeferGuard { prev }
}

/// The TE `ReadExtraData` decode gate (`TEItemFrame.cs:50-51` and its five
/// twins: `item.netDefaults(short); item.Prefix(reader.ReadByte());`), installed
/// into tr-core (`tr_core::tile_entities::set_te_prefix_validator`). `0` and
/// non-prefixable kinds collapse to 0 (`Item.cs:505-512`, no draw). Inside
/// [`defer_te_prefix_reroll`] a prefixable kind keeps its raw wire byte for the
/// caller's re-roll pass; outside it (RNG-less decode) the byte goes through
/// the RNG-less gate [`explicit_prefix_without_reroll`] (a prefix invisible on
/// the kind resets to 0, `:558-562`).
fn validate_te_prefix(kind: u16, prefix: u8) -> u8 {
    if prefix == 0 || !can_have_prefixes(kind) {
        return 0;
    }
    if TE_PREFIX_DEFER.with(|c| c.get()) {
        return prefix;
    }
    explicit_prefix_without_reroll(kind, u16::from(prefix)) as u8
}

/// Installs [`validate_te_prefix`] into tr-core (idempotent). Called at the TE
/// decode entries: `app::load_world` (`.wld`/`.trwld`), `net::TileBlock::
/// decode_from` (the `10` trailer) and the `86` `TileEntitySharing` handler in
/// `app::netglue`.
pub(crate) fn install_te_prefix_validator() {
    tr_core::tile_entities::set_te_prefix_validator(validate_te_prefix);
}

// The `21`/`90` ItemDrop reader applies `worldItem2.Prefix(num159)`
// (`MessageBuffer.cs:1530-1533`) — `Item.Prefix(exact)`, NOT the
// `CanRollPrefix` membership list (`Item.cs:615-630`): an explicit positive
// prefix is kept whenever the kind is prefixable and
// `TryGetPrefixStatMultipliersForItem` sees a visible change, whether or not
// the id is in the kind's rollable table (identity multipliers for unknown
// ids pass, `Item.cs:706-715`); a rejected set retries with the natural
// `Next(4)` gate + `RollAPrefix`'s `Next(rollable.Length)` (`Item.cs:538-568`,
// `:1134-1143`). `app/netglue.rs::apply_item_state` routes the wire byte
// through [`roll_prefix`] with the bare-`Main.rand` stream; the old
// membership-only `sanitize_prefix` had no callers and was removed (c1507).

/// `Item.GetRollablePrefixes` (`Item.cs:1096-1132`): the check order decides
/// the table for kinds that sit in several sets.
pub(crate) fn rollable_prefixes(kind: u16) -> Option<&'static [u16]> {
    if in_set(SWORDS_HAMMERS_AXES_PICKS, kind) {
        return Some(PREFIXES_FOR_SWORDS);
    }
    if in_set(SPEARS_MACES_CHAINSAWS_DRILLS_PUNCH_CANNON, kind) {
        return Some(PREFIXES_FOR_SPEARS);
    }
    if in_set(GUNS_BOWS, kind) {
        return Some(PREFIXES_FOR_GUNS_BOWS);
    }
    if in_set(MAGIC, kind) {
        return Some(PREFIXES_FOR_MAGIC);
    }
    if in_set(SUMMON, kind) {
        return Some(PREFIXES_FOR_SUMMONS);
    }
    if in_set(BOOMERANGS_CHAKRAMS, kind) {
        return Some(PREFIXES_FOR_BOOMERANGS);
    }
    if in_set(ITEMS_THAT_CAN_HAVE_LEGENDARY_2, kind) {
        return Some(PREFIXES_FOR_TERRARIAN);
    }
    // `IsAPrefixableAccessory` (`Item.cs:1145-1152`): `accessory && !vanity
    // && CanGetPrefixes[type]`. The vanity flag is the C#'s own `Item.vanity`
    // (the generated row) — the capes/rings/monoliths/tails sit in the
    // accessory family but take no prefix, and the denial list alone does
    // not cover them (only the music boxes/dyes/pet licenses are on it).
    // The accessory gate reads the row through `registry::item` (the
    // variants-aware accessor over the generated table; the `ItemID.cs:1098`
    // deprecated ids — 6171 Bejeweled Staff included — already carry the
    // id-0 air row via `SetDefaults`' `TurnToAir`, `Item.cs:41112-41115`).
    let def = crate::registry::item(kind)?;
    if def.accessory && !def.vanity && !in_set(CAN_GET_PREFIXES_EXCLUDED, kind) {
        return Some(PREFIXES_FOR_ACCESSORIES);
    }
    None
}

// --- The stat application ---------------------------------------------------

/// The multipliers `TryGetPrefixStatMultipliersForItem` produces for one
/// prefix (`Item.cs:704-1075`'s switch); identity for prefix 0 and the
/// accessory ids (62-80 grant player benefits, not item stats).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Multipliers {
    dmg: f32,
    kb: f32,
    spd: f32,
    size: f32,
    shtspd: f32,
    mcst: f32,
    crt: i32,
    tagdmg: i32,
    arpen: i32,
}

impl Multipliers {
    fn stat_switch(prefix: u16) -> Multipliers {
        let (dmg, kb, spd, size, shtspd, mcst, crt, tagdmg, arpen) = match prefix {
            1 => (1.0, 1.0, 1.0, 1.12, 1.0, 1.0, 0, 0, 0),
            2 => (1.0, 1.0, 1.0, 1.18, 1.0, 1.0, 0, 0, 0),
            3 => (1.05, 1.0, 1.0, 1.05, 1.0, 1.0, 2, 0, 0),
            4 => (1.1, 1.1, 1.0, 1.1, 1.0, 1.0, 0, 0, 0),
            5 => (1.15, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            6 => (1.1, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            7 => (1.0, 1.0, 1.0, 0.82, 1.0, 1.0, 0, 0, 0),
            8 => (0.85, 0.85, 1.0, 0.87, 1.0, 1.0, 0, 0, 0),
            9 => (1.0, 1.0, 1.0, 0.9, 1.0, 1.0, 0, 0, 0),
            10 => (0.85, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            11 => (1.0, 0.9, 1.1, 0.9, 1.0, 1.0, 0, 0, 0),
            12 => (1.05, 1.1, 1.15, 1.1, 1.0, 1.0, 0, 0, 0),
            13 => (0.9, 0.8, 1.0, 1.1, 1.0, 1.0, 0, 0, 0),
            14 => (1.0, 1.15, 1.1, 1.0, 1.0, 1.0, 0, 0, 0),
            15 => (1.0, 0.9, 0.85, 1.0, 1.0, 1.0, 0, 0, 0),
            16 => (1.1, 1.0, 1.0, 1.0, 1.0, 1.0, 3, 0, 0),
            17 => (1.0, 1.0, 0.85, 1.0, 1.1, 1.0, 0, 0, 0),
            18 => (1.0, 1.0, 0.9, 1.0, 1.15, 1.0, 0, 0, 0),
            19 => (1.0, 1.15, 1.0, 1.0, 1.05, 1.0, 0, 0, 0),
            20 => (1.1, 1.05, 0.95, 1.0, 1.05, 1.0, 2, 0, 0),
            21 => (1.1, 1.15, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            22 => (0.85, 0.9, 1.0, 1.0, 0.9, 1.0, 0, 0, 0),
            23 => (1.0, 1.0, 1.15, 1.0, 0.9, 1.0, 0, 0, 0),
            24 => (1.0, 0.8, 1.1, 1.0, 1.0, 1.0, 0, 0, 0),
            25 => (1.15, 1.0, 1.1, 1.0, 1.0, 1.0, 1, 0, 0),
            26 => (1.1, 1.0, 1.0, 1.0, 1.0, 0.85, 0, 0, 0),
            27 => (1.0, 1.0, 1.0, 1.0, 1.0, 0.85, 0, 0, 0),
            28 => (1.15, 1.05, 1.0, 1.0, 1.0, 0.85, 0, 0, 0),
            29 => (1.0, 1.0, 1.0, 1.0, 1.0, 1.1, 0, 0, 0),
            30 => (0.9, 1.0, 1.0, 1.0, 1.0, 1.2, 0, 0, 0),
            31 => (0.9, 0.9, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            32 => (1.1, 1.0, 1.0, 1.0, 1.0, 1.15, 0, 0, 0),
            33 => (1.0, 1.1, 0.9, 1.0, 1.0, 1.1, 0, 0, 0),
            34 => (1.1, 1.1, 1.1, 1.0, 1.0, 0.9, 0, 0, 0),
            35 => (1.15, 1.15, 1.0, 1.0, 1.0, 1.2, 0, 0, 0),
            36 => (1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 3, 0, 0),
            37 => (1.1, 1.1, 1.0, 1.0, 1.0, 1.0, 3, 0, 0),
            38 => (1.0, 1.15, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            39 => (0.7, 0.8, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            40 => (0.85, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            41 => (0.9, 0.85, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            42 => (1.0, 1.0, 0.9, 1.0, 1.0, 1.0, 0, 0, 0),
            43 => (1.1, 1.0, 0.9, 1.0, 1.0, 1.0, 0, 0, 0),
            44 => (1.0, 1.0, 0.9, 1.0, 1.0, 1.0, 3, 0, 0),
            45 => (1.0, 1.0, 0.95, 1.0, 1.0, 1.0, 0, 0, 0),
            46 => (1.07, 1.0, 0.94, 1.0, 1.0, 1.0, 3, 0, 0),
            47 => (1.0, 1.0, 1.15, 1.0, 1.0, 1.0, 0, 0, 0),
            48 => (1.0, 1.0, 1.2, 1.0, 1.0, 1.0, 0, 0, 0),
            49 => (1.0, 1.0, 1.08, 1.0, 1.0, 1.0, 0, 0, 0),
            50 => (0.8, 1.0, 1.15, 1.0, 1.0, 1.0, 0, 0, 0),
            51 => (1.05, 0.9, 0.9, 1.0, 1.0, 1.0, 2, 0, 0),
            52 => (0.9, 1.0, 0.9, 1.0, 1.0, 0.9, 0, 0, 0),
            53 => (1.1, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            54 => (1.0, 1.15, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            55 => (1.05, 1.15, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            56 => (1.0, 0.8, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            57 => (1.18, 0.9, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            58 => (0.85, 1.0, 0.85, 1.0, 1.0, 1.0, 0, 0, 0),
            59 => (1.15, 1.15, 1.0, 1.0, 1.0, 1.0, 5, 0, 0),
            60 => (1.15, 1.0, 1.0, 1.0, 1.0, 1.0, 5, 0, 0),
            61 => (1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 5, 0, 0),
            81 => (1.15, 1.15, 0.9, 1.1, 1.0, 1.0, 5, 0, 0),
            82 => (1.15, 1.15, 0.9, 1.0, 1.1, 1.0, 5, 0, 0),
            83 => (1.15, 1.15, 0.9, 1.0, 1.0, 0.9, 5, 0, 0),
            84 => (1.17, 1.17, 1.0, 1.0, 1.0, 1.0, 8, 0, 0),
            85 => (1.15, 1.15, 1.0, 1.0, 1.0, 1.0, 0, 3, 10),
            86 => (1.1, 1.05, 1.0, 1.0, 1.0, 1.0, 0, 3, 5),
            87 => (1.15, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 8),
            88 => (1.1, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 3, 0),
            89 => (0.95, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 3, 0),
            90 => (1.1, 0.9, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            91 => (0.95, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 10),
            92 => (0.7, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            93 => (1.0, 0.75, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            94 => (0.85, 0.9, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            95 => (1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 25),
            96 => (1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 5, 0),
            97 => (1.0, 1.25, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
            _ => (1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0, 0, 0),
        };
        Multipliers {
            dmg,
            kb,
            spd,
            size,
            shtspd,
            mcst,
            crt,
            tagdmg,
            arpen,
        }
    }

    /// `Item.cs:1041`: the value multiplier the rarity ladder and the price
    /// both read. The accessory ids (62-80) carry no stat multipliers, only
    /// these bumps (`Item.cs:1042-1057`).
    fn value_multiplier(prefix: u16, m: &Multipliers) -> f32 {
        let mut v = 1.0_f32 * m.dmg * (2.0 - m.spd) * (2.0 - m.mcst) * m.size * m.kb * m.shtspd
            * (1.0 + m.crt as f32 * 0.02)
            * (1.0 + m.arpen as f32 * 0.015)
            * (1.0 + m.tagdmg as f32 * 0.03);
        if matches!(prefix, 62 | 69 | 73 | 77) {
            v *= 1.05;
        }
        if matches!(prefix, 63 | 70 | 74 | 78 | 67) {
            v *= 1.1;
        }
        if matches!(prefix, 64 | 71 | 75 | 79 | 66) {
            v *= 1.15;
        }
        if matches!(prefix, 65 | 72 | 76 | 80 | 68) {
            v *= 1.2;
        }
        v
    }

    /// `TryGetPrefixStatMultipliersForItem`'s tail (`Item.cs:1058-1074`): a
    /// prefix whose rounded change is invisible on the LIVE item stats
    /// (`damage` / `useAnimation` / `mana` / `knockBack`) is rejected (the
    /// caller retries with a fresh roll).
    fn rejected_live(
        &self,
        damage: i32,
        use_animation: i32,
        mana: i32,
        knock_back: f32,
    ) -> bool {
        if self.dmg != 1.0 && round_bankers((damage as f32 * self.dmg) as f64) as i32 == damage {
            return true;
        }
        if self.spd != 1.0
            && round_bankers((use_animation as f32 * self.spd) as f64) as i32 == use_animation
        {
            return true;
        }
        if self.mcst != 1.0 && round_bankers((mana as f32 * self.mcst) as f64) as i32 == mana {
            return true;
        }
        if self.kb != 1.0 && knock_back == 0.0 {
            return true;
        }
        false
    }

    /// `rejected_live` over a fresh `ItemDef` row (base stats).
    fn rejected(&self, def: &ItemDef) -> bool {
        self.rejected_live(
            def.damage,
            def.use_animation as i32,
            def.mana,
            def.knock_back,
        )
    }
}

/// The effective per-instance stats of a prefixed item — `Item.Prefix`'s
/// application block (`Item.cs:571-581`) computed from the kind's defaults.
/// `prefix == 0` returns the defaults unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrefixedStats {
    pub damage: i32,
    pub use_animation: i32,
    pub use_time: i32,
    pub reuse_delay: i32,
    pub mana: i32,
    pub knock_back: f32,
    pub scale: f32,
    pub shoot_speed: f32,
    pub crit: i32,
    /// `Item.bonusTagDamage` — the whip tag damage; no consumer yet.
    pub tag_damage: i32,
    /// `Item.armorPenetration`; no consumer yet.
    pub armor_penetration: i32,
    pub rare: i32,
    /// `Item.value` after the ×value² price multiplier.
    pub value: i32,
}

/// The prefix's ADDITIVE crit bonus — the `crt` out-parameter of
/// `Item.TryGetPrefixStatMultipliersForItem` (`Item.cs:704-1075`), NOT the
/// prefixed item's total crit. The Revolver's per-tick clamp reads it
/// (`Player.cs:43103`: `Clamp(item.crit + bonus, crt, 20 + crt)`);
/// prefix 0 and the accessory ids grant 0.
pub fn prefix_crit_bonus(prefix: u16) -> i32 {
    Multipliers::stat_switch(prefix).crt
}

/// The prefixed stats of `kind` (`Item.Prefix` on a fresh `SetDefaults`
/// item). Returns `None` for the unregistered kinds. The base row rides
/// `registry::item` — the M4-PROJ-6 corrections seam (the corrected
/// 3377/3779/3787 staff rows must reach the prefixed math).
pub fn prefixed_stats(kind: u16, prefix: u16) -> Option<PrefixedStats> {
    let def = crate::registry::item(kind)?;
    Some(prefixed_stats_of(def, prefix))
}

/// [`prefixed_stats`] over a caller-supplied row — the tooltip's seam
/// (W4-e16, salvaged per research/128 §3): the C# reads the PREFIXED
/// hovered instance (`Item.Prefix` already applied, `Item.cs:571-581`),
/// and the port's tooltip receives the hovered row directly (a witness
/// may override fields), so the application runs on THAT row rather than
/// re-reading the registry.
pub fn prefixed_stats_of(def: &ItemDef, prefix: u16) -> PrefixedStats {
    if prefix == 0 {
        return PrefixedStats {
            damage: def.damage,
            use_animation: def.use_animation as i32,
            use_time: def.use_time as i32,
            reuse_delay: def.reuse_delay,
            mana: def.mana,
            knock_back: def.knock_back,
            scale: def.scale,
            shoot_speed: def.shoot_speed,
            crit: def.crit,
            tag_damage: def.bonus_tag_damage,
            armor_penetration: def.armor_penetration,
            rare: def.rare,
            value: def.value,
        };
    }
    let m = Multipliers::stat_switch(prefix);
    PrefixedStats {
        damage: round_bankers((def.damage as f32 * m.dmg) as f64) as i32,
        use_animation: round_bankers((def.use_animation as f32 * m.spd) as f64) as i32,
        use_time: round_bankers((def.use_time as f32 * m.spd) as f64) as i32,
        reuse_delay: round_bankers((def.reuse_delay as f32 * m.spd) as f64) as i32,
        mana: round_bankers((def.mana as f32 * m.mcst) as f64) as i32,
        knock_back: def.knock_back * m.kb,
        scale: def.scale * m.size,
        shoot_speed: def.shoot_speed * m.shtspd,
        crit: def.crit + m.crt,
        tag_damage: def.bonus_tag_damage + m.tagdmg,
        armor_penetration: def.armor_penetration + m.arpen,
        rare: shift_rare(def.rare, prefix, &m),
        value: ((def.value as f32) * Multipliers::value_multiplier(prefix, &m).powi(2)) as i32,
    }
}

/// The rarity ladder + clamp (`Item.cs:582-608`): the value multiplier shifts
/// `rare` by ±1/±2 and the band clamps to [-1, 11] (a quest-fish −11 stays).
/// The C# compares `(double)num2` — the f32 multiplier promoted to f64 —
/// against DOUBLE literals, so the compares run in f64: `1.05f` is
/// 1.04999995 (< 1.05, no +1 — the Quick 45 and the ×1.05 accessory tier
/// 62/69/73/77 stay put) and `0.8f` is 0.80000001 (> 0.8, the Weak-knockback
/// 56 takes −1, not −2). An f32-vs-f32-literal compare flips all six.
fn shift_rare(rare: i32, prefix: u16, m: &Multipliers) -> i32 {
    let num2 = Multipliers::value_multiplier(prefix, m) as f64;
    let mut rare = if num2 >= 1.2 {
        rare + 2
    } else if num2 >= 1.05 {
        rare + 1
    } else if num2 <= 0.8 {
        rare - 2
    } else if num2 <= 0.95 {
        rare - 1
    } else {
        rare
    };
    if rare > -11 {
        if rare < -1 {
            rare = -1;
        }
        if rare > 11 {
            rare = 11;
        }
    }
    rare
}

// --- The roll engine --------------------------------------------------------

/// The one draw the engine takes: the C# `UnifiedRandom.Next(int)` (`[0, max)`).
/// Runtime prefix rolls join their site's stream ([`UnifiedRandom`] — the
/// stage stream in-world, the bare-`Main.rand` stand-in in menus, S1-A-11);
/// the worldgen chest seam rolls on its pass stream (the blanket impl below).
pub trait PrefixRandom {
    fn next_max(&mut self, max: i32) -> i32;
}

/// The blanket adapter: every [`WorldGenRand`](tr_core::worldgen::chest_stock::WorldGenRand)
/// stream rolls prefixes directly — the runtime `prefix_rng` ([`UnifiedRandom`])
/// and the gen-time chest stocking's pass stream alike (S1-A-4: the same
/// stream the row draws ride, the C#'s single-`genRand` interleave at the
/// pass granularity).
impl<T: tr_core::worldgen::chest_stock::WorldGenRand + ?Sized> PrefixRandom for T {
    fn next_max(&mut self, max: i32) -> i32 {
        T::next(self, max)
    }
}

/// `Item.Prefix(prefixWeWant)` (`Item.cs:498-613`): returns the rolled prefix
/// (0 = none). The caller reads the applied stats with [`prefixed_stats`].
///
/// The modes: an exact id applies directly (a rejected multiplier set retries
/// from the category table); `-1` is the natural spawn roll (1/4 no prefix,
/// the reduced set 1/3 none); `-2` rolls a non-zero prefix (the best-value
/// marker feeds `rolledPrefixIsTopTier`, which [`reforge_roll`] returns); `-4`
/// clears to none. `-3` is the C# keep-current no-op (`Item.cs:513-516`):
/// this pure roll does not see the current prefix, so it returns 0 and draws
/// nothing; callers holding the item keep its prefix themselves (no production
/// caller passes `-3`).
pub fn roll_prefix<T: PrefixRandom + ?Sized>(
    kind: u16,
    prefix_want: i32,
    rng: &mut T,
) -> u16 {
    let Some(rollable) = rollable_prefixes(kind) else {
        // `CanHavePrefixes` gate — no roll, no draws (`Item.cs:509-512`).
        return 0;
    };
    if prefix_want == 0 || prefix_want == -3 {
        return 0;
    }
    let def = match crate::registry::item(kind) {
        Some(d) => d,
        None => return 0,
    };
    let mut rolled: i32 = prefix_want;
    loop {
        if rolled == -1 && rng.next_max(4) == 0 {
            rolled = 0;
        }
        if prefix_want < -1 {
            rolled = -1;
        }
        if (-3..=-1).contains(&rolled) {
            // `RollAPrefix` (`Item.cs:1134-1143`).
            rolled = rollable[rng.next_max(rollable.len() as i32) as usize] as i32;
        }
        if prefix_want == -1
            && in_set(REDUCED_NATURAL_CHANCE, rolled as u16)
            && rng.next_max(3) != 0
        {
            rolled = 0;
        }
        if prefix_want == -4 {
            rolled = 0;
        }
        let m = Multipliers::stat_switch(rolled as u16);
        if rolled != 0 && m.rejected(def) {
            // `flag = true; rolledPrefix = -1` — the retry rolls again
            // (including the natural 1/4 gate, `Item.cs:558-562`).
            rolled = -1;
            continue;
        }
        if prefix_want == -2 && rolled == 0 {
            rolled = -1;
            continue;
        }
        return rolled as u16;
    }
}

/// `Item.Prefix(int)`'s saved-prefix arm (`Item.cs:498-613`) for the `.plr`
/// load walk (`Player.Deserialize` calls `Prefix(fileIO.ReadByte())` on every
/// armor/dye/inventory/misc/bank/bank4/loadout/temp/refund slot): `0` and a
/// non-prefixable kind (`!CanHavePrefixes`, `:509-512`) carry no prefix and
/// take no draw; a positive byte rides when
/// `TryGetPrefixStatMultipliersForItem` (`:558`) accepts it (identity or a
/// visible rounded change -> no RNG) and is re-rolled through the
/// `while (flag)` loop (`Next(4)` zero arm + `RollAPrefix`, `:535-568`) on
/// the load-time `Main.rand` stream when it has no effect on the item.
pub(crate) fn apply_loaded_prefix<T: PrefixRandom + ?Sized>(
    kind: u16,
    prefix: u8,
    rng: &mut T,
) -> u8 {
    if prefix == 0 || !can_have_prefixes(kind) {
        return 0;
    }
    roll_prefix(kind, i32::from(prefix), rng) as u8
}

// --- A01-0027: the TE `ReadExtraData` post-decode re-roll pass --------------
//
// `validate_te_prefix` under [`defer_te_prefix_reroll`] keeps the raw wire
// prefix byte; these walkers replay `Item.Prefix(byte)` (`Item.cs:498-613`)
// slot by slot in the C# `ReadExtraData` order on the caller's stream: an
// accepted byte takes no draw, a rejected one retries through `Next(4)` /
// `RollAPrefix` (`:535-568`) — `apply_loaded_prefix` is that exact call.

fn reroll_te_slot<T: PrefixRandom + ?Sized>(
    slot: &mut Option<tr_core::tile_entities::TeItem>,
    rng: &mut T,
) {
    if let Some(item) = slot.as_mut() {
        item.prefix = apply_loaded_prefix(item.kind, item.prefix, rng);
    }
}

/// The `TeData` item slots in `ReadExtraData` order (item-holder triple;
/// hat-rack items then dyes, `TEHatRack.cs:86-111`; display-doll equip, dye,
/// misc, `TEDisplayDoll.cs:217-278`).
pub(crate) fn reroll_te_data_prefixes<T: PrefixRandom + ?Sized>(
    data: &mut tr_core::tile_entities::TeData,
    rng: &mut T,
) {
    use tr_core::tile_entities::TeData;
    match data {
        TeData::Item(slot) => reroll_te_slot(slot, rng),
        TeData::HatRack(items, dyes) => {
            for slot in items.iter_mut().chain(dyes.iter_mut()) {
                reroll_te_slot(slot, rng);
            }
        }
        TeData::DisplayDoll {
            equip, dye, misc, ..
        } => {
            for slot in equip.iter_mut().chain(dye.iter_mut()) {
                reroll_te_slot(slot, rng);
            }
            reroll_te_slot(misc, rng);
        }
        _ => {}
    }
}

/// One decoded entity (`TileEntity::read_net` from the `86` sharing message,
/// `TileEntity::read_cs_save` from the `10` trailer) — A01-0027.
pub(crate) fn reroll_te_entity_prefixes<T: PrefixRandom + ?Sized>(
    entity: &mut tr_core::tile_entities::TileEntity,
    rng: &mut T,
) {
    reroll_te_data_prefixes(&mut entity.data, rng);
}

fn reroll_wld_slot<T: PrefixRandom + ?Sized>(
    item: &mut tr_core::wld::sections::tile_entities::WldTeItem,
    rng: &mut T,
) {
    if item.kind <= 0 {
        return; // type 0 (air): `CanHavePrefixes` false, no draw
    }
    item.prefix = apply_loaded_prefix(item.kind as u16, item.prefix, rng);
}

/// The `.wld` TE section records after [`defer_te_prefix_reroll`], in file
/// order (the C# `LoadTileEntities` → `TileEntity.Read` → `ReadExtraData`
/// `item.Prefix(byte)` draws, `WorldFile.cs:3377-3392`) — A01-0027. Walks the
/// raw records, so a record the later validity pass drops still pays its draws
/// like the C#; the display doll's `gameVersion == 311` tail equate slot is
/// re-rolled in array order (the port's `WldTeExtra` keeps no version).
pub(crate) fn reroll_wld_tile_entities<T: PrefixRandom + ?Sized>(
    records: &mut [tr_core::wld::sections::tile_entities::WldTileEntity],
    rng: &mut T,
) {
    use tr_core::wld::sections::tile_entities::WldTeExtra;
    for rec in records.iter_mut() {
        match &mut rec.extra {
            WldTeExtra::Item { item } => reroll_wld_slot(item, rng),
            WldTeExtra::HatRack { items, dyes } => {
                for slot in items.iter_mut().chain(dyes.iter_mut()) {
                    if let Some(item) = slot.as_mut() {
                        reroll_wld_slot(item, rng);
                    }
                }
            }
            WldTeExtra::DisplayDoll {
                equip, dye, misc, ..
            } => {
                for slot in equip.iter_mut().chain(dye.iter_mut()) {
                    if let Some(item) = slot.as_mut() {
                        reroll_wld_slot(item, rng);
                    }
                }
                if let Some(item) = misc.as_mut() {
                    reroll_wld_slot(item, rng);
                }
            }
            _ => {}
        }
    }
}

/// The live tile entities after the native `.trwld` decode — A01-0027.
pub(crate) fn reroll_world_tile_entities<T: PrefixRandom + ?Sized>(
    world: &mut tr_core::World,
    rng: &mut T,
) {
    let ids: Vec<u32> = world
        .tile_entities
        .live_entities()
        .map(|e| e.id)
        .collect();
    for id in ids {
        if let Some(entity) = world.tile_entities.by_id_mut(id) {
            reroll_te_data_prefixes(&mut entity.data, rng);
        }
    }
}

/// `Item.Prefix`'s multiplier block (`Item.cs:571-611`) applied to a LIVE
/// item stats snapshot — the C# mutates the `Item` fields in place.
fn apply_prefix_stats(live: &mut PrefixedStats, prefix: u16) {
    let m = Multipliers::stat_switch(prefix);
    let mut num2 = Multipliers::value_multiplier(prefix, &m);
    live.damage = round_bankers((live.damage as f32 * m.dmg) as f64) as i32;
    live.use_animation = round_bankers((live.use_animation as f32 * m.spd) as f64) as i32;
    live.use_time = round_bankers((live.use_time as f32 * m.spd) as f64) as i32;
    live.reuse_delay = round_bankers((live.reuse_delay as f32 * m.spd) as f64) as i32;
    live.mana = round_bankers((live.mana as f32 * m.mcst) as f64) as i32;
    live.knock_back *= m.kb;
    live.scale *= m.size;
    live.shoot_speed *= m.shtspd;
    live.crit += m.crt;
    live.tag_damage += m.tagdmg;
    live.armor_penetration += m.arpen;
    live.rare = shift_rare(live.rare, prefix, &m);
    num2 *= num2;
    live.value = (live.value as f32 * num2) as i32;
}

/// `Item.Prefix(prefixWeWant)`'s roll loop (`Item.cs:523-568`) evaluated
/// against a LIVE item's stats, applying the chosen prefix's multiplier
/// block (`:571-611`) on success. Callers that invoke `Prefix` several times
/// on one item (`chest_gen::prefix_item_from_options`) need this: the C#
/// `Item` compounds its fields across every applied try and the next
/// `TryGetPrefixStatMultipliersForItem` (`:1058-1074`) reads those live values.
pub(crate) fn roll_prefix_live<T: PrefixRandom + ?Sized>(
    kind: u16,
    prefix_want: i32,
    live: &mut PrefixedStats,
    rng: &mut T,
) -> u16 {
    let Some(rollable) = rollable_prefixes(kind) else {
        return 0;
    };
    if prefix_want == 0 || prefix_want == -3 {
        return 0;
    }
    let mut rolled: i32 = prefix_want;
    loop {
        if rolled == -1 && rng.next_max(4) == 0 {
            rolled = 0;
        }
        if prefix_want < -1 {
            rolled = -1;
        }
        if (-3..=-1).contains(&rolled) {
            rolled = rollable[rng.next_max(rollable.len() as i32) as usize] as i32;
        }
        if prefix_want == -1
            && in_set(REDUCED_NATURAL_CHANCE, rolled as u16)
            && rng.next_max(3) != 0
        {
            rolled = 0;
        }
        if prefix_want == -4 {
            rolled = 0;
        }
        let m = Multipliers::stat_switch(rolled as u16);
        if rolled != 0
            && m.rejected_live(
                live.damage,
                live.use_animation,
                live.mana,
                live.knock_back,
            )
        {
            rolled = -1;
            continue;
        }
        if prefix_want == -2 && rolled == 0 {
            rolled = -1;
            continue;
        }
        apply_prefix_stats(live, rolled as u16);
        return rolled as u16;
    }
}

/// `Item.BestPrefixValue` (`Item.cs:1077-1094`): the max value multiplier
/// over the rollable table, counting only the prefixes that survive the
/// no-visible-change rejection (the vanilla takes `TryGet...`'s `out val`
/// when it returns true). 0 when the kind is not prefixable.
pub(crate) fn best_prefix_value(kind: u16) -> f32 {
    let Some(rollable) = rollable_prefixes(kind) else {
        return 0.0;
    };
    let Some(def) = crate::registry::item(kind) else {
        return 0.0;
    };
    let mut best = 0.0_f32;
    for &p in rollable {
        let m = Multipliers::stat_switch(p);
        if m.rejected(def) {
            continue;
        }
        best = best.max(Multipliers::value_multiplier(p, &m));
    }
    best
}

/// The reforge entry (`Main.ReforgeItemInReforgeSlot`, `Main.cs:43000-43031`):
/// the caller resets the stats first (the port recomputes from the defaults,
/// so the reset is the prefix field write), then rolls `Prefix(-2)`; the
/// bool is `rolledPrefixIsTopTier` — the rolled value multiplier equals the
/// table's best (`Item.cs:570`), which drives the BestReforge sound and the
/// 60-tick cooldown (`Main.cs:43007-43008`).
///
/// The `best > 0.0` guard is the port's safety net for a non-prefixable kind
/// (best 0, rolled 0): the C# never reaches `ReforgeItemInReforgeSlot` with
/// one — the slot's `CanHavePrefixes` gate (`ItemSlot.cs:1515-1520`) keeps it
/// out — so for every reachable prefixable kind `best > 0` and the equality
/// is the verbatim `num2 == num`.
pub(crate) fn reforge_roll(kind: u16, rng: &mut impl PrefixRandom) -> (u16, bool) {
    let rolled = roll_prefix(kind, -2, rng);
    let m = Multipliers::stat_switch(rolled);
    let best = best_prefix_value(kind);
    (
        rolled,
        best > 0.0 && Multipliers::value_multiplier(rolled, &m) == best,
    )
}

// --- The reforge presentation tail (S1-P-i45) -------------------------------
//
// `Main.ReforgeItemInReforgeSlot` (`Main.cs:43000-43031`) plays a sound and
// spawns particles AFTER the `Prefix(-2)` roll, all drawing the shared
// `Main.rand`. The port consumes those draws on the bare-`Main.rand` stand-in
// (`NamedRngs::global`) in the C#'s order so the shared-stream interleave
// stays exact. The sounds play through the existing
// `Audio::play_use_sound` façade (the audio-only `GetRandomPitch` draw rides
// `sound_style_random`, never the gameplay stream).
//
// A01-0028/A01-0066: the live path (`App::reforge_click` ->
// `reforge_presentation_tail_fx`) routes the two `RainbowRodHit` spawns
// through the real pool-aware `orchestrator_dust::rainbow_rod_hit` emitter and
// the three `BestReforge` spawns through `orchestrator_dust::best_reforge`, so
// the 267-sparkle dust lands in `DustPool` and the `Dust.NewDust` cull /
// pressure-band draws and early-outs (`Dust.cs:78-155`, `CloneDust`
// `if (num6 != 6000)`) depend on the live pool occupancy like the C#.
// The RNG-only callers (the flow replay witnesses, the secret-seed UI draws)
// keep the count-only helpers below: those are exact under the documented
// empty-pool / on-screen assumption (`Dust.NewDust`'s cull `Dust.cs:102-108`
// and pressure bands `:121-155` add no draws when the pool is empty and the
// spawn is on-screen, and the 267-sparkle body is then the pool-free 272-draw
// contract). The PrettySparkle / CreativeSacrificeParticle particle-pool
// requests remain the port-wide renderer skip (research/15: no particle
// renderer exists); their `Main.rand` draws are still consumed verbatim.

/// `Utils.NextVector2Circular` (`Utils.cs:1293-1296`): the unit draw
/// (`NextVector2Unit`, one `NextFloat`) THEN a second `NextFloat` radius
/// scale — two gameplay draws. The vector value is unused (the visuals are
/// skipped); only the stream advances.
fn reforge_circular_draws(rng: &mut UnifiedRandom) {
    rng.next_float(); // NextVector2Unit's angle, Utils.cs:1288-1291
    rng.next_float(); // the radius scale, Utils.cs:1295
}

/// `Dust.NewDust`'s RNG consumption (`Dust.cs:177-182`, `:197`) under the
/// documented pool assumption (no skip draws, no early-out): `Next(max(w,5)-4)`,
/// `Next(max(h,5)-4)`, `Next(-20,21)` ×2, `Next(3)`, `Next(-20,21)` — six
/// draws, in order. `NewDustPerfect` forwards w/h = 0 → clamped 5
/// (`Dust.cs:55-64`); `CloneDust` re-rolls a fresh `NewDust` (`Dust.cs:270-276`).
fn reforge_new_dust_draws(rng: &mut UnifiedRandom) {
    rng.next_max(1); // :177 — position.X, max(0,5)-4 = 1
    rng.next_max(1); // :178 — position.Y
    rng.next_range(-20, 21); // :179 — velocity.X
    rng.next_range(-20, 21); // :180 — velocity.Y
    rng.next_max(3); // :182 — frame.Y
    rng.next_range(-20, 21); // :197 — scale
}

/// `ParticleOrchestrator.Spawn_RainbowRodHit`'s RNG consumption
/// (`GameContent/Drawing/ParticleOrchestrator.cs:3462-3511`): 2 head floats
/// (`:3464`/`:3466`), then 6 sparkle iterations (`num2 = 6`, `:3465`/`:3467`)
/// each drawing `NextFloatDirection` (`:3469`) + `NextFloat` scale (`:3470`)
/// + `NextFloat` angle (`:3471`) + `NextVector2Circular(8,8)` (`:3475`, 2) +
/// 2 colour `NextFloat`s (`:3479`) = 7, then 12 dust iterations (`:3494`)
/// each drawing 2 colour `NextFloat`s (`:3496`) + `NewDust`'s 6 (`:3497`) +
/// `NextVector2Circular(1,1)` (`:3498`, 2) + `NextFloatDirection` (`:3499`) +
/// `NextFloat` scale (`:3501`) + `NextFloat` fadeIn (`:3502`) + `CloneDust`'s
/// `NewDust` 6 (`:3505`) = 19.
/// Total 2 + 6×7 + 12×19 = 272 draws (the settings' own circular is drawn by
/// the caller, `Main.cs:43012`/`:43017`, BEFORE this spawn).
///
/// The count-only `Spawn_RainbowRodHit` replay (A01-0028): the live reforge
/// tail (`reforge_presentation_tail_fx`, `fx = Some`) and every in-world site
/// run the full pool-aware emitter (`orchestrator_dust.rs::rainbow_rod_hit`);
/// this drain stays for the RNG-only contexts (`fx = None` replays, the
/// secret-seed UI draws). The 272 contract holds under the empty-pool /
/// on-screen assumption (the module note above) — a live pool past half
/// capacity takes the C# pressure-band draws/early-outs instead.
/// `pub(crate)` so the wiring witness can pin the stream equivalence.
pub(crate) fn reforge_rainbow_rod_hit_draws(rng: &mut UnifiedRandom) {
    rng.next_float(); // :3464 — num
    rng.next_float(); // :3466 — num3
    for _ in 0..6 {
        rng.next_float_direction(); // :3469
        rng.next_float(); // :3470 — vector2 scale
        rng.next_float(); // :3471 — f angle
        reforge_circular_draws(rng); // :3475 — NextVector2Circular(8,8)
        rng.next_float(); // :3479 — colour hue
        rng.next_float(); // :3479 — colour lightness
    }
    for _ in 0..12 {
        rng.next_float(); // :3496 — colour hue
        rng.next_float(); // :3496 — colour lightness
        reforge_new_dust_draws(rng); // :3497 — NewDust(..., 0, 0, 267)
        reforge_circular_draws(rng); // :3498 — NextVector2Circular(1,1)
        rng.next_float_direction(); // :3499
        rng.next_float(); // :3501 — scale
        rng.next_float(); // :3502 — fadeIn
        reforge_new_dust_draws(rng); // :3505 — CloneDust → NewDust
    }
}

/// `ParticleOrchestrator.Spawn_BestReforge`'s RNG consumption
/// (`GameContent/Drawing/ParticleOrchestrator.cs:3084-3102`): 8 iterations
/// (`:3088`) each drawing `NextVector2Circular(3,4)` (`:3090`, 2) = 16 draws.
/// The settings' own circular is drawn by the caller (`Main.cs:43023`) BEFORE
/// this spawn.
fn reforge_best_reforge_particle_draws(rng: &mut UnifiedRandom) {
    for _ in 0..8 {
        reforge_circular_draws(rng); // :3090
    }
}

/// `UIWorldCreation.OnFinishedSettingSeed`'s secret-seed unlock burst
/// (`UIWorldCreation.cs:854-889`, c2274): `NextVector2Circular(5,5)` (2 draws)
/// then `Spawn_RainbowRodHit` (`:856`, 272 draws), the second
/// `Spawn_RainbowRodHit` only when `_goBackTarget != this` (`:861-868`, the
/// keyboard came from the Advanced tab), the same pair with `vector3`
/// (`:869-882`), then three `Spawn_BestReforge` (`:883-889`, 16 draws each).
/// Draw-only: the port has no `SeedParticleSystem`; the `Main.rand` stream
/// still advances like the C#.
pub(crate) fn secret_seed_particle_draws(rng: &mut UnifiedRandom, two_sided: bool) {
    reforge_circular_draws(rng); // :855 — NextVector2Circular(5,5)
    reforge_rainbow_rod_hit_draws(rng); // :856
    if two_sided {
        reforge_rainbow_rod_hit_draws(rng); // :863
    }
    reforge_circular_draws(rng); // :869 — NextVector2Circular(5,5)
    reforge_rainbow_rod_hit_draws(rng); // :870
    if two_sided {
        reforge_rainbow_rod_hit_draws(rng); // :877
    }
    for _ in 0..3 {
        reforge_best_reforge_particle_draws(rng); // :885
    }
}

/// `UIWorldCreationAdvancedSecretSeedsList.Spawn_BestReforge`'s own
/// `Main.rand` draws (`UIWorldCreationAdvancedSecretSeedsList.cs:310-344`,
/// c1170 — the UI-state private copy, NOT the `ParticleOrchestrator` one):
/// 2 sparkle iterations each drawing `NextVector2Circular(3,4)` (2) +
/// `NextFloatDirection` (1) = 3, then one hue-base `NextFloat`, then 3 dust
/// iterations each drawing `hslToRgb` (2 `NextFloat`) + `UIDust.NewDust`
/// (6, the same shape as `reforge_new_dust_draws`) + `NextVector2Circular(1,1)`
/// (2) + `NextFloatDirection` (1) + scale/fadeIn (2) + the `vector3`
/// `NextFloatDirection` (1) + `CloneDust`'s `NewDust` (6) = 20. Total
/// 2×3 + 1 + 3×20 = 67 draws under the empty UI-dust pool.
fn ui_secret_best_reforge_draws(rng: &mut UnifiedRandom) {
    for _ in 0..2 {
        reforge_circular_draws(rng); // :316 — NextVector2Circular(3, 4)
        rng.next_float_direction(); // :317
    }
    rng.next_float(); // :324 — num
    for _ in 0..3 {
        rng.next_float(); // :327 — hue
        rng.next_float(); // :327 — lightness
        reforge_new_dust_draws(rng); // :328 — SeedDust.NewDust(..., 0, 0, 267)
        reforge_circular_draws(rng); // :329 — NextVector2Circular(1, 1)
        rng.next_float_direction(); // :330
        rng.next_float(); // :332 — scale
        rng.next_float(); // :333 — fadeIn
        rng.next_float_direction(); // :334 — vector3
        reforge_new_dust_draws(rng); // :338 — SeedDust.CloneDust → NewDust
    }
}

/// `ClickSecretSeed`'s enable burst (`UIWorldCreationAdvancedSecretSeedsList.cs:
/// 231-344`, c1170): the settings' `NextVector2Circular(10, 2)` (2 draws,
/// `:247`) + `Spawn_RainbowRodHit` (`:244`, 272 draws — the same body as
/// `ParticleOrchestrator`'s, `reforge_rainbow_rod_hit_draws`) + 9
/// `Spawn_BestReforge` (`:250`, `i < num + 1` with `num = 8`, 67 each) =
/// 877 `Main.rand` draws under the empty-dust pool. Draw-only: the
/// `ParticleRenderer`/`UIDust` visuals stay the documented deviation
/// (docs/ANALYSIS.md W4-d85); the shared stream advances like the C#.
pub(crate) fn secret_seeds_enable_particle_draws(rng: &mut UnifiedRandom) {
    reforge_circular_draws(rng); // :247 — NextVector2Circular(10, 2)
    reforge_rainbow_rod_hit_draws(rng); // :244 — Spawn_RainbowRodHit
    for _ in 0..9 {
        ui_secret_best_reforge_draws(rng); // :250 — Spawn_BestReforge
    }
}

/// The live reforge presentation tail context — A01-0028/A01-0066: the
/// `DustPool` / `SpawnCtx` / `World` the `RainbowRodHit` spawns draw against,
/// plus the `LocalPlayer.MountedCenter` (and `gravDir`) the C# anchors the
/// particles at (`Main.cs:43011-43023`).
pub(crate) struct ReforgeTailFx<'a> {
    pub dust: &'a mut tr_core::particles::DustPool,
    pub ctx: &'a tr_core::particles::SpawnCtx,
    pub world: &'a tr_core::World,
    pub mounted_center: glam::Vec2,
    pub grav_dir: f32,
}

/// The reforge presentation tail (`Main.ReforgeItemInReforgeSlot`,
/// `Main.cs:43000-43031`): the draws + sounds that follow the `Prefix(-2)`
/// roll, in the C#'s order on the shared `Main.rand` (the port's `global()`).
/// `top_tier` selects the branch:
/// - top: `BestReforge` sound (`:43007`, a trackable — no gameplay draw), the
///   60-tick cooldown (`:43008`, set by the caller), then two `RainbowRodHit`
///   spawns (settings circular `:43012`/`:43017` + the spawn body) and three
///   `BestReforge` spawns (settings circular `:43023` + the spawn body);
/// - non-top: `Item37` sound (`:43029`, case-2's one `Next(-6,7)` pitch draw).
/// `PopupText.NewText` (`:43004`) draws no `Main.rand` at spawn for the reforge
/// contexts (`PopupText.cs:194-412` — the effects are `ItemCraft`-only), so it
/// adds no draw.
///
/// With `fx = Some(...)` (the live `App::reforge_click` path) the particle
/// spawns run through the real pool-aware emitters (`orchestrator_dust::
/// rainbow_rod_hit` / `best_reforge`): the dust is spawned into the live
/// `DustPool` and the `Dust.NewDust` cull / pressure bands apply; `fx = None`
/// keeps the count-only replays (exact for an empty on-screen pool).
pub(crate) fn reforge_presentation_tail_fx(
    top_tier: bool,
    rng: &mut UnifiedRandom,
    audio: &mut crate::audio::Audio,
    fx: Option<&mut ReforgeTailFx<'_>>,
) {
    let Some(fx) = fx else {
        reforge_presentation_tail(top_tier, rng, audio);
        return;
    };
    if top_tier {
        // `:43007` — SoundID.BestReforge (trackable id 42, no gameplay draw;
        // the GetRandomPitch NextFloat rides the audio-only stream).
        if let Some(idx) = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "BestReforge")
        {
            audio.play_use_sound(idx as u16, -1.0, -1.0, 0.0, rng);
        }
        // A01-0028/A01-0066 — `Main.cs:43009-43025` through the live
        // emitters: `PositionInWorld = MountedCenter + (0, -16 * gravDir)`.
        let origin = fx.mounted_center + glam::Vec2::new(0.0, -16.0 * fx.grav_dir);
        // `:43009-43013` — RainbowRodHit #1: `MovementVector = (48,0) +
        // NextVector2Circular(16,16)`.
        let movement = glam::Vec2::new(48.0, 0.0)
            + crate::orchestrator_dust::next_vector2_circular(rng, 16.0, 16.0);
        let s1 = crate::orchestrator_dust::OrchestraSettings {
            position: origin,
            movement,
            info: 0,
            invoker: 0,
        };
        crate::orchestrator_dust::rainbow_rod_hit(&s1, rng, &mut *fx.dust, fx.ctx, fx.world);
        // `:43014-43018` — RainbowRodHit #2: `MovementVector = (0,16) +
        // NextVector2Circular(5,5)`.
        let movement = glam::Vec2::new(0.0, 16.0)
            + crate::orchestrator_dust::next_vector2_circular(rng, 5.0, 5.0);
        let s2 = crate::orchestrator_dust::OrchestraSettings {
            position: origin,
            movement,
            info: 0,
            invoker: 0,
        };
        crate::orchestrator_dust::rainbow_rod_hit(&s2, rng, &mut *fx.dust, fx.ctx, fx.world);
        // `:43019-43025` — three BestReforge spawns, each preceded by
        // `PositionInWorld = MountedCenter + NextVector2Circular(16,16)`.
        for _ in 0..3 {
            let _offset = crate::orchestrator_dust::next_vector2_circular(rng, 16.0, 16.0);
            crate::orchestrator_dust::best_reforge(rng);
        }
    } else {
        // `:43029` — SoundID.Item37 (case 2: the GetRandomPitch audio draw,
        // then ONE Main.rand.Next(-6,7) pitch roll after the attenuation gate).
        if let Some(idx) = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "Item37")
        {
            audio.play_use_sound(idx as u16, -1.0, -1.0, 0.0, rng);
        }
    }
}

/// The count-only reforge presentation tail (the RNG-only callers: the flow
/// replay witnesses and any caller with no live dust pool — exact for an
/// empty on-screen pool: 2×(2 + 272) + 3×(2 + 16) = 602 draws top-tier, one
/// `Next(-6,7)` otherwise). `App::reforge_click` uses
/// [`reforge_presentation_tail_fx`] with the live pool instead.
pub(crate) fn reforge_presentation_tail(
    top_tier: bool,
    rng: &mut UnifiedRandom,
    audio: &mut crate::audio::Audio,
) {
    if top_tier {
        // `:43007` — SoundID.BestReforge (trackable id 42, no gameplay draw).
        if let Some(idx) = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "BestReforge")
        {
            audio.play_use_sound(idx as u16, -1.0, -1.0, 0.0, rng);
        }
        // `:43009-43013` — RainbowRodHit #1: the settings' MovementVector
        // circular (`:43012`) then the count-only spawn body.
        reforge_circular_draws(rng); // :43012 — NextVector2Circular(16,16)
        reforge_rainbow_rod_hit_draws(rng);
        // `:43014-43018` — RainbowRodHit #2.
        reforge_circular_draws(rng); // :43017 — NextVector2Circular(5,5)
        reforge_rainbow_rod_hit_draws(rng);
        // `:43019-43025` — three BestReforge spawns.
        for _ in 0..3 {
            reforge_circular_draws(rng); // :43023 — NextVector2Circular(16,16)
            reforge_best_reforge_particle_draws(rng);
        }
    } else {
        // `:43029` — SoundID.Item37 (case 2: the GetRandomPitch audio draw,
        // then ONE Main.rand.Next(-6,7) pitch roll after the attenuation gate).
        if let Some(idx) = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "Item37")
        {
            audio.play_use_sound(idx as u16, -1.0, -1.0, 0.0, rng);
        }
    }
}

// --- The equipment pass -----------------------------------------------------

/// `Player.GrantPrefixBenefits` (`Player.cs:14040-14134`): the accessory
/// prefixes 62-80 grant flat player stats on equip. The caller gates on the
/// slot holding an accessory (the grant pass loops the accessory slots).
pub(crate) fn grant_prefix_benefits(prefix: u16, p: &mut Player) {
    match prefix {
        62 => p.stat_defense += 1,
        63 => p.stat_defense += 2,
        64 => p.stat_defense += 3,
        65 => p.stat_defense += 4,
        66 => p.mana_max += 20,
        67 => {
            p.melee_crit += 2;
            p.ranged_crit += 2;
            p.magic_crit += 2;
        }
        68 => {
            p.melee_crit += 4;
            p.ranged_crit += 4;
            p.magic_crit += 4;
        }
        69 => {
            p.melee_damage += 0.01;
            p.ranged_damage += 0.01;
            p.magic_damage += 0.01;
            p.minion_damage += 0.01;
        }
        70 => {
            p.melee_damage += 0.02;
            p.ranged_damage += 0.02;
            p.magic_damage += 0.02;
            p.minion_damage += 0.02;
        }
        71 => {
            p.melee_damage += 0.03;
            p.ranged_damage += 0.03;
            p.magic_damage += 0.03;
            p.minion_damage += 0.03;
        }
        72 => {
            p.melee_damage += 0.04;
            p.ranged_damage += 0.04;
            p.magic_damage += 0.04;
            p.minion_damage += 0.04;
        }
        73 => p.move_speed += 0.01,
        74 => p.move_speed += 0.02,
        75 => p.move_speed += 0.03,
        76 => p.move_speed += 0.04,
        77 => p.melee_speed_bonus += 0.01,
        78 => p.melee_speed_bonus += 0.02,
        79 => p.melee_speed_bonus += 0.03,
        80 => p.melee_speed_bonus += 0.04,
        _ => {}
    }
}

// --- Tests ------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::itemdata;

    /// The C# `Main.rand` stand-in: `new UnifiedRandom(seed)` (`S1-A-5`).
    fn test_rng(seed: i32) -> UnifiedRandom {
        UnifiedRandom::new(seed)
    }

    /// The exact C# stream: 20 natural rolls of the Iron Pickaxe (kind 1) from
    /// `UnifiedRandom::new(seed)` land the ids the decompiled `Item.Prefix`
    /// draws (`Item.cs:535-568`). Generated by a `dotnet` oracle that runs the
    /// decompiled `UnifiedRandom` through the same `Next(4)` / `Next(len)` /
    /// `Next(3)` order with the vanilla Iron Pickaxe tables — this is the
    /// test that fails if the engine ever goes back to a stand-in stream.
    #[test]
    fn natural_roll_matches_the_csharp_stream() {
        for (seed, expected) in [
            (
                0,
                [
                    0, 0, 38, 11, 57, 81, 0, 81, 13, 0, 0, 0, 39, 0, 57, 2, 14, 5, 59, 14,
                ],
            ),
            (
                42,
                [
                    6, 0, 7, 0, 10, 13, 0, 0, 0, 0, 0, 0, 0, 6, 43, 8, 0, 0, 0, 6,
                ],
            ),
            (
                -7,
                [
                    50, 43, 0, 0, 60, 5, 37, 14, 2, 40, 36, 0, 1, 44, 0, 0, 0, 0, 0, 5,
                ],
            ),
            (
                123_456_789,
                [
                    0, 59, 4, 0, 81, 53, 0, 0, 0, 36, 42, 5, 0, 59, 42, 6, 7, 50, 15, 45,
                ],
            ),
        ] {
            let mut rng = test_rng(seed);
            let got: Vec<u16> = (0..20).map(|_| roll_prefix(1, -1, &mut rng)).collect();
            assert_eq!(got, expected, "seed {seed}");
        }
    }

    /// The landed distribution over many seeds, again vs the C#: seeds `0..2000`
    /// x 20 natural rolls of the Iron Pickaxe = 40 000 landings, tallied by
    /// prefix id. The C# oracle produced this exact histogram (same loop, same
    /// `UnifiedRandom`), so this is a deterministic equality check, not a
    /// tolerance band: the rejected invisible-damage ids (3/12/46/51/55 — table
    /// positions 2/11/30/35/20) never land; 0 is the gate + reduced-set funnel.
    #[test]
    fn natural_roll_distribution_matches_the_csharp_over_many_seeds() {
        let expected: [(u16, u32); 36] = [
            (0, 17695),
            (1, 823),
            (2, 848),
            (4, 854),
            (5, 804),
            (6, 840),
            (7, 282),
            (8, 280),
            (9, 261),
            (10, 261),
            (11, 283),
            (13, 819),
            (14, 814),
            (15, 850),
            (36, 800),
            (37, 804),
            (38, 858),
            (39, 269),
            (40, 273),
            (41, 269),
            (42, 828),
            (43, 820),
            (44, 804),
            (45, 884),
            (47, 274),
            (48, 265),
            (49, 262),
            (50, 852),
            (53, 847),
            (54, 816),
            (56, 280),
            (57, 810),
            (59, 804),
            (60, 817),
            (61, 855),
            (81, 795),
        ];
        let mut counts = std::collections::BTreeMap::new();
        for seed in 0..2000 {
            let mut rng = test_rng(seed);
            for _ in 0..20 {
                *counts.entry(roll_prefix(1, -1, &mut rng)).or_insert(0u32) += 1;
            }
        }
        let got: Vec<(u16, u32)> = counts.into_iter().collect();
        assert_eq!(got, expected.to_vec());
    }

    #[test]
    fn tables_are_sorted_and_prefix_lists_verbatim() {
        // The membership sets must stay sorted for the binary searches; the
        // roll tables keep the vanilla order (the pick is an index into them).
        for set in [
            SWORDS_HAMMERS_AXES_PICKS,
            SPEARS_MACES_CHAINSAWS_DRILLS_PUNCH_CANNON,
            GUNS_BOWS,
            MAGIC,
            SUMMON,
            BOOMERANGS_CHAKRAMS,
            ITEMS_THAT_CAN_HAVE_LEGENDARY_2,
            CAN_GET_PREFIXES_EXCLUDED,
            REDUCED_NATURAL_CHANCE,
        ] {
            assert!(
                set.windows(2).all(|w| w[0] < w[1]),
                "a membership set lost its sort order"
            );
        }
        assert_eq!(PREFIXES_FOR_SWORDS.len(), 40);
        assert_eq!(PREFIXES_FOR_SPEARS.len(), 14);
        assert_eq!(PREFIXES_FOR_GUNS_BOWS.len(), 35);
        assert_eq!(PREFIXES_FOR_MAGIC.len(), 36);
        assert_eq!(PREFIXES_FOR_SUMMONS.len(), 22);
        assert_eq!(PREFIXES_FOR_BOOMERANGS.len(), 14);
        assert_eq!(PREFIXES_FOR_TERRARIAN.len(), 15);
        assert_eq!(PREFIXES_FOR_ACCESSORIES.len(), 19);
    }

    #[test]
    fn category_resolution_order() {
        // 56 Wooden Boomerang sits in both Swords and Boomerangs? No — it is
        // only a boomerang; the Swords set's early check takes 1909 (CandyCaneSword
        // is a sword). 3389 Terrarian: Legendary2 beats accessory.
        assert_eq!(rollable_prefixes(1909), Some(PREFIXES_FOR_SWORDS));
        // 55/119 are boomerangs only (the vanilla Swords set omits them —
        // the Swords overlap I suspected does not exist).
        assert_eq!(rollable_prefixes(55), Some(PREFIXES_FOR_BOOMERANGS));
        assert_eq!(rollable_prefixes(119), Some(PREFIXES_FOR_BOOMERANGS));
        assert_eq!(rollable_prefixes(3389), Some(PREFIXES_FOR_TERRARIAN));
        assert_eq!(rollable_prefixes(986), Some(PREFIXES_FOR_GUNS_BOWS));
        assert_eq!(rollable_prefixes(1260), Some(PREFIXES_FOR_MAGIC));
        assert_eq!(rollable_prefixes(1157), Some(PREFIXES_FOR_SUMMONS));
        // A dirt block (2) and a torch (8): no table, no draws.
        assert_eq!(rollable_prefixes(2), None);
        assert_eq!(rollable_prefixes(8), None);
        // Accessories: 950 (Ice Skates) prefixes; 267 (Guide Voodoo Doll —
        // an accessory) is on the denial list.
        assert_eq!(rollable_prefixes(950), Some(PREFIXES_FOR_ACCESSORIES));
        assert_eq!(rollable_prefixes(267), None);
        // The `!vanity` gate (`IsAPrefixableAccessory`, `Item.cs:1145-1152`):
        // the Jungle Rose (208), the Diamond Ring (2276), the Winter Cape
        // (2287) and the Solar Monolith (3539) are vanity accessories — the
        // denial list does NOT carry them, the flag refuses the table (and
        // with it every draw: `CanHavePrefixes` returns before any roll).
        for vanity in [208u16, 2276, 2287, 3539, 4822, 5075] {
            assert_eq!(rollable_prefixes(vanity), None, "vanity {vanity}");
        }
        // The functional pair still prefixes: the Aglet (285) and the
        // Band of Regeneration (49).
        assert_eq!(rollable_prefixes(285), Some(PREFIXES_FOR_ACCESSORIES));
        assert_eq!(rollable_prefixes(49), Some(PREFIXES_FOR_ACCESSORIES));
    }

    #[test]
    fn vanity_accessories_have_no_prefix_table() {
        // `IsAPrefixableAccessory` (`Item.cs:1145-1152`): `accessory &&
        // !vanity && CanGetPrefixes[type]`. The Jungle Rose (208) and the
        // voice-change items (5499 family, `DefaultToVoiceOverrideAccessory`
        // sets `vanity = true`, `Item.cs:40021-40022`) are vanity accessories
        // OUTSIDE the denial list — the old port let them roll; the C# never
        // does. The gate reads the generated `vanity` flag verbatim.
        let rose = crate::registry::item(208).unwrap();
        assert!(rose.accessory && rose.vanity);
        assert_eq!(rollable_prefixes(208), None);
        assert_eq!(rollable_prefixes(5499), None);
        assert_eq!(rollable_prefixes(5534), None);
        // The Whoopie Cushion (215) — vanity, not on the denial list either.
        assert_eq!(rollable_prefixes(215), None);
        // A NON-vanity accessory still rolls (950 Ice Skates).
        assert_eq!(rollable_prefixes(950), Some(PREFIXES_FOR_ACCESSORIES));
        // And the gate consumes no draws for the vanity kinds — the
        // `CanHavePrefixes` early return (`Item.cs:509-512`).
        let mut rng = test_rng(9);
        let before = rng.peek();
        for kind in [208, 215, 5499, 5534] {
            assert_eq!(roll_prefix(kind, -1, &mut rng), 0);
            assert_eq!(roll_prefix(kind, -2, &mut rng), 0);
        }
        assert_eq!(rng.peek(), before, "the vanity gate draws nothing");
    }

    #[test]
    fn w4_e15_category_pins_walk_every_arm_of_the_resolution_ladder() {
        // `GetRollablePrefixes` (`Item.cs:1096-1132`): one witness per arm,
        // including the 1.4.5 tails (the 6148-6173 band) and the membership
        // edges the machine census diffed (GameContent/Prefixes/PrefixLegacy.cs:65-82). The
        // membership sets are pairwise DISJOINT in the C# — the arm order
        // only matters for the accessory fallthrough (the last arm).
        // Swords (218 kinds): the first (1), the mid-inserted 4258, the
        // last (5688) and the tail-inserted 186/946/486.
        for kind in [1u16, 4258, 186, 946, 486, 5688] {
            assert_eq!(rollable_prefixes(kind), Some(PREFIXES_FOR_SWORDS), "sword {kind}");
        }
        // Spears/maces/chainsaws/drills/punch cannon (72): the leading 4463
        // (the C# list's FIRST member), the lunar chainsaws 2773/2778/2783/
        // 3463 (the corrections band — membership comes from the SET, not
        // the row), and the last (5687).
        for kind in [4463u16, 162, 2773, 2778, 2783, 3463, 5687] {
            assert_eq!(rollable_prefixes(kind), Some(PREFIXES_FOR_SPEARS), "spear {kind}");
        }
        // Guns/bows (93): 39 (the first), 5460 (the last), the 1.4.5 tail.
        for kind in [39u16, 986, 5117, 5460] {
            assert_eq!(rollable_prefixes(kind), Some(PREFIXES_FOR_GUNS_BOWS), "gun {kind}");
        }
        // Magic (82): 64 (the first) through the 6152-6173 tail — 6171 is
        // still a `PrefixLegacy.ItemSets.Magic` member (the static set lists
        // it although `ItemID.cs:1098` deprecates the id), 6173 the C#'s last.
        for kind in [64u16, 1260, 6152, 6155, 6171, 6173] {
            assert_eq!(rollable_prefixes(kind), Some(PREFIXES_FOR_MAGIC), "magic {kind}");
        }
        // Summon (46): 1157 (the first) through the 6148/6149/6161/6164 tail.
        for kind in [1157u16, 2535, 6148, 6149, 6161, 6164] {
            assert_eq!(rollable_prefixes(kind), Some(PREFIXES_FOR_SUMMONS), "summon {kind}");
        }
        // Boomerangs/chakrams (41): the unsorted C# inserts (561/1324/5298/
        // 5519 sit mid-list in GameContent/Prefixes/PrefixLegacy.cs:69) all resolve.
        for kind in [55u16, 561, 1324, 3030, 5298, 5519] {
            assert_eq!(rollable_prefixes(kind), Some(PREFIXES_FOR_BOOMERANGS), "boomerang {kind}");
        }
        // Legendary2 (1): the Terrarian only.
        assert_eq!(rollable_prefixes(3389), Some(PREFIXES_FOR_TERRARIAN));
        // The accessory fallthrough: functional (950) yes; the denial list
        // (267 guide doll, 6144-6146 the 1.4.5 vanity tails) no.
        assert_eq!(rollable_prefixes(950), Some(PREFIXES_FOR_ACCESSORIES));
        for denied in [267u16, 5112, 6144, 6145, 6146] {
            assert_eq!(rollable_prefixes(denied), None, "denied {denied}");
        }
        // The set edges stay OUT: 575 (Soul of Flight — a material inside
        // the swords id RANGE but not in the set), 5689 and 6174 (one past
        // the swords/magic maxima, plain non-accessory rows).
        assert_eq!(rollable_prefixes(575), None);
        assert_eq!(rollable_prefixes(5689), None);
        assert_eq!(rollable_prefixes(6174), None);
    }

    #[test]
    fn w4_e15_the_reduced_chance_set_pins_the_csharp_members() {
        // `PrefixID.Sets.ReducedNaturalChance` (`PrefixID.cs:9`): exactly
        // 18 ids — 7-11, 22-24, 29-31, 39-41, 47-49, 56. The gate
        // (`Item.cs:550`) fires ONLY for prefixWeWant == -1.
        let expected = [7u16, 8, 9, 10, 11, 22, 23, 24, 29, 30, 31, 39, 40, 41, 47, 48, 49, 56];
        assert_eq!(REDUCED_NATURAL_CHANCE, &expected[..]);
        // The neighbours are NOT reduced: 6/12, 21/25, 28/32, 38/42, 46/50,
        // 55/57 — a fat-fingered set edit lands here first.
        for p in [6u16, 12, 21, 25, 28, 32, 38, 42, 46, 50, 55, 57] {
            assert!(!in_set(REDUCED_NATURAL_CHANCE, p), "not reduced: {p}");
        }
        // The mode gate: an EXACT reduced id applies with no 1/3 draw (the
        // stream stays put — the C# checks `prefixWeWant == -1` first).
        let mut rng = test_rng(31);
        let before = rng.peek();
        assert_eq!(roll_prefix(1, 8, &mut rng), 8, "Terrible applies exact");
        assert_eq!(rng.peek(), before, "the exact mode draws nothing");
        // The reforge (-2) never runs the reduced gate either: the FIRST
        // attempt takes only Next(40) (rolled starts at -2, so the `Next(4)`
        // natural gate short-circuits — `Item.cs:538`); each rejection retry
        // re-enters with rolled == -1 and takes Next(4) (result overwritten
        // by the `prefixWeWant < -1` arm, `:542-545`) + Next(40). The replay
        // pins one draw per attempt and the picked ids value-for-value; every
        // draw consumes one internal sample, so the end-state equality alone
        // cannot tell a Next(3) from a Next(4) (both take a single step).
        let mut a = test_rng(77);
        let mut b = test_rng(77);
        let iron = crate::registry::item(1).unwrap();
        for _ in 0..400 {
            let rolled = roll_prefix(1, -2, &mut a);
            let mut first = true;
            loop {
                if !first {
                    b.next_max(4); // the retry's overwritten natural gate
                }
                first = false;
                let pick = PREFIXES_FOR_SWORDS[b.next_max(40) as usize];
                let m = Multipliers::stat_switch(pick);
                if !m.rejected(iron) {
                    assert_eq!(rolled, pick);
                    break;
                }
            }
        }
        assert_eq!(a.peek(), b.peek(), "-2 takes one Next(40) per attempt (+Next(4) per retry)");
    }

    #[test]
    fn the_roll_engine_reads_the_corrected_registry_row() {
        // F054 c2059: the deprecated Bejeweled Staff 6171 is in
        // `ItemID.Sets.Deprecated` (`ItemID.cs:1098`), so `SetDefaults`
        // `TurnToAir`s it (`Item.cs:41112-41115` / `:42076-42082`); its
        // registry row is the id-0 air row, not the old 27/15 correction.
        // The roll engine reads the live magic-table row instead: 165 Water
        // Bolt (`Item.cs:3062-3078`: damage 19, mana 10, useAnimation 17,
        // knockBack 5, magic = true). Adept (28: dmg 1.15, kb 1.05, mcst
        // 0.85) is visible on it (19×1.15 = 21.85 → 22 ≠ 19; 10×0.85 = 8.5
        // → 8 after banker's rounding), so the exact-id mode applies it.
        let water_bolt = crate::registry::item(165).unwrap();
        assert_eq!(
            (water_bolt.damage, water_bolt.mana, water_bolt.use_animation),
            (19, 10, 17)
        );
        let mut rng = test_rng(5);
        assert_eq!(roll_prefix(165, 28, &mut rng), 28);
        // The best value over the magic table also reads the live row:
        // Mythical (83) clears the rejection (19×1.15 → 22 visible, 10×0.9
        // → 9 visible, 17×0.9 → 15 visible) and its multiplier
        // 1.15×1.1×1.1×1.15×1.1 is the table's max.
        let best = best_prefix_value(165);
        let m = Multipliers::stat_switch(83);
        assert_eq!(best, Multipliers::value_multiplier(83, &m));
    }

    #[test]
    fn accessory_reforge_rolls_the_accessory_pool_and_flags_the_top_tier() {
        // The accessory reforge (`Prefix(-2)` on a non-vanity accessory):
        // every landing sits in the 62-80 pool, never 0, and the top tier is
        // the ×1.2 value group (65/72/76/80/68, `Item.cs:1054-1057`) — the
        // accessory ids carry no stat multipliers, so none is ever rejected
        // and the roll takes exactly ONE `Next(19)` per attempt.
        let mut rng = test_rng(0xACCE55);
        let mut tops = 0;
        for _ in 0..500 {
            let (p, top) = reforge_roll(950, &mut rng);
            assert_ne!(p, 0, "Prefix(-2) never lands none");
            assert!(PREFIXES_FOR_ACCESSORIES.contains(&p));
            if top {
                tops += 1;
                assert!(matches!(p, 65 | 72 | 76 | 80 | 68), "the ×1.2 tier");
            }
        }
        assert!(tops > 0, "the seeded stream must land the top tier");
        // One draw per roll: the accessory pool has no rejection, so 100
        // rolls consume exactly 100 draws (the stream state matches a
        // 100-draw replay).
        let mut a = test_rng(77);
        let mut b = test_rng(77);
        for _ in 0..100 {
            reforge_roll(950, &mut a);
            b.next_max(19);
        }
        assert_eq!(a.peek(), b.peek(), "one Next(19) per accessory reforge");
    }

    #[test]
    fn natural_roll_is_quarter_no_prefix() {
        // Deterministic distribution: 20 000 natural rolls of the Iron
        // Pickaxe (a sword-table kind) land ~1/4 on no prefix and never on an
        // off-table id.
        let mut rng = test_rng(0xC0FFEE);
        let (mut none, mut total, mut reduced) = (0, 0, 0);
        for _ in 0..20_000 {
            let p = roll_prefix(1, -1, &mut rng);
            total += 1;
            if p == 0 {
                none += 1;
            }
            if in_set(REDUCED_NATURAL_CHANCE, p) {
                reduced += 1;
            }
            assert!(PREFIXES_FOR_SWORDS.contains(&p) || p == 0);
        }
        assert_eq!(total, 20_000);
        // The bare 1/4 gate is the entry share; every rejected pick
        // (dmg 1.05 on damage 5 rounds back to 5, mana prefixes on 0 mana,
        // ...) re-enters through the same gate, so the landing share runs
        // well above 25% for low-stat items (vanilla behaves the same —
        // `Prefix(-1)`'s retry loop re-rolls the natural gate).
        assert!(
            none > 6_000 && none < 12_000,
            "no-prefix share {none} must sit in the rejection-funnel band"
        );
        // The reduced set (12 of the 40 sword-table ids; 18 members overall)
        // survives the 1/3 gate AND absorbs the rejection retries, so the
        // share runs far past the naive 12/40×1/3 — pin it visible but below
        // half the landings.
        assert!(reduced > 500 && reduced < 10_000, "reduced share {reduced}");
    }

    #[test]
    fn non_prefixable_kinds_consume_no_draws() {
        // The `CanHavePrefixes` early return keeps the stream intact — the
        // state after 100 dirt-drop rolls equals the state after none.
        let mut rng = test_rng(7);
        let before = rng.peek();
        for _ in 0..100 {
            assert_eq!(roll_prefix(2, -1, &mut rng), 0);
        }
        assert_eq!(rng.peek(), before, "the gate must consume no draws");
    }

    #[test]
    fn stat_switch_spot_checks() {
        // Forceful (38): kb ×1.15; Godly (59): kb+dmg ×1.15, crit +5.
        let iron = itemdata::ITEMS[1]; // Iron Pickaxe: damage 5, kb 2.0, anim 20
        let s = prefixed_stats(1, 38).unwrap();
        assert_eq!(s.knock_back, iron.knock_back * 1.15);
        assert_eq!(s.damage, 5);
        let s = prefixed_stats(1, 59).unwrap();
        assert_eq!(s.knock_back, iron.knock_back * 1.15);
        assert_eq!(s.damage, round_bankers(5.0 * 1.15) as i32);
        assert_eq!(s.crit, 5);
        // Slow (47): swing ×1.15 → useAnimation 20 → 23, useTime 13 → 15.
        let s = prefixed_stats(1, 47).unwrap();
        assert_eq!(s.use_animation, round_bankers(20.0 * 1.15) as i32);
        assert_eq!(s.use_time, round_bankers(13.0 * 1.15) as i32);
        // Agile (44): animation ×0.9 → 18, crit +3.
        let s = prefixed_stats(1, 44).unwrap();
        assert_eq!(s.use_animation, 18);
        assert_eq!(s.crit, 3);
    }

    #[test]
    fn invisible_changes_are_rejected_and_rolled_again() {
        // The Iron Pickaxe (damage 5, kb 2.0): Broken (39, dmg 0.7) rounds
        // 5×0.7 = 3.5 → banker's 4 ≠ 5 → visible, so it applies.
        let s = prefixed_stats(1, 39).unwrap();
        assert_eq!(s.damage, round_bankers(5.0 * 0.7) as i32);
        assert_eq!(s.damage, 4);
    }

    #[test]
    fn rejection_retry_never_lands_the_invisible_prefix() {
        // The Iron Pickaxe's mana is 0 — a mana-cost prefix (29 Inept,
        // mcst 1.1) rounds 0×1.1 = 0 == 0 → invisible → rejected. The exact
        // mode applies regardless of category but still honours the
        // rejection: the retry picks from the swords table, never landing 29.
        let mut rng = test_rng(3);
        for _ in 0..50 {
            assert_ne!(roll_prefix(1, 29, &mut rng), 29, "0 mana ×1.1 is invisible");
        }
    }

    #[test]
    fn value_and_rare_shift() {
        // Godly (59) on the Iron Pickaxe: value 2000 copper — the multiplier
        // squared then truncated.
        let m = Multipliers::stat_switch(59);
        let vm = Multipliers::value_multiplier(59, &m);
        let s = prefixed_stats(1, 59).unwrap();
        assert_eq!(s.value, (2000.0_f32 * vm * vm) as i32);
        assert!(vm >= 1.2, "Godly must clear the +2 rarity bar");
        assert_eq!(s.rare, 2);
        // Broken (39): dmg 0.7 × kb 0.8 = 0.56 ≤ 0.8 → rare −2, and the
        // clamp (`rare < -1 → -1`, `Item.cs:598-600`) lifts the pickaxe's
        // 0-rare to −1.
        let m = Multipliers::stat_switch(39);
        let vm = Multipliers::value_multiplier(39, &m);
        assert!((vm - 0.7 * 0.8).abs() < 1e-6, "Broken value {vm} = 0.7×0.8");
        let s = prefixed_stats(1, 39).unwrap();
        assert_eq!(s.rare, -1);
        // The clamp: a legendary bump on a rare-10 item lands on 11.
        assert_eq!(shift_rare(10, 59, &Multipliers::stat_switch(59)), 11);
    }

    #[test]
    fn accessory_prefixes_bump_value_only() {
        // 66 (the ×1.15 value tier — 64/71/75/79/66) grants no item stats:
        // the Ice Skates' (950) stats ride unchanged, the value ×1.3225,
        // and the ladder's ≥1.05 bar shifts the rare +1 (1.15f = 1.14999998
        // clears the double 1.05).
        let skates = itemdata::ITEMS[950];
        let s = prefixed_stats(950, 66).unwrap();
        assert_eq!(s.damage, skates.damage);
        assert_eq!(s.crit, skates.crit);
        assert_eq!(s.value, (skates.value as f32 * 1.15 * 1.15) as i32);
        assert_eq!(s.rare, skates.rare + 1);
    }

    #[test]
    fn rare_ladder_compares_the_promoted_double_not_the_f32_literal() {
        // `Item.cs:582-597` compares `(double)num2` against DOUBLE literals.
        // The ×1.05 tier's f32 product is 1.04999995 — BELOW the double 1.05
        // — so the Nimble (45) and the Hard/Jagged/Brisk/Wild accessories
        // (62/69/73/77) shift the rare by 0, not +1. An f32-vs-1.05f compare
        // (1.05f rounds to the same 1.04999995) would say `>=` and bump.
        for p in [45u16, 62, 69, 73, 77] {
            let m = Multipliers::stat_switch(p);
            let vm = Multipliers::value_multiplier(p, &m);
            assert!(
                (vm as f64) < 1.05,
                "prefix {p}: the f32 product {vm} promotes below the double 1.05"
            );
            assert_eq!(shift_rare(3, p, &m), 3, "prefix {p}: no rare shift");
        }
        // The Weak-knockback (56): kb 0.8f = 0.80000001 — ABOVE the double
        // 0.8 — so the ≤0.8 −2 arm refuses and the ≤0.95 −1 arm takes it.
        let m = Multipliers::stat_switch(56);
        let vm = Multipliers::value_multiplier(56, &m);
        assert!((vm as f64) > 0.8);
        assert_eq!(shift_rare(3, 56, &m), 2, "56: −1, not −2");
        // The Sluggish (48): spd 1.2 → vm = 2 − 1.2f = 0.79999995, BELOW the
        // double 0.8 — the −2 arm takes it (both compare forms agree here;
        // the pin keeps the pair honest).
        let m = Multipliers::stat_switch(48);
        assert_eq!(shift_rare(3, 48, &m), 1, "48: −2");
        // The ×1.2 tier (65/68/72/76/80): 1.2f = 1.20000005 clears the
        // double 1.2 → +2, capped at 11.
        for p in [65u16, 68, 72, 76, 80] {
            let m = Multipliers::stat_switch(p);
            assert_eq!(shift_rare(3, p, &m), 5, "prefix {p}: +2");
        }
        // The ×1.15 tier (64/66/71/75/79): 1.15f = 1.14999998 clears the
        // double 1.05 but not 1.2 → +1.
        for p in [64u16, 66, 71, 75, 79] {
            let m = Multipliers::stat_switch(p);
            assert_eq!(shift_rare(3, p, &m), 4, "prefix {p}: +1");
        }
        // The clamp floor: a shifted rare inside the band clamps to −1.
        assert_eq!(shift_rare(0, 39, &Multipliers::stat_switch(39)), -1);
        // The quest-fish exemption (`Item.cs:598`'s `if (this.rare > -11)`
        // gate) reads the POST-SHIFT value: a −11 base shifted to −13 by
        // the ≤0.8 arm stays BELOW the gate (−13 > −11 is false), so the
        // clamp never runs and −13 survives (gate V4 re-pin: the i49
        // witness expected −11 — neither the pre- nor post-shift value
        // the C# produces).
        assert_eq!(shift_rare(-11, 39, &Multipliers::stat_switch(39)), -13);
        // A prefix that leaves −11 untouched keeps it (the neutral arm —
        // the actual quest-fish shape: −11 is not > −11, clamp skipped).
        assert_eq!(shift_rare(-11, 0, &Multipliers::stat_switch(0)), -11);
    }

    #[test]
    fn the_rejection_and_best_value_read_the_corrected_registry_row() {
        // F054 c2059: 6171 is a deprecated id (`ItemID.cs:1098`; `Item.cs:
        // 41112-41115` TurnToAir → `SetDefaults(0)`) — its row is the id-0
        // air row (damage −1, kb 0). The rejection / best-value seam runs on
        // a live magic row: 165 Water Bolt (`Item.cs:3062-3078`: damage 19,
        // knockBack 5, mana 10).
        let water_bolt = crate::registry::item(165).unwrap();
        assert_eq!((water_bolt.damage, water_bolt.mana), (19, 10));
        // Forceful (38, kb ×1.15) survives on the live knockback 5 row
        // (5 × 1.15 = 5.75 ≠ 5); the air row's kb 0 would reject it
        // (`Item.cs:1070-1073`).
        let mut rng = test_rng(5);
        assert_eq!(roll_prefix(165, 38, &mut rng), 38);
        // The best value scans the live magic table: the top tier 83
        // (Mythical) beats every other magic id.
        let best = best_prefix_value(165);
        let m83 = Multipliers::stat_switch(83);
        assert_eq!(best, Multipliers::value_multiplier(83, &m83));
    }

    #[test]
    fn grant_prefix_benefits_sums() {
        let w = crate::test_world_helpers::ground();
        let mut p = crate::player::Player::spawn(&w);
        let base = (p.stat_defense, p.mana_max, p.melee_crit, p.move_speed);
        grant_prefix_benefits(65, &mut p); // Warding: defense +4
        grant_prefix_benefits(68, &mut p); // Lucky: crit +4
        grant_prefix_benefits(76, &mut p); // Quick2: moveSpeed +4%
        grant_prefix_benefits(80, &mut p); // Violent: meleeSpeed +4%
        grant_prefix_benefits(66, &mut p); // Arcane: mana +20
        grant_prefix_benefits(72, &mut p); // Menacing tier: dmg +4%
        assert_eq!(p.stat_defense, base.0 + 4);
        assert_eq!(p.melee_crit, base.2 + 4);
        assert_eq!(p.ranged_crit, base.2 + 4);
        assert_eq!(p.magic_crit, base.2 + 4);
        assert!((p.melee_damage - 1.04).abs() < 1e-6);
        assert!((p.ranged_damage - 1.04).abs() < 1e-6);
        assert!((p.magic_damage - 1.04).abs() < 1e-6);
        assert!((p.minion_damage - 1.04).abs() < 1e-6);
        assert!((p.move_speed - (base.3 + 0.04)).abs() < 1e-6);
        assert!((p.melee_speed_bonus - 0.04).abs() < 1e-6);
        assert_eq!(p.mana_max, base.1 + 20);
    }

    #[test]
    fn best_prefix_value_matches_the_visible_table() {
        // The Iron Pickaxe: 81 (the swords' top universal tier — kb 1.15,
        // dmg 1.15, crt 5, spd 0.9, size 1.1) beats Godly (59, 1.4547):
        // 1.15·(2−0.9)·1.1·1.15·1.1 = 1.7602. The invisible ones (dmg 1.05
        // on damage 5, mana tiers on 0 mana) drop out of the max too.
        let best = best_prefix_value(1);
        let m = Multipliers::stat_switch(81);
        let legendary = Multipliers::value_multiplier(81, &m);
        assert_eq!(best, legendary);
        // A non-prefixable kind: 0 (vanilla returns 0 for a null table).
        assert_eq!(best_prefix_value(2), 0.0);
    }

    #[test]
    fn reforge_roll_never_lands_none_and_flags_the_top_tier() {
        let mut rng = test_rng(0xBEEF);
        let mut tops = 0;
        for _ in 0..500 {
            let (p, top) = reforge_roll(1, &mut rng);
            assert_ne!(p, 0, "Prefix(-2) never lands none");
            assert!(PREFIXES_FOR_SWORDS.contains(&p));
            if top {
                tops += 1;
                assert_eq!(p, 81, "the pickaxe's top tier is 81");
            }
        }
        assert!(tops > 0, "the seeded stream must land the top tier");
        // The reforge of a non-prefixable kind keeps nothing.
        let (p, top) = reforge_roll(2, &mut rng);
        assert_eq!((p, top), (0, false));
    }

    #[test]
    fn exact_and_special_modes() {
        let mut rng = test_rng(11);
        // An exact prefix applies regardless of category when visible.
        assert_eq!(roll_prefix(1, 5, &mut rng), 5);
        // -3 keeps (no-op), 0 refuses, -4 clears, -2 never rolls 0.
        assert_eq!(roll_prefix(1, -3, &mut rng), 0);
        assert_eq!(roll_prefix(1, 0, &mut rng), 0);
        assert_eq!(roll_prefix(1, -4, &mut rng), 0);
        for _ in 0..100 {
            assert_ne!(roll_prefix(1, -2, &mut rng), 0);
        }
    }

    #[test]
    fn the_roll_engine_reads_the_corrected_registry_seam() {
        // F054 c2059: the deprecated 6171 Bejeweled Staff is air
        // (`ItemID.cs:1098`; `Item.cs:41112-41115`), so the magic-table
        // tail is pinned on a live row: 165 Water Bolt (`Item.cs:3062-3078`,
        // `PrefixLegacy.cs:73` Magic membership; not in the swords / spears /
        // guns sets).
        assert_eq!(rollable_prefixes(165), Some(PREFIXES_FOR_MAGIC));
        let water_bolt = crate::registry::item(165).unwrap();
        assert_eq!(water_bolt.damage, 19);
        assert_eq!(water_bolt.mana, 10);
        // The magic top tier 83 (dmg 1.15, kb 1.15, crt 5, spd 0.9, mcst
        // 0.9) survives the rejection on the live row (damage 19 / mana 10
        // / useAnimation 17 all round to a different value).
        let best = best_prefix_value(165);
        let m83 = Multipliers::stat_switch(83);
        assert!(
            !m83.rejected(water_bolt),
            "83 is visible on the Water Bolt row"
        );
        assert_eq!(best, Multipliers::value_multiplier(83, &m83));
        // A reforge never lands none; the top-tier flag fires exactly when
        // the rolled multiplier equals the best (the verbatim `num2 == num`,
        // `Item.cs:570`) — checked per roll, no fragile "the seed must land
        // it" assumption.
        let mut rng = test_rng(0x5EED);
        for _ in 0..400 {
            let (p, top) = reforge_roll(165, &mut rng);
            assert_ne!(p, 0);
            assert!(PREFIXES_FOR_MAGIC.contains(&p));
            let mp = Multipliers::stat_switch(p);
            assert_eq!(top, Multipliers::value_multiplier(p, &mp) == best);
            if top {
                assert_eq!(p, 83, "83 is the magic table's unique top tier");
            }
        }
    }

    /// c1507 — the `21`/`90` ItemDrop reader applies `Item.Prefix(num159)`
    /// (`MessageBuffer.cs:1530-1533`), not `CanRollPrefix` membership
    /// (`Item.cs:615-630`): any positive id is kept when the kind is
    /// prefixable and `TryGetPrefixStatMultipliersForItem` sees a visible
    /// change (`Item.cs:558-568`); a rejected set retries with `Next(4)` +
    /// `RollAPrefix`'s `Next(rollable.Length)` (`:538-551`, `:1134-1143`).
    /// `app/netglue.rs::apply_item_state` routes the wire byte through
    /// `roll_prefix`; the old membership-only `sanitize_prefix` is gone.
    #[test]
    fn c1507_exact_item_drop_prefix_follows_item_prefix() {
        // Exact positive off-table id 99: identity multipliers, accepted
        // with no draw (`TryGetPrefixStatMultipliersForItem` defaults to 1f,
        // `Item.cs:706-715`, then the tail returns true).
        let mut rng = test_rng(5);
        let before = rng.peek();
        assert_eq!(roll_prefix(1, 99, &mut rng), 99);
        assert_eq!(rng.peek(), before, "accepted exact prefix draws nothing");
        // Kind 15 Copper Watch (accessory, damage -1, useAnimation 100,
        // mana 0, kb 0): prefix 5 (dmg 1.15) rounds -1×1.15 → -1 (invisible
        // → rejected, `Item.cs:1058-1061`); the retry takes the `Next(4)`
        // gate then `RollAPrefix`'s `Next(19)` and lands 0 or an accessory.
        let mut rng = test_rng(9);
        let mut probe = test_rng(9);
        let gate = probe.next_max(4);
        let p = roll_prefix(15, 5, &mut rng);
        assert_ne!(p, 5, "the rejected exact prefix was redrawn");
        let mut replay = test_rng(9);
        assert_eq!(replay.next_max(4), gate);
        if gate == 0 {
            assert_eq!(p, 0, "Next(4) == 0 resets the retry to no prefix");
        } else {
            let pick = PREFIXES_FOR_ACCESSORIES[replay.next_max(19) as usize];
            assert_eq!(p, pick, "the redraw is RollAPrefix's table pick");
        }
        assert_eq!(rng.peek(), replay.peek(), "Next(4) [+ Next(19)] draws");
        // 0 and non-prefixable kinds return before any draw
        // (`Item.cs:505-512`).
        let before = rng.peek();
        assert_eq!(roll_prefix(1, 0, &mut rng), 0);
        assert_eq!(roll_prefix(2, 5, &mut rng), 0);
        assert_eq!(rng.peek(), before, "Prefix(0)/non-prefixable draw nothing");
    }

    #[test]
    fn vanity_accessories_are_not_prefixable() {
        // `IsAPrefixableAccessory` (`Item.cs:1145-1152`): `accessory &&
        // !vanity && CanGetPrefixes[type]`. The Jungle Rose (208) is an
        // accessory with `vanity = true` (`Item.cs:3576-3580`), so it has no
        // rollable table even though it is absent from the denial list.
        assert!(itemdata::ITEMS[208].accessory);
        assert!(itemdata::ITEMS[208].vanity);
        assert_eq!(rollable_prefixes(208), None);
        assert!(!can_have_prefixes(208));
        // A non-vanity accessory (950 Ice Skates) still prefixes.
        assert!(!itemdata::ITEMS[950].vanity);
        assert_eq!(rollable_prefixes(950), Some(PREFIXES_FOR_ACCESSORIES));
        // The denial-list guide doll (267) stays excluded regardless.
        assert_eq!(rollable_prefixes(267), None);
    }

    /// The TE `ReadExtraData` decode gate (`TEItemFrame.cs:50-51`):
    /// `TeItem::read` routes a non-zero kind's wire byte through
    /// [`validate_te_prefix`] (`Item.Prefix(byte)`, `Item.cs:505-512`,
    /// `:558-562`).
    #[test]
    fn te_item_read_validates_the_wire_prefix_like_item_prefix() {
        // Non-prefixable kinds (29 Life Crystal, 75 Fallen Star) drop any byte.
        assert_eq!(validate_te_prefix(29, 81), 0);
        assert_eq!(validate_te_prefix(75, 42), 0);
        // Prefixable sword (3507 Copper Shortsword): valid Legendary 81 stays;
        // Dangerous 3 rounds 5 * 1.05 back to 5 and is rejected to 0.
        assert_eq!(validate_te_prefix(3507, 81), 81);
        assert_eq!(validate_te_prefix(3507, 3), 0);
        // Prefix 7 only changes size, never rejected by `:1058-1074`.
        assert_eq!(validate_te_prefix(3521, 7), 7);
        // End-to-end through the tr-core hook installed at app boot.
        install_te_prefix_validator();
        let mut w = tr_core::binio::Writer::new();
        w.i16(29);
        w.u8(81);
        w.i16(1);
        let item =
            tr_core::tile_entities::TeItem::read(&mut tr_core::binio::Reader::new(&w.into_inner()))
                .expect("triple");
        assert_eq!(
            item,
            tr_core::tile_entities::TeItem {
                kind: 29,
                prefix: 0,
                stack: 1,
            }
        );
        let mut w = tr_core::binio::Writer::new();
        w.i16(3507);
        w.u8(81);
        w.i16(1);
        let item =
            tr_core::tile_entities::TeItem::read(&mut tr_core::binio::Reader::new(&w.into_inner()))
                .expect("triple");
        assert_eq!(
            item,
            tr_core::tile_entities::TeItem {
                kind: 3507,
                prefix: 81,
                stack: 1,
            }
        );
    }

    #[test]
    fn the_reforge_tail_consumes_the_cited_draws() {
        // The top-tier tail (`Main.cs:43005-43025`): BestReforge sound (no
        // gameplay draw — trackable), then 2×(settings circular 2 +
        // RainbowRodHit body 272) + 3×(settings circular 2 + BestReforge body
        // 16) = 2×274 + 3×18 = 602 gameplay draws. The non-top tail
        // (`Main.cs:43029`): Item37's case-2 pitch roll = 1 draw. Each helper
        // is replayed against a hand-built draw sequence on a twin stream in
        // the C#'s call order; every draw advances one internal sample, so the
        // state equality pins the COUNT, not the order.
        // RainbowRodHit body: 2 + 6×7 + 12×19 = 272
        // (GameContent/Drawing/ParticleOrchestrator.cs:3462-3511).
        let mut a = test_rng(0x7A11);
        let mut b = test_rng(0x7A11);
        reforge_rainbow_rod_hit_draws(&mut a);
        b.next_float(); // :3464
        b.next_float(); // :3466
        for _ in 0..6 {
            b.next_float_direction(); // :3469
            b.next_float(); // :3470
            b.next_float(); // :3471
            b.next_float(); // :3475 circular unit
            b.next_float(); // :3475 circular radius
            b.next_float(); // :3479 hue
            b.next_float(); // :3479 lightness
        }
        for _ in 0..12 {
            b.next_float(); // :3496 hue
            b.next_float(); // :3496 lightness
            // :3497 — NewDust's 6: position x/y, velocity x/y, frame, scale.
            b.next_max(1);
            b.next_max(1);
            b.next_range(-20, 21);
            b.next_range(-20, 21);
            b.next_max(3);
            b.next_range(-20, 21);
            b.next_float(); // :3498 circular unit
            b.next_float(); // :3498 circular radius
            b.next_float_direction(); // :3499
            b.next_float(); // :3501 scale
            b.next_float(); // :3502 fadeIn
            // :3505 — CloneDust re-runs NewDust: 6 more (19 per iteration).
            b.next_max(1);
            b.next_max(1);
            b.next_range(-20, 21);
            b.next_range(-20, 21);
            b.next_max(3);
            b.next_range(-20, 21);
        }
        assert_eq!(a, b, "Spawn_RainbowRodHit consumes 272 draws (replay mirrors the cited order)");
        // Spawn_BestReforge: 8×NextVector2Circular(2) = 16.
        let mut a = test_rng(123);
        let mut b = test_rng(123);
        reforge_best_reforge_particle_draws(&mut a);
        for _ in 0..16 {
            b.next_float();
        }
        assert_eq!(a, b, "Spawn_BestReforge = 8×NextVector2Circular(2) = 16");
        // The settings circular is 2 draws.
        let mut a = test_rng(99);
        let mut b = test_rng(99);
        reforge_circular_draws(&mut a);
        b.next_float();
        b.next_float();
        assert_eq!(a, b, "NextVector2Circular = unit + radius = 2");
        // NewDust is 6 draws in the cited order.
        let mut a = test_rng(7);
        let mut b = test_rng(7);
        reforge_new_dust_draws(&mut a);
        b.next_max(1);
        b.next_max(1);
        b.next_range(-20, 21);
        b.next_range(-20, 21);
        b.next_max(3);
        b.next_range(-20, 21);
        assert_eq!(a, b, "NewDust = 6 draws (Dust.cs:177-182,:197)");
    }

    #[test]
    fn the_reforge_tail_branches_on_top_tier() {
        // The non-top branch plays Item37 (one case-2 pitch draw on the
        // gameplay stream); the top branch plays BestReforge (the id-42
        // trackable — no gameplay sound draw) + the particle draws. Both run
        // on the caller's stream, so each branch is pinned end-to-end against
        // a known draw sequence: a swapped or miscounted tail fails.
        let mut audio = crate::audio::Audio::new(None);
        // Non-top: exactly Item37's case-2 pitch roll, `Main.rand.Next(-6, 7)`
        // (`Main.cs:43029`, `LegacySoundPlayer.cs:632`).
        let mut rng = test_rng(0xB0B);
        let mut twin = test_rng(0xB0B);
        reforge_presentation_tail(false, &mut rng, &mut audio);
        twin.next_range(-6, 7);
        assert_eq!(rng, twin, "the non-top tail is exactly one Next(-6,7)");
        // Top: `Main.cs:43005-43025` — 2×(settings circular 2 + RainbowRodHit
        // 272) + 3×(settings circular 2 + BestReforge 16) = 548 + 54 = 602,
        // the composition replayed helper-for-helper (the helper bodies are
        // pinned against hand-built draws in the test above).
        let mut rng_top = test_rng(0xB0B);
        let mut twin_top = test_rng(0xB0B);
        reforge_presentation_tail(true, &mut rng_top, &mut audio);
        for _ in 0..2 {
            reforge_circular_draws(&mut twin_top);
            reforge_rainbow_rod_hit_draws(&mut twin_top);
        }
        for _ in 0..3 {
            reforge_circular_draws(&mut twin_top);
            reforge_best_reforge_particle_draws(&mut twin_top);
        }
        assert_eq!(rng_top, twin_top, "the top-tier tail is the cited structure");
        // And the literal count: 602 single-sample draws from the same seed.
        let mut six02 = test_rng(0xB0B);
        for _ in 0..602 {
            six02.next_float(); // one internal sample each
        }
        assert_eq!(rng_top, six02, "the top-tier tail is 2×274 + 3×18 = 602 draws");
    }

    /// A01-0027: the TE `ReadExtraData` `item.Prefix(byte)` decode
    /// (`Item.cs:498-613`) keeps the raw wire byte for a prefixable kind inside
    /// [`defer_te_prefix_reroll`] and the post-decode walker replays
    /// `Item.Prefix(byte)` on the caller's stream: rejected -> `Next(4)` +
    /// `RollAPrefix`, accepted -> byte kept with no draw.
    #[test]
    fn a01_0027_te_decode_deferred_reroll_matches_item_prefix() {
        use tr_core::tile_entities::{TeData, TeItem, TeKind, TileEntity};
        use tr_core::wld::sections::tile_entities::{WldTeExtra, WldTeItem, WldTileEntity};
        install_te_prefix_validator();
        let encoded = |kind: i16, prefix: u8| {
            let mut w = tr_core::binio::Writer::new();
            w.i16(kind);
            w.u8(prefix);
            w.i16(1);
            w.into_inner()
        };
        // Outside the defer scope the RNG-less gate keeps zeroing a rejected
        // prefix (3507 Copper Shortsword, damage 5: Dangerous 3 rounds 5*1.05
        // back to 5, `Item.cs:558-562`).
        let raw = encoded(3507, 3);
        let plain = TeItem::read(&mut tr_core::binio::Reader::new(&raw)).expect("triple");
        assert_eq!(plain.prefix, 0);
        // Inside the defer scope the raw byte is kept for the re-roll pass;
        // a non-prefixable kind still collapses to 0 (no draw, `Item.cs:509-512`).
        let deferred = {
            let _g = defer_te_prefix_reroll();
            TeItem::read(&mut tr_core::binio::Reader::new(&raw)).expect("triple")
        };
        assert_eq!(deferred, TeItem { kind: 3507, prefix: 3, stack: 1 });
        let non = {
            let _g = defer_te_prefix_reroll();
            TeItem::read(&mut tr_core::binio::Reader::new(&encoded(29, 81))).expect("triple")
        };
        assert_eq!(non.prefix, 0, "non-prefixable kind collapses to 0");
        // The entity walker re-rolls the rejected byte exactly like
        // `roll_prefix(kind, 3)` (`Next(4)` then `RollAPrefix`).
        let mut rng = test_rng(0x27A);
        let mut twin = test_rng(0x27A);
        let want = roll_prefix(3507, 3, &mut twin);
        assert_ne!(want, 3);
        assert_ne!(twin, test_rng(0x27A), "the rejected byte consumed draws");
        let mut entity = TileEntity {
            id: 1,
            x: 2,
            y: 3,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(deferred)),
        };
        reroll_te_entity_prefixes(&mut entity, &mut rng);
        assert_eq!(rng, twin, "Next(4) + RollAPrefix draws match roll_prefix(kind, 3)");
        assert_eq!(
            entity.data,
            TeData::Item(Some(TeItem {
                kind: 3507,
                prefix: want as u8,
                stack: 1,
            }))
        );
        // An accepted prefix is kept and consumes no draw.
        let mut accepted = TeData::Item(Some(TeItem {
            kind: 3507,
            prefix: 81,
            stack: 1,
        }));
        let mut rng_ok = test_rng(0x99);
        let before = rng_ok.clone();
        reroll_te_data_prefixes(&mut accepted, &mut rng_ok);
        assert_eq!(rng_ok, before);
        assert_eq!(
            accepted,
            TeData::Item(Some(TeItem {
                kind: 3507,
                prefix: 81,
                stack: 1,
            }))
        );
        // The `.wld` section walker: hat-rack items in file order; a rejected
        // slot re-rolls, an accepted one (3507/81) takes no draw.
        let mut records = vec![WldTileEntity {
            id: 0,
            ty: TeKind::HatRack as u8,
            x: 5,
            y: 5,
            extra: WldTeExtra::HatRack {
                items: [
                    Some(WldTeItem {
                        kind: 3507,
                        prefix: 3,
                        stack: 1,
                    }),
                    Some(WldTeItem {
                        kind: 3507,
                        prefix: 81,
                        stack: 1,
                    }),
                ],
                dyes: [None, None],
            },
        }];
        let mut rng_w = test_rng(0x27A);
        let mut twin_w = test_rng(0x27A);
        let want_w = roll_prefix(3507, 3, &mut twin_w);
        reroll_wld_tile_entities(&mut records, &mut rng_w);
        assert_eq!(rng_w, twin_w, "the .wld walker draws like Item.Prefix(byte)");
        match &records[0].extra {
            WldTeExtra::HatRack { items, .. } => {
                assert_eq!(items[0].as_ref().map(|i| i.prefix), Some(want_w as u8));
                assert_eq!(items[1].as_ref().map(|i| i.prefix), Some(81));
            }
            _ => panic!("hat rack"),
        }
    }

    /// A01-0028/A01-0066: the live reforge tail runs through the pool-aware
    /// `orchestrator_dust::rainbow_rod_hit` emitter — the two RainbowRodHit
    /// spawns put their 267-sparkle dust (+ clones) into the live `DustPool`,
    /// and a pool past half capacity takes the `Dust.cs:121-159` pressure-band
    /// draws the count-only replay cannot model.
    #[test]
    fn a01_0028_a01_0066_reforge_tail_spawns_into_the_live_dust_pool() {
        let w = tr_core::World::new("reforge".into(), 200, 200);
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(3200.0, 3200.0),
            max_dust_to_draw: 6000,
        };
        let mut audio = crate::audio::Audio::new(None);
        let mut pool = tr_core::particles::DustPool::new();
        let mut rng = test_rng(0xB0B);
        {
            let mut fx = ReforgeTailFx {
                dust: &mut pool,
                ctx: &ctx,
                world: &w,
                mounted_center: glam::Vec2::new(900.0, 900.0),
                grav_dir: 1.0,
            };
            reforge_presentation_tail_fx(true, &mut rng, &mut audio, Some(&mut fx));
        }
        let active: Vec<_> = pool.slots().iter().filter(|d| d.active).collect();
        assert_eq!(
            active.len(),
            48,
            "2 RainbowRodHit x 12 dust x (orig + clone) land in the pool"
        );
        assert!(active.iter().all(|d| d.dust_type == 267));
        // An empty on-screen pool at full budget draws exactly the count-only 602.
        let mut twin = test_rng(0xB0B);
        let mut twin_audio = crate::audio::Audio::new(None);
        reforge_presentation_tail(true, &mut twin, &mut twin_audio);
        assert_eq!(rng, twin, "empty pool / on-screen: live tail == count-only 602");
        // A pool whose first free slot is past 0.5 * maxDustToDraw takes the
        // pressure-band draws; the live tail follows it, the count-only cannot.
        let mut busy = tr_core::particles::DustPool::new();
        for d in busy.slots_mut().iter_mut().take(3600) {
            d.active = true;
        }
        let mut rng_busy = test_rng(0xB0B);
        {
            let mut fx = ReforgeTailFx {
                dust: &mut busy,
                ctx: &ctx,
                world: &w,
                mounted_center: glam::Vec2::new(900.0, 900.0),
                grav_dir: 1.0,
            };
            reforge_presentation_tail_fx(true, &mut rng_busy, &mut audio, Some(&mut fx));
        }
        let mut count_only = test_rng(0xB0B);
        let mut count_audio = crate::audio::Audio::new(None);
        reforge_presentation_tail(true, &mut count_only, &mut count_audio);
        assert_ne!(
            rng_busy, count_only,
            "the live pool tail takes the Dust.NewDust pressure-band draws"
        );
    }
}
