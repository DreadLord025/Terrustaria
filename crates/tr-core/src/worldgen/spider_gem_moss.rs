//! The cave decorations — the spider caves, the gem caves, the moss caves and
//! the neon moss biomes (M5-STRUCT-5).
//!
//! Ports the four vanilla passes that dress the cave air, in the pipeline
//! order `WorldGen.AddPasses` registers them:
//! - `Spider Caves` (`WorldGen.cs:17469-17541`): the pocket search
//!   (`WorldGen.countTiles` `:9498-9509` / `nextCount` `:9511-9587`) and the
//!   flood fill `Spread.Spider` (`:3609-3716`) with its decor chain
//!   (`PlaceTight` `:38738-38761` → `PlaceUncheckedStalactite`
//!   `:38762-39076`, `PlacePot` `:54608-54656`, `PlaceSmallPile` `:47275`).
//! - `Gem Caves` (`WorldGen.cs:17542-17586`): `gemCave` (`:9671-9688`),
//!   `randGem` (`:9689-9698`), `randGemTile` (`:9699-9715`) and the flood
//!   fill `Spread.Gem` (`:3521-3607`).
//! - `Moss` (`WorldGen.cs:17587-17822`): `randMoss` (`:9716-9734`),
//!   `neonMossBiome` (`:9735-9851`), `setMoss` (`:9852-9859`), `Spread.Moss`
//!   (`:3453-3520`) and the scatter/arm sweeps.
//! - `Webs And Honey` (`WorldGen.cs:20157-20225`): the post-hoc pass that
//!   fills the spider walls with cobweb and the hive walls with honey +
//!   speleothems, keyed purely on the wall id the earlier passes left.
//!
//! Tiles (`TileID.cs`): the stone 1 (`:439`), the dirt 0 (`:437`), the gray
//! brick 38 (`:513`), the clay 40 (`:517`), the mud 59 (`:555`), the jungle
//! grass 60 (`:557`), the mushroom grass 70 (`:577`), the snow 147 (`:731`),
//! the ice 161 (`:759`), the ebonstone 25 (`:487`), the crimstone 203
//! (`:843`), the pearlstone 117 (`:671`), the marble 367 (`:1171`), the
//! granite 368 (`:1173`), the hive 225 (`:887`), the larva 231 (`:899`), the
//! pots 28 (`:493`), the cobweb 51 (`:539`), the stalactite 165 (`:767`), the
//! small piles 185 (`:807`), the large piles 187 (`:811`), the exposed gems
//! 178 (`:793`), the gems 67/66/63/65/64/68 (`:563-573`) and the moss family
//! 179-183 (`:795-803`) with the specials 381/534/536/539/625 (`:1199`,
//! `:1505`, `:1509`, `:1515`, `:1687`).
//! Walls (`WallID.cs`): the stone 1 (`:71`), the dirt 2 (`:73`), the gem
//! walls 48-53 (`:165-175`), the cave walls 54-58 (`:177-185`), the spider
//! wall 62 (`:193`), the hive wall 86 (`:241`) and the living wood 244
//! (`:557`).
//!
//! Deviations (ANALYSIS "Cave decorations (M5-STRUCT-5)"):
//! - **the wall-0 gates read the port's pre-laid walls as the C#'s 0.** The
//!   port's `fill_terrain` writes a wall under every solid row (dirt 2 /
//!   stone 1 / sandstone 187 — `terrain.rs:284-289`), while the C# leaves
//!   them 0 until `Cave Walls` runs (`WorldGen.cs:17833`, after these
//!   passes). So every `wall != 0` test in `nextCount`, `Spread.Spider`,
//!   `Spread.Gem` and `Spread.Moss` is evaluated against
//!   [`BASELINE_WALLS`] as if the cell were unwalled; only a wall the port
//!   actually painted (jungle/mud/hive/gem/moss/cave walls) counts.
//! - the RNG is the C# Knuth per-pass stream
//!   (`Streams::pass_rng()` in `Spider Caves` etc. — `worldgen::noise::PassRng`,
//!   the vanilla per-pass re-seed `WorldGenerator.cs:497`), the same
//!   `UnifiedRandom` algorithm vanilla draws; the draw ORDER and the algorithm
//!   both match.
//! - `Spread.Spider`'s `AddBuriedChest` arm (`:3664`) rides the shared
//!   `buried_chest::add_buried_chest` core (`WorldGen.cs:36293-37984`) with
//!   `chestStyle 15`, `mainItemInChest 939` and `notNearOtherChests: true`
//!   (`:58411`); the early vetoes abort before any draw and the stocking seam
//!   receives the argument style 15 and the resolved style separately
//!   (`stock_placed_chest_resolved`).
//! - `PlaceTile`-shaped writes use the port's single-tile idiom
//!   (`structures.rs:344`): `frame_x = style * 18`, `frame_y = 0`, instead of
//!   the C#'s 2x2/3x2 `TileObjectData` frames (the port's framer recomputes
//!   the object frames at the pipeline end).
//! - `neonMossBiome`/`SpreadGrass` ride the port's one-shot
//!   `growth::spread_grass` (`growth.rs:601`, `WorldGen.cs:75146-75270`);
//!   the C#'s bounded 3x3 recursion (`grassSpread < 1000`) is not modelled —
//!   the sweeps call it per neighbour instead.
//! - W4-g41 ports the egg-sac validator chain (`CheckStalactite`
//!   `WorldGen.cs:39431-39610` → `UpdateStalagtiteStyle` `:39078-39153` →
//!   `GetStalagtiteStyle`/`GetDesiredStalagtiteStyle` `:39258-39308`/
//!   `:39155-39257` + `InvalidTileForPilesOrSpeleothems` `:39414-39430`)
//!   verbatim, wired through `PlaceTight`'s tail (`:38755-38758`); the
//!   `destroyObject` kills ride `edit::remove_tile` (the generation strip —
//!   the guarded `Check*` re-entries early-return in the C#, so no cascade).
//!   The missing `PlaceUncheckedStalactite` arms (hanging granite/marble,
//!   rising hive), the `tileMoss[627]` member, the `PlacePot` halfBrick
//!   clear + remix centre veto (`:54611-54614`, W4-g41 FINAL), the
//!   `PlaceSmallPile` boulder-seat veto + `anyLava` guard, the
//!   spider pass's `shroomCount > 1` retry veto + `ILied` tail dispatch +
//!   remix y-bands, the webs pass's DST row-50 start + `ILied` honey arm and
//!   `SpiderWallRemover` (`:78435-78514`, WIRED by the W4-g41 follow-up —
//!   its `FinishNotTheBees` host is ported in `not_the_bees.rs`) land with it.
//!   Census: `docs/research/93-spider-cave-census.md`.
//! - M5-SEED-1 ports the for-the-worthy arms of this file against the world's
//!   own flags (`World::seeds`, the `generate` publication of
//!   `GenOptions::flags` — a classic world reads no flag and stays
//!   byte-identical): the spider-cave attempt count (`WorldGen.cs:17476-17494`),
//!   the neon-moss x band (`:17624-17630`) and the neon-moss blob radius and
//!   length (`:9772-9780`). The tenth-anniversary arms are ported too: the
//!   gem-cave ×1.5 (`:17548-17551`), the moss `num *= 2` (`:17604-17607`) and
//!   its `Next(2)`/`randMoss(justNeon)` anchor draw (`:17619-17622`). The
//!   secret-seed `noSpiderCaves`/`ILied` pair is ported: `pass_spider_caves`
//!   gates on `world.micro_seeds.no_spiders()` (`:17471`) and the
//!   `manySpiderCaves` tail calls `micro_finish::no_spider_caves_i_lied`
//!   (`:17536-17539`). Still unported: the remix, not-the-bees and dont-starve
//!   arms (alternative C# draw schedules, not mere multipliers) and the
//!   Spider Caves `notTheBees` `Main.tileSolid[225] = true` toggle
//!   (`:17495-17498`, reset `:17531-17533`). The classic 0.38-0.62 neon-moss
//!   centre re-roll (`:17631-17637`) is now ported; the drunk arm skips it (the
//!   port's drunk path is a single draw, exactly the C#).
//! - the moss pass's shimmer exclusion is ported: `gv.shimmer_position`
//!   (published by `step_shimmer` before `step_moss`) and
//!   `SHIMMER_SAFETY_DISTANCE` (150) gate arms B/C/D
//!   (`WorldGen.cs:17707`, `:17728`, `:17739`).
//! - the `Webs And Honey` hive arm keys on wall 86 (`WallID.HiveUnsafe`),
//!   which `hive::step_beehives` paints (`t.wall = 86`, `hive.rs:253/275`)
//!   before this pass runs (`pipeline.rs`), so the hive arm is live.
//!
//! W4-c29 gem-moss fidelity (ANALYSIS "Gem-moss fidelity (W4-c29)"):
//! - `Spread.Gem`'s `hashSet.Add` return is ignored (`WorldGen.cs:3544`) —
//!   a twice-enqueued cell re-processes and its solid branch re-draws the
//!   `randGemTile` conversions; the former dedup dropped those draws.
//! - the exposed-gem write is `PlaceTile`'s 178 arm (`:60288-60299`): the
//!   `CheckAndAdjustMultiDirectionalTile` anchor gate (`:60911-60964`, the
//!   slope-allowing four-face anchors) + the `Next(3)*18` frame-row draw —
//!   the former `place_framed` write carried neither.
//! - `neonMossBiome`'s classic clamps ride the C#'s edges (`num6` top under
//!   the rock line, `num7` bottom at maxY, `:9805-9831`), SET the drift to
//!   ±5.0, keep the step budget a scaled double and paint the exclusive
//!   loops — the M5-STRUCT-5 draft inverted the clamp edge, nudged ±2.0,
//!   truncated the budget and painted the inclusive rim.
//! - the moss pass's arm A runs the C#'s `num2`/`num3` reject ledger
//!   (`:17640-17694`) and the exclusion scan carries `Main.tileDungeon`;
//!   arm F walks the map live column-major over `Main.tileMoss` (627
//!   included) instead of a row-major snapshot.
//! - `neonMossBiome`'s remix clamp (`Main.remixWorld`, `:9805-9815`) stays
//!   unported with the other remix draw schedules.

use std::collections::HashSet;

use super::{
    Rng, TILE_DIRT, TILE_SAND, TILE_SNOW, TILE_STONE, WALL_DIRT, WALL_SANDSTONE, WALL_STONE,
};
use crate::growth::spread_grass_rng;
use crate::tile::{Tile, FLAG_ACTIVE, FLAG_HALF_BRICK};
use crate::tiledata as td;
use crate::tiledata::{SET_BOULDERS, TILE_MOSS, TILE_SOLID, TILE_SOLID_TOP};
use crate::world::World;

// --- the ids these passes paint ----------------------------------------------

/// `TileID.Clay` (`TileID.cs:640`) — a `Spread.Gemmable` target.
const TILE_CLAY: u16 = 40;
/// `TileID.Mud` (`TileID.cs:736`).
const TILE_MUD: u16 = 59;
/// `TileID.JungleGrass` (`TileID.cs:741`).
const TILE_JUNGLE_GRASS: u16 = 60;
/// `TileID.Pearlstone` (`TileID.cs:863`) — a `Spread.Gemmable` target.
const TILE_PEARLSTONE: u16 = 117;
/// `TileID.Ebonstone` (`TileID.cs:679`).
const TILE_EBONSTONE: u16 = 25;
/// `TileID.Crimstone` (`TileID.cs:1035`).
const TILE_CRIMSTONE: u16 = 203;
/// `TileID.Marble` (`TileID.cs:1365`).
const TILE_MARBLE: u16 = 367;
/// `TileID.Granite` (`TileID.cs:1367`).
const TILE_GRANITE: u16 = 368;
/// `TileID.GrayBrick` (`TileID.cs:705`) — a `Spread.Gemmable` target.
const TILE_GRAY_BRICK: u16 = 38;
/// `TileID.IceBlock` (`TileID.cs:891`).
const TILE_ICE: u16 = 161;
/// `TileID.MushroomGrass` (`TileID.cs:781`).
const TILE_MUSHROOM_GRASS: u16 = 70;
/// `TileID.Hive` (`TileID.cs:1081`).
const TILE_HIVE: u16 = 225;
/// `TileID.Larva` (`TileID.cs:1093`).
const TILE_LARVA: u16 = 231;
/// `TileID.Pots` (`TileID.cs:516`).
const TILE_POT: u16 = 28;
/// `TileID.Cobweb` (`TileID.cs:731`).
const TILE_COBWEB: u16 = 51;
/// `TileID.Stalactite` (`TileID.cs:959`).
const TILE_STALACTITE: u16 = 165;
/// `TileID.SmallPiles` (`TileID.cs:1001`).
const TILE_SMALL_PILES: u16 = 185;
/// `TileID.LargePiles2` (`TileID.cs:1003`).
const TILE_LARGE_PILES: u16 = 187;
/// `TileID.ExposedGems` (`TileID.cs:985`).
const TILE_EXPOSED_GEMS: u16 = 178;
/// `TileID.LavaMoss` (`TileID.cs:1391`).
const TILE_LAVA_MOSS: u16 = 381;
/// `WorldGen.PlaceTile`'s positive-liquid refusal set (`WorldGen.cs:60051,60065`) -
/// a cell with `liquid > 0` refuses these types. Of these only 51 (cobweb) is
/// ever written through [`place_framed`]; the rest are listed for fidelity. The
/// C#'s `checkingLiquid()` half of the gate is not modelled: the port has no
/// pending-liquid bit and worldgen never sets one.
const LIQUID_REFUSED_TILES: [u16; 17] = [
    3, 20, 24, 27, 32, 51, 69, 72, 201, 352, 529, 624, 700, 637, 656, 701, 697,
];
/// `TileID.GreenMoss`..`PurpleMoss` (`TileID.cs:795-803`).
const MOSS_TILES: [u16; 5] = [179, 180, 181, 182, 183];
/// The neon moss list `WorldGen.randMoss` draws from (`WorldGen.cs:9718`):
/// `ArgonMoss`, `XenonMoss`, `KryptonMoss`, `VioletMoss`.
const NEON_MOSS: [u16; 4] = [539, 536, 534, 625];
/// The gem tiles by `randGem()` index (`WorldGen.cs:9699-9715`):
/// amethyst, topaz, sapphire, emerald, ruby, diamond.
const GEM_TILES: [u16; 6] = [67, 66, 63, 65, 64, 68];
/// `WallID.AmethystUnsafe`..`DiamondUnsafe` (`WallID.cs:165-175`).
const WALL_GEM_BASE: u16 = 48;
/// `WallID.CaveUnsafe` (`WallID.cs:177`).
const WALL_MOSS_BASE: u16 = 54;
/// `WallID.HiveUnsafe` (`WallID.cs:241`).
const WALL_HIVE: u16 = 86;
/// `WallID.SpiderUnsafe` (`WallID.cs:193`).
const WALL_SPIDER: u16 = 62;
/// `WallID.LivingWoodUnsafe` (`WallID.cs:557`) — `nextCount` bails on it.
const WALL_LIVING_WOOD: u16 = 244;

/// `Main.tileDungeon` (`Main.cs:7992-7997`) — the six dungeon bricks: the
/// blue/green/pink 41/43/44 plus the ancient 677/678/679. The moss pass's
/// neon-anchor exclusion scan reads it (`WorldGen.cs:17666`).
const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];

/// The walls the port's terrain pre-lays under every solid row
/// (`terrain.rs:284-289`) — the deviation counterpart of the C#'s `wall == 0`.
const BASELINE_WALLS: [u16; 4] = [WALL_STONE, WALL_DIRT, WALL_SANDSTONE, 216];

/// The port's adaptation of the C#'s `tile.wall != 0` test: a cell is
/// "walled" only when it carries a wall the port actually painted. Wall 0 is
/// NO wall — it must read as unwalled, exactly like the C#
/// (`WorldGen.cs:3646`: `if (SolidTile(item.X, item.Y) || tile.wall != 0)` is
/// FALSE for `wall == 0`, and `:9539` tests `Main.tile[x, y].wall != 0`).
fn has_real_wall(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.wall != 0 && !BASELINE_WALLS.contains(&t.wall)
}

