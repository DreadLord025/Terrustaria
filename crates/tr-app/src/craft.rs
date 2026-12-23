//! The crafting recipe table + the availability machine (M3-CRAFT-2):
//! `Recipe` / `RecipeGroup` / `PlayerMeetsEnvironmentConditions` /
//! `CollectItemsToCraftWithFrom` ported from `Recipe.cs` over the items the
//! registry actually has. The full `SetupRecipes` table is GENERATED into
//! `recipes_gen.rs` by `tools/gen_recipes.py` (see [`RECIPES`]).
//!
//! Item ids reference [`crate::registry`]; station ids are `TileID` values the
//! player must stand near (`Player.AdjTiles`, `Player.cs:35998`).
//!
//! Port notes: the C# runtime folds group members into a fake item id
//! (`1000000 + groupIndex`, `Recipe.cs:409-416`) — the port's static tables
//! carry the accepted group on the [`Requirement`] directly, which is the
//! same lookup result `CreateRequiredItemQuickLookups` (`Recipe.cs:15162-15191`)
//! produces. The chest store ([`WorldChest`]) is in-memory only — the
//! chest inventories' save/persistence is M6-SAVE-2's and the chest UI is
//! M3-CHEST-UI's. The open container is always a craft source
//! (`Recipe.cs:375-380`) — a world chest or, per `bank_for_chest`, the
//! player's bank `-2..=-5`; `useVoidBag`'s `bank4` is added too
//! (`Recipe.cs:382-385`), so [`collect_owned`]/[`try_craft`] read the bank
//! slot arrays through the same index space. `NearbyChests.GetBanksInRangeOf`'s
//! nearby bank tiles (`Recipe.cs:388-394`) ride the same arm (the `-2..=-5`
//! container indices); the `-5` Closed-Void-Bag (item 5325) guard
//! (`NearbyChests.cs:119-130`) reads the player's carried-kind snapshot. The
//! container-projectile half (`NearbyChests.cs:44-60`; projectile types
//! 525/960 -> -2, 734 -> -5) is ported in
//! [`chests_in_range_with_projectiles`] (c0585) with the same `-5`
//! Closed-Void-Bag guard; both the App's craft clicks (`app/clicks.rs`) and
//! the HUD list's `App::craft_raw_and_owned` (`app/frame/draw.rs`) pass the
//! live projectile slots, so the drawn and the clickable recipe lists share
//! the same banks (`Recipe.cs:388-394`).

use std::collections::HashMap;

// The chest entity moved to `chest.rs` (M3-CHEST-UI phase 1); the re-export
// keeps the existing `craft::WorldChest` paths valid — the `world_sim/
// editing.rs` stocked-chest test constructs the type through this path.
#[cfg(test)]
use crate::chest::DEFAULT_MAX_ITEMS;
pub(crate) use crate::chest::WorldChest;
use crate::bank::{BankStore, bank_for_chest};
use crate::item::{INV, ItemSlot};
use crate::player::Player;
use crate::registry;
use tr_core::World;
use tr_core::unified_random::UnifiedRandom;

/// `Recipe.maxRequirements` (`Recipe.cs:56`).
pub(crate) const MAX_REQUIREMENTS: usize = 15;

/// One crafting recipe: `createItem` + `requiredItem[]` + `requiredTile` +
/// the environment flags (`Recipe.cs:72-100`).
#[derive(Default)]
pub(crate) struct Recipe {
    /// `(item id, stack)` — `createItem`.
    pub(crate) create: (u16, u32),
    /// `requiredItem[]` — see [`Requirement`].
    pub(crate) required: &'static [Requirement],
    /// Station tile ids the player must stand near (`requiredTile`,
    /// `SetCraftingStation`); empty = craftable by hand.
    pub(crate) stations: &'static [u16],
    /// `needWater` (`:82`): `player.adjWaterSource`.
    pub(crate) need_water: bool,
    /// `needHoney` (`:80`): `player.adjHoney`.
    pub(crate) need_honey: bool,
    /// `needLava` (`:84`): `player.adjLava`.
    pub(crate) need_lava: bool,
    /// `needSnowBiome` (`:90`): `player.ZoneSnow`.
    pub(crate) need_snow: bool,
    /// `needGraveyardBiome` (`:92`): `player.ZoneGraveyard`.
    pub(crate) need_graveyard: bool,
    /// `needTorchGodsFavor` (`:86`): `player.unlockedBiomeTorches` — the
    /// Torch God's biome torches (`Recipe.cs:353-356`).
    pub(crate) need_torch_gods_favor: bool,
    /// `needMechdusa` (`:94`): `SpecialSeedFeatures.Mechdusa` — the
    /// "for the worthy" seed's remix+good-world pair (`Recipe.cs:349-352`).
    pub(crate) need_mechdusa: bool,
    /// `alchemy` (`:88`) — auto-set by `AddRecipe` iff `requiredTile == 13`
    /// (`Recipe.cs:16725-16728`); gates the 1/3 ingredient discount at craft time
    /// (`GetIngredientCraftingDiscount`, `:214-228`).
    pub(crate) alchemy: bool,
    /// `notDecraftable` — the C# sets it on 140 authored rows
    /// (`Recipe.cs:1068-14995`, the potions/food/converts) AND on the 311
    /// derived reverse platform/wall rows (`Recipe.cs:16667`/:16691); the
    /// craft direction ignores it.
    pub(crate) not_decraftable: bool,
    /// The derived reverse-row marker (`CreateReverseWallRecipes` /
    /// `CreateReversePlatformRecipes`, `Recipe.cs:16648-16694`). Not a C#
    /// field: the generator emits it so the tests can separate the 311
    /// derived flips from the 140 authored `notDecraftable` rows.
    pub(crate) reverse: bool,
    /// `crimson` (`Recipe.cs:98`) — the world-evil decraft tag: feeds
    /// `ItemID.Sets.IsCraftedCrimson` (`:15249-15252`), the shimmer decraft's
    /// crimson-world variant preference (`ShimmerTransforms.cs:22-25`).
    /// Does NOT gate crafting.
    pub(crate) crimson: bool,
    /// `corruption` (`Recipe.cs:100`) — the corruption twin (`:15253-15256`,
    /// `ShimmerTransforms.cs:26-29`).
    pub(crate) corruption: bool,
}

/// The zero recipe the static entries inherit the unset fields from.
const BASE: Recipe = Recipe {
    create: (0, 0),
    required: &[],
    stations: &[],
    need_water: false,
    need_honey: false,
    need_lava: false,
    need_snow: false,
    need_graveyard: false,
    need_torch_gods_favor: false,
    need_mechdusa: false,
    alchemy: false,
    not_decraftable: false,
    reverse: false,
    crimson: false,
    corruption: false,
};

/// One `requiredItem` entry: the authored item id + stack, with the accepted
/// recipe group (`RequireGroup`, `Recipe.cs:143-153`) or [`NO_GROUP`]. At
/// lookup time an entry whose item belongs to the group's members substitutes
/// the whole member set (`CreateRequiredItemQuickLookups`,
/// `Recipe.cs:15162-15191`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Requirement {
    /// The authored `requiredItem[].type`.
    pub(crate) item: u16,
    /// `requiredItem[].stack`.
    pub(crate) stack: u32,
    /// The accepted group id, or [`NO_GROUP`].
    pub(crate) group: u16,
}

/// No accepted group (a plain item requirement).
pub(crate) const NO_GROUP: u16 = u16::MAX;

/// The `ID/RecipeGroups.cs` field ids (the `RegisteredId` = registration
/// order, `Recipe.cs:497-533`).
pub(crate) struct RecipeGroups;
impl RecipeGroups {
    pub(crate) const BIRDS: u16 = 0;
    pub(crate) const SCORPIONS: u16 = 1;
    pub(crate) const SQUIRRELS: u16 = 2;
    pub(crate) const BUGS: u16 = 3;
    pub(crate) const DUCKS: u16 = 4;
    pub(crate) const BUTTERFLIES: u16 = 5;
    pub(crate) const FIREFLIES: u16 = 6;
    pub(crate) const SNAILS: u16 = 7;
    pub(crate) const DRAGONFLIES: u16 = 8;
    pub(crate) const TURTLES: u16 = 9;
    pub(crate) const MACAWS: u16 = 10;
    pub(crate) const COCKATIELS: u16 = 11;
    pub(crate) const CLOUD_BALLOONS: u16 = 12;
    pub(crate) const BLIZZARD_BALLOONS: u16 = 13;
    pub(crate) const SANDSTORM_BALLOONS: u16 = 14;
    pub(crate) const CRITTER_GUIDES: u16 = 15;
    pub(crate) const NATURE_GUIDES: u16 = 16;
    pub(crate) const SEASHELLS: u16 = 17;
    pub(crate) const FRUIT: u16 = 18;
    pub(crate) const BALLOONS: u16 = 19;
    pub(crate) const COBALT_BAR: u16 = 20;
    pub(crate) const MYTHRIL_BAR: u16 = 21;
    pub(crate) const ADAMANTITE_BAR: u16 = 22;
    pub(crate) const GEM_CRITTER: u16 = 23;
    pub(crate) const MAGIC_MIRROR: u16 = 24;
    pub(crate) const WOOD: u16 = 25;
    pub(crate) const STONE: u16 = 26;
    pub(crate) const SAND: u16 = 27;
    pub(crate) const IRON_BAR: u16 = 28;
    pub(crate) const SILVER_BAR: u16 = 29;
    pub(crate) const GOLD_BAR: u16 = 30;
    pub(crate) const FRAGMENT: u16 = 31;
    pub(crate) const PRESSURE_PLATE: u16 = 32;
    pub(crate) const JELLYFISH: u16 = 33;
}

/// `RecipeGroup` (`RecipeGroup.cs:9-27`) — the `SetupRecipeGroups` table in
/// the C#'s registration order (`Recipe.cs:497-533`); `id` is the registration
/// order (the C# `RegisteredId`), `key` quotes the C# constructor's
/// descriptor / localization key (`"NPCName.Bird"`, `"ItemName.Wood"`,
/// `"Misc.Balloon"`) or its `Lang.misc[i]` / `Lang.GetNPCNameValue(616)`
/// argument, `name` is a short English DEBUG label only (the C# never stores
/// one: `RecipeGroup.GetText` resolves `key` through `Language.GetText` +
/// `CombineFormat.RecipeGroup`, `RecipeGroup.cs:13-36`; the localized text is
/// resolved by `ui/crafting.rs::recipe_group_text`), `icon` is `Items[0]`
/// (`GetPlaceholderItemType`), `members` is `ValidItems`/`Items`.
pub(crate) struct RecipeGroupDef {
    pub(crate) id: u16,
    /// The C# group key; `ui/crafting.rs::recipe_group_text` resolves it.
    pub(crate) key: &'static str,
    pub(crate) name: &'static str,
    pub(crate) icon: u16,
    pub(crate) members: &'static [u16],
}

/// All 34 registered groups in the C# registration order (`Recipe.cs:499-533`):
/// `key` is the `RecipeGroup` ctor's first argument (descriptor key, or the
/// `Lang.misc[i]` / `Lang.GetNPCNameValue` call), `name` the debug label; the
/// registration order is the id; member lists quote the C# call sites.
pub(crate) static GROUPS: &[RecipeGroupDef] = &[
    RecipeGroupDef {
        id: 0,
        key: "NPCName.Bird",
        name: "Birds",
        icon: 2015,
        members: &[2015, 2016, 2017],
    },
    RecipeGroupDef {
        id: 1,
        key: "NPCName.Scorpion",
        name: "Scorpions",
        icon: 2157,
        members: &[2157, 2156],
    },
    RecipeGroupDef {
        id: 2,
        key: "NPCName.Squirrel",
        name: "Squirrels",
        icon: 2018,
        members: &[2018, 3563],
    },
    RecipeGroupDef {
        id: 3,
        key: "Lang.misc[85]",
        name: "Bugs",
        icon: 3194,
        members: &[3194, 3192, 3193],
    },
    RecipeGroupDef {
        id: 4,
        key: "Lang.misc[86]",
        name: "Ducks",
        icon: 2123,
        members: &[2123, 2122],
    },
    RecipeGroupDef {
        id: 5,
        key: "Lang.misc[87]",
        name: "Butterflies",
        icon: 1998,
        members: &[1998, 2001, 1994, 1995, 1996, 1999, 1997, 2000],
    },
    RecipeGroupDef {
        id: 6,
        key: "Lang.misc[88]",
        name: "Fireflies",
        icon: 1992,
        members: &[1992, 2004],
    },
    RecipeGroupDef {
        id: 7,
        key: "Lang.misc[95]",
        name: "Snails",
        icon: 2006,
        members: &[2006, 2007],
    },
    RecipeGroupDef {
        id: 8,
        key: "Lang.misc[105]",
        name: "Dragonflies",
        icon: 4334,
        members: &[4334, 4335, 4336, 4338, 4339, 4337],
    },
    RecipeGroupDef {
        id: 9,
        key: "Lang.GetNPCNameValue(616)",
        name: "Turtles",
        icon: 4464,
        members: &[4464, 4465],
    },
    RecipeGroupDef {
        id: 10,
        key: "Misc.Macaw",
        name: "Macaws",
        icon: 5212,
        members: &[5212, 5300],
    },
    RecipeGroupDef {
        id: 11,
        key: "Misc.Cockatiel",
        name: "Cockatiels",
        icon: 5312,
        members: &[5312, 5313],
    },
    RecipeGroupDef {
        id: 12,
        key: "Misc.CloudBalloon",
        name: "CloudBalloons",
        icon: 399,
        members: &[399, 1250],
    },
    RecipeGroupDef {
        id: 13,
        key: "Misc.BlizzardBalloon",
        name: "BlizzardBalloons",
        icon: 1163,
        members: &[1163, 1251],
    },
    RecipeGroupDef {
        id: 14,
        key: "Misc.SandstormBalloon",
        name: "SandstormBalloons",
        icon: 983,
        members: &[983, 1252],
    },
    RecipeGroupDef {
        id: 15,
        key: "Misc.CritterGuides",
        name: "CritterGuides",
        icon: 4767,
        members: &[4767, 5453],
    },
    RecipeGroupDef {
        id: 16,
        key: "Misc.NatureGuides",
        name: "NatureGuides",
        icon: 5309,
        members: &[5309, 5454],
    },
    RecipeGroupDef {
        id: 17,
        key: "Misc.Seashells",
        name: "Seashells",
        icon: 2625,
        members: &[2625, 2626],
    },
    RecipeGroupDef {
        id: 18,
        key: "Misc.Fruit",
        name: "Fruit",
        icon: 4009,
        members: &[
            4009, 4282, 4283, 4284, 4285, 4286, 4287, 4288, 4289, 4290, 4291, 4292, 4293, 4294,
            4295, 4296, 4297, 5277, 5278,
        ],
    },
    RecipeGroupDef {
        id: 19,
        key: "Misc.Balloon",
        name: "Balloons",
        icon: 3738,
        members: &[3738, 3736, 3737],
    },
    RecipeGroupDef {
        id: 20,
        key: "ItemName.CobaltBar",
        name: "CobaltBar",
        icon: 381,
        members: &[381, 1184],
    },
    RecipeGroupDef {
        id: 21,
        key: "ItemName.MythrilBar",
        name: "MythrilBar",
        icon: 382,
        members: &[382, 1191],
    },
    RecipeGroupDef {
        id: 22,
        key: "ItemName.AdamantiteBar",
        name: "AdamantiteBar",
        icon: 391,
        members: &[391, 1198],
    },
    RecipeGroupDef {
        id: 23,
        key: "Misc.GemCritter",
        name: "GemCritter",
        icon: 4838,
        members: &[
            4838, 4844, 4843, 4841, 4842, 4840, 4839, 4831, 4837, 4836, 4834, 4835, 4833, 4832,
        ],
    },
    RecipeGroupDef {
        id: 24,
        key: "ItemName.MagicMirror",
        name: "MagicMirror",
        icon: 50,
        members: &[50, 3199],
    },
    RecipeGroupDef {
        id: RecipeGroups::WOOD,
        key: "ItemName.Wood",
        name: "Wood",
        icon: 9,
        members: &[9, 619, 620, 621, 911, 1729, 2504, 2503, 5215],
    },
    RecipeGroupDef {
        id: RecipeGroups::STONE,
        key: "ItemName.StoneBlock",
        name: "Stone",
        icon: 3,
        members: &[3, 61, 836, 409],
    },
    RecipeGroupDef {
        id: RecipeGroups::SAND,
        key: "ItemName.SandBlock",
        name: "Sand",
        icon: 169,
        members: &[169, 408, 1246, 370, 3272, 3338, 3274, 3275],
    },
    RecipeGroupDef {
        id: RecipeGroups::IRON_BAR,
        key: "ItemName.IronBar",
        name: "IronBar",
        icon: 22,
        members: &[22, 704],
    },
    RecipeGroupDef {
        id: RecipeGroups::SILVER_BAR,
        key: "ItemName.SilverBar",
        name: "SilverBar",
        icon: 21,
        members: &[21, 705],
    },
    RecipeGroupDef {
        id: RecipeGroups::GOLD_BAR,
        key: "ItemName.GoldBar",
        name: "GoldBar",
        icon: 19,
        members: &[19, 706],
    },
    RecipeGroupDef {
        id: 31,
        key: "Lang.misc[51]",
        name: "Fragment",
        icon: 3458,
        members: &[3458, 3456, 3457, 3459],
    },
    RecipeGroupDef {
        id: 32,
        key: "Lang.misc[38]",
        name: "PressurePlate",
        icon: 542,
        members: &[542, 852, 543, 541, 1151, 529, 853, 4261],
    },
    RecipeGroupDef {
        id: 33,
        key: "Misc.Jellyfish",
        name: "Jellyfish",
        icon: 2436,
        members: &[2436, 2437, 2438],
    },
];

/// `RecipeGroup.recipeGroups[id]` (`RecipeGroup.cs:69-73`).
pub(crate) fn group(id: u16) -> Option<&'static RecipeGroupDef> {
    GROUPS.get(id as usize)
}

impl Requirement {
    /// A plain item entry.
    pub(crate) const fn item(item: u16, stack: u32) -> Self {
        Self {
            item,
            stack,
            group: NO_GROUP,
        }
    }

    /// A group entry: the authored member item + the group it may draw from.
    pub(crate) const fn group(item: u16, group: u16, stack: u32) -> Self {
        Self { item, stack, group }
    }

    /// `RequiredItemEntry.Matches` (`Recipe.cs:36-43`): the authored item, or
    /// any member of the accepted group.
    pub(crate) fn matches(&self, kind: u16) -> bool {
        if self.group != NO_GROUP {
            if let Some(g) = group(self.group) {
                return g.members.contains(&kind);
            }
        }
        self.item == kind
    }
}

/// `Recipe.TileCountsAs` (`Recipe.SetupTileInheritance`, `Recipe.cs:559-571`):
/// `(tile, countsAs)` — standing near `tile` also satisfies a `countsAs`
/// station requirement (`Player.SetAdjTile`'s recursion, `Player.cs:35980-35996`).
pub(crate) static TILE_COUNTS_AS: &[(u16, u16)] = &[
    (96, 215),
    (17, 215),
    (302, 17),
    (77, 17),
    (133, 77),
    (134, 16),
    (355, 13),
    (699, 13),
    (304, 86),
];

/// `TileID.Sets.CountsAsWaterForCrafting` (`ID/TileID.cs:281`): the sink (172)
/// and the water fountain (207) count as water sources.
pub(crate) const COUNTS_AS_WATER: [u16; 2] = [172, 207];

/// `NewCraftingUI.RecipeFilter`'s two station-driven forms
/// (`NewCraftingUI.cs:132-186`): the crafting-station tab and the water
/// source. `CraftingUI._lastFilter` carries the clicked station's filter
/// into `Recipe.UpdateRecipeList` through `CraftingUI.RecipeFilterHack`
/// (`CraftingUI.cs:112-121`, `Recipe.cs:244`).
///
/// `TileBasedRecipeFilter` (`NewCraftingUI.cs:90-132`) stores `tileType`
/// AND `tileStyle`: `GetWindowDescription` (`:102-106`) resolves the
/// map-legend name through `MapHelper.TileToLookup(tileType, tileStyle)`
/// and `Matches` (`:124-131`) compares both. The style is
/// `MapHelper.GetTileBaseOption(x, y, type, Main.tile[x, y], ref baseOption)`
/// (`MapHelper.cs:2085-3029`, ported as `tr_core::map::get_tile_base_option`;
/// `Player.cs:33623-33643`). The `style` is threaded from the clicked tile
/// (`world_sim/editing/doors.rs::crafting_filter_tail`) and compared by the
/// derived `PartialEq` (`Matches`, `:124-131`).
///
/// `TileBasedRecipeFilter.CanRemainOpen` (`:110-113`,
/// `Main.LocalPlayer.adjTile[tileType]`) is ported at
/// `app/clicks.rs::crafting_filter_can_remain_open` (`:2237-2266`) and
/// enforced on the panel's update seam (`:2285-2295`) - already fixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CraftingFilter {
    /// `CraftStationRecipeFilter` (`NewCraftingUI.cs:132-169`): the clicked
    /// station tile and its `TileCountsAs` descendants.
    Station { tile: u16, style: u8 },
    /// `WaterSourceRecipeFilter` (`NewCraftingUI.cs:171-186`): the sink /
    /// the water fountain.
    WaterSource { tile: u16, style: u8 },
}

impl CraftingFilter {
    /// `CraftStationRecipeFilter.Accepts` (`NewCraftingUI.cs:157-169`) /
    /// `WaterSourceRecipeFilter.Accepts` (`:178-185`): a recipe without a
    /// station and a liquid need passes both filters
    /// (`recipe.DoesNotNeedTileOrLiquid`, `Recipe.cs:106-115` — no
    /// `requiredTile` and no water/honey/lava need), the station filter
    /// keeps only recipes whose `requiredTile` sits in the accept set (the
    /// clicked tile + its `TileCountsAs` descendants,
    /// `:143-156`), and the water filter keeps the `needWater` rows.
    pub(crate) fn accepts(&self, r: &Recipe) -> bool {
        let does_not_need_tile_or_liquid = r.stations.is_empty()
            && !r.need_honey
            && !r.need_water
            && !r.need_lava;
        if does_not_need_tile_or_liquid {
            return true;
        }
        match self {
            CraftingFilter::Station { tile, .. } => match r.stations.first() {
                Some(&required) => station_accepts(*tile, required),
                None => false,
            },
            CraftingFilter::WaterSource { .. } => r.need_water,
        }
    }
}

/// `CraftStationRecipeFilter`'s `acceptTileTypes` membership (`:143-156`):
/// the clicked tile, plus everything its `TileCountsAs` chain reaches —
/// the same walk [`satisfies_station`] reads from the other end.
fn station_accepts(clicked: u16, required: u16) -> bool {
    satisfies_station(required, clicked)
}

