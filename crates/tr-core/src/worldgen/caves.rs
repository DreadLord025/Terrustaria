//! Cave carving and the dirt/stone/ore blob mixes.

use super::noise::Rng;
use super::terrain::Layers;
use super::tile_runner::{tile_runner, TileRunnerOpts};
use super::{
    TILE_COPPER, TILE_CRIMTANE, TILE_DEMONITE, TILE_GOLD, TILE_HELLSTONE, TILE_IRON, TILE_LEAD,
    TILE_PLATINUM, TILE_SILVER, TILE_TIN, TILE_TUNGSTEN,
};
use crate::growth::try_growing_tree_by_type;
use crate::liquid::LiquidSystem;
use crate::ores::SavedOreTiers;
use crate::tile::{LiquidKind, FLAG_ACTIVE, FLAG_HALF_BRICK, FLAG_LIQUID_LAVA};
use crate::world::World;

/// `GenVars.maxTunnels` (`GenVars.cs:234`, static ctor `:459`): the 50-slot
/// tunnel ledger.
pub(crate) const MAX_TUNNELS: usize = 50;

/// The `Tunnels` pass (`WorldGen.cs:11754-11819`): the ten-sample surface
/// scan per tunnel slot, each sample a `j - Next(11,16)` anchor above the
/// next active column cell, and two opposed dirt `TileRunner` walks per
/// sample (`kind 0`, `addTile`, speeds ±2 / −0.3). Replaces the old pure-noise
/// cave field: vanilla draws here, so the RNG ledger is part of the port.
///
/// The `GenVars.numTunnels`/`tunnelX` ledger is returned (the C# statics;
/// `tunnelX` is read by the Lakes pass's 100-tile veto at `:14676-14683` —
/// C-2, `pipeline::step_liquids` → `liquids::pass_lakes`).
pub(crate) fn tunnels(
    world: &mut World,
    rng: &mut Rng,
    layers: &Layers,
) -> (Vec<i32>, i32) {
    // The pass gate (`:11756`): `!Skyblock.denyAllGeneration &&
    // !SecretSeed.noSurface.Enabled && !SecretSeed.surfaceIsDesert.Enabled`.
    // The skyblock half is the registry gate; the other two are micro seeds.
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
        || world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::SURFACE_IS_DESERT)
    {
        return (Vec::new(), 0);
    }
    let width = world.width;
    let height = world.height;
    // Sub-vanilla guard (review P2): `Next(450, width - 450)` is inverted
    // for `667..900`-wide worlds (`450 > width - 450`), and the port's
    // `UnifiedRandom::next_range` asserts `min <= max`. Vanilla never goes
    // below 4200 (where the band is non-empty); on these synthetic widths no
    // legal anchor exists, so the pass is a no-op with no draws.
    if width < 900 {
        return (Vec::new(), 0);
    }
    // `int num = (int)(maxTilesX * 0.0015); if (remix) num = (int)(num * 1.5);`
    // (`:11760-11764`).
    let mut num = (width as f64 * 0.0015) as i32;
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    if remix {
        num = (num as f64 * 1.5) as i32;
    }
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let world_surface = layers.world_surface;
    let opts_base = TileRunnerOpts::for_world(world);
    let mut tunnel_x = Vec::new();
    let mut placed = 0;
    for _ in 0..num {
        if placed >= MAX_TUNNELS as i32 - 1 {
            break;
        }
        // The slot column (`:11774-11788`): `Next(450, width - 450)`, then the
        // anniversary band or the spawn-middle rejection loop.
        let mut num2 = rng.range(450, width - 450);
        if !remix {
            if tenth {
                num2 = rng.range((width as f64 * 0.2) as i32, (width as f64 * 0.8) as i32);
            } else {
                // The C# rejection loop (`:11783-11786`). On a sub-vanilla
                // width the whole `[450, width-450)` draw band can sit inside
                // the `(0.4w, 0.6w)` exclusion (vanilla is 4200 wide, where
                // it cannot) — skip the rejection rather than spin forever.
                let mid_lo = width as f64 * 0.4;
                let mid_hi = width as f64 * 0.6;
                let can_escape = 450.0 < mid_lo || (width - 451) as f64 > mid_hi;
                if can_escape {
                    while (num2 as f64) > mid_lo && (num2 as f64) < mid_hi {
                        num2 = rng.range(450, width - 450);
                    }
                }
            }
        }
        let mut array = [0i32; 10];
        let mut array2 = [0i32; 10];
        let mut j = 0i32;
        let mut flag;
        let mut overflow = false;
        loop {
            flag = false;
            for k in 0..10 {
                // `for (num2 %= maxTilesX; !active; j++);` (`:11796`) — `j`
                // persists across samples and across the rejection re-run.
                num2 %= width;
                while j < height && !world.tile(num2, j).is_some_and(|t| t.active()) {
                    j += 1;
                }
                if j >= height {
                    // Vanilla's array padding never runs out; a solid-to-
                    // bottom test world can (the C# `Main.tile[num2, j]` would
                    // throw). Skip THIS tunnel slot — the rest of the pass
                    // keeps its draws/placements instead of aborting whole.
                    overflow = true;
                    break;
                }
                if world.tile(num2, j).is_some_and(|t| t.kind == 53) {
                    flag = true;
                }
                array[k] = num2;
                array2[k] = j - rng.range(11, 16);
                num2 += rng.range(5, 11);
            }
            if overflow || !flag {
                break;
            }
        }
        if overflow {
            continue;
        }
        tunnel_x.push(array[5]);
        placed += 1;
        // The ten opposed dirt runners (`:11811-11815`): the pair per
        // sample, each with its own `Next(5,8)`/`Next(6,9)` draws.
        for l in 0..10 {
            for speed_x in [-2.0, 2.0] {
                let strength = rng.range(5, 8);
                let steps = rng.range(6, 9);
                tile_runner(
                    world,
                    rng,
                    array[l],
                    array2[l],
                    strength as f64,
                    steps,
                    0,
                    world_surface,
                    &TileRunnerOpts {
                        add_tile: true,
                        speed_x,
                        speed_y: -0.3,
                        ..opts_base
                    },
                );
            }
        }
    }
    (tunnel_x, placed)
}

/// The `RocksInDirt` pass body (`WorldGen.cs:11933-11962`): three
/// `TileRunner` batches of stone (type 1) — the surface band at `0.00015`,
/// the mid band at `0.0002` (the C# re-rolls the y anchor when the cell ten
/// rows above is open) and the rock band at `0.0045`. The loops use the C#
/// `while ((double)i < num)` comparison (ceil, not a truncated cast).
pub(crate) fn rocks_in_dirt(world: &mut World, rng: &mut Rng, layers: &Layers) {
    let (width, height) = (world.width, world.height);
    let area = (width * height) as f64;
    let opts = TileRunnerOpts::for_world(world);
    // `:11938-11941` — `Next(0, width)`, `Next(0, worldSurfaceLow + 1)`,
    // `Next(4, 15)`, `Next(5, 40)`.
    let num = area * 0.00015;
    let mut i = 0i32;
    while (i as f64) < num {
        let x = rng.range(0, width);
        let y = rng.range(0, layers.surface_low as i32 + 1);
        let strength = rng.range(4, 15);
        let steps = rng.range(5, 40);
        tile_runner(
            world,
            rng,
            x,
            y,
            strength as f64,
            steps,
            super::TILE_STONE as i32,
            layers.world_surface,
            &opts,
        );
        i += 1;
    }
    // `:11944-11954` — the mid band, with the extra y re-draw when the cell
    // ten rows above the anchor is inactive.
    let num = area * 0.0002;
    let mut j = 0i32;
    while (j as f64) < num {
        let x = rng.range(0, width);
        let mut y = rng.range(layers.surface_low as i32, layers.surface_high as i32 + 1);
        if !world.tile(x, y - 10).is_some_and(|t| t.active()) {
            y = rng.range(layers.surface_low as i32, layers.surface_high as i32 + 1);
        }
        let strength = rng.range(4, 10);
        let steps = rng.range(5, 30);
        tile_runner(
            world,
            rng,
            x,
            y,
            strength as f64,
            steps,
            super::TILE_STONE as i32,
            layers.world_surface,
            &opts,
        );
        j += 1;
    }
    // `:11956-11960` — the rock band.
    let num = area * 0.0045;
    let mut k = 0i32;
    while (k as f64) < num {
        let x = rng.range(0, width);
        let y = rng.range(layers.surface_high as i32, layers.rock_high as i32 + 1);
        let strength = rng.range(2, 7);
        let steps = rng.range(2, 23);
        tile_runner(
            world,
            rng,
            x,
            y,
            strength as f64,
            steps,
            super::TILE_STONE as i32,
            layers.world_surface,
            &opts,
        );
        k += 1;
    }
}

/// The `DirtInRocks` pass body (`WorldGen.cs:11963-11995`): the rock-layer
/// dirt batches at `0.005`, then the remix sweep that swaps every active
/// dirt/stone cell below `worldSurface + Next(-1, 3)`.
pub(crate) fn dirt_in_rocks(world: &mut World, rng: &mut Rng, layers: &Layers) {
    let (width, height) = (world.width, world.height);
    let area = (width * height) as f64;
    let opts = TileRunnerOpts::for_world(world);
    // `:11968-11973` — `Next(0, width)`, `Next(rockLayerLow, maxTilesY)`,
    // `Next(2, 6)`, `Next(2, 40)`.
    let num = area * 0.005;
    let mut i = 0i32;
    while (i as f64) < num {
        let x = rng.range(0, width);
        let y = rng.range(layers.rock_low as i32, height);
        let strength = rng.range(2, 6);
        let steps = rng.range(2, 40);
        tile_runner(
            world,
            rng,
            x,
            y,
            strength as f64,
            steps,
            super::TILE_DIRT as i32,
            layers.world_surface,
            &opts,
        );
        i += 1;
    }
    // `:11974-11993` — the remix swap (one `Next(-1, 3)` per column).
    if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        for j in 0..width {
            let start = layers.world_surface as i32 + rng.range(-1, 3);
            for k in start.max(0)..height {
                let idx = world.index(j, k);
                let t = &mut world.tiles[idx];
                if t.active() {
                    if t.kind == super::TILE_DIRT {
                        t.kind = super::TILE_STONE;
                    } else if t.kind == super::TILE_STONE {
                        t.kind = super::TILE_DIRT;
                    }
                }
            }
        }
    }
}

/// The tier coin-flips in the C# order copper → iron → silver → gold
/// (`WorldGen.cs:11301-11324`). Vanilla rolls them once in `Reset`
/// ([`super::ore_tier_draws`], replayed by `reset_genvars`); this wrapper is
/// the unit-test seam over a `PassRng` (the `ResetDraws` trait is implemented
/// for it, so the test and the world use the identical ledger).
#[cfg(test)]
fn roll_tiers(rng: &mut Rng, flags: crate::seeds::SeedFlags) -> SavedOreTiers {
    super::ore_tier_draws(rng, flags)
}

