//! The `Cave Walls` pass (`GenPassNameID.CaveWallsInEnclosedSpaces`,
//! `WorldGen.cs:17833-17965`): the enclosed-pocket wall retexture — the
//! mushroom/snow/lava/cave wall families over the counted pockets
//! (`countTiles` `:9498-9509` / `nextCount` `:9511-9587`), the remix
//! dirt/grass second sweep, and the jungle-wall → mud-wall `Spread.Wall2`
//! conversion. Plus `Spread.Wall` (`:3283-3341`) / `Spread.Wall2`
//! (`:3343-3451`).
//!
//! Deviations: the pass-head `Main.tileSolid[162] = false` /
//! `[226] = true` / `[232] = false` toggles (`:17835-17837`) are modelled
//! as a local solid predicate for the pass's own reads (the
//! `liquids.rs::solid_waterfalls` window precedent — the vanilla toggles
//! persist globally, the port's boot table stands for later passes);
//! `countTiles`'s `wall != 0` bail reads the port's baseline-wall
//! adaptation (`spider_gem_moss.rs::has_real_wall` — the terrain pre-lays
//! dirt/stone/sandstone walls under every solid row); `Spread.Wall`'s
//! `tile.wall != 0` / `== 0` tests ride the same adaptation. The dirt wall 2
//! is exempt from "real" only ABOVE `rock_layer`, where `terrain.rs`'s pre-lay
//! writes it (`terrain.rs::fill_terrain`); below the rock layer the pre-lay
//! writes stone 1, so a wall 2 there can only be the remix sweep-2 paint
//! (`:17930-17931`) and reads walled, as the C# `tile.wall != 0` does. The
//! `dualDungeons` desert-loot state is untouched here (no chest draws).

use std::collections::HashSet;

use super::noise::Rng;
use super::{WALL_DIRT, WALL_SANDSTONE, WALL_STONE};
use crate::tile::LiquidKind;
use crate::tiledata::{TILE_SOLID, TILE_SOLID_TOP};
use crate::world::World;

/// The walls the port's terrain pre-lays below `rock_layer` / in the desert
/// (`terrain.rs::fill_terrain`): stone 1, sandstone 187, hardened 216. The dirt
/// wall 2 (`WALL_DIRT` — `WallID.DirtUnsafe`, `WallID.cs:73`) is NOT listed:
/// the pre-lay writes it only above `rock_layer`, so below the rock layer a
/// wall 2 is a spread paint (the remix sweep 2) that the C#
/// `tile.wall != 0` treats as walled; see [`has_real_wall`].
const BASELINE_WALLS: [u16; 3] = [WALL_STONE, WALL_SANDSTONE, 216];

/// `WallID.Sets.CannotBeReplacedByWallSpread` (`WallID.cs:60`):
/// {4, 40, 3, 83, 87, 244, 34}.
const CANNOT_BE_REPLACED: [u16; 7] = [4, 40, 3, 83, 87, 244, 34];

/// `WallID.Sets.WallSpreadStopsAtAir` (`WallID.cs:62`): {63, 62}.
const STOPS_AT_AIR: [u16; 2] = [63, 62];

/// `WorldGen.maxWallOut2` (`WorldGen.cs:4154`: 5000).
const MAX_WALL_OUT2: i32 = 5000;

/// The pass-head solid window (`:17835-17837`): the breakable ice 162 and
/// the wooden spikes 232 read non-solid, the lihzahrd brick 226 solid.
fn solid_cave_walls(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if !t.active() || t.inactive() || t.half_brick() || t.slope() != 0 {
        return false;
    }
    match t.kind {
        162 | 232 => false,
        226 => true,
        190 if !world.tile_solid_190 => false,
        192 if !world.tile_solid_192 => false,
        _ => TILE_SOLID.has(t.kind) && !TILE_SOLID_TOP.has(t.kind),
    }
}

