//! Liquid placement: the vanilla Lakes pass (`pass_lakes`/`son_of_lakinater`,
//! wired as `step_liquids` in `pipeline.rs`),
//! the Waterfalls pass's liquid-edge half-brick sweep (W4-d103), and
//! the generation-time settle machinery (`QuickWater`/`WaterCheck`/the
//! quick-settle loop) the `Settle Liquids` and `Settle Liquids Again`
//! passes share (W4-d106 R2, re-based onto the f25 settle core).

use super::TILE_DIRT;
use super::noise::Rng;
use super::terrain::{Layers, SurfaceMap};
use crate::liquid::LiquidSystem;
use crate::tile::{FLAG_ACTIVE, FLAG_LIQUID_HONEY, FLAG_LIQUID_LAVA, LiquidKind, Tile};
use crate::world::World;

/// Depth of the lake floor below the water line: 1 tile at the shore, 6 at the
/// centre. Cosine profile of the legacy compact carve (`place_liquids`), which
/// is test-only — the live `Lakes` step is [`pass_lakes`].
#[cfg(test)]
pub(crate) fn lake_floor_depth(dx: i32, half: i32) -> i32 {
    let t = dx as f32 / half as f32;
    let c = (t * std::f32::consts::FRAC_PI_2).cos();
    1 + (5.0 * c * c).round() as i32
}

