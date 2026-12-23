//! The surface height map and the terrain fill.
//!
//! [`surface_height_map`] shapes the per-column surface row (hills, the spawn
//! plateau, desert dunes and the ocean beach ramps);
//! [`fill_terrain`] paints the dirt/sand/stone/ash columns under it and derives
//! the `world_surface` / `rock_layer` anchors from `TerrainPass.ApplyPass`.
//!
//! M5-SEED-2: [`fill_terrain`] carries the `surfaceIsInSpace` fill headroom
//! (`FillColumn(i, num3 - H * 0.08, num4)`, `TerrainPass.cs:190-194`) and the
//! world-aware [`surface_height_map_for_world`] carries the `noSurface` flat
//! map and the `surfaceIsInSpace` band ceiling (`num11 = 0.2199999988079071`,
//! `TerrainPass.cs:117-122`); the flag-free [`surface_height_map`] stays the
//! classic 0.26 band.

use super::noise::Noise;
use super::{
    TILE_ASH, TILE_DIRT, TILE_HARDENED_SAND, TILE_SAND, TILE_SANDSTONE, TILE_STONE, WALL_DIRT,
    WALL_SANDSTONE, WALL_STONE,
};
use crate::seeds::{MicroSeedFlags, SeedFlags};
use crate::tile::{Tile, FLAG_ACTIVE};
use crate::world::World;

/// `WallID.HardenedSand` (`WallID.cs:501`, also `WallID.Sets.HardenedSand`
/// `:23`) — the hardened-sand wall the desert band pre-lays (the port's
/// baseline wall, `cave_walls.rs::BASELINE_WALLS`).
const WALL_HARDENED_SAND: u16 = 216;

/// `TerrainPass.cs:81` (`num3 = 25.0`): the `SecretSeed.noSurface` flat
/// surface row and the overwritten `Main.worldSurface` (`:207-210`).
const NO_SURFACE_TOP: i32 = 25;

/// Everything the surface-height pass computes that the later passes consume.
#[derive(Clone)]
pub(crate) struct SurfaceMap {
    /// Per-column surface row (`TerrainPass.cs` height map).
    pub(crate) heights: Vec<i32>,
    /// The centre column (`width / 2`). W4-g38 C4: the faithful Spawn Point
    /// pass computes its own centre, so no step reads this field anymore —
    /// kept for the height-map's own layout maths (the desert anchors).
    #[allow(dead_code)]
    pub(crate) spawn_center: i32,
    pub(crate) desert_enabled: bool,
    pub(crate) desert_start: i32,
    pub(crate) desert_end: i32,
    /// Legacy compact-lake fixture fields: read only by the test-only
    /// `liquids::place_liquids` carve (the live `Lakes` pass `pass_lakes`
    /// anchors on `GenVars`, not the `SurfaceMap`; `terrain.rs` no longer
    /// flattens a deterministic lake span).
    #[allow(dead_code)]
    pub(crate) lake_center: i32,
    #[allow(dead_code)]
    pub(crate) lake_half: i32,
    #[allow(dead_code)]
    pub(crate) lake_level: i32,
    /// The vanilla beach GenVars (`GenVars.cs:90-92`): the inland end of the
    /// left beach and the inland start of the right one, drawn in `Reset`
    /// (`WorldGen.cs:11415-11440`) — the port draws them at the head of the
    /// terrain step (the first consumer) and every beach consumer reads them
    /// from here.
    pub(crate) left_beach_end: i32,
    pub(crate) right_beach_start: i32,
    pub(crate) sea_level: i32,
}

/// Layer anchors derived from the finished surface: `world_surface`/`rock_layer`
/// land on the world, the rest scopes the cave, ore and lava passes.
#[derive(Clone, Copy)]
pub(crate) struct Layers {
    pub(crate) avg_surface: f64,
    pub(crate) world_surface: f64,
    pub(crate) rock_layer: f64,
    pub(crate) hell_top: i32,
    /// The `GenVars` surface/rock quartet the ore bands key on
    /// (`TerrainPass.cs:230-234`): min/max of the per-column surface and of the
    /// per-column rock start, both raw.
    ///
    /// The C# ≥ 20 recentering (`TerrainPass.cs:217-228`) is deliberately not
    /// applied: it guards a degenerate case (`num7 < num6 + 20`). The model's
    /// rock line now sits the full C# `num4` distance below the surface
    /// (`TerrainPass.cs:64-65`, 0.06-0.35 H), so `rock_low` lands far below
    /// `surface_high + 20` on every supported size and the guard would not
    /// fire — the normal-world case, where the raw quartet reproduces the band
    /// geometry (ANALYSIS "OresAndShinies fidelity (M5-ORES-1)").
    pub(crate) surface_low: f64,
    pub(crate) surface_high: f64,
    pub(crate) rock_low: f64,
    pub(crate) rock_high: f64,
}

/// Shapes the per-column surface row before any tile is painted. The beach
/// ends come from the Reset draws (`WorldGen.cs:11415-11440`, via the terrain
/// step's GenVars).
///
/// This is the flag-free classic entry (`pipeline.rs::step_terrain_height_map`
/// calls [`surface_height_map_for_world`]): the band ceiling is `0.26 H`.
/// [`surface_height_map_for_world`] adds the `MicroSeedFlags::NO_SURFACE` arm
/// (`c3418`) and the `MicroSeedFlags::SURFACE_IS_IN_SPACE` ceiling
/// (`TerrainPass.cs:119-122`: `num11 = 0.2199999988079071`; c3417).
pub(crate) fn surface_height_map(
    width: i32,
    height: i32,
    noise: &Noise,
    left_beach_end: i32,
    right_beach_start: i32,
    // `TerrainPass.cs:58` `configuration.Get<int>("FlatBeachPadding")`: the
    // beach band (and its feature suppression, `:87`/`:134-137`) starts
    // `padding` columns further inland than the raw `GenVars` anchors.
    flat_beach_padding: i32,
) -> SurfaceMap {
    surface_height_map_impl(
        width,
        height,
        noise,
        left_beach_end,
        right_beach_start,
        flat_beach_padding,
        false,
        false,
        false,
    )
}

