//! World chest loot generation — the port of `WorldGen.AddBuriedChest`'s
//! stocking block (`WorldGen.cs:36293-37984`).
//!
//! The seam (S1-A-4): the loot rolls at GENERATION time, exactly the
//! vanilla's inline shape. The placement sites in `tr-core` resolve the
//! anchor's context and band (`tr_core::worldgen::chest_stock`), hand the
//! [`ChestSiteEvent`](tr_core::worldgen::chest_stock::ChestSiteEvent) to the
//! [`ChestStock`] hook the app passes into `generate_with_chest_stock`, and
//! write the rolled rows into `World.chests` — the records that save with
//! the world and become the store at load. Nothing rolls at load: a `.wld`'s
//! store is the file's chests (`LoadChests`, `WorldFile.cs:2723-2805`), a
//! `.trwld`'s store is the file's native records. The draws ride the
//! placing pass's own stream (`WorldGenRand`) — the C#'s `genRand`
//! interleave at the pass granularity (the port's per-pass stream model,
//! ANALYSIS) — and the prefix rolls draw from the same stream
//! (`Item.Prefix`'s `isGeneratingOrLoadingWorld → WorldGen.genRand` arm,
//! `Item.cs:531`).
//!
//! The roll is the whole C# block: the depth band (surface
//! `y < worldSurface+25` / mid `y < rockLayer` / deep
//! `y < maxTilesY-250` / else — with the C#'s own gate quirk that the
//! surface arm needs `(flag | flag6) | flag11`, so a preset-main chest at
//! surface depth falls through to the mid arm), the rows with their
//! verbatim probabilities (`Next(6) == 0` etc), the stack ranges, and the
//! `Prefix(-1)` calls routed through the ported `prefix::roll_prefix`
//! engine. EVERY `num10 > 0` slot-0 write prefixes (`:36648`/`:36929`/
//! `:37224`/`:37583`); the flag9 ladder's `generatedShadowKey`/
//! `generatedRamRune` fairness flags ride the driver's once-per-world
//! state (W4-c33 census). W4-c33d chest-gen-final: flag12 is the
//! style/main test (`:36592`, not the wall-73 probe), the flag7 mushroom
//! arms (`:37069`/`:37393`) land, the style-pottery rows (`:37869-37872`/
//! `:37944-37947`) sit OUTSIDE flag12 (the locked biome chests roll them), and
//! the flag5/flag6 extras carry the C#'s `num10 > 0` gates.
//! Out of scope here (documented in the ROADMAP row): the seed-flavour rows
//! (vampire/errorWorld/rainbow/tenthAnniversary, `SecretSeed`/`Main`
//! statics the port does not generate), the tenth-anniversary/FTW variants
//! of the ported arms (the remix ice/surface weapon swaps are honoured,
//! `:36492-36495`/`:36729`). F369 c0551: the desert/ice getGoodWorld
//! `if (getGoodWorldGen && genRand.Next(num) == 0) num10 = 52;` override
//! (`:36460-36463`/`:36500-36503`, `num = 15` or 45 on a tenth-anniversary
//! world, `:36300-36304`) is gated on `ChestStock`'s `get_good` /
//! `anniversary` flags — production resolves both from the world's seed flags
//! (`FOR_THE_WORTHY` / `TENTH_ANNIVERSARY`) through `ChestSiteEvent`. A7-20 + W5-chest-order: the family mains
//! (desert/ice/hell/style-15) are picked and prefixed BEFORE the band rows,
//! exactly as the C# assigns `num10` before the band dispatch; the caller's
//! preset main takes the same `Prefix(-1)` before the band, and the family
//! extras (surface/mid flag6, deep flag2/3/4, deepest flag8) are drawn
//! before the band's common rows — the C#'s `:36648`/`:36661`/`:37226-37260`
//! order. The visible slot-0 insertion and the extras' SPLICE right after
//! the main/companions happen after the band rows, so the extras land before
//! the band's common rows (B5).

use crate::chest::WorldChest;
use crate::item::{EMPTY_SLOT, ItemSlot};
use crate::prefix;
use tr_core::save::{ChestItem, ChestRecord};
use tr_core::tile::FLAG_ACTIVE;
use tr_core::world::World;

/// `GenVars.hellChestItem` — the underwater-chest 939 override carries the
/// water chests' item; the unused slot keeps the vanilla name.
const UNDERWATER_ITEM: u16 = 939;

/// `WorldGen.AddBuriedChest`'s `flag3` arm's main table (`:36459`): the
/// underground-desert family's slot 0 — the AncientChisel 4056 / SandBoots
/// 4055 / MysticCoilSnake 4262 / MagicConch 4263 shallow row and the
/// ThunderSpear 4061 / ThunderStaff 4062 / CatBast 4276 deep row, the split
/// by `flag20`'s desert-hive depth test (`:36457`).
const DESERT_CHEST_SHALLOW: [u16; 4] = [4056, 4055, 4262, 4263];
const DESERT_CHEST_DEEP: [u16; 3] = [4061, 4062, 4276];
/// The `flag3` arm's depth test's divisor — `(High*3 + Low*4) / 7`
/// (`WorldGen.cs:36457`); the reset pair's `Low = 0` reduces it to
/// `High*3/7`.
const DESERT_DEPTH_DIVISOR: i32 = 7;

/// `Pyramid`'s own chest (`WorldGen.cs:28131-28151`): the double-roll
/// `Next(3)` with the 0 → `Next(3)` re-roll, so the Pharaoh'sMask 848 only
/// on two zeros (1/9) and the SandstorminaBottle 857 / FlyingCarpet 934
/// otherwise (`Main.tenthAnniversaryWorld`'s `0 → 1` rides M5-SEED-1).
const PYRAMID_CHEST: [u16; 3] = [848, 857, 934];
/// The Pharaoh'sRobe 866 — the surface arm's `switch (num10)` `case 848`
/// companion (`WorldGen.cs:36650-36655`), written into slot 1 right after
/// the mask's slot 0 (`Main.tenthAnniversaryWorld & flag11` repeats the
/// pair at `:36683-36687`, pushed as an extra row in `stock_chest`).
const PHARAOHS_ROBE: u16 = 866;

/// `flag2`'s main table (`:36491`): the ice family's seven items.
const ICE_CHEST: [u16; 7] = [670, 724, 950, 1319, 987, 1579, 6153];
/// The remix variant of the SnowballCannon pick (1319 → the IceBow 725,
/// `:36492-36495`) — the two ids the Remix ice arm swaps.
const ICE_CHEST_REMIX: u16 = 1319;
const ICE_CHEST_REMIX_ITEM: u16 = 725;
/// The ice row's 1/20 Extractinator 997 override (`:36496-36499`).
const ICE_EXTRACTINATOR_ODDS: u64 = 20;
const EXTRACTINATOR: u16 = 997;

/// `flag8`'s main: `GenVars.hellChestItem[GenVars.hellChest]` (`:36534`) —
/// the five hell-chest items shuffled once per world at `WorldGen.Reset`
/// (`:11246-11285`, the remix row swaps the FlowerofFire 112 for the
/// UnholyTrident 683).
const HELL_CHEST: [u16; 5] = [274, 220, 112, 218, 3019];
const HELL_CHEST_REMIX: [u16; 5] = [274, 220, 683, 218, 3019];

/// `IslandHouse`'s main table (`WorldGen.cs:80746-80766`): the
/// `GenVars.skyIslandHouseCount` cycle over the ShinyRedBalloon 159 /
/// Starfury 65 / LuckyHorseshoe 158 / CelestialMagnet 2219, with the
/// `> 3 → Next(4)` re-roll on the fifth and later house.
const SKY_ISLAND_CHEST: [u16; 4] = [159, 65, 158, 2219];

/// The `GenVars` bar item tables (`WorldGen.Reset` `:11297-11308`): the
/// classic copper/iron/silver/gold bar ids; the alternate-tier helpers
/// below swap in 703/704/705/706 on the rolled alternate ores.
const BAR_COPPER: u16 = 20;
const BAR_IRON: u16 = 22;
const BAR_SILVER: u16 = 21;
const BAR_GOLD: u16 = 19;

/// One stocked row: item id, stack, and the prefix id the roll picked
/// (0 when the vanilla row carries no `Prefix(-1)`).
struct Row {
    kind: u16,
    count: u32,
    prefix: u16,
}

impl Row {
    fn plain(kind: u16) -> Self {
        Self {
            kind,
            count: 1,
            prefix: 0,
        }
    }

    fn stacked(kind: u16, count: u32) -> Self {
        Self {
            kind,
            count,
            prefix: 0,
        }
    }
}

/// `UnifiedRandom.Next(max)` — `[0, max)` — over the placing pass's own
/// stream (S1-A-4: the C#'s `genRand` draws, the pass-granularity stand-in).
fn next(rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand, max: u64) -> u64 {
    if max == 0 {
        return 0;
    }
    tr_core::worldgen::chest_stock::WorldGenRand::next(rng, max as i32) as u64
}

/// `Next(min, max)` — `[min, max)`.
fn ranged(rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand, min: u64, max: u64) -> u64 {
    min + next(rng, max.saturating_sub(min))
}

/// The band/context types live in `tr_core::worldgen::chest_stock` now
/// (S1-A-4): the placement sites resolve them from the world state and ride
/// the `ChestSiteEvent`.
use tr_core::worldgen::chest_stock::Band;

/// `WorldGen.GetDungeonLootAndChestStyle` (:36216-36264): the 8-row dungeon
/// cycle + the hell override. The counter wrap and the advance are
/// vanilla-exact (`dungeonLootStyle >= 8 → 0` before the switch; the
/// `DungeonUtils.cs:368` advance after a successful place).
struct DungeonCycle {
    style: u8,
}

impl DungeonCycle {
    fn new() -> Self {
        Self { style: 0 }
    }

    /// The `(item, chest_style)` the current row carries (`WorldGen.cs:36218-36263`):
    /// the `remixWorldGen` style-2 → `2623` swap (`:36233-36240`), the
    /// `327`/style-0 row 6 (`:36251-36254`) and the `y < Main.worldSurface +
    /// 50.0` `327`/style-0 override (`:36259-36263`); advances after a
    /// successful place (`DungeonUtils.cs:380-383` — style 0 only).
    fn take(&mut self, y: i32, world_surface: f64, remix: bool) -> Option<(u16, i32)> {
        if self.style >= 8 {
            self.style = 0;
        }
        let mut row = match self.style {
            0 => (155, 2),
            1 => (156, 2),
            // `:36233-36240`: remixWorldGen style 2 is the 2623, not 157.
            2 => (if remix { 2623 } else { 157 }, 2),
            3 => (163, 2),
            4 => (113, 2),
            5 => (3317, 2),
            6 => (327, 0),
            _ => (164, 2),
        };
        // `:36259-36263`: `if ((double)y < Main.worldSurface + 50.0) { itemType = 327; chestStyle = 0; }`.
        if (y as f64) < world_surface + 50.0 {
            row = (327, 0);
        }
        Some(row)
    }

    fn advance(&mut self, placed: bool) {
        if placed {
            self.style += 1;
        }
    }
}

/// The per-chest context the style dispatcher reads — `ChestCtx`, resolved
/// by the placement site (S1-A-4: `tr_core::worldgen::chest_stock`). The
/// alias keeps the stocking arms' spelling.
use tr_core::worldgen::chest_stock::ChestCtx as Context;

/// The `flag3` arm's `flag20` depth test (`:36457`):
/// `num7 > (GenVars.desertHiveHigh*3 + GenVars.desertHiveLow*4) / 7`. The
/// bounds are the hive's Reset `(maxTilesY, 0)` pair narrowed by
/// `UpdateDesertHiveBounds` (`:11015-11024`) and published on the world by
/// the desert pass (B7/F4); only with no hive do they collapse to the old
/// `maxTilesY*3/7`.
fn deep_desert_chest_bounds(high: i32, low: i32, y: i32) -> bool {
    y > (high * 3 + low * 4) / DESERT_DEPTH_DIVISOR
}

/// The no-hive (Reset `High = maxTilesY`, `Low = 0`) shape of the test —
/// the row-content tests build bare worlds and pass the height directly.
#[cfg(test)]
fn deep_desert_chest(height: i32, y: i32) -> bool {
    deep_desert_chest_bounds(height, 0, y)
}

/// `AddBuriedChest`'s getGoodWorld rarity denominator (`:36300-36304`):
/// `int num = 15; if (tenthAnniversaryWorldGen) num *= 3;` — the
/// `genRand.Next(num) == 0 → num10 = 52` roll after each family table pick
/// (`:36460-36463` desert, `:36500-36503` ice; F369 c0551).
const GET_GOOD_DENOMINATOR: u64 = 15;
/// The getGoodWorld override item (`:36462`/`:36502`: `num10 = 52`).
const GET_GOOD_ITEM: u16 = 52;

/// The getGoodWorld override (`:36460-36463`/`:36500-36503`):
/// `if (getGoodWorldGen && genRand.Next(num) == 0) num10 = 52;`. The
/// `Next(num)` draw ALWAYS runs on a getGoodWorld (`num = 15`, tripled on a
/// tenth-anniversary world, `:36300-36304`) and replaces the pick on 0.
/// F369 c0551: the two flags come from `ChestStock` (`get_good` /
/// `anniversary`; production ORs the `ChestSiteEvent` flags resolved from
/// `world.seeds` — `FOR_THE_WORTHY` / `TENTH_ANNIVERSARY`).
fn apply_get_good_override(
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
    item: u16,
    get_good: bool,
    anniversary: bool,
) -> u16 {
    if !get_good {
        return item;
    }
    let num = GET_GOOD_DENOMINATOR * if anniversary { 3 } else { 1 };
    if next(rng, num) == 0 {
        GET_GOOD_ITEM
    } else {
        item
    }
}

/// The `flag3` arm's main pick (`:36459`): `Utils.SelectRandom` over the
/// shallow four, or the deep three when `flag20` holds (`:36457`), then the
/// getGoodWorld override (`:36460-36463`).
fn desert_chest_main(
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
    deep: bool,
    get_good: bool,
    anniversary: bool,
) -> u16 {
    let table: &[u16] = if deep {
        &DESERT_CHEST_DEEP
    } else {
        &DESERT_CHEST_SHALLOW
    };
    let item = table[next(rng, table.len() as u64) as usize];
    apply_get_good_override(rng, item, get_good, anniversary)
}

/// `flag2`'s main pick (`:36480-36504`): the seven-item table, the remix
/// `1319 → 725` swap (`:36492-36495`), then the 1/20 Extractinator override
/// (`:36496-36499`), then the getGoodWorld override (`:36500-36503`), in
/// the C# order.
fn ice_chest_main(
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
    remix: bool,
    get_good: bool,
    anniversary: bool,
) -> u16 {
    let mut item = ICE_CHEST[next(rng, ICE_CHEST.len() as u64) as usize];
    if remix && item == ICE_CHEST_REMIX {
        // `:36492-36495`: in a Remix world the SnowballCannon 1319 becomes
        // the IceBow 725.
        item = ICE_CHEST_REMIX_ITEM;
    }
    if next(rng, ICE_EXTRACTINATOR_ODDS) == 0 {
        item = EXTRACTINATOR;
    }
    apply_get_good_override(rng, item, get_good, anniversary)
}

/// The hell family's main is resolved by the placement core
/// (`buried_chest::add_buried_chest`'s `num10 = GenVars.hellChestItem[GenVars.hellChest]`,
/// `WorldGen.cs:36534`) and rides the event's `main_item`; these tables only
/// identify that resolved pick (F024 c0562 — the port no longer re-shuffles
/// from a fresh `UnifiedRandom(seed)`; the Reset shuffle is `tr-core`'s
/// `hell_chest_shuffle`, `WorldGen.cs:11272-11285`).
fn is_hell_main(item: u16) -> bool {
    HELL_CHEST.contains(&item) || HELL_CHEST_REMIX.contains(&item)
}

/// `flag9` (`WorldGen.cs:36579-36587`): `(kind == 21 && num9 != 0 && IsDungeon)
/// || IsLockedDungeonBiomeChest(chestTileType, num9)` — the locked biome
/// chests set flag9 (and flag10) regardless of the walls.
fn flag9(ctx: &Context, chest_kind: u16, chest_style: i32) -> bool {
    (chest_kind == 21 && chest_style != 0 && ctx.dungeon)
        || locked_biome_chest(chest_kind, chest_style)
}

/// The living-tree family's three flag6 rows (`:36661-36682` surface,
/// `:36948-36970` mid, inside the `num10 > 0` block): the 1/3 5629, the
/// 1/6 4429/4427 pair (ONE `Next(6)`, then `Next(2)`), and the 2/3 5528.
fn draw_living_tree_extras(
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
    out: &mut Vec<Row>,
) {
    if next(rng, 3) == 0 {
        out.push(Row::plain(5629));
    }
    // `:36665-36678`/`:36952-36965`: ONE `Next(6)`, then `Next(2)` → 4429/4427.
    if next(rng, 6) == 0 {
        out.push(Row::plain(if next(rng, 2) == 0 { 4429 } else { 4427 }));
    }
    if next(rng, 3) != 0 {
        out.push(Row::plain(5528));
    }
}

/// `ItemSlot::Prefix(-1)` on a row: the natural roll through the ported
/// engine (the `roll_prefix_splitmix(kind, -1, rng)` — the 1/4 no-prefix gate, the
/// ReducedNaturalChance arm, the rejection retry). The prefix lands on the
/// row's id; the id kinds outside the ported engine roll 0 (no prefix) with
/// **no stream draws** (the `CanHavePrefixes` early return).
fn roll_prefix_on(rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand, row: &mut Row) {
    row.prefix = prefix::roll_prefix(row.kind, -1, rng);
}

/// The surface band's weapon row (`:36689-36755`): the `Next(11)` weapon
/// pick — 280 Spear/281 Blowgun/284 Flintlock/285 Musket/953 Pistol/946
/// WoodenShortsword/3068/3069 (517 when Remix)/3084/4341/6165 — each
/// with the natural prefix.
fn surface_weapon(rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand, remix: bool) -> Row {
    let num15 = next(rng, 11);
    let mut row = match num15 {
        0 => Row::plain(280),
        1 => Row::plain(281),
        2 => Row::plain(284),
        3 => Row::plain(285),
        4 => Row::plain(953),
        5 => Row::plain(946),
        6 => Row::plain(3068),
        7 => Row::plain(if remix { 517 } else { 3069 }),
        8 => Row::plain(3084),
        9 => Row::plain(4341),
        _ => Row::plain(6165),
    };
    roll_prefix_on(rng, &mut row);
    row
}

/// The mid band's weapon row (the `Next(6)` pick `:36996-37022`: the
/// Shadow/Suspecting/Sergeant/Mr/General/Legend — 49/50/53/54/5011/975)
/// and the deepest band's (the `Next(4)` pick `:37609-37630`: 49/50/53/54).
/// The pick is drawn here; the deep band's ladder draws its own `Next(7)`
/// FIRST (`:37297`) and routes case 0-5 through [`deep_weapon_pick`].
fn deep_weapon(rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand, deepest: bool) -> Row {
    let pick = if deepest {
        next(rng, 4)
    } else {
        next(rng, 6)
    };
    deep_weapon_pick(rng, pick)
}

/// The weapon row for an ALREADY-DRAWN pick (`:37320-37349`): the item
/// plus its ONE natural prefix (W4-c33 census: the old deep ladder rolled
/// the prefix twice — once inside the pick helper, once at the call site).
fn deep_weapon_pick(rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand, pick: u64) -> Row {
    let mut row = match pick {
        0 => Row::plain(49),
        1 => Row::plain(50),
        2 => Row::plain(53),
        3 => Row::plain(54),
        4 => Row::plain(5011),
        _ => Row::plain(975),
    };
    roll_prefix_on(rng, &mut row);
    row
}

/// `WorldGen.IsLockedDungeonBiomeChest` (`:36266-36285`): the locked
/// biome-chest styles — kind 21 styles 23-27, kind 467 style 13. `flag10`
/// (`:36583-36587`) skips the flag9 dungeon-extra ladder on them.
fn locked_biome_chest(chest_kind: u16, chest_style: i32) -> bool {
    match chest_kind {
        21 => (23..=27).contains(&chest_style),
        467 => chest_style == 13,
        _ => false,
    }
}

