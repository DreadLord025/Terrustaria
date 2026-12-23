//! `MapHelper` colour selection: which packed `colorLookup` entry a map pixel
//! resolves to.
//!
//! Ports the per-tile half of `MapHelper.CreateMapTile`
//! (`decompiled/Terraria/Map/MapHelper.cs:1901-1924`): `GetTileType`
//! (`:1926-1986`), `GetTileBaseOption` (`:2085-3029`), `GetWallType`
//! (`:1988-2026`) and `GetBackgroundType` (`:2028-2077`).

use crate::drawdata::cactus_type;
use crate::mapdata::WALL_COUNT;
use crate::scene::{SceneMetrics, ZONE_SCAN_SIZE};
use crate::tile::{FLAG_FULLBRIGHT, Tile};
use crate::tiledata::{SET_CORRUPT, SET_CRIMSON, SET_HALLOW};
use crate::tree::{tree_type_and_bottom, TreeType};
use crate::world::World;

use super::colors::{calc_sky_gradient, color_table};
use super::{liquid_index, MapTile};

/// `WorldGen.beachDistance` (`WorldGen.cs:4058`): set once in the static
/// constructor, 380 on every world size.
const BEACH_DISTANCE: i32 = 380;

/// `SceneMetrics.SnowTileMax` (`SceneMetrics.cs:46`): `CaptureSceneState`
/// divides the scene snow count by this to get `sceneSnowiness`.
const SNOW_TILE_MAX: i32 = 6000;

/// `Main.Map[x, y].Type` read from our row-major map slice (`World::index`).
/// Out-of-bounds coordinates read 0 instead of throwing like the C#
/// `WorldMap` indexer (`WorldMap.cs:20` `_tiles[x, y]`); real callers stay in
/// bounds, and the scan test below uses in-bounds coordinates.
fn map_type_at(world: &World, map: &[MapTile], x: i32, y: i32) -> u16 {
    if !world.in_bounds(x, y) {
        return 0;
    }
    map.get(world.index(x, y)).map_or(0, |t| t.ty)
}

/// `MapHelper.GetTileType` (`MapHelper.cs:1926-1986`).
///
/// `fullbrightBlock()` (`bTileHeader3 & 0x80`) maps to [`FLAG_FULLBRIGHT`]
/// (ruling 2); `invisibleBlock()` (`bTileHeader3 & 0x20`) lives in
/// `World.extras` (`World::invisible_block`), and
/// `DebugOptions.ShowUnbreakableWall` is a debug toggle treated as `false`.
pub(super) fn get_tile_type(
    i: i32,
    j: i32,
    tile: &Tile,
    new_color: &mut i32,
    new_light: &mut i32,
    base_type: &mut i32,
    base_option: &mut i32,
    world: &World,
    scene: Option<&SceneMetrics>,
) {
    if !tile.active() {
        return;
    }
    let mut num = tile.kind as i32;
    // Vanilla indexes `tileLookup[num]` directly; guard malformed ids.
    *base_type = color_table()
        .tile_lookup
        .get(tile.kind as usize)
        .copied()
        .unwrap_or(0) as i32;
    // `MapHelper.cs:1934` `tile.invisibleBlock()` lives in `World.extras`.
    let invisible = world.invisible_block(i, j);
    // `MapHelper.cs:1935`: glow-coated Echo blocks must NOT force full light.

    if tile.flags & FLAG_FULLBRIGHT != 0 && !invisible {
        *new_light = 255;
    }
    if invisible {
        *base_type = 0;
        return;
    }
    match num {
        5 => {
            // `MapHelper.cs:1946-1952`: mushroom-tree trunks use option 1.
            // `WorldGen.IsThisAMushroomTree` = `GetTreeType(i,j) ==
            // TreeTypes.Mushroom` (`WorldGen.cs:63747-63750`; `GetTreeType`
            // case 70 at `:63711-63712`), i.e. the trunk column's ground tile
            // is 70.
            if tree_type_and_bottom(world, i, j).0 == TreeType::Mushroom {
                *base_option = 1;
            }
            *new_color = tile.paint() as i32; // tile.color() — ruling 6.
            return;
        }
        51 | 697 => {
            if (i + j) % 2 == 0 {
                *base_type = 0;
            }
        }
        19 => {
            if tile.frame_y as i32 == 864 {
                *base_type = 0;
            }
        }
        184 => {
            if tile.frame_x / 22 == 10 {
                num = 627;
                *base_type = color_table()
                    .tile_lookup
                    .get(num as usize)
                    .copied()
                    .unwrap_or(0) as i32;
            }
        }
        _ => {}
    }
    if *base_type != 0 {
        // `MapHelper.GetTileBaseOption` (MapHelper.cs:1976).
        *base_option = get_tile_base_option_scene(i, j, num as u16, tile, world, scene) as i32;
        if num == 160 {
            *new_color = 0;
        } else {
            *new_color = tile.paint() as i32; // tile.color() — ruling 6.
        }
    }
}

