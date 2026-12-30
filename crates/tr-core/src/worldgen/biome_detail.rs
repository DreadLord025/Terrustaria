//! The biome-detail passes — the compact ports of the `GenPassNameID`
//! decorators (`WorldGen.cs`): the fragile ice over the ice-biome water
//! (`FragileIceOverIceBiomeWater` `:16770-16799`), the underground jungle
//! trees (`UndergroundJungleTrees` `:17966-17984` + `GrowUndergroundTree`
//! `:31152-31602`), the wet surface jungle (`SurfaceWaterInJungle`
//! `:15898-15921`), the jungle arms of the plants pass
//! (`GlowingMushroomPlantsUndergroundAndJunglePlants` `:20284-20326`), the
//! detritus sweep (`JunglePlantsPart2` `:20327-20354`) and the jungle
//! mud-wall conversion (`DirtWallsIntoMudWallsInJungle…` `:20980-21034`).
//!
//! Tiles (`TileID.cs`): the vines 52, the jungle vines 62, the jungle plants
//! 61, the jungle thorns 69, the glowing mushroom 71, the mushroom vines 528,
//! the ice 161, the lihzahrd brick 226, the plant detritus 233. The
//! underground jungle "canopy" is regular tile-5 tree frames on the 22 px
//! trunk grid (`tree.rs`) — the kind-6 "`TreeBranches`" the pre-M5 port wrote
//! does not exist in the decompile (the ORES-1 finding; `mod.rs`'s ore-pair
//! test carried a wall filter only because of it).
//!
//! Deviations (ANALYSIS "Biome detail passes (M1.4-WGEN-3)", Phase 7 rows):
//! the mushroom half of the plants pass stays shape-level (M5-BIOME-2's row).

use super::biomes::{TILE_JUNGLE_GRASS, TILE_MUSHROOM_GRASS};
use super::Rng;
use super::TILE_GRASS;
use crate::tile::{
    FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK, FLAG_INACTIVE, FLAG_LIQUID_HONEY,
    FLAG_LIQUID_LAVA, FLAG_LIQUID_SHIMMER, Tile,
};
use crate::tiledata::{SET_BOULDERS, TILE_SOLID_TOP};
use crate::world::World;

pub(crate) const TILE_VINES: u16 = 52;
pub(crate) const TILE_JUNGLE_VINES: u16 = 62;
pub(crate) const TILE_JUNGLE_PLANTS: u16 = 61;
pub(crate) const TILE_GLOWING_MUSHROOM: u16 = 71;
pub(crate) const TILE_ICE: u16 = 161;

/// The tile/wall ids the M5-BIOME phase-5 passes write (`TileID.cs` /
/// `WallID.cs`).
const TILE_TREE: u16 = 5; // TileID.Trees (TileID.cs:447)
const TILE_JUNGLE_THORNS: u16 = 69; // TileID.JungleThorns (TileID.cs:575)
const TILE_JUNGLE_PLANTS2: u16 = 74; // TileID.JunglePlants2 (TileID.cs:585)
const TILE_LIHZAHRD_BRICK: u16 = 226; // TileID.LihzahrdBrick (TileID.cs:889)
const TILE_PLANT_DETRITUS: u16 = 233; // TileID.PlantDetritus (TileID.cs:903)
const WALL_DIRT: u16 = 2; // WallID.DirtUnsafe (WallID.cs:73)
const WALL_MUD_UNSAFE: u16 = 15; // WallID.MudUnsafe (WallID.cs:99)
const WALL_CAVE6_UNSAFE: u16 = 59; // WallID.Cave6Unsafe (WallID.cs:187)

fn active_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `Tile.nactive()` — active and not wired-inactive.
fn nactive(t: &Tile) -> bool {
    t.active() && (t.flags & FLAG_INACTIVE) == 0
}

/// The breakable-ice shelf over the ice-biome water
/// (`FragileIceOverIceBiomeWater` `:16770-16799` + `MakeWateryIceThing`
/// `:80976-81022`): every still-water cell is capped with tile 162 where the
/// column bottoms out on snow/ice. Vanilla *creates* the 162 roof (it never
/// deletes the existing 161 sheet), and the pass itself draws no RNG.
///
/// F12: the two seed hooks run in `step_fragile_ice` (the C# calls
/// `NotTheBees()` under `notTheBees` and re-runs `SecretSeed.DoWorldIsFrozen()`
/// under `worldIsFrozen`, zeroing the scan start, `:16774-16784`); `y0` is the
/// C# `num` (0 when the frozen hook fired). `remix` keeps lava columns
/// eligible (`Main.remixWorld` in the inner guard, `:80978`). The pass-tail
/// `Main.tileSolid[226] = false` / `[162] = false` poke (`:16796-16797`)
/// leaves 226/162 non-solid until the `:17090-17091` restore; the port keeps
/// the generated `TILE_SOLID` table static and models the window per
/// downstream pass (`wall_variety.rs`, `statues.rs`, `structures.rs`
/// `ice_solid`). The `ExposedGems` 162-non-solid window (set `:17827`/
/// `:17835`, restored `:21065`) is not yet modelled in
/// [`pass_exposed_gems`] (c29933).
pub(crate) fn pass_fragile_ice(world: &mut World, y0: i32, remix: bool) {
    let y1 = world.height - 100;
    for x in 10..world.width - 10 {
        for y in y0..y1 {
            let Some(t) = world.tile(x, y) else {
                continue;
            };
            // `:16790` — a liquid cell, lava only in the remix world.
            if t.liquid == 0 || t.active() || (!remix && (t.flags & FLAG_LIQUID_LAVA) != 0) {
                continue;
            }
            make_watery_ice_thing(world, x, y);
        }
    }
}

/// `WorldGen.MakeWateryIceThing` (`WorldGen.cs:80976-81022`): walk down to the
/// ice/snow floor, walk back up to the top liquid row, then cap the still-water
/// column with breakable ice 162 in both directions. No RNG.
fn make_watery_ice_thing(world: &mut World, i: i32, j: i32) {
    // `!InWorld(i, j, 1) || liquid <= 0 || active || (lava && !remix)`.
    if i < 1 || i >= world.width - 1 || j < 1 || j >= world.height - 1 {
        return;
    }
    if world.tile(i, j).is_none_or(|t| t.liquid == 0 || t.active()) {
        return;
    }
    // Walk DOWN to the first active tile (`:80982-80990`).
    let mut num = j;
    loop {
        match world.tile(i, num) {
            Some(t) if !t.active() && t.liquid > 0 => {}
            _ => break,
        }
        num += 1;
        if num > world.height - 50 {
            return;
        }
    }
    // The floor must be snow (147) or ice (161/200/163/164) (`:80991`).
    let Some(floor) = world.tile(i, num) else {
        return;
    };
    if !floor.active() || !matches!(floor.kind, 147 | TILE_ICE | 200 | 163 | 164) {
        return;
    }
    // Walk back UP through the liquid to the top of the column (`:80995-81003`).
    num -= 1;
    loop {
        match world.tile(i, num) {
            Some(t) if t.liquid > 0 => {}
            _ => break,
        }
        num -= 1;
        if num < 10 {
            return;
        }
    }
    if world.tile(i, num).is_some_and(|t| t.active()) {
        return;
    }
    num += 1;
    if world.tile(i, num).is_some_and(|t| t.active()) {
        return;
    }
    // Cap to the LEFT (`:81011-81016`), then to the RIGHT (`:81017-81020`).
    let mut num2 = i;
    while num2 >= 1 && num2 < world.width - 1 {
        let Some(t) = world.tile(num2, num) else {
            break;
        };
        let Some(above) = world.tile(num2, num - 1) else {
            break;
        };
        let Some(left) = world.tile(num2 - 1, num) else {
            break;
        };
        if t.active()
            || t.liquid == 0
            || above.liquid != 0
            || above.active()
            || left.half_brick()
        {
            break;
        }
        place_breakable_ice(world, num2, num);
        num2 -= 1;
    }
    let mut num2 = i + 1;
    while num2 >= 1 && num2 < world.width - 1 {
        let Some(t) = world.tile(num2, num) else {
            break;
        };
        let Some(above) = world.tile(num2, num - 1) else {
            break;
        };
        let Some(right) = world.tile(num2 + 1, num) else {
            break;
        };
        if t.active()
            || t.liquid == 0
            || above.liquid != 0
            || above.active()
            || right.half_brick()
        {
            break;
        }
        place_breakable_ice(world, num2, num);
        num2 += 1;
    }
}

/// `WorldGen.PlaceTile(num2, num, 162, mute: true)` (`:81014`/`:81019`) → the
/// default arm (`:60832-60833`): the pre-dispatch
/// `Tile.Clear(Tile | TilePaint | Slope)` on the inactive cell (`:60070-60073`)
/// leaves `FLAG_INACTIVE` (the C# `inActive` bit) and the wall/liquid/wiring
/// alone, then `active(true); type = 162`. `SquareTileFrame(162)` is the
/// runtime framer's job (the same convention as the micro-biome `SetTile(162)`
/// writes). No RNG.
fn place_breakable_ice(world: &mut World, x: i32, y: i32) {
    if world.tile(x, y).is_none() {
        return;
    }
    super::ocean::clear_place_tile_target(world, x, y);
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.kind = 162;
    t.flags |= FLAG_ACTIVE;
}

// --- the underground jungle trees --------------------------------------------

/// `WorldGen.EmptyTileCheck` (`WorldGen.cs:31756-31844`), the full port:
/// bounds fail first; per tile only active tiles matter; `ignoreID −1`
/// rejects everything, `11`/`71` reject every other kind, and a
/// `CommonSapling` ignore-id (`TileID.cs:173` — {20, 590, 595, 615})
/// tolerates the sapling set plus the hardcoded plant list (`:31810-31839`).
/// A non-sapling ignore-id other than 11/71 leaves `flag` false and the
/// body falls through per tile — the decompile's own (lax) shape, ported
/// verbatim. `growth.rs`'s `empty_tile_check` only exempts the ignore kind
/// itself, which is the wrong semantics for the underground trees
/// (the phase discovery Gap 2; the Decision-#13 local-slice precedent).
pub(crate) fn empty_tile_check(
    world: &World,
    start_x: i32,
    end_x: i32,
    start_y: i32,
    end_y: i32,
    ignore_id: i32,
) -> bool {
    if start_x < 0 || end_x >= world.width as i32 || start_y < 0 || end_y >= world.height as i32 {
        return false;
    }
    // `flag = ignoreID != -1 && CommonSapling[ignoreID]` (`:31774-31778`).
    let sapling_ignore = matches!(ignore_id, 20 | 590 | 595 | 615);
    for x in start_x..=end_x {
        for y in start_y..=end_y {
            let Some(t) = world.tile(x, y) else {
                continue;
            };
            if !t.active() {
                continue;
            }
            match ignore_id {
                -1 => return false,
                11 | 71 => {
                    if t.kind as i32 != ignore_id {
                        return false;
                    }
                    continue;
                }
                _ => {}
            }
            if sapling_ignore && !matches!(t.kind, 20 | 590 | 595 | 615) {
                // The plant exemption switch (`:31810-31839`).
                if matches!(
                    t.kind,
                    3 | 24 | 32 | 61 | 62 | 69 | 71 | 73 | 74 | 82 | 83 | 84 | 110 | 113 | 184
                        | 201 | 233 | 352 | 485 | 529 | 530 | 637 | 655
                ) {
                    continue;
                }
                return false;
            }
        }
    }
    true
}

/// The underground jungle trees (`UndergroundJungleTrees`,
/// `WorldGen.cs:17966-17984`): every tile in `[worldSurface − 1,
/// maxTilesY − 350)` rolls `Next(10)` and grows a tree on jungle grass —
/// the full sweep, not the old span-restricted approximation (vanilla gates
/// on the anchor tile, so the sweep reaches only where 60 exists). The
/// `Main.tileSolid[379] = true` restore (`:17970`, Bubble, `TileID.cs:1195`)
/// matches the boot `TILE_SOLID` slot and has no consumer in this pass
/// (`GrowUndergroundTree` never queries solidity). In a drunk world the roll
/// still happens (`:17977` `Next(10) == 0 || drunkWorldGen` — `Next(10)` is
/// the left operand, so it advances `genRand` unconditionally); only the
/// *test* is short-circuited, so every tile grows a tree but the stream is
/// unchanged.
/// Vanilla re-seeds every pass (`WorldGenerator.cs:497`); the port draws from
/// `pass_rng("Jungle Trees")`.
pub(crate) fn pass_underground_jungle_trees(world: &mut World, world_surface: f64, rng: &mut Rng) {
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    for i in 0..world.width {
        for j in (world_surface as i32 - 1)..(world.height - 350) {
            // The draw is unconditional (`:17977`): `Next(10) == 0 || drunk`.
            let roll = rng.range(0, 10);
            if roll != 0 && !drunk {
                continue;
            }
            grow_underground_tree(world, i, j, rng, 0);
        }
    }
}

/// `WorldGen.GrowUndergroundTree` (`WorldGen.cs:31152-31602`): tile-5
/// trunks, roots and branch markers on the 22 px tree grid — the frame
/// table, the duplicate-branch re-roll, the neighbour-driven base
/// orientation and the `Next(8)` canopy fork (`:31559`) are verbatim. The
/// tile writes mutate the stored fields (the wall/liquid behind the cave tree
/// survive, as in vanilla). The closing
/// `RangeFrame(i - 2, y - num2 - 1, i + 2, y + 1)` (`:31597`) is ported as
/// [`crate::framing::reframe_rect`] — the full rectangle `TileFrame` +
/// `Framing.WallFrame` walk (`:81909-81922`), which reaches
/// `TileFrameImportant`'s case 5 → `CheckTree` (`:87470-87472`, tile 5 is
/// frame-important, `Main.cs:7922`).
fn grow_underground_tree(world: &mut World, i: i32, y: i32, rng: &mut Rng, tree_height_addon: i32) {
    // The anchor gate (`:31154`): tile 60, nactive, no half-brick/slope, and
    // at least one horizontal neighbour also 60.
    let Some(anchor) = world.tile(i, y) else {
        return;
    };
    if anchor.kind != TILE_JUNGLE_GRASS || !nactive(anchor) || anchor.half_brick() || anchor.slope() != 0
    {
        return;
    }
    let neighbour = |dx: i32| {
        world
            .tile(i + dx, y)
            .is_some_and(|t| t.active() && t.kind == TILE_JUNGLE_GRASS)
    };
    if !neighbour(-1) && !neighbour(1) {
        return;
    }
    // The height draws (`:31159-31164`): `num2 = Next(5, 15) + addon`, the
    // canvas `num3 = num2 + 2` (+5 more on tile 60 — always the anchor here;
    // the C# re-checks the type).
    let height = rng.range(5, 15) + tree_height_addon;
    let mut canvas = height + 2;
    if anchor.kind == TILE_JUNGLE_GRASS {
        canvas += 5;
    }
    // `EmptyTileCheck(i - 1, i + 1, y - num3, y - 1, 20)` (`:31165`).
    if !empty_tile_check(world, i - 1, i + 1, y - canvas, y - 1, 20) {
        return;
    }
    // The trunk loop (`:31172-31420`): per row the variant `num4 = Next(3)`,
    // the style `num5 = Next(10)` (top/bottom rows forced 0; a branch style
    // may not repeat the previous row's side), then the frame table, then the
    // branch tiles with their own two draws.
    let mut left_last = false;
    let mut right_last = false;
    for j in (y - height)..y {
        let mut num4 = rng.range(0, 3) as i16;
        let mut num5 = rng.range(0, 10);
        if j == y - 1 || j == y - height {
            num5 = 0;
        }
        while ((num5 == 5 || num5 == 7) && left_last) || ((num5 == 6 || num5 == 7) && right_last) {
            num5 = rng.range(0, 10);
        }
        left_last = false;
        right_last = false;
        if num5 == 5 || num5 == 7 {
            left_last = true;
        }
        if num5 == 6 || num5 == 7 {
            right_last = true;
        }
        let dy = num4 * 22;
        let (fx, fy) = match num5 {
            1 => (0, 66 + dy),
            2 => (22, dy),
            3 => (44, 66 + dy),
            4 => (22, 66 + dy),
            5 => (88, dy),
            6 => (66, 66 + dy),
            7 => (110, 66 + dy),
            _ => (0, dy),
        };
        place_tree_tile(world, i, j, fx, fy);
        // The left branch (`:31335-31376`).
        if num5 == 5 || num5 == 7 {
            let num4 = rng.range(0, 3) as i16;
            if rng.range(0, 3) < 2 {
                place_tree_tile(world, i - 1, j, 44, 198 + num4 * 22);
            } else {
                place_tree_tile(world, i - 1, j, 66, num4 * 22);
            }
        }
        // The right branch (`:31377-31419`).
        if num5 == 6 || num5 == 7 {
            let num4 = rng.range(0, 3) as i16;
            if rng.range(0, 3) < 2 {
                place_tree_tile(world, i + 1, j, 66, 198 + num4 * 22);
            } else {
                place_tree_tile(world, i + 1, j, 88, 66 + num4 * 22);
            }
        }
    }
    // The base/root orientation (`:31421-31558`): `num6 = Next(3)` remapped
    // by the grassy neighbours (dirt 2 / corrupt grass 23 / jungle grass 60 /
    // grass 109 / snow 147), then the roots and the base row.
    let mut num6 = rng.range(0, 3);
    let grassy = |dx: i32| {
        world.tile(i + dx, y).is_some_and(|t| {
            nactive(t) && !t.half_brick() && t.slope() == 0 && matches!(t.kind, 2 | 23 | 60 | 109 | 147)
        })
    };
    let flag3 = grassy(-1);
    let flag4 = grassy(1);
    if !flag3 {
        if num6 == 0 {
            num6 = 2;
        }
        if num6 == 1 {
            num6 = 3;
        }
    }
    if !flag4 {
        if num6 == 0 {
            num6 = 1;
        }
        if num6 == 2 {
            num6 = 3;
        }
    }
    if flag3 && !flag4 {
        num6 = 2;
    }
    if flag4 && !flag3 {
        num6 = 1;
    }
    if num6 == 0 || num6 == 1 {
        let num4 = rng.range(0, 3) as i16;
        place_tree_tile(world, i + 1, y - 1, 22, 132 + num4 * 22);
    }
    if num6 == 0 || num6 == 2 {
        let num4 = rng.range(0, 3) as i16;
        place_tree_tile(world, i - 1, y - 1, 44, 132 + num4 * 22);
    }
    let num4 = rng.range(0, 3) as i16;
    match num6 {
        0 => place_tree_tile(world, i, y - 1, 88, 132 + num4 * 22),
        1 => place_tree_tile(world, i, y - 1, 0, 132 + num4 * 22),
        2 => place_tree_tile(world, i, y - 1, 66, 132 + num4 * 22),
        _ => {} // num6 3: no grassy neighbour — the base keeps its trunk frame
    }
    // The top-row rewrite (`:31559-31596`): 7/8 keep the canopy marker
    // (frameX 22), 1/8 the plain trunk art (frameX 0) — the jungle tree's
    // "small" variant. There are no leaf tiles anywhere in the pass.
    let canopy = rng.range(0, 8) != 0;
    let num4 = rng.range(0, 3) as i16;
    place_tree_tile(
        world,
        i,
        y - height,
        if canopy { 22 } else { 0 },
        198 + num4 * 22,
    );
    // Tile 5 is frame-important (`Main.cs:7922`): make sure the flag table
    // carries it so the closing RangeFrame keeps the frames just written.
    if world.frame_important.len() <= 5 {
        world.frame_important.resize(crate::tiledata::TILE_COUNT, false);
    }
    world.frame_important[5] = true;
    // `RangeFrame(i - 2, y - num2 - 1, i + 2, y + 1)` (`:31597`, `:81909-81922`)
    // walks `[startX - 1 ..= endX + 1] x [startY - 1 ..= endY + 1]` calling
    // `TileFrame` + `Framing.WallFrame` (resetFrame false).
    crate::framing::reframe_rect(world, i - 3, y - height - 2, i + 3, y + 2, false);
}

