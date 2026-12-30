//! `WorldGen.AddBuriedChest` (`WorldGen.cs:36293-37984`) — the placement
//! core the chest passes ride: the down-scan for the solid floor, the
//! shimmer/planter-bulb aborts, the 5×5 boulder/altar exclusion, the
//! `flag15` style default, the family style dispatch, `PlaceChest`
//! (`:58401-58434`) with the `NearOtherChests` exclusion (`Chest.cs:539-553`),
//! and the `trySlope` flatten/restore.
//!
//! W4-g44 salvage graft (research/87 §KEEP-3): this is d103's
//! `buried_chest.rs` core (`eb018138`, unchanged at tip `339d9f6d`),
//! re-pointed onto the port's seams — `solid_tile` rides the shared
//! `edit::solid_tile`, the 467 place rides `edit::place_chest`,
//! the seed flags ride `ChestSeedFlags` resolved by the caller from the
//! world's stamped `SeedFlags`/`MicroSeedFlags`. The `Surface Chests` pass
//! that shared d103's file stays with d103 (this lane claims only the
//! core + the `IslandHouse` call site).
//!
//! W4-d103 pass 24 (the merge keep-one, research/87): the `Surface
//! Chests` pass (`:17240-17321`) half stays d103's own claim below.
//!
//! Deviations (the S1-A-4 seam, ANALYSIS "World chest loot"): the
//! stocking block (`:36218-37550`) lives in the tr-app hook
//! (`chest_stock::stock_placed_chest`) — ALL pre-`PlaceChest` family draws
//! run here, inside the placement loop at their C# position, on every
//! attempt: the desert/ice MAIN-ITEM draws (`:36459-36463`, `:36491-36503`)
//! and the getGoodWorld `Next(num)` overrides (desert `:36460`, ice
//! `:36500`, jungle `:36526`, hell `:36537`, style 17 `:36545`,
//! living-tree `:36561`, style 32 `:36570`). The resolved main returns in
//! `BuriedChestPlace::main_item` and the hook consumes that preset without
//! re-rolling. The `errorWorld`
//! style shuffle (`:36402-36430`) and the `noTraps` gold→mahogany swap
//! (`:36617-36621`) DO draw here — they change the placed tile, not the
//! loot. The `dualDungeons` desert-loot alternation
//! (`:36450-36454`) is ported (world state `desert_chest_loot_state`);
//! `SkipOnDualDungeons` (`:36475-36478`) clears `flag21` via the world-derived
//! `tile_runner::DualDungeonVeto` (same bounds + allDungeons sets as the
//! Dunes setup, no RNG). The `notTheBees` beach band
//! (`:36465-36479`) draws here; the `Main.starGame` /
//! `vampireSeed` / `rainbowStuff` loot arms ride the hook's deferrals.
//! `PlaceChest`'s `TileObject.CanPlace` is the port's `edit::place_chest`
//! 2×2 clearance (the edit.rs `PlaceChest` port); the chest record rides the
//! stocking hook.

use super::noise::Rng;
use crate::edit::place_chest;
use crate::tile::LiquidKind;
use crate::tiledata::{SET_BASIC_CHEST, SET_BOULDERS, TILE_SOLID_TOP};
use crate::world::World;

/// `WorldGen.beachDistance` (380 - the `evil.rs` slice; the Surface
/// Chests pass's ocean probe, W4-d103).
const BEACH_DISTANCE: i32 = 380;

/// `Main.wallDungeon` (`Main.cs:10884-10892`) — the `evil.rs` slice.
const WALL_DUNGEON: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];

/// The seed flags the dispatch reads — the step adapter resolves them
/// once (the `GenOptions`/micro-flag bundle).
#[derive(Clone, Copy, Default)]
pub(crate) struct ChestSeedFlags {
    pub remix: bool,
    pub get_good: bool,
    pub drunk: bool,
    pub anniversary: bool,
    pub not_the_bees: bool,
    pub dont_starve: bool,
    pub no_traps: bool,
    pub error_world: bool,
    pub crimson: bool,
    pub crimson_left: bool,
    /// `SecretSeed.dualDungeons.Enabled` (`MicroSeedFlags::DUAL_DUNGEONS`):
    /// the desert `flag20` loot alternation (`WorldGen.cs:36450-36454`) and
    /// the jungle-arm styles 8/29 disjunct (`:36505`).
    pub dual_dungeons: bool,
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`) — the
/// `edit/kill.rs::solid_tile` slice (OOB reads false via the try/catch).
fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && !t.inactive()
            // `A06-0015`: live `Main.tileSolid` (190/192/659/481-483/484/56
            // windows ride the World slots).
            && world.tile_solid_live(t.kind)
            && !TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
    })
}

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9640-9647`).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.IsUndergroundDesert` (`WorldGen.cs:36171-36197`): the
/// surface/15-85 % band gates, then the ±15 wall-187/216 probe.
fn is_underground_desert(world: &World, x: i32, y: i32, world_surface: f64, rock_layer: f64, remix: bool) -> bool {
    if (y as f64) < world_surface {
        return false;
    }
    if (x as f64) < world.width as f64 * 0.15 || (x as f64) > world.width as f64 * 0.85 {
        return false;
    }
    if remix && (y as f64) > rock_layer {
        return false;
    }
    for i in x - 15..=x + 15 {
        for j in y - 15..=y + 15 {
            if world.tile(i, j).is_some_and(|t| t.wall == 187 || t.wall == 216) {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.IsDungeon` (`WorldGen.cs:36199-36214`).
fn is_dungeon(world: &World, x: i32, y: i32, world_surface: f64) -> bool {
    if (y as f64) < world_surface || y >= world.height || x < 0 || x >= world.width {
        return false;
    }
    world.tile(x, y).is_some_and(|t| WALL_DUNGEON.contains(&t.wall))
}

/// `WorldGen.IsLockedDungeonBiomeChest` (`WorldGen.cs:36266-36285`).
fn is_locked_dungeon_biome_chest(chest_type: u16, style: i32) -> bool {
    match chest_type {
        21 => (23..=27).contains(&style),
        467 => style == 13,
        _ => false,
    }
}

/// `Chest.NearOtherChests` (`Chest.cs:539-553`): the 50×16 BasicChest
/// scan around `(x, y)`.
fn near_other_chests(world: &World, x: i32, y: i32) -> bool {
    for i in x - 25..x + 25 {
        for j in y - 8..y + 8 {
            if world
                .tile(i, j)
                .is_some_and(|t| t.active() && SET_BASIC_CHEST.has(t.kind))
            {
                return true;
            }
        }
    }
    false
}

/// `AddBuriedChest`'s `flag3` main tables (`WorldGen.cs:36459`):
/// `Utils.SelectRandom(genRand, …)` over the shallow four (4056, 4055,
/// 4262, 4263) or, when `flag20` holds, the deep three (4061, 4062, 4276).
const DESERT_CHEST_SHALLOW: [u16; 4] = [4056, 4055, 4262, 4263];
const DESERT_CHEST_DEEP: [u16; 3] = [4061, 4062, 4276];
/// The `flag2` ice main table (`WorldGen.cs:36491`): `Utils.SelectRandom`
/// over seven items, the remix 1319→725 swap (`:36492-36495`), the 1/20
/// Extractinator 997 (`:36496-36499`).
const ICE_CHEST: [u16; 7] = [670, 724, 950, 1319, 987, 1579, 6153];
/// The getGoodWorld override (`WorldGen.cs:36462`/`:36502`: `num10 = 52`).
const GET_GOOD_ITEM: u16 = 52;

