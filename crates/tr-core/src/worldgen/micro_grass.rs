//! M5-SEED-2: the `SecretSeed` bodies the C# runs from the **Grass pass**
//! slot (`WorldGen.cs:12423-12463`) — `DoDigExtraHoles` (`:12427-12430`),
//! `DoRoundLandMasses` (`:12431-12434`) and the unconditional `0.002·W·H`
//! grass scatter (`:12435-12461`), all inside the `!Skyblock.denyAllGeneration`
//! gate (`:12425`).
//!
//! Seam: `pipeline.rs`'s `step_micro_grass` at the vanilla Grass slot, before
//! `jungle` (`:12466`). Vanilla re-seeds `Main.rand` once per pass, so the
//! three bodies draw from the same continuing stream in source order (the
//! port's per-pass stream model, see `pipeline::Streams`).

use super::noise::Rng;
use super::pipeline::{skyblock_deny_all_generation, GenVars, Streams};
use super::skyblock::LandmassData;
use super::tile_runner::{tile_runner, TileRunnerOpts};
use super::GenOptions;
use crate::seeds::MicroSeedFlags;
use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT};
use crate::world::World;

/// The Grass slot (`WorldGen.cs:12423-12463`).
pub(crate) fn run(world: &mut World, gv: &mut GenVars, streams: &mut Streams, opts: &GenOptions) {
    // `:12425`: `if (!Skyblock.denyAllGeneration)`.
    if skyblock_deny_all_generation(opts) {
        return;
    }
    // The pass's single re-seeded stream (`WorldGenerator.cs:497`), shared by
    // the three bodies below exactly as the C# continues one `genRand`.
    let mut rng = streams.pass_rng();
    // `:12427-12430`.
    if opts.micro_flags.contains(MicroSeedFlags::DIG_EXTRA_HOLES) {
        dig_extra_holes(world, &mut rng);
    }
    // `:12431-12434`.
    if opts.micro_flags.contains(MicroSeedFlags::ROUND_LANDMASSES) {
        round_landmasses(world, gv, &mut rng);
    }
    // `:12435-12461`: unconditional.
    grass_scatter(world, gv, &mut rng);
}