/// The lake-bowl half of the C# `Lakes` pass (`WorldGen.SonOfLakinater`): carve
/// a shallow bowl into the finished terrain, lower the surface map to the
/// carved floor and fill the air cells at/below the water line.
#[cfg(test)]
fn carve_lake(
    world: &mut World,
    map: &mut SurfaceMap,
    width: i32,
    lake_center: i32,
    lake_half: i32,
    lake_level: i32,
) {
    let surface = &mut map.heights;
    for dx in -lake_half..=lake_half {
        let x = lake_center + dx;
        if x < 1 || x >= width - 1 {
            continue;
        }
        let floor = lake_level + lake_floor_depth(dx, lake_half);
        let top = surface[x as usize];
        if top < floor {
            // Lower the ground: clear every tile from the old surface to the floor.
            // Above the water line the cut is open air, so the old dirt wall goes too
            // (surface lakes in the original have no wall behind the exposed bank).
            for y in top..floor {
                let i = world.index(x, y);
                let wall = if y < lake_level {
                    0
                } else {
                    world.tiles[i].wall
                };
                world.tiles[i] = Tile {
                    wall,
                    ..Default::default()
                };
            }
        } else if top > floor {
            // Natural ground sits below the water line (beach ramp overlap); raise a
            // dirt floor so the bowl still holds water.
            for y in floor..top {
                let i = world.index(x, y);
                let wall = world.tiles[i].wall;
                world.tiles[i] = Tile {
                    kind: TILE_DIRT,
                    wall,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        // Bowl floor: dirt, solid, level (slopes are applied later from `surface`).
        let i = world.index(x, floor);
        let wall = world.tiles[i].wall;
        world.tiles[i] = Tile {
            kind: TILE_DIRT,
            wall,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        surface[x as usize] = floor;
        // Water only in air cells at/below the water line; never above `lake_level`.
        for y in lake_level..floor {
            let i = world.index(x, y);
            if !world.tiles[i].active() {
                world.tiles[i].liquid = 255;
                world.tiles[i].flags &= !(FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY);
            }
        }
    }
}

/// Legacy compact near-spawn lake carve — test-only since the live Lakes
/// step is [`pass_lakes`] (`pipeline.rs::step_liquids`). Carves the fixture's
/// lake bowl into the finished terrain and lowers the lake columns of the
/// surface map to the carved floor.
///
/// C-2: `tunnel_x`/`num_tunnels` is the Tunnels anchor ledger. The C# Lakes
/// pass refuses a candidate within 100 tiles of any anchor
/// (`WorldGen.cs:14676-14683`); the port's deterministic near-spawn lake runs
/// the same veto before the carve.
///
/// The pass body is gated by `!Skyblock.denyAllGeneration &&
/// !SecretSeed.noSurface.Enabled` (`WorldGen.cs:14626`): a skyblock or
/// noSurface world places no lake. `terrain.rs` no longer flattens a
/// deterministic lake span.
#[cfg(test)]
pub(crate) fn place_liquids(
    world: &mut World,
    _rng: &mut Rng,
    map: &mut SurfaceMap,
    _layers: &Layers,
    width: i32,
    tunnel_x: &[i32],
    num_tunnels: i32,
) {
    // `WorldGen.cs:14626` — `!Skyblock.denyAllGeneration &&
    // !SecretSeed.noSurface.Enabled`: skip the whole Lakes body.
    if world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK)
        || world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
    {
        return;
    }
    // --- liquids ------------------------------------------------------------
    let lake_center = map.lake_center;
    let lake_half = map.lake_half;
    let lake_level = map.lake_level;
    // `WorldGen.cs:14676-14683`: `for (l < numTunnels) if (Abs(x -
    // tunnelX[l]) < 100) flag = true`.
    let lake_blocked = tunnel_x
        .iter()
        .take(num_tunnels.max(0) as usize)
        .any(|&tx| (lake_center - tx).abs() < 100);
    if !lake_blocked {
        carve_lake(world, map, width, lake_center, lake_half, lake_level);
    }
    // Ocean water at both shores — retired in M5-OCEAN phase 2: the
    // faithful `Beaches` pass (`WorldGen.cs:14888`) carves the ocean prism
    // and owns the water; the compact flood would double-place it inside
    // the carved columns.
}

// --- the vanilla Lakes pass (`WorldGen.cs:14624-14766` + `SonOfLakinater`
// `:81124-81308`) ----------------------------------------------------------
//
// `pass_lakes` is the live Lakes step: `pipeline.rs` registers it as
// `step!("liquids", "Lakes", step_liquids)` and `step_liquids` calls
// `liquids::pass_lakes` with the `LakesAnchors` it publishes —
// `tunnel_x`/`num_tunnels`, `mCaveX[..numMCaves]` (`:14668-14675`) and
// `UndergroundDesertLocation` (`:14750`). The old compact `place_liquids` /
// `carve_lake` below is a test-only legacy helper; `terrain.rs` no longer
// flattens a deterministic lake span.

/// `GenVars.lakesBeachAvoidance` (`GenVars.cs:122`, set in `Reset`
/// `WorldGen.cs:11225-11229`): `beachSandRandomCenter + 20`, where
/// `beachSandRandomCenter = beachBordersWidth(275) + 5 + 40 = 320`.
const LAKES_BEACH_AVOIDANCE: i32 = 340;

/// `GenVars.maxLakes` (`GenVars.cs:256`): the Lakes loop stops at
/// `numLakes >= maxLakes - 1` (49).
const MAX_LAKES: usize = 50;

/// The `GenVars` anchors the C# `Lakes` pass reads besides the Tunnels
/// ledger: `mCaveX[..numMCaves]` (`GenVars.cs:228-232`) and
/// `UndergroundDesertLocation` (`GenVars.cs:138`). Constructed by
/// `pipeline.rs::step_liquids`, the live Lakes step.
pub(crate) struct LakesAnchors<'a> {
    pub(crate) m_cave_x: &'a [i32],
    pub(crate) num_m_caves: i32,
    pub(crate) underground_desert: Option<super::desert::Rect>,
}

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70892`): active solid, not
/// a solid-top platform, flat (slope 0), no half brick, not actuated-inactive;
/// an out-of-range read is `false` (the C# throws into the `catch`).
fn solid_tile_lake(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            // `A06-0015`: live `Main.tileSolid` (484 etc. windows).
            && world.tile_solid_live(t.kind)
            && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
            && !t.inactive()
    })
}

/// `WorldGen.WillWaterPlacedHereStayPut` (`WorldGen.cs:79829-79836`): the
/// cell below AND both side cells are `active && tileSolid && !tileSolidTop`,
/// or already hold full liquid (the islands.rs helper, copied because that
/// one is private).
fn will_water_stay_put(world: &World, x: i32, y: i32) -> bool {
    let held = |px: i32, py: i32| {
        world.tile(px, py).is_some_and(|t| {
            (t.active()
                && world.tile_solid_live(t.kind)
                && !crate::tiledata::TILE_SOLID_TOP.has(t.kind))
                || t.liquid == 255
        })
    };
    held(x, y + 1) && held(x - 1, y) && held(x + 1, y)
}

/// `WallID.Sets.WallTypeToTerrainTileType` (`WallID.cs:101`, the
/// `CreateUshortSet(0, 40,147, 71,161, 15,59, 86,225, 3,25, 83,203,
/// 178,367, 180,368)` set): the cleanup.rs helper, copied because that one
/// is private.
fn wall_to_terrain_tile(wall: u16) -> u16 {
    match wall {
        40 => 147,
        71 => 161,
        15 => 59,
        86 => 225,
        3 => 25,
        83 => 203,
        178 => 367,
        180 => 368,
        _ => 0,
    }
}

/// `Main.tile[x, y].wall > 0` on an in-bounds cell (out-of-range reads false;
/// the C# would throw).
fn wall_positive(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.wall > 0)
}

/// `Utils.Lerp` (`Utils.cs:107-110`): `a + (b - a) * t`.
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The vanilla `Lakes` pass (`WorldGen.cs:14624-14766`): `Next(3n, 6n)`
/// lake attempts, the location rolls with the anniversary / centre-band
/// retries, the `LakeX` (150) / `mCaveX` (100) / `tunnelX` (100) vetoes, the
/// surface walk + 53 veto, the 50-radius 203/25 scan, the ±20 solid-floor
/// walk, the 60-radius roof scan, the `>= 0.8` solid-density gate + the
/// underground-desert rect veto, then `SonOfLakinater(num4, num5)`.
pub(crate) fn pass_lakes(
    world: &mut World,
    rng: &mut Rng,
    layers: &Layers,
    width: i32,
    tunnel_x: &[i32],
    num_tunnels: i32,
    anchors: LakesAnchors<'_>,
) {
    // `:14626`: `!Skyblock.denyAllGeneration && !SecretSeed.noSurface.Enabled`.
    if world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK)
        || world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
    {
        return;
    }
    // Sub-vanilla guard: at `width < 2 * avoid` the location roll
    // `Next(avoid, width - avoid)` would invert if the loop ran; skip before
    // any draw. At `width == 2 * avoid` the C# `Next(3n, 6n)` is still a
    // legal empty-range `Next(0, 0)` that consumes one `Sample` (num2 == 0,
    // so the location loop never runs) — let that draw happen.
    if width < LAKES_BEACH_AVOIDANCE * 2 {
        return;
    }
    let height = world.height;
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let dont_starve = world
        .seeds
        .contains(crate::seeds::SeedFlags::DONT_STARVE);
    // `:14628-14630`: `Next((int)(W/4200*3.0), (int)(W/4200*6.0))`.
    let num = width as f64 / 4200.0;
    let num2 = rng.range((num * 3.0) as i32, (num * 6.0) as i32);
    let mut lake_x: Vec<i32> = Vec::new();
    for _ in 0..num2 {
        // `:14634-14637`: `numLakes >= maxLakes - 1`.
        if lake_x.len() >= MAX_LAKES - 1 {
            break;
        }
        let mut num3 = width / 4;
        while num3 > 0 {
            let mut flag = false;
            num3 -= 1;
            // `:14644-14659`: the location roll + the anniversary/band arms.
            let mut num4 = rng.range(LAKES_BEACH_AVOIDANCE, width - LAKES_BEACH_AVOIDANCE);
            if tenth && !remix {
                num4 = rng.range(
                    (width as f64 * 0.15) as i32,
                    (width as f64 * 0.85) as i32,
                );
                while dont_starve
                    && (num4 as f64) > width as f64 * 0.45
                    && (num4 as f64) < width as f64 * 0.55
                {
                    num4 = rng.range(
                        (width as f64 * 0.15) as i32,
                        (width as f64 * 0.85) as i32,
                    );
                }
            } else {
                while (num4 as f64) > width as f64 * 0.45
                    && (num4 as f64) < width as f64 * 0.55
                {
                    num4 = rng.range(LAKES_BEACH_AVOIDANCE, width - LAKES_BEACH_AVOIDANCE);
                }
            }
            // `:14660-14667`: the 150-tile LakeX veto.
            for &lx in &lake_x {
                if (num4 - lx).abs() < 150 {
                    flag = true;
                    break;
                }
            }
            // `:14668-14675`: the 100-tile mCaveX veto.
            let mcaves = anchors.num_m_caves.max(0) as usize;
            for &mx in anchors.m_cave_x.iter().take(mcaves) {
                if (num4 - mx).abs() < 100 {
                    flag = true;
                    break;
                }
            }
            // `:14676-14683`: the 100-tile tunnelX veto.
            for &tx in tunnel_x.iter().take(num_tunnels.max(0) as usize) {
                if (num4 - tx).abs() < 100 {
                    flag = true;
                    break;
                }
            }
            if flag {
                continue;
            }
            // `:14686-14694`: the surface walk + the 53 (sand) veto.
            let mut num5 = layers.surface_low as i32 - 20;
            while !world.tile(num4, num5).is_some_and(|t| t.active()) {
                num5 += 1;
                let wall = world.tile(num4, num5).map_or(0, |t| t.wall);
                if (num5 as f64) >= world.world_surface || wall > 0 {
                    flag = true;
                    break;
                }
                if num5 >= height {
                    flag = true;
                    break;
                }
            }
            if flag {
                continue;
            }
            if world.tile(num4, num5).is_some_and(|t| t.kind == 53) {
                flag = true;
            }
            if flag {
                continue;
            }
            // `:14696-14709`: the 101x101 scan for 203 (crimstone) / 25
            // (ebonstone). The C# breaks only the inner loop; no draws.
            let num6 = 50;
            'scan: for m in (num4 - num6)..=(num4 + num6) {
                for n in (num5 - num6)..=(num5 + num6) {
                    if world
                        .tile(m, n)
                        .is_some_and(|t| t.kind == 203 || t.kind == 25)
                    {
                        flag = true;
                        break 'scan;
                    }
                }
            }
            if flag {
                continue;
            }
            // `:14711-14725`: the ±20 solid-floor walk.
            let num7 = num5;
            let num6 = 20;
            while !solid_tile_lake(world, num4 - num6, num5)
                || !solid_tile_lake(world, num4 + num6, num5)
            {
                num5 += 1;
                if (num5 as f64) > world.world_surface - 50.0 {
                    flag = true;
                }
                if num5 >= height - 1 {
                    // C# would keep walking past the array; bounded here.
                    flag = true;
                    break;
                }
            }
            if flag || num5 - num7 > 10 {
                continue;
            }
            // `:14726-14740`: the 121-wide roof scan at `num5 - 20`.
            let num6 = 60;
            let num9 = num5 - 20;
            for num8 in (num4 - num6)..=(num4 + num6) {
                if world
                    .tile(num8, num9)
                    .is_some_and(|t| t.active() || t.wall > 0)
                {
                    flag = true;
                    break;
                }
            }
            if flag {
                continue;
            }
            // `:14740-14752`: the solid-density gate + desert rect veto.
            let mut num10 = 0i32;
            for num11 in (num4 - num6)..=(num4 + num6) {
                for num12 in num5..=(num5 + num6 * 2) {
                    if solid_tile_lake(world, num11, num12) {
                        num10 += 1;
                    }
                }
            }
            let num13 = (num6 * 2 + 1) * (num6 * 2 + 1);
            let desert_overlap = anchors.underground_desert.is_some_and(|d| {
                let rx = num4 - 8;
                let ry = num5 - 8;
                rx < d.x + d.w && rx + 16 > d.x && ry < d.y + d.h && ry + 16 > d.y
            });
            if (num10 as f64) >= (num13 as f64) * 0.8 && !desert_overlap {
                son_of_lakinater(world, rng, num4, num5, 1.0, layers.surface_low);
                lake_x.push(num4);
                break;
            }
        }
    }
}