/// The live `Main.tileSolid[kind]` reading for the Spider/Gem/Moss passes: the
/// boot `TILE_SOLID` table plus the live slots the passes poke — `WorldGen.cs`
/// clears 162/225 at the UndergroundHouses tail (`:17235-17236`), Spider Caves
/// flips 225 true under `notTheBees` (`:17495-17498`) and at its tail restores
/// 225 false and 162 true (`:17531-17535`), Piles restores 225 (`:19616`),
/// LihzahrdTemplePart2/CaveWalls clear 162 (`:17827`/`:17835`) and Larva
/// restores it (`:21065`). `tile_solid_225`/`tile_solid_162` are the C#
/// `Main.tileSolid` live slots; 190/226/379 still ride the coarse `bubble_solid`
/// window (`false` inside Spider Caves..Moss, `true` for stalac/webs/long-moss/
/// runtime).
fn tile_kind_solid(world: &World, kind: u16, bubble_solid: bool) -> bool {
    // `A06-0015`: live `Main.tileSolid` (162/225/192/481-483/484/659/190/226
    // windows ride the World slots); 379 stays the pass-local `bubble_solid`.
    world.tile_solid_live(kind) && (bubble_solid || kind != 379)
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`) — a null tile reads solid;
/// an out-of-range tile reads false (the C#'s `catch`). `bubble_solid` models
/// the pass-local `Main.tileSolid` window: false from Spider Caves (`:17473`)
/// until `:17970`, so the bubble tile (and the 162/190/225/226 temple/spider
/// window kinds 190/226 and the bubble 379 are not solid for the pocket search and the cave-decor spreads,
/// but is solid again for Stalac/Webs/LongMoss.
fn solid_tile(world: &World, x: i32, y: i32, bubble_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && tile_kind_solid(world, t.kind, bubble_solid)
        && !TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `WorldGen.SolidTile2` (`WorldGen.cs:71253-71270`) — the pile-seat solidity:
/// `active && tileSolid && ((Platform && (halfBrick || topSlope)) || slope
/// == 0) && !halfBrick && !inActive`. Unlike `SolidTile` it does not exclude
/// `tileSolidTop`. `bubble_solid` models the `Main.tileSolid[379]` window
/// (`:17473` false through Spider Caves, `:17970` true for Stalac/Webs), as in
/// [`solid_tile`].
fn solid_tile2(world: &World, x: i32, y: i32, bubble_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && tile_kind_solid(world, t.kind, bubble_solid)
        && ((crate::tiledata::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

// --- the pocket measure ------------------------------------------------------

/// `WorldGen.countTiles`'s scratch state (`WorldGen.cs:9498-9509`): the
/// counters the pass's acceptance tests read.
#[derive(Default, Clone, Copy)]
pub(super) struct CaveCounts {
    pub(super) tiles: i32,
    shroom: i32,
    lava: i32,
    ice: i32,
    sand: i32,
    rock: i32,
    /// The C# bails by setting `numTileCount = maxTileCount` (the border, the
    /// living-wood wall, the shimmer liquid, an unwalled cell under the
    /// non-jungle reading, or the lava when `!lavaOk`).
    bailed: bool,
}

/// `WorldGen.countTiles` (`WorldGen.cs:9498-9587`) over an explicit stack: the
/// C# recursion depth is the pocket size, so the port walks it iteratively.
/// The traversal order is **not** free: the C# `nextCount` recurses left,
/// right, up, down (`WorldGen.cs:9581-9584`), and on an early bail the
/// partial `shroom`/`lava`/`ice`/`sand`/`rock` counters hold the cells
/// visited so far — `pass_spider_caves` reads `c.shroom > 1`
/// (`WorldGen.cs:17521-17524`) on a bailed (`3500`) pocket, and the moss
/// arm reads `lava`/`ice`/`rock`/`shroom`. The LIFO stack therefore pushes
/// in reverse so each pop visits `(x-1,y)`, `(x+1,y)`, `(x,y-1)`, `(x,y+1)`
/// and exhausts each subtree before the next sibling, matching the C#
/// pre-order DFS 1:1. Shared with the dead-man's-chest pocket gate
/// (`mini_biomes::dead_mans_good_spot`, `WorldGen.cs:9498-9587` — the same
/// `countTiles(jungle: false, lavaOk: true)` reading, the same baseline-wall
/// adaptation).
pub(super) fn count_tiles(
    world: &World,
    x: i32,
    y: i32,
    lava_ok: bool,
    max: i32,
    strict_wall: bool,
) -> CaveCounts {
    count_tiles_bubble(world, x, y, lava_ok, max, strict_wall, false)
}

/// [`count_tiles`] with the `Main.tileSolid[379]` bubble state explicit: the
/// Dead Man's Chest pocket gate runs at MicroBiomes time, where `tileSolid[379]`
/// is restored true (`WorldGen.cs:19748`, not reset until TileCleanup `:21703`),
/// so active 379 counts as solid there; the spider/gem windows keep false.
pub(super) fn count_tiles_bubble(
    world: &World,
    x: i32,
    y: i32,
    lava_ok: bool,
    max: i32,
    strict_wall: bool,
    bubble_solid: bool,
) -> CaveCounts {
    let mut c = CaveCounts::default();
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut stack = vec![(x, y)];
    while let Some((x, y)) = stack.pop() {
        if c.tiles >= max {
            return c;
        }
        if x <= 1 || y <= 1 || x >= world.width - 1 || y >= world.height - 1 {
            c.bailed = true;
            c.tiles = max;
            return c;
        }
        let Some(t) = world.tile(x, y) else {
            continue;
        };
        // `nextCount` records only OPEN cells in `CountedTiles`
        // (`WorldGen.cs:9523,9579`): a solid boundary cell is never
        // memoised, so it is re-counted once per adjacent open cell. The
        // early-out must therefore run for open cells only; it sits before
        // the wall/lava/shimmer gates exactly like the C# `ContainsKey` test.
        let open = !solid_tile(world, x, y, bubble_solid);
        if open && !seen.insert((x, y)) {
            continue;
        }
        // The wall gate (the C# `!jungle` branch - every pass here runs with
        // `jungle: false`). `strict_wall` is the literal `wall != 0` reading
        // (`WorldGen.cs:9539-9543`) used by callers outside this module (the
        // DeadMansChestBiome pocket gate, `mini_biomes.rs`); the spider/moss
        // passes keep the baseline-wall adaptation (see the module header).
        let walled = if strict_wall {
            t.wall != 0
        } else {
            has_real_wall(world, x, y) || t.wall == WALL_LIVING_WOOD
        };
        if walled {
            c.bailed = true;
            c.tiles = max;
            return c;
        }
        let lava_here = t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava;
        let shimmer_here = t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer;
        if shimmer_here {
            c.bailed = true;
            c.tiles = max;
            return c;
        }
        if lava_here {
            c.lava += 1;
            if !lava_ok {
                c.bailed = true;
                c.tiles = max;
                return c;
            }
        }
        if t.active() {
            if t.kind == TILE_MUSHROOM_GRASS {
                c.shroom += 1;
            }
            if t.kind == TILE_STONE {
                c.rock += 1;
            }
            if t.kind == TILE_SNOW || t.kind == TILE_ICE {
                c.ice += 1;
            }
            if t.kind == TILE_SAND || t.kind == 396 || t.kind == 397 {
                c.sand += 1;
            }
        }
        if open {
            c.tiles += 1;
            // `WorldGen.cs:9581-9584` — `nextCount(x - 1, y)`,
            // `nextCount(x + 1, y)`, `nextCount(x, y - 1)`,
            // `nextCount(x, y + 1)`: pre-order DFS left, right, up, down.
            // Push in reverse so the LIFO pop visits that order and dives
            // into each child's subtree before the next sibling.
            stack.push((x, y + 1));
            stack.push((x, y - 1));
            stack.push((x + 1, y));
            stack.push((x - 1, y));
        }
    }
    c
}

/// `WorldGen.InWorld(i, j, fluff)` (`WorldGen.cs:9688-9695`).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && y >= fluff && x < world.width - fluff && y < world.height - fluff
}

// --- the gem cave ------------------------------------------------------------

/// `WorldGen.randGem` (`WorldGen.cs:9689-9698`) — the rejection loop until an
/// enabled gem index comes out.
fn rand_gem(rng: &mut Rng, gem: &[bool; 6]) -> usize {
    loop {
        let num = rng.range(0, 6) as usize;
        if gem[num] {
            return num;
        }
    }
}

/// `WorldGen.randGemTile` (`WorldGen.cs:9699-9715`) — 19/20ths of the time the
/// stone stays stone, otherwise the gem for the index.
///
/// The W4-c29 witness instruments this draw: the C# ignores the
/// `hashSet.Add` return (`:3544`), so a re-visited cell redraws here — the
/// counter is the only way to observe that (the second visit of a stone cell
/// changes no tile most of the time). Test-only, no production cost: the
/// counter is thread-local so sibling tests (`gem_cave`/`pass_gem_caves`)
/// running in parallel cannot inflate another test's measurement window.
#[cfg(test)]
std::thread_local! {
    static RAND_GEM_TILE_DRAWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn rand_gem_tile_draws() -> usize {
    RAND_GEM_TILE_DRAWS.with(|c| c.get())
}

#[cfg(test)]
fn rand_gem_tile_draws_reset() {
    RAND_GEM_TILE_DRAWS.with(|c| c.set(0));
}

fn rand_gem_tile(rng: &mut Rng, gem: &[bool; 6]) -> u16 {
    #[cfg(test)]
    RAND_GEM_TILE_DRAWS.with(|c| c.set(c.get() + 1));
    if rng.range(0, 20) != 0 {
        return TILE_STONE;
    }
    GEM_TILES[rand_gem(rng, gem)]
}

/// `Spread.Gemmable` (`WorldGen.cs:3791-3798`).
fn gemmable(kind: u16) -> bool {
    matches!(kind, 0 | 1 | 40 | 59 | 60 | 70 | 147 | 161)
}

/// `Spread.Gem` (`WorldGen.cs:3521-3607`) — the BFS over the same open region
/// `countTiles` measured: the solid/walled cells get gem tiles (and their four
/// neighbours), the open cells get a gem wall and, half the time, an exposed
/// gem.
///
/// W4-c29 gem-fidelity: the C#'s `hashSet.Add(item)` (`:3544`) IGNORES its
/// return — a cell enqueued twice in one wave (two open neighbours both
/// pushing it before either is processed) is processed on EVERY visit, and
/// the solid branch's `randGemTile` conversions re-draw each time. The port's
/// former `if !seen.insert(item) { continue; }` dedup dropped those draws
/// (the g41 census's "gem-fidelity row"). The insert now ignores its result
/// like the C#; a re-visited open cell reads its freshly painted gem wall
/// (`has_real_wall`) and takes the solid branch, exactly as the C#'s
/// `tile.wall != 0` re-read does.
fn spread_gem(world: &mut World, rng: &mut Rng, x: i32, y: i32, gem: &[bool; 6]) {
    spread_gem_impl(world, rng, x, y, gem, false)
}

/// Test-only reference for the W4-c29 witness: the SAME walk with the dedup
/// the C# dropped (`if !seen.insert(item) { continue; }`, `:3544`). Running
/// the port's body and this one on the same duplicate-visit fixture must
/// produce different stream positions / tile fields — that difference is the
/// contract the ignored `Add` encodes.
#[cfg(test)]
fn spread_gem_dedup_reference(world: &mut World, rng: &mut Rng, x: i32, y: i32, gem: &[bool; 6]) {
    spread_gem_impl(world, rng, x, y, gem, true)
}

fn spread_gem_impl(world: &mut World, rng: &mut Rng, x: i32, y: i32, gem: &[bool; 6], dedup: bool) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut next: Vec<(i32, i32)> = vec![(x, y)];
    while !next.is_empty() {
        let cur = std::mem::take(&mut next);
        for item in cur {
            if !in_world(world, item.0, item.1, 1) {
                continue;
            }
            // `hashSet.Add(item)` (`:3544`) — the return is ignored.
            if dedup && !seen.insert(item) {
                continue;
            }
            seen.insert(item);
            if solid_tile(world, item.0, item.1, false) || has_real_wall(world, item.0, item.1) {
                let kind = world.tile(item.0, item.1).map(|t| (t.active(), t.kind));
                if let Some((active, tile_kind)) = kind {
                    if active {
                        if gemmable(tile_kind) {
                            let kind = rand_gem_tile(rng, gem);
                            if let Some(t) = world.tile_mut(item.0, item.1) {
                                t.kind = kind;
                            }
                        }
                        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                            let (nx, ny) = (item.0 + dx, item.1 + dy);
                            let ok = world
                                .tile(nx, ny)
                                .is_some_and(|t| t.active() && gemmable(t.kind));
                            if ok {
                                let kind = rand_gem_tile(rng, gem);
                                if let Some(t) = world.tile_mut(nx, ny) {
                                    t.kind = kind;
                                }
                            }
                        }
                    }
                }
            } else {
                let wall = WALL_GEM_BASE + rand_gem(rng, gem) as u16;
                if let Some(t) = world.tile_mut(item.0, item.1) {
                    t.wall = wall;
                }
                let inactive = world.tile(item.0, item.1).is_some_and(|t| !t.active());
                if inactive && rng.range(0, 2) == 0 {
                    // `PlaceTile(item.X, item.Y, 178, mute: true, forced:
                    // false, -1, randGem())` (`:3655`) — the style draws
                    // BEFORE the placement arm's anchor gate.
                    let style = rand_gem(rng, gem) as i32;
                    place_exposed_gem(world, rng, item.0, item.1, style);
                }
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let cand = (item.0 + dx, item.1 + dy);
                    if !seen.contains(&cand) {
                        next.push(cand);
                    }
                }
            }
        }
    }
}

/// `WorldGen.gemCave` (`WorldGen.cs:9671-9688`).
fn gem_cave(world: &mut World, rng: &mut Rng, x: i32, y: i32) {
    count_tiles(world, x, y, false, 300, false);
    let mut gem = [false; 6];
    gem[rng.range(0, 6) as usize] = true;
    for j in 0..6usize {
        if rng.range(0, 6) == 0 {
            gem[j] = true;
        }
    }
    spread_gem(world, rng, x, y, &gem);
}

// --- the spider cave ---------------------------------------------------------

/// `WorldGen.PlaceTight` (`WorldGen.cs:38738-38761`) → the stalactite.
/// Generic over the pass stream ([`WorldGenRand`]) so the spider cave's
/// `Rng` and the Stalac pass's `UnifiedRandom` share one port (W4-d106 R4).
/// The `CheckStalactite` tail (`:38755-38758`) runs for every caller; `spiders`
/// also selects the pass's `Main.tileSolid[379]` window for the support checks
/// (true only in `Spread.Spider`, `:3675`, where 379 is non-solid, `:17473`).
///
/// KEEP-ONE GRAFTED (research-88 §3.2 / research-96 §3, the g41 stalactite
/// 6-point FINAL; research-312 §2.1): g41's chain body wins — the validator
/// runs INSIDE `place_tight`'s tail (the C# `PlaceTight` tail,
/// `WorldGen.cs:38755-38758`), and the four Stalac call sites' explicit
/// `check_stalactite` blocks dropped at the batch-B merge (the
/// double-validation trap — keeping both doubles the `Next(3)` mismatch
/// draws). The signature is d106's generalisation over [`WorldGenRand`] so
/// the spider pass's `Rng` and the Stalac pass's `UnifiedRandom` share one
/// port (matrix-88 §3.2 point 2).
pub(crate) fn place_tight(
    world: &mut World,
    rng: &mut impl super::chest_stock::WorldGenRand,
    x: i32,
    y: i32,
    spiders: bool,
) {
    let blocked = world.tile(x, y).is_some_and(|t| t.any_shimmer());
    let larva = world.tile(x, y).is_some_and(|t| t.active() && t.kind == TILE_LARVA);
    if blocked || larva {
        return;
    }
    let prefer_small = rng.next(2) == 0;
    let variation = rng.next(3);
    place_unchecked_stalactite(world, x, y, prefer_small, variation, spiders);
    // `:38755-38758` — the post-placement support validation (W4-g41): an
    // unsupported sac pops, a mismatched style re-rolls (the chain's only
    // RNG draw, `UpdateStalagtiteStyle` `:39100`).
    if world.tile(x, y).is_some_and(|t| t.active() && t.kind == TILE_STALACTITE) {
        check_stalactite_with(world, rng, x, y, !spiders);
    }
}

// --- the egg-sac validator chain (W4-g41) -------------------------------------
//
// `CheckStalactite` → `UpdateStalagtiteStyle` → `GetStalagtiteStyle` /
// `GetDesiredStalagtiteStyle` (`WorldGen.cs:39431-39610` / `:39078-39153` /
// `:39258-39308` / `:39155-39257`):
// the support check the C# runs after every `PlaceTight`. The kills ride the
// `destroyObject = true` flag (`:39463`/`:39501`/`:39551`) — the guarded
// `Check*` re-entries early-return, so the port's `edit::remove_tile` (the
// generation strip, no cascade) is the faithful stand-in. The C# `KillTile`
// zeroes `tile.type` (`:64546`), so the pair's type comparisons read the LIVE
// anchor kind of `Main.tile[x, j]`: when `j` itself was killed first (the top
// cell of a pair, `num == j`) the anchor's type is 0 and the second comparison
// fails, leaving the other cell alive — exactly like the C#.

/// `WorldGen.InvalidTileForPilesOrSpeleothems` (`WorldGen.cs:39414-39430`):
/// an active boulder (`TileID.Sets.Boulders`, `TileID.cs:504`) under the
/// object's seat invalidates it; out-of-world / null reads false.
fn invalid_tile_for_piles_or_speleothems(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 2) {
        return false;
    }
    world.tile(x, y).is_some_and(|t| t.active() && SET_BOULDERS.has(t.kind))
}

/// `WorldGen.GetStalagtiteStyle` (`WorldGen.cs:39258-39308`): the
/// `frameX / 54` → style decode; `None` is the C#'s `fail` (the default arm).
fn get_stalagtite_style(frame_x: i16) -> Option<i32> {
    match frame_x / 54 {
        0 => Some(7),
        1 => Some(0),
        2 => Some(11),
        3 => Some(12),
        4 => Some(1),
        5 => Some(2),
        6 => Some(3),
        7 => Some(4),
        8 => Some(5),
        9 => Some(6),
        10 => Some(8),
        11 => Some(9),
        12 => Some(10),
        _ => None,
    }
}

/// `WorldGen.GetDesiredStalagtiteStyle` (`WorldGen.cs:39155-39257`): the
/// frameY → (support side, height, top row) decode and the support-kind
/// style table. Returns `(desired_style, height, y)`; `None` is `fail`.
fn get_desired_stalagtite_style(world: &World, x: i32, j: i32) -> Option<(i32, i32, i32)> {
    let tile = world.tile(x, j)?;
    let mut y = j;
    let (side, height, support) = if tile.frame_y == 72 {
        // The small hanging sac: the support is the ceiling cell.
        (0, 1, world.tile(x, y - 1).map(|t| t.kind).unwrap_or(0))
    } else if tile.frame_y == 90 {
        // The small rising sac: the support is the floor cell.
        (1, 1, world.tile(x, y + 1).map(|t| t.kind).unwrap_or(0))
    } else if tile.frame_y >= 36 {
        // The tall rising pair (`54` is the bottom cell — step to the top).
        if tile.frame_y == 54 {
            y -= 1;
        }
        (4, 2, world.tile(x, y + 2).map(|t| t.kind).unwrap_or(0))
    } else {
        // The tall hanging pair (`18` is the bottom cell).
        if tile.frame_y == 18 {
            y -= 1;
        }
        (3, 2, world.tile(x, y - 1).map(|t| t.kind).unwrap_or(0))
    };
    // `:39198-39206` — stone/moss → style 0, with the spider override: a
    // tall hanging pair (`side == 3`) over a spider wall is the egg-sac
    // style 11.
    if support == TILE_STONE || TILE_MOSS.has(support) {
        let desired = if side == 3 && tile.wall == WALL_SPIDER { 11 } else { 0 };
        return Some((desired, height, y));
    }
    let desired = match support {
        200 => 10,
        164 => 8,
        163 => 9,
        117 | 402 | 403 => 1,
        25 | 398 | 400 => 2,
        203 | 399 | 401 => 3,
        396 | 397 => 4,
        367 => 6,
        368 => 5,
        147 | 161 => 7,
        // `:39248-39255` — the hive arm only serves the small sacs.
        225 if side == 0 || side == 1 => 12,
        _ => return None,
    };
    Some((desired, height, y))
}

/// `WorldGen.UpdateStalagtiteStyle` (`WorldGen.cs:39078-39153`): the
/// current/desired style pair; on mismatch the `Next(3)*18` variation draw
/// (`:39100`, the chain's ONLY RNG draw) plus the desired-style frame base
/// rewritten over the object's height. The `netMode == 1` early-true
/// (`:39080`) is the client skip — worldgen runs offline (netMode 0).
fn update_stalagtite_style(world: &mut World, rng: &mut impl super::chest_stock::WorldGenRand, x: i32, j: i32) -> bool {
    let Some(tile) = world.tile(x, j) else {
        return true;
    };
    let Some(style) = get_stalagtite_style(tile.frame_x) else {
        return false;
    };
    let Some((desired, height, y)) = get_desired_stalagtite_style(world, x, j) else {
        return false;
    };
    if style != desired {
        let mut num = rng.next(3) * 18;
        // `:39101-39142` — the 13-case desired-style base switch (case 7 is
        // the identity `num = num`).
        num += match desired {
            0 => 54,
            1 => 216,
            2 => 270,
            3 => 324,
            4 => 378,
            5 => 432,
            6 => 486,
            7 => 0,
            8 => 540,
            9 => 594,
            10 => 648,
            11 => 108,
            12 => 162,
            _ => 0,
        };
        for i in y..y + height {
            if let Some(t) = world.tile_mut(x, i) {
                t.frame_x = num as i16;
            }
        }
    }
    true
}

/// `Main.tile[x, j].type` read live at each `CheckStalactite` kill test
/// (`WorldGen.cs:39464`, `:39502`, `:39552`, `:39600`): `KillTile` resets the
/// killed cell's type to 0 (`:64546`), so an anchor cell killed first reads 0.
fn live_anchor_kind(world: &World, x: i32, j: i32) -> u16 {
    world.tile(x, j).map_or(0, |t| t.kind)
}

/// `WorldGen.CheckStalactite` (`WorldGen.cs:39431-39610`): the four frameY
/// arms' support validation. A failed check kills the object's cells whose
/// kind still matches the original (`destroyObject` kills — no cascade).
///
/// The worldgen caller (`PlaceTight`'s tail, `:38754-38758`) passes the pass's
/// `Main.tileSolid[379]` window through [`check_stalactite_with`]; this wrapper
/// is the runtime `edit::kill` entry point, where 379 is solid (boot table).
pub(crate) fn check_stalactite(world: &mut World, rng: &mut impl super::chest_stock::WorldGenRand, x: i32, j: i32) {
    check_stalactite_with(world, rng, x, j, true);
}

fn check_stalactite_with(
    world: &mut World,
    rng: &mut impl super::chest_stock::WorldGenRand,
    x: i32,
    j: i32,
    bubble_solid: bool,
) {
    let Some(tile) = world.tile(x, j) else {
        return;
    };
    // `KillTile` sets `tile.type = 0` (`WorldGen.cs:64546`), so each
    // `Main.tile[x, num].type == Main.tile[x, j].type` test reads the LIVE
    // anchor kind, not a cached original — see [`live_anchor_kind`].
    let mut num = j;
    if tile.frame_y == 72 {
        // The small hanging sac (`:39003-39036`).
        let mut flag = !solid_tile(world, x, num - 1, bubble_solid);
        if !flag && !update_stalagtite_style(world, rng, x, num) {
            flag = true;
        }
        if flag && world.tile(x, num).is_some_and(|t| t.kind == live_anchor_kind(world, x, j)) {
            let _ = crate::edit::remove_tile(world, x, num);
        }
        return;
    }
    if tile.frame_y == 90 {
        // The small rising sac (`:39037-39074`) — the boulder-seat veto.
        let mut flag = !solid_tile(world, x, num + 1, bubble_solid);
        if !flag && invalid_tile_for_piles_or_speleothems(world, x, num + 1) {
            flag = true;
        }
        if !flag && !update_stalagtite_style(world, rng, x, num) {
            flag = true;
        }
        if flag && world.tile(x, num).is_some_and(|t| t.kind == live_anchor_kind(world, x, j)) {
            let _ = crate::edit::remove_tile(world, x, num);
        }
        return;
    }
    if tile.frame_y >= 36 {
        // The tall rising pair (`:39075-39128`).
        if tile.frame_y == 54 {
            num -= 1;
        }
        let mut flag = !solid_tile(world, x, num + 2, bubble_solid);
        let top = world.tile(x, num);
        let bot = world.tile(x, num + 1);
        if !top.is_some_and(|t| t.active())
            || !bot.is_some_and(|t| t.active())
            || top.map(|t| t.kind) != bot.map(|t| t.kind)
        {
            flag = true;
        }
        if top.map(|t| t.frame_x) != bot.map(|t| t.frame_x) {
            flag = true;
        }
        if !flag && invalid_tile_for_piles_or_speleothems(world, x, num + 2) {
            flag = true;
        }
        if !flag && !update_stalagtite_style(world, rng, x, num) {
            flag = true;
        }
        if flag {
            if world.tile(x, num).is_some_and(|t| t.kind == live_anchor_kind(world, x, j)) {
                let _ = crate::edit::remove_tile(world, x, num);
            }
            if world
                .tile(x, num + 1)
                .is_some_and(|t| t.kind == live_anchor_kind(world, x, j))
            {
                let _ = crate::edit::remove_tile(world, x, num + 1);
            }
        }
        return;
    }
    // The tall hanging pair (`:39129-39174`) — the egg sac's own arm.
    if tile.frame_y == 18 {
        num -= 1;
    }
    let mut flag = !solid_tile(world, x, num - 1, bubble_solid);
    let top = world.tile(x, num);
    let bot = world.tile(x, num + 1);
    if !top.is_some_and(|t| t.active())
        || !bot.is_some_and(|t| t.active())
        || top.map(|t| t.kind) != bot.map(|t| t.kind)
    {
        flag = true;
    }
    if top.map(|t| t.frame_x) != bot.map(|t| t.frame_x) {
        flag = true;
    }
    if !flag && !update_stalagtite_style(world, rng, x, num) {
        flag = true;
    }
    if flag {
        if world.tile(x, num).is_some_and(|t| t.kind == live_anchor_kind(world, x, j)) {
            let _ = crate::edit::remove_tile(world, x, num);
        }
        if world
            .tile(x, num + 1)
            .is_some_and(|t| t.kind == live_anchor_kind(world, x, j))
        {
            let _ = crate::edit::remove_tile(world, x, num + 1);
        }
    }
}

/// `WorldGen.PlaceUncheckedStalactite` (`WorldGen.cs:38762-39076`) — the
/// support-type frame table. The port keeps the arms the port's world can
/// actually produce (spiders, the ice family, stone/moss, hive, the sandstone
/// pair, granite and marble); [`write_stalactite`] copies the support cell's
/// paint/coating (`CopyPaintAndCoating`) and runs `ClearSlope`.
pub(crate) fn place_unchecked_stalactite(
    world: &mut World,
    x: i32,
    y: i32,
    prefer_small: bool,
    variation: i32,
    spiders: bool,
) {
    let variation = variation.clamp(0, 2);
    // `spiders` is true only for `Spread.Spider`'s `PlaceTight(…, spiders:true)`
    // (`WorldGen.cs:3675`), i.e. inside the Spider Caves pass where
    // `Main.tileSolid[379] = false` (`:17473`); outside that window 379 is
    // solid. The two `SolidTile` seats below must see the same table state as
    // the caller's own `solid_tile(…, false)` gate.
    let bubble_solid = !spiders;
    let hanging = solid_tile(world, x, y - 1, bubble_solid)
        && !world.tile(x, y).is_some_and(|t| t.active())
        && !world.tile(x, y + 1).is_some_and(|t| t.active());
    if hanging {
        let support = world.tile(x, y - 1).map(|t| t.kind).unwrap_or(0);
        // `Main.tileMoss` (`Main.cs:7293-7333`) — the generated set carries
        // the rainbow moss 627 (`Main.cs:7317`) beside the five + neon + lava moss.
        let is_moss = TILE_MOSS.has(support);
        if spiders {
            // `:38769-38785` — the spider stalactite, always two tiles tall.
            let frame = 108 + variation * 18;
            write_stalactite(world, x, y, frame, 0, (x, y - 1));
            write_stalactite(world, x, y + 1, frame, 18, (x, y - 1));
            return;
        }
        // The independent C# `if` arms (`:38786/:38815/:38844/:38854/
        // :38883/:38912`) — the granite 368 (`:38883`) and marble 367
        // (`:38912`) ceiling arms landed with the marble/granite decor
        // residual (W4-g40); a support kind matches at most one arm, so the
        // else-chain is equivalent.
        let frame = if matches!(support, TILE_SNOW | TILE_ICE | 163 | 164 | 200) {
            variation * 18
        } else if support == TILE_HIVE {
            // `:38844` — the hive stalactite is always the small one.
            write_stalactite(world, x, y, 162 + variation * 18, 72, (x, y - 1));
            return;
        } else if is_moss
            || matches!(support, TILE_STONE | TILE_PEARLSTONE | TILE_EBONSTONE | TILE_CRIMSTONE)
        {
            54 + variation * 18
        } else if matches!(support, 396 | 397) {
            378 + variation * 18
        } else if support == TILE_GRANITE {
            432 + variation * 18
        } else if support == TILE_MARBLE {
            486 + variation * 18
        } else {
            return;
        };
        if prefer_small {
            write_stalactite(world, x, y, frame, 72, (x, y - 1));
        } else {
            write_stalactite(world, x, y, frame, 0, (x, y - 1));
            write_stalactite(world, x, y + 1, frame, 18, (x, y - 1));
        }
        return;
    }
    // The rising branch (`:38507+`) — the stalactite on the floor.
    let rising = !spiders
        && solid_tile(world, x, y + 1, bubble_solid)
        && !world.tile(x, y).is_some_and(|t| t.active())
        && !world.tile(x, y - 1).is_some_and(|t| t.active());
    if rising {
        let support = world.tile(x, y + 1).map(|t| t.kind).unwrap_or(0);
        if support == TILE_HIVE {
            // `:38543-38552` — the rising hive arm is always the small one
            // (frameY 90, no tall variant) (W4-g41).
            write_stalactite(world, x, y, 162 + variation * 18, 90, (x, y + 1));
            return;
        }
        // `Main.tileMoss` (`Main.cs:7293-7333`) — the generated set carries
        // the rainbow moss 627 (`Main.cs:7317`) beside the five + neon + lava moss.
        let is_moss = TILE_MOSS.has(support);
        // The independent C# `if` arms (`:38514/:38553/:38582/:38611`) —
        // a support kind matches at most one, so the else-chain is
        // equivalent.
        let frame = if matches!(support, 396 | 397) {
            378 + variation * 18
        } else if support == TILE_GRANITE {
            432 + variation * 18
        } else if support == TILE_MARBLE {
            486 + variation * 18
        } else if is_moss || matches!(support, TILE_STONE | TILE_PEARLSTONE | TILE_EBONSTONE | TILE_CRIMSTONE) {
            54 + variation * 18
        } else {
            return;
        };
        if prefer_small {
            write_stalactite(world, x, y, frame, 90, (x, y + 1));
        } else {
            write_stalactite(world, x, y - 1, frame, 36, (x, y + 1));
            write_stalactite(world, x, y, frame, 54, (x, y + 1));
        }
    }
}

/// One stalactite cell: the C# writes `type`, `active(true)`, `ClearSlope()`
/// (slope 0 AND halfBrick off, `Tile.cs:130-134`), the frame pair, and
/// `CopyPaintAndCoating(other)` (`Tile.cs:867-872`: the support cell's block
/// paint, Glow coating and Echo bit) — see `WorldGen.cs:38772-38783` etc.
fn write_stalactite(
    world: &mut World,
    x: i32,
    y: i32,
    frame_x: i32,
    frame_y: i32,
    support: (i32, i32),
) {
    if !in_world(world, x, y, 1) {
        return;
    }
    let (paint, fullbright, invisible) = match world.tile(support.0, support.1) {
        Some(o) => (o.paint(), o.fullbright_block(), world.invisible_block(support.0, support.1)),
        None => (0, false, false),
    };
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = TILE_STALACTITE;
        t.flags |= FLAG_ACTIVE;
        // `ClearSlope()`: slope 0 and halfBrick off.
        t.flags &= !FLAG_HALF_BRICK;
        t.frame_x = frame_x as i16;
        t.frame_y = frame_y as i16;
        t.set_slope(0);
        t.set_paint(paint);
        if fullbright {
            t.flags |= crate::tile::FLAG_FULLBRIGHT;
        } else {
            t.flags &= !crate::tile::FLAG_FULLBRIGHT;
        }
    }
    world.set_invisible_block(x, y, invisible);
}

