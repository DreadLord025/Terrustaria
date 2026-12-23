//! The `Settle Liquids` pass (`WorldGen.cs:16226-16304`,
//! `GenPassNameID.SettleLiquids`, weight 9398.525) — W4-f25, the orphan
//! adoption (`docs/research/12g-f25-settle-liquids.md`). The first real
//! liquid-simulation pass of the generator: the ocean retype sweep, the
//! `QuickWater(3)` bottom-up pre-settle, the `WaterCheck` re-registration and
//! the 10-round `quickSettle` budget loop, all riding the port's
//! [`LiquidSystem`] (the faithful `UpdateLiquid`/`AddWater`/buffer port).
//!
//! Vanilla slot: after Jungle Chests (`:15977`), before Remove Water From
//! Sand (`:16211`). The port's chain groups the later carve/decor family
//! between them, so the step sits immediately before `remove water` — the
//! M5-OCEAN phase-4 neighbourhood — with every liquid-producing pass
//! (Lakes, the ocean family, the jungle/shrine water) already applied.
//!
//! The pass draws no RNG of its own in the classic lane: the `QuickWater`
//! `SettleWaterAt` top-up (`Liquid.cs:899`'s `genRand.Next(30)`) and the
//! `NotTheBees` conversion draws ride the local `Rng::from_seed(world.seed)`
//! stream the pass hands to both, so no other step's stream advances and the
//! insertion stays ledger-neutral.
//!
//! Documented deviations (ANALYSIS "The Settle Liquids pass (W4-f25)"):
//! - The per-pass [`LiquidSystem`] instance stands in for the C# statics;
//!   `ClearPendingLiquid` + the `numLiquid == 0` exit invariant
//!   (`WorldGenerator.cs:508`) make the instance boundary equivalent.
//! - `Skyblock.denyAllGeneration` (`:16228`) and the `noTraps` boulder arms
//!   (`Liquid.cs:109-112`/`:139-142`) are special-seed bodies the d107/c30
//!   lanes own — flag-gated, classic no-ops here. `extraLiquid`
//!   (`:16241-16245`, F025 c3366) IS modelled: `DoExtraLiquidAddLiquid`
//!   (`:1591-1637`) runs after the ocean retype sweep and before
//!   `NotTheBees` on the same seeded `genRand` stream. `notTheBees`
//!   (`:16246-16249`) IS modelled: the conversion runs before `QuickWater(3)`
//!   (see the pass body).
//! - `GenVars.shimmerPosition` is d102's Shimmer-pass product (unmerged at
//!   this landing): the `ShimmerRemoveWater` arms read the port's
//!   `GenVars.shimmer_position` seam (`None` until d102's step writes it —
//!   the C# `Vector2D.Zero` reset, `WorldGen.cs:7039`, makes the arm a
//!   corner no-op on a classic world either way).
//! - `Main.tileSolid[484] = false` (`WorldGen.cs:16303`, F432 c3367):
//!   the C# pass tail clears RollingCactus 484's solidity right after
//!   `worldGenTilesIgnoreWater(ignoreSolids: false)` (`:16302`) and it stays
//!   non-solid until a later `SetBoulderSolidity(true)`
//!   (`WorldGen.cs:11035-11046`; e.g. the PotsGraveyardsAndBoulderPiles
//!   noTraps arm `:18140`, the Traps pass `:18911`, `:19619`), affecting
//!   any `tileSolid[484]` query in between. The port models the live slot as
//!   `World::tile_solid_484` (mirrored on `LiquidSystem::boulder_484_solid`
//!   and read by `kind_solid`): the `gen_settle_loop` tail applies the
//!   `:16303`/`:21484` poke, `cleanup::final_cleanup` the `:22337` one, and
//!   the `SetBoulderSolidity(true)` sites (Traps tail, Piles tail,
//!   `finish_no_traps`) restore it. A witness test pins the post-pass
//!   non-solid state.
//!
//! W4-f25 g46 liquid-union (2026-11-21, research/70 carried on
//! `task/W4-g46-liquid-evaporation` @ 9bc722e5f): at the liquid merge this
//! driver DEDUPES onto the g46-union `LiquidSystem` surfaces — the private
//! `quick_water`/`settle_water_at`/`attempt_to_move`/`shimmer_remove_water`/
//! `in_any_potential_dungeon_bounds` copies DELETE onto
//! `LiquidSystem::quick_water`/`gen_settle_loop` + the
//! `set_gen_settle_context`/`set_gen_shimmer_position`/
//! `set_gen_dungeon_context` seams (the export surface f25 landed is
//! ALREADY carried there, the R-12-5 addendum); the ocean retype sweep +
//! `LiquidInteractionsCleanup` stay driver-local (the union quick_water
//! documents the cleanup as the gen driver's). The ORIGIN-wall dungeon
//! fix (`Liquid.cs:152`/`:188`) is applied HERE pre-merge — both copies
//! now agree. The world-hash pins RE-DERIVE at the union gate (the real
//! DelWater drain/tail + swap-remove buffer + this fix move the gen
//! output); the gen-side `edit_kills` drain choice is DISCARD (the
//! worldgen has no loot side channel — the `square_tile_frame_gen`
//! precedent), recorded in 12g.

use crate::liquid::{GenDungeonContext, LiquidSystem};
use crate::seeds::MicroSeedFlags;
use crate::tile::{LiquidKind, Tile};
use crate::world::World;

use super::noise::Rng;
use super::pipeline::GenVars;

/// `WorldGen.oceanDepths` (`WorldGen.cs:10989-11000`): above `oceanLevel`
/// and within `beachDistance` of either edge.
fn ocean_depths(x: i32, y: i32, width: i32, ocean_level: f64) -> bool {
    if y as f64 > ocean_level {
        return false;
    }
    // `WorldGen.beachDistance` = 380 (`WorldGen.cs:4058`).
    x < 380 || x > width - 380
}