/// The resolved placement — the core's output for the stocking seam.
pub(crate) struct BuriedChestPlace {
    /// The 2×2 top-left anchor (`PlaceChest(i-1, num7-1)`'s bottom-left
    /// origin lifted one row — the `mini_biomes.rs` precedent).
    pub x: i32,
    pub y: i32,
    pub style: i32,
    pub kind: u16,
    /// The resolved `num10`: the caller-preset `mainItemInChest` (`> 0`), or
    /// the core-drawn desert (`:36459-36463`) / ice (`:36491-36503`) / hell
    /// (`:36534`) pick. `0` only when no arm set a main (the hook rolls the
    /// synthetic fallback).
    pub main_item: u16,
    /// `flag14` — the hell arm advanced the counter.
    pub hell: bool,
    /// `flag` (`WorldGen.cs:36435-36438`, `:36550-36557`): the plain-wood
    /// style-0 (`chestStyle == 0`, or `-1` with `num9 == 0`) loot gate that
    /// feeds `(flag23 && (flag | flag6)) | flag11` (`:36643`). Consumed by
    /// the tr-app stocking hook (`chest_gen.rs`'s `flag0`) through
    /// `chest_stock::stock_placed_chest_plain` (drain `a02-BC1-5`).
    pub plain_wood: bool,
    /// `flag12` (`WorldGen.cs:36592-36594`): the PRE-retype sky/Island-House
    /// gate (`chestTileType == 21 && (num9 == 13 || num10 in
    /// {159, 65, 158, 2219})`) — captured before the remix/noTraps retype
    /// rewrites the chest to kind 467 (`:36595-36611`, `:36617-36621`), so the
    /// stocking hook can gate the 467 tail on the C# condition (c4855-c4858).
    pub flag12: bool,
    /// `flag2` (`WorldGen.cs:36480-36504`): the ice-family arm — the resolved
    /// `21:11`/`467:24` style disjuncts, the ice-floor probe inside the depth
    /// window, and the `flag21` notTheBees beach-band disjunct
    /// (`:36465-36479`). Carried to the stocking hook as
    /// `chest_stock::ChestCtx::flag2` (q00170).
    pub flag2: bool,
}

/// `WorldGen.AddBuriedChest` (`WorldGen.cs:36293-37984`), the placement
/// core. `gv_hell` is the `GenVars.hellChest` counter (advanced on the
/// hell arm's success, `:36626-36633`) and `hell_items` the shuffled
/// `GenVars.hellChestItem` table (`:36534`'s main pick);
/// `hive_high`/`hive_low` are the `GenVars.desertHiveHigh/Low` pair the
/// desert `flag20` reads (`:36457`). The desert/ice family main picks
/// (`:36459`, `:36491`) and the getGoodWorld `Next(num)` overrides
/// (`:36460`, `:36500`, `:36526`, `:36537`, `:36545`, `:36561`, `:36570`)
/// draw here at their C# position before `PlaceChest` and return in
/// `BuriedChestPlace::main_item`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_buried_chest(
    world: &mut World,
    i: i32,
    j: i32,
    main_item: u16,
    not_near_other_chests: bool,
    chest_style: i32,
    try_slope: bool,
    chest_tile_type: u16,
    world_surface: f64,
    rock_layer: f64,
    flags: ChestSeedFlags,
    hive_high: i32,
    hive_low: i32,
    gv_hell: &mut usize,
    hell_items: &[u16],
    rng: &mut Rng,
) -> Option<BuriedChestPlace> {
    add_buried_chest_with_generating_dungeon(
        world,
        i,
        j,
        main_item,
        not_near_other_chests,
        chest_style,
        try_slope,
        chest_tile_type,
        world_surface,
        rock_layer,
        flags,
        hive_high,
        hive_low,
        gv_hell,
        hell_items,
        rng,
        false,
    )
}