/// The tree-tile write (`Main.tile[x, y].active(true); .type = 5;
/// .frameX = …; .frameY = …`): a field mutation, not a replace — the
/// background wall and the liquid behind the cave tree survive, as in
/// vanilla. The writes sit inside the `EmptyTileCheck` canvas (or overwrite
/// the branch cells the C# also overwrites unchecked), so the bounds guard
/// is defensive only.
fn place_tree_tile(world: &mut World, x: i32, y: i32, frame_x: i16, frame_y: i16) {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return;
    }
    let idx = world.index(x, y);
    let t = &mut world.tiles[idx];
    t.kind = TILE_TREE;
    t.frame_x = frame_x;
    t.frame_y = frame_y;
    t.flags |= FLAG_ACTIVE;
}

// --- the wet surface jungle ---------------------------------------------------

/// The wet surface jungle (`SurfaceWaterInJungle` "Wet Jungle",
/// `WorldGen.cs:15898-15921`): no RNG — per column, scanning down from
/// `GenVars.worldSurfaceLow` while `j < worldSurface − 1.0`, the first
/// active tile breaks the scan; on jungle grass the two tiles above fill
/// with water (`liquid = 255`, `liquidType(0)` = clear the lava/honey/
/// shimmer bits).
///
/// The `!SecretSeed.noSurface.Enabled` gate (`WorldGen.cs:15900`, A6-5)
/// lives in the caller (`pipeline::step_wet_jungle`) — this body is the
/// ungated inner loop.
pub(crate) fn pass_wet_jungle(world: &mut World, world_surface_low: f64, world_surface: f64) {
    for i in 0..world.width {
        let mut j = world_surface_low as i32;
        while (j as f64) < world_surface - 1.0 {
            let Some(t) = world.tile(i, j) else {
                break;
            };
            if t.active() {
                if t.kind == TILE_JUNGLE_GRASS {
                    for dy in 1..=2 {
                        let idx = world.index(i, j - dy);
                        let t = &mut world.tiles[idx];
                        t.liquid = 255;
                        t.flags &= !(FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER);
                    }
                }
                break;
            }
            j += 1;
        }
    }
}

// --- the jungle plant arms ----------------------------------------------------

/// The glowing-mushroom and jungle plants
/// (`GlowingMushroomPlantsUndergroundAndJunglePlants`, `:20284-20326`): the
/// tile-70 mushroom arm is verbatim (W4-g42 G5) — the triple
/// `TryGrowingTreeByType(5, i, j)` retry (each gated on the above-cell still
/// free) then `PlaceTile(i, j-1, 71, mute: true)`; the jungle arms are
/// faithful — tile 60 grows plant 61 on every free cell, tile 226 (the temple
/// brick) draws `Next(5)` against the `TooManyJunglePlantsNearby` density
/// gate (`:20317`). The `PlaceTile(…, 61)` internals draw too
/// (`:59581-59625`); the pass runs on its own
/// `pass_rng("Glowing Mushrooms and Jungle Plants")`.
pub(crate) fn pass_mushroom_and_jungle_plants(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    rng: &mut Rng,
) {
    for i in 5..world.width - 5 {
        for j in 5..world.height - 5 {
            let Some(t) = world.tile(i, j) else {
                continue;
            };
            if !t.active() {
                continue;
            }
            let kind = t.kind; // copied — the arms below mutate (i, j − 1) only
            let above_active = active_at(world, i, j - 1);
            if j >= world_surface as i32 && kind == TILE_MUSHROOM_GRASS && !above_active {
                // `:20133-20147`: the triple tree retry, each gated on the
                // above-cell still free, then the glowing-mushroom plant.
                // `TryGrowingTreeByType(5)` → `GrowTree` (the tile-5 trunk on
                // the mushroom grass — the giant "tree" the old shape-level
                // arm never grew).
                crate::growth::try_growing_tree_by_type(world, 5, i, j, rng);
                if !active_at(world, i, j - 1) {
                    crate::growth::try_growing_tree_by_type(world, 5, i, j, rng);
                    if !active_at(world, i, j - 1) {
                        crate::growth::try_growing_tree_by_type(world, 5, i, j, rng);
                        if !active_at(world, i, j - 1) {
                            place_tile_glowing_mushroom(world, i, j - 1, world_surface, rng);
                        }
                    }
                }
            }
            // The second empty check re-read the tile (`:20149`) — the
            // mushroom arm may have filled the cell above.
            if active_at(world, i, j - 1) {
                continue;
            }
            if kind == TILE_JUNGLE_GRASS {
                // `:20151-20154`.
                place_tile_jungle_plant(world, i, j - 1, rock_layer, world_surface, rng);
            } else if kind == TILE_LIHZAHRD_BRICK
                && rng.range(0, 5) == 0
                && !too_many_jungle_plants_nearby(world, i, j - 1, 2)
            {
                // `:20155-20158`.
                place_tile_jungle_plant(world, i, j - 1, rock_layer, world_surface, rng);
            }
        }
    }
}

/// `WorldGen.PlaceTile`'s type-71 arm (`WorldGen.cs:60248-60276`) — the
/// glowing-mushroom plant the plants pass places on a free mushroom-grass
/// cell. The below-gate (`:60250`) skips every draw when it fails. The
/// cattail branch (`:60252-60268`) runs above `Main.worldSurface`: C# calls
/// `PlaceCatTail` (`:60255`) and, for an in-world point (`:60257`), draws
/// `genRand.Next(14)` (`:60261`) and that many `GrowCatTail` (`:60264`)
/// climbs before `SquareTileFrame` (`:60266`). A refused point (`(-1,-1)`)
/// falls to the plain arm (`:60269-60274`): `active/type/frameX =
/// Next(5) * 18`. The outer `PlaceTile` gate (`Collision.EmptyTile ||
/// !tileSolid[71]`, `:59970`) always passes for the non-solid 71 on a free
/// cell (no players/NPCs at gen time).
fn place_tile_glowing_mushroom(world: &mut World, i: i32, j: i32, world_surface: f64, rng: &mut Rng) {
    // `PlaceTile` top (`:60070-60073`): `Tile.Clear(Tile | TilePaint |
    // Slope)` on the inactive target before the type dispatch.
    if world.tile(i, j).is_some_and(|t| !t.active()) {
        super::ocean::clear_place_tile_target(world, i, j);
    }
    // The below-gate (`:60250`).
    let below_ok = j + 1 < world.height
        && world.tile(i, j + 1).is_some_and(|t| {
            t.active() && t.slope() == 0 && !t.half_brick() && t.kind == TILE_MUSHROOM_GRASS
        });
    if !below_ok {
        return;
    }
    // `:60252-60268`: above the surface the cattail runs first; an in-world
    // point takes the `Next(14)` climb ladder and returns.
    if j as f64 > world_surface {
        let (px, py) = crate::worldgen::ocean::place_cat_tail(world, i, j, rng);
        if px >= 0 && py >= 0 && px < world.width && py < world.height {
            let num4 = rng.range(0, 14);
            for _ in 0..num4 {
                crate::worldgen::ocean::grow_cat_tail_gen(world, px, py, rng);
            }
            crate::edit::square_tile_frame_gen_worldgen(world, px, py, &mut rng.0);
            return;
        }
    }
    // The plain arm (`:60269-60274`).
    let fx = (rng.range(0, 5) * 18) as i16;
    let idx = world.index(i, j);
    let t = &mut world.tiles[idx];
    t.flags |= FLAG_ACTIVE;
    t.kind = TILE_GLOWING_MUSHROOM;
    t.frame_x = fx;
}

/// `WorldGen.PlaceTile`'s type-61 arm (`WorldGen.cs:59581-59625`) — the
/// placement behind both jungle arms of the plants pass. The below-gate
/// (active, no slope/half-brick, 60 or 226) skips every draw when it fails;
/// otherwise `Next(16)`, `Next(60)` and `Next(230)` always draw (the `&
/// flag2` conjunctions and left-operand `&&`s still evaluate their left
/// sides), then `Next(15)`, then the taken arm's tail draws. The rare
/// `Next(16)==0 && j > worldSurface && !flag` arm places jungle thorns 69 and
/// calls `SquareTileFrame(i, j)` (`:60193`) on the pass stream; the bloom
/// frames 144/162 need `j > rockLayer` (`flag2`), which the temple brick never
/// gets.
fn place_tile_jungle_plant(
    world: &mut World,
    i: i32,
    j: i32,
    rock_layer: f64,
    world_surface: f64,
    rng: &mut Rng,
) {
    // `PlaceTile` top (`:60070-60073`): `Tile.Clear(Tile | TilePaint |
    // Slope)` on the inactive target before the type dispatch.
    if world.tile(i, j).is_some_and(|t| !t.active()) {
        super::ocean::clear_place_tile_target(world, i, j);
    }
    // The below-gate (`:59583-59585`).
    let Some(below) = world.tile(i, j + 1) else {
        return;
    };
    if j + 1 >= world.height
        || !below.active()
        || below.slope() != 0
        || below.half_brick()
        || (below.kind != TILE_JUNGLE_GRASS && below.kind != TILE_LIHZAHRD_BRICK)
    {
        return;
    }
    let flag = below.kind == TILE_LIHZAHRD_BRICK;
    // `flag2 = j > Main.rockLayer || Main.remixWorld || remixWorldGen`
    // (`:60184`; the remix seed stands for the generation-time flag),
    // forced false on the brick (`:60185-60188`).
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let mut flag2 = j as f64 > rock_layer || remix;
    if flag {
        flag2 = false;
    }
    let idx = world.index(i, j);
    if rng.range(0, 16) == 0 && j as f64 > world_surface && !flag {
        let t = &mut world.tiles[idx];
        t.kind = TILE_JUNGLE_THORNS;
        t.flags |= FLAG_ACTIVE;
        // `SquareTileFrame(i, j)` (`:60193`) — the pass-stream 3×3 TileFrame.
        crate::edit::square_tile_frame_gen_worldgen(world, i, j, &mut rng.0);
    } else if rng.range(0, 60) == 0 && flag2 {
        let t = &mut world.tiles[idx];
        t.kind = TILE_JUNGLE_PLANTS;
        t.frame_x = 144;
        t.flags |= FLAG_ACTIVE;
    } else if rng.range(0, 230) == 0 && flag2 {
        let t = &mut world.tiles[idx];
        t.kind = TILE_JUNGLE_PLANTS;
        t.frame_x = 162;
        t.flags |= FLAG_ACTIVE;
    } else if rng.range(0, 15) == 0 && !flag {
        let t = &mut world.tiles[idx];
        t.kind = TILE_JUNGLE_PLANTS;
        t.flags |= FLAG_ACTIVE;
        if rng.range(0, 3) != 0 {
            t.frame_x = (rng.range(0, 2) * 18 + 108) as i16;
        } else {
            t.frame_x = (rng.range(0, 13) * 18 + 180) as i16;
        }
    } else {
        let t = &mut world.tiles[idx];
        t.kind = TILE_JUNGLE_PLANTS;
        t.frame_x = (rng.range(0, 6) * 18) as i16;
        t.flags |= FLAG_ACTIVE;
    }
}

/// The C# `Utils.Clamp<T>` (`Utils.cs:223-234`): above `max` returns `max`,
/// below `min` returns `min`, otherwise the value. Unlike `Ord::clamp` it is
/// safe when `min > max` (possible for sub-vanilla widths): the
/// `TooManyJungle*` boxes then collapse to an empty `..=` range instead of
/// panicking.
#[allow(clippy::manual_clamp)] // deliberately the C# no-panic order, not `Ord::clamp`
fn utils_clamp(value: i32, min: i32, max: i32) -> i32 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

/// `WorldGen.TooManyJunglePlantsNearby` (`WorldGen.cs:73164-73187`): the
/// ±9×±5 box `Utils.Clamp`'d into `[10, max−1−10]`, counting active 61/74
/// tiles; true once the count exceeds `maxCount` (2).
fn too_many_jungle_plants_nearby(world: &World, i: i32, j: i32, max_count: i32) -> bool {
    let lo_x = utils_clamp(i - 9, 10, world.width as i32 - 1 - 10);
    let hi_x = utils_clamp(i + 9, 10, world.width as i32 - 1 - 10);
    let lo_y = utils_clamp(j - 5, 10, world.height as i32 - 1 - 10);
    let hi_y = utils_clamp(j + 5, 10, world.height as i32 - 1 - 10);
    if lo_x > hi_x || lo_y > hi_y {
        return false;
    }
    let mut count = 0;
    for x in lo_x..=hi_x {
        for y in lo_y..=hi_y {
            if world
                .tile(x, y)
                .is_some_and(|t| t.active() && (t.kind == TILE_JUNGLE_PLANTS || t.kind == TILE_JUNGLE_PLANTS2))
            {
                count += 1;
                if count > max_count {
                    return true;
                }
            }
        }
    }
    false
}

/// `JunglePlantsPart2` "Jungle Plants" (`WorldGen.cs:20327-20354`):
/// `maxTilesX · 100` attempts — the x in `[40, maxTilesX/2 − 40)`, shifted by
/// `+ maxTilesX / 2` when the dungeon is on the left (`dungeonSide <= Left`,
/// `:20334-20338`), the y walk down from `Next(maxTilesY − 300)` to the first
/// active tile; on jungle grass the detritus 233 places with `Next(8)`
/// styling, retrying `Next(12)` at styleY 1 when the first attempt left no
/// 233 (the C# reads `.type != 233` regardless of active — a pre-existing
/// 233 at the anchor suppresses the retry, quirk ported). Runs on
/// `pass_rng("Jungle Plants")`.
///
/// `dungeon_side_left` is the Reset-drawn
/// `GenVars.CurrentDungeonGenVars.dungeonSide == DungeonSide.Left`
/// (`WorldGen.cs:11371`, `DungeonSide.cs:5-9`); a dungeonless (skyblock)
/// world keeps that drawn side instead of deriving it from `dungeon_x`.
pub(crate) fn pass_jungle_plants_part2_with_side(
    world: &mut World,
    rng: &mut Rng,
    dungeon_side_left: bool,
) {
    for _ in 0..(world.width * 100) {
        // `:20334-20338` — one `Next(40, maxTilesX / 2 - 40)` draw, then the
        // `+ maxTilesX / 2` shift when the dungeon side is Left.
        let mut x = rng.range(40, world.width / 2 - 40);
        if dungeon_side_left {
            x += world.width / 2;
        }
        let mut j = rng.range(0, world.height - 300);
        while !active_at(world, x, j) && j < world.height - 300 {
            j += 1;
        }
        let Some(t) = world.tile(x, j) else {
            continue;
        };
        if t.active() && t.kind == TILE_JUNGLE_GRASS {
            let j = j - 1;
            let style_x = rng.range(0, 8);
            place_jungle_plant_detritus_rng(
                world,
                x,
                j,
                TILE_PLANT_DETRITUS,
                style_x,
                0,
                &mut rng.0,
            );
            let placed = world
                .tile(x, j)
                .is_some_and(|t| t.kind == TILE_PLANT_DETRITUS);
            if !placed {
                let style_x = rng.range(0, 12);
                place_jungle_plant_detritus_rng(
                    world,
                    x,
                    j,
                    TILE_PLANT_DETRITUS,
                    style_x,
                    1,
                    &mut rng.0,
                );
            }
        }
    }
}

/// Compatibility wrapper for the existing `pipeline.rs:8812` caller: the
/// production fix is to thread `gv.dungeon_side_left` into
/// [`pass_jungle_plants_part2_with_side`] (CROSS_FILE: `pipeline.rs`). Until
/// then keep the legacy column-derived side unchanged.
pub(crate) fn pass_jungle_plants_part2(world: &mut World, rng: &mut Rng) {
    let side_left = world.dungeon_x <= world.width / 2;
    pass_jungle_plants_part2_with_side(world, rng, side_left);
}

/// `WorldGen.PlaceJunglePlant` (`WorldGen.cs:47779-47944`), the two shapes
/// the jungle-plants pass runs (type 233 at styleY 0 and 1): the overlay
/// scan (active tiles allowed only in the plant set {61, 703, 62, 655, 69,
/// 74} plus pile 185 at frameY 0; the styleY>0 branch's `type != 236/702/238`
/// clauses all hold for 233), the solid-jungle-grass ground check under the
/// box, the `KillTile(noItem)` sweep over the active box cells, then the
/// frame write — 3×2 at `54·styleX` (styleY 0) or 2×2 at `36·styleX` with
/// the +36 row (styleY > 0) — and `CopyPaintAndCoating` from the soil cell
/// under the centre column (`:47824-47833` / `:47856-47863`,
/// `:47898-47905` / `:47933-47942`).

