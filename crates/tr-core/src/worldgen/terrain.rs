//! The surface height map and the terrain fill.
//!
//! A06-0018 / `TerrainPass.cs:62-271`: both halves come from the faithful
//! `TerrainPass` column walk (`pipeline.rs::replay_terrain_walk`) — `num3`
//! (the per-column surface row, `walk.surface[x] = (int)num3`) shapes
//! [`SurfaceMap::heights`] via [`surface_map_from_walk`], and [`fill_terrain`]
//! paints each column `FillColumn(x, num3, num4)` from the same walk
//! (`walk.surface[x]` start row, `walk.rock[x]` dirt/stone boundary), plus the
//! port's baseline walls and the underworld ash stand-in (documented compact
//! deviations — `docs/ANALYSIS.md` "Terrain hybrid"). The fbm heightmap, spawn
//! plateau, ±1 slope smoothing and 0.21 H beach shelf had no C# counterpart
//! and are gone. `fill_terrain` carries the `surfaceIsInSpace` fill headroom
//! (`FillColumn(i, num3 - H * 0.08, num4)`, `TerrainPass.cs:190-194`) and the
//! walk carries the `noSurface` flat rows and the `surfaceIsInSpace` band
//! ceiling (`num11 = 0.2199999988079071`, `TerrainPass.cs:117-122`).
//! Neither half carries a surface desert (`TerrainPass` has none): that is the
//! later `DesertBiome` pass (`desert::full_desert`).

use super::pipeline::TerrainWalk;
use super::{
    TILE_ASH, TILE_DIRT, TILE_SAND, TILE_STONE, WALL_DIRT, WALL_SANDSTONE, WALL_STONE,
};
use crate::seeds::MicroSeedFlags;
use crate::tile::{Tile, FLAG_ACTIVE};
use crate::world::World;

/// `WallID.HardenedSand` (`WallID.cs:501`, also `WallID.Sets.HardenedSand`
/// `:23`) — a desert wall id; `fill_terrain` no longer writes it (the baked
/// desert bands were removed, c31901/c31917), the test witnesses that.
const WALL_HARDENED_SAND: u16 = 216;

/// `TerrainPass.cs:81` (`num3 = 25.0`): the `SecretSeed.noSurface` flat
/// surface row and the overwritten `Main.worldSurface` (`:207-210`).
const NO_SURFACE_TOP: i32 = 25;

/// Everything the surface-height pass computes that the later passes consume.
#[derive(Clone)]
pub(crate) struct SurfaceMap {
    /// Per-column surface row: `(int)num3` of the `TerrainPass` walk, the row
    /// `FillColumn` starts the solid column on (`TerrainPass.cs:246-254`).
    pub(crate) heights: Vec<i32>,
    /// The centre column (`width / 2`). W4-g38 C4: the faithful Spawn Point
    /// pass computes its own centre, so no step reads this field anymore —
    /// kept on the map for layout readers (the terrain no longer flattens a
    /// spawn plateau around it, A06-0018).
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
    #[allow(dead_code)]
    pub(crate) left_beach_end: i32,
    #[allow(dead_code)]
    pub(crate) right_beach_start: i32,
    /// Legacy `0.21 H` sea level, read by fixtures only (A06-0018: the fill
    /// no longer holds a beach shelf; the walk clamps near-beach `num3` to
    /// `num9 = 0.23 H`, `TerrainPass.cs:134-137`).
    #[allow(dead_code)]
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
    /// (`TerrainPass.cs:232-237`): min/max of the per-column surface and of the
    /// per-column rock start, both raw.
    ///
    /// The C# ≥ 20 recentering (`TerrainPass.cs:217-228`) is deliberately not
    /// applied: it guards a degenerate case (`num7 < num6 + 20`). The walked
    /// rock line `num4` sits the full C# distance below the surface
    /// (`TerrainPass.cs:64-65`, 0.06-0.35 H), so `rock_low` lands far below
    /// `surface_high + 20` on every supported size and the guard would not
    /// fire — the normal-world case, where the raw quartet reproduces the band
    /// geometry (ANALYSIS "OresAndShinies fidelity (M5-ORES-1)").
    pub(crate) surface_low: f64,
    pub(crate) surface_high: f64,
    pub(crate) rock_low: f64,
    pub(crate) rock_high: f64,
}

