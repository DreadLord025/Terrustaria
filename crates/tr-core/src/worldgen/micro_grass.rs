//! M5-SEED-2: the `SecretSeed` bodies the C# runs from the **Grass pass**
//! slot (`WorldGen.cs:12465`): `DoDigExtraHoles` (`:12469-12472`, flag-gated),
//! `DoRoundLandMasses` (`:12473-12476`, flag-gated) and the unconditional
//! `0.002·W·H` grass scatter (`:12477-12503`).
//!
//! Seam: `pipeline.rs`'s `step_micro_grass` at the vanilla Grass slot,
//! before `jungle` (`:12508`). A classic world draws the scatter (as the C#
//! does); only the two micro-seed bodies are flag-gated.

use super::pipeline::Streams;
use super::noise::Rng;
use super::tile_runner::{tile_runner, TileRunnerOpts};
use crate::seeds::MicroSeedFlags;
use crate::world::World;
use super::GenOptions;

/// `SecretSeed.DoDigExtraHoles` (`WorldGen.cs:2840-2855`): `maxTilesX * 0.1`
/// air `TileRunner` calls scattered over the whole world, each carving an
/// ellipsoidal tunnel through whatever it meets.
///
/// ```text
/// int num = (int)(maxTilesX * 0.1);
/// for (i = 0; i < num; i++) {
///     int i2 = genRand.Next(50, maxTilesX - 50);
///     int j  = genRand.Next(50, maxTilesY - 50);
///     int num2 = genRand.Next(5, 16);
///     if (genRand.Next(3) == 0) num2 += genRand.Next(15);
///     WorldGen.TileRunner(i2, j, num2, genRand.Next(30, 201), -1, addTile: false,
///         (float)genRand.Next(-15, 16) * 0.1f, (float)genRand.Next(10, 26) * 0.1f,
///         noYChange: true);
/// }
/// ```
///
/// Draw order (the named arguments evaluate in source order, after the
/// positional ones): `i2`, `j`, `num2`, the 1-in-3 `Next(3)` (+ its
/// `Next(15)` when it fires), then `steps` `Next(30, 201)`, `speedX`
/// `Next(-15, 16)` and `speedY` `Next(10, 26)`. The port's
/// [`tile_runner`] takes `strength: f64` / `steps: i32`, which is the C#'s
/// `(double)num2` / `Next(30, 201)` pair, and `kind: -1` is the air carve.
///
/// The stream is the pass's own (`pass_rng` — the port's model of vanilla's
/// per-pass re-seed), so the call shifts no other pass's draws.
pub(crate) fn run(world: &mut World, streams: &mut Streams, opts: &GenOptions) {
    // Test / standalone entry (no `GenVars` in scope). The C# reads
    // `GenVars.worldSurfaceLow/High` for the scatter band (`:12482, :12493`);
    // here the band is derived from the world itself (each column's first
    // active tile, the per-column terrain surface at this pass slot — see
    // `surface_band`), NOT the published `world_surface`/`rock_layer` pair.
    // The `ROUND_LANDMASSES` body needs the `GenVars` ledger and is refused
    // by `run_core`'s `debug_assert!` on this entry.
    run_core(world, streams, opts, None);
}

/// The pipeline entry: the Grass pass body with the real `GenVars` layer
/// anchors and the `landmassData` ledger.
pub(crate) fn run_with_genvars(
    world: &mut World,
    streams: &mut Streams,
    opts: &GenOptions,
    gv: &mut super::pipeline::GenVars,
) {
    run_core(world, streams, opts, Some(gv));
}