/// The band table (`WorldGen.cs:13460-13666`): (kind, density, y0, y1,
/// strength lo/hi, steps lo/hi) with the GenVars quartet truncated exactly as
/// the C# `(int)` casts truncate. Bands 10-11 sit behind `!noSurface &&
/// !surfaceIsInSpace` (`:13606`) — the gate is applied in `ores_and_shinies`.
/// The drunk per-blob tier re-rolls that precede each band's `TileRunner`
/// (`:13464` … `:13625`) ride [`DRUNK_TIER_PAIRS`] - see `ores_and_shinies`.
fn band_table(
    tiers: &SavedOreTiers,
    layers: &Layers,
    width: i32,
    height: i32,
    crimson: bool,
) -> [(i32, f64, i32, i32, i32, i32, i32, i32); 12] {
    let surface_low = layers.surface_low as i32;
    let surface_high = layers.surface_high as i32;
    let rock_low = layers.rock_low as i32;
    let rock_high = layers.rock_high as i32;
    let rock_layer = layers.rock_layer as i32;
    [
        (tiers.copper, 6e-5, surface_low, surface_high, 3, 6, 2, 6),
        (tiers.copper, 8e-5, surface_high, rock_high, 3, 7, 3, 7),
        (tiers.copper, 2e-4, rock_low, height, 4, 9, 4, 8),
        (tiers.iron, 3e-5, surface_low, surface_high, 3, 7, 2, 5),
        (tiers.iron, 8e-5, surface_high, rock_high, 3, 6, 3, 6),
        (tiers.iron, 2e-4, rock_low, height, 4, 9, 4, 8),
        (tiers.silver, 2.6e-5, surface_high, rock_high, 3, 6, 3, 6),
        (tiers.silver, 1.5e-4, rock_low, height, 4, 9, 4, 8),
        (tiers.gold, 1.2e-4, rock_low, height, 4, 8, 4, 8),
        (tiers.silver, 1.7e-4, 0, surface_low, 4, 9, 4, 8),
        (tiers.gold, 1.2e-4, 0, surface_low - 20, 4, 8, 4, 8),
        // The evil band (`:13652-13665`): demonite in a corruption world,
        // crimtane in a crimson one, from `Main.rockLayer` to the bottom.
        (
            if crimson {
                TILE_CRIMTANE as i32
            } else {
                TILE_DEMONITE as i32
            },
            2.25e-5,
            rock_layer,
            height,
            3,
            6,
            4,
            8,
        ),
    ]
}

/// The remix branch's band table (`WorldGen.cs:13252-13459`): the same nine
/// underground bands as the normal branch with three y-window deltas — the
/// shallow silver band runs `[Main.rockLayer - 100, Main.maxTilesY - 250)`
/// (`:13364`), the silver deep band `[Main.worldSurface, Main.rockLayer)` at
/// `0.00015` (`:13380`) and the gold deep band the same window (`:13396`),
/// where the normal branch runs the latter two from `rockLayerLow` to the
/// bottom (`:13587`, `:13603`). The two sky bands keep the
/// `!noSurface && !surfaceIsInSpace` gate (`:13399`) and the normal-branch
/// rows. The closing evil band differs: `[worldSurface, rockLayer)` at
/// `4.25E-05` (`:13447`/`:13454`) instead of the normal
/// `[rockLayer, maxTilesY)` at `2.25E-05`.
fn remix_band_table(
    tiers: &SavedOreTiers,
    layers: &Layers,
    width: i32,
    height: i32,
    crimson: bool,
) -> [(i32, f64, i32, i32, i32, i32, i32, i32); 12] {
    let mut table = band_table(tiers, layers, width, height, crimson);
    let world_surface = layers.world_surface as i32;
    let rock_layer = layers.rock_layer as i32;
    // The shallow silver band (`:13351-13365`, the remix branch's band 6):
    // `[rockLayer - 100, maxTilesY - 250)` — the normal branch runs the same
    // density over `[worldSurfaceHigh, rockLayerHigh)`.
    table[6].2 = rock_layer - 100;
    table[6].3 = height - 250;
    // The silver deep band (`:13367-13381`): `[worldSurface, rockLayer)`.
    table[7].2 = world_surface;
    table[7].3 = rock_layer;
    // The gold deep band (`:13383-13397`): the same window.
    table[8].2 = world_surface;
    table[8].3 = rock_layer;
    // The closing evil band (`:13445-13458`): the shallower window, denser.
    table[11].1 = 4.25e-5;
    table[11].2 = world_surface;
    table[11].3 = rock_layer;
    table
}

/// One band's blob count (`:13460-13666`): `(int)((double)(maxTilesX *
/// maxTilesY) * density)` — the C# multiplies the int area first. The remix
/// branch's FIRST copper band alone is float arithmetic
/// (`(int)((float)(maxTilesX * maxTilesY) * 6E-05f)`, `:13254`); for a large
/// world (> 2^24 area) the f32 product rounds differently from the f64 one.
fn band_blob_count(width: i32, height: i32, density: f64, remix: bool, band: usize) -> i32 {
    if remix && band == 0 {
        (((width * height) as f32) * (density as f32)) as i32
    } else {
        (((width * height) as f64) * density) as i32
    }
}

/// The drunk per-blob tier re-roll pairs (`WorldGen.cs:13460-13666`, the
/// normal branch; the remix branch's identical arms at `:13252-13459`): each
/// of the eleven ore bands precedes its `TileRunner` call with
/// `if (drunkWorldGen) { if (Next(2) == 0) GenVars.X = normal; else
/// GenVars.X = alternate; }`. The pairs in band order — copper ×3, iron ×3,
/// silver ×2, gold ×1, sky silver, sky gold (`(normal, alternate)` tile ids,
/// `TileID.cs`: tin 166, lead 167, tungsten 168, platinum 169).
///
/// The re-roll mutates the shared `GenVars.X` statics, NOT `SavedOreTiers`
/// (set once by the Reset flips `:11301-11324` and saved,
/// `WorldFile.cs:1405-1408`) — so `world.ore_tiers` keeps the Reset roll and
/// only the placed blob's kind re-rolls. The two drunk evil half-bands
/// (`:13640-13650`) carry NO tier re-roll — their kinds are literal 204/22.
const DRUNK_TIER_PAIRS: [(i32, i32); 11] = [
    (TILE_COPPER as i32, TILE_TIN as i32),
    (TILE_COPPER as i32, TILE_TIN as i32),
    (TILE_COPPER as i32, TILE_TIN as i32),
    (TILE_IRON as i32, TILE_LEAD as i32),
    (TILE_IRON as i32, TILE_LEAD as i32),
    (TILE_IRON as i32, TILE_LEAD as i32),
    (TILE_SILVER as i32, TILE_TUNGSTEN as i32),
    (TILE_SILVER as i32, TILE_TUNGSTEN as i32),
    (TILE_GOLD as i32, TILE_PLATINUM as i32),
    (TILE_SILVER as i32, TILE_TUNGSTEN as i32),
    (TILE_GOLD as i32, TILE_PLATINUM as i32),
];
/// The `OresAndShinies` generation pass (`WorldGen.cs:13244-13669`): twelve
/// `TileRunner` band loops carrying the per-tile density table, closed by the
/// evil band. The four tier coin-flips are **not** part of this pass — vanilla
/// rolls them in `Reset` (`:11301-11324`) and the pass reads the saved
/// `GenVars.copper`-style statics; the port replays that Reset roll in
/// `reset_genvars` and publishes it as `world.ore_tiers`, so this pass spends
/// no draws on the tiers. The gem veins and the hellstone blobs are likewise
/// not part of this pass — vanilla runs them in the `Gems`
/// (`WorldGen.cs:15120-15208`, `passes2::pass_gems`) and `Underworld` (`:13867-13870`,
/// [`hellstone`]) passes.
///
/// M5-SEED-1: the seed flags ride in on `world.seeds` (set once by
/// `worldgen::generate` from `GenOptions::flags`, `mod.rs:118`), so the
/// walkers' own seed arms (and the drunk re-rolls) see the same secret-seed
/// identity the rest of the pipeline does.
///
/// W4-d107: the deferred seed branches land —
/// * the drunk per-blob tier re-rolls (`:13460` … `:13666`, the remix twins
///   `:13252` … `:13459`): one `Next(2)` BEFORE each of the eleven ore bands'
///   four placement draws picks the normal or alternate tier for that blob
///   ([`DRUNK_TIER_PAIRS`]). The re-roll mutates the placement kind only —
///   `world.ore_tiers` keeps the Reset roll, like the C#'s `SavedOreTiers`
///   (`WorldFile.cs:1405-1408` saves the Reset values, not the last blob's).
/// * the drunk evil split (`:13640-13650`, remix `:13433-13443`): two extra
///   half-density loops (`area * 2.25E-05 / 2.0`), crimtane 204 FIRST then
///   demonite 22, `[rockLayer, maxTilesY)`, no tier re-roll — they run BEFORE
///   the closing evil band, which still runs in full.
/// * the sky-band gate (`:13606`, remix `:13399`): bands 10-11 run only when
///   `!SecretSeed.noSurface.Enabled && !SecretSeed.surfaceIsInSpace.Enabled`.
/// * the remix branch (`:13252-13459`): [`remix_band_table`]'s two y-window
///   deltas plus the shallower, denser closing evil band; the band ORDER,
///   densities and strength/steps tables are otherwise the normal branch's.
/// A classic world draws none of the extra seed rolls (the tier flips are the
/// Reset replay's, not this pass's).
pub(crate) fn ores_and_shinies(
    world: &mut World,
    rng: &mut Rng,
    layers: &Layers,
    width: i32,
    height: i32,
    crimson: bool,
) {
    // The secret-seed flags of the world being generated — a copy, so the
    // mutable `world` borrow stays free for the walkers.
    let flags = world.seeds;
    let drunk = flags.contains(crate::seeds::SeedFlags::DRUNK);
    let remix = flags.contains(crate::seeds::SeedFlags::REMIX);
    let tiers = world.ore_tiers;
    let bands = if remix {
        remix_band_table(&tiers, layers, width, height, crimson)
    } else {
        band_table(&tiers, layers, width, height, crimson)
    };
    // The sky-band gate (`:13606` normal / `:13399` remix): the two surface
    // silver/gold bands are skipped whole under noSurface / surfaceIsInSpace.
    let sky_bands = !world.micro_seeds.contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
        && !world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::SURFACE_IS_IN_SPACE);
    let area = (width * height) as f64;
    for (i, &(kind, density, y0, y1, s0, s1, t0, t1)) in bands.iter().enumerate() {
        if (i == 9 || i == 10) && !sky_bands {
            continue;
        }
        // The drunk evil split (`:13640-13650` / `:13433-13443`), before the
        // closing evil band in both branches: crimtane first, demonite
        // second, each at half the evil density, no tier re-roll.
        if i == 11 && drunk {
            let half = (area * 2.25e-5 / 2.0) as i32;
            for evil in [TILE_CRIMTANE as i32, TILE_DEMONITE as i32] {
                for _ in 0..half {
                    let x = rng.range(0, width);
                    let y = rng.range(layers.rock_layer as i32, height);
                    let strength = rng.range(3, 6);
                    let steps = rng.range(4, 8);
                    tile_runner(
                        world,
                        rng,
                        x,
                        y,
                        strength as f64,
                        steps,
                        evil,
                        layers.world_surface,
                        &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
                    );
                }
            }
        }
        let count = band_blob_count(width, height, density, remix, i);
        for _ in 0..count {
            // The drunk tier re-roll precedes the placement draws (`:13464`
            // and friends) — eleven bands carry it, the evil band does not.
            let kind = if drunk && i < 11 {
                let (normal, alternate) = DRUNK_TIER_PAIRS[i];
                if rng.range(0, 2) == 0 { normal } else { alternate }
            } else {
                kind
            };
            let x = rng.range(0, width);
            let y = rng.range(y0, y1);
            let strength = rng.range(s0, s1);
            let steps = rng.range(t0, t1);
            tile_runner(
                world,
                rng,
                x,
                y,
                strength as f64,
                steps,
                kind,
                layers.world_surface,
                &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
            );
        }
    }
    // Gems and hellstone are NOT placed here: vanilla runs the `Gems` pass
    // (`WorldGen.cs:15120-15208`, `passes2::pass_gems`) and the hellstone loop
    // inside the `Underworld` pass (`:13867-13870`, [`hellstone`]). The old
    // shape-model tails were duplicates of the faithful passes.
}