// --- the Stalac pass (W4-d106 R4) ---------------------------------------------

/// `WorldGen.oceanDepths` (`WorldGen.cs:10989-11000`) — the ±380 beach
/// margins above the ocean level. Shared with `cleanup::final_cleanup`
/// (W4-d106 R6's sand-fall gate).
pub(crate) fn ocean_depths(world: &World, x: i32, y: i32, ocean_level: f64) -> bool {
    if y as f64 > ocean_level {
        return false;
    }
    x < 380 || x > world.width - 380
}

/// The support-type test the Stalac slope-clear arms read (`WorldGen.cs:22273`
/// / `:22277`): stone 1 / snow 147 / ice 161 / ebonstone 25 / crimstone 203,
/// or any `tileStone` / `tileMoss` kind. Reads the tile TYPE regardless of
/// active state (the C# does).
fn speleothem_support(kind: u16) -> bool {
    matches!(kind, 1 | 147 | 161 | 25 | 203) || td::TILE_STONE.has(kind) || td::TILE_MOSS.has(kind)
}

/// `Stalac` (`GenPassNameID.SpeleothemsAndGemTrees`, `WorldGen.cs:22227-22313`)
/// — W4-d106 R4. The gem-tree scatter + the stalactite/stalagmite placement
/// over the underground, plus the surface snow/ice/evil speleothems. Runs on
/// one name-seeded [`UnifiedRandom`] (the gem-tree grower
/// `growth::try_growing_tree_by_type` and `PlaceTight` share vanilla's single
/// `genRand`). Draws, in C# order per (i, j): the gem-tree gate `Next(5)`
/// (short-circuited by the anniversary/drunk flags) then `Next(7)` on a pass;
/// the stalactite gate `Next(5)` (after the `oceanDepths`/active vetoes); the
/// surface arms' three `Next(5)` rolls.
pub(crate) fn pass_stalac(
    world: &mut World,
    rng: &mut crate::UnifiedRandom,
    world_surface: f64,
    rock_layer: f64,
    opts: &super::GenOptions,
) {
    let anniversary = opts.flags.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let drunk = opts.flags.contains(crate::seeds::SeedFlags::DRUNK);
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    let (width, height) = (world.width, world.height);
    let surface = world_surface as i32;
    // `:22231-22312` — i from 20 to maxTilesX-20.
    for i in 20..width - 20 {
        // `:22239-22283` — the underground band, j from worldSurface to
        // maxTilesY-20.
        for j in surface..height - 20 {
            // `:22241-22270` — the gem-tree arm: the anniversary/drunk flags
            // short-circuit the Next(5); the above cell must hold no liquid.
            let above_dry = world.tile(i, j - 1).is_some_and(|t| t.liquid == 0);
            if (anniversary || drunk || rng.next_max(5) == 0) && above_dry {
                let num2 = rng.next_max(7);
                // `:22243-22269` — the gem-tree kind table (583..589).
                let tree_tile_type: u16 = 583 + num2 as u16;
                crate::growth::try_growing_tree_by_type(world, tree_tile_type, i, j, rng);
            }
            // `:22271-22282` — the stalactite arm: not ocean depths, the cell
            // inactive, 1-in-5.
            let cell_inactive = world.tile(i, j).is_some_and(|t| !t.active());
            if !ocean_depths(world, i, j, ocean_level) && cell_inactive && rng.next_max(5) == 0 {
                // `:22273-22276` — flatten the support above when it is a
                // speleothem support and both cells are inactive.
                let above_kind = world.tile(i, j - 1).map_or(0, |t| t.kind);
                if speleothem_support(above_kind)
                    && world.tile(i, j).is_some_and(|t| !t.active())
                    && world.tile(i, j + 1).is_some_and(|t| !t.active())
                {
                    if let Some(t) = world.tile_mut(i, j - 1) {
                        t.set_slope(0);
                    }
                }
                // `:22277-22280` — the same for the support below.
                let below_kind = world.tile(i, j + 1).map_or(0, |t| t.kind);
                if speleothem_support(below_kind)
                    && world.tile(i, j).is_some_and(|t| !t.active())
                    && world.tile(i, j - 1).is_some_and(|t| !t.active())
                {
                    if let Some(t) = world.tile_mut(i, j + 1) {
                        t.set_slope(0);
                    }
                }
                // `:22281` — PlaceTight (the support check rides inside).
                place_tight(world, rng, i, j, false);
            }
        }
        // `:22284-22310` — the surface band, k from 5 to worldSurface.
        for k in 5..surface {
            // `:22286-22293` — the snow/ice ceiling arm.
            let above = world.tile(i, k - 1).copied().unwrap_or_default();
            if above.active() && matches!(above.kind, 147 | 161) && rng.next_max(5) == 0 {
                if world.tile(i, k).is_some_and(|t| !t.active())
                    && world.tile(i, k + 1).is_some_and(|t| !t.active())
                {
                    if let Some(t) = world.tile_mut(i, k - 1) {
                        t.set_slope(0);
                    }
                }
                place_tight(world, rng, i, k, false);
            }
            // `:22294-22301` — the ebonstone/crimstone ceiling arm.
            let above = world.tile(i, k - 1).copied().unwrap_or_default();
            if above.active() && matches!(above.kind, 25 | 203) && rng.next_max(5) == 0 {
                if world.tile(i, k).is_some_and(|t| !t.active())
                    && world.tile(i, k + 1).is_some_and(|t| !t.active())
                {
                    if let Some(t) = world.tile_mut(i, k - 1) {
                        t.set_slope(0);
                    }
                }
                place_tight(world, rng, i, k, false);
            }
            // `:22302-22309` — the ebonstone/crimstone floor arm.
            let below = world.tile(i, k + 1).copied().unwrap_or_default();
            if below.active() && matches!(below.kind, 25 | 203) && rng.next_max(5) == 0 {
                if world.tile(i, k).is_some_and(|t| !t.active())
                    && world.tile(i, k - 1).is_some_and(|t| !t.active())
                {
                    if let Some(t) = world.tile_mut(i, k + 1) {
                        t.set_slope(0);
                    }
                }
                place_tight(world, rng, i, k, false);
            }
        }
    }
}

/// `WorldGen.PlacePot` (`WorldGen.cs:54608-54657`) — the 2x2 seat validation
/// plus the style frame pair. Shared with the pyramid chamber's pot row
/// (W4-c33).
pub(crate) fn place_pot(world: &mut World, rng: &mut Rng, x: i32, y: i32, style: i32) -> bool {
    place_pot_bubble(world, rng, x, y, style, true)
}

/// [`place_pot`] with the `Main.tileSolid[379]` window explicit: `false` from
/// `Spread.Spider` (`:3668`, inside the Spider Caves window `:17473`), `true`
/// from the Stalac/pyramid callers.
fn place_pot_bubble(
    world: &mut World,
    rng: &mut Rng,
    x: i32,
    y: i32,
    style: i32,
    bubble_solid: bool,
) -> bool {
    // `:54611-54614` — the remix centre veto (W4-g41 FINAL): the 0.48-0.52
    // x band below `maxTilesY - 220` refuses the pot. The C# sets
    // `flag = false` and keeps scanning, but a false flag returns before
    // the `Next(3)` variant draw — the early return is write- AND
    // draw-identical (the seat loop allocates null tiles only, a no-op on
    // the port's dense world).
    if world.seeds.contains(crate::seeds::SeedFlags::REMIX)
        && (x as f64) > world.width as f64 * 0.48
        && (x as f64) < world.width as f64 * 0.52
        && y > world.height - 220
    {
        return false;
    }
    let mut ok = true;
    for i in x..x + 2 {
        for j in (y - 1)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                ok = false;
            }
        }
        // `:54632` — the C# reads `nactive()` (active AND NOT the
        // actuated-inactive bit) on the seat row, not the bare active bit,
        // and `Main.tileSolid[type]` is the LIVE table (`A06-0015`): the
        // live-false kinds (162/232/481-483/484/659/56/...) refuse the seat
        // before the `Next(3)` variant draw; 379 rides `bubble_solid`.
        let seat_solid = match world.tile(i, y + 1) {
            Some(t) => {
                t.active()
                    && (t.flags & crate::tile::FLAG_INACTIVE) == 0
                    && !t.half_brick()
                    && t.slope() == 0
                    && tile_kind_solid(world, t.kind, bubble_solid)
            }
            None => false,
        };
        if !seat_solid {
            ok = false;
        }
    }
    if !ok {
        return false;
    }
    let variant = rng.range(0, 3) * 36;
    for k in 0..2 {
        for l in -1..1 {
            let (px, py) = (x + k, y + l);
            if let Some(t) = world.tile_mut(px, py) {
                t.kind = TILE_POT;
                t.flags |= FLAG_ACTIVE;
                t.frame_x = (k * 18 + variant) as i16;
                t.frame_y = ((l + 1) * 18 + style * 36) as i16;
                // `:54650` — `halfBrick(halfBrick: false)` (W4-g41).
                t.flags &= !FLAG_HALF_BRICK;
            }
        }
    }
    true
}

/// `WorldGen.PlaceSmallPile` (`WorldGen.cs:47275-47333`). Shared with the
/// pyramid chamber's pile scatter (W4-c33).
pub(crate) fn place_small_pile(
    world: &mut World,
    x: i32,
    y: i32,
    pile_style: i32,
    pile_size: i32,
) -> bool {
    place_small_pile_bubble(world, x, y, pile_style, pile_size, true)
}

/// [`place_small_pile`] with the `Main.tileSolid[379]` window explicit: `false`
/// from `Spread.Spider` (`:3684`, `:3688`, inside the Spider Caves window
/// `:17473`), `true` from the other callers.
pub(crate) fn place_small_pile_bubble(
    world: &mut World,
    x: i32,
    y: i32,
    pile_style: i32,
    pile_size: i32,
    bubble_solid: bool,
) -> bool {
    let frame_y = (pile_size * 18) as i16;
    let frame_x = (pile_style * 18) as i16;
    // `Tile.anyLava` (`Tile.cs:410-415`) — a positive amount AND the lava
    // kind (W4-g41: the old read tested the kind alone).
    if world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava)
    {
        return false;
    }
    if pile_size == 1 {
        let frame_x = (pile_style * 36) as i16;
        let seat = solid_tile2(world, x, y + 1, bubble_solid)
            && solid_tile2(world, x + 1, y + 1, bubble_solid)
            && !world.tile(x, y).is_some_and(|t| t.active())
            && !world.tile(x + 1, y).is_some_and(|t| t.active());
        if !seat {
            return false;
        }
        // `:47307-47310` — the type-185 boulder-seat veto (W4-g41): a
        // boulder under either seat cell refuses the pile.
        if invalid_tile_for_piles_or_speleothems(world, x, y + 1)
            || invalid_tile_for_piles_or_speleothems(world, x + 1, y + 1)
        {
            return false;
        }
        for (i, fx) in [(x, frame_x), (x + 1, frame_x + 18)] {
            if let Some(t) = world.tile_mut(i, y) {
                t.kind = TILE_SMALL_PILES;
                t.flags |= FLAG_ACTIVE;
                t.frame_x = fx;
                t.frame_y = frame_y;
            }
        }
        true
    } else if solid_tile2(world, x, y + 1, bubble_solid)
        && !world.tile(x, y).is_some_and(|t| t.active())
    {
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = TILE_SMALL_PILES;
            t.flags |= FLAG_ACTIVE;
            t.frame_x = frame_x;
            t.frame_y = frame_y;
        }
        true
    } else {
        false
    }
}

/// `WorldGen.Place3x2` (`WorldGen.cs:52604-52735`) for the 186/187 large
/// piles: the 5-tile bounds guard, the active-body clear scan, the per-column
/// `InvalidTileForPilesOrSpeleothems` boulder veto and `SolidTile2` floor,
/// then the row-major six-cell write (`frameX = 54*style + dx*18`,
/// `frameY = dy*18`). `PlaceTile(187)` routes here (`:60585-60600`).
fn place_large_pile_3x2(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    bubble_solid: bool,
) -> bool {
    // `:52606` — `x < 5 || x > Main.maxTilesX - 5 || y < 5 || y > Main.maxTilesY - 5`
    // is the C# guard; the bound is INCLUSIVE at `maxTiles - 5`.
    if x < 5 || y < 5 || x > world.width - 5 || y > world.height - 5 {
        return false;
    }
    let mut ok = true;
    for i in (x - 1)..(x + 2) {
        for j in (y - 1)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                ok = false;
            }
        }
        // `:52648` — the 186/187 boulder seat veto.
        if invalid_tile_for_piles_or_speleothems(world, i, y + 1) {
            ok = false;
        }
        // `:52656` — the coordinate SolidTile2 overload.
        if !solid_tile2(world, i, y + 1, bubble_solid) {
            ok = false;
        }
    }
    if !ok {
        return false;
    }
    let frame = (54 * style) as i16;
    // `:52709-52732`, C# row-major order (top row first).
    for (dx, dy) in [(0i32, 0i32), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)] {
        if let Some(t) = world.tile_mut(x - 1 + dx, y - 1 + dy) {
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
            t.frame_x = frame + (dx * 18) as i16;
            t.frame_y = (dy * 18) as i16;
        }
    }
    true
}

/// A `PlaceTile(x, y, kind, mute: true, forced: false, style)`-shaped write:
/// the port's single-tile idiom with the object style in `frame_x`.
fn place_framed(world: &mut World, x: i32, y: i32, kind: u16, frame_x: i32) -> bool {
    if !in_world(world, x, y, 1) {
        return false;
    }
    // `:60051-60069` - the C# `PlaceTile` liquid gate: a wet cell refuses the
    // type outright. On the `ILied` webs arm the liquid is kept (converted to
    // honey, `:20024-20027`) instead of cleared, so the cobweb write at
    // `:20218` is refused; the port used to place it anyway.
    if world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && LIQUID_REFUSED_TILES.contains(&kind))
    {
        return false;
    }
    if world.tile(x, y).is_some_and(|t| t.active()) {
        return false;
    }
    // `:60070-60073` — `PlaceTile`'s head clears the inactive cell before the
    // type arm (`Clear(Tile | TilePaint | Slope)`, `Tile.cs:744-777`).
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = 0;
        t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.set_slope(0);
    }
    world.set_invisible_block(x, y, false);
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        t.frame_x = frame_x as i16;
        t.frame_y = 0;
    }
    true
}

/// `WorldGen.ValidAnchorForMultiDirectionalTile` (`WorldGen.cs:60894-60910`):
/// the four-direction anchor predicate — a non-boulder, non-door tile whose
/// OPPOSITE face is solid under the slope-allowing reading (direction 0 =
/// the tile ABOVE, its bottom face via `SolidTileAllowTopSlope`; 1 = below,
/// `SolidTileAllowBottomSlope`; 2 = left, `SolidTileAllowLeftSlope`; 3 =
/// right, `SolidTileAllowRightSlope`). The C#'s chained `&&` of negated
/// disjunctions reduces to exactly that per-direction test.
fn valid_anchor_for_multi_directional_tile(world: &World, x: i32, y: i32, direction: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if crate::tiledata::SET_BOULDERS.has(t.kind) || t.kind == 10 {
        return false;
    }
    match direction {
        0 => crate::edit::solid_tile_allow_top_slope(world, x, y),
        1 => crate::edit::solid_tile_allow_bottom_slope(world, x, y),
        2 => crate::edit::solid_tile_allow_left_slope(world, x, y),
        3 => crate::edit::solid_tile_allow_right_slope(world, x, y),
        _ => false,
    }
}

/// `WorldGen.CheckAndAdjustMultiDirectionalTile` (`WorldGen.cs:60911-60964`):
/// the four anchor captures (above → `num2`, below → `num`, left → `num3`,
/// right → `num4`), then the priority pick below(0) → left(2) → right(3) →
/// above(1), each requiring the captured kind to be solid and NOT solid-top.
/// Returns the frame direction, or `None` when no anchor qualifies.
fn check_and_adjust_multi_directional_tile(world: &World, x: i32, y: i32) -> Option<i32> {
    if !in_world(world, x, y, 2) {
        return None;
    }
    let mut below: i32 = -1;
    let mut above: i32 = -1;
    let mut left: i32 = -1;
    let mut right: i32 = -1;
    if valid_anchor_for_multi_directional_tile(world, x, y - 1, 0) {
        above = world.tile(x, y - 1).map(|t| t.kind as i32).unwrap_or(-1);
    }
    if valid_anchor_for_multi_directional_tile(world, x, y + 1, 1) {
        below = world.tile(x, y + 1).map(|t| t.kind as i32).unwrap_or(-1);
    }
    if valid_anchor_for_multi_directional_tile(world, x - 1, y, 2) {
        left = world.tile(x - 1, y).map(|t| t.kind as i32).unwrap_or(-1);
    }
    if valid_anchor_for_multi_directional_tile(world, x + 1, y, 3) {
        right = world.tile(x + 1, y).map(|t| t.kind as i32).unwrap_or(-1);
    }
    let solid_not_top = |kind: i32| {
        kind >= 0
            && TILE_SOLID.has(kind as u16)
            && !TILE_SOLID_TOP.has(kind as u16)
    };
    if solid_not_top(below) {
        return Some(0);
    }
    if solid_not_top(left) {
        return Some(2);
    }
    if solid_not_top(right) {
        return Some(3);
    }
    if solid_not_top(above) {
        return Some(1);
    }
    None
}

/// `WorldGen.PlaceTile`'s 178 arm (`WorldGen.cs:60288-60299`): the
/// multi-directional anchor gate, then `frameX = style * 18`,
/// `frameY = genRand.Next(3) * 18` — the frame-row draw fires ONLY when an
/// anchor qualified (the port's former `place_framed` write carried neither
/// the gate nor the draw). `PlaceTile` then calls `SquareTileFrame(i, j)`
/// (`:60297`, `resetFrame: true`): the 3×3 `TileFrame` walk on the pass rng,
/// where the centre 178 re-bands `frameY` by the anchor direction
/// (0/54/108/162 + the second `Next(3)*18`, `TileFrame` case 178
/// `:86614-86658`); a neighbour visit keeps `frameY % 54` and draws nothing.
fn place_exposed_gem(world: &mut World, rng: &mut Rng, x: i32, y: i32, style: i32) -> bool {
    if !in_world(world, x, y, 1) {
        return false;
    }
    if world.tile(x, y).is_some_and(|t| t.active()) {
        return false;
    }
    // `:60070-60073` — `PlaceTile`'s head clears the inactive cell before the
    // type arm (`Clear(Tile | TilePaint | Slope)`, `Tile.cs:744-777`).
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = 0;
        t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.set_slope(0);
    }
    world.set_invisible_block(x, y, false);
    if check_and_adjust_multi_directional_tile(world, x, y).is_none() {
        return false;
    }
    let row = rng.range(0, 3) * 18;
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = TILE_EXPOSED_GEMS;
        t.flags |= FLAG_ACTIVE;
        t.frame_x = (style * 18) as i16;
        t.frame_y = row as i16;
    }
    crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
    true
}

/// `Spread.Spider`'s `AddBuriedChest(item.X, item.Y, 939,
/// notNearOtherChests: true, 15, trySlope: false, 0)` call
/// (`WorldGen.cs:3664`) through the shared `AddBuriedChest` core
/// (`buried_chest::add_buried_chest`, `WorldGen.cs:36293-37984`; A06-0061 /
/// A06-0062 / A06-0063). The core owns the down-scan to the first solid floor,
/// the anyShimmer / larva-231 / remix-band / ±2 boulder-altar early returns
/// (they abort before the errorWorld shuffle draws any RNG), the shuffle and
/// its post-shuffle style arms (style 12 living-wood reset `:36550-36566`,
/// the getGood overrides, the 939 override, the noTraps gold→mahogany 467
/// swap `:36617-36621`) and `PlaceChest(i - 1, num7 - 1, type, true, num9)`
/// (`:36622`) with the `Chest.NearOtherChests` gate (`:58411`). The stock
/// event carries the argument `chestStyle 15` separately from the resolved
/// `num9` (`p.style`) and the core-resolved main/flags.
fn place_spider_chest(
    world: &mut World,
    rng: &mut Rng,
    x: i32,
    y: i32,
    stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) {
    use crate::seeds::{MicroSeedFlags, SeedFlags};
    let flags = super::buried_chest::ChestSeedFlags {
        remix: world.seeds.contains(SeedFlags::REMIX),
        get_good: world.seeds.contains(SeedFlags::FOR_THE_WORTHY),
        drunk: world.seeds.contains(SeedFlags::DRUNK),
        anniversary: world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY),
        not_the_bees: world.seeds.contains(SeedFlags::NOT_THE_BEES),
        dont_starve: world.seeds.contains(SeedFlags::DONT_STARVE),
        no_traps: world.seeds.contains(SeedFlags::NO_TRAPS),
        error_world: world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD),
        crimson: world.crimson,
        crimson_left: world.crimson_left,
        dual_dungeons: world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS),
    };
    // The hell arm (`:36531`: `chestStyle == 4 || (num7 > maxTilesY - 205 &&
    // num10 == 0)`) is unreachable for this call (`chestStyle 15`,
    // `num10 = 939 > 0`), so `GenVars.hellChest` never advances; the desert
    // arm's hive bounds are likewise unreachable (`num10 = 939 != 0`).
    let mut hell_chest = 0usize;
    let Some(p) = super::buried_chest::add_buried_chest(
        world,
        x,
        y,
        939,
        true,
        15,
        false,
        0,
        world.world_surface,
        world.rock_layer,
        flags,
        world.height,
        0,
        &mut hell_chest,
        &super::HELL_CHEST_ITEMS_CLASSIC,
        rng,
    ) else {
        return;
    };
    super::chest_stock::stock_placed_chest_resolved(
        world,
        stock,
        rng,
        p.x,
        p.y,
        15,
        p.style,
        p.kind,
        p.main_item,
        true,
        Some(p.plain_wood),
        p.flag12,
        p.flag2,
    );
}