/// `WorldGen.SonOfLakinater(i, j, strengthMultiplier)` (`WorldGen.cs:
/// 81124-81308`): the RNG-driven lake blob. Draws in C# order: `Next(3)` (the
/// seed-gated liquid type: shimmer 3 / lava 1), `Next(15, 31) * mult`,
/// `Next(30, 61)`, `Next(5)` (the 1.3x pair), the drunk 1.3x pair,
/// `NextDouble() * 0.002`, `Next(4)` + its `Next(-15, 16)`/`Next(-50, 51)` +
/// second `NextDouble()`, `Next(101) * 0.01`; then per row `Next(11)`
/// shrinking and per-step `Next(-100, 101)` twice on the drift vector.
/// `SquareTileFrame` is skipped (`isGeneratingOrLoadingWorld`); the grass
/// spread rides `growth::spread_grass` (no genRand draws, `WorldGen.cs:
/// 75978-76090`).
fn son_of_lakinater(
    world: &mut World,
    rng: &mut Rng,
    i: i32,
    j: i32,
    strength_multiplier: f64,
    world_surface_low: f64,
) {
    let width = world.width;
    let height = world.height;
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let not_the_bees = world
        .seeds
        .contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let get_good = world
        .seeds
        .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY);
    // `:81142-81155`: the liquid-type roll.
    let mut liquid_kind = LiquidKind::Water;
    if rng.range(0, 3) == 0 {
        if drunk && tenth && remix && !not_the_bees {
            liquid_kind = LiquidKind::Shimmer;
        } else if get_good
            && ((i as f64) < width as f64 * 0.45 || (i as f64) > width as f64 * 0.55)
        {
            liquid_kind = LiquidKind::Lava;
        }
    }
    // `:81156-81170`: the size/strength rolls.
    let mut num = rng.range(15, 31) as f64 * strength_multiplier;
    let mut num2 = rng.range(30, 61) as f64;
    if rng.range(0, 5) == 0 {
        num *= 1.3;
        num2 *= 1.3;
    }
    if drunk {
        num *= 1.3;
        num2 *= 1.3;
    }
    let mut val_x = i as f64;
    let mut val_y = j as f64;
    let mut num3 = rng.next_f64() * 0.002;
    let mut val2_x;
    let mut val2_y;
    if rng.range(0, 4) != 0 {
        val2_x = rng.range(-15, 16) as f64 * 0.01;
    } else {
        val2_x = rng.range(-50, 51) as f64 * 0.01;
        num3 = rng.next_f64() * 0.004 + 0.001;
    }
    val2_y = rng.range(0, 101) as f64 * 0.01;
    let num5 = num2;
    while num > 3.0 && num2 > 0.0 {
        // `:81172-81173`: shrink.
        num -= rng.range(0, 11) as f64 * 0.1;
        num2 -= 1.0;
        // `:81174-81190`: the clamped box.
        let mut num6 = (val_x - num * 4.0) as i32;
        let mut num7 = (val_x + num * 4.0) as i32;
        let mut num8 = (val_y - num * 3.0) as i32;
        let mut num9 = (val_y + num * 2.0) as i32;
        if num6 < 0 {
            num6 = 0;
        }
        if num7 > width {
            num7 = width;
        }
        if num8 < 0 {
            num8 = 0;
        }
        if num9 > height {
            num9 = height;
        }
        let num4 = num;
        for k in num6..num7 {
            for l in num8..num9 {
                // `:81192-81201`: the lerped elliptical distance.
                let mut value = (k as f64 - val_x).abs() * 0.6;
                let mut value2 = (l as f64 - val_y).abs() * 1.4;
                let value3 = (k as f64 - val_x).abs() * 0.3;
                let value4 = (l as f64 - val_y).abs() * 5.0;
                let ratio = num2 / num5;
                value = lerp(value, value3, ratio);
                value2 = lerp(value2, value4, ratio);
                let num10 = (value * value + value2 * value2).sqrt();
                let num11 = j + 5;
                if num10 < num4 * 0.4 {
                    // `:81202-81217`: the water fill (the two rows under the
                    // waterline need the stay-put probe), then the carve.
                    if l >= j {
                        let stay = if l <= j + 1 {
                            will_water_stay_put(world, k, l)
                        } else {
                            true
                        };
                        if stay {
                            if let Some(t) = world.tile_mut(k, l) {
                                t.liquid = 255;
                                t.set_liquid_kind(liquid_kind);
                            }
                        }
                    }
                    if let Some(t) = world.tile_mut(k, l) {
                        t.flags &= !FLAG_ACTIVE;
                    }
                    let kind = world.tile(k, l).map_or(0, |t| t.kind);
                    if kind == 59 || kind == 60 {
                        crate::growth::spread_grass_rng(world, k - 1, l, 59, 60, &mut rng.0);
                        crate::growth::spread_grass_rng(world, k + 1, l, 59, 60, &mut rng.0);
                        crate::growth::spread_grass_rng(world, k, l + 1, 59, 60, &mut rng.0);
                    }
                } else if l > j + 1
                    && num10 < num4
                    && world.tile(k, l).is_some_and(|t| t.liquid == 0)
                {
                    // `:81219-81226`: the walled-cell terrain fill.
                    if (k as f64 - val_x).abs() * 0.8 < num4
                        && world.tile(k, l).is_some_and(|t| !t.active())
                        && wall_positive(world, k, l)
                        && wall_positive(world, k - 1, l)
                        && wall_positive(world, k + 1, l)
                        && wall_positive(world, k, l + 1)
                    {
                        let wall = world.tile(k, l).map_or(0, |t| t.wall);
                        let new_kind = wall_to_terrain_tile(wall);
                        if let Some(t) = world.tile_mut(k, l) {
                            t.kind = new_kind;
                            t.flags |= FLAG_ACTIVE;
                        }
                    }
                } else {
                    // `:81228-81257`: the first-row surface rim carve.
                    let tile = world.tile(k, l);
                    if l >= j
                        || num2 != num5 - 1.0
                        || !((l as f64) > world_surface_low - 20.0)
                        || !tile.is_some_and(|t| t.active())
                        || tile.is_some_and(|t| crate::tiledata::SET_CLOUDS.has(t.kind))
                    {
                        continue;
                    }
                    let value = (k - i).abs() as f64 * 0.7;
                    let value2 = (l - num11).abs() as f64 * 1.35;
                    let num10 = (value * value + value2 * value2).sqrt();
                    let num12 = num4 * 0.4;
                    let mut num13 = (k - i).abs() as f64 / (num7 - i) as f64;
                    num13 = 1.0 - num13;
                    num13 *= 2.3;
                    num13 *= num13;
                    num13 *= num13;
                    if l < num11
                        && value < num12 + (l - num11).abs() as f64 * 0.5 * num13
                    {
                        if let Some(t) = world.tile_mut(k, l) {
                            t.flags &= !FLAG_ACTIVE;
                        }
                        let kind = world.tile(k, l).map_or(0, |t| t.kind);
                        if kind == 59 || kind == 60 {
                            crate::growth::spread_grass_rng(world, k - 1, l, 59, 60, &mut rng.0);
                            crate::growth::spread_grass_rng(world, k + 1, l, 59, 60, &mut rng.0);
                            crate::growth::spread_grass_rng(world, k, l + 1, 59, 60, &mut rng.0);
                        }
                    }
                }
            }
        }
        // `:81259-81271`: the drift advance and clamps.
        val_x += val2_x;
        val_y += val2_y;
        val2_x += rng.range(-100, 101) as f64 * num3;
        val2_y += rng.range(-100, 101) as f64 * 0.01;
        if val2_x > 1.0 {
            val2_x = 1.0;
        }
        if val2_x < -1.0 {
            val2_x = -1.0;
        }
        if val2_y > 1.0 {
            val2_y = 1.0;
        }
        let num14 = 0.5 * (1.0 - num2 / num5);
        if val2_y < num14 {
            val2_y = num14;
        }
    }
}