/// The `Underworld` hellstone loop (`WorldGen.cs:13867-13870`):
/// `(int)(maxTilesX * maxTilesY * 0.0008)` blobs (4032 on 4200×1200), each a
/// `TileRunner(Next(2,7), Next(3,7), 58)` inside
/// `[maxTilesY - 140, maxTilesY)`.
pub(crate) fn hellstone(world: &mut World, rng: &mut Rng, world_surface: f64) {
    let (width, height) = (world.width, world.height);
    let count = ((width * height) as f64 * 0.0008) as i32;
    let opts = TileRunnerOpts::for_world(world);
    for _ in 0..count {
        let x = rng.range(0, width);
        let y = rng.range(height - 140, height);
        let strength = rng.range(2, 7);
        let steps = rng.range(3, 7);
        tile_runner(
            world,
            rng,
            x,
            y,
            strength as f64,
            steps,
            TILE_HELLSTONE as i32,
            world_surface,
            &opts,
        );
    }
}

/// The `Underworld` pass (`WorldGen.cs:13708-13929`) — C-1. This is the
/// vanilla column walk: the two shell passes (ash edge + air), the lava fill,
/// the three `TileRunner` families, the `QuickWater(-2)` settle and the two
/// per-column lava rows, the faithful [`hellstone`] loop, then the
/// post-hellstone ash tail.
///
/// The settle runs through the union `LiquidSystem`; any merge/kill RNG it
/// spends draws on this pass stream (the C# `WorldGen.genRand`), so the post-settle
/// third family and hellstone land at their vanilla seats.
///
/// The `:13871-13927` tail is ported here: on remix the
/// `GenerateUnderworldStartingMound` (`:23822-23909`); on a classic world the
/// outer-third ash-grass 633 shells plus the 634 ash-tree growth
/// (`:13877-13902`); on a drunk world the whole-map twins (`:13905-13927`).
/// The hell houses (`AddHellHouses`, `:13904`) are built by
/// `structures::pass_hell_forts`, handed in as the `hell_forts` closure and
/// invoked at the C# seat — between the classic/remix ash tail and the drunk
/// twins — so the builder's draws and the twins' per-iteration `Next(-1,2)`
/// (`:13909`) / `Next(3)` (`:13921`) sit at the vanilla stream position
/// (`a01-s10-1`). The port-only `step_hell_forts` slot is a no-op.
pub(crate) fn underworld(
    world: &mut World,
    rng: &mut Rng,
    water_line: i32,
    lava_line: i32,
    // `WorldGen.cs:13904` — `AddHellHouses()` sits between the classic/remix
    // ash tail and the drunk whole-map twins. The builder lives in
    // `structures::pass_hell_forts` (it needs `hell_top` + `chest_stock`), so
    // the caller passes it as a closure instead of pulling `structures` into
    // this module's signature.
    hell_forts: &mut dyn FnMut(&mut World, &mut Rng),
) {
    let (width, height) = (world.width, world.height);
    let flags = world.seeds;
    let micro = world.micro_seeds;
    let bees = flags.not_the_bees_and_for_the_worthy_no_celebration();
    // `SecretSeed.Variations.noSpiders` (`WorldGen.cs:305-315`):
    // `noSpiderCaves.Enabled && !manySpiderCaves.Enabled` — the `no_spiders()`
    // helper (seeds.rs:814-816) owns the pair; the old `< 4` gate was the
    // `actuallyNoTrapsForRealIMeanIt` shape (`:269-279`), not this variation.
    let no_spider = micro.no_spiders();
    let bees_arm = bees && !no_spider;
    let remix = flags.contains(crate::seeds::SeedFlags::REMIX);
    let drunk = flags.contains(crate::seeds::SeedFlags::DRUNK);
    let world_surface = world.world_surface;
    let mut runner_opts = TileRunnerOpts::for_world(world);
    runner_opts.water_line = water_line as f64;
    runner_opts.lava_line = lava_line as f64;
    runner_opts.rock_layer = world.rock_layer;

    // `:13714-13764` — the first column walk: the undulating ash edge `num`
    // (clamped to `[maxY-190, maxY-160]`), the `num3 - 20 - Next(3)` shell
    // start, then per row: the FTW spider-wall arm, the air clear above the
    // ash line, or the ash body.
    let mut num = height - rng.range(150, 190);
    let mut num2 = height - rng.range(40, 70);
    for i in 0..width {
        num += rng.range(-3, 4);
        num = num.clamp(height - 190, height - 160);
        let mut num3 = num;
        if bees {
            num3 -= 30;
        }
        let start = (num3 - 20 - rng.range(0, 3)).max(0);
        for j in start..height {
            let idx = world.index(i, j);
            let t = &mut world.tiles[idx];
            if bees_arm && j <= num3 {
                t.wall = 62; // WallID.SpiderUnsafe
            } else if j >= num {
                t.flags &= !FLAG_ACTIVE;
                t.flags &= !FLAG_LIQUID_LAVA;
                t.liquid = 0;
                if bees_arm {
                    t.wall = 62;
                    if j < num2 && rng.range(0, 10) == 0 {
                        t.flags |= FLAG_ACTIVE;
                        t.kind = 51; // cobweb
                        // `ClearSlope()` (`Tile.cs:130-134`) is two writes:
                        // slope(0) + halfBrick(false) (`WorldGen.cs:13751`).
                        t.set_slope(0);
                        t.flags &= !FLAG_HALF_BRICK;
                    }
                }
            } else {
                t.kind = super::TILE_ASH;
                if bees_arm {
                    t.wall = 62;
                }
            }
        }
    }

    // `:13765-13785` — the lava fill: the second undulating line `num2`, then
    // lava in every open row below it.
    for k in 10..width - 10 {
        num2 += rng.range(-10, 11);
        if num2 > height - 60 {
            num2 = height - 60;
        }
        if num2 < height - 100 {
            num2 = height - 120;
        }
        for l in num2..height - 10 {
            let idx = world.index(k, l);
            if !world.tiles[idx].active() {
                world.tiles[idx].liquid = 255;
                // `:13781-13782` `lava(lava: true)` REPLACES the liquid type;
                // `|=` would leave a stale honey/shimmer bit set.
                world.tiles[idx].set_liquid_kind(LiquidKind::Lava);
            }
        }
    }

    // `:13786-13798` — one ash shell runner per 50th column.
    for m in 0..width {
        if rng.range(0, 50) == 0 {
            let mut num4 = height - 65;
            while !world.tile(m, num4).is_some_and(|t| t.active())
                && num4 > height - 135
            {
                num4 -= 1;
            }
            let x = rng.range(0, width);
            let y = num4 + rng.range(20, 50);
            let strength = rng.range(15, 20);
            let speed_y = rng.range(1, 3);
            tile_runner(
                world,
                rng,
                x,
                y,
                strength as f64,
                1000,
                super::TILE_ASH as i32,
                world_surface,
                &TileRunnerOpts {
                    add_tile: true,
                    speed_y: speed_y as f64,
                    no_y_change: true,
                    ..runner_opts
                },
            );
        }
    }

    // `:13799` `Liquid.QuickWater(-2)` — settle the just-filled lava before
    // the second blob family. The union core mirrors the C# body; its
    // `Next(30)` draws on this pass stream (the C# `WorldGen.genRand`), so the
    // post-settle draws land at their vanilla seats.
    settle_underworld_lava(world, rng, water_line, lava_line, remix);

    // `:13800-13842` — the third family: one 1-in-13 column gets the ash
    // runners, the air digs and the occasional extra blob.
    for n in 0..width {
        if rng.range(0, 13) != 0 {
            continue;
        }
        let mut num5 = height - 65;
        while world
            .tile(n, num5)
            .is_some_and(|t| t.liquid > 0 || t.active())
            && num5 > height - 140
        {
            num5 -= 1;
        }
        // The drunk/remix centre gate: the C# short-circuits the `Next(3)`
        // when the world is neither drunk nor remix.
        let first_gate = if !drunk && !remix {
            true
        } else if rng.range(0, 3) == 0 {
            true
        } else {
            !((n as f64) > width as f64 * 0.4) || !((n as f64) < width as f64 * 0.6)
        };
        if first_gate {
            let y = num5 - rng.range(2, 5);
            let strength = rng.range(5, 30);
            let speed_y = rng.range(1, 3);
            tile_runner(
                world,
                rng,
                n,
                y,
                strength as f64,
                1000,
                super::TILE_ASH as i32,
                world_surface,
                &TileRunnerOpts {
                    add_tile: true,
                    speed_y: speed_y as f64,
                    no_y_change: true,
                    ..runner_opts
                },
            );
        }
        let mut num6 = rng.range(1, 3) as f64;
        if rng.range(0, 3) == 0 {
            num6 *= 0.5;
        }
        let second_gate = if !drunk && !remix {
            true
        } else if rng.range(0, 3) == 0 {
            true
        } else {
            !((n as f64) > width as f64 * 0.4) || !((n as f64) < width as f64 * 0.6)
        };
        if second_gate {
            if rng.range(0, 2) == 0 {
                let y = num5 - rng.range(2, 5);
                let strength = (rng.range(5, 15) as f64 * num6) as i32;
                let steps = (rng.range(10, 15) as f64 * num6) as i32;
                tile_runner(
                    world,
                    rng,
                    n,
                    y,
                    strength as f64,
                    steps,
                    super::TILE_ASH as i32,
                    world_surface,
                    &TileRunnerOpts {
                        add_tile: true,
                        speed_x: 1.0,
                        speed_y: 0.3,
                        ..runner_opts
                    },
                );
            }
            if rng.range(0, 2) == 0 {
                num6 = rng.range(1, 3) as f64;
                let y = num5 - rng.range(2, 5);
                let strength = (rng.range(5, 15) as f64 * num6) as i32;
                let steps = (rng.range(10, 15) as f64 * num6) as i32;
                tile_runner(
                    world,
                    rng,
                    n,
                    y,
                    strength as f64,
                    steps,
                    super::TILE_ASH as i32,
                    world_surface,
                    &TileRunnerOpts {
                        add_tile: true,
                        speed_x: -1.0,
                        speed_y: 0.3,
                        ..runner_opts
                    },
                );
            }
        }
        // The unconditional air dig, then the 1-in-3 and 1-in-5 wider digs.
        let digs = [
            (rng.range(-10, 10), rng.range(-10, 10), rng.range(5, 15), rng.range(5, 10)),
        ];
        for (dx, dy, strength, steps) in digs {
            let sx = rng.range(-1, 3);
            let sy = rng.range(-1, 3);
            tile_runner(
                world,
                rng,
                n + dx,
                num5 + dy,
                strength as f64,
                steps,
                -2,
                world_surface,
                &TileRunnerOpts {
                    speed_x: sx as f64,
                    speed_y: sy as f64,
                    ..runner_opts
                },
            );
        }
        if rng.range(0, 3) == 0 {
            let dx = rng.range(-10, 10);
            let dy = rng.range(-10, 10);
            let strength = rng.range(10, 30);
            let steps = rng.range(10, 20);
            let sx = rng.range(-1, 3);
            let sy = rng.range(-1, 3);
            tile_runner(
                world,
                rng,
                n + dx,
                num5 + dy,
                strength as f64,
                steps,
                -2,
                world_surface,
                &TileRunnerOpts {
                    speed_x: sx as f64,
                    speed_y: sy as f64,
                    ..runner_opts
                },
            );
        }
        if rng.range(0, 5) == 0 {
            let dx = rng.range(-15, 15);
            let dy = rng.range(-15, 10);
            let strength = rng.range(15, 30);
            let steps = rng.range(5, 20);
            let sx = rng.range(-1, 3);
            let sy = rng.range(-1, 3);
            tile_runner(
                world,
                rng,
                n + dx,
                num5 + dy,
                strength as f64,
                steps,
                -2,
                world_surface,
                &TileRunnerOpts {
                    speed_x: sx as f64,
                    speed_y: sy as f64,
                    ..runner_opts
                },
            );
        }
    }

    // `:13843-13853` — the whole-width air digs, and the drunk/remix doubled
    // centre family.
    for _ in 0..width {
        let x = rng.range(20, width - 20);
        let y = rng.range(height - 180, height - 10);
        let strength = rng.range(2, 7);
        let steps = rng.range(2, 7);
        tile_runner(world, rng, x, y, strength as f64, steps, -2, world_surface, &TileRunnerOpts { ..runner_opts });
    }
    if drunk || remix {
        for _ in 0..width * 2 {
            let x = rng.range((width as f64 * 0.35) as i32, (width as f64 * 0.65) as i32);
            let y = rng.range(height - 180, height - 10);
            let strength = rng.range(5, 20);
            let steps = rng.range(5, 10);
            tile_runner(world, rng, x, y, strength as f64, steps, -2, world_surface, &TileRunnerOpts { ..runner_opts });
        }
    }

    // `:13854-13866` — the two brimming lava rows.
    for x in 0..width {
        for y in [height - 145, height - 144] {
            let idx = world.index(x, y);
            if !world.tiles[idx].active() {
                world.tiles[idx].liquid = 255;
                // `:13859-13864` `lava(lava: true)` REPLACES the liquid type.
                world.tiles[idx].set_liquid_kind(LiquidKind::Lava);
            }
        }
    }

    // `:13867-13870` — the faithful hellstone loop, now at its true seat.
    hellstone(world, rng, world_surface);

    // `:13871-13927` — the post-hellstone ash tail.
    if remix {
        generate_underworld_starting_mound(world, rng, water_line, lava_line);
    } else if !drunk {
        // The classic outer-third sweep (`:13877-13889`): the C# re-rolls
        // `Next(-1, 2)` in its y bound on every iteration.
        for x in 25..width - 25 {
            if !((x as f64) < width as f64 * 0.17 || (x as f64) > width as f64 * 0.83) {
                continue;
            }
            let mut y = (height - 300).max(0);
            loop {
                let limit = height - 100 + rng.range(-1, 2);
                if y >= limit {
                    break;
                }
                let idx = world.index(x, y);
                if world.tiles[idx].kind == super::TILE_ASH
                    && world.tiles[idx].active()
                    && ash_shell_open(world, x, y)
                {
                    world.tiles[idx].kind = 633;
                }
                y += 1;
            }
        }
        // `:13890-13902` — the 634 ash-tree growth on the painted shells.
        for x in 25..width - 25 {
            if !((x as f64) < width as f64 * 0.17 || (x as f64) > width as f64 * 0.83) {
                continue;
            }
            for y in (height - 200).max(0)..height - 50 {
                let idx = world.index(x, y);
                if world.tiles[idx].kind == 633
                    && world.tiles[idx].active()
                    && !world.tile_active(x, y - 1)
                    && rng.range(0, 3) == 0
                {
                    try_growing_tree_by_type(world, 634, x, y, rng);
                }
            }
        }
    }
    // `WorldGen.cs:13904` — `AddHellHouses();` on the SAME `genRand` stream,
    // between the classic/remix ash tail above and the drunk twins below
    // (`a01-s10-1`). On a drunk world this seats the twins' `Next(-1, 2)`
    // (`:13909`) and `Next(3)` (`:13921`) AFTER the fort builder's draws,
    // exactly like the C#.
    hell_forts(world, rng);
    if drunk {
        // `:13905-13927` — the whole-map drunk twins (the first y bound
        // re-rolls `Next(-1, 2)` per iteration; the second is fixed).
        for x in 25..width - 25 {
            let mut y = (height - 300).max(0);
            loop {
                let limit = height - 100 + rng.range(-1, 2);
                if y >= limit {
                    break;
                }
                let idx = world.index(x, y);
                if world.tiles[idx].kind == super::TILE_ASH
                    && world.tiles[idx].active()
                    && ash_shell_open(world, x, y)
                {
                    world.tiles[idx].kind = 633;
                }
                y += 1;
            }
        }
        for x in 25..width - 25 {
            for y in (height - 200).max(0)..height - 50 {
                let idx = world.index(x, y);
                if world.tiles[idx].kind == 633
                    && world.tiles[idx].active()
                    && !world.tile_active(x, y - 1)
                    && rng.range(0, 3) == 0
                {
                    try_growing_tree_by_type(world, 634, x, y, rng);
                }
            }
        }
    }
}