/// Builds the [`SurfaceMap`] from the faithful `TerrainPass` column walk
/// (`TerrainPass.cs:88-205`): `heights[x] = (int)num3` (`walk.surface[x]`),
/// the row `FillColumn` starts the solid column on (`:246-254`), so every
/// later pass scanning `gv.map().heights` sees the same surface row as the
/// tiles `fill_terrain` paints (A06-0018). The beach anchors, the always-off
/// desert fields and the legacy `sea_level` (`0.21 H`, read by fixtures only)
/// keep their previous shape.
pub(crate) fn surface_map_from_walk(
    walk: &TerrainWalk,
    width: i32,
    height: i32,
    left_beach_end: i32,
    right_beach_start: i32,
) -> SurfaceMap {
    SurfaceMap {
        heights: walk.surface.clone(),
        spawn_center: width / 2,
        desert_enabled: false,
        desert_start: 0,
        desert_end: 0,
        lake_center: 0,
        lake_half: 0,
        lake_level: 0,
        left_beach_end,
        right_beach_start,
        sea_level: height * 21 / 100,
    }
}

/// Paints the terrain columns from the faithful `TerrainPass` walk
/// (`walk.surface[x]` = `(int)num3`, `walk.rock[x]` = `num4`) and derives the
/// layer anchors from its running quartet (`TerrainPass.cs:88-271`). The
/// baseline dirt/stone walls and the underworld ash floor stay as the
/// documented compact deviations (`docs/ANALYSIS.md` "Terrain hybrid").
pub(crate) fn fill_terrain(
    world: &mut World,
    width: i32,
    height: i32,
    walk: &TerrainWalk,
) -> Layers {
    let no_surface = world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE);
    // `TerrainPass.cs:190-194`: `surfaceIsInSpace && !noSurface` shifts the
    // fill top `(int)(num3 - H * 0.08)`; the rock line `num4` stays unshifted.
    let space_headroom = if world
        .micro_seeds
        .contains(MicroSeedFlags::SURFACE_IS_IN_SPACE)
        && !no_surface
    {
        (height as f64 * 0.08) as i32
    } else {
        0
    };
    // Mean surface height, used as the anchor for cave/ore placement below.
    let avg_surface = if no_surface {
        NO_SURFACE_TOP as f64
    } else if width > 0 {
        walk.surface.iter().sum::<i32>() as f64 / width as f64
    } else {
        0.0
    };
    // `TerrainPass.cs:206-213`: `Main.worldSurface = (int)(num6 + 25.0)` (25
    // under noSurface); `Main.rockLayer = num8` re-snapped to the `/6` grid.
    let world_surface = if no_surface {
        NO_SURFACE_TOP as f64
    } else {
        ((walk.num6 + 25.0) as i32) as f64
    };
    let num12 = (((walk.num8 - world_surface) / 6.0) as i32 as f64) * 6.0;
    let rock_layer = (world_surface + num12) as i32 as f64;
    // `Main.UnderworldLayer => Main.maxTilesY - 200` (`Main.cs:2790`).
    let hell_top = (height - 200) as i32;
    // `GenVars.rockLayer = num4` (`TerrainPass.cs:232`): the FINAL per-column
    // rock line before the `/6` snap — the remix lava override reads it.
    world.rock_raw = walk.num4;
    for x in 0..width {
        // `FillColumn(x, num3, num4)` (`TerrainPass.cs:246-271`): rows above
        // `(int)worldSurface` are open sky (`Tile::default()` = inactive), the
        // solid column starts on row `top` (= `(int)num3`, less the
        // `surfaceIsInSpace` headroom).
        let top = walk.surface[x as usize] - space_headroom;
        // Fractional f64 like the C# `double num4`: the last dirt row is
        // `ceil(rock_line) - 1` (`(double)j < rockLayer`, `:256`).
        let rock_line = walk.rock[x as usize];
        for y in 0..height {
            let i = world.index(x, y);
            let mut tile = Tile::default();
            if y >= top {
                if y == top || (y as f64) < rock_line {
                    // The surface row is DIRT (`FillColumn` type 0); vanilla
                    // grass appears later in `Spreading Grass` (`WorldGen.cs:18237`).
                    tile.kind = TILE_DIRT;
                } else if y < hell_top {
                    tile.kind = TILE_STONE;
                } else {
                    tile.kind = TILE_ASH;
                }
                tile.flags |= FLAG_ACTIVE;
                if y > top + 2 {
                    // Walls (port baseline pre-lay, no `FillColumn` counterpart
                    // — C# leaves wall 0 until the Dirt/Rock Layer Backgrounds
                    // passes, `WorldGen.cs:11894-11932`): a deliberate
                    // compact-model deviation documented in docs/ANALYSIS.md
                    // ("Terrain hybrid", "Cave decorations") and consumed via
                    // `cave_walls.rs::BASELINE_WALLS` / `tile_runner.rs:194-206`:
                    // * noSurface — dirt wall 2 above the per-column rock line,
                    //   stone 1 below (`FillColumn`'s dirt/stone split);
                    // * classic — dirt wall 2 above `rock_layer`, stone 1 below.
                    tile.wall = if no_surface {
                        if (y as f64) < rock_line {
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
    Layers {
        avg_surface,
        world_surface,
        rock_layer,
        hell_top,
        surface_low: walk.num5,
        surface_high: walk.num6,
        rock_low: walk.num7,
        rock_high: walk.num8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seeds::SeedFlags;
    use crate::worldgen::noise::Rng;
    use crate::worldgen::pipeline::{replay_terrain_walk, TerrainWalk};
    use crate::worldgen::GenOptions;

    fn walk_for(
        seed: u64,
        width: i32,
        height: i32,
        left: i32,
        right: i32,
        flags: SeedFlags,
        micro: MicroSeedFlags,
    ) -> TerrainWalk {
        let opts = GenOptions {
            width,
            height,
            seed,
            flags,
            micro_flags: micro,
            ..Default::default()
        };
        let mut rng = Rng::from_seed(seed);
        replay_terrain_walk(&mut rng, width, height, left, right, 0, &opts)
    }

    fn map_for(walk: &TerrainWalk, width: i32, height: i32, left: i32, right: i32) -> SurfaceMap {
        surface_map_from_walk(walk, width, height, left, right)
    }

    /// A06-0018 / `TerrainPass.cs:113-195,246-271`: `fill_terrain` paints the
    /// faithful `TerrainPass` walk — each column starts its solid fill on
    /// `(int)num3` (`walk.surface[x]`) and switches dirt→stone at the walked
    /// `num4` (`walk.rock[x]`), not on an fbm/noise line. The map published for
    /// later passes is the same walked surface (`surface_map_from_walk`).
    #[test]
    fn a06_0018_fill_terrain_paints_the_terrain_walk_columns() {
        let (width, height) = (400, 800);
        let walk = walk_for(
            42,
            width,
            height,
            140,
            width - 140,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        let map = map_for(&walk, width, height, 140, width - 140);
        assert_eq!(
            map.heights, walk.surface,
            "published heights are the walked (int)num3 rows"
        );
        let mut world = World::new("t".into(), width, height);
        let layers = fill_terrain(&mut world, width, height, &walk);
        let hell_top = height - 200;
        for x in 0..width {
            let s = walk.surface[x as usize];
            let r = walk.rock[x as usize];
            assert!(r > s as f64, "walked rock line sits below the surface at x {x}");
            assert!(
                world
                    .tile(x, s)
                    .is_some_and(|t| t.active() && t.kind == TILE_DIRT),
                "surface row is dirt at x {x}"
            );
            if s > 0 {
                assert!(
                    world.tile(x, s - 1).is_some_and(|t| !t.active()),
                    "row above the walked surface is open sky at x {x}"
                );
            }
            let last_dirt = r.ceil() as i32 - 1;
            assert!(last_dirt >= s, "at least the surface row is dirt at x {x}");
            assert!(
                world
                    .tile(x, last_dirt)
                    .is_some_and(|t| t.active() && t.kind == TILE_DIRT),
                "last dirt row is ceil(num4) - 1 at x {x}"
            );
            if last_dirt + 1 < hell_top {
                assert_eq!(
                    world.tile(x, last_dirt + 1).unwrap().kind,
                    TILE_STONE,
                    "first stone row is ceil(num4) at x {x}"
                );
            }
            assert_eq!(
                world.tile(x, hell_top).unwrap().kind,
                TILE_ASH,
                "ash floor stand-in at x {x}"
            );
        }
        assert_eq!(layers.surface_low, walk.num5);
        assert_eq!(layers.surface_high, walk.num6);
        assert_eq!(layers.rock_low, walk.num7);
        assert_eq!(layers.rock_high, walk.num8);
        assert_eq!(world.rock_raw, walk.num4);
        let expected_ws = ((walk.num6 + 25.0) as i32) as f64;
        assert_eq!(layers.world_surface, expected_ws);
        let num12 = (((walk.num8 - expected_ws) / 6.0) as i32 as f64) * 6.0;
        assert_eq!(layers.rock_layer, (expected_ws + num12) as i32 as f64);
        // Source scan: the compact fbm heightmap / noise rock line is gone.
        let src = include_str!("terrain.rs");
        assert!(
            !src.contains(concat!("noise.f", "bm")),
            "terrain.rs must not paint an fbm heightmap"
        );
        assert!(
            !src.contains(concat!("rock_line", "_at")),
            "terrain.rs must not derive a noise rock line"
        );
    }

    /// DW-2.1: `fill_terrain` fills the quartet from the walked columns — the
    /// raw `num5..num8` quartet and the C# `/6` rock-layer snap, no recentering.
    #[test]
    fn fill_terrain_records_the_layer_quartet() {
        let (width, height) = (400, 800);
        let walk = walk_for(
            42,
            width,
            height,
            140,
            width - 140,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        let mut world = World::new("test".into(), width, height);
        let layers = fill_terrain(&mut world, width, height, &walk);
        assert_eq!(layers.surface_low, walk.num5, "surface_low = num5");
        assert_eq!(layers.surface_high, walk.num6, "surface_high = num6");
        assert_eq!(layers.rock_low, walk.num7, "rock_low = num7");
        assert_eq!(layers.rock_high, walk.num8, "rock_high = num8");
        assert!(layers.surface_low <= layers.surface_high);
        assert!(layers.rock_low <= layers.rock_high);
        assert!(layers.surface_high < layers.rock_high, "band 2/5/7");
        assert!(layers.rock_low < 800.0, "bands 3/6/8/9");
        assert!(layers.surface_low > 20.0, "band 11");
        let expected_ws = ((walk.num6 + 25.0) as i32) as f64;
        assert_eq!(layers.world_surface, expected_ws);
        // `Main.UnderworldLayer => Main.maxTilesY - 200` (Main.cs:2790).
        assert_eq!(layers.hell_top, 600);
    }

    /// M5-SEED-2 `surfaceIsInSpace` (`TerrainPass.cs:119-122,190-194`): the
    /// fill gains 8 % of the world height of headroom above the walked surface
    /// row — the terrain top rises, the rock line and the anchors stay on the
    /// walked `num3`/`num6` rows, and the classic fill is unchanged.
    #[test]
    fn surface_is_in_space_raises_the_fill_by_eight_percent_of_the_height() {
        let (width, height) = (400, 800);
        let classic_walk = walk_for(
            42,
            width,
            height,
            140,
            width - 140,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        let mut classic = World::new("t".into(), width, height);
        classic.micro_seeds = MicroSeedFlags::none();
        let _ = fill_terrain(&mut classic, width, height, &classic_walk);
        // The classic column starts exactly at the walked surface row, as DIRT
        // (`Spreading Grass` converts it later, after Living Trees).
        let top = classic_walk.surface[200];
        assert!(
            classic
                .tile(200, top)
                .is_some_and(|t| t.active() && t.kind == TILE_DIRT),
            "the classic column starts at the walked surface"
        );
        assert!(classic.tile(200, top - 1).is_some_and(|t| !t.active()));

        let space_micro = MicroSeedFlags::from(MicroSeedFlags::SURFACE_IS_IN_SPACE);
        let space_walk = walk_for(
            42,
            width,
            height,
            140,
            width - 140,
            SeedFlags::none(),
            space_micro,
        );
        // `TerrainPass.cs:119-122, 143-147`: interior space ceiling
        // `H * 0.2199999988079071` (800 -> 175, the C# double truncation); the
        // beach band clamps to num9 = 0.23 H = 184 (`:134-137`).
        let ceiling = (height as f64 * 0.2199999988079071_f64) as i32;
        assert_eq!(ceiling, 175, "0.2199999988079071 * 800 truncates to 175");
        assert!(
            space_walk.surface[140..=260].iter().all(|&h| h <= ceiling),
            "every interior space height is capped at the 0.22 H ceiling"
        );
        assert!(space_walk.surface.iter().all(|&h| h <= 184));
        let mut space = World::new("t".into(), width, height);
        space.micro_seeds = space_micro;
        let layers_space = fill_terrain(&mut space, width, height, &space_walk);
        let headroom = (height as f64 * 0.08) as i32;
        assert_eq!(headroom, 64, "8 % of a 800-tall world");
        let top_space = space_walk.surface[200];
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
            space
                .tile(200, top_space - headroom - 1)
                .is_some_and(|t| !t.active()),
            "nothing above the new top row"
        );
        // The layer anchors stay on the walked num3/num6 rows (the C#'s
        // `num5`/`num6` read `num3`, not the shifted fill top).
        assert_eq!(layers_space.surface_high, space_walk.num6);
        assert_eq!(
            layers_space.world_surface,
            ((space_walk.num6 + 25.0) as i32) as f64
        );
    }

    /// c3417 (`a19-217`) / A06-0018: the `surfaceIsInSpace` band ceiling of
    /// the faithful walk (`TerrainPass.cs:119-122`, the `else if (num3 >
    /// maxTilesY * num11)` clamp `:143-147`) cuts the interior columns at
    /// `0.2199999988079071 H` (8400x800: 175) while a classic walk of the same
    /// seed climbs past it; the fill then raises the top by 0.08 H
    /// (`FillColumn(i, num3 - H*0.08, num4)`, `:190-194`).
    #[test]
    fn c3417_surface_in_space_ceiling_clamps_the_height_map() {
        let (width, height) = (8400, 800);
        let (left, right) = (300, width - 300);
        let classic = walk_for(
            19,
            width,
            height,
            left,
            right,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        let max_drop = (height as f64 * 0.03).ceil() as i32 + 1;
        assert!(classic
            .surface
            .iter()
            .all(|&h| (136 - max_drop..=208).contains(&h)));
        assert!(
            classic.surface[left as usize..=right as usize]
                .iter()
                .any(|&h| h > 175),
            "the classic 0.26 H walk climbs past the space ceiling"
        );
        let space_micro = MicroSeedFlags::from(MicroSeedFlags::SURFACE_IS_IN_SPACE);
        let space = walk_for(19, width, height, left, right, SeedFlags::none(), space_micro);
        assert!(
            space.surface[left as usize..=right as usize]
                .iter()
                .all(|&h| h <= 175),
            "no interior column exceeds the 0.2199999988079071 H ceiling"
        );
        assert!(
            space.surface.iter().all(|&h| h <= 184),
            "the beach band clamps to num9 = 0.23 H = 184 (`:134-137`)"
        );
        let map = map_for(&space, width, height, left, right);
        assert_eq!(map.heights, space.surface);

        // Small world (H = 400, seed 42): the fill raises the walked row by
        // 0.08 H = 32, with no fictitious compact cap.
        let (w2, h2) = (400, 400);
        let space_small = walk_for(
            42,
            w2,
            h2,
            140,
            w2 - 140,
            SeedFlags::none(),
            space_micro,
        );
        let headroom = (h2 as f64 * 0.08) as i32;
        assert_eq!(headroom, 32);
        let mut small = World::new("sp2".into(), w2, h2);
        small.micro_seeds = space_micro;
        let _ = fill_terrain(&mut small, w2, h2, &space_small);
        let x = 200usize;
        let top = space_small.surface[x] - headroom;
        assert!(
            small
                .tile(x as i32, top)
                .is_some_and(|t| t.active() && t.kind == TILE_DIRT),
            "the dirt top sits at walk.surface[x] - 0.08 H"
        );
        assert!(
            small.tile(x as i32, top - 1).is_some_and(|t| !t.active()),
            "open sky above the top row"
        );
    }

    /// The classic fill is byte-identical: the same walk over two worlds (one
    /// with no micro flags, one with an unrelated bit set) paints the same
    /// tiles.
    #[test]
    fn the_classic_fill_ignores_the_unrelated_micro_flags() {
        let (width, height) = (400, 800);
        let walk = walk_for(
            42,
            width,
            height,
            140,
            width - 140,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        let mut a = World::new("t".into(), width, height);
        let mut b = World::new("t".into(), width, height);
        b.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::DIG_EXTRA_HOLES);
        let la = fill_terrain(&mut a, width, height, &walk);
        let lb = fill_terrain(&mut b, width, height, &walk);
        assert_eq!(a.tiles, b.tiles);
        assert_eq!(la.world_surface, lb.world_surface);
        assert_eq!(la.rock_layer, lb.rock_layer);
    }

    /// c31887/c31888/c31892/c31893/c31896 / A06-0018: the `drunk` flag
    /// widens the walked surface band to `[0.15 H, 0.28 H]`
    /// (`TerrainPass.cs:123-127`) and the `remix` flag switches the walked
    /// `num4` rock line to the absolute `0.5 H / 0.6 H × Next(95,106) * 0.01`
    /// line (`:66-74, 164-177`); `fill_terrain` paints both from the walk.
    #[test]
    fn drunk_and_remix_seed_flags_reach_the_terrain() {
        let (width, height) = (6400, 1800);
        let classic = walk_for(
            42,
            width,
            height,
            300,
            width - 300,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        // The right-beach `RetargetSurfaceHistory` (`TerrainPass.cs:403-427`)
        // can lower the last <=500 columns by up to `band_hi - num9`
        // (0.03 H) below the walk floor; everything else stays in the band.
        let max_drop = (height as f64 * 0.03).ceil() as i32 + 1;
        assert!(
            classic.surface.iter().all(|&h| (306 - max_drop..=468).contains(&h)),
            "classic band [0.17 H, 0.26 H] (0.23 H in the beaches, retarget drop)"
        );
        let map = map_for(&classic, width, height, 300, width - 300);
        assert_eq!(map.sea_level, height * 21 / 100);
        assert_eq!(map.heights, classic.surface);
        let mut classic_world = World::new("t".into(), width, height);
        let classic_layers = fill_terrain(&mut classic_world, width, height, &classic);
        assert_eq!(classic_layers.rock_low, classic.num7);
        assert_eq!(classic_layers.rock_high, classic.num8);
        assert_eq!(classic_world.rock_raw, classic.num4);

        let drunk = walk_for(
            42,
            width,
            height,
            300,
            width - 300,
            SeedFlags::from(SeedFlags::DRUNK),
            MicroSeedFlags::none(),
        );
        let max_drop = (height as f64 * 0.05).ceil() as i32 + 1;
        assert!(drunk.surface.iter().all(|&h| (270 - max_drop..=504).contains(&h)));
        assert!(
            drunk.surface[300..=width as usize - 300]
                .iter()
                .any(|&h| h < 306),
            "the drunk floor 0.15 H (270) sits below the classic 0.17 H (306)"
        );

        let remix = walk_for(
            42,
            width,
            height,
            300,
            width - 300,
            SeedFlags::from(SeedFlags::REMIX),
            MicroSeedFlags::none(),
        );
        assert!(
            remix.rock.iter().all(|&r| r > 25.0 && r < height as f64),
            "wide remix rock line stays inside the world"
        );
        let mut remix_world = World::new("t".into(), width, height);
        let remix_layers = fill_terrain(&mut remix_world, width, height, &remix);
        assert_eq!(remix_layers.rock_low, remix.num7);
        assert_eq!(remix_layers.rock_high, remix.num8);
        assert_eq!(remix_world.rock_raw, remix.num4);
        let last = (width - 1) as usize;
        assert_eq!(
            remix_world.rock_raw, remix.rock[last],
            "GenVars.rockLayer = last column's walked rock line"
        );

        let (w2, h2) = (400, 800);
        let remix2 = walk_for(
            42,
            w2,
            h2,
            140,
            w2 - 140,
            SeedFlags::from(SeedFlags::REMIX),
            MicroSeedFlags::none(),
        );
        assert!(remix2.rock.iter().all(|&r| r > 25.0 && r < h2 as f64));
        let mut remix2_world = World::new("t".into(), w2, h2);
        let layers2 = fill_terrain(&mut remix2_world, w2, h2, &remix2);
        assert_eq!(layers2.rock_low, remix2.num7);
        assert_eq!(layers2.rock_high, remix2.num8);
        assert_eq!(remix2_world.rock_raw, remix2.num4);
    }

    /// c3418 — `TerrainPass.cs:79-84, 153-163, 190-210`: `SecretSeed.noSurface`
    /// walks `num3 = 25.0` for every column, fills every column with
    /// `FillColumn(i, 25, num4)` (dirt to the walked rock line, stone below)
    /// and publishes `Main.worldSurface = 25.0`. The surface map is flat 25
    /// (the walked rows) and the fill starts at row 25 (A06-0018: the walked
    /// `num4`, not a noise rock line).
    #[test]
    fn no_surface_flattens_the_map_and_fills_from_row_25() {
        let (width, height) = (400, 800);
        let no_surface = MicroSeedFlags::from(MicroSeedFlags::NO_SURFACE);
        let walk = walk_for(
            42,
            width,
            height,
            140,
            width - 140,
            SeedFlags::none(),
            no_surface,
        );
        assert!(
            walk.surface.iter().all(|&h| h == 25),
            "heights[x] = 25 for every column"
        );
        let map = map_for(&walk, width, height, 140, width - 140);
        assert!(map.heights.iter().all(|&h| h == 25));
        assert!(!map.desert_enabled && map.lake_half == 0, "no dunes / lake");
        let mut w = World::new("ns".into(), width, height);
        w.micro_seeds = no_surface;
        let layers = fill_terrain(&mut w, width, height, &walk);
        // `TerrainPass.cs:207-210`: `Main.worldSurface = 25.0`; the running
        // quartet is seeded before the override (`:75-84`), so `num5` drops to
        // 25 while `num6` keeps the pre-override head seed (published as
        // `GenVars.worldSurfaceHigh`, `:236`).
        assert_eq!(layers.world_surface, 25.0);
        assert_eq!(layers.surface_low, 25.0);
        assert_eq!(layers.surface_low, walk.num5);
        assert_eq!(layers.surface_high, walk.num6);
        assert_eq!(layers.avg_surface, 25.0);
        assert!(
            walk.rock.iter().all(|&r| r > 25.0 && r < 25.0 + height as f64 * 0.5),
            "noSurface rock line stays well below the world floor"
        );
        assert_eq!(layers.rock_low, walk.num7);
        assert_eq!(layers.rock_high, walk.num8);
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
        let rock_line = walk.rock[200];
        // c31916: `(double)j < rockLayer` — the last dirt row is
        // `ceil(rockLine) - 1` (C# keeps `num4` fractional).
        let last_dirt = rock_line.ceil() as i32 - 1;
        assert_eq!(w.tile(200, last_dirt).unwrap().kind, TILE_DIRT);
        assert_eq!(w.tile(200, last_dirt).unwrap().wall, WALL_DIRT);
        assert_eq!(w.tile(200, last_dirt + 1).unwrap().kind, TILE_STONE);
        assert_eq!(w.tile(200, last_dirt + 1).unwrap().wall, WALL_STONE);
        assert_eq!(w.tile(200, 599).unwrap().kind, TILE_STONE);
        assert_eq!(w.tile(200, 600).unwrap().kind, TILE_ASH);
        // No desert tiles under the flag.
        assert!(w.tiles.iter().all(|t| t.kind != TILE_SAND));
    }

    /// c31901/c31917 — `TerrainPass.FillColumn` (`TerrainPass.cs:246-271`) paints
    /// only dirt (type 0) / stone (type 1) and no desert band: the desert is a
    /// later pass (`DesertBiome`, `WorldGen.cs:12543-12573`, the port's
    /// `desert::full_desert`), never a fixed band west of spawn. The height map
    /// carries no desert fields and `fill_terrain` lays no sand/hardened-sand/
    /// sandstone tiles nor the 216/187 desert wall bands for any width (the
    /// dirt 2 / stone 1 wall pre-lay and ash floor are the documented compact
    /// deviation, docs/ANALYSIS.md "Terrain hybrid").
    #[test]
    fn fill_terrain_lays_no_baked_desert_band() {
        let (width, height) = (2200, 800);
        let walk = walk_for(
            42,
            width,
            height,
            140,
            width - 140,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        let map = map_for(&walk, width, height, 140, width - 140);
        assert!(!map.desert_enabled, "no baked desert band in TerrainPass");
        assert_eq!((map.desert_start, map.desert_end), (0, 0));
        let mut w = World::new("dz".into(), width, height);
        let layers = fill_terrain(&mut w, width, height, &walk);
        assert_eq!(layers.hell_top, 600);
        assert!(
            w.tiles
                .iter()
                .all(|t| matches!(t.kind, TILE_DIRT | TILE_STONE | TILE_ASH)),
            "no sand/hardened-sand/sandstone tiles before the desert pass"
        );
        assert!(
            w.tiles
                .iter()
                .all(|t| !matches!(t.wall, WALL_HARDENED_SAND | WALL_SANDSTONE)),
            "no 216/187 desert wall bands before the desert pass"
        );
        // The column at x = 700 (inside the old baked band) is FillColumn's
        // dirt-above-/stone-below split under the walked surface row.
        let x = 700;
        let recorded = walk.surface[x as usize];
        assert!(
            w.tile(x, recorded)
                .is_some_and(|t| t.active() && t.kind == TILE_DIRT),
            "the surface row is dirt"
        );
        let last_dirt = walk.rock[x as usize].ceil() as i32 - 1;
        assert!(last_dirt > recorded, "stone sits below the surface row");
        assert_eq!(w.tile(x, last_dirt).unwrap().kind, TILE_DIRT);
        assert_eq!(w.tile(x, last_dirt + 1).unwrap().kind, TILE_STONE);
        // Walls (port baseline pre-lay): dirt above the snapped rock layer,
        // stone below.
        assert_eq!(w.tile(x, recorded + 3).unwrap().wall, WALL_DIRT);
        let stone_wall_row = layers.rock_layer as i32;
        assert_eq!(w.tile(x, stone_wall_row).unwrap().wall, WALL_STONE);
    }

    /// c31905: sub-vanilla widths must not panic. The faithful walk over a
    /// tiny width yields `width` columns inside the surface band, the map
    /// carries the walked rows, and a zero width yields an empty map.
    #[test]
    fn small_width_does_not_panic() {
        for width in [1, 4, 40, 79, 80] {
            let walk = walk_for(
                7,
                width,
                400,
                0,
                width - 1,
                SeedFlags::none(),
                MicroSeedFlags::none(),
            );
            let map = map_for(&walk, width, 400, 0, width - 1);
            assert_eq!(map.heights.len() as i32, width);
            assert_eq!(map.heights, walk.surface);
            assert!(
                map.heights.iter().all(|&h| h >= 0 && h < 400),
                "height out of range at width {width}"
            );
            let mut w = World::new("sm".into(), width, 400);
            let _ = fill_terrain(&mut w, width, 400, &walk);
        }
        let empty = walk_for(
            7,
            0,
            400,
            0,
            0,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        let map = map_for(&empty, 0, 400, 0, 0);
        assert!(map.heights.is_empty(), "width 0 yields an empty map");
    }

    /// c31909-c31914: `Main.rockLayer` snaps from the per-column max rock line
    /// (`num8`, `TerrainPass.cs:94,211-213`) with the C# integer sequence, and
    /// `GenVars.rockLayer` (`world.rock_raw`, `:232`) is the last column's
    /// walked `num4` line (`walk.rock[width - 1]`).
    #[test]
    fn rock_layer_snaps_from_the_per_column_line_not_the_heuristic() {
        let (width, height) = (400, 800);
        let walk = walk_for(
            42,
            width,
            height,
            140,
            width - 140,
            SeedFlags::none(),
            MicroSeedFlags::none(),
        );
        let mut w = World::new("t".into(), width, height);
        let layers = fill_terrain(&mut w, width, height, &walk);
        assert_eq!(layers.rock_high, walk.num8);
        let num12 = (((layers.rock_high - layers.world_surface) / 6.0) as i32 as f64) * 6.0;
        assert_eq!(
            layers.rock_layer,
            (layers.world_surface + num12) as i32 as f64,
            "Main.rockLayer = /6 snap of num8 = max per-column rock line"
        );
        assert_eq!(w.rock_raw, walk.num4);
        assert_eq!(
            w.rock_raw,
            walk.rock[width as usize - 1],
            "GenVars.rockLayer = last column's running rock line"
        );
    }
}