fn run_core(
    world: &mut World,
    streams: &mut Streams,
    opts: &GenOptions,
    mut gv: Option<&mut super::pipeline::GenVars>,
) {
    let mut rng = streams.pass_rng();
    // `WorldGen.cs:12469`: `if (SecretSeed.digExtraHoles.Enabled)`.
    if opts.micro_flags.contains(MicroSeedFlags::DIG_EXTRA_HOLES) {
        dig_extra_holes(world, &mut rng);
    }
    // `WorldGen.cs:12473-12476`: `if (SecretSeed.roundLandmasses.Enabled)`
    // `SecretSeed.DoRoundLandMasses()`. The C# gates on the flag alone, so
    // the body must run whenever it is set — it reads `GenVars`
    // (`:2857-2960`) and cannot run without the pipeline ledger, hence the
    // assert instead of a silent skip.
    if opts.micro_flags.contains(MicroSeedFlags::ROUND_LANDMASSES) {
        debug_assert!(
            gv.is_some(),
            "ROUND_LANDMASSES needs GenVars: call run_with_genvars, not run"
        );
        if let Some(g) = gv.as_deref_mut() {
            do_round_land_masses(world, &mut rng, g);
        }
    }
    // `WorldGen.cs:12477-12503`: the unconditional `0.002·W·H` grass scatter.
    // `num3 = genRand.Next((int)worldSurfaceLow, (int)worldSurfaceHigh)` —
    // the pipeline carries the real `GenVars` min/max, the standalone entry
    // derives the same band from the world (see [`surface_band`]).
    let (surface_low, surface_high) = match gv.as_deref() {
        Some(g) => {
            let l = g.layers();
            (l.surface_low as i32, l.surface_high as i32)
        }
        None => surface_band(world),
    };
    grass_scatter(world, &mut rng, surface_low, surface_high);
}

/// The standalone substitute for `GenVars.worldSurfaceLow/High`
/// (`TerrainPass.cs:236-237`): the min/max of each column's first active tile —
/// at the Grass slot that is the per-column terrain surface the C# quartet
/// records. A fully-solid or top-of-world column set collapses the band (and
/// `Next(5, low)` would be invalid), so keep the published
/// `Main.worldSurface`/`Main.rockLayer` anchors then.
fn surface_band(world: &World) -> (i32, i32) {
    let mut low = i32::MAX;
    let mut high = i32::MIN;
    for x in 0..world.width {
        let mut y = 0;
        while y < world.height && !world.tile(x, y).is_some_and(|t| t.active()) {
            y += 1;
        }
        if y < world.height {
            low = low.min(y);
            high = high.max(y);
        }
    }
    if low >= high || low <= 5 {
        (world.world_surface as i32, world.rock_layer as i32)
    } else {
        (low, high)
    }
}

/// `SecretSeed.DoDigExtraHoles` (`WorldGen.cs:2840-2855`) — see the module
/// doc for the draw order.
fn dig_extra_holes(world: &mut World, rng: &mut Rng) {
    // `TileRunnerOpts::for_world` copies the world's classic seed flags
    // (vanilla's drunk/remix/for-the-worthy runner modifiers fire on EVERY
    // `TileRunner` call, `WorldGen.cs:77902-77912`, TileRunner at `:77820`),
    // which needs the
    // immutable borrow to end before the `&mut World` walk below.
    let runner_opts = TileRunnerOpts::for_world(world);
    let world_surface = world.world_surface;
    let count = (world.width as f64 * 0.1) as i32;
    for _ in 0..count {
        let i = rng.range(50, world.width - 50);
        let j = rng.range(50, world.height - 50);
        let mut strength = rng.range(5, 16);
        if rng.range(0, 3) == 0 {
            strength += rng.range(0, 15);
        }
        let steps = rng.range(30, 201);
        let speed_x = (rng.range(-15, 16) as f32 * 0.1f32) as f64;
        let speed_y = (rng.range(10, 26) as f32 * 0.1f32) as f64;
        tile_runner(
            world,
            rng,
            i,
            j,
            strength as f64,
            steps,
            -1,
            world_surface,
            &TileRunnerOpts {
                add_tile: false,
                speed_x,
                speed_y,
                no_y_change: true,
                ..runner_opts
            },
        );
    }
}

/// Marks one cell `fullbrightBlock` (`:2869-2871`).
fn set_fullbright(world: &mut World, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        t.flags |= crate::tile::FLAG_FULLBRIGHT;
    }
}