/// `WorldGen.GenerateUnderworldStartingMound` (`WorldGen.cs:23822-23909`): the
/// remix underworld mound — the undulating ash cap over the 38-62 % columns,
/// the two `QuickWater(-2)` settles, the 633 shell recolour and the 634 trees.
fn generate_underworld_starting_mound(
    world: &mut World,
    rng: &mut Rng,
    water_line: i32,
    lava_line: i32,
) {
    let (width, height) = (world.width, world.height);
    let num = (width as f32 * 0.38) as i32;
    let num2 = (width as f32 * 0.62) as i32;
    let num4 = height - 135;
    let num5 = height - 160;
    let mut num3 = height - 1;
    settle_underworld_lava(world, rng, water_line, lava_line, true);
    let mut i = num;
    let mut flag = false;
    while num3 < height - 1 || i < num2 {
        if !flag {
            num3 -= rng.range(1, 4);
            if num3 < num4 {
                flag = true;
            }
        } else if i >= num2 {
            num3 += rng.range(1, 4);
            if num3 > height - 1 {
                num3 = height - 1;
            }
        } else {
            if (i <= width / 2 - 5 || i >= width / 2 + 5) && rng.range(0, 4) == 0 {
                if rng.range(0, 3) == 0 {
                    num3 += rng.range(-1, 2);
                } else if rng.range(0, 6) == 0 {
                    num3 += rng.range(-2, 3);
                } else if rng.range(0, 8) == 0 {
                    num3 += rng.range(-4, 5);
                }
            }
            if num3 < num5 {
                num3 = num5;
            }
            if num3 > num4 {
                num3 = num4;
            }
        }
        // `:23876-23879` — clear the 20 liquids above the new body.
        for y in num3 - 19..=num3 {
            if let Some(t) = world.tile_mut(i, y) {
                t.liquid = 0;
            }
        }
        // `:23880-23885` — `Main.tile[i, j] = new Tile()` with ash 57 and
        // the active bit set (a full reset: wall/liquid/frames cleared).
        for y in num3.max(0)..height {
            if let Some(t) = world.tile_mut(i, y) {
                *t = crate::tile::Tile::default();
                t.flags |= FLAG_ACTIVE;
                t.kind = super::TILE_ASH;
            }
        }
        i += 1;
    }
    settle_underworld_lava(world, rng, water_line, lava_line, true);
    // `:23888-23898` — clear the mound band and recolour the exposed shells.
    for k in num..num2 + 15 {
        for l in (height - 300).max(0)..num4 + 20 {
            if !world.in_bounds(k, l) {
                continue;
            }
            let idx = world.index(k, l);
            world.tiles[idx].liquid = 0;
            if world.tiles[idx].kind == super::TILE_ASH
                && world.tiles[idx].active()
                && ash_shell_open(world, k, l)
            {
                world.tiles[idx].kind = 633;
            }
        }
    }
    // `:23899-23908` — the 634 ash trees.
    for m in num..num2 + 15 {
        for n in (height - 200).max(0)..num4 + 20 {
            if !world.in_bounds(m, n) {
                continue;
            }
            let idx = world.index(m, n);
            if world.tiles[idx].kind == 633
                && world.tiles[idx].active()
                && !world.tile_active(m, n - 1)
                && rng.range(0, 3) == 0
            {
                try_growing_tree_by_type(world, 634, m, n, rng);
            }
        }
    }
}

/// The eight-neighbour open test the ash tail uses (`WorldGen.cs:13883`):
/// true when any of the 3×3 neighbours is inactive.
fn ash_shell_open(world: &World, x: i32, y: i32) -> bool {
    !world.tile_active(x - 1, y - 1)
        || !world.tile_active(x, y - 1)
        || !world.tile_active(x + 1, y - 1)
        || !world.tile_active(x - 1, y)
        || !world.tile_active(x + 1, y)
        || !world.tile_active(x - 1, y + 1)
        || !world.tile_active(x, y + 1)
        || !world.tile_active(x + 1, y + 1)
}

/// `Liquid.QuickWater(-2)` on a fresh gen-settle context, drawing any
/// merge/kill rolls from the pass stream (the C# `WorldGen.genRand`).
///
/// Faithful to `Liquid.QuickWater` (`Liquid.cs:104-148`): it arms only
/// `tilesIgnoreWater` (via `quick_water`'s `ignore_solids`) and the
/// `ShimmerRemoveWater` / dungeon re-type arms. It does NOT arm
/// `worldGenTilesIgnoreWater` — that toggle belongs to the separate
/// `LiquidPassCheck` settle loop (`WorldGen.cs:16250`/`:16302`), and every
/// `QuickWater(-2)` call in the Underworld tail is the bare 1-arg form
/// (`:13799`, `:23831`, `:23887`), so the doors/living-wood solidity swap is
/// never raised at this seat.
fn settle_underworld_lava(
    world: &mut World,
    rng: &mut Rng,
    water_line: i32,
    lava_line: i32,
    remix: bool,
) {
    let mut sys = LiquidSystem::new(world);
    sys.set_gen_settle_context(water_line, lava_line, remix);
    sys.set_gen_shimmer_position(None);
    sys.set_gen_dungeon_context(None);
    sys.quick_water(world, &mut rng.0, -1, -1);
    super::settle_liquids::liquid_interactions_cleanup(world);
}