/// `MapHelper.GetTileBaseOption` (`MapHelper.cs:2085-3029`): the colour variant
/// within a tile's option list, added to `baseType` to index the packed
/// `colorLookup`.
///
/// The switch is transcribed case-for-case in source order. The four
/// scene-dependent cases read data from the live `SceneMetrics` /
/// `WorldGen` helpers:
/// - `461`  — `Main.SceneMetrics.ZoneCorrupt/ZoneCrimson/ZoneHallow`
///   (`MapHelper.cs:2111-2124`)
/// - `80`   — `WorldGen.GetCactusType` (`MapHelper.cs:2125-2145`)
/// - `529`  — `WorldGen.GetBiomeInfluence` + the beach arm
///   (`MapHelper.cs:2146-2174`)
/// - `530`  — `WorldGen.GetBiomeInfluence` (`MapHelper.cs:2175-2193`)
#[allow(unused_assignments)] // `case 4` mirrors the source's assign-then-overwrite.
pub fn get_tile_base_option(
    x: i32,
    y: i32,
    tile_type: u16,
    tile: &Tile,
    world: &World,
) -> u8 {
    get_tile_base_option_scene(x, y, tile_type, tile, world, None)
}

/// [`get_tile_base_option`] with the scene-metrics snapshot the zone/cactus
/// cases read (`Main.SceneMetrics`, captured per frame by the scan).
#[allow(unused_assignments)] // `case 4` mirrors the source's assign-then-overwrite.
pub fn get_tile_base_option_scene(
    x: i32,
    y: i32,
    tile_type: u16,
    tile: &Tile,
    world: &World,
    scene: Option<&SceneMetrics>,
) -> u8 {
    let frame_x = tile.frame_x as i32;
    let frame_y = tile.frame_y as i32;
    let mut base_option = 0i32;
    match tile_type {
        89 => {
            base_option = match frame_x / 54 {
                0 | 21 | 23 => 0,
                43 => 2,
                _ => 1,
            };
        }
        160 | 627 | 628 | 692 => {
            base_option = (x + y) % 9;
        }
        461 => {
            // MapHelper.cs:2111-2124: the scene zone flags pick the tint.
            if let Some(s) = scene {
                if s.zone_corrupt {
                    base_option = 1;
                } else if s.zone_crimson {
                    base_option = 2;
                } else if s.zone_hallow {
                    base_option = 3;
                }
            }
        }
        80 => {
            // MapHelper.cs:2125-2145: `WorldGen.GetCactusType(x, y, frameX,
            // frameY, out evil, out good, out crimson)` then 1/2/3/0.
            let (evil, good, crimson) =
                cactus_type(world, x, y, tile.frame_x, tile.frame_y);
            if evil {
                base_option = 1;
            } else if good {
                base_option = 2;
            } else if crimson {
                base_option = 3;
            } else {
                base_option = 0;
            }
        }
        529 => {
            // MapHelper.cs:2146-2174: one-tile influence at (x, y+1).
            let num = y + 1;
            let (corrupt, crimson, hallowed) = biome_influence(world, x, x, num, num);
            let max = corrupt.max(crimson).max(hallowed);
            base_option = if corrupt == 0 && crimson == 0 && hallowed == 0 {
                if x < BEACH_DISTANCE || x > world.width - BEACH_DISTANCE {
                    1
                } else {
                    0
                }
            } else if hallowed == max {
                2
            } else if crimson != max {
                4
            } else {
                3
            };
        }
        530 => {
            // MapHelper.cs:2175-2193: the plant's 4-wide ground rect.
            let num2 = y - tile.frame_y as i32 % 36 / 18 + 2;
            let num3 = x - tile.frame_x as i32 % 54 / 18;
            let (corrupt, crimson, hallowed) =
                biome_influence(world, num3, num3 + 3, num2, num2);
            let max = corrupt.max(crimson).max(hallowed);
            base_option = if corrupt != 0 || crimson != 0 || hallowed != 0 {
                if hallowed == max {
                    1
                } else if crimson != max {
                    3
                } else {
                    2
                }
            } else {
                0
            };
        }
        19 => {
            // MapHelper.cs:2194-2203.
            let num = frame_y / 18;
            base_option = 0;
            if num == 48 {
                base_option = 1;
            }
        }
        15 => {
            // MapHelper.cs:2204-2213.
            let num = frame_y / 40;
            base_option = 0;
            if num == 1 || num == 20 {
                base_option = 1;
            }
        }
        518 | 519 => {
            // MapHelper.cs:2214-2217.
            base_option = frame_y / 18;
        }
        4 => {
            // MapHelper.cs:2218-2224: assigns 1 then unconditionally 0.
            if frame_x < 66 {
                base_option = 1;
            }
            base_option = 0;
        }
        572 => {
            // MapHelper.cs:2225-2227.
            base_option = frame_y / 36;
        }
        21 | 441 => {
            // MapHelper.cs:2228-2254.
            base_option = match frame_x / 36 {
                1 | 2 | 10 | 13 | 15 => 1,
                3 | 4 => 2,
                6 => 3,
                11 | 17 => 4,
                _ => 0,
            };
        }
        467 | 468 => {
            // MapHelper.cs:2255-2293.
            let num = frame_x / 36;
            base_option = match num {
                0..=11 => num,
                12 | 13 | 15 | 18 => 10,
                14 | 17 => 7,
                16 => 3,
                _ => 12,
            };
        }
        560 => {
            // MapHelper.cs:2294-2306.
            let num = frame_x / 36;
            if (0..=2).contains(&num) {
                base_option = num;
            } else {
                base_option = 0;
            }
        }
        28 | 653 => {
            // MapHelper.cs:2307-2357.
            base_option = if frame_y < 144 {
                0
            } else if frame_y < 252 {
                1
            } else if frame_y < 360 || (frame_y >= 900 && frame_y < 1008) {
                2
            } else if frame_y < 468 {
                3
            } else if frame_y < 576 {
                4
            } else if frame_y < 684 {
                5
            } else if frame_y < 792 {
                6
            } else if frame_y < 900 {
                8
            } else if frame_y < 1008 {
                7
            } else if frame_y < 1116 {
                0
            } else if frame_y < 1224 {
                3
            } else {
                7
            };
        }
        27 => {
            // MapHelper.cs:2358-2367.
            base_option = if frame_y < 34 { 1 } else { 0 };
        }
        31 | 696 => {
            // MapHelper.cs:2368-2378.
            base_option = if frame_x >= 36 { 1 } else { 0 };
        }
        26 | 695 => {
            // MapHelper.cs:2379-2389.
            base_option = if frame_x >= 54 { 1 } else { 0 };
        }
        137 => {
            // MapHelper.cs:2390-2406.
            base_option = match frame_y / 18 {
                1 | 2 | 3 | 4 => 1,
                5 => 2,
                _ => 0,
            };
        }
        82 | 83 | 84 => {
            // MapHelper.cs:2407-2438.
            base_option = if frame_x < 18 {
                0
            } else if frame_x < 36 {
                1
            } else if frame_x < 54 {
                2
            } else if frame_x < 72 {
                3
            } else if frame_x < 90 {
                4
            } else if frame_x < 108 {
                5
            } else {
                6
            };
        }
        591 => {
            // MapHelper.cs:2439-2441.
            base_option = frame_x / 36;
        }
        105 => {
            // MapHelper.cs:2442-2455.
            base_option = if frame_x >= 1548 && frame_x <= 1654 {
                1
            } else if frame_x >= 1656 && frame_x <= 1798 {
                2
            } else {
                0
            };
        }
        133 => {
            // MapHelper.cs:2456-2465.
            base_option = if frame_x < 52 { 0 } else { 1 };
        }
        134 => {
            // MapHelper.cs:2466-2475.
            base_option = if frame_x < 28 { 0 } else { 1 };
        }
        149 => {
            // MapHelper.cs:2476-2478.
            base_option = y % 3;
        }
        165 | 693 | 694 => {
            // MapHelper.cs:2479-2502.
            base_option = if frame_x < 54 {
                0
            } else if frame_x < 106 {
                1
            } else if frame_x >= 216 {
                1
            } else if frame_x < 162 {
                2
            } else {
                3
            };
        }
        178 => {
            // MapHelper.cs:2503-2532.
            base_option = if frame_x < 18 {
                0
            } else if frame_x < 36 {
                1
            } else if frame_x < 54 {
                2
            } else if frame_x < 72 {
                3
            } else if frame_x < 90 {
                4
            } else if frame_x < 108 {
                5
            } else {
                6
            };
        }
        184 => {
            // MapHelper.cs:2533-2578 (no final else: >= 242 leaves it untouched).
            if frame_x < 22 {
                base_option = 0;
            } else if frame_x < 44 {
                base_option = 1;
            } else if frame_x < 66 {
                base_option = 2;
            } else if frame_x < 88 {
                base_option = 3;
            } else if frame_x < 110 {
                base_option = 4;
            } else if frame_x < 132 {
                base_option = 5;
            } else if frame_x < 154 {
                base_option = 6;
            } else if frame_x < 176 {
                base_option = 7;
            } else if frame_x < 198 {
                base_option = 8;
            } else if frame_x < 220 {
                base_option = 9;
            } else if frame_x < 242 {
                base_option = 10;
            }
        }
        650 => {
            // MapHelper.cs:2579-2615 (no final else).
            let num = frame_x / 18;
            if num < 6 || num == 28 || num == 29 || num == 30 || num == 31 || num == 32 {
                base_option = 0;
            } else if num < 12 || num == 33 || num == 34 || num == 35 {
                base_option = 1;
            } else if num < 28 {
                base_option = 2;
            } else if num < 48 {
                base_option = 3;
            } else if num < 54 {
                base_option = 4;
            } else if num < 72 {
                base_option = 0;
            } else if num == 72 {
                base_option = 1;
            } else if num < 78 {
                base_option = 11;
            }
        }
        649 => {
            // MapHelper.cs:2616-2654 (no final else).
            let num = frame_x / 36 + (frame_y / 18 - 1) * 18;
            if num < 6
                || num == 19
                || num == 20
                || num == 21
                || num == 22
                || num == 23
                || num == 24
                || num == 33
                || num == 38
                || num == 39
                || num == 40
            {
                base_option = 0;
            } else if num < 16 {
                base_option = 2;
            } else if num < 19 || num == 31 || num == 32 {
                base_option = 1;
            } else if num < 31 {
                base_option = 3;
            } else if num < 38 {
                base_option = 4;
            } else if num < 59 {
                base_option = 0;
            } else if num < 62 {
                base_option = 1;
            } else if num < 65 {
                base_option = 11;
            }
        }
        185 => {
            // MapHelper.cs:2655-2731: frame Y selects the 650 or 649 layout.
            if frame_y < 18 {
                let num = frame_x / 18;
                if num < 6 || num == 28 || num == 29 || num == 30 || num == 31 || num == 32 {
                    base_option = 0;
                } else if num < 12 || num == 33 || num == 34 || num == 35 {
                    base_option = 1;
                } else if num < 28 {
                    base_option = 2;
                } else if num < 48 {
                    base_option = 3;
                } else if num < 54 {
                    base_option = 4;
                } else if num < 72 {
                    base_option = 0;
                } else if num == 72 {
                    base_option = 1;
                } else if num < 78 {
                    base_option = 11;
                }
            } else {
                let num = frame_x / 36 + (frame_y / 18 - 1) * 18;
                if num < 6
                    || num == 19
                    || num == 20
                    || num == 21
                    || num == 22
                    || num == 23
                    || num == 24
                    || num == 33
                    || num == 38
                    || num == 39
                    || num == 40
                {
                    base_option = 0;
                } else if num < 16 {
                    base_option = 2;
                } else if num < 19 || num == 31 || num == 32 {
                    base_option = 1;
                } else if num < 31 {
                    base_option = 3;
                } else if num < 38 {
                    base_option = 4;
                } else if num < 59 {
                    base_option = 0;
                } else if num < 62 {
                    base_option = 1;
                } else if num < 65 {
                    base_option = 11;
                }
            }
        }
        186 | 647 => {
            // MapHelper.cs:2732-2757 (no final else).
            let num = frame_x / 54;
            if num < 7 {
                base_option = 2;
            } else if num < 22 || num == 33 || num == 34 || num == 35 {
                base_option = 0;
            } else if num < 25 {
                base_option = 1;
            } else if num == 25 {
                base_option = 5;
            } else if num < 32 {
                base_option = 3;
            }
        }
        187 | 648 => {
            // MapHelper.cs:2758-2813 (no final else).
            let num = frame_x / 54 + frame_y / 36 * 36;
            if num < 3 || num == 14 || num == 15 || num == 16 {
                base_option = 0;
            } else if num < 6 {
                base_option = 6;
            } else if num < 9 {
                base_option = 7;
            } else if num < 14 {
                base_option = 4;
            } else if num < 18 {
                base_option = 4;
            } else if num < 23 {
                base_option = 8;
            } else if num < 25 {
                base_option = 0;
            } else if num < 29 {
                base_option = 1;
            } else if num < 47 {
                base_option = 0;
            } else if num < 50 {
                base_option = 1;
            } else if num < 52 {
                base_option = 10;
            } else if num < 55 {
                base_option = 2;
            }
        }
        227 => {
            // MapHelper.cs:2814-2816.
            base_option = frame_x / 34;
        }
        129 => {
            // MapHelper.cs:2817-2826.
            base_option = if frame_x >= 324 { 1 } else { 0 };
        }
        240 => {
            // MapHelper.cs:2827-2892.
            let num = frame_x / 54 + frame_y / 54 * 36;
            if (0..=11).contains(&num)
                || (47..=53).contains(&num)
                || num == 72
                || num == 73
                || num == 75
            {
                base_option = 0;
            } else if (num < 12 || num > 15)
                && (num < 18 || num > 35)
                && (num < 63 || num > 71)
            {
                // The source's `return`s mean every arm here terminates the
                // function; only the 74/76..100 arms set 1, the rest keep 0.
                match num {
                    16 | 17 => base_option = 2,
                    41..=45 => base_option = 3,
                    46 => base_option = 4,
                    74 | 76..=100 => base_option = 1,
                    _ => {}
                }
            } else {
                base_option = 1;
            }
        }
        242 => {
            // MapHelper.cs:2893-2905.
            let num = frame_y / 72;
            base_option = if frame_x / 106 == 0 && (22..=24).contains(&num) {
                1
            } else {
                0
            };
        }
        440 => {
            // MapHelper.cs:2906-2915.
            let mut num = frame_x / 54;
            if num > 6 {
                num = 6;
            }
            base_option = num;
        }
        457 => {
            // MapHelper.cs:2916-2925.
            let mut num = frame_x / 36;
            if num > 4 {
                num = 4;
            }
            base_option = num;
        }
        453 => {
            // MapHelper.cs:2926-2935.
            let mut num = frame_x / 36;
            if num > 2 {
                num = 2;
            }
            base_option = num;
        }
        419 => {
            // MapHelper.cs:2936-2945.
            let mut num = frame_x / 18;
            if num > 2 {
                num = 2;
            }
            base_option = num;
        }
        428 => {
            // MapHelper.cs:2946-2955.
            let mut num = frame_y / 18;
            if num > 3 {
                num = 3;
            }
            base_option = num;
        }
        420 => {
            // MapHelper.cs:2956-2965.
            let mut num = frame_y / 18;
            if num > 5 {
                num = 5;
            }
            base_option = num;
        }
        423 => {
            // MapHelper.cs:2966-2975.
            let mut num = frame_y / 18;
            if num > 6 {
                num = 6;
            }
            base_option = num;
        }
        493 => {
            // MapHelper.cs:2976-3001.
            base_option = if frame_x < 18 {
                0
            } else if frame_x < 36 {
                1
            } else if frame_x < 54 {
                2
            } else if frame_x < 72 {
                3
            } else if frame_x < 90 {
                4
            } else {
                5
            };
        }
        548 => {
            // MapHelper.cs:3002-3011.
            base_option = if frame_x / 54 < 7 { 0 } else { 1 };
        }
        597 => {
            // MapHelper.cs:3012-3024.
            let num = frame_x / 54;
            if (0..=10).contains(&num) {
                base_option = num;
            } else {
                base_option = 0;
            }
        }
        _ => {
            // MapHelper.cs:3025-3029.
            base_option = 0;
        }
    }
    base_option as u8
}