/// [`surface_height_map`] with the world's `MicroSeedFlags::NO_SURFACE`
/// (`SecretSeed.noSurface`, `TerrainPass.cs:79-84, 113-148, 190-195`): a flat
/// `heights[x] = 25` for every column — no fbm hills, desert dunes or beach
/// ramps. The C# `num3 = 25.0` holds for the whole walk
/// (`:113-116` skips `GenerateWorldSurfaceOffset`, `:132-148` skips the band
/// clamp) and `FillColumn(i, 25, num4)` (`:195`) fills from row 25;
/// `Main.worldSurface = 25.0` (`:207-210`).
///
/// It also carries the `surfaceIsInSpace` band ceiling (c3417,
/// `TerrainPass.cs:119-122, 143-147`): `num11 = 0.2199999988079071`, so the
/// per-column clamp cuts the height map at `H * 0.2199999988079071`, not
/// `0.26 H`. `noSurface` takes precedence (its early return above skips the
/// band clamp in the C# too, `:132`).
pub(crate) fn surface_height_map_for_world(
    world: &World,
    width: i32,
    height: i32,
    noise: &Noise,
    left_beach_end: i32,
    right_beach_start: i32,
    flat_beach_padding: i32,
) -> SurfaceMap {
    surface_height_map_impl(
        width,
        height,
        noise,
        left_beach_end,
        right_beach_start,
        flat_beach_padding,
        world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE),
        world.micro_seeds.contains(MicroSeedFlags::SURFACE_IS_IN_SPACE),
        world.seeds.contains(SeedFlags::DRUNK),
    )
}

/// `TerrainPass.cs:117-131, 136-147`: the classic `[num10 H, num11 H]` clamp
/// band in the C# `double` arithmetic (f64), truncated like `FillColumn`'s
/// `(int)worldSurface`. `surfaceIsInSpace` takes the ceiling precedence over
/// `drunkWorldGen` (`:119-127`); `GetWorldSize() == 0` (`maxTilesX <= 4200`,
/// `WorldGen.cs:6507-6510`) raises the floor by `0.02` (`:128-131`).
fn surface_band(width: i32, height: i32, drunk: bool, surface_is_in_space: bool) -> (i32, i32) {
    let mut band_floor: f64 = if drunk { 0.15 } else { 0.17 };
    let band_ceiling: f64 = if surface_is_in_space {
        0.2199999988079071
    } else if drunk {
        0.28
    } else {
        0.26
    };
    if width <= 4200 {
        band_floor += 0.02;
    }
    (
        (height as f64 * band_floor) as i32,
        (height as f64 * band_ceiling) as i32,
    )
}

fn surface_height_map_impl(
    width: i32,
    height: i32,
    noise: &Noise,
    left_beach_end: i32,
    right_beach_start: i32,
    flat_beach_padding: i32,
    no_surface: bool,
    surface_is_in_space: bool,
    drunk: bool,
) -> SurfaceMap {
    let spawn_center = width / 2;
    let sea_level = height * 21 / 100;
    if no_surface {
        // `TerrainPass.cs:79-84, 190-195`: `num3 = 25.0`, `num4 = maxTilesY *
        // 0.4 * Next(90,110) * 0.01` (clamped per column into [num3 + 0.35 H,
        // num3 + 0.45 H] at `:153-163`); the fill reads that rock line in
        // `fill_terrain`'s `no_surface` arm. Skips the fbm features, the
        // desert dunes and the beach ramps.
        return SurfaceMap {
            heights: vec![NO_SURFACE_TOP; width as usize],
            spawn_center,
            desert_enabled: false,
            desert_start: 0,
            desert_end: 0,
            lake_center: spawn_center,
            lake_half: 0,
            lake_level: NO_SURFACE_TOP,
            left_beach_end,
            right_beach_start,
            sea_level,
        };
    }
    // --- surface height map -------------------------------------------------
    // `TerrainPass.cs:62-63`: the C# seeds `num3 = H * 0.3 *
    // Next(90,110) * 0.005` — 0.135 H..0.164 H — and the per-column band clamp
    // right after (`:117-147`) lifts it to `num10 * H` (0.17 H, +0.02 on a
    // small world: `GetWorldSize() == 0` ⇒ `maxTilesX <= 4200`,
    // `WorldGen.cs:6507-6510`). The seeded value is dead under that clamp, so
    // the base row is the band floor directly and no RNG draw is added (the
    // classic stream stays byte-identical). The band is `[num10 H, num11 H]`:
    // `num10 = 0.17`, `num11 = 0.26` (`TerrainPass.cs:117-118`); under
    // `surfaceIsInSpace` `num11 = 0.2199999988079071` (`:119-122`), else under
    // `drunkWorldGen` `num10 = 0.15`, `num11 = 0.28` (`:123-127`); a small
    // world (`GetWorldSize() == 0` ⇒ `maxTilesX <= 4200`, `:128-131`) adds
    // `0.02` to `num10`. Applied by the clamp at `:143-147` (c3417). The old
    // flat 0.30 H base sat *below* every row the C# can produce (audit
    // a01-s01-1).
    let (band_low, band_high) = surface_band(width, height, drunk, surface_is_in_space);
    let avg = band_low as f32;
    // An inland desert west of spawn (small worlds skip it). The band is kept clear
    // of the spawn plateau.
    let desert_half = 170;
    let desert_center = spawn_center - 380;
    let desert_enabled = width >= 2000;
    let desert_start = if desert_enabled {
        (desert_center - desert_half).max(200)
    } else {
        0
    };
    let desert_end = if desert_enabled {
        (desert_center + desert_half).min(spawn_center - 120)
    } else {
        0
    };
    let mut surface = vec![0i32; width as usize];
    for x in 0..width {
        let fx = x as f32;
        // Large rolling hills plus small roughness.
        let hills = noise.fbm(fx * 0.0028, 11.0, 4, 0.5);
        let detail = noise.fbm(fx * 0.018, 71.0, 3, 0.5);
        let mut h = avg + hills * 42.0 + detail * 5.0;
        // Gentle spawn plateau so the player starts on flat ground.
        let dist = (x - spawn_center).abs() as f32;
        if dist < 45.0 {
            let t = 1.0 - dist / 45.0;
            h = h * (1.0 - t * 0.7) + avg * t * 0.7;
        }
        surface[x as usize] = (h.round() as i32).clamp(band_low, band_high);
    }
    // Flatten the desert into smooth dunes so it reads differently from the forest.
    if desert_enabled {
        for x in (desert_start - 30)..(desert_end + 30) {
            if x < 0 || x >= width {
                continue;
            }
            let d = (x - desert_center).abs();
            let blend = if d <= desert_half {
                1.0
            } else {
                1.0 - (d - desert_half) as f32 / 30.0
            };
            let dune =
                avg + (x as f32 * 0.045).sin() * 5.0 + noise.value(x as f32 * 0.02, 9.0) * 4.0;
            surface[x as usize] = (surface[x as usize] as f32 * (1.0 - blend)
                + dune.clamp(band_low as f32, band_high as f32) * blend)
                .round() as i32;
        }
    }
    // Limit adjacent height differences to one tile so the whole surface can be
    // expressed with slope tiles instead of vertical stair-steps.
    for _ in 0..3 {
        for x in 1..width as usize {
            let prev = surface[x - 1];
            surface[x] = surface[x].clamp(prev - 1, prev + 1);
        }
        for x in (0..width as usize - 1).rev() {
            let next = surface[x + 1];
            surface[x] = surface[x].clamp(next - 1, next + 1);
        }
    }

    // Ocean beaches at both edges: the vanilla flat shelf. `TerrainPass`
    // clamps the near-beach surface band (`TerrainPass.cs:134-137`) to
    // `[num10 * H, num9]` with `num9 = 0.23 * H` (`:85`) and suppresses the
    // feature walk across it (`:87`'s `num2 = leftBeachEnd + FlatBeachPadding`)
    // and `Beaches` later carves the ocean prism below it
    // (`WorldGen.cs:14888+`), anchoring the water line to the live surface.
    // The model keeps its own interior curve, so the shelf is held flat at the
    // C# beach band's midpoint (0.21 H — inside the `[0.19 H, 0.23 H]` beach
    // band) and blended out over 30 columns (deviation: compact interior,
    // vanilla shelf structure — ANALYSIS "Ocean passes fidelity (M5-OCEAN)").
    // The `FlatBeachPadding` inset of the band (`TerrainPass.cs:58`, `:87`'s
    // `num2 = leftBeachEnd + num`, `:134-137`'s `i < leftBeachEnd + num ||
    // i > rightBeachStart - num`): the shelf (standing in for the feature
    // suppression too) starts `padding` columns inland of the raw anchors.
    // a01-s01-4: the padding now rides the pass config through
    // `pipeline.rs::step_terrain_height_map`.
    let left_shelf_end = (left_beach_end + flat_beach_padding).min(width - 1);
    let right_shelf_start = (right_beach_start - flat_beach_padding).max(left_shelf_end + 1);
    let right_beach_end = width - right_shelf_start;
    let shelf = |d: i32, beach_end: i32| -> f32 {
        if d < beach_end {
            1.0
        } else {
            (((beach_end + 30) - d) as f32 / 30.0).clamp(0.0, 1.0)
        }
    };
    for x in 0..(left_shelf_end + 30).min(width) {
        let k = shelf(x, left_shelf_end);
        surface[x as usize] = (surface[x as usize] as f32 * (1.0 - k) + sea_level as f32 * k)
            .round() as i32;
    }
    for x in (width - (right_beach_end + 30)).max(0)..width {
        let d = width - 1 - x;
        let k = shelf(d, right_beach_end);
        surface[x as usize] = (surface[x as usize] as f32 * (1.0 - k) + sea_level as f32 * k)
            .round() as i32;
    }

    SurfaceMap {
        heights: surface,
        spawn_center,
        desert_enabled,
        desert_start,
        desert_end,
        lake_center: 0,
        lake_half: 0,
        lake_level: 0,
        left_beach_end,
        right_beach_start,
        sea_level,
    }
}