/// `SecretSeed.DoRoundLandMasses` (`WorldGen.cs:2861-2953`): the three big
/// round masses + the `W·10` small ones, each painted `fullbrightBlock`, the
/// non-masked interior cleared, then the mask cleared world-wide.
fn do_round_land_masses(
    world: &mut World,
    rng: &mut Rng,
    gv: &mut super::pipeline::GenVars,
) {
    const FLAG_FULLBRIGHT: u8 = crate::tile::FLAG_FULLBRIGHT;
    let (width, height) = (world.width, world.height);
    let count = width * 10;
    let edge = 25;
    gv.landmass_data.clear();
    for i in 0..3 {
        let mut radius = rng.range(235, 266);
        // `WorldGen.cs:2869`: the unconditional `vector` draw. `case 0` keeps
        // it; `case 1`/`case 2` overwrite it and the draw is discarded.
        let (mut cx, mut cy) = (
            115 + rng.range(0, 20),
            world.world_surface as i32 - 100 + rng.range(-20, 21),
        );
        match i {
            0 => {}
            1 => {
                cx = width - 115 - rng.range(0, 20);
                cy = world.world_surface as i32 - 100 + rng.range(-20, 21);
            }
            _ => {
                cx = width / 2 + rng.range(-50, 51);
                cy = world.world_surface as i32 - rng.range(0, 101);
                radius = rng.range(100, 201);
            }
        }
        gv.landmass_data.push(super::skyblock::LandmassData {
            data_type: super::skyblock::LandmassDataType::RoundLandmass, // `:2878`.
            position: (cx as f32, cy as f32),
            radius_or_half_size: radius,
            style: 0,
            extra_data: 0,
        });
        let mut j = cx - radius;
        while (j as f64) <= cx as f64 + radius as f64 {
            let mut k = cy - radius;
            while (k as f64) <= cy as f64 + radius as f64 {
                if world.tile(j, k).is_some()
                    && (((j - cx) as f64).powi(2) + ((k - cy) as f64).powi(2)).sqrt()
                        < radius as f64
                {
                    set_fullbright(world, j, k);
                }
                k += 1;
            }
            j += 1;
        }
    }
    for l in 0..count {
        let vx = rng.range(50, width - 50);
        let vy = rng.range(50, height - 50);
        let mut num4 = 10;
        let mut num5 = rng.range(30, 170);
        if l > count / 2 {
            num5 /= 2;
            num4 /= 2;
        }
        let mut flag = false;
        let span = num5 + num4;
        let mut m = vx - span;
        while (m as f64) <= vx as f64 + span as f64 {
            let mut n = vy - span;
            while (n as f64) <= vy as f64 + span as f64 {
                if world.tile(m, n).is_some()
                    && (((m - vx) as f64).powi(2) + ((n - vy) as f64).powi(2)).sqrt()
                        < span as f64
                    && world.tile(m, n).is_some_and(|t| t.fullbright_block())
                {
                    flag = true;
                    break;
                }
                n += 1;
            }
            if flag {
                break;
            }
            m += 1;
        }
        if flag {
            continue;
        }
        gv.landmass_data.push(super::skyblock::LandmassData {
            data_type: super::skyblock::LandmassDataType::RoundLandmass, // `:2926`.
            position: (vx as f32, vy as f32),
            radius_or_half_size: num5,
            style: 0,
            extra_data: 0,
        });
        let mut num6 = vx - num5;
        while (num6 as f64) <= vx as f64 + num5 as f64 {
            let mut num7 = vy - num5;
            while (num7 as f64) <= vy as f64 + num5 as f64 {
                if world.tile(num6, num7).is_some()
                    && (((num6 - vx) as f64).powi(2) + ((num7 - vy) as f64).powi(2)).sqrt()
                        < num5 as f64
                {
                    set_fullbright(world, num6, num7);
                }
                num7 += 1;
            }
            num6 += 1;
        }
    }
    for x in edge..width - edge {
        for y in edge..height - 100 {
            if !world.tile(x, y).is_some_and(|t| t.fullbright_block()) {
                if let Some(t) = world.tile_mut(x, y) {
                    t.flags &= !crate::tile::FLAG_ACTIVE;
                    t.wall = 0;
                }
            }
        }
    }
    for x in 0..width {
        for y in 0..height {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags &= !FLAG_FULLBRIGHT;
            }
        }
    }
}

/// `WorldGen.cs:12435-12461`: the `0.002·W·H` two-anchor grass scatter.
fn grass_scatter(world: &mut World, rng: &mut Rng, surface_low: i32, surface_high: i32) {
    const TILE_DIRT: u16 = 0;
    const TILE_GRASS: u16 = 2;
    let (width, height) = (world.width, world.height);
    let num = (width * height) as f64 * 0.002;
    let mut i = 0i32;
    while (i as f64) < num {
        i += 1;
        let x = rng.range(1, width - 1);
        let mut y = rng.range(surface_low, surface_high);
        if y >= height {
            y = height - 2;
        }
        try_grass(world, x, y, TILE_DIRT, TILE_GRASS);
        let x = rng.range(1, width - 1);
        let mut y = rng.range(5, surface_low);
        if y >= height {
            y = height - 2;
        }
        try_grass(world, x, y, TILE_DIRT, TILE_GRASS);
    }
}

