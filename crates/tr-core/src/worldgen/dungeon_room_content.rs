//! The dual-dungeon room-content slice — the unclaimed remainder of the
//! `DungeonGlobal*` furniture family the W4 lanes left open:
//!
//! - the cracked-brick solidity toggle + chance roll
//!   (`WorldGen.SetCrackedBrickSolidity`, `WorldGen.cs:11048-11053`;
//!   `DungeonHallSettings.CrackedBrickChance`, `DungeonHallSettings.cs:15`;
//!   the `NextDouble() <= chance` roll, `LegacyDungeonHall.cs:209-211`),
//! - the dual `isDungeonTile`/`isCrackedBrick`/… set clones + the
//!   `IsConsidered*` family (`DungeonCrawler.cs:133-183`,
//!   `DungeonUtils.cs:1851-1999`),
//! - the room-object helpers `GenerateDungeonWaterCandle`/`PotionBottle`/
//!   `Pot`/`Book` + `FirstSolid` (`DungeonUtils.cs:387-428/:532-561`),
//! - the shelf-style rolls (`DungeonCrawler.cs:260-271`) and the
//!   `DungeonGlobalBookshelves` pass (`DungeonGlobalBookshelves.cs:23-207`),
//! - the GroundFurniture selection layer (R2): the wall-keyed default
//!   item rows + the style substitution chain + the `Next(13)` kind
//!   ladder + the area tables + the budget scalars
//!   (`DungeonGlobalGroundFurniture.cs:37-63/:191-218/:275-554/:862-873`).
//!   The placement tail (`:555-857`) needs the room/hall object lists —
//!   the wiring round's seam.
//!
//! Claim census (this lane's UNCLAIMED verification): no pushed W4 branch
//! diff touches these symbols; c32 owns the style TABLES (its
//! `dungeon_styles.rs` defers the `:111-128` dual list arms, the `:139-183`
//! set clones and `GetPlatformStyle`/`GetWindowPlatformStyle` explicitly),
//! d107 owns the drunk re-rolls/remix bands/SurfaceCaves gates and the
//! `dualDungeons` PRUNING fix (its P1), not the world content.
//!
//! The style rows below carry ONLY the fields this slice consumes (the
//! set-clone walk + `GetStyleForWall` + `GetPlatformStyle` +
//! `GetBookshelfMinMaxSizes`) — the full furniture/chest tables are c32's
//! `DungeonStyleData`; the merger dedupes these rows onto that struct.
//! `GetPlatformStyle`'s `ItemID.Sets.DerivedPlacementDetails` read
//! (`DungeonGenerationStyleData.cs:150-158`) is resolved here as a cited
//! static table of the platform items' `placeStyle` values (Item.cs rows
//! cited per entry) — c32 deferred the lookup to the tr-app `itemdata`
//! seam; the values are boot-static, so the pure port needs no item store.
//!
//! WIRED: `dungeon.rs::generate_dungeon` calls [`bookshelves`] on every
//! world, [`ground_furniture`]/[`paintings`] on a classic world and
//! [`ground_furniture_dual`] on a `dualDungeons` world (the C#
//! `DungeonType.DualDungeon` dispatch at `DungeonCrawler.cs:499` →
//! `DungeonGlobalGroundFurniture.cs:19-32`). Each pass carries its own
//! per-pass stream, so a classic world's draws/tiles are unchanged.
//! `furniture_style_items` carries every `DungeonGenerationStyles` row the
//! dual quads can reach, including style 7 (`GlowingMushroom`) and its
//! mushroom item rows.

use crate::tile::{Tile, FLAG_ACTIVE};
use crate::world::World;

use super::dungeon::{DungeonEntranceType, DungeonRoomRecord, HallSeed};
use super::dungeon_bounds::DungeonBounds;
use super::dungeon_features::{is_dungeon_wall, DungeonFootprint, FeatureKind, DUNGEON_WALLS};
use super::noise::Rng;
use super::place_helpers::{
    place_1x2, place_1x_x, place_2x1, place_2x2, place_2x3_wall, place_2x_x, place_3x2,
    place_3x2_wall, place_3x3, place_3x3_wall, place_3x4, place_4x2, place_4x3_wall,
    place_6x4_wall, place_on_table_1x1,
};

// --- the cracked-brick family ----------------------------------------------

/// `WorldGen.SetCrackedBrickSolidity` (`WorldGen.cs:11048-11053`): the C#
/// mutates `Main.tileSolid[481/482/483]` — false while the crawl runs
/// (`DungeonCrawler.MakeDungeon`, `:369`), true after `SmoothWorld`
/// (`WorldGen.cs:16521`), false again at its tail (`:16709`).
///
/// The port's `tiledata::TILE_SOLID` is a GENERATED static table (never
/// hand-edited), so there is no mutable solidity table to poke. This port
/// keeps the toggle as EXPLICIT STATE the solidity queries read:
/// [`CrackedSolidity`] is threaded through [`first_solid`] (the only
/// solidity consumer in this slice); a caller modelling the crawl window
/// passes `false`, the post-SmoothWorld passes `true`. The static table's
/// boot value for 481-483 is `true` (the post-smooth state). Deviation
/// recorded in the lane doc (12k-f24-worldgen-gated.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrackedSolidity(pub bool);

impl CrackedSolidity {
    /// `Main.tileSolid[kind]` with the `SetCrackedBrickSolidity` override
    /// applied to the cracked triple (`TileID.Sets.CrackedBricks`,
    /// `TileID.cs:183`: 481/482/483).
    pub fn solid_kind(&self, kind: u16) -> bool {
        if crate::tiledata::SET_CRACKED_BRICKS.has(kind) {
            return self.0;
        }
        crate::tiledata::TILE_SOLID.has(kind)
    }

    /// C0656 — the live `Main.tileSolid[kind]` (`WorldGen.cs:70880`) with the
    /// cracked-brick override: the pass loop pokes `tileSolid[484] = false` in
    /// the DesertBiome (`:12548`) and `tileSolid[659] = false` in Reset
    /// (`:11511`) before the Dungeon pass and does not restore them there, so
    /// dungeon solidity reads [`World::tile_solid_live`], not the boot
    /// `TILE_SOLID` table.
    pub fn solid_kind_in(&self, world: &World, kind: u16) -> bool {
        if crate::tiledata::SET_CRACKED_BRICKS.has(kind) {
            return self.0;
        }
        world.tile_solid_live(kind)
    }
}

/// `DungeonHallSettings.CrackedBrickChance` (`DungeonHallSettings.cs:15`)
/// — the default 0.166 the legacy halls roll against. The dual layout
/// overrides it to 1.0 (`DualDungeonLayoutProvider.cs:148`) and the
/// entrance/dual pins to 0.0 (`DungeonCrawler.cs:567/:796/:806`).
pub const CRACKED_BRICK_CHANCE: f64 = 0.166;

/// `DungeonHallSettings.ZigzagChance` (`DungeonHallSettings.cs:19`) — the
/// default 0.66 the legacy halls roll against (the vertical direction-selection
/// zigzag arm and the `:346` arm).
pub const ZIGZAG_CHANCE: f64 = 0.66;

/// `LegacyDungeonHall.cs:209-211` — `flag = unifiedRandom.NextDouble() <=
/// CrackedBrickChance`, gated on `chance > 0.0` (the 0.0 pins skip the
/// draw entirely — the stream must NOT advance). `r` is the per-hall
/// `UnifiedRandom(RandomSeed)` stream; [`HallSeed`] is the port's accepted
/// per-hall stand-in (`dungeon.rs:105-107`), its `next_double` the same
/// splitmix draw its `next`/`range` consume — one stream step, no extra
/// state (the existing `next`/`range` outputs are unchanged).
pub fn roll_cracked_brick(r: &mut HallSeed, chance: f64) -> bool {
    if chance > 0.0 {
        r.next_double() <= chance
    } else {
        false
    }
}

// --- the dual style rows (the set-clone / bookshelf fields only) ------------

/// The subset of `DungeonGenerationStyleData`
/// (`DungeonGenerationStyleData.cs:11-95`) this slice reads. c32's
/// `DungeonStyleData` carries the full row; the merger folds these fields
/// onto it (cited overlap — the values here are verbatim from the same
/// statics).
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoomStyle {
    /// `Style` — the style id (0 = the rolled colour's wrapper).
    pub style: u8,
    pub brick_tile: u16,
    pub brick_grass_tile: Option<u16>,
    pub brick_cracked_tile: u16,
    pub brick_wall: u16,
    pub extra_tiles: &'static [u16],
    pub extra_walls: &'static [u16],
    pub pit_trap_tile: u16,
    pub window_glass_wall: u16,
    pub window_closed_glass_wall: u16,
    pub window_edge_wall: u16,
    /// `PlatformItemTypes` — the bookshelf platform roll's item list.
    pub platform_items: &'static [i32],
    /// `GetBookshelfMinMaxSizes` override (`DungeonGenerationStyles.cs:
    /// 34-38`): only `LivingWoodStyleData` overrides (3, 7); every other
    /// style keeps the caller's defaults (the base, `StyleData.cs:102-106`).
    pub bookshelf_min_max: Option<(i32, i32)>,
    /// `SubStyles` (`:224/:472/:638`) — the set-clone walk and
    /// `GetStyleForWall` descend into these.
    pub sub_styles: &'static [RoomStyle],
}