/// Test-only entry: the legacy seed-fresh `genRand` stand-in. The production
/// pass threads its own pass stream through
/// [`place_jungle_plant_detritus_rng`].
#[cfg(test)]
fn place_jungle_plant_detritus(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style_x: i32,
    style_y: i32,
) {
    let mut rng = crate::UnifiedRandom::new(world.seed as i32);
    place_jungle_plant_detritus_rng(world, x, y, kind, style_x, style_y, &mut rng);
}

/// `WorldGen.PlaceJunglePlant` inner body with the caller's `genRand` (the
/// pass stream; the `KillTile(noItem)` sweep draws it, `:47824-47833` /
/// `:47898-47905`).
fn place_jungle_plant_detritus_rng(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style_x: i32,
    style_y: i32,
    rng: &mut crate::UnifiedRandom,
) {
    /// The styleY>0 overlay/ground scan (`:47801-47823`): 2 columns.
    fn scan_2x2(world: &World, x: i32, y: i32) -> bool {
        for cx in (x - 1)..(x + 1) {
            for cy in (y - 1)..(y + 1) {
                if let Some(t) = world.tile(cx, cy) {
                    if t.active()
                        && !matches!(t.kind, 61 | 703 | 62 | 655 | 69 | 74)
                        && !(t.kind == 185 && t.frame_y == 0)
                    {
                        return false;
                    }
                }
            }
            if !solid_tile(world, cx, y + 1) || !world.tile(cx, y + 1).is_some_and(|t| t.kind == TILE_JUNGLE_GRASS)
            {
                return false;
            }
        }
        true
    }

    /// The styleY==0 overlay/ground scan (`:47871-47893`): 3 columns.
    fn scan_3x2(world: &World, x: i32, y: i32) -> bool {
        for cx in (x - 1)..(x + 2) {
            for cy in (y - 1)..(y + 1) {
                if let Some(t) = world.tile(cx, cy) {
                    if t.active()
                        && !matches!(t.kind, 61 | 703 | 62 | 69 | 655 | 74)
                        && !(t.kind == 185 && t.frame_y == 0)
                    {
                        return false;
                    }
                }
            }
            if !solid_tile(world, cx, y + 1) || !world.tile(cx, y + 1).is_some_and(|t| t.kind == TILE_JUNGLE_GRASS)
            {
                return false;
            }
        }
        true
    }

    /// The frame write over the box — active + kind + frames, everything
    /// else preserved (the C# mutates the same fields).
    fn write(world: &mut World, cx: i32, cy: i32, kind: u16, fx: i16, fy: i16) {
        let idx = world.index(cx, cy);
        let t = &mut world.tiles[idx];
        t.kind = kind;
        t.frame_x = fx;
        t.frame_y = fy;
        t.flags |= FLAG_ACTIVE;
    }

    /// `Tile.CopyPaintAndCoating(Main.tile[x, y + 1])` (`:47856-47863` /
    /// `:47933-47942`): every box cell inherits the soil's block paint,
    /// invisibleBlock and fullbrightBlock bits only — the destination's wall
    /// paint/coatings stay untouched (Tile.cs:867-872, B13 helper).
    fn copy_soil_paint(world: &mut World, x: i32, y: i32, cells: &[(i32, i32)]) {
        if world.tile(x, y).is_none() {
            return;
        }
        let src = world.index(x, y);
        for &(cx, cy) in cells {
            let dst = world.index(cx, cy);
            crate::growth::copy_paint_and_coating(world, dst, src);
        }
    }

    if style_y > 0 || kind == 236 || kind == 238 || kind == 702 {
        // The 2×2 branch (`:47781-47864`); `num = Y2` for 233 (the 95/126
        // shift does not apply).
        if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
            return;
        }
        if !scan_2x2(world, x, y) {
            return;
        }
        // `:47824-47833`: the `KillTile(noItem)` sweep over the active box
        // cells (frames/attachment/wall side effects included).
        for cx in (x - 1)..(x + 1) {
            for cy in (y - 1)..(y + 1) {
                if world.tile(cx, cy).is_some_and(|t| t.active()) {
                    let _ = crate::edit::kill_tile(world, cx, cy, true, rng);
                }
            }
        }
        let fx = (36 * style_x) as i16;
        write(world, x - 1, y - 1, kind, fx, 36);
        write(world, x, y - 1, kind, fx + 18, 36);
        write(world, x - 1, y, kind, fx, 54);
        write(world, x, y, kind, fx + 18, 54);
        copy_soil_paint(
            world,
            x,
            y + 1,
            &[(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)],
        );
    } else {
        // The 3×2 branch (`:47865-47943`).
        if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
            return;
        }
        if !scan_3x2(world, x, y) {
            return;
        }
        // `:47898-47905`: the `KillTile(noItem)` sweep over the active box
        // cells (frames/attachment/wall side effects included).
        for cx in (x - 1)..(x + 2) {
            for cy in (y - 1)..(y + 1) {
                if world.tile(cx, cy).is_some_and(|t| t.active()) {
                    let _ = crate::edit::kill_tile(world, cx, cy, true, rng);
                }
            }
        }
        let fx = (54 * style_x) as i16;
        write(world, x - 1, y - 1, kind, fx, 0);
        write(world, x, y - 1, kind, fx + 18, 0);
        write(world, x + 1, y - 1, kind, fx + 36, 0);
        write(world, x - 1, y, kind, fx, 18);
        write(world, x, y, kind, fx + 18, 18);
        write(world, x + 1, y, kind, fx + 36, 18);
        copy_soil_paint(
            world,
            x,
            y + 1,
            &[
                (x - 1, y - 1),
                (x, y - 1),
                (x + 1, y - 1),
                (x - 1, y),
                (x, y),
                (x + 1, y),
            ],
        );
    }
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70111-70131`) — no RNG. An in-range
/// `null` slot returns `true`, but an out-of-range index throws and the
/// C# `catch` falls through to `false` (`Main.tile` is a fixed
/// `[maxTilesX, maxTilesY]` array, `Main.cs:1613`); the port has no in-range
/// `null` tiles, so `None` (out of bounds) reads as non-solid.
/// Shared with the Grass Wall pass (W4-d106 R1, `surface.rs`).
pub(crate) fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    // `A06-0015`: the live `Main.tileSolid` table (190/192/659/484/481-483/
    // 162/225/226/229/232/56 windows ride the World slots).
    t.active()
        && world.tile_solid_live(t.kind)
        && !TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && (t.flags & FLAG_INACTIVE) == 0
}

// --- the jungle mud walls -----------------------------------------------------

/// `DirtWallsIntoMudWallsInJungleAndJungleMinMax` "Muds Walls In Jungle"
/// (`WorldGen.cs:20980-21034`): the left→right and right→left surface scans
/// (rows `j < worldSurface + 20`, columns `[5, maxTilesX − 5)`) write the
/// returned `GenVars.jungleMinX/jungleMaxX` pair — 0/0 when no surface
/// jungle exists (the C# initialises the locals to 0 and assigns
/// unconditionally; the research §3.7's "−1" is the GenVars reset that this
/// pass overwrites). The conversion sweep turns walls 2 (dirt) and 59
/// (Cave6Unsafe) into 15 (MudUnsafe) across the band, with ragged edges:
/// the two outermost columns on each side draw `Next(2)` and the three
/// outermost `Next(3)` — both draws evaluate before the wall test (the C#
/// short-circuit order), the inner columns skip them. Runs on
/// `pass_rng("Muds Walls In Jungle")`.
pub(crate) fn pass_muds_walls_in_jungle(
    world: &mut World,
    world_surface: f64,
    rng: &mut Rng,
) -> (i32, i32) {
    // `for (int j = 0; (double)j < Main.worldSurface + 20.0; j++)` — the
    // scan and conversion band, one row count for all three loops.
    let rows = {
        let mut rows = 0i32;
        let mut j = 0i32;
        while (j as f64) < world_surface + 20.0 {
            rows += 1;
            j += 1;
        }
        rows
    };
    let mut min_x = 0;
    let mut max_x = 0;
    let mut found = false;
    for i in 5..world.width - 5 {
        for j in 0..rows {
            if world
                .tile(i, j)
                .is_some_and(|t| t.active() && t.kind == TILE_JUNGLE_GRASS)
            {
                min_x = i;
                found = true;
                break;
            }
        }
        if found {
            break;
        }
    }
    found = false;
    let mut i = world.width - 5;
    while i > 5 {
        for j in 0..rows {
            if world
                .tile(i, j)
                .is_some_and(|t| t.active() && t.kind == TILE_JUNGLE_GRASS)
            {
                max_x = i;
                found = true;
                break;
            }
        }
        if found {
            break;
        }
        i -= 1;
    }
    // The conversion sweep (`:20856-20865`).
    for l in min_x..=max_x {
        for m in 0..rows {
            if !((l >= min_x + 2 && l <= max_x - 2) || rng.range(0, 2) != 0) {
                continue;
            }
            if !((l >= min_x + 3 && l <= max_x - 3) || rng.range(0, 3) != 0) {
                continue;
            }
            let Some(t) = world.tile(l, m) else {
                continue;
            };
            if t.wall == WALL_DIRT || t.wall == WALL_CAVE6_UNSAFE {
                let idx = world.index(l, m);
                world.tiles[idx].wall = WALL_MUD_UNSAFE;
            }
        }
    }
    (min_x, max_x)
}

/// The worldgen `Vines` pass (`WorldGen.cs:20355-20608`): ONE column sweep
/// (`for (int i = 5; i < Main.maxTilesX - 5; i++)`, `:20360`) that runs six
/// counter loops *inside each column* — surface 52/382 (`:20363-20404`),
/// jungle 62 (`:20406-20529`, with the 444 hive overlay), mushroom 528
/// (`:20531-20548`), ash 636 (`:20550-20567`), crimson 205 (`:20568-20586`),
/// hallow 638 (`:20587-20605`). Each loop refills a `num` run of vine rows
/// under a `GrowMoreVines` density gate, so the run lengths are
/// `Next(1, 10)` per anchor, not a per-cell overhang roll.
///
/// The `remix`/`notTheBees` arms read `World.seeds` (`:20366-20369`'s remix
/// scan height and `:20395-20398`'s `Next(5) == 0 → 382`, `:20421-20518`'s
/// `notTheBees` hive block).
pub(crate) fn pass_vines(world: &mut World, rng: &mut Rng) {
    let (width, height) = (world.width, world.height);
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let not_the_bees = world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);

    // `num2` (`:20365-20369`) — loop-invariant, so hoisted out of the sweep.
    let surface_rows = if remix {
        height - 200
    } else {
        world.world_surface as i32
    };

    // ONE column sweep (`:20360`): C# wraps all six family loops in this single
    // `for i`, so a column's later families already see the vines it just grew.
    for i in 5..width - 5 {
        // --- the surface 52/382 loop (`:20363-20404`) ---------------------
        let mut num = 0i32;
        let mut vine_kind = TILE_VINES;
        for j in 0..surface_rows {
            if num > 0 && !active_at(world, i, j) {
                write_vine(world, i, j, vine_kind);
                copy_paint_from_above(world, i, j);
                num -= 1;
            } else {
                num = 0;
            }
            let (active, kind, bottom, wall_here) = match world.tile(i, j) {
                Some(t) => (t.active(), t.kind, t.bottom_slope(), t.wall),
                None => continue,
            };
            if !active || bottom {
                continue;
            }
            if !(kind == TILE_GRASS || (kind == 192 && rng.range(0, 4) == 0)) {
                continue;
            }
            if !crate::growth::grow_more_vines(world, i, j) {
                continue;
            }
            // `:20386-20394` — the wall (here or one below) picks 382.
            let wall_below = world.tile(i, j + 1).map(|t| t.wall).unwrap_or(0);
            vine_kind = TILE_VINES;
            if matches!(wall_here, 68 | 65 | 66 | 63) || matches!(wall_below, 68 | 65 | 66 | 63) {
                vine_kind = 382;
            }
            if remix && rng.range(0, 5) == 0 {
                vine_kind = 382; // `:20395-20398`
            }
            if rng.range(0, 5) < 3 {
                num = rng.range(1, 10);
            }
        }

        // --- the jungle 62 loop (`:20406-20529`) --------------------------
        num = 0;
        for k in 5..height - 5 {
            if num > 0 && !active_at(world, i, k) {
                write_vine(world, i, k, TILE_JUNGLE_VINES);
                num -= 1;
            } else {
                num = 0;
            }
            let (active, kind, bottom) = match world.tile(i, k) {
                Some(t) => (t.active(), t.kind, t.bottom_slope()),
                None => continue,
            };
            if !active || !matches!(kind, TILE_JUNGLE_GRASS | TILE_LIHZAHRD_BRICK) || bottom {
                continue;
            }
            if !crate::growth::grow_more_vines(world, i, k) {
                continue;
            }
            // The 444 hive overlay: the `notTheBees` arm (`:20421-20468`) takes
            // precedence over the plain arm (`:20470-20518`).
            let ntb_above_ok = k < height - 10
                && world.tile(i, k - 1).is_some_and(|t| {
                    t.active()
                        && !t.bottom_slope()
                        && matches!(t.kind, TILE_JUNGLE_GRASS | 444 | 230)
                })
                && world
                    .tile(i + 1, k - 1)
                    .is_some_and(|t| t.active() && !t.bottom_slope());
            if not_the_bees && ntb_above_ok {
                if hive_box_clear(world, i, k) {
                    let radius = rng.range(3, 10);
                    if count_near_kind(world, i, k, radius, 1, 444) == 0 {
                        write_hive_box(world, i, k, rng);
                        continue;
                    }
                }
            } else if i < width - 1
                && k < height - 2
                && world
                    .tile(i + 1, k)
                    .is_some_and(|t| t.active() && t.kind == TILE_JUNGLE_GRASS && !t.bottom_slope())
                && rng.range(0, 40) == 0
                && hive_box_clear(world, i, k)
                && count_near_kind(world, i, k, 20, 1, 444) == 0
            {
                write_hive_box(world, i, k, rng);
                continue;
            }
            // `:20519-20527` — the 226 density cap, then the run length.
            let allowed = kind != TILE_LIHZAHRD_BRICK || !too_many_jungle_vines_nearby(world, i, k);
            if allowed && rng.range(0, 5) < 3 {
                num = rng.range(1, 10);
            }
        }

        // --- the mushroom 528 loop (`:20531-20548`) -----------------------
        num = 0;
        for y in 0..height {
            if num > 0 && !active_at(world, i, y) {
                write_vine(world, i, y, 528);
                num -= 1;
            } else {
                num = 0;
            }
            let (active, kind, bottom) = match world.tile(i, y) {
                Some(t) => (t.active(), t.kind, t.bottom_slope()),
                None => continue,
            };
            if active
                && kind == TILE_MUSHROOM_GRASS
                && rng.range(0, 5) == 0
                && !bottom
                && crate::growth::grow_more_vines(world, i, y)
                && rng.range(0, 5) < 3
            {
                num = rng.range(1, 10);
            }
        }

        // --- the ash 636 loop (`:20550-20567`, under 23) ------------------
        num = 0;
        for y in 0..height {
            if num > 0 && !active_at(world, i, y) {
                write_vine(world, i, y, 636);
                num -= 1;
            } else {
                num = 0;
            }
            let (active, kind, bottom) = match world.tile(i, y) {
                Some(t) => (t.active(), t.kind, t.bottom_slope()),
                None => continue,
            };
            if active
                && !bottom
                && kind == 23
                && crate::growth::grow_more_vines(world, i, y)
                && rng.range(0, 5) < 3
            {
                num = rng.range(1, 10);
            }
        }

        // --- the crimson 205 loop (`:20568-20586`, under 199) -------------
        num = 0;
        for y in 0..height {
            if num > 0 && !active_at(world, i, y) {
                write_vine(world, i, y, 205);
                num -= 1;
            } else {
                num = 0;
            }
            let (active, kind, bottom) = match world.tile(i, y) {
                Some(t) => (t.active(), t.kind, t.bottom_slope()),
                None => continue,
            };
            if active
                && !bottom
                && kind == 199
                && crate::growth::grow_more_vines(world, i, y)
                && rng.range(0, 5) < 3
            {
                num = rng.range(1, 10);
            }
        }

        // --- the hallow 638 loop (`:20587-20605`, under 633) --------------
        num = 0;
        for y in 0..height {
            if num > 0 && !active_at(world, i, y) {
                write_vine(world, i, y, 638);
                num -= 1;
            } else {
                num = 0;
            }
            let (active, kind, bottom) = match world.tile(i, y) {
                Some(t) => (t.active(), t.kind, t.bottom_slope()),
                None => continue,
            };
            if active
                && !bottom
                && kind == 633
                && crate::growth::grow_more_vines(world, i, y)
                && rng.range(0, 5) < 3
            {
                num = rng.range(1, 10);
            }
        }
    }
}

/// The Vines write (`:20374-20378`, `:20410-20412`): `active(true)`,
/// `type = <vine>`, `ClearSlope()`. The wall, wall frame, liquid and paint
/// stay untouched (fix/vines-destroy-walls: the old whole-`Tile` replacement
/// erased the background wall under every generated vine).
fn write_vine(world: &mut World, x: i32, y: i32, kind: u16) {
    let Some(t) = world.tile_mut(x, y) else {
        return;
    };
    t.flags |= FLAG_ACTIVE;
    t.kind = kind;
    // `Tile.ClearSlope` (`Tile.cs:130-134`): slope 0 + no half-brick.
    t.set_slope(0);
    t.flags &= !FLAG_HALF_BRICK;
}

/// `Tile.CopyPaintAndCoating(Main.tile[i, j - 1])` (`:20377`, Tile.cs:867-872):
/// the surface vine inherits only the block colour, invisibleBlock (0x20) and
/// fullbrightBlock (FLAG_FULLBRIGHT) of the cell above — the destination's wall
/// paint/coatings stay untouched.
fn copy_paint_from_above(world: &mut World, x: i32, y: i32) {
    if world.tile(x, y - 1).is_none() || world.tile(x, y).is_none() {
        return;
    }
    let src = world.index(x, y - 1);
    let dst = world.index(x, y);
    crate::growth::copy_paint_and_coating(world, dst, src);
}

/// The 2×2 hive-cell scan shared by both 444 arms (`:20264-20281`,
/// `:20314-20330`): no active non-cut / 444 cell, no liquid, no house wall.
fn hive_box_clear(world: &World, i: i32, k: i32) -> bool {
    for l in i..i + 2 {
        for m in k + 1..k + 3 {
            let Some(t) = world.tile(l, m) else {
                return false;
            };
            if t.active() && (!crate::tileobject::tile_cut(t.kind) || t.kind == 444) {
                return false;
            }
            if t.liquid > 0 || crate::edit::wall_house(t.wall) {
                return false;
            }
        }
    }
    true
}

/// The 444 hive write (`:20450-20466`, `:20499-20515`): the `KillTile` sweep
/// over the four box cells runs first (active cut-plant cells admitted by the
/// clear check are killed through the full `KillTile` tail — clear, paint/
/// coating/slope reset and the 3×3 `SquareTileFrame` on the pass `genRand`;
/// worldgen forces `noItem`), then the cells become active 444 with the 2×2
/// frames `(l - i)`, `(m - k - 1)`.
fn write_hive_box(world: &mut World, i: i32, k: i32, rng: &mut Rng) {
    // `KillTile(n, num3)` / `KillTile(num8, num9)` (`:20450-20456`,
    // `:20499-20505`): the C# loops call it for every box cell unconditionally
    // (an inactive cell returns early inside `KillTile`).
    for l in i..i + 2 {
        for m in k + 1..k + 3 {
            let _ = crate::edit::kill_tile(world, l, m, true, &mut rng.0);
        }
    }
    for l in i..i + 2 {
        for m in k + 1..k + 3 {
            let Some(t) = world.tile_mut(l, m) else {
                continue;
            };
            t.flags |= FLAG_ACTIVE;
            t.kind = 444;
            t.frame_x = ((l - i) * 18) as i16;
            t.frame_y = ((m - k - 1) * 18) as i16;
        }
    }
}

/// `WorldGen.CountNearBlocksTypes` (`WorldGen.cs:70320-70358`) for one kind:
/// the active cells of `kind` in the clamped ±`radius` box, capped.
fn count_near_kind(world: &World, i: i32, j: i32, radius: i32, cap: i32, kind: u16) -> i32 {
    let x0 = (i - radius).clamp(0, world.width - 1);
    let x1 = (i + radius).clamp(0, world.width - 1);
    let y0 = (j - radius).clamp(0, world.height - 1);
    let y1 = (j + radius).clamp(0, world.height - 1);
    let mut count = 0;
    for x in x0..=x1 {
        for y in y0..=y1 {
            if world.tile(x, y).is_some_and(|t| t.active() && t.kind == kind) {
                count += 1;
                if cap <= 0 || count < cap {
                    continue;
                }
                return count;
            }
        }
    }
    count
}

/// `WorldGen.TooManyJungleVinesNearby` (`:74009-74032`): more than six active
/// 62 vines in the clamped ±9/±5 box.
fn too_many_jungle_vines_nearby(world: &World, i: i32, j: i32) -> bool {
    let x0 = utils_clamp(i - 9, 10, world.width - 1 - 10);
    let x1 = utils_clamp(i + 9, 10, world.width - 1 - 10);
    let y0 = utils_clamp(j - 5, 10, world.height - 1 - 10);
    let y1 = utils_clamp(j + 5, 10, world.height - 1 - 10);
    if x0 > x1 || y0 > y1 {
        return false;
    }
    let mut count = 0;
    for x in x0..=x1 {
        for y in y0..=y1 {
            if world.tile(x, y).is_some_and(|t| t.active() && t.kind == TILE_JUNGLE_VINES) {
                count += 1;
                if count > 6 {
                    return true;
                }
            }
        }
    }
    false
}

/// `ExposedGemsInIceBiome` (`WorldGen.cs:20859-20890`): `maxTilesX · 0.25`
/// attempts — the y between `(worldSurface + rockLayer) / 2` and
/// `GenVars.lavaLine` (the remix arm `worldSurface..height-300`, `:20866`),
/// the x in the REAL per-row snow band `snowMinX[num]..snowMaxX[num]`
/// (`:20867`), the anchor tile from the snow/ice family (147/161/162/224);
/// the gem patch (tile 178, the styles 0-5 weighted `Next(12)`: <3 → 0,
/// <6 → 1, <8 → 2, <10 → 3, ≥11 → 5, else 4) fills the `Next(1,4)`-half-sized
/// rectangle of the free cells.
pub(crate) fn pass_exposed_gems(
    world: &mut World,
    lava_line: i32,
    rock_layer: f64,
    remix: bool,
    snow_min_x: &[i32],
    snow_max_x: &[i32],
    rng: &mut Rng,
) {
    // `for (int i = 0; (double)i < (double)maxTilesX * 0.25; i++)` (`:20864`)
    // → ceil(0.25·W) iterations, not a truncating cast.
    let attempts = (world.width as f64 * 0.25).ceil() as i32;
    for _ in 0..attempts {
        // `:20866` — the y band; remix swaps for `worldSurface..height-300`.
        let y = if remix {
            let lo = world.world_surface as i32;
            rng.range(lo, (world.height - 300).max(lo))
        } else {
            let y_lo = ((world.world_surface + rock_layer) as i32) / 2;
            rng.range(y_lo, lava_line.max(y_lo))
        };
        // `:20867` — the per-row snow band (`GenVars.snowMinX/MaxX[num]`),
        // not the port's old eastern-third stand-in.
        let (snow_lo, snow_hi) =
            if (y as usize) < snow_min_x.len() && (y as usize) < snow_max_x.len() {
                (snow_min_x[y as usize], snow_max_x[y as usize])
            } else {
                (0, 0)
            };
        let x = rng.range(snow_lo, snow_hi.max(snow_lo));
        let Some(t) = world.tile(x, y) else {
            continue;
        };
        if !t.active() || !matches!(t.kind, 147 | 161 | 162 | 224) {
            continue;
        }
        // The patch rectangle: the `Next(1, 4)` half-sizes.
        let left = rng.range(1, 4);
        let right = rng.range(1, 4);
        let up = rng.range(1, 4);
        let down = rng.range(1, 4);
        // The style weights (`:20874-20876`).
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
        for px in (x - left)..(x + right) {
            for py in (y - up)..(y + down) {
                if px < 40 || py < 40 || px >= world.width - 40 || py >= world.height - 40 {
                    continue;
                }
                // `PlaceTile(j, k, 178, …)` (`:60288-60299`): the
                // `CheckAndAdjustMultiDirectionalTile` anchor gate runs first
                // (no RNG); only a gated cell draws the `Next(3)` frame row,
                // and the arm then runs `SquareTileFrame` (`:60297`) — the
                // 3×3 re-frame walk's own draws.
                if world.tile(px, py).is_some_and(|t| !t.active()) {
                    // `PlaceTile` top (`:60070-60073`): an inactive target gets
                    // `Tile.Clear(Tile | TilePaint | Slope)` — type/frames
                    // reset, block paint/coating and slope/half-brick cleared
                    // (wall, liquid, wiring and inActive stay untouched).
                    let idx = world.index(px, py);
                    {
                        let t = &mut world.tiles[idx];
                        t.kind = 0;
                        t.flags &= !FLAG_ACTIVE;
                        t.frame_x = 0;
                        t.frame_y = 0;
                        t.set_paint(0);
                        t.flags &= !FLAG_FULLBRIGHT;
                        t.set_slope(0);
                        t.flags &= !FLAG_HALF_BRICK;
                    }
                    world.set_invisible_block(px, py, false);
                }
                if world.tile(px, py).is_some_and(|t| !t.active())
                    && gem_anchor_dir(world, px, py).is_some()
                {
                    let frame_y = (rng.range(0, 3) * 18) as i16;
                    let i = world.index(px, py);
                    let t = &mut world.tiles[i];
                    t.kind = 178;
                    t.frame_x = (style * 18) as i16;
                    t.frame_y = frame_y;
                    t.flags |= FLAG_ACTIVE;
                    gem_square_frame(world, px, py, rng);
                }
            }
        }
    }
}

/// `WorldGen.ValidAnchorForMultiDirectionalTile` (`WorldGen.cs:60894-60909`)
/// for direction `dir` (0 above, 1 below, 2 left, 3 right): a non-boulder,
/// non-door neighbour that is solid against the gem's face.
fn valid_gem_anchor(world: &World, x: i32, y: i32, dir: u8) -> Option<u16> {
    let t = world.tile(x, y)?;
    if SET_BOULDERS.has(t.kind) || t.kind == 10 {
        return None;
    }
    let ok = match dir {
        0 => crate::edit::solid_tile_allow_top_slope(world, x, y),
        1 => crate::edit::solid_tile_allow_bottom_slope(world, x, y),
        2 => crate::edit::solid_tile_allow_left_slope(world, x, y),
        3 => crate::edit::solid_tile_allow_right_slope(world, x, y),
        _ => false,
    };
    ok.then_some(t.kind)
}

/// `WorldGen.CheckAndAdjustMultiDirectionalTile` (`:60911-60963`): one of the
/// four face neighbours must be a solid, non-solid-top anchor. Returns the
/// C# `newFrameDirection` (0 below, 1 above, 2 left, 3 right) so the gem's
/// `TileFrame` re-frame can pick its band.
fn gem_anchor_dir(world: &World, x: i32, y: i32) -> Option<u8> {
    // `InWorld(i, j, 2)`.
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return None;
    }
    // The pass-time solidity window (`WorldGen.cs:16869-16872`, `:17835-17837`,
    // `:18924-18933`): during the gem passes `Main.tileSolid` is read live, so
    // 162/229/232/484 and the For-the-Worthy obsidian 56 (cleared at
    // LifeCrystals `:16869`, restored at MicroBiomes `:21072`) fail the final
    // `Main.tileSolid[num] && !Main.tileSolidTop[num]` gate (`:60942-60960`).
    let solid_anchor = |k: Option<u16>| {
        k.is_some_and(|k| world.tile_solid_live(k) && !TILE_SOLID_TOP.has(k))
    };
    if solid_anchor(valid_gem_anchor(world, x, y + 1, 1)) {
        return Some(0);
    }
    if solid_anchor(valid_gem_anchor(world, x - 1, y, 2)) {
        return Some(2);
    }
    if solid_anchor(valid_gem_anchor(world, x + 1, y, 3)) {
        return Some(3);
    }
    if solid_anchor(valid_gem_anchor(world, x, y - 1, 0)) {
        return Some(1);
    }
    None
}

/// The gem arm's `SquareTileFrame` (`:60297`) — the 3×3 `TileFrame` walk in
/// the C# call order (`:81694-81705`). `TileFrame`'s border early-out
/// (`:82839-82842`) draws nothing, and an inactive cell still runs the
/// `halfBrick(false)` / `ClearBlockPaintAndCoating()` / `slope(0)` head
/// (`:82847-82852`) before returning. A 178 draws its `Next(3)` frame row
/// again only for the just-placed centre (`resetFrame: true`, `:86620`); a
/// neighbour framed with the default `resetFrame: false` reuses `frameY % 54`
/// and draws nothing. A gate failure kills the gem (`KillTile(i, j)`,
/// `:86653-86657`). A 184 draws `Next(3)` (`:86686`), picks its colour column
/// from the first moss neighbour (below, above, left, right) and
/// re-rolls/frames inside that band, or dies with no moss neighbour
/// (`KillTile(i, j)`, `:86719-86722`). Other kinds draw nothing in their
/// `TileFrame` arm.
pub(crate) fn gem_square_frame(world: &mut World, cx: i32, cy: i32, rng: &mut Rng) {
    for (dx, dy) in [
        (-1, -1),
        (-1, 0),
        (-1, 1),
        (0, -1),
        (0, 0),
        (0, 1),
        (1, -1),
        (1, 0),
        (1, 1),
    ] {
        let x = cx + dx;
        let y = cy + dy;
        // `TileFrame`'s border early-out (`:82841`).
        if x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5 {
            continue;
        }
        let Some(t) = world.tile(x, y) else {
            continue;
        };
        let (active, kind) = (t.active(), t.kind);
        // `TileFrame`'s inactive head (`:82847-82852`): `halfBrick(false);
        // ClearBlockPaintAndCoating(); slope(0);` before the `:82859` return.
        if !active {
            let idx = world.index(x, y);
            {
                let t = &mut world.tiles[idx];
                t.flags &= !FLAG_HALF_BRICK;
                t.set_paint(0);
                t.flags &= !FLAG_FULLBRIGHT;
                t.set_slope(0);
            }
            world.set_invisible_block(x, y, false);
            continue;
        }
        let reset_frame = dx == 0 && dy == 0;
        match kind {
            178 => {
                let Some(dir) = gem_anchor_dir(world, x, y) else {
                    // The failed gate kills the gem (`:86653-86657`):
                    // `KillTile(i, j)`.
                    gem_kill_tile(world, x, y, rng);
                    continue;
                };
                // The band by direction (`:86621-86647`): 0 below the anchor,
                // 54 above, 108 left, 162 right.
                let band: i16 = match dir {
                    0 => 0,
                    1 => 54,
                    2 => 108,
                    _ => 162,
                };
                // `:86620`: `num21 = (!resetFrame) ? tileCache.frameY % 54 :
                // genRand.Next(3) * 18;` — only the centre (`SquareTileFrame`'s
                // `resetFrame: true`, `:81700`) draws `Next(3)`; a neighbour
                // framed with the default `resetFrame: false` (`:82837`) reuses
                // `frameY % 54` and draws nothing.
                let idx = world.index(x, y);
                let ty = world.tiles[idx].frame_y;
                let roll = if reset_frame {
                    (rng.range(0, 3) * 18) as i16
                } else {
                    ty % 54
                };
                if ty < band || ty > band + 36 {
                    world.tiles[idx].frame_y = band + roll;
                }
            }
            184 => {
                // `:86660-86724` — the long-moss arm: `num20 = Next(3) * 18`
                // draws for every framed 184 (`:86686`), then the colour
                // neighbour is picked in the C# order — below (`num16`,
                // `!halfBrick && !topSlope`), above (`num17`, `!bottomSlope`),
                // left (`num18`), right (`num19`) — via `GetTileMossColor`;
                // `frameX = 22 * colour` and an out-of-band `frameY` re-rolls
                // to `band + num20`. No moss neighbour kills the tile.
                let below = world
                    .tile(x, y + 1)
                    .filter(|t| t.active() && !t.half_brick() && !t.top_slope())
                    .map(|t| t.kind);
                let above = world
                    .tile(x, y - 1)
                    .filter(|t| t.active() && !t.bottom_slope())
                    .map(|t| t.kind);
                let left = world.tile(x - 1, y).filter(|t| t.active()).map(|t| t.kind);
                let right = world.tile(x + 1, y).filter(|t| t.active()).map(|t| t.kind);
                let roll = (rng.range(0, 3) * 18) as i16;
                let pick = below
                    .and_then(crate::framing::get_tile_moss_color)
                    .map(|c| (c, 0i16, 36i16))
                    .or_else(|| {
                        above
                            .and_then(crate::framing::get_tile_moss_color)
                            .map(|c| (c, 54, 90))
                    })
                    .or_else(|| {
                        left.and_then(crate::framing::get_tile_moss_color)
                            .map(|c| (c, 108, 144))
                    })
                    .or_else(|| {
                        right
                            .and_then(crate::framing::get_tile_moss_color)
                            .map(|c| (c, 162, 198))
                    });
                let idx = world.index(x, y);
                match pick {
                    Some((colour, lo, hi)) => {
                        world.tiles[idx].frame_x = (22 * colour) as i16;
                        let ty = world.tiles[idx].frame_y;
                        if ty < lo || ty > hi {
                            world.tiles[idx].frame_y = lo + roll;
                        }
                    }
                    None => {
                        // `:86719-86722` — no moss-coloured neighbour:
                        // `KillTile(i, j)`.
                        gem_kill_tile(world, x, y, rng);
                    }
                }
            }
            _ => {}
        }
    }
}