/// The `num10 == 0` band arm rows (the C# band dispatch `:36638`/`:36919`/
/// `:37219`/`:37578`): the weapon/consumable/gem rows. The main write and the
/// `num10 > 0` extras sit in `stock_chest` (they repeat with the
/// `while (itemIndex == 0)` retry, `:36636-37967`); the kind-21/467 tails
/// and the voice row follow in [`stock_band_tails`]/[`draw_voice_row`]. The
/// two fairness flags ride the C#'s `GenVars.generatedShadowKey`/
/// `generatedRamRune` (`:36973-36985` / `:37274-37286` — once per world, then
/// the odds roll).
#[allow(clippy::too_many_arguments)]
fn stock_band_rows(
    band: Band,
    ctx: &Context,
    chest_style: i32,
    chest_kind: u16,
    // `flag12` (`WorldGen.cs:36592-36594`): `kind == 21 && (num9 == 13 ||
    // num10 ∈ {159, 65, 158, 2219})` — the skyware family is STYLE/MAIN
    // based, not a wall probe. The flag is set BEFORE the remix retype
    // (`:36595-36611`: the plain-remix sky chest becomes crimson-43 wood
    // or corrupt-3 mahogany 467) and survives it, so the 467 tail block
    // reads the same true flag (the main disjunct carries no kind gate —
    // the sky mains survive the retype). W4-c33d chest-gen-final: the old
    // `ctx.sky` wall-73 gate missed every classic island-house chest
    // (sunplate walls) and fired on non-sky chests near cloud walls.
    flag12: bool,
    // The EFFECTIVE pre-band `flag2`/`flag3` (`:36480`/`:36439`) resolved in
    // `stock_chest`: the tile probe requires `num10 == 0` there, so a preset
    // main cannot light them, while the resolved style disjuncts can (B8/F2).
    flag2: bool,
    flag3: bool,
    // `flag4` (`:36505`): the jungle family — `chest_style == 10` or one of
    // the jungle chest mains (211/212/213/753), NOT a jungle-grass probe
    // (the C# test is style/main based, `:36505`).
    flag4: bool,
    // `has_main` — every `num10 > 0` main (the preset sites, the family pick
    // or the dungeon cycle): the band takes the special-slot arm and skips
    // the weapon ELSE branch.
    has_main: bool,
    y: i32,
    lava_line: i32,
    world_surface: f64,
    rock_layer: f64,
    // `flag8` (`:36531-36541`): the hell family — kind 21 with
    // `chestStyle == 4`, or a no-main kind-21 chest below
    // `maxTilesY - 205`. Gates the deepest arm's hell
    // extras (`:37585-37605`); a preset-main chest in the deepest band is
    // NOT flag8 and draws none of them.
    flag8: bool,
    // The world's Remix flag — the ice/surface remix weapons (`:36492-36495`/
    // `:36729`).
    remix: bool,
    // `tenthAnniversaryWorldGen` — the deep lava-charm gate draws
    // `Next(15)` instead of `Next(20)` (`:37303-37308`) and the glowstick
    // rows swap to the rainbow 5643 (`GenerateRainbowGlowsticks`,
    // `:36760-36765`/`:37561-37566`).
    anniversary: bool,
    // `SecretSeed.rainbowStuff.Enabled` — the rainbow glowstick 5643 and the
    // rainbow flare-flare 5379 rows (`:36760`/`:37057-37066`/`:37355-37364`/
    // `:37562`/`:37784`).
    rainbow: bool,
    // `Main.vampireSeed` (`MicroSeedFlags::VAMPIRISM`): the deep torch row's
    // extra gate and doubled stack (`:37540-37547`) and the deep weapon arm's
    // 1800/900 reroll (`:37368-37380`).
    vampire: bool,
    silver_is_tungsten: bool,
    tiers: &tr_core::ores::SavedOreTiers,
    genned_shadow_key: &mut bool,
    genned_ram_rune: &mut bool,
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::with_capacity(16);
    // `flag5` (`:36542-36549`): `chestTileType == 21 && num9 == 17` — the
    // RESOLVED style: the earlier desert/ice/jungle/hell arms (and the remix
    // flag12 retype) rewrite `num9`, so a style-17 site the earlier arms
    // retyped is not flag5 (F024 c0566). The pair is also inside the
    // `num10 > 0` block (`has_main`).
    let flag5 = has_main
        && chest_kind == 21
        && chest_style == 17
        && !flag3
        && !flag2
        && !flag4
        && !flag8
        && !(flag12 && remix);
    // Row 0: the special slot/weapon (`flag*` extras follow the main item).
    // W4-c33 census: every band's weapon roll sits in the C#'s `num10 == 0`
    // ELSE branch (`:36689`/`:36994`/`:37295`/`:37607`) — ANY `num10 > 0`
    // main (the preset sites AND the pre-rolled desert/ice/hell family,
    // A7-20) skips it.
    match band {
        Band::Surface => {
            // `:36643` flag23 arm: the special item or the surface weapon.
            if !has_main {
                out.push(surface_weapon(rng, remix));
            }
            // `:36757-36768`: the consumable rows.
            if next(rng, 6) == 0 {
                let glowstick = if anniversary || rainbow { 5643 } else { 282 };
                out.push(Row::stacked(glowstick, ranged(rng, 40, 76) as u32));
            }
            if next(rng, 6) == 0 {
                out.push(Row::stacked(279, ranged(rng, 150, 301) as u32));
            }
            // `:36776-36803`: the 3093 / 4345 bundles — stack 1 with TWO
            // bonus draws each (`Next(5)==0 → += Next(2)`, `Next(10)==0 →
            // += Next(3)`; W4-c33 census: the old copy dropped both).
            if next(rng, 6) == 0 {
                let mut stack = 1u32;
                if next(rng, 5) == 0 {
                    stack += next(rng, 2) as u32;
                }
                if next(rng, 10) == 0 {
                    stack += next(rng, 3) as u32;
                }
                out.push(Row::stacked(3093, stack));
            }
            if next(rng, 6) == 0 {
                let mut stack = 1u32;
                if next(rng, 5) == 0 {
                    stack += next(rng, 2) as u32;
                }
                if next(rng, 10) == 0 {
                    stack += next(rng, 3) as u32;
                }
                out.push(Row::stacked(4345, stack));
            }
            if next(rng, 3) == 0 {
                out.push(Row::stacked(168, ranged(rng, 3, 6) as u32));
            }
            // `:36810-36824`: the 1/2 bar row — Next(2) pick (copper/iron),
            // stack Next(8)+3, the tier-aware bar ids.
            if next(rng, 2) == 0 {
                let bar = if next(rng, 2) == 0 { copper_bar(tiers) } else { iron_bar(tiers) };
                out.push(Row::stacked(bar, ranged(rng, 3, 11) as u32));
            }
            if next(rng, 2) == 0 {
                out.push(Row::stacked(965, ranged(rng, 50, 101) as u32));
            }
            if next(rng, 3) != 0 {
                if next(rng, 2) == 0 {
                    out.push(Row::stacked(40, ranged(rng, 25, 51) as u32));
                } else {
                    out.push(Row::stacked(42, ranged(rng, 25, 51) as u32));
                }
            }
            if next(rng, 2) == 0 {
                out.push(Row::stacked(28, ranged(rng, 3, 6) as u32));
            }
            if next(rng, 3) != 0 {
                out.push(Row::stacked(2350, ranged(rng, 3, 6) as u32));
            }
            if next(rng, 3) > 0 {
                let pick = next(rng, 6);
                let herbs = match pick {
                    0 => 292,
                    1 => 298,
                    2 => 299,
                    3 => 290,
                    4 => 2322,
                    _ => 2325,
                };
                out.push(Row::stacked(herbs, ranged(rng, 1, 3) as u32));
            }
            if next(rng, 2) == 0 {
                if next(rng, 2) == 0 {
                    out.push(Row::stacked(8, ranged(rng, 10, 21) as u32));
                } else {
                    out.push(Row::stacked(31, ranged(rng, 10, 21) as u32));
                }
            }
            if next(rng, 2) == 0 {
                out.push(Row::stacked(72, ranged(rng, 10, 30) as u32));
            }
            if next(rng, 2) == 0 {
                out.push(Row::stacked(9, ranged(rng, 50, 100) as u32));
            }
        }
        Band::Mid => {
            // `:36919` — the `flag*`-gated extras, the deep weapon, the
            // accessory row.
            // `flag5` `:36931-36941` (W4-c33): the water chest's (style 17)
            // two 1/2 rows right after the main item — the Water Chests
            // callers always pre-set a main, so the arm always fires on
            // the style. The port rolls the band rows before the main
            // insertion (`stock_chest`), so the arm leads the band.
            // W4-c33d: the C# pair sits INSIDE the `num10 > 0` block — a
            // style-17 chest with no main takes the weapon ELSE branch
            // and rolls NO pair (the preset-main gate makes that exact).
            if flag5 {
                if next(rng, 2) == 0 {
                    out.push(Row::plain(4425));
                }
                if next(rng, 2) == 0 {
                    out.push(Row::plain(4460));
                }
            }
            // W4-c33 flag5 verify: the old `ctx.mahogany`/`ctx.sky` 1/2
            // either-or 4425/4460 rows had NO C# counterpart — the mid
            // band's only pair is flag5 (`:36931-36941`, above): two
            // INDEPENDENT halves, style-17 gated. Dropped.
            // `flag12` `:36942-36947` (W4-c33 pyramid-loot census): the
            // skyware family's mid-band 1/40 CreativeWings 4978 with the
            // natural prefix — the island-house chests' rare accessory.
            // W4-c33d: the gate is flag12 (style 13 / the four sky mains,
            // `:36592`) AND a preset main — the C# row sits inside the
            // mid band's `num10 > 0` block; a style-13 chest with no main
            // takes the weapon ELSE branch and NO wings draw.
            if flag12 && has_main && next(rng, 40) == 0 {
                let mut wings = Row::plain(4978);
                roll_prefix_on(rng, &mut wings);
                out.push(wings);
            }
            if !has_main {
                let mut row = deep_weapon(rng, false);
                // A10-0011 / `:37023-37035`: the vampireSeed `Next(10) == 1`
                // re-roll rewrites the SAME weapon slot — `Next(2)` picks
                // 1800/900 with a fresh `Prefix(-1)` (mid is `== 1`, the deep
                // arm's `== 0` is at `:37368-37380`).
                if vampire && next(rng, 10) == 1 {
                    row.kind = if next(rng, 2) == 0 { 1800 } else { 900 };
                    roll_prefix_on(rng, &mut row);
                }
                out.push(row);
                // `:37046-37068`: the Extractinator/FlareGun ladder (the
                // num10 == 0 ELSE branch). W4-c33 census: the 931 Flare
                // stack is UNCONDITIONAL (`Next(26)+25` — the old copy's
                // phantom `Next(2)` gate dropped half the stacks and a
                // stream draw). `rainbowStuff` swaps the stack for the rainbow
                // 5379 (`Next(50)+50`, `:37057-37066`).
                if next(rng, 20) == 0 {
                    let mut extractinator = Row::plain(997);
                    roll_prefix_on(rng, &mut extractinator);
                    out.push(extractinator);
                } else if next(rng, 20) == 0 {
                    let mut flare_gun = Row::plain(930);
                    roll_prefix_on(rng, &mut flare_gun);
                    out.push(flare_gun);
                    if rainbow {
                        out.push(Row::stacked(5379, ranged(rng, 50, 100) as u32));
                    } else {
                        out.push(Row::stacked(931, ranged(rng, 25, 51) as u32));
                    }
                }
                // `flag7` `:37069-37082` (W4-c33d chest-gen-final): the
                // mushroom family (kind 21, style 32, `:36567`) —
                // the 1/2 ShroomMinecart 4450, then an INDEPENDENT 1/3
                // MushroomVanity set 4779+4780+4781. Both rows sit in the
                // `num10 == 0` ELSE branch (the family's own chests carry
                // no preset main); the old copy had no flag7 arm at all.
                if chest_kind == 21 && chest_style == 32 {
                    if next(rng, 2) == 0 {
                        out.push(Row::plain(4450));
                    }
                    if next(rng, 3) == 0 {
                        out.push(Row::plain(4779));
                        out.push(Row::plain(4780));
                        out.push(Row::plain(4781));
                    }
                }
            }
            // `flag9 && !flag10` `:36971-36992` (W4-c33 census): the
            // dungeon extras — the ShadowKey 329 is the ONCE-per-world
            // fairness grant (`!generatedShadowKey || Next(3)==0`), the
            // RamRune 5465 the same (`|| Next(8)==0`) WITH `Prefix(-1)`,
            // and the 6156 1/4 WITH `Prefix(-1)`. The old copy rolled
            // Next(2) for the key, no fairness, no prefixes. The locked
            // biome chests (styles 23-27 / 467-13, flag10) skip the arm.
            // W4-c33d: the ladder is INSIDE the C#'s `num10 > 0` block and
            // runs on the flag9 && !flag10 gate (`:36971`); the dungeon
            // site's cycle supplies its own main (`dungeon.rs::generate_regular_chest`),
            // never this hook (c4771/c4772). c4895: gate on `has_main` so a
            // mainless event takes the `else` weapon arm like C#.
            if has_main
                && chest_kind == 21
                && ctx.dungeon
                && chest_style != 0
                && !locked_biome_chest(chest_kind, chest_style)
            {
                if !*genned_shadow_key || next(rng, 3) == 0 {
                    *genned_shadow_key = true;
                    out.push(Row::plain(329));
                }
                if !*genned_ram_rune || next(rng, 8) == 0 {
                    *genned_ram_rune = true;
                    let mut rune = Row::plain(5465);
                    roll_prefix_on(rng, &mut rune);
                    out.push(rune);
                }
                if next(rng, 4) == 0 {
                    let mut cell = Row::plain(6156);
                    roll_prefix_on(rng, &mut cell);
                    out.push(cell);
                }
            }
            // W4-c33 loot-row census: the mid band's COMMON rows
            // (`:37084-37217`, both num10 branches) — the old port carried
            // a phantom silver-bar 3-6 row, a Next(3) 52 gate (C# Next(5)),
            // a 10-21 bar stack (C# Next(10)+5), a Next(3)!=0 arrow gate
            // (C# Next(2)==0), 2-5 herb stacks (C# Next(1,3)), a Next(2)
            // torch pick (C# flag2) and no 166/4423 + 2350 rows. Re-derived:
            // `:37084-37098`: flag3 → the 1/3 FossilOre 4423 (10-19),
            // else the 1/3 Bomb 166 (10-19). B6: flag3 is the `(467, 10)`
            // style pair or the desert probe — wall 63 (`ctx.mahogany`) is
            // NOT desert (`WorldGen.cs:36439`).
            if flag3 {
                if next(rng, 3) == 0 {
                    out.push(Row::stacked(4423, ranged(rng, 10, 20) as u32));
                }
            } else if next(rng, 3) == 0 {
                out.push(Row::stacked(166, ranged(rng, 10, 20) as u32));
            }
            // `:37099-37103`: the 1/5 CloudinaBottle 52.
            if next(rng, 5) == 0 {
                out.push(Row::stacked(52, 1));
            }
            if next(rng, 3) == 0 {
                out.push(Row::stacked(965, ranged(rng, 50, 101) as u32));
            }
            // `:37111-37125`: the 1/2 bar row — Next(2) pick, Next(10)+5.
            if next(rng, 2) == 0 {
                let pick = next(rng, 2);
                let bar = if pick == 0 { iron_bar(tiers) } else { silver_bar(tiers) };
                out.push(Row::stacked(bar, ranged(rng, 5, 15) as u32));
            }
            // `:37126-37140`: the 1/2 arrow row — Next(2) pick, Next(25)+25.
            if next(rng, 2) == 0 {
                if next(rng, 2) == 0 {
                    out.push(Row::stacked(40, ranged(rng, 25, 50) as u32));
                } else {
                    out.push(Row::stacked(42, ranged(rng, 25, 50) as u32));
                }
            }
            if next(rng, 2) == 0 {
                out.push(Row::stacked(28, ranged(rng, 3, 6) as u32));
            }
            // `:37148-37190`: the 2/3 herb row — Next(9) pick, Next(1,3).
            if next(rng, 3) > 0 {
                let herbs = match next(rng, 9) {
                    0 => 289,
                    1 => 298,
                    2 => 299,
                    3 => 290,
                    4 => 303,
                    5 => 291,
                    6 => 304,
                    7 => 2322,
                    _ => 2329,
                };
                out.push(Row::stacked(herbs, ranged(rng, 1, 3) as u32));
            }
            // `:37191-37197`: the 2/3 RecallPotion 2350 row (2-4).
            if next(rng, 3) != 0 {
                out.push(Row::stacked(2350, ranged(rng, 2, 5) as u32));
            }
            // `:37198-37211`: the 1/2 torch row — flag2 picks the IceTorch
            // 974, else the Torch 8 (NO pick draw), Next(11)+10.
            if next(rng, 2) == 0 {
                let torch = if flag2 { 974 } else { 8 };
                out.push(Row::stacked(torch, ranged(rng, 10, 21) as u32));
            }
            if next(rng, 2) == 0 {
                out.push(Row::stacked(72, ranged(rng, 50, 90) as u32));
            }
        }
        Band::Deep => {
            // `:37219` — mahogany/pyramid extras, the deep weapon.
            // W4-c33 flag5 verify: the old `ctx.mahogany` either-or
            // 4425/4460 row and the `(Next(5)==0 || Next(1)==0)` wand row
            // had NO C# counterpart — the deep band's num10 > 0 arm
            // (`:37226-37260`) rolls flag2 3199 (1/5), flag3 4346/4066
            // (1/7 + 1/15), flag4's wands fairness + two INDEPENDENT 1/10
            // rows (4426, 5525) and then flag5's pair. The flag2/3/4 rows
            // live in `stock_chest`'s deep-arm block (once, not twice);
            // the old `ctx.pyramid` 4346/4066 gate was mis-attributed —
            // the pyramid chamber is flag11 and takes the SURFACE arm.
            // `flag5` `:37261-37271` (W4-c33): the deep band's water-chest
            // pair — the vanilla slot is after the flag4 jungle rows (the
            // port's `stock_chest` inserts the main ahead of the band).
            // W4-c33d: `num10 > 0`-gated like the mid pair.
            if flag5 {
                if next(rng, 2) == 0 {
                    out.push(Row::plain(4425));
                }
                if next(rng, 2) == 0 {
                    out.push(Row::plain(4460));
                }
            }
            // `:37272-37293` — the flag9 && !flag10 dungeon extras (the
            // same fairness ladder as the mid band, W4-c33 census).
            // W4-c33d: the C# ladder is `num10 > 0`-gated and runs on the
            // flag9 && !flag10 gate (`:37272`); the dungeon site's cycle
            // supplies its own main (never this hook, c4771/c4772) — same
            // shape as the mid arm. c4895: gate on `has_main` so a mainless
            // event takes the `else` weapon arm like C#.
            if has_main
                && chest_kind == 21
                && ctx.dungeon
                && chest_style != 0
                && !locked_biome_chest(chest_kind, chest_style)
            {
                if !*genned_shadow_key || next(rng, 3) == 0 {
                    *genned_shadow_key = true;
                    out.push(Row::plain(329));
                }
                if !*genned_ram_rune || next(rng, 8) == 0 {
                    *genned_ram_rune = true;
                    let mut rune = Row::plain(5465);
                    roll_prefix_on(rng, &mut rune);
                    out.push(rune);
                }
                if next(rng, 4) == 0 {
                    let mut cell = Row::plain(6156);
                    roll_prefix_on(rng, &mut cell);
                    out.push(cell);
                }
            }
            // `:37295-37391`: the whole lava/extractinator/weapon ladder is
            // the `num10 == 0` ELSE branch — a preset main skips it.
            // W4-c33 census re-derivation: the `Next(7)` weapon pick
            // (`num25`) is drawn FIRST (`:37297`), before the lava gate;
            // the lava gate ANDs `flag24` (`num7 > lavaLine`, `:37298/
            // :37301` — the draw always runs); the weapon table's case 6
            // is the FlareGun 930 + the unconditional 931 stack
            // (`:37350-37365`), NOT a separate Next(20) key roll; the
            // weapon prefixes ONCE (the old copy rolled it twice).
            if !has_main {
                let num25 = next(rng, 7);
                // `:37298-37302`: `flag24 = num7 > GenVars.lavaLine; if
                // (remixWorldGen) flag24 = num7 > worldSurface && num7 < rockLayer;`
                let flag24 = if remix {
                    (y as f64) > world_surface && (y as f64) < rock_layer
                } else {
                    y > lava_line
                };
                // `:37303-37308`: `int maxValue = 20; if (tenthAnniversaryWorldGen)
                // maxValue = 15;` — the 906 roll always draws before the `& flag24`.
                let max_value = if anniversary { 15 } else { 20 };
                if next(rng, max_value) == 0 && flag24 {
                    let mut lava = Row::plain(906);
                    roll_prefix_on(rng, &mut lava);
                    out.push(lava);
                } else if next(rng, 15) == 0 {
                    let mut extractinator = Row::plain(997);
                    roll_prefix_on(rng, &mut extractinator);
                    out.push(extractinator);
                } else {
                    match num25 {
                        0..=5 => {
                            let mut row = deep_weapon_pick(rng, num25);
                            // `:37366-37380`: the `if (num25 == 6) ... else`
                            // arm runs for these picks too and rewrites the
                            // SAME slot: the vampireSeed `Next(10) == 0` →
                            // `Next(2)` 1800/900 row with a fresh Prefix(-1).
                            // The errorWorld `DoErrorWorldFindChestItem` lane
                            // (`:37381-37389`) stays deferred (seed lane).
                            if vampire && next(rng, 10) == 0 {
                                row.kind = if next(rng, 2) == 0 { 1800 } else { 900 };
                                roll_prefix_on(rng, &mut row);
                            }
                            out.push(row);
                        }
                        6 => {
                            let mut flare_gun = Row::plain(930);
                            roll_prefix_on(rng, &mut flare_gun);
                            out.push(flare_gun);
                            if rainbow {
                                out.push(Row::stacked(5379, ranged(rng, 50, 100) as u32));
                            } else {
                                out.push(Row::stacked(931, ranged(rng, 25, 51) as u32));
                            }
                        }
                        // num25 == 6 is the FlareGun arm above. The C# `else`
                        // of `if (num25 == 6)` (`:37366-37390`) runs for the
                        // 0..=5 picks too (the arm above); the `_` arm is
                        // unreachable on the Next(7) pick.
                        _ => {}
                    }
                }
                // `flag7` `:37393-37409` (W4-c33d chest-gen-final): the
                // deep band's mushroom arm is an EITHER-OR — the 1/2
                // ShroomMinecart 4450 ELSE the MushroomVanity set
                // 4779+4780+4781 (the mid band's two independent rolls
                // are NOT this shape). Inside the `num10 == 0` branch.
                if chest_kind == 21 && chest_style == 32 {
                    if next(rng, 2) == 0 {
                        out.push(Row::plain(4450));
                    } else {
                        out.push(Row::plain(4779));
                        out.push(Row::plain(4780));
                        out.push(Row::plain(4781));
                    }
                }
            }
            // `:37411-37422`: the 1/5 summon row — flag2 picks the
            // DeerThing 5120, else the SuspiciousLookingEye 43 (NO pick
            // draw — the old copy's Next(2) was a phantom stream draw).
            if next(rng, 5) == 0 {
                out.push(Row::plain(if flag2 { 5120 } else { 43 }));
            }
            if next(rng, 3) == 0 {
                out.push(Row::stacked(167, 1));
            }
            if next(rng, 4) == 0 {
                out.push(Row::stacked(51, ranged(rng, 25, 51) as u32));
            }
            if next(rng, 2) == 0 {
                let bar = if next(rng, 2) == 0 { gold_bar(tiers) } else { silver_bar(tiers) };
                out.push(Row::stacked(bar, ranged(rng, 3, 11) as u32));
            }
            if next(rng, 2) == 0 {
                let pick = next(rng, 2);
                if pick == 0 {
                    out.push(Row::stacked(41, ranged(rng, 25, 51) as u32));
                } else {
                    out.push(Row::stacked(279, ranged(rng, 25, 51) as u32));
                }
            }
            if next(rng, 2) == 0 {
                out.push(Row::stacked(188, ranged(rng, 3, 6) as u32));
            }
            if next(rng, 3) > 0 {
                let gems = match next(rng, 6) {
                    0 => 296,
                    1 => 295,
                    2 => 299,
                    3 => 302,
                    4 => 303,
                    _ => 305,
                };
                out.push(Row::stacked(gems, ranged(rng, 1, 3) as u32));
            }
            if next(rng, 3) > 1 {
                let gems = match next(rng, 6) {
                    0 => 301,
                    1 => 297,
                    2 => 304,
                    3 => 2329,
                    4 => 2351,
                    _ => 2326,
                };
                out.push(Row::stacked(gems, ranged(rng, 1, 3) as u32));
            }
            // `:37533-37539` (W4-c33 census): the deep band's 1/2
            // RecallPotion 2350 row (2-4) — the old copy carried a phantom
            // gold/silver-bar 16-30 pair here (that shape is the DEEPEST
            // band's 117/gold row `:37637-37651`).
            if next(rng, 2) == 0 {
                out.push(Row::stacked(2350, ranged(rng, 2, 5) as u32));
            }
            // `:37540-37570`: the 1/2 torch/glowstick row — the vampireSeed
            // extra gate (`|| (Main.vampireSeed && Next(2) == 0)`), then the
            // Next(2) pick (0 → flag2 ? IceTorch 974 : Torch 8, else
            // Glowstick 282 — rainbow 5643 for GenerateRainbowGlowsticks),
            // stack `Next(15, 31)` = 15..30 doubled under vampireSeed.
            if next(rng, 2) == 0 || (vampire && next(rng, 2) == 0) {
                let pick = next(rng, 2);
                let mut stack = ranged(rng, 15, 31) as u32;
                if vampire {
                    stack *= 2;
                }
                let kind = if pick == 0 {
                    if flag2 { 974 } else { 8 }
                } else if anniversary || rainbow {
                    // `GenerateRainbowGlowsticks` (`rainbowStuff` or the
                    // tenth-anniversary world, `:439-449`): the rainbow 5643.
                    5643
                } else {
                    282
                };
                out.push(Row::stacked(kind, stack));
            }
            // `:37571-37576`: the 1/2 LifeCrystal 73 row — stack
            // Next(1,3) (the old copy's 2-4 was the deepest band's range).
            if next(rng, 2) == 0 {
                out.push(Row::stacked(73, ranged(rng, 1, 3) as u32));
            }
        }
        Band::Deepest => {
            // `:37585-37605` — the flag8 (hell) extras, NOT an idol probe
            // (W4-c33 census: the old ctx.idol gate had no C# counterpart
            // here — flag8 is the hell-chest family, `:36531-36541`). The
            // TreasureMagnet 5010 rolls its natural prefix (`:37588`).
            if flag8 {
                if next(rng, 5) == 0 {
                    let mut magnet = Row::plain(5010);
                    roll_prefix_on(rng, &mut magnet);
                    out.push(magnet);
                }
                if next(rng, 10) == 0 {
                    out.push(Row::plain(4443));
                }
                if next(rng, 10) == 0 {
                    out.push(Row::plain(4737));
                }
                if next(rng, 10) == 0 {
                    out.push(Row::plain(4551));
                }
            }
            // `:37607-37630`: the deepest weapon roll is the num10 == 0 branch.
            if !has_main {
                out.push(deep_weapon(rng, true));
            }
            if next(rng, 3) == 0 {
                out.push(Row::stacked(167, 1));
            }
            // `:37637-37651`: the 1/2 MeteoriteBar 117 / gold-bar row —
            // stack Next(15)+15 (the old copy's 16-30 was off by one).
            if next(rng, 2) == 0 {
                let pick = next(rng, 2);
                if pick == 0 {
                    out.push(Row::stacked(117, ranged(rng, 15, 30) as u32));
                } else {
                    out.push(Row::stacked(gold_bar(tiers), ranged(rng, 15, 30) as u32));
                }
            }
            // `:37652-37673`: the 1/2 HellfireArrow 265 / silver-tier
            // bullet row — the Next(2) pick is REAL (the old copy dropped
            // it and always wrote 265): pick 1 → the SilverBullet 278,
            // or the TungstenBullet 4915 when the world's silver tier is
            // tungsten (`SavedOreTiers.Silver == 168`). Stack Next(25)+50.
            if next(rng, 2) == 0 {
                let pick = next(rng, 2);
                let kind = if pick == 0 {
                    265
                } else if silver_is_tungsten {
                    4915
                } else {
                    278
                };
                out.push(Row::stacked(kind, ranged(rng, 50, 75) as u32));
            }
            // `:37674-37680`: the 1/2 GreaterHealingPotion 227 row — stack
            // Next(6)+15 (the old copy's 16-21 was off by one).
            if next(rng, 2) == 0 {
                out.push(Row::stacked(227, ranged(rng, 15, 21) as u32));
            }
            if next(rng, 4) > 0 {
                let gems = match next(rng, 8) {
                    0 => 296,
                    1 => 295,
                    2 => 293,
                    3 => 288,
                    4 => 294,
                    5 => 297,
                    6 => 304,
                    _ => 2323,
                };
                out.push(Row::stacked(gems, ranged(rng, 1, 3) as u32));
            }
            if next(rng, 3) > 0 {
                let gems = match next(rng, 8) {
                    0 => 305,
                    1 => 301,
                    2 => 302,
                    3 => 288,
                    4 => 300,
                    5 => 2351,
                    6 => 2348,
                    _ => 2345,
                };
                out.push(Row::stacked(gems, ranged(rng, 1, 3) as u32));
            }
            // `:37759-37772`: the 1/3 potion row — the stack is drawn
            // FIRST (Next(1,3)), then the Next(2) pick: RecallPotion 2350
            // / PotionOfReturn 4870.
            if next(rng, 3) == 0 {
                let stack = ranged(rng, 1, 3) as u32;
                let plants = if next(rng, 2) == 0 { 2350 } else { 4870 };
                out.push(Row::stacked(plants, stack));
            }
            // `:37773-37792`: the 1/2 torch/glowstick row — Next(2) pick
            // (0 → Torch 8 — the deepest band has NO ice-torch arm, else
            // Glowstick 282 / rainbow 5643), stack `Next(15) + 15` = 15..29
            // (`ranged(15,30)`; the old copy's `ranged(15,31)` was off by one).
            if next(rng, 2) == 0 {
                let kind = if next(rng, 2) == 0 {
                    8
                } else if anniversary || rainbow {
                    5643
                } else {
                    282
                };
                out.push(Row::stacked(kind, ranged(rng, 15, 30) as u32));
            }
            // `:37793-37798`: the 1/2 LifeCrystal 73 row, stack Next(2,5).
            if next(rng, 2) == 0 {
                out.push(Row::stacked(73, ranged(rng, 2, 5) as u32));
            }
        }
    }
    out
}

/// The `itemIndex > 0` kind-21/467 tail blocks (`:37800-37886` the kind-21
/// block, `:37887-37948` the kind-467 block) in the C#'s OWN row order:
/// flag4 pair → flag2 pair → flag12 SkyMill → [21-only: flag13 furnace,
/// flag9 BoneWelder] → flag12 pottery → flag12 Cloud (BOTH blocks carry the
/// Cloud stack, `:37863-37868`/`:37938-37943`) → the style row (21: styles
/// 23-27; 467: style 13 — OUTSIDE flag12) → [21-only: the flag13 tablet pair]. The
/// `BoneWelder` gate is the C# `flag9` (`:36579-36587`), including
/// `IsLockedDungeonBiomeChest` (F024 c0554).
#[allow(clippy::too_many_arguments)]
fn stock_band_tails(
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
    out: &mut Vec<Row>,
    ctx: &Context,
    chest_style: i32,
    chest_kind: u16,
    flag2: bool,
    flag4: bool,
    flag12: bool,
    get_good: bool,
) {
    // `flag4` `:37802-37809` / `:37889-37896` — the jungle pair.
    if flag4 && next(rng, 4) == 0 {
        out.push(Row::plain(2204));
    }
    if flag4 && next(rng, 50) == 0 {
        out.push(Row::plain(753));
    }
    // `flag2` `:37810-37817` / `:37897-37904` — the Ice Machine at 1/7
    // and the Fish at 1/50.
    if flag2 && next(rng, 7) == 0 {
        out.push(Row::plain(2198));
    }
    if flag2 && next(rng, 50) == 0 {
        out.push(Row::plain(669));
    }
    // `flag12` `:37818-37821` / `:37905-37908` — the Sky Mill at 1/3.
    // W4-c33d: flag12 is the style/main test (`:36592`), not the wall
    // probe — the classic island-house chest sits on SUNPLATE walls.
    if flag12 && next(rng, 3) == 0 {
        out.push(Row::plain(2197));
    }
    if chest_kind == 21 {
        // `flag13` `:37822-37825` — the temple family (style 16,
        // `:36575-36578`): the Lihzahrd Furnace unconditionally. The old
        // ctx.water gate was mis-attributed (flag13 is the TEMPLE, not
        // the water probe).
        if chest_style == 16 {
            out.push(Row::plain(2195));
        }
        // `flag9` `:37826-37829` — the Bone Welder at 1/8; the getGoodWorld
        // 5515 arm `:37830-37833` follows at 1/5.
        // F024 c0554: flag9 also covers IsLockedDungeonBiomeChest, so a
        // locked kind-21 style 23-27 chest draws the Next(8) roll too.
        if flag9(ctx, chest_kind, chest_style) && next(rng, 8) == 0 {
            out.push(Row::plain(2192));
        }
        if flag9(ctx, chest_kind, chest_style) && get_good && next(rng, 5) == 0 {
            out.push(Row::plain(5515));
        }
    }
    // `flag12` `:37834-37862` / `:37909-37937` — the pottery pick and the
    // Cloud stack 50-101, in BOTH blocks. W4-c33d: flag12 = style 13 /
    // the four sky mains (`:36592`), NOT the wall-73 probe.
    if flag12 {
        let pottery = match next(rng, 6) {
            0 => 5258,
            1 => 5226,
            2 => 5254,
            3 => 5238,
            4 => 5255,
            _ => 5388,
        };
        out.push(Row::plain(pottery));
        // The Cloud stack rides BOTH blocks — the 21 block at
        // `:37863-37868` AND the 467 block at `:37938-37943` (W4-g44
        // re-census + W4-c33d: the pottery itself is a plain SetDefaults,
        // `:37836-37860` — no stack write).
        out.push(Row::stacked(751, ranged(rng, 50, 101) as u32));
    }
    // The style row: kind 21 styles 23-27 (`:37869-37872`), kind 467
    // style 13 (`:37944-37947`) — a 1/2 RemnantsofDevotion 5234 row each.
    // W4-c33d: these `num9` tests sit OUTSIDE the flag12 blocks in the C#
    // — the LOCKED BIOME chests (flag10, never flag12: their mains are
    // 1156/1571/1569/1260/1572/4607) roll the row on their own style; the
    // old copy's flag12 nest dropped every locked-chest draw.
    let style_row = if chest_kind == 21 {
        (23..=27).contains(&chest_style)
    } else {
        chest_kind == 467 && chest_style == 13
    };
    if style_row && next(rng, 2) == 0 {
        out.push(Row::plain(5234));
    }
    if chest_kind == 21 && chest_style == 16 {
        // `flag13` `:37873-37885` — the Solar Tablet at 1/5, else the
        // Lunar Tablet Fragment stack 3-7.
        if next(rng, 5) == 0 {
            out.push(Row::plain(2767));
        } else {
            out.push(Row::stacked(2766, ranged(rng, 3, 8) as u32));
        }
    }
}

/// `:37959-37962` — the voice-change row (1/12): `Item.GetRandomVoiceItem`'s
/// fourteen-item table (`Item.cs:41618-41637`). The vampire-seed else-if
/// (`:37963-37966`) adds the monster voice row (`AddMonsterVoiceChangeItemToChest`,
/// `:37994-38013`: `Next(4)` → 5509/5505/5506/5508). Drawn on every
/// `while (itemIndex == 0)` iteration, after the tails.
fn draw_voice_row(
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
    out: &mut Vec<Row>,
    vampire: bool,
) {
    if next(rng, 12) == 0 {
        let mut voice = Row::plain(voice_change_item(rng));
        roll_prefix_on(rng, &mut voice);
        out.push(voice);
    } else if vampire && next(rng, 12) == 0 {
        let mut voice = Row::plain(monster_voice_change_item(rng));
        roll_prefix_on(rng, &mut voice);
        out.push(voice);
    }
}

/// `AddMonsterVoiceChangeItemToChest` (`WorldGen.cs:37994-38013`): `Next(4)`
/// picking the monster-set voice item (`case 0` and the default fall to 5509).
fn monster_voice_change_item(rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand) -> u16 {
    match next(rng, 4) {
        1 => 5505,
        2 => 5506,
        3 => 5508,
        _ => 5509,
    }
}

/// `Item.GetRandomVoiceItem` (`Item.cs:41618-41637`): the fourteen-item voice
/// table, `Next(14)` picking one (case 0 and the unreachable upper cases fall
/// to 5499).
fn voice_change_item(rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand) -> u16 {
    match next(rng, 14) {
        1 => 5500,
        2 => 5501,
        3 => 5502,
        4 => 5503,
        5 => 5504,
        6 => 5505,
        7 => 5506,
        8 => 5507,
        9 => 5508,
        10 => 5509,
        11 => 5484,
        12 => 5485,
        13 => 5534,
        _ => 5499,
    }
}

/// The vanilla ore tiers the bar tables pick with (`WorldGen.Reset`
/// `:11270-11297`): the classic ids above, or the alternates — tin bar 703
/// / lead bar 704 / tungsten bar 705 / platinum bar 706 — when the world's
/// `SavedOreTiers` rolled the alternate ore (W4-c33 census: the old copy
/// pinned the classic ids on every world).
fn copper_bar(tiers: &tr_core::ores::SavedOreTiers) -> u16 {
    if tiers.copper == 166 { 703 } else { BAR_COPPER }
}

fn iron_bar(tiers: &tr_core::ores::SavedOreTiers) -> u16 {
    if tiers.iron == 167 { 704 } else { BAR_IRON }
}

fn silver_bar(tiers: &tr_core::ores::SavedOreTiers) -> u16 {
    if tiers.silver == 168 { 705 } else { BAR_SILVER }
}

fn gold_bar(tiers: &tr_core::ores::SavedOreTiers) -> u16 {
    if tiers.gold == 169 { 706 } else { BAR_GOLD }
}

