//! The ocean pass family (M5-OCEAN): `Ocean Sand`, `Beaches` and
//! `Gravitating Sand` — the vanilla pre-carve sandifier, the ocean carve and
//! the sand settle, ported verbatim under the golden rule.
//!
//! Call graph of the family (all RNG from one `genRand`-class stream; here
//! each pass takes its own `pass_rng` stream, the per-pass re-seed model of
//! `WorldGenerator.cs:497`):
//!
//! ```text
//! OceanSand (WorldGen.cs:11614)  — wedge sand over both beach bands
//!   └── writes Main.tile[j,k].type = 53 only (no walls, no water)
//! BeachesAndOceanCleanup (:14958) — the ocean carve, anchors GenVars.shellStart*
//!   └── WorldGen.TuneOceanDepth (:27235)  — the per-column seafloor curve
//! GravitatingSandCleanup (:15209) — fills the air gaps the carve leaves
//!   └── WorldGen.SolidOrSlopedTile (:70745), Tile.ResetToType (Tile.cs:249)
//! ```
//!
//! The beach anchors (`leftBeachEnd`/`rightBeachStart`) come from the `Beaches`
//! stream's Reset draws (P1, terrain step — the first consumer) — the passes
//! read them from `GenVars` without redrawing.

use crate::tiledata as td;
use crate::tile::{
    LiquidKind, Tile, FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK, FLAG_LIQUID_HONEY,
    FLAG_LIQUID_LAVA, FLAG_LIQUID_SHIMMER,
};
use crate::world::World;
use super::biome_detail::empty_tile_check;
use super::noise::Rng;
use super::pipeline::GenVars;
use super::terrain::Layers;
use super::{TILE_HARDENED_SAND, TILE_SAND};

/// `GenVars.oceanWaterStartRandomMin`/`Max` (`GenVars.cs:112-114`, set in
/// Reset `WorldGen.cs:11196-11197`).
const OCEAN_WATER_START_MIN: i32 = 220;
const OCEAN_WATER_START_MAX: i32 = 260;
/// `GenVars.oceanWaterForcedJungleLength` (`GenVars.cs:116`, `WorldGen.cs:11198`):
/// the water start forced on the jungle-adjacent ocean (dungeonSide >= Right).
const OCEAN_WATER_FORCED_JUNGLE_LENGTH: i32 = 275;
/// The `int num = 50` padding shared by the two beach carve branches
/// (`WorldGen.cs:14898`).
const BEACH_PADDING: i32 = 50;
/// `TileID.Sets.Falling` (`TileID.cs:610`) — the tiles `GravitatingSandCleanup`
/// refills into the air gaps.
const FALLING: [u16; 11] = [53, 234, 112, 116, 224, 123, 330, 331, 332, 333, 495];

fn falling(kind: u16) -> bool {
    FALLING.contains(&kind)
}

/// Reads the three fields `Tile.BlockColorAndCoating` snapshots
/// (`Tile.cs:874-882`): paint colour (`Tile.meta` high bits), the Echo
/// (invisible) coating (`World.extras`) and the Glow (fullbright) coating
/// (`Tile.flags`).
#[inline]
fn coating_at(world: &World, x: i32, y: i32) -> (u8, bool, bool) {
    let t = &world.tiles[world.index(x, y)];
    (t.paint(), t.fullbright_block(), world.invisible_block(x, y))
}

/// The write half of `Tile.UseBlockColors`/`CopyPaintAndCoating`
/// (`Tile.cs:867-897`): apply a `coating_at` snapshot to another cell.
#[inline]
fn apply_coating(world: &mut World, x: i32, y: i32, coating: (u8, bool, bool)) {
    let idx = world.index(x, y);
    {
        let t = &mut world.tiles[idx];
        t.set_paint(coating.0);
        if coating.1 {
            t.flags |= FLAG_FULLBRIGHT;
        } else {
            t.flags &= !FLAG_FULLBRIGHT;
        }
    }
    world.set_invisible_block(x, y, coating.2);
}

/// `Tile.Clear(TileDataType.Tile | TileDataType.TilePaint |
/// TileDataType.Slope)` (`Tile.cs:744-790`): the pre-dispatch clear
/// `PlaceTile` runs on an inactive target (`WorldGen.cs:60070-60073`).
/// `Tile` zeroes kind/active/frames, `TilePaint` clears the paint colour and
/// the Glow/Echo coatings (`ClearBlockPaintAndCoating`, `Tile.cs:904-909`),
/// `Slope` clears slope and halfBrick (`Tile.cs:773-777`). The wall, liquid,
/// wiring and the actuator/`inActive` bits survive.
#[inline]
pub(crate) fn clear_place_tile_target(world: &mut World, x: i32, y: i32) {
    let idx = world.index(x, y);
    {
        let t = &mut world.tiles[idx];
        t.kind = 0;
        t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | FLAG_FULLBRIGHT);
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_slope(0);
        t.set_paint(0);
    }
    world.set_invisible_block(x, y, false);
}

/// `WorldGen.SolidOrSlopedTile(Tile, includePlatforms: false)`
/// (`WorldGen.cs:70745-70784`): active, `tileSolid`, not `tileSolidTop` and
/// not wired-inactive (`!tile.inActive()`).
#[inline]
fn solid_or_sloped(t: &Tile) -> bool {
    t.active()
        && (t.kind as usize) < td::TILE_COUNT
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.inactive()
}

/// `Ocean Sand` (`WorldGen.cs:11614-11721`). The per-iteration `num` draw and
/// the `i == 1` full-draw `continue` are RNG-burn quirks of the original —
/// ported verbatim: the middle iteration draws `num`, `num2`, the extra
/// `next(20,40) * num3`, the two `Next(3)` doubles and `continue`s.
/// `Main.maxTilesX` is `world.width`; `Main.worldSurface`/`rockLayer` the
/// layer anchors.
pub(crate) fn ocean_sand(
    world: &mut World,
    gv: &mut GenVars,
    layers: &super::terrain::Layers,
    rng: &mut Rng,
) {
    let (left_beach_end, right_beach_start) = (gv.left_beach_end, gv.right_beach_start);
    let (world_surface, rock_layer) = (layers.world_surface, layers.rock_layer);
    let (max_x, max_y) = (world.width, world.height);
    // `:11655`: the bound is a `double` comparison — an odd
    // `worldSurface + rockLayer` scans one row further than a truncated int.
    let mid_scan = (world_surface + rock_layer) / 2.0;

    for i in 0..3 {
        // The centre draw, re-rolled while inside (0.4, 0.6)·maxTilesX
        // (`WorldGen.cs:11622-11626`) — drawn but unused for i == 0 / 2.
        // The C# compares the int `num` against the double products, so the
        // bounds must not be truncated to i32.
        let mut num = rng.range(0, max_x);
        let lo = max_x as f64 * 0.4;
        let hi = max_x as f64 * 0.6;
        while (num as f64) > lo && (num as f64) < hi {
            num = rng.range(0, max_x);
        }
        let mut num2 = rng.range(35, 90);
        if i == 1 {
            let num3 = max_x as f64 / 4200.0;
            num2 += (rng.range(20, 40) as f64 * num3) as i32;
        }
        if rng.chance(3) {
            num2 *= 2;
        }
        if i == 1 {
            num2 *= 2;
        }
        let num4 = num - num2;
        let mut num2 = rng.range(35, 90);
        if rng.chance(3) {
            num2 *= 2;
        }
        if i == 1 {
            num2 *= 2;
        }
        let num5 = num + num2;
        let num4 = if num4 < 0 { 0 } else { num4 };
        let num5 = if num5 > max_x { max_x } else { num5 };
        // The edge bands replace the drawn centre (`:11626-11639`); i == 1
        // burns its draws and continues (the middle-band branch never runs).
        let (num4, num5) = match i {
            0 => (0, left_beach_end.min(max_x).max(0)),
            2 => (right_beach_start.min(max_x).max(0), max_x),
            _ => continue,
        };
        let mut num6 = rng.range(50, 100);
        for j in num4..num5 {
            if rng.chance(2) {
                num6 += rng.range(-1, 2);
                if num6 < 50 {
                    num6 = 50;
                }
                if num6 > 200 {
                    num6 = 200;
                }
            }
            // The k-scan (`Main.tile[j, k].active()`) stops at the first
            // active tile, bounded by the mid-line (`:11655-11657`).
            let mut k = 0;
            while (k as f64) < mid_scan && !world.tile(j, k).is_some_and(|t| t.active()) {
                k += 1;
            }
            if (k as f64) >= mid_scan {
                continue;
            }
            let is_mid = j == (num4 + num5) / 2;
            if is_mid && rng.chance(6) {
                // `GenVars.PyrX/PyrY[numPyr]` (`:11695-11697`), the arrays
                // sized at their FINAL capacity `new int[random + 3]`
                // (`:11570`). The Dunes step already appended its anchors, so
                // `numPyr` sits at the vector's length: grow the slot arrays
                // before the append instead of dropping the anchor.
                let n = gv.num_pyr;
                if (n as usize) >= gv.pyr_x.len() {
                    gv.pyr_x.resize(n as usize + 4, 0);
                    gv.pyr_y.resize(n as usize + 4, 0);
                }
                gv.pyr_x[n as usize] = j;
                gv.pyr_y[n as usize] = k;
                gv.num_pyr = n + 1;
            }
            let mut num7 = num6;
            if j - num4 < num7 {
                num7 = j - num4;
            }
            if num5 - j < num7 {
                num7 = num5 - j;
            }
            num7 += rng.range(0, 5);
            for l in k..k + num7 {
                // Two `Next(5)` draws per tile-iteration (`:11677`).
                if j > num4 + rng.range(0, 5) && j < num5 - rng.range(0, 5) {
                    let idx = world.index(j, l);
                    world.tiles[idx].kind = TILE_SAND;
                }
            }
        }
    }
}

/// `WorldGen.TuneOceanDepth` (`WorldGen.cs:27235-27369`): the per-column
/// seafloor depth increment — one `genRand.Next(10, 20)` draw, scaled by the
/// column-count factor table. The garden-variety curve falls 0.2 → 0.001
/// then rises to 0.1; the `floridaStyle` curve is the mirror (0.001 → 0.6).
///
/// A1-7: the C# draws `Next(10, 20)` **inside** every taken branch
/// (`:26966`…`:27091`); `count >= 255` matches no branch and draws nothing.
/// The old port drew once before the table, burning an extra word on a future
/// large-ocean caller.
pub(crate) fn tune_ocean_depth(count: i32, mut depth: f64, florida_style: bool, rng: &mut Rng) -> f64 {
    let factor = if !florida_style {
        if count < 3 {
            0.2
        } else if count < 6 {
            0.15
        } else if count < 9 {
            0.1
        } else if count < 15 {
            0.07
        } else if count < 50 {
            0.05
        } else if count < 75 {
            0.04
        } else if count < 100 {
            0.03
        } else if count < 125 {
            0.02
        } else if count < 150 {
            0.01
        } else if count < 175 {
            0.005
        } else if count < 200 {
            0.001
        } else if count < 230 {
            0.01
        } else if count < 235 {
            0.05
        } else if count < 240 {
            0.1
        } else if count < 245 {
            0.05
        } else if count < 255 {
            0.01
        } else {
            return depth;
        }
    } else if count < 3 {
        0.001
    } else if count < 6 {
        0.002
    } else if count < 9 {
        0.004
    } else if count < 15 {
        0.007
    } else if count < 50 {
        0.01
    } else if count < 75 {
        0.014
    } else if count < 100 {
        0.019
    } else if count < 125 {
        0.027
    } else if count < 150 {
        0.038
    } else if count < 175 {
        0.052
    } else if count < 200 {
        0.08
    } else if count < 230 {
        0.12
    } else if count < 235 {
        0.16
    } else if count < 240 {
        0.27
    } else if count < 245 {
        0.43
    } else if count < 255 {
        0.6
    } else {
        return depth;
    };
    depth += rng.range(10, 20) as f64 * factor;
    depth
}

/// The left-ocean carve (`WorldGen.cs:14917-14980`): one column of the
/// `for (i == 0)` branch. Returns the water surface row.
fn carve_left(
    world: &mut World,
    gv: &mut GenVars,
    num3: i32,
    florida_style: bool,
    rng: &mut Rng,
) -> i32 {
    let (max_x, max_y) = (world.width, world.height);
    // `for (j = 0; !Main.tile[num3 - 1, j].active(); j++)` (`:14934-14937`)
    let mut j = 0;
    while j < max_y && !world.tile(num3 - 1, j).is_some_and(|t| t.active()) {
        j += 1;
    }
    gv.shell_start_y_left = j;
    j += rng.range(1, 5);
    let mut num6 = 1.0f64;
    let mut num5 = 0i32;
    let mut num8 = num3 - 1;
    while num8 >= 0 {
        // `num6` is the seafloor depth from the water surface; the last 30
        // edge columns drop linearly (`:14943-14951`).
        if num8 > 30 {
            num5 += 1;
            num6 = tune_ocean_depth(num5, num6, florida_style, rng);
        } else {
            num6 += 1.0;
        }
        carve_column(world, gv, num8, j, num6, rng, true);
        num8 -= 1;
    }
    j
}

/// The right-ocean carve (`WorldGen.cs:14981-15044`): the mirror branch.
/// Returns the water surface row.
fn carve_right(
    world: &mut World,
    gv: &mut GenVars,
    num2: i32,
    florida_style: bool,
    rng: &mut Rng,
) -> i32 {
    let (max_x, max_y) = (world.width, world.height);
    // `for (l = 0; !Main.tile[num2, l].active(); l++)` (`:15001-15003`) — the
    // scan column is `num2` itself here (the left branch scans `num3 - 1`).
    let mut l = 0;
    while l < max_y && !world.tile(num2, l).is_some_and(|t| t.active()) {
        l += 1;
    }
    gv.shell_start_x_right = 0;
    gv.shell_start_y_right = l;
    l += rng.range(1, 5);
    let mut num11 = 1.0f64;
    let mut num12 = 0i32;
    let mut m = num2;
    while m < max_x {
        if m < max_x - 30 {
            num12 += 1;
            num11 = tune_ocean_depth(num12, num11, florida_style, rng);
        } else {
            num11 += 1.0;
        }
        carve_column(world, gv, m, l, num11, rng, false);
        m += 1;
    }
    l
}

/// One carved column of either branch (`:14952-14979` / `:15014-15043`):
/// the air/water/sand prism with the `liquid = 127` surface row and the
/// `shellStartX*` first-column record.
fn carve_column(
    world: &mut World,
    gv: &mut GenVars,
    x: i32,
    j: i32,
    depth: f64,
    rng: &mut Rng,
    left: bool,
) {
    let max_y = world.height;
    let num9 = rng.range(15, 20);
    // `for (k = 0; k < j + depth + num9; k++)` — the comparison is double in
    // C# (`(double)k < (double)j + num6 + (double)num9`).
    let mut k = 0;
    while (k as f64) < j as f64 + depth + num9 as f64 {
        if (k as f64) < j as f64 + depth * 0.75 - 3.0 {
            let idx = world.index(x, k);
            world.tiles[idx].flags &= !FLAG_ACTIVE;
            if k > j {
                world.tiles[idx].liquid = 255;
                // `liquidType(0)` (`Tile.cs:216-222`): the water type clears
                // every liquid-type flag.
                world.tiles[idx].flags &= !(FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER);
            } else if k == j {
                world.tiles[idx].liquid = 127;
                let anchor = if left { &mut gv.shell_start_x_left } else { &mut gv.shell_start_x_right };
                if *anchor == 0 {
                    *anchor = x;
                }
            }
        } else if k > j {
            let idx = world.index(x, k);
            world.tiles[idx].kind = TILE_SAND;
            world.tiles[idx].flags |= FLAG_ACTIVE;
        }
        let idx = world.index(x, k);
        world.tiles[idx].wall = 0;
        k += 1;
    }
    let _ = max_y;
}

/// `Beaches` / `BeachesAndOceanCleanup` (`WorldGen.cs:14958-15208`): the
/// ocean carve on both sides. The `floridaStyle`/`floridaStyle2` flags come
/// from the shared `Next(4)`/`Next(2)` opener; the forced 275 water start
/// follows the DRAWN dungeon side — the left ocean is forced when the
/// dungeon is at or right of it (`:14992-14995`) and the right ocean is
/// forced when it is at or left (`:15056-15059`).
pub(crate) fn beaches(world: &mut World, gv: &mut GenVars, rng: &mut Rng) {
    let max_x = world.width;
    // `GenVars.CurrentDungeonGenVars.dungeonSide` — the Reset coin
    // (`WorldGen.cs:11344`, stored on the `GenVars`).
    let side_left = gv.dungeon_side_left;
    // The opener (`:14902-14912`).
    let (florida_style, florida_style2) = if rng.chance(4) {
        if rng.chance(2) {
            (true, false)
        } else {
            (false, true)
        }
    } else {
        (false, false)
    };
    for i in 0..2 {
        if i == 0 {
            // `num3 = Next(220, 260)`, forced to 275 when the dungeon side
            // is at or right of this ocean, then capped at
            // `leftBeachEnd - 50` (`:14991-15000`).
            let mut num3 = rng.range(OCEAN_WATER_START_MIN, OCEAN_WATER_START_MAX);
            // `:14992`: `dungeonSide >= DungeonSide.Right` — the draw above
            // is burned either way.
            if !side_left {
                num3 = OCEAN_WATER_FORCED_JUNGLE_LENGTH;
            }
            let num4 = gv.left_beach_end - BEACH_PADDING;
            if num3 > num4 {
                num3 = num4;
            }
            carve_left(world, gv, num3, florida_style, rng);
        } else {
            // `num2 = maxTilesX - Next(220, 260)`, forced to
            // `maxTilesX - 275` when the dungeon is at or left of this ocean
            // (`:15054-15059`), then raised to `rightBeachStart + 50`
            // (`:15060-15064`).
            let mut num2 = max_x - rng.range(OCEAN_WATER_START_MIN, OCEAN_WATER_START_MAX);
            // `:15056`: `dungeonSide <= DungeonSide.Left`.
            if side_left {
                num2 = max_x - OCEAN_WATER_FORCED_JUNGLE_LENGTH;
            }
            let num10 = gv.right_beach_start + BEACH_PADDING;
            if num2 < num10 {
                num2 = num10;
            }
            carve_right(world, gv, num2, florida_style2, rng);
        }
    }
}

/// `Tile.ResetToType` (`Tile.cs:249-259`): liquid 0, `sTileHeader = 32` (the
/// active bit alone — the liquid amount/type and the slope bits in
/// `sTileHeader` all clear), the paint/colored headers 0, `bTileHeader2`/
/// `bTileHeader3` 0 (the wall frame, `Tile.cs:454-462`), frames 0, type set.
/// The `World`-side paint/coatings/wires (`extras`, `wires`) are not reachable
/// from a bare `Tile`; callers that own the `World` clear them alongside.
pub(crate) fn reset_to_type(t: &mut Tile, kind: u16) {
    t.liquid = 0;
    t.flags = FLAG_ACTIVE;
    t.meta = 0;
    t.frame_x = 0;
    t.frame_y = 0;
    t.wall_frame = 0;
    t.kind = kind;
}

/// `GravitatingSandCleanup` (`WorldGen.cs:15209-15238`): every column,
/// bottom-up, refills the air gaps under a falling tile with the falling
/// tile above (`Main.tile[i, j].ResetToType(type)`, `:15229`). `num2 <
/// (int)Main.worldSurface` is the surface cutoff.
pub(crate) fn gravitating_sand(world: &mut World, world_surface: f64) {
    let height = world.height as i32;
    let surface = world_surface as i32;
    for i in 0..world.width {
        let mut flag = false;
        let mut num = 0i32;
        let mut num2 = height - 1;
        while num2 > 0 {
            let t = &world.tiles[world.index(i, num2)];
            if solid_or_sloped(t) {
                let kind = t.kind;
                if flag && num2 < surface && num2 != num - 1 && falling(kind) {
                    let mut j = num2;
                    while j < num {
                        let idx = world.index(i, j);
                        reset_to_type(&mut world.tiles[idx], kind);
                        // `Tile.ResetToType` zeroes every header (`Tile.cs:249-259`):
                        // the World-side extras (wall paint, Echo/Glow), the frame
                        // numbers and the four wire colours clear with the bare tile.
                        world.set_extras_at(idx, 0);
                        world.set_frame_number(idx, 0);
                        world.set_wall_frame_number(idx, 0);
                        for color in [
                            crate::wiring::WireColor::Red,
                            crate::wiring::WireColor::Blue,
                            crate::wiring::WireColor::Green,
                            crate::wiring::WireColor::Yellow,
                        ] {
                            world.wires.set(i, j, color, false);
                        }
                        j += 1;
                    }
                }
                flag = true;
                num = num2;
            }
            num2 -= 1;
        }
    }
}

// --- Create Ocean Caves (the faithful walker) ---------------------------------

/// `WorldGen.beachDistance` (`WorldGen.cs:4058`) — the
/// dungeon-side ocean caves only run in the outer band. Shared with the
/// Water Chests scatter's trySlope beach test (W4-c33).
pub(crate) const BEACH_DISTANCE: i32 = 380;
/// `GenVars.maxOceanCaveTreasure` (`GenVars.cs:440`, readonly 2).
const MAX_OCEAN_CAVE_TREASURE: i32 = 2;
/// The carve sentinel — `num = 264` (`WorldGen.cs:76471`): an inert type id
/// used purely as the "already carved" marker in the ring's `type != num`
/// test (`:76546`). 264 is `SapphireGemspark` in this decompile
/// (`TileID.cs:1157`), chosen by the original only for being an inactive
/// marker value.
const OCEAN_CAVE_CARVED: u16 = 264;
/// `badOceanCaveTiles`' protected tiles (`WorldGen.cs:76443-76450`):
/// ebonstone 25 / crimstone 203 / altar 26 / shadow orb 31 plus the dungeon
/// bricks `Main.tileDungeon` {41, 43, 44, 677, 678, 679} (`Main.cs:7992-7998`).
const BAD_OCEAN_CAVE_TILES: [u16; 10] = [25, 203, 26, 31, 41, 43, 44, 677, 678, 679];
/// `badOceanCaveTiles`' protected walls (`:76443-76450`): grass wall 3 / blue
/// wall 83 plus `Main.wallDungeon` {7, 8, 9, 94, 95, 96, 97, 98, 99}
/// (`Main.cs:10598-10606`).
const BAD_OCEAN_CAVE_WALLS: [u16; 11] = [3, 83, 7, 8, 9, 94, 95, 96, 97, 98, 99];

fn bad_ocean_cave_tiles(world: &World, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return true;
    }
    let t = world.tile(x, y).unwrap();
    BAD_OCEAN_CAVE_WALLS.contains(&t.wall) || BAD_OCEAN_CAVE_TILES.contains(&t.kind)
}

