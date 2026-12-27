//! M5-SEED-2: the `SecretSeed.FinalizeSecretSeeds` surface-conversion arms
//! (`WorldGen.cs:576-680`): `DoSurfaceIsMushrooms`, `DoHallowOnSurface`,
//! `DoWorldIsInfected`, `DoWorldIsFrozen` (+ its Finish), `DoNoInfection`,
//! `DoStartInHardmode` and `DoSurfaceIsInSpace`. Each is
//! flag-gated and draws from its own `pass_rng` stream; a classic world's
//! pipeline is untouched. (`DoPooEverywhere` is NOT a FinalizeSecretSeeds
//! arm: C# calls it from `BeachesAndOceanCleanup` (`WorldGen.cs:14962-14965`)
//! and from the skyblock tail (`:23006-23009`) — the Beaches call lives in
//! `pipeline::step_beaches`, the skyblock one in `skyblock.rs`.)
//!
//! Seam: `pipeline.rs`'s `step_seed_finish` interleaves [`run_desert_finish`],
//! `DoExtraLiquidFinish`, [`run_in_space`], [`run`] and [`frozen_finish`]
//! with `micro_finish::run_no_traps`/`run` in the C# `FinalizeSecretSeeds`
//! order (`WorldGen.cs:576-680`).
//!
//! Deviations from the C# are marked inline; the big ones, once:
//! - `DoWorldIsInfected`/`DoHallowOnSurface`/`DoNoInfection` call
//!   `WorldGen.Convert`, a set-based whole-cell machine (the
//!   `TileID.Sets.Conversion.*` families, `WorldGen.cs:55621-56840`). The
//!   port models those conversions in `spread.rs`
//!   (`convert_tile`/`convert_wall` for the evil flavours,
//!   `convert_tile_hallow`/`convert_wall_hallow` for the hallow) — the same
//!   tables, applied per cell with the C#'s per-column type decision.
//! - The `skyblock` early-outs read `SeedFlags::SKYBLOCK`; the `noSurface`
//!   arms (`DoSurfaceIsMushrooms`'s whole-map scan `:2088-2113` and
//!   `DoSurfaceIsDesert`'s row-major ice-band arm `:2356-2505`) are ported and
//!   dispatched on `MicroSeedFlags::NO_SURFACE`.
//! - `DoSurfaceIsDesertFinish` (`:2282-2348`) is the full per-column
//!   `SolidTile3`/wall-fence state machine; only its `TileFrame` calls
//!   (`:2296-2299`) are the documented drop (the port carries no frame pass).
//! - `DoNoInfection` (`:1898-1941`) purifies through `Convert(...,0,...)`
//!   ([`spread::convert_cleanse_cell`] with the per-cell `tiles`/`walls`
//!   bits) — it never zeroes tiles/walls.

use crate::spread;
use crate::world::World;
use super::noise::Rng;
use super::pipeline::Streams;
use super::GenOptions;
use crate::seeds::{MicroSeedFlags, SeedFlags, active_secret_seed_count};

/// The desert arm of the `FinalizeSecretSeeds` surface head
/// (`WorldGen.cs:578-581`): runs before `DoExtraLiquidFinish`
/// (`:582-585`) and `DoSurfaceIsInSpace` (`:586-589`).
pub(crate) fn run_desert_finish(world: &mut World, rng: &mut Rng, opts: &GenOptions) {
    let micro = opts.micro_flags;
    if micro.contains(MicroSeedFlags::SURFACE_IS_DESERT) {
        // W4-d106 R6: the C#'s `FinalizeSecretSeeds` desert arm is
        // `DoSurfaceIsDesertFinish` only (`WorldGen.cs:578-581`); the body
        // `DoSurfaceIsDesert` runs from the Final Cleanup head
        // (`:22340-22343`, `cleanup::final_cleanup`) earlier on the same
        // FinalCleanup stream.
        surface_is_desert_finish(world, rng, micro);
    }
}

/// The in-space arm of the `FinalizeSecretSeeds` surface head
/// (`WorldGen.cs:586-589`): dispatched AFTER `DoExtraLiquidFinish`
/// (`:582-585`), matching the C# order (audit 4 c31212/c31213).
pub(crate) fn run_in_space(world: &mut World, opts: &GenOptions) {
    if opts
        .micro_flags
        .contains(MicroSeedFlags::SURFACE_IS_IN_SPACE)
    {
        surface_is_in_space(world);
    }
}

/// The rest of the `FinalizeSecretSeeds` surface-conversion arms, in the C#
/// dispatch order (`WorldGen.cs:594-621`, after `DoActuallyNoTraps`).
pub(crate) fn run(world: &mut World, rng: &mut Rng, opts: &GenOptions) {
    let micro = opts.micro_flags;
    let active = active_secret_seed_count(micro);
    if micro.contains(MicroSeedFlags::SURFACE_IS_MUSHROOMS) {
        // `FinalizeSecretSeeds` (`WorldGen.cs:594-601`): `if (!noSurface)
        // DoSurfaceIsMushrooms(); DoSurfaceIsMushrooms();` — only the FIRST
        // call sits behind the `noSurface` gate; the second ALWAYS runs, on
        // the SAME continuing genRand stream (W4-g42 G6) and takes
        // `DoSurfaceIsMushrooms`'s noSurface arm (`WorldGen.cs:2088-2113`;
        // c30827) when that flag is on.
        if !micro.contains(MicroSeedFlags::NO_SURFACE) {
            surface_is_mushrooms(world, rng);
        }
        surface_is_mushrooms(world, rng);
    }
    if micro.contains(MicroSeedFlags::WORLD_IS_FROZEN) {
        world_is_frozen(world, rng, micro, active);
    }
    if micro.contains(MicroSeedFlags::NO_INFECTION) {
        no_infection(world, rng, micro);
    }
    if micro.contains(MicroSeedFlags::HALLOW_ON_THE_SURFACE) {
        hallow_on_the_surface(world, rng, micro);
    }
    if micro.contains(MicroSeedFlags::WORLD_IS_INFECTED) {
        world_is_infected(world, rng, micro, opts);
    }
    if micro.contains(MicroSeedFlags::START_IN_HARDMODE) {
        start_in_hardmode(world, rng);
    }
}

/// `WorldGen.cs:654-657`: `DoWorldIsFrozenFinish` runs at the TAIL of
/// `FinalizeSecretSeeds` (after noSurface/coat/paint/randomSpawn/rainbow/
/// portalGun), not immediately after `DoWorldIsFrozen` (A4-18). The pipeline
/// calls this after `micro_finish::run`; the port has no bodies for the
/// between arms, so the tail is the faithful slot.
pub(crate) fn frozen_finish(world: &mut World, rng: &mut Rng, opts: &GenOptions) {
    if opts.micro_flags.contains(MicroSeedFlags::WORLD_IS_FROZEN) {
        world_is_frozen_finish(world, rng);
    }
}

// --- small helpers ---------------------------------------------------------

/// A tile's kind, or 0 outside the map (the C#'s `Main.tile[x, y].type`
/// reads as 0 there — the sweeps below all guard with it).
fn kind_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.kind)
}

fn wall_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.wall)
}

fn active_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

fn set_kind(world: &mut World, x: i32, y: i32, kind: u16) {
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = kind;
    }
}

/// `WorldGen.SolidTile3(int, int)` (`WorldGen.cs:71226-71246`): the
/// `InWorld(i, j, 1)` border gate plus `nactive && tileSolid[type] &&
/// !tileSolidTop[type]` — a full solid block, not a platform/top tile and not
/// an actuated-off tile (c30828/c30829). (The old `solid_top` helper read the
/// wrong bit.)
pub(crate) fn solid_tile3(world: &World, x: i32, y: i32) -> bool {
    if x < 1 || y < 1 || x >= world.width - 1 || y >= world.height - 1 {
        return false;
    }
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && !t.inactive()
            // `A06-0015`: live `Main.tileSolid` (484/659/481-483 false in the
            // post-SmoothWorld window this helper runs in).
            && world.tile_solid_live(t.kind)
            && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
    })
}

/// `WallID.Sets.Fences` (`WallID.cs:56`) — the fence walls the desert-finish
/// wall-clear spares (`WorldGen.cs:2342`).
const FENCE_WALLS: [u16; 12] =
    [150, 138, 145, 107, 152, 140, 139, 141, 106, 245, 315, 317];

/// `Main.tileDungeon` (`Main.cs:1500`): the dungeon brick types the
/// `DoPooEverywhere` guard excludes (`WorldGen.cs:2984`).
pub(crate) const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];

/// `WorldGen.FindLowestCloud` (`WorldGen.cs:25636-25660`): the lowest row
/// (`20..worldSurface`) holding an active cloud tile; 0 when none. `noSurface`
/// pins 150 (`:25638-25641`). The C# caches it in `GenVars.lowestCloud`; the
/// port computes it here (a single call from the desert finish).
pub(crate) fn find_lowest_cloud(world: &World, no_surface: bool) -> i32 {
    if no_surface {
        return 150;
    }
    let mut lowest = 0i32;
    let mut i = 20i32;
    while (i as f64) < world.world_surface && i < world.height {
        let mut j = 20i32;
        while j < world.width - 20 {
            if active_at(world, j, i) && crate::tiledata::SET_CLOUDS.has(kind_at(world, j, i)) {
                lowest = i;
                break;
            }
            j += 1;
        }
        i += 1;
    }
    lowest
}

// --- arms ------------------------------------------------------------------