/// Paints the terrain columns under the surface row and derives the layer anchors.
pub(crate) fn fill_terrain(
    world: &mut World,
    width: i32,
    height: i32,
    noise: &Noise,
    map: &SurfaceMap,
) -> Layers {
    // --- terrain fill -------------------------------------------------------
    let surface = &map.heights;
    let left_beach_end = map.left_beach_end;
    let _right_beach_start = map.right_beach_start;
    let desert_enabled = map.desert_enabled;
    let desert_start = map.desert_start;
    let desert_end = map.desert_end;
    let in_desert = |x: i32| desert_enabled && x >= desert_start && x < desert_end;
    // `TerrainPass.cs:79-84, 190-195`: the `SecretSeed.noSurface` arm — flat
    // row 25, `FillColumn(i, 25, num4)` with `num4` clamped into
    // `[25 + 0.35 H, 25 + 0.45 H]` (`:153-163`), `Main.worldSurface = 25.0`
    // (`:207-210`). `fill_terrain` reads the flag off the world (the pipeline
    // half is `surface_height_map_for_world`).
    let no_surface = world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE);
    // `TerrainPass.cs:66-74, 164-177`: the `remixWorldGen` rock-line branch
    // (seeded at `H * 0.5`, or `H * 0.6` when `maxTilesX > 2500`, times
    // `Next(95,106) * 0.01`, clamped only from above at `0.6 H` / `0.7 H`).
    let remix = world.seeds.contains(SeedFlags::REMIX);
    // Mean surface height, used as the anchor for cave/ore placement below.
    let avg_surface = if no_surface {
        NO_SURFACE_TOP as f64
    } else {
        surface.iter().sum::<i32>() as f64 / width as f64
    };
    // --- M5-SEED-2 `surfaceIsInSpace` (TerrainPass.cs:119-122, :143-147, :187-191)
    //
    // The C# shapes the surface row `num3` with the clamp band
    // `[maxTilesY * num10, maxTilesY * num11]` — `num10 = 0.17`,
    // `num11 = 0.26`, and under `surfaceIsInSpace` `num11 = 0.2199999988079071`:
    //
    //   double num11 = 0.26;
    //   if (WorldGen.SecretSeed.surfaceIsInSpace.Enabled) num11 = 0.2199999988079071;
    //   ...                                              // :117-122
    //   else if (num3 > (double)Main.maxTilesY * num11) { num3 = ...; num2 = 0; }
    //                                                    // :143-147
    //   if (surfaceIsInSpace.Enabled && !noSurface.Enabled)
    //       TerrainPass.FillColumn(i, num3 - (double)Main.maxTilesY * 0.08, num4);
    //   else
    //       TerrainPass.FillColumn(i, num3, num4);      // :190-195
    //
    // c3417: the 0.22 H ceiling now lives in the height map
    // (`surface_height_map_for_world` clamps `heights[x]` to
    // `H * 0.2199999988079071`), so the fill only raises the top by the 8 %
    // headroom: `top = heights[x] - (int)(0.08 * H)`. The former compact
    // `space_band = height - 340 - 0.04 H` cap was a fictitious ceiling (not
    // in the C# `FillColumn`) and has been removed. `DoSurfaceIsInSpace`
    // (`WorldGen.cs:2069-2085`, the cloud-wall wipe above `Main.worldSurface`)
    // lives in `micro_surface.rs` — this is the terrain half only.
    let space = world.micro_seeds.contains(MicroSeedFlags::SURFACE_IS_IN_SPACE);
    let space_headroom = if space {
        (height as f64 * 0.08) as i32
    } else {
        0
    };
    // `TerrainPass.ApplyPass`: `Main.worldSurface = (int)(max(surfaceY) + 25.0)` — the
    // *deepest* column of the pre-carve surface, 25 tiles below it, not the mean. The
    // underground backdrop (`DrawBackground_DirtBackground`) and the surface parallax
    // (`DrawSurfaceBG`) are both anchored to this line, so it has to track the lowest
    // terrain or the dirt sheet ends up floating above the ground.
    let surface_max = surface.iter().max().copied().unwrap_or(0) as f64;
    let world_surface = if no_surface {
        NO_SURFACE_TOP as f64
    } else {
        surface_max + 25.0
    };
    // `TerrainPass.cs:208-213`: `Main.rockLayer = num8` (the deepest per-column
    // rock start), then `Main.rockLayer = (int)(worldSurface + (int)((num8 -
    // worldSurface)/6.0) * 6)`, and `GenVars.rockLayer = num4` (the running
    // rock line at the last column, `:232`). The classic port carries no
    // per-column `num8` line, so `rock_raw = max(0.43*height,
    // world_surface+65)` is its `num8` analogue; the noSurface arm computes
    // the real per-column `num4` (`25 + dirt_depth`) and snaps from
    // `rock_high` after the loop. The ≥20 recentering at `:217-228` is not
    // modelled.
    let rock_raw = if no_surface {
        (NO_SURFACE_TOP + no_surface_dirt_depth(noise, height, width - 1)) as f64
    } else if remix {
        // `TerrainPass.cs:66-74, 164-177`: the remix rock line `num4` is
        // absolute — 0.5 H (0.6 H when `maxTilesX > 2500`) × the
        // `Next(95,106) * 0.01` spread, capped at 0.6 H / 0.7 H.
        remix_rock_line(noise, height, width, width - 1) as f64
    } else {
        (height as f64 * 0.43).max(world_surface + 65.0)
    };
    let mut rock_layer = if no_surface {
        0.0
    } else {
        world_surface + ((rock_raw - world_surface) / 6.0).floor() * 6.0
    };
    // `GenVars.rockLayer = num4` (`TerrainPass.cs:232`): the RAW running rock
    // line before the /6 snap — the remix lava override reads it (`:218`,
    // A1-5/a01-s22-5). Published on the world for the pipeline step.
    world.rock_raw = rock_raw;
    // `Main.UnderworldLayer => Main.maxTilesY - 200` (`Main.cs:2790`): the ash
    // band and every "below the underworld layer" test use this line.
    let hell_top = (height - 200) as i32;
    // The `GenVars` quartet (`TerrainPass.cs:73-76,88-91`): min/max of the
    // per-column surface (num5/num6) and of the per-column rock start (num7/num8).
    // The model's per-column rock start is the dirt→stone transition
    // `recorded + dirt_depth` — the C# `num4` line (`TerrainPass.cs:64-65`,
    // `:178-188`: seeded at `num3 + 0.2 H`, walked by
    // `Next(0,3)`/`Next(-2,3)` and clamped to
    // `[num3 + 0.06 H, num3 + 0.35 H]`). Under noSurface `heights[x] = 25` for
    // every column (`surface_height_map_for_world`), so `surface_low` and
    // `surface_high` are both 25 (the flat map's min/max). (C#
    // `GenVars.worldSurfaceHigh = num6` keeps the pre-override `num3` draw —
    // ~0.15 H — a quirk the flat-map model drops; the draw itself is still
    // replayed by `pipeline.rs::replay_terrain_walk`.)
    let surface_low = if no_surface {
        NO_SURFACE_TOP as f64
    } else {
        surface.iter().min().copied().unwrap_or(0) as f64
    };
    let mut rock_low = f64::INFINITY;
    let mut rock_high = f64::NEG_INFINITY;

    for x in 0..width {
        // `recorded` is the height-map row — the port's analogue of the C#'s
        // `num3` (the surface row the anchors and the layer bands derive
        // from). `top` is the fill's first solid row: `FillColumn`'s first
        // argument, which `surfaceIsInSpace` raises by the 8 % headroom
        // (`TerrainPass.cs:190-194`). A classic world has `headroom == 0`, so
        // `top == recorded` and the column is painted exactly as before. Under
        // noSurface `num3` is 25 for the whole walk (`:79-84`, no offset, no
        // clamp) and the `surfaceIsInSpace` headroom is skipped (`:193`'s
        // `&& !noSurface`). The 0.22 H ceiling itself is already in `recorded`
        // (`surface_height_map_for_world`, c3417); `FillColumn` applies no
        // extra cap (the old `space_band` was a compact-model invention).
        let recorded = if no_surface {
            NO_SURFACE_TOP
        } else {
            surface[x as usize]
        };
        let top = if no_surface {
            NO_SURFACE_TOP
        } else {
            (recorded - space_headroom).max(2)
        };
        // `TerrainPass.cs:64-65,178-188`: the rock line `num4` is seeded at
        // `num3 + 0.2 H` (× `Next(90,110) * 0.01` = 0.9..1.09), walked by
        // `while (Next(0,3) == 0) num4 += Next(-2,3)` and clamped to
        // `[num3 + 0.06 H, num3 + 0.35 H]`. The compact model keeps its noise
        // x-walk for that per-column wander, scaled onto the C# band — the old
        // fixed 16..=22 rows put the dirt→stone line 10-22 rows below the
        // surface instead of 0.06-0.35 H (audit a01-s01-2). Under noSurface
        // the band is `[25 + 0.35 H, 25 + 0.45 H]` (`:153-163`).
        let dirt_depth = if no_surface {
            no_surface_dirt_depth(noise, height, x)
        } else if remix {
            remix_rock_line(noise, height, width, x) - recorded
        } else {
            let rock_depth = height as f32 * 0.2 * (1.0 + noise.value(x as f32 * 0.05, 3.0) * 0.1);
            rock_depth.clamp(height as f32 * 0.06, height as f32 * 0.35) as i32
        };
        // The dirt → stone transition stays on the anchor row, as the C#'s
        // rock line `num4` tracks `num3` and not the shifted fill top (the
        // port's dirt sheet under a `surfaceIsInSpace` world is therefore
        // `dirt_depth + headroom` thick).
        let rock_line = (recorded + dirt_depth) as f64;
        rock_low = rock_low.min(rock_line);
        rock_high = rock_high.max(rock_line);
        for y in 0..height {
            let i = world.index(x, y);
            let mut tile = Tile::default();
            // noSurface has no desert arm: `FillColumn(i, 25, num4)` paints
            // dirt (0) above the rock line and stone (1) below (`TerrainPass.cs:254-270`).
            let desert = !no_surface && in_desert(x);
            if y >= top {
                if y == top {
                    // The sand-top rule inside the beach bands retired with
                    // M5-OCEAN phase 2: the faithful `Ocean Sand` pass
                    // (`WorldGen.cs:11580`) sandifies the tops itself (and
                    // the `Beaches` carve re-shapes the whole prism).
                    // `TerrainPass` leaves the surface as DIRT; the vanilla
                    // grass appears later in `Spreading Grass`
                    // (`WorldGen.cs:18237`, the port's step at pipeline
                    // `spreading grass`, AFTER `living trees`). Writing grass
                    // here broke the living-tree anchor (`type == 0`,
                    // `WorldGen.cs:15554`) — A4-2/P1.
                    tile.kind = if desert {
                        TILE_SAND
                    } else {
                        TILE_DIRT
                    };
                } else if y < recorded + dirt_depth {
                    tile.kind = if desert { TILE_SAND } else { TILE_DIRT };
                } else if desert && y < recorded + dirt_depth + 14 {
                    tile.kind = TILE_HARDENED_SAND;
                } else if desert && y < recorded + dirt_depth + 30 {
                    tile.kind = TILE_SANDSTONE;
                } else if y < hell_top {
                    tile.kind = TILE_STONE;
                } else {
                    tile.kind = TILE_ASH;
                }
                tile.flags |= FLAG_ACTIVE;
                if y > top + 2 {
                    // Walls (port pre-lay, no `FillColumn` counterpart):
                    // * noSurface — dirt wall 2 above the rock line, stone 1
                    //   below (`FillColumn`'s dirt/stone split);
                    // * desert — `WorldGen.DoSurfaceIsDesert`
                    //   (`WorldGen.cs:2380-2388`): hardened sand (tile 397,
                    //   `recorded + dirt_depth .. +14`) takes `WallID.HardenedSand`
                    //   216 (`WallID.cs:501`, `WallID.Sets.HardenedSand` `:23`),
                    //   sandstone (tile 396, `.. +30`) takes `WallID.Sandstone`
                    //   187 (`:443`), and the stone/ash floor below follows the
                    //   non-desert rock-layer split (dirt 2 / stone 1) — the
                    //   `cave_walls.rs::BASELINE_WALLS` and `tile_runner.rs:194-206`
                    //   baseline contract;
                    // * classic — dirt wall 2 above `rock_layer`, stone 1 below.
                    tile.wall = if no_surface {
                        if y < recorded + dirt_depth {
                            WALL_DIRT
                        } else {
                            WALL_STONE
                        }
                    } else if desert {
                        if y < recorded + dirt_depth {
                            WALL_SANDSTONE
                        } else if y < recorded + dirt_depth + 14 {
                            WALL_HARDENED_SAND
                        } else if y < recorded + dirt_depth + 30 {
                            WALL_SANDSTONE
                        } else if (y as f64) < rock_layer {
                            WALL_DIRT
                        } else {
                            WALL_STONE
                        }
                    } else if (y as f64) < rock_layer {
                        WALL_DIRT
                    } else {
                        WALL_STONE
                    };
                }
            }
            world.tiles[i] = tile;
        }
    }
    if no_surface {
        // `TerrainPass.cs:211-213`: `Main.rockLayer = num8` (= `rock_high`),
        // then the `/6` snap off `Main.worldSurface = 25.0`.
        rock_layer =
            NO_SURFACE_TOP as f64 + ((rock_high - NO_SURFACE_TOP as f64) / 6.0).floor() * 6.0;
    }

    Layers {
        avg_surface,
        world_surface,
        rock_layer,
        hell_top,
        surface_low,
        surface_high: if no_surface {
            NO_SURFACE_TOP as f64
        } else {
            surface_max
        },
        rock_low,
        rock_high,
    }
}