/// The pass body (`WorldGen.cs:16226-16304`). `remix` rides
/// `WorldGen.remixWorldGen` (the `SettleWaterAt` lava-retype arm and the
/// `LavaCheck` desert-strip gate); a classic world passes `false`.
pub(crate) fn settle_liquids(world: &mut World, gv: &GenVars, remix: bool) {
    let (width, height) = (world.width, world.height);
    // `WorldGen.oceanLevel` (`WorldGen.cs:4447`): `(worldSurface +
    // rockLayer) / 2 + 40`.
    let ocean_level = (world.world_surface + world.rock_layer) / 2.0 + 40.0;

    // --- the ocean retype sweep (`:16137-16146`) ---------------------------
    // Every ocean-depths cell holding a non-water liquid becomes water.
    for i in 0..width {
        for j in 0..height {
            if ocean_depths(i, j, width, ocean_level) {
                let idx = world.index(i, j);
                let t = &mut world.tiles[idx];
                if t.liquid > 0 && t.liquid_kind() != LiquidKind::Water {
                    t.clear_liquid_kind();
                }
            }
        }
    }

    // `WorldGen.genRand` for the rest of the pass: the extraLiquid sweep
    // (`:16241-16245`), `NotTheBees` (`:16246-16249`) and the `QuickWater`
    // top-ups share the one seeded stream in C# order.
    let mut gen_rng = Rng::from_seed(world.seed);
    // `WorldGen.cs:16241-16245` — the `extraLiquid` seed's
    // `DoExtraLiquidAddLiquid()` runs AFTER the ocean retype sweep and
    // BEFORE `NotTheBees()`; its `genRand` draws continue into the
    // conversion and `QuickWater`.
    if world.micro_seeds.contains(MicroSeedFlags::EXTRA_LIQUID) {
        do_extra_liquid_add_liquid(world, gv, &mut gen_rng, remix);
    }

    // `WorldGen.NotTheBees()` (`:16246-16249`) — the notTheBees seed's
    // whole-world honey conversion runs BEFORE `QuickWater(3)`; the
    // `settle_liquids_again` head (`liquids.rs:308-324`) is the twin. The
    // conversion self-gates on the seed flag (a classic world draws nothing,
    // so the stream below stays the plain seeded one), and its draws continue
    // into `QuickWater` (`Liquid.cs:899`'s `WorldGen.genRand.Next(30)` top-up)
    // — one stream serves both. `not_the_bees` only reads
    // `opts.flags`/`opts.micro_flags`, which `run` stamps 1:1 onto
    // `world.seeds`/`world.micro_seeds` (`pipeline.rs:6848-6849`), so the
    // options shim built here carries them verbatim.
    {
        let opts = super::GenOptions {
            seed: world.seed,
            width: world.width,
            height: world.height,
            flags: world.seeds,
            micro_flags: world.micro_seeds,
            ..Default::default()
        };
        super::not_the_bees::not_the_bees(world, gv, &mut gen_rng, &opts);
    }

    // The per-pass instance — the C# statics' stand-in (module doc). The C3-4
    // dedupe: this driver now rides the union `LiquidSystem` engine end to
    // end. `set_gen_settle_context` arms the STRICT `generatingWorld` flag,
    // the remix band and the Terrain step's water/lava lines, so the union
    // `SettleWaterAt` keeps BOTH generation re-types (the water-below-line
    // -> lava and the dungeon wall -> water) the old local copy carried.
    let mut sys = LiquidSystem::new(world);
    sys.set_gen_settle_context(gv.water_line, gv.lava_line, remix);
    sys.set_gen_shimmer_position(gv.shimmer_position);
    // `GenVars.dungeonGenVars` on a classic world has one entry — the
    // potential outer bounds the local copy used to test inline.
    sys.set_gen_dungeon_context(Some(dungeon_context(world, gv)));

    // `Liquid.worldGenTilesIgnoreWater(ignoreSolids: true)` (`:16250`).
    sys.world_gen_tiles_ignore_water(true);
    // `Liquid.QuickWater(3)` (`:16251`) — the union engine's bottom-up sweep
    // (the `ShimmerRemoveWater` arms are `generatingWorld`-gated inside and
    // now read the armed context). It continues the stream the conversion
    // above advanced (`gen_rng`), exactly like the C# `WorldGen.genRand`.
    sys.quick_water(world, &mut gen_rng.0, 3, -1);
    // `WorldGen.LiquidInteractionsCleanup` (`:144-147`) — inside `QuickWater`,
    // after the post-sweep shimmer arm; it stays driver-local (the union
    // quick_water documents it as the gen driver's). The C# call is gated on
    // `WorldGen.generatingWorld && !Main.skyblockWorld` (`Liquid.cs:144`);
    // this driver only runs as a generation pass (the `Settle Liquids` step
    // and tests), so `generatingWorld` is inherently up here and the skyblock
    // half is the one that can differ — a skyblock world keeps its 56/659
    // merge blocks (vanilla never runs the strip there).
    if !world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK) {
        liquid_interactions_cleanup(world);
    }

    // --- the settle loop (`WorldGen.cs:16158-16206`) -----------------------
    // The union engine owns `WaterCheck` re-registration, `quickSettle` up,
    // the 10 rounds with the `num3 * 5` budget, `ClearPendingLiquid` and the
    // `quickSettle` down at the tail.
    sys.gen_settle_loop(world, &mut gen_rng.0);

    sys.world_gen_tiles_ignore_water(false);
    // `Main.tileSolid[484] = false` (`WorldGen.cs:16303`) — the live
    // `World::tile_solid_484` slot is cleared by the `gen_settle_loop` tail
    // (module doc, F432 c3367); the C# restore sites are
    // `SetBoulderSolidity` (`:11035-11046`).
}

/// `SecretSeed.DoExtraLiquidAddLiquid` (`WorldGen.cs:1591-1637`): the
/// `extraLiquid` seed floods the 40-tile-margin interior on the pass's
/// `genRand` stream. `skyblockWorldGen` returns before any draw
/// (`:1593-1596`). The else-if chain is the C#'s verbatim:
/// * `wall == 0 && j < worldSurface`: `Next(3) == 0` -> fill (`:1606-1612`);
/// * `j > UnderworldLayer`: `!remix && Next(4) == 0` -> fill (`:1613-1619`;
///   the `!remixWorldGen` short-circuit skips the draw on a remix world);
/// * `wall == 216 || wall == 187`: `Next(3) == 0` -> fill (`:1620-1626`);
/// * otherwise `Next(3) != 0`: a dry wall-86 cell becomes honey
///   (`:1629-1632`) and the cell fills (`:1633`).
pub(crate) fn do_extra_liquid_add_liquid(
    world: &mut World,
    gv: &GenVars,
    rng: &mut Rng,
    remix: bool,
) {
    if world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK) {
        return;
    }
    let dual = world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS);
    let underworld_layer = world.height - 200; // Main.UnderworldLayer (`Main.cs:3000`)
    let world_surface = world.world_surface;
    let (width, height) = (world.width, world.height);
    for i in 40..width - 40 {
        for j in 40..height - 40 {
            let idx = world.index(i, j);
            let wall = world.tiles[idx].wall;
            if world.tiles[idx].active() || (dual && is_considered_any_dungeon_wall(wall, gv)) {
                continue;
            }
            if wall == 0 && (j as f64) < world_surface {
                if rng.range(0, 3) == 0 {
                    world.tiles[idx].liquid = u8::MAX;
                }
            } else if j > underworld_layer {
                if !remix && rng.range(0, 4) == 0 {
                    world.tiles[idx].liquid = u8::MAX;
                }
            } else if wall == 216 || wall == 187 {
                if rng.range(0, 3) == 0 {
                    world.tiles[idx].liquid = u8::MAX;
                }
            } else if rng.range(0, 3) != 0 {
                let t = &mut world.tiles[idx];
                if t.liquid == 0 && wall == 86 {
                    t.set_liquid_kind(LiquidKind::Honey);
                }
                t.liquid = u8::MAX;
            }
        }
    }
}