/// `WorldGen.GetBiomeInfluence` (`WorldGen.cs:48216-48243`): count the tiles
/// whose `TileID.Sets` membership is corrupt/crimson/hallow in the inclusive
/// rect.
fn biome_influence(
    world: &World,
    start_x: i32,
    end_x: i32,
    start_y: i32,
    end_y: i32,
) -> (i32, i32, i32) {
    let mut corrupt = 0;
    let mut crimson = 0;
    let mut hallowed = 0;
    for i in start_x..=end_x {
        for j in start_y..=end_y {
            let Some(tile) = world.tile(i, j) else {
                continue;
            };
            if SET_CORRUPT.has(tile.kind) {
                corrupt += 1;
            }
            if SET_CRIMSON.has(tile.kind) {
                crimson += 1;
            }
            if SET_HALLOW.has(tile.kind) {
                hallowed += 1;
            }
        }
    }
    (corrupt, crimson, hallowed)
}

/// `MapHelper.GetWallType` (`MapHelper.cs:1988-2026`).
///
/// `invisibleWall()` (`bTileHeader3 & 0x40`) and `fullbrightWall()`
/// (`sTileHeader & 0x8000`) both ride `World.extras` (`World::invisible_wall`
/// / `World::fullbright_wall`), so Echo walls hide and Glow walls force light.
pub(super) fn get_wall_type(
    i: i32,
    j: i32,
    tile: &Tile,
    world: &World,
    new_color: &mut i32,
    new_light: &mut i32,
    base_type: &mut i32,
    base_option: &mut i32,
) {
    // `MapHelper.cs:1990` `tileCache.invisibleWall()`.
    let invisible = world.invisible_wall(i, j);
    // `MapHelper.cs:1991-1994`: only a shown wall can force full light.
    if tile.wall > 0 && world.fullbright_wall(i, j) && !invisible {
        *new_light = 255;
    }
    if tile.liquid > 32 {
        // Tile.liquidType() -> LIQUID_COLORS slot (MapHelper.cs:1995-1998).
        *base_type = color_table().liquid_position as i32 + liquid_index(tile.liquid_kind()) as i32;
    } else if !invisible && tile.wall > 0 && (tile.wall as usize) < WALL_COUNT {
        let wall = tile.wall as usize;
        *base_type = color_table().wall_lookup[wall] as i32;
        // `tile.wallColor()` — `MapHelper.cs:2004`; the wall paint lives in
        // `World.extras` (`World::wall_paint`), not in the packed `Tile`.
        *new_color = world.wall_paint(i, j) as i32;
        match tile.wall {
            21 | 88 | 89 | 90 | 91 | 92 | 93 | 168 | 241 => *new_color = 0,
            27 => *base_option = i % 2,
            _ => *base_option = 0,
        }
    }
}