/// [`add_buried_chest`] with the C# `GenVars.CurrentDungeonGenVars.
/// GeneratingDungeon` gate (`WorldGen.cs:36508`): inside the dungeon pass the
/// jungle arm leaves the caller's style/type alone.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_buried_chest_with_generating_dungeon(
    world: &mut World,
    i: i32,
    j: i32,
    main_item: u16,
    not_near_other_chests: bool,
    chest_style: i32,
    try_slope: bool,
    chest_tile_type: u16,
    world_surface: f64,
    rock_layer: f64,
    flags: ChestSeedFlags,
    hive_high: i32,
    hive_low: i32,
    gv_hell: &mut usize,
    hell_items: &[u16],
    rng: &mut Rng,
    generating_dungeon: bool,
) -> Option<BuriedChestPlace> {
    let preset_main = main_item;
    let mut chest_tile_type = if chest_tile_type == 0 { 21 } else { chest_tile_type };
    // `:36300-36304` — the anniversary rarity denominator (`num = 15`; the
    // loot overrides use it for the getGoodWorld draws).
    let mut num = 15;
    if flags.anniversary {
        num *= 3;
    }
    // `:36475-36478` — `SkipOnDualDungeons(i, num7)` runs inside the
    // notTheBees beach band; build the dual-dungeon veto once per attempt
    // when that seed combo is live (the probe draws no RNG).
    let dual_skip = if flags.dual_dungeons
        && flags.not_the_bees
        && !flags.remix
        && !flags.dont_starve
    {
        super::tile_runner::DualDungeonVeto::for_world(world)
    } else {
        None
    };
    for k in j..world.height - 10 {
        // `mainItemInChest` is the parameter; each scan row re-reads it
        // (`int num10 = 0; … if (mainItemInChest >= 0) num10 = mainItemInChest;`).
        let mut main_item = preset_main;
        let mut num2: i32 = -1;
        let mut num3: i32 = -1;
        // `:36322-36329` — the shimmer / planter's-bulb aborts.
        if world.tile(i, k).is_some_and(|t| {
            (t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer)
                || (t.active() && t.kind == 231)
        }) {
            return None;
        }
        // `:36330-36360` — the trySlope arm: the style-17 61×61 chest
        // exclusion, then the two top-slope flattens (restored on failure).
        if try_slope
            && world.tile(i, k).is_some_and(|t| {
                t.active() && world.tile_solid_live(t.kind) && !TILE_SOLID_TOP.has(t.kind)
            })
        {
            if chest_style == 17 {
                for l in i - 30..=i + 30 {
                    for m in k - 30..=k + 30 {
                        if !in_world(world, l, m, 5) {
                            return None;
                        }
                        if world
                            .tile(l, m)
                            .is_some_and(|t| t.active() && (t.kind == 21 || t.kind == 467))
                        {
                            return None;
                        }
                    }
                }
            }
            if world.tile(i - 1, k).is_some_and(|t| t.top_slope()) {
                num2 = world.tile(i - 1, k).map_or(0, |t| t.slope() as i32);
                if let Some(t) = world.tile_mut(i - 1, k) {
                    t.set_slope(0);
                }
            }
            if world.tile(i, k).is_some_and(|t| t.top_slope()) {
                num3 = world.tile(i, k).map_or(0, |t| t.slope() as i32);
                if let Some(t) = world.tile_mut(i, k) {
                    t.set_slope(0);
                }
            }
        }
        // `:36361-36364` — the remix centre-bottom abort.
        if flags.remix
            && (i as f64) > world.width as f64 * 0.37
            && (i as f64) < world.width as f64 * 0.63
            && k > world.height - 250
        {
            return None;
        }
        // `:36365-36375` — the 5×5 boulder/altar exclusion (fluff 100).
        for n in i - 2..=i + 2 {
            for m in k - 2..=k + 2 {
                if in_world(world, n, m, 100)
                    && world.tile(n, m).is_some_and(|t| {
                        t.active() && (SET_BOULDERS.has(t.kind) || t.kind == 26 || t.kind == 237)
                    })
                {
                    return None;
                }
            }
        }
        // `:36376-36379` — the floor gate.
        if !solid_tile(world, i, k) {
            continue;
        }
        let num7 = k;
        // `:36380-36401` — the style default (flag15) and the overrides.
        let mut num9;
        let mut num10: i32 = 0;
        let flag15 = if flags.remix {
            num7 < world.height - 400
        } else {
            (num7 as f64) >= world_surface + 25.0
        };
        num9 = if flag15 || num10 > 0 { 1 } else { 0 };
        if chest_style >= 0 {
            num9 = chest_style;
        }
        // `:36398-36401` — mainItemInChest >= 0 always (the default 0).
        num10 = main_item as i32;
        // `:36402-36430` — the errorWorld style shuffle (a placement draw).
        if flags.error_world && chest_tile_type == 21 && rng.range(0, 2) == 0 {
            let mut num11: i32 = -1;
            match num9 {
                1 | 11 | 12 | 13 | 15 => num11 = 6,
                0 => num11 = 5,
                _ => {}
            }
            if num11 > -1 {
                if rng.range(0, 3) == 0 {
                    num11 = rng.range(0, 52);
                    while (18..=27).contains(&num11) {
                        num11 = rng.range(0, 52);
                    }
                }
                num9 = num11;
            }
        }
        // `:36431-36434` — the seed combo flags.
        let flag16 = flags.remix && flags.get_good;
        let flag17 = flags.drunk && flags.anniversary;
        let flag18 = flags.not_the_bees && flags.anniversary;
        let flag19 = chest_tile_type == 21;
        // `:36435-36438` — the plain-wood loot flag: style 0, or `-1` with
        // the resolved `num9 == 0` (the caller's `chestStyle` is still the
        // argument, so both spellings are the plain wood chest).
        let mut flag = false;
        if chest_tile_type == 21 && (chest_style == 0 || (chest_style == -1 && num9 == 0)) {
            flag = true;
        }
        let mut flag14 = false;
        // `:36439-36464` — the desert arm (flag3): the style/kind swap
        // fires on the world-state probe; the main pick draws here.
        if (chest_tile_type == 467 && chest_style == 10)
            || ((chest_tile_type == 21 && chest_style == 42) & flag16)
            || (num10 == 0
                && num7 <= world.height - 205
                && is_underground_desert(world, i, k, world_surface, rock_layer, flags.remix))
        {
            num9 = 10;
            chest_tile_type = 467;
            if (flag16 && chest_style == 42) & flag19 {
                num9 = 42;
                chest_tile_type = 21;
            }
            // `:36449-36458` — flag20: the dualDungeons desert-loot
            // alternation (`GenVars.CurrentDungeonGenVars.desertChestLootState`),
            // else the hive-depth test.
            let flag20 = if flags.dual_dungeons {
                let state = world.desert_chest_loot_state;
                world.desert_chest_loot_state = !state;
                state
            } else {
                num7 > (hive_high * 3 + hive_low * 4) / 7
            };
            // `:36459` — `Utils.SelectRandom` (`choices[random.Next(len)]`):
            // the shallow four, or the deep three when flag20 holds.
            let table: &[u16] = if flag20 {
                &DESERT_CHEST_DEEP
            } else {
                &DESERT_CHEST_SHALLOW
            };
            num10 = table[rng.range(0, table.len() as i32) as usize] as i32;
            // `:36460-36463` — the getGoodWorld override.
            if flags.get_good && rng.range(0, num) == 0 {
                num10 = GET_GOOD_ITEM as i32;
            }
            main_item = num10 as u16;
        }
        // `:36465-36479` — the notTheBees beach band (flag21): the honey
        // band under the ocean-side ice conversion, drawn before the ice arm
        // so a hit feeds the `| flag21` disjunct below.
        let mut flag21 = false;
        if flags.not_the_bees && !flags.remix && !flags.dont_starve {
            let num12 = world.lava_line + rng.range(0, 5);
            let num13 = world_surface as i32 + rng.range(-2, 3) + 35;
            // `:36470` — the C# computes and discards `(num12 + num13) / 2`.
            if num7 > num13
                && num7 <= num12
                && (i < BEACH_DISTANCE + 180 - rng.range(-2, 3)
                    || i > world.width - BEACH_DISTANCE - 180 + rng.range(-2, 3))
            {
                flag21 = true;
            }
            // `:36475-36478` — `SkipOnDualDungeons(i, num7)` clears the flag
            // when the cell lies inside any potential dungeon outer bounds and
            // is a considered dungeon/cracked tile or dungeon wall/edge/glass
            // wall (`allDungeons: true`); draws no RNG.
            if dual_skip
                .as_ref()
                .is_some_and(|dual| dual.skip_on_dual_dungeons(world, i, num7))
            {
                flag21 = false;
            }
        }
        // `:36480-36504` — the ice arm (flag2).
        let mut flag2 = false;
        let floor_kind = world.tile(i, k).map_or(0, |t| t.kind);
        if (chest_tile_type == 21 && chest_style == 11)
            || (chest_tile_type == 467 && chest_style == 24)
            || (num10 == 0
                && (num7 as f64) >= world_surface + 25.0
                && num7 <= world.height - 205
                && ((matches!(floor_kind, 147 | 161 | 162 | 197)) | flag21))
        {
            flag2 = true;
            if chest_tile_type == 21 {
                num9 = 11;
            }
            if flag17 && chest_tile_type == 21 && chest_style == 34 {
                num9 = 34;
            }
            // `:36491` — `Utils.SelectRandom` over the seven-item table.
            num10 = ICE_CHEST[rng.range(0, ICE_CHEST.len() as i32) as usize] as i32;
            // `:36492-36495` — the remix SnowballCannon 1319 → IceBow 725 swap.
            if flags.remix && num10 == 1319 {
                num10 = 725;
            }
            // `:36496-36499` — the 1/20 Extractinator 997 override.
            if rng.range(0, 20) == 0 {
                num10 = 997;
            }
            // `:36500-36503` — the getGoodWorld override.
            if flags.get_good && rng.range(0, num) == 0 {
                num10 = GET_GOOD_ITEM as i32;
            }
            main_item = num10 as u16;
        }
        // `:36505-36530` — the jungle arm (flag4).
        if (chest_tile_type == 21
            && (chest_style == 10
                || ((chest_style == 8 || chest_style == 29) && flags.dual_dungeons)
                || ((chest_style == 29) & flag18)))
            || ((chest_tile_type == 467 && chest_style == 11) & flag18)
            || num10 == 211
            || num10 == 212
            || num10 == 213
            || num10 == 753
        {
            // `:36508-36512` — only the non-dungeon passes rewrite kind/style.
            if !generating_dungeon {
                num9 = 10;
                chest_tile_type = 21;
            }
            if flag18 {
                if (chest_style == 29) & flag19 {
                    num9 = 29;
                    chest_tile_type = 21;
                } else if chest_style == 11 && !flag19 {
                    num9 = 11;
                    chest_tile_type = 467;
                }
            }
            // `:36526-36529` — the jungle arm's getGoodWorld override.
            if flags.get_good && rng.range(0, num) == 0 {
                num10 = GET_GOOD_ITEM as i32;
                main_item = GET_GOOD_ITEM;
            }
        }
        // `:36531-36541` — the hell arm (flag8/flag14): the main item is
        // the shuffled table's current entry (`:36534`, the counter advances
        // on success below); the getGoodWorld override (`:36537`) draws here.
        if chest_tile_type == 21 && (chest_style == 4 || (num7 > world.height - 205 && num10 == 0))
        {
            num9 = 4;
            // `:36534` — `num10 = GenVars.hellChestItem[GenVars.hellChest]`;
            // the port's return field is `main_item` (a02-S10-5).
            if let Some(&item) = hell_items.get(*gv_hell) {
                num10 = item as i32;
                main_item = item;
            }
            // `:36537-36540` — the hell arm's getGoodWorld override.
            if flags.get_good && rng.range(0, num) == 0 {
                num10 = GET_GOOD_ITEM as i32;
                main_item = GET_GOOD_ITEM;
            }
            flag14 = true;
        }
        // `:36542-36549` — the water-chest style-17 arm (flag5): only the
        // getGoodWorld override draws here.
        if chest_tile_type == 21 && num9 == 17 && flags.get_good && rng.range(0, num) == 0 {
            num10 = GET_GOOD_ITEM as i32;
            main_item = GET_GOOD_ITEM;
        }
        // `:36550-36565` — the living-tree arm (flag6): the wall-244 probe
        // at the anchor's upper-left decides style 12 vs the wood reset
        // (the reset also arms the plain-wood loot `flag`, `:36556`).
        if chest_tile_type == 21 && num9 == 12 {
            if world.tile(i - 1, num7 - 1).map_or(0, |t| t.wall) != 244 {
                num9 = 0;
                num10 = 0;
                // `:36555`: `num10 = 0;` -- the port's returned `main_item`
                // mirrors `num10`, so the caller's preset must be cleared too.
                main_item = 0;
                flag = true;
            } else if flags.get_good && rng.range(0, num) == 0 {
                // `:36561-36564` — the living-tree arm's getGoodWorld override.
                num10 = GET_GOOD_ITEM as i32;
                main_item = GET_GOOD_ITEM;
            }
        }
        // `:36567-36574` — the mushroom style-32 arm (flag7): only the
        // getGoodWorld override draws here.
        if chest_tile_type == 21 && num9 == 32 && flags.get_good && rng.range(0, num) == 0 {
            num10 = GET_GOOD_ITEM as i32;
            main_item = GET_GOOD_ITEM;
        }
        // `:36579-36587` — the dungeon / locked-biome flags (flag9/flag10)
        // gate loot only (the hook's ctx.dungeon probe).
        let _flag9 = (chest_tile_type == 21 && num9 != 0 && is_dungeon(world, i, k, world_surface))
            || is_locked_dungeon_biome_chest(chest_tile_type, num9);
        // `:36592-36611` — the sky/water arm (flag12): the remix evil swap.
        // THE island-house arm — style 13 or the cycle's 159/65/158/2219
        // mains read true here; the plain remix world retypes the chest
        // to the evil flavour (crimson 43 wood / corrupt 3 mahogany).
        let mut flag12 = false;
        if chest_tile_type == 21 && (num9 == 13 || num10 == 159 || num10 == 65 || num10 == 158 || num10 == 2219)
        {
            flag12 = true;
            if flags.remix && !flags.get_good && !flags.anniversary {
                let mut flag22 = flags.crimson;
                if flags.drunk {
                    flag22 = (flags.crimson_left && i < world.width / 2)
                        || (!flags.crimson_left && i > world.width / 2);
                }
                if flag22 {
                    num9 = 43;
                } else {
                    chest_tile_type = 467;
                    num9 = 3;
                }
            }
        }
        // `:36613-36616` — the 939 water override (num10 == 0 only).
        if (num10 == 939 || (chest_tile_type == 21 && num9 == 15) || (chest_tile_type == 467 && num9 == 2))
            && num10 == 0
        {
            num10 = 939;
        }
        // `:36617-36621` — the noTraps gold→mahogany swap (a placement draw).
        if flags.no_traps && num9 == 1 && chest_tile_type == 21 && (!flags.remix || rng.range(0, 3) == 0)
        {
            num9 = 4;
            chest_tile_type = 467;
        }
        let _ = num; // the getGoodWorld denominator (also used above for desert/ice)
        // `:36622` — PlaceChest(i-1, num7-1): the boulder-under veto, the
        // NearOtherChests exclusion, the 2×2 place. `(ax, ay)` is the
        // TOP-left row; the C# `y` is the bottom row (`ay + 1`),
        // `edit::place_chest` keeps that contract and runs the
        // `TileObject.CanPlace` + `Place` pair.
        let (ax, ay) = (i - 1, num7 - 2);
        let boulder_under = [ax, ax + 1].iter().any(|&xx| {
            world.tile(xx, ay + 2).is_some_and(|t| SET_BOULDERS.has(t.kind))
        });
        // A06-0065 / `TileObject.CanPlace` (`TileObject.cs:388`): the
        // AnchorBottom test reads the LIVE `Main.tileSolid[type]` table. The
        // static `TILE_SOLID` behind `place_chest` ignores the pass windows
        // (162/232 non-solid in the temple/water-chest slots), so a floor
        // cell lifted by a live slot refuses the placement here.
        let floor_window_refused = [ax, ax + 1].iter().any(|&xx| {
            world
                .tile(xx, ay + 2)
                .is_some_and(|t| t.active() && !world.tile_solid_live(t.kind))
        });
        let mut placed = false;
        if !boulder_under && !floor_window_refused {
            let near = not_near_other_chests && near_other_chests(world, ax - 1, ay);
            if !near {
                placed = place_chest(world, ax, ay + 1, chest_tile_type, num9).is_some();
            }
        }
        if placed {
            // `:36626-36633` — the hell counter advance.
            if flag14 {
                *gv_hell += 1;
                if *gv_hell >= hell_items.len() {
                    *gv_hell = 0;
                }
            }
            return Some(BuriedChestPlace {
                x: ax,
                y: ay,
                style: num9,
                kind: chest_tile_type,
                hell: flag14,
                plain_wood: flag,
                flag12,
                flag2,
                main_item,
            });
        }
        // `:37970-37980` — the trySlope restore on failure.
        if try_slope {
            if num2 > -1 {
                if let Some(t) = world.tile_mut(i - 1, k) {
                    t.set_slope(num2 as u8);
                }
            }
            if num3 > -1 {
                if let Some(t) = world.tile_mut(i, k) {
                    t.set_slope(num3 as u8);
                }
            }
        }
        return None;
    }
    None
}