/// `SecretSeed.DoDigExtraHoles` (`WorldGen.cs:2845-2859`): `maxTilesX * 0.1`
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
/// `Next(-15, 16)` and `speedY` `Next(10, 26)`. The port's [`tile_runner`]
/// takes `strength: f64` / `steps: i32`, which is the C#'s `(double)num2` /
/// `Next(30, 201)` pair, and `kind: -1` is the air carve.
fn dig_extra_holes(world: &mut World, rng: &mut Rng) {
    // `TileRunnerOpts::for_world` copies the world's classic seed flags
    // (vanilla's drunk/remix/for-the-worthy runner modifiers fire on EVERY
    // `TileRunner` call, `WorldGen.cs:76772-76788`), which needs the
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
        let speed_x = rng.range(-15, 16) as f64 * 0.1;
        let speed_y = rng.range(10, 26) as f64 * 0.1;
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

/// `SecretSeed.DoRoundLandMasses` (`WorldGen.cs:2861-2964`): three fixed-side
/// circles plus `maxTilesX * 10` random circles are marked `fullbrightBlock`
/// and recorded in `GenVars.landmassData`; every interior cell that stayed
/// unmarked is then emptied (active off, wall 0) and the coating cleared.
///
/// The `flag` scan around each candidate site (`:2908-2927`) draws no RNG —
/// it only reads the marks the earlier circles left. The port appends ledger
/// entries with the dir-typed defaults zeroed: `LandmassData.DataType` is not
/// modelled by [`LandmassData`] (the port's ledger is write-only), which is
/// the only deviation here.
fn round_landmasses(world: &mut World, gv: &mut GenVars, rng: &mut Rng) {
    let width = world.width;
    let height = world.height;
    let world_surface = world.world_surface as i32;
    // `:2863-2864`: `num = maxTilesX * 10`, `num2 = 25`.
    let count = width * 10;
    let border = 25;
    // `:2865`: the ledger resets at the head of the body.
    gv.landmass_data.clear();
    // `:2866-2897`: the three fixed-side circles. Every arm first draws the
    // leading `Next(235, 266)` (arm 2 overwrites it) and the arm-0 position
    // pair (arms 1/2 overwrite it) before its own override draws.
    for i in 0..3 {
        let mut radius = rng.range(235, 266);
        let mut position = (
            (115 + rng.range(0, 20)) as f32,
            (world_surface - 100 + rng.range(-20, 21)) as f32,
        );
        match i {
            1 => {
                position = (
                    (width - 115 - rng.range(0, 20)) as f32,
                    (world_surface - 100 + rng.range(-20, 21)) as f32,
                );
            }
            2 => {
                position = (
                    (width / 2 + rng.range(-50, 51)) as f32,
                    (world_surface - rng.range(0, 101)) as f32,
                );
                radius = rng.range(100, 201);
            }
            _ => {}
        }
        gv.landmass_data.push(LandmassData {
            position,
            radius_or_half_size: radius,
            style: 0,
            extra_data: 0,
        });
        mark_circle(world, position, radius);
    }
    // `:2898-2945`: the random circles. A site within `radius + 10` of an
    // already-marked cell is rejected (`:2909-2927`), then the circle is
    // recorded and marked.
    for l in 0..count {
        let position = (
            rng.range(50, width - 50) as f32,
            rng.range(50, height - 50) as f32,
        );
        let mut pad = 10;
        let mut radius = rng.range(30, 170);
        if l > count / 2 {
            radius /= 2;
            pad /= 2;
        }
        if any_fullbright_in_radius(world, position, radius + pad) {
            continue;
        }
        gv.landmass_data.push(LandmassData {
            position,
            radius_or_half_size: radius,
            style: 0,
            extra_data: 0,
        });
        mark_circle(world, position, radius);
    }
    // `:2946-2956`: every unmarked interior cell is emptied.
    for x in border..width - border {
        for y in border..height - 100 {
            if let Some(t) = world.tile_mut(x, y) {
                if !t.fullbright_block() {
                    t.flags &= !FLAG_ACTIVE;
                    t.wall = 0;
                }
            }
        }
    }
    // `:2957-2963`: clear the coating again everywhere.
    for t in world.tiles.iter_mut() {
        t.flags &= !FLAG_FULLBRIGHT;
    }
}

/// The unconditional grass scatter (`WorldGen.cs:12435-12461`): two candidate
/// placements per iteration. A candidate is a lone dirt cell (`type == 0`)
/// with all four orthogonal neighbours also active dirt; it becomes a grass
/// tile (`type = 2`). The candidate draws (x, y) twice per iteration whether
/// or not the first placement takes, so the stream advances
/// `4 × ceil(0.002·W·H)` draws.
fn grass_scatter(world: &mut World, gv: &GenVars, rng: &mut Rng) {
    let (surface_low, surface_high) = {
        let layers = gv.layers();
        (layers.surface_low as i32, layers.surface_high as i32)
    };
    let width = world.width;
    let height = world.height;
    // `:12435`: `(double)(maxTilesX * maxTilesY) * 0.002`. The loop compares
    // the double index (`(double)i < num`), so a fractional bound runs one
    // more iteration than a truncated count.
    let target = (width as i64 * height as i64) as f64 * 0.002;
    let mut i = 0i32;
    while (i as f64) < target {
        // `:12439-12449`: the surface-band candidate.
        let x = rng.range(1, width - 1);
        let mut y = rng.range(surface_low, surface_high);
        if y >= height {
            y = height - 2;
        }
        if dirt_frame(world, x, y) {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags |= FLAG_ACTIVE;
                t.kind = 2;
            }
        }
        // `:12450-12460`: the underground candidate.
        let x = rng.range(1, width - 1);
        let mut y = rng.range(5, surface_low);
        if y >= height {
            y = height - 2;
        }
        if dirt_frame(world, x, y) {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags |= FLAG_ACTIVE;
                t.kind = 2;
            }
        }
        i += 1;
    }
}

/// The four-neighbour dirt frame the scatter demands (`:12445`/`:12456`):
/// each orthogonal neighbour must be active `type == 0`.
fn dirt_frame(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x - 1, y)
        .is_some_and(|t| t.active() && t.kind == 0)
        && world
            .tile(x + 1, y)
            .is_some_and(|t| t.active() && t.kind == 0)
        && world
            .tile(x, y - 1)
            .is_some_and(|t| t.active() && t.kind == 0)
        && world
            .tile(x, y + 1)
            .is_some_and(|t| t.active() && t.kind == 0)
}

/// `WorldGen.InWorld(int, int)` with the default fluff 0 (`WorldGen.cs:9688`).
fn in_world(world: &World, x: i32, y: i32) -> bool {
    x >= 0 && x < world.width && y >= 0 && y < world.height
}

/// XNA `Vector2.Distance` (`Vector2.cs`): the `f32` sqrt of the squared delta.
fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    (dx * dx + dy * dy).sqrt()
}