/// One anchored chest's stock decided by its surroundings. The C# order:
/// the family main (`num10` for desert/ice/hell/style-15, picked at the
/// flag arms `:36439-36541`) and the caller's preset main are resolved
/// first, then EVERY main's `Prefix(-1)` at the top of the band arm
/// (`:36648`/`:36929`/`:37224`/`:37583`), then the family extras (the
/// surface/mid flag6 `:36661`/`:36948`, the deep flag2/flag3/flag4
/// `:37226-37260`, the deepest flag8 `:37585-37605`), then the band's
/// common rows. The port draws in that order (prefix + extras + common rows
/// in the `while (itemIndex == 0)` retry loop, `:36636-37967`, with the
/// tails in `stock_band_tails` and the voice row each iteration, F024 c0552)
/// and only does the slot-0 insert / extras SPLICE after — the extras land
/// right after the main/companions and before the band rows (B5), not at
/// the tail.
fn stock_chest(
    ev: &tr_core::worldgen::chest_stock::ChestSiteEvent,
    genned_wands: &mut bool,
    genned_shadow_key: &mut bool,
    genned_ram_rune: &mut bool,
    remix: bool,
    get_good: bool,
    anniversary: bool,
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
) -> Vec<Row> {
    let ctx = ev.ctx;
    // `raw_style` is the C# `chestStyle` ARGUMENT; the working `chest_style`
    // is the RESOLVED `num9` (`:36383-36397` + the errorWorld/dispatch
    // swaps). C# reads the argument at `:36435`/`:36439`/`:36480`/`:36505`/
    // `:36531`/`:37219`, and `num9` at `:36542-36613` and the tails.
    let raw_style = ev.chest_style;
    let chest_kind = ev.chest_tile_type;
    let y = ev.y;
    // `:36385-36393`: `flag15` — the `num9 = 1` default line (classic
    // `num7 >= worldSurface + 25`, remix `num7 < maxTilesY - 400`). The
    // `num10 > 0` disjunct at `:36390` always sees `num10 == 0` (`num10` is
    // only assigned at `:36398-36401`), so `num9 = flag15 ? 1 : 0`.
    let flag15 = if remix {
        y < ev.height - 400
    } else {
        (y as f64) >= ev.world_surface + 25.0
    };
    // `:36550-36557` (flag6 / living-tree): `chestTileType == 21 && num9 == 12`
    // with the anchor upper-left wall != 244 resets `num9 = 0; num10 = 0;
    // flag = true` (the main is discarded and the chest takes the plain-wood
    // surface arm). The core already applies the reset (`buried_chest.rs:405-411`);
    // the hook re-applies it for the direct sites and shims (F024 c0567).
    let living_tree_reset = chest_kind == 21 && ev.resolved_style == 12 && !ctx.living_tree;
    // `:36394-36397`: `chestStyle >= 0` sets `num9 = chestStyle`; a `-1`
    // argument keeps the flag15 default (0/1, never negative — c4768: the
    // direct sites pass the raw `-1` as `resolved_style`).
    let mut chest_style = if living_tree_reset {
        0
    } else if ev.resolved_style < 0 {
        if flag15 { 1 } else { 0 }
    } else {
        ev.resolved_style
    };
    // The placement core resolves the family mains in C# source order
    // (`:36459-36463` desert, `:36491-36503` ice, `:36534` hell; see
    // `buried_chest.rs`) and returns the pick in `ev.main_item`, so the hook
    // keeps the event main as-is instead of re-rolling it. Only the
    // living-tree reset (`:36555`) clears it.
    let main_item = if living_tree_reset { 0 } else { ev.main_item };
    // `GetDungeonLootAndChestStyle` (`:36216-36264`) is called ONLY from
    // `DungeonUtils.GenerateDungeonRegularChest` (`DungeonUtils.cs:350`), never
    // from `AddBuriedChest`; that cycle lives at the dungeon site
    // (`dungeon.rs::generate_regular_chest`) and its pick arrives as the
    // event's `main_item`. The hook must NOT run a second cycle (c4771/c4772:
    // the old `ctx.dungeon && raw_style != 0` heuristic also fired for
    // kind-467 / mainless dungeon-anchored chests and advanced the counter).
    // `flag11` (`:36588-36591`): a MAIN-based flag — `chestTileType == 21
    // && num9 != 0 && (num10 == 848 || num10 == 857 || num10 == 934)`. The
    // pyramid's chamber walls are SandstoneBrick 34 (`Pyramid :27726`), so
    // the wall-187 `ctx.pyramid` probe alone misses the faithful chamber;
    // the flag reads the caller's main (the Pharaoh double-roll), not the
    // walls. `num9 != 0` holds: the Pyramid caller passes style 1.
    // A10-0012 / `:36588-36621`: the flag is set BEFORE the noTraps swap
    // (`style 1, kind 21 -> style 4, kind 467`, `structures.rs:1689-1692`)
    // and survives it; a kind-467/style-4 event carrying a pyramid main is
    // that swapped pyramid chest (no other caller passes these mains).
    let flag11 = PYRAMID_CHEST.contains(&main_item)
        && ((chest_kind == 21 && chest_style != 0) || (chest_kind == 467 && chest_style == 4));
    // `flag12` (`:36592-36612`): `chestTileType == 21 && (num9 == 13 ||
    // num10 ∈ {159, 65, 158, 2219})` — the C# test runs on the PRE-retype
    // state. The placement core evaluates it in `buried_chest.rs` before the
    // remix retype (`:36595-36611`: the plain-remix sky chest becomes
    // crimson-43 wood or corrupt-467/style-3) and carries the resolved bit in
    // `ctx.flag12`; the direct kind-21 sites keep the argument test. A
    // synthetic direct 467/style-3/sky-main event therefore gets NO flag12
    // (C# never sets it on a 467 chest — c4855-c4858).
    let sky_main = SKY_ISLAND_CHEST.contains(&main_item);
    let flag12 = match chest_kind {
        21 => chest_style == 13 || sky_main,
        _ => ctx.flag12,
    };
    // `:36638-36643`: `(flag23 && (flag | flag6)) | flag11` — the flag11
    // disjunct FORCES the surface arm at any depth (the pyramid chamber
    // sits deep in the sand; its band rows are the surface consumables).
    // `flag` (`:36435-36437`) is `kind == 21 && (chestStyle == 0 ||
    // (chestStyle == -1 && num9 == 0))`. `num9` (`:36383-36396`) is the
    // RESOLVED style: `chestStyle` when >= 0, else 0 above the `flag15`
    // line and 1 below it (classic `num7 >= worldSurface + 25`; remix
    // `num7 < maxTilesY - 400`). The scatter sites pass -1, so a plain
    // natural surface chest has num9 == 0 and takes the SURFACE arm — the
    // old `chest_style == 0` test dropped every one of them into the MID
    // arm. A preset-main chest at surface depth (the sky houses, a
    // beach-band water chest) still has num9 == 1 / no style 0 and is NOT
    // flag/flag6/flag11, so it falls through to MID (`:36919`). The
    // errorWorld `num9` reroll (`:36402-36430`) is a secret-seed lane the
    // event does not carry (a02-BC1-5 residual).
    // `:36435-36438`: the plain-wood loot `flag`, gated on `chestTileType ==
    // 21 && (chestStyle == 0 || (chestStyle == -1 && num9 == 0))`. The
    // placement path hands the RESOLVED value (`plain_wood`, drain
    // `a02-BC1-5`); the fallback reads the resolved `chest_style` (`num9`)
    // for the direct sites whose `resolved_style` is still the `-1` argument.
    // `:36556`: the living-tree reset arms the plain-wood loot flag too
    // (`flag = true`), so the reset chest takes the surface arm (`:36643`).
    let flag0 = ev.plain_wood.unwrap_or_else(|| {
        chest_kind == 21 && (raw_style == 0 || (raw_style == -1 && chest_style == 0))
    }) || living_tree_reset;
    // The band's deep disjunct (`:37219`: `chestStyle == 7 || chestStyle ==
    // 14`) reads the ARGUMENT style, which the desert arm below must not
    // overwrite for the band test.
    let band_style = raw_style;
    // The caller-preset mains (the C# sites pass `mainItemInChest` before
    // `AddBuriedChest`): EVERY `num10 > 0` chest takes the special-slot arm
    // and skips the band weapon rolls (W4-c33 census: the old whitelist
    // let a preset-main chest inside a dungeon/ice/desert probe roll the
    // weapon ladder AND overwrite its main with a family roll).
    let preset_main = main_item != 0;
    // B8 + F2 + a09-CG03-3: the EFFECTIVE `flag3`/`flag2`, resolved where the
    // C# resolves them — BEFORE the band (`:36439`/`:36480`). Their tile
    // probes require `num10 == 0` at that point, so a caller-preset main (or
    // the desert arm's own main) must not also light them; their style
    // disjuncts (`467:10` for flag3; `21:11`/`467:24` for flag2) fire
    // regardless of `num10`. The desert tile probe carries the C#'s
    // `IsUndergroundDesert` guards (`:36171-36197`): `num7 <= maxTilesY - 205`
    // (`:36439`), `y >= worldSurface`, the remix `y <= rockLayer` cap and the
    // positional wall read `ctx.desert` (F024 c0558/c0565; the x 15-85% band
    // and ±15 scan live in `tr-core::context_at` — see the report). The
    // desert-arm-first ordering mirrors the C#: desert sets `num10`, so the
    // later ice tile probe fails when both probes match.
    // `:36439-36448`: the desert arm also RETYPES the working chest
    // (`num9 = 10; chestTileType = 467`, restored to 21/42 only for the
    // `flag16` anniversary style-42 branch) BEFORE flag2/flag4/flag8/flag12
    // read the kind/style (c4787/c4788/c4789). The dungeon site's cycle
    // (`DungeonUtils.cs:350`) hands a nonzero `mainItemInChest`, so a resolved
    // dungeon main (`main_item != 0`) blocks the tile probe.
    // `flag` and `flag3`'s `chestStyle == 42` test keep the pre-arm style.
    let flag16 = remix && get_good;
    let flag19 = chest_kind == 21;
    // The core draws the desert (`:36459`) and ice (`:36491`) mains at their
    // C# position and returns the pick as the event's `main_item`; recognise
    // those picks so the family flags still classify a resolved chest.
    let desert_resolved = matches!(main_item, 4056 | 4055 | 4262 | 4263 | 4061 | 4062 | 4276);
    // A10-0001 + A10-0040 / `WorldGen.cs:36480-36504`: the ice arm's 1/20
    // Extractinator 997 override (`:36496-36499`) and its getGoodWorld 52
    // override (`:36500-36503`) are resolved ice mains too — the core returns
    // them in `main_item` when the arm fired and the C# writes them as the
    // chest main (`:36647`), so the hook must neither re-roll `ice_chest_main`
    // (extra `Next(7)`/`Next(20)` draws) nor drop `flag2`. The arm counts as
    // fired when `ctx.flag2` comes back from the placement core, on the arm's
    // style pairs (`21:11`/`467:24`), on the `num9 = 11` it sets on a kind-21
    // chest (`:36483-36486`), or on the `num9 = 34` it keeps on a
    // Drunk+Anniversary raw style-34 kind-21 ice house (`:36487-36490`). A
    // preset 997 on another style (the style-17 water chest) and a non-ice 52
    // (the other getGood arms: 4/8/10/12/17/32) stay outside: their arm never
    // fired, so they neither light `flag2` nor skip the ice re-roll.
    let ice_arm = ctx.flag2
        || (chest_kind == 21
            && (raw_style == 11
                || chest_style == 11
                || (raw_style == 34 && chest_style != 0)))
        || (chest_kind == 467 && raw_style == 24);
    let ice_997 = main_item == EXTRACTINATOR && ice_arm;
    let ice_52 = main_item == GET_GOOD_ITEM && ice_arm;
    let ice_resolved = ice_997
        || ice_52
        || matches!(main_item, 670 | 724 | 950 | 1319 | 725 | 987 | 1579 | 6153);
    let desert_probe = main_item == 0
        && y <= ev.height - 205
        && (y as f64) >= ev.world_surface
        && !(remix && (y as f64) > ev.rock_layer)
        && ctx.desert;
    // A10-0013 / `:36439-36463`: the desert arm sets `flag3` BEFORE its
    // getGoodWorld override rewrites `num10` to 52, so the resolved pick 52
    // on the kind-467/num9-10 output is still the desert arm (`ctx.flag2`
    // excludes an errorWorld-rolled 10 followed by the ice probe).
    let flag3 = (chest_kind == 467 && raw_style == 10)
        || (chest_kind == 21 && raw_style == 42 && flag16)
        || desert_resolved
        || desert_probe
        || (main_item == GET_GOOD_ITEM && chest_kind == 467 && chest_style == 10 && !ctx.flag2);
    let mut chest_kind = chest_kind;
    // The desert arm overwrites `num10` with its own desert pick; a
    // core-resolved pick already rides `main_item` (the core drew it), while
    // a mainless or preset-main style-arm event rolls it in `main_pick`
    // below (C# assigns `num10` unconditionally in the arm, `:36439-36459`).
    // `flag11` (`:36588`) and `flag12` (`:36592`) are evaluated AFTER the
    // desert retype in the C#; with the kind at 467 (or 21 / num9 42 for the
    // anniversary branch) neither can hold once the desert arm fired.
    let flag11 = flag11 && !flag3;
    let flag12 = flag12 && !flag3;
    if flag3 {
        chest_kind = if flag16 && raw_style == 42 && flag19 { 21 } else { 467 };
    }
    // `:36550-36565` (`flag6`): `kind == 21 && num9 == 12` with the anchor
    // wall-244 probe (`ctx.living_tree`); a wall-244 anchor of another
    // kind/style is NOT flag6 (F024 c0567; c4780/c4781).
    let flag6 = chest_kind == 21 && chest_style == 12 && ctx.living_tree;
    // `:36638-36643` -> `:36919` -> `:37219` -> `:37578`: the C# else-if
    // chain from the `flag23` anchor (classic `y < worldSurface + 25`, remix
    // `y >= (rockLayer + (maxTilesY - 350) * 2) / 3.0`). Surface needs
    // `(flag23 && (flag || flag6)) | flag11`; a surface-band event failing it
    // falls through to the Mid arm, and a remix event at `y >= height - 250`
    // fails Mid's `y < height - 250` bound and takes Deep/Deepest instead of
    // being forced to Mid (c4782/c4783/c4784/c4786). `ev.band` is kept for
    // the synthetic non-surface events.
    let flag23 = if remix {
        (y as f64)
            >= tr_core::worldgen::chest_stock::remix_surface_boundary(ev.rock_layer, ev.height)
    } else {
        (y as f64) < ev.world_surface + 25.0
    };
    let band = if flag11 || (flag23 && (flag0 || flag6)) {
        Band::Surface
    } else if flag23 || ev.band == Band::Surface {
        if (!remix && (y as f64) < ev.rock_layer)
            || (remix && (y as f64) > ev.rock_layer && y < ev.height - 250)
        {
            Band::Mid
        } else if y < ev.height - 250 || (remix && matches!(band_style, 7 | 14)) {
            Band::Deep
        } else {
            Band::Deepest
        }
    } else {
        ev.band
    };
    let flag2 = (chest_kind == 21 && raw_style == 11)
        || (chest_kind == 467 && raw_style == 24)
        || ctx.flag2
        || ice_resolved
        || (main_item == 0 && !flag3 && ctx.ice);
    // `:36505` (flag4): the jungle family — kind 21 style 10,
    // `((chestStyle == 8 || chestStyle == 29) && dualDungeons)`,
    // `(chestStyle == 29 && flag18)`, `(467, 11) && flag18`, or one of the
    // four jungle chest mains. `flag18 = notTheBees && tenthAnniversary`
    // (`:36433`). The style arms read the `chestStyle` ARGUMENT; the `num10`
    // main arms are kind-agnostic. The test is style/main based, NOT a
    // jungle-grass probe.
    let flag18 = ev.not_the_bees && anniversary;
    let flag4 = (chest_kind == 21
        && (raw_style == 10
            || ((raw_style == 8 || raw_style == 29) && ev.dual_dungeons)
            || ((raw_style == 29) & flag18)))
        || ((chest_kind == 467 && raw_style == 11) & flag18)
        || matches!(main_item, 211 | 212 | 213 | 753);
    // `:36531-36541` (flag8): `chestTileType == 21 && (chestStyle == 4 ||
    // (num7 > maxTilesY - 205 && num10 == 0))` — the hell family. It runs
    // AFTER the desert (`:36439`) and ice (`:36480`) arms, both of which SET
    // `num10`; `num10 == 0` here is therefore false once a family arm fired.
    // F024 c0562: the core resolved the hell arm's `num10` (the event's
    // `main_item` is `GenVars.hellChestItem[GenVars.hellChest]`), so the
    // depth disjunct recognises the resolved hell pick (`is_hell_main`) as
    // well as the synthetic mainless event. A preset non-hell main at the
    // deepest band is NOT flag8. The `chestTileType == 21` gate covers BOTH
    // disjuncts — the noTraps gold→mahogany swap sets style 4 on kind 467.
    // `:36531` reads the PRE-reset `num10` (the living-tree reset at
    // `:36550-36557` runs after flag8): a style-12 preset-main chest is not
    // flag8 even at hell depth, so the gate tests `ev.main_item`.
    // A10-0013 / `:36531-36540`: the hell arm sets `flag8` and `num9 = 4`
    // before the getGoodWorld override turns `num10` into 52; a hell-depth
    // chest whose resolved `num9` is 4 with the 52 main is that arm.
    let flag8 = chest_kind == 21
        && (raw_style == 4
            || (ev.hell
                && !flag3
                && !flag2
                && (ev.main_item == 0
                    || is_hell_main(ev.main_item)
                    || (chest_style == 4 && main_item == GET_GOOD_ITEM))));
    // `:36533-36536`: the hell arm overwrites `num9 = 4` (and `num10`, the
    // resolved `main_pick` below) BEFORE the later flag gates read them
    // (`:36542-36612`): inside the hell band a style-16 temple / style-13 sky
    // / style-12 tree chest becomes the style-4 hell chest, so flag13,
    // flag12, flag6 and flag11 are false and the style rows/tails see 4.
    let (flag11, flag12, flag6) = if flag8 {
        (false, false, false)
    } else {
        (flag11, flag12, flag6)
    };
    let chest_style = if flag8 { 4 } else { chest_style };
    // The family arms SET `num10` before the band in the C#. A7-20 + this
    // task: pick that main (and its prefix) before `stock_band`, and pass
    // `has_main` so the band takes the `num10 > 0` arm: no phantom weapon
    // row, and the living-tree/flag5/flag12 extras fire (A7-5). The 939
    // override (`:36613`) fires on `num10 == 0` for `21:15` OR `467:2`,
    // like the C# (a09-CG03-4).
    // The IsDungeon family-suppression gate is gone (c4772): the C# family
    // arms (`:36439`/`:36480`/`:36505`/`:36531`) carry NO `IsDungeon` gate —
    // only `flag9`/the kinds' tails read the dungeon context.
    let family_main = flag3
        || flag2
        || flag8
        || (((chest_kind == 21 && chest_style == 15)
            || (chest_kind == 467 && chest_style == 2))
            && main_item == 0);
    // `:36542-36574`: flag5 (water style 17), flag6 (living-tree style 12,
    // already `flag6`), flag7 (mushroom style 32) — the RESOLVED kind/style
    // after the earlier arms (an ice `num9 = 11` or hell `num9 = 4` arm
    // rewrote it in the C#, so they do not also light).
    let flag5_good = chest_kind == 21 && chest_style == 17 && !flag2 && !flag8;
    let flag6_good = flag6 && !flag2 && !flag8;
    let flag7_good = chest_kind == 21 && chest_style == 32 && !flag2 && !flag8;
    // `:36531-36541`: the hell arm's `num10 = GenVars.hellChestItem[GenVars.hellChest]`
    // overwrites any preset main (`:36534`). The core resolves the exact pick
    // into `main_item` (`is_hell_main`); a synthetic mainless or non-hell
    // preset event takes the table head 274 (index 0 of both the classic and
    // remix tables) rather than the 939 water override (`:36613` requires
    // `num10 == 0`).
    let hell_pick = if is_hell_main(main_item) { main_item } else { HELL_CHEST[0] };
    // A core-resolved `:36537` getGood override (52) wins over the hell pick.
    let flag8_overwrites_preset =
        flag8 && main_item != 0 && main_item != GET_GOOD_ITEM && !is_hell_main(main_item);
    // `:36439` (`467:10` / `21:42 & flag16`), `:36480` (`21:11` / `467:24`)
    // and `:36531` (`21:4`) assign `num10` UNCONDITIONALLY — a preset main on
    // one of those style arms is overwritten by the arm's own pick (the
    // `num10 == 0` probes never light on a preset main, so only the style
    // disjuncts reach here with `main_item != 0`). A core-resolved pick
    // (`*_resolved`, hell pick, or getGood 52) rides `main_item` unredrawn.
    let family_overwrites_preset = flag8_overwrites_preset
        || (flag3 && main_item != 0 && main_item != GET_GOOD_ITEM && !desert_resolved)
        || (flag2 && main_item != 0 && main_item != GET_GOOD_ITEM && !ice_resolved);
    // The main ITEM (`num10`) is resolved BEFORE the retry loop (the C#
    // family arms assign `num10` before `PlaceChest`, `:36439-36541`); its
    // `Prefix(-1)` is rolled inside the loop at the top of the band arm
    // (`:36648`/`:36929`/`:37224`/`:37583`) and repeats with it (F024 c0552).
    let mut main_pick: Option<u16> = if main_item != 0 && !family_overwrites_preset {
        // The remaining mains — the jungle family's `GetNextJungleChestItem`
        // pick (`:17219-17220`), the Pyramid's Pharaoh double-roll
        // (`:28131-28152`), the Water Chests (style 17, `:17252`/`:17287-17316`),
        // the sky-house cycle (`:80746-80766`), the spider-cave web chest's
        // 939 (`:17412`), the core-resolved desert/ice/hell picks (F024 c0562)
        // and a core-resolved getGood 52.
        Some(main_item)
    } else if family_main {
        // The desert/ice family mains (`:36459`/`:36491`), the style-4 hell
        // pick (`:36534`) or the style-15 web-chest 939 override (`:36197` —
        // it only fires on `num10 == 0`, i.e. after the desert/ice/hell arms
        // all failed). F8: the C# evaluates the arms in SOURCE order so a
        // later match overwrites an earlier one (hell > ice > desert); the
        // desert arm flips the kind to 467, which blocks the later hell
        // `kind == 21` gate, so a fired desert pick is final; the ice pick is
        // not. Draw each true flag in order and keep the last write; a
        // core-resolved pick rides `main_item` without a second draw.
        let mut picked: Option<u16> = None;
        if flag3 {
            picked = Some(if desert_resolved {
                main_item
            } else {
                desert_chest_main(
                    rng,
                    deep_desert_chest_bounds(ctx.desert_hive_high, ctx.desert_hive_low, y),
                    get_good,
                    anniversary,
                )
            });
        }
        if flag2 {
            picked = Some(if ice_resolved {
                main_item
            } else {
                ice_chest_main(rng, remix, get_good, anniversary)
            });
        }
        // `:36533-36534`: the hell arm assigns the shuffled table's pick —
        // the core-resolved main rides the event (above); a synthetic
        // mainless hell event takes the table head 274 instead of the 939
        // water override (`:36613` requires `num10 == 0`).
        if flag8 {
            picked = Some(hell_pick);
        }
        Some(picked.unwrap_or(UNDERWATER_ITEM))
    } else {
        None
    };
    // `:36526`/`:36537`/`:36545`/`:36561`/`:36570`: the remaining getGoodWorld
    // overrides — each true arm consumes `Next(num)` (`num = 15`, tripled on a
    // tenth-anniversary world, `:36300-36304`) and replaces `num10` with 52 on
    // 0, in C# source order (flag4, flag8, flag5, flag6, flag7). The burial
    // core (`buried_chest.rs`) now draws these inside the placement loop before
    // `PlaceChest` and returns the resolved `main_item`; only the direct sites
    // (no `plain_wood`, i.e. not the burial path) still draw them here. A
    // core-resolved 52/hell/desert/ice main must not be re-rolled.
    if ev.plain_wood.is_none() {
        for arm in [flag4, flag8, flag5_good, flag6_good, flag7_good] {
            if arm && get_good {
                let num = GET_GOOD_DENOMINATOR * if anniversary { 3 } else { 1 };
                if next(rng, num) == 0 {
                    main_pick = Some(GET_GOOD_ITEM);
                }
            }
        }
    }
    // The getGood override above can turn a mainless arm into the 52 main —
    // fold `main_pick` into `has_main` so `stock_band_rows` stays off the
    // weapon ELSE branch.
    let has_main = preset_main || family_main || main_pick.is_some();
    // F024 c0552: the C# wraps the whole stocking body in
    // `while (itemIndex == 0)` (`:36636-37967`): a pass that writes zero
    // items repeats and re-draws (main Prefix(-1), the `num10 > 0` extras,
    // the band arm, the tails when count > 0, and the voice row).
    loop {
        // The main row and its `Prefix(-1)` — the C# writes `SetDefaults(num10);
        // Prefix(-1); itemIndex++` at the top of the band arm.
        let mut main_row: Option<Row> = None;
        if let Some(item) = main_pick {
            let mut row = Row::plain(item);
            roll_prefix_on(rng, &mut row);
            main_row = Some(row);
        }
        // The `num10 > 0` family extras, in the C# order BEFORE the band's
        // common rows: the surface arm's flag6 (`:36661-36682`), the mid arm's
        // flag6 (`:36948-36970`), the deep arm's flag2/flag3/flag4
        // (`:37226-37260`). The deep arm only — the mid band has NO flag2/3/4
        // rows (the old `band != Surface && band != Deepest` wrongly admitted
        // Mid and drew them there).
        let mut extra_rows: Vec<Row> = Vec::new();
        if band == Band::Surface {
            // `flag6` (`:36550-36565`): `kind == 21 && num9 == 12` with the
            // wall-244 probe (`ctx.living_tree`); a plain living-tree wall
            // with another style is NOT flag6 (F024 c0567).
            if has_main && chest_kind == 21 && chest_style == 12 && ctx.living_tree {
                draw_living_tree_extras(rng, &mut extra_rows);
            }
            // `:36683-36687`: a tenth-anniversary pyramid chest appends the
            // Pharaoh'sMask 848 / Pharaoh'sRobe 866 pair after the flag6 extras.
            if anniversary && flag11 {
                extra_rows.push(Row::plain(848));
                extra_rows.push(Row::plain(866));
            }
        } else if band == Band::Mid {
            // `:36948-36970`: the same three flag6 rows, inside the mid arm's
            // `num10 > 0` block (A7-7), same kind/style/wall gate.
            if has_main && chest_kind == 21 && chest_style == 12 && ctx.living_tree {
                draw_living_tree_extras(rng, &mut extra_rows);
            }
        } else if band == Band::Deep {
            // `:37226-37260`: flag2/flag3/flag4 sit inside the C#'s
            // `num10 > 0` arm (`:37221-37260`) — a mainless chest takes the
            // ELSE weapon branch and draws none of them (F024 c0559). Their
            // tile probes require `num10 == 0` at `:36480`/`:36439` (F2); the
            // EFFECTIVE pre-band flags encode both.
            if has_main {
                if flag2 && next(rng, 5) == 0 {
                    extra_rows.push(Row::plain(3199));
                }
                // B6: flag3 is the `(467, 10)` style pair or the desert probe,
                // not the wall-63 mahogany probe (`WorldGen.cs:36439`).
                if flag3 {
                    if next(rng, 7) == 0 {
                        extra_rows.push(Row::plain(4346));
                    }
                    if next(rng, 15) == 0 {
                        extra_rows.push(Row::plain(4066));
                    }
                }
                if flag4 {
                    // The once-per-world living-wood wands (`GenVars.gennedLivingMahoganyWands`
                    // — the sweep's state, the vanilla fairness flag) then the two
                    // 1/10 rows.
                    if !*genned_wands || next(rng, 5) == 0 {
                        *genned_wands = true;
                        extra_rows.push(Row::plain(3360));
                        extra_rows.push(Row::plain(3361));
                    }
                    if next(rng, 10) == 0 {
                        extra_rows.push(Row::plain(4426));
                    }
                    if next(rng, 10) == 0 {
                        extra_rows.push(Row::plain(5525));
                    }
                }
            }
        }
        let mut rows = stock_band_rows(
            band,
            &ctx,
            chest_style,
            chest_kind,
            flag12,
            flag2,
            flag3,
            flag4,
            has_main,
            y,
            ev.lava_line,
            ev.world_surface,
            ev.rock_layer,
            flag8,
            remix,
            anniversary,
            ev.rainbow,
            ev.vampire,
            ev.silver_is_tungsten,
            &ev.ore_tiers,
            genned_shadow_key,
            genned_ram_rune,
            rng,
        );
        // The slot-0 insert (visible order, after the band rows) — the main plus
        // its C# companions. The prefix was already rolled above.
        let mut main_rows = 0usize;
        if let Some(row) = main_row {
            let main_kind = row.kind;
            rows.insert(0, row);
            main_rows += 1;
            // The `num10 > 0` companions belong to the ARM's own shape, not to
            // `flag11` (F369 c0560/c0561; the old gate read `flag11` for the
            // 848 case and ran the 832 case on every band):
            //   surface `:36650-36660`: `switch (num10)` — `case 848` writes
            //     the Pharaoh'sRobe 866 at slot 1 (`:36652-36655`), `case 832`
            //     writes the LeafWand 933 at slot 1 (`:36656-36659`), both
            //     right after the main with no `Prefix(-1)`;
            //   mid `:36923-36927`: `if (num10 == 832)` writes the LeafWand
            //     933 BEFORE the main (slot 0); there is no 848 case there;
            //   deep/deepest: neither `num10 > 0` arm has a companion case.
            if band == Band::Surface {
                if main_kind == 848 {
                    rows.insert(1, Row::plain(PHARAOHS_ROBE));
                    main_rows += 1;
                }
                if main_kind == 832 {
                    rows.insert(1, Row::plain(933));
                    main_rows += 1;
                }
            } else if band == Band::Mid && main_kind == 832 {
                rows.insert(0, Row::plain(933));
                main_rows += 1;
            }
        }
        // B5: the family extras splice in right after the main (+ its C#
        // companions) and before the band's common rows — the C# writes them at
        // `:36661`/`:36948`/`:37226`, not after the band tail. Without a main
        // (the extra's gate implies one in the C#) keep the legacy append.
        if !extra_rows.is_empty() {
            let at = if main_rows > 0 { main_rows } else { rows.len() };
            for (offset, row) in extra_rows.into_iter().enumerate() {
                rows.insert(at + offset, row);
            }
        }
        // `if (itemIndex > 0 && chestTileType == 21)` (`:37800`) / `== 467`
        // (`:37887`): the tails run only after a non-empty band arm (main +
        // companions + extras + common rows) and only for the two chest kinds.
        if !rows.is_empty() && matches!(chest_kind, 21 | 467) {
            stock_band_tails(
                rng,
                &mut rows,
                &ctx,
                chest_style,
                chest_kind,
                flag2,
                flag4,
                flag12,
                get_good,
            );
        }
        // `:37949-37954`: rainbowStuff adds the 1260 row to a locked-biome
        // main chest; `:37955-37957`: the vampireSeed 1/4 5597 row (gated by
        // !flag9/!flag13/!flag12/!flag8).
        if ev.rainbow
            && main_pick.is_some_and(|m| matches!(m, 1156 | 1571 | 1569 | 1572 | 4607))
        {
            let mut row = Row::plain(1260);
            roll_prefix_on(rng, &mut row);
            rows.push(row);
        }
        if ev.vampire
            && !flag9(&ctx, chest_kind, chest_style)
            && !(chest_kind == 21 && chest_style == 16)
            && !flag12
            && !flag8
            && next(rng, 4) == 0
        {
            rows.push(Row::plain(5597));
        }
        // `:37959-37966`: the voice row (normal 1/12, else the vampireSeed
        // monster voice 1/12) is drawn on every iteration.
        draw_voice_row(rng, &mut rows, ev.vampire);
        if !rows.is_empty() {
            return rows;
        }
    }
}

/// S1-A-4: the gen-time stocking driver — the hook the app hands to
/// `tr_core::worldgen::generate_with_chest_stock`. One per world; owns the
/// once-per-world state the C# keeps in `GenVars`/the stocking statics (the
/// flag4 `gennedLivingMahoganyWands`, the dungeon cycle, the flag9
/// fairness flags) and returns the rolled rows per event; the placement site
/// writes them into `World.chests`. The hell table (`GenVars.hellChestItem`)
/// is the core's Reset shuffle (`tr-core`), and its pick rides each event's
/// `main_item` (F024 c0562) — no seed re-shuffle lives here.
pub(crate) struct ChestStock {
    genned_wands: bool,
    /// `GenVars.generatedShadowKey` / `generatedRamRune` (`:36973-36985` /
    /// `:37274-37286`): the flag9 ladder's once-per-world fairness grants
    /// (W4-c33 census).
    genned_shadow_key: bool,
    genned_ram_rune: bool,
    /// The world's Remix flag (`:36492-36495`/`:36729`): the ice SnowballCannon →
    /// IceBow swap, the surface 3069 → 517 pick, the deep flag24 lava-charm
    /// window (`:37299-37302`) and the dungeon style-2 2623 (`:36233-36240`).
    remix: bool,
    /// `Main.getGoodWorld` (`getGoodWorldGen`) and `Main.tenthAnniversaryWorld`
    /// (`tenthAnniversaryWorldGen`) — the `AddBuriedChest` getGoodWorld gate
    /// (`:36460`/`:36500`; `num = 15`, tripled on the anniversary world,
    /// `:36300-36304`; F369 c0551). Production resolves both from the world's
    /// seed flags (`SeedFlags::FOR_THE_WORTHY` / `TENTH_ANNIVERSARY`):
    /// `ChestSiteEvent` carries them and [`stock`](Self::stock) ORs them with
    /// these fields (the test shims mirror it from `w.seeds`).
    get_good: bool,
    anniversary: bool,
}

impl ChestStock {
    pub(crate) fn new(_seed: u64, remix: bool) -> Self {
        Self {
            genned_wands: false,
            genned_shadow_key: false,
            genned_ram_rune: false,
            remix,
            get_good: false,
            anniversary: false,
        }
    }

    /// One event = one stocked chest. The rows become the chest's slots
    /// (in order — the save's implicit-air compression keeps them packed,
    /// `save::ChestRecord`'s shape).
    fn stock(
        &mut self,
        ev: &tr_core::worldgen::chest_stock::ChestSiteEvent,
        rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
    ) -> Vec<ChestItem> {
        let rows = stock_chest(
            ev,
            &mut self.genned_wands,
            &mut self.genned_shadow_key,
            &mut self.genned_ram_rune,
            self.remix,
            self.get_good || ev.get_good,
            self.anniversary || ev.anniversary,
            rng,
        );
        rows.into_iter()
            .map(|row| ChestItem {
                stack: row.count.max(1) as i32,
                kind: row.kind,
                prefix: row.prefix as u8,
            })
            .collect()
    }
}

/// The hook closure for the generation call: `Some(&mut hook)` into
/// `generate_with_chest_stock` with a [`ChestStock`] captured.
pub(crate) fn chest_stock_hook(
    seed: u64,
    remix: bool,
) -> impl FnMut(
    &tr_core::worldgen::chest_stock::ChestSiteEvent,
    &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
) -> Vec<ChestItem> {
    let mut stock = ChestStock::new(seed, remix);
    move |ev: &tr_core::worldgen::chest_stock::ChestSiteEvent,
          rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand| {
        stock.stock(ev, rng)
    }
}

/// The tenth-anniversary chest good-prefix sweep hook
/// (`WorldGen.ImproveAllChestContents`, `WorldGen.cs:24987-25005` with
/// `GiveItemGoodPrefixes` `:25007-25029` and `PrefixItemFromOptions`
/// `:25031-25051`) — the `tr-app` side of the
/// `ChestPrefixSweepHook` seam. `finish_tenth_anniversary_world` calls it at
/// `WorldGen.cs:24547-24550` on the FinalCleanup `genRand` stream when
/// `!getGoodWorldGen` (`!FOR_THE_WORTHY`): the C# `Main.chest[0..8000]` ×
/// `0..chest.maxItems` walk over the live records, empty/air slots skipped
/// (`:24999`). The item/prefix tables live here, so this is the hook the app
/// hands to `generate_with_chest_sweep` / `generate_with_progress_and_sweep`.
pub(crate) fn chest_prefix_sweep_hook() -> impl FnMut(
    &mut [ChestRecord],
    &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
) {
    move |records: &mut [ChestRecord],
          rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand| {
        for rec in records.iter_mut().take(8000) {
            for item in rec.slots.iter_mut() {
                if item.kind == 0 || item.stack <= 0 {
                    continue;
                }
                let mut slot = ItemSlot {
                    kind: item.kind,
                    name: crate::registry::name(item.kind),
                    count: item.stack as u32,
                    prefix: item.prefix as u16,
                };
                give_item_good_prefixes(&mut slot, rng);
                item.prefix = slot.prefix as u8;
            }
        }
    }
}

/// The stocking-arms' test shim — the driver over a synthetic event with the
/// anchor resolved the way the placement sites do (`context_at` + `band_for_remix`
/// + the production hell gate `floor_y > height - 205`). `(x, y)` is the
/// chest's TOP-LEFT, exactly as `stock_placed_chest` receives it; the probes
/// read the floor cell `(x + 1, y + 2)` (a09-CG07-7). `main_item` rides the
/// site-side rolls (the jungle/sky cycles moved to `GenVars`, S1-A-4). The
/// `_hell` argument is kept for the existing call sites but ignored: the gate
/// is derived from the world like `stock_anchor` / `stock_placed_chest`.
#[cfg(test)]
fn stock_chest_at(
    stock: &mut ChestStock,
    w: &World,
    x: i32,
    y: i32,
    _hell: bool,
    chest_style: i32,
    chest_kind: u16,
    main_item: u16,
    rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
) -> Vec<ChestItem> {
    // a09-CG07-7: mirror `stock_placed_chest` — the caller passes the chest's
    // TOP-LEFT `(x, y)`; the world probes read the FLOOR cell `(x + 1, y + 2)`.
    let floor_y = y + 2;
    let ctx = tr_core::worldgen::chest_stock::context_at(w, x + 1, floor_y);
    let ev = tr_core::worldgen::chest_stock::ChestSiteEvent {
        x,
        y: floor_y,
        chest_style,
        resolved_style: chest_style,
        chest_tile_type: chest_kind,
        main_item,
        not_near_other_chests: false,
        hell: floor_y > w.height - 205,
        plain_wood: None,
        ctx,
        band: tr_core::worldgen::chest_stock::band_for_remix(
            floor_y,
            w.world_surface,
            w.rock_layer,
            w.height,
            stock.remix,
            chest_style,
        ),
        world_surface: w.world_surface,
        rock_layer: w.rock_layer,
        height: w.height,
        lava_line: w.lava_line,
        silver_is_tungsten: w.ore_tiers.silver == 168,
        ore_tiers: w.ore_tiers,
        get_good: w.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        anniversary: w.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
        rainbow: false,
        vampire: false,
        not_the_bees: false,
        dual_dungeons: false,
    };
    stock.stock(&ev, rng)
}