/// `WorldGen.SolidTile(Tile)` (`WorldGen.cs:69957-69970`): nactive (active and
/// not wired-inactive), `tileSolid` and not `tileSolidTop`, not a half brick,
/// no slope.
#[inline]
fn solid_tile(t: &Tile) -> bool {
    t.active()
        && !t.inactive()
        && (t.kind as usize) < td::TILE_COUNT
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// [`solid_tile`] with the live `Main.tileSolid` table (`A06-0015`).
#[inline]
fn solid_tile_live(world: &World, t: &Tile) -> bool {
    world.tile_solid_live(t.kind) && solid_tile(t)
}

/// `Utils.Clamp` (`Utils.cs`): the standard three-argument clamp.
#[inline]
fn clampf(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// The treasure slot writer — `GenVars.oceanCaveTreasure[numOceanCaveTreasure]`
/// (`WorldGen.cs:77550-77551`), with the wrap-at-2 counter (`:77499-77502`).
fn record_cave_treasure(gv: &mut GenVars, x: i32, y: i32) {
    let idx = gv.num_ocean_cave_treasure;
    if idx >= MAX_OCEAN_CAVE_TREASURE {
        gv.num_ocean_cave_treasure = 0;
    }
    let slot = &mut gv.ocean_cave_treasure[gv.num_ocean_cave_treasure as usize];
    slot.0 = x;
    slot.1 = y;
}

/// The sand stalactite column the walker grows under its centre
/// (`WorldGen.cs:76566-76629`).
#[allow(clippy::too_many_arguments)]
fn cave_column(
    world: &mut World,
    k: i32,
    l: i32,
    depth: i32,
    hardened: i32,
    half_width: i32,
    right: bool,
    rng: &mut Rng,
) {
    let (num15, num16) = if right {
        (k, k + half_width)
    } else {
        (k - half_width, k)
    };
    for m in num15..=num16 {
        let mut n = l;
        while n < l + depth && !bad_ocean_cave_tiles(world, m, n) {
            if n > l + hardened {
                let idx = world.index(m, n);
                if solid_tile_live(world, &world.tiles[idx]) && world.tiles[idx].kind != TILE_SAND {
                    break;
                }
                world.tiles[idx].kind = TILE_HARDENED_SAND;
            } else {
                let idx = world.index(m, n);
                world.tiles[idx].kind = TILE_SAND;
            }
            let idx = world.index(m, n);
            world.tiles[idx].flags |= FLAG_ACTIVE;
            if rng.chance(3) {
                let i = world.index(m - 1, n);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
            if rng.chance(3) {
                let i = world.index(m + 1, n);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
            n += 1;
        }
    }
}

/// `DungeonUtils.InAnyPotentialDungeonBounds(x, y, fluff)` (`DungeonUtils.cs:
/// 2135-2154`, `inner: false`): true when any dual dungeon's outer potential
/// bounds contains the cell (with the fluff inflation).
fn in_any_potential_dungeon_bounds(gv: &GenVars, x: i32, y: i32, fluff: i32) -> bool {
    gv.dual_dungeons.as_ref().is_some_and(|dual| {
        dual.dungeons
            .iter()
            .any(|d| d.outer.contains_with_fluff(x, y, fluff))
    })
}

/// `WorldGen.oceanCave(i, j)` (`WorldGen.cs:77456-77720`): the ocean cave
/// walker — the direction/budget steer, the shrinking ellipse disc with the
/// sand/hardened-sand ring on the outward half, the dual-dungeon shrink arm
/// (`:77577-77580`), the centre stalactite column, the water fill and the
/// 5-wide water shaft, the treasure anchors.
pub(crate) fn ocean_cave(
    world: &mut World,
    gv: &mut GenVars,
    layers: &Layers,
    i: i32,
    j: i32,
    rng: &mut Rng,
) {
    if gv.num_ocean_cave_treasure >= MAX_OCEAN_CAVE_TREASURE {
        gv.num_ocean_cave_treasure = 0;
    }
    let (max_x, max_y) = (world.width, world.height);
    let (world_surface, rock_layer) = (layers.world_surface, layers.rock_layer);
    let (mut x, mut y) = (i as f64, j as f64);
    let (mut vel_x, mut vel_y) = if i < max_x / 2 {
        (0.25 + rng.next_f64() * 0.25, 0.0)
    } else {
        (-0.35 - rng.next_f64() * 0.5, 0.0)
    };
    vel_y = 0.4 + rng.next_f64() * 0.25;
    let mut num4 = rng.range(17, 25) as f64;
    let mut num5 = rng.range(600, 800) as f64;
    let num6 = 4.0f64;
    let mut flag = true;
    let mut flag2 = false;
    while num4 > num6 && num5 > 0.0 {
        let mut flag3 = true;
        let mut flag4 = true;
        let mut flag5 = true;
        // The landmass-band shrink (`:77529-77533`).
        if flag2 || (x > (BEACH_DISTANCE - 50) as f64 && x < (max_x - BEACH_DISTANCE + 50) as f64) {
            num4 *= 0.96;
            num5 *= 0.96;
        }
        if num4 < num6 + 2.0 || num5 < 20.0 {
            flag5 = false;
        }
        if flag {
            num4 -= 0.01 + rng.next_f64() * 0.01;
            num5 -= 0.5;
        } else {
            num4 -= 0.02 + rng.next_f64() * 0.02;
            num5 -= 1.0;
        }
        if flag5 {
            record_cave_treasure(gv, x as i32, y as i32);
        }
        // The ellipse box, clamped (`:76508-76527`).
        let num7 = ((x - num4 * 3.0) as i32).max(1);
        let num8 = ((x + num4 * 3.0) as i32).min(max_x - 1);
        let num9 = ((y - num4 * 3.0) as i32).max(1);
        let num10 = ((y + num4 * 3.0) as i32).min(max_y - 1);
        let mut k = num7;
        while k < num8 {
            let mut l = num9;
            while l < num10 {
                // `:77577-77580`: once the box touches any dual dungeon's
                // outer potential bounds (fluff 5), the shrink arm stays on
                // for the rest of the walk.
                if !flag2 && in_any_potential_dungeon_bounds(gv, k, l, 5) {
                    flag2 = true;
                }
                if bad_ocean_cave_tiles(world, k, l) {
                    l += 1;
                    continue;
                }
                let num11 = ((k as f64 - x).abs().powi(2) + (l as f64 - y).abs().powi(2)).sqrt();
                if flag5 && num11 < num4 * 0.5 + 1.0 {
                    // The carve: inactive + sentinel type.
                    let idx = world.index(k, l);
                    world.tiles[idx].kind = OCEAN_CAVE_CARVED;
                    world.tiles[idx].flags &= !FLAG_ACTIVE;
                } else if num11 < num4 * 1.5 + 1.0 && world.tile(k, l).unwrap().kind != OCEAN_CAVE_CARVED {
                    if (l as f64) < y {
                        // The outward upper half (`:76548-76564`).
                        if (vel_x < 0.0 && (k as f64) < x) || (vel_x > 0.0 && (k as f64) > x) {
                            let idx = world.index(k, l);
                            if num11 < num4 * 1.1 + 1.0 {
                                world.tiles[idx].kind = TILE_HARDENED_SAND;
                                if world.tiles[idx].liquid == 255 {
                                    world.tiles[idx].wall = 0;
                                }
                            } else if world.tiles[idx].kind != TILE_HARDENED_SAND {
                                world.tiles[idx].kind = TILE_SAND;
                            }
                        }
                    } else if (vel_x < 0.0 && k < i) || (vel_x > 0.0 && k > i) {
                        // The lower half, anchored at the ORIGINAL `i`
                        // (`:76566`) — the walker's steered x is NOT used here.
                        let idx = world.index(k, l);
                        if world.tiles[idx].liquid == 255 {
                            world.tiles[idx].wall = 0;
                        }
                        world.tiles[idx].kind = TILE_SAND;
                        world.tiles[idx].flags |= FLAG_ACTIVE;
                        if k == x as i32 && flag3 {
                            flag3 = false;
                            let num12 = 50 + rng.range(0, 3);
                            let num13 = 43 + rng.range(0, 3);
                            let num14 = 20 + rng.range(0, 3);
                            // `WorldGen.cs:76579-76599`: the column RANGE is
                            // built from the UNSCALED `num14`; only the depth
                            // and the hardened offset are rescaled.
                            let column_half = num14;
                            let (num12, num13, num14) = if num5 < 100.0 {
                                let f = num5 / 100.0;
                                ((num12 as f64 * f) as i32, (num13 as f64 * f) as i32, (num14 as f64 * f) as i32)
                            } else {
                                (num12, num13, num14)
                            };
                            let (num12, num13, num14) = if num4 < num6 + 5.0 {
                                let f = (num4 - num6) / 5.0;
                                ((num12 as f64 * f) as i32, (num13 as f64 * f) as i32, (num14 as f64 * f) as i32)
                            } else {
                                (num12, num13, num14)
                            };
                            cave_column(
                                world,
                                k,
                                l,
                                num12,
                                num13,
                                column_half,
                                vel_x > 0.0,
                                rng,
                            );
                        }
                    }
                }
                // The ring water (`:76632-76636`).
                if num11 < num4 * 1.3 + 1.0 && l > j - 10 {
                    let idx = world.index(k, l);
                    world.tiles[idx].liquid = 255;
                    world.tiles[idx].flags &= !(FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER);
                }
                // The vertical water shaft (`:76637-76654`).
                if flag4 && k == x as i32 && (l as f64) > y {
                    flag4 = false;
                    let half = 2i32;
                    for num20 in k - half..=k + half {
                        for num21 in l..l + 100 {
                            if !bad_ocean_cave_tiles(world, num20, num21) {
                                let idx = world.index(num20, num21);
                                world.tiles[idx].liquid = 255;
                                world.tiles[idx].flags &= !(FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER);
                            }
                        }
                    }
                }
                l += 1;
            }
            k += 1;
        }
        // The step and the steer (`:76657-76702`).
        x += vel_x;
        y += vel_y;
        vel_x += rng.next_f64() * 0.1 - 0.05;
        vel_y += rng.next_f64() * 0.1 - 0.05;
        if flag {
            if y > (world_surface * 2.0 + rock_layer) / 3.0 && y > (j + 30) as f64 {
                flag = false;
            }
            vel_y = clampf(vel_y, 0.35, 1.0);
        } else {
            if x < (max_x / 2) as f64 {
                if vel_x < 0.5 {
                    vel_x += 0.02;
                }
            } else if vel_x > -0.5 {
                vel_x -= 0.02;
            }
            if !flag5 {
                if vel_y < 0.0 {
                    vel_y *= 0.95;
                }
                vel_y += 0.04;
            } else if y < (world_surface * 4.0 + rock_layer) / 5.0 {
                if vel_y < 0.0 {
                    vel_y *= 0.97;
                }
                vel_y += 0.02;
            } else if vel_y > -0.1 {
                vel_y *= 0.99;
                vel_y -= 0.01;
            }
            vel_y = clampf(vel_y, -1.0, 1.0);
        }
        if x < (max_x / 2) as f64 {
            vel_x = clampf(vel_x, 0.1, 1.0);
        } else {
            vel_x = clampf(vel_x, -1.0, -0.1);
        }
    }
    gv.num_ocean_cave_treasure += 1;
}

/// `Create Ocean Caves` (`WorldGen.cs:15239-15266`): the wrapper — the
/// per-side dungeon-side gate, the `Next(maxValue)` roll, the anchor scan and
/// the walker. The gate is `(i != 0 || dungeonSide < Right) &&
/// (i != 1 || dungeonSide > Left)` (`:15250`): the LEFT ocean runs only when
/// the drawn dungeon side is Left, the RIGHT one only when it is Right.
pub(crate) fn ocean_caves(
    world: &mut World,
    gv: &mut GenVars,
    layers: &Layers,
    rng: &mut Rng,
) -> bool {
    // `GenVars.CurrentDungeonGenVars.dungeonSide` — the Reset coin.
    let side_left = gv.dungeon_side_left;
    // True when a side took the `:15250` branch and the C# wrote
    // `progress.Message = Lang.gen[90].Value` (`:15252`).
    let mut wrote_message = false;
    // `maxValue = 3` (remix 2).
    for i in 0..2 {
        // `:15250`: `i != 0 || dungeonSide < Right` and
        // `i != 1 || dungeonSide > Left`. The roll below short-circuits on
        // the false arm, so a skipped side draws nothing.
        let side_ok = if i == 0 { side_left } else { !side_left };
        if !side_ok {
            continue;
        }
        // `WorldGen.cs:15243-15250`: `maxValue = 3` (2 on remix); the gate is
        // `Next(maxValue)==0 || drunk || tenthAnniversary`.
        let max_value = if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
            2
        } else {
            3
        };
        let roll = rng.chance(max_value);
        let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
        let tenth = world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        if !(roll || drunk || tenth) {
            continue;
        }
        wrote_message = true;
        // `WorldGen.cs:15253-15257`: the `Next(55,95)` is drawn FIRST (even on
        // the right side, where the second draw overwrites it).
        let mut num = rng.range(55, 95);
        if i == 1 {
            num = rng.range(world.width - 95, world.width - 55);
        }
        // The anchor scan (`:15258-15261`): the first active tile down.
        let mut j = 0;
        while j < world.height - 4 && !world.tile(num, j).is_some_and(|t| t.active()) {
            j += 1;
        }
        ocean_cave(world, gv, layers, num, j, rng);
    }
    wrote_message
}

// --- Remove Water From Sand / Shell Piles / Water Plants ----------------------

/// The sand-family types `RemoveSurfaceWaterAboveSand` clears above
/// (`WorldGen.cs:16318`): sand 53, sandstone 396, hardened sand 397,
/// fossil? — 404 DesertFossil, 407 the silt-ish variant, 151 mud.
const WATER_ABOVE_SAND_TYPES: [u16; 6] = [53, 396, 397, 404, 407, 151];
/// `WorldGen.beachDistance`'s inland exclusion: the pass runs over
/// `[400, maxTilesX - 400)` (`WorldGen.cs:16311`) — the oceans are
/// deliberately untouched.
const REMOVE_WATER_MARGIN: i32 = 400;

/// `Remove Water From Sand` / `RemoveSurfaceWaterAboveSand`
/// (`WorldGen.cs:16306-16337`): the inland sand columns lose the stray water
/// above them (a settling step after the caves) — the oceans (the outer 400
/// columns per side, `:16311`) are excluded by design. The C# tail mutation
/// `Main.tileSolid[192] = true` (`:16335`, `TileID.LeafBlock`) rides the live
/// `World::tile_solid_192` slot (the `tiledata::TILE_SOLID` table stays
/// static). Full C# lifecycle (a01-s42-5, audit 4 c31078): `false` at the
/// end of Living Trees (`:15800`), `true` here (`:16335`), `false` at the
/// end of Smooth World (`:16708`), `true` at the end of Piles (`:19609`).
/// The worldgen solid readers of the two non-solid windows consult that slot.
pub(crate) fn remove_water_from_sand(world: &mut World, world_surface: f64) {
    // `:16335` — `Main.tileSolid[192] = true` (Living Trees cleared it at
    // `:15800`; SmoothWorld clears it again at `:16708`).
    world.tile_solid_192 = true;
    let (max_x, max_y) = (world.width, world.height);
    let surface = world_surface as i32;
    for i in REMOVE_WATER_MARGIN..max_x - REMOVE_WATER_MARGIN {
        for j in 100..(surface - 1) {
            let idx = world.index(i, j);
            if world.tiles[idx].active() {
                let kind = world.tiles[idx].kind;
                if WATER_ABOVE_SAND_TYPES.contains(&kind) {
                    let mut num = j;
                    while num > 100 {
                        num -= 1;
                        let up = world.index(i, num);
                        if world.tiles[up].active() {
                            break;
                        }
                        world.tiles[up].liquid = 0;
                    }
                }
                break;
            }
        }
    }
    let _ = max_y;
}

/// `Main.tileSolid[kind]` live (`A06-0015`: 484/659/190/192/137/162/225/226/
/// 229/232/481-483/56 windows ride the World slots).
#[inline]
fn live_solid(world: &World, kind: u16) -> bool {
    world.tile_solid_live(kind)
}

/// `TileID.ShellPile` = 495 (`TileID.cs:1619`).
const TILE_SHELL_PILE: u16 = 495;

/// Pre-laid terrain walls the port writes under every solid row
/// (`terrain.rs::fill_terrain`: dirt 2 / stone 1, plus sandstone 187 / hardened
/// sand 216). The C# `TerrainPass` leaves these cells at `wall == 0` until the
/// cave-walls pass, so `wall == 0` / `wall != 0` gates in `PlaceOasis` must read
/// them as wall 0 (AUDIT-5 C0151; same set as `spider_gem_moss::BASELINE_WALLS`).
const BASELINE_WALLS: [u16; 4] = [1, 2, 187, 216];

/// `tile.wall == 0 || baseline` — the port's C#-equivalent "wall-free" read.
fn wall_is_baseline(wall: u16) -> bool {
    wall == 0 || BASELINE_WALLS.contains(&wall)
}

/// `tile.wall != 0` with the pre-laid baseline walls read as wall 0.
fn has_real_wall(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        Some(t) => !wall_is_baseline(t.wall),
        None => true,
    }
}

/// `WorldGen.PlaceOasis(X, Y)` (`WorldGen.cs:10727-10958`): the desert
/// oasis basin — the sand-floor scan, the 350-tile spacing gate against
/// `GenVars.oasisPosition`, the `Next(45, 61)` width roll, the sand-only
/// clearance box, the ≤20-row floor walk, the wobble-radius ellipse carve
/// (one `NextDouble` per cell, the water row at `i + 1`), the sand rim and
/// the `Next(5)`/`Next(5, 10)` bridge speckle. The dead
/// `k > X - num2/2 && k < X - num2/2` box (`:10759`) and the `flag = true`
/// overwrite (`:10899`) are verbatim no-ops/quirks of the original.
pub(crate) fn place_oasis(
    world: &mut World,
    gv: &mut GenVars,
    x: i32,
    y: i32,
    world_surface: f64,
    rng: &mut Rng,
) -> bool {
    let (max_x, max_y) = (world.width, world.height);
    if x < 0 || y < 0 || x >= max_x || y >= max_y {
        return false;
    }
    let mut i = y;
    if world.tiles[world.index(x, i)].active() || has_real_wall(world, x, i) {
        return false;
    }
    // The scan reads the tile first, then the surface bound (`:10712`).
    while !world.tiles[world.index(x, i)].active()
        && !has_real_wall(world, x, i)
        && (i as f64) <= world_surface
    {
        i += 1;
        if i >= max_y {
            return false;
        }
    }
    if (i as f64) > world_surface - 10.0 {
        return false;
    }
    if world.tiles[world.index(x, i)].kind != TILE_SAND {
        return false;
    }
    // The 350-tile spacing against every placed basin (`:10723-10730`).
    for j in 0..gv.num_oasis as usize {
        let (px, py) = gv.oasis_position[j];
        let (dx, dy) = ((px - x) as f64, (py - i) as f64);
        if (dx * dx + dy * dy).sqrt() < 350.0 {
            return false;
        }
    }
    let num2 = rng.range(45, 61);
    let oasis_height = gv.oasis_height;
    let num3 = num2 + 50;
    let num4 = 4;
    // The clearance box (`:10735-10770`): solids must be sand (the
    // 151/397 near-core reject first), the near-core air must be dry and
    // wall-free.
    for k in x - num3..=x + num3 {
        if k < 0 || k >= max_x {
            continue;
        }
        for l in i - oasis_height..=i + oasis_height + num4 {
            if l < 0 || l >= max_y {
                continue;
            }
            let tile = world.tiles[world.index(k, l)];
            if tile.active() {
                if (tile.kind as usize) < td::TILE_COUNT && live_solid(world, tile.kind) {
                    if (tile.kind == 151 || tile.kind == 397)
                        && (k - x).abs() < num2
                        && (l - i).abs() < oasis_height / 2
                    {
                        return false;
                    }
                    if tile.kind != TILE_SAND {
                        return false;
                    }
                }
            } else if (tile.liquid > 0 || !wall_is_baseline(tile.wall))
                && (k - x).abs() < num2
                && (l - i).abs() < oasis_height / 2
            {
                return false;
            }
        }
        // `:10759` — `k > X - num2/2 && k < X - num2/2` is never true;
        // the C#'s dead box is a verbatim no-op.
    }
    // The floor walk (`:10771-10780`): drop until both rim columns at
    // `i + 5` are active and wall-free, at most 20 rows.
    let num5 = 5;
    let num6 = i;
    loop {
        let (lx, rx) = (x - num2, x + num2);
        if lx < 0 || rx >= max_x || i + num5 >= max_y {
            break;
        }
        let lt = world.tiles[world.index(lx, i + num5)];
        let rt = world.tiles[world.index(rx, i + num5)];
        if lt.active()
            && !has_real_wall(world, lx, i + num5)
            && rt.active()
            && !has_real_wall(world, rx, i + num5)
        {
            break;
        }
        i += 1;
        if i - num6 > 20 {
            break;
        }
    }
    let num7 = num2 / 2;
    let num8 = (x - num2 * 3).max(0);
    let num9 = (x + num2 * 3).min(max_x);
    let num10 = (i - oasis_height * 4).max(0);
    let num11 = (i + oasis_height * 3).min(max_y);
    // The ellipse carve (`:10802-10847`): one NextDouble per cell, the
    // 0.7/1.35 axis stretch, the `num7 * (0.53 + d * 0.04)` radius, the
    // `(1 - |m-X|/(num9-X)) * 2.3` rim factor raised to the fourth.
    for m in num8..num9 {
        for n in num10..num11 {
            let num12 = (m - x).abs() as f64 * 0.7;
            let num13 = (n - i).abs() as f64 * 1.35;
            let num14 = (num12 * num12 + num13 * num13).sqrt();
            let num15 = num7 as f64 * (0.53 + rng.next_f64() * 0.04);
            let mut num16 = (1.0 - (m - x).abs() as f64 / (num9 - x) as f64) * 2.3;
            num16 *= num16;
            num16 *= num16;
            let idx = world.index(m, n);
            if num14 < num15 {
                let t = &mut world.tiles[idx];
                if n == i + 1 {
                    t.liquid = 127;
                } else if n > i + 1 {
                    t.liquid = 255;
                }
                t.flags &= !FLAG_LIQUID_LAVA;
                t.flags &= !FLAG_ACTIVE;
            } else if n < i && num12 < num15 + ((n - i).abs() * 3) as f64 * num16 {
                let t = &mut world.tiles[idx];
                if t.kind == TILE_SAND {
                    t.flags &= !FLAG_ACTIVE;
                }
            } else if n >= i
                && num12 < num15 + (n - i).abs() as f64 * num16
                && wall_is_baseline(world.tiles[idx].wall)
            {
                let kind = world.tiles[idx].kind;
                if world.tiles[idx].active()
                    && (kind as usize) < td::TILE_COUNT
                    && live_solid(world, kind)
                    && !td::TILE_SOLID_TOP.has(kind)
                {
                    let t = &mut world.tiles[idx];
                    t.set_slope(0);
                    t.flags &= !FLAG_HALF_BRICK;
                    continue;
                }
                let t = &mut world.tiles[idx];
                t.flags |= FLAG_ACTIVE;
                t.kind = TILE_SAND;
                t.set_slope(0);
                t.flags &= !FLAG_HALF_BRICK;
            }
        }
    }
    // The bridge speckle (`:10848-10922`): outside the 0.57 core, scan
    // ±50 for a solid floor pair and fill the gap with sand, the
    // `Next(5) == 0 → Next(5, 10)` raised-row runs.
    let num17 = 50;
    let (b_left, b_right) = (x - num2 * 2, x + num2 * 2);
    let b_bottom = i + oasis_height * 2;
    for num18 in b_left..b_right {
        if num18 < 0 || num18 >= max_x {
            continue;
        }
        for num19 in (i..=b_bottom).rev() {
            if num19 < 0 || num19 >= max_y {
                continue;
            }
            let num20 = (num18 - x).abs() as f64 * 0.7;
            let num21 = (num19 - i).abs() as f64 * 1.35;
            if (num20 * num20 + num21 * num21).sqrt() <= num7 as f64 * 0.5700000000000001 {
                continue;
            }
            let here = world.tiles[world.index(num18, num19)];
            if here.active() || !wall_is_baseline(here.wall) {
                continue;
            }
            let mut num22 = -1i32;
            let mut num23 = -1i32;
            // The east scan (`:10865-10880`).
            let mut num24 = num18;
            while num24 <= num18 + num17 && num24 < max_x && num19 + 1 < max_y {
                let below = world.tiles[world.index(num24, num19 + 1)];
                let cell = world.tiles[world.index(num24, num19)];
                if !(below.active()
                    && (below.kind as usize) < td::TILE_COUNT
                    && live_solid(world, below.kind)
                    && wall_is_baseline(cell.wall))
                {
                    break;
                }
                if cell.active()
                    && (cell.kind as usize) < td::TILE_COUNT
                    && live_solid(world, cell.kind)
                {
                    num23 = num24;
                    break;
                }
                if cell.active() {
                    break;
                }
                num24 += 1;
            }
            // The west scan (`:10881-10898`).
            let mut num25 = num18;
            while num25 >= num18 - num17 && num25 >= 0 && num19 + 1 < max_y {
                let below = world.tiles[world.index(num25, num19 + 1)];
                let cell = world.tiles[world.index(num25, num19)];
                if !(below.active()
                    && (below.kind as usize) < td::TILE_COUNT
                    && live_solid(world, below.kind)
                    && wall_is_baseline(cell.wall))
                {
                    break;
                }
                if cell.active()
                    && (cell.kind as usize) < td::TILE_COUNT
                    && live_solid(world, cell.kind)
                {
                    num22 = num25;
                    break;
                }
                if cell.active() {
                    break;
                }
                num25 -= 1;
            }
            // `:10899` — the C# overwrites the sand-found flag with `true`
            // before the `&` test; verbatim, the flag never gates.
            if num22 > -1 && num23 > -1 {
                let mut num26 = 0i32;
                for num27 in num22 + 1..num23 {
                    if num23 - num22 > 5 && rng.chance(5) {
                        num26 = rng.range(5, 10);
                    }
                    let idx = world.index(num27, num19);
                    let t = &mut world.tiles[idx];
                    t.flags |= FLAG_ACTIVE;
                    t.kind = TILE_SAND;
                    if num26 > 0 {
                        num26 -= 1;
                        let up = world.index(num27, num19 - 1);
                        let t = &mut world.tiles[up];
                        t.flags |= FLAG_ACTIVE;
                        t.kind = TILE_SAND;
                    }
                }
            }
        }
    }
    // The ledger append (`:10923-10928`).
    if (gv.num_oasis as usize) < gv.oasis_position.len() {
        let slot = gv.num_oasis as usize;
        gv.oasis_position[slot] = (x, i);
        gv.oasis_width[slot] = num2;
        gv.num_oasis += 1;
    }
    true
}

/// `Oasis` (`WorldGen.cs:16338-16363`): `maxTilesX / 2100 + Next(2)`
/// basins, each up to `maxTilesX * 2` placement tries at
/// `Next(beachDistance + 300, maxTilesX - (beachDistance + 300))` /
/// `Next(100, (int)worldSurface)`. The seed gate lives in the step
/// adapter. Sub-vanilla width guard: the C#'s `Next(680, maxTilesX - 680)`
/// throws below 1360 wide; the port keeps the unconditional C# `Next(2)`
/// draw and skips only the placement loop (the mining-explosives convention).
pub(crate) fn oasis(world: &mut World, gv: &mut GenVars, world_surface: f64, rng: &mut Rng) {
    // `GenVars.oasisHeight` is the readonly static 20
    // (`WorldBuilding/GenVars.cs:270`); re-pin it here so the pass and the later
    // CactusPalm oasis block always see it even if a caller built the
    // `GenVars` with a zeroed default.
    gv.oasis_height = 20;
    let margin = BEACH_DISTANCE + 300;
    // `:16344-16345`: `int num = Main.maxTilesX / 2100; num += genRand.Next(2);`
    // — the Next(2) is drawn unconditionally, before any coordinate roll.
    let num = world.width / 2100 + rng.range(0, 2);
    // `:16354-16355`: `Next(num2, maxTilesX - num2)` / `Next(100, (int)worldSurface)`.
    // C# `Next(min, max)` only throws for `min > max`; at equality it returns
    // `min` after one sample, so the guard is strict `<` (width 1360 and
    // worldSurface 100 still run the pass). C# has no guard at all (a sub-1360
    // world would throw inside the first placement roll), so the port keeps the
    // C# Next(2) draw and skips only the placement loop (deliberate deviation).
    if world.width < margin * 2 || (world_surface as i32) < 100 {
        return;
    }
    for _ in 0..num {
        let mut tries = world.width * 2;
        while tries > 0 {
            tries -= 1;
            // Named arguments evaluate in source order: X, then Y.
            let x = rng.range(margin, world.width - margin);
            let y = rng.range(100, world_surface as i32);
            if place_oasis(world, gv, x, y, world_surface, rng) {
                tries = -1;
            }
        }
    }
}

/// `WorldGen.ShellPile(X, Y)` (`WorldGen.cs:10317-10429`): the oval shell
/// blob — the sentinel walk down to the sand floor, the radius wobble per
/// cell (`Next(70, 91) * 0.01`), the 495 core with the sand/hardened-sand
/// support stack, the `Next(6)` outer scatter. The two `Utils.Clamp` calls
/// at the walk's end discard their result in the original (`:10430-10431` —
/// the wobble velocity is NOT clamped): ported verbatim, a no-op.
pub(crate) fn shell_pile(world: &mut World, world_surface: f64, x: i32, y: i32, rng: &mut Rng) -> bool {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return false;
    }
    let mut num = y;
    while !solid_tile_at(world, x, num) {
        num += 1;
        if num as f64 > world_surface {
            return false;
        }
    }
    {
        let idx = world.index(x, num);
        if world.tiles[idx].kind != TILE_SAND || world.tiles[idx].wall > 0 {
            return false;
        }
    }
    num -= 1;
    let (mut cx, mut cy) = (x as f64, num as f64);
    let mut vel_x = rng.next_f64() * 0.6 - 0.3;
    let mut vel_y = rng.next_f64() * 0.5 + 0.5;
    let mut num2 = rng.range(2, 4) as f64;
    if rng.chance(10) {
        num2 += 1.0;
    }
    let mut num3 = rng.range(3, 6);
    while num3 > 0 {
        num3 -= 1;
        for i in (x - (num2 as i32) * 4)..=(x + (num2 as i32) * 4) {
            if i < 0 || i >= world.width {
                continue;
            }
            let mut num4 = num + (num2 as i32) * 4;
            while (num4 as f64) > num as f64 - num2 * 4.0 {
                let num5 = num2 * rng.range(70, 91) as f64 * 0.01;
                let (dx, dy) = (cx - i as f64, cy - num4 as f64);
                let dist = ((dx * 0.6).powi(2) + dy * dy).sqrt();
                if dist < num5 {
                    let idx = world.index(i, num4);
                    if num4 <= num + 1 || rng.chance(6) {
                        // The 495 core with the support stack
                        // (`:10382-10408`).
                        let t = &mut world.tiles[idx];
                        t.kind = TILE_SHELL_PILE;
                        t.flags |= FLAG_ACTIVE;
                        t.flags &= !FLAG_HALF_BRICK;
                        t.set_slope(0);
                        let idx2 = world.index(i, num4 + 1);
                        if !world.tiles[idx2].active() {
                            let t = &mut world.tiles[idx2];
                            t.kind = TILE_SHELL_PILE;
                            t.flags |= FLAG_ACTIVE;
                            t.flags &= !FLAG_HALF_BRICK;
                            t.set_slope(0);
                            let idx3 = world.index(i, num4 + 2);
                            if !world.tiles[idx3].active() {
                                let t = &mut world.tiles[idx3];
                                t.kind = TILE_SAND;
                                t.flags |= FLAG_ACTIVE;
                                t.flags &= !FLAG_HALF_BRICK;
                                t.set_slope(0);
                                let idx4 = world.index(i, num4 + 3);
                                if !world.tiles[idx4].active() {
                                    let t = &mut world.tiles[idx4];
                                    t.kind = TILE_HARDENED_SAND;
                                    t.flags |= FLAG_ACTIVE;
                                    t.flags &= !FLAG_HALF_BRICK;
                                    t.set_slope(0);
                                }
                            }
                        }
                    } else if world.tiles[idx].kind != TILE_SHELL_PILE {
                        let t = &mut world.tiles[idx];
                        t.flags |= FLAG_ACTIVE;
                        t.flags &= !FLAG_HALF_BRICK;
                        t.set_slope(0);
                        t.kind = TILE_SAND;
                    }
                }
                num4 -= 1;
            }
        }
        cx += vel_x;
        cy += vel_y;
        vel_x += rng.next_f64() * 0.2 - 0.1;
        vel_y += rng.next_f64() * 0.2 - 0.1;
        // The C# clamps discard their result (`:10430-10431`) — the wobble
        // velocity is unclamped in the original; verbatim no-op.
        let _ = clampf(vel_x, -0.3, 0.3);
        let _ = clampf(vel_y, 0.5, 1.0);
    }
    true
}

#[inline]
fn solid_tile_at(world: &World, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return true;
    }
    let t = &world.tiles[world.index(x, y)];
    solid_tile_live(world, t)
}