/// `Player.GetCraftingFilterForTile` (`Player.cs:33623-33643`): a clicked
/// tile opens the crafting menu filtered to itself — the recipes that use
/// the tile (the `TileUsedInRecipes` set, inherited through the
/// `TileCountsAs` chains, `Recipe.cs:577-600`) get the station filter, the
/// `CountsAsWaterForCrafting` tiles get the water filter, and the
/// `TileID.Sets.DoesNotOpenCraftingMenuOnInteract` pair (215, 207 —
/// `ID/TileID.cs:279`) opens nothing.
/// (`Player.cs:33633`/`:33639`) computes `baseOption` through
/// `MapHelper.GetTileBaseOption` (passed in as `style`) for the filter's
/// `tileStyle` (`NewCraftingUI.cs:92-100`).
pub(crate) fn get_crafting_filter_for_tile(kind: u16, style: u8) -> Option<CraftingFilter> {
    if matches!(kind, 215 | 207) {
        return None;
    }
    if tile_used_in_recipes(kind) {
        return Some(CraftingFilter::Station { tile: kind, style });
    }
    if COUNTS_AS_WATER.contains(&kind) {
        return Some(CraftingFilter::WaterSource { tile: kind, style });
    }
    None
}

/// `Recipe.TileUsedInRecipes` + `UpdateInheritedTilesUsedInRecipes`
/// (`Recipe.cs:577-600`, the fill at `:16732`): the recipes' own
/// `requiredTile` set, inherited through the `TileCountsAs` chains.
/// W4-g86: `pub(crate)` — the smart-interact target scan
/// (`world_sim/smart_interact.rs`, `TileSmartInteractCandidateProvider.cs:375`)
/// reads the same set.
pub(crate) fn tile_used_in_recipes(kind: u16) -> bool {
    RECIPES.iter().any(|r| r.stations.contains(&kind))
        || TILE_COUNTS_AS
            .iter()
            .any(|&(child, parent)| child == kind && tile_used_in_recipes(parent))
}

/// Does standing near `kind` satisfy a `required` station? `kind` itself, or
/// its `TileCountsAs` chain reaching `required`.
fn satisfies_station(required: u16, kind: u16) -> bool {
    let mut cur = kind;
    loop {
        if cur == required {
            return true;
        }
        match TILE_COUNTS_AS.iter().find(|(a, _)| *a == cur) {
            Some(&(_, parent)) => cur = parent,
            None => return false,
        }
    }
}

/// The `Player.AdjTiles` result (`Player.cs:35998-36037`): the active tile
/// kinds in the reach region plus the liquid-source flags.
pub(crate) struct Adjacent {
    pub(crate) tiles: Vec<u16>,
    /// `player.adjWaterSource` — `tile.liquid > 200` water (or a
    /// `CountsAsWaterForCrafting` tile).
    pub(crate) water: bool,
    /// `player.adjHoney` — `tile.liquid > 200` honey.
    pub(crate) honey: bool,
    /// `player.adjLava` — `tile.liquid > 200` lava.
    pub(crate) lava: bool,
    /// `player.alchemyTable` — the alchemy-table tiles
    /// (`Player.SetAdjTile`, `Player.cs:35983-35986`).
    pub(crate) alchemy_table: bool,
}

/// `Player.tileRangeX` / `Player.tileRangeY` (`Player.cs:2476-2482`, the
/// statics the crafting reach is built from) after the per-tick writes and
/// the `TileReachCheckSettings.Simple` clamp — the reach the adjacent-tile
/// scan uses.
///
/// The C#'s order per tick: `ResetEffects` resets the statics to the
/// defaults (5 / 3, `Player.cs:18916-18917`) and applies the
/// Journey mode's Far Placement Range power (×2 and +8/+8, `:18918-18927`);
/// `UpdateEquips` adds the Extendo Grip / the Architect's Gizmo Pack
/// (+3/+2, `Player.cs:13126-13130`); `ApplyEquipFunctional` adds the **equipped**
/// Toolbox accessory (+1/+1, `Player.cs:15054-15058`, `currentItem.type == 1923`);
/// `TileReachCheckSettings.GetRanges` clamps both to `TileReachLimit = 20`
/// (`DataStructures/TileReachCheckSettings.cs:16-20` for `Simple`, clamp
/// `:32-42`); and
/// `Player.AdjTiles` adds the artisan bread's `TB = 4` on top of the clamp
/// (`Player.cs:36008`).
pub(crate) fn tile_reach(
    equipped_range_acc: bool,
    equipped_toolbox: bool,
    far_placement_range: bool,
    ate_artisan_bread: bool,
) -> (i32, i32) {
    let mut x = 5; // `Player.DefaultTileRangeX`
    let mut y = 3; // `Player.DefaultTileRangeY`
    if far_placement_range {
        x *= 2;
        y *= 2;
        x += 8;
        y += 8;
    }
    if equipped_range_acc {
        x += 3;
        y += 2;
    }
    if equipped_toolbox {
        x += 1;
        y += 1;
    }
    // `GetRanges`' `TileReachLimit` clamp (20).
    x = x.min(20);
    y = y.min(20);
    // The artisan bread's `TB` (`Player.cs:36008`) — added after the clamp.
    if ate_artisan_bread {
        x += 4;
        y += 4;
    }
    (x, y)
}

/// `Player.AdjTiles` (`Player.cs:35998`) with `TileReachCheckSettings.Simple`
/// (`DataStructures/TileReachCheckSettings.cs:16-20`: the reach from
/// [`tile_reach`], `GetRanges` `:28-51` clamped by `TileReachLimit = 20`;
/// region math `:53-62`): the
/// active tile kinds around the player hitbox and the liquid flags (the same
/// region — the vanilla has no separate liquid radius; threshold
/// `tile.liquid > 200`, `Player.cs:36023-36034`).
/// The hitbox extent is the live `Player.width`/`Player.height`
/// (`TileReachCheckSettings.cs:59/:61` reads `player.width`/`player.height`, not
/// the `20`/`42` defaults): the mounted / portable-stool
/// `base.height = 42 + HeightOffsetBoost` (`Player.cs:3281-3296`, `:29211`)
/// and the transformation mounts' `PlayerSize` width therefore widen the
/// vertical/horizontal reach the same way they do in the C#. The region is
/// inclusive of `HX`/`HY`: `GetTileRegion` returns
/// `new Rectangle(LX, LY, HX-LX, HY-LY)` and the XNA `Rectangle.Right` is
/// `X + Width` (exclusive), so `Player.cs:36010`'s `i <= Right` scans
/// `LX..=HX` — the same inclusive loop below (S1-L-11b).
pub(crate) fn scan_adjacent(world: &World, player: &Player, reach: (i32, i32)) -> Adjacent {
    let (reach_x, reach_y) = reach;
    let lx = (player.x / 16.0).floor() as i32 - reach_x;
    let hx = ((player.x + player.width) / 16.0).ceil() as i32 - 1 + reach_x;
    let ly = (player.y / 16.0).floor() as i32 - reach_y;
    let hy = ((player.y + player.height) / 16.0).ceil() as i32 - 1 + reach_y;
    let mut adj = Adjacent {
        tiles: Vec::new(),
        water: false,
        honey: false,
        lava: false,
        alchemy_table: false,
    };
    for i in lx.max(0)..=hx.min(world.width as i32 - 1) {
        for j in ly.max(0)..=hy.min(world.height as i32 - 1) {
            if let Some(t) = world.tile(i, j) {
                if t.active() {
                    if !adj.tiles.contains(&t.kind) {
                        adj.tiles.push(t.kind);
                    }
                    // `Player.SetAdjTile` (`Player.cs:35980-35996`).
                    if t.kind == 355 || t.kind == 699 {
                        adj.alchemy_table = true;
                    }
                }
                // `TileID.Sets.CountsAsWaterForCrafting` (`Player.cs:36018-36021`).
                if t.active() && COUNTS_AS_WATER.contains(&t.kind) {
                    adj.water = true;
                }
                if t.liquid > 200 {
                    match t.liquid_kind() {
                        tr_core::tile::LiquidKind::Water => adj.water = true,
                        tr_core::tile::LiquidKind::Honey => adj.honey = true,
                        tr_core::tile::LiquidKind::Lava => adj.lava = true,
                        tr_core::tile::LiquidKind::Shimmer => {}
                    }
                }
            }
        }
    }
    adj
}

/// The `player.ZoneSnow` / `player.ZoneGraveyard` pair
/// (`Player.cs:16705/16709` copy the `SceneMetrics` zone flags).
#[derive(Clone, Copy, Default)]
pub(crate) struct Zones {
    pub(crate) snow: bool,
    pub(crate) graveyard: bool,
}

/// The gates `Recipe.CanCraft` reads outside the adjacency and the zone
/// flags (`Recipe.cs:349-356`): `player.unlockedBiomeTorches` (the Torch
/// God's biome torches — the unlock trigger itself is unported, so the flag
/// stays false in play) and `SpecialSeedFeatures.Mechdusa` (the "for the
/// worthy" seed's remix+good-world pair, `SpecialSeedFeatures.cs:119-127`).
#[derive(Clone, Copy, Default)]
pub(crate) struct Gates {
    pub(crate) unlocked_biome_torches: bool,
    pub(crate) mechdusa: bool,
}

/// `Recipe.CanCraft`'s two gates outside the adjacency/zone flags
/// (`Recipe.cs:349-356`).
fn gates_allow(recipe: &Recipe, gates: &Gates) -> bool {
    if recipe.need_mechdusa && !gates.mechdusa {
        return false;
    }
    if recipe.need_torch_gods_favor && !gates.unlocked_biome_torches {
        return false;
    }
    true
}

/// `Recipe.GetIngredientCraftingDiscount` (`Recipe.cs:214-228`): one free unit
/// per `Main.rand.Next(3) == 0` roll while the recipe brews at an alchemy
/// table — every unit rolls, even past a full discount. The C# draws the
/// shared `Main.rand`; the port draws the same `UnifiedRandom` generator
/// through the bare-`Main.rand` stand-in (`NamedRngs::global()`, the craft
/// click's stream — shared with `create_result`'s `Prefix(-1)` and the
/// `OnCraft` pitch draw, c5020/c5024).
fn ingredient_discount(
    alchemy: bool,
    alchemy_table: bool,
    stack: u32,
    rng: &mut UnifiedRandom,
) -> u32 {
    if !alchemy || !alchemy_table {
        return 0;
    }
    (0..stack).filter(|_| rng.next_max(3) == 0).count() as u32
}

/// `NearbyChests.GetChestsInRangeOf`'s default range (`NearbyChests.cs:14`).
pub(crate) const CHEST_RANGE_PX: f32 = 600.0;

/// `NearbyChests.GetBanksInRangeOf`'s tile arm (`NearbyChests.cs:68-86`): the
/// bank furniture kinds and the `Player.chest` container index each answers
/// (`ContainerIndexToPlayerBank`, `:105-134`). The C# reads
/// `Main.tile[j, k].type` with no `active()` test — the type is the gate.
fn bank_tile_container(kind: u16) -> Option<i32> {
    match kind {
        29 => Some(-2),  // `TileID.PiggyBank` (`:70-72`)
        97 => Some(-3),  // `TileID.Safe` (`:73-75`)
        463 => Some(-4), // `TileID.DefendersForge` (`:76-78`)
        491 => Some(-5), // `TileID.VoidVault` (`:79-81`)
        _ => None,
    }
}

/// `NearbyChests.ContainerIndexToPlayerBank` (`NearbyChests.cs:105-134`): the
/// `-5` (Void Vault / `bank4`) arm returns false while the player carries a
/// non-empty Closed Void Bag (item 5325) in `inventory[0..58]`. The port's
/// per-tick `carried_kinds` snapshot holds exactly the `inventory[0..58]`
/// kinds with `stack > 0` (`world_sim/player.rs:1051-1059`); the other bank
/// indices (`-2..=-4`) are unconditional.
fn bank_available(player: &Player, container: i32) -> bool {
    container != -5 || !player.carried_kinds.contains(&5325)
}

/// `Projectile.TryGetContainerIndex` (`Projectile.cs:80567-80581`): the
/// Money Trough and the Chester (525 / 960) answer the Piggy Bank `-2`, the
/// Void Lens (734) answers the Void Vault `-5`; everything else is `None`
/// (`containerIndex = -1`, the `ContainerIndexToPlayerBank` default arm).
fn projectile_container_index(kind: u16) -> Option<i32> {
    match kind {
        525 | 960 => Some(-2),
        734 => Some(-5),
        _ => None,
    }
}

/// The open container, the Void Bag and the nearby chest/bank sources in the
/// C#'s addition order (`CollectItemsFromChests`, `Recipe.cs:375-401`): the
/// open container (`:377-380`, independent of the nearby toggle - a world
/// chest store index `>= 0`, or the bank container index `-2..=-5` of
/// `Player.chest`), then the Void Bag's `bank4` (`:382-385`, `-5`), then the
/// nearby banks (`GetBanksInRangeOf`, `-2..=-5`: the container projectiles
/// 525/960 -> -2, 734 -> -5 first, then the bank tiles, see
/// [`bank_tile_container`]), then the nearby world chests (`GetChestsInRangeOf`
/// over `player.position`, within [`CHEST_RANGE_PX`] of the anchor centre
/// `(x * 16 + 16, y * 16 + 16)`) in `Main.chest[]` slot order (the store
/// index order, skipping removed/null slots; c5007/c5008).
/// The negative container indices resolve through
/// [`crate::bank::bank_for_chest`] in [`collect_owned`]/[`try_craft`].
/// The `-5` Closed-Void-Bag item-5325 guard (`NearbyChests.cs:119-130`)
/// rides [`bank_available`] over the player's carried-kind snapshot.
/// The `!item2.chest.IsLockedOrInUse()` gate (`Recipe.cs:397`) drops locked
/// chests and the chest another player is browsing - single-player: a chest
/// other than the local player's own open one (`Chest.IsPlayerInChest`,
/// `Chest.cs:178-188`, the port's `chest::is_locked_or_in_use` with
/// `player.chest`).
///
/// This wrapper is the tile-only form kept for the tests; the production App
/// paths - the HUD list (`App::craft_raw_and_owned`, `app/frame/draw.rs`) and
/// the craft clicks (`app/clicks.rs`) - pass the live projectile slots to
/// [`chests_in_range_with_projectiles`]/[`chests_in_range_with_projectiles_open`],
/// covering the container-projectile half of
/// `NearbyChests.GetBanksInRangeOf` (`NearbyChests.cs:44-60`, c0585).
pub(crate) fn chests_in_range(
    world: &World,
    player: &Player,
    chests: &[WorldChest],
    from_nearby: bool,
    use_void_bag: bool,
) -> Vec<i32> {
    chests_in_range_with_projectiles(world, player, chests, &[], from_nearby, use_void_bag)
}

/// [`chests_in_range`] plus the live projectile slots: `NearbyChests.cs:44-60`
/// scans `Main.projectile[0..1000]` for the container projectiles
/// (`Projectile.TryGetContainerIndex`, `Projectile.cs:80567-80581`: 525/960
/// -> -2, 734 -> -5) whose `Hitbox.ClosestPointInRect(player.Center)`
/// `ToTileCoordinates` falls in the `(range / 16 + 2)`-tile rect;
/// `ContainerIndexToPlayerBank` applies the `-5` guard and the entry is
/// deduped against the containers already added (`Recipe.cs:390`).
pub(crate) fn chests_in_range_with_projectiles(
    world: &World,
    player: &Player,
    chests: &[WorldChest],
    projectiles: &[crate::projectile::Projectile],
    from_nearby: bool,
    use_void_bag: bool,
) -> Vec<i32> {
    chests_in_range_with_projectiles_open(
        world,
        player,
        chests,
        projectiles,
        from_nearby,
        use_void_bag,
        &[player.chest],
    )
}

/// [`chests_in_range_with_projectiles`] over the occupied-chest set of every
/// player (`Chest.IsLockedOrInUse` → `IsPlayerInChest`, `Chest.cs:267-277` —
/// the C# 255-player loop; c4652). `open_chests` is `App::open_chest_indices`.
pub(crate) fn chests_in_range_with_projectiles_open(
    world: &World,
    player: &Player,
    chests: &[WorldChest],
    projectiles: &[crate::projectile::Projectile],
    from_nearby: bool,
    use_void_bag: bool,
    open_chests: &[i32],
) -> Vec<i32> {
    let mut out = Vec::new();
    // `Recipe.cs:375-380`: the open container is added unconditionally
    // (`Recipe._recipeChests.Add(player.GetCurrentContainer())`), before and
    // independently of the nearby toggle. A world chest answers with its
    // store index; a bank answers with the `Player.chest` container index
    // (`-2..=-5`) so the drain can resolve it via `bank_for_chest`.
    if player.chest >= 0 {
        if (player.chest as usize) < chests.len() {
            out.push(player.chest);
        }
    } else if bank_for_chest(player.chest).is_some() {
        out.push(player.chest);
    }
    // `:382-385`: `player.useVoidBag() && player.chest != -5` adds `bank4`
    // (`-5`); the `!= -5` half is the C#'s dedupe against the open container.
    if use_void_bag && player.chest != -5 {
        out.push(-5);
    }
    if !from_nearby {
        return out;
    }
    // `Recipe.cs:388-394` → `NearbyChests.GetBanksInRangeOf` (`:33-91`): the
    // nearby bank tiles answer with the `-2..=-5` container indices, added
    // BEFORE the world chests and deduped against `_recipeChests` (`:390`).
    // The rect is `(range / 16 + 2)` tiles around `player.Center`'s tile
    // (`:41-43`; `Utils.cs:1893`'s `(int)Coord >> 4`), inclusive both edges.
    let (pcx, pcy) = player.center();
    let bank_reach = (CHEST_RANGE_PX / 16.0 + 2.0) as i32;
    let bcx = (pcx as i32) >> 4;
    let bcy = (pcy as i32) >> 4;
    // `NearbyChests.cs:44-60`: the container projectiles first. Each live
    // slot's `Hitbox` (`Entity.cs:171-176`: `(int)position.X/Y`, width,
    // height) clamps `player.Center` through `Utils.ClosestPointInRect`
    // (`Utils.cs:1645-1665`); the clamped point's `ToTileCoordinates`
    // (`:1891-1894`: `(int)X >> 4`) must sit in `rectangle`
    // (`:41-43`, `Rectangle.Contains` inclusive both ends), then
    // `ContainerIndexToPlayerBank` (`:105-134`) and `!scratch.Contains(bank)`
    // (`:55`) gate the add. The rectangle test is the same tile loop below.
    for proj in projectiles {
        if !proj.active {
            continue;
        }
        let Some(container) = projectile_container_index(proj.kind) else {
            continue;
        };
        // `Entity.Hitbox` (`Entity.cs:171-176`): integer top-left, int width
        // and height - the truncation toward zero, as in `as i32`.
        let left = (proj.pos.x as i32) as f32;
        let top = (proj.pos.y as i32) as f32;
        let right = left + proj.w;
        let bottom = top + proj.h;
        // `ClosestPointInRect` (`Utils.cs:1645-1665`): the two sequential
        // clamps per axis (no `f32::clamp`, so an inverted rect behaves as
        // the source).
        let mut qx = pcx;
        if qx < left {
            qx = left;
        }
        if qx > right {
            qx = right;
        }
        let mut qy = pcy;
        if qy < top {
            qy = top;
        }
        if qy > bottom {
            qy = bottom;
        }
        let tx = (qx as i32) >> 4;
        let ty = (qy as i32) >> 4;
        if tx < bcx - bank_reach
            || tx > bcx + bank_reach
            || ty < bcy - bank_reach
            || ty > bcy + bank_reach
        {
            continue;
        }
        if !bank_available(player, container) {
            continue;
        }
        if !out.contains(&container) {
            out.push(container);
        }
    }
    for i in bcx - bank_reach..=bcx + bank_reach {
        for j in bcy - bank_reach..=bcy + bank_reach {
            let Some(t) = world.tile(i, j) else { continue };
            let Some(idx) = bank_tile_container(t.kind) else {
                continue;
            };
            // `ContainerIndexToPlayerBank(player, container, out var bank2)`
            // (`NearbyChests.cs:83`): the `-5` arm's item-5325 guard.
            if !bank_available(player, idx) {
                continue;
            }
            if !out.contains(&idx) {
                out.push(idx);
            }
        }
    }
    let px = player.x;
    let py = player.y;
    // `NearbyChests.GetChestsInRangeOf(player.position)` (`NearbyChests.cs:18-30`):
    // walk `Main.chest[0..8000]` in slot/instance order — the store index IS
    // the `Main.chest[]` slot — skipping null (removed) slots only, with NO
    // tile-kind or tile-active test (C# reads the record alone), and keeping
    // the chests whose anchor centre `(x * 16 + 16, y * 16 + 16)` is within
    // the range (`Vector2.Distance`). That slot order feeds `_recipeChests`
    // and the consume-drain priority (`Recipe.cs:395-401`,
    // `CraftingRequests.cs:229-235`).
    for (idx, c) in chests.iter().enumerate() {
        if c.tile == crate::chest::removed_tile() {
            continue;
        }
        let cx = c.tile.0 as f32 * 16.0 + 16.0;
        let cy = c.tile.1 as f32 * 16.0 + 16.0;
        let dx = cx - px;
        let dy = cy - py;
        if dx * dx + dy * dy > CHEST_RANGE_PX * CHEST_RANGE_PX {
            continue;
        }
        // The open chest was already added above (the C# adds it
        // unconditionally before this loop; `IsLockedOrInUse` also rejects it).
        if out.contains(&(idx as i32)) {
            continue;
        }
        // `Recipe.cs:397`: the locked/in-use chest contributes nothing.
        if crate::chest::is_locked_or_in_use_any(chests, world, idx, open_chests) {
            continue;
        }
        out.push(idx as i32);
    }
    out
}

/// `Recipe.CollectItems` (`Recipe.cs:418-433`) over the **58 carry slots**
/// (`CollectItemsToCraftWithFrom` → `CollectItems(player.inventory, 58)`,
/// `Recipe.cs:369`): the 50-slot grid plus the four coin and four ammo slots the
/// C# keeps in the same array (the port splits them into `EquipSlots::coins`/
/// `ammo`), then every source container (`CollectItemsFromChests`,
/// `:403-406`) — a world chest by store index (`>= 0`) or a bank by
/// `bank_for_chest`'s container index (`-2..=-5`). Coins are real ingredients
/// (the coin-conversion rows 3200-3205) and ammo is too (the arrow/bullet
/// rows), so the coin/ammo rows must count. The group folding is per
/// requirement here (`Requirement::matches` semantics) — the C# folds every
/// group into a fake id first (`AddFakeCountsForItemGroups`, `Recipe.cs:409-416`);
/// both give the same per-requirement totals.
pub(crate) fn collect_owned(
    inv: &[ItemSlot; INV],
    equip: &crate::inv::EquipSlots,
    chests: &[WorldChest],
    banks: &[BankStore; 4],
    in_range: &[i32],
) -> HashMap<u16, u32> {
    let mut owned: HashMap<u16, u32> = HashMap::new();
    for slot in inv
        .iter()
        .chain(equip.coins.iter())
        .chain(equip.ammo.iter())
    {
        if slot.count > 0 {
            *owned.entry(slot.kind).or_insert(0) += slot.count;
        }
    }
    for &i in in_range {
        if let Some(bank) = bank_for_chest(i) {
            for slot in &banks[bank] {
                if slot.count > 0 {
                    *owned.entry(slot.kind).or_insert(0) += slot.count;
                }
            }
        } else if i >= 0 {
            for slot in &chests[i as usize].slots {
                if slot.count > 0 {
                    *owned.entry(slot.kind).or_insert(0) += slot.count;
                }
            }
        }
    }
    owned
}