/// The baseline-wall adaptation (`spider_gem_moss.rs::has_real_wall`): a
/// real wall is a non-zero wall that is not one of the baseline terrain
/// walls the port pre-lays (stone 1, sandstone 187, hardened 216). The dirt
/// wall 2 is exempt only above `rock_layer`, where the pre-lay writes it
/// (`terrain.rs::fill_terrain`); below the rock layer the pre-lay writes
/// stone 1, so a wall 2 there is the remix sweep-2 paint
/// (`WorldGen.cs:17930-17931`) and must read as walled, exactly like the C#
/// `tile.wall != 0` tests (`:3310`, `:9539`). Wall 0 is NO wall — it must read
/// as unwalled, exactly like the C# `tile.wall != 0` / `== 0` tests.
fn has_real_wall(world: &World, x: i32, y: i32, rock_layer: f64) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.wall != 0
        && !(BASELINE_WALLS.contains(&t.wall) || (t.wall == WALL_DIRT && (y as f64) < rock_layer))
}

/// `WorldGen.countTiles`/`nextCount` (`WorldGen.cs:9498-9509` / `:9511-9587`) with the
/// `jungle` flag (the third sweep reads `jungle: true` — the wall/lava
/// bails are skipped). The explicit-stack walk mirrors the recursive DFS
/// (left→right→up→down, and only OPEN cells are recorded in the visited set),
/// because the visit order decides which cells fall under `maxTileCount` —
/// it is NOT a free traversal even though the fill carries no RNG (A9-4).
#[derive(Default, Clone, Copy)]
struct CaveCounts {
    tiles: i32,
    shroom: i32,
    lava: i32,
    ice: i32,
    sand: i32,
    rock: i32,
}

fn count_tiles(
    world: &World,
    x: i32,
    y: i32,
    jungle: bool,
    lava_ok: bool,
    max: i32,
    rock_layer: f64,
) -> CaveCounts {
    let mut c = CaveCounts::default();
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut stack = vec![(x, y)];
    while let Some((x, y)) = stack.pop() {
        if c.tiles >= max {
            return c;
        }
        if x <= 1 || y <= 1 || x >= world.width - 1 || y >= world.height - 1 {
            c.tiles = max;
            return c;
        }
        // `nextCount` only dedups cells it RECORDS, and it records only the
        // `!SolidTile` ones (`WorldGen.cs:9577-9579`). The check is still
        // first (`:9523`), so an already-counted OPEN cell returns here — but
        // a solid boundary cell is never inserted, so every open neighbour
        // re-visits it and re-runs the counters, exactly like the recursion
        // (A9-4).
        if seen.contains(&(x, y)) {
            continue;
        }
        let Some(t) = world.tile(x, y) else {
            continue;
        };
        // `:9527-9536` — the living-wood wall and shimmer bails.
        if t.wall == 244 {
            c.tiles = max;
            return c;
        }
        if t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer {
            c.tiles = max;
            return c;
        }
        // `:9537-9557` — the non-jungle wall/lava bails.
        if !jungle {
            if has_real_wall(world, x, y, rock_layer) {
                c.tiles = max;
                return c;
            }
            let lava_here = t.liquid > 0 && t.liquid_kind() == LiquidKind::Lava;
            if lava_here {
                c.lava += 1;
                if !lava_ok {
                    c.tiles = max;
                    return c;
                }
            }
        }
        // `:9558-9576` — the kind counters.
        if t.active() {
            match t.kind {
                70 => c.shroom += 1,
                1 => c.rock += 1,
                147 | 161 => c.ice += 1,
                53 | 396 | 397 => c.sand += 1,
                _ => {}
            }
        }
        // `:9577-9585` — the open-cell expansion. The record lands only here
        // (`CountedTiles.Add` is inside `if (!SolidTile)`); the pushes are
        // reversed so the LIFO pop walks left → right → up → down, the C#
        // recursion's order (`:9581-9584`), keeping the cells under
        // `maxTileCount` / the `tiles` cap in the same order (A9-4).
        if !solid_cave_walls(world, x, y) {
            seen.insert((x, y));
            c.tiles += 1;
            stack.push((x, y + 1));
            stack.push((x, y - 1));
            stack.push((x + 1, y));
            stack.push((x - 1, y));
        }
    }
    c
}

