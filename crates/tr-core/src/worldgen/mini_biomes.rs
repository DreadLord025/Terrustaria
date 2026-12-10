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
//! - `UndergroundHousesAndBuriedChests` (`WorldGen.cs:16971-17129`): the
//!   four `WorldGenRange` counts (`CaveHouseCount` 35-40 ×WorldArea,
//!   `UnderworldChestCount` 10-15 ×WorldWidth, `CaveChestCount` 35-40
//!   ×WorldArea, `AdditionalDesertHouseCount` 2 ×WorldArea), the
//!   cave-chest / underworld-chest / cave-house / desert-house loops, and
//!   the `num5 = 10000` retry budget (`mini_biomes.rs::pass_cave_houses`)
//! - `CaveHouseBiome.Place` (`:34-63`): the `InWorld`/25-tile chest
//!   exclusion, the `HouseUtils.CreateBuilder` room — the port carves the
//!   wood-framed room with the platform, the chest and the torches in the
//!   underground dirt/stone band (the C#'s `HouseBuilder` variant walls =
//!   the shape-level approximation)
//! - `CampsiteBiome.Place` (`:9-55`): the disc `Next(6, 10)` radius, the
//!   solid-count gate, the tile 196 + `Next(4)` (the tent) replacing the
//!   sand family {53, 396, 397, 404}
//! - `SpikePitBiome.Place` (`:10-57`): the stone (1) pit — the 4+4+4
//!   shrinking circles offset down, the blob blotches; the port drops the
//!   spike tile placement (the jungle spikes = the follow-up)
//! - `EnchantedSwordBiome.Place` (`:19-113`): the 0/1 tile-scan gate (the
//!   1250 air/dirt cells in the 50×50 box), the 55-tile depth gate, the
//!   no-sand check, the 1-wide shaft down to the shrine chamber; the port
//!   places the shaft + the chamber with the sword item tile 197 (the C#'s
//!   sword sprite tile — the breakable item drop = the follow-up)
//! - `MahoganyTreeBiome.Place` (`:11-92`, S1-K-2 wave A): the faithful
//!   port — the floor/ceiling finds, the mud-dominance scanner gate, the
//!   sine-swayed trunk, the `ShapeBranch`/`ShapeRoot` walks, the blotched
//!   leaf canopies and the style-10 jungle chest; the pass block is
//!   `WorldGen.cs:21105-21123` (the `LivingTreeCount` config roll)
//! - `MiningExplosivesBiome.Place` (`:10-83`, S1-K-2 wave B): the faithful
//!   port — the solid/spider-wall vetoes, the `SelectRandom` tier-ore pick,
//!   the direction double + side/down finds, the `ShapeRunner(10, 20)`
//!   blotched scan with the half-solid gate, the 30×20 `CanPlace` box, the
//!   ore fill + the `Circle(5)` hollow, the 141 explosives / 411 detonator
//!   pair and the `WireLine` red run; the pass block is
//!   `WorldGen.cs:21061-21101` (the `ExplosiveTrapCount` config roll)
//! - `ThinIceBiome.Place` (`:9-34`, S1-K-2 wave C): the faithful port —
//!   the 50×50 tile-scan gate (snow 147 must outnumber mud 59 and
//!   dirt+stone {0,1} — active cells only — hive 225 vetoes), the
//!   shrinking blotched 162
//!   (`BreakableIce`) circles stepping down, the liquid-pocket clear;
//!   the pass block is `WorldGen.cs:20941-20973` (the `ThinIcePatchCount`
//!   config roll, the 1000-failure give-up). The snow-dominance gate is
//!   dead in the port's compact terrain (the snow band is one 147 row +
//!   the 161 ice shell — ANALYSIS), so the pass places nothing on a
//!   generated world until the faithful `Generate Ice Biome` pass lands.
//!
//! Deviations (ANALYSIS "Micro-biomes (M1.4-WGEN-8)"): the C#'s
//! `HouseBuilder` room variants (the granite/marble/mushroom/ice/jungle
//! chest chances) are the shape-level approximation; the spike tiles and
//! the sword item drop are the follow-ups; the structure-map exclusions
//! are the per-pass neighbour scans.

use super::structures::place_chest;
use crate::tile::{FLAG_ACTIVE, Tile};
use crate::world::World;
use std::collections::BTreeSet;

/// `WorldGen.SolidTile` (`WorldGen.cs:70111-70131`) — the same fold the
/// `evil` pass's copy carries (out-of-bounds reads as solid, no
/// `tileSolidTop`, no half-brick, no slope).
pub(crate) fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

fn active_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

fn clear(world: &mut World, x: i32, y: i32, wall: u16) {
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return;
    }
    let i = world.index(x, y);
    world.tiles[i] = Tile::default();
    world.tiles[i].wall = wall;
}

fn put(world: &mut World, x: i32, y: i32, kind: u16) {
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.kind = kind;
    t.flags |= FLAG_ACTIVE;
    t.liquid = 0;
    t.set_slope(0);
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

/// `Modifiers.Blotches` (`Modifiers.cs:87-124`): two `NextDouble` per cell,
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
/// (`WorldGen.cs:431-447`): `biggerAbandonedHouses` makes every cave house a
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
/// The port models neither `biggerAbandonedHouses`'s sibling `errorWorld` (its
/// own M5-SEED-2 seed) nor the 1-in-3 fallback (an extra draw would shift the
/// classic stream), so the gate is the micro flag alone. Downstream the C#
/// takes the bigger path in `HouseUtils.CreateRooms` (`:88-91` → the
/// `CreateRooms_BigAbandonedHouses` chain, `:47-84`) plus the deeper origin
/// clamp in the pass body (`WorldGen.cs:17070-17081`).
fn bigger_abandoned_houses(world: &World) -> bool {
    world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::BIGGER_ABANDONED_HOUSES)
}