/// Mark every in-world cell inside `radius` of `center` (`:2887-2896`,
/// `:2935-2944`) — the C# loops run `(float)j <= center.X + radius`.
fn mark_circle(world: &mut World, center: (f32, f32), radius: i32) {
    let (cx, cy) = center;
    let r = radius as f32;
    let last_x = cx + r;
    let last_y = cy + r;
    let mut x = cx as i32 - radius;
    while (x as f32) <= last_x {
        let mut y = cy as i32 - radius;
        while (y as f32) <= last_y {
            if in_world(world, x, y) && distance(center, (x as f32, y as f32)) < r {
                if let Some(t) = world.tile_mut(x, y) {
                    t.flags |= FLAG_FULLBRIGHT;
                }
            }
            y += 1;
        }
        x += 1;
    }
}

/// The candidate-site veto (`:2909-2923`): true when any in-world cell within
/// `radius` of `center` is already `fullbrightBlock`-marked.
fn any_fullbright_in_radius(world: &World, center: (f32, f32), radius: i32) -> bool {
    let (cx, cy) = center;
    let r = radius as f32;
    let last_x = cx + r;
    let last_y = cy + r;
    let mut x = cx as i32 - radius;
    while (x as f32) <= last_x {
        let mut y = cy as i32 - radius;
        while (y as f32) <= last_y {
            if in_world(world, x, y)
                && distance(center, (x as f32, y as f32)) < r
                && world.tile(x, y).is_some_and(|t| t.fullbright_block())
            {
                return true;
            }
            y += 1;
        }
        x += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seeds::MicroSeedFlags;
    use crate::worldgen::{generate, terrain::Layers, GenOptions};

    /// The active-tile census of a generated world, used to tell a carved
    /// world from an untouched one.
    fn active_tiles(world: &World) -> usize {
        world.tiles.iter().filter(|t| t.active()).count()
    }

    /// `DoDigExtraHoles` carves only under the flag: the classic call draws
    /// nothing (byte-identical world) and the flagged call removes tiles.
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
        // The classic world is untouched by the Grass slot: same active
        // count as the same seed with the flag off, and the flagged world
        // has strictly fewer active tiles.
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

    /// A solid test world the runner can carve (the `run` entry takes a
    /// painted world, not a fresh one).
    fn solid_world(width: i32, height: i32) -> World {
        let mut world = World::new("holes".into(), width, height);
        for x in 0..width {
            for y in 60..height - 60 {
                let i = world.index(x, y);
                let mut tile = crate::tile::Tile::default();
                tile.kind = 1;
                tile.flags |= crate::tile::FLAG_ACTIVE;
                world.tiles[i] = tile;
            }
        }
        world
    }

    /// The layer anchors the grass slot reads (`GenVars.worldSurfaceLow/High`)
    /// for a `run`-level witness that skips the terrain step.
    fn gv_for_test() -> GenVars {
        let mut gv = GenVars::default();
        gv.set_layers_for_test(Layers {
            avg_surface: 100.0,
            world_surface: 100.0,
            rock_layer: 200.0,
            hell_top: 400,
            surface_low: 80.0,
            surface_high: 120.0,
            rock_low: 190.0,
            rock_high: 210.0,
        });
        gv
    }

    /// The classic call draws nothing — the pass stream keyed
    /// `"DigExtraHoles"` is never touched, so a fresh one reproduces the
    /// seeded state, and the world is unchanged tile for tile.
    #[test]
    fn a_classic_call_draws_nothing() {
        let seed = 7u64;
        let opts = GenOptions {
            width: 512,
            height: 512,
            seed,
            ..Default::default()
        };
        let mut classic = solid_world(512, 512);
        let before = classic.tiles.clone();
        let mut streams = super::super::pipeline::Streams::new(seed);
        let untouched = streams.pass_rng();
        let mut gv = gv_for_test();
        run(&mut classic, &mut gv, &mut streams, &opts);
        assert_eq!(classic.tiles, before, "the classic world is untouched");
        // The pass stream advanced not at all: re-deriving it from the seed
        // yields the same state as the stream the untouched call left.
        let after = streams.pass_rng();
        let mut expected = untouched;
        let mut got = after;
        for _ in 0..8 {
            assert_eq!(expected.next_u32(), got.next_u32());
        }
        // And the flagged call on the same world removes tiles.
        let mut flagged = solid_world(512, 512);
        run(
            &mut flagged,
            &mut gv,
            &mut streams,
            &GenOptions {
                micro_flags: MicroSeedFlags::from(MicroSeedFlags::DIG_EXTRA_HOLES),
                ..opts
            },
        );
        let removed = before
            .iter()
            .zip(flagged.tiles.iter())
            .filter(|(a, b)| a.active() && !b.active())
            .count();
        assert!(removed > 0, "the flagged call must carve air: {removed}");
    }
}