/// `Recipe.PlayerMeetsEnvironmentConditions` (`Recipe.cs:322-358`): the
/// stations (with the `TileCountsAs` inheritance), the liquid flags and the
/// biome zones. Three rows set `needTorchGodsFavor`/`needMechdusa` (5573
/// TorchGodPotion, 5638 MusicBoxTorchGod, 5334 MechdusaSummon); the gates are
/// applied by `Gates`/`gates_allow`, not here — the torch-god/mechdusa unlock
/// triggers themselves are not yet modelled.
pub(crate) fn meets_environment(recipe: &Recipe, adj: &Adjacent, zones: &Zones) -> bool {
    recipe
        .stations
        .iter()
        .all(|&t| adj.tiles.iter().any(|&k| satisfies_station(t, k)))
        && (!recipe.need_water || adj.water)
        && (!recipe.need_honey || adj.honey)
        && (!recipe.need_lava || adj.lava)
        && (!recipe.need_snow || zones.snow)
        && (!recipe.need_graveyard || zones.graveyard)
}

/// `Recipe.PlayerMeetsEnvironmentConditions`' missing-object LIST form
/// (`Recipe.cs:322-358` with `missingObjects` non-null): each failed gate
/// appends its name via `AddMissing` (`:360-364`) in the C#'s check order —
/// the station, then water/honey/lava, then the snow/graveyard zones, then
/// the Torch God's Favor. `needMechdusa` (`:349-352`) adds NOTHING (no
/// `AddMissing` call — the vanilla's own omission). The station name is
/// `GetRequiredTileName` (`:16751-16754`): the map legend row of
/// `TileToLookup(tile, GetRequiredTileStyle(tile))` — the style is 1 for the
/// Demon Altar 26 in a crimson world, else 0 (`:16738-16749`). The port
/// folds the `TileCountsAs` chains into `stations`; each listed station is
/// checked in order, the same walk `meets_environment` gates on.
///
/// The live crafting-environment inputs of `NewCraftingUI.
/// GetReasonForRecipeNotAvailable` (`NewCraftingUI.cs:534-543` →
/// `Recipe.PlayerMeetsEnvironmentConditions(Main.LocalPlayer, _missingObjects)`):
/// the adjacent stations/liquids, the zones, the gates and the world evil
/// (`WorldGen.crimson`). Built beside the available list
/// (`App::craft_raw_and_owned`, `app/frame/draw.rs`) so the crafting panel's
/// hovered-unavailable-recipe tooltip row evaluates the same environment the
/// available-recipe filter used.
pub(crate) struct CraftEnv {
    pub(crate) adj: Adjacent,
    pub(crate) zones: Zones,
    pub(crate) gates: Gates,
    pub(crate) crimson: bool,
}

/// `Recipe.PlayerMeetsEnvironmentConditions`' missing-object LIST form
fn missing_environment(
    recipe: &Recipe,
    adj: &Adjacent,
    zones: &Zones,
    gates: &Gates,
    crimson: bool,
) -> Vec<String> {
    let mut missing = Vec::new();
    for &t in recipe.stations {
        if !adj.tiles.iter().any(|&k| satisfies_station(t, k)) {
            // `GetRequiredTileStyle`: only tile 26 splits by the world evil.
            let style = if t == 26 && crimson { 1 } else { 0 };
            missing.push(crate::lang::map_object_name_for_tile(t, style));
        }
    }
    if recipe.need_water && !adj.water {
        missing.push(crate::lang::inter(53));
    }
    if recipe.need_honey && !adj.honey {
        missing.push(crate::lang::inter(58));
    }
    if recipe.need_lava && !adj.lava {
        missing.push(crate::lang::inter(56));
    }
    if recipe.need_snow && !zones.snow {
        missing.push(crate::lang::inter(123));
    }
    if recipe.need_graveyard && !zones.graveyard {
        missing.push(crate::lang::inter(124));
    }
    // `:349-352` — needMechdusa fails silently (no AddMissing).
    if recipe.need_torch_gods_favor && !gates.unlocked_biome_torches {
        missing.push(crate::lang::inter(125));
    }
    missing
}

/// `NewCraftingUI.GetReasonForRecipeNotAvailable` (`NewCraftingUI.cs:530-539`):
/// the environment list joined with ", " behind `Lang.inter[22]`
/// ("Required objects:"), else `GameUI.NotEnoughMaterials`.
/// Called from the `ui/mod.rs` crafting hover pass (`HandleCraftSlot`
/// `NewCraftingUI.cs:528-531` → `_missingRequirementsTooltipText`).
pub(crate) fn reason_not_available(
    recipe: &Recipe,
    adj: &Adjacent,
    zones: &Zones,
    gates: &Gates,
    crimson: bool,
) -> String {
    let missing = missing_environment(recipe, adj, zones, gates, crimson);
    if !missing.is_empty() {
        return format!("{} {}", crate::lang::inter(22), missing.join(", "));
    }
    crate::lang::game_ui("NotEnoughMaterials")
}

/// `NewCraftingUI.AddTooltipLines` (`NewCraftingUI.cs:541-549`): while the
/// crafting panel is visible, ONE row — the hovered unavailable recipe's
/// reason in (255, 140, 160). The C#'s `_missingRequirementsTooltipText`
/// is set by `HandleCraftSlot` (`:524-527`) when the hovered/selected
/// RecipeEntry's `availableIndex < 0` (`:31`) and reset each `DrawChildren`
/// (`:432`); the port's grid lists craftable recipes only (no persistent
/// `_recipeListLookup`), so the seam takes the reason precomputed by the
/// caller and appends it after the shop lines (`Main.cs:20363-20366`).
/// `hover_is_air` covers the `!hoverItem.IsAir` half of the `:543` gate.
/// `ui/mod.rs`'s crafting hover pass fills `ctx.crafting_missing_reason`
/// from `reason_not_available` when the hovered UNAVAILABLE grid cell
/// (context 41) or detail craft slot (context 42) runs `HandleCraftSlot`
/// (`NewCraftingUI.cs:528-531`), as `ui/mod.rs` does.
pub(crate) fn add_crafting_tooltip_lines(
    reason: Option<&str>,
    hover_is_air: bool,
    lines: &mut Vec<(String, [f32; 4])>,
) {
    // `:543` — `_instance == null || (text != null && !hoverItem.IsAir)`:
    // with the panel open the second arm is the live one.
    if let Some(text) = reason {
        if !hover_is_air {
            lines.push((
                text.to_string(),
                [1.0, 140.0 / 255.0, 160.0 / 255.0, 1.0],
            ));
        }
    }
}

/// `Recipe.CollectedEnoughItemsToCraft` (`Recipe.cs:275-283`) /
/// `HowManyTimesCanRecipeBeCrafted` (`:290-311`): every requirement's folded
/// count reaches its stack.
pub(crate) fn craftable(
    recipe: &Recipe,
    owned: &HashMap<u16, u32>,
    adj: &Adjacent,
    zones: &Zones,
) -> bool {
    meets_environment(recipe, adj, zones)
        && recipe.required.iter().all(|req| {
            let have = if req.group != NO_GROUP {
                group(req.group)
                    .map(|g| {
                        g.members
                            .iter()
                            .map(|m| owned.get(m).copied().unwrap_or(0))
                            .sum()
                    })
                    .unwrap_or(0)
            } else {
                owned.get(&req.item).copied().unwrap_or(0)
            };
            have >= req.stack
        })
}

/// `Recipe.GetAvailableItemCount` (`Recipe.cs:313-320`) over the folded group
/// count (`AddFakeCountsForItemGroups`, `Recipe.cs:409-416`): the modern
/// crafting detail's per-material owned number and its `enough` flag
/// (`NewCraftingUI.cs:469-480`).
pub(crate) fn available_item_count(req: &Requirement, owned: &HashMap<u16, u32>) -> u32 {
    if req.group != NO_GROUP {
        group(req.group).map_or(0, |g| {
            g.members
                .iter()
                .map(|m| owned.get(m).copied().unwrap_or(0))
                .sum()
        })
    } else {
        owned.get(&req.item).copied().unwrap_or(0)
    }
}

/// The panel's recipe list — `Recipe.UpdateRecipeList` (`Recipe.cs:230-259`):
/// the guide-item branch replaces the whole list with the recipes naming the
/// held item (`CollectGuideRecipes`, `:262-284`) only when the guide item is
/// not air (`!Main.guideItem.IsAir && Main.guideItem.Name != ""`, `:235`); an
/// air guide item (`Some(0)`, c0589) falls through to the normal list.
/// Otherwise the station filter (`CraftingUI.RecipeFilterHack`) gates first,
/// then environment × enough-ingredients. The port's older "any ingredient
/// present" partial list is gone; the classic pane shows craftable rows only.
pub(crate) fn available(
    inv: &[ItemSlot; INV],
    equip: &crate::inv::EquipSlots,
    chests: &[WorldChest],
    banks: &[BankStore; 4],
    in_range: &[i32],
    adj: &Adjacent,
    zones: &Zones,
    filter: Option<&CraftingFilter>,
    guide_item: Option<u16>,
) -> Vec<usize> {
    available_with_gates(
        inv,
        equip,
        chests,
        banks,
        in_range,
        adj,
        zones,
        filter,
        guide_item,
        &Gates::default(),
    )
}

/// [`available`] plus the two world/player gates — the C#'s
/// `Recipe.UpdateRecipeList` (`Recipe.cs:230-259`) filters through
/// `Recipe.CanCraft`, which reads them (`Recipe.cs:349-356`). The result is the
/// raw `availableRecipe` list; [`crate::craft_filter::FilterBoard::shown`] then
/// narrows what the grid shows (`NewCraftingUI.cs:596-611`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn available_with_gates(
    inv: &[ItemSlot; INV],
    equip: &crate::inv::EquipSlots,
    chests: &[WorldChest],
    banks: &[BankStore; 4],
    in_range: &[i32],
    adj: &Adjacent,
    zones: &Zones,
    filter: Option<&CraftingFilter>,
    guide_item: Option<u16>,
    gates: &Gates,
) -> Vec<usize> {
    // `:237-241`: a non-air guide item replaces the whole list — the recipes
    // naming it among their requirements, no environment or ingredient gate.
    // An AIR guide item (`Some(0)`, c0589) fails `!Main.guideItem.IsAir`
    // (`:235`) and takes the normal list below; the `Name != ""` half is
    // always true for a registry item. The "0 rows" arm is
    // `NewCraftingUI.GetNumRecipes` (`NewCraftingUI.cs:254-262`), ported as
    // [`num_recipes_to_display`] — display-level, not a list builder.
    if let Some(guide) = guide_item.filter(|&g| g != 0) {
        return collect_guide_recipes(guide);
    }
    let owned = collect_owned(inv, equip, chests, banks, in_range);
    RECIPES
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            // `:246`: `(recipeFilterHack == null || recipeFilterHack.Accepts(recipe))`
            // comes before the environment and the ingredient tests.
            filter.is_none_or(|f| f.accepts(r))
                && craftable(r, &owned, adj, zones)
                && gates_allow(r, gates)
        })
        .map(|(i, _)| i)
        .collect()
}

/// `Recipe.TryRefocusingRecipe` (`Recipe.cs:477-495`): after the available
/// list is rebuilt, the focus follows the RECIPE it pointed at, not the
/// position. `oldRecipe` is `Main.availableRecipe[Main.focusRecipe]` captured
/// BEFORE `ClearAvailableRecipes` (`UpdateRecipeList` `:232-233`); the walk
/// finds its new position (`:479-486`), and the two clamps (`:487-494`) pin
/// a stale focus to the last row, or to 0 when the list emptied. The C#
/// array is zero-filled past `numAvailableRecipes` (`ClearAvailableRecipes`
/// `:468-475`), so an out-of-range old focus reads the zero-filled recipe 0
/// (the Torch row) — the walk simply won't find it unless it is available —
/// and falls through to the clamps; the caller passes 0 for that case.
pub(crate) fn try_refocusing_recipe(available: &[usize], old_recipe: usize, focus: i32) -> i32 {
    let mut focus = focus;
    // `:479-486` — the first position whose recipe IS the old one.
    for (i, &r) in available.iter().enumerate() {
        if old_recipe == r {
            focus = i as i32;
            break;
        }
    }
    // `:487-490` — a focus past the new end rides the last row.
    if focus >= available.len() as i32 {
        focus = available.len() as i32 - 1;
    }
    // `:491-494` — an empty list pins 0.
    if focus < 0 {
        focus = 0;
    }
    focus
}

/// `Recipe.CollectGuideRecipes` (`Recipe.cs:262-284`): every recipe with a
/// requirement matching the guide item — the groups match their members
/// (`RequiredItemEntry.Matches`). The caller filters the air guide item
/// (`Some(0)`, c0589); the `0` guard stays for direct callers.
fn collect_guide_recipes(guide_item: u16) -> Vec<usize> {
    if guide_item == 0 {
        return Vec::new();
    }
    RECIPES
        .iter()
        .enumerate()
        .filter(|(_, r)| r.required.iter().any(|req| req.matches(guide_item)))
        .map(|(i, _)| i)
        .collect()
}

/// `NewCraftingUI.GetNumRecipes` (`NewCraftingUI.cs:254-262`): the row count
/// `UpdateContents` iterates (`:600-617`). While the guide-craft menu is open
/// with an air `guideItem` it answers 0 for DISPLAY only; the underlying
/// `Recipe.UpdateRecipeList` (`Recipe.cs:235-241`) still builds the normal
/// list for an air guide item (c0589).
#[allow(dead_code)] // the UI draw pass (`app/clicks.rs`) still reads the raw list (cross-file)
pub(crate) fn num_recipes_to_display(
    num_available: usize,
    in_guide_menu: bool,
    guide_item_air: bool,
) -> usize {
    if in_guide_menu && guide_item_air {
        0
    } else {
        num_available
    }
}

/// Total count of one item kind across the whole inventory.
fn count_kind(inv: &[ItemSlot; INV], kind: u16) -> u32 {
    inv.iter().filter(|s| s.kind == kind).map(|s| s.count).sum()
}

/// `CraftingRequests.ConsumeItemsFrom` (`CraftingRequests.cs:244-290`) over the
/// **58 carry slots** (`Consume` → `ConsumeItemsFrom(Main.LocalPlayer.inventory,
/// 58, …)`, `CraftingRequests.cs:227`): the 50-slot grid, then the four coin and
/// four ammo slots, in that index order (the C# array order 0..57). One flat
/// pass matching `RequiredItemEntry.Matches` (`Recipe.cs:36-43` — the authored
/// item, or any member of the accepted group) — partial decrement when
/// `stack > toConsume`, otherwise the slot is cleared to air in place
/// (`inventory[i] = new Item()`, `:280`). A group entry drains whichever member
/// the slots hold FIRST, mixing members by slot position exactly as the C# does
/// (the former per-member walk emptied all of member[0] before member[1]
/// regardless of slot order — a different slot walk).
fn consume_inv(
    inv: &mut [ItemSlot; INV],
    equip: &mut crate::inv::EquipSlots,
    req: &Requirement,
    to_consume: &mut u32,
) {
    if *to_consume == 0 {
        return;
    }
    for slot in inv
        .iter_mut()
        .chain(equip.coins.iter_mut())
        .chain(equip.ammo.iter_mut())
    {
        if *to_consume == 0 {
            break;
        }
        if slot.count > 0 && req.matches(slot.kind) {
            if slot.count > *to_consume {
                slot.count -= *to_consume;
                *to_consume = 0;
            } else {
                *to_consume -= slot.count;
                *slot = crate::item::EMPTY_SLOT;
            }
        }
    }
}

/// One drain pass over one fixed slot array (`ConsumeItemsFrom`'s bank half,
/// `CraftingRequests.cs:239-291` over `chest.item[0..maxItems]`): the same
/// partial-stack-then-clear shape, matching `RequiredItemEntry.Matches` (any
/// group member). Cleared bank slots become air in place (`inventory[i] = new
/// Item()`, `:280`) and keep their positions — `Chest.item[]` is fixed-length.
fn consume_bank(slots: &mut [ItemSlot], req: &Requirement, to_consume: &mut u32) {
    if *to_consume == 0 {
        return;
    }
    for slot in slots.iter_mut() {
        if *to_consume == 0 {
            break;
        }
        if slot.count > 0 && req.matches(slot.kind) {
            if slot.count > *to_consume {
                slot.count -= *to_consume;
                *to_consume = 0;
            } else {
                *to_consume -= slot.count;
                *slot = crate::item::EMPTY_SLOT;
            }
        }
    }
}

/// One drain pass over one chest's slots (`ConsumeItemsFrom`'s chest half,
/// `CraftingRequests.cs:262-290`): the same partial-stack-then-clear shape,
/// matching `RequiredItemEntry.Matches` (any group member). Cleared slots
/// become air in place — chest slots are indexed with implicit air (see
/// `chest.rs`), so the surviving stacks keep their slot positions the way the
/// C# `chest.item[i] = new Item()` leaves them — and the trailing airs fold
/// back into the implicit-air tail.
fn consume_chest(slots: &mut Vec<ItemSlot>, req: &Requirement, to_consume: &mut u32) {
    consume_bank(slots, req, to_consume);
    let mut end = slots.len();
    while end > 0 && slots[end - 1].kind == 0 && slots[end - 1].count == 0 {
        end -= 1;
    }
    slots.truncate(end);
}

/// All requirements met: the ingredients (groups fold their members) counted
/// across the 58 carry slots and the in-range chests, plus the environment.
pub(crate) fn can_craft(
    inv: &[ItemSlot; INV],
    equip: &crate::inv::EquipSlots,
    chests: &[WorldChest],
    banks: &[BankStore; 4],
    in_range: &[i32],
    recipe: &Recipe,
    adj: &Adjacent,
    zones: &Zones,
) -> bool {
    can_craft_with_gates(
        inv,
        equip,
        chests,
        banks,
        in_range,
        recipe,
        adj,
        zones,
        &Gates::default(),
    )
}

/// [`can_craft`] plus the two world/player gates (`Recipe.CanCraft`,
/// `Recipe.cs:349-356`).
pub(crate) fn can_craft_with_gates(
    inv: &[ItemSlot; INV],
    equip: &crate::inv::EquipSlots,
    chests: &[WorldChest],
    banks: &[BankStore; 4],
    in_range: &[i32],
    recipe: &Recipe,
    adj: &Adjacent,
    zones: &Zones,
    gates: &Gates,
) -> bool {
    if !gates_allow(recipe, gates) {
        return false;
    }
    let owned = collect_owned(inv, equip, chests, banks, in_range);
    craftable(recipe, &owned, adj, zones)
}

/// The created item — `CraftingRequests.CreateResult`'s result
/// (`CraftingRequests.cs:122-131`): the recipe's item after
/// `Item.OnCreated`'s type swap and the random prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CreatedItem {
    pub(crate) kind: u16,
    pub(crate) count: u32,
    /// `item.Prefix(-1)`'s rolled prefix (0 = none).
    pub(crate) prefix: u16,
}

/// `CraftingRequests.CreateResult` (`CraftingRequests.cs:122-131`): the
/// recipe's `createItem` cloned, `Item.OnCreated(RecipeItemCreationContext)`
/// and — for a single-item stack — `Item.Prefix(-1)`, the natural spawn roll
/// (`Item.cs:504-610`).
///
/// RNG (S1-A-10 / c5019 / c5020 / c5024): the prefix roll draws from the same
/// stream as the alchemy discount (`rng` — the caller hands in the bare
/// `Main.rand` stand-in, `NamedRngs::global()`). The C# draws both from the
/// global `Main.rand`: the per-requirement discount rolls first, then
/// `Prefix(-1)` (`Recipe.cs:214-228`, `CraftingRequests.cs:104-139`), and the
/// `OnCraft` pitch draw follows on the same stream (`CraftingEffects.cs:51`).
pub(crate) fn create_result(
    recipe: &Recipe,
    rng: &mut impl crate::prefix::PrefixRandom,
) -> CreatedItem {
    // `Item.OnCreated(ItemCreationContext)` (`Item.cs:48936-48942`): the
    // ShellphoneDummy (5437) becomes the Shellphone (5358).
    let kind = if recipe.create.0 == 5437 {
        5358
    } else {
        recipe.create.0
    };
    // `if (item.stack <= 1) { item.Prefix(-1); }` (`:126-129`).
    let prefix = if recipe.create.1 <= 1 {
        crate::prefix::roll_prefix(kind, -1, rng)
    } else {
        0
    };
    CreatedItem {
        kind,
        count: recipe.create.1,
        prefix,
    }
}

/// `CraftingRequests.CraftItem`'s drain (`CraftingRequests.cs:97-121`,
/// `Consume :218-254`): the inventory first, then each chest in collection
/// order, one `ConsumeItemsFrom`-shaped pass per container matching
/// `RequiredItemEntry.Matches` (any group member for a group entry).
/// `CraftingRequests.CraftItem(recipe, num)` (`Main.cs:42286`) — the C#'s
/// request loop runs `num` times, and each pass grants its **own**
/// `CreateResult` (its own random prefix, `CraftingRequests.cs:139`); the
/// port loops the single craft the same way (each iteration re-checks the
/// ingredient availability, so a partial set crafts as many as it can — the
/// vanilla request loop's net effect). Both the per-craft discount draws and
/// the created item's prefix draw from the one `craft_rng` stream in C# order
/// (discounts first, then `Prefix(-1)`; c5019/c5020/c5024) — production hands
/// in the shared bare-`Main.rand` stand-in (`NamedRngs::global()`), so the
/// `OnCraft` pitch draw continues that same stream; the second parameter is
/// kept for caller/test compatibility and deliberately unused.
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_craft_qty(
    inv: &mut [ItemSlot; INV],
    equip: &mut crate::inv::EquipSlots,
    chests: &mut [WorldChest],
    banks: &mut [BankStore; 4],
    in_range: &[i32],
    recipe: &Recipe,
    adj: &Adjacent,
    zones: &Zones,
    gates: &Gates,
    craft_rng: &mut UnifiedRandom,
    _prefix_rng: &mut impl crate::prefix::PrefixRandom,
    qty: u32,
) -> Vec<CreatedItem> {
    let mut crafted: Vec<CreatedItem> = Vec::new();
    // `Main.TryAllowingToCraftRecipe` (`Main.cs:42325`): the gate compares the
    // **accumulated** cursor stack (`item.stack + createItem.stack <= maxStack`),
    // not the last single craft — `Main.mouseItem.stack += result.stack`.
    let mut cursor: Option<(u16, u32)> = None;
    for _ in 0..qty {
        // `Main.CursorHasSpaceToCraftRecipe` (`Main.cs:42309-42345`): the
        // next craft needs room for its result. The C#'s cursor holds the
        // accumulated result, and the gate refuses a prefixable item outright
        // (`!item.CanHavePrefixes()`) or one that cannot stack with the
        // recipe's item — so a shift-craft of a weapon yields a single item,
        // while a stackable one (the torches) fills the cursor. The port
        // grants into the inventory, so the "cursor" is the running total.
        if let Some((kind, total)) = cursor {
            if !result_fits_next(kind, total, recipe) {
                break;
            }
        }
        match try_craft(
            inv, equip, chests, banks, in_range, recipe, adj, zones, gates, craft_rng, _prefix_rng,
        ) {
            Some(made) => {
                if made.count == 0 {
                    break;
                }
                match cursor {
                    Some((kind, total)) if kind == made.kind => {
                        cursor = Some((kind, total + made.count));
                    }
                    _ => cursor = Some((made.kind, made.count)),
                }
                crafted.push(made);
            }
            None => break,
        }
    }
    crafted
}