/// `CaveHouseBiome.Place` (`CaveHouseBiome.cs:34-63`) — the per-origin half
/// of the underground houses: the `InWorld`/25-tile gates and the wood frame.
/// [`pass_cave_houses`] owns the pass head (the four config counts, the y
/// bands and the retry budgets). Returns the C# bool.
///
/// The chest-chance variants (the ice/jungle/granite/marble/mushroom/desert)
/// resolve to the plain gold chest (the port's chests hold no inventories yet).
///
/// M5-SEED-2 bigger houses (`WorldGen.cs:17070-17081`, `HouseUtils.cs:88-91`,
/// `:47-84`, `HouseBuilder.cs:637`): under `GenerateBiggerAbandonedHouses`
/// the pass always sizes up.
/// * `WorldGen.cs:17070-17081`: the origin's depth is clamped at least
///   `GetMaxPossibleRoomsInABigAbandonedHouse() * 10` = 70 tiles below the
///   band floor — the chained rooms need the headroom.
/// * `HouseUtils.cs:60-84` (`FindRoom_BigAbandonedHouses`): each room is a
///   `Next(15, 31)` wide × `Next(8, 13)` tall box, against `FindRoom`'s
///   `Clamp(…, 15, 30)` × `Clamp(…, 8, 12)`, and up to
///   `GetRandomizedRoomCountInABigAbandonedHouse()` = `7 - Next(4)` rooms
///   chain vertically against the vanilla one-plus-two-gated shape.
/// * `HouseBuilder.cs:637`: the vertical exits find solid ground over the full
///   50-tile drop (vanilla's `num7 < 50` short-circuit is disabled), so a
///   bigger house's rooms connect through the deeper stone.
///
/// The port carves one room per site, so the wider/deeper bounds map onto the
/// `hw`/`hh` rolls and the depth clamp onto the y band; a classic world takes
/// exactly the vanilla rolls.
fn place_cave_house(
    world: &mut World,
    x: i32,
    y: i32,
    bigger: bool,
    rng: &mut super::Rng,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> bool {
    // `CaveHouseBiome.cs:36-39`: `InWorld(origin.X, origin.Y, 30)`.
    if x < 30 || x >= world.width - 30 || y < 30 || y >= world.height - 30 {
        return false;
    }
    // `CaveHouseBiome.cs:40-54`: the 25-tile exclusion. Any `Tile.wire()`
    // (the red channel, `Tile.cs:622-625`) OR a `TileID.Sets.BasicChest`
    // {21, 467} cell vetoes the site.
    for dx in -25..=25i32 {
        for dy in -25..=25i32 {
            if world
                .wires
                .get(x + dx, y + dy, crate::wiring::WireColor::Red)
                || world
                    .tile(x + dx, y + dy)
                    .is_some_and(|t| t.active() && (t.kind == 21 || t.kind == 467))
            {
                return false;
            }
        }
    }
    // The wider/deeper room bounds (`HouseUtils.cs:158-163`): the big
    // house's room is `Next(15, 31)` × `Next(8, 13)` against the vanilla
    // `Clamp(…, 15, 30)` × `Clamp(…, 8, 12)`, so the port's rolls grow by
    // one tile on each side. Classic worlds keep `range(5, 9)` /
    // `range(3, 5)` exactly.
    let (hw, hh) = if bigger {
        (rng.range(5, 10), rng.range(3, 6))
    } else {
        (rng.range(5, 9), rng.range(3, 5))
    };
    // `HouseUtils.cs:92` (CreateRooms): `Searches.Down(200)` then
    // `Conditions.IsSolid`. A SOLID origin makes `result == origin`, which
    // yields no room; otherwise the first `Main.tileSolid` cell below the
    // origin is the room's ground anchor (any solid kind — ice/jungle
    // grass/mud included, the Ice/Jungle house variants' grounds).
    if world
        .tile(x, y)
        .is_some_and(|t| t.active() && crate::tiledata::TILE_SOLID.has(t.kind))
    {
        return false;
    }
    let Some(y) = (y + 1..=(y + 200)).find(|&gy| {
        world
            .tile(x, gy)
            .is_some_and(|t| t.active() && crate::tiledata::TILE_SOLID.has(t.kind))
    }) else {
        return false;
    };
    // The frame: the wood box — `WoodHouseBuilder.cs:12`, `TileType = 30`
    // (`TileID.WoodBlock`; the old 27 was the Sunflower tile).
    for px in (x - hw)..=(x + hw) {
        for py in (y - hh)..=(y + hh) {
            put(world, px, py, 30);
        }
    }
    // The interior: carved with the planked walls — `WoodHouseBuilder.cs:13`,
    // `WallType = 27` (`WallID.Planked`; BUG-25: this was the pink dungeon
    // wall 9, `WallID.PinkDungeonUnsafe`, leaking foreign dungeon walls
    // into every world).
    for px in (x - hw + 1)..=(x + hw - 1) {
        for py in (y - hh + 1)..=(y + hh - 1) {
            clear(world, px, py, 27);
        }
    }
    // The floor: the wood platform row (the tile 19 — the platform).
    for px in (x - hw + 1)..=(x + hw - 1) {
        let py = y + hh / 2;
        put(world, px, py, 19);
    }
    // The torches on the interior walls.
    for tx in [x - hw + 2, x + hw - 2] {
        let ty = y - hh + 2;
        let i = world.index(tx, ty);
        if !world.tiles[i].active() {
            world.tiles[i] = Tile {
                kind: 4,
                ..Default::default()
            };
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
    }
    // The chest on the floor — `HouseBuilder.PlaceChests`
    // (`HouseBuilder.cs:666-692`): the wood builder's `ChestStyle = 1`
    // (`WoodHouseBuilder.cs:22`) and `chestTileType = 21`, the main item 0.
    // S1-A-4: the stock rides inline. The 2×2 body must sit ABOVE the
    // platform row (`y + hh/2`), so its top row is two above it.
    let chest_y = y + hh / 2 - 2;
    let style = super::structures::resolved_chest_style(1, 0, chest_y, world.world_surface);
    if place_chest(world, x - 1, chest_y, style) {
        super::chest_stock::stock_placed_chest(
            world,
            stock.as_deref_mut(),
            rng,
            x - 1,
            chest_y,
            style,
            21,
            0,
            false,
        );
    }
    true
}

/// `WorldGen.oceanDepths` (`WorldGen.cs:10963-10973`) — the `beachDistance`
/// 380 slice (the `buried_chest.rs` copy).
fn ocean_depths(world: &World, x: i32, y: i32, ocean_level: f64) -> bool {
    if y as f64 > ocean_level {
        return false;
    }
    x < 380 || x > world.width - 380
}

/// The `:17008`+`:17011` / `:17065`+`:17068` y draw: the CLASSIC band is drawn
/// first (unconditionally), then a remix world redraws over its own band.
/// The `hi <= lo` guard stands in for the C# `Next(min, max)` throw on a
/// degenerate/fixture world.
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
        gv.hell_chest_item.len(),
        rng,
    );
    match p {
        Some(p) => {
            super::chest_stock::stock_placed_chest(
                world,
                stock.as_deref_mut(),
                rng,
                p.x,
                p.y,
                p.style,
                p.kind,
                0,
                false,
            );
            true
        }
        None => false,
    }
}