/// `MapHelper.GetBackgroundType` (`MapHelper.cs:2028-2077`).
pub(super) fn get_background_type(
    world: &World,
    map: &[MapTile],
    i: i32,
    j: i32,
    new_light: &mut i32,
    scene: Option<&SceneMetrics>,
) -> u16 {
    if (j as f64) < world.world_surface {
        // `MapHelper.cs:2032-2036`: remix worlds keep the surface dark and use
        // the flat type 100 instead of the sky gradient.
        if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
            *new_light = 5;
            return 100;
        }
        *new_light = 255;
        return calc_sky_gradient(j, world.world_surface);
    }
    // Main.UnderworldLayer == Main.maxTilesY - 200 (Main.cs:3000).
    let underworld_layer = world.height - 200;
    if j < underworld_layer {
        let mut b = 0u8;
        // `MapHelper.cs:2042-2068`: `WorldGen.generatingWorld` is moot (the
        // port creates no map tiles during worldgen). Inside
        // `MapHelper.sceneArea` the source uses the proportional
        // `sceneSnowiness`; outside it scans the ±(36..30) map window.
        if let Some(s) = scene.filter(|s| scene_area_contains(*s, i, j)) {
            // `:2067`: `(byte)(Utils.Clamp(sceneSnowiness, 0f, 1f) * 255f)`.
            let snowiness =
                (s.snow_tile_count as f32 / SNOW_TILE_MAX as f32).clamp(0.0, 1.0);
            b = (snowiness * 255.0) as u8;
        } else {
            'scan: for k in (i - 36..=i + 30).step_by(10) {
                for l in (j - 36..=j + 30).step_by(10) {
                    let ty = map_type_at(world, map, k, l);
                    for snow in color_table().snow_types {
                        if snow == ty {
                            b = 255;
                            break 'scan;
                        }
                    }
                }
            }
        }
        if (j as f64) < world.rock_layer {
            return color_table().dirt_position + b as u16;
        }
        return color_table().rock_position + b as u16;
    }
    color_table().hell_position
}