/// `TerrainPass.cs:79-84, 153-163`: the noSurface rock-line offset
/// `dirt_depth = num4 - 25` in `[0.35 H, 0.45 H]`. The C# seeds
/// `num4 = maxTilesY * 0.4 * Next(90,110) * 0.01` (0.36..0.44 H), walks it
/// with `while (Next(0,3) == 0) num4 += Next(-2,3)` and clamps it into
/// `[num3 + 0.35 H, num3 + 0.45 H]`; the port keeps the same band with a
/// per-column noise walk and no RNG draw (the head draw is already replayed
/// by `pipeline.rs::replay_terrain_walk`).
fn no_surface_dirt_depth(noise: &Noise, height: i32, x: i32) -> i32 {
    let raw = height as f32 * 0.4 * (1.0 + noise.value(x as f32 * 0.05, 3.0) * 0.1);
    raw.clamp(height as f32 * 0.35, height as f32 * 0.45) as i32
}

/// `TerrainPass.cs:66-74, 164-177`: the `remixWorldGen` rock line `num4` —
/// absolute row `H * 0.5` (`0.6` when `maxTilesX > 2500`) ×
/// `Next(95,106) * 0.01` (0.95..1.05), clamped only from above at `0.6 H` /
/// `0.7 H`. The compact model keeps the same band with a per-column noise
/// walk (±5 %) and no RNG draw (the head re-roll is replayed by
/// `pipeline.rs::replay_terrain_walk`).
fn remix_rock_line(noise: &Noise, height: i32, width: i32, x: i32) -> i32 {
    let base = if width > 2500 { 0.6 } else { 0.5 };
    let ceiling = if width > 2500 { 0.7 } else { 0.6 };
    let raw = height as f32 * base * (1.0 + noise.value(x as f32 * 0.05, 3.0) * 0.05);
    raw.min(height as f32 * ceiling) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DW-2.1: `fill_terrain` fills the quartet from the finished columns — the
    /// raw min/max relations hold and every ore band's y-range stays non-empty
    /// (the C#-normal-world geometry, no recentering).
    #[test]
    fn fill_terrain_records_the_layer_quartet() {
        let mut world = World::new("test".into(), 400, 800);
        let noise = Noise { seed: 42 };
        let map = surface_height_map(400, 800, &noise, 140, 800 - 140, 0);
        let layers = fill_terrain(&mut world, 400, 800, &noise, &map);

        let raw_max = map.heights.iter().copied().max().unwrap_or(0) as f64;
        let raw_min = map.heights.iter().copied().min().unwrap_or(0) as f64;
        assert_eq!(layers.surface_high, raw_max, "surface_high = max surface");
        assert_eq!(layers.surface_low, raw_min, "surface_low = min surface");
        assert!(layers.surface_low <= layers.avg_surface);
        assert!(layers.avg_surface <= layers.surface_high);
        // rock_low/rock_high are the raw min/max of the model's rock line
        // `recorded + dirt_depth` — the C# `num4` distance
        // (`TerrainPass.cs:64-65,178-188`): 0.2 H, wandered by the noise walk
        // and clamped to [0.06 H, 0.35 H].
        let dirt_depth = |x: i32| {
            (800.0f32 * 0.2 * (1.0 + noise.value(x as f32 * 0.05, 3.0) * 0.1))
                .clamp(800.0 * 0.06, 800.0 * 0.35) as i32
        };
        let rock_line = |x: i32| (map.heights[x as usize] + dirt_depth(x)) as f64;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for x in 0..400 {
            lo = lo.min(rock_line(x));
            hi = hi.max(rock_line(x));
        }
        assert_eq!(layers.rock_low, lo);
        assert_eq!(layers.rock_high, hi);
        // No recentering: surface_high keeps its raw value even though the
        // model's rock line sits above `surface_high + 20` on a shallow line.
        // Band geometry stays C#-normal-world: every band range is non-empty.
        assert!(layers.surface_high < layers.rock_high, "band 2/5/7");
        assert!(layers.rock_low < 800.0, "bands 3/6/8/9");
        assert!(layers.surface_low > 20.0, "band 11");
        assert_eq!(layers.world_surface, raw_max + 25.0);
        // `Main.UnderworldLayer => Main.maxTilesY - 200` (Main.cs:2790):
        // 800 - 200 = 600 (the old -170 pin was stale).
        assert_eq!(layers.hell_top, 600);
    }

    /// M5-SEED-2 `surfaceIsInSpace` (`TerrainPass.cs:190-194`): the fill gains
    /// 8 % of the world height of headroom above the surface row — the terrain
    /// top rises, the layers stay on the anchor row, and the classic fill is
    /// unchanged. The height map now comes from `surface_height_map_for_world`
    /// so the 0.22 H band ceiling (c3417, `:119-122`) is exercised too.
    #[test]
    fn surface_is_in_space_raises_the_fill_by_eight_percent_of_the_height() {
        let (width, height) = (400, 800);
        let noise = Noise { seed: 42 };
        let mut classic = World::new("t".into(), width, height);
        classic.micro_seeds = MicroSeedFlags::none();
        let map = surface_height_map_for_world(&classic, width, height, &noise, 140, width - 140, 0);
        let _layers = fill_terrain(&mut classic, width, height, &noise, &map);
        // The classic column starts exactly at the height-map row, as DIRT
        // (`Spreading Grass` converts it later, after Living Trees).
        let top = map.heights[200];
        let ground_classic = classic
            .tile(200, top)
            .is_some_and(|t| t.active() && t.kind == TILE_DIRT);

        let mut space = World::new("t".into(), width, height);
        space.micro_seeds = crate::seeds::MicroSeedFlags::from(MicroSeedFlags::SURFACE_IS_IN_SPACE);
        let space_map =
            surface_height_map_for_world(&space, width, height, &noise, 140, width - 140, 0);
        // `TerrainPass.cs:119-122, 143-147`: the space band ceiling is
        // `H * 0.2199999988079071` (800 -> 175, the C# double truncation).
        let ceiling = (height as f64 * 0.2199999988079071_f64) as i32;
        assert_eq!(ceiling, 175, "0.2199999988079071 * 800 truncates to 175");
        assert!(
            space_map.heights.iter().all(|&h| h <= ceiling),
            "every space height is capped at the 0.22 H ceiling"
        );
        let top_space = space_map.heights[200];
        let layers_space = fill_terrain(&mut space, width, height, &noise, &space_map);
        let headroom = (height as f64 * 0.08) as i32;
        assert_eq!(headroom, 64, "8 % of a 800-tall world");
        // The dirt row now sits a full headroom above the anchor.
        assert!(ground_classic, "the classic column starts at the anchor");
        assert!(
            space
                .tile(200, top_space - headroom)
                .is_some_and(|t| t.active() && t.kind == TILE_DIRT),
            "the flagged column's dirt row is a headroom higher"
        );
        assert!(
            space.tile(200, top_space).is_some_and(|t| t.active()),
            "the rows between the two are solid fill"
        );
        assert!(
            space.tile(200, top_space - headroom - 1).is_some_and(|t| !t.active()),
            "nothing above the new top row"
        );
        // The layer anchors stay on the height-map row (the C#'s `num5`/`num6`
        // read `num3`, not the shifted fill top).
        assert_eq!(layers_space.world_surface, space_map.heights.iter().copied().max().unwrap() as f64 + 25.0);
        assert_eq!(
            layers_space.surface_high,
            space_map.heights.iter().copied().max().unwrap() as f64
        );
    }

    /// c3417 (`a19-217`): the `surfaceIsInSpace` band ceiling really cuts the
    /// height map at `0.2199999988079071 H` (`TerrainPass.cs:119-122`, the
    /// `else if (num3 > maxTilesY * num11)` clamp `:143-147`), and the fill
    /// has no extra compact-model cap (`FillColumn(i, num3 - H*0.08, num4)`,
    /// `:190-194`). Seed 19 / 1000×800 / anchors 140,860 produces a classic
    /// map whose hills cross 175 (max 183, >150 columns) — the space map
    /// clips them to 175; the small 400×400 space map's top exceeds the old
    /// fictitious `height - 340 - 0.04 H = 44` cap.
    #[test]
    fn c3417_surface_in_space_ceiling_clamps_the_height_map() {
        let (width, height) = (1000, 800);
        let noise = Noise { seed: 19 };
        let classic = surface_height_map(width, height, &noise, 140, 860, 0);
        assert!(
            classic.heights.iter().copied().max().unwrap() > 175,
            "the classic 0.26 H map climbs past the space ceiling"
        );
        let over = classic.heights.iter().filter(|&&h| h > 175).count();
        assert!(over > 0);
        let mut w = World::new("sp".into(), width, height);
        w.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::SURFACE_IS_IN_SPACE);
        let space = surface_height_map_for_world(&w, width, height, &noise, 140, 860, 0);
        assert!(
            space.heights.iter().all(|&h| h <= 175),
            "no column exceeds the 0.2199999988079071 H ceiling"
        );
        assert!(
            space.heights.iter().any(|&h| h == 175),
            "the clamp binds: some classic columns land exactly on 175"
        );

        // Small world (H = 400, seed 42): the old `space_band = H - 340 -
        // 0.04 H = 44` would have clipped the fill top; the C# fill only
        // raises the (already clamped) row by 0.08 H = 32.
        let (w2, h2) = (400, 400);
        let noise2 = Noise { seed: 42 };
        let mut small = World::new("sp2".into(), w2, h2);
        small.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::SURFACE_IS_IN_SPACE);
        let map2 = surface_height_map_for_world(&small, w2, h2, &noise2, 140, w2 - 140, 0);
        let headroom = (h2 as f64 * 0.08) as i32;
        assert_eq!(headroom, 32);
        let mut x = 0usize;
        for (i, &h) in map2.heights.iter().enumerate() {
            if h > map2.heights[x] {
                x = i;
            }
        }
        let top = map2.heights[x] - headroom;
        assert!(top > 44, "the removed space_band would have capped this at 44");
        fill_terrain(&mut small, w2, h2, &noise2, &map2);
        assert!(
            small
                .tile(x as i32, top)
                .is_some_and(|t| t.active() && t.kind == TILE_DIRT),
            "the dirt top sits at heights[x] - 0.08 H (no fictitious cap)"
        );
        assert!(
            small.tile(x as i32, top - 1).is_some_and(|t| !t.active()),
            "open sky above the top row"
        );
    }

    /// The classic fill is byte-identical: the same map over two worlds (one
    /// with no micro flags, one with an unrelated bit set) paints the same
    /// tiles.
    #[test]
    fn the_classic_fill_ignores_the_unrelated_micro_flags() {
        let (width, height) = (400, 800);
        let noise = Noise { seed: 42 };
        let map = surface_height_map(width, height, &noise, 140, width - 140, 0);
        let mut a = World::new("t".into(), width, height);
        let mut b = World::new("t".into(), width, height);
        b.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::DIG_EXTRA_HOLES);
        let la = fill_terrain(&mut a, width, height, &noise, &map);
        let lb = fill_terrain(&mut b, width, height, &noise, &map);
        assert_eq!(a.tiles, b.tiles);
        assert_eq!(la.world_surface, lb.world_surface);
        assert_eq!(la.rock_layer, lb.rock_layer);
    }

    /// c31889/c31890/c31894/c31897/c31898 (+ c31899): the surface clamp band
    /// is the C# `(double)Main.maxTilesY * num10/num11` band
    /// (`TerrainPass.cs:117-147`) in f64 — classic medium H=1800 ceiling is
    /// 468 (the f32 product truncated to 467), small-world floor 0.19 H,
    /// space ceiling 0.2199999988079071, drunk [0.15, 0.28] (+0.02 floor on a
    /// small world) with the space ceiling keeping precedence.
    #[test]
    fn surface_band_matches_the_csharp_double_clamp() {
        assert_eq!(surface_band(6400, 1800, false, false), (306, 468));
        assert_eq!(surface_band(4200, 1200, false, false), (228, 312));
        assert_eq!(surface_band(8400, 2400, false, false), (408, 624));
        assert_eq!(surface_band(4200, 800, false, true), (152, 175));
        assert_eq!(surface_band(6400, 1800, true, false), (270, 504));
        assert_eq!(surface_band(4200, 800, true, false), (136, 224));
        assert_eq!(surface_band(6400, 1800, true, true), (270, 395));
    }

    /// c31887/c31888/c31892/c31893/c31896: `surface_height_map_for_world`
    /// reads `world.seeds` — `drunkWorldGen` widens the band to `[0.15 H,
    /// 0.28 H]` (`TerrainPass.cs:123-127`) — and `fill_terrain` reads the
    /// remix flag for the absolute `num4` rock line (`:66-74, 164-177`:
    /// 0.5 H / 0.6 H × [0.95, 1.05], cap 0.6 H / 0.7 H).
    #[test]
    fn drunk_and_remix_seed_flags_reach_the_terrain() {
        let (width, height) = (6400, 1800);
        let noise = Noise { seed: 42 };
        let mut classic = World::new("t".into(), width, height);
        classic.seeds = SeedFlags::none();
        let classic_map =
            surface_height_map_for_world(&classic, width, height, &noise, 140, width - 140, 0);
        let mut drunk = World::new("t".into(), width, height);
        drunk.seeds = SeedFlags::from(SeedFlags::DRUNK);
        let drunk_map =
            surface_height_map_for_world(&drunk, width, height, &noise, 140, width - 140, 0);
        assert!(drunk_map.heights.iter().all(|&h| (270..=504).contains(&h)));
        assert!(
            drunk_map.heights.iter().any(|&h| h < 306),
            "the drunk floor 0.15 H (270) sits below the classic 0.17 H (306)"
        );

        let mut remix = World::new("t".into(), width, height);
        remix.seeds = SeedFlags::from(SeedFlags::REMIX);
        let layers = fill_terrain(&mut remix, width, height, &noise, &classic_map);
        assert!(
            (1025.0..=1135.0).contains(&layers.rock_low)
                && (1025.0..=1135.0).contains(&layers.rock_high),
            "wide remix rock line 0.6 H * 0.95..1.05: {}..{}",
            layers.rock_low,
            layers.rock_high
        );
        assert_eq!(
            remix.rock_raw,
            remix_rock_line(&noise, height, width, width - 1) as f64
        );

        let (w2, h2) = (400, 800);
        let noise2 = Noise { seed: 42 };
        let base_map = surface_height_map(w2, h2, &noise2, 140, w2 - 140, 0);
        let mut remix2 = World::new("t".into(), w2, h2);
        remix2.seeds = SeedFlags::from(SeedFlags::REMIX);
        let layers2 = fill_terrain(&mut remix2, w2, h2, &noise2, &base_map);
        assert!(
            (379.0..=421.0).contains(&layers2.rock_low)
                && (379.0..=421.0).contains(&layers2.rock_high),
            "small remix rock line 0.5 H * 0.95..1.05: {}..{}",
            layers2.rock_low,
            layers2.rock_high
        );
    }

    /// c3418 — `TerrainPass.cs:79-84, 153-163, 190-210`: `SecretSeed.noSurface`
    /// sets `num3 = 25.0`, `num4` in `[25 + 0.35 H, 25 + 0.45 H]`, fills every
    /// column with `FillColumn(i, 25, num4)` (dirt to the rock line, stone
    /// below) and publishes `Main.worldSurface = 25.0`. The port's surface map
    /// is flat at 25 (no fbm/dunes/lake/beach) and the fill starts at row 25.
    #[test]
    fn no_surface_flattens_the_map_and_fills_from_row_25() {
        let (width, height) = (400, 800);
        let noise = Noise { seed: 42 };
        let mut w = World::new("ns".into(), width, height);
        w.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::NO_SURFACE);
        let map = surface_height_map_for_world(&w, width, height, &noise, 140, width - 140, 0);
        assert!(
            map.heights.iter().all(|&h| h == 25),
            "heights[x] = 25 for every column"
        );
        assert!(!map.desert_enabled && map.lake_half == 0, "no dunes / lake");
        let layers = fill_terrain(&mut w, width, height, &noise, &map);
        // `TerrainPass.cs:207-210`: `Main.worldSurface = 25.0`; the flat map's
        // quartet (num5/num6) and the mean are 25 too.
        assert_eq!(layers.world_surface, 25.0);
        assert_eq!(layers.surface_low, 25.0);
        assert_eq!(layers.surface_high, 25.0);
        assert_eq!(layers.avg_surface, 25.0);
        // `:153-163`: the rock line `num4` stays inside [25 + 0.35 H,
        // 25 + 0.45 H] (800 → 305..385).
        assert!(
            layers.rock_low >= 25.0 + 280.0 && layers.rock_high <= 25.0 + 360.0,
            "num4 band: {}..{}",
            layers.rock_low,
            layers.rock_high
        );
        assert_eq!(layers.hell_top, 600);
        for x in [0, 1, 200, 398, 399] {
            assert!(
                w.tile(x, 24).is_some_and(|t| !t.active()),
                "row 24 open at x {x}"
            );
            assert!(
                w.tile(x, 25).is_some_and(|t| t.active() && t.kind == TILE_DIRT),
                "row 25 dirt at x {x}"
            );
            assert!(w.tile(x, 26).is_some_and(|t| t.active() && t.kind == TILE_DIRT));
        }
        assert_eq!(w.tile(200, 25).unwrap().wall, 0, "top 3 rows wall-less");
        assert_eq!(w.tile(200, 28).unwrap().wall, WALL_DIRT);
        let depth = no_surface_dirt_depth(&noise, height, 200);
        let rock = 25 + depth;
        assert_eq!(w.tile(200, rock - 1).unwrap().kind, TILE_DIRT);
        assert_eq!(w.tile(200, rock - 1).unwrap().wall, WALL_DIRT);
        assert_eq!(w.tile(200, rock).unwrap().kind, TILE_STONE);
        assert_eq!(w.tile(200, rock).unwrap().wall, WALL_STONE);
        assert_eq!(w.tile(200, 599).unwrap().kind, TILE_STONE);
        assert_eq!(w.tile(200, 600).unwrap().kind, TILE_ASH);
        // No desert tiles under the flag.
        assert!(w.tiles.iter().all(|t| t.kind != TILE_SAND));
    }

    /// c3419 — `WorldGen.DoSurfaceIsDesert` (`WorldGen.cs:2380-2388`): the
    /// desert hardened-sand band (tile 397) carries wall 216
    /// (`WallID.HardenedSand`, `WallID.cs:501`), sandstone (tile 396) wall
    /// 187 (`WallID.cs:443`), and the stone/ash floor below takes the
    /// rock-layer dirt/stone split instead of sandstone 187 all the way down.
    #[test]
    fn the_desert_walls_follow_the_tile_bands() {
        let (width, height) = (2200, 800);
        let noise = Noise { seed: 42 };
        let map = surface_height_map(width, height, &noise, 140, width - 140, 0);
        assert!(map.desert_enabled, "2200 > 2000 enables the inland desert");
        let mut w = World::new("dz".into(), width, height);
        let layers = fill_terrain(&mut w, width, height, &noise, &map);
        let x = 700;
        assert!(x >= map.desert_start && x < map.desert_end);
        let recorded = map.heights[x as usize];
        let rock_depth = 800.0f32 * 0.2 * (1.0 + noise.value(x as f32 * 0.05, 3.0) * 0.1);
        let dirt_depth = rock_depth.clamp(800.0 * 0.06, 800.0 * 0.35) as i32;
        let dirt_end = recorded + dirt_depth;
        let hard = w.tile(x, dirt_end + 5).unwrap();
        assert!(
            hard.active() && hard.kind == TILE_HARDENED_SAND,
            "hardened-sand tile band"
        );
        assert_eq!(hard.wall, WALL_HARDENED_SAND, "hardened sand wall 216");
        let sand = w.tile(x, dirt_end + 20).unwrap();
        assert!(
            sand.active() && sand.kind == TILE_SANDSTONE,
            "sandstone tile band"
        );
        assert_eq!(sand.wall, WALL_SANDSTONE, "sandstone wall 187");
        let below = dirt_end + 40;
        let t = w.tile(x, below).unwrap();
        assert!(matches!(t.kind, TILE_STONE | TILE_ASH));
        let want = if (below as f64) < layers.rock_layer {
            WALL_DIRT
        } else {
            WALL_STONE
        };
        assert_eq!(t.wall, want, "stone/ash floor follows rock_layer");
        assert_ne!(t.wall, WALL_SANDSTONE, "no sandstone wall below the bands");
        // No desert column writes 187 below its sandstone band.
        for xx in map.desert_start..map.desert_end {
            let rec = map.heights[xx as usize];
            let rd = 800.0f32 * 0.2 * (1.0 + noise.value(xx as f32 * 0.05, 3.0) * 0.1);
            let dd = rd.clamp(800.0 * 0.06, 800.0 * 0.35) as i32;
            for y in (rec + dd + 30)..layers.hell_top {
                assert_ne!(
                    w.tile(xx, y).unwrap().wall,
                    WALL_SANDSTONE,
                    "sandstone wall at ({xx},{y}) sits below its band"
                );
            }
        }
        // A non-desert column keeps the dirt/stone split at rock_layer.
        let nx = 100;
        for y in 30..layers.hell_top {
            let t = w.tile(nx, y).unwrap();
            if t.active() && t.wall != 0 {
                let want = if (y as f64) < layers.rock_layer {
                    WALL_DIRT
                } else {
                    WALL_STONE
                };
                assert_eq!(t.wall, want, "non-desert wall at y {y}");
            }
        }
    }
}