/// M6-SAVE-1b: the save's v7 chest records (`save::load`, `SaveChests`'s
/// write-side twin `WorldFile.cs:1606-1676`) as a seed store for
/// [`merge_store`] — the load half of `App::save_world`'s record build.
///
/// `LoadChests` (`WorldFile.cs:2754-2839`) reads x/y/name/maxItems and the
/// slots of every record and never reads a tile, so this seam creates a
/// chest for every record and only drops DUPLICATE `(x, y)` entries
/// (`:2815-2830`, the first kept, A09-0394: the survivor's coords key is
/// deleted by `Chest.RemoveChest`, so it is marked `unfindable`) — no
/// anchor/tile cull on load. The 2x2
/// `active && Main.tileContainer` cull is the save side's (`SaveChests`,
/// `:1642-1663`), mirrored by `chest::destroy_invalid_anchors` before a
/// write. `FixAgainstExploits` → `Chest.FixLoadedData` only runs
/// `Item.FixAgainstExploit` per slot — no anchor/tile read exists.
///
/// Deviation: the vanilla writes a fixed `maxItems` (40) slots per chest; the
/// port keeps the store's implicit-air compression (trailing airs dropped,
/// interior airs explicit) — `save::ChestRecord`'s documented shape, which the
/// open path materializes into the 40-slot window anyway.
pub(crate) fn store_from_records(
    _world: &World,
    records: &[ChestRecord],
) -> Vec<crate::chest::WorldChest> {
    let mut out: Vec<crate::chest::WorldChest> = Vec::with_capacity(records.len());
    // `LoadChests` (`WorldFile.cs:2815-2830`): duplicates by `(x, y)` are
    // removed, the first occurrence kept (`list.Contains(item2)` →
    // `Chest.RemoveChest(l)`). A09-0394: `RemoveChest` (`Chest.cs:128-136`)
    // also deletes `_chestsByCoords[(x, y)]` — the key `Chest.Assign`
    // attached to the FIRST (surviving) chest — so `FindChest` misses the
    // survivor; it is marked `unfindable` (the `.wld` twin of
    // `chest::drop_duplicate_positions`).
    let mut first_at: std::collections::HashMap<(i32, i32), usize> =
        std::collections::HashMap::with_capacity(records.len());
    for rec in records {
        let at = (rec.x, rec.y);
        if let Some(&first) = first_at.get(&at) {
            out[first].unfindable = true;
            continue;
        }
        let slots = rec
            .slots
            .iter()
            .map(|item| {
                if item.stack <= 0 {
                    EMPTY_SLOT
                } else {
                    ItemSlot {
                        kind: item.kind,
                        // `Item.SetDefaults`'s registry name — the store's
                        // items are registry-named (`chest::set_chest_slot`).
                        name: crate::registry::name(item.kind),
                        count: item.stack as u32,
                        prefix: item.prefix as u16,
                    }
                }
            })
            .collect();
        first_at.insert(at, out.len());
        out.push(WorldChest {
            tile: (rec.x, rec.y),
            slots,
            // M6-SAVE-1 phase 3's fold: the name and the slot count ride the
            // entity (`WorldFile.cs:1641-1642` writes both per chest); the
            // implicit-air store still reads back through the 40-slot window.
            name: rec.name.clone(),
            max_items: rec.max_items.max(1) as usize,
            ..Default::default()
        });
    }
    // `LoadWorld_LastMinuteFixes` -> `FixAgainstExploits:1890-1895` ->
    // `Chest.FixLoadedData` (`Chest.cs:3698-3705`) -> `Item.FixAgainstExploit`
    // (`Item.cs:41680-41695`): the tr-app half (maxStack clamp + unrollable
    // prefix reset) runs on the `.trwld` store too, exactly like `from_wld`.
    // tr-core's `read_chests_v7` only runs the banned-kind arm.
    crate::chest::fix_loaded_data(&mut out);
    out
}

/// `TenthAnniversaryWorldInfo`'s good-prefix tables
/// (`WorldGen.cs:3732-3740`) — the static cctor's five arrays.
const GOOD_PREFIX_ACCESSORY: &[u16] = &[65, 68, 72, 76];
const GOOD_PREFIX_MELEE: &[u16] = &[81, 59, 57];
const GOOD_PREFIX_RANGED: &[u16] = &[82, 57, 60];
const GOOD_PREFIX_MAGIC: &[u16] = &[83, 57, 60];
const GOOD_PREFIX_SUMMONER: &[u16] = &[85, 59, 95, 96, 97];

/// `WorldGen.ImproveAllChestContents` (`:24987-25005`) with
/// `GiveItemGoodPrefixes` (`:25007-25029`) and `PrefixItemFromOptions`
/// (`:25031-25051`): the tenth-anniversary world's chest sweep — every stocked
/// item takes one of its class's "good" prefixes when the roll allows it.
///
/// The C# walks `Main.chest[0..8000]` during worldgen, called from
/// `FinishTenthAnniversaryWorld` (`WorldGen.cs:24547-24550`,
/// `!getGoodWorldGen`). Production runs the same sweep through
/// [`chest_prefix_sweep_hook`] (the `ChestRecord` twin wired into
/// `finish_seeds.rs::finish_tenth_anniversary_world` at `:24549` on the
/// FinalCleanup `genRand` stream); this `WorldChest` helper is the unit-test
/// shape over the load-time records. It does NOT ride the load seam (B9: the
/// old doc claimed it did, but nothing invokes it there and the stocking rolls
/// at generation time, not at load).
pub(crate) fn improve_all_chest_contents(chests: &mut [WorldChest], rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand) {
    for chest in chests.iter_mut() {
        for slot in chest.slots.iter_mut() {
            if slot.kind == 0 {
                continue;
            }
            give_item_good_prefixes(slot, rng);
        }
    }
}

/// `GiveItemGoodPrefixes` (`WorldGen.cs:25007-25029`): the accessory / melee /
/// ranged / magic / summon arms in the C# order, each reading the LIVE
/// `Item` row. F054 follow-up (F519): the lunar chainsaws 2773/2778/2783/3463
/// are `ItemID.Sets.Deprecated` ids, so `Item.SetDefaults` ends with
/// `if (type > 0 && type < ItemID.Count && ItemID.Sets.Deprecated[type])
/// { TurnToAir(); }` (`Item.cs:41112-41115`; `TurnToAir` re-runs
/// `SetDefaults(0)`, `Item.cs:42076-42082`), and the sweep sees the id-0 air
/// row (`accessory = melee = false`) — no arm runs, no draw is taken. The
/// old `ITEM_CORRECTIONS` melee resurrection was removed in F054; this reads
/// `registry::item` verbatim. The melee arm is the C#'s own `Item.melee`
/// FIELD (`:25013`), not the damage class.
fn give_item_good_prefixes(slot: &mut ItemSlot, rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand) {
    // `ItemID.Sets.Deprecated` ids end in `TurnToAir()` (`Item.cs:41112-41115`):
    // the live item's `type` is 0, so neither `item.accessory`/`item.melee`
    // nor `PrefixLegacy.ItemSets.GunsBows/Magic/Summon[0]` is true and no arm
    // runs a draw. The generated row carries the air values but keeps its own
    // id, so the raw `slot.kind` would still hit the ranged/magic sets below
    // (4058 in GUNS_BOWS, 6171 in MAGIC) — gate on the deprecated list.
    if crate::item_sorting::DEPRECATED_ITEMS.contains(&slot.kind) {
        return;
    }
    let def = match crate::registry::item(slot.kind) {
        Some(d) => d,
        None => return,
    };
    if def.accessory {
        prefix_item_from_options(slot, GOOD_PREFIX_ACCESSORY, rng);
    }
    if def.melee {
        prefix_item_from_options(slot, GOOD_PREFIX_MELEE, rng);
    }
    if prefix::in_set(prefix::GUNS_BOWS, slot.kind) {
        prefix_item_from_options(slot, GOOD_PREFIX_RANGED, rng);
    }
    if prefix::in_set(prefix::MAGIC, slot.kind) {
        prefix_item_from_options(slot, GOOD_PREFIX_MAGIC, rng);
    }
    if prefix::in_set(prefix::SUMMON, slot.kind) {
        prefix_item_from_options(slot, GOOD_PREFIX_SUMMONER, rng);
    }
}

/// `PrefixItemFromOptions` (`WorldGen.cs:25031-25051`): try the option list
/// in the `Next(list.Count)` order — the first prefix the item actually takes
/// wins, and the tail replays `item.Prefix(prefix)`.
///
/// F369 c0563: the C# works on the LIVE item. `item.Prefix(-3)` is the
/// `CanHavePrefixes` gate (no draw, `Item.cs:513-516`), then each
/// `item.Prefix(num)` (`Item.cs:498-618`) applies the exact id or — when
/// `TryGetPrefixStatMultipliersForItem` rejects it — re-rolls a random prefix
/// with the natural `Next(4)` gate + `RollAPrefix`'s table draw, and
/// `item.prefix == num` is the success test. The tail `item.Prefix(prefix)`
/// (`:25050`) is the same call: with the original `prefix == 0` it returns
/// false at `Item.cs:505-508` WITHOUT clearing the prefix the last failed try
/// left on the item; a non-zero original re-enters the exact-id `Prefix`
/// path (`Item.cs:522-568`: no draw when its multipliers still apply, the
/// rejection re-roll otherwise).
///
/// Port note: the slot stores only the prefix id (`ItemSlot::prefix`) and the
/// initial live stats are derived from the kind's registry defaults plus the
/// slot's current prefix (`prefix::prefixed_stats`); each try then runs
/// `prefix::roll_prefix_live`, which applies the C# `Item.Prefix` multiplier
/// block (`Item.cs:571-611`) on success, so repeated `Prefix` calls compound
/// damage/useAnimation/mana/knockBack exactly as the C# live item does and
/// the next `TryGetPrefixStatMultipliersForItem` (`Item.cs:1058-1073`) tests
/// those live values.
fn prefix_item_from_options(slot: &mut ItemSlot, options: &[u16], rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand) {
    let prefix = slot.prefix;
    // `item.Prefix(-3)` (`Item.cs:513-516`): the `CanHavePrefixes` gate —
    // true without a draw when the kind has a rollable table.
    if prefix::rollable_prefixes(slot.kind).is_none() {
        return;
    }
    let Some(mut live) = prefix::prefixed_stats(slot.kind, prefix) else {
        return;
    };
    let mut list: Vec<u16> = options.to_vec();
    while !list.is_empty() {
        let index = (next(rng, list.len() as u64)) as usize;
        let num = list[index];
        // `item.Prefix(num)` (`:25043`): the exact id applies, or is rejected
        // into the random re-roll; `slot.prefix` takes the rolled id.
        let rolled = prefix::roll_prefix_live(slot.kind, num as i32, &mut live, rng);
        slot.prefix = rolled;
        if rolled == num {
            return;
        }
        list.remove(index);
    }
    // `item.Prefix(prefix)` (`:25050`): `Item.cs:505-508` returns false for
    // want == 0 and leaves the prefix the last failed try rolled in place; a
    // non-zero original runs the exact-id path (F369 c0563).
    if prefix != 0 {
        slot.prefix = prefix::roll_prefix_live(slot.kind, prefix as i32, &mut live, rng);
    }
}