/// `Shell Piles` / `ShellPilesMarblePilesAndSpikePits`
/// (`WorldGen.cs:16364-16517`): the sand-adjacency scan over the
/// `shellStart*` anchors, the y-shift, the five X offsets and the shell
/// blobs. The DST marble-pile half and the FTW `AddSpikeCaves` call are
/// seed-gated off (no draws in the port). The right branch's two offset
/// arms write `GenVars.shellStartXLeft` — the vanilla quirk at `:16482`/
/// `:16486` — ported verbatim.
pub(crate) fn shell_piles(world: &mut World, gv: &mut GenVars, world_surface: f64, rng: &mut Rng) {
    // Left ocean (`:16410-16461`).
    if rng.chance(2) {
        // `:16413-16414`: the C# snapshots both anchors into locals before the
        // loops; the GenVars writes in the body do not move the scan window.
        let (sx, sy) = (gv.shell_start_x_left, gv.shell_start_y_left);
        for j in sx - 20..=sx + 20 {
            for k in sy - 10..=sy + 10 {
                if j < 0 || k < 1 || j >= world.width || k >= world.height {
                    continue;
                }
                let here = world.index(j, k);
                let here_ok = world.tiles[here].active()
                    && world.tiles[here].kind == TILE_SAND
                    && !world.tiles[world.index(j, k - 1)].active()
                    && world.tiles[world.index(j, k - 1)].liquid == 0;
                let west = world.index(j - 1, k);
                let west_ok = !world.tiles[west].active() && world.tiles[west].liquid > 0;
                if here_ok && west_ok {
                    gv.shell_start_x_left = j;
                    gv.shell_start_y_left = k;
                }
            }
        }
        gv.shell_start_y_left -= 50;
        gv.shell_start_x_left -= rng.range(0, 5);
        if rng.chance(2) {
            gv.shell_start_x_left -= rng.range(0, 10);
        }
        if rng.chance(3) {
            gv.shell_start_x_left -= rng.range(0, 15);
        }
        if !rng.chance(4) {
            shell_pile(world, world_surface, gv.shell_start_x_left, gv.shell_start_y_left, rng);
        }
        let max_value = rng.range(2, 4);
        if rng.range(0, max_value) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_left - rng.range(10, 35),
                gv.shell_start_y_left,
                rng,
            );
        }
        if rng.range(0, max_value) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_left - rng.range(40, 65),
                gv.shell_start_y_left,
                rng,
            );
        }
        if rng.range(0, max_value) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_left - rng.range(70, 95),
                gv.shell_start_y_left,
                rng,
            );
        }
        if rng.range(0, max_value) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_left - rng.range(100, 125),
                gv.shell_start_y_left,
                rng,
            );
        }
        if rng.range(0, max_value) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_left + rng.range(10, 25),
                gv.shell_start_y_left,
                rng,
            );
        }
    }
    // Right ocean (`:16462-16513`).
    if rng.chance(2) {
        // `:16465-16466`: the right-branch anchor locals (same snapshot rule).
        let (sx, sy) = (gv.shell_start_x_right, gv.shell_start_y_right);
        for l in sx - 20..=sx + 20 {
            for m in sy - 10..=sy + 10 {
                if l < 0 || m < 1 || l >= world.width || m >= world.height {
                    continue;
                }
                let here = world.index(l, m);
                let here_ok = world.tiles[here].active()
                    && world.tiles[here].kind == TILE_SAND
                    && !world.tiles[world.index(l, m - 1)].active()
                    && world.tiles[world.index(l, m - 1)].liquid == 0;
                let east = world.index(l + 1, m);
                let east_ok = !world.tiles[east].active() && world.tiles[east].liquid > 0;
                if here_ok && east_ok {
                    gv.shell_start_x_right = l;
                    gv.shell_start_y_right = m;
                }
            }
        }
        gv.shell_start_y_right -= 50;
        gv.shell_start_x_right += rng.range(0, 5);
        // The vanilla quirk: the right branch's offsets adjust the LEFT
        // anchor (`:16482`, `:16486`) — never read again in the pass, so
        // harmless, but ported verbatim.
        if rng.chance(2) {
            gv.shell_start_x_left += rng.range(0, 10);
        }
        if rng.chance(3) {
            gv.shell_start_x_left += rng.range(0, 15);
        }
        if !rng.chance(4) {
            shell_pile(world, world_surface, gv.shell_start_x_right, gv.shell_start_y_right, rng);
        }
        let max_value2 = rng.range(2, 4);
        if rng.range(0, max_value2) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_right + rng.range(10, 35),
                gv.shell_start_y_right,
                rng,
            );
        }
        if rng.range(0, max_value2) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_right + rng.range(40, 65),
                gv.shell_start_y_right,
                rng,
            );
        }
        if rng.range(0, max_value2) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_right + rng.range(70, 95),
                gv.shell_start_y_right,
                rng,
            );
        }
        if rng.range(0, max_value2) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_right + rng.range(100, 125),
                gv.shell_start_y_right,
                rng,
            );
        }
        if rng.range(0, max_value2) == 0 {
            shell_pile(
                world,
                world_surface,
                gv.shell_start_x_right - rng.range(10, 25),
                gv.shell_start_y_right,
                rng,
            );
        }
    }
}

/// `Water Plants` / `LilypadsCattailsBambooAndSeaweed`
/// (`WorldGen.cs:22162-22226`): the lily/cattail/bamboo j-loop
/// (`:22175-22207`, W4-c33) ahead of the seaweed walk — per column, the
/// `Next(5)` + `liquid > 0` gate, the `Next(2)` lily-vs-cattail pick (the
/// cattail's `Next(14)` × `GrowCatTail` climb), then the bamboo arm
/// (`PlaceBamboo` + the `Next(10, 20)` climb). The j-loop bound is
/// `maxTilesY - 200` on Remix and `(int)Main.worldSurface` otherwise
/// (`:22167-22171`), while the seaweed walk keeps `Main.worldSurface`
/// (`:22208-22209`); `Main.UnderworldLayer` is `maxTilesY - 200`
/// (`Main.cs:2790`). The `SquareTileFrame` calls run inline on the pass
/// `genRand` stream (A06-0014 / `WorldGen.cs:22183,22193,22195,22199,22202`:
/// `PlaceLilyPad`/`PlaceCatTail`/`GrowCatTail`/`PlaceBamboo` end with their
/// own 3×3 frame walks, and the cattail climb adds one at `point`).
pub(crate) fn water_plants(world: &mut World, layers: &Layers, rng: &mut Rng) {
    let (max_x, max_y) = (world.width, world.height);
    let surface = layers.world_surface as i32;
    // `:22167-22171`: `int num = (int)Main.worldSurface; if (remixWorldGen)
    // num = Main.maxTilesY - 200;` — the j-loop bound only.
    let j_limit = if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        max_y - 200
    } else {
        surface
    };
    for i in 20..max_x - 20 {
        // The j-loop (`:22175-22207`).
        for j in 1..j_limit {
            if rng.range(0, 5) != 0 || !world.tile(i, j).is_some_and(|t| t.liquid > 0) {
                continue;
            }
            // `:21990-22009`: the lily/cattail pick on an open water cell.
            if !world.tile(i, j).is_some_and(|t| t.active()) {
                if rng.range(0, 2) == 0 {
                    // A06-0014 / `WorldGen.cs:22183` + `:59796`: `PlaceLilyPad`
                    // ends with `SquareTileFrame(x, num)` on the pad's surface
                    // cell (the row `place_lily_pad` writes).
                    let pad = water_surface_cell(world, i, j);
                    if place_lily_pad(world, i, j, rng) {
                        if let Some(num) = pad {
                            crate::edit::square_tile_frame_gen_worldgen(world, i, num, &mut rng.0);
                        }
                    }
                } else {
                    let point = place_cat_tail(world, i, j, rng);
                    // `:22188`: `InWorld(point)` — the (-1, -1) failure
                    // sentinel drops out before the climb draw.
                    if point.0 >= 0 && point.0 < max_x && point.1 >= 0 && point.1 < max_y {
                        let num2 = rng.range(0, 14);
                        for _ in 0..num2 {
                            grow_cat_tail_gen(world, point.0, point.1, rng);
                        }
                        // A06-0014 / `WorldGen.cs:22195`: `SquareTileFrame(point.X,
                        // point.Y)` after the grow loop.
                        crate::edit::square_tile_frame_gen_worldgen(world, point.0, point.1, &mut rng.0);
                    }
                }
            }
            // `:22010-22016`: the bamboo arm — the gate re-reads the cell
            // (the lily/cattail may have filled it), the climb re-calls
            // `PlaceBamboo` per row (each call draws its own `Next(1, 21)`).
            let bamboo_gate = world
                .tile(i, j)
                .is_some_and(|t| !t.active() || t.kind == 61 || t.kind == 74);
            if bamboo_gate && place_bamboo_gen(world, i, j, rng) {
                let num3 = rng.range(10, 20);
                let mut l = 0;
                while l < num3 && place_bamboo_gen(world, i, j - l, rng) {
                    l += 1;
                }
            }
        }
        // The seaweed walk (`:22208-22223`): `while (num4 >
        // Main.worldSurface)` — the worldSurface bound, not `j_limit`.
        let mut num4 = max_y - 200; // Main.UnderworldLayer
        while num4 > surface {
            let idx = world.index(i, num4);
            if world.tiles[idx].active() {
                let kind = world.tiles[idx].kind;
                if (kind == TILE_SAND && rng.range(0, 3) != 0) || kind == 549 {
                    grow_check_seaweed(world, layers, i, num4, rng);
                }
            }
            num4 -= 1;
        }
    }
}

/// The water-surface scan shared by `PlaceLilyPad`/`PlaceCatTail`
/// (`:59097-59101`/`:58641-58645`): up through the liquid column, then one
/// row back down — the surface cell. `None` when the entry gates fail.
fn water_surface_cell(world: &World, x: i32, j: i32) -> Option<i32> {
    let (max_x, max_y) = (world.width, world.height);
    if x < 50 || x > max_x - 50 || j < 50 || j > max_y - 50 {
        return None;
    }
    let mut num = j;
    while world.tile(x, num).is_some_and(|t| t.liquid > 0) && num > 50 {
        num -= 1;
    }
    num += 1;
    // `:59102`/`:58646`: the surface cell must be open water with an open
    // cell above.
    if world.tile(x, num).is_some_and(|t| t.active())
        || world.tile(x, num - 1).is_some_and(|t| t.active())
        || !world
            .tile(x, num)
            .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Water)
    {
        return None;
    }
    Some(num)
}

/// `WorldGen.PlaceLilyPad` (`WorldGen.cs:59682-59798`): the lily pad 518 on
/// the water surface — the wall gate, the ±5 density cap (3), the floor
/// scan (3..12 rows, no cattail in the column), the soil family (the grass
/// 2/477 → frame row 0, the hallowed 109/492/116 → 18, the jungle 60 → 36)
/// and the frame roll (the `Next(2)` common arm, the `Next(15)` rare arm,
/// else the fifth-of-the-world band).
pub(crate) fn place_lily_pad(
    world: &mut World,
    x: i32,
    j: i32,
    rng: &mut impl super::chest_stock::WorldGenRand,
) -> bool {
    let (max_x, max_y) = (world.width, world.height);
    // `:59089-59092`: the 50-tile margin.
    if x < 50 || x > max_x - 50 || j < 50 || j > max_y - 50 {
        return false;
    }
    // `:59093`: the entry gate (active / dry / non-water).
    if world.tile(x, j).is_some_and(|t| {
        t.active() || t.liquid == 0 || t.liquid_kind() != crate::tile::LiquidKind::Water
    }) {
        return false;
    }
    let Some(num) = water_surface_cell(world, x, j) else {
        return false;
    };
    // `:59106`: the wall gate.
    let wall = world.tile(x, num).map(|t| t.wall).unwrap_or(0);
    if wall != 0 && wall != 15 && wall != 70 && !(63..=68).contains(&wall) {
        return false;
    }
    // `:59110-59125`: the ±5 density cap.
    let mut num3 = 0;
    for i in (x - 5)..=(x + 5) {
        for k in (num - 5)..=(num + 5) {
            if world
                .tile(i, k)
                .is_some_and(|t| t.active() && t.kind == 518)
            {
                num3 += 1;
            }
        }
    }
    if num3 > 3 {
        return false;
    }
    // `:59126-59141`: the floor scan — the raw `tileSolid`/`tileSolidTop`
    // table test (no slope/half-brick arm), a cattail in the column kills
    // the pad, the depth window is 3..12.
    let mut l = num;
    while l < max_y - 50
        && !world.tile(x, l).is_some_and(|t| {
            t.active() && td::TILE_SOLID.has(t.kind) && !td::TILE_SOLID_TOP.has(t.kind)
        })
    {
        if world
            .tile(x, l)
            .is_some_and(|t| t.active() && t.kind == 519)
        {
            return false;
        }
        l += 1;
    }
    if l - num > 12 || l - num < 3 {
        return false;
    }
    // `:59142-59159`: the soil family → the frame row.
    let soil = world.tile(x, l).map(|t| t.kind).unwrap_or(0);
    let num4 = match soil {
        2 | 477 => 0,
        109 | 492 | 116 => 18,
        60 => 36,
        _ => return false,
    };
    let color = world.tile(x, l).map(|t| t.paint()).unwrap_or(0);
    // `:59160-59198`: the write + the frame roll.
    let frame_x = if rng.range(0, 2) == 0 {
        18 * rng.range(0, 3)
    } else if rng.range(0, 15) == 0 {
        18 * rng.range(0, 18)
    } else {
        let num5 = max_x / 5;
        let band = if x < num5 {
            rng.range(6, 9)
        } else if x < num5 * 2 {
            rng.range(9, 12)
        } else if x < num5 * 3 {
            rng.range(3, 6)
        } else if x < num5 * 4 {
            rng.range(15, 18)
        } else {
            rng.range(12, 15)
        };
        18 * band
    };
    if let Some(t) = world.tile_mut(x, num) {
        t.kind = 518;
        t.flags |= FLAG_ACTIVE;
        t.set_paint(color);
        t.frame_x = frame_x as i16;
        t.frame_y = num4;
        t.flags &= !FLAG_HALF_BRICK;
        t.set_slope(0);
    }
    true
}