/// `DoSurfaceIsDesert` (`WorldGen.cs:2350-2586`): the `noSurface` row-major
/// ice-band arm (`:2356-2505`, [`surface_is_desert_no_surface`]) returns
/// before the normal per-column band `worldSurface + Next(3)`
/// conversions (`:2507-2585`). Called from
/// `cleanup::final_cleanup` (the C#'s Final Cleanup head, `:22340-22343`,
/// W4-d106 R6) on a fresh `pass_rng("DoSurfaceIsDesert")` copy. `ws` is the
/// real `Main.worldSurface` layer anchor (`gv.layers()`).
///
/// `:2509` — `for (n = 0; (double)n < worldSurface + Next(3); n++)`: the
/// `Next(3)` is a CONDITION draw re-evaluated on every row (the band wobbles
/// per row; the stream advances once per visited row), like
/// `surface_is_mushrooms`. The nine conversion arms are separate `if`s whose
/// sources/targets are disjoint; the 23/199/109 arms re-skin the 7×7 `53`
/// neighbourhood to 112/234/116 (`:2540-2578`), and the wall clear is gated
/// on `active && type == 53` (`:2580`).
pub(crate) fn surface_is_desert(world: &mut World, rng: &mut super::Rng, ws: f64, micro: MicroSeedFlags, _active: u32) {
    // `:2352-2355` — the skyblock early-out.
    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    // `:2356-2505` — the noSurface row-major ice-band arm; returns before the
    // normal per-column loop at `:2507` (c31267).
    if micro.contains(MicroSeedFlags::NO_SURFACE) {
        surface_is_desert_no_surface(world, rng);
        return;
    }
    for x in 0..world.width {
        let mut y = 0i32;
        while (y as f64) < ws + rng.range(0, 3) as f64 && y < world.height {
            if active_at(world, x, y) {
                let kind = kind_at(world, x, y);
                if kind == 1 {
                    set_kind(world, x, y, 396);
                }
                if kind == 25 {
                    set_kind(world, x, y, 398);
                }
                if kind == 203 {
                    set_kind(world, x, y, 399);
                }
                if kind == 117 {
                    set_kind(world, x, y, 402);
                }
                if kind == 0 {
                    set_kind(world, x, y, 53);
                }
                if kind == 2 {
                    set_kind(world, x, y, 53);
                }
                if kind == 23 {
                    set_kind(world, x, y, 112);
                    for nx in x - 3..=x + 3 {
                        for ny in y - 3..=y + 3 {
                            if kind_at(world, nx, ny) == 53 {
                                set_kind(world, nx, ny, 112);
                            }
                        }
                    }
                }
                if kind == 199 {
                    set_kind(world, x, y, 234);
                    for nx in x - 3..=x + 3 {
                        for ny in y - 3..=y + 3 {
                            if kind_at(world, nx, ny) == 53 {
                                set_kind(world, nx, ny, 234);
                            }
                        }
                    }
                }
                if kind == 109 {
                    set_kind(world, x, y, 116);
                    for nx in x - 3..=x + 3 {
                        for ny in y - 3..=y + 3 {
                            if kind_at(world, nx, ny) == 53 {
                                set_kind(world, nx, ny, 116);
                            }
                        }
                    }
                }
            }
            // `:2580` — the dirt/sandstone walls under the sand clear, gated on
            // `active && type == 53` (the type is re-read after the arms).
            let wall = wall_at(world, x, y);
            if matches!(wall, 2 | 59) && active_at(world, x, y) && kind_at(world, x, y) == 53 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = 0;
                }
            }
            y += 1;
        }
    }
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`): active, `tileSolid`,
/// not `tileSolidTop`, not a half-brick/slope, not actuated-off.
fn solid_tile_plain(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && crate::tiledata::TILE_SOLID.has(t.kind)
            && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
            && (t.flags & crate::tile::FLAG_INACTIVE) == 0
    })
}

/// The rim-restoration conversion of the `noSurface` desert arm
/// (`WorldGen.cs:2455-2466`): `397 -> 147`, `396 -> 161`, `53 -> 224`.
fn desert_rim_convert(world: &mut World, x: i32, y: i32) {
    let kind = kind_at(world, x, y);
    if kind == 397 {
        set_kind(world, x, y, 147);
    } else if kind == 396 {
        set_kind(world, x, y, 161);
    } else if kind == 53 {
        set_kind(world, x, y, 224);
    }
}

/// `DoSurfaceIsDesert`'s `noSurface` arm (`WorldGen.cs:2356-2505`), the
/// row-major ice-band scan: repaints the 147/161 band walls (216 solid / 187
/// hollow with the random neighbour speckle), converts the band tiles to
/// 397/396, adds the remix cactus/rim arm and restores the row rim.
fn surface_is_desert_no_surface(world: &mut World, rng: &mut super::Rng) {
    let (width, height) = (world.width, world.height);
    let world_surface = world.world_surface;
    let rock_layer = world.rock_layer;
    let remix = world.seeds.contains(SeedFlags::REMIX);
    // `Main.UnderworldLayer` = `maxTilesY - 200`.
    let underworld_layer = height - 200;
    for i in 5..(height - 5) {
        // `:2360-2375` — the x span of tiles 147/161 on this row.
        let mut num = width + 10;
        let mut num2 = -10i32;
        for j in 0..width {
            let kind = kind_at(world, j, i);
            if kind == 147 || kind == 161 {
                if j > num2 {
                    num2 = j;
                }
                if j < num {
                    num = j;
                }
            }
        }
        for k in 5..(width - 5) {
            if k >= num && k <= num2 {
                // `:2380-2402` — the band interior repaint. The C# `&&`/`||`
                // short-circuit order fixes the draw sequence: `Next(3)` once,
                // then the remix `Next(-1,2)`, then the two `Next(3)` speckles.
                let first = (i as f64) >= world_surface - rng.range(0, 3) as f64;
                if first
                    && k > num
                    && k < num2
                    && (!remix || !((i as f64) > rock_layer + rng.range(-1, 2) as f64))
                {
                    let wall = wall_at(world, k, i);
                    if wall == 0 || wall == 40 || wall == 71 {
                        if solid_tile_plain(world, k, i) || wall == 40 || wall == 71 {
                            if let Some(t) = world.tile_mut(k, i) {
                                t.wall = 216;
                            }
                        } else {
                            if let Some(t) = world.tile_mut(k, i) {
                                t.wall = 187;
                            }
                            if rng.range(0, 3) == 0 {
                                if let Some(t) = world.tile_mut(k, i - 1) {
                                    t.wall = 187;
                                }
                            }
                            if rng.range(0, 3) == 0 {
                                if let Some(t) = world.tile_mut(k, i + 1) {
                                    t.wall = 187;
                                }
                                if rng.range(0, 3) == 0 {
                                    if let Some(t) = world.tile_mut(k, i + 2) {
                                        t.wall = 187;
                                    }
                                }
                            }
                        }
                    }
                }
                // `:2403-2410` — the band tile conversion.
                let kind = kind_at(world, k, i);
                if kind == 147 {
                    set_kind(world, k, i, 397);
                } else if kind == 161 {
                    set_kind(world, k, i, 396);
                }
                // `:2411-2436` — the remix cactus arm or the speckle/place arm.
                if remix && (i as f64) > rock_layer + rng.range(-1, 2) as f64 {
                    if active_at(world, k, i - 1) {
                        continue;
                    }
                    let num3 = rng.range(5, 8);
                    let mut l = i;
                    while l < underworld_layer
                        && l <= i + num3
                        && solid_tile3(world, k, l)
                        && solid_tile3(world, k, l + 1)
                    {
                        let kind = kind_at(world, k, l);
                        if matches!(kind, 147 | 161 | 397 | 396) {
                            set_kind(world, k, l, 53);
                        }
                        l += 1;
                    }
                } else if rng.range(0, 2) == 0
                    && !active_at(world, k, i - 1)
                    && !active_at(world, k + 1, i - 1)
                    && !active_at(world, k, i - 2)
                    && !active_at(world, k + 1, i - 2)
                {
                    if rng.range(0, 2) == 0 {
                        super::desert::place_tile(world, rng, k, i - 1, 485, 0);
                    } else {
                        super::desert::place_tile(world, rng, k, i - 1, 484, 0);
                    }
                }
            } else {
                // `:2438-2502` — the rim restoration (no draws).
                let wall = wall_at(world, k, i);
                if wall != 187 && wall != 216 {
                    continue;
                }
                if !active_at(world, k, i) && kind_at(world, k, i) == 0 {
                    set_kind(world, k, i, 147);
                }
                // `:2448-2451` — `KillTile(k, i)` for the desert cacti
                // (A06-0112: the full worldgen `noItem` kill — clear tail
                // plus the 3x3 `SquareTileFrame` — not a raw flag wipe).
                let kind = kind_at(world, k, i);
                if kind == 484 || kind == 485 {
                    let _ = crate::edit::kill_tile(world, k, i, true, &mut rng.0);
                }
                // `:2452-2468` — the left run.
                let mut num4 = k;
                while num4 > 0
                    && active_at(world, num4, i)
                    && matches!(kind_at(world, num4, i), 397 | 396 | 53 | 404)
                {
                    desert_rim_convert(world, num4, i);
                    num4 -= 1;
                }
                // `:2469-2483` — the right run.
                let mut num4 = k + 1;
                while num4 < width
                    && active_at(world, num4, i)
                    && matches!(kind_at(world, num4, i), 397 | 396 | 53 | 404)
                {
                    desert_rim_convert(world, num4, i);
                    num4 += 1;
                }
                // `:2484-2500` — the vertical run above the rim.
                let mut num5 = i - 1;
                while num5 > 0
                    && (i == (rock_layer / 2.0) as i32
                        || matches!(kind_at(world, k, num5), 397 | 396 | 53 | 404))
                {
                    desert_rim_convert(world, k, num5);
                    num5 -= 1;
                }
                if let Some(t) = world.tile_mut(k, i) {
                    t.wall = 0;
                }
            }
        }
    }
}

/// `DoSurfaceIsDesertFinish` (`WorldGen.cs:2282-2348`): the per-column
/// `i ∈ 5..width-5`, `j ∈ 5..=worldSurface` state machine. It clear-converts
/// wall 63→2 (`:2297`), skips rows at/below `FindLowestCloud()+1` (`:2289`,
/// `:2305`), latches the first `SolidTile3` row, skins `397/396/ore/40 → 53`
/// for the next seven rows (gated on `SolidTile3(j+1)`), then runs the
/// `num2 == 0/1/2` wall-fencing machine (`:2321-2350`): wall-2 fill under a
/// sand→non-sand boundary, wall-2 clear before the first solid, and the
/// `type==53`/non-fence clear. The `TileFrame` call for the plant/sunflower
/// kinds (`:2296-2299`) runs through the port's single-cell dispatcher.
fn surface_is_desert_finish(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags) {
    let no_surface = micro.contains(MicroSeedFlags::NO_SURFACE);
    let cloud_line = find_lowest_cloud(world, no_surface) + 1;
    let skyblock = world.seeds.contains(SeedFlags::SKYBLOCK);
    let round_landmasses = micro.contains(MicroSeedFlags::ROUND_LANDMASSES);
    for x in 5..(world.width - 5).max(5) {
        let mut num2 = 0i32;
        let mut flag = false;
        let mut num3 = 7i32;
        let mut y = 5i32;
        while (y as f64) <= world.world_surface && y < world.height {
            // `:2297-2300` — the cloud wall clear.
            if wall_at(world, x, y) == 63 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = 2;
                }
            }
            // `:2296-2299` — `if (type == 3 || type == 73 || type == 27)
            // TileFrame(i, j)` (resetFrame default false, the single-cell
            // port dispatch: 3/73 → PlantCheck, 27 → the frame-important
            // dispatch), before the `j <= num` cloud-line continue.
            if matches!(kind_at(world, x, y), 3 | 73 | 27) {
                let mut destroy_object = false;
                let mut kill = crate::edit::TileKill::default();
                crate::edit::tile_frame_at(
                    world,
                    x,
                    y,
                    &mut destroy_object,
                    &mut kill,
                    &mut rng.0,
                );
            }
            if y <= cloud_line {
                y += 1;
                continue;
            }
            // `:2309-2312` — the first solid row latches `flag`.
            if solid_tile3(world, x, y) {
                flag = true;
            }
            // `:2313-2320` — the seven-row sand skin.
            if flag && num3 > 0 {
                num3 -= 1;
                let kind = kind_at(world, x, y);
                if (matches!(kind, 397 | 396 | 40) || crate::tiledata::SET_ORE.has(kind))
                    && solid_tile3(world, x, y + 1)
                {
                    set_kind(world, x, y, 53);
                }
            }
            // `:2321-2331` — the wall-fence latch (sand → other → fence).
            if solid_tile3(world, x, y)
                && (solid_tile3(world, x - 1, y) || wall_at(world, x - 1, y) > 0)
                && (solid_tile3(world, x + 1, y) || wall_at(world, x + 1, y) > 0)
            {
                let kind = kind_at(world, x, y);
                if num2 == 0 && matches!(kind, 53 | 112 | 234 | 116) {
                    num2 = 1;
                }
                if num2 == 1 && !matches!(kind, 53 | 112 | 234 | 116) {
                    num2 = 2;
                }
            }
            if num2 == 2 && (skyblock || round_landmasses) {
                num2 = 0;
            }
            let wall = wall_at(world, x, y);
            let kind = kind_at(world, x, y);
            if num2 == 2 {
                if wall == 0 {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.wall = 2;
                    }
                }
            } else if !flag && wall == 2 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = 0;
                }
            } else if active_at(world, x, y) && kind == 53 && !FENCE_WALLS.contains(&wall) {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = 0;
                }
            }
            y += 1;
        }
    }
}