/// The `SurfaceCaves` pass (`WorldGen.cs:12202-12311`) — groups 1-4, the
/// surface-opening tunnels: each group rolls its column with the C#
/// rejection loop (the spawn middle 0.4-0.6 and the beach margins
/// excluded), scans from the sky down to `GenVars.worldSurfaceHigh` for the
/// first active tile — the runner starts AT the surface, so every passage
/// opens the ground — and walks `TileRunner(type = -1)`, the air dig, with
/// the group's strength/steps/speed table. The draw order is the C#'s:
/// column roll(s) → strength → steps → speed X, then the runner's own
/// ledger. Group 5 (`:12291-12309`) runs `Caverer` on the rock band; see
/// [`caverer`].
///
/// W4-d107: the pass-level seed gates land — the whole pass is skipped under
/// `SecretSeed.noSurface` (`:12204`), and the remix seed triples the first
/// three group counts (`:12210-12215`: `num *= 3; num2 *= 3; num3 *= 3;` —
/// group 4's `num7` at `:12272` is NOT tripled). A classic world draws the
/// identical ledger.
pub(crate) fn surface_caves(
    world: &mut World,
    rng: &mut Rng,
    layers: &Layers,
    left_beach_end: i32,
    right_beach_start: i32,
) {
    // The pass gate (`:12204`): `!Skyblock.denyAllGeneration &&
    // !SecretSeed.noSurface.Enabled` — the skyblock half stays with the
    // skyblock generator (unported); noSurface skips every draw.
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
    {
        return;
    }
    // The remix count triple (`:12210-12215`).
    let triple = if world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        3
    } else {
        1
    };
    let width = world.width;
    let world_surface = layers.world_surface;
    let scan_to = layers.surface_high;
    // Group 1 (`:12216-12232`): the small diggers, `maxTilesX * 0.002`.
    for _ in 0..(((width as f64) * 0.002) as i32) * triple {
        let x = open_column(rng, width, 0.45, 0.55, left_beach_end, right_beach_start);
        if let Some(j) = first_active(world, x, scan_to) {
            let strength = rng.range(3, 6);
            let steps = rng.range(5, 50);
            let vx = (rng.range(-10, 11) as f64) * 0.1;
            dig_shaft(world, rng, x, j, strength, steps, vx, 1.0, false, world_surface);
        }
    }
    // Group 2 (`:12234-12250`): the mid diggers, `maxTilesX * 0.0007`.
    // `:12238` — the upper middle-exclusion literal is
    // `0.5700000000000001` (one ULP above 0.57, equal to `1.0 - 0.43`).
    for _ in 0..(((width as f64) * 0.0007) as i32) * triple {
        let x = open_column(
            rng,
            width,
            0.43,
            SURFACE_CAVES_GROUP2_MID_HI,
            left_beach_end,
            right_beach_start,
        );
        if let Some(j) = first_active(world, x, scan_to) {
            let strength = rng.range(10, 15);
            let steps = rng.range(50, 130);
            let vx = (rng.range(-10, 11) as f64) * 0.1;
            dig_shaft(world, rng, x, j, strength, steps, vx, 2.0, false, world_surface);
        }
    }
    // Group 3 (`:12252-12270`): the large three-runner digs,
    // `maxTilesX * 0.0003` — the trio's draw order is the call order.
    for _ in 0..(((width as f64) * 0.0003) as i32) * triple {
        let x = open_column(rng, width, 0.4, 0.6, left_beach_end, right_beach_start);
        if let Some(j) = first_active(world, x, scan_to) {
            let (s1, t1) = (rng.range(12, 25), rng.range(150, 500));
            let vx1 = (rng.range(-10, 11) as f64) * 0.1;
            dig_shaft(world, rng, x, j, s1, t1, vx1, 4.0, false, world_surface);
            let (s2, t2) = (rng.range(8, 17), rng.range(60, 200));
            let vx2 = (rng.range(-10, 11) as f64) * 0.1;
            dig_shaft(world, rng, x, j, s2, t2, vx2, 2.0, false, world_surface);
            let (s3, t3) = (rng.range(5, 13), rng.range(40, 170));
            let vx3 = (rng.range(-10, 11) as f64) * 0.1;
            dig_shaft(world, rng, x, j, s3, t3, vx3, 2.0, false, world_surface);
        }
    }
    // Group 4 (`:12272-12289`): the horizontal digs, `maxTilesX * 0.0004` —
    // the C# passes literal `0.0` speed X and `noYChange: true`, so the
    // group's only draws are the column roll, the strength and the steps.
    for _ in 0..((width as f64) * 0.0004) as i32 {
        let x = open_column(rng, width, 0.4, 0.6, left_beach_end, right_beach_start);
        if let Some(j) = first_active(world, x, scan_to) {
            let strength = rng.range(7, 12);
            let steps = rng.range(150, 250);
            dig_shaft(world, rng, x, j, strength, steps, 0.0, 1.0, true, world_surface);
        }
    }
    // Group 5 (`:12291-12309`): `(int)(5.0 * maxTilesX / 4200.0)` Caverer
    // pockets between the rock layer and `maxTilesY - 400`. The C#'s try/catch
    // only absorbs out-of-world `digTunnel` writes, which the port's bounds
    // checks fold away.
    let avoid = SURFACE_CAVES_BEACH_AVOIDANCE2;
    let num11 = (5.0 * (width as f64 / 4200.0)) as i32;
    if width > 2 * avoid {
        for _ in 0..num11 {
            let rock = layers.rock_layer as i32;
            let floor = world.height - 400;
            let lo = if rock >= floor { floor - 1 } else { rock };
            let x = rng.range(avoid, width - avoid);
            let y = rng.range(lo, floor);
            caverer(world, rng, x, y, world_surface);
        }
    }
}

/// `GenVars.surfaceCavesBeachAvoidance2` (`WorldGen.cs:11232`): the fixed
/// `beachSandRandomCenter + 20` = 275 + 5 + 40 + 20 = 340.
const SURFACE_CAVES_BEACH_AVOIDANCE2: i32 = 340;

/// `WorldGen.Caverer` (`WorldGen.cs:80412-80521`): a two-arm random cavern.
/// Case 0 chains `Next(7,9)` short `digTunnel` legs with a `Next(30,50)`
/// return leg and a `TileRunner` end pocket; case 1 runs `Next(15,30)` wet
/// legs. Both share the same velocity clamp.
fn caverer(world: &mut World, rng: &mut Rng, x: i32, y: i32, world_surface: f64) {
    let opts = TileRunnerOpts::for_world(world);
    match rng.range(0, 2) {
        0 => {
            let num4 = rng.range(7, 9);
            let mut num5 = rng.range(0, 100) as f64 * 0.01;
            let mut num6 = 1.0 - num5;
            if rng.range(0, 2) == 0 {
                num5 = -num5;
            }
            if rng.range(0, 2) == 0 {
                num6 = -num6;
            }
            let mut pos = (x as f64, y as f64);
            for _ in 0..num4 {
                // The C# evaluates the `Next` args before the call; draw them
                // into locals so the Rust borrow of `rng` stays simple.
                let steps = rng.range(6, 20);
                let size = rng.range(4, 9);
                pos = dig_tunnel(world, rng, pos.0, pos.1, num5, num6, steps, size, false);
                num5 += rng.range(-20, 21) as f64 * 0.1;
                num6 += rng.range(-20, 21) as f64 * 0.1;
                num5 = num5.clamp(-1.5, 1.5);
                num6 = num6.clamp(-1.5, 1.5);
                let mut num7 = rng.range(0, 100) as f64 * 0.01;
                let mut num8 = 1.0 - num7;
                if rng.range(0, 2) == 0 {
                    num7 = -num7;
                }
                if rng.range(0, 2) == 0 {
                    num8 = -num8;
                }
                let steps = rng.range(30, 50);
                let size = rng.range(3, 6);
                let end = dig_tunnel(world, rng, pos.0, pos.1, num7, num8, steps, size, false);
                let strength = rng.range(10, 20);
                let steps = rng.range(5, 10);
                tile_runner(
                    world,
                    rng,
                    end.0 as i32,
                    end.1 as i32,
                    strength as f64,
                    steps,
                    -1,
                    world_surface,
                    &opts,
                );
            }
        }
        _ => {
            let num = rng.range(15, 30);
            let mut num2 = rng.range(0, 100) as f64 * 0.01;
            let mut num3 = 1.0 - num2;
            if rng.range(0, 2) == 0 {
                num2 = -num2;
            }
            if rng.range(0, 2) == 0 {
                num3 = -num3;
            }
            let mut pos = (x as f64, y as f64);
            for _ in 0..num {
                let steps = rng.range(5, 15);
                let size = rng.range(2, 6);
                pos = dig_tunnel(world, rng, pos.0, pos.1, num2, num3, steps, size, true);
                num2 += rng.range(-20, 21) as f64 * 0.1;
                num3 += rng.range(-20, 21) as f64 * 0.1;
                num2 = num2.clamp(-1.5, 1.5);
                num3 = num3.clamp(-1.5, 1.5);
            }
        }
    }
}

/// `WorldGen.digTunnel` (`WorldGen.cs:80523-80587`): the clamped Manhattan
/// tunnel walk. `wet` fills carved cells with full water (`liquidType(0)`).
#[allow(clippy::too_many_arguments)]
fn dig_tunnel(
    world: &mut World,
    rng: &mut Rng,
    x: f64,
    y: f64,
    x_dir: f64,
    y_dir: f64,
    steps: i32,
    size: i32,
    wet: bool,
) -> (f64, f64) {
    let mut px = x;
    let mut py = y;
    let mut drift_x = 0.0f64;
    let mut drift_y = 0.0f64;
    let mut radius = size as f64;
    // `Utils.Clamp(..., num5 + 1, max - num5 - 1)` (`:80533-80534`).
    let lo = radius + 1.0;
    let hi_x = world.width as f64 - radius - 1.0;
    let hi_y = world.height as f64 - radius - 1.0;
    // `Utils.Clamp(px, lo, hi)` in the C# max-then-min order (`Utils.cs:225-233`,
    // faithful even when a sub-vanilla canvas makes `lo > hi`).
    px = if px > hi_x { hi_x } else if px < lo { lo } else { px };
    py = if py > hi_y { hi_y } else if py < lo { lo } else { py };
    for _ in 0..steps {
        let j0 = (px - radius) as i32;
        let j1 = (px + radius) as i32;
        let k0 = (py - radius) as i32;
        let k1 = (py + radius) as i32;
        for j in j0..=j1 {
            for k in k0..=k1 {
                // The per-cell wobble draw happens before the bounds gate
                // (`:80541`, the C# `&&` order).
                let wobble = radius * (1.0 + rng.range(-10, 11) as f64 * 0.005);
                if (j as f64 - px).abs() + (k as f64 - py).abs() < wobble
                    && j >= 0
                    && j < world.width
                    && k >= 0
                    && k < world.height
                {
                    if let Some(t) = world.tile_mut(j, k) {
                        t.flags &= !FLAG_ACTIVE;
                        if wet {
                            t.liquid = u8::MAX;
                            t.clear_liquid_kind();
                        }
                    }
                }
            }
        }
        radius += rng.range(-50, 51) as f64 * 0.03;
        radius = radius.clamp(size as f64 * 0.6, (size * 2) as f64);
        drift_x += rng.range(-20, 21) as f64 * 0.01;
        drift_y += rng.range(-20, 21) as f64 * 0.01;
        drift_x = drift_x.clamp(-1.0, 1.0);
        drift_y = drift_y.clamp(-1.0, 1.0);
        px += (x_dir + drift_x) * 0.6;
        py += (y_dir + drift_y) * 0.6;
    }
    (px, py)
}

/// One `TileRunner(type = -1)` dig from the group tables
/// (`WorldGen.cs:12228`/`:12246`/`:12264-12266`/`:12285`): the air dig from
/// the surface tile the sky scan found.
#[allow(clippy::too_many_arguments)]
fn dig_shaft(
    world: &mut World,
    rng: &mut Rng,
    x: i32,
    j: i32,
    strength: i32,
    steps: i32,
    speed_x: f64,
    speed_y: f64,
    no_y_change: bool,
    world_surface: f64,
) {
    tile_runner(
        world,
        rng,
        x,
        j,
        strength as f64,
        steps,
        -1,
        world_surface,
        &TileRunnerOpts {
            speed_x,
            speed_y,
            no_y_change,
            ..TileRunnerOpts::for_world(world)
        },
    );
}

/// `WorldGen.cs:12238`: the group-2 upper exclusion literal
/// `(double)Main.maxTilesX * 0.5700000000000001` — one ULP above `0.57`
/// (`0x3FE23D70A3D70A3E`, equal to `1.0 - 0.43`).
const SURFACE_CAVES_GROUP2_MID_HI: f64 = 0.5700000000000001;

/// The pass's column roll (`WorldGen.cs:12219-12223` and friends): the C#
/// rejection loop over the spawn middle and the beach margins, verbatim,
/// with one documented small-world guard — vanilla never generates worlds
/// narrower than 4200 tiles (where the beach window plus the middle
/// exclusion always leave rolls); a port test world (512) can make the
/// beach interval empty, and there the gate collapses to the middle
/// exclusion instead of spinning forever.
fn open_column(
    rng: &mut Rng,
    width: i32,
    mid_lo: f64,
    mid_hi: f64,
    left_beach_end: i32,
    right_beach_start: i32,
) -> i32 {
    let beach_gate = left_beach_end + 20 < right_beach_start - 20;
    let mut x = rng.range(0, width);
    while ((x as f64) > width as f64 * mid_lo && (x as f64) < width as f64 * mid_hi)
        || (beach_gate && (x < left_beach_end + 20 || x > right_beach_start - 20))
    {
        x = rng.range(0, width);
    }
    x
}