/// The `UndergroundHousesAndBuriedChests` pass (`WorldGen.cs:16971-17129`):
/// the four `WorldGenRange` config counts (drawn by the step adapter in the
/// `:16986-16989` order) and then, each with its own `num5 = 10000` retry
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
/// Not ported: the `dualDungeons` + `InAnyPotentialDungeonBounds` vetoes (no
/// dual-dungeon bounds model at this stage — the `ocean.rs:620` precedent)
/// and `skyblock`'s `denySomeGeneration`/`num = 100` arm (the step adapter's
/// gate).
#[allow(clippy::too_many_arguments)]
pub(crate) fn pass_cave_houses(
    world: &mut World,
    gv: &mut super::pipeline::GenVars,
    cave_house_count: i32,
    cave_chest_count: i32,
    underworld_chest_count: i32,
    additional_desert_house_count: i32,
    flags: super::buried_chest::ChestSeedFlags,
    rng: &mut super::Rng,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> u32 {
    let layers = *gv.layers();
    let world_surface = layers.world_surface;
    let rock_layer = layers.rock_layer;
    let surface_high = layers.surface_high;
    let height = world.height;
    let remix = flags.remix;
    let bigger = bigger_abandoned_houses(world);
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    // The two classic bands and the remix override share the shapes of
    // `:17008`/`:17011` (cave chest) and `:17065`/`:17068` (house).
    let cave_chest_lo = ((surface_high + 20.0 + rock_layer) / 2.0) as i32;
    let cave_chest_hi = height - 230;
    let house_lo = (surface_high + 20.0) as i32;
    let house_hi = height - 230;
    let remix_lo = world_surface as i32;
    let remix_hi = height - 400;
    let uw_lo = height - 200;
    let uw_hi = height - 50;
    let mut placed = 0u32;

    // `:17000-17029`: the cave chests (`num2 = CaveChestCount`).
    let mut budget = 10000;
    let mut i = 0;
    while i < cave_chest_count && budget > 0 {
        // `:17007-17012`: x first, then the classic y and (remix) the redraw.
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
    let mut budget = 10000;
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
    let mut budget = 10000;
    let mut k = 0;
    while k < cave_house_count && budget > 0 {
        let x = rng.range(80, world.width - 80);
        let mut y = draw_cave_y(rng, house_lo, house_hi, remix_lo, remix_hi, remix);
        // `:17070-17081`: the bigger-house origin clamp, 70 tiles below the
        // band floor. The `min > max` arm mirrors `MathHelper.Clamp`.
        if bigger {
            let (lo, hi) = if remix {
                (remix_lo, remix_hi)
            } else {
                (house_lo, house_hi)
            };
            let min = lo + 70;
            y = if min < hi { y.clamp(min, hi) } else { min };
        }
        if ocean_depths(world, x, y, ocean_level) {
            budget -= 1;
            continue;
        }
        if place_cave_house(world, x, y, bigger, rng, stock.as_deref_mut()) {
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
            let mut budget = 10000;
            let mut l = 0;
            while l < additional_desert_house_count && budget > 0 {
                if rect.w <= 0 || rect.h <= 0 {
                    break;
                }
                // `RandomRectanglePoint` (`WorldGen.cs:27096-27099`): x then y.
                let x = rng.range(rect.x, rect.x + rect.w);
                let y = rng.range(rect.y, rect.y + rect.h);
                if place_cave_house(world, x, y, bigger, rng, stock.as_deref_mut()) {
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
/// origin loop is the A6 candidate model; the body below is the A4-14 port.
pub(crate) fn pass_campsites(world: &mut World, rng: &mut super::Rng) -> u32 {
    let count = 4 + rng.range(0, 4) as i32;
    let mut placed = 0u32;
    for _ in 0..count {
        let x = rng.range(100, world.width - 100);
        let y = rng.range(
            world.world_surface as i32,
            (world.world_surface as i32 + 60).min(world.height - 60),
        );
        if place_campsite(world, x, y, rng) {
            placed += 1;
        }
    }
    placed
}

/// The body of `CampsiteBiome.Place` for one candidate origin.
fn place_campsite(world: &mut World, ox: i32, oy: i32, rng: &mut super::Rng) -> bool {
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
    if !can_place_rect(world, &[], ox - num, oy - num, num * 2, num * 2) {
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
    let mut shape: Vec<(i32, i32)> = Vec::new();
    for_slime(
        |x, y| {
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
                    // `Offset(0,-2)` then the tile/wall actions.
                    if world
                        .tile(bx, by - 2)
                        .is_some_and(|t| t.active() && t.kind == 53)
                    {
                        // `Actions.SetTile(397)` clears everything but the
                        // wiring/actuator bits, then writes the type.
                        if let Some(t) = world.tile_mut(bx, by - 2) {
                            *t = crate::tile::Tile::default();
                            t.kind = 397;
                            t.flags = FLAG_ACTIVE;
                        }
                    }
                    if world.tile(bx, by - 2).is_some_and(|t| t.wall == 0) {
                        if let Some(t) = world.tile_mut(bx, by - 2) {
                            t.wall = wall_type;
                        }
                    }
                },
            );
        },
        ox,
        oy,
        num,
        1.0,
        1.0,
    );
    // The second `ModShapes.All(data)` sweep (no offset): clear, drain, wall.
    for &(x, y) in &shape {
        clear_tile_keep(world, x, y);
        set_liquid(world, x, y, crate::tile::LiquidKind::Water, 0);
        if world.tile(x, y).is_some_and(|t| t.wall == 0) {
            if let Some(t) = world.tile_mut(x, y) {
                t.wall = wall_type;
            }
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
                put(world, ox + num6 - m, num4 - n, 332);
            }
        }
    }
    let num8 = (num - 3) * if flag { -1 } else { 1 };
    if rng.next() % 10 != 0 {
        put(world, ox + num8, num4, 186);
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
        super::place_helpers::place_3x2(world, ox, num4, 215, style);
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
    true
}

/// `SpikePitBiome.Place` (`SpikePitBiome.cs:8-56`): the jungle stone pit — the
/// 4+4+4 `Circle`+`Blotches(3)` shape walk, the shape subtraction, the spike
/// rim. The pass-level origin loop is the A6 candidate model; the body below
/// is the A4-15 port.
pub(crate) fn pass_spike_pits(
    world: &mut World,
    spans: &super::biomes::BiomeSpans,
    rock_layer: f64,
    rng: &mut super::Rng,
) -> u32 {
    if spans.jungle_end <= spans.jungle_start {
        return 0;
    }
    let count = 3 + rng.range(0, 4) as i32;
    let mut placed = 0u32;
    let y_lo = rock_layer as i32;
    let y_hi = (rock_layer as i32 + 200).min(world.height - 120);
    if y_hi <= y_lo {
        return placed;
    }
    for _ in 0..count {
        let cx_lo = spans.jungle_start + 20;
        let cx_hi = (spans.jungle_end - 20).max(cx_lo + 1);
        let cx = rng.range(cx_lo, cx_hi);
        let cy = rng.range(y_lo, y_hi);
        if place_spike_pit(world, cx, cy, rock_layer, rng) {
            placed += 1;
        }
    }
    placed
}

fn place_spike_pit(
    world: &mut World,
    ox: i32,
    oy: i32,
    rock_layer: f64,
    rng: &mut super::Rng,
) -> bool {
    let _ = rock_layer;
    // `:11-14`: the origin-solid/wall-3 veto and the `Searches.Down(100)`.
    if solid_tile(world, ox, oy) && world.tile(ox, oy).is_some_and(|t| t.wall == 3) {
        return false;
    }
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
    // `:24-42`: the three 4-step circle+blotch shapes.
    let mut shape1: BTreeSet<(i32, i32)> = BTreeSet::new();
    let mut shape2: BTreeSet<(i32, i32)> = BTreeSet::new();
    let mut shape3: BTreeSet<(i32, i32)> = BTreeSet::new();
    for i in 0..4 {
        let r = rng.range(8, 10) + i;
        for_circle(
            |x, y| {
                blotches(rng, x, y, 3, 3, 3, 3, 0.3, |bx, by| {
                    // `GenAction.cs:19` stores shape data RELATIVE to the
                    // biome origin; the consumers below add `(ox, oy)` once.
                    shape1.insert((bx - ox, by - oy));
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
                    shape2.insert((bx - ox, by - oy));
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
                    shape3.insert((bx - ox, by - oy));
                });
            },
            ox,
            oy + (7.5 * k as f64) as i32 - 10,
            r,
            r,
        );
    }
    let shape4_orig = shape2.clone();
    // `shapeData2.Subtract(shapeData3)` then `shapeData4.Subtract(shapeData2)`.
    for p in &shape3 {
        shape2.remove(p);
    }
    let mut shape4: BTreeSet<(i32, i32)> = shape4_orig;
    for p in &shape2 {
        shape4.remove(p);
    }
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
    if !can_place_rect(
        world,
        &[],
        ox + minx - 2,
        oy + miny - 2,
        maxx - minx + 4,
        maxy - miny + 4,
    ) {
        return false;
    }
    // `:46-47`: set the pit stone, clear the inner shape.
    for &(x, y) in &shape1 {
        put(world, ox + x, oy + y, num);
    }
    for &(x, y) in &shape3 {
        clear_tile_keep(world, ox + x, oy + y);
    }
    // `:48-53`: the spike rim, twice (the checkerboard pass second).
    let spike_cells: Vec<(i32, i32)> = shape4.iter().copied().collect();
    for &(x, y) in &spike_cells {
        let (px, py) = (ox + x, oy + y);
        if touching_air(world, px, py, true) && touching_kind(world, px, py, true, &[num]) {
            put(world, px, py, 48);
        }
    }
    for &(x, y) in &spike_cells {
        let (px, py) = (ox + x, oy + y);
        if px % 2 == 0
            && py % 2 == 0
            && touching_air(world, px, py, true)
            && touching_kind(world, px, py, false, &[48])
        {
            put(world, px, py, 48);
        }
    }
    true
}

/// `EnchantedSwordBiome.Place` (`EnchantedSwordBiome.cs:19-113`): the 50×50
/// dirt/stone scan, the 55-tile depth + solid-area find, the no-sand check,
/// the `Slime(20,NextDouble*0.5+0.8)` chamber with `Blotches(2,0.4)` and the
/// `Mound(14,14)` floor, the inner outline, the liquid fill, the vines and the
/// entrance/shaft plus the real/fake sword gate. The pass-level origin loop is
/// the A6 candidate model; the body below is the A4-16 port.
pub(crate) fn pass_sword_shrines(
    world: &mut World,
    surface: &[i32],
    rock_layer: f64,
    desert: (i32, i32),
    rng: &mut super::Rng,
) -> u32 {
    let _ = rock_layer;
    let count = 2 + rng.range(0, 3) as i32;
    let mut placed = 0u32;
    for _ in 0..count {
        let x = rng.range(100, world.width - 100);
        // The A6 origin model keeps the desert band out; the C# body's own
        // 50×50 `{0,1}` scan below is the real gate.
        if x >= desert.0 && x < desert.1 {
            continue;
        }
        // `:21-24`: the 50×50 scan (>1250 of tiles 0/1).
        let mut dirt = 0;
        for px in (x - 25)..(x + 25) {
            for py in (surface[x as usize] - 25)..(surface[x as usize] + 25) {
                if world
                    .tile(px, py)
                    .is_some_and(|t| t.active() && matches!(t.kind, 0 | 1))
                {
                    dirt += 1;
                }
            }
        }
        if dirt < 1250 {
            continue;
        }
        let origin_y = surface[x as usize] + 20;
        if origin_y <= 55 {
            continue;
        }
        // `:26-50`: `Searches.Up(num3)` for the first 1×num4 area with no
        // solid cell; `result.Y` must clear 55.
        let num3 = origin_y - 55;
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
        let Some(mut result_y) = result_y else {
            continue;
        };
        if result_y <= 55 {
            continue;
        }
        // `:51-57`: the no-sand check (`Searches.Up` for type 53).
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
        if sand {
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
        if !can_place_shrine(world, rect1.0, rect1.1, rect1.2, rect1.3, 0) {
            continue;
        }
        let rect2 = (x, result_y + 10, 1, origin_y - result_y - 9);
        if !can_place_shrine(world, rect2.0, rect2.1, rect2.2, rect2.3, 2) {
            continue;
        }
        // `:89-90`: `Slime(20, num5, 1.0)` + `Blotches(2, 0.4)` → ClearTile.
        let mut shape: BTreeSet<(i32, i32)> = BTreeSet::new();
        for_slime(
            |sx, sy| {
                blotches(rng, sx, sy, 2, 2, 2, 2, 0.4, |bx, by| {
                    shape.insert((bx - point.0, by - point.1));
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
        let mut shape2: BTreeSet<(i32, i32)> = BTreeSet::new();
        for_mound(
            |sx, sy| {
                blotches(rng, sx, sy, 2, 1, 2, 1, 0.8, |bx, by| {
                    put(world, bx, by, 0);
                    shape2.insert((bx - point2.0, by - point2.1));
                });
            },
            point2.0,
            point2.1,
            14,
            14,
        );
        // `:93`: `shapeData.Subtract(shapeData2, point, point2)`.
        for &(sx, sy) in &shape2 {
            shape.remove(&(point2.0 - point.0 + sx, point2.1 - point.1 + sy));
        }
        // `:94`: the inner outline → tile 2.
        let outline: Vec<(i32, i32)> = shape
            .iter()
            .copied()
            .filter(|&(sx, sy)| {
                neighbour_dirs(true)
                    .iter()
                    .any(|(dx, dy)| !shape.contains(&(sx + dx, sy + dy)))
            })
            .collect();
        for (sx, sy) in outline {
            put(world, point.0 + sx, point.1 + sy, 2);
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
        // `:96`: `PlaceWall(68)` then `OnlyTiles(2)`, `Offset(0,1)",
        // `ActionVines(3,5,382)`.
        for &(sx, sy) in &shape {
            let (px, py) = (point.0 + sx, point.1 + sy);
            if let Some(t) = world.tile_mut(px, py) {
                t.wall = 68;
            }
            if world.tile(px, py).is_some_and(|t| t.active() && t.kind == 2) {
                let len = rng.range(3, 6);
                let mut i = 0;
                while i < len && world.tile(px, py + 1 + i).is_none_or(|t| !t.active()) {
                    put(world, px, py + 1 + i, 382);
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
                                put(world, bx + dx, by + dy, 397);
                                data.insert((bx + dx - x, by + dy - (result_y + 10)));
                            }
                        }
                    }
                });
            }
        }
        // `:107-114`: the real/fake sword gate (the config is 1.0, but the
        // draw is mandatory).
        if rng.next_f64() <= 1.0 {
            put(world, point2.0, point2.1 - 15, 187);
        } else {
            put(world, point2.0, point2.1 - 15, 186);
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
                    let grass = if rng.chance(2) { 3 } else { 73 };
                    put(world, px, py, grass);
                }
            }
        }
        placed += 1;
    }
    placed
}

/// `StructureMap.CanPlace(area, validTiles, padding)` for the sword shrine:
/// `TileID.Sets.GeneralPlacementTiles` with 21/467 invalidated.
fn can_place_shrine(world: &World, x: i32, y: i32, w: i32, h: i32, padding: i32) -> bool {
    let (x, y, w, h) = (
        x - padding,
        y - padding,
        w + padding * 2,
        h + padding * 2,
    );
    if x < 0 || y < 0 || x + w > world.width - 1 || y + h > world.height - 1 {
        return false;
    }
    for px in x..x + w {
        for py in y..y + h {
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
    // `:32-35`: the structure map's 16×16 box.
    for &(rx, ry, rw, rh) in protected.iter() {
        if px < rx + rw && px + 16 > rx && py < ry + rh && py + 16 > ry {
            return false;
        }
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
                put(world, x, y, 229);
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
            put(world, tx, ty, 59);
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
                put(world, tx, ty, 229);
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
/// (`TileID.cs:568`, the generated `SET_GENERAL_PLACEMENT_TILES`). The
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
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    let keep = t.flags & (crate::tile::FLAG_ACTUATOR | crate::tile::FLAG_INACTIVE);
    *t = Tile::default();
    t.kind = kind;
    t.flags = FLAG_ACTIVE | keep;
}

/// `WorldUtils.ClearTile` (`WorldUtils.cs:53-63` → `Tile.ClearTile`,
/// `Tile.cs:123-128`): slope/half-brick cleared, active + inactive off —
/// the kind, wall, frames and liquid survive (unlike the micro passes'
/// whole-tile `clear`). The `frameNeighbors` re-framing rides the deferred
/// framing seam.
pub(crate) fn clear_tile_keep(world: &mut World, x: i32, y: i32) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.flags &= !(FLAG_ACTIVE | crate::tile::FLAG_INACTIVE | crate::tile::FLAG_HALF_BRICK);
    t.set_slope(0);
}

/// `Modifiers.SkipTiles` (`Modifiers.cs:402-426`): an active tile of a
/// listed kind fails the cell; inactive cells pass through.
fn skip_tiles(world: &World, x: i32, y: i32, kinds: &[u16]) -> bool {
    match world.tile(x, y) {
        Some(t) if t.active() && kinds.contains(&t.kind) => false,
        _ => true,
    }
}

/// `Modifiers.SkipWalls` (`Modifiers.cs:471-491`).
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

/// `MahoganyTreeBiome.Place` (`MahoganyTreeBiome.cs:11-92`): the living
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
/// Deviations (ANALYSIS "Micro-biomes"): the `SetFrames`/`PlaceWall`
/// framing rides the post-pipeline framing seam; the `AddBuriedChest`
/// down-scan keeps the solid-floor search and the boulder/altar exclusion
/// but not the special-seed loot arms (the port's chest sites share the
/// `place_chest` + `stock_placed_chest` stand-in); the `dualDungeons`
/// origin veto is not modelled (the seed is deferred).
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
        // `:56`: the hollow interior — ClearTile + PlaceWall(78).
        rect_gen(world, sx + 2, sy, 2 + (off - prev).abs(), 5, |w, x, y| {
            if mahogany_guard(w, x, y) {
                clear_tile_keep(w, x, y);
                if let Some(t) = w.tile_mut(x, y) {
                    t.wall = 78; // Actions.PlaceWall (`Actions.cs:524-549`)
                }
            }
        });
        // `:57`: the 2×2 joint below the segment.
        rect_gen(world, rx + prev + 2, ry - i * 5, 2, 2, |w, x, y| {
            if mahogany_guard(w, x, y) {
                clear_tile_keep(w, x, y);
                if let Some(t) = w.tile_mut(x, y) {
                    t.wall = 78;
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
    // endpoint. `Modifiers.Blotches` (`Modifiers.cs:87-146`): two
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
    // evaluates the argument before AddBuriedChest), then the down-scan
    // for the solid floor (`WorldGen.cs:35889-35963`) and the style-10
    // placement at (i-1, k-1) (`:36206-36209`).
    let main = super::structures::get_next_jungle_chest_item(jungle_cycle, rng);
    let ci = rx + 3;
    let mut floor = None;
    'chest_scan: for k in ry - 1..world.height - 10 {
        // `:35906-35913`: a shimmer cell or the planter's bulb 231 in the
        // chest column aborts AddBuriedChest (the port generates no shimmer
        // and no 231 yet — the checks stay 1:1 with the source). The C#
        // ignores the return value (`:89`), so the tree still places.
        if world.tile(ci, k).is_some_and(|t| {
            (t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer)
                || (t.active() && t.kind == 231)
        }) {
            break 'chest_scan;
        }
        // `:35950-35959`: the 5×5 boulder/altar exclusion (InWorld fluff 100).
        for n in ci - 2..=ci + 2 {
            for m in k - 2..=k + 2 {
                if n >= 100
                    && m >= 100
                    && n < world.width - 100
                    && m < world.height - 100
                    && world.tile(n, m).is_some_and(|t| {
                        t.active()
                            && (crate::tiledata::SET_BOULDERS.has(t.kind)
                                || t.kind == 26
                                || t.kind == 237)
                    })
                {
                    break 'chest_scan;
                }
            }
        }
        if solid_tile(world, ci, k) {
            floor = Some(k);
            break;
        }
    }
    if let Some(k) = floor {
        // `PlaceChest(i-1, num7-1)` (`:36206`) anchors the chest's
        // bottom-left at (ci-1, k-1) (`TileObjectData` origin (0,1)), so
        // the 2×2 occupies rows k-2..k-1 above the floor — the port's
        // `place_chest` takes the top-left cell.
        if super::structures::place_chest(world, ci - 1, k - 2, 10) {
            // The stocking's band/context reads ride the pass's layer
            // anchors — `world.world_surface` is only published by the
            // world tail, after this step.
            let saved_surface = world.world_surface;
            let saved_rock = world.rock_layer;
            world.world_surface = world_surface;
            world.rock_layer = rock_layer;
            super::chest_stock::stock_placed_chest(
                world, stock, rng, ci - 1, k - 2, 10, 21, main, false,
            );
            world.world_surface = saved_surface;
            world.rock_layer = saved_rock;
        }
    }
    // `:90`: the protected 60×60 box.
    protected.push((rx - 30, ry - 30, 60, 60));
    true
}

/// The Micro Biomes pass's mahogany block (`WorldGen.cs:21105-21123`): the
/// `LivingTreeCount` config roll (Min 6, Max 11, WorldWidth —
/// `worldgen_configuration.json:223-227`), then up to 20000 attempts at
/// `RandomWorldPoint(worldSurface + 50, 50, 500, 50)`
/// (`WorldGen.cs:27111-27114`: x = Next(50, maxX-50), y = Next(top,
/// maxY-500)) until the count is met.
pub(crate) fn pass_mahogany_trees(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    count: i32,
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
    let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut placed = 0u32;
    let mut attempts = 0;
    while (placed as i32) < count && attempts < 20000 {
        let x = rng.range(50, world.width - 50);
        let y = rng.range(y_lo, y_hi);
        if place_mahogany_tree(
            world,
            x,
            y,
            world_surface,
            rock_layer,
            &mut protected,
            rng,
            jungle_cycle,
            stock.as_deref_mut(),
        ) {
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

/// `Modifiers.Blotches(scale)` (`Modifiers.cs:99-106,126-146`) at the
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
            apply(world, x, y);
        }
    }
}

/// The shared `Modifiers.Blotches(scale = 2)` seam (W4-g40 entrance
/// residual): the desert entrances' five Blotches sites
/// (`AnthillEntrance.cs:26`, `LarvaHoleEntrance.cs:27`,
/// `ChambersEntrance.cs:29,44,49`) draw on the same chain semantics —
/// a thin `pub(crate)` wrapper over [`blotched_gen`], no behaviour change.
pub(crate) fn blotched_gen_shared(
    world: &mut World,
    rng: &mut super::Rng,
    cx: i32,
    cy: i32,
    scale: i32,
    apply: &mut impl FnMut(&mut World, i32, i32),
) {
    blotched_gen(world, rng, cx, cy, scale, apply);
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

/// The Micro Biomes pass's thin-ice block (`WorldGen.cs:20941-20973`,
/// S1-K-2 wave C): the `ThinIcePatchCount` config roll (Min 3, Max 5,
/// WorldWidth — `worldgen_configuration.json:205-209`), then
/// `RandomWorldPoint(worldSurface + 20, 50, 200, 50)`
/// (`WorldGen.cs:27111-27114`: x = Next(50, maxX-50), y = Next(top,
/// maxY-200)) attempts until the count is met — a failure streak over
/// 1000 burns one wanted patch (`:20963-20970`, the vanilla give-up).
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
    while done < count {
        let x = rng.range(50, world.width - 50);
        let y = rng.range(y_lo, y_hi);
        if place_thin_ice(world, x, y, rng) {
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

/// The hive pass's honey patches (`WorldGen.cs:15946-15968`): each placed
/// hive rolls `Next(5)` patches on the angle/radius ring around its centre
/// (the 30-90 px ring, the bounds gate, the `extraLiquid` seed's zero).
pub(crate) fn place_honey_patches_around(
    world: &mut World,
    cx: i32,
    cy: i32,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> u32 {
    // `WorldGen.cs:15954-15958`: the `Next(5)` is drawn UNCONDITIONALLY,
    // then the `extraLiquid` seed zeroes it (the old port skipped the draw).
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
        // `WorldGen.cs:15964`: the float32-then-double 2π.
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
// `MiningExplosivesBiome` (`MiningExplosivesBiome.cs:10-83`) + the Micro
// Biomes pass's explosives block (`WorldGen.cs:21061-21101`). Wave-B choice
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
/// (`WorldGen.cs:69985-70009`): active, `tileSolid`, not `tileSolidTop`,
/// not wired-inactive — slopes and half-bricks pass.
pub(crate) fn solid_or_sloped(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && crate::tiledata::TILE_SOLID.has(t.kind)
            && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            && (t.flags & crate::tile::FLAG_INACTIVE) == 0
    })
}

/// `WorldGen.SolidTile2` (`WorldGen.cs:70492-70509`): active, `tileSolid`,
/// and — for a `TileID.Sets.Platforms` kind — a half-brick or a top-slope,
/// otherwise slope 0; never a half-brick, never inactive; out-of-bounds
/// reads as solid. (The outer half-brick veto means the platform arm only
/// admits a top-sloped platform, which the plain `slope == 0` arm rejects —
/// the C# disjunction, not a moot branch. The `tileSolid[162/232/229]`
/// toggles the Larva/MicroBiomes pass heads flip (`WorldGen.cs:20897-20909`)
/// are not modelled — the port's boot table stands, the same deferral the
/// temple's `solid_tile2_p2` documents.)
fn solid_tile2(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && ((crate::tiledata::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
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

/// `Utils.RandomVector2D(random, min, max)` (`Utils.cs:2436-2439`): X then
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

/// `TileID.Sets.GeneralPlacementTiles` (`TileID.cs:568`):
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

/// `WorldGen.Place1x1(x, y, 141, style 0)` (`WorldGen.cs:45188-45235`): the
/// explosives write — `InWorld(x, y, 2)`, a `SolidTile2` floor and an empty
/// cell, then active + kind 141 + `frameY = 0` (the default style branch;
/// `frameX` keeps its stored value). The 141 `PlaceTile` arm
/// (`WorldGen.cs:60129-60140`) dispatches here; `forced: true` only bypasses
/// the outer `PlaceTile` gate (`:59373`), not this one.
fn place_explosives_tile(world: &mut World, x: i32, y: i32) {
    if !in_world_fluff(world, x, y, 2) {
        return;
    }
    if !solid_tile2(world, x, y + 1) || active_at(world, x, y) {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.flags |= FLAG_ACTIVE;
    t.kind = 141;
    t.frame_y = 0;
}

/// `WorldGen.Place2x2(x, y, kind, style 0)` (`WorldGen.cs:51330-51423`): the
/// floor-supported 2×2 write — the 5-tile bounds gate, the 2×2 body
/// `(x-1..=x, y-1..=y)` empty, both floor columns `(x-1, y+1)`/`(x, y+1)`
/// active and `SolidTile2` OR `tileTable` (the default arm `:51371-51378`),
/// then the 2×2 at `(x-1, y-1)` with `frameX = k*18`, `frameY = l*18`.
/// The detonator 411 site (`MiningExplosivesBiome.cs:79`) and the boulder
/// 138 site (`DeadMansChestBiome.cs:612`) share it.
fn place_2x2_floor_tile(world: &mut World, x: i32, y: i32, kind: u16) {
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
        // `nactive()` (`Tile.cs:240-247`): active AND not actuated.
        let floor_ok = floor.is_some_and(|t| {
            t.active()
                && (t.flags & crate::tile::FLAG_INACTIVE) == 0
                && (solid_tile2(world, i, y + 1) || crate::tileobject::is_table(t.kind))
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

/// `WorldUtils.WireLine(start, end)` (`WorldUtils.cs:109-129`): the two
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

/// `MiningExplosivesBiome.Place` (`MiningExplosivesBiome.cs:10-83`): the
/// wired ore-vein trap — the solid-origin and spider/lichzahrd wall vetoes,
/// the `SelectRandom` ore pick over the world's four tier kinds (gold,
/// silver, iron, copper order — `Utils.cs:2459-2462`, one `Next(4)`), the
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
    // `:12-19`: the origin must not be solid; the spider wall 216 and the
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
            if let Some(t) = world.tile_mut(fx, fy) {
                let wall = t.wall;
                *t = Tile::default();
                t.kind = 1;
                t.wall = wall;
                t.flags |= FLAG_ACTIVE;
            }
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
    // `:81`: `AddProtectedStructure(area, 5)` — the box inflated by 5.
    protected.push((area.0 - 5, area.1 - 5, area.2 + 10, area.3 + 10));
    true
}

/// `WorldGen.cs:21068-21071`: the trap-world count multiplier —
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

/// The Micro Biomes pass's explosives block (`WorldGen.cs:21061-21101`):
/// the `actuallyNoTrapsForRealIMeanIt` and `!notTheBees || remix` gates ride
/// the step adapter; here the `ExplosiveTrapCount` count (rolled by the
/// caller — Min 14 / Max 29 / WorldArea, `worldgen_configuration.json:
/// 217-221`), the `(getGoodWorld || noTraps) && !notTheBees` ×1.5 multiplier,
/// the 3000-attempt budget and the `RandomWorldPoint(rockLayer,
/// beachDistance, 200, beachDistance)` draws (x first — `WorldGen.cs:
/// 27111-27114`; the remix band swaps to `worldSurface`/`rockLayer`).
///
/// The sub-vanilla guard: the C#'s `Next(380, maxTilesX - 380)` throws on a
/// world ≤ 760 wide (the beach band collapses) — the port's 512-wide test
/// worlds skip the block (the same idiom `pass_mahogany_trees` carries), so
/// `SEED42_512` is unchanged. The `DualDungeons` +
/// `InAnyPotentialDungeonBounds` veto is inactive in the port (no
/// dual-dungeon bounds model — the `ocean.rs:620` precedent).
pub(crate) fn pass_mining_explosives(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    count: i32,
    flags: crate::seeds::SeedFlags,
    rng: &mut super::Rng,
) -> u32 {
    let remix = flags.contains(crate::seeds::SeedFlags::REMIX);
    let count = explosive_trap_count(count, flags);
    // `WorldGen.beachDistance` = 380 (`WorldGen.cs:86914`).
    let x_lo = 380;
    let x_hi = world.width - 380;
    if x_hi <= x_lo {
        return 0;
    }
    // `:21082-21088`: the classic band is rockLayer..maxY-200; remix swaps
    // to worldSurface..maxY-rockLayer.
    let y_lo = if remix { world_surface as i32 } else { rock_layer as i32 };
    let y_hi = world.height - if remix { rock_layer as i32 } else { 200 };
    if y_hi <= y_lo {
        return 0;
    }
    let mut protected: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut placed = 0u32;
    let mut budget = 3000;
    while (placed as i32) < count {
        budget -= 1;
        if budget <= 0 {
            break;
        }
        let x = rng.range(x_lo, x_hi);
        let y = rng.range(y_lo, y_hi);
        if place_mining_explosives(world, x, y, &mut protected, rng) {
            placed += 1;
        }
    }
    placed
}

// --- the dead man's chests (W4-c29) -------------------------------------------
//
// `DeadMansChestBiome` (`DeadMansChestBiome.cs:10-625`) + the Micro Biomes
// pass's dead-man's-chest block (`WorldGen.cs:20916-20938`). The gold chest
// is retyped to the dead man's chest 467 (style 4) and wired to dart traps,
// boulder traps and explosives found around it. The four placement-attempt
// caches (`:85-91`) are local Vecs; the `IntRange` draws are `Next(min,
// max+1)` (`Utils.cs:1241-1244`) over the same `genRand` stream the block
// draws from (`GenBase.cs:9`).

/// `DeadMansChestBiome.IsAGoodSpot` (`:450-482`): the 50-fluff bounds gate,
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
    if !crate::tiledata::SET_CAN_BE_CLEARED_DURING_GENERATION.has(floor_kind) {
        return false;
    }
    // `:473-476`: countWires(x, y, 20) > 0 vetoes (any of the four colours).
    if dead_mans_count_wires(world, x, y, 20) > 0 {
        return false;
    }
    // `:477-480`: countTiles(x, y, jungle: false, lavaOk: true) < 40 vetoes.
    // maxTileCount is 3500 at MicroBiomes time (`WorldGen.cs:19593`).
    let c = super::spider_gem_moss::count_tiles(world, x, y, true, 3500);
    c.tiles >= 40
}

/// `WorldGen.countWires` (`WorldGen.cs:9515-9544`): the (2*size+1)² box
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

/// `WorldGen.CanBeClearedDuringGeneration` (`WorldGen.cs:80168-80175`) — the
/// `dualDungeons` veto is inactive in the port (no dual-dungeon bounds
/// model), so the set lookup stands.
fn clearable(kind: u16) -> bool {
    crate::tiledata::SET_CAN_BE_CLEARED_DURING_GENERATION.has(kind)
}

/// `TileID.Sets.IsAContainer` (`TileID.cs:617`): 21, 467, 88.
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
            if t.active() && (!clearable(t.kind) || is_container(t.kind)) {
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
                && clearable(t.kind)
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
/// (`WorldGen.cs:59342-59373` → `:59738-59741`): 138 is `tileSolid`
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

/// The Micro Biomes pass's dead-man's-chest block (`WorldGen.cs:20916-
/// 20938`, W4-c29): the `actuallyNoTrapsForRealIMeanIt` veto rides the step
/// adapter (there is NO notTheBees gate here — unlike the explosives
/// block); the candidate scan runs FIRST, then the `DeadManChests` config
/// roll (Min 10 / Max 20 / WorldWidth — `worldgen_configuration.json:191-
/// 195`) is drawn AFTER it (`:20923-20924` — the scan's finder draws
/// consume the stream before the count), then the pick loop:
/// `Next(candidates.Count)` per iteration, the 3000-attempt budget
/// decremented BEFORE the `<= 0` break (2999 picks max), `Place` at the
/// chest anchor, the counter advances even on a failed Place (`:20936` —
/// the C# ignores the return), the picked index is removed. The
/// `num *= 3.0` trap-world multiplier (`:20918-20921`) scales only the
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
    rng: &mut super::Rng,
) -> u32 {
    // The pass-local protected list (the wave-B idiom — the port has no
    // shared StructureMap; the C# `GenVars.structures` carries the earlier
    // passes' boxes, none of which the port's micro steps register here).
    let protected: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut candidates = possible_chests_to_trapify(world, &protected, rng);
    // `:20924`: the count roll AFTER the scan (the C# order is load-bearing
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
        // `WorldGen.cs:433-447`: `biggerAbandonedHouses` returns true
        // unconditionally; without it (and without errorWorld, which the port
        // does not model) the C# returns false.
        let classic = World::new("mb".into(), 600, 600);
        let mut flagged = World::new("mb".into(), 600, 600);
        flagged.micro_seeds |= MicroSeedFlags::BIGGER_ABANDONED_HOUSES;
        assert!(!bigger_abandoned_houses(&classic));
        assert!(bigger_abandoned_houses(&flagged));
    }

    #[test]
    fn the_bigger_houses_are_wider_and_deeper_than_the_vanilla_ones() {
        // The pass-level effect: the flagged pass draws the same number of
        // attempted houses but its room rolls are `range(5, 10)` ×
        // `range(3, 6)` (the C#'s `Next(15, 31)` × `Next(8, 13)` chained
        // rooms) against the classic `range(5, 9)` × `range(3, 5)`, so a
        // seed sweep leaves strictly more wood-frame behind.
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
            "the bigger houses cover more: bigger {bigger_total} vs classic {classic_total}"
        );
    }

    #[test]
    fn the_classic_house_rolls_are_untouched() {
        // The byte-identity half: with no micro flag the pass places houses at
        // exactly the vanilla geometry — a 900-wide world over a seed sweep
        // reproduces the same frame-tile total as a run that never consults
        // the flag (the two are the same code path, so this pins the arm's
        // gate rather than a second implementation).
        let a = {
            let mut w = cave_world(900, 900);
            run_house_pass(&mut w, 99, 40);
            frame_tiles(&w)
        };
        let b = {
            let mut w = cave_world(900, 900);
            w.micro_seeds = MicroSeedFlags::none();
            run_house_pass(&mut w, 99, 40);
            frame_tiles(&w)
        };
        assert_eq!(a, b);
        assert!(a > 0, "the classic pass places houses");
    }

    /// `:17008`+`:17011` / `:17065`+`:17068`: the classic y draw is
    /// unconditional; a remix world spends a SECOND draw over its band.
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
        // A 600-tall world: the underworld band (`height - 200 - 30` =
        // 370) must sit below the patch at y = 100 (`Main.cs:60`'s gate).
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

    #[test]
    fn the_honey_patch_rejects_the_small_disc_and_the_underworld() {
        // The 8-disc solid gate (20+) refuses a sparse world, and the
        // underworld band (`Main.UnderworldLayer - 30`) refuses a deep
        // origin.
        let mut w = World::new("hp2".into(), 200, 200);
        let mut protected = Vec::new();
        let mut rng = crate::worldgen::noise::Rng::from_seed(9);
        assert!(
            !super::place_honey_patch(&mut w, 100, 100, &mut protected, &mut rng),
            "the empty air fails the solid gate"
        );
        // The underworld: a full disc 30 tiles above the band's bottom.
        let mut w2 = World::new("hp3".into(), 200, 200);
        for x in 0..200 {
            for y in 0..200 {
                let i = w2.index(x, y);
                w2.tiles[i] = Tile {
                    kind: 59,
                    ..Default::default()
                };
                w2.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut rng2 = crate::worldgen::noise::Rng::from_seed(3);
        let deep = w2.height - 200 - 40;
        assert!(
            !super::place_honey_patch(&mut w2, 100, deep, &mut protected, &mut rng2),
            "the underworld band refuses"
        );
    }

    #[test]
    fn the_hive_places_its_five_patches_on_the_ring() {
        // `WorldGen.cs:15946-15968`: each placed hive rolls `Next(5)`
        // patches at the 30-90 px ring; the `extraLiquid` seed zeroes the
        // count. The jungle span lets the hive place.
        let mut w = World::new("hp4".into(), 400, 300);
        for x in 0..400 {
            for y in 0..300 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 59,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 75.0;
        w.rock_layer = 150.0;
        let spans = super::super::biomes::BiomeSpans {
            jungle_start: 60,
            jungle_end: 340,
            dungeon_x: 40,
        };
        let mut rng = crate::worldgen::noise::Rng::from_seed(11);
        // One hive with the full world disc for its patches.
        let before = w.tiles.iter().filter(|t| t.liquid_kind() == crate::tile::LiquidKind::Honey).count();
        let mut larva = Vec::new();
        let placed = super::super::structures::pass_beehives(&mut w, &spans, 150.0, &mut rng, &mut larva);
        let after = w.tiles.iter().filter(|t| t.liquid_kind() == crate::tile::LiquidKind::Honey).count();
        assert!(placed >= 1, "the hive placed: {placed}");
        assert!(after > before, "the hive's patches hold honey: {before} -> {after}");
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
        // `MahoganyTreeBiome.Place` (`MahoganyTreeBiome.cs:11-92`): a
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
        // grid: the top-left cell is `36 * 10 = 360` (`WorldGen.cs:57863`),
        // not the old 18-per-style 180.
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
            let mut cycle = 0u32;
            pass_mahogany_trees(&mut w, 100.0, 300.0, 3, &mut Rng::from_seed(21), &mut cycle, None);
            super::super::world_hash::world_hash(&w)
        };
        assert_eq!(run(), run());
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
        // `MiningExplosivesBiome.cs:12-19`: a solid origin refuses; the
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
            // `:81`: the protected box is the 30x20 area inflated by 5.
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
                &mut Rng::from_seed(21),
            );
            super::super::world_hash::world_hash(&w)
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn the_mining_pass_skips_the_sub_vanilla_width() {
        // `WorldGen.cs:27113`: `Next(380, maxTilesX - 380)` throws on a
        // world <= 760 wide — the port's guard skips the block (the
        // SEED42_512 pin stays unchanged).
        let mut w = trap_world(512, 512, 256, 300);
        let placed = pass_mining_explosives(
            &mut w,
            150.0,
            300.0,
            3,
            crate::seeds::SeedFlags::default(),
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
        // `WorldGen.cs:21068-21071`: `(getGoodWorld || noTraps) &&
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
        // `WorldUtils.cs:109-129`: the horizontal run rides the ORIGINAL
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
        // `:29`'s SkipTiles(21, 467, 226, 237): a chest inside the
        // liquid chain's circle keeps its kind (the chain 1 OnlyTiles
        // list excludes 21 too).
        let mut w = snow_pocket_world();
        let i = w.index(200, 172);
        w.tiles[i].kind = 21;
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].liquid = 255;
        let mut rng = Rng::from_seed(7);
        assert!(place_thin_ice(&mut w, 200, 170, &mut rng));
        let t = w.tile(200, 172).unwrap();
        assert_eq!(t.kind, 21, "the chest survives the freeze");
    }

    #[test]
    fn the_thin_ice_pass_is_deterministic_and_gives_up_on_dry_worlds() {
        // The pass replays bit-exact for a seed; on a world where every
        // gate rejects (the stone cavern), the 1000-failure streak burns
        // the wanted patches (`WorldGen.cs:20963-20970`) and the pass
        // terminates with zero placed — no 162 anywhere.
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
    /// with its record. The default wall 0 bails `count_tiles` at the
    /// anchor (`has_real_wall` — the baseline adaptation), so the pocket
    /// gate reads 3500 ≥ 40.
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
        // (`PlaceChestDirect`, `WorldGen.cs:57863`): left 36, right 54.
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
        });
        w.world_surface = 130.0;
        w.rock_layer = 400.0;
        w
    }

    #[test]
    fn the_dead_mans_good_spot_gates_draw_nothing() {
        // `IsAGoodSpot` (`:450-482`): the wrong chest style, a wire in the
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
        let mut a = Rng::from_seed(3);
        let mut b = Rng::from_seed(3);
        dead_mans_good_spot(&w, 450, 500);
        assert_eq!(a.next_u32(), b.next_u32());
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
            // The 2×2 retype: frameX 144/162, frameY 0/18 (`:486-497`).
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
        // `TurnGoldChestIntoDeadMansChest` (`:507-518`): the occupied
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
        // `PlaceTile(138)` is not forced (`:612`): `Collision.EmptyTile`
        // vetoes an active origin BEFORE the Place2x2 body gates.
        let mut w = dead_mans_world();
        place_boulder_2x2(&mut w, 450, 495); // solid stone origin
        assert!(!w.tiles.iter().any(|t| t.active() && t.kind == 138));
    }

    #[test]
    fn the_dead_mans_pass_draws_the_count_after_the_scan() {
        // `WorldGen.cs:20923-20924`: the candidate scan's finder draws
        // precede the DeadManChests roll; the pick loop follows. The
        // manual replay pins the exact stream order.
        use super::super::config::{ScalingMode, WorldGenRange};
        let range = WorldGenRange { min: 10, max: 20, scale: ScalingMode::WorldWidth };
        let mut w = dead_mans_world();
        let mut a = Rng::from_seed(5);
        pass_dead_mans_chests(&mut w, Some(range), &mut a);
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
        let placed = pass_dead_mans_chests(&mut w, Some(range), &mut a);
        assert_eq!(placed, 0);
        assert!(!w.tiles.iter().any(|t| t.active() && (t.kind == 467 || t.kind == 137 || t.kind == 138)));
        let mut b = Rng::from_seed(17);
        range.get_random(&mut b, w.width, w.height);
        assert_eq!(a.next_u32(), b.next_u32(), "only the count roll drew");
    }

    #[test]
    fn the_dead_mans_pass_is_deterministic_for_a_seed() {
        use super::super::config::{ScalingMode, WorldGenRange};
        let range = WorldGenRange { min: 10, max: 20, scale: ScalingMode::WorldWidth };
        let run = || {
            let mut w = dead_mans_world();
            pass_dead_mans_chests(&mut w, Some(range), &mut Rng::from_seed(23));
            super::super::world_hash::world_hash(&w)
        };
        assert_eq!(run(), run());
    }

}