/// `SecretSeed.DoExtraLiquidAddBubbleBlocks` (`WorldGen.cs:1639-1800`): the
/// `extraLiquid` seed's pre-logs arm, called from the
/// `FallenLogsAndWaterFeatures` pass head (`:18646-18650`, before the
/// `!noSurface` gate) when `extraLiquid && !roundLandmasses`. `skyblockWorldGen`
/// returns before anything happens (`:1643-1646`).
///
/// Order: save `tileSolid[225]`, force it solid, `Liquid.QuickWater(-2)`; on
/// remix, the drain retry loop zeroes the `[w*0.38, w*0.62+15) x [h-200,
/// h-125)` box, re-runs `QuickWater(-2)` and repeats until the box around the
/// centre column's first solid row is dry (`:1650-1690`); restore
/// `tileSolid[225]` (`:1691`). Then `maxTilesX * 20` rolls of the bubble
/// square: the `[100, w-100) x [100, h-100)` centre, the spawn-area-sized
/// radius (`Next(10, 31)` or `Next(20, 31)` on teamBasedSpawns), the
/// shimmer/dual-dungeon skips, the half-way radius halving, the
/// `IsTileNearby(379, r + 15)` veto, the border/interior scan (the `num15`
/// mass and `num16` rim count, the border active-kind + wall 86/62 veto), the
/// border fill (`PlaceTile(379)` on inactive rim cells, slope/halfBrick
/// clear, liquid 0, fullbright), and the `ExtraLiquidBubbleSquare` landmass
/// entry (`:1692-1789`). Finally every solid cell inside the 15-tile margin
/// loses its liquid (`:1790-1799`).
pub(crate) fn do_extra_liquid_add_bubble_blocks(
    world: &mut World,
    gv: &mut GenVars,
    rng: &mut Rng,
) {
    use crate::seeds::{MicroSeedFlags, SeedFlags};
    use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK};

    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let (width, height) = (world.width, world.height);
    // `:1647-1649` — save tileSolid[225], force it solid for the QuickWater.
    let hive_was_solid = world.tile_solid_225;
    world.tile_solid_225 = true;
    let mut sys = LiquidSystem::new(world);
    sys.set_gen_settle_context(gv.water_line, gv.lava_line, remix);
    sys.set_gen_shimmer_position(gv.shimmer_position);
    sys.set_gen_dungeon_context(Some(dungeon_context(world, gv)));
    // `Liquid.QuickWater(-2)` (`Liquid.cs:104-148`) + its
    // `LiquidInteractionsCleanup` tail (`:144-147`): `generatingWorld` is up
    // and the skyblock early-out returned above.
    sys.quick_water(world, &mut rng.0, -1, -1);
    liquid_interactions_cleanup(world);
    if remix {
        // `:1650-1690` — the remix drain retry.
        let n1 = (width as f64 * 0.38) as i32;
        let n2 = (width as f64 * 0.62) as i32;
        let n3 = height - 135;
        let mut flag2 = true;
        while flag2 {
            for i in n1..n2 + 15 {
                for j in (height - 200)..(n3 + 10) {
                    if let Some(t) = world.tile_mut(i, j) {
                        t.liquid = 0;
                    }
                }
            }
            sys.quick_water(world, &mut rng.0, -1, -1);
            liquid_interactions_cleanup(world);
            flag2 = false;
            // `:1667-1688` — the first solid row under the centre column,
            // then the `+/-40 x +/-10` liquid probe below it.
            let n4 = width / 2;
            let mut n5 = height - 10;
            while solid_tile_bubble(world, n4, n5) {
                n5 -= 1;
            }
            let n6 = n5 + 1;
            'drain: for k in (n4 - 40)..=(n4 + 40) {
                for l in (n6 - 10)..=(n6 + 10) {
                    if world.tile(k, l).is_some_and(|t| t.liquid > 0) {
                        flag2 = true;
                        break 'drain;
                    }
                }
            }
        }
    }
    // `:1691` — `Main.tileSolid[225] = flag`.
    world.tile_solid_225 = hive_was_solid;
    let num7 = width * 20;
    let num8 = 10;
    let num9 = 30;
    let mut min_value = num8;
    let mut num10 = num9;
    let num11 = 15;
    if world
        .micro_seeds
        .contains(MicroSeedFlags::TEAM_BASED_SPAWNS)
    {
        min_value = 20;
        num10 = 30;
    }
    let dual = world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS);
    let dual_sets = if dual {
        super::not_the_bees::dual_dungeon_tile_sets(gv)
    } else {
        None
    };
    let remix_low = gv.layers().rock_low as i32;
    let remix_high = height - 350;
    let world_surface = world.world_surface;
    let spawn_randomized = gv.world_spawn_has_been_randomized;
    let underworld_layer = height - 200;
    let (shimmer_x, shimmer_y) = gv.shimmer_position.unwrap_or((0, 0));
    for m in 0..num7 {
        let mut flag3 = false;
        let num12 = rng.range(100, width - 100);
        let num13 = rng.range(100, height - 100);
        let mut num14 = if is_considered_the_spawn_area(
            remix,
            spawn_randomized,
            world_surface,
            remix_low,
            remix_high,
            underworld_layer,
            num13,
        ) {
            rng.range(min_value, num10 + 1)
        } else {
            rng.range(num8, num9 + 1)
        };
        // `:1710` — the shimmer circle (`Vector2D.Distance`) and the
        // dual-dungeon skip (`SkipOnDualDungeons`).
        let dx = (num12 - shimmer_x) as f64;
        let dy = (num13 - shimmer_y) as f64;
        if (dx * dx + dy * dy).sqrt() < 100.0
            || super::not_the_bees::skip_on_dual_dungeons(
                world,
                gv,
                num12,
                num13,
                dual,
                dual_sets.as_ref(),
            )
        {
            continue;
        }
        // `:1714-1717` — the second half of the attempts halves the radius.
        if m > num7 / 2 {
            num14 /= 2;
        }
        // `:1718-1721` — `IsTileNearby(379, num14 + 15)`.
        if super::traps::is_tile_nearby(world, num12, num13, 379, num14 + num11) {
            continue;
        }
        // `:1722-1760` — the border/interior solidity scan.
        let mut num15: f32 = 0.0;
        let mut num16 = 0;
        'scan: for n in (num12 - num14)..=(num12 + num14) {
            for num17 in (num13 - num14)..=(num13 + num14) {
                let border = n == num12 - num14
                    || n == num12 + num14
                    || num17 == num13 - num14
                    || num17 == num13 + num14;
                let tile = world.tile(n, num17).copied().unwrap_or_default();
                let solid = solid_tile_bubble(world, n, num17);
                if border {
                    if solid {
                        num16 += 1;
                    }
                    if tile.active()
                        && (!solid
                            || matches!(tile.kind, 10 | 192 | 384 | 189 | 196 | 460 | 48 | 232)
                            || crate::tiledata::SET_BOULDERS.has(tile.kind))
                    {
                        flag3 = true;
                    }
                }
                if solid {
                    num15 += 0.334;
                } else if tile.liquid > 0 {
                    num15 += 1.0;
                }
                if tile.wall == 86 || tile.wall == 62 {
                    flag3 = true;
                }
                if flag3 {
                    break 'scan;
                }
            }
        }
        // `:1761` — the veto + the mass/rim gates (integer division then the
        // mass threshold cast to float, as in the C#).
        let diag = num14 * 2 + 1;
        if flag3 || num15 < (diag * diag / 2) as f32 || num16 < diag / 3 {
            continue;
        }
        // `:1765-1781` — the border fill + the box's liquid/fullbright sweep.
        for num18 in (num12 - num14)..=(num12 + num14) {
            for num19 in (num13 - num14)..=(num13 + num14) {
                let border = num18 == num12 - num14
                    || num18 == num12 + num14
                    || num19 == num13 - num14
                    || num19 == num13 + num14;
                if let Some(t) = world.tile_mut(num18, num19) {
                    if border {
                        if !t.active() {
                            // `PlaceTile(num18, num19, 379)` (`:1773`): the
                            // generic place arm on an empty cell sets active +
                            // type 379.
                            t.flags |= FLAG_ACTIVE;
                            t.kind = 379;
                        }
                        t.set_slope(0);
                        t.flags &= !FLAG_HALF_BRICK;
                    }
                    t.liquid = 0;
                    t.flags |= FLAG_FULLBRIGHT;
                }
            }
        }
        // `:1782-1788` — the landmass ledger entry.
        gv.landmass_data.push(super::skyblock::LandmassData {
            data_type: super::skyblock::LandmassDataType::ExtraLiquidBubbleSquare,
            position: (num12 as f32, num13 as f32),
            radius_or_half_size: num14,
            style: 0,
            extra_data: 0,
        });
    }
    // `:1790-1799` — every solid cell inside the 15-tile margin loses liquid.
    for num20 in num11..(width - num11) {
        for num21 in num11..(height - num11) {
            if solid_tile_bubble(world, num20, num21) {
                if let Some(t) = world.tile_mut(num20, num21) {
                    t.liquid = 0;
                }
            }
        }
    }
}