/// `WorldGen.oceanDepths` (`WorldGen.cs:10989-11000`) — the `evil.rs`
/// slice.
fn ocean_depths(world: &World, x: i32, y: i32, ocean_level: f64) -> bool {
    if y as f64 > ocean_level {
        return false;
    }
    x < BEACH_DISTANCE || x > world.width - BEACH_DISTANCE
}

/// The `Surface Chests` pass (`WorldGen.cs:17240-17321`): `width * 0.005`
/// chests in the surface band, the wall-2/59/244 gate (remix bypasses),
/// the ±50 living-tree search over active origins, the 2000-failure
/// budget (100 on a skyblock world, `:17245-17249`). The skyblock/noSurface
/// gates live in the step adapter.
/// Sub-vanilla size guard: the x bands need > 600 wide (the ocean re-draw
/// is `Next(300, maxTilesX - 300)`, `:17268-17269`) and the y band needs
/// `worldSurfaceLow <= worldSurface` — the C# `Next(min, max)` throws only
/// when `min > max`, and an *empty* band still runs `Sample()`
/// (`UnifiedRandom.cs:121-133`), so equality must fall through to the
/// draw (`:17259`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn pass_surface_chests(
    world: &mut World,
    gv: &mut super::pipeline::GenVars,
    world_surface_low: f64,
    world_surface: f64,
    rock_layer: f64,
    flags: ChestSeedFlags,
    rng: &mut Rng,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) {
    if world.width <= 600 || (world_surface_low as i32) > world_surface as i32 {
        return;
    }
    // `:17245-17249` — `int num = 2000; if (skyblockWorldGen) { num = 100; }`.
    // The step adapter writes `opts.flags` to `world.seeds` before the passes
    // run, so the skyblock bit is the C# `skyblockWorldGen` without adding a
    // parameter to the caller (`pipeline.rs` is outside this fix job).
    let failure_budget = if world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK) {
        100
    } else {
        2000
    };
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    let count = (world.width as f64 * 0.005) as i32;
    for _ in 0..count {
        let mut flag = false;
        let mut num2 = 0;
        while !flag {
            // `:17147-17160` — the point pair; remix redraws the y over
            // the deep band, classic re-draws both out of the oceans.
            let mut num3 = rng.range(200, world.width - 200);
            let mut num4 = rng.range(world_surface_low as i32, world_surface as i32);
            if flags.remix {
                num4 = rng.range(world.height - 400, world.height - 150);
            } else {
                while ocean_depths(world, num3, num4, ocean_level) {
                    num3 = rng.range(300, world.width - 300);
                    num4 = rng.range(world_surface_low as i32, world_surface as i32);
                }
            }
            // `:17161-17194` — the wall gate / the living-tree search.
            let mut flag2 = false;
            let mut flag3 = false;
            let cell = world.tile(num3, num4);
            if !cell.is_some_and(|t| t.active()) {
                let wall = cell.map_or(0, |t| t.wall);
                if wall == 2 || wall == 59 || wall == 244 || flags.remix {
                    if wall == 244 {
                        flag2 = true;
                    }
                    flag3 = true;
                }
            } else {
                // `:17288-17289` — the scan window is anchored on the
                // pre-scan origins; the `num3 = j; num4 = k` writes below
                // move only the post-scan placement, not the bounds.
                let num6 = num3;
                let num7 = num4;
                let mut num8 = 1;
                for j in (num6 - 50..=num6 + 50).step_by(2) {
                    for k in (num7 - 50..=num7 + 50).step_by(2) {
                        if (k as f64) < world_surface
                            && world.tile(j, k).is_some_and(|t| !t.active() && t.wall == 244)
                            && rng.range(0, num8) == 0
                        {
                            flag2 = true;
                            num8 += 1;
                            flag3 = true;
                            num3 = j;
                            num4 = k;
                        }
                    }
                }
            }
            // `:17195-17206` — the place + the budget. The caller's
            // `chestStyle` is `if (wall == 244) 12 else -1` (`:17306`).
            let caller_style = if flag2 { 12 } else { -1 };
            let placed = if flag3 {
                add_buried_chest(
                    world, num3, num4, 0, true, caller_style, false, 0,
                    world_surface, rock_layer, flags,
                    gv.desert_hive_high, gv.desert_hive_low,
                    &mut gv.hell_chest, &gv.hell_chest_item, rng,
                )
            } else {
                None
            };
            if let Some(p) = placed {
                // The stocking hook takes BOTH the caller's `chestStyle`
                // argument (`:36435`, `:36439`, `:36505`, `:36531`, `:37219`)
                // and the resolved `num9` (`p.style`, `:36542-36613`).
                super::chest_stock::stock_placed_chest_resolved(
                    world, stock.as_deref_mut(), rng, p.x, p.y, caller_style, p.style, p.kind,
                    p.main_item, true, Some(p.plain_wood), p.flag12, p.flag2,
                );
                flag = true;
            } else {
                num2 += 1;
                if num2 >= failure_budget {
                    flag = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    /// A stone world with an air pocket at rows 60-63 over the floor row
    /// 64 — a chest at x=50 scans down to k=64 and anchors at (49, 62).
    fn pocket_world() -> World {
        let mut world = World::new("bc".into(), 800, 500);
        for y in 0..500 {
            for x in 0..800 {
                let i = world.index(x, y);
                world.tiles[i].kind = 1;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for y in 60..64 {
            for x in 47..54 {
                let i = world.index(x, y);
                world.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        world
    }

    fn flags() -> ChestSeedFlags {
        ChestSeedFlags::default()
    }

    #[test]
    fn buried_chest_places_on_the_floor() {
        let mut world = pocket_world();
        let mut hell = 0usize;
        let p = add_buried_chest(
            &mut world, 50, 60, 0, false, -1, false, 0,
            100.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        let p = p.expect("the pocket floor takes the chest");
        assert_eq!((p.x, p.y), (49, 62));
        assert_eq!(p.style, 0, "above worldSurface+25 → the wood default");
        assert!(p.plain_wood, "style 0 / chestStyle -1 + num9 0 arms the loot flag");
        assert!(world.tile(49, 62).is_some_and(|t| t.active() && t.kind == 21));
    }

    #[test]
    fn buried_chest_gold_style_below_the_surface_pad() {
        let mut world = pocket_world();
        let mut hell = 0usize;
        // worldSurface 20 → the floor row 64 is below 20+25 → style 1.
        let p = add_buried_chest(
            &mut world, 50, 60, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        let p = p.unwrap();
        assert_eq!(p.style, 1);
        assert!(!p.plain_wood, "style 1 is not the plain-wood gate");
    }

    #[test]
    fn buried_chest_shimmer_column_aborts() {
        let mut world = pocket_world();
        let i = world.index(50, 61);
        world.tiles[i].liquid = 255;
        world.tiles[i].flags |= crate::tile::FLAG_LIQUID_SHIMMER;
        let mut hell = 0usize;
        let p = add_buried_chest(
            &mut world, 50, 60, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        assert!(p.is_none(), "the shimmer aborts the scan");
    }

    #[test]
    fn buried_chest_larva_column_aborts() {
        // `:36326-36329` — the plantera bulb 231 anywhere in the scan
        // column refuses the chest (the d104 veto, now inside the core).
        let mut world = pocket_world();
        let i = world.index(50, 61);
        world.tiles[i].kind = 231;
        world.tiles[i].flags |= FLAG_ACTIVE;
        let mut hell = 0usize;
        let p = add_buried_chest(
            &mut world, 50, 60, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        assert!(p.is_none(), "the larva aborts the scan");
    }

    #[test]
    fn buried_chest_boulder_exclusion_aborts() {
        // A boulder (138) inside the 5×5 box — but the fluff-100 gate
        // needs the cell ≥100 from every edge; the pocket sits deep.
        let mut world = World::new("bc2".into(), 800, 500);
        for y in 0..500 {
            for x in 0..800 {
                let i = world.index(x, y);
                world.tiles[i].kind = 1;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for y in 260..264 {
            for x in 347..354 {
                let i = world.index(x, y);
                world.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        let b = world.index(350, 262);
        world.tiles[b].kind = 138;
        world.tiles[b].flags |= FLAG_ACTIVE;
        let mut hell = 0usize;
        let p = add_buried_chest(
            &mut world, 350, 260, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        assert!(p.is_none(), "the boulder aborts the scan");
    }

    #[test]
    fn buried_chest_altar_exclusion_aborts() {
        // `:36370` — the demon altar 26 / Lihzahrd altar 237 twins of the
        // boulder veto (the d104 slice's second arm, inside the core).
        // The fluff-100 gate needs the deep pocket (the boulder test's).
        for altar in [26u16, 237] {
            let mut world = World::new("bc3".into(), 800, 500);
            for y in 0..500 {
                for x in 0..800 {
                    let i = world.index(x, y);
                    world.tiles[i].kind = 1;
                    world.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            for y in 260..264 {
                for x in 347..354 {
                    let i = world.index(x, y);
                    world.tiles[i].flags &= !FLAG_ACTIVE;
                }
            }
            let a = world.index(352, 263);
            world.tiles[a].kind = altar;
            world.tiles[a].flags |= FLAG_ACTIVE;
            let mut hell = 0usize;
            let p = add_buried_chest(
                &mut world, 350, 260, 0, false, -1, false, 0,
                20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
            );
            assert!(p.is_none(), "the altar {altar} aborts the scan");
        }
    }

    #[test]
    fn near_other_chests_blocks_the_second() {
        // `Chest.NearOtherChests(x-1, y-1)`'s 50×16 window around the
        // bottom-left anchor: a basic chest inside it refuses the place
        // when `notNearOtherChests` is set. Plant one inside the window
        // of the (49, 62) anchor — centre (48, 62), x 23..72 / y 54..69
        // (`Chest.cs:541-543`: `i < x + 25`, `j < y + 8`).
        let mut world = pocket_world();
        let c = world.index(45, 60);
        world.tiles[c].kind = 21;
        world.tiles[c].flags |= FLAG_ACTIVE;
        let mut hell = 0usize;
        let p = add_buried_chest(
            &mut world, 50, 60, 0, true, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        assert!(p.is_none(), "NearOtherChests refuses the neighbour");
        // Without the flag the same site places (the window is opt-in).
        let mut world2 = pocket_world();
        let c2 = world2.index(45, 60);
        world2.tiles[c2].kind = 21;
        world2.tiles[c2].flags |= FLAG_ACTIVE;
        let p2 = add_buried_chest(
            &mut world2, 50, 60, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        assert!(p2.is_some(), "notNearOtherChests=false ignores the window");
        // Boundary cells of `NearOtherChests(48, 62)`: x 23..=72, y 54..=69.
        let probe = |cx: i32, cy: i32| {
            let mut w = pocket_world();
            let idx = w.index(cx, cy);
            w.tiles[idx].kind = 21;
            w.tiles[idx].flags |= FLAG_ACTIVE;
            near_other_chests(&w, 48, 62)
        };
        for (x, y, hit) in [
            (23, 62, true), (22, 62, false),
            (72, 62, true), (73, 62, false),
            (48, 54, true), (48, 53, false),
            (48, 69, true), (48, 70, false),
        ] {
            assert_eq!(probe(x, y), hit, "NearOtherChests(48, 62) at ({x}, {y})");
        }
    }

    #[test]
    fn the_remix_sky_arm_retypes_the_chest_to_the_evil_flavour() {
        // `:36592-36611` — style 13 + the 159 main on a plain remix world:
        // crimson keeps the wood chest at style 43, corruption takes the
        // mahogany 467 at style 3. The drunk half-split picks by anchor x.
        for (crimson, kind, style) in [(true, 21u16, 43i32), (false, 467, 3)] {
            let mut world = pocket_world();
            let mut hell = 0usize;
            let f = ChestSeedFlags { remix: true, crimson, ..flags() };
            let p = add_buried_chest(
                &mut world, 50, 60, 159, false, 13, false, 0,
                100.0, 200.0, f, 500, 0, &mut hell, &[], &mut Rng(42),
            );
            let p = p.expect("the sky chest places");
            assert_eq!((p.kind, p.style), (kind, style), "crimson={crimson}");
            assert!(world.tile(p.x, p.y).is_some_and(|t| t.active() && t.kind == kind));
        }
        // getGood / anniversary close the swap — style 13 / kind 21 stay.
        for close in ["get_good", "anniversary"] {
            let mut world = pocket_world();
            let mut hell = 0usize;
            let mut f = ChestSeedFlags { remix: true, ..flags() };
            if close == "get_good" { f.get_good = true; } else { f.anniversary = true; }
            let p = add_buried_chest(
                &mut world, 50, 60, 159, false, 13, false, 0,
                100.0, 200.0, f, 500, 0, &mut hell, &[], &mut Rng(42),
            );
            let p = p.unwrap();
            assert_eq!((p.kind, p.style), (21, 13), "{close} closes the swap");
        }
    }

    /// W4-g44 biome-closeout (desert boundary witness, WRITTEN NOT RUN):
    /// the desert dispatch arm (`:36439-36464`) — a plain main-0 chest over
    /// a floor inside the underground-desert band retypes to the locked
    /// desert chest 467 style 10. `IsUndergroundDesert` (`:36171-36197`)
    /// is the wall-187/216 probe g40's hive paints (`DesertHive.Place`
    /// WALL_SANDSTONE 187 / WALL_HARDENED_SAND 216), NOT a GenVars read —
    /// the g40 entrance/hive residual moves the wall geometry, never this
    /// probe's shape. Boundary note: research/87 closeout §1.
    #[test]
    fn w4_g44_desert_arm_retypes_on_the_hive_wall_probe() {
        // A pocket seated mid-band: x=400 on the 800-wide world sits
        // inside the 15%..85% window (120..680); the floor row 64 is
        // below worldSurface 20 and above the height-205 ceiling
        // (500-205=295). The wall probe scans ±15 around (i, k).
        fn desert_pocket() -> World {
            let mut world = pocket_world();
            for y in 60..64 {
                for x in 397..404 {
                    let i = world.index(x, y);
                    world.tiles[i].flags &= !FLAG_ACTIVE;
                }
            }
            world
        }
        let mut world = desert_pocket();
        let w = world.index(402, 66);
        world.tiles[w].wall = 187;
        let mut hell = 0usize;
        let p = add_buried_chest(
            &mut world, 400, 60, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        let p = p.expect("the desert-band pocket floor takes the chest");
        assert_eq!((p.kind, p.style), (467, 10), "flag3 retypes the desert chest");
        assert!(world.tile(p.x, p.y).is_some_and(|t| t.active() && t.kind == 467));
        // The hardened-sand wall 216 is the same probe's second arm.
        let mut world2 = desert_pocket();
        let w2 = world2.index(402, 66);
        world2.tiles[w2].wall = 216;
        let p2 = add_buried_chest(
            &mut world2, 400, 60, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        assert_eq!(p2.map(|c| (c.kind, c.style)), Some((467, 10)));
        // No desert wall in the window: the plain wood/gold default stays
        // (style 1 — the floor is below worldSurface+25).
        let mut world3 = desert_pocket();
        let p3 = add_buried_chest(
            &mut world3, 400, 60, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        let p3 = p3.unwrap();
        assert_eq!((p3.kind, p3.style), (21, 1));
        // The band gates refuse the arm: the floor above worldSurface
        // (`:36173`, the first gate) keeps the wood default even with the
        // wall present.
        let mut world4 = desert_pocket();
        let w4 = world4.index(402, 66);
        world4.tiles[w4].wall = 187;
        let p4 = add_buried_chest(
            &mut world4, 400, 60, 0, false, -1, false, 0,
            100.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        );
        assert_eq!(p4.map(|c| (c.kind, c.style)), Some((21, 0)),
            "floor above worldSurface — IsUndergroundDesert refuses");
    }

    #[test]
    fn surface_chests_pass_is_deterministic_for_a_seed() {
        let base = pocket_world();
        let mut a = base.clone();
        let mut b = base.clone();
        let mut gva = super::super::pipeline::GenVars::default();
        let mut gvb = super::super::pipeline::GenVars::default();
        pass_surface_chests(&mut a, &mut gva, 10.0, 20.0, 200.0, flags(), &mut Rng(42), None);
        pass_surface_chests(&mut b, &mut gvb, 10.0, 20.0, 200.0, flags(), &mut Rng(42), None);
        assert_eq!(a.tiles, b.tiles, "a == b");
    }

    #[test]
    fn surface_chests_size_guard_draws_nothing() {
        let mut world = World::new("tiny".into(), 100, 100);
        let mut gv = super::super::pipeline::GenVars::default();
        let mut rng = Rng(0x5EED);
        pass_surface_chests(&mut world, &mut gv, 10.0, 20.0, 50.0, flags(), &mut rng, None);
        assert_eq!(rng.0, Rng(0x5EED).0, "the size guard draws nothing");
    }

    #[test]
    fn c3230_living_tree_reset_clears_the_returned_main_item() {
        // `WorldGen.cs:36550-36557`: a style-12 chest on a wall != 244 resets
        // `num9 = 0; num10 = 0; flag = true;`. The port's returned `main_item`
        // mirrors `num10`, so a caller preset (the living-tree chest's 832 /
        // 4281) must not survive the reset.
        let mut world = pocket_world();
        let mut hell = 0usize;
        let p = add_buried_chest(
            &mut world, 50, 60, 832, false, 12, false, 0,
            100.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        )
        .expect("the reset still places the plain-wood chest");
        assert_eq!(p.style, 0, "`:36554` num9 = 0");
        assert!(p.plain_wood, "`:36556` flag = true");
        assert_eq!(p.main_item, 0, "`:36555` num10 = 0 clears the preset");

        // The wall-244 arm keeps the preset (`:36558-36560` flag6 = true).
        let mut world = pocket_world();
        let idx = world.index(49, 63); // world.tile(i - 1, num7 - 1)
        world.tiles[idx].wall = 244;
        let mut hell = 0usize;
        let p = add_buried_chest(
            &mut world, 50, 60, 832, false, 12, false, 0,
            100.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        )
        .expect("the living-tree chest places");
        assert_eq!(p.style, 12, "wall 244 keeps the style-12 chest");
        assert_eq!(p.main_item, 832, "wall 244 keeps the living-tree main");
        assert!(!p.plain_wood, "wall 244 does not arm the plain-wood gate");
    }

    /// c3231 / a19-016: `SurfaceChests`' retry budget is 2000 failures, or
    /// 100 on a skyblock world (`WorldGen.cs:17245-17249`: `int num = 2000;
    /// if (skyblockWorldGen) { num = 100; }`). An all-active-stone world never
    /// passes the wall gate, so every attempt fails on the active scan (no
    /// scan draws); the draw ledger is the `(num3, num4)` pair plus the
    /// `oceanDepths` redraw loop (`:17266-17270`: `Next(300, width - 300)` +
    /// `Next(worldSurfaceLow, worldSurface)` until `num3` leaves the ocean
    /// bands `x < 380 || x > width - 380`, `:10989-11000`). `width * 0.005 = 4`
    /// outer loops spend `4 * 100` attempts instead of `4 * 2000`.
    #[test]
    fn c3231_surface_chests_skyblock_budget_is_100_failures() {
        let mut world = World::new("sky".into(), 800, 100);
        world.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        for t in world.tiles.iter_mut() {
            t.kind = 1; // stone: the active arm never takes a wall gate
            t.flags |= FLAG_ACTIVE;
            t.wall = 1;
        }
        let mut gv = super::super::pipeline::GenVars::default();
        let mut rng = Rng(42);
        pass_surface_chests(&mut world, &mut gv, 10.0, 20.0, 50.0, flags(), &mut rng, None);
        let mut replay = Rng(42);
        let ocean_level = (20.0 + 50.0) / 2.0 + 40.0; // `(worldSurface + rockLayer) / 2 + 40` (`:10989`)
        for _ in 0..(4 * 100) {
            let mut num3 = replay.range(200, 600);
            let mut num4 = replay.range(10, 20);
            while !((num4 as f64) > ocean_level) && (num3 < 380 || num3 > 800 - 380) {
                num3 = replay.range(300, 500);
                num4 = replay.range(10, 20);
            }
        }
        assert_eq!(rng.0, replay.0, "4 loops x 100 failed attempts + ocean redraws");
    }

    /// c30067/c30068: the desert (`:36459-36463`) and ice (`:36491-36503`)
    /// family mains draw INSIDE the placement loop at their C# position and
    /// return in `main_item`; the later `num10 == 0` gates (the hell arm
    /// `:36531`) see that non-zero value.
    #[test]
    fn c30067_desert_and_ice_mains_draw_in_core() {
        // Desert arm: a main-0 underground-desert pocket (shallow: flag20
        // false for floor 64 with the reset hive bounds (500, 0) → 214).
        let mut world = pocket_world();
        for y in 60..64 {
            for x in 397..404 {
                let i = world.index(x, y);
                world.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        let w = world.index(402, 66);
        world.tiles[w].wall = 187;
        let mut hell = 0usize;
        let mut rng = Rng(42);
        let p = add_buried_chest(
            &mut world, 400, 60, 0, false, -1, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut rng,
        )
        .expect("the desert pocket places");
        assert_eq!((p.kind, p.style), (467, 10));
        let mut rep = Rng(42);
        let pick = DESERT_CHEST_SHALLOW[rep.range(0, 4) as usize];
        assert_eq!(p.main_item, pick, "the desert arm drew the shallow SelectRandom");
        assert_eq!(rng.0, rep.0, "the desert arm draws exactly one Next(4)");

        // Ice arm: a kind-21 style-11 chest below the hell line (floor 304 >
        // 500 - 205) takes the ice arm, which sets num10 — so the later hell
        // `num10 == 0` disjunct does NOT fire (C# `:36491`, `:36531`).
        let mut world = pocket_world();
        for y in 300..304 {
            for x in 47..54 {
                let i = world.index(x, y);
                world.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        let mut hell = 0usize;
        let mut rng = Rng(42);
        let p = add_buried_chest(
            &mut world, 50, 300, 0, false, 11, false, 0,
            20.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut rng,
        )
        .expect("the style-11 chest places");
        assert_eq!((p.kind, p.style, p.hell), (21, 11, false), "the ice num10 keeps the hell arm off");
        let mut rep = Rng(42);
        let mut item = ICE_CHEST[rep.range(0, 7) as usize];
        if rep.range(0, 20) == 0 {
            item = 997;
        }
        assert_eq!(p.main_item, item, "the ice arm drew SelectRandom + the 1/20 override");
        assert_eq!(rng.0, rep.0, "the ice arm draws Next(7) then Next(20)");
    }

    /// A06-0103 / `WorldGen.cs:36475-36478,25363-25379`: `SkipOnDualDungeons`
    /// clears the notTheBees beach-band `flag21` when the floor cell lies in
    /// any potential dungeon outer bounds and is a considered dungeon tile or
    /// carries a dungeon wall/edge/glass wall (`allDungeons: true`), drawing
    /// no RNG. Left bounds on 800×500 (surface 125): x 40..359, y 135..290;
    /// right bounds x 440..760.
    #[test]
    fn a06_0103_skip_on_dual_dungeons_clears_flag21() {
        use crate::seeds::MicroSeedFlags;
        let place_at = |x: i32, floor_kind: u16, floor_wall: u16, dual: bool| {
            let mut world = pocket_world();
            for y in 196..200 {
                for xx in (x - 3)..=(x + 3) {
                    let idx = world.index(xx, y);
                    world.tiles[idx].flags &= !FLAG_ACTIVE;
                }
            }
            let f = world.index(x, 200);
            world.tiles[f].kind = floor_kind;
            world.tiles[f].wall = floor_wall;
            if dual {
                world.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::DUAL_DUNGEONS);
            }
            let f = ChestSeedFlags { not_the_bees: true, dual_dungeons: dual, ..flags() };
            let mut hell = 0usize;
            add_buried_chest(
                &mut world, x, 196, 0, false, -1, false, 0,
                100.0, 200.0, f, 500, 0, &mut hell, &[], &mut Rng(42),
            )
        };
        // Dungeon wall 7 in the left outer bounds clears flag21: the stone
        // floor skips the ice arm (default style 1 instead of style 11).
        let p = place_at(50, 1, 7, true).expect("chest places");
        assert!(!p.flag2, "dungeon wall in bounds clears flag21");
        assert_eq!((p.kind, p.style), (21, 1));
        // Active considered dungeon tile (41, MAIN_TILE_DUNGEON) in bounds.
        let p = place_at(50, 41, 0, true).expect("chest places");
        assert!(!p.flag2, "dungeon brick in bounds clears flag21");
        assert_eq!((p.kind, p.style), (21, 1));
        // Glass wall 21 and Snow window edge wall 31 (style-set arm).
        for wall_id in [21u16, 31] {
            let p = place_at(50, 1, wall_id, true).expect("chest places");
            assert!(!p.flag2, "wall {wall_id} in bounds clears flag21");
            assert_eq!((p.kind, p.style), (21, 1));
        }
        // Control: same cell without a dungeon tile/wall takes the ice arm.
        let p = place_at(50, 1, 0, true).expect("chest places");
        assert!(p.flag2, "plain floor keeps the beach-band ice arm");
        assert_eq!((p.kind, p.style), (21, 11));
        // Control: dungeon wall in the centre gap (outside both outer rects).
        let p = place_at(400, 1, 7, true).expect("chest places");
        assert!(p.flag2, "outside potential dungeon bounds no skip");
        assert_eq!((p.kind, p.style), (21, 11));
        // Control: classic world (dual off) with the same wall.
        let p = place_at(50, 1, 7, false).expect("chest places");
        assert!(p.flag2, "classic world has no dual skip");
        assert_eq!((p.kind, p.style), (21, 11));
    }

    /// C1111 / `WorldGen.cs:36508`: the jungle arm rewrites 21:10 only when
    /// `GeneratingDungeon` is false; during the dungeon pass the caller's
    /// style/type survive (main item 211 here, style 0).
    #[test]
    fn a5_c1111_dungeon_pass_keeps_jungle_arm_style() {
        let place = |generating_dungeon: bool| {
            let mut world = pocket_world();
            let mut hell = 0usize;
            add_buried_chest_with_generating_dungeon(
                &mut world, 50, 60, 211, false, -1, false, 21,
                100.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
                generating_dungeon,
            )
            .expect("chest places")
        };
        let outside = place(false);
        assert_eq!(
            (outside.kind, outside.style),
            (21, 10),
            "outside the dungeon pass the jungle arm rewrites 21:10"
        );
        let inside = place(true);
        assert_eq!(
            (inside.kind, inside.style),
            (21, 0),
            "GeneratingDungeon leaves the caller's style/type alone"
        );
        // The legacy entry point keeps the outside-dungeon behaviour.
        let mut world = pocket_world();
        let mut hell = 0usize;
        let legacy = add_buried_chest(
            &mut world, 50, 60, 211, false, -1, false, 21,
            100.0, 200.0, flags(), 500, 0, &mut hell, &[], &mut Rng(42),
        )
        .expect("chest places");
        assert_eq!((legacy.kind, legacy.style), (21, 10));
    }
}