/// `WorldGen.SolidTile` inside the Waterfalls pass's
/// `Main.tileSolid[191] = false` window (`WorldGen.cs:16716`/`:16767`):
/// living wood (191, `TileID.cs:1011`) reads non-solid for the pass's two
/// sweeps only; the toggle is restored at the pass tail, so the port models
/// it as a local predicate over the shared `solid_tile` (the
/// `dungeon_features.rs::solid_for_trap` precedent for the 379 window).
fn solid_waterfalls(world: &World, x: i32, y: i32) -> bool {
    if world.tile(x, y).is_some_and(|t| t.kind == 191) {
        return false;
    }
    crate::edit::solid_tile(world, x, y)
}

/// `Main.tile[i, j].active()` on an in-bounds scan cell (the C# reads the
/// initialized tile directly; the port's `Option` folds the bounds).
fn scan_active(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `Main.tile[i, j].halfBrick()` on an in-bounds scan cell.
fn scan_half_brick(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.half_brick())
}

/// `Main.tile[i, j].liquid > 0` on an in-bounds scan cell.
fn scan_liquid(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.liquid > 0)
}

/// The `Waterfalls` pass (`WorldGen.cs:16711-16769`): two full-world sweeps
/// that pound the solid cells beside liquid into half bricks so water pours
/// over the edge. Sweep 1 (`:16717-16747`) finds a solid cell with air on
/// both sides, solid below and liquid on either side, draws the
/// `Next(8, 20)` pair for the vertical half-brick veto window, then the
/// conditional `Next(10)` for the obsidian/hellstone brick (75/76) rarity,
/// and pounds. Sweep 2 (`:16748-16766`) pounds the solid cell whose
/// neighbour is a half-brick shore with liquid two cells out (no draws).
/// `PoundTile` is the shared gated port (`edit/hammer.rs`, the
/// `isGeneratingOrLoadingWorld` arm — the temple/mini-biomes `|_, _| false`
/// chest-closure precedent). The `tileSolid[191]` window rides
/// [`solid_waterfalls`]; the skyblock gate lives in the step adapter.
pub(crate) fn pass_waterfalls(world: &mut World, rng: &mut Rng) {
    // Sweep 1 (`:16717-16747`).
    for i in 20..world.width - 20 {
        for j in 20..world.height - 20 {
            // `:16723` — the liquid-edge gate, C# short-circuit order.
            if solid_waterfalls(world, i, j)
                && !scan_active(world, i - 1, j)
                && solid_waterfalls(world, i, j + 1)
                && !scan_active(world, i + 1, j)
                && (scan_liquid(world, i - 1, j) || scan_liquid(world, i + 1, j))
            {
                let mut flag = true;
                // `:16726-16729` — the two draws, then the window bounds.
                let num = j - rng.range(8, 20);
                let num2 = j + rng.range(8, 20);
                // `:16730-16736` — any half brick in the column window vetoes.
                for k in num..=num2 {
                    if scan_active(world, i, k) && scan_half_brick(world, i, k) {
                        flag = false;
                    }
                }
                // `:16737-16740` — the brick rarity draw (75/76 only).
                let kind = world.tile(i, j).map_or(0, |t| t.kind);
                if (kind == 75 || kind == 76) && !rng.chance(10) {
                    flag = false;
                }
                if flag {
                    // `:16743` — `WorldGen.PoundTile(i, j)`.
                    let mut _gen_rng = crate::UnifiedRandom::new(world.seed as i32);
                    crate::edit::pound_tile(world, i, j, true, |_, _| false, &mut _gen_rng);
                }
            }
        }
    }
    // Sweep 2 (`:16748-16766`) — the half-brick shore arms, no RNG.
    for l in 20..world.width - 20 {
        for m in 20..world.height - 20 {
            // `:16754` — the spike (48) / wooden-spike (232) exclusions read
            // the stored type, then the two-solid column gate.
            let kind = world.tile(l, m).map_or(0, |t| t.kind);
            if kind != 48
                && kind != 232
                && solid_waterfalls(world, l, m)
                && solid_waterfalls(world, l, m + 1)
            {
                // `:16756-16759` — the left half-brick shore.
                if !solid_waterfalls(world, l + 1, m)
                    && scan_active(world, l - 1, m)
                    && scan_half_brick(world, l - 1, m)
                    && scan_liquid(world, l - 2, m)
                {
                    let mut _gen_rng = crate::UnifiedRandom::new(world.seed as i32);
                    crate::edit::pound_tile(world, l, m, true, |_, _| false, &mut _gen_rng);
                }
                // `:16760-16763` — the right half-brick shore.
                if !solid_waterfalls(world, l - 1, m)
                    && scan_active(world, l + 1, m)
                    && scan_half_brick(world, l + 1, m)
                    && scan_liquid(world, l + 2, m)
                {
                    let mut _gen_rng = crate::UnifiedRandom::new(world.seed as i32);
                    crate::edit::pound_tile(world, l, m, true, |_, _| false, &mut _gen_rng);
                }
            }
        }
    }
}