/// `Spread.Spider` (`WorldGen.cs:3609-3716`) — the BFS paints wall 62 over the
/// region and decorates the open cells: the buried chest (1/15 of the floored
/// cells), the pot, the stalactite on a ceiling, the large piles and the
/// small piles on a floor.
fn spread_spider(
    world: &mut World,
    rng: &mut Rng,
    x: i32,
    y: i32,
    hell_top: f64,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let hell_top = hell_top as f64;
    let world_surface = world.world_surface;
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut next: Vec<(i32, i32)> = vec![(x, y)];
    while !next.is_empty() {
        let cur = std::mem::take(&mut next);
        for item in cur {
            if !in_world(world, item.0, item.1, 1) {
                continue;
            }
            if item.1 as f64 >= hell_top - rng.range(0, 5) as f64 {
                continue;
            }
            if (item.1 as f64) < world_surface + rng.range(0, 5) as f64 {
                continue;
            }
            // `hashSet.Add(item)` (`:3643`) — the return is IGNORED; a cell
            // two open neighbours enqueue in one wave is processed on every
            // visit (the C# `list` re-reads it). The old `continue` dropped
            // the revisit's decor draws (chest/pot/egg-sac/pile rolls).
            seen.insert(item);
            if solid_tile(world, item.0, item.1, false) || has_real_wall(world, item.0, item.1) {
                let active = world.tile(item.0, item.1).is_some_and(|t| t.active());
                let wall = world.tile(item.0, item.1).map(|t| t.wall).unwrap_or(1);
                // `:3648-3651` — C# paints `tile.wall == 0`; the port maps that
                // to literal 0 plus the pre-laid [`BASELINE_WALLS`].
                if active && (wall == 0 || BASELINE_WALLS.contains(&wall)) {
                    if let Some(t) = world.tile_mut(item.0, item.1) {
                        t.wall = WALL_SPIDER;
                    }
                }
                continue;
            }
            if let Some(t) = world.tile_mut(item.0, item.1) {
                t.wall = WALL_SPIDER;
            }
            // `:3654-3655`: `tile.wall = wall; SquareWallFrame(item.X, item.Y);`
            // — `Framing.WallFrame` has no generatingWorld guard, so its centre
            // reset roll rides the pass stream (A06-0016). The solid/has-wall
            // arm above (`:3648-3652`) never frames.
            let _ = crate::framing::reframe_walls_area_with_rng(
                world,
                item.0,
                item.1,
                1,
                true,
                &mut rng.0,
            );
            let active = world.tile(item.0, item.1).is_some_and(|t| t.active());
            if !active {
                if let Some(t) = world.tile_mut(item.0, item.1) {
                    t.liquid = 0;
                    t.clear_liquid_kind();
                }
                // The floor decor: the chest at 1/15, otherwise a pot.
                let floored = solid_tile(world, item.0, item.1 + 1, false);
                if floored && rng.range(0, 3) == 0 {
                    if rng.range(0, 15) == 0 {
                        // `AddBuriedChest(item.X, item.Y, 939,
                        // notNearOtherChests: true, 15, trySlope: false, 0)`
                        // (`WorldGen.cs:3664`) through the shared core.
                        place_spider_chest(world, rng, item.0, item.1, stock.as_deref_mut());
                    } else {
                        let style = rng.range(19, 21);
                        place_pot_bubble(world, rng, item.0, item.1, style, false);
                    }
                }
                let active = world.tile(item.0, item.1).is_some_and(|t| t.active());
                if !active {
                    if solid_tile(world, item.0, item.1 - 1, false) && rng.range(0, 3) == 0 {
                        place_tight(world, rng, item.0, item.1, true);
                    } else if solid_tile(world, item.0, item.1 + 1, false) {
                        let style = 9 + rng.range(0, 5);
                        // `WorldGen.PlaceTile(..., 187, ...)` (`:60070-60073`):
                        // an inactive target cell is cleared (`Tile | TilePaint |
                        // Slope`) BEFORE the case-187 `Place3x2` arm; the 6-cell
                        // write below only overwrites kind/frames/active, so a
                        // residual slope / half-brick / paint / glow-coating on
                        // the anchor cell would otherwise survive.
                        if let Some(t) = world.tile_mut(item.0, item.1) {
                            if !t.active() {
                                t.set_slope(0);
                                t.set_paint(0);
                                t.flags &= !(FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
                            }
                        }
                        place_large_pile_3x2(world, item.0, item.1, TILE_LARGE_PILES, style, false);
                        if rng.range(0, 3) == 0 {
                            let active = world.tile(item.0, item.1).is_some_and(|t| t.active());
                            if !active {
                                place_small_pile_bubble(
                                    world,
                                    item.0,
                                    item.1,
                                    34 + rng.range(0, 4),
                                    1,
                                    false,
                                );
                            }
                            let active = world.tile(item.0, item.1).is_some_and(|t| t.active());
                            if !active {
                                place_small_pile_bubble(
                                    world,
                                    item.0,
                                    item.1,
                                    48 + rng.range(0, 6),
                                    0,
                                    false,
                                );
                            }
                        }
                    }
                }
            }
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let cand = (item.0 + dx, item.1 + dy);
                if !seen.contains(&cand) {
                    next.push(cand);
                }
            }
        }
    }
}

// --- the moss ----------------------------------------------------------------

/// `WorldGen.randMoss` (`WorldGen.cs:9716-9733`) — the neon pick and the three
/// distinct region moss indices.
fn rand_moss(rng: &mut Rng) -> ([usize; 3], usize) {
    let neon = rng.range(0, 4) as usize;
    let mut moss_type = [0usize; 3];
    moss_type[0] = rng.range(0, 5) as usize;
    moss_type[1] = rng.range(0, 5) as usize;
    while moss_type[1] == moss_type[0] {
        moss_type[1] = rng.range(0, 5) as usize;
    }
    moss_type[2] = rng.range(0, 5) as usize;
    while moss_type[2] == moss_type[0] || moss_type[2] == moss_type[1] {
        moss_type[2] = rng.range(0, 5) as usize;
    }
    (moss_type, neon)
}

/// `WorldGen.setMoss` (`WorldGen.cs:9852-9858`) — the x-banded moss pair the
/// C# parks in `GenVars` (`mossWall`/`mossTile`).
fn set_moss(world: &World, x: i32, moss_type: &[usize; 3]) -> (u16, u16) {
    let region = if (x as f64) < world.width as f64 * 0.334 {
        0
    } else if (x as f64) < world.width as f64 * 0.667 {
        1
    } else {
        2
    };
    let kind = moss_type[region];
    ((WALL_MOSS_BASE + kind as u16), MOSS_TILES[kind])
}

/// `Spread.Moss` (`WorldGen.cs:3453-3519`) — the BFS paints the cave moss wall
/// over the region and converts the stone it can see to the moss tile.
fn spread_moss(world: &mut World, x: i32, y: i32, moss_wall: u16, moss_tile: u16) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut next: Vec<(i32, i32)> = vec![(x, y)];
    while !next.is_empty() {
        let cur = std::mem::take(&mut next);
        for item in cur {
            if !in_world(world, item.0, item.1, 1) {
                continue;
            }
            // `hashSet.Add(item)` (`:3478`) — the return is IGNORED; a cell
            // re-enqueued by two neighbours in one wave is processed on every
            // visit (the C# `list` re-reads it). The writes are idempotent and
            // there is no RNG, so the final tiles are the same; matches
            // `spread_spider`/`spread_gem`.
            seen.insert(item);
            if solid_tile(world, item.0, item.1, false) || has_real_wall(world, item.0, item.1) {
                if let Some(t) = world.tile_mut(item.0, item.1) {
                    if t.active() {
                        // `:3485-3488` — C# paints `tile.wall == 0`; the port
                        // maps that to literal 0 plus [`BASELINE_WALLS`].
                        if t.wall == 0 || BASELINE_WALLS.contains(&t.wall) {
                            t.wall = moss_wall;
                        }
                        if t.kind == TILE_STONE {
                            t.kind = moss_tile;
                        }
                    }
                }
                continue;
            }
            if let Some(t) = world.tile_mut(item.0, item.1) {
                t.wall = moss_wall;
            }
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let cand = (item.0 + dx, item.1 + dy);
                if !seen.contains(&cand) {
                    next.push(cand);
                }
            }
        }
    }
}

/// The neon-moss blob scale — `WorldGen.cs:9774-9780`'s
/// `num3 = maxTilesX / 4200.0` with the for-the-worthy `*= 1.5`. Both the
/// ellipse radius (`num`, `:9779`) and the step count (`num2`, `:9780`) ride
/// it, so the for-the-worthy blob is wider and longer. Factored out of the
/// walker so the multiplier is testable.
fn neon_moss_scale(world: &World) -> f64 {
    let mut scale = world.width as f64 / 4200.0;
    if world
        .seeds
        .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        scale *= 1.5;
    }
    scale
}

/// `WorldGen.neonMossBiome` (`WorldGen.cs:9783-9876`) — the downward ellipse
/// walk painting the neon moss over the stone it crosses.
///
/// W4-c29 classic-path fidelity fixes over the M5-STRUCT-5 draft:
/// - the rock-line clamp rides `num6` (the ellipse's TOP edge, `:9816-9823`),
///   not the bottom edge — the draft clamped `ymax`, inverting the gate;
/// - the clamp SETS the drift to ±5.0 (`:9848`, `:9856`), the draft nudged
///   ±2.0 — a different walker trajectory after the first clamped step;
/// - the step budget `num2` stays a scaled double (`:9800-9807` — the
///   `while (num2 > 0.0)` runs `ceil` iterations on a sub-4200 world), the
///   draft truncated it before the loop;
/// - the paint loops are EXCLUSIVE on the high edges (`k < num5`, `l < num7`,
///   `:9860-9862`), the draft painted the inclusive rim row/column.
/// - the top-edge clamp (`:9805-9823`) rides the world surface on a remix
///   world and the rock line otherwise.
#[allow(clippy::too_many_arguments)]
fn neon_moss_biome(
    world: &mut World,
    rng: &mut Rng,
    i: i32,
    j: i32,
    max_y: i32,
    neon_moss_type: u16,
) {
    let mut pos = (i as f64, j as f64);
    let mut vel = (rng.next_f64() * 4.0 - 2.0, rng.next_f64() * 4.0 - 2.0);
    if vel.0 == 0.0 {
        vel.0 = 1.0;
    }
    while (vel.0 * vel.0 + vel.1 * vel.1).sqrt() < 4.0 {
        vel = (vel.0 * 1.5, vel.1 * 1.5);
    }
    let mut radius = rng.range(60, 80) as f64;
    let mut steps = rng.range(30, 40) as f64;
    // `double num3 = maxTilesX / 4200.0; if (WorldGen.getGoodWorldGen) num3 *=
    // 1.5;` (`:9774-9780`) — the for-the-worthy neon moss blob is 1.5x wider
    // and takes 1.5x as many steps (`num`/`num2` are both scaled by `num3`).
    let scale = neon_moss_scale(world);
    radius *= scale;
    steps *= scale;
    let rock_layer = world.rock_layer;
    // `:9805-9815` — the top-edge clamp rides the world surface on remix and
    // the rock line otherwise.
    let top_clamp = if world
        .seeds
        .contains(crate::seeds::SeedFlags::REMIX)
    {
        world.world_surface
    } else {
        rock_layer
    };
    while steps > 0.0 {
        radius *= 0.98;
        steps -= 1.0;
        let (x0, y0) = (pos.0 - radius, pos.1 - radius);
        let (x1, y1) = (pos.0 + radius, pos.1 + radius);
        let xmin = (x0 as i32).max(1);
        let xmax = (x1 as i32).min(world.width - 1);
        let mut ymin = (y0 as i32).max(1);
        let ymax = (y1 as i32).min(world.height - 1);
        // `:9816-9823` / `:9805-9815` - the TOP edge is forced under the clamp
        // line (surface on remix, rock line otherwise) and the drift SET to 5.0.
        if (ymin as f64) < top_clamp {
            ymin = top_clamp as i32;
            if vel.1 < 5.0 {
                vel.1 = 5.0;
            }
        }
        // `if (num7 > maxY)` (`:9851-9858`) — the BOTTOM edge caps at maxY
        // and the drift is SET to -5.0.
        let mut ymax = ymax;
        if ymax > max_y {
            ymax = max_y;
            if vel.1 > -5.0 {
                vel.1 = -5.0;
            }
        }
        let r = radius * (1.0 + rng.next_f64() * 0.4 - 0.2);
        for k in xmin..xmax {
            for l in ymin..ymax {
                if ((k as f64 - pos.0).hypot(l as f64 - pos.1)) < r * 0.8
                    && world.tile(k, l).is_some_and(|t| t.active() && t.kind == TILE_STONE)
                    && (world.tile(k - 1, l).is_none_or(|t| !t.active())
                        || world.tile(k + 1, l).is_none_or(|t| !t.active())
                        || world.tile(k, l - 1).is_none_or(|t| !t.active())
                        || world.tile(k, l + 1).is_none_or(|t| !t.active()))
                {
                    // `:9866` — the seed is the tile to the LEFT of the
                    // qualifying tile.
                    spread_grass_rng(world, k - 1, l, TILE_STONE, neon_moss_type, &mut rng.0);
                }
            }
        }
        pos = (pos.0 + vel.0, pos.1 + vel.1);
        vel = (vel.0 + rng.next_f64() * 4.0 - 2.0, vel.1 + rng.next_f64() * 4.0 - 2.0);
        vel = (
            vel.0.clamp(-10.0, 10.0),
            vel.1.clamp(-10.0, 10.0),
        );
    }
}

// --- the pass drivers --------------------------------------------------------

/// The spider-cave attempt/retry ledger — `WorldGen.cs:17476-17494`:
/// `num = maxTilesX / 2` (the retry cap), `num2 = maxTilesX * 0.005` (the
/// attempt count), `num3 = 500` / `num4 = 3500` (the acceptance band), then
/// the if/else-if chain:
/// - not-the-bees + for-the-worthy (`:17480-17486`): `num = (int)((float)num *
///   1.25f)`, `num2 *= 2`, `num3 = 1000`, `num4 = 5000`;
/// - else round-landmasses (`:17487-17490`): `num /= 2`;
/// - else for-the-worthy (`:17491-17494`): `num2 *= 3`.
///
/// Returns `(retries, attempts, min_count, max_count)`. Factored out of the
/// pass so the chain is testable. A classic world reads no flag and keeps
/// `maxTilesX / 2` / `maxTilesX * 0.005` / 500 / 3500.
fn spider_chain(world: &World) -> (i32, i32, i32, i32) {
    let mut retries = world.width / 2;
    let mut attempts = (world.width as f64 * 0.005) as i32;
    let mut min_count = 500;
    let mut max_count = 3500;
    if world.seeds.not_the_bees_and_for_the_worthy_no_celebration() {
        // `(int)((float)num * 1.25f)` — the C# scales the f32 value.
        retries = (retries as f32 * 1.25) as i32;
        min_count = 1000;
        attempts *= 2;
        max_count = 5000;
    } else if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ROUND_LANDMASSES)
    {
        retries /= 2;
    } else if world
        .seeds
        .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        attempts *= 3;
    }
    (retries, attempts, min_count, max_count)
}

/// The neon-moss anchor `num4` (`WorldGen.cs:17612-17637`): the C# chain is
/// `remix → tenthAnniversary → getGoodWorldGen → else if !drunkWorldGen`.
/// - remix: `Next(100, w-100)` then overwritten with `Next(0.3w, 0.7w)`
///   (`:17612-17616`, two draws);
/// - tenthAnniversary: `if (Next(2) == 0) randMoss(justNeon: true)`
///   (`:17617-17623`) — one `Next(2)` and, half the time, the `Next(4)`
///   neon-list draw; that draw overwrites the live `neonMossType` (`:9718`),
///   so the caller adopts it;
/// - for-the-worthy: re-roll until outside 0.42-0.48 (`:17624-17630`);
/// - **classic (`!drunk`)**: re-roll until outside 0.38-0.62
///   (`:17631-17637`) — the centre-band avoidance the old port skipped;
/// - drunk: no re-roll (the port's one draw).
fn neon_moss_x(rng: &mut Rng, width: i32, flags: crate::seeds::SeedFlags) -> i32 {
    neon_moss_anchor(rng, width, flags).0
}

/// [`neon_moss_x`] plus the neon index drawn by the tenth-anniversary arm's
/// `randMoss(justNeon: true)` (`WorldGen.cs:17617-17623,9716-9733`), if any.
fn neon_moss_anchor(
    rng: &mut Rng,
    width: i32,
    flags: crate::seeds::SeedFlags,
) -> (i32, Option<usize>) {
    let mut x = rng.range(100, width - 100);
    let mut drawn_neon = None;
    if flags.contains(crate::seeds::SeedFlags::REMIX) {
        // `:17612-17616` — the classic draw above, then the remix overwrite
        // in the central 0.3w..0.7w band (two draws, like the C#).
        x = rng.range(
            (width as f64 * 0.3) as i32,
            (width as f64 * 0.7) as i32,
        );
    } else if flags.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY) {
        // `:17617-17623` — `Next(2)`; on 0 an extra `randMoss(justNeon)`.
        if rng.range(0, 2) == 0 {
            drawn_neon = Some(rng.range(0, 4) as usize);
        }
    } else if flags.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY) {
        while (x as f64) > width as f64 * 0.42 && (x as f64) < width as f64 * 0.48 {
            x = rng.range(100, width - 100);
        }
    } else if !flags.contains(crate::seeds::SeedFlags::DRUNK) {
        // `:17631-17637`: the classic world avoids the central 0.38-0.62.
        while (x as f64) > width as f64 * 0.38 && (x as f64) < width as f64 * 0.62 {
            x = rng.range(100, width - 100);
        }
    }
    (x, drawn_neon)
}

/// `Spider Caves` (`WorldGen.cs:17469-17541`).
pub(crate) fn pass_spider_caves(
    world: &mut World,
    rng: &mut Rng,
    rock_layer: f64,
    world_surface: f64,
    hell_top: f64,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> u32 {
    // `WorldGen.cs:17471`: `if (!Skyblock.denyAllGeneration &&
    // !SecretSeed.Variations.noSpiders)`. `noSpiders` is
    // `noSpiderCaves.Enabled && !manySpiderCaves.Enabled` (`:305-315`), so a
    // lone `noSpiderCaves` skips the pass, while `MANY_SPIDER_CAVES` (alone or
    // paired) keeps it and fires the "I lied" sweep below (`:17536-17539`).
    // A classic world reads no micro flag and runs exactly as before.
    if world.micro_seeds.no_spiders() {
        return 0;
    }
    // Sub-vanilla valve: the deep bands (`(surface+rock)/2` and
    // `rockLayer + 30` up to `maxTilesY - 230`) collapse on a short world —
    // the C# `Next` throws there. Skip the whole pass before any draw.
    if world.height - 230 <= rock_layer as i32 + 30 {
        return 0;
    }
    let mut placed = 0u32;
    // `:17475` — `maxTileCount = 3500`: the `countTiles` bail, distinct from
    // the `num4` acceptance cap the chain below returns.
    let max_tile_count = 3500;
    let (retries, attempts, min_count, max_count) = spider_chain(world);
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    // `WorldGen.cs:17495-17498` — `if (notTheBees) Main.tileSolid[225] = true;`
    // (Hive 225 is otherwise non-solid from the UndergroundHouses tail,
    // `:17236`, and stays so through Spider/Gem/Moss).
    let not_the_bees = world
        .seeds
        .contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    if not_the_bees {
        world.tile_solid_225 = true;
    }
    for _ in 0..attempts {
        let mut tries = 0i32;
        let mut x = rng.range(200, world.width - 200);
        // `WorldGen.cs:17504-17509` — the C# ALWAYS draws the deep y
        // (`(worldSurface + rockLayer) / 2 .. maxTilesY - 230`) and only then
        // overwrites it under remix. The port's former `if remix { .. } else {
        // .. }` consumed a single draw, so a remix world's stream diverged
        // from the C# (1 draw instead of 2); `Spread`/GemCaves keeps the
        // unconditional-then-overwrite shape (`:3598-3601`).
        let mut y = rng.range(
            ((world_surface + rock_layer) / 2.0) as i32,
            world.height - 230,
        );
        if remix {
            // `:17506-17509` — the remix overwrite rides the surface→rock band.
            y = rng.range(world_surface as i32, rock_layer as i32);
        }
        let mut c = count_tiles(world, x, y, true, max_tile_count, false);
        while (c.tiles >= max_count || c.tiles < min_count) && tries < retries {
            tries += 1;
            x = rng.range(200, world.width - 200);
            // `:17514-17519` — same shape on the retry: the deep band draw is
            // unconditional, the remix overwrite follows it.
            y = rng.range(rock_layer as i32 + 30, world.height - 230);
            if remix {
                y = rng.range(world_surface as i32, rock_layer as i32);
            }
            c = count_tiles(world, x, y, true, max_tile_count, false);
            // `:17521-17524` — a shroom-bearing pocket (count > 1) forces
            // another retry: the C# zeroes the count INSIDE the loop, so
            // the acceptance test re-fails (W4-g41).
            if c.shroom > 1 {
                c.tiles = 0;
            }
        }
        if tries < retries {
            spread_spider(world, rng, x, y, hell_top, stock.as_deref_mut());
            placed += 1;
        }
    }
    // `WorldGen.cs:17531-17535` — restore Hive 225 non-solid (only under
    // `notTheBees`; otherwise it was already false) and set BreakableIce 162
    // solid for Gem Caves / Moss.
    if not_the_bees {
        world.tile_solid_225 = false;
    }
    world.tile_solid_162 = true;
    // `:17536-17538` — the `ILied` tail dispatch (W4-g41): a
    // `manySpiderCaves` world converts the evil/hive/jungle walls to spider
    // walls instead of losing the caves. The sweep itself is
    // `micro_finish::no_spider_caves_i_lied` (`WorldGen.cs:2613-2625`).
    if no_spider_caves_i_lied_more_spider_caves(world) {
        super::micro_finish::no_spider_caves_i_lied(world);
    }
    placed
}

/// `SecretSeed.manySpiderCaves.Enabled` (`WorldGen.cs:17536-17539`): the
/// 1.4.6 row keeps its spider caves and converts the other biome walls
/// instead. The C# gate is the seed flag alone — the body (`:2613-2625`) is an
/// ungated full-map sweep, not a count/`noSpiderCaves` variation.
fn no_spider_caves_i_lied_more_spider_caves(world: &World) -> bool {
    world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::MANY_SPIDER_CAVES)
}

/// `Gem Caves` (`WorldGen.cs:17542-17586`).
pub(crate) fn pass_gem_caves(
    world: &mut World,
    rng: &mut Rng,
    rock_layer: f64,
    world_surface: f64,
    remix: bool,
    tenth_anniversary: bool,
) -> u32 {
    let mut placed = 0u32;
    // Sub-vanilla valve: `Next(rockLayer + 30, maxTilesY - 230)` throws on
    // a collapsed band (the C# never generates one; the port's small-world
    // tests do). Skip the whole pass before any draw, the house convention.
    if world.height - 230 <= rock_layer as i32 + 30 {
        return 0;
    }
    // Remix redraws y in `surface+30..rock-30`; skip a collapsed band before
    // any draw (the C# `Next` would throw).
    if remix && rock_layer as i32 - 30 <= world_surface as i32 + 30 {
        return 0;
    }
    // `:17434-17443`: `double num = maxTilesX * 0.003`, ×1.5 on the tenth
    // anniversary; `for (int i = 0; (double)i < num; i++)` compares the int to
    // the double, so the loop runs ceil(num) — the old truncating `as i32`
    // dropped the last attempt on every vanilla width.
    let num = world.width as f64 * 0.003 * if tenth_anniversary { 1.5 } else { 1.0 };
    let mut i = 0i32;
    while (i as f64) < num {
        i += 1;
        let mut tries = 0i32;
        let mut x = rng.range(200, world.width - 200);
        let mut y = rng.range(rock_layer as i32 + 30, world.height - 230);
        // `:17440-17443`: remix redraws y in the surface..rock band (an
        // extra draw on the initial row and on every retry).
        if remix {
            y = rng.range(world_surface as i32 + 30, rock_layer as i32 - 30);
        }
        let mut c = count_tiles(world, x, y, false, 300, false);
        while (c.tiles >= 300
            || c.tiles < 50
            || c.lava > 0
            || c.ice > 0
            || c.rock == 0)
            && tries < 1000
        {
            tries += 1;
            x = rng.range(200, world.width - 200);
            y = rng.range(rock_layer as i32 + 30, world.height - 230);
            if remix {
                y = rng.range(world_surface as i32 + 30, rock_layer as i32 - 30);
            }
            c = count_tiles(world, x, y, false, 300, false);
        }
        if tries < 1000 {
            gem_cave(world, rng, x, y);
            placed += 1;
        }
    }
    placed
}