/// `DoSurfaceIsInSpace` (`WorldGen.cs:2069-2085`): the cloud wall 73 clears
/// above the surface where the tile is inactive or sand.
fn surface_is_in_space(world: &mut World) {
    // `:2071-2074` — the skyblock early-out.
    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    let surface = world.world_surface as i32;
    for x in 0..world.width {
        for y in 0..surface.min(world.height) {
            if wall_at(world, x, y) == 73 && (!active_at(world, x, y) || kind_at(world, x, y) == 53) {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = 0;
                }
            }
        }
    }
}

/// `DoSurfaceIsMushrooms` (`WorldGen.cs:2082-2168`), the normal (non-noSurface)
/// arm, verbatim (W4-g42 G6): per column k, the inner `for` CONDITION draws
/// `Next(3)` EVERY iteration — `for (l = 0; (double)l < worldSurface +
/// Next(3); l++)` — so the band wobbles per row and the stream takes one draw
/// per visited row plus one failing draw per column. The C#'s tile reads are
/// UNGATED by active (`.type` reads the stored kind even on inactive cells —
/// the port's `kind_at` matches). The two `Convert(k, l, 3, 0)` calls (the
/// 60-tile and wall-15 arms) ride the mushroom conversion cell
/// ([`crate::spread::convert_cell_mushroom`], G7): 60 → 70 (NOT the old 59
/// stand-in) and the wall-15 → 80 arm. c3289: the 4-arg `Convert(k, l, 3, 0)`
/// is the `size = 0` loop of `WorldGen.cs:55621-55637` and its type-3 cell
/// reaches `Convert_ActuallyConvertTile` (`:56866-56881`) ->
/// `TryConvertingOrKillingTreesAboveIfTheyWouldBecomeInvalid` (`:55356-55454`)
/// and the thorn `KillTile` (`:55352-55357`), which draw from the LIVE
/// `WorldGen.genRand` — so the port threads the pass stream via
/// [`crate::spread::convert_sized_mushroom_rng`] with `size = 0` and
/// `Some(&mut rng.0)` (the single-cell `convert_cell_mushroom_rng` is private
/// to `spread.rs`; the size-0 loop is the exact same one-cell walk). The
/// noSurface arm (`:2088-2113`) is the whole-map scan below; the skyblock
/// early-out (`:2089-2092`) reads the classic flag the port carries.
pub(crate) fn surface_is_mushrooms(world: &mut World, rng: &mut super::Rng) {
    // `if (WorldGen.skyblockWorldGen) return` (`:2089-2092`).
    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    // `:2088-2113` — `if (noSurface.Enabled) { ...; return; }`: a whole-map
    // scan with no surface-band loop (and so none of the per-row `Next(3)`
    // condition draws): active 60 → `Convert(i, j, 3, 0)`; else wall
    // 64/204/205/206/207 → 80; else active 70 → `Convert(i, j, 0, 0)`; else
    // wall 80 → `Convert(i, j, 0, 0)`. The `Convert` cells (size 0) thread
    // the pass stream exactly like the normal arm (c3289).
    if world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE) {
        for x in 0..world.width {
            for y in 0..world.height {
                let active = active_at(world, x, y);
                let kind = kind_at(world, x, y);
                let wall = wall_at(world, x, y);
                if active && kind == 60 {
                    spread::convert_sized_mushroom_rng(world, x, y, 0, Some(&mut rng.0));
                } else if matches!(wall, 64 | 204 | 205 | 206 | 207) {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.wall = 80;
                    }
                } else if active && kind == 70 {
                    spread::convert_cleanse_cell(world, x, y, &mut rng.0, true, true);
                } else if wall == 80 {
                    spread::convert_cleanse_cell(world, x, y, &mut rng.0, true, true);
                }
            }
        }
        return;
    }
    for x in 0..world.width {
        // The condition-draw loop (`:2120`): `l < worldSurface + Next(3)`
        // re-evaluated every iteration. The `.min(height)` clamp is the
        // port's bounds guard (the C# indexes the tile array directly).
        let mut y = 0i32;
        while (y as f64) < world.world_surface + rng.range(0, 3) as f64
            && y < world.height
        {
            let kind = kind_at(world, x, y);
            let wall = wall_at(world, x, y);
            // `if (type == 60) Convert(k, l, 3, 0)` (`:2122-2125`): the
            // type-3 cell rides the pass `genRand` (`:55639`'s cell ->
            // `:56866` -> the tree cross-kill `:55356-55454` / thorn
            // `KillTile` `:55352-55357` draws, c3289). `size = 0` is the
            // 4-arg `Convert(k, l, 3, 0)`'s one-cell loop (`:55627-55636`).
            if kind == 60 {
                spread::convert_sized_mushroom_rng(world, x, y, 0, Some(&mut rng.0));
            }
            // `if (wall == 15) Convert(k, l, 3, 0)` (`:2126-2129`) — the
            // wall re-read: the first Convert may have changed it.
            if wall_at(world, x, y) == 15 {
                spread::convert_sized_mushroom_rng(world, x, y, 0, Some(&mut rng.0));
            }
            // The direct writes (`:2130-2169`) — the kind re-read per arm
            // (the C# reads `Main.tile[k, l].type` fresh each `if`).
            if kind_at(world, x, y) == 0 {
                set_kind(world, x, y, 59);
            }
            if kind_at(world, x, y) == 2 {
                set_kind(world, x, y, 60);
            }
            // The eight wall arms, in the C#'s source order (63, 65, 66, 68,
            // 64, 205, 206, 207 → 80) — one write each, the wall re-read.
            for from in [63u16, 65, 66, 68, 64, 205, 206, 207] {
                if wall_at(world, x, y) == from {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.wall = 80;
                    }
                }
            }
            y += 1;
        }
    }
}

/// `DoWorldIsFrozen` (`WorldGen.cs:2211-2280`): the per-column band
/// `UnderworldLayer - maxTilesY/10 + Next(3)` (the rock layer when ≥6
/// secrets are active) with the direct tile/wall conversions.
///
/// `:2224` — `for (j = 0; j < num + Next(3); j++)`: the `Next(3)` is a
/// CONDITION draw re-evaluated on every row, so the band wobbles per row and
/// the stream advances once per visited row (NOT once per column). The C#
/// per-row ledger matches `surface_is_mushrooms`'s condition-draw loop.
///
/// Called a second time from the FragileIce pass when `worldIsFrozen`
/// (`WorldGen.cs:16677-16681`); `pub(crate)` for that hook.
pub(crate) fn world_is_frozen(world: &mut World, rng: &mut super::Rng, _micro: MicroSeedFlags, active: u32) {
    // `:2218-2221` — the skyblock early-out (the FragileIce second call hits
    // `DoWorldIsFrozen` too, so it is guarded here as well).
    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    let mut top = (world.height as i32 - 200) - world.height / 10;
    if active >= 6 {
        top = world.rock_layer as i32;
    }
    for x in 0..world.width {
        let mut y = 0i32;
        while (y as f64) < top as f64 + rng.range(0, 3) as f64 && y < world.height {
            let kind = kind_at(world, x, y);
            let new = match kind {
                1 => Some(161),
                25 => Some(163),
                203 => Some(200),
                117 => Some(164),
                0 | 2 | 23 | 199 | 109 => Some(147),
                123 => Some(224),
                196 => Some(460),
                _ => None,
            };
            if let Some(k) = new {
                set_kind(world, x, y, k);
            }
            if matches!(wall_at(world, x, y), 2 | 59) {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = 40;
                }
            }
            y += 1;
        }
    }
}

/// `WorldGen.DoWorldIsFrozenFinish` (`WorldGen.cs:2172-2209`): the chest
/// Present row (`:2172-2191`) is ported against the `World.chests` record
/// list; the endless-Christmas Guide (22) → Santa (142) swap (`:2192-2208`)
/// rewrites the gen-time starter ledger (`World.gen_npcs`) at the spawn.
fn world_is_frozen_finish(world: &mut World, rng: &mut super::Rng) {
    // `DoWorldIsFrozenFinish` (`WorldGen.cs:2172-2191`): one `Next(2)` per
    // chest record, drawn before the `item[1].stack == 0` test (the
    // left operand of `||`, so it always advances `genRand`). The record
    // list stands in for the `Main.chest[0..8000]` walk (the `break` on the
    // first null entry is the record list's end). On roll 0 with slot 1
    // non-empty, `SetDefaults(1869)` writes the Present (stack 1) into the
    // first empty slot from index 1 (`:2183-2190`).
    let max_items = crate::wld::sections::chests::DEFAULT_MAX_ITEMS as usize;
    for chest in world.chests.iter_mut().take(8000) {
        if rng.range(0, 2) != 0 {
            continue;
        }
        if chest.slots.get(1).is_none_or(|s| s.stack == 0) {
            continue;
        }
        let empty = (1..max_items).find(|&k| chest.slots.get(k).is_none_or(|s| s.stack == 0));
        if let Some(k) = empty {
            if k >= chest.slots.len() {
                chest.slots.resize(
                    k + 1,
                    crate::save::ChestItem {
                        stack: 0,
                        kind: 0,
                        prefix: 0,
                    },
                );
            }
            chest.slots[k] = crate::save::ChestItem {
                stack: 1,
                kind: 1869,
                prefix: 0,
            };
        }
    }
    // `:2192-2208` — `if (skyblockWorldGen || !endlessChristmas.Enabled)
    // return;` then for every Guide (22) spawn a Santa (142) at the spawn
    // tile, home it at the spawn, face it right, mark it homeless, copy the
    // Guide's position and deactivate the Guide. The starter ledger
    // (`world.gen_npcs`, filled by `SpawnStarterNPCs` before FinalCleanup)
    // holds the Guide record. Type 142 has no name category
    // (`getNewNPCName(142)` = "") and no town profile, so only the
    // For-the-Worthy `NPC.NewNPC` pre-draw (`NPC.cs:81731`) touches `genRand`.
    if world.seeds.contains(SeedFlags::SKYBLOCK)
        || !world.micro_seeds.contains(MicroSeedFlags::ENDLESS_CHRISTMAS)
    {
        return;
    }
    let good_world = world.seeds.contains(SeedFlags::FOR_THE_WORTHY);
    let (spawn_x, spawn_y) = (world.spawn_x, world.spawn_y);
    for npc in world.gen_npcs.iter_mut() {
        if npc.kind != 22 {
            continue;
        }
        if good_world {
            let _ = rng.range(0, 3);
        }
        npc.kind = 142;
        npc.home_x = spawn_x;
        npc.home_y = spawn_y;
        npc.homeless = true;
        npc.direction = 1;
        npc.given_name_key = "";
        npc.variation = -1;
        npc.name_roll = 0;
        npc.name_variation = -1;
    }
}