// --- the generation settle machinery (W4-d106 R2, re-based onto the f25 core) --
//
// `Settle Liquids` (`WorldGen.cs:16226-16305`, f25's `settle_liquids.rs`) and `Settle
// Liquids Again` (`:21423`, this pass) share ONE body: `QuickWater(3)` drops
// every liquid cell straight down, `WaterCheck` re-wakes the world, then ten
// quick-settle rounds run `Liquid.UpdateLiquid` until the active list drains
// (each round bounded by `numLiquid * 5` updates), `WaterCheck` between rounds,
// and `ClearPendingLiquid` at the tail. KEEP-ONE at the batch-B merge
// (matrix-88 §3.3, research-312 §1.3): the f25 settle core wins — the machinery
// lives in `settle_liquids.rs` (`quick_water`/`shimmer_remove_water`/
// `liquid_interactions_cleanup`, exposed `pub(crate)`), and this pass re-bases
// onto it. d106's duplicate `liquid.rs`/`tileobject.rs` halves dropped.
//
// Scope notes (the `finish_seeds.rs` discipline — seed-gated / unported-helper
// arms are documented stand-ins, not invented):
// - `ShimmerRemoveWater` (`:34823`) keys on `GenVars.shimmerPosition`; the port
//   carries no shimmer until the Shimmer pass lands, so it is `None`-guarded.
// - `NotTheBees` (`:25107`) is the notTheBees seed's whole-world honey
//   conversion — flag-gated, g41's `not_the_bees.rs` host owns the body; this
//   pass invokes it before `QuickWater(3)` (`:21436-21441`).

/// `Settle Liquids Again` (`GenPassNameID.SettleLiquidsPart2AndNotTheBees`,
/// `WorldGen.cs:21423-21486`) — W4-d106 R2, re-based onto the f25 settle core.
/// The second settle pass, after the Micro Biomes family; it re-runs the shared
/// settle body so the liquids the late passes disturbed (the thin ice, the
/// campsites, the mahogany trees) drain to rest. `Skyblock.denyAllGeneration`
/// skips it; the FTW arm sets `tileSolid[56] = true` (obsidian solid for the
/// settle — the port's stock table already holds it solid, a documented no-op).
/// The notTheBees conversion runs inside the body before `QuickWater(3)`.
pub(crate) fn settle_liquids_again(
    world: &mut World,
    gv: &super::pipeline::GenVars,
    opts: &super::GenOptions,
) {
    // `:21425` — `!Skyblock.denyAllGeneration`.
    if opts.flags.contains(crate::seeds::SeedFlags::SKYBLOCK) {
        return;
    }
    // `:21427-21430` — the FTW obsidian-solid window (no-op on the stock table).
    // `:21436-21439` — `NotTheBees()` runs BEFORE `QuickWater(3)`; both ride
    // the pass stream (`WorldGen.genRand`), so the settle sees honey.
    let mut gen_rng = Rng::from_seed(world.seed);
    super::not_the_bees::not_the_bees(world, gv, &mut gen_rng, opts);
    let remix = opts.flags.contains(crate::seeds::SeedFlags::REMIX);
    // The per-pass instance - the C# statics' stand-in (the f25 core).
    let mut sys = LiquidSystem::new(world);
    // `A06-0109` — continue the `Liquid.wetCounter`/`stuckCount`/`stuckAmount`
    // statics from `Settle Liquids` (no `Liquid.ReInit`, `Liquid.cs:83-102`,
    // between the two passes in C#).
    let (wet, stuck_count, stuck_amount) = (
        world.liquid_wet_counter,
        world.liquid_stuck_count,
        world.liquid_stuck_amount,
    );
    sys.set_gen_settle_carry(wet, stuck_count, stuck_amount);
    // `Liquid.worldGenTilesIgnoreWater(ignoreSolids: true)` (`:21440`).
    // The C3-4 dedupe: arm the same union generation context the
    // `Settle Liquids` driver uses (the strict `generatingWorld` flag, the
    // remix band, the Terrain water/lava lines, the shimmer position and the
    // dungeon wall-retype bounds).
    sys.set_gen_settle_context(gv.water_line, gv.lava_line, remix);
    sys.set_gen_shimmer_position(gv.shimmer_position);
    sys.set_gen_dungeon_context(Some(super::settle_liquids::dungeon_context(world, gv)));
    sys.world_gen_tiles_ignore_water(world, true);
    // `Liquid.QuickWater(3)` (`:21441`) - the shared f25 sweep, continuing
    // the pass stream the conversion advanced.
    sys.quick_water(world, &mut gen_rng.0, 3, -1);
    // `WorldGen.LiquidInteractionsCleanup` (`:21441`, inside QuickWater).
    super::settle_liquids::liquid_interactions_cleanup(world);
    // `:21442-21480` - `WaterCheck` + the ten-round quick-settle loop (the
    // union engine owns the budget, `ClearPendingLiquid` and the tail reset).
    // `:21452-21458` - Part2's budget break is a bare `break`: no
    // `extraLiquid` refund (unlike `SettleLiquids`, `:16267-16270`).
    sys.gen_settle_loop_part2(world, &mut gen_rng.0);
    // `A06-0109` — keep the C# statics' final values on the world (they stay
    // until the next `Liquid.ReInit`, `Liquid.cs:83-102`).
    let (wet, stuck_count, stuck_amount) = sys.gen_settle_carry();
    world.liquid_wet_counter = wet;
    world.liquid_stuck_count = stuck_count;
    world.liquid_stuck_amount = stuck_amount;
    // `:21481-21483` — `ClearPendingLiquid`, `quickSettle = false`,
    // `worldGenTilesIgnoreWater(false)`; the tail's `Main.tileSolid[484] =
    // false` (`:21484`) rides the shared loop tail (`World::tile_solid_484`).
    sys.world_gen_tiles_ignore_water(world, false);
}

#[cfg(test)]
mod tests {
    use super::lake_floor_depth;
    use super::{
        pass_lakes, pass_waterfalls, place_liquids, son_of_lakinater, LakesAnchors, Layers, Rng,
        SurfaceMap,
    };
    use crate::tile::{FLAG_ACTIVE, FLAG_HALF_BRICK};
    use crate::tiledata as td;
    use crate::world::World;
    use crate::worldgen::{GenOptions, TILE_DIRT, TILE_GRASS};