fn try_grass(world: &mut World, x: i32, y: i32, dirt: u16, grass: u16) {
    let dirt_at = |dx: i32, dy: i32| {
        world
            .tile(x + dx, y + dy)
            .is_some_and(|t| t.active() && t.kind == dirt)
    };
    if dirt_at(-1, 0) && dirt_at(1, 0) && dirt_at(0, -1) && dirt_at(0, 1) {
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = grass;
            t.flags |= crate::tile::FLAG_ACTIVE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seeds::MicroSeedFlags;
    use crate::worldgen::{generate, GenOptions};

    /// The active-tile census of a generated world, used to tell a carved
    /// world from an untouched one.
    fn active_tiles(world: &World) -> usize {
        world.tiles.iter().filter(|t| t.active()).count()
    }

    /// `DoDigExtraHoles` carves only under the flag: with it off the Grass
    /// pass only scatters grass (the active-tile count is unchanged) and the
    /// flagged call removes tiles.
    #[test]
    fn dig_extra_holes_carves_only_under_the_flag() {
        let base = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        };
        let classic = generate(&base);
        let flagged = generate(&GenOptions {
            micro_flags: MicroSeedFlags::from(MicroSeedFlags::DIG_EXTRA_HOLES),
            ..base.clone()
        });
        // The scatter never changes the active-tile census, so the classic
        // world has the same active count as the same seed with the flag
        // off, while the flagged world has strictly fewer active tiles.
        assert_eq!(
            active_tiles(&classic),
            active_tiles(&generate(&GenOptions {
                micro_flags: MicroSeedFlags::none(),
                ..base.clone()
            }))
        );
        assert!(
            active_tiles(&flagged) < active_tiles(&classic),
            "the flagged world must carve: classic {} flagged {}",
            active_tiles(&classic),
            active_tiles(&flagged)
        );
    }

    /// A solid dirt test world (kind 0 — the tile the scatter's four
    /// neighbours must be) with the real `World::new` surface anchors.
    fn dirt_world(width: i32, height: i32) -> World {
        let mut world = World::new("grass".into(), width, height);
        for x in 0..width {
            for y in 0..height {
                let i = world.index(x, y);
                let mut tile = crate::tile::Tile::default();
                tile.kind = 0;
                tile.flags |= crate::tile::FLAG_ACTIVE;
                world.tiles[i] = tile;
            }
        }
        world
    }

    /// The classic Grass pass is **not** silent: the C# `0.002·W·H` scatter
    /// (`WorldGen.cs:12477-12503`) runs unconditionally, so `run` must turn
    /// dirt into grass at ~`0.002·W·H` call sites, inside the two scatter
    /// bands only (`[surfaceLow, surfaceHigh)` and `[5, surfaceLow)`). Only
    /// the two micro-seed bodies (`DIG_EXTRA_HOLES`, `ROUND_LANDMASSES`) are
    /// flag-gated.
    #[test]
    fn a_classic_call_scatters_grass_over_the_surface_bands() {
        let seed = 7u64;
        let opts = GenOptions {
            width: 512,
            height: 512,
            seed,
            ..Default::default()
        };
        // `World::new`: `world_surface = height * 0.25`, `rock_layer = height * 0.45`.
        let surface_low = 128i32;
        let surface_high = 230i32;
        let mut world = dirt_world(512, 512);
        let mut streams = super::super::pipeline::Streams::new(seed);
        run(&mut world, &mut streams, &opts);

        let grass: Vec<(i32, i32)> = (0..512)
            .flat_map(|x| (0..512).map(move |y| (x, y)))
            .filter(|&(x, y)| {
                world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && t.kind == 2)
            })
            .collect();
        let calls = (512 * 512) as f64 * 0.002; // 524.288 → 525 loop bodies
        assert!(!grass.is_empty(), "the classic scatter must grow grass");
        assert!(
            grass.len() as f64 <= 2.0 * calls.ceil(),
            "at most two conversions per scatter call: {} > {}",
            grass.len(),
            2.0 * calls.ceil()
        );
        for &(x, y) in &grass {
            assert!(
                (1..511).contains(&x),
                "scatter x {x} outside the open edge [1, width-1)"
            );
            assert!(
                (surface_low..surface_high).contains(&y) || (5..surface_low).contains(&y),
                "scatter y {y} outside [5, surface_low) ∪ [surface_low, surface_high)"
            );
        }
    }
}