/// `DoNoInfection` (`WorldGen.cs:1898-1941`): the secret seed PURIFIES the
/// world through `Convert(i, j, 0, 0, flag, flag2)` (`:1937`) — it never zeroes
/// tiles. `flag`/`flag2` are the "may convert tile/wall" bits: everything
/// except mushroom grass 70 / mushroom wall 80, narrowed by the kept other-seed
/// evil stone/walls (203/25, 83/3) when `worldIsInfected` is also on
/// (`:1910-1934`). Type 0 maps ebonstone→stone, corrupt/crimson/hallow
/// grass→grass, sands→sand, ice→ice, etc. (`:56081-56218`), leaving ordinary
/// tiles untouched — see [`spread::convert_cleanse_cell`].
fn no_infection(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags) {
    // `:1900-1903` — the skyblock early-out.
    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    let keep_evil = micro.contains(MicroSeedFlags::WORLD_IS_INFECTED);
    for x in 0..world.width {
        for y in 0..world.height {
            let kind = kind_at(world, x, y);
            let wall = wall_at(world, x, y);
            let mut tiles = kind != 70;
            let mut walls = wall != 80;
            if keep_evil {
                if tiles && matches!(kind, 203 | 25) {
                    tiles = false;
                }
                if walls && matches!(wall, 83 | 3) {
                    walls = false;
                }
            }
            if tiles || walls {
                spread::convert_cleanse_cell(world, x, y, &mut rng.0, tiles, walls);
            }
        }
    }
}

/// `DoHallowOnSurface` (`WorldGen.cs:1943-2008`): the per-column band
/// `worldSurface + Next(3)` with the hallow conversion (type 2), walls
/// included.
///
/// F3: `:1956` — `for (j = 0; j < num + Next(3); j++)` draws `Next(3)` on
/// every row (a condition draw), so the band wobbles per row and the stream
/// advances once per visited row.
///
/// F7: `:1949-1953` — the noSurface depth is `rockLayer/2` ONLY when BOTH
/// `worldIsInfected` and `noInfection` are enabled; otherwise the full
/// `rockLayer` (`(!worldIsInfected || !noInfection) ? rockLayer : rockLayer/2`).
fn hallow_on_the_surface(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags) {
    // `:1945-1948` — the skyblock early-out.
    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    let mut top = world.world_surface as i32;
    // The noSurface arm's depth: the rock layer, halved only when the
    // worldIsInfected + noInfection pair is both on.
    if micro.contains(MicroSeedFlags::NO_SURFACE) {
        let rock = world.rock_layer as i32;
        let halve = micro.contains(MicroSeedFlags::WORLD_IS_INFECTED)
            && micro.contains(MicroSeedFlags::NO_INFECTION);
        top = if halve { rock / 2 } else { rock };
    }
    for x in 0..world.width {
        // `for (j = 0; j < num + Next(3); j++)` (`:1956`) — the Next(3) is a
        // per-row condition draw (F3).
        let mut y = 0i32;
        while (y as f64) < top as f64 + rng.range(0, 3) as f64 && y < world.height {
            // `Convert(i2, j2, ...)` (`WorldGen.cs:55641`) gates every cell on
            // `InWorld(i2, j2, 1)` (`:9640-9647`): the one-tile border ring is
            // never converted. The row loop still draws its `Next(3)`.
            if x < 1 || x >= world.width - 1 || y < 1 || y >= world.height - 1 {
                y += 1;
                continue;
            }
            let kind = kind_at(world, x, y);
            let wall = wall_at(world, x, y);
            let tiles = matches!(kind, 2 | 161 | 53 | 396 | 397)
                || (micro.contains(MicroSeedFlags::NO_SURFACE) && kind == 1);
            // `Convert(i, j, 2, 0, tiles: true, walls: false)` (`WorldGen.cs:1960-1981`):
            // `Convert_ActuallyConvertTile` (`:56866-56881`) runs the tree cross-kill
            // and `SquareTileFrame` on the live pass stream (`:56317`).
            if tiles {
                spread::convert_hallow_cell_halves_rng(world, x, y, true, false, &mut rng.0);
            }
            // `Convert(i, j, 2, 0, tiles: false)` (`WorldGen.cs:1982-2005`): the wall-only
            // call (`Convert_ActuallyConvertWall`, `:56883-56897`).
            if matches!(wall, 187 | 216 | 63 | 65 | 66 | 68) {
                spread::convert_hallow_cell_halves_rng(world, x, y, false, true, &mut rng.0);
            }
            y += 1;
        }
    }
}

/// `DoWorldIsInfected` (`WorldGen.cs:2010-2062`): the whole-world evil
/// conversion below the anchor, per-column type by the C#'s decision table
/// (the drunk half split rides `GenVars.crimsonLeft`; the plain world rides
/// `WorldGen.crimson`).
fn world_is_infected(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags, opts: &GenOptions) {
    // `:2019-2022` — the skyblock early-out.
    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    let mut start = 0i32;
    if micro.contains(MicroSeedFlags::NO_INFECTION) {
        start = if micro.contains(MicroSeedFlags::NO_SURFACE) {
            ((world.rock_layer as i32) + (world.height as i32 - 200)) / 2
        } else if micro.contains(MicroSeedFlags::HALLOW_ON_THE_SURFACE) {
            ((world.rock_layer as i32) + (world.height as i32 - 200)) / 2
        } else {
            world.world_surface as i32 + 10
        };
    } else if micro.contains(MicroSeedFlags::HALLOW_ON_THE_SURFACE) {
        start = world.world_surface as i32 - 3;
    }
    // The drunk half split (`:2041-2048`): `GenVars.crimsonLeft` is the SECOND
    // draw of the Reset stream — `Reset` draws `GenVars.jungleHut = Next(5)`
    // first (`:11193`) and `crimsonLeft = Next(2)` second (`:11242-11249`).
    // Replaying both keeps the exact ledgers (a bare `range(0, 2)` would read
    // the jungleHut word).
    let drunk = opts.flags.contains(SeedFlags::DRUNK);
    let crimson_left = if drunk {
        let mut reset = super::pipeline::Streams::new(opts.seed).pass_rng();
        let _jungle_hut = reset.range(0, 5); // `:11193`
        reset.range(0, 2) == 1 // `:11242`
    } else {
        false
    };
    for x in 0..world.width {
        let y0 = start + rng.range(0, 3);
        let crimson = if drunk {
            (crimson_left && x < world.width / 2) || (!crimson_left && x > world.width / 2)
        } else {
            opts.crimson
        };
        // `Convert(i2, j2, ...)` (`WorldGen.cs:55641`) gates every cell on
        // `InWorld(i2, j2, 1)`; `DoWorldIsInfected`'s raw loops (`:2036-2060`)
        // still visit the one-cell map margin, which the cell body skips.
        if x < 1 || x >= world.width - 1 {
            continue;
        }
        for y in y0..world.height {
            if y < 1 || y >= world.height - 1 {
                continue;
            }
            let kind = kind_at(world, x, y);
            let wall = wall_at(world, x, y);
            let tiles = !matches!(kind, 60 | 109 | 117 | 164 | 116 | 403 | 402);
            let walls = !matches!(wall, 64 | 204 | 205 | 206 | 207 | 70 | 265 | 28 | 219 | 222);
            // `conversionType` starts at 1 (corruption) and only becomes 4 (crimson)
            // on the crimson side — `Convert(i, j, conversionType, ...)` `:2038-2059`.
            // `Convert(i, j, conversionType, tiles, walls)` (`WorldGen.cs:55639-55728`):
            // the wall chain runs FIRST (`Convert_ActuallyConvertWall`, `:56883-56897`),
            // then the torch arm (`:55692-55695` / `:55853-55856`), then the tile ladder
            // through `Convert_ActuallyConvertTile` (`:56866-56881`): the tree cross-kill
            // (`TryConvertingOrKillingTreesAboveIfTheyWouldBecomeInvalid`, `:56871`) and
            // `SquareTileFrame`/`SquareWallFrame` ride the live pass stream.
            // `convert_cell_flavor_rng` always runs the tile half, so the `tiles: false`
            // cells (60/109/117/164/116/403/402) take the wall-only arm.
            if tiles {
                let flavor = if crimson {
                    spread::ConversionFlavor::Crimson
                } else {
                    spread::ConversionFlavor::Corruption
                };
                spread::convert_cell_flavor_rng(world, x, y, flavor, walls, &mut rng.0);
            } else if walls {
                if let Some(new) = spread::convert_wall(wall, !crimson) {
                    // `Convert_ActuallyConvertWall` (`WorldGen.cs:56885`):
                    // `theTile.wall != 0 && theTile.wall != newType`.
                    if wall != 0 && wall != new {
                        if let Some(t) = world.tile_mut(x, y) {
                            t.wall = new;
                        }
                        // A06-0006 / `WorldGen.cs:56894`, `Framing.cs:390`:
                        // `SquareWallFrame`'s reset roll rides the FinalCleanup
                        // pass stream, not `world.frame_rng`.
                        crate::framing::reframe_walls_area_with_rng(
                            world,
                            x,
                            y,
                            1,
                            true,
                            &mut rng.0,
                        );
                    }
                }
            }
        }
    }
}