/// `MapHelper.sceneArea.Contains(i, j)`: the half-open
/// `Utils.CenteredRectangle(metrics.TileCenter, SceneMetrics.ZoneScanSize)`
/// rect (`Utils.cs:961-969`; XNA `Rectangle.Contains` is `Left <= x < Right`).
fn scene_area_contains(scene: &SceneMetrics, i: i32, j: i32) -> bool {
    let (w, h) = ZONE_SCAN_SIZE;
    let left = scene.tile_center.0 - w / 2;
    let top = scene.tile_center.1 - h / 2;
    i >= left && i < left + w && j >= top && j < top + h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{color_table, create_map_tile, MapTile};
    use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT};

    // ---- Task 3b: GetTileBaseOption ----

    fn option_world() -> World {
        World::new("test".into(), 20, 20)
    }

    fn framed(kind: u16, frame_x: i16, frame_y: i16) -> Tile {
        Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        }
    }

    /// `(x, y)` fixed at `(5, 5)`; only the `(x + y) % 9` cases read them.
    fn base_option_of(kind: u16, frame_x: i16, frame_y: i16) -> u8 {
        let world = option_world();
        let tile = framed(kind, frame_x, frame_y);
        get_tile_base_option(5, 5, kind, &tile, &world)
    }

    fn blank_map(world: &World) -> Vec<MapTile> {
        vec![MapTile::default(); (world.width * world.height) as usize]
    }

    #[test]
    fn tile_518_options_use_frame_row() {
        // MapHelper.cs:2214-2217: `baseOption = frameY / 18`. (The task brief
        // wrote `frameY = 36 -> 1`; `36 / 18 == 2`, so the source-true values
        // are used here.)
        assert_eq!(base_option_of(518, 0, 0), 0);
        assert_eq!(base_option_of(518, 0, 18), 1);
        assert_eq!(base_option_of(518, 0, 36), 2);
    }

    #[test]
    fn tile_19_options_use_the_waterfall_row() {
        // MapHelper.cs:2194-2203: `frameY / 18 == 48`.
        assert_eq!(base_option_of(19, 0, 864), 1);
        assert_eq!(base_option_of(19, 0, 0), 0);
    }

    #[test]
    fn tile_21_options_use_frame_column() {
        // MapHelper.cs:2228-2254: `switch (frameX / 36)`.
        assert_eq!(base_option_of(21, 0, 0), 0);
        assert_eq!(base_option_of(21, 36, 0), 1);
        assert_eq!(base_option_of(21, 108, 0), 2); // 3
        assert_eq!(base_option_of(21, 216, 0), 3); // 6
        assert_eq!(base_option_of(21, 396, 0), 4); // 11
    }

    #[test]
    fn tile_89_options_special_case() {
        // MapHelper.cs:2089-2104: `switch (frameX / 54)`.
        assert_eq!(base_option_of(89, 0, 0), 0);
        assert_eq!(base_option_of(89, 54, 0), 1); // default
        assert_eq!(base_option_of(89, 43 * 54, 0), 2); // case 43
    }

    #[test]
    fn tile_160_repeats_every_nine() {
        // MapHelper.cs:2105-2110: `(x + y) % 9`.
        let world = option_world();
        let tile = framed(160, 0, 0);
        assert_eq!(get_tile_base_option(4, 5, 160, &tile, &world), 0); // 9 % 9
        assert_eq!(get_tile_base_option(4, 6, 160, &tile, &world), 1); // 10 % 9
        assert_eq!(get_tile_base_option(2, 1, 160, &tile, &world), 3); // 3 % 9
    }

    #[test]
    fn tile_4_always_zero() {
        // MapHelper.cs:2218-2224: assigns 1 then unconditionally 0.
        assert_eq!(base_option_of(4, 0, 0), 0);
        assert_eq!(base_option_of(4, 999, 0), 0);
    }

    #[test]
    fn unknown_tile_is_zero() {
        // MapHelper.cs:3025-3029: default.
        assert_eq!(base_option_of(12345, 0, 0), 0);
    }

    #[test]
    fn zone_cases_without_scene_data_keep_the_source_defaults() {
        // Without a scene snapshot (the wrapper's `None`): 461 has no zone
        // flags, 530 has no influence and 80 finds no sand, so all stay 0.
        for kind in [461u16, 530, 80] {
            assert_eq!(base_option_of(kind, 1234, 567), 0, "type {kind}");
        }
        // 529's empty-influence arm still takes the source's beach check; a
        // world this small makes x outside the 380-tile beach band.
        assert_eq!(base_option_of(529, 1234, 567), 1);
    }

    #[test]
    fn get_tile_type_uses_the_option() {
        let mut world = World::new("test".into(), 20, 20);
        {
            let t = world.tile_mut(5, 5).unwrap();
            t.kind = 518;
            t.frame_y = 18; // frameY / 18 == 1
            t.flags |= FLAG_ACTIVE;
        }
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(mt.ty, color_table().tile_lookup[518] + 1);
    }

    #[test]
    fn e4_1_echo_blocks_are_hidden_from_the_map() {
        // `MapHelper.cs:1934,1939-1943`: an Echo-coated block returns with
        // `baseType = 0`, so the map falls through to the wall/background.
        let mut world = World::new("test".into(), 20, 20);
        {
            let t = world.tile_mut(5, 5).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
        }
        let map = blank_map(&world);
        // Control: a normal block maps at its tile colour type.
        let visible = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(visible.ty, color_table().tile_lookup[1]);

        world.set_invisible_block(5, 5, true);
        // A nonzero background override lets us see the fall-through.
        let hidden = create_map_tile(&world, &map, 5, 5, 200, 7);
        assert_eq!(hidden.ty, 7, "echo block must fall through to background");
        assert_eq!(hidden.light, 200, "background resets the ambient light");
    }

    #[test]
    fn e4_1_glow_coated_echo_block_does_not_force_full_light() {
        // `MapHelper.cs:1935`: `fullbrightBlock() && !flag`.
        let mut world = World::new("test".into(), 20, 20);
        {
            let t = world.tile_mut(5, 5).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE | FLAG_FULLBRIGHT;
        }
        let map = blank_map(&world);
        let glow = create_map_tile(&world, &map, 5, 5, 77, 0);
        assert_eq!(glow.light, 255, "a visible glow block forces full light");

        world.set_invisible_block(5, 5, true);
        let echo_glow = create_map_tile(&world, &map, 5, 5, 77, 7);
        assert_eq!(
            echo_glow.light, 77,
            "the echo coating must veto the fullbright force"
        );
    }

    #[test]
    fn e4_1_echo_and_glow_walls_follow_invisible_block_gates() {
        // `MapHelper.cs:1990-2004`: echo walls hide, glow walls force 255.
        let mut world = World::new("test".into(), 20, 20);
        world.tile_mut(5, 5).unwrap().wall = 1;
        let map = blank_map(&world);

        let normal = create_map_tile(&world, &map, 5, 5, 100, 7);
        assert_eq!(normal.ty, color_table().wall_lookup[1] as u16);
        assert_eq!(normal.light, 100);

        world.set_invisible_wall(5, 5, true);
        let hidden = create_map_tile(&world, &map, 5, 5, 100, 7);
        assert_eq!(hidden.ty, 7, "echo wall must fall through to background");

        world.set_invisible_wall(5, 5, false);
        world.set_fullbright_wall(5, 5, true);
        let glow = create_map_tile(&world, &map, 5, 5, 100, 7);
        assert_eq!(glow.light, 255, "a shown glow wall forces full light");

        world.set_invisible_wall(5, 5, true);
        let echo_glow = create_map_tile(&world, &map, 5, 5, 100, 7);
        assert_eq!(echo_glow.ty, 7, "echo wall must stay hidden");
        assert_eq!(
            echo_glow.light, 100,
            "the echo coating must veto the wall fullbright force"
        );
    }

    // ---- E4-4..E4-8 ----

    use crate::scene::SceneMetrics;

    fn scene_zones(corrupt: bool, crimson: bool, hallow: bool) -> SceneMetrics {
        let mut s = SceneMetrics::new();
        s.zone_corrupt = corrupt;
        s.zone_crimson = crimson;
        s.zone_hallow = hallow;
        s
    }

    fn world_with(kind: u16, x: i32, y: i32) -> World {
        let mut world = World::new("test".into(), 20, 20);
        let t = world.tile_mut(x, y).unwrap();
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        world
    }

    #[test]
    fn e4_4_mushroom_tree_trunk_uses_option_one() {
        // `MapHelper.cs:1946-1952`: `WorldGen.IsThisAMushroomTree(i,j)` ->
        // `baseOption = 1`, i.e. the trunk column's ground tile is 70
        // (`WorldGen.cs:63747-63750; case 70 at :63711-63712`).
        let mut world = world_with(5, 5, 5);
        world_with_ground(&mut world, 70);
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(mt.ty, color_table().tile_lookup[5] + 1);

        // A forest ground (2) leaves the trunk on option 0.
        let mut world = world_with(5, 5, 5);
        world_with_ground(&mut world, 2);
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(mt.ty, color_table().tile_lookup[5]);
    }

    fn world_with_ground(world: &mut World, ground: u16) {
        let t = world.tile_mut(5, 6).unwrap();
        t.kind = ground;
        t.flags |= FLAG_ACTIVE;
    }

    #[test]
    fn e4_5_sand_drip_reads_the_scene_zone_flags() {
        // `MapHelper.cs:2111-2124`: corrupt -> 1, crimson -> 2, hallow -> 3.
        let world = option_world();
        let tile = framed(461, 0, 0);
        let option = |s: &SceneMetrics| {
            get_tile_base_option_scene(5, 5, 461, &tile, &world, Some(s))
        };
        assert_eq!(option(&scene_zones(false, false, false)), 0);
        assert_eq!(option(&scene_zones(true, false, false)), 1);
        assert_eq!(option(&scene_zones(false, true, false)), 2);
        assert_eq!(option(&scene_zones(false, false, true)), 3);
        // The C# `else if` chain keeps corrupt first.
        assert_eq!(option(&scene_zones(true, true, true)), 1);
    }

    #[test]
    fn e4_6_cactus_reads_the_ground_sand() {
        // `MapHelper.cs:2125-2145`: `GetCactusType` -> evil 1 / pearl 2 /
        // crimson 3 (`WorldGen.cs:48153-48214`).
        let tile = framed(80, 0, 0);
        let option = |ground: u16| {
            let mut world = world_with(80, 5, 5);
            world_with_ground(&mut world, ground);
            get_tile_base_option_scene(5, 5, 80, &tile, &world, None)
        };
        assert_eq!(option(53), 0, "plain sand");
        assert_eq!(option(112), 1, "ebonsand");
        assert_eq!(option(116), 2, "pearlsand");
        assert_eq!(option(234), 3, "crimsand");
    }

    #[test]
    fn e4_7_sea_oats_and_oasis_plants_read_biome_influence() {
        // `MapHelper.cs:2146-2174` (529) and `:2175-2193` (530).
        let tile529 = framed(529, 0, 0);
        let option529 = |ground: Option<u16>, x: i32| {
            let mut world = World::new("test".into(), 1000, 100);
            if let Some(g) = ground {
                let t = world.tile_mut(x, 6).unwrap();
                t.kind = g;
                t.flags |= FLAG_ACTIVE;
            }
            get_tile_base_option_scene(x, 5, 529, &tile529, &world, None)
        };
        assert_eq!(option529(Some(23), 500), 4, "corrupt");
        assert_eq!(option529(Some(199), 500), 3, "crimson");
        assert_eq!(option529(Some(116), 500), 2, "hallow");
        assert_eq!(option529(None, 500), 0, "no influence inland");
        assert_eq!(option529(None, 5), 1, "beach arm");

        let tile530 = framed(530, 0, 0);
        let option530 = |ground: Option<u16>| {
            let mut world = World::new("test".into(), 20, 20);
            if let Some(g) = ground {
                let t = world.tile_mut(5, 7).unwrap();
                t.kind = g;
                t.flags |= FLAG_ACTIVE;
            }
            get_tile_base_option_scene(5, 5, 530, &tile530, &world, None)
        };
        assert_eq!(option530(None), 0);
        assert_eq!(option530(Some(23)), 3, "corrupt");
        assert_eq!(option530(Some(199)), 2, "crimson");
        assert_eq!(option530(Some(116)), 1, "hallow");
    }

    #[test]
    fn e4_3_scene_area_uses_proportional_snowiness() {
        // `MapHelper.cs:2065-2068`: inside `sceneArea` the background gradient
        // index is `(byte)(Clamp(sceneSnowiness,0,1) * 255f)`.
        let world = World::new("test".into(), 64, 2000); // surface 500, rock 900
        let map = blank_map(&world);
        let mut scene = SceneMetrics::new();
        scene.tile_center = (5, 600);
        scene.snow_tile_count = 3000; // half of SnowTileMax (6000)
        let mut light = 0;
        let ty = get_background_type(&world, &map, 5, 600, &mut light, Some(&scene));
        assert_eq!(ty, color_table().dirt_position + 127);

        // Clamp: above the max still saturates; zero stays zero.
        scene.snow_tile_count = 9000;
        let mut light = 0;
        let ty = get_background_type(&world, &map, 5, 600, &mut light, Some(&scene));
        assert_eq!(ty, color_table().dirt_position + 255);
        scene.snow_tile_count = 0;
        let mut light = 0;
        let ty = get_background_type(&world, &map, 5, 600, &mut light, Some(&scene));
        assert_eq!(ty, color_table().dirt_position);
    }

    #[test]
    fn e4_3_outside_the_scene_area_the_neighbour_scan_still_runs() {
        // `MapHelper.cs:2045-2064`: outside `sceneArea` the C# scans the map
        // window even when scene metrics exist. The coordinates stay inside
        // the world (the C# `Main.Map[k, l]` indexer has no bounds check, so
        // (5, 600) would throw `IndexOutOfRangeException` on `k = -31` before
        // testing anything; AUDIT 3 c3108).
        let world = World::new("test".into(), 128, 2000);
        let mut map = blank_map(&world);
        let mut scene = SceneMetrics::new();
        // `sceneArea` half-width is ZONE_SCAN_SIZE.0 / 2 == 84: left = 66,
        // so i = 40 is outside while its scan window k = 4..=64 is in bounds.
        scene.tile_center = (150, 600);
        scene.snow_tile_count = 6000;
        let mut light = 0;
        let ty = get_background_type(&world, &map, 40, 600, &mut light, Some(&scene));
        assert_eq!(ty, color_table().dirt_position);

        // A snow tile at one of the scan's sample points yields the hard 255
        // edge. `MapHelper.cs:2047-2051` walks `k = i-36 ..= i+30` and
        // `l = j-36 ..= j+30` in steps of 10: for (40, 600) the column samples
        // are k = 4, 14, 24, 34, 44, 54, 64 and the row samples are
        // l = 564, 574, 584, 594, 604, 614, 624 (l = 594 is one of them; the
        // last is 624). The map stores the PACKED type
        // (`MapHelper.snowTypes` = `tileLookup[147,161,162,163,164,200]`,
        // MapHelper.cs:1782-1788), not the raw tile id 147, so seed the packed
        // snow code.
        map[world.index(44, 594)] =
            MapTile::create(color_table().snow_types[0], 255, 0);
        let mut light = 0;
        let ty = get_background_type(&world, &map, 40, 600, &mut light, Some(&scene));
        assert_eq!(ty, color_table().dirt_position + 255);
    }

    #[test]
    fn e4_8_liquid_and_zero_colour_walls_keep_new_colour_zero() {
        // `MapHelper.cs:1995-1998` (liquid branch) and `:2005-2016` (the
        // zero-colour wall list): neither writes `wallColor`, so the caller's
        // `newColor = 0` survives even when the wall is painted.
        let mut world = World::new("test".into(), 20, 20);
        {
            let t = world.tile_mut(5, 5).unwrap();
            t.liquid = 200;
            t.wall = 1;
        }
        world.set_wall_paint(5, 5, 13);
        let map = blank_map(&world);
        let liquid = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(liquid.ty, color_table().liquid_position);
        assert_eq!(liquid.color(), 0, "the liquid branch leaves newColor 0");

        // Every wall in the C# zero-colour list (21/88/89/90/91/92/93/168/241)
        // has NO map-colour row: `array4[21]` is never assigned, so
        // `GetWallType` leaves baseType 0 and `CreateMapTile` falls through
        // to the background type (`MapHelper.cs:1917-1922`). The zero-colour
        // switch still clears newColor (`:2005-2017`).
        world.tile_mut(5, 5).unwrap().liquid = 0;
        world.tile_mut(5, 5).unwrap().wall = 21;
        let glass = create_map_tile(&world, &map, 5, 5, 255, 0);
        let mut bg_light = 255;
        let bg = get_background_type(&world, &map, 5, 5, &mut bg_light, None);
        assert_eq!(glass.ty, bg, "Glass has no map colour: background fallback");
        assert_eq!(glass.color(), 0, "zero-colour walls ignore wall paint");
    }

    #[test]
    fn e4_8_painted_wall_reads_the_world_wall_paint() {
        // `tile.wallColor()` is `World.extras`'s wall paint, independent of
        // the tile's block paint (`MapHelper.cs:2004`).
        let mut world = World::new("test".into(), 20, 20);
        world.tile_mut(5, 5).unwrap().wall = 1;
        world.tile_mut(5, 5).unwrap().set_paint(13); // block paint, not wall
        world.set_wall_paint(5, 5, 5);
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(mt.ty, color_table().wall_lookup[1] as u16);
        assert_eq!(mt.color(), 5, "wall paint, not the block paint");
    }
}
