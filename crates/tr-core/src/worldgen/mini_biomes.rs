//! The micro-biomes — the shape-level ports of the `GameContent/Biomes`
//! micro classes: `CaveHouseBiome` (the underground cabins), `CampsiteBiome`
//! (the desert campsites), `SpikePitBiome` (the jungle spike pits),
//! `EnchantedSwordBiome` (the sword shrines), `MahoganyTreeBiome` (the
//! jungle's living mahogany trees — S1-K-2 wave A, the faithful port) and
//! `MiningExplosivesBiome` (the wired ore-vein traps — S1-K-2 wave B, the
//! faithful port) and `DeadMansChestBiome` (the trapped gold chests —
//! W4-c29, the faithful port).
//!
//! Source map (line numbers into `decompiled/Terraria/GameContent/Biomes/`):
//! - `UndergroundHousesAndBuriedChests` (`WorldGen.cs:17080-17238`): the
//!   four `WorldGenRange` counts (`CaveHouseCount` 35-40 ×WorldArea,
//!   `UnderworldChestCount` 10-15 ×WorldWidth, `CaveChestCount` 35-40
//!   ×WorldArea, `AdditionalDesertHouseCount` 2 ×WorldArea), the
//!   cave-chest / underworld-chest / cave-house / desert-house loops, and
//!   the `num5 = 10000` retry budget (`mini_biomes.rs::pass_cave_houses`)
//! - `CaveHouseBiome.Place` (`:36-63`): the `InWorld`/25-tile chest
//!   exclusion, the `HouseUtils.CreateBuilder` room — the port carves the
//!   per-family framed rooms (FindRoom's solid extents, the CreateRooms
//!   chain, the copied chest) in the underground dirt/stone band
//! - `CampsiteBiome.Place` (`:9-55`): the disc `Next(6, 10)` radius, the
//!   solid-count gate, the tile 196 + `Next(4)` (the tent) replacing the
//!   sand family {53, 396, 397, 404}
//! - `SpikePitBiome.Place` (`:10-57`): the stone (1) pit — the 4+4+4
//!   shrinking circles offset down, the blob blotches, the inner clear and
//!   the spike-rim chains (48); the origin loop is `AddSpikeCaves`
//!   (`WorldGen.cs:24348-24411`) — the 3/5/7+`Next(2)` count, the
//!   `countTiles(jungle: false, lavaOk: true)` `[500, 3500)` gate with the
//!   `maxTilesX / 2` retry budget and the `shroomCount > 1` rule
//! - `EnchantedSwordBiome.Place` (`:19-113`): the 0/1 tile-scan gate (the
//!   1250 air/dirt cells in the 50×50 box; 625 under `errorWorld`), the
//!   55/105-tile depth gate, the no-sand check (errorWorld exempt), the
//!   1-wide shaft down to the shrine chamber; the port places the shaft +
//!   the chamber, the 3×2 framed sword 187/186 (`PlaceTile` → `Place3x2`,
//!   styles 17/15) and the `ActionGrass` 3/73 `PlaceTile` arms (the
//!   breakable item drop = the follow-up)
//! - `MahoganyTreeBiome.Place` (`:11-93`, S1-K-2 wave A): the faithful
//!   port — the floor/ceiling finds, the mud-dominance scanner gate, the
//!   sine-swayed trunk, the `ShapeBranch`/`ShapeRoot` walks, the blotched
//!   leaf canopies and the style-10 jungle chest; the pass block is
//!   `WorldGen.cs:21278-21297` (the `LivingTreeCount` config roll)
//! - `MiningExplosivesBiome.Place` (`:10-83`, S1-K-2 wave B): the faithful
//!   port — the solid/spider-wall vetoes, the `SelectRandom` tier-ore pick,
//!   the direction double + side/down finds, the `ShapeRunner(10, 20)`
//!   blotched scan with the half-solid gate, the 30×20 `CanPlace` box, the
//!   ore fill + the `Circle(5)` hollow, the 141 explosives / 411 detonator
//!   pair and the `WireLine` red run; the pass block is
//!   `WorldGen.cs:21233-21274` (the `ExplosiveTrapCount` config roll)
//! - `ThinIceBiome.Place` (`:9-34`, S1-K-2 wave C): the faithful port —
//!   the 50×50 tile-scan gate (snow 147 must outnumber mud 59 and
//!   dirt+stone {0,1} — active cells only — hive 225 vetoes), the
//!   shrinking blotched 162
//!   (`BreakableIce`) circles stepping down, the liquid-pocket clear;
//!   the pass block is `WorldGen.cs:21110-21143` (the `ThinIcePatchCount`
//!   config roll, the 1001-failure give-up). The snow-dominance gate is
//!   dead in the port's compact terrain (the snow band is one 147 row +
//!   the 161 ice shell — ANALYSIS), so the pass places nothing on a
//!   generated world until the faithful `Generate Ice Biome` pass lands.
//!
//! Deviations (ANALYSIS "Micro-biomes (M1.4-WGEN-8)"): the
//! `HouseBuilder.Place` chain (stairs/doors/platforms/support beams/
//! priority tool/fill rooms/age room/chests/biome tool/paint seed houses +
//! Wood's tenth-anniversary rainbowify) is ported from
//! `HouseBuilder.cs:390-410` and the seven `*HouseBuilder.AgeRoom`
//! overrides; the sword item drop is the follow-up; the structure-map
//! exclusions are the per-pass neighbour scans (and the spike-pit /
//! sword-shrine passes take their protected list through the
//! `*_protected` entry points — the pipeline wiring is a cross-file
//! one-liner).

use super::place_helpers::{
    place_2x1, place_2x2, place_2x3_wall, place_2x_x, place_3x2, place_3x2_wall, place_3x3,
    place_3x3_wall, place_3x4, place_6x4_wall,
};
use super::spider_gem_moss::{place_small_pile, place_tight};
use super::structures::place_chest_kind;
use crate::tile::{FLAG_ACTIVE, Tile};
use crate::world::World;
use std::collections::BTreeSet;

/// `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`) — the same fold the
/// `evil` pass's copy carries (out-of-bounds reads as not solid: the C#
/// index throw is caught and returns false, `:70889-70892`; no
/// `tileSolidTop`, no half-brick, no slope).
pub(crate) fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    // `A06-0015`: live `Main.tileSolid` (190/192/481-483/484/659 windows at
    // the MicroBiomes/TrackGenerator call sites).
    t.active()
        && world.tile_solid_live(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// The walls the port's terrain pre-lays under every solid row below
/// `top + 2` (`terrain.rs::fill_terrain`: dirt 2 / stone 1, plus sandstone
/// 187 / hardened sand 216): the deviation counterpart of the C#'s
/// `wall == 0` in passes before Cave Walls (same set as
/// `spider_gem_moss.rs::BASELINE_WALLS`).
const BASELINE_WALLS: [u16; 4] = [
    super::WALL_STONE,
    super::WALL_DIRT,
    super::WALL_SANDSTONE,
    216,
];

/// C# `tile.wall != 0` with the port's pre-laid baseline walls read as wall 0
/// (mirrors `spider_gem_moss.rs::has_real_wall`; C0151).
fn has_real_wall(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.wall != 0 && !BASELINE_WALLS.contains(&t.wall)
}

fn active_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `Actions.ClearWall(frameNeighbors: true)` (`Actions.cs:171-185` →
/// `WorldUtils.ClearWall`, `WorldUtils.cs:67-77`): wall 0, then
/// `WorldGen.SquareWallFrame` on the four neighbours only (no centre call).
/// `Framing.WallFrame` has no generatingWorld guard, so each neighbour reframe
/// draws its centre reset roll on the pass stream (A06-0016).
fn clear_wall_action_neighbors(world: &mut World, rng: &mut super::Rng, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        t.wall = 0;
    }
    crate::framing::reframe_walls_area_with_rng(world, x + 1, y, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x - 1, y, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x, y + 1, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x, y - 1, 1, true, &mut rng.0);
}

/// `Actions.PlaceWall(type)` (`Actions.cs:524-549`, default `neighbors: true`):
/// the wall write, then `WorldGen.SquareWallFrame` for the cell and its four
/// neighbours (five 3×3 wall reframes with the centre reset roll on the pass
/// stream — A06-0016; the `wall_variety.rs::place_wall_skip` precedent). The
/// tile half of `SquareTileFrame` stays deferred under generatingWorld.
fn place_wall_action(world: &mut World, rng: &mut super::Rng, x: i32, y: i32, wall: u16) {
    if let Some(t) = world.tile_mut(x, y) {
        t.wall = wall;
    }
    crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x + 1, y, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x - 1, y, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x, y - 1, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x, y + 1, 1, true, &mut rng.0);
}

/// `HouseBuilder.PlaceEmptyRooms`'s interior chain (`HouseBuilder.cs:417`):
/// `Actions.ClearTile` → `WorldUtils.ClearTile` → `Tile.ClearTile`
/// (`Actions.cs:155-169`, `Tile.cs:123-128`: slope/half-brick cleared,
/// active/inActive off — the stale kind, frames, paint, coating, wall, wall
/// frames and liquid survive), then `Actions.PlaceWall(WallType)`
/// (`Actions.cs:538-545`: the wall write + five `SquareWallFrame` calls;
/// A06-0016 — the centre reset roll rides the pass stream).
fn clear(world: &mut World, x: i32, y: i32, wall: u16, rng: &mut super::Rng) {
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.clear_tile();
    t.wall = wall;
    crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x + 1, y, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x - 1, y, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x, y - 1, 1, true, &mut rng.0);
    crate::framing::reframe_walls_area_with_rng(world, x, y + 1, 1, true, &mut rng.0);
}

/// `Actions.SetTileKeepWall` (`Actions.cs:272-307`) and `WorldGen.PlaceTile`'s
/// default arm (`WorldGen.cs:60070-60073`): both wipe the tile's OWN state
/// before the kind write — `Tile.Clear(Tile | TilePaint | Slope)` zeroes the
/// frames, the paint, the slope and the half-brick — and both keep the wall
/// (`SetTileKeepWall` restores it, `PlaceTile` never clears it).
/// `SetTileKeepWall`'s `Clear(~(Wiring | Actuator))` (`Tile.cs:744-790`) also
/// clears the Glow coating (`fullbrightBlock`), the liquid kind and the wall
/// frames when the saved wall is 0 (`Actions.cs:289-300`). `PlaceTile` keeps
/// the liquid, but every `PlaceTile`/`ActionGrass` site here writes a cell an
/// earlier shape already drained; the one other site (`ActionVines`,
/// `ActionVines.cs:21-29`) writes into a cell already found inactive. The
/// `Actions.SetTile` sites do NOT ride this helper — they go through
/// [`set_tile_clear`] (`Tile.Clear(~(Wiring | Actuator))`, `Actions.cs:203-236`).
fn put(world: &mut World, x: i32, y: i32, kind: u16) {
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    // `Tile.Clear(~(TileDataType.Wiring | TileDataType.Actuator))`
    // (`Actions.cs:292`, `Tile.cs:744-790`): Slope clears the half-brick and
    // the slope (`:773-777`), TilePaint clears the block paint and the Glow
    // coating (`:759-762`), Liquid clears the liquid and its kind (`:767-772`),
    // Wall zeroes the wall frames (`:753-758`) and they are restored only
    // when the saved wall is non-zero (`Actions.cs:295-300`).
    t.flags &= !(crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
    t.clear_liquid_kind();
    t.kind = kind;
    t.flags |= FLAG_ACTIVE;
    t.frame_x = 0;
    t.frame_y = 0;
    t.meta = 0;
    t.liquid = 0;
    if t.wall == 0 {
        t.wall_frame = 0;
    }
    // `Clear(~(Wiring | Actuator))` also runs `ClearBlockPaintAndCoating`
    // and `ClearWallPaintAndCoating` (`Tile.cs:759-766`, `:904-916`): the
    // block Echo coating and the wall paint/Glow/Echo coating live in
    // `World::extras` bit 0x20 and bits 0x1F/0x40/0x80.
    world.set_extras_at(i, 0);
}

/// `Actions.SetTileKeepWall` (`Actions.cs:272-307`): saves the wall and the
/// wall frames, `Tile.Clear(~(Wiring | Actuator))` (every component except
/// the wiring/actuator bits, so the wall is cleared too), writes the kind
/// active and restores the wall + frames when the saved wall was non-zero.
/// Framing (`setSelfFrames`) rides the deferred post-pass framer.
fn set_tile_keep_wall(world: &mut World, x: i32, y: i32, kind: u16) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    let wall = t.wall;
    let wall_frame = t.wall_frame;
    let keep = t.flags & (crate::tile::FLAG_ACTUATOR | crate::tile::FLAG_INACTIVE);
    *t = Tile::default();
    t.kind = kind;
    t.flags = FLAG_ACTIVE | keep;
    if wall > 0 {
        t.wall = wall;
        t.wall_frame = wall_frame;
    }
    // `Clear(~(Wiring | Actuator))` clears the block Echo coating and the
    // wall paint/Glow/Echo coating (`Tile.cs:759-766`, `:904-916`), stored
    // in `World::extras` in the port.
    let idx = world.index(x, y);
    world.set_extras_at(idx, 0);
}

/// `Shapes.Circle` (`Shapes.cs:9-50`): the row walk — for each row the
/// half-width is `min(hr, (int)sqrt((hr+1)^2 - ((hr/vr)*(dy))^2))`.
fn for_circle(mut f: impl FnMut(i32, i32), ox: i32, oy: i32, hr: i32, vr: i32) {
    let num = (hr + 1) * (hr + 1);
    for y in (oy - vr)..=(oy + vr) {
        let t = (hr as f64) / (vr as f64) * ((y - oy) as f64);
        let hw = hr.min(((num as f64) - t * t).sqrt() as i32);
        for x in (ox - hw)..=(ox + hw) {
            f(x, y);
        }
    }
}

/// `Shapes.Slime` (`Shapes.cs:92-144`): the top half down to the origin, then
/// the squashed lower cap.
fn for_slime(
    mut f: impl FnMut(i32, i32),
    ox: i32,
    oy: i32,
    radius: i32,
    x_scale: f64,
    y_scale: f64,
) {
    let num = radius as f64;
    let num2 = (radius + 1) * (radius + 1);
    for y in (oy - (num * y_scale) as i32)..=oy {
        let t = ((y - oy) as f64) / y_scale;
        let hw = ((radius as f64 * x_scale)
            .min(x_scale * ((num2 as f64) - t * t).sqrt())) as i32;
        for x in (ox - hw)..=(ox + hw) {
            f(x, y);
        }
    }
    for y in (oy + 1)..=(oy + (num * y_scale * 0.5) as i32 - 1) {
        let t = ((y - oy) as f64) * (2.0 / y_scale);
        let hw = ((radius as f64 * x_scale)
            .min(x_scale * ((num2 as f64) - t * t).sqrt())) as i32;
        for x in (ox - hw)..=(ox + hw) {
            f(x, y);
        }
    }
}

/// `Shapes.Mound` (`Shapes.cs:200-229`): the half-ellipse from the origin up.
fn for_mound(mut f: impl FnMut(i32, i32), ox: i32, oy: i32, half_width: i32, height: i32) {
    let num = half_width as f64;
    for i in -half_width..=half_width {
        let n = (height as f64)
            .min((-((height + 1) as f64) / (num * num)) * ((i as f64) + num) * ((i as f64) - num));
        let n = n as i32;
        for j in 0..n {
            f(ox + i, oy - j);
        }
    }
}

/// `Modifiers.Blotches` (`Modifiers.cs:92-152`): two `NextDouble` per cell,
/// then — when blotted — the four `Next` blob offsets. The callback receives
/// every resulting cell (the `Output`/chain target).
#[allow(clippy::too_many_arguments)]
fn blotches(
    rng: &mut crate::worldgen::Rng,
    x: i32,
    y: i32,
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
    chance: f64,
    mut f: impl FnMut(i32, i32),
) {
    rng.next_f64();
    if rng.next_f64() < chance {
        let i0 = rng.range(1 - min_x, 1);
        let i1 = rng.range(0, max_x);
        let j0 = rng.range(1 - min_y, 1);
        let j1 = rng.range(0, max_y);
        for i in i0..=i1 {
            for j in j0..=j1 {
                f(x + i, y + j);
            }
        }
    } else {
        f(x, y);
    }
}

/// `Modifiers.IsTouching(true, kind)` — any of the 8 neighbours is active
/// with `kind`.
fn touching_kind(world: &World, x: i32, y: i32, diagonals: bool, kinds: &[u16]) -> bool {
    for (dx, dy) in neighbour_dirs(diagonals) {
        if world
            .tile(x + dx, y + dy)
            .is_some_and(|t| t.active() && kinds.contains(&t.kind))
        {
            return true;
        }
    }
    false
}

/// `Modifiers.IsTouchingAir(useDiagonals)`.
fn touching_air(world: &World, x: i32, y: i32, diagonals: bool) -> bool {
    neighbour_dirs(diagonals)
        .iter()
        .any(|(dx, dy)| world.tile(x + dx, y + dy).is_none_or(|t| !t.active()))
}

fn neighbour_dirs(diagonals: bool) -> &'static [(i32, i32)] {
    const EDGE: [(i32, i32); 4] = [(0, -1), (1, 0), (-1, 0), (0, 1)];
    const DIAG: [(i32, i32); 8] = [
        (0, -1),
        (1, 0),
        (-1, 0),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    if diagonals {
        &DIAG
    } else {
        &EDGE
    }
}

/// `Main.tileDungeon` (`Main.cs:7992-7997`).
const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];

fn set_liquid(world: &mut World, x: i32, y: i32, kind: crate::tile::LiquidKind, value: u8) {
    if let Some(t) = world.tile_mut(x, y) {
        t.set_liquid_kind(kind);
        t.liquid = value;
    }
}

/// M5-SEED-2 `SecretSeed.GenerateBiggerAbandonedHouses`
/// (`WorldGen.cs:423-437`): `biggerAbandonedHouses` makes every cave house a
/// big one; the vanilla fallback is a 1-in-3 roll and only under
/// `errorWorld`:
///
/// ```text
/// if (!SecretSeed.biggerAbandonedHouses.Enabled) {
///     if (SecretSeed.errorWorld.Enabled) return WorldGen.genRand.Next(3) == 0;
///     return false;
/// }
/// return true;
/// ```
///
/// The property is read afresh at every site — the pass's depth clamp
/// (`WorldGen.cs:17179`), `HouseUtils.CreateRooms` (`:88`) and the
/// support-beam search (`HouseBuilder.cs:639`) — so the `errorWorld` arm
/// spends a NEW `Next(3)` per read, exactly like the C#. A classic world
/// (neither flag) draws nothing, so its stream is untouched.
fn bigger_abandoned_houses(world: &World, rng: &mut super::Rng) -> bool {
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::BIGGER_ABANDONED_HOUSES)
    {
        return true;
    }
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD)
    {
        return rng.next_max(3) == 0;
    }
    false
}

/// `HouseUtils.GetMaxPossibleRoomsInABigAbandonedHouse` (`HouseUtils.cs:40-47`):
/// 30 rooms under `errorWorld`, 7 otherwise. The pass body multiplies it by 10
/// for the bigger-house depth clamp (`WorldGen.cs:17188`).
fn max_possible_rooms(world: &World) -> i32 {
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD)
    {
        30
    } else {
        7
    }
}

/// `HouseUtils`'s seven house families (`HouseType.cs`): the material sets the
/// `*HouseBuilder` constructors assign (`WoodHouseBuilder.cs:9-24`,
/// `IceHouseBuilder.cs:10-25`, `JungleHouseBuilder.cs:10-25`,
/// `DesertHouseBuilder.cs:10-25`, `GraniteHouseBuilder.cs:10-25`,
/// `MarbleHouseBuilder.cs:10-25`, `MushroomHouseBuilder.cs:9-24`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum HouseType {
    Wood,
    Desert,
    Granite,
    Ice,
    Jungle,
    Marble,
    Mushroom,
}

impl HouseType {
    /// `(TileType, WallType, ChestStyle)` — the three fields this pass writes.
    fn materials(self) -> (u16, u16, i32) {
        match self {
            HouseType::Wood => (30, 27, 1),
            HouseType::Desert => (396, 187, 10),
            HouseType::Granite => (369, 181, 50),
            HouseType::Ice => (321, 149, 11),
            HouseType::Jungle => (158, 42, 8),
            HouseType::Marble => (357, 179, 51),
            HouseType::Mushroom => (190, 74, 32),
        }
    }

    /// `CaveHouseBiome.ApplyConfigurationToBuilder` (`CaveHouseBiome.cs:65-91`).
    fn chest_chance_key(self) -> &'static str {
        match self {
            HouseType::Wood => "GoldChestChance",
            HouseType::Desert => "DesertChestChance",
            HouseType::Granite => "GraniteChestChance",
            HouseType::Ice => "IceChestChance",
            HouseType::Jungle => "JungleChestChance",
            HouseType::Marble => "MarbleChestChance",
            HouseType::Mushroom => "MushroomChestChance",
        }
    }

    fn slot(self) -> usize {
        match self {
            HouseType::Wood => 0,
            HouseType::Desert => 1,
            HouseType::Granite => 2,
            HouseType::Ice => 3,
            HouseType::Jungle => 4,
            HouseType::Marble => 5,
            HouseType::Mushroom => 6,
        }
    }
}

/// The full `*HouseBuilder` constructor material/style state
/// (`WoodHouseBuilder.cs:12-25`, `DesertHouseBuilder.cs:13-26`,
/// `IceHouseBuilder.cs:13-24`, `JungleHouseBuilder.cs:13-24`,
/// `GraniteHouseBuilder.cs:12-23`, `MarbleHouseBuilder.cs:12-23`,
/// `MushroomHouseBuilder.cs:12-22`) plus the `HouseBuilder.cs` conversions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HouseMaterials {
    tile_type: u16,
    wall_type: u16,
    chest_style: i32,
    uses_containers2: bool,
    beam_type: u16,
    beam_paint: u8,
    platform_style: i32,
    door_style: i32,
    table_style: i32,
    uses_tables2: bool,
    workbench_style: i32,
    piano_style: i32,
    bookcase_style: i32,
}

/// The `*HouseBuilder` constructor material chain
/// (`WoodHouseBuilder.cs:12-25`, `DesertHouseBuilder.cs:13-26`,
/// `IceHouseBuilder.cs:13-24`, `JungleHouseBuilder.cs:13-24`): the family
/// `(TileType, WallType, ChestStyle)` and styles, then, for
/// Wood/Desert/Ice/Jungle, `HouseBuilder.PotentiallyConvertToSeedHouse`
/// (`HouseBuilder.cs:126-375`), and for Wood
/// `PotentiallyConvertToRainbowBrick` (`:93-112`) +
/// `PotentiallyConvertToRainbowMossBlock` (`:82-91`). Granite/Marble/Mushroom
/// call none of the three (no draws). `HouseUtils.CreateBuilder`
/// (`HouseUtils.cs:27-37`) runs the constructor after `AreRoomsValid`.
fn house_builder_materials(
    world: &World,
    house: HouseType,
    rng: &mut super::Rng,
) -> HouseMaterials {
    let (mut tile_type, mut wall_type, mut chest_style) = house.materials();
    // `HouseBuilder.UsesContainers2` (`HouseBuilder.cs:52`): default false;
    // `DesertHouseBuilder` sets it true before `PotentiallyConvertToSeedHouse`
    // (`DesertHouseBuilder.cs:25-26`), and the seed-house table flips it per
    // converted tile type (`HouseBuilder.cs:278/294` true for 562/563,
    // `:310/326/342/358` false for 229/188/193/197; 145/146 leave it as is).
    let mut uses_containers2 = house == HouseType::Desert;
    let mut beam_type: u16 = match house {
        HouseType::Wood => 124,
        HouseType::Desert => 577,
        HouseType::Granite => 576,
        HouseType::Ice => 574,
        HouseType::Jungle => 575,
        HouseType::Marble => 561,
        HouseType::Mushroom => 578,
    };
    let mut beam_paint: u8 = 0;
    let mut platform_style: i32 = match house {
        HouseType::Wood => 0,
        HouseType::Desert => 42,
        HouseType::Granite => 28,
        HouseType::Ice => 19,
        HouseType::Jungle => 2,
        HouseType::Marble => 29,
        HouseType::Mushroom => 18,
    };
    let mut door_style: i32 = match house {
        HouseType::Wood => 0,
        HouseType::Desert => 43,
        HouseType::Granite => 34,
        HouseType::Ice => 30,
        HouseType::Jungle => 2,
        HouseType::Marble => 35,
        HouseType::Mushroom => 6,
    };
    let mut table_style: i32 = match house {
        HouseType::Wood => 0,
        HouseType::Desert => 7,
        HouseType::Granite => 33,
        HouseType::Ice => 28,
        HouseType::Jungle => 2,
        HouseType::Marble => 34,
        HouseType::Mushroom => 27,
    };
    let mut uses_tables2 = house == HouseType::Desert;
    let mut workbench_style: i32 = match house {
        HouseType::Wood => 0,
        HouseType::Desert => 39,
        HouseType::Granite => 29,
        HouseType::Ice => 23,
        HouseType::Jungle => 2,
        HouseType::Marble => 30,
        HouseType::Mushroom => 7,
    };
    let mut piano_style: i32 = match house {
        HouseType::Wood => 0,
        HouseType::Desert => 38,
        HouseType::Granite => 28,
        HouseType::Ice => 23,
        HouseType::Jungle => 2,
        HouseType::Marble => 29,
        HouseType::Mushroom => 22,
    };
    let mut bookcase_style: i32 = match house {
        HouseType::Wood => 0,
        HouseType::Desert => 39,
        HouseType::Granite => 30,
        HouseType::Ice => 25,
        HouseType::Jungle => 12,
        HouseType::Marble => 31,
        HouseType::Mushroom => 24,
    };
    if matches!(
        house,
        HouseType::Wood | HouseType::Desert | HouseType::Ice | HouseType::Jungle
    ) {
        if world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD)
        {
            // `HouseBuilder.cs:130-136`: the seven furniture-style rolls
            // (`PlatformStyle`, `DoorStyle`, `TableStyle`, `WorkbenchStyle`,
            // `PianoStyle`, `BookcaseStyle`, `ChairStyle` — the chair style
            // has no consumer in the port but the draw is kept).
            platform_style = rng.next_max(49);
            door_style = rng.next_max(49);
            table_style = rng.next_max(35);
            workbench_style = rng.next_max(44);
            piano_style = rng.next_max(39);
            bookcase_style = rng.next_max(40);
            let _ = rng.next_max(44);
            // `:137-220`: `switch (genRand.Next(20))` — `default` is 159/43.
            let roll = rng.next_max(20);
            let (t, w) = match roll {
                1 => (422, 225),
                2 => (194, 75),
                3 => (541, 318),
                4 => (137, 147),
                5 => (48, 245),
                6 => (370, 182),
                7 => (140, 33),
                8 => (347, 174),
                9 => (508, 243),
                10 => (507, 242),
                11 => (546, 167),
                12 => (329, 169),
                13 => (326, 136),
                14 => (327, 137),
                15 => (345, 172),
                16 => (708, 347),
                17 => (501, 238),
                18 => (272, 225),
                19 => (421, 225),
                _ => (159, 43),
            };
            tile_type = t;
            wall_type = w;
            if roll == 3 {
                platform_style = 48;
            }
        } else if (rng.next_f64() as f32) <= 0.4f32 {
            // `HouseBuilder.cs:224-227`: `NextFloat()` is `(float)NextDouble()`
            // (`Utils.cs:1225-1228`); the roll returns above 0.4.
            let wood = house == HouseType::Wood;
            let desert = house == HouseType::Desert;
            let jungle = house == HouseType::Jungle;
            let ice = house == HouseType::Ice;
            let bees = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
            let tenth = world
                .seeds
                .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
            let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
            let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
            let good = world
                .seeds
                .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY);
            let mut list: Vec<u16> = Vec::new();
            // `:233-238`: Jungle + notTheBees + tenthAnniversary.
            if jungle && bees && tenth {
                list.extend_from_slice(&[562, 563, 229]);
            }
            // `:239-249`: Wood/Ice + drunk + tenthAnniversary.
            if (wood || ice) && drunk && tenth {
                if ice {
                    list.push(197);
                } else {
                    list.push(193);
                }
            }
            // `:250-254`: Ice + worldIsFrozen `Next(3) == 0`.
            if ice
                && world
                    .micro_seeds
                    .contains(crate::seeds::MicroSeedFlags::WORLD_IS_FROZEN)
                && rng.next_max(3) == 0
            {
                list.extend_from_slice(&[145, 146]);
            }
            // `:255-258`: Desert + remix + getGoodWorld.
            if desert && remix && good {
                list.push(188);
            }
            // `:259-373`: `list[genRand.Next(list.Count)]` then the per-tile
            // `TileType`/`WallType`/styles table.
            if !list.is_empty() {
                let num = list[rng.next_max(list.len() as i32) as usize];
                match num {
                    562 => {
                        tile_type = 562;
                        wall_type = 312;
                        beam_type = 575;
                        beam_paint = 16;
                        platform_style = 44;
                        door_style = 45;
                        table_style = 8;
                        uses_tables2 = true;
                        workbench_style = 40;
                        piano_style = 39;
                        bookcase_style = 40;
                        chest_style = 11;
                        uses_containers2 = true;
                    }
                    563 => {
                        tile_type = 563;
                        wall_type = 313;
                        beam_type = 575;
                        beam_paint = 16;
                        platform_style = 44;
                        door_style = 45;
                        table_style = 8;
                        uses_tables2 = true;
                        workbench_style = 40;
                        piano_style = 39;
                        bookcase_style = 40;
                        chest_style = 11;
                        uses_containers2 = true;
                    }
                    229 => {
                        tile_type = 229;
                        wall_type = 86;
                        beam_type = 575;
                        beam_paint = 15;
                        platform_style = 24;
                        door_style = 22;
                        table_style = 19;
                        uses_tables2 = false;
                        workbench_style = 19;
                        piano_style = 9;
                        bookcase_style = 9;
                        chest_style = 29;
                        uses_containers2 = false;
                    }
                    188 => {
                        tile_type = 188;
                        wall_type = 72;
                        beam_type = 124;
                        beam_paint = 17;
                        platform_style = 25;
                        door_style = 4;
                        table_style = 30;
                        uses_tables2 = false;
                        workbench_style = 5;
                        piano_style = 17;
                        bookcase_style = 6;
                        chest_style = 42;
                        uses_containers2 = false;
                    }
                    193 => {
                        tile_type = 193;
                        wall_type = 76;
                        beam_type = 124;
                        beam_paint = 19;
                        platform_style = 20;
                        door_style = 31;
                        table_style = 29;
                        uses_tables2 = false;
                        workbench_style = 8;
                        piano_style = 24;
                        bookcase_style = 26;
                        chest_style = 34;
                        uses_containers2 = false;
                    }
                    197 => {
                        tile_type = 197;
                        wall_type = 76;
                        beam_type = 574;
                        beam_paint = 26;
                        platform_style = 20;
                        door_style = 31;
                        table_style = 29;
                        uses_tables2 = false;
                        workbench_style = 8;
                        piano_style = 24;
                        bookcase_style = 26;
                        chest_style = 34;
                        uses_containers2 = false;
                    }
                    145 => {
                        tile_type = 145;
                        wall_type = 29;
                        beam_type = 574;
                        beam_paint = 26;
                    }
                    146 => {
                        tile_type = 146;
                        wall_type = 30;
                        beam_type = 574;
                        beam_paint = 26;
                    }
                    _ => {}
                }
            }
        }
    }
    if house == HouseType::Wood {
        // `HouseBuilder.PotentiallyConvertToRainbowBrick` (`:93-112`): tenth
        // anniversary only, then `Next(7)` under getGoodWorld else `Next(2)`.
        if world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        {
            if world
                .seeds
                .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY)
            {
                if rng.next_max(7) == 0 {
                    tile_type = 160;
                    wall_type = 44;
                }
            } else if rng.next_max(2) == 0 {
                tile_type = 160;
                wall_type = 44;
            }
        }
        // `HouseBuilder.PotentiallyConvertToRainbowMossBlock` (`:82-91`):
        // `rainbowStuff.Enabled && genRand.Next(2) == 0` — also rewrites the
        // platform/door styles (`:88-89`).
        if world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::RAINBOW_STUFF)
            && rng.next_max(2) == 0
        {
            tile_type = 692;
            wall_type = 346;
            platform_style = 43;
            door_style = 44;
        }
    }
    HouseMaterials {
        tile_type,
        wall_type,
        chest_style,
        uses_containers2,
        beam_type,
        beam_paint,
        platform_style,
        door_style,
        table_style,
        uses_tables2,
        workbench_style,
        piano_style,
        bookcase_style,
    }
}

/// The seven `CaveHouseBiome` chest chances (`CaveHouseBiome.cs:13-32`), read
/// once per pass from the embedded configuration (all seven are `1.0` in the
/// shipped file, so the gate only ever spends its `NextDouble`).
#[derive(Clone, Copy)]
struct HouseChestChances([f64; 7]);

impl HouseChestChances {
    fn load() -> HouseChestChances {
        let config = super::config::WorldGenConfig::parse();
        let biome = config.biome("CaveHouseBiome");
        let mut out = [0.0; 7];
        for ty in [
            HouseType::Wood,
            HouseType::Desert,
            HouseType::Granite,
            HouseType::Ice,
            HouseType::Jungle,
            HouseType::Marble,
            HouseType::Mushroom,
        ] {
            out[ty.slot()] = biome
                .as_ref()
                .and_then(|b| b.get_f64(ty.chest_chance_key()))
                .unwrap_or(0.0);
        }
        HouseChestChances(out)
    }

    fn get(self, ty: HouseType) -> f64 {
        self.0[ty.slot()]
    }
}

/// `HouseUtils.AreRoomLocationsValid` (`HouseUtils.cs:220-234`):
/// `WorldGen.InWorld(room, 10)` (`WorldGen.cs:9649-9660`, `>=` on the far
/// edges) and the `maxTilesY - 220` depth bound.
fn room_locations_valid(world: &World, room: (i32, i32, i32, i32)) -> bool {
    let (rx, ry, rw, rh) = room;
    if rx < 10 || ry < 10 || rx + rw >= world.width - 10 || ry + rh >= world.height - 10 {
        return false;
    }
    ry + rh <= world.height - 220
}

/// `HouseUtils.GetHouseType` (`HouseUtils.cs:236-262`): the
/// `Actions.TileScanner(0, 59, 147, 1, 161, 53, 396, 397, 368, 367, 60, 70)`
/// over the room inflated by 10 (active tiles only), then the seven weighted
/// scores; the first maximum wins (the C# loop's strict `<` keeps ties).
fn house_type(world: &World, rooms: &[(i32, i32, i32, i32)]) -> HouseType {
    const KINDS: [u16; 12] = [0, 59, 147, 1, 161, 53, 396, 397, 368, 367, 60, 70];
    let mut counts = [0i32; 12];
    for &(rx, ry, rw, rh) in rooms {
        for x in (rx - 10)..(rx + rw + 10) {
            for y in (ry - 10)..(ry + rh + 10) {
                if let Some(t) = world.tile(x, y) {
                    if t.active() {
                        if let Some(slot) = KINDS.iter().position(|&k| k == t.kind) {
                            counts[slot] += 1;
                        }
                    }
                }
            }
        }
    }
    let count = |kind: u16| counts[KINDS.iter().position(|&k| k == kind).unwrap()];
    let scores = [
        (HouseType::Wood, count(0) + count(1)),
        (HouseType::Jungle, count(59) + count(60) * 10),
        (HouseType::Mushroom, count(59) + count(70) * 10),
        (HouseType::Ice, count(147) + count(161)),
        (HouseType::Desert, count(397) + count(396) + count(53)),
        (HouseType::Granite, count(368)),
        (HouseType::Marble, count(367)),
    ];
    let mut best = scores[0];
    for &candidate in &scores[1..] {
        if best.1 < candidate.1 {
            best = candidate;
        }
    }
    best.0
}

/// `Searches.Up(max)` + `Conditions.IsSolid` (`Searches.cs:73-93`).
fn find_up_solid(world: &World, x: i32, y: i32, max: i32) -> Option<i32> {
    for i in 0..max {
        if is_solid_condition(world, x, y - i) {
            return Some(y - i);
        }
    }
    None
}

/// `HouseUtils.FindRoom` (`HouseUtils.cs:118-154`): the Left/Right(25)
/// solid extents from the ground origin (defaulting to origin.X ± 25), the
/// `Clamp(…, 15, 30)` width selection and the Up(10) height
/// (`Clamp(max(...), 8, 12)`), then `room.Y -= height`. No RNG.
fn find_room(world: &World, origin: (i32, i32)) -> (i32, i32, i32, i32) {
    let (ox, oy) = origin;
    let left = find_side_solid(world, ox, oy, 25, -1).unwrap_or(ox - 25);
    let right = find_side_solid(world, ox, oy, 25, 1).unwrap_or(ox + 25);
    let (rx, rw);
    if ox - left > right - ox {
        rx = left;
        rw = (right - left).clamp(15, 30);
    } else {
        rw = (right - left).clamp(15, 30);
        rx = right - rw;
    }
    let up_left = find_up_solid(world, left, oy, 10).unwrap_or(oy - 10);
    let up_right = find_up_solid(world, right, oy, 10).unwrap_or(oy - 10);
    let h = (oy - up_left).max(oy - up_right).clamp(8, 12);
    (rx, oy - h, rw, h)
}

/// `HouseUtils.FindRoom_BigAbandonedHouses` (`HouseUtils.cs:156-210`): the
/// same Left/Right(25) extents, the `Next(2)` side pick, the random
/// `Next(15, 31)` width / `Next(8, 13)` height rolls and the room-to-room
/// edge joins against `last`.
fn find_room_big(
    world: &World,
    origin: (i32, i32),
    last: (i32, i32, i32, i32),
    rng: &mut super::Rng,
) -> (i32, i32, i32, i32) {
    let (ox, oy) = origin;
    let mut left = find_side_solid(world, ox, oy, 25, -1).unwrap_or(ox - 25);
    let mut right = find_side_solid(world, ox, oy, 25, 1).unwrap_or(ox + 25);
    let (mut x0, w);
    if rng.next_max(2) == 0 {
        if left < last.0 {
            left = last.0;
        }
        w = rng.range(15, 31);
        x0 = left;
        if x0 <= 10 {
            x0 = 10;
        }
        if x0 + w >= world.width - 10 {
            x0 = world.width - 10 - w;
        }
    } else {
        if right > last.0 + last.2 {
            right = last.0 + last.2;
        }
        w = rng.range(15, 31);
        x0 = right - w;
        if x0 <= 10 {
            x0 = 10;
        }
        if x0 + w >= world.width - 10 {
            x0 = world.width - 10 - w;
        }
    }
    let h = rng.range(8, 13);
    (x0, oy - h, w, h)
}

/// `HouseUtils.GetRoomSolidPrecentage` (`HouseUtils.cs:212-218`): the
/// `Shapes.Rectangle` + `Modifiers.IsSolid` + `Actions.Count` ratio over the
/// room. `Modifiers.IsSolid` (`Modifiers.cs:551-561`) is `active &&
/// WorldGen.SolidOrSlopedTile` (`WorldGen.cs:70745-70770`) — `tileSolid`
/// minus `tileSolidTop` and the actuated-inactive tiles — not the raw
/// `Conditions.IsSolid` table.
fn room_solid_percentage(world: &World, room: (i32, i32, i32, i32)) -> f64 {
    let (rx, ry, rw, rh) = room;
    let mut n = 0i32;
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if solid_or_sloped(world, x, y) {
                n += 1;
            }
        }
    }
    (n as f64) / (rw * rh) as f64
}

/// `HouseUtils.CreateRooms` (`HouseUtils.cs:86-116`): the ground room, the
/// two chained finds and the two `NextDouble() > solid% + 0.2` gates; the
/// `+3` Y shifts land after the solid-percentage scans. Returns `Rooms`.
fn create_rooms(
    world: &World,
    origin: (i32, i32),
    rng: &mut super::Rng,
) -> Vec<(i32, i32, i32, i32)> {
    let mut item = find_room(world, origin);
    let center_x = item.0 + item.2 / 2;
    let mut rect = find_room(world, (center_x, item.1 + 1));
    let mut rect2 = find_room(world, (center_x, item.1 + item.3 + 10));
    rect2.1 = item.1 + item.3 - 1;
    let solid1 = room_solid_percentage(world, rect);
    let solid2 = room_solid_percentage(world, rect2);
    item.1 += 3;
    rect.1 += 3;
    rect2.1 += 3;
    let mut list = Vec::new();
    if rng.next_f64() > solid1 + 0.2 {
        list.push(rect);
    }
    list.push(item);
    if rng.next_f64() > solid2 + 0.2 {
        list.push(rect2);
    }
    list
}

/// `HouseUtils.GetRandomizedRoomCountInABigAbandonedHouse`
/// (`HouseUtils.cs:49-57`): 7 rooms (or `Next(7, 31)` under `errorWorld`)
/// minus a fresh `Next(4)`; the `Next(4)` draw is unconditional.
fn get_randomized_room_count(world: &World, rng: &mut super::Rng) -> i32 {
    let num = if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD)
    {
        rng.range(7, 31)
    } else {
        7
    };
    (num - rng.next_max(4)).max(0)
}

/// `HouseUtils.CreateRooms_BigAbandonedHouses` (`HouseUtils.cs:59-84`): the
/// ground room and then `GetRandomizedRoomCount…` chained
/// `FindRoom_BigAbandonedHouses` rooms (the first ground room is NOT in the
/// list). The C# `+3` loop (`:78-82`) copies `list[j]` into a local
/// `Rectangle` (a struct) and shifts the copy, so the list elements are
/// returned UNCHANGED — a no-op that is not ported.
fn create_rooms_big(
    world: &World,
    origin: (i32, i32),
    rng: &mut super::Rng,
) -> Vec<(i32, i32, i32, i32)> {
    let mut last = find_room(world, origin);
    let count = get_randomized_room_count(world, rng);
    if count == 0 {
        return Vec::new();
    }
    let mut list = Vec::new();
    for _ in 0..count {
        let rect = find_room_big(world, (last.0 + last.2 / 2, last.1 + 1), last, rng);
        list.push(rect);
        last = rect;
    }
    list
}

/// `HouseBuilder`'s constructor room sort (`HouseBuilder.cs:73-74`):
/// `list.Sort((lhs, rhs) => lhs.Top.CompareTo(rhs.Top))` — the rooms are
/// ordered by their top `Y` (top-to-bottom). The port uses the stable
/// `sort_by_key` (the C# introsort tie order is not observable in the
/// generation RNG: equal tops are rare and only room iteration order differs).
fn sort_rooms_by_top(rooms: &mut [(i32, i32, i32, i32)]) {
    rooms.sort_by_key(|r| r.1);
}

/// `HouseUtils.BlacklistedTiles` (`HouseUtils.cs:11`):
/// `CreateBoolSet(true, 225, 41, 43, 44, 226, 203, 112, 25, 151, 21, 467)` —
/// every tile passes except these eleven.
const HOUSE_BLACKLISTED: [u16; 11] = [225, 41, 43, 44, 226, 203, 112, 25, 151, 21, 467];

/// `HouseUtils.BeelistedTiles` (`HouseUtils.cs:13`):
/// `CreateBoolSet(true, 41, 43, 44, 226, 203, 112, 25, 151, 21, 467)` — the
/// same ten-entry veto list WITHOUT the hive 225 (`WorldGen.notTheBees`).
const HOUSE_BEELISTED: [u16; 10] = [41, 43, 44, 226, 203, 112, 25, 151, 21, 467];

/// `StructureMap.CanPlace(room, BlacklistedTiles | BeelistedTiles, 5)`
/// (`HouseUtils.cs:272-282`, `StructureMap.cs:24-56`) — the bounds gate, the
/// padding-5 protected-rect scan and the blacklisted tile sweep over the same
/// padded box. `WorldGen.notTheBees` selects `BeelistedTiles` (225 allowed).
fn house_room_can_place(
    world: &World,
    room: (i32, i32, i32, i32),
    protected: &[(i32, i32, i32, i32)],
) -> bool {
    let (rx, ry, rw, rh) = room;
    if rx < 0 || ry < 0 || rx + rw > world.width - 1 || ry + rh > world.height - 1 {
        return false;
    }
    let (bx, by, bw, bh) = (rx - 5, ry - 5, rw + 10, rh + 10);
    for &(px, py, pw, ph) in protected {
        if bx < px + pw && bx + bw > px && by < py + ph && by + bh > py {
            return false;
        }
    }
    // `HouseUtils.cs:272-282`: `WorldGen.notTheBees ? BeelistedTiles : BlacklistedTiles`.
    let blacklisted: &[u16] = if world
        .seeds
        .contains(crate::seeds::SeedFlags::NOT_THE_BEES)
    {
        &HOUSE_BEELISTED
    } else {
        &HOUSE_BLACKLISTED
    };
    for x in bx..(bx + bw) {
        for y in by..(by + bh) {
            if world
                .tile(x, y)
                .is_some_and(|t| t.active() && blacklisted.contains(&t.kind))
            {
                return false;
            }
        }
    }
    true
}

/// `WoodHouseBuilder.AgeRoom` (`WoodHouseBuilder.cs:28-38`): the three
/// `WorldUtils.Gen` sweeps. Every cell spends the `Modifiers.Dither` draw
/// first, and a passing cell runs `Blotches(2, 2)` (two draws, then the four
/// blob ranges) before the wall/tile test — so the draw order is load-bearing.
fn age_room(
    world: &mut World,
    room: (i32, i32, i32, i32),
    wall_type: u16,
    rng: &mut super::Rng,
) {
    /// `HouseBuilder.SkipTilesDuringWallAging` (`HouseBuilder.cs:22`).
    const SKIP_TILES: [u16; 5] = [245, 246, 240, 241, 242];
    let (rx, ry, rw, rh) = room;
    // `:30-34`: the dirt speckles — `Dither()` (0.5) + `Blotches(2, 2)` +
    // `IsEmpty` + `SetTile(51)`.
    if rw > 1 && rh > 1 {
        for _ in 0..(rw * rh / 16) {
            let px = rng.range(1, rw - 1) + rx;
            let py = rng.range(1, rh - 1) + ry;
            // `Shapes.Rectangle(2, 2)` is x-major (`Shapes.cs:167-169`), so
            // the cells draw in (x, y) = (0,0), (0,1), (1,0), (1,1) order.
            for (dx, dy) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let (x, y) = (px + dx, py + dy);
                if rng.next_f64() >= 0.5 {
                    blotches(rng, x, y, 2, 2, 2, 2, 0.3, |bx, by| {
                        if !active_at(world, bx, by) {
                            set_tile_clear(world, bx, by, 51);
                        }
                    });
                }
            }
        }
    }
    // `:36`: `Dither(0.85)` + `Blotches()` + `OnlyWalls(WallType)` +
    // `SkipTiles(245, 246, 240, 241, 242)`, then `ClearWall` below the
    // surface (`room.Y > worldSurface`) or `PlaceWall(2)` above it.
    let clear_walls = (ry as f64) > world.world_surface;
    // `Shapes.Rectangle` walks x-major (`Shapes.cs:167-169`) — the per-cell
    // Dither/Blotches draws therefore follow the column order.
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            // `Modifiers.Dither(0.85)` PASSES when `NextDouble() >= 0.85`
            // (`Modifiers.cs:632-636`), so a small draw skips the cell.
            if rng.next_f64() < 0.85 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::new();
            blotches(rng, x, y, 2, 2, 2, 2, 0.3, |bx, by| cells.push((bx, by)));
            for (bx, by) in cells {
                let Some(t) = world.tile(bx, by) else {
                    continue;
                };
                if t.wall != wall_type {
                    continue;
                }
                if t.active() && SKIP_TILES.contains(&t.kind) {
                    continue;
                }
                if clear_walls {
                    // `Actions.ClearWall(frameNeighbors: true)` (`Actions.cs:171-185`).
                    clear_wall_action_neighbors(world, rng, bx, by);
                } else {
                    // `Actions.PlaceWall(2)` (`Actions.cs:524-549`).
                    place_wall_action(world, rng, bx, by, 2);
                }
            }
        }
    }
    // `:37`: `Dither(0.95)` + `OnlyTiles(30, 321, 158)` + `ClearTile`.
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            // Dither(0.95) passes when `NextDouble() >= 0.95` (5 %), so the
            // small draw skips the cell — the same `>=` reading as `:36`.
            if rng.next_f64() < 0.95 {
                continue;
            }
            if world
                .tile(x, y)
                .is_some_and(|t| t.active() && matches!(t.kind, 30 | 321 | 158))
            {
                clear_tile_keep(world, x, y);
            }
        }
    }
}

/// The per-`CaveHouseBiome` builder context (`HouseBuilderContext.cs:3-8` +
/// `GenVars.extraBastStatueCount/Max`, `GenVars.cs:162-164`): it lives across
/// every house of one `UndergroundHousesAndBuriedChests` pass.
#[derive(Default)]
struct HouseContext {
    sharpener_count: i32,
    extractinator_count: i32,
    extra_bast_statue_count: i32,
    extra_bast_statue_max: i32,
}

/// `HouseBuilder.AgeRoom` dispatch: Wood's base implementation plus the six
/// `*HouseBuilder.AgeRoom` overrides (`IceHouseBuilder.cs:27-33`,
/// `DesertHouseBuilder.cs:29-35`, `JungleHouseBuilder.cs:27-33`,
/// `GraniteHouseBuilder.cs:26-32`, `MarbleHouseBuilder.cs:26-32`,
/// `MushroomHouseBuilder.cs:25-31`). `tile_type`/`wall_type` are the
/// constructor-converted `TileType`/`WallType` fields the overrides read.
fn age_room_for(
    world: &mut World,
    room: (i32, i32, i32, i32),
    house: HouseType,
    tile_type: u16,
    wall_type: u16,
    rng: &mut super::Rng,
) {
    match house {
        HouseType::Wood => age_room(world, room, wall_type, rng),
        HouseType::Desert => age_room_desert(world, room, tile_type, wall_type, rng),
        HouseType::Granite => age_room_granite(world, room, tile_type, rng),
        HouseType::Ice => age_room_ice(world, room, tile_type, rng),
        HouseType::Jungle => age_room_jungle(world, room, tile_type, rng),
        HouseType::Marble => age_room_marble(world, room, tile_type, rng),
        HouseType::Mushroom => age_room_mushroom(world, room, tile_type, rng),
    }
}

/// `IceHouseBuilder.AgeRoom` (`IceHouseBuilder.cs:27-33`):
/// 1. `Dither(0.6)` → `Blotches(2, 0.6)` → `OnlyTiles(TileType)` →
///    `SetTileKeepWall(161)` → `Dither(0.8)` → `SetTileKeepWall(147)`;
/// 2. the two 1-row stalactite sweeps (`Dither()` → `OnlyTiles(161)` →
///    `Offset(0, 1)` → `ActionStalagtite` = `WorldGen.PlaceTight`);
/// 3. `Dither(0.85)` → `Blotches(2, 0.8)` → `SkipTiles(245,246,240,241,242)`
///    → `ClearWall` below the surface else `PlaceWall(40)`.
fn age_room_ice(
    world: &mut World,
    room: (i32, i32, i32, i32),
    tile_type: u16,
    rng: &mut super::Rng,
) {
    let (rx, ry, rw, rh) = room;
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.6 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::with_capacity(4);
            blotches(rng, x, y, 2, 2, 2, 2, 0.6, |bx, by| cells.push((bx, by)));
            for (bx, by) in cells {
                if world
                    .tile(bx, by)
                    .is_some_and(|t| t.active() && t.kind == tile_type)
                {
                    set_tile_keep_wall(world, bx, by, 161);
                    if rng.next_f64() >= 0.8 {
                        set_tile_keep_wall(world, bx, by, 147);
                    }
                }
            }
        }
    }
    for x in (rx + 1)..(rx + rw - 1) {
        if rng.next_f64() < 0.5 {
            continue;
        }
        if world
            .tile(x, ry)
            .is_some_and(|t| t.active() && t.kind == 161)
        {
            place_tight(world, rng, x, ry + 1, false);
        }
    }
    let bottom = ry + rh - 1;
    for x in (rx + 1)..(rx + rw - 1) {
        if rng.next_f64() < 0.5 {
            continue;
        }
        if world
            .tile(x, bottom)
            .is_some_and(|t| t.active() && t.kind == 161)
        {
            place_tight(world, rng, x, bottom + 1, false);
        }
    }
    const SKIP: [u16; 5] = [245, 246, 240, 241, 242];
    let clear_walls = (ry as f64) > world.world_surface;
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.85 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::new();
            blotches(rng, x, y, 2, 2, 2, 2, 0.8, |bx, by| {
                if skip_tiles(world, bx, by, &SKIP) {
                    cells.push((bx, by));
                }
            });
            for (bx, by) in cells {
                if clear_walls {
                    // `Actions.ClearWall(frameNeighbors: true)` (`Actions.cs:171-185`).
                    clear_wall_action_neighbors(world, rng, bx, by);
                } else {
                    // `Actions.PlaceWall(40)` (`Actions.cs:524-549`).
                    place_wall_action(world, rng, bx, by, 40);
                }
            }
        }
    }
}

/// `DesertHouseBuilder.AgeRoom` (`DesertHouseBuilder.cs:29-35`):
/// 1. `Dither(0.8)` → `Blotches(2, 0.2)` → `OnlyTiles(TileType)` →
///    `SetTileKeepWall(396)` → `Dither()` → `SetTileKeepWall(397)`;
/// 2. the two stalactite sweeps (`Dither()` → `OnlyTiles(397, 396)` →
///    `Offset(0, 1)` → `ActionStalagtite`);
/// 3. `Dither(0.8)` → `Blotches()` → `OnlyWalls(WallType)` → `PlaceWall(216)`.
fn age_room_desert(
    world: &mut World,
    room: (i32, i32, i32, i32),
    tile_type: u16,
    wall_type: u16,
    rng: &mut super::Rng,
) {
    let (rx, ry, rw, rh) = room;
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.8 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::with_capacity(4);
            blotches(rng, x, y, 2, 2, 2, 2, 0.2, |bx, by| cells.push((bx, by)));
            for (bx, by) in cells {
                if world
                    .tile(bx, by)
                    .is_some_and(|t| t.active() && t.kind == tile_type)
                {
                    set_tile_keep_wall(world, bx, by, 396);
                    if rng.next_f64() >= 0.5 {
                        set_tile_keep_wall(world, bx, by, 397);
                    }
                }
            }
        }
    }
    for x in (rx + 1)..(rx + rw - 1) {
        if rng.next_f64() < 0.5 {
            continue;
        }
        if world
            .tile(x, ry)
            .is_some_and(|t| t.active() && matches!(t.kind, 397 | 396))
        {
            place_tight(world, rng, x, ry + 1, false);
        }
    }
    let bottom = ry + rh - 1;
    for x in (rx + 1)..(rx + rw - 1) {
        if rng.next_f64() < 0.5 {
            continue;
        }
        if world
            .tile(x, bottom)
            .is_some_and(|t| t.active() && matches!(t.kind, 397 | 396))
        {
            place_tight(world, rng, x, bottom + 1, false);
        }
    }
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.8 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::new();
            blotches(rng, x, y, 2, 2, 2, 2, 0.3, |bx, by| {
                if world.tile(bx, by).is_some_and(|t| t.wall == wall_type) {
                    cells.push((bx, by));
                }
            });
            for (bx, by) in cells {
                // `DesertHouseBuilder.cs:34`: `Actions.PlaceWall(216)`.
                place_wall_action(world, rng, bx, by, 216);
            }
        }
    }
}

/// `JungleHouseBuilder.AgeRoom` (`JungleHouseBuilder.cs:27-33`):
/// 1. `Dither(0.6)` → `Blotches(2, 0.6)` → `OnlyTiles(TileType)` →
///    `SetTileKeepWall(60)` → `Dither(0.8)` → `SetTileKeepWall(59)`;
/// 2. the two vine sweeps (`Dither()` → `OnlyTiles(60)` → `Offset(0, 1)` →
///    `IsEmpty` → `ActionVines(3, room.Height, 62)`);
/// 3. `Dither(0.85)` → `Blotches()` → `PlaceWall(64)`.
fn age_room_jungle(
    world: &mut World,
    room: (i32, i32, i32, i32),
    tile_type: u16,
    rng: &mut super::Rng,
) {
    let (rx, ry, rw, rh) = room;
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.6 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::with_capacity(4);
            blotches(rng, x, y, 2, 2, 2, 2, 0.6, |bx, by| cells.push((bx, by)));
            for (bx, by) in cells {
                if world
                    .tile(bx, by)
                    .is_some_and(|t| t.active() && t.kind == tile_type)
                {
                    set_tile_keep_wall(world, bx, by, 60);
                    if rng.next_f64() >= 0.8 {
                        set_tile_keep_wall(world, bx, by, 59);
                    }
                }
            }
        }
    }
    for &row in &[ry, ry + rh - 1] {
        for x in (rx + 1)..(rx + rw - 1) {
            if rng.next_f64() < 0.5 {
                continue;
            }
            if world
                .tile(x, row)
                .is_some_and(|t| t.active() && t.kind == 60)
            {
                let y = row + 1;
                if !world.tile(x, y).is_some_and(|t| t.active()) {
                    // `ActionVines.cs:23-33`: `Next(3, room.Height + 1)`,
                    // then the active-cell walk writing type 62 + active.
                    let len = rng.range(3, rh + 1);
                    let mut i = 0;
                    while i < len && !world.tile(x, y + i).is_some_and(|t| t.active()) {
                        if let Some(t) = world.tile_mut(x, y + i) {
                            t.kind = 62;
                            t.flags |= FLAG_ACTIVE;
                        }
                        i += 1;
                    }
                }
            }
        }
    }
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.85 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::new();
            blotches(rng, x, y, 2, 2, 2, 2, 0.3, |bx, by| {
                if world.tile(bx, by).is_some() {
                    cells.push((bx, by));
                }
            });
            for (bx, by) in cells {
                // `JungleHouseBuilder.cs:32`: `Actions.PlaceWall(64)`.
                place_wall_action(world, rng, bx, by, 64);
            }
        }
    }
}

/// `GraniteHouseBuilder.AgeRoom` (`GraniteHouseBuilder.cs:26-32`):
/// 1. `Dither(0.6)` → `Blotches(2, 0.6)` → `OnlyTiles(TileType)` →
///    `SetTileKeepWall(368)`;
/// 2. the two `Dither(0.8)` → `OnlyTiles(368)` → `Offset(0, 1)` →
///    `ActionStalagtite` sweeps;
/// 3. `Dither(0.85)` → `Blotches()` → `PlaceWall(180)`.
fn age_room_granite(
    world: &mut World,
    room: (i32, i32, i32, i32),
    tile_type: u16,
    rng: &mut super::Rng,
) {
    let (rx, ry, rw, rh) = room;
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.6 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::with_capacity(4);
            blotches(rng, x, y, 2, 2, 2, 2, 0.6, |bx, by| cells.push((bx, by)));
            for (bx, by) in cells {
                if world
                    .tile(bx, by)
                    .is_some_and(|t| t.active() && t.kind == tile_type)
                {
                    set_tile_keep_wall(world, bx, by, 368);
                }
            }
        }
    }
    for &row in &[ry, ry + rh - 1] {
        for x in (rx + 1)..(rx + rw - 1) {
            if rng.next_f64() < 0.8 {
                continue;
            }
            if world
                .tile(x, row)
                .is_some_and(|t| t.active() && t.kind == 368)
            {
                place_tight(world, rng, x, row + 1, false);
            }
        }
    }
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.85 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::new();
            blotches(rng, x, y, 2, 2, 2, 2, 0.3, |bx, by| {
                if world.tile(bx, by).is_some() {
                    cells.push((bx, by));
                }
            });
            for (bx, by) in cells {
                // `GraniteHouseBuilder.cs:31`: `Actions.PlaceWall(180)`.
                place_wall_action(world, rng, bx, by, 180);
            }
        }
    }
}

/// `MarbleHouseBuilder.AgeRoom` (`MarbleHouseBuilder.cs:26-32`): the same
/// shape as Granite with `367` and the wall `178`.
fn age_room_marble(
    world: &mut World,
    room: (i32, i32, i32, i32),
    tile_type: u16,
    rng: &mut super::Rng,
) {
    let (rx, ry, rw, rh) = room;
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.6 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::with_capacity(4);
            blotches(rng, x, y, 2, 2, 2, 2, 0.6, |bx, by| cells.push((bx, by)));
            for (bx, by) in cells {
                if world
                    .tile(bx, by)
                    .is_some_and(|t| t.active() && t.kind == tile_type)
                {
                    set_tile_keep_wall(world, bx, by, 367);
                }
            }
        }
    }
    for &row in &[ry, ry + rh - 1] {
        for x in (rx + 1)..(rx + rw - 1) {
            if rng.next_f64() < 0.8 {
                continue;
            }
            if world
                .tile(x, row)
                .is_some_and(|t| t.active() && t.kind == 367)
            {
                place_tight(world, rng, x, row + 1, false);
            }
        }
    }
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.85 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::new();
            blotches(rng, x, y, 2, 2, 2, 2, 0.3, |bx, by| {
                if world.tile(bx, by).is_some() {
                    cells.push((bx, by));
                }
            });
            for (bx, by) in cells {
                // `MarbleHouseBuilder.cs:31`: `Actions.PlaceWall(178)`.
                place_wall_action(world, rng, bx, by, 178);
            }
        }
    }
}

/// `MushroomHouseBuilder.AgeRoom` (`MushroomHouseBuilder.cs:25-31`):
/// 1. `Dither(0.7)` → `Blotches(2, 0.5)` → `OnlyTiles(TileType)` →
///    `SetTileKeepWall(70)`;
/// 2. the two `Dither(0.6)` → `OnlyTiles(70)` → `Offset(0, -1)` →
///    `IsEmpty` → `SetTile(71)` sweeps;
/// 3. `Dither(0.85)` → `Blotches()` → `ClearWall()`.
fn age_room_mushroom(
    world: &mut World,
    room: (i32, i32, i32, i32),
    tile_type: u16,
    rng: &mut super::Rng,
) {
    let (rx, ry, rw, rh) = room;
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.7 {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = Vec::with_capacity(4);
            blotches(rng, x, y, 2, 2, 2, 2, 0.5, |bx, by| cells.push((bx, by)));
            for (bx, by) in cells {
                if world
                    .tile(bx, by)
                    .is_some_and(|t| t.active() && t.kind == tile_type)
                {
                    set_tile_keep_wall(world, bx, by, 70);
                }
            }
        }
    }
    for &row in &[ry, ry + rh - 1] {
        for x in (rx + 1)..(rx + rw - 1) {
            if rng.next_f64() < 0.6 {
                continue;
            }
            if world
                .tile(x, row)
                .is_some_and(|t| t.active() && t.kind == 70)
            {
                let ty = row - 1;
                if !world.tile(x, ty).is_some_and(|t| t.active()) {
                    set_tile_clear(world, x, ty, 71);
                }
            }
        }
    }
    for x in rx..(rx + rw) {
        for y in ry..(ry + rh) {
            if rng.next_f64() < 0.85 {
                continue;
            }
            blotches(rng, x, y, 2, 2, 2, 2, 0.3, |bx, by| {
                if let Some(t) = world.tile_mut(bx, by) {
                    t.wall = 0;
                }
            });
        }
    }
}

/// `WorldGen.SetupStatueList` (`WorldGen.cs:4353-4392`): the 44 base
/// `(105, i)` rows with the two overrides (34 → (349, 0), 43 → (105, 50)),
/// then the 29 appended styles — 73 entries, verbatim order.
const STATUE_LIST: [(u16, i32); 73] = [
    (105, 0), (105, 1), (105, 2), (105, 3), (105, 4), (105, 5), (105, 6), (105, 7),
    (105, 8), (105, 9), (105, 10), (105, 11), (105, 12), (105, 13), (105, 14), (105, 15),
    (105, 16), (105, 17), (105, 18), (105, 19), (105, 20), (105, 21), (105, 22), (105, 23),
    (105, 24), (105, 25), (105, 26), (105, 27), (105, 28), (105, 29), (105, 30), (105, 31),
    (105, 32), (105, 33), (349, 0), (105, 35), (105, 36), (105, 37), (105, 38), (105, 39),
    (105, 40), (105, 41), (105, 42), (105, 50),
    (105, 63), (105, 64), (105, 65), (105, 66), (105, 68), (105, 69), (105, 70), (105, 71),
    (105, 72), (105, 73), (105, 75), (105, 51), (105, 52), (105, 53), (105, 54), (105, 55),
    (105, 56), (105, 57), (105, 58), (105, 59), (105, 60), (105, 61), (105, 62), (105, 77),
    (105, 78), (105, 67), (105, 74), (105, 37), (105, 2),
];

/// A house painting entry (`WorldGen.PaintingEntry`: `tileType` + `style`).
struct HousePainting {
    tile: u16,
    style: i32,
}

/// `WorldGen.RandHousePicture` (`WorldGen.cs:35709-35876`).
fn rand_house_picture(r: &mut super::Rng) -> HousePainting {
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
        HousePainting { tile: 240, style }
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
                    3 => 18,
                    other => other,
                }
            }
            6 => 19,
            7 => 20,
            8 => 21,
            other => other,
        };
        HousePainting { tile: 245, style }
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
        HousePainting { tile: 246, style }
    }
}

/// `WorldGen.RandHousePictureDesert` (`WorldGen.cs:35659-35707`).
fn rand_house_picture_desert(r: &mut super::Rng) -> HousePainting {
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
        HousePainting { tile: 240, style }
    } else if num == 2 {
        HousePainting {
            tile: 245,
            style: 7 + r.range(0, 2),
        }
    } else {
        HousePainting {
            tile: 242,
            style: 37 + r.range(0, 6),
        }
    }
}

/// `Tile.Clear(TileDataType.Tile | TileDataType.TilePaint |
/// TileDataType.Slope)` (`Tile.cs:744-790`) — the free-cell reset the
/// `WorldGen.PlaceTile` prologue runs on an inactive target cell
/// (`WorldGen.cs:60070-60073`): frames/kind/active/paint/coating/slope/half
/// brick cleared; the wall and the liquid survive.
fn clear_tile_and_paint_slope(world: &mut World, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = 0;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.set_slope(0);
        t.flags &= !(FLAG_ACTIVE
            | crate::tile::FLAG_HALF_BRICK
            | crate::tile::FLAG_FULLBRIGHT);
    }
    // `ClearBlockPaintAndCoating` (`Tile.cs:904-909`) also clears the Echo
    // coating (`invisibleBlock`), stored in `World::extras` in the port.
    world.set_invisible_block(x, y, false);
}

/// The frame-important boot bit update (`Main.tileFrameImportant`,
/// `tileobject::frame_important`): the deferred framer keeps the stored
/// frames of these kinds (the `dungeon_room_content::mark_important`
/// precedent).
fn house_mark_important(world: &mut World, kind: u16) {
    if crate::tileobject::frame_important(kind) && (kind as usize) < world.frame_important.len() {
        world.frame_important[kind as usize] = true;
    }
}

/// `WorldGen.PlaceTile`'s platform arm 19 (`WorldGen.cs:60818-60822`): the
/// prologue bounds/empty gate (`Main.tileSolid[19]` is true, `Main.cs:8179`),
/// the inactive-anchor `Tile.Clear(Tile | TilePaint | Slope)`
/// (`WorldGen.cs:60070-60073`), then `frameY = 18 * style`, active, kind 19.
fn place_platform_action(world: &mut World, x: i32, y: i32, style: i32) {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return;
    }
    if world.tile(x, y).is_some_and(|t| t.active()) {
        return;
    }
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.kind = 0;
    t.frame_x = 0;
    t.frame_y = 0;
    t.set_paint(0);
    t.set_slope(0);
    t.flags &= !(crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
    t.frame_y = (18 * style) as i16;
    t.flags |= FLAG_ACTIVE;
    t.kind = 19;
    // `Tile.Clear(Tile | TilePaint | Slope)`'s `ClearBlockPaintAndCoating`
    // (`Tile.cs:904-909`) clears the Echo coating (`invisibleBlock`).
    world.set_invisible_block(x, y, false);
}

/// `WorldGen.PlaceDoor` (`WorldGen.cs:32083-32115`): the two-anchor ceiling/
/// floor gate (`tile[i,j-2].nactive() && tileSolid` + `SolidTile(i,j+2)`) then
/// three rows with one `Next(3)` frame-variant roll EACH.
fn place_door_world(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    rng: &mut super::Rng,
) -> bool {
    let num3 = 54 * (style / 36);
    let num4 = 54 * (style % 36);
    let ceiling_ok = world.tile(x, y - 2).is_some_and(|t| {
        t.active() && !t.inactive() && crate::tiledata::TILE_SOLID.has(t.kind)
    });
    if !(ceiling_ok && solid_tile(world, x, y + 2)) {
        return false;
    }
    for row in -1..=1 {
        let fx = (num3 + rng.range(0, 3) * 18) as i16;
        let fy = (num4 + (row + 1) * 18) as i16;
        if let Some(t) = world.tile_mut(x, y + row) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 10;
            t.frame_y = fy;
            t.frame_x = fx;
        }
    }
    true
}

/// `WorldGen.PlaceTile`'s door arm (`WorldGen.cs:60440-60480`): the up-hang
/// (two free rows under a solid ceiling) else the down-hang (two free rows
/// over a solid floor), else the refusal.
fn place_door_tile(
    world: &mut World,
    rng: &mut super::Rng,
    x: i32,
    y: i32,
    style: i32,
) -> bool {
    let free = |w: &World, dy: i32| !w.tile(x, y + dy).is_some_and(|t| t.active());
    let solid_flat = |w: &World, dy: i32| {
        w.tile(x, y + dy)
            .is_some_and(|t| t.active() && crate::tiledata::TILE_SOLID.has(t.kind))
    };
    if free(world, -1) && free(world, -2) && solid_flat(world, -3) {
        return place_door_world(world, x, y - 1, style, rng);
    }
    if !free(world, 1) || !free(world, 2) || !solid_flat(world, 3) {
        return false;
    }
    place_door_world(world, x, y + 1, style, rng)
}

/// `WorldGen.PlaceChand` (`WorldGen.cs:53260-53331`): the 3×3 body empty
/// check, the ceiling support (`nactive`, `tileSolid`, not `tileSolidTop`),
/// then the 3×3 style frames.
fn place_chand(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    let mut flag = true;
    for i in (x - 1)..(x + 2) {
        for j in y..(y + 3) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
    }
    let ceiling_ok = world.tile(x, y - 1).is_some_and(|t| {
        t.active()
            && !t.inactive()
            && crate::tiledata::TILE_SOLID.has(t.kind)
            && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
    });
    if !flag || !ceiling_ok {
        return;
    }
    let num2 = style / 36 * 108;
    let mut num3 = style * 54;
    if num2 >= 108 {
        num3 -= 54 * (num2 / 108) * 37;
    }
    for row in 0..3i32 {
        for (col, dx) in [(-1i32, 0i32), (0, 18), (1, 36)] {
            if let Some(t) = world.tile_mut(x + col, y + row) {
                t.flags |= FLAG_ACTIVE;
                t.frame_y = (num3 + row * 18) as i16;
                t.frame_x = (num2 + dx) as i16;
                t.kind = kind;
            }
        }
    }
}

/// `WorldGen.PlaceStairs` (`HouseBuilder.cs:506-521`): the per-room-pair
/// diagonal platforms plus the 4×1 cleared/walled platform row under the
/// stair head.
fn place_stairs(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    platform_style: i32,
    wall_type: u16,
    rng: &mut super::Rng,
) {
    for i in 1..rooms.len() {
        let (rx, ry, rw, rh) = rooms[i];
        let (px, py, pw, _) = rooms[i - 1];
        let num = px - rx;
        let num2 = rx + rw - (px + pw);
        let (sx, sy, ex, ey) = if num > num2 {
            (rx + rw - 1, ry + 1, rx + rw - rh + 1, ry + rh - 1)
        } else {
            (rx, ry + 1, rx + rh - 1, ry + rh - 1)
        };
        let dir = if ex > sx { 1 } else { -1 };
        for k in 0..(ey - sy) {
            let x = sx + dir * (k + 1);
            let y = sy + k;
            place_platform_action(world, x, y, platform_style);
            if let Some(t) = world.tile_mut(x, y) {
                if t.active() && t.kind == 19 {
                    t.flags &= !crate::tile::FLAG_HALF_BRICK;
                    t.set_slope(if dir == 1 { 1 } else { 2 });
                }
            }
        }
        let bx = sx + if dir == 1 { 1 } else { -4 };
        let by = sy - 1;
        for dx in 0..4 {
            let x = bx + dx;
            if x < 0 || by < 0 || x >= world.width || by >= world.height {
                continue;
            }
            // `Actions.Clear()` → `Tile.ClearEverything` then
            // `Actions.PlaceWall(WallType)` (`Actions.cs:146-153`, `:524-549`:
            // wall write + five `SquareWallFrame` calls, A06-0016).
            super::desert_entrances::clear_everything(world, x, by);
            place_wall_action(world, rng, x, by, wall_type);
            place_platform_action(world, x, by, platform_style);
        }
    }
}

/// `HouseBuilder.FindVerticalExit` (`HouseBuilder.cs:654-659`):
/// `Searches.Left(width-3)` from `(wall.X + wall.Width - 3, wall.Y +
/// (isUp ? -5 : 0))` with `IsSolid().Not().AreaOr(3, 5)` — the first column
/// whose 3×5 box has no `Conditions.IsSolid` cell.
fn find_vertical_exit(
    world: &World,
    wall: (i32, i32, i32, i32),
    is_up: bool,
) -> Option<i32> {
    let (wx, wy, ww, _wh) = wall;
    let ox = wx + ww - 3;
    let oy = wy + if is_up { -5 } else { 0 };
    for i in 0..(ww - 3) {
        let x = ox - i;
        let mut any_solid = false;
        for k in 0..3 {
            for l in 0..5 {
                if is_solid_condition(world, x + k, oy + l) {
                    any_solid = true;
                }
            }
        }
        if !any_solid {
            return Some(x);
        }
    }
    None
}

/// `HouseBuilder.FindSideExit` (`HouseBuilder.cs:661-666`):
/// `Searches.Up(height-3)` from `(wall.X + (isLeft ? -4 : 0), wall.Y +
/// wall.Height - 3)` with `IsSolid().Not().AreaOr(4, 3)`.
fn find_side_exit(
    world: &World,
    wall: (i32, i32, i32, i32),
    is_left: bool,
) -> Option<i32> {
    let (wx, wy, _ww, wh) = wall;
    let ox = wx + if is_left { -4 } else { 0 };
    let oy = wy + wh - 3;
    for i in 0..(wh - 3) {
        let y = oy - i;
        let mut any_solid = false;
        for k in 0..4 {
            for l in 0..3 {
                if is_solid_condition(world, ox + k, y + l) {
                    any_solid = true;
                }
            }
        }
        if !any_solid {
            return Some(y);
        }
    }
    None
}

/// `HouseBuilder.PlaceDoors` (`HouseBuilder.cs:544-568`): the door list is
/// built for every room first (right exit then left), then each point's 1×3
/// column is cleared and the door is placed (`WorldGen.PlaceTile(10, forced:
/// true, style: DoorStyle)`).
fn place_doors(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    door_style: i32,
    rng: &mut super::Rng,
) {
    let mut points: Vec<(i32, i32)> = Vec::new();
    for &(rx, ry, rw, rh) in rooms {
        if let Some(exit_y) = find_side_exit(world, (rx + rw, ry + 1, 1, rh - 2), false) {
            points.push((rx + rw - 1, exit_y));
        }
        if let Some(exit_y) = find_side_exit(world, (rx, ry + 1, 1, rh - 2), true) {
            points.push((rx, exit_y));
        }
    }
    for (px, py) in points {
        for dy in 0..3 {
            clear_tile_keep(world, px, py + dy);
        }
        let _ = house_place_tile(world, rng, px, py, 10, door_style, true);
    }
}

/// `HouseBuilder.PlacePlatforms` (`HouseBuilder.cs:570-592`): the top room's
/// ceiling exit and the bottom room's floor exit, each a 3×1 `ClearMetadata`
/// → `PlaceTile(19, PlatformStyle)` row.
fn place_platforms(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    platform_style: i32,
) {
    let mut points: Vec<(i32, i32)> = Vec::new();
    if let Some(&(tx, ty, tw, _th)) = rooms.first() {
        if let Some(exit_x) = find_vertical_exit(world, (tx + 2, ty, tw - 4, 1), true) {
            points.push((exit_x, ty));
        }
    }
    if let Some(&(bx, by, bw, bh)) = rooms.last() {
        if let Some(exit_x) = find_vertical_exit(world, (bx + 2, by + bh - 1, bw - 4, 1), false) {
            points.push((exit_x, by + bh - 1));
        }
    }
    for (px, py) in points {
        for dx in 0..3 {
            let x = px + dx;
            if x < 0 || py < 0 || x >= world.width || py >= world.height {
                continue;
            }
            // `Actions.ClearMetadata` (`Tile.cs:261-270`): zero liquid,
            // headers and frames — `bTileHeader2/3` zero `wallFrameX/Y` and
            // the frame numbers, `bTileHeader` zeroes the wall paint and the
            // coating, `sTileHeader` zeroes the wires — keeping only the
            // kind and the wall.
            if let Some(t) = world.tile_mut(x, py) {
                let kind = t.kind;
                let wall = t.wall;
                *t = Tile::default();
                t.kind = kind;
                t.wall = wall;
            }
            let idx = world.index(x, py);
            world.set_frame_number(idx, 0);
            world.set_wall_frame_number(idx, 0);
            world.set_extras_at(idx, 0);
            for color in [
                crate::wiring::WireColor::Red,
                crate::wiring::WireColor::Blue,
                crate::wiring::WireColor::Green,
                crate::wiring::WireColor::Yellow,
            ] {
                world.wires.set(x, py, color, false);
            }
            place_platform_action(world, x, py, platform_style);
        }
    }
}

/// `HouseBuilder.CreateSupportBeamList` + `PlaceSupportBeams`
/// (`HouseBuilder.cs:594-652`): the 6→5→4 column stride, the per-column
/// next-room headroom cap, the `Down(num7)` solid find (the errorWorld
/// `GenerateBiggerAbandonedHouses` read draws at the `num7 < 50` cap), the
/// `BeamType`/`BeamPaint` writes (skipped when the cell above the beam is a
/// platform 19) and the slope/half-brick reset under the beam.
fn place_support_beams(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    mats: &HouseMaterials,
    rng: &mut super::Rng,
) {
    if rooms.is_empty() {
        return;
    }
    let num = rooms.iter().map(|r| r.0).min().unwrap_or(0);
    let num2 = rooms.iter().map(|r| r.0 + r.2).max().unwrap_or(0) - 1;
    let mut num3 = 6;
    while num3 > 4 && (num2 - num) % num3 != 0 {
        num3 -= 1;
    }
    let mut list: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut num4 = num;
    while num4 <= num2 {
        for num5 in 0..rooms.len() {
            let (rx, ry, rw, rh) = rooms[num5];
            if num4 < rx || num4 >= rx + rw {
                continue;
            }
            let num6 = ry + rh;
            let mut num7 = 50;
            for num8 in (num5 + 1)..rooms.len() {
                let (nx, ny, nw, _) = rooms[num8];
                if num4 >= nx && num4 < nx + nw {
                    num7 = num7.min(ny - num6);
                }
            }
            if num7 > 0 {
                let found = if num7 < 50 && !bigger_abandoned_houses(world, rng) {
                    Some(num6 + num7)
                } else {
                    find_down_solid(world, num4, num6, num7)
                };
                if let Some(result_y) = found {
                    list.push((num4, num6, 1, result_y - num6));
                }
            }
        }
        num4 += num3;
    }
    for &(rx, ry, _rw, rh) in &list {
        if rh > 1 && world.tile(rx, ry - 1).map(|t| t.kind) != Some(19) {
            for py in ry..(ry + rh) {
                set_tile_keep_wall(world, rx, py, mats.beam_type);
                if mats.beam_paint != 0 {
                    if let Some(t) = world.tile_mut(rx, py) {
                        t.set_paint(mats.beam_paint);
                    }
                }
            }
            if let Some(t) = world.tile_mut(rx, ry + rh) {
                t.set_slope(0);
                t.flags &= !crate::tile::FLAG_HALF_BRICK;
            }
        }
    }
}

/// `HouseBuilder.PlaceBiomeSpecificPriorityTool` (`HouseBuilder.cs:754-828`):
/// the Desert Bast-statue (506) placement, capped by
/// `GenVars.extraBastStatueCount < Max` (`Max = 2 + large-world bonus`,
/// `WorldGen.cs:11264-11265`, `:11504-11510`), with the remix rock-layer
/// veto.
fn place_biome_specific_priority_tool(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    house: HouseType,
    ctx: &mut HouseContext,
    rng: &mut super::Rng,
) {
    if house != HouseType::Desert || ctx.extra_bast_statue_count >= ctx.extra_bast_statue_max {
        return;
    }
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let mut flag = false;
    for &(rx, ry, rw, rh) in rooms {
        let num = ry + rh - 2;
        if remix && (num as f64) > world.rock_layer {
            return;
        }
        for _ in 0..10 {
            let num2 = rng.range(2, rw - 2) + rx;
            let _ = house_place_tile(world, rng, num2, num, 506, 0, true);
            if world
                .tile(num2, num)
                .is_some_and(|t| t.active() && t.kind == 506)
            {
                flag = true;
                break;
            }
        }
        if flag {
            break;
        }
        for j in (rx + 2)..=(rx + rw - 2) {
            if house_place_tile(world, rng, j, num, 506, 0, true) {
                flag = true;
                break;
            }
        }
        if flag {
            break;
        }
    }
    if !flag {
        for &(rx, ry, rw, _rh) in rooms {
            let num3 = ry - 1;
            for _ in 0..10 {
                let num4 = rng.range(2, rw - 2) + rx;
                let _ = house_place_tile(world, rng, num4, num3, 506, 0, true);
                if world
                    .tile(num4, num3)
                    .is_some_and(|t| t.active() && t.kind == 506)
                {
                    flag = true;
                    break;
                }
            }
            if flag {
                break;
            }
            for l in (rx + 2)..=(rx + rw - 2) {
                if house_place_tile(world, rng, l, num3, 506, 0, true) {
                    flag = true;
                    break;
                }
            }
            if flag {
                break;
            }
        }
    }
    if flag {
        ctx.extra_bast_statue_count += 1;
    }
}

/// `HouseBuilder.FillRooms` (`HouseBuilder.cs:421-504`): per room the
/// painting/chandelier row, then the `Width/8 + 3` furniture/pile/statue
/// loop. Every RNG draw and its order are the C# stream's:
/// `Next(2)` per room; per row slot `RandHousePicture[Desert]` or
/// `Next(6)`; per furniture loop `Next(Width-3)+1`, `Next(4)`,
/// `Next(31,34)` / `Next(22,26)` / `Next(2, 73)` / `Next(7)`.
fn fill_rooms(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    house: HouseType,
    mats: &HouseMaterials,
    rng: &mut super::Rng,
) {
    let table: u16 = if mats.uses_tables2 { 469 } else { 14 };
    let choices: [(u16, i32); 7] = [
        (table, mats.table_style),
        (16, 0),
        (18, mats.workbench_style),
        (86, 0),
        (87, mats.piano_style),
        (94, 0),
        (101, mats.bookcase_style),
    ];
    for &(rx, ry, rw, rh) in rooms {
        let num = rw / 8;
        let num2 = rw / (num + 1);
        let num3 = rng.range(0, 2);
        for i in 0..num {
            let num4 = (i + 1) * num2 + rx;
            match i + num3 % 2 {
                0 => {
                    let num5 = ry + (rh / 2).min(rh - 5);
                    let painting = if house == HouseType::Desert {
                        rand_house_picture_desert(rng)
                    } else {
                        rand_house_picture(rng)
                    };
                    let _ =
                        house_place_tile(world, rng, num4, num5, painting.tile, painting.style, false);
                }
                1 => {
                    let num5 = ry + 1;
                    let style = rng.range(0, 6);
                    let _ = house_place_tile(world, rng, num4, num5, 34, style, false);
                    for j in -1..2i32 {
                        for k in 0..3i32 {
                            if let Some(t) = world.tile_mut(num4 + j, num5 + k) {
                                t.frame_x = t.frame_x.wrapping_add(54);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        let mut num6 = rw / 8 + 3;
        while num6 > 0 {
            let num7 = rng.range(0, rw - 3) + 1 + rx;
            let num8 = ry + rh - 2;
            match rng.range(0, 4) {
                0 => {
                    let pile_style = rng.range(31, 34);
                    place_small_pile(world, num7, num8, pile_style, 1);
                }
                1 => {
                    let style = rng.range(22, 26);
                    let _ = house_place_tile(world, rng, num7, num8, 186, style, false);
                }
                2 => {
                    let num9 = rng.range(2, STATUE_LIST.len() as i32);
                    let (kind, style) = STATUE_LIST[num9 as usize];
                    let _ = house_place_tile(world, rng, num7, num8, kind, style, false);
                    if matches!(num9, 4 | 7 | 10 | 18) {
                        place_statue_trap(world, num7, num8, rng);
                    }
                }
                _ => {
                    let idx = rng.range(0, 7) as usize;
                    let (kind, style) = choices[idx];
                    let _ = house_place_tile(world, rng, num7, num8, kind, style, false);
                }
            }
            num6 -= 1;
        }
    }
}

/// `WorldGen.PlaceStatueTrap` (`WorldGen.cs:4394-4417`): the 21×21 scan for
/// an air cell over a `SolidTile2` floor (not the bubble 162), the `Place1x1`
/// plate 135, and the red `WireLine` back to the statue.
fn place_statue_trap(world: &mut World, x: i32, y: i32, rng: &mut super::Rng) {
    if super::pipeline::actually_no_traps_for_real(world.micro_seeds)
        || x < 20
        || y < 20
        || x >= world.width - 20
        || y >= world.height - 20
    {
        return;
    }
    for i in -10..=10 {
        for j in -10..=10 {
            // `WorldGen.cs:4404-4406`: `SolidTile2(tile)` is the `Tile`
            // overload (no platform arm), mirrored by [`solid_tile2_tile`].
            let below_ok = {
                let below = world.tile(x + i, y + j + 1);
                below.is_some_and(|t| t.kind != 162) // `tile.type != 162`
                    && solid_tile2_tile(below)
            };
            let here_air = !world.tile(x + i, y + j).is_some_and(|t| t.active());
            if here_air && below_ok {
                // `WorldGen.cs:60070-60073` (the `PlaceTile` prologue): an
                // inactive anchor is cleared (`Tile | TilePaint | Slope`)
                // before the `case 135` `Place1x1` (`:60727-60735`).
                clear_tile_and_paint_slope(world, x + i, y + j);
                let _ = super::place_helpers::place_1x1(world, rng, x + i, y + j, 135, 0);
                if world
                    .tile(x + i, y + j)
                    .is_some_and(|t| t.active() && t.kind == 135)
                {
                    wire_line(world, (x, y), (x + i, y + j));
                    return;
                }
            }
        }
    }
}

/// The `WorldGen.PlaceTile` dispatcher for the house-chain kinds (all
/// arguments are the `PlaceTile(i, j, Type, mute: true, forced, -1, style)`
/// call shape): the bounds gate, the `Collision.EmptyTile || !tileSolid[Type]`
/// gate (honouring `forced`), the inactive-anchor `Tile.Clear(Tile |
/// TilePaint | Slope)`, then the faithful `Place*` helper. Returns the C#
/// `result` (`tile.active()` at the end).
fn house_place_tile(
    world: &mut World,
    rng: &mut super::Rng,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    forced: bool,
) -> bool {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return false;
    }
    let active = world.tile(x, y).is_some_and(|t| t.active());
    if !forced && active && crate::tiledata::TILE_SOLID.has(kind) {
        return false;
    }
    if !active {
        clear_tile_and_paint_slope(world, x, y);
    }
    match kind {
        10 => {
            let _ = place_door_tile(world, rng, x, y, style);
        }
        14 | 86 | 87 | 186 | 187 | 215 | 377 | 469 => place_3x2(world, x, y, kind, style),
        332 => {
            // `WorldGen.cs:60831-60833`: the default arm
            // `tile.active(true); tile.type = (ushort)num;` — the prologue
            // clear above already ran on an inactive target cell (A06-0113).
            if let Some(t) = world.tile_mut(x, y) {
                t.flags |= FLAG_ACTIVE;
                t.kind = 332;
            }
        }
        16 | 18 => place_2x1(world, x, y, kind, style),
        19 => place_platform_action(world, x, y, style),
        380 => {
            // `WorldGen.cs:60823-60827`: identical to the 19 arm but writes
            // `tile.type = (ushort)num` (380). The bounds/empty gate and the
            // inactive-anchor clear already ran above (`:59951`, `:60070-60073`).
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_y = (18 * style) as i16;
                t.flags |= FLAG_ACTIVE;
                t.kind = 380;
            }
        }
        34 => place_chand(world, x, y, 34, style),
        94 => place_2x2(world, x, y, kind, style),
        101 => place_3x4(world, x, y, kind, style),
        219 | 642 => place_3x3(world, x, y, kind, style),
        105 | 349 | 506 => place_2x_x(world, x, y, kind, style),
        240 => place_3x3_wall(world, x, y, kind, style),
        242 => place_6x4_wall(world, x, y, kind, style),
        245 => place_2x3_wall(world, x, y, kind, style),
        246 => place_3x2_wall(world, x, y, kind, style),
        _ => {}
    }
    house_mark_important(world, kind);
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `HouseBuilder.PlaceBiomeSpecificTool` (`HouseBuilder.cs:830-910`): the
/// Jungle sharpener (377) and Desert extractinator (219 / errorWorld 642)
/// gates — the `Next(2, 5)` per-family roll runs for the family whether the
/// placement succeeds or not.
fn place_biome_specific_tool(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    house: HouseType,
    ctx: &mut HouseContext,
    rng: &mut super::Rng,
) {
    if house == HouseType::Jungle {
        let roll = rng.range(2, 5);
        if ctx.sharpener_count < roll {
            let mut flag = false;
            for &(rx, ry, rw, rh) in rooms {
                let num = ry + rh - 2;
                for _ in 0..10 {
                    let num2 = rng.range(2, rw - 2) + rx;
                    let _ = house_place_tile(world, rng, num2, num, 377, 0, true);
                    if world
                        .tile(num2, num)
                        .is_some_and(|t| t.active() && t.kind == 377)
                    {
                        flag = true;
                        break;
                    }
                }
                if flag {
                    break;
                }
                for j in (rx + 2)..=(rx + rw - 2) {
                    if house_place_tile(world, rng, j, num, 377, 0, true) {
                        flag = true;
                        break;
                    }
                }
                if flag {
                    break;
                }
            }
            if flag {
                ctx.sharpener_count += 1;
            }
        }
    }
    if house != HouseType::Desert {
        return;
    }
    let roll = rng.range(2, 5);
    if ctx.extractinator_count >= roll {
        return;
    }
    let num3: u16 = if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD)
    {
        642
    } else {
        219
    };
    let mut flag2 = false;
    for &(rx, ry, rw, rh) in rooms {
        let num4 = ry + rh - 2;
        for _ in 0..10 {
            let num5 = rng.range(2, rw - 2) + rx;
            let _ = house_place_tile(world, rng, num5, num4, num3, 0, true);
            if world
                .tile(num5, num4)
                .is_some_and(|t| t.active() && t.kind == num3)
            {
                flag2 = true;
                break;
            }
        }
        if flag2 {
            break;
        }
        for l in (rx + 2)..=(rx + rw - 2) {
            if house_place_tile(world, rng, l, num4, num3, 0, true) {
                flag2 = true;
                break;
            }
        }
        if flag2 {
            break;
        }
    }
    if flag2 {
        ctx.extractinator_count += 1;
    }
}

/// `HouseBuilder.PaintSeedHouses` (`HouseBuilder.cs:377-388`): the converted
/// `TileType == 197` drunk/tenth-anniversary house paints tiles 19/10/11/14/
/// 18/87/101/15/21 with paint 7 and its `WallType` walls with wall paint 7.
fn paint_seed_houses(world: &mut World, rooms: &[(i32, i32, i32, i32)], mats: &HouseMaterials) {
    if mats.tile_type != 197
        || !world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        || !world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
    {
        return;
    }
    for &(rx, ry, rw, rh) in rooms {
        for px in rx..(rx + rw) {
            for py in ry..(ry + rh) {
                if world.tile(px, py).is_some_and(|t| {
                    t.active()
                        && matches!(t.kind, 19 | 10 | 11 | 14 | 18 | 87 | 101 | 15 | 21)
                }) {
                    if let Some(t) = world.tile_mut(px, py) {
                        t.set_paint(7);
                    }
                }
                if world.tile(px, py).is_some_and(|t| t.wall == mats.wall_type) {
                    world.set_wall_paint(px, py, 7);
                }
            }
        }
    }
}

/// `HouseBuilder.RainbowifyOnTenthAnniversaryWorlds` (`HouseBuilder.cs:
/// 114-124`), run by `WoodHouseBuilder.Place` (`WoodHouseBuilder.cs:40-44`)
/// after `base.Place`: tenth-anniversary worlds only; when the Wood house is
/// a rainbow-brick `160` house a `Next(2) == 0` roll skips the paint; else
/// every room's active tiles and non-zero walls get the
/// `GetRainbowPaintIDForPosition(x, y)` paint (13 + `(x%44 + y%44) % 11`).
fn rainbowify_on_tenth(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    tile_type: u16,
    rng: &mut super::Rng,
) {
    if !world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
    {
        return;
    }
    if tile_type == 160 && rng.range(0, 2) == 0 {
        return;
    }
    for &(rx, ry, rw, rh) in rooms {
        for x in rx..(rx + rw) {
            for y in ry..(ry + rh) {
                let n3 = ((x % 44) + (y % 44)) % 11;
                let paint = (13 + n3) as u8;
                let Some(t) = world.tile(x, y).copied() else {
                    continue;
                };
                if t.active() {
                    if let Some(tm) = world.tile_mut(x, y) {
                        tm.set_paint(paint);
                    }
                }
                if t.wall != 0 {
                    world.set_wall_paint(x, y, paint);
                }
            }
        }
    }
}

/// `WorldGen.SolidTile(int i, int j)` (`WorldGen.cs:70717-70734`) — the
/// `AddBuriedChest` floor scan's predicate (this file's [`solid_tile`]).
///
/// `WorldGen.AddBuriedChest`'s scan (`WorldGen.cs:36305-36379`):
/// `for (int k = j; k < Main.maxTilesY - 10; k++) { ... if (!SolidTile(i, k))
/// continue; ... }` — returns the first solid row `num7` at or below `j`.
fn add_buried_chest_floor(world: &World, x: i32, j: i32) -> Option<i32> {
    (j..(world.height - 10)).find(|&k| solid_tile(world, x, k))
}

/// `HouseBuilder.PlaceChests`'s per-pass `(chestTileType, chestStyle)` pair
/// (`HouseBuilder.cs:678-680`, `:709-711`, `:744-746`): `flag = row >
/// (int)Main.worldSurface; chestTileType = (flag && UsesContainers2) ? 467 :
/// 21; chestStyle = flag ? ChestStyle : 0`. `row` is the C# `num`/`num2`/
/// `num3` (the floor row, the row above the roof, or the sweep origin).
fn house_chest_kind_style(
    row: i32,
    world_surface: f64,
    chest_style: i32,
    uses_containers2: bool,
) -> (u16, i32) {
    let below_surface = row > world_surface as i32;
    let kind = if below_surface && uses_containers2 {
        467
    } else {
        21
    };
    let style = if below_surface { chest_style } else { 0 };
    (kind, style)
}

/// One `place_chest` + stock call (`HouseBuilder.cs:683`, the
/// `AddBuriedChest` body). `cx`/`cy` are the C# `PlaceChest(i - 1, num7 - 1)`
/// arguments (`WorldGen.cs:36622`): `cy` is the 2×2 body's BOTTOM row, so the
/// port's top-left `place_chest_kind` row is `cy - 1` (`PlaceChestDirect`'s
/// `y - 1` top row, `:58449-58468`; the anchor floor sits at `cy + 1`).
fn place_and_stock_chest(
    world: &mut World,
    cx: i32,
    cy: i32,
    chest_kind: u16,
    style: i32,
    stock: &mut Option<&mut super::chest_stock::ChestStockHook<'_>>,
    rng: &mut super::Rng,
) -> bool {
    let top = cy - 1;
    if !place_chest_kind(world, cx, top, chest_kind, style) {
        return false;
    }
    super::chest_stock::stock_placed_chest(
        world,
        stock.as_deref_mut(),
        rng,
        cx,
        top,
        style,
        chest_kind,
        0,
        false,
    );
    true
}

/// One `HouseBuilder.PlaceChests` fallback try (`HouseBuilder.cs:740-751`):
/// `WorldGen.AddBuriedChest(i2, num3, 0, notNearOtherChests: false,
/// chestStyle3, trySlope: false, chestTileType3)` through the ported core —
/// the unbounded `for (k = j; k < maxTilesY - 10; k++)` `SolidTile` down-scan
/// with its per-row vetoes (anyShimmer, active 231, 5×5 boulder/26/237,
/// `WorldGen.cs:36305-36379`), the style/kind dispatch and
/// `PlaceChest(i - 1, num7 - 1)` (`:36622`), then the stocking hook.
#[allow(clippy::too_many_arguments)]
fn fallback_buried_chest(
    world: &mut World,
    gv: &mut super::pipeline::GenVars,
    flags: super::buried_chest::ChestSeedFlags,
    cx: i32,
    cy: i32,
    chest_kind: u16,
    style: i32,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
    rng: &mut super::Rng,
) -> bool {
    let world_surface = world.world_surface;
    let rock_layer = world.rock_layer;
    let hive_high = gv.desert_hive_high;
    let hive_low = gv.desert_hive_low;
    let Some(place) = super::buried_chest::add_buried_chest(
        world,
        cx,
        cy,
        0,
        false,
        style,
        false,
        chest_kind,
        world_surface,
        rock_layer,
        flags,
        hive_high,
        hive_low,
        &mut gv.hell_chest,
        &gv.hell_chest_item,
        rng,
    ) else {
        return false;
    };
    // A10-0001: carry the core-resolved `flag2` (the ice arm, incl. its 1/20
    // Extractinator 997) so the hook does not drop it on the fallback path.
    super::chest_stock::stock_placed_chest_resolved(
        world,
        stock.as_deref_mut(),
        rng,
        place.x,
        place.y,
        style,
        place.style,
        place.kind,
        place.main_item,
        false,
        Some(place.plain_wood),
        place.flag12,
        place.flag2,
    );
    true
}

/// `CaveHouseBiome.Place`'s 25-tile exclusion (`CaveHouseBiome.cs:40-54`): any
/// red wire (`Tile.wire()`, `Tile.cs:622-625`) OR any `TileID.Sets.BasicChest`
/// {21, 467} `type` cell vetoes the site. The C#
/// `TileID.Sets.BasicChest[Main.tile[i, j].type]` test (`CaveHouseBiome.cs:49`)
/// reads the stored type with no `active()` gate, so an inactive
/// chest-typed cell (hammered / actuated-inactive) vetoes too.
fn cave_house_site_clear(world: &World, x: i32, y: i32) -> bool {
    for dx in -25..=25i32 {
        for dy in -25..=25i32 {
            if world
                .wires
                .get(x + dx, y + dy, crate::wiring::WireColor::Red)
                || world
                    .tile(x + dx, y + dy)
                    .is_some_and(|t| t.kind == 21 || t.kind == 467)
            {
                return false;
            }
        }
    }
    true
}

/// `CaveHouseBiome.Place` (`CaveHouseBiome.cs:34-63`) + `HouseUtils`
/// (`HouseUtils.cs:15-38`) — the per-origin half of the underground houses:
/// the `InWorld`/25-tile gates, the room gates and the builder's `Place`
/// chain up to the tool/paint tail. [`pass_cave_houses`] owns the pass head
/// (the four config counts, the y bands and the retry budgets). `gv` carries
/// the shared structure map + the `GenVars` fields the chest core reads
/// (`desert_hive_high/low`, `hellChest`/`hellChestItem`); `flags` are the
/// pass's resolved `ChestSeedFlags`. Returns the C# bool.
///
/// Ported: `FindRoom`/`FindRoom_BigAbandonedHouses` (`:118-210`),
/// `CreateRooms`/`CreateRooms_BigAbandonedHouses` (`:59-116`),
/// `GetRandomizedRoomCountInABigAbandonedHouse` (`:49-57`),
/// `AreRoomLocationsValid` (`:220-234`), `GetHouseType` (`:236-262`),
/// the lava veto + `CanPlace` half of `AreRoomsValid` (`:264-285`), the
/// family builders' material sets (`*HouseBuilder` ctors) + the
/// `HouseBuilder` conversions, the constructor room sort
/// (`HouseBuilder.cs:73-74`), the `HouseBuilder.Place` chain
/// (`:390-410`: `PlaceEmptyRooms`/protected `+8`, `PlaceStairs`,
/// `PlaceDoors`, `PlacePlatforms`, `PlaceSupportBeams`,
/// `PlaceBiomeSpecificPriorityTool`, `FillRooms`, `AgeRoom`, `PlaceChests`,
/// `PlaceBiomeSpecificTool`, `PaintSeedHouses`, Wood's rainbowify) and the
/// seven `*HouseBuilder.AgeRoom` implementations. The depth clamp rides the
/// y band in [`pass_cave_houses`]. The sword item drop is the follow-up.
#[allow(clippy::too_many_arguments)]
fn place_cave_house(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut super::Rng,
    gv: &mut super::pipeline::GenVars,
    flags: super::buried_chest::ChestSeedFlags,
    chances: HouseChestChances,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
    ctx: &mut HouseContext,
) -> bool {
    // `CaveHouseBiome.cs:36-39`: `InWorld(origin.X, origin.Y, 30)`.
    if x < 30 || x >= world.width - 30 || y < 30 || y >= world.height - 30 {
        return false;
    }
    // `CaveHouseBiome.cs:40-54`: the 25-tile exclusion (red wire OR any
    // `TileID.Sets.BasicChest` type, inactive included).
    if !cave_house_site_clear(world, x, y) {
        return false;
    }
    // `HouseUtils.cs:88`: `CreateRooms` reads `GenerateBiggerAbandonedHouses`
    // afresh, so the `errorWorld` arm spends its own `Next(3)` here.
    let bigger = bigger_abandoned_houses(world, rng);
    // `HouseUtils.cs:92` (CreateRooms): `Searches.Down(200)` then
    // `Conditions.IsSolid`. A SOLID origin makes `result == origin`, which
    // yields no room; otherwise the first `Main.tileSolid` cell below the
    // origin is the room's ground anchor (any solid kind — ice/jungle
    // grass/mud included, the Ice/Jungle house variants' grounds).
    // `Conditions.IsSolid` (`Conditions.cs:88-96`) requires
    // `InWorld(x, y, 10)`; `Searches.Down(200)` (`Searches.cs:62`) probes
    // offsets 0..199 only, so a solid origin (offset 0, `result == origin`)
    // yields no room and the scan covers y+1..=y+199 (`find_down_solid`).
    if is_solid_condition(world, x, y) {
        return false;
    }
    let Some(y) = find_down_solid(world, x, y, 200) else {
        return false;
    };
    // `HouseUtils.FindRoom` (`HouseUtils.cs:118-154`) measures the vanilla
    // room by the Left/Right(25)/Up(10) solid extents (a 15×8 room anchored
    // to the found ground); the bigger arm re-rolls `Next(15, 31)` ×
    // `Next(8, 13)` (`FindRoom_BigAbandonedHouses`, `:156-210`). The
    // three-room chain and its two `NextDouble() > solid% + 0.2` gates live
    // in `create_rooms`; the bigger arm's chained room count is
    // `GetRandomizedRoomCountInABigAbandonedHouse` (`:49-57`).
    let mut rooms = if bigger {
        create_rooms_big(world, (x, y), rng)
    } else {
        create_rooms(world, (x, y), rng)
    };
    if rooms.is_empty() {
        return false;
    }
    // `HouseBuilder`'s constructor sort (`HouseBuilder.cs:73-74`):
    // `list.Sort((lhs, rhs) => lhs.Top.CompareTo(rhs.Top))` — the rooms are
    // ordered top-to-bottom before any placement (the CreateRooms chain emits
    // them bottom-to-top).
    sort_rooms_by_top(&mut rooms);
    // `HouseUtils.cs:220-234`: `AreRoomLocationsValid` over every room.
    if rooms.iter().any(|&r| !room_locations_valid(world, r)) {
        return false;
    }
    // `HouseUtils.cs:236-262`: the per-room room+20 `TileScanner` and the
    // seven-way family pick (the counts accumulate across rooms).
    let house = house_type(world, &rooms);
    // `HouseUtils.cs:264-285`: `AreRoomsValid` — the per-room lava veto
    // (granite exempt) and `structures.CanPlace(room, BlacklistedTiles, 5)`.
    for &room in &rooms {
        if house != HouseType::Granite {
            for px in (room.0 - 2)..(room.0 + room.2 + 2) {
                for py in (room.1 - 2)..(room.1 + room.3 + 2) {
                    if world.tile(px, py).is_some_and(|t| {
                        t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava
                    }) {
                        return false;
                    }
                }
            }
        }
        if !house_room_can_place(world, room, &gv.protected_structures) {
            return false;
        }
    }
    // `HouseUtils.CreateBuilder` (`HouseUtils.cs:27-37`): the family builder
    // constructor runs AFTER `AreRoomsValid` — `PotentiallyConvertToSeedHouse`
    // (Wood/Desert/Ice/Jungle) and Wood's `PotentiallyConvertToRainbowBrick` /
    // `PotentiallyConvertToRainbowMossBlock` rewrite the materials/styles and
    // spend their `genRand` draws here.
    let mats = house_builder_materials(world, house, rng);
    // `PlaceEmptyRooms` (`HouseBuilder.cs:412-419`): every room's frame
    // (`SetTileKeepWall(TileType)`) and interior
    // (`ClearTile` + `PlaceWall(WallType)`), then the `+8` protected rects
    // (`:393-396`). Wood's `WallType = 27` (`WoodHouseBuilder.cs:13`;
    // BUG-25: this was the pink dungeon wall 9).
    for &room in &rooms {
        let (rx, ry, rw, rh) = room;
        for px in rx..(rx + rw) {
            for py in ry..(ry + rh) {
                put(world, px, py, mats.tile_type);
            }
        }
        for px in (rx + 1)..(rx + rw - 1) {
            for py in (ry + 1)..(ry + rh - 1) {
                clear(world, px, py, mats.wall_type, rng);
            }
        }
        gv.protected_structures.push((rx - 8, ry - 8, rw + 16, rh + 16));
    }
    // `HouseBuilder.cs:397-402`: the Place chain between PlaceEmptyRooms and
    // AgeRoom, in C# order — PlaceStairs, PlaceDoors, PlacePlatforms,
    // PlaceSupportBeams, PlaceBiomeSpecificPriorityTool, FillRooms.
    place_stairs(world, &rooms, mats.platform_style, mats.wall_type, rng);
    place_doors(world, &rooms, mats.door_style, rng);
    place_platforms(world, &rooms, mats.platform_style);
    place_support_beams(world, &rooms, &mats, rng);
    place_biome_specific_priority_tool(world, &rooms, house, ctx, rng);
    fill_rooms(world, &rooms, house, &mats, rng);
    // `HouseBuilder.cs:403-406`: `AgeRoom` dispatches on the family builder —
    // Wood's base chain plus the six `*HouseBuilder.AgeRoom` overrides.
    for &room in &rooms {
        age_room_for(world, room, house, mats.tile_type, mats.wall_type, rng);
    }
    // `HouseBuilder.PlaceChests` (`HouseBuilder.cs:668-752`): the
    // `ChestChance` draw (all seven families are 1.0 in the shipped
    // configuration, so the gate never skips but always spends the draw),
    // then the ten random-column tries on each room's floor row, the linear
    // fallback and the ±30 / 1000-try sweep around the first room.
    if rng.next_f64() > chances.get(house) {
        // `PlaceChests`'s early return still falls through the rest of
        // `HouseBuilder.Place` (`HouseBuilder.cs:408-410`).
        finish_cave_house(world, &rooms, house, &mats, ctx, rng);
        return true;
    }
    let mut placed = false;
    for &room in &rooms {
        // `HouseBuilder.cs:677-680`: `num = room.Height - 1 + room.Y` (the
        // room's bottom frame row), `flag2 = num > (int)Main.worldSurface`,
        // `chestTileType = (flag2 && UsesContainers2) ? 467 : 21`, `chestStyle
        // = flag2 ? ChestStyle : 0`.
        let floor = room.1 + room.3 - 1;
        let (chest_kind, style) = house_chest_kind_style(
            floor,
            world.world_surface,
            mats.chest_style,
            mats.uses_containers2,
        );
        for _ in 0..10 {
            let cx = rng.range(2, room.2 - 2) + room.0;
            // `HouseBuilder.cs:683`: `WorldGen.AddBuriedChest(cx, floor, 0,
            // notNearOtherChests: false, chestStyle, trySlope: false,
            // chestTileType)` — the full core: its scan + per-row vetoes
            // (`WorldGen.cs:36305-36379`), style/kind dispatch, `errorWorld`
            // draws and `PlaceChest(i - 1, num7 - 1)` (`:36622`).
            if fallback_buried_chest(
                world,
                gv,
                flags,
                cx,
                floor,
                chest_kind,
                style,
                stock.as_deref_mut(),
                rng,
            ) {
                placed = true;
                break;
            }
        }
        if placed {
            break;
        }
        for cx in (room.0 + 2)..=(room.0 + room.2 - 2) {
            if fallback_buried_chest(
                world,
                gv,
                flags,
                cx,
                floor,
                chest_kind,
                style,
                stock.as_deref_mut(),
                rng,
            ) {
                placed = true;
                break;
            }
        }
        if placed {
            break;
        }
    }
    if !placed {
        // `HouseBuilder.cs:704-735`: the second pass re-tries on each room's
        // CEILING row (`num2 = room2.Y - 1`) with the same ten-columns-then-
        // linear order — its own `flag3 = num2 > worldSurface` kind/style
        // pick. The first pass's failure must therefore spend these draws
        // too. `AddBuriedChest(cx, num2)` still scans down (`num7` is the
        // top frame row when the row above the roof is air) and places at
        // `num7 - 2` top-left.
        for &room in &rooms {
            let ceil = room.1 - 1;
            let (chest_kind, style) = house_chest_kind_style(
                ceil,
                world.world_surface,
                mats.chest_style,
                mats.uses_containers2,
            );
            for _ in 0..10 {
                let cx = rng.range(2, room.2 - 2) + room.0;
                if fallback_buried_chest(
                    world,
                    gv,
                    flags,
                    cx,
                    ceil,
                    chest_kind,
                    style,
                    stock.as_deref_mut(),
                    rng,
                ) {
                    placed = true;
                    break;
                }
            }
            if placed {
                break;
            }
            for cx in (room.0 + 2)..=(room.0 + room.2 - 2) {
                if fallback_buried_chest(
                    world,
                    gv,
                    flags,
                    cx,
                    ceil,
                    chest_kind,
                    style,
                    stock.as_deref_mut(),
                    rng,
                ) {
                    placed = true;
                    break;
                }
            }
            if placed {
                break;
            }
        }
    }
    if !placed {
        // `HouseBuilder.cs:740-751`: the ±30 / 1000-try sweep around the first
        // room — a direct `WorldGen.AddBuriedChest(i2, num3, 0,
        // notNearOtherChests: false, chestStyle3, trySlope: false,
        // chestTileType3)` per try, routed through the ported core (the
        // unbounded `SolidTile` scan + per-row vetoes, the style/kind
        // dispatch and `PlaceChest(i - 1, num7 - 1)`).
        for _ in 0..1000 {
            let cx = rng.range(rooms[0].0 - 30, rooms[0].0 + 30);
            let cy = rng.range(rooms[0].1 - 30, rooms[0].1 + 30);
            let (chest_kind, style) = house_chest_kind_style(
                cy,
                world.world_surface,
                mats.chest_style,
                mats.uses_containers2,
            );
            if fallback_buried_chest(
                world,
                gv,
                flags,
                cx,
                cy,
                chest_kind,
                style,
                stock.as_deref_mut(),
                rng,
            ) {
                break;
            }
        }
    }
    // `HouseBuilder.cs:408-410`: `PlaceBiomeSpecificTool`, `PaintSeedHouses`,
    // then `WoodHouseBuilder.Place`'s `RainbowifyOnTenthAnniversaryWorlds`
    // (`WoodHouseBuilder.cs:40-44`).
    finish_cave_house(world, &rooms, house, &mats, ctx, rng);
    true
}

/// The tail of `HouseBuilder.Place` (`HouseBuilder.cs:408-410`) shared by the
/// normal and chest-gated paths: `PlaceBiomeSpecificTool` → `PaintSeedHouses`
/// → (Wood) `RainbowifyOnTenthAnniversaryWorlds` (`WoodHouseBuilder.cs:40-44`).
fn finish_cave_house(
    world: &mut World,
    rooms: &[(i32, i32, i32, i32)],
    house: HouseType,
    mats: &HouseMaterials,
    ctx: &mut HouseContext,
    rng: &mut super::Rng,
) {
    place_biome_specific_tool(world, rooms, house, ctx, rng);
    paint_seed_houses(world, rooms, mats);
    if house == HouseType::Wood {
        rainbowify_on_tenth(world, rooms, mats.tile_type, rng);
    }
}

/// `WorldGen.oceanDepths` (`WorldGen.cs:10989-11000`) — the `beachDistance`
/// 380 slice (the `buried_chest.rs` copy).
fn ocean_depths(world: &World, x: i32, y: i32, ocean_level: f64) -> bool {
    if y as f64 > ocean_level {
        return false;
    }
    x < 380 || x > world.width - 380
}

/// The `:17117`+`:17120` / `:17174`+`:17177` y draw: the CLASSIC band is drawn
/// first (unconditionally), then a remix world redraws over its own band.
/// The `hi <= lo` guard replaces the C# `Next(min, max)` min>max throw on a
/// degenerate/fixture world; unlike `PassRng::range`, it spends no draw on
/// the empty band (the guard's whole point).
fn draw_cave_y(
    rng: &mut super::Rng,
    classic_lo: i32,
    classic_hi: i32,
    remix_lo: i32,
    remix_hi: i32,
    remix: bool,
) -> i32 {
    let mut y = if classic_hi > classic_lo {
        rng.range(classic_lo, classic_hi)
    } else {
        classic_lo
    };
    if remix {
        y = if remix_hi > remix_lo {
            rng.range(remix_lo, remix_hi)
        } else {
            remix_lo
        };
    }
    y
}

/// One `AddBuriedChest(x, y, 0, false, -1, false, 0)` call plus its stocking
/// (`:17024`/`:17050`; the `buried_chest.rs` core + the `chest_stock` seam).
/// Returns whether the chest was placed.
#[allow(clippy::too_many_arguments)]
fn place_buried_chest_at(
    world: &mut World,
    gv: &mut super::pipeline::GenVars,
    x: i32,
    y: i32,
    world_surface: f64,
    rock_layer: f64,
    flags: super::buried_chest::ChestSeedFlags,
    rng: &mut super::Rng,
    stock: &mut Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> bool {
    let p = super::buried_chest::add_buried_chest(
        world,
        x,
        y,
        0,
        false,
        -1,
        false,
        0,
        world_surface,
        rock_layer,
        flags,
        gv.desert_hive_high,
        gv.desert_hive_low,
        &mut gv.hell_chest,
        &gv.hell_chest_item,
        rng,
    );
    match p {
        Some(p) => {
            super::chest_stock::stock_placed_chest_resolved(
                world,
                stock.as_deref_mut(),
                rng,
                p.x,
                p.y,
                // A06-0012 / WorldGen.cs:17133,17159,36435: the scatter calls
                // pass `chestStyle = -1`; `p.style` is the core-resolved
                // `num9` (separate `resolved_style` slot), not the argument.
                -1,
                p.style,
                p.kind,
                // A10-0006 / WorldGen.cs:36534,36647: the stocking main is the
                // placement core's resolved num10 (hell/desert/ice/getGood 52).
                p.main_item,
                false,
                Some(p.plain_wood),
                p.flag12,
                // A10-0001: carry the core-resolved flag2 alongside flag12.
                p.flag2,
            );
            true
        }
        None => false,
    }
}

/// The `UndergroundHousesAndBuriedChests` pass (`WorldGen.cs:17080-17238`):
/// the four `WorldGenRange` config counts (drawn by the step adapter in the
/// `:17095-17098` order) and then, each with its own `num5 = 10000` retry
/// budget, the cave-chest (`num2`), underworld-chest (`random2`), cave-house
/// (`random`) and desert-house (`num3`) loops.
///
/// The counts are `CaveHouseCount` 35-40 ×WorldArea, `CaveChestCount` 35-40
/// ×WorldArea, `UnderworldChestCount` 10-15 ×WorldWidth and
/// `AdditionalDesertHouseCount` 2 ×WorldArea (`Configuration.json:126-148`).
/// The cave-chest and house y bands are `[worldSurfaceHigh + 20, maxTilesY −
/// 230)` (`[worldSurface, maxTilesY − 400)` under remix); the underworld
/// band is `[UnderworldLayer, maxTilesY − 50)`.
///
/// The `dualDungeons` + `InAnyPotentialDungeonBounds` vetoes are applied in the
/// three loops below (`:17128-17132`, `:17154-17158`, `:17196-17200`).
/// Not ported: `skyblock`'s `denySomeGeneration`/`num = 100` arm (the step
/// adapter's gate).
#[allow(clippy::too_many_arguments)]
pub(crate) fn pass_cave_houses(
    world: &mut World,
    gv: &mut super::pipeline::GenVars,
    cave_house_count: i32,
    cave_chest_count: i32,
    underworld_chest_count: i32,
    additional_desert_house_count: i32,
    flags: super::buried_chest::ChestSeedFlags,
    // `int num = 10000; if (skyblockWorldGen) { num = 100; }`
    // (`WorldGen.cs:17084-17088`): the retry budget (`num5 = num` resets
    // before each of the four loops, `:17139`/`:17165`/...).
    placement_budget: i32,
    rng: &mut super::Rng,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> u32 {
    let layers = *gv.layers();
    let world_surface = layers.world_surface;
    let rock_layer = layers.rock_layer;
    let surface_high = layers.surface_high;
    let height = world.height;
    let remix = flags.remix;
    // `WorldGen.cs:17188`: the bigger-house clamp's floor shift
    // (`GetMaxPossibleRoomsInABigAbandonedHouse() * 10` = 70 / 300) and the
    // seven `CaveHouseBiome` chest chances, read once per pass.
    let room_headroom = max_possible_rooms(world) * 10;
    let chances = HouseChestChances::load();
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    // The two classic bands and the remix override share the shapes of
    // `:17117`/`:17120` (cave chest) and `:17174`/`:17177` (house).
    let cave_chest_lo = ((surface_high + 20.0 + rock_layer) / 2.0) as i32;
    let cave_chest_hi = height - 230;
    let house_lo = (surface_high + 20.0) as i32;
    let house_hi = height - 230;
    let remix_lo = world_surface as i32;
    let remix_hi = height - 400;
    let uw_lo = height - 200;
    let uw_hi = height - 50;
    let dual_dungeons = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    let mut placed = 0u32;
    // `CaveHouseBiome._builderContext` (`CaveHouseBiome.cs:11`): one context
    // per pass — `SharpenerCount`/`ExtractinatorCount` live across every
    // house of the pass, and `GenVars.extraBastStatueCount/Max`
    // (`WorldGen.cs:11264-11265`, `:11501-11510`) is the world-wide bast
    // statue budget (`Max = 2 + large-world bonus`).
    let mut ctx = HouseContext {
        extra_bast_statue_max: 2
            + if world.width >= 8400 {
                2
            } else if world.width >= 6400 {
                1
            } else {
                0
            },
        ..HouseContext::default()
    };

    // `:17109-17138`: the cave chests (`num2 = CaveChestCount`).
    let mut budget = placement_budget;
    let mut i = 0;
    while i < cave_chest_count && budget > 0 {
        // `:17116-17121`: x first, then the classic y and (remix) the redraw.
        let x = rng.range(20, world.width - 20);
        let y = draw_cave_y(
            rng,
            cave_chest_lo,
            cave_chest_hi,
            remix_lo,
            remix_hi,
            remix,
        );
        let wall = world.tile(x, y).map_or(0, |t| t.wall);
        if crate::scene::is_dungeon_wall(wall)
            || wall == 87
            || ocean_depths(world, x, y, ocean_level)
        {
            budget -= 1;
            continue;
        }
        // `:17128-17132`: `else if (SecretSeed.dualDungeons.Enabled &&
        // DungeonUtils.InAnyPotentialDungeonBounds(num6, num7)) { num5--; i--; }`.
        if dual_dungeons && intersects_any_potential_dungeon_bounds(world, &[(x, y, 1, 1)]) {
            budget -= 1;
            continue;
        }
        if place_buried_chest_at(
            world,
            gv,
            x,
            y,
            world_surface,
            rock_layer,
            flags,
            rng,
            &mut stock,
        ) {
            placed += 1;
            i += 1;
        } else {
            budget -= 1;
        }
    }

    // `:17031-17055`: the underworld chests (`random2 = UnderworldChestCount`).
    let mut budget = placement_budget;
    let mut j = 0;
    while j < underworld_chest_count && budget > 0 {
        let x = rng.range(20, world.width - 20);
        let y = if uw_hi > uw_lo {
            rng.range(uw_lo, uw_hi)
        } else {
            uw_lo
        };
        let wall = world.tile(x, y).map_or(0, |t| t.wall);
        if crate::scene::is_dungeon_wall(wall) {
            budget -= 1;
            continue;
        }
        // `:17154-17158`: the `dualDungeons` point veto.
        if dual_dungeons && intersects_any_potential_dungeon_bounds(world, &[(x, y, 1, 1)]) {
            budget -= 1;
            continue;
        }
        if place_buried_chest_at(
            world,
            gv,
            x,
            y,
            world_surface,
            rock_layer,
            flags,
            rng,
            &mut stock,
        ) {
            placed += 1;
            j += 1;
        } else {
            budget -= 1;
        }
    }

    // `:17057-17096`: the cave houses (`random = CaveHouseCount`), x from
    // `Next(80, width − 80)`.
    let mut budget = placement_budget;
    let mut k = 0;
    while k < cave_house_count && budget > 0 {
        let x = rng.range(80, world.width - 80);
        let mut y = draw_cave_y(rng, house_lo, house_hi, remix_lo, remix_hi, remix);
        // `:17179-17190`: the bigger-house origin clamp — the flag is re-read
        // per house (`errorWorld` spends a `Next(3)` here) and the floor shift
        // is `GetMaxPossibleRoomsInABigAbandonedHouse() * 10`.
        if bigger_abandoned_houses(world, rng) {
            let (lo, hi) = if remix {
                (remix_lo, remix_hi)
            } else {
                (house_lo, house_hi)
            };
            let min = lo + room_headroom;
            y = if min < hi { y.clamp(min, hi) } else { min };
        }
        if ocean_depths(world, x, y, ocean_level) {
            budget -= 1;
            continue;
        }
        // `:17196-17200`: the `dualDungeons` point veto.
        if dual_dungeons && intersects_any_potential_dungeon_bounds(world, &[(x, y, 1, 1)]) {
            budget -= 1;
            continue;
        }
        if place_cave_house(
            world,
            x,
            y,
            rng,
            gv,
            flags,
            chances,
            stock.as_deref_mut(),
            &mut ctx,
        ) {
            placed += 1;
            k += 1;
        } else {
            budget -= 1;
        }
    }

    // `:17097-17123`: the additional desert houses (`num3 =
    // AdditionalDesertHouseCount`), a `RandomRectanglePoint` over the hive
    // rect whose top is lifted to `worldSurface + 26` (a local copy in C#).
    if let Some(hive) = gv.desert_hive {
        if hive.w > 0 && hive.h > 0 {
            let mut rect = hive;
            if (rect.y as f64) < world_surface + 26.0 {
                let shift = (world_surface as i32 + 26) - rect.y;
                rect.y += shift;
                rect.h -= shift;
            }
            let mut budget = placement_budget;
            let mut l = 0;
            while l < additional_desert_house_count && budget > 0 {
                if rect.w <= 0 || rect.h <= 0 {
                    break;
                }
                // `RandomRectanglePoint` (`WorldGen.cs:27371-27374`): x then y.
                let x = rng.range(rect.x, rect.x + rect.w);
                let y = rng.range(rect.y, rect.y + rect.h);
                if place_cave_house(
                    world,
                    x,
                    y,
                    rng,
                    gv,
                    flags,
                    chances,
                    stock.as_deref_mut(),
                    &mut ctx,
                ) {
                    placed += 1;
                    l += 1;
                } else {
                    budget -= 1;
                }
            }
        }
    }
    placed
}

/// `CampsiteBiome.Place` (`CampsiteBiome.cs:9-116`): the desert campsite — the
/// `Circle(10)` total/solid gate, `Next(6,10)` radius + `Next(1,5)` blotch
/// scale, the 9-tile container/dungeon veto, the biome-dependent wall `type`,
/// the `Slime`+`Blotches` body (sand 53 → sandstone 397, walls), the downward
/// find and the tent/plant/campfire tail (the 3×2 `Place3x2` fire with the
/// `rainbowStuff` style-5 sheet and the `frameY +36` variant). The pass-level
/// origin loop is `WorldGen.cs:21199-21231`; the body below is the A4-14 port.
pub(crate) fn pass_campsites(world: &mut World, rng: &mut super::Rng) -> u32 {
    let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
    pass_campsites_protected(world, &mut protected, rng)
}

/// The same host block, taking the structure map's protected rect list
/// (`GenVars.structures` = `gv.protected_structures`): `CampsiteBiome.Place`
/// reads it at `structures.CanPlace` (`CampsiteBiome.cs:20`) and appends its
/// own `AddProtectedStructure(rect, 4)` (`:114`). `pipeline.rs::step_campsites`
/// calls this with `gv.protected_structures`; the two-argument
/// [`pass_campsites`] remains a test/back-compat wrapper.
pub(crate) fn pass_campsites_protected(
    world: &mut World,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> u32 {
    // `WorldGen.cs:21203`: `CampsiteCount` is the pass's `WorldGenRange` roll,
    // drawn once before the loop (`WorldArea`-scaled).
    let pass_config = super::config::WorldGenConfig::parse().pass("Micro Biomes");
    let count = pass_config
        .get_range("CampsiteCount")
        .map_or(6, |range| range.get_random(rng, world.width, world.height));
    // `:21204-21214`: the `num4 = 1000` candidate budget — `num4--` then
    // `if (num4 <= 0) break;`, so at most 999 `Place` calls.
    let mut budget = 1000;
    let mut placed = 0u32;
    while (placed as i32) < count {
        budget -= 1;
        if budget <= 0 {
            break;
        }
        // `:21215-21220`: `RandomWorldPoint(top, beachDistance, 200,
        // beachDistance)` — X then Y, `beachDistance = 380` (`:86914`).
        let top = if world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
        {
            (world.rock_layer as i32) / 4
        } else {
            world.world_surface as i32
        };
        let x = rng.range(380, world.width - 380);
        let y = rng.range(top, world.height - 200);
        // `WorldGen.cs:21222-21225`: `if (SecretSeed.dualDungeons.Enabled &&
        // DungeonUtils.InAnyPotentialDungeonBounds(origin4.X, origin4.Y)) {
        // flag2 = false; }` — the budget was already decremented above.
        if world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS)
            && intersects_any_potential_dungeon_bounds(world, &[(x, y, 1, 1)])
        {
            continue;
        }
        if place_campsite(world, x, y, protected, rng) {
            placed += 1;
        }
    }
    placed
}

/// The body of `CampsiteBiome.Place` for one candidate origin.
fn place_campsite(
    world: &mut World,
    ox: i32,
    oy: i32,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> bool {
    // `:11-17`: `Circle(10)` scanner (total = obj2, solid = obj).
    let mut total = 0i32;
    let mut solid = 0i32;
    for_circle(
        |x, y| {
            total += 1;
            if solid_or_sloped(world, x, y) {
                solid += 1;
            }
        },
        ox,
        oy,
        10,
        10,
    );
    if solid < total - 5 {
        return false;
    }
    let num = rng.range(6, 10);
    let num2 = rng.range(1, 5);
    if !can_place_rect(
        world,
        protected.as_slice(),
        ox - num,
        oy - num,
        num * 2,
        num * 2,
    ) {
        return false;
    }
    // `:23-35`: the 3+radius container/dungeon veto.
    let num3 = num + 3;
    for x in (ox - num3)..=(ox + num3) {
        for y in (oy - num3)..=(oy + num3) {
            if world.tile(x, y).is_some_and(|t| {
                t.active()
                    && (TILE_DUNGEON.contains(&t.kind)
                        || crate::tiledata::SET_IS_A_CONTAINER.has(t.kind)
                        || t.kind == 226
                        || t.kind == 237)
            }) {
                return false;
            }
        }
    }
    // `:36-66`: the wall `type` arms (the default is a wall family, not the
    // tent tile the old port painted).
    let mut wall_type = 196 + rng.range(0, 4) as u16;
    for x in (ox - num)..=(ox + num) {
        for y in (oy - num)..=(oy + num) {
            if let Some(t) = world.tile(x, y) {
                if t.active() {
                    match t.kind {
                        53 | 396 | 397 | 404 => wall_type = 171,
                        161 | 147 => wall_type = 40,
                        60 => wall_type = 204 + rng.range(0, 4) as u16,
                        367 => wall_type = 178,
                        368 => wall_type = 180,
                        _ => {}
                    }
                }
            }
        }
    }
    // `:67-69`: the `Slime(num)` + `Blotches(num2,num2,num2,1,1.0)` body.
    // `Shapes.Slime` emits its cells row by row; each cell's chain runs its
    // Blotches draws and then the per-cell `PlaceWall(type)` `SquareWallFrame`
    // rolls (`CampsiteBiome.cs:68`, A06-0016) on the same pass stream, so the
    // shape cells are materialised first and replayed in the same order.
    let mut shape: Vec<(i32, i32)> = Vec::new();
    let mut slime_cells: Vec<(i32, i32)> = Vec::new();
    for_slime(
        |x, y| slime_cells.push((x, y)),
        ox,
        oy,
        num,
        1.0,
        1.0,
    );
    for (x, y) in slime_cells {
        let mut wall_cells: Vec<(i32, i32)> = Vec::new();
        blotches(
            rng,
            x,
            y,
            num2,
            num2,
            num2,
            1,
            1.0,
            |bx, by| {
                shape.push((bx, by));
                // `Offset(0,-2)` then the tile/wall actions. The C# chain
                // is `OnlyTiles(53)` → `SetTile(397)` → `OnlyWalls(0)` →
                // `PlaceWall(type)` (`CampsiteBiome.cs:68`): a cell that
                // fails `OnlyTiles` never reaches the wall write.
                if world
                    .tile(bx, by - 2)
                    .is_some_and(|t| t.active() && t.kind == 53)
                {
                    // `Actions.SetTile(397)` clears everything but the
                    // wiring/actuator bits (the wall included), then writes
                    // the type — so the following `OnlyWalls(0)` always
                    // passes and the wall is placed.
                    set_tile_clear(world, bx, by - 2, 397);
                    wall_cells.push((bx, by - 2));
                }
            },
        );
        for (wx, wy) in wall_cells {
            // `Actions.PlaceWall(type)` (`Actions.cs:538-545`): the wall
            // write + five `SquareWallFrame` calls.
            place_wall_action(world, rng, wx, wy, wall_type);
        }
    }
    // The second `ModShapes.All(data)` sweep (no offset): clear, drain, wall.
    for &(x, y) in &shape {
        clear_tile_keep(world, x, y);
        set_liquid(world, x, y, crate::tile::LiquidKind::Water, 0);
        if !has_real_wall(world, x, y) {
            // `OnlyWalls(0)` → `Actions.PlaceWall(type)` (`CampsiteBiome.cs:69`):
            // wall 0 or a pre-laid baseline wall (C# wall 0 under the mountain).
            place_wall_action(world, rng, x, y, wall_type);
        }
    }
    // `:70-73`: `Searches.Down(10)` for solid.
    let Some(result_y) = find_down_solid(world, ox, oy, 10) else {
        return false;
    };
    let num4 = result_y - 1;
    // `:74-119`: the tent / plant / chest decoration tail.
    let flag = rng.next() % 2 == 0;
    if rng.next() % 10 != 0 {
        let num5 = rng.range(1, 4);
        let num6 = if flag { 4 } else { -(num / 2) };
        for m in 0..num5 {
            let num7 = rng.range(1, 3);
            for n in 0..num7 {
                // `:85`: `WorldGen.PlaceTile(origin.X + num6 - m, num4 - n,
                // 332, mute: true)` rides the PlaceTile default arm; the raw
                // `put()` wipes liquid/wall frames that PlaceTile keeps
                // (A06-0113).
                let _ = house_place_tile(world, rng, ox + num6 - m, num4 - n, 332, 0, false);
            }
        }
    }
    let num8 = (num - 3) * if flag { -1 } else { 1 };
    if rng.next() % 10 != 0 {
        // `CampsiteBiome.cs:92`: `WorldGen.PlaceTile(origin.X + num8, num4, 186)`
        // → `Place3x2` (`WorldGen.cs:60591-60600`), style 0 (the PlaceTile
        // default), with the PlaceTile gates and the frame-important mark.
        let _ = house_place_tile(world, rng, ox + num8, num4, 186, 0, false);
    }
    if rng.next() % 10 != 0 {
        // `:94-103`: `PlaceTile(origin.X, num4, 215, ...)` → `Place3x2`, with
        // `SecretSeed.rainbowStuff` selecting the style-5 sheet.
        let style = if world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::RAINBOW_STUFF)
        {
            5
        } else {
            0
        };
        // `Main.tileFrameImportant[215] = true` (`Main.cs:7409`) — like the
        // other worldgen sites (cactus, temple), the save-backed mirror must
        // carry the bit or the load-time framer autotiles the fire and drops
        // the stored frames.
        if world.frame_important.len() <= 215 {
            world
                .frame_important
                .resize(crate::tiledata::TILE_COUNT, false);
        }
        world.frame_important[215] = true;
        // `:98-102`: `PlaceTile(origin.X, num4, 215, mute: true[, style 5])`
        // rides the PlaceTile prologue (inactive-anchor `Clear(Tile|TilePaint|
        // Slope)`, `WorldGen.cs:60070-60079`) before `Place3x2`
        // (`:60593-60600`, A06-0113).
        let _ = house_place_tile(world, rng, ox, num4, 215, style, false);
        // `:104-112`: once the fire placed, shift the whole 3×2 footprint to
        // the `frameY +36` variant (`frameY` 36/54 instead of 0/18).
        if world
            .tile(ox, num4)
            .is_some_and(|t| t.active() && t.kind == 215)
        {
            for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (-1, -1), (1, -1)] {
                if let Some(t) = world.tile_mut(ox + dx, num4 + dy) {
                    t.frame_y += 36;
                }
            }
        }
    }
    // `CampsiteBiome.cs:114`: `structures.AddProtectedStructure(new Rectangle(
    // origin.X - num, origin.Y - num, num * 2, num * 2), 4)` —
    // `Rectangle.Inflate(4, 4)` grows the rect by 4 on every side.
    protected.push((ox - num - 4, oy - num - 4, num * 2 + 8, num * 2 + 8));
    true
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`) with `AddSpikeCaves`'s
/// temporary `Main.tileSolid[225] = true` under `notTheBees`
/// (`WorldGen.cs:24371-24375`: the flag is restored at `:24407-24410`).
fn spike_solid_tile(world: &World, x: i32, y: i32, not_the_bees: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && (crate::tiledata::TILE_SOLID.has(t.kind) || (not_the_bees && t.kind == 225))
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `WorldGen.countTiles(x, y, jungle: false, lavaOk: true)`
/// (`WorldGen.cs:9498-9587`) as `AddSpikeCaves` calls it
/// (`WorldGen.cs:24386`, `:24396`) with `maxTileCount = 3500` (`:24352`).
/// Returns `(numTileCount, shroomCount)` — the latter is the global
/// `WorldGen.shroomCount` the retry loop reads (`:24397-24400`). The walk is
/// the recursive `nextCount` order (left, right, up, down) over an explicit
/// stack; only open cells enter the visited set (`:9577-9585`), so a solid
/// boundary cell re-runs the counters per open neighbour, exactly like the
/// C#. `jungle: false` bails on any non-baseline non-zero wall (the port's
/// pre-laid terrain walls 1/2/187/216 read as 0, `:9539-9543`); `lavaOk`
/// never bails.
fn spike_count_tiles(world: &World, x: i32, y: i32, not_the_bees: bool) -> (i32, i32) {
    const MAX_TILE_COUNT: i32 = 3500;
    let mut tiles = 0i32;
    let mut shroom = 0i32;
    let mut seen: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::new();
    let mut stack = vec![(x, y)];
    while let Some((cx, cy)) = stack.pop() {
        if tiles >= MAX_TILE_COUNT {
            continue;
        }
        if cx <= 1 || cx >= world.width - 1 || cy <= 1 || cy >= world.height - 1 {
            tiles = MAX_TILE_COUNT;
            continue;
        }
        if seen.contains(&(cx, cy)) {
            continue;
        }
        let Some(t) = world.tile(cx, cy) else {
            continue;
        };
        if t.wall == 244 {
            tiles = MAX_TILE_COUNT;
            continue;
        }
        if t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer {
            tiles = MAX_TILE_COUNT;
            continue;
        }
        if t.wall != 0 && !BASELINE_WALLS.contains(&t.wall) {
            tiles = MAX_TILE_COUNT;
            continue;
        }
        if t.active() && t.kind == 70 {
            shroom += 1;
        }
        if !spike_solid_tile(world, cx, cy, not_the_bees) {
            seen.insert((cx, cy));
            tiles += 1;
            // The recursive `nextCount` order is left, right, up, down
            // (`WorldGen.cs:9581-9584`); push in reverse for the LIFO pop.
            stack.push((cx, cy + 1));
            stack.push((cx, cy - 1));
            stack.push((cx + 1, cy));
            stack.push((cx - 1, cy));
        }
    }
    (tiles, shroom)
}

/// `WorldGen.AddSpikeCaves` (`WorldGen.cs:24348-24411`): the world-size
/// 3/5/7 + `Next(2)` pit count, the `[200, width-200)` x and
/// `[(int)(worldSurface + rockLayer) / 2, height - 230)` y bands (the remix
/// redraw `[worldSurface, rockLayer)`), the `countTiles(jungle: false,
/// lavaOk: true)` gate `[500, 3500)` with the `maxTilesX / 2` retry budget
/// (retries draw `[rockLayer + 30, height - 230)` and `shroomCount > 1`
/// forces zero), then `SpikePitBiome.Place` (`SpikePitBiome.cs:8-56`, the
/// body below). `spans` is no longer read (the jungle band was the old
/// stand-in).
pub(crate) fn pass_spike_pits(
    world: &mut World,
    spans: &super::biomes::BiomeSpans,
    rock_layer: f64,
    rng: &mut super::Rng,
) -> u32 {
    let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
    pass_spike_pits_protected(world, spans, rock_layer, &mut protected, rng)
}

/// The same host block, taking the structure map's protected rect list
/// (`GenVars.structures` = `gv.protected_structures`): `SpikePitBiome.Place`
/// reads it at `structures.CanPlace(bounds, 2)` (`SpikePitBiome.cs:46`) and
/// appends its own `AddProtectedStructure(bounds, 2)` (`:54`). `pipeline.rs::
/// step_spike_pits` calls this entry point directly (`pipeline.rs:5886`); the
/// four-argument [`pass_spike_pits`] wrapper stays as a test/local helper.
pub(crate) fn pass_spike_pits_protected(
    world: &mut World,
    _spans: &super::biomes::BiomeSpans,
    rock_layer: f64,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> u32 {
    // `:24352-24353`: `maxTileCount = 3500`; `int num = Main.maxTilesX / 2`.
    let max_attempts = world.width / 2;
    // `:24354-24367`: `GetWorldSize()` 3/5/7 plus `genRand.Next(2)`.
    let base = if world.width <= 4200 {
        3
    } else if world.width <= 6400 {
        5
    } else {
        7
    };
    let count = base + rng.next_max(2);
    // `:24368-24369`: `num3 = 500`, `num4 = 3500`.
    let min_tiles = 500;
    let max_tiles = 3500;
    // `:24371-24375` / `:24407-24410`: the notTheBees solidity flip.
    let not_the_bees = world
        .seeds
        .contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let world_surface = world.world_surface;
    let mut placed = 0u32;
    for _ in 0..count {
        let mut num5 = 0;
        // `:24380-24385`: x, the classic y, then the remix y redraw.
        let mut x = rng.range(200, world.width - 200);
        let mut y = rng.range(
            ((world_surface + rock_layer) as i32) / 2,
            world.height - 230,
        );
        if remix {
            y = rng.range(world_surface as i32, rock_layer as i32);
        }
        // `:24386-24401`: the tile-count gate and its retry loop.
        let (mut num6, _) = spike_count_tiles(world, x, y, not_the_bees);
        while (num6 >= max_tiles || num6 < min_tiles) && num5 < max_attempts {
            num5 += 1;
            x = rng.range(200, world.width - 200);
            y = rng.range(rock_layer as i32 + 30, world.height - 230);
            if remix {
                y = rng.range(world_surface as i32, rock_layer as i32);
            }
            let (tiles, shroom) = spike_count_tiles(world, x, y, not_the_bees);
            num6 = tiles;
            if shroom > 1 {
                num6 = 0;
            }
        }
        // `:24402-24405`: `if (num5 < num) spikePitBiome.Place(new Point(x, y), ...)`.
        if num5 < max_attempts {
            if place_spike_pit(world, x, y, rock_layer, rng, not_the_bees, protected) {
                placed += 1;
            }
        }
    }
    placed
}

#[allow(clippy::too_many_arguments)]
fn place_spike_pit(
    world: &mut World,
    ox: i32,
    oy: i32,
    rock_layer: f64,
    rng: &mut super::Rng,
    not_the_bees: bool,
    protected: &mut Vec<(i32, i32, i32, i32)>,
) -> bool {
    let _ = rock_layer;
    // `SpikePitBiome.cs:10-13`: the origin-solid/wall-3 veto (with
    // `AddSpikeCaves`'s temporary `tileSolid[225] = true` under notTheBees)
    // and the `Searches.Down(100)`.
    if spike_solid_tile(world, ox, oy, not_the_bees)
        && world.tile(ox, oy).is_some_and(|t| t.wall == 3)
    {
        return false;
    }
    // `:14`: `Searches.Down(100)` + `Conditions.IsSolid` — tile 225 is
    // already `tileSolid` in the boot table (`Main.cs:10522`), so
    // `is_solid_condition` sees the hive tile as solid here too, matching
    // `AddSpikeCaves`'s temporary flip (`WorldGen.cs:24371-24375`).
    let Some(oy) = find_down_solid(world, ox, oy, 100) else {
        return false;
    };
    let num: u16 = if world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES) {
        225
    } else {
        1
    };
    // `:16-23`: the 8×1 gate 4 tiles left of the origin, scanned down 5.
    let mut gate = false;
    for y in oy..oy + 5 {
        let mut all = true;
        for x in (ox - 4)..(ox + 4) {
            if !world.tile(x, y).is_some_and(|t| t.active() && t.kind == num) {
                all = false;
            }
        }
        if all {
            gate = true;
            break;
        }
    }
    if !gate {
        return false;
    }
    // `:24-42`: the three 4-step circle+blotch shapes. `ShapeData` is a
    // `HashSet<Point16>` filled by inserts with removals only, so C#
    // `ModShapes.All` walks each set in insertion order; keep that order
    // (Vec + membership set) — the rim passes mutate tiles mid-walk.
    let mut shape1: Vec<(i32, i32)> = Vec::new();
    let mut shape1_seen: std::collections::HashSet<(i32, i32)> =
        std::collections::HashSet::new();
    let mut shape2: Vec<(i32, i32)> = Vec::new();
    let mut shape2_seen: std::collections::HashSet<(i32, i32)> =
        std::collections::HashSet::new();
    let mut shape3: Vec<(i32, i32)> = Vec::new();
    let mut shape3_seen: std::collections::HashSet<(i32, i32)> =
        std::collections::HashSet::new();
    for i in 0..4 {
        let r = rng.range(8, 10) + i;
        for_circle(
            |x, y| {
                blotches(rng, x, y, 3, 3, 3, 3, 0.3, |bx, by| {
                    // `GenAction.cs:19` stores shape data RELATIVE to the
                    // biome origin; the consumers below add `(ox, oy)` once.
                    let p = (bx - ox, by - oy);
                    if shape1_seen.insert(p) {
                        shape1.push(p);
                    }
                });
            },
            ox,
            oy + 5 * i + 5,
            r,
            r,
        );
    }
    for i in 0..4 {
        let r = rng.range(6, 7) + i;
        for_circle(
            |x, y| {
                blotches(rng, x, y, 3, 3, 3, 3, 0.3, |bx, by| {
                    let p = (bx - ox, by - oy);
                    if shape2_seen.insert(p) {
                        shape2.push(p);
                    }
                });
            },
            ox,
            oy + 2 * i + 12,
            r,
            r,
        );
    }
    for k in 0..4 {
        let r = rng.range(4, 5) + k / 2;
        for_circle(
            |x, y| {
                blotches(rng, x, y, 3, 3, 3, 3, 0.3, |bx, by| {
                    let p = (bx - ox, by - oy);
                    if shape3_seen.insert(p) {
                        shape3.push(p);
                    }
                });
            },
            ox,
            oy + (7.5 * k as f64) as i32 - 10,
            r,
            r,
        );
    }
    let shape4_orig = shape2.clone();
    // `SpikePitBiome.cs:42-44`: `shapeData4 = new ShapeData(shapeData2)`;
    // `shapeData2.Subtract(shapeData3)`; `shapeData4.Subtract(shapeData2)` —
    // removals keep the surviving insertion order.
    shape2.retain(|p| !shape3_seen.contains(p));
    let shape2_final: std::collections::HashSet<(i32, i32)> =
        shape2.iter().copied().collect();
    let shape4: Vec<(i32, i32)> = shape4_orig
        .into_iter()
        .filter(|p| !shape2_final.contains(p))
        .collect();
    // `ShapeData.GetBounds(origin, shape1, shape3)`.
    let mut minx = i32::MAX;
    let mut miny = i32::MAX;
    let mut maxx = i32::MIN;
    let mut maxy = i32::MIN;
    for &(x, y) in shape1.iter().chain(shape3.iter()) {
        minx = minx.min(x);
        miny = miny.min(y);
        maxx = maxx.max(x);
        maxy = maxy.max(y);
    }
    // `SpikePitBiome.cs:45-49`: `bounds = ShapeData.GetBounds(origin, shapeData,
    // shapeData3)` (un-inflated) then `structures.CanPlace(bounds, 2)`
    // (`StructureMap.cs:28` bounds-checks the original area; only the
    // protected-rect intersection `:32-39` and the active-tile scan `:40-53`
    // run over the padding-2-inflated rectangle).
    let bounds_x = ox + minx;
    let bounds_y = oy + miny;
    let bounds_w = maxx - minx;
    let bounds_h = maxy - miny;
    if bounds_x < 0
        || bounds_y < 0
        || bounds_x + bounds_w > world.width - 1
        || bounds_y + bounds_h > world.height - 1
    {
        return false;
    }
    let (bx, by, bw, bh) = (
        bounds_x - 2,
        bounds_y - 2,
        bounds_w + 4,
        bounds_h + 4,
    );
    for &(rx, ry, rw, rh) in protected.iter() {
        if bx < rx + rw && bx + bw > rx && by < ry + rh && by + bh > ry {
            return false;
        }
    }
    let mut blocked = false;
    'scan: for px in bx..bx + bw {
        for py in by..by + bh {
            if let Some(t) = world.tile(px, py) {
                if t.active() && !crate::tiledata::SET_GENERAL_PLACEMENT_TILES.has(t.kind) {
                    blocked = true;
                    break 'scan;
                }
            }
        }
    }
    if blocked {
        return false;
    }
    // `:46-47`: set the pit stone, clear the inner shape.
    for &(x, y) in &shape1 {
        set_tile_clear(world, ox + x, oy + y, num);
    }
    for &(x, y) in &shape3 {
        clear_tile_keep(world, ox + x, oy + y);
    }
    // `:48-53`: the spike rim, twice (the checkerboard pass second), in the
    // C# `ShapeData` insertion order of `shapeData4`.
    let spike_cells: Vec<(i32, i32)> = shape4;
    for &(x, y) in &spike_cells {
        let (px, py) = (ox + x, oy + y);
        if touching_air(world, px, py, true) && touching_kind(world, px, py, true, &[num]) {
            set_tile_clear(world, px, py, 48);
        }
    }
    for &(x, y) in &spike_cells {
        let (px, py) = (ox + x, oy + y);
        if px % 2 == 0
            && py % 2 == 0
            && touching_air(world, px, py, true)
            && touching_kind(world, px, py, false, &[48])
        {
            set_tile_clear(world, px, py, 48);
        }
    }
    // `SpikePitBiome.cs:54`: `structures.AddProtectedStructure(bounds, 2)` —
    // `Rectangle.Inflate(2, 2)` grows the bounds by 2 on every side.
    protected.push((
        ox + minx - 2,
        oy + miny - 2,
        maxx - minx + 4,
        maxy - miny + 4,
    ));
    true
}

/// `EnchantedSwordBiome.Place` (`EnchantedSwordBiome.cs:19-113`): the 50×50
/// dirt/stone scan, the 55-tile depth + solid-area find, the no-sand check,
/// the `Slime(20,NextDouble*0.5+0.8)` chamber with `Blotches(2,0.4)` and the
/// `Mound(14,14)` floor, the inner outline, the liquid fill, the vines and the
/// entrance/shaft plus the real/fake sword gate. The pass-level origin loop is
/// `WorldGen.cs:21146-21196`; the body below is the A4-16 port.
pub(crate) fn pass_sword_shrines(
    world: &mut World,
    surface: &[i32],
    rock_layer: f64,
    desert: (i32, i32),
    gen_world_surface: f64,
    rng: &mut super::Rng,
) -> u32 {
    let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
    pass_sword_shrines_protected(
        world,
        surface,
        rock_layer,
        desert,
        gen_world_surface,
        &mut protected,
        rng,
    )
}

/// The same host block, taking the structure map's protected rect list
/// (`GenVars.structures` = `gv.protected_structures`): `EnchantedSwordBiome.
/// Place` reads it at both `structures.CanPlace` calls
/// (`EnchantedSwordBiome.cs:76`, `:81`) and appends its own
/// `AddProtectedStructure(rect, 10)` (`:110`). `pipeline.rs::step_sword_shrines`
/// calls this entry point directly (`pipeline.rs:6238`); the [`pass_sword_shrines`]
/// wrapper stays as a test/local helper. `gen_world_surface` is
/// `GenVars.worldSurface` (`gv.world_surface_running`), distinct from
/// `Main.worldSurface` (`world.world_surface` = max column + 25).
pub(crate) fn pass_sword_shrines_protected(
    world: &mut World,
    surface: &[i32],
    rock_layer: f64,
    desert: (i32, i32),
    gen_world_surface: f64,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> u32 {
    // The vanilla origin model (`WorldGen.cs:21170-21184`) picks its own
    // candidates, so the pre-computed surface column and the desert band are
    // no longer inputs here (the 50×50 `{0,1}` scan below stays the gate).
    let _ = (surface, rock_layer, desert);
    // `:21150-21156`: `SwordShrineAttempts` + `SwordShrinePlacementChance`
    // from the pass's config view; tenth-anniversary worlds double the
    // attempts and halve the chance.
    let pass_config = super::config::WorldGenConfig::parse().pass("Micro Biomes");
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let mut attempts = pass_config
        .get_range("SwordShrineAttempts")
        .map_or(1, |range| range.get_random(rng, world.width, world.height));
    let mut chance = pass_config
        .get_f64("SwordShrinePlacementChance")
        .unwrap_or(0.5);
    if tenth {
        attempts *= 2;
        chance /= 2.0;
    }
    // `:21157-21161`: the error-world multiplier `6 / errorWorldAdjustment(1.0)`
    // (late-bound integer division), applied only when it exceeds 1.
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD)
    {
        let step = 6 / super::seed_tails::error_world_adjustment(1.0, world.micro_seeds);
        if step > 1 {
            attempts *= step;
            chance /= step as f64;
        }
    }
    let mut placed = 0u32;
    let dual_dungeons = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    for i in 0..attempts {
        // `:21167`: `(i == 0 && tenthAnniversaryWorldGen) ||
        // !(NextDouble() < num11)` — the first tenth-anniversary attempt makes
        // no draw.
        if !(i == 0 && tenth) && rng.next_f64() < chance {
            continue;
        }
        // `:21170-21194`: `while (num15++ <= Main.maxTilesX)` — up to
        // `width + 1` candidates, broken out of by a successful `Place`.
        for _ in 0..=world.width {
            // `:21172-21184`: Y first from `GenVars.worldSurface`
            // (`gen_world_surface`), then the `Next(2)` side and the X band.
            let mut y = gen_world_surface as i32 + rng.range(50, 100);
            // `:21173-21176`: the error-world Y re-roll - the `Next(3)` gate
            // (or `noSurface`) replaces Y with a `Next(Next(50,100) + surface,
            // UnderworldLayer - 100)` band, `UnderworldLayer = height - 200`.
            if world
                .micro_seeds
                .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD)
                && (rng.next_max(3) != 0
                    || world
                        .micro_seeds
                        .contains(crate::seeds::MicroSeedFlags::NO_SURFACE))
            {
                let dy = rng.range(50, 100);
                y = rng.range(gen_world_surface as i32 + dy, world.height - 300);
            }
            let x = if rng.next_max(2) == 0 {
                rng.range(50, (world.width as f64 * 0.3) as i32)
            } else {
                rng.range((world.width as f64 * 0.7) as i32, world.width - 50)
            };
            // `:24-39`: under `errorWorld` the scan threshold drops to 625 and
            // the depth gate lifts to 105 (`num2`).
            let big = world
                .micro_seeds
                .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD);
            // `:21-24`: the 50×50 scan (>= 1250 of tiles 0/1; >= 625 under
            // errorWorld).
            let mut dirt = 0;
            for px in (x - 25)..(x + 25) {
                for py in (y - 25)..(y + 25) {
                    if world
                        .tile(px, py)
                        .is_some_and(|t| t.active() && matches!(t.kind, 0 | 1))
                    {
                        dirt += 1;
                    }
                }
            }
            if dirt < (if big { 625 } else { 1250 }) {
                continue;
            }
            let origin_y = y;
            // `:35-44`: `num2` is 55 (105 under errorWorld).
            let num2 = if big { 105 } else { 55 };
            if origin_y <= num2 {
                continue;
            }
            // `:26-50`: `Searches.Up(num3)` for the first 1×num4 area with no
            // solid cell; `result.Y` must clear `num2`.
            let num3 = origin_y - num2;
            let num4 = num3.min(50);
            let mut result_y = None;
            for i in 0..num3 {
                let y = origin_y - i;
                let mut any_solid = false;
                for k in 0..num4 {
                    if is_solid_cond(world, x, y + k) {
                        any_solid = true;
                    }
                }
                if !any_solid {
                    result_y = Some(y);
                    break;
                }
            }
            // `:50-57`: a missing or too-shallow search is fatal only outside
            // errorWorld; its arm falls back to `origin.Y - 100`.
            let mut result_y = match result_y {
                Some(y) if y > num2 => y,
                _ => {
                    if !big {
                        continue;
                    }
                    origin_y - 100
                }
            };
            // `:51-57`: the no-sand check (`Searches.Up` for type 53) — only
            // outside errorWorld.
            let dist = origin_y - result_y;
            let mut sand = false;
            for i in 0..dist {
                if world
                    .tile(x, origin_y - i)
                    .is_some_and(|t| t.active() && t.kind == 53)
                {
                    sand = true;
                    break;
                }
            }
            if sand && !big {
                continue;
            }
            result_y += 50;
            let point = (x, origin_y + 20);
            let point2 = (x, origin_y + 30);
            // `:65-84`: the two CanPlace rectangles (21/467 invalidated).
            let num5 = 0.8 + rng.next_f64() * 0.5;
            let rect1 = (
                point.0 - (20.0 * num5) as i32,
                point.1 - 20,
                (40.0 * num5) as i32,
                40,
            );
            if !can_place_shrine(world, rect1.0, rect1.1, rect1.2, rect1.3, 0, protected) {
                continue;
            }
            let rect2 = (x, result_y + 10, 1, origin_y - result_y - 9);
            if !can_place_shrine(world, rect2.0, rect2.1, rect2.2, rect2.3, 2, protected) {
                continue;
            }
            // `:85-88`: `dualDungeons` rejects when either rectangle touches a
            // potential dungeon bounds (the `GenVars.dungeonGenVars` quads).
            if dual_dungeons
                && intersects_any_potential_dungeon_bounds(world, &[rect1, rect2])
            {
                continue;
            }
            // `:89-90`: `Slime(20, num5, 1.0)` + `Blotches(2, 0.4)` → ClearTile.
            // C# `ShapeData` is a `HashSet<Point16>` (`ShapeData.cs:11`) that
            // `ModShapes.All` (`ModShapes.cs:17`) walks in insertion order, so
            // `shape`/`shape2` keep emission order (`Vec` + membership set)
            // instead of a sorted `BTreeSet` — the vine/grass RNG draws bind
            // per cell in that order.
            let mut shape: Vec<(i32, i32)> = Vec::new();
            let mut shape_set: std::collections::HashSet<(i32, i32)> =
                std::collections::HashSet::new();
            for_slime(
                |sx, sy| {
                    blotches(rng, sx, sy, 2, 2, 2, 2, 0.4, |bx, by| {
                        let rel = (bx - point.0, by - point.1);
                        if shape_set.insert(rel) {
                            shape.push(rel);
                        }
                        clear_tile_keep(world, bx, by);
                    });
                },
                point.0,
                point.1,
                20,
                num5,
                1.0,
            );
            // `:91-92`: `Mound(14,14)` + `Blotches(2,1,0.8)` → SetTile(0).
            let mut shape2: Vec<(i32, i32)> = Vec::new();
            let mut shape2_set: std::collections::HashSet<(i32, i32)> =
                std::collections::HashSet::new();
            for_mound(
                |sx, sy| {
                    blotches(rng, sx, sy, 2, 1, 2, 1, 0.8, |bx, by| {
                        set_tile_clear(world, bx, by, 0);
                        let rel = (bx - point2.0, by - point2.1);
                        if shape2_set.insert(rel) {
                            shape2.push(rel);
                        }
                    });
                },
                point2.0,
                point2.1,
                14,
                14,
            );
            // `:93`: `shapeData.Subtract(shapeData2, point, point2)` — the
            // removals keep the surviving cells' insertion order.
            for &(sx, sy) in &shape2 {
                shape_set.remove(&(point2.0 - point.0 + sx, point2.1 - point.1 + sy));
            }
            shape.retain(|c| shape_set.contains(c));
            // `:94`: the inner outline → tile 2.
            let outline: Vec<(i32, i32)> = shape
                .iter()
                .copied()
                .filter(|&(sx, sy)| {
                    neighbour_dirs(true)
                        .iter()
                        .any(|(dx, dy)| !shape_set.contains(&(sx + dx, sy + dy)))
                })
                .collect();
            for (sx, sy) in outline {
                set_tile_clear(world, point.0 + sx, point.1 + sy, 2);
            }
            // `:95`: the water fill inside the -40..40 × 0..40 mask.
            for &(sx, sy) in &shape {
                let (px, py) = (point.0 + sx, point.1 + sy);
                if (-40..=40).contains(&sx)
                    && (0..=40).contains(&sy)
                    && world.tile(px, py).is_none_or(|t| !t.active())
                {
                    set_liquid(world, px, py, crate::tile::LiquidKind::Water, 255);
                }
            }
            // `:96`: `PlaceWall(68)` (`Actions.cs:538-545`: wall write + five
            // `SquareWallFrame` calls, A06-0016) then `OnlyTiles(2)`, `Offset(0,1)",
            // `ActionVines(3,5,382)`.
            for &(sx, sy) in &shape {
                let (px, py) = (point.0 + sx, point.1 + sy);
                if world.tile(px, py).is_some() {
                    place_wall_action(world, rng, px, py, 68);
                }
                if world.tile(px, py).is_some_and(|t| t.active() && t.kind == 2) {
                    let len = rng.range(3, 6);
                    let mut i = 0;
                    while i < len && world.tile(px, py + 1 + i).is_none_or(|t| !t.active()) {
                        // `ActionVines.cs:25-28`: only `type = 382` and
                        // `active(true)`; liquid, frames, paint/slope and
                        // wall frames are left untouched (no put()/Clear).
                        if let Some(t) = world.tile_mut(px, py + 1 + i) {
                            t.kind = 382;
                            t.flags |= FLAG_ACTIVE;
                        }
                        i += 1;
                    }
                }
            }
            // `:97-106`: the 1-in-3 entrance shaft.
            if rng.next_f64() <= 0.3333333
                || world
                    .seeds
                    .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
            {
                let mut data: BTreeSet<(i32, i32)> = BTreeSet::new();
                for yy in (result_y + 10)..=origin_y {
                    blotches(rng, x, yy, 2, 2, 2, 2, 0.2, |bx, by| {
                        if world.tile(bx, by).is_some_and(|t| t.active()) {
                            if world
                                .tile(bx, by)
                                .is_some_and(|t| matches!(t.kind, 191 | 192))
                            {
                                return;
                            }
                        }
                        clear_tile_keep(world, bx, by);
                        data.insert((bx - x, by - (result_y + 10)));
                        // `Expand(1)` + `OnlyTiles(53)` + `SetTile(397)`.
                        for dx in -1..=1 {
                            for dy in -1..=1 {
                                if world
                                    .tile(bx + dx, by + dy)
                                    .is_some_and(|t| t.active() && t.kind == 53)
                                {
                                    set_tile_clear(world, bx + dx, by + dy, 397);
                                    data.insert((bx + dx - x, by + dy - (result_y + 10)));
                                }
                            }
                        }
                    });
                }
            }
            // `:107-114`: the real/fake sword gate (the config is 1.0, but the
            // draw is mandatory). `PlaceTile(..., 187/186, mute: true,
            // forced: false, -1, 17/15)` routes 186/187 to `Place3x2`
            // (`WorldGen.cs:60591-60600`): the 3×2 framed object, frameX
            // `54 * style + {0, 18, 36}`, frameY 0/18.
            if rng.next_f64() <= 1.0 {
                place_3x2_sword(world, point2.0, point2.1 - 15, 187, 17);
            } else {
                place_3x2_sword(world, point2.0, point2.1 - 15, 186, 15);
            }
            // `:115-116`: `shape2` offset up twice, only tile 2, `ActionGrass`.
            for &(sx, sy) in &shape2 {
                let px = point2.0 + sx;
                let mut py = point2.1 + sy - 1;
                if world.tile(px, py).is_some_and(|t| t.active() && t.kind == 2) {
                    py -= 1;
                    if world.tile(px, py).is_none_or(|t| !t.active())
                        && world.tile(px, py - 1).is_none_or(|t| !t.active())
                    {
                        // `ActionGrass.cs:14`: `Utils.SelectRandom(_random,
                        // {3, 73})` = `objs[Next(2)]`, then `PlaceTile(x, y,
                        // pick, mute: true)` (`WorldGen.cs:59939-60177`).
                        let grass = if rng.chance(2) { 3 } else { 73 };
                        place_flower_tile(world, rng, px, py, grass);
                    }
                }
            }
            // `EnchantedSwordBiome.cs:110`:
            // `structures.AddProtectedStructure(rect1, 10)` —
            // `Rectangle.Inflate(10, 10)` grows rect1 by 10 on every side.
            protected.push((rect1.0 - 10, rect1.1 - 10, rect1.2 + 20, rect1.3 + 20));
            placed += 1;
            break;
        }
    }
    placed
}

/// `DungeonUtils.IntersectsAnyPotentialDungeonBounds`
/// (`DungeonUtils.cs:2162-2175`, called from `EnchantedSwordBiome.cs:85-88`):
/// walks the `GenVars.dungeonGenVars` entries the dual-dungeon `SecretSeed`
/// exposes (`WorldGen.cs:11483-11486`); a classic world has ONE entry
/// (`WorldGen.cs:11370-11371`), whose port stand-in (`settle_liquids::dungeon_context`)
/// is the right-side quad, so a classic world checks that quad only unless
/// `MicroSeedFlags::DUAL_DUNGEONS` is set (which adds the mirrored left quad).
/// The quads come from `CreatePotentialDungeonBounds` (`DungeonCrawler.cs:109`;
/// edges/middle `DungeonUtils.cs:2123-2126`) with the default `percentOnTop`:
/// `(GenVars.worldSurfaceHigh + 10.0) / maxTilesY` when
/// `SpecialSeedFeatures.DungeonEntranceIsUnderground` (drunk or noSurface,
/// `SpecialSeedFeatures.cs:65-75`), else `(Main.worldSurface + 10.0) /
/// maxTilesY` (`DungeonUtils.cs:2115-2118`).
pub(crate) fn intersects_any_potential_dungeon_bounds(
    world: &World,
    rects: &[(i32, i32, i32, i32)],
) -> bool {
    let entrance_underground = world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        || world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    let dual_dungeons = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    let quads: &[bool] = if dual_dungeons { &[false, true] } else { &[false] };
    for &left_dungeon in quads {
        let (_inner, outer) = super::dungeon_genvars::create_potential_dungeon_bounds(
            world.width,
            world.height,
            world.world_surface,
            world.surface_high,
            world.height - 200,
            left_dungeon,
            entrance_underground,
        );
        for &(x, y, w, h) in rects {
            if x < outer.right() && x + w > outer.left() && y < outer.bottom() && y + h > outer.top()
            {
                return true;
            }
        }
    }
    false
}

/// `StructureMap.CanPlace(area, validTiles, padding)` for the sword shrine:
/// `TileID.Sets.GeneralPlacementTiles` with 21/467 invalidated. The bounds
/// gate is on the ORIGINAL area (`StructureMap.cs:28`); the protected-rect
/// intersection (`:32-39`) and the active-tile scan (`:40-53`) run over the
/// padding-inflated rectangle.
fn can_place_shrine(
    world: &World,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    padding: i32,
    protected: &[(i32, i32, i32, i32)],
) -> bool {
    if x < 0 || y < 0 || x + w > world.width - 1 || y + h > world.height - 1 {
        return false;
    }
    let (bx, by, bw, bh) = (x - padding, y - padding, w + padding * 2, h + padding * 2);
    for &(rx, ry, rw, rh) in protected {
        if bx < rx + rw && bx + bw > rx && by < ry + rh && by + bh > ry {
            return false;
        }
    }
    for px in bx..bx + bw {
        for py in by..by + bh {
            if let Some(t) = world.tile(px, py) {
                if t.active()
                    && (!crate::tiledata::SET_GENERAL_PLACEMENT_TILES.has(t.kind)
                        || matches!(t.kind, 21 | 467))
                {
                    return false;
                }
            }
        }
    }
    true
}

/// `WallID.Sets.AllowsPlantsToGrow` (`WallID.cs`): the walls whose plants
/// `PlaceTile`'s tile-3 arm accepts (`WorldGen.cs:60140`). Wall 0 is in the
/// set (the raw `CreateBoolSet(0, 150, ...)` list).
const ALLOWS_PLANTS_TO_GROW: [u16; 27] = [
    0, 150, 138, 145, 107, 152, 140, 139, 141, 106, 245, 315, 317, 63, 64, 65, 66, 67, 68, 69, 81,
    70, 264, 268, 265, 74, 80,
];

fn allows_plants_to_grow(wall: u16) -> bool {
    ALLOWS_PLANTS_TO_GROW.contains(&wall)
}

/// `WorldGen.InvalidTileForPilesOrSpeleothems` (`WorldGen.cs:39414-39429`):
/// out-of-world (`InWorld(x, y, 2)`) or inactive is valid; an active boulder
/// tile (`TileID.Sets.Boulders`, `SET_BOULDERS`) is invalid.
fn invalid_tile_for_piles_or_speleothems(world: &World, x: i32, y: i32) -> bool {
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return false;
    }
    world
        .tile(x, y)
        .is_some_and(|t| t.active() && crate::tiledata::SET_BOULDERS.has(t.kind))
}

/// `WorldGen.PlaceTile(i, j, 186/187, mute: true, forced: false, -1, 15/17)`
/// (`WorldGen.cs:59939-60073`, `:60591-60600`) → `WorldGen.Place3x2`
/// (`WorldGen.cs:52604-52734`) for the sword shrine sword:
/// - `PlaceTile`: bounds, the inactive-anchor `Collision.EmptyTile` gate and
///   the `Tile.Clear(Tile | TilePaint | Slope)` on the anchor cell (`:60070-60073`);
/// - `Place3x2`: bounds `5..=max-5`, the whole 3×2 box `(x-1..=x+1, y-1..=y)`
///   inactive, each floor cell `(i, y+1)` not an active boulder
///   (`:52648-52651`) and `SolidTile2` (`:52656-52659`), then the six writes
///   with `frameX = 54 * style + {0, 18, 36}` and `frameY = 0` / `18`.
fn place_3x2_sword(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    // `:59951`: `i >= 0 && j >= 0 && i < maxTilesX && j < maxTilesY`.
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return;
    }
    // `:59970`: `forced || Collision.EmptyTile(i, j) || !Main.tileSolid[num]`
    // — 186/187 are solid, so an active anchor returns without a write.
    if world.tile(x, y).is_some_and(|t| t.active()) {
        return;
    }
    // `:60070-60073`: `tile.Clear(Tile | TilePaint | Slope)` on the inactive
    // anchor cell (keeps the wall and the liquid);
    // [`clear_tile_and_paint_slope`] also clears the Glow flag
    // (`FLAG_FULLBRIGHT`) and the Echo coating (`ClearBlockPaintAndCoating`,
    // `Tile.cs:904-909`).
    clear_tile_and_paint_slope(world, x, y);
    // `:52606-52609`: the `Place3x2` 5-tile margin.
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag2 = true;
    for i in (x - 1)..=(x + 1) {
        for j in (y - 1)..=y {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag2 = false;
            }
        }
        // `:52648-52651`: `(type == 186 || type == 187) &&
        // InvalidTileForPilesOrSpeleothems(i, y + 1)`.
        if invalid_tile_for_piles_or_speleothems(world, i, y + 1) {
            flag2 = false;
        }
        // `:52656-52659`: `if (!SolidTile2(i, y + 1)) flag2 = false;`.
        if !solid_tile2(world, i, y + 1) {
            flag2 = false;
        }
    }
    if !flag2 {
        return;
    }
    // `:52709-52733`: the 3×2 frame grid.
    let base = (54 * style) as i16;
    for (dx, dy, frame_x, frame_y) in [
        (-1i32, -1i32, base, 0i16),
        (0, -1, base + 18, 0),
        (1, -1, base + 36, 0),
        (-1, 0, base, 18),
        (0, 0, base + 18, 18),
        (1, 0, base + 36, 18),
    ] {
        if let Some(t) = world.tile_mut(x + dx, y + dy) {
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
            t.frame_x = frame_x;
            t.frame_y = frame_y;
        }
    }
}

/// `WorldGen.PlaceTile` (`WorldGen.cs:59939-60177`, `:60831-60859`) for
/// `ActionGrass`'s `Utils.SelectRandom` pick of tile 3 or 73 (`mute: true`,
/// `forced: false`, style 0):
/// - head: bounds, the `Collision.EmptyTile` gate (`:59970`), the liquid
///   veto for tile 3 (`:60051-60068`) and the inactive `Tile.Clear(Tile |
///   TilePaint | Slope)` (`:60070-60073`);
/// - tile 3: `IsFitToPlaceFlowerIn(i, j, 3)` (`:58820-58840`) then the
///   `:60104-60177` branches — the tile 78/380/579 ground's
///   `NextFromList(22)` (+ `Next(3)` on 21/24/27/30/33/36/39/42), the
///   both-walls `AllowsPlantsToGrow` branch (`Next(50)`, else `Next(35) ||
///   wall 63..=70`, then `NextFromList(14)` or `Next(6)`), and the frameX
///   writes;
/// - tile 73: the default arm (`:60831-60845`) — active, type 73, frame 0,
///   no draws.
/// Returns whether the cell ended active (the C# `result`, `:60852-60859`;
/// `mute` adds no draws — the net branch only messages).
fn place_flower_tile(world: &mut World, rng: &mut super::Rng, x: i32, y: i32, kind: u16) -> bool {
    if (kind as usize) >= crate::tiledata::TILE_COUNT {
        return false;
    }
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return false;
    }
    // `:59970`: `forced || Collision.EmptyTile(i, j) || !Main.tileSolid[num]`.
    let empty = world.tile(x, y).is_none_or(|t| !t.active());
    if !empty && crate::tiledata::TILE_SOLID.has(kind) {
        return false;
    }
    // `:60051-60068`: the liquid veto (tile 3 is in the list; 73 is not).
    if kind == 3 && world.tile(x, y).is_some_and(|t| t.liquid > 0) {
        return false;
    }
    // `:60070-60073`: `if (!tile.active()) tile.Clear(Tile | TilePaint | Slope)`
    // (also clears the Glow flag and the Echo coating via
    // [`clear_tile_and_paint_slope`]).
    if world.tile(x, y).is_some_and(|t| !t.active()) {
        clear_tile_and_paint_slope(world, x, y);
    }
    if kind == 3 {
        // `IsFitToPlaceFlowerIn(i, j, 3)` (`:58820-58840`): `if (y < 1 || y >
        // Main.maxTilesY - 1) return false` before the below-tile read, then
        // active, slope 0, not a half brick, and tile 2/78/380/477/579 (the
        // `:58829` list for `typeAttemptedToPlace == 3`).
        if y < 1 || y >= world.height {
            return false;
        }
        if y + 1 >= world.height {
            return false;
        }
        let Some(below) = world.tile(x, y + 1).copied() else {
            return false;
        };
        if !(below.active()
            && below.slope() == 0
            && !below.half_brick()
            && matches!(below.kind, 2 | 78 | 380 | 477 | 579))
        {
            return false;
        }
        // `:60120-60139`: the grass ground arm.
        if matches!(below.kind, 78 | 380 | 579) {
            const LIST: [i32; 22] = [
                6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 24, 27, 30, 33, 36, 39, 42,
            ];
            let mut num2 = LIST[rng.next_max(LIST.len() as i32) as usize];
            if matches!(num2, 21 | 24 | 27 | 30 | 33 | 36 | 39 | 42) {
                num2 += rng.next_max(3);
            }
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = kind;
                t.flags |= FLAG_ACTIVE;
                t.frame_x = (num2 * 18) as i16;
            }
            return true;
        }
        // `:60140-60176`: the wall branch.
        let wall_here = world.tile(x, y).map_or(0, |t| t.wall);
        if !(allows_plants_to_grow(wall_here) && allows_plants_to_grow(below.wall)) {
            return false;
        }
        let frame_x: i16 = if rng.next_max(50) == 0 {
            // `:60142-60153`: `Next(50) == 0` (num != 201 -> frameX 144).
            144
        } else if rng.next_max(35) == 0 || (63..=70).contains(&wall_here) {
            // `:60155-60168`: `Next(35) == 0` or the wall 63..70 band; the
            // 14-entry list (num 3 is neither 201 nor 637).
            const LIST: [i32; 14] = [6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];
            (LIST[rng.next_max(LIST.len() as i32) as usize] * 18) as i16
        } else {
            // `:60170-60175`: `genRand.Next(6) * 18`.
            (rng.next_max(6) * 18) as i16
        };
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
            t.frame_x = frame_x;
        }
        return true;
    }
    // `:60831-60845`: the default arm (tile 73) — active + type only, the
    // frame stays 0 from the Clear above, no draws.
    if kind == 73 {
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 73;
            t.flags |= FLAG_ACTIVE;
        }
        return true;
    }
    false
}

/// `HoneyPatchBiome.Place` (`HoneyPatchBiome.cs:9-58`): the honey pocket
/// beside a hive — the 15-disc scan gate (75 % of the solids are mud/hive
/// and 2+ hive tiles), the 8-disc solid gate (20+), the important-location
/// scan, then the radial-dithered honey-block fill, the 3-tall honey
/// pocket, the mud rim and the honey cap.
///
/// The `structures` map's `CanPlace`/`AddProtectedStructure` pair rides the
/// caller's `protected` rect list (the port's structure-map stand-in, the
/// same neighbour-rect idiom the other micro passes document).
pub(crate) fn place_honey_patch(
    world: &mut World,
    ox: i32,
    oy: i32,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> bool {
    // `:11-13`: the origin must not be an active solid tile.
    if world.tile(ox, oy).is_some_and(|t| t.active()) && solid_tile(world, ox, oy) {
        return false;
    }
    // `:14-18`: the `Searches.Down(80)` + `Conditions.IsSolid` find — the
    // origin cell itself counts (i = 0), and the predicate is the raw
    // `tileSolid` table (`Conditions.cs:119-133`), so a solid-top/platform/
    // sloped origin counts even though `WorldGen.SolidTile` rejected it in
    // the gate above; the result is 2 tiles lower.
    let (mut px, mut py) = match find_down_solid(world, ox, oy, 80) {
        Some(y) => (ox, y + 2),
        None => return false,
    };
    // `:19-25`: the 15-circle scan — the solids, the mud/hive count and the
    // hive count; the gates are 75 % and 2+.
    let mut solid = 0i32;
    let mut mud_hive = 0i32;
    let mut hive = 0i32;
    for_circle(
        |x, y| {
            if !solid_or_sloped(world, x, y) {
                return;
            }
            solid += 1;
            match world.tile(x, y).map(|t| t.kind) {
                Some(59) | Some(60) => mud_hive += 1,
                _ => {}
            }
            if world.tile(x, y).map(|t| t.kind) == Some(60) {
                hive += 1;
            }
        },
        px,
        py,
        15,
        15,
    );
    // The C# gate is `obj2 / obj >= 0.75 && obj3 >= 2` — the hive count
    // (the 60 tiles) must clear 2.
    if (mud_hive * 4) < (solid * 3) || hive < 2 {
        return false;
    }
    // `:26-31`: the 8-circle solid gate (20+).
    let mut solid8 = 0i32;
    for_circle(
        |x, y| {
            if solid_or_sloped(world, x, y) {
                solid8 += 1;
            }
        },
        px,
        py,
        8,
        8,
    );
    if solid8 < 20 {
        return false;
    }
    // `:32-35`: `structures.CanPlace(new Rectangle(result.X - 8, result.Y - 8,
    // 16, 16))` (`StructureMap.cs:19-22` → `TileID.Sets.GeneralPlacementTiles`,
    // padding 0): the world-bounds gate, the protected-rect intersection and
    // the active-tile scan over the 16×16 box.
    if !can_place_general(world, (px - 8, py - 8, 16, 16), protected) {
        return false;
    }
    // `:60-83`'s TooCloseToImportantLocations: the underworld band
    // (`Main.UnderworldLayer` = `maxTilesY - 200`, `Main.cs:2790`) and the
    // 150-tile 10-step scan for the hive tile 226 and the walls 83/3/87.
    if py >= world.height - 200 - 30 {
        return false;
    }
    'scan: for sx in (px - 150..px + 150).step_by(10) {
        if sx <= 0 || sx > world.width - 1 {
            continue;
        }
        for sy in (py - 150..py + 150).step_by(10) {
            if sy <= 0 || sy > world.height - 1 {
                continue;
            }
            if let Some(t) = world.tile(sx, sy) {
                if (t.active() && t.kind == 226) || t.wall == 83 || t.wall == 3 || t.wall == 87 {
                    return false;
                }
            }
        }
    }
    // `:37`: `Circle(8)` + `RadialDither(0,10)` + `IsSolid` + `SetTile(229)`.
    for_circle(
        |x, y| {
            let dx = (x - px) as f64;
            let dy = (y - py) as f64;
            let dist = (dx * dx + dy * dy).sqrt();
            let dither = (dist / 10.0).clamp(0.0, 1.0);
            if rng.next_f64() > dither && solid_or_sloped(world, x, y) {
                set_tile_clear(world, x, y, 229);
            }
        },
        px,
        py,
        8,
        8,
    );
    // `:38-41`: `Circle(4,3)` + `Blotches()` + `IsSolid` + `ClearTile` +
    // `RectangleMask(-6,6,0,3)` (the pocket data) + `SetLiquid(2)`.
    let mut pocket: BTreeSet<(i32, i32)> = BTreeSet::new();
    for_circle(
        |x, y| {
            blotches(rng, x, y, 2, 2, 2, 2, 0.3, |bx, by| {
                if !solid_or_sloped(world, bx, by) {
                    return;
                }
                clear_tile_keep(world, bx, by);
                // `HoneyPatchBiome.cs:43`: `SetLiquid(2)` comes AFTER
                // `RectangleMask(-6, 6, 0, 3)` — only the pocket gets honey.
                if (-6..=6).contains(&(bx - px)) && (0..=3).contains(&(by - py)) {
                    pocket.insert((bx - px, by - py));
                    set_liquid(world, bx, by, crate::tile::LiquidKind::Honey, 255);
                }
            });
        },
        px,
        py,
        4,
        3,
    );
    // `:42-44`: `new Point(px,py+1)`, `InnerOutline(data)`, `IsEmpty`,
    // `RectangleMask(-6,6,1,3)`, `SetTile(59)`.
    for &(dx, dy) in &pocket {
        let is_outline = neighbour_dirs(true)
            .iter()
            .any(|(ox, oy)| !pocket.contains(&(dx + ox, dy + oy)));
        if !is_outline {
            continue;
        }
        let (tx, ty) = (px + dx, py + 1 + dy);
        // RectangleMask y in 1..=3 relative to the (px, py+1) origin.
        if !(1..=3).contains(&dy) {
            continue;
        }
        if world.tile(tx, ty).is_some_and(|t| !t.active()) {
            set_tile_clear(world, tx, ty, 59);
        }
    }
    // `:45-47`: `All(data)` (origin px,py), `Expand(1)`, `IsBelowHeight(py)`,
    // `IsNotSolid`, `NoLiquid(2)`, `SetTile(229)`.
    for &(cx, cy) in &pocket {
        for ex in -1..=1 {
            for ey in -1..=1 {
                let (tx, ty) = (px + cx + ex, py + cy + ey);
                if ty < py {
                    continue;
                }
                if solid_or_sloped(world, tx, ty) {
                    continue;
                }
                if world.tile(tx, ty).is_some_and(|t| {
                    t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Honey
                }) {
                    continue;
                }
                set_tile_clear(world, tx, ty, 229);
            }
        }
    }
    protected.push((px - 8, py - 8, 16, 16));
    true
}

// --- the living mahogany trees (S1-K-2 wave A) -------------------------------

/// `StructureMap.CanPlace(area, padding: 0)` (`StructureMap.cs:19-52`): the
/// world-bounds gate, the protected-rect intersection scan and the
/// active-tile validity sweep over `TileID.Sets.GeneralPlacementTiles`
/// (`TileID.cs:311`, the generated `SET_GENERAL_PLACEMENT_TILES`). The
/// port's `protected` vec is the structure-map stand-in (the same
/// neighbour-rect idiom the honey patches document).
fn can_place_rect(
    world: &World,
    protected: &[(i32, i32, i32, i32)],
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    if x < 0 || y < 0 || x + w > world.width - 1 || y + h > world.height - 1 {
        return false;
    }
    for &(rx, ry, rw, rh) in protected {
        if x < rx + rw && x + w > rx && y < ry + rh && y + h > ry {
            return false;
        }
    }
    for px in x..x + w {
        for py in y..y + h {
            if let Some(t) = world.tile(px, py) {
                if t.active() && !crate::tiledata::SET_GENERAL_PLACEMENT_TILES.has(t.kind) {
                    return false;
                }
            }
        }
    }
    true
}

/// `Conditions.IsSolid` (`Conditions.cs:84-98`): `InWorld(x, y, 10)` then
/// active + `Main.tileSolid`.
fn is_solid_cond(world: &World, x: i32, y: i32) -> bool {
    if x < 10 || y < 10 || x >= world.width - 10 || y >= world.height - 10 {
        return false;
    }
    world
        .tile(x, y)
        .is_some_and(|t| t.active() && crate::tiledata::TILE_SOLID.has(t.kind))
}

/// `Actions.SetTile(383/384)` (`Actions.cs:203-236`) with the default
/// `clearTile: true`: `Tile.Clear(~(Wiring | Actuator))` (`Tile.cs:744-790`)
/// wipes everything but the wiring/actuator state, then the kind is set
/// active. The port's `Tile` carries no wiring bits; the actuator/inactive
/// flags survive. The `setSelfFrames`/`SetFrames` framing is deferred to the
/// post-pipeline `frame_world`/`frame_walls` (the port's framing seam — the
/// same deferral every micro pass documents).
fn set_tile_clear(world: &mut World, x: i32, y: i32, kind: u16) {
    {
        let Some(t) = world.tile_mut(x, y) else {
            return;
        };
        let keep = t.flags & (crate::tile::FLAG_ACTUATOR | crate::tile::FLAG_INACTIVE);
        *t = Tile::default();
        t.kind = kind;
        t.flags = FLAG_ACTIVE | keep;
    }
    // `Clear(~(Wiring | Actuator))` also runs `ClearBlockPaintAndCoating` and
    // `ClearWallPaintAndCoating` (`Tile.cs:759-766`, `:904-916`): the block
    // Echo coating and the wall paint/Glow/Echo coating live in `World::extras`
    // (`world.rs`), so wipe them with the tile.
    world.set_extras_at(world.index(x, y), 0);
}

/// `WorldUtils.ClearTile` (`WorldUtils.cs:53-63` → `Tile.ClearTile`,
/// `Tile.cs:123-128`): slope/half-brick cleared, active + inactive off —
/// the kind, wall, frames and liquid survive (the cave-house interior
/// `clear` above rides the same `Tile.clear_tile`). The `frameNeighbors`
/// re-framing rides the deferred framing seam.
pub(crate) fn clear_tile_keep(world: &mut World, x: i32, y: i32) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.flags &= !(FLAG_ACTIVE | crate::tile::FLAG_INACTIVE | crate::tile::FLAG_HALF_BRICK);
    t.set_slope(0);
}

/// `Modifiers.SkipTiles` (`Modifiers.cs:392-416`): an active tile of a
/// listed kind fails the cell; inactive cells pass through.
fn skip_tiles(world: &World, x: i32, y: i32, kinds: &[u16]) -> bool {
    match world.tile(x, y) {
        Some(t) if t.active() && kinds.contains(&t.kind) => false,
        _ => true,
    }
}

/// `Modifiers.SkipWalls` (`Modifiers.cs:461-481`).
fn skip_walls(world: &World, x: i32, y: i32, walls: &[u16]) -> bool {
    !world.tile(x, y).is_some_and(|t| walls.contains(&t.wall))
}

/// The mahogany trunk/branch/root tile chain's shared guards:
/// `SkipTiles(21, 467, 226, 237)` + `SkipWalls(87)`
/// (`MahoganyTreeBiome.cs:55-57,75,79-80,87`).
fn mahogany_guard(world: &World, x: i32, y: i32) -> bool {
    skip_tiles(world, x, y, &[21, 467, 226, 237]) && skip_walls(world, x, y, &[87])
}

/// `Shapes.Rectangle(w, h)` (`Shapes.cs:146-179`): x-major over
/// `[origin.X, origin.X + w)` × `[origin.Y, origin.Y + h)`.
fn rect_gen(
    world: &mut World,
    ox: i32,
    oy: i32,
    w: i32,
    h: i32,
    mut apply: impl FnMut(&mut World, i32, i32),
) {
    for x in ox..ox + w {
        for y in oy..oy + h {
            apply(world, x, y);
        }
    }
}

/// `ShapeBranch.PerformSegment` (`ShapeBranch.cs:30-44`): the size×size
/// grid of start offsets, each a `PlotLine(jump: false)` (`Utils.cs:2238-
/// 2292`, the shared `desert_entrances::plot_line`) to the shared end.
fn branch_segment(
    world: &mut World,
    start: (i32, i32),
    end: (i32, i32),
    size: i32,
    apply: &mut impl FnMut(&mut World, i32, i32),
) {
    let size = size.max(1);
    let half = size >> 1;
    for i in -half..size - half {
        for j in -half..size - half {
            let (sx, sy) = (start.0 + i, start.1 + j);
            super::desert_entrances::plot_line(
                |x, y| apply(world, x, y),
                sx,
                sy,
                end.0,
                end.1,
                false,
            );
        }
    }
}

/// `ShapeBranch(angle, distance)` (`ShapeBranch.cs:25-75`): the offset
/// `(int)(cos·d), (int)(sin·d)`, the main segment of width `(int)(len/6)`,
/// then `(int)(len/8)` side twigs — each the remainder vector rotated by
/// `(NextDouble·0.5 + 1) · ±1` (the `NextDouble` draws before the `Next(2)`,
/// `:63`) and scaled 0.75. The endpoints feed the leaf canopies
/// (`OutputEndpoints`, `:52`/`:67`). `Utils.RotatedBy` (`Utils.cs:1686-1695`).
fn shape_branch(
    world: &mut World,
    origin: (i32, i32),
    angle: f64,
    distance: f64,
    rng: &mut super::Rng,
    endpoints: &mut Vec<(i32, i32)>,
    apply: &mut impl FnMut(&mut World, i32, i32),
) {
    let off = (
        (angle.cos() * distance) as i32,
        (angle.sin() * distance) as i32,
    );
    let len = ((off.0 as f64) * (off.0 as f64) + (off.1 as f64) * (off.1 as f64)).sqrt();
    let size = (len / 6.0) as i32;
    let end = (origin.0 + off.0, origin.1 + off.1);
    endpoints.push(end);
    branch_segment(world, origin, end, size, apply);
    let twigs = (len / 8.0) as i32;
    for i in 0..twigs {
        let t = (i as f64 + 1.0) / (twigs as f64 + 1.0);
        let point = ((t * off.0 as f64) as i32, (t * off.1 as f64) as i32);
        let (rx, ry) = ((off.0 - point.0) as f64, (off.1 - point.1) as f64);
        let rot = (rng.next_f64() * 0.5 + 1.0) * if rng.range(0, 2) != 0 { 1.0 } else { -1.0 };
        let (c, s) = (rot.cos(), rot.sin());
        let vx = (rx * c - ry * s) * 0.75;
        let vy = (rx * s + ry * c) * 0.75;
        let point2 = (vx as i32 + point.0, vy as i32 + point.1);
        endpoints.push((point2.0 + origin.0, point2.1 + origin.1));
        branch_segment(
            world,
            (point.0 + origin.0, point.1 + origin.1),
            (point2.0 + origin.0, point2.1 + origin.1),
            size - 1,
            apply,
        );
    }
}

/// `ShapeRoot(angle, distance)` (`ShapeRoot.cs:17-54`): the tapering root
/// walk — `distance·0.85` steps, the size lerped 4→1, the angle jittered by
/// two `NextFloat` draws per step (`:35`, `(float)NextDouble`,
/// `Utils.cs:1198-1201`) and folded toward straight-down (`:36`).
fn shape_root(
    world: &mut World,
    origin: (i32, i32),
    base_angle: f64,
    distance: f64,
    rng: &mut super::Rng,
    apply: &mut impl FnMut(&mut World, i32, i32),
) {
    const HALF_PI_F32: f64 = 1.5707963705062866;
    let mut x = origin.0 as f64;
    let mut y = origin.1 as f64;
    let mut angle = base_angle;
    let mut step = 0.0;
    while step < distance * 0.85 {
        let t = step / distance;
        let size = 4.0 + (1.0 - 4.0) * t; // Utils.Lerp(4, 1, t)
        x += angle.cos();
        y += angle.sin();
        let f1 = rng.next_f64() as f32 as f64;
        let f2 = rng.next_f64() as f32 as f64;
        angle += f1 - 0.5 + f2 * (base_angle - HALF_PI_F32) * 0.1 * (1.0 - t);
        let bound = 2.0 * (1.0 - 0.5 * t);
        angle = angle * 0.4
            + 0.45 * angle.clamp(base_angle - bound, base_angle + bound)
            + (base_angle + (HALF_PI_F32 - base_angle) * t) * 0.15;
        let n = size as i32;
        for i in 0..n {
            for j in 0..n {
                apply(world, x as i32 + i, y as i32 + j);
            }
        }
        step += 1.0;
    }
}

/// `MahoganyTreeBiome.Place` (`MahoganyTreeBiome.cs:11-93`): the living
/// mahogany tree of the underground jungle — the 6-wide solid floor find
/// (`Down(200)` + `IsSolid.AreaAnd(6, 1)`, `:13`), the ceiling find
/// (`Up(120)` + `AreaOr(6, 1)`, `:17`) with the 30..65-tile headroom gates,
/// the 60×90 `CanPlace` box (`:25`), the mud-dominance scanner gate (`:31-40`,
/// skipped on the drunk seed's 1-in-50 roll, `:29`), the sine-swayed trunk
/// of 5-tile segments (`:42-59`), the two side branches + the two top
/// branches (`:60-80`), the blotched leaf canopies at every branch endpoint
/// (`:81-84`), the four roots (`:85-88`) and the style-10 jungle chest
/// (`AddBuriedChest(result.X + 3, result.Y - 1, GetNextJungleChestItem(),
/// false, 10, false, 0)`, `:89`).
///
/// Deviations (ANALYSIS "Micro-biomes"): the `SetFrames` framing rides the
/// post-pipeline framing seam; the `Actions.PlaceWall(78)` `SquareWallFrame`
/// calls are live (A06-0016). The chest rides the shared
/// `buried_chest::add_buried_chest` core (the remix centre-bottom veto, the
/// special-seed arms and the stocking); the `dualDungeons` origin veto rides
/// [`pass_mahogany_trees`].
pub(crate) fn place_mahogany_tree(
    world: &mut World,
    ox: i32,
    oy: i32,
    world_surface: f64,
    rock_layer: f64,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
    jungle_cycle: &mut u32,
    stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> bool {
    // `:13`: the floor — Down(200) from (ox-3, oy), every row's 6 cells solid.
    let mut result = None;
    for i in 0..200 {
        let y = oy + i;
        if y >= world.height {
            break;
        }
        if (0..6).all(|k| is_solid_cond(world, ox - 3 + k, y)) {
            result = Some((ox - 3, y));
            break;
        }
    }
    let (rx, ry) = match result {
        Some(p) => p,
        None => return false,
    };
    // `:17`: the ceiling — Up(120) from (rx, ry-5), any of the 6 cells solid.
    let mut ceiling = None;
    for i in 0..120 {
        let y = ry - 5 - i;
        if (0..6).any(|k| is_solid_cond(world, rx + k, y)) {
            ceiling = Some(y);
            break;
        }
    }
    let cy = match ceiling {
        Some(y) if ry - 5 - y <= 60 => y,
        _ => return false,
    };
    // `:21`: the headroom floor.
    if ry - cy < 30 {
        return false;
    }
    // `:25`: the 60×90 placement box.
    if !can_place_rect(world, protected, rx - 30, ry - 60, 60, 90) {
        return false;
    }
    // `:29-41`: the mud-dominance gate — the drunk seed rolls Next(50) and
    // a 0 skips the scan; a classic world draws nothing here.
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    if !drunk || rng.range(0, 50) > 0 {
        // `Actions.TileScanner` (`Actions.cs:60-112`) over the 50×50 box.
        let mut counts = [0i32; 12];
        const KINDS: [u16; 12] = [0, 59, 60, 147, 161, 163, 200, 164, 1, 25, 203, 117];
        for x in rx - 25..rx + 25 {
            for y in ry - 25..ry + 25 {
                if let Some(t) = world.tile(x, y) {
                    if t.active() {
                        if let Some(idx) = KINDS.iter().position(|&k| k == t.kind) {
                            counts[idx] += 1;
                        }
                    }
                }
            }
        }
        let stone_evil = counts[8] + counts[9] + counts[10] + counts[11];
        let dirt_stone = counts[0] + stone_evil;
        let mud = counts[1] + counts[2];
        let ice = counts[4] + counts[5] + counts[6] + counts[7];
        // `:37`: snow+ice may not outnumber the mud, dirt+stone may not
        // outnumber the mud, and the mud needs 50+ cells.
        if counts[3] + ice > mud || dirt_stone > mud || mud < 50 {
            return false;
        }
    }
    // `:42-50`: the trunk height and the sway rolls.
    let segments = (ry - cy - 9) / 5;
    let trunk_h = segments * 5;
    let pi = std::f32::consts::PI as f64; // the C#'s 3.1415927410125732 literal
    let sway_freq = rng.next_f64() + 1.0;
    let mut sway_amp = rng.next_f64() + 2.0;
    if rng.range(0, 2) == 0 {
        sway_amp = -sway_amp;
    }
    // `:51-59`: the trunk — three rectangle chains per 5-tile segment.
    let mut prev = 0i32;
    for i in 0..segments {
        let off = (((i + 1) as f64 / 12.0 * sway_freq * pi).sin() * sway_amp) as i32;
        let shift = if off < prev { off - prev } else { 0 };
        let sx = rx + prev + shift;
        let sy = ry - (i + 1) * 5;
        // `:55`: the wood shell — RemoveWall + SetTile(383).
        rect_gen(world, sx, sy, 6 + (off - prev).abs(), 7, |w, x, y| {
            if mahogany_guard(w, x, y) {
                if let Some(t) = w.tile_mut(x, y) {
                    t.wall = 0; // Actions.RemoveWall (`Actions.cs:515-522`)
                }
                set_tile_clear(w, x, y, 383);
            }
        });
        // `:56`: the hollow interior — ClearTile + PlaceWall(78) (the wall
        // write + five `SquareWallFrame` calls, `Actions.cs:538-545`, A06-0016).
        rect_gen(world, sx + 2, sy, 2 + (off - prev).abs(), 5, |w, x, y| {
            if mahogany_guard(w, x, y) {
                clear_tile_keep(w, x, y);
                if w.tile(x, y).is_some() {
                    place_wall_action(w, rng, x, y, 78);
                }
            }
        });
        // `:57`: the 2×2 joint below the segment.
        rect_gen(world, rx + prev + 2, ry - i * 5, 2, 2, |w, x, y| {
            if mahogany_guard(w, x, y) {
                clear_tile_keep(w, x, y);
                if w.tile(x, y).is_some() {
                    place_wall_action(w, rng, x, y, 78);
                }
            }
        });
        prev = off;
    }
    // `:60-77`: the two side branches at 1/3 and 2/3 of the trunk height.
    let mut endpoints: Vec<(i32, i32)> = Vec::new();
    let mut side = if sway_amp < 0.0 { 0 } else { 6 };
    for j in 0..2 {
        let frac = (j as f64 + 1.0) / 3.0;
        let bx = side + ((segments as f64 * frac / 12.0 * sway_freq * pi).sin() * sway_amp) as i32;
        let mut angle = rng.next_f64() * 0.7853981852531433 - 0.7853981852531433 - 0.2;
        if side == 0 {
            angle -= 1.5707963705062866;
        }
        let dist = rng.range(12, 16) as f64;
        shape_branch(
            world,
            (rx + bx, ry - (trunk_h as f64 * frac) as i32),
            angle,
            dist,
            rng,
            &mut endpoints,
            &mut |w, x, y| {
                if mahogany_guard(w, x, y) {
                    set_tile_clear(w, x, y, 383);
                }
            },
        );
        side = 6 - side;
    }
    // `:78-80`: the two top branches.
    let top = ((segments as f64 / 12.0 * sway_freq * pi).sin() * sway_amp) as i32;
    for (dx, angle) in [(6, -0.6853981852531433), (0, -2.45619455575943)] {
        let dist = rng.range(16, 22) as f64;
        shape_branch(
            world,
            (rx + dx + top, ry - trunk_h),
            angle,
            dist,
            rng,
            &mut endpoints,
            &mut |w, x, y| {
                if mahogany_guard(w, x, y) {
                    set_tile_clear(w, x, y, 383);
                }
            },
        );
    }
    // `:81-84`: the leaf canopies — Circle(4) + Blotches(4, 2) at every
    // endpoint. `Modifiers.Blotches` (`Modifiers.cs:92-152`): two
    // NextDouble draws per cell (the first discarded), the 0.3 blotch
    // spreads the chain over a Next(-3,1)..Next(0,4) × Next(-1,1)..Next(0,2)
    // box; the plain cell otherwise.
    for &(ex, ey) in &endpoints {
        let r = 4i32;
        let sq = (r + 1) * (r + 1);
        for dy in -r..=r {
            let half = r.min(((sq - dy * dy) as f64).sqrt() as i32);
            for dx in -half..=half {
                let (cx, cy) = (ex + dx, ey + dy);
                let _ = rng.next_f64();
                let (x0, x1, y0, y1) = if rng.next_f64() < 0.3 {
                    (
                        cx + rng.range(-3, 1),
                        cx + rng.range(0, 4),
                        cy + rng.range(-1, 1),
                        cy + rng.range(0, 2),
                    )
                } else {
                    (cx, cx, cy, cy)
                };
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        if skip_tiles(world, x, y, &[383, 21, 467, 226, 237])
                            && skip_walls(world, x, y, &[78, 87])
                        {
                            set_tile_clear(world, x, y, 384);
                        }
                    }
                }
            }
        }
    }
    // `:85-88`: the four roots.
    for k in 0..4 {
        let angle = k as f64 / 3.0 * 2.0 + 0.57075;
        let dist = rng.range(40, 60) as f64;
        shape_root(world, (rx, ry), angle, dist, rng, &mut |w, x, y| {
            if mahogany_guard(w, x, y) {
                set_tile_clear(w, x, y, 383);
            }
        });
    }
    // `:89`: the jungle chest — the item draws at the call site (the C#
    // evaluates the argument before AddBuriedChest), then the full
    // `WorldGen.AddBuriedChest` core (`WorldGen.cs:36293-37984`): the
    // down-scan with the shimmer/231 aborts, the remix centre-bottom veto
    // (`:36361-36364`), the 5×5 boulder/altar exclusion, the errorWorld /
    // getGoodWorld / notTheBees special-seed arms and `PlaceChest(i - 1,
    // num7 - 1)` (`:36622`), then the style-10 jungle stocking.
    let main = super::structures::get_next_jungle_chest_item(jungle_cycle, rng);
    let flags = super::buried_chest::ChestSeedFlags {
        remix: world.seeds.contains(crate::seeds::SeedFlags::REMIX),
        get_good: world.seeds.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY),
        drunk: world.seeds.contains(crate::seeds::SeedFlags::DRUNK),
        anniversary: world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY),
        not_the_bees: world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES),
        dont_starve: world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE),
        no_traps: world.seeds.contains(crate::seeds::SeedFlags::NO_TRAPS),
        error_world: world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD),
        crimson: world.crimson,
        crimson_left: world.crimson_left,
        dual_dungeons: world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS),
    };
    // The style-10 jungle arm is the only reachable one: `main` is one of
    // {211, 212, 213, 964, 2292, 3017} (never 0), so the desert/hive and hell
    // arms are false and their `GenVars` counters are unused here.
    let mut hell_counter = 0usize;
    if let Some(placed) = super::buried_chest::add_buried_chest(
        world,
        rx + 3,
        ry - 1,
        main,
        false,
        10,
        false,
        0,
        world_surface,
        rock_layer,
        flags,
        0,
        0,
        &mut hell_counter,
        &[],
        rng,
    ) {
        // The stocking's band/context reads ride the pass's layer anchors —
        // `world.world_surface` is only published by the world tail, after
        // this step.
        let saved_surface = world.world_surface;
        let saved_rock = world.rock_layer;
        world.world_surface = world_surface;
        world.rock_layer = rock_layer;
        super::chest_stock::stock_placed_chest_resolved(
            world,
            stock,
            rng,
            placed.x,
            placed.y,
            10,
            placed.style,
            placed.kind,
            placed.main_item,
            false,
            Some(placed.plain_wood),
            placed.flag12,
            // A10-0040: carry the core-resolved flag2 too.
            placed.flag2,
        );
        world.world_surface = saved_surface;
        world.rock_layer = saved_rock;
    }
    // `:90`: the protected 60×60 box.
    protected.push((rx - 30, ry - 30, 60, 60));
    true
}

/// The Micro Biomes pass's mahogany block (`WorldGen.cs:21278-21297`): the
/// `LivingTreeCount` config roll (Min 6, Max 11, WorldWidth —
/// `worldgen_configuration.json:223-227`), then up to 20000 attempts at
/// `RandomWorldPoint(worldSurface + 50, 50, 500, 50)`
/// (`WorldGen.cs:27386-27389`: x = Next(50, maxX-50), y = Next(top,
/// maxY-500)) until the count is met.
pub(crate) fn pass_mahogany_trees(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    count: i32,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
    jungle_cycle: &mut u32,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> u32 {
    let y_lo = world_surface as i32 + 50;
    let y_hi = world.height - 500;
    // The sub-vanilla guard: the C#'s Next(top, maxY-500) throws on a
    // collapsed band; the port's 512-tall test worlds skip the block (the
    // same idiom the cave-house/spike-pit passes carry).
    if y_hi <= y_lo || world.width <= 100 {
        return 0;
    }
    let mut placed = 0u32;
    let mut attempts = 0;
    let dual_dungeons = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    while (placed as i32) < count && attempts < 20000 {
        let x = rng.range(50, world.width - 50);
        let y = rng.range(y_lo, y_hi);
        // `WorldGen.cs:21287-21292`: `flag = !(dualDungeons &&
        // InAnyPotentialDungeonBounds)`; a vetoed point still counts the
        // attempt (`num22++`) without a `Place`.
        let flag = !(dual_dungeons && intersects_any_potential_dungeon_bounds(world, &[(x, y, 1, 1)]));
        if flag
            && place_mahogany_tree(
                world,
                x,
                y,
                world_surface,
                rock_layer,
                protected,
                rng,
                jungle_cycle,
                stock.as_deref_mut(),
            )
        {
            placed += 1;
        }
        attempts += 1;
    }
    placed
}

/// `Shapes.Circle(r).Perform` (`Shapes.cs:33-49`), the square-radius
/// specialisation (`hr == vr`): **y-major** — rows `oy-r..=oy+r`, each row
/// spanning `ox ± min(r, (int)sqrt((r+1)² - dy²))`. The row-major cell
/// order is load-bearing for the per-cell `Blotches` draws.
fn circle_gen(
    world: &mut World,
    ox: i32,
    oy: i32,
    r: i32,
    mut apply: impl FnMut(&mut World, i32, i32),
) {
    let sq = (r + 1) * (r + 1);
    for y in oy - r..=oy + r {
        let dy = y - oy;
        let half = r.min(((sq - dy * dy) as f64).sqrt() as i32);
        for x in ox - half..=ox + half {
            apply(world, x, y);
        }
    }
}

/// `Modifiers.Blotches(scale)` (`Modifiers.cs:92-152`) at the
/// default 0.3 chance: two `NextDouble` draws per cell (the first
/// discarded), then the chain either spreads over a
/// `Next(1-scale, 1)..Next(0, scale)` × `Next(1-scale, 1)..Next(0, scale)`
/// box or applies to the plain cell. `apply` is the remaining chain.
fn blotched_gen(
    world: &mut World,
    rng: &mut super::Rng,
    cx: i32,
    cy: i32,
    scale: i32,
    apply: &mut impl FnMut(&mut World, i32, i32),
) {
    blotched_gen_with_rng(
        world,
        rng,
        cx,
        cy,
        scale,
        &mut |world: &mut World, _rng: &mut super::Rng, x: i32, y: i32| {
            apply(world, x, y);
        },
    );
}

/// [`blotched_gen`] with the pass stream threaded into the chain closure: the
/// C# Blotches draws its spread box, then runs the rest of the chain per cell
/// on the SAME `GenBase._random` (`Modifiers.cs:131-151`), so a `PlaceWall`
/// action inside the chain (`SquareWallFrame` reset roll, `Framing.cs:389-395`)
/// interleaves with the next cell's Blotches draws.
fn blotched_gen_with_rng(
    world: &mut World,
    rng: &mut super::Rng,
    cx: i32,
    cy: i32,
    scale: i32,
    apply: &mut impl FnMut(&mut World, &mut super::Rng, i32, i32),
) {
    let _ = rng.next_f64();
    let (x0, x1, y0, y1) = if rng.next_f64() < 0.3 {
        (
            cx + rng.range(1 - scale, 1),
            cx + rng.range(0, scale),
            cy + rng.range(1 - scale, 1),
            cy + rng.range(0, scale),
        )
    } else {
        (cx, cx, cy, cy)
    };
    for x in x0..=x1 {
        for y in y0..=y1 {
            apply(world, rng, x, y);
        }
    }
}

/// The shared `Modifiers.Blotches(scale = 2)` seam (W4-g40 entrance
/// residual): the desert entrances' five Blotches sites
/// (`AnthillEntrance.cs:26`, `LarvaHoleEntrance.cs:27`,
/// `ChambersEntrance.cs:29,44,49`) draw on the same chain semantics —
/// a thin `pub(crate)` wrapper over [`blotched_gen_with_rng`], so the chain
/// closure gets the pass stream for `PlaceWall`'s framing reset rolls.
pub(crate) fn blotched_gen_shared(
    world: &mut World,
    rng: &mut super::Rng,
    cx: i32,
    cy: i32,
    scale: i32,
    apply: &mut impl FnMut(&mut World, &mut super::Rng, i32, i32),
) {
    blotched_gen_with_rng(world, rng, cx, cy, scale, apply);
}

/// `Modifiers.OnlyTiles` (`Modifiers.cs:233-257`): the cell must be
/// active AND of a listed kind (unlike `SkipTiles`, inactive cells FAIL).
fn only_tiles(world: &World, x: i32, y: i32, kinds: &[u16]) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| t.active() && kinds.contains(&t.kind))
}

/// `ThinIceBiome.Place` (`ThinIceBiome.cs:9-34`, S1-K-2 wave C): the thin
/// ice sheet over the snow biome's underground pockets — the 50×50
/// `TileScanner(0, 59, 147, 1, 225)` gate (`:12-23`: hive 225 vetoes; the
/// snow 147 must strictly outnumber the mud 59 AND the dirt+stone {0,1}
/// — active cells only, air never counts),
/// then the shrinking blotched circles (`:24-31`): the radius rolls
/// `Next(10, 15)` once and steps down while > 5, each circle's x-offset
/// rolls `Next(-5, 5)`, the centre walks down by `radius - 2`; the first
/// chain (`Blotches(4)` + `OnlyTiles(147, 161, 224, 0, 1)` +
/// `SetTile(162, setSelfFrames: true)`) freezes the snow/ice/slush/air/
/// dirt into `BreakableIce` 162, the second (`Blotches(4)` + `HasLiquid()`
/// + `SkipTiles(21, 467, 226, 237)` + `SetTile(162)` + `SetLiquid(0, 0)`)
/// freezes and drains the liquid cells. `:32`: `AddStructure` of the
/// 50×50 box inflated by 8 — the *non-protected* list, which no vanilla
/// `CanPlace` reads (`StructureMap.cs:19-52,68-85`), so the port does not
/// register it (the mahogany/honey passes register PROTECTED rects).
///
/// Deviations (ANALYSIS "Micro-biomes"): the `setSelfFrames` framing rides
/// the post-pipeline `frame_world` seam (the 162 `IcesSnow` merge arm,
/// `WorldGen.cs:82040-82042`); the `dualDungeons` origin veto is deferred
/// with the seed; the snow-dominance gate is dead in the compact terrain
/// (one 147 row over the 161 shell — `terrain.rs:320-330`), so the pass
/// places nothing on a generated world until the faithful `Generate Ice
/// Biome` pass lands — the port still runs the exact searches/gates.
pub(crate) fn place_thin_ice(
    world: &mut World,
    ox: i32,
    oy: i32,
    rng: &mut super::Rng,
) -> bool {
    // `:11-15`: the TileScanner over the 50×50 box at (ox-25, oy-25) —
    // `Actions.TileScanner` (`Actions.cs:60-97`) counts active cells of
    // the listed kinds only; `Shapes.Rectangle` (`Shapes.cs:165-178`)
    // walks x-major, which the RNG-free scan does not observe.
    let mut counts = [0i32; 5];
    const KINDS: [u16; 5] = [0, 59, 147, 1, 225];
    for x in ox - 25..ox + 25 {
        for y in oy - 25..oy + 25 {
            if let Some(t) = world.tile(x, y) {
                if t.active() {
                    if let Some(idx) = KINDS.iter().position(|&k| k == t.kind) {
                        counts[idx] += 1;
                    }
                }
            }
        }
    }
    let dirt_stone = counts[0] + counts[3];
    let mud = counts[1];
    let snow = counts[2];
    // `:16-19`: any hive tile vetoes the spot.
    if counts[4] > 0 {
        return false;
    }
    // `:20-23`: snow must dominate BOTH the mud and the dirt+stone
    // (`dictionary[0] + dictionary[1]` — the ACTIVE dirt 0 and stone 1;
    // air is inactive and never counted).
    if snow <= mud || snow <= dirt_stone {
        return false;
    }
    // `:24-31`: the shrinking circles, stepping down.
    let mut y_off = 0i32;
    let mut r = rng.range(10, 15);
    while r > 5 {
        let x_off = rng.range(-5, 5);
        let (cx, cy) = (ox + x_off, oy + y_off);
        // `:28`: Blotches(4) + OnlyTiles(147, 161, 224, 0, 1) + SetTile(162).
        circle_gen(world, cx, cy, r, |w, x, y| {
            blotched_gen(w, rng, x, y, 4, &mut |w, bx, by| {
                if only_tiles(w, bx, by, &[147, 161, 224, 0, 1]) {
                    set_tile_clear(w, bx, by, 162);
                }
            });
        });
        // `:29`: Blotches(4) + HasLiquid() + SkipTiles(21, 467, 226, 237)
        // + SetTile(162) + SetLiquid(0, 0). `Modifiers.HasLiquid()`
        // (`Modifiers.cs:434-448`): any nonzero liquid, any type.
        circle_gen(world, cx, cy, r, |w, x, y| {
            blotched_gen(w, rng, x, y, 4, &mut |w, bx, by| {
                let Some(t) = w.tile(bx, by) else { return };
                if t.liquid == 0 || !skip_tiles(w, bx, by, &[21, 467, 226, 237]) {
                    return;
                }
                set_tile_clear(w, bx, by, 162);
                // Actions.SetLiquid(0, 0) (`Actions.cs:563-568`): water
                // type, level 0.
                if let Some(t) = w.tile_mut(bx, by) {
                    t.liquid = 0;
                    t.clear_liquid_kind();
                }
            });
        });
        y_off += r - 2;
        r -= 1;
    }
    // `:32-33`: AddStructure(50×50, padding 8) — the non-protected list
    // no CanPlace reads; return true.
    true
}

/// The Micro Biomes pass's thin-ice block (`WorldGen.cs:21110-21143`,
/// S1-K-2 wave C): the `ThinIcePatchCount` config roll (Min 3, Max 5,
/// WorldWidth — `worldgen_configuration.json:205-209`), then
/// `RandomWorldPoint(worldSurface + 20, 50, 200, 50)`
/// (`WorldGen.cs:27386-27389`: x = Next(50, maxX-50), y = Next(top,
/// maxY-200)) attempts until the count is met — a failure streak over
/// 1000 burns one wanted patch (`WorldGen.cs:21116-21141`, the vanilla give-up).
pub(crate) fn pass_thin_ice(
    world: &mut World,
    world_surface: f64,
    count: i32,
    rng: &mut super::Rng,
) -> u32 {
    let y_lo = world_surface as i32 + 20;
    let y_hi = world.height - 200;
    // The sub-vanilla guard: the C#'s Next(top, maxY-200) throws on a
    // collapsed band; the port's small test worlds skip the block (the
    // same idiom the mahogany pass carries).
    if y_hi <= y_lo || world.width <= 100 {
        return 0;
    }
    let mut placed = 0u32;
    let mut done = 0i32;
    let mut fails = 0i32;
    let dual_dungeons = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    while done < count {
        let x = rng.range(50, world.width - 50);
        let y = rng.range(y_lo, y_hi);
        // `WorldGen.cs:21123-21128`: `flag = !(dualDungeons &&
        // InAnyPotentialDungeonBounds)`; a vetoed point takes the same
        // failure arm as a refused `Place` (`fails += 1`, `> 1000` burn).
        let flag = !(dual_dungeons && intersects_any_potential_dungeon_bounds(world, &[(x, y, 1, 1)]));
        if flag && place_thin_ice(world, x, y, rng) {
            done += 1;
            placed += 1;
            fails = 0;
        } else {
            fails += 1;
            if fails > 1000 {
                done += 1;
                fails = 0;
            }
        }
    }
    placed
}

/// The hive pass's honey patches (`WorldGen.cs:16016-16068`): each placed
/// hive rolls `Next(5)` patches on the angle/radius ring around its centre
/// (the 30-90 px ring, the bounds gate, the `extraLiquid` seed's zero).
pub(crate) fn place_honey_patches_around(
    world: &mut World,
    cx: i32,
    cy: i32,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> u32 {
    // `WorldGen.cs:16047`: the `Next(5)` is drawn UNCONDITIONALLY,
    // then the `extraLiquid` seed zeroes it (`:16048-16051`).
    let mut want = rng.range(0, 5);
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::EXTRA_LIQUID)
    {
        want = 0;
    }
    let mut placed = 0u32;
    let mut guard = 10000;
    let mut done = 0;
    while done < want && guard > 0 {
        guard -= 1;
        let dist = rng.next_f64() * 60.0 + 30.0;
        // `WorldGen.cs:16056-16057`: the float32-then-double 2π.
        let ang = rng.next_f64() * 6.2831854820251465;
        let px = cx + (ang.cos() * dist) as i32;
        let py = cy + (ang.sin() * dist) as i32;
        if px <= 50 || px >= world.width - 50 {
            continue;
        }
        if place_honey_patch(world, px, py, protected, rng) {
            placed += 1;
            done += 1;
        }
    }
    placed
}


// --- the mining explosives (S1-K-2 wave B) ----------------------------------
//
// `MiningExplosivesBiome` (`MiningExplosivesBiome.cs:10-84`) + the Micro
// Biomes pass's explosives block (`WorldGen.cs:21233-21274`). Wave-B choice
// (documented in ROADMAP/ANALYSIS): the alphabetically earlier unported
// classes are either big (`DeadMansChestBiome.cs` 16 KB, `HiveBiome.cs`
// 10 KB + the faithful `Beehives` rewrite and `GenVars.larvaX/Y`), the
// dual-dungeons-seed `DitherSnake*` set, or dead code (`CorruptionPitBiome`
// — no `CreateBiome<>` call site exists); `MiningExplosivesBiome.cs`
// (3.6 KB) is the first small unported one. Wave C took `ThinIceBiome`.

/// `WorldGen.InWorld(x, y, fluff)` — the padded bounds check.
pub(crate) fn in_world_fluff(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && y >= fluff && x < world.width - fluff && y < world.height - fluff
}

/// `Conditions.IsSolid` (`Conditions.cs:84-97`): `InWorld(x, y, 10)` and an
/// active tile whose kind is in `Main.tileSolid` — the RAW solidity table
/// (solid-top and sloped tiles pass; unlike `WorldGen.SolidTile`).
fn is_solid_condition(world: &World, x: i32, y: i32) -> bool {
    in_world_fluff(world, x, y, 10)
        && world
            .tile(x, y)
            .is_some_and(|t| t.active() && crate::tiledata::TILE_SOLID.has(t.kind))
}

/// `WorldGen.SolidOrSlopedTile(Tile, includePlatforms: false)`
/// (`WorldGen.cs:70745-70770`): active, `tileSolid`, not `tileSolidTop`,
/// not wired-inactive — slopes and half-bricks pass.
pub(crate) fn solid_or_sloped(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && crate::tiledata::TILE_SOLID.has(t.kind)
            && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            && (t.flags & crate::tile::FLAG_INACTIVE) == 0
    })
}

/// `WorldGen.SolidTile2(int i, int j)` (`WorldGen.cs:71253-71270`) — the
/// overload the coordinates call sites below use (`SolidTile2(x, y + 1)` in
/// `WorldGen.cs:45652`, `Place3x2`'s `SolidTile2(i, y + 1)` at `:52656-52659`,
/// `PlaceStatueTrap` at `:4394-4417`): active, `tileSolid`, `(Platforms &&
/// (halfBrick || topSlope)) || slope == 0`, not a half-brick, not inactive;
/// an unwritten cell reads as solid. NOTE: the `SolidTile2(Tile)` overload
/// (`:70895-70912`, mirrored by [`solid_tile2_tile`]) has no platform arm —
/// `Place2x2` (`:51903`) calls that one.
/// (The `tileSolid[162/232/229]` toggles the Larva/MicroBiomes pass heads
/// flip (`WorldGen.cs:20897-20909`) are not modelled — the port's boot
/// table stands, the same deferral the temple's `solid_tile2_p2`
/// documents.)
fn solid_tile2(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && ((crate::tiledata::SET_PLATFORMS.has(t.kind)
            && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `WorldGen.SolidTile2(Tile testTile)` (`WorldGen.cs:70895-70912`) — the
/// overload `Place2x2` calls at `:51903`: active, `tileSolid`, `slope() ==
/// 0`, not a half-brick, not inactive; a null tile reads as solid
/// (`:70899-70902`). Unlike the coordinates overload [`solid_tile2`] there is
/// no `Platforms && (halfBrick || topSlope)` arm, so a top-sloped platform
/// fails here (and `Place2x2` then falls back to `tileTable`).
fn solid_tile2_tile(t: Option<&Tile>) -> bool {
    let Some(t) = t else {
        return true;
    };
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && t.slope() == 0
        && !t.half_brick()
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `Searches.Down(max)` + `Conditions.IsSolid` (`Searches.cs:51-71`): the
/// first solid cell at `(x, y + i)`, `i` from 0 (the origin itself counts).
fn find_down_solid(world: &World, x: i32, y: i32, max: i32) -> Option<i32> {
    for i in 0..max {
        if y + i >= world.height {
            break;
        }
        if is_solid_condition(world, x, y + i) {
            return Some(y + i);
        }
    }
    None
}

/// `Searches.Left/Right(max)` + `Conditions.IsSolid` (`Searches.cs:7-49`):
/// the origin itself is checked at `i == 0`; `dir` is -1 (Left) or +1
/// (Right).
fn find_side_solid(world: &World, x: i32, y: i32, max: i32, dir: i32) -> Option<i32> {
    for i in 0..max {
        let px = x + dir * i;
        if is_solid_condition(world, px, y) {
            return Some(px);
        }
    }
    None
}

/// `Utils.RandomVector2D(random, min, max)` (`Utils.cs:2596-2600`): X then
/// Y, one `NextDouble` each.
fn random_vector2d(rng: &mut super::Rng, min: f64, max: f64) -> (f64, f64) {
    let x = (max - min) * rng.next_f64() + min;
    let y = (max - min) * rng.next_f64() + min;
    (x, y)
}

/// `ShapeRunner(strength, steps, velocity).Perform`
/// (`GameContent/Generation/ShapeRunner.cs:23-58`): the Manhattan-disc
/// walker. The non-zero start velocity skips the initial `RandomVector2D`;
/// each iteration re-derives `num3 = strength * (num / steps)`, decrements
/// `num` twice (once at the top, once by `num8 = (int)(num3/50) + 1`), walks
/// the clamped box `[max(1, pos - num3/2), min(worldSize, pos + num3/2))`
/// with one `Next(-10, 11)` threshold draw per cell, then advances the
/// position by the velocity `1 + num8` times with a `RandomVector2D(-0.5,
/// 0.5)` jitter after each of the `num8` extra advances and one more
/// clamped jitter at the tail. `output` collects every visited cell
/// (relative to the origin, deduped, insertion order — the `ShapeData`
/// `HashSet<Point16>` the C# `ModShapes.All` iterates).
fn shape_runner(
    world: &mut World,
    origin: (i32, i32),
    strength: f64,
    steps: i32,
    velocity: (f64, f64),
    rng: &mut super::Rng,
    output: &mut Vec<(i32, i32)>,
    mut chain: impl FnMut(&mut World, &mut super::Rng, i32, i32),
) {
    let mut num = steps as f64;
    let num2 = steps as f64;
    let mut num3 = strength;
    let mut pos = (origin.0 as f64, origin.1 as f64);
    let mut vel = velocity;
    while num > 0.0 && num3 > 0.0 {
        num3 = strength * (num / num2);
        num -= 1.0;
        let x0 = ((pos.0 - num3 * 0.5) as i32).max(1);
        let y0 = ((pos.1 - num3 * 0.5) as i32).max(1);
        let x1 = ((pos.0 + num3 * 0.5) as i32).min(world.width);
        let y1 = ((pos.1 + num3 * 0.5) as i32).min(world.height);
        for i in x0..x1 {
            for j in y0..y1 {
                let threshold = num3 * 0.5 * (1.0 + rng.range(-10, 11) as f64 * 0.015);
                if (i as f64 - pos.0).abs() + (j as f64 - pos.1).abs() >= threshold {
                    continue;
                }
                // `GenShape.UnitApply` (`GenShape.cs:13-20`): the Output
                // shape records the cell BEFORE the action chain runs.
                let rel = (i - origin.0, j - origin.1);
                if !output.contains(&rel) {
                    output.push(rel);
                }
                chain(world, rng, i, j);
            }
        }
        let num8 = (num3 / 50.0) as i32 + 1;
        num -= num8 as f64;
        pos = (pos.0 + vel.0, pos.1 + vel.1);
        for _ in 0..num8 {
            pos = (pos.0 + vel.0, pos.1 + vel.1);
            let j = random_vector2d(rng, -0.5, 0.5);
            vel = (vel.0 + j.0, vel.1 + j.1);
        }
        let j = random_vector2d(rng, -0.5, 0.5);
        vel = (
            (vel.0 + j.0).clamp(-1.0, 1.0),
            (vel.1 + j.1).clamp(-1.0, 1.0),
        );
    }
}

/// `TileID.Sets.GeneralPlacementTiles` (`TileID.cs:311`):
/// `CreateBoolSet(true, …)` — every kind is valid EXCEPT the listed ones
/// (`SetFactory.cs:97-109` flips the default).
fn general_placement_tile(kind: u16) -> bool {
    !matches!(
        kind,
        225 | 41 | 481 | 43 | 482 | 44 | 483 | 226 | 203 | 112 | 25 | 70 | 151 | 21 | 31
            | 696 | 467 | 12 | 665 | 639 | 138 | 664 | 711 | 712 | 713 | 714 | 715 | 716
    )
}

/// `StructureMap.CanPlace(area)` (`StructureMap.cs:19-49`, padding 0): the
/// bounds gate, the protected-rect intersection, then the active-tile
/// scan against `GeneralPlacementTiles`. The port's `protected` rect list
/// is the structure-map stand-in (the same idiom the other micro passes
/// carry).
pub(crate) fn can_place_general(
    world: &World,
    area: (i32, i32, i32, i32),
    protected: &[(i32, i32, i32, i32)],
) -> bool {
    let (ax, ay, aw, ah) = area;
    if ax < 0 || ay < 0 || ax + aw > world.width - 1 || ay + ah > world.height - 1 {
        return false;
    }
    for &(rx, ry, rw, rh) in protected {
        if ax < rx + rw && ax + aw > rx && ay < ry + rh && ay + ah > ry {
            return false;
        }
    }
    for x in ax..ax + aw {
        for y in ay..ay + ah {
            if world
                .tile(x, y)
                .is_some_and(|t| t.active() && !general_placement_tile(t.kind))
            {
                return false;
            }
        }
    }
    true
}

/// `WorldGen.PlaceTile(x, y, 141, mute: true, forced: true)`
/// (`MiningExplosivesBiome.cs:79`, `WorldGen.cs:59939-60737`) →
/// `Place1x1` (`WorldGen.cs:45626-45673`): the explosives write. `PlaceTile`'s
/// outer gate is plain in-world (`i >= 0 && j >= 0 && i < maxTilesX && j <
/// maxTilesY`, `:59951`), then the inactive target cell takes
/// `Tile.Clear(Tile | TilePaint | Slope)` (`:60070-60073`) BEFORE the `case
/// 141 → Place1x1` dispatch (`:60728-60735`), so a refused placement still
/// leaves the cell cleared: `Clear` zeroes type/frames, the block paint and
/// both coatings (`ClearBlockPaintAndCoating`, `Tile.cs:904-909`: `color(0)`,
/// `fullbrightBlock(false)`, `invisibleBlock(false)`) and the slope/half-brick
/// (`Tile.cs:773-777`), keeping wall/liquid/wiring/actuator/inActive. The
/// `Place1x1` gate (`:45652`) is then `InWorld(x, y, 2)`, the boulder-floor
/// veto (`!IsAMechanism[141]` is false, so `!Boulders[floor.type]` survives),
/// `SolidTile2(x, y + 1)` and `!tile.active()`; on success it writes active +
/// kind 141 + `frameY = style * 18` (the default arm, `:45668-45670`), with
/// `forced: true` only bypassing the outer `PlaceTile` gate (`:59970`).
fn place_explosives_tile(world: &mut World, x: i32, y: i32) {
    // `WorldGen.cs:59951`: `if (i >= 0 && j >= 0 && i < maxTilesX && j < maxTilesY)`.
    if !in_world_fluff(world, x, y, 0) {
        return;
    }
    // An active cell skips `Clear` (`:60070`) and fails `Place1x1`'s
    // `!tile.active()` (`:45652`): no state change.
    if active_at(world, x, y) {
        return;
    }
    // `:60070-60073`: `tile.Clear(Tile | TilePaint | Slope)` on the inactive
    // cell. `Tile.Clear(Tile)` sets `type = 0`, `active(false)`, frames 0
    // (`Tile.cs:746-752`); `TilePaint` runs `ClearBlockPaintAndCoating`
    // (`Tile.cs:759-762`, `:904-909`); `Slope` sets `slope(0)` +
    // `halfBrick(false)` (`Tile.cs:773-777`).
    world.set_invisible_block(x, y, false);
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.kind = 0;
    t.flags &= !(FLAG_ACTIVE
        | crate::tile::FLAG_HALF_BRICK
        | crate::tile::FLAG_FULLBRIGHT);
    t.frame_x = 0;
    t.frame_y = 0;
    t.set_paint(0);
    t.set_slope(0);
    // `Place1x1` (`WorldGen.cs:45628-45652`): `InWorld(x, y, 2)` and the gate
    // `(!IsAMechanism[141] || !Boulders[floor.type]) && SolidTile2(x, y + 1)
    // && !tile.active()` (`tile.active()` is already false here).
    if !in_world_fluff(world, x, y, 2)
        || world
            .tile(x, y + 1)
            .is_some_and(|t| crate::tiledata::SET_BOULDERS.has(t.kind))
        || !solid_tile2(world, x, y + 1)
    {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.flags |= FLAG_ACTIVE;
    t.kind = 141;
    // `:45668-45670` default arm: `frameY = style * 18` (style 0 here).
    t.frame_y = 0;
}

/// `Tile.ResetToType(kind)` (`Tile.cs:249-259`) over the `World`: liquid 0,
/// `sTileHeader = 32` (the active bit alone), every header zeroed — the block
/// paint/fullbright, the frame/wall-frame numbers and the four wire colours
/// live outside `Tile` in `World::extras`/`World::variants`/`World::wires` —
/// frames 0, the new kind; the wall survives.
fn reset_to_type_world(world: &mut World, x: i32, y: i32, kind: u16) {
    if !world.in_bounds(x, y) {
        return;
    }
    let idx = world.index(x, y);
    super::ocean::reset_to_type(&mut world.tiles[idx], kind);
    world.set_extras_at(idx, 0);
    world.set_frame_number(idx, 0);
    world.set_wall_frame_number(idx, 0);
    for color in [
        crate::wiring::WireColor::Red,
        crate::wiring::WireColor::Blue,
        crate::wiring::WireColor::Green,
        crate::wiring::WireColor::Yellow,
    ] {
        world.wires.set(x, y, color, false);
    }
}

/// `WorldGen.Place2x2(x, y, kind, style 0)` (`WorldGen.cs:51859-51952`): the
/// floor-supported 2×2 write — the 5-tile bounds gate, the 2×2 body
/// `(x-1..=x, y-1..=y)` empty, both floor columns `(x-1, y+1)`/`(x, y+1)`
/// active and `SolidTile2(tileSafely)` — the Tile overload (`:70895-70912`),
/// not the coordinates one — OR `tileTable` (the default arm `:51902-51906`,
/// `:51371-51378`), then the 2×2 at `(x-1, y-1)` with `frameX = k*18`,
/// `frameY = l*18`. The detonator 411 site (`MiningExplosivesBiome.cs:80`)
/// and the boulder 138 site (`DeadMansChestBiome.cs:613`) share it.
fn place_2x2_floor_tile(world: &mut World, x: i32, y: i32, kind: u16) {
    // `WorldGen.cs:59951`: the plain in-world gate (`i >= 0 && j >= 0 && i <
    // maxTilesX && j < maxTilesY`).
    if !in_world_fluff(world, x, y, 0) {
        return;
    }
    // `WorldGen.cs:60070-60073`: PlaceTile clears an inactive anchor
    // (`Tile.Clear(Tile | TilePaint | Slope)`) BEFORE dispatching to
    // `Place2x2` (`:60335-60341`), so the anchor's type/frames, block paint,
    // Glow/Echo coatings and slope/half-brick are wiped even when Place2x2
    // refuses (wall, liquid, wires, actuator/inActive survive).
    if !active_at(world, x, y) {
        world.set_invisible_block(x, y, false);
        let idx = world.index(x, y);
        let t = &mut world.tiles[idx];
        t.kind = 0;
        t.flags &= !(FLAG_ACTIVE
            | crate::tile::FLAG_FULLBRIGHT
            | crate::tile::FLAG_HALF_BRICK);
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.set_slope(0);
    }
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    for i in x - 1..x + 1 {
        for j in y - 1..y + 1 {
            if active_at(world, i, j) {
                return;
            }
        }
        let floor = world.tile(i, y + 1);
        // `nactive()` (`Tile.cs:240-247`) + `!SolidTile2(tileSafely) &&
        // !Main.tileTable[type]` (`WorldGen.cs:51903`), with the Tile
        // overload `SolidTile2(Tile)` (`:70895-70912`).
        let floor_ok = floor.is_some_and(|t| {
            t.active()
                && (t.flags & crate::tile::FLAG_INACTIVE) == 0
                && (solid_tile2_tile(Some(t)) || crate::tileobject::is_table(t.kind))
        });
        if !floor_ok {
            return;
        }
    }
    for k in 0..2 {
        for l in 0..2 {
            let i = world.index(x - 1 + k, y - 1 + l);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = kind;
            t.frame_x = (k * 18) as i16;
            t.frame_y = (l * 18) as i16;
        }
    }
}

/// `WorldUtils.WireLine(start, end)` (`WorldUtils.cs:111-131`): the two
/// endpoint captures happen BEFORE the component swaps — the horizontal
/// run rides the ORIGINAL `start.Y` and the vertical run the ORIGINAL
/// `end.X` (the C# quirk, ported verbatim). `WorldGen.PlaceWire`
/// (`WorldGen.cs:58111-58120`) sets the red wire bit.
fn wire_line(world: &mut World, start: (i32, i32), end: (i32, i32)) {
    let point = start;
    let point2 = end;
    let (mut sx, mut sy) = start;
    let (mut ex, mut ey) = end;
    if ex < sx {
        std::mem::swap(&mut ex, &mut sx);
    }
    if ey < sy {
        std::mem::swap(&mut ey, &mut sy);
    }
    for i in sx..=ex {
        world.wires.set(i, point.1, crate::wiring::WireColor::Red, true);
    }
    for j in sy..=ey {
        world.wires.set(point2.0, j, crate::wiring::WireColor::Red, true);
    }
}

/// `MiningExplosivesBiome.Place` (`MiningExplosivesBiome.cs:10-84`): the
/// wired ore-vein trap — the solid-origin and spider/lichzahrd wall vetoes,
/// the `SelectRandom` ore pick over the world's four tier kinds (gold,
/// silver, iron, copper order - `Utils.cs:2620-2623`, one `Next(4)`), the
/// `NextDouble*2-1` direction, the side-40 + down-80 solid finds, the
/// `ShapeRunner(10, 20, (num, 1))` blotched scan with the half-solid gate,
/// the 30×20 `CanPlace` box, the ore fill, the offset `Circle(5)` blotched
/// clear, the two down-10 finds (the `Next(4) == 0` width pick), the 3×5
/// detonator alcove with the stone floor reset, the explosives 141 +
/// detonator 411 and the red wire run.
///
/// The `setSelfFrames`/`TileFrame`/`SquareTileFrame` calls ride the
/// deferred post-pipeline framing seam (the ore kinds merge through
/// `SET_ORE`; 141/411 are frame-important — `Main.cs:7750`/`:8314` — so
/// the framer keeps their stored frames; the boot statics carry the bits).
pub(crate) fn place_mining_explosives(
    world: &mut World,
    ox: i32,
    oy: i32,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> bool {
    // `MiningExplosivesBiome.cs:13-20`: the origin must not be solid; the spider wall 216 and the
    // lizhahrd wall 187 veto.
    if solid_tile(world, ox, oy) {
        return false;
    }
    if world.tile(ox, oy).is_some_and(|t| t.wall == 216 || t.wall == 187) {
        return false;
    }
    // `:20`: `Utils.SelectRandom(GenBase._random, gold, silver, iron,
    // copper)` — the bar-id conditions map onto the port's rolled ore
    // tiers (`GenVars.goldBar == 19` ⇔ the gold ore is 8, not platinum
    // 169; the same pairing for the other three).
    let tiers = &world.ore_tiers;
    let choices = [
        if tiers.gold == 8 { 8u16 } else { 169 },
        if tiers.silver == 9 { 9 } else { 168 },
        if tiers.iron == 6 { 6 } else { 167 },
        if tiers.copper == 7 { 7 } else { 166 },
    ];
    let kind = choices[rng.range(0, 4) as usize];
    // `:21-29`: the direction double, then the side-40 find (Right when
    // positive, Left otherwise) and the down-80 find.
    let num = rng.next_f64() * 2.0 - 1.0;
    let dir = if num > 0.0 { 1 } else { -1 };
    let Some(px) = find_side_solid(world, ox, oy, 40, dir) else {
        return false;
    };
    let Some(py) = find_down_solid(world, px, oy, 80) else {
        return false;
    };
    let origin = (px, py);
    // `:30-37`: the ShapeRunner scan — `Blotches()` (scale 2) → Scanner →
    // `Modifiers.IsSolid` (`Modifiers.cs:561-571`: active +
    // SolidOrSlopedTile) → Scanner. The shape Output records every visited
    // cell; the gate is `solid < total / 2` (integer division).
    let mut shape: Vec<(i32, i32)> = Vec::new();
    let mut total = 0i32;
    let mut solid = 0i32;
    shape_runner(world, origin, 10.0, 20, (num, 1.0), rng, &mut shape, |w, rng, x, y| {
        blotched_gen(w, rng, x, y, 2, &mut |w, bx, by| {
            total += 1;
            if solid_or_sloped(w, bx, by) {
                solid += 1;
            }
        });
    });
    if solid < total / 2 {
        return false;
    }
    // `:38-42`: the 30×20 structure box.
    let area = (origin.0 - 15, origin.1 - 10, 30, 20);
    if !can_place_general(world, area, protected) {
        return false;
    }
    // `:43`: the ore fill over the recorded shape (`ModShapes.All` —
    // insertion order, `Actions.SetTile(kind, setSelfFrames: true)`).
    for &(dx, dy) in &shape {
        set_tile_clear(world, origin.0 + dx, origin.1 + dy, kind);
    }
    // `:44`: the access hollow — `Circle(5)` + `Blotches()` +
    // `ClearTile(frameNeighbors: true)` at `(origin.X - (int)(num * -5),
    // origin.Y - 5)`. The shared `circle_gen` (`Shapes.cs:33-49`'s y-major
    // row spans) + `blotched_gen` (the wave-C helpers, same C# source).
    let hx = origin.0 - (num * -5.0) as i32;
    let hy = origin.1 - 5;
    circle_gen(world, hx, hy, 5, |w, x, y| {
        blotched_gen(w, rng, x, y, 2, &mut |w, bx, by| {
            clear_tile_keep(w, bx, by);
        });
    });
    // `:45-50`: the explosives floor find (3 tiles against the drift
    // direction), the `Next(4) == 0` width pick (3 or 7) and the detonator
    // floor find on the other side. The C# `&` is non-short-circuiting —
    // the second find always runs (it draws nothing).
    let ex = origin.0 - if num > 0.0 { 3 } else { -3 };
    let found1 = find_down_solid(world, ex, origin.1 - 3, 10);
    let num3 = if rng.range(0, 4) == 0 { 3 } else { 7 };
    let dx2 = origin.0 - if num > 0.0 { -num3 } else { num3 };
    let found2 = find_down_solid(world, dx2, origin.1 - 3, 10);
    let (Some(r1y), Some(r2y)) = (found1, found2) else {
        return false;
    };
    // `:51-52`: both results step one up (the object cell above the floor).
    let result = (ex, r1y - 1);
    let result2 = (dx2, r2y - 1);
    // `:53-55`: the explosives floor loses its slope/half-brick.
    if let Some(t) = world.tile_mut(result.0, result.1 + 1) {
        t.set_slope(0);
        t.flags &= !crate::tile::FLAG_HALF_BRICK;
    }
    // `:56-72`: the detonator alcove — the 3-wide 5-tall clear, the floor
    // reset to stone when not solid-or-sloped (`Tile.ResetToType(1)`,
    // `Tile.cs:249-259`: liquid/frames/headers zeroed, the wall survives),
    // then slope/half-brick cleared and the neighbour reframe (deferred).
    for i in -1..=1 {
        for dy in 0..5 {
            clear_tile_keep(world, result2.0 + i, result2.1 - dy);
        }
        let fx = result2.0 + i;
        let fy = result2.1 + 1;
        if !solid_or_sloped(world, fx, fy) {
            reset_to_type_world(world, fx, fy, 1);
        }
        if let Some(t) = world.tile_mut(fx, fy) {
            t.set_slope(0);
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
        }
    }
    // `:73-77`: an unbreakable object cell refuses (the writes above stay —
    // the C# bails after them too).
    if active_at(world, result.0, result.1)
        && !crate::edit::can_kill_tile(world, result.0, result.1, |_, _| false)
    {
        return false;
    }
    // `:78-80`: the explosives, the detonator and the wire run.
    place_explosives_tile(world, result.0, result.1);
    place_2x2_floor_tile(world, result2.0, result2.1, 411);
    wire_line(world, result, result2);
    // `MiningExplosivesBiome.cs:82`: `AddProtectedStructure(area, 5)` — the box inflated by 5.
    protected.push((area.0 - 5, area.1 - 5, area.2 + 10, area.3 + 10));
    true
}

/// `WorldGen.cs:21240-21243`: the trap-world count multiplier —
/// `(getGoodWorldGen || noTrapsWorldGen) && !notTheBees` scales the
/// `ExplosiveTrapCount` roll by 1.5 (int truncation).
fn explosive_trap_count(count: i32, flags: crate::seeds::SeedFlags) -> i32 {
    if (flags.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY)
        || flags.contains(crate::seeds::SeedFlags::NO_TRAPS))
        && !flags.contains(crate::seeds::SeedFlags::NOT_THE_BEES)
    {
        (count as f64 * 1.5) as i32
    } else {
        count
    }
}

/// The Micro Biomes pass's explosives block (`WorldGen.cs:21233-21274`):
/// the `actuallyNoTrapsForRealIMeanIt` and `!notTheBees || remix` gates ride
/// the step adapter; here the `ExplosiveTrapCount` count (rolled by the
/// caller — Min 14 / Max 29 / WorldArea, `worldgen_configuration.json:
/// 217-221`), the `(getGoodWorld || noTraps) && !notTheBees` ×1.5 multiplier,
/// the 3000-attempt budget and the `RandomWorldPoint(rockLayer,
/// beachDistance, 200, beachDistance)` draws (x first — `WorldGen.cs:
/// 27386-27389`; the remix band swaps to `worldSurface`/`rockLayer`).
///
/// The sub-vanilla guard: the C#'s `Next(380, maxTilesX - 380)`
/// (`WorldGen.cs:27386-27389`) throws on a world < 760 wide (at 760 the empty
/// `Next(380, 380)` still spends one Sample) — the port's 512-wide test
/// worlds skip the block (the same idiom `pass_mahogany_trees` carries), so
/// `SEED42_512` is unchanged. The `DualDungeons` +
/// `InAnyPotentialDungeonBounds` veto (`WorldGen.cs:21263-21268`) skips the
/// `Place` on a vetoed draw while keeping the budget decrement/attempt.
///
/// Band arguments (`WorldGen.cs:21255-21261`): `world_surface` is
/// `(int)Main.worldSurface` (remix top) and `rock_layer` is
/// `(int)GenVars.rockLayer` — the RAW running line (`world.rock_raw`), not the
/// /6-snapped `Main.rockLayer` (A06-0013).
pub(crate) fn pass_mining_explosives(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    count: i32,
    flags: crate::seeds::SeedFlags,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> u32 {
    let remix = flags.contains(crate::seeds::SeedFlags::REMIX);
    let count = explosive_trap_count(count, flags);
    // `WorldGen.beachDistance` = 380 (`WorldGen.cs:4058`).
    let x_lo = 380;
    let x_hi = world.width - 380;
    // C# `Next(min, max)` throws only on `min > max` (`UnifiedRandom.cs:121-131`);
    // at width 760 `Next(380, 380)` returns 380 and still spends one Sample.
    if x_hi < x_lo {
        return 0;
    }
    // `:21255-21261`: the classic band is GenVars.rockLayer..maxY-200; remix
    // swaps to worldSurface..maxY-GenVars.rockLayer. A06-0013: the caller
    // passes the RAW running `GenVars.rockLayer` (`world.rock_raw`), not the
    // /6-snapped `Main.rockLayer`.
    let y_lo = if remix { world_surface as i32 } else { rock_layer as i32 };
    let y_hi = world.height - if remix { rock_layer as i32 } else { 200 };
    if y_hi <= y_lo {
        return 0;
    }
    let mut placed = 0u32;
    let mut budget = 3000;
    let dual_dungeons = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    while (placed as i32) < count {
        budget -= 1;
        if budget <= 0 {
            break;
        }
        let x = rng.range(x_lo, x_hi);
        let y = rng.range(y_lo, y_hi);
        // `WorldGen.cs:21263-21268`: `flag3 = !(dualDungeons &&
        // InAnyPotentialDungeonBounds)`; a vetoed draw skips `Place`.
        let flag = !(dual_dungeons && intersects_any_potential_dungeon_bounds(world, &[(x, y, 1, 1)]));
        if flag && place_mining_explosives(world, x, y, protected, rng) {
            placed += 1;
        }
    }
    placed
}

// --- the dead man's chests (W4-c29) -------------------------------------------
//
// `DeadMansChestBiome` (`DeadMansChestBiome.cs:10-626`) + the Micro Biomes
// pass's dead-man's-chest block (`WorldGen.cs:21083-21108`). The gold chest
// is retyped to the dead man's chest 467 (style 4) and wired to dart traps,
// boulder traps and explosives found around it. The four placement-attempt
// caches (`:85-91`) are local Vecs; the `IntRange` draws are `Next(min,
// max+1)` (`Utils.cs:1241-1244`) over the same `genRand` stream the block
// draws from (`GenBase.cs:9`).

/// `DeadMansChestBiome.IsAGoodSpot` (`:450-483`): the 50-fluff bounds gate,
/// the ocean-depths veto, the gold chest (tile 21, style 1) anchor, the
/// clearable floor two rows down, the 20-tile wire exclusion and the
/// >=40-cell `countTiles(jungle: false, lavaOk: true)` pocket.
fn dead_mans_good_spot(world: &World, x: i32, y: i32) -> bool {
    // `:452-454`: InWorld(x, y, 50).
    if !in_world_fluff(world, x, y, 50) {
        return false;
    }
    // `:456-459`: oceanDepths — the beach bands above oceanLevel.
    let ocean_level = (world.world_surface + world.rock_layer) / 2.0 + 40.0;
    if y as f64 <= ocean_level && (x < 380 || x > world.width - 380) {
        return false;
    }
    // `:460-468`: the anchor must be the style-1 gold chest (tile 21,
    // `frameX/36 == 1` — the same 36-px chest frame grid `place_chest`
    // writes). The C# reads `tile.type`/`tile.frameX` with NO
    // active check — ported verbatim (a chest record's anchor is active in
    // practice; the gate itself does not test it).
    let anchor = world.tile(x, y);
    if !anchor.is_some_and(|t| t.kind == 21 && t.frame_x / 36 == 1) {
        return false;
    }
    // `:469-472`: the floor two rows down must be clearable.
    let floor_kind = world.tile(x, y + 2).map(|t| t.kind).unwrap_or(0);
    if !clearable(world, floor_kind, x, y + 2) {
        return false;
    }
    // `:473-476`: countWires(x, y, 20) > 0 vetoes (any of the four colours).
    if dead_mans_count_wires(world, x, y, 20) > 0 {
        return false;
    }
    // `:477-480`: countTiles(x, y, jungle: false, lavaOk: true) < 40 vetoes.
    // maxTileCount is 3500 at MicroBiomes time (`WorldGen.cs:19755`). The
    // wall gate is the non-strict baseline-wall-adapted reading: the port's
    // pre-laid terrain walls 1/2/187/216 read as wall 0 (C0151), while any
    // real wall (cave-wall pass / living wood 244) still bails to 3500. At
    // MicroBiomes time `Main.tileSolid[379]` is true (`WorldGen.cs:19748`),
    // so active bubble 379 is solid (`WorldGen.cs:9577`).
    let c = super::spider_gem_moss::count_tiles_bubble(world, x, y, true, 3500, false, true);
    c.tiles >= 40
}

/// `WorldGen.countWires` (`WorldGen.cs:9467-9496`): the (2*size+1)² box
/// counts each of the four wire colours per cell.
fn dead_mans_count_wires(world: &World, x: i32, y: i32, size: i32) -> i32 {
    let mut n = 0;
    for i in x - size..=x + size {
        for j in y - size..=y + size {
            if i < 0 || j < 0 || i >= world.width || j >= world.height {
                continue;
            }
            for c in [
                crate::wiring::WireColor::Red,
                crate::wiring::WireColor::Blue,
                crate::wiring::WireColor::Green,
                crate::wiring::WireColor::Yellow,
            ] {
                if world.wires.get(i, j, c) {
                    n += 1;
                }
            }
        }
    }
    n
}

/// `WorldGen.CanBeClearedDuringGeneration(tileType, x, y)`
/// (`WorldGen.cs:81677-81684`): the static clearable set, plus the
/// `dualDungeons` veto — a considered dungeon tile (`allDungeons: true`) inside
/// either potential dungeon's outer bounds is never clearable. Shared with
/// `tile_runner::can_be_cleared_during_generation`.
fn clearable(world: &World, kind: u16, x: i32, y: i32) -> bool {
    let dual = super::tile_runner::DualDungeonVeto::for_world(world);
    super::tile_runner::can_be_cleared_during_generation(dual.as_ref(), kind, x, y)
}

/// `TileID.Sets.IsAContainer` (`TileID.cs:409`): 21, 467, 88.
fn is_container(kind: u16) -> bool {
    crate::tiledata::SET_IS_A_CONTAINER.has(kind)
}

/// The boulder-trap spot the finder records (`BoulderPlacementAttempt`,
/// `:37-54`).
struct BoulderSpot {
    pos: (i32, i32),
    y_push: i32,
    required_height: i32,
    best_type: u16,
}

/// The dart-trap spot (`DartTrapPlacementAttempt`, `:12-35`).
struct DartSpot {
    pos: (i32, i32),
    direction_x: i32,
    x: i32,
    y: i32,
    x_push: i32,
}

/// The wire run (`WirePlacementAttempt`, `:56-73`).
struct WireSpot {
    pos: (i32, i32),
    dir_x: i32,
    dir_y: i32,
    steps: i32,
}

/// The four placement caches (`:85-91`) plus the explosive spots.
#[derive(Default)]
struct DeadMansCaches {
    darts: Vec<DartSpot>,
    wires: Vec<WireSpot>,
    boulders: Vec<BoulderSpot>,
    explosives: Vec<(i32, i32)>,
}

/// `DeadMansChestBiome.AreThereEnoughTraps` (`:163-170`): at least one
/// boulder OR explosive, AND at least one dart.
fn enough_traps(c: &DeadMansCaches) -> bool {
    (c.boulders.len() >= 1 || c.explosives.len() >= 1) && c.darts.len() >= 1
}

/// `DeadMansChestBiome.FindBoulderTrapSpots` (`:180-220`): the count roll
/// `Next(2, 5)` and the step roll `Next(2, 5)`, the left-shifted scan line
/// `position.Y - 6`, then the min/max x wire run and the vertical drop wire.
fn find_boulder_trap_spots(world: &World, pos: (i32, i32), rng: &mut super::Rng, c: &mut DeadMansCaches) {
    let mut x = pos.0;
    let num = rng.range(2, 5); // _numberOfBoulderTraps = IntRange(2, 4)
    let step = rng.range(2, 5); // _numberOfStepsBetweenBoulderTraps = IntRange(2, 4)
    x -= num / 2 * step;
    let line_y = pos.1 - 6;
    for _ in 0..=num {
        find_boulder_trap_spot(world, (x, line_y), c);
        x += step;
    }
    if c.boulders.is_empty() {
        return;
    }
    let mut lo = c.boulders[0].pos.0;
    let mut hi = c.boulders[0].pos.0;
    for b in &c.boulders[1..] {
        lo = lo.min(b.pos.0);
        hi = hi.max(b.pos.0);
    }
    lo = lo.min(pos.0);
    hi = hi.max(pos.0);
    c.wires.push(WireSpot { pos: (lo, line_y - 1), dir_x: 1, dir_y: 0, steps: hi - lo });
    c.wires.push(WireSpot { pos, dir_x: 0, dir_y: -1, steps: 7 });
}

/// `DeadMansChestBiome.FindBoulderTrapSpot` (`:222-234`): scan up to 50 tiles
/// up for the first active cell, then check it.
fn find_boulder_trap_spot(world: &World, pos: (i32, i32), c: &mut DeadMansCaches) {
    for i in 0..50 {
        let y = pos.1 - i;
        if active_at(world, pos.0, y) {
            find_boulder_trap_spot_check(world, (pos.0, y), i, c);
            break;
        }
    }
}

/// `DeadMansChestBiome.FindBoulderTrapSpot_CheckSpot` (`:236-296`): the 2×5
/// solid-count histogram with the un-clearable/container veto, the 4×4
/// solid ceiling ring, the not-both-active floor pair, the 5×7 container/
/// ore exclusion and the dominant-kind pick.
fn find_boulder_trap_spot_check(world: &World, pos: (i32, i32), y_push: i32, c: &mut DeadMansCaches) {
    let mut hist = [0i32; crate::tiledata::TILE_COUNT];
    // `:239-253`: the 2-wide × 5-tall body (position.Y-4 .. position.Y).
    for i in pos.0..pos.0 + 2 {
        for j in pos.1 - 4..=pos.1 {
            let Some(t) = world.tile(i, j) else { return };
            if t.active()
                && !world.frame_important.get(t.kind as usize).copied().unwrap_or(false)
                && crate::tiledata::TILE_SOLID.has(t.kind)
            {
                hist[t.kind as usize] += 1;
            }
            if t.active() && (!clearable(world, t.kind, i, j) || is_container(t.kind)) {
                return;
            }
        }
    }
    // `:254-264`: the 4-wide × 4-tall ceiling ring above the body — every
    // cell must be active and non-container.
    for k in pos.0 - 1..pos.0 + 3 {
        for l in pos.1 - 5..=pos.1 - 2 {
            let Some(t) = world.tile(k, l) else { return };
            if !t.active() || is_container(t.kind) {
                return;
            }
        }
    }
    // `:265-270`: the floor pair directly below must not both be active.
    if active_at(world, pos.0, pos.1 + 1) && active_at(world, pos.0 + 1, pos.1 + 1) {
        return;
    }
    // `:271-286`: the 6-wide × 6-tall exclusion box (container / 12 / 665 /
    // 639) — `num = 2` pads the 2×5 body: `X-2..=X+3` × `Y-6..=Y-1`.
    for m in pos.0 - 2..=pos.0 + 3 {
        for n in pos.1 - 6..=pos.1 - 1 {
            if world.tile(m, n).is_some_and(|t| {
                t.active() && (is_container(t.kind) || matches!(t.kind, 12 | 665 | 639))
            }) {
                return;
            }
        }
    }
    // `:287-294`: the dominant solid kind (first max wins).
    let mut best = 0usize;
    for k in 1..hist.len() {
        if hist[best] < hist[k] {
            best = k;
        }
    }
    c.boulders.push(BoulderSpot {
        pos,
        y_push: y_push - 1,
        required_height: 4,
        best_type: best as u16,
    });
}

/// `DeadMansChestBiome.FindDartTrapSpots` (`:298-314`): the count roll
/// `Next(3, 7)`, the direction roll `Next(2)` (1 → +1 else -1), the
/// alternating-direction walk stepping up, then the vertical wire over the
/// last successful index.
fn find_dart_trap_spots(world: &World, pos: (i32, i32), rng: &mut super::Rng, c: &mut DeadMansCaches) {
    let num = rng.range(3, 7); // _numberOfDartTraps = IntRange(3, 6)
    let mut dir = if rng.range(0, 2) != 0 { 1 } else { -1 };
    let mut steps = -1;
    let mut cur = pos;
    for i in 0..num {
        let ok = find_dart_trap_spot_single(world, cur, dir, c);
        dir *= -1;
        cur.1 -= 1;
        if ok {
            steps = i;
        }
    }
    c.wires.push(WireSpot { pos: (cur.0, cur.1 + num), dir_x: 0, dir_y: -1, steps });
}

/// `DeadMansChestBiome.FindDartTrapSpotSingle` (`:316-334`): scan up to 20
/// cells sideways for the first solid non-container cell; it must be >=5
/// away, non-actuated, non-frame-important and clearable.
fn find_dart_trap_spot_single(world: &World, pos: (i32, i32), dir: i32, c: &mut DeadMansCaches) -> bool {
    for i in 0..20 {
        let px = pos.0 + i * dir;
        let Some(t) = world.tile(px, pos.1) else { continue };
        let container = (t.kind as usize) < crate::tiledata::TILE_COUNT && is_container(t.kind);
        if !container && t.active() && crate::tiledata::TILE_SOLID.has(t.kind) {
            if i >= 5
                && !t.actuator()
                && !world.frame_important.get(t.kind as usize).copied().unwrap_or(false)
                && clearable(world, t.kind, px, pos.1)
            {
                c.darts.push(DartSpot { pos, direction_x: dir, x: px, y: pos.1, x_push: i });
                return true;
            }
            return false;
        }
    }
    false
}

/// `DeadMansChestBiome.IsGoodSpotsForExplosive` (`:397-409`): an active
/// solid, non-frame-important, non-solid-top, non-container cell.
fn good_explosive_spot(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else { return false };
    if t.active() && (t.kind as usize) < crate::tiledata::TILE_COUNT && is_container(t.kind) {
        return false;
    }
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && !world.frame_important.get(t.kind as usize).copied().unwrap_or(false)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
}

/// `DeadMansChestBiome.FindExplosiveTrapSpots` (`:336-395`): the centre pair,
/// the right 4-band and the left 4-band picks, each `Next(list.Count)` over
/// its good spots. The C# clears `list` only after the centre pick (`:355`),
/// so the right and left bands ACCUMULATE — ported verbatim. The spots are
/// appended left, centre, right (`:383-394`).
fn find_explosive_trap_spots(world: &World, pos: (i32, i32), rng: &mut super::Rng, c: &mut DeadMansCaches) {
    let y = pos.1 + 3;
    let mut list: Vec<i32> = Vec::new();
    let mut x = pos.0;
    if good_explosive_spot(world, x, y) {
        list.push(x);
    }
    x += 1;
    if good_explosive_spot(world, x, y) {
        list.push(x);
    }
    let centre = if !list.is_empty() { list[rng.range(0, list.len() as i32) as usize] } else { -1 };
    list.clear(); // `:355` — the ONLY clear; the right/left bands accumulate.
    x += rng.range(2, 6);
    let band = 4;
    for i in x..x + band {
        if good_explosive_spot(world, i, y) {
            list.push(i);
        }
    }
    let right = if !list.is_empty() { list[rng.range(0, list.len() as i32) as usize] } else { -1 };
    x = pos.0 - band - rng.range(2, 6);
    for j in x..x + band {
        if good_explosive_spot(world, j, y) {
            list.push(j);
        }
    }
    let left = if !list.is_empty() { list[rng.range(0, list.len() as i32) as usize] } else { -1 };
    if left != -1 {
        c.explosives.push((left, y));
    }
    if centre != -1 {
        c.explosives.push((centre, y));
    }
    if right != -1 {
        c.explosives.push((right, y));
    }
}

/// `DeadMansChestBiome.TurnGoldChestIntoDeadMansChest` (`:484-519`): the 2×2
/// retype to 467 style 4 (`frameX = 144 + i*18`, `frameY = j*18` — the
/// `WorldGen.IsChestRigged` style, `netglue.rs:57-58`), then the `Next(3) ==
/// 0` Dead Man's Sweater (5007) insert at slot 1: the occupied slots
/// `len-2 ..= 1` copy DOWN one slot (the C# DeepClone loop, `:508-515` —
/// empty slots are skipped, their stale sources survive), slot 1 becomes
/// the sweater. The port's compressed slot vec materializes to the 40-slot
/// `maxItems` first (`save.rs:140-146`), so the loop indices are the C#'s.
fn turn_gold_into_dead_mans(world: &mut World, pos: (i32, i32), rng: &mut super::Rng) {
    for i in 0..2 {
        for j in 0..2 {
            if let Some(t) = world.tile_mut(pos.0 + i, pos.1 + j) {
                t.kind = 467;
                t.frame_x = (144 + i * 18) as i16;
                t.frame_y = (j * 18) as i16;
            }
        }
    }
    if rng.range(0, 3) != 0 {
        return;
    }
    // `Chest.FindChest(position)` (`Chest.cs:513-520`) — the record at the
    // anchor coords; none → the sweater insert is skipped.
    let Some(idx) = world.chests.iter().position(|c| c.x == pos.0 && c.y == pos.1) else {
        return;
    };
    let max = crate::wld::sections::chests::DEFAULT_MAX_ITEMS as usize;
    let rec = &mut world.chests[idx];
    rec.slots.resize(max, crate::save::ChestItem { stack: 0, kind: 0, prefix: 0 });
    for k in (1..=max - 2).rev() {
        if rec.slots[k].stack != 0 {
            rec.slots[k + 1] = rec.slots[k];
        }
    }
    rec.slots[1] = crate::save::ChestItem { stack: 1, kind: 5007, prefix: 0 };
}

/// `DeadMansChestBiome.PlaceWireLine` (`:539-545`): the inclusive
/// `0..=steps` walk setting the red wire bit (a negative `steps` runs
/// nothing — the dart wire's -1 sentinel).
fn dead_mans_wire_line(world: &mut World, start: (i32, i32), dx: i32, dy: i32, steps: i32) {
    for i in 0..=steps {
        world.wires.set(start.0 + dx * i, start.1 + dy * i, crate::wiring::WireColor::Red, true);
    }
}

/// `DeadMansChestBiome.ActuallyPlaceDartTrap` (`:521-537`): the found cell
/// retypes to the dart trap 137 (`frameY = 0`, `frameX = 18` when firing
/// left else 0), slope/half-brick cleared, then the wire run from the
/// chest-side origin to the trap. The `TileFrame` re-frame rides the
/// post-pipeline framing seam (137 is frame-important — `Main.cs:7431`).
fn place_dart_trap(world: &mut World, d: &DartSpot) {
    if let Some(t) = world.tile_mut(d.x, d.y) {
        t.kind = 137;
        t.frame_y = 0;
        t.frame_x = if d.direction_x == -1 { 18 } else { 0 };
        t.set_slope(0);
        t.flags &= !crate::tile::FLAG_HALF_BRICK;
    }
    dead_mans_wire_line(world, d.pos, d.direction_x, 0, d.x_push);
}

/// `DeadMansChestBiome.ActuallyPlaceBoulderTrap` (`:547-614`): the 2-wide
/// column — the top 2 rows cleared, the 5 body rows filled with the
/// dominant kind (the do/while always exits after one iteration — the
/// fill activates an inactive cell, an active cell passes the while test
/// immediately), wired + actuated when solid, the bottom 2 rows cleared;
/// then the 6×6 boulder seat box retypes non-boulder kinds to stone 1
/// (wired cells gain the actuator), the boulder 138 `PlaceTile` →
/// `Place2x2` and the drop wire.
fn place_boulder_trap(world: &mut World, b: &BoulderSpot) {
    for i in b.pos.0..b.pos.0 + 2 {
        for j in b.pos.1 - b.required_height..=b.pos.1 + 2 {
            if j < b.pos.1 - b.required_height + 2 || j > b.pos.1 {
                clear_tile_keep(world, i, j);
                continue;
            }
            let Some(t) = world.tile_mut(i, j) else { continue };
            if !t.active() {
                t.flags |= FLAG_ACTIVE;
                t.kind = b.best_type;
            }
            t.set_slope(0);
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
            if crate::tiledata::TILE_SOLID.has(t.kind) {
                t.flags |= crate::tile::FLAG_ACTUATOR;
            }
            world.wires.set(i, j, crate::wiring::WireColor::Red, true);
        }
    }
    // `:590-611`: the 6×6 seat box centred one above the body top
    // (`num3 = 3` — the half-span, `num - 3 ..= num + 2`).
    let cx = b.pos.0 + 1;
    let cy = b.pos.1 - b.required_height + 1;
    for k in cx - 3..=cx + 2 {
        for l in cy - 3..=cy + 2 {
            let wired = world.wires.get(k, l, crate::wiring::WireColor::Red);
            if let Some(t) = world.tile_mut(k, l) {
                if !crate::tiledata::SET_BOULDERS.has(t.kind) {
                    t.kind = 1;
                    if wired {
                        t.flags |= crate::tile::FLAG_ACTUATOR;
                    }
                }
            }
        }
    }
    // `:612-613`: the boulder and the drop wire from the spot down.
    place_boulder_2x2(world, cx, cy);
    dead_mans_wire_line(world, b.pos, 0, 1, b.y_push);
}

/// `DeadMansChestBiome.ActuallyPlaceExplosive` (`:616-624`): the cell
/// retypes to the explosives 141 (frames 0/0, slope/half-brick cleared).
fn place_dead_mans_explosive(world: &mut World, pos: (i32, i32)) {
    if let Some(t) = world.tile_mut(pos.0, pos.1) {
        t.kind = 141;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_slope(0);
        t.flags &= !crate::tile::FLAG_HALF_BRICK;
    }
}

/// `DeadMansChestBiome.PlaceWiresForExplosives` (`:138-161`): the vertical
/// wire from the chest down to the FIRST explosive's row, then the
/// horizontal run across the min/max x of ALL explosive spots at that row.
fn place_wires_for_explosives(world: &mut World, origin: (i32, i32), c: &DeadMansCaches) {
    if c.explosives.is_empty() {
        return;
    }
    let first = c.explosives[0];
    dead_mans_wire_line(world, origin, 0, 1, first.1 - origin.1);
    let mut lo = first.0;
    let mut hi = first.0;
    for &(x, _) in &c.explosives[1..] {
        lo = lo.min(x);
        hi = hi.max(x);
    }
    dead_mans_wire_line(world, (lo, first.1), 1, 0, hi - lo);
}

/// `DeadMansChestBiome.Place` (`:102-136`): the good-spot gate, the three
/// finders (boulder → dart → explosive, the exact draw order), the
/// enough-traps gate, then the chest retype and the four placement loops in
/// the C# order (darts, wires, boulders, explosives) + the explosive wires.
fn place_dead_mans_chest(world: &mut World, origin: (i32, i32), rng: &mut super::Rng) -> bool {
    if !dead_mans_good_spot(world, origin.0, origin.1) {
        return false;
    }
    let mut c = DeadMansCaches::default();
    let pos = (origin.0, origin.1 + 1);
    find_boulder_trap_spots(world, pos, rng, &mut c);
    find_dart_trap_spots(world, pos, rng, &mut c);
    find_explosive_trap_spots(world, pos, rng, &mut c);
    if !enough_traps(&c) {
        return false;
    }
    turn_gold_into_dead_mans(world, origin, rng);
    for d in &c.darts {
        place_dart_trap(world, d);
    }
    for w in &c.wires {
        dead_mans_wire_line(world, w.pos, w.dir_x, w.dir_y, w.steps);
    }
    for b in &c.boulders {
        place_boulder_trap(world, b);
    }
    for &e in &c.explosives {
        place_dead_mans_explosive(world, e);
    }
    place_wires_for_explosives(world, origin, &c);
    true
}

/// The boulder seat's `WorldGen.PlaceTile(num, num2, 138)` wrapper gate
/// (`WorldGen.cs:59942-59970` → `:59738-59741`): 138 is `tileSolid`
/// (`Main.cs:7462`), not forced, so the write needs `Collision.EmptyTile`
/// (`Collision.cs:1359-1381` — no active tile at the origin; the
/// player/NPC intersection scans are inert at generation time) — THEN the
/// `Place2x2` body runs its own gates. The wave-B detonator site called
/// `forced: true` (`MiningExplosivesBiome.cs:79`) and skipped this wrapper.
fn place_boulder_2x2(world: &mut World, x: i32, y: i32) {
    if active_at(world, x, y) {
        return;
    }
    place_2x2_floor_tile(world, x, y, 138);
}

/// `DeadMansChestBiome.GetPossibleChestsToTrapify` (`:411-448`): every
/// chest record whose anchor passes `IsAGoodSpot` AND whose boulder+dart
/// finds satisfy `AreThereEnoughTraps` (the explosive finder does NOT run
/// here) AND the 1×1 `CanPlace` (padding 10) over the widened
/// `GeneralPlacementTiles` set (21/467/138/664/712/713/714/715 re-allowed,
/// `:419-426`). The finder draws consume the stream even for rejected
/// candidates — the C# order is load-bearing.
fn possible_chests_to_trapify(
    world: &World,
    protected: &[(i32, i32, i32, i32)],
    rng: &mut super::Rng,
) -> Vec<usize> {
    let mut out = Vec::new();
    for j in 0..world.chests.len() {
        let (x, y) = (world.chests[j].x, world.chests[j].y);
        if !dead_mans_good_spot(world, x, y) {
            continue;
        }
        let mut c = DeadMansCaches::default();
        let pos = (x, y + 1);
        find_boulder_trap_spots(world, pos, rng, &mut c);
        find_dart_trap_spots(world, pos, rng, &mut c);
        if !enough_traps(&c) {
            continue;
        }
        // `StructureMap.CanPlace(Rectangle(x, y, 1, 1), array, 10)`
        // (`StructureMap.cs:24-52`): the bounds gate on the UNPADDED area,
        // the protected-rect and tile scans on the padding-10 box.
        if x < 0 || y < 0 || x + 1 > world.width - 1 || y + 1 > world.height - 1 {
            continue;
        }
        let (bx, by) = (x - 10, y - 10);
        let mut blocked = false;
        for &(rx, ry, rw, rh) in protected {
            if bx < rx + rw && bx + 21 > rx && by < ry + rh && by + 21 > ry {
                blocked = true;
                break;
            }
        }
        if blocked {
            continue;
        }
        'scan: for px in bx..bx + 21 {
            for py in by..by + 21 {
                if world.tile(px, py).is_some_and(|t| {
                    t.active()
                        && !crate::tiledata::SET_GENERAL_PLACEMENT_TILES.has(t.kind)
                        && !matches!(t.kind, 21 | 467 | 138 | 664 | 712 | 713 | 714 | 715)
                }) {
                    blocked = true;
                    break 'scan;
                }
            }
        }
        if !blocked {
            out.push(j);
        }
    }
    out
}

/// The Micro Biomes pass's dead-man's-chest block (`WorldGen.cs:21083-
/// 21108`, W4-c29): the `actuallyNoTrapsForRealIMeanIt` veto rides the step
/// adapter (there is NO notTheBees gate here — unlike the explosives
/// block); the candidate scan runs FIRST, then the `DeadManChests` config
/// roll (Min 10 / Max 20 / WorldWidth — `worldgen_configuration.json:191-
/// 195`) is drawn AFTER it (`:21090-21091` — the scan's finder draws
/// consume the stream before the count), then the pick loop:
/// `Next(candidates.Count)` per iteration, the 3000-attempt budget
/// decremented BEFORE the `<= 0` break (2999 picks max), `Place` at the
/// chest anchor, the counter advances even on a failed Place (`:21104` —
/// the C# ignores the return), the picked index is removed. The
/// `num *= 3.0` trap-world multiplier (`WorldGen.cs:21085-21088`) scales only the
/// progress denominator — no count change.
///
/// The pin path: `generate()` (no chest-stock hook) leaves `world.chests`
/// empty (`chest_stock.rs:238-240`), so the scan finds no candidates and
/// the block draws only the config roll on its own fresh
/// `pass_rng("Micro Biomes")` copy — both world-hash pins stay unchanged;
/// the stocked tr-app path traps chests by design (ANALYSIS).
pub(crate) fn pass_dead_mans_chests(
    world: &mut World,
    count_range: Option<super::config::WorldGenRange>,
    protected: &[(i32, i32, i32, i32)],
    rng: &mut super::Rng,
) -> u32 {
    // `WorldGen.cs:21090`: `GetPossibleChestsToTrapify(GenVars.structures)` —
    // the shared structure map's protected boxes, threaded in by the caller
    // (`pipeline::step_dead_mans_chests` -> `gv.protected_structures`).
    let mut candidates = possible_chests_to_trapify(world, protected, rng);
    // `:21091`: the count roll AFTER the scan (the C# order is load-bearing
    // — the finder draws for every good-spot candidate precede it).
    let count = count_range
        .map(|r| r.get_random(rng, world.width, world.height))
        .unwrap_or(0);
    let mut placed = 0u32;
    let mut done = 0i32;
    let mut budget = 3000;
    while done < count && !candidates.is_empty() {
        budget -= 1;
        if budget <= 0 {
            break;
        }
        let pick = rng.range(0, candidates.len() as i32) as usize;
        let j = candidates[pick];
        let (x, y) = (world.chests[j].x, world.chests[j].y);
        if place_dead_mans_chest(world, (x, y), rng) {
            placed += 1;
        }
        done += 1;
        candidates.remove(pick);
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seeds::MicroSeedFlags;
    use crate::worldgen::noise::Rng;

    /// A stone world with the band the cave houses draw in, deep enough for
    /// the bigger arm's +70 floor shift.
    fn cave_world(width: i32, height: i32) -> World {
        let mut w = World::new("mb".into(), width, height);
        // `HouseUtils.CreateRooms` (`:92`) puts the origin through
        // `Searches.Down(200)` and rejects a SOLID origin (`result ==
        // origin`), so the test world needs cave air for the random origins
        // to land in: 40-row air bands alternate with solid stone from the
        // surface down.
        for x in 0..width {
            for y in 100..height {
                if (y / 40) % 2 == 1 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 1;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        w.world_surface = 130.0;
        w.rock_layer = 400.0;
        w
    }

    /// The `GenVars` anchors the pass reads (the terrain `Layers`).
    fn cave_gv() -> crate::worldgen::pipeline::GenVars {
        let mut gv = crate::worldgen::pipeline::GenVars::default();
        gv.set_layers_for_test(crate::worldgen::terrain::Layers {
            avg_surface: 130.0,
            world_surface: 130.0,
            rock_layer: 400.0,
            hell_top: 860,
            surface_low: 120.0,
            surface_high: 150.0,
            rock_low: 400.0,
            rock_high: 440.0,
        });
        gv
    }

    /// A10-0006 / WorldGen.cs:36534,36647: the underworld chest core picks
    /// `hellChestItem[hellChest]` into `BuriedChestPlace::main_item`; the
    /// stocking hook must receive that resolved main (not 0, which the app
    /// hook turns into the table head 274).
    #[test]
    fn a10_0006_underworld_chest_hook_receives_core_resolved_main() {
        use super::super::chest_stock::{ChestSiteEvent, ChestStockHook, WorldGenRand};
        let mut w = World::new("hell".into(), 200, 500);
        for y in 0..500 {
            for x in 0..200 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // Air pocket rows 480..484 over the floor row 484 (> height - 205).
        for y in 480..484 {
            for x in 90..110 {
                let i = w.index(x, y);
                w.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        let mut gv = crate::worldgen::pipeline::GenVars::default();
        gv.hell_chest = 0;
        gv.hell_chest_item = [220, 112, 218, 3019, 274];
        let flags = super::super::buried_chest::ChestSeedFlags::default();
        let mut seen: Vec<(i32, i32, u16)> = Vec::new();
        let placed;
        {
            let mut hook = |ev: &ChestSiteEvent, _rng: &mut dyn WorldGenRand| -> Vec<crate::save::ChestItem> {
                seen.push((ev.chest_style, ev.resolved_style, ev.main_item));
                Vec::new()
            };
            let hook_ref: &mut ChestStockHook<'_> = &mut hook;
            placed = place_buried_chest_at(
                &mut w,
                &mut gv,
                100,
                480,
                20.0,
                200.0,
                flags,
                &mut Rng(7),
                &mut Some(hook_ref),
            );
        }
        assert!(placed, "the pocket floor takes the underworld chest");
        assert_eq!(seen.len(), 1, "one chest stocked");
        assert_eq!(
            (seen[0].0, seen[0].1),
            (-1, 4),
            // A06-0012: the scatter call's chestStyle argument is -1; the hell
            // arm resolves num9 to 4 in the separate resolved_style slot.
            "chestStyle stays -1, the hell arm retypes the chest to style 4"
        );
        assert_eq!(
            seen[0].2, 220,
            "the hook gets hellChestItem[hellChest], not 0/274 (a10_0006)"
        );
        assert_eq!(gv.hell_chest, 1, "the hell counter advanced");
    }

    /// A06-0012 / WorldGen.cs:17133,17159,36435-36439: the cave/underworld
    /// scatter calls `AddBuriedChest(..., chestStyle: -1, ...)`, so the
    /// stocking event carries `chest_style = -1` (the argument the C# flag
    /// tests read) and the core-resolved `num9` in `resolved_style`, with the
    /// core-resolved main in `main_item`.
    #[test]
    fn a06_0012_scatter_chest_event_keeps_call_site_style_and_resolved_main() {
        use super::super::chest_stock::{ChestSiteEvent, ChestStockHook, WorldGenRand};
        let flags = super::super::buried_chest::ChestSeedFlags::default();
        let run = |desert_walls: bool, pocket_top: i32| -> (Vec<(i32, i32, u16, u16)>, usize) {
            let mut w = World::new("scatter".into(), 200, 500);
            for y in 0..500 {
                for x in 0..200 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 1;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                    if desert_walls {
                        w.tiles[i].wall = 187;
                    }
                }
            }
            // Air pocket rows `pocket_top..pocket_top + 4` over the floor row
            // `pocket_top + 4` (hell: row 484 > 500 - 205; desert: 154 <= 295).
            for y in pocket_top..pocket_top + 4 {
                for x in 90..110 {
                    let i = w.index(x, y);
                    w.tiles[i].flags &= !FLAG_ACTIVE;
                }
            }
            let mut gv = crate::worldgen::pipeline::GenVars::default();
            gv.hell_chest = 0;
            gv.hell_chest_item = [220, 112, 218, 3019, 274];
            let mut seen: Vec<(i32, i32, u16, u16)> = Vec::new();
            let placed;
            {
                let mut hook = |ev: &ChestSiteEvent,
                                _rng: &mut dyn WorldGenRand|
                 -> Vec<crate::save::ChestItem> {
                    seen.push((ev.chest_style, ev.resolved_style, ev.chest_tile_type, ev.main_item));
                    Vec::new()
                };
                let hook_ref: &mut ChestStockHook<'_> = &mut hook;
                placed = place_buried_chest_at(
                    &mut w,
                    &mut gv,
                    100,
                    pocket_top,
                    20.0,
                    200.0,
                    flags,
                    &mut Rng(7),
                    &mut Some(hook_ref),
                );
            }
            assert!(placed, "the pocket floor takes the chest");
            assert_eq!(seen.len(), 1, "one chest stocked");
            (seen, gv.hell_chest)
        };
        // Underworld scatter: chestStyle -1, resolved num9 = 4, hell main.
        let (seen, hell) = run(false, 480);
        assert_eq!(
            (seen[0].0, seen[0].1, seen[0].2),
            (-1, 4, 21),
            "hell: chestStyle argument -1, resolved style 4, kind 21"
        );
        assert_eq!(seen[0].3, 220, "hell main is hellChestItem[hellChest]");
        assert_eq!(hell, 1, "the hell counter advanced");
        // Underground desert scatter: chestStyle -1, resolved num9 = 10, kind 467.
        let (seen, _) = run(true, 150);
        assert_eq!(
            (seen[0].0, seen[0].1, seen[0].2),
            (-1, 10, 467),
            "desert: chestStyle argument -1, resolved style 10, kind 467"
        );
        assert!(
            matches!(seen[0].3, 4056 | 4055 | 4262 | 4263 | 4061 | 4062 | 4276),
            "desert main is the core SelectRandom pick, got {}",
            seen[0].3
        );
    }

    /// A10-0078 / WorldGen.cs:36402-36430,36435-36531: `ChestSiteEvent::
    /// chest_style` is the `AddBuriedChest` `chestStyle` ARGUMENT (the C#
    /// flags read the parameter verbatim), while the `errorWorld` shuffle and
    /// the dispatch retypes rewrite only the resolved `num9` (`resolved_style`).
    /// Every `stock_placed_chest_resolved` call in the four placement modules
    /// must therefore pass the call-site argument, not `p.style`, in the
    /// `chest_style` slot.
    #[test]
    fn a10_0078_chest_hook_receives_call_site_style_argument() {
        let sources = [
            ("mini_biomes.rs", include_str!("mini_biomes.rs")),
            ("dungeon.rs", include_str!("dungeon.rs")),
            ("living_trees.rs", include_str!("living_trees.rs")),
            ("islands.rs", include_str!("islands.rs")),
        ];
        // Built from two pieces so this test's own source does not match.
        let needle = ["super::chest_stock::stock_placed_chest", "_resolved("].concat();
        for (name, raw) in sources {
            let src = raw.replace("\r\n", "\n");
            let mut checked = 0;
            for chunk in src.split(needle.as_str()).skip(1) {
                let Some(end) = chunk.find("flag2,") else {
                    continue;
                };
                let call = &chunk[..end + "flag2,".len()];
                let body: String = call
                    .lines()
                    .map(|line| line.split("//").next().unwrap_or(""))
                    .collect::<Vec<_>>()
                    .join("\n");
                let args: Vec<&str> = body.split(',').map(str::trim).collect();
                // world, hook, rng, x, y, chest_style, resolved_style, ...
                assert!(
                    args.len() > 7,
                    "{name}: unexpected stock_placed_chest_resolved shape: {body}"
                );
                let arg_style = args[5];
                let resolved = args[6];
                assert!(
                    resolved.ends_with(".style"),
                    "{name}: resolved_style slot must carry the core's num9, got {resolved:?} in {body}"
                );
                assert!(
                    arg_style != resolved && !arg_style.contains(".style"),
                    "{name}: chest_style slot must be the call-site ARGUMENT, got {arg_style:?} in {body}"
                );
                checked += 1;
            }
            assert!(
                checked >= 1,
                "{name}: no stock_placed_chest_resolved call found"
            );
        }
    }

    /// Run only the cave-house loop (the chest/underworld/desert counts 0) —
    /// the pass-head draws are the adapter's job.
    fn run_house_pass(world: &mut World, seed: u64, houses: i32) -> u32 {
        pass_cave_houses(
            world,
            &mut cave_gv(),
            houses,
            0,
            0,
            0,
            super::super::buried_chest::ChestSeedFlags::default(),
            10000,
            &mut Rng(seed),
            None,
        )
    }

    /// The wood-frame tiles (`WoodHouseBuilder.cs:12` — `TileType` 30, the
    /// `WoodBlock`) a placed house leaves behind.
    fn frame_tiles(world: &World) -> usize {
        world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 30)
            .count()
    }

    #[test]
    fn the_bigger_house_flag_always_sizes_up() {
        // `WorldGen.cs:423-437`: `biggerAbandonedHouses` returns true
        // unconditionally; without it and without errorWorld the C# returns
        // false and draws nothing; the errorWorld arm is a fresh `Next(3)`.
        let classic = World::new("mb".into(), 600, 600);
        let mut flagged = World::new("mb".into(), 600, 600);
        flagged.micro_seeds |= MicroSeedFlags::BIGGER_ABANDONED_HOUSES;
        let mut rng = Rng(5);
        assert!(!bigger_abandoned_houses(&classic, &mut rng));
        assert!(bigger_abandoned_houses(&flagged, &mut rng));
        // The errorWorld arm consumes one draw per read: the stream advances.
        let mut error = World::new("mb".into(), 600, 600);
        error.micro_seeds |= MicroSeedFlags::ERROR_WORLD;
        let mut error_rng = Rng(5);
        let _ = bigger_abandoned_houses(&error, &mut error_rng);
        assert_ne!(error_rng.0, Rng(5).0, "the errorWorld arm draws Next(3)");
        assert!(max_possible_rooms(&error) == 30);
        assert!(max_possible_rooms(&classic) == 7);
    }

    #[test]
    fn the_bigger_houses_chain_more_rooms_than_the_classic_arm() {
        // The pass-level effect is the ROOM COUNT, not the per-room size:
        // `FindRoom` clamps every classic room to 15..30 × 8..12
        // (`HouseUtils.cs:134-151`) and `FindRoom_BigAbandonedHouses` rolls
        // `Next(15, 31)` × `Next(8, 13)` — `WorldGen.genRand.Next(min, max)`
        // is half-open, so 15..30 × 8..12, the very same integer ranges. What
        // differs is how many rooms a house carries: `CreateRooms` emits the
        // item room plus at most two gated finds (1..3 rooms, `:86-116`),
        // while `CreateRooms_BigAbandonedHouses` emits
        // `max(0, 7 - Next(4))` = 4..7 chained rooms (`:49-84`). The summed
        // wood-frame count therefore rises through the extra rooms.
        let width = 900;
        let mut classic_total = 0usize;
        let mut bigger_total = 0usize;
        for seed in 1..=6u64 {
            let mut classic = cave_world(width, 900);
            run_house_pass(&mut classic, seed, 40);
            classic_total += frame_tiles(&classic);

            let mut bigger = cave_world(width, 900);
            bigger.micro_seeds |= MicroSeedFlags::BIGGER_ABANDONED_HOUSES;
            run_house_pass(&mut bigger, seed, 40);
            bigger_total += frame_tiles(&bigger);
        }
        assert!(
            bigger_total > classic_total,
            "the bigger houses chain more rooms: bigger {bigger_total} vs classic {classic_total}"
        );
    }

    #[test]
    fn the_classic_house_rolls_are_untouched() {
        // The classic arm pins the flag's absence: the same seed without
        // `BIGGER_ABANDONED_HOUSES` takes the `CreateRooms` path (the item
        // room plus at most two gated finds), while the flagged run takes
        // `CreateRooms_BigAbandonedHouses` with its `max(0, 7 - Next(4))`
        // chained rooms (`HouseUtils.cs:88-91, 49-84`) — the per-room size
        // ranges coincide, the room COUNT differs, so the two frame totals
        // must still differ.
        let classic = {
            let mut w = cave_world(900, 900);
            run_house_pass(&mut w, 99, 40);
            frame_tiles(&w)
        };
        let flagged = {
            let mut w = cave_world(900, 900);
            w.micro_seeds.insert(MicroSeedFlags::BIGGER_ABANDONED_HOUSES);
            run_house_pass(&mut w, 99, 40);
            frame_tiles(&w)
        };
        assert!(classic > 0, "the classic pass places houses");
        assert_ne!(
            classic, flagged,
            "the bigger arm chains more rooms: {flagged} vs {classic}"
        );
    }

    /// `WorldGen.cs:17173-17177`: the classic y draw is unconditional; a
    /// remix world spends a SECOND draw over its band.
    #[test]
    fn the_cave_y_draws_the_classic_band_before_the_remix_redraw() {
        let mut classic = Rng(7);
        let mut remix = Rng(7);
        let mut mirror = Rng(7);
        let _ = draw_cave_y(&mut classic, 200, 600, 100, 500, false);
        let _ = draw_cave_y(&mut remix, 200, 600, 100, 500, true);
        let _ = mirror.range(200, 600);
        let _ = mirror.range(100, 500);
        assert_eq!(remix.0, mirror.0, "classic y then the remix y");
        assert_ne!(classic.0, remix.0, "the remix arm spends one extra draw");
    }

    /// `Configuration.json:126-148`: the four `Buried Chests` counts.
    #[test]
    fn the_buried_chests_config_counts_match_the_csharp() {
        use crate::worldgen::config::{ScalingMode, WorldGenConfig};
        let cfg = WorldGenConfig::parse().pass("Buried Chests");
        let ch = cfg.get_range("CaveHouseCount").expect("CaveHouseCount");
        assert_eq!((ch.min, ch.max, ch.scale), (35, 40, ScalingMode::WorldArea));
        let cc = cfg.get_range("CaveChestCount").expect("CaveChestCount");
        assert_eq!((cc.min, cc.max, cc.scale), (35, 40, ScalingMode::WorldArea));
        let uc = cfg.get_range("UnderworldChestCount").expect("UnderworldChestCount");
        assert_eq!((uc.min, uc.max, uc.scale), (10, 15, ScalingMode::WorldWidth));
        let dh = cfg
            .get_range("AdditionalDesertHouseCount")
            .expect("AdditionalDesertHouseCount");
        assert_eq!((dh.min, dh.max, dh.scale), (2, 2, ScalingMode::WorldArea));
    }

    #[test]
    fn the_honey_patch_fills_the_pocket_and_registers_the_rect() {
        // `HoneyPatchBiome.Place` (`HoneyPatchBiome.cs:9-58`): the pocket's
        // cells carry the honey liquid (kind 2) and the honey-block tile
        // 229, and the 16×16 rect joins the protected list.
        // A 600-tall world: the underworld band (`Main.UnderworldLayer - 30`
        // = height - 230 = 370, `Main.cs:3000` + `HoneyPatchBiome.cs:54`)
        // must sit below the patch at y = 100.
        let mut w = World::new("hp".into(), 400, 600);
        for x in 0..400 {
            for y in 0..600 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 59,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // The hive core (tile 60) the `obj3 >= 2` gate counts.
        for x in 90..110 {
            for y in 90..110 {
                let i = w.index(x, y);
                w.tiles[i].kind = 60;
            }
        }
        let mut protected = Vec::new();
        let mut rng = crate::worldgen::noise::Rng::from_seed(7);
        let (mut solid, mut mud_hive, mut hive) = (0i32, 0i32, 0i32);
        for dx in -15..=15 {
            for dy in -15..=15 {
                if (dx * dx + dy * dy) as f32 > 225.0 {
                    continue;
                }
                if let Some(t) = w.tile(100 + dx, 100 + dy) {
                    if t.active() {
                        solid += 1;
                        if matches!(t.kind, 59 | 60) {
                            mud_hive += 1;
                        }
                        if t.kind == 60 {
                            hive += 1;
                        }
                    }
                }
            }
        }
        // The origin must not be solid (`:11-13`): the ring roll lands in
        // the open, so the patch seeds its own air cell.
        let i = w.index(100, 100);
        w.tiles[i] = Tile::default();
        let ok = super::place_honey_patch(&mut w, 100, 100, &mut protected, &mut rng);
        assert!(
            ok,
            "the mud disc passes the 75 % gate (protected={protected:?} solid={solid} mud_hive={mud_hive} hive={hive})"
        );
        // The honey pockets hold the liquid kind 2 (`LiquidKind::Honey`).
        let honey = w
            .tiles
            .iter()
            .filter(|t| t.liquid_kind() == crate::tile::LiquidKind::Honey)
            .count();
        assert!(honey > 0, "the pocket holds honey: {honey}");
        let blocks = w.tiles.iter().filter(|t| t.active() && t.kind == 229).count();
        assert!(blocks > 0, "the patch fills with the honey block 229: {blocks}");
        assert_eq!(protected.len(), 1, "the 16x16 rect is registered");
    }

    /// Fill a disc ring (`inner..=outer` around `(cx, cy)`) with the solid mud
    /// `59` — the 15-circle scan's `obj2`/`obj3` fodder.
    fn mud_ring(w: &mut World, cx: i32, cy: i32, inner: f64, outer: f64) {
        for x in (cx - 20)..=(cx + 20) {
            for y in (cy - 20)..=(cy + 20) {
                let d = (((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f64).sqrt();
                if (inner..=outer).contains(&d) {
                    if let Some(t) = w.tile_mut(x, y) {
                        t.kind = 59;
                        t.flags |= FLAG_ACTIVE;
                    }
                }
            }
        }
    }

    #[test]
    fn the_honey_patch_rejects_the_small_disc_and_the_underworld() {
        // `HoneyPatchBiome.cs:26-31`: the 8-disc `obj.Value < 20` gate. The
        // fixture passes the Down(80) find and the 15-circle 75 %/hive gates
        // but keeps the 8-disc's core airy, so the reject comes from the
        // 20-solid gate (not the earlier find).
        let mut w = World::new("hp2".into(), 200, 600);
        // The lid the origin's `Searches.Down(80)` finds at once; `result` is
        // 2 below it → the disc centres at (100, 63).
        if let Some(t) = w.tile_mut(100, 61) {
            t.kind = 59;
            t.flags |= FLAG_ACTIVE;
        }
        mud_ring(&mut w, 100, 63, 9.0, 15.0);
        // Two hive cells for the `obj3 >= 2` gate (`:23`).
        for hx in [110, 90] {
            if let Some(t) = w.tile_mut(hx, 63) {
                t.kind = 60;
                t.flags |= FLAG_ACTIVE;
            }
        }
        let mut protected = Vec::new();
        let mut rng = crate::worldgen::noise::Rng::from_seed(9);
        assert!(
            !super::place_honey_patch(&mut w, 100, 60, &mut protected, &mut rng),
            "the 8-disc's 20-solid gate refuses the air core"
        );
        // `HoneyPatchBiome.cs:50-57` (gate `:54`): the underworld band
        // (`Main.UnderworldLayer - 30` = `height - 230`, `Main.cs:3000`). In
        // a 600-tall world that is y 370, so a full disc seeded at 372 passes
        // every earlier gate and dies on the band.
        let mut w2 = World::new("hp3".into(), 200, 600);
        for x in 0..200 {
            for y in 0..600 {
                let i = w2.index(x, y);
                w2.tiles[i] = Tile {
                    kind: 59,
                    ..Default::default()
                };
                w2.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for hx in [110, 90] {
            let i = w2.index(hx, 372);
            w2.tiles[i].kind = 60;
        }
        // The origin must be cave air (`:11-13`); its Down(80) find is the
        // very next row, so `result.Y + 2 = 372`.
        let i = w2.index(100, 369);
        w2.tiles[i] = Tile::default();
        let mut rng2 = crate::worldgen::noise::Rng::from_seed(3);
        let mut protected2 = Vec::new();
        assert!(
            !super::place_honey_patch(&mut w2, 100, 369, &mut protected2, &mut rng2),
            "the underworld band refuses"
        );
    }

    #[test]
    fn the_hive_places_zero_to_four_patches_on_the_ring() {
        // `WorldGen.cs:16016-16068` / `HiveBiome`: each placed hive rolls
        // `Next(5)` — 0..4 patches — at the 30-90 px ring; the
        // `extraLiquid` seed zeroes the count. The production pipeline calls
        // `hive::pass_beehives` (not the retired `structures` copy), so the
        // witness must run that one.
        let mut w = World::new("hp4".into(), 400, 600);
        for x in 0..400 {
            for y in 0..600 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 60,
                    wall: 15,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 75.0;
        w.rock_layer = 150.0;
        let mut rng = crate::worldgen::noise::Rng::from_seed(11);
        let mut anchors = super::super::hive::LarvaAnchors::default();
        let placed = super::super::hive::pass_beehives(
            &mut w,
            75.0,
            150.0,
            &mut anchors,
            &mut rng,
        );
        assert!(placed >= 1, "the hive placed: {placed}");
        // The hive tunnels write the hive wall 86 and the 225 shell.
        assert!(
            w.tiles.iter().any(|t| t.wall == 86),
            "the hive tunnels wrote wall 86"
        );
        assert!(
            w.tiles.iter().any(|t| t.active() && t.kind == 225),
            "the hive wrote the 225 shell"
        );

        // The cap and the ring themselves: `place_honey_patches_around` rolls
        // `Next(5)` = 0..4 (`WorldGen.cs:16047`) and draws each patch centre at
        // `NextDouble() * 60 + 30` on the angle ring (`:16056-16057`). The
        // production hive pass calls this same helper, so the witness runs it
        // directly (`hive.rs` exposes no per-hive patch counter).
        let mut max_seen = 0u32;
        for seed in 1..=12u64 {
            let mut pw = World::new("hp5".into(), 400, 600);
            // The mud floor the `Down(80)` find latches (`result.Y + 2`), with
            // every fourth column a hive (60) cell so the `hive >= 2` gate
            // clears anywhere on the ring.
            for x in 0..400 {
                for y in 320..600 {
                    let i = pw.index(x, y);
                    pw.tiles[i].kind = if x % 4 == 0 { 60 } else { 59 };
                    pw.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            pw.world_surface = 100.0;
            pw.rock_layer = 400.0;
            let mut prng = crate::worldgen::noise::Rng::from_seed(seed);
            let mut prot = Vec::new();
            let n = super::place_honey_patches_around(&mut pw, 200, 300, &mut prot, &mut prng);
            assert!(n <= 4, "Next(5) caps the patches at 0..4: {n} (seed {seed})");
            // Every honey block (229) the 8-disc write lays sits within the
            // ring span plus the disc radius: `|x - cx| <= 90 + 8`.
            let mut honey = 0usize;
            for (idx, t) in pw.tiles.iter().enumerate() {
                if t.active() && t.kind == 229 {
                    honey += 1;
                    let x = (idx % 400) as i32;
                    assert!(
                        (x - 200).abs() <= 98,
                        "the honey stays on the 30..90 ring: x = {x} (seed {seed})"
                    );
                }
            }
            if n > 0 {
                assert!(honey > 0, "a landed patch writes honey blocks (seed {seed})");
            }
            max_seen = max_seen.max(n);
        }
        assert!(max_seen >= 1, "at least one seed lands a patch");
    }

    // --- the living mahogany trees (S1-K-2 wave A) ---------------------------

    /// A mud cavern: the solid mud floor at `floor`, the mud ceiling at
    /// `ceil`, air between — the geometry the mahogany finds key on.
    fn mud_cavern(width: i32, height: i32, ceil: i32, floor: i32) -> World {
        let mut w = World::new("mt".into(), width, height);
        for x in 0..width {
            for y in 0..height {
                if y <= ceil || y >= floor {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 59;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        w.world_surface = 100.0;
        w.rock_layer = 300.0;
        w
    }

    #[test]
    fn the_mahogany_tree_grows_trunk_branches_leaves_and_roots() {
        // `MahoganyTreeBiome.Place` (`MahoganyTreeBiome.cs:11-93`): a
        // 45-tile mud cavern (the 30..65 headroom gates) grows the 383
        // trunk/branches/roots, the 384 leaf canopies and the wall-78
        // hollow interior; the style-10 chest sits on the floor.
        let mut w = mud_cavern(400, 600, 150, 200);
        let mut protected = Vec::new();
        let mut cycle = 0u32;
        let mut rng = Rng::from_seed(5);
        // The origin scans down from y=170 (air) to the floor at 200.
        assert!(place_mahogany_tree(
            &mut w, 200, 170, 100.0, 300.0, &mut protected, &mut rng, &mut cycle, None
        ));
        let count = |kind: u16| w.tiles.iter().filter(|t| t.active() && t.kind == kind).count();
        assert!(count(383) > 100, "the living mahogany ({})", count(383));
        assert!(count(384) > 20, "the mahogany leaves ({})", count(384));
        assert!(
            w.tiles.iter().any(|t| t.wall == 78),
            "the hollow interior carries the living-wood wall"
        );
        // `AddBuriedChest(..., style: 10)` -> `PlaceChestDirect`'s two-column
        // grid (`WorldGen.cs:58436-58469`): the top-left cell is
        // `36 * 10 = 360` (`:58451`), not the old 18-per-style 180.
        assert!(
            w.tiles.iter().any(|t| t.active() && t.kind == 21 && t.frame_x == 360),
            "the style-10 jungle chest"
        );
        assert_eq!(protected.len(), 1, "the 60x60 rect is registered");
        assert_eq!(cycle, 1, "the jungle chest item cycle advanced");
    }

    #[test]
    fn the_mahogany_tree_rejects_the_stone_cavern_and_the_low_ceiling() {
        // `:37`: the mud-dominance gate — a stone cavern fails it.
        let mut w = mud_cavern(400, 600, 150, 200);
        for t in w.tiles.iter_mut() {
            if t.active() {
                t.kind = 1;
            }
        }
        let mut protected = Vec::new();
        let mut cycle = 0u32;
        let mut rng = Rng::from_seed(5);
        assert!(!place_mahogany_tree(
            &mut w, 200, 170, 100.0, 300.0, &mut protected, &mut rng, &mut cycle, None
        ));
        // `:17-23`: a ceiling 70 tiles up fails the 60-tile headroom gate.
        let mut w2 = mud_cavern(400, 600, 125, 200);
        let mut rng2 = Rng::from_seed(5);
        assert!(!place_mahogany_tree(
            &mut w2, 200, 170, 100.0, 300.0, &mut protected, &mut rng2, &mut cycle, None
        ));
    }

    #[test]
    fn the_mahogany_pass_is_deterministic_for_a_seed() {
        let run = || {
            let mut w = mud_cavern(600, 800, 250, 300);
            let mut protected = Vec::new();
            let mut cycle = 0u32;
            pass_mahogany_trees(
                &mut w,
                100.0,
                300.0,
                3,
                &mut protected,
                &mut Rng::from_seed(21),
                &mut cycle,
                None,
            );
            super::super::world_hash::world_hash(&w)
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn the_mahogany_chest_is_vetoed_in_the_remix_centre_bottom_band() {
        // `WorldGen.cs:36361-36364`: `remixWorldGen && 0.37W < i < 0.63W &&
        // k > maxTilesY - 250` aborts AddBuriedChest. Floor 650, height 800:
        // the chest column lies in the centre band and below 550.
        let plant = |remix: bool| {
            let mut w = mud_cavern(600, 800, 600, 650);
            if remix {
                w.seeds |= crate::seeds::SeedFlags::REMIX;
            }
            let mut protected = Vec::new();
            let mut cycle = 0u32;
            let mut rng = Rng::from_seed(5);
            assert!(place_mahogany_tree(
                &mut w, 300, 620, 100.0, 300.0, &mut protected, &mut rng, &mut cycle, None
            ));
            w.tiles.iter().filter(|t| t.active() && t.kind == 21).count()
        };
        assert_eq!(plant(false), 4, "the classic world places the 2x2 chest");
        assert_eq!(plant(true), 0, "the remix centre-bottom veto skips it");
    }

    #[test]
    fn the_sword_anchor_clear_drops_the_glow_and_echo_coatings() {
        // `WorldGen.cs:60070-60073` `Tile.Clear(Tile | TilePaint | Slope)`
        // runs `ClearBlockPaintAndCoating` (`Tile.cs:904-909`): the Glow flag
        // and the Echo coating go with the clear.
        let mut w = World::new("swc".into(), 100, 100);
        for x in 19..=21 {
            let i = w.index(x, 21);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let a = w.index(20, 20);
        w.tiles[a].flags |= crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(20, 20, true);
        place_3x2_sword(&mut w, 20, 20, 187, 17);
        let t = w.tile(20, 20).unwrap();
        assert!(!t.fullbright_block());
        assert!(!w.invisible_block(20, 20));
    }

    #[test]
    fn set_tile_clear_wipes_the_world_side_paint_and_coatings() {
        // `Actions.SetTile` (`Actions.cs:203-236`) clears WallPaint/TilePaint
        // (`Tile.cs:759-766`, `:904-916`): the wall paint and the Echo/Glow
        // coatings in `World::extras` go; actuator/inActive survive.
        let mut w = World::new("sc".into(), 40, 40);
        let idx = w.index(20, 20);
        w.set_extras_at(idx, 0x1f | 0x20 | 0x40 | 0x80);
        w.tiles[idx].flags |= crate::tile::FLAG_FULLBRIGHT
            | crate::tile::FLAG_ACTUATOR
            | crate::tile::FLAG_INACTIVE;
        set_tile_clear(&mut w, 20, 20, 383);
        let t = w.tile(20, 20).unwrap();
        assert!(t.active() && t.kind == 383);
        assert!(!t.fullbright_block());
        assert_eq!(w.extras_at(idx), 0);
        assert!(t.actuator() && t.inactive());
    }

    #[test]
    fn place_flower_tile_rejects_y_zero_for_tile_3() {
        // `IsFitToPlaceFlowerIn` (`WorldGen.cs:58820-58825`): `y < 1` returns
        // false before the below-tile read.
        let mut w = World::new("gr".into(), 40, 40);
        let i = w.index(10, 1);
        w.tiles[i].kind = 2;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = Rng(5);
        let before = rng.0.clone();
        assert!(!place_flower_tile(&mut w, &mut rng, 10, 0, 3));
        assert_eq!(rng.0, before);
    }

    // --- the mining explosives (S1-K-2 wave B) ------------------------------

    /// A solid stone world with an air pocket centred at `(cx, cy)` — the
    /// shape the trap's origin gate wants. The pocket is 17 wide × 9 tall
    /// (`cx-8..=cx+8`, `cy-6..=cy+2`): the side find lands on its wall, the
    /// down find on its floor row, and the `origin.Y-3` floor scans start
    /// inside the air (the geometry the C# cave origins have).
    fn trap_world(width: i32, height: i32, cx: i32, cy: i32) -> World {
        let mut w = World::new("me".into(), width, height);
        for x in 0..width {
            for y in 0..height {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for dx in -8..=8 {
            for dy in -6..=2 {
                let i = w.index(cx + dx, cy + dy);
                w.tiles[i] = Tile::default();
            }
        }
        w
    }

    // --- the thin ice (S1-K-2 wave C) ----------------------------------------

    /// A snow-dominant world for the placed tests: solid 147 everywhere
    /// below y=40, with a small 10×8 air pocket at (195..205, 166..174)
    /// — inside the 50×50 scan box at origin (200, 170). The pocket is
    /// inactive air, which the TileScanner never counts, so snow (~2500
    /// active cells) trivially dominates dirt+stone (0) and mud (0).
    fn snow_pocket_world() -> World {
        let mut w = World::new("ti".into(), 400, 600);
        for x in 0..400 {
            for y in 40..600 {
                let i = w.index(x, y);
                w.tiles[i].kind = 147;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for x in 195..205 {
            for y in 166..174 {
                let i = w.index(x, y);
                w.tiles[i] = Tile::default();
            }
        }
        w.world_surface = 100.0;
        w.rock_layer = 300.0;
        w
    }

    #[test]
    fn the_mining_trap_vetoes_the_solid_origin_and_the_spider_wall() {
        // `MiningExplosivesBiome.cs:13-20`: a solid origin refuses; the
        // spider wall 216 / lizhahrd wall 187 veto even on air.
        let mut w = trap_world(900, 800, 450, 500);
        let mut protected = Vec::new();
        let mut rng = Rng::from_seed(7);
        // The origin below the pocket is solid stone.
        assert!(!place_mining_explosives(&mut w, 450, 503, &mut protected, &mut rng));
        for wall in [216u16, 187] {
            let mut w2 = trap_world(900, 800, 450, 500);
            let i = w2.index(450, 500);
            w2.tiles[i].wall = wall;
            let mut rng2 = Rng::from_seed(7);
            assert!(!place_mining_explosives(&mut w2, 450, 500, &mut protected, &mut rng2));
        }
        assert!(protected.is_empty());
    }

    #[test]
    fn the_mining_trap_places_the_ore_the_explosives_and_the_wire() {
        // The full body: the pocket origin finds the side wall, drops to
        // the pocket floor, the ShapeRunner scan is majority-solid (the
        // 17x9 pocket in a stone world), the ore fill + the hollow + the
        // two floor finds succeed, and the 141/411 pair wires up. The
        // hollow's blotched clear rides the direction double and can
        // disturb the floor columns on some seeds (the C# `Place1x1`/
        // `Place2x2` silently refuse there too) — the presence sweep finds
        // seeds with the full pair; the per-run invariants hold on every
        // placement.
        let tiers = crate::ores::SavedOreTiers::new();
        let ore_kinds = [
            if tiers.gold == 8 { 8u16 } else { 169 },
            if tiers.silver == 9 { 9 } else { 168 },
            if tiers.iron == 6 { 6 } else { 167 },
            if tiers.copper == 7 { 7 } else { 166 },
        ];
        let mut full = 0;
        let mut placed_any = 0;
        for seed in 1..=32u32 {
            let mut w = trap_world(900, 800, 450, 500);
            let mut protected = Vec::new();
            let mut rng = Rng::from_seed(seed as u64);
            if !place_mining_explosives(&mut w, 450, 500, &mut protected, &mut rng) {
                continue;
            }
            placed_any += 1;
            assert!(
                w.tiles.iter().any(|t| t.active() && ore_kinds.contains(&t.kind)),
                "the vein carries the SelectRandom ore kind (seed {seed})"
            );
            // The red wire run exists between the pair.
            assert!(
                (0..w.width)
                    .any(|x| (0..w.height).any(|y| w.wires.get(x, y, crate::wiring::WireColor::Red))),
                "the WireLine ran (seed {seed})"
            );
            // `MiningExplosivesBiome.cs:82`: the protected box is the 30x20 area inflated by 5.
            assert_eq!(protected.len(), 1);
            assert_eq!((protected[0].2, protected[0].3), (40, 30));
            let has141 = w.tiles.iter().any(|t| t.active() && t.kind == 141);
            let n411 = w.tiles.iter().filter(|t| t.active() && t.kind == 411).count();
            assert!(n411 == 0 || n411 == 4, "the detonator is all-or-nothing");
            if has141 && n411 == 4 {
                full += 1;
            }
        }
        assert!(placed_any > 0, "the trap places in the stone pocket");
        assert!(full > 0, "a seed places the full 141 + 2x2 411 pair");
    }

    #[test]
    fn the_mining_trap_refuses_the_second_box_over_the_first() {
        // `StructureMap.CanPlace` (`StructureMap.cs:24-49`): the inflated
        // protected box refuses an overlapping second trap.
        let mut w = trap_world(900, 800, 450, 500);
        let mut protected = vec![(400, 460, 120, 100)];
        let mut rng = Rng::from_seed(7);
        assert!(!place_mining_explosives(&mut w, 450, 500, &mut protected, &mut rng));
        assert_eq!(protected.len(), 1, "no second box registered");
    }

    #[test]
    fn the_mining_pass_is_deterministic_for_a_seed() {
        let run = || {
            let mut w = trap_world(900, 800, 450, 500);
            // A wider air band so the pass's random origins find pockets.
            for x in 380..520 {
                for y in 480..520 {
                    let i = w.index(x, y);
                    w.tiles[i] = Tile::default();
                }
            }
            pass_mining_explosives(
                &mut w,
                200.0,
                460.0,
                3,
                crate::seeds::SeedFlags::default(),
                &mut Vec::new(),
                &mut Rng::from_seed(21),
            );
            super::super::world_hash::world_hash(&w)
        };
        assert_eq!(run(), run());
    }

    /// c3314: `WorldGen.PlaceTile(result.X, result.Y, 141, mute: true,
    /// forced: true)` (`MiningExplosivesBiome.cs:79`) runs
    /// `tile.Clear(Tile | TilePaint | Slope)` on the inactive target cell
    /// (`WorldGen.cs:60070-60073`) BEFORE the `case 141 → Place1x1` dispatch
    /// (`:60728-60735`). `Tile.Clear` zeroes type/frames (`Tile.cs:746-752`),
    /// block paint + Glow/Echo coatings (`ClearBlockPaintAndCoating`,
    /// `Tile.cs:759-762`, `:904-909`) and slope/half-brick (`Tile.cs:773-777`),
    /// keeping wall/liquid/wiring/actuator; a refused `Place1x1` (`:45652`)
    /// therefore still leaves the cell cleared.
    #[test]
    fn c3314_place_explosives_clears_before_the_place1x1_gate() {
        fn stale_cell_world() -> World {
            let mut w = World::new("ex".into(), 40, 40);
            let i = w.index(20, 20);
            let t = &mut w.tiles[i];
            t.kind = 53;
            t.wall = 27;
            t.frame_x = 18;
            t.frame_y = 36;
            t.set_paint(5);
            t.set_slope(2);
            t.liquid = 100;
            t.set_liquid_kind(crate::tile::LiquidKind::Lava);
            t.flags |= crate::tile::FLAG_HALF_BRICK
                | crate::tile::FLAG_FULLBRIGHT
                | crate::tile::FLAG_ACTUATOR
                | crate::tile::FLAG_INACTIVE;
            w.set_invisible_block(20, 20, true);
            w
        }

        // Air below (not SolidTile2): Place1x1 refuses, the Clear stays.
        let mut w = stale_cell_world();
        assert!(!solid_tile2(&w, 20, 21));
        place_explosives_tile(&mut w, 20, 20);
        let t = *w.tile(20, 20).unwrap();
        assert!(!t.active(), "active(false)");
        assert_eq!(t.kind, 0, "Clear(Tile) zeroes type");
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "Clear(Tile) zeroes frames");
        assert_eq!(t.paint(), 0, "Clear(TilePaint) clears block paint");
        assert!(!t.fullbright_block(), "ClearBlockPaintAndCoating clears Glow");
        assert!(
            !w.invisible_block(20, 20),
            "ClearBlockPaintAndCoating clears Echo"
        );
        assert_eq!(t.slope(), 0, "Clear(Slope) zeroes the slope");
        assert!(!t.half_brick(), "Clear(Slope) clears the half-brick");
        assert_eq!(t.wall, 27, "wall survives");
        assert_eq!(t.liquid, 100, "liquid survives");
        assert_eq!(t.liquid_kind(), crate::tile::LiquidKind::Lava);
        assert!(t.actuator(), "actuator survives");
        assert!(t.inactive(), "inActive survives Tile.Clear(Tile)");

        // The boulder-floor veto (`:45652`) also refuses after the Clear.
        let mut w = stale_cell_world();
        let f = w.index(20, 21);
        w.tiles[f].kind = 138;
        w.tiles[f].flags |= FLAG_ACTIVE;
        assert!(crate::tiledata::SET_BOULDERS.has(138));
        place_explosives_tile(&mut w, 20, 20);
        let t = *w.tile(20, 20).unwrap();
        assert!(!t.active() && t.kind == 0, "boulder floor: cleared, not placed");
        assert!(!t.fullbright_block());

        // An active target cell is untouched: Clear is skipped (`:60070`) and
        // Place1x1's `!tile.active()` refuses (`:45652`).
        let mut w = stale_cell_world();
        let f = w.index(20, 21);
        w.tiles[f].kind = 1;
        w.tiles[f].flags |= FLAG_ACTIVE;
        let target = w.index(20, 20);
        w.tiles[target].kind = 53;
        w.tiles[target].flags |= FLAG_ACTIVE;
        let before = w.tiles[target];
        place_explosives_tile(&mut w, 20, 20);
        assert_eq!(w.tiles[target], before, "active cell: no Clear, no write");

        // PlaceTile's outer gate is plain in-world (`:59951`), so x=1 still
        // takes Clear; Place1x1 then refuses via `InWorld(x, y, 2)` (`:45628`).
        let mut w = World::new("exb".into(), 40, 40);
        let cell = w.index(1, 20);
        w.tiles[cell].kind = 53;
        w.tiles[cell].flags |= crate::tile::FLAG_FULLBRIGHT;
        let f = w.index(1, 21);
        w.tiles[f].kind = 1;
        w.tiles[f].flags |= FLAG_ACTIVE;
        place_explosives_tile(&mut w, 1, 20);
        let t = *w.tile(1, 20).unwrap();
        assert!(!t.active() && t.kind == 0, "Clear ran before InWorld(x, y, 2)");
        assert!(!t.fullbright_block());

        // A valid placement: solid floor, inactive cell → active 141.
        let mut w = stale_cell_world();
        let f = w.index(20, 21);
        w.tiles[f].kind = 1;
        w.tiles[f].flags |= FLAG_ACTIVE;
        place_explosives_tile(&mut w, 20, 20);
        let t = *w.tile(20, 20).unwrap();
        assert!(t.active() && t.kind == 141, "Place1x1 writes active 141");
        assert_eq!((t.frame_x, t.frame_y), (0, 0));
        assert_eq!(t.paint(), 0);
        assert!(!t.fullbright_block() && !w.invisible_block(20, 20));
        assert_eq!(t.slope(), 0);
        assert!(!t.half_brick());
    }

    /// c3315: `Place2x2`'s default floor gate (`WorldGen.cs:51902-51906`)
    /// calls the Tile overload `SolidTile2(tileSafely)` (`:70895-70912`:
    /// active && tileSolid && slope()==0 && !halfBrick && !inActive — NO
    /// `Platforms && topSlope` arm), not the coordinates overload
    /// (`:71253-71270`). A top-sloped platform (19) passes the coords
    /// overload but fails the Tile one; `Place2x2` then accepts it only via
    /// `Main.tileTable[19]` (`Main.cs:8321`).
    #[test]
    fn c3315_place_2x2_floor_gate_uses_the_tile_overload() {
        let mut w = World::new("p2".into(), 40, 40);
        for x in 0..40 {
            let i = w.index(x, 20);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        for x in [19, 20] {
            let i = w.index(x, 20);
            w.tiles[i].kind = 19; // platform: tileSolid + Platforms + tileTable
            w.tiles[i].set_slope(1); // topSlope
        }
        assert!(solid_tile2(&w, 19, 20), "coords overload: platform top-slope arm");
        assert!(!solid_tile2_tile(w.tile(19, 20)), "Tile overload: slope != 0 fails");
        assert!(solid_tile2_tile(None), "null tile reads as solid");
        place_2x2_floor_tile(&mut w, 20, 19, 411);
        assert!(
            w.tile(19, 18).is_some_and(|t| t.active() && t.kind == 411),
            "Place2x2 accepts the platform via tileTable[19]"
        );
        assert!(w.tile(20, 19).is_some_and(|t| t.active() && t.kind == 411));

        // Half-bricked stone is refused by both overloads.
        let mut w2 = World::new("p2b".into(), 40, 40);
        for x in 0..40 {
            let i = w2.index(x, 20);
            w2.tiles[i].kind = 1;
            w2.tiles[i].flags |= FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK;
        }
        assert!(!solid_tile2(&w2, 19, 20));
        assert!(!solid_tile2_tile(w2.tile(19, 20)));
        place_2x2_floor_tile(&mut w2, 20, 19, 411);
        assert!(!w2.tile(19, 18).is_some_and(|t| t.active()));
    }

    #[test]
    fn the_mining_pass_skips_the_sub_vanilla_width() {
        // `WorldGen.cs:27386-27389`: `Next(380, maxTilesX - 380)` throws on a
        // world < 760 wide (at 760, `Next(380, 380)` still spends one Sample) —
        // the port's guard skips the block (the SEED42_512 pin stays unchanged).
        let mut w = trap_world(512, 512, 256, 300);
        let placed = pass_mining_explosives(
            &mut w,
            150.0,
            300.0,
            3,
            crate::seeds::SeedFlags::default(),
            &mut Vec::new(),
            &mut Rng::from_seed(21),
        );
        assert_eq!(placed, 0);
        assert!(
            !w.tiles.iter().any(|t| t.active() && (t.kind == 141 || t.kind == 411)),
            "nothing placed on the 512-wide world"
        );
    }

    #[test]
    fn the_mining_count_multiplier_is_the_trap_world_one_point_five() {
        // `WorldGen.cs:21240-21243`: `(getGoodWorld || noTraps) &&
        // !notTheBees` scales the count by 1.5 (int truncation); the
        // notTheBees arm keeps the raw count.
        use crate::seeds::SeedFlags;
        let classic = SeedFlags::default();
        let worthy = SeedFlags::from_sum(SeedFlags::FOR_THE_WORTHY);
        let no_traps = SeedFlags::from_sum(SeedFlags::NO_TRAPS);
        let bees_worthy = SeedFlags::from_sum(SeedFlags::FOR_THE_WORTHY | SeedFlags::NOT_THE_BEES);
        assert_eq!(explosive_trap_count(14, classic), 14);
        assert_eq!(explosive_trap_count(14, worthy), 21);
        assert_eq!(explosive_trap_count(29, worthy), 43); // 43.5 truncates
        assert_eq!(explosive_trap_count(14, no_traps), 21);
        assert_eq!(explosive_trap_count(14, bees_worthy), 14);
    }

    #[test]
    fn the_wire_line_keeps_the_original_endpoint_axes() {
        // `WorldUtils.cs:111-131`: the horizontal run rides the ORIGINAL
        // start.Y and the vertical run the ORIGINAL end.X, even when the
        // swaps reorder the corners.
        let mut w = World::new("wl".into(), 40, 40);
        wire_line(&mut w, (10, 20), (5, 30));
        // start.Y = 20: the horizontal run x 5..=10 at y 20.
        for x in 5..=10 {
            assert!(w.wires.get(x, 20, crate::wiring::WireColor::Red));
        }
        // end.X = 5: the vertical run y 20..=30 at x 5.
        for y in 20..=30 {
            assert!(w.wires.get(5, y, crate::wiring::WireColor::Red));
        }
        assert!(!w.wires.get(10, 25, crate::wiring::WireColor::Red));
    }

    #[test]
    fn the_thin_ice_freezes_the_snow_cavern_and_drains_the_pocket() {
        // `ThinIceBiome.Place` (`ThinIceBiome.cs:9-34`): the snow-
        // dominant 50×50 box passes the gate, the shrinking blotched
        // circles leave 162 (BreakableIce) behind, and a liquid cell
        // inside the first circle freezes AND drains (`:29`).
        let mut w = snow_pocket_world();
        // A water pocket cell inside the scan box (and the first circle).
        let i = w.index(200, 172);
        w.tiles[i].liquid = 255;
        let mut rng = Rng::from_seed(7);
        assert!(place_thin_ice(&mut w, 200, 170, &mut rng));
        let ice = w.tiles.iter().filter(|t| t.active() && t.kind == 162).count();
        assert!(ice > 100, "the thin ice sheet ({ice})");
        // The liquid chain drains the pocket (`SetLiquid(0,0)`): no liquid
        // survives in the pocket region (the blotched circles cover it).
        let pocket_liquid = (195..205)
            .flat_map(|x| (166..174).map(move |y| (x, y)))
            .filter(|&(x, y)| w.tile(x, y).is_some_and(|t| t.liquid > 0))
            .count();
        assert_eq!(pocket_liquid, 0, "the pocket drained");
        // The freeze reaches the pocket region; the exact cell is
        // RNG-dependent, so assert the neighbourhood.
        let pocket_ice = (195..205)
            .flat_map(|x| (166..174).map(move |y| (x, y)))
            .filter(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 162))
            .count();
        assert!(pocket_ice > 0, "the freeze reached the pocket ({pocket_ice})");
    }

    #[test]
    fn the_thin_ice_rejects_the_hive_the_stone_and_the_mud() {
        // `:16-19`: one hive tile vetoes. `:20-23`: snow must strictly
        // outnumber the mud AND the dirt+stone (active cells only — air
        // is inactive and never counted): a stone cavern (0 snow), a mud
        // cavern (mud >= snow) and a dirt-dominant box all fail.
        let mut w = snow_pocket_world();
        let i = w.index(210, 160);
        w.tiles[i].kind = 225;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = Rng::from_seed(7);
        assert!(!place_thin_ice(&mut w, 200, 170, &mut rng));

        let mut stone = snow_pocket_world();
        for t in stone.tiles.iter_mut() {
            if t.active() {
                t.kind = 1;
            }
        }
        assert!(!place_thin_ice(&mut stone, 200, 170, &mut rng));

        let mut mud = snow_pocket_world();
        for t in mud.tiles.iter_mut() {
            if t.active() {
                t.kind = 59;
            }
        }
        assert!(!place_thin_ice(&mut mud, 200, 170, &mut rng));

        // A dirt-dominant box: the upper 26 rows of the 50×50 scan box
        // are active dirt 0, the lower 24 stay snow — dirt (1300) beats
        // snow (1200), so the strict `snow > dirt+stone` gate rejects.
        let mut dirty = snow_pocket_world();
        for x in 175..225 {
            for y in 145..171 {
                let i = dirty.index(x, y);
                dirty.tiles[i].kind = 0;
                dirty.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        assert!(!place_thin_ice(&mut dirty, 200, 170, &mut rng));

        // The gates draw nothing before the radius roll — the stream is
        // untouched on every reject.
        let mut a = Rng::from_seed(11);
        let mut b = Rng::from_seed(11);
        place_thin_ice(&mut stone, 200, 170, &mut a);
        assert_eq!(a.next_u32(), b.next_u32());
    }

    #[test]
    fn the_thin_ice_keeps_the_chests_and_the_hive_walls() {
        // `:29`'s SkipTiles(21, 467, 226, 237): a chest, a dead-man chest,
        // an hive wall and a planter inside the liquid chain's circle keep
        // their kind (chain 1's OnlyTiles list excludes them too).
        let mut w = snow_pocket_world();
        for (x, y, kind) in [(200, 172, 21u16), (199, 170, 226), (200, 170, 467), (201, 170, 237)] {
            let i = w.index(x, y);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tiles[i].liquid = 255;
        }
        let mut rng = Rng::from_seed(7);
        assert!(place_thin_ice(&mut w, 200, 170, &mut rng));
        assert_eq!(w.tile(200, 172).unwrap().kind, 21, "the chest survives the freeze");
        assert_eq!(w.tile(199, 170).unwrap().kind, 226, "the hive wall survives the freeze");
        assert_eq!(w.tile(200, 170).unwrap().kind, 467, "the dead-man chest survives");
        assert_eq!(w.tile(201, 170).unwrap().kind, 237, "the planter survives the freeze");
    }

    #[test]
    fn the_thin_ice_pass_is_deterministic_and_gives_up_on_dry_worlds() {
        // The pass replays bit-exact for a seed; on a world where every
        // gate rejects (the stone cavern), the 1001-failure streak
        // (`num8 > 1000`, give-up at `WorldGen.cs:21135-21140`; block
        // `:21116-21141`) burns the wanted patches and the pass terminates
        // with zero placed — no 162 anywhere.
        let run = || {
            let mut w = snow_pocket_world();
            pass_thin_ice(&mut w, 100.0, 3, &mut Rng::from_seed(31));
            super::super::world_hash::world_hash(&w)
        };
        assert_eq!(run(), run());
        let mut dry = World::new("ti".into(), 600, 800);
        for t in dry.tiles.iter_mut() {
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
        }
        let placed = pass_thin_ice(&mut dry, 100.0, 3, &mut Rng::from_seed(31));
        assert_eq!(placed, 0);
        assert!(!dry.tiles.iter().any(|t| t.active() && t.kind == 162));
    }

    // --- the dead man's chests (W4-c29) --------------------------------------

    /// A stone world with the trap cavern the finders want: air
    /// `x 435..=464, y 496..=515` (the boulder scan line `y=495` hits the
    /// solid ceiling immediately — `yPush 0` — and the dart side-finds
    /// land on the walls 15-16 cells out), a solid floor row `y=504` for
    /// the explosive spots, and the style-1 gold chest 2×2 at `(450, 500)`
    /// with its record. `dead_mans_good_spot` passes `strict_wall = false` (the
    /// baseline-wall adaptation, C0151), so the pre-laid walls 1/2/187/216 read
    /// as wall 0 and the open pocket flood-fills (well over the 40 gate); only
    /// a real wall bails `count_tiles` at 3500 (`WorldGen.cs:9539-9543`).
    fn dead_mans_world() -> World {
        let mut w = World::new("dmc".into(), 900, 800);
        for t in w.tiles.iter_mut() {
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
        }
        for x in 435..=464 {
            for y in 496..=515 {
                let i = w.index(x, y);
                w.tiles[i] = Tile::default();
            }
        }
        for x in 435..=464 {
            let i = w.index(x, 504);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        // The style-1 gold chest on the two-column `36 * style` grid
        // (`PlaceChestDirect`, `WorldGen.cs:58451`): left 36, right 54.
        for (dx, dy, fx, fy) in [(0, 0, 36, 0), (1, 0, 54, 0), (0, 1, 36, 18), (1, 1, 54, 18)] {
            let i = w.index(450 + dx, 500 + dy);
            w.tiles[i].kind = 21;
            w.tiles[i].frame_x = fx;
            w.tiles[i].frame_y = fy;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.chests.push(crate::save::ChestRecord {
            x: 450,
            y: 500,
            name: String::new(),
            slots: vec![
                crate::save::ChestItem { stack: 3, kind: 757, prefix: 0 },
                crate::save::ChestItem { stack: 1, kind: 29, prefix: 0 },
            ],
            max_items: 40,
        });
        w.world_surface = 130.0;
        w.rock_layer = 400.0;
        w
    }

    #[test]
    fn the_dead_mans_good_spot_gates_draw_nothing() {
        // `IsAGoodSpot` (`:450-483`): the wrong chest style, a wire in the
        // 20-box and the ocean band each veto — and no gate draws.
        let mut w = dead_mans_world();
        assert!(dead_mans_good_spot(&w, 450, 500));
        // Style 0 (frameX 0) is not the gold chest.
        let i = w.index(450, 500);
        w.tiles[i].frame_x = 0;
        assert!(!dead_mans_good_spot(&w, 450, 500));
        w.tiles[i].frame_x = 36; // restore style 1 (`frameX / 36 == 1`)
        // A red wire 10 cells away vetoes (`countWires(x, y, 20)`).
        w.wires.set(460, 500, crate::wiring::WireColor::Red, true);
        assert!(!dead_mans_good_spot(&w, 450, 500));
        w.wires.set(460, 500, crate::wiring::WireColor::Red, false);
        // The ocean band: above oceanLevel (305) inside the 380 margins.
        assert!(!dead_mans_good_spot(&w, 100, 200));
        // `IsAGoodSpot` takes no `Rng` at all (the C# uses no
        // `GenBase._random`), so it can only be a pure state read.
        let before = super::super::world_hash::world_hash(&w);
        assert!(dead_mans_good_spot(&w, 450, 500));
        assert_eq!(
            before,
            super::super::world_hash::world_hash(&w),
            "the gate mutates nothing"
        );
    }

    #[test]
    fn the_dead_mans_chest_traps_the_gold_chest() {
        // `Place` (`:102-136`) on the cavern fixture: the 467 style-4
        // retype, the dart traps 137 wired to the chest, the boulder 138
        // 2×2 seats and the explosives 141 on the floor row.
        let mut placed_any = false;
        let mut sweater = 0;
        let mut no_sweater = 0;
        for seed in 1..=12u32 {
            let mut w = dead_mans_world();
            let mut rng = Rng::from_seed(seed as u64);
            if !place_dead_mans_chest(&mut w, (450, 500), &mut rng) {
                continue;
            }
            placed_any = true;
            // The 2×2 retype: frameX 144/162, frameY 0/18 (`:487-498`).
            for (dx, dy, fx, fy) in [(0, 0, 144, 0), (1, 0, 162, 0), (0, 1, 144, 18), (1, 1, 162, 18)] {
                let t = w.tile(450 + dx, 500 + dy).unwrap();
                assert_eq!((t.kind, t.frame_x, t.frame_y), (467, fx, fy), "seed {seed}");
            }
            assert!(w.tiles.iter().any(|t| t.active() && t.kind == 137), "a dart trap (seed {seed})");
            let n138 = w.tiles.iter().filter(|t| t.active() && t.kind == 138).count();
            assert!(n138 >= 4 && n138 % 4 == 0, "the boulder seats are 2x2 (seed {seed})");
            let n141 = w.tiles.iter().filter(|t| t.active() && t.kind == 141).count();
            // The centre is always distinct from the bands; the left and
            // right picks can land on the SAME cell (the accumulated-list
            // quirk) — 2 or 3 distinct explosives.
            assert!((2..=3).contains(&n141), "the centre + band explosives (seed {seed})");
            for t in w.tiles.iter().filter(|t| t.active() && t.kind == 141) {
                assert_eq!((t.frame_x, t.frame_y), (0, 0));
            }
            assert!(
                (0..w.width).any(|x| (0..w.height).any(|y| w.wires.get(x, y, crate::wiring::WireColor::Red))),
                "the wire runs exist (seed {seed})"
            );
            if w.chests[0].slots.iter().any(|s| s.kind == 5007 && s.stack == 1) {
                sweater += 1;
            } else {
                no_sweater += 1;
            }
        }
        assert!(placed_any, "the cavern fixture traps the chest");
        assert!(sweater > 0 && no_sweater > 0, "the Next(3) sweater roll splits the seeds");
    }

    #[test]
    fn the_dead_mans_sweater_shift_is_the_deepclone_loop() {
        // `TurnGoldChestIntoDeadMansChest` (`:485-520`): the occupied
        // slots copy DOWN one (the stale sources survive), slot 1 becomes
        // the sweater. Find a seed whose `Next(3)` is 0.
        let seed = (1..=60u32)
            .find(|&s| Rng::from_seed(s as u64).range(0, 3) == 0)
            .expect("a Next(3)==0 seed exists");
        let mut w = dead_mans_world();
        w.chests[0].slots = vec![
            crate::save::ChestItem { stack: 0, kind: 0, prefix: 0 },
            crate::save::ChestItem { stack: 0, kind: 0, prefix: 0 },
            crate::save::ChestItem { stack: 7, kind: 200, prefix: 0 },
        ];
        turn_gold_into_dead_mans(&mut w, (450, 500), &mut Rng::from_seed(seed as u64));
        let s = &w.chests[0].slots;
        assert_eq!(s.len(), 40, "materialized to maxItems");
        assert_eq!((s[1].stack, s[1].kind), (1, 5007), "the sweater at slot 1");
        assert_eq!((s[3].stack, s[3].kind), (7, 200), "slot 2 copied down");
        // The stale source survives: slot 1 was EMPTY so the k=1 copy is
        // skipped — slot 2 keeps its 7x200 AND slot 3 carries the clone
        // (the C# writes item[k+1] and never clears item[k], `:508-515`).
        assert_eq!((s[2].stack, s[2].kind), (7, 200), "the stale source");
    }

    #[test]
    fn the_dead_mans_explosive_bands_accumulate() {
        // `FindExplosiveTrapSpots` (`:336-395`): `list.Clear()` runs ONLY
        // after the centre pick — with an air centre and a solid right
        // band, the LEFT pick draws from the accumulated right-band list
        // (the C# quirk). The floor row is solid only at x 454..=461.
        let mut w = dead_mans_world();
        for x in 435..=464 {
            let i = w.index(x, 504);
            w.tiles[i] = Tile::default();
        }
        for x in 454..=461 {
            let i = w.index(x, 504);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut c = DeadMansCaches::default();
        find_explosive_trap_spots(&w, (450, 501), &mut Rng::from_seed(9), &mut c);
        assert!(c.explosives.len() >= 2, "the right pick + the accumulated left pick");
        assert!(c.explosives[0].0 >= 454, "the LEFT entry came from the right band");
        assert!(c.explosives.iter().all(|&(_, y)| y == 504));
    }

    #[test]
    fn the_dead_mans_enough_traps_gate() {
        // `AreThereEnoughTraps` (`:163-170`): (boulder OR explosive) AND
        // dart.
        let mut c = DeadMansCaches::default();
        assert!(!enough_traps(&c));
        c.darts.push(DartSpot { pos: (0, 0), direction_x: 1, x: 5, y: 0, x_push: 5 });
        assert!(!enough_traps(&c), "dart alone is not enough");
        c.explosives.push((0, 3));
        assert!(enough_traps(&c), "dart + explosive passes");
        c.explosives.clear();
        c.boulders.push(BoulderSpot { pos: (0, 0), y_push: -1, required_height: 4, best_type: 1 });
        assert!(enough_traps(&c), "dart + boulder passes");
    }

    #[test]
    fn the_dead_mans_boulder_wrapper_needs_an_empty_origin() {
        // `PlaceTile(138)` is not forced (`:613`): `Collision.EmptyTile`
        // vetoes an active origin BEFORE the Place2x2 body gates.
        let mut w = dead_mans_world();
        place_boulder_2x2(&mut w, 450, 495); // solid stone origin
        assert!(!w.tiles.iter().any(|t| t.active() && t.kind == 138));
    }

    #[test]
    fn the_dead_mans_pass_draws_the_count_after_the_scan() {
        // `WorldGen.cs:21090-21091`: the candidate scan's finder draws
        // precede the DeadManChests roll; the pick loop follows. The
        // manual replay pins the exact stream order.
        use super::super::config::{ScalingMode, WorldGenRange};
        let range = WorldGenRange { min: 10, max: 20, scale: ScalingMode::WorldWidth };
        let mut w = dead_mans_world();
        let mut a = Rng::from_seed(5);
        pass_dead_mans_chests(&mut w, Some(range), &[], &mut a);
        let mut w2 = dead_mans_world();
        let mut b = Rng::from_seed(5);
        let mut cands = possible_chests_to_trapify(&w2, &[], &mut b);
        let count = range.get_random(&mut b, w2.width, w2.height);
        let mut done = 0;
        let mut budget = 3000;
        while done < count && !cands.is_empty() {
            budget -= 1;
            if budget <= 0 {
                break;
            }
            let pick = b.range(0, cands.len() as i32) as usize;
            let j = cands[pick];
            let (x, y) = (w2.chests[j].x, w2.chests[j].y);
            place_dead_mans_chest(&mut w2, (x, y), &mut b);
            done += 1;
            cands.remove(pick);
        }
        assert_eq!(a.next_u32(), b.next_u32(), "scan -> roll -> picks");
    }

    #[test]
    fn the_dead_mans_pass_is_inert_without_chest_records() {
        // The pin path: `generate()` leaves `world.chests` empty — the
        // scan finds nothing and the block draws ONLY the config roll.
        use super::super::config::{ScalingMode, WorldGenRange};
        let range = WorldGenRange { min: 10, max: 20, scale: ScalingMode::WorldWidth };
        let mut w = dead_mans_world();
        w.chests.clear();
        let mut a = Rng::from_seed(17);
        let placed = pass_dead_mans_chests(&mut w, Some(range), &[], &mut a);
        assert_eq!(placed, 0);
        assert!(!w.tiles.iter().any(|t| t.active() && (t.kind == 467 || t.kind == 137 || t.kind == 138)));
        let mut b = Rng::from_seed(17);
        range.get_random(&mut b, w.width, w.height);
        assert_eq!(a.next_u32(), b.next_u32(), "only the count roll drew");
    }

    #[test]
    fn the_dual_dungeon_veto_tests_both_potential_quads() {
        // `EnchantedSwordBiome.cs:85-88`: with `dualDungeons` the shrine is
        // rejected when either CanPlace rectangle intersects ANY potential
        // dungeon bounds (`DungeonUtils.IntersectsAnyPotentialDungeonBounds`,
        // `DungeonUtils.cs:2162-2175`, walks the created `GenVars.dungeonGenVars`).
        // A classic world has ONE dungeon (`WorldGen.cs:11370-11371`, random
        // side), so the port's classic stand-in is the single right-side quad
        // (`0.55..0.95` of the width); the dual `SecretSeed`
        // (`WorldGen.cs:11483-11486`) adds the left quad (`0.05..0.45`,
        // `DungeonUtils.cs:2125-2126`).
        let mut w = World::new("dd".into(), 4200, 1200);
        w.world_surface = 300.0;
        // Classic: x=3000 is in the one right-side quad, x=500 is not.
        assert!(intersects_any_potential_dungeon_bounds(&w, &[(3000, 400, 40, 40)]));
        assert!(!intersects_any_potential_dungeon_bounds(&w, &[(500, 400, 40, 40)]));
        // Dual dungeons: both quads exist. x=500 sits only in the left quad,
        // x=3000 only in the right one.
        w.micro_seeds |= MicroSeedFlags::DUAL_DUNGEONS;
        assert!(intersects_any_potential_dungeon_bounds(&w, &[(3000, 400, 40, 40)]));
        assert!(intersects_any_potential_dungeon_bounds(&w, &[(500, 400, 40, 40)]));
        assert!(!intersects_any_potential_dungeon_bounds(&w, &[(50, 400, 40, 40)]));
    }

    /// c3311: `DungeonUtils.IntersectsAnyPotentialDungeonBounds`
    /// (`EnchantedSwordBiome.cs:85-88`) reads the stored `GenVars.dungeonGenVars`
    /// bounds built by `CreatePotentialDungeonBounds` (`DungeonCrawler.cs:109`),
    /// whose default `percentOnTop` is `(GenVars.worldSurfaceHigh + 10.0) /
    /// maxTilesY` under `SpecialSeedFeatures.DungeonEntranceIsUnderground`
    /// (drunk or noSurface, `SpecialSeedFeatures.cs:65-75`) and
    /// `(Main.worldSurface + 10.0) / maxTilesY` otherwise
    /// (`DungeonUtils.cs:2115-2118`).
    #[test]
    fn c3311_dual_dungeon_veto_uses_surface_high_under_underground_entrance() {
        let mut w = World::new("dd2".into(), 4200, 1200);
        w.world_surface = 300.0;
        w.surface_high = 500.0;
        // Classic: top = worldSurface + 10 = 310 — the y 400 rect intersects.
        assert!(intersects_any_potential_dungeon_bounds(&w, &[(3000, 400, 40, 40)]));
        // noSurface lifts the top band to worldSurfaceHigh + 10 = 510: the
        // y 400 rect now lies above the potential bounds.
        w.micro_seeds |= MicroSeedFlags::NO_SURFACE;
        assert!(!intersects_any_potential_dungeon_bounds(&w, &[(3000, 400, 40, 40)]));
        assert!(intersects_any_potential_dungeon_bounds(&w, &[(3000, 505, 40, 40)]));
        // Drunk alone also selects the underground entrance arm.
        w.micro_seeds = MicroSeedFlags::default();
        w.seeds |= crate::seeds::SeedFlags::DRUNK;
        assert!(!intersects_any_potential_dungeon_bounds(&w, &[(3000, 400, 40, 40)]));
        assert!(intersects_any_potential_dungeon_bounds(&w, &[(3000, 505, 40, 40)]));
    }

    #[test]
    fn the_seed_house_constructor_draws_and_converts() {
        // `HouseUtils.CreateBuilder` (`HouseUtils.cs:27-37`) runs the builder
        // constructor after `AreRoomsValid`; `PotentiallyConvertToSeedHouse`
        // (`HouseBuilder.cs:126-375`): the classic arm spends exactly one
        // `NextFloat` (`NextDouble` cast) and keeps the family materials,
        // the errorWorld arm spends 7 style `Next` + `Next(20)` and rewrites
        // `TileType`/`WallType` from the `:137-220` table.
        let mut classic = World::new("mb".into(), 600, 600);
        let mut rng = Rng(11);
        let mut mirror = Rng(11);
        let _ = mirror.next_f64();
        let mats = house_builder_materials(&classic, HouseType::Wood, &mut rng);
        assert_eq!(
            (mats.tile_type, mats.wall_type, mats.chest_style, mats.uses_containers2),
            (30, 27, 1, false),
            "classic Wood keeps 30/27/1"
        );
        assert_eq!(rng.0, mirror.0, "one NextFloat draw");
        // Granite/Marble/Mushroom constructors never call the conversions.
        let mut rng = Rng(11);
        let mats = house_builder_materials(&classic, HouseType::Granite, &mut rng);
        assert_eq!(
            (mats.tile_type, mats.wall_type, mats.chest_style, mats.uses_containers2),
            (369, 181, 50, false),
            "Granite keeps its materials"
        );
        assert_eq!(rng.0, Rng(11).0, "no draws for Granite");

        classic.micro_seeds |= MicroSeedFlags::ERROR_WORLD;
        let mut rng = Rng(11);
        let mut mirror = Rng(11);
        for max in [49, 49, 35, 44, 39, 40, 44] {
            mirror.next_max(max);
        }
        let roll = mirror.next_max(20);
        let mats = house_builder_materials(&classic, HouseType::Ice, &mut rng);
        assert_eq!(rng.0, mirror.0, "7 style Next + Next(20)");
        let expected = match roll {
            1 => (422, 225),
            2 => (194, 75),
            3 => (541, 318),
            4 => (137, 147),
            5 => (48, 245),
            6 => (370, 182),
            7 => (140, 33),
            8 => (347, 174),
            9 => (508, 243),
            10 => (507, 242),
            11 => (546, 167),
            12 => (329, 169),
            13 => (326, 136),
            14 => (327, 137),
            15 => (345, 172),
            16 => (708, 347),
            17 => (501, 238),
            18 => (272, 225),
            19 => (421, 225),
            _ => (159, 43),
        };
        assert_eq!(
            (mats.tile_type, mats.wall_type),
            expected,
            "seed house tile/wall table"
        );
    }

    #[test]
    fn the_wood_builder_rainbow_conversions_draw_to_csharp() {
        // `WoodHouseBuilder.cs:23-25`: SeedHouse, then
        // `PotentiallyConvertToRainbowBrick` (`HouseBuilder.cs:93-112`) and
        // `PotentiallyConvertToRainbowMossBlock` (`:82-91`). Classic
        // NextFloat > 0.4 short-circuits the list, but the brick/moss rolls
        // still run when their seed flags are set. Find a seed whose
        // NextFloat is <= 0.4 so the seed house proceeds.
        let seed = (1..1000u64)
            .find(|&s| {
                let mut probe = Rng(s);
                (probe.next_f64() as f32) <= 0.4f32
            })
            .expect("a seed with NextFloat <= 0.4");

        // tenth + getGood -> `Next(7)`; no list (flags only tenth/good);
        // then rainbowStuff -> `Next(2)`.
        let mut w = World::new("mb".into(), 600, 600);
        w.seeds
            .insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        w.seeds
            .insert(crate::seeds::SeedFlags::FOR_THE_WORTHY);
        w.micro_seeds |= MicroSeedFlags::RAINBOW_STUFF;
        let mut rng = Rng(seed);
        let mut mirror = Rng(seed);
        let _ = mirror.next_f64();
        let r7 = mirror.next_max(7);
        let r2 = mirror.next_max(2);
        let mats = house_builder_materials(&w, HouseType::Wood, &mut rng);
        let (tile, wall) = (mats.tile_type, mats.wall_type);
        assert_eq!(rng.0, mirror.0, "NextFloat + Next(7) + Next(2)");
        let mut exp_tile = 30;
        let mut exp_wall = 27;
        if r7 == 0 {
            exp_tile = 160;
            exp_wall = 44;
        }
        if r2 == 0 {
            exp_tile = 692;
            exp_wall = 346;
        }
        assert_eq!((tile, wall), (exp_tile, exp_wall));

        // Ice + worldIsFrozen: the `Next(3) == 0` gate and the 145/146 list
        // (`HouseBuilder.cs:250-254, 360-371`), then the `Next(list.Count)`
        // pick (`:261`).
        let mut ice = World::new("mb".into(), 600, 600);
        ice.micro_seeds |= MicroSeedFlags::WORLD_IS_FROZEN;
        let mut rng = Rng(seed);
        let mut mirror = Rng(seed);
        let _ = mirror.next_f64();
        let r3 = mirror.next_max(3);
        let pick = if r3 == 0 {
            Some(mirror.next_max(2))
        } else {
            None
        };
        let mats = house_builder_materials(&ice, HouseType::Ice, &mut rng);
        let (tile, wall) = (mats.tile_type, mats.wall_type);
        assert_eq!(rng.0, mirror.0, "NextFloat + Next(3) [+ Next(2)]");
        match pick {
            None => assert_eq!((tile, wall), (321, 149)),
            Some(0) => assert_eq!((tile, wall), (145, 29)),
            Some(_) => assert_eq!((tile, wall), (146, 30)),
        }
    }

    #[test]
    fn the_campsite_checks_and_appends_the_protected_rect() {
        // `CampsiteBiome.cs:20`: `structures.CanPlace(rect)` and `:114`:
        // `structures.AddProtectedStructure(rect, 4)` (inflated by 4).
        let mut w = World::new("cp".into(), 400, 400);
        for x in 0..400 {
            for y in 100..400 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 50.0;
        w.rock_layer = 100.0;
        let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
        let mut rng = Rng(5);
        let mut probe = rng.clone();
        let num = probe.range(6, 10);
        let _ = probe.range(1, 5);
        assert!(place_campsite(&mut w, 200, 120, &mut protected, &mut rng));
        assert_eq!(
            protected,
            vec![(200 - num - 4, 120 - num - 4, num * 2 + 8, num * 2 + 8)],
            "AddProtectedStructure inflates the rect by 4"
        );
        // A06-0016: the chest `OnlyWalls(0)` sweep places the chosen wall family
        // 196..=199 through `Actions.PlaceWall` (`CampsiteBiome.cs:36,68-69`).
        assert!(
            w.tiles.iter().any(|t| (196..=199).contains(&t.wall)),
            "the campsite wall family 196-199 is written on empty walls"
        );
        // A fresh origin inside the protected rect is rejected by the
        // `CanPlace` protected scan before any placement (the same seed and
        // a fresh solid world pass the circle gate and the tile sweep).
        let mut w5 = World::new("cp".into(), 400, 400);
        for x in 0..400 {
            for y in 100..400 {
                let i = w5.index(x, y);
                w5.tiles[i].kind = 1;
                w5.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w5.world_surface = 50.0;
        w5.rock_layer = 100.0;
        let mut protected5 = protected.clone();
        assert!(!place_campsite(&mut w5, 200, 120, &mut protected5, &mut Rng(5)));
        assert_eq!(protected5.len(), 1, "a rejected site pushes nothing");
    }

    #[test]
    fn a06_0113_campsite_place_tile_prologue_and_tent_keeps_liquid() {
        // A06-0113 / `CampsiteBiome.cs:85,98-102` + `WorldGen.cs:60070-60079`:
        // the campfire 215 and tent 332 ride `WorldGen.PlaceTile`, not the raw
        // `place_3x2`/`put()`. An inactive anchor cell must lose stale
        // slope/paint/Echo (`Clear(Tile|TilePaint|Slope)`), and the 1x1 tent
        // default arm must keep the cell's liquid and wall frame.
        let mut w = World::new("cp".into(), 60, 60);
        for x in 0..60 {
            for y in 40..60 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        {
            let i = w.index(30, 39);
            w.tiles[i].set_slope(1);
            w.tiles[i].set_paint(3);
            w.set_invisible_block(30, 39, true);
        }
        let mut rng = Rng(5);
        assert!(house_place_tile(&mut w, &mut rng, 30, 39, 215, 0, false));
        let anchor = *w.tile(30, 39).unwrap();
        assert!(anchor.active() && anchor.kind == 215);
        assert_eq!(anchor.slope(), 0, "inactive-anchor Clear resets the slope");
        assert_eq!(anchor.paint(), 0, "inactive-anchor Clear resets block paint");
        assert!(!w.invisible_block(30, 39), "Clear resets the Echo coating");
        assert_eq!(anchor.frame_y, 18, "Place3x2 writes the bottom 215 sheet");
        {
            let i = w.index(20, 39);
            w.tiles[i].liquid = 1;
            w.tiles[i].wall = 0;
            w.tiles[i].wall_frame = 5;
        }
        assert!(house_place_tile(&mut w, &mut rng, 20, 39, 332, 0, false));
        let tent = *w.tile(20, 39).unwrap();
        assert!(tent.active() && tent.kind == 332);
        assert_eq!(tent.liquid, 1, "PlaceTile(332) keeps the cell liquid");
        assert_eq!(tent.wall_frame, 5, "PlaceTile(332) keeps the wall frame");
        let src = include_str!("mini_biomes.rs");
        let start = src.find("fn place_campsite(").unwrap();
        let end = src.find("fn spike_solid_tile(").unwrap();
        let campsite = &src[start..end];
        assert!(campsite.contains("house_place_tile(world, rng, ox, num4, 215, style, false)"));
        assert!(campsite
            .contains("house_place_tile(world, rng, ox + num6 - m, num4 - n, 332, 0, false)"));
        assert!(!campsite.contains("put(world, ox + num6"));
        assert!(!campsite.contains("place_3x2(world, ox, num4, 215"));
    }

    #[test]
    fn the_campsite_pass_threads_the_protected_list() {
        // `pass_campsites_protected` is the structure-map-aware entry: the
        // pass's origins honour and append to the caller's protected list.
        let mut w = World::new("cp".into(), 1600, 800);
        for x in 0..1600 {
            for y in 0..800 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 1.0;
        w.rock_layer = 300.0;
        let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
        let placed = pass_campsites_protected(&mut w, &mut protected, &mut Rng(5));
        assert!(placed > 0, "the solid desert places campsites");
        assert_eq!(protected.len(), placed as usize);
    }

    #[test]
    fn the_spike_pits_follow_add_spike_caves() {
        // `WorldGen.cs:24348-24411`: the 3/5/7 + Next(2) count, the
        // `countTiles(jungle: false, lavaOk: true)` gate [500, 3500) and
        // the `maxTilesX / 2` retry loop. An all-solid world always counts
        // zero, so every pit spends the whole 400-retry budget and places
        // nothing — the draw stream pins the bands and the retry budget.
        let mut w = World::new("sp".into(), 800, 800);
        for x in 0..800 {
            for y in 0..800 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 300.0;
        w.rock_layer = 500.0;
        let spans = super::super::biomes::BiomeSpans {
            jungle_start: 0,
            jungle_end: 0,
            dungeon_x: 0,
        };
        let mut rng = Rng(9);
        let mut mirror = Rng(9);
        let count = 3 + mirror.next_max(2);
        for _ in 0..count {
            let _ = mirror.range(200, 600);
            let _ = mirror.range(400, 570);
            for _ in 0..400 {
                let _ = mirror.range(200, 600);
                let _ = mirror.range(530, 570);
            }
        }
        let placed = pass_spike_pits(&mut w, &spans, 500.0, &mut rng);
        assert_eq!(placed, 0, "an all-solid world places no spike pit");
        assert_eq!(rng.0, mirror.0, "count + initial bands + 400 retries");
    }

    #[test]
    fn the_spike_pit_count_tiles_reads_the_shroom_and_wall_rules() {
        // `WorldGen.countTiles` (`WorldGen.cs:9498-9587`): open cells are
        // counted once; a solid tile-70 cell is re-visited from each open
        // neighbour, so `shroomCount` lands at 4 for the single cell in an
        // open 40x40 pocket; any non-zero wall bails to maxTileCount.
        let mut w = World::new("sp".into(), 60, 60);
        for x in 0..60 {
            for y in 0..60 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for x in 10..50 {
            for y in 10..50 {
                let i = w.index(x, y);
                w.tiles[i] = Tile::default();
            }
        }
        let c = w.index(30, 30);
        w.tiles[c].kind = 70;
        w.tiles[c].flags |= FLAG_ACTIVE;
        assert_eq!(
            spike_count_tiles(&w, 11, 11, false),
            (1599, 4),
            "1599 open cells and 4 visits to the solid 70 tile"
        );
        // notTheBees makes tile 225 solid (`WorldGen.cs:24371-24375`) — and
        // in 1.4.6.2 tile 225 (Hive) is already `tileSolid` at boot
        // (`Main.cs:10522 tileSolid[225] = true`), so the flip is a
        // save/restore of `true` and the hive tile is solid either way
        // (`TILE_SOLID.has(225)`).
        let mut hive = World::new("sp".into(), 20, 20);
        let h = hive.index(5, 5);
        hive.tiles[h].kind = 225;
        hive.tiles[h].flags |= FLAG_ACTIVE;
        assert!(
            spike_solid_tile(&hive, 5, 5, false),
            "Main.cs:10522: tileSolid[225] = true at boot"
        );
        assert!(spike_solid_tile(&hive, 5, 5, true));
        // Baseline pre-laid walls (1/2/187/216) read as wall 0 (C0151).
        let i = w.index(20, 20);
        w.tiles[i].wall = 1;
        let (tiles, _) = spike_count_tiles(&w, 11, 11, false);
        assert_eq!(tiles, 1599, "a pre-laid baseline wall is not a real wall");
        // A real wall bails the non-jungle count (`WorldGen.cs:9539-9543`).
        w.tiles[i].wall = 3;
        let (tiles, _) = spike_count_tiles(&w, 11, 11, false);
        assert_eq!(tiles, 3500, "a real walled cell trips the maxTileCount bail");
    }

    #[test]
    fn the_sword_shrine_places_the_3x2_framed_sword() {
        // `EnchantedSwordBiome.cs:101-108`: `PlaceTile(..., 187/186, mute:
        // true, forced: false, -1, 17/15)` → `Place3x2`
        // (`WorldGen.cs:52604-52734`): the six cells with
        // `frameX = 54*style + {0, 18, 36}`, `frameY` 0/18.
        let mut w = World::new("sw".into(), 100, 100);
        for x in 19..=21 {
            let i = w.index(x, 21);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        place_3x2_sword(&mut w, 20, 20, 187, 17);
        for (dx, fx, fy) in [
            (-1i32, 918i16, 0i16),
            (0, 936, 0),
            (1, 954, 0),
            (-1, 918, 18),
            (0, 936, 18),
            (1, 954, 18),
        ] {
            let t = w.tile(20 + dx, if fy == 0 { 19 } else { 20 }).unwrap();
            assert!(t.active() && t.kind == 187, "tile 187 at dx {dx} fy {fy}");
            assert_eq!((t.frame_x, t.frame_y), (fx, fy));
        }
        // 186 style 15: 54*15 = 810.
        let mut w2 = World::new("sw".into(), 100, 100);
        for x in 19..=21 {
            let i = w2.index(x, 21);
            w2.tiles[i].kind = 1;
            w2.tiles[i].flags |= FLAG_ACTIVE;
        }
        place_3x2_sword(&mut w2, 20, 20, 186, 15);
        let t = w2.tile(21, 19).unwrap();
        assert!(t.active() && t.kind == 186 && t.frame_x == 846 && t.frame_y == 0);
        // a missing floor cell refuses all six writes.
        let mut w3 = World::new("sw".into(), 100, 100);
        for x in 19..=20 {
            let i = w3.index(x, 21);
            w3.tiles[i].kind = 1;
            w3.tiles[i].flags |= FLAG_ACTIVE;
        }
        place_3x2_sword(&mut w3, 20, 20, 187, 17);
        assert!(!w3.tile(20, 19).unwrap().active(), "no floor -> nothing placed");
        // an active boulder under the middle column refuses too.
        let mut w4 = World::new("sw".into(), 100, 100);
        for x in 19..=21 {
            let i = w4.index(x, 21);
            w4.tiles[i].kind = 1;
            w4.tiles[i].flags |= FLAG_ACTIVE;
        }
        let b = w4.index(20, 21);
        w4.tiles[b].kind = 138;
        place_3x2_sword(&mut w4, 20, 20, 187, 17);
        assert!(!w4.tile(19, 19).unwrap().active(), "boulder -> nothing placed");
    }

    #[test]
    fn the_shrine_grass_uses_the_place_tile_arms() {
        // `ActionGrass.cs:14` → `PlaceTile(x, y, 3/73, mute: true)`
        // (`WorldGen.cs:59939-60177`, `:60831-60859`).
        let mut w = World::new("gr".into(), 60, 60);
        for x in 10..50 {
            let i = w.index(x, 30);
            w.tiles[i].kind = 2;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        // tile 73: the default arm — active, frame 0, no draws.
        let mut rng = Rng(3);
        let before = rng.0.clone();
        assert!(place_flower_tile(&mut w, &mut rng, 20, 29, 73));
        assert_eq!(rng.0, before, "tile 73 draws nothing");
        let t = w.tile(20, 29).unwrap();
        assert!(t.active() && t.kind == 73 && t.frame_x == 0 && t.frame_y == 0);
        // tile 3 on tile 2 with wall 0 (allows plants): the wall branch
        // `Next(50)` → else `Next(35)` → else `Next(6)`.
        let mut rng = Rng(3);
        let mut mirror = Rng(3);
        let f50 = mirror.next_max(50);
        let frame_expected = if f50 == 0 {
            144
        } else {
            let f35 = mirror.next_max(35);
            if f35 == 0 {
                const LIST: [i32; 14] = [6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];
                (LIST[mirror.next_max(14) as usize] * 18) as i16
            } else {
                (mirror.next_max(6) * 18) as i16
            }
        };
        assert!(place_flower_tile(&mut w, &mut rng, 21, 29, 3));
        assert_eq!(rng.0, mirror.0, "Next(50) / Next(35) / Next(6) stream");
        let t = w.tile(21, 29).unwrap();
        assert!(t.active() && t.kind == 3);
        assert_eq!((t.frame_x, t.frame_y), (frame_expected, 0));
        // tile 3 in liquid: the `:60051-60068` veto precedes any draw.
        let mut w2 = World::new("gr".into(), 60, 60);
        let b = w2.index(10, 30);
        w2.tiles[b].kind = 2;
        w2.tiles[b].flags |= FLAG_ACTIVE;
        let liq = w2.index(10, 29);
        w2.tiles[liq].liquid = 1;
        let mut rng = Rng(5);
        let before = rng.0.clone();
        assert!(!place_flower_tile(&mut w2, &mut rng, 10, 29, 3));
        assert_eq!(rng.0, before, "liquid veto spends no draw");
        // tile 3 on stone: `IsFitToPlaceFlowerIn` rejects, no draw.
        let mut w3 = World::new("gr".into(), 60, 60);
        let s = w3.index(10, 30);
        w3.tiles[s].kind = 1;
        w3.tiles[s].flags |= FLAG_ACTIVE;
        let mut rng = Rng(5);
        let before = rng.0.clone();
        assert!(!place_flower_tile(&mut w3, &mut rng, 10, 29, 3));
        assert_eq!(rng.0, before, "unfit ground spends no draw");
        // tile 3 on tile 78: the `NextFromList(22)` (+ optional `Next(3)`)
        // arm (`WorldGen.cs:60120-60139`).
        let mut w4 = World::new("gr".into(), 60, 60);
        let g = w4.index(10, 30);
        w4.tiles[g].kind = 78;
        w4.tiles[g].flags |= FLAG_ACTIVE;
        let mut rng = Rng(7);
        let mut mirror = Rng(7);
        const LIST: [i32; 22] = [
            6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 24, 27, 30, 33, 36, 39, 42,
        ];
        let mut num2 = LIST[mirror.next_max(22) as usize];
        if matches!(num2, 21 | 24 | 27 | 30 | 33 | 36 | 39 | 42) {
            num2 += mirror.next_max(3);
        }
        assert!(place_flower_tile(&mut w4, &mut rng, 10, 29, 3));
        assert_eq!(rng.0, mirror.0, "NextFromList(22) + optional Next(3)");
        let t = w4.tile(10, 29).unwrap();
        assert!(t.active() && t.kind == 3 && t.frame_x == (num2 * 18) as i16);
    }

    /// c3298: `HouseBuilder.cs:683` calls `AddBuriedChest(cx, num)` which
    /// calls `PlaceChest(i - 1, num7 - 1)` (`WorldGen.cs:36622`); the C#
    /// `PlaceChest` body occupies rows `y - 1..y` (`PlaceChestDirect`
    /// `:58449-58468`), so the port's top-left row is `y - 1` and the anchor
    /// floor is `y + 1`. Passing the old off-by-one row refuses on the active
    /// frame; the bottom-row contract places all four cells with the style
    /// frames.
    #[test]
    fn the_house_chest_helper_maps_the_csharp_bottom_row_to_the_top_left() {
        let mut w = World::new("hc".into(), 60, 60);
        for x in 10..=20 {
            let i = w.index(x, 30);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        // `cy = 29` is the C# `num7 - 1` bottom row: body rows 28..=29,
        // floor anchor row 30.
        let mut rng = Rng(5);
        assert!(place_and_stock_chest(
            &mut w,
            10,
            29,
            21,
            1,
            &mut None,
            &mut rng
        ));
        for (dx, dy, fx, fy) in [
            (0, 28, 36, 0),
            (1, 28, 54, 0),
            (0, 29, 36, 18),
            (1, 29, 54, 18),
        ] {
            let t = w.tile(10 + dx, dy).unwrap();
            assert!(t.active() && t.kind == 21, "chest cell ({dx},{dy})");
            assert_eq!((t.frame_x, t.frame_y), (fx, fy), "style-1 frame");
        }
        assert!(w.tile(10, 30).unwrap().active(), "the floor row stands");
        // The old call (`cy = 30` = floor row) would put the body over the
        // active frame row 30 and refuse: the helper takes the bottom row.
        assert!(!place_and_stock_chest(
            &mut w,
            14,
            30,
            21,
            1,
            &mut None,
            &mut rng
        ));
        // Desert `UsesContainers2` kind 467 with its style 10 frame grid.
        assert!(place_and_stock_chest(
            &mut w,
            16,
            29,
            467,
            10,
            &mut None,
            &mut rng
        ));
        for (dx, dy, fx, fy) in [
            (0, 28, 360, 0),
            (1, 28, 378, 0),
            (0, 29, 360, 18),
            (1, 29, 378, 18),
        ] {
            let t = w.tile(16 + dx, dy).unwrap();
            assert!(t.active() && t.kind == 467, "467 chest cell ({dx},{dy})");
            assert_eq!((t.frame_x, t.frame_y), (fx, fy), "style-10 frame");
        }
    }

    /// c3298: `AddBuriedChest`'s downward scan (`WorldGen.cs:36305-36379`):
    /// `for (k = j; k < Main.maxTilesY - 10; k++) if (!SolidTile(i, k))
    /// continue;` — the first solid row `num7` at or below `j`, and the
    /// ceiling pass's `j = room.Y - 1` finds the room's top frame row.
    #[test]
    fn the_buried_chest_floor_scan_matches_add_buried_chest() {
        let mut w = World::new("bf".into(), 80, 120);
        for x in 10..=30 {
            for y in 50..=60 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        assert_eq!(add_buried_chest_floor(&w, 20, 40), Some(50));
        assert_eq!(add_buried_chest_floor(&w, 20, 50), Some(50));
        assert_eq!(add_buried_chest_floor(&w, 20, 61), None);
        assert_eq!(add_buried_chest_floor(&w, 20, 120 - 10), None);
        assert_eq!(add_buried_chest_floor(&w, 20, 200), None);
        // The ceiling pass: `j = room.Y - 1 = 49` → `num7 = 50` → C#
        // `PlaceChest(cx - 1, num7 - 1)` bottom row 49 → top-left 48.
        let found = add_buried_chest_floor(&w, 20, 49).expect("the top frame is the floor");
        assert_eq!(found, 50);
        let mut rng = Rng(5);
        assert!(place_and_stock_chest(
            &mut w,
            18,
            found - 1,
            21,
            0,
            &mut None,
            &mut rng
        ));
        for (x, y) in [(18, 48), (19, 48), (18, 49), (19, 49)] {
            let t = w.tile(x, y).unwrap();
            assert!(t.active() && t.kind == 21, "ceiling chest cell ({x},{y})");
        }
    }

    /// c3298: `HouseBuilder.PlaceChests`'s `flag`/`UsesContainers2` pair
    /// (`HouseBuilder.cs:678-680, 709-711, 744-746`): 467 only below the
    /// surface for the `UsesContainers2` families.
    #[test]
    fn the_house_chest_kind_uses_containers_two_below_the_surface() {
        assert_eq!(house_chest_kind_style(300, 130.0, 10, true), (467, 10));
        assert_eq!(house_chest_kind_style(100, 130.0, 10, true), (21, 0));
        assert_eq!(house_chest_kind_style(300, 130.0, 1, false), (21, 1));
        assert_eq!(house_chest_kind_style(100, 130.0, 1, false), (21, 0));
        // Desert (`DesertHouseBuilder.cs:25`) starts `UsesContainers2 = true`;
        // Granite/Ice/Wood never set it.
        let classic = World::new("mb".into(), 600, 600);
        let desert = house_builder_materials(&classic, HouseType::Desert, &mut Rng(11));
        assert_eq!(
            (
                desert.tile_type,
                desert.wall_type,
                desert.chest_style,
                desert.uses_containers2
            ),
            (396, 187, 10, true)
        );
        let wood = house_builder_materials(&classic, HouseType::Wood, &mut Rng(11));
        assert_eq!(
            (
                wood.tile_type,
                wood.wall_type,
                wood.chest_style,
                wood.uses_containers2
            ),
            (30, 27, 1, false)
        );
        // Jungle + notTheBees + tenth: seed 1 rolls NextFloat 0.2487 <= 0.4
        // and Next(3) = 0 → tile 562 (`UsesContainers2 = true`,
        // `HouseBuilder.cs:278`); seed 3 rolls Next(3) = 2 → 229
        // (`UsesContainers2 = false`, `:310`).
        let mut bees = World::new("mb".into(), 600, 600);
        bees.seeds
            .insert(crate::seeds::SeedFlags::NOT_THE_BEES);
        bees.seeds
            .insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let m1 = house_builder_materials(&bees, HouseType::Jungle, &mut Rng(1));
        assert_eq!(
            (m1.tile_type, m1.wall_type, m1.chest_style, m1.uses_containers2),
            (562, 312, 11, true)
        );
        let m3 = house_builder_materials(&bees, HouseType::Jungle, &mut Rng(3));
        assert_eq!(
            (m3.tile_type, m3.wall_type, m3.chest_style, m3.uses_containers2),
            (229, 86, 29, false)
        );
    }

    /// c3296 + c3300: `HouseUtils.CreateRooms_BigAbandonedHouses`'s `+3` Y
    /// loop copies `list[j]` into a local `Rectangle` (a value type) so the
    /// list elements are never shifted (`HouseUtils.cs:78-82`), and
    /// `HouseBuilder`'s ctor sorts the rooms by `Top`
    /// (`HouseBuilder.cs:73-74`). The chained big-house room's Y is therefore
    /// exactly `(previous.Y + 1) - height` with no `+3` bias.
    #[test]
    fn the_big_house_rooms_are_not_shifted_and_sort_by_top() {
        // The constructor sort: ascending `Top` (Y).
        let mut rooms = vec![(0, 90, 10, 8), (0, 40, 10, 8), (0, 70, 10, 8)];
        sort_rooms_by_top(&mut rooms);
        assert_eq!(
            rooms.iter().map(|r| r.1).collect::<Vec<_>>(),
            vec![40, 70, 90],
            "sorted top-to-bottom"
        );

        // A flat solid band at y = 300: `FindRoom` anchors the ground room at
        // (385, 292, 15, 8), so the first `FindRoom_BigAbandonedHouses`
        // origin is (392, 293) in open air and every chained room sits
        // `height` above its origin.
        let mut w = World::new("big".into(), 800, 800);
        for x in 0..800 {
            let i = w.index(x, 300);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut rng = Rng(5);
        let mut mirror = Rng(5);
        let count = (7 - mirror.next_max(4)).max(0);
        let big = create_rooms_big(&w, (400, 300), &mut rng);
        assert_eq!(big.len() as i32, count, "the Next(4) room count");
        assert!(!big.is_empty());
        let mut last_y = 292;
        for room in &big {
            let _side = mirror.next_max(2);
            let _w = mirror.range(15, 31);
            let h = mirror.range(8, 13);
            assert_eq!(
                room.1,
                last_y + 1 - h,
                "the C# struct copy leaves no +3 Y shift"
            );
            last_y = room.1;
        }
        assert_eq!(rng.0, mirror.0, "the big-house draw stream");
    }

    /// A room rectangle for the AgeRoom probes: `15x8` filled with one active
    /// tile kind.
    fn age_probe_room(house: HouseType, tile_type: u16, wall_type: u16) -> bool {
        let mut hit = false;
        for seed in 1..=200u64 {
            let mut w = World::new("ag".into(), 80, 80);
            for x in 20..35 {
                for y in 20..28 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = tile_type;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            let mut rng = Rng(seed);
            age_room_for(&mut w, (20, 20, 15, 8), house, tile_type, wall_type, &mut rng);
            let changed = (20..35).any(|x| {
                (20..28).any(|y| {
                    let t = w.tile(x, y).unwrap();
                    t.active() && t.kind != tile_type
                })
            });
            if changed {
                hit = true;
                break;
            }
        }
        hit
    }

    /// c3303: `HouseBuilder.Place`'s `AgeRoom(room)` dispatch runs the
    /// per-family `*HouseBuilder.AgeRoom` override, not Wood's chain, for the
    /// six non-Wood families (`IceHouseBuilder.cs:27-33` 321→161/147,
    /// `DesertHouseBuilder.cs:29-35` 396→397, `JungleHouseBuilder.cs:27-33`
    /// 158→60/59, `GraniteHouseBuilder.cs:26-32` 369→368,
    /// `MarbleHouseBuilder.cs:26-32` 357→367, `MushroomHouseBuilder.cs:25-31`
    /// 190→70).
    #[test]
    fn the_house_age_room_dispatches_by_family() {
        assert!(age_probe_room(HouseType::Ice, 321, 149), "Ice 321 -> 161/147");
        assert!(age_probe_room(HouseType::Desert, 396, 187), "Desert 396 -> 397");
        assert!(age_probe_room(HouseType::Jungle, 158, 42), "Jungle 158 -> 60/59");
        assert!(age_probe_room(HouseType::Granite, 369, 181), "Granite 369 -> 368");
        assert!(age_probe_room(HouseType::Marble, 357, 179), "Marble 357 -> 367");
        assert!(age_probe_room(HouseType::Mushroom, 190, 74), "Mushroom 190 -> 70");
        // Wood keeps its own chain: the 5 % `Dither(0.95)` clear leaves at
        // least one inactive cell of the 120-cell room.
        let mut wood_changed = false;
        for seed in 1..=50u64 {
            let mut w = World::new("ag".into(), 80, 80);
            for x in 20..35 {
                for y in 20..28 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 30;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            let mut rng = Rng(seed);
            age_room_for(&mut w, (20, 20, 15, 8), HouseType::Wood, 30, 27, &mut rng);
            if (20..35).any(|x| (20..28).any(|y| !w.tile(x, y).unwrap().active())) {
                wood_changed = true;
                break;
            }
        }
        assert!(wood_changed, "Wood keeps its clear sweep");
    }

    /// c3302: the Place chain's helper (`PlaceStairs`, `HouseBuilder.cs:506-521`)
    /// writes the sloped platform diagonal between two sorted rooms, and the
    /// Wood tenth-anniversary rainbow repaint (`HouseBuilder.cs:114-124`).
    #[test]
    fn the_house_place_chain_builds_stairs_and_rainbow_paint() {
        // Top room (20,20,15,8), bottom room (20,40,15,8): the stair runs
        // (21,41)..(26,46) with slope 1 (CreateStairsList's right-shift arm).
        let mut w = World::new("st".into(), 80, 80);
        let rooms = vec![(20, 20, 15, 8), (20, 40, 15, 8)];
        place_stairs(&mut w, &rooms, 0, 27, &mut Rng(1));
        let t = w.tile(21, 41).expect("stair head");
        assert!(t.active() && t.kind == 19, "platform stair head");
        assert_eq!(t.slope(), 1, "slope 1 for dir == 1");
        let t2 = w.tile(26, 46).expect("stair tail");
        assert!(t2.active() && t2.kind == 19 && t2.slope() == 1);

        // `RainbowifyOnTenthAnniversaryWorlds`: an active tile and a non-zero
        // wall get `GetRainbowPaintIDForPosition` = 13 + (x%44 + y%44)%11.
        let mut rw = World::new("rb".into(), 80, 80);
        rw.seeds
            .insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        for x in 20..35 {
            for y in 20..28 {
                let i = rw.index(x, y);
                rw.tiles[i].kind = 30;
                rw.tiles[i].flags |= FLAG_ACTIVE;
                rw.tiles[i].wall = 27;
            }
        }
        let mut rng = Rng(3);
        rainbowify_on_tenth(&mut rw, &[(20, 20, 15, 8)], 30, &mut rng);
        let (x, y) = (26, 23);
        let expected = (13 + ((x % 44) + (y % 44)) % 11) as u8;
        let t = rw.tile(x, y).unwrap();
        assert_eq!(t.paint(), expected, "tile paint 13 + (x%44+y%44)%11");
        assert_eq!(
            rw.wall_paint(x, y),
            expected,
            "wall paint 13 + (x%44+y%44)%11"
        );
    }

    /// c3307: `SpikePitBiome.Place`'s `structures.CanPlace(bounds, 2)` /
    /// `AddProtectedStructure(bounds, 2)` (`SpikePitBiome.cs:46, 54`): a
    /// protected rect overlapping the inflated bounds rejects before any
    /// write, and a successful pit registers its inflated bounds.
    #[test]
    fn the_spike_pit_honours_and_registers_the_protected_rect() {
        fn spike_world() -> World {
            let mut w = World::new("sp".into(), 400, 400);
            // The stone block the pit is carved into (kind 1 passes
            // `GeneralPlacementTiles`) plus the 8×1 gate row at y = 100.
            for x in 180..221 {
                for y in 100..=140 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 1;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            w
        }
        let ox = 200;
        let mut w = spike_world();
        let mut protected = Vec::new();
        let mut rng = Rng(5);
        assert!(
            place_spike_pit(&mut w, ox, 50, 0.0, &mut rng, false, &mut protected),
            "the stone block passes the gates"
        );
        assert_eq!(protected.len(), 1, "AddProtectedStructure(bounds, 2)");
        let (rx, ry, rw, rh) = protected[0];
        assert!(rw > 0 && rh > 0, "registered rect is non-empty");
        // The inner shape (`shapeData3`) was `ClearTile`d inside the block.
        assert!(
            (ry..ry + rh)
                .any(|y| (rx..rx + rw).any(|x| !w.tile(x, y).is_some_and(|t| t.active()))),
            "the pit carved into the block"
        );
        // The same origin with a protected rect covering the pit bounds is
        // rejected by `CanPlace` and registers nothing.
        let mut w2 = spike_world();
        let mut protected2 = vec![(rx, ry, rw, rh)];
        let mut rng2 = Rng(5);
        assert!(
            !place_spike_pit(&mut w2, ox, 50, 0.0, &mut rng2, false, &mut protected2),
            "protected overlap rejects"
        );
        assert_eq!(protected2.len(), 1, "a rejected pit pushes nothing");
    }

    /// c3308: `EnchantedSwordBiome.Place`'s two `structures.CanPlace` calls
    /// (`EnchantedSwordBiome.cs:76, 81`) reject rectangles intersecting the
    /// protected list; padding 2 inflates the rectangle before the intersection
    /// and the tile scan (`StructureMap.cs:24-56`), while the bounds gate uses
    /// the original area.
    #[test]
    fn the_sword_shrine_can_place_honours_protected() {
        let w = World::new("sw".into(), 100, 100);
        assert!(can_place_shrine(&w, 30, 30, 20, 20, 0, &[]));
        let hit = [(40, 40, 5, 5)];
        assert!(
            !can_place_shrine(&w, 30, 30, 20, 20, 0, &hit),
            "padding 0 rect intersects the protected rect"
        );
        // A protected rect outside rect2's area but inside its padding-2
        // inflation (28..52 x 28..52 for (30,30,20,20) padding 2).
        let near = [(28, 28, 1, 1)];
        assert!(can_place_shrine(&w, 30, 30, 20, 20, 0, &near));
        assert!(
            !can_place_shrine(&w, 30, 30, 20, 20, 2, &near),
            "the padded rectangle intersects the protected rect"
        );
        // World-bounds gate on the ORIGINAL area (`StructureMap.cs:28`).
        assert!(!can_place_shrine(&w, 95, 30, 10, 10, 0, &[]));
        // c3312: the gate runs BEFORE the padding inflation
        // (`StructureMap.cs:28-32`). (92,30,6,10) fits (98 <= 99), while its
        // padding-2 inflation (90,28,10,14) would reach x=100 and trip the
        // old inflated-rect check; the scan stays in-world (90..100).
        assert!(
            can_place_shrine(&w, 92, 30, 6, 10, 2, &[]),
            "bounds check uses the raw area, not the padded rect"
        );
    }

    /// c3313: `HoneyPatchBiome.Place` calls `structures.CanPlace(new Rectangle(
    /// result.X - 8, result.Y - 8, 16, 16))` (`HoneyPatchBiome.cs:33`) — the
    /// `StructureMap.CanPlace(area)` active-tile scan against
    /// `GeneralPlacementTiles` (a chest 21 in the 16×16 box rejects) and the
    /// protected-rect intersection.
    #[test]
    fn the_honey_patch_box_scans_general_placement_tiles() {
        fn honey_world() -> World {
            let mut w = World::new("hp5".into(), 400, 600);
            for x in 0..400 {
                for y in 0..600 {
                    let i = w.index(x, y);
                    w.tiles[i] = Tile {
                        kind: 59,
                        ..Default::default()
                    };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            for x in 90..110 {
                for y in 90..110 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 60;
                }
            }
            // The origin must be cave air (`HoneyPatchBiome.cs:11-13`).
            let i = w.index(100, 100);
            w.tiles[i] = Tile::default();
            w
        }
        // A chest (21) inside the 16×16 box (92..108) but outside the 8-disc
        // fails the GeneralPlacementTiles scan.
        let mut w = honey_world();
        let c = w.index(107, 107);
        w.tiles[c] = Tile {
            kind: 21,
            ..Default::default()
        };
        w.tiles[c].flags |= FLAG_ACTIVE;
        let mut protected = Vec::new();
        let mut rng = Rng::from_seed(7);
        assert!(
            !place_honey_patch(&mut w, 100, 100, &mut protected, &mut rng),
            "a chest in the 16x16 box rejects"
        );
        assert!(protected.is_empty());
        // A protected rect overlapping the box rejects too.
        let mut w2 = honey_world();
        let mut protected2 = vec![(95, 95, 4, 4)];
        let mut rng2 = Rng::from_seed(7);
        assert!(
            !place_honey_patch(&mut w2, 100, 100, &mut protected2, &mut rng2),
            "a protected rect in the box rejects"
        );
        assert_eq!(protected2.len(), 1, "nothing pushed on rejection");
        // The clean world still places and registers.
        let mut w3 = honey_world();
        let mut protected3 = Vec::new();
        let mut rng3 = Rng::from_seed(7);
        assert!(place_honey_patch(&mut w3, 100, 100, &mut protected3, &mut rng3));
        assert_eq!(protected3.len(), 1);
    }

    /// c3293: `HouseBuilder.PlaceEmptyRooms`'s interior chain (`HouseBuilder.cs:417`)
    /// is `Actions.ClearTile` → `Tile.ClearTile` (`Tile.cs:123-128`: slope and
    /// half-brick cleared, active/inActive off) followed by
    /// `Actions.PlaceWall(WallType)` (`Actions.cs:524-549`): the stale kind,
    /// frames, paint, wall frames and liquid survive (not a whole-tile reset).
    #[test]
    fn the_house_clear_keeps_the_tile_clear_tile_survivors() {
        let mut w = World::new("ch".into(), 40, 40);
        let i = w.index(20, 20);
        let t = &mut w.tiles[i];
        t.kind = 53;
        t.wall = 2;
        t.frame_x = 18;
        t.frame_y = 36;
        t.set_paint(5);
        t.set_slope(3);
        t.set_wall_frame(4, 2);
        t.liquid = 128;
        t.set_liquid_kind(crate::tile::LiquidKind::Lava);
        t.flags |= FLAG_ACTIVE
            | crate::tile::FLAG_INACTIVE
            | crate::tile::FLAG_HALF_BRICK
            | crate::tile::FLAG_ACTUATOR;
        // A06-0016: `Actions.PlaceWall(27)` also runs `SquareWallFrame(x, y)`
        // (`Actions.cs:538-545`, `Framing.cs:390`), so the stale wall frame is
        // re-rolled on the pass stream right here.
        let mut rng = Rng(0x27);
        clear(&mut w, 20, 20, 27, &mut rng);
        let t = &w.tiles[i];
        assert_eq!(t.wall, 27, "PlaceWall writes the interior wall");
        assert_eq!(t.kind, 53, "the stale kind survives ClearTile");
        assert_eq!((t.frame_x, t.frame_y), (18, 36), "the frames survive");
        assert_eq!(t.paint(), 5, "the block paint survives");
        assert_eq!(t.slope(), 0, "ClearSlope zeroes the slope");
        assert!(!t.half_brick(), "ClearSlope clears the half-brick");
        assert!(!t.active() && !t.inactive(), "ClearTile clears active/inActive");
        assert!(t.actuator(), "the actuator bit survives");
        assert_eq!(t.liquid, 128, "the liquid survives ClearTile");
        assert_eq!(
            t.liquid_kind(),
            crate::tile::LiquidKind::Lava,
            "the liquid kind survives"
        );
        let mut expected = Rng(0x27);
        let rolled = expected.range(0, 3);
        assert_eq!(rng.0, expected.0, "one centre reset roll on the pass stream");
        assert_eq!(
            w.wall_frame_number(i) as i32, rolled,
            "the wall variant is the pass-stream reset roll"
        );
    }

    /// c3294: `put()` mirrors `Actions.SetTileKeepWall` (`Actions.cs:287-307`):
    /// `Tile.Clear(~(Wiring | Actuator))` (`Tile.cs:744-790`) clears the
    /// half-brick, the Glow coating (`fullbrightBlock`), the block paint, the
    /// liquid kind and the wall frames, restoring wall + frames only when the
    /// saved wall is non-zero; the actuator/inActive bits survive.
    #[test]
    fn the_house_put_clears_half_brick_fullbright_and_zero_wall_frames() {
        let mut w = World::new("ch".into(), 40, 40);
        // A stale wall-0 cell carrying every bit Clear resets.
        let i = w.index(20, 20);
        let t = &mut w.tiles[i];
        t.kind = 53;
        t.frame_x = 18;
        t.frame_y = 36;
        t.set_paint(5);
        t.set_slope(2);
        t.set_wall_frame(4, 2);
        t.liquid = 100;
        t.set_liquid_kind(crate::tile::LiquidKind::Lava);
        t.flags |= FLAG_ACTIVE
            | crate::tile::FLAG_HALF_BRICK
            | crate::tile::FLAG_FULLBRIGHT
            | crate::tile::FLAG_ACTUATOR
            | crate::tile::FLAG_INACTIVE;
        put(&mut w, 20, 20, 30);
        let t = &w.tiles[i];
        assert!(t.active() && t.kind == 30, "SetTileKeepWall writes the kind active");
        assert!(!t.half_brick(), "Clear(Slope) clears the half-brick");
        assert_eq!(t.slope(), 0);
        assert_eq!(t.paint(), 0, "Clear(TilePaint) clears the block paint");
        assert!(
            !t.fullbright_block(),
            "Clear(TilePaint) clears the Glow coating"
        );
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "Clear(Tile) zeroes the frames");
        assert_eq!(t.liquid, 0);
        assert_eq!(
            t.liquid_kind(),
            crate::tile::LiquidKind::Water,
            "Clear(Liquid) clears the liquid kind"
        );
        assert_eq!(t.wall, 0);
        assert_eq!(t.wall_frame, 0, "Clear(Wall) zeroes the frames when wall == 0");
        assert!(t.actuator(), "Clear excludes Actuator (actuator)");
        assert!(t.inactive(), "Clear excludes Actuator (inActive)");

        // A saved non-zero wall: the wall and its frames are restored.
        let j = w.index(21, 20);
        let t = &mut w.tiles[j];
        t.wall = 27;
        t.set_wall_frame(4, 2);
        t.flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        put(&mut w, 21, 20, 30);
        let t = &w.tiles[j];
        assert_eq!(t.wall, 27, "the wall survives");
        assert_eq!(t.wall_frame, 4 | (2 << 4), "the wall frames are restored");
        assert!(!t.half_brick() && !t.fullbright_block());
    }

    /// c3295: `GetRoomSolidPrecentage` counts `Modifiers.IsSolid`
    /// (`HouseUtils.cs:216`) = `active && WorldGen.SolidOrSlopedTile`
    /// (`Modifiers.cs:551-561`, `WorldGen.cs:70745-70770`): a solid-top kind
    /// (19) and an actuated-inactive tile are NOT solid; a sloped solid tile
    /// IS.
    #[test]
    fn the_room_solid_percentage_uses_solid_or_sloped() {
        let mut w = World::new("rs".into(), 60, 60);
        let room = (20, 20, 10, 10); // 100 cells
        for x in 20..25 {
            for y in 20..22 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // Platform 19: tileSolid AND tileSolidTop -> not SolidOrSlopedTile.
        let i = w.index(26, 20);
        w.tiles[i].kind = 19;
        w.tiles[i].flags |= FLAG_ACTIVE;
        // Actuated-inactive stone: not SolidOrSlopedTile.
        let i = w.index(27, 20);
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= FLAG_ACTIVE | crate::tile::FLAG_INACTIVE;
        // A sloped solid stone IS solid (`SolidOrSlopedTile` ignores slope).
        let i = w.index(28, 20);
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].set_slope(1);
        assert_eq!(room_solid_percentage(&w, room), 11.0 / 100.0);
    }

    /// c3297: `HouseUtils.AreRoomsValid` (`HouseUtils.cs:272-282`) checks
    /// `BeelistedTiles` (no 225) when `WorldGen.notTheBees` is set and
    /// `BlacklistedTiles` (225 vetoes) otherwise.
    #[test]
    fn the_house_can_place_uses_beelisted_tiles_under_not_the_bees() {
        let mut w = World::new("hb".into(), 80, 80);
        let i = w.index(40, 40);
        w.tiles[i].kind = 225;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let room = (30, 30, 15, 8);
        assert!(
            !house_room_can_place(&w, room, &[]),
            "225 vetoes in a classic world"
        );
        w.seeds.insert(crate::seeds::SeedFlags::NOT_THE_BEES);
        assert!(
            house_room_can_place(&w, room, &[]),
            "BeelistedTiles allows the hive 225"
        );
        // A shared blacklisted entry still vetoes under notTheBees.
        let j = w.index(41, 40);
        w.tiles[j].kind = 21;
        w.tiles[j].flags |= FLAG_ACTIVE;
        assert!(!house_room_can_place(&w, room, &[]), "21 stays blacklisted");
    }

    /// c3299: `CaveHouseBiome.cs:49` tests `TileID.Sets.BasicChest[type]`
    /// unconditionally — an INACTIVE chest-typed cell (hammered / actuated)
    /// vetoes the 25-tile exclusion in C# (the old port required `active()`).
    #[test]
    fn the_cave_house_site_exclusion_vetoes_inactive_chest_types() {
        let mut w = World::new("cs".into(), 200, 200);
        assert!(cave_house_site_clear(&w, 100, 100));
        let i = w.index(120, 80); // inside the ±25 box, inactive
        w.tiles[i].kind = 21;
        assert!(
            !cave_house_site_clear(&w, 100, 100),
            "inactive chest type 21 vetoes"
        );
        w.tiles[i].kind = 467;
        assert!(
            !cave_house_site_clear(&w, 100, 100),
            "inactive chest type 467 vetoes"
        );
        w.tiles[i].kind = 0;
        assert!(cave_house_site_clear(&w, 100, 100), "type 0 passes");
        // Outside the ±25 box the same type does not veto.
        let j = w.index(126, 100);
        w.tiles[j].kind = 21;
        assert!(cave_house_site_clear(&w, 100, 100));
    }

    /// c3304: the `HouseBuilder.PlaceChests` fallback (`HouseBuilder.cs:740-751`)
    /// calls `WorldGen.AddBuriedChest` directly: the unbounded `SolidTile` scan
    /// (`WorldGen.cs:36305`), the per-row shimmer/231/5×5-boulder vetoes
    /// (`:36322-36329`, `:36365-36375`) and `PlaceChest(i - 1, num7 - 1)`
    /// (`:36622`).
    #[test]
    fn the_house_fallback_chest_routes_through_add_buried_chest() {
        fn make_world() -> World {
            // 700 tall: the floor at 300 sits above `height - 205` (the hell
            // arm boundary) and 260 rows below the origin `cy = 40`.
            let mut w = World::new("fc".into(), 400, 700);
            for x in 195..=205 {
                let i = w.index(x, 300);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            w.world_surface = 50.0;
            w.rock_layer = 200.0;
            w
        }
        let flags = super::super::buried_chest::ChestSeedFlags::default();
        let mut gv = cave_gv();
        // A floor 260 rows below the origin: beyond the old `Down(200)` cap.
        let mut w = make_world();
        let mut rng = Rng(5);
        assert!(fallback_buried_chest(
            &mut w, &mut gv, flags, 200, 40, 21, 1, None, &mut rng
        ));
        // C# `PlaceChest(i - 1, num7 - 1)` = bottom row 299 -> top-left 298.
        for (x, y, fx, fy) in [
            (199, 298, 36, 0),
            (200, 298, 54, 0),
            (199, 299, 36, 18),
            (200, 299, 54, 18),
        ] {
            let t = w.tile(x, y).expect("chest cell");
            assert!(t.active() && t.kind == 21, "chest cell ({x},{y})");
            assert_eq!((t.frame_x, t.frame_y), (fx, fy), "style-1 frame");
        }

        // `WorldGen.cs:36326-36329`: an active tile 231 on the scan row aborts.
        let mut w231 = make_world();
        let i = w231.index(200, 100);
        w231.tiles[i].kind = 231;
        w231.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = Rng(5);
        assert!(!fallback_buried_chest(
            &mut w231, &mut gv, flags, 200, 40, 21, 1, None, &mut rng
        ));
        assert!(
            !w231.tiles.iter().any(|t| t.active() && t.kind == 21),
            "the 231 row veto aborts before placement"
        );

        // `WorldGen.cs:36322-36325`: anyShimmer on the scan row aborts.
        let mut wsh = make_world();
        let i = wsh.index(200, 100);
        wsh.tiles[i].liquid = 128;
        wsh.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Shimmer);
        let mut rng = Rng(5);
        assert!(!fallback_buried_chest(
            &mut wsh, &mut gv, flags, 200, 40, 21, 1, None, &mut rng
        ));
        assert!(!wsh.tiles.iter().any(|t| t.active() && t.kind == 21));

        // `WorldGen.cs:36365-36375`: a boulder in the 5×5 box around a scan row.
        let mut wb = make_world();
        let i = wb.index(201, 100);
        wb.tiles[i].kind = 138;
        wb.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = Rng(5);
        assert!(!fallback_buried_chest(
            &mut wb, &mut gv, flags, 200, 40, 21, 1, None, &mut rng
        ));
        assert!(!wb.tiles.iter().any(|t| t.active() && t.kind == 21));
    }

    // --- C0151: baseline pre-laid walls read as wall 0 -----------------------

    #[test]
    fn a5_c0151_spike_count_tiles_reads_baseline_walls_as_zero() {
        // C0151 / `WorldGen.cs:9539-9543`: `countTiles(jungle: false)` bails on
        // `wall != 0`. The port's `fill_terrain` pre-lays dirt/stone walls
        // (1/2/187/216) under every solid row and carved air keeps them, so
        // those baseline walls must read as wall 0; a real wall still bails.
        let mut w = World::new("sp".into(), 60, 60);
        for x in 0..60 {
            for y in 0..60 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
                w.tiles[i].wall = [1u16, 2, 187, 216][((x + y) & 3) as usize];
            }
        }
        for x in 10..50 {
            for y in 10..50 {
                let i = w.index(x, y);
                let wall = w.tiles[i].wall;
                w.tiles[i] = Tile::default();
                // Carved air keeps its pre-laid baseline wall (`fill_terrain`).
                w.tiles[i].wall = wall;
            }
        }
        let c = w.index(30, 30);
        w.tiles[c].kind = 70;
        w.tiles[c].flags |= FLAG_ACTIVE;
        assert_eq!(
            spike_count_tiles(&w, 11, 11, false),
            (1599, 4),
            "baseline walls 1/2/187/216 read as wall 0"
        );
        // A real wall bails the non-jungle count to maxTileCount.
        let i = w.index(20, 20);
        w.tiles[i].wall = 3;
        assert_eq!(spike_count_tiles(&w, 11, 11, false).0, 3500);
    }

    #[test]
    fn a5_c0151_campsite_writes_over_baseline_walls_not_real_ones() {
        // C0151 / `CampsiteBiome.cs:69`: `OnlyWalls(0)` → `PlaceWall(type)`.
        // `clear_tile_keep` keeps the wall, so in the port the pre-laid
        // baseline wall (1/2/187/216) must read as wall 0 and be overwritten
        // by the campsite wall family 196..=199; a real wall survives.
        let build = |wall: u16| {
            let mut w = World::new("cp".into(), 400, 400);
            for x in 0..400 {
                for y in 100..400 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 1;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                    w.tiles[i].wall = wall;
                }
            }
            w.world_surface = 50.0;
            w.rock_layer = 100.0;
            w
        };
        for baseline in [1u16, 2, 187, 216] {
            let mut w = build(baseline);
            let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
            assert!(place_campsite(&mut w, 200, 120, &mut protected, &mut Rng(5)));
            assert!(
                w.tiles.iter().any(|t| (196..=199).contains(&t.wall)),
                "baseline wall {baseline} reads as 0 and gets the campsite wall family"
            );
        }
        let mut real = build(15);
        let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
        assert!(place_campsite(&mut real, 200, 120, &mut protected, &mut Rng(5)));
        assert!(
            !real.tiles.iter().any(|t| (196..=199).contains(&t.wall)),
            "a real wall (mud 15) blocks OnlyWalls(0) and survives"
        );
        assert!(real.tiles.iter().any(|t| t.wall == 15));
    }

    #[test]
    fn a5_c0151_dead_mans_good_spot_counts_baseline_wall_pockets() {
        // C0151 / `DeadMansChestBiome.cs:478`: `countTiles(jungle: false,
        // lavaOk: true) < 40` vetoes. The port's baseline walls (1/2/187/216)
        // must read as wall 0: a tiny 8-cell pocket with baseline walls counts
        // 8 and is rejected (the old strict reading bailed to 3500 and passed).
        let mut w = dead_mans_world();
        for x in 435..=464 {
            for y in 496..=515 {
                let keep = (450..=451).contains(&x) && (500..=503).contains(&y);
                let i = w.index(x, y);
                if !keep {
                    w.tiles[i] = Tile::default();
                    w.tiles[i].kind = 1;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
                w.tiles[i].wall = [1u16, 2, 187, 216][((x + y) & 3) as usize];
            }
        }
        assert!(
            !dead_mans_good_spot(&w, 450, 500),
            "8 open cells < 40 under baseline walls 1/2/187/216"
        );
        // A real wall at the start cell still bails countTiles to 3500 (>= 40),
        // matching the C# `wall != 0` arm.
        let i = w.index(450, 500);
        w.tiles[i].wall = 3;
        assert!(dead_mans_good_spot(&w, 450, 500));

        // The full 30x20 cavern with baseline walls counts its open cells and
        // passes the >= 40 gate.
        let mut full = dead_mans_world();
        for t in full.tiles.iter_mut() {
            t.wall = if t.active() { 1 } else { 2 };
        }
        assert!(dead_mans_good_spot(&full, 450, 500));
    }
}