/// `WorldGen.PlaceCatTail` (`WorldGen.cs:59221-59335`): the cattail 519 on
/// the floor under the water column — the entry gate admits an existing
/// 71 (the dye plant), the wall gate, the ±7 per-column density cap (3),
/// the floor scan (`catTailDistance` 8, `:4305`), the soil family (the
/// sand 53 only inland, the hardmode soils 199/234/662 → 54, 23/112/661 →
/// 72, the mushroom 70 → 90), the top-slope flatten roll. Returns the
/// stalk's base cell or the (-1, -1) sentinel.
pub(crate) fn place_cat_tail(world: &mut World, x: i32, j: i32, rng: &mut Rng) -> (i32, i32) {
    let fail = (-1, -1);
    let (max_x, max_y) = (world.width, world.height);
    // `:58637`: the entry gate (the 71 exemption).
    if world.tile(x, j).is_some_and(|t| {
        (t.active() && t.kind != 71)
            || t.liquid == 0
            || t.liquid_kind() != crate::tile::LiquidKind::Water
    }) {
        return fail;
    }
    let Some(num) = water_surface_cell(world, x, j) else {
        return fail;
    };
    // `:58650`: the wall gate.
    let wall = world.tile(x, num).map(|t| t.wall).unwrap_or(0);
    if wall != 0 && wall != 80 && wall != 81 && wall != 69 && !(63..=68).contains(&wall) {
        return fail;
    }
    // `:58654-58670`: the ±7 density cap — the C# `break`s after the first
    // 519 per column, so num3 counts COLUMNS, not tiles.
    let mut num3 = 0;
    for i in (x - 7)..=(x + 7) {
        for k in (num - 7)..=(num + 7) {
            if world
                .tile(i, k)
                .is_some_and(|t| t.active() && t.kind == 519)
            {
                num3 += 1;
                break;
            }
        }
    }
    if num3 > 3 {
        return fail;
    }
    // `:58671-58686`: the floor scan (anything but a 71 in the column
    // kills), the 2..catTailDistance-1 depth window.
    let mut l = num;
    while l < max_y - 50
        && !world.tile(x, l).is_some_and(|t| {
            t.active() && td::TILE_SOLID.has(t.kind) && !td::TILE_SOLID_TOP.has(t.kind)
        })
    {
        if world.tile(x, l).is_some_and(|t| t.active() && t.kind != 71) {
            return fail;
        }
        l += 1;
    }
    // `WorldGen.catTailDistance` = 8 (`:4305`).
    if l - num > 8 - 1 || l - num < 2 {
        return fail;
    }
    // `:58687-58723`: the soil family (the floor must be nactive).
    let Some(floor) = world.tile(x, l).copied() else {
        return fail;
    };
    if !floor.active() || floor.inactive() {
        return fail;
    }
    let num4 = match floor.kind {
        2 | 477 => 0,
        53 => {
            // `:58700`: the sand cattail only inland.
            if x < BEACH_DISTANCE || x > max_x - BEACH_DISTANCE {
                return fail;
            }
            18
        }
        199 | 234 | 662 => 54,
        23 | 112 | 661 => 72,
        70 => 90,
        _ => return fail,
    };
    // `:59332`: `CopyPaintAndCoating(Main.tile[x, num + 1])` — the floor's
    // paint colour plus its Glow/Echo coatings.
    let coating = coating_at(world, x, l);
    // `:58724-58731`: the top-slope flatten (the generation-time
    // `isGeneratingOrLoadingWorld` arm) — the `Next(3)` draws only on a
    // top-sloped floor; a surviving slope or a half brick kills.
    if floor.top_slope() {
        if rng.range(0, 3) != 0 {
            if let Some(t) = world.tile_mut(x, l) {
                t.set_slope(0);
            }
        } else {
            return fail;
        }
    } else if floor.half_brick() {
        return fail;
    }
    // `:58732-58741`: the write one row above the floor, then the floor's
    // `CopyPaintAndCoating` (`apply_coating` covers paint + both coatings).
    let num = l - 1;
    if let Some(t) = world.tile_mut(x, num) {
        t.kind = 519;
        t.flags |= FLAG_ACTIVE;
        t.frame_x = 0;
        t.frame_y = num4;
        t.flags &= !FLAG_HALF_BRICK;
        t.set_slope(0);
    }
    apply_coating(world, x, num, coating);
    // A06-0014 / `WorldGen.cs:59333`: `SquareTileFrame(x, num)` — the just-placed
    // stalk base is checked/banded (`CheckCatTail`) on the pass stream.
    crate::edit::square_tile_frame_gen_worldgen(world, x, num, &mut rng.0);
    (x, num)
}

/// `WorldGen.GrowCatTail` (`WorldGen.cs:59569-59680`) — the worldgen-stream
/// copy (the runtime twin is `growth/decorations.rs::grow_cat_tail`): the
/// stalk's bottom cell advances 0 → 18 → `18·Next(2,5)`, then the tip chain
/// (90 → 108 / 126..162 with the 180..216 partner). The `KillTile` arm
/// rides the generation-time strip (`kill_tile_gen` — the seaweed arm's
/// precedent); the `SquareTileFrame` calls (`:59610,59626,59646,59659,59672`
/// per arm and the closing `SquareTileFrame(x, num - 1, resetFrame: false)`
/// at `:59675`) run inline on the pass stream (A06-0014).
pub(crate) fn grow_cat_tail_gen(world: &mut World, x: i32, j: i32, rng: &mut Rng) {
    let max_y = world.height - 50;
    // `:58980-58983`: up through the liquid.
    let mut num = j;
    while world.tile(x, num).is_some_and(|t| t.liquid > 0) && num > 50 {
        num -= 1;
    }
    // `:58985-58989`: down to the ground (the raw table test).
    let mut i = num + 1;
    while i < max_y
        && !world.tile(x, i).is_some_and(|t| {
            t.active() && td::TILE_SOLID.has(t.kind) && !td::TILE_SOLID_TOP.has(t.kind)
        })
    {
        i += 1;
    }
    num = i - 1;
    // `:58990-58994`: back down to the stalk's own bottom cell.
    while world
        .tile(x, num)
        .is_some_and(|t| t.active() && t.kind == 519)
    {
        num -= 1;
    }
    num += 1;
    if !world
        .tile(x, num)
        .is_some_and(|t| t.active() && t.kind == 519)
    {
        return;
    }
    // `:58999-59006`: a full tip (frameX 90) with a cuttable tile above
    // clears it first (the generation-time KillTile strip).
    if world.tile(x, num).is_some_and(|t| t.frame_x == 90)
        && world
            .tile(x, num - 1)
            .is_some_and(|t| t.active() && crate::tileobject::tile_cut(t.kind))
    {
        // `WorldGen.cs:59597`: `KillTile(x, num - 1)`.
        super::dungeon_room_content::kill_tile_gen(world, x, num - 1);
    }
    if world.tile(x, num - 1).is_some_and(|t| t.active()) {
        return;
    }
    let (frame_x, frame_y) = world
        .tile(x, num)
        .map(|t| (t.frame_x, t.frame_y))
        .unwrap_or((0, 0));
    // `:59625`/`:59645`/`:59658`/`:59671`: each arm's
    // `CopyPaintAndCoating(Main.tile[x, num])` gives the new cell the base
    // cell's paint colour plus Glow/Echo coatings.
    let coating = coating_at(world, x, num);
    let place_above = |world: &mut World, frame_x_above: i16| {
        if world.in_bounds(x, num - 1) {
            let idx = world.index(x, num - 1);
            {
                let t = &mut world.tiles[idx];
                t.kind = 519;
                t.flags |= FLAG_ACTIVE;
                t.frame_x = frame_x_above;
                t.frame_y = frame_y;
                t.flags &= !FLAG_HALF_BRICK;
                t.set_slope(0);
            }
            apply_coating(world, x, num - 1, coating);
        }
    };
    if frame_x == 0 {
        // `:59011-59019`: the first segment.
        if let Some(t) = world.tile_mut(x, num) {
            t.frame_x = 18;
        }
        // `:59610`: `SquareTileFrame(x, num)`.
        crate::edit::square_tile_frame_gen_worldgen(world, x, num, &mut rng.0);
    } else if frame_x == 18 {
        // `:59020-59035`: the stalk grows its paired tip cell above.
        let len = (18 * rng.range(2, 5)) as i16;
        if let Some(t) = world.tile_mut(x, num) {
            t.frame_x = len;
        }
        place_above(world, 90);
        // `:59626`: `SquareTileFrame(x, num)`.
        crate::edit::square_tile_frame_gen_worldgen(world, x, num, &mut rng.0);
    } else if frame_x == 90 {
        // `:59036-59078`: the tip arms — the dry arm's `Next(3)` wet-extend
        // roll, else the 126/144/162 tip with its 180/198/216 partner; the
        // submerged arm takes the 108 tip unconditionally.
        if world.tile(x, num - 1).is_some_and(|t| t.liquid == 0) {
            let wet_below = world.tile(x, num).is_some_and(|t| t.liquid > 0)
                || world.tile(x, num + 1).is_some_and(|t| t.liquid > 0)
                || world.tile(x, num + 2).is_some_and(|t| t.liquid > 0);
            if !world.tile(x, num - 2).is_some_and(|t| t.active())
                && wet_below
                && rng.range(0, 3) == 0
            {
                if let Some(t) = world.tile_mut(x, num) {
                    t.frame_x = 108;
                }
                place_above(world, 90);
            } else {
                let pick = rng.range(0, 3) as i16;
                if let Some(t) = world.tile_mut(x, num) {
                    t.frame_x = 126 + pick * 18;
                }
                place_above(world, 180 + pick * 18);
            }
        } else {
            if let Some(t) = world.tile_mut(x, num) {
                t.frame_x = 108;
            }
            place_above(world, 90);
        }
        // `:59646`/`:59659`/`:59672`: each arm's `SquareTileFrame(x, num)`.
        crate::edit::square_tile_frame_gen_worldgen(world, x, num, &mut rng.0);
    }
    // `:59675`: `SquareTileFrame(x, num - 1, resetFrame: false)` — the centre
    // cell is always the 519 tip/base, whose `CheckCatTail` ignores
    // `resetFrame`, so the default-reset 3×3 walk matches the C# (A06-0014).
    crate::edit::square_tile_frame_gen_worldgen(world, x, num - 1, &mut rng.0);
}

/// `WorldGen.GetWaterDepth` (`WorldGen.cs:58355-58373`): the liquid column
/// above the floor under `(x, y)` — the solid walk down, then the liquid
/// count back up.
fn get_water_depth(world: &World, x: i32, y: i32) -> i32 {
    let mut num = y;
    while !solid_tile_at(world, x, num) {
        num += 1;
        if num > world.height - 1 {
            return 0;
        }
    }
    num -= 1;
    let mut num2 = num;
    while world.tile(x, num2).is_some_and(|t| t.liquid > 0) && !solid_tile_at(world, x, num2) {
        num2 -= 1;
    }
    num - num2
}

/// `WorldGen.CountGrowingPlantTiles` (`WorldGen.cs:58375-58390`): the
/// `kind` tiles in the `[x±range] × [y±range·3]` box.
fn count_growing_plant_tiles(world: &World, x: i32, y: i32, range: i32, kind: u16) -> i32 {
    let mut num = 0;
    for i in (x - range)..=(x + range) {
        for j in (y - range * 3)..=(y + range * 3) {
            if world
                .tile(i, j)
                .is_some_and(|t| t.active() && t.kind == kind)
            {
                num += 1;
            }
        }
    }
    num
}

/// `WorldGen.PlaceBamboo` (`WorldGen.cs:58981-59037`) — the worldgen-stream
/// copy (the runtime twin is `growth.rs::place_bamboo`): one bamboo 571
/// stalk on the jungle grass 60 / bamboo 571 under `(x, y)` — the
/// wall/surface guard, the 314 minecart-track veto, the 2..5 water-depth
/// window, the density gates (`Next(1,21)` height budget, the 571-column
/// `i + num4/Next(1,21)` test or the +25 jungle-grass penalty, the
/// `num4 + i*2 > Next(40,61)` cap) and the write with the soil's paint. The
/// `SquareTileFrame(x, y)` tail (`:59033`) runs `CheckBamboo` on the fresh
/// segment (whose `frameX = 0` draws `Next(15,20)` when the cell below is a
/// stalk, or neighbours' band corrections) on the pass stream (A06-0014).
fn place_bamboo_gen(world: &mut World, x: i32, y: i32, rng: &mut Rng) -> bool {
    let num = 2;
    let num2 = 5;
    let num3 = rng.range(1, 21);
    let Some(tile) = world.tile(x, y).copied() else {
        return false;
    };
    // `:58397-58404`: the wall/surface guard + the track veto.
    if tile.wall > 0 && (y as f64) <= world.world_surface {
        return false;
    }
    if tile.active() && tile.kind == 314 {
        return false;
    }
    let Some(tile2) = world.tile(x, y + 1).copied() else {
        return false;
    };
    if !(tile2.active() && (tile2.kind == 571 || tile2.kind == 60)) {
        return false;
    }
    // `:58408-58412`: the water-depth window.
    let water_depth = get_water_depth(world, x, y);
    if water_depth < num || water_depth > num2 {
        return false;
    }
    let mut num4 = count_growing_plant_tiles(world, x, y, 5, 571);
    let mut i = 1;
    if tile2.kind == 571 {
        // `:58417-58423`: the bamboo column's height budget.
        while !solid_tile_at(world, x, y + i) {
            i += 1;
        }
        if i + num4 / rng.range(1, 21) > num3 {
            return false;
        }
    } else {
        num4 += 25;
    }
    // `:58429-58432`: the density cap.
    if num4 + i * 2 > rng.range(40, 61) {
        return false;
    }
    // `:58433-58443`: the write — `TileColorCache cache =
    // tile2.BlockColorAndCoating()` (`:59024`) and `tile.UseBlockColors(cache)`
    // (`:59032`) copy the soil's paint colour plus Glow/Echo coatings.
    let coating = coating_at(world, x, y + 1);
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = 571;
        t.flags |= FLAG_ACTIVE;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_slope(0);
        t.flags &= !FLAG_HALF_BRICK;
    }
    apply_coating(world, x, y, coating);
    // A06-0014 / `WorldGen.cs:59033`: `SquareTileFrame(x, y)` — `TileFrameImportant`
    // case 571 (`:86486-86488`) runs `CheckBamboo`, which re-picks the fresh
    // segment's `frameX` band from `genRand` (`:59076`/`:59085`/`:59096`).
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
    true
}

/// `WorldGen.CanUnderwaterPlantGrowHere` (`WorldGen.cs:58542-58576`): the
/// `InWorld` fluff-50 gate, the self-occupancy gate, the three-row water
/// column, the `nactive` floor to the `(Sand && TopEdgeCanBeAttachedTo) ||
/// type` test and the wall-family gate `{0,63..69,80,81}`.
fn can_underwater_plant_grow_here(
    world: &World,
    kind: u16,
    x: i32,
    y: i32,
    ignore_self: bool,
) -> bool {
    if x < 50 || y < 50 || x >= world.width - 50 || y >= world.height - 50 {
        return false;
    }
    if !ignore_self && world.tiles[world.index(x, y)].active() {
        return false;
    }
    for i in 0..3 {
        let t = &world.tiles[world.index(x, y - i)];
        if t.liquid == 0 || t.liquid_kind() != LiquidKind::Water {
            return false;
        }
    }
    let below = &world.tiles[world.index(x, y + 1)];
    if !(below.active() && !below.inactive()) {
        return false;
    }
    if (!PALM_SOIL.contains(&below.kind) || !solid_tile_allow_bottom_slope(world, x, y + 1))
        && kind != below.kind
    {
        return false;
    }
    // `:58570-58574`: `(uint)(wall - 63) > 6u && (uint)(wall - 80) > 1u` —
    // the unsigned wrap makes this the allow-set `{0} | 63..=69 | 80..=81`.
    let wall = world.tiles[world.index(x, y)].wall;
    if wall != 0 && !(63..=69).contains(&wall) && !(80..=81).contains(&wall) {
        return false;
    }
    true
}

/// `WorldGen.PlaceUnderwaterPlant` (`WorldGen.cs:58522-58540`): the guarded
/// underwater-plant write — the floor's slope/half-brick clear, the floor's
/// paint/coating snapshot, the active/type/frame-0 write, `UseBlockColors` and
/// the `SquareTileFrame(x, y)` tail (`:59129`, A06-0014): the fresh 549 runs
/// `CheckUnderwaterPlant` on the pass stream, which draws `Next(1,8)` /
/// `Next(7,13)` frame bands when a stacked 549 neighbour exists. Returns
/// whether the plant was written.
fn place_underwater_plant(world: &mut World, kind: u16, x: i32, y: i32, rng: &mut Rng) -> bool {
    if !can_underwater_plant_grow_here(world, kind, x, y, false) {
        return false;
    }
    let below = world.index(x, y + 1);
    world.tiles[below].set_slope(0);
    world.tiles[below].flags &= !FLAG_HALF_BRICK;
    let coating = coating_at(world, x, y + 1);
    let idx = world.index(x, y);
    {
        let t = &mut world.tiles[idx];
        t.flags |= FLAG_ACTIVE;
        t.kind = kind;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_slope(0);
        t.flags &= !FLAG_HALF_BRICK;
    }
    apply_coating(world, x, y, coating);
    // A06-0014 / `WorldGen.cs:59129`: `SquareTileFrame(x, y)`.
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
    true
}

/// `WorldGen.GrowCheckSeaweed(x, y)` (`WorldGen.cs:59512-59567`): the
/// seaweed growth check — the dry-out kill arm (with `KillTile`'s
/// generation-time strip), the density gate (30 in a 9×13 box), the floor
/// distance roll (`k - y < 17 - Next(20)`), the 549 placement.
fn grow_check_seaweed(world: &mut World, layers: &Layers, x: i32, y: i32, rng: &mut Rng) {
    let (max_x, max_y) = (world.width, world.height);
    let here = world.index(x, y);
    let above = world.index(x, y - 1);
    if (world.tiles[here].kind == 549 && world.tiles[here].liquid < 200)
        || world.tiles[above].liquid < 200
    {
        if world.tiles[here].active() && world.tiles[here].kind == 549 && rng.chance(2) {
            // `WorldGen.cs:59523`: `KillTile(x, y)`.
            super::dungeon_room_content::kill_tile_gen(world, x, y);
        }
        return;
    }
    let above2 = world.index(x, y - 2);
    let above3 = world.index(x, y - 3);
    if world.tiles[above].active()
        || world.tiles[above2].active()
        || rng.range(0, 1) != 0
        || world.tiles[above2].liquid != 255
        || world.tiles[above3].liquid != 255
    {
        return;
    }
    // The density gate: 30 seaweed tiles in the x±4 / y..y+12 box.
    let mut num4 = 0;
    'density: for i in (x - 4)..=(x + 4) {
        for j in y..=(y + 12) {
            if i < 0 || j >= max_y || i >= max_x {
                continue;
            }
            let idx = world.index(i, j);
            if world.tiles[idx].active() && world.tiles[idx].kind == 549 {
                num4 += 1;
                if num4 > 30 {
                    break 'density;
                }
            }
        }
    }
    if num4 > 30 {
        return;
    }
    // The floor scan (`:58955-58958`).
    let mut k = y;
    while !solid_tile_at(world, x, k) && k < max_y - 50 {
        k += 1;
    }
    if k - y < 17 - rng.range(0, 20) {
        // `PlaceTile(x, y - 1, 549, mute: true)` (`:59560`) → the case-549
        // dispatch → `PlaceUnderwaterPlant` (`:59113-59131`), whose own
        // `SquareTileFrame(x, y)` (`:59129`) is followed by the `PlaceTile`
        // active tail's second `SquareTileFrame(i, j)` (`:60852-60858`)
        // (A06-0014; the runtime twin runs the same pair).
        if place_underwater_plant(world, 549, x, y - 1, rng) {
            crate::edit::square_tile_frame_gen_worldgen(world, x, y - 1, &mut rng.0);
        }
    }
}

/// `// --- Cactus, Palm Trees, & Coral ---------------------------------------------

/// `WorldGen.cactusWaterWidth`/`Height`/`Limit` (`WorldGen.cs:4312-4316`,
/// values `:86930-86932`) — the middle zone's cactus-vs-palm water box.
const CACTUS_WATER_WIDTH: i32 = 50;
const CACTUS_WATER_HEIGHT: i32 = 25;
const CACTUS_WATER_LIMIT: i32 = 25;
/// `TileID.Cactus` = 80, `TileID.Coral` = 81, `TileID.BeachPiles` = 324,
/// `TileID.SeaOats` = 529, `TileID.OasisPlants` = 530, `TileID.PalmTree` = 323.
const TILE_CACTUS: u16 = 80;
const TILE_CORAL: u16 = 81;
const TILE_BEACH_PILES: u16 = 324;
const TILE_SEA_OATS: u16 = 529;
const TILE_OASIS_PLANTS: u16 = 530;
const TILE_PALM: u16 = 323;
/// `WorldGen.beachDistance` = 380 (`WorldGen.cs:4058`) - the zone margins
/// and the sea-oat/oasis excision band.
pub(crate) const ZONE_MARGIN: i32 = 380;
/// The sand family the palm ground test accepts (`WorldGen.cs:27148`).
const PALM_SOIL: [u16; 4] = [53, 234, 116, 112];
/// `WallID.Sets.AllowsPlantsToGrow` (`WallID.cs:97`) — `DefaultTreeWallTest`.
const ALLOWS_PLANTS: [u16; 27] = [
    0, 150, 138, 145, 107, 152, 140, 139, 141, 106, 245, 315, 317, 63, 64, 65, 66, 67, 68, 69, 81, 70, 264, 268, 265, 74, 80,
];

#[inline]
fn default_tree_wall_test(wall: u16) -> bool {
    ALLOWS_PLANTS.contains(&wall)
}

/// `RollRandomSeaShellStyle` (`WorldGen.cs:45170-45187`): the 5 seashell
/// styles on tile 324 — `Next(2)`, then `Next(10)==0 → 2`, `Next(10)==0 → 3`,
/// `Next(50)==0 → 4` (nested `if`s, so the later rolls re-roll earlier).
fn roll_random_sea_shell_style(rng: &mut Rng) -> i32 {
    let mut result = rng.range(0, 2);
    if rng.chance(10) {
        result = 2;
    }
    if rng.chance(10) {
        result = 3;
    }
    if rng.chance(50) {
        result = 4;
    }
    result
}

/// `WorldGen.PlatformProperTopFrame` (`WorldGen.cs:70153-70165`): the
/// platform's column index (`frameX / 18`) must be one of `0..=7`, `12..=16`
/// or `25..=26`.
#[inline]
fn platform_proper_top_frame(frame_x: i16) -> bool {
    let n = frame_x as i32 / 18;
    if (0..=7).contains(&n) || (12..=16).contains(&n) {
        return true;
    }
    n >= 25 && n <= 26
}