/// The arm A exclusion scan (`WorldGen.cs:17640-17674`) — three flavour sets:
/// remix `60/161/147/25/203` + dungeon (`:17648-17655`), not-the-bees +
/// don't-starve `70/367/368/161/147/396/397` + dungeon (`:17657-17665`), and
/// otherwise the classic `70/60/367/368/161/147/396/397` + dungeon (`:17666`).
/// Factored out of [`pass_moss`] so the pass and its witness drive the same
/// scan instead of two copies.
fn neon_anchor_rejected(world: &World, x: i32, y: i32) -> bool {
    use crate::seeds::SeedFlags;
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let bees_ds = world.seeds.contains(SeedFlags::NOT_THE_BEES)
        && world.seeds.contains(SeedFlags::DONT_STARVE);
    for i in (x - 50)..=(x + 50) {
        for j in (y - 50)..=(y + 50) {
            if let Some(t) = world.tile(i, j) {
                if t.active() {
                    let kind = t.kind;
                    let rejected = if remix {
                        matches!(kind, 60 | TILE_ICE | TILE_SNOW | TILE_EBONSTONE | TILE_CRIMSTONE)
                            || TILE_DUNGEON.contains(&kind)
                    } else if bees_ds {
                        matches!(
                            kind,
                            70 | TILE_MARBLE | TILE_GRANITE | TILE_ICE | TILE_SNOW | 396 | 397
                        ) || TILE_DUNGEON.contains(&kind)
                    } else {
                        matches!(
                            kind,
                            70 | 60 | TILE_MARBLE | TILE_GRANITE | TILE_ICE | TILE_SNOW | 396 | 397
                        ) || TILE_DUNGEON.contains(&kind)
                    };
                    if rejected {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// `Vector2D.Distance(new Vector2D(x, y), GenVars.shimmerPosition) <
/// shimmerSafetyDistance` (`WorldGen.cs:17707`, `:17728`, `:17739`,
/// `shimmerSafetyDistance = 150` at `:4060` in 1.4.6.2) — true when the
/// anchor falls inside the aether protection radius.
fn near_shimmer(x: i32, y: i32, shimmer: (i32, i32)) -> bool {
    let dx = (x - shimmer.0) as f64;
    let dy = (y - shimmer.1) as f64;
    (dx * dx + dy * dy).sqrt() < super::shimmer::SHIMMER_SAFETY_DISTANCE
}

/// `Moss` (`WorldGen.cs:17587-17822`) — the neon-moss biomes, the moss caves,
/// the scatters, the lava moss and the closing spread sweep.
pub(crate) fn pass_moss(
    world: &mut World,
    rng: &mut Rng,
    rock_layer: f64,
    water_line: f64,
    lava_line: f64,
    hell_top: i32,
    shimmer_position: Option<(i32, i32)>,
) -> u32 {
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    // `GenVars.shimmerPosition` (unset → `Vector2D.Zero`, the C# default).
    let shimmer = shimmer_position.unwrap_or((0, 0));
    // Sub-vanilla valve: every band below uses `Next(lo, hi)` pairs that
    // collapse on a short world (the C# throws; the port's 512-wide tests
    // would). Skip the whole pass before any draw. On a vanilla-height
    // world every term holds, so the classic stream is unchanged.
    {
        let mid = ((world.world_surface + rock_layer) / 2.0) as i32;
        let deep_hi = world.height - 230;
        let rock = rock_layer as i32;
        let lava = lava_line as i32;
        let water = water_line as i32;
        let surface = world.world_surface as i32;
        if deep_hi <= rock + 30
            || lava - 40 <= rock + 40
            || water <= mid
            || lava <= mid
            || hell_top <= water
        {
            return 0;
        }
        // The remix arms draw from other bands (`:17638`, `:17705`, `:17727`,
        // `:17754`) — same collapse guard before any draw.
        if remix
            && (rock - 50 <= surface + 50
                || rock <= surface
                || world.height - 300 <= surface
                || rock + 50 <= lava)
        {
            return 0;
        }
    }
    let (moss_type, neon) = rand_moss(rng);
    let mut neon_moss_type = NEON_MOSS[neon];
    let mut caves = 0u32;
    // Arm A — the neon moss biomes. W4-c29: the C#'s `num2`/`num3` ledger
    // (`:17675-17693`) — a rejected anchor bumps `num2` (the consecutive-reject
    // streak) and only advances `num3` (the placed count) once the streak
    // passes `maxTilesX`; an accepted anchor RESETS `num2` and advances `num3`
    // at once. The draft advanced the placed count on every attempt, so a
    // reject-heavy world silently placed fewer biomes than the C#.
    // `:17599-17607`: `num = maxTilesX / 2100`, ×1.5 on remix (truncated) and
    // ×2 on the tenth anniversary (remix wins).
    let wanted = {
        let base = (world.width / 2100) as i32;
        let tenth = world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        if remix {
            (base as f64 * 1.5) as i32
        } else if tenth {
            base * 2
        } else {
            base
        }
    };
    let mut reject_streak = 0i32;
    let mut placed_count = 0i32;
    while placed_count < wanted {
        let (x, drawn_neon) = neon_moss_anchor(rng, world.width, world.seeds);
        if let Some(k) = drawn_neon {
            neon_moss_type = NEON_MOSS[k];
        }
        // `:17638` — the y band is a single draw: classic `rock+40..lava-40`,
        // remix `surface+50..rock-50`.
        let y = if remix {
            rng.range(world.world_surface as i32 + 50, rock_layer as i32 - 50)
        } else {
            rng.range(rock_layer as i32 + 40, lava_line as i32 - 40)
        };
        let rejected = neon_anchor_rejected(world, x, y);
        if rejected {
            reject_streak += 1;
            if reject_streak > world.width {
                placed_count += 1;
            }
        } else {
            reject_streak = 0;
            placed_count += 1;
            // `:17687-17692` — `maxY = lavaLine`, or `rockLayer + 50` on remix.
            let max_y = if remix {
                rock_layer as i32 + 50
            } else {
                lava_line as i32
            };
            neon_moss_biome(world, rng, x, y, max_y, neon_moss_type);
        }
    }
    // Arm B — the moss caves.
    let attempts = (world.width as f64 * 0.01) as i32;
    for _ in 0..attempts {
        let mut tries = 0i32;
        let mut x = rng.range(200, world.width - 200);
        let mut y = rng.range(
            ((world.world_surface + rock_layer) / 2.0) as i32,
            water_line as i32,
        );
        // `:17703-17706` — remix overwrites y in the surface..rock band (the
        // classic draw above still happens: two draws on the initial row).
        if remix {
            y = rng.range(world.world_surface as i32, rock_layer as i32);
        }
        // `:17707` — the whole count/retry/place block skips anchors inside
        // the shimmer safety radius (no count_tiles, no retry draws).
        if !near_shimmer(x, y, shimmer) {
            let mut c = count_tiles(world, x, y, false, 2500, false);
            while (c.tiles >= 2500
                || c.tiles < 10
                || c.lava > 0
                || c.ice > 0
                || c.rock == 0
                || c.shroom > 0)
                && tries < 1000
            {
                tries += 1;
                x = rng.range(200, world.width - 200);
                y = rng.range(rock_layer as i32 + 30, world.height - 230);
                c = count_tiles(world, x, y, false, 2500, false);
            }
            if tries < 1000 {
                let (moss_wall, moss_tile) = set_moss(world, x, &moss_type);
                spread_moss(world, x, y, moss_wall, moss_tile);
                caves += 1;
            }
        }
    }
    // Arm C — the random dirt-to-moss scatter.
    for _ in 0..world.width {
        let x = rng.range(50, world.width - 50);
        // `:17727` — classic mid..lavaLine, remix surface..height-300.
        let y = if remix {
            rng.range(world.world_surface as i32, world.height - 300)
        } else {
            rng.range(
                ((world.world_surface + rock_layer) / 2.0) as i32,
                lava_line as i32,
            )
        };
        // `:17728` — the tile test is gated on the shimmer safety radius.
        if !near_shimmer(x, y, shimmer)
            && world
                .tile(x, y)
                .is_some_and(|t| t.active() && t.kind == TILE_STONE)
        {
            let (_, moss_tile) = set_moss(world, x, &moss_type);
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = moss_tile;
            }
        }
    }
    // Arm D — the exposed-surface moss. `WorldGen.cs:17734-17745`: the C# loop
    // (`while (num13 > 0.0)`) has NO attempt cap — it decrements only on a hit
    // and trusts the vanilla cave field to offer another exposed stone cell.
    // A flat test fixture has no such field (every 3x3 box is solid), so the
    // spin guard is compiled into test builds only: production keeps the C#'s
    // unbounded loop.
    let mut targets = world.width as f64 * 0.05;
    let arm_d_cap = if cfg!(test) { world.width * 6 } else { i32::MAX };
    let mut arm_d_attempts = 0i32;
    while targets > 0.0 {
        if arm_d_attempts >= arm_d_cap {
            break;
        }
        arm_d_attempts += 1;
        let x = rng.range(50, world.width - 50);
        // `:17738` — classic mid..lavaLine, remix surface..height-300.
        let y = if remix {
            rng.range(world.world_surface as i32, world.height - 300)
        } else {
            rng.range(
                ((world.world_surface + rock_layer) / 2.0) as i32,
                lava_line as i32,
            )
        };
        let exposed = !near_shimmer(x, y, shimmer)
            && world.tile(x, y).is_some_and(|t| t.active() && t.kind == TILE_STONE)
            && (world.tile(x - 1, y).is_none_or(|t| !t.active())
                || world.tile(x + 1, y).is_none_or(|t| !t.active())
                || world.tile(x, y - 1).is_none_or(|t| !t.active())
                || world.tile(x, y + 1).is_none_or(|t| !t.active()));
        if exposed {
            let (_, moss_tile) = set_moss(world, x, &moss_type);
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = moss_tile;
            }
            targets -= 1.0;
        }
    }
    // Arm E — the lava moss (`:17746-17779`).
    let mut budget = world.width as f64 * 0.065;
    // `:17746-17750` — the remix lava-moss budget doubles.
    if remix {
        budget *= 2.0;
    }
    while budget > 0.0 {
        let x = rng.range(50, world.width - 50);
        // `:17754` — classic waterLine..hell_top, remix lavaLine..rock+50.
        let y = if remix {
            rng.range(lava_line as i32, rock_layer as i32 + 50)
        } else {
            rng.range(water_line as i32, hell_top as i32)
        };
        if world.tile(x, y).is_some_and(|t| t.active() && t.kind == TILE_STONE)
            && (world.tile(x - 1, y).is_none_or(|t| !t.active())
                || world.tile(x + 1, y).is_none_or(|t| !t.active())
                || world.tile(x, y - 1).is_none_or(|t| !t.active())
                || world.tile(x, y + 1).is_none_or(|t| !t.active()))
        {
            let mut lava_here = 0i32;
            for m in (x - 25)..(x + 25) {
                for n in (y - 25)..(y + 25) {
                    if world
                        .tile(m, n)
                        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava)
                    {
                        lava_here += 1;
                    }
                }
            }
            if lava_here > 20 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = TILE_LAVA_MOSS;
                }
                budget -= 1.0;
            } else {
                budget -= 0.002;
            }
        }
        budget -= 0.001;
    }
    // Arm F — the closing spread sweep (`:17781-17820`). W4-c29: the C# walks
    // the map LIVE, column-major (`num20` = x outer, `num21` = y inner), and
    // reads `Main.tileMoss` — the generated `TILE_MOSS` set carries the
    // rainbow moss 627 (`Main.cs:7317`) beside the five + neon + lava moss.
    // The draft snapshotted a ROW-major list without 627: a different visit
    // order (the sweep's conversions feed later cells) and a missed family.
    for x in 0..world.width {
        for y in 0..world.height {
            let kind = world.tile(x, y).map(|t| (t.active(), t.kind));
            let Some((active, kind)) = kind else {
                continue;
            };
            if active && crate::tiledata::TILE_MOSS.has(kind) {
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    spread_grass_rng(world, x + dx, y + dy, TILE_STONE, kind, &mut rng.0);
                }
            }
        }
    }
    caves
}

/// `Webs And Honey` (`WorldGen.cs:20157-20225`) - the pass that hangs cobweb
/// in the spider caves and converts the hive liquid to honey + speleothems.
pub(crate) fn pass_webs_and_honey(world: &mut World, rng: &mut Rng, _world_surface: f64) -> u32 {
    let mut webs = 0u32;
    // `:20165-20168` - the Don't Starve world starts the sweep at row 50
    // instead of the surface line (W4-g41).
    let start_row = if world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE) {
        50
    } else {
        world.world_surface as i32
    };
    let i_lied = no_spider_caves_i_lied_more_spider_caves(world);
    for i in 100..world.width - 100 {
        for j in start_row..world.height - 100 {
            let wall = world.tile(i, j).map(|t| t.wall).unwrap_or(0);
            if wall == WALL_HIVE {
                let has_liquid = world.tile(i, j).is_some_and(|t| t.liquid > 0);
                if has_liquid {
                    if let Some(t) = world.tile_mut(i, j) {
                        t.set_liquid_kind(crate::tile::LiquidKind::Honey);
                    }
                }
                if rng.range(0, 3) == 0 {
                    place_tight(world, rng, i, j, false);
                }
            }
            if wall == WALL_SPIDER {
                if i_lied {
                    // `:20184-20190` - the `ILied` arm honey-fills the
                    // spider-wall liquid instead of clearing it (W4-g41).
                    let has_liquid = world.tile(i, j).is_some_and(|t| t.liquid > 0);
                    if has_liquid {
                        if let Some(t) = world.tile_mut(i, j) {
                            t.set_liquid_kind(crate::tile::LiquidKind::Honey);
                        }
                    }
                } else if let Some(t) = world.tile_mut(i, j) {
                    t.liquid = 0;
                    t.clear_liquid_kind();
                }
                let active = world.tile(i, j).is_some_and(|t| t.active());
                if !active && rng.range(0, 10) != 0 {
                    let spread = rng.range(2, 5);
                    let mut nearby_solid = false;
                    'scan: for k in (i - spread)..=(i + spread) {
                        for l in (j - spread)..=(j + spread) {
                            if solid_tile(world, k, l, true) {
                                nearby_solid = true;
                                break 'scan;
                            }
                        }
                    }
                    if nearby_solid {
                        if place_framed(world, i, j, TILE_COBWEB, 0) {
                            webs += 1;
                        }
                    }
                }
            }
        }
    }
    webs
}

// --- the spider-wall eraser (W4-g41) ------------------------------------------

/// `WorldGen.SpiderWallRemover` (`WorldGen.cs:78435-78514`) — the drifting
/// diamond eraser: a `Next(8,21)`-wide / `Next(8,33)`-step blob walks a
/// `Next(-10,11)*0.1` velocity, clearing wall 62 → 0 inside the shrinking
/// `|dx|+|dy| < radius*0.5*(1+Next(-10,11)*0.015)` diamond each step, with
/// the `Next(-10,11)*0.05` velocity jitter clamped to ±1.
///
/// WIRED (W4-g41 follow-up): the C#'s only callers are `FinishNotTheBees`'
/// two 10000-draw search loops (`:25683-25708`, the for-the-worthy +
/// not-the-bees combo), ported in `not_the_bees.rs::spider_wall_search` and
/// dispatched from `step_seed_finish`'s NTB slot. A classic world reads no
/// flag and never reaches it.
pub(crate) fn spider_wall_remover(world: &mut World, rng: &mut Rng, i: i32, j: i32) {
    // `:78451` — the width budget; the C# never decrements `num` (only the
    // `num3` life counter steps down), so the loop runs exactly `num2` times.
    let num = rng.range(8, 21) as f64;
    let num2 = rng.range(8, 33) as f64;
    let mut num3 = num2;
    let mut pos = (i as f64, j as f64);
    let mut vel = (
        rng.range(-10, 11) as f64 * 0.1,
        rng.range(-10, 11) as f64 * 0.1,
    );
    while num > 0.0 && num3 > 0.0 {
        let num4 = num * (num3 / num2);
        num3 -= 1.0;
        // `:78464-78483` — the diamond's bounding box, clamped to the world
        // (the C# clamps to `maxTilesX`/`maxTilesY` exclusive).
        let mut xmin = (pos.0 - num4 * 0.5) as i32;
        let mut xmax = (pos.0 + num4 * 0.5) as i32;
        let mut ymin = (pos.1 - num4 * 0.5) as i32;
        let mut ymax = (pos.1 + num4 * 0.5) as i32;
        if xmin < 0 {
            xmin = 0;
        }
        if xmax > world.width {
            xmax = world.width;
        }
        if ymin < 0 {
            ymin = 0;
        }
        if ymax > world.height {
            ymax = world.height;
        }
        for k in xmin..xmax {
            for l in ymin..ymax {
                // `:78488` — the jittered diamond test: the C# `genRand.Next(-10,11)`
                // sits in the right operand of `<`, so the draw runs unconditionally
                // once per (k,l) of the clamped bbox (there is no radius pre-test or
                // rescaling); only the outer `&&` short-circuits the wall==62 test
                // and the wall=0 write. The port matches that order 1:1.
                let dist = (k as f64 - pos.0).abs() + (l as f64 - pos.1).abs();
                if dist < num * 0.5 * (1.0 + rng.range(-10, 11) as f64 * 0.015)
                    && world.tile(k, l).is_some_and(|t| t.wall == WALL_SPIDER)
                {
                    if let Some(t) = world.tile_mut(k, l) {
                        t.wall = 0;
                    }
                }
            }
        }
        pos = (pos.0 + vel.0, pos.1 + vel.1);
        vel.0 += rng.range(-10, 11) as f64 * 0.05;
        if vel.0 > 1.0 {
            vel.0 = 1.0;
        }
        if vel.0 < -1.0 {
            vel.0 = -1.0;
        }
        vel.1 += rng.range(-10, 11) as f64 * 0.05;
        if vel.1 > 1.0 {
            vel.1 = 1.0;
        }
        if vel.1 < -1.0 {
            vel.1 = -1.0;
        }
    }
}

/// The dirt/stone ids the scatter arms read (kept for the const block to stay
/// a real dependency — the arms compare against `TILE_STONE` directly).
const _: (u16, u16, u16, u16) = (TILE_DIRT, TILE_STONE, TILE_SAND, WALL_SANDSTONE);

/// `Main.wallDungeon` (`Main.cs:10598-10606`): the nine dungeon wall ids.
const WALL_DUNGEON: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];

/// `ExposedGemsUnderground` (`WorldGen.cs:20891-20931`): two `maxTilesX`
/// loops. The first scatters single gems (178) on the free underground
/// cells (the rock-layer band, no lava, no dungeon/planked wall) with the
/// weighted `Next(12)` style; the second fills gem patches (style 6, the
/// diamond) on the free cells beside the marble/granite walls (216/187) in
/// the `Next(1,4)`-half-sized rectangles.
pub(crate) fn pass_random_gems(
    world: &mut World,
    rng: &mut Rng,
    world_surface: f64,
    rock_layer: f64,
) {
    // The sub-vanilla guard: both y bands must be non-empty (the C# throws
    // on `Next(rockLayer, height-300)` collapsing; the port skips the loops
    // before any draw — the wave B convention).
    let y_hi = world.height - 300;
    if world.width <= 40 || y_hi <= rock_layer as i32 || y_hi <= world_surface as i32 {
        return;
    }
    // `:20896-20907` — the single-gem scatter.
    for _ in 0..world.width {
        let x = rng.range(20, world.width - 20);
        let y = rng.range(rock_layer as i32, y_hi);
        let Some(t) = world.tile(x, y) else {
            continue;
        };
        let any_lava = t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava;
        if !t.active() && !any_lava && !WALL_DUNGEON.contains(&t.wall) && t.wall != 27 {
            // `:20902-20904` — the weighted style (`Next(12)`: <3 → 0,
            // <6 → 1, <8 → 2, <10 → 3, ≥11 → 5, else 4).
            let roll = rng.range(0, 12);
            let style = if roll < 3 {
                0
            } else if roll < 6 {
                1
            } else if roll < 8 {
                2
            } else if roll < 10 {
                3
            } else if roll >= 11 {
                5
            } else {
                4
            };
            // batch-O keep-one: the c29-fidelity `place_exposed_gem` (the
            // :60288-60299 arm above — the anchor gate + the Next(3) row,
            // rng-first signature) serves BOTH callers, and its tail runs
            // `SquareTileFrame` (`crate::edit::square_tile_frame_gen` on this
            // pass rng, `WorldGen.cs:60297`) so the 178 direction re-band and
            // its second `Next(3)` land in the stream like the C#.
            place_exposed_gem(world, rng, x, y, style);
        }
    }
    // `:20908-20930` — the marble/granite gem patches.
    for _ in 0..world.width {
        let x = rng.range(20, world.width - 20);
        let y = rng.range(world_surface as i32, y_hi);
        let Some(t) = world.tile(x, y) else {
            continue;
        };
        let any_lava = t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava;
        if !t.active() && !any_lava && (t.wall == 216 || t.wall == 187) {
            let left = rng.range(1, 4);
            let right = rng.range(1, 4);
            let up = rng.range(1, 4);
            let down = rng.range(1, 4);
            for k in x - left..x + right {
                for l in y - up..y + down {
                    if world.tile(k, l).is_some_and(|t| !t.active()) {
                        place_exposed_gem(world, rng, k, l, 6);
                    }
                }
            }
        }
    }
}

// batch-O keep-one (c29 × d105): the d105 local `place_exposed_gem` (x/y-first
// signature) + its `check_and_adjust_multi_directional`/`valid_anchor`/three
// slope-helper copies RETIRED — the c29-fidelity forms above serve both
// callers (`spread_gem` :442 + `pass_random_gems`), the anchor predicates ride
// the canonical `crate::edit::solid_tile_allow_*_slope` seams (kill.rs), and
// `SquareTileFrame` rides `crate::edit::square_tile_frame_gen` on the pass rng
// (the C# :60297 call — the former post-pipeline "framing seam" never framed
// 178 because `frame_world` skips frame-important tiles).

/// `LongMoss` (`WorldGen.cs:20932-20979`): the full-world sweep — every
/// active moss tile (`Main.tileMoss`) grows the long moss (184) on each of
/// its four free neighbours via `PlaceTile(184)`. The sweep draws no RNG
/// of its own beyond the `PlaceTile`-184 arm's `Next(3)` frame variants.
pub(crate) fn pass_moss_grass(world: &mut World, rng: &mut Rng) {
    let last_x = world.width - 5;
    for i in 5..last_x {
        for j in 5..world.height - 5 {
            // `:20948` — the active moss gate.
            if !world
                .tile(i, j)
                .is_some_and(|t| t.active() && crate::tiledata::TILE_MOSS.has(t.kind))
            {
                continue;
            }
            // `:20950-20973` — the four neighbours (left, right, up, down).
            for k in 0..4 {
                let (nx, ny) = match k {
                    0 => (i - 1, j),
                    1 => (i + 1, j),
                    2 => (i, j - 1),
                    _ => (i, j + 1),
                };
                if world.tile(nx, ny).is_some_and(|t| !t.active()) {
                    place_long_moss(world, nx, ny, rng);
                }
            }
        }
    }
}