/// The sky scan (`:12224-12231` and friends): the first active tile down to
/// `GenVars.worldSurfaceHigh` — `None` when the column is open all the way,
/// and the C# skips the runner (and its draws) for that column.
fn first_active(world: &World, x: i32, scan_to: f64) -> Option<i32> {
    // `:12224` `for (int j = 0; (double)j < GenVars.worldSurfaceHigh; j++)`:
    // the comparison is on the DOUBLE, so a fractional `worldSurfaceHigh`
    // includes the row `floor(worldSurfaceHigh)` — `0..(int)scan_to` dropped
    // it on the deepest column.
    let mut j = 0;
    while (j as f64) < scan_to && j < world.height {
        if world.tile(x, j).is_some_and(|t| t.active()) {
            return Some(j);
        }
        j += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seeds::SeedFlags;
    use crate::worldgen::noise::Rng;

    /// DW-4.2: the tier flips consume exactly one `Next(2)` per pair in the
    /// C# order copper → iron → silver → gold (`WorldGen.cs:11301-11324`).
    #[test]
    fn the_tier_flips_draw_in_the_csharp_order() {
        let mut runner = Rng(0x5EED);
        let tiers = roll_tiers(&mut runner, SeedFlags::none());
        let mut replay = Rng(0x5EED);
        for (normal, alt, rolled) in [
            (7i32, TILE_TIN, tiers.copper),
            (6, TILE_LEAD, tiers.iron),
            (9, TILE_TUNGSTEN, tiers.silver),
            (8, TILE_PLATINUM, tiers.gold),
        ] {
            // The C# picks the *alternate* on `Next(2) == 0` (`:11301-11324` —
            // copper `:11301`, iron `:11307`, silver `:11313`, gold `:11319`) —
            // the pre-M5-ORES-1 pools had the polarity inverted.
            let pick = if replay.range(0, 2) == 0 {
                alt as i32
            } else {
                normal
            };
            assert_eq!(rolled, pick, "the pair {normal}/{alt}");
        }
        // Exactly four draws: the stream state matches the replay's.
        assert_eq!(runner.0, replay.0);
        // The hardmode trio keeps its un-rolled sentinel.
        assert_eq!(
            (tiers.cobalt, tiers.mythril, tiers.adamantite),
            (-1, -1, -1)
        );
    }

    /// M5-SEED-1: The Constant pins iron to tile 6 and gold to tile 8 —
    /// `(!dontStarve || drunk)` (`WorldGen.cs:11307`, `:11319`) gates both
    /// flips, so no lead 167 / platinum 169 rolls. The sweep needs several
    /// streams because a classic world rolls lead/platinum roughly a quarter
    /// of the time each; with the pin on it must never roll either.
    #[test]
    fn the_constant_pins_iron_and_gold() {
        let constant = SeedFlags::from(SeedFlags::DONT_STARVE);
        for seed in 1..=64u64 {
            let mut runner = Rng(seed);
            let tiers = roll_tiers(&mut runner, constant);
            assert_eq!(tiers.iron, TILE_IRON as i32, "seed {seed} iron pinned");
            assert_eq!(tiers.gold, TILE_GOLD as i32, "seed {seed} gold pinned");
        }
        // A classic world rolls the alternates freely (the control half: without
        // it the pinned assertions above would pass by never rolling anything).
        let alternates = (1..=64u64)
            .filter(|&seed| {
                let tiers = roll_tiers(&mut Rng(seed), SeedFlags::none());
                tiers.iron == TILE_LEAD as i32 || tiers.gold == TILE_PLATINUM as i32
            })
            .count();
        assert!(alternates > 0, "a classic world rolls lead/platinum");
    }

    /// M5-SEED-1: drunk lifts the pin — `!dontStarve || drunk` is true, so a
    /// drunken Constant rolls the alternates like any other world.
    #[test]
    fn a_drunken_constant_still_rolls_the_alternates() {
        let flags = SeedFlags::from(SeedFlags::DONT_STARVE | SeedFlags::DRUNK);
        let lead = (1..=512u64)
            .map(|seed| roll_tiers(&mut Rng(seed), flags))
            .filter(|t| t.iron == TILE_LEAD as i32)
            .count();
        assert!(lead > 0, "a drunken Constant rolls lead");
        let platinum = (1..=512u64)
            .map(|seed| roll_tiers(&mut Rng(seed), flags))
            .filter(|t| t.gold == TILE_PLATINUM as i32)
            .count();
        assert!(platinum > 0, "a drunken Constant rolls platinum");
    }

    /// DW-4.3: the band table equals the research §1.2 table
    /// (`WorldGen.cs:13460-13665`, the normal branch).
    #[test]
    fn the_band_table_matches_the_csharp_densities() {
        let layers = Layers {
            avg_surface: 250.0,
            world_surface: 285.0,
            rock_layer: 414.0,
            hell_top: 1030,
            surface_low: 220.0,
            surface_high: 260.0,
            rock_low: 238.0,
            rock_high: 282.0,
        };
        let tiers = SavedOreTiers::new();
        let table = band_table(&tiers, &layers, 4200, 1200, false);
        let expected: [(i32, f64, i32, i32, i32, i32, i32, i32); 12] = [
            (7, 6e-5, 220, 260, 3, 6, 2, 6),
            (7, 8e-5, 260, 282, 3, 7, 3, 7),
            (7, 2e-4, 238, 1200, 4, 9, 4, 8),
            (6, 3e-5, 220, 260, 3, 7, 2, 5),
            (6, 8e-5, 260, 282, 3, 6, 3, 6),
            (6, 2e-4, 238, 1200, 4, 9, 4, 8),
            (9, 2.6e-5, 260, 282, 3, 6, 3, 6),
            (9, 1.5e-4, 238, 1200, 4, 9, 4, 8),
            (8, 1.2e-4, 238, 1200, 4, 8, 4, 8),
            (9, 1.7e-4, 0, 220, 4, 9, 4, 8),
            (8, 1.2e-4, 0, 200, 4, 8, 4, 8),
            (22, 2.25e-5, 414, 1200, 3, 6, 4, 8),
        ];
        assert_eq!(table, expected);
        // The crimson flag swaps the evil band's kind.
        let crimson = band_table(&tiers, &layers, 4200, 1200, true);
        assert_eq!(crimson[11].0, 204);
        // The blob count is the truncated int area times the density.
        let area = (4200 * 1200) as f64;
        assert_eq!((area * 6e-5) as i32, 302);
        assert_eq!((area * 2.25e-5) as i32, 113);
    }
}

/// The `worldgen-caves` slice pins (`task/worldgen-caves`): the world's
/// caves and the copper/iron veins inside the C# depth/size ranges, on the
/// named per-pass streams.
mod worldgen_caves {
    use super::*;
    use crate::ores::ore_runner;
    use crate::UnifiedRandom;
    use crate::worldgen::world_hash::world_hash;
    use crate::worldgen::{TILE_COPPER, TILE_DIRT, TILE_STONE};
    use crate::worldgen::{generate, GenOptions};

    /// A flat synthetic canvas: dirt for the first 20 rows below the
    /// surface, stone below, everything active — the passes' playfield.
    fn flat_world(width: i32, height: i32, surface: i32) -> World {
        let mut w = World::new("worldgen-caves".into(), width, height);
        for x in 0..width {
            for y in surface..height {
                let i = w.index(x, y);
                w.tiles[i].kind = if y < surface + 20 { TILE_DIRT } else { TILE_STONE };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w
    }

    /// A synthetic `Layers` for the canvas: the GenVars quartet brackets the
    /// surface at the same distances a real terrain map produces.
    fn layers_for(surface: i32, height: i32) -> Layers {
        Layers {
            avg_surface: surface as f64,
            world_surface: surface as f64 + 5.0,
            rock_layer: (surface + 40) as f64,
            hell_top: height - 60,
            surface_low: (surface + 2) as f64,
            surface_high: (surface + 22) as f64,
            rock_low: (surface + 45) as f64,
            rock_high: (surface + 80) as f64,
        }
    }

    /// t1 — the world contract: the same seed generates byte-identical
    /// tiles (and the generated world carries the copper/iron tier veins).
    #[test]
    fn same_seed_same_tiles() {
        let opts = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        };
        let a = generate(&opts);
        let b = generate(&opts);
        assert_eq!(a.tiles.len(), b.tiles.len());
        for (ta, tb) in a.tiles.iter().zip(b.tiles.iter()) {
            assert_eq!(ta.kind, tb.kind);
            assert_eq!(ta.wall, tb.wall);
            assert_eq!(ta.flags, tb.flags);
            assert_eq!(ta.liquid, tb.liquid);
        }
        assert_eq!(world_hash(&a), world_hash(&b));
        // The copper/iron tier veins exist in the generated world.
        for tier in [a.ore_tiers.copper as u16, a.ore_tiers.iron as u16] {
            assert!(
                a.tiles.iter().any(|t| t.active() && t.kind == tier),
                "the tier vein {tier} is missing from the generated world"
            );
        }
    }

    /// t2 — the copper veins land inside the C# band depths
    /// (`WorldGen.cs:13462-13508`, the normal branch): the three bands roll
    /// their seed points inside `[worldSurfaceLow, worldSurfaceHigh)` at
    /// `6E-05`, `[worldSurfaceHigh, rockLayerHigh)` at `8E-05` and
    /// `[rockLayerLow, maxTilesY)` at `2E-04`; every placed tile stays
    /// within a walker's reach of its band.
    #[test]
    fn copper_depth_range() {
        let (w, h) = (420, 240);
        let surface = 60;
        let mut world = flat_world(w, h, surface);
        let layers = layers_for(surface, h);
        let mut rng = Rng(0x0CAFE);
        ores_and_shinies(&mut world, &mut rng, &layers, w, h, false);
        let copper = world.ore_tiers.copper as u16;
        let in_band = |lo: f64, hi: f64| -> bool {
            let lo = lo as i32;
            let hi = (hi as i32).min(h);
            (lo.max(0)..hi).any(|y| {
                (0..w).any(|x| world.tile(x, y).is_some_and(|t| t.active() && t.kind == copper))
            })
        };
        // Each band's depth window carries at least one vein tile.
        assert!(
            in_band(layers.surface_low, layers.surface_high),
            "no copper in the surface band"
        );
        assert!(
            in_band(layers.surface_high, layers.rock_high),
            "no copper in the mid band"
        );
        assert!(
            in_band(layers.rock_low, h as f64),
            "no copper in the deep band"
        );
        // And no copper above the surface band minus one walker's reach
        // (the deepest band 1 strength is 5, so the walk climbs ≤ ~8).
        let lo = layers.surface_low as i32;
        let shallowest = (0..w)
            .filter_map(|x| {
                (0..h).find(|&y| {
                    world.tile(x, y).is_some_and(|t| t.active() && t.kind == copper)
                })
            })
            .min();
        assert!(
            shallowest.unwrap_or(lo) >= lo - 10,
            "copper above the C# surface band: row {shallowest:?}"
        );
    }

    /// t3 — the vein size inside the C# walker's bounds: `OreRunner`
    /// (`WorldGen.cs:49307-49414`) steps a shrinking scan box
    /// `val ± strength · (left/steps) · 0.5` (`:49336-49341`), while the
    /// per-tile Manhattan disc test uses the unshrunk radius
    /// `strength · 0.5 · (1 + Next(-10, 11) · 0.015)` (`:49362`), so the
    /// copper/iron deep band's worst case (strength 8, steps 8) sums to
    /// ≈ 217 placed tiles.
    #[test]
    fn vein_size_bounds() {
        // The worst case: the deep band's upper corners.
        let mut world = flat_world(160, 120, 40);
        let mut rng = UnifiedRandom::new(1234);
        ore_runner(&mut world, 80, 70, 8, 8, TILE_COPPER, &mut rng);
        let placed = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_COPPER)
            .count();
        assert!(placed >= 10, "the max-parameter vein places {placed}");
        assert!(placed <= 220, "the C# walker bound: {placed} tiles");
        // The shallow band's smallest vein stays tiny.
        let mut world = flat_world(160, 120, 40);
        let mut rng = UnifiedRandom::new(1234);
        ore_runner(&mut world, 80, 70, 3, 2, TILE_COPPER, &mut rng);
        let small = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_COPPER)
            .count();
        assert!(small >= 1 && small <= 40, "the min-parameter vein: {small}");
    }

    /// W4-d107 — the remix branch's band deltas (`WorldGen.cs:13351-13397`):
    /// the silver/gold deep bands move to
    /// `[worldSurface, rockLayer)`, the closing evil band densifies to
    /// `4.25E-05` on the same shallow window; every other row keeps the
    /// normal branch's values (`:13252-13459` remix vs `:13460-13666` normal).
    #[test]
    fn w4_d107_the_remix_band_table_moves_the_deep_silver_gold_and_evil_windows() {
        let layers = layers_for(60, 240);
        let tiers = SavedOreTiers::new();
        let normal = band_table(&tiers, &layers, 4200, 240, false);
        let remix = remix_band_table(&tiers, &layers, 4200, 240, false);
        let ws = layers.world_surface as i32;
        let rl = layers.rock_layer as i32;
        // Bands 1-5 and the sky pair are identical rows; band 6 moved (A2-4).
        for i in [0, 1, 2, 3, 4, 5, 9, 10] {
            assert_eq!(remix[i], normal[i], "band {i} must match the normal branch");
        }
        // The shallow silver band (`:13351-13364`): [rockLayer - 100, height - 250).
        assert_eq!((remix[6].2, remix[6].3), (rl - 100, 240 - 250));
        assert_eq!(remix[6].1, 2.6e-5);
        // The silver deep band (`:13367-13380`): [worldSurface, rockLayer).
        assert_eq!((remix[7].2, remix[7].3), (ws, rl));
        assert_eq!(remix[7].1, 1.5e-4);
        // The gold deep band (`:13383-13396`): the same window.
        assert_eq!((remix[8].2, remix[8].3), (ws, rl));
        assert_eq!(remix[8].1, 1.2e-4);
        // The closing evil band (`:13445-13458`): denser, shallower.
        assert_eq!(remix[11].1, 4.25e-5);
        assert_eq!((remix[11].2, remix[11].3), (ws, rl));
        assert_eq!(remix[11].0, 22);
        let crimson = remix_band_table(&tiers, &layers, 4200, 240, true);
        assert_eq!(crimson[11].0, 204);
    }

    /// W4-d107 — the drunk per-blob re-roll pairs (`WorldGen.cs:13460-13665`):
    /// copper ×3, iron ×3, silver ×2, gold, sky silver, sky gold — normal on
    /// `Next(2) == 0`, alternate otherwise, one draw per blob before the
    /// placement quad.
    #[test]
    fn w4_d107_the_drunk_pairs_follow_the_band_order() {
        assert_eq!(
            DRUNK_TIER_PAIRS,
            [
                (7, 166),
                (7, 166),
                (7, 166),
                (6, 167),
                (6, 167),
                (6, 167),
                (9, 168),
                (9, 168),
                (8, 169),
                (9, 168),
                (8, 169),
            ]
        );
    }

    /// W4-d107 — a drunk world places BOTH tiers of a pair inside one band's
    /// window (the re-roll is live), keeps `world.ore_tiers` at the Reset
    /// roll, and grows both evil ores from the half-density split
    /// (`:13433-13443` remix, `:13640-13650` normal). The classic control on the same seed and stream
    /// start places only the rolled tier per band.
    #[test]
    fn w4_d107_the_drunk_world_mixes_tiers_and_splits_the_evil_band() {
        use crate::seeds::SeedFlags;
        let (w, h) = (420, 240);
        let surface = 60;
        let layers = layers_for(surface, h);
        // A1-1: pick a seed whose drunk band places both ore tiers and both
        // evil flavours, and whose classic control places only the rolled tier.
        let seed = (1u64..2000)
            .find(|&s| {
                let mut dw = flat_world(w, h, surface);
                dw.seeds = SeedFlags::from(SeedFlags::DRUNK);
                ores_and_shinies(&mut dw, &mut Rng(s), &layers, w, h, false);
                let c = dw.ore_tiers.copper as u16;
                let alt = if c == 7 { 166 } else { 7 };
                let dk = |kind: u16| dw.tiles.iter().filter(|t| t.active() && t.kind == kind).count();
                let drunk_ok = dk(c) > 0 && dk(alt) > 0 && dk(204) > 0 && dk(22) > 0;
                let mut cw = flat_world(w, h, surface);
                ores_and_shinies(&mut cw, &mut Rng(s), &layers, w, h, false);
                let cc = cw.ore_tiers.copper as u16;
                let calt = if cc == 7 { 166 } else { 7 };
                let ck = |kind: u16| cw.tiles.iter().filter(|t| t.active() && t.kind == kind).count();
                drunk_ok && ck(calt) == 0 && ck(204) == 0
            })
            .expect("a seed places both drunk tiers/flavours and a clean classic control");
        // Stand the fixture where the real pipeline does: `Reset` publishes
        // the rolled `SavedOreTiers` (WorldFile.cs:1388-1391), and only the
        // per-blob `GenVars.X` re-rolls may change afterwards.
        let mut replay = Rng(seed);
        let reset = roll_tiers(&mut replay, SeedFlags::from(SeedFlags::DRUNK));
        let mut drunk_world = flat_world(w, h, surface);
        drunk_world.seeds = SeedFlags::from(SeedFlags::DRUNK);
        drunk_world.ore_tiers = reset;
        let mut rng = Rng(seed);
        ores_and_shinies(&mut drunk_world, &mut rng, &layers, w, h, false);
        let copper = drunk_world.ore_tiers.copper as u16;
        let alt_copper = if copper == 7 { 166 } else { 7 };
        let kinds = |world: &World, kind: u16| {
            world.tiles.iter().filter(|t| t.active() && t.kind == kind).count()
        };
        assert!(kinds(&drunk_world, copper) > 0, "the normal tier places");
        assert!(
            kinds(&drunk_world, alt_copper) > 0,
            "the drunk re-roll places the alternate tier too"
        );
        // The drunk evil split places both flavours regardless of crimson.
        assert!(kinds(&drunk_world, 204) > 0, "the drunk crimtane half-band");
        assert!(kinds(&drunk_world, 22) > 0, "the drunk demonite half-band");
        // The saved tiers keep the Reset roll (the C# re-rolls GenVars.X,
        // not SavedOreTiers.X — WorldFile.cs:1388-1391): the pass must not
        // have written `ore_tiers` back.
        assert_eq!(drunk_world.ore_tiers.copper, reset.copper);
        assert_eq!(drunk_world.ore_tiers.iron, reset.iron);
        // The classic control: no alternate copper, no split flavours on the
        // same canvas and stream start (the corruption world's evil band is
        // demonite-only).
        let mut classic = flat_world(w, h, surface);
        let mut rng = Rng(seed);
        ores_and_shinies(&mut classic, &mut rng, &layers, w, h, false);
        let classic_copper = classic.ore_tiers.copper as u16;
        let classic_alt = if classic_copper == 7 { 166 } else { 7 };
        assert_eq!(kinds(&classic, classic_alt), 0, "classic places one tier");
        assert_eq!(kinds(&classic, 204), 0, "classic corruption: no crimtane");
    }

    /// W4-d107 — the sky-band gate (`WorldGen.cs:13606`): under
    /// `SecretSeed.noSurface` (or `surfaceIsInSpace`) the two sky silver/gold
    /// bands draw NOTHING — the whole pass's stream lands exactly where the
    /// ten-band pass leaves it, while a classic world draws on. Observable
    /// via the shared stream state after the bands (the gem/hellstone tails
    /// draw equally in both, so the state delta is the skipped bands').
    #[test]
    fn w4_d107_no_surface_skips_the_sky_bands_whole() {
        use crate::seeds::MicroSeedFlags;
        let (w, h) = (420, 240);
        let surface = 60;
        let layers = layers_for(surface, h);
        let run = |micro: MicroSeedFlags| {
            // The terrain starts 20 rows above `surface_low` so the sky
            // bands have solid cells to convert (the runner only replaces
            // active tiles; a flat surface at `surface_low` leaves the
            // whole band in air).
            let mut world = flat_world(w, h, surface - 20);
            world.micro_seeds = micro;
            let mut rng = Rng(0x5151);
            ores_and_shinies(&mut world, &mut rng, &layers, w, h, false);
            (world, rng)
        };
        let (classic, classic_rng) = run(MicroSeedFlags::none());
        let (no_surface, ns_rng) =
            run(MicroSeedFlags::from_sum(MicroSeedFlags::NO_SURFACE));
        assert_ne!(
            classic_rng.0, ns_rng.0,
            "the skipped sky bands must not draw on the noSurface world"
        );
        // The sky window [0, surface_low) carries silver/gold in the classic
        // world; the noSurface world has none. The bands run over the top
        // solid rows too (the runner only converts active tiles), so the
        // window is the band's own [0, surface_low) — not a row band above
        // the terrain.
        let sky_kinds = |world: &World| {
            (0..(layers.surface_low as i32))
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    world
                        .tile(x, y)
                        .is_some_and(|t| t.active() && matches!(t.kind, 9 | 168 | 8 | 169))
                })
                .count()
        };
        assert!(sky_kinds(&classic) > 0, "the classic sky bands place ore");
        assert_eq!(sky_kinds(&no_surface), 0, "noSurface skips the sky bands");
        // surfaceIsInSpace gates the same two bands (`:13606`'s second term).
        let (space, space_rng) =
            run(MicroSeedFlags::from_sum(MicroSeedFlags::SURFACE_IS_IN_SPACE));
        assert_eq!(sky_kinds(&space), 0);
        assert_eq!(space_rng.0, ns_rng.0, "both gates skip the same draws");
    }

    /// t4 — the SurfaceCaves passages open the surface: the C# scan starts
    /// every runner at the first active tile from the sky
    /// (`WorldGen.cs:12224-12231`), so each passage's mouth is the surface
    /// itself. The canvas is the vanilla small world's 4200-tile width —
    /// the group counts (`maxTilesX * 0.002` and friends) round to zero on
    /// anything narrower. Pinned for the fixed pass seed on the flat
    /// canvas.
    #[test]
    fn caves_connected() {
        let (w, h) = (4200, 400);
        let surface = 60;
        let mut world = flat_world(w, h, surface);
        let layers = layers_for(surface, h);
        let mut rng = Rng(0xCAFE);
        surface_caves(&mut world, &mut rng, &layers, 0, w);
        // An opening: a column whose first active tile moved below the flat
        // surface row; a passage: the mouth's air run keeps descending into
        // the ground (the C# walker carries speed Y 1.0 down from the
        // surface, so the centre columns trench).
        let mut openings = 0;
        let mut passable = 0;
        let mut first: Option<(i32, i32)> = None;
        for x in 0..w {
            let mut y = 0;
            while y < h && world.tile(x, y).is_some_and(|t| !t.active()) {
                y += 1;
            }
            if y <= surface {
                continue;
            }
            openings += 1;
            let air_run = (y..(y + 6).min(h))
                .filter(|&yy| world.tile(x, yy).is_some_and(|t| !t.active()))
                .count();
            if air_run >= 3 {
                passable += 1;
                if first.is_none() {
                    first = Some((x, y));
                }
            }
        }
        assert!(openings >= 1, "no surface openings ({openings})");
        assert!(
            passable >= 1,
            "openings {openings} but none descends into the ground"
        );
        let (ox, oy) = first.unwrap();
        assert!(
            oy > surface,
            "the pinned passage at ({ox},{oy}) is not a surface breach"
        );
    }

    /// W4-d107 — the SurfaceCaves remix triple (`WorldGen.cs:12210-12215`):
    /// groups 1-3 run `count * 3` runners; group 4 does not. Observable on
    /// the stream state — a remix world draws strictly more than the classic
    /// one on the same seed (the extra column rolls + runner ledgers), and
    /// the world hash moves.
    #[test]
    fn w4_d107_the_remix_seed_triples_the_first_three_groups() {
        use crate::seeds::SeedFlags;
        let (w, h) = (4200, 400);
        let surface = 60;
        let layers = layers_for(surface, h);
        let run = |flags: SeedFlags| {
            let mut world = flat_world(w, h, surface);
            world.seeds = flags;
            let mut rng = Rng(0xCAFE);
            surface_caves(&mut world, &mut rng, &layers, 0, w);
            (world_hash(&world), rng)
        };
        let (classic_hash, classic_rng) = run(SeedFlags::none());
        let (remix_hash, remix_rng) = run(SeedFlags::from(SeedFlags::REMIX));
        assert_ne!(
            classic_rng.0, remix_rng.0,
            "the tripled groups draw more than the classic ledger"
        );
        assert_ne!(classic_hash, remix_hash, "the extra digs move the world");
    }

    /// A2-1: the Tunnels pass places `(int)(4200 * 0.0015) = 6` tunnel slots
    /// on the vanilla small-world width, records their anchor columns, and
    /// replays deterministically.
    #[test]
    fn a2_1_tunnels_places_the_six_small_world_slots() {
        let (w, h) = (4200, 400);
        let surface = 60;
        let layers = layers_for(surface, h);
        let run = |seed: u64| {
            let mut world = flat_world(w, h, surface);
            let mut rng = Rng(seed);
            let (tx, n) = tunnels(&mut world, &mut rng, &layers);
            (world, tx, n, rng)
        };
        let (world_a, tx, n, rng_a) = run(0xCAFE);
        let (world_b, tx_b, n_b, rng_b) = run(0xCAFE);
        assert_eq!(n, 6, "(int)(4200 * 0.0015)");
        assert_eq!(n_b, 6);
        assert_eq!(tx, tx_b, "the anchor columns replay");
        assert_eq!(world_a.tiles, world_b.tiles, "a == b");
        assert_eq!(rng_a.0, rng_b.0, "the draw ledger replays");
        for &x in &tx {
            assert!((0..w).contains(&x), "anchor {x} inside the world");
        }
        assert_eq!(n as usize, tx.len());
    }

    /// `:12224`: the `(double)j < worldSurfaceHigh` scan includes the row
    /// `floor(worldSurfaceHigh)` when the anchor is fractional; the old
    /// `0..(int)scan_to` dropped it on the deepest column.
    #[test]
    fn a_caves_p3_first_active_uses_the_double_bound() {
        let (w, h) = (200, 400);
        let mut world = World::new("c".into(), w, h);
        let i = world.index(100, 260);
        world.tiles[i].kind = TILE_STONE;
        world.tiles[i].flags |= FLAG_ACTIVE;
        assert_eq!(first_active(&world, 100, 260.5), Some(260));
        assert_eq!(first_active(&world, 100, 261.0), Some(260));
        // The exact-integer bound still excludes row 260 (`j < 260.0`).
        assert_eq!(first_active(&world, 100, 260.0), None);
        assert_eq!(first_active(&world, 100, 259.9), None);
    }

    /// `:13254`: the remix branch's band-0 count is the f32 product; every
    /// other band is the f64 one.
    #[test]
    fn a_caves_p3_the_remix_band_zero_count_is_float() {
        // The vanilla small world: 302 either way.
        assert_eq!(band_blob_count(4200, 1200, 6e-5, true, 0), 302);
        assert_eq!(band_blob_count(4200, 1200, 6e-5, false, 0), 302);
        // Band 1 is always the f64 form.
        assert_eq!(band_blob_count(4200, 1200, 8e-5, true, 1), 403);
        // An area above 2^24 loses a unit to the f32 cast (2^24 + 1 →
        // 2^24); the f64 arm keeps it.
        assert_eq!(band_blob_count(16_777_217, 1, 1.0, true, 0), 16_777_216);
        assert_eq!(band_blob_count(16_777_217, 1, 1.0, false, 0), 16_777_217);
    }

    /// `WorldGen.cs:12238`: the group-2 exclusion upper literal is
    /// `0.5700000000000001` (one ULP above `0.57`, equal to `1.0 - 0.43`).
    /// The first column at `width * 0.57` is 2394 / 3648 / 4788 for the
    /// three vanilla widths; the old `0.57` literal accepted it on all three
    /// (4200*0.57 = 2394.0, 6400*0.57 = 3647.9999999999995, 8400*0.57 =
    /// 4788.0), while the C# literal re-rolls it on all three.
    #[test]
    fn surface_caves_group2_mid_hi_is_the_csharp_ulp_literal() {
        assert_eq!(SURFACE_CAVES_GROUP2_MID_HI.to_bits(), 0x3FE2_3D70_A3D7_0A3E);
        assert_eq!(SURFACE_CAVES_GROUP2_MID_HI, 1.0 - 0.43);
        for (w, boundary) in [(4200, 2394), (6400, 3648), (8400, 4788)] {
            assert!(!((boundary as f64) < w as f64 * 0.57), "width {w} (old)");
            assert!(
                (boundary as f64) < w as f64 * SURFACE_CAVES_GROUP2_MID_HI,
                "width {w} (C#)"
            );
        }
    }

    /// Port-only guard (NOT a C# contract): C# Tunnels (`WorldGen.cs:11794-11806`)
    /// increments `j` with no height bound, so an all-air column throws
    /// `IndexOutOfRangeException` on `Main.tile[num2, j]` and aborts the pass.
    /// Rust deliberately skips the tunnel SLOT and keeps going (caves.rs:109-115):
    /// every slot still spends its `Next(450, width-450)` column draw (the old
    /// code returned from the whole pass on the first). Deliberate deviation,
    /// recorded in docs/ANALYSIS.md.
    #[test]
    fn a_caves_p3_the_open_bottom_skips_one_slot_not_the_pass() {
        let (w, h) = (4200, 400);
        let mut world = World::new("c".into(), w, h); // all air
        let layers = layers_for(60, h);
        let mut rng = Rng(0xF00D);
        let mut mirror = Rng(0xF00D);
        let slots = (w as f64 * 0.0015) as i32;
        let mid_lo = w as f64 * 0.4;
        let mid_hi = w as f64 * 0.6;
        for _ in 0..slots {
            loop {
                let x = mirror.range(450, w - 450);
                if !((x as f64) > mid_lo && (x as f64) < mid_hi) {
                    break;
                }
            }
        }
        let (tx, n) = tunnels(&mut world, &mut rng, &layers);
        assert_eq!((n, tx.len()), (0, 0), "the open column places nothing");
        assert_eq!(rng.0, mirror.0, "all {slots} slots drew their column");
    }

    /// A2-1 gate: `noSurface` / `surfaceIsDesert` skip the Tunnels pass before
    /// any draw (`WorldGen.cs:11756`).
    #[test]
    fn a2_1_tunnels_seed_gates_draw_nothing() {
        use crate::seeds::MicroSeedFlags;
        let (w, h) = (4200, 400);
        let mut world = flat_world(w, h, 60);
        world.micro_seeds = MicroSeedFlags::from_sum(MicroSeedFlags::NO_SURFACE);
        let layers = layers_for(60, h);
        let mut rng = Rng(0xCAFE);
        let before = rng.0.clone();
        let (tx, n) = tunnels(&mut world, &mut rng, &layers);
        assert_eq!((n, tx.len()), (0, 0));
        assert_eq!(rng.0, before, "the gate draws nothing");
    }

    /// Review P2: a 667..899-wide world would invert the C# `Next(450,
    /// width-450)` band (`UnifiedRandom::next_range` asserts `min <= max`).
    /// The guard makes the pass a meaningful no-op (empty ledger, no draws,
    /// no tiles changed).
    #[test]
    fn a_caves_p1_small_width_guard_is_a_no_op() {
        let (w, h) = (800, 400);
        let surface = 60;
        let mut world = flat_world(w, h, surface);
        let layers = layers_for(surface, h);
        let mut rng = Rng(0xCAFE);
        let before = rng.0.clone();
        let tiles_before = world.tiles.clone();
        let (tx, n) = tunnels(&mut world, &mut rng, &layers);
        assert_eq!((n, tx.len()), (0, 0), "no legal anchor on width 800");
        assert_eq!(rng.0, before, "the guard draws nothing");
        assert_eq!(world.tiles, tiles_before, "the world is untouched");
    }

    /// A2-3: the hellstone count is `(int)(4200*1200*0.0008) = 4032` and the
    /// blob window is `[maxTilesY-140, maxTilesY)` (`WorldGen.cs:13867-13870`).
    #[test]
    fn a2_3_hellstone_count_window_and_replay() {
        assert_eq!(((4200 * 1200) as f64 * 0.0008) as i32, 4032);
        let (w, h) = (420, 240);
        let surface = 60;
        let layers = layers_for(surface, h);
        let run = |seed: u64| {
            let mut world = flat_world(w, h, surface);
            let mut rng = Rng(seed);
            hellstone(&mut world, &mut rng, layers.world_surface);
            (world, rng)
        };
        let (a, ra) = run(0x58);
        let (b, rb) = run(0x58);
        assert_eq!(a.tiles, b.tiles, "a == b");
        assert_eq!(ra.0, rb.0, "the draw ledger replays");
        assert_eq!(
            ((w * h) as f64 * 0.0008) as i32,
            80,
            "the scaled-down count"
        );
        let placed: Vec<(i32, i32)> = (0..w)
            .flat_map(|x| (0..h).map(move |y| (x, y)))
            .filter(|&(x, y)| {
                a.tile(x, y)
                    .is_some_and(|t| t.active() && t.kind == TILE_HELLSTONE)
            })
            .collect();
        assert!(!placed.is_empty(), "hellstone is placed");
        // The seed points are in `[h-140, h)`; a TileRunner's walk can reach
        // ~20 rows above its seed, never near the surface.
        assert!(
            placed.iter().all(|&(_, y)| y >= h - 170),
            "every blob stays in the underworld band"
        );
    }

    /// A9-1: `Caverer` (`WorldGen.cs:80412-80521`) opens a stone pocket and
    /// replays for a seed.
    #[test]
    fn a9_1_caverer_carves_and_replays() {
        let run = |seed: u64| {
            let mut world = flat_world(600, 600, 40);
            let mut rng = Rng(seed);
            caverer(&mut world, &mut rng, 200, 400, 45.0);
            (world, rng)
        };
        let (a, ra) = run(0xCA7E);
        let (b, rb) = run(0xCA7E);
        assert_eq!(a.tiles, b.tiles, "a == b");
        assert_eq!(ra.0, rb.0, "the draw ledger replays");
        let carved = (0..600)
            .flat_map(|x| (100..600).map(move |y| (x, y)))
            .filter(|&(x, y)| a.tile(x, y).is_some_and(|t| !t.active()))
            .count();
        assert!(carved > 50, "the caverer opens a pocket ({carved})");
    }

    /// W4-d107 — the SurfaceCaves noSurface gate (`WorldGen.cs:12204`): the
    /// whole pass returns before any draw — the stream state is untouched
    /// and the canvas stays flat.
    #[test]
    fn w4_d107_no_surface_skips_the_whole_pass() {
        use crate::seeds::MicroSeedFlags;
        let (w, h) = (4200, 400);
        let surface = 60;
        let layers = layers_for(surface, h);
        let mut world = flat_world(w, h, surface);
        world.micro_seeds = MicroSeedFlags::from_sum(MicroSeedFlags::NO_SURFACE);
        let mut rng = Rng(0xCAFE);
        let before = rng.0.clone();
        surface_caves(&mut world, &mut rng, &layers, 0, w);
        assert_eq!(rng.0, before, "noSurface draws nothing");
        // Every column still opens at the flat surface row — no passage.
        for x in 0..w {
            assert!(
                world.tile(x, surface).is_some_and(|t| t.active()),
                "column {x} was dug despite noSurface"
            );
        }
    }
}