/// `WorldGen.SolidTileAllowBottomSlope` (`WorldGen.cs:70167-70180`): out of
/// world is solid, active + (solid or solidTop), not top-slope unless it is a
/// platform with a proper top frame, not half brick, not wired-inactive.
#[inline]
fn solid_tile_allow_bottom_slope(world: &World, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return true;
    }
    let t = &world.tiles[world.index(x, y)];
    t.active()
        && !t.inactive()
        && ((t.kind as usize) < td::TILE_COUNT
            && (world.tile_solid_live(t.kind) || td::TILE_SOLID_TOP.has(t.kind)))
        && (!t.top_slope()
            || (td::SET_PLATFORMS.has(t.kind) && platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
}

/// `WorldGen.SolidTile2(int i, int j)` (`WorldGen.cs:71253-71270`, condition
/// `:71261`; `A06-0114`): active, live `tileSolid`, slopeless — or a platform
/// with a half-brick/top-slope refinement (the `!halfBrick` tail still
/// excludes half bricks), not wired-inactive.
#[inline]
fn solid_tile_2(world: &World, t: &Tile) -> bool {
    t.active()
        && !t.inactive()
        && (t.kind as usize) < td::TILE_COUNT
        && world.tile_solid_live(t.kind)
        && ((td::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
}

/// `WorldGen.SeaOatWaterCheck` (`WorldGen.cs:58253-58296`): the water-sum
/// probe — the beach band uses the widened 65/25 box with the inverted
/// verdict, the inland band the 45/20 box.
fn sea_oat_water_check(world: &World, x: i32, y: i32) -> bool {
    let (mut num, mut num2, num3) = (45i32, 20i32, 20i32);
    let (mut num5, mut num6) = (46i32, 0u32);
    let beach = x <= ZONE_MARGIN || x >= world.width - ZONE_MARGIN;
    if beach {
        num = 65;
        num2 += 5;
    }
    for i in x - num..=x + num {
        for j in y - num2..=y + num2 {
            if i < 0 || j < 0 || i >= world.width || j >= world.height {
                continue;
            }
            let idx = world.index(i, j);
            if !solid_tile_live(world, &world.tiles[idx]) && world.tiles[idx].liquid > 0 {
                num6 += world.tiles[idx].liquid as u32;
                let d = (i - x).abs();
                if d < num5 {
                    num5 = d;
                }
            }
        }
    }
    if num6 / 255 >= num3 as u32 {
        return !beach;
    }
    beach
}

/// `WorldGen.OasisPlantWaterCheck` (`WorldGen.cs:47506-47536`): the 45/20
/// water sum, with the `x <= beachDistance` skip quirk (the beach columns
/// count no water and fail the check by construction).
fn oasis_plant_water_check(world: &World, x: i32, y: i32) -> bool {
    let (num, num2, num3) = (45i32, 20i32, 20u32);
    let mut num4 = 0u32;
    for i in x - num..=x + num {
        if x <= ZONE_MARGIN || x >= world.width - ZONE_MARGIN {
            continue;
        }
        for j in y - num2..=y + num2 {
            if i < 0 || j < 0 || i >= world.width || j >= world.height {
                continue;
            }
            let idx = world.index(i, j);
            if !solid_tile_live(world, &world.tiles[idx]) {
                num4 += world.tiles[idx].liquid as u32;
            }
        }
    }
    num4 / 255 >= num3
}

/// `WorldGen.PlaceTile(81, …)`'s 1x1 coral slice (`WorldGen.cs:60028-60046`
/// guards + the case-81 write `:60813-60817`): the tile above must be
/// inactive, the tile below active + solid with no half brick or slope; the
/// style is `frameX = 26 * Next(6)` — one RNG word per coral.
fn place_coral(world: &mut World, x: i32, y: i32, rng: &mut Rng) -> bool {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return false;
    }
    let above = world.index(x, y - 1);
    if world.tiles[above].active() {
        return false;
    }
    if y + 1 >= world.height {
        return false;
    }
    let below = world.index(x, y + 1);
    let b = &world.tiles[below];
    // `:60042`: `!active || !tileSolid[type] || halfBrick || slope != 0` —
    // the raw table test (not `SolidTile2`'s `nactive`), so a wired-inactive
    // solid floor is accepted.
    if !b.active()
        || (b.kind as usize) >= td::TILE_COUNT
        || !td::TILE_SOLID.has(b.kind)
        || b.half_brick()
        || b.slope() != 0
    {
        return false;
    }
    let idx = world.index(x, y);
    // `:60070-60073`: `PlaceTile` clears `Tile | TilePaint | Slope` on an
    // inactive target before the case-81 write (`:60813-60817`).
    if !world.tiles[idx].active() {
        clear_place_tile_target(world, x, y);
    }
    let t = &mut world.tiles[idx];
    t.flags |= FLAG_ACTIVE;
    t.kind = TILE_CORAL;
    t.frame_x = (26 * rng.range(0, 6)) as i16;
    t.frame_y = 0;
    t.set_slope(0);
    true
}

/// `WorldGen.PlaceTile(324, …, style)`'s Place1x1 slice
/// (`WorldGen.cs:45642-45650` via `:60732-60736`; `A06-0114`): the ground
/// must pass indexed `SolidTile2(x, y + 1)` or be an `nactive` `tileTable`
/// tile (`:45644`), then frameX re-rolls the shell style and frameY takes the
/// passed style.
fn place_beach_piles(world: &mut World, x: i32, y: i32, style: i32, rng: &mut Rng) {
    if x < 0 || y < 0 || x >= world.width || y + 1 >= world.height {
        return;
    }
    let below = world.index(x, y + 1);
    let floor = &world.tiles[below];
    if !solid_tile_2(world, floor)
        && !(crate::tileobject::nactive(floor) && crate::tileobject::is_tile_table(floor.kind))
    {
        return;
    }
    let idx = world.index(x, y);
    // `:60070-60073`: `PlaceTile` clears `Tile | TilePaint | Slope` on an
    // inactive target before the 324 `Place1x1` dispatch.
    if !world.tiles[idx].active() {
        clear_place_tile_target(world, x, y);
    }
    let t = &mut world.tiles[idx];
    t.flags |= FLAG_ACTIVE;
    t.kind = TILE_BEACH_PILES;
    // `WorldGen.cs:45210`: `frameX = 22 * Next(3)` — the CALLER's
    // `RollRandomSeaShellStyle` is the style (frameY), not a second roll.
    t.frame_x = (22 * rng.range(0, 3)) as i16;
    t.frame_y = (22 * style) as i16;
}

/// `WorldGen.PlantSeaOat` (`WorldGen.cs:58299-58330`).
fn plant_sea_oat(world: &mut World, x: i32, y: i32, rng: &mut Rng) -> bool {
    if x < 0 || y < 0 || x >= world.width || y + 1 >= world.height {
        return false;
    }
    let idx = world.index(x, y);
    let here = &world.tiles[idx];
    if here.wall > 0 || here.active() || here.liquid > 0 {
        return false;
    }
    let below = world.index(x, y + 1);
    if !solid_tile_allow_bottom_slope(world, x, y + 1)
        || !PALM_SOIL.contains(&world.tiles[below].kind)
    {
        return false;
    }
    if !sea_oat_water_check(world, x, y) {
        return false;
    }
    // `:58313-58318`: the soil's paint/coating snapshot, applied after the
    // active/type/frame write (`UseBlockColors`).
    let coating = coating_at(world, x, y + 1);
    {
        let t = &mut world.tiles[idx];
        t.flags |= FLAG_ACTIVE;
        t.set_slope(0);
        t.flags &= !FLAG_HALF_BRICK;
        t.kind = TILE_SEA_OATS;
        t.frame_x = (rng.range(0, 5) * 18) as i16;
        t.frame_y = 0;
    }
    apply_coating(world, x, y, coating);
    true
}

/// `WorldGen.GrowSeaOat` (`WorldGen.cs:58342-58352`).
fn grow_sea_oat(t: &mut Tile) {
    if t.frame_x < 180 {
        t.frame_x += 90;
    }
}

/// `WorldGen.PlaceOasisPlant` (`WorldGen.cs:48003-48078`): the 3x2 plant —
/// `Next(9)` for the frame column first (before the bounds gate), the
/// occupancy scan, the water check, and the KillTile strip across the box.
fn place_oasis_plant(world: &mut World, x: i32, y: i32, kind: u16, rng: &mut Rng) {
    let num = rng.range(0, 9);
    let num2 = 0i32;
    if x < ZONE_MARGIN || x > world.width - ZONE_MARGIN || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag = true;
    for i in x - 1..x + 2 {
        for j in y - 1..y + 1 {
            let idx = world.index(i, j);
            if world.tiles[idx].active() && world.tiles[idx].kind != TILE_SEA_OATS {
                flag = false;
            }
            if world.tiles[idx].liquid > 0 {
                flag = false;
            }
        }
        let below = world.index(i, y + 1);
        if !solid_tile_live(world, &world.tiles[below])
            || !PALM_SOIL.contains(&world.tiles[below].kind)
        {
            flag = false;
        }
    }
    if !flag || !oasis_plant_water_check(world, x, y) {
        return;
    }
    for k in x - 1..x + 2 {
        for l in y - 1..y + 1 {
            let idx = world.index(k, l);
            if world.tiles[idx].active() {
                // `WorldGen.cs:48046-48049`: the C# calls the full
                // `KillTile(k, l, fail: false, effectOnly: false, noItem: true)`
                // (`:64145`, gen tail `:64514-64547`), not a bare strip.
                super::dungeon_room_content::kill_tile_gen(world, k, l);
            }
        }
    }
    let num3 = (54 * num) as i16;
    let num4 = (36 * num2) as i16;
    for k in x - 1..x + 2 {
        let idx = world.index(k, y - 1);
        let t = &mut world.tiles[idx];
        t.flags |= FLAG_ACTIVE;
        t.frame_y = num4;
        t.frame_x = num3 + (k - (x - 1)) as i16 * 18;
        t.kind = kind;
    }
    // `WorldGen.cs:48066-48077`: the bottom half (frameY + 18) at row Y.
    for k in x - 1..x + 2 {
        let idx = world.index(k, y);
        let t = &mut world.tiles[idx];
        t.flags |= FLAG_ACTIVE;
        t.frame_y = num4 + 18;
        t.frame_x = num3 + (k - (x - 1)) as i16 * 18;
        t.kind = kind;
    }
}

/// `WorldGen.cs:27189`'s lean-step boolean, with the exact C# short-circuit
/// draw chain:
/// `!(num6 < 0.25) && ((num6 < 0.5 && Next(13)==0) || (num6 < 0.7 && Next(9)==0)
/// || !(num6 < 0.95) || Next(5) != 0 || true)`.
/// The `|| true` makes the step unconditional for `num6 >= 0.25`; the number
/// of draws is 3 / 2 / 1 / 0 across the `[.25,.5) / [.5,.7) / [.7,.95) / >=.95`
/// bands (A8-3).
fn palm_lean_step(num6: f64, rng: &mut Rng) -> bool {
    if num6 < 0.25 {
        return false;
    }
    let first =
        num6 < 0.5 && rng.chance(13);
    let second = !first && num6 < 0.7 && rng.chance(9);
    if first || second {
        return true;
    }
    if !(num6 < 0.95) {
        return true;
    }
    // The `Next(5) != 0` operand is drawn, then `|| true` makes the step
    // unconditional whatever it returned.
    let _ = rng.chance(5);
    true
}


/// `WorldGen.GrowPalmTree` (`WorldGen.cs:27391-27481`): the palm trunk on
/// tile 323 — the ground/slope/water/wall guards, the 2x1 ground clear box
/// and the trunk clearance box (`EmptyTileCheck(…, 20)` — saplings allowed),
/// then the frame table (base 66, trunk 22·Next(0,3), top 22·Next(4,7),
/// frameY the lean walk) and the ground's `BlockColorAndCoating` snapshot
/// (`:27408`) applied via `UseBlockColors` to every trunk cell
/// (`:27450`/`:27459`/`:27476`). `RangeFrame`/`NetMessage` do not exist in
/// the port. The `tenthAnniversaryWorld && !isGeneratingOrLoadingWorld`
/// colour override (`:27409-27412`) never runs during worldgen.
pub(crate) fn grow_palm_tree(
    world: &mut World,
    i: i32,
    y: i32,
    addon: i32,
    ignore_walls: bool,
    rng: &mut Rng,
) -> bool {
    if i < 0 || y < 0 || i >= world.width || y >= world.height {
        return false;
    }
    let mut num = y;
    // The 20-walk (`:27398-27405`).
    while world.tile(i, num).is_some_and(|t| t.active() && t.kind == 20) {
        num += 1;
        if num >= world.height {
            return false;
        }
    }
    // `:27408`: `TileColorCache cache = Main.tile[i, num].BlockColorAndCoating();`.
    let tile_coating = coating_at(world, i, num);
    // The guards (`:27413-27427`).
    {
        let tile = &world.tiles[world.index(i, num)];
        let tile2 = &world.tiles[world.index(i, num - 1)];
        if !tile.active() || tile.half_brick() || tile.slope() != 0 {
            return false;
        }
        if (!ignore_walls && !default_tree_wall_test(tile2.wall)) || tile2.liquid != 0 {
            return false;
        }
        if !PALM_SOIL.contains(&tile.kind) {
            return false;
        }
    }
    let num2 = 20 + addon;
    if !empty_tile_check(world, i, i, num - 2, num - 1, 20) {
        return false;
    }
    if !empty_tile_check(world, i - 1, i + 1, num - num2, num - 3, 20) {
        return false;
    }
    let num3 = rng.range(10, 21) + addon;
    let num4 = rng.range(-8, 9) * 2;
    let mut num5: i16 = 0;
    for j in 0..num3 {
        let idx = world.index(i, num - 1 - j);
        if j == 0 {
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = TILE_PALM;
            t.frame_x = 66;
            t.frame_y = 0;
        } else if j == num3 - 1 {
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = TILE_PALM;
            t.frame_x = (22 * rng.range(4, 7)) as i16;
            t.frame_y = num5;
        } else {
            // The lean walk (`:27185-27193`): the exact short-circuit chain.
            if num5 as i32 != num4 {
                let num6 = j as f64 / num3 as f64;
                if palm_lean_step(num6, rng) {
                    num5 += (num4.signum() * 2) as i16;
                }
            }
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = TILE_PALM;
            t.frame_x = (22 * rng.range(0, 3)) as i16;
            t.frame_y = num5;
        }
        // `:27450`/`:27459`/`:27476`: `tile.UseBlockColors(cache)`.
        apply_coating(world, i, num - 1 - j, tile_coating);
    }
    true
}

/// `TryGrowingTreeByType(323, …)` (`WorldGen.cs:30343-30353`).
#[inline]
fn try_growing_palm(world: &mut World, x: i32, y: i32, rng: &mut Rng) -> bool {
    grow_palm_tree(world, x, y, 0, false, rng)
}

/// `WorldGen.GrowCactus` (`WorldGen.cs:57129-57350`) — the full port. The
/// `SquareTileFrame`/`NetMessage` arms do not exist in the port (the later
/// framing pass owns them).
pub(crate) fn grow_cactus(world: &mut World, i: i32, j: i32, rng: &mut Rng) {
    if j <= 0 || i < 0 || j >= world.height || i >= world.width {
        return;
    }
    let mut num = i;
    let mut num2 = j;
    let (tile_kind, tile_notactive, tile_half, _tile_slope, above_liquid) = {
        let t = &world.tiles[world.index(i, j)];
        let t2 = &world.tiles[world.index(i, j - 1)];
        (
            t.kind,
            // `WorldGen.cs:57139`: `!tile.nactive()` — active and not wired-inactive.
            !t.active() || t.inactive(),
            t.half_brick(),
            t.slope() != 0,
            t2.liquid > 0,
        )
    };
    // `CopyPaintAndCoating(tile)` reads the seed cell (`WorldGen.cs:57137`)
    // for every growth write below.
    let tile_coating = coating_at(world, i, j);
    if tile_notactive
        || tile_half
        // `WorldGen.cs:57139`: `(!isGeneratingOrLoadingWorld && slope != 0)`
        // — during worldgen the slope check is skipped.
        || (tile_kind != TILE_CACTUS && !PALM_SOIL.contains(&tile_kind))
        || above_liquid
    {
        return;
    }
    // The water box (`:57144-57153`).
    let mut sum = 0u32;
    for k in (i - CACTUS_WATER_WIDTH)..(i + CACTUS_WATER_WIDTH) {
        for l in (j - CACTUS_WATER_HEIGHT)..(j + CACTUS_WATER_HEIGHT) {
            if k >= 0 && l >= 0 && k < world.width && l < world.height {
                sum += world.tiles[world.index(k, l)].liquid as u32;
            }
        }
    }
    // `:57154`: `(!remixWorld || !(j > worldSurface)) && water > limit`.
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    if (!remix || !((j as f64) > world.world_surface)) && sum / 255 > CACTUS_WATER_LIMIT as u32 {
        return;
    }
    // C# `Main.tileFrameImportant[80]` is never set (`Main.cs:7969-7971` skips
    // 80 between 79 and 81): cactus 80 is NOT frame-important and is framed by
    // `CactusFrame` (`framing.rs` `cactus_frame_of`), so the per-world mirror
    // must stay false here.
    if PALM_SOIL.contains(&tile_kind) {
        // The sand arm (`:57158-57220`): the neighbours-above clear, the
        // 13x5 census, the 1-in-2 slope flatten and the tile-80 plant.
        let above = world.index(i, j - 1);
        let left_above = world.index(i - 1, j - 1);
        let right_above = world.index(i + 1, j - 1);
        if world.tiles[above].active()
            || world.tiles[left_above].active()
            || world.tiles[right_above].active()
        {
            return;
        }
        let mut num4 = 0;
        let mut num5 = 0;
        'census: for m in (i - 6)..=(i + 6) {
            for n in (j - 3)..=(j + 1) {
                // `:57170`: `if (!InWorld(m, n, 5)) continue;` (`:9640-9647`).
                if m < 5 || n < 5 || m >= world.width - 5 || n >= world.height - 5 {
                    continue;
                }
                let idx = world.index(m, n);
                if !world.tiles[idx].active() {
                    continue;
                }
                if world.tiles[idx].kind == TILE_CACTUS {
                    num4 += 1;
                    if num4 >= 4 {
                        return;
                    }
                }
                if PALM_SOIL.contains(&world.tiles[idx].kind) {
                    num5 += 1;
                    if num5 > 10 {
                        break 'census;
                    }
                }
            }
            if num5 > 10 {
                break;
            }
        }
        if num5 > 10 {
            if rng.chance(2) {
                let idx = world.index(i, j);
                world.tiles[idx].set_slope(0);
            }
            let idx = world.index(i, j - 1);
            let t = &mut world.tiles[idx];
            t.flags |= FLAG_ACTIVE;
            t.kind = TILE_CACTUS;
            // `:57214`: `tile2.CopyPaintAndCoating(tile)`.
            apply_coating(world, i, j - 1, tile_coating);
            // `WorldGen.SquareTileFrame(num, num2 - 1)` (`WorldGen.cs:57219`).
            crate::edit::square_tile_frame_gen_legacy(world, i, j - 1);
        }
    } else {
        // The cactus arm (`:57222-57349`): the walk up the column, the
        // branch scans, the density gate and the three growth writes.
        if tile_kind != TILE_CACTUS {
            return;
        }
        while world.tile(num, num2).is_some_and(|t| t.active() && t.kind == TILE_CACTUS) {
            num2 += 1;
            if num2 >= world.height {
                return;
            }
            let cur = world.index(num, num2);
            if !(world.tiles[cur].active() && world.tiles[cur].kind == TILE_CACTUS) {
                let l1 = world.index(num - 1, num2);
                let l2 = world.index(num - 1, num2 - 1);
                if world.tiles[l1].active()
                    && world.tiles[l1].kind == TILE_CACTUS
                    && world.tiles[l2].active()
                    && world.tiles[l2].kind == TILE_CACTUS
                    && num >= i
                {
                    num -= 1;
                }
                let r1 = world.index(num + 1, num2);
                let r2 = world.index(num + 1, num2 - 1);
                if world.tiles[r1].active()
                    && world.tiles[r1].kind == TILE_CACTUS
                    && world.tiles[r2].active()
                    && world.tiles[r2].kind == TILE_CACTUS
                    && num <= i
                {
                    num += 1;
                }
            }
        }
        let num6 = num2 - 1 - j;
        let num7 = i - num;
        num = i - num7;
        num2 = j;
        let num8 = 11 - num6;
        let mut num9 = 0;
        for num10 in (num - 2)..=(num + 2) {
            for num11 in (num2 - num8)..=(num2 + num6) {
                if num10 < 0 || num11 < 0 || num10 >= world.width || num11 >= world.height {
                    continue;
                }
                let idx = world.index(num10, num11);
                if world.tiles[idx].active() && world.tiles[idx].kind == TILE_CACTUS {
                    num9 += 1;
                }
            }
        }
        let cap = if world.seeds.contains(crate::seeds::SeedFlags::DRUNK) {
            rng.range(11, 20)
        } else {
            rng.range(11, 13)
        };
        if num9 >= cap {
            return;
        }
        num = i;
        num2 = j;
        if num7 == 0 {
            if num6 == 0 {
                let idx = world.index(num, num2 - 1);
                if !world.tiles[idx].active() {
                    let t = &mut world.tiles[idx];
                    t.flags |= FLAG_ACTIVE;
                    t.kind = TILE_CACTUS;
                    // `:57281`: `CopyPaintAndCoating(tile)`.
                    apply_coating(world, num, num2 - 1, tile_coating);
                    // `WorldGen.SquareTileFrame(num, num2 - 1)` (`:57282`).
                    crate::edit::square_tile_frame_gen_legacy(world, num, num2 - 1);
                }
                return;
            }
            let (mut flag, mut flag2) = (false, false);
            {
                let here = world.index(num, num2 - 1);
                if world.tiles[here].active() && world.tiles[here].kind == TILE_CACTUS {
                    let left = [(-1, 0), (-2, 1), (-1, -1), (-1, 1), (-2, 0)];
                    if left
                        .iter()
                        .all(|&(dx, dy)| !world.tile(num + dx, num2 + dy).is_some_and(|t| t.active()))
                    {
                        flag = true;
                    }
                    let right = [(1, 0), (2, 1), (1, -1), (1, 1), (2, 0)];
                    if right
                        .iter()
                        .all(|&(dx, dy)| !world.tile(num + dx, num2 + dy).is_some_and(|t| t.active()))
                    {
                        flag2 = true;
                    }
                }
            }
            let num12 = rng.range(0, 3);
            if num12 == 0 && flag {
                let idx = world.index(num - 1, num2);
                let t = &mut world.tiles[idx];
                t.flags |= FLAG_ACTIVE;
                t.kind = TILE_CACTUS;
                // `:57308`: `CopyPaintAndCoating(tile)`.
                apply_coating(world, num - 1, num2, tile_coating);
                // `WorldGen.SquareTileFrame(num - 1, num2)` (`:57309`).
                crate::edit::square_tile_frame_gen_legacy(world, num - 1, num2);
            } else if num12 == 1 && flag2 {
                let idx = world.index(num + 1, num2);
                let t = &mut world.tiles[idx];
                t.flags |= FLAG_ACTIVE;
                t.kind = TILE_CACTUS;
                // `:57319`: `CopyPaintAndCoating(tile)`.
                apply_coating(world, num + 1, num2, tile_coating);
                // `WorldGen.SquareTileFrame(num + 1, num2)` (`:57320`).
                crate::edit::square_tile_frame_gen_legacy(world, num + 1, num2);
            } else if num6 < rng.range(2, 8) {
                let l = world.index(num - 1, num2 - 1);
                let r = world.index(num + 1, num2 - 1);
                let up = world.index(num, num2 - 1);
                let l_ok = !world.tiles[l].active() || world.tiles[l].kind != TILE_CACTUS;
                let r_ok = !world.tiles[r].active() || world.tiles[r].kind != TILE_CACTUS;
                if l_ok && r_ok && !world.tiles[up].active() {
                    let t = &mut world.tiles[up];
                    t.flags |= FLAG_ACTIVE;
                    t.kind = TILE_CACTUS;
                    // `:57330`: `CopyPaintAndCoating(tile)`.
                    apply_coating(world, num, num2 - 1, tile_coating);
                    // `WorldGen.SquareTileFrame(num, num2 - 1)` (`:57331`).
                    crate::edit::square_tile_frame_gen_legacy(world, num, num2 - 1);
                }
            }
        } else {
            let up = world.index(num, num2 - 1);
            let up2 = world.index(num, num2 - 2);
            let lean = world.index(num + num7, num2 - 1);
            let anchor = world.index(num - num7, num2 - 1);
            if !world.tiles[up].active()
                && !world.tiles[up2].active()
                && !world.tiles[lean].active()
                && world.tiles[anchor].active()
                && world.tiles[anchor].kind == TILE_CACTUS
            {
                let t = &mut world.tiles[up];
                t.flags |= FLAG_ACTIVE;
                t.kind = TILE_CACTUS;
                // `:57342`: `CopyPaintAndCoating(tile)`.
                apply_coating(world, num, num2 - 1, tile_coating);
                // `WorldGen.SquareTileFrame(num, num2 - 1)` (`:57343`).
                crate::edit::square_tile_frame_gen_legacy(world, num, num2 - 1);
            }
        }
    }
}

/// `WorldGen.PlantCactus` (`WorldGen.cs:54702-54711`).
fn plant_cactus(world: &mut World, i: i32, j: i32, rng: &mut Rng) {
    grow_cactus(world, i, j, rng);
    for _ in 0..150 {
        let x = rng.range(i - 1, i + 2);
        let y = rng.range(j - 10, j + 2);
        grow_cactus(world, x, y, rng);
    }
}

/// `Cactus, Palm Trees, & Coral` (`WorldGen.cs:21487-21698`): the oasis
/// block (`:21503-21540`) over `GenVars.numOasis` (W4-d103: the Oasis pass
/// now writes the ledger) and the three zones' depth and shallow arms.
/// The middle (cactus) zone keeps the faithful water box and the 1-in-4
/// palm, with `PlantCactus` growing the cactus.
pub(crate) fn cactus_palm_trees_and_coral(
    world: &mut World,
    gv: &GenVars,
    layers: &Layers,
    rng: &mut Rng,
) {
    let (num2, max_x, max_y) = (400i32, world.width, world.height);
    // `:21492-21496`: `int num = 8; if (remixWorldGen) num = 2;`.
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let num = if remix { 2 } else { 8 };
    let num3 = rng.range(3, 13);
    let num4 = rng.range(3, 13);
    let _num5 = rng.range(2, 6);
    let _num6 = rng.range(2, 6);
    let num7 = 380;
    // The oasis block (`:21503-21540`): palms at 1.0 (0.13 near an
    // existing palm), sea oats and oasis plants over each basin's box.
    for oi in 0..gv.num_oasis as usize {
        let (ox, oy) = gv.oasis_position[oi];
        let num8 = (gv.oasis_width[oi] as f64 * 1.5) as i32;
        for j in ox - num8..=ox + num8 {
            if j < 0 || j >= max_x {
                continue;
            }
            for k in oy - gv.oasis_height..=oy + gv.oasis_height {
                if k < 0 || k >= max_y {
                    continue;
                }
                let mut num9 = 1.0;
                let num10 = 8;
                'palm_scan: for l in j - num10..=j + num10 {
                    for m in k - num10..=k + num10 {
                        if l < 0 || m < 0 || l >= max_x || m >= max_y {
                            continue;
                        }
                        let t = &world.tiles[world.index(l, m)];
                        if t.active() && t.kind == TILE_PALM {
                            num9 = 0.13;
                            break 'palm_scan;
                        }
                    }
                }
                if rng.next_f64() < num9 {
                    try_growing_palm(world, j, k, rng);
                }
                if plant_sea_oat(world, j, k, rng) {
                    if rng.chance(2) {
                        let idx = world.index(j, k);
                        grow_sea_oat(&mut world.tiles[idx]);
                    }
                    if rng.chance(2) {
                        let idx = world.index(j, k);
                        grow_sea_oat(&mut world.tiles[idx]);
                    }
                }
                place_oasis_plant(world, j, k, TILE_OASIS_PLANTS, rng);
            }
        }
    }
    // `:21569-21573`: `worldSurface - 1`, or `maxTilesY - 50` on Remix.
    let num13 = if remix {
        (max_y - 50) as f64
    } else {
        layers.world_surface - 1.0
    };
    for n in 0..3 {
        let (num11, num12, flag, max_value) = match n {
            0 => (5, num7, false, num3),
            1 => (num2, max_x - num2, true, num),
            _ => (max_x - num7, max_x - 5, false, num4),
        };
        for num14 in num11..num12 {
            if rng.range(0, max_value) == 0 {
                // The depth arm (`:21578-21676`).
                for num15 in 0..(num13 as i32) {
                    let idx = world.index(num14, num15);
                    let tile_ok = world.tiles[idx].active()
                        && (world.tiles[idx].kind == 53
                            || world.tiles[idx].kind == 112
                            || world.tiles[idx].kind == 234);
                    if !tile_ok {
                        continue;
                    }
                    let above = world.index(num14, num15 - 1);
                    if world.tiles[above].active() || world.tiles[above].wall != 0 {
                        continue;
                    }
                    if flag {
                        // The middle zone (`:21586-21652`): the remix arm
                        // branches above/below the surface (palm first, then
                        // the `Next(3)` cactus miss), the classic arm keeps
                        // the 50/25/25 water box only.
                        if remix && (num15 as f64) > layers.world_surface {
                            // `:21590-21601`: the 53/53 sand pair unlocks
                            // the palm; the cactus follows only on the
                            // `Next(3)` miss AND an empty cell above.
                            let here = world.index(num14, num15);
                            let sand_pair = solid_tile_live(world, &world.tiles[here])
                                && world
                                    .tile(num14, num15 + 1)
                                    .is_some_and(|t| t.active() && t.kind == TILE_SAND)
                                && world
                                    .tile(num14, num15 + 2)
                                    .is_some_and(|t| t.active() && t.kind == TILE_SAND);
                            if sand_pair {
                                try_growing_palm(world, num14, num15, rng);
                                if !world
                                    .tile(num14, num15 - 1)
                                    .is_some_and(|t| t.active())
                                    && rng.chance(3)
                                {
                                    plant_cactus(world, num14, num15, rng);
                                }
                            }
                        } else {
                            // `:21602-21624` (remix, at/below the surface)
                            // and `:21626-21651` (classic): the water box.
                            let mut sum = 0u32;
                            for k in (num14 - CACTUS_WATER_WIDTH)..(num14 + CACTUS_WATER_WIDTH) {
                                for l in (num15 - CACTUS_WATER_HEIGHT)..(num15 + CACTUS_WATER_HEIGHT) {
                                    if k >= 0 && l >= 0 && k < max_x && l < max_y {
                                        sum += world.tiles[world.index(k, l)].liquid as u32;
                                    }
                                }
                            }
                            if sum / 255 > CACTUS_WATER_LIMIT as u32 {
                                if rng.chance(4) {
                                    try_growing_palm(world, num14, num15, rng);
                                }
                            } else {
                                plant_cactus(world, num14, num15, rng);
                            }
                        }
                    } else {
                        // The beach zones (`:21653-21676`).
                        let w2 = world.index(num14, num15 - 2);
                        let w3 = world.index(num14, num15 - 3);
                        let w4 = world.index(num14, num15 - 4);
                        if world.tiles[w2].liquid == 255
                            && world.tiles[w3].liquid == 255
                            && world.tiles[w4].liquid == 255
                        {
                            if rng.chance(2) {
                                place_coral(world, num14, num15 - 1, rng);
                            } else {
                                let style = roll_random_sea_shell_style(rng);
                                place_beach_piles(world, num14, num15 - 1, style, rng);
                            }
                            break;
                        }
                        if world.tiles[w2].liquid == 0 && (num15 as f64) < layers.world_surface {
                            let style = roll_random_sea_shell_style(rng);
                            place_beach_piles(world, num14, num15 - 1, style, rng);
                            break;
                        }
                    }
                }
            } else {
                // The shallow arm (`:21679-21693`).
                for num22 in 0..(num13 as i32) {
                    if plant_sea_oat(world, num14, num22, rng) {
                        if rng.chance(2) {
                            let idx = world.index(num14, num22);
                            grow_sea_oat(&mut world.tiles[idx]);
                        }
                        if rng.chance(2) {
                            let idx = world.index(num14, num22);
                            grow_sea_oat(&mut world.tiles[idx]);
                        }
                    }
                    place_oasis_plant(world, num14, num22, TILE_OASIS_PLANTS, rng);
                }
            }
        }
    }
}
// `KillTile`'s generation-time strip (`WorldGen.cs:64145`, the
// `isGeneratingOrLoadingWorld → noItem` path `:64174-64177`, tail
// `:64514-64547`): shared with the dungeon furniture code — inactive,
// halfBrick/inActive/slope cleared, type 0, frames -1, paint and coating
// cleared, `frameNumber` 0, wall and liquid kept. The item-drop / net arms
// do not exist in the port; the `SquareTileFrame` reframe is the port's later
// framing pass.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    fn flat(w: i32, h: i32) -> World {
        World::new("ocean".into(), w, h)
    }

    /// DW-2.1: the Ocean Sand draw sequence — the centre re-roll, the i==1
    /// full-draw burn, the two `Next(5)` per sand tile — replays against an
    /// independent ledger on a flat world. The world starts solid, so every
    /// band's first active tile is row 0 and the sand writes are gated by
    /// the `Next(5)` margins only (the bands' true wedge depth is untestable
    /// on a filled world — the draw EQUALITY is the pin).
    #[test]
    fn ocean_sand_draw_ledger() {
        let (w, h) = (400, 300);
        let mut world = flat(w, h);
        for x in 0..w {
            for y in 0..h {
                let i = world.index(x, y);
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut gv = GenVars::default();
        gv.left_beach_end = 120;
        gv.right_beach_start = 280;
        let layers = super::super::terrain::Layers {
            avg_surface: 100.0,
            world_surface: 110.0,
            rock_layer: 160.0,
            hell_top: 250,
            surface_low: 90.0,
            surface_high: 110.0,
            rock_low: 150.0,
            rock_high: 160.0,
        };
        let mut a = Rng(0x5EED);
        let mut gva = gv.clone();
        ocean_sand(&mut world, &mut gva, &layers, &mut a);

        // The ledger: same world, same anchors, independent Rng replay.
        let mut wb = flat(w, h);
        for x in 0..w {
            for y in 0..h {
                let i = wb.index(x, y);
                wb.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut rep = Rng(0x5EED);
        for i in 0..3i32 {
            let mut num = rep.range(0, w);
            // `WorldGen.cs:11623-11626`: the int `num` is compared against the
            // double `0.4 * maxTilesX` / `0.6 * maxTilesX` products.
            while (num as f64) > w as f64 * 0.4 && (num as f64) < w as f64 * 0.6 {
                num = rep.range(0, w);
            }
            let mut num2 = rep.range(35, 90);
            if i == 1 {
                let num3 = w as f64 / 4200.0;
                num2 += (rep.range(20, 40) as f64 * num3) as i32;
            }
            if rep.chance(3) {
                num2 *= 2;
            }
            if i == 1 {
                num2 *= 2;
            }
            let num4 = num - num2;
            let mut nb = rep.range(35, 90);
            if rep.chance(3) {
                nb *= 2;
            }
            if i == 1 {
                nb *= 2;
            }
            let num5 = num + nb;
            let num4 = if num4 < 0 { 0 } else { num4 };
            let num5 = if num5 > w { w } else { num5 };
            let (num4, num5) = match i {
                0 => (0, gv.left_beach_end),
                2 => (gv.right_beach_start, w),
                _ => continue,
            };
            let mut num6 = rep.range(50, 100);
            for j in num4..num5 {
                if rep.chance(2) {
                    num6 += rep.range(-1, 2);
                    if num6 < 50 {
                        num6 = 50;
                    }
                    if num6 > 200 {
                        num6 = 200;
                    }
                }
                // `WorldGen.cs:11688-11690`: the scan bound is the double mid-line.
                let mid_scan = (layers.world_surface + layers.rock_layer) / 2.0;
                let mut k = 0;
                while (k as f64) < mid_scan && !wb.tile(j, k).is_some_and(|t| t.active()) {
                    k += 1;
                }
                if (k as f64) >= mid_scan {
                    continue;
                }
                let is_mid = j == (num4 + num5) / 2;
                if is_mid && rep.chance(6) {
                    let n = gv.num_pyr;
                    if (n as usize) >= gv.pyr_x.len() {
                        gv.pyr_x.resize(n as usize + 4, 0);
                        gv.pyr_y.resize(n as usize + 4, 0);
                    }
                    gv.pyr_x[n as usize] = j;
                    gv.pyr_y[n as usize] = k;
                    gv.num_pyr = n + 1;
                }
                let mut num7 = num6;
                if j - num4 < num7 {
                    num7 = j - num4;
                }
                if num5 - j < num7 {
                    num7 = num5 - j;
                }
                num7 += rep.range(0, 5);
                for l in k..k + num7 {
                    if j > num4 + rep.range(0, 5) && j < num5 - rep.range(0, 5) {
                        let i = wb.index(j, l);
                        wb.tiles[i].kind = TILE_SAND;
                    }
                }
            }
        }
        assert_eq!(world.tiles.len(), wb.tiles.len());
        // The worlds must match tile-for-tile after the pass — the ledger
        // replay proves the draw sequence (both sandifying and leaving
        // untouched columns alike).
        for (n, (ta, tb)) in world.tiles.iter().zip(wb.tiles.iter()).enumerate() {
            assert_eq!(
                (ta.kind, ta.active(), ta.wall),
                (tb.kind, tb.active(), tb.wall),
                "tile {n} diverges"
            );
        }
    }

    /// DW-2.2: the Beaches prism — the air/water/sand layering, the `127`
    /// surface rows, the wall-0 wipe and the `shellStart*` anchors.
    #[test]
    fn beaches_carves_the_prism() {
        let (w, h) = (600, 200);
        let mut world = flat(w, h);
        // A solid flat ground: the carve's anchor scan finds it.
        for x in 0..w {
            for y in 40..h {
                let i = world.index(x, y);
                world.tiles[i].flags |= FLAG_ACTIVE;
                world.tiles[i].kind = TILE_SAND;
                if (43..57).contains(&y) {
                    world.tiles[i].wall = 1;
                }
            }
        }
        let mut gv = GenVars::default();
        gv.left_beach_end = 200;
        gv.right_beach_start = 400;
        // The wall probe: walls sit at rows 43..56 (above the water line in
        // the test's flat ground), inside the carve's column range.
        let mut rng = Rng(0x5EED);
        beaches(&mut world, &mut gv, &mut rng);
        // The left prism: columns [0, 275) carry air and water above a sand
        // floor. The anchor scan finds the flat ground at row 40, so the
        // carve's k-range covers the wall rows — every carved column's wall
        // in the range is wiped, and the inland columns are untouched.
        let (mut water, mut sand_rows) = (0, 0);
        for x in 0..275 {
            for y in 0..200 {
                let t = &world.tiles[world.index(x, y)];
                if t.liquid > 0 {
                    water += 1;
                }
                if t.active() && t.kind == TILE_SAND {
                    sand_rows += 1;
                }
            }
        }
        assert!(water > 200, "the prism is flooded ({water})");
        assert!(sand_rows > 200, "the seafloor is sand ({sand_rows})");
        // The left carve covers [0, 275) forced, capped here by
        // `leftBeachEnd - 50` = 150 (the probe shows the water starting at
        // the anchor row 44, so the wall wipe runs over the full carve
        // range). Every carved column's wall rows are wiped; the inland
        // columns keep theirs.
        let unwiped = (0..150).any(|x| (43..57).any(|y| world.tile(x, y).is_some_and(|t| t.wall != 0)));
        assert!(!unwiped, "the carved columns lose their walls");
        let kept = (400..500).any(|x| (43..57).any(|y| world.tile(x, y).is_some_and(|t| t.wall != 0)));
        assert!(kept, "the inland columns are untouched");
        assert!(gv.shell_start_y_left > 0, "the left anchor is recorded");
        assert!(gv.shell_start_x_left > 0, "the first-surface column is recorded");
        assert!(gv.shell_start_y_right > 0, "the right anchor is recorded");
    }

    /// DW-2.3: `TuneOceanDepth`'s factor table — the depth curve is monotone
    /// in count within each arm and the two arms differ at the extremes.
    #[test]
    fn tune_ocean_depth_curves() {
        let mut rng = Rng(42);
        let mut normal = 1.0f64;
        for c in 1..260 {
            normal = tune_ocean_depth(c, normal, false, &mut rng);
        }
        let mut rng = Rng(42);
        let mut florida = 1.0f64;
        for c in 1..260 {
            florida = tune_ocean_depth(c, florida, true, &mut rng);
        }
        assert!(normal > 20.0, "the normal shelf deepens ({normal})");
        assert!(florida > 20.0, "the florida shelf deepens ({florida})");
        assert!(
            (normal - florida).abs() > 1.0,
            "the two curves are different shapes"
        );
    }

    /// A1-7: `count >= 255` matches no C# branch, so `TuneOceanDepth` must not
    /// draw. The old port burned one `Next(10, 20)` unconditionally.
    #[test]
    fn a1_7_count_at_or_above_255_draws_nothing() {
        for count in [255, 256, 400] {
            let mut rng = Rng(42);
            let before = rng.0.clone();
            let depth = tune_ocean_depth(count, 7.5, false, &mut rng);
            assert_eq!(depth, 7.5);
            assert_eq!(rng.0, before, "count {count} must not advance the stream");
            let mut florida_rng = Rng(42);
            let before = florida_rng.0.clone();
            let depth = tune_ocean_depth(count, 7.5, true, &mut florida_rng);
            assert_eq!(depth, 7.5);
            assert_eq!(florida_rng.0, before, "florida count {count}");
        }
        // A taken branch still draws exactly one word.
        let mut rng = Rng(42);
        let before = rng.0.clone();
        let _ = tune_ocean_depth(1, 0.0, false, &mut rng);
        assert_ne!(rng.0, before);
    }

    /// DW-2.4: `GravitatingSandCleanup` refills the gap under a falling tile
    /// with the falling type, and leaves the other columns alone.
    #[test]
    fn gravitating_sand_refills_the_gap() {
        let mut world = flat(10, 60);
        for i in 0..600 {
            world.tiles[i].flags |= FLAG_ACTIVE;
            world.tiles[i].kind = TILE_SAND;
        }
        // An air gap at rows 40..44 in column 5.
        for y in 40..44 {
            let idx = world.index(5, y);
            world.tiles[idx] = crate::tile::Tile::default();
        }
        // A solid 1-tile hole below: the `num2 != num - 1` guard skips the
        // adjacent case, so the column below the gap counts.
        gravitating_sand(&mut world, 50.0);
        for y in 40..44 {
            let t = &world.tiles[world.index(5, y)];
            assert!(t.active() && t.kind == TILE_SAND, "the gap at {y} is refilled");
        }
    }

    /// The test world for the cave walkers: a solid sand block with a flat
    /// seafloor, water above it and walls below — what `Beaches` leaves.
    fn cave_world(w: i32, h: i32, floor: i32) -> World {
        let mut world = World::new("cave".into(), w, h);
        for x in 0..w {
            for y in floor..h {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
                if y > floor + 2 {
                    world.tiles[i].wall = 1;
                }
                if y < floor + 12 {
                    world.tiles[i].liquid = 255;
                }
            }
        }
        world
    }

    fn cave_layers() -> Layers {
        Layers {
            avg_surface: 40.0,
            world_surface: 50.0,
            rock_layer: 120.0,
            hell_top: 260,
            surface_low: 30.0,
            surface_high: 50.0,
            rock_low: 110.0,
            rock_high: 120.0,
        }
    }

    /// DW-3.1: the wrapper's dungeon-side gate — the default `GenVars` coin
    /// is Right (`dungeon_side_left == false`), so only the RIGHT ocean takes
    /// the `Next(3)` roll (the left side is skipped before any draw, per the
    /// C# short-circuit `i != 0 || dungeonSide < Right`, `WorldGen.cs:15250`).
    /// The wrapper is pinned as a composition: replaying the right-side roll
    /// + anchor on an independent Rng must reproduce the wrapper's world
    /// exactly — a left-side run would consume its own roll and diverge. The
    /// drawn Left coin flips the gate (the second half).
    #[test]
    fn ocean_caves_gates_on_the_dungeon_side() {
        for seed in 0..16u64 {
            let mut a = cave_world(600, 300, 60);
            let mut gva = GenVars::default();
            ocean_caves(&mut a, &mut gva, &cave_layers(), &mut Rng(seed));

            let mut rep = Rng(seed);
            let mut b = cave_world(600, 300, 60);
            let mut gvb = GenVars::default();
            if rep.chance(3) {
                // `:15253-15256`: the untargeted `Next(55,95)` is drawn first
                // (and discarded on the right side), then the right anchor.
                let _ = rep.range(55, 95);
                let num = rep.range(600 - 95, 600 - 55);
                let mut j = 0;
                while j < b.height - 4 && !b.tile(num, j).is_some_and(|t| t.active()) {
                    j += 1;
                }
                ocean_cave(&mut b, &mut gvb, &cave_layers(), num, j, &mut rep);
            }
            for (n, (ta, tb)) in a.tiles.iter().zip(b.tiles.iter()).enumerate() {
                assert_eq!(
                    (ta.kind, ta.flags, ta.wall, ta.liquid),
                    (tb.kind, tb.flags, tb.wall, tb.liquid),
                    "tile {n} diverges at seed {seed}"
                );
            }
            assert_eq!(gva.ocean_cave_treasure, gvb.ocean_cave_treasure);
            assert_eq!(gva.num_ocean_cave_treasure, gvb.num_ocean_cave_treasure);
        }
        // The drawn Left coin flips the gate: the LEFT ocean takes the roll
        // (and the right side is skipped), so some seed carves.
        let mut left_carved = false;
        for seed in 0..16u64 {
            let mut lw = cave_world(600, 300, 60);
            let mut lgv = GenVars::default();
            lgv.dungeon_side_left = true;
            ocean_caves(&mut lw, &mut lgv, &cave_layers(), &mut Rng(seed));
            if lw.tiles.iter().any(|t| t.kind == OCEAN_CAVE_CARVED) {
                left_carved = true;
                break;
            }
        }
        assert!(left_carved, "the Left coin carves the left ocean");
    }

    /// DW-3.1b: the `WorldGen.cs:15250` chance gate's drunk arm —
    /// `genRand.Next(maxValue) == 0 || WorldGen.drunkWorldGen`. `Next` is the
    /// left `||` operand, so the roll is burned either way; a drunk world
    /// simply never fails the gate. Pinned with a seed whose first `Next(3)`
    /// fails: the classic run leaves the world untouched, the drunk run
    /// carves.
    #[test]
    fn ocean_caves_drunk_passes_the_chance_gate() {
        let seed = (0..64u64)
            .find(|s| !Rng(*s).chance(3))
            .expect("a failing Next(3) in 64 seeds");
        // Classic: the failed roll skips both the anchor scan and the
        // walker — the world is byte-for-byte the untouched baseline.
        let mut classic = cave_world(600, 300, 60);
        let mut gv = GenVars::default();
        ocean_caves(&mut classic, &mut gv, &cave_layers(), &mut Rng(seed));
        let untouched = cave_world(600, 300, 60);
        for (n, (a, b)) in classic.tiles.iter().zip(untouched.tiles.iter()).enumerate() {
            assert_eq!(
                (a.kind, a.flags, a.wall, a.liquid),
                (b.kind, b.flags, b.wall, b.liquid),
                "tile {n} diverges at seed {seed}"
            );
        }
        // Drunk: the same burned roll cannot fail the gate — the cave lands.
        let mut drunk = cave_world(600, 300, 60);
        drunk.seeds |= crate::seeds::SeedFlags::DRUNK;
        let mut gvd = GenVars::default();
        ocean_caves(&mut drunk, &mut gvd, &cave_layers(), &mut Rng(seed));
        let carved = drunk
            .tiles
            .iter()
            .filter(|t| t.kind == OCEAN_CAVE_CARVED)
            .count();
        assert!(carved > 0, "the drunk ocean cave carved ({carved})");
        // And the classic world still carves on a passing roll — the arm
        // adds no draw of its own, it only widens the gate.
        let pass = (0..64u64)
            .find(|s| Rng(*s).chance(3))
            .expect("a passing Next(3) in 64 seeds");
        let mut classic2 = cave_world(600, 300, 60);
        let mut gv2 = GenVars::default();
        ocean_caves(&mut classic2, &mut gv2, &cave_layers(), &mut Rng(pass));
        let carved2 = classic2
            .tiles
            .iter()
            .filter(|t| t.kind == OCEAN_CAVE_CARVED)
            .count();
        assert!(
            carved2 > 0,
            "the classic ocean cave carved on a pass ({carved2})"
        );
    }

    /// DW-3.2: the walker's invariants — the sentinel-264 carve marker, the
    /// protected bad tiles (never carved, never deactivated), the full-depth
    /// water shaft below the floor, and the treasure anchors landing inside
    /// the world. The stalactite's `Next(3)` widening writes sand beside the
    /// column WITHOUT the bad check (`WorldGen.cs:77663-77672`, verbatim) —
    /// so a bad column inside the lower-half stalactite spans keeps its
    /// ACTIVE state but may be retyped. The bad tile is therefore placed
    /// inside the FIRST ellipse box and on its carve disc (anchor `(520,70)`,
    /// `num4 >= 17` -> the disc reaches ~9 tiles around it) at rows 64..69,
    /// above the start y, where the lower-half stalactite (`l >= val.Y`)
    /// never reaches.
    #[test]
    fn ocean_cave_invariants() {
        let mut world = cave_world(600, 300, 60);
        // A protected column (altar 26) at x = 520, rows 64..69 — in bounds
        // (asserted through `world.tile`, no raw-index aliasing: the old
        // `index(700, y)` wrapped into column 100, outside the walker's
        // reach, so the guard was never exercised). Distance 1..6 from the
        // anchor is inside the earliest carve disc for every `num4` in
        // `Next(17, 25)`.
        for y in 64..70 {
            let t = world.tile_mut(520, y).expect("in-bounds altar cell");
            t.kind = 26;
            t.flags |= FLAG_ACTIVE;
        }
        let mut gv = GenVars::default();
        ocean_cave(
            &mut world,
            &mut gv,
            &cave_layers(),
            520,
            70,
            &mut Rng(0x5EED),
        );
        // The altar column is never carved and never deactivated.
        for y in 64..70 {
            let t = world.tile(520, y).expect("in-bounds altar cell");
            assert!(t.active(), "the altar at {y} stays active");
            assert_eq!(t.kind, 26, "the altar at {y} keeps its kind");
            assert_ne!(t.kind, OCEAN_CAVE_CARVED, "the altar at {y} is protected");
        }
        // Non-vacuous guard: unprotected neighbours on the SAME carve disc
        // were carved to the sentinel (inactive 264) on the first box scan,
        // so the walker really did touch this cell block — without the
        // `badOceanCaveTiles` continue (`WorldGen.cs:77581`) the altar cells
        // would be carved too.
        for &(x, y) in &[(519, 67), (521, 67), (520, 63)] {
            let t = world.tile(x, y).expect("in-bounds neighbour");
            assert_eq!(t.kind, OCEAN_CAVE_CARVED, "neighbour ({x},{y}) carved");
            assert!(!t.active(), "the sentinel marks inactive tiles only");
        }
        // The carve marker exists and marks INACTIVE tiles only.
        let mut carved = 0;
        let mut carved_active = 0;
        for t in world.tiles.iter() {
            if t.kind == OCEAN_CAVE_CARVED {
                carved += 1;
                if t.active() {
                    carved_active += 1;
                }
            }
        }
        assert!(carved > 50, "the walker carves its disc ({carved})");
        assert_eq!(carved_active, 0, "the sentinel marks inactive tiles only");
        // The treasure anchor is recorded in the world and the counter moved.
        let (tx, ty) = gv.ocean_cave_treasure[0];
        assert!((0..600).contains(&tx) && (0..300).contains(&ty), "{tx},{ty}");
        assert!(gv.num_ocean_cave_treasure >= 1, "the counter advanced");
        // The water shaft: some column below the walker's start carries water
        // 100 deep — far below the seafloor fill.
        let deep_water = (0..600).any(|x| {
            (150..260).any(|y| world.tile(x, y).is_some_and(|t| t.liquid == 255))
        });
        assert!(deep_water, "the shaft floods below the floor");
        // The treasure wrap: a third call wraps the counter back to 0 and
        // overwrites slot 0.
        let before = gv.ocean_cave_treasure[0];
        gv.num_ocean_cave_treasure = MAX_OCEAN_CAVE_TREASURE;
        record_cave_treasure(&mut gv, 123, 456);
        assert_eq!(gv.ocean_cave_treasure[0], (123, 456), "the counter wraps to slot 0");
        assert_ne!(gv.ocean_cave_treasure[0], before);
    }

    /// DW-3.3: the walker's self-determinism pin — the same seed carves the
    /// same world, a different seed carves a different one, and the carve
    /// really happens. This is the honest scope of the test: the walker's
    /// draw ledger (`WorldGen.cs:77507-77520`: the direction `NextDouble`,
    /// the `NextDouble` for `val2.Y`, then `Next(17,25)`/`Next(600,800)`; the
    /// per-step `NextDouble` jitter/budget chain at `:77540-77547`; the
    /// per-cell `Next(3)` at `:77663`/`:77668`) is NOT transcribed, because
    /// any value-level pin needs a recorded oracle from the C# `genRand`
    /// stream, which only a cargo run against the decompile could produce.
    /// The structural prefix above is what a future oracle should compare.
    #[test]
    fn ocean_cave_draw_ledger() {
        let (w, h, i0, j0) = (600i32, 300i32, 520i32, 70i32);
        let pristine: Vec<(u16, u8)> = cave_world(w, h, 60)
            .tiles
            .iter()
            .map(|t| (t.kind, t.flags))
            .collect();
        let run = |seed: u64| -> (Vec<(u16, u8)>, Vec<(i32, i32)>) {
            let mut world = cave_world(w, h, 60);
            let mut gv = GenVars::default();
            ocean_cave(&mut world, &mut gv, &cave_layers(), i0, j0, &mut Rng(seed));
            let kinds: Vec<(u16, u8)> = world
                .tiles
                .iter()
                .map(|t| (t.kind, t.flags))
                .collect();
            (kinds, gv.ocean_cave_treasure.to_vec())
        };
        let (ka, ta) = run(0x5EED);
        let (kb, tb) = run(0x5EED);
        assert_eq!(ka, kb, "the same seed carves identical worlds");
        assert_eq!(ta, tb);
        // The walker actually carved (it starts inside the sand floor).
        assert_ne!(ka, pristine, "the walker carves the sand floor");
        // `record_cave_treasure` writes `GenVars.oceanCaveTreasure` pairs
        // (`WorldGen.cs:77550-77551`): both stay inside the world.
        for (x, y) in &ta {
            assert!(
                (0..w).contains(x) && (0..h).contains(y),
                "the treasure ledger stays in the world"
            );
        }
        // A different seed carves a different world (the chain is live).
        let (kc, _) = run(0x5EED + 1);
        assert_ne!(ka, kc, "the chain consumes its stream");
    }

    /// c3323: `oceanCave`'s dual-dungeon shrink arm (`WorldGen.cs:77577-77580`)
    /// — once a cell of the ellipse box lies in any potential dungeon's
    /// outer bounds (fluff 5), `flag2` latches and every later iteration
    /// shrinks `num4`/`num5` by 0.96 (`:77529-77533`). Bounds far from the
    /// walker's box never latch it (byte-identical to the classic run).
    #[test]
    fn ocean_cave_dual_dungeons_shrink_arm_latches_in_outer_bounds() {
        use super::super::dither_snake::DitherSnakeDungeon;
        use super::super::dungeon_bounds::DungeonBounds;
        use super::super::dungeon_genvars::DualDungeonSetup;

        let dual_with_bounds = |min_x: i32, min_y: i32, max_x: i32, max_y: i32| {
            let mut outer = DungeonBounds::new(600, 300);
            outer.set_bounds(min_x, min_y, max_x, max_y);
            DualDungeonSetup {
                dungeons: vec![DitherSnakeDungeon {
                    outer,
                    dungeon_side: -1,
                    dungeon_location: 520,
                    style_count: 4,
                }],
                styles: Vec::new(),
                setups: Vec::new(),
            }
        };
        let run = |dual: Option<DualDungeonSetup>| {
            let mut world = cave_world(600, 300, 60);
            let mut gv = GenVars::default();
            gv.dual_dungeons = dual;
            ocean_cave(&mut world, &mut gv, &cave_layers(), 520, 70, &mut Rng(0x5EED));
            world
        };
        let classic = run(None);
        // Bounds covering the walker's first ellipse box (anchor (520,70),
        // num4 >= 17 -> the box reaches x ~445..595) latch `flag2` on the
        // first cell scan.
        let latched = run(Some(dual_with_bounds(10, 10, 590, 290)));
        let differs = classic
            .tiles
            .iter()
            .zip(latched.tiles.iter())
            .filter(|(a, b)| {
                (a.kind, a.flags, a.wall, a.liquid) != (b.kind, b.flags, b.wall, b.liquid)
            })
            .count();
        assert!(differs > 0, "the latched shrink arm changes the walk ({differs})");
        // Outer bounds off the walker's path (x <= 60; the walker hovers
        // around maxTilesX/2 = 300 with a <= ~72-tile box radius) never
        // latch: identical to the classic run.
        let missed = run(Some(dual_with_bounds(10, 10, 60, 290)));
        for (n, (a, b)) in classic.tiles.iter().zip(missed.tiles.iter()).enumerate() {
            assert_eq!(
                (a.kind, a.flags, a.wall, a.liquid),
                (b.kind, b.flags, b.wall, b.liquid),
                "tile {n} diverges without a dual-dungeon hit"
            );
        }
    }

    /// DW-4.1: `RemoveSurfaceWaterAboveSand` clears the water above inland
    /// sand columns and never touches the ocean band.
    #[test]
    fn remove_water_clears_inland_only() {
        // A tall world: the pass runs over [400, 600) — the inland sand
        // column sits at 500, the ocean one at 200 (the excluded band).
        let mut world = World::new("rw".into(), 1000, 200);
        for &x in &[500i32, 200] {
            let ground = world.index(x, 120);
            world.tiles[ground].kind = TILE_SAND;
            world.tiles[ground].flags |= FLAG_ACTIVE;
            for y in 110..120 {
                let i = world.index(x, y);
                world.tiles[i].liquid = 255;
            }
        }
        let _ = &world;
        remove_water_from_sand(&mut world, 130.0);
        // The inland column lost its water.
        let inland = (110..120).all(|y| world.tile(500, y).is_some_and(|t| t.liquid == 0));
        assert!(inland, "the inland water clears");
        // The ocean column keeps its water.
        let ocean = (110..120).any(|y| world.tile(200, y).is_some_and(|t| t.liquid == 255));
        assert!(ocean, "the ocean band keeps its water");
    }

    /// DW-4.2: `ShellPile` walks down to the sand floor and drops the 495
    /// blob with the support stack; a non-sand floor is rejected.
    #[test]
    fn shell_pile_drops_on_sand_only() {
        let mut world = World::new("sp".into(), 200, 200);
        for x in 0..200 {
            for y in 100..200 {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let ok = shell_pile(&mut world, 110.0, 100, 100, &mut Rng(0x5EED));
        assert!(ok, "the pile lands on sand");
        let shells = world.tiles.iter().filter(|t| t.kind == TILE_SHELL_PILE).count();
        assert!(shells > 4, "the blob is 495 ({shells})");
        // A stone floor is rejected (the `type != 53` guard).
        let mut stone = World::new("sp2".into(), 200, 200);
        for x in 0..200 {
            for y in 100..200 {
                let i = stone.index(x, y);
                stone.tiles[i].kind = 1;
                stone.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let rejected = shell_pile(&mut stone, 110.0, 100, 100, &mut Rng(0x5EED));
        assert!(!rejected, "the stone floor is rejected");
        assert_eq!(
            stone.tiles.iter().filter(|t| t.kind == TILE_SHELL_PILE).count(),
            0,
            "nothing placed"
        );
    }

    /// DW-4.3: the Shell Piles anchor scan — a sand tile with air above
    /// (dry) and WATER to the WEST (left) / EAST (right) — the water-side
    /// neighbour INACTIVE with `liquid > 0`, `WorldGen.cs:16419`/`:16471` — is
    /// picked, the y-shift moves the matched anchor up 50, and the pile lands
    /// near it. The right-side vanilla quirk (its offsets writing
    /// `shell_start_x_left`, `:16482`/`:16486`) is pinned too.
    #[test]
    fn shell_piles_anchor_scan() {
        let build = || {
            let mut world = World::new("sa".into(), 400, 200);
            for x in 0..400 {
                for y in 120..200 {
                    let i = world.index(x, y);
                    world.tiles[i].kind = TILE_SAND;
                    world.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            // Water on the west of the x = 100 shore and on the east of the
            // x = 299 shore: INACTIVE water tiles (`!active() && liquid > 0`,
            // C# `:16419`/`:16471`), not active sand.
            for x in 0..100 {
                for y in 120..140 {
                    let i = world.index(x, y);
                    world.tiles[i].flags &= !FLAG_ACTIVE;
                    world.tiles[i].kind = 0;
                    world.tiles[i].liquid = 255;
                }
            }
            for x in 300..400 {
                for y in 120..140 {
                    let i = world.index(x, y);
                    world.tiles[i].flags &= !FLAG_ACTIVE;
                    world.tiles[i].kind = 0;
                    world.tiles[i].liquid = 255;
                }
            }
            world
        };
        let (mut left_seen, mut right_seen, mut quirk_seen, mut any_pile) =
            (false, false, false, false);
        for seed in 0..32u64 {
            let mut world = build();
            let mut gv = GenVars::default();
            // Anchors AWAY from the shore cells, so a latched scan is
            // distinguishable from the pre-set value (no latch: 125 - 50 = 75;
            // latch at y = 120: 70).
            gv.shell_start_x_left = 110;
            gv.shell_start_y_left = 125;
            gv.shell_start_x_right = 290;
            gv.shell_start_y_right = 125;
            shell_piles(&mut world, &mut gv, 130.0, &mut Rng(seed));
            let left_ran = gv.shell_start_y_left != 125;
            let right_ran = gv.shell_start_y_right != 125;
            assert_eq!(
                gv.shell_start_y_left,
                if left_ran { 70 } else { 125 },
                "seed {seed}: the left scan latches the shore cell (100, 120)"
            );
            assert_eq!(
                gv.shell_start_y_right,
                if right_ran { 70 } else { 125 },
                "seed {seed}: the right scan latches the shore cell (299, 120)"
            );
            if left_ran && !right_ran {
                assert!(
                    (73..=100).contains(&gv.shell_start_x_left),
                    "seed {seed}: the left x shifts from the shore 100 ({})",
                    gv.shell_start_x_left
                );
            }
            if right_ran {
                assert!(
                    (299..=303).contains(&gv.shell_start_x_right),
                    "seed {seed}: the right x shifts from the shore 299 ({})",
                    gv.shell_start_x_right
                );
                if !left_ran && gv.shell_start_x_left > 110 {
                    quirk_seen = true;
                }
            }
            left_seen |= left_ran;
            right_seen |= right_ran;
            any_pile |= world.tiles.iter().any(|t| t.kind == TILE_SHELL_PILE);
        }
        assert!(left_seen, "the left branch runs on some seed");
        assert!(right_seen, "the right branch runs on some seed");
        assert!(any_pile, "at least one seed produces piles");
        assert!(
            quirk_seen,
            "the right offsets write shell_start_x_left (WorldGen.cs:16482/16486)"
        );
    }

    /// DW-4.4: the seaweed arm — underwater sand grows 549 under the
    /// water-full, solid-free, low-density conditions.
    #[test]
    fn water_plants_grows_seaweed() {
        let mut world = World::new("wp".into(), 400, 300);
        // A wide sand seafloor at 80 with water from 50 to 79 — the pass
        // scans from UnderworldLayer (300-200 = 100) down to worldSurface
        // (50), so the floor sits inside the scan band.
        for x in 0..400 {
            for y in 80..300 {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
            for y in 50..80 {
                let i = world.index(x, y);
                world.tiles[i].liquid = 255;
            }
        }
        let layers = cave_layers();
        water_plants(&mut world, &layers, &mut Rng(0x5EED));
        let seaweed = world.tiles.iter().filter(|t| t.kind == 549).count();
        assert!(seaweed > 0, "the seafloor grows seaweed ({seaweed})");
    }

    /// W4-c33: the lily/cattail arms — a grass-floored pond grows the lily
    /// pads 518 and the cattails 519 (the j-loop's draws join ahead of the
    /// seaweed walk); the a == b replay pins the stream.
    #[test]
    fn water_plants_grows_lilies_and_cattails() {
        // The j-loop scans 1..worldSurface, so the pond sits under a 120
        // surface line: water 100..104 over the grass floor at 105 (the
        // lily's 3..12 / cattail's 2..7 floor windows both admit depth 5).
        let layers = Layers {
            world_surface: 120.0,
            ..cave_layers()
        };
        let pond = || {
            let mut world = World::new("wp2".into(), 400, 300);
            for x in 0..400 {
                for y in 105..300 {
                    let i = world.index(x, y);
                    world.tiles[i].kind = 2;
                    world.tiles[i].flags |= FLAG_ACTIVE;
                }
                for y in 100..105 {
                    let i = world.index(x, y);
                    world.tiles[i].liquid = 255;
                }
            }
            world
        };
        let mut a = pond();
        water_plants(&mut a, &layers, &mut Rng(0xC33));
        let mut b = pond();
        water_plants(&mut b, &layers, &mut Rng(0xC33));
        for (ta, tb) in a.tiles.iter().zip(&b.tiles) {
            assert_eq!(ta, tb, "the a == b determinism half");
        }
        let lilies = a
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 518)
            .count();
        let cattails = a
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 519)
            .count();
        assert!(
            lilies > 0 && cattails > 0,
            "both arms grow: pads and cattails ({lilies}/{cattails})"
        );
        // The lily pads sit ON the water surface (row 100), frame row 0
        // (the grass soil).
        for y in 0..300 {
            for x in 0..400 {
                let t = a.tile(x, y).unwrap();
                if t.active() && t.kind == 518 {
                    assert_eq!(y, 100, "the pad rides the surface row");
                    assert_eq!(t.frame_y, 0, "the grass soil's frame row");
                }
            }
        }
    }

    /// W4-c33: the bamboo arm — a jungle-grass floor under 2..5 rows of
    /// water grows the 571 stalks (the climb re-calls PlaceBamboo per row).
    #[test]
    fn water_plants_grows_bamboo_on_jungle_grass() {
        let layers = Layers {
            world_surface: 120.0,
            ..cave_layers()
        };
        let mut world = World::new("wp3".into(), 400, 300);
        // The jungle grass 60 floor at 105, water 102..104 (depth 3 —
        // inside the 2..5 window).
        for x in 0..400 {
            for y in 105..300 {
                let i = world.index(x, y);
                world.tiles[i].kind = 60;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
            for y in 102..105 {
                let i = world.index(x, y);
                world.tiles[i].liquid = 255;
            }
        }
        water_plants(&mut world, &layers, &mut Rng(0xBA));
        let bamboo = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 571)
            .count();
        assert!(bamboo > 0, "the jungle shore grows bamboo ({bamboo})");
    }

    /// c3351 (F032 follow-up): `LilypadsCattailsBambooAndSeaweed`'s j-loop
    /// bound is `maxTilesY - 200` on Remix (`WorldGen.cs:22167-22171`) while
    /// the seaweed walk keeps `Main.worldSurface` (`:22208-22209`). The
    /// separate `j_limit` lets a Remix pond below `worldSurface` grow
    /// lilies/cattails, and the seaweed walk still reaches a sand floor
    /// between `worldSurface` and `maxTilesY - 200` on Remix.
    #[test]
    fn water_plants_remix_splits_j_loop_limit_from_seaweed_surface() {
        let layers = Layers {
            world_surface: 50.0,
            ..cave_layers()
        };
        let pond = |remix: bool| {
            let mut world = World::new("wp4".into(), 400, 300);
            for x in 0..400 {
                for y in 65..300 {
                    let i = world.index(x, y);
                    world.tiles[i].kind = 2;
                    world.tiles[i].flags |= FLAG_ACTIVE;
                }
                for y in 60..65 {
                    let i = world.index(x, y);
                    world.tiles[i].liquid = 255;
                }
            }
            if remix {
                world.seeds |= crate::seeds::SeedFlags::REMIX;
            }
            world
        };
        let count = |w: &World, kind: u16| {
            w.tiles.iter().filter(|t| t.active() && t.kind == kind).count()
        };
        // Remix: j-loop runs 1..100, reaching the pond at rows 60..64.
        let mut remix = pond(true);
        water_plants(&mut remix, &layers, &mut Rng(0xC3351));
        let remix_plants = count(&remix, 518) + count(&remix, 519);
        assert!(
            remix_plants > 0,
            "remix j-loop reaches below worldSurface ({remix_plants})"
        );
        // Classic: j-loop stops at worldSurface 50; the pond is unreached.
        let mut classic = pond(false);
        water_plants(&mut classic, &layers, &mut Rng(0xC3351));
        let classic_plants = count(&classic, 518) + count(&classic, 519);
        assert_eq!(
            classic_plants, 0,
            "classic j-loop stops at worldSurface ({classic_plants})"
        );
        // Remix seaweed: the sand floor at row 80 sits between worldSurface
        // (50) and maxTilesY - 200 (100), so the seaweed walk must keep the
        // worldSurface stop — a single shared limit of 100 would scan zero
        // rows and grow nothing.
        let mut sea = World::new("wp5".into(), 400, 300);
        for x in 0..400 {
            for y in 80..300 {
                let i = sea.index(x, y);
                sea.tiles[i].kind = TILE_SAND;
                sea.tiles[i].flags |= FLAG_ACTIVE;
            }
            for y in 50..80 {
                let i = sea.index(x, y);
                sea.tiles[i].liquid = 255;
            }
        }
        sea.seeds |= crate::seeds::SeedFlags::REMIX;
        water_plants(&mut sea, &layers, &mut Rng(0xC3351));
        let seaweed = count(&sea, 549);
        assert!(seaweed > 0, "remix seaweed walk still stops at worldSurface ({seaweed})");
    }

    /// DW-5.1: the palm arm of the pass — `GrowPalmTree` grows tile 323 with
    /// the vanilla frames (base 66, trunk 22·0-2, top 22·4-6) and the lean
    /// frameY, copies the ground's `BlockColorAndCoating` (paint + glow/echo
    /// coating) onto every trunk cell (`WorldGen.cs:27408`,
    /// `:27450`/`:27459`/`:27476`), and the guards reject a non-sand ground.
    #[test]
    fn grow_palm_tree_plants_the_trunk() {
        // Air above the ground — the `tile2.liquid != 0` guard rejects a
        // wet base (`WorldGen.cs:27420-27423`), so the shore world's water
        // is not what a palm base sits on.
        let mut world = World::new("pt".into(), 200, 300);
        for y in 60..300 {
            let i = world.index(100, y);
            world.tiles[i].kind = TILE_SAND;
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
        // The ground cell's paint + fullbright + echo coating snapshot
        // (`Tile.BlockColorAndCoating`, `Tile.cs:874-882`).
        let ground = world.index(100, 60);
        world.tiles[ground].set_paint(7);
        world.tiles[ground].flags |= FLAG_FULLBRIGHT;
        world.set_invisible_block(100, 60, true);
        let ok = grow_palm_tree(&mut world, 100, 60, 0, false, &mut Rng(0x5EED));
        assert!(ok, "the palm grows on flat beach sand");
        let palms = world.tiles.iter().filter(|t| t.kind == TILE_PALM).count();
        assert!(palms >= 8, "the trunk column is 323 ({palms})");
        // `tile.UseBlockColors(cache)` copies the ground's colour/coating
        // onto the base, top and every middle trunk cell.
        for (idx, t) in world.tiles.iter().enumerate() {
            if t.active() && t.kind == TILE_PALM {
                assert_eq!(t.paint(), 7, "the trunk inherits the ground's paint");
                assert!(t.fullbright_block(), "the trunk inherits the glow coating");
                let x = (idx as i32) % world.width;
                let y = (idx as i32) / world.width;
                assert!(world.invisible_block(x, y), "the trunk inherits echo");
            }
        }
        let base = world.tile(100, 59).unwrap();
        assert!(base.active() && base.kind == TILE_PALM, "the base tile");
        assert_eq!(base.frame_x, 66, "the base frame");
        // A non-sand ground is rejected.
        let mut stone = World::new("st".into(), 200, 300);
        for x in 0..200 {
            for y in 60..300 {
                let i = stone.index(x, y);
                stone.tiles[i].kind = 1;
                stone.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let rejected = grow_palm_tree(&mut stone, 100, 60, 0, false, &mut Rng(0x5EED));
        assert!(!rejected, "the stone ground is rejected");
    }

    /// DW-5.2: the depth arm's beach zones — coral 81 on the water-lined
    /// shore and seashells 324 above it, over the pass's left band.
    #[test]
    fn cactus_palm_beach_zones_place_coral_and_shells() {
        let mut world = World::new("cz".into(), 1000, 300);
        for x in 0..1000 {
            for y in 40..300 {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
            for y in 36..40 {
                let i = world.index(x, y);
                world.tiles[i].liquid = 255;
            }
        }
        let layers = cave_layers();
        let (mut coral, mut shells, mut sand, mut touched) = (0, 0, 0, 0);
        for seed in 0..12u64 {
            let mut w = world.clone();
            cactus_palm_trees_and_coral(&mut w, &GenVars::default(), &layers, &mut Rng(seed));
            // Baseline diff: the fixture's 375 x 260 sand rows (x 5..380,
            // y 40..300) stay active sand; the pass only adds tiles ABOVE
            // the shore (coral 81 / shells 324 / palms / sea oats).
            for x in 5..380 {
                for y in 0..300 {
                    let t = w.tile(x, y).unwrap();
                    if y >= 40 {
                        if t.active() && t.kind == TILE_SAND {
                            sand += 1;
                        }
                    } else if t.active() && !world.tile(x, y).unwrap().active() {
                        touched += 1;
                    }
                }
            }
            for (i, t) in w.tiles.iter().enumerate() {
                if !t.active() {
                    continue;
                }
                let x = (i as i32) % 1000;
                if x < 5 || x >= 380 {
                    continue;
                }
                match t.kind {
                    81 => coral += 1,
                    324 => shells += 1,
                    _ => {}
                }
            }
        }
        assert!(coral > 0, "the beach gets coral ({coral})");
        assert!(shells > 0, "the beach gets shells ({shells})");
        assert!(touched > 0, "the pass places tiles above the shore ({touched})");
        assert_eq!(
            sand,
            375 * 260 * 12,
            "the shore stays sand on every seed ({sand})"
        );
    }

    /// DW-5.3: the sea-oat arm — tile 529 grows on dry sand beside water, and
    /// `GrowSeaOat` advances the style frames by 90 up to the 180 cap.
    #[test]
    fn sea_oats_grow_on_dry_sand() {
        // Dry air above the sand with a small water strip nearby: the beach
        // band's verdict needs fewer than 20 water tiles in the 65/25 box.
        let mut world = World::new("so".into(), 1000, 300);
        for x in 0..1000 {
            for y in 40..300 {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for x in 100..102 {
            for y in 20..40 {
                let i = world.index(x, y);
                world.tiles[i].liquid = 255;
            }
        }
        let mut any = false;
        for seed in 0..12u64 {
            let mut w = world.clone();
            let layers = cave_layers();
            cactus_palm_trees_and_coral(&mut w, &GenVars::default(), &layers, &mut Rng(seed));
            if w.tiles.iter().any(|t| t.kind == TILE_SEA_OATS) {
                any = true;
                break;
            }
        }
        assert!(any, "the pass plants sea oats");
        let mut t = Tile::default();
        t.frame_x = 0;
        grow_sea_oat(&mut t);
        assert_eq!(t.frame_x, 90);
        grow_sea_oat(&mut t);
        assert_eq!(t.frame_x, 180);
        grow_sea_oat(&mut t);
        assert_eq!(t.frame_x, 180, "the cap holds");
    }

    /// DW-5.4: the middle zone's cactus — `GrowCactus` plants tile 80 on the
    /// sand and `PlantCactus` scatters the retries.
    #[test]
    fn cactus_grows_on_sand() {
        let mut world = World::new("cg".into(), 300, 300);
        for x in 0..300 {
            for y in 60..300 {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        world.frame_important = vec![false; 300 * 300];
        plant_cactus(&mut world, 150, 60, &mut Rng(0x5EED));
        let cactus = world.tiles.iter().filter(|t| t.kind == TILE_CACTUS).count();
        assert!(cactus > 0, "PlantCactus grows a cactus ({cactus})");
    }

    /// W4-d103 pass 19: `PlaceOasis` carves the water basin on flat sand
    /// and appends the GenVars ledger; a stone floor is rejected.
    #[test]
    fn place_oasis_carves_the_basin_and_publishes_the_ledger() {
        let mut world = World::new("oa".into(), 1000, 300);
        for x in 0..1000 {
            for y in 100..300 {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // The Oasis carve body is code-only in the default GenVars
        // (`oasis_height` stays 0 until the deferred re-pin awakens it);
        // this witness exercises the carve directly, so set the vanilla
        // `GenVars.oasisHeight` = 20 (`WorldBuilding/GenVars.cs:270`).
        let mut gv = GenVars::default();
        gv.oasis_height = 20;
        let ok = place_oasis(&mut world, &mut gv, 500, 90, 150.0, &mut Rng(0x5EED));
        assert!(ok, "the basin lands on flat sand");
        assert_eq!(gv.num_oasis, 1, "the ledger appended");
        assert_eq!(gv.oasis_position[0].0, 500);
        assert!((45..61).contains(&gv.oasis_width[0]), "the width roll");
        // The water row at i + 1 carries 127, deeper rows 255.
        let i = gv.oasis_position[0].1;
        assert_eq!(world.tile(500, i + 1).unwrap().liquid, 127, "the surface row");
        assert_eq!(world.tile(500, i + 2).unwrap().liquid, 255, "the deep rows");
        // The spacing gate: a second basin within 350 tiles is rejected.
        let near = place_oasis(&mut world, &mut gv, 600, 90, 150.0, &mut Rng(0x5EED));
        assert!(!near, "the 350-tile spacing gate");
        assert_eq!(gv.num_oasis, 1);
        // A stone floor is rejected (the `type != 53` guard).
        let mut stone = World::new("oa2".into(), 1000, 300);
        for x in 0..1000 {
            for y in 100..300 {
                let i = stone.index(x, y);
                stone.tiles[i].kind = 1;
                stone.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut gv2 = GenVars::default();
        gv2.oasis_height = 20;
        let rejected = place_oasis(&mut stone, &mut gv2, 500, 90, 150.0, &mut Rng(0x5EED));
        assert!(!rejected, "the stone floor is rejected");
        assert_eq!(gv2.num_oasis, 0);
    }

    /// W4-d103 pass 19: the Oasis pass is deterministic for a seed and
    /// places `maxTilesX / 2100 + Next(2)` basins on a vanilla-width world.
    #[test]
    fn oasis_pass_is_deterministic_and_places_basins() {
        let base = {
            let mut world = World::new("op".into(), 4200, 400);
            for x in 0..4200 {
                for y in 120..400 {
                    let i = world.index(x, y);
                    world.tiles[i].kind = TILE_SAND;
                    world.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            world
        };
        let mut a = base.clone();
        let mut b = base.clone();
        let mut gva = GenVars::default();
        let mut gvb = GenVars::default();
        oasis(&mut a, &mut gva, 200.0, &mut Rng(42));
        oasis(&mut b, &mut gvb, 200.0, &mut Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b");
        assert_eq!(gva.num_oasis, gvb.num_oasis);
        assert!(gva.num_oasis >= 2, "4200 / 2100 + Next(2) basins ({})", gva.num_oasis);
        // C# `:16344-16345` draws `Next(2)` before any placement roll; the
        // sub-vanilla guard skips only the placement loop, AFTER that draw.
        let mut small = World::new("os".into(), 512, 300);
        let mut gvs = GenVars::default();
        let mut rng = Rng(7);
        let mut probe = Rng(7);
        let _ = probe.range(0, 2);
        oasis(&mut small, &mut gvs, 200.0, &mut rng);
        assert_eq!(rng.0, probe.0, "the small world consumes exactly the C# Next(2)");
        assert_eq!(gvs.num_oasis, 0);
    }

    /// A8-3: the palm lean's C# short-circuit chain. For each band, replay the
    /// literal operand order on an independent stream and assert both the
    /// step decision and the exact final stream position.
    #[test]
    fn a8_3_the_palm_lean_chain_matches_the_csharp_draw_order() {
        for num6 in [0.1, 0.3, 0.6, 0.8, 0.97] {
            for seed in 0..64u64 {
                let mut got = Rng(seed);
                let stepped = palm_lean_step(num6, &mut got);

                let mut want = Rng(seed);
                let want_stepped = if num6 < 0.25 {
                    false
                } else {
                    let a = num6 < 0.5 && want.chance(13);
                    let b = !a && num6 < 0.7 && want.chance(9);
                    if a || b {
                        true
                    } else if !(num6 < 0.95) {
                        true
                    } else {
                        let _ = want.chance(5);
                        true
                    }
                };
                assert_eq!(stepped, want_stepped, "num6 {num6} seed {seed}");
                assert_eq!(got, want, "num6 {num6} seed {seed}: draw ledger");
                assert_eq!(stepped, num6 >= 0.25, "the || true step");
            }
        }
    }

    /// c3324: `PlaceCatTail` copies the floor's paint colour plus its Glow
    /// and Echo coatings onto the stalk base
    /// (`Main.tile[x, num].CopyPaintAndCoating(Main.tile[x, num + 1])`,
    /// `WorldGen.cs:59332`; `Tile.cs:867-872`).
    #[test]
    fn place_cat_tail_copies_floor_coating() {
        let mut world = World::new("ct".into(), 200, 300);
        let x = 100;
        // Water rows 55..=60: the surface cell is 55, the entry cell 60.
        for y in 55..=60 {
            world.tile_mut(x, y).unwrap().liquid = 255;
        }
        // Dirt floor at 61: 6 rows below the surface (2..=7 window).
        let floor = world.index(x, 61);
        world.tiles[floor].kind = 2;
        world.tiles[floor].flags |= FLAG_ACTIVE;
        world.tiles[floor].set_paint(7);
        world.tiles[floor].flags |= FLAG_FULLBRIGHT;
        world.set_invisible_block(x, 61, true);
        let point = place_cat_tail(&mut world, x, 60, &mut Rng(1));
        assert_eq!(point, (x, 60), "the stalk base sits above the floor");
        let t = world.tile(x, 60).unwrap();
        assert!(t.active() && t.kind == 519, "the cattail 519 is written");
        assert_eq!(t.frame_y, 0, "the dirt floor's frame row");
        assert_eq!(t.paint(), 7, "the floor's paint colour");
        assert!(t.fullbright_block(), "the floor's Glow coating");
        assert!(world.invisible_block(x, 60), "the floor's Echo coating");
    }

    /// c3325: `GrowCatTail`'s four write arms each run
    /// `CopyPaintAndCoating(Main.tile[x, num])` (`WorldGen.cs:59625`,
    /// `:59645`, `:59658`, `:59671`), so the new tip cell inherits the base
    /// cell's paint, Glow and Echo coatings.
    #[test]
    fn grow_cat_tail_gen_copies_base_coating() {
        let mut world = World::new("gct".into(), 200, 300);
        let (x, base_y) = (100, 100);
        let floor = world.index(x, base_y + 1);
        world.tiles[floor].kind = TILE_SAND;
        world.tiles[floor].flags |= FLAG_ACTIVE;
        {
            let t = world.tile_mut(x, base_y).unwrap();
            t.kind = 519;
            t.flags |= FLAG_ACTIVE;
            t.frame_x = 18;
            t.frame_y = 0;
            t.set_paint(7);
            t.flags |= FLAG_FULLBRIGHT;
        }
        world.set_invisible_block(x, base_y, true);
        grow_cat_tail_gen(&mut world, x, base_y, &mut Rng(1));
        let base = world.tile(x, base_y).unwrap();
        assert!(
            base.frame_x == 36 || base.frame_x == 54 || base.frame_x == 72,
            "the 18 * Next(2, 5) base advance ({})",
            base.frame_x
        );
        let tip = world.tile(x, base_y - 1).unwrap();
        assert!(
            tip.active() && tip.kind == 519,
            "the tip cell 519 is written above the base"
        );
        assert_eq!(tip.frame_y, 0, "the base's frameY");
        assert_eq!(tip.paint(), 7, "the base's paint colour");
        assert!(tip.fullbright_block(), "the base's Glow coating");
        assert!(world.invisible_block(x, base_y - 1), "the base's Echo coating");
    }

    /// c3326: `PlaceBamboo` snapshots `tile2.BlockColorAndCoating()`
    /// (`WorldGen.cs:59024`) and writes it back with `tile.UseBlockColors(cache)`
    /// (`:59032`) — paint plus both block coatings.
    #[test]
    fn place_bamboo_gen_copies_soil_coating() {
        let mut world = World::new("bamb".into(), 200, 300);
        let (x, y) = (100, 100);
        // Three water rows over the jungle-grass soil at 101 (depth 3).
        for row in 98..=100 {
            world.tile_mut(x, row).unwrap().liquid = 255;
        }
        let soil = world.index(x, y + 1);
        world.tiles[soil].kind = 60;
        world.tiles[soil].flags |= FLAG_ACTIVE;
        world.tiles[soil].set_paint(9);
        world.tiles[soil].flags |= FLAG_FULLBRIGHT;
        world.set_invisible_block(x, y + 1, true);
        assert!(
            place_bamboo_gen(&mut world, x, y, &mut Rng(1)),
            "the bamboo lands on the jungle-grass floor"
        );
        let t = world.tile(x, y).unwrap();
        assert!(t.active() && t.kind == 571, "the bamboo 571 is written");
        assert_eq!(t.paint(), 9, "the soil's paint colour");
        assert!(t.fullbright_block(), "the soil's Glow coating");
        assert!(world.invisible_block(x, y), "the soil's Echo coating");
    }

    /// c3327: `PlaceTile(81, …)` runs `Tile.Clear(Tile | TilePaint | Slope)`
    /// on an inactive target (`WorldGen.cs:60070-60073`, `Tile.cs:744-790`)
    /// before the case-81 write (`:60813-60817`), and its below guard
    /// (`:60042`) is the raw `tileSolid` test — a wired-inactive solid floor
    /// is accepted (no `SolidTile2` `!inActive()`).
    #[test]
    fn place_coral_clears_stale_target_and_accepts_wired_inactive_floor() {
        let (x, y) = (100, 100);
        let mut world = World::new("coral".into(), 200, 300);
        let below = world.index(x, y + 1);
        world.tiles[below].kind = TILE_SAND;
        world.tiles[below].flags |= FLAG_ACTIVE;
        {
            let t = world.tile_mut(x, y).unwrap();
            t.flags |= FLAG_HALF_BRICK | FLAG_FULLBRIGHT;
            t.set_slope(2);
            t.set_paint(5);
        }
        world.set_invisible_block(x, y, true);
        let mut want_rng = Rng(3);
        let want_frame_x = (26 * want_rng.range(0, 6)) as i16;
        assert!(
            place_coral(&mut world, x, y, &mut Rng(3)),
            "the coral lands on the flat sand floor"
        );
        let t = world.tile(x, y).unwrap();
        assert!(t.active() && t.kind == TILE_CORAL, "tile 81 is written");
        assert_eq!(t.frame_x, want_frame_x, "the 26 * Next(6) style");
        assert_eq!(t.frame_y, 0, "the cleared frameY");
        assert_eq!(t.slope(), 0, "the cleared slope");
        assert!(!t.half_brick(), "the cleared half brick");
        assert_eq!(t.paint(), 0, "the cleared paint");
        assert!(!t.fullbright_block(), "the cleared Glow coating");
        assert!(!world.invisible_block(x, y), "the cleared Echo coating");

        let mut wired = World::new("coral2".into(), 200, 300);
        let below = wired.index(x, y + 1);
        wired.tiles[below].kind = TILE_SAND;
        wired.tiles[below].flags |= FLAG_ACTIVE | crate::tile::FLAG_INACTIVE;
        assert!(
            place_coral(&mut wired, x, y, &mut Rng(3)),
            "a wired-inactive solid floor passes the raw tileSolid guard"
        );
        assert_eq!(
            wired.tile(x, y).unwrap().kind,
            TILE_CORAL,
            "tile 81 is written over the wired-inactive floor"
        );
    }

    /// c3328: `PlaceTile(324, …)` clears `Tile | TilePaint | Slope` on an
    /// inactive target (`WorldGen.cs:60070-60073`) before the 324 `Place1x1`
    /// write (`:45642-45650` via `:60732-60736`), resetting stale slope,
    /// half brick, paint and coatings.
    #[test]
    fn place_beach_piles_clears_stale_target() {
        let mut world = World::new("shell".into(), 200, 300);
        let (x, y) = (100, 100);
        let below = world.index(x, y + 1);
        world.tiles[below].kind = TILE_SAND;
        world.tiles[below].flags |= FLAG_ACTIVE;
        {
            let t = world.tile_mut(x, y).unwrap();
            t.flags |= FLAG_HALF_BRICK | FLAG_FULLBRIGHT;
            t.set_slope(3);
            t.set_paint(5);
        }
        world.set_invisible_block(x, y, true);
        let mut want_rng = Rng(3);
        let want_frame_x = (22 * want_rng.range(0, 3)) as i16;
        place_beach_piles(&mut world, x, y, 2, &mut Rng(3));
        let t = world.tile(x, y).unwrap();
        assert!(
            t.active() && t.kind == TILE_BEACH_PILES,
            "tile 324 is written"
        );
        assert_eq!(t.frame_x, want_frame_x, "the 22 * Next(3) roll");
        assert_eq!(t.frame_y, 44, "the passed style (22 * 2)");
        assert_eq!(t.slope(), 0, "the cleared slope");
        assert!(!t.half_brick(), "the cleared half brick");
        assert_eq!(t.paint(), 0, "the cleared paint");
        assert!(!t.fullbright_block(), "the cleared Glow coating");
        assert!(!world.invisible_block(x, y), "the cleared Echo coating");
    }

    /// A06-0114: `Place1x1` type 324 (`WorldGen.cs:45644`) accepts the indexed
    /// `SolidTile2(x, y + 1)` (`:71261`: top-slope platform passes, a
    /// half-brick solid still fails) or an `nactive` `Main.tileTable` floor
    /// (table 14), but not a wired-inactive table.
    #[test]
    fn a06_0114_beach_piles_accept_top_slope_platform_and_table() {
        let world = World::new("shell-floor".into(), 200, 300);
        let mut plat = Tile::default();
        plat.kind = 19;
        plat.flags |= FLAG_ACTIVE;
        plat.set_slope(1);
        assert!(solid_tile_2(&world, &plat), "top-slope platform :71261");
        let mut brick = Tile::default();
        brick.kind = TILE_SAND;
        brick.flags |= FLAG_ACTIVE | FLAG_HALF_BRICK;
        assert!(!solid_tile_2(&world, &brick), "half brick fails :71261");

        let (x, y) = (100, 100);
        let lands = |kind: u16, flags: u8| {
            let mut world = World::new("shell-floor".into(), 200, 300);
            let below = world.index(x, y + 1);
            world.tiles[below].kind = kind;
            world.tiles[below].flags |= FLAG_ACTIVE | flags;
            place_beach_piles(&mut world, x, y, 1, &mut Rng(7));
            world.tile(x, y).unwrap().kind == TILE_BEACH_PILES
        };
        assert!(lands(14, 0), "nactive table floor is the tileTable arm");
        assert!(
            !lands(14, crate::tile::FLAG_INACTIVE),
            "wired-inactive table is not nactive"
        );
        assert!(
            !lands(TILE_SAND, FLAG_HALF_BRICK),
            "half-brick sand is not SolidTile2 ground"
        );
    }

    /// c3330: `GrowCactus`'s sand-arm census uses `InWorld(m, n, 5)`
    /// (`WorldGen.cs:57170`, `:9640-9647`), so tiles within 5 columns/rows of
    /// a world border are not counted.
    #[test]
    fn grow_cactus_sand_census_skips_border_fluff_zone() {
        let (x, j) = (100, 6);
        let build = |extra_row: i32| {
            let mut world = World::new("cactus".into(), 200, 300);
            let base = world.index(x, j);
            world.tiles[base].kind = TILE_SAND;
            world.tiles[base].flags |= FLAG_ACTIVE;
            for m in 94..105 {
                let i = world.index(m, extra_row);
                world.tiles[i].kind = TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
            world
        };
        // 11 sand tiles in row 4 (n = 4 < 5): skipped by InWorld(m, n, 5),
        // so the census sees only the base cell and does not grow.
        let mut border = build(4);
        grow_cactus(&mut border, x, j, &mut Rng(1));
        assert!(
            !border.tile(x, j - 1).unwrap().active(),
            "border-fluff sand tiles do not count toward the census"
        );
        // The same 11 tiles in row 7 (in world) push num5 to 12 > 10, so the
        // cactus is written above the base.
        let mut inside = build(7);
        grow_cactus(&mut inside, x, j, &mut Rng(1));
        let t = inside.tile(x, j - 1).unwrap();
        assert!(
            t.active() && t.kind == TILE_CACTUS,
            "in-world sand tiles trigger the cactus write"
        );
    }

    /// A06-0014 (`WorldGen.cs:59024-59034`, `:86486-86488`, `:59039-59111`,
    /// `:22199-22204`): `PlaceBamboo` ends with `SquareTileFrame(x, y)`, whose
    /// `TileFrameImportant` case 571 runs `CheckBamboo` on the fresh segment
    /// (`frameX = 0`) and its 3×3 neighbours on the pass `genRand` stream. A
    /// segment stacked over an existing stalk therefore consumes one
    /// `Next(15, 20)` for itself and stores that 15..19 band in `frameX`
    /// instead of leaving 0; the valid lower stalk (`frameX = 18`) draws
    /// nothing. The boot `frame_important` table is populated like a
    /// production world so the dispatch arm is live.
    #[test]
    fn a06_0014_bamboo_gen_square_tile_frame_draws() {
        let (x, y) = (100, 100);
        let build = || {
            let mut world = World::new("a06_0014".into(), 200, 300);
            super::super::pipeline::boot_statics(&mut world);
            {
                let base = world.tile_mut(x, y + 1).unwrap();
                base.kind = 571;
                base.flags |= FLAG_ACTIVE;
                base.frame_x = 18; // the valid 1..4 band of a stalk bottom
                base.frame_y = 0;
            }
            let soil = world.index(x, y + 2);
            world.tiles[soil].kind = 60;
            world.tiles[soil].flags |= FLAG_ACTIVE;
            // Water rows y-1..=y+1 over the grass at y+2: depth 3, inside the
            // 2..=5 window of both `PlaceBamboo` and `get_water_depth`.
            for row in (y - 1)..=(y + 1) {
                world.tile_mut(x, row).unwrap().liquid = 255;
            }
            world
        };
        let mut placed = 0;
        for seed in 0u64..32 {
            let mut world = build();
            let mut rng = Rng(seed);
            if !place_bamboo_gen(&mut world, x, y, &mut rng) {
                continue;
            }
            placed += 1;
            // The draw ledger: the placement's height budget `Next(1, 21)`,
            // the 571-column division `Next(1, 21)`, the density cap
            // `Next(40, 61)` (`:58417-58432`), then `CheckBamboo`'s
            // `Next(15, 20)` for the new top-of-stack segment (`:59093-59096`).
            let mut ledger = Rng(seed);
            let _num3 = ledger.range(1, 21);
            let _div = ledger.range(1, 21);
            let _cap = ledger.range(40, 61);
            let want_frame_x = (ledger.range(15, 20) * 18) as i16;
            let t = world.tile(x, y).unwrap();
            assert!(t.active() && t.kind == 571, "seed {seed}: bamboo 571 written");
            assert_eq!(
                t.frame_x, want_frame_x,
                "seed {seed}: CheckBamboo re-picks the fresh segment's frameX band"
            );
            assert!(
                (270..=342).contains(&t.frame_x),
                "seed {seed}: the 15..19 band ({}), not the raw frameX = 0 write",
                t.frame_x
            );
            assert_eq!(
                rng.0, ledger.0,
                "seed {seed}: exactly one CheckBamboo draw follows the placement"
            );
            let base = world.tile(x, y + 1).unwrap();
            assert_eq!(
                base.frame_x, 18,
                "seed {seed}: the valid lower stalk frame is kept"
            );
        }
        assert!(placed > 0, "some seed places the stacked bamboo segment");
    }

    /// A05-C0151 — `PlaceOasis`'s wall gates must read the port's pre-laid
    /// terrain walls (1/2/187/216) as wall 0 (`terrain.rs::fill_terrain`), while
    /// any real wall (cave/jungle/… e.g. 3) still blocks.
    #[test]
    fn a5_c0151_oasis_reads_baseline_walls_as_zero() {
        let mut w = World::new("oasis-baseline".into(), 64, 64);
        let i = w.index(10, 20);
        for baseline in [0u16, 1, 2, 187, 216] {
            w.tiles[i].wall = baseline;
            assert!(wall_is_baseline(baseline), "wall {baseline} reads as wall 0");
            assert!(!has_real_wall(&w, 10, 20), "wall {baseline} is not a real wall");
        }
        w.tiles[i].wall = 3;
        assert!(!wall_is_baseline(3));
        assert!(has_real_wall(&w, 10, 20), "a real wall still blocks the oasis");
    }
}