/// `WorldGen.PlaceTile`'s long-moss arm (`WorldGen.cs:60300-60318`, type
/// 184): two independent gates — a solid `tileMoss` neighbour, then a solid
/// `tileMossBrick` neighbour — each writing active 184 with `frameX
/// style*18` (the pass passes style 0) and a fresh `frameY Next(3)*18`.
/// Both gates can fire on one cell (two draws); the liquid gate
/// (`:60051-60069` - 184 is NOT in the refusal list) passes every liquid
/// cell. Every INACTIVE cell is cleared before the 184 arm
/// (`:60070-60073`: `Clear(Tile | TilePaint | Slope)`, `Tile.cs:744-790`),
/// even when neither gate fires.
fn place_long_moss(world: &mut World, x: i32, y: i32, rng: &mut Rng) {
    // `:60070-60073` — `PlaceTile`'s head clears the inactive cell before the
    // type arm: type 0, active off, frameX/frameY 0, paint+coating off
    // (`ClearBlockPaintAndCoating`, `Tile.cs:904-909`), slope+halfBrick off.
    if world.tile(x, y).is_some_and(|t| !t.active()) {
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 0;
            t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.set_slope(0);
        }
        world.set_invisible_block(x, y, false);
    }
    // The four neighbour reads (the type test reads inactive cells too —
    // the C# tests `.type` with no active gate; `SolidTile` gates it).
    let neighbours = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
    let moss_side = neighbours.iter().any(|&(nx, ny)| {
        world.tile(nx, ny).is_some_and(|t| crate::tiledata::TILE_MOSS.has(t.kind))
            && solid_tile(world, nx, ny, true)
    });
    if moss_side {
        let frame_y = rng.range(0, 3) * 18;
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 184;
            t.frame_x = 0;
            t.frame_y = frame_y as i16;
        }
        // A06-0010 / `WorldGen.cs:60308` (`SquareTileFrame(i, j)` in PlaceTile's
        // 184 arm): the pass `genRand` (`Main.rand`) stream, not a seed-fresh
        // stand-in, under the worldgen generating flag.
        crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
    }
    let brick_side = neighbours.iter().any(|&(nx, ny)| {
        world
            .tile(nx, ny)
            .is_some_and(|t| crate::tiledata::SET_CONVERSION_MOSS_BRICK.has(t.kind))
            && solid_tile(world, nx, ny, true)
    });
    if brick_side {
        let frame_y = rng.range(0, 3) * 18;
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 184;
            t.frame_x = 0;
            t.frame_y = frame_y as i16;
        }
        // A06-0010 / `WorldGen.cs:60316` — same live pass-RNG `SquareTileFrame`.
        crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat stone world carrying the port's wall baseline, so the cave-decor
    /// passes see the same wall state the pipeline hands them.
    fn flat_world(width: i32, height: i32, surface: i32) -> World {
        let mut w = World::new("sgm".into(), width, height);
        for x in 0..width {
            for y in 0..height {
                let i = w.index(x, y);
                let mut t = Tile::default();
                if y >= surface {
                    t.kind = TILE_STONE;
                    t.flags |= FLAG_ACTIVE;
                    t.wall = if y > surface + 40 { WALL_STONE } else { WALL_DIRT };
                }
                w.tiles[i] = t;
            }
        }
        w.world_surface = surface as f64;
        w.rock_layer = (surface + (height - surface) / 2) as f64;
        w
    }

    /// A single air pocket with a stone floor and ceiling.
    fn carve_pocket(world: &mut World, x: i32, y: i32, w: i32, h: i32) {
        for px in x..x + w {
            for py in y..y + h {
                let i = world.index(px, py);
                let t = &mut world.tiles[i];
                t.flags &= !FLAG_ACTIVE;
            }
        }
    }

    /// The mid-world pocket the vanilla-width passes can find.
    fn pocket() -> (i32, i32, i32) {
        (300, 120, 28)
    }

    #[test]
    fn count_tiles_measures_an_open_pocket_and_bails_on_a_wall() {
        let (px, py, size) = pocket();
        let mut w = flat_world(600, 300, 40);
        carve_pocket(&mut w, px, py, size, size);
        let c = count_tiles(&w, px + 10, py + 10, false, 3500, false);
        let cells = size * size;
        assert!(c.tiles >= cells, "the pocket measured {} of {cells}", c.tiles);
        assert!(!c.bailed);
        // The stone rim the fill touches counts as rock.
        assert!(c.rock > 50, "the stone rim counts as rock ({})", c.rock);
        assert!(c.sand == 0 && c.ice == 0);
        // A painted wall (the gem/moss/cave walls) bails the count.
        let i = w.index(px + 10, py + 10);
        w.tiles[i].wall = 50;
        let c2 = count_tiles(&w, px + 10, py + 10, false, 3500, false);
        assert!(c2.bailed, "a real wall bails the count");
        assert_eq!(c2.tiles, 3500);
        // The world border bails too.
        let c3 = count_tiles(&w, 1, 1, false, 3500, false);
        assert!(c3.bailed);
    }

    /// c3372: `WorldGen.cs:9581-9584` — the C# recurses left, right, up, then
    /// down, and the partial counters survive an early bail
    /// (`numTileCount = maxTileCount`). The old LIFO stack popped down
    /// first, so it bailed before counting the left/right/up cells.
    #[test]
    fn count_tiles_follows_the_csharp_left_first_bail_order() {
        let mut w = flat_world(600, 300, 40);
        // Start air cell `S` (its baseline wall is the port's wall-0 stand-in).
        let s = w.index(300, 130);
        w.tiles[s].flags &= !FLAG_ACTIVE;
        // Down neighbour: air carrying a painted wall -> the bail cell.
        let d = w.index(300, 131);
        w.tiles[d].flags &= !FLAG_ACTIVE;
        w.tiles[d].wall = 50;
        // Left neighbour: solid mushroom grass -> `shroomCount`
        // (`WorldGen.cs:9560-9563`); right/up stay solid stone -> `rockCount`.
        let l = w.index(299, 130);
        w.tiles[l].kind = TILE_MUSHROOM_GRASS;
        w.tiles[l].flags |= FLAG_ACTIVE;

        let c = count_tiles(&w, 300, 130, false, 3500, false);
        assert!(c.bailed, "the painted-wall cell bails the count");
        assert_eq!(c.tiles, 3500);
        // C# order: left (mushroom grass) -> shroom = 1, right (stone) ->
        // rock = 1, up (stone) -> rock = 2, then down (wall) bails.
        // The old down-first stack bailed with shroom = 0, rock = 0.
        assert_eq!(c.shroom, 1, "left-first recursion counts the mushroom grass");
        assert_eq!(c.rock, 2, "the right and up stone boundary cells are counted");
        assert_eq!(c.ice, 0);
        assert_eq!(c.sand, 0);
        assert_eq!(c.lava, 0);
    }

    #[test]
    fn spread_spider_paints_the_spider_wall_over_the_pocket() {
        let (px, py, size) = pocket();
        let mut w = flat_world(600, 300, 40);
        carve_pocket(&mut w, px, py, size, size);
        // The C# clears every visited open cell's liquid
        // (`WorldGen.cs:3658-3659`: `if (!tile.active()) { tile.liquid = 0;
        // tile.lava(lava: false); }`). Seed the pocket with lava so that
        // clearing branch is actually load-bearing.
        for x in px..px + size {
            for y in py..py + size {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Lava);
            }
        }
        assert!(
            w.tiles.iter().filter(|t| t.liquid > 0).count() >= (size * size) as usize,
            "the fixture starts with a lava-filled pocket"
        );
        let mut rng = Rng(0x51DE_C0DE);
        spread_spider(&mut w, &mut rng, px + 10, py + 10, 180.0, None);
        let spider = w.tiles.iter().filter(|t| t.wall == WALL_SPIDER).count();
        assert!(spider >= (size * size) as usize, "the spider wall spread ({spider})");
        // The liquid inside the cave is cleared (and its kind reset) — on the
        // cells the BFS visits while they are OPEN. A cell that another
        // visit's 3Г—2 pile / pile pair has already made solid hits the
        // `SolidTile || wall != 0` arm (`WorldGen.cs:3646-3652`) and is
        // skipped (`continue`) before the open-cell clear at `:3656-3659`,
        // exactly like the C#: the leftover liquid rides solid decor cells,
        // never open ones.
        let open_liquid = w
            .tiles
            .iter()
            .filter(|t| t.liquid > 0 && !t.active())
            .count();
        assert_eq!(open_liquid, 0, "no open pocket cell keeps its lava");
        assert!(
            w.tiles
                .iter()
                .all(|t| t.active() || t.liquid_kind() != crate::tile::LiquidKind::Lava),
            "the spider pass clears the lava kind too"
        );
    }

    #[test]
    fn the_spider_pass_finds_a_deep_pocket() {
        let mut w = flat_world(900, 900, 60);
        // The pass draws y in [(worldSurface + rockLayer) / 2, maxTilesY - 230)
        // and its retries in [rockLayer + 30, maxTilesY - 230) (:17505, :17515);
        // the acceptance gate is `500 <= countTiles < 3500` (:17478-17479, :17511),
        // so the pocket sits in the retry band and stays under the cap.
        carve_pocket(&mut w, 300, 520, 300, 10);
        let mut rng = Rng(0xABCD);
        let rock = w.rock_layer;
        let surface = w.world_surface;
        let placed = pass_spider_caves(&mut w, &mut rng, rock, surface, 780.0, None);
        assert!(placed >= 1, "the pass placed a spider cave");
        let spider = w.tiles.iter().filter(|t| t.wall == WALL_SPIDER).count();
        assert!(spider >= 500, "the spider wall covers the cave ({spider})");
    }

    #[test]
    fn the_no_spider_caves_variation_skips_the_whole_pass() {
        // `WorldGen.cs:17471` + `Variations.noSpiders` (`:305-315`): the pass
        // is skipped only when `noSpiderCaves.Enabled && !manySpiderCaves.Enabled`.
        // A lone `noSpiderCaves` runs no spider caves at all.
        let mut w = flat_world(900, 900, 60);
        carve_pocket(&mut w, 300, 520, 300, 10);
        w.micro_seeds |= crate::seeds::MicroSeedFlags::NO_SPIDER_CAVES;
        let mut rng = Rng(0xABCD);
        let (rock, surface) = (w.rock_layer, w.world_surface);
        let placed = pass_spider_caves(&mut w, &mut rng, rock, surface, 780.0, None);
        assert_eq!(placed, 0, "the lone noSpiderCaves skips the pass whole");
        assert_eq!(w.tiles.iter().filter(|t| t.wall == WALL_SPIDER).count(), 0);

        // The pair re-enables the caves and fires the "I lied" sweep
        // (`:17536-17539`): the pass runs and converts an evil wall to 62.
        let mut paired = flat_world(900, 900, 60);
        carve_pocket(&mut paired, 300, 520, 300, 10);
        paired.micro_seeds |= crate::seeds::MicroSeedFlags::NO_SPIDER_CAVES
            | crate::seeds::MicroSeedFlags::MANY_SPIDER_CAVES;
        let marker = paired.index(40, 40);
        paired.tiles[marker].wall = 204;
        let mut rng2 = Rng(0xABCD);
        let (rock2, surface2) = (paired.rock_layer, paired.world_surface);
        let ran = pass_spider_caves(&mut paired, &mut rng2, rock2, surface2, 780.0, None);
        assert!(ran >= 1, "the noSpiderCaves|manySpiderCaves pair still runs the pass");
        assert_eq!(paired.tiles[marker].wall, 62, "the ILied sweep converted wall 204");

        // `manySpiderCaves` alone neither skips the pass nor the sweep.
        let mut many = flat_world(900, 900, 60);
        carve_pocket(&mut many, 300, 520, 300, 10);
        many.micro_seeds |= crate::seeds::MicroSeedFlags::MANY_SPIDER_CAVES;
        let m2 = many.index(40, 40);
        many.tiles[m2].wall = 205;
        let mut rng3 = Rng(0xABCD);
        let (rock3, surface3) = (many.rock_layer, many.world_surface);
        let ran3 = pass_spider_caves(&mut many, &mut rng3, rock3, surface3, 780.0, None);
        assert!(ran3 >= 1, "manySpiderCaves alone runs the pass");
        assert_eq!(many.tiles[m2].wall, 62, "the sweep fires without noSpiderCaves");
    }

    #[test]
    fn the_spider_decor_places_the_seat_families() {
        let (px, py, size) = pocket();
        // Sweep seeds until the decor families land, then pin their frames.
        for seed in 0..60u64 {
            let mut w = flat_world(600, 300, 40);
            carve_pocket(&mut w, px, py, size, size);
            spread_spider(&mut w, &mut Rng(seed), px + 10, py + 10, 180.0, None);
            // `PlacePot` writes a 2×2 body (`WorldGen.cs:54640-54652`):
            // four TILE_POT tiles per pot, so count upper-left anchors
            // (`frame_x = k*18 + Next(3)*36`, `frame_y = (l+1)*18 + style*36`
            // — the anchor is the multiple of 36 in both fields), not tiles.
            let pot_anchors: Vec<(usize, &Tile)> = w
                .tiles
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    t.kind == TILE_POT && t.frame_x % 36 == 0 && t.frame_y % 36 == 0
                })
                .collect();
            let pot_tiles = w.tiles.iter().filter(|t| t.kind == TILE_POT).count();
            // A spider stalactite is a two-tile pair (`:38769-38785`), so
            // two tiles is ONE stalactite (the old tile-count read conflated
            // one pot / one stalactite with two).
            let stal = w.tiles.iter().filter(|t| t.kind == TILE_STALACTITE).count();
            if !pot_anchors.is_empty() && stal >= 2 {
                assert_eq!(
                    pot_anchors.len() * 4,
                    pot_tiles,
                    "each pot body is a 2×2 quad of TILE_POT"
                );
                let (idx, pot) = pot_anchors[0];
                let style = (pot.frame_y / 36) as i32;
                // `Spread.Spider` spawns the pot with `genRand.Next(19, 21)`
                // (`WorldGen.cs:3668`), so the style is 19 or 20.
                assert!(
                    (19..=20).contains(&style),
                    "the spider pot style {} (`Next(19, 21)`)",
                    style
                );
                // `PlacePot` (`WorldGen.cs:54645-54648`): `num3 = (l + 1)*18`,
                // `frameY = num3 + style*36` — the old vacuous `>= 36` is
                // pinned to both rows and the exact style term.
                assert_eq!(pot.frame_y, (style * 36) as i16);
                let x = (idx % w.width as usize) as i32;
                let y = (idx / w.width as usize) as i32;
                let below = w.tile(x, y + 1).unwrap();
                assert_eq!(below.kind, TILE_POT);
                assert_eq!(below.frame_y, (18 + style * 36) as i16);
                let right = w.tile(x + 1, y).unwrap();
                assert_eq!(right.kind, TILE_POT);
                assert_eq!(right.frame_x, pot.frame_x + 18);
                // The spider stalactite uses the 108 + variation*18 family.
                let stal = w.tiles.iter().find(|t| t.kind == TILE_STALACTITE).unwrap();
                assert!(
                    (108..162).contains(&stal.frame_x),
                    "the spider stalactite frame {}",
                    stal.frame_x
                );
                return;
            }
        }
        panic!("no seed produced both a pot and a stalactite");
    }

    #[test]
    fn gem_caves_paint_gem_walls_and_convert_the_stone_rim() {
        let (px, py, size) = pocket();
        let mut w = flat_world(600, 300, 40);
        carve_pocket(&mut w, px, py, size, size);
        let mut rng = Rng(0xC0FFEE);
        gem_cave(&mut w, &mut rng, px + 10, py + 10);
        let gem_walls = w
            .tiles
            .iter()
            .filter(|t| (WALL_GEM_BASE..WALL_GEM_BASE + 6).contains(&t.wall))
            .count();
        assert!(gem_walls >= (size * size) as usize, "the gem walls ({gem_walls})");
        // W4-c29: the exposed gems ride `PlaceTile`'s 178 arm — the
        // multi-directional anchor gate means only the pocket's rim-adjacent
        // open cells qualify (the deep interior has no solid neighbour).
        // `PlaceTile` then calls `SquareTileFrame` (`WorldGen.cs:60297`), whose
        // `TileFrame` case 178 (`:86614-86658`) re-bands frameY by the anchor
        // direction (0 below / 54 above / 108 left / 162 right + a second
        // `Next(3)*18`).
        let exposed: Vec<usize> = w
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.active() && t.kind == TILE_EXPOSED_GEMS)
            .map(|(idx, _)| idx)
            .collect();
        let cells = (size * size) as usize;
        assert!(!exposed.is_empty(), "the rim-adjacent cells expose gems");
        assert!(exposed.len() <= cells, "never more than the pocket ({})", exposed.len());
        for &idx in &exposed {
            let t = &w.tiles[idx];
            let x = (idx % w.width as usize) as i32;
            let y = (idx / w.width as usize) as i32;
            assert!(t.frame_x % 18 == 0 && (0..6).contains(&(t.frame_x / 18)),
                "the gem style column {}", t.frame_x);
            let dir = check_and_adjust_multi_directional_tile(&w, x, y)
                .expect("a placed exposed gem keeps its anchor");
            let band = dir * 54;
            let fy = i32::from(t.frame_y);
            assert!(fy >= band && fy <= band + 36 && fy % 18 == 0,
                "the direction-{dir} frame row {fy} (band {band})");
        }
    }

    #[test]
    fn the_gem_pass_finds_a_pocket_that_passes_the_vanilla_gate() {
        // `WorldGen.cs:17562-17563`: `x = Next(200, maxTilesX - 200)`,
        // `y = Next(rockLayer + 30, maxTilesY - 230)`. On this 900x600 world
        // rockLayer = 330 and `maxTilesY - 230 = 370`, so the drawn row is
        // 360..369: the pocket has to sit INSIDE that band to be sampleable
        // (the former pocket at rows 200-223 could never be reached, leaving
        // the positive path untested).
        let mut w = flat_world(900, 600, 60);
        assert_eq!(w.rock_layer as i32, 330);
        carve_pocket(&mut w, 300, 360, 24, 9);
        let mut rng = Rng(0x5A5A);
        let rock = w.rock_layer;
        let surface = w.world_surface;
        let placed = pass_gem_caves(&mut w, &mut rng, rock, surface, false, false);
        let gem_walls = w
            .tiles
            .iter()
            .filter(|t| (WALL_GEM_BASE..WALL_GEM_BASE + 6).contains(&t.wall))
            .count();
        // 24x9 = 216 open cells: inside the `50 <= countTiles < 300` gate, so
        // one of the retries lands in the pocket and the cave is painted.
        assert!(placed > 0, "the pass placed a gem cave");
        assert!(gem_walls > 0, "the cave painted its gem walls ({gem_walls})");
        // The negative case: with no open cell in the drawn band the retries
        // all miss the gate and nothing is painted.
        let mut n = flat_world(900, 600, 60);
        let mut rng2 = Rng(0x5A5A);
        let (rock2, surface2) = (n.rock_layer, n.world_surface);
        let placed2 = pass_gem_caves(&mut n, &mut rng2, rock2, surface2, false, false);
        let gem_walls2 = n
            .tiles
            .iter()
            .filter(|t| (WALL_GEM_BASE..WALL_GEM_BASE + 6).contains(&t.wall))
            .count();
        assert_eq!(placed2, 0, "a pocket-free band places nothing");
        assert_eq!(gem_walls2, 0, "no cave, no gem walls");
    }

    #[test]
    fn spread_moss_converts_stone_and_paints_the_cave_wall() {
        let (px, py, size) = pocket();
        let mut w = flat_world(600, 300, 40);
        carve_pocket(&mut w, px, py, size, size);
        spread_moss(&mut w, px + 10, py + 10, WALL_MOSS_BASE, MOSS_TILES[0]);
        let moss_walls = w
            .tiles
            .iter()
            .filter(|t| (WALL_MOSS_BASE..WALL_MOSS_BASE + 5).contains(&t.wall))
            .count();
        assert!(moss_walls >= (size * size) as usize, "the cave moss wall ({moss_walls})");
        let moss_tiles = w.tiles.iter().filter(|t| t.kind == MOSS_TILES[0]).count();
        assert!(moss_tiles > 50, "the stone rim became moss ({moss_tiles})");
    }

    #[test]
    fn rand_moss_picks_three_distinct_region_indices() {
        let mut rng = Rng(7);
        for _ in 0..50 {
            let (moss, neon) = rand_moss(&mut rng);
            assert!(neon < 4);
            assert_ne!(moss[0], moss[1]);
            assert_ne!(moss[0], moss[2]);
            assert_ne!(moss[1], moss[2]);
            for m in moss {
                assert!(m < 5);
            }
        }
    }

    #[test]
    fn set_moss_bins_the_region_by_the_x_band() {
        let w = flat_world(600, 300, 40);
        let moss_type = [0usize, 1, 2];
        assert_eq!(set_moss(&w, 10, &moss_type), (WALL_MOSS_BASE, MOSS_TILES[0]));
        assert_eq!(
            set_moss(&w, 350, &moss_type),
            (WALL_MOSS_BASE + 1, MOSS_TILES[1])
        );
        assert_eq!(
            set_moss(&w, 560, &moss_type),
            (WALL_MOSS_BASE + 2, MOSS_TILES[2])
        );
    }

    #[test]
    fn the_moss_pass_is_deterministic_for_a_seed() {
        let build = |seed: u64| {
            let mut w = flat_world(600, 700, 40);
            carve_pocket(&mut w, 300, 520, 28, 28);
            let mut rng = Rng(seed);
            let rock = w.rock_layer;
            pass_moss(&mut w, &mut rng, rock, 420.0, 530.0, 480, None);
            w.tiles.clone()
        };
        assert_eq!(build(11), build(11));
    }

    #[test]
    fn the_moss_pass_paints_the_cave_wall_over_the_pocket() {
        let mut w = flat_world(900, 600, 60);
        // Arm B's retry band is [rockLayer + 30, maxTilesY - 230) (:17714) and
        // its gate is `10 <= countTiles < 2500` (:17710) — the pocket sits
        // in the band and under the cap.
        carve_pocket(&mut w, 300, 355, 200, 10);
        let mut rng = Rng(0x5EED);
        let rock = w.rock_layer;
        pass_moss(&mut w, &mut rng, rock, 420.0, 530.0, 480, None);
        let moss_walls = w
            .tiles
            .iter()
            .filter(|t| (WALL_MOSS_BASE..WALL_MOSS_BASE + 5).contains(&t.wall))
            .count();
        assert!(moss_walls > 100, "the moss cave wall landed ({moss_walls})");
    }

    #[test]
    fn the_webs_pass_fills_the_spider_walls_with_cobweb() {
        let mut w = flat_world(600, 300, 40);
        // Paint the spider wall over a pocket, then run the webs pass.
        carve_pocket(&mut w, 300, 120, 40, 30);
        for px in 300..340 {
            for py in 120..150 {
                let i = w.index(px, py);
                if !w.tiles[i].active() {
                    w.tiles[i].wall = WALL_SPIDER;
                }
            }
        }
        let mut rng = Rng(0x5EED);
        let surface = w.world_surface;
        let webs = pass_webs_and_honey(&mut w, &mut rng, surface);
        let cobweb = w.tiles.iter().filter(|t| t.kind == TILE_COBWEB).count();
        assert!(cobweb > 0, "the cobweb landed ({cobweb})");
        assert!(webs >= 1);
    }

    #[test]
    fn the_stalactite_frame_table_matches_the_support_kind() {
        // Stone support → the 54 + variation*18 family.
        let mut w = flat_world(300, 200, 40);
        carve_pocket(&mut w, 100, 100, 40, 20);
        place_unchecked_stalactite(&mut w, 110, 100, false, 0, false);
        let t = w.tile(110, 100).unwrap();
        assert_eq!(t.kind, TILE_STALACTITE);
        assert_eq!(t.frame_x, 54);
        assert_eq!(t.frame_y, 0);
        assert_eq!(w.tile(110, 101).unwrap().frame_y, 18);
        // The spider family.
        let mut w2 = flat_world(300, 200, 40);
        carve_pocket(&mut w2, 100, 100, 40, 20);
        place_unchecked_stalactite(&mut w2, 110, 100, false, 1, true);
        assert_eq!(w2.tile(110, 100).unwrap().frame_x, 108 + 18);
        assert_eq!(w2.tile(110, 100).unwrap().frame_y, 0);
        // The sandstone support.
        let mut w3 = flat_world(300, 200, 40);
        carve_pocket(&mut w3, 100, 100, 40, 20);
        let seat = w3.index(110, 99);
        w3.tiles[seat].kind = 396;
        place_unchecked_stalactite(&mut w3, 110, 100, false, 0, false);
        assert_eq!(w3.tile(110, 100).unwrap().frame_x, 378);
    }

    #[test]
    fn the_pot_needs_an_empty_seat_and_a_solid_floor() {
        let mut w = flat_world(300, 200, 40);
        carve_pocket(&mut w, 100, 100, 40, 20);
        let mut rng = Rng(3);
        // The seat sits on the pocket floor: the row above it must be air and
        // the row below it solid.
        assert!(place_pot(&mut w, &mut rng, 110, 119, 19));
        let t = w.tile(110, 119).unwrap();
        assert_eq!(t.kind, TILE_POT);
        // `:54645-54648` — `num3 = (l + 1) * 18`, `frameY = num3 + style * 36`:
        // the `style * 36` term is load-bearing (19 * 36 = 684), so pin both
        // rows instead of the old vacuous `>= 36`.
        assert_eq!(w.tile(110, 118).unwrap().frame_y, 19 * 36);
        assert_eq!(t.frame_y, 18 + 19 * 36);
        // A blocked seat refuses.
        let seat = w.index(110, 119);
        w.tiles[seat].flags |= FLAG_ACTIVE;
        assert!(!place_pot(&mut w, &mut rng, 110, 119, 19));
    }

    /// M5-SEED-1: `WorldGen.cs:17476-17494` — the ledger is
    /// `maxTilesX / 2` retries, `maxTilesX * 0.005` attempts and the
    /// 500/3500 band; the chain halves the retries for round-landmasses,
    /// triples the attempts for the worthy, and the bees+worthy arm scales
    /// the retries by 1.25 with the 1000/5000 band. A classic world reads no
    /// flag and keeps the vanilla numbers.
    #[test]
    fn the_for_the_worthy_world_triples_the_spider_cave_attempts() {
        let mut world = flat_world(2000, 600, 60);
        let (retries, attempts, min, max) = spider_chain(&world);
        assert_eq!((retries, attempts, min, max), (1000, 10, 500, 3500));
        assert_eq!(attempts, 10, "maxTilesX * 0.005");
        world.seeds = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::FOR_THE_WORTHY);
        assert_eq!(spider_chain(&world).1, attempts * 3, "the for-the-worthy 3x");
        // The C#'s FIRST branch is the not-the-bees + for-the-worthy combo
        // (`:17480-17486`): `num * 1.25f`, `num2 *= 2`, 1000/5000 bounds.
        world.seeds = crate::seeds::SeedFlags::from(
            crate::seeds::SeedFlags::NOT_THE_BEES | crate::seeds::SeedFlags::FOR_THE_WORTHY,
        );
        assert_eq!(
            spider_chain(&world),
            (1250, attempts * 2, 1000, 5000),
            "the bees combo takes branch 1"
        );
        // The round-landmasses arm halves the retries only (`:17487-17490`).
        world.seeds = crate::seeds::SeedFlags::default();
        world.micro_seeds |= crate::seeds::MicroSeedFlags::ROUND_LANDMASSES;
        assert_eq!(
            spider_chain(&world),
            (500, attempts, 500, 3500),
            "round landmasses halves num"
        );
    }

    /// M5-SEED-1: `WorldGen.cs:17624-17637` — the for-the-worthy neon-moss
    /// anchor is re-rolled out of the 0.42-0.48 band (`:17624-17630`); the
    /// classic (!drunk, !worthy) arm re-rolls out of 0.38-0.62 (`:17631-17637`)
    /// and only the drunk arm draws `num4` exactly once.
    #[test]
    fn the_for_the_worthy_neon_moss_anchor_avoids_the_centre_band() {
        let width = 2000i32;
        let (wlo, whi) = (width as f64 * 0.42, width as f64 * 0.48);
        let (clo, chi) = (width as f64 * 0.38, width as f64 * 0.62);
        let classic = crate::seeds::SeedFlags::default();
        let worthy = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::FOR_THE_WORTHY);
        let drunk = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::DRUNK);
        let mut classic_rerolled = false;
        let mut worthy_rerolled = false;
        for seed in 0..512u64 {
            // The seed is mixed multiplicatively: a run of consecutive seeds
            // differing only in their low bits makes xorshift's linear step
            // collapse (the 512 draws all land in one 100-tile window), so the
            // sweep would never sample the centre band.
            let mixed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x4A11;
            // The classic (!drunk) arm re-rolls until out of 0.38-0.62
            // (`:17631-17637`). A reference replay pins the exact schedule.
            let mut classic_ref = Rng(mixed);
            let mut drawn = classic_ref.range(100, width - 100);
            if (drawn as f64) > clo && (drawn as f64) < chi {
                classic_rerolled = true;
            }
            while (drawn as f64) > clo && (drawn as f64) < chi {
                drawn = classic_ref.range(100, width - 100);
            }
            let mut classic_rng = Rng(mixed);
            assert_eq!(
                neon_moss_x(&mut classic_rng, width, classic),
                drawn,
                "the classic arm avoids 0.38-0.62 (seed {seed})"
            );
            assert_eq!(classic_rng.0, classic_ref.0, "and consumes exactly the re-rolls");
            // The drunk arm skips the re-roll entirely: one draw, stream left there.
            let mut plain = Rng(mixed);
            let single = plain.range(100, width - 100);
            let mut drunk_rng = Rng(mixed);
            assert_eq!(neon_moss_x(&mut drunk_rng, width, drunk), single);
            assert_eq!(drunk_rng.0, plain.0, "the drunk arm re-rolls nothing");
            // The for-the-worthy arm: never inside 0.42-0.48.
            let mut worthy_ref = Rng(mixed);
            let mut wd = worthy_ref.range(100, width - 100);
            while (wd as f64) > wlo && (wd as f64) < whi {
                wd = worthy_ref.range(100, width - 100);
            }
            let mut worthy_rng = Rng(mixed);
            assert_eq!(neon_moss_x(&mut worthy_rng, width, worthy), wd);
            assert_eq!(worthy_rng.0, worthy_ref.0, "the worthy re-roll replays");
            // Compare against a single draw, not the fresh seed state: every
            // call (including a first draw inside the band) advances the
            // Knuth stream past its initial state, so the old
            // `worthy_rng.0 != Rng(mixed).0` fired even with no re-roll.
            // `WorldGen.cs:17624-17630` re-rolls until out of 0.42-0.48.
            let mut single_rng = Rng(mixed);
            let _ = single_rng.range(100, width - 100);
            if worthy_rng.0 != single_rng.0 {
                worthy_rerolled = true;
            }
        }
        assert!(classic_rerolled, "the sweep never drew inside the 0.38-0.62 band");
        assert!(worthy_rerolled, "the worthy re-roll never fired");
    }

    /// M5-SEED-1: `WorldGen.cs:9774-9780` — the neon-moss blob scale is
    /// `maxTilesX / 4200.0`, 1.5x for the worthy (the radius `num` and the
    /// step count `num2` both ride it).
    #[test]
    fn the_for_the_worthy_neon_moss_blob_scale() {
        let mut world = flat_world(4200, 600, 60);
        assert_eq!(neon_moss_scale(&world), 1.0, "the vanilla 4200 baseline");
        world.seeds = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::FOR_THE_WORTHY);
        assert_eq!(neon_moss_scale(&world), 1.5, "the for-the-worthy 1.5x");
        // A sub-4200 world scales down before the for-the-worthy factor.
        let mut small = flat_world(2100, 600, 60);
        small.seeds = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::FOR_THE_WORTHY);
        assert_eq!(neon_moss_scale(&small), 0.75);
    }

    /// M5-SEED-1: the for-the-worthy blob covers strictly more stone than the
    /// classic one on identical worlds and seeds — `WorldGen.cs:9779-9780`
    /// scales both `num` and `num2`.
    #[test]
    fn the_for_the_worthy_neon_moss_blob_covers_more_stone() {
        let (mut classic, mut worthy) = {
            let mut c = flat_world(2000, 600, 60);
            // A row of SHORT one-tall tunnels BELOW the rock line (330),
            // separated by solid 4-tile dividers. `SpreadGrass(repeat: true)`
            // floods each tunnel's ceiling/floor but cannot cross the
            // dividers, so the painted count is proportional to how many
            // tunnels the ellipse walk touches — the for-the-worthy radius
            // and step budget reach strictly more. (One long corridor or one
            // deep pocket saturates identically for both blobs.)
            let mut gx = 600;
            while gx + 4 < 1400 {
                carve_pocket(&mut c, gx, 400, 4, 1);
                gx += 8;
            }
            (c.clone(), c)
        };
        worthy.seeds = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::FOR_THE_WORTHY);
        neon_moss_biome(&mut classic, &mut Rng(0x4E0A), 1000, 400, 520, NEON_MOSS[0]);
        neon_moss_biome(&mut worthy, &mut Rng(0x4E0A), 1000, 400, 520, NEON_MOSS[0]);
        let painted =
            |w: &World| w.tiles.iter().filter(|t| t.kind == NEON_MOSS[0]).count();
        let (base, big) = (painted(&classic), painted(&worthy));
        assert!(base > 0, "the classic blob painted nothing ({base})");
        assert!(
            big > base,
            "the worthy blob covered no more stone ({big} vs {base})"
        );
    }

    // --- W4-c29: the gem-moss fidelity witnesses (written NOT run) ----------

    /// W4-c29: `Spread.Gem`'s duplicate-visit redraw (`WorldGen.cs:3544`, the
    /// ignored `hashSet.Add`, and `:3584-3603`, the four unconditional
    /// neighbour pushes) — a cell that TWO open cells enqueue in one wave is
    /// processed twice, and its solid branch's `randGemTile` conversions
    /// re-draw on both visits. The wave is hand-built: the five-cell plus
    /// leaves each diagonal stone corner adjacent to two arms of the same
    /// wave, so every corner is enqueued twice.
    ///
    /// The witness is NOT a replay: it runs the port's body and the
    /// test-only dedup reference (the `if !seen.insert(item) { continue; }`
    /// the C# dropped) on the SAME fixture and asserts the `randGemTile`
    /// draw count and stream position DIFFER. A deduplicating implementation
    /// would make the two runs identical and fail here.
    #[test]
    fn w4_c29_spread_gem_duplicate_visits_redraw_deterministically() {
        let fixture = || {
            let mut w = flat_world(600, 300, 40);
            // A plus-shaped pocket: the centre plus its four orthogonal
            // neighbours stay open, the four diagonals are re-sealed, so each
            // diagonal stone corner has two open arms in the same wave.
            carve_pocket(&mut w, 305, 124, 3, 3);
            for (cx, cy) in [(305, 124), (307, 124), (305, 126), (307, 126)] {
                let i = w.index(cx, cy);
                w.tiles[i].kind = TILE_STONE;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            w
        };
        let gem = [true, false, true, false, false, false];
        // The live port path: duplicates processed twice.
        let mut wa = fixture();
        let mut rng_a = Rng(0x6E6);
        rand_gem_tile_draws_reset();
        spread_gem(&mut wa, &mut rng_a, 306, 125, &gem);
        let draws_live = rand_gem_tile_draws();
        // The dedup reference: the first visit only.
        let mut wb = fixture();
        let mut rng_b = Rng(0x6E6);
        rand_gem_tile_draws_reset();
        spread_gem_dedup_reference(&mut wb, &mut rng_b, 306, 125, &gem);
        let draws_dedup = rand_gem_tile_draws();
        // The duplicate corner visits MUST burn extra `randGemTile` draws and
        // move the stream past the dedup run; deduplicating the port would
        // collapse the two runs and zero this difference.
        assert!(
            draws_live > draws_dedup,
            "the duplicate visits re-draw randGemTile ({draws_live} vs {draws_dedup})"
        );
        assert_ne!(
            rng_a.0, rng_b.0,
            "the ignored hashSet.Add moves the stream past the dedup reference"
        );
        // All five open cells took a gem wall (48..53): the duplicate visits
        // leave the pocket walled exactly once.
        let walls = wa
            .tiles
            .iter()
            .filter(|t| (WALL_GEM_BASE..WALL_GEM_BASE + 6).contains(&t.wall))
            .count();
        assert!(walls >= 5, "the open pocket took the gem wall ({walls})");
        // Every exposed gem sits next to a solid cell (the 178 anchor gate).
        for y in 124..127 {
            for x in 305..308 {
                if wa.tile(x, y).is_some_and(|t| t.active() && t.kind == TILE_EXPOSED_GEMS) {
                    let anchored = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dy)| {
                        wa.tile(x + dx, y + dy)
                            .is_some_and(|t| t.active() && TILE_SOLID.has(t.kind))
                    });
                    assert!(anchored, "the gem at ({x},{y}) has no solid anchor");
                }
            }
        }
    }

    /// W4-c29: the 178 `PlaceTile` arm (`WorldGen.cs:60288-60299`) — the
    /// multi-directional anchor gate refuses a deep-interior cell (no solid
    /// neighbour) and accepts a rim-adjacent one; the accepted write draws
    /// the `Next(3)*18` frame row. The gate's priority pick is below(0) →
    /// left(2) → right(3) → above(1) (`:60942-60961`).
    #[test]
    fn w4_c29_the_exposed_gem_anchor_gate_and_frame_row() {
        let mut w = flat_world(600, 300, 40);
        carve_pocket(&mut w, 290, 110, 30, 30);
        // Deep interior: no solid neighbour within the four faces.
        let mut rng = Rng(7);
        let before = rng.0.clone();
        assert!(!place_exposed_gem(&mut w, &mut rng, 305, 125, 2),
            "the deep interior has no anchor");
        assert_eq!(rng.0, before, "the refused gate draws nothing");
        // Rim-adjacent: the cell just inside the pocket's floor has the
        // solid floor below (direction 1 → frame direction 0).
        assert!(place_exposed_gem(&mut w, &mut rng, 305, 139, 2),
            "the floor-adjacent cell anchors");
        let t = w.tile(305, 139).unwrap();
        assert_eq!(t.kind, TILE_EXPOSED_GEMS);
        assert_eq!(t.frame_x, 36, "style 2 → frameX 36");
        assert!(matches!(t.frame_y, 0 | 18 | 36), "the Next(3) row {}", t.frame_y);
        assert_ne!(rng.0, before, "the accepted write drew the frame row");
        // The anchor priority: a cell with BOTH a floor below and a ceiling
        // above takes the below anchor (frame direction 0) — the gate's
        // first pick. A one-tall corridor cell qualifies on both faces.
        let mut c = flat_world(600, 300, 40);
        carve_pocket(&mut c, 290, 125, 30, 1);
        assert_eq!(
            check_and_adjust_multi_directional_tile(&c, 305, 125),
            Some(0),
            "the below anchor wins the priority pick"
        );
        // A boulder neighbour is not an anchor (`Sets.Boulders`, `:60896`,
        // `ValidAnchorForMultiDirectionalTile`).
        let mut b = flat_world(600, 300, 40);
        carve_pocket(&mut b, 290, 125, 30, 1);
        let seat = b.index(305, 126);
        b.tiles[seat].kind = 138; // the boulder
        assert_eq!(
            check_and_adjust_multi_directional_tile(&b, 305, 125),
            Some(1),
            "the boulder floor is refused, the ceiling above anchors"
        );
    }

    /// W4-c29: `neonMossBiome`'s classic clamps (`WorldGen.cs:9816-9831`) —
    /// the rock-line clamp rides the ellipse's TOP edge and SETS the drift
    /// to +5.0; the maxY clamp rides the BOTTOM edge and SETS -5.0. A blob
    /// anchored above the rock line is pushed DOWN (the top-edge clamp), so
    /// it paints stone below the rock line, never above it.
    #[test]
    fn w4_c29_the_neon_moss_blob_stays_under_the_rock_line() {
        let mut w = flat_world(2000, 600, 60);
        // The rock line sits at row 330 (flat_world: surface 60, half the
        // remaining height: 60 + (600 - 60) / 2); anchor the blob well ABOVE it.
        let rock = w.rock_layer as i32;
        // The pocket ENDS at the rock line: the blob's top-edge clamp pushes
        // every painted row to `>= rock`. The pocket spans the full width so
        // `SpreadGrass(repeat: true)`'s flood cannot climb the pocket's side
        // walls above the line (a narrow pocket exposes those walls too and
        // the flood climbs them — the C# has the same side effect).
        let width = w.width;
        carve_pocket(&mut w, 0, rock - 80, width, 80);
        neon_moss_biome(&mut w, &mut Rng(0x4E0A), 1000, rock - 60, 520, NEON_MOSS[0]);
        let painted_above = (0..rock).any(|y| {
            (0..w.width).any(|x| {
                w.tile(x, y).is_some_and(|t| t.active() && t.kind == NEON_MOSS[0])
            })
        });
        assert!(!painted_above, "no neon moss above the rock line");
        let painted_below = (rock..w.height).any(|y| {
            (0..w.width).any(|x| {
                w.tile(x, y).is_some_and(|t| t.active() && t.kind == NEON_MOSS[0])
            })
        });
        assert!(painted_below, "the blob painted under the rock line");
    }

    /// W4-c29: the moss pass's arm A reject ledger (`WorldGen.cs:17675-17693`,
    /// inside the `:17641-17674` scan) — a rejected anchor bumps the consecutive-reject streak and
    /// only advances the placed count once the streak passes `maxTilesX`;
    /// an accepted anchor resets the streak. The exclusion is driven through
    /// the PRODUCTION scan ([`neon_anchor_rejected`]) and through `pass_moss`
    /// itself on a `maxTilesX / 2100 == 1` world, so arm A really runs (the
    /// former 600-wide fixture pinned `wanted == 0` and never entered the
    /// loop, while its scan assertion re-implemented the loop in the test).
    #[test]
    fn w4_c29_the_moss_arm_a_ledger_and_dungeon_exclusion() {
        let mut w = flat_world(2100, 900, 60);
        let rock = w.rock_layer;
        // The pass valve holds for (rock 480, water 620, lava 700, hell 800).
        let (water, lava, hell) = (620.0, 700.0, 800);
        // Arm A anchors in [rockLayer + 40, lavaLine - 40) = [520, 660). One
        // open row every ten gives `neonMossBiome` exposed stone to paint in
        // any ellipse the drawn anchor starts.
        let mut row = 525;
        while row < 660 {
            let width = w.width;
            carve_pocket(&mut w, 0, row, width, 1);
            row += 10;
        }
        // A blue dungeon brick inside the 101x101 box rejects the anchor; an
        // empty box accepts it (`:17666` + `Main.tileDungeon`).
        let idx = w.index(1000, 560);
        w.tiles[idx].kind = 41;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        assert!(
            neon_anchor_rejected(&w, 1000, 560),
            "the dungeon brick rejects the anchor"
        );
        assert!(
            !neon_anchor_rejected(&w, 1400, 560),
            "an empty box accepts the anchor"
        );
        let mut rng = Rng(11);
        pass_moss(&mut w, &mut rng, rock, water, lava, hell, None);
        let neon = w
            .tiles
            .iter()
            .filter(|t| t.active() && NEON_MOSS.contains(&t.kind))
            .count();
        assert!(neon > 0, "arm A placed its neon moss biome ({neon})");
    }

    /// W4-c29: arm F walks the map LIVE column-major over `Main.tileMoss`
    /// (`WorldGen.cs:17781-17820`, the set carries 627 `Main.cs:7317`) — a
    /// rainbow-moss 627 tile spreads onto its stone neighbours exactly like
    /// the five classic mosses. The witness drives the production `pass_moss`
    /// (the arm lives inside it); the fixture gives the target's 3x3 box one
    /// air cell (the `spread_grass` enclosure gate refuses a fully-solid box,
    /// `SpreadGrass` `WorldGen.cs:75978-76037`). Row 150 sits above every
    /// other arm's band, so only arm F can paint it.
    #[test]
    fn w4_c29_the_moss_arm_f_sweeps_the_rainbow_moss_live() {
        let mut w = flat_world(600, 900, 60);
        // The rainbow-moss seed in the stone field.
        let idx = w.index(300, 150);
        w.tiles[idx].kind = 627;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        // One air cell inside the left neighbour's 3x3 box.
        let air = w.index(298, 149);
        w.tiles[air].flags &= !FLAG_ACTIVE;
        // The pass valve holds for (rock 480, water 620, lava 700, hell 800).
        let rock = w.rock_layer;
        let mut rng = Rng(0x627);
        pass_moss(&mut w, &mut rng, rock, 620.0, 700.0, 800, None);
        assert!(w.tile(299, 150).is_some_and(|t| t.active() && t.kind == 627),
            "the rainbow moss spread onto the stone neighbour");
        assert_eq!(w.tile(300, 150).unwrap().kind, 627, "the seed survives");
    }

    /// `place_exposed_gem` (`WorldGen.cs:60288-60299`): a free cell with a
    /// solid floor below takes the gem — frameX style*18, frameY a
    /// Next(3)*18 variant. (d105 witness re-pinned to the c29-fidelity
    /// rng-first signature at the batch-O keep-one.)
    #[test]
    fn place_exposed_gem_writes_the_style_and_variant() {
        let mut w = flat_world(200, 600, 60);
        // A free cell at (100, 200) with the stone floor at (100, 201).
        carve_pocket(&mut w, 100, 200, 1, 1);
        let mut rng = Rng(0x1234);
        place_exposed_gem(&mut w, &mut rng, 100, 200, 3);
        let t = w.tile(100, 200).unwrap();
        assert!(t.active() && t.kind == TILE_EXPOSED_GEMS);
        assert_eq!(t.frame_x, 3 * 18);
        assert!(t.frame_y == 0 || t.frame_y == 18 || t.frame_y == 36);
    }

    /// The multi-directional anchor (`:60911-60964`): a free cell with no
    /// solid neighbour refuses (no write, no frame_y draw).
    #[test]
    fn place_exposed_gem_refuses_without_an_anchor() {
        let mut w = flat_world(200, 600, 60);
        // A 3x3 air pocket — the centre cell has no solid neighbour.
        carve_pocket(&mut w, 99, 199, 3, 3);
        let mut rng = Rng(0x1234);
        let mut replay = Rng(0x1234);
        place_exposed_gem(&mut w, &mut rng, 100, 200, 0);
        assert!(!w.tile(100, 200).unwrap().active());
        assert_eq!(rng.next_u32(), replay.next_u32(), "no draw on refusal");
    }

    /// The full pass (`:20891-20931`): the scatter plants gems on the free
    /// underground cells; the weighted styles spread across the bands.
    #[test]
    fn the_random_gems_pass_scatters_the_gems() {
        // Tall enough that `height - 300 > rockLayer` (the real C#
        // `Next(rockLayer, maxTilesY - 300)` band is non-empty): rock 680,
        // y_hi 1000.
        let mut w = flat_world(2000, 1300, 60);
        assert_eq!(w.rock_layer as i32, 680);
        // Carve a large cavern so the scatter has free cells with anchors.
        carve_pocket(&mut w, 400, 800, 1200, 150);
        let mut rng = Rng(0x77);
        let (surface, rock) = (w.world_surface, w.rock_layer);
        pass_random_gems(&mut w, &mut rng, surface, rock);
        let gems = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_EXPOSED_GEMS)
            .count();
        assert!(gems > 0, "the gems scattered ({gems})");
        // Every gem frame is a style multiple of 18 whose frameY sits in the
        // anchor-direction band (`SquareTileFrame` at `WorldGen.cs:60297` ->
        // `TileFrame` case 178 `:86614-86658`: 0/54/108/162 + Next(3)*18).
        for (idx, t) in w.tiles.iter().enumerate() {
            if !(t.active() && t.kind == TILE_EXPOSED_GEMS) {
                continue;
            }
            assert_eq!(t.frame_x % 18, 0);
            let x = (idx % w.width as usize) as i32;
            let y = (idx / w.width as usize) as i32;
            let band = check_and_adjust_multi_directional_tile(&w, x, y).unwrap_or(0) * 54;
            let fy = i32::from(t.frame_y);
            assert!(fy >= band && fy <= band + 36 && fy % 18 == 0,
                "the direction band frame {fy} (band {band})");
        }
        // PORT-ONLY DEVIATION (the pass's sub-vanilla guard): on this synthetic
        // 600-tall world the band is inverted (rockLayer 330 vs
        // maxTilesY - 300 = 300). The C# `genRand.Next(330, 300)`
        // (WorldGen.cs:20899) throws ArgumentOutOfRangeException on the first
        // iteration; the port's guard instead no-ops the whole pass without a
        // draw. This asserts the deviation, not C# parity.
        let mut short = flat_world(2000, 600, 60);
        assert_eq!(short.rock_layer as i32, 330);
        let (short_surface, short_rock) = (short.world_surface, short.rock_layer);
        pass_random_gems(&mut short, &mut Rng(0x77), short_surface, short_rock);
        assert_eq!(
            short
                .tiles
                .iter()
                .filter(|t| t.kind == TILE_EXPOSED_GEMS)
                .count(),
            0,
            "the collapsed band skips the pass"
        );
    }

    /// `place_long_moss` (`WorldGen.cs:60300-60318`): a free cell beside a
    /// solid moss tile takes the long moss (184), frameX 0, frameY a
    /// Next(3)*18 variant.
    #[test]
    fn place_long_moss_grows_beside_the_moss() {
        let mut w = flat_world(200, 600, 60);
        // A moss tile at (100, 200), a free cell at (101, 200).
        let i = w.index(100, 200);
        w.tiles[i].kind = MOSS_TILES[0];
        w.tiles[i].flags |= FLAG_ACTIVE;
        carve_pocket(&mut w, 101, 200, 1, 1);
        let mut rng = Rng(0x42);
        place_long_moss(&mut w, 101, 200, &mut rng);
        let t = w.tile(101, 200).unwrap();
        assert!(t.active() && t.kind == 184);
        // `SquareTileFrame` re-frames the long moss from its neighbours
        // (`TileFrame` case 184, `:86660-86723`): with the moss on the LEFT
        // the frameY lands in the 108..=144 band (`108 + Next(3)*18`).
        assert_eq!(t.frame_x, 0);
        assert!(
            (108..=144).contains(&t.frame_y) && t.frame_y % 18 == 0,
            "the left-side long-moss frame row ({})",
            t.frame_y
        );
    }

    /// The no-moss refusal: a free cell with only stone neighbours stays
    /// empty (no write, no draw).
    #[test]
    fn place_long_moss_refuses_without_moss() {
        let mut w = flat_world(200, 600, 60);
        carve_pocket(&mut w, 100, 200, 1, 1);
        let mut rng = Rng(0x42);
        let mut replay = Rng(0x42);
        place_long_moss(&mut w, 100, 200, &mut rng);
        assert!(!w.tile(100, 200).unwrap().active());
        assert_eq!(rng.next_u32(), replay.next_u32(), "no draw on refusal");
    }

    /// The full pass (`:20932-20979`): the long moss grows on the free
    /// neighbours of the moss tiles.
    #[test]
    fn the_moss_grass_pass_grows_the_long_moss() {
        let mut w = flat_world(400, 600, 60);
        // A moss patch with air around it.
        carve_pocket(&mut w, 100, 200, 60, 40);
        for x in 110..150 {
            for y in 210..230 {
                let i = w.index(x, y);
                w.tiles[i].kind = MOSS_TILES[(x + y) as usize % 5];
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut rng = Rng(0x99);
        pass_moss_grass(&mut w, &mut rng);
        let long_moss = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 184)
            .count();
        assert!(long_moss > 0, "the long moss grew ({long_moss})");
    }

    /// W5-chest-order: `Spread.Spider`'s `hashSet.Add` (`:3643`) ignores its
    /// return — a cell two open neighbours enqueue in one wave is processed
    /// on every visit, and the re-visit re-rolls the decor gates (chest/pot/
    /// egg-sac/pile). The old `if !seen.insert(item) { continue; }` dedup
    /// dropped those draws. The a==b replay pins the tile field AND the
    /// stream state.
    #[test]
    fn w5_chest_order_spread_spider_duplicate_visits_redraw() {
        let build = |seed: u64| {
            let mut w = flat_world(600, 300, 40);
            carve_pocket(&mut w, 290, 110, 30, 30);
            let mut rng = Rng(seed);
            spread_spider(&mut w, &mut rng, 305, 125, 180.0, None);
            (w, rng.0)
        };
        let (wa, sa) = build(0x51DE);
        let (wb, sb) = build(0x51DE);
        assert_eq!(wa.tiles, wb.tiles, "the tile field replays");
        assert_eq!(sa, sb, "the stream state replays");
        assert!(
            wa.tiles.iter().filter(|t| t.wall == WALL_SPIDER).count() > 0,
            "the spider wall painted over the pocket"
        );
    }

    /// W5-chest-order: the web chest lands where the C#'s
    /// `PlaceChest(i-1, num7-1)` puts it (`:36622`) — the port's TOP-LEFT
    /// anchor is `(item.x - 1, item.y - 1)` for the floored empty cell
    /// `item` (whose `num7` is the first solid row below it, `item.y + 1`).
    /// The old `(item.x, item.y)` wrote into the solid floor
    /// (`item.y + 1`) and `place_chest` returned false every time, so the
    /// web chest never appeared. After the fix the style-15 chest (frameX
    /// 540 at its top-left — the two-column `36 * style` grid of
    /// `PlaceChestDirect`, `WorldGen.cs:58451`) gets its floor directly
    /// under the right column `(cx + 1, cy + 2)`.
    ///
    /// Fixture note (W5-chest-order re-pin, TESTREPAIR-02): the chest arm is
    /// `if (SolidTile(item.X, item.Y + 1) && genRand.Next(3) == 0) { if
    /// (genRand.Next(15) == 0) AddBuriedChest(...) ... }`
    /// (`WorldGen.cs:3660-3669`) — a 1/45 gate on every *floored* open cell,
    /// and the very same floor row is the pile seat the rest of the decor
    /// chain consumes (`:3677-3690`), so a seed only offers a handful of
    /// usable floor cells. The `pocket()` fixture is 28×28 = 784 tiles, the
    /// chrome edge of the band the pass accepts (`500 <= countTiles < 3500`,
    /// `:17478-17479`), which left so few gate hits that a 400-seed sweep
    /// could miss the 1/45 draw completely. The sweep now uses a
    /// vanilla-median pocket (54×36 = 1944 tiles, inside the same accepted
    /// band); the assertions below are unchanged and still require the chest
    /// quad and its right-column floor.
    #[test]
    fn w5_chest_order_the_web_chest_lands_on_the_floor() {
        let (px, py, pw, ph) = (300, 120, 54, 36);
        let mut found = false;
        for seed in 0..400u64 {
            let mut w = flat_world(600, 300, 40);
            carve_pocket(&mut w, px, py, pw, ph);
            spread_spider(&mut w, &mut Rng(seed), px + 10, py + 10, 180.0, None);
            // The style-15 web chest's top-left cell: frameX 36*15 = 540,
            // frameY 0 (`PlaceChestDirect`, `WorldGen.cs:58449-58452`).
            let top = w
                .tiles
                .iter()
                .enumerate()
                .find(|(_, t)| t.active() && t.kind == 21 && t.frame_x == 540 && t.frame_y == 0);
            let Some((idx, _)) = top else { continue };
            let cx = (idx % w.width as usize) as i32;
            let cy = (idx / w.width as usize) as i32;
            assert!(
                w.tile(cx + 1, cy + 2).is_some_and(|t| t.active() && TILE_SOLID.has(t.kind)),
                "seed {seed}: the web chest's right column has no floor at ({cx},{cy})"
            );
            for (dx, dy) in [(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
                assert!(
                    w.tile(cx + dx, cy + dy).is_some_and(|t| t.active() && t.kind == 21),
                    "seed {seed}: the web chest quad is incomplete at ({cx},{cy})"
                );
            }
            found = true;
            break;
        }
        assert!(found, "the web chest never placed across the sweep");
    }

    /// c3373: `Spread.Spider` calls
    /// `AddBuriedChest(item.X, item.Y, 939, notNearOtherChests: true, 15,
    /// trySlope: false, 0)` (`WorldGen.cs:3664`). The core's ±2 boulder /
    /// demon-altar 26 / Lihzahrd-altar 237 exclusion (`:36365-36375`) runs on
    /// the scanned rows, and `PlaceChest(i - 1, num7 - 1, type, true, 15)`
    /// (`:36622`) applies `Chest.NearOtherChests(x - 1, y - 1)`
    /// (`:58411`, `Chest.cs:539-553`). Neither gate consumes RNG: the same
    /// seed (identical stream) places the web chest in the plain pocket but
    /// vetoes it when a boulder/altar sits in the scan window or another
    /// basic chest sits inside the 50×16 window.
    #[test]
    fn spread_spider_web_chest_respects_the_boulder_scan_and_near_other_chests() {
        let (px, py, pw, ph) = (300, 120, 54, 36);
        let web_chest_at = |w: &World, x: i32, y: i32| {
            w.tile(x, y)
                .is_some_and(|t| t.active() && t.kind == 21 && t.frame_x == 540 && t.frame_y == 0)
        };
        // Find a seed whose baseline run places the style-15 web chest
        // (top-left `frame_x = 36 * 15 = 540`, `frame_y = 0`).
        let mut found: Option<(u64, i32, i32)> = None;
        for seed in 0..400u64 {
            let mut w = flat_world(600, 300, 40);
            carve_pocket(&mut w, px, py, pw, ph);
            spread_spider(&mut w, &mut Rng(seed), px + 10, py + 10, 180.0, None);
            if let Some((idx, _)) = w.tiles.iter().enumerate().find(|(_, t)| {
                t.active() && t.kind == 21 && t.frame_x == 540 && t.frame_y == 0
            }) {
                let cx = (idx % w.width as usize) as i32;
                let cy = (idx / w.width as usize) as i32;
                found = Some((seed, cx, cy));
                break;
            }
        }
        let (seed, cx, cy) = found.expect("no seed placed a web chest in the sweep");
        // The open seat cell is `item = (cx + 1, cy + 1)` (the chest's
        // top-left is `(item.0 - 1, item.1 - 1)`); `num7 = item.1 + 1`.
        let item_x = cx + 1;
        let item_y = cy + 1;
        let floor_row = item_y + 1;

        // Sanity: the baseline seed places the chest at (cx, cy).
        let mut base = flat_world(600, 300, 40);
        carve_pocket(&mut base, px, py, pw, ph);
        spread_spider(&mut base, &mut Rng(seed), px + 10, py + 10, 180.0, None);
        assert!(web_chest_at(&base, cx, cy), "the baseline seed places the chest");

        // Floor-row scan (`k = num7 = floor_row`): a Lihzahrd altar 237 is
        // inside `k - 2..=k + 2` of the floor row but outside the open seat
        // row's `item_y - 2..=item_y + 2` scan — only the floor row's 5×5
        // scan catches it.
        let mut altar237 = flat_world(600, 300, 40);
        carve_pocket(&mut altar237, px, py, pw, ph);
        let a = altar237.index(item_x, floor_row + 2);
        assert!(altar237.tiles[a].active(), "the veto seat starts as solid stone");
        altar237.tiles[a].kind = 237;
        spread_spider(&mut altar237, &mut Rng(seed), px + 10, py + 10, 180.0, None);
        assert!(
            !web_chest_at(&altar237, cx, cy),
            "the Lihzahrd-altar 5×5 scan vetoes the web chest"
        );

        // Demon altar 26 inside the scan window (below the floor, never read
        // as a seat).
        let mut altar26 = flat_world(600, 300, 40);
        carve_pocket(&mut altar26, px, py, pw, ph);
        let d = altar26.index(item_x + 2, floor_row + 1);
        assert!(altar26.tiles[d].active(), "the veto seat starts as solid stone");
        altar26.tiles[d].kind = 26;
        spread_spider(&mut altar26, &mut Rng(seed), px + 10, py + 10, 180.0, None);
        assert!(
            !web_chest_at(&altar26, cx, cy),
            "the demon-altar 5×5 scan vetoes the web chest"
        );

        // `notNearOtherChests: true` (`WorldGen.cs:58411`): an existing
        // basic chest inside the 50×16 window around
        // `(item.X - 2, item.Y - 1)` refuses the web chest.
        let mut near = flat_world(600, 300, 40);
        carve_pocket(&mut near, px, py, pw, ph);
        let n = near.index(item_x + 10, floor_row + 1);
        assert!(near.tiles[n].active(), "the near-chest seat starts as stone");
        near.tiles[n].kind = 21;
        near.tiles[n].flags |= FLAG_ACTIVE;
        spread_spider(&mut near, &mut Rng(seed), px + 10, py + 10, 180.0, None);
        assert!(
            !web_chest_at(&near, cx, cy),
            "Chest.NearOtherChests vetoes the web chest"
        );
    }

    /// Remix moss-pass arms (`WorldGen.cs:17612-17616`, `:17648-17655`):
    /// the anchor draws the classic x first and then overwrites it inside the
    /// central 0.3w..0.7w band (two draws), and the arm A rejection set is
    /// the remix flavour (`60/161/147/25/203` + dungeon, not 70).
    #[test]
    fn remix_moss_anchor_redraws_and_uses_the_remix_reject_set() {
        use crate::seeds::SeedFlags;
        let remix = SeedFlags::from(SeedFlags::REMIX);
        let mut r = Rng(0x4E0A);
        let _classic = r.range(100, 1900);
        let expected = r.range(600, 1400);
        let mut got = Rng(0x4E0A);
        assert_eq!(neon_moss_x(&mut got, 2000, remix), expected);
        assert_eq!(got.0, r.0, "remix consumes the classic + redraw pair");
        let mut w = flat_world(600, 300, 40);
        let idx = w.index(300, 150);
        w.tiles[idx].kind = 25;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        w.seeds = remix;
        assert!(neon_anchor_rejected(&w, 300, 150), "ebonstone rejects on remix");
        let mut w2 = flat_world(600, 300, 40);
        let idx2 = w2.index(300, 150);
        w2.tiles[idx2].kind = 70;
        w2.tiles[idx2].flags |= FLAG_ACTIVE;
        w2.seeds = remix;
        assert!(
            !neon_anchor_rejected(&w2, 300, 150),
            "mushroom grass is not a remix reject"
        );
    }

    /// First seed whose errorWorld style shuffle (`WorldGen.cs:36402-36430`)
    /// for `chestStyle 15` draws `Next(2) == 0`, `Next(3) == 0`,
    /// `Next(52) == style` — the shuffle's exact draw prefix.
    fn error_world_shuffle_seed(style: i32) -> u64 {
        for seed in 1u64..=200_000 {
            let mut r = Rng(seed);
            if r.range(0, 2) == 0 && r.range(0, 3) == 0 && r.range(0, 52) == style {
                return seed;
            }
        }
        panic!("no seed reaches shuffle style {style}");
    }

    /// A06-0061 / `WorldGen.cs:36322-36379,36402`: `AddBuriedChest`'s early
    /// vetoes (anyShimmer, larva 231, remix centre band, ±2 boulder/altar) are
    /// `return false` BEFORE the errorWorld style shuffle, so a vetoed spider
    /// chest attempt consumes no RNG at all. The old inline copy drew
    /// `Next(2)`/`Next(3)`/`Next(52)` first and desynced the pass stream.
    #[test]
    fn a06_0061_spider_chest_early_veto_skips_shuffle_draws() {
        use crate::seeds::MicroSeedFlags;
        let (px, py, pw, ph) = (300, 120, 54, 36);
        // Last open row of the 54×36 pocket: seat y = 155, floor row y = 156.
        let (sx, sy) = (330, 155);

        // 1) anyShimmer on the open seat row (`:36322-36325`): aborts, no draw.
        let mut w = flat_world(600, 300, 40);
        carve_pocket(&mut w, px, py, pw, ph);
        w.micro_seeds |= MicroSeedFlags::ERROR_WORLD;
        {
            let t = w.tile_mut(sx, sy).unwrap();
            t.liquid = 255;
            t.set_liquid_kind(crate::tile::LiquidKind::Shimmer);
        }
        let mut rng = Rng(0xE770);
        let before = rng.peek();
        place_spider_chest(&mut w, &mut rng, sx, sy, None);
        assert_eq!(rng.peek(), before, "the shimmer veto must not draw");
        assert!(
            !w.tile(sx - 1, sy - 1).unwrap().active(),
            "no chest placed on a shimmer seat"
        );

        // 2) ±2 boulder/altar exclusion on the floor row (`:36365-36375`): a
        // demon altar 26 beside the floor is caught before the shuffle.
        let mut w2 = flat_world(600, 300, 40);
        carve_pocket(&mut w2, px, py, pw, ph);
        w2.micro_seeds |= MicroSeedFlags::ERROR_WORLD;
        let a = w2.index(sx + 2, sy + 3);
        w2.tiles[a].kind = 26;
        w2.tiles[a].flags |= FLAG_ACTIVE;
        let mut rng2 = Rng(0xE771);
        let before2 = rng2.peek();
        place_spider_chest(&mut w2, &mut rng2, sx, sy, None);
        assert_eq!(rng2.peek(), before2, "the altar veto must not draw");
        assert!(!w2.tile(sx - 1, sy - 1).unwrap().active());
    }

    /// A06-0062 / `WorldGen.cs:36550-36566`: an errorWorld-shuffled spider
    /// chest whose resolved style is 12 resets to plain style 0 (`num9 = 0`,
    /// `num10 = 0`, `flag = true`) when the wall at `(i-1, num7-1)` is not
    /// living-wood 244; the stock event carries the argument `chestStyle 15`
    /// separately from the resolved style 0 and the plain-wood loot gate.
    #[test]
    fn a06_0062_spider_chest_style12_resets_to_plain_wood() {
        use super::super::chest_stock::{ChestSiteEvent, ChestStockHook, WorldGenRand};
        use crate::seeds::MicroSeedFlags;
        let (sx, sy) = (330, 155);
        let seed = error_world_shuffle_seed(12);
        let mut w = flat_world(600, 300, 40);
        carve_pocket(&mut w, 300, 120, 54, 36);
        w.micro_seeds |= MicroSeedFlags::ERROR_WORLD;
        assert_ne!(w.tile(sx - 1, sy).unwrap().wall, 244, "probe must miss 244");
        let mut seen: Option<(i32, i32, u16, u16, Option<bool>)> = None;
        {
            let mut hook = |ev: &ChestSiteEvent,
                            _rng: &mut dyn WorldGenRand|
             -> Vec<crate::save::ChestItem> {
                seen = Some((
                    ev.chest_style,
                    ev.resolved_style,
                    ev.chest_tile_type,
                    ev.main_item,
                    ev.plain_wood,
                ));
                Vec::new()
            };
            let hook_ref: &mut ChestStockHook<'_> = &mut hook;
            place_spider_chest(&mut w, &mut Rng(seed), sx, sy, Some(hook_ref));
        }
        let t = w.tile(sx - 1, sy - 1).unwrap();
        assert!(t.active() && t.kind == 21, "style-0 wooden chest placed");
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "plain style-0 frame");
        assert_eq!(
            seen,
            Some((15, 0, 21, 0, Some(true))),
            "argument 15 / resolved 0 / main 0 / plain-wood loot gate"
        );
        assert_eq!(w.chests.len(), 1, "stock hook recorded one chest");
    }

    /// A06-0063 / `WorldGen.cs:36617-36621`: `noTrapsWorldGen` turns a shuffled
    /// style-1 spider chest into the mahogany 467 / style-4 chest; the stock
    /// event still carries the argument `chestStyle 15`, resolved style 4 and
    /// the preset main 939.
    #[test]
    fn a06_0063_spider_chest_no_traps_style1_swaps_to_467_style4() {
        use super::super::chest_stock::{ChestSiteEvent, ChestStockHook, WorldGenRand};
        use crate::seeds::{MicroSeedFlags, SeedFlags};
        let (sx, sy) = (330, 155);
        let seed = error_world_shuffle_seed(1);
        let mut w = flat_world(600, 300, 40);
        carve_pocket(&mut w, 300, 120, 54, 36);
        w.micro_seeds |= MicroSeedFlags::ERROR_WORLD;
        w.seeds |= SeedFlags::NO_TRAPS;
        let mut seen: Option<(i32, i32, u16, u16, Option<bool>)> = None;
        {
            let mut hook = |ev: &ChestSiteEvent,
                            _rng: &mut dyn WorldGenRand|
             -> Vec<crate::save::ChestItem> {
                seen = Some((
                    ev.chest_style,
                    ev.resolved_style,
                    ev.chest_tile_type,
                    ev.main_item,
                    ev.plain_wood,
                ));
                Vec::new()
            };
            let hook_ref: &mut ChestStockHook<'_> = &mut hook;
            place_spider_chest(&mut w, &mut Rng(seed), sx, sy, Some(hook_ref));
        }
        let t = w.tile(sx - 1, sy - 1).unwrap();
        assert!(t.active(), "the mahogany chest is active");
        assert_eq!(t.kind, 467, "noTraps retypes the chest to mahogany 467");
        assert_eq!(
            (t.frame_x, t.frame_y),
            (36 * 4, 0),
            "style-4 mahogany frame at the top-left"
        );
        assert_eq!(
            seen,
            Some((15, 4, 467, 939, Some(false))),
            "argument 15 kept; resolved style 4; preset main 939"
        );
    }

    /// A5 C0666 — `WorldGen.PlacePot`'s seat gate (`WorldGen.cs:54632`)
    /// reads the live `Main.tileSolid[type]`: a live-false floor
    /// (484/481-483/659/162/232/56/...) refuses the pot and consumes no
    /// `Next(3)` variant draw; 379 stays behind the pass-local `bubble_solid`.
    #[test]
    fn a5_c0666_place_pot_seat_reads_live_tile_solid() {
        let mut w = flat_world(300, 200, 40);
        carve_pocket(&mut w, 100, 100, 40, 20);
        for x in [110, 111] {
            let i = w.index(x, 120);
            w.tiles[i].kind = 484; // boot-solid RollingCactus
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        assert!(TILE_SOLID.has(484), "boot table keeps 484 solid");
        let mut rng = Rng(3);
        let mut replay = Rng(3);
        w.tile_solid_484 = false;
        assert!(!place_pot(&mut w, &mut rng, 110, 119, 19));
        assert!(!w.tile(110, 119).unwrap().active(), "no pot written");
        assert_eq!(rng.0, replay.0, "refused seat consumes no Next(3) draw");
        w.tile_solid_484 = true;
        assert!(place_pot(&mut w, &mut rng, 110, 119, 19));
        assert_eq!(w.tile(110, 119).unwrap().kind, TILE_POT);
        // 379: the live slot is true here; the Spider Caves pass-local
        // window (`bubble_solid = false`) is what refuses the bubble seat.
        let mut w2 = flat_world(300, 200, 40);
        carve_pocket(&mut w2, 100, 100, 40, 20);
        for x in [110, 111] {
            let i = w2.index(x, 120);
            w2.tiles[i].kind = 379;
            w2.tiles[i].flags |= FLAG_ACTIVE;
        }
        assert!(w2.tile_solid_379);
        let mut rng2 = Rng(3);
        assert!(!place_pot_bubble(&mut w2, &mut rng2, 110, 119, 19, false));
        assert!(place_pot_bubble(&mut w2, &mut rng2, 110, 119, 19, true));
    }
}