/// `Spread.Wall` (`WorldGen.cs:3283-3341`): the wave-front BFS — the
/// solid/walled cells take the wall only when active and unwalled (no
/// expansion), the open cells take it unconditionally and expand to the
/// four neighbours. The `seen`-skip is a deliberate deviation from the C#
/// duplicate-tolerant pop: the C# does not re-check its hashSet on pop
/// because its `tile.wall = wall` write makes a re-popped cell hit the
/// `tile.wall != 0` arm; the port's baseline-adapted `has_real_wall` reads
/// a painted baseline cell as unwalled again, so a re-pop would re-expand
/// without bound (the inline note in the loop). The wall tests ride the
/// baseline adaptation (the module note).
fn spread_wall(world: &mut World, x: i32, y: i32, wall: u16, rock_layer: f64) {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return;
    }
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut next: Vec<(i32, i32)> = vec![(x, y)];
    while !next.is_empty() {
        let mut list = std::mem::take(&mut next);
        let mut list_idx = 0;
        while list_idx < list.len() {
            let item = list[list_idx];
            list_idx += 1;
            let (px, py) = item;
            if px < 1 || py < 1 || px >= world.width - 1 || py >= world.height - 1 {
                continue;
            }
            // Expand each open cell exactly once. The C# `Spread.Wall`
            // (`WorldGen.cs:3283-3341`) gets this for free: it writes
            // `tile.wall = wall` on the first visit, so the re-pop hits its
            // `tile.wall != 0` test and returns without expanding. The port's
            // wall test is the baseline-wall-adapted `has_real_wall`, which
            // reads the *pre-laid* dirt wall 2 as "no wall" above the rock
            // layer — for the remix dirt/grass sweep (wall 2) a re-popped cell
            // therefore never terminates and re-expands, blowing the
            // wave-front up to hundreds of thousands of duplicate entries (the
            // `dontdigup` abort). Skipping a cell already in `seen` restores
            // the C# one-visit guarantee without changing the written cells.
            if !seen.insert(item) {
                continue;
            }
            let solid = solid_cave_walls(world, px, py);
            let walled = has_real_wall(world, px, py, rock_layer);
            if solid || walled {
                // `:3312-3316` — active + unwalled takes the wall.
                if world.tile(px, py).is_some_and(|t| t.active()) && !walled {
                    if let Some(t) = world.tile_mut(px, py) {
                        t.wall = wall;
                    }
                }
                continue;
            }
            if let Some(t) = world.tile_mut(px, py) {
                t.wall = wall;
            }
            for n in [(px - 1, py), (px + 1, py), (px, py - 1), (px, py + 1)] {
                if !seen.contains(&n) {
                    next.push(n);
                }
            }
        }
    }
}

/// `Spread.Wall2` (`WorldGen.cs:3343-3451`): the budgeted conversion —
/// the same-wall / cannot-be-replaced cells skip, the open cells count
/// against `maxWallOut2` (5000) and expand (the `WallSpreadStopsAtAir`
/// walls also stop at air and expand diagonally +2), the solid active
/// cells take the wall without expanding.
fn spread_wall2(world: &mut World, x: i32, y: i32, wall: u16) {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return;
    }
    let mut num2 = 0;
    let stops_at_air = STOPS_AT_AIR.contains(&wall);
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut next: Vec<(i32, i32)> = vec![(x, y)];
    while !next.is_empty() {
        let mut list = std::mem::take(&mut next);
        let mut list_idx = 0;
        while list_idx < list.len() {
            let item = list[list_idx];
            list_idx += 1;
            let (px, py) = item;
            if px < 1 || py < 1 || px >= world.width - 1 || py >= world.height - 1 {
                continue;
            }
            seen.insert(item);
            let cur_wall = world.tile(px, py).map_or(0, |t| t.wall);
            // `:3372-3375` — the same-wall / protected skip.
            if cur_wall == wall || CANNOT_BE_REPLACED.contains(&cur_wall) {
                continue;
            }
            if !solid_cave_walls(world, px, py) {
                // `:3378-3383` — the stops-at-air gate.
                if stops_at_air && cur_wall == 0 {
                    continue;
                }
                num2 += 1;
                if num2 >= MAX_WALL_OUT2 {
                    continue;
                }
                if let Some(t) = world.tile_mut(px, py) {
                    t.wall = wall;
                }
                for n in [(px - 1, py), (px + 1, py), (px, py - 1), (px, py + 1)] {
                    if !seen.contains(&n) {
                        next.push(n);
                    }
                }
                // `:3411-3443` — the stops-at-air extra ring.
                if stops_at_air {
                    for n in [
                        (px - 1, py - 1),
                        (px + 1, py - 1),
                        (px - 1, py + 1),
                        (px + 1, py + 1),
                        (px - 2, py),
                        (px + 2, py),
                    ] {
                        if !seen.contains(&n) {
                            next.push(n);
                        }
                    }
                }
            } else if world.tile(px, py).is_some_and(|t| t.active()) {
                // `:3445-3448` — the solid active cell takes the wall.
                if let Some(t) = world.tile_mut(px, py) {
                    t.wall = wall;
                }
            }
        }
    }
}