/// `WorldGen.KillTile(i, j)`'s worldgen tail (`WorldGen.cs:64514-64548`) for
/// the gem tiles: `active(false)`, `halfBrick(false)`, `frameX = frameY =
/// -1`, `ClearBlockPaintAndCoating()`, `frameNumber(0)`, `type = 0`,
/// `inActive(false)`, then the recursive `SquareTileFrame(i, j)` (`:64548`,
/// default `resetFrame: true`). The recursion re-walks the 3×3 (an active
/// 178/184 neighbour is framed — and draws `Next(3)` — again; the killed
/// centre takes the `TileFrame` inactive head). During worldgen
/// `isGeneratingOrLoadingWorld` forces `noItem`, the dust/sound path spends
/// no `genRand`, and 178/184 match none of the type-specific arms
/// (`:64522-64545`).
fn gem_kill_tile(world: &mut World, x: i32, y: i32, rng: &mut Rng) {
    let idx = world.index(x, y);
    {
        let t = &mut world.tiles[idx];
        t.kind = 0;
        t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | FLAG_INACTIVE);
        t.frame_x = -1;
        t.frame_y = -1;
        t.set_paint(0);
        t.flags &= !FLAG_FULLBRIGHT;
    }
    world.set_invisible_block(x, y, false);
    world.set_frame_number(idx, 0);
    gem_square_frame(world, x, y, rng);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_LIQUID_LAVA;

    /// A flat jungle patch: dirt walls everywhere, mud below row `surface`,
    /// jungle grass 60 across `x0..=x1` on the surface row, air above.
    fn jungle_patch_world(width: i32, height: i32, surface: i32, x0: i32, x1: i32) -> World {
        let mut w = World::new("t".into(), width, height);
        for x in 0..width {
            for y in 0..height {
                let idx = w.index(x, y);
                w.tiles[idx].wall = WALL_DIRT;
                if y > surface && y <= surface + 10 {
                    w.tiles[idx].kind = 59; // mud under the grass
                    w.tiles[idx].flags |= FLAG_ACTIVE;
                }
            }
        }
        for x in x0..=x1 {
            let idx = w.index(x, surface);
            w.tiles[idx].kind = TILE_JUNGLE_GRASS;
            w.tiles[idx].flags |= FLAG_ACTIVE;
        }
        w
    }

    /// The test tile setter — a fn item, so the borrows stay local.
    fn set_kind(w: &mut World, x: i32, y: i32, kind: u16, active: bool) {
        let idx = w.index(x, y);
        w.tiles[idx].kind = kind;
        if active {
            w.tiles[idx].flags |= FLAG_ACTIVE;
        } else {
            w.tiles[idx].flags &= !FLAG_ACTIVE;
        }
    }

    /// The test tile accessor — the two-statement borrow pattern.
    fn tile_mut(w: &mut World, x: i32, y: i32) -> &mut Tile {
        let idx = w.index(x, y);
        &mut w.tiles[idx]
    }

    // --- DW-5.1: EmptyTileCheck -------------------------------------------------

    /// DW-5.1: the faithful `EmptyTileCheck` — bounds fail, `ignoreID −1`
    /// rejects every active tile, the sapling ignore 20 tolerates the
    /// CommonSapling set {20, 590, 595, 615} and the plant list, everything
    /// else active blocks; inactive/liquid-only tiles never matter.
    #[test]
    fn test_DW_5_1_empty_tile_check_ignore_20() {
        let mut w = World::new("t".into(), 30, 40);
        // Bounds.
        assert!(!empty_tile_check(&w, -1, 5, 5, 9, 20));
        assert!(!empty_tile_check(&w, 5, 30, 5, 9, 20));
        assert!(!empty_tile_check(&w, 5, 9, -1, 9, 20));
        assert!(!empty_tile_check(&w, 5, 9, 5, 40, 20));
        // An empty box is empty.
        assert!(empty_tile_check(&w, 5, 9, 5, 9, 20));
        // A liquid-only box is empty (only active tiles matter).
        tile_mut(&mut w, 6, 6).liquid = 255;
        assert!(empty_tile_check(&w, 5, 9, 5, 9, 20));
        // The CommonSapling set and the plant list are tolerated.
        for kind in [
            20u16, 590, 595, 615, 3, 24, 32, 61, 62, 69, 71, 73, 74, 82, 83, 84, 110, 113, 184,
            201, 233, 352, 485, 529, 530, 637, 655,
        ] {
            let mut w2 = World::new("t".into(), 30, 40);
            set_kind(&mut w2, 6, 6, kind, true);
            assert!(
                empty_tile_check(&w2, 5, 9, 5, 9, 20),
                "kind {kind} must be tolerated"
            );
        }
        // Any other active kind blocks — a tree, dirt, stone.
        for kind in [5u16, 2, 1, 59, 60] {
            let mut w2 = World::new("t".into(), 30, 40);
            set_kind(&mut w2, 6, 6, kind, true);
            assert!(
                !empty_tile_check(&w2, 5, 9, 5, 9, 20),
                "kind {kind} must block"
            );
        }
        // ignoreID −1 rejects every active tile; the liquid-only box stays empty.
        set_kind(&mut w, 6, 6, 20, true);
        assert!(!empty_tile_check(&w, 5, 9, 5, 9, -1));
        set_kind(&mut w, 6, 6, 0, false);
        tile_mut(&mut w, 6, 6).liquid = 255;
        assert!(empty_tile_check(&w, 5, 9, 5, 9, -1));
    }

    // --- DW-5.1: GrowUndergroundTree ---------------------------------------------

    /// DW-5.1: the tree frames per the C# table — the full draw-order replay
    /// (trunk rows with the forced-0 top/bottom and the duplicate-branch
    /// re-roll, the branch tiles with their two draws, the neighbour-driven
    /// base orientation, the `Next(8)` canopy fork) computed independently in
    /// the test, then compared tile-for-tile against the port's world.
    #[test]
    fn test_DW_5_1_grow_underground_tree_frames_and_ledger() {
        let mut world = jungle_patch_world(40, 80, 60, 18, 22);
        let mut rng = Rng(0x5EED_1234);
        grow_underground_tree(&mut world, 20, 60, &mut rng, 0);

        // The independent C# transcription over the same stream.
        let mut replay = Rng(0x5EED_1234);
        let height = replay.range(5, 15); // num2 (:30856)
        // num3 = num2 + 2 + 5 (tile 60) — no draw (:30857-30861).
        let mut expected: Vec<(i32, i32, u16, i16, i16)> = Vec::new(); // (x, y, kind, fx, fy)
        let mut left_last = false;
        let mut right_last = false;
        for j in (60 - height)..60 {
            let mut num4 = replay.range(0, 3) as i16; // (:30873)
            let mut num5 = replay.range(0, 10); // (:30874)
            if j == 59 || j == 60 - height {
                num5 = 0;
            }
            while ((num5 == 5 || num5 == 7) && left_last)
                || ((num5 == 6 || num5 == 7) && right_last)
            {
                num5 = replay.range(0, 10);
            }
            left_last = num5 == 5 || num5 == 7;
            right_last = num5 == 6 || num5 == 7;
            let dy = num4 * 22;
            let (fx, fy) = match num5 {
                1 => (0, 66 + dy),
                2 => (22, dy),
                3 => (44, 66 + dy),
                4 => (22, 66 + dy),
                5 => (88, dy),
                6 => (66, 66 + dy),
                7 => (110, 66 + dy),
                _ => (0, dy),
            };
            expected.push((20, j, 5, fx, fy));
            if left_last {
                let num4 = replay.range(0, 3) as i16; // (:31036)
                if replay.range(0, 3) < 2 {
                    // (:31037)
                    expected.push((19, j, 5, 44, 198 + num4 * 22));
                } else {
                    expected.push((19, j, 5, 66, num4 * 22));
                }
            }
            if right_last {
                let num4 = replay.range(0, 3) as i16; // (:31080)
                if replay.range(0, 3) < 2 {
                    // (:31081)
                    expected.push((21, j, 5, 66, 198 + num4 * 22));
                } else {
                    expected.push((21, j, 5, 88, 66 + num4 * 22));
                }
            }
        }
        // The neighbours (19/21, 60) are both jungle grass → flag3 = flag4,
        // no remaps (:31121-31158); num6 survives as drawn.
        let num6 = replay.range(0, 3); // (:31118)
        if num6 == 0 || num6 == 1 {
            let num4 = replay.range(0, 3) as i16;
            expected.push((21, 59, 5, 22, 132 + num4 * 22));
        }
        if num6 == 0 || num6 == 2 {
            let num4 = replay.range(0, 3) as i16;
            expected.push((19, 59, 5, 44, 132 + num4 * 22));
        }
        let num4 = replay.range(0, 3) as i16; // (:31201)
        match num6 {
            0 => expected.push((20, 59, 5, 88, 132 + num4 * 22)),
            1 => expected.push((20, 59, 5, 0, 132 + num4 * 22)),
            2 => expected.push((20, 59, 5, 66, 132 + num4 * 22)),
            _ => {}
        }
        let canopy = replay.range(0, 8) != 0; // (:31256)
        let num4 = replay.range(0, 3) as i16;
        expected.push((20, 60 - height, 5, if canopy { 22 } else { 0 }, 198 + num4 * 22));

        // The ledger: the streams consumed exactly the same draws.
        assert_eq!(rng.0, replay.0, "the draw ledger");
        // The tiles: the writes land in order (the top-row rewrite lands
        // after the trunk row, so a map with last-write-wins semantics).
        let mut want: std::collections::BTreeMap<(i32, i32), (u16, i16, i16)> = Default::default();
        for (x, y, kind, fx, fy) in expected {
            want.insert((x, y), (kind, fx, fy));
        }
        for ((x, y), (kind, fx, fy)) in &want {
            let t = world.tile(*x, *y).unwrap();
            assert!(
                t.active() && t.kind == *kind && t.frame_x == *fx && t.frame_y == *fy,
                "at {x},{y}: got ({},{},{},{}), want ({kind},{fx},{fy})",
                t.active(),
                t.kind,
                t.frame_x,
                t.frame_y
            );
        }
        for x in 17..=23 {
            for y in (60 - height - 1)..61 {
                if !want.contains_key(&(x, y)) {
                    let t = world.tile(x, y).unwrap();
                    assert!(
                        !(t.active() && t.kind == 5),
                        "unexpected tree tile at {x},{y}"
                    );
                    assert_ne!(t.kind, 6, "kind 6 at {x},{y}");
                }
            }
        }
        // The mutation contract: the wall behind the base row survives.
        assert_eq!(world.tile(20, 59).unwrap().wall, WALL_DIRT);
        // The anchor grass is untouched.
        assert_eq!(world.tile(20, 60).unwrap().kind, TILE_JUNGLE_GRASS);
    }

    /// DW-5.1: the anchor gates draw nothing — no 60, no horizontal 60
    /// neighbour, a half-brick or a sloped anchor all return before the
    /// height draw; a blocked canvas costs exactly the height draw.
    #[test]
    fn test_DW_5_1_grow_underground_tree_gates() {
        // No neighbour: (20, 60) is the only grass.
        let mut w = jungle_patch_world(40, 80, 60, 20, 20);
        let mut rng = Rng(7);
        grow_underground_tree(&mut w, 20, 60, &mut rng, 0);
        assert_eq!(rng.0, Rng(7).0, "the no-neighbour gate draws nothing");

        // A half-brick anchor.
        let mut w = jungle_patch_world(40, 80, 60, 19, 21);
        tile_mut(&mut w, 20, 60).flags |= crate::tile::FLAG_HALF_BRICK;
        let mut rng = Rng(7);
        grow_underground_tree(&mut w, 20, 60, &mut rng, 0);
        assert_eq!(rng.0, Rng(7).0, "the half-brick gate draws nothing");

        // A sloped anchor.
        let mut w = jungle_patch_world(40, 80, 60, 19, 21);
        tile_mut(&mut w, 20, 60).set_slope(1);
        let mut rng = Rng(7);
        grow_underground_tree(&mut w, 20, 60, &mut rng, 0);
        assert_eq!(rng.0, Rng(7).0, "the slope gate draws nothing");

        // A blocked canvas: a stone tile inside the box for every drawable
        // height (the canvas top spans [39, 48], so 50 is always inside) —
        // exactly the height draw happens, no tile is written.
        let mut w = jungle_patch_world(40, 80, 60, 19, 21);
        set_kind(&mut w, 20, 50, 1, true);
        let mut rng = Rng(7);
        grow_underground_tree(&mut w, 20, 60, &mut rng, 0);
        let mut replay = Rng(7);
        replay.range(5, 15);
        assert_eq!(rng.0, replay.0, "only the height draw");
        assert!(!w.tiles.iter().any(|t| t.active() && t.kind == 5));
    }

    /// DW-5.1: the driver sweeps every column in
    /// `[worldSurface − 1, maxTilesY − 350)` — the per-tile `Next(10)` draw
    /// happens unconditionally (a world with no jungle grass at all still
    /// consumes the full sweep and places nothing).
    #[test]
    fn test_DW_5_1_driver_sweeps_all_columns() {
        let mut w = World::new("t".into(), 30, 400);
        for x in 0..30 {
            for y in 300..400 {
                let idx = w.index(x, y);
                w.tiles[idx].kind = 1;
                w.tiles[idx].flags |= FLAG_ACTIVE;
            }
        }
        let mut rng = Rng(9);
        pass_underground_jungle_trees(&mut w, 40.0, &mut rng);
        // j runs [39, 50) → 11 rows × 30 columns of unconditional draws.
        let mut replay = Rng(9);
        for _ in 0..(30 * 11) {
            replay.range(0, 10);
        }
        assert_eq!(rng.0, replay.0, "the sweep ledger");
        assert!(!w.tiles.iter().any(|t| t.active() && (t.kind == 5 || t.kind == 6)));
    }

    // --- DW-5.2: WetJungle --------------------------------------------------------

    /// DW-5.2: `SurfaceWaterInJungle` — exactly the 2 tiles above a scanned
    /// surface-grass column fill with water 255 (the water type); the scan
    /// breaks on the first active tile, so grass under an obstruction and
    /// columns whose first active is not 60 stay dry, and the window ends at
    /// `worldSurface − 1.0`.
    #[test]
    fn test_DW_5_2_wet_jungle_two_water_tiles() {
        let mut w = World::new("t".into(), 30, 60);
        // worldSurfaceLow = 20, worldSurface = 40 — the scan window [20, 39].
        let surface_low = 20.0f64;
        let world_surface = 40.0f64;
        // A clean grass column at (5, 30): water at 28/29, none at 27.
        // A grass column under a tree trunk at (8, 26..29): dry.
        // A column whose first active is stone at (11, 25): dry.
        // A grass column below the window at (14, 45): dry.
        // A grass column at the window start (17, 20): water at 18/19.
        set_kind(&mut w, 5, 30, TILE_JUNGLE_GRASS, true);
        set_kind(&mut w, 8, 30, TILE_JUNGLE_GRASS, true);
        for y in 26..=29 {
            set_kind(&mut w, 8, y, 5, true);
        }
        set_kind(&mut w, 11, 25, 1, true);
        set_kind(&mut w, 14, 45, TILE_JUNGLE_GRASS, true);
        set_kind(&mut w, 17, 20, TILE_JUNGLE_GRASS, true);

        pass_wet_jungle(&mut w, surface_low, world_surface);

        let water = |x: i32, y: i32| {
            w.tile(x, y)
                .map(|t| t.liquid == 255 && t.flags & FLAG_LIQUID_LAVA == 0)
                .unwrap_or(false)
        };
        assert!(water(5, 29) && water(5, 28), "the wet column");
        assert!(!water(5, 27), "exactly two");
        assert!(!water(8, 29) && !water(8, 28), "the tree column");
        assert!(!water(11, 24) && !water(11, 23), "the stone column");
        assert!(!water(14, 44) && !water(14, 43), "below the window");
        assert!(water(17, 19) && water(17, 18), "at the window start");
        // The grass anchors are untouched (no active flag on the water).
        assert!(!w.tile(5, 29).unwrap().active());
    }

    // --- DW-5.2: the plant arms ----------------------------------------------------

    /// DW-5.2: `PlaceTile`'s type-61 arm — the exact draw order
    /// (`Next(16)`, `Next(60)`, `Next(230)`, `Next(15)`, then the taken
    /// arm's tail) and the frame bands, for both the jungle-grass anchor
    /// (flag2 = j > rockLayer) and the temple-brick anchor (flag forced, no
    /// thorns/blooms); the below-gate failure draws nothing.
    #[test]
    fn test_DW_5_2_place_tile_jungle_plant_ledger() {
        // Below-gate failure: the below tile is dirt — no draws.
        let mut w = World::new("t".into(), 30, 40);
        let idx = w.index(10, 11);
        w.tiles[idx].kind = 2;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        let mut rng = Rng(3);
        place_tile_jungle_plant(&mut w, 10, 10, 100.0, 20.0, &mut rng);
        assert_eq!(rng.0, Rng(3).0, "the below-gate failure draws nothing");

        // A grass anchor below the rock layer (j = 10 < 100 → flag2 false):
        // the thorns arm is blocked by the surface check, the blooms by
        // flag2 — only the flower band and the plain arm are live.
        let mut seen = std::collections::HashSet::new();
        for seed in 0..400u64 {
            let mut w = World::new("t".into(), 30, 40);
            set_kind(&mut w, 10, 11, TILE_JUNGLE_GRASS, true);
            let mut rng = Rng(seed);
            place_tile_jungle_plant(&mut w, 10, 10, 100.0, 20.0, &mut rng);
            // The replay: four unconditional draws, then the tail. flag2 =
            // (j > rockLayer) = false, so the 144/162 arms never fire.
            let mut replay = Rng(seed);
            let _r16 = replay.range(0, 16);
            let _r60 = replay.range(0, 60);
            let _r230 = replay.range(0, 230);
            let r15 = replay.range(0, 15);
            let (kind, fx) = if r15 == 0 {
                if replay.range(0, 3) != 0 {
                    (61u16, (replay.range(0, 2) * 18 + 108) as i16)
                } else {
                    (61, (replay.range(0, 13) * 18 + 180) as i16)
                }
            } else {
                (61, (replay.range(0, 6) * 18) as i16)
            };
            assert_eq!(rng.0, replay.0, "seed {seed} ledger");
            let t = w.tile(10, 10).unwrap();
            assert!(
                t.active() && t.kind == kind && t.frame_x == fx,
                "seed {seed}: got ({},{},{}) want ({kind},{fx})",
                t.active(),
                t.kind,
                t.frame_x
            );
            seen.insert(fx);
        }
        // The plain band (0) and the flower band (≥ 108) both occurred.
        assert!(seen.contains(&0) && seen.iter().any(|&fx| fx >= 108));
        // The blooms + thorns arm: an anchor ABOVE the rock layer and the
        // surface (j = 30 > 100? no — put rock_layer at 20): flag2 true.
        let mut seen_bloom = false;
        let mut hit_thorns = false;
        for seed in 0..2000u64 {
            let mut w = World::new("t".into(), 30, 40);
            set_kind(&mut w, 10, 31, TILE_JUNGLE_GRASS, true);
            let mut rng = Rng(seed);
            place_tile_jungle_plant(&mut w, 10, 30, 20.0, 20.0, &mut rng);
            let mut replay = Rng(seed);
            let r16 = replay.range(0, 16);
            // j = 30 > worldSurface 20 and > rockLayer 20 → all arms live.
            // The draws are lazy: the tail draws only when the earlier
            // arms are evaluated and not taken (the C# else-if chain).
            let expected = if r16 == 0 {
                (TILE_JUNGLE_THORNS, 0i16)
            } else {
                let r60 = replay.range(0, 60);
                if r60 == 0 {
                    (TILE_JUNGLE_PLANTS, 144)
                } else {
                    let r230 = replay.range(0, 230);
                    if r230 == 0 {
                        (TILE_JUNGLE_PLANTS, 162)
                    } else {
                        let r15 = replay.range(0, 15);
                        if r15 == 0 {
                            if replay.range(0, 3) != 0 {
                                (TILE_JUNGLE_PLANTS, (replay.range(0, 2) * 18 + 108) as i16)
                            } else {
                                (TILE_JUNGLE_PLANTS, (replay.range(0, 13) * 18 + 180) as i16)
                            }
                        } else {
                            (TILE_JUNGLE_PLANTS, (replay.range(0, 6) * 18) as i16)
                        }
                    }
                }
            };
            assert_eq!(rng.0, replay.0, "seed {seed} ledger");
            let t = w.tile(10, 30).unwrap();
            assert!(
                t.active() && t.kind == expected.0 && t.frame_x == expected.1,
                "seed {seed}: got ({},{},{}) want {:?}",
                t.active(),
                t.kind,
                t.frame_x,
                expected
            );
            if expected.0 == TILE_JUNGLE_THORNS {
                hit_thorns = true;
            }
            if expected.1 == 144 || expected.1 == 162 {
                seen_bloom = true;
            }
        }
        assert!(hit_thorns, "the thorns arm never fired in 2000 seeds");
        assert!(seen_bloom, "the bloom arms never fired in 2000 seeds");
    }

    /// DW-5.2: `TooManyJunglePlantsNearby` — the ±9×±5 box clamped into the
    /// world, counting active 61/74, true strictly above `maxCount`.
    #[test]
    fn test_DW_5_2_too_many_jungle_plants_nearby() {
        let mut w = World::new("t".into(), 40, 40);
        assert!(!too_many_jungle_plants_nearby(&w, 20, 20, 2));
        set_kind(&mut w, 18, 18, 61, true);
        set_kind(&mut w, 22, 19, TILE_JUNGLE_PLANTS2, true);
        assert!(
            !too_many_jungle_plants_nearby(&w, 20, 20, 2),
            "two plants == max, not too many"
        );
        set_kind(&mut w, 20, 16, 61, true);
        assert!(too_many_jungle_plants_nearby(&w, 20, 20, 2));
        // Out of the box (±10 columns away) does not count.
        let mut w2 = World::new("t".into(), 40, 40);
        set_kind(&mut w2, 5, 20, 61, true);
        set_kind(&mut w2, 5, 21, 61, true);
        set_kind(&mut w2, 5, 22, 61, true);
        assert!(!too_many_jungle_plants_nearby(&w2, 20, 20, 2));
        // The clamp: an anchor at the world edge still scans a valid box.
        assert!(!too_many_jungle_plants_nearby(&w2, 0, 0, 2));
    }

    /// DW-5.2: the plants pass arms — 60 grows 61 on every free cell
    /// (including below the surface), 226 draws `Next(5)` against the
    /// density gate, 70 keeps the shape-level mushroom, occupied cells stay
    /// untouched; the per-cell draw ledger replays the C# order and the
    /// placed tiles must match the replay's per-anchor outcomes.
    #[test]
    fn test_DW_5_2_mushroom_and_jungle_plants_arms() {
        let mut w = World::new("t".into(), 40, 80);
        // Grass with free cells above at 10/60 and 12/60 (below the surface).
        // Grass with a block above at 14/60. Mushroom grass at 16/60. Brick
        // 226 at 18/60. All within the sweep's [5, width-5) × [5, height-5).
        for (x, kind) in [(10u16, 60u16), (12, 60), (14, 60), (16, 70), (18, 226)] {
            let idx = w.index(x as i32, 60);
            w.tiles[idx].kind = kind;
            w.tiles[idx].flags |= FLAG_ACTIVE;
        }
        let idx = w.index(14, 59);
        w.tiles[idx].kind = 1;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        let mut rng = Rng(0xC0FFEE);
        pass_mushroom_and_jungle_plants(&mut w, 50.0, 100.0, &mut rng);
        // The transcription: the pass draws only at the anchors — the
        // PlaceTile-61 calls at (10/12, 59) (four unconditional draws plus
        // the taken arm's tail; j = 59 > worldSurface 50 and < rockLayer
        // 100), the stone-blocked (14, 59) draws nothing, the mushroom arm
        // draws one `Next(5)` for the 71 frameX (the lone 70 anchor grows no
        // tree, `WorldGen.cs:60273`), and the brick anchor draws Next(5) then, when the
        // gate passed (the density box holds ≤ the two earlier plants —
        // count 2 == max, not too many), the same PlaceTile draws.
        let plant_draws = |replay: &mut Rng, flag: bool| -> (u16, i16) {
            // Lazy draws: the tail draws only when the earlier arms are
            // evaluated and not taken (the C# else-if chain); j = 59 >
            // worldSurface 50 makes the thorns arm live on grass, while the
            // `!flag` gate (`WorldGen.cs:60189`/`:60207`) kills it (and the
            // flower arm) for the 226 temple-brick anchor; flag2 = 59 > 100
            // is false so the blooms can never fire.
            let r16 = replay.range(0, 16);
            if r16 == 0 && 59 > 50 && !flag {
                return (TILE_JUNGLE_THORNS, 0);
            }
            let r60 = replay.range(0, 60);
            if r60 == 0 && false {
                return (TILE_JUNGLE_PLANTS, 144);
            }
            let r230 = replay.range(0, 230);
            if r230 == 0 && false {
                return (TILE_JUNGLE_PLANTS, 162);
            }
            let r15 = replay.range(0, 15);
            if r15 == 0 && !flag {
                if replay.range(0, 3) != 0 {
                    (TILE_JUNGLE_PLANTS, (replay.range(0, 2) * 18 + 108) as i16)
                } else {
                    (TILE_JUNGLE_PLANTS, (replay.range(0, 13) * 18 + 180) as i16)
                }
            } else {
                (TILE_JUNGLE_PLANTS, (replay.range(0, 6) * 18) as i16)
            }
        };
        let mut replay = Rng(0xC0FFEE);
        let mut outcomes: Vec<(i32, u16, i16, bool)> = Vec::new(); // (x, kind, fx, placed)
        for i in 5..35 {
            for j in 5..75 {
                match (i, j) {
                    (10, 60) | (12, 60) => {
                        let (kind, fx) = plant_draws(&mut replay, false);
                        outcomes.push((i, kind, fx, true));
                    }
                    (16, 60) => {
                        // W4-g42 G5: the verbatim mushroom arm — the lone 70
                        // anchor has no side-70 neighbour, so each of the
                        // three `GrowTree` attempts fails at the neighbour
                        // gate BEFORE any draw (the height roll is past it),
                        // then `PlaceTile(71)` draws `Next(5)` for frameX.
                        let fx = (replay.range(0, 5) * 18) as i16;
                        outcomes.push((i, TILE_GLOWING_MUSHROOM, fx, true));
                    }
                    (18, 60) => {
                        let gate = replay.range(0, 5) == 0;
                        if gate {
                            let (kind, fx) = plant_draws(&mut replay, true);
                            outcomes.push((i, kind, fx, true));
                        } else {
                            outcomes.push((i, 0, 0, false));
                        }
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(rng.0, replay.0, "the pass ledger");
        // The placed tiles match the replay's per-anchor decisions.
        for (x, kind, fx, placed) in &outcomes {
            let t = w.tile(*x, 59).unwrap();
            if *placed {
                assert!(
                    t.active() && t.kind == *kind && t.frame_x == *fx,
                    "column {x}: got ({},{},{}) want ({kind},{fx})",
                    t.active(),
                    t.kind,
                    t.frame_x
                );
            } else {
                assert!(!t.active(), "column {x} must stay empty");
            }
        }
        // The blocked cell stayed stone.
        assert_eq!(w.tile(14, 59).unwrap().kind, 1);
        // The mushroom arm placed the 71 plant with the rolled frameX
        // (the lone anchor never grows a tree — no side-70 neighbour).
        let t = w.tile(16, 59).unwrap();
        assert!(t.active() && t.kind == 71, "the glowing mushroom placed");
        assert!(matches!(t.frame_x, 0 | 18 | 36 | 54 | 72), "the Next(5)*18 frameX");
        // Both grass anchors placed something (61 or the rare 69).
        assert!(outcomes.iter().any(|&(x, _, _, p)| x == 10 && p));
    }

    /// c3224 / a19-007: a 226 temple-brick anchor sets `flag = true`
    /// (`WorldGen.cs:60183`), which gates BOTH the thorns arm
    /// (`genRand.Next(16) == 0 && j > worldSurface && !flag`, `:60189`) and
    /// the flower arm (`genRand.Next(15) == 0 && !flag`, `:60207`); the chain
    /// always falls through to `frameX = genRand.Next(6) * 18` (`:60224`)
    /// after drawing Next(16), Next(60), Next(230), Next(15).
    #[test]
    fn c3224_temple_brick_anchor_skips_the_thorns_and_flower_arms() {
        let mut hit_r16_zero = false;
        let mut hit_r15_zero = false;
        for seed in 0..2000u64 {
            let mut w = World::new("t".into(), 30, 40);
            set_kind(&mut w, 10, 31, TILE_LIHZAHRD_BRICK, true);
            let mut rng = Rng(seed);
            // j = 30 > worldSurface 20 keeps the thorns predicate live on a
            // grass anchor, so r16 == 0 exercises the `!flag` gate.
            place_tile_jungle_plant(&mut w, 10, 30, 20.0, 20.0, &mut rng);
            let mut replay = Rng(seed);
            let r16 = replay.range(0, 16);
            let _r60 = replay.range(0, 60);
            let _r230 = replay.range(0, 230);
            let r15 = replay.range(0, 15);
            let fx = (replay.range(0, 6) * 18) as i16;
            assert_eq!(rng.0, replay.0, "seed {seed} ledger");
            let t = w.tile(10, 30).unwrap();
            assert!(
                t.active() && t.kind == TILE_JUNGLE_PLANTS && t.frame_x == fx,
                "seed {seed}: brick anchor must take the Next(6)*18 tail, got ({},{},{})",
                t.active(),
                t.kind,
                t.frame_x
            );
            assert!(matches!(fx, 0 | 18 | 36 | 54 | 72 | 90));
            hit_r16_zero |= r16 == 0;
            hit_r15_zero |= r15 == 0;
        }
        assert!(hit_r16_zero, "the r16==0 path was exercised");
        assert!(hit_r15_zero, "the r15==0 path was exercised");
    }

    /// W4-g42 G5: the verbatim mushroom arm grows the giant tile-5 tree when
    /// the ground has a side-70 neighbour (`GrowTree`'s neighbour gate) — the
    /// triple retry's FIRST attempt succeeds and fills the above-cell, so the
    /// later retries and the `PlaceTile(71)` are skipped. The old shape-level
    /// arm never grew a tree.
    #[test]
    fn w4_g42_the_mushroom_arm_grows_the_giant_tree() {
        let mut w = World::new("t".into(), 40, 80);
        // A 3-wide mushroom-grass row at y=60 (the side-70 neighbours exist),
        // starting at x=20 — the pass scans x ascending, so x=20 is the FIRST
        // mushroom cell and the first `GrowTree` attempt grows its trunk
        // there. (A row starting at x=18 would grow the first tree at 18 and
        // the x=20 column would only receive that tree's branches.)
        // worldSurface=50 so the arm is live (j=60 >= 50).
        for dx in 0i32..=2 {
            let idx = w.index(20 + dx, 60);
            w.tiles[idx].kind = TILE_MUSHROOM_GRASS;
            w.tiles[idx].flags |= FLAG_ACTIVE;
        }
        let mut rng = Rng(0x5EED);
        pass_mushroom_and_jungle_plants(&mut w, 50.0, 100.0, &mut rng);
        // The first GrowTree attempt grew a tile-5 trunk above the ground.
        let trunk = (40..60)
            .filter(|&row| w.tile(20, row).is_some_and(|t| t.active() && t.kind == 5))
            .count();
        assert!(trunk >= 5, "the giant tree trunk grew ({trunk})");
        // The above-cell (20, 59) is the trunk base, NOT a 71 plant.
        let above = w.tile(20, 59).unwrap();
        assert!(above.active() && above.kind == 5, "the trunk base, not the plant");
    }

    /// W4-g42 G5: the lone mushroom-grass anchor (no side-70) fails all three
    /// `GrowTree` attempts at the neighbour gate (no draws) and falls through
    /// to `PlaceTile(71)` — the glowing-mushroom plant with `Next(5)*18`.
    #[test]
    fn w4_g42_the_lone_mushroom_anchor_places_the_plant() {
        let mut w = World::new("t".into(), 40, 80);
        let idx = w.index(20, 60);
        w.tiles[idx].kind = TILE_MUSHROOM_GRASS;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        let mut rng = Rng(0x5EED);
        pass_mushroom_and_jungle_plants(&mut w, 50.0, 100.0, &mut rng);
        let t = w.tile(20, 59).unwrap();
        assert!(t.active() && t.kind == TILE_GLOWING_MUSHROOM, "the 71 plant");
        assert!(matches!(t.frame_x, 0 | 18 | 36 | 54 | 72), "the Next(5)*18 frameX");
        // No tree grew (the neighbour gate refused every attempt).
        let trunk = (40..60)
            .filter(|&row| w.tile(20, row).is_some_and(|t| t.active() && t.kind == 5))
            .count();
        assert_eq!(trunk, 0, "no tree on the lone anchor");
    }

    /// W4-g42 G5: `PlaceTile(71)`'s below-gate (`:60250`) — a non-70 below, a
    /// sloped/half-brick below, or an out-of-world below all refuse (no draw,
    /// no write).
    #[test]
    fn w4_g42_place_tile_71_below_gate() {
        // A 70 below: places.
        let mut w = World::new("t".into(), 40, 80);
        let idx = w.index(20, 61);
        w.tiles[idx].kind = TILE_MUSHROOM_GRASS;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        let mut rng = Rng(0x5EED);
        place_tile_glowing_mushroom(&mut w, 20, 60, 50.0, &mut rng);
        assert!(w.tile(20, 60).unwrap().active(), "the 70 below places");
        // A dirt below: refuses.
        let mut w2 = World::new("t".into(), 40, 80);
        let idx = w2.index(20, 61);
        w2.tiles[idx].kind = 1;
        w2.tiles[idx].flags |= FLAG_ACTIVE;
        let mut rng2 = Rng(0x5EED);
        let before = rng2.0.clone();
        place_tile_glowing_mushroom(&mut w2, 20, 60, 50.0, &mut rng2);
        assert!(!w2.tile(20, 60).unwrap().active(), "the dirt below refuses");
        assert_eq!(rng2.0, before, "no draw on the refused gate");
        // A half-brick 70 below: refuses.
        let mut w3 = World::new("t".into(), 40, 80);
        let idx = w3.index(20, 61);
        w3.tiles[idx].kind = TILE_MUSHROOM_GRASS;
        w3.tiles[idx].flags |= FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK;
        let mut rng3 = Rng(0x5EED);
        place_tile_glowing_mushroom(&mut w3, 20, 60, 50.0, &mut rng3);
        assert!(!w3.tile(20, 60).unwrap().active(), "the half-brick below refuses");
    }

    /// c29936: `PlaceTile`'s pre-dispatch `Tile.Clear(Tile | TilePaint |
    /// Slope)` (`WorldGen.cs:60070-60073`) wipes a stale inactive target's
    /// type/frames/slope/half-brick/paint/Glow/Echo before the direct 61/71
    /// writers, leaving `FLAG_INACTIVE` (C# `inActive`) alone.
    #[test]
    fn c29936_direct_writers_clear_the_inactive_target() {
        let stale = |w: &mut World, x: i32, y: i32| {
            let t = tile_mut(w, x, y);
            t.kind = 5;
            t.frame_x = 36;
            t.frame_y = 54;
            t.flags |= FLAG_HALF_BRICK | FLAG_FULLBRIGHT | FLAG_INACTIVE;
            t.set_paint(3);
            t.set_slope(2);
            w.set_invisible_block(x, y, true);
        };
        // 71 on a mushroom-grass below.
        let mut w = World::new("t".into(), 40, 80);
        set_kind(&mut w, 20, 61, TILE_MUSHROOM_GRASS, true);
        stale(&mut w, 20, 60);
        let mut rng = Rng(0x5EED);
        place_tile_glowing_mushroom(&mut w, 20, 60, 50.0, &mut rng);
        let t = *w.tile(20, 60).unwrap();
        assert!(t.active() && t.kind == TILE_GLOWING_MUSHROOM, "71 placed");
        assert!(t.frame_y == 0 && t.slope() == 0 && !t.half_brick(), "slope/half-brick/frameY cleared");
        assert!(t.paint() == 0 && !t.fullbright_block() && !w.invisible_block(20, 60), "paint/coatings cleared");
        assert!(t.inactive(), "inActive survives Clear(Tile)");
        // 61 on a jungle-grass below; j below surface/rock keeps kind 61.
        let mut w = World::new("t".into(), 30, 40);
        set_kind(&mut w, 10, 31, TILE_JUNGLE_GRASS, true);
        stale(&mut w, 10, 30);
        let mut rng = Rng(0);
        place_tile_jungle_plant(&mut w, 10, 30, 100.0, 100.0, &mut rng);
        let t = *w.tile(10, 30).unwrap();
        assert!(t.active() && t.kind == TILE_JUNGLE_PLANTS, "61 placed");
        assert!(t.frame_y == 0 && t.slope() == 0 && !t.half_brick(), "slope/half-brick/frameY cleared");
        assert!(t.paint() == 0 && !t.fullbright_block() && !w.invisible_block(10, 30), "paint/coatings cleared");
        assert!(t.inactive(), "inActive survives Clear(Tile)");
    }

    // --- DW-5.2: JunglePlantsPart2 -------------------------------------------------

    /// The grass-row setter for the detritus fixtures.
    fn grass_row(w: &mut World, x0: i32, x1: i32, y: i32) {
        for x in x0..=x1 {
            set_kind(w, x, y, TILE_JUNGLE_GRASS, true);
        }
    }

    /// DW-5.2: `PlaceJunglePlant` — the 3×2 (styleY 0) and 2×2 (styleY 1)
    /// frames, the overlay scan (foreign actives block, allowed plants do
    /// not), the solid-jungle-grass ground check and the bounds. The box
    /// rows for an anchor at y=29 are 28/29; the ground row 30 stays grass.
    #[test]
    fn test_DW_5_2_place_jungle_plant_detritus() {
        // 3×2 success: ground at y=30 across 19..=21, anchor (20, 29).
        let mut w = World::new("t".into(), 40, 40);
        grass_row(&mut w, 19, 21, 30);
        place_jungle_plant_detritus(&mut w, 20, 29, TILE_PLANT_DETRITUS, 2, 0);
        for (dx, fx) in [(-1i32, 108i16), (0, 126), (1, 144)] {
            let t = w.tile(20 + dx, 28).unwrap();
            assert!(t.active() && t.kind == 233 && t.frame_x == fx && t.frame_y == 0);
            let t = w.tile(20 + dx, 29).unwrap();
            assert!(t.active() && t.kind == 233 && t.frame_x == fx && t.frame_y == 18);
        }
        assert_eq!(w.tile(20, 30).unwrap().kind, TILE_JUNGLE_GRASS);
        // A foreign active in the box blocks.
        let mut w = World::new("t".into(), 40, 40);
        grass_row(&mut w, 19, 21, 30);
        set_kind(&mut w, 20, 29, 1, true);
        place_jungle_plant_detritus(&mut w, 20, 29, TILE_PLANT_DETRITUS, 0, 0);
        assert_eq!(w.tile(20, 29).unwrap().kind, 1);
        // An allowed plant in the box does not block (61 is tolerated, then
        // overwritten).
        let mut w = World::new("t".into(), 40, 40);
        grass_row(&mut w, 19, 21, 30);
        set_kind(&mut w, 20, 29, 61, true);
        place_jungle_plant_detritus(&mut w, 20, 29, TILE_PLANT_DETRITUS, 0, 0);
        assert_eq!(w.tile(20, 29).unwrap().kind, 233);
        // The ground check: one column not on jungle grass blocks.
        let mut w = World::new("t".into(), 40, 40);
        grass_row(&mut w, 19, 20, 30); // column 21 is bare dirt-wall air
        place_jungle_plant_detritus(&mut w, 20, 29, TILE_PLANT_DETRITUS, 0, 0);
        assert!(!w.tile(20, 29).unwrap().active());
        // 2×2 (styleY 1): frames 36·styleX / +18 columns, rows 36/54.
        let mut w = World::new("t".into(), 40, 40);
        grass_row(&mut w, 19, 20, 30);
        place_jungle_plant_detritus(&mut w, 20, 29, TILE_PLANT_DETRITUS, 3, 1);
        let t = w.tile(19, 28).unwrap();
        assert!(t.active() && t.kind == 233 && t.frame_x == 108 && t.frame_y == 36);
        let t = w.tile(20, 28).unwrap();
        assert!(t.active() && t.kind == 233 && t.frame_x == 126 && t.frame_y == 36);
        let t = w.tile(19, 29).unwrap();
        assert!(t.active() && t.kind == 233 && t.frame_x == 108 && t.frame_y == 54);
        let t = w.tile(20, 29).unwrap();
        assert!(t.active() && t.kind == 233 && t.frame_x == 126 && t.frame_y == 54);
        // Bounds.
        let mut w = World::new("t".into(), 40, 40);
        grass_row(&mut w, 3, 5, 30);
        place_jungle_plant_detritus(&mut w, 4, 29, TILE_PLANT_DETRITUS, 0, 0);
        assert!(!w.tile(4, 29).unwrap().active());
    }

    /// c29967: during `ExposedGemsInIceBiome` `Main.tileSolid[162]` is `false`
    /// (`WorldGen.cs:17835`, restored only at `:21065`), so breakable ice 162
    /// cannot anchor a gem (`ValidAnchorForMultiDirectionalTile` /
    /// `CheckAndAdjustMultiDirectionalTile` `:60894-60963`); plain ice 161 can.
    #[test]
    fn gem_anchor_ignores_the_pass_time_non_solid_162() {
        let mut w = World::new("t".into(), 64, 64);
        // The real pass-time window: 162 was cleared at CaveWalls `:17835`.
        w.tile_solid_162 = false;
        // Free gem cell (30, 30) with breakable ice 162 directly below.
        set_kind(&mut w, 30, 31, 162, true);
        assert!(
            gem_anchor_dir(&w, 30, 30).is_none(),
            "162 reads non-solid during the gem pass"
        );
        // The same geometry with plain ice 161 anchors below (direction 0).
        set_kind(&mut w, 30, 31, 161, true);
        assert_eq!(gem_anchor_dir(&w, 30, 30), Some(0));
    }

    /// C1109: `CheckAndAdjustMultiDirectionalTile` reads the LIVE
    /// `Main.tileSolid` (`:60942-60960`), so For-the-Worthy's obsidian 56
    /// (cleared at LifeCrystals `:16869`, restored at MicroBiomes `:21072`)
    /// is not a gem anchor while its live slot is false.
    #[test]
    fn a5_c1109_gem_anchor_reads_live_tile_solid_slot() {
        let mut w = World::new("t".into(), 64, 64);
        set_kind(&mut w, 30, 31, 56, true);
        assert_eq!(gem_anchor_dir(&w, 30, 30), Some(0), "56 solid when live");
        w.tile_solid_56 = false;
        assert!(
            gem_anchor_dir(&w, 30, 30).is_none(),
            "FTW obsidian 56 reads non-solid in the gem window"
        );
        // Restored slot anchors again (MicroBiomes `:21072`).
        w.tile_solid_56 = true;
        assert_eq!(gem_anchor_dir(&w, 30, 30), Some(0));
        let src = include_str!("biome_detail.rs").replace("\r\n", "\n");
        let start = src.find("fn gem_anchor_dir(").expect("gem_anchor_dir");
        let end = src[start..].find("/// The gem arm").expect("gem_anchor_dir end");
        let body = &src[start..start + end];
        assert!(body.contains("world.tile_solid_live(k)"));
        assert!(!body.contains("matches!(k, 162 | 229 | 232 | 484)"));
    }

    /// DW-5.2: the detritus sweep — the per-attempt draw ledger
    /// (`Next(40, w/2−40)`, the `+ maxTilesX / 2` shift when the dungeon is on
    /// the Left (`WorldGen.cs:20334-20338`), `Next(h−300)`, the walk, `Next(8)`,
    /// the retry `Next(12)` when the first attempt left no 233), then the exact
    /// 233-cell map. The transcription runs on the fixture's own state
    /// (the grass strip) plus the placements it has replayed so far — the
    /// pass's own writes are what later walks and box scans see. Both dungeon
    /// sides are pinned: Right scans the left half, Left the right half.
    #[test]
    fn test_DW_5_2_jungle_plants_part2_ledger() {
        // Both dungeon sides are pinned: `world.dungeon_x <= world.width / 2`
        // is the Left dungeon (C# `dungeonSide <= Left`, `:20334-20338`).
        for (side_left, base) in [(false, 0i32), (true, 100i32)] {
            // A 200×420 world with a grass strip across base+44..=base+51 at
            // y=100 (the walk cap is 420 − 300 = 120, so the strip must sit
            // above it): the walk-down from an air start lands on it; anchors
            // x ∈ [base+45, base+50] pass the 3×2 ground check, x = base+51
            // only the 2×2 retry, x = base+44 nothing (column 43 is bare).
            let mut w = World::new("t".into(), 200, 420);
            w.dungeon_x = if side_left { 0 } else { 200 };
            grass_row(&mut w, 44 + base, 51 + base, 100);
            let mut rng = Rng(0xBEEF);
            pass_jungle_plants_part2(&mut w, &mut rng);

            // The transcription over the same stream. The fixture's only base
            // actives are the strip cells; the replayed placements add 233s.
            let strip = |x: i32, j: i32| j == 100 && (44 + base..=51 + base).contains(&x);
            let mut replay = Rng(0xBEEF);
            let mut expected: std::collections::BTreeSet<(i32, i32)> = Default::default();
            let landing_kind = |x: i32, j: i32, placed: &std::collections::BTreeSet<(i32, i32)>| {
                if placed.contains(&(x, j)) {
                    TILE_PLANT_DETRITUS
                } else if strip(x, j) {
                    TILE_JUNGLE_GRASS
                } else {
                    0u16
                }
            };
            for _ in 0..(200 * 100) {
                let mut x = replay.range(40, 200 / 2 - 40);
                // `if (dungeonSide <= Left) num += Main.maxTilesX / 2;`
                // (`WorldGen.cs:20335-20338`) — same single draw, then shift.
                if side_left {
                    x += 200 / 2;
                }
                let mut j = replay.range(0, 420 - 300);
                while landing_kind(x, j, &expected) == 0 && j < 420 - 300 {
                    j += 1;
                }
                // The C# landing check: active && type == 60. A placed 233 or
                // the cap (air) stops the walk short of the grass.
                if landing_kind(x, j, &expected) != TILE_JUNGLE_GRASS {
                    continue;
                }
                let j = j - 1;
                let _style = replay.range(0, 8);
                // The 3×2 scan: the box rows j−1/j must hold no active tile
                // (233 is not in the allowed set) and the ground row j+1 must
                // be grass across the three columns.
                let clear = |x0: i32, x1: i32| {
                    (x0..=x1).all(|cx| {
                        !expected.contains(&(cx, j - 1))
                            && !expected.contains(&(cx, j))
                            && !strip(cx, j - 1)
                            && !strip(cx, j)
                    })
                };
                let ground = |x0: i32, x1: i32| (x0..=x1).all(|cx| strip(cx, j + 1));
                if ground(x - 1, x + 1) && clear(x - 1, x + 1) {
                    for cx in (x - 1)..=(x + 1) {
                        expected.insert((cx, j - 1));
                        expected.insert((cx, j));
                    }
                } else if !expected.contains(&(x, j)) {
                    // The C# retry gate `.type != 233` (`:20347-20349`): an anchor
                    // already holding a 233 from an overlapping earlier
                    // placement suppresses the retry draw.
                    let _style2 = replay.range(0, 12);
                    if ground(x - 1, x) && clear(x - 1, x) {
                        for cx in (x - 1)..=x {
                            expected.insert((cx, j - 1));
                            expected.insert((cx, j));
                        }
                    }
                }
            }
            assert_eq!(rng.0, replay.0, "the detritus ledger (side_left={side_left})");
            // The world's 233 map equals the transcription's placements.
            let mut world_detritus: std::collections::BTreeSet<(i32, i32)> = Default::default();
            for x in 0..200 {
                for y in 0..420 {
                    if w.tile(x, y).is_some_and(|t| t.active() && t.kind == TILE_PLANT_DETRITUS) {
                        world_detritus.insert((x, y));
                    }
                }
            }
            assert_eq!(world_detritus, expected, "side_left={side_left}");
            assert!(!expected.is_empty(), "no detritus placed (side_left={side_left})");
            assert!(
                expected.iter().all(|&(x, _)| (x >= 100) == side_left),
                "every placement sits in the half opposite the dungeon (side_left={side_left})"
            );
        }
    }

    /// C1110 (AUDIT-5): `JunglePlantsPart2` shifts the scatter band by
    /// `maxTilesX / 2` only when the Reset-drawn dungeon side is Left
    /// (`WorldGen.cs:20334-20338,11371`). A dungeonless world (`dungeon_x ==
    /// -1`) with a Right draw must not shift; the drawn Left draw still does.
    #[test]
    fn a5_c1110_jungle_plants_use_drawn_dungeon_side() {
        let mut right_draw = World::new("t".into(), 200, 420);
        right_draw.dungeon_x = -1;
        grass_row(&mut right_draw, 44, 51, 100);
        let mut rng = Rng(0xBEEF);
        pass_jungle_plants_part2_with_side(&mut right_draw, &mut rng, false);
        let count_detritus = |w: &World| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == TILE_PLANT_DETRITUS)
                .count()
        };
        assert!(
            count_detritus(&right_draw) > 0,
            "right-drawn dungeonless world scans the unshifted left half"
        );

        let mut left_draw = World::new("t".into(), 200, 420);
        left_draw.dungeon_x = -1;
        grass_row(&mut left_draw, 144, 151, 100);
        let mut rng = Rng(0xBEEF);
        pass_jungle_plants_part2_with_side(&mut left_draw, &mut rng, true);
        assert!(
            count_detritus(&left_draw) > 0,
            "left-drawn dungeonless world scans the shifted right half"
        );
    }

    // The replay helpers — read-only mirrors the test drives the world with.
    fn replay_tile_active(w: &World, x: i32, y: i32) -> bool {
        w.tile(x, y).is_some_and(|t| t.active())
    }
    fn replay_tile_kind(w: &World, x: i32, y: i32) -> Option<u16> {
        w.tile(x, y).map(|t| t.kind)
    }
    /// The detritus box scan's ground arm: every column sits on jungle grass.
    fn detritus_ground(w: &World, x0: i32, x1: i32, ground_row: i32) -> bool {
        (x0..=x1).all(|cx| replay_tile_kind(w, cx, ground_row) == Some(TILE_JUNGLE_GRASS))
    }
    /// The detritus box scan's overlay arm: the two box rows hold no active
    /// tile (the fixture has no allowed plants).
    fn detritus_clear(w: &World, x0: i32, x1: i32, top_row: i32) -> bool {
        (x0..=x1).all(|cx| {
            !(replay_tile_active(w, cx, top_row) || replay_tile_active(w, cx, top_row + 1))
        })
    }

    // --- DW-5.2: MudsWallsInJungle --------------------------------------------------

    /// DW-5.2: the wall conversion — the min/max surface-60 scans, walls
    /// 2/59 → 15 inside the band with the ragged edge draws (replayed),
    /// walls 1/64 and out-of-band walls untouched, and the bounds returned
    /// for `GenVars`. With a 21-wide band the gate geometry is exact:
    /// columns 20/21/39/40 draw `Next(2)`+`Next(3)`, 22/38 draw `Next(3)`
    /// only, 23..=37 sit inside both ranges and draw nothing; every
    /// converted cell must carry wall 15, every skipped cell its original
    /// wall.
    #[test]
    fn test_DW_5_2_muds_walls_in_jungle() {
        let mut w = World::new("t".into(), 60, 60);
        let world_surface = 20.0f64;
        // Grass columns 20..=40 at y=10; walls 2/59 across 19..=41 in the
        // band rows, the stone/jungle-wall controls outside, wall 2 below
        // the band as the out-of-band control.
        for x in 20..=40 {
            let idx = w.index(x, 10);
            w.tiles[idx].kind = TILE_JUNGLE_GRASS;
            w.tiles[idx].flags |= FLAG_ACTIVE;
        }
        for x in 19..=41 {
            for y in 0..40 {
                tile_mut(&mut w, x, y).wall = if (x + y) % 5 == 0 {
                    WALL_CAVE6_UNSAFE
                } else {
                    WALL_DIRT
                };
            }
        }
        for y in 0..40 {
            tile_mut(&mut w, 19, y).wall = 1; // stone wall — untouched
            tile_mut(&mut w, 42, y).wall = 64; // jungle wall — untouched
        }
        for y in 40..60 {
            tile_mut(&mut w, 30, y).wall = WALL_DIRT; // below the band
        }

        let mut rng = Rng(0x11);
        let (min_x, max_x) = pass_muds_walls_in_jungle(&mut w, world_surface, &mut rng);
        assert_eq!((min_x, max_x), (20, 40), "the scan bounds");

        // The transcription of the conversion sweep: per (l, m) the two
        // short-circuit gates (`(inner) || Next(…)` — the draw only when the
        // range disjunct is false) and the wall test.
        let rows = 40; // j < 20.0 + 20.0
        let mut replay = Rng(0x11);
        let mut converted: std::collections::BTreeSet<(i32, i32)> = Default::default();
        for l in min_x..=max_x {
            for m in 0..rows {
                let inner2 = l >= min_x + 2 && l <= max_x - 2;
                if !(inner2 || replay.range(0, 2) != 0) {
                    continue;
                }
                let inner3 = l >= min_x + 3 && l <= max_x - 3;
                if !(inner3 || replay.range(0, 3) != 0) {
                    continue;
                }
                converted.insert((l, m));
            }
        }
        assert_eq!(rng.0, replay.0, "the edge-draw ledger");
        // The doubly-inner columns pass both gates through the range
        // disjuncts — no draws (proven by the ledger), full conversion.
        let inner_cols: Vec<i32> = ((min_x + 3)..=(max_x - 3))
            .filter(|&l| l >= min_x + 2 && l <= max_x - 2)
            .collect();
        assert!(!inner_cols.is_empty());
        for l in &inner_cols {
            for m in 0..rows {
                assert!(converted.contains(&(*l, m)), "inner column {l} row {m}");
            }
        }
        // Every cell matches the transcription.
        for l in min_x..=max_x {
            for m in 0..rows {
                let original = if (l + m) % 5 == 0 {
                    WALL_CAVE6_UNSAFE
                } else {
                    WALL_DIRT
                };
                let wall = w.tile(l, m).unwrap().wall;
                if converted.contains(&(l, m)) {
                    assert_eq!(wall, WALL_MUD_UNSAFE, "column {l} row {m}");
                } else {
                    assert_eq!(wall, original, "column {l} row {m} kept");
                }
            }
        }
        // The controls are untouched.
        for y in 0..40 {
            assert_eq!(w.tile(19, y).unwrap().wall, 1);
            assert_eq!(w.tile(42, y).unwrap().wall, 64);
        }
        for y in 40..60 {
            assert_eq!(w.tile(30, y).unwrap().wall, WALL_DIRT);
        }
    }

    /// DW-5.2: the no-jungle case — the scans leave the locals at the C#'s
    /// 0/0 (not the GenVars −1 reset), the bounds come back 0/0, and the
    /// conversion sweep still runs its gates on column 0.
    #[test]
    fn test_DW_5_2_muds_walls_no_jungle_sentinel() {
        let mut w = World::new("t".into(), 40, 60);
        for x in 0..40 {
            for y in 0..60 {
                tile_mut(&mut w, x, y).wall = WALL_DIRT;
            }
        }
        let mut rng = Rng(5);
        let (min_x, max_x) = pass_muds_walls_in_jungle(&mut w, 20.0, &mut rng);
        assert_eq!((min_x, max_x), (0, 0), "the 0/0 sentinel");
        // Column 0: both range disjuncts false → Next(2) and (when it
        // passes) Next(3) draw per row; the row converts on double pass.
        let mut replay = Rng(5);
        let mut converted = Vec::new();
        for m in 0..40 {
            if replay.range(0, 2) == 0 {
                continue;
            }
            if replay.range(0, 3) == 0 {
                continue;
            }
            converted.push(m);
        }
        assert_eq!(rng.0, replay.0, "the column-0 gate ledger");
        for m in 0..40 {
            let wall = w.tile(0, m).unwrap().wall;
            if converted.contains(&m) {
                assert_eq!(wall, WALL_MUD_UNSAFE, "column 0 row {m}");
            } else {
                assert_eq!(wall, WALL_DIRT, "column 0 row {m} kept");
            }
        }
    }

    // --- fix/vines-destroy-walls: the Vines pass keeps the wall ---------------

    /// The Vines pass write (`WorldGen.cs:20410-20412` — `active(true)`,
    /// `type = 62`, `ClearSlope()`; the 52 arm `:20374-20378` incl. the
    /// `:20377` `CopyPaintAndCoating`) never touches
    /// `tile.wall`/`wallFrame`: a jungle-grass overhang above a mini-cave
    /// pocket with a dirt wall grows its vine WITH the wall behind it. The
    /// pre-fix whole-Tile replacement erased wall + wall_frame + liquid +
    /// paint (the user report: the destructible dirt wall vanishes and a
    /// vine stands in its place).
    #[test]
    fn vines_grow_without_erasing_the_background_wall() {
        // `GrowMoreVines` (`WorldGen.cs:46024-46058`, `InWorld` `:46026`)
        // bails via `InWorld(x, y, 30)`, so the anchor must sit at least 30 tiles off
        // every edge — a 60x60 world with the anchor at (20,20) can never
        // plant and only tests the early return.
        let mut w = World::new("t".into(), 200, 200);
        // A jungle-grass overhang at (100, 100); rows 101..110 are the free
        // mini-cave pocket carrying the natural dirt wall + its autotile
        // frame + a paint coat + a puddle — every field the old write erased.
        let gi = w.index(100, 100);
        w.tiles[gi].kind = TILE_JUNGLE_GRASS;
        w.tiles[gi].flags |= FLAG_ACTIVE;
        for y in 101..110 {
            let i = w.index(100, y);
            w.tiles[i].wall = WALL_DIRT;
            w.tiles[i].set_wall_frame(5, 2);
            w.tiles[i].set_paint(7);
            w.tiles[i].liquid = 40;
        }
        // Seed hunt + draw ledger: the jungle 62 arm grows a run of
        // `Next(1, 10)` cells only when `Next(5) < 3` (`WorldGen.cs:20524-20527`
        // — there is no `Next(3)` overhang roll in the Vines pass;
        // `GrowMoreVines` is a density scan and draws nothing). The forest
        // arm instead rolls `Next(4)` only for type 192 plus the remix
        // `Next(5) == 0` (`:20384-20403`). With a single anchor the whole
        // pass spends exactly these draws, so the RNG state and the grown
        // run length must match the replay for every seed.
        let mut planted = false;
        for seed in 1u64..200 {
            let mut w2 = w.clone();
            let mut rng = Rng(seed);
            pass_vines(&mut w2, &mut rng);
            let mut replay = Rng(seed);
            let expected = if replay.range(0, 5) < 3 {
                replay.range(1, 10) as usize
            } else {
                0
            };
            assert_eq!(rng.0, replay.0, "seed {seed}: the vine draw ledger");
            let grown = (101..110)
                .filter(|&y| {
                    w2.tile(100, y)
                        .is_some_and(|t| t.active() && t.kind == TILE_JUNGLE_VINES)
                })
                .count();
            assert_eq!(grown, expected, "seed {seed}: the Next(1, 10) run length");
            let grew = grown > 0;
            if !grew {
                continue;
            }
            planted = true;
            for y in 101..110 {
                let t = w2.tile(100, y).unwrap();
                if t.active() && t.kind == TILE_JUNGLE_VINES {
                    assert_eq!(t.wall, WALL_DIRT, "vine cell (100,{y}) keeps the wall");
                    assert_eq!(
                        (t.wall_col(), t.wall_row()),
                        (5, 2),
                        "vine cell (100,{y}) keeps the wall autotile frame"
                    );
                    // The C# write is active/type/ClearSlope only — the paint
                    // and the liquid ride the cell untouched (`:20410-20412`).
                    assert_eq!(t.paint(), 7, "vine cell (100,{y}) keeps the paint");
                    assert_eq!(t.liquid, 40, "vine cell (100,{y}) keeps the liquid");
                    assert_eq!(t.slope(), 0, "ClearSlope ran");
                    assert!(!t.half_brick(), "ClearSlope ran");
                } else {
                    // Untouched pocket cells keep everything.
                    assert_eq!(t.wall, WALL_DIRT);
                    assert_eq!((t.wall_col(), t.wall_row()), (5, 2));
                }
            }
            // The grass anchor itself is never rewritten.
            let g = w2.tile(100, 100).unwrap();
            assert!(g.active() && g.kind == TILE_JUNGLE_GRASS);
            break;
        }
        assert!(planted, "a seed grows the jungle vine under the overhang");
    }

    /// The forest arm (`WorldGen.cs:20384-20403`; write `:20374-20378`, type 52) keeps the wall too,
    /// and `ClearSlope` clears a slope/half-brick the free cell may carry.
    #[test]
    fn forest_vines_keep_the_wall_and_clear_the_slope() {
        // `InWorld(x, y, 30)` (`WorldGen.cs:46026`) plus the surface loop's
        // `0..world_surface` bound (height/4): a 200-tall world puts the
        // surface at row 50, so the (100, 40) anchor is inside both gates.
        let mut w = World::new("t".into(), 200, 200);
        let gi = w.index(100, 40);
        w.tiles[gi].kind = 2; // grass
        w.tiles[gi].flags |= FLAG_ACTIVE;
        for y in 41..48 {
            let i = w.index(100, y);
            w.tiles[i].wall = WALL_DIRT;
            w.tiles[i].set_wall_frame(3, 1);
            // A leftover slope + half-brick on the free cell: ClearSlope
            // (`Tile.cs:130-134`) wipes both, the wall stays.
            w.tiles[i].set_slope(3);
            w.tiles[i].flags |= FLAG_HALF_BRICK;
        }
        let mut planted = false;
        for seed in 1u64..200 {
            let mut w2 = w.clone();
            let mut rng = Rng(seed);
            pass_vines(&mut w2, &mut rng);
            let grew = (41..48)
                .any(|y| w2.tile(100, y).is_some_and(|t| t.active() && t.kind == TILE_VINES));
            if !grew {
                continue;
            }
            planted = true;
            for y in 41..48 {
                let t = w2.tile(100, y).unwrap();
                assert_eq!(t.wall, WALL_DIRT, "cell (100,{y}) keeps the wall");
                assert_eq!((t.wall_col(), t.wall_row()), (3, 1));
                if t.active() && t.kind == TILE_VINES {
                    assert_eq!(t.slope(), 0);
                    assert!(!t.half_brick());
                }
            }
            break;
        }
        assert!(planted, "a seed grows the forest vine under the overhang");
    }

    // --- AUDIT 3 c3223: gem_square_frame's resetFrame and 184 arms ----------

    /// c3223 / a19-003: `SquareTileFrame` (`WorldGen.cs:81694-81705`) frames
    /// the centre with `resetFrame: true` and the 8 neighbours with the default
    /// `resetFrame: false` (`TileFrame` `:82837`). `TileFrameImportant` case
    /// 178 (`:86620`): `int num21 = ((!resetFrame) ? (tileCache.frameY % 54) :
    /// (genRand.Next(3) * 18));` — only the centre draws `Next(3)`; a neighbour
    /// 178 reuses `frameY % 54` without touching the RNG and re-bands to
    /// `band + num21` when `frameY` is outside its `[band, band + 36]` window.
    #[test]
    fn gem_square_frame_neighbour_178_uses_frame_y_mod_54_without_a_draw() {
        let mut w = World::new("t".into(), 64, 64);
        // Two solid anchors below (direction 0, band 0): the just-placed
        // centre (30, 30) and a left neighbour (29, 30).
        set_kind(&mut w, 30, 31, 1, true);
        set_kind(&mut w, 29, 31, 1, true);
        set_kind(&mut w, 30, 30, 178, true);
        tile_mut(&mut w, 30, 30).frame_y = 0; // in-band: stays after the draw
        set_kind(&mut w, 29, 30, 178, true);
        tile_mut(&mut w, 29, 30).frame_y = 72; // out of band: 0 + 72 % 54 = 18

        let mut rng = Rng(0xABCD);
        gem_square_frame(&mut w, 30, 30, &mut rng);
        assert_eq!(
            w.tile(29, 30).unwrap().frame_y,
            18,
            "the neighbour re-bands with frameY % 54 (72 % 54 = 18)"
        );
        assert_eq!(
            w.tile(30, 30).unwrap().frame_y,
            0,
            "the centre is in band and keeps its row"
        );
        let mut replay = Rng(0xABCD);
        let _ = replay.range(0, 3); // the centre's `Next(3)` only
        assert_eq!(
            rng.0, replay.0,
            "only the resetFrame:true centre draws Next(3)"
        );

        // The other direction bands (`:86630-86647`): a left anchor picks
        // band 108, a right anchor 162, an above anchor 54; a centre out of
        // its band re-bands to `band + Next(3)*18` and only it draws.
        for (ax, ay, band) in [(29i32, 30i32, 108i16), (31, 30, 162), (30, 29, 54)] {
            let mut w = World::new("t".into(), 64, 64);
            set_kind(&mut w, ax, ay, 1, true); // the solid anchor
            set_kind(&mut w, 30, 30, 178, true);
            tile_mut(&mut w, 30, 30).frame_y = 0; // out of every non-zero band
            let mut rng = Rng(0xABCD);
            gem_square_frame(&mut w, 30, 30, &mut rng);
            let mut replay = Rng(0xABCD);
            let roll = (replay.range(0, 3) * 18) as i16;
            assert_eq!(
                w.tile(30, 30).unwrap().frame_y,
                band + roll,
                "anchor ({ax},{ay}) picks band {band}"
            );
            assert_eq!(rng.0, replay.0, "band {band}: the centre's Next(3) only");
        }
    }

    /// c3223 / a19-004: `TileFrameImportant` case 184 (`WorldGen.cs:86660-86724`)
    /// draws `num20 = Next(3) * 18` (`:86686`) then picks the colour column
    /// from the first moss neighbour — below (`num16`), above (`num17`), left
    /// (`num18`), right (`num19`) — via `GetTileMossColor`; `frameX = 22 * colour`
    /// and an out-of-band `frameY` re-rolls to `band + num20`; no moss
    /// neighbour calls `KillTile(i, j)` (`:86721`).
    #[test]
    fn gem_square_frame_184_reframes_from_the_moss_neighbour_or_dies() {
        let mut w = World::new("t".into(), 64, 64);
        set_kind(&mut w, 30, 30, 184, true);
        tile_mut(&mut w, 30, 30).frame_x = 0;
        tile_mut(&mut w, 30, 30).frame_y = 54; // out of the below band (0..=36)
        set_kind(&mut w, 30, 31, 180, true); // moss below → colour 1 (frameX 22)
        let mut rng = Rng(7);
        gem_square_frame(&mut w, 30, 30, &mut rng);
        let mut replay = Rng(7);
        let roll = (replay.range(0, 3) * 18) as i16;
        {
            let t = w.tile(30, 30).unwrap();
            assert_eq!(t.frame_x, 22, "the below moss colour 1 column");
            assert_eq!(t.frame_y, roll, "the out-of-band row re-rolls to 0 + num20");
        }
        assert_eq!(rng.0, replay.0, "the 184 arm draws exactly one Next(3)");

        // The other moss-neighbour arms (`:86695-86717`): above → band
        // 54..90, left → 108..144, right → 162..198; the colour column is
        // `22 * GetTileMossColor` and an out-of-band row re-rolls to
        // `lo + Next(3)*18`.
        for (nx, ny, moss, colour, lo) in [
            (30i32, 29i32, 179u16, 0i16, 54i16),
            (29, 30, 181, 2, 108),
            (31, 30, 182, 3, 162),
        ] {
            let mut w = World::new("t".into(), 64, 64);
            set_kind(&mut w, 30, 30, 184, true);
            tile_mut(&mut w, 30, 30).frame_x = 0;
            tile_mut(&mut w, 30, 30).frame_y = 0; // out of every band
            set_kind(&mut w, nx, ny, moss, true);
            let mut rng = Rng(7);
            gem_square_frame(&mut w, 30, 30, &mut rng);
            let mut replay = Rng(7);
            let roll = (replay.range(0, 3) * 18) as i16;
            let t = w.tile(30, 30).unwrap();
            assert_eq!(t.frame_x, 22 * colour, "moss {moss}: colour {colour}");
            assert_eq!(t.frame_y, lo + roll, "moss {moss}: re-bands to {lo} + num20");
            assert_eq!(rng.0, replay.0, "moss {moss}: one Next(3)");
        }
        // An in-band frameY inside the chosen band's window is kept as is.
        {
            let mut w = World::new("t".into(), 64, 64);
            set_kind(&mut w, 30, 30, 184, true);
            tile_mut(&mut w, 30, 30).frame_y = 60; // inside the above band 54..=90
            set_kind(&mut w, 30, 29, 179, true);
            let mut rng = Rng(7);
            gem_square_frame(&mut w, 30, 30, &mut rng);
            let t = w.tile(30, 30).unwrap();
            assert_eq!(t.frame_x, 0, "the above moss colour 0 column");
            assert_eq!(t.frame_y, 60, "the in-band row is kept");
        }
        // Neighbour priority (`:86687-86717`): below wins over above/left;
        // above wins over left/right when there is no below moss.
        {
            let mut w = World::new("t".into(), 64, 64);
            set_kind(&mut w, 30, 30, 184, true);
            tile_mut(&mut w, 30, 30).frame_y = 54; // out of the below band (0..=36)
            set_kind(&mut w, 30, 31, 180, true); // below → colour 1
            set_kind(&mut w, 30, 29, 179, true); // above → colour 0
            set_kind(&mut w, 29, 30, 181, true); // left → colour 2
            let mut rng = Rng(7);
            gem_square_frame(&mut w, 30, 30, &mut rng);
            let t = w.tile(30, 30).unwrap();
            assert_eq!(t.frame_x, 22, "below moss wins the colour pick");
            let mut replay = Rng(7);
            let roll = (replay.range(0, 3) * 18) as i16;
            assert_eq!(t.frame_y, roll, "below band re-rolls to 0 + num20");

            let mut w = World::new("t".into(), 64, 64);
            set_kind(&mut w, 30, 30, 184, true);
            tile_mut(&mut w, 30, 30).frame_y = 0;
            set_kind(&mut w, 30, 29, 179, true); // above → colour 0
            set_kind(&mut w, 29, 30, 181, true); // left → colour 2
            set_kind(&mut w, 31, 30, 182, true); // right → colour 3
            let mut rng = Rng(7);
            gem_square_frame(&mut w, 30, 30, &mut rng);
            let t = w.tile(30, 30).unwrap();
            assert_eq!(t.frame_x, 0, "above moss wins over left/right");
            assert_eq!(t.frame_y, 54 + roll, "above band re-rolls to 54 + num20");
        }

        // No moss-coloured neighbour → `KillTile(i, j)`.
        let mut w = World::new("t".into(), 64, 64);
        set_kind(&mut w, 30, 30, 184, true);
        set_kind(&mut w, 30, 31, 1, true); // stone below: not a moss kind
        let mut rng = Rng(7);
        gem_square_frame(&mut w, 30, 30, &mut rng);
        assert!(
            !w.tile(30, 30).unwrap().active(),
            "a 184 with no moss neighbour is killed"
        );
        assert_eq!(w.tile(30, 30).unwrap().kind, 0, "the killed cell clears its kind");
        let mut replay = Rng(7);
        let _ = replay.range(0, 3);
        assert_eq!(rng.0, replay.0, "the kill still spends the arm's Next(3)");
    }

    /// c3222 / a19-005 + a19-006: `TileFrameImportant` case 178's failed
    /// `CheckAndAdjustMultiDirectionalTile` gate calls `KillTile(i, j)`
    /// (`WorldGen.cs:86653-86657`); the worldgen `KillTile` tail
    /// (`:64514-64548`) clears `active`/`halfBrick`, sets `frameX = frameY =
    /// -1`, `ClearBlockPaintAndCoating()`, `frameNumber(0)`, `type = 0`,
    /// `inActive(false)` and runs the recursive `SquareTileFrame(i, j)`
    /// (`:64548`, `resetFrame: true`). `TileFrame`'s inactive head
    /// (`:82847-82852`) clears `halfBrick`, paint/coatings and slope on an
    /// empty cell before the shallow return. The live 184 at (29, 30) survives
    /// its first framing (moss 180 below) and is framed again by the kill's
    /// recursive 3x3, so it spends a second `Next(3)`.
    #[test]
    fn gem_square_frame_failed_anchor_178_kills_through_the_kill_tile_tail() {
        let mut w = World::new("t".into(), 64, 64);
        // A live 184 with moss below (colour 1): survives and stays 184.
        set_kind(&mut w, 29, 30, 184, true);
        set_kind(&mut w, 29, 31, 180, true);
        // The gem with no solid anchor around it: the gate fails.
        set_kind(&mut w, 30, 30, 178, true);
        {
            let t = tile_mut(&mut w, 30, 30);
            t.frame_x = 36;
            t.frame_y = 18;
            t.flags |= FLAG_HALF_BRICK | FLAG_INACTIVE | FLAG_FULLBRIGHT;
            t.set_paint(7);
            t.set_slope(2);
        }
        let gem_idx = w.index(30, 30);
        w.set_frame_number(gem_idx, 3);
        w.set_invisible_block(30, 30, true);
        // An inactive neighbour with stale half-brick/paint/coating/slope.
        {
            let t = tile_mut(&mut w, 30, 29);
            t.flags |= FLAG_HALF_BRICK | FLAG_FULLBRIGHT;
            t.set_paint(9);
            t.set_slope(3);
        }
        w.set_invisible_block(30, 29, true);

        let mut rng = Rng(7);
        gem_square_frame(&mut w, 30, 30, &mut rng);

        let killed = *w.tile(30, 30).unwrap();
        assert!(!killed.active(), "the gated 178 is killed");
        assert_eq!(killed.kind, 0, "KillTile clears the type");
        assert_eq!((killed.frame_x, killed.frame_y), (-1, -1), "frameX/frameY = -1");
        assert!(!killed.half_brick(), "halfBrick(false)");
        assert_eq!(killed.paint(), 0, "ClearBlockPaintAndCoating paint");
        assert!(!killed.fullbright_block(), "Glow coating cleared");
        assert_eq!(killed.slope(), 0, "TileFrame inactive head slope(0)");
        assert!(!w.invisible_block(30, 30), "Echo coating cleared");
        assert!(!killed.inactive(), "inActive(false)");
        assert_eq!(w.frame_number(w.index(30, 30)), 0, "frameNumber(0)");

        let stale = *w.tile(30, 29).unwrap();
        assert!(!stale.half_brick() && stale.paint() == 0 && stale.slope() == 0);
        assert!(!stale.fullbright_block() && !w.invisible_block(30, 29));

        let moss = *w.tile(29, 30).unwrap();
        assert!(moss.active() && moss.kind == 184, "the moss neighbour survives");
        assert_eq!(moss.frame_x, 22, "re-framed to the below moss colour column");

        // Two `Next(3)` draws: the outer 3x3 framing of the 184 and the
        // killed gem's recursive `SquareTileFrame` framing it again.
        let mut replay = Rng(7);
        let _ = replay.range(0, 3);
        let _ = replay.range(0, 3);
        assert_eq!(rng.0, replay.0, "the recursive square framed the 184 again");
    }
}