/// `Main.CursorHasSpaceToCraftRecipe`'s condition (`Main.cs:42325-42327`):
/// the accumulated cursor can take the next one — the kind cannot carry
/// prefixes, it stacks with the recipe's item, and the stack still fits.
fn result_fits_next(kind: u16, accumulated: u32, recipe: &Recipe) -> bool {
    if crate::prefix::can_have_prefixes(kind) {
        return false;
    }
    if kind != recipe.create.0 {
        return false;
    }
    accumulated + recipe.create.1 <= crate::registry::max_stack(kind)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn try_craft(
    inv: &mut [ItemSlot; INV],
    equip: &mut crate::inv::EquipSlots,
    chests: &mut [WorldChest],
    banks: &mut [BankStore; 4],
    in_range: &[i32],
    recipe: &Recipe,
    adj: &Adjacent,
    zones: &Zones,
    gates: &Gates,
    craft_rng: &mut UnifiedRandom,
    _prefix_rng: &mut impl crate::prefix::PrefixRandom,
) -> Option<CreatedItem> {
    if !can_craft_with_gates(inv, equip, chests, banks, in_range, recipe, adj, zones, gates) {
        return None;
    }
    for req in recipe.required {
        // `GetIngredientsForOneCraft` (`Recipe.cs:196-212`): the discount
        // comes off the consumed stack (availability counts full stacks).
        let discount = ingredient_discount(recipe.alchemy, adj.alchemy_table, req.stack, craft_rng);
        let mut to_consume = req.stack - discount;
        // The inventory pass (`Main.LocalPlayer.inventory`, 58 slots — grid +
        // coins + ammo): one flat slot-order pass matching `Matches` — a group
        // entry drains whichever member the slots hold first, mixing members
        // by slot position (`ConsumeItemsFrom`, `CraftingRequests.cs:258-290`).
        consume_inv(inv, equip, req, &mut to_consume);
        // The chest passes (`foreach (Chest chest in Recipe._recipeChests)`):
        // world chests by store index, banks by `bank_for_chest`'s container
        // index (`CraftingRequests.cs:229-235`, one `ConsumeItemsFrom` per
        // container in the collection order `chests_in_range` produced).
        for &i in in_range {
            if to_consume == 0 {
                break;
            }
            if let Some(bank) = bank_for_chest(i) {
                consume_bank(&mut banks[bank], req, &mut to_consume);
            } else if i >= 0 {
                consume_chest(&mut chests[i as usize].slots, req, &mut to_consume);
            }
        }
        debug_assert_eq!(to_consume, 0, "craftable checked the totals");
    }
    // `CraftLocally` (`CraftingRequests.cs:133-140`): the drain, then
    // `CreateResult` — the created item's clone, its `OnCreated` swap and
    // its random prefix. The C# draws `Prefix(-1)` from the same `Main.rand`
    // right after the discount rolls (`CraftingRequests.cs:104-105` then
    // `:129`), so the prefix continues `craft_rng` (c5019).
    Some(create_result(recipe, craft_rng))
}

/// The full recipe table - GENERATED from the decompiled `Recipe.cs`
/// `SetupRecipes` (decompiler tree 1.4.6.2; the port targets 1.4.5.8) by
/// `tools/gen_recipes.py` (3603 rows: 3292
/// authored + 311 derived reverse — the main body, the furniture helpers, the
/// critter statues, the loop ranges and the derived reverse platform/wall
/// recipes, in the C# registration order).
/// Do not edit by hand - rerun the generator.
pub(crate) static RECIPES: &[Recipe] = include!("recipes_gen.rs");

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-f23 doc-sweep: `TryRefocusingRecipe` (`Recipe.cs:477-495`) — the
    /// focus follows the RECIPE across the rebuild, and the two clamps pin
    /// a vanished recipe to the last row / 0.
    #[test]
    fn refocus_follows_the_recipe_not_the_position() {
        // The old recipe 30 sat at position 2; after the rebuild it sits
        // at position 0 — the focus moves with it (`:479-486`).
        assert_eq!(try_refocusing_recipe(&[30, 7, 9], 30, 2), 0);
        // A recipe still in the list keeps following itself even when the
        // incoming focus is stale.
        assert_eq!(try_refocusing_recipe(&[7, 30, 9], 30, 99), 1);
    }

    #[test]
    fn refocus_clamps_a_vanished_recipe_to_the_last_row() {
        // `:487-490`: the old recipe left the list (the last craft consumed
        // its ingredients) and the focus was past the new end — pin to the
        // last row.
        assert_eq!(try_refocusing_recipe(&[7, 9], 30, 2), 1);
        // A focus INSIDE the new range survives the first clamp even
        // though its recipe changed (`:487` only fires past the end).
        assert_eq!(try_refocusing_recipe(&[7, 9, 11], 30, 1), 1);
    }

    #[test]
    fn refocus_pins_zero_when_the_list_empties() {
        // `:487-494`: len 0 drives focus to -1, then the second clamp
        // pins 0 — the C#'s empty-list arm.
        assert_eq!(try_refocusing_recipe(&[], 30, 5), 0);
        // A negative incoming focus (the port's -1 sentinel) also pins 0.
        assert_eq!(try_refocusing_recipe(&[7], 30, -1), 0);
    }

    #[test]
    fn the_craft_rolls_come_from_the_unified_random_stream() {
        // S1-L-11e / D6: `GetIngredientCraftingDiscount` rolls
        // `Main.rand.Next(3)` (`Recipe.cs:221`) on the C#'s `UnifiedRandom`
        // — the port's discount path consumes the same generator, so a
        // same-seed `UnifiedRandom` replays the discount draws exactly and
        // the stream advances by exactly `stack` draws (watched RED on the
        // splitmix stand-in).
        let mut ref_rng = UnifiedRandom::new(7);
        let mut want = 0u32;
        for _ in 0..9 {
            if ref_rng.next_max(3) == 0 {
                want += 1;
            }
        }
        assert!(want > 0, "the seed rolls at least one free unit");
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(ingredient_discount(true, true, 9, &mut rng), want);
        assert_eq!(rng.peek(), ref_rng.peek(), "exactly 9 draws consumed");
    }

    /// c5020/c5024/c5029: the alchemy discount rolls (`Recipe.cs:214-228`:
    /// `Main.rand.Next(3)` per required unit) and the created item's
    /// `Item.Prefix(-1)` (`CraftingRequests.cs:104-105,129,139`) come from ONE
    /// stream, discount first — `try_craft` draws the prefix from the same
    /// generator the discount just advanced.
    #[test]
    fn the_discount_and_prefix_rolls_share_one_stream_in_csharp_order() {
        const REQ: [Requirement; 1] = [Requirement::item(9, 1)];
        // An alchemy-table recipe with a single prefixable product (a wooden
        // sword, 24) so both draws are live in one craft.
        let recipe = Recipe {
            create: (24, 1),
            required: &REQ,
            alchemy: true,
            ..BASE
        };
        let mut adj = dry_adj();
        adj.alchemy_table = true;
        let zones = Zones::default();
        let mut inv = inv_with(&[(9, 2)]);
        let mut chests = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        let mut unused_prefix_rng = UnifiedRandom::new(99);
        let made = try_craft(
            &mut inv,
            &mut empty_equip(),
            &mut chests,
            &mut no_banks(),
            &[],
            &recipe,
            &adj,
            &zones,
            &Gates::default(),
            &mut rng,
            &mut unused_prefix_rng,
        )
        .expect("craftable at the alchemy table");
        // Replay the C# order on a fresh same-seed stream: the discount
        // `Next(3)` roll first, then `Prefix(-1)` on the SAME generator.
        let mut expect = UnifiedRandom::new(7);
        let d = ingredient_discount(true, true, 1, &mut expect);
        let want_prefix = crate::prefix::roll_prefix(24, -1, &mut expect);
        assert_eq!(made.kind, 24);
        assert_eq!(made.count, 1);
        assert_eq!(made.prefix, want_prefix, "Prefix(-1) follows the discount roll");
        assert_eq!(rng.peek(), expect.peek(), "one stream, discount then prefix");
        assert_eq!(count_kind(&inv, 9), 2 - (1 - d), "the discounted stack drains");
    }

    fn inv_with(entries: &[(u16, u32)]) -> [ItemSlot; INV] {
        let mut inv = [crate::item::EMPTY_SLOT; INV];
        for (id, count) in entries {
            let mut left = *count;
            while left > 0 {
                // Fixture-local GRID placement (`GetItem`'s main-grid half):
                // the craft tests' `inv` has no coin/ammo rows, so ammo kinds
                // (gel 23) must still land in the grid.
                let max = crate::registry::max_stack(*id);
                let i = inv
                    .iter()
                    .position(|s| s.count > 0 && s.count < max && s.kind == *id)
                    .or_else(|| inv.iter().position(|s| s.count == 0))
                    .expect("fixture overflow");
                let add = left.min(max.saturating_sub(inv[i].count));
                if inv[i].count == 0 {
                    inv[i] = ItemSlot {
                        kind: *id,
                        name: crate::registry::name(*id),
                        count: add,
                        prefix: 0,
                    };
                } else {
                    inv[i].count += add;
                }
                left -= add;
            }
        }
        inv
    }

    /// A chest-slot fixture (the store's `ItemSlot` shape; the name is the
    /// registry's, matching `set_chest_slot`'s derive-at-write).
    fn chest_slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        }
    }

    fn recipe_by_create(create: u16) -> &'static Recipe {
        // Test helper: the first AUTHORED (non-derived) row for a create id.
        // The C# `Main.recipe` interleaves the derived reverse rows right
        // after their source row (`Main.recipe[i + 1]`, `Recipe.cs:16661-16667`
        // and `:16685-16691`), and RECIPES mirrors that final order — so a
        // literal first-match lookup could return a reverse flip (e.g. item 22
        // <- 4 IronFence before the IronOre -> IronBar row). This helper
        // intentionally skips the derived flips (`!r.reverse`) to resolve the
        // authored recipe; authored `notDecraftable` rows (the potions/food,
        // `Recipe.cs:1068-14995`) stay eligible.
        RECIPES
            .iter()
            .find(|r| r.create.0 == create && !r.reverse)
            .unwrap()
    }

    /// W4-f40 FINAL — the lantern CRAFT census (`Recipe.cs` whole-file grep:
    /// zero hits for 4702/4682/ReleaseLantern/ReleaseDoves; the only Lantern
    /// rows are the furniture-set helper's `lantern` parameter `:16597-16600`
    /// and `AddFallenStarFurniture` `:16415-16418`):
    /// - **4702 Release Lantern has NO recipe** — it is shop-only, the Party
    ///   Girl's lantern-night wish row (`Chest.cs:2305-2308`, the f40
    ///   `StockWhen::LanternNight` arm). The doves 4682 likewise
    ///   (`Chest.cs:2301-2304`, the `ZoneGraveyard` arm).
    ///   No workbench row exists in the C#, so none is ported — the generator
    ///   cannot invent one (`gen_recipes.py` splices only the C# bodies).
    /// - **5613 FallenStarLantern IS craftable** — 6 Fallen Star (5622) +
    ///   1 Torch (8) at the WORK BENCH (tile 18, `SetCraftingStation(18)`
    ///   `Recipe.cs:16417` — the C# station 18 is the Work Bench,
    ///   `TileID.cs`), NOT by hand. `recipes_gen.rs` row 1548 carries it
    ///   (the `AddFallenStarFurniture` body is spliced literal, no
    ///   parametric expansion needed).
    #[test]
    fn w4_f40_the_release_lantern_has_no_recipe_the_star_lantern_crafts_at_the_bench() {
        // The release pair: no authored row anywhere in the generated table.
        for kind in [4702u16, 4682] {
            assert!(
                RECIPES.iter().all(|r| r.create.0 != kind),
                "{kind}: shop-only (4682 Chest.cs:2301-2304 / 4702 :2305-2308), no Recipe.cs row"
            );
        }
        // The star lantern's row: exact ingredients + station.
        let r = recipe_by_create(5613);
        assert_eq!(r.create, (5613, 1));
        assert_eq!(r.required.len(), 2);
        assert_eq!((r.required[0].item, r.required[0].stack), (5622, 6));
        assert_eq!((r.required[1].item, r.required[1].stack), (8, 1));
        assert_eq!(r.stations, &[18], "the work bench (Recipe.cs:16417)");
        assert!(!r.need_water && !r.need_honey && !r.need_lava && !r.need_graveyard);
        // The craft runs at the bench and refuses without it.
        let zones = Zones::default();
        let mut chests = Vec::new();
        let mut inv = inv_with(&[(5622, 6), (8, 1)]);
        let mut rng = UnifiedRandom::new(1);
        let mut prefix_rng = UnifiedRandom::new(2);
        assert!(
            try_craft(
                &mut inv, &mut empty_equip(), &mut chests, &mut no_banks(), &[], r,
                &dry_adj(), &zones, &Gates::default(), &mut rng, &mut prefix_rng
            )
            .is_none(),
            "no station adjacent: refused"
        );
        let bench = Adjacent {
            tiles: vec![18],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        assert_eq!(
            try_craft(
                &mut inv, &mut empty_equip(), &mut chests, &mut no_banks(), &[], r,
                &bench, &zones, &Gates::default(), &mut rng, &mut prefix_rng
            ),
            Some(CreatedItem { kind: 5613, count: 1, prefix: 0 })
        );
        assert_eq!(count_kind(&inv, 5622), 0, "the 6 stars drain");
        assert_eq!(count_kind(&inv, 8), 0, "the torch drains");
    }

    fn dry_adj() -> Adjacent {
        Adjacent {
            tiles: Vec::new(),
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        }
    }

    /// The empty coin/ammo/equipment rows — the craft tests' ingredients all
    /// live in the 50-slot grid, so the coin/ammo half of the 58 carry slots
    /// stays air (`EquipSlots::empty`, `inv.rs`).
    fn empty_equip() -> crate::inv::EquipSlots {
        crate::inv::EquipSlots::empty()
    }

    /// The four empty banks — the tests that exercise no bank source pass
    /// this read-only view; the bank-specific tests stock it explicitly.
    fn no_banks() -> [BankStore; 4] {
        std::array::from_fn(|_| std::array::from_fn(|_| crate::item::EMPTY_SLOT))
    }

    fn world_with_station(kind: u16, x: i32, y: i32) -> World {
        let mut w = World::new("t".into(), 120, 120);
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        w
    }

    #[test]
    fn the_progression_batch_registers_verbatim() {
        // The C# anchors: the wooden tools (the workbench), the bars (the
        // furnace), the metal armor (the anvil). The generated rows author
        // the plain item ids exactly as `SetupRecipes` does.
        let sword = recipe_by_create(24);
        assert_eq!(sword.stations, &[18]);
        assert_eq!(sword.required.len(), 1);
        assert_eq!(sword.required[0].item, 9);
        assert_eq!(sword.required[0].stack, 7);
        let hammer = recipe_by_create(196);
        assert_eq!(hammer.required[0].stack, 8);
        let bow = recipe_by_create(39);
        assert_eq!(bow.required[0].stack, 10);
        let arrow = recipe_by_create(40);
        assert_eq!(arrow.create.1, 25);
        assert_eq!(arrow.required.len(), 2);
        assert_eq!(arrow.required[0].group, RecipeGroups::WOOD);
        assert_eq!(arrow.required[1].item, 3);
        assert_eq!(arrow.stations, &[18]);
        let platform = recipe_by_create(94);
        assert_eq!(platform.create.1, 2);
        assert!(platform.stations.is_empty(), "by hand");
        // The bars at the furnace.
        for (bar, ore, stack) in [(20u16, 12u16, 3u32), (21, 14, 4), (19, 13, 4)] {
            let r = recipe_by_create(bar);
            assert_eq!(r.stations, &[17]);
            assert_eq!(r.required[0].item, ore);
            assert_eq!(r.required[0].stack, stack);
        }
        // The armor at the anvil: the copper, the iron and the silver/gold
        // rows author their plain bars (the iron row is NOT group-based in
        // the C# source).
        let copper_helm = recipe_by_create(89);
        assert_eq!(copper_helm.stations, &[16]);
        assert_eq!(copper_helm.required[0].stack, 12);
        let iron_helm = recipe_by_create(90);
        assert_eq!(iron_helm.required[0].item, 22);
        assert_eq!(iron_helm.required[0].stack, 15);
        let gold_greaves = recipe_by_create(79);
        assert_eq!(gold_greaves.required[0].stack, 25);
        // The full generated table: 3603 rows (`tools/gen_recipes.py`,
        // c0587 - exact pin, not a lower bound).
        let total = RECIPES.len();
        assert_eq!(total, 3603, "the full table");
    }

    #[test]
    fn test_dw_1_1_table_integrity() {
        // Every create/required item id resolves in the registry; counts are
        // positive; group entries' authored items are group members; the
        // maxRequirements cap (the create ids are NOT unique — the variant
        // rows repeat them).
        assert!(!RECIPES.is_empty());
        let mut seen = Vec::new();
        for r in RECIPES {
            assert!(
                registry::get(r.create.0).is_some(),
                "create id {}",
                r.create.0
            );
            assert!(r.create.1 > 0);
            assert!(
                !r.required.is_empty() && r.required.len() <= MAX_REQUIREMENTS,
                "recipe {:?}",
                r.create
            );
            for req in r.required {
                assert!(
                    registry::get(req.item).is_some(),
                    "required id {}",
                    req.item
                );
                assert!(req.stack > 0);
                if req.group != NO_GROUP {
                    let g = group(req.group).expect("registered group");
                    assert!(
                        g.members.contains(&req.item),
                        "{} is not a {} member",
                        req.item,
                        g.name
                    );
                }
            }
            // The C# table legitimately repeats create ids across the variant
            // rows (the five Ice Torch crafts, the wall colours, ...), so the
            // create ids are NOT unique - only the row count is pinned.
            seen.push(r.create.0);
        }
        // The generated table carries exactly 3603 rows (`recipes_gen.rs`,
        // `tools/gen_recipes.py`); pin the count exactly so a dropped row
        // group (up to the old >= 2700 slack, c0587) fails the test.
        assert_eq!(seen.len(), 3603, "the full table");
    }

    #[test]
    fn the_reverse_rows_match_the_csharp_derivation() {
        // `CreateReverseWallRecipes` then `CreateReversePlatformRecipes`
        // (`Recipe.cs:15148-15149`, the bodies at `:16652-16702`) flip every
        // single-ingredient recipe whose result places a `TileID.Sets.
        // Platforms` tile or a wall (`requiredItem[0].createWall == -1`);
        // each flip lands right after its source row and carries
        // `notDecraftable` (`:16665`). The generator derives the flips from
        // the C# item data (`Item.SetDefaults` createTile/createWall,
        // S1-L-11); the count pins the derivation so a registry change
        // cannot silently move the table. The derived rows are tagged
        // `reverse`; the C# ALSO sets `notDecraftable` on 140 authored rows
        // (`Recipe.cs:1068-14995`) so the raw flag totals 451.
        let flips = RECIPES.iter().filter(|r| r.reverse).count();
        assert_eq!(flips, 311, "derived reverse rows");
        let flagged = RECIPES.iter().filter(|r| r.not_decraftable).count();
        assert_eq!(flagged, 451, "140 authored + 311 derived");
        // Ice Block from 2 FrozenPlatform (createTile 19, a platform).
        let ice = RECIPES
            .iter()
            .find(|r| {
                r.reverse
                    && r.create.0 == 664
                    && r.required.len() == 1
                    && r.required[0].item == 3908
                    && r.required[0].stack == 2
            })
            .expect("Ice Block <- 2 FrozenPlatform");
        assert_eq!(ice.create.1, 1);
        // Wood from 4 LivingLeafWall (createWall 60; Wood has none).
        let wood = RECIPES
            .iter()
            .find(|r| {
                r.reverse
                    && r.create.0 == 9
                    && r.required.len() == 1
                    && r.required[0].item == 3584
                    && r.required[0].stack == 4
            })
            .expect("Wood <- 4 LivingLeafWall");
        assert_eq!(wood.create.1, 1);
    }

    #[test]
    fn the_group_table_is_the_setuprecipegroups_order() {
        // `Recipe.cs:499-533`: 34 groups, ids 0..33 in registration order;
        // the spot checks quote the call sites.
        assert_eq!(GROUPS.len(), 34);
        let wood = group(RecipeGroups::WOOD).unwrap();
        assert_eq!(wood.name, "Wood");
        assert_eq!(wood.icon, 9);
        assert_eq!(
            wood.members,
            &[9, 619, 620, 621, 911, 1729, 2504, 2503, 5215]
        );
        let iron = group(RecipeGroups::IRON_BAR).unwrap();
        assert_eq!(iron.members, &[22, 704]);
        let sand = group(RecipeGroups::SAND).unwrap();
        assert_eq!(sand.members, &[169, 408, 1246, 370, 3272, 3338, 3274, 3275]);
        // `Registration order = id` (`nextRecipeGroupIndex++`).
        GROUPS
            .iter()
            .enumerate()
            .for_each(|(i, g)| assert_eq!(g.id, i as u16));
    }

    #[test]
    fn requirement_matches_any_group_member() {
        // `RequiredItemEntry.Matches` (`Recipe.cs:36-43`).
        let req = Requirement::group(9, RecipeGroups::WOOD, 10);
        assert!(req.matches(9));
        assert!(req.matches(619), "Ebonwood");
        assert!(req.matches(2503), "Boreal Wood");
        assert!(!req.matches(3), "Stone is not wood");
        let plain = Requirement::item(23, 1);
        assert!(plain.matches(23));
        assert!(!plain.matches(9));
    }

    #[test]
    fn station_inheritance_walks_the_counts_as_chain() {
        // `Recipe.SetupTileInheritance` (`Recipe.cs:559-571`) +
        // `Player.SetAdjTile`'s recursion: near a furnace (17) satisfies a
        // campfire (215) requirement; the 302 (Glass Kiln)→17 (Furnace)→215
        // (Campfire) walk covers three hops.
        assert!(satisfies_station(17, 17));
        assert!(satisfies_station(215, 17));
        assert!(satisfies_station(215, 302));
        assert!(satisfies_station(215, 77));
        assert!(satisfies_station(215, 133));
        assert!(
            !satisfies_station(17, 215),
            "the parent does not satisfy the child"
        );
        assert!(!satisfies_station(300, 17));
    }

    #[test]
    fn test_dw_1_2_workbench_reference_recipe() {
        // `Recipe.cs:4751-4754`: 10x Wood -> Work Bench, no station - the C#
        // row authors the plain item 9 (no RequireGroup on this row).
        let wb = recipe_by_create(36);
        assert_eq!(wb.create, (36, 1));
        assert_eq!(wb.required.len(), 1);
        assert_eq!(wb.required[0].item, 9);
        assert_eq!(wb.required[0].stack, 10);
        assert_eq!(wb.required[0].group, NO_GROUP);
        assert!(wb.stations.is_empty());
    }

    #[test]
    fn test_dw_2_1_can_craft_cases() {
        // Work Bench (10x wood, by hand - the plain item 9): enough -> true.
        let zones = Zones::default();
        let adj = dry_adj();
        let wb = recipe_by_create(36);
        let inv = inv_with(&[(9, 10)]);
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], wb, &adj, &zones));
        // Not enough wood -> false. Ebonwood (619) does NOT substitute -
        // the bench row has no group (`Recipe.cs:4751-4754`).
        let inv = inv_with(&[(9, 9)]);
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], wb, &adj, &zones));
        let inv = inv_with(&[(619, 10)]);
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], wb, &adj, &zones));
        // The group substitute lives on the rows that carry RequireGroup -
        // the torch (1 Gel + 1 of any wood, `Recipe.cs:610-615`).
        let torch = recipe_by_create(8);
        let inv = inv_with(&[(23, 1), (9, 1)]);
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], torch, &adj, &zones));
        let inv = inv_with(&[(23, 1), (619, 1)]);
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], torch, &adj, &zones));
        // 1 gel and no wood: the wood group stays empty.
        let inv = inv_with(&[(23, 1)]);
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], torch, &adj, &zones));
    }

    #[test]
    fn the_environment_gates_the_liquid_and_biome_recipes() {
        // `PlayerMeetsEnvironmentConditions` (`Recipe.cs:322-358`).
        let zones = Zones::default();
        let mut adj = dry_adj();
        let inv = inv_with(&[(31, 1)]);
        let water = recipe_by_create(126);
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], water, &adj, &zones), "needWater");
        adj.water = true;
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], water, &adj, &zones));
        // The honey bottle needs honey, not water.
        let honey = recipe_by_create(1134);
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], honey, &adj, &zones));
        adj.honey = true;
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], honey, &adj, &zones));
        // The lava bomb: lava only.
        let lava_bomb = recipe_by_create(4825);
        let inv = inv_with(&[(4827, 1)]);
        adj.honey = false;
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], lava_bomb, &adj, &zones));
        adj.lava = true;
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], lava_bomb, &adj, &zones));
        // The snow cloud: the Sky Mill + the snow zone, both required.
        let snow = recipe_by_create(3756);
        let mut snow_adj = Adjacent {
            tiles: vec![305],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        let inv = inv_with(&[(751, 1)]);
        assert!(
            !can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], snow, &snow_adj, &zones),
            "no snow zone"
        );
        let zones = Zones {
            snow: true,
            graveyard: false,
        };
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], snow, &snow_adj, &zones));
        snow_adj.tiles = vec![18];
        assert!(
            !can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], snow, &snow_adj, &zones),
            "no Sky Mill"
        );
        // The graveyard shelf: the Bone Welder (300) + the graveyard zone.
        let shelf = recipe_by_create(1389);
        let gy_adj = Adjacent {
            tiles: vec![300],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        let inv = inv_with(&[(9, 1)]);
        let zones = Zones {
            snow: false,
            graveyard: false,
        };
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], shelf, &gy_adj, &zones));
        let zones = Zones {
            snow: false,
            graveyard: true,
        };
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], shelf, &gy_adj, &zones));
    }

    #[test]
    fn scan_adjacent_reads_liquids_and_the_water_tiles() {
        // `Player.AdjTiles` (`Player.cs:35998-36037`): liquid > 200 by type
        // (`:36023-36034`) + the `CountsAsWaterForCrafting` sink/fountain tiles
        // (`:36018-36021`) count as water.
        let mut w = World::new("t".into(), 40, 40);
        let mut p = Player::spawn(&w);
        p.x = 20.0 * 16.0;
        p.y = 20.0 * 16.0;
        let adj = scan_adjacent(&w, &p, (5, 3));
        assert!(!adj.water && !adj.honey && !adj.lava);
        // Shallow water (liquid <= 200) does not count.
        let i = w.index(20, 20);
        w.tiles[i].liquid = 100;
        let adj = scan_adjacent(&w, &p, (5, 3));
        assert!(!adj.water, "liquid > 200 only");
        w.tiles[i].liquid = 220;
        let adj = scan_adjacent(&w, &p, (5, 3));
        assert!(adj.water);
        w.tiles[i].liquid = 0;
        w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Lava);
        w.tiles[i].liquid = 220;
        let adj = scan_adjacent(&w, &p, (5, 3));
        assert!(adj.lava && !adj.water);
        // The sink tile (172) counts as a water source while dry.
        w.tiles[i].liquid = 0;
        w.tiles[i].clear_liquid_kind();
        w.tiles[i].kind = 172;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let adj = scan_adjacent(&w, &p, (5, 3));
        assert!(adj.water, "CountsAsWaterForCrafting");
    }

    #[test]
    fn the_chest_range_scan_finds_tile_chests_in_600px() {
        // `NearbyChests.GetChestsInRangeOf` (`NearbyChests.cs:10-31`): the
        // chest center within 600 px of the player's hitbox top-left
        // (`player.position`).
        let mut w = World::new("t".into(), 120, 120);
        let mut p = Player::spawn(&w);
        p.x = 40.0 * 16.0;
        p.y = 40.0 * 16.0;
        for (x, y) in [(45, 45), (42, 40), (80, 80)] {
            let i = w.index(x, y);
            w.tiles[i].kind = 21;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let chests = vec![
            WorldChest {
                tile: (45, 45),
                slots: vec![chest_slot(9, 20)],
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            WorldChest {
                tile: (42, 40),
                slots: Vec::new(),
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            // The (80,80) tile is inside the scan rectangle but beyond the
            // distance gate: without its store entry the radius test below
            // could never fail (`a09-C04-1`).
            WorldChest {
                tile: (80, 80),
                slots: Vec::new(),
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
        ];
        let found = chests_in_range(&w, &p, &chests, true, false);
        assert_eq!(found.len(), 2, "the far chest (80,80) is out of 600 px");
        assert!(
            !found.iter().any(|&i| chests[i as usize].tile == (80, 80)),
            "the distance gate drops the (80,80) chest"
        );
        assert!(found.iter().any(|&i| chests[i as usize].tile == (45, 45)));
        // The toggle off: an empty list (`Player.Settings.CraftFromNearbyChests`).
        assert!(chests_in_range(&w, &p, &chests, false, false).is_empty());
    }

    #[test]
    fn the_bank_tiles_in_range_ride_the_container_indices() {
        // `NearbyChests.GetBanksInRangeOf` (`NearbyChests.cs:61-91`): the
        // bank tiles 29/97/463/491 map to `Player.chest`'s -2..=-5 in the
        // `(600/16 + 2)`-tile rect around `player.Center`, deduped against the
        // containers already added (`Recipe.cs:390`).
        let mut w = World::new("t".into(), 120, 120);
        let mut p = Player::spawn(&w);
        p.x = 40.0 * 16.0;
        p.y = 40.0 * 16.0;
        for (x, kind) in [(45i32, 29u16), (46, 97), (47, 463), (48, 491)] {
            let i = w.index(x, 45);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // A Piggy Bank tile outside the rect (the scan spans x 1..=79 here).
        let far = w.index(100, 45);
        w.tiles[far].kind = 29;
        w.tiles[far].flags |= tr_core::tile::FLAG_ACTIVE;
        assert_eq!(chests_in_range(&w, &p, &[], true, false), [-2, -3, -4, -5]);
        // The open container is added first (`:377-380`); the tile arm dedupes.
        p.chest = -2;
        assert_eq!(chests_in_range(&w, &p, &[], true, false), [-2, -3, -4, -5]);
        // The nearby toggle off: only the open container is left. `Recipe.cs:378-381`
        // gates `_recipeChests.Add(player.GetCurrentContainer())` on `player.chest
        // != -1` alone — NOT on `Player.Settings.CraftFromNearbyChests` (that guard
        // starts at `:386`), and `GetCurrentContainer` answers the open bank
        // (`Player.cs:33814-33821`, `-2 => bank`). So with `p.chest == -2` the
        // toggle-off list is `[-2]`, not empty.
        assert_eq!(
            chests_in_range(&w, &p, &[], false, false),
            [-2],
            "the open bank stays a craft source with the nearby toggle off"
        );
        // Closed container + toggle off: nothing at all. The nearby bank tiles
        // live entirely inside `if (Player.Settings.CraftFromNearbyChests)`
        // (`Recipe.cs:386-402` → `NearbyChests.GetBanksInRangeOf`).
        p.chest = -1;
        assert!(
            chests_in_range(&w, &p, &[], false, false).is_empty(),
            "no open container and the toggle off = no chest sources"
        );
    }

    /// c0584 — `NearbyChests.ContainerIndexToPlayerBank` (`NearbyChests.cs:
    /// 119-130`): the `-5` arm returns false while `inventory[0..58]` carries
    /// item 5325 (stack > 0), so a nearby Void Vault tile (491) stops being a
    /// craft source; the other banks stay admitted.
    #[test]
    fn a_carried_closed_void_bag_5325_hides_the_nearby_void_vault_tile() {
        let mut w = World::new("t".into(), 120, 120);
        let mut p = Player::spawn(&w);
        p.x = 40.0 * 16.0;
        p.y = 40.0 * 16.0;
        for (x, kind) in [(45i32, 29u16), (46, 97), (47, 463), (48, 491)] {
            let i = w.index(x, 45);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        assert_eq!(chests_in_range(&w, &p, &[], true, false), [-2, -3, -4, -5]);
        // `carried_kinds` = the inventory[0..58] kinds with stack > 0.
        p.carried_kinds = vec![5325];
        assert_eq!(chests_in_range(&w, &p, &[], true, false), [-2, -3, -4]);
        // A different carried item (the Void Bag 4131) does not gate it.
        p.carried_kinds = vec![4131];
        assert_eq!(chests_in_range(&w, &p, &[], true, false), [-2, -3, -4, -5]);
    }

    /// c0585 - `NearbyChests.GetBanksInRangeOf`'s container-projectile arm
    /// (`NearbyChests.cs:44-60`; `Projectile.TryGetContainerIndex`,
    /// `Projectile.cs:80567-80581`): a live Money Trough / Chester (525 / 960)
    /// answers the Piggy Bank `-2`, a Void Lens (734) the Void Vault `-5`,
    /// when the projectile Hitbox's closest point to `player.Center`
    /// (`Utils.ClosestPointInRect` + `ToTileCoordinates`) lands in the
    /// `(600/16 + 2)`-tile rect; the `-5` Closed-Void-Bag 5325 guard
    /// (`NearbyChests.cs:119-130`) applies and duplicates are dropped.
    #[test]
    fn the_container_projectiles_in_range_answer_the_bank_indices() {
        use crate::projectile::Projectile;
        let w = World::new("t".into(), 120, 120);
        let mut p = Player::spawn(&w);
        p.x = 40.0 * 16.0;
        p.y = 40.0 * 16.0;
        let proj = |kind: u16, x: f32, y: f32| Projectile {
            active: true,
            kind,
            pos: glam::Vec2::new(x, y),
            w: 32.0,
            h: 32.0,
            ..Default::default()
        };
        // The Money Trough (525), the Chester (960) and the Void Lens (734)
        // at the player's tile: the two -2 projectiles dedupe.
        let near = [
            proj(525, 45.0 * 16.0, 45.0 * 16.0),
            proj(960, 46.0 * 16.0, 46.0 * 16.0),
            proj(734, 41.0 * 16.0, 41.0 * 16.0),
        ];
        assert_eq!(
            chests_in_range_with_projectiles(&w, &p, &[], &near, true, false),
            [-2, -5]
        );
        // A closed Void Bag (5325) hides the Void Lens' -5 entry only.
        p.carried_kinds = vec![5325];
        assert_eq!(
            chests_in_range_with_projectiles(&w, &p, &[], &near, true, false),
            [-2]
        );
        p.carried_kinds.clear();
        // Out-of-rect (beyond the 39-tile rect), inactive and non-container
        // projectiles contribute nothing.
        let far = proj(525, 200.0 * 16.0, 200.0 * 16.0);
        let mut dead = proj(734, 41.0 * 16.0, 41.0 * 16.0);
        dead.active = false;
        let other = proj(1, 41.0 * 16.0, 41.0 * 16.0);
        assert!(
            chests_in_range_with_projectiles(&w, &p, &[], &[far, dead, other], true, false)
                .is_empty()
        );
        // The open bank container is added first and the projectile arm
        // dedupes against it (`Recipe.cs:377-394`).
        p.chest = -2;
        assert_eq!(
            chests_in_range_with_projectiles(&w, &p, &[], &near, true, false),
            [-2, -5]
        );
        // The nearby toggle off: no projectile scan at all
        // (`Recipe.cs:386-402`, `CraftFromNearbyChests`).
        p.chest = -1;
        assert!(
            chests_in_range_with_projectiles(&w, &p, &[], &near, false, false).is_empty(),
            "the projectile bank arm is inside the nearby toggle"
        );
    }

    #[test]
    fn the_chest_ingredients_count_and_drain() {
        let mut rng = UnifiedRandom::new(1);
        let mut prefix_rng = UnifiedRandom::new(2);
        // `CollectItemsFromChests` + `Consume` (`CraftingRequests.cs:218-254`):
        // the chest stacks count toward the recipe and drain after the
        // inventory.
        let mut w = world_with_station(21, 33, 33);
        let mut p = Player::spawn(&w);
        p.x = 30.0 * 16.0;
        p.y = 30.0 * 16.0;
        let mut chests = vec![WorldChest {
            tile: (33, 33),
            slots: vec![chest_slot(9, 6), chest_slot(619, 4)],
            name: String::new(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        }];
        let in_range = chests_in_range(&w, &p, &chests, true, false);
        // The work bench needs 10 wood: 4 in the inventory + 10 in the chest.
        let mut inv = inv_with(&[(9, 4)]);
        let adj = dry_adj();
        let zones = Zones::default();
        assert!(can_craft(
            &inv,
            &empty_equip(),
            &chests,
            &no_banks(),
            &in_range,
            recipe_by_create(36),
            &adj,
            &zones
        ));
        // The drain takes the inventory first, then the chest.

        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &in_range,
                recipe_by_create(36),
                &adj,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 36,
                count: 1,
                prefix: 0
            })
        );
        assert_eq!(count_kind(&inv, 9), 0, "the inventory drained first");
        let chest = &chests[0];
        // Chest slots are indexed with implicit air (`chest.rs`): the wood's
        // slot drains to air in place, the mahogany keeps its slot.
        assert_eq!(chest.slots, [crate::item::EMPTY_SLOT, chest_slot(619, 4)]);
    }

    /// M3-CHEST-UI: draining a chest's last stocked slot folds it into the
    /// implicit-air tail — `ConsumeItemsFrom` clears the slot to air in
    /// place (`CraftingRequests.cs:262-290`), and the trailing air is
    /// implied beyond the list length (see `chest.rs`).
    #[test]
    fn draining_the_last_stocked_chest_slot_trims_the_implicit_air_tail() {
        let mut rng = UnifiedRandom::new(1);
        let mut w = world_with_station(21, 33, 33);
        let mut p = Player::spawn(&w);
        p.x = 30.0 * 16.0;
        p.y = 30.0 * 16.0;
        let mut chests = vec![WorldChest {
            tile: (33, 33),
            slots: vec![chest_slot(9, 6)],
            name: String::new(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        }];
        let in_range = chests_in_range(&w, &p, &chests, true, false);
        // The work bench needs 10 wood: 4 from the inventory drain the chest
        // fully.
        let mut inv = inv_with(&[(9, 4)]);
        let adj = dry_adj();
        let zones = Zones::default();
        let mut prefix_rng = UnifiedRandom::new(2);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &in_range,
                recipe_by_create(36),
                &adj,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 36,
                count: 1,
                prefix: 0
            })
        );
        assert_eq!(chests[0].slots, [], "the drained slot folded into the tail");
    }

    /// craft_736: the open bank (`Player.chest == -2..=-5`) is a craft source
    /// (`CollectItemsFromChests`, `Recipe.cs:375-380` `GetCurrentContainer`),
    /// resolved through `bank_for_chest`; the bank's fixed 40 slots drain in
    /// place (`CraftingRequests.cs:239-291`).
    #[test]
    fn the_open_bank_is_a_craft_source_and_the_fixed_slots_drain_in_place() {
        let mut rng = UnifiedRandom::new(1);
        let mut prefix_rng = UnifiedRandom::new(2);
        let mut w = world_with_station(18, 33, 33);
        let mut p = Player::spawn(&w);
        p.x = 30.0 * 16.0;
        p.y = 30.0 * 16.0;
        p.chest = -2; // the piggy bank (`bank.rs`'s bank_for_chest(-2) == 0)
        let mut banks = no_banks();
        banks[0][0] = chest_slot(9, 6);
        banks[0][1] = chest_slot(619, 4);
        let in_range = chests_in_range(&w, &p, &[], false, false);
        assert_eq!(in_range, [-2], "the open bank rides its container index");
        let mut inv = inv_with(&[(9, 4)]);
        let adj = dry_adj();
        let zones = Zones::default();
        // The work bench needs 10 wood: 4 in the inventory + 6 in the bank.
        assert!(can_craft(
            &inv,
            &empty_equip(),
            &[],
            &banks,
            &in_range,
            recipe_by_create(36),
            &adj,
            &zones
        ));
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut [],
                &mut banks,
                &in_range,
                recipe_by_create(36),
                &adj,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 36,
                count: 1,
                prefix: 0
            })
        );
        assert_eq!(count_kind(&inv, 9), 0, "the inventory drained first");
        // The bank keeps its slot positions (fixed array): air in place.
        assert_eq!(banks[0][0].count, 0, "the wood slot cleared in place");
        assert_eq!(banks[0][1].kind, 619, "the neighbouring slot kept its place");
    }

    /// craft_736: `useVoidBag`'s `bank4` (`Recipe.cs:382-385`) is a craft
    /// source at `-5`; the `player.chest != -5` half keeps the already-open
    /// vault from being added twice.
    #[test]
    fn the_void_bag_bank4_is_a_craft_source_without_duplicating_the_open_vault() {
        let mut w = world_with_station(18, 33, 33);
        let mut p = Player::spawn(&w);
        p.x = 30.0 * 16.0;
        p.y = 30.0 * 16.0;
        let mut banks = no_banks();
        banks[3][0] = chest_slot(9, 6);
        p.chest = -1;
        assert_eq!(
            chests_in_range(&w, &p, &[], false, true),
            [-5],
            "useVoidBag adds bank4"
        );
        p.chest = -5;
        assert_eq!(
            chests_in_range(&w, &p, &[], false, true),
            [-5],
            "the `chest != -5` dedupe (`Recipe.cs:382`)"
        );
        p.chest = -1;
        assert!(
            chests_in_range(&w, &p, &[], false, false).is_empty(),
            "no Void Bag, no bank4"
        );
        // The read half counts bank4 through `bank_for_chest`.
        let in_range = [-5];
        let inv = inv_with(&[(9, 4)]);
        assert!(can_craft(
            &inv,
            &empty_equip(),
            &[],
            &banks,
            &in_range,
            recipe_by_create(36),
            &dry_adj(),
            &Zones::default()
        ));
    }

    /// craft_736: the C# addition order — the open container first, then the
    /// Void Bag (`CollectItemsFromChests`, `Recipe.cs:375-385`).
    #[test]
    fn the_open_container_precedes_the_void_bag() {
        let w = World::new("t".into(), 120, 120);
        let mut p = Player::spawn(&w);
        p.chest = 0;
        let chests = vec![WorldChest {
            tile: (0, 0),
            slots: Vec::new(),
            name: String::new(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        }];
        assert_eq!(chests_in_range(&w, &p, &chests, false, true), [0, -5]);
    }

    /// M3-CHEST-UI DW-1.4: `GetChestsInRangeOf` walks `Main.chest[]`
    /// (`NearbyChests.cs:18-30`) — non-null record + 600-px distance ONLY,
    /// no tile-kind or tile-active test. A store entry whose tile was broken
    /// without cleanup stays a non-null record in the C#, so it still answers
    /// the range walk (the old tile-liveness filter was a port-only gate;
    /// c5055).
    #[test]
    fn a_stale_entry_with_a_dead_tile_is_filtered_from_the_range_scan() {
        let mut w = World::new("t".into(), 120, 120);
        let mut p = Player::spawn(&w);
        p.x = 40.0 * 16.0;
        p.y = 40.0 * 16.0;
        // One live chest tile at (45, 45); the stale entry sits where its
        // tile was broken — (60, 60) has no active tile and is within the
        // 600 px reach, so the record alone answers (`NearbyChests.cs:23-24`).
        let i = w.index(45, 45);
        w.tiles[i].kind = 21;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let chests = vec![
            WorldChest {
                tile: (45, 45),
                slots: vec![chest_slot(9, 20)],
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            WorldChest {
                tile: (60, 60),
                slots: Vec::new(),
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
        ];
        let found = chests_in_range(&w, &p, &chests, true, false);
        assert_eq!(found, [0, 1], "the dead-tile record is still in Main.chest[]");
        assert_eq!(chests[found[0] as usize].tile, (45, 45));
        assert_eq!(chests[found[1] as usize].tile, (60, 60));
    }

    #[test]
    fn the_toggle_off_ignores_the_chests() {
        // `CraftFromNearbyChests` off: the chest stacks don't count
        // (`Recipe.cs:386-398`).
        let mut w = world_with_station(21, 33, 33);
        let mut p = Player::spawn(&w);
        p.x = 30.0 * 16.0;
        p.y = 30.0 * 16.0;
        let chests = vec![WorldChest {
            tile: (33, 33),
            slots: vec![chest_slot(9, 20)],
            name: String::new(),
            max_items: DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        }];
        let inv = inv_with(&[(9, 4)]);
        let adj = dry_adj();
        let zones = Zones::default();
        let wb = recipe_by_create(36);
        let owned_off = collect_owned(&inv, &empty_equip(), &chests, &no_banks(), &chests_in_range(&w, &p, &chests, false, false));
        assert!(!craftable(wb, &owned_off, &adj, &zones));
        let owned_on = collect_owned(&inv, &empty_equip(), &chests, &no_banks(), &chests_in_range(&w, &p, &chests, true, false));
        assert!(craftable(wb, &owned_on, &adj, &zones));
    }

    #[test]
    fn available_is_the_update_recipe_list_composition() {
        // `Recipe.UpdateRecipeList` (`Recipe.cs:230-259`): environment x
        // enough-ingredients — no partial rows.
        let mut w = world_with_station(18, 31, 32);
        let mut p = Player::spawn(&w);
        p.x = 30.0 * 16.0;
        p.y = 30.0 * 16.0;
        let adj = scan_adjacent(&w, &p, (5, 3));
        assert!(adj.tiles.contains(&18), "the work bench adjacent");
        let zones = Zones::default();
        // 16 wood: the work bench (10) is craftable, the door (6) too.
        let inv = inv_with(&[(9, 16)]);
        let av = available(&inv, &empty_equip(), &[], &no_banks(), &[], &adj, &zones, None, None);
        assert!(av.iter().any(|&i| RECIPES[i].create.0 == 36));
        assert!(av.iter().any(|&i| RECIPES[i].create.0 == 25));
        // The water bottle is not: no water, no bottle.
        assert!(!av.iter().any(|&i| RECIPES[i].create.0 == 126));
        // 9 wood: the bench drops off the list.
        let inv = inv_with(&[(9, 9)]);
        let av = available(&inv, &empty_equip(), &[], &no_banks(), &[], &adj, &zones, None, None);
        assert!(!av.iter().any(|&i| RECIPES[i].create.0 == 36));
    }

    #[test]
    fn addrecipe_sets_alchemy_on_the_tile_13_recipes() {
        // `AddRecipe` (`Recipe.cs:16723-16736`, gate `:16725-16728`):
        // `requiredTile == 13` ⇒ `alchemy = true` — the discount gate.
        for r in RECIPES {
            if r.stations.contains(&13) {
                assert!(r.alchemy, "recipe {:?}", r.create);
            }
        }
        // And the two subset potions are there.
        assert!(recipe_by_create(28).alchemy && recipe_by_create(28).stations == &[13]);
        assert!(recipe_by_create(188).alchemy && recipe_by_create(188).stations == &[13]);
    }

    #[test]
    fn the_alchemy_table_discounts_a_third_of_the_units() {
        // `GetIngredientCraftingDiscount` (`Recipe.cs:214-228`): while the
        // recipe brews at an alchemy table, each unit survives on a 1/3 roll.
        let mut w = world_with_station(13, 30, 32); // the placed bottle
        let i = w.index(32, 32);
        w.tiles[i].kind = 355; // the alchemy table next to it
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = Player::spawn(&w);
        p.x = 30.0 * 16.0;
        p.y = 30.0 * 16.0;
        let adj = scan_adjacent(&w, &p, (5, 3));
        assert!(adj.alchemy_table, "the alchemy table is adjacent");
        // Near the table the bottle requirement is satisfied too
        // (`TileCountsAs` 355->13).
        assert!(adj.tiles.iter().any(|&k| satisfies_station(13, k)));
        let zones = Zones::default();
        let lhp = recipe_by_create(28);
        let mut chests = Vec::new();
        // Generous stock: 9 mushroom, 18 gel, 18 bottles.
        let mut inv = inv_with(&[(5, 9), (23, 18), (31, 18)]);
        let mut rng = UnifiedRandom::new(7);
        let mut prefix_rng = UnifiedRandom::new(8);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                lhp,
                &adj,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 28,
                count: 2,
                prefix: 0
            })
        );
        // The consumed amounts are the stacks minus the rolled-off units. The
        // seed-7 `Next(3)` stream is 1, 2, 1, 0, 1 (one roll per unit of each
        // entry's stack 1, 2, 2 — `Recipe.cs:219-224`), so the expected free
        // units are 0, 0, 1 and the remaining counts are fixed literals (not
        // recomputed through `ingredient_discount`).
        assert_eq!(count_kind(&inv, 5), 8, "mushroom: 1 roll (1), 0 free");
        assert_eq!(count_kind(&inv, 23), 16, "gel: 2 rolls (2, 1), 0 free");
        assert_eq!(count_kind(&inv, 31), 17, "bottle: 2 rolls (0, 1), 1 free");
        // The bottle without the alchemy table: every unit drains.
        let bottle_only = Adjacent {
            tiles: vec![13],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        let mut inv = inv_with(&[(5, 1), (23, 2), (31, 2)]);
        let mut rng = UnifiedRandom::new(7);
        let mut prefix_rng = UnifiedRandom::new(8);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                lhp,
                &bottle_only,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 28,
                count: 2,
                prefix: 0
            })
        );
        assert_eq!(count_kind(&inv, 5), 0);
        assert_eq!(count_kind(&inv, 23), 0);
        assert_eq!(count_kind(&inv, 31), 0);
        // A non-alchemy recipe at the same alchemy table: no unit rolls, so
        // the torch (8) drains both ingredients and the seed-7 stream is still
        // at its first draw (1) — the discount gate is the recipe's `alchemy`
        // flag, not the table alone (`Recipe.cs:217`).
        let mut inv = inv_with(&[(23, 1), (9, 1)]);
        let mut rng = UnifiedRandom::new(7);
        let mut prefix_rng = UnifiedRandom::new(8);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(8),
                &adj,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 8,
                count: 3,
                prefix: 0
            })
        );
        assert_eq!(count_kind(&inv, 23), 0, "gel drains fully");
        assert_eq!(count_kind(&inv, 9), 0, "wood drains fully");
        assert_eq!(rng.next_max(3), 1, "no discount rolls without the alchemy flag");
    }

    #[test]
    fn test_dw_2_2_try_craft_consumes_and_returns() {
        let mut rng = UnifiedRandom::new(1);
        // Wood spread across three slots (4 + 4 + 2): a 10x-wood recipe
        // consumes all three, exact amounts.
        let mut inv = inv_with(&[(9, 4)]);
        inv[1] = ItemSlot {
            kind: 9,
            name: "Wood",
            count: 4,
            prefix: 0,
        };
        inv[2] = ItemSlot {
            kind: 9,
            name: "Wood",
            count: 2,
            prefix: 0,
        };
        let wb = recipe_by_create(36);
        let adj = dry_adj();
        let zones = Zones::default();
        let mut chests = Vec::new();
        let mut prefix_rng = UnifiedRandom::new(2);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                wb,
                &adj,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 36,
                count: 1,
                prefix: 0
            })
        );
        assert_eq!(count_kind(&inv, 9), 0);
    }

    #[test]
    fn test_dw_2_3_scan_adjacent_semantics() {
        let w = world_with_station(18, 18, 18);
        let mut p = Player::spawn(&w);
        p.x = 20.0 * 16.0; // tile 20: region x 15..=26, y 17..=18+
        p.y = 20.0 * 16.0;
        let adj = scan_adjacent(&w, &p, (5, 3));
        assert!(
            adj.tiles.contains(&18),
            "work bench adjacent: {:?}",
            adj.tiles
        );
        // Far away: the station is out of the region.
        let w2 = world_with_station(18, 100, 100);
        let adj2 = scan_adjacent(&w2, &p, (5, 3));
        assert!(!adj2.tiles.contains(&18), "{:?}", adj2.tiles);
    }

    #[test]
    fn the_station_reach_region_matches_the_csharp_xna_rect() {
        // `Player.AdjTiles` (`Player.cs:35998-36037`) scans
        // `WorldUtils.ClampToWorld(TileReachCheckSettings.Simple.GetTileRegion(this, ateArtisanBread ? 4 : 0))`
        // (`Player.cs:36008-36009`).
        // `GetTileRegion(Player, int TB)` returns `new Rectangle(LX, LY, HX - LX, HY - LY)`
        // (`DataStructures/TileReachCheckSettings.cs:64-68`) and the **XNA** `Rectangle.Right`
        // is `X + Width` (exclusive — the same convention as
        // `tr_core::whip::Rect::right`), so `Right == HX` and the C#'s
        // `for (i = Left; i <= Right; i++)` (`Player.cs:36010-36012`) covers `LX..=HX`.
        // The port's inclusive `lx..=hx` is therefore 1:1; S1-L-11b's
        // "one tile wider" claim assumed the System.Drawing
        // `Right = X + Width - 1` convention (docs/research/21 D2).
        let seen = |x: i32, y: i32| {
            let w = world_with_station(18, x, y);
            let mut p = Player::spawn(&w);
            p.x = 20.0 * 16.0; // LX = 20-5 = 15, HX = ceil(340/16)-1+5 = 26
            p.y = 20.0 * 16.0; // LY = 20-3 = 17, HY = ceil(362/16)-1+3 = 25
            scan_adjacent(&w, &p, (5, 3)).tiles.contains(&18)
        };
        assert!(seen(15, 20), "the left edge is in reach");
        assert!(!seen(14, 20), "one tile left of the reach is out");
        assert!(
            seen(26, 20),
            "HX is inclusive (XNA Rectangle.Right == X + Width)"
        );
        assert!(!seen(27, 20), "one tile past HX is out");
        assert!(seen(20, 17), "the top edge is in reach");
        assert!(!seen(20, 16), "one tile above the reach is out");
        assert!(seen(20, 25), "HY is inclusive");
        assert!(!seen(20, 26), "one tile below HY is out");
    }

    #[test]
    fn test_dw_2_4_station_gate_and_dirty_inputs() {
        // Iron Bar requires a furnace adjacent: without one, no craft even
        // with the ingredient present.
        let zones = Zones::default();
        let adj = dry_adj();
        let inv = inv_with(&[(11, 3)]);
        let bar = recipe_by_create(22);
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], bar, &adj, &zones));
        let furnace = Adjacent {
            tiles: vec![17],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], bar, &furnace, &zones));
        // Empty inventory: cannot craft anything.
        let inv = [crate::item::EMPTY_SLOT; INV];
        assert!(!can_craft(
            &inv,
            &empty_equip(),
            &[],
            &no_banks(),
            &[],
            recipe_by_create(36),
            &adj,
            &zones
        ));
        // Two different ingredients at once (torch: gel + wood).
        let mut inv = inv_with(&[(23, 1)]);
        let torch = recipe_by_create(8);
        assert!(!can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], torch, &adj, &zones));
        inv[1] = ItemSlot { kind: 9, name: "Wood", count: 1, prefix: 0 };
        assert!(can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], torch, &adj, &zones));
    }

    #[test]
    fn test_dw_2_5_full_inventory_still_crafts() {
        let mut rng = UnifiedRandom::new(1);
        // Fill every slot with stone, keep 10 wood in the first slot: the
        // work bench still crafts — `CraftingRequests.CraftItem`
        // (`GameContent/CraftingRequests.cs:102`) always performs the first
        // craft. Vanilla hands the result to `Main.mouseItem` in
        // `Main.CraftItem_GrantItem` (`Main.cs:43740-43744`), moving it off
        // the cursor only on the quick-craft branch (`:43745-43755`); the
        // port grants the result to the caller directly (documented deviation).
        let mut inv = inv_with(&[(9, 10)]);
        for slot in inv.iter_mut().skip(1) {
            *slot = ItemSlot {
                kind: 3,
                name: "Stone Block",
                count: 999,
                prefix: 0,
            };
        }
        let wb = recipe_by_create(36);
        let adj = dry_adj();
        let zones = Zones::default();
        let mut chests = Vec::new();
        let mut prefix_rng = UnifiedRandom::new(2);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                wb,
                &adj,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 36,
                count: 1,
                prefix: 0
            })
        );
    }

    #[test]
    fn furniture_recipe_crafts_and_consumes() {
        let mut rng = UnifiedRandom::new(1);
        let mut prefix_rng = UnifiedRandom::new(2);
        // 16 wood -> work bench (by hand) leaves 6, exactly a door — which
        // then needs the bench standing next to the player. The chest needs
        // the iron bar too: wood alone is refused.
        let zones = Zones::default();
        let adj = dry_adj();
        let mut chests = Vec::new();
        let mut inv = inv_with(&[(9, 16)]);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(36),
                &adj,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 36,
                count: 1,
                prefix: 0
            })
        );
        assert_eq!(count_kind(&inv, 9), 6);
        let door = recipe_by_create(25);
        let bench = Adjacent {
            tiles: vec![18],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        assert!(
            !can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], door, &adj, &zones),
            "no station adjacent yet"
        );
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                door,
                &bench,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 25,
                count: 1,
                prefix: 0
            })
        );
        assert_eq!(count_kind(&inv, 9), 0);
        // The chest's wood is the plain item 9 (no group on the C# row);
        // the iron-bar half still draws from the IronBar group.
        let mut inv = inv_with(&[(9, 8)]);
        assert!(!can_craft(
            &inv,
            &empty_equip(),
            &[],
            &no_banks(),
            &[],
            recipe_by_create(48),
            &bench,
            &zones
        ));
        let mut inv = inv_with(&[(9, 8), (704, 2)]);
        assert!(
            can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], recipe_by_create(48), &bench, &zones),
            "Lead Bar is IronBar"
        );
    }

    #[test]
    fn the_utility_batch_chains_the_stations() {
        // The C# rows: Chain x15 (anvil), Sawmill (work bench + the chain),
        // Loom (sawmill), Sign (work bench), Cooking Pot (anvil), Bowl
        // (furnace, clay), Gold Candle (work bench, gold bar + torch).
        let mut rng = UnifiedRandom::new(1);
        let mut prefix_rng = UnifiedRandom::new(2);
        let zones = Zones::default();
        let anvil = Adjacent {
            tiles: vec![16],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        let bench = Adjacent {
            tiles: vec![18],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        let sawmill = Adjacent {
            tiles: vec![106],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        let furnace = Adjacent {
            tiles: vec![17],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        let mut chests = Vec::new();
        // Chain: one Lead Bar (the IronBar group) makes 15 — the anvil gates it.
        let mut inv = inv_with(&[(704, 1)]);
        assert!(
            !can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], recipe_by_create(85), &bench, &zones),
            "anvil required"
        );
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(85),
                &anvil,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 85,
                count: 15,
                prefix: 0
            })
        );
        // The sawmill: wood + iron bars + the fresh chain, at the work bench.
        let mut inv = inv_with(&[(9, 10), (704, 2), (85, 1)]);
        assert!(
            !can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], recipe_by_create(363), &anvil, &zones),
            "work bench required"
        );
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(363),
                &bench,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 363,
                count: 1,
                prefix: 0
            })
        );
        // The loom rides the sawmill station; the sign is a plain work bench row.
        let mut inv = inv_with(&[(9, 12)]);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(332),
                &sawmill,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 332,
                count: 1,
                prefix: 0
            })
        );
        let mut inv = inv_with(&[(9, 6)]);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(171),
                &bench,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 171,
                count: 1,
                prefix: 0
            })
        );
        // The cooking pot: iron bars + wood at the anvil. The bowl: clay at
        // the furnace. The gold candle: a gold bar + a torch at the work bench.
        let mut inv = inv_with(&[(22, 10), (9, 2)]);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(345),
                &anvil,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 345,
                count: 1,
                prefix: 0
            })
        );
        let mut inv = inv_with(&[(133, 2)]);
        assert!(
            !can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], recipe_by_create(356), &bench, &zones),
            "furnace required"
        );
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(356),
                &furnace,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 356,
                count: 1,
                prefix: 0
            })
        );
        let mut inv = inv_with(&[(19, 1), (8, 1)]);
        assert_eq!(
            try_craft(
                &mut inv,
                &mut empty_equip(),
                &mut chests,
                &mut no_banks(),
                &[],
                recipe_by_create(105),
                &bench,
                &zones,
                &Gates::default(),
                &mut rng,
                &mut prefix_rng
            ),
            Some(CreatedItem {
                kind: 105,
                count: 1,
                prefix: 0
            })
        );
    }

    // --- S1-L-11d: the created-item pipeline, the reach, the gated rows ----

    #[test]
    fn s1_l_11d_the_created_item_takes_the_csharp_on_created_swap() {
        // `CraftingRequests.CreateResult` (`GameContent/CraftingRequests.cs:122-131`)
        // clones the recipe's item and runs `Item.OnCreated(ItemCreationContext)`
        // (`Item.cs:41126-41132`): a created ShellphoneDummy (5437) becomes the
        // Shellphone (5358).
        let recipe = Recipe {
            create: (5437, 1),
            ..BASE
        };
        let mut rng = UnifiedRandom::new(7);
        let made = create_result(&recipe, &mut rng);
        assert_eq!(made.kind, 5358, "the OnCreated swap");
        assert_eq!(made.count, 1);
        assert_eq!(made.prefix, 0, "the Shellphone takes no prefix");
    }

    #[test]
    fn s1_l_11d_a_created_prefixable_item_takes_a_random_prefix() {
        // `if (item.stack <= 1) { item.Prefix(-1); }` (`GameContent/CraftingRequests.cs:126-129`)
        // — the natural spawn roll (`Item.cs:492-613`).
        let recipe = Recipe {
            create: (1, 1),
            ..BASE
        };
        let mut rng = UnifiedRandom::new(11);
        let made = create_result(&recipe, &mut rng);
        assert_ne!(made.prefix, 0, "a prefixable craft takes a prefix");
        // A stack above one takes none (`item.stack <= 1`).
        let stacked = Recipe {
            create: (1, 5),
            ..BASE
        };
        let made = create_result(&stacked, &mut rng);
        assert_eq!(made.prefix, 0, "a stack of five takes no prefix");
        // A kind that cannot carry prefixes takes none (and draws nothing).
        let plain = Recipe {
            create: (2, 1),
            ..BASE
        };
        let made = create_result(&plain, &mut rng);
        assert_eq!(made.prefix, 0);
    }

    #[test]
    fn s1_l_11d_the_tile_reach_follows_the_csharp_formula() {
        // `Player.tileRangeX`/`tileRangeY` (the defaults `Player.cs:2476-2482`)
        // + `TileReachCheckSettings.Simple`
        // (`DataStructures/TileReachCheckSettings.cs:16-20`, `:28-51`): the
        // 20-tile clamp and the artisan loaf's +4 (`Player.cs:36008`).
        assert_eq!(
            tile_reach(false, false, false, false),
            (5, 3),
            "the defaults"
        );
        // The Extendo Grip (2215) / the Architect's Gizmo Pack (3061):
        // +3/+2 (`Player.cs:13126-13130`).
        assert_eq!(tile_reach(true, false, false, false), (8, 5));
        // The equipped Toolbox accessory (1923): +1/+1 (`Player.cs:15054-15058`).
        assert_eq!(tile_reach(false, true, false, false), (6, 4));
        // The Journey mode's Far Placement Range power: x2 and +8/+8
        // (`Player.cs:18918-18927`).
        assert_eq!(tile_reach(false, false, true, false), (18, 14));
        // The artisan loaf: +4/+4 (`Player.cs:36008`).
        assert_eq!(tile_reach(false, false, false, true), (9, 7));
        // The clamp (`TileReachLimit = 20`) comes before the loaf's +4.
        assert_eq!(tile_reach(true, true, true, false), (20, 17));
        assert_eq!(tile_reach(true, true, true, true), (24, 21));
    }

    #[test]
    fn s1_l_11d_the_artisan_bread_reaches_a_far_station() {
        // `Player.AdjTiles` (`Player.cs:35998-36037`, the loaf `TB` at
        // `:36008`): the artisan loaf's +4 tiles widen the reach region.
        let w = world_with_station(18, 28, 20);
        let mut p = Player::spawn(&w);
        p.x = 20.0 * 16.0;
        p.y = 20.0 * 16.0;
        let default = scan_adjacent(&w, &p, tile_reach(false, false, false, false));
        assert!(
            !default.tiles.contains(&18),
            "the far bench is out of reach"
        );
        let wide = scan_adjacent(&w, &p, tile_reach(false, false, false, true));
        assert!(
            wide.tiles.contains(&18),
            "the artisan loaf reaches it: {:?}",
            wide.tiles
        );
    }

    #[test]
    fn s1_l_11d_the_gated_recipes_need_their_world_flags() {
        // `Recipe.PlayerMeetsEnvironmentConditions` (`Recipe.cs:322-358`, the
        // gates `:349-356`): the Torch God's recipe
        // needs `player.unlockedBiomeTorches` and the Mechdusa recipe the
        // "for the worthy" seed (`SpecialSeedFeatures.Mechdusa`).
        let torch_potion = RECIPES
            .iter()
            .find(|r| r.need_torch_gods_favor && r.create.0 == 5573)
            .expect("the Torch God's potion row");
        let torch_master = RECIPES
            .iter()
            .find(|r| r.need_torch_gods_favor && r.create.0 == 5638)
            .expect("the Torch God's master row");
        let mechdusa = RECIPES
            .iter()
            .find(|r| r.need_mechdusa)
            .expect("the Mechdusa row");
        assert_eq!(mechdusa.create.0, 5334);
        // The Torch God's potion: 126/8/313/314/318 at the alchemy table
        // (`Recipe.cs:1694-1708`).
        let inv = inv_with(&[(126, 1), (8, 1), (313, 1), (314, 1), (318, 1)]);
        let adj = Adjacent {
            tiles: vec![13],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: true,
        };
        let zones = Zones::default();
        assert!(
            !can_craft_with_gates(
                &inv,
                &empty_equip(),
                &[],
                &no_banks(),
                &[],
                torch_potion,
                &adj,
                &zones,
                &Gates::default()
            ),
            "the biome torches are locked"
        );
        assert!(
            can_craft_with_gates(
                &inv,
                &empty_equip(),
                &[],
                &no_banks(),
                &[],
                torch_potion,
                &adj,
                &zones,
                &Gates {
                    unlocked_biome_torches: true,
                    mechdusa: false
                }
            ),
            "the biome torches are unlocked"
        );
        // The Mechdusa row rides the seed gate.
        let inv = inv_with(&[(544, 1), (557, 1), (556, 1)]);
        let adj = Adjacent {
            tiles: vec![134],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        assert!(
            !can_craft_with_gates(&inv, &empty_equip(), &[], &no_banks(), &[], mechdusa, &adj, &zones, &Gates::default()),
            "the Mechdusa seed is off"
        );
        assert!(
            can_craft_with_gates(
                &inv,
                &empty_equip(),
                &[],
                &no_banks(),
                &[],
                mechdusa,
                &adj,
                &zones,
                &Gates {
                    unlocked_biome_torches: false,
                    mechdusa: true
                }
            ),
            "the Mechdusa seed is on"
        );
        // The Torch God's master row carries the same gate.
        assert!(torch_master.need_torch_gods_favor);
    }

    #[test]
    fn s1_l_11d_a_prefixable_recipe_crafts_once_per_click() {
        // `Main.CursorHasSpaceToCraftRecipe` (`Main.cs:43441-43445`) via
        // `TryAllowingToCraftRecipe` (`:43447-43480`): the C#'s cursor holds
        // the crafted item and the gate refuses a prefixable one outright
        // (`!item.CanHavePrefixes()`), so the shift-craft of a
        // weapon yields a single item — while a stackable one (the torches)
        // keeps crafting.
        let adj = Adjacent {
            tiles: vec![16],
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        };
        let zones = Zones::default();
        let gates = Gates::default();
        // The iron pickaxe (1): 10 iron bars (22) + 3 wood at the anvil.
        let mut inv = inv_with(&[(22, 40), (9, 9)]);
        let mut craft_rng = UnifiedRandom::new(3);
        let mut prefix_rng = UnifiedRandom::new(4);
        let mut chests: Vec<WorldChest> = Vec::new();
        let made = try_craft_qty(
            &mut inv,
            &mut empty_equip(),
            &mut chests,
            &mut no_banks(),
            &[],
            recipe_by_create(1),
            &adj,
            &zones,
            &gates,
            &mut craft_rng,
            &mut prefix_rng,
            10,
        );
        assert_eq!(made.len(), 1, "a prefixable result crafts once");
        // The torch (8): three per craft, by hand.
        let mut inv = inv_with(&[(9, 30), (23, 30)]);
        let mut craft_rng = UnifiedRandom::new(3);
        let mut prefix_rng = UnifiedRandom::new(4);
        let made = try_craft_qty(
            &mut inv,
            &mut empty_equip(),
            &mut chests,
            &mut no_banks(),
            &[],
            recipe_by_create(8),
            &dry_adj(),
            &zones,
            &gates,
            &mut craft_rng,
            &mut prefix_rng,
            10,
        );
        assert_eq!(made.len(), 10, "the stackable torch crafts ten times");
        assert_eq!(made[0].count, 3, "three torches per craft");
    }

    // ---- S1-L-11c: the station-tab filters (`NewCraftingUI.cs:78-186`) ----

    /// The first recipe row creating `create` (the tests' stable handles).
    fn row_with_create(create: u16) -> usize {
        RECIPES
            .iter()
            .position(|r| r.create.0 == create)
            .unwrap_or_else(|| panic!("no recipe creates {create}"))
    }

    /// The `Adjacent` the craft path reads: `nearby` lists the station tile
    /// kinds standing in reach (`Player.AdjTiles`).
    fn test_adj(nearby: &[u16]) -> Adjacent {
        Adjacent {
            tiles: nearby.to_vec(),
            water: false,
            honey: false,
            lava: false,
            alchemy_table: false,
        }
    }

    #[test]
    fn the_station_click_filters_the_available_list() {
        // `CraftStationRecipeFilter.Accepts` (`NewCraftingUI.cs:159-170`) via
        // `Recipe.UpdateRecipeList`'s first gate (`Recipe.cs:252`): with the
        // filter up, only the accepted station's rows stay. The accept set
        // is the clicked tile plus its `TileCountsAs` equivalents
        // (`:145-157`; 17 -> 215), so the furnace rows (station 17 =
        // `TileID.Furnaces`, not the iron anvil 16) keep their slot under the
        // 17 click and drop under the 96 click (`TileID.CookingPots`).
        let mut inv = [crate::item::EMPTY_SLOT; INV];
        inv[0] = ItemSlot { kind: 170, count: 10, ..crate::item::EMPTY_SLOT };
        inv[1] = ItemSlot { kind: 68, count: 8, ..crate::item::EMPTY_SLOT };
        let zones = Zones::default();
        // Both stations stand in reach, so the plain list holds both rows and
        // ONLY the filter can drop the other one (c5047).
        let both = test_adj(&[17, 96]);
        let plain = available(&inv, &empty_equip(), &[], &no_banks(), &[], &both, &zones, None, None);
        let furnace_row = row_with_create(2243);
        let lasagna_row = row_with_create(5092);
        assert!(plain.contains(&furnace_row) && plain.contains(&lasagna_row));
        // Clicking the furnace (17): the player stands at both stations
        // (`this.AdjTiles()`, `Player.cs:35998`); the 17 row stays, the 96
        // row drops, and the same adjacency without the filter keeps it.
        let f17 = CraftingFilter::Station { tile: 17, style: 0 };
        let av17 = available(&inv, &empty_equip(), &[], &no_banks(), &[], &both, &zones, Some(&f17), None);
        assert!(av17.contains(&furnace_row), "the 17 row survives its own click");
        assert!(!av17.contains(&lasagna_row), "the 96 row drops under the 17 click");
        for &i in &av17 {
            let stations = RECIPES[i].stations;
            // The hand rows pass both filters (`DoesNotNeedTileOrLiquid`).
            assert!(stations.is_empty() || station_accepts(17, stations[0]), "row {i}");
        }
        // Clicking the 96 station mirrors it.
        let f96 = CraftingFilter::Station { tile: 96, style: 0 };
        let av96 = available(&inv, &empty_equip(), &[], &no_banks(), &[], &both, &zones, Some(&f96), None);
        assert!(av96.contains(&lasagna_row));
        assert!(!av96.contains(&furnace_row));
    }

    #[test]
    fn the_water_source_click_filters_the_liquid_recipes() {
        // `WaterSourceRecipeFilter.Accepts` (`NewCraftingUI.cs:180-187`):
        // `if (!recipe.DoesNotNeedTileOrLiquid) return recipe.needWater;
        // return true;` - the `needWater` rows AND the hand recipes (no
        // station, no liquid) survive the filter. The environment gate still
        // demands the adjacency the C# `PlayerMeetsEnvironmentConditions`
        // reads (the clicked sink IS the water source, `adjWater = true`).
        let mut inv = [crate::item::EMPTY_SLOT; INV];
        // Bottled Water (126 <- 1 Bottle 31, `need_water: true`) plus a hand
        // row's ingredients (Torch 8 <- 1 Gel 23 + 1 Wood 9, no station and
        // no liquid: `DoesNotNeedTileOrLiquid`, c0588), plus a station row's
        // ingredient (Glass Bowl 2243 <- 1 Guide 170 at the furnace 17) that
        // only the filter can drop (c5047).
        inv[0] = ItemSlot { kind: 31, count: 10, ..crate::item::EMPTY_SLOT };
        inv[1] = ItemSlot { kind: 23, count: 10, ..crate::item::EMPTY_SLOT };
        inv[2] = ItemSlot { kind: 9, count: 10, ..crate::item::EMPTY_SLOT };
        inv[3] = ItemSlot { kind: 170, count: 10, ..crate::item::EMPTY_SLOT };
        let mut adj = test_adj(&[17]);
        adj.water = true;
        let zones = Zones::default();
        let f = CraftingFilter::WaterSource { tile: 172, style: 0 };
        let av = available(&inv, &empty_equip(), &[], &no_banks(), &[], &adj, &zones, Some(&f), None);
        assert!(!av.is_empty(), "the water recipes exist");
        let water_row = row_with_create(126);
        let hand_row = row_with_create(8);
        let furnace_row = row_with_create(2243);
        assert!(av.contains(&water_row), "the needWater row survives");
        assert!(av.contains(&hand_row), "a DoesNotNeedTileOrLiquid hand row survives");
        // The furnace row's environment and ingredients are met here (17 in
        // reach, item 170 stocked): the no-filter control keeps it, so its
        // absence from `av` is the water filter's `Accepts` alone (c5047).
        let control = available(&inv, &empty_equip(), &[], &no_banks(), &[], &adj, &zones, None, None);
        assert!(control.contains(&furnace_row), "control: the 17 row is craftable here");
        assert!(!av.contains(&furnace_row), "the water filter drops the station-17 row");
        for &i in &av {
            let r = &RECIPES[i];
            let hand = r.stations.is_empty() && !r.need_water && !r.need_honey && !r.need_lava;
            assert!(r.need_water || hand, "row {i}: needWater rows or hand recipes only");
        }
        // Without the water adjacency the water rows fail the environment
        // gate (`PlayerMeetsEnvironmentConditions`, `Recipe.cs:252`); the
        // hand rows stay (the torch needs no water).
        let adj_off = test_adj(&[]);
        let av_dry = available(&inv, &empty_equip(), &[], &no_banks(), &[], &adj_off, &zones, Some(&f), None);
        assert!(!av_dry.contains(&water_row), "no water adjacency - the water row drops");
        assert!(av_dry.contains(&hand_row), "the hand row needs no water");
        for &i in &av_dry {
            let r = &RECIPES[i];
            let hand = r.stations.is_empty() && !r.need_water && !r.need_honey && !r.need_lava;
            assert!(hand, "the dry list holds only hand rows, row {i}");
        }
    }

    #[test]
    fn the_guide_item_replaces_the_available_list() {
        // `Recipe.UpdateRecipeList`'s branch (`Recipe.cs:235-241`) +
        // `CollectGuideRecipes` (`Recipe.cs:441-466`): with a non-air guide
        // item up, the list is exactly the recipes naming it - no
        // environment or ingredient gate, and the groups match their members.
        let inv = [crate::item::EMPTY_SLOT; INV];
        let adj = test_adj(&[]);
        let zones = Zones::default();
        let guided = available(&inv, &empty_equip(), &[], &no_banks(), &[], &adj, &zones, None, Some(170));
        let furnace_row = row_with_create(2243);
        assert!(guided.contains(&furnace_row), "the 170 row names the guide item");
        assert!(guided
            .iter()
            .all(|&i| RECIPES[i].required.iter().any(|q| q.matches(170))),
            "every row names the guide item");
        // An AIR guide item (`Some(0)`, c0589) fails `!Main.guideItem.IsAir`
        // (`Recipe.cs:235`) and takes the NORMAL branch: with a non-empty
        // inventory the list is the ordinary available list. The C#'s "0 rows"
        // arm is `NewCraftingUI.GetNumRecipes` (`NewCraftingUI.cs:254-262`),
        // which only truncates what `UpdateContents` iterates (display).
        let stocked = inv_with(&[(23, 5), (9, 5)]);
        let torch_row = row_with_create(8);
        let normal = available(&stocked, &empty_equip(), &[], &no_banks(), &[], &adj, &zones, None, None);
        assert!(normal.contains(&torch_row), "the fixture craft is available");
        let air = available(&stocked, &empty_equip(), &[], &no_banks(), &[], &adj, &zones, None, Some(0));
        assert_eq!(air, normal, "an air guide item falls through to the normal list");
        assert!(!air.is_empty(), "the normal list is non-empty for this fixture");
        // `GetNumRecipes` (`NewCraftingUI.cs:256-260`): the InGuideCraftMenu &&
        // guideItem.IsAir arm answers 0 rows for display only.
        assert_eq!(num_recipes_to_display(air.len(), true, true), 0);
        assert_eq!(num_recipes_to_display(air.len(), true, false), air.len());
        assert_eq!(num_recipes_to_display(air.len(), false, true), air.len());
    }

    #[test]
    fn the_station_click_resolution_follows_the_c_sharp_sets() {
        // `Player.GetCraftingFilterForTile` (`Player.cs:33623-33643`): the
        // recipes-use tiles get the station filter, the
        // `CountsAsWaterForCrafting` pair gets the water filter, the
        // `DoesNotOpenCraftingMenuOnInteract` pair (215 excluded by the
        // ordering, 207) opens nothing, and a non-station tile opens
        // nothing. The tile style (`MapHelper.GetTileBaseOption`,
        // `:33633`/`:33639`) rides the filter and its equality.
        assert_eq!(
            get_crafting_filter_for_tile(17, 0),
            Some(CraftingFilter::Station { tile: 17, style: 0 })
        );
        assert_eq!(
            get_crafting_filter_for_tile(17, 1),
            Some(CraftingFilter::Station { tile: 17, style: 1 }),
            "the clicked tile's style stays in the filter"
        );
        assert_ne!(
            CraftingFilter::Station { tile: 17, style: 0 },
            CraftingFilter::Station { tile: 17, style: 1 },
            "`Matches` (`NewCraftingUI.cs:124-131`) compares tileStyle too"
        );
        assert_eq!(
            get_crafting_filter_for_tile(172, 0),
            Some(CraftingFilter::WaterSource { tile: 172, style: 0 })
        );
        assert_eq!(get_crafting_filter_for_tile(207, 0), None, "the fountain is excluded");
        assert_eq!(get_crafting_filter_for_tile(5, 0), None, "a tree is not a station");
    }

    /// c0583 - the tile-style source for `TileBasedRecipeFilter`:
    /// `Player.GetCraftingFilterForTile` (`Player.cs:33623-33643`) computes
    /// `baseOption` with `MapHelper.GetTileBaseOption` (`MapHelper.cs:2085-3029`),
    /// whose station splits are: tile 26/695 `frameX >= 54` -> 1
    /// (`MapHelper.cs:2379-2389`), tile 133 `frameX >= 52` -> 1
    /// (`:2456-2465`), tile 134 `frameX >= 28` -> 1 (`:2466-2475`). The port's
    /// style source is `tr_core::map::get_tile_base_option`, threaded into
    /// `CraftingFilter.style` (`crafting_filter_tail`) and its title
    /// (`ui/crafting.rs::title_text_for`).
    #[test]
    fn c0583_the_tile_style_source_splits_the_csharp_stations() {
        let w = World::new("t".into(), 20, 20);
        let style = |kind: u16, frame_x: i16| {
            let tile = tr_core::tile::Tile {
                kind,
                frame_x,
                ..Default::default()
            };
            tr_core::map::get_tile_base_option(5, 5, kind, &tile, &w)
        };
        // Tile 26 / 695: `frameX >= 54`.
        assert_eq!(style(26, 0), 0);
        assert_eq!(style(26, 53), 0);
        assert_eq!(style(26, 54), 1);
        assert_eq!(style(695, 54), 1);
        // Tile 133: `frameX < 52` -> 0, else 1.
        assert_eq!(style(133, 51), 0);
        assert_eq!(style(133, 52), 1);
        // Tile 134: `frameX < 28` -> 0, else 1.
        assert_eq!(style(134, 27), 0);
        assert_eq!(style(134, 28), 1);
    }

    /// The 50-slot inventory with `count` of `kind` in the first slot.
    fn full_inventory_with(kind: u16, count: u32) -> [ItemSlot; INV] {
        let mut inv = [crate::item::EMPTY_SLOT; INV];
        inv[0] = ItemSlot {
            kind,
            count,
            ..crate::item::EMPTY_SLOT
        };
        inv
    }

    // --- S1-P-i46: the craft USE machinery census fixes -------------------
    // (recipe availability / ingredient consume / the nearby-chest scan).
    // Each witness pins one verbatim C# behaviour the census found wrong.

    /// WRONG A — `GetChestsInRangeOf` walks `Main.chest[]` (`NearbyChests.cs:18-30`)
    /// with no tile-kind or active test: every non-null chest record whose
    /// anchor centre `(x * 16 + 16, y * 16 + 16)` is within the 600-px range
    /// answers. `TileID.Sets.BasicChest` = {21 Containers, 467 Containers2}
    /// (`ID/TileID.cs:315`) plus 88 `Dressers` (`:613`) are only the usual
    /// anchors; a record on any other tile (341 `LivingDemonFire`,
    /// `TileID.cs:1119`) or on a dead tile is still reachable.
    #[test]
    fn the_nearby_scan_is_driven_by_the_chest_records() {
        let mut w = World::new("t".into(), 120, 120);
        let mut p = Player::spawn(&w);
        p.x = 40.0 * 16.0;
        p.y = 40.0 * 16.0;
        // A Containers2 (467) chest tile, a Dressers (88) tile and a
        // LivingDemonFire (341) tile in reach, each with a chest record —
        // the record is the authority, regardless of the tile kind.
        for (x, kind) in [(45i32, 467u16), (46, 88), (47, 341)] {
            let i = w.index(x, 45);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let chests = vec![
            WorldChest {
                tile: (45, 45),
                slots: vec![chest_slot(9, 20)],
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            WorldChest {
                tile: (46, 45),
                slots: vec![chest_slot(9, 20)],
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            WorldChest {
                tile: (47, 45),
                slots: vec![chest_slot(9, 20)],
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            // A record whose tile is no longer active (dead tile) is still
            // in `Main.chest[]` in the C# and answers the range walk.
            WorldChest {
                tile: (60, 60),
                slots: vec![chest_slot(9, 20)],
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
        ];
        let found = chests_in_range(&w, &p, &chests, true, false);
        assert_eq!(
            found,
            vec![0, 1, 2, 3],
            "every chest record in range answers, whatever its tile kind or liveness"
        );
        assert_eq!(chests[found[2] as usize].tile, (47, 45));
        assert_eq!(chests[found[3] as usize].tile, (60, 60));
    }

    /// WRONG B — the ingredient drain is one flat slot-order pass matching
    /// `RequiredItemEntry.Matches` (`ConsumeItemsFrom`,
    /// `CraftingRequests.cs:258-290`), NOT a per-member walk. When member[1]
    /// (Ebonwood 619) sits in an EARLIER slot than member[0] (Wood 9), the
    /// C# drains the earlier slot first; the former per-member walk drained all
    /// of member[0] (Wood) before touching member[1], emptying the wrong slots.
    #[test]
    fn the_group_drain_walks_slots_in_index_order_not_members() {
        // The torch (8): 1 Gel + 1 of any wood (`Recipe.cs:610-615`, the Wood
        // group). Stock: slot1 Ebonwood x5 (member[1]) FIRST, slot2 Wood x5
        // (member[0]) SECOND. Craft two torches -> need 2 wood.
        let mut inv = [crate::item::EMPTY_SLOT; INV];
        inv[0] = chest_slot(23, 2); // Gel
        inv[1] = chest_slot(619, 5); // Ebonwood (member[1]) FIRST
        inv[2] = chest_slot(9, 5); // Wood (member[0]) SECOND
        let mut equip = empty_equip();
        let mut chests: Vec<WorldChest> = Vec::new();
        let mut rng = UnifiedRandom::new(1);
        let mut prefix_rng = UnifiedRandom::new(2);
        let made = try_craft_qty(
            &mut inv,
            &mut equip,
            &mut chests,
            &mut no_banks(),
            &[],
            recipe_by_create(8),
            &dry_adj(),
            &Zones::default(),
            &Gates::default(),
            &mut rng,
            &mut prefix_rng,
            2,
        );
        assert_eq!(made.len(), 2);
        // Slot-order: slot1 Ebonwood drains 2 (leaves 3), slot2 Wood untouched.
        assert_eq!(count_kind(&inv, 619), 3, "the FIRST slot (Ebonwood) drained");
        assert_eq!(count_kind(&inv, 9), 5, "the later Wood slot untouched");
        // The per-member walk would have drained Wood (member[0]) first,
        // leaving Ebonwood x5 + Wood x3 — the opposite.
    }

    /// WRONG C — the nearby scan drops the locked / in-use chest
    /// (`Recipe.cs:397` `!item2.chest.IsLockedOrInUse()`). A locked chest
    /// (the golden-key frame band, `Chest.IsLocked` `Chest.cs:307`) contributes
    /// nothing even when in range.
    #[test]
    fn the_nearby_scan_drops_a_locked_chest() {
        let mut w = World::new("t".into(), 120, 120);
        let mut p = Player::spawn(&w);
        p.x = 40.0 * 16.0;
        p.y = 40.0 * 16.0;
        // Two chest tiles in reach: (45,45) unlocked, (47,45) locked (the
        // frameX 72..106 golden-lock band, `Chest.cs:307`).
        for x in [45i32, 47] {
            let i = w.index(x, 45);
            w.tiles[i].kind = 21;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let li = w.index(47, 45);
        w.tiles[li].frame_x = 72; // locked
        let chests = vec![
            WorldChest {
                tile: (45, 45),
                slots: vec![chest_slot(9, 20)],
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
            WorldChest {
                tile: (47, 45),
                slots: vec![chest_slot(9, 20)],
                name: String::new(),
                max_items: DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            },
        ];
        let found = chests_in_range(&w, &p, &chests, true, false);
        assert_eq!(found.len(), 1, "the locked chest is excluded");
        assert_eq!(chests[found[0] as usize].tile, (45, 45));
    }

    /// WRONG D — the ingredient collection/consumption spans the **58 carry
    /// slots** (`CollectItems(player.inventory, 58)`, `Recipe.cs:369`;
    /// `ConsumeItemsFrom(Main.LocalPlayer.inventory, 58, …)`,
    /// `CraftingRequests.cs:227`): the 50-slot grid PLUS the four coin and four
    /// ammo slots. The coin-conversion rows (`Recipe.cs:15121-15147`, e.g.
    /// 100 CopperCoin -> 1 SilverCoin) need coins that live in the dedicated
    /// coin slots, which the former 50-slot-only craft never saw.
    #[test]
    fn the_coin_conversion_crafts_from_the_coin_slots() {
        // 100 CopperCoin (71) -> 1 SilverCoin (72), by hand (`Recipe.cs:15126-15129`).
        let silver = recipe_by_create(72);
        assert_eq!(silver.required[0].item, 71);
        assert_eq!(silver.required[0].stack, 100);
        assert!(silver.stations.is_empty(), "by hand");
        // The grid is empty; 100 copper sits in the FIRST coin slot.
        let inv = [crate::item::EMPTY_SLOT; INV];
        let mut equip = empty_equip();
        equip.coins[0] = chest_slot(71, 100);
        let adj = dry_adj();
        let zones = Zones::default();
        assert!(
            can_craft(&inv, &equip, &[], &no_banks(), &[], silver, &adj, &zones),
            "the coin slot counts toward the recipe"
        );
        // And the craft drains the coin slot.
        let mut inv = inv;
        let mut chests: Vec<WorldChest> = Vec::new();
        let mut rng = UnifiedRandom::new(1);
        let mut prefix_rng = UnifiedRandom::new(2);
        let made = try_craft(
            &mut inv,
            &mut equip,
            &mut chests,
            &mut no_banks(),
            &[],
            silver,
            &adj,
            &zones,
            &Gates::default(),
            &mut rng,
            &mut prefix_rng,
        );
        assert_eq!(made, Some(CreatedItem { kind: 72, count: 1, prefix: 0 }));
        assert_eq!(equip.coins[0].count, 0, "the copper drained from the coin slot");
        // With the copper ONLY in the grid the craft still works (the grid is
        // part of the 58); with it nowhere the recipe is unavailable.
        let equip2 = empty_equip();
        let inv2 = inv_with(&[(71, 100)]);
        assert!(can_craft(&inv2, &equip2, &[], &no_banks(), &[], silver, &adj, &zones));
        let inv3 = [crate::item::EMPTY_SLOT; INV];
        assert!(!can_craft(&inv3, &equip2, &[], &no_banks(), &[], silver, &adj, &zones));
    }

    // ---- S1-L-11g: the freeze guards (`ROADMAP` row S1-L-11g) ----
    // The verified parts stay frozen: `Recipe`/`Requirement`/`GROUPS`
    // (34/34 groups, order = id), the group-expansion rule, `TileCountsAs`
    // (9 pairs), the environment flags, the consume order and the alchemy
    // 1/3 discount. Each guard pins the port against the C# call sites so a
    // later edit that drifts any of them fails here, not in play.

    #[test]
    fn s1_l_11g_the_group_table_is_frozen_verbatim() {
        // `Recipe.SetupRecipeGroups` (`Recipe.cs:499-533`): all 34 groups in
        // registration order — the id IS the order (`Register`'s
        // `nextRecipeGroupIndex++`), the icon is `Items[0]`
        // (`GetPlaceholderItemType`), the members are the ctor's variadic
        // `Items`. The spot checks in
        // `the_group_table_is_the_setuprecipegroups_order` stay; this pins
        // EVERY row so no member list can drift unnoticed.
        let want: &[(&str, &[u16])] = &[
            ("Birds", &[2015, 2016, 2017]),
            ("Scorpions", &[2157, 2156]),
            ("Squirrels", &[2018, 3563]),
            ("Bugs", &[3194, 3192, 3193]),
            ("Ducks", &[2123, 2122]),
            (
                "Butterflies",
                &[1998, 2001, 1994, 1995, 1996, 1999, 1997, 2000],
            ),
            ("Fireflies", &[1992, 2004]),
            ("Snails", &[2006, 2007]),
            ("Dragonflies", &[4334, 4335, 4336, 4338, 4339, 4337]),
            ("Turtles", &[4464, 4465]),
            ("Macaws", &[5212, 5300]),
            ("Cockatiels", &[5312, 5313]),
            ("CloudBalloons", &[399, 1250]),
            ("BlizzardBalloons", &[1163, 1251]),
            ("SandstormBalloons", &[983, 1252]),
            ("CritterGuides", &[4767, 5453]),
            ("NatureGuides", &[5309, 5454]),
            ("Seashells", &[2625, 2626]),
            (
                "Fruit",
                &[
                    4009, 4282, 4283, 4284, 4285, 4286, 4287, 4288, 4289, 4290, 4291, 4292,
                    4293, 4294, 4295, 4296, 4297, 5277, 5278,
                ],
            ),
            ("Balloons", &[3738, 3736, 3737]),
            ("CobaltBar", &[381, 1184]),
            ("MythrilBar", &[382, 1191]),
            ("AdamantiteBar", &[391, 1198]),
            (
                "GemCritter",
                &[
                    4838, 4844, 4843, 4841, 4842, 4840, 4839, 4831, 4837, 4836, 4834, 4835,
                    4833, 4832,
                ],
            ),
            ("MagicMirror", &[50, 3199]),
            ("Wood", &[9, 619, 620, 621, 911, 1729, 2504, 2503, 5215]),
            ("Stone", &[3, 61, 836, 409]),
            ("Sand", &[169, 408, 1246, 370, 3272, 3338, 3274, 3275]),
            ("IronBar", &[22, 704]),
            ("SilverBar", &[21, 705]),
            ("GoldBar", &[19, 706]),
            ("Fragment", &[3458, 3456, 3457, 3459]),
            ("PressurePlate", &[542, 852, 543, 541, 1151, 529, 853, 4261]),
            ("Jellyfish", &[2436, 2437, 2438]),
        ];
        assert_eq!(GROUPS.len(), 34, "34/34 groups");
        assert_eq!(want.len(), GROUPS.len());
        for (i, (name, members)) in want.iter().enumerate() {
            let g = &GROUPS[i];
            assert_eq!(g.id, i as u16, "group {i}: registration order = id");
            assert_eq!(g.name, *name, "group {i} name");
            assert_eq!(g.members, *members, "group {i} ({name}) members");
            assert_eq!(g.icon, members[0], "group {i}: icon = Items[0]");
        }
    }

    #[test]
    fn s1_l_11g_tile_counts_as_is_the_nine_setup_pairs() {
        // `Recipe.SetupTileInheritance` (`Recipe.cs:559-571`): exactly nine
        // `AddTileCountsAs` calls, in this order — standing near `tile` also
        // satisfies a `countsAs` station requirement. The walk test
        // (`station_inheritance_walks_the_counts_as_chain`) pins the
        // recursion; this pins the TABLE itself (no pair added/dropped).
        let want: &[(u16, u16)] = &[
            (96, 215),
            (17, 215),
            (302, 17),
            (77, 17),
            (133, 77),
            (134, 16),
            (355, 13),
            (699, 13),
            (304, 86),
        ];
        assert_eq!(TILE_COUNTS_AS, want, "the nine SetupTileInheritance pairs");
        // Every pair satisfies its requirement through the chain walk.
        for &(tile, counts_as) in TILE_COUNTS_AS {
            assert!(
                satisfies_station(counts_as, tile),
                "near {tile} satisfies the {counts_as} requirement"
            );
        }
        // The direction is one-way: the parent does not satisfy the child.
        assert!(!satisfies_station(96, 215));
        // The three-hop walk 133 -> 77 -> 17 -> 215 stays reachable.
        assert!(satisfies_station(215, 133));
        // `TileID.Sets.CountsAsWaterForCrafting` (`ID/TileID.cs:281`): the sink
        // (172) and the water fountain (207) — the water-filter pair.
        assert_eq!(COUNTS_AS_WATER, [172, 207]);
    }

    #[test]
    fn s1_l_11g_requirement_matches_is_the_csharp_branch() {
        // `RequiredItemEntry.Matches` (`Recipe.cs:36-43`): a plain entry is
        // item equality ONLY; a group entry is `RecipeGroup.Contains` — the
        // membership test, independent of the authored item id.
        let plain = Requirement::item(22, 15);
        assert_eq!(plain.group, NO_GROUP);
        assert!(plain.matches(22));
        assert!(!plain.matches(704), "the plain bar row does not accept Lead");
        assert!(!plain.matches(21));
        let wood = Requirement::group(9, RecipeGroups::WOOD, 10);
        assert!(wood.matches(9));
        assert!(wood.matches(5215), "the LAST member (AshWood) matches");
        assert!(!wood.matches(22), "a non-member never matches");
        // The group branch reads membership only — the authored item id is
        // not consulted (the C# stores the group, not an item, in the entry).
        let odd = Requirement { item: 999, stack: 1, group: RecipeGroups::WOOD };
        assert!(odd.matches(9), "membership, not the authored id");
        assert!(!odd.matches(999), "the authored id is not a member");
        // The sentinel and the lookup boundary: ids 0..33 exist, 34 does not.
        assert_eq!(NO_GROUP, u16::MAX);
        assert!(group(33).is_some());
        assert!(group(34).is_none());
    }

    #[test]
    fn s1_l_11g_the_group_expansion_crafts_from_any_member() {
        // `CreateRequiredItemQuickLookups` (`Recipe.cs:15162-15191`) expands
        // an authored item into a group's whole member set ONLY for groups the
        // recipe registered through `RequireGroup` (`acceptedGroups`,
        // `Recipe.cs:143-153`): the torch's wood entry carries the Wood group,
        // so ANY member crafts it; an item that merely belongs to a
        // `RecipeGroup` stays plain unless registered — the iron helm's bar
        // row has no `RequireGroup(IronBar)`, so it keeps item equality.
        let torch = recipe_by_create(8);
        assert_eq!(torch.required.len(), 2);
        assert_eq!(torch.required[0].item, 23, "gel first");
        assert_eq!(
            torch.required[1].group,
            RecipeGroups::WOOD,
            "the wood entry is group-expanded"
        );
        // Boreal Wood (2503) is the second-to-last member — the craft works
        // with no plain Wood (9) in stock at all.
        let inv = inv_with(&[(23, 1), (2503, 1)]);
        assert!(
            can_craft(&inv, &empty_equip(), &[], &no_banks(), &[], torch, &dry_adj(), &Zones::default()),
            "any Wood-group member satisfies the expanded entry"
        );
        // The iron helm's bar entry is NOT group-based in the C# source
        // (`test_dw_1_1` pins item 22): Lead (704) does not substitute.
        let helm = recipe_by_create(90);
        assert_eq!(helm.required.len(), 1);
        assert_eq!(helm.required[0].group, NO_GROUP, "the plain bar row");
        let adj = test_adj(helm.stations);
        let lead = inv_with(&[(704, 15)]);
        assert!(
            !can_craft(&lead, &empty_equip(), &[], &no_banks(), &[], helm, &adj, &Zones::default()),
            "the plain row does not expand to the bar group"
        );
        let iron = inv_with(&[(22, 15)]);
        assert!(can_craft(&iron, &empty_equip(), &[], &no_banks(), &[], helm, &adj, &Zones::default()));
    }

    #[test]
    fn s1_l_11g_environment_flags_gate_independently() {
        // `PlayerMeetsEnvironmentConditions` (`Recipe.cs:322-358`): each
        // `need*` flag is an independent AND term — its own source satisfies
        // it, no other source does, and unset flags never gate. Synthetic
        // rows off `BASE` freeze the semantics without riding the generated
        // table (the real-row coverage stays in
        // `the_environment_gates_the_liquid_and_biome_recipes`).
        let zones = Zones::default();
        let adj = dry_adj();
        let plain = Recipe { ..BASE };
        assert!(meets_environment(&plain, &adj, &zones), "no flags - no gates");
        // (flag, the adjacency/zone source that satisfies it)
        let water = Recipe { need_water: true, ..BASE };
        assert!(!meets_environment(&water, &adj, &zones));
        let mut wet = dry_adj();
        wet.water = true;
        assert!(meets_environment(&water, &wet, &zones));
        let mut honeyed = dry_adj();
        honeyed.honey = true;
        assert!(!meets_environment(&water, &honeyed, &zones), "honey is not water");
        let honey = Recipe { need_honey: true, ..BASE };
        assert!(!meets_environment(&honey, &adj, &zones));
        assert!(meets_environment(&honey, &honeyed, &zones));
        assert!(!meets_environment(&honey, &wet, &zones), "water is not honey");
        let lava = Recipe { need_lava: true, ..BASE };
        let mut lavaed = dry_adj();
        lavaed.lava = true;
        assert!(!meets_environment(&lava, &adj, &zones));
        assert!(meets_environment(&lava, &lavaed, &zones));
        assert!(!meets_environment(&lava, &wet, &zones));
        let snow = Recipe { need_snow: true, ..BASE };
        let snowy = Zones { snow: true, graveyard: false };
        assert!(!meets_environment(&snow, &adj, &zones));
        assert!(meets_environment(&snow, &adj, &snowy));
        let graveyard = Recipe { need_graveyard: true, ..BASE };
        let grim = Zones { snow: false, graveyard: true };
        assert!(!meets_environment(&graveyard, &adj, &zones));
        assert!(meets_environment(&graveyard, &adj, &grim));
        assert!(!meets_environment(&graveyard, &adj, &snowy), "snow is not graveyard");
        // Two flags AND together: both sources or nothing.
        let both = Recipe { need_water: true, need_snow: true, ..BASE };
        assert!(!meets_environment(&both, &wet, &zones));
        assert!(!meets_environment(&both, &adj, &snowy));
        assert!(meets_environment(&both, &wet, &snowy));
        // The station term rides the `TileCountsAs` walk: near 17 satisfies
        // a 215 requirement, an empty adjacency does not.
        let station = Recipe { stations: &[215], ..BASE };
        assert!(!meets_environment(&station, &adj, &zones));
        assert!(meets_environment(&station, &test_adj(&[17]), &zones));
    }

    #[test]
    fn s1_l_11g_the_consume_order_is_grid_coins_ammo_then_chests() {
        // `CraftingRequests.Consume` (`CraftingRequests.cs:227`):
        // `ConsumeItemsFrom(Main.LocalPlayer.inventory, 58, …)` — the 50-slot
        // grid, then the four coin and four ammo slots in array order — then
        // the chest passes in `Recipe._recipeChests` order (`:218-254`). One
        // flat `Matches` pass, partial decrement else clear-to-air
        // (`:262-290`). A synthetic 12-wood row drains 2 grid + 3 coins +
        // 4 ammo + 3 of the FIRST chest's 5; the second chest stays intact.
        static REQ: [Requirement; 1] = [Requirement::item(9, 12)];
        let recipe = Recipe { create: (9, 1), required: &REQ, ..BASE };
        let stock = || {
            let mut inv = [crate::item::EMPTY_SLOT; INV];
            inv[0] = chest_slot(9, 2);
            let mut equip = empty_equip();
            equip.coins[0] = chest_slot(9, 3);
            equip.ammo[0] = chest_slot(9, 4);
            let chests = vec![
                WorldChest {
                    tile: (33, 33),
                    slots: vec![chest_slot(9, 5)],
                    name: String::new(),
                    max_items: DEFAULT_MAX_ITEMS as usize,
                    ..Default::default()
                },
                WorldChest {
                    tile: (34, 33),
                    slots: vec![chest_slot(9, 6)],
                    name: String::new(),
                    max_items: DEFAULT_MAX_ITEMS as usize,
                    ..Default::default()
                },
            ];
            (inv, equip, chests)
        };
        let adj = dry_adj();
        let zones = Zones::default();
        let (mut inv, mut equip, mut chests) = stock();
        assert!(can_craft(&inv, &equip, &chests, &no_banks(), &[0, 1], &recipe, &adj, &zones));
        let mut rng = UnifiedRandom::new(1);
        let mut prefix_rng = UnifiedRandom::new(2);
        assert_eq!(
            try_craft(
                &mut inv, &mut equip, &mut chests, &mut no_banks(), &[0, 1], &recipe, &adj, &zones,
                &Gates::default(), &mut rng, &mut prefix_rng
            ),
            Some(CreatedItem { kind: 9, count: 1, prefix: 0 })
        );
        assert_eq!(inv[0], crate::item::EMPTY_SLOT, "the grid drained first");
        assert_eq!(equip.coins[0].count, 0, "then the coin slots");
        assert_eq!(equip.ammo[0].count, 0, "then the ammo slots");
        assert_eq!(chests[0].slots, [chest_slot(9, 2)], "the FIRST chest gives the rest");
        assert_eq!(chests[1].slots, [chest_slot(9, 6)], "the second chest untouched");
        // The chest order is the in-range list order (`foreach` over
        // `_recipeChests`): reversed, the SECOND chest drains first.
        let (mut inv, mut equip, mut chests) = stock();
        assert_eq!(
            try_craft(
                &mut inv, &mut equip, &mut chests, &mut no_banks(), &[1, 0], &recipe, &adj, &zones,
                &Gates::default(), &mut rng, &mut prefix_rng
            ),
            Some(CreatedItem { kind: 9, count: 1, prefix: 0 })
        );
        assert_eq!(chests[1].slots, [chest_slot(9, 3)], "the listed-first chest drained");
        assert_eq!(chests[0].slots, [chest_slot(9, 5)], "the listed-second untouched");
        // The partial-decrement shape: a stack bigger than the need keeps
        // its remainder (and its slot), it is not cleared.
        let mut inv = [crate::item::EMPTY_SLOT; INV];
        inv[0] = chest_slot(9, 5);
        let mut equip = empty_equip();
        let mut left = 3u32;
        consume_inv(&mut inv, &mut equip, &REQ[0], &mut left);
        assert_eq!(left, 0);
        assert_eq!(inv[0], chest_slot(9, 2), "partial decrement keeps the slot");
    }

    #[test]
    fn s1_l_11g_the_alchemy_discount_needs_both_flags() {
        // `GetIngredientCraftingDiscount` (`Recipe.cs:214-228`): the 1/3
        // per-unit roll runs ONLY when `this.alchemy && player.alchemyTable`
        // — either flag off means zero discount and ZERO rng draws; a zero
        // stack rolls nothing. The same-seed stream replay stays pinned in
        // `the_craft_rolls_come_from_the_unified_random_stream`.
        let mut ref_rng = UnifiedRandom::new(7);
        let cases = [
            (false, true, 9u32),
            (true, false, 9),
            (false, false, 9),
            (true, true, 0),
        ];
        for (alchemy, table, stack) in cases {
            let mut rng = UnifiedRandom::new(7);
            assert_eq!(
                ingredient_discount(alchemy, table, stack, &mut rng),
                0,
                "alchemy={alchemy} table={table} stack={stack}"
            );
            assert_eq!(rng.peek(), ref_rng.peek(), "no draws consumed");
        }
        // Both flags on: the discount is bounded by the stack and the rolls
        // are exactly `stack` draws of `Next(3) == 0`.
        let mut rng = UnifiedRandom::new(7);
        let mut want = 0u32;
        for _ in 0..9 {
            if ref_rng.next_max(3) == 0 {
                want += 1;
            }
        }
        let got = ingredient_discount(true, true, 9, &mut rng);
        assert_eq!(got, want);
        assert!(got <= 9, "the discount never exceeds the stack");
        assert_eq!(rng.peek(), ref_rng.peek(), "exactly 9 draws");
    }

    // --- W4-f28: the crafting-context tooltip rows -------------------------
    // (`NewCraftingUI.AddTooltipLines` / `GetReasonForRecipeNotAvailable`,
    // `NewCraftingUI.cs:530-549`; `Recipe.PlayerMeetsEnvironmentConditions`'
    // missing-object list form, `Recipe.cs:322-364`). WRITTEN NOT RUN
    // (code-only mode).

    /// The environment list names each failed gate in the C#'s check order
    /// (`Recipe.cs:325-356`): the station's map-legend name first, then
    /// Water/Honey/Lava, then Cold Weather/Ecto Mist, then Torch God's
    /// Favor. `needMechdusa` adds nothing (`:349-352` — no AddMissing).
    #[test]
    fn w4_f28_the_missing_environment_lists_the_gates_in_order() {
        let _g = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // The Glass Bowl 2243 row: one Glass 170 at the Furnace 17.
        let bowl = recipe_by_create(2243);
        assert_eq!(bowl.stations, &[17]);
        let missing = missing_environment(bowl, &dry_adj(), &Zones::default(), &Gates::default(), false);
        assert_eq!(missing, vec![crate::lang::map_object_name_for_tile(17, 0)]);
        // With the furnace adjacent the list empties.
        let mut adj = dry_adj();
        adj.tiles.push(17);
        assert!(missing_environment(bowl, &adj, &Zones::default(), &Gates::default(), false).is_empty());
        // A synthetic multi-gate recipe walks the C#'s order.
        let r = Recipe {
            stations: &[17],
            need_water: true,
            need_honey: true,
            need_lava: true,
            need_snow: true,
            need_graveyard: true,
            need_torch_gods_favor: true,
            need_mechdusa: true,
            ..BASE
        };
        let missing = missing_environment(&r, &dry_adj(), &Zones::default(), &Gates::default(), false);
        assert_eq!(
            missing,
            vec![
                crate::lang::map_object_name_for_tile(17, 0),
                crate::lang::inter(53),
                crate::lang::inter(58),
                crate::lang::inter(56),
                crate::lang::inter(123),
                crate::lang::inter(124),
                crate::lang::inter(125),
            ],
            "the Mechdusa gate adds no name"
        );
        // The Demon Altar 26's style splits by the world evil
        // (`GetRequiredTileStyle`, `Recipe.cs:16738-16749`).
        let altar = Recipe { stations: &[26], ..BASE };
        let corrupt = missing_environment(&altar, &dry_adj(), &Zones::default(), &Gates::default(), false);
        let crimson = missing_environment(&altar, &dry_adj(), &Zones::default(), &Gates::default(), true);
        assert_eq!(corrupt, vec![crate::lang::map_object_name_for_tile(26, 0)]);
        assert_eq!(crimson, vec![crate::lang::map_object_name_for_tile(26, 1)]);
    }

    /// `GetReasonForRecipeNotAvailable` (`NewCraftingUI.cs:530-539`): the
    /// environment list joins behind `Lang.inter[22]`; with no missing
    /// objects the row is `GameUI.NotEnoughMaterials`.
    #[test]
    fn w4_f28_the_reason_picks_the_environment_or_the_materials_row() {
        let _g = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let bowl = recipe_by_create(2243);
        let reason = reason_not_available(bowl, &dry_adj(), &Zones::default(), &Gates::default(), false);
        assert_eq!(
            reason,
            format!("{} {}", crate::lang::inter(22), crate::lang::map_object_name_for_tile(17, 0))
        );
        let mut adj = dry_adj();
        adj.tiles.push(17);
        assert_eq!(
            reason_not_available(bowl, &adj, &Zones::default(), &Gates::default(), false),
            crate::lang::game_ui("NotEnoughMaterials")
        );
    }

    /// `AddTooltipLines` (`NewCraftingUI.cs:541-549`): ONE row in
    /// (255, 140, 160), appended last; the air hover suppresses it.
    #[test]
    fn w4_f28_the_crafting_row_appends_pink_and_skips_air() {
        let mut lines = vec![("name".to_string(), [1.0; 4])];
        add_crafting_tooltip_lines(Some("Not enough materials"), false, &mut lines);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].0, "Not enough materials");
        assert_eq!(lines[1].1, [1.0, 140.0 / 255.0, 160.0 / 255.0, 1.0]);
        // The air hover (`!hoverItem.IsAir`, `:543`) appends nothing.
        let mut lines = vec![("name".to_string(), [1.0; 4])];
        add_crafting_tooltip_lines(Some("Not enough materials"), true, &mut lines);
        assert_eq!(lines.len(), 1);
        // No reason (the recipe is available / no hover) appends nothing.
        add_crafting_tooltip_lines(None, false, &mut lines);
        assert_eq!(lines.len(), 1);
    }

    /// K2-1 — `Recipe.GetAvailableItemCount` (`Recipe.cs:313-320`): the plain
    /// requirement reads its own kind, a group requirement folds every member
    /// (`AddFakeCountsForItemGroups`, `:409-416`), and a missing kind is 0.
    #[test]
    fn available_item_count_reads_plain_and_group_requirements() {
        let mut owned = HashMap::new();
        owned.insert(9u16, 5u32);
        let plain = Requirement {
            item: 9,
            stack: 3,
            group: NO_GROUP,
        };
        assert_eq!(available_item_count(&plain, &owned), 5);
        let missing = Requirement {
            item: 23,
            stack: 1,
            group: NO_GROUP,
        };
        assert_eq!(available_item_count(&missing, &owned), 0);

        // A group requirement folds its members' counts.
        let g = group(RecipeGroups::BIRDS).expect("the BIRDS group");
        let mut group_owned = HashMap::new();
        group_owned.insert(g.members[0], 2u32);
        if g.members.len() > 1 {
            group_owned.insert(g.members[1], 3u32);
        }
        let req = Requirement {
            item: 0,
            stack: 5,
            group: RecipeGroups::BIRDS,
        };
        let expect = 2 + if g.members.len() > 1 { 3 } else { 0 };
        assert_eq!(available_item_count(&req, &group_owned), expect);
    }
}