    /// W4-d103 pass 20: a stone column with air on both sides, solid below
    /// and water on the left — sweep 1 pounds the edge cell (the two
    /// `Next(8, 20)` draws find no half brick in the window, kind 1 skips
    /// the brick rarity draw).
    fn waterfall_edge_world(kind: u16) -> World {
        let mut world = World::new("wf".into(), 100, 100);
        for y in 40..60 {
            let i = world.index(50, y);
            world.tiles[i].kind = kind;
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
        // Water beside the edge cell (50, 40), air on both sides.
        let __bi = world.index(49, 40);
        world.tiles[__bi].liquid = 255;
        world
    }

    #[test]
    fn waterfalls_sweep1_pounds_the_liquid_edge() {
        let mut world = waterfall_edge_world(1);
        pass_waterfalls(&mut world, &mut Rng(0x5EED));
        assert!(
            world.tile(50, 40).unwrap().half_brick(),
            "the liquid edge is pounded"
        );
        // The cells below keep their full height (no liquid beside them).
        assert!(!world.tile(50, 41).unwrap().half_brick());
    }

    #[test]
    fn waterfalls_sweep1_half_brick_window_vetoes() {
        let mut world = waterfall_edge_world(1);
        // A half brick inside every possible window (j-19..=j+19 for j=40).
        let i = world.index(50, 45);
        world.tiles[i].flags |= FLAG_HALF_BRICK;
        pass_waterfalls(&mut world, &mut Rng(0x5EED));
        assert!(
            !world.tile(50, 40).unwrap().half_brick(),
            "the window veto refuses the pound"
        );
    }

    #[test]
    fn waterfalls_sweep2_pounds_the_half_brick_shore() {
        let mut world = World::new("wf2".into(), 100, 100);
        for y in 40..60 {
            let i = world.index(50, y);
            world.tiles[i].kind = 1;
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
        // The left neighbour is a half-brick shore with liquid two out.
        let shore = world.index(49, 40);
        world.tiles[shore].kind = 1;
        world.tiles[shore].flags |= FLAG_ACTIVE | FLAG_HALF_BRICK;
        let __bi = world.index(48, 40);
        world.tiles[__bi].liquid = 255;
        pass_waterfalls(&mut world, &mut Rng(0x5EED));
        assert!(
            world.tile(50, 40).unwrap().half_brick(),
            "the shore arm pounds the column top"
        );
    }

    #[test]
    fn waterfalls_living_wood_window_draws_nothing() {
        // The `tileSolid[191] = false` window: living wood reads non-solid,
        // so the identical edge fixture pounds nothing and draws nothing.
        let mut world = waterfall_edge_world(191);
        let mut rng = Rng(0x5EED);
        pass_waterfalls(&mut world, &mut rng);
        assert_eq!(rng.0, Rng(0x5EED).0, "no draws on the living-wood column");
        assert!(
            world.tiles.iter().all(|t| !t.half_brick()),
            "the window refuses every pound"
        );
    }

    #[test]
    fn waterfalls_pass_is_deterministic_for_a_seed() {
        let base = waterfall_edge_world(1);
        let mut a = base.clone();
        let mut b = base.clone();
        pass_waterfalls(&mut a, &mut Rng(42));
        pass_waterfalls(&mut b, &mut Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b");
    }

    #[test]
    fn lake_water_stays_at_or_below_the_water_line() {
        // The full-world `generate()` now runs the C# `Lakes` pass ->
        // `SonOfLakinater` (`WorldGen.cs:14624-14766`, `:81124-81308`), whose
        // lake is a drifting ellipse rather than a flat span; the old
        // near-spawn lake pin belongs to the compact `place_liquids` carve,
        // so exercise that carve on the isolated fixture.
        let (mut world, mut map, layers) = lake_carve_fixture();
        let (center, half, level) = (map.lake_center, map.lake_half, map.lake_level);
        let width = world.width;
        place_liquids(
            &mut world,
            &mut Rng(0x5EED),
            &mut map,
            &layers,
            width,
            &[],
            0,
        );
        // The rim must stand above the water line so the lake is not a perched pool.
        let rim_low = [center - half - 1, center + half + 1]
            .iter()
            .map(|&x| map.heights[x as usize])
            .min()
            .unwrap();
        assert!(rim_low <= level, "lake rim is below the water line");

        for dx in -(half + 3)..=(half + 3) {
            let x = center + dx;
            // Nothing above the water line, including the dry banks.
            for y in 0..level {
                assert_eq!(
                    world.tile(x, y).unwrap().liquid,
                    0,
                    "liquid above the lake surface at {x},{y}"
                );
            }
            // Inside the bowl: water only in air over the solid floor.
            for y in level..level + 8 {
                let t = world.tile(x, y).unwrap();
                if t.liquid > 0 {
                    assert!(!t.active(), "liquid inside a solid tile at {x},{y}");
                    assert!(
                        y < map.heights[x as usize],
                        "liquid floats above the ground surface at {x},{y}"
                    );
                }
            }
        }
    }

    /// A flat dirt world at row 100 with a `lake_level = 101` map — the
    /// `place_liquids` lake carve in isolation, before the union pipeline's
    /// later decorative passes (Water Plants' lily pads/cattails, Piles,
    /// Spreading Grass) dress the finished bowl.
    fn lake_carve_fixture() -> (World, SurfaceMap, Layers) {
        let width = 200;
        let height = 400;
        let mut world = World::new("lake".into(), width, height);
        for x in 0..width {
            for y in 100..height {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_DIRT;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let map = SurfaceMap {
            heights: vec![100; width as usize],
            spawn_center: 100,
            desert_enabled: false,
            desert_start: 0,
            desert_end: 0,
            lake_center: 100,
            lake_half: 10,
            lake_level: 101,
            left_beach_end: 10,
            right_beach_start: 190,
            sea_level: 100,
        };
        let layers = Layers {
            avg_surface: 100.0,
            world_surface: 100.0,
            rock_layer: 200.0,
            hell_top: 300,
            surface_low: 100.0,
            surface_high: 100.0,
            rock_low: 200.0,
            rock_high: 200.0,
        };
        (world, map, layers)
    }

    #[test]
    fn lake_keeps_grass_on_the_dry_banks() {
        let (mut world, mut map, layers) = lake_carve_fixture();
        let (center, half, level) = (map.lake_center, map.lake_half, map.lake_level);
        // Grass on the flattened banks just outside the carved span (the
        // terrain step flattens `lake_half + 2` columns; the carve only
        // touches `lake_half`).
        for dx in [-(half + 1), half + 1] {
            let x = center + dx;
            let i = world.index(x, map.heights[x as usize]);
            world.tiles[i].kind = TILE_GRASS;
        }
        let width = world.width;
        place_liquids(&mut world, &mut Rng(0x5EED), &mut map, &layers, width, &[], 0);
        let mut grass_banks = 0;
        for dx in [-(half + 1), half + 1] {
            let x = center + dx;
            let top = map.heights[x as usize];
            let t = *world.tile(x, top).unwrap();
            assert!(t.active(), "bank column x={x} has no ground");
            if t.kind == TILE_GRASS {
                assert!(
                    top <= level,
                    "grass bank at x={x} sits below the water line (top {top}, level {level})"
                );
                assert!(
                    (0..world.height).all(|y| world.tile(x, y).unwrap().liquid == 0),
                    "dry bank at x={x} contains liquid"
                );
                grass_banks += 1;
            }
        }
        assert!(grass_banks >= 1, "no grass bank left in the old lake span");
    }

    /// C-2: a Tunnels anchor within 100 tiles refuses the lake (`WorldGen.cs:
    /// 14676-14683`), so the fixture's flat ground stays uncarved and dry.
    #[test]
    fn c2_a_tunnel_anchor_within_100_tiles_blocks_the_lake() {
        let (mut world, mut map, layers) = lake_carve_fixture();
        let (center, half, level) = (map.lake_center, map.lake_half, map.lake_level);
        let width = world.width;
        place_liquids(
            &mut world,
            &mut Rng(0x5EED),
            &mut map,
            &layers,
            width,
            &[center + 50],
            1,
        );
        for dx in -half..=half {
            let x = center + dx;
            assert_eq!(
                world.tile(x, level).unwrap().liquid,
                0,
                "the blocked lake left water at {x},{level}"
            );
            assert_eq!(
                world.tile(x, level).unwrap().kind,
                TILE_DIRT,
                "the blocked lake carved the bank at {x},{level}"
            );
        }
        // An anchor at exactly 100 tiles does not veto (`< 100`).
        let (mut world, mut map, layers) = lake_carve_fixture();
        place_liquids(
            &mut world,
            &mut Rng(0x5EED),
            &mut map,
            &layers,
            width,
            &[center + 100],
            1,
        );
        assert!(world.tile(center, level).unwrap().liquid > 0);
    }

    #[test]
    fn lake_bowl_floor_is_solid_below_the_surface() {
        let (mut world, mut map, layers) = lake_carve_fixture();
        let (center, half, level) = (map.lake_center, map.lake_half, map.lake_level);
        let width = world.width;
        place_liquids(&mut world, &mut Rng(0x5EED), &mut map, &layers, width, &[], 0);
        let mut deepest = 0;
        for dx in -half..=half {
            let x = center + dx;
            let floor = level + lake_floor_depth(dx, half);
            let t = *world.tile(x, floor).unwrap();
            assert!(
                t.active() && td::TILE_SOLID.has(t.kind),
                "bowl floor is not solid at {x},{floor}"
            );
            assert_eq!(t.kind, TILE_DIRT, "bowl floor is not dirt at {x},{floor}");
            let depth = floor - level;
            assert_eq!(
                depth,
                lake_floor_depth(dx, half),
                "unexpected bowl depth at x={x}"
            );
            assert!(
                depth >= 1,
                "bowl floor is not below the water line at x={x}"
            );
            deepest = deepest.max(depth);
            assert!(
                world.tile(x, floor + 1).unwrap().active(),
                "bowl floor is only one tile thin at x={x}"
            );
            assert!(
                world.tile(x, level).unwrap().liquid > 0,
                "shore is dry at the water line at x={x}"
            );
        }
        assert_eq!(deepest, 6, "bowl should be 6 deep at its centre");
        assert_eq!(lake_floor_depth(0, half), 6);
        assert_eq!(lake_floor_depth(half, half), 1);
        assert_eq!(lake_floor_depth(-half, half), 1);
    }

    /// `WorldGen.cs:14626` — `!Skyblock.denyAllGeneration &&
    /// !SecretSeed.noSurface.Enabled` skips the whole Lakes body: no bowl
    /// carve and no surface-map lowering (the step draws nothing either way).
    #[test]
    fn a02_the_lakes_gate_skips_skyblock_and_no_surface() {
        for case in 0..2 {
            let (mut world, mut map, layers) = lake_carve_fixture();
            if case == 0 {
                world.seeds =
                    crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::SKYBLOCK);
            } else {
                world.micro_seeds = crate::seeds::MicroSeedFlags::from(
                    crate::seeds::MicroSeedFlags::NO_SURFACE,
                );
            }
            let before_tiles = world.tiles.clone();
            let before_heights = map.heights.clone();
            let width = world.width;
            let mut rng = Rng(0x5EED);
            let before_rng = rng.0.clone();
            place_liquids(&mut world, &mut rng, &mut map, &layers, width, &[], 0);
            assert_eq!(world.tiles, before_tiles, "case {case}: the gated pass carved nothing");
            assert_eq!(
                map.heights, before_heights,
                "case {case}: the gated pass left the surface map alone"
            );
            assert_eq!(rng.0, before_rng, "case {case}: the gated pass draws nothing");
        }
    }

    /// A5 C1124: `width == 2 * lakesBeachAvoidance` is legal in C# — the
    /// `Next((int)(num * 3.0), (int)(num * 6.0))` is `Next(0, 0)` which still
    /// consumes one `Sample` (and yields num2 = 0, so no location roll runs).
    #[test]
    fn a5_c1124_lakes_width_680_draws_one_sample() {
        let (mut world, _map, layers) = lake_carve_fixture();
        let before_tiles = world.tiles.clone();
        let mut rng = Rng(0x5EED);
        let mut expected = Rng(0x5EED);
        assert_eq!(expected.range(0, 0), 0, "empty-range Next(0, 0) yields 0");
        pass_lakes(
            &mut world,
            &mut rng,
            &layers,
            680,
            &[],
            0,
            LakesAnchors {
                m_cave_x: &[],
                num_m_caves: 0,
                underground_desert: None,
            },
        );
        assert_eq!(
            rng.0, expected.0,
            "width 680 draws exactly one empty-range Sample"
        );
        assert_eq!(world.tiles, before_tiles, "num2 = 0 leaves the world alone");
    }

    /// c3277: the vanilla `Lakes` pass gate (`WorldGen.cs:14626`) and the
    /// sub-vanilla width guard skip before any draw; `SonOfLakinater`
    /// (`:81124-81308`) is deterministic for the same stream and fills the
    /// cells at/below the lake waterline (never above it).
    #[test]
    fn c3277_vanilla_lakes_gate_and_son_of_lakinater() {
        let (mut world, _map, layers) = lake_carve_fixture();
        for case in 0..2 {
            let mut w = world.clone();
            if case == 0 {
                w.seeds =
                    crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::SKYBLOCK);
            } else {
                w.micro_seeds = crate::seeds::MicroSeedFlags::from(
                    crate::seeds::MicroSeedFlags::NO_SURFACE,
                );
            }
            let width = w.width;
            let mut rng = Rng(0x5EED);
            pass_lakes(
                &mut w,
                &mut rng,
                &layers,
                width,
                &[],
                0,
                LakesAnchors {
                    m_cave_x: &[],
                    num_m_caves: 0,
                    underground_desert: None,
                },
            );
            assert_eq!(
                rng.0,
                Rng(0x5EED).0,
                "case {case}: the gated lakes pass draws nothing"
            );
        }
        // A sub-vanilla width (<= 2 * lakesBeachAvoidance) skips before the
        // `Next(3n, 6n)` roll (the C# `Next(340, width - 340)` would throw).
        let mut rng = Rng(0x5EED);
        pass_lakes(
            &mut world,
            &mut rng,
            &layers,
            512,
            &[],
            0,
            LakesAnchors {
                m_cave_x: &[],
                num_m_caves: 0,
                underground_desert: None,
            },
        );
        assert_eq!(rng.0, Rng(0x5EED).0, "sub-vanilla width draws nothing");

        // `SonOfLakinater` with a strength multiplier of 2.0 guarantees a
        // first radius >= 29, so (100, 72) sits inside the `l > j + 1` water
        // arm (`j = 70`).
        let mut a = World::new("lake".into(), 200, 140);
        let mut b = a.clone();
        let mut ra = Rng(0x5EED);
        let mut rb = Rng(0x5EED);
        son_of_lakinater(&mut a, &mut ra, 100, 70, 2.0, 40.0);
        son_of_lakinater(&mut b, &mut rb, 100, 70, 2.0, 40.0);
        assert_eq!(a.tiles, b.tiles, "deterministic for the same stream");
        assert_eq!(ra.0, rb.0, "same stream position");
        assert_ne!(ra.0, Rng(0x5EED).0, "the blob consumes draws");
        assert_eq!(
            a.tile(100, 72).unwrap().liquid,
            255,
            "the lake fills the cell under the waterline"
        );
        for y in 0..70 {
            for x in 0..200 {
                assert_eq!(
                    a.tile(x, y).unwrap().liquid,
                    0,
                    "liquid above the waterline at {x},{y}"
                );
            }
        }
    }

    // --- W4-d106 R2 witnesses (written NOT run — code-only branch) ----------
    // Re-based onto the f25 settle core (the settle body is
    // `settle_liquids::settle_liquids`; the pass under test is
    // `settle_liquids_again`, which re-runs that body minus the ocean retype).

    use super::settle_liquids_again;
    use crate::tile::{LiquidKind, Tile};
    use crate::worldgen::pipeline::GenVars;

    /// A flat stone-floor world with a water column perched above a gap:
    /// the settle sweep must drop it onto the floor and level it.
    fn perched_world() -> World {
        let mut w = World::new("settle".into(), 120, 120);
        // A stone floor at y=100 across the middle.
        for x in 0..120 {
            let i = w.index(x, 100);
            w.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        }
        // A 255-water cell perched at (60, 40), air below down to the floor.
        let i = w.index(60, 40);
        w.tiles[i].liquid = 255;
        w
    }

    fn settle_gv() -> GenVars {
        let mut gv = GenVars::default();
        // The real pipeline arms `GenVars.shimmerPosition` in the Shimmer pass
        // (`pipeline.rs:3258`, `WorldGen.cs:15241`) before Settle Liquids. A
        // `None` here is the C# `Vector2D.Zero` reset (`:7039`), and the
        // `QuickWater` head `ShimmerRemoveWater` arm (`Liquid.cs:108`, c0581 B2)
        // would then clear the whole fixture (it is a tiny world inside the
        // zeroed 150-radius quarter-disc). Park it outside the world.
        gv.shimmer_position = Some((1000, 1000));
        gv.water_line = 60;
        gv.lava_line = 90;
        gv
    }

    fn classic_opts() -> GenOptions {
        GenOptions::default()
    }

    /// `QuickWater` drops the perched cell onto the floor (the settle walk,
    /// `Liquid.cs:150-289`) — no liquid stays at the perch row.
    #[test]
    fn r2_quick_water_drops_the_perched_cell() {
        let mut w = perched_world();
        w.world_surface = 30.0;
        w.rock_layer = 70.0;
        settle_liquids_again(&mut w, &settle_gv(), &classic_opts());
        assert_eq!(w.tile(60, 40).unwrap().liquid, 0, "the perch drained");
        // The water landed on the floor row above the stone (y=99).
        let floor_water: i32 = (0..120).map(|x| w.tile(x, 99).unwrap().liquid as i32).sum();
        assert!(floor_water > 0, "the water settled onto the floor ({floor_water})");
    }

    /// The settle body is deterministic (a == b on the same tile state) and
    /// conserves the total liquid amount (no cell created or destroyed).
    #[test]
    fn r2_the_settle_is_deterministic_and_conserves_liquid() {
        let total = |w: &World| -> i64 {
            w.tiles.iter().map(|t| t.liquid as i64).sum()
        };
        let mut a = perched_world();
        let mut b = perched_world();
        a.world_surface = 30.0; a.rock_layer = 70.0;
        b.world_surface = 30.0; b.rock_layer = 70.0;
        let before = total(&a);
        settle_liquids_again(&mut a, &settle_gv(), &classic_opts());
        settle_liquids_again(&mut b, &settle_gv(), &classic_opts());
        assert_eq!(a.tiles, b.tiles, "a == b");
        assert_eq!(total(&a), before, "the settle conserves liquid");
    }

    /// The pass's skyblock gate (`WorldGen.cs:21425`) skips it tile-for-tile.
    #[test]
    fn r2_skyblock_skips_the_pass() {
        let mut w = perched_world();
        let before = w.tiles.clone();
        let opts = GenOptions {
            flags: crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::SKYBLOCK),
            ..Default::default()
        };
        settle_liquids_again(&mut w, &settle_gv(), &opts);
        assert_eq!(w.tiles, before, "skyblock skips the settle");
    }

    /// A falling liquid cell that drops at least one row (`flag4`) and lands
    /// below `GenVars.waterLine` is retyped to lava (`b = 1`) in non-remix
    /// worlds (`Liquid.cs:178-187`); a cell that stays above keeps its type.
    #[test]
    fn r2_the_settle_retypes_by_depth() {
        let mut w = World::new("settle".into(), 120, 120);
        for x in 0..120 {
            let i = w.index(x, 110);
            w.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        }
        // Water perched high (y=20) falls past waterLine=60 → becomes lava.
        let i = w.index(60, 20);
        w.tiles[i].liquid = 255;
        w.world_surface = 30.0;
        w.rock_layer = 70.0;
        settle_liquids_again(&mut w, &settle_gv(), &classic_opts());
        let landed = (0..120)
            .map(|x| w.tile(x, 109).unwrap())
            .find(|t| t.liquid > 0)
            .expect("the cell landed on the floor row");
        assert_eq!(landed.liquid_kind(), LiquidKind::Lava, "below waterLine -> lava");
    }

    /// `A06-0109` — `Liquid.wetCounter`/`stuckCount`/`stuckAmount`
    /// (`Liquid.cs:21-37`) are C# statics zeroed only by `Liquid.ReInit`
    /// (`:83-102`, once at `WorldGen.cs:11253`), so `Settle Liquids` and
    /// `Settle Liquids Again` share them. A dry world runs no `UpdateLiquid`
    /// in either pass, so the carried statics must survive both drivers.
    #[test]
    fn a06_0109_settle_carries_wet_counter_and_stuck_statistics() {
        let mut w = perched_world();
        w.world_surface = 30.0;
        w.rock_layer = 70.0;
        // Remove the perched water: neither pass advances the counters.
        let k6040 = w.index(60, 40);
        w.tiles[k6040].liquid = 0;
        w.liquid_wet_counter = 7;
        w.liquid_stuck_count = 5;
        w.liquid_stuck_amount = 9;
        crate::worldgen::settle_liquids::settle_liquids(&mut w, &settle_gv(), false);
        assert_eq!(w.liquid_wet_counter, 7, "Settle Liquids keeps wetCounter");
        assert_eq!(w.liquid_stuck_count, 5, "Settle Liquids keeps stuckCount");
        assert_eq!(w.liquid_stuck_amount, 9, "Settle Liquids keeps stuckAmount");
        settle_liquids_again(&mut w, &settle_gv(), &classic_opts());
        assert_eq!(w.liquid_wet_counter, 7, "Settle Liquids Again keeps wetCounter");
        assert_eq!(w.liquid_stuck_count, 5, "Settle Liquids Again keeps stuckCount");
        assert_eq!(w.liquid_stuck_amount, 9, "Settle Liquids Again keeps stuckAmount");
    }
}