/// `DungeonGenerationStyles.Shimmer` (`DungeonGenerationStyles.cs:65-104`).
pub(crate) const SHIMMER: RoomStyle = RoomStyle {
    style: 11,
    brick_tile: 667,
    brick_grass_tile: None,
    brick_cracked_tile: 123,
    brick_wall: 322,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 123,
    window_glass_wall: 93,
    window_closed_glass_wall: 149,
    window_edge_wall: 37,
    platform_items: &[5562],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Spider` (`:106-144`).
pub(crate) const SPIDER: RoomStyle = RoomStyle {
    style: 12,
    brick_tile: 156,
    brick_grass_tile: None,
    brick_cracked_tile: 123,
    brick_wall: 62,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 123,
    window_glass_wall: 21,
    window_closed_glass_wall: 4,
    window_edge_wall: 36,
    platform_items: &[4416],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.LivingWood` (`:146-184`) — the
/// `LivingWoodStyleData` bookshelf override (3, 7) (`:34-38`).
pub(crate) const LIVING_WOOD: RoomStyle = RoomStyle {
    style: 13,
    brick_tile: 191,
    brick_grass_tile: None,
    brick_cracked_tile: 192,
    brick_wall: 244,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 123,
    window_glass_wall: 21,
    window_closed_glass_wall: 4,
    window_edge_wall: 196,
    platform_items: &[2629],
    bookshelf_min_max: Some((3, 7)),
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Cavern` (`:186-225`) — SubStyles
/// [Shimmer, Spider, LivingWood] (`:224`).
pub(crate) const CAVERN: RoomStyle = RoomStyle {
    style: 1,
    brick_tile: 38,
    brick_grass_tile: None,
    brick_cracked_tile: 123,
    brick_wall: 349,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 123,
    window_glass_wall: 21,
    window_closed_glass_wall: 4,
    window_edge_wall: 5,
    platform_items: &[94, 4416],
    bookshelf_min_max: None,
    sub_styles: &[SHIMMER, SPIDER, LIVING_WOOD],
};

/// `DungeonGenerationStyles.Snow` (`:227-267`).
pub(crate) const SNOW: RoomStyle = RoomStyle {
    style: 2,
    brick_tile: 161,
    brick_grass_tile: None,
    brick_cracked_tile: 224,
    brick_wall: 71,
    extra_tiles: &[147],
    extra_walls: &[40],
    pit_trap_tile: 224,
    window_glass_wall: 90,
    window_closed_glass_wall: 149,
    window_edge_wall: 31,
    platform_items: &[3908, 5812],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Desert` (`:269-309`).
pub(crate) const DESERT: RoomStyle = RoomStyle {
    style: 3,
    brick_tile: 396,
    brick_grass_tile: None,
    brick_cracked_tile: 53,
    brick_wall: 187,
    extra_tiles: &[397, 404],
    extra_walls: &[216, 223],
    pit_trap_tile: 53,
    window_glass_wall: 89,
    window_closed_glass_wall: 151,
    window_edge_wall: 34,
    platform_items: &[4311],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Corruption` (`:311-350`).
pub(crate) const CORRUPTION: RoomStyle = RoomStyle {
    style: 4,
    brick_tile: 25,
    brick_grass_tile: None,
    brick_cracked_tile: 112,
    brick_wall: 3,
    extra_tiles: &[],
    extra_walls: &[188, 189, 190, 191],
    pit_trap_tile: 112,
    window_glass_wall: 88,
    window_closed_glass_wall: 41,
    window_edge_wall: 33,
    platform_items: &[631, 3957, 5770],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Crimson` (`:352-391`).
pub(crate) const CRIMSON: RoomStyle = RoomStyle {
    style: 5,
    brick_tile: 203,
    brick_grass_tile: None,
    brick_cracked_tile: 234,
    brick_wall: 83,
    extra_tiles: &[],
    extra_walls: &[192, 193, 194, 195],
    pit_trap_tile: 234,
    window_glass_wall: 92,
    window_closed_glass_wall: 85,
    window_edge_wall: 174,
    platform_items: &[913, 3907, 5791],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Crystal` (`:393-431`).
pub(crate) const CRYSTAL: RoomStyle = RoomStyle {
    style: 15,
    brick_tile: 385,
    brick_grass_tile: None,
    brick_cracked_tile: 116,
    brick_wall: 186,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 116,
    window_glass_wall: 88,
    window_closed_glass_wall: 43,
    window_edge_wall: 22,
    platform_items: &[3903],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Hallow` (`:433-473`) — SubStyles [Crystal]
/// (`:472`).
pub(crate) const HALLOW: RoomStyle = RoomStyle {
    style: 6,
    brick_tile: 117,
    brick_grass_tile: None,
    brick_cracked_tile: 116,
    brick_wall: 28,
    extra_tiles: &[],
    extra_walls: &[200, 201, 202, 203],
    pit_trap_tile: 116,
    window_glass_wall: 91,
    window_closed_glass_wall: 43,
    window_edge_wall: 22,
    platform_items: &[633, 3903],
    bookshelf_min_max: None,
    sub_styles: &[CRYSTAL],
};

/// `DungeonGenerationStyles.Beehive` (`:516-555`).
pub(crate) const BEEHIVE: RoomStyle = RoomStyle {
    style: 9,
    brick_tile: 225,
    brick_grass_tile: None,
    brick_cracked_tile: 123,
    brick_wall: 86,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 123,
    window_glass_wall: 89,
    window_closed_glass_wall: 172,
    window_edge_wall: 151,
    platform_items: &[2630],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.LivingMahogany` (`:557-596`) — a
/// `LivingWoodStyleData`, so the (3, 7) bookshelf override applies.
pub(crate) const LIVING_MAHOGANY: RoomStyle = RoomStyle {
    style: 14,
    brick_tile: 383,
    brick_grass_tile: None,
    brick_cracked_tile: 384,
    brick_wall: 244,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 123,
    window_glass_wall: 21,
    window_closed_glass_wall: 42,
    window_edge_wall: 196,
    platform_items: &[2629],
    bookshelf_min_max: Some((3, 7)),
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Jungle` (`:598-639`) — SubStyles
/// [Beehive, LivingMahogany] (`:638`).
pub(crate) const JUNGLE: RoomStyle = RoomStyle {
    style: 8,
    brick_tile: 59,
    brick_grass_tile: Some(60),
    brick_cracked_tile: 123,
    brick_wall: 64,
    extra_tiles: &[],
    extra_walls: &[204, 205, 206, 207, 15],
    pit_trap_tile: 123,
    window_glass_wall: 91,
    window_closed_glass_wall: 42,
    window_edge_wall: 24,
    platform_items: &[632],
    bookshelf_min_max: None,
    sub_styles: &[BEEHIVE, LIVING_MAHOGANY],
};

/// `DungeonGenerationStyles.GlowingMushroom` (`:475-514`) — style 7,
/// brick 59 / grass 70 / wall 80; `PlatformItemTypes` = `[2549]`. The
/// `DungeonGenerationStyles` row the R2 table omitted (the w2-dungeon-content
/// report's `furniture_style_items` gap): `GetStyleForWall`/the furniture
/// substitution read it whenever a mushroom-styled dungeon cell appears.
pub(crate) const GLOWING_MUSHROOM: RoomStyle = RoomStyle {
    style: 7,
    brick_tile: 59,
    brick_grass_tile: Some(70),
    brick_cracked_tile: 123,
    brick_wall: 80,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 123,
    window_glass_wall: 90,
    window_closed_glass_wall: 60,
    window_edge_wall: 78,
    platform_items: &[2549],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.Temple` (`:641-678`).
pub(crate) const TEMPLE: RoomStyle = RoomStyle {
    style: 10,
    brick_tile: 226,
    brick_grass_tile: None,
    brick_cracked_tile: 123,
    brick_wall: 87,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: 123,
    window_glass_wall: 92,
    window_closed_glass_wall: 42,
    window_edge_wall: 24,
    platform_items: &[3906],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonGenerationStyles.GetCurrentDungeonStyle`
/// (`DungeonGenerationStyles.cs:680-720`) — the style-0 wrapper over the
/// rolled colour's genvars fields. `PlatformItemTypes` is `new int[0]`
/// (`:699`), so `GetPlatformStyle` returns −1 WITHOUT a draw. The window
/// triple follows the COLOUR roll (`DungeonCrawler.cs:68-91`), not the
/// drunk wall re-roll (the C# `genVars.brickWallType` IS re-rolled at
/// `:94-108`, so the wrapper's `BrickWallType` uses the effective wall).
pub(crate) fn current_dungeon_style(
    brick_tile: u16,
    brick_cracked_tile: u16,
    brick_wall: u16,
    window_glass_wall: u16,
    window_closed_glass_wall: u16,
    window_edge_wall: u16,
) -> RoomStyle {
    RoomStyle {
        style: 0,
        brick_tile,
        brick_grass_tile: None,
        brick_cracked_tile,
        brick_wall,
        extra_tiles: &[],
        extra_walls: &[],
        // `:107`: PitTrapTileType = brickCrackedTileType.
        pit_trap_tile: brick_cracked_tile,
        window_glass_wall,
        window_closed_glass_wall,
        window_edge_wall,
        platform_items: &[],
        bookshelf_min_max: None,
        sub_styles: &[],
    }
}

/// `DungeonGenerationStyleData.TileIsInStyle`
/// (`DungeonGenerationStyleData.cs:108-129`).
pub(crate) fn tile_is_in_style(
    s: &RoomStyle,
    tile_type: u16,
    include_cracked: bool,
    include_extras: bool,
) -> bool {
    if let Some(grass) = s.brick_grass_tile {
        if tile_type == grass {
            return true;
        }
    }
    if include_cracked && tile_type == s.brick_cracked_tile {
        return true;
    }
    if include_extras && s.extra_tiles.contains(&tile_type) {
        return true;
    }
    tile_type == s.brick_tile
}

/// `DungeonGenerationStyleData.WallIsInStyle` (`:131-148`).
pub(crate) fn wall_is_in_style(
    s: &RoomStyle,
    wall_type: u16,
    include_windows: bool,
    include_extras: bool,
) -> bool {
    if include_windows
        && (wall_type == s.window_glass_wall
            || wall_type == s.window_edge_wall
            || wall_type == s.window_closed_glass_wall)
    {
        return true;
    }
    if include_extras && s.extra_walls.contains(&wall_type) {
        return true;
    }
    wall_type == s.brick_wall
}

/// `DungeonGenerationStyles.GetStyleForWall`
/// (`DungeonGenerationStyles.cs:745-771`) — the style-0 `Main.wallDungeon`
/// arm first, then `WallIsInStyle(includeWindows: false, includeExtras:
/// true)`, then the sub-styles. Returns the index into `styles` (the port
/// has no heap style objects; the caller indexes its own slice).
pub(crate) fn style_for_wall(styles: &[RoomStyle], wall_type: u16) -> Option<usize> {
    for (i, s) in styles.iter().enumerate() {
        if s.style == 0
            && (wall_type as usize) < crate::edit::WALL_COUNT as usize
            && DUNGEON_WALLS.contains(&wall_type)
        {
            return Some(i);
        }
        if wall_is_in_style(s, wall_type, false, true) {
            return Some(i);
        }
        for sub in s.sub_styles {
            if wall_is_in_style(sub, wall_type, false, true) {
                // The sub-style is not in the top-level slice; the C#
                // returns the sub object. The bookshelf caller only reads
                // Style/GetPlatformStyle/GetBookshelfMinMaxSizes, so the
                // port returns a synthetic index past the slice end and
                // `style_at` resolves it (see below).
                return Some(styles.len() + sub_index(i, s, sub));
            }
        }
    }
    None
}

/// The sub-style's position in its parent's `sub_styles`, encoded as a
/// synthetic index past the slice: `styles.len() + parent_index * 4 + sub_slot`.
/// Using the parent's actual position (not its `style` id) keeps every
/// sub-style parent resolvable; C# returns the sub-style object itself
/// (`DungeonGenerationStyles.cs:761-767`).
fn sub_index(parent_index: usize, parent: &RoomStyle, sub: &RoomStyle) -> usize {
    // Parents have at most 3 sub-styles; a stride of 4 keeps the slots distinct.
    let sub_slot = parent
        .sub_styles
        .iter()
        .position(|s| s.style == sub.style)
        .unwrap_or(0);
    parent_index * 4 + sub_slot
}

/// Resolve a `style_for_wall` index (top-level or synthetic sub-style).
pub(crate) fn style_at<'a>(styles: &'a [RoomStyle], idx: usize) -> &'a RoomStyle {
    if idx < styles.len() {
        return &styles[idx];
    }
    let enc = idx - styles.len();
    let (parent_index, sub_slot) = (enc / 4, enc % 4);
    if let Some(parent) = styles.get(parent_index) {
        if let Some(sub) = parent.sub_styles.get(sub_slot) {
            return sub;
        }
    }
    unreachable!("style_for_wall only encodes sub-styles of parents in `styles`")
}

/// `ItemID.Sets.DerivedPlacementDetails[item].tileStyle` for the platform
/// items the style rows name — the boot-static `placeStyle` values
/// (`ItemID.cs:46/:1437` derives them from `Item.SetDefaults`):
/// 94 → 0 (Item.cs:2283-2291, no placeStyle), 631 → 1 (:7499-7508), 632 → 2
/// (:7509-7518), 633 → 3 (:7519-7528), 913 → 5 (:10136-10145), 2549 → 18
/// (:20773-20782), 2629 → 23 / 2630 → 24 (`21 + type - 2627`, :21561-21573),
/// 3903 → 30 / 3906 → 33 / 3907 → 34 / 3908 → 35 (`30 + type - 3903`,
/// :29266-29277), 3957 → 37 (:29722-29731), 4311 → 42 (:31248-31251),
/// 4416 → 43 (:31645-31648), 5562 → 50 (:37072-37075), 5770 → 55
/// (:38097-38100), 5791 → 56 (:38183-38186), 5812 → 57 (:38269-38272).
/// Every one places tile 19 (platform).
fn platform_item_style(item: i32) -> i32 {
    match item {
        94 => 0,
        631 => 1,
        632 => 2,
        633 => 3,
        913 => 5,
        2549 => 18,
        2629 => 23,
        2630 => 24,
        3903 => 30,
        3906 => 33,
        3907 => 34,
        3908 => 35,
        3957 => 37,
        4311 => 42,
        4416 => 43,
        5562 => 50,
        5770 => 55,
        5791 => 56,
        5812 => 57,
        _ => -1,
    }
}

/// `DungeonGenerationStyleData.GetPlatformStyle`
/// (`DungeonGenerationStyleData.cs:150-158`): empty/null list → −1 with
/// NO draw; else `PlatformItemTypes[genRand.Next(len)]` → its
/// `DerivedPlacementDetails.tileStyle`.
pub(crate) fn get_platform_style(s: &RoomStyle, r: &mut HallSeed) -> i32 {
    if s.platform_items.is_empty() {
        return -1;
    }
    let item = s.platform_items[r.range_i(0, s.platform_items.len() as i32) as usize];
    if item >= 0 {
        platform_item_style(item)
    } else {
        -1
    }
}

// --- the dual set clones + IsConsidered* ------------------------------------

/// `WallID.Sets.Glass` (`WallID.cs:46`).
const WALL_GLASS: &[u16] = &[21, 88, 89, 90, 91, 92, 241, 93, 243, 242];

/// `Main.tileDungeon` (`Main.cs:8278-8283`) — the six dungeon bricks.
/// `dungeon_features::DUNGEON_TILES` is the same six (the cracked bricks are
/// `TileID.Sets.CrackedBricks`, a separate table); the IsConsidered* family
/// reads the C# statics verbatim here.
const MAIN_TILE_DUNGEON: &[u16] = &[41, 43, 44, 677, 678, 679];

/// One dungeon's `DungeonGenVars` membership sets — the
/// `SetupDungeonGenVarVariables` clones (`DungeonCrawler.cs:133-183`).
/// The C# clones the six static bool arrays under `dualDungeons.Enabled`
/// and ORs in every style's (and sub-style's) brick/wall rows; the port
/// builds the same sets as sorted vectors (the arrays are indexed by
/// tile/wall id — membership is all any consumer reads).
#[derive(Clone, Debug, Default)]
pub(crate) struct DungeonTileSets {
    pub is_dungeon_tile: Vec<u16>,
    pub is_cracked_brick: Vec<u16>,
    pub is_pit_trap_tile: Vec<u16>,
    pub is_dungeon_wall: Vec<u16>,
    pub is_dungeon_wall_edge: Vec<u16>,
    pub is_dungeon_wall_glass: Vec<u16>,
}

fn push_set(set: &mut Vec<u16>, id: u16) {
    if !set.contains(&id) {
        set.push(id);
    }
}

impl DungeonTileSets {
    /// `DungeonCrawler.cs:133-183` — the base sets (the C# assigns the
    /// statics by reference, then clones them under dualDungeons; the
    /// port starts from the same values either way) plus the dual style
    /// walk when `dual` is set. `styles` is the dungeon's
    /// `dungeonGenerationStyles` list (the quad); the walk appends each
    /// style's SubStyles to the iteration list FIRST (`:147-154`), then
    /// ORs every row (`:155-182`).
    pub fn build(styles: &[RoomStyle], dual: bool) -> Self {
        let mut s = DungeonTileSets {
            is_dungeon_tile: MAIN_TILE_DUNGEON.to_vec(),
            is_cracked_brick: vec![481, 482, 483], // TileID.Sets.CrackedBricks (TileID.cs:183)
            is_pit_trap_tile: vec![481, 482, 483],
            is_dungeon_wall: DUNGEON_WALLS.to_vec(),
            is_dungeon_wall_edge: DUNGEON_WALLS.to_vec(),
            is_dungeon_wall_glass: WALL_GLASS.to_vec(),
        };
        if !dual {
            return s;
        }
        // `:147-154`: list = styles + every style's SubStyles.
        let mut list: Vec<&RoomStyle> = styles.iter().collect();
        for style in styles {
            for sub in style.sub_styles {
                list.push(sub);
            }
        }
        // `:155-182`: the per-row OR walk, in list order.
        for item in list {
            push_set(&mut s.is_dungeon_tile, item.brick_tile);
            if let Some(grass) = item.brick_grass_tile {
                push_set(&mut s.is_dungeon_tile, grass);
            }
            push_set(&mut s.is_cracked_brick, item.brick_cracked_tile);
            push_set(&mut s.is_pit_trap_tile, item.pit_trap_tile);
            push_set(&mut s.is_dungeon_wall, item.brick_wall);
            push_set(&mut s.is_dungeon_wall_edge, item.window_edge_wall);
            push_set(&mut s.is_dungeon_wall_glass, item.window_glass_wall);
            push_set(&mut s.is_dungeon_wall_glass, item.window_closed_glass_wall);
            for &t in item.extra_tiles {
                push_set(&mut s.is_dungeon_tile, t);
            }
            for &w in item.extra_walls {
                push_set(&mut s.is_dungeon_wall, w);
            }
        }
        s
    }
}

/// `DungeonUtils.IsConsideredDungeonTile` (`DungeonUtils.cs:1851-1872`).
/// `all` walks every dungeon's sets (`GenVars.dungeonGenVars`); otherwise
/// only `current` (`GenVars.CurrentDungeonGenVars`). The `tileType > 0`
/// guard is the C#'s (id 0 is dirt — never a dungeon tile).
pub(crate) fn is_considered_dungeon_tile(
    sets: &[DungeonTileSets],
    current: usize,
    tile_type: u16,
    all: bool,
) -> bool {
    if tile_type > 0 && MAIN_TILE_DUNGEON.contains(&tile_type) {
        return true;
    }
    if all {
        sets.iter().any(|s| s.is_dungeon_tile.contains(&tile_type))
    } else {
        sets[current].is_dungeon_tile.contains(&tile_type)
    }
}

/// `IsConsideredCrackedDungeonTile` (`:1874-1891`) — NO Main static arm.
pub(crate) fn is_considered_cracked_dungeon_tile(
    sets: &[DungeonTileSets],
    current: usize,
    tile_type: u16,
    all: bool,
) -> bool {
    if all {
        sets.iter().any(|s| s.is_cracked_brick.contains(&tile_type))
    } else {
        sets[current].is_cracked_brick.contains(&tile_type)
    }
}

/// `IsConsideredPitTrapTile` (`:1893-1910`).
pub(crate) fn is_considered_pit_trap_tile(
    sets: &[DungeonTileSets],
    current: usize,
    tile_type: u16,
    all: bool,
) -> bool {
    if all {
        sets.iter().any(|s| s.is_pit_trap_tile.contains(&tile_type))
    } else {
        sets[current].is_pit_trap_tile.contains(&tile_type)
    }
}

/// `IsConsideredAnyDungeonWall` (`:1912-1934`) — wall/edge/glass union.
pub(crate) fn is_considered_any_dungeon_wall(
    sets: &[DungeonTileSets],
    current: usize,
    wall_type: u16,
    all: bool,
) -> bool {
    if wall_type > 0 && DUNGEON_WALLS.contains(&wall_type) {
        return true;
    }
    let hit = |s: &DungeonTileSets| {
        s.is_dungeon_wall.contains(&wall_type)
            || s.is_dungeon_wall_edge.contains(&wall_type)
            || s.is_dungeon_wall_glass.contains(&wall_type)
    };
    if all {
        sets.iter().any(hit)
    } else {
        hit(&sets[current])
    }
}

/// `IsConsideredDungeonWall` (`:1936-1957`).
pub(crate) fn is_considered_dungeon_wall(
    sets: &[DungeonTileSets],
    current: usize,
    wall_type: u16,
    all: bool,
) -> bool {
    if wall_type > 0 && DUNGEON_WALLS.contains(&wall_type) {
        return true;
    }
    if all {
        sets.iter().any(|s| s.is_dungeon_wall.contains(&wall_type))
    } else {
        sets[current].is_dungeon_wall.contains(&wall_type)
    }
}

/// `IsConsideredDungeonWallEdge` (`:1959-1980`).
pub(crate) fn is_considered_dungeon_wall_edge(
    sets: &[DungeonTileSets],
    current: usize,
    wall_type: u16,
    all: bool,
) -> bool {
    if wall_type > 0 && DUNGEON_WALLS.contains(&wall_type) {
        return true;
    }
    if all {
        sets.iter().any(|s| s.is_dungeon_wall_edge.contains(&wall_type))
    } else {
        sets[current].is_dungeon_wall_edge.contains(&wall_type)
    }
}

/// `IsConsideredDungeonWallGlass` (`:1982-1999`) — NO Main static arm.
pub(crate) fn is_considered_dungeon_wall_glass(
    sets: &[DungeonTileSets],
    current: usize,
    wall_type: u16,
    all: bool,
) -> bool {
    if all {
        sets.iter().any(|s| s.is_dungeon_wall_glass.contains(&wall_type))
    } else {
        sets[current].is_dungeon_wall_glass.contains(&wall_type)
    }
}

// --- FirstSolid + the room-object helpers -----------------------------------

/// `WorldGen.SolidTileAllowTopSlope` (`WorldGen.cs:71081-71099`): null →
/// true; `active && (solid || type == 380) && ((!platform &&
/// !bottomSlope) || (platform && halfBrick)) && !inActive`. NOTE the OOB
/// arm differs from the bottom-slope twin: there is no `InWorld` guard,
/// so an out-of-range index throws into the catch → FALSE (the port's
/// `tile()` None is exactly that arm; in-world cells are never null).
/// The port's `edit::kill` has no top-slope twin, so this is the verbatim
/// port; `cracked` applies the `SetCrackedBrickSolidity` override.
fn solid_allow_top_slope(world: &World, x: i32, y: i32, cracked: CrackedSolidity) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    let platform = crate::tiledata::SET_PLATFORMS.has(t.kind);
    t.active()
        && (cracked.solid_kind_in(world, t.kind) || t.kind == 380)
        && ((!platform && !t.bottom_slope()) || (platform && t.half_brick()))
        && !t.inactive()
}

/// `WorldGen.SolidTileAllowBottomSlope` (`WorldGen.cs:70928-70950`) with
/// the cracked-solidity override: `!InWorld`/null → true; `active &&
/// (solid || solidTop) && (!topSlope || (platform &&
/// PlatformProperTopFrame)) && !halfBrick && !inActive`. (The
/// `edit::kill::solid_tile_allow_bottom_slope` twin drops the
/// PlatformProperTopFrame refinement and the inactive test; this slice
/// keeps both verbatim.)
fn solid_allow_bottom_slope(world: &World, x: i32, y: i32, cracked: CrackedSolidity) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && (cracked.solid_kind_in(world, t.kind) || crate::tiledata::TILE_SOLID_TOP.has(t.kind))
        && (!t.top_slope()
            || (crate::tiledata::SET_PLATFORMS.has(t.kind)
                && crate::torch::platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
        && !t.inactive()
}

/// `DungeonUtils.FirstSolid` (`DungeonUtils.cs:532-561`): the
/// `maxTilesX * 5` budget walk from `current` toward the ceiling/floor,
/// stopping at the first solid-allow-slope tile; the loop condition keeps
/// `y` in `(10, maxTilesY - 10)` and (when bounds are given) inside them.
/// Returns the walk's final point either way (the C# returns
/// `currentPoint` on budget exhaustion too).
pub(crate) fn first_solid(
    world: &World,
    ceiling: bool,
    mut point: (i32, i32),
    bounds: Option<&DungeonBounds>,
    cracked: CrackedSolidity,
) -> (i32, i32) {
    let mut budget = world.width * 5;
    loop {
        budget -= 1;
        if budget <= 0 {
            break;
        }
        if ceiling && solid_allow_top_slope(world, point.0, point.1, cracked) {
            return point;
        }
        if !ceiling && solid_allow_bottom_slope(world, point.0, point.1, cracked) {
            return point;
        }
        if ceiling {
            point.1 -= 1;
        } else {
            point.1 += 1;
        }
        if !(point.1 > 10 && point.1 < world.height - 10) {
            break;
        }
        if let Some(b) = bounds {
            if !b.contains(point.0, point.1) {
                break;
            }
        }
    }
    point
}

/// `WorldGen.PlaceTile(x, y, kind, mute: true)`'s 1x1 object arm for the
/// dungeon objects (13/49/50) — the `case 13/33/49/50/78/174/372/646`
/// dispatch (`WorldGen.cs:60571-60583`): `PlaceOnTable1x1(i, j, num, style)`
/// then `SquareTileFrame(i, j)`.
///
/// The draw stream is the PASS stream: `WorldGen.genRand` IS `Main.rand`
/// (`WorldGen.cs:4349`) and each pass reseeds `Main.rand` from the world
/// seed (`WorldBuilding/WorldGenerator.cs:499`), so `PlaceOnTable1x1`'s
/// type-50 `genRand.Next(5)` (`WorldGen.cs:45811-45814`) advances the same
/// stream the dungeon pass carries — NOT `world.place_rng` (the port's
/// runtime `Main.rand` stand-in).
fn place_object_1x1(world: &mut World, r: &mut Rng, x: i32, y: i32, kind: u16) {
    // `WorldGen.PlaceTile`'s pre-arm (`WorldGen.cs:60070-60073`): an inactive
    // cell is `Tile.Clear(Tile | TilePaint | Slope)`-ed (`Tile.cs:744-790`)
    // BEFORE the 1x1 dispatch — type/active/frames/paint/coating/slope/
    // halfBrick wiped while the wall, liquid, wiring and actuator bits stay.
    if world.tile(x, y).is_some_and(|t| !t.active()) {
        let i = world.index(x, y);
        let cell = &mut world.tiles[i];
        cell.kind = 0;
        cell.frame_x = 0;
        cell.frame_y = 0;
        cell.set_paint(0);
        cell.flags &= !(crate::tile::FLAG_FULLBRIGHT | crate::tile::FLAG_HALF_BRICK);
        cell.set_slope(0);
        world.set_invisible_block(x, y, false);
    }
    place_on_table_1x1(world, r, x, y, kind as i32, 0);
    crate::edit::square_tile_frame_gen_legacy(world, x, y);
}

/// [`place_object_1x1`] on a [`HallSeed`]-wrapped pass stream (the
/// Bookshelves pass carries the dungeon stream; `take_inner`/`restore_inner`
/// are the accepted bridge to the `noise::Rng` placement helpers).
fn place_object_1x1_pass(world: &mut World, r: &mut HallSeed, x: i32, y: i32, kind: u16) {
    let mut pass = super::noise::PassRng(r.take_inner());
    place_object_1x1(world, &mut pass, x, y, kind);
    r.restore_inner(pass.0);
}

/// `DungeonUtils.GenerateDungeonWaterCandle` (`DungeonUtils.cs:387-390`):
/// `PlaceTile(placeX, placeY, 49, mute: true)`.
pub(crate) fn generate_dungeon_water_candle(world: &mut World, r: &mut Rng, x: i32, y: i32) {
    place_object_1x1(world, r, x, y, 49);
}

/// `DungeonUtils.GenerateDungeonPotionBottle` (`:392-406`): PlaceTile 13,
/// then (when the cell took type 13) a `genRand.Next(2)` frameX pick
/// 18/36. The frameX write happens even if the tile is somehow inactive
/// (the C# checks `.type == 13`, not `.active()` — verbatim).
pub(crate) fn generate_dungeon_potion_bottle(world: &mut World, r: &mut Rng, x: i32, y: i32) {
    place_object_1x1(world, r, x, y, 13);
    let Some(t) = world.tile(x, y).copied() else {
        return;
    };
    if t.kind == 13 {
        let fx = if r.range(0, 2) == 0 { 18 } else { 36 };
        if let Some(cell) = world.tile_mut(x, y) {
            cell.frame_x = fx;
        }
    }
}

/// `WorldGen.PlacePot` (`WorldGen.cs:54608-54656`) — the faithful port
/// (the `spider_gem_moss.rs:507` twin misses the remix centre veto and
/// the `halfBrick(false)` write; this one keeps both, cited there for the
/// merger to dedupe). `r` is `WorldGen.genRand` (the `Next(3) * 36`
/// variant draw, `:54639`).
pub(crate) fn place_pot(world: &mut World, r: &mut Rng, x: i32, y: i32, kind: u16, style: i32, remix: bool) -> bool {
    let mut flag = true;
    // `:54611-54614`: the remix centre band veto.
    if remix
        && (x as f64) > (world.width as f64) * 0.48
        && (x as f64) < (world.width as f64) * 0.52
        && y > world.height - 220
    {
        flag = false;
    }
    // `:54615-54636`: the 2x2 seat — the four object cells inactive, the
    // two floor cells nactive/solid/slopeless/not-half.
    for i in x..x + 2 {
        for j in (y - 1)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
        let floor_ok = world.tile(i, y + 1).is_some_and(|t| {
            t.active()
                && !t.inactive()
                && !t.half_brick()
                && t.slope() == 0
                && CrackedSolidity(false).solid_kind_in(world, t.kind)
        });
        if !floor_ok {
            flag = false;
        }
    }
    if !flag {
        return false;
    }
    let num = r.range(0, 3) * 36;
    for k in 0..2 {
        for l in -1..1 {
            if let Some(t) = world.tile_mut(x + k, y + l) {
                t.flags |= FLAG_ACTIVE;
                t.frame_x = (k * 18 + num) as i16;
                t.frame_y = ((l + 1) * 18 + style * 36) as i16;
                t.kind = kind;
                t.flags &= !crate::tile::FLAG_HALF_BRICK; // `:54650` halfBrick(false)
            }
        }
    }
    true
}

/// `DungeonUtils.GenerateDungeonPot` (`DungeonUtils.cs:408-413`):
/// `PlacePot(x, y, 28, genRand.Next(10, 13))` + `SquareTileFrame`.
pub(crate) fn generate_dungeon_pot(world: &mut World, r: &mut Rng, x: i32, y: i32, remix: bool) {
    let style = r.range(10, 13);
    place_pot(world, r, x, y, 28, style, remix);
    crate::edit::square_tile_frame_gen_legacy(world, x, y);
}

/// `DungeonUtils.GenerateDungeonBook(placeX, placeY)` (`:415-418`) — the
/// `genRand.Next(50) == 0` waterbolt roll, then the two-arg form.
pub(crate) fn generate_dungeon_book(world: &mut World, r: &mut Rng, x: i32, y: i32) {
    let waterbolt = r.range(0, 50) == 0;
    generate_dungeon_book_waterbolt(world, r, x, y, waterbolt);
}

/// `DungeonUtils.GenerateDungeonBook(placeX, placeY, waterbolt)`
/// (`:420-428`): PlaceTile 50, then the waterbolt frameX 90 when
/// `placeY > (worldSurface + rockLayer) / 2` AND the cell took type 50.
///
/// The Placement itself is `PlaceOnTable1x1` (`WorldGen.cs:45778-45816`),
/// whose type-50 tail writes `frameX = 18 * genRand.Next(5)`
/// (`:45811-45814`) — one pass-stream draw per placed book (the port's
/// [`place_on_table_1x1`] performs it). The waterbolt arm then OVERWRITES
/// that frameX with 90.
///
/// VERBATIM C# QUIRK (`:409`): the type check reads
/// `Main.tile[placeY, placeY].type` — the Y coordinate indexed as BOTH
/// axes (a decompiled-source bug that ships in 1.4.5.8). The port keeps
/// it 1:1: the check reads the cell at `(y, y)`, while the frameX write
/// targets `(x, y)`. When `(y, y)` is out of world the C# would throw
/// inside `PlaceTile`'s caller context; the port's `tile()` returns None
/// → the check fails → no frameX write (the safe reading of the same
/// arm; cited deviation).
pub(crate) fn generate_dungeon_book_waterbolt(
    world: &mut World,
    r: &mut Rng,
    x: i32,
    y: i32,
    waterbolt: bool,
) {
    place_object_1x1(world, r, x, y, 50);
    let depth_ok = (y as f64) > (world.world_surface + world.rock_layer) / 2.0;
    // The `Main.tile[placeY, placeY]` quirk — verbatim.
    let quirk_took_book = world.tile(y, y).is_some_and(|t| t.kind == 50);
    if waterbolt && depth_ok && quirk_took_book {
        if let Some(cell) = world.tile_mut(x, y) {
            cell.frame_x = 90;
        }
    }
}

// --- the shelf styles + the Bookshelves pass --------------------------------

/// `DungeonCrawler.SetupDungeonDataVariables`'s shelfStyles rolls
/// (`DungeonCrawler.cs:260-271`): three distinct `Next(9, 13)` picks with
/// the C#'s dedupe while-loops (slot 1 ≠ slot 0; slot 2 ≠ both).
pub(crate) fn roll_shelf_styles(r: &mut HallSeed) -> [i32; 3] {
    let mut shelf = [0i32; 3];
    shelf[0] = r.range_i(9, 13);
    shelf[1] = r.range_i(9, 13);
    while shelf[1] == shelf[0] {
        shelf[1] = r.range_i(9, 13);
    }
    shelf[2] = r.range_i(9, 13);
    while shelf[2] == shelf[0] || shelf[2] == shelf[1] {
        shelf[2] = r.range_i(9, 13);
    }
    shelf
}

/// `WorldGen.GetWorldSize` (`WorldGen.cs:6505-6516`): ≤4200 → 0,
/// ≤6400 → 1, else 2.
fn world_size(max_x: i32) -> i32 {
    if max_x <= 4200 {
        0
    } else if max_x <= 6400 {
        1
    } else {
        2
    }
}

/// `WorldGen.TileFrameImportant`'s platform arm (`WorldGen.cs:86888-87065`),
/// the branch `WorldGen.TileFrame(num5, num6)` enters for the shelf cell's
/// tile 19 (`Main.tileFrameImportant[19]`, `Main.cs:7940`;
/// `TileID.Sets.Platforms`, `TileID.cs:243`) from
/// `DungeonGlobalBookshelves.cs:130`. Computes and writes `frameX` from the
/// eight neighbours' kinds, slopes and half-brick flags plus the echo-coating
/// merge cull (`GetTileMergeCulling`, `WorldGen.cs:86349-86367`).
///
/// The `HandleRopeEndFraming(i, j)` tail (`:87063`) is a no-op for a shelf
/// cell: the shelf's headroom is air and its floor is a non-platform brick,
/// so `HandleRopeEndFraming_Inner`'s platform/rope-neighbour test
/// (`:82815-82820`) is false and no recursive `TileFrame` fires.
pub(crate) fn tile_frame_platform(world: &mut World, x: i32, y: i32) {
    use crate::tiledata::{SET_PLATFORMS, TILE_STONE};
    // `TileFrame`'s edge guard (`:82839`) — no framing within 5 tiles of the
    // world edge.
    if x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5 {
        return;
    }
    let Some(centre) = world.tile(x, y).copied() else {
        return;
    };
    let kind = centre.kind;
    if !SET_PLATFORMS.has(kind) {
        return;
    }
    // `:86890-86926` — a null neighbour breaks out of the arm (the port's
    // dense grid only returns null out of bounds).
    if world.tile(x, y - 1).is_none()
        || world.tile(x, y + 1).is_none()
        || world.tile(x - 1, y).is_none()
        || world.tile(x + 1, y).is_none()
        || world.tile(x - 1, y + 1).is_none()
        || world.tile(x + 1, y + 1).is_none()
        || world.tile(x - 1, y - 1).is_none()
        || world.tile(x + 1, y - 1).is_none()
    {
        return;
    }
    let (t20, t21, t22, t23, t24, t25) = (
        world.tile(x - 1, y).copied().unwrap(),
        world.tile(x + 1, y).copied().unwrap(),
        world.tile(x - 1, y + 1).copied().unwrap(),
        world.tile(x + 1, y + 1).copied().unwrap(),
        world.tile(x - 1, y - 1).copied().unwrap(),
        world.tile(x + 1, y - 1).copied().unwrap(),
    );
    // `GetTileMergeCulling` (`:86349-86367`): with echo blocks hidden an
    // echo-coated neighbour whose `invisibleBlock()` differs from the
    // centre's is culled from the merge; when `ShouldShowInvisibleBlocksAndWalls()`
    // is true the C# returns the default (all-false) cache, so nothing is culled.
    let show_hidden = crate::framing::show_invisible_blocks_and_walls();
    let centre_hidden = world.invisible_block(x, y);
    let cull = |nx: i32, ny: i32| {
        !show_hidden
            && world
                .tile(nx, ny)
                .is_some_and(|_| world.invisible_block(nx, ny) != centre_hidden)
    };
    let cull_left = cull(x - 1, y);
    let cull_right = cull(x + 1, y);
    let cull_bottom_left = cull(x - 1, y + 1);
    let cull_bottom_right = cull(x + 1, y + 1);
    let cull_top_left = cull(x - 1, y - 1);
    let cull_top_right = cull(x + 1, y - 1);
    // `:86931-86938` — a `Main.tileStone` neighbour reads as type 1; a
    // platform neighbour folds to the centre's own type; anything else keeps
    // its type.
    let neighbour = |t: &Tile| -> i32 {
        if TILE_STONE.has(t.kind) {
            1
        } else if !SET_PLATFORMS.has(t.kind) {
            t.kind as i32
        } else {
            kind as i32
        }
    };
    let t = kind as i32;
    let mut num8 = -1;
    let mut num9 = -1;
    if t20.active() {
        num9 = neighbour(&t20);
    }
    if t21.active() {
        num8 = neighbour(&t21);
    }
    if num8 >= 0 && cull_right {
        num8 = -1;
    }
    if num9 >= 0 && cull_left {
        num9 = -1;
    }
    // `:86947-86954` `Main.tileSolid[num8/num9]` — the crawl window holds
    // `SetCrackedBrickSolidity(false)` (DungeonCrawler.cs:369), so cracked
    // bricks 481-483 read non-solid here (CrackedSolidity, not boot TILE_SOLID).
    let cracked = CrackedSolidity(false);
    if num8 >= 0 && !cracked.solid_kind_in(world, num8 as u16) {
        num8 = -1;
    }
    if num9 >= 0 && !cracked.solid_kind_in(world, num9 as u16) {
        num9 = -1;
    }
    if num9 == t && t20.half_brick() != centre.half_brick() {
        num9 = -1;
    }
    if num8 == t && t21.half_brick() != centre.half_brick() {
        num8 = -1;
    }
    if num9 != -1 && num9 != t && centre.half_brick() {
        num9 = -1;
    }
    if num8 != -1 && num8 != t && centre.half_brick() {
        num8 = -1;
    }
    if num9 == -1 && t24.active() && t24.kind == kind && t24.slope() == 1 && !cull_top_left {
        num9 = t;
    }
    if num8 == -1 && t25.active() && t25.kind == kind && t25.slope() == 2 && !cull_top_right {
        num8 = t;
    }
    if num9 == t && t20.slope() == 2 && num8 != t {
        num8 = -1;
    }
    if num8 == t && t21.slope() == 1 && num9 != t {
        num9 = -1;
    }
    // `:86987` — `ForbidsSloping(i, j - 1)` reads the cell ABOVE's type
    // (`:82254-82275`; the port helper is the kind-only twin).
    let flag = world
        .tile(x, y - 1)
        .is_some_and(|above| crate::edit::forbids_sloping(above.kind));
    let num10 = if centre.slope() == 1 {
        if SET_PLATFORMS.has(t21.kind) && t21.slope() == 0 && !t21.half_brick() && !cull_right {
            468
        } else if flag {
            468
        } else if (!t23.active() || cull_bottom_right)
            && (!SET_PLATFORMS.has(t23.kind) || t23.slope() == 2 || cull_bottom_right)
        {
            if (t20.active() && !cull_left)
                || (SET_PLATFORMS.has(t24.kind) && t24.slope() == 1 && !cull_top_left)
            {
                360
            } else {
                432
            }
        } else if (t20.active() && !cull_left)
            || (SET_PLATFORMS.has(t24.kind) && t24.slope() == 1 && !cull_top_left)
        {
            180
        } else {
            396
        }
    } else if centre.slope() == 2 {
        if SET_PLATFORMS.has(t20.kind) && t20.slope() == 0 && !t20.half_brick() && !cull_left {
            450
        } else if flag {
            450
        } else if (!t22.active() || cull_bottom_left)
            && (!SET_PLATFORMS.has(t22.kind) || t22.slope() == 1 || cull_bottom_left)
        {
            if (t21.active() && !cull_right)
                || (SET_PLATFORMS.has(t25.kind) && t25.slope() == 2 && !cull_top_right)
            {
                342
            } else {
                414
            }
        } else if (t21.active() && !cull_right)
            || (SET_PLATFORMS.has(t25.kind) && t25.slope() == 2 && !cull_top_right)
        {
            144
        } else {
            378
        }
    } else if num9 == t && num8 == t {
        if t20.slope() == 2 && t21.slope() == 1 {
            252
        } else if t20.slope() == 2 {
            216
        } else if t21.slope() == 1 {
            234
        } else {
            0
        }
    } else if num9 == t && num8 == -1 {
        if t20.slope() != 2 {
            18
        } else {
            270
        }
    } else if num9 == -1 && num8 == t {
        if t21.slope() != 1 {
            36
        } else {
            288
        }
    } else if num9 != t && num8 == t {
        54
    } else if num9 == t && num8 != t {
        72
    } else if num9 != t && num9 != -1 && num8 == -1 {
        108
    } else if num9 != -1 || num8 == t || num8 == -1 {
        90
    } else {
        126
    };
    if let Some(cell) = world.tile_mut(x, y) {
        cell.frame_x = num10 as i16;
    }
}

/// The Bookshelves pass's inputs — the `DungeonData` fields it reads.
/// `bounds` is `data.dungeonBounds`; `wall_variants`/`shelf_styles` are
/// the `SetupDungeonDataVariables` rolls; `styles` is the dungeon's
/// `dungeonGenerationStyles` quad; `sets`/`current` back the
/// `IsConsidered*` calls (the pass uses the default `allDungeons: false`).
pub(crate) struct BookshelfData<'a> {
    pub bounds: &'a DungeonBounds,
    pub wall_variants: [u16; 3],
    pub shelf_styles: [i32; 3],
    pub styles: &'a [RoomStyle],
    pub sets: &'a [DungeonTileSets],
    pub current: usize,
    /// `data.Type == DungeonType.DualDungeon` — the water-candle minimum
    /// arm (`DungeonGlobalBookshelves.cs:31-39`).
    pub dual: bool,
    /// `data.CanGenerateFeatureAt`'s ported terms (the footprint's
    /// world-bounds + wall-350 gate plus the `dungeonEntrance` veto —
    /// `can_generate_at_feature`; the protected-bounds / generated-feature /
    /// generated-room terms have no port objects — the `dungeon_features`
    /// convention).
    pub footprint: &'a DungeonFootprint,
    /// `data.dungeonEntrance.Bounds` — the entrance rectangle the
    /// `CanGenerateFeatureAt` veto reads (`DungeonData.cs:134-137`).
    pub entrance: Option<(i32, i32, i32, i32)>,
    /// `data.dungeonEntrance`'s type (Dome/Tower refuse bookshelves inside
    /// their bounds).
    pub entrance_type: DungeonEntranceType,
    /// The placed pit traps' `Bounds` hitboxes (`DungeonPitTrap.cs:167`): a
    /// generated pit vetoes `DungeonGlobalBookshelves` inside its bounds
    /// (`DungeonPitTrap.cs:33-39`).
    pub feature_bounds: &'a [(i32, i32, i32, i32)],
}

/// `DungeonGlobalBookshelves.Bookshelves` (`DungeonGlobalBookshelves.cs:
/// 23-207`). Returns the number of shelf runs placed (the C#'s `num3`),
/// for tests.
///
/// Ported arms: the 1000-attempt budget (`num2`), the `maxTilesX / 20`
/// run target, the horizontal walk to a dungeon-brick wall column, the
/// 7x7 platform-proximity veto, the 3-tall headroom test, the run-length
/// walk (`k`), the style-0 waterbolt-book flag (`flag3`), the
/// `GetPlatformStyle`/`GetBookshelfMinMaxSizes` overrides, the
/// Per-shelf `TileFrame` (`:130`, the single-cell platform arm via
/// [`tile_frame_platform`]), the inline waterbolt book (`:131-139`
/// — its `Next(50)` roll runs AFTER the PlaceTile, unlike the helper's), and
/// the bottle/candle tail (`:144-196`) with the dual water-candle minimum
/// (5/10/15 by world size, `:31-38`).
///
/// Cited skip: the `data.dungeonEntrance` discard (`:26`) is a no-op; the
/// `CanGenerateFeatureAt` entrance term is wired through
/// `can_generate_at_feature` (`FeatureKind::Bookshelves`) and the
/// generated-pit term through `feature_bounds` (the placed pits' `Bounds`,
/// `DungeonPitTrap.cs:33-39`). The protected-bounds term and the
/// `BiomeDungeonRoom` veto (`BiomeDungeonRoom.cs:27-34`, shelves refused
/// inside a generated biome room) have no port objects: the port's crawler
/// produces only `LegacyDungeonRoom`s and no protected bounds, so both are
/// vacuous today (the `dungeon_features` convention).
pub(crate) fn bookshelves(world: &mut World, r: &mut HallSeed, data: &BookshelfData<'_>) -> i32 {
    let mut num = 0; // attempts since the last placed run
    let num2 = 1000; // the attempt budget
    let mut num3 = 0; // runs placed
    // `:30-39`: the dual water-candle minimum by world size.
    let mut num4 = if data.dual {
        match world_size(world.width) {
            1 => 10,
            2 => 15,
            _ => 5,
        }
    } else {
        -1
    };
    let is_wall = |w: u16| is_considered_dungeon_wall(data.sets, data.current, w, false);
    let is_tile = |t: u16| is_considered_dungeon_tile(data.sets, data.current, t, false);
    while num3 < world.width / 20 {
        num += 1;
        let mut num5 = r.range_i(data.bounds.left(), data.bounds.right());
        let num6 = r.range_i(data.bounds.top(), data.bounds.bottom());
        let mut flag = true;
        let wall0 = world.tile(num5, num6).map(|t| t.wall).unwrap_or(0);
        let active0 = world.tile(num5, num6).is_some_and(|t| t.active());
        if is_wall(wall0) && !active0 {
            // `:48-52`: the walk direction.
            let num7 = if r.range_i(0, 2) == 0 { -1 } else { 1 };
            // `:53-64`: walk until an active cell (or the world margin).
            while flag && !world.tile(num5, num6).is_some_and(|t| t.active()) {
                num5 -= num7;
                if num5 < 5 || num5 > world.width - 5 {
                    flag = false;
                } else {
                    let t = world.tile(num5, num6).copied();
                    if t.is_some_and(|t| t.active()) && !is_tile(t.unwrap().kind) {
                        flag = false;
                    }
                }
            }
            // `:65`: the wall column must be dungeon brick at y-1/y/y+1.
            let col_ok = |y: i32| {
                world
                    .tile(num5, y)
                    .is_some_and(|t| t.active() && is_tile(t.kind))
            };
            if flag && col_ok(num6) && col_ok(num6 - 1) && col_ok(num6 + 1) {
                num5 += num7;
                // `:68-78`: the 7x7 platform veto.
                'veto: for i in (num5 - 3)..=(num5 + 3) {
                    for j in (num6 - 3)..=(num6 + 3) {
                        if world
                            .tile(i, j)
                            .is_some_and(|t| t.active() && t.kind == 19)
                        {
                            flag = false;
                            break 'veto;
                        }
                    }
                }
                // `:79`: the 3-tall headroom (the C#'s non-short-circuit
                // `&` — all three reads happen; no side effects, so the
                // port's `&&` chain is observationally identical).
                let headroom = !world.tile(num5, num6 - 1).is_some_and(|t| t.active())
                    && !world.tile(num5, num6 - 2).is_some_and(|t| t.active())
                    && !world.tile(num5, num6 - 3).is_some_and(|t| t.active());
                if flag && headroom {
                    // `:81-85`: the CanGenerateFeatureAt veto — the C#
                    // sets flag = false (never read again; re-initialised
                    // next iteration) and `continue`s, SKIPPING the
                    // budget check at `:201`. The port keeps the
                    // continue verbatim. The generated-pit term
                    // (`DungeonPitTrap.cs:33-39`) vetoes the shelf inside a
                    // placed pit's hitbox.
                    if data.footprint.can_generate_at_feature(
                        world,
                        num5,
                        num6,
                        FeatureKind::Bookshelves,
                        data.entrance,
                        data.entrance_type,
                    ) && !data
                        .feature_bounds
                        .iter()
                        .any(|&(l, t, r, b)| num5 >= l && num5 < r && num6 >= t && num6 < b)
                    {
                        // `:86-91`: the run-length walk.
                        let mut k = num5;
                        let num8 = num5;
                        while k > data.bounds.left()
                            && k < data.bounds.right()
                            && !world.tile(k, num6).is_some_and(|t| t.active())
                            && !world.tile(k, num6 - 1).is_some_and(|t| t.active())
                            && !world.tile(k, num6 + 1).is_some_and(|t| t.active())
                        {
                            k += num7;
                        }
                        let k = (num5 - k).abs();
                        let mut flag2 = true;
                        let mut flag3 = r.range_i(0, 2) == 0;
                        if k > 5 {
                            let mut num9 = -1i32;
                            let mut min = 1;
                            let mut max = 4;
                            let wall_here =
                                world.tile(num5, num6).map(|t| t.wall).unwrap_or(0);
                            if let Some(idx) = style_for_wall(data.styles, wall_here) {
                                let s = style_at(data.styles, idx);
                                flag2 = s.style == 0;
                                if !flag2 {
                                    flag3 = false;
                                }
                                num9 = get_platform_style(s, r);
                                if let Some((mn, mx)) = s.bookshelf_min_max {
                                    min = mn;
                                    max = mx;
                                }
                            }
                            // `:110-141`: the shelf run.
                            let mut num10 = r.range_i(min, max);
                            while num10 > 0 {
                                num10 -= 1;
                                let wall_here =
                                    world.tile(num5, num6).map(|t| t.wall).unwrap_or(0);
                                if let Some(cell) = world.tile_mut(num5, num6) {
                                    cell.flags |= FLAG_ACTIVE;
                                    // Clear(TileDataType.Slope) (Tile.cs:773-777):
                                    // slope(0) AND halfBrick(false).
                                    cell.set_slope(0);
                                    cell.flags &= !crate::tile::FLAG_HALF_BRICK;
                                    cell.kind = 19;
                                }
                                let mut num11 = data.shelf_styles[0];
                                if wall_here == data.wall_variants[1] {
                                    num11 = data.shelf_styles[1];
                                }
                                if wall_here == data.wall_variants[2] {
                                    num11 = data.shelf_styles[2];
                                }
                                if num9 > -1 {
                                    num11 = num9;
                                }
                                if let Some(cell) = world.tile_mut(num5, num6) {
                                    cell.frame_y = (18 * num11) as i16;
                                }
                                // `Main.tileFrameImportant[19]` (Main.cs:7940)
                                // — the platform keeps its style frame through
                                // the world re-frame (edit/place.rs:376's twin).
                                if world.frame_important.len() > 19 {
                                    world.frame_important[19] = true;
                                }
                                // `:130` `WorldGen.TileFrame(num5, num6)` — the
                                // single-cell frame keeps the shelf cell's
                                // resetFrame:false and enters
                                // `TileFrameImportant`'s platform arm
                                // (`WorldGen.cs:86888-87065`), computing the
                                // platform `frameX` from the neighbours.
                                tile_frame_platform(world, num5, num6);
                                if flag3 {
                                    // `:131-139`: the inline waterbolt book —
                                    // PlaceTile FIRST, then the Next(50) roll
                                    // (the helper's order is roll-first; this
                                    // arm is verbatim its own).
                                    place_object_1x1_pass(world, r, num5, num6 - 1, 50);
                                    let roll = r.range_i(0, 50) == 0;
                                    let depth_ok = (num6 as f64)
                                        > (world.world_surface + world.rock_layer) / 2.0;
                                    let took = world
                                        .tile(num5, num6 - 1)
                                        .is_some_and(|t| t.kind == 50);
                                    if roll && depth_ok && took {
                                        if let Some(cell) = world.tile_mut(num5, num6 - 1) {
                                            cell.frame_x = 90;
                                        }
                                    }
                                }
                                num5 += num7;
                            }
                            num = 0;
                            num3 += 1;
                            // `:144-196`: the bottle/candle tail.
                            if !flag3 && r.range_i(0, 2) == 0 {
                                num5 = num8;
                                let ty = num6 - 1;
                                if flag2 {
                                    let mut num12 = if r.range_i(0, 4) == 0 { 1 } else { 0 };
                                    if num4 > 0 {
                                        num12 = 1;
                                    }
                                    let kind = match num12 {
                                        0 => 13,
                                        _ => 49,
                                    };
                                    place_object_1x1_pass(world, r, num5, ty, kind);
                                    let t = world.tile(num5, ty).copied();
                                    if t.is_some_and(|t| t.kind == 13) {
                                        let fx = if r.range_i(0, 2) == 0 { 18 } else { 36 };
                                        if let Some(cell) = world.tile_mut(num5, ty) {
                                            cell.frame_x = fx;
                                        }
                                    }
                                    if t.is_some_and(|t| t.active() && t.kind == 49) {
                                        num4 -= 1;
                                    }
                                } else {
                                    place_object_1x1_pass(world, r, num5, ty, 13);
                                    if world.tile(num5, ty).is_some_and(|t| t.kind == 13) {
                                        let fx = if r.range_i(0, 2) == 0 { 18 } else { 36 };
                                        if let Some(cell) = world.tile_mut(num5, ty) {
                                            cell.frame_x = fx;
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        // `:83-84`: flag = false; continue — the budget
                        // check below is skipped on this arm.
                        continue;
                    }
                }
            }
        }
        // `:201-205`: the budget exhaustion counts as a run.
        if num > num2 {
            num = 0;
            num3 += 1;
        }
    }
    num3
}

// --- the GroundFurniture selection layer (R2) --------------------------------
//
// `DungeonGlobalGroundFurniture` (`DungeonGlobalGroundFurniture.cs:34-874`)
// splits into the room/hall placement loops (they need the port's missing
// `DungeonRoom`/`DungeonHall` object lists — the wiring round's seam) and
// the PURE selection layer ported here: the wall-keyed default item rows
// (`:275-340`), the style item-list substitution
// (`GroundFurniture_GetFurnitureItem`, `:862-873`), the `Next(13)` kind
// ladder with its re-roll arms (`:363-371`), the area-size tables
// (`:372-506`), and the budget scalars (`:37-63/:191-218`). The placement
// tail (`:555-857`, the PlaceTile/Place4x2 arms + the candle/book/pot
// scatter) consumes these products; it rides the room/hall wiring.

/// The furniture item rows `GroundFurniture_ActuallyGenerateFurniture`
/// selects from (`DungeonGlobalGroundFurniture.cs:275-340`) — the C#'s
/// num4..num17 locals, named by their ladder slot:
/// num18=0 table(+chair), 1 workbench(+chair), 2 vase/statue, 3 bookcase,
/// 4 chair, 5 bed, 6 piano, 7 dresser, 8 sofa, 9 bathtub, 10 lamp,
/// 11 candelabra, 12 clock. `candle` (num7) also feeds the on-table
/// scatter (`:612-647/:692-728`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FurnitureItems {
    pub chair: i32,
    pub table: i32,
    pub workbench: i32,
    pub candle: i32,
    pub vase_or_statue: i32,
    pub bookcase: i32,
    pub bed: i32,
    pub piano: i32,
    pub dresser: i32,
    pub sofa: i32,
    pub bathtub: i32,
    pub lamp: i32,
    pub candelabra: i32,
    pub clock: i32,
}

/// The default rows (`:275-288`) — the blue-dungeon items.
const FURNITURE_BLUE: FurnitureItems = FurnitureItems {
    chair: 1396,
    table: 1397,
    workbench: 1398,
    candle: 1405,
    vase_or_statue: 1408,
    bookcase: 1414,
    bed: 1470,
    piano: 2376,
    dresser: 2386,
    sofa: 2402,
    bathtub: 2658,
    // `num16` (the LAMP item, BlueDungeonLamp = 2645) and `num15` (the
    // CANDELABRA item, BlueDungeonCandelabra = 2664): `ItemID.cs:6973/7011`.
    lamp: 2645,
    candelabra: 2664,
    clock: 3900,
};

/// `switch (wallType)` (`:289-323`) + the 94..105 painted-wall override
/// (`:324-340`). The override reads the CELL's wall (`Main.tile[num3,
/// j].wall`), not the passed `wallType` — the port takes both verbatim.
pub(crate) fn furniture_defaults(wall_type: u16, cell_wall: u16) -> FurnitureItems {
    let mut items = match wall_type {
        // `case 8` (`:291-306`) — green.
        8 => FurnitureItems {
            chair: 1399,
            table: 1400,
            workbench: 1401,
            candle: 1406,
            vase_or_statue: 1409,
            bookcase: 1415,
            bed: 1471,
            piano: 2377,
            dresser: 2387,
            sofa: 2403,
            bathtub: 2659,
            lamp: 2646,
            candelabra: 2665,
            clock: 3901,
        },
        // `case 9` (`:307-322`) — pink.
        9 => FurnitureItems {
            chair: 1402,
            table: 1403,
            workbench: 1404,
            candle: 1407,
            vase_or_statue: 1410,
            bookcase: 1416,
            bed: 1472,
            piano: 2378,
            dresser: 2388,
            sofa: 2404,
            bathtub: 2660,
            lamp: 2647,
            candelabra: 2666,
            clock: 3902,
        },
        _ => FURNITURE_BLUE,
    };
    // `:324-340`: the painted-wall band wins over the colour rows.
    if (94..=105).contains(&cell_wall) {
        items = FurnitureItems {
            chair: 1509,
            table: 1510,
            workbench: 1511,
            candle: 5743,
            vase_or_statue: -1,
            bookcase: 1512,
            bed: 5740,
            piano: 5750,
            dresser: 5741,
            sofa: 5753,
            bathtub: 5739,
            // num16 = 5748 (Gothic Lamp), num15 = 5742 (Gothic Candelabra).
            lamp: 5748,
            candelabra: 5742,
            clock: 5746,
        };
    }
    items
}

/// The style item lists `GroundFurniture_ActuallyGenerateFurniture`
/// substitutes through `GetFurnitureItem` (`:348-361`) — the
/// `DungeonGenerationStyleData` rows, in the C#'s substitution order
/// (table, workbench, candle, vase, bookcase, chair, bed, piano, dresser,
/// sofa, bathtub, lamp, candelabra, clock — NOTE lamp BEFORE candelabra,
/// `:359-360`). `None` is the C# null (the item becomes −1); `Some(&[])`
/// is `new int[0]` (the default item survives).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FurnitureStyleItems {
    pub table: Option<&'static [i32]>,
    pub workbench: Option<&'static [i32]>,
    pub candle: Option<&'static [i32]>,
    pub vase_or_statue: Option<&'static [i32]>,
    pub bookcase: Option<&'static [i32]>,
    pub chair: Option<&'static [i32]>,
    pub bed: Option<&'static [i32]>,
    pub piano: Option<&'static [i32]>,
    pub dresser: Option<&'static [i32]>,
    pub sofa: Option<&'static [i32]>,
    pub bathtub: Option<&'static [i32]>,
    pub lamp: Option<&'static [i32]>,
    pub candelabra: Option<&'static [i32]>,
    pub clock: Option<&'static [i32]>,
}

/// `GroundFurniture_GetFurnitureItem` (`DungeonGlobalGroundFurniture.cs:
/// 862-873`): null → −1 (NO draw); empty or style 0 → the default (NO
/// draw); else `items[genRand.Next(len)]`.
pub(crate) fn get_furniture_item(
    style_id: u8,
    r: &mut Rng,
    default_item: i32,
    items: Option<&'static [i32]>,
) -> i32 {
    let Some(items) = items else {
        return -1;
    };
    if items.is_empty() || style_id == 0 {
        return default_item;
    }
    items[r.range(0, items.len() as i32) as usize]
}

/// The full substitution chain (`:344-362`): when `GetStyleForWall`
/// resolved a style, `flag`/`flag2` become `Style == 0` and every item
/// row rides `GetFurnitureItem` in the C#'s order. Returns the items and
/// the style-0 flag (the placement tail's `flag`/`flag2` — both are the
/// same value here, `:346-347`).
pub(crate) fn furniture_items_for_style(
    defaults: FurnitureItems,
    style_id: u8,
    lists: &FurnitureStyleItems,
    r: &mut Rng,
) -> (FurnitureItems, bool) {
    let style0 = style_id == 0;
    let mut g = |d: i32, l: Option<&'static [i32]>| get_furniture_item(style_id, r, d, l);
    let items = FurnitureItems {
        table: g(defaults.table, lists.table),
        workbench: g(defaults.workbench, lists.workbench),
        candle: g(defaults.candle, lists.candle),
        vase_or_statue: g(defaults.vase_or_statue, lists.vase_or_statue),
        bookcase: g(defaults.bookcase, lists.bookcase),
        chair: g(defaults.chair, lists.chair),
        bed: g(defaults.bed, lists.bed),
        piano: g(defaults.piano, lists.piano),
        dresser: g(defaults.dresser, lists.dresser),
        sofa: g(defaults.sofa, lists.sofa),
        bathtub: g(defaults.bathtub, lists.bathtub),
        // `:359-360`: num16 (lamp) substitutes BEFORE num15 (candelabra).
        lamp: g(defaults.lamp, lists.lamp),
        candelabra: g(defaults.candelabra, lists.candelabra),
        clock: g(defaults.clock, lists.clock),
    };
    (items, style0)
}

/// The style item lists of the dual quads' statics
/// (`DungeonGenerationStyles.cs` — the same rows c32's tables carry; the
/// merger dedupes). Only the styles the dual dungeons generate are
/// listed; the lookup falls back to no substitution for anything else.
pub(crate) fn furniture_style_items(style_id: u8) -> Option<FurnitureStyleItems> {
    let lists = match style_id {
        // Cavern (`:207-220`).
        1 => FurnitureStyleItems {
            table: Some(&[32, 5894]),
            workbench: Some(&[36, 5896]),
            candle: Some(&[105, 713, 5883]),
            vase_or_statue: None,
            bookcase: Some(&[354, 5881]),
            chair: Some(&[34, 5884]),
            bed: Some(&[224, 5880]),
            piano: Some(&[333, 5891]),
            dresser: Some(&[334, 5888]),
            sofa: Some(&[2397, 5893]),
            bathtub: Some(&[336, 5879]),
            lamp: Some(&[342, 5889]),
            candelabra: Some(&[349, 714, 5882]),
            clock: Some(&[359, 5887]),
        },
        // Snow (`:250-263`).
        2 => FurnitureStyleItems {
            table: Some(&[2248, 5815]),
            workbench: Some(&[2252, 5817]),
            candle: Some(&[2049, 5802]),
            vase_or_statue: None,
            bookcase: Some(&[2031, 5800]),
            chair: Some(&[2288, 5803]),
            bed: Some(&[2068, 5799]),
            piano: Some(&[2247, 5811]),
            dresser: Some(&[3913, 5808]),
            sofa: Some(&[2635, 5814]),
            bathtub: Some(&[2076, 5798]),
            lamp: Some(&[2086, 5809]),
            candelabra: Some(&[2100, 5801]),
            clock: Some(&[2594, 5806]),
        },
        // Desert (`:292-305`).
        3 => FurnitureStyleItems {
            table: Some(&[4314]),
            workbench: Some(&[4315]),
            candle: Some(&[4303]),
            vase_or_statue: None,
            bookcase: Some(&[4300]),
            chair: Some(&[4304]),
            bed: Some(&[4299]),
            piano: Some(&[4310]),
            dresser: Some(&[4301]),
            sofa: Some(&[4313]),
            bathtub: Some(&[4298]),
            lamp: Some(&[4308]),
            candelabra: Some(&[4302]),
            clock: Some(&[4306]),
        },
        // Corruption (`:333-346`).
        4 => FurnitureStyleItems {
            table: Some(&[638, 3974, 5773]),
            workbench: Some(&[635, 3975, 5775]),
            candle: Some(&[2046, 3962, 5760]),
            vase_or_statue: None,
            bookcase: Some(&[2021, 3960, 5758]),
            chair: Some(&[628, 3963, 5761]),
            bed: Some(&[644, 3959, 5757]),
            piano: Some(&[641, 3971, 5769]),
            dresser: Some(&[647, 3968, 5766]),
            sofa: Some(&[2398, 3973, 5772]),
            bathtub: Some(&[2073, 3958, 5756]),
            lamp: Some(&[2083, 3969, 5767]),
            candelabra: Some(&[2093, 3961, 5759]),
            clock: Some(&[2593, 3966, 5764]),
        },
        // Crimson (`:374-387`).
        5 => FurnitureStyleItems {
            table: Some(&[917, 828, 5794]),
            workbench: Some(&[916, 813, 5796]),
            candle: Some(&[2154, 2047, 5781]),
            vase_or_statue: None,
            bookcase: Some(&[2136, 2022, 5779]),
            chair: Some(&[915, 809, 5782]),
            bed: Some(&[920, 2067, 5778]),
            piano: Some(&[919, 2246, 5790]),
            dresser: Some(&[918, 2640, 5787]),
            sofa: Some(&[2401, 2634, 5793]),
            bathtub: Some(&[2127, 2074, 5777]),
            lamp: Some(&[2132, 2084, 5788]),
            candelabra: Some(&[2150, 2094, 5780]),
            clock: Some(&[2604, 2598, 5785]),
        },
        // Hallow (`:455-468`).
        6 => FurnitureStyleItems {
            table: Some(&[640, 3920]),
            workbench: Some(&[637, 3909]),
            candle: Some(&[2051, 3890]),
            vase_or_statue: None,
            bookcase: Some(&[2027, 3917]),
            chair: Some(&[630, 3889]),
            bed: Some(&[646, 3897]),
            piano: Some(&[643, 3915]),
            dresser: Some(&[649, 3911]),
            sofa: Some(&[2400, 3918]),
            bathtub: Some(&[2078, 3895]),
            lamp: Some(&[2088, 3892]),
            candelabra: Some(&[2099, 3893]),
            clock: Some(&[2602, 3898]),
        },
        // GlowingMushroom (`:497-510`).
        7 => FurnitureStyleItems {
            table: Some(&[2550]),
            workbench: Some(&[814]),
            candle: Some(&[2542]),
            vase_or_statue: None,
            bookcase: Some(&[2540]),
            chair: Some(&[810]),
            bed: Some(&[2538]),
            piano: Some(&[2548]),
            dresser: Some(&[2545]),
            sofa: Some(&[2413]),
            bathtub: Some(&[2537]),
            lamp: Some(&[2547]),
            candelabra: Some(&[2541]),
            clock: Some(&[2599]),
        },
        // Jungle (`:621-634`).
        8 => FurnitureStyleItems {
            table: Some(&[639]),
            workbench: Some(&[636]),
            candle: Some(&[2050]),
            vase_or_statue: None,
            bookcase: Some(&[2026]),
            chair: Some(&[629]),
            bed: Some(&[645]),
            piano: Some(&[642]),
            dresser: Some(&[648]),
            sofa: Some(&[2399]),
            bathtub: Some(&[2077]),
            lamp: Some(&[2087]),
            candelabra: Some(&[2098]),
            clock: Some(&[2597]),
        },
        // Beehive (`:538-551`).
        9 => FurnitureStyleItems {
            table: Some(&[1717]),
            workbench: Some(&[2251]),
            candle: Some(&[2648]),
            vase_or_statue: None,
            bookcase: Some(&[2023]),
            chair: Some(&[1707]),
            bed: Some(&[1721]),
            piano: Some(&[2255]),
            dresser: Some(&[2395]),
            sofa: Some(&[2411]),
            bathtub: Some(&[2124]),
            lamp: Some(&[2129]),
            candelabra: Some(&[2095]),
            clock: Some(&[2240]),
        },
        // Temple (`:661-674`) — the only style with a vase/statue row.
        10 => FurnitureStyleItems {
            table: Some(&[1144]),
            workbench: Some(&[1145]),
            candle: Some(&[2052]),
            vase_or_statue: Some(&[1152, 1153, 1154]),
            bookcase: Some(&[2030]),
            chair: Some(&[1143]),
            bed: Some(&[2069]),
            piano: Some(&[2385]),
            dresser: Some(&[2396]),
            sofa: Some(&[2416]),
            bathtub: Some(&[2079]),
            lamp: Some(&[2089]),
            candelabra: Some(&[2101]),
            clock: Some(&[2595]),
        },
        // Shimmer (`:87-100`).
        11 => FurnitureStyleItems {
            table: Some(&[5565]),
            workbench: Some(&[5566]),
            candle: Some(&[5553]),
            vase_or_statue: None,
            bookcase: Some(&[5550]),
            chair: Some(&[5554]),
            bed: Some(&[5549]),
            piano: Some(&[5561]),
            dresser: Some(&[5551]),
            sofa: Some(&[5564]),
            bathtub: Some(&[5548]),
            lamp: Some(&[5559]),
            candelabra: Some(&[5552]),
            clock: Some(&[5557]),
        },
        // Spider (`:127-140`).
        12 => FurnitureStyleItems {
            table: Some(&[32]),
            workbench: Some(&[36]),
            candle: Some(&[105, 713]),
            vase_or_statue: None,
            bookcase: Some(&[354]),
            chair: Some(&[34]),
            bed: Some(&[224]),
            piano: Some(&[333]),
            dresser: Some(&[334]),
            sofa: Some(&[2397]),
            bathtub: Some(&[336]),
            lamp: Some(&[342]),
            candelabra: Some(&[349, 714]),
            clock: Some(&[359]),
        },
        // LivingWood (`:167-180`) and LivingMahogany (`:579-592`) — the
        // same furniture rows (both LivingWoodStyleData).
        13 | 14 => FurnitureStyleItems {
            table: Some(&[829]),
            workbench: Some(&[2633]),
            candle: Some(&[2153]),
            vase_or_statue: None,
            bookcase: Some(&[2135]),
            chair: Some(&[806]),
            bed: Some(&[2139]),
            piano: Some(&[2245]),
            dresser: Some(&[3914]),
            sofa: Some(&[2636]),
            bathtub: Some(&[2126]),
            lamp: Some(&[2131]),
            candelabra: Some(&[2149]),
            clock: Some(&[2596]),
        },
        // Crystal (`:414-427`).
        15 => FurnitureStyleItems {
            table: Some(&[3920]),
            workbench: Some(&[3909]),
            candle: Some(&[3890]),
            vase_or_statue: None,
            bookcase: Some(&[3917]),
            chair: Some(&[3889]),
            bed: Some(&[3897]),
            piano: Some(&[3915]),
            dresser: Some(&[3911]),
            sofa: Some(&[3918]),
            bathtub: Some(&[3895]),
            lamp: Some(&[3892]),
            candelabra: Some(&[3893]),
            clock: Some(&[3898]),
        },
        _ => return None,
    };
    Some(lists)
}

/// The `Next(13)` furniture-kind ladder (`:363-371`): the initial draw,
/// the 10/11/12 re-roll (`Next(4) != 0` → redraw), then the while-loop
/// that rejects kinds whose item is −1 (2 vase, 5 bed, 6 piano,
/// 7 dresser, 8 sofa, 9 bathtub, 10/11/12 the lamp/candelabra/clock
/// trio). Kinds 0/1/3/4 are never rejected (their items are always
/// present in the default rows).
///
/// VERBATIM C# QUIRK (`:368` vs `:831/:840`): the rejection loop checks
/// kind 10 against num15 (the CANDELABRA) and kind 11 against num16 (the
/// LAMP), while the placement arms place kind 10 → num16 (lamp) and kind
/// 11 → num15 (candelabra) — the loop's two checks are SWAPPED relative
/// to the placement. The port keeps the swap 1:1.
pub(crate) fn roll_furniture_kind(items: &FurnitureItems, r: &mut Rng) -> i32 {
    let mut num18 = r.range(0, 13);
    if (num18 == 10 || num18 == 11 || num18 == 12) && r.range(0, 4) != 0 {
        num18 = r.range(0, 13);
    }
    while (num18 == 2 && items.vase_or_statue == -1)
        || (num18 == 5 && items.bed == -1)
        || (num18 == 6 && items.piano == -1)
        || (num18 == 7 && items.dresser == -1)
        || (num18 == 8 && items.sofa == -1)
        || (num18 == 9 && items.bathtub == -1)
        // `:368`: kind 10 checks num15 (candelabra), kind 11 num16 (lamp)
        // — the swapped pair, verbatim (the placement arms are the other
        // way round, `:831-848`).
        || (num18 == 10 && items.candelabra == -1)
        || (num18 == 11 && items.lamp == -1)
        || (num18 == 12 && items.clock == -1)
    {
        num18 = r.range(0, 13);
    }
    num18
}

/// The furniture area half-sizes (`:372-506`): `(num19, num20)` per kind
/// — the regular table, then the `noRegularFurnitureAreaChecks` override
/// table (the hall fallback arm, `:163/:171`). Index = the ladder kind.
const FURNITURE_AREA: [(i32, i32); 13] = [
    (5, 4), // 0 table
    (4, 3), // 1 workbench
    (3, 5), // 2 vase/statue
    (4, 6), // 3 bookcase
    (3, 3), // 4 chair
    (5, 3), // 5 bed
    (5, 4), // 6 piano
    (5, 4), // 7 dresser
    (5, 4), // 8 sofa
    (5, 3), // 9 bathtub
    (2, 4), // 10 lamp
    (3, 3), // 11 candelabra
    (2, 5), // 12 clock
];

/// The `noRegularFurnitureAreaChecks` table (`:439-506`).
const FURNITURE_AREA_NO_CHECKS: [(i32, i32); 13] = [
    (3, 4),
    (2, 3),
    (3, 5),
    (3, 6),
    (1, 3),
    (4, 3),
    (4, 4),
    (4, 4),
    (4, 4),
    (4, 3),
    (1, 4),
    (2, 3),
    (2, 5),
];

/// The area lookup — kind −1 (the area-check veto, `:532/:553`) has no
/// row; the C# leaves num19/num20 at 0, so the port returns (0, 0).
pub(crate) fn furniture_area(kind: i32, no_regular_checks: bool) -> (i32, i32) {
    if !(0..13).contains(&kind) {
        return (0, 0);
    }
    if no_regular_checks {
        FURNITURE_AREA_NO_CHECKS[kind as usize]
    } else {
        FURNITURE_AREA[kind as usize]
    }
}

/// The area-width gate (`:546-554`): `num22 = num19 * 1.75f` (the
/// regular arm) or `num19` (no-checks); a run narrower than that vetoes
/// the kind (`num18 = -1`). f32 arithmetic verbatim.
pub(crate) fn furniture_width_gate(run_width: i32, half_width: i32, no_regular_checks: bool) -> bool {
    let num22 = if no_regular_checks {
        half_width as f32
    } else {
        half_width as f32 * 1.75f32
    };
    (run_width as f32) >= num22
}

/// The dual room/hall budgets (`GroundFurniture_DualDungeons`,
/// `:37-63`): `num = maxTilesX / 4200f`; alch/bewitch =
/// `(1 + (int)num) * globalFeatureScalar` (the f32→int truncation inside
/// the sum is verbatim — `(float)(int)num`, not `num`); both zero when
/// no style-0 is in the quad (`:40-53`); the water-candle minimum
/// 5/10/15 by world size (`:54-63`). `defaultCount` 4 (rooms, `:64`) /
/// 6 (halls, `:65`) — `GetFurnitureCount`'s base returns the default
/// (`DungeonRoom.cs:261-264`, `DungeonHall.cs:54-57`).
pub(crate) fn dual_furniture_budgets(
    max_x: i32,
    global_feature_scalar: f64,
    has_style0: bool,
) -> (i32, i32, i32) {
    let num = max_x as f32 / 4200f32;
    let mut alch = ((1f32 + (num as i32) as f32) as f64 * global_feature_scalar) as i32;
    let mut bewitch = alch;
    if !has_style0 {
        alch = 0;
        bewitch = 0;
    }
    let minimum_water_candles = match world_size(max_x) {
        1 => 10,
        2 => 15,
        _ => 5,
    };
    (alch, bewitch, minimum_water_candles)
}

/// The legacy `GroundFurniture` budgets (`:191-218`): the attempt count
/// `(2000 * num) * scalar`, the same alch/bewitch/style-0 gate, and the
/// water-candle minimum (−1 for a non-dual dungeon — the `:209-218` arm
/// only sets it under DualDungeon).
pub(crate) fn legacy_furniture_budgets(
    max_x: i32,
    global_feature_scalar: f64,
    has_style0: bool,
    dual: bool,
) -> (i32, i32, i32, i32) {
    let num = max_x as f32 / 4200f32;
    let attempts = ((2000f32 * num) as f64 * global_feature_scalar) as i32;
    let (alch, bewitch, mut candles) = dual_furniture_budgets(max_x, global_feature_scalar, has_style0);
    if !dual {
        candles = -1;
    }
    (attempts, alch, bewitch, candles)
}

// --- D-1: the classic GroundFurniture pass ----------------------------------

fn in_world_gen(world: &World, x: i32, y: i32, margin: i32) -> bool {
    x >= margin && y >= margin && x < world.width - margin && y < world.height - margin
}

fn active_gen(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

fn kind_gen(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map(|t| t.kind).unwrap_or(0)
}

fn wall_gen(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map(|t| t.wall).unwrap_or(0)
}

fn is_active_kind(world: &World, x: i32, y: i32, kind: u16) -> bool {
    world.tile(x, y).is_some_and(|t| t.active() && t.kind == kind)
}

/// The port's `Main.tileFrameImportant` mirror: the dungeon furniture and
/// painting kinds are boot-static in the C# (`Main.cs:7663-7687`), so the
/// load-time framer keeps their stored frames. The port's per-world mirror
/// is populated by `pipeline::boot_statics`, which does not list these —
/// mark them as the pass writes them (the dungeon's `fill_brick`/bookcase
/// inline marks follow the same convention).
fn mark_important(world: &mut World, kind: u16) {
    if (kind as usize) < world.frame_important.len() {
        world.frame_important[kind as usize] = true;
    }
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`) for the furniture
/// walk: active, solid, non-solid-top, not a half brick, no slope. The crawl
/// runs with `SetCrackedBrickSolidity(false)` (`DungeonCrawler.cs:369`), so
/// `Main.tileSolid[481/482/483]` is false here (`CrackedSolidity(false)`).
fn solid_gen(world: &World, x: i32, y: i32) -> bool {
    let cracked = CrackedSolidity(false);
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && !t.inactive()
            && cracked.solid_kind_in(world, t.kind)
            && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
    })
}

/// `WorldGen.KillTile`'s generation strip (`WorldGen.cs:64514-64519`, the
/// `ocean.rs:1907` convention): inactive, type 0, frames -1, paint and
/// coating cleared, `frameNumber` 0, wall and liquid kept.
pub(crate) fn kill_tile_gen(world: &mut World, x: i32, y: i32) {
    if !in_world_gen(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    if !t.active() {
        return;
    }
    // `WorldGen.cs:64514-64519`: `active(false); halfBrick(false);
    // frameX = -1; frameY = -1; ClearBlockPaintAndCoating(); frameNumber(0);`
    // then `:64546-64547` `type = 0; inActive(false);`. `-1` is the port's
    // must-recompute sentinel (tile.rs). `ClearBlockPaintAndCoating` is
    // `color(0) + fullbrightBlock(false) + invisibleBlock(false)`
    // (`Tile.cs:904-909`), so the paint byte (`meta`), the Glow coat
    // (`FLAG_FULLBRIGHT`), the Echo coat (`extras`) and `frameNumber`
    // (`variants`) all reset with it.
    t.flags &= !(FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_INACTIVE);
    // `WorldGen.cs:64548` ends `KillTile` with `SquareTileFrame(i, j)`, whose
    // `TileFrame` inactive branch (`:82847-82852`) runs `halfBrick(false)`,
    // `ClearBlockPaintAndCoating()` and `slope(0)` on the killed cell. The
    // slope clear is part of the KillTile tail (`JunglePass.cs:170` carve).
    t.set_slope(0);
    t.kind = 0;
    t.frame_x = -1;
    t.frame_y = -1;
    t.set_paint(0);
    t.flags &= !crate::tile::FLAG_FULLBRIGHT;
    world.set_frame_number(i, 0);
    world.set_invisible_block(x, y, false);
}

/// `ItemID.Sets.DerivedPlacementDetails[item]` / `(createTile, placeStyle)`
/// for the dungeon furniture items — the table the C# `WorldGen.PlaceTile`
/// resolves each chosen item through (`DungeonGlobalGroundFurniture.cs:577-580`,
/// `num5 = GroundFurniture_GetFurnitureItem(...)` then
/// `ItemID.Sets.DerivedPlacementDetails[num5]`; `:862-873`), read from
/// `Item.SetDefaults` (the `tr-app` `itemdata.rs` generated table).
///
/// The rows cover EVERY id `furniture_style_items` can substitute — the
/// blue/green/pink defaults, the painted-band "Gothic" rows, the
/// GlowingMushroom rows and each dual quad's style rows (Cavern, Snow,
/// Desert, Corruption, Crimson, Hallow, Jungle, Beehive, Temple, Shimmer,
/// Spider, LivingWood(Mahogany), Crystal). Earlier this was the 68
/// default-row ids only, so every non-style-0 dual substitution fell to
/// `None` and never placed; the C# has no item→tile hardcoding beyond this
/// one `DerivedPlacementDetails` table.
fn furniture_tile(item: i32) -> Option<(u16, i32)> {
    Some(match item {
        32 => (14, 0), // Wooden Table
        34 => (15, 0), // Wooden Chair
        36 => (18, 0), // Work Bench
        105 => (33, 0), // Candle
        224 => (79, 0), // Bed
        333 => (87, 0), // Piano
        334 => (88, 0), // Dresser
        336 => (90, 0), // Bathtub
        342 => (93, 0), // Tiki Torch
        349 => (100, 0), // Candelabra
        354 => (101, 0), // Bookcase
        359 => (104, 0), // Grandfather Clock
        628 => (15, 2), // Ebonwood Chair
        629 => (15, 3), // Rich Mahogany Chair
        630 => (15, 4), // Pearlwood Chair
        635 => (18, 1), // Ebonwood Work Bench
        636 => (18, 2), // Rich Mahogany Work Bench
        637 => (18, 3), // Pearlwood Work Bench
        638 => (14, 1), // Ebonwood Table
        639 => (14, 2), // Rich Mahogany Table
        640 => (14, 3), // Pearlwood Table
        641 => (87, 1), // Ebonwood Piano
        642 => (87, 2), // Rich Mahogany Piano
        643 => (87, 3), // Pearlwood Piano
        644 => (79, 1), // Ebonwood Bed
        645 => (79, 2), // Rich Mahogany Bed
        646 => (79, 3), // Pearlwood Bed
        647 => (88, 1), // Ebonwood Dresser
        648 => (88, 2), // Rich Mahogany Dresser
        649 => (88, 3), // Pearlwood Dresser
        713 => (174, 0), // Platinum Candle
        714 => (173, 0), // Platinum Candelabra
        806 => (15, 5), // Living Wood Chair
        809 => (15, 8), // Flesh Chair
        810 => (15, 9), // Mushroom Chair
        813 => (18, 6), // Flesh Work Bench
        814 => (18, 7), // Mushroom Work Bench
        828 => (14, 5), // Flesh Table
        829 => (14, 6), // Living Wood Table
        915 => (15, 11), // Shadewood Chair
        916 => (18, 9), // Shadewood Work Bench
        917 => (14, 8), // Shadewood Table
        918 => (88, 4), // Shadewood Dresser
        919 => (87, 4), // Shadewood Piano
        920 => (79, 4), // Shadewood Bed
        1143 => (15, 12), // Lihzahrd Chair
        1144 => (14, 9), // Lihzahrd Table
        1145 => (18, 10), // Lihzahrd Work Bench
        1152 => (105, 43), // Lihzahrd Statue
        1153 => (105, 44), // Lihzahrd Watcher Statue
        1154 => (105, 45), // Lihzahrd Guardian Statue
        1396 => (15, 13), // Blue Dungeon Chair
        1397 => (14, 10), // Blue Dungeon Table
        1398 => (18, 11), // Blue Dungeon Work Bench
        1399 => (15, 14), // Green Dungeon Chair
        1400 => (14, 11), // Green Dungeon Table
        1401 => (18, 12), // Green Dungeon Work Bench
        1402 => (15, 15), // Pink Dungeon Chair
        1403 => (14, 12), // Pink Dungeon Table
        1404 => (18, 13), // Pink Dungeon Work Bench
        1405 => (33, 1), // Blue Dungeon Candle
        1406 => (33, 2), // Green Dungeon Candle
        1407 => (33, 3), // Pink Dungeon Candle
        1408 => (105, 46), // Blue Dungeon Vase
        1409 => (105, 47), // Green Dungeon Vase
        1410 => (105, 48), // Pink Dungeon Vase
        1414 => (101, 1), // Blue Dungeon Bookcase
        1415 => (101, 2), // Green Dungeon Bookcase
        1416 => (101, 3), // Pink Dungeon Bookcase
        1470 => (79, 5), // Blue Dungeon Bed
        1471 => (79, 6), // Green Dungeon Bed
        1472 => (79, 7), // Pink Dungeon Bed
        1509 => (15, 17), // Gothic Chair
        1510 => (14, 14), // Gothic Table
        1511 => (18, 15), // Gothic Work Bench
        1512 => (101, 5), // Gothic Bookcase
        1707 => (15, 22), // Honey Chair
        1717 => (14, 19), // Honey Table
        1721 => (79, 11), // Honey Bed
        2021 => (101, 7), // Ebonwood Bookcase
        2022 => (101, 8), // Flesh Bookcase
        2023 => (101, 9), // Honey Bookcase
        2026 => (101, 12), // Rich Mahogany Bookcase
        2027 => (101, 13), // Pearlwood Bookcase
        2030 => (101, 16), // Lihzahrd Bookcase
        2031 => (101, 17), // Frozen Bookcase
        2046 => (33, 5), // Ebonwood Candle
        2047 => (33, 6), // Flesh Candle
        2049 => (33, 8), // Frozen Candle
        2050 => (33, 9), // Rich Mahogany Candle
        2051 => (33, 10), // Pearlwood Candle
        2052 => (33, 11), // Lihzahrd Candle
        2067 => (79, 14), // Flesh Bed
        2068 => (79, 15), // Frozen Bed
        2069 => (79, 16), // Lihzahrd Bed
        2073 => (90, 2), // Ebonwood Bathtub
        2074 => (90, 3), // Flesh Bathtub
        2076 => (90, 5), // Frozen Bathtub
        2077 => (90, 6), // Rich Mahogany Bathtub
        2078 => (90, 7), // Pearlwood Bathtub
        2079 => (90, 8), // Lihzahrd Bathtub
        2083 => (93, 2), // Ebonwood Lamp
        2084 => (93, 3), // Flesh Lamp
        2086 => (93, 5), // Frozen Lamp
        2087 => (93, 6), // Rich Mahogany Lamp
        2088 => (93, 7), // Pearlwood Lamp
        2089 => (93, 8), // Lihzahrd Lamp
        2093 => (100, 2), // Ebonwood Candelabra
        2094 => (100, 3), // Flesh Candelabra
        2095 => (100, 4), // Honey Candelabra
        2098 => (100, 7), // Rich Mahogany Candelabra
        2099 => (100, 8), // Pearlwood Candelabra
        2100 => (100, 9), // Frozen Candelabra
        2101 => (100, 10), // Lihzahrd Candelabra
        2124 => (90, 11), // Honey Bathtub
        2126 => (90, 13), // Living Wood Bathtub
        2127 => (90, 14), // Shadewood Bathtub
        2129 => (93, 11), // Honey Lamp
        2131 => (93, 13), // Living Wood Lamp
        2132 => (93, 14), // Shadewood Lamp
        2135 => (101, 18), // Living Wood Bookcase
        2136 => (101, 19), // Shadewood Bookcase
        2139 => (79, 19), // Living Wood Bed
        2149 => (100, 13), // Living Wood Candelabra
        2150 => (100, 14), // Shadewood Candelabra
        2153 => (33, 14), // Living Wood Candle
        2154 => (33, 15), // Shadewood Candle
        2240 => (104, 4), // Honey Clock
        2245 => (87, 5), // Living Wood Piano
        2246 => (87, 6), // Flesh Piano
        2247 => (87, 7), // Frozen Piano
        2248 => (14, 24), // Frozen Table
        2251 => (18, 19), // Honey Work Bench
        2252 => (18, 20), // Frozen Work Bench
        2255 => (87, 9), // Honey Piano
        2288 => (15, 28), // Frozen Chair
        2376 => (87, 11), // Blue Dungeon Piano
        2377 => (87, 12), // Green Dungeon Piano
        2378 => (87, 13), // Pink Dungeon Piano
        2385 => (87, 20), // Lihzahrd Piano
        2386 => (88, 5), // Blue Dungeon Dresser
        2387 => (88, 6), // Green Dungeon Dresser
        2388 => (88, 7), // Pink Dungeon Dresser
        2395 => (88, 14), // Honey Dresser
        2396 => (88, 15), // Lihzahrd Dresser
        2397 => (89, 1), // Sofa
        2398 => (89, 2), // Ebonwood Sofa
        2399 => (89, 3), // Rich Mahogany Sofa
        2400 => (89, 4), // Pearlwood Sofa
        2401 => (89, 5), // Shadewood Sofa
        2402 => (89, 6), // Blue Dungeon Sofa
        2403 => (89, 7), // Green Dungeon Sofa
        2404 => (89, 8), // Pink Dungeon Sofa
        2411 => (89, 15), // Honey Sofa
        2413 => (89, 17), // Mushroom Sofa (A06-0107 / Item.cs:20149-20160 range arm wins over dead case 2413 at :20916)
        2416 => (89, 20), // Lihzahrd Sofa
        2537 => (90, 18), // Mushroom Bathtub
        2538 => (79, 23), // Mushroom Bed
        2540 => (101, 24), // Mushroom Bookcase
        2541 => (100, 19), // Mushroom Candelabra
        2542 => (33, 19), // Mushroom Candle
        2545 => (88, 17), // Mushroom Dresser
        2547 => (93, 19), // Mushroom Lamp
        2548 => (87, 22), // Mushroom Piano
        2550 => (14, 27), // Mushroom Table
        2593 => (104, 10), // Ebonwood Clock
        2594 => (104, 11), // Frozen Clock
        2595 => (104, 12), // Lihzahrd Clock
        2596 => (104, 13), // Living Wood Clock
        2597 => (104, 14), // Rich Mahogany Clock
        2598 => (104, 15), // Flesh Clock
        2599 => (104, 16), // Mushroom Clock
        2602 => (104, 19), // Pearlwood Clock
        2604 => (104, 21), // Shadewood Clock
        2633 => (18, 26), // Living Wood Work Bench
        2634 => (89, 26), // Flesh Sofa
        2635 => (89, 27), // Frozen Sofa
        2636 => (89, 28), // Living Wood Sofa
        2640 => (88, 23), // Flesh Dresser
        2645 => (93, 24), // Blue Dungeon Lamp
        2646 => (93, 25), // Green Dungeon Lamp
        2647 => (93, 26), // Pink Dungeon Lamp
        2648 => (33, 22), // Honey Candle
        2658 => (90, 21), // Blue Dungeon Bathtub
        2659 => (90, 22), // Green Dungeon Bathtub
        2660 => (90, 23), // Pink Dungeon Bathtub
        2664 => (100, 22), // Blue Dungeon Candelabra
        2665 => (100, 23), // Green Dungeon Candelabra
        2666 => (100, 24), // Pink Dungeon Candelabra
        3889 => (15, 36), // Crystal Chair
        3890 => (33, 30), // Crystal Candle
        3892 => (93, 31), // Crystal Lamp
        3893 => (100, 31), // Crystal Candelabra
        3895 => (90, 31), // Crystal Bathtub
        3897 => (79, 31), // Crystal Bed
        3898 => (104, 28), // Crystal Clock
        3900 => (104, 30), // Dungeon Clock Blue
        3901 => (104, 31), // Dungeon Clock Green
        3902 => (104, 32), // Dungeon Clock Pink
        3909 => (18, 31), // Crystal Workbench
        3911 => (88, 28), // Crystal Dresser
        3913 => (88, 30), // Frozen Dresser
        3914 => (88, 31), // Living Wood Dresser
        3915 => (87, 30), // Crystal Piano
        3917 => (101, 32), // Crystal Book Case
        3918 => (89, 33), // Crystal Sofa
        3920 => (469, 0), // Crystal Table
        3958 => (90, 33), // Lesion Bathtub
        3959 => (79, 33), // Lesion Bed
        3960 => (101, 34), // Lesion Bookcase
        3961 => (100, 33), // Lesion Candelabra
        3962 => (33, 32), // Lesion Candle
        3963 => (15, 38), // Lesion Chair
        3966 => (104, 34), // Lesion Clock
        3968 => (88, 33), // Lesion Dresser
        3969 => (93, 33), // Lesion Lamp
        3971 => (87, 33), // Lesion Piano
        3973 => (89, 36), // Lesion Sofa
        3974 => (469, 2), // Lesion Table
        3975 => (18, 34), // Lesion Workbench
        4298 => (90, 38), // Sandstone Bathtub
        4299 => (79, 38), // Sandstone Bed
        4300 => (101, 39), // Sandstone Bookcase
        4301 => (88, 38), // Sandstone Dresser
        4302 => (100, 38), // Sandstone Candelabra
        4303 => (33, 37), // Sandstone Candle
        4304 => (15, 43), // Sandstone Chair
        4306 => (104, 39), // Sandstone Clock
        4308 => (93, 38), // Sandstone Lamp
        4310 => (87, 38), // Sandstone Piano
        4313 => (89, 41), // Sandstone Sofa
        4314 => (469, 7), // Sandstone Table
        4315 => (18, 39), // Sandstone Workbench
        5548 => (90, 43), // Aetherium Bathtub
        5549 => (79, 43), // Aetherium Bed
        5550 => (101, 44), // Aetherium Bookcase
        5551 => (88, 43), // Aetherium Dresser
        5552 => (100, 43), // Aetherium Candelabra
        5553 => (33, 42), // Aetherium Candle
        5554 => (15, 48), // Aetherium Chair
        5557 => (104, 44), // Aetherium Clock
        5559 => (93, 43), // Aetherium Lamp
        5561 => (87, 43), // Aetherium Piano
        5564 => (89, 47), // Aetherium Sofa
        5565 => (469, 12), // Aetherium Table
        5566 => (18, 44), // Aetherium Workbench
        5739 => (90, 47), // Gothic Bathtub
        5740 => (79, 47), // Gothic Bed
        5741 => (88, 47), // Gothic Dresser
        5742 => (100, 47), // Gothic Candelabra
        5743 => (33, 46), // Gothic Candle
        5746 => (104, 48), // Gothic Clock
        5748 => (93, 47), // Gothic Lamp
        5750 => (87, 47), // Gothic Piano
        5753 => (89, 51), // Gothic Sofa
        5756 => (90, 48), // Demonite Bathtub
        5757 => (79, 48), // Demonite Bed
        5758 => (101, 48), // Demonite Bookcase
        5759 => (100, 48), // Demonite Candelabra
        5760 => (33, 47), // Demonite Candle
        5761 => (15, 52), // Demonite Chair
        5764 => (104, 49), // Demonite Clock
        5766 => (88, 48), // Demonite Dresser
        5767 => (93, 48), // Demonite Lamp
        5769 => (87, 48), // Demonite Piano
        5772 => (89, 52), // Demonite Sofa
        5773 => (469, 16), // Demonite Table
        5775 => (18, 48), // Demonite Workbench
        5777 => (90, 49), // Crimtane Bathtub
        5778 => (79, 49), // Crimtane Bed
        5779 => (101, 49), // Crimtane Bookcase
        5780 => (100, 49), // Crimtane Candelabra
        5781 => (33, 48), // Crimtane Candle
        5782 => (15, 53), // Crimtane Chair
        5785 => (104, 50), // Crimtane Clock
        5787 => (88, 49), // Crimtane Dresser
        5788 => (93, 49), // Crimtane Lamp
        5790 => (87, 49), // Crimtane Piano
        5793 => (89, 53), // Crimtane Sofa
        5794 => (469, 17), // Crimtane Table
        5796 => (18, 49), // Crimtane Workbench
        5798 => (90, 50), // Snow Bathtub
        5799 => (79, 50), // Snow Bed
        5800 => (101, 50), // Snow Bookcase
        5801 => (100, 50), // Snow Candelabra
        5802 => (33, 49), // Snow Candle
        5803 => (15, 54), // Snow Chair
        5806 => (104, 51), // Snow Clock
        5808 => (88, 50), // Snow Dresser
        5809 => (93, 50), // Snow Lamp
        5811 => (87, 50), // Snow Piano
        5814 => (89, 54), // Snow Sofa
        5815 => (469, 18), // Snow Table
        5817 => (18, 50), // Snow Workbench
        5879 => (90, 54), // Stone Bathtub
        5880 => (79, 54), // Stone Bed
        5881 => (101, 54), // Stone Bookcase
        5882 => (100, 54), // Stone Candelabra
        5883 => (33, 53), // Stone Candle
        5884 => (15, 57), // Stone Chair
        5887 => (104, 55), // Stone Clock
        5888 => (88, 54), // Stone Dresser
        5889 => (93, 54), // Stone Lamp
        5891 => (87, 54), // Stone Piano
        5893 => (89, 58), // Stone Sofa
        5894 => (469, 21), // Stone Table
        5896 => (18, 54), // Stone Workbench
        _ => return None,
    })
}

/// `WorldGen.PlaceTile`'s furniture dispatch (`WorldGen.cs:59974-60212`): the
/// item's `(createTile, placeStyle)` routed to the faithful `Place*x*`
/// helper. Returns the C# "the cell took the type" test.
fn place_furniture_item(world: &mut World, r: &mut Rng, x: i32, y: i32, item: i32) -> bool {
    let Some((kind, style)) = furniture_tile(item) else {
        return false;
    };
    mark_important(world, kind);
    match kind {
        // `case 14/26/86/87/88/89/114/186/187/215/217/218/377/469`: Place3x2.
        14 | 26 | 86 | 87 | 88 | 89 | 114 | 186 | 187 | 215 | 217 | 218 | 377 | 469 => {
            place_3x2(world, x, y, kind, style)
        }
        // `case 15/216/338/390`: Place1x2.
        15 => place_1x2(world, r, x, y, kind, style),
        // `case 16/18/29/103/134/462`: Place2x1.
        18 => place_2x1(world, x, y, kind, style),
        // `case 13/33/49/50/78/174/372/646`: PlaceOnTable1x1.
        13 | 33 | 49 | 50 | 78 | 174 | 372 | 646 => {
            place_on_table_1x1(world, r, x, y, kind as i32, style)
        }
        // `case 101/102/463`: Place3x4 (bookcase).
        101 => place_3x4(world, x, y, kind, style),
        // `case 79/90`: Place4x2 (direction handled by the caller).
        79 | 90 => place_4x2(world, x, y, kind, 1, style),
        // `case 92/93/453`: Place1xX (lamp).
        93 => place_1x_x(world, x, y, kind, style),
        // `case 94/95/97/98/99/100/125/126/172/173/287/751/752`: Place2x2
        // (candelabra) — 173 is the Platinum Candelabra row (`:60780-60794`).
        100 | 173 => place_2x2(world, x, y, kind, style),
        // `case 104/105`: Place2xX (clock / vase).
        104 | 105 => place_2x_x(world, x, y, kind, style),
        _ => {}
    }
    is_active_kind(world, x, y, kind)
}

/// `DungeonData.CanGenerateFeatureAt`'s generated-feature loop
/// (`DungeonData.cs:145-156`): a cell inside a generated `DungeonFeature`'s
/// `Bounds` is refused when that feature's `CanGenerateFeatureAt` returns
/// false for the caller. For `DungeonGlobalGroundFurniture` the generated
/// `DungeonPitTrap`/`DungeonDropTrap`/`DungeonWindow` all return false
/// (`DungeonPitTrap.cs:33-40`, `DungeonDropTrap.cs:28-31`,
/// `DungeonWindow.cs:11-18`; `DungeonPillar`/`DungeonTileClump` return true
/// and are not in this list), so a plain hitbox list is exact.
fn in_feature_bounds(bounds: &[(i32, i32, i32, i32)], x: i32, y: i32) -> bool {
    bounds
        .iter()
        .any(|&(l, t, r, b)| x >= l && x < r && y >= t && y < b)
}

/// `DungeonGlobalGroundFurniture.GroundFurniture_ActuallyGenerateFurniture`
/// (`:255-861`). `stricter_special_check` is the classic caller's
/// `j < num2 / 2`; `no_regular_furniture_area_checks` is always false for
/// the classic pass. `alch`/`bewitch`/`minimum_water_candles` are the C#'s
/// `ref` counters. `feature_bounds` is the `DungeonData.CanGenerateFeatureAt`
/// generated-feature term (`DungeonData.cs:145-156`; see
/// [`in_feature_bounds`]).
#[allow(clippy::too_many_arguments)]
fn actually_generate_furniture(
    world: &mut World,
    fp: &DungeonFootprint,
    feature_bounds: &[(i32, i32, i32, i32)],
    styles: &[RoomStyle],
    dungeon_walls: &[u16],
    wall_type: u16,
    i: i32,
    j: i32,
    alch: &mut i32,
    bewitch: &mut i32,
    minimum_water_candles: &mut i32,
    stricter_special_check: bool,
    no_regular_furniture_area_checks: bool,
    r: &mut Rng,
) -> bool {
    // `:256-268` — the floor-run walk and its centre.
    let mut num = i;
    while in_world_gen(world, num, j, 0) && !active_gen(world, num, j) && solid_gen(world, num, j + 1)
    {
        num -= 1;
    }
    num += 1;
    let mut k = i;
    while in_world_gen(world, k, j, 0) && !active_gen(world, k, j) && solid_gen(world, k, j + 1) {
        k += 1;
    }
    k -= 1;
    let num2 = k - num;
    let num3 = (k + num) / 2;
    // `:270` — `data.CanGenerateFeatureAt(this, num3, j)`: the generated
    // feature bounds (`DungeonData.cs:145-156`) join the footprint gate.
    if !fp.can_generate_at(world, num3, j) || in_feature_bounds(feature_bounds, num3, j) {
        return false;
    }
    let cell_wall = wall_gen(world, num3, j);
    if active_gen(world, num3, j)
        || !dungeon_walls.contains(&cell_wall)
        || !solid_gen(world, num3, j + 1)
        || kind_gen(world, num3, j + 1) == 48
    {
        return false;
    }

    // `:275-362` — the wall-keyed default rows + the style substitution.
    let defaults = furniture_defaults(wall_type, cell_wall);
    let (items, style0) = match style_for_wall(styles, cell_wall) {
        Some(idx) => {
            let s = style_at(styles, idx);
            if s.style == 0 {
                (defaults, true)
            } else if let Some(lists) = furniture_style_items(s.style) {
                furniture_items_for_style(defaults, s.style, &lists, r)
            } else {
                (defaults, false)
            }
        }
        None => (defaults, true),
    };

    // `:363-371` — the kind ladder.
    let mut kind = roll_furniture_kind(&items, r);

    // `:372-506` — the area half-sizes.
    let (num19, num20) = furniture_area(kind, no_regular_furniture_area_checks);

    // `:507-554` — the area gate.
    let mut num21 = 0;
    if *alch > 0 || *bewitch > 0 {
        num21 = 15;
    }
    let mut flag3 = false;
    let mut flag4 = false;
    for l in (num3 - num19 - num21)..=(num3 + num19 + num21) {
        for m in (j - num20 - num21)..=(j + num21) {
            if !in_world_gen(world, l, m, 0) {
                continue;
            }
            if l >= num3 - num19
                && l <= num3 + num19
                && m >= j - num20
                && m <= j
            {
                // `:526` — `data.CanGenerateFeatureAt(this, l, m)`.
                if !fp.can_generate_at(world, l, m) || in_feature_bounds(feature_bounds, l, m) {
                    flag3 = true;
                    break;
                }
                if !no_regular_furniture_area_checks && active_gen(world, l, m) {
                    kind = -1;
                    break;
                }
            }
            if stricter_special_check
                && (*alch > 0 || *bewitch > 0)
                && active_gen(world, l, m)
                && (kind_gen(world, l, m) == 355 || kind_gen(world, l, m) == 354)
            {
                flag4 = true;
            }
        }
    }
    if flag3 {
        return false;
    }
    // `:546-554` — the width gate.
    let num22 = if no_regular_furniture_area_checks {
        num19 as f32
    } else {
        num19 as f32 * 1.75f32
    };
    if (num2 as f32) < num22 {
        kind = -1;
    }

    // `:555-575` — the alchemy/bewitching table arm.
    if (!flag4 && style0) && (*alch > 0 || *bewitch > 0) {
        if *alch > 0 {
            mark_important(world, 355);
            place_3x3(world, num3, j, 355, 0);
            if is_active_kind(world, num3, j, 355) {
                *alch -= 1;
                return true;
            }
        } else if *bewitch > 0 {
            mark_important(world, 354);
            place_3x3(world, num3, j, 354, 0);
            if is_active_kind(world, num3, j, 354) {
                *bewitch -= 1;
                return true;
            }
        }
    } else if items.table > -1 && kind == 0 {
        // `:576-652` — the table + the two side chairs + the candle scatter.
        if place_furniture_item(world, r, num3, j, items.table)
            && furniture_tile(items.table).is_some_and(|(tile, _)| {
                world
                    .tile(num3, j)
                    .is_some_and(|t| t.active() && t.kind == tile)
            })
        {
            if items.chair > -1 {
                if !active_gen(world, num3 - 2, j) {
                    place_furniture_item(world, r, num3 - 2, j, items.chair);
                    if active_gen(world, num3 - 2, j) {
                        if let Some(t) = world.tile_mut(num3 - 2, j) {
                            t.frame_x += 18;
                        }
                        if let Some(t) = world.tile_mut(num3 - 2, j - 1) {
                            t.frame_x += 18;
                        }
                    }
                }
                if !active_gen(world, num3 + 2, j) {
                    place_furniture_item(world, r, num3 + 2, j, items.chair);
                }
            }
            for n in (num3 - 1)..=(num3 + 1) {
                if r.range(0, 2) != 0 || active_gen(world, n, j - 2) {
                    continue;
                }
                let left_lit = crate::tiledata::TILE_LIGHTED.has(kind_gen(world, n - 1, j - 2));
                if style0 {
                    let mut num23 = r.range(0, 5);
                    if *minimum_water_candles > 0 {
                        num23 = 2;
                    }
                    if items.candle > -1 && num23 <= 1 && !left_lit {
                        place_furniture_item(world, r, n, j - 2, items.candle);
                    }
                    if num23 == 2 && !left_lit {
                        mark_important(world, 49);
                        place_on_table_1x1(world, r, n, j - 2, 49, 0);
                        if is_active_kind(world, n, j - 2, 49) {
                            *minimum_water_candles -= 1;
                        }
                        continue;
                    }
                    match num23 {
                        3 => {
                            mark_important(world, 50);
                            place_on_table_1x1(world, r, n, j - 2, 50, 0)
                        }
                        4 => {
                            mark_important(world, 103);
                            place_2x1(world, n, j - 2, 103, 0)
                        }
                        _ => {}
                    }
                } else {
                    let num24 = r.range(0, 3);
                    if items.candle > -1 && num24 <= 1 && !left_lit {
                        place_furniture_item(world, r, n, j - 2, items.candle);
                    } else if num24 == 2 {
                        mark_important(world, 103);
                        place_2x1(world, n, j - 2, 103, 0);
                    }
                }
            }
            return true;
        }
    } else if items.workbench > -1 && kind == 1 {
        // `:653-733` — the workbench + chair + scatter.
        if place_furniture_item(world, r, num3, j, items.workbench)
            && furniture_tile(items.workbench).is_some_and(|(tile, _)| {
                world
                    .tile(num3, j)
                    .is_some_and(|t| t.active() && t.kind == tile)
            })
        {
            if items.chair > -1 {
                if r.range(0, 2) == 0 {
                    if !active_gen(world, num3 - 1, j) {
                        place_furniture_item(world, r, num3 - 1, j, items.chair);
                        if active_gen(world, num3 - 1, j) {
                            if let Some(t) = world.tile_mut(num3 - 1, j) {
                                t.frame_x += 18;
                            }
                            if let Some(t) = world.tile_mut(num3 - 1, j - 1) {
                                t.frame_x += 18;
                            }
                        }
                    }
                } else if !active_gen(world, num3 + 2, j) {
                    place_furniture_item(world, r, num3 + 2, j, items.chair);
                }
            }
            for n in num3..=(num3 + 1) {
                if r.range(0, 2) != 0 || active_gen(world, n, j - 1) {
                    continue;
                }
                let left_lit = crate::tiledata::TILE_LIGHTED.has(kind_gen(world, n - 1, j - 1));
                if style0 {
                    let mut num26 = r.range(0, 5);
                    if *minimum_water_candles > 0 {
                        num26 = 2;
                    }
                    if items.candle > -1 && num26 <= 1 && !left_lit {
                        place_furniture_item(world, r, n, j - 1, items.candle);
                        continue;
                    }
                    if num26 == 2 && !left_lit {
                        mark_important(world, 49);
                        place_on_table_1x1(world, r, n, j - 1, 49, 0);
                        if is_active_kind(world, n, j - 1, 49) {
                            *minimum_water_candles -= 1;
                        }
                        continue;
                    }
                    match num26 {
                        3 => {
                            mark_important(world, 50);
                            place_on_table_1x1(world, r, n, j - 1, 50, 0)
                        }
                        4 => {
                            mark_important(world, 103);
                            place_2x1(world, n, j - 1, 103, 0)
                        }
                        _ => {}
                    }
                } else {
                    let num27 = r.range(0, 3);
                    if items.candle > -1 && num27 <= 1 && !left_lit {
                        place_furniture_item(world, r, n, j - 1, items.candle);
                    } else if num27 == 2 {
                        mark_important(world, 103);
                        place_2x1(world, n, j - 1, 103, 0);
                    }
                }
            }
            return true;
        }
    } else if items.vase_or_statue > -1 && kind == 2 {
        // `:734-742`
        if place_furniture_item(world, r, num3, j, items.vase_or_statue) {
            return true;
        }
    } else if items.bookcase > -1 && kind == 3 {
        // `:743-747` — VERBATIM: the bookcase arm never returns true, so the
        // placement does not count (the C# falls through to `return false`).
        place_furniture_item(world, r, num3, j, items.bookcase);
    } else if items.chair > -1 && kind == 4 {
        // `:748-765` — C# bumps `frameX` unconditionally after `PlaceTile`
        // (`DungeonGlobalGroundFurniture.cs:753-755`), whether or not the
        // placement took the cell.
        if r.range(0, 2) == 0 {
            place_furniture_item(world, r, num3, j, items.chair);
            if let Some(t) = world.tile_mut(num3, j) {
                t.frame_x += 18;
            }
            if let Some(t) = world.tile_mut(num3, j - 1) {
                t.frame_x += 18;
            }
        } else {
            place_furniture_item(world, r, num3, j, items.chair);
        }
        if furniture_tile(items.chair).is_some_and(|(tile, _)| is_active_kind(world, num3, j, tile)) {
            return true;
        }
    } else if items.bed > -1 && kind == 5 {
        // `:766-784`
        if let Some((tile, style)) = furniture_tile(items.bed) {
            if tile != u16::MAX {
                mark_important(world, tile);
                let dir = if r.range(0, 2) == 0 { 1 } else { -1 };
                place_4x2(world, num3, j, tile, dir, style);
                if is_active_kind(world, num3, j, tile) {
                    return true;
                }
            }
        }
    } else if items.piano > -1 && kind == 6 {
        // `:785-793`
        if place_furniture_item(world, r, num3, j, items.piano) {
            return true;
        }
    } else if items.dresser > -1 && kind == 7 {
        // `:794-802`
        if place_furniture_item(world, r, num3, j, items.dresser) {
            return true;
        }
    } else if items.sofa > -1 && kind == 8 {
        // `:803-811`
        if place_furniture_item(world, r, num3, j, items.sofa) {
            return true;
        }
    } else if items.bathtub > -1 && kind == 9 {
        // `:812-830`
        if let Some((tile, style)) = furniture_tile(items.bathtub) {
            if tile != u16::MAX {
                mark_important(world, tile);
                let dir = if r.range(0, 2) == 0 { 1 } else { -1 };
                place_4x2(world, num3, j, tile, dir, style);
                if is_active_kind(world, num3, j, tile) {
                    return true;
                }
            }
        }
    } else if items.lamp > -1 && kind == 10 {
        // `:831-839`
        if place_furniture_item(world, r, num3, j, items.lamp) {
            return true;
        }
    } else if items.candelabra > -1 && kind == 11 {
        // `:840-848`
        if place_furniture_item(world, r, num3, j, items.candelabra) {
            return true;
        }
    } else if items.clock > -1 && kind == 12 {
        // `:849-857`
        if place_furniture_item(world, r, num3, j, items.clock) {
            return true;
        }
    }
    false
}

/// `DungeonGlobalGroundFurniture.GroundFurniture` (`:187-252`) — the classic
/// (non-dual) pass. The attempt loop draws two `Next(...)` bands per attempt
/// (plus up to 1000 rescan pairs), descends to the floor and calls
/// `ActuallyGenerateFurniture`; the alch/bewitch budget drives the `j--`
/// counter (2000 iterations max). `bounds` is the `:493`-inflated
/// `dungeonBounds` (the port's `fp_light`); `wall_type` is
/// `data.wallVariants[0]`.
/// No-bounds convenience wrapper kept for callers without generated-feature
/// bounds (tests); the live classic pass calls [`ground_furniture_scoped`]
/// with `trap_bounds` (`dungeon.rs:3511`).
pub(crate) fn ground_furniture(
    world: &mut World,
    fp: &DungeonFootprint,
    styles: &[RoomStyle],
    wall_type: u16,
    r: &mut Rng,
) {
    ground_furniture_scoped(world, fp, styles, wall_type, &[], r);
}

/// [`ground_furniture`] with the `DungeonData.CanGenerateFeatureAt`
/// generated-feature bounds (`DungeonData.cs:145-156`) — the placed pit-trap
/// `Bounds` the bookshelves pass receives (`DungeonPitTrap.cs:33-40` refuses
/// `DungeonGlobalGroundFurniture`; `DungeonDropTrap`/`DungeonWindow` also
/// refuse it, `DungeonDropTrap.cs:28-31`, `DungeonWindow.cs:11-18`).
///
/// The classic pass call in `generate_dungeon` passes the already-computed
/// `trap_bounds` (`dungeon.rs:3297`, `:3511`).
pub(crate) fn ground_furniture_scoped(
    world: &mut World,
    fp: &DungeonFootprint,
    styles: &[RoomStyle],
    wall_type: u16,
    feature_bounds: &[(i32, i32, i32, i32)],
    r: &mut Rng,
) {
    let (attempts, mut alch, mut bewitch, mut candles) =
        legacy_furniture_budgets(world.width, 1.0, true, false);
    let mut num3 = 2000;
    let lo_x = fp.left;
    let hi_x = fp.right;
    let lo_y = fp.top.max(world.world_surface as i32 + 10);
    let hi_y = fp.bottom;
    let mut j = 0;
    while j < attempts {
        let keep = alch > 0 || bewitch > 0;
        if keep {
            num3 -= 1;
            if num3 <= 0 {
                break;
            }
        }
        // `:231-232` — the two band draws.
        let mut x = r.range(lo_x, hi_x.max(lo_x));
        let mut y = r.range(lo_y, hi_y.max(lo_y));
        // `:233-243` — the ≤1000 wall/air rescan.
        let mut tries = 1000;
        while !is_dungeon_wall(wall_gen(world, x, y)) || active_gen(world, x, y) {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            x = r.range(lo_x, hi_x.max(lo_x));
            y = r.range(lo_y, hi_y.max(lo_y));
        }
        // `:244-250` — the FirstSolid descent and the placement.
        if is_dungeon_wall(wall_gen(world, x, y)) && !active_gen(world, x, y) {
            let mut k = y;
            while !solid_gen(world, x, k) && k < world.height - 200 {
                k += 1;
            }
            // `:224`,`:249` — on a keep iteration C# does `j--` before the call,
            // so `stricterSpecialCheck` sees the decremented `j`.
            let strict_special_check = (if keep { j - 1 } else { j }) < attempts / 2;
            actually_generate_furniture(
                world,
                fp,
                feature_bounds,
                styles,
                DUNGEON_WALLS,
                wall_type,
                x,
                k - 1,
                &mut alch,
                &mut bewitch,
                &mut candles,
                strict_special_check,
                false,
                r,
            );
        }
        if !keep {
            j += 1;
        }
    }
}

// --- the dual GroundFurniture pass ------------------------------------------

/// `DungeonBounds.RandomPointInBounds` (`DungeonBounds.cs:103-106`):
/// `Next(Left, Right + 1)`, `Next(Top, Bottom + 1)` — the stored bounds are
/// the C# setters' `[10, maxTilesX-10]` clamps (`:53-99`).
fn random_point_in_bounds(
    inner: (i32, i32, i32, i32),
    max_x: i32,
    max_y: i32,
    r: &mut Rng,
) -> (i32, i32) {
    let (left, top, right, bottom) = inner;
    let x = r.range(
        left.clamp(10, max_x - 10),
        (right.clamp(10, max_x - 10) + 1).min(max_x - 9),
    );
    let y = r.range(
        top.clamp(10, max_y - 10),
        (bottom.clamp(10, max_y - 10) + 1).min(max_y - 9),
    );
    (x, y)
}

/// `DungeonGlobalGroundFurniture.GroundFurniture_DualDungeons`
/// (`:35-182`) — the `DungeonType.DualDungeon` arm. The C# walks the live
/// `data.dungeonRooms`/`data.dungeonHalls` objects: for each generated room
/// (default count 4) and hall (default count 6) it makes up to 50
/// `RandomPointInBounds` attempts, rejects non-dungeon-wall / active cells,
/// descends with `FirstSolid` (rooms unbounded, halls clamped to the hall
/// `Bounds`), then calls `ActuallyGenerateFurniture`.
///
/// Per-room `flag2` is `settings.StyleData.Style == 0 && (alch || bewitch)`
/// (`:78`/`:120`), so the first call spends the alch/bewitch budget only on
/// style-0 rooms; every other call uses a zeroed shared counter
/// (`ref alchTableCount2, ref alchTableCount2` — the C# alias). The port
/// passes one live counter plus a zeroed twin so the alias's "always take
/// the alch arm when >0" behaviour is reproduced verbatim.
///
/// `styles` is the dungeon's `dungeonGenerationStyles` quad; the wall-keyed
/// substitution inside [`actually_generate_furniture`] is the dual
/// style-substitution placement.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ground_furniture_dual(
    world: &mut World,
    fp: &DungeonFootprint,
    rooms: &[super::dungeon::DungeonRoomRecord],
    halls: &[super::dungeon::DungeonHallRecord],
    styles: &[RoomStyle],
    global_feature_scalar: f64,
    feature_bounds: &[(i32, i32, i32, i32)],
    r: &mut Rng,
) {
    let has_style0 = styles.iter().any(|s| s.style == 0);
    // `DungeonCrawler.cs:389`: `Math.Max(1.0, dungeonRooms.Count / 20.0)`
    // snapped before the entrance walk — `data.globalFeatureScalar` arrives
    // pre-computed from the layout room count.
    let (mut alch, mut bewitch, mut candles) =
        dual_furniture_budgets(world.width, global_feature_scalar, has_style0);
    let max_x = world.width;
    let max_y = world.height;
    // `DungeonUtils.IsConsideredDungeonWall` reads the per-dungeon clone
    // (`GenVars.isDungeonWall`), which the dual set walk extends with every
    // quad style's brick/extra walls (`DungeonCrawler.cs:133-183`).
    let sets = DungeonTileSets::build(styles, true);
    let dungeon_walls: &[u16] = &sets.is_dungeon_wall;
    // `DungeonData.CanGenerateFeatureAt`'s generated-feature term
    // (`DungeonData.cs:145-156`): the generated `DungeonWindow` bounds arrive
    // from the caller (A06-0009); a dual world has no pit-trap tail
    // (`early_dual_features` returns no bounds under `dual`).

    for room in rooms {
        // `GetFurnitureCount(4)` — the base returns the default
        // (`DungeonRoom.cs:261-264`); every Legacy room is `generated`.
        let mut count = 4;
        let mut flag2 = room.style == 0 && (alch > 0 || bewitch > 0);
        let mut tries = 50;
        while count > 0 {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            let (px, py) = random_point_in_bounds(room.inner, max_x, max_y, r);
            if !dungeon_walls.contains(&wall_gen(world, px, py)) || active_gen(world, px, py) {
                continue;
            }
            // `:88`: `FirstSolid(ceiling: false, currentPoint, null)`, then
            // `Y--`; the placement's `wallType` is the CELL's wall.
            let (fx, mut fy) = first_solid(world, false, (px, py), None, CrackedSolidity(false));
            fy -= 1;
            let wall = wall_gen(world, fx, fy);
            let before_alch = alch;
            let before_bewitch = bewitch;
            let mut alch2 = 0;
            let mut zero = 0;
            let placed = if flag2 {
                let placed = actually_generate_furniture(
                    world, fp, feature_bounds, styles, dungeon_walls, wall, fx, fy, &mut alch, &mut bewitch, &mut candles, true,
                    false, r,
                );
                if placed {
                    true
                } else {
                    actually_generate_furniture(
                        world, fp, feature_bounds, styles, dungeon_walls, wall, fx, fy, &mut alch2, &mut zero, &mut candles,
                        false, tries > 25, r,
                    )
                }
            } else {
                let placed = actually_generate_furniture(
                    world, fp, feature_bounds, styles, dungeon_walls, wall, fx, fy, &mut alch2, &mut zero, &mut candles, false,
                    tries > 25, r,
                );
                if placed {
                    true
                } else {
                    actually_generate_furniture(
                        world, fp, feature_bounds, styles, dungeon_walls, wall, fx, fy, &mut alch2, &mut zero, &mut candles,
                        false, tries > 25, r,
                    )
                }
            };
            if (flag2 && before_alch != alch) || before_bewitch != bewitch {
                flag2 = false;
            }
            if placed {
                count -= 1;
            }
        }
    }

    for hall in halls {
        // `GetFurnitureCount(6)` — the hall default (`DungeonHall.cs:54-57`).
        let mut count = 6;
        let mut flag2 = hall.style == 0 && (alch > 0 || bewitch > 0);
        let mut tries = 50;
        // `:121-122`: the hall `Bounds` clamps the FirstSolid walk.
        let mut hall_bounds = DungeonBounds::new(max_x, max_y);
        hall_bounds.set_bounds(hall.bounds.0, hall.bounds.1, hall.bounds.2, hall.bounds.3);
        while count > 0 {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            let (px, py) = random_point_in_bounds(hall.bounds, max_x, max_y, r);
            if !dungeon_walls.contains(&wall_gen(world, px, py)) || active_gen(world, px, py) {
                continue;
            }
            // `:123`: `FirstSolid(ceiling: false, currentPoint, bounds)`.
            let (fx, mut fy) =
                first_solid(world, false, (px, py), Some(&hall_bounds), CrackedSolidity(false));
            fy -= 1;
            let wall = wall_gen(world, fx, fy);
            let before_alch = alch;
            let before_bewitch = bewitch;
            let mut alch2 = 0;
            let mut zero = 0;
            let placed = if flag2 {
                let placed = actually_generate_furniture(
                    world, fp, feature_bounds, styles, dungeon_walls, wall, fx, fy, &mut alch, &mut bewitch, &mut candles, true,
                    false, r,
                );
                if placed {
                    true
                } else {
                    actually_generate_furniture(
                        world, fp, feature_bounds, styles, dungeon_walls, wall, fx, fy, &mut alch2, &mut zero, &mut candles,
                        true, true, r,
                    )
                }
            } else {
                let placed = actually_generate_furniture(
                    world, fp, feature_bounds, styles, dungeon_walls, wall, fx, fy, &mut alch2, &mut zero, &mut candles, true,
                    false, r,
                );
                if placed {
                    true
                } else {
                    actually_generate_furniture(
                        world, fp, feature_bounds, styles, dungeon_walls, wall, fx, fy, &mut alch2, &mut zero, &mut candles,
                        true, true, r,
                    )
                }
            };
            if (flag2 && before_alch != alch) || before_bewitch != bewitch {
                flag2 = false;
            }
            if placed {
                count -= 1;
            }
        }
    }
}

// --- D-2: the Paintings pass ------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PaintingEntry {
    tile: u16,
    style: i32,
}

/// `DungeonGlobalPaintings.Paintings_RandomDungeonPainting` (`:362-424`).
fn random_dungeon_painting(r: &mut Rng) -> PaintingEntry {
    let num = r.range(0, 3);
    if num <= 1 {
        let max = 7;
        let mut style = r.range(0, max);
        if style == 6 {
            style = r.range(0, max);
        }
        let style = match style {
            0 => 12,
            1 => 13,
            2 => 14,
            3 => 15,
            4 => 18,
            5 => 19,
            6 => 23,
            other => other,
        };
        PaintingEntry { tile: 240, style }
    } else {
        // `:401-418` — num == 2 (the only remaining value of Next(3)).
        let mut style = r.range(0, 17);
        style = match style {
            14 => 15,
            15 => 16,
            16 => 30,
            other => other,
        };
        PaintingEntry { tile: 242, style }
    }
}

/// `DungeonGlobalPaintings.Paintings_RandomBonePainting` (`:426-456`).
fn random_bone_painting(r: &mut Rng) -> PaintingEntry {
    let num = r.range(0, 2);
    if num == 0 {
        let mut style = r.range(0, 2);
        style = match style {
            0 => 16,
            1 => 17,
            other => other,
        };
        PaintingEntry { tile: 240, style }
    } else {
        PaintingEntry { tile: 241, style: r.range(0, 9) }
    }
}

/// `WorldGen.RandHousePicture` (`WorldGen.cs:35709-35876`).
fn rand_house_picture(r: &mut Rng) -> PaintingEntry {
    let mut num = r.range(0, 4);
    if num >= 3 && r.range(0, 2) != 0 {
        num = r.range(0, 3);
    }
    if num <= 1 {
        let style = r.range(0, 18);
        let style = match style {
            0 => 26,
            1 => 28,
            2 => 20,
            3 => 21,
            4 => 22,
            5 => 24,
            6 => 25,
            7 => 33,
            8 => 34,
            9 => 35,
            10 => 76,
            11 => 77,
            12 => 78,
            13 => 79,
            14 => 82,
            15 => 96,
            16 => 98,
            17 => 100,
            other => other,
        };
        PaintingEntry { tile: 240, style }
    } else if num == 2 {
        let max = 9;
        let mut style = r.range(0, max);
        if style == 0 && r.range(0, 3) != 0 {
            style = r.range(0, max);
        }
        let style = match style {
            0 => 0,
            1 => 3,
            2 => 5,
            3 => 6,
            4 => 14,
            5 => {
                let q = r.range(0, 4);
                match q {
                    0 => 15,
                    1 => 16,
                    2 => 17,
                    _ => 18,
                }
            }
            6 => 19,
            7 => 20,
            8 => 21,
            other => other,
        };
        PaintingEntry { tile: 245, style }
    } else {
        let style = r.range(0, 8);
        let style = match style {
            0 => 1,
            1 => 30,
            2 => 31,
            3 => 32,
            4 => 33,
            5 => 34,
            6 => 35,
            7 => 36,
            other => other,
        };
        PaintingEntry { tile: 246, style }
    }
}

/// `WorldGen.RandHousePictureDesert` (`WorldGen.cs:35659-35707`).
fn rand_house_picture_desert(r: &mut Rng) -> PaintingEntry {
    let num = r.range(0, 4);
    if num <= 1 {
        let style = r.range(0, 6);
        let style = match style {
            0 => 63,
            1 => 64,
            2 => 65,
            3 => 66,
            4 => 67,
            5 => 68,
            other => other,
        };
        PaintingEntry { tile: 240, style }
    } else if num == 2 {
        PaintingEntry { tile: 245, style: 7 + r.range(0, 2) }
    } else {
        PaintingEntry { tile: 242, style: 37 + r.range(0, 6) }
    }
}

/// `WorldGen.nearPicture` (`WorldGen.cs:35063-35076`) — bounds-guarded.
fn near_picture(world: &World, x: i32, y: i32) -> bool {
    for i in (x - 4)..=(x + 3) {
        for j in (y - 3)..=(y + 2) {
            if active_gen(world, i, j) {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.nearPicture2` (`WorldGen.cs:35078-35107`).
fn near_picture2(world: &World, x: i32, y: i32) -> bool {
    let wall = wall_gen(world, x, y);
    let (dx, dy) = if wall != 7 && wall != 8 && wall != 9 {
        (8, 5)
    } else {
        (15, 10)
    };
    for i in (x - dx)..=(x + dx) {
        for j in (y - dy)..=(y + dy) {
            if world
                .tile(i, j)
                .is_some_and(|t| t.active() && matches!(t.kind, 240 | 241 | 242))
            {
                return true;
            }
        }
    }
    false
}

/// `DungeonData.CanGenerateFeatureAt`'s generated-room and generated-feature
/// terms for the paintings pass (`DungeonData.cs:145-164`).
///
/// - `rooms`: each generated room's `OuterBounds` refuses a cell when
///   `DungeonRoom.CanGenerateFeatureAt(data, this, x, y)` returns false
///   (`Rooms/DungeonRoom.cs:40-51`): every `BiomeRuggedDungeonRoom` refuses
///   `DungeonGlobalPaintings` (`BiomeRuggedDungeonRoom.cs:45-52`), selected
///   from `StyleData.BiomeRoomType` (`DualDungeonLayoutProvider.cs:519`,
///   `DungeonGenerationStyles.cs`: Snow 2, Desert 3, Corruption 4, Crimson 5,
///   Hallow 6, GlowingMushroom 7, Jungle 8, Beehive 9, Shimmer 11, Spider 12,
///   LivingWood 13, LivingMahogany 14), and the Beehive style-9 `StyleData`
///   override also refuses it (`DungeonGenerationStyles.cs:41-51`). The base,
///   Cavern 1, Temple 10, Crystal 15 and legacy 0 styles allow Paintings
///   (`:13-20/:53-63/:65-104/:395-431/:683-718`).
/// - `blocking_feature_bounds`: generated `DungeonDropTrap`/`DungeonWindow`
///   `Bounds` — both return false for `DungeonGlobalPaintings`
///   (`DungeonDropTrap.cs:28-31`, `DungeonWindow.cs:11-18`). A generated
///   `DungeonPitTrap` returns TRUE for Paintings (`DungeonPitTrap.cs:33-40`),
///   so the bookshelf pass's pit `feature_bounds` must NOT be passed here.
pub(crate) struct PaintingsGate<'a> {
    pub rooms: &'a [DungeonRoomRecord],
    pub blocking_feature_bounds: &'a [(i32, i32, i32, i32)],
}

/// `DungeonRoom.CanGenerateFeatureAt(data, Paintings, x, y)`
/// (`Rooms/DungeonRoom.cs:40-51` -> `settings.StyleData.CanGenerateFeatureAt`):
/// only cells inside the room's `OuterBounds` are tested. A
/// `BiomeRuggedDungeonRoom` (`style_is_biome_rugged`: styles 2..=9, 11..=14)
/// refuses `DungeonGlobalPaintings` (`BiomeRuggedDungeonRoom.cs:45-52`), and
/// the Beehive style-9 `StyleData` override refuses it too
/// (`DungeonGenerationStyles.cs:41-51`); the base, Cavern 1, Temple 10,
/// Crystal 15 and legacy 0 styles allow it (`:13-20/:53-63/:65-104/:395-431`).
fn room_refuses_paintings(room: &DungeonRoomRecord, x: i32, y: i32) -> bool {
    let (left, top, right, bottom) = room.outer;
    if x < left || x >= right || y < top || y >= bottom {
        return false;
    }
    room.style == 9 || super::dungeon_features::style_is_biome_rugged(room.style)
}

/// `DungeonData.CanGenerateFeatureInArea(feature, x, y, fluff)`
/// (`DungeonData.cs:92-122`): the `fluff` box is built by `DungeonBounds`
/// and its corners are CLAMPED to `[10, max - 10]` (`DungeonBounds.cs:53-99`)
/// before the inclusive `Hitbox.Left..=Right` / `Top..=Bottom` walk, and every
/// cell goes through `CanGenerateFeatureAt` — the port's `can_generate_at`
/// plus the `dungeonEntrance` term for `feature`, the generated-feature
/// bounds and the generated-room term (`DungeonData.cs:145-164`).
#[allow(clippy::too_many_arguments)]
fn can_generate_in_area(
    world: &World,
    fp: &DungeonFootprint,
    x: i32,
    y: i32,
    fluff: i32,
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    gate: &PaintingsGate<'_>,
) -> bool {
    // `DungeonBounds.SetBounds` clamps each edge to `[10, max - 10]`
    // (`DungeonBounds.cs:53-99`) and `CalculateHitbox` bumps a collapsed
    // `Right`/`Bottom` by one (`:326-338`); the scan is inclusive on both
    // edges (`DungeonData.cs:111-113`).
    let mut bounds = DungeonBounds::new(world.width, world.height);
    bounds.set_bounds(x - fluff, y - fluff, x + fluff, y + fluff);
    let hb = bounds.hitbox();
    for i in hb.left()..=hb.right() {
        for j in hb.top()..=hb.bottom() {
            if !fp.can_generate_at_feature(
                world,
                i,
                j,
                FeatureKind::Paintings,
                entrance,
                entrance_type,
            ) {
                return false;
            }
            // `DungeonData.cs:145-156` — the generated-feature loop: a cell
            // inside a generated `DungeonDropTrap`/`DungeonWindow` bounds is
            // refused (`DungeonDropTrap.cs:28-31`, `DungeonWindow.cs:11-18`).
            if in_feature_bounds(gate.blocking_feature_bounds, i, j) {
                return false;
            }
            // `DungeonData.cs:157-164` — the generated-room loop.
            if gate
                .rooms
                .iter()
                .any(|room| room_refuses_paintings(room, i, j))
            {
                return false;
            }
        }
    }
    true
}

/// `DungeonGlobalPaintings.Paintings_GetPaintingEntry` (`:332-360`).
fn get_painting_entry(
    styles: &[RoomStyle],
    current_wall: u16,
    wall0: u16,
    r: &mut Rng,
) -> PaintingEntry {
    let style = style_for_wall(styles, current_wall)
        .map(|idx| style_at(styles, idx).style)
        .unwrap_or(0);
    match style {
        3 => rand_house_picture_desert(r),
        4 | 5 => random_bone_painting(r),
        // `ItemID.Sets.DerivedPlacementDetails[5230]` (Lizard King):
        // tile 240, placeStyle 88.
        10 => PaintingEntry { tile: 240, style: 88 },
        0 => {
            if current_wall != wall0 {
                random_bone_painting(r)
            } else {
                random_dungeon_painting(r)
            }
        }
        _ => rand_house_picture(r),
    }
}

/// `DungeonGlobalPaintings.Paintings_PlacePainting` (`:323-330`): `PlaceTile`
/// with the painting's tile type/style, then the lihzahrd wall-87 counter.
fn place_painting(
    world: &mut World,
    x: i32,
    y: i32,
    entry: PaintingEntry,
    lihzahrd_placed: &mut i32,
) {
    mark_important(world, entry.tile);
    match entry.tile {
        240 => place_3x3_wall(world, x, y, 240, entry.style),
        241 => place_4x3_wall(world, x, y, 241, entry.style),
        242 => place_6x4_wall(world, x, y, 242, entry.style),
        245 => place_2x3_wall(world, x, y, 245, entry.style),
        246 => place_3x2_wall(world, x, y, 246, entry.style),
        _ => {}
    }
    if wall_gen(world, x, y) == 87 {
        *lihzahrd_placed += 1;
    }
}

/// `DungeonGlobalPaintings.Paintings` (`DungeonGlobalPaintings.cs:28-321`).
/// `bounds` is the `DungeonCrawler.cs:514`-inflated `dungeonBounds` (the
/// port's `fp_light`); `wall0` is `data.wallVariants[0]`.
/// `entrance`/`entrance_type` feed the
/// `CanGenerateFeatureAt` entrance veto (Dome/Tower refuse paintings inside
/// their bounds); `global_feature_scalar` is `DungeonData.globalFeatureScalar`
/// (1.0 for a legacy dungeon, `max(1, rooms/20)` under DualDungeon —
/// `DungeonCrawler.cs:383/:389`).
///
/// The live caller (`dungeon.rs`) uses [`paintings_scoped`] with
/// `rooms: &rooms`; this 8-argument wrapper keeps the empty [`PaintingsGate`]
/// for the tests.
pub(crate) fn paintings(
    world: &mut World,
    fp: &DungeonFootprint,
    styles: &[RoomStyle],
    wall0: u16,
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    global_feature_scalar: f64,
    r: &mut Rng,
) {
    paintings_scoped(
        world,
        fp,
        styles,
        wall0,
        entrance,
        entrance_type,
        global_feature_scalar,
        &PaintingsGate {
            rooms: &[],
            blocking_feature_bounds: &[],
        },
        r,
    );
}

/// [`paintings`] with the `DungeonData.CanGenerateFeatureAt` generated-room
/// and generated-feature terms ([`PaintingsGate`], `DungeonData.cs:145-164`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paintings_scoped(
    world: &mut World,
    fp: &DungeonFootprint,
    styles: &[RoomStyle],
    wall0: u16,
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    global_feature_scalar: f64,
    gate: &PaintingsGate<'_>,
    r: &mut Rng,
) {
    // `DungeonCrawler.cs:133-183` — the per-dungeon wall set
    // (`GenVars.CurrentDungeonGenVars.isDungeonWall`): `Main.wallDungeon`
    // plus, under DualDungeon, every style/sub-style brick and extra wall.
    // `styles` is the quad on a dual world and the single style-0 wrapper on
    // a classic world (its brick wall 7/8/9 is already in `DUNGEON_WALLS`, so
    // the build equals the static list there).
    let wall_sets = [DungeonTileSets::build(styles, true)];
    // `:32-44` — the lihzahrd cap (the large-world `Next(2)` is part of the
    // ledger even on classic worlds, where the style-10 cap never fires).
    let mut lihzahrd_placed = 0;
    let lihzahrd_max = match world_size(world.width) {
        2 => 2 + r.range(0, 2),
        1 => 2,
        _ => 1,
    };
    let num = world.width as f32 / 4200f32;
    // `:45-48` — `num3 = max(1.0, globalFeatureScalar * 0.75)`, then
    // `(int)((100f * num) * num3)` (f32 `num` widened to f64).
    let num3 = ((100f32 * num) as f64 * (1.0f64).max(global_feature_scalar * 0.75)) as i32;
    let mut num4 = num3 * 3;
    let lo_x = fp.left;
    let hi_x = fp.right;
    let lo_y = world.world_surface as i32;
    let hi_y = fp.bottom;
    let mut i = 0;
    while i < num3 {
        num4 -= 1;
        if num4 <= 0 {
            break;
        }
        // `:56-68` — the two band draws + the ≤1000 wall/air rescan
        // (`DungeonUtils.IsConsideredDungeonWall`, `:59`).
        let mut num5 = r.range(lo_x, hi_x.max(lo_x));
        let mut num6 = r.range(lo_y, hi_y.max(lo_y));
        let mut num7 = 1000;
        while !is_considered_dungeon_wall(&wall_sets, 0, wall_gen(world, num5, num6), false)
            || active_gen(world, num5, num6)
        {
            num7 -= 1;
            if num7 <= 0 {
                break;
            }
            num5 = r.range(lo_x, hi_x.max(lo_x));
            num6 = r.range(lo_y, hi_y.max(lo_y));
        }
        // `:69-77` — the style-10 cap (`i--; continue` = no net increment).
        let mut capped = false;
        if in_world_gen(world, num5, num6, 5) {
            if let Some(idx) = style_for_wall(styles, wall_gen(world, num5, num6)) {
                if style_at(styles, idx).style == 10 && lihzahrd_placed >= lihzahrd_max {
                    i -= 1;
                    capped = true;
                }
            }
        }
        if !capped {
            // `:78-110` — the two-pass centre search (wall + air).
            for _ in 0..2 {
                let mut num8 = num5;
                let mut num9 = num5;
                while num8 > 20
                    && !active_gen(world, num8, num6)
                    && is_considered_dungeon_wall(&wall_sets, 0, wall_gen(world, num8, num6), false)
                {
                    num8 -= 1;
                }
                num8 += 1;
                while num9 < world.width - 20
                    && !active_gen(world, num9, num6)
                    && is_considered_dungeon_wall(&wall_sets, 0, wall_gen(world, num9, num6), false)
                {
                    num9 += 1;
                }
                num5 = (num8 + (num9 - 1)) / 2;
                let mut num10 = num6;
                let mut num11 = num6;
                while num10 > 20
                    && !active_gen(world, num5, num10)
                    && is_considered_dungeon_wall(&wall_sets, 0, wall_gen(world, num5, num10), false)
                {
                    num10 -= 1;
                }
                num10 += 1;
                while num11 < world.height - 20
                    && !active_gen(world, num5, num11)
                    && is_considered_dungeon_wall(&wall_sets, 0, wall_gen(world, num5, num11), false)
                {
                    num11 += 1;
                }
                num6 = (num10 + (num11 - 1)) / 2;
            }
            // `:111-136` — the air-only centre search.
            let mut num8 = num5;
            let mut num9 = num5;
            while num8 > 20
                && !active_gen(world, num8, num6)
                && !active_gen(world, num8, num6 - 1)
                && !active_gen(world, num8, num6 + 1)
            {
                num8 -= 1;
            }
            num8 += 1;
            while num9 < world.width - 20
                && !active_gen(world, num9, num6)
                && !active_gen(world, num9, num6 - 1)
                && !active_gen(world, num9, num6 + 1)
            {
                num9 += 1;
            }
            num9 -= 1;
            let mut num10 = num6;
            let mut num11 = num6;
            while num10 > 20
                && !active_gen(world, num5, num10)
                && !active_gen(world, num5 - 1, num10)
                && !active_gen(world, num5 + 1, num10)
            {
                num10 -= 1;
            }
            num10 += 1;
            while num11 < world.height - 20
                && !active_gen(world, num5, num11)
                && !active_gen(world, num5 - 1, num11)
                && !active_gen(world, num5 + 1, num11)
            {
                num11 += 1;
            }
            num11 -= 1;
            num5 = (num8 + num9) / 2;
            num6 = (num10 + num11) / 2;
            let num12 = num9 - num8;
            let num13 = num11 - num10;
            if num12 > 7 && num13 > 5 {
                // `:141-162` — the orientation pick.
                let mut array = [true, false, false];
                if num12 > num13 * 3 && num12 > 21 {
                    array[1] = true;
                }
                if num13 > num12 * 3 && num13 > 21 {
                    array[2] = true;
                }
                let mut num14 = r.range(0, 3);
                if wall_gen(world, num5, num6) == wall0 {
                    num14 = 0;
                }
                while !array[num14 as usize] {
                    num14 = r.range(0, 3);
                }
                if near_picture2(world, num5, num6) {
                    num14 = -1;
                }
                match num14 {
                    0 => {
                        // `:165-174`
                        let entry = get_painting_entry(styles, wall_gen(world, num5, num6), wall0, r);
                        if can_generate_in_area(world, fp, num5, num6, 3, entrance, entrance_type, gate)
                            && !near_picture(world, num5, num6)
                        {
                            place_painting(world, num5, num6, entry, &mut lihzahrd_placed);
                        }
                    }
                    1 => {
                        // `:175-246`
                        let mut entry =
                            get_painting_entry(styles, wall_gen(world, num5, num6), wall0, r);
                        if can_generate_in_area(world, fp, num5, num6, 3, entrance, entrance_type, gate) {
                            if !active_gen(world, num5, num6) {
                                place_painting(world, num5, num6, entry, &mut lihzahrd_placed);
                            }
                            if !active_gen(world, num5, num6) {
                                let base_y = num6;
                                let base_x = num5;
                                let mut cy = num6;
                                for _ in 0..2 {
                                    num5 += 7;
                                    let mut up = cy;
                                    let mut down = cy;
                                    while up > 0
                                        && !active_gen(world, num5, up)
                                        && !active_gen(world, num5 - 1, up)
                                        && !active_gen(world, num5 + 1, up)
                                    {
                                        up -= 1;
                                    }
                                    up += 1;
                                    while down < world.height - 1
                                        && !active_gen(world, num5, down)
                                        && !active_gen(world, num5 - 1, down)
                                        && !active_gen(world, num5 + 1, down)
                                    {
                                        down += 1;
                                    }
                                    cy = (up + (down - 1)) / 2;
                                    if can_generate_in_area(world, fp, num5, cy, 3, entrance, entrance_type, gate) {
                                        entry = get_painting_entry(
                                            styles,
                                            wall_gen(world, num5, cy),
                                            wall0,
                                            r,
                                        );
                                        if (base_y - cy).abs() >= 4
                                            || near_picture(world, num5, cy)
                                        {
                                            break;
                                        }
                                        place_painting(
                                            world,
                                            num5,
                                            cy,
                                            entry,
                                            &mut lihzahrd_placed,
                                        );
                                    }
                                }
                                num5 = base_x;
                                cy = base_y;
                                for _ in 0..2 {
                                    num5 -= 7;
                                    let mut up = cy;
                                    let mut down = cy;
                                    while up > 0
                                        && !active_gen(world, num5, up)
                                        && !active_gen(world, num5 - 1, up)
                                        && !active_gen(world, num5 + 1, up)
                                    {
                                        up -= 1;
                                    }
                                    up += 1;
                                    while down < world.height - 1
                                        && !active_gen(world, num5, down)
                                        && !active_gen(world, num5 - 1, down)
                                        && !active_gen(world, num5 + 1, down)
                                    {
                                        down += 1;
                                    }
                                    cy = (up + (down - 1)) / 2;
                                    if can_generate_in_area(world, fp, num5, cy, 3, entrance, entrance_type, gate) {
                                        entry = get_painting_entry(
                                            styles,
                                            wall_gen(world, num5, cy),
                                            wall0,
                                            r,
                                        );
                                        if (base_y - cy).abs() >= 4
                                            || near_picture(world, num5, cy)
                                        {
                                            break;
                                        }
                                        place_painting(
                                            world,
                                            num5,
                                            cy,
                                            entry,
                                            &mut lihzahrd_placed,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    2 => {
                        // `:247-318`
                        let mut entry =
                            get_painting_entry(styles, wall_gen(world, num5, num6), wall0, r);
                        if can_generate_in_area(world, fp, num5, num6, 3, entrance, entrance_type, gate) {
                            if !active_gen(world, num5, num6) {
                                place_painting(world, num5, num6, entry, &mut lihzahrd_placed);
                            }
                            if !active_gen(world, num5, num6) {
                                let base_x = num5;
                                let base_y = num6;
                                let mut cx = num5;
                                for _ in 0..3 {
                                    num6 += 7;
                                    let mut left = cx;
                                    let mut right = cx;
                                    while left > 0
                                        && !active_gen(world, left, num6)
                                        && !active_gen(world, left, num6 - 1)
                                        && !active_gen(world, left, num6 + 1)
                                    {
                                        left -= 1;
                                    }
                                    left += 1;
                                    while right < world.width - 1
                                        && !active_gen(world, right, num6)
                                        && !active_gen(world, right, num6 - 1)
                                        && !active_gen(world, right, num6 + 1)
                                    {
                                        right += 1;
                                    }
                                    cx = (left + (right - 1)) / 2;
                                    if can_generate_in_area(world, fp, cx, num6, 3, entrance, entrance_type, gate) {
                                        entry = get_painting_entry(
                                            styles,
                                            wall_gen(world, cx, num6),
                                            wall0,
                                            r,
                                        );
                                        if (base_x - cx).abs() >= 4
                                            || near_picture(world, cx, num6)
                                        {
                                            break;
                                        }
                                        place_painting(
                                            world,
                                            cx,
                                            num6,
                                            entry,
                                            &mut lihzahrd_placed,
                                        );
                                    }
                                }
                                cx = base_x;
                                num6 = base_y;
                                for _ in 0..3 {
                                    num6 -= 7;
                                    let mut left = cx;
                                    let mut right = cx;
                                    while left > 0
                                        && !active_gen(world, left, num6)
                                        && !active_gen(world, left, num6 - 1)
                                        && !active_gen(world, left, num6 + 1)
                                    {
                                        left -= 1;
                                    }
                                    left += 1;
                                    while right < world.width - 1
                                        && !active_gen(world, right, num6)
                                        && !active_gen(world, right, num6 - 1)
                                        && !active_gen(world, right, num6 + 1)
                                    {
                                        right += 1;
                                    }
                                    cx = (left + (right - 1)) / 2;
                                    if can_generate_in_area(world, fp, cx, num6, 3, entrance, entrance_type, gate) {
                                        entry = get_painting_entry(
                                            styles,
                                            wall_gen(world, cx, num6),
                                            wall0,
                                            r,
                                        );
                                        if (base_x - cx).abs() >= 4
                                            || near_picture(world, cx, num6)
                                        {
                                            break;
                                        }
                                        place_painting(
                                            world,
                                            cx,
                                            num6,
                                            entry,
                                            &mut lihzahrd_placed,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dual set clones OR in every style + sub-style row
    /// (`DungeonCrawler.cs:139-183`); the classic build keeps the statics.
    #[test]
    fn w4_f24_dual_set_clones_are_verbatim() {
        let quad0 = vec![
            CAVERN,
            CORRUPTION,
            JUNGLE,
            current_dungeon_style(41, 481, 7, 91, 96, 8),
        ];
        let classic = DungeonTileSets::build(&quad0, false);
        assert_eq!(classic.is_dungeon_tile, vec![41, 43, 44, 677, 678, 679]);
        assert_eq!(classic.is_cracked_brick, vec![481, 482, 483]);
        // `WallID.Sets.Glass` (`WallID.cs:46`) by hand — NOT a copy of the
        // `WALL_GLASS` constant `build` seeds from (the old check compared
        // the same const to itself).
        assert_eq!(
            classic.is_dungeon_wall_glass,
            vec![21, 88, 89, 90, 91, 92, 241, 93, 243, 242]
        );
        let dual = DungeonTileSets::build(&quad0, true);
        // Cavern's sub-styles ride the walk: Shimmer 667/322, Spider
        // 156/62, LivingWood 191/244 (+ cracked 192).
        for t in [38, 667, 156, 191, 25, 59, 60, 41] {
            assert!(dual.is_dungeon_tile.contains(&t), "tile {t}");
        }
        assert!(dual.is_cracked_brick.contains(&192)); // LivingWood
        assert!(dual.is_cracked_brick.contains(&112)); // Corruption
        // Jungle's extras walls + Beehive/LivingMahogany rows.
        for w in [349, 322, 62, 244, 3, 188, 64, 204, 15, 86, 7] {
            assert!(dual.is_dungeon_wall.contains(&w), "wall {w}");
        }
        // Window glass: Cavern 21/4, Shimmer 93/149, Jungle 91/42,
        // Beehive 89/172, Corruption 88/41, current 91/96.
        for w in [21, 4, 93, 149, 91, 42, 89, 172, 88, 41, 96] {
            assert!(dual.is_dungeon_wall_glass.contains(&w), "glass {w}");
        }
        // Edge walls: Cavern 5, Spider 36, LivingWood 196, Corruption 33,
        // Jungle 24, Beehive 151, current 8.
        for w in [5, 36, 196, 33, 24, 151, 8] {
            assert!(dual.is_dungeon_wall_edge.contains(&w), "edge {w}");
        }
        // Pit traps: the cracked triple + 112 (Corruption) + 123 rows.
        assert!(dual.is_pit_trap_tile.contains(&112));
        assert!(dual.is_pit_trap_tile.contains(&481));
    }

    /// The IsConsidered* family's Main-static arms and allDungeons walks
    /// (`DungeonUtils.cs:1851-1999`).
    #[test]
    fn w4_f24_is_considered_family_matches_the_statics() {
        let quad1 = vec![SNOW, DESERT, HALLOW, TEMPLE];
        let sets = vec![
            DungeonTileSets::build(&[CAVERN], true),
            DungeonTileSets::build(&quad1, true),
        ];
        // The Main.tileDungeon arm ALONE: an empty set (no style rows, no
        // cloned statics) still admits 677 but refuses a style-derived id
        // (`DungeonUtils.cs:1853`), so the arm is exercised rather than
        // masked by `build`'s MAIN_TILE_DUNGEON seed (`DungeonCrawler.cs:133`).
        let empty = vec![DungeonTileSets {
            is_dungeon_tile: vec![],
            is_cracked_brick: vec![],
            is_pit_trap_tile: vec![],
            is_dungeon_wall: vec![],
            is_dungeon_wall_edge: vec![],
            is_dungeon_wall_glass: vec![],
        }];
        assert!(is_considered_dungeon_tile(&empty, 0, 677, false));
        assert!(!is_considered_dungeon_tile(&empty, 0, 161, false)); // Snow: set-only
        assert!(!is_considered_dungeon_tile(&sets, 0, 0, false)); // the >0 guard
        // Snow's 161 is only in dungeon 1's sets.
        assert!(!is_considered_dungeon_tile(&sets, 0, 161, false));
        assert!(is_considered_dungeon_tile(&sets, 1, 161, false));
        assert!(is_considered_dungeon_tile(&sets, 0, 161, true));
        // Cracked: no Main arm — 481 only via the cloned sets.
        assert!(is_considered_cracked_dungeon_tile(&sets, 0, 481, false));
        assert!(is_considered_cracked_dungeon_tile(&sets, 0, 224, true)); // Snow
        assert!(!is_considered_cracked_dungeon_tile(&sets, 0, 224, false));
        // Wall glass: Cavern's Shimmer sub-style adds 93/149; 149 is NOT in
        // the static WallID.Sets.Glass (`WallID.cs:46`), so it is reachable
        // only through the sub-style clone (`DungeonCrawler.cs:166-167`).
        assert!(is_considered_dungeon_wall_glass(&sets, 0, 149, false));
        // Any-wall union: edge 31 (Snow) is not isDungeonWall but IS any.
        assert!(!is_considered_dungeon_wall(&sets, 1, 31, false));
        assert!(is_considered_any_dungeon_wall(&sets, 1, 31, false));
        // Main.wallDungeon arm alone: 94 passes every wall predicate on the
        // EMPTY set while the style-only wall 349 does not (`:1938/:1961`).
        assert!(is_considered_dungeon_wall(&empty, 0, 94, false));
        assert!(is_considered_dungeon_wall_edge(&empty, 0, 94, false));
        assert!(!is_considered_dungeon_wall(&empty, 0, 349, false));
        assert!(!is_considered_any_dungeon_wall(&empty, 0, 349, false));
    }

    /// The cracked-chance roll: the 0.0 pins draw NOTHING; the default
    /// 0.166 and the dual 1.0 draw one NextDouble each
    /// (`LegacyDungeonHall.cs:209-211`, `DungeonHallSettings.cs:15`).
    #[test]
    fn w4_f24_cracked_chance_roll_pins_and_stream() {
        let mut a = HallSeed::new(7);
        let mut b = HallSeed::new(7);
        assert!(!roll_cracked_brick(&mut a, 0.0));
        // The 0.0 pin advanced no stream: the next draw matches untouched.
        assert_eq!(a.next(1000), b.next(1000));
        // chance 1.0 always cracks (NextDouble <= 1.0), one draw.
        let mut c = HallSeed::new(7);
        assert!(roll_cracked_brick(&mut c, 1.0));
        // …and it spent exactly ONE stream step: a fresh seed advanced once
        // sees the same position (a gate that skipped the draw would leave
        // c ahead; a two-draw arm would leave it behind).
        let mut c_twin = HallSeed::new(7);
        c_twin.next(1000);
        assert_eq!(
            c.next(1000),
            c_twin.next(1000),
            "the 1.0 chance spends exactly one NextDouble"
        );
        // The default-chance arm: value AND one-draw contract against an
        // oracle that spends the same `NextDouble`.
        let mut d = HallSeed::new(7);
        let got = roll_cracked_brick(&mut d, CRACKED_BRICK_CHANCE);
        let mut d_oracle = HallSeed::new(7);
        assert_eq!(got, d_oracle.next_double() <= CRACKED_BRICK_CHANCE);
        assert_eq!(
            d.next(1000),
            d_oracle.next(1000),
            "the 0.166 default spends exactly one NextDouble"
        );
        // (The old `assert_eq!(CRACKED_BRICK_CHANCE, 0.166)` compared the
        // constant to its own literal — it could never fail. The value is
        // pinned by the caller draw ledger above instead.)
        // Determinism: same seed, same roll sequence.
        let roll_seq = || {
            let mut r = HallSeed::new(99);
            (0..8).map(|_| roll_cracked_brick(&mut r, CRACKED_BRICK_CHANCE)).collect::<Vec<_>>()
        };
        assert_eq!(roll_seq(), roll_seq());
    }

    /// The solidity override flips only the cracked triple
    /// (`WorldGen.cs:11048-11053`).
    #[test]
    fn w4_f24_cracked_solidity_flips_only_the_triple() {
        let off = CrackedSolidity(false);
        let on = CrackedSolidity(true);
        for t in [481u16, 482, 483] {
            assert!(!off.solid_kind(t));
            assert!(on.solid_kind(t));
        }
        // Non-cracked kinds read the static table either way.
        assert_eq!(off.solid_kind(1), on.solid_kind(1));
        assert!(on.solid_kind(1)); // dirt is solid
        // (Platforms ARE in TILE_SOLID — Main.cs:7893 sets tileSolid[19];
        // a bottle is not.)
        assert!(!on.solid_kind(13));
    }

    /// FirstSolid walks to the floor/ceiling within the budget and bounds
    /// (`DungeonUtils.cs:532-561`).
    #[test]
    fn w4_f24_first_solid_walks_to_the_floor() {
        let mut w = World::new("first-solid".into(), 200, 200);
        // A dirt floor at y=100 under an empty column.
        for x in 0..200 {
            if let Some(t) = w.tile_mut(x, 100) {
                t.kind = 1;
                t.flags |= FLAG_ACTIVE;
            }
        }
        let got = first_solid(&w, false, (50, 90), None, CrackedSolidity(true));
        assert_eq!(got, (50, 100));
        // Ceiling walk finds the same slab from below… no — from above:
        let got = first_solid(&w, true, (50, 110), None, CrackedSolidity(true));
        assert_eq!(got, (50, 100));
        // A cracked-brick floor with solidity OFF is walked through — and the
        // walk then runs to the world margin, which is its exact terminal
        // point (the old `!= 100` also passed for a walk that never moved).
        if let Some(t) = w.tile_mut(60, 100) {
            t.kind = 481;
        }
        let got = first_solid(&w, false, (60, 90), None, CrackedSolidity(false));
        assert_eq!(got, (60, 190)); // walked past the non-solid cracked brick
        let got = first_solid(&w, false, (60, 90), None, CrackedSolidity(true));
        assert_eq!(got, (60, 100));
        // A supplied DungeonBounds stops the walk (`DungeonUtils.cs:532-561`:
        // `bounds == null || bounds.Contains(currentPoint)`).
        let mut b = DungeonBounds::new(200, 200);
        b.set_bounds(40, 80, 80, 95); // bottom is exclusive: 95 is outside
        let bounded = first_solid(&w, false, (50, 90), Some(&b), CrackedSolidity(true));
        assert_eq!(bounded, (50, 95), "the walk breaks at the bounds edge");
        assert!(!b.contains(50, 95) && b.contains(50, 94));
    }

    /// The shelf-style rolls are three distinct Next(9,13) picks
    /// (`DungeonCrawler.cs:260-271`); a == b replay.
    #[test]
    fn w4_f24_shelf_styles_are_distinct_and_deterministic() {
        let roll = || {
            let mut r = HallSeed::new(7);
            roll_shelf_styles(&mut r)
        };
        let a = roll();
        assert_eq!(a, roll());
        assert!(a.iter().all(|&s| (9..13).contains(&s)));
        assert_ne!(a[0], a[1]);
        assert_ne!(a[2], a[0]);
        assert_ne!(a[2], a[1]);
        // The draw ledger (`DungeonCrawler.cs:260-271`): slot 0 is the seed's
        // FIRST `Next(9, 13)`; slot 1 the second (re-rolled while equal);
        // slot 2 the third (re-rolled while equal to either). An oracle
        // replay of exactly that order pins the starting position, the order
        // and the draw count — a roll moved off the front of the stream, or a
        // dedupe loop that drew in a different order, diverges.
        let mut oracle = HallSeed::new(7);
        let mut expected = [0i32; 3];
        expected[0] = oracle.range_i(9, 13);
        expected[1] = oracle.range_i(9, 13);
        while expected[1] == expected[0] {
            expected[1] = oracle.range_i(9, 13);
        }
        expected[2] = oracle.range_i(9, 13);
        while expected[2] == expected[0] || expected[2] == expected[1] {
            expected[2] = oracle.range_i(9, 13);
        }
        assert_eq!(a, expected, "the three Next(9,13) draws + dedupe re-rolls");
        let mut after = HallSeed::new(7);
        roll_shelf_styles(&mut after);
        assert_eq!(
            after.next(1000),
            oracle.next(1000),
            "the roll spends the oracle's draw count"
        );
    }

    /// GetPlatformStyle: the empty style-0 list draws nothing and returns
    /// −1; a non-empty list draws one Next(len) and maps the item's
    /// placeStyle (`DungeonGenerationStyleData.cs:150-158`).
    #[test]
    fn w4_f24_platform_style_maps_the_item_rows() {
        let style0 = current_dungeon_style(41, 481, 7, 91, 96, 8);
        let mut a = HallSeed::new(7);
        let mut b = HallSeed::new(7);
        assert_eq!(get_platform_style(&style0, &mut a), -1);
        assert_eq!(a.range_i(0, 1000), b.range_i(0, 1000)); // no draw consumed
        // A non-empty list spends exactly one Next(len) (pinned on the
        // stream, not only the mapped style).
        let mut p = HallSeed::new(3);
        let mut q = HallSeed::new(3);
        let ps = get_platform_style(&CAVERN, &mut p);
        let _ = q.range_i(0, CAVERN.platform_items.len() as i32);
        assert_eq!(p.range_i(0, 1000), q.range_i(0, 1000), "one Next(len)");
        assert!(ps == 0 || ps == 43, "got {ps}");
        // Cavern's [94, 4416] → styles {0, 43}.
        let mut r = HallSeed::new(3);
        for _ in 0..16 {
            let s = get_platform_style(&CAVERN, &mut r);
            assert!(s == 0 || s == 43, "got {s}");
        }
        // LivingWood's [2629] → 23 always; Hallow's [633, 3903] → {3, 30}.
        assert_eq!(get_platform_style(&LIVING_WOOD, &mut r), 23);
        let s = get_platform_style(&HALLOW, &mut r);
        assert!(s == 3 || s == 30);
    }

    /// GetStyleForWall: the style-0 Main.wallDungeon arm, the extras walk
    /// and the sub-style descent (`DungeonGenerationStyles.cs:745-771`).
    #[test]
    fn w4_f24_style_for_wall_resolves_subs() {
        let quad0 = vec![
            CAVERN,
            CORRUPTION,
            JUNGLE,
            current_dungeon_style(41, 481, 7, 91, 96, 8),
        ];
        // The style-0 arm catches every Main.wallDungeon wall.
        let idx = style_for_wall(&quad0, 94).unwrap();
        assert_eq!(style_at(&quad0, idx).style, 0);
        // Cavern's own wall.
        let idx = style_for_wall(&quad0, 349).unwrap();
        assert_eq!(style_at(&quad0, idx).style, 1);
        // Shimmer's 322 resolves through Cavern's SubStyles.
        let idx = style_for_wall(&quad0, 322).unwrap();
        let s = style_at(&quad0, idx);
        assert_eq!(s.style, 11);
        assert_eq!(s.bookshelf_min_max, None);
        // LivingWood's 244 → the (3,7) bookshelf override.
        let idx = style_for_wall(&quad0, 244).unwrap();
        let s = style_at(&quad0, idx);
        assert_eq!(s.style, 13);
        assert_eq!(s.bookshelf_min_max, Some((3, 7)));
        // Corruption's extra wall 188.
        let idx = style_for_wall(&quad0, 188).unwrap();
        assert_eq!(style_at(&quad0, idx).style, 4);
        // An unknown wall resolves to nothing.
        assert!(style_for_wall(&quad0, 1).is_none());
    }

    /// A C#-valid 3x2 table (kind 14, style 0) anchored at `(x, y)`:
    /// `WorldGen.Place3x2` writes `frameX = (col - x) * 18`,
    /// `frameY = (row - y) * 18` for the six cells, and `Check3x2`
    /// (`WorldGen.cs:49692-49725`) demands exactly those frames plus a
    /// `SolidTileAllowBottomSlope` under each column. That gate matters here
    /// because every `WorldGen.PlaceTile` call for the 1x1 dungeon objects
    /// ends in `SquareTileFrame(i, j)` (`WorldGen.cs:60571-60583`): a LONE
    /// `14` cell is judged broken by `Check3x2` and killed together with the
    /// whole 3-column region (`:49908-49923`), after which
    /// `CheckOnTable1x1` (`:43968-43982`) kills the object that sat on it.
    fn valid_table(w: &mut World, x: i32, y: i32) {
        for (col, row) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)] {
            if let Some(t) = w.tile_mut(x + col, y + row) {
                t.kind = 14;
                t.flags |= FLAG_ACTIVE;
                t.frame_x = (col * 18) as i16;
                t.frame_y = (row * 18) as i16;
            }
        }
        // Stone (kind 1, `Main.tileSolid[1]`) under the table's two rows.
        for col in 0..3 {
            if let Some(t) = w.tile_mut(x + col, y + 2) {
                t.kind = 1;
                t.flags |= FLAG_ACTIVE;
            }
        }
    }

    /// The waterbolt book's `Main.tile[placeY, placeY]` quirk is kept 1:1
    /// (`DungeonUtils.cs:420-428`, quirk `:424-427`): the frameX write needs the (y,y) cell to
    /// hold type 50, not the (x,y) cell. The placement itself is
    /// `PlaceOnTable1x1` (`WorldGen.cs:45811-45814`), whose type-50 tail
    /// spends ONE pass-stream `Next(5)` and writes `frameX = 18 * draw` —
    /// the 90 arm then overwrites it.
    #[test]
    fn w4_f24_waterbolt_book_keeps_the_yy_quirk() {
        let mut w = World::new("book-quirk".into(), 200, 400);
        w.world_surface = 50.0;
        w.rock_layer = 150.0; // midpoint 100 — place below it
        // The quirk cell (120, 120) needs a book AT (120,120). The book
        // sites need a real shelf (table 14): `WorldGen.PlaceTile`'s type-50
        // arm routes through `PlaceOnTable1x1`, which needs a table below
        // (plain stone refuses) — and its trailing `SquareTileFrame`
        // survives only a full 3x2 table ([`valid_table`]).
        valid_table(&mut w, 29, 121); // the (30, 120) book
        valid_table(&mut w, 39, 121); // the (40, 120) book
        valid_table(&mut w, 49, 91); // the (50, 90) book
        // Pre-place a book at the quirk cell (120, 120).
        if let Some(t) = w.tile_mut(120, 120) {
            t.kind = 50;
            t.flags |= FLAG_ACTIVE;
        }
        let mut r1 = Rng::from_seed(11);
        generate_dungeon_book_waterbolt(&mut w, &mut r1, 30, 120, true);
        let t = w.tile(30, 120).copied().unwrap();
        assert_eq!(t.kind, 50);
        assert_eq!(t.frame_x, 90); // the quirk cell held a book
        // The type-50 tail spent exactly one pass draw:
        // `18 * genRand.Next(5)` (`WorldGen.cs:45813`).
        let mut twin = Rng::from_seed(11);
        twin.range(0, 5);
        assert_eq!(r1.next_max(1000), twin.next_max(1000), "one Next(5) per book");
        // Without the quirk-cell book, no frameX 90 — and the frameX is
        // PlaceOnTable1x1's `18 * genRand.Next(5)` binding, not 0.
        if let Some(t) = w.tile_mut(120, 120) {
            t.kind = 1;
        }
        let mut probe = Rng::from_seed(13);
        let expected_fx = (18 * probe.range(0, 5)) as i16;
        let mut r2 = Rng::from_seed(13);
        generate_dungeon_book_waterbolt(&mut w, &mut r2, 40, 120, true);
        let t = w.tile(40, 120).copied().unwrap();
        assert_eq!(t.kind, 50);
        assert_eq!(t.frame_x, expected_fx, "the PlaceOnTable1x1 type-50 binding");
        assert_ne!(t.frame_x, 90);
        // Above the depth midpoint (y=90 < 100): even with the (y,y) quirk
        // cell holding a book, the 90 arm must not fire. The book still
        // places (a table sits under it) and keeps `PlaceOnTable1x1`'s
        // `18 * Next(5)` binding — that is what discriminates the depth
        // gate (`DungeonUtils.cs:420-428`).
        if let Some(t) = w.tile_mut(90, 90) {
            t.kind = 50; // the (placeY, placeY) quirk cell
            t.flags |= FLAG_ACTIVE;
        }
        let mut probe3 = Rng::from_seed(17);
        let expected_fx3 = (18 * probe3.range(0, 5)) as i16;
        let mut r3 = Rng::from_seed(17);
        generate_dungeon_book_waterbolt(&mut w, &mut r3, 50, 90, true);
        let t = w.tile(50, 90).copied().unwrap();
        assert_eq!(t.kind, 50, "the book placed through the table anchor");
        assert_eq!(t.frame_x, expected_fx3, "the depth gate refused the 90 arm");
        assert_ne!(t.frame_x, 90);
    }

    /// The potion bottle's frameX pick is 18/36 on a Next(2)
    /// (`DungeonUtils.cs:392-406`); a == b replay.
    #[test]
    fn w4_f24_potion_bottle_frame_pick() {
        let run = || {
            let mut w = World::new("bottle".into(), 200, 200);
            // A C#-valid 3x2 table under each bottle: `PlaceTile(13)` runs
            // `PlaceOnTable1x1` + `SquareTileFrame` (`WorldGen.cs:60571-
            // 60583`), and `Check3x2` (`:49692-49725`) needs the full 3x2
            // frames plus a solid floor per column — the `SquareTileFrame`
            // that follows the place tears a LONE `14` cell (and the bottle
            // on it) down ([`valid_table`]).
            for x in [29, 39, 49] {
                valid_table(&mut w, x, 101);
            }
            let mut r = Rng::from_seed(11);
            for x in [30, 40, 50] {
                generate_dungeon_potion_bottle(&mut w, &mut r, x, 100);
            }
            [30, 40, 50].map(|x| {
                let t = w.tile(x, 100).copied().unwrap();
                (t.kind, t.frame_x)
            })
        };
        let a = run();
        assert_eq!(a, run());
        // Non-vacuity: the table floor really admits every bottle (the old
        // dirt fixture refused the anchor and the frameX loop never ran).
        assert!(a.iter().all(|(kind, _)| *kind == 13), "{a:?}");
        for (kind, fx) in a {
            if kind == 13 {
                assert!(fx == 18 || fx == 36, "frameX {fx}");
            }
        }
    }

    /// PlacePot keeps the remix centre veto and the halfBrick clear
    /// (`WorldGen.cs:54608-54656`; veto `:54611-54614`, clear `:54650`) — the two arms the spider_gem_moss
    /// twin misses.
    #[test]
    fn w4_f24_place_pot_remix_veto_and_halfbrick_clear() {
        let mut w = World::new("pot".into(), 200, 400);
        // Floor at y=300 (inside the remix band: y > 400-220 = 180).
        for x in 0..200 {
            if let Some(t) = w.tile_mut(x, 300) {
                t.kind = 1;
                t.flags |= FLAG_ACTIVE;
            }
        }
        let mut r = Rng::from_seed(5);
        // x=100 is the world centre (0.48*200=96 < 100 < 104) — vetoed.
        assert!(!place_pot(&mut w, &mut r, 100, 299, 28, 10, true));
        assert!(!w.tile(100, 299).unwrap().active());
        // The same spot passes with remix off.
        assert!(place_pot(&mut w, &mut r, 100, 299, 28, 10, false));
        let t = w.tile(100, 299).copied().unwrap();
        assert!(t.active() && t.kind == 28);
        assert!(!t.half_brick());
        assert_eq!(t.frame_y, (18 + 10 * 36) as i16); // bottom row, style 10
        // Outside the centre band the remix flag does not veto.
        assert!(place_pot(&mut w, &mut r, 20, 299, 28, 11, true));
        // PlacePot's Next(3) variant draw (`WorldGen.cs:54639`) reaches
        // frameX; a twin that spends the same draw sees the same stream.
        let mut pa = Rng::from_seed(31);
        let mut pb = Rng::from_seed(31);
        assert!(place_pot(&mut w, &mut pa, 30, 299, 28, 10, false));
        let variant = pb.range(0, 3) * 36;
        let t = w.tile(30, 299).copied().unwrap();
        assert_eq!(t.frame_x, variant as i16); // k = 0: frameX = 0*18 + num
        assert_eq!(pa.next_max(1000), pb.next_max(1000), "one Next(3) per pot");
    }

    /// The Bookshelves pass places shelf runs against a dungeon-brick
    /// wall column and stays deterministic (`DungeonGlobalBookshelves.cs:
    /// 23-207`). Whole-pass a == b replay on a hand-built room.
    #[test]
    fn w4_f24_bookshelves_pass_is_deterministic() {
        let run = || {
            let mut w = World::new("shelves".into(), 400, 300);
            w.world_surface = 40.0;
            w.rock_layer = 120.0;
            // A room: blue-brick wall columns at x=100 and x=140, rows
            // 60..=100; dungeon wall 7 inside; a dirt floor at y=101.
            for y in 60..=100 {
                for x in 100..=140 {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.wall = 7;
                    }
                }
                for x in [100, 140] {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.kind = 41;
                        t.flags |= FLAG_ACTIVE;
                    }
                }
            }
            for x in 0..400 {
                if let Some(t) = w.tile_mut(x, 101) {
                    t.kind = 1;
                    t.flags |= FLAG_ACTIVE;
                }
            }
            let mut bounds = DungeonBounds::new(400, 300);
            bounds.set_bounds(90, 50, 150, 110);
            let fp = DungeonFootprint {
                left: 90,
                right: 150,
                top: 50,
                bottom: 110,
                wall: 7,
                cracked: 481,
            };
            let styles = vec![current_dungeon_style(41, 481, 7, 91, 96, 8)];
            let sets = vec![DungeonTileSets::build(&styles, true)];
            let mut r = HallSeed::new(23);
            let shelf_styles = roll_shelf_styles(&mut r);
            let data = BookshelfData {
                bounds: &bounds,
                wall_variants: [7, 94, 95],
                shelf_styles,
                styles: &styles,
                sets: &sets,
                current: 0,
                dual: true,
                footprint: &fp,
                entrance: None,
                entrance_type: DungeonEntranceType::Legacy,
                feature_bounds: &[],
            };
            let runs = bookshelves(&mut w, &mut r, &data);
            // Collect the placed platforms (kind 19) inside the room.
            let mut shelves = Vec::new();
            for y in 50..110 {
                for x in 90..150 {
                    let t = w.tile(x, y).copied().unwrap();
                    if t.active() && t.kind == 19 {
                        let plat = |nx: i32| {
                            w.tile(nx, y).is_some_and(|n| n.active() && n.kind == 19)
                        };
                        shelves.push((x, y, t.frame_y, t.frame_x, plat(x - 1), plat(x + 1)));
                    }
                }
            }
            (runs, shelves)
        };
        let (runs_a, shelves_a) = run();
        let (runs_b, shelves_b) = run();
        assert_eq!(runs_a, runs_b);
        assert_eq!(shelves_a, shelves_b);
        // The pass stops at the maxTilesX/20 loop bound (placed or budgeted).
        assert_eq!(runs_a, 400 / 20);
        // Non-vacuity: the pass actually placed shelves. The old witness
        // only compared against the LOOP BOUND (`while num3 < width/20`
        // returns it unconditionally), so a no-op pass passed.
        assert!(!shelves_a.is_empty(), "no shelf placed");
        // Every shelf frame is one of the three rolled shelf styles
        // (`DungeonCrawler.cs:260-271`), not merely somewhere in 9..13.
        let mut style_seed = HallSeed::new(23);
        let expected_styles = roll_shelf_styles(&mut style_seed);
        for (x, y, fy, fx, lplat, rplat) in &shelves_a {
            assert!(
                expected_styles.iter().any(|s| (*s * 18) as i16 == *fy),
                "frameY {fy} is not a rolled shelf style {expected_styles:?}"
            );
            // `DungeonGlobalBookshelves.cs:130-134` -> `WorldGen.TileFrame` /
            // `PlaceTile(50)`'s `SquareTileFrame` -> `TileFrameImportant`'s
            // platform arm (`WorldGen.cs:86888-87065`) writes a multiple-of-18
            // `frameX`; a flat shelf with platform neighbours on both sides
            // legitimately reframes to 0 (`:87035`), while an isolated/edge
            // shelf (air or brick neighbour) stays non-zero.
            assert_eq!(*fx % 18, 0, "platform frameX stays on the 18 grid");
            if !(*lplat && *rplat) {
                assert_ne!(*fx, 0, "non-enclosed shelf ({x}, {y}) was never framed");
            }
        }
    }

    /// c30528 — `WorldGen.PlaceTile(50)`'s `SquareTileFrame`
    /// (`WorldGen.cs:60573-60582`) walks the 3x3 through `TileFrame` ->
    /// `TileFrameImportant`'s platform arm (`WorldGen.cs:86888-87065`): a
    /// book over a 3-long flat shelf run reframes the middle shelf to
    /// `frameX = 0` (`:87035`), the edges to 36/18.
    #[test]
    fn c30528_book_placement_reframes_neighbouring_shelves() {
        let mut w = World::new("book-shelves".into(), 60, 60);
        for x in [20, 21, 22] {
            let t = w.tile_mut(x, 20).unwrap();
            t.kind = 19;
            t.flags |= FLAG_ACTIVE;
        }
        // `PlaceTile(50)` at the book cell above the middle shelf.
        crate::edit::square_tile_frame_gen_legacy(&mut w, 21, 19);
        assert_eq!(w.tile(20, 20).unwrap().frame_x, 36);
        assert_eq!(w.tile(21, 20).unwrap().frame_x, 0);
        assert_eq!(w.tile(22, 20).unwrap().frame_x, 18);
    }

    /// The wall-keyed default furniture rows + the 94..105 override
    /// (`DungeonGlobalGroundFurniture.cs:275-340`).
    #[test]
    fn w4_f24_furniture_defaults_match_the_wall_rows() {
        let blue = furniture_defaults(7, 7);
        assert_eq!((blue.chair, blue.table, blue.workbench), (1396, 1397, 1398));
        assert_eq!((blue.candle, blue.vase_or_statue, blue.bookcase), (1405, 1408, 1414));
        assert_eq!((blue.bed, blue.piano, blue.clock), (1470, 2376, 3900));
        // `num16` is the LAMP (2645), `num15` the CANDELABRA (2664).
        assert_eq!((blue.lamp, blue.candelabra), (2645, 2664));
        let green = furniture_defaults(8, 8);
        assert_eq!((green.chair, green.table), (1399, 1400));
        assert_eq!((green.lamp, green.candelabra), (2646, 2665));
        let pink = furniture_defaults(9, 9);
        assert_eq!((pink.chair, pink.bathtub, pink.clock), (1402, 2660, 3902));
        // The painted-wall band overrides ANY colour row — and reads the
        // CELL wall, not the passed wallType.
        let painted = furniture_defaults(7, 94);
        assert_eq!((painted.chair, painted.table, painted.candle), (1509, 1510, 5743));
        assert_eq!(painted.vase_or_statue, -1);
        assert_eq!((painted.bed, painted.piano, painted.clock), (5740, 5750, 5746));
        assert_eq!((painted.lamp, painted.candelabra), (5748, 5742));
        let painted_green = furniture_defaults(8, 105);
        assert_eq!(painted_green.chair, 1509);
        // Outside the band the colour rows stand.
        assert_eq!(furniture_defaults(7, 93).chair, 1396);
        assert_eq!(furniture_defaults(7, 106).chair, 1396);
    }

    /// GetFurnitureItem: null → −1, empty/style-0 → default (no draws),
    /// else one Next(len) pick (`:862-873`); the substitution chain runs
    /// in the C#'s order with lamp before candelabra (`:348-361`).
    #[test]
    fn w4_f24_furniture_item_substitution() {
        let mut a = Rng::from_seed(7);
        let mut b = Rng::from_seed(7);
        // Null and empty draw nothing.
        assert_eq!(get_furniture_item(1, &mut a, 1397, None), -1);
        assert_eq!(get_furniture_item(1, &mut a, 1397, Some(&[])), 1397);
        // Style 0 keeps the default even with a non-empty list.
        assert_eq!(get_furniture_item(0, &mut a, 1397, Some(&[32, 5894])), 1397);
        assert_eq!(a.range(0, 1000), b.range(0, 1000)); // stream untouched
        // A real pick draws one Next(len).
        let v = get_furniture_item(1, &mut a, 1397, Some(&[32, 5894]));
        assert!(v == 32 || v == 5894);
        // The one-draw contract pinned on the stream, not just the value: a
        // twin that spends the same Next(len) sees the same position.
        let mut e = Rng::from_seed(29);
        let mut f = Rng::from_seed(29);
        let picked = get_furniture_item(1, &mut e, 1397, Some(&[32, 5894]));
        let _ = f.range(0, 2);
        assert_eq!(e.next_max(1000), f.next_max(1000), "one Next(len) per pick");
        assert!(picked == 32 || picked == 5894);
        // The chain's ORDER is observable with Cavern's 2-long lamp and
        // 3-long candelabra lists (`DungeonGenerationStyles.cs:207-220`):
        // the C# draws lamp BEFORE candelabra
        // (`DungeonGlobalGroundFurniture.cs:359-360`), so a swapped pair
        // lands on a different stream and picks different items.
        let defaults = furniture_defaults(7, 7);
        let cavern = furniture_style_items(1).unwrap();
        let mut g = Rng::from_seed(23);
        let mut probe = Rng::from_seed(23);
        let (c_items, c_style0) = furniture_items_for_style(defaults, 1, &cavern, &mut g);
        assert!(!c_style0);
        // table/workbench/candle/bookcase/chair/bed/piano/dresser/sofa/bathtub
        // consume 2/2/3/2/2/2/2/2/2/2 draws in order (vase_or_statue is None).
        for len in [2, 2, 3, 2, 2, 2, 2, 2, 2, 2] {
            probe.range(0, len);
        }
        let lamp_pick = probe.range(0, 2);
        let candelabra_pick = probe.range(0, 3);
        assert_eq!(c_items.lamp, [342, 5889][lamp_pick as usize]);
        assert_eq!(c_items.candelabra, [349, 714, 5882][candelabra_pick as usize]);
        // The full chain: Temple's vase row is the only non-null one.
        let temple = furniture_style_items(10).unwrap();
        let mut r = Rng::from_seed(3);
        let (items, style0) = furniture_items_for_style(defaults, 10, &temple, &mut r);
        assert!(!style0);
        assert_eq!(items.table, 1144);
        assert!([1152, 1153, 1154].contains(&items.vase_or_statue));
        // Style 0 keeps every default (the GetCurrentDungeonStyle rows
        // are all empty — the substitution is a no-op with no draws).
        let mut c = Rng::from_seed(3);
        let mut d = Rng::from_seed(3);
        let empty = FurnitureStyleItems {
            table: Some(&[]), workbench: Some(&[]), candle: Some(&[]),
            vase_or_statue: Some(&[]), bookcase: Some(&[]), chair: Some(&[]),
            bed: Some(&[]), piano: Some(&[]), dresser: Some(&[]),
            sofa: Some(&[]), bathtub: Some(&[]), lamp: Some(&[]),
            candelabra: Some(&[]), clock: Some(&[]),
        };
        let (kept, style0) = furniture_items_for_style(defaults, 0, &empty, &mut c);
        assert!(style0);
        assert_eq!(kept, defaults);
        assert_eq!(c.range(0, 1000), d.range(0, 1000));
    }

    /// The Next(13) ladder: the 10/11/12 re-roll and the −1-item
    /// rejection loop (`:363-371`); a == b replay.
    #[test]
    fn w4_f24_furniture_kind_ladder() {
        let run = |items: FurnitureItems| {
            let mut r = Rng::from_seed(41);
            (0..4096).map(|_| roll_furniture_kind(&items, &mut r)).collect::<Vec<_>>()
        };
        let blue = furniture_defaults(7, 7);
        let a = run(blue);
        assert_eq!(a, run(blue));
        assert!(a.iter().all(|&k| (0..13).contains(&k)));
        // With the vase item −1 (the painted-wall row), kind 2 never
        // survives the rejection loop.
        let painted = furniture_defaults(7, 94);
        let b = run(painted);
        assert!(!b.contains(&2));
        assert_eq!(b, run(painted));
        // An all-−1 tail row set forces the never-rejected kinds only.
        let mut stripped = blue;
        stripped.bed = -1;
        stripped.piano = -1;
        stripped.dresser = -1;
        stripped.sofa = -1;
        stripped.bathtub = -1;
        stripped.lamp = -1;
        stripped.candelabra = -1;
        stripped.clock = -1;
        stripped.vase_or_statue = -1;
        let c = run(stripped);
        assert!(c.iter().all(|&k| [0, 1, 3, 4].contains(&k)));
        // The `:368` swapped pair, verbatim: kind 10 is rejected by the
        // CANDELABRA being −1 (not the lamp), kind 11 by the LAMP. The
        // 4096-draw sample makes both directions a proof, not a 32-draw
        // guess: an un-swapped guard would show 10 here and never 11.
        let mut swap_a = blue;
        swap_a.candelabra = -1; // lamp stays present
        let sa = run(swap_a);
        assert!(!sa.contains(&10)); // kind 10 rejected via candelabra
        assert!(sa.contains(&11)); // kind 11 survives: the LAMP is present
        let mut swap_b = blue;
        swap_b.lamp = -1; // candelabra stays present
        let sb = run(swap_b);
        assert!(!sb.contains(&11)); // kind 11 rejected via lamp
        assert!(sb.contains(&10)); // kind 10 survives: the CANDELABRA is present
    }

    /// The area tables + the 1.75f width gate (`:372-554`).
    #[test]
    fn w4_f24_furniture_area_tables_and_gate() {
        assert_eq!(furniture_area(0, false), (5, 4));
        assert_eq!(furniture_area(0, true), (3, 4));
        assert_eq!(furniture_area(4, false), (3, 3));
        assert_eq!(furniture_area(4, true), (1, 3));
        assert_eq!(furniture_area(12, false), (2, 5));
        assert_eq!(furniture_area(12, true), (2, 5));
        assert_eq!(furniture_area(-1, false), (0, 0));
        // The gate: run 8 vs half-width 5 → 8 >= 8.75 false; no-checks
        // → 8 >= 5 true.
        assert!(!furniture_width_gate(8, 5, false));
        assert!(furniture_width_gate(9, 5, false));
        assert!(furniture_width_gate(8, 5, true));
        assert!(!furniture_width_gate(4, 5, true));
    }

    /// The budget scalars (`:37-63/:191-218`): the (int)num truncation,
    /// the style-0 gate, the 5/10/15 candle minimum by world size.
    #[test]
    fn w4_f24_furniture_budgets() {
        // Small world (4200): num = 1.0 → alch/bewitch = 2, candles 5.
        assert_eq!(dual_furniture_budgets(4200, 1.0, true), (2, 2, 5));
        // Medium (6400): num = 1.523… → (int)num = 1 → still 2, candles 10.
        assert_eq!(dual_furniture_budgets(6400, 1.0, true), (2, 2, 10));
        // Large (8400): num = 2.0 → 3, candles 15.
        assert_eq!(dual_furniture_budgets(8400, 1.0, true), (3, 3, 15));
        // No style-0 in the quad zeroes both tables.
        assert_eq!(dual_furniture_budgets(4200, 1.0, false), (0, 0, 5));
        // The scalar multiplies AFTER the truncation.
        assert_eq!(dual_furniture_budgets(4200, 0.5, true), (1, 1, 5));
        // Legacy: attempts = 2000*num*scalar; non-dual candles −1.
        assert_eq!(legacy_furniture_budgets(4200, 1.0, true, false), (2000, 2, 2, -1));
        assert_eq!(legacy_furniture_budgets(4200, 1.0, true, true), (2000, 2, 2, 5));
    }

    /// The style-7 (`GlowingMushroom`) row + its mushroom item table
    /// (`DungeonGenerationStyles.cs:475-514`): the dual quad's table the R2
    /// slice omitted, plus the item→`(createTile, placeStyle)` rows
    /// (`Item.SetDefaults`; `itemdata.rs`).
    #[test]
    fn w2_dungeon_dual_style7_rows() {
        let s = GLOWING_MUSHROOM;
        assert_eq!(s.style, 7);
        assert_eq!((s.brick_tile, s.brick_grass_tile, s.brick_wall), (59, Some(70), 80));
        assert_eq!((s.window_glass_wall, s.window_closed_glass_wall), (90, 60));
        assert_eq!(s.window_edge_wall, 78);
        assert_eq!(s.platform_items, &[2549][..]);
        let lists = furniture_style_items(7).expect("the GlowingMushroom row");
        assert_eq!(lists.table, Some(&[2550][..]));
        assert_eq!(lists.workbench, Some(&[814][..]));
        assert_eq!(lists.chair, Some(&[810][..]));
        assert_eq!(lists.bed, Some(&[2538][..]));
        assert_eq!(lists.sofa, Some(&[2413][..]));
        assert_eq!(lists.lamp, Some(&[2547][..]));
        assert_eq!(lists.candelabra, Some(&[2541][..]));
        assert_eq!(lists.clock, Some(&[2599][..]));
        assert_eq!(lists.vase_or_statue, None);
        // Style 0 is the empty wrapper (the caller keeps the defaults).
        assert!(furniture_style_items(0).is_none());
        for (item, tile, style) in [
            (810, 15, 9),
            (814, 18, 7),
            (2413, 89, 17),
            (2537, 90, 18),
            (2538, 79, 23),
            (2540, 101, 24),
            (2541, 100, 19),
            (2542, 33, 19),
            (2545, 88, 17),
            (2547, 93, 19),
            (2548, 87, 22),
            (2550, 14, 27),
            (2599, 104, 16),
        ] {
            assert_eq!(furniture_tile(item), Some((tile, style)), "item {item}");
        }
    }

    /// A06-0107: Mushroom Sofa (2413) falls in `Item.SetDefaults`'s
    /// `type >= 2397 && type <= 2416` arm (`Item.cs:20149-20160`), which
    /// returns `placeStyle = 1 + type - 2397 = 17`; the later `case 2413`
    /// (`:20916-20926`, style 23) is dead code.
    #[test]
    fn a06_0107_mushroom_sofa_place_style_17() {
        assert_eq!(furniture_tile(2413), Some((89, 17)));
        // Neighbours in the same range arm stay aligned with `1 + type - 2397`.
        assert_eq!(furniture_tile(2397), Some((89, 1)));
        assert_eq!(furniture_tile(2411), Some((89, 15)));
        assert_eq!(furniture_tile(2416), Some((89, 20)));
    }

    /// The dual `GroundFurniture_DualDungeons` arm (`:35-182`): it walks the
    /// room/hall records (not the wall box), spends the alch budget on the
    /// style-0 rooms first and replays deterministically. The quad includes
    /// the style-0 wrapper so `has_style0` is true (`alch` = 1 on a 300-wide
    /// test world).
    #[test]
    fn w2_dungeon_dual_ground_furniture_places_and_replays() {
        use super::super::dungeon::{DungeonHallRecord, DungeonRoomRecord};

        fn room(width: i32, height: i32) -> World {
            let mut w = World::new("dual-furniture".into(), width, height);
            w.world_surface = 10.0;
            for x in 0..width {
                for y in 20..=150 {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.wall = 7;
                    }
                }
                if let Some(t) = w.tile_mut(x, 150) {
                    t.kind = 41;
                    t.flags |= FLAG_ACTIVE;
                }
            }
            w
        }
        let room_rec = DungeonRoomRecord {
            start: (60, 80),
            end: (240, 80),
            strength: 40,
            inner: (40, 20, 260, 149),
            outer: (30, 15, 270, 155),
            style: 0,
        };
        let hall_rec = DungeonHallRecord {
            start: (60.0, 80.0),
            end: (240.0, 80.0),
            start_dir: (1.0, 0.0),
            end_dir: (1.0, 0.0),
            strength: 6,
            steps: 20,
            bounds: (40, 20, 260, 149),
            style: 0,
        };
        let fp = DungeonFootprint {
            left: 20,
            right: 279,
            top: 20,
            bottom: 150,
            wall: 7,
            cracked: 481,
        };
        let styles = [
            CAVERN,
            CORRUPTION,
            JUNGLE,
            current_dungeon_style(41, 481, 7, 91, 96, 8),
        ];
        let is_furniture = |kind: u16| {
            matches!(
                kind,
                14 | 15 | 18 | 33 | 79 | 87 | 88 | 89 | 90 | 93 | 100 | 101 | 104 | 105
                    | 354
                    | 355
            )
        };
        let run = || {
            let mut w = room(300, 400);
            let mut rng = Rng::from_seed(0xD00D_5EED);
            ground_furniture_dual(
                &mut w,
                &fp,
                std::slice::from_ref(&room_rec),
                std::slice::from_ref(&hall_rec),
                &styles,
                1.0,
                &[],
                &mut rng,
            );
            let count = w
                .tiles
                .iter()
                .filter(|t| t.active() && is_furniture(t.kind))
                .count();
            let alch = w
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == 355)
                .count();
            let stream = rng.0.next_max(1_000_000);
            (count, alch, stream)
        };
        let (count_a, alch_a, stream_a) = run();
        let (count_b, alch_b, stream_b) = run();
        assert!(count_a > 0, "the dual furniture pass placed nothing");
        assert!(alch_a > 0, "the style-0 room must spend the alch budget first");
        assert_eq!(
            (count_a, alch_a, stream_a),
            (count_b, alch_b, stream_b),
            "the dual pass replays"
        );
    }

    /// D-1 witness: the classic `GroundFurniture` pass draws from the wall
    /// box and leaves furniture behind. Built as a wall-only room with a
    /// solid brick floor; the attempt loop descends to the floor, so every
    /// attempt reaches `ActuallyGenerateFurniture`.
    #[test]
    fn a2_dungeon_d1_ground_furniture_places_and_replays() {
        fn room(width: i32, height: i32) -> World {
            let mut w = World::new("furniture".into(), width, height);
            w.world_surface = 10.0;
            for x in 0..width {
                for y in 20..=150 {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.wall = 7;
                    }
                }
                if let Some(t) = w.tile_mut(x, 150) {
                    t.kind = 41;
                    t.flags |= FLAG_ACTIVE;
                }
            }
            w
        }
        let styles = [current_dungeon_style(41, 481, 7, 91, 96, 8)];
        let fp = DungeonFootprint {
            left: 20,
            right: 279,
            top: 20,
            bottom: 150,
            wall: 7,
            cracked: 481,
        };
        let is_furniture = |kind: u16| {
            matches!(
                kind,
                14 | 15 | 18 | 33 | 79 | 87 | 88 | 89 | 90 | 93 | 100 | 101 | 104 | 105
            )
        };
        let run = || {
            let mut w = room(300, 400);
            let mut rng = crate::worldgen::noise::PassRng::from_seed(0x51DE_F00D);
            ground_furniture(&mut w, &fp, &styles, 7, &mut rng);
            let count = w
                .tiles
                .iter()
                .filter(|t| t.active() && is_furniture(t.kind))
                .count();
            let stream = rng.0.next_max(1_000_000);
            (count, stream)
        };
        let (count_a, stream_a) = run();
        let (count_b, stream_b) = run();
        assert!(count_a > 0, "the classic furniture pass placed nothing");
        assert_eq!(count_a, count_b, "furniture placement is deterministic");
        assert_eq!(stream_a, stream_b, "the furniture stream replays");
    }

    /// D-2 witness: the Paintings pass finds the wall-box centre and places a
    /// painting, on the exact seed and deterministically.
    #[test]
    fn a2_dungeon_d2_paintings_places_and_replays() {
        fn room(width: i32, height: i32) -> World {
            let mut w = World::new("paintings".into(), width, height);
            w.world_surface = 10.0;
            for x in 0..width {
                for y in 20..=(height - 20) {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.wall = 7;
                    }
                }
            }
            w
        }
        let styles = [current_dungeon_style(41, 481, 7, 91, 96, 8)];
        let fp = DungeonFootprint {
            left: 0,
            right: 299,
            top: 0,
            bottom: 299,
            wall: 7,
            cracked: 481,
        };
        let is_painting = |kind: u16| matches!(kind, 240 | 241 | 242 | 245 | 246);
        let run = || {
            let mut w = room(300, 300);
            let mut rng = crate::worldgen::noise::PassRng::from_seed(0x9A1D_7E5);
            paintings(
                &mut w,
                &fp,
                &styles,
                7,
                None,
                DungeonEntranceType::Legacy,
                1.0,
                &mut rng,
            );
            let count = w
                .tiles
                .iter()
                .filter(|t| t.active() && is_painting(t.kind))
                .count();
            let stream = rng.0.next_max(1_000_000);
            (count, stream)
        };
        let (count_a, stream_a) = run();
        let (count_b, stream_b) = run();
        assert!(count_a > 0, "the paintings pass placed nothing");
        assert_eq!(count_a, count_b, "painting placement is deterministic");
        assert_eq!(stream_a, stream_b, "the paintings stream replays");
    }

    /// c3262 — `DungeonGlobalBookshelves.cs:130` calls
    /// `WorldGen.TileFrame(num5, num6)` which enters
    /// `TileFrameImportant`'s platform arm (`WorldGen.cs:86888-87065`) for
    /// tile 19 (`Main.tileFrameImportant[19]`, `Main.cs:7940`). The arm sets
    /// `frameX` from the neighbour kinds/slopes/half-bricks; the old
    /// `square_tile_frame_gen_legacy` no-op left it 0.
    #[test]
    fn c3262_platform_frames_follow_tile_frame_important() {
        let mut w = World::new("platform-frame".into(), 60, 60);
        let place = |w: &mut World, x: i32, y: i32, kind: u16| {
            if let Some(t) = w.tile_mut(x, y) {
                t.kind = kind;
                t.flags |= FLAG_ACTIVE;
            }
        };
        let place_slope = |w: &mut World, x: i32, y: i32, kind: u16, slope: u8| {
            if let Some(t) = w.tile_mut(x, y) {
                t.kind = kind;
                t.flags |= FLAG_ACTIVE;
                t.set_slope(slope);
            }
        };
        let clear = |w: &mut World, x: i32, y: i32| {
            if let Some(t) = w.tile_mut(x, y) {
                *t = Tile::default();
            }
        };
        let fx = |w: &World, x: i32, y: i32| w.tile(x, y).unwrap().frame_x;

        // Isolated platform: num9 = num8 = -1 -> 90 (`:87060`).
        place(&mut w, 20, 20, 19);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 90);

        // Left platform only -> num9 == 19, num8 == -1 -> 18 (`:87040`).
        place(&mut w, 19, 20, 19);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 18);

        // Right platform only -> num9 == -1, num8 == 19 -> 36 (`:87044`).
        clear(&mut w, 19, 20);
        place(&mut w, 21, 20, 19);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 36);

        // Both sides, flat -> 0 (`:87035`).
        place(&mut w, 19, 20, 19);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 0);

        // Solid brick (kind 41, tileSolid) on the left only -> 108 (`:87056`).
        clear(&mut w, 19, 20);
        clear(&mut w, 21, 20);
        place_slope(&mut w, 19, 20, 41, 0);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 108);

        // Solid brick on the right only -> else 126 (`:87060`).
        clear(&mut w, 19, 20);
        place_slope(&mut w, 21, 20, 41, 0);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 126);

        // Slope branches (`:86989-87026`). Centre slope 1 with a flat
        // platform right -> 468.
        clear(&mut w, 21, 20);
        place_slope(&mut w, 20, 20, 19, 1);
        place(&mut w, 21, 20, 19);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 468);

        // Right platform half-bricked fails the `:86991` condition -> 432;
        // a `ForbidsSloping(i, j - 1)` chest (21) above forces 468.
        if let Some(t) = w.tile_mut(21, 20) {
            *t = Tile::default();
            t.kind = 19;
            t.flags |= FLAG_ACTIVE;
            t.flags |= crate::tile::FLAG_HALF_BRICK;
        }
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 432);
        place_slope(&mut w, 20, 19, 21, 0);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 468);
        clear(&mut w, 20, 19);
        clear(&mut w, 21, 20);

        // Centre slope 2 with a flat platform left -> 450 (`:87010-87012`).
        if let Some(t) = w.tile_mut(20, 20) {
            t.set_slope(2);
        }
        place(&mut w, 19, 20, 19);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 450);

        // Flat centre: both platforms, left slope 2 -> 216; right slope 1
        // as well -> 252; flat left + right slope 1 -> 234 (`:87027-87037`).
        if let Some(t) = w.tile_mut(20, 20) {
            t.set_slope(0);
        }
        place_slope(&mut w, 19, 20, 19, 2);
        place_slope(&mut w, 21, 20, 19, 0);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 216);
        place_slope(&mut w, 21, 20, 19, 1);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 252);
        place_slope(&mut w, 19, 20, 19, 0);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 234);

        // One-sided slopes: left slope 2 only -> 270; right slope 1 only
        // -> 288 (`:87038-87045`).
        place_slope(&mut w, 19, 20, 19, 2);
        clear(&mut w, 21, 20);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 270);
        clear(&mut w, 19, 20);
        place_slope(&mut w, 21, 20, 19, 1);
        tile_frame_platform(&mut w, 20, 20);
        assert_eq!(fx(&w, 20, 20), 288);
    }

    /// c3265 — `DungeonGlobalPaintings.cs:59/88/93/100/105` call
    /// `DungeonUtils.IsConsideredDungeonWall` (`DungeonUtils.cs:1936-1956`):
    /// `Main.wallDungeon || CurrentDungeonGenVars.isDungeonWall`, whose dual
    /// clone carries every style's brick/extra wall
    /// (`DungeonCrawler.cs:139-183`). The same one-attempt room with a wall-7
    /// style (accepted by the static list) and a wall-349 style (accepted only
    /// through the built style set) must place the same painting with the
    /// same final stream: the old static check burned the 1000-retry rescan
    /// on 349.
    #[test]
    fn c3265_paintings_uses_the_considered_dungeon_wall_set() {
        let run = |wall: u16| {
            let mut w = World::new("dual-wall-painting".into(), 60, 60);
            w.world_surface = 10.0;
            for x in 0..60 {
                for y in 0..60 {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.wall = wall;
                    }
                }
            }
            let styles = [current_dungeon_style(41, 481, wall, 91, 96, 8)];
            let fp = DungeonFootprint {
                left: 0,
                right: 59,
                top: 0,
                bottom: 59,
                wall,
                cracked: 481,
            };
            let mut rng = crate::worldgen::noise::PassRng::from_seed(0x9A1D_7E5);
            paintings(
                &mut w,
                &fp,
                &styles,
                wall,
                None,
                DungeonEntranceType::Legacy,
                1.0,
                &mut rng,
            );
            let count = w
                .tiles
                .iter()
                .filter(|t| t.active() && matches!(t.kind, 240 | 241 | 242 | 245 | 246))
                .count();
            let stream = rng.0.next_max(1_000_000);
            (count, stream)
        };
        let (count_7, stream_7) = run(7);
        let (count_349, stream_349) = run(349);
        assert!(count_7 > 0, "the wall-7 control placed nothing");
        assert_eq!(
            count_349, count_7,
            "wall 349 must be a considered dungeon wall"
        );
        assert_eq!(
            stream_349, stream_7,
            "no 1000-retry rescan on a considered wall 349"
        );
    }

    /// c3263 — `DungeonData.CanGenerateFeatureAt`'s generated-feature loop
    /// (`DungeonData.cs:145-156`): a generated pit/drop trap/window bounds
    /// refuses `DungeonGlobalGroundFurniture` (`DungeonPitTrap.cs:33-40`,
    /// `DungeonDropTrap.cs:28-31`, `DungeonWindow.cs:11-18`).
    #[test]
    fn c3263_ground_furniture_vetoes_generated_feature_bounds() {
        assert!(in_feature_bounds(&[(10, 20, 15, 25)], 10, 20));
        assert!(!in_feature_bounds(&[(10, 20, 15, 25)], 15, 20));
        assert!(!in_feature_bounds(&[(10, 20, 15, 25)], 14, 25));
        fn room() -> World {
            let mut w = World::new("furniture-bounds".into(), 300, 400);
            w.world_surface = 10.0;
            for x in 0..300 {
                for y in 20..=150 {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.wall = 7;
                    }
                }
                if let Some(t) = w.tile_mut(x, 150) {
                    t.kind = 41;
                    t.flags |= FLAG_ACTIVE;
                }
            }
            w
        }
        let styles = [current_dungeon_style(41, 481, 7, 91, 96, 8)];
        let fp = DungeonFootprint {
            left: 20,
            right: 279,
            top: 20,
            bottom: 150,
            wall: 7,
            cracked: 481,
        };
        let is_furniture = |kind: u16| {
            matches!(
                kind,
                14 | 15 | 18 | 33 | 79 | 87 | 88 | 89 | 90 | 93 | 100 | 101 | 104 | 105
            )
        };
        let run = |bounds: &[(i32, i32, i32, i32)]| {
            let mut w = room();
            let mut rng = crate::worldgen::noise::PassRng::from_seed(0x51DE_F00D);
            ground_furniture_scoped(&mut w, &fp, &styles, 7, bounds, &mut rng);
            w.tiles
                .iter()
                .filter(|t| t.active() && is_furniture(t.kind))
                .count()
        };
        let open = run(&[]);
        assert!(open > 0, "the unbounded classic pass placed nothing");
        assert_eq!(run(&[(0, 0, 300, 400)]), 0, "generated bounds veto furniture");
    }

    /// c3264 — `DungeonData.CanGenerateFeatureAt`'s generated-feature and
    /// generated-room loops (`DungeonData.cs:145-164`) for
    /// `DungeonGlobalPaintings`: a `DungeonDropTrap`/`DungeonWindow` bounds
    /// refuses Paintings (`DungeonDropTrap.cs:28-31`, `DungeonWindow.cs:11-18`)
    /// while a pit trap allows them (`DungeonPitTrap.cs:33-40`); a generated
    /// `BiomeRuggedDungeonRoom` and the Beehive style-9 override refuse them
    /// (`BiomeRuggedDungeonRoom.cs:45-52`, `DungeonGenerationStyles.cs:41-51`).
    #[test]
    fn c3264_paintings_gate_checks_rooms_and_blocking_feature_bounds() {
        let make_room = |style: u8, outer: (i32, i32, i32, i32)| DungeonRoomRecord {
            start: (0, 0),
            end: (0, 0),
            strength: 1,
            inner: outer,
            outer,
            style,
        };
        let legacy = make_room(0, (40, 40, 65, 65));
        assert!(!room_refuses_paintings(&legacy, 50, 50));
        let beehive = make_room(9, (40, 40, 65, 65));
        assert!(room_refuses_paintings(&beehive, 50, 50));
        assert!(!room_refuses_paintings(&beehive, 39, 50));
        // Every BiomeRugged room refuses Paintings (`BiomeRuggedDungeonRoom.cs:45-52`):
        // Snow 2, Desert 3, Corruption 4, Crimson 5, Hallow 6, GlowingMushroom 7,
        // Jungle 8, Shimmer 11, Spider 12, LivingWood 13, LivingMahogany 14.
        for style in [2u8, 3, 4, 5, 6, 7, 8, 11, 12, 13, 14] {
            assert!(
                room_refuses_paintings(&make_room(style, (40, 40, 65, 65)), 50, 50),
                "style {style} is BiomeRugged"
            );
        }
        // Cavern 1, Temple 10 and Crystal 15 are BiomeStructured and allow it.
        for style in [1u8, 10, 15] {
            assert!(
                !room_refuses_paintings(&make_room(style, (40, 40, 65, 65)), 50, 50),
                "style {style} is BiomeStructured"
            );
        }

        let mut w = World::new("paintings-gate".into(), 200, 200);
        w.world_surface = 10.0;
        for x in 0..200 {
            for y in 20..=180 {
                if let Some(t) = w.tile_mut(x, y) {
                    t.wall = 7;
                }
            }
        }
        let fp = DungeonFootprint {
            left: 0,
            right: 199,
            top: 0,
            bottom: 199,
            wall: 7,
            cracked: 481,
        };
        let empty = PaintingsGate {
            rooms: &[],
            blocking_feature_bounds: &[],
        };
        assert!(can_generate_in_area(
            &w, &fp, 50, 50, 3, None, DungeonEntranceType::Legacy, &empty
        ));
        let beehive_rooms = [beehive];
        let room_gate = PaintingsGate {
            rooms: &beehive_rooms,
            blocking_feature_bounds: &[],
        };
        assert!(!can_generate_in_area(
            &w, &fp, 50, 50, 3, None, DungeonEntranceType::Legacy, &room_gate
        ));
        let legacy_rooms = [legacy];
        let allowed_gate = PaintingsGate {
            rooms: &legacy_rooms,
            blocking_feature_bounds: &[],
        };
        assert!(can_generate_in_area(
            &w, &fp, 50, 50, 3, None, DungeonEntranceType::Legacy, &allowed_gate
        ));
        let blocking = [(48, 48, 55, 55)];
        let feature_gate = PaintingsGate {
            rooms: &[],
            blocking_feature_bounds: &blocking,
        };
        assert!(!can_generate_in_area(
            &w, &fp, 50, 50, 3, None, DungeonEntranceType::Legacy, &feature_gate
        ));

        // The scoped pass threads the gate into every CanGenerateFeatureInArea
        // call: one 60x60 attempt places with the empty gate and none with a
        // style-9 room covering the box.
        fn run(gate: &PaintingsGate<'_>) -> usize {
            let mut w = World::new("paintings-gate-run".into(), 60, 60);
            w.world_surface = 10.0;
            for x in 0..60 {
                for y in 0..60 {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.wall = 7;
                    }
                }
            }
            let styles = [current_dungeon_style(41, 481, 7, 91, 96, 8)];
            let fp = DungeonFootprint {
                left: 0,
                right: 59,
                top: 0,
                bottom: 59,
                wall: 7,
                cracked: 481,
            };
            let mut rng = crate::worldgen::noise::PassRng::from_seed(0x9A1D_7E5);
            paintings_scoped(
                &mut w,
                &fp,
                &styles,
                7,
                None,
                DungeonEntranceType::Legacy,
                1.0,
                gate,
                &mut rng,
            );
            w.tiles
                .iter()
                .filter(|t| t.active() && matches!(t.kind, 240 | 241 | 242 | 245 | 246))
                .count()
        }
        assert!(run(&empty) > 0, "the empty gate places the painting");
        let blocked_rooms = [make_room(9, (0, 0, 60, 60))];
        let blocked_gate = PaintingsGate {
            rooms: &blocked_rooms,
            blocking_feature_bounds: &[],
        };
        assert_eq!(run(&blocked_gate), 0, "a Beehive room vetoes the painting");
    }

    /// C0656 — dungeon solidity reads live `Main.tileSolid` (`WorldGen.cs:70880`):
    /// with the DesertBiome `tileSolid[484] = false` (`:12548`) and the Reset
    /// `tileSolid[659] = false` (`:11511`) slots, active 484/659 are non-solid
    /// for `solid_kind_in`, the `solid_gen` furniture walk and `first_solid`,
    /// while dirt stays solid and the cracked-brick override still applies.
    #[test]
    fn a5_c0656_dungeon_solidity_reads_live_tile_solid() {
        let mut w = World::new("dungeon-live".into(), 20, 20);
        for (x, kind) in [(5, 484u16), (6, 659u16), (7, 1u16), (8, 481u16)] {
            let i = w.index(x, 10);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let off = CrackedSolidity(false);
        assert!(off.solid_kind_in(&w, 1), "dirt is solid");
        assert!(off.solid_kind_in(&w, 484), "484 is boot-solid before the poke");
        assert!(off.solid_kind_in(&w, 659), "659 is boot-solid before the poke");
        w.tile_solid_484 = false;
        w.tile_solid_659 = false;
        assert!(!off.solid_kind_in(&w, 484), "live tileSolid[484] = false");
        assert!(!off.solid_kind_in(&w, 659), "live tileSolid[659] = false");
        assert!(off.solid_kind_in(&w, 1), "dirt is still solid");
        assert!(!off.solid_kind_in(&w, 481), "cracked bricks off during the crawl");
        assert!(CrackedSolidity(true).solid_kind_in(&w, 481), "cracked override");
        assert!(!solid_gen(&w, 5, 10), "furniture walk: 484 non-solid");
        assert!(!solid_gen(&w, 6, 10), "furniture walk: 659 non-solid");
        assert!(solid_gen(&w, 7, 10), "furniture walk: dirt solid");
        // first_solid (floor walk, non-ceiling) skips the non-solid 484 cell
        // and stops on the dirt below it.
        let idx = w.index(5, 11);
        w.tiles[idx].kind = 1;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        let stop = first_solid(&w, false, (5, 10), None, off);
        assert_eq!(stop, (5, 11), "walk passes through non-solid 484");
    }
}