/// The `Cave Walls` pass (`WorldGen.cs:17833-17965`, sweep 1 `:17841-17909`,
/// sweep 2 `:17910-17934`, sweep 3 `:17935-17963`). The skyblock gate
/// (`denyAllGeneration`, `:17838`) lives in the step adapter. Sub-vanilla
/// size guard: a band is skipped only when the C# `Next(min, max)` would be
/// illegal (`min > max`, which `UnifiedRandom.cs:122-125` throws on). A
/// collapsed band (`min == max`) is legal and still consumes a `Sample`
/// (`UnifiedRandom.cs:126-129`, `PassRng::range`), so the guard compares
/// with `<`, not `<=`.
pub(crate) fn pass_cave_walls(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    lava_line: i32,
    remix: bool,
    rng: &mut Rng,
) {
    let band1 = ((world_surface + rock_layer) as i32) / 2;
    if world.width < 400
        || world.height - 220 < band1
        || lava_line < world_surface as i32
        || (remix
            && ((rock_layer as i32) < world_surface as i32 + 25
                || world.height - 350 < rock_layer as i32))
    {
        return;
    }
    let max_tile_count = 1500;
    // `:17841-17909` — sweep 1: the family pick over the counted pockets.
    let attempts = (world.width as f64 * 0.04) as i32;
    for _ in 0..attempts {
        let mut num = 0;
        let mut x = rng.range(200, world.width - 200);
        let mut y = rng.range(band1, world.height - 220);
        if remix {
            y = rng.range(world_surface as i32 + 25, rock_layer as i32);
        }
        let mut c = count_tiles(world, x, y, false, true, max_tile_count, rock_layer);
        while (c.tiles >= max_tile_count || c.tiles < 10) && num < 500 {
            num += 1;
            x = rng.range(200, world.width - 200);
            y = rng.range(band1, world.height - 220);
            if remix {
                y = rng.range(world_surface as i32 + 25, rock_layer as i32);
            }
            c = count_tiles(world, x, y, false, true, max_tile_count, rock_layer);
        }
        if num < 500 {
            // `:17867-17907` — the family ladder over the LAST count.
            let mut num3 = rng.range(0, 2);
            if c.shroom as f64 > c.rock as f64 * 0.75 {
                num3 = 80;
            } else if c.ice > 0 {
                num3 = match num3 {
                    0 => 40,
                    _ => 71,
                };
            } else if c.lava > 0 {
                num3 = 79;
            } else {
                num3 = match rng.range(0, 4) {
                    0 => 59,
                    1 => 61,
                    2 => 170,
                    _ => 171,
                };
            }
            spread_wall(world, x, y, num3 as u16, rock_layer);
        }
    }
    // `:17910-17934` — sweep 2 (remix only): the dirt/grass walls over the
    // clean deep pockets.
    if remix {
        for _ in 0..attempts {
            let mut num4 = 0;
            let mut x2 = rng.range(200, world.width - 200);
            let mut y2 = rng.range(rock_layer as i32, world.height - 350);
            let mut c = count_tiles(world, x2, y2, false, true, max_tile_count, rock_layer);
            while (c.tiles >= max_tile_count || c.tiles < 10) && num4 < 500 {
                num4 += 1;
                x2 = rng.range(200, world.width - 200);
                y2 = rng.range(rock_layer as i32, world.height - 350);
                c = count_tiles(world, x2, y2, false, true, max_tile_count, rock_layer);
            }
            if num4 < 500 && c.ice == 0 && c.lava == 0 && c.sand == 0 {
                let wall = if rng.range(0, 2) != 0 { 63 } else { 2 };
                spread_wall(world, x2, y2, wall, rock_layer);
            }
        }
    }
    // `:17935-17963` — sweep 3: the jungle-wall pockets take the mud wall
    // through Spread.Wall2 (the wallHouse/244 re-draw gate).
    let num6 = world.width as f64 * 0.02;
    let mut k = 0;
    while (k as f64) < num6 {
        k += 1;
        let mut num7 = 0;
        let mut num8 = rng.range(200, world.width - 200);
        let mut num9 = rng.range(world_surface as i32, lava_line);
        let mut num10 = 0;
        if world.tile(num8, num9).is_some_and(|t| t.wall == 64) {
            num10 = count_tiles(world, num8, num9, true, false, max_tile_count, rock_layer).tiles;
        }
        while (num10 >= max_tile_count || num10 < 10) && num7 < 1000 {
            num7 += 1;
            num8 = rng.range(200, world.width - 200);
            num9 = rng.range(world_surface as i32, lava_line);
            let wall = world.tile(num8, num9).map_or(0, |t| t.wall);
            // `:17954-17956` — the wallHouse/244 gate keeps num10 as-is.
            if !crate::edit::wall_house(wall) && wall != 244 {
                num10 = if wall == 64 {
                    count_tiles(world, num8, num9, true, false, max_tile_count, rock_layer).tiles
                } else {
                    0
                };
            }
        }
        if num7 < 1000 {
            spread_wall2(world, num8, num9, 15);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    /// A stone world with a 12×10 air pocket (rows 61-70, cols 10-21).
    /// Underground cells carry the baseline stone wall 1 (the port's
    /// terrain pre-lay — `carve_caves` keeps the wall), so the pocket
    /// counts clean under the baseline-wall adaptation.
    fn pocket_world() -> World {
        let mut world = World::new("cw".into(), 600, 500);
        for y in 0..500 {
            for x in 0..600 {
                let i = world.index(x, y);
                world.tiles[i].kind = 1;
                world.tiles[i].flags |= FLAG_ACTIVE;
                world.tiles[i].wall = 1; // the baseline stone wall
            }
        }
        for y in 61..71 {
            for x in 10..22 {
                let i = world.index(x, y);
                world.tiles[i].flags &= !FLAG_ACTIVE;
                // The cave air keeps the baseline wall (the carve).
            }
        }
        world
    }

    #[test]
    fn count_tiles_measures_the_clean_pocket() {
        let world = pocket_world();
        let c = count_tiles(&world, 15, 65, false, true, 1500, 200.0);
        assert_eq!(c.tiles, 120, "the 12×10 pocket");
        assert!(c.rock > 0, "the stone rim counts");
    }

    #[test]
    fn count_tiles_bails_on_a_real_wall() {
        let mut world = pocket_world();
        let i = world.index(15, 65);
        world.tiles[i].wall = 62; // the spider wall — a real wall
        let c = count_tiles(&world, 15, 65, false, true, 1500, 200.0);
        assert_eq!(c.tiles, 1500, "the wall bails the count");
        // The jungle reading skips the wall bail.
        let cj = count_tiles(&world, 15, 65, true, false, 1500, 200.0);
        assert!(cj.tiles < 1500, "jungle: true ignores the wall");
    }

    /// The remix sweep 2 paints wall 2 on its pockets BELOW the rock layer
    /// (`WorldGen.cs:17930-17931`), where the terrain pre-lay had written
    /// stone 1 — the C# `tile.wall != 0` bail (`:9539`) reads the paint as
    /// walled, so a later count must NOT report the pocket clean again.
    #[test]
    fn count_tiles_bails_on_a_sweep_two_dirt_wall_below_the_rock_layer() {
        let mut world = pocket_world();
        let i = world.index(15, 65);
        world.tiles[i].wall = 2; // the sweep-2 dirt paint
        let c = count_tiles(&world, 15, 65, false, true, 1500, 40.0);
        assert_eq!(c.tiles, 1500, "the painted dirt wall bails the count");
        // Above the rock layer wall 2 IS the pre-lay (the dirt band,
        // `terrain.rs::fill_terrain`) — still "no wall" for the count.
        let c2 = count_tiles(&world, 15, 65, false, true, 1500, 200.0);
        assert!(c2.tiles < 1500, "the pre-laid dirt band reads unwalled");
    }

    /// `Spread.Wall`'s solid/walled arm (`WorldGen.cs:3310-3316`): an active
    /// rim carrying the sweep-2 dirt paint (below the rock layer) keeps it —
    /// the C# `tile.wall != 0` test bails instead of repainting 2 -> 63.
    #[test]
    fn spread_wall_protects_a_sweep_two_dirt_rim_below_the_rock_layer() {
        let mut world = pocket_world();
        let rim = world.index(9, 65);
        world.tiles[rim].wall = 2; // the sweep-2 dirt paint
        spread_wall(&mut world, 15, 65, 63, 40.0);
        assert_eq!(world.tiles[rim].wall, 2, "the painted dirt wall protects the rim");
    }

    #[test]
    fn spread_wall_paints_the_pocket_and_the_active_rim() {
        // A REAL wall (not one of the port's baseline terrain walls) on the
        // active rim cell protects it — the C# `tile.wall != 0` arm.
        let mut world = pocket_world();
        let rim = world.index(9, 65);
        world.tiles[rim].wall = 62;
        spread_wall(&mut world, 15, 65, 59, 200.0);
        // The open cells take the wall.
        assert_eq!(world.tile(15, 65).unwrap().wall, 59);
        assert_eq!(world.tile(9, 65).unwrap().wall, 62, "the real wall keeps its wall");
        // The port's baseline stone wall (1) stands in for the C# zero wall,
        // so an active rim carrying only the baseline takes the spread wall
        // (the documented adaptation, module header).
        let mut world2 = pocket_world();
        spread_wall(&mut world2, 15, 65, 59, 200.0);
        assert_eq!(world2.tile(9, 65).unwrap().wall, 59, "the baseline rim takes it");
        // A fresh world for the wall-0 arm: a spread leaves every open cell
        // paved with a REAL wall, so a second spread on the same world could
        // not reach the rim (the wave stops at the first walled cell).
        let mut world3 = pocket_world();
        let u = world3.index(22, 65);
        world3.tiles[u].wall = 0;
        spread_wall(&mut world3, 15, 65, 61, 200.0);
        assert_eq!(world3.tiles[u].wall, 61, "the unwalled active cell takes it");
        // A walled solid rim cell keeps its wall.
        let mut world4 = pocket_world();
        let i = world4.index(22, 65);
        world4.tiles[i].wall = 62;
        spread_wall(&mut world4, 15, 65, 61, 200.0);
        assert_eq!(world4.tiles[i].wall, 62, "the real wall survives");
    }

    #[test]
    fn spread_wall2_converts_the_jungle_wall() {
        let mut world = pocket_world();
        for y in 61..71 {
            for x in 10..22 {
                let i = world.index(x, y);
                world.tiles[i].wall = 64;
            }
        }
        spread_wall2(&mut world, 15, 65, 15);
        assert_eq!(world.tile(15, 65).unwrap().wall, 15);
        assert_eq!(world.tile(10, 61).unwrap().wall, 15);
    }

    #[test]
    fn spread_wall2_protects_the_unreplaceable_walls() {
        let mut world = pocket_world();
        let i = world.index(15, 65);
        world.tiles[i].wall = 87; // the lihzahrd wall — protected
        spread_wall2(&mut world, 15, 65, 15);
        assert_eq!(world.tiles[i].wall, 87, "the protected wall survives");
    }

    #[test]
    fn cave_walls_pass_is_deterministic_for_a_seed() {
        let base = pocket_world();
        let mut a = base.clone();
        let mut b = base.clone();
        pass_cave_walls(&mut a, 20.0, 200.0, 300, false, &mut Rng(42));
        pass_cave_walls(&mut b, 20.0, 200.0, 300, false, &mut Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b");
    }

    #[test]
    fn cave_walls_size_guard_draws_nothing() {
        let mut world = World::new("tiny".into(), 100, 100);
        let mut rng = Rng(0x5EED);
        pass_cave_walls(&mut world, 20.0, 50.0, 80, false, &mut rng);
        assert_eq!(rng.0, Rng(0x5EED).0, "the size guard draws nothing");
    }
}