/// Merges the generation-time roll with a pre-seeded store (the `TR_CHEST`
/// fixture, or M6-SAVE-1b's loaded records): the seeded chests replace any
/// roll anchor at the same tile, and the roll's surviving anchors come
/// first with the pre-seeded store appended after them.
pub(crate) fn merge_store(mut rolled: Vec<crate::chest::WorldChest>, seeded: Vec<crate::chest::WorldChest>) -> Vec<crate::chest::WorldChest> {
    let taken: std::collections::HashSet<(i32, i32)> =
        seeded.iter().map(|c| c.tile).collect();
    rolled.retain(|c| !taken.contains(&c.tile));
    rolled.extend(seeded);
    rolled
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S1-A-4: the gen-time loot is deterministic per seed — two generations
    /// of the same seed through two freshly-built drivers produce identical
    /// `World.chests` records (the placement-order state — the hell counter,
    /// the wands flag, the cycles — advances identically), and the rows are
    /// real content: every stocked record carries the band's rows.
    #[test]
    fn the_gen_time_stock_is_deterministic_per_seed_s1_a_4() {
        let opts = tr_core::worldgen::GenOptions {
            seed: 91,
            ..Default::default()
        };
        let mut a = chest_stock_hook(42, false);
        let mut b = chest_stock_hook(42, false);
        let wa = tr_core::worldgen::generate_with_chest_stock(&opts, Some(&mut a));
        let wb = tr_core::worldgen::generate_with_chest_stock(&opts, Some(&mut b));
        assert!(!wa.chests.is_empty(), "the world stocks its chests");
        assert_eq!(wa.chests.len(), wb.chests.len(), "the same chest count");
        for (ca, cb) in wa.chests.iter().zip(wb.chests.iter()) {
            assert_eq!((ca.x, ca.y), (cb.x, cb.y), "the same anchor");
            assert_eq!(ca.slots, cb.slots, "the same rows");
        }
        // `WorldGen.Place3x2`'s type-88 dresser (`WorldGen.cs:52679-52689`)
        // calls `Chest.CreateChest` (`Chest.cs:100-106`), which allocates an
        // EMPTY ledger record; every AddBuriedChest record stocks its rows.
        let mut stocked = 0usize;
        for c in &wa.chests {
            if !c.slots.is_empty() {
                stocked += 1;
                continue;
            }
            let anchor = wa.tile(c.x, c.y).map(|t| t.kind);
            assert_eq!(
                anchor,
                Some(88),
                "only the Place3x2 type-88 dresser ledger may be empty"
            );
        }
        assert!(stocked > 0, "the world stocks its buried chests");
    }

    /// The test shim: the anchor event the way the placement sites build it
    /// (`context_at` + `band_for` + the hell gate, S1-A-4), stocked through a
    /// [`ChestStock`] on the CALLER's stream — the row-content tests' stand-in
    /// for the site wiring. `(x, y)` is the chest's TOP-LEFT (as
    /// `stock_placed_chest` receives it); the probes read the floor cell
    /// `(x + 1, y + 2)` (a09-CG07-7). a09-CG05-4: the stream is a parameter
    /// (production feeds one continuous `genRand`), so a witness can share one
    /// continuous stream across anchors instead of restarting at seed 7.
    fn stock_anchor(
        stock: &mut ChestStock,
        w: &World,
        x: i32,
        y: i32,
        style: i32,
        kind: u16,
        main: u16,
        rng: &mut dyn tr_core::worldgen::chest_stock::WorldGenRand,
    ) -> Vec<ChestItem> {
        // a09-CG07-7: mirror `stock_placed_chest` — `(x, y)` is the chest's
        // TOP-LEFT; the probes read the floor cell `(x + 1, y + 2)`.
        let floor_y = y + 2;
        let ctx = tr_core::worldgen::chest_stock::context_at(w, x + 1, floor_y);
        let ev = tr_core::worldgen::chest_stock::ChestSiteEvent {
            x,
            y: floor_y,
            chest_style: style,
            resolved_style: style,
            chest_tile_type: kind,
            main_item: main,
            not_near_other_chests: false,
            hell: floor_y > w.height - 205,
            plain_wood: None,
            ctx,
            band: tr_core::worldgen::chest_stock::band_for_remix(
                floor_y,
                w.world_surface,
                w.rock_layer,
                w.height,
                stock.remix,
                style,
            ),
            world_surface: w.world_surface,
            rock_layer: w.rock_layer,
            height: w.height,
            lava_line: w.lava_line,
            silver_is_tungsten: w.ore_tiers.silver == 168,
            ore_tiers: w.ore_tiers,
            get_good: w.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
            anniversary: w.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
            rainbow: false,
            vampire: false,
            not_the_bees: false,
            dual_dungeons: false,
        };
        stock.stock(&ev, rng)
    }

    /// A world with the floor rows laid at 20 (like the editing test rig).
    /// 500 tall so the surface floor rows (y = 198..200) sit ABOVE the C#
    /// hell line `maxTilesY - 205` (295): the `stock_anchor` / `stock_chest_at`
    /// hell gate is false on a surface witness, matching `AddBuriedChest`
    /// (`WorldGen.cs:36531`).
    fn rig() -> World {
        let mut w = World::new("t".into(), 200, 500);
        w.world_surface = 200.0; // the floor row: y=199 sits inside the surface band
        w.rock_layer = 240.0;
        w.seed = 42;
        for x in 0..200 {
            let i = w.index(x, 200);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 1,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w
    }

    /// A tall rig whose `worldSurface + 25 .. maxTilesY - 205` window holds
    /// the `y = 198` floor row the ice-family `:36480` probe reads: the
    /// surface-200 [`rig`] starts its ice window at `worldSurface + 25 == 225`,
    /// above the `y = 198` floor row.
    fn ice_rig() -> World {
        let mut w = World::new("t".into(), 200, 500);
        w.world_surface = 120.0;
        w.rock_layer = 300.0;
        w.seed = 42;
        for x in 0..200 {
            let i = w.index(x, 200);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 1,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w
    }

    fn put_chest(world: &mut World, x: i32, y: i32) {        for (dx, dy, fx, fy) in [
            (0i32, 0i32, 0i16, 0i16),
            (1, 0, 18, 0),
            (0, 1, 0, 18),
            (1, 1, 18, 18),
        ] {
            let i = world.index(x + dx, y + dy);
            world.tiles[i] = tr_core::tile::Tile {
                kind: 21,
                frame_x: fx,
                frame_y: fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
    }

    /// F054 follow-up (F519): `GiveItemGoodPrefixes` (`WorldGen.cs:25007-25029`)
    /// reads the LIVE `Item` row, and the lunar chainsaws 2773/2778/2783/3463
    /// are `ItemID.Sets.Deprecated` ids: `Item.SetDefaults` ends with
    /// `if (type > 0 && type < ItemID.Count && ItemID.Sets.Deprecated[type])
    /// { TurnToAir(); }` (`Item.cs:41112-41115`, and `TurnToAir` re-runs
    /// `SetDefaults(0)`, `Item.cs:42076-42082`), so the sweep sees the id-0
    /// air row (`accessory = melee = false`): no arm runs and no draw is
    /// taken. The old W4-e15 body pinned the `ITEM_CORRECTIONS` melee
    /// resurrection (removed in F054); this re-pin asserts the air-row
    /// behaviour — the slot keeps prefix 0 and the stream is untouched.
    /// (Historical name kept so the report/follow-up references resolve.)
    #[test]
    fn w4_e15_the_good_prefix_sweep_reads_the_corrected_melee_flag() {
        let good = [81u16, 59, 57];
        // c4817: the deprecated ranged/magic ids 4058 (Skeleton Bow) and
        // 6171 (Bejeweled Staff) are still listed in the raw
        // `PrefixLegacy.ItemSets` sets — only the `TurnToAir` type-0 gate
        // keeps them out of the arms.
        assert!(prefix::in_set(prefix::GUNS_BOWS, 4058));
        assert!(prefix::in_set(prefix::MAGIC, 6171));
        for kind in [2773u16, 2778, 2783, 3463, 4058, 6160, 6170, 6171] {
            assert!(
                !crate::itemdata::ITEMS[kind as usize].melee,
                "the generated row is a zero row"
            );
            let row = crate::registry::item(kind).expect("the generated row exists");
            assert!(
                !row.accessory && !row.melee,
                "deprecated {kind}: the air row sets accessory = melee = false"
            );
            assert!(
                crate::item_sorting::DEPRECATED_ITEMS.contains(&kind),
                "deprecated {kind}: ItemID.Sets.Deprecated"
            );
            let mut chests = vec![WorldChest {
                tile: (10, 10),
                slots: vec![ItemSlot { kind, name: "", count: 1, prefix: 0 }],
                name: String::new(),
                max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
                ..Default::default()
            }];
            let mut rng = tr_core::UnifiedRandom::new(0x5EED);
            let untouched = tr_core::UnifiedRandom::new(0x5EED);
            improve_all_chest_contents(&mut chests, &mut rng);
            assert_eq!(
                chests[0].slots[0].prefix, 0,
                "deprecated {kind}: no prefix arm fires"
            );
            assert!(!good.contains(&chests[0].slots[0].prefix));
            assert_eq!(
                rng.peek(),
                untouched.peek(),
                "deprecated {kind}: the air row draws nothing"
            );
        }
    }

    /// F369 c0563 + c4818/c4819/c4822/c4823: `PrefixItemFromOptions`'s tail
    /// is `item.Prefix(prefix)` (`WorldGen.cs:25050`), NOT an unconditional
    /// restore:
    /// - original prefix 0: `Item.Prefix(0)` returns false at `Item.cs:505-508`
    ///   without clearing the prefix the last failed `Prefix(num)` rolled, so
    ///   the slot keeps that rolled prefix;
    /// - a non-zero original: `Prefix(prefix)` re-enters the exact-id path —
    ///   the same id back with no draw when its multipliers still apply.
    /// Wooden Hammer 196 (damage 2, kb 5.5) rejects all three melee options
    /// (2 × 1.15 / 2 × 1.18 round back to 2 → `TryGet...` false), so the loop
    /// runs to the tail; prefix 38 (kb ×1.15, no damage change) applies.
    ///
    /// The expectations are literal C# 1.4.6.2 results (Item.Prefix live
    /// stats + PrefixItemFromOptions on kind 196, options {81,59,57}),
    /// not a replay of the port's roll helper: seed 2 with original 0 ends
    /// on 38 (an earlier failed try applied it and compounded the live
    /// stats), where a stateless base-stats model leaves 0.
    #[test]
    fn the_good_prefix_tail_replays_item_prefix_semantics() {
        let kind = 196u16;
        let good = [81u16, 59, 57];
        let expected: &[(i32, u16, u16, i32)] = &[
            (1, 0, 0, 1379662799),
            (2, 0, 38, 483147644),
            (3, 0, 14, 815953056),
            (4, 0, 36, -965223128),
            (5, 0, 15, 150139960),
            (6, 0, 44, -1103353382),
            (7, 0, 14, -286315719),
            (8, 0, 9, -1748587468),
            (1, 38, 38, 1379662799),
            (2, 38, 38, 483147644),
            (3, 38, 38, 815953056),
        ];
        let mut non_zero_tail = 0u32;
        for &(seed, original, want_prefix, want_peek) in expected {
            let mut slot = ItemSlot {
                kind,
                name: "",
                count: 1,
                prefix: original,
            };
            let mut rng = tr_core::UnifiedRandom::new(seed);
            prefix_item_from_options(&mut slot, &good, &mut rng);
            assert_eq!(
                slot.prefix, want_prefix,
                "seed {seed}, original {original}: the C# live-stat prefix"
            );
            assert_eq!(
                rng.peek(),
                want_peek,
                "seed {seed}, original {original}: the same draws"
            );
            if original == 0 && slot.prefix != 0 {
                non_zero_tail += 1;
            }
            if original != 0 {
                assert_eq!(
                    slot.prefix, original,
                    "a valid original prefix restores ({seed})"
                );
            }
        }
        assert!(
            non_zero_tail > 0,
            "a prefix-0 item keeps the random prefix the failed try rolled"
        );
    }

    /// `ImproveAllChestContents` (`:24987-25005`): the anniversary world's
    /// chest sweep takes the class "good" prefixes — the accessory/melee/
    /// ranged/magic/summon tables — through `PrefixItemFromOptions`'s ordered
    /// try loop.
    ///
    /// c4824-c4827: drives the PRODUCTION hook
    /// (`chest_prefix_sweep_hook`, the `ChestRecord` twin wired into
    /// `finish_seeds::finish_tenth_anniversary_world` at `WorldGen.cs:24549`)
    /// rather than the `WorldChest` helper, pins literal C# results for every
    /// arm, and encodes the real C# tail contract: a failed option list leaves
    /// the random prefix its last failed `Prefix(num)` rolled (`item.Prefix(0)`
    /// at `WorldGen.cs:25050` is a no-op returning false, `Item.cs:505-508`),
    /// so kind 39 seed 13 legitimately ends on the non-good 61.
    #[test]
    fn the_anniversary_sweep_takes_the_good_prefixes() {
        let cases: &[(u16, &[u16], u16, i32)] = &[
            (24, GOOD_PREFIX_MELEE, 81, 393314670),
            (39, GOOD_PREFIX_RANGED, 60, 933763145),
            (112, GOOD_PREFIX_MAGIC, 83, 393314670),
            (1157, GOOD_PREFIX_SUMMONER, 85, 393314670),
            (49, GOOD_PREFIX_ACCESSORY, 65, 393314670),
        ];
        for &(kind, good, want_prefix, want_peek) in cases {
            let mut records = vec![ChestRecord {
                x: 10,
                y: 10,
                name: String::new(),
                slots: vec![ChestItem { stack: 1, kind, prefix: 0 }],
                max_items: 40,
            }];
            let mut rng = tr_core::UnifiedRandom::new(0x5EED);
            let mut sweep = chest_prefix_sweep_hook();
            sweep(&mut records, &mut rng);
            let got = records[0].slots[0].prefix as u16;
            assert_eq!(got, want_prefix, "kind {kind}: the sweep wrote the C# pick");
            assert_eq!(rng.peek(), want_peek, "kind {kind}: the sweep draws match C#");
            assert!(good.contains(&got), "kind {kind}: a good-prefix member ({got})");
        }
        // c4825: the sweep is not a no-op — over seeds the melee arm lands a
        // non-zero member of {81, 59, 57}; any miss must still be a rollable
        // prefix left by the failed try (c4826/c4827), not only 0.
        let mut good_hits = 0u32;
        for seed in 1i32..200 {
            let mut records = vec![ChestRecord {
                x: 10,
                y: 10,
                name: String::new(),
                slots: vec![ChestItem { stack: 1, kind: 24, prefix: 0 }],
                max_items: 40,
            }];
            let mut rng = tr_core::UnifiedRandom::new(seed);
            let mut sweep = chest_prefix_sweep_hook();
            sweep(&mut records, &mut rng);
            let got = records[0].slots[0].prefix as u16;
            if GOOD_PREFIX_MELEE.contains(&got) {
                good_hits += 1;
            } else {
                assert!(
                    got == 0 || prefix::rollable_prefixes(24).unwrap().contains(&got),
                    "seed {seed}: a failed sweep keeps a rollable prefix, not {got}"
                );
            }
        }
        assert!(good_hits > 0, "the sweep took a good prefix ({good_hits}/199)");
        // c4826/c4827: a failed sweep's tail leaves the random prefix the last
        // failed `Prefix(num)` rolled — kind 39 seed 13 -> 61 (a rollable
        // GunsBows prefix, outside the ranged good table).
        let mut records = vec![ChestRecord {
            x: 10,
            y: 10,
            name: String::new(),
            slots: vec![ChestItem { stack: 1, kind: 39, prefix: 0 }],
            max_items: 40,
        }];
        let mut rng = tr_core::UnifiedRandom::new(13);
        let mut sweep = chest_prefix_sweep_hook();
        sweep(&mut records, &mut rng);
        let got = records[0].slots[0].prefix as u16;
        assert_eq!(got, 61, "the failed sweep keeps the rolled 61");
        assert!(
            !GOOD_PREFIX_RANGED.contains(&got),
            "the C# tail can leave a non-good prefix ({got})"
        );
    }

    #[test]
    fn test_chest_gen_surface_chest_stocks() {
        // The surface band: the weapon row + the consumable rows.
        let mut w = rig();
        put_chest(&mut w, 40, 199); // the anchor: the floor row is 200
        let mut stock = ChestStock::new(0x5EED, false);
        // The 500-tall rig puts the floor row above `height - 205` (295), so
        // the derived hell gate is false here — a plain surface chest.
        let mut rng = tr_core::UnifiedRandom::new(7);
        let rows = &stock_chest_at(&mut stock, &w, 40, 199, false, 0, 21, 0, &mut rng);
        assert!(
            rows.len() >= 2,
            "the surface band carries at least the weapon row"
        );
        // The 1/11 weapon pick: any of the surface-table ids is faithful.
        let weapon = [280, 281, 284, 285, 953, 946, 3068, 3069, 3084, 4341, 6165];
        assert!(
            rows.iter().any(|r| weapon.contains(&r.kind)),
            "a surface weapon row landed: {:?}",
            rows.iter().map(|r| r.kind).collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_chest_gen_deep_chest_stocks() {
        // The deep band (below the rock layer): the deep weapon + the gems.
        // a09-CG05-1: the old `rig()` (200x300) collapsed y=295 to Deepest
        // (295 >= 300-250) and tripped the hell gate, so the deep arm never
        // ran; `deep_rig()` (200x600) puts y=340 (floor 342) in the real Deep
        // band, and the assertion pins the deep weapon ladder's lead row.
        let mut w = deep_rig();
        put_chest(&mut w, 40, 340);
        let mut stock = ChestStock::new(0x5EED, false);
        let mut rng = tr_core::UnifiedRandom::new(0x5EED);
        let rows = stock_anchor(&mut stock, &w, 40, 340, 0, 21, 0, &mut rng);
        assert!(
            matches!(
                rows[0].kind,
                49 | 50 | 53 | 54 | 5011 | 975 | 930 | 906 | 997
            ),
            "the deep weapon/extractinator ladder leads slot 0 ({})",
            rows[0].kind
        );
        if rows[0].kind == 930 {
            assert_eq!(rows[1].kind, 931, "the FlareGun's 931 companion follows");
        }
        assert!(rows.len() >= 2, "the band's rows follow");
    }

    #[test]
    fn test_chest_gen_deterministic() {
        // Two scans of the same world agree row-for-row.
        let mut w = rig();
        put_chest(&mut w, 40, 199);
        put_chest(&mut w, 60, 194);
        put_chest(&mut w, 80, 210);
        // Two identically-built drivers agree row-for-row on the same
        // anchor sequence (the placement order the sites walk) fed from ONE
        // continuous stream per driver — the production `genRand` shape
        // (a09-CG05-4), not a per-anchor seed-7 restart.
        let spots = [(40, 199, 0u16), (60, 194, 0), (80, 210, 0)];
        let mut a = ChestStock::new(7, false);
        let mut b = ChestStock::new(7, false);
        let mut ra = tr_core::UnifiedRandom::new(7);
        let mut rb = tr_core::UnifiedRandom::new(7);
        for (x, y, main) in spots {
            let rows_a = stock_anchor(&mut a, &w, x, y, 0, 21, main, &mut ra);
            let rows_b = stock_anchor(&mut b, &w, x, y, 0, 21, main, &mut rb);
            assert_eq!(rows_a, rows_b, "the same rows across the continuous stream");
        }
    }

    /// One rolled chest at (x, y) — the generator's own stock.
    fn rolled(x: i32, y: i32, kind: u16) -> crate::chest::WorldChest {
        crate::chest::WorldChest {
            tile: (x, y),
            slots: vec![ItemSlot {
                kind,
                name: crate::registry::name(kind),
                count: 3,
                prefix: 0,
            }],
            name: String::new(),
            max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        }
    }

    /// A file-loaded chest at (x, y) with the player's own contents.
    fn loaded(x: i32, y: i32, name: &str, kind: u16) -> crate::chest::WorldChest {
        crate::chest::WorldChest {
            tile: (x, y),
            slots: vec![ItemSlot {
                kind,
                name: crate::registry::name(kind),
                count: 99,
                prefix: 0,
            }],
            name: name.into(),
            max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        }
    }

    /// DW-3.4 — the `.trwld` path keeps `merge_store`: the file's native
    /// records (the gen-time loot for a saved generated world) + the
    /// `TR_CHEST` fixture. S1-A-4 retired the `.wld` displacement half —
    /// nothing rolls at load, so the file's chests ARE the store
    /// (`LoadChests`, `WorldFile.cs:2723-2805`).
    #[test]
    fn test_DW_3_4_the_trwld_path_keeps_merge_store() {
        let roll = vec![rolled(40, 199, 21), rolled(60, 194, 22)];
        let seeded = vec![loaded(40, 199, "Fixture", 9)];
        let store = merge_store(roll, seeded);
        // The roll's own anchors first (minus the seeded one), the seeded after.
        assert_eq!(store.len(), 2);
        assert_eq!(store[0].tile, (60, 194));
        assert_eq!(store[1].tile, (40, 199));
        assert_eq!(store[1].name, "Fixture");
    }

    /// c4808-c4811: `LoadChests` (`WorldFile.cs:2754-2839`) reads no tile —
    /// every record becomes a chest whatever sits at its anchor (21/467,
    /// 88/470/475, a 341 fire block or plain air), and only duplicate `(x, y)`
    /// entries are dropped, keeping the first (`:2815-2830`). The 2x2
    /// active/`Main.tileContainer` cull is the SAVE side's (`SaveChests`,
    /// `:1642-1663` -> `chest::destroy_invalid_anchors`).
    #[test]
    fn load_chests_keeps_every_record_and_dedupes_xy() {
        let mut w = rig();
        put_chest(&mut w, 40, 198);
        put_chest(&mut w, 60, 198);
        put_chest(&mut w, 80, 198);
        // Retype the second chest's quad to Containers2 (467) and the third
        // to LivingDemonFire (341) — the same frames, only the kind changes.
        for dy in 0..2i32 {
            for dx in 0..2i32 {
                let i = w.index(60 + dx, 198 + dy);
                w.tiles[i].kind = 467;
                let i = w.index(80 + dx, 198 + dy);
                w.tiles[i].kind = 341;
            }
        }
        let rec = |x: i32, name: &str| ChestRecord {
            x,
            y: 198,
            name: name.into(),
            slots: vec![ChestItem { stack: 1, kind: 9, prefix: 0 }],
            max_items: 40,
        };
        // The 341 fire-block anchor survives (no load-time tile cull), and a
        // duplicate `(x, y)` is dropped with the first record kept.
        let store = store_from_records(
            &w,
            &[rec(40, "a"), rec(60, "b"), rec(80, "c"), rec(40, "dup")],
        );
        assert_eq!(store.len(), 3, "every distinct record survives");
        assert_eq!(store[0].tile, (40, 198));
        assert_eq!(store[0].name, "a", "the first duplicate (x, y) is kept");
        assert_eq!(store[1].tile, (60, 198));
        assert_eq!(store[2].tile, (80, 198));
        assert_eq!(store[2].name, "c", "a non-container anchor is not culled on load");
    }

    /// A09-0394 — `LoadChests` (`WorldFile.cs:2815-2830`) keeps the first chest
    /// at a repeated `(x, y)` and removes the later one with `Chest.RemoveChest`
    /// (`Chest.cs:128-136`), which also deletes `_chestsByCoords[(x, y)]` —
    /// the key `Chest.Assign` attached to the SURVIVOR. `Chest.FindChest`
    /// (`Chest.cs:509-516`) therefore misses the survivor, exactly as it misses
    /// the `.wld` survivor of `drop_duplicate_positions`.
    #[test]
    fn a09_0394_trwld_duplicate_anchor_marks_survivor_unfindable() {
        let w = rig();
        let rec = |x: i32, name: &str| ChestRecord {
            x,
            y: 198,
            name: name.into(),
            slots: vec![ChestItem { stack: 1, kind: 9, prefix: 0 }],
            max_items: 40,
        };
        let store = store_from_records(
            &w,
            &[rec(40, "a"), rec(60, "b"), rec(40, "dup")],
        );
        assert_eq!(store.len(), 2, "the duplicate record is removed");
        assert_eq!(store[0].tile, (40, 198));
        assert_eq!(store[0].name, "a", "the first record survives");
        assert!(store[0].unfindable, "the survivor's coords key was removed");
        assert_eq!(store[1].tile, (60, 198));
        assert!(!store[1].unfindable, "a unique anchor stays findable");
        assert_eq!(
            crate::chest::find_chest(&store, 40, 198),
            None,
            "FindChest misses the duplicate-anchor survivor"
        );
        assert_eq!(crate::chest::find_chest(&store, 60, 198), Some(1));

        let single = store_from_records(&w, &[rec(80, "only")]);
        assert_eq!(crate::chest::find_chest(&single, 80, 198), Some(0));
    }

    /// `.trwld` chest slots run the full `Item.FixAgainstExploit` after the
    /// native record build (`WorldFile.cs:1890-1895` -> `Chest.FixLoadedData`
    /// -> `Item.cs:41680-41695`): a stack past `maxStack` clamps, an unrollable
    /// prefix resets, and a banned kind turns to air.
    #[test]
    fn store_from_records_applies_fix_against_exploit() {
        let w = rig();
        let rec = ChestRecord {
            x: 40,
            y: 198,
            name: "fix".into(),
            max_items: 40,
            slots: vec![
                ChestItem { stack: 999, kind: 71, prefix: 0 }, // copper coins, maxStack 100
                ChestItem { stack: 5, kind: 9, prefix: 1 },    // wood: no rollable prefix
                ChestItem { stack: 7, kind: 58, prefix: 4 },   // banned -> air
            ],
        };
        let store = store_from_records(&w, &[rec]);
        let slots = &store[0].slots;
        assert_eq!(slots[0].count, crate::registry::max_stack(71));
        assert!(slots[0].count <= 100);
        assert_eq!(slots[1].prefix, 0, "an unrollable prefix resets");
        assert_eq!(slots[1].count, 5);
        assert_eq!(slots[2], EMPTY_SLOT, "banned item turns to air");
    }
    #[test]
    fn jungle_chests_stock_the_cycle_item() {
        // A jungle-family anchor (tile 60 near the anchor) stocks the site's
        // cycle pick on slot 0 — the `main_item` the shrine site draws
        // (`GetNextJungleChestItem`, `structures.rs`), with its
        // `Prefix(-1)` roll (`:36230`), not the band weapon.
        let mut w = rig();
        // The jungle grass beside the chest seat (`context_at`'s `near(60)`).
        for (dx, dy) in [(-2i32, 0i32), (-2, -1), (-2, -2)] {
            let i = w.index(100 + dx, 199 + dy);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 60,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        put_chest(&mut w, 100, 198);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        // a09-CG05-3: the jungle shrine's style is 10 (the ChestSiteEvent doc,
        // `structures.rs`), NOT 0 — style 0 would make flag0 true and pin the
        // chest to the Surface arm. Style 10 is flag4 and falls through to the
        // MID arm (`:36919`), which is what the follow-row claim tests.
        let slots = stock_anchor(&mut stock, &w, 100, 198, 10, 21, 212, &mut rng);
        assert_eq!(slots[0].kind, 212, "slot 0 rides the site's cycle pick");
        // W4-c33: a preset main skips the band weapon (`num10 > 0` branch).
        // The style-10 preset chest is flag4, not flag0/flag6/flag11, so the
        // C# falls through to the MID arm — its follow rows are the MID
        // consumables (the CloudinaBottle 52 / Bomb 166). `flag3` is false
        // here (kind 21, style 10, preset main 212), so the FossilOre 4423
        // underground-desert branch (`:37084-37091`) is unreachable.
        let follow = (1u64..60).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 198, false, 10, 21, 212, &mut rng);
            rows[0].kind == 212 && rows.iter().any(|r| matches!(r.kind, 52 | 166))
        });
        assert!(follow, "the mid consumable rows follow the cycle pick");
    }

    /// A rig tall enough for a real Deep band (`y < height - 250` past the
    /// rock layer): the 200x500 `rig` has only a ten-row Deep window below
    /// the rock line (240..250), so the deep witnesses use this 600-tall one.
    fn deep_rig() -> World {
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 200.0;
        w.rock_layer = 300.0;
        w.seed = 42;
        for x in 0..200 {
            for y in 341..344 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        w
    }

    /// The underground-desert probe (`IsUndergroundDesert`, `:36171-36197`)
    /// reads the desert's shell wall 216 below `worldSurface`; the skyware
    /// family (`flag12`, `:36592`) is style/main based and has no wall probe.
    #[test]
    fn the_desert_probe_reads_the_shell_wall() {
        // F024 c0558/c0565: the underground-desert family only reads below
        // worldSurface — use the below-surface rig (`ice_rig`, surface 120).
        let mut w2 = ice_rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w2.index(120 + dx, 197 + dy);
                w2.tiles[i].wall = 216; // the underground desert's shell
            }
        }
        let ctx2 = tr_core::worldgen::chest_stock::context_at(&w2, 120, 198);
        assert!(ctx2.desert, "it reads as the underground-desert family");
    }

    /// The dungeon probe reads the dungeon walls (7/8/9, the port's own
    /// `biomes.rs:1754`) instead of the old wall-24 stand-in — the port's
    /// dungeon pass never writes 24.
    #[test]
    fn the_dungeon_probe_reads_the_dungeon_walls() {
        // `WorldGen.IsDungeon` (`WorldGen.cs:36199-36213`) reads the EXACT
        // anchor cell and refuses above `Main.worldSurface`, so the witness
        // uses a below-surface floor row and writes the wall at `(120, 198)`.
        let mut w = ice_rig(); // world_surface 120: y = 198 is below it
        let i = w.index(120, 198);
        w.tiles[i].wall = 8;
        assert!(
            tr_core::worldgen::chest_stock::context_at(&w, 120, 198).dungeon,
            "the exact cell's wall 8 reads as the dungeon"
        );
        // A neighbour-only wall is NOT the anchor (the pre-a18 probe summed
        // a ±2 × (0..-2) window).
        let mut w_near = ice_rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=-1 {
                let i = w_near.index(120 + dx, 198 + dy);
                w_near.tiles[i].wall = 8;
            }
        }
        assert!(
            !tr_core::worldgen::chest_stock::context_at(&w_near, 120, 198).dungeon,
            "a neighbour-only wall is not the anchor"
        );
        let mut w2 = ice_rig();
        let i = w2.index(120, 198);
        w2.tiles[i].wall = 24; // the old stand-in
        assert!(
            !tr_core::worldgen::chest_stock::context_at(&w2, 120, 198).dungeon,
            "wall 24 does not"
        );
        // And the surface guard: the generic rig's surface is 200.0, so its
        // row 198 is above it — `IsDungeon` refuses even on wall 8.
        let mut w3 = rig();
        let i = w3.index(120, 198);
        w3.tiles[i].wall = 8;
        assert!(
            !tr_core::worldgen::chest_stock::context_at(&w3, 120, 198).dungeon,
            "above worldSurface is not a dungeon cell"
        );
    }

    /// The anchor gate decodes the chest style off the left cell's
    /// `frame_x / 36` (`PlaceChestDirect` `WorldGen.cs:58451`, matching the
    /// port's writers `chest.rs:419`), so the temple's style-16 chests are
    /// stocked and counted once.
    #[test]
    fn styled_chests_stock_and_decode_their_style() {
        // `deep_rig` (600 tall): the floor row 199 is above the C# hell line
        // `maxTilesY - 205 == 395`, so this is a non-hell temple chest.
        let mut w = deep_rig();
        // A style-16 chest: the left cell at frame_x = 576 = 36 * 16
        // (`PlaceChestDirect` `:58451-58466`; `chest.rs:419`).
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let i = w.index(60 + dx, 197 + dy);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 21,
                frame_x: (36 * 16 + dx * 18) as i16,
                frame_y: (dy * 18) as i16,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let mut stock = ChestStock::new(0x5EED, false);
        let mut rng = tr_core::UnifiedRandom::new(0x5EED);
        // a09-CG05-2: decode the style from the placed tile (frame_x / 36),
        // so the frame_x -> style encoding is actually witnessed rather than
        // passing the expected 16 in by hand.
        let style = w.tile(60, 197).unwrap().frame_x as i32 / 36;
        assert_eq!(style, 16, "the left cell's frame_x / 36 decodes style 16");
        let slots = stock_anchor(&mut stock, &w, 60, 197, style, 21, 0, &mut rng);
        // `flag13` (`:37822-37825` + `:37873-37885`): the Lihzahrd Furnace
        // guaranteed, then the Solar Tablet at 1/5 or the Lunar Tablet stack.
        let kinds: Vec<u16> = slots.iter().map(|s| s.kind).collect();
        assert!(
            kinds.contains(&2195),
            "the temple furnace landed: {kinds:?}"
        );
        assert!(
            kinds.iter().any(|k| *k == 2766 || *k == 2767),
            "a temple tablet landed: {kinds:?}"
        );
        // `:36531-36541`: inside the hell band (`floor_y > maxTilesY - 205`)
        // the hell arm overwrites `num9 = 4` before the flag13 gate, so a
        // style-16 chest there is a style-4 hell chest: no furnace, no tablet.
        let mut w_hell = deep_rig();
        put_chest(&mut w_hell, 100, 500); // floor 502 > 600 - 205 = 395
        let mut stock_h = ChestStock::new(0x5EED, false);
        let mut rng_h = tr_core::UnifiedRandom::new(0x5EED);
        let hell_rows =
            stock_chest_at(&mut stock_h, &w_hell, 100, 500, true, 16, 21, 0, &mut rng_h);
        let hell_kinds: Vec<u16> = hell_rows.iter().map(|s| s.kind).collect();
        assert!(
            !hell_kinds
                .iter()
                .any(|k| *k == 2195 || *k == 2766 || *k == 2767),
            "the hell arm clears the temple rows: {hell_kinds:?}"
        );
    }

    /// The 1/12 voice-change row rolls `Item.GetRandomVoiceItem`'s
    /// fourteen-item table (`Item.cs:41618-41637`) — not a fixed item.
    #[test]
    fn the_voice_change_row_rolls_the_fourteen_item_table() {
        let table = [
            5499u16, 5500, 5501, 5502, 5503, 5504, 5505, 5506, 5507, 5508, 5509, 5484, 5485, 5534,
        ];
        // The row is unconditional per chest up to its 1/12 gate, so many
        // seeds cover the table.
        let mut seen = Vec::new();
        for seed in 1u64..600 {
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            if next(&mut rng, 12) == 0 {
                let item = voice_change_item(&mut rng);
                assert!(table.contains(&item), "item {item} is outside the table");
                if !seen.contains(&item) {
                    seen.push(item);
                }
            }
        }
        assert!(seen.len() >= 10, "the table is covered: {seen:?}");
    }

    /// The ice family's tail rolls the Ice Machine at 1/7 and the Fish at 1/50
    /// (`:37810-37817`; the 467 block at `:37897-37904`) — both land over a
    /// seed sweep.
    #[test]
    fn the_ice_tail_rolls_the_machine_and_the_fish() {
        let mut w = deep_rig();
        // a09-CG07-7: the chest's top-left is (100, 340), so its floor cell
        // is (101, 342) — the exact cell the `:36480` ice probe reads.
        let i = w.index(101, 342);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 147,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        put_chest(&mut w, 100, 340);
        let mut machines = 0;
        let mut fish = 0;
        let mut runs = 0;
        for seed in 1u64..900 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 0, &mut rng);
            runs += 1;
            machines += rows.iter().filter(|r| r.kind == 2198).count();
            fish += rows.iter().filter(|r| r.kind == 669).count();
        }
        assert!(
            machines > 0,
            "the Ice Machine row fires ({machines}/{runs})"
        );
        assert!(fish > 0, "the Fish row fires ({fish}/{runs})");
        // The odds: 1/7 and 1/50 — the machine row is the more common one.
        assert!(
            machines > fish,
            "the 1/7 machine row beats the 1/50 fish row ({machines} vs {fish})"
        );
    }

    #[test]
    fn the_family_extras_roll_at_the_vanilla_odds() {
        // The two fixed-row family arms (`AddBuriedChest`'s `num10 > 0`
        // branches): the surface arm's flag6 (living-tree) extras
        // (`:36661-36682`) and the deep arm's flag2/flag3/flag4 extras
        // (`:37226-37260`), each at its vanilla odds. The rig is a plain
        // surface natural chest (no family flags; the 500-tall rig puts its
        // floor row above `maxTilesY - 205`), so the arms add nothing.
        let mut w = rig();
        put_chest(&mut w, 100, 198);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let plain = stock_chest_at(&mut stock, &w, 100, 198, false, 0, 21, 0, &mut rng);
        let family_ids: &[u16] = &[
            5629, 4429, 4427, 5528, 3199, 4346, 4066, 3360, 3361, 4426, 5525,
        ];
        assert!(
            !plain.iter().any(|r| family_ids.contains(&r.kind)),
            "a family-less chest takes no family extras"
        );

        // Surface flag6 (living tree, `:36661-36682`): style 12 + wall 244
        // at the anchor upper-left, 832 preset main. The 1/3 5629, the 1/6
        // 4429/4427 pair and the 2/3 5528 rows all land over the sweep.
        let mut wt = rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = wt.index(100 + dx, 197 + dy);
                wt.tiles[i].wall = 244;
            }
        }
        put_chest(&mut wt, 100, 198);
        let i = wt.index(100, 199);
        wt.tiles[i].wall = 244;
        let mut seen6 = std::collections::BTreeSet::new();
        for seed in 1u64..200 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            for r in stock_chest_at(&mut stock, &wt, 100, 198, false, 12, 21, 832, &mut rng) {
                if matches!(r.kind, 5629 | 4429 | 4427 | 5528) {
                    seen6.insert(r.kind);
                }
            }
        }
        for kind in [5629u16, 4429, 4427, 5528] {
            assert!(
                seen6.contains(&kind),
                "the flag6 row {kind} fires: {seen6:?}"
            );
        }

        // The ice family (flag2, tile 147 at the chest's floor cell (101, 342))
        // in the deep band: the 1/5 3199 arm (`:37226-37230`).
        let mut w = deep_rig();
        let i = w.index(101, 342);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 147,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        put_chest(&mut w, 100, 340);
        // The tail rows added after the deep arm (the ice machine/fish, the
        // voice change) moved the stream, so the 1/5 row is counted over a
        // seed sweep: the 1/5 gate keeps it inside [1/10, 1/3].
        let (mut hits, mut runs) = (0u32, 0u32);
        for seed in 1u64..500 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 0, &mut rng);
            runs += 1;
            if rows.iter().any(|r| r.kind == 3199) {
                hits += 1;
            }
        }
        assert!(hits > 0, "the ice family's 1/5 row fires");
        assert!(
            hits * 10 > runs && hits * 3 < runs,
            "the flag2 3199 row is at the 1/5 odds ({hits}/{runs})"
        );

        // Deep flag3 (desert: 467/style-10): the 1/7 4346 and the 1/15 4066
        // rows (`:37231-37243`).
        let mut w3 = deep_rig();
        put_chest(&mut w3, 100, 340);
        let (mut saw4346, mut saw4066) = (false, false);
        for seed in 1u64..400 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w3, 100, 340, false, 10, 467, 0, &mut rng);
            saw4346 |= rows.iter().any(|r| r.kind == 4346);
            saw4066 |= rows.iter().any(|r| r.kind == 4066);
        }
        assert!(saw4346, "the flag3 1/7 4346 row fires");
        assert!(saw4066, "the flag3 1/15 4066 row fires");

        // Deep flag4 (jungle: 21/style-10 with the 212 preset main): the
        // 3360+3361 wands then the 1/10 4426 and 1/10 5525 rows
        // (`:37244-37260`).
        let mut w4 = deep_rig();
        put_chest(&mut w4, 100, 340);
        let (mut saw4426, mut saw5525, mut saw_wands) = (false, false, false);
        for seed in 1u64..400 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w4, 100, 340, false, 10, 21, 212, &mut rng);
            saw4426 |= rows.iter().any(|r| r.kind == 4426);
            saw5525 |= rows.iter().any(|r| r.kind == 5525);
            saw_wands |= rows.iter().any(|r| r.kind == 3360 || r.kind == 3361);
        }
        assert!(saw_wands, "the flag4 3360/3361 wand pair fires");
        assert!(saw4426, "the flag4 1/10 4426 row fires");
        assert!(saw5525, "the flag4 1/10 5525 row fires");
    }

    #[test]
    fn the_living_wood_wands_grant_once_per_world() {
        // The flag4 arm's `GenVars.gennedLivingMahoganyWands` fairness: the
        // first jungle chest grants 3360+3361 unconditionally, later ones
        // only on the 1/5 roll.
        let mut w = World::new("t".into(), 60, 320);
        w.world_surface = 20.0;
        w.rock_layer = 40.0;
        w.seed = 42;
        for x in 0..60 {
            for y in 50..53 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        // a09-CG02-1: flag4 is the C# `:36505` STYLE/MAIN test, not the
        // jungle-grass probe (the grass tiles stay as terrain but gate
        // nothing). The chest is a style-10 jungle shrine, in the deep band
        // (y=49: past the rock layer, under `height - 250`).
        for (dx, dy) in [(-2i32, 0i32), (-2, -1)] {
            let i = w.index(30 + dx, 49 + dy);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 60,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        put_chest(&mut w, 30, 49);
        // A seed whose SECOND stock_chest misses the 1/5 wand roll: the
        // fairness gate then keeps the pair granted once for the world.
        // F024 c0559: the deep flag4 extras sit inside the C# `num10 > 0`
        // arm (`:37221-37260`), so the shrine chest carries its preset
        // jungle main (212, the `GetNextJungleChestItem` cycle pick).
        let seed = (1u64..400)
            .find(|&s| {
                let wands = |rows: &[ChestItem]| {
                    rows.iter()
                        .filter(|r| r.kind == 3360 || r.kind == 3361)
                        .count()
                };
                let mut stock = ChestStock::new(s, false);
                let mut rng = tr_core::UnifiedRandom::new(s as i32);
                let first = stock_chest_at(&mut stock, &w, 30, 49, false, 10, 21, 212, &mut rng);
                let second = stock_chest_at(&mut stock, &w, 30, 49, false, 10, 21, 212, &mut rng);
                wands(&first) == 2 && wands(&second) == 0
            })
            .expect("a seed whose second call misses the 1/5 roll exists");
        let mut stock = ChestStock::new(seed, false);
        let mut rng = tr_core::UnifiedRandom::new(seed as i32);
        let rows = stock_chest_at(&mut stock, &w, 30, 49, false, 10, 21, 212, &mut rng);
        assert_eq!(rows[0].kind, 212, "the shrine main leads slot 0");
        let wands = rows
            .iter()
            .filter(|r| r.kind == 3360 || r.kind == 3361)
            .count();
        assert_eq!(wands, 2, "both wands row together ({wands})");
        // A second chest with the same driver now needs the 1/5 roll — with
        // this stream it does not fire again, so the pair is granted once.
        let rows2 = stock_chest_at(&mut stock, &w, 30, 49, false, 10, 21, 212, &mut rng);
        let wands2 = rows2
            .iter()
            .filter(|r| r.kind == 3360 || r.kind == 3361)
            .count();
        assert_eq!(
            wands2, 0,
            "the once-per-world grant does not repeat ({wands2})"
        );
        // F024 c0559 negative: the same style-10 deep chest with NO main
        // (num10 == 0) takes the ELSE weapon branch and never gets the
        // living-wood wands (`:37295-37410`).
        let wands_mainless = (1u64..200)
            .filter(|&s| {
                let mut stock = ChestStock::new(s, false);
                let mut rng = tr_core::UnifiedRandom::new(s as i32);
                stock_chest_at(&mut stock, &w, 30, 49, false, 10, 21, 0, &mut rng)
                    .iter()
                    .any(|r| r.kind == 3360 || r.kind == 3361)
            })
            .count();
        assert_eq!(wands_mainless, 0, "a mainless style-10 deep chest rolls no wands");
    }

    #[test]
    fn the_remaining_tail_rows_roll_at_the_vanilla_odds() {
        // W4-c33 census re-derivation: the tail blocks (`:37800-37948`) —
        // the flag4 pair (1/4 + 1/50) in BOTH kind blocks, the flag13
        // TEMPLE pair (style 16: the furnace unconditional + the 1/5
        // tablet), and the style-pottery rows OUTSIDE flag12 (the num9
        // style test: kind 21 styles 23-27 / kind 467 style 13).

        // A temple anchor (style 16) takes the furnace unconditionally and
        // exactly one tablet row.
        let mut w = rig();
        put_chest(&mut w, 100, 198);
        let mut stock = ChestStock::new(3, false);
        let mut rng = tr_core::UnifiedRandom::new(3);
        let rows = stock_chest_at(&mut stock, &w, 100, 198, false, 16, 21, 0, &mut rng);
        assert!(
            rows.iter().any(|r| r.kind == 2195),
            "the flag13 furnace is unconditional"
        );
        let tablets: Vec<u16> = rows
            .iter()
            .filter(|r| r.kind == 2766 || r.kind == 2767)
            .map(|r| r.kind)
            .collect();
        assert_eq!(tablets.len(), 1, "exactly one tablet row ({tablets:?})");

        // a09-CG02-1: a style-10 jungle anchor (flag4 is the C# `:36505`
        // style/main test, not the grass probe): the pair fires only on its
        // odds — search a stream where the 1/4 row lands.
        let mut w = rig();
        for (dx, dy) in [(-2i32, 0i32), (-2, -1), (-1, 0)] {
            let i = w.index(100 + dx, 198 + dy);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 60,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        put_chest(&mut w, 100, 198);
        let hits = (1u64..400)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 198, false, 10, 21, 0, &mut rng)
                    .iter()
                    .any(|r| r.kind == 2204)
            })
            .count();
        assert!(hits > 0, "the 1/4 flag4 row fires on some stream ({hits})");
        // a09-CG06-1: the sweep runs seeds 1..400 (399 of them), so the upper
        // bound is 399, not 400 (the old `hits < 400` was a tautology).
        assert!(hits < 399, "and not on every seed — the 1/4 gate is real");

        // A style-13 MAHOGANY anchor takes its own 1/2 RemnantsofDevotion
        // 5234 row
        // (`:37944-37947` sits in the 467 block — W4-g44 re-census; the
        // c33d `style_row` covers it OUTSIDE flag12).
        let mut w = rig();
        put_chest(&mut w, 100, 198);
        for dy in 0..2 {
            for dx in 0..2 {
                let i = w.index(100 + dx, 198 + dy);
                w.tiles[i].kind = 467;
                w.tiles[i].frame_x = 36 * 13;
                w.tiles[i].frame_y = 18 * dy as i16;
            }
        }
        let rows13 = (1u64..64).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 198, false, 13, 467, 0, &mut rng)
                .iter()
                .any(|r| r.kind == 5234)
        });
        assert!(rows13, "the style-13 row fires on some stream");

        // A style-26 LOCKED biome anchor takes the 1/2 RemnantsofDevotion
        // row (`:37869-37872`). W4-c33d: the row is a num9 style test
        // OUTSIDE flag12 — the locked chest (main 1260, the Frozen chest)
        // needs no sky wall and no flag12; the old flag12 nest dropped it.
        let mut w = rig();
        put_chest(&mut w, 100, 198);
        let rows25 = (1u64..64).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 198, false, 26, 21, 1260, &mut rng)
                .iter()
                .any(|r| r.kind == 5234)
        });
        assert!(rows25, "the style-26 locked-chest RemnantsofDevotion row fires on some stream");
        // F024 c0554: flag9 includes IsLockedDungeonBiomeChest (`:36583-36587`),
        // so the locked kind-21 style-26 chest rolls the 1/8 Bone Welder
        // Next(8) even with no dungeon wall (`:37826-37829`).
        let locked_welder = (1u64..600).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 198, false, 26, 21, 1260, &mut rng)
                .iter()
                .any(|r| r.kind == 2192)
        });
        assert!(
            locked_welder,
            "a locked kind-21 biome chest rolls the flag9 Bone Welder row"
        );
    }

    #[test]
    fn the_21_block_rows_gate_on_the_chest_kind() {
        // The vanilla `itemIndex > 0 && chestTileType == 21` block's rows
        // (`:37800-37886`) apply to the wooden chests only; the Containers2
        // (467) block (`:37887-37948`) repeats just the flag4/flag2/
        // flag12 rows. The port gates the 21-only rows on the anchor kind.

        // A dungeon-family anchor with a NON-zero style: the flag9 row
        // (2192) rolls 1/8 (`:37826-37829` needs num9 != 0).
        // `WorldGen.IsDungeon(i, k)` (`:36199-36213`, called at `:36579`)
        // reads the EXACT probe cell (i, k) — the chest's ground row, which
        // the port probes at `(x + 1, y + 2)` — so the fixture must wall the
        // floor row too, not just the air above the chest.
        // The 327/style-0 override lives ONLY in GetDungeonLootAndChestStyle
        // (`:36259-36263`), called by `DungeonUtils.GenerateDungeonRegularChest`
        // (`DungeonUtils.cs:350`) — NOT in AddBuriedChest, which keeps the
        // passed style (c4849). `deep_rig` mirrors the site's below-
        // `worldSurface + 50` dungeon depth (surface 200, floor 342 ≥ 250).
        let mut w = deep_rig();
        for dx in -2i32..=2 {
            for dy in -2i32..=2 {
                let i = w.index(100 + dx, 340 + dy);
                w.tiles[i].wall = 8; // a dungeon wall
            }
        }
        put_chest(&mut w, 100, 340);
        let hits = (1u64..600)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 340, false, 2, 21, 0, &mut rng)
                    .iter()
                .any(|r| r.kind == 2192)
            })
            .count();
        assert!(hits > 0, "the 1/8 flag9 row fires on some stream ({hits})");
        // a09-CG06-2: the sweep runs seeds 1..600 (599 of them), so the upper
        // bound is 599, not 600 (the old `hits < 600` was a tautology).
        assert!(hits < 599, "and not on every seed — the 1/8 gate is real");
        // The style-0 negative: flag9 fails (`num9 != 0`), no Bone Welder.
        let zero_hits = (1u64..200)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 0, &mut rng)
                    .iter()
                    .any(|r| r.kind == 2192)
            })
            .count();
        assert_eq!(zero_hits, 0, "a style-0 dungeon chest takes no flag9 row");
        // c4849: a direct AddBuriedChest keeps the chestStyle 2 and evaluates
        // flag9 itself — `:36579` is `chestTileType == 21 && num9 != 0 &&
        // IsDungeon(i, k)`, and floor 200 is not below worldSurface 200.0
        // (`IsDungeon`, `:36199-36214`, accepts y >= worldSurface with the
        // wall-8 dungeon probe), so the 1/8 Bone Welder row fires here. The
        // 327/style-0 override (`:36259-36263`) belongs to
        // GetDungeonLootAndChestStyle (`DungeonUtils.cs:350`), never to the
        // hook's AddBuriedChest boundary.
        let mut wr = rig();
        for dx in -2i32..=2 {
            for dy in -2i32..=2 {
                let i = wr.index(100 + dx, 198 + dy);
                wr.tiles[i].wall = 8;
            }
        }
        put_chest(&mut wr, 100, 198);
        let welder_hits = (1u64..200)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &wr, 100, 198, false, 2, 21, 0, &mut rng)
                    .iter()
                    .any(|r| r.kind == 2192)
            })
            .count();
        assert!(
            welder_hits > 0,
            "the style-2 dungeon chest at floor 200 rolls flag9 ({welder_hits})"
        );
        // F024 c0550: the remix style-2 dungeon row is the 2623 (not 157).
        let mut d = DungeonCycle::new();
        d.style = 2;
        assert_eq!(
            d.take(300, 200.0, true),
            Some((2623, 2)),
            "the remix style-2 dungeon row is the 2623"
        );
        let mut d = DungeonCycle::new();
        d.style = 2;
        assert_eq!(d.take(300, 200.0, false), Some((157, 2)));
        assert_eq!(
            d.take(249, 200.0, false),
            Some((327, 0)),
            "y < worldSurface + 50 overrides to 327/style 0"
        );

        // c4850/c4851/c4853: a kind-467 (Containers2) anchor carries none of
        // the 21-only rows; the real kind-gate witness is the style-16 pair
        // below (`:36575-36578`: flag13 needs `chestTileType == 21 && num9 == 16`),
        // not a style-25 negative (style 25 yields no 2766/2767 on kind 21
        // either, and the C# has no water/tile-4869 probe — 4869 is
        // ItemID.VolcanoLarge, TileID.Count = 754).
        // The Containers2 chest tile 467 at the anchor (`TileID.Sets.BasicChest`
        // = {21, 467}, `TileID.cs:570`; the former plant used 341 —
        // `LivingDemonFire`, `TileID.cs:1311` — never a chest tile).
        let mut w = rig();
        put_chest(&mut w, 100, 198);
        for dy in 0..2 {
            for dx in 0..2 {
                let i = w.index(100 + dx, 198 + dy);
                w.tiles[i].kind = 467;
            }
        }
        // The positive: the SAME style row on a kind-21 anchor takes the
        // flag13 tablet pair (`WorldGen.cs:37873-37885`, gated on
        // `chestTileType == 21 && num9 == 16`, `:36575-36578`).
        let mut w21 = rig();
        put_chest(&mut w21, 100, 198);
        let mut stock = ChestStock::new(3, false);
        let mut rng = tr_core::UnifiedRandom::new(3);
        let wood = stock_chest_at(&mut stock, &w21, 100, 198, false, 16, 21, 0, &mut rng);
        assert!(
            wood.iter().any(|r| matches!(r.kind, 2766 | 2767)),
            "the 21 temple tablet: {:?}",
            wood.iter().map(|r| r.kind).collect::<Vec<_>>()
        );
        let mut stock = ChestStock::new(3, false);
        let mut rng = tr_core::UnifiedRandom::new(3);
        let mahog = stock_chest_at(&mut stock, &w, 100, 198, false, 16, 467, 0, &mut rng);
        assert!(
            !mahog.iter().any(|r| matches!(r.kind, 2195 | 2766 | 2767)),
            "the 467 block carries no flag13 rows: {:?}",
            mahog.iter().map(|r| r.kind).collect::<Vec<_>>()
        );

        // The Cloud stack lands on a skyware anchor. W4-c33d: flag12 is
        // style/main based — the kind-21 style-13 chest needs no wall at all.
        // c4855-c4858: the C# flag12 gate runs on the PRE-retype state
        // (`:36592`: `chestTileType == 21 && (num9 == 13 || num10 ∈ {159,
        // 65, 158, 2219})`); the remix corrupt retype (`:36608-36609`) writes
        // kind 467/style 3 AFTER the flag is set, and the placement core
        // (`buried_chest.rs`) now carries the resolved bit in `ctx.flag12`
        // through `stock_placed_chest_plain_flag12`. A synthetic direct
        // 467/style-3/159 event has no pre-retype kind 21, so it gets no
        // flag12 (C# never sets it on a 467 chest).
        let mut w = rig();
        put_chest(&mut w, 100, 198);
        // Classic kind-21 style-13 sky chest: flag12 from the kind-21 arm.
        let mut stock = ChestStock::new(3, false);
        let mut rng = tr_core::UnifiedRandom::new(3);
        let rows = stock_chest_at(&mut stock, &w, 100, 198, false, 13, 21, 0, &mut rng);
        assert!(
            rows.iter().any(|r| r.kind == 751),
            "the Cloud stack lands on the kind-21 block"
        );
        // The remix corrupt retype reaches the hook as the post-retype
        // 467/style-3/159 pair with `ctx.flag12 = true` (the core's
        // PRE-retype bit): the Cloud row still lands.
        {
            use tr_core::worldgen::chest_stock::{
                stock_placed_chest_plain_flag12, ChestSiteEvent, ChestStockHook, WorldGenRand,
            };
            let mut wp = rig();
            put_chest(&mut wp, 100, 198);
            let mut stock = ChestStock::new(3, true);
            let mut hook = |ev: &ChestSiteEvent, rng: &mut dyn WorldGenRand| stock.stock(ev, rng);
            let hook_ref: &mut ChestStockHook<'_> = &mut hook;
            let mut rng = tr_core::UnifiedRandom::new(3);
            stock_placed_chest_plain_flag12(
                &mut wp,
                Some(hook_ref),
                &mut rng,
                100,
                198,
                13,
                3,
                467,
                159,
                false,
                None,
                true,
            );
            let retyped = &wp.chests.last().expect("the seam pushes a record").slots;
            assert!(
                retyped.iter().any(|r| r.kind == 751),
                "the pre-retype-21 corrupt retype keeps flag12: {:?}",
                retyped.iter().map(|r| r.kind).collect::<Vec<_>>()
            );
        }
        // A direct 467/style-3/sky-main event has no pre-retype kind 21 and
        // gets NO flag12 rows even on a remix world (`:36592`).
        let mut stock = ChestStock::new(3, true);
        let mut rng = tr_core::UnifiedRandom::new(3);
        let direct_467 = stock_chest_at(&mut stock, &w, 100, 198, false, 3, 467, 159, &mut rng);
        assert!(
            !direct_467.iter().any(|r| matches!(
                r.kind,
                751 | 2197 | 5258 | 5226 | 5254 | 5238 | 5255 | 5388
            )),
            "a direct 467/3/159 event is not flag12: {:?}",
            direct_467.iter().map(|r| r.kind).collect::<Vec<_>>()
        );
        // F369 c0564: the remix CRIMSON retype keeps kind 21 with style 43
        // (`WorldGen.cs:36602-36605`); flag12 was already set at `:36594`
        // and the `21` arm still sees the sky main -> the same flag12 tail.
        let mut stock = ChestStock::new(3, true);
        let mut rng = tr_core::UnifiedRandom::new(3);
        let crimson = stock_chest_at(&mut stock, &w, 100, 198, false, 43, 21, 159, &mut rng);
        assert!(
            crimson.iter().any(|r| r.kind == 751),
            "the crimson retype (21/43/159) keeps flag12: {:?}",
            crimson.iter().map(|r| r.kind).collect::<Vec<_>>()
        );
        // F024 c0556: a classic (non-remix) world has no retype, so a
        // 467/style-3/159 chest there is NOT flag12 (the C# needs kind 21).
        let classic_467 = (1u64..200)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 198, false, 3, 467, 159, &mut rng)
                    .iter()
                    .any(|r| matches!(r.kind, 751 | 2197 | 5258 | 5226 | 5254 | 5238 | 5255 | 5388))
            })
            .count();
        assert_eq!(
            classic_467, 0,
            "a classic (non-remix) 467/3/159 chest is not flag12"
        );
        // The wall-73 negative: a style-0 main-0 chest beside a cloud wall
        // is NOT flag12 — no SkyMill/pottery/Cloud draws (the old ctx.sky
        // probe fired here).
        let mut w = rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(100 + dx, 198 + dy);
                w.tiles[i].wall = 73;
            }
        }
        put_chest(&mut w, 100, 198);
        let plain_hits = (1u64..120)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 198, false, 0, 21, 0, &mut rng)
                    .iter()
                    .any(|r| matches!(r.kind, 751 | 2197 | 5258 | 5226 | 5254 | 5238 | 5255 | 5388))
            })
            .count();
        assert_eq!(plain_hits, 0, "a cloud-wall neighbour alone is not flag12");
    }

    /// The probe split: the C#'s `IsUndergroundDesert` (`:36171-36197`) accepts wall
    /// **187 or 216**, so the sandstone shell reads as desert; the `Pyramid`
    /// arm's own chamber is the sandstone-brick wall 34, and the shape-level
    /// 187 probe rides the same wall. Wall 187 therefore fires BOTH probes
    /// (purely positional — the loot is main-based, so a pyramid chest's
    /// preset Pharaoh main keeps it out of the desert family), wall 216 is
    /// desert only, wall 34 is pyramid only.
    #[test]
    fn the_pyramid_and_desert_probes_read_their_own_walls() {
        let ctx_of = |wall: u16| {
            // F024 c0558/c0565: the probe family is the underground one —
            // below worldSurface (`ice_rig` surface 120, x=120 inside the
            // 15-85% band of the 200-wide world), never the surface `rig()`.
            let mut w = ice_rig();
            for dx in -2i32..=0 {
                for dy in -2i32..=0 {
                    let i = w.index(120 + dx, 197 + dy);
                    w.tiles[i].wall = wall;
                }
            }
            tr_core::worldgen::chest_stock::context_at(&w, 120, 198)
        };
        let sand = ctx_of(187); // the pyramid's sandstone AND the desert shell
        assert!(sand.pyramid, "wall 187 reads the pyramid family");
        assert!(sand.desert, "wall 187 also reads the desert family (`:36171-36197`)");
        let hardened = ctx_of(216); // the underground desert's hardened sand
        assert!(hardened.desert, "wall 216 reads the desert family");
        assert!(!hardened.pyramid, "wall 216 is not the pyramid family");
        let chamber = ctx_of(34); // the Pyramid chamber's SandstoneBrick
        assert!(chamber.pyramid, "wall 34 reads the pyramid family");
        assert!(!chamber.desert, "wall 34 is not the desert family");
    }

    /// `Pyramid`'s chest main (`:28131-28152`): the double-roll, so the
    /// Pharaoh'sMask 848 only on two zeros and the 857/934 otherwise, with
    /// the `flag11` companion 866 in slot 1 right after the mask. W4-c33
    /// sweep: the caller's style is 1 (`:28152`) and the chamber's wall is
    /// SandstoneBrick 34 — `flag11` (`:36588-36591`) is main-based, so the arm
    /// fires without the wall-187 probe.
    #[test]
    fn the_pyramid_chest_stocks_the_pharaoh_roll_and_the_robe() {
        let mut w = rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(100 + dx, 198 + dy);
                w.tiles[i].wall = 34; // the faithful chamber's SandstoneBrick
            }
        }
        put_chest(&mut w, 100, 197);
        // The main roll moved to the site (`structures.rs`, `:28131-28152`);
        // the hook inserts the site's pick and the robe only ever rides a
        // mask chest (C# `:36650-36660`: `case 848: SetDefaults(866)`). All
        // three mains walk the arm: the 848 arm takes the robe at slot 1 and
        // the 857/934 arms take none.
        for main in [848u16, 857, 934] {
            let mut stock = ChestStock::new(42, false);
            let mut rng = tr_core::UnifiedRandom::new(42);
            let rows = stock_chest_at(&mut stock, &w, 100, 197, false, 1, 21, main, &mut rng);
            assert_eq!(rows[0].kind, main, "slot 0 rides the site's pick ({main})");
            if main == 848 {
                assert_eq!(rows[1].kind, PHARAOHS_ROBE, "the robe rides slot 1");
            } else {
                assert!(rows.len() < 2 || rows[1].kind != PHARAOHS_ROBE);
            }
        }
    }

    /// F369 c0560/c0561: the `num10 > 0` companions follow the ARM's own
    /// shape (`WorldGen.cs:36650-36660` surface `switch (num10)` /
    /// `:36923-36927` mid `if (num10 == 832)`), not `flag11` and not every
    /// band:
    /// - a kind-21 STYLE-0 plain-wood chest with the pyramid main 848 still
    ///   takes the surface arm (`flag`) and the `case 848` Pharaoh'sRobe 866
    ///   at slot 1 even though `flag11` is false (`num9 != 0` fails);
    /// - the 832 main carries the LeafWand 933 in the surface (slot 1) and
    ///   mid (slot 0) arms only — the deep/deepest `num10 > 0` arms have no
    ///   832 case (`WorldGen.cs:37221-37260`, `:37582-37606`).
    #[test]
    fn the_num10_companions_follow_the_band_arm() {
        // Surface plain-wood chest (style 0, main 848): band Surface, flag11
        // false -> the surface arm's `case 848` still writes 866 at slot 1.
        let mut w = rig();
        put_chest(&mut w, 100, 198);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let rows = stock_chest_at(&mut stock, &w, 100, 198, false, 0, 21, 848, &mut rng);
        assert_eq!(rows[0].kind, 848, "the preset main leads slot 0");
        assert_eq!(
            rows[1].kind,
            PHARAOHS_ROBE,
            "the style-0 surface arm still runs the 848 switch: {:?}",
            rows.iter().map(|r| r.kind).collect::<Vec<_>>()
        );

        // Surface 832 (living-tree style 12 + wall 244): 933 at slot 1.
        let mut wt = rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = wt.index(100 + dx, 197 + dy);
                wt.tiles[i].wall = 244;
            }
        }
        put_chest(&mut wt, 100, 198);
        let i = wt.index(100, 199);
        wt.tiles[i].wall = 244;
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let rows = stock_chest_at(&mut stock, &wt, 100, 198, false, 12, 21, 832, &mut rng);
        assert_eq!(rows[0].kind, 832, "the 832 main leads slot 0");
        assert_eq!(rows[1].kind, 933, "surface arm: the LeafWand rides slot 1");

        // Mid 832 (deep_rig: worldSurface 200, rockLayer 300; floor 299):
        // 933 at slot 0, the main at slot 1.
        let mut wm = deep_rig();
        put_chest(&mut wm, 100, 297);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let rows = stock_chest_at(&mut stock, &wm, 100, 297, false, 0, 21, 832, &mut rng);
        assert_eq!(rows[0].kind, 933, "mid arm: the LeafWand rides slot 0");
        assert_eq!(rows[1].kind, 832, "the 832 main follows at slot 1");

        // Deep (floor 342) and Deepest (floor 360): no 832 companion case in
        // the C# deep/deepest `num10 > 0` arms.
        for y in [340i32, 358i32] {
            let mut wd = deep_rig();
            put_chest(&mut wd, 100, y);
            let mut stock = ChestStock::new(42, false);
            let mut rng = tr_core::UnifiedRandom::new(42);
            let rows = stock_chest_at(&mut stock, &wd, 100, y, false, 0, 21, 832, &mut rng);
            assert_eq!(rows[0].kind, 832, "deep arm: the main leads slot 0 (y={y})");
            assert!(
                !rows.iter().any(|r| r.kind == 933),
                "no LeafWand in the deep/deepest arm (y={y}): {:?}",
                rows.iter().map(|r| r.kind).collect::<Vec<_>>()
            );
        }
    }

    /// W4-c33 sweep: `flag11` (`:36588-36591`) forces the SURFACE arm at any
    /// depth (`:36643`'s `| flag11` disjunct) — a deep pyramid chamber's
    /// chest takes the surface consumables, NOT the deep weapon/gem rows,
    /// and the `num10 > 0` path skips the `Next(11)` surface-weapon roll
    /// (`:36645` skips the `:36691` else branch). A style-0 chest with the same main is NOT flag11
    /// (`num9 != 0` fails): it keeps its natural band rows.
    #[test]
    fn the_flag11_pyramid_chest_takes_the_surface_rows_at_depth() {
        let mut w = deep_rig(); // 200x600: y=340 is a real Deep band
        put_chest(&mut w, 100, 340);
        let deep_weapons = [49u16, 50, 53, 54, 5011, 975];
        let surface_weapons = [280u16, 281, 284, 285, 953, 946, 3068, 3069, 3084, 4341, 6165];
        let mut saw_surface_consumable = false;
        for seed in 1u64..60 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 1, 21, 934, &mut rng);
            assert_eq!(rows[0].kind, 934, "the carpet main leads ({seed})");
            assert!(
                !rows.iter().skip(1).any(|r| deep_weapons.contains(&r.kind)),
                "no deep weapon row on a flag11 chest ({seed}): {:?}",
                rows.iter().map(|r| r.kind).collect::<Vec<_>>()
            );
            assert!(
                !rows.iter().any(|r| surface_weapons.contains(&r.kind)),
                "the num10 > 0 path rolls no surface weapon ({seed})"
            );
            // The surface arm's consumables (282/279/3093/4345/168/bars/
            // 965/40/42/28/2350/herbs/8/31/72/9) — at least one lands
            // across the sweep.
            if rows.iter().any(|r| matches!(r.kind, 282 | 279 | 3093 | 4345 | 168 | 965 | 2350)) {
                saw_surface_consumable = true;
            }
        }
        assert!(saw_surface_consumable, "the surface consumables roll at depth");
        // The style-0 negative: no flag11, so the deep band takes its natural
        // `num10 == 0` weapon ladder (`WorldGen.cs:37295-37391`). A preset
        // main (the old 934 feed) would skip that ladder inside the
        // `num10 > 0` arm, so the witness uses a mainless chest and sweeps
        // the streams (the lava/extractinator branches can steal a seed).
        let mut saw_deep_weapon = false;
        for seed in 1u64..40 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 0, &mut rng);
            if rows.iter().any(|r| deep_weapons.contains(&r.kind)) {
                saw_deep_weapon = true;
                break;
            }
        }
        assert!(
            saw_deep_weapon,
            "a style-0 chest keeps its natural deep weapon ladder"
        );
    }

    /// W4-c33 flag5 verify (`:36931-36941` mid / `:37261-37271` deep): a
    /// style-17 water chest with a pre-set main rolls TWO INDEPENDENT 1/2
    /// rows — SharkBait 4425 and SandcastleBucket 4460 (both, either or
    /// neither) — right after the main, ahead of the band's weapon row.
    /// The style-0 negative takes neither. All five scatter mains walk it.
    #[test]
    fn the_flag5_water_pair_rolls_two_independent_halves() {
        let mut both = 0u32;
        let mut bait_only = 0u32;
        let mut bucket_only = 0u32;
        let mut neither = 0u32;
        for seed in 1u64..400 {
            for (band_y, rig) in [(230i32, rig()), (340, deep_rig())] {
                let mut w = rig;
                put_chest(&mut w, 100, band_y);
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                let rows =
                    stock_chest_at(&mut stock, &w, 100, band_y, false, 17, 21, 186, &mut rng);
                assert_eq!(rows[0].kind, 186, "the main leads ({seed}, y={band_y})");
                let bait = rows.iter().any(|r| r.kind == 4425);
                let bucket = rows.iter().any(|r| r.kind == 4460);
                match (bait, bucket) {
                    (true, true) => both += 1,
                    (true, false) => bait_only += 1,
                    (false, true) => bucket_only += 1,
                    (false, false) => neither += 1,
                }
            }
        }
        assert!(both > 0, "the pair lands together ({both})");
        assert!(bait_only > 0, "the bait lands alone ({bait_only})");
        assert!(bucket_only > 0, "the bucket lands alone ({bucket_only})");
        assert!(neither > 0, "and neither lands ({neither})");
        // The style-0 negative: the flag5 gate is the style AND a main, so
        // this case drops the style (the main is still preset).
        let mut w = deep_rig();
        put_chest(&mut w, 100, 340);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 186, &mut rng);
        assert!(
            !rows.iter().any(|r| matches!(r.kind, 4425 | 4460)),
            "a style-0 chest with the same main takes no flag5 pair"
        );
    }

    /// W4-c33 flag5 census: every Water Chests main (the NextFromList five
    /// 863/186/277/187/4404 + the extraLiquid 268) stocks as slot 0 with the
    /// flag5 pair behind it — the ocean loot family is table-complete.
    #[test]
    fn every_water_chest_main_stocks_with_the_flag5_pair() {
        let mut w = deep_rig();
        put_chest(&mut w, 100, 340);
        for main in [863u16, 186, 277, 187, 4404, 268] {
            let hit = (1u64..200).any(|seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                let rows =
                    stock_chest_at(&mut stock, &w, 100, 340, false, 17, 21, main, &mut rng);
                rows[0].kind == main && rows.iter().any(|r| matches!(r.kind, 4425 | 4460))
            });
            assert!(hit, "main {main} stocks with a flag5 row on some stream");
        }
    }

    /// W4-c33 pyramid-loot census (`flag12` `:36592`, wings row `:36942-36947`): the skyware
    /// family's mid-band 1/40 CreativeWings 4978 rolls with the natural
    /// prefix; the surface/deep bands carry no such row. W4-c33d: the
    /// gate is flag12 (style 13 / the four sky mains) AND a preset main —
    /// the fixture is a SUNPLATE-wall island house (no cloud wall 73),
    /// the classic `IslandHouse` interior; a style-13 chest with NO main
    /// rolls no wings draw (the `num10 > 0` block).
    #[test]
    fn the_sky_mid_band_rolls_the_creative_wings() {
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 200.0;
        w.rock_layer = 400.0; // y=300 sits in the Mid band
        w.seed = 42;
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(100 + dx, 300 + dy);
                w.tiles[i].wall = 82; // the IslandHouse disc wall (NOT 73)
            }
        }
        put_chest(&mut w, 100, 300);
        let hits = (1u64..900)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 300, false, 13, 21, 159, &mut rng)
                    .iter()
                    .any(|r| r.kind == 4978)
            })
            .count();
        assert!(hits > 0, "the 1/40 wings row fires ({hits}/900)");
        assert!(hits < 120, "and stays rare ({hits}/900 ~ 1/40)");
        // The main-0 negative: a style-13 chest with no preset main takes
        // the weapon ELSE branch — no wings row on ANY stream.
        let zero_hits = (1u64..200)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 300, false, 13, 21, 0, &mut rng)
                    .iter()
                    .any(|r| r.kind == 4978)
            })
            .count();
        assert_eq!(zero_hits, 0, "a main-0 style-13 chest rolls no wings");
    }

    /// F369 c0551: the getGoodWorld override — `if (getGoodWorldGen &&
    /// genRand.Next(num) == 0) num10 = 52;` after the desert (`:36460-36463`)
    /// and ice (`:36500-36503`) table picks, with `num = 15` or 45 on a
    /// tenth-anniversary world (`:36300-36304`). The draw ALWAYS runs on a
    /// getGoodWorld (a non-zero roll keeps the table pick and still consumes
    /// one `Next(num)`); a zero swaps the pick for 52. The production
    /// `ChestStock::new` keeps the flags false until `ChestSiteEvent` carries
    /// them (PARTIAL, cross-file).
    #[test]
    fn the_get_good_override_rolls_after_the_desert_and_ice_picks() {
        use tr_core::worldgen::chest_stock::WorldGenRand;
        /// Scripted stream: `max - 1` on every draw except `zero_at` (0).
        struct Script {
            log: Vec<i32>,
            calls: usize,
            zero_at: Option<usize>,
        }
        impl WorldGenRand for Script {
            fn next(&mut self, max: i32) -> i32 {
                self.log.push(max);
                let n = self.calls;
                self.calls += 1;
                if Some(n) == self.zero_at {
                    0
                } else {
                    (max - 1).max(0)
                }
            }
            fn range(&mut self, lo: i32, hi: i32) -> i32 {
                self.next(hi - lo) + lo
            }
        }
        let script = |zero_at: Option<usize>| Script {
            log: Vec::new(),
            calls: 0,
            zero_at,
        };

        // `:36459` + `:36460-36463`: shallow pick Next(4), deep pick Next(3);
        // the getGood draw is Next(15) (`:36300-36304`), 0 → 52.
        let mut r = script(None);
        assert_eq!(
            desert_chest_main(&mut r, false, false, false),
            DESERT_CHEST_SHALLOW[3]
        );
        assert_eq!(r.log, vec![4], "no getGood draw on a plain world");
        let mut r = script(Some(1));
        assert_eq!(
            desert_chest_main(&mut r, false, true, false),
            GET_GOOD_ITEM,
            "Next(15) == 0 → 52"
        );
        assert_eq!(r.log, vec![4, 15], "one Next(15) after the pick");
        let mut r = script(Some(1));
        assert_eq!(
            desert_chest_main(&mut r, false, true, true),
            GET_GOOD_ITEM,
            "Next(45) == 0 → 52"
        );
        assert_eq!(r.log, vec![4, 45], "tenth-anniversary num = 15 * 3");
        let mut r = script(None);
        assert_eq!(
            desert_chest_main(&mut r, false, true, false),
            DESERT_CHEST_SHALLOW[3],
            "a non-zero Next(15) keeps the table pick"
        );
        assert_eq!(r.log, vec![4, 15], "the draw still runs");
        let mut r = script(None);
        assert_eq!(
            desert_chest_main(&mut r, true, true, false),
            DESERT_CHEST_DEEP[2]
        );
        assert_eq!(r.log, vec![3, 15], "deep desert: Next(3) pick then Next(15)");

        // `:36491` + `:36496` + `:36500-36503`: ice draws Next(7), the 1/20
        // Extractinator Next(20), then the getGood Next(15).
        let mut r = script(None);
        assert_eq!(ice_chest_main(&mut r, false, false, false), ICE_CHEST[6]);
        assert_eq!(r.log, vec![7, 20], "plain ice: table + Extractinator");
        let mut r = script(Some(2));
        assert_eq!(
            ice_chest_main(&mut r, false, true, false),
            GET_GOOD_ITEM,
            "Next(15) == 0 → 52"
        );
        assert_eq!(
            r.log,
            vec![7, 20, 15],
            "the getGood draw follows the Extractinator"
        );
        let mut r = script(Some(2));
        assert_eq!(ice_chest_main(&mut r, false, true, true), GET_GOOD_ITEM);
        assert_eq!(r.log, vec![7, 20, 45]);
        let mut r = script(None);
        assert_eq!(
            ice_chest_main(&mut r, false, true, false),
            ICE_CHEST[6],
            "a non-zero Next(15) keeps the ice pick"
        );
        assert_eq!(r.log, vec![7, 20, 15]);

        // End to end through the delivery driver: the getGood flag rides the
        // world's seed flags into the event (as `stock_placed_chest_plain`
        // does) and adds the Next(15) override to the desert family pick
        // (slot 0 == 52 on ~1/15 of the streams; never without the flag).
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 50.0;
        w.rock_layer = 300.0;
        w.seed = 42;
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(100 + dx, 100 + dy);
                w.tiles[i].wall = 216;
            }
        }
        put_chest(&mut w, 100, 100);
        let hits = |w: &World| -> usize {
            (1u64..400)
                .filter(|&seed| {
                    let mut stock = ChestStock::new(seed, false);
                    let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                    stock_chest_at(&mut stock, w, 100, 100, false, 0, 21, 0, &mut rng)
                        .first()
                        .is_some_and(|r| r.kind == GET_GOOD_ITEM)
                })
                .count()
        };
        assert_eq!(hits(&w), 0, "no getGood flag -> never 52");
        w.seeds |= tr_core::seeds::SeedFlags::FOR_THE_WORTHY;
        let good_hits = hits(&w);
        assert!(
            good_hits > 0,
            "a getGoodWorld desert chest rolls the 1-in-15 52 ({good_hits}/399)"
        );
        assert!(
            good_hits < 80,
            "and only on the 1/15 zero ({good_hits}/399)"
        );
    }

    /// `flag3`'s underground-desert arm (`:36439-36463`): the shallow four
    /// above three sevenths of the height and the deep three below it, the
    /// no-hive `GenVars` split the port keeps at load time.
    #[test]
    fn the_desert_chest_stocks_the_flag3_table_both_depths() {
        let shallow: &[u16] = &DESERT_CHEST_SHALLOW;
        let deep: &[u16] = &DESERT_CHEST_DEEP;
        // a09-CG03-3: the C# desert probe carries `num7 <= maxTilesY - 205`
        // (`:36439`), so the deep case must stay inside that window (600-205
        // = 395). y=500 was above it and the C# would never pick the desert
        // main there; y=300 is still past the hive split (600*3/7 = 257).
        for (deep_flag, y, table) in [(false, 100i32, shallow), (true, 300i32, deep)] {
            let mut w = World::new("t".into(), 200, 600);
            // F024 c0558: the underground-desert probe requires y >= worldSurface
            // (`IsUndergroundDesert`, `:36173`) — surface 50 keeps y=100/300 below it.
            w.world_surface = 50.0;
            w.rock_layer = 300.0;
            w.seed = 42;
            for x in 0..200 {
                for yy in 341..344 {
                    let i = w.index(x, yy);
                    w.tiles[i] = tr_core::tile::Tile {
                        kind: 1,
                        flags: FLAG_ACTIVE,
                        ..Default::default()
                    };
                }
            }
            for dx in -2i32..=0 {
                for dy in -2i32..=0 {
                    let i = w.index(100 + dx, y as i32 + dy);
                    w.tiles[i].wall = 216; // the hardened-sand shell
                }
            }
            put_chest(&mut w, 100, y as i32);
            let mut stock = ChestStock::new(42, false);
            let mut rng = tr_core::UnifiedRandom::new(42);
            let rows = stock_chest_at(&mut stock, &w, 100, y as i32, false, 0, 21, 0, &mut rng);
            let floor_y = y as i32 + 2; // C# num7 is the floor row (`:36457`)
            assert_eq!(
                deep_desert_chest(w.height, floor_y),
                deep_flag,
                "the depth split reads the height line at the floor row"
            );
            assert!(
                table.contains(&rows[0].kind),
                "slot 0 rides the {} table ({})",
                if deep_flag { "deep" } else { "shallow" },
                rows[0].kind
            );
        }
        // F024 c0558: above worldSurface the probe is false (`:36173`) — no
        // desert main even beside the hardened-sand wall.
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 50.0;
        w.rock_layer = 300.0;
        w.seed = 42;
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(100 + dx, 20 + dy);
                w.tiles[i].wall = 216;
            }
        }
        put_chest(&mut w, 100, 20);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let above = stock_chest_at(&mut stock, &w, 100, 20, false, 0, 21, 0, &mut rng);
        assert!(
            !shallow.contains(&above[0].kind) && !deep.contains(&above[0].kind),
            "above worldSurface is not the desert arm ({})",
            above[0].kind
        );
        // F024 c0565: the remix guard rejects y > rockLayer (`:36181`) — no
        // desert main.
        let mut wr = World::new("t".into(), 200, 600);
        wr.world_surface = 50.0;
        wr.rock_layer = 200.0;
        wr.seed = 42;
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = wr.index(100 + dx, 300 + dy);
                wr.tiles[i].wall = 216;
            }
        }
        put_chest(&mut wr, 100, 300);
        let mut stock = ChestStock::new(42, true);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let remix_deep = stock_chest_at(&mut stock, &wr, 100, 300, false, 0, 21, 0, &mut rng);
        assert!(
            !shallow.contains(&remix_deep[0].kind) && !deep.contains(&remix_deep[0].kind),
            "remix below rockLayer is not the desert arm ({})",
            remix_deep[0].kind
        );
        // F024 c0555: the C# `(chestTileType == 467 && chestStyle == 10)`
        // desert arm unconditionally assigns `num10 = SelectRandom(...)`
        // (`:36439-36459`), overwriting any preset main — the hook must zero
        // the preset (a 274 main must not survive as slot 0).
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 50.0;
        w.rock_layer = 300.0;
        w.seed = 42;
        put_chest(&mut w, 100, 100);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let rows = stock_chest_at(&mut stock, &w, 100, 100, false, 10, 467, 274, &mut rng);
        assert!(
            DESERT_CHEST_SHALLOW.contains(&rows[0].kind)
                || DESERT_CHEST_DEEP.contains(&rows[0].kind),
            "a preset main on a 467/10 chest is overwritten by the desert pick ({})",
            rows[0].kind
        );
    }

    /// `flag2`'s main arm (`:36480-36504`): the ice family's seven-item
    /// table (or the 1/20 Extractinator) on the ice tiles the port probes.
    #[test]
    fn the_ice_chest_stocks_the_flag2_table() {
        let mut w = ice_rig();
        // The C# flag2 probe is the exact FLOOR cell `Main.tile[i, k]`
        // (`:36480`), and the chest occupies `(i-1, num7-1)` (`:36622`).
        let i = w.index(100, 198);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 147,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        put_chest(&mut w, 99, 196);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        // a09-CG07-7: the shim takes the chest's top-left; floor = (100, 198).
        let rows = stock_chest_at(&mut stock, &w, 99, 196, false, 0, 21, 0, &mut rng);
        assert!(
            matches!(
                rows[0].kind,
                670 | 724 | 950 | 1319 | 987 | 1579 | 6153 | 997
            ),
            "slot 0 rides the ice table ({})",
            rows[0].kind
        );
    }

    /// W4-c33d: a preset sky main rides slot 0 through the anchored hook
    /// (`main_item` -> `chest.item[0]`, `:36647-36649`), in the IslandHouse
    /// cycle's fixed 159/65/158/2219 order (`:80746-80774`). The counter walk
    /// itself (first four `skyIslandHouseCount` values, then `> 3 -> Next(4)`)
    /// is driven in `tr-core` `islands.rs`
    /// (`the_houses_pass_builds_sunplate_and_walks_the_chest_cycle`); this
    /// witness only pins the hook's slot-0 insertion for each cycle main.
    #[test]
    fn the_sky_chest_mains_ride_slot_zero() {
        let mut w = rig();
        let xs = [40i32, 60, 80, 100];
        let mains_expected = [159u16, 65, 158, 2219];
        for x in xs {
            for dx in -2i32..=0 {
                for dy in -2i32..=0 {
                    let i = w.index(x + dx, 197 + dy);
                    w.tiles[i].wall = 82; // the IslandHouse disc wall
                }
            }
            put_chest(&mut w, x, 199);
        }
        let mut stock = ChestStock::new(0x5EED, false);
        let mut rng = tr_core::UnifiedRandom::new(0x5EED);
        for (x, main) in xs.into_iter().zip(mains_expected) {
            let slots = stock_anchor(&mut stock, &w, x, 199, 13, 21, main, &mut rng);
            assert_eq!(slots[0].kind, main, "the sky main {main} rides slot 0 ({x})");
        }
    }

    /// W4-g44 islands final 3/5: the skyware loot-table census — the
    /// flag12 tail rows verified landed against the re-read C#: the Sky
    /// Mill 2197 at 1/3 (`:37818`/`:37905`), the six-piece pottery roll
    /// (`:37834-37862`/`:37909-37937`: 5258/5226/5254/5238/5255/5388),
    /// the Cloud 751 stack 50-100 (`Next(50, 101)`, `:37865-37866`/`:37940-37941`), and the main's
    /// Prefix(-1) (`:36648`/`:36929`) + the CreativeWings 4978 1/40 rider
    /// (`:36942-36947`).
    #[test]
    fn the_skyware_tail_rows_and_the_wings_rider() {
        let mut w = rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(40 + dx, 197 + dy);
                w.tiles[i].wall = 73; // the cloud-wall sky probe
            }
        }
        put_chest(&mut w, 40, 199);
        // Sweep drivers: the tail rows are odds-gated, so collect across
        // streams. The pottery set + the Cloud stack + the Sky Mill all
        // appear; the wings rider lands at ~1/40.
        let mut saw_mill = false;
        let mut saw_cloud = false;
        let mut pottery = std::collections::BTreeSet::new();
        let mut wings = 0;
        let mut main_prefix = 0;
        for seed in 1u64..400 {
            let mut stock = ChestStock::new(seed, false);
            // The shim's `rng` was pinned to seed 7, so the sweep re-rolled
            // the SAME stream 399 times and the 1/3 gate never varied. Drive
            // the per-seed stream explicitly (the other row witnesses' shape).
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let slots = stock_chest_at(&mut stock, &w, 40, 199, false, 13, 21, 159, &mut rng);
            assert_eq!(slots[0].kind, 159, "the balloon rides slot 0");
            main_prefix += (slots[0].prefix != 0) as u32;
            for s in &slots[1..] {
                match s.kind {
                    2197 => saw_mill = true,
                    751 => {
                        saw_cloud = true;
                        assert!((50..=100).contains(&s.stack), "the Cloud stack 50-100");
                    }
                    5258 | 5226 | 5254 | 5238 | 5255 | 5388 => {
                        pottery.insert(s.kind);
                    }
                    4978 => wings += 1,
                    _ => {}
                }
            }
        }
        assert!(saw_mill, "the Sky Mill 1/3 row fires");
        assert!(saw_cloud, "the Cloud stack row fires");
        assert_eq!(pottery.len(), 6, "all six pottery pieces appear: {pottery:?}");
        assert!(wings > 0, "the CreativeWings 1/40 rider fires ({wings})");
        assert!(wings < 60, "and it is rare — the 1/40 gate is real ({wings})");
        assert!(main_prefix > 0, "the balloon's Prefix(-1) rolls on some stream");
        // c4855-c4858: a direct 467/style-3/159 remix event has no
        // PRE-retype kind 21, so the C# never sets flag12 on it (`:36592`)
        // and the 467 block's flag12 Cloud row (`:37938`) does not fire;
        // the remix corrupt retype's resolved `ctx.flag12` is exercised in
        // `the_21_block_rows_gate_on_the_chest_kind`.
        let mut w2 = rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w2.index(40 + dx, 197 + dy);
                w2.tiles[i].wall = 82; // the disc-wall sky probe
            }
        }
        put_chest(&mut w2, 40, 199);
        for dy in 0..2 {
            for dx in 0..2 {
                let i = w2.index(40 + dx, 199 + dy);
                w2.tiles[i].kind = 467;
            }
        }
        let mut mahog_cloud = false;
        for seed in 1u64..200 {
            let mut stock = ChestStock::new(seed, true);
            // a09-CG07-5: feed the loop's seed into the row stream so each
            // iteration rolls a different stream (the shim no longer pins 7).
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let slots = stock_anchor(&mut stock, &w2, 40, 199, 3, 467, 159, &mut rng);
            if slots.iter().any(|s| s.kind == 751) {
                mahog_cloud = true;
                break;
            }
        }
        assert!(
            !mahog_cloud,
            "a direct 467/3/159 event is not flag12 (no Cloud row, :36592)"
        );
    }

    /// F024 c0562: the hell arm's main is `GenVars.hellChestItem[GenVars.hellChest]`
    /// (`:36534`), resolved by the placement core (`buried_chest.rs:396-399`)
    /// and passed in the event's `main_item`; the hook must use it verbatim
    /// and never re-shuffle from a fresh `UnifiedRandom(seed)`.
    #[test]
    fn the_hell_arm_uses_the_core_resolved_main() {
        // Every hell-table entry survives as slot 0 on a kind-21/style-4
        // chest (the hell arm's style disjunct, `:36531-36541`).
        let mut w = rig();
        put_chest(&mut w, 100, 199);
        for main in HELL_CHEST {
            let mut stock = ChestStock::new(42, false);
            let mut rng = tr_core::UnifiedRandom::new(42);
            let rows = stock_chest_at(&mut stock, &w, 100, 199, false, 4, 21, main, &mut rng);
            assert_eq!(rows[0].kind, main, "the style-4 hell main rides slot 0");
        }
        // The depth disjunct (`num7 > maxTilesY - 205 && num10 == 0`,
        // `:36531`): the C#-faithful input has no main at the gate, so the
        // fixture is mainless (main_item = 0); the hook takes the hell table's
        // pick for slot 0 and the flag8 extras (`:37585-37605`) still roll.
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 100.0;
        w.rock_layer = 200.0;
        w.seed = 42;
        let hull: &[u16] = &[5010, 4443, 4737, 4551];
        let mainless = (1u64..400).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 500, true, 0, 21, 0, &mut rng);
            HELL_CHEST.contains(&rows[0].kind)
                && rows.iter().any(|r| hull.contains(&r.kind))
        });
        assert!(
            mainless,
            "a mainless hell-depth chest takes a hell main + the flag8 extras"
        );
        // Negative: a preset non-hell main at the same depth has num10 != 0
        // at the gate (`:36531`), so flag8 is false and no hull row rolls.
        let preset_extras = (1u64..400).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 500, true, 0, 21, 186, &mut rng)
                .iter()
                .any(|r| hull.contains(&r.kind))
        });
        assert!(
            !preset_extras,
            "a preset non-hell main at hell depth is not flag8"
        );
        // The Reset tables (`:11272-11275`): classic 112, remix 683.
        assert!(HELL_CHEST.contains(&112), "classic table carries the 112");
        assert!(
            HELL_CHEST_REMIX.contains(&683) && is_hell_main(683),
            "the remix table swaps the 112 for the 683"
        );
    }

    /// The families' mains displace the band's own weapon row on slot 0 —
    /// the vanilla writes `num10` into `chest.item[0]` (`:36647-36649`) and
    /// the band rows follow it.
    #[test]
    fn the_family_mains_ride_slot_zero() {
        let mut w = ice_rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(100 + dx, 197 + dy);
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 147,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        // The chest rides `(i-1, num7-1)` (`:36622`), so the floor cell
        // `(100, 197)` keeps its ice tile for the `:36480` probe.
        put_chest(&mut w, 99, 195);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        // a09-CG07-7: the shim takes the chest's top-left; floor = (100, 197).
        let rows = stock_chest_at(&mut stock, &w, 99, 195, false, 0, 21, 0, &mut rng);
        assert!(
            matches!(
                rows[0].kind,
                670 | 724 | 950 | 1319 | 987 | 1579 | 6153 | 997
            ),
            "slot 0 is the ice-family main ({})",
            rows[0].kind
        );
        assert!(
            !matches!(
                rows[0].kind,
                280 | 281 | 284 | 285 | 953 | 946 | 3068 | 3069 | 3084 | 4341 | 6165
            ),
            "slot 0 is the family main, not the surface weapon ({})",
            rows[0].kind
        );
        assert!(rows.len() > 1, "the band rows still follow it");
    }

    // --- W4-c33 FINAL census witnesses (written not run, code-only lane) ---

    /// Item 4 — the prefix census: EVERY `num10 > 0` slot-0 write calls
    /// `Prefix(-1)` (`:36648` surface / `:36929` mid / `:37224` deep /
    /// `:37583` deepest). The rollable mains (the accessories/weapons)
    /// land a prefix on some stream; the non-prefixable mains (the
    /// Extractinator 997, the minecarts) draw NOTHING (`CanHavePrefixes`
    /// early return) — the stream-position witness pins both halves.
    #[test]
    fn every_preset_main_rolls_the_slot_zero_prefix() {
        let mut w = deep_rig();
        put_chest(&mut w, 100, 340);
        // The water mains are accessories/weapons — rollable. Across the
        // sweep EACH main lands a non-zero prefix (the 3/4 roll gate).
        // 268 Diving Helmet is ARMOR (`accessory == false`, `headSlot == 27`,
        // `Item.cs:1145-1152` -> `GetRollablePrefixes() == null`), so the C#
        // `Prefix(-1)` is the `CanHavePrefixes` early return with NO draw and
        // the prefix stays 0 (`Item.cs:509-512`).
        for main in [863u16, 186, 277, 187, 4404] {
            let mut prefixed = 0u32;
            for seed in 1u64..60 {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                let rows =
                    stock_chest_at(&mut stock, &w, 100, 340, false, 17, 21, main, &mut rng);
                assert_eq!(rows[0].kind, main);
                if rows[0].prefix != 0 {
                    prefixed += 1;
                }
            }
            assert!(
                prefixed > 0,
                "water main {main} rolls its slot-0 prefix ({prefixed})"
            );
        }
        for seed in 1u64..60 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 17, 21, 268, &mut rng);
            assert_eq!(rows[0].kind, 268, "the Diving Helmet main still stocks slot 0");
            assert_eq!(
                rows[0].prefix, 0,
                "armor 268 is not prefixable — Prefix(-1) is a no-op ({seed})"
            );
        }
        // The sky mains (159 balloon / 65 Starfury / 158 horseshoe / 2219
        // magnet) are rollable too — the old sky arm wrote them PLAIN.
        let mut w = rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(100 + dx, 197 + dy);
                w.tiles[i].wall = 73;
            }
        }
        put_chest(&mut w, 100, 198);
        let sky_prefixed = (1u64..80).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 198, false, 13, 21, 65, &mut rng);
            rows[0].kind == 65 && rows[0].prefix != 0
        });
        assert!(sky_prefixed, "the sky main rolls its slot-0 prefix");
    }

    /// The non-prefixable main draws nothing: a 997 Extractinator main
    /// (the ice table's 1/20 override) keeps prefix 0 and the stream
    /// position is the SAME as a no-prefix row would leave it — the
    /// `CanHavePrefixes` early return (`Item.cs:509-512`).
    #[test]
    fn a_non_prefixable_main_draws_nothing() {
        // a09-CG07-1: the 997 main's `Prefix(-1)` must consume NO draw. The
        // `Rec` logger records every `Next(max)` the stock makes; for a
        // style-17 deep chest the FIRST draw is the flag5 pair's `Next(2)`
        // (`:36931-36941`/`:37261-37271`) — a prefix draw on the 997 path would appear
        // ahead of it. (The old witness re-ran the same driver and compared
        // the two, which holds for any implementation by determinism.)
        struct Rec {
            log: Vec<i32>,
            s: u64,
        }
        impl tr_core::worldgen::chest_stock::WorldGenRand for Rec {
            fn next(&mut self, max: i32) -> i32 {
                self.log.push(max);
                self.s = self
                    .s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                if max <= 0 {
                    0
                } else {
                    ((self.s >> 33) as i32) % max
                }
            }
            fn range(&mut self, lo: i32, hi: i32) -> i32 {
                self.next(hi - lo) + lo
            }
        }
        let mut w = deep_rig();
        put_chest(&mut w, 100, 340);
        let mut stock = ChestStock::new(42, false);
        let mut rng = Rec {
            log: Vec::new(),
            s: 0x1234,
        };
        let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 17, 21, 997, &mut rng);
        assert_eq!(rows[0].kind, 997);
        assert_eq!(rows[0].prefix, 0, "the Extractinator takes no prefix");
        assert_eq!(
            rng.log.first().copied(),
            Some(2),
            "the flag5 pair's Next(2) is the FIRST draw — the 997 prefix is a no-op: {:?}",
            &rng.log[..rng.log.len().min(6)]
        );
    }

    /// Item 1 — the deep ladder re-derivation (`:37295-37410`): the
    /// `Next(7)` pick is drawn FIRST, the lava gate ANDs the lava line,
    /// the weapon prefixes ONCE. A below-lava-line deep chest rolls the
    /// LavaCharm 906 on the 1/20 gate; an above-lava-line one never does.
    #[test]
    fn the_deep_lava_charm_gates_on_the_lava_line() {
        let mut w = deep_rig(); // height 600, rock 300; y=340 is Deep
        put_chest(&mut w, 100, 340);
        // Below the lava line: the 906 row fires on some stream.
        w.lava_line = 300;
        let below = (1u64..400).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 0, &mut rng)
                .iter()
                .any(|r| r.kind == 906)
        });
        assert!(below, "the lava charm fires below the lava line");
        // Above the lava line: the gate fails on EVERY stream.
        w.lava_line = 500;
        let above = (1u64..400).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 0, &mut rng)
                .iter()
                .any(|r| r.kind == 906)
        });
        assert!(!above, "the lava charm never fires above the lava line");
    }

    /// F024 c0553: on a remix world the deep arm's `flag24` is the
    /// `worldSurface < num7 < rockLayer` window, not `num7 > lavaLine`
    /// (`WorldGen.cs:37298-37302`). The fixture is a REACHABLE remix Deep
    /// point (height 1200, surface 100, floor y=500) and the event band is
    /// derived through `band_for_remix` — never hard-coded `Band::Deep`.
    #[test]
    fn the_deep_lava_charm_remix_uses_the_surface_rock_window() {
        use tr_core::worldgen::chest_stock::{band_for_remix, context_at, Band, ChestSiteEvent};
        let mut w = World::new("t".into(), 200, 1200);
        w.world_surface = 100.0;
        w.seed = 42;
        put_chest(&mut w, 100, 498); // floor row y=500
        let make_ev = |w: &World, lava_line: i32, rock_layer: f64, remix: bool| {
            let band = band_for_remix(500, w.world_surface, rock_layer, w.height, remix, 0);
            assert!(
                matches!(band, Band::Deep),
                "the fixture geometry resolves to Deep ({band:?})"
            );
            ChestSiteEvent {
                x: 100,
                y: 500,
                chest_style: 0,
                resolved_style: 0,
                chest_tile_type: 21,
                main_item: 0,
                not_near_other_chests: false,
                hell: false,
                plain_wood: None,
                ctx: context_at(w, 101, 500),
                band,
                world_surface: w.world_surface,
                rock_layer,
                height: w.height,
                lava_line,
                silver_is_tungsten: false,
                ore_tiers: w.ore_tiers,
                get_good: false,
                anniversary: false,
                rainbow: false,
                vampire: false,
                not_the_bees: false,
                dual_dungeons: false,
            }
        };
        // Remix: rock_layer 800 puts y=500 inside 100 < 500 < 800 (flag24
        // true) even though lava_line (500) is not below 500 — the classic
        // predicate (500 > 500) would be false.
        let remix_hits = (1u64..400)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, true);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                let ev = make_ev(&w, 500, 800.0, true);
                stock.stock(&ev, &mut rng).iter().any(|r| r.kind == 906)
            })
            .count();
        assert!(
            remix_hits > 0,
            "the remix window opens the lava charm ({remix_hits})"
        );
        // Classic at the same depth: rock_layer 300 keeps y=500 in the Deep
        // arm (`500 < height-250`), where flag24 = 500 > lava_line 500 is
        // false — never opens the gate.
        let classic_hits = (1u64..400)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                let ev = make_ev(&w, 500, 300.0, false);
                stock.stock(&ev, &mut rng).iter().any(|r| r.kind == 906)
            })
            .count();
        assert_eq!(classic_hits, 0, "classic flag24 reads the lava line only");
        // Remix ON the rock line (y=500 == rock_layer 500): the Deep arm is
        // reached, flag24's strict upper bound (500 < 500) is false even with
        // a low lava line.
        let rock_hits = (1u64..400)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, true);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                let ev = make_ev(&w, 50, 500.0, true);
                stock.stock(&ev, &mut rng).iter().any(|r| r.kind == 906)
            })
            .count();
        assert_eq!(rock_hits, 0, "remix on the rock line closes the window");
    }

    /// The deep weapon prefixes ONCE (`:37320-37349`): the old copy rolled
    /// it twice (inside the pick helper AND at the call site). The witness
    /// replays the exact single-roll stream and pins the row's prefix to one
    /// `Prefix(-1)`.
    #[test]
    fn the_deep_weapon_prefixes_once() {
        use tr_core::worldgen::chest_stock::WorldGenRand;
        struct Rec {
            log: Vec<i32>,
            s: u64,
        }
        impl tr_core::worldgen::chest_stock::WorldGenRand for Rec {
            fn next(&mut self, max: i32) -> i32 {
                self.log.push(max);
                self.s = self
                    .s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                if max <= 0 {
                    0
                } else {
                    ((self.s >> 33) as i32) % max
                }
            }
            fn range(&mut self, lo: i32, hi: i32) -> i32 {
                self.next(hi - lo) + lo
            }
        }
        let mut w = deep_rig();
        put_chest(&mut w, 100, 340);
        w.lava_line = 500; // keep the lava gate off so the weapon branch runs
        let mut saw_weapon = false;
        for seed in 1u64..400 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = Rec {
                log: Vec::new(),
                s: seed,
            };
            let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 0, &mut rng);
            let Some(weapon) =
                rows.iter().find(|r| matches!(r.kind, 49 | 50 | 53 | 54 | 5011 | 975))
            else {
                continue;
            };
            // A natural deep chest draws nothing before the band: the ladder
            // opens `Next(7)` (the weapon pick), then the lava/extractinator
            // gates (`Next(20)`, `Next(15)`), and the single `Prefix(-1)`.
            assert!(
                rng.log.len() >= 3
                    && rng.log[0] == 7
                    && rng.log[1] == 20
                    && rng.log[2] == 15,
                "the ladder's lead draws (7,20,15): {:?}",
                &rng.log[..rng.log.len().min(6)]
            );
            let pick: u64 = match weapon.kind {
                49 => 0,
                50 => 1,
                53 => 2,
                54 => 3,
                5011 => 4,
                _ => 5,
            };
            let mut twin = Rec {
                log: Vec::new(),
                s: seed,
            };
            assert_eq!(twin.next(7) as u64, pick, "the weapon pick replays");
            twin.next(20);
            twin.next(15);
            let expected = deep_weapon_pick(&mut twin, pick);
            assert_eq!(
                u16::from(weapon.prefix),
                expected.prefix,
                "the deep weapon prefixes exactly once ({})",
                weapon.kind
            );
            saw_weapon = true;
            break;
        }
        assert!(saw_weapon, "the deep weapon branch runs on some stream");
    }

    /// Item 1 — the flag9 fairness ladder (`:36971-36992` mid /
    /// `:37272-37293` deep): the ShadowKey 329 and the RamRune 5465 are
    /// ONCE-per-world grants (`!genned || Next(3/8)==0`), the rune and the
    /// 6156 bracer prefix. The first dungeon chest grants both; a second
    /// needs the odds roll. W4-c33d: the ladder is `num10 > 0`-gated in the
    /// C# (`:36921`/`:37221`); the driver passes the real dungeon main
    /// (155, `GetDungeonLootAndChestStyle` default, `:36227`) so the
    /// `num10 > 0` arm runs, and a mainless (num10 == 0) probe is pinned
    /// negative below (the weapon ELSE branch writes no ladder rows).
    #[test]
    fn the_dungeon_fairness_grants_once_per_world() {
        let mut w = deep_rig();
        // `IsDungeon(i, k)` probes the chest's GROUND row (`WorldGen.cs:
        // 36199-36213`, called at `:36579` with the scan row k); the port
        // reads `(x + 1, y + 2)`, so the floor row (342) needs the wall.
        for dx in -2i32..=2 {
            for dy in -2i32..=2 {
                let i = w.index(100 + dx, 340 + dy);
                w.tiles[i].wall = 8; // a dungeon wall
            }
        }
        put_chest(&mut w, 100, 340);
        // A seed whose SECOND chest misses both fairness odds rolls.
        let seed = (1u64..400)
            .find(|&s| {
                let mut stock = ChestStock::new(s, false);
                let mut rng = tr_core::UnifiedRandom::new(s as i32);
                let first = stock_chest_at(&mut stock, &w, 100, 340, false, 2, 21, 155, &mut rng);
                let second = stock_chest_at(&mut stock, &w, 100, 340, false, 2, 21, 155, &mut rng);
                let key = |rows: &[ChestItem]| rows.iter().filter(|r| r.kind == 329).count();
                let rune = |rows: &[ChestItem]| rows.iter().filter(|r| r.kind == 5465).count();
                key(&first) == 1 && rune(&first) == 1 && key(&second) == 0 && rune(&second) == 0
            })
            .expect("a seed whose second chest misses both fairness rolls exists");
        let mut stock = ChestStock::new(seed, false);
        let mut rng = tr_core::UnifiedRandom::new(seed as i32);
        let first = stock_chest_at(&mut stock, &w, 100, 340, false, 2, 21, 155, &mut rng);
        assert!(first.iter().any(|r| r.kind == 329), "the first chest grants the key");
        assert!(first.iter().any(|r| r.kind == 5465), "the first chest grants the rune");
        let second = stock_chest_at(&mut stock, &w, 100, 340, false, 2, 21, 155, &mut rng);
        assert!(!second.iter().any(|r| r.kind == 329), "the key does not repeat");
        assert!(!second.iter().any(|r| r.kind == 5465), "the rune does not repeat");
        // c4895: with `main_item == 0` the C# leaves `num10 == 0`, so the
        // flag9 ladder (inside `if (num10 > 0)`, `:36921`/`:37221`) does NOT
        // run — the arm's weapon ELSE branch runs instead and writes no
        // 329/5465/6156.
        let mut stock0 = ChestStock::new(seed, false);
        let mut rng0 = tr_core::UnifiedRandom::new(seed as i32);
        let mainless = stock_chest_at(&mut stock0, &w, 100, 340, false, 2, 21, 0, &mut rng0);
        assert!(
            !mainless.iter().any(|r| matches!(r.kind, 329 | 5465 | 6156)),
            "a mainless dungeon chest rolls no flag9 ladder (C# num10 == 0 branch)"
        );
        // W4-c33d: the locked biome chest (style 26, flag10) skips the
        // ladder entirely — its caller-preset main 1260 rides slot 0 but
        // no ShadowKey/RamRune/bracer draws (`:36971`/`:37272` !flag10).
        let mut stock_l = ChestStock::new(seed, false);
        let mut rng_l = tr_core::UnifiedRandom::new(seed as i32);
        let locked = stock_chest_at(&mut stock_l, &w, 100, 340, false, 26, 21, 1260, &mut rng_l);
        assert!(
            !locked.iter().any(|r| matches!(r.kind, 329 | 5465 | 6156)),
            "a locked biome chest rolls no flag9 ladder"
        );
    }

    /// Item 1 — the surface-gate fall-through (`:36643`): a preset-main
    /// chest at surface depth is NOT flag/flag6/flag11, so it takes the MID
    /// arm (`:36919`), not the surface consumables. A style-0 natural chest
    /// at the same depth keeps the surface arm.
    #[test]
    fn a_preset_main_at_surface_depth_takes_the_mid_arm() {
        let mut w = rig(); // surface 200, rock 240; y=199 is surface-band
        put_chest(&mut w, 100, 199);
        // The water main 186 at surface depth: the mid arm's common rows
        // (the 1/5 CloudinaBottle 52 / the bomb 166) — NOT the surface
        // weapon. Sweep for a mid-only row.
        let mid_row = (1u64..200).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 199, false, 17, 21, 186, &mut rng);
            rows[0].kind == 186 && rows.iter().any(|r| matches!(r.kind, 52 | 166))
        });
        assert!(mid_row, "the preset-main surface chest takes the mid common rows");
        // The style-0 natural chest keeps the surface weapon.
        let surface_weapon = (1u64..60).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 199, false, 0, 21, 0, &mut rng);
            rows.iter().any(|r| matches!(r.kind, 280 | 281 | 284 | 285 | 953 | 946 | 3068 | 3069 | 3084 | 4341 | 6165))
        });
        assert!(surface_weapon, "the style-0 natural chest keeps the surface arm");
    }

    /// Item 1 — the deepest band's bullet row (`:37652-37673`): the Next(2)
    /// pick is real — pick 1 writes the SilverBullet 278, or the
    /// TungstenBullet 4915 on a tungsten world (`SavedOreTiers.Silver==168`).
    /// c4896/c4898: the `num10 == 0` branch (`:37607`) is driven with kind
    /// 467 — a mainless kind-21 chest at floor_y > height-205 is flag8
    /// (`:36531-36535`) and takes the hell main instead.
    #[test]
    fn the_deepest_bullet_row_reads_the_silver_tier() {
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 200.0;
        w.rock_layer = 300.0;
        w.seed = 42;
        put_chest(&mut w, 100, 590); // y=590 >= height-250=350 → Deepest
        // Classic silver tier: the bullet row lands 265 or 278.
        let classic = (1u64..300).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 590, false, 0, 467, 0, &mut rng)
                .iter()
                .any(|r| r.kind == 278)
        });
        assert!(classic, "the classic silver tier writes the SilverBullet 278");
        // Tungsten tier: the same pick writes 4915 instead.
        w.ore_tiers.silver = 168;
        let tungsten = (1u64..300).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 590, false, 0, 467, 0, &mut rng)
                .iter()
                .any(|r| r.kind == 4915)
        });
        assert!(tungsten, "the tungsten tier writes the TungstenBullet 4915");
        // The kind-21 negative (c4898): the same floor is hell depth
        // (592 > 600 - 205 = 395), so a mainless kind-21 chest is flag8 and
        // takes the hell main instead of the num10 == 0 bullet ladder.
        let mut w21 = World::new("t".into(), 200, 600);
        w21.world_surface = 200.0;
        w21.rock_layer = 300.0;
        w21.seed = 42;
        put_chest(&mut w21, 100, 590);
        let mut stock = ChestStock::new(42, false);
        let mut rng = tr_core::UnifiedRandom::new(42);
        let rows = stock_chest_at(&mut stock, &w21, 100, 590, false, 0, 21, 0, &mut rng);
        assert_eq!(
            rows[0].kind, HELL_CHEST[0],
            "a mainless kind-21 chest at floor_y > height-205 is flag8 (the hell main)"
        );
    }

    /// Item 1 — the bar rows read the rolled ore tiers (`WorldGen.Reset`
    /// `:11270-11297`): an alternate-tier world writes the tin/lead/
    /// tungsten/platinum bars (703/704/705/706), not the classic ids.
    #[test]
    fn the_bar_rows_read_the_ore_tiers() {
        let mut w = deep_rig();
        put_chest(&mut w, 100, 340);
        w.ore_tiers = tr_core::ores::SavedOreTiers {
            copper: 166,
            iron: 167,
            silver: 168,
            gold: 169,
            ..tr_core::ores::SavedOreTiers::new()
        };
        let alt = (1u64..400).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 340, false, 0, 21, 0, &mut rng)
                .iter()
                .any(|r| matches!(r.kind, 705 | 706))
        });
        assert!(alt, "the alternate tiers write the tungsten/platinum bars");
    }

    /// Item 1 — the 3093/4345 surface bundles carry the two bonus stack
    /// draws (`:36776-36803`): the stack can exceed 1 (the old copy pinned
    /// it to 1 and dropped both draws).
    #[test]
    fn the_surface_bundles_roll_the_bonus_stacks() {
        let mut w = rig();
        put_chest(&mut w, 100, 199);
        let bonus = (1u64..400).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 199, false, 0, 21, 0, &mut rng)
                .iter()
                .any(|r| matches!(r.kind, 3093 | 4345) && r.stack > 1)
        });
        assert!(bonus, "a bundle lands a bonus stack on some stream");
    }

    /// Item 3 — the compose witness: the stocking hook fires on the d103
    /// core's `BuriedChestPlace` seam unchanged (style/kind/main ride the
    /// event). a09-CG07-4: drive the REAL seam (`tr_core::worldgen::
    /// chest_stock::stock_placed_chest`), which resolves the floor cell, the
    /// band and the context itself and writes the `World.chests` record — the
    /// old body called the test-only `stock_chest_at` shim and never touched
    /// the seam it claimed to pin.
    #[test]
    fn the_stocking_seam_composes_with_the_buried_chest_core() {
        use tr_core::worldgen::chest_stock::{
            stock_placed_chest, ChestSiteEvent, ChestStockHook, WorldGenRand,
        };
        let mut w = deep_rig();
        let mut saw_pair = false;
        for seed in 1u64..120 {
            let mut stock = ChestStock::new(seed, false);
            let mut hook = |ev: &ChestSiteEvent, rng: &mut dyn WorldGenRand| stock.stock(ev, rng);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let hook_ref: &mut ChestStockHook<'_> = &mut hook;
            stock_placed_chest(
                &mut w,
                Some(hook_ref),
                &mut rng,
                100,
                340,
                17,
                21,
                186,
                false,
            );
            let rec = w.chests.last().expect("the seam pushes a record");
            assert_eq!((rec.x, rec.y), (100, 340), "the anchor rides the record");
            assert_eq!(rec.slots[0].kind, 186, "the core's main rides slot 0");
            if rec.slots.iter().any(|r| matches!(r.kind, 4425 | 4460)) {
                saw_pair = true;
                break;
            }
        }
        assert!(saw_pair, "the style-17 flag5 pair fires through the shared seam");
    }

    /// W4-c33d chest-gen-final — the flag7 mushroom family (`:36567-36574`
    /// kind 21 style 32): the MID band rolls the 1/2 ShroomMinecart 4450
    /// and an INDEPENDENT 1/3 MushroomVanity set 4779+4780+4781
    /// (`:37069-37082`); the DEEP band's arm is an EITHER-OR (`:37393-
    /// :37409`). Both sit in the `num10 == 0` branch — a preset main skips
    /// them. The old copy had no flag7 arm at all.
    #[test]
    fn the_flag7_mushroom_rows_roll_the_two_band_shapes() {
        // Mid band (y=300 between surface 200 and rock 400).
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 200.0;
        w.rock_layer = 400.0;
        w.seed = 42;
        put_chest(&mut w, 100, 300);
        let mut cart = 0u32;
        let mut vanity = 0u32;
        let mut both = 0u32;
        for seed in 1u64..400 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 300, false, 32, 21, 0, &mut rng);
            let c = rows.iter().any(|r| r.kind == 4450);
            let v = rows.iter().any(|r| r.kind == 4779);
            if c {
                cart += 1;
            }
            if v {
                vanity += 1;
                // The vanity set lands as the full triple.
                assert!(rows.iter().any(|r| r.kind == 4780));
                assert!(rows.iter().any(|r| r.kind == 4781));
            }
            if c && v {
                both += 1;
            }
        }
        assert!(cart > 0, "the mid 1/2 minecart fires ({cart}/400)");
        assert!(vanity > 0, "the mid 1/3 vanity set fires ({vanity}/400)");
        assert!(both > 0, "the mid rolls are INDEPENDENT ({both}/400 both)");
        // Deep band (y=340, rock 300, height 600): the either-or — the
        // vanity set lands ONLY when the minecart does not.
        let mut wd = deep_rig();
        put_chest(&mut wd, 100, 340);
        let mut deep_cart = 0u32;
        let mut deep_vanity = 0u32;
        for seed in 1u64..400 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &wd, 100, 340, false, 32, 21, 0, &mut rng);
            let c = rows.iter().any(|r| r.kind == 4450);
            let v = rows.iter().any(|r| r.kind == 4779);
            assert!(!(c && v), "the deep arm is an either-or ({seed})");
            if c {
                deep_cart += 1;
            }
            if v {
                deep_vanity += 1;
            }
        }
        assert!(deep_cart > 0, "the deep minecart fires ({deep_cart}/400)");
        assert!(deep_vanity > 0, "the deep vanity set fires ({deep_vanity}/400)");
        // The preset-main negative: a style-32 chest WITH a main takes the
        // num10 > 0 branch — no flag7 draws on any stream.
        let preset_hits = (1u64..120)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &wd, 100, 340, false, 32, 21, 186, &mut rng)
                    .iter()
                    .any(|r| matches!(r.kind, 4450 | 4779))
            })
            .count();
        assert_eq!(preset_hits, 0, "a preset-main mushroom chest rolls no flag7");
    }

    /// W4-c33d chest-gen-final — the flag5 pair is `num10 > 0`-gated: a
    /// style-17 chest with NO main takes the weapon ELSE branch and rolls
    /// no 4425/4460 draws (`:36931-36941`/`:37261-37271` — the Water Chests callers
    /// always pre-set a main, so the arm always fires on the real sites).
    /// F024 c0566: `flag5` is the RESOLVED `num9 == 17`; at hell depth the
    /// mainless style-17 chest is retyped to num9 = 4 by the hell arm
    /// (`:36531-36541`) and takes the flag8 hell main (c4900/c4901).
    #[test]
    fn a_mainless_style_17_chest_rolls_no_flag5_pair() {
        // The hell fixture sits at a real hell depth: y=500 in the 600-tall
        // deep_rig (floor 502 > height - 205 = 395, `:36531`); the 500-tall
        // rig floor 232 and the deep floor 342 both sit above that line.
        for (y, mut w, hell) in [
            (230i32, rig(), false),
            (340, deep_rig(), false),
            (500, deep_rig(), true),
        ] {
            put_chest(&mut w, 100, y);
            for seed in 1u64..150 {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                let rows = stock_chest_at(&mut stock, &w, 100, y, hell, 17, 21, 0, &mut rng);
                assert!(
                    !rows.iter().any(|r| matches!(r.kind, 4425 | 4460)),
                    "a main-0 style-17 chest rolls no pair (y={y}, hell={hell})"
                );
                if hell {
                    // The hell arm rewrote num9 = 4 before the flag5 gate and
                    // filled num10 with the hell main (the synthetic table
                    // head): the style-17 rows never run.
                    assert_eq!(
                        rows[0].kind, HELL_CHEST[0],
                        "the hell arm retypes style 17 to num9 = 4 and takes the hell main (y={y})"
                    );
                }
            }
        }
    }

    /// W4-c33d chest-gen-final — the surface flag6 extras are `num10 > 0`-
    /// gated (`:36661-36682`): a natural style-0 chest inside a living-tree
    /// wall-244 probe rolls NO 5629/4429/4427/5528 draws; the tree's own
    /// 832-main chest does.
    #[test]
    fn the_surface_flag6_extras_need_a_preset_main() {
        let mut w = rig();
        for dx in -2i32..=0 {
            for dy in -2i32..=0 {
                let i = w.index(100 + dx, 197 + dy);
                w.tiles[i].wall = 244; // the living-tree passage wall
            }
        }
        put_chest(&mut w, 100, 198);
        // a09-CG07-7: the chest's floor is (101, 200); the living-tree probe
        // reads `Main.tile[i-1, num7-1]` = (100, 199), which `put_chest` just
        // wrote (wall 0), so set the passage wall on it.
        let i = w.index(100, 199);
        w.tiles[i].wall = 244;
        let family: &[u16] = &[5629, 4429, 4427, 5528];
        let plain_hits = (1u64..150)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 198, false, 0, 21, 0, &mut rng)
                    .iter()
                    .any(|r| family.contains(&r.kind))
            })
            .count();
        assert_eq!(plain_hits, 0, "a main-0 surface chest rolls no flag6 extras");
        let main_hits = (1u64..150)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 198, false, 12, 21, 832, &mut rng)
                    .iter()
                    .any(|r| family.contains(&r.kind))
            })
            .count();
        assert!(main_hits > 0, "the 832-main tree chest rolls the flag6 extras");
        // F024 c0567: flag6 requires kind 21 AND num9 == 12 (plus wall 244) —
        // the 832 main alone on a style-0 chest is NOT flag6.
        let style0_hits = (1u64..150)
            .filter(|&seed| {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                stock_chest_at(&mut stock, &w, 100, 198, false, 0, 21, 832, &mut rng)
                    .iter()
                    .any(|r| family.contains(&r.kind))
            })
            .count();
        assert_eq!(
            style0_hits, 0,
            "a style-0 832-main chest inside the wall-244 probe is not flag6"
        );
        // F024 c0567: `chestTileType == 21 && num9 == 12` outside wall 244
        // resets `num9 = 0; num10 = 0; flag = true` (`:36552-36557`) — the
        // 832 main is discarded (no 832, no flag6 rows) and the surface arm
        // rolls a weapon instead.
        let mut w0 = rig();
        put_chest(&mut w0, 100, 198);
        let reset_rows = (1u64..150).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w0, 100, 198, false, 12, 21, 832, &mut rng);
            assert!(
                !rows.iter().any(|r| r.kind == 832 || family.contains(&r.kind)),
                "the style-12 non-wall-244 reset discards the main and flag6 ({seed})"
            );
            rows.iter()
                .any(|r| matches!(r.kind, 280 | 281 | 284 | 285 | 953 | 946 | 3068 | 3069 | 3084 | 4341 | 6165))
        });
        assert!(reset_rows, "the reset chest takes the surface weapon arm");
        // c4897: the reset (`num9 = 0; num10 = 0; flag = true`, `:36552-36557`)
        // runs AFTER the flag8 gate, and `:36531` reads the PRE-reset
        // num10 = 832, so the same style-12 preset chest at hell depth (floor
        // 502 > height - 205 = 395) is NOT flag8: no hell main, and the
        // num10 == 0 deepest weapon (49/50/53/54, `:37609-37630`) stocks.
        let mut wh = deep_rig();
        put_chest(&mut wh, 100, 500);
        for seed in 1u64..40 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &wh, 100, 500, true, 12, 21, 832, &mut rng);
            assert!(
                matches!(rows[0].kind, 49 | 50 | 53 | 54),
                "the hell-depth style-12 preset chest resets to num10 = 0, not flag8 ({seed}: {})",
                rows[0].kind
            );
        }
    }

    // --- W5-chest-order: the RNG-order / flag-placement witnesses ----------

    /// W5-chest-order: the C# draws the deep family extras' flag2 `Next(5)`
    /// BEFORE the band's common rows (`:37411+`); the old port drew the
    /// flag2/3/4 extras AFTER `stock_band`. A deep style-11 ice chest: the
    /// style disjunct fires without the `num10 == 0` tile probe; the event
    /// carries main 0, so the hook's synthetic ice draw runs (`:36491` the
    /// Next(7) table pick, `:36496` the Next(20) Extractinator gate) and slot
    /// 0 is a classic ice-table id (no remix 725, and this stream's Next(20)
    /// is non-zero so no 997 override). The stream opens `Next(7)`. The flag2
    /// `Next(5)` must then sit immediately before the band's summon `Next(5)`
    /// and the 167 `Next(3)` — the contiguous 5,5,3 proves the extra came
    /// first (a band without the flag2 lead would show 5,3 and the extra's 5
    /// only after the band).
    #[test]
    fn w5_chest_order_the_deep_family_extras_precede_the_band_rows() {
        struct Rec {
            log: Vec<i32>,
            s: u64,
        }
        impl tr_core::worldgen::chest_stock::WorldGenRand for Rec {
            fn next(&mut self, max: i32) -> i32 {
                self.log.push(max);
                self.s = self
                    .s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                if max <= 0 {
                    0
                } else {
                    ((self.s >> 33) as i32) % max
                }
            }
            fn range(&mut self, lo: i32, hi: i32) -> i32 {
                self.next(hi - lo) + lo
            }
        }
        let mut w = deep_rig();
        // The ice floor cell the `:36480` probe reads (the chest would be at
        // `(99, 338)` in the real site; the shim only reads `(100, 340)`).
        let i = w.index(100, 340);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 147,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let mut stock = ChestStock::new(42, false);
        let mut rng = Rec { log: Vec::new(), s: 0x1234 };
        let ctx = tr_core::worldgen::chest_stock::context_at(&w, 100, 340);
        let ev = tr_core::worldgen::chest_stock::ChestSiteEvent {
            x: 100,
            y: 340,
            chest_style: 11,
            resolved_style: 11,
            chest_tile_type: 21,
            // The core now resolves the ice pick into `main_item`
            // (`buried_chest.rs` `:36491`); the shim passes 0 so the hook's
            // synthetic draw (the `Next(7)` ice pick) still runs here.
            main_item: 0,
            not_near_other_chests: false,
            hell: false,
            plain_wood: None,
            ctx,
            band: tr_core::worldgen::chest_stock::band_for_remix(
                340,
                w.world_surface,
                w.rock_layer,
                w.height,
                stock.remix,
                11,
            ),
            world_surface: w.world_surface,
            rock_layer: w.rock_layer,
            height: w.height,
            lava_line: w.lava_line,
            silver_is_tungsten: false,
            ore_tiers: w.ore_tiers,
            get_good: false,
            anniversary: false,
            rainbow: false,
            vampire: false,
            not_the_bees: false,
            dual_dungeons: false,
        };
        let rows = stock.stock(&ev, &mut rng);
        assert!(
            matches!(
                rows[0].kind,
                670 | 724 | 950 | 1319 | 987 | 1579 | 6153
            ),
            "the ice family pick stocks slot 0 (no 725 remix / 997 override on this stream) ({})",
            rows[0].kind
        );
        assert_eq!(
            rng.log.first().copied(),
            Some(7),
            "the ice pick Next(7) opens the stream: {:?}",
            &rng.log[..rng.log.len().min(8)]
        );
        // The flag2 extra's Next(5) is immediately followed by the band's own
        // summon Next(5) and the 167 Next(3) — contiguous proof it precedes
        // the band (a post-band extra would leave 5,3 first and the extra's 5
        // later).
        assert!(
            rng.log
                .windows(3)
                .any(|w| w[0] == 5 && w[1] == 5 && w[2] == 3),
            "the flag2 Next(5) precedes the band's 5,3: {:?}",
            &rng.log[..rng.log.len().min(12)]
        );
    }

    /// W5-chest-order: the flag2/flag3/flag4 extras live in the DEEP arm only
    /// (`:37226-37260`). The old `band != Surface && band != Deepest` gate
    /// wrongly admitted Mid and drew them there. A Mid-band ice chest stocks
    /// its ice main but never produces the flag2 3199.
    #[test]
    fn w5_chest_order_the_mid_band_draws_no_deep_family_extras() {
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 200.0;
        w.rock_layer = 400.0; // y=300 is the Mid band
        w.seed = 42;
        for x in 0..200 {
            for y in 300..303 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        let i = w.index(101, 302);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 147, // the ice floor probe (top-left (100,300) + (1,2))
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let any_3199 = (1u64..300).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 300, false, 0, 21, 0, &mut rng)
                .iter()
                .any(|r| r.kind == 3199)
        });
        assert!(
            !any_3199,
            "the mid band takes no flag2 3199 (the deep extras are Deep-only)"
        );
        let ice_main = (1u64..40).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 300, false, 0, 21, 0, &mut rng);
            matches!(
                rows[0].kind,
                670 | 724 | 950 | 1319 | 987 | 1579 | 6153 | 997
            )
        });
        assert!(ice_main, "the ice family main still stocks in the mid band");
    }

    /// W5-chest-order: `flag8` (`:36531-36541`) is `chestStyle == 4` OR a
    /// no-main chest below `maxTilesY - 205` — NOT the depth alone. A
    /// preset-main chest in the deepest band is not flag8 and draws none of
    /// the hell extras (`:37585-37605`); a mainless hell chest does.
    #[test]
    fn w5_chest_order_flag8_gates_the_hell_extras_on_the_family_not_depth() {
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 100.0;
        w.rock_layer = 200.0;
        w.seed = 42;
        w.lava_line = 300;
        for x in 0..200 {
            for y in 500..503 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        let hull: &[u16] = &[5010, 4443, 4737, 4551];
        // A preset water main in the deepest band (y=500 > height-250=350):
        // flag8 false → no hell extras on ANY stream.
        let preset_any = (1u64..200).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 500, true, 17, 21, 863, &mut rng)
                .iter()
                .any(|r| hull.contains(&r.kind))
        });
        assert!(!preset_any, "a preset-main deepest chest is not flag8");
        // A mainless hell chest IS flag8: the extras fire on some stream.
        let mainless = (1u64..400).any(|seed| {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            stock_chest_at(&mut stock, &w, 100, 500, true, 0, 21, 0, &mut rng)
                .iter()
                .any(|r| hull.contains(&r.kind))
        });
        assert!(mainless, "the mainless hell chest rolls the flag8 extras");
    }

    /// W5-chest-order: the deepest band's torch/glowstick stack is
    /// `Next(15) + 15` = 15..29 (`:37773-37792`), not the deep band's
    /// `Next(15, 31)` = 15..30. The old `ranged(15, 31)` could emit 30.
    #[test]
    fn w5_chest_order_the_deepest_torch_stack_is_15_to_29() {
        let mut w = World::new("t".into(), 200, 600);
        w.world_surface = 100.0;
        w.rock_layer = 200.0;
        w.seed = 42;
        for x in 0..200 {
            for y in 500..503 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        let mut samples = 0u32;
        for seed in 1u64..600 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 500, true, 0, 21, 0, &mut rng);
            for r in rows.iter().filter(|r| r.kind == 8 || r.kind == 282) {
                assert!(
                    (15..=29).contains(&r.stack),
                    "seed {seed}: the deepest torch stack {} escaped 15..29",
                    r.stack
                );
                samples += 1;
            }
        }
        assert!(samples > 0, "the deepest torch row fired on some stream");
    }

    /// A10-0001 / `WorldGen.cs:36480-36504` + `:36645-36649`: the ice arm's
    /// 1/20 Extractinator 997 is a RESOLVED ice main. A deep ice chest whose
    /// core pick is 997 (flag2 lit) must keep 997 in slot 0 and draw no
    /// `ice_chest_main` (`Next(7)` table + `Next(20)` override): the stream
    /// opens with the deep flag2 extra `Next(5)` followed by the band's own
    /// `Next(5)`, `Next(3)` (`5,5,3`), never `7,20`. The fallback path
    /// (resolved `num9 = 11`, `ctx.flag2` not carried) keeps both 997 and
    /// `flag2`; a preset 997 on another style (17) still lights no flag2.
    #[test]
    fn a10_0001_core_resolved_ice_997_is_not_rerolled_and_keeps_flag2() {
        struct Rec {
            log: Vec<i32>,
            s: u64,
        }
        impl tr_core::worldgen::chest_stock::WorldGenRand for Rec {
            fn next(&mut self, max: i32) -> i32 {
                self.log.push(max);
                self.s = self
                    .s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                if max <= 0 {
                    0
                } else {
                    ((self.s >> 33) as i32) % max
                }
            }
            fn range(&mut self, lo: i32, hi: i32) -> i32 {
                self.next(hi - lo) + lo
            }
        }
        let mut w = deep_rig();
        put_chest(&mut w, 100, 340);
        let run = |stock: &mut ChestStock,
                   w: &World,
                   raw_style: i32,
                   resolved_style: i32,
                   flag2: bool|
         -> (Vec<ChestItem>, Vec<i32>) {
            let mut ctx = tr_core::worldgen::chest_stock::context_at(w, 100, 340);
            ctx.flag2 = flag2;
            let ev = tr_core::worldgen::chest_stock::ChestSiteEvent {
                x: 100,
                y: 340,
                chest_style: raw_style,
                resolved_style,
                chest_tile_type: 21,
                main_item: 997,
                not_near_other_chests: false,
                hell: false,
                plain_wood: None,
                ctx,
                band: tr_core::worldgen::chest_stock::band_for_remix(
                    340,
                    w.world_surface,
                    w.rock_layer,
                    w.height,
                    stock.remix,
                    raw_style,
                ),
                world_surface: w.world_surface,
                rock_layer: w.rock_layer,
                height: w.height,
                lava_line: w.lava_line,
                silver_is_tungsten: false,
                ore_tiers: w.ore_tiers,
                get_good: false,
                anniversary: false,
                rainbow: false,
                vampire: false,
                not_the_bees: false,
                dual_dungeons: false,
            };
            let mut rng = Rec {
                log: Vec::new(),
                s: 0x1234,
            };
            let rows = stock.stock(&ev, &mut rng);
            (rows, rng.log)
        };
        // (a) placement-core path: raw style -1, resolved `num9 = 11`,
        // `ctx.flag2` carried by `stock_placed_chest_resolved`.
        let mut stock = ChestStock::new(42, false);
        let (rows, log) = run(&mut stock, &w, -1, 11, true);
        assert_eq!(rows[0].kind, 997, "the core-resolved Extractinator rides slot 0");
        assert_eq!(rows[0].prefix, 0, "997 takes no prefix (`:36648` CanHavePrefixes)");
        assert_eq!(
            &log[..3],
            &[5, 5, 3],
            "no ice re-roll: the deep flag2 extra Next(5) leads the band's 5,3 (never 7,20): {:?}",
            &log[..log.len().min(10)]
        );
        // (b) `fallback_buried_chest` path: a house style argument, resolved
        // `num9 = 11` from the ice arm, `ctx.flag2` not carried.
        let (rows, log) = run(&mut stock, &w, 0, 11, false);
        assert_eq!(rows[0].kind, 997, "the fallback path keeps the core-resolved 997");
        assert_eq!(
            &log[..3],
            &[5, 5, 3],
            "resolved num9 = 11 still lights flag2: the deep flag2 Next(5) fires: {:?}",
            &log[..log.len().min(10)]
        );
        // (c) a preset 997 on another style (17, the water chest) is not an
        // ice arm: no flag2 extra, and the style-17 flag5 pair opens the
        // stream (`2,2` then the band's `5,3`), never an ice re-roll.
        let (rows, log) = run(&mut stock, &w, 17, 17, false);
        assert_eq!(rows[0].kind, 997, "the preset 997 stays the chest main");
        assert_eq!(
            &log[..4],
            &[2, 2, 5, 3],
            "a preset 997 on style 17 does not light flag2 (no leading Next(5) extra): {:?}",
            &log[..log.len().min(10)]
        );
    }

    /// A10-0040 / `WorldGen.cs:36480-36504`: the ice arm's getGoodWorld 52
    /// override (`:36500-36503`) and its Drunk+Anniversary style-34 output
    /// (`:36487-36490`) are resolved ice mains too. Even when `ctx.flag2` is
    /// not carried, the hook must keep `flag2` for them (deep flag2 extra
    /// `Next(5)` leads the stream, no ice re-roll), while a 52 from another
    /// getGood arm (style 17 water chest) must not light it. Every tr-core
    /// placement call-site forwards the core-resolved `flag2` through
    /// `stock_placed_chest_resolved` instead of the `flag2: None` seam.
    #[test]
    fn a10_0040_ice_52_and_style34_keep_flag2_and_call_sites_forward_it() {
        struct Rec {
            log: Vec<i32>,
            s: u64,
        }
        impl tr_core::worldgen::chest_stock::WorldGenRand for Rec {
            fn next(&mut self, max: i32) -> i32 {
                self.log.push(max);
                self.s = self
                    .s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                if max <= 0 {
                    0
                } else {
                    ((self.s >> 33) as i32) % max
                }
            }
            fn range(&mut self, lo: i32, hi: i32) -> i32 {
                self.next(hi - lo) + lo
            }
        }
        let mut w = deep_rig();
        put_chest(&mut w, 100, 340);
        // The floor probe cell `(x + 1, y + 2)` is the converted ice-house
        // floor tile 197 (`HouseBuilder.cs:243`).
        let i101342 = w.index(101, 342);
        w.tiles[i101342].kind = 197;
        let run = |raw_style: i32,
                   resolved_style: i32,
                   kind: u16,
                   main: u16,
                   flag2: bool|
         -> (Vec<ChestItem>, Vec<i32>) {
            let mut stock = ChestStock::new(42, false);
            let mut ctx = tr_core::worldgen::chest_stock::context_at(&w, 101, 342);
            ctx.flag2 = flag2;
            let ev = tr_core::worldgen::chest_stock::ChestSiteEvent {
                x: 100,
                y: 340,
                chest_style: raw_style,
                resolved_style,
                chest_tile_type: kind,
                main_item: main,
                not_near_other_chests: false,
                hell: false,
                plain_wood: None,
                ctx,
                band: tr_core::worldgen::chest_stock::band_for_remix(
                    340,
                    w.world_surface,
                    w.rock_layer,
                    w.height,
                    stock.remix,
                    raw_style,
                ),
                world_surface: w.world_surface,
                rock_layer: w.rock_layer,
                height: w.height,
                lava_line: w.lava_line,
                silver_is_tungsten: false,
                ore_tiers: w.ore_tiers,
                get_good: false,
                anniversary: false,
                rainbow: false,
                vampire: false,
                not_the_bees: false,
                dual_dungeons: false,
            };
            let mut rng = Rec {
                log: Vec::new(),
                s: 0x1234,
            };
            let rows = stock.stock(&ev, &mut rng);
            (rows, rng.log)
        };
        // (a) getGood 52 / 1-in-20 997 from the ice probe on a house style
        // argument (raw 1, resolved num9 = 11), ctx.flag2 not carried: the
        // main rides slot 0 and the deep flag2 extra Next(5) leads the band's
        // 5,3 (never an ice re-roll `Next(7)`/`Next(20)`).
        for main in [52u16, 997] {
            let (rows, log) = run(1, 11, 21, main, false);
            assert_eq!(rows[0].kind, main, "the resolved ice {main} rides slot 0");
            assert_eq!(
                &log[..3],
                &[5, 5, 3],
                "ice {main}: flag2 leads with the deep Next(5), no ice re-roll: {:?}",
                &log[..log.len().min(10)]
            );
        }
        // (b) Drunk+TenthAnniversary ice house: raw style 34 / resolved 34,
        // ctx.flag2 not carried — the arm kept num9 = 34 (`:36487-36490`).
        for main in [52u16, 997] {
            let (rows, log) = run(34, 34, 21, main, false);
            assert_eq!(rows[0].kind, main, "the style-34 ice {main} rides slot 0");
            assert_eq!(
                &log[..3],
                &[5, 5, 3],
                "style-34 ice {main}: flag2 leads with the deep Next(5): {:?}",
                &log[..log.len().min(10)]
            );
        }
        // (c) probe ice with no resolved main (`num10 == 0`): the arm rolls
        // the seven-item table (`Next(7)` first).
        let (rows, log) = run(1, 11, 21, 0, false);
        assert!(
            matches!(rows[0].kind, 670 | 724 | 950 | 1319 | 725 | 987 | 1579 | 6153 | 997),
            "probe ice rolls an ice main: {}",
            rows[0].kind
        );
        assert_eq!(log[0], 7, "probe ice: the table Next(7) opens the stream");
        // (d) negative: a 52 on a non-ice getGood arm (style 17 water chest)
        // is not an ice main: no deep Next(5) lead, flag5's 2,2 pair opens.
        let (rows, log) = run(17, 17, 21, 52, false);
        assert_eq!(rows[0].kind, 52, "the preset 52 stays the chest main");
        assert_eq!(
            &log[..4],
            &[2, 2, 5, 3],
            "a style-17 52 does not light flag2: {:?}",
            &log[..log.len().min(10)]
        );
        // (e) every tr-core placement call-site forwards the core-resolved
        // flag2 through `stock_placed_chest_resolved`; no production caller of
        // the `flag2: None` `stock_placed_chest_plain_flag12` seam remains.
        for (name, src) in [
            ("water_chests.rs", include_str!("../../tr-core/src/worldgen/water_chests.rs")),
            ("dungeon.rs", include_str!("../../tr-core/src/worldgen/dungeon.rs")),
            ("living_trees.rs", include_str!("../../tr-core/src/worldgen/living_trees.rs")),
            ("islands.rs", include_str!("../../tr-core/src/worldgen/islands.rs")),
            ("mini_biomes.rs", include_str!("../../tr-core/src/worldgen/mini_biomes.rs")),
        ] {
            assert!(
                !src.contains("stock_placed_chest_plain_flag12("),
                "{name}: placement call-site still drops flag2"
            );
            assert!(
                src.contains("stock_placed_chest_resolved("),
                "{name}: placement call-site must forward flag2 via stock_placed_chest_resolved"
            );
        }
    }

    /// A10-0011 / `WorldGen.cs:37023-37035`: the mid band's `num10 == 0`
    /// weapon arm (`:36996-37035`) draws `Main.vampireSeed && Next(10) == 1`
    /// after the `Next(6)` pick, then `Next(2)` rewrites the SAME slot to
    /// 1800 / 900 with a fresh `Prefix(-1)`. The draw runs (Next(10)) on
    /// every vampire mid weapon even when it does not roll 1, and `== 0`
    /// does NOT reroll here (unlike the deep arm's `== 0`, `:37368`).
    #[test]
    fn a10_0011_mid_band_vampire_rerolls_the_weapon() {
        use tr_core::worldgen::chest_stock::WorldGenRand;
        /// `max - 1` on every draw, except the first `Next(10)` returns
        /// `roll10`; when that is 1 the immediately following draw (the
        /// 1800/900 `Next(2)`) returns `roll2`.
        struct VampScript {
            roll10: i32,
            roll2: i32,
            saw10: bool,
            pick_pending: bool,
            log: Vec<i32>,
        }
        impl WorldGenRand for VampScript {
            fn next(&mut self, max: i32) -> i32 {
                self.log.push(max);
                if self.pick_pending {
                    self.pick_pending = false;
                    return self.roll2;
                }
                if !self.saw10 && max == 10 {
                    self.saw10 = true;
                    if self.roll10 == 1 {
                        self.pick_pending = true;
                    }
                    return self.roll10;
                }
                if max == 4 {
                    return 0;
                }
                (max - 1).max(0)
            }
            fn range(&mut self, lo: i32, hi: i32) -> i32 {
                self.next(hi - lo) + lo
            }
        }
        let ctx = tr_core::worldgen::chest_stock::ChestCtx::default();
        let tiers = tr_core::ores::SavedOreTiers::new();
        let run = |roll10: i32, roll2: i32, vampire: bool| -> (Vec<Row>, Vec<i32>) {
            let mut genned_shadow_key = false;
            let mut genned_ram_rune = false;
            let mut rng = VampScript {
                roll10,
                roll2,
                saw10: false,
                pick_pending: false,
                log: Vec::new(),
            };
            let rows = stock_band_rows(
                Band::Mid,
                &ctx,
                1,
                21,
                false,
                false,
                false,
                false,
                false,
                300,
                900,
                200.0,
                400.0,
                false,
                false,
                false,
                false,
                vampire,
                false,
                &tiers,
                &mut genned_shadow_key,
                &mut genned_ram_rune,
                &mut rng,
            );
            (rows, rng.log)
        };
        let base_weapon = |kind: u16| matches!(kind, 49 | 50 | 53 | 54 | 5011 | 975);

        // Next(10) == 1, Next(2) == 0 → Bat Hook 1800 in the weapon slot.
        let (rows, log) = run(1, 0, true);
        assert_eq!(rows[0].kind, 1800, "tenth == 1, Next(2) == 0 → 1800");
        let ten = log.iter().position(|&m| m == 10).expect("the Next(10) draw runs");
        assert_eq!(log[ten + 1], 2, "Next(2) follows the Next(10) == 1");
        assert_eq!(
            log[ten + 2],
            20,
            "1800 is not prefixable: no Prefix(-1) draws, Next(20) follows"
        );

        // Next(10) == 1, Next(2) == 1 → Moon Stone 900; 900 is an accessory,
        // so the fresh Prefix(-1) (Next(4) gate) runs on the rewritten slot.
        let (rows, log) = run(1, 1, true);
        assert_eq!(rows[0].kind, 900, "tenth == 1, Next(2) == 1 → 900");
        let ten = log.iter().position(|&m| m == 10).expect("the Next(10) draw runs");
        assert_eq!(log[ten + 1], 2, "Next(2) follows the Next(10) == 1");
        if crate::prefix::rollable_prefixes(900).is_some() {
            assert_eq!(
                log[ten + 2],
                4,
                "the fresh Prefix(-1) gate draws on the rewritten 900"
            );
            assert_eq!(log[ten + 3], 20, "Next(20) follows the 900 prefix roll");
        }

        // Next(10) == 0 must NOT reroll in the mid band (C# is `== 1`): the
        // `Next(10)` is still spent, and the base weapon stays.
        let (rows, log) = run(0, 0, true);
        assert!(
            base_weapon(rows[0].kind),
            "Next(10) == 0 keeps the base mid weapon, got {}",
            rows[0].kind
        );
        let ten = log.iter().position(|&m| m == 10).expect("the Next(10) draw runs");
        assert_eq!(log[ten + 1], 20, "no Next(2) / Prefix when Next(10) != 1");

        // vampireSeed false: the `&&` short-circuits, no Next(10) at all.
        let (rows, log) = run(1, 0, false);
        assert!(base_weapon(rows[0].kind), "non-vampire keeps the base weapon");
        assert!(!log.contains(&10), "non-vampire spends no Next(10): {log:?}");
    }

    /// A10-0012 / `WorldGen.cs:36588-36621`: the noTraps swap rewrites the
    /// pyramid chest (main 848/857/934, style 1, kind 21) to kind 467 /
    /// style 4 AFTER `flag11` is set, so the flag survives: the swapped chest
    /// still takes the SURFACE arm at pyramid depth (no deep-only rows), the
    /// 848 arm keeps the Pharaoh'sRobe 866 in slot 1, and the tenth-anniversary
    /// pair appends after it. A mainless 467/style-4 chest is NOT flag11.
    #[test]
    fn a10_0012_notraps_pyramid_keeps_flag11_surface_arm() {
        let mut w = deep_rig(); // 200x600: floor 342 is a real Deep band
        put_chest(&mut w, 100, 340);
        let deep_only = [43u16, 5120, 167, 51, 41, 188, 73];
        let surface_only = [3093u16, 4345, 168, 965, 72, 9];
        let mut saw_surface = false;
        for main in [848u16, 857, 934] {
            for seed in 1u64..40 {
                let mut stock = ChestStock::new(seed, false);
                let mut rng = tr_core::UnifiedRandom::new(seed as i32);
                // The noTraps output: kind 467, style 4, pyramid main.
                let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 4, 467, main, &mut rng);
                assert_eq!(rows[0].kind, main, "slot 0 stays the pyramid main ({main}, {seed})");
                if main == 848 {
                    assert_eq!(rows[1].kind, PHARAOHS_ROBE, "the 848 arm keeps the Robe 866 in slot 1");
                } else {
                    assert!(
                        rows.get(1).map(|r| r.kind) != Some(PHARAOHS_ROBE),
                        "only the 848 arm writes the Robe ({main})"
                    );
                }
                for r in &rows {
                    assert!(
                        !deep_only.contains(&r.kind),
                        "the swapped pyramid chest takes the Surface arm, not Deep ({main}, {seed}): {:?}",
                        rows.iter().map(|r| r.kind).collect::<Vec<_>>()
                    );
                    if surface_only.contains(&r.kind) {
                        saw_surface = true;
                    }
                }
            }
        }
        assert!(saw_surface, "the Surface consumables roll on the swapped pyramid chest");
        // Negative: a noTraps-swapped mainless 467/style-4 chest is not a
        // pyramid, so it keeps its natural Deep ladder (no 848/866).
        let mut saw_deep_weapon = false;
        for seed in 1u64..60 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = stock_chest_at(&mut stock, &w, 100, 340, false, 4, 467, 0, &mut rng);
            assert!(rows.iter().all(|r| r.kind != 848 && r.kind != PHARAOHS_ROBE));
            if rows.iter().any(|r| matches!(r.kind, 49 | 50 | 53 | 54 | 5011 | 975)) {
                saw_deep_weapon = true;
            }
        }
        assert!(saw_deep_weapon, "a mainless 467/style-4 chest still rolls the deep weapon");
        // Tenth anniversary: `if (Main.tenthAnniversaryWorld & flag11)` appends
        // the 848/866 pair after the main + companions (`:36683-36687`).
        let mut wa = deep_rig();
        put_chest(&mut wa, 100, 340);
        wa.seeds |= tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY;
        for main in [848u16, 857, 934] {
            let mut stock = ChestStock::new(42, false);
            let mut rng = tr_core::UnifiedRandom::new(42);
            let rows = stock_chest_at(&mut stock, &wa, 100, 340, false, 4, 467, main, &mut rng);
            assert_eq!(rows[0].kind, main, "anniversary: main leads ({main})");
            let at = if main == 848 { 2 } else { 1 };
            assert_eq!(rows[at].kind, 848, "anniversary flag11 pair 848 ({main})");
            assert_eq!(rows[at + 1].kind, PHARAOHS_ROBE, "anniversary flag11 pair 866 ({main})");
        }
    }

    /// A10-0013 / `WorldGen.cs:36439-36463`, `:36531-36540`: the desert and
    /// hell arms set `flag3` / `flag8` BEFORE the getGoodWorld override
    /// rewrites `num10` to 52; the core then returns 52 as `main_item` with
    /// the arm's resolved style (10 / 4). The fallback path (raw house style 1,
    /// resolved 10/4) must still light the flags: flag3 mid draws 4423 instead
    /// of 166, flag3 deep draws the 4346/4066 extras, flag8 deepest draws the
    /// 5010/4443/4737/4551 extras and skips the 5597 gate's Next(4).
    #[test]
    fn a10_0013_get_good_52_keeps_flag3_and_flag8() {
        use tr_core::worldgen::chest_stock::{band_for_remix, context_at, ChestSiteEvent};
        let w = deep_rig();
        let run = |stock: &mut ChestStock,
                   floor_y: i32,
                   raw_style: i32,
                   resolved_style: i32,
                   kind: u16,
                   main: u16,
                   vampire: bool,
                   rng: &mut tr_core::UnifiedRandom|
         -> Vec<ChestItem> {
            let ctx = context_at(&w, 101, floor_y);
            let ev = ChestSiteEvent {
                x: 100,
                y: floor_y,
                chest_style: raw_style,
                resolved_style,
                chest_tile_type: kind,
                main_item: main,
                not_near_other_chests: false,
                hell: floor_y > w.height - 205,
                plain_wood: Some(false),
                ctx,
                band: band_for_remix(
                    floor_y,
                    w.world_surface,
                    w.rock_layer,
                    w.height,
                    stock.remix,
                    raw_style,
                ),
                world_surface: w.world_surface,
                rock_layer: w.rock_layer,
                height: w.height,
                lava_line: w.lava_line,
                silver_is_tungsten: false,
                ore_tiers: w.ore_tiers,
                get_good: false,
                anniversary: false,
                rainbow: false,
                vampire,
                not_the_bees: false,
                dual_dungeons: false,
            };
            stock.stock(&ev, rng)
        };

        // (a) flag3 Mid: fallback house (raw style 1) in the underground
        // desert → kind 467 / num9 10 / main 52. 4423 replaces 166.
        let mut saw_4423 = false;
        let mut saw_166 = false;
        for seed in 1u64..120 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = run(&mut stock, 298, 1, 10, 467, GET_GOOD_ITEM, false, &mut rng);
            assert_eq!(rows[0].kind, GET_GOOD_ITEM, "the resolved 52 leads ({seed})");
            for r in &rows {
                if r.kind == 4423 {
                    saw_4423 = true;
                }
                if r.kind == 166 {
                    saw_166 = true;
                }
            }
        }
        assert!(saw_4423, "flag3 Mid: the 1/3 FossilOre 4423 fires");
        assert!(!saw_166, "flag3 Mid: the Bomb 166 arm is the non-desert branch");
        // Negative: a non-desert Mid chest with the same 52 keeps 166.
        let mut plain_166 = false;
        for seed in 1u64..120 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = run(&mut stock, 298, 1, 1, 21, GET_GOOD_ITEM, false, &mut rng);
            for r in &rows {
                assert_ne!(r.kind, 4423, "a non-desert chest rolls no 4423 ({seed})");
                if r.kind == 166 {
                    plain_166 = true;
                }
            }
        }
        assert!(plain_166, "a non-desert Mid chest still rolls 166");

        // (b) flag3 Deep: the 1/7 4346 and 1/15 4066 extras ride flag3.
        let mut saw_4346 = false;
        let mut saw_4066 = false;
        for seed in 1u64..200 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = run(&mut stock, 340, 1, 10, 467, GET_GOOD_ITEM, false, &mut rng);
            assert_eq!(rows[0].kind, GET_GOOD_ITEM, "deep: the resolved 52 leads ({seed})");
            for r in &rows {
                if r.kind == 4346 {
                    saw_4346 = true;
                }
                if r.kind == 4066 {
                    saw_4066 = true;
                }
            }
        }
        assert!(saw_4346 && saw_4066, "flag3 Deep: both desert extras fire ({saw_4346}, {saw_4066})");
        for seed in 1u64..120 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = run(&mut stock, 340, 1, 1, 21, GET_GOOD_ITEM, false, &mut rng);
            assert!(
                rows.iter().all(|r| r.kind != 4346 && r.kind != 4066),
                "a non-flag3 Deep chest draws no desert extras ({seed})"
            );
        }

        // (c) flag8 Deepest: hell-depth kind-21 chest (raw style 1, resolved
        // 4, main 52, vampireSeed on) → the four hell extras fire and the
        // 5597 gate (vampire && ... && !flag8 && Next(4) == 0) is skipped.
        let mut saw_5010 = false;
        let mut saw_4443 = false;
        let mut saw_4737 = false;
        let mut saw_4551 = false;
        let mut saw_5597 = false;
        for seed in 1u64..250 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = run(&mut stock, 398, 1, 4, 21, GET_GOOD_ITEM, true, &mut rng);
            assert_eq!(rows[0].kind, GET_GOOD_ITEM, "deepest: the resolved 52 leads ({seed})");
            for r in &rows {
                match r.kind {
                    5010 => saw_5010 = true,
                    4443 => saw_4443 = true,
                    4737 => saw_4737 = true,
                    4551 => saw_4551 = true,
                    5597 => saw_5597 = true,
                    _ => {}
                }
            }
        }
        assert!(
            saw_5010 && saw_4443 && saw_4737 && saw_4551,
            "flag8: the four hell extras fire ({saw_5010}, {saw_4443}, {saw_4737}, {saw_4551})"
        );
        assert!(!saw_5597, "flag8 skips the 5597 vampire row (and its Next(4))");
        // Negative: a non-hell Deepest chest with the same 52 has flag8 false
        // and rolls the 5597 row (1/4) instead of the hell extras.
        let mut saw_plain_5597 = false;
        for seed in 1u64..120 {
            let mut stock = ChestStock::new(seed, false);
            let mut rng = tr_core::UnifiedRandom::new(seed as i32);
            let rows = run(&mut stock, 380, 1, 1, 21, GET_GOOD_ITEM, true, &mut rng);
            for r in &rows {
                assert!(
                    !matches!(r.kind, 5010 | 4443 | 4737 | 4551),
                    "a non-flag8 chest draws no hell extras ({seed})"
                );
                if r.kind == 5597 {
                    saw_plain_5597 = true;
                }
            }
        }
        assert!(saw_plain_5597, "a non-flag8 vampire chest still rolls 5597");
    }
}