/// `WorldGen.IsConsideredTheSpawnArea` (`WorldGen.cs:1802-1821`): the remix
/// band `(remixSurfaceLayerLow, remixSurfaceLayerHigh)`; otherwise the
/// `worldSpawnHasBeenRandomized || !isThereAWorldSurface` arm
/// `(worldSurface, UnderworldLayer)`, else `y < worldSurface`.
fn is_considered_the_spawn_area(
    remix: bool,
    spawn_randomized: bool,
    world_surface: f64,
    remix_low: i32,
    remix_high: i32,
    underworld_layer: i32,
    y: i32,
) -> bool {
    if remix {
        return y > remix_low && y < remix_high;
    }
    // `Main.isThereAWorldSurface` = `worldSurface > 50.0` (`Main.cs:2998`).
    if spawn_randomized || world_surface <= 50.0 {
        return (y as f64) > world_surface && y < underworld_layer;
    }
    (y as f64) < world_surface
}

/// `Main.tileSolid[type]` with the live Hive 225 / RollingCactus 484 slots
/// (`World::tile_solid_225` / `World::tile_solid_484`).
fn bubble_kind_solid(world: &World, kind: u16) -> bool {
    match kind {
        225 => world.tile_solid_225,
        484 => world.tile_solid_484,
        _ => crate::tiledata::TILE_SOLID.has(kind),
    }
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`) reading the live
/// `Main.tileSolid[225]/[484]` slots; an out-of-world read falls through the
/// C# catch to false.
fn solid_tile_bubble(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && bubble_kind_solid(world, t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// `DungeonUtils.IsConsideredAnyDungeonWall(wall, allDungeons: true)`
/// (`GameContent/Generation/Dungeon/DungeonUtils.cs:1870-1892`): the base
/// `Main.wallDungeon` set plus the dual-dungeon styles' wall extensions.
/// The port's `DualDungeonSetup.styles` carries the `SnakeStyle` subset
/// (the brick wall — the same ledger `not_the_bees::skip_on_dual_dungeons`
/// reads), so the edge/glass wall extensions are not represented.
fn is_considered_any_dungeon_wall(wall: u16, gv: &GenVars) -> bool {
    if wall > 0 && super::dungeon_features::is_dungeon_wall(wall) {
        return true;
    }
    gv.dual_dungeons.as_ref().is_some_and(|setup| {
        setup
            .styles
            .iter()
            .flatten()
            .any(|s| s.brick_wall == wall)
    })
}

/// `WorldGen.LiquidInteractionsCleanup` (`WorldGen.cs:23936-24063`): every
/// obsidian 56 / shimmer-block 659 cell is cleared and refilled to 255 with
/// the single liquid kind its open neighbours hold (a mixed neighbourhood
/// keeps the block; an empty one defaults by block type — 56 → lava,
/// 659 → shimmer). The `:24017-24020` up-neighbour shimmer arm increments
/// the WATER counter (`num5++`) — a C# quirk kept verbatim.
pub(crate) fn liquid_interactions_cleanup(world: &mut World) {
    for i in 1..world.width - 2 {
        for j in 1..world.height - 2 {
            let idx = world.index(i, j);
            let tile = world.tiles[idx];
            if !tile.active() || (tile.kind != 56 && tile.kind != 659) {
                continue;
            }
            world.tiles[idx].liquid = 0;
            world.tiles[idx].clear_liquid_kind();
            // The four neighbours' kinds — only an INACTIVE liquid cell
            // contributes (`:23953-23956`).
            let kind_of = |t: Tile| -> i32 {
                if !t.active() && t.liquid > 0 {
                    kind_code(t.liquid_kind()) as i32
                } else {
                    -1
                }
            };
            let num = kind_of(at(world, i - 1, j));
            let num2 = kind_of(at(world, i + 1, j));
            let num3 = kind_of(at(world, i, j - 1));
            let num4 = kind_of(at(world, i, j + 1));
            // The per-kind neighbour counters (`:23957-24024`), verbatim:
            // water → num5, lava → num6, honey → num7, shimmer → num8 —
            // EXCEPT the UP neighbour's shimmer arm (`:24017-24020`) which
            // the C# writes as `num5++` (a water increment), a quirk kept 1:1.
            let (mut num5, mut num6, mut num7, mut num8) = (0, 0, 0, 0);
            if num == 0 { num5 += 1; }
            if num2 == 0 { num5 += 1; }
            if num3 == 0 { num5 += 1; }
            if num4 == 0 { num5 += 1; }
            if num == 1 { num6 += 1; }
            if num2 == 1 { num6 += 1; }
            if num3 == 1 { num6 += 1; }
            if num4 == 1 { num6 += 1; }
            if num == 2 { num7 += 1; }
            if num2 == 2 { num7 += 1; }
            if num3 == 2 { num7 += 1; }
            if num4 == 2 { num7 += 1; }
            if num == 3 { num8 += 1; }
            if num2 == 3 { num8 += 1; }
            if num3 == 3 { num5 += 1; } // the :24019 quirk (water, not shimmer)
            if num4 == 3 { num8 += 1; }
            let mixed = (num5 > 0 && (num6 > 0 || num7 > 0 || num8 > 0))
                || (num6 > 0 && (num5 > 0 || num7 > 0 || num8 > 0))
                || (num7 > 0 && (num5 > 0 || num6 > 0 || num8 > 0))
                || (num8 > 0 && (num5 > 0 || num6 > 0 || num7 > 0));
            if mixed {
                continue;
            }
            let mut liquid_type: u8 = 0;
            if num5 == 0 && num6 == 0 && num7 == 0 && num8 == 0 {
                liquid_type = match tile.kind {
                    56 => 1,
                    659 => 3,
                    _ => 0,
                };
            }
            if num5 > 0 {
                liquid_type = 0;
            } else if num6 > 0 {
                liquid_type = 1;
            } else if num7 > 0 {
                liquid_type = 2;
            } else if num8 > 0 {
                liquid_type = 3;
            }
            // `tile.ClearEverything()` (`Tile.cs:110-121`) then the refill:
            // the headers that live in the port's `World` side tables (paint/
            // coating `extras`, the four wire channels) clear with it.
            world.tiles[idx] = Tile::default();
            world.set_extras_at(idx, 0);
            for color in [
                crate::wiring::WireColor::Red,
                crate::wiring::WireColor::Blue,
                crate::wiring::WireColor::Green,
                crate::wiring::WireColor::Yellow,
            ] {
                world.wires.set(i, j, color, false);
            }
            world.tiles[idx].liquid = u8::MAX;
            set_kind_code(&mut world.tiles[idx], liquid_type);
        }
    }
}

/// The `GenVars.dungeonGenVars` carry: one outer potential-bounds entry per
/// dungeon (`DungeonUtils.InAnyPotentialDungeonBounds` walks every entry,
/// `DungeonUtils.cs:2141-2153`). On a dual-dungeon world the two
/// `gv.dual_dungeons.dungeons[i].outer` hitboxes are the two entries and
/// `extra_dungeon_walls` is the union of each style's `BrickWallType` +
/// `ExtraWallTypes` (`DungeonCrawler.cs:164,175-181`, `DungeonTileSets::build`)
/// that `IsConsideredDungeonWall(allDungeons: true)` (`:1944-1951`) reads; a
/// classic world keeps one rect (`dungeonSide` via `gv.dungeon_side_left`,
/// `DungeonCrawler.cs:109`) and no style extensions.
pub(crate) fn dungeon_context(world: &World, gv: &GenVars) -> GenDungeonContext {
    if let Some(setup) = gv.dual_dungeons.as_ref() {
        let outer_bounds = setup
            .dungeons
            .iter()
            .map(|d| (d.outer.left(), d.outer.top(), d.outer.right(), d.outer.bottom()))
            .collect();
        let extra_dungeon_walls = super::not_the_bees::dual_dungeon_tile_sets(gv)
            .map(|sets| sets.is_dungeon_wall)
            .unwrap_or_default();
        return GenDungeonContext { outer_bounds, extra_dungeon_walls };
    }
    let entrance_underground = world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        || world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE);
    let (_inner, outer) = super::dungeon_genvars::create_potential_dungeon_bounds(
        world.width,
        world.height,
        world.world_surface,
        world.surface_high,
        world.height - 200,
        gv.dungeon_side_left,
        entrance_underground,
    );
    GenDungeonContext {
        outer_bounds: vec![(outer.left(), outer.top(), outer.right(), outer.bottom())],
        extra_dungeon_walls: Vec::new(),
    }
}

/// The C# `Main.tile[x, y]` indexer never returns null in-world; an
/// out-of-world read degrades to the default (empty, non-solid) tile.
#[inline]
fn at(world: &World, x: i32, y: i32) -> Tile {
    world.tile(x, y).copied().unwrap_or_default()
}

/// `Tile.liquidType()`'s 0..=3 code (the cleanup's neighbour comparison).
#[inline]
fn kind_code(k: LiquidKind) -> u8 {
    match k {
        LiquidKind::Water => 0,
        LiquidKind::Lava => 1,
        LiquidKind::Honey => 2,
        LiquidKind::Shimmer => 3,
    }
}

#[inline]
fn set_kind_code(t: &mut Tile, code: u8) {
    t.set_liquid_kind(match code {
        1 => LiquidKind::Lava,
        2 => LiquidKind::Honey,
        3 => LiquidKind::Shimmer,
        _ => LiquidKind::Water,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    /// A 40×240 basin: stone floor at y=25, walls at x=0/39, open air above.
    fn basin() -> World {
        // The world is 240 tall so the fixture content sits ABOVE the C#
        // `Main.UnderworldLayer = maxTilesY - 200` (`Main.cs:3000`, the
        // evaporation band of `Liquid.cs:466`): a 30-tall world puts every
        // row below its own underworld line and the settle loop evaporates
        // the water it is meant to level. The real gen world is 1200 tall.
        let mut w = World::new("settle".into(), 40, 240);
        for x in 0..40 {
            for y in 25..30 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.world_surface = 10.0;
        w.rock_layer = 15.0;
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    fn gv() -> GenVars {
        let mut g = GenVars::default();
        // The Shimmer pass runs before Settle Liquids in the real chain and
        // publishes `GenVars.shimmerPosition` (`pipeline.rs:3258`,
        // `WorldGen.cs:15241`). `None` is the C# `Vector2D.Zero` reset
        // (`:7039`), which makes the `QuickWater` head arm (`Liquid.cs:108`,
        // c0581 B2) clear the zeroed top-left quarter-disc — the whole 40×240
        // fixture. Park it far outside the world.
        g.shimmer_position = Some((1000, 1000));
        g.water_line = 20;
        g.lava_line = 24;
        g
    }

    fn total(w: &World) -> i64 {
        w.tiles.iter().map(|t| t.liquid as i64).sum()
    }

    #[test]
    fn the_pass_settles_a_suspended_pool_and_clears_the_queue() {
        // A 255-water column hanging in the air above the basin floor: the
        // QuickWater drop lands it on the floor, the settle loop levels it,
        // and ClearPendingLiquid empties the active list (the
        // WorldGenerator.cs:508 invariant).
        let mut w = basin();
        let i = w.index(20, 10);
        w.tiles[i].liquid = 255;
        w.mark_chunk(20, 10);
        let before = total(&w);
        settle_liquids(&mut w, &gv(), false);
        // The water reached the floor row (y=24, just above the stone).
        let floor: i64 = (1..39).map(|x| w.tiles[w.index(x, 24)].liquid as i64).sum();
        assert!(floor > 0, "the pool settled onto the floor ({floor})");
        assert_eq!(w.tiles[w.index(20, 10)].liquid, 0, "the origin emptied");
        // Mass is conserved up to the settle loop's >250 top-ups (the C#'s
        // own quickSettle bumps) — never lost.
        assert!(total(&w) >= before, "no liquid vanished");
    }

    #[test]
    fn the_ocean_retype_sweep_turns_lava_to_water() {
        // An ocean-depths cell (x < 380, above oceanLevel) holding lava is
        // retyped to water by the :16137-16146 sweep before any settling.
        let mut w = basin();
        // oceanLevel = (10 + 15)/2 + 40 = 52.5 — every row of the 30-tall
        // basin is above it, and x=2 is inside the left beachDistance.
        let i = w.index(2, 24);
        w.tiles[i].liquid = 100;
        w.tiles[i].set_liquid_kind(LiquidKind::Lava);
        settle_liquids(&mut w, &gv(), false);
        // Whatever liquid remains in the left ocean column is water-typed.
        for y in 0..30 {
            let t = w.tiles[w.index(2, y)];
            if t.liquid > 0 {
                assert_eq!(t.liquid_kind(), LiquidKind::Water, "ocean lava retyped at y{y}");
            }
        }
    }

    #[test]
    fn the_pass_is_deterministic() {
        let build = || {
            let mut w = basin();
            for (x, y) in [(10, 8), (20, 10), (30, 6)] {
                let i = w.index(x, y);
                w.tiles[i].liquid = 200;
                w.mark_chunk(x, y);
            }
            w
        };
        let mut a = build();
        let mut b = build();
        settle_liquids(&mut a, &gv(), false);
        settle_liquids(&mut b, &gv(), false);
        assert_eq!(a.tiles, b.tiles, "a == b");
    }

    #[test]
    fn the_cleanup_refills_a_lone_obsidian_block() {
        // LiquidInteractionsCleanup (:23936-24063): an obsidian 56 with only
        // water neighbours is cleared and refilled to 255 water.
        let mut w = basin();
        let i = w.index(20, 24);
        w.tiles[i] = Tile { kind: 56, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let j = w.index(19, 24);
        w.tiles[j].liquid = 100; // water, inactive cell
        liquid_interactions_cleanup(&mut w);
        let t = w.tiles[i];
        assert!(!t.active(), "the block was cleared");
        assert_eq!(t.liquid, 255);
        assert_eq!(t.liquid_kind(), LiquidKind::Water);
    }

    /// W4-f25 g46 union fix (research/70 step 6): the `SettleWaterAt`
    /// dungeon re-type reads the ORIGIN cell's wall — the C# `tile`
    /// reference binds at `:152` and `:188` reads `tile.wall`, NOT the
    /// landing cell's (the bounds test DOES read the landing cell).
    /// Fixture: on the 40x240 basin with `world_surface = 0` the potential
    /// bounds are x 22..30, y 10..30 (width clamp: `right = clamp_x(38)` =
    /// `maxTilesX-10`; height: `top = clamp_y(10)`, `bottom = clamp_y(30)`).
    /// A FULL-WIDTH stone shelf at y=11
    /// holds the pool on row 10 (a partial shelf would let the fan's
    /// hole-scan walk the mass off the edge — the `flag7` escape); the
    /// origin (25, 9) — OUTSIDE the bounds — carries water 200 behind a
    /// dungeon wall 7 and drops onto (25, 10) INSIDE the bounds, below
    /// `waterLine = 5` (the classic retype fires, b = 1). The ORIGIN
    /// wall 7 re-types it back to water; the pre-fix landing-wall read
    /// (wall 0) left it lava. The fan finds no hole (every below-cell is
    /// the shelf), so the whole 200 lands on (25, 10) and the settle
    /// loop levels it across the row — the landing cell stays wet.
    /// WRITTEN NOT RUN (code-only round).
    #[test]
    fn w4_f25_g46_the_dungeon_retype_reads_the_origin_wall() {
        let shelf = |w: &mut World| {
            for x in 0..40 {
                let s = w.index(x, 11);
                w.tiles[s] = Tile { kind: 1, ..Default::default() };
                w.tiles[s].flags |= FLAG_ACTIVE;
            }
        };
        let mut w = basin();
        w.world_surface = 0.0;
        let mut g = gv();
        g.water_line = 5;
        shelf(&mut w);
        // The origin: water 200 at (25, 9) behind a dungeon wall 7.
        let o = w.index(25, 9);
        w.tiles[o].liquid = 200;
        w.tiles[o].wall = 7;
        w.mark_chunk(25, 9);
        settle_liquids(&mut w, &g, false);
        let t = (0..40)
            .map(|x| w.tiles[w.index(x, 10)])
            .find(|t| t.liquid > 0)
            .expect("the pool levelled on the shelf row");
        assert_eq!(t.liquid_kind(), LiquidKind::Water, "the ORIGIN wall re-type");
        // The mirror: the same drop with NO origin wall keeps the lava
        // retype (the landing cell's wall 0 cannot re-type it back).
        let mut w2 = basin();
        w2.world_surface = 0.0;
        shelf(&mut w2);
        let o2 = w2.index(25, 9);
        w2.tiles[o2].liquid = 200;
        w2.mark_chunk(25, 9);
        settle_liquids(&mut w2, &g, false);
        let t2 = (0..40)
            .map(|x| w2.tiles[w2.index(x, 10)])
            .find(|t| t.liquid > 0)
            .expect("the mirror pool");
        assert_eq!(t2.liquid_kind(), LiquidKind::Lava, "no origin wall -> the retype stands");
    }

    /// a02-SLQ1-4: `WorldGen.NotTheBees()` (`:16246-16249`) runs inside the
    /// pass BEFORE `Liquid.worldGenTilesIgnoreWater(true)`/`QuickWater(3)`, the
    /// twin of `settle_liquids_again` (`liquids.rs:308-324`). A classic world
    /// (no `NOT_THE_BEES` flag) keeps the conversion out; a honey world runs
    /// the solid-tile cascade, which turns an exposed dirt cell above
    /// `rockLayer` into mud (`not_the_bees.rs:341-344`, `:25246-25249`).
    /// WRITTEN NOT RUN (code-only round).
    #[test]
    fn a02_the_not_the_bees_conversion_runs_before_quick_water() {
        let build = |ntb: bool| {
            let mut w = basin();
            // Two exposed dirt cells: (20, 12) sits exactly on the
            // `i > width/2` ocean-arm boundary (20 > 20 is false), so the
            // solid cascade reaches it; the other is a spare.
            for (x, y) in [(20, 12), (24, 12)] {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: crate::worldgen::TILE_DIRT,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            if ntb {
                w.seeds.insert(crate::seeds::SeedFlags::NOT_THE_BEES);
            }
            w
        };
        let mut classic = build(false);
        let mut bees = build(true);
        let mut bees_twin = build(true);
        settle_liquids(&mut classic, &gv(), false);
        settle_liquids(&mut bees, &gv(), false);
        settle_liquids(&mut bees_twin, &gv(), false);
        assert_eq!(
            bees.tiles, bees_twin.tiles,
            "the conversion rides its own seeded stream (deterministic)"
        );
        assert_ne!(
            classic.tiles, bees.tiles,
            "the notTheBees conversion ran inside the pass"
        );
    }

    /// F025 c3366 — `SecretSeed.DoExtraLiquidAddLiquid` (`WorldGen.cs:1591-1637`,
    /// called at `:16241-16245`): every branch's draw, the honey wall-86
    /// arm, the skyblock early-out and the dual-dungeon wall skip.
    #[test]
    fn f025_c3366_extra_liquid_add_liquid_arms() {
        // An 82x240 world: the 40-margin interior is x 40..42, y 40..200.
        // Every cell is active except the one cavity under test, so the
        // sweep visits exactly that cell.
        fn sealed(wall: u16, cx: i32, cy: i32) -> World {
            let mut w = World::new("extra".into(), 82, 240);
            for x in 0..82 {
                for y in 0..240 {
                    let i = w.index(x, y);
                    w.tiles[i] = Tile { kind: 1, ..Default::default() };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            let i = w.index(cx, cy);
            w.tiles[i] = Tile { wall, ..Default::default() };
            w
        }

        // Surface arm (`wall == 0 && j < worldSurface`): `Next(3) == 0`.
        let mut w = sealed(0, 40, 40);
        w.world_surface = 100.0;
        let mut probe = Rng::from_seed(w.seed);
        let want = probe.range(0, 3) == 0;
        let mut rng = Rng::from_seed(w.seed);
        do_extra_liquid_add_liquid(&mut w, &gv(), &mut rng, false);
        assert_eq!(
            w.tiles[w.index(40, 40)].liquid,
            if want { 255 } else { 0 },
            "surface wall-0 arm is the Next(3)==0 draw"
        );
        assert_eq!(rng, probe, "exactly one Next(3) draw");

        // Underworld arm (`j > UnderworldLayer = 240 - 200 = 40`):
        // `!remix && Next(4) == 0`.
        let mut w = sealed(0, 40, 41);
        w.world_surface = 0.0;
        let mut probe = Rng::from_seed(w.seed);
        let want = probe.range(0, 4) == 0;
        let mut rng = Rng::from_seed(w.seed);
        do_extra_liquid_add_liquid(&mut w, &gv(), &mut rng, false);
        assert_eq!(
            w.tiles[w.index(40, 41)].liquid,
            if want { 255 } else { 0 },
            "underworld arm is the Next(4)==0 draw"
        );
        assert_eq!(rng, probe, "exactly one Next(4) draw");

        // Remix: `!remixWorldGen` short-circuits the whole test, no draw.
        let mut w = sealed(0, 40, 41);
        w.world_surface = 0.0;
        let before = Rng::from_seed(w.seed);
        let mut rng = Rng::from_seed(w.seed);
        do_extra_liquid_add_liquid(&mut w, &gv(), &mut rng, true);
        assert_eq!(w.tiles[w.index(40, 41)].liquid, 0, "remix underworld stays dry");
        assert_eq!(rng, before, "remix skips the Next(4) draw");

        // Hive-wall 216 arm (j = 40, not > 40): `Next(3) == 0`.
        let mut w = sealed(216, 40, 40);
        w.world_surface = 0.0;
        let mut probe = Rng::from_seed(w.seed);
        let want = probe.range(0, 3) == 0;
        let mut rng = Rng::from_seed(w.seed);
        do_extra_liquid_add_liquid(&mut w, &gv(), &mut rng, false);
        assert_eq!(
            w.tiles[w.index(40, 40)].liquid,
            if want { 255 } else { 0 },
            "wall-216 arm is the Next(3)==0 draw"
        );

        // General arm (`Next(3) != 0`): a dry wall-86 cell turns honey.
        let seed = (0u64..64)
            .find(|&s| Rng::from_seed(s).range(0, 3) != 0)
            .expect("a seed with Next(3) != 0");
        let mut w = sealed(86, 40, 40);
        w.seed = seed;
        w.world_surface = 0.0;
        let mut rng = Rng::from_seed(seed);
        do_extra_liquid_add_liquid(&mut w, &gv(), &mut rng, false);
        let t = w.tiles[w.index(40, 40)];
        assert_eq!(t.liquid, 255, "general arm fills");
        assert_eq!(t.liquid_kind(), LiquidKind::Honey, "dry wall-86 cell becomes honey");

        // Non-honey general arm: wall 0, j = UnderworldLayer -> water.
        let mut w = sealed(0, 40, 40);
        w.seed = seed;
        w.world_surface = 0.0;
        let mut rng = Rng::from_seed(seed);
        do_extra_liquid_add_liquid(&mut w, &gv(), &mut rng, false);
        let t = w.tiles[w.index(40, 40)];
        assert_eq!(t.liquid, 255);
        assert_eq!(t.liquid_kind(), LiquidKind::Water);

        // Skyblock returns before any draw (`:1593-1596`).
        let mut w = sealed(86, 40, 40);
        w.seed = seed;
        w.world_surface = 0.0;
        w.seeds.insert(crate::seeds::SeedFlags::SKYBLOCK);
        let before = Rng::from_seed(seed);
        let mut rng = Rng::from_seed(seed);
        do_extra_liquid_add_liquid(&mut w, &gv(), &mut rng, false);
        assert_eq!(w.tiles[w.index(40, 40)].liquid, 0, "skyblock does nothing");
        assert_eq!(rng, before, "skyblock draws nothing");

        // Dual-dungeon base wall 7 is skipped (`IsConsideredAnyDungeonWall`).
        let mut w = sealed(7, 40, 40);
        w.seed = seed;
        w.world_surface = 0.0;
        w.micro_seeds.insert(MicroSeedFlags::DUAL_DUNGEONS);
        let before = Rng::from_seed(seed);
        let mut rng = Rng::from_seed(seed);
        do_extra_liquid_add_liquid(&mut w, &gv(), &mut rng, false);
        assert_eq!(w.tiles[w.index(40, 40)].liquid, 0, "dungeon wall skipped");
        assert_eq!(rng, before, "skipped cell draws nothing");
    }

    /// F025 c3366 — the pass wiring (`WorldGen.cs:16241-16245`): with
    /// `EXTRA_LIQUID` the sweep runs after the ocean retype and fills a dry
    /// wall-86 cavity (as honey); the classic pass leaves it dry.
    #[test]
    fn f025_c3366_settle_liquids_runs_the_extra_liquid_sweep() {
        let build = |extra: bool| {
            let mut w = World::new("extra-pass".into(), 82, 240);
            for x in 0..82 {
                for y in 0..240 {
                    let i = w.index(x, y);
                    w.tiles[i] = Tile { kind: 1, ..Default::default() };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            let i = w.index(40, 40);
            w.tiles[i] = Tile { wall: 86, ..Default::default() };
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.world_surface = 10.0;
            w.rock_layer = 15.0;
            w.compute_column_surface();
            w.compute_chunks();
            let seed = (0u64..64)
                .find(|&s| Rng::from_seed(s).range(0, 3) != 0)
                .expect("a seed with Next(3) != 0");
            w.seed = seed;
            if extra {
                w.micro_seeds.insert(MicroSeedFlags::EXTRA_LIQUID);
            }
            w
        };
        let mut classic = build(false);
        let mut extra = build(true);
        settle_liquids(&mut classic, &gv(), false);
        settle_liquids(&mut extra, &gv(), false);
        let c = classic.tiles[classic.index(40, 40)];
        assert_eq!(c.liquid, 0, "classic leaves the dry cavity dry");
        let e = extra.tiles[extra.index(40, 40)];
        assert_eq!(e.liquid, 255, "extraLiquid filled the cavity");
        assert_eq!(e.liquid_kind(), LiquidKind::Honey, "wall-86 cavity is honey");
    }

    /// c31488 — `GenVars.dungeonGenVars` under `dualDungeons`
    /// (`WorldGen.cs:11483-11490`): both dungeons' outer bounds
    /// (`DungeonUtils.InAnyPotentialDungeonBounds` walks all entries) and
    /// every style's `BrickWallType` + `ExtraWallTypes`
    /// (`DungeonCrawler.cs:164,175-181`, `DungeonTileSets::build`) ride the
    /// settle context, so `IsConsideredDungeonWall(allDungeons: true)`
    /// (`DungeonUtils.cs:1944-1951`) sees the style walls.
    #[test]
    fn c31488_dual_dungeon_context_carries_both_bounds_and_style_walls() {
        use crate::worldgen::dither_snake::DitherSnakeDungeon;
        use crate::worldgen::dungeon::DungeonColor;
        use crate::worldgen::dungeon_bounds::DungeonBounds;
        use crate::worldgen::dungeon_genvars::{dual_dungeon_styles, DualDungeonSetup};
        let w = World::new("dual".into(), 400, 600);
        let mut outer0 = DungeonBounds::new(400, 600);
        outer0.set_bounds(20, 100, 180, 500);
        let mut outer1 = DungeonBounds::new(400, 600);
        outer1.set_bounds(220, 100, 380, 500);
        let (q0, q1) = dual_dungeon_styles(false, DungeonColor::Blue);
        let mut g = gv();
        g.dual_dungeons = Some(DualDungeonSetup {
            dungeons: vec![
                DitherSnakeDungeon { outer: outer0, dungeon_side: 1, dungeon_location: 320, style_count: q0.len() },
                DitherSnakeDungeon { outer: outer1, dungeon_side: -1, dungeon_location: 80, style_count: q1.len() },
            ],
            styles: vec![q0, q1],
            setups: Vec::new(),
        });
        let ctx = dungeon_context(&w, &g);
        assert_eq!(
            ctx.outer_bounds,
            vec![(20, 100, 180, 500), (220, 100, 380, 500)],
            "both dungeons' outer bounds ride the context"
        );
        // Brick walls of both quads (Cavern 349, Corruption 3, Jungle 64,
        // current 7; Snow 71, Desert 187, Hallow 28, Temple 87) plus the
        // Snow ExtraWallTypes 40 (`DungeonGenerationStyles.cs:352-392`).
        for wall in [349u16, 3, 64, 7, 71, 187, 28, 87, 40] {
            assert!(
                ctx.extra_dungeon_walls.contains(&wall),
                "style wall {wall} rides extra_dungeon_walls"
            );
        }
    }

    /// F432 c3367 — `Main.tileSolid[484] = false` (`WorldGen.cs:16303`): the
    /// C# clears RollingCactus 484's solidity after the settle tail
    /// (`worldGenTilesIgnoreWater(false)` `:16302`, then the poke `:16303`)
    /// until `SetBoulderSolidity(true)` (`WorldGen.cs:11035-11046`,
    /// `Main.tileSolid[484] = solid;` `:11038`). The port models the live slot
    /// as `World::tile_solid_484` (+ `LiquidSystem::boulder_484_solid`): the
    /// pass tail clears it and the liquid reads (`kind_solid`) see 484
    /// non-solid.
    #[test]
    fn f432_c3367_boulder_484_solidity_poke_is_a_recorded_deviation() {
        let mut w = World::new("f432".into(), 120, 120);
        w.world_surface = 30.0;
        w.rock_layer = 70.0;
        assert!(w.tile_solid_484, "boot Main.tileSolid[484] is solid (Main.cs:7750)");
        settle_liquids(&mut w, &gv(), false);
        assert!(
            !w.tile_solid_484,
            "the settle tail clears Main.tileSolid[484] (WorldGen.cs:16303)"
        );
        let sys = LiquidSystem::new(&w);
        let rock = Tile { kind: 484, flags: FLAG_ACTIVE, ..Default::default() };
        assert!(
            !sys.tile_is_solid(&rock),
            "RollingCactus 484 reads non-solid after the settle tail"
        );
    }
}