/// `DoStartInHardmode` (`WorldGen.cs:1892-1896`): the world starts hardmode
/// — `Main.hardMode = true` + `WorldGen.initializeHardMode()`.
///
/// A10-6: `FinalizeSecretSeeds` runs inside the ONE FinalCleanup pass
/// (`WorldGen.cs:22335` FinalCleanup; `FinalizeSecretSeeds()` at `:22665`), so `initializeHardMode` continues the
/// FinalCleanup stream — the `rng` the earlier arms in [`run`] drew from —
/// instead of reseeding a fresh `UnifiedRandom(seed)` (the pre-A10-6
/// behaviour). The cut of the FinalCleanup stream is exactly where the C#
/// `genRand` sits when the arm fires.
fn start_in_hardmode(world: &mut World, rng: &mut Rng) {
    world.hard_mode = true;
    // W4-g69 retire sweep: `initialize_hard_mode` reads `world.crimson`
    // (the C# `GERunner` reads the `WorldGen.crimson` static, `:76304`);
    // the generation entries stamp it from `opts.crimson` before the
    // pipeline runs, so the flavour is the same value the old explicit
    // `opts.crimson` argument carried.
    //
    // `Rng` is `noise::PassRng`, the C# Knuth `UnifiedRandom`; the inner
    // field is the exact stream `spread::initialize_hard_mode` advances.
    spread::initialize_hard_mode(world, &mut rng.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seeds::{SeedFlags, active_secret_seed_count};

    fn opts(micro: MicroSeedFlags) -> GenOptions {
        GenOptions {
            micro_flags: micro,
            // 512 is the repo's small-test size; the terrain model's clamp
            // (`range(80, height - 340)`) needs height > 420.
            width: 512,
            height: 512,
            ..Default::default()
        }
    }

    fn count(world: &World, kind: u16) -> usize {
        world.tiles.iter().filter(|t| t.active() && t.kind == kind).count()
    }

    fn sandstone(world: &World) -> usize {
        world.tiles.iter().filter(|t| t.wall == 187).count()
    }

    /// Classic control (C# `FinalizeSecretSeeds`'s `.Enabled` gates,
    /// `WorldGen.cs:576-621`): with no micro flag enabled the surface arms do
    /// not run. Not just determinism — a classic world carries none of the
    /// hallow-only kinds (`109`/`117`/`403`), and turning the infection arm
    /// on changes the world hash.
    #[test]
    fn a_classic_world_is_untouched() {
        let a = crate::worldgen::generate(&opts(MicroSeedFlags::none()));
        let b = crate::worldgen::generate(&opts(MicroSeedFlags::none()));
        assert_eq!(a.tiles.len(), b.tiles.len());
        for (x, y) in a.tiles.iter().zip(&b.tiles) {
            assert_eq!((x.kind, x.wall, x.flags), (y.kind, y.wall, y.flags));
        }
        assert_eq!(count(&a, 109), 0, "classic: no hallow grass (DoHallowOnSurface gated)");
        assert_eq!(count(&a, 117), 0, "classic: no pearlstone");
        assert_eq!(count(&a, 403), 0, "classic: no hallowed sandstone");
        let infected = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::WORLD_IS_INFECTED,
        )));
        assert_ne!(
            crate::worldgen::world_hash::world_hash(&a),
            crate::worldgen::world_hash::world_hash(&infected),
            "WORLD_IS_INFECTED must change the world: classic is not a micro-seed world"
        );
    }

    /// `worldIsFrozen` re-types the stone/dirt band to ice (`:2211-2280`).
    #[test]
    fn the_frozen_world_converts_the_stone_band_to_ice() {
        let classic = crate::worldgen::generate(&opts(MicroSeedFlags::none()));
        let frozen = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::WORLD_IS_FROZEN,
        )));
        assert!(count(&frozen, 161) > count(&classic, 161), "the ice band grew");
        assert!(
            count(&frozen, 1) < count(&classic, 1),
            "the frozen band consumed stone (1 -> 161): {} vs {}",
            count(&frozen, 1),
            count(&classic, 1)
        );
    }

    /// Audit 4 c30862/c30864: `DoWorldIsFrozen` (`WorldGen.cs:2211-2280`)
    /// pins the whole band mapping — stone 1 → 161, ebonstone 25 → 163,
    /// crimstone 203 → 200, pearlstone 117 → 164, dirt/grass/corrupt/crimson/
    /// hallow 0/2/23/199/109 → 147, 123 → 224, 196 → 460, walls 2/59 → 40 —
    /// and leaves unmapped tiles/walls and the rows below the band alone.
    #[test]
    fn the_frozen_band_pins_the_tile_and_wall_mapping() {
        let mut w = World::new("t".into(), 40, 80);
        w.rock_layer = 20.0; // active >= 6: the band top is the rock layer
        let pairs: [(u16, u16); 11] = [
            (1, 161),
            (25, 163),
            (203, 200),
            (117, 164),
            (0, 147),
            (2, 147),
            (23, 147),
            (199, 147),
            (109, 147),
            (123, 224),
            (196, 460),
        ];
        for (i, (kind, _)) in pairs.iter().enumerate() {
            put(&mut w, 1 + i as i32 * 2, 4, *kind, 0, true);
        }
        put(&mut w, 1, 5, 5, 2, false); // wall 2 -> 40
        put(&mut w, 3, 5, 5, 59, false); // wall 59 -> 40
        put(&mut w, 5, 5, 3, 1, true); // tree 3 / wall 1: unmapped
        put(&mut w, 7, 50, 1, 2, true); // below the band: untouched
        let mut rng = super::super::Rng(0x1234);
        world_is_frozen(&mut w, &mut rng, MicroSeedFlags::none(), 6);
        for (i, (_, expect)) in pairs.iter().enumerate() {
            let x = 1 + i as i32 * 2;
            assert_eq!(
                w.tile(x, 4).unwrap().kind,
                *expect,
                "the frozen band maps the tile at x = {x}"
            );
        }
        assert_eq!(w.tile(1, 5).unwrap().kind, 5, "the wall cell's tile is untouched");
        assert_eq!(w.tile(1, 5).unwrap().wall, 40, "wall 2 -> 40");
        assert_eq!(w.tile(3, 5).unwrap().wall, 40, "wall 59 -> 40");
        assert_eq!(w.tile(5, 5).unwrap().kind, 3, "an unmapped tile is untouched");
        assert_eq!(w.tile(5, 5).unwrap().wall, 1, "an unmapped wall is untouched");
        assert_eq!(w.tile(7, 50).unwrap().kind, 1, "below the band: tile untouched");
        assert_eq!(w.tile(7, 50).unwrap().wall, 2, "below the band: wall untouched");
    }

    /// `surfaceIsMushrooms` runs the band (`WorldGen.cs:2082-2168`): the
    /// surface pass writes 2 → 60 and CONVERTS pre-existing jungle grass
    /// 60 → 70 (mushroom grass, the `:2168` Convert arm). The observable
    /// is therefore the mushroom-grass (70) count, not the jungle-grass
    /// (60) count — the 60→70 arm can lower 60 even while the surface
    /// converts.
    #[test]
    fn the_mushroom_world_converts_the_surface_grass() {
        let mk = |micro: MicroSeedFlags| {
            crate::worldgen::generate(&GenOptions {
                micro_flags: micro,
                ..Default::default()
            })
        };
        let classic = mk(MicroSeedFlags::none());
        let shroom = mk(MicroSeedFlags::from(MicroSeedFlags::SURFACE_IS_MUSHROOMS));
        assert!(
            count(&shroom, 70) > count(&classic, 70),
            "the mushroom grass ({}) beat the classic ({})",
            count(&shroom, 70),
            count(&classic, 70)
        );
    }

    /// W4-g42 G6: the verbatim `DoSurfaceIsMushrooms` (`:2082-2168`) on a
    /// small fixture — the condition-draw band, the 60 → 70 Convert arm
    /// (NOT the old 59 stand-in), the wall-15 → 80 Convert arm, the direct
    /// 0 → 59 / 2 → 60 writes and the eight-wall → 80 set. The stream
    /// replay pins the per-row `Next(3)` condition draws (one per visited
    /// row plus one failing draw per column).
    #[test]
    fn w4_g42_the_mushroom_seed_arm_is_verbatim() {
        let mut w = World::new("t".into(), 40, 60);
        w.world_surface = 10.0;
        // Column 5: jungle grass at row 3 (active), mud wall 15 at row 4
        // (inactive), dirt 0 at row 5, grass 2 at row 6, wall 63 at row 7.
        let put = |w: &mut World, x: i32, y: i32, kind: u16, wall: u16, active: bool| {
            let i = w.index(x, y);
            w.tiles[i] = crate::tile::Tile { kind, wall, ..Default::default() };
            if active {
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        };
        put(&mut w, 5, 3, 60, 0, true);
        put(&mut w, 5, 4, 0, 15, false);
        put(&mut w, 5, 5, 0, 0, true);
        put(&mut w, 5, 6, 2, 0, true);
        put(&mut w, 5, 7, 1, 63, true);
        let mut rng = super::super::Rng(0x5EED);
        surface_is_mushrooms(&mut w, &mut rng);
        // The Convert arms: 60 → 70, wall 15 → 80 (the wall arm runs on the
        // inactive cell — the type-3 cell's `!active && wall <= 0` gate
        // passes because wall 15 > 0).
        assert_eq!(w.tile(5, 3).unwrap().kind, 70, "the jungle grass converts");
        assert_eq!(w.tile(5, 4).unwrap().wall, 80, "the mud wall converts");
        // The direct writes: the inert dirt 0 → 59 (the C# reads the stored
        // type ungated), the grass 2 → 60, the wall 63 → 80.
        assert_eq!(w.tile(5, 5).unwrap().kind, 59, "dirt → mud");
        assert_eq!(w.tile(5, 6).unwrap().kind, 60, "grass → jungle grass");
        assert_eq!(w.tile(5, 7).unwrap().wall, 80, "the grass wall → 80");
        // The stream replay: per column, one Next(3) per visited row plus
        // one failing draw. The band is `worldSurface + Next(3)` ∈ [10, 13),
        // so every column visits rows 0..=9 at minimum; the exact count is
        // data-dependent — replay the same loop shape and compare states.
        // Column 5's two Convert cells also re-frame on the pass stream
        // (`SquareTileFrame`/`SquareWallFrame` centre reset roll,
        // `WorldGen.cs:56878`/`:56894`): one Next(0,3) for the 60→70 tile at
        // row 3 and one for the wall-15→80 at row 4.
        let mut replay = super::super::Rng(0x5EED);
        for x in 0..40 {
            let mut y = 0i32;
            while (y as f64) < 10.0 + replay.range(0, 3) as f64 && y < 60 {
                if x == 5 && (y == 3 || y == 4) {
                    replay.range(0, 3);
                }
                y += 1;
            }
        }
        assert_eq!(rng.0, replay.0, "the condition-draw ledger");
    }

    /// W4-g42 G6: the skyblock early-out (`:2084-2087`) — the flag-carrying
    /// world draws NOTHING and writes nothing.
    #[test]
    fn w4_g42_the_mushroom_seed_arm_skips_skyblock() {
        let mut w = World::new("t".into(), 40, 60);
        w.world_surface = 10.0;
        w.seeds |= SeedFlags::SKYBLOCK;
        let i = w.index(5, 3);
        w.tiles[i] = crate::tile::Tile { kind: 60, ..Default::default() };
        w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        let mut rng = super::super::Rng(0x5EED);
        let before = rng.0.clone();
        surface_is_mushrooms(&mut w, &mut rng);
        assert_eq!(rng.0, before, "no draws on skyblock");
        assert_eq!(w.tile(5, 3).unwrap().kind, 60, "no writes on skyblock");
    }

    /// c3289 (`a19-079`): `DoSurfaceIsMushrooms`'s `Convert(k, l, 3, 0)`
    /// (`WorldGen.cs:2118-2125`) rides the live `WorldGen.genRand` stream
    /// through `Convert_ActuallyConvertTile` (`:56866-56881`) ->
    /// `TryConvertingOrKillingTreesAboveIfTheyWouldBecomeInvalid`
    /// (`:55356-55454`) -> `ConvertTreeAndGround` (`:55456-55606`, the base
    /// frame lottery). A palm (323) standing on a 60 -> 70 converted floor
    /// re-rolls to tree 5 and draws the frame roll from the PASS stream —
    /// the streamless wrapper would seed `UnifiedRandom::new(world.seed)`
    /// and leave the pass stream at the condition-draw ledger.
    #[test]
    fn c3289_mushroom_convert_threads_the_pass_rng_into_the_tree_cross_kill() {
        let mut w = World::new("t".into(), 40, 60);
        w.world_surface = 10.0;
        let put = |w: &mut World, x: i32, y: i32, kind: u16| {
            let i = w.index(x, y);
            w.tiles[i] = crate::tile::Tile { kind, ..Default::default() };
            w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        };
        // Trunk 323 at (5,5) on jungle grass 60 at (5,6): inside the surface
        // band and inside `ConvertTreeAndGround`'s `InWorld(5)` guard
        // (`:55458-55461`), and the ground row is active (`:55462-55466`).
        put(&mut w, 5, 5, 323);
        put(&mut w, 5, 6, 60);
        let mut rng = super::super::Rng(0x5EED);
        surface_is_mushrooms(&mut w, &mut rng);
        assert_eq!(w.tile(5, 6).unwrap().kind, 70, "the floor converts 60 -> 70");
        assert_eq!(
            w.tile(5, 5).unwrap().kind,
            5,
            "the palm 323 re-rolls to tree 5 (`:55439-55445`)"
        );
        // The tree frame lottery is the NEXT pass-stream sample after the
        // condition rolls at column 5 up to row 6 (the draw that enters
        // y = 6): `ConvertTreeAndGround` writes `frameY = 22 * genRand.Next(0, 3)`
        // (`WorldGen.cs:55532`). Pin that exact draw. (Comparing the final RNG
        // states cannot prove threading: UnifiedRandom state depends only on
        // the total number of samples, and the shifted condition loop can
        // absorb the one extra draw — as it does for seed 0x5EED.)
        let mut replay = super::super::Rng(0x5EED);
        'replay: for x in 0..40 {
            let mut y = 0i32;
            while (y as f64) < 10.0 + replay.range(0, 3) as f64 && y < 60 {
                if x == 5 && y == 6 {
                    let roll = replay.range(0, 3);
                    assert_eq!(
                        w.tile(5, 5).unwrap().frame_y,
                        (22 * roll) as i16,
                        "the base palm->tree frameY is the pass stream's Next(0,3)"
                    );
                    break 'replay;
                }
                y += 1;
            }
        }
    }

    /// `surfaceIsDesert` sands the surface band (`:2350-2586`) and the
    /// sandstone walls follow in the Finish arm.
    #[test]
    fn the_desert_world_sands_the_surface_band() {
        let classic = crate::worldgen::generate(&opts(MicroSeedFlags::none()));
        let desert = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::SURFACE_IS_DESERT,
        )));
        assert!(
            count(&desert, 53) > count(&classic, 53),
            "the sand band grew: {} vs {}",
            count(&desert, 53),
            count(&classic, 53)
        );
        // `DoSurfaceIsDesertFinish` CLEARS the surface dirt/sandstone walls
        // under the sand (`WorldGen.cs:2331-2345`, `:2580-2583`) — it does not add
        // wall 187, so the old `desert >= classic` pin inverted the C#. The
        // natural desert biome (both worlds) keeps its underground sandstone.
        assert!(sandstone(&classic) > 0, "the classic desert keeps its 187 walls");
        assert!(sandstone(&desert) > 0, "the seeded world keeps underground 187");
    }

    /// `pooEverywhere` places the poop blocks (666).
    #[test]
    fn the_poo_world_places_poop_blocks() {
        let classic = crate::worldgen::generate(&opts(MicroSeedFlags::none()));
        let poo = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::POO_EVERYWHERE,
        )));
        assert!(count(&classic, 666) == 0, "no poop in a classic world");
        assert!(count(&poo, 666) > 0, "the poop blocks landed: {}", count(&poo, 666));
    }

    /// `startInHardmode` sets `world.hard_mode` (`:1901-1902`).
    #[test]
    fn the_hardmode_world_starts_hardmode() {
        let classic = crate::worldgen::generate(&opts(MicroSeedFlags::none()));
        assert!(!classic.hard_mode);
        let hard = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::START_IN_HARDMODE,
        )));
        assert!(hard.hard_mode, "the world starts in hardmode");
    }

    /// A10-6: the `startInHardmode` world is byte-identical across two runs —
    /// `initializeHardMode` now continues the FinalCleanup stream ([`run`]'s
    /// `rng`) instead of reseeding a fresh `UnifiedRandom(seed)`, and that
    /// stream is deterministic.
    #[test]
    fn a10_6_the_hardmode_world_is_deterministic() {
        let a = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::START_IN_HARDMODE,
        )));
        let b = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::START_IN_HARDMODE,
        )));
        assert_eq!(a.tiles.len(), b.tiles.len());
        for (x, y) in a.tiles.iter().zip(&b.tiles) {
            assert_eq!(
                (x.kind, x.wall, x.frame_x, x.frame_y, x.liquid, x.flags, x.meta),
                (y.kind, y.wall, y.frame_x, y.frame_y, y.liquid, y.flags, y.meta),
                "the hardmode seed world replays"
            );
        }
    }

    /// W4-g42: the surfaceIsMushrooms seed world is deterministic (a == b)
    /// across two full generations — the verbatim `DoSurfaceIsMushrooms`
    /// (the per-row condition draws + the double-call dispatch) and the
    /// mushroom-biome lane's tile changes replay byte-identically. The
    /// classic control stays a == b too (the flag-gated arm draws nothing).
    #[test]
    fn w4_g42_the_mushroom_seed_world_is_deterministic() {
        let mk = |micro: MicroSeedFlags| {
            crate::worldgen::generate(&GenOptions {
                micro_flags: micro,
                seed: 42,
                ..Default::default()
            })
        };
        let a = mk(MicroSeedFlags::from(MicroSeedFlags::SURFACE_IS_MUSHROOMS));
        let b = mk(MicroSeedFlags::from(MicroSeedFlags::SURFACE_IS_MUSHROOMS));
        assert_eq!(a.tiles.len(), b.tiles.len());
        for (x, y) in a.tiles.iter().zip(&b.tiles) {
            assert_eq!(
                (x.kind, x.wall, x.frame_x, x.frame_y, x.liquid, x.flags, x.meta),
                (y.kind, y.wall, y.frame_x, y.frame_y, y.liquid, y.flags, y.meta),
                "the mushroom seed world replays"
            );
        }
        // The seed arm actually fired: the mushroom grass 70 grew over the
        // classic (the Convert 60 → 70 + the surface conversions).
        let classic = mk(MicroSeedFlags::none());
        assert!(
            count(&a, 70) > count(&classic, 70),
            "the mushroom grass grew: {} vs {}",
            count(&a, 70),
            count(&classic, 70)
        );
    }

    /// The count gate is micro-only (the `Variations` threshold's
    /// `activeSecretSeedCount`); classic `WorldSeedOption_*` flags do NOT
    /// raise it (A5-1/A10-4).
    #[test]
    fn the_count_gate_is_micro_only() {
        let micro = MicroSeedFlags::from(MicroSeedFlags::POO_EVERYWHERE);
        // Red-before: the retired `(micro, classic)` form returned 3 when
        // DRUNK|FOR_THE_WORTHY rode the classic argument.
        assert_eq!(active_secret_seed_count(micro), 1);
    }

    // --- F1..F7 regression tests (deep_worldgen_terrain audit) ---------------

    fn put(w: &mut World, x: i32, y: i32, kind: u16, wall: u16, active: bool) {
        let i = w.index(x, y);
        w.tiles[i] = crate::tile::Tile {
            kind,
            wall,
            ..Default::default()
        };
        if active {
            w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        }
    }

    /// F1 (`WorldGen.cs:1898-1941`, `:56081-56218`): `no_infection` PURIFIES
    /// through Convert type 0 — it never zeroes tiles. Ebonstone→stone,
    /// corrupt grass→grass, ordinary stone/dirt/sand untouched, mushroom
    /// grass 70 / wall 80 kept.
    #[test]
    fn f1_no_infection_purifies_through_convert_type0() {
        let mut w = World::new("t".into(), 12, 12);
        w.world_surface = 6.0;
        w.rock_layer = 8.0;
        put(&mut w, 2, 2, 1, 0, true); // ordinary stone stays stone
        put(&mut w, 3, 2, 25, 0, true); // ebonstone -> stone
        put(&mut w, 4, 2, 23, 0, true); // corrupt grass -> grass
        put(&mut w, 5, 2, 0, 0, true); // dirt stays dirt
        put(&mut w, 6, 2, 53, 0, true); // sand stays sand
        put(&mut w, 7, 2, 70, 80, true); // mushroom grass/wall kept
        let mut rng = super::super::Rng(0x51EED);
        no_infection(&mut w, &mut rng, MicroSeedFlags::none());
        assert_eq!(w.tile(2, 2).unwrap().kind, 1, "ordinary stone untouched");
        assert_eq!(w.tile(3, 2).unwrap().kind, 1, "ebonstone purified to stone");
        assert_eq!(w.tile(4, 2).unwrap().kind, 2, "corrupt grass purified");
        assert_eq!(w.tile(5, 2).unwrap().kind, 0, "dirt untouched");
        assert_eq!(w.tile(6, 2).unwrap().kind, 53, "sand untouched");
        assert_eq!(w.tile(7, 2).unwrap().kind, 70, "mushroom grass kept");
        assert_eq!(w.tile(7, 2).unwrap().wall, 80, "mushroom wall kept");
        // The world was not destroyed into dirt: the stone still exists.
        assert!(
            w.tiles.iter().filter(|t| t.active() && t.kind == 1).count() >= 2,
            "the world keeps its stone"
        );
    }

    /// F2 (`WorldGen.cs:2224-2229`): the `Next(3)` band is drawn per ROW, not
    /// per column — the stream advances once per visited row.
    #[test]
    fn f2_world_is_frozen_draws_next3_per_row() {
        let mut w = World::new("t".into(), 8, 50);
        w.rock_layer = 20.0;
        put(&mut w, 1, 5, 1, 0, true);
        put(&mut w, 1, 25, 1, 0, true);
        let mut rng = super::super::Rng(0x1234);
        world_is_frozen(&mut w, &mut rng, MicroSeedFlags::none(), 6);
        assert_eq!(w.tile(1, 5).unwrap().kind, 161, "stone in the band freezes");
        assert_eq!(w.tile(1, 25).unwrap().kind, 1, "below the band untouched");
        let mut replay = super::super::Rng(0x1234);
        for _x in 0..8 {
            let mut y = 0i32;
            while (y as f64) < 20.0 + replay.range(0, 3) as f64 && y < 50 {
                y += 1;
            }
        }
        assert_eq!(rng.0, replay.0, "one Next(3) per visited row");
    }

    /// F3/F7 (`WorldGen.cs:1949-1956`): hallow's band is per row, and the
    /// noSurface half-band applies only when worldIsInfected AND noInfection
    /// are both on.
    #[test]
    fn f3_hallow_draws_next3_per_row_and_f7_halves_only_for_the_pair() {
        let mk = |micro: MicroSeedFlags| {
            let mut w = World::new("t".into(), 8, 60);
            w.world_surface = 12.0;
            w.rock_layer = 40.0;
            put(&mut w, 1, 5, 2, 0, true);
            let mut rng = super::super::Rng(0xA11CE);
            hallow_on_the_surface(&mut w, &mut rng, micro);
            (w, rng)
        };
        // F3: noSurface off -> top = worldSurface (12); one Next(3)/row.
        let (w, rng) = mk(MicroSeedFlags::none());
        assert_eq!(w.tile(1, 5).unwrap().kind, 109, "grass -> hallow grass");
        let mut replay = super::super::Rng(0xA11CE);
        for _x in 0..8 {
            let mut y = 0i32;
            while (y as f64) < 12.0 + replay.range(0, 3) as f64 && y < 60 {
                y += 1;
            }
        }
        assert_eq!(rng.0, replay.0, "one Next(3) per visited row");
        // F7: noSurface alone (no worldIsInfected) -> full rockLayer, not half.
        let (_, rng_ns) = mk(MicroSeedFlags::from(MicroSeedFlags::NO_SURFACE));
        let mut replay = super::super::Rng(0xA11CE);
        for _x in 0..8 {
            let mut y = 0i32;
            while (y as f64) < 40.0 + replay.range(0, 3) as f64 && y < 60 {
                y += 1;
            }
        }
        assert_eq!(rng_ns.0, replay.0, "noSurface alone keeps the full rockLayer");
        // Both flags -> rockLayer/2.
        let (_, rng_pair) = mk(MicroSeedFlags::from(
            MicroSeedFlags::NO_SURFACE
                | MicroSeedFlags::WORLD_IS_INFECTED
                | MicroSeedFlags::NO_INFECTION,
        ));
        let mut replay = super::super::Rng(0xA11CE);
        for _x in 0..8 {
            let mut y = 0i32;
            while (y as f64) < 20.0 + replay.range(0, 3) as f64 && y < 60 {
                y += 1;
            }
        }
        assert_eq!(rng_pair.0, replay.0, "the pair halves the noSurface band");
    }

    /// F4 (`WorldGen.cs:2507-2585`): the 23/199/109 arms re-skin their 7×7
    /// `53` neighbours to 112/234/116 (23 was wrongly 234), and the band is
    /// drawn per row.
    #[test]
    fn f4_desert_neighbours_are_112_234_116() {
        let mut w = World::new("t".into(), 24, 20);
        w.world_surface = 8.0;
        put(&mut w, 5, 4, 23, 0, true);
        put(&mut w, 7, 4, 53, 0, true);
        put(&mut w, 14, 4, 199, 0, true);
        put(&mut w, 16, 4, 53, 0, true);
        put(&mut w, 20, 4, 109, 0, true);
        put(&mut w, 22, 4, 53, 0, true);
        let mut rng = super::super::Rng(0xD35E47);
        surface_is_desert(&mut w, &mut rng, 8.0, MicroSeedFlags::none(), 0);
        assert_eq!(w.tile(5, 4).unwrap().kind, 112, "corrupt grass -> 112");
        assert_eq!(w.tile(7, 4).unwrap().kind, 112, "23 neighbour -> 112 (not 234)");
        assert_eq!(w.tile(14, 4).unwrap().kind, 234, "crimson grass -> 234");
        assert_eq!(w.tile(16, 4).unwrap().kind, 234, "199 neighbour -> 234");
        assert_eq!(w.tile(20, 4).unwrap().kind, 116, "hardened-sand arm -> 116");
        assert_eq!(w.tile(22, 4).unwrap().kind, 116, "109 neighbour -> 116");
        let mut replay = super::super::Rng(0xD35E47);
        for _x in 0..24 {
            let mut y = 0i32;
            while (y as f64) < 8.0 + replay.range(0, 3) as f64 && y < 20 {
                y += 1;
            }
        }
        assert_eq!(rng.0, replay.0, "one Next(3) per visited row");
    }

    /// F5 (`WorldGen.cs:2282-2348`): the per-column SolidTile3/fence state
    /// machine — the seven-row sand skin and the wall-63 clear after the
    /// first solid.
    #[test]
    fn f5_desert_finish_skins_sand_and_clears_cloud_wall() {
        let mut w = World::new("t".into(), 30, 40);
        w.world_surface = 20.0;
        w.rock_layer = 25.0;
        for y in 8..=20 {
            put(&mut w, 10, y, 1, 0, true);
        }
        put(&mut w, 10, 9, 397, 0, true); // under a solid row -> skins to 53
        if let Some(t) = w.tile_mut(10, 12) {
            t.wall = 63;
        }
        surface_is_desert_finish(&mut w, &mut super::super::Rng(1), MicroSeedFlags::none());
        assert_eq!(w.tile(10, 9).unwrap().kind, 53, "397 sand skin -> 53");
        assert_eq!(w.tile(10, 12).unwrap().wall, 2, "cloud wall 63 -> 2");
    }

    /// F6 (`WorldGen.cs:11242-11249`): the drunk half-split uses the SECOND
    /// Reset draw (`crimsonLeft`), not the first (`jungleHut`, `:11193`).
    #[test]
    fn f6_crimson_left_is_the_second_reset_draw() {
        let mut distinguished = false;
        for seed in 1..=20u64 {
            // The correct read: jungleHut Next(5), then crimsonLeft Next(2).
            let mut reset = super::super::Rng(seed);
            let _jungle_hut = reset.range(0, 5);
            let second = reset.range(0, 2) == 1;
            // The old, wrong read: crimsonLeft as the first draw.
            let mut first_rng = super::super::Rng(seed);
            let first = first_rng.range(0, 2) == 1;
            distinguished |= first != second;

            let mut w = World::new("t".into(), 10, 20);
            w.world_surface = 5.0;
            w.rock_layer = 12.0;
            put(&mut w, 1, 12, 1, 0, true); // left half
            put(&mut w, 8, 12, 1, 0, true); // right half
            let opts = GenOptions {
                width: 10,
                height: 20,
                seed,
                flags: SeedFlags::from(SeedFlags::DRUNK),
                crimson: false,
                ..Default::default()
            };
            let mut rng = super::super::Rng(seed);
            world_is_infected(&mut w, &mut rng, MicroSeedFlags::none(), &opts);
            let expect_left = crate::spread::convert_tile(1, !second).unwrap();
            let expect_right = crate::spread::convert_tile(1, second).unwrap();
            assert_eq!(w.tile(1, 12).unwrap().kind, expect_left, "seed {seed} left");
            assert_eq!(w.tile(8, 12).unwrap().kind, expect_right, "seed {seed} right");
        }
        assert!(
            distinguished,
            "some seed must distinguish the first and second Reset draws"
        );
    }

    /// c3292: `DoWorldIsInfected`'s `Convert` cell (`WorldGen.cs:55639-55660`).
    /// The torch arm is the FIRST tile arm (`:55692-55695` crimson 19 /
    /// `:55853-55856` corruption 18), `Convert_ActuallyConvertTile` only
    /// re-types ACTIVE cells (`:56868`), and the cell rejects the one-cell
    /// `InWorld(i2, j2, 1)` margin (`:55641`).
    #[test]
    fn world_is_infected_restyles_torches_and_skips_inactive_and_margin() {
        let mk = |crimson: bool| {
            let mut w = World::new("t".into(), 16, 24);
            w.world_surface = 5.0;
            w.rock_layer = 12.0;
            // A torch is tileFrameImportant (the post-convert re-frame must
            // not take the connected-frame path over it) and needs its
            // standing support (`CheckTorch`).
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.frame_important[4] = true;
            put(&mut w, 7, 12, 4, 0, true); // active torch, style 0
            put(&mut w, 7, 13, 1, 0, true); // the torch's standing support
            put(&mut w, 4, 12, 1, 1, true); // active stone + stone wall
            put(&mut w, 6, 12, 1, 0, false); // inactive stone: never re-typed
            put(&mut w, 0, 12, 1, 1, true); // InWorld margin x == 0
            put(&mut w, 15, 12, 1, 1, true); // InWorld margin x == width-1
            put(&mut w, 8, 23, 1, 0, true); // InWorld margin y == height-1
            let opts = GenOptions {
                width: 16,
                height: 24,
                crimson,
                ..Default::default()
            };
            let mut rng = super::super::Rng(7);
            world_is_infected(&mut w, &mut rng, MicroSeedFlags::none(), &opts);
            w
        };
        let corrupt = mk(false);
        assert_eq!(
            corrupt.tile(7, 12).unwrap().frame_y,
            18 * 22,
            "corruption torch -> style 18"
        );
        assert_eq!(corrupt.tile(4, 12).unwrap().kind, 25, "active stone -> ebonstone");
        assert_eq!(corrupt.tile(4, 12).unwrap().wall, 3, "stone wall -> ebonstone wall");
        assert_eq!(corrupt.tile(6, 12).unwrap().kind, 1, "inactive cell untouched");
        assert_eq!(corrupt.tile(0, 12).unwrap().kind, 1, "margin x=0 untouched");
        assert_eq!(corrupt.tile(0, 12).unwrap().wall, 1, "margin wall untouched");
        assert_eq!(corrupt.tile(15, 12).unwrap().kind, 1, "margin x=width-1 untouched");
        assert_eq!(corrupt.tile(8, 23).unwrap().kind, 1, "margin y=height-1 untouched");

        let crimson = mk(true);
        assert_eq!(
            crimson.tile(7, 12).unwrap().frame_y,
            19 * 22,
            "crimson torch -> style 19"
        );
        assert_eq!(crimson.tile(4, 12).unwrap().kind, 203, "active stone -> crimstone");
        assert_eq!(crimson.tile(4, 12).unwrap().wall, 83, "stone wall -> crimstone wall");
        assert_eq!(crimson.tile(6, 12).unwrap().kind, 1, "inactive cell untouched");
    }

    /// Audit 4 c30854/c30855: `DoWorldIsInfected`'s `Convert` cell
    /// (`WorldGen.cs:55639-55728`) reaches `Convert_ActuallyConvertTile`
    /// (`:56866-56881`) -> `TryConvertingOrKillingTreesAboveIfTheyWouldBecomeInvalid`
    /// (`:55356-55454`) -> `ConvertTreeAndGround` (`:55456-55606`): a palm 323 on
    /// converted grass (2 -> 23) re-rolls to tree 5 on the live pass stream.
    #[test]
    fn world_is_infected_cross_converts_a_palm_above_converted_grass() {
        let mut w = World::new("t".into(), 16, 24);
        w.world_surface = 5.0;
        w.rock_layer = 12.0;
        put(&mut w, 5, 5, 323, 0, true);
        put(&mut w, 5, 6, 2, 0, true);
        let opts = GenOptions {
            width: 16,
            height: 24,
            crimson: false,
            ..Default::default()
        };
        let mut rng = super::super::Rng(0x51EED);
        world_is_infected(&mut w, &mut rng, MicroSeedFlags::none(), &opts);
        assert_eq!(w.tile(5, 6).unwrap().kind, 23, "grass 2 -> corrupt grass 23");
        assert_eq!(
            w.tile(5, 5).unwrap().kind,
            5,
            "the palm 323 above the converted floor re-rolls to tree 5 (`:55356-55454`)"
        );
    }

    /// c3290: `DoWorldIsFrozenFinish` (`WorldGen.cs:2172-2191`): the `Next(2)`
    /// is drawn per chest record (left operand of `||`); on roll 0 with
    /// `item[1].stack != 0`, `SetDefaults(1869)` writes the Present into the
    /// first empty slot from index 1. Seed 1's first three `Next(2)` draws are
    /// all 0 (`0, 0, 0`).
    #[test]
    fn c3290_frozen_finish_writes_present_1869_into_first_empty_slot() {
        let item = |kind: u16| crate::save::ChestItem {
            stack: 1,
            kind,
            prefix: 0,
        };
        let empty = crate::save::ChestItem {
            stack: 0,
            kind: 0,
            prefix: 0,
        };
        let mut w = World::new("t".into(), 8, 8);
        w.chests.push(crate::save::ChestRecord {
            x: 1,
            y: 1,
            name: "hit".into(),
            slots: vec![item(1), item(2)],
            max_items: 40,
        });
        w.chests.push(crate::save::ChestRecord {
            x: 2,
            y: 1,
            name: "empty-slot-1".into(),
            slots: vec![item(3), empty],
            max_items: 40,
        });
        w.chests.push(crate::save::ChestRecord {
            x: 3,
            y: 1,
            name: "hit-gap".into(),
            slots: vec![item(4), item(5), empty, item(6)],
            max_items: 40,
        });
        let mut rng = super::super::Rng(1);
        world_is_frozen_finish(&mut w, &mut rng);
        assert_eq!(w.chests[0].slots.len(), 3, "slot 2 materialized");
        assert_eq!(w.chests[0].slots[2], item(1869), "first empty slot filled");
        assert_eq!(w.chests[1].slots, vec![item(3), empty], "slot 1 empty: no write");
        assert_eq!(w.chests[2].slots[2], item(1869), "the gap at slot 2 takes 1869");
        assert_eq!(w.chests[2].slots[3], item(6), "later slots untouched");
    }

    /// c3291: `DoHallowOnSurface`'s `Convert(i, j, 2, ...)` calls
    /// (`WorldGen.cs:1958-2005`) gate every cell on `InWorld(i2, j2, 1)`
    /// (`:55641`, `:9640-9647`), so the x = 0 / x = width-1 / y = height-1
    /// border ring keeps its tile and wall.
    #[test]
    fn c3291_hallow_on_the_surface_skips_the_inworld_margin_ring() {
        let mut w = World::new("t".into(), 16, 24);
        // The band covers every row so the border row is reached.
        w.world_surface = 30.0;
        put(&mut w, 5, 5, 2, 63, true); // interior
        put(&mut w, 0, 5, 2, 63, true); // margin x == 0
        put(&mut w, 15, 5, 2, 63, true); // margin x == width-1
        put(&mut w, 8, 23, 2, 63, true); // margin y == height-1
        let mut rng = super::super::Rng(0xA11CE);
        hallow_on_the_surface(&mut w, &mut rng, MicroSeedFlags::none());
        assert_eq!(w.tile(5, 5).unwrap().kind, 109, "interior grass -> hallow grass");
        assert_eq!(w.tile(5, 5).unwrap().wall, 70, "interior wall 63 -> 70");
        for (x, y) in [(0, 5), (15, 5), (8, 23)] {
            assert_eq!(w.tile(x, y).unwrap().kind, 2, "margin tile untouched at ({x},{y})");
            assert_eq!(w.tile(x, y).unwrap().wall, 63, "margin wall untouched at ({x},{y})");
        }
    }

    /// Cluster c31060: `SolidTile3` tests `nactive()` (`WorldGen.cs:71241`),
    /// so an active but actuated-off (`inactive()`) solid block is NOT solid.
    #[test]
    fn c31060_solid_tile3_rejects_an_actuated_off_solid() {
        let mut w = World::new("t".into(), 16, 24);
        put(&mut w, 5, 5, 1, 0, true);
        assert!(solid_tile3(&w, 5, 5), "plain active stone is SolidTile3");
        w.tile_mut(5, 5).unwrap().flags |= crate::tile::FLAG_INACTIVE;
        assert!(!solid_tile3(&w, 5, 5), "nactive() vetoes the actuated-off tile");
    }

    /// c30845/c30844: `DoSurfaceIsMushrooms`'s `noSurface` arm
    /// (`WorldGen.cs:2088-2113`) is a whole-map scan with no surface-band
    /// loop: walls 64/204/205/206/207 → 80, active 60 → `Convert(3)`, active
    /// 70 / wall 80 → `Convert(0)`; the normal loop's `2 → 60` / `0 → 59`
    /// writes and its per-row `Next(3)` draws do not run.
    #[test]
    fn c30845_mushroom_no_surface_arm_scans_the_whole_map() {
        let mut w = World::new("t".into(), 20, 20);
        w.world_surface = 10.0;
        w.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::NO_SURFACE);
        put(&mut w, 5, 3, 2, 0, true); // grass: the normal loop would 2 -> 60
        put(&mut w, 6, 3, 0, 0, true); // dirt: the normal loop would 0 -> 59
        put(&mut w, 7, 3, 5, 204, false); // plain wall 204 -> 80
        let mut rng = super::super::Rng(0x5EED);
        let before = rng.0.clone();
        surface_is_mushrooms(&mut w, &mut rng);
        assert_eq!(w.tile(5, 3).unwrap().kind, 2, "no 2 -> 60 in the noSurface arm");
        assert_eq!(w.tile(6, 3).unwrap().kind, 0, "no 0 -> 59 in the noSurface arm");
        assert_eq!(w.tile(7, 3).unwrap().wall, 80, "wall 204 -> 80");
        assert_eq!(rng.0, before, "no band condition draws (no Convert cells here)");

        let mut w2 = World::new("t2".into(), 20, 20);
        w2.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::NO_SURFACE);
        put(&mut w2, 5, 3, 60, 0, true);
        let mut rng2 = super::super::Rng(0x5EED);
        surface_is_mushrooms(&mut w2, &mut rng2);
        assert_eq!(w2.tile(5, 3).unwrap().kind, 70, "active 60 -> Convert(3) -> 70");
    }

    /// c30835/c30836: `DoSurfaceIsDesertFinish` runs `TileFrame(i, j)` for
    /// tile kinds 3/73/27 (`WorldGen.cs:2296-2299`) between the wall-63 clear
    /// and the `j <= num` cloud-line continue: a surface plant whose ground
    /// is gone is killed by `PlantCheck`.
    #[test]
    fn c30835_desert_finish_reframes_plants_and_sunflowers() {
        let mut w = World::new("t".into(), 30, 40);
        w.world_surface = 20.0;
        w.rock_layer = 25.0;
        put(&mut w, 10, 10, 3, 0, true); // active plant with no ground below
        let mut rng = super::super::Rng(1);
        surface_is_desert_finish(&mut w, &mut rng, MicroSeedFlags::none());
        assert!(
            !w.tile(10, 10).is_some_and(|t| t.active() && t.kind == 3),
            "the unsupported plant is reframed (PlantCheck kills it)"
        );
    }

    /// c30847/c30848/c30849: `DoWorldIsFrozenFinish`'s endless-Christmas arm
    /// (`WorldGen.cs:2192-2208`): a Guide (22) in the starter ledger becomes a
    /// Santa (142) at home = spawn, direction 1, keeping the Guide's position.
    #[test]
    fn c30848_frozen_finish_swaps_guide_for_santa_at_endless_christmas() {
        let mut w = World::new("t".into(), 8, 8);
        w.spawn_x = 4;
        w.spawn_y = 2;
        w.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::ENDLESS_CHRISTMAS);
        w.gen_npcs.push(crate::worldgen::starter_npcs::StarterNpc {
            kind: 22,
            x: 64.0,
            y: 32.0,
            home_x: 4,
            home_y: 2,
            homeless: true,
            direction: -1,
            given_name_key: "",
            variation: -1,
            name_roll: 7,
            name_variation: -1,
        });
        let mut rng = super::super::Rng(1);
        let before = rng.0.clone();
        world_is_frozen_finish(&mut w, &mut rng);
        let n = &w.gen_npcs[0];
        assert_eq!(n.kind, 142, "Guide 22 -> Santa 142");
        assert_eq!((n.x, n.y), (64.0, 32.0), "Santa takes the Guide's position");
        assert_eq!((n.home_x, n.home_y), (4, 2), "home = spawn tile");
        assert_eq!(n.direction, 1, "direction 1");
        assert_eq!(rng.0, before, "no draws without For the Worthy");
    }

    /// A06-0112 (`WorldGen.cs:2448-2451`, `:64514-64548`): the desert-rim
    /// cactus/larva kill is the full `KillTile` (noItem under worldgen): the
    /// clear tail drops half-brick/slope/paint/Glow/Echo/frameNumber/inActive,
    /// resets frames and the 3x3 `SquareTileFrame` re-frames the neighbourhood.
    #[test]
    fn a06_0112_desert_rim_kill_tile_clears_full_cell_and_reframes_square() {
        let mut w = World::new("t".into(), 40, 60);
        w.world_surface = 20.0;
        w.rock_layer = 30.0;
        for (x, kind, wall) in [(10, 484u16, 187u16), (14, 485, 216)] {
            put(&mut w, x, 10, kind, wall, true);
            let idx = w.index(x, 10);
            w.tiles[idx].flags |= crate::tile::FLAG_HALF_BRICK
                | crate::tile::FLAG_INACTIVE
                | crate::tile::FLAG_FULLBRIGHT;
            w.tiles[idx].set_slope(2);
            w.tiles[idx].set_paint(7);
            w.tiles[idx].frame_x = 18;
            w.tiles[idx].frame_y = 36;
            w.set_frame_number(idx, 5);
            w.set_invisible_block(x, 10, true);
        }
        // Unsupported plant directly above the 484: the kill's 3x3
        // `SquareTileFrame` must reach it (PlantCheck kills it).
        put(&mut w, 10, 9, 3, 0, true);
        let mut rng = super::super::Rng(0x5EED);
        surface_is_desert_no_surface(&mut w, &mut rng);
        for x in [10, 14] {
            let t = *w.tile(x, 10).unwrap();
            assert_eq!(t.kind, 0, "the rim cactus/larva at x = {x} is cleared");
            assert!(!t.active(), "the cell at x = {x} is inactive");
            assert!(!t.half_brick() && t.slope() == 0, "half-brick/slope cleared");
            assert!(!t.inactive(), "the inActive bit is cleared (`:64547`)");
            assert!(!t.fullbright_block(), "the Glow coating is cleared (`:64518`)");
            assert_eq!(t.paint(), 0, "the block paint is cleared (`:64518`)");
            assert_eq!(w.frame_number(w.index(x, 10)), 0, "frameNumber(0) (`:64519`)");
            assert!(!w.invisible_block(x, 10), "the Echo coating is cleared (`:64518`)");
            assert_eq!(t.wall, 0, "the rim restoration still clears the wall (`:2501`)");
        }
        assert!(
            !w.tile(10, 9).is_some_and(|t| t.active() && t.kind == 3),
            "the 3x3 SquareTileFrame re-framed the plant above the killed 484"
        );
    }
}
